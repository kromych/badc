//! Places, and the values that expressions take from them.

use alloc::rc::Rc;

use super::super::body::*;
use super::super::capture::binds_mut;
use super::super::defs::{AdtKind, Res};
use super::super::ty::*;
use super::values::Until;
use super::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};

impl Builder<'_, '_> {
    /// `e` is used by value.
    pub(super) fn consume(&mut self, e: &Expr) -> Res<Operand> {
        if !self.out.is_place(e) {
            return self.walk(e);
        }
        if let Some(&mutable) = self.out.reborrows.get(&expr_key(e)) {
            let place = self.place(e, mutable)?;
            let place = self.deref_step(place);
            return Ok(self.borrowed(place, mutable, e.span));
        }
        let place = self.place(e, false)?;
        Ok(self.consumed(place, e.span))
    }

    /// `e` is borrowed at `span`.
    pub(super) fn borrow(&mut self, e: &Expr, mutable: bool, span: Span) -> Res<Operand> {
        if self.out.reborrows.contains_key(&expr_key(e)) {
            return self.consume(e);
        }
        let place = match self.is_empty_repeat(e) {
            // The operand is evaluated, and the array without elements is a constant.
            true => {
                let value = self.walk(e)?;
                self.new_slot(value, Until::EndOfProgram, e.span)
            }
            false => self.place_or_value(e, mutable)?,
        };
        if place.root != Root::Temp || !place.steps.is_empty() {
            return Ok(self.borrowed(place, mutable, span));
        }
        let ty = self.cx.sema.tys.reference(mutable, place.ty());
        Ok(self.made(ty))
    }

    /// Whether `e` is `[x; 0]`.
    fn is_empty_repeat(&self, e: &Expr) -> bool {
        matches!(e.kind, ExprKind::ArrayRepeat { .. })
            && matches!(self.cx.kind(self.ty(e)), TyKind::Array(_, Const::Value(0)))
    }

    /// The borrow of the operand `e` of a comparison. If a coercion reborrows the operand, that is
    /// the value to borrow.
    pub(super) fn compared(&mut self, e: &Expr) -> Res<Operand> {
        if !self.out.reborrows.contains_key(&expr_key(e)) {
            return self.borrow(e, false, e.span);
        }
        let value = self.consume(e)?;
        let place = self.kept(value, e);
        Ok(self.borrowed(place, false, e.span))
    }

    /// The step from a pointer to its target.
    pub(super) fn deref_step(&mut self, place: Place) -> Place {
        let of = place.typed();
        let target = match self.cx.kind(of.ty) {
            TyKind::Ref(_, t) | TyKind::Ptr(_, t) => t,
            TyKind::Adt(_, args) => args.first().and_then(Arg::ty).unwrap_or(of.ty),
            _ => of.ty,
        };
        let to = self.target_of(of, target);
        place.step(Step::Deref, to)
    }

    /// Whether `*x` for an `x` of type `ty` calls `Deref::deref`.
    fn is_overloaded(&self, ty: Ty) -> bool {
        match self.cx.kind(ty) {
            TyKind::Ref(..) | TyKind::Ptr(..) => false,
            TyKind::Adt(AdtId::Generic(g), _) => Some(g) != self.cx.lang.boxed,
            _ => true,
        }
    }

    /// The type of `*x` for an `x` of type `ty`.
    pub(super) fn target(&mut self, ty: Ty) -> Ty {
        match self.cx.kind(ty) {
            TyKind::Ptr(_, t) => t,
            _ => {
                let target = self.cx.deref(ty).unwrap_or(ty);
                self.cx.resolve(target)
            }
        }
    }

    /// `*place`. For a smart pointer it is the target of the reference that `deref` returns.
    pub(super) fn deref(&mut self, place: Place, mutable: bool, span: Span) -> Place {
        let ty = place.ty();
        if !self.is_overloaded(ty) {
            return self.deref_step(place);
        }
        self.calls_trait(span, |s| {
            let ty = s.cx.show(ty);
            alloc::format!("cannot perform non-const deref coercion on `{ty}`")
        });
        let target = self.target(ty);
        let by = Overloaded::Deref(ty);
        let mutable = mutable && by.has_mutable(self.cx);
        let receiver = self.borrowed(place, mutable, span);
        self.returned_by(by, receiver, None, (mutable, target), span)
    }

