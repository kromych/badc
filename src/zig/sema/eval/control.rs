//! Statement flow, branching, loops, and switch captures.

use super::super::comptime_val::*;
use super::super::layout::LayoutReason;
use super::super::{ComptimePlace, ComptimeSwitch, Peer, ResultLoc, Sema};
use super::{DeferItem, EvalFlow, EvalFrame, LocalSlot};
use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

impl Sema {
    pub(super) fn eval_comptime_block(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        label: Option<&str>,
        stmts: &[StmtId],
    ) -> EvalFlow {
        frame.push_scope();
        let mut flow = EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
        for &sid in stmts {
            let stmt = self.files[file.0 as usize].ast.stmt(sid).clone();
            flow = self.eval_comptime_stmt(file, cid, frame, &stmt);
            match &flow {
                EvalFlow::Value(_) => {}
                EvalFlow::Break {
                    label: bl,
                    value: bv,
                } => {
                    if label.is_some() && bl.as_deref() == label {
                        flow = EvalFlow::Value(bv.clone());
                    }
                    break;
                }
                _ => break,
            }
        }
        let cleanups = frame.take_cleanups();
        let mut failed = false;
        let ret_err_code = match &flow {
            EvalFlow::Return(v) => match &v.val {
                ComptimeVal::Error(c) | ComptimeVal::ErrorUnion(Err(c)) => Some(*c),
                _ => None,
            },
            _ => None,
        };
        for item in cleanups.into_iter().rev() {
            match item {
                DeferItem::Defer(d) => {
                    let r = self.eval_expr_flow(file, cid, frame, d, None);
                    if matches!(self.used_result(file, d, r), EvalFlow::Err) {
                        failed = true;
                        break;
                    }
                }
                DeferItem::ErrDefer { capture, body } => {
                    if let Some(code) = ret_err_code {
                        frame.push_scope();
                        if let Some(cname) = capture {
                            frame.insert(
                                cname,
                                LocalSlot::Const(TypedComptime::new(
                                    TypeId::ANYERROR,
                                    ComptimeVal::Error(code),
                                )),
                            );
                        }
                        let r = self.eval_expr_flow(file, cid, frame, body, None);
                        frame.pop_scope();
                        if matches!(self.used_result(file, body, r), EvalFlow::Err) {
                            failed = true;
                            break;
                        }
                    }
                }
            }
        }
        frame.pop_scope();
        if failed {
            return EvalFlow::Err;
        }
        flow
    }

