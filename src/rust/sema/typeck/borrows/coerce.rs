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
use super::lives::{At, Life, Live, Lives};
use super::normal::Rest;
use crate::rust::ast::{Family, FnKind};

/// What leads to a value, the outermost first. A new reference to it has the lifetime `to`.
#[derive(Default)]
struct Crossed {
    of: Vec<Crossing>,
    to: Option<Life>,
}

enum Crossing {
    /// A reference, which is mutable or not.
    Reference(Life, bool),
    /// A value whose `Deref` impl gives a reference for one to the value.
    Smart(Live),
}

/// What the `CoerceUnsized` impl of a type asks of its parameter `T`, which becomes `U`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unsizing {
    /// `T: Unsize<U>`: it is a pointer to `T`.
    Target,
    /// `T: CoerceUnsized<U>`: it has such a pointer.
    Pointer,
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

    /// Whether the type is a pointer to an object, or has one. A coercion can shorten the bound of
    /// the object, also where the type is invariant in it.
    fn has_object_behind(&mut self, ty: Ty) -> bool {
        match self.cx.kind(ty) {
            TyKind::Ref(_, t) | TyKind::Ptr(_, t) => self.is_object(t),
            TyKind::Adt(id, args) => {
                let types: Vec<Ty> = args.iter().filter_map(Arg::ty).collect();
                let to_object = types.iter().any(|&t| self.is_object(t));
                let by_pointer = types.iter().any(|&t| self.has_object_behind(t));
                (to_object || by_pointer)
                    && match self.unsizing(id) {
                        Some(Unsizing::Target) => to_object,
                        Some(Unsizing::Pointer) => by_pointer,
                        None => false,
                    }
            }
            _ => false,
        }
    }

    /// Whether the type is that of an object, or a struct that ends in one and that a coercion
    /// can change (Reference, `coerce.unsized.composite`).
    fn is_object(&mut self, mut ty: Ty) -> bool {
        let limit = self.cx.limit();
        for _ in (0..).take_while(|&taken| limit.allows(taken)) {
            let (id, args) = match self.cx.kind(ty) {
                TyKind::Dyn(_) => return true,
                TyKind::Adt(id, args) if args.iter().any(|a| self.names_object(a)) => (id, args),
                _ => return false,
            };
            let last = self.cx.last_field_of(id).filter(|(_, own)| !own.is_empty());
            let Some((last, _)) = last else {
                return false;
            };
            let last = self.cx.sema.tys.subst(last, &args);
            ty = self.normal_ty(last);
        }
        false
    }

    fn names_object(&self, arg: &Arg) -> bool {
        arg.ty().is_some_and(|ty| match self.cx.kind(ty) {
            TyKind::Dyn(_) => true,
            TyKind::Adt(_, args) => args.iter().any(|a| self.names_object(a)),
            _ => false,
        })
    }

    /// How a value of the type becomes one of a pointer to a type without a size, if it does.
    fn unsizing(&mut self, id: AdtId) -> Option<Unsizing> {
        let (unsize, coerce) = (self.cx.lang.unsize, self.cx.lang.coerce_unsized);
        let impls = self.cx.sema.impls_for(coerce?, Some(Head::Adt(id)), false);
        let info = self.cx.sema.trait_impl(*impls.first()?);
        let info = self.ok(info)?;
        let asks = |of| {
            let is_it = |p: &Pred| matches!(p, Pred::Trait(t) if Some(t.trait_id) == of);
            info.preds.iter().any(is_it)
        };
        match (asks(unsize), asks(coerce)) {
            (true, _) => Some(Unsizing::Target),
            (_, true) => Some(Unsizing::Pointer),
            _ => None,
        }
    }

    /// Nothing tells what `from` and `to` have to do with each other.
    fn guess(&mut self, from: &Live, to: &Live) {
        let never = self.cx.sema.tys.never;
        if from.ty == never || from.lives.is_empty() || to.lives.is_empty() {
            return;
        }
        let lives = self.mixed(&from.lives, to.ty);
        self.flow(to.ty, &lives, &to.lives);
    }

    /// Whether the types are those of a coercion, whose demands are noted.
    fn coerces(&mut self, from: &Live, to: &Live) -> bool {
        match (self.cx.kind(from.ty), self.cx.kind(to.ty)) {
            (TyKind::Never, _) => true,
            (TyKind::Ref(is_mut, a), TyKind::Ref(m, b)) => {
                let crossed = Crossed {
                    of: alloc::vec![Crossing::Reference(from.lives[0], is_mut)],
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
                let by = self.unsizing(i);
                let part = |s: &mut Self, _, a: &Live, b: &Live| match by {
                    Some(Unsizing::Target) => s.unsizes(a, b, false),
                    Some(Unsizing::Pointer) if s.has_object_behind(a.ty) => {
                        s.becomes(a, b);
                        true
                    }
                    _ => false,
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
            for crossing in crossed.of.into_iter().rev() {
                match crossing {
                    // What is behind a shared reference does not need those before it.
                    Crossing::Reference(life, false) => {
                        self.lives.outlives(life, to);
                        break;
                    }
                    Crossing::Reference(life, true) => self.lives.outlives(life, to),
                    // The reference to it that the impl gets is well-formed.
                    Crossing::Smart(value) => self.type_outlives(&value, to),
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
        let limit = self.cx.limit();
        for taken in 0.. {
            if let (TyKind::Dyn(_), TyKind::Dyn(d)) = (self.cx.kind(from.ty), self.cx.kind(to.ty)) {
                self.upcast(&from, to, &d);
                return true;
            }
            if from.ty == to.ty && !self.is_object(to.ty) {
                let shape = self.shape(to.ty).in_place(behind(mutable));
                self.lives.flow(&shape, &from.lives, &to.lives);
                return true;
            }
            if self.unsizes(&from, to, mutable) {
                return true;
            }
            if !limit.allows(taken) {
                break;
            }
            // `&T` becomes `&U` if `T: Deref<Target = U>`, and `&mut T` becomes `&mut U` if
            // `T: DerefMut<Target = U>`.
            from = match self.cx.kind(from.ty) {
                TyKind::Ref(is_mut, t) => {
                    if mutable && !is_mut {
                        self.not_mutable("a `&` reference");
                    }
                    crossed.of.push(Crossing::Reference(from.lives[0], is_mut));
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
                    let is_known = !mutable || by.has_mutable(self.cx);
                    if !is_known {
                        let what = by.describe(self.cx, true);
                        self.not_mutable(&what);
                    }
                    self.require(by.operator(mutable && is_known), &[of]);
                    crossed.of.push(Crossing::Smart(from));
                    self.live(target)
                }
            };
        }
        false
    }

    /// The target of a mutable reference is in what `what` names.
    fn not_mutable(&mut self, what: &str) {
        let message = alloc::format!("cannot borrow data in {what} as mutable");
        if self.lives.cause.at != At::Nowhere {
            self.error(self.lives.cause.span, message);
        }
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
            // The last field of a struct loses its size (Reference, `coerce.unsized.composite`).
            (TyKind::Adt(i, x), TyKind::Adt(j, y))
                if i == j
                    && match x == y {
                        true => self.is_object(from.ty),
                        false => self.cx.probe(|cx| cx.unsize(from.ty, to.ty)),
                    } =>
            {
                let tails = (self.last_field(i, &x, from), self.last_field(i, &y, to));
                let last = self.cx.last_field_of(i);
                let own = last.map_or_else(Vec::new, |(_, own)| own);
                // The parameter that loses its size, or a part of its bound. Others stay as they
                // are, also in the type of the last field.
                let part = |s: &mut Self, i: u32, a: &Live, b: &Live| {
                    own.contains(&i) && (a.ty != b.ty || s.is_object(a.ty))
                };
                self.adt_becomes(i, (&x, from), (&y, to), part);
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
        let TyKind::Dyn(of) = self.cx.kind(from.ty) else {
            return;
        };
        let binds = |d: &DynTy| d.binds.clone();
        if (&of.principal, &of.assocs) == (&d.principal, &d.assocs) && binds(&of).0 == binds(d).0 {
            // The rest of the types is the same.
            let own = [own, &[b]].concat();
            return self.equate(to.ty, &own, &to.lives);
        }
        let of_object = &to.lives[..to.lives.len() - 1];
        let known = self.bounds_of_object(from, &of, false);
        for goal in self.bounds_as_object(from, d, of_object) {
            self.prove_for_value(&goal, &known);
        }
    }

    /// `S<.., T, ..>` becomes `S<.., U, ..>`: `part` gets the index of each `T`, tells whether
    /// there is more to it and its `U` than subtyping, and does that.
    fn adt_becomes(
        &mut self,
        id: AdtId,
        (from_args, from): (&[Arg], &Live),
        (to_args, to): (&[Arg], &Live),
        part: impl Fn(&mut Self, u32, &Live, &Live) -> bool,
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
        for (i, ((x, y), v)) in (0..).zip(from_args.iter().zip(to_args).zip(&variance.params)) {
            let (Arg::Ty(x), Arg::Ty(y)) = (*x, *y) else {
                continue;
            };
            let x_lives = a.take(self.count(x));
            let y_lives = b.take(self.count(y));
            let (a, b) = (self.behind(x, x_lives), self.behind(y, y_lives));
            if part(self, i, &a, &b) {
                continue;
            }
            match x == y {
                true => self.flow_at(*v, x, x_lives, y_lives),
                false => self.becomes(&a, &b),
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
        self.lives.enter();
        let shape = self.shape(to.ty);
        let lives = self.lives.release(&shape, &to.lives, 1, Lives::any);
        let goal = FnPred {
            family: Family::Plain,
            kind: FnKind::Fn,
            callee: from.ty,
            params: f.params.clone(),
            ret: f.ret,
            binds: f.binds.clone(),
        };
        let all = [&from.lives[..], &lives].concat();
        self.prove_call(&goal, &all, Variance::Covariant);
        self.lives.leave();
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
            } else if let Some(a) = self.object_at_end(self.behind(a, &from.lives))
                && let Some(b) = self.object_at_end(self.behind(b, &to.lives))
                && let TyKind::Dyn(d) = self.cx.kind(b.ty)
            {
                self.upcast(&a, &b, &d);
            }
        } else if from.ty == to.ty {
            self.becomes(&from, &to);
        } else if let (TyKind::Ref(_, a), TyKind::Ptr(m, b)) = kinds
            && matches!(self.cx.kind(a), TyKind::Array(t, _) if t == b)
        {
            // A reference to an array becomes a pointer to its first element.
            self.flow_at(behind(m), b, &from.lives[1..], &to.lives);
        } else {
            self.coerces(&from, &to);
        }
    }

    /// The type of the object that a struct ends in, or that the type is.
    fn object_at_end(&mut self, mut of: Live) -> Option<Live> {
        let limit = self.cx.limit();
        for taken in 0.. {
            match self.cx.kind(of.ty) {
                TyKind::Dyn(_) => return Some(of),
                TyKind::Adt(id, args) if limit.allows(taken) => {
                    of = self.last_field(id, &args, &of)?;
                }
                _ => break,
            }
        }
        None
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
}
