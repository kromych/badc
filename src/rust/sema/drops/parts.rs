//! What drops a value: the destructor of its type and the destructors of its parts, one after
//! the other. A panic in one of these steps goes on with those after it.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ops::Range;

use super::Res;
use super::moves::Step;
use super::scopes::Drops;
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::sema::lower::{block, cast, hir, let_local, local, pat, stmt, unary, unit};
use crate::rust::sema::typeck::capture::Step as Part;
use crate::rust::span::Span;
use crate::rust::types::*;

/// A value that has to be dropped, or a part of it.
#[derive(Debug, Clone)]
pub(super) struct Value {
    pub ty: TypeId,
    /// The variable that is true while the value is there. A part without one is there with
    /// the whole, and a variable without one as long as its scope lasts.
    pub flag: Option<LocalId>,
    /// The parts that are moved separately.
    pub parts: Vec<(Step, Value)>,
}

impl Value {
    pub fn whole(ty: TypeId) -> Self {
        let (flag, parts) = (None, Vec::new());
        Self { ty, flag, parts }
    }

    /// Calls `f` with the parts that make up the one at `steps`.
    pub fn each_at(&self, steps: &[Step], f: &mut dyn FnMut(&Value)) {
        let Some((first, rest)) = steps.split_first() else {
            return f(self);
        };
        let parts = self.parts.iter().filter(|(step, _)| first.has(*step));
        parts.for_each(|(_, part)| part.each_at(rest, f));
    }

    fn part(&self, step: Step) -> Option<&Value> {
        let mut parts = self.parts.iter();
        parts.find(|(s, _)| *s == step).map(|(_, v)| v)
    }

    pub fn flags(&self, out: &mut Vec<LocalId>) {
        out.extend(self.flag);
        self.parts.iter().for_each(|(_, v)| v.flags(out));
    }
}

/// The cleanups of a function. A program that ends with a panic has none, nor do cleanups.
pub(super) struct Cleanups {
    pub list: Vec<HirCleanup>,
    pub is_on: bool,
}

impl Cleanups {
    /// A cleanup that runs `stmts` and then `outer`, or that one if there is nothing to run.
    pub fn add(&mut self, stmts: Vec<HirStmt>, outer: Option<CleanupId>) -> Option<CleanupId> {
        if stmts.is_empty() || !self.is_on {
            return outer;
        }
        let block = HirBlock {
            stmts,
            ..HirBlock::empty(Span::DUMMY)
        };
        let is_used = true;
        self.list.push(HirCleanup {
            block,
            outer,
            is_used,
        });
        Some(CleanupId(self.list.len() as u32 - 1))
    }
}

/// One of the steps that drop a value.
enum Action {
    /// Calls the destructor of the type itself.
    Own(FnId),
    /// Drops the part in this place, of which parts can be gone.
    Part(HirExpr, Option<Value>),
    /// Drops the fields of the variant that an enum has.
    Fields,
    /// Drops the elements of a slice.
    Elements(TypeId),
    /// Drops the value of a trait object.
    Object,
}