    pub(super) fn eval_comptime_stmt(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        stmt: &Stmt,
    ) -> EvalFlow {
        match &stmt.kind {
            StmtKind::VarDecl(vd) => {
                let env = frame.env();
                let explicit_ty = vd.ty.and_then(|e| self.eval_type_expr(file, cid, &env, e));
                let align = vd
                    .align
                    .and_then(|e| self.resolve_align(file, cid, &env, e));
                // Zig allocates a variable, and a constant whose initializer
                // takes it as its result location.
                let alloc = !vd.is_const || vd.init.is_some_and(|ie| self.is_init_expr(file, ie));
                let reason = match vd.is_const {
                    true => LayoutReason::Constant,
                    false => LayoutReason::Variable,
                };
                if let Some(t) = explicit_ty.filter(|_| alloc)
                    && !self.ensure_layout_resolved(file, stmt.span, t, reason)
                {
                    return EvalFlow::Err;
                }
                if let Some(ie) = vd.init {
                    self.name_local_container(file, cid, stmt.span, ie, &vd.name);
                }
                let val = if let Some(ie) = vd.init {
                    match self.eval_expr_flow(file, cid, frame, ie, explicit_ty) {
                        EvalFlow::Value(v) => v,
                        other => return other,
                    }
                } else {
                    TypedComptime::new(explicit_ty.unwrap_or(TypeId::VOID), ComptimeVal::Undef)
                };
                let ty = explicit_ty.unwrap_or(val.ty);
                let coerced = self.coerce_comptime(file, stmt.span, val, ty);
                let init_val = if matches!(coerced.val, ComptimeVal::Undef) && !vd.is_const {
                    self.ensure_type_fields_deep(ty);
                    default_undef_val(&self.types, ty)
                } else {
                    coerced.val
                };
                if vd.is_const {
                    frame.insert(
                        vd.name.clone(),
                        LocalSlot::Const(TypedComptime::new(ty, init_val)),
                    );
                } else {
                    let slot = self.heap.alloc(ty, init_val);
                    if let Some(a) = align {
                        self.heap.set_align(slot, a);
                    }
                    frame.insert(vd.name.clone(), LocalSlot::Var { slot, ty });
                }
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            StmtKind::Destructure { targets, value, .. } => {
                let rhs = match self.eval_expr_flow(file, cid, frame, *value, None) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                self.ensure_fields(rhs.ty);
                let elems = self.extract_val_list(&rhs.val).unwrap_or_default();
                for (i, t) in targets.iter().enumerate() {
                    let ev = elems.get(i).cloned().unwrap_or(ComptimeVal::Undef);
                    let ety = match self.types.get(rhs.ty) {
                        TypeKind::Struct(s) => s
                            .fields
                            .get(i)
                            .map(|f| f.ty)
                            .unwrap_or(TypeId::COMPTIME_INT),
                        TypeKind::Array(a) => a.child,
                        TypeKind::Vector(v) => v.child,
                        _ => TypeId::COMPTIME_INT,
                    };
                    match t {
                        DestructureTarget::VarDecl {
                            is_const, name, ty, ..
                        } => {
                            let env = frame.env();
                            let dst_ty = ty
                                .and_then(|e| self.eval_type_expr(file, cid, &env, e))
                                .unwrap_or(ety);
                            let c = self.coerce_comptime(
                                file,
                                stmt.span,
                                TypedComptime::new(ety, ev),
                                dst_ty,
                            );
                            if *is_const {
                                frame.insert(name.clone(), LocalSlot::Const(c));
                            } else {
                                let slot = self.heap.alloc(dst_ty, c.val);
                                frame.insert(name.clone(), LocalSlot::Var { slot, ty: dst_ty });
                            }
                        }
                        DestructureTarget::Expr(le) => {
                            if matches!(
                                &self.files[file.0 as usize].ast.expr(*le).kind,
                                ExprKind::Ident(n) if n == "_"
                            ) {
                                continue;
                            }
                            let Some((slot, path, dst_ty)) =
                                self.comptime_store_place(file, cid, frame, *le)
                            else {
                                return EvalFlow::Err;
                            };
                            let c = self.coerce_comptime(
                                file,
                                stmt.span,
                                TypedComptime::new(ety, ev),
                                dst_ty,
                            );
                            self.heap.write_path(&self.types, slot, &path, c.val);
                        }
                    }
                }
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            StmtKind::Assign { lhs, op, rhs } => {
                // Discard `_ = rhs;`
                if matches!(
                    &self.files[file.0 as usize].ast.expr(*lhs).kind,
                    ExprKind::Ident(n) if n == "_"
                ) {
                    return match self.eval_expr_flow(file, cid, frame, *rhs, None) {
                        EvalFlow::Value(v) => {
                            let span = self.files[file.0 as usize].ast.expr(*rhs).span;
                            if !self.ensure_result_non_error(file, span, v.ty) {
                                return EvalFlow::Err;
                            }
                            EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                        }
                        other => other,
                    };
                }
                let Some((slot, path, dst_ty)) = self.comptime_store_place(file, cid, frame, *lhs)
                else {
                    return EvalFlow::Err;
                };
                let rhs_ty = self.compound_operand_type(*op, dst_ty);
                let rhs_val = match self.eval_expr_flow(file, cid, frame, *rhs, rhs_ty) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                let cur = self
                    .heap
                    .read_path(&self.types, slot, &path)
                    .unwrap_or(ComptimeVal::Undef);
                let Some(new_val) =
                    self.apply_comptime_compound_op(file, stmt.span, *op, dst_ty, cur, rhs_val)
                else {
                    return EvalFlow::Err;
                };
                self.heap.write_path(&self.types, slot, &path, new_val);
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            StmtKind::Comptime(e) => {
                self.full_comptime_scope(|s| s.eval_expr_flow(file, cid, frame, *e, None))
            }
            StmtKind::Expr(e) | StmtKind::NoSuspend(e) => {
                let flow = self.eval_flow_in(file, cid, frame, *e, &ResultLoc::None, true);
                self.used_result(file, *e, flow)
            }
            StmtKind::Defer { body } => {
                if let Some(c) = frame.cleanups.last_mut() {
                    c.push(DeferItem::Defer(*body));
                }
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            StmtKind::ErrDefer { capture, body } => {
                if let Some(c) = frame.cleanups.last_mut() {
                    c.push(DeferItem::ErrDefer {
                        capture: capture.as_ref().map(|c| c.name.clone()),
                        body: *body,
                    });
                }
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
        }
    }

    /// `cur op= rhs` for a destination of type `ty`: `rhs` coerced to its
    /// result type, then the operator.
    pub(crate) fn apply_comptime_compound_op(
        &mut self,
        file: FileId,
        span: Span,
        op: AssignOp,
        ty: TypeId,
        cur: ComptimeVal,
        rhs: TypedComptime,
    ) -> Option<ComptimeVal> {
        let Some(bop) = op.binary() else {
            return Some(self.coerce_comptime(file, span, rhs, ty).val);
        };
        let rhs = match self.compound_operand_type(op, ty) {
            Some(t) => self.coerce_comptime(file, span, rhs, t),
            None => rhs,
        };
        match self.eval_binary_values(file, span, bop, TypedComptime::new(ty, cur), rhs) {
            EvalFlow::Value(v) => Some(self.coerce_comptime(file, span, v, ty).val),
            _ => None,
        }
    }

    /// The captures select the condition form before the value can choose
    /// a branch, including when the condition is known at comptime.
    pub(in crate::zig::sema) fn check_condition(
        &mut self,
        file: FileId,
        cond: ExprId,
        ty: TypeId,
        capture: Option<&Capture>,
        else_capture: Option<&Capture>,
    ) -> bool {
        let at = self.files[file.0 as usize].ast.expr(cond).span;
        let want = match (capture, else_capture, self.types.get(ty)) {
            (_, _, TypeKind::NoReturn) => return true,
            (None, Some(_), TypeKind::ErrorUnion { payload, .. })
                if !matches!(*payload, TypeId::VOID | TypeId::NORETURN) =>
            {
                self.err(file, at, "error union payload is ignored");
                return false;
            }
            (_, Some(_), TypeKind::ErrorUnion { .. }) => return true,
            (_, Some(_), _) => "error union type",
            (Some(_), None, TypeKind::Optional(_) | TypeKind::Null) => return true,
            (Some(_), None, _) if self.types.is_c_ptr(ty) => return true,
            (Some(_), None, _) => "optional type",
            (None, None, TypeKind::Bool) => return true,
            (None, None, _) => "type `bool`",
        };
        let found = self.types.type_name(ty);
        self.err(file, at, format!("expected {want}, found `{found}`"));
        false
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_comptime_if(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        cond: ExprId,
        capture: Option<&Capture>,
        then_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        by_ref: bool,
    ) -> EvalFlow {
        let branch = |s: &mut Self, frame: &mut EvalFrame, e| {
            if by_ref {
                s.eval_addr_of(file, cid, frame, e, rl.ty())
            } else {
                s.eval_flow_in(file, cid, frame, e, rl, false)
            }
        };
        let cv = match self.eval_expr_flow(file, cid, frame, cond, None) {
            EvalFlow::Value(v) => self.null_tested(v),
            other => return other,
        };
        if !self.check_condition(file, cond, cv.ty, capture, else_capture) {
            return EvalFlow::Err;
        }
        let cv = self.capture_condition(cv, capture);
        if self.typeof_operand && matches!(cv.val, ComptimeVal::RuntimeValue) {
            let branches = [(Some(then_expr), capture), (else_expr, else_capture)];
            return self.typeof_branches(file, cid, frame, cv.ty, &branches, rl.ty());
        }
        if self.runtime_cond(file, cond, &cv) {
            return EvalFlow::Err;
        }
        match self.types.get(cv.ty).clone() {
            // `null` holds no payload.
            TypeKind::Null if capture.is_some() => match else_expr {
                Some(ee) => branch(self, frame, ee),
                None => EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void)),
            },
            TypeKind::Optional(inner_ty) => match cv.val {
                ComptimeVal::Optional(Some(inner)) => {
                    frame.push_scope();
                    if let Some(cap) = capture {
                        let step = (cv.ty, Some(ComptimePathStep::Payload));
                        let place = (cap.is_ptr)
                            .then(|| self.operand_place(file, cid, frame, cond))
                            .flatten();
                        let bound = self.bind_payload(cap.is_ptr, place, step, inner_ty, *inner);
                        frame.insert(cap.name.clone(), LocalSlot::Const(bound));
                    }
                    let r = branch(self, frame, then_expr);
                    frame.pop_scope();
                    r
                }
                _ => {
                    if let Some(ee) = else_expr {
                        branch(self, frame, ee)
                    } else {
                        EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                    }
                }
            },
            TypeKind::ErrorUnion { payload, err } => match cv.val {
                ComptimeVal::ErrorUnion(Ok(inner)) => {
                    frame.push_scope();
                    if let Some(cap) = capture {
                        let step = (cv.ty, Some(ComptimePathStep::Payload));
                        let place = (cap.is_ptr)
                            .then(|| self.operand_place(file, cid, frame, cond))
                            .flatten();
                        let bound = self.bind_payload(cap.is_ptr, place, step, payload, *inner);
                        frame.insert(cap.name.clone(), LocalSlot::Const(bound));
                    }
                    let r = branch(self, frame, then_expr);
                    frame.pop_scope();
                    r
                }
                ComptimeVal::ErrorUnion(Err(code)) => {
                    if let Some(ee) = else_expr {
                        frame.push_scope();
                        if let Some(ec) = else_capture {
                            frame.insert(
                                ec.name.clone(),
                                LocalSlot::Const(TypedComptime::new(err, ComptimeVal::Error(code))),
                            );
                        }
                        let r = branch(self, frame, ee);
                        frame.pop_scope();
                        r
                    } else {
                        EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                    }
                }
                _ => EvalFlow::Err,
            },
            _ => {
                let cspan = self.files[file.0 as usize].ast.expr(cond).span;
                let Some(taken) = self.comptime_cond(file, cspan, &cv) else {
                    return EvalFlow::Err;
                };
                if taken {
                    branch(self, frame, then_expr)
                } else if let Some(ee) = else_expr {
                    branch(self, frame, ee)
                } else {
                    EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                }
            }
        }
    }

    /// The type of an @TypeOf operand `if` on a run-time condition: the peer
    /// type of its branches, each analyzed with its capture bound to a run-time
    /// value of the payload or error type.
    fn typeof_branches(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        cond_ty: TypeId,
        branches: &[(Option<ExprId>, Option<&Capture>); 2],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let (then_ty, else_ty) = match self.types.get(cond_ty) {
            TypeKind::Optional(inner) => (*inner, TypeId::VOID),
            TypeKind::ErrorUnion { err, payload } => (*payload, *err),
            _ => (TypeId::VOID, TypeId::VOID),
        };
        let mut res: Peer = (TypeId::NORETURN, None);
        for (&(body, cap), cap_ty) in branches.iter().zip([then_ty, else_ty]) {
            frame.push_scope();
            if let Some(cap) = cap {
                let ty = if cap.is_ptr {
                    self.types.intern_one_ptr(cap_ty, false)
                } else {
                    cap_ty
                };
                let v = TypedComptime::new(ty, ComptimeVal::RuntimeValue);
                frame.insert(cap.name.clone(), LocalSlot::Const(v));
            }
            let flow = match body {
                Some(body) => self.eval_expr_flow(file, cid, frame, body, target_ty),
                None => EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void)),
            };
            frame.pop_scope();
            let at = body.map(|b| self.files[file.0 as usize].ast.expr(b).span);
            match flow {
                EvalFlow::Value(v) if res.0 == TypeId::NORETURN => res = (v.ty, at),
                EvalFlow::Value(v) => {
                    let span = at.or(res.1).unwrap_or_default();
                    res.0 = self.peer_type_at(file, span, res, (v.ty, at));
                }
                EvalFlow::Err => return EvalFlow::Err,
                _ => {}
            }
        }
        EvalFlow::Value(TypedComptime::new(res.0, ComptimeVal::RuntimeValue))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_comptime_while(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        label: Option<&str>,
        cond: ExprId,
        capture: Option<&Capture>,
        cont: Option<ExprId>,
        body: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        target_ty: Option<TypeId>,
        is_statement: bool,
    ) -> EvalFlow {
        loop {
            self.eval_steps += 1;
            if self.eval_steps > self.eval_quota {
                let span = self.files[file.0 as usize].ast.expr(cond).span;
                self.err(file, span, "comptime evaluation exceeded branch quota");
                return EvalFlow::Err;
            }
            let cv = match self.eval_expr_flow(file, cid, frame, cond, None) {
                EvalFlow::Value(v) => self.null_tested(v),
                other => return other,
            };
            if !self.check_condition(file, cond, cv.ty, capture, else_capture) {
                return EvalFlow::Err;
            }
            let cv = self.capture_condition(cv, capture);
            if self.runtime_cond(file, cond, &cv) {
                return EvalFlow::Err;
            }
            let (keep_going, cap_val, err_code) = match self.types.get(cv.ty).clone() {
                TypeKind::Optional(inner_ty) => match cv.val {
                    ComptimeVal::Optional(Some(v)) => {
                        (true, Some(TypedComptime::new(inner_ty, *v)), None)
                    }
                    _ => (false, None, None),
                },
                TypeKind::ErrorUnion { payload, .. } => match cv.val {
                    ComptimeVal::ErrorUnion(Ok(v)) => {
                        (true, Some(TypedComptime::new(payload, *v)), None)
                    }
                    ComptimeVal::ErrorUnion(Err(c)) => (false, None, Some(c)),
                    _ => (false, None, None),
                },
                _ => {
                    let cspan = self.files[file.0 as usize].ast.expr(cond).span;
                    match self.comptime_cond(file, cspan, &cv) {
                        Some(b) => (b, None, None),
                        None => return EvalFlow::Err,
                    }
                }
            };
            if !keep_going {
                if let Some(ee) = else_expr {
                    frame.push_scope();
                    if let (Some(ec), Some(code)) = (else_capture, err_code) {
                        frame.insert(
                            ec.name.clone(),
                            LocalSlot::Const(TypedComptime::new(
                                TypeId::ANYERROR,
                                ComptimeVal::Error(code),
                            )),
                        );
                    }
                    let r = self.eval_expr_flow(file, cid, frame, ee, target_ty);
                    frame.pop_scope();
                    return self.else_result(file, ee, r, is_statement);
                }
                return EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
            }
            frame.push_scope();
            if let (Some(cap), Some(val)) = (capture, cap_val) {
                frame.insert(cap.name.clone(), LocalSlot::Const(val));
            }
            let bf = self.eval_expr_flow(file, cid, frame, body, None);
            let bf = self.used_result(file, body, bf);
            frame.pop_scope();
            match bf {
                EvalFlow::Value(_) => {}
                EvalFlow::Continue { label: cl, .. } => {
                    if cl.is_some() && cl.as_deref() != label {
                        return EvalFlow::Continue {
                            label: cl,
                            value: None,
                        };
                    }
                }
                EvalFlow::Break { label: bl, value } => {
                    if bl.is_none() || bl.as_deref() == label {
                        return EvalFlow::Value(value);
                    }
                    return EvalFlow::Break { label: bl, value };
                }
                other => return other,
            }
            if let Some(ce) = cont {
                let cf = self.eval_expr_flow(file, cid, frame, ce, None);
                match self.used_result(file, ce, cf) {
                    EvalFlow::Value(_) => {}
                    other => return other,
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_comptime_for(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        label: Option<&str>,
        inputs: &[ForInput],
        captures: &[Capture],
        body: ExprId,
        else_expr: Option<ExprId>,
        target_ty: Option<TypeId>,
        is_statement: bool,
    ) -> EvalFlow {
        enum IterSrc {
            List {
                elems: Vec<(ComptimeVal, TypeId)>,
                slot_base: Option<(u32, Vec<ComptimePathStep>, usize)>,
            },
            Range {
                start: usize,
            },
        }
        let mut sources = Vec::with_capacity(inputs.len());
        let mut len: Option<usize> = None;
        for inp in inputs {
            match inp {
                ForInput::Range { start, end } => {
                    let s = match self.eval_usize_operand(file, cid, frame, *start) {
                        EvalFlow::Value(v) => match v.as_usize() {
                            Some(n) => n,
                            None => return EvalFlow::Err,
                        },
                        other => return other,
                    };
                    let e = match end {
                        Some(ee) => match self.eval_usize_operand(file, cid, frame, *ee) {
                            EvalFlow::Value(v) => match v.as_usize() {
                                Some(n) => Some(n),
                                None => return EvalFlow::Err,
                            },
                            other => return other,
                        },
                        None => None,
                    };
                    if let Some(ev) = e {
                        len =
                            Some(len.map_or(ev.saturating_sub(s), |l| l.min(ev.saturating_sub(s))));
                    }
                    sources.push(IterSrc::Range { start: s });
                }
                ForInput::Expr(e) => {
                    let v = match self.eval_expr_flow(file, cid, frame, *e, None) {
                        EvalFlow::Value(v) => v,
                        other => return other,
                    };
                    self.ensure_fields(v.ty);
                    let elems = self.seq_elems(&v).unwrap_or_default();
                    let (typed_elems, _) = self.typed_seq_elems(v.ty, elems);
                    let slot_base = match &v.val {
                        ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset })
                        | ComptimeVal::Slice {
                            ptr: ComptimePtr::Slot { slot, path, offset },
                            ..
                        } => Some((*slot, path.clone(), *offset)),
                        _ => None,
                    };
                    len = Some(len.map_or(typed_elems.len(), |l| l.min(typed_elems.len())));
                    sources.push(IterSrc::List {
                        elems: typed_elems,
                        slot_base,
                    });
                }
            }
        }
        let count = len.unwrap_or(0);
        for i in 0..count {
            self.eval_steps += 1;
            if self.eval_steps > self.eval_quota {
                let span = self.files[file.0 as usize].ast.expr(body).span;
                self.err(file, span, "comptime evaluation exceeded branch quota");
                return EvalFlow::Err;
            }
            frame.push_scope();
            for (src, cap) in sources.iter().zip(captures.iter()) {
                if cap.name == "_" {
                    continue;
                }
                let val = match src {
                    IterSrc::Range { start, .. } => {
                        TypedComptime::new(TypeId::USIZE, ComptimeVal::Int((start + i) as i128))
                    }
                    IterSrc::List { elems, slot_base } => {
                        let (ev, elem_ty) = elems
                            .get(i)
                            .cloned()
                            .unwrap_or((ComptimeVal::Undef, TypeId::VOID));
                        if let Some((slot, base_path, base_off)) = slot_base {
                            let mut p = base_path.clone();
                            p.push(ComptimePathStep::Index(base_off + i));
                            if cap.is_ptr {
                                let pty = self.types.intern_one_ptr(elem_ty, false);
                                TypedComptime::new(
                                    pty,
                                    ComptimeVal::Ptr(ComptimePtr::Slot {
                                        slot: *slot,
                                        path: p,
                                        offset: 0,
                                    }),
                                )
                            } else {
                                let live =
                                    self.heap.read_path(&self.types, *slot, &p).unwrap_or(ev);
                                TypedComptime::new(elem_ty, live)
                            }
                        } else if cap.is_ptr {
                            let pty = self.types.intern_one_ptr(elem_ty, true);
                            TypedComptime::new(
                                pty,
                                ComptimeVal::Ptr(ComptimePtr::Const {
                                    val: Box::new(ev),
                                    ty: elem_ty,
                                }),
                            )
                        } else {
                            TypedComptime::new(elem_ty, ev)
                        }
                    }
                };
                frame.insert(cap.name.clone(), LocalSlot::Const(val));
            }
            let bf = self.eval_expr_flow(file, cid, frame, body, None);
            let bf = self.used_result(file, body, bf);
            frame.pop_scope();
            match bf {
                EvalFlow::Value(_) => {}
                EvalFlow::Continue { label: cl, .. } => {
                    if cl.is_some() && cl.as_deref() != label {
                        return EvalFlow::Continue {
                            label: cl,
                            value: None,
                        };
                    }
                }
                EvalFlow::Break { label: bl, value } => {
                    if bl.is_none() || bl.as_deref() == label {
                        return EvalFlow::Value(value);
                    }
                    return EvalFlow::Break { label: bl, value };
                }
                other => return other,
            }
        }
        if let Some(ee) = else_expr {
            let r = self.eval_expr_flow(file, cid, frame, ee, target_ty);
            self.else_result(file, ee, r, is_statement)
        } else {
            EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
        }
    }

    /// The flow of a loop's `else` branch `e`, whose value a loop statement
    /// does not use.
    fn else_result(
        &mut self,
        file: FileId,
        e: ExprId,
        r: EvalFlow,
        is_statement: bool,
    ) -> EvalFlow {
        match is_statement {
            true => self.used_result(file, e, r),
            false => r,
        }
    }

    /// `flow`, failed when it is the value of `e` and not `void` or
    /// `noreturn`: `e` is a statement, a loop body or continue expression,
    /// or a `defer` body, whose value is not used.
    fn used_result(&mut self, file: FileId, e: ExprId, flow: EvalFlow) -> EvalFlow {
        match flow {
            EvalFlow::Value(v) => {
                let span = self.files[file.0 as usize].ast.expr(e).span;
                match self.ensure_result_used(file, span, v.ty) {
                    true => EvalFlow::Value(v),
                    false => EvalFlow::Err,
                }
            }
            other => other,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_comptime_switch(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        label: Option<&str>,
        cond_expr: ExprId,
        prongs: &[SwitchProng],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let mut cur_cond = match self.eval_expr_flow(file, cid, frame, cond_expr, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        let mut place = self.operand_place(file, cid, frame, cond_expr);
        let Some(label) = label else {
            return self.eval_switch_prongs(
                file,
                cid,
                frame,
                (cond_expr, place.clone()),
                prongs,
                cur_cond,
                target_ty,
            );
        };
        let operand_ty = cur_cond.ty;
        self.comptime_switches.push(ComptimeSwitch {
            label: String::from(label),
            operand_ty,
            place: None,
        });
        let res = loop {
            let flow = self.eval_switch_prongs(
                file,
                cid,
                frame,
                (cond_expr, place.clone()),
                prongs,
                cur_cond,
                target_ty,
            );
            place = self
                .comptime_switches
                .last_mut()
                .and_then(|sw| sw.place.take());
            match flow {
                EvalFlow::Continue {
                    label: cl,
                    value: Some(next_val),
                } if cl.as_deref() == Some(label) => {
                    self.eval_steps += 1;
                    if self.eval_steps > self.eval_quota {
                        let span = self.files[file.0 as usize].ast.expr(cond_expr).span;
                        self.err(file, span, "comptime evaluation exceeded branch quota");
                        break EvalFlow::Err;
                    }
                    let span = self.files[file.0 as usize].ast.expr(cond_expr).span;
                    cur_cond = self.coerce_comptime(file, span, next_val, operand_ty);
                }
                EvalFlow::Break { label: bl, value } if bl.as_deref() == Some(label) => {
                    break EvalFlow::Value(value);
                }
                other => break other,
            }
        };
        self.comptime_switches.pop();
        res
    }

    /// A plain `else` captures the union itself. A named or inline
    /// prong of a tagged union captures the selected field.
    pub(in crate::zig::sema) fn switch_payload(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        (expr, place): (ExprId, Option<ComptimePlace>),
        prongs: &[SwitchProng],
        prong: &SwitchProng,
        cond: &TypedComptime,
    ) -> TypedComptime {
        let by_ptr = prong.capture.as_ref().is_some_and(|c| c.is_ptr);
        let (step, ty, val) = match (&cond.val, self.types.get(cond.ty)) {
            (
                ComptimeVal::Union {
                    field_idx: i,
                    payload,
                    ..
                },
                TypeKind::Union(u),
            ) if u.tag_ty.is_some() && (!prong.is_else || prong.is_inline) => {
                let ty = u.fields.get(*i).map_or(TypeId::VOID, |f| f.ty);
                (Some(ComptimePathStep::Field(*i)), ty, (**payload).clone())
            }
            (ComptimeVal::Error(code), TypeKind::ErrorSet(names)) if !names.is_empty() => {
                let mut names = names.clone();
                let mut codes = Vec::new();
                if prong.is_inline {
                    codes.push(*code);
                } else {
                    let listed = if prong.is_else {
                        prongs
                    } else {
                        core::slice::from_ref(prong)
                    };
                    for case in listed.iter().flat_map(|p| &p.cases) {
                        if let SwitchCase::Single(e) = case
                            && let EvalFlow::Value(cv) =
                                self.eval_expr_flow(file, cid, frame, *e, None)
                            && let ComptimeVal::Error(c) = cv.val
                        {
                            codes.push(c);
                        }
                    }
                }
                let rest = prong.is_else && !prong.is_inline;
                names.retain(|n| self.errors_map.get(n).is_some_and(|c| codes.contains(c)) != rest);
                (None, self.types.intern_error_set(names), cond.val.clone())
            }
            _ => (None, cond.ty, cond.val.clone()),
        };
        let field = match step {
            Some(ComptimePathStep::Field(i)) => Some(i),
            _ => None,
        };
        let mut result = self.bind_payload(by_ptr, place.clone(), (cond.ty, step), ty, val);
        if !by_ptr {
            return result;
        }
        let attrs = match place {
            Some((_, _, attrs)) => attrs,
            None if self.is_plain_place(file, expr) => {
                self.runtime_place_attrs(file, cid, frame, expr)
            }
            None => PlaceAttrs {
                is_const: true,
                ..Default::default()
            },
        };
        let Some(i) = field else {
            result.ty = self.types.place_ptr(ty, attrs);
            return result;
        };
        result.ty = self
            .types
            .place_ptr(ty, self.types.field_place(attrs, cond.ty, i));
        if !prong.is_inline
            && prong.cases.len() > 1
            && let TypeKind::Union(u) = self.types.get(cond.ty).clone()
        {
            for case in &prong.cases {
                let SwitchCase::Single(ce) = case else {
                    continue;
                };
                let EvalFlow::Value(tag) = self.eval_expr_flow(file, cid, frame, *ce, u.tag_ty)
                else {
                    continue;
                };
                let Some(i) = u.field_with_tag(&self.types, &tag.val) else {
                    continue;
                };
                let place = self.types.field_place(attrs, cond.ty, i);
                let fptr = self.types.place_ptr(u.fields[i].ty, place);
                let at = self.files[file.0 as usize].ast.expr(*ce).span;
                result.ty =
                    self.peer_type_at(file, prong.span, (result.ty, None), (fptr, Some(at)));
            }
        }
        result
    }

    /// The comptime variable and the path in it that the operand `e` of a
    /// capturing `if`, `switch` or `continue` names, when `e` is a place with
    /// no call in it.
    pub(super) fn operand_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        e: ExprId,
    ) -> Option<ComptimePlace> {
        if !self.is_plain_place(file, e) {
            return None;
        }
        let (slot, path, _, attrs) = self.resolve_var_place(file, cid, frame, e)?;
        Some((slot, path, attrs))
    }

    /// What a capture binds to `val`, of type `ty`, which `step` reaches in
    /// an operand of type `holder` at `place`: the value, or for a `|*x|`
    /// capture (`by_ptr`) a pointer to it there, else to a constant copy.
    pub(in crate::zig::sema) fn bind_payload(
        &mut self,
        by_ptr: bool,
        place: Option<ComptimePlace>,
        (holder, step): (TypeId, Option<ComptimePathStep>),
        ty: TypeId,
        val: ComptimeVal,
    ) -> TypedComptime {
        if !by_ptr {
            return TypedComptime::new(ty, val);
        }
        let attrs = PlaceAttrs {
            is_const: place.as_ref().is_none_or(|p| p.2.is_const),
            ..Default::default()
        };
        let attrs = match (step.clone(), self.types.get(holder)) {
            (Some(ComptimePathStep::Field(i)), TypeKind::Union(_)) => {
                self.types.field_place(attrs, holder, i)
            }
            _ => attrs,
        };
        let pty = self.types.place_ptr(ty, attrs);
        let ptr = match place {
            Some((slot, mut path, _)) => {
                path.extend(step);
                ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                }
            }
            None => ComptimePtr::Const {
                val: Box::new(val),
                ty,
            },
        };
        TypedComptime::new(pty, ComptimeVal::Ptr(ptr))
    }

    /// Whether `e` names a place with no call in it, so that resolving it
    /// again evaluates nothing twice.
    fn is_plain_place(&self, file: FileId, mut e: ExprId) -> bool {
        loop {
            match &self.files[file.0 as usize].ast.expr(e).kind {
                ExprKind::Ident(_) => return true,
                ExprKind::Field { base, .. }
                | ExprKind::Deref(base)
                | ExprKind::UnwrapOptional(base)
                | ExprKind::Try(base) => e = *base,
                ExprKind::Index { base, index } => {
                    let ast = &self.files[file.0 as usize].ast;
                    if !matches!(
                        ast.expr(*index).kind,
                        ExprKind::Ident(_) | ExprKind::IntLit(_)
                    ) {
                        return false;
                    }
                    e = *base;
                }
                _ => return false,
            }
        }
    }

    /// Evaluates the prong of `prongs` that `cur_cond` selects, the value of
    /// the operand `cond.0`, at `cond.1` where it is a comptime variable's.
    #[allow(clippy::too_many_arguments)]
    fn eval_switch_prongs(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        (cond_expr, place): (ExprId, Option<ComptimePlace>),
        prongs: &[SwitchProng],
        cur_cond: TypedComptime,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        if cur_cond.val.holds_runtime() && !self.typeof_operand {
            let span = self.files[file.0 as usize].ast.expr(cond_expr).span;
            self.err(file, span, "unable to resolve comptime value");
            return EvalFlow::Err;
        }
        let case_target = match self.types.get(cur_cond.ty) {
            TypeKind::Union(u) if !self.types.is_packed(cur_cond.ty) => u.tag_ty,
            TypeKind::ErrorSet(_) => Some(TypeId::ANYERROR),
            _ => Some(cur_cond.ty),
        };
        let mut matched: Option<&SwitchProng> = None;
        let mut else_prong: Option<&SwitchProng> = None;
        for p in prongs {
            if p.is_else {
                else_prong = Some(p);
                continue;
            }
            for case in &p.cases {
                match case {
                    SwitchCase::Single(ce) => {
                        if let EvalFlow::Value(cv) =
                            self.eval_expr_flow(file, cid, frame, *ce, case_target)
                            && self.comptime_eq(&cur_cond, &cv)
                        {
                            matched = Some(p);
                            break;
                        }
                    }
                    SwitchCase::Range(lo_e, hi_e) => {
                        if let (EvalFlow::Value(lo), EvalFlow::Value(hi)) = (
                            self.eval_expr_flow(file, cid, frame, *lo_e, None),
                            self.eval_expr_flow(file, cid, frame, *hi_e, None),
                        ) && let (Some(v), Some(a), Some(b)) = (
                            switch_value(&self.types, &cur_cond.val, cur_cond.ty),
                            switch_value(&self.types, &lo.val, lo.ty),
                            switch_value(&self.types, &hi.val, hi.ty),
                        ) && a <= v
                            && v <= b
                        {
                            matched = Some(p);
                            break;
                        }
                    }
                    SwitchCase::Unnamed => {
                        if self.types.is_unnamed_enum_value(cur_cond.ty, &cur_cond.val) {
                            matched = Some(p);
                            break;
                        }
                    }
                }
            }
            if matched.is_some() {
                break;
            }
        }
        let Some(prong) = matched.or(else_prong) else {
            let span = self.files[file.0 as usize].ast.expr(cond_expr).span;
            self.err(file, span, "no matching switch prong at comptime");
            return EvalFlow::Err;
        };
        frame.push_scope();
        if let Some(ref cap) = prong.capture
            && cap.name != "_"
        {
            let cap_val = self.switch_payload(
                (file, cid),
                frame,
                (cond_expr, place),
                prongs,
                prong,
                &cur_cond,
            );
            frame.insert(cap.name.clone(), LocalSlot::Const(cap_val));
        }
        if let Some(tcap) = prong.tag_capture.as_ref().map(|c| &c.name)
            && tcap != "_"
        {
            let tag_val = match (&cur_cond.val, self.types.get(cur_cond.ty).clone()) {
                (ComptimeVal::Union { field_idx, .. }, TypeKind::Union(u)) => {
                    let tty = u.tag_ty.unwrap_or(TypeId::COMPTIME_INT);
                    let tag = u.fields.get(*field_idx).map(|f| f.tag().clone());
                    TypedComptime::new(tty, tag.unwrap_or(ComptimeVal::Undef))
                }
                _ => cur_cond.clone(),
            };
            frame.insert(tcap.clone(), LocalSlot::Const(tag_val));
        }
        let res = self.eval_expr_flow(file, cid, frame, prong.body, target_ty);
        frame.pop_scope();
        res
    }
}
