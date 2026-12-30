//! Assignments at comptime: a value goes to its destination whole or part by
//! part, as `AstFile::storing` and the steps of its initializer say.

use super::super::comptime_val::*;
use super::super::initializer::{Part, PartValue};
use super::super::{Destination, ElemTarget, EvalSite, ResultLoc, Sema};
use super::{EvalFlow, EvalFrame, EvalMode, EvalStop, LocalSlot};
use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// A place in the evaluator's memory.
#[derive(Clone, Debug)]
pub(in crate::zig::sema) struct SlotDest {
    pub slot: u32,
    pub path: Vec<ComptimePathStep>,
    pub ty: TypeId,
}

impl Destination for SlotDest {
    fn ty(&self) -> TypeId {
        self.ty
    }
}

impl SlotDest {
    fn payload(mut self, ty: TypeId) -> Self {
        self.path.push(ComptimePathStep::Payload);
        self.ty = ty;
        self
    }

    fn part(&self, part: Part, ty: TypeId) -> Self {
        let mut dest = self.clone();
        match part {
            Part::Field(i) => dest.path.push(ComptimePathStep::Field(i)),
            Part::Elem(i) => push_elem(&mut dest.path, i),
        }
        dest.ty = ty;
        dest
    }
}

/// Where a value goes in the evaluator.
pub(in crate::zig::sema) type EvalLoc = ResultLoc<SlotDest>;

const DONE: EvalFlow = EvalFlow::Value(TypedComptime {
    ty: TypeId::VOID,
    val: ComptimeVal::Void,
});

impl Sema {
    /// `dest = e`. The flow has the value `void`.
    pub(super) fn eval_into(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        e: ExprId,
        dest: &SlotDest,
    ) -> EvalFlow {
        let span = self.expr_span(file, e);
        match self.files[file.0 as usize].ast.storing(e) {
            Storing::Parts => self.eval_parts_into(EvalSite { file, cid, span }, frame, e, dest),
            Storing::Branches => {
                let rl = ResultLoc::Ptr(dest.clone());
                self.eval_expr_kind(file, cid, frame, e, &rl, false)
            }
            Storing::Whole => match self.eval_expr_flow(file, cid, frame, e, Some(dest.ty)) {
                EvalFlow::Value(v) => self.store_whole(file, span, v, dest),
                flow => flow,
            },
        }
    }

    /// `dest op= rhs`. The operand in `dest` is read before `rhs` runs, as
    /// AstGen's `assignOp` does.
    pub(super) fn eval_assign(
        &mut self,
        EvalSite { file, cid, span }: EvalSite,
        frame: &mut EvalFrame,
        dest: &SlotDest,
        op: AssignOp,
        rhs: ExprId,
    ) -> EvalFlow {
        if op.binary().is_none() {
            return self.eval_into((file, cid), frame, rhs, dest);
        }
        let old = self.comptime_value_at(dest);
        let rhs_ty = self.compound_operand_type(op, dest.ty);
        let v = match self.eval_expr_flow(file, cid, frame, rhs, rhs_ty) {
            EvalFlow::Value(v) => v,
            flow => return flow,
        };
        let new = self.apply_comptime_compound_op(file, span, op, dest.ty, old, v);
        match new.is_some_and(|v| self.write_dest((file, span), dest, v)) {
            true => DONE,
            false => EvalFlow::Err,
        }
    }

    /// The place in a comptime variable that `lhs` names in a function whose
    /// locals are `slots`.
    pub(in crate::zig::sema) fn comptime_dest(
        &mut self,
        at: (FileId, ContainerId),
        slots: BTreeMap<String, LocalSlot>,
        lhs: ExprId,
    ) -> Result<SlotDest, EvalStop> {
        let mut frame = EvalFrame::from_slots(slots);
        match self.store_place(at, &mut frame, lhs) {
            Ok((slot, path, ty)) => Ok(SlotDest { slot, path, ty }),
            Err(_) => Err(frame.stop),
        }
    }

