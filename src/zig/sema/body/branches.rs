//! Conditional expressions and result locations shared by branches and loop exits.

use super::super::comptime_val::*;
use super::{
    BreakOperandFn, FnAnalyzer, LabelBreaks, LocalEntry, ResultLoc, Scope, after_effects,
    comptime_number, known_bool, leaves_inline_iteration, literal_val, take_constant,
};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    /// The `else` branch `e` of a loop labeled `label`. A `break :label`
    /// there leaves the loop and an unlabeled `break` an enclosing loop, so
    /// the branch is checked in a labeled scope that is not a loop scope.
    /// Returns the branch and, when it breaks to the label, the label's id
    /// and break type, for `labeled_value` around the loop.
    pub(super) fn check_loop_else(
        &mut self,
        label: Option<&str>,
        e: ExprId,
        rl: &ResultLoc,
        is_statement: bool,
        break_ty: Option<TypeId>,
    ) -> (HirExpr, Option<(u32, LabelBreaks)>) {
        let Some(name) = label else {
            return (self.check_loop_else_value(e, rl, is_statement), None);
        };
        let id = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.label = Some((String::from(name), id));
        (sc.break_rl, sc.break_ty) = (rl.clone(), break_ty);
        self.scopes.push(sc);
        let h = self.check_loop_else_value(e, rl, is_statement);
        let sc = self.scopes.pop().unwrap();
        (
            h,
            (sc.breaks > 0).then_some((id, (sc.break_ty, sc.break_at))),
        )
    }

    /// The value of a loop's `else` branch `e`, which a loop statement does
    /// not use.
    fn check_loop_else_value(&mut self, e: ExprId, rl: &ResultLoc, is_statement: bool) -> HirExpr {
        let h = self.check_expr_rl(e, rl);
        if is_statement {
            let span = self.expr_span(e);
            self.sema.ensure_result_used(self.file, span, h.ty);
        }
        self.check_branch(e, h, rl.ty())
    }

    /// `res`, the loop the `else` branch of which breaks as `brk` says.
    pub(super) fn loop_with_else_breaks(
        &mut self,
        res: HirExpr,
        brk: Option<(u32, LabelBreaks)>,
        elems: bool,
        span: Span,
    ) -> HirExpr {
        match brk {
            Some((id, ty)) => self.labeled_value(id, ty, res, elems, span),
            None => res,
        }
    }

    /// The block labeled `id` that yields `res` and the values of the breaks
    /// to it, which have the type `break_ty`, joined element by element when
    /// `elems`.
    pub(super) fn labeled_value(
        &mut self,
        id: u32,
        (break_ty, break_at): LabelBreaks,
        res: HirExpr,
        elems: bool,
        span: Span,
    ) -> HirExpr {
        let diverges = res.ty == TypeId::NORETURN;
        let (file, at) = (self.file, Some(res.span));
        let ty = match break_ty {
            Some(b) if !diverges => {
                (self.sema).peer_type_in(file, span, (b, break_at), (res.ty, at), elems)
            }
            Some(b) => b,
            None if diverges => TypeId::VOID,
            None => res.ty,
        };
        let brk = |value| HirExpr {
            kind: HirExprKind::Break { label: id, value },
            ty: TypeId::NORETURN,
            span,
        };
        let mut stmts = Vec::new();
        if diverges || ty == TypeId::VOID {
            stmts.push(HirStmt::Expr(res));
            if !diverges {
                stmts.push(HirStmt::Expr(brk(None)));
            }
        } else {
            stmts.push(HirStmt::Expr(brk(Some(Box::new(res)))));
        }
        if ty != TypeId::VOID {
            self.coerce_breaks_in_stmts(&mut stmts, id, ty);
        }
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: Some(id),
                stmts,
                result: None,
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// The type of a loop whose scope was `sc`: the peer type of its `break`
    /// operands and its `else`, a run-time one when that is a comptime
    /// number. An unrolled loop whose last iteration jumps out of it with no
    /// `break` to it does not complete.
    pub(super) fn loop_result_type(
        &mut self,
        sc: &Scope,
        exited: bool,
        else_hir: Option<&HirExpr>,
        span: Span,
    ) -> TypeId {
        let break_ty = sc.break_ty;
        if exited && sc.breaks == 0 {
            return TypeId::NORETURN;
        }
        let Some(bt) = break_ty else {
            return match else_hir {
                Some(e) if e.ty != TypeId::NORETURN || sc.breaks == 0 => e.ty,
                _ => TypeId::VOID,
            };
        };
        let value = else_hir.filter(|e| e.ty != TypeId::NORETURN);
        let (file, at, elems) = (self.file, sc.break_at, sc.break_rl.elems());
        let ty = match value {
            Some(e) => {
                (self.sema).peer_type_in(file, e.span, (bt, at), (e.ty, Some(e.span)), elems)
            }
            None => bt,
        };
        if sc.breaks + u32::from(value.is_some()) > 1 && self.sema.comptime_only(ty) {
            self.err_runtime_merge(ty, span, None);
        }
        ty
    }

    /// Whether the unrolled iteration `body` leaves the loop of scope `sidx`
    /// on every path: it ends in a jump out, and no `continue` beyond the
    /// scope's `conts` before it reaches the next iteration at run time.
    pub(super) fn leaves_iteration(
        &self,
        body: &HirExpr,
        iter_lid: u32,
        sidx: usize,
        conts: u32,
    ) -> bool {
        self.scopes[sidx].continues == conts && leaves_inline_iteration(body, iter_lid)
    }

    /// The operand of the one `break` to `id` in `stmts`, taken out when
    /// it is a comptime number or known: Zig yields a comptime-known sole merge after its block,
    /// whose `break` then gives `{}`.
    pub(super) fn take_sole_break(&mut self, stmts: &mut [HirStmt], id: u32) -> Option<HirExpr> {
        let mut taken = None;
        let mut take = |s: &mut Self, v: Option<HirExpr>, _| match v {
            Some(v) if comptime_number(v.ty) || s.known_value(&v).is_some() => {
                taken = Some(v);
                None
            }
            v => v,
        };
        self.map_breaks_in_stmts(stmts, id, &mut take);
        taken
    }

    /// `take_sole_break` over the expressions `bodies`.
    pub(super) fn take_sole_break_in<'b>(
        &mut self,
        bodies: impl Iterator<Item = &'b mut HirExpr>,
        id: u32,
        span: Span,
    ) -> Option<HirExpr> {
        let mut taken = None;
        for body in bodies {
            let mut stmts = [HirStmt::Expr(core::mem::replace(
                body,
                self.void_expr(span),
            ))];
            taken = taken.or_else(|| self.take_sole_break(&mut stmts, id));
            let [HirStmt::Expr(b)] = stmts else {
                unreachable!("one expression statement")
            };
            *body = b;
        }
        taken
    }

    /// The comptime number or known value of the one merge of the loop
    /// `lid`, taken out: the `else` value when nothing breaks out of the
    /// loop, or the one `break` operand when the loop does not complete.
    /// As Zig's block with one merge, the loop yields `{}` and the value
    /// follows it. The `break`s in an `else` are merges too.
    pub(super) fn take_loop_merge(
        &mut self,
        sc: &Scope,
        lid: u32,
        stmts: &mut [HirStmt],
        else_hir: Option<&mut HirExpr>,
        else_breaks: bool,
    ) -> Option<HirExpr> {
        let completes = else_hir.as_ref().is_some_and(|e| e.ty != TypeId::NORETURN);
        match (sc.breaks, else_hir) {
            _ if else_breaks => None,
            (0, Some(e)) if completes => take_constant(e),
            (1, _) if !completes => self.take_sole_break(stmts, lid),
            _ => None,
        }
    }

    /// The literal of a number or `bool` type `e` yields after its control
    /// flow: `e` itself, or the result of an unlabeled block that yields one.
    pub(super) fn known_value(&self, e: &HirExpr) -> Option<TypedComptime> {
        let types = &self.sema.types;
        match &e.kind {
            HirExprKind::Block(b) if b.label.is_none() => self.known_value(b.result.as_deref()?),
            HirExprKind::Comptime(v) => Some(TypedComptime::new(e.ty, v.clone())),
            _ if !(types.is_int(e.ty) || types.is_float(e.ty) || e.ty == TypeId::BOOL) => None,
            kind => literal_val(kind).map(|v| TypedComptime::new(e.ty, v)),
        }
    }

    /// The `{}` that an `else`-less loop yields when it completes, if its
    /// `break`s or its result type make that a value to merge.
    pub(super) fn loop_completion(&mut self, sc: &Scope, span: Span) -> Option<HirExpr> {
        sc.break_ty.filter(|&t| t != TypeId::VOID)?;
        let t = self.result_type(sc.break_rl.ty());
        self.void_under(t, span)
    }

    pub(super) fn loop_peer_type(
        &mut self,
        lid: u32,
        sc: &Scope,
        body: &mut HirExpr,
        else_hir: &mut Option<Box<HirExpr>>,
        span: Span,
    ) -> TypeId {
        let break_ty = sc.break_ty;
        let ty = self.loop_result_type(sc, false, else_hir.as_deref(), span);
        if let Some(e) = else_hir.take() {
            let e = match e.ty == ty || e.ty == TypeId::NORETURN {
                true => *e,
                false => self.coerce_hir(*e, ty),
            };
            *else_hir = Some(Box::new(e));
        }
        if break_ty.is_some() {
            self.coerce_breaks_in_expr(body, lid, ty);
        }
        ty
    }

    pub(super) fn coerce_breaks_in_stmts(
        &mut self,
        stmts: &mut [HirStmt],
        target_lid: u32,
        dst_ty: TypeId,
    ) {
        self.map_breaks_in_stmts(stmts, target_lid, &mut Self::coerce_break_operand(dst_ty));
    }

    pub(super) fn coerce_breaks_in_expr(
        &mut self,
        expr: &mut HirExpr,
        target_lid: u32,
        dst_ty: TypeId,
    ) {
        self.map_breaks_in_expr(expr, target_lid, &mut Self::coerce_break_operand(dst_ty));
    }

    /// A `break` operand coerced to `dst_ty`; a `break` with none gives `{}`.
    fn coerce_break_operand(
        dst_ty: TypeId,
    ) -> impl FnMut(&mut Self, Option<HirExpr>, Span) -> Option<HirExpr> {
        move |s, v, span| {
            let v = v.unwrap_or_else(|| s.void_expr(span));
            Some(s.coerce_hir(v, dst_ty))
        }
    }

    /// Replaces the operand of each `break` to `target_lid` in `stmts` with
    /// what `f` makes of it.
    fn map_breaks_in_stmts(
        &mut self,
        stmts: &mut [HirStmt],
        target_lid: u32,
        f: &mut BreakOperandFn<'a, '_>,
    ) {
        for s in stmts {
            match s {
                HirStmt::InitLocal { value: Some(e), .. } | HirStmt::Expr(e) => {
                    self.map_breaks_in_expr(e, target_lid, f)
                }
                HirStmt::Assign { lhs, rhs, .. } => {
                    self.map_breaks_in_expr(lhs, target_lid, f);
                    self.map_breaks_in_expr(rhs, target_lid, f);
                }
                HirStmt::InitLocal { value: None, .. } | HirStmt::SourceFile(_) => {}
            }
        }
    }

    /// `map_breaks_in_stmts` over the expression `expr`, through every
    /// subexpression: a `break` may sit in any operand, and an operand of a
    /// `break` may hold `break`s to the same label, as the loop `else` that
    /// `labeled_value` puts a block around does.
    fn map_breaks_in_expr(
        &mut self,
        expr: &mut HirExpr,
        target_lid: u32,
        f: &mut BreakOperandFn<'a, '_>,
    ) {
        expr.for_each_child_mut(&mut |e| self.map_breaks_in_expr(e, target_lid, f));
        let span = expr.span;
        if let HirExprKind::Break { label, value } = &mut expr.kind
            && *label == target_lid
        {
            *value = f(self, value.take().map(|v| *v), span).map(Box::new);
        }
    }

    /// Reports a payload capture on a condition of type `ty`, which is
    /// neither an optional nor an error union, and whether there is one.
    pub(super) fn check_payload_cond(
        &mut self,
        ty: TypeId,
        capture: Option<&Capture>,
        else_capture: Option<&Capture>,
        cond_expr: ExprId,
    ) -> bool {
        let want = match (capture, else_capture) {
            (_, Some(_)) => "error union",
            (Some(_), None) => "optional",
            (None, None) => return false,
        };
        let at = self.sema.files[self.file.0 as usize]
            .ast
            .expr(cond_expr)
            .span;
        let msg = format!(
            "expected {want} type, found `{}`",
            self.sema.types.type_name(ty)
        );
        self.sema.err(self.file, at, msg);
        true
    }

    /// Whether the optional, or with `c_ptr` the C pointer, `v` is not null.
    pub(super) fn non_null_hir(&self, v: HirExpr, c_ptr: bool, span: Span) -> HirExpr {
        let kind = if c_ptr {
            let addr = HirExprKind::Cast {
                kind: HirCastKind::PtrToInt,
                operand: Box::new(v),
            };
            let lhs = Box::new(HirExpr {
                kind: addr,
                ty: TypeId::USIZE,
                span,
            });
            let rhs = Box::new(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            });
            HirExprKind::Binary {
                op: HirBinOp::Ne,
                lhs,
                rhs,
            }
        } else {
            HirExprKind::OptionalIsSome(Box::new(v))
        };
        HirExpr {
            kind,
            ty: TypeId::BOOL,
            span,
        }
    }

    /// The payload of the optional, or with `c_ptr` the C pointer, `v`.
    pub(super) fn payload_hir(
        &self,
        v: HirExpr,
        inner: TypeId,
        c_ptr: bool,
        span: Span,
    ) -> HirExpr {
        match c_ptr {
            true => v,
            false => HirExpr {
                kind: HirExprKind::OptionalUnwrap {
                    base: Box::new(v),
                    checked: false,
                },
                ty: inner,
                span,
            },
        }
    }

    /// Reports a run-time branch on `cond` that merges two or more `results`
    /// of the comptime-only type `ty`, as Zig does: such a value exists only
    /// at comptime.
    pub(super) fn check_runtime_merge(
        &mut self,
        ty: TypeId,
        results: impl IntoIterator<Item = bool>,
        cond: ExprId,
        span: Span,
    ) {
        if results.into_iter().filter(|&r| r).count() < 2 || !self.sema.comptime_only(ty) {
            return;
        }
        let cond_span = self.sema.files[self.file.0 as usize].ast.expr(cond).span;
        self.err_runtime_merge(ty, span, Some(cond_span));
    }

    /// Reports the merge at `span` of values of the comptime-only type `ty`,
    /// which only comptime control flow may choose between.
    pub(super) fn err_runtime_merge(&mut self, ty: TypeId, span: Span, flow: Option<Span>) {
        let name = self.sema.types.type_name(ty);
        let msg = format!("value with comptime-only type `{name}` depends on runtime control flow");
        let notes = (flow.into_iter())
            .map(|at| (at, String::from("runtime control flow here")))
            .collect();
        self.sema.err_with_notes(self.file, span, &msg, notes);
    }

    /// An `if` whose condition is comptime-known analyzes only the branch
    /// it takes; `None` when the condition is not comptime-known.
    #[allow(clippy::too_many_arguments)]
    fn check_comptime_if(
        &mut self,
        cond_expr: ExprId,
        capture: Option<&Capture>,
        then_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        span: Span,
    ) -> Option<HirExpr> {
        let cv = (self.try_eval_comptime(cond_expr, None))
            .filter(|v| !self.sema.null_unknown(&v.val))?;
        let cv = self.sema.capture_condition(cv, capture);
        match self.sema.types.get(cv.ty).clone() {
            TypeKind::Bool => {
                let cspan = self.sema.files[self.file.0 as usize]
                    .ast
                    .expr(cond_expr)
                    .span;
                let taken = self
                    .sema
                    .comptime_cond(self.file, cspan, &cv)
                    .unwrap_or(false);
                Some(if taken {
                    self.check_expr_rl(then_expr, rl)
                } else if let Some(ee) = else_expr {
                    self.check_expr_rl(ee, rl)
                } else {
                    self.void_expr(span)
                })
            }
            TypeKind::ErrorUnion { err, payload } => {
                let pick = match cv.val {
                    ComptimeVal::ErrorUnion(Ok(v)) => Some((Some(then_expr), capture, payload, *v)),
                    ComptimeVal::ErrorUnion(Err(c)) | ComptimeVal::Error(c) => {
                        Some((else_expr, else_capture, err, ComptimeVal::Error(c)))
                    }
                    _ => None,
                };
                let (taken, bind, ty, val) = pick?;
                let Some(taken) = taken else {
                    return Some(self.void_expr(span));
                };
                self.scopes.push(Scope::new());
                if let Some(cap) = bind {
                    let v = self
                        .sema
                        .bind_payload(cap.is_ptr, None, (cv.ty, None), ty, val);
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(v));
                }
                let res = self.check_expr_rl(taken, rl);
                self.scopes.pop();
                Some(res)
            }
            TypeKind::Optional(inner_ty) => Some(match cv.val {
                ComptimeVal::Optional(Some(inner)) => {
                    self.scopes.push(Scope::new());
                    if let Some(cap) = capture {
                        let v = self.sema.bind_payload(
                            cap.is_ptr,
                            None,
                            (cv.ty, None),
                            inner_ty,
                            *inner,
                        );
                        self.bind_local(cap.name.clone(), LocalEntry::Comptime(v));
                    }
                    let res = self.check_expr_rl(then_expr, rl);
                    self.scopes.pop();
                    res
                }
                _ => {
                    if let Some(ee) = else_expr {
                        self.check_expr_rl(ee, rl)
                    } else {
                        self.void_expr(span)
                    }
                }
            }),
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_if(
        &mut self,
        cond_expr: ExprId,
        capture: Option<&Capture>,
        then_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        span: Span,
    ) -> HirExpr {
        if let Some(h) = self.check_comptime_if(
            cond_expr,
            capture,
            then_expr,
            else_capture,
            else_expr,
            rl,
            span,
        ) {
            return h;
        }
        let (target_ty, elems) = (rl.ty(), rl.elems());

        let cond = self.check_expr(cond_expr, None);
        // A condition analysis folded, such as an `and` its comptime-known
        // left operand decides, selects one branch.
        if let Some(taken) = known_bool(&cond) {
            let branch = if taken {
                self.check_expr_rl(then_expr, rl)
            } else if let Some(ee) = else_expr {
                self.check_expr_rl(ee, rl)
            } else {
                self.void_expr(span)
            };
            return after_effects(cond, branch);
        }
        // A C pointer's payload is the pointer, known not null.
        let c_ptr = capture.is_some() && self.sema.types.is_c_ptr(cond.ty);
        let kind = match c_ptr {
            true => TypeKind::Optional(cond.ty),
            false => self.sema.types.get(cond.ty).clone(),
        };
        match kind {
            TypeKind::Optional(inner_ty) => {
                // `if (opt) |val|` or `if (opt) |*ptr|`
                let is_ptr_cap = capture.is_some_and(|c| c.is_ptr);
                let (cond_bool, opt_ref_expr, init_stmt) = if is_ptr_cap {
                    let opt_addr = HirExpr {
                        kind: HirExprKind::AddrOf(Box::new(cond.clone())),
                        ty: self.sema.types.intern_one_ptr(cond.ty, false),
                        span,
                    };
                    let ploc =
                        self.alloc_local(String::from("__optp"), opt_addr.ty, false, None, span);
                    let deref = HirExpr {
                        kind: HirExprKind::Deref(Box::new(HirExpr {
                            kind: HirExprKind::Local(ploc),
                            ty: opt_addr.ty,
                            span,
                        })),
                        ty: cond.ty,
                        span,
                    };
                    let cbool = self.non_null_hir(deref.clone(), c_ptr, span);
                    (
                        cbool,
                        deref,
                        HirStmt::InitLocal {
                            local: ploc,
                            value: Some(opt_addr),
                            span,
                        },
                    )
                } else {
                    let tmp = self.alloc_local(String::from("__opt"), cond.ty, false, None, span);
                    let lref = HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty: cond.ty,
                        span,
                    };
                    let cbool = self.non_null_hir(lref.clone(), c_ptr, span);
                    (
                        cbool,
                        lref,
                        HirStmt::InitLocal {
                            local: tmp,
                            value: Some(cond),
                            span,
                        },
                    )
                };

                // As for an error union's, the branch a `?noreturn` never
                // takes is not analyzed.
                let never_some = inner_ty == TypeId::NORETURN;
                self.scopes.push(Scope::new());
                let mut then_stmts = Vec::new();
                if let Some(cap) = capture
                    && cap.name != "_"
                    && !never_some
                {
                    let unwrap = self.payload_hir(opt_ref_expr, inner_ty, c_ptr, span);
                    let (cap_ty, cap_init) = if cap.is_ptr {
                        let pty = self.sema.types.intern_one_ptr(inner_ty, false);
                        (
                            pty,
                            HirExpr {
                                kind: HirExprKind::AddrOf(Box::new(unwrap)),
                                ty: pty,
                                span,
                            },
                        )
                    } else {
                        (inner_ty, unwrap)
                    };
                    let cloc = self.alloc_local(cap.name.clone(), cap_ty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cap_ty,
                            comptime_val: None,
                        },
                    );
                    then_stmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(cap_init),
                        span: cap.span,
                    });
                }
                let then_body = match never_some {
                    true => self.unreachable_expr(span),
                    false => self.check_expr_rl(then_expr, rl),
                };
                let then_body = self.check_branch(then_expr, then_body, target_ty);
                self.scopes.pop();

                let eb = match else_expr {
                    Some(ee) => {
                        let eb = self.check_expr_rl(ee, rl);
                        self.check_branch(ee, eb, target_ty)
                    }
                    None => self.void_expr(span),
                };
                let then_at = Some(self.expr_span(then_expr));
                let else_at = else_expr.map(|e| self.expr_span(e));
                let p = self.merge_in(
                    target_ty,
                    span,
                    (then_body.ty, then_at),
                    (eb.ty, else_at),
                    elems,
                );
                let merged = [then_body.ty, eb.ty].map(|t| t != TypeId::NORETURN);
                self.check_runtime_merge(target_ty.unwrap_or(p), merged, cond_expr, span);
                let res_ty = target_ty.unwrap_or(p);
                let then_coerced = self.coerce_hir(then_body, res_ty);
                let else_coerced = Some(self.coerce_hir(eb, res_ty));
                let then_wrapped = HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: then_stmts,
                        result: Some(Box::new(then_coerced)),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                };
                HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: vec![init_stmt],
                        result: Some(Box::new(HirExpr {
                            kind: HirExprKind::If {
                                cond: Box::new(cond_bool),
                                then_expr: Box::new(then_wrapped),
                                else_expr: else_coerced.map(Box::new),
                            },
                            ty: res_ty,
                            span,
                        })),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                }
            }
            TypeKind::ErrorUnion {
                err: err_ty,
                payload,
            } => {
                // `|*v|` points into the operand, which is held by reference.
                let is_ptr_cap = capture.is_some_and(|c| c.is_ptr);
                let eu_ty = cond.ty;
                let held = match is_ptr_cap {
                    true => HirExpr {
                        ty: self.sema.types.intern_one_ptr(eu_ty, false),
                        kind: HirExprKind::AddrOf(Box::new(cond)),
                        span,
                    },
                    false => cond,
                };
                let tmp = self.alloc_local(String::from("__eu"), held.ty, false, None, span);
                let mut lref = HirExpr {
                    kind: HirExprKind::Local(tmp),
                    ty: held.ty,
                    span,
                };
                if is_ptr_cap {
                    lref = HirExpr {
                        kind: HirExprKind::Deref(Box::new(lref)),
                        ty: eu_ty,
                        span,
                    };
                }
                let err_code = HirExpr {
                    kind: HirExprKind::ErrorUnionCode(Box::new(lref.clone())),
                    ty: err_ty,
                    span,
                };
                let is_ok = HirExpr {
                    kind: HirExprKind::Binary {
                        op: HirBinOp::Eq,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Cast {
                                kind: HirCastKind::IntToInt,
                                operand: Box::new(err_code.clone()),
                            },
                            ty: TypeId::U16,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Int(0),
                            ty: TypeId::U16,
                            span,
                        }),
                    },
                    ty: TypeId::BOOL,
                    span,
                };

                // A branch the operand's type rules out is not analyzed: the
                // payload of a `!noreturn`, the error of an empty error set.
                let never_ok = payload == TypeId::NORETURN;
                let never_err = self.sema.error_set_empty(err_ty);
                self.scopes.push(Scope::new());
                let mut then_stmts = Vec::new();
                if let Some(cap) = capture
                    && cap.name != "_"
                    && !never_ok
                {
                    let mut value = HirExpr {
                        kind: HirExprKind::ErrorUnionPayload(Box::new(lref)),
                        ty: payload,
                        span,
                    };
                    if cap.is_ptr {
                        value = HirExpr {
                            ty: self.sema.types.intern_one_ptr(payload, false),
                            kind: HirExprKind::AddrOf(Box::new(value)),
                            span,
                        };
                    }
                    let cty = value.ty;
                    let cloc = self.alloc_local(cap.name.clone(), cty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cty,
                            comptime_val: None,
                        },
                    );
                    then_stmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(value),
                        span: cap.span,
                    });
                }
                let then_body = match never_ok {
                    true => self.unreachable_expr(span),
                    false => self.check_expr_rl(then_expr, rl),
                };
                let then_body = self.check_branch(then_expr, then_body, target_ty);
                self.scopes.pop();

                let else_body = else_expr.map(|ee| {
                    if never_err {
                        return (Vec::new(), self.unreachable_expr(span));
                    }
                    self.scopes.push(Scope::new());
                    let mut estmts = Vec::new();
                    if let Some(ec) = else_capture
                        && ec.name != "_"
                    {
                        let eloc = self.alloc_local(ec.name.clone(), err_ty, false, None, ec.span);
                        self.bind_local(
                            ec.name.clone(),
                            LocalEntry::Runtime {
                                id: eloc,
                                ty: err_ty,
                                comptime_val: None,
                            },
                        );
                        estmts.push(HirStmt::InitLocal {
                            local: eloc,
                            value: Some(err_code),
                            span: ec.span,
                        });
                    }
                    let then_at = Some(self.expr_span(then_expr));
                    let name = else_capture.map(|c| c.name.as_str());
                    let eb = self.check_err_handler(ee, name, (then_body.ty, then_at), rl);
                    let eb = self.check_branch(ee, eb, target_ty);
                    self.scopes.pop();
                    (estmts, eb)
                });
                let (estmts, eb) = else_body.unwrap_or_else(|| (Vec::new(), self.void_expr(span)));
                let then_at = Some(self.expr_span(then_expr));
                let else_at = else_expr.map(|e| self.expr_span(e));
                let res_ty = match target_ty {
                    Some(t) => t,
                    None => (self.sema).peer_type_in(
                        self.file,
                        span,
                        (then_body.ty, then_at),
                        (eb.ty, else_at),
                        elems,
                    ),
                };
                let merged = [then_body.ty, eb.ty].map(|t| t != TypeId::NORETURN);
                self.check_runtime_merge(res_ty, merged, cond_expr, span);
                let then_c = self.coerce_hir(then_body, res_ty);
                let then_wrapped = HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: then_stmts,
                        result: Some(Box::new(then_c)),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                };
                let ebc = self.coerce_hir(eb, res_ty);
                let else_wrapped = Some(Box::new(HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: estmts,
                        result: Some(Box::new(ebc)),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                }));
                HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: vec![HirStmt::InitLocal {
                            local: tmp,
                            value: Some(held),
                            span,
                        }],
                        result: Some(Box::new(HirExpr {
                            kind: HirExprKind::If {
                                cond: Box::new(is_ok),
                                then_expr: Box::new(then_wrapped),
                                else_expr: else_wrapped,
                            },
                            ty: res_ty,
                            span,
                        })),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                }
            }
            _ => {
                if self.check_payload_cond(cond.ty, capture, else_capture, cond_expr) {
                    return self.void_expr(span);
                }
                let then_b = self.check_expr_rl(then_expr, rl);
                let then_b = self.check_branch(then_expr, then_b, target_ty);
                let eb = match else_expr {
                    Some(ee) => {
                        let eb = self.check_expr_rl(ee, rl);
                        self.check_branch(ee, eb, target_ty)
                    }
                    None => self.void_expr(span),
                };
                let then_at = Some(self.expr_span(then_expr));
                let else_at = else_expr.map(|e| self.expr_span(e));
                let p = self.merge_in(
                    target_ty,
                    span,
                    (then_b.ty, then_at),
                    (eb.ty, else_at),
                    elems,
                );
                let merged = [then_b.ty, eb.ty].map(|t| t != TypeId::NORETURN);
                self.check_runtime_merge(target_ty.unwrap_or(p), merged, cond_expr, span);
                let res_ty = match target_ty {
                    Some(tt) if !self.sema.comptime_only(tt) => tt,
                    _ => p,
                };
                let then_c = self.coerce_hir(then_b, res_ty);
                let else_c = self.coerce_hir(eb, res_ty);
                HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(cond),
                        then_expr: Box::new(then_c),
                        else_expr: Some(Box::new(else_c)),
                    },
                    ty: res_ty,
                    span,
                }
            }
        }
    }
}
