//! Statement flow, branching, loops, and switch captures.

use super::super::EvalSite;
use super::super::comptime_val::*;
use super::super::layout::LayoutReason;
use super::super::switch_cover::CheckedProng;
use super::super::{ComptimePlace, ComptimeSwitch, Peer, ResultLoc, Sema};
use super::{DeferItem, EvalFlow, EvalFrame, LocalSlot, TypedExit};
use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// The name and the value of a capture.
pub(super) type TypedBinding = (String, TypedComptime);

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
                EvalFlow::Value(v) if v.ty == TypeId::NORETURN => break,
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

    /// Complete a checked assignment without evaluating its destination
    /// again. Read the old value only after the right operand has run.
    pub(in crate::zig::sema) fn store_comptime_value(
        &mut self,
        file: FileId,
        span: Span,
        op: AssignOp,
        (slot, path, dst_ty): (u32, Vec<ComptimePathStep>, TypeId),
        rhs_val: TypedComptime,
    ) -> EvalFlow {
        let cur = self
            .heap
            .read_path(&self.types, slot, &path)
            .unwrap_or(ComptimeVal::Undef);
        let Some(new_val) = self.apply_comptime_compound_op(file, span, op, dst_ty, cur, rhs_val)
        else {
            return EvalFlow::Err;
        };
        self.heap.write_path(&self.types, slot, &path, new_val);
        EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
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
                let val = if let Some(ie) = vd.init.filter(|&e| self.is_container_expr(file, e)) {
                    self.local_container(file, cid, &env, ie, &vd.name)
                } else if let Some(ie) = vd.init {
                    self.name_reified(file, ie, |s| s.local_type_name(file, cid, ie, &vd.name));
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
                } else if frame.mode.type_only && !vd.is_comptime {
                    let attrs = PlaceAttrs {
                        align,
                        ..Default::default()
                    };
                    let ptr_ty = self.types.place_ptr(ty, attrs);
                    let unknown = |ty| TypedComptime::new(ty, ComptimeVal::RuntimeValue);
                    frame.insert(vd.name.clone(), LocalSlot::Const(unknown(ty)));
                    frame.insert(format!("&{}", vd.name), LocalSlot::Const(unknown(ptr_ty)));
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
                            let span = self.expr_span(file, *rhs);
                            if !self.ensure_result_non_error(file, span, v.ty) {
                                return EvalFlow::Err;
                            }
                            EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                        }
                        other => other,
                    };
                }
                // Under `@TypeOf` a store to a run-time place has no effect.
                if frame.mode.type_only
                    && self
                        .resolve_comptime_lvalue(file, cid, frame, *lhs)
                        .is_none()
                {
                    let place = match self.eval_addr_of(file, cid, frame, *lhs, None) {
                        EvalFlow::Value(v) => v,
                        other => return other,
                    };
                    let (dst_ty, is_const) = match self.types.get(place.ty) {
                        TypeKind::Pointer(p) => (p.child, p.is_const),
                        _ => return EvalFlow::Err,
                    };
                    if is_const {
                        let span = self.expr_span(file, *lhs);
                        self.err(file, span, "cannot assign to constant");
                        return EvalFlow::Err;
                    }
                    let rhs_ty = self.compound_operand_type(*op, dst_ty);
                    return match self.eval_expr_flow(file, cid, frame, *rhs, rhs_ty) {
                        EvalFlow::Value(_) => {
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
                self.store_comptime_value(file, stmt.span, *op, (slot, path, dst_ty), rhs_val)
            }
            StmtKind::Comptime(e) => frame.with_mode(super::EvalMode::COMPTIME, |f| {
                self.eval_expr_flow(file, cid, f, *e, None)
            }),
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
        let at = self.expr_span(file, cond);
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
        if frame.mode.type_only && matches!(cv.val, ComptimeVal::RuntimeValue) {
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
                let cspan = self.expr_span(file, cond);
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
        let mut peers: Vec<Peer> = Vec::new();
        for (&(body, cap), cap_ty) in branches.iter().zip([then_ty, else_ty]) {
            let Some(body) = body else {
                peers.push(Peer::typed(TypeId::VOID, None));
                continue;
            };
            let captured = self.typed_capture(cap, cap_ty);
            let flow = self.eval_branch((file, cid), frame, captured, body, target_ty);
            if let Err(stop) = self.typed_branch(file, frame, body, flow, &mut peers) {
                return stop;
            }
        }
        self.typed_peers(file, &peers)
    }

    /// The binding of a capture of type `ty` whose value only the run time knows.
    fn typed_capture(&mut self, cap: Option<&Capture>, ty: TypeId) -> Option<TypedBinding> {
        let cap = cap.filter(|c| c.name != "_")?;
        let ty = match cap.is_ptr {
            true => self.types.intern_one_ptr(ty, false),
            false => ty,
        };
        let value = TypedComptime::new(ty, ComptimeVal::RuntimeValue);
        Some((cap.name.clone(), value))
    }

    fn eval_branch(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        captured: impl IntoIterator<Item = TypedBinding>,
        body: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        frame.push_scope();
        for (name, value) in captured {
            frame.insert(name, LocalSlot::Const(value));
        }
        let flow = self.eval_expr_flow(file, cid, frame, body, target_ty);
        frame.pop_scope();
        flow
    }

    /// Adds what the branch `e` of an `@TypeOf` operand gives: its value to
    /// `peers`, or that of a `break` to the values of what it leaves.
    fn typed_branch(
        &mut self,
        file: FileId,
        frame: &mut EvalFrame,
        e: ExprId,
        flow: EvalFlow,
        peers: &mut Vec<Peer>,
    ) -> Result<(), EvalFlow> {
        let at = Some(self.expr_span(file, e));
        match flow {
            EvalFlow::Value(v) => peers.push(Peer::valued(&v, at)),
            EvalFlow::Break { label, value } => {
                let leaves = |x: &&mut TypedExit| match &label {
                    Some(l) => x.label.as_ref() == Some(l),
                    None => x.is_loop,
                };
                if let Some(exit) = frame.exits.iter_mut().rev().find(leaves) {
                    exit.peers.push(Peer::valued(&value, at));
                }
            }
            EvalFlow::Err => return Err(EvalFlow::Err),
            EvalFlow::Return(_) | EvalFlow::Continue { .. } => {}
        }
        Ok(())
    }

    /// The type of `lhs catch rhs` or `lhs orelse rhs` in an `@TypeOf`
    /// operand, where only the run time knows whether `lhs` holds `payload`.
    pub(super) fn typeof_handled(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        (lhs, payload): (ExprId, TypeId),
        captured: Option<TypedBinding>,
        rhs: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let mut peers = vec![Peer::typed(payload, Some(self.expr_span(file, lhs)))];
        let flow = self.eval_branch((file, cid), frame, captured, rhs, target_ty);
        match self.typed_branch(file, frame, rhs, flow, &mut peers) {
            Ok(()) => self.typed_peers(file, &peers),
            Err(stop) => stop,
        }
    }

    /// The peer type of the values that reach the end of a construct.
    fn typed_peers(&mut self, file: FileId, peers: &[Peer]) -> EvalFlow {
        let at = peers.iter().rev().find_map(|p| p.at).unwrap_or_default();
        let ty = self.peer_types_at(file, at, peers);
        EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::RuntimeValue))
    }

    /// The flow of the block or `switch` `e` last entered, whose own is
    /// `flow`, with the values of the `break`s in its branches.
    pub(super) fn with_breaks(
        &mut self,
        file: FileId,
        frame: &mut EvalFrame,
        e: ExprId,
        flow: EvalFlow,
    ) -> EvalFlow {
        let Some(TypedExit { mut peers, .. }) = frame.leave() else {
            return flow;
        };
        if peers.is_empty() {
            return flow;
        }
        match self.typed_branch(file, frame, e, flow, &mut peers) {
            Ok(()) => self.typed_peers(file, &peers),
            Err(stop) => stop,
        }
    }

    /// The type of a `while` in an `@TypeOf` operand, whose body is analyzed
    /// once: the peer type of the `break`s out of it and of its `else`.
    pub(super) fn typeof_while(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        label: Option<&str>,
        (cond, capture, cont, body): (ExprId, Option<&Capture>, Option<ExprId>, ExprId),
        (else_expr, else_capture): (Option<ExprId>, Option<&Capture>),
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let cv = match self.eval_expr_flow(file, cid, frame, cond, None) {
            EvalFlow::Value(v) => self.null_tested(v),
            other => return other,
        };
        if !self.check_condition(file, cond, cv.ty, capture, else_capture) {
            return EvalFlow::Err;
        }
        let cv = self.capture_condition(cv, capture);
        let (payload, failure) = match self.types.get(cv.ty) {
            TypeKind::Optional(inner) => (*inner, TypeId::VOID),
            TypeKind::ErrorUnion { err, payload } => (*payload, *err),
            _ => (TypeId::VOID, TypeId::VOID),
        };
        let known = match &cv.val {
            ComptimeVal::Bool(b) => Some(*b),
            ComptimeVal::Optional(o) => Some(o.is_some()),
            ComptimeVal::Null => Some(false),
            ComptimeVal::ErrorUnion(r) => Some(r.is_ok()),
            _ => None,
        };
        let captured = self.typed_capture(capture, payload);
        let body = (known != Some(false)).then_some((body, cont, captured.into_iter().collect()));
        let failed = self.typed_capture(else_capture, failure);
        let end = (known != Some(true)).then_some((else_expr, failed));
        self.typeof_loop((file, cid), frame, label, body, end, target_ty)
    }

    /// `typeof_while` for a `for`.
    pub(super) fn typeof_for(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        label: Option<&str>,
        (inputs, captures, body): (&[ForInput], &[Capture], ExprId),
        else_expr: Option<ExprId>,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let mut captured = Vec::new();
        for (input, cap) in inputs.iter().zip(captures) {
            let operand = match input {
                ForInput::Range { start, .. } => *start,
                ForInput::Expr(e) => *e,
            };
            let v = match self.eval_expr_flow(file, cid, frame, operand, None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            let ty = match input {
                ForInput::Range { .. } => TypeId::USIZE,
                ForInput::Expr(_) => {
                    self.ensure_fields(v.ty);
                    self.list_elem_ty(v.ty).unwrap_or(TypeId::VOID)
                }
            };
            let binding = self.typed_capture(Some(cap), ty);
            captured.extend(binding.map(|(name, mut elem)| {
                if cap.is_ptr {
                    let attrs = self.types.pointee_place(v.ty).unwrap_or_default();
                    let place = self.types.elem_place(attrs, ty, None);
                    elem.ty = self.types.place_ptr(ty, place);
                }
                (name, elem)
            }));
        }
        let body = Some((body, None, captured));
        self.typeof_loop(
            (file, cid),
            frame,
            label,
            body,
            Some((else_expr, None)),
            target_ty,
        )
    }

    /// The type of a loop: of the `break`s in its body, unless that is never
    /// entered, and of its end, unless it has none.
    fn typeof_loop(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        label: Option<&str>,
        body: Option<(ExprId, Option<ExprId>, Vec<TypedBinding>)>,
        end: Option<(Option<ExprId>, Option<TypedBinding>)>,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        frame.enter(label, true);
        let mut unused = Vec::new();
        let mut flows = Ok(());
        if let Some((body, cont, captured)) = body {
            let flow = self.eval_branch((file, cid), frame, captured, body, None);
            let flow = self.used_result(file, body, flow);
            flows = self.typed_branch(file, frame, body, flow, &mut unused);
            if let (Ok(()), Some(cont)) = (&flows, cont) {
                let flow = self.eval_expr_flow(file, cid, frame, cont, None);
                let flow = self.used_result(file, cont, flow);
                flows = self.typed_branch(file, frame, cont, flow, &mut unused);
            }
        }
        let mut peers = frame.leave().map(|x| x.peers).unwrap_or_default();
        if let Err(stop) = flows {
            return stop;
        }
        match end {
            Some((Some(e), failed)) => {
                let flow = self.eval_branch((file, cid), frame, failed, e, target_ty);
                if let Err(stop) = self.typed_branch(file, frame, e, flow, &mut peers) {
                    return stop;
                }
            }
            Some((None, _)) => peers.push(Peer::typed(TypeId::VOID, None)),
            None => {}
        }
        self.typed_peers(file, &peers)
    }

    /// The type of a `switch` in an `@TypeOf` operand, on an operand `cond`
    /// that only the run time knows: the peer type of its prongs.
    fn typeof_prongs(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        cond_expr: ExprId,
        (prongs, checked): (&[SwitchProng], &[CheckedProng]),
        cond: &TypedComptime,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let mut peers = Vec::new();
        for (index, prong) in prongs.iter().enumerate() {
            let named = |c: &&Capture| c.name != "_";
            for operand in self.prong_operands(file, cond.ty, (prongs, checked), index) {
                let operand = TypedComptime::new(cond.ty, operand);
                let mut captured = Vec::new();
                if let Some(cap) = prong.capture.as_ref().filter(named) {
                    let site = (file, cid);
                    let at = (checked, index);
                    let v =
                        self.switch_payload(site, frame, (cond_expr, None), at, prong, &operand);
                    captured.push((cap.name.clone(), v));
                }
                if let Some(cap) = prong.tag_capture.as_ref().filter(named) {
                    let mut tag = self.switch_tag(&operand);
                    if !prong.is_inline && prong.cases.len() != 1 {
                        tag.val = ComptimeVal::RuntimeValue;
                    }
                    if let TypeKind::Union(u) = self.types.get(tag.ty) {
                        tag.ty = u.tag_ty.unwrap_or(tag.ty);
                    }
                    captured.push((cap.name.clone(), tag));
                }
                let flow = self.eval_branch((file, cid), frame, captured, prong.body, target_ty);
                if let Err(stop) = self.typed_branch(file, frame, prong.body, flow, &mut peers) {
                    return stop;
                }
            }
        }
        self.typed_peers(file, &peers)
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
                let span = self.expr_span(file, cond);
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
            let (keep_going, cap_val, failed) = match self.types.get(cv.ty).clone() {
                TypeKind::Optional(inner_ty) => match cv.val {
                    ComptimeVal::Optional(Some(v)) => {
                        (true, Some(TypedComptime::new(inner_ty, *v)), None)
                    }
                    _ => (false, None, None),
                },
                TypeKind::ErrorUnion { err, payload } => match cv.val {
                    ComptimeVal::ErrorUnion(Ok(v)) => {
                        (true, Some(TypedComptime::new(payload, *v)), None)
                    }
                    ComptimeVal::ErrorUnion(Err(c)) => {
                        let e = TypedComptime::new(err, ComptimeVal::Error(c));
                        (false, None, Some(e))
                    }
                    _ => (false, None, None),
                },
                _ => {
                    let cspan = self.expr_span(file, cond);
                    match self.comptime_cond(file, cspan, &cv) {
                        Some(b) => (b, None, None),
                        None => return EvalFlow::Err,
                    }
                }
            };
            if !keep_going {
                if let Some(ee) = else_expr {
                    frame.push_scope();
                    if let (Some(ec), Some(e)) = (else_capture, failed) {
                        frame.insert(ec.name.clone(), LocalSlot::Const(e));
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
                let span = self.expr_span(file, body);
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
                let span = self.expr_span(file, e);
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
        let site = EvalSite {
            file,
            cid,
            span: self.expr_span(file, cond_expr),
        };
        let checked = self.check_switch_items(site, cur_cond.ty, prongs, &frame.env());
        if frame.mode.type_only && matches!(cur_cond.val, ComptimeVal::RuntimeValue) {
            frame.enter(label, false);
            let arms = (prongs, checked.as_slice());
            let flow =
                self.typeof_prongs((file, cid), frame, cond_expr, arms, &cur_cond, target_ty);
            return self.with_breaks(file, frame, cond_expr, flow);
        }
        let mut place = self.operand_place(file, cid, frame, cond_expr);
        let Some(label) = label else {
            return self.eval_switch_prongs(
                file,
                cid,
                frame,
                (cond_expr, place.clone()),
                (prongs, &checked),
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
                (prongs, &checked),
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
                        let span = self.expr_span(file, cond_expr);
                        self.err(file, span, "comptime evaluation exceeded branch quota");
                        break EvalFlow::Err;
                    }
                    let span = self.expr_span(file, cond_expr);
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
        (checked, index): (&[CheckedProng], usize),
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
            (ComptimeVal::Error(_) | ComptimeVal::RuntimeValue, TypeKind::ErrorSet(names))
                if !names.is_empty() =>
            {
                let mut names = names.clone();
                let mut codes = Vec::new();
                if let (true, ComptimeVal::Error(code)) = (prong.is_inline, &cond.val) {
                    codes.push(*code);
                } else {
                    let listed = if prong.is_else {
                        checked
                    } else {
                        core::slice::from_ref(&checked[index])
                    };
                    for (_, value) in listed.iter().flat_map(|p| &p.values) {
                        if let ComptimeVal::Error(c) = value.val {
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
        // A capture of several fields has the type of them all.
        let at = prong.capture.as_ref().map_or(prong.span, |c| c.span);
        let group = match prong.is_inline {
            true => Vec::new(),
            false => self.selected_fields(cond.ty, &checked[index]),
        };
        if !by_ptr {
            return match group.len() > 1 {
                true => match self.capture_type((file, at), cond.ty, &group, None) {
                    Some(ty) => self.coerce_comptime(file, at, result, ty),
                    None => result,
                },
                false => result,
            };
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
        if group.len() > 1
            && let Some(ty) = self.capture_type((file, at), cond.ty, &group, Some(attrs))
        {
            result.ty = ty;
        }
        result
    }

    /// The comptime object and the path in it that the operand `e` of a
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
        let (slot, path, _, attrs) = self.resolve_place(file, cid, frame, e, true)?;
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
            let kind = &self.files[file.0 as usize].ast.expr(e).kind;
            if let Some(operand) = kind.unwrapped() {
                e = operand;
                continue;
            }
            match kind {
                ExprKind::Ident(_) => return true,
                ExprKind::Field { base, .. } | ExprKind::Deref(base) => e = *base,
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
        (prongs, checked): (&[SwitchProng], &[CheckedProng]),
        cur_cond: TypedComptime,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        if cur_cond.val.holds_runtime() && !frame.mode.type_only {
            let span = self.expr_span(file, cond_expr);
            self.err(file, span, "unable to resolve comptime value");
            return EvalFlow::Err;
        }
        let Some(idx) = self.chosen_prong(checked, &cur_cond) else {
            let span = self.expr_span(file, cond_expr);
            self.err(file, span, "no matching switch prong at comptime");
            return EvalFlow::Err;
        };
        let prong = &prongs[idx];
        frame.push_scope();
        if let Some(ref cap) = prong.capture
            && cap.name != "_"
        {
            let cap_val = self.switch_payload(
                (file, cid),
                frame,
                (cond_expr, place),
                (checked, idx),
                prong,
                &cur_cond,
            );
            frame.insert(cap.name.clone(), LocalSlot::Const(cap_val));
        }
        if let Some(tcap) = prong.tag_capture.as_ref().map(|c| &c.name)
            && tcap != "_"
        {
            let tag_val = self.switch_tag(&cur_cond);
            frame.insert(tcap.clone(), LocalSlot::Const(tag_val));
        }
        let res = self.eval_expr_flow(file, cid, frame, prong.body, target_ty);
        frame.pop_scope();
        res
    }
}