    /// Runs `dest op= rhs`, a statement of run-time code whose locals are
    /// `slots`. `false` when it stores no known value.
    pub(in crate::zig::sema) fn exec_comptime_assign(
        &mut self,
        site: EvalSite,
        slots: BTreeMap<String, LocalSlot>,
        dest: &SlotDest,
        op: AssignOp,
        rhs: ExprId,
    ) -> bool {
        let reports = self.reports;
        let mut frame = EvalFrame::from_slots(slots);
        frame.mode = EvalMode::FOLD;
        let flow = self.eval_assign(site, &mut frame, dest, op, rhs);
        matches!(flow, EvalFlow::Value(_))
            && self.reports == reports
            && !self.comptime_value_at(dest).holds_runtime()
    }

    pub(in crate::zig::sema) fn comptime_value_at(&self, dest: &SlotDest) -> ComptimeVal {
        let v = self.heap.read_path(&self.types, dest.slot, &dest.path);
        v.unwrap_or(ComptimeVal::Undef)
    }

    /// `dest op= v`, where `old` is what `dest` held before.
    pub(in crate::zig::sema) fn store_known(
        &mut self,
        (file, span): (FileId, Span),
        dest: &SlotDest,
        op: AssignOp,
        old: ComptimeVal,
        v: TypedComptime,
    ) {
        if let Some(v) = self.apply_comptime_compound_op(file, span, op, dest.ty, old, v) {
            self.write_dest((file, span), dest, v);
        }
    }

    /// The complete value `v` stored to `dest`.
    pub(super) fn store_whole(
        &mut self,
        file: FileId,
        span: Span,
        v: TypedComptime,
        dest: &SlotDest,
    ) -> EvalFlow {
        if v.ty == TypeId::NORETURN {
            return EvalFlow::Value(v);
        }
        let reports = self.reports;
        let v = self.coerce_comptime(file, span, v, dest.ty);
        if self.reports != reports {
            return EvalFlow::Err;
        }
        match self.write_dest((file, span), dest, v.val) {
            true => DONE,
            false => EvalFlow::Err,
        }
    }

    /// Stores `v` at `path` in the comptime variable `slot`, which has to be
    /// declared under the same run-time control flow as this code, as Zig's
    /// `checkComptimeVarStore` has it. `false` when it is not stored, which is
    /// reported.
    pub(in crate::zig::sema) fn store_slot(
        &mut self,
        (file, at): (FileId, Span),
        slot: u32,
        path: &[ComptimePathStep],
        v: ComptimeVal,
    ) -> bool {
        let flow = (self.heap.flow).filter(|f| slot < f.first_slot && !v.holds_runtime());
        let Some(flow) = flow else {
            // An object does not hold the sentinel, which no store may change.
            let stored = match self.sentinel_at(slot, path) {
                Some(sentinel) => {
                    let ty = self.heap.path_type(&self.types, slot, path);
                    self.same_value(ty, &sentinel, &v)
                }
                None => self.heap.write_path(&self.types, slot, path, v),
            };
            if !stored {
                self.err(file, at, "unable to evaluate comptime expression");
            }
            return stored;
        };
        let (msg, by, note) = match flow.cause {
            FlowCause::Condition(by, span) => (
                "store to comptime variable depends on runtime condition",
                by,
                (span, "runtime condition here"),
            ),
            FlowCause::Loop(by, span) => (
                "cannot store to comptime variable in non-inline loop",
                by,
                (span, "non-inline loop here"),
            ),
        };
        self.err_with_note_in(file, at, msg, by, note);
        false
    }

    fn write_dest(&mut self, at: (FileId, Span), dest: &SlotDest, v: ComptimeVal) -> bool {
        self.store_slot(at, dest.slot, &dest.path, v)
    }

    /// The value `v` of a branch of the expression at `span`, given to `rl`.
    pub(super) fn give(
        &mut self,
        file: FileId,
        span: Span,
        v: TypedComptime,
        rl: &EvalLoc,
    ) -> EvalFlow {
        match rl {
            ResultLoc::Ptr(dest) => self.store_whole(file, span, v, dest),
            ResultLoc::Destructure(targets) => self.store_elems(file, span, v, targets),
            _ => EvalFlow::Value(v),
        }
    }

    /// `{}`, which a loop or labeled block has for `rl` when it ends without a
    /// `break`; reported when a destination cannot hold it.
    pub(super) fn give_void(&mut self, file: FileId, span: Span, rl: &EvalLoc) -> EvalFlow {
        let v = TypedComptime::new(TypeId::VOID, ComptimeVal::Void);
        match rl {
            ResultLoc::Ptr(dest) if dest.ty != TypeId::VOID => {
                self.store_whole(file, span, v, dest)
            }
            _ => EvalFlow::Value(v),
        }
    }

