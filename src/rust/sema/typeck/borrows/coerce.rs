//! What coercions and casts demand of lifetimes (Reference, `coerce.types`). The type check has
//! found that they are possible.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::defs::Head;
use super::super::flow::{Overloaded, Typed};
use super::super::positions::Variance;
use super::super::select::Holds;
use super::super::ty::*;
use super::Borrows;
use super::bounds::Known;
use super::closures::Reached;
use super::lives::{Life, Live, Lives};
use super::normal::Rest;
use crate::rust::ast::{Family, FnKind};

/// A deref coercion takes no more steps than the type check does.
const MAX_DEREFS: usize = 64;

/// The references that lead to a value, the outermost first, and whether they are mutable. A
/// new reference to it has the lifetime `to`.
#[derive(Default)]
struct Crossed {
    of: Vec<(Life, bool)>,
    to: Option<Life>,
}

/// The variance of what a pointer points to.
fn behind(mutable: bool) -> Variance {
    match mutable {
        true => Variance::Invariant,
        false => Variance::Covariant,
    }
}

impl Borrows<'_, '_> {
    /// A value of the type `from` becomes one of the type `to`.
    pub(in super::super) fn convert(&mut self, from: Typed, to: Typed) {
        if from == to || !self.is_on {
            return;
        }
        let (from, to) = (self.live(from), self.live(to));
        self.becomes(&from, &to);
    }

    fn becomes(&mut self, from: &Live, to: &Live) {
        if from.ty == to.ty && !self.has_object_behind(from.ty) {
            return self.flow(from.ty, &from.lives, &to.lives);
        }
        if let Some((from, to)) = self.both_revealed(from, to) {
            return self.flow(from.ty, &from.lives, &to.lives);
        }
        if !self.coerces(from, to) {
            self.guess(from, to);
        }
    }

    /// Whether the type is a mutable pointer to an object. A coercion can shorten the bound of
    /// the object, although the target of the pointer is invariant.
    fn has_object_behind(&mut self, ty: Ty) -> bool {
        match self.cx.kind(ty) {
            TyKind::Ref(true, t) | TyKind::Ptr(true, t) => {
                matches!(self.cx.kind(t), TyKind::Dyn(_))
            }
            TyKind::Adt(id, args) => {
                let is_behind =
                    |s: &mut Self, a: &Arg| a.ty().is_some_and(|t| s.has_object_behind(t));
                args.iter().any(|a| is_behind(self, a)) && self.is_coerced_pointer(id)
            }
            _ => false,
        }
    }

    /// Whether the type is a pointer to values that can lose their size.
    fn is_coerced_pointer(&mut self, id: AdtId) -> bool {
        let Some(coerce) = self.cx.lang.coerce_unsized else {
            return false;
        };
        let impls = self.cx.sema.impls_for(coerce, Some(Head::Adt(id)), false);
        !impls.is_empty()
    }

    /// Nothing tells what `from` and `to` have to do with each other.
    fn guess(&mut self, from: &Live, to: &Live) {
        let never = self.cx.sema.tys.never;
        if from.ty == never || from.lives.is_empty() || to.lives.is_empty() {
            return;
        }
        self.guesses += 1;
        let lives = self.mixed(&from.lives, to.ty);
        self.flow(to.ty, &lives, &to.lives);
    }

    /// Whether the types are those of a coercion, whose demands are noted.
    fn coerces(&mut self, from: &Live, to: &Live) -> bool {
        match (self.cx.kind(from.ty), self.cx.kind(to.ty)) {
            (TyKind::Never, _) => true,
            (TyKind::Ref(is_mut, a), TyKind::Ref(m, b)) => {
                let crossed = Crossed {
                    of: alloc::vec![(from.lives[0], is_mut)],
                    to: Some(to.lives[0]),
                };
                let (a, b) = (
                    self.behind(a, &from.lives[1..]),
                    self.behind(b, &to.lives[1..]),
                );
                self.target_becomes(a, &b, m, crossed)
            }
            (TyKind::Ref(_, a), TyKind::Ptr(m, b)) => {
                let (a, b) = (self.behind(a, &from.lives[1..]), self.behind(b, &to.lives));
                self.target_becomes(a, &b, m, Crossed::default())
            }
            (TyKind::Ptr(_, a), TyKind::Ptr(m, b)) => {
                let (a, b) = (self.behind(a, &from.lives), self.behind(b, &to.lives));
                self.target_becomes(a, &b, m, Crossed::default())
            }
            (TyKind::Adt(i, x), TyKind::Adt(j, y)) if i == j => {
                let part = |s: &mut Self, a: &Live, b: &Live| {
                    if !s.unsizes(a, b, false) {
                        s.becomes(a, b);
                    }
                };
                self.adt_becomes(i, (&x, from), (&y, to), part)
            }
            (TyKind::FnDef(..) | TyKind::FnPtr(_) | TyKind::Closure(..), TyKind::FnPtr(f)) => {
                self.becomes_pointer(from, &f, to);
                true
            }
            _ => false,
        }
    }