    /// The target of the reference that a method returns for `receiver`, a reference as well,
    /// and for `index`.
    fn returned_by(
        &mut self,
        by: Overloaded,
        receiver: Operand,
        index: Option<Operand>,
        (mutable, target): (bool, Ty),
        span: Span,
    ) -> Place {
        self.can_panic();
        let of = self.result_of_overloaded(by, receiver, index, (mutable, target), span);
        let to = self.target_of(of, target);
        Place::new(Root::Returned(by, self.at), of).step(Step::Deref, to)
    }

    /// `n` dereferences of `of`, which `place` is, that the source does not write.
    pub(super) fn derefs(&mut self, place: Place, n: u32, mutable: bool, of: &Expr) -> Place {
        let (mut place, span) = (place, of.span);
        for _ in 0..n {
            if mutable && self.is_manually_drop(place.ty()) && self.is_in_union(of) {
                // An assignment through it would drop what the bytes may not be.
                let message = "not automatically applying `DerefMut` on `ManuallyDrop` union field";
                let error = RustError::new(Phase::Sema, span, message);
                self.flow.errors.push(error);
            }
            place = self.deref(place, mutable, span);
        }
        place
    }

    /// Whether `e` is a part of a union that the source names as such. One that a reference leads
    /// to without a `*` does not count, on which programs rely.
    fn is_in_union(&mut self, e: &Expr) -> bool {
        let (ExprKind::Field { base, .. } | ExprKind::Index { base, .. }) = &e.kind else {
            return false;
        };
        let is_field = matches!(e.kind, ExprKind::Field { .. });
        let is_union = |s: &mut Self, ty: Ty| match s.cx.kind(ty) {
            TyKind::Adt(id, _) => (s.cx.sema.adt_info(id)).is_ok_and(|i| i.kind == AdtKind::Union),
            _ => false,
        };
        let ty = self.ty(base);
        is_field && is_union(self, ty) || self.is_in_union(base)
    }

    fn is_manually_drop(&self, ty: Ty) -> bool {
        matches!(self.cx.kind(ty), TyKind::Adt(id, _) if Some(id) == self.cx.lang.manually_drop)
    }

    /// The place that `e` names; `mutable` if it is written or borrowed mutably. What else `e`
    /// evaluates happens before.
    pub(super) fn place(&mut self, e: &Expr, mutable: bool) -> Res<Place> {
        let is_target = self.is_target;
        // An index or a pointer that leads to the target is read.
        self.is_target &= match &e.kind {
            ExprKind::Path { .. } => true,
            ExprKind::Field { .. } => {
                let derefs = self.out.fields.get(&expr_key(e)).map(|f| f.1);
                derefs == Some(0)
            }
            _ => false,
        };
        let place = self.place_within(e, mutable, is_target);
        self.is_target = is_target;
        place
    }

