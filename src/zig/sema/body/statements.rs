//! Statements, local declarations, destructuring, and deferred cleanup.

use super::super::comptime_val::*;
use super::super::eval::DeferItem;
use super::{
    FnAnalyzer, LocalEntry, PointerOperand, ResultLoc, Scope, comptime_number, constant_of,
    literal_val, take_constant,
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
    /// `e`, whose value is not used: a loop body or continue expression, or
    /// a `defer` body, as AstGen's `unusedResultExpr` and `addEnsureResult`.
    pub(super) fn check_unused(&mut self, e: ExprId) -> HirExpr {
        let h = self.check_expr(e, None);
        let span = self.expr_span(e);
        self.sema.ensure_result_used(self.file, span, h.ty);
        h
    }

    /// The expression statement `e`, as AstGen's `blockExprStmts`: its
    /// value is not used, nor is the value of a loop's `else`.
    fn check_stmt_expr(&mut self, e: ExprId) -> HirExpr {
        let expr = self.sema.files[self.file.0 as usize].ast.expr(e).clone();
        let h = match expr.kind {
            ExprKind::While {
                label,
                is_inline,
                cond,
                capture,
                cont,
                body,
                else_capture,
                else_expr,
            } => self.check_while(
                Label::name_of(&label),
                is_inline,
                cond,
                capture.as_ref(),
                cont,
                body,
                else_capture.as_ref(),
                else_expr,
                &ResultLoc::None,
                true,
                expr.span,
            ),
            ExprKind::For {
                label,
                is_inline,
                inputs,
                captures,
                body,
                else_expr,
            } => self.check_for(
                Label::name_of(&label),
                is_inline,
                &inputs,
                &captures,
                body,
                else_expr,
                &ResultLoc::None,
                true,
                expr.span,
            ),
            _ => self.check_expr(e, None),
        };
        self.sema.ensure_result_used(self.file, expr.span, h.ty);
        h
    }

    pub(super) fn emit_defers_from(&mut self, from_scope: usize, out: &mut Vec<HirStmt>) {
        let mut to_run = Vec::new();
        for s in self.scopes[from_scope..].iter().rev() {
            for item in s.cleanups.iter().rev() {
                if let DeferItem::Defer(d) = item {
                    to_run.push(*d);
                }
            }
        }
        for d in to_run {
            let e = self.check_unused(d);
            out.push(HirStmt::Expr(e));
        }
    }

    pub(super) fn emit_cleanups_lifo(
        &mut self,
        from_scope: usize,
        err_local: Option<LocalId>,
        conditional_err: bool,
        span: Span,
        out: &mut Vec<HirStmt>,
    ) {
        let mut items = Vec::new();
        for s in self.scopes[from_scope..].iter().rev() {
            for item in s.cleanups.iter().rev() {
                items.push(item.clone());
            }
        }
        for item in items {
            match item {
                DeferItem::Defer(d) => {
                    let e = self.check_unused(d);
                    out.push(HirStmt::Expr(e));
                }
                DeferItem::ErrDefer { capture, body } => {
                    let Some(el) = err_local else {
                        continue;
                    };
                    self.scopes.push(Scope::new());
                    if let Some(cname) = capture {
                        self.bind_local(
                            cname,
                            LocalEntry::Runtime {
                                id: el,
                                ty: TypeId::ANYERROR,
                                comptime_val: None,
                            },
                        );
                    }
                    let e = self.check_unused(body);
                    self.scopes.pop();
                    if conditional_err {
                        out.push(HirStmt::Expr(HirExpr {
                            kind: HirExprKind::If {
                                cond: Box::new(HirExpr {
                                    kind: HirExprKind::Binary {
                                        op: HirBinOp::Ne,
                                        lhs: Box::new(HirExpr {
                                            kind: HirExprKind::Cast {
                                                kind: HirCastKind::IntToInt,
                                                operand: Box::new(HirExpr {
                                                    kind: HirExprKind::Local(el),
                                                    ty: TypeId::ANYERROR,
                                                    span,
                                                }),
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
                                }),
                                then_expr: Box::new(e),
                                else_expr: None,
                            },
                            ty: TypeId::VOID,
                            span,
                        }));
                    } else {
                        out.push(HirStmt::Expr(e));
                    }
                }
            }
        }
    }

    pub(super) fn check_block_stmts(&mut self, stmts: &[StmtId], out: &mut Vec<HirStmt>) -> bool {
        for &sid in stmts {
            let stmt = self.sema.files[self.file.0 as usize].ast.stmt(sid).clone();
            let before = out.len();
            self.check_stmt(&stmt, out);
            if out.len() > before
                && matches!(out.last(), Some(HirStmt::Expr(e)) if e.ty == TypeId::NORETURN)
            {
                return true;
            }
        }
        false
    }

    /// `place` as the target of a later store: a variable stands for itself,
    /// and another place's address is evaluated now and held in a local.
    fn hold_place(&mut self, place: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        if matches!(place.kind, HirExprKind::Local(_) | HirExprKind::Global(_)) {
            return place;
        }
        let (ty, span) = (place.ty, place.span);
        let ptr_ty = self.place_ptr_ty(&place, ty, false);
        let addr = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(place)),
            ty: ptr_ty,
            span,
        };
        let held = self.alloc_local(String::from("__dplace"), ptr_ty, false, None, span);
        out.push(HirStmt::InitLocal {
            local: held,
            value: Some(addr),
            span,
        });
        let ptr = HirExpr {
            kind: HirExprKind::Local(held),
            ty: ptr_ty,
            span,
        };
        HirExpr {
            kind: HirExprKind::Deref(Box::new(ptr)),
            ty,
            span,
        }
    }

    /// Whether `e` is the bare `_` a destructuring discards an element to.
    fn is_discard_ident(&self, e: ExprId) -> bool {
        matches!(
            &self.sema.files[self.file.0 as usize].ast.expr(e).kind,
            ExprKind::Ident(n) if n == "_"
        )
    }

    /// `a, b = value`: each target takes its element of `value`.
    fn check_destructure(
        &mut self,
        targets: &[DestructureTarget],
        value: ExprId,
        span: Span,
        out: &mut Vec<HirStmt>,
    ) {
        // The elements take their targets' types as result types: a
        // literal's each, another value's as a tuple when all are typed.
        // An assigned target is analyzed first and passes its type to its
        // element of a literal or of a branch.
        let lit = self.sema.files[self.file.0 as usize]
            .ast
            .expr(value)
            .kind
            .clone();
        let env = self.current_comptime_env();
        let tys: Vec<Option<TypeId>> = (targets.iter())
            .map(|t| match t {
                DestructureTarget::VarDecl { ty: Some(e), .. } => {
                    self.sema.eval_type_expr(self.file, self.cid, &env, *e)
                }
                _ => None,
            })
            .collect();
        let mut assigned: Vec<Option<HirExpr>> = (targets.iter())
            .map(|t| match t {
                DestructureTarget::Expr(le) if !self.is_discard_ident(*le) => {
                    Some(self.check_expr(*le, None))
                }
                _ => None,
            })
            .collect();
        let elem_tys: Vec<Option<TypeId>> = (tys.iter().zip(&assigned))
            .map(|(t, a)| t.or(a.as_ref().map(|h| h.ty)))
            .collect();
        let rhs = match lit {
            ExprKind::Init { ty: None, fields }
                if fields.len() == targets.len()
                    && fields.iter().all(|f| matches!(f, InitField::Positional(_))) =>
            {
                self.check_anon_init(&fields, &elem_tys, span)
            }
            _ => {
                let rl = ResultLoc::Destructure(elem_tys.clone());
                match self.passes_result(value, &rl) {
                    true => self.check_expr_kind(value, &rl),
                    false => self.check_expr_kind(value, &ResultLoc::None),
                }
            }
        };
        let ct_rhs = self.constant_operand(&rhs);
        if let Some(ref cv) = ct_rhs
            && let Some(cid) = self.sema.types.container_id_of(cv.ty)
        {
            self.sema.ensure_container_fields(cid);
        }
        let ct_elems: Option<Vec<TypedComptime>> = ct_rhs.as_ref().and_then(|cv| {
            let elem = match (&cv.val, self.sema.types.get(cv.ty)) {
                (ComptimeVal::Struct(vs), TypeKind::Struct(s)) => {
                    return Some(
                        vs.iter()
                            .zip(&s.fields)
                            .map(|(v, f)| TypedComptime::new(f.ty, v.clone()))
                            .collect(),
                    );
                }
                (_, TypeKind::Array(a)) => a.child,
                (_, TypeKind::Vector(v)) => v.child,
                _ => return None,
            };
            Some(
                self.sema
                    .seq_elems(cv)?
                    .into_iter()
                    .map(|v| TypedComptime::new(elem, v))
                    .collect(),
            )
        });
        // Pure comptime-only destructuring (e.g. `const a, const b = comptime_tuple_fn()`).
        if let Some(ref cv) = ct_rhs
            && self.sema.comptime_only(cv.ty)
            && targets
                .iter()
                .all(|t| matches!(t, DestructureTarget::VarDecl { .. }))
            && let Some(ref elems) = ct_elems
        {
            for (i, t) in targets.iter().enumerate() {
                if let DestructureTarget::VarDecl {
                    name, span: tspan, ..
                } = t
                {
                    if name == "_" {
                        continue;
                    }
                    let explicit_ty = tys[i];
                    let raw = elems
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
                    let bound = if let Some(et_dst) = explicit_ty {
                        self.sema.coerce_comptime(self.file, *tspan, raw, et_dst)
                    } else {
                        raw
                    };
                    self.bind_local(name.clone(), LocalEntry::Comptime(bound));
                }
            }
            return;
        }
        let rhs_ty = rhs.ty;
        let known: Vec<_> = (0..targets.len())
            .map(|i| self.known_tuple_elem(&rhs, i))
            .collect();
        // Each assigned target's place is evaluated ahead of the value.
        for (t, place) in targets.iter().zip(assigned.iter_mut()) {
            if let (DestructureTarget::Expr(le), Some(lhs)) = (t, place.take()) {
                self.check_assignable(*le, &lhs, span);
                *place = Some(self.hold_place(lhs, out));
            }
        }
        // A value that does not complete ends the block, as a declaration's
        // initializer does.
        if rhs_ty == TypeId::NORETURN {
            out.push(HirStmt::Expr(rhs));
            return;
        }
        let tmp = self.alloc_local(String::from("__destr"), rhs_ty, false, None, span);
        out.push(HirStmt::InitLocal {
            local: tmp,
            value: Some(rhs),
            span,
        });
        let tmp_expr = HirExpr {
            kind: HirExprKind::Local(tmp),
            ty: rhs_ty,
            span,
        };
        for (i, t) in targets.iter().enumerate() {
            let elem_expr = self.extract_destructure_elem(tmp_expr.clone(), rhs_ty, i, span);
            // A known element may fit a target narrower than its type,
            // whether the target is declared here or assigned to.
            let field = match self.sema.types.get(rhs_ty) {
                TypeKind::Struct(s) => s.fields.get(i).and_then(|f| f.comptime_val_idx),
                _ => None,
            };
            let elem = field
                .map(|ci| self.sema.comptime_defaults[ci].clone())
                .or_else(|| ct_elems.as_ref()?.get(i).cloned())
                .or_else(|| known[i].clone());
            let elem = elem.map(|cv| match elem_tys[i] {
                Some(dst) => self.sema.coerce_comptime(self.file, span, cv, dst),
                None => cv,
            });
            let elem_expr = match (&elem, elem_tys[i]) {
                (Some(cv), Some(dst)) if dst != elem_expr.ty => {
                    self.comptime_to_hir(cv.clone(), None, span)
                }
                _ => elem_expr,
            };
            match t {
                DestructureTarget::VarDecl {
                    is_const,
                    name,
                    align,
                    span: tspan,
                    ..
                } => {
                    let env = self.current_comptime_env();
                    let explicit_ty = tys[i];
                    let align =
                        align.and_then(|e| self.sema.resolve_align(self.file, self.cid, &env, e));
                    let ct_elem = if *is_const { elem } else { None };
                    if let Some(ref cv) = ct_elem
                        && (field.is_some()
                            || explicit_ty.is_none() && self.sema.comptime_only(cv.ty))
                    {
                        self.bind_local(name.clone(), LocalEntry::Comptime(cv.clone()));
                        continue;
                    }
                    let dst_ty = explicit_ty.unwrap_or(elem_expr.ty);
                    let val = self.coerce_hir(elem_expr, dst_ty);
                    if name == "_" {
                        out.push(HirStmt::Expr(val));
                    } else {
                        let lid = self.alloc_local(name.clone(), dst_ty, false, align, *tspan);
                        self.locals[lid.0 as usize].is_var = !*is_const;
                        self.bind_local(
                            name.clone(),
                            LocalEntry::Runtime {
                                id: lid,
                                ty: dst_ty,
                                comptime_val: ct_elem,
                            },
                        );
                        out.push(HirStmt::InitLocal {
                            local: lid,
                            value: Some(val),
                            span: *tspan,
                        });
                    }
                }
                DestructureTarget::Expr(_) => {
                    let Some(lhs_hir) = assigned[i].take() else {
                        continue;
                    };
                    let val = self.coerce_hir(elem_expr, lhs_hir.ty);
                    out.push(HirStmt::Assign {
                        lhs: lhs_hir,
                        rhs: val,
                        span,
                    });
                }
            }
        }
    }

    /// An address into comptime storage has no runtime representation.
    /// Bind it, or discard it, before converting the value to runtime HIR.
    pub(super) fn comptime_reference(&self, e: ExprId) -> bool {
        match &self.sema.files[self.file.0 as usize].ast.expr(e).kind {
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                operand,
            } => self.stores_into_comptime_var(*operand) || self.comptime_reference(*operand),
            ExprKind::Slice { base, .. } => {
                (self.stores_into_comptime_var(*base) || self.comptime_reference(*base))
                    && !self.expr_references_runtime_local(e)
            }
            ExprKind::Ident(name) => match self.lookup_local(name) {
                Some(LocalEntry::Comptime(v)) => v.val.refs_comptime_var(&self.sema.heap),
                Some(LocalEntry::ComptimeVar { slot, .. }) => self
                    .sema
                    .heap
                    .read_slot(slot)
                    .is_some_and(|v| v.refs_comptime_var(&self.sema.heap)),
                _ => false,
            },
            ExprKind::BuiltinCall { name, args } => match name.as_str() {
                "ptrCast" | "alignCast" | "constCast" | "volatileCast" | "addrSpaceCast" => {
                    args.first().is_some_and(|&e| self.comptime_reference(e))
                }
                "as" => args.get(1).is_some_and(|&e| self.comptime_reference(e)),
                _ => false,
            },
            ExprKind::Init { fields, .. } => fields.iter().any(|f| match f {
                InitField::Named { value, .. } | InitField::Positional(value) => {
                    self.comptime_reference(*value)
                }
            }),
            _ => false,
        }
    }

    /// Consume the pointer that selects a store destination once. A
    /// comptime argument may produce a runtime pointer to a global.
    fn indirect_store(
        &mut self,
        base: ExprId,
        index: Option<ExprId>,
        op: AssignOp,
        rhs: ExprId,
        span: Span,
        out: &mut Vec<HirStmt>,
    ) -> Option<HirExpr> {
        let dst = self.check_pointer_operand(base)?;
        let ty = match &dst {
            PointerOperand::Runtime(h) => h.ty,
            PointerOperand::Comptime(v, _) => v.ty,
        };
        let TypeKind::Pointer(p) = self.sema.types.get(ty).clone() else {
            self.sema
                .err(self.file, span, "cannot assign through a non-pointer");
            return None;
        };
        let child = match self.sema.types.get(p.child) {
            TypeKind::Array(a) if index.is_some() && p.size == PtrSize::One => a.child,
            _ => p.child,
        };
        let mut cv = match dst {
            PointerOperand::Runtime(h) => {
                return Some(match index {
                    Some(i) => {
                        let raw = self.check_expr(i, Some(TypeId::USIZE));
                        let index = self.coerce_hir(raw, TypeId::USIZE);
                        self.elem_hir(h, index, child, span)
                    }
                    None => HirExpr {
                        kind: HirExprKind::Deref(Box::new(h)),
                        ty: child,
                        span,
                    },
                });
            }
            PointerOperand::Comptime(cv, checked) => {
                if let Some(call) = checked {
                    out.push(HirStmt::Expr(Self::after_operand(
                        *call,
                        self.void_expr(span),
                    )));
                }
                cv
            }
        };
        if let Some(i) = index {
            let at = self.expr_span(i);
            let idx = self.eval_comptime_checked(i, Some(TypeId::USIZE), at)?;
            let n = self.sema.checked_usize(self.file, i, idx)?.as_usize()?;
            if !self.sema.check_array_index(self.file, at, ty, n) {
                return None;
            }
            let ptr_ty = self.sema.types.intern_one_ptr(child, p.is_const);
            cv = self.sema.seq_elem_ptr(&cv, n, ptr_ty)?;
        }
        let (slot, path, dst_ty, attrs) = self.sema.deref_slot(cv)?;
        if attrs.is_const {
            self.sema.err(self.file, span, "cannot assign to constant");
            return None;
        }
        let target = self.sema.compound_operand_type(op, dst_ty);
        let value = self.eval_comptime_checked(rhs, target, span)?;
        self.sema
            .store_comptime_value(self.file, span, op, (slot, path, dst_ty), value);
        None
    }

    fn check_stmt(&mut self, stmt: &Stmt, out: &mut Vec<HirStmt>) {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::VarDecl(vd) => {
                let env = self.current_comptime_env();
                let explicit_ty = vd
                    .ty
                    .and_then(|e| self.sema.eval_type_expr(self.file, self.cid, &env, e));
                let align = vd
                    .align
                    .and_then(|e| self.sema.resolve_align(self.file, self.cid, &env, e));
                let runtime_var = !vd.is_const && !vd.is_comptime;
                if let Some(t) = explicit_ty.filter(|&t| runtime_var && self.sema.comptime_only(t))
                {
                    let at = vd.ty.map_or(span, |e| self.expr_span(e));
                    self.sema.report_comptime_only_var(self.file, t, at);
                }
                let comptime_init = vd.is_const
                    && vd.init.is_some_and(|ie| {
                        matches!(
                            self.sema.files[self.file.0 as usize].ast.expr(ie).kind,
                            ExprKind::Comptime(_)
                        )
                    });
                // A branch can have one known result and still exit at run time.
                let runtime_branch = vd.is_const
                    && explicit_ty.is_some_and(comptime_number)
                    && vd.init.is_some_and(|e| {
                        self.passes_result(e, &ResultLoc::None)
                            && self.expr_references_runtime_local(e)
                    });
                let comptime_decl = vd.is_comptime
                    || comptime_init
                    || (vd.is_const && vd.init.is_some_and(|e| self.comptime_reference(e)))
                    || (vd.is_const
                        && explicit_ty.is_some_and(|t| self.points_to_comptime_data(t)))
                    || (!runtime_branch && explicit_ty.is_some_and(|t| self.sema.comptime_only(t)));
                let diags = self.sema.reports;
                let mut stop = None;
                if let Some(ie) = vd.init {
                    let (file, cid) = (self.file, self.cid);
                    (self.sema)
                        .name_reified(file, ie, |s| s.local_type_name(file, cid, ie, &vd.name));
                }
                let live = match vd.init {
                    Some(ie)
                        if (vd.is_const || comptime_decl)
                            && self.sema.is_container_expr(self.file, ie) =>
                    {
                        let env = self.current_comptime_env();
                        Some(
                            self.sema
                                .local_container(self.file, self.cid, &env, ie, &vd.name),
                        )
                    }
                    Some(ie) if comptime_decl => {
                        match self.eval_comptime_live_flow(ie, explicit_ty) {
                            Ok((value, _)) => Some(value),
                            Err(at) => {
                                stop = at;
                                None
                            }
                        }
                    }
                    _ => None,
                };
                if let Some(ie) = vd.init
                    && live
                        .as_ref()
                        .is_some_and(|cv| matches!(cv.val, ComptimeVal::RuntimeValue))
                {
                    let at = self.sema.files[self.file.0 as usize].ast.expr(ie).span;
                    self.sema
                        .err(self.file, at, "unable to resolve comptime value");
                }
                if let Some(cv) = live.filter(|cv| !matches!(cv.val, ComptimeVal::RuntimeValue)) {
                    let ty = explicit_ty.unwrap_or(cv.ty);
                    let c = self.sema.coerce_comptime(self.file, span, cv, ty);
                    if vd.is_const {
                        self.bind_local(vd.name.clone(), LocalEntry::Comptime(c));
                    } else {
                        // An undefined aggregate gets elements that stores can reach.
                        let val = if matches!(c.val, ComptimeVal::Undef) {
                            self.sema.ensure_type_fields_deep(ty);
                            default_undef_val(&self.sema.types, ty)
                        } else {
                            c.val
                        };
                        let slot = self.sema.heap.alloc(ty, val);
                        self.bind_local(vd.name.clone(), LocalEntry::ComptimeVar { slot, ty });
                    }
                    return;
                }
                // A comptime declaration whose value is unknown is reported once and
                // declares the local without analyzing its initializer again.
                let failed = comptime_decl && vd.init.is_some();
                if let Some(ie) = vd.init.filter(|_| failed)
                    && self.sema.reports == diags
                {
                    let at = self.sema.files[self.file.0 as usize].ast.expr(ie).span;
                    let msg = "unable to evaluate comptime expression";
                    self.sema.err_comptime_failed(self.file, at, msg, stop);
                }

                let mut init_hir = (vd.init)
                    .filter(|_| !failed)
                    .map(|ie| self.check_expr(ie, explicit_ty));
                // An initializer that does not complete ends the block, as an
                // expression statement of type `noreturn` does.
                if let Some(h) = init_hir.as_ref().filter(|h| h.ty == TypeId::NORETURN) {
                    out.push(HirStmt::Expr(h.clone()));
                    return;
                }
                if vd.is_const
                    && (explicit_ty.is_none() || runtime_branch)
                    && let Some(h) = init_hir.as_mut().filter(|h| constant_of(h).is_some())
                    && let Some(c) = take_constant(h)
                    && let Some(val) = match c.kind {
                        HirExprKind::Comptime(v) => Some(v),
                        ref k => literal_val(k),
                    }
                {
                    if !matches!(h.kind, HirExprKind::Void) {
                        out.push(HirStmt::Expr(core::mem::replace(h, self.void_expr(span))));
                    }
                    let cv = TypedComptime::new(c.ty, val);
                    let cv = match explicit_ty {
                        Some(t) => self.sema.coerce_comptime(self.file, span, cv, t),
                        None => cv,
                    };
                    self.bind_local(vd.name.clone(), LocalEntry::Comptime(cv));
                    return;
                }
                if let Some(h) = init_hir
                    .as_ref()
                    .filter(|_| runtime_var && explicit_ty.is_none())
                    && self.sema.comptime_only(h.ty)
                {
                    self.sema.report_comptime_only_var(self.file, h.ty, span);
                }
                let ct_val = init_hir
                    .as_ref()
                    .filter(|_| vd.is_const)
                    .and_then(|h| self.initializer_value(h));
                if let Some(cv) = ct_val.as_ref()
                    && ((explicit_ty.is_none() && self.sema.comptime_only(cv.ty))
                        || self.points_to_comptime_data(cv.ty)
                        || cv.val.refs_comptime_var(&self.sema.heap))
                {
                    if let Some(h) = init_hir.filter(|h| matches!(h.kind, HirExprKind::Block(_))) {
                        out.push(HirStmt::Expr(Self::after_operand(h, self.void_expr(span))));
                    }
                    let c = match explicit_ty {
                        Some(t) => self.sema.coerce_comptime(self.file, span, cv.clone(), t),
                        None => cv.clone(),
                    };
                    self.bind_local(vd.name.clone(), LocalEntry::Comptime(c));
                    return;
                }
                let ty = explicit_ty
                    .or_else(|| init_hir.as_ref().map(|h| h.ty))
                    .unwrap_or(TypeId::VOID);
                let changes_type = init_hir.as_ref().is_some_and(|h| h.ty != ty);

                let init_coerced = init_hir.map(|h| self.coerce_hir(h, ty));
                if vd.name == "_" {
                    if let Some(h) = init_coerced {
                        out.push(HirStmt::Expr(h));
                    }
                    return;
                }
                if self.in_naked_fn()
                    && !vd.is_const
                    && self.sema.size_of(ty) != 0
                    && !self.sema.comptime_only(ty)
                {
                    self.sema
                        .err(self.file, span, "local variable in naked function");
                }
                // A naked function has no frame for a comptime-known constant.
                if self.in_naked_fn()
                    && vd.is_const
                    && let Some(c) = ct_val.clone()
                {
                    let c = self.sema.coerce_comptime(self.file, span, c, ty);
                    self.bind_local(vd.name.clone(), LocalEntry::Comptime(c));
                    return;
                }
                let lid = self.alloc_local(vd.name.clone(), ty, false, align, span);
                self.locals[lid.0 as usize].is_var = !vd.is_const;
                let ct_coerced = ct_val.map(|c| self.sema.coerce_comptime(self.file, span, c, ty));
                let ct_coerced = ct_coerced.or_else(|| {
                    if !vd.is_const {
                        return None;
                    }
                    // A coercion can create a known value, as when an empty
                    // tuple becomes an empty slice.
                    if changes_type
                        && let Some(h) = init_coerced.as_ref()
                        && h.ty == ty
                        && let Some(cv) = self.known_operand(h)
                    {
                        return Some(cv);
                    }
                    self.sema.ensure_type_laid_out(ty);
                    one_possible_value(&self.sema.types, ty).map(|v| TypedComptime::new(ty, v))
                });
                self.bind_local(
                    vd.name.clone(),
                    LocalEntry::Runtime {
                        id: lid,
                        ty,
                        comptime_val: ct_coerced,
                    },
                );
                out.push(HirStmt::InitLocal {
                    local: lid,
                    value: init_coerced,
                    span,
                });
            }
            StmtKind::Destructure {
                targets,
                value,
                is_comptime: true,
            } => self.check_comptime_destructure(targets, *value, span),
            StmtKind::Destructure { targets, value, .. } => {
                self.check_destructure(targets, *value, span, out);
            }
            StmtKind::Assign { lhs, op, rhs } => {
                // Discard `_ = rhs;`
                if matches!(
                    &self.sema.files[self.file.0 as usize].ast.expr(*lhs).kind,
                    ExprKind::Ident(n) if n == "_"
                ) {
                    if self.comptime_reference(*rhs) {
                        self.eval_comptime_live(*rhs, None);
                        return;
                    }
                    let r = self.check_expr_rl(*rhs, &ResultLoc::Discard);
                    if !self.sema.comptime_only(r.ty) {
                        out.push(HirStmt::Expr(r));
                    }
                    return;
                }
                let indirect = match self.sema.files[self.file.0 as usize].ast.expr(*lhs).kind {
                    ExprKind::Deref(base) => Some((base, None)),
                    ExprKind::Index { base, index } => Some((base, Some(index))),
                    _ => None,
                };
                let lhs_hir = if let Some((base, index)) = indirect
                    && !self.stores_into_comptime_var(*lhs)
                    && self.comptime_var_dest(base)
                {
                    let Some(h) = self.indirect_store(base, index, *op, *rhs, span, out) else {
                        return;
                    };
                    h
                } else if self.stores_into_comptime_var(*lhs) || self.through_comptime_var_ptr(*lhs)
                {
                    let diags = self.sema.reports;
                    let slots = self.current_comptime_slots();
                    if let Err(stop) = self
                        .sema
                        .exec_comptime_stmt(self.file, self.cid, slots, stmt)
                        && self.sema.reports == diags
                    {
                        let msg = "unable to evaluate comptime expression";
                        self.sema.err_comptime_failed(self.file, span, msg, stop);
                    }
                    return;
                } else {
                    match self.check_store_place(*lhs) {
                        super::access::Place::Runtime(h) => h,
                        super::access::Place::Fixed(field) => {
                            self.store_comptime_field(*op, *rhs, field, span);
                            return;
                        }
                    }
                };
                self.check_assignable(*lhs, &lhs_hir, span);
                // `a op= b` reads and writes one place: its operands run once.
                let lhs_hir = match op {
                    AssignOp::Assign => lhs_hir,
                    _ => self.stable_place(lhs_hir, out),
                };
                let dst_ty = lhs_hir.ty;
                let final_rhs = match op.binary() {
                    None => {
                        let rhs_hir = self.check_expr(*rhs, Some(dst_ty));
                        self.coerce_hir(rhs_hir, dst_ty)
                    }
                    Some(bop) => {
                        let rty = self.sema.compound_operand_type(*op, dst_ty);
                        let rv = self.check_expr(*rhs, rty);
                        let rv = match rty {
                            Some(t) => self.coerce_hir(rv, t),
                            None => rv,
                        };
                        let l = (lhs_hir.clone(), *lhs);
                        let res = self.binary_operation(bop, l, (rv, *rhs), span);
                        self.coerce_hir(res, dst_ty)
                    }
                };
                out.push(HirStmt::Assign {
                    lhs: lhs_hir,
                    rhs: final_rhs,
                    span,
                });
            }
            StmtKind::Expr(e) | StmtKind::NoSuspend(e) => {
                let h = self.check_stmt_expr(*e);
                out.push(HirStmt::Expr(h));
            }
            StmtKind::Comptime(e) => match self.check_comptime_transfer(*e) {
                Some(h) => out.push(HirStmt::Expr(h)),
                None => {
                    if let Some((cv, true)) = self.eval_comptime_checked_flow(*e, None, span) {
                        let ret = self.comptime_return(cv, span);
                        out.push(HirStmt::Expr(ret));
                    }
                }
            },
            StmtKind::Defer { body } => {
                if let Some(s) = self.scopes.last_mut() {
                    s.cleanups.push(DeferItem::Defer(*body));
                }
            }
            StmtKind::ErrDefer { capture, body } => {
                if let Some(s) = self.scopes.last_mut() {
                    s.cleanups.push(DeferItem::ErrDefer {
                        capture: capture.as_ref().map(|c| c.name.clone()),
                        body: *body,
                    });
                }
            }
        }
    }

    /// `comptime a, var b, const c = rhs;`: the value is comptime-known, each
    /// `var` is a comptime variable, and each stored-to expression a comptime one.
    fn check_comptime_destructure(
        &mut self,
        targets: &[DestructureTarget],
        value: ExprId,
        span: Span,
    ) {
        let Some(rhs) = self.eval_comptime_live(value, None) else {
            self.sema
                .err(self.file, span, "unable to resolve comptime value");
            return;
        };
        self.sema.ensure_fields(rhs.ty);
        let elems = self.sema.extract_val_list(&rhs.val).unwrap_or_default();
        for (i, t) in targets.iter().enumerate() {
            let ety = match self.sema.types.get(rhs.ty) {
                TypeKind::Struct(s) => s.fields.get(i).map_or(TypeId::COMPTIME_INT, |f| f.ty),
                TypeKind::Array(a) => a.child,
                TypeKind::Vector(v) => v.child,
                _ => TypeId::COMPTIME_INT,
            };
            let ev = TypedComptime::new(ety, elems.get(i).cloned().unwrap_or(ComptimeVal::Undef));
            match t {
                DestructureTarget::VarDecl { name, .. } if name == "_" => {}
                DestructureTarget::VarDecl {
                    is_const,
                    name,
                    ty,
                    span: tspan,
                    ..
                } => {
                    let env = self.current_comptime_env();
                    let dst_ty = ty
                        .and_then(|e| self.sema.eval_type_expr(self.file, self.cid, &env, e))
                        .unwrap_or(ety);
                    let c = self.sema.coerce_comptime(self.file, *tspan, ev, dst_ty);
                    let entry = if *is_const {
                        LocalEntry::Comptime(c)
                    } else {
                        let slot = self.sema.heap.alloc(dst_ty, c.val);
                        LocalEntry::ComptimeVar { slot, ty: dst_ty }
                    };
                    self.bind_local(name.clone(), entry);
                }
                DestructureTarget::Expr(le) => {
                    let ast = &self.sema.files[self.file.0 as usize].ast;
                    let le_span = ast.expr(*le).span;
                    if matches!(&ast.expr(*le).kind, ExprKind::Ident(n) if n == "_") {
                        continue;
                    }
                    let slots = self.current_comptime_slots();
                    if !self
                        .sema
                        .store_comptime_lvalue(self.file, self.cid, slots, *le, ev)
                    {
                        self.sema.err(
                            self.file,
                            le_span,
                            "unable to evaluate comptime expression: store to a runtime value",
                        );
                    }
                }
            }
        }
    }

    /// A tuple coerced to another tuple type field by field, as Zig's
    /// `coerceTupleToTuple`: a comptime field of `dst` takes only its own
    /// value, and a field the source lacks must be one.
    pub(super) fn coerce_tuple_to_tuple(
        &mut self,
        expr: HirExpr,
        src: &StructInfo,
        dst: &StructInfo,
        dst_ty: TypeId,
    ) -> HirExpr {
        let (span, src_ty) = (expr.span, expr.ty);
        if src.fields.len() > dst.fields.len() {
            self.sema.err_coercion(self.file, span, src_ty, dst_ty);
            return expr;
        }
        let tmp = self.alloc_local(String::from("__tuple"), src_ty, false, None, span);
        let base = HirExpr {
            kind: HirExprKind::Local(tmp),
            ty: src_ty,
            span,
        };
        let mut inits = Vec::new();
        for (i, df) in dst.fields.iter().enumerate() {
            let want = df.comptime_val_idx.filter(|_| df.is_comptime);
            let want = want.map(|ci| self.sema.comptime_defaults[ci].clone());
            if i >= src.fields.len() {
                if want.is_none() {
                    self.sema
                        .err(self.file, span, format!("missing tuple field: {i}"));
                }
                continue;
            }
            let Some(want) = want else {
                let elem = self.struct_field_read(base.clone(), src, i, span);
                inits.push((i, self.coerce_hir(elem, df.ty)));
                continue;
            };
            let sf = &src.fields[i];
            let have = sf.comptime_val_idx.filter(|_| sf.is_comptime);
            let have = have.map(|ci| self.sema.comptime_defaults[ci].clone());
            match have.map(|h| self.sema.coerce_comptime(self.file, span, h, df.ty)) {
                Some(h) if h.val.to_key() == want.val.to_key() => {}
                Some(_) => {
                    let msg = "value stored in comptime field does not match the default value of the field";
                    self.sema.err(self.file, span, msg);
                }
                None => self
                    .sema
                    .err(self.file, span, "unable to resolve comptime value"),
            }
        }
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![HirStmt::InitLocal {
                    local: tmp,
                    value: Some(expr),
                    span,
                }],
                result: Some(Box::new(HirExpr {
                    kind: HirExprKind::StructInit(inits),
                    ty: dst_ty,
                    span,
                })),
                ty: dst_ty,
                span,
            }),
            ty: dst_ty,
            span,
        }
    }

    /// The value `rhs` stores in element `i` of the tuple it yields when it
    /// is a constant with no run-time control flow before it: reached through
    /// block results and the one `break` to a labeled block, as Zig keeps a
    /// `const` comptime-known whose one store is.
    fn known_tuple_elem(&self, rhs: &HirExpr, i: usize) -> Option<TypedComptime> {
        if let TypeKind::Struct(s) = self.sema.types.get(rhs.ty)
            && let Some(f) = s.fields.get(i).filter(|f| f.is_comptime)
        {
            return f
                .comptime_val_idx
                .map(|ci| self.sema.comptime_defaults[ci].clone());
        }
        match &rhs.kind {
            HirExprKind::Block(b) => match (&b.result, b.label) {
                (Some(r), _) => self.known_tuple_elem(r, i),
                (None, Some(l)) if self.sole_break_labels.contains(&l) => match b.stmts.last() {
                    Some(HirStmt::Expr(HirExpr {
                        kind:
                            HirExprKind::Break {
                                label,
                                value: Some(v),
                            },
                        ..
                    })) if *label == l => self.known_tuple_elem(v, i),
                    _ => None,
                },
                _ => None,
            },
            HirExprKind::StructInit(inits) => {
                let (_, e) = inits.iter().find(|(j, _)| *j == i)?;
                Some(TypedComptime::new(e.ty, literal_val(&e.kind)?))
            }
            _ => None,
        }
    }

    /// A destructured branch or `break` operand as a tuple. Coerce each
    /// typed target before joining branches, while a known element of
    /// the selected array, vector or tuple can still be recovered.
    pub(super) fn destructure_elems(&mut self, h: HirExpr, tys: &[Option<TypeId>]) -> HirExpr {
        let (span, ty) = (h.span, h.ty);
        let n = tys.len();
        let elem = match self.sema.types.get(ty) {
            TypeKind::Array(a) if a.len == n as u64 => a.child,
            TypeKind::Vector(v) if v.len as usize == n => v.child,
            TypeKind::Struct(s) if s.is_tuple && s.fields.len() == n => {
                if tys.iter().all(Option::is_some)
                    || tys
                        .iter()
                        .zip(&s.fields)
                        .any(|(t, f)| t.is_some_and(|t| t != f.ty))
                {
                    let fields: Vec<_> = tys
                        .iter()
                        .zip(&s.fields)
                        .map(|(t, f)| t.unwrap_or(f.ty))
                        .collect();
                    let tuple = self.sema.tuple_of(&fields);
                    return self.coerce_hir(h, tuple);
                }
                return h;
            }
            _ => return h,
        };
        let fields: Vec<_> = tys.iter().map(|t| t.unwrap_or(elem)).collect();
        let known = if fields.iter().any(|&t| t != elem) {
            self.known_operand(&h).and_then(|v| self.sema.seq_elems(&v))
        } else {
            None
        };
        let tmp = self.alloc_local(String::from("__destr_elems"), ty, false, None, span);
        let base = HirExpr {
            kind: HirExprKind::Local(tmp),
            ty,
            span,
        };
        let inits = fields
            .iter()
            .enumerate()
            .map(|(i, &dst)| {
                let v = match known.as_ref().and_then(|elems| elems.get(i)) {
                    Some(v) if dst != elem => {
                        let cv = TypedComptime::new(elem, v.clone());
                        self.comptime_to_hir(cv, Some(dst), span)
                    }
                    _ => self.extract_destructure_elem(base.clone(), ty, i, span),
                };
                (i, self.coerce_hir(v, dst))
            })
            .collect();
        let tuple = self.sema.tuple_of(&fields);
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![HirStmt::InitLocal {
                    local: tmp,
                    value: Some(h),
                    span,
                }],
                result: Some(Box::new(HirExpr {
                    kind: HirExprKind::StructInit(inits),
                    ty: tuple,
                    span,
                })),
                ty: tuple,
                span,
            }),
            ty: tuple,
            span,
        }
    }

    pub(super) fn extract_destructure_elem(
        &mut self,
        base: HirExpr,
        base_ty: TypeId,
        idx: usize,
        span: Span,
    ) -> HirExpr {
        self.sema.ensure_fields(base_ty);
        match self.sema.types.get(base_ty).clone() {
            TypeKind::Struct(s) => self.struct_field_read(base, &s, idx, span),
            TypeKind::Array(a) => {
                let at = HirExpr {
                    kind: HirExprKind::Int(idx as i128),
                    ty: TypeId::USIZE,
                    span,
                };
                self.elem_hir(base, at, a.child, span)
            }
            TypeKind::Vector(v) => {
                let at = HirExpr {
                    kind: HirExprKind::Int(idx as i128),
                    ty: TypeId::USIZE,
                    span,
                };
                self.elem_hir(base, at, v.child, span)
            }
            _ => base,
        }
    }
}