    fn behind(&self, ty: Ty, lives: &[Life]) -> Live {
        let lives = lives.to_vec();
        Live { ty, lives }
    }

    /// The target `from` of a pointer becomes `to` behind a pointer that is mutable or not.
    /// `crossed` are the references that lead to `from`.
    fn target_becomes(
        &mut self,
        from: Live,
        to: &Live,
        mutable: bool,
        mut crossed: Crossed,
    ) -> bool {
        let found = self.reaches_target(from, to, mutable, &mut crossed);
        if let Some(to) = crossed.to {
            // What is behind a shared reference does not need those before it.
            for (life, is_mut) in crossed.of.into_iter().rev() {
                self.lives.outlives(life, to);
                if !is_mut {
                    break;
                }
            }
        }
        found
    }

    fn reaches_target(
        &mut self,
        mut from: Live,
        to: &Live,
        mutable: bool,
        crossed: &mut Crossed,
    ) -> bool {
        for _ in 0..MAX_DEREFS {
            if let (TyKind::Dyn(_), TyKind::Dyn(d)) = (self.cx.kind(from.ty), self.cx.kind(to.ty)) {
                self.upcast(&from, to, &d);
                return true;
            }
            if from.ty == to.ty {
                let shape = self.shape(to.ty).in_place(behind(mutable));
                self.lives.flow(&shape, &from.lives, &to.lives);
                return true;
            }
            if self.unsizes(&from, to, mutable) {
                return true;
            }
            // `&T` becomes `&U` if `T: Deref<Target = U>`, and `&mut T` becomes `&mut U` if
            // `T: DerefMut<Target = U>`.
            from = match self.cx.kind(from.ty) {
                TyKind::Ref(is_mut, t) => {
                    if mutable && !is_mut {
                        self.not_mutable("a `&` reference");
                    }
                    crossed.of.push((from.lives[0], is_mut));
                    self.behind(t, &from.lives[1..])
                }
                TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.cx.lang.boxed => {
                    let Some(t) = args[0].ty() else {
                        return false;
                    };
                    let count = self.count(t);
                    self.behind(t, &from.lives[..count])
                }
                _ => {
                    if self.cx.deref(from.ty).is_none() {
                        return false;
                    }
                    let of = self.typed(&from);
                    let target = self.projected_to(("ops", "Deref", "Target"), &[of]);
                    let by = Overloaded::Deref(from.ty);
                    if mutable && !by.has_mutable(self.cx) {
                        let what = by.describe(self.cx, true);
                        self.not_mutable(&what);
                    }
                    self.live(target)
                }
            };
        }
        false
    }

    /// The target of a mutable reference is in what `what` names.
    fn not_mutable(&mut self, what: &str) {
        let message = alloc::format!("cannot borrow data in {what} as mutable");
        self.error(self.lives.cause.span, message);
    }

    /// Whether `from: Unsize<to>`.
    fn unsizes(&mut self, from: &Live, to: &Live, mutable: bool) -> bool {
        match (self.cx.kind(from.ty), self.cx.kind(to.ty)) {
            (TyKind::Array(a, _), TyKind::Slice(b)) if a == b => {
                let shape = self.shape(a).in_place(behind(mutable));
                self.lives.flow(&shape, &from.lives, &to.lives);
                true
            }
            (TyKind::Slice(_) | TyKind::Str, TyKind::Dyn(_)) => false,
            (TyKind::Dyn(_), TyKind::Dyn(d)) => {
                self.upcast(from, to, &d);
                true
            }
            (_, TyKind::Dyn(d)) => {
                // The impl can be one for shorter lifetimes.
                let own = self.open_live(from.ty);
                let shape = self.shape(from.ty).in_place(behind(mutable));
                self.lives.flow(&shape, &from.lives, &own.lives);
                let from = &own;
                if let Some(&bound) = to.lives.last() {
                    self.type_outlives(from, bound);
                }
                let of_object = &to.lives[..to.lives.len() - 1];
                for goal in self.bounds_as_object(from, &d, of_object) {
                    self.prove(&goal);
                }
                true
            }
            // The last field of a struct loses its size (Reference, `coerce.unsize.composite`).
            (TyKind::Adt(i, x), TyKind::Adt(j, y))
                if i == j && x != y && self.cx.probe(|cx| cx.unsize(from.ty, to.ty)) =>
            {
                let tails = (self.last_field(i, &x, from), self.last_field(i, &y, to));
                self.adt_becomes(i, (&x, from), (&y, to), |_, _, _| {});
                if let (Some(a), Some(b)) = tails {
                    self.unsizes(&a, &b, mutable);
                }
                true
            }
            _ => false,
        }
    }