    /// The initializer `e`, a `.{ ... }`, stored part by part.
    fn eval_parts_into(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        e: ExprId,
        dest: &SlotDest,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        let ExprKind::Init { fields, .. } = self.files[file.0 as usize].ast.expr(e).kind.clone()
        else {
            return EvalFlow::Err;
        };
        let ty = self.types.opt_eu_base(dest.ty);
        let steps = match self.eval_init_steps(site, ty, &fields) {
            Err(()) => return EvalFlow::Err,
            Ok(steps) => steps,
        };
        // As Zig's `opt_eu_base_ptr_init` and `unionFieldPtr`, what holds the
        // parts is made to hold them first, undefined.
        let from = (file, span);
        let mut at = dest.clone();
        loop {
            let (held, inner) = match self.types.get(at.ty) {
                TypeKind::Optional(c) => (ComptimeVal::Optional(Some(self.undefined(*c))), *c),
                TypeKind::ErrorUnion { payload, .. } => {
                    let v = self.undefined(*payload);
                    (ComptimeVal::ErrorUnion(Ok(v)), *payload)
                }
                _ => break,
            };
            if !self.write_dest(from, &at, held) {
                return EvalFlow::Err;
            }
            at = at.payload(inner);
        }
        if let (TypeKind::Union(_), [step]) = (self.types.get(ty), steps.steps.as_slice()) {
            let v = ComptimeVal::Union {
                field_idx: step.part.index(),
                payload: self.undefined(step.ty),
            };
            if !self.write_dest(from, &at, v) {
                return EvalFlow::Err;
            }
        }
        for step in &steps.steps {
            let part = at.part(step.part, step.ty);
            let v = match step.value {
                PartValue::Source(v) => match self.eval_into((file, cid), frame, v, &part) {
                    EvalFlow::Value(v) if v.ty != TypeId::NORETURN => continue,
                    flow => return flow,
                },
                PartValue::Default => self.default_part(ty, step.part),
                PartValue::Own(given) => {
                    match self.eval_own_part((file, cid), frame, (ty, step.part), given) {
                        Ok(v) => v,
                        Err(flow) => return flow,
                    }
                }
            };
            if !self.write_dest(from, &part, v) {
                return EvalFlow::Err;
            }
        }
        match self.steps_complete(file, span, ty, &steps) {
            true => DONE,
            false => EvalFlow::Err,
        }
    }

    fn undefined(&self, ty: TypeId) -> Box<ComptimeVal> {
        Box::new(one_possible_value(&self.types, ty).unwrap_or(ComptimeVal::Undef))
    }

    /// `eval_destructure` for a statement whose locals are `slots`.
    pub(in crate::zig::sema) fn exec_comptime_destructure(
        &mut self,
        at: (FileId, ContainerId),
        slots: BTreeMap<String, LocalSlot>,
        targets: &[DestructureTarget],
        value: ExprId,
    ) -> Option<Vec<TypedComptime>> {
        let mut frame = EvalFrame::from_slots(slots);
        self.eval_destructure(at, &mut frame, targets, value).ok()
    }