    /// The same. An assignment to the place has it as its target if `is_target`.
    fn place_within(&mut self, e: &Expr, mutable: bool, is_target: bool) -> Res<Place> {
        let key = expr_key(e);
        match &e.kind {
            ExprKind::Path { .. } => Ok(match self.out.values.get(&key) {
                Some(Value::Local(id)) => self.local(*id),
                Some(&Value::Static(id)) => {
                    self.use_static(id, e);
                    let ty = self.ty(e);
                    let of = self.of_static(id, ty);
                    Place::new(Root::Static(id), of)
                }
                _ => Place::new(Root::Temp, self.ty(e)),
            }),
            ExprKind::Field { base, .. } => {
                let place = self.place_or_value(base, mutable)?;
                let Some(&(index, derefs)) = self.out.fields.get(&key) else {
                    return Ok(Place::new(Root::Temp, self.ty(e)));
                };
                let place = self.derefs(place, derefs, mutable, base);
                let field = self.ty(e);
                let place = self.field(place, index, field)?;
                let is_overlap = matches!(place.steps.last(), Some((Step::Overlap(_), _)));
                if is_overlap && !is_target && !self.raw_places.contains(&key) {
                    self.needs_unsafe("access to union field", e.span);
                }
                Ok(place)
            }
            ExprKind::Index { base, index, .. } => {
                let known = self.out.fields.get(&key).copied();
                let (is_overloaded, derefs) = known.unwrap_or_default();
                let place = self.place_or_value(base, mutable)?;
                let place = self.derefs(place, derefs, mutable, base);
                let elem = self.ty(e);
                if is_overloaded == 0 {
                    let slices = self.indexed_slices(&place);
                    let slices = self.protect(&slices, During::Index, base.span);
                    self.consume(index)?;
                    slices.values.iter().for_each(|v| self.arrives(*v));
                    // The index is compared with the length, for which the whole has to be there.
                    // That does not look at the elements, so it is in no one's way.
                    match self.cx.kind(place.ty()) {
                        _ if self.is_on() => {}
                        TyKind::Slice(_) => {
                            self.borrowed(place.clone(), false, e.span);
                        }
                        _ => self.used(place.clone(), Access::Read, e.span),
                    }
                    self.can_panic();
                    let to = self.element_of(place.typed(), elem);
                    return Ok(place.step(Step::Index, to));
                }
                // `*Index::index(&base, index)`, or the same with `&mut` (Reference,
                // `expr.array.index.trait`). It borrows before it evaluates the index.
                self.calls_trait(e.span, |_| "cannot call non-const operator".into());
                let callee = self.out.callees.get(&key);
                let of_index = callee.and_then(|c| c.args.get(1)?.ty());
                let by = Overloaded::Index(place.ty(), of_index.unwrap_or(self.ty(index)));
                let mutable = mutable && by.has_mutable(self.cx);
                let receiver = self.borrowed(place, mutable, base.span);
                self.in_flight.push(receiver);
                let value = self.consume(index)?;
                self.in_flight.pop();
                let to = of_index.map(|ty| self.fresh(ty));
                let index = self.passed(value, to, index.span);
                Ok(self.returned_by(by, receiver, Some(index), (mutable, elem), base.span))
            }
            ExprKind::Unary { expr, .. } => {
                let place = self.place_or_value(expr, mutable)?;
                let is_raw = matches!(self.cx.kind(place.ty()), TyKind::Ptr(..));
                if is_raw && !self.raw_places.contains(&key) {
                    self.needs_unsafe("dereference of raw pointer", e.span);
                }
                Ok(self.deref(place, mutable, expr.span))
            }
            _ => Ok(Place::new(Root::Temp, self.ty(e))),
        }
    }

    /// The last slice on the way to `place` whose length was compared with an index. It stays the
    /// same one until the last index is evaluated.
    fn indexed_slices(&self, place: &Place) -> Vec<(Place, Look)> {
        if !self.is_on() {
            return Vec::new();
        }
        let is_indexed = |i: &usize| {
            let is_slice = || matches!(self.cx.kind(place.before(*i)), TyKind::Slice(_));
            place.steps[*i].0 == Step::Index && is_slice()
        };
        let last = (0..place.steps.len()).rev().find(is_indexed);
        last.map(|i| (place.up_to(i), Look::Here))
            .into_iter()
            .collect()
    }

    /// A field of a struct, a union, or a tuple.
    fn field(&mut self, place: Place, index: u32, ty: Ty) -> Res<Place> {
        let mut step = Step::Field(index);
        if let TyKind::Adt(id, _) = self.cx.kind(place.ty())
            && self.cx.sema.adt_info(id)?.kind == AdtKind::Union
        {
            step = Step::Overlap(index);
        }
        let to = self.field_type(place.typed(), 0, index, ty);
        Ok(place.step(step, to))
    }

    /// The place that `e` names, or a place for its value.
    pub(super) fn place_or_value(&mut self, e: &Expr, mutable: bool) -> Res<Place> {
        if self.out.is_place(e) {
            return self.place(e, mutable);
        }
        let is_promoted = self.is_promoted(e, mutable);
        let is_target = core::mem::take(&mut self.is_target);
        let mut value = self.walk(e)?;
        self.is_target = is_target;
        if is_promoted {
            return Ok(self.new_slot(value, Until::EndOfProgram, e.span));
        }
        if mutable && self.is_on() {
            // The place can have a supertype. A mutable borrow of it does not become another.
            let ty = self.fresh(value.of.ty);
            value = self.passed(value, Some(ty), e.span);
        }
        Ok(self.kept(value, e))
    }

    /// The value that patterns take apart.
    pub(super) fn scrutinee(&mut self, e: &Expr, pats: &[&Pat]) -> Res<Place> {
        self.scrutinee_as(e, pats, None)
    }