    fn last_field(&mut self, id: AdtId, args: &Args, of: &Live) -> Option<Live> {
        let info = self.cx.sema.adt_info(id);
        let info = self.ok(info)?;
        let fields = &info.variants.first()?.fields;
        let index = fields.len().checked_sub(1)?;
        let ty = self.cx.sema.tys.subst(fields[index].ty, args);
        let ty = self.normal_ty(ty);
        let of = self.typed(of);
        let field = self.field_type(of, 0, index as u32, ty);
        Some(self.live(field))
    }

    /// A trait object becomes one of a supertrait, or one with fewer auto traits.
    fn upcast(&mut self, from: &Live, to: &Live, d: &DynTy) {
        let (Some((&a, own)), Some((&b, _))) = (from.lives.split_last(), to.lives.split_last())
        else {
            return;
        };
        self.lives.outlives(a, b);
        if let TyKind::Dyn(of) = self.cx.kind(from.ty)
            && (&of.principal, &of.assocs) == (&d.principal, &d.assocs)
        {
            // The rest of the types is the same.
            let own = [own, &[b]].concat();
            return self.equate(to.ty, &own, &to.lives);
        }
        let of_object = &to.lives[..to.lives.len() - 1];
        let goals = self.bounds_as_object(from, d, of_object);
        for goal in goals {
            self.prove(&goal);
        }
    }

    /// `S<.., T, ..>` becomes `S<.., U, ..>`: `part` is for the arguments that differ.
    fn adt_becomes(
        &mut self,
        id: AdtId,
        (from_args, from): (&[Arg], &Live),
        (to_args, to): (&[Arg], &Live),
        part: impl Fn(&mut Self, &Live, &Live),
    ) -> bool {
        let variance = self.cx.sema.adt_variance(id);
        let Some(variance) = self.ok(variance) else {
            return true;
        };
        let (mut a, mut b) = (Rest(&from.lives), Rest(&to.lives));
        for v in &variance.lifetimes {
            let (x, y) = (a.take(1)[0], b.take(1)[0]);
            self.lives.relate(*v, x, y);
        }
        for ((x, y), v) in from_args.iter().zip(to_args).zip(&variance.params) {
            let (Arg::Ty(x), Arg::Ty(y)) = (*x, *y) else {
                continue;
            };
            let x_lives = a.take(self.count(x));
            let y_lives = b.take(self.count(y));
            // An object behind a pointer can lose a part of its bound.
            if x == y && !self.has_object_behind(x) {
                self.flow_at(*v, x, x_lives, y_lives);
            } else {
                let (x, y) = (self.behind(x, x_lives), self.behind(y, y_lives));
                part(self, &x, &y);
            }
        }
        true
    }

    /// A function item, a closure, or another pointer becomes a function pointer: it can be
    /// called as the pointer is.
    fn becomes_pointer(&mut self, from: &Live, f: &FnPtrTy, to: &Live) {
        if let TyKind::FnPtr(_) = self.cx.kind(from.ty) {
            // They differ in the kind of the call. The positions are the same.
            return self.flow(to.ty, &from.lives, &to.lives);
        }
        let is_told = self.decide_by_function(from, to);
        self.lives.enter();
        let shape = self.shape(to.ty);
        let to_lives = match is_told {
            true => to.lives.clone(),
            false => self.decided_signature(&shape, &to.lives, 0, &f.params),
        };
        let lives = self.lives.release(&shape, &to_lives, 1, Lives::any);
        let goal = FnPred {
            family: Family::Plain,
            kind: FnKind::Fn,
            callee: from.ty,
            params: f.params.clone(),
            ret: f.ret,
        };
        let all = [&from.lives[..], &lives].concat();
        self.prove_call(&goal, &all, Variance::Covariant);
        self.lives.leave();
    }