    /// `targets = value`: the elements of assigned targets are stored. The
    /// result has the values of the others, of the types they declare.
    pub(super) fn eval_destructure(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        targets: &[DestructureTarget],
        value: ExprId,
    ) -> Result<Vec<TypedComptime>, EvalFlow> {
        let mut elems = Vec::with_capacity(targets.len());
        for t in targets {
            let env = frame.env();
            elems.push(match t {
                DestructureTarget::VarDecl { ty, .. } => ElemTarget {
                    ty: ty.and_then(|e| self.eval_type_expr(file, cid, &env, e)),
                    place: None,
                },
                DestructureTarget::Expr(e)
                    if matches!(&self.files[file.0 as usize].ast.expr(*e).kind,
                        ExprKind::Ident(n) if n == "_") =>
                {
                    ElemTarget {
                        ty: None,
                        place: None,
                    }
                }
                DestructureTarget::Expr(e) => {
                    let (slot, path, ty) = self.store_place((file, cid), frame, *e)?;
                    ElemTarget {
                        ty: Some(ty),
                        place: Some(SlotDest { slot, path, ty }),
                    }
                }
            });
        }
        let (n, rl) = (elems.len(), ResultLoc::Destructure(elems));
        let v = match self.eval_expr_kind(file, cid, frame, value, &rl, false) {
            EvalFlow::Value(v) => v,
            flow => return Err(flow),
        };
        let tys = match self.types.get(v.ty) {
            TypeKind::Struct(s) => s.fields.iter().map(|f| f.ty).collect(),
            TypeKind::Array(ArrayTypeInfo { child, .. })
            | TypeKind::Vector(VectorTypeInfo { child, .. }) => vec![*child; n],
            _ => Vec::new(),
        };
        let vals = self.extract_val_list(&v.val).unwrap_or_default();
        let elems = tys.into_iter().zip(vals);
        let elems: Vec<_> = elems.map(|(ty, v)| TypedComptime::new(ty, v)).collect();
        (elems.len() == n).then_some(elems).ok_or(EvalFlow::Err)
    }

    /// The value `e` of a destructuring as a tuple, in which the elements that
    /// have a place, and are stored there in their turn, are `void`.
    pub(super) fn eval_destructured(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        e: ExprId,
        targets: &[ElemTarget<SlotDest>],
    ) -> EvalFlow {
        let span = self.expr_span(file, e);
        let fields = match &self.files[file.0 as usize].ast.expr(e).kind {
            ExprKind::Init { ty: None, fields } if fields.len() == targets.len() => fields.clone(),
            _ => {
                return match self.eval_expr_flow(file, cid, frame, e, None) {
                    EvalFlow::Value(v) => self.store_elems(file, span, v, targets),
                    flow => flow,
                };
            }
        };
        let mut elems = Vec::with_capacity(fields.len());
        for (f, t) in fields.iter().zip(targets) {
            let InitField::Positional(v) = *f else {
                return self.eval_expr_flow(file, cid, frame, e, None);
            };
            let flow = match &t.place {
                Some(dest) => self.eval_into((file, cid), frame, v, dest),
                None => self.eval_expr_flow(file, cid, frame, v, t.ty),
            };
            elems.push(match flow {
                EvalFlow::Value(v) => match t.ty.filter(|_| t.place.is_none()) {
                    Some(ty) => self.coerce_comptime(file, span, v, ty),
                    None => v,
                },
                flow => return flow,
            });
        }
        EvalFlow::Value(self.tuple_value(elems))
    }

    /// `eval_destructured` for the value `v`.
    fn store_elems(
        &mut self,
        file: FileId,
        span: Span,
        v: TypedComptime,
        targets: &[ElemTarget<SlotDest>],
    ) -> EvalFlow {
        self.ensure_fields(v.ty);
        let Some(held) = self
            .extract_val_list(&v.val)
            .filter(|l| l.len() == targets.len())
        else {
            return EvalFlow::Value(v);
        };
        let mut elems = Vec::with_capacity(held.len());
        for (i, (val, t)) in held.into_iter().zip(targets).enumerate() {
            let ty = match self.types.get(v.ty) {
                TypeKind::Struct(s) => s.fields[i].ty,
                TypeKind::Array(ArrayTypeInfo { child, .. })
                | TypeKind::Vector(VectorTypeInfo { child, .. }) => *child,
                _ => return EvalFlow::Value(v),
            };
            let elem = TypedComptime::new(ty, val);
            elems.push(match (&t.place, t.ty) {
                (Some(dest), _) => match self.store_whole(file, span, elem, dest) {
                    EvalFlow::Value(v) => v,
                    flow => return flow,
                },
                (None, Some(ty)) => self.coerce_comptime(file, span, elem, ty),
                (None, None) => elem,
            });
        }
        EvalFlow::Value(self.tuple_value(elems))
    }

    fn tuple_value(&mut self, elems: Vec<TypedComptime>) -> TypedComptime {
        let tys: Vec<TypeId> = elems.iter().map(|v| v.ty).collect();
        let vals: Vec<ComptimeVal> = elems.into_iter().map(|v| v.val).collect();
        TypedComptime::new(self.tuple_of(&tys), ComptimeVal::Struct(vals.into()))
    }
}