    /// The same for a value that becomes one of the type `to`.
    pub(super) fn scrutinee_as(
        &mut self,
        e: &Expr,
        pats: &[&Pat],
        to: Option<Typed>,
    ) -> Res<Place> {
        if self.out.reborrows.contains_key(&expr_key(e)) {
            let mut value = self.consume(e)?;
            if let Some(to) = to {
                self.pass(value, to, e.span);
                value = self.made(to);
            }
            return Ok(self.kept(value, e));
        }
        let (mut ty, mut through) = (self.ty(e), None);
        while let TyKind::Ref(m, t) = self.cx.kind(ty) {
            through = Some(m && through.unwrap_or(true));
            ty = t;
        }
        let mutable = pats.iter().any(|p| binds_mut(p, through == Some(true)));
        if let Some(to) = to.filter(|_| self.is_on()) {
            if self.out.is_place(e) && self.ty(e) == to.ty {
                // The names of the pattern mean the parts of the place itself.
                let mut place = self.named_place(e, mutable)?;
                let value = self.made(place.typed());
                self.pass(value, to, e.span);
                if mutable {
                    // What a mutable reference stores there has to be of its type.
                    let value = self.made(to);
                    self.pass(value, place.typed(), e.span);
                }
                place.see_as(to);
                return Ok(place);
            }
            // The value is taken, and the pattern takes the one of the written type apart.
            let is_promoted = !self.out.is_place(e) && self.is_promoted(e, mutable);
            let value = self.consume(e)?;
            self.pass(value, to, e.span);
            let value = self.made(to);
            return Ok(match is_promoted {
                true => self.new_slot(value, Until::EndOfProgram, e.span),
                false => self.kept(value, e),
            });
        }
        self.named_place(e, mutable)
    }

    /// The place that `e` names, or a place for its value, which a pattern is for.
    pub(super) fn named_place(&mut self, e: &Expr, mutable: bool) -> Res<Place> {
        let place = self.place_or_value(e, mutable)?;
        if self.out.is_place(e) {
            self.names_place(&place, e.span);
        }
        Ok(place)
    }

    /// Something names `place` without using it. That takes the pointers which lead there.
    pub(super) fn names_place(&mut self, place: &Place, span: Span) {
        if !self.is_on() || place.pointer().is_some() {
            self.event(Event::Name(place.clone()), span);
        }
    }

    /// Uses the parts of `place` that a destructuring assignment to `lhs` stores.
    pub(super) fn take_apart(&mut self, lhs: &Expr, place: Place, span: Span) -> Res<()> {
        let (es, len) = match (&lhs.kind, self.cx.kind(place.ty())) {
            (ExprKind::Path { segs, .. }, _) if segs.len() == 1 && segs[0] == "_" => return Ok(()),
            (ExprKind::Tuple(es), TyKind::Tuple(ts)) => (es, ts.len()),
            (ExprKind::Array(es), TyKind::Array(_, Const::Value(n))) => (es, n as usize),
            // Only `[..]` matches slices of all lengths.
            (ExprKind::Array(_), TyKind::Slice(_)) => return Ok(()),
            (ExprKind::Call { args, .. }, TyKind::Adt(id, _)) => {
                let info = self.cx.sema.adt_info(id)?;
                (args, info.variants.first().map_or(0, |v| v.fields.len()))
            }
            (ExprKind::StructLit(s), TyKind::Adt(id, _)) => {
                let info = self.cx.sema.adt_info(id)?;
                let fields = info.variants.first().map_or(&[][..], |v| &v.fields);
                for (name, e) in &s.fields {
                    let symbol = self.cx.sema.tys.symbol(name);
                    let Some(i) = fields.iter().position(|f| f.name == symbol) else {
                        continue;
                    };
                    let part = self.field_of(&place, 0, i, fields[i].ty);
                    self.take_apart(e, part, span)?;
                }
                return Ok(());
            }
            _ => {
                let value = self.consumed(place, span);
                self.taken_for(lhs, value);
                return Ok(());
            }
        };
        let rest = es
            .iter()
            .position(super::super::expr::is_rest)
            .unwrap_or(es.len());
        for (i, e) in es.iter().enumerate().filter(|(i, _)| *i != rest) {
            let at = if i < rest { i } else { len + i - es.len() };
            let part = match self.cx.kind(place.ty()) {
                TyKind::Tuple(ts) => {
                    let to = self.field_type(place.typed(), 0, at as u32, ts[at]);
                    place.clone().step(Step::Field(at as u32), to)
                }
                TyKind::Array(t, _) => {
                    let to = self.element_of(place.typed(), t);
                    place.clone().step(Step::Element(at as u64, Least(0)), to)
                }
                TyKind::Adt(id, _) => {
                    let ty = self.cx.sema.adt_info(id)?.variants[0].fields[at].ty;
                    self.field_of(&place, 0, at, ty)
                }
                _ => continue,
            };
            self.take_apart(e, part, span)?;
        }
        Ok(())
    }