    /// A function or closure becomes a pointer of a type that nothing has written. Its binder
    /// has the lifetimes for all of which the function can be called. The result is false if the
    /// function does not tell them.
    fn decide_by_function(&mut self, from: &Live, to: &Live) -> bool {
        let open = to.lives.iter().map(|l| self.lives.known(*l));
        let open: Vec<Life> = open.collect();
        if !open.iter().any(|l| self.lives.is_undecided(*l)) {
            return true;
        }
        let bound = self.general_lifetimes(from);
        let Some(bound) = bound.filter(|b| b.len() == open.len()) else {
            return false;
        };
        let shape = self.shape(to.ty);
        for ((life, of), position) in open.into_iter().zip(bound).zip(&shape.positions) {
            if self.lives.is_undecided(life) {
                // The binder of the pointer is the outermost one.
                let outer = position.depth - 1;
                match of {
                    Reached::All(index) => self.lives.decide(life, Life::bound(outer, index)),
                    Reached::Inner(bound) => self.lives.decide(life, bound),
                    Reached::One => self.lives.decide_open(life),
                    // What the pointer is used for can tell it.
                    Reached::Unknown => {}
                }
            }
        }
        true
    }

    /// `expr as T`. A cast between pointers does not look at the lifetimes in their targets,
    /// unless it is a coercion.
    pub(in super::super) fn cast_to(&mut self, from: Typed, to: Typed) {
        if from == to || !self.is_on {
            return;
        }
        let (from, to) = (self.live(from), self.live(to));
        let kinds = (self.cx.kind(from.ty), self.cx.kind(to.ty));
        if let (TyKind::Ptr(_, a), TyKind::Ptr(m, b)) = kinds {
            if self.is_object_cast(a, b) {
                let (a, b) = (self.behind(a, &from.lives), self.behind(b, &to.lives));
                self.target_becomes(a, &b, m, Crossed::default());
            } else if a == b && self.can_be_object(a) {
                self.equate(a, &from.lives, &to.lives);
            }
        } else if from.ty == to.ty {
            self.flow(from.ty, &from.lives, &to.lives);
        } else if let (TyKind::Ref(_, a), TyKind::Ptr(m, b)) = kinds
            && matches!(self.cx.kind(a), TyKind::Array(t, _) if t == b)
        {
            // A reference to an array becomes a pointer to its first element.
            self.flow_at(behind(m), b, &from.lives[1..], &to.lives);
        } else {
            self.coerces(&from, &to);
        }
    }

    /// Whether the type, of which only bounds are known, can stand for that of an object. Its
    /// lifetimes tell which functions the object has.
    fn can_be_object(&mut self, ty: Ty) -> bool {
        let sized = self.cx.lang.sized.map(|trait_id| {
            let args = Rc::new([Arg::Ty(ty)]);
            Pred::Trait(TraitRef { trait_id, args })
        });
        matches!(self.cx.kind(ty), TyKind::Proj(..) | TyKind::Opaque(..))
            && sized.is_some_and(|p| self.cx.holds(&p, 0) != Holds::Yes)
    }

    /// Whether a cast between pointers to these types makes an object or changes one.
    fn is_object_cast(&self, from: Ty, to: Ty) -> bool {
        let is_dyn = |t: Ty| matches!(self.cx.kind(t), TyKind::Dyn(_));
        is_dyn(to) && !matches!(self.cx.kind(from), TyKind::Slice(_) | TyKind::Str)
    }

    /// What it demands to use a value of the type `of` as an object of the type `d`, whose
    /// trait has the lifetimes `of_trait`.
    fn bounds_as_object(&mut self, of: &Live, d: &DynTy, of_trait: &[Life]) -> Vec<Known> {
        self.bounds_with_self(of, d, of_trait)
    }

    /// The lifetimes of a signature whose binder nothing has told: by the rules for elided
    /// ones, those in the parameters are different and that in the result is the only one of
    /// the parameters.
    pub(super) fn decided_signature(
        &mut self,
        shape: &super::super::positions::Shape,
        lives: &[Life],
        first: usize,
        params: &[Ty],
    ) -> Vec<Life> {
        let is_open = |s: &Self, l: &Life| {
            let known = s.lives.known(*l);
            s.lives.is_undecided(known)
        };
        if !lives[first..].iter().any(|l| is_open(self, l)) {
            return lives.to_vec();
        }
        let count: usize = params.iter().map(|&t| self.count(t)).sum();
        let mut next = self.lives.count_bound(shape, lives, 1);
        let mut only = None;
        for (i, &life) in lives.iter().enumerate().skip(first) {
            let life = self.lives.known(life);
            if !self.lives.is_undecided(life) || shape.positions[i].depth != 1 {
                continue;
            }
            if i < first + count {
                let own = Life::bound(0, next);
                next += 1;
                only = if only.is_none() { Some(own) } else { only };
                self.lives.decide(life, own);
            } else {
                match only {
                    Some(own) => self.lives.decide(life, own),
                    None => self.lives.decide(life, Life::STATIC),
                }
            }
        }
        lives.iter().map(|l| self.lives.known(*l)).collect()
    }
}