impl Drops<'_> {
    /// What `make` adds for a cleanup.
    pub(super) fn cleanup_of(
        &mut self,
        make: impl FnOnce(&mut Self, &mut Vec<HirStmt>) -> Res<()>,
    ) -> Res<Vec<HirStmt>> {
        let mut out = Vec::new();
        let is_on = core::mem::replace(&mut self.cleanups.is_on, false);
        let made = make(self, &mut out);
        self.cleanups.is_on = is_on;
        made.map(|()| out)
    }

    /// Drops what is left of the value `v` in `place`. A panic runs `outer` after the rest of it.
    pub(super) fn drop_value(
        &mut self,
        v: &Value,
        place: HirExpr,
        outer: Option<CleanupId>,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        let mut own = Vec::new();
        match v.parts.is_empty() {
            true => self.drop_call(place, &mut own)?,
            false => self.drop_by_steps(v, &place, outer, &mut own)?,
        }
        match v.flag {
            Some(flag) if !own.is_empty() => out.push(when(self.variable(flag), own)),
            _ => out.append(&mut own),
        }
        Ok(())
    }

    /// Calls the function that drops the value in `place`, if its type needs that.
    pub(super) fn drop_call(&mut self, place: HirExpr, out: &mut Vec<HirStmt>) -> Res<()> {
        let Some(callee) = self.sema.get_or_create_drop_glue(place.ty, place.span)? else {
            return Ok(());
        };
        // The destructor gets a reference.
        let place = self.aligned(place, out);
        let args = alloc::vec![self.pointer_to(place)];
        let kind = HirExprKind::CallDirect { callee, args };
        out.push(stmt(hir(kind, TY_UNIT, Span::DUMMY)));
        Ok(())
    }

    /// The place, or a variable with its value if it can have a lower alignment than its type.
    fn aligned(&mut self, place: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        if !is_packed(&self.sema.types, &place) {
            return place;
        }
        let id = self.temp("aligned", place.ty, place.span);
        out.push(let_local(id, place));
        self.variable(id)
    }

    /// Drops the value `v` in `place`, whose parts are dropped one by one.
    pub(super) fn drop_by_steps(
        &mut self,
        v: &Value,
        place: &HirExpr,
        outer: Option<CleanupId>,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        // The elements of an array are dropped by references to slices of it.
        if let TypeKind::Array { .. } = self.sema.types.get(v.ty) {
            let place = self.aligned(place.clone(), out);
            let steps = self.steps(v, &place)?;
            return self.in_turn(&steps, v, &place, outer, out);
        }
        let steps = self.steps(v, place)?;
        self.in_turn(&steps, v, place, outer, out)
    }

    fn steps(&mut self, v: &Value, place: &HirExpr) -> Res<Vec<Action>> {
        let own = self.sema.resolve_drop_impl_fn(v.ty)?.map(Action::Own);
        if self.sema.box_inner_ty(v.ty).is_some() {
            // The destructor of a box frees its memory.
            let content = self.sema.part_of(place.clone(), Part::Deref)?;
            let mut steps = Vec::with_capacity(2);
            if self.needs_drop(content.ty) {
                steps.push(Action::Part(content, v.part(Step::Boxed).cloned()));
            }
            steps.extend(own);
            return Ok(steps);
        }
        let mut steps: Vec<Action> = own.into_iter().collect();
        match *self.sema.types.get(v.ty) {
            // The destructor of a coroutine drops what its state has.
            _ if self.sema.types.is_state(v.ty) => {}
            TypeKind::Struct(_) | TypeKind::Tuple(_) => {
                for i in 0.. {
                    let Some(ty) = self.part_ty(v.ty, Step::Field(i)) else {
                        break;
                    };
                    if self.needs_drop(ty) {
                        let field = Part::Field(i as u32);
                        let field = self.sema.part_of(place.clone(), field)?;
                        steps.push(Action::Part(field, v.part(Step::Field(i)).cloned()));
                    }
                }
            }
            TypeKind::Enum(_) => steps.push(Action::Fields),
            TypeKind::Array { elem, len } if v.parts.is_empty() => {
                let slice = self.sema.types.intern_slice(elem);
                let ty = self.sema.types.intern_ptr(true, slice);
                let array_ptr = Box::new(self.pointer_to(place.clone()));
                let kind = HirExprKind::ArrayToSlice { array_ptr, len };
                let elements = unary(UnaryOp::Deref, hir(kind, ty, place.span), slice);
                steps.push(Action::Part(elements, None));
            }
            TypeKind::Array { elem, .. } => {
                for (step, part) in &v.parts {
                    if let Step::Elements { from, to, .. } = *step {
                        let elements = self.elements(place, elem, from..to);
                        steps.push(Action::Part(elements, Some(part.clone())));
                    }
                }
            }
            TypeKind::Slice(elem) => steps.push(Action::Elements(elem)),
            TypeKind::DynTrait(_) => steps.push(Action::Object),
            _ => {}
        }
        Ok(steps)
    }

    /// These elements of the array in `place`: one as itself, and more as a slice.
    fn elements(&mut self, place: &HirExpr, elem: TypeId, range: Range<u64>) -> HirExpr {
        let span = place.span;
        let index = HirExpr::int(range.start.into(), TY_USIZE, span);
        let (base, index) = (Box::new(place.clone()), Box::new(index));
        let first = hir(HirExprKind::Index { base, index }, elem, span);
        let len = range.end - range.start;
        if len == 1 {
            return first;
        }
        let slice = self.sema.types.intern_slice(elem);
        let ty = self.sema.types.intern_ptr(true, slice);
        let ptr = Box::new(self.pointer_to(first));
        let len = Box::new(HirExpr::int(len.into(), TY_USIZE, span));
        let kind = HirExprKind::MakeSlice { ptr, len };
        unary(UnaryOp::Deref, hir(kind, ty, span), slice)
    }

    fn in_turn(
        &mut self,
        steps: &[Action],
        v: &Value,
        place: &HirExpr,
        outer: Option<CleanupId>,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        let mut rest = alloc::vec![outer; steps.len()];
        if self.cleanups.is_on {
            for i in (1..steps.len()).rev() {
                let last = self.cleanup_of(|s, out| s.perform(&steps[i], v, place, None, out))?;
                rest[i - 1] = self.cleanups.add(last, rest[i]);
            }
        }
        for (step, rest) in steps.iter().zip(rest) {
            self.enter(rest, out);
            self.perform(step, v, place, rest, out)?;
        }
        self.enter(outer, out);
        Ok(())
    }

    fn perform(
        &mut self,
        step: &Action,
        v: &Value,
        place: &HirExpr,
        outer: Option<CleanupId>,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        match step {
            Action::Own(callee) => {
                let ty = self.sema.types.intern_ref(true, v.ty);
                let args = alloc::vec![cast(self.pointer_to(place.clone()), ty)];
                let callee = *callee;
                let kind = HirExprKind::CallDirect { callee, args };
                out.push(stmt(hir(kind, TY_UNIT, place.span)));
            }
            Action::Part(place, Some(part)) => self.drop_value(part, place.clone(), outer, out)?,
            Action::Part(place, None) => self.drop_call(place.clone(), out)?,
            Action::Fields => self.drop_fields(v, place, outer, out)?,
            Action::Elements(elem) => self.drop_elements(place, *elem, outer, out)?,
            Action::Object => {
                let ptr = Box::new(self.pointer_to(place.clone()));
                out.push(stmt(hir(HirExprKind::DropDyn(ptr), TY_UNIT, place.span)));
            }
        }
        Ok(())
    }

    /// Drops the fields of the variant that the enum in `place` has.
    fn drop_fields(
        &mut self,
        v: &Value,
        place: &HirExpr,
        outer: Option<CleanupId>,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        let TypeKind::Enum(e) = self.sema.types.get(v.ty).clone() else {
            return Ok(());
        };
        let span = place.span;
        let of = |s: &Step| match *s {
            Step::Payload(variant, _) => Some(variant),
            _ => None,
        };
        let (mut arms, mut is_rest_dropped) = (Vec::new(), false);
        for (index, variant) in e.variants.iter().enumerate() {
            // The variants from which nothing moves are dropped as a whole.
            let mut split = v.parts.iter().filter_map(|(s, _)| of(s));
            if !v.parts.is_empty() && !split.any(|i| i == index) {
                is_rest_dropped |= variant.fields.iter().any(|f| self.needs_drop(f.ty));
                continue;
            }
            let (mut fields, mut steps) = (Vec::new(), Vec::new());
            for (i, f) in variant.fields.iter().enumerate() {
                if self.needs_drop(f.ty) {
                    let ty = self.sema.types.intern_ref(true, f.ty);
                    let id = self.temp("part", ty, span);
                    let kind = HirPatKind::Binding {
                        local: id,
                        by: BindBy::Dropped,
                        subpat: None,
                    };
                    fields.push((i, pat(kind, f.ty, span)));
                    let field = unary(UnaryOp::Deref, local(id, ty, span), f.ty);
                    steps.push(Action::Part(
                        field,
                        v.part(Step::Payload(index, i)).cloned(),
                    ));
                }
            }
            if steps.is_empty() {
                continue;
            }
            let mut stmts = Vec::new();
            self.in_turn(&steps, v, place, outer, &mut stmts)?;
            let kind = HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                variant_idx: index,
                fields,
            }));
            arms.push((pat(kind, v.ty, span), stmts));
        }
        if arms.is_empty() {
            return Ok(());
        }
        if arms.len() < e.variants.len() {
            let mut rest = Vec::new();
            if is_rest_dropped {
                self.drop_call(place.clone(), &mut rest)?;
            }
            arms.push((pat(HirPatKind::Wildcard, v.ty, span), rest));
        }
        let arm = |(pat, stmts)| HirMatchArm {
            pat,
            guard: None,
            body: block(stmts, unit(span)),
            span,
        };
        let kind = HirExprKind::Match(Box::new(HirMatch {
            scrutinee: Box::new(place.clone()),
            arms: arms.into_iter().map(arm).collect(),
            drop_before_else: false,
        }));
        out.push(stmt(hir(kind, TY_UNIT, span)));
        Ok(())
    }

    /// Drops the elements of the slice in `place`. A panic goes on with the element after that
    /// in which it was.
    fn drop_elements(
        &mut self,
        place: &HirExpr,
        elem: TypeId,
        outer: Option<CleanupId>,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        let next = self.temp("next", TY_USIZE, place.span);
        out.push(let_local(next, HirExpr::int(0, TY_USIZE, place.span)));
        if self.cleanups.is_on {
            let last = self.cleanup_of(|s, out| s.drop_from(next, place, elem, out))?;
            let rest = self.cleanups.add(last, outer);
            self.enter(rest, out);
        }
        self.drop_from(next, place, elem, out)?;
        self.enter(outer, out);
        Ok(())
    }

    /// Drops the elements from the index in the variable `next` on.
    fn drop_from(
        &mut self,
        next: LocalId,
        place: &HirExpr,
        elem: TypeId,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        let span = place.span;
        let index = || local(next, TY_USIZE, span);
        let slice = self.pointer_to(place.clone());
        let len = hir(
            HirExprKind::SliceLen(Box::new(slice.clone())),
            TY_USIZE,
            span,
        );
        let label = self.sema.fresh_label_id();
        let done = HirExprKind::Break {
            label,
            value: None,
            exit: None,
        };
        let is_done = HirExprKind::Binary {
            op: BinOpKind::Ge,
            lhs: Box::new(index()),
            rhs: Box::new(len),
        };
        let done = when(
            hir(is_done, TY_BOOL, span),
            alloc::vec![stmt(hir(done, TY_NEVER, span))],
        );
        let ty = self.sema.types.intern_ptr(true, elem);
        let first = hir(HirExprKind::SlicePtr(Box::new(slice)), ty, span);
        let size = hir(HirExprKind::SizeOf(elem), TY_USIZE, span);
        let offset = HirExpr::wrapping(BuiltinIntOp::OffsetMul, index(), size);
        let address = cast(first, TY_USIZE);
        let address = HirExpr::wrapping(BuiltinIntOp::OffsetAdd, address, offset);
        let at = self.temp("at", ty, span);
        let one = HirExpr::int(1, TY_USIZE, span);
        let step = HirExpr::wrapping(BuiltinIntOp::WrappingAdd, index(), one);
        let mut stmts = alloc::vec![
            done,
            let_local(at, cast(address, ty)),
            assign(index(), step)
        ];
        let element = unary(UnaryOp::Deref, local(at, ty, span), elem);
        self.drop_call(element, &mut stmts)?;
        let body = HirBlock {
            stmts,
            ..HirBlock::empty(span)
        };
        let kind = HirExprKind::endless(label, body);
        out.push(stmt(hir(kind, TY_UNIT, span)));
        Ok(())
    }

    /// The type of the part at `step` of a value of the type `ty`.
    pub(super) fn part_ty(&mut self, ty: TypeId, step: Step) -> Option<TypeId> {
        if step == Step::Boxed {
            return self.sema.box_inner_ty(ty);
        }
        match (self.sema.types.get(ty), step) {
            (TypeKind::Struct(s), Step::Field(i)) => s.fields.get(i).map(|f| f.ty),
            (TypeKind::Tuple(t), Step::Field(i)) => t.elems.get(i).copied(),
            (TypeKind::Enum(e), Step::Payload(v, i)) => {
                let fields = e.variants.get(v).map(|v| &v.fields)?;
                fields.get(i).map(|f| f.ty)
            }
            (&TypeKind::Array { elem, .. }, Step::Elements { from, to, .. }) => {
                Some(match to - from {
                    1 => elem,
                    _ => self.sema.types.intern_slice(elem),
                })
            }
            _ => None,
        }
    }

    pub(super) fn pointer_to(&mut self, place: HirExpr) -> HirExpr {
        let ty = self.sema.types.intern_ptr(true, place.ty);
        match place.kind {
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => match expr.ty == ty {
                true => *expr,
                false => cast(*expr, ty),
            },
            kind => unary(UnaryOp::RawAddrOfMut, HirExpr { kind, ..place }, ty),
        }
    }
}

pub(super) fn assign(lhs: HirExpr, rhs: HirExpr) -> HirStmt {
    let span = rhs.span;
    let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
    stmt(hir(HirExprKind::Assign { lhs, rhs }, TY_UNIT, span))
}

/// `if cond { stmts }`.
pub(super) fn when(cond: HirExpr, stmts: Vec<HirStmt>) -> HirStmt {
    let span = cond.span;
    let then_blk = Box::new(HirBlock {
        stmts,
        ..HirBlock::empty(span)
    });
    let kind = HirExprKind::If {
        cond: Box::new(cond),
        then_blk,
        else_expr: None,
    };
    stmt(hir(kind, TY_UNIT, span))
}

/// Whether the place can have a lower alignment than its type.
pub(super) fn is_packed(types: &TypeTable, place: &HirExpr) -> bool {
    match &place.kind {
        HirExprKind::Field { base, .. } => {
            types.packed_align(base.ty).is_some() || is_packed(types, base)
        }
        _ => false,
    }
}
