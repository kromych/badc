//! Places, and the values that expressions take from them.

use alloc::rc::Rc;

use super::super::body::*;
use super::super::capture::binds_mut;
use super::super::defs::{AdtKind, Res};
use super::super::ty::*;
use super::values::Until;
use super::*;
use crate::rust::ast::*;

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
        let place = self.place_or_value(e, mutable)?;
        if place.root != Root::Temp || !place.steps.is_empty() {
            return Ok(self.borrowed(place, mutable, span));
        }
        let ty = self.cx.sema.tys.reference(mutable, place.ty());
        Ok(self.made(ty))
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
        let target = self.target(ty);
        self.returned_by(place, mutable, Overloaded::Deref(ty), target, None, span)
    }

    /// The target of the reference that a method returns for `place`, which it borrows, and for
    /// `index`. The reference is mutable if there is such a method and it is needed.
    fn returned_by(
        &mut self,
        place: Place,
        mutable: bool,
        by: Overloaded,
        target: Ty,
        index: Option<Operand>,
        span: Span,
    ) -> Place {
        let mutable = mutable && self.has_mutable(by);
        let receiver = self.borrowed(place, mutable, span);
        self.can_panic();
        let of = self.result_of_overloaded(by, receiver, index, (mutable, target), span);
        let to = self.target_of(of, target);
        Place::new(Root::Returned(by, self.at), of).step(Step::Deref, to)
    }

    /// Whether the type implements `DerefMut` or `IndexMut`.
    fn has_mutable(&mut self, by: Overloaded) -> bool {
        let (ty, name) = match by {
            Overloaded::Deref(ty) => (ty, "DerefMut"),
            Overloaded::Index(ty) => (ty, "IndexMut"),
        };
        let Some(trait_id) = self.cx.sema.core_trait_id("ops", name) else {
            return false;
        };
        let impls = self.cx.sema.head_of(ty);
        match impls {
            Some(head) => !self
                .cx
                .sema
                .impls_for(trait_id, Some(head), false)
                .is_empty(),
            // A bound tells it, which the type check has seen.
            None => true,
        }
    }

    pub(super) fn derefs(&mut self, place: Place, n: u32, mutable: bool, span: Span) -> Place {
        (0..n).fold(place, |p, _| self.deref(p, mutable, span))
    }

    /// The place that `e` names; `mutable` if it is written or borrowed mutably. What else `e`
    /// evaluates happens before.
    pub(super) fn place(&mut self, e: &Expr, mutable: bool) -> Res<Place> {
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
                let place = self.derefs(place, derefs, mutable, base.span);
                let field = self.ty(e);
                let place = self.field(place, index, field)?;
                let is_overlap = matches!(place.steps.last(), Some((Step::Overlap(_), _)));
                if is_overlap && !self.is_target && !self.raw_places.contains(&key) {
                    self.needs_unsafe("access to union field", e.span);
                }
                Ok(place)
            }
            ExprKind::Index { base, index, .. } => {
                let known = self.out.fields.get(&key).copied();
                let (is_overloaded, derefs) = known.unwrap_or_default();
                let place = self.place_or_value(base, mutable)?;
                let place = self.derefs(place, derefs, mutable, base.span);
                let index = self.consume(index)?;
                let elem = self.ty(e);
                if is_overloaded == 0 {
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
                let by = Overloaded::Index(place.ty());
                Ok(self.returned_by(place, mutable, by, elem, Some(index), base.span))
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
        let value = self.walk(e)?;
        if is_promoted {
            return Ok(self.new_slot(value, Until::EndOfProgram, e.span));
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
            // The value is taken, and the pattern takes the one of the written type apart.
            let value = self.consume(e)?;
            self.pass(value, to, e.span);
            let value = self.made(to);
            return Ok(self.kept(value, e));
        }
        self.place_or_value(e, mutable)
    }

    /// Uses the parts of `place` that a destructuring assignment to `lhs` stores.
    pub(super) fn take_apart(&mut self, lhs: &Expr, place: Place, span: Span) -> Res<()> {
        let (es, len) = match (&lhs.kind, self.cx.kind(place.ty())) {
            (ExprKind::Path { segs, .. }, _) if segs.len() == 1 && segs[0] == "_" => return Ok(()),
            (ExprKind::Tuple(es), TyKind::Tuple(ts)) => (es, ts.len()),
            (ExprKind::Array(es), TyKind::Array(_, Const::Value(n))) => (es, n as usize),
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
                    place.clone().step(Step::Element(at as u64), to)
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
        let value = self.borrow(e, mutable, span)?;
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