    /// The field `i` of the variant of the value in `place`, whose declaration gives it the type
    /// `ty`.
    pub(super) fn field_of(&mut self, place: &Place, variant: u32, i: usize, ty: Ty) -> Place {
        let to = self.field_in(place.typed(), variant, i, ty);
        place.clone().step(Step::Field(i as u32), to)
    }

    /// The type of this field in a value of the type `of`.
    pub(super) fn field_in(&mut self, of: Typed, variant: u32, i: usize, ty: Ty) -> Typed {
        let args = match self.cx.kind(of.ty) {
            TyKind::Adt(_, args) => args,
            _ => Rc::new([]),
        };
        let ty = self.cx.sema.tys.subst(ty, &args);
        let ty = self.cx.normalize(ty);
        let ty = self.cx.resolve(ty);
        self.field_type(of, variant, i as u32, ty)
    }

    /// Assigns `value`, or what [`Self::take_apart`] has found, to `lhs`.
    pub(super) fn assign(&mut self, lhs: &Expr, value: Option<Operand>, span: Span) -> Res<()> {
        let is_rest = super::super::expr::is_rest;
        match &lhs.kind {
            ExprKind::Tuple(es) | ExprKind::Array(es) | ExprKind::Call { args: es, .. } => {
                let mut es = es.iter().filter(|e| !is_rest(e));
                es.try_for_each(|e| self.assign(e, None, e.span))
            }
            ExprKind::StructLit(s) => {
                let mut fields = s.fields.iter();
                fields.try_for_each(|(_, e)| self.assign(e, None, e.span))
            }
            ExprKind::Path { segs, .. } if segs.len() == 1 && segs[0] == "_" => Ok(()),
            _ => {
                let value = value.or_else(|| self.taken_of(lhs));
                self.is_target = true;
                let place = self.place_or_value(lhs, true)?;
                self.is_target = false;
                let to = place.typed();
                let is_dropped = self.is_on() && self.borrows.is_dropped(to.ty);
                if is_dropped {
                    self.event(Event::Drop(place.clone()), span);
                    self.drops_at(self.at);
                }
                self.used(place, Access::Assign, span);
                if is_dropped {
                    // The new value is there even if the destructor of the old one panics.
                    self.can_panic();
                }
                if let Some(value) = value {
                    self.pass(value, to, span);
                }
                Ok(())
            }
        }
    }

    /// `&raw` reads neither the place nor the unions that it is in.
    pub(super) fn borrow_raw(&mut self, e: &Expr, mutable: bool, span: Span) -> Res<Operand> {
        let known = self.raw_places.len();
        let mut inner = e;
        loop {
            self.raw_places.push(expr_key(inner));
            let ExprKind::Field { base, .. } = &inner.kind else {
                break;
            };
            match self.cx.kind(self.ty(base)) {
                TyKind::Adt(id, _) if self.cx.sema.adt_info(id)?.kind == AdtKind::Union => {
                    inner = base;
                }
                _ => break,
            }
        }
        let outer = core::mem::replace(&mut self.is_raw, true);
        let value = self.borrow(e, mutable, span);
        self.is_raw = outer;
        let value = value?;
        self.raw_places.truncate(known);
        // The pointer has no lifetime of its own.
        let (ty, lives) = match self.cx.kind(value.of.ty) {
            TyKind::Ref(_, t) => {
                let ty = self.cx.sema.tys.mk(TyKind::Ptr(mutable, t));
                (ty, self.target_of(value.of, t).lives)
            }
            _ => (value.of.ty, value.of.lives),
        };
        Ok(self.made(Typed { ty, lives }))
    }
}
