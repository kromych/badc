//! Dereferences, coercions, and the common type of branches.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::num::NonZeroU32;

use super::super::TraitId;
use super::super::adt::DeclaredVariant;
use super::body::Cast;
use super::body::{Checker, Expect, Key, expr_key};
use super::defs::*;
use super::infer::VarKind;
use super::select::{Answer, Cx, Holds, Projected, Selection};
use super::ty::*;
use crate::rust::ast::Expr;
use crate::rust::call_kind::{Abi, CallKind};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::types::{FloatKind, IntKind, Metadata};

/// What a type ends in. That decides whether the type is `Sized`, and the metadata of pointers
/// to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tail {
    Sized,
    /// The elements of a slice, or the bytes of a `str`.
    Elements,
    /// An object, whose vtable has its size.
    Object,
    /// A foreign type, whose size is not known. Pointers to it are thin.
    Foreign,
    /// A type about which only the bounds in scope tell something.
    Open,
}

/// Where the values of a `Join` come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Meet {
    /// Expressions that are no branches, such as the elements of an array.
    Values,
    /// The branches of an `if` that has an `else`.
    Branches,
    /// The branch of an `if` without `else`, and `()`.
    OnlyThen,
    /// The arms of a `match`.
    Arms,
}

/// The common type of the expressions whose values meet in one place.
#[derive(Debug, Clone)]
pub(crate) struct Join {
    pub target: Ty,
    of: Meet,
    /// The place of the first value.
    first: Span,
    merged: Option<Ty>,
    /// The expressions that a later one can still give another type.
    values: Vec<Key>,
    /// Whether every expression so far has the common type without a coercion.
    is_exact: bool,
}

impl Join {
    pub fn new(target: Ty) -> Self {
        Self::of(Meet::Values, target)
    }

    pub fn of(of: Meet, target: Ty) -> Self {
        Self {
            target,
            of,
            first: Span::DUMMY,
            merged: None,
            values: Vec::new(),
            is_exact: true,
        }
    }

    /// The type of the whole, which is `never` if no value arrives.
    pub fn ty(&self, never: Ty) -> Ty {
        self.merged.unwrap_or(never)
    }
}

/// How a value fits the type that its context expects. The check of a generic body decides it for
/// all instances: `&Smart<T>` is a `&T` through `Deref` for `T = dyn Trait`, too, where the types
/// of the instance would also allow an object of the pointer itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fit {
    /// As the two types tell.
    Direct,
    /// A reference to what this many dereferences of the target give.
    Through(NonZeroU32),
}

/// A type and what repeated dereferences of it give, one after the other. What a dereference
/// requires becomes an obligation when it is taken.
pub(crate) struct Derefs {
    first: Ty,
    last: Option<Ty>,
    /// The number of dereferences that lead to the last type, and that of those before the first.
    taken: u32,
    before: u32,
}

impl Derefs {
    pub fn new(first: Ty) -> Self {
        Self {
            first,
            last: None,
            taken: 0,
            before: 0,
        }
    }

    /// The same for what a reference points to.
    pub fn behind(target: Ty) -> Self {
        Self {
            before: 1,
            ..Self::new(target)
        }
    }

    fn steps(&self) -> usize {
        (self.before + self.taken) as usize
    }

    fn too_many(&self, cx: &mut Cx<'_>) -> String {
        let ty = cx.show(self.last.unwrap_or(self.first));
        alloc::format!("reached the recursion limit while auto-dereferencing `{ty}`")
    }

    /// The next type and the number of dereferences that lead to it.
    pub fn next(&mut self, cx: &mut Cx<'_>) -> Option<(u32, Ty)> {
        let ty = match self.last {
            None => self.first,
            Some(_) if cx.exceeds(self.steps(), |cx| self.too_many(cx)) => return None,
            Some(last) => {
                self.taken += 1;
                cx.deref(last)?
            }
        };
        let ty = cx.shallow(ty);
        self.last = Some(ty);
        Some((self.taken, ty))
    }
}

impl Cx<'_> {
    /// `ty` as far as the obligations determine it. Nothing can be said about an erroneous one.
    pub fn structural(&mut self, ty: Ty) -> Res<Ty> {
        let mut ty = self.resolve(ty);
        if !self.pending.is_empty() && self.sema.tys.has(ty, HAS_VAR) {
            self.meet_goals()?;
            ty = self.resolve(ty);
        }
        match ty == self.sema.tys.error || self.is_never_a_type(ty) {
            true => Err(RustError::consequence(self.span)),
            false => Ok(ty),
        }
    }

    /// Whether the check goes on after an error, and `ty` is an associated type of an impl that
    /// does not exist, which is one.
    fn is_never_a_type(&mut self, ty: Ty) -> bool {
        self.has_errors()
            && matches!(self.kind(ty), TyKind::Proj(..))
            && matches!(self.project(ty, 0), Projected::No)
    }

    fn has_errors(&self) -> bool {
        self.errors
            .as_ref()
            .is_some_and(|errors| !errors.is_empty())
    }

    pub fn known(&mut self, ty: Ty) -> Res<Ty> {
        let ty = self.structural(ty)?;
        if self.is_var(ty) {
            let msg = "type annotations needed: the type must be known at this point";
            return Err(self.not_known(msg));
        }
        Ok(ty)
    }

    /// The error for a type that is not known. Code without the errors before it could tell it.
    pub fn not_known(&self, message: &str) -> RustError {
        match self.has_errors() {
            true => RustError::consequence(self.span),
            false => RustError::new(Phase::Sema, self.span, message),
        }
    }

    /// The type of `*x` for an `x` of type `ty` that is not a raw pointer.
    pub fn deref(&mut self, ty: Ty) -> Option<Ty> {
        match self.kind(ty) {
            TyKind::Ref(_, t) => Some(t),
            TyKind::Adt(..)
            | TyKind::Param(..)
            | TyKind::Proj(..)
            | TyKind::Opaque(..)
            | TyKind::Dyn(_) => {
                let trait_id = self.lang.deref?;
                let args: Args = Rc::new([Arg::Ty(ty)]);
                let goal = TraitRef {
                    trait_id,
                    args: Rc::clone(&args),
                };
                if self.holds(&Pred::Trait(goal), 0) == Holds::No {
                    return None;
                }
                let name = self.sema.tys.symbol("Target");
                let proj = self.sema.tys.mk(TyKind::Proj(trait_id, name, args));
                Some(self.normalize(proj))
            }
            _ => None,
        }
    }

    /// Whether the type is not known to be `Sized`. A variable can still become one that is.
    pub fn is_unsized(&mut self, ty: Ty) -> bool {
        self.unsized_part(ty).is_some()
    }

    /// The type itself or the one at its end, if that is not known to be `Sized`.
    pub fn unsized_part(&mut self, ty: Ty) -> Option<Ty> {
        let mut inside = Vec::new();
        let tail = self.tail_of(ty, &mut inside).ok()?;
        let end = *inside.last()?;
        if tail == Tail::Sized || self.is_var(end) {
            return None;
        }
        let sized = self.lang.sized;
        let is_sized = |p: &Pred, tys: &[Ty]| {
            matches!(p, Pred::Trait(t)
                if Some(t.trait_id) == sized && tys.contains(&t.self_ty()))
        };
        // A bound can be about each of the types.
        let is_known = self.env.iter().any(|p| is_sized(p, &inside))
            || self.bounds_of(end).iter().any(|p| is_sized(p, &[end]));
        (!is_known).then_some(end)
    }

    /// Whether no instance of the type is `Sized`.
    pub fn is_never_sized(&mut self, ty: Ty) -> bool {
        let tail = self.tail(ty);
        matches!(tail, Ok((Tail::Elements | Tail::Object | Tail::Foreign, _)))
    }

    /// `<ty as Pointee>::Metadata`
    pub(super) fn metadata_ty(&mut self, ty: Ty) -> Projected {
        let Ok((tail, end)) = self.tail(ty) else {
            return Projected::No;
        };
        match (tail, self.lang.dyn_metadata) {
            (Tail::Sized | Tail::Foreign, _) => Projected::Ty(self.sema.tys.unit),
            (Tail::Elements, _) => Projected::Ty(self.sema.tys.int(IntKind::Usize)),
            (Tail::Object, Some(id)) => {
                Projected::Ty(self.sema.tys.adt(id, alloc::vec![Arg::Ty(end)]))
            }
            (Tail::Open, _) if self.is_var(end) => Projected::Maybe,
            (Tail::Open, _) if !self.is_unsized(ty) => Projected::Ty(self.sema.tys.unit),
            _ => Projected::Rigid,
        }
    }

    /// What pointers to the type hold besides the address.
    pub fn metadata(&mut self, ty: Ty) -> Res<Metadata> {
        Ok(match self.tail(ty)?.0 {
            Tail::Sized | Tail::Foreign | Tail::Open => Metadata::None,
            Tail::Elements => Metadata::Length,
            Tail::Object => Metadata::Vtable,
        })
    }

    /// What the type ends in, and the type at its end.
    fn tail(&mut self, ty: Ty) -> Res<(Tail, Ty)> {
        let mut inside = Vec::new();
        let tail = self.tail_of(ty, &mut inside)?;
        Ok((tail, inside.pop().unwrap_or(ty)))
    }

    /// What the type ends in. That does not depend on the size of anything. `inside` gets the
    /// type, the one of its last field, the one of the last field of that, and so on.
    fn tail_of(&mut self, mut ty: Ty, inside: &mut Vec<Ty>) -> Res<Tail> {
        loop {
            ty = self.resolve(ty);
            // A struct that contains itself is an error of its own.
            if inside.contains(&ty) || !self.limit().allows(inside.len()) {
                return Ok(Tail::Sized);
            }
            inside.push(ty);
            let (id, args) = match self.kind(ty) {
                TyKind::Str | TyKind::Slice(_) => return Ok(Tail::Elements),
                TyKind::Dyn(_) => return Ok(Tail::Object),
                TyKind::Param(..) | TyKind::Proj(..) | TyKind::Opaque(..) => {
                    return Ok(Tail::Open);
                }
                TyKind::Var(_) if self.is_var(ty) => return Ok(Tail::Open),
                TyKind::Adt(id, args) => (id, args),
                _ => return Ok(Tail::Sized),
            };
            let info = self.sema.adt_info(id)?;
            let last = match info.kind {
                AdtKind::Foreign => return Ok(Tail::Foreign),
                AdtKind::Struct => info.variants[0].fields.last(),
                AdtKind::Union | AdtKind::Enum => None,
            };
            let Some(last) = last else {
                return Ok(Tail::Sized);
            };
            let last = self.sema.tys.subst(last.ty, &args);
            // What a type depends on inside need not be known.
            if !matches!(
                self.sema.tys.kind(last),
                TyKind::Proj(..) | TyKind::Opaque(..)
            ) {
                ty = last;
                continue;
            }
            // To find the type can take that the struct has a size, when it is behind a pointer.
            if self.open_tails.contains(&last) {
                self.reached = 0;
                return Ok(Tail::Sized);
            }
            // The declaration of the struct answers for what the projection requires.
            self.open_tails.push(last);
            let known = self.probe(|s| {
                let ty = s.normalize(last);
                let ty = s.resolve(ty);
                (!s.sema.tys.has(ty, HAS_VAR)).then_some(ty)
            });
            self.open_tails.pop();
            match known {
                Some(last) => ty = last,
                None => return Ok(Tail::Sized),
            }
        }
    }

    /// Whether `from: Unsize<to>`. The bounds that this needs become obligations.
    pub fn unsize(&mut self, from: Ty, to: Ty) -> bool {
        match (self.kind(from), self.kind(to)) {
            (TyKind::Array(a, _), TyKind::Slice(b)) => self.infer.unify(&mut self.sema.tys, a, b),
            (TyKind::Slice(_) | TyKind::Str, TyKind::Dyn(_)) => false,
            (TyKind::Dyn(a), TyKind::Dyn(b)) => self.unsize_object(from, &a, &b),
            (_, TyKind::Dyn(d)) => {
                if self.is_unsized(from) {
                    return false;
                }
                self.require_object(from, &d);
                true
            }
            (TyKind::Adt(i, x), TyKind::Adt(j, y)) if i == j => self.unsize_tail(i, &x, &y),
            _ => false,
        }
    }

    /// The same for the object type `a`, which is `from`, and the object type `b`. An object has
    /// the supertraits of its trait and their auto traits; no impl adds to them (Reference,
    /// `coerce.unsized.trait-upcast`). One of them has to fit.
    fn unsize_object(&mut self, from: Ty, a: &DynTy, b: &DynTy) -> bool {
        let bounds = self.bounds_of(from);
        let has = |t: &TraitId| {
            let is_it = |p: &Pred| matches!(p, Pred::Trait(tr) if tr.trait_id == *t);
            bounds.iter().any(is_it)
        };
        if !b.autos.iter().all(has) {
            return false;
        }
        if a.principal == b.principal && a.assocs == b.assocs {
            return true;
        }
        let is_known = match &b.principal {
            Principal::None => true,
            Principal::Trait(trait_id, args) => {
                let args = core::iter::once(Arg::Ty(from)).chain(args.iter().copied());
                let (trait_id, args) = (*trait_id, args.collect());
                let goal = TraitRef { trait_id, args };
                match self.select_bound(&bounds, &goal) {
                    Some(Answer::Yes(Selection::Bound(bound))) => {
                        let bound = self.normalize_pred(&Pred::Trait(bound));
                        matches!(&bound, Pred::Trait(bound) if self.unify_trait(bound, &goal))
                    }
                    _ => false,
                }
            }
            Principal::Fn(kind, ..) => {
                let is_it = |p: &Pred| matches!(p, Pred::Fn(f) if f.kind <= *kind);
                bounds.iter().any(is_it)
            }
        };
        if is_known {
            self.require_object(from, b);
        }
        is_known
    }

    fn require_object(&mut self, ty: Ty, d: &DynTy) {
        for p in self.object_bounds(ty, d) {
            let p = self.normalize_goal(&p);
            self.require(p, 0);
        }
    }

    /// The type of the last field of a struct, and the parameters that no other field has.
    pub(super) fn last_field_of(&mut self, id: AdtId) -> Option<(Ty, Vec<u32>)> {
        let info = self.sema.adt_info(id).ok()?;
        let ([variant], AdtKind::Struct) = (&info.variants[..], info.kind) else {
            return None;
        };
        let (last, others) = variant.fields.split_last()?;
        let (mut own, mut in_others) = (Vec::new(), Vec::new());
        self.sema.tys.params_of(last.ty, &mut own);
        for field in others {
            self.sema.tys.params_of(field.ty, &mut in_others);
        }
        own.retain(|i| !in_others.contains(i));
        Some((last.ty, own))
    }

    /// `S<.., T, ..>: Unsize<S<.., U, ..>>` if the last field makes that step and no other one
    /// has a type with `T` (Reference, `coerce.unsized.composite`).
    fn unsize_tail(&mut self, id: AdtId, from: &[Arg], to: &[Arg]) -> bool {
        let Some((tail, own)) = self.last_field_of(id) else {
            return false;
        };
        for (i, (a, b)) in (0..).zip(from.iter().zip(to)) {
            let can_differ = own.contains(&i);
            if !can_differ && !self.infer.unify_args(&mut self.sema.tys, &[*a], &[*b]) {
                return false;
            }
        }
        let a = self.sema.tys.subst(tail, from);
        let b = self.sema.tys.subst(tail, to);
        let (a, b) = (self.normalize(a), self.normalize(b));
        a != b && self.unsize(a, b)
    }

    /// Whether a pointer `from` can become the pointer `to` to an unsized type.
    pub fn coerce_unsized(&mut self, from: Ty, to: Ty) -> bool {
        match (self.kind(from), self.kind(to)) {
            (TyKind::Ref(m, a), TyKind::Ref(n, b) | TyKind::Ptr(n, b))
            | (TyKind::Ptr(m, a), TyKind::Ptr(n, b)) => {
                m >= n
                    && !self.is_var(b)
                    && match self.is_var(a) {
                        true => self.unsizes_later(a, b),
                        false => self.unsize(a, b),
                    }
            }
            (TyKind::Adt(i, x), TyKind::Adt(j, y)) if i == j && x != y => {
                let Some(trait_id) = self.lang.coerce_unsized else {
                    return false;
                };
                let args = Rc::new([Arg::Ty(from), Arg::Ty(to)]);
                let mut open = alloc::vec![Pred::Trait(TraitRef { trait_id, args })];
                while let Some(goal) = open.pop() {
                    let is_unsizing = matches!(&goal, Pred::Trait(t)
                        if t.trait_id == trait_id || Some(t.trait_id) == self.lang.unsize);
                    if !is_unsizing {
                        self.require(goal, 0);
                        continue;
                    }
                    match self.advance(&goal, 0) {
                        Answer::Yes(nested) => open.extend(nested),
                        Answer::Maybe => match &goal {
                            Pred::Trait(t) if Some(t.trait_id) == self.lang.unsize => {
                                let (Some(a), Some(b)) = (t.args[0].ty(), t.args[1].ty()) else {
                                    return false;
                                };
                                if !self.unsizes_later(a, b) {
                                    return false;
                                }
                            }
                            _ => return false,
                        },
                        Answer::No => return false,
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Whether `from`, which is not known yet, has to be unsized to become `to`: a type that must
    /// be `Sized` is no object. What that needs is an obligation then.
    fn unsizes_later(&mut self, from: Ty, to: Ty) -> bool {
        let (from, to) = (self.shallow(from), self.shallow(to));
        let Some(trait_id) = self.lang.unsize else {
            return false;
        };
        if !self.is_var(from) || !matches!(self.kind(to), TyKind::Dyn(_)) {
            return false;
        }
        let must = self.sized.clone();
        if !must.iter().any(|(ty, _)| self.shallow(*ty) == from) {
            return false;
        }
        let args = Rc::new([Arg::Ty(from), Arg::Ty(to)]);
        self.require(Pred::Trait(TraitRef { trait_id, args }), 0);
        true
    }

    /// How a value of type `from` can be used where `to` is expected, if it can.
    pub fn try_coerce(&mut self, from: Ty, to: Ty) -> Option<Fit> {
        let (from, to) = (self.shallow(from), self.shallow(to));
        let (TyKind::Ref(m, a), TyKind::Ref(n, b)) = (self.kind(from), self.kind(to)) else {
            return self.coerces_directly(from, to).then_some(Fit::Direct);
        };
        let unsizes =
            |s: &mut Self| s.attempt(|s| s.coerce_unsized(from, to).then_some(Fit::Direct));
        if from == to || m >= n && (unsizes(self).is_some() || self.unify(a, b)) {
            return Some(Fit::Direct);
        }
        self.attempt(|s| {
            let mut steps = Derefs::behind(a);
            while m >= n
                && let Some((taken, t)) = steps.next(s)
            {
                if let Some(taken) = NonZeroU32::new(taken)
                    && s.unify(t, b)
                {
                    return Some(Fit::Through(taken));
                }
            }
            None
        })
    }

    /// Whether the types alone tell how a value of type `from` can be used where `to`, which is
    /// not a reference if `from` is one, is expected.
    fn coerces_directly(&mut self, from: Ty, to: Ty) -> bool {
        if from == to {
            return true;
        }
        if from == self.sema.tys.never {
            if self.is_var(to) {
                let var = self.var(VarKind::Diverging);
                self.unify(to, var);
            }
            return true;
        }
        if self.is_var(from) || self.is_var(to) {
            return self.unify(from, to);
        }
        if self
            .attempt(|s| s.coerce_unsized(from, to).then_some(()))
            .is_some()
        {
            return true;
        }
        match (self.kind(from), self.kind(to)) {
            (TyKind::Ref(m, a) | TyKind::Ptr(m, a), TyKind::Ptr(n, b)) => {
                m >= n && self.unify(a, b)
            }
            (TyKind::FnDef(..), TyKind::FnPtr(f)) => {
                let Some(ptr) = self.fn_ptr_of(from) else {
                    return false;
                };
                let ptr = self.as_unsafe_as(ptr, f.call);
                self.unify(ptr, to)
            }
            (TyKind::FnPtr(_), TyKind::FnPtr(f)) => {
                let from = self.as_unsafe_as(from, f.call);
                self.unify(from, to)
            }
            (TyKind::Closure(id, args), TyKind::FnPtr(f)) => {
                let is_rust = f.call.abi == Abi::RUST && !f.call.is_variadic;
                let sig = self.closure_sig(id, &args);
                let Some(c) = sig.filter(|c| is_rust && c.futures.is_none()) else {
                    return false;
                };
                self.pointers.push((id, self.span));
                let tys = &mut self.sema.tys;
                self.infer.unify_list(tys, &c.params, &f.params)
                    && self.infer.unify(tys, c.ret, f.ret)
            }
            _ => self.unify(from, to),
        }
    }

    /// The function pointer type `ptr`, as that of unsafe functions if `call` is unsafe.
    fn as_unsafe_as(&mut self, ptr: Ty, call: CallKind) -> Ty {
        match self.kind(ptr) {
            TyKind::FnPtr(f) if call.is_unsafe && !f.call.is_unsafe => {
                let mut f = FnPtrTy::clone(&f);
                f.call.is_unsafe = true;
                self.sema.tys.mk(TyKind::FnPtr(Rc::new(f)))
            }
            _ => ptr,
        }
    }
}

impl TyTable {
    /// The indices of the parameters that `ty` mentions.
    pub fn params_of(&self, ty: Ty, out: &mut Vec<u32>) {
        if !self.has(ty, HAS_PARAM) {
            return;
        }
        let kind = self.kind(ty);
        if let TyKind::Param(i, _) = kind {
            out.push(*i);
        }
        let args = match kind {
            TyKind::Array(_, c) => &[Arg::Const(*c)][..],
            TyKind::Adt(_, a) | TyKind::Proj(_, _, a) | TyKind::FnDef(_, a) => a,
            _ => &[],
        };
        for a in args {
            if let Arg::Const(Const::Param(i, _)) = a {
                out.push(*i);
            }
        }
        super::infer::parts(kind, &mut |t| self.params_of(t, out));
    }
}

impl Checker<'_> {
    pub(super) fn mismatch<T>(&mut self, expected: Ty, found: Ty) -> Res<T> {
        // Only what the program needs in any case is worth a note.
        let help = match self.cx.is_trial() {
            true => None,
            false => self.conversion(expected, found),
        };
        let (expected, found) = (self.show(expected), self.show(found));
        let message = format!("mismatched types: expected `{expected}`, found `{found}`");
        let error = RustError::new(Phase::Sema, self.span, message);
        Err(match help {
            Some(help) => error.with_note(Span::DUMMY, help),
            None => error,
        })
    }

    fn fit(&mut self, from: Ty, to: Ty) -> Res<Fit> {
        let error = self.sema.tys.error;
        if self.resolve(from) == error || self.resolve(to) == error {
            self.unify(from, to);
            return Ok(Fit::Direct);
        }
        let from = self.structural(from)?;
        let to = self.structural(to)?;
        match self.try_coerce(from, to) {
            Some(fit) => Ok(fit),
            None => self.mismatch(to, from),
        }
    }

    /// Coerces the value of type `from` that belongs to `e`.
    pub(super) fn coerce(&mut self, e: &Expr, from: Ty, to: Ty) -> Res<()> {
        let fit = self.fit(from, to)?;
        self.note_fit(expr_key(e), fit);
        Ok(())
    }

    /// Coerces `()`.
    pub(super) fn coerce_unit(&mut self, to: Ty) -> Res<()> {
        let unit = self.sema.tys.unit;
        self.fit(unit, to)?;
        Ok(())
    }

    fn note_fit(&mut self, e: Key, fit: Fit) {
        if let Fit::Through(derefs) = fit {
            self.out.through.insert(e, derefs);
        }
    }

    /// Coerces `e` of type `from`.
    pub(super) fn coerce_expr(&mut self, e: &Expr, from: Ty, to: Ty) -> Res<()> {
        self.span = e.span;
        self.reborrow(e, from, to);
        self.coerce(e, from, to)
    }

    /// Notes that `e` is reborrowed if it is a reference and the expected type is known to be a
    /// reference or a raw pointer, before anything is inferred from `e`.
    pub(super) fn reborrow(&mut self, e: &Expr, from: Ty, to: Ty) {
        self.reborrow_at(expr_key(e), from, to);
    }

    fn reborrow_at(&mut self, e: Key, from: Ty, to: Ty) {
        if let (TyKind::Ref(of, _), TyKind::Ref(m, _) | TyKind::Ptr(m, _)) =
            (self.kind(from), self.kind(to))
            && of >= m
        {
            self.out.reborrows.insert(e, m);
        }
    }

    pub(super) fn equate(&mut self, expected: Ty, found: Ty) -> Res<()> {
        match self.unify(expected, found) {
            true => Ok(()),
            false => self.mismatch(expected, found),
        }
    }

    /// Adds the value of `e`, which has the type `ty`, to those that meet at `join`.
    pub(super) fn join_expr(&mut self, join: &mut Join, e: &Expr, ty: Ty) -> Res<()> {
        let to = join.merged.unwrap_or(join.target);
        self.reborrow(e, ty, to);
        self.join(join, ty, Some(e))
    }

    /// Adds a value of type `ty`, that of `e` if it has an expression, to those that meet at
    /// `join`.
    pub(super) fn join(&mut self, join: &mut Join, ty: Ty, e: Option<&Expr>) -> Res<()> {
        let fit = self.fit_join(join, ty)?;
        if let Some(e) = e {
            self.note_fit(expr_key(e), fit);
            join.values.push(expr_key(e));
        }
        Ok(())
    }

    fn fit_join(&mut self, join: &mut Join, ty: Ty) -> Res<Fit> {
        let error = self.sema.tys.error;
        if self.resolve(ty) == error {
            join.merged.get_or_insert(error);
            return Ok(Fit::Direct);
        }
        let new = self.structural(ty)?;
        let never = self.sema.tys.never;
        let Some(prev) = join.merged.filter(|&t| t != error) else {
            let fit = match self.fit(new, join.target) {
                Err(_) if join.of == Meet::OnlyThen => {
                    return self.no_common(join, join.target, new);
                }
                fit => fit?,
            };
            join.is_exact = new == never || self.same(new, join.target);
            join.merged = Some(join.target);
            join.first = self.span;
            return Ok(fit);
        };
        let prev = self.structural(prev)?;
        if prev.is(new) {
            return Ok(Fit::Direct);
        }
        if let (Some(a), Some(b)) = (self.fn_item_sig(prev), self.fn_item_sig(new)) {
            // Items for types that bind other lifetimes are different ones.
            if self.unify(prev, new) && self.resolve(prev).is(self.resolve(new)) {
                return Ok(Fit::Direct);
            }
            // If one is unsafe, so is the pointer that can be either.
            let call = |s: &Self, ty| match s.kind(ty) {
                TyKind::FnPtr(f) => f.call,
                _ => CallKind::default(),
            };
            let (of_a, of_b) = (call(self, a), call(self, b));
            let (a, b) = (self.as_unsafe_as(a, of_b), self.as_unsafe_as(b, of_a));
            self.equate(a, b)?;
            for ty in [prev, new] {
                if let TyKind::Closure(id, _) = self.kind(ty) {
                    let at = self.span;
                    self.cx.pointers.push((id, at));
                }
            }
            join.merged = Some(a);
            return Ok(Fit::Direct);
        }
        if prev == new {
            return Ok(Fit::Direct);
        }
        if let Some(fit) = self.try_coerce(new, prev) {
            join.is_exact &= new == never || self.same(new, prev);
            return Ok(fit);
        }
        if join.is_exact
            && let Some(fit) = self.try_coerce(prev, new)
        {
            for &e in &join.values {
                self.reborrow_at(e, prev, new);
                self.note_fit(e, fit);
            }
            join.merged = Some(new);
            join.is_exact = false;
            return Ok(Fit::Direct);
        }
        self.no_common(join, prev, new)
    }

    /// The error for a value of the type `found` where the others at `join` are `expected`.
    fn no_common<T>(&mut self, join: &Join, expected: Ty, found: Ty) -> Res<T> {
        let what = match join.of {
            Meet::Values => return self.mismatch(expected, found),
            Meet::Branches => "`if` and `else` have incompatible types",
            Meet::OnlyThen => "`if` may be missing an `else` clause",
            Meet::Arms => "`match` arms have incompatible types",
        };
        let (expected, found) = (self.show(expected), self.show(found));
        let message = format!("{what}: expected `{expected}`, found `{found}`");
        let error = RustError::new(Phase::Sema, self.span, message);
        Err(match join.of {
            Meet::OnlyThen => error.with_note(
                Span::DUMMY,
                "without an `else`, the value of an `if` is `()`",
            ),
            _ => error.with_note(join.first, format!("this has the type `{expected}`")),
        })
    }

    pub(super) fn join_unit(&mut self, join: &mut Join) -> Res<()> {
        let unit = self.sema.tys.unit;
        self.join(join, unit, None)
    }

    fn same(&mut self, a: Ty, b: Ty) -> bool {
        self.resolve(a) == self.resolve(b)
    }

    /// The pointer type of a function item, or of a closure in case it captures nothing.
    fn fn_item_sig(&mut self, ty: Ty) -> Option<Ty> {
        match self.kind(ty) {
            TyKind::FnDef(..) => self.fn_ptr_of(ty),
            TyKind::Closure(id, args) => {
                let c = self.closure_sig(id, &args)?;
                if c.futures.is_some() {
                    return None;
                }
                Some(self.sema.tys.mk(TyKind::FnPtr(Rc::new(FnPtrTy {
                    params: c.params,
                    ret: c.ret,
                    call: CallKind::default(),
                    binds: c.binds,
                }))))
            }
            _ => None,
        }
    }

    /// The type that values are coerced to under the expectation `exp`.
    pub(super) fn target_of(&mut self, exp: Expect) -> Ty {
        match exp.only_has() {
            Some(t) => t,
            None => self.fresh(),
        }
    }

    /// The expectation for one branch of an expression with the expectation `exp`.
    pub(super) fn branch(&mut self, exp: Expect) -> Res<Expect> {
        Ok(match exp {
            Expect::Has(t) => {
                let t = self.structural(t)?;
                match self.is_var(t) {
                    true => Expect::None,
                    false => Expect::Has(t),
                }
            }
            Expect::Unsized(_) => exp,
            _ => Expect::None,
        })
    }

    /// The expectation for a value that a pointer to `ty` will point to.
    pub(super) fn rvalue_hint(&mut self, ty: Ty) -> Expect {
        match self.is_unsized(ty) {
            true => Expect::Unsized(ty),
            false => Expect::Has(ty),
        }
    }

    pub(super) fn check_casts(&mut self) -> Res<()> {
        for cast in core::mem::take(&mut self.casts) {
            let checked = self.check_cast(&cast);
            self.or_note(checked)?;
        }
        Ok(())
    }

    fn check_cast(&mut self, cast: &Cast) -> Res<()> {
        self.span = cast.span;
        let from = self.known(cast.from)?;
        let to = self.structural(cast.to)?;
        if let (TyKind::Int(_) | TyKind::Var(_), TyKind::Ptr(_, t)) =
            (self.kind(from), self.kind(to))
            && !self.is_var(t)
            && !self.is_thin(t)?
        {
            let how = match self.tail(t)?.0 {
                Tail::Open => "may be",
                _ => "is",
            };
            self.span = cast.target;
            let from = self.show(from);
            return self.err(format!("cannot cast `{from}` to a pointer that {how} wide"));
        }
        if let Some(fit) = self.try_coerce(from, to) {
            self.note_fit(cast.of, fit);
        } else if !self.cast_by_kind(from, to)? {
            let message = self.invalid_cast(from, to);
            return self.err(message);
        }
        Ok(())
    }

    /// A type that is cast like `f64`, as which the library defines it.
    pub(super) fn float_of_library(&mut self, ty: Ty) -> Option<Ty> {
        let TyKind::Adt(id, _) = self.kind(ty) else {
            return None;
        };
        let found = self.sema.f16_type();
        (found == Some(id)).then(|| self.sema.tys.mk(TyKind::Float(FloatKind::F64)))
    }

    /// Whether a cast can turn values of the type into numbers (Reference,
    /// `items.enum.discriminant.coercion.fieldless`,
    /// `attributes.type-system.non_exhaustive.match`).
    fn is_number(&mut self, id: AdtId) -> bool {
        let (Ok(info), Ok(decl)) = (self.sema.adt_info(id), self.sema.adt_decl(id)) else {
            return false;
        };
        let is_open =
            |v: &DeclaredVariant<'_>| v.discriminant.is_some() && v.ctor != CtorKind::Unit;
        info.kind == AdtKind::Enum
            && !(self.is_foreign(&info) && info.variants.iter().any(|v| v.is_open))
            && info.variants.iter().all(|v| v.fields.is_empty())
            && !decl.variants().iter().any(is_open)
    }

    fn cast_by_kind(&mut self, from: Ty, to: Ty) -> Res<bool> {
        use TyKind::*;
        let from = self.float_of_library(from).unwrap_or(from);
        let to = self.float_of_library(to).unwrap_or(to);
        let int_like = |k: &TyKind| matches!(k, Int(_) | Var(_));
        Ok(match (self.kind(from), self.kind(to)) {
            (Int(_) | Float(_) | Var(_), Int(_) | Float(_) | Var(_)) => true,
            (Bool | Char, k) if int_like(&k) => true,
            (Int(IntKind::U8), Char) => true,
            (Var(_), Char) => {
                let u8_ty = self.sema.tys.int(IntKind::U8);
                self.unify(from, u8_ty)
            }
            (Adt(id, _), Int(_)) if self.is_number(id) => {
                if super::capture::has_destructor(&mut self.cx, from) {
                    let (from, to) = (self.show(from), self.show(to));
                    return self.err(format!(
                        "cannot cast enum `{from}` into integer `{to}` because it implements `Drop`"
                    ));
                }
                true
            }
            (Ptr(_, a), Ptr(_, b)) if self.is_var(b) => {
                self.unify(a, b);
                true
            }
            (Ptr(_, a), Ptr(_, b)) => {
                self.cast_pointee((from, a), (to, b))?;
                true
            }
            // `&[T; N]` as `*const T`, and a reference whose pointer is then cast.
            (Ref(m, a), Ptr(n, b)) => match self.kind(a) {
                Array(elem, _) if m >= n => self.unify(elem, b),
                _ => false,
            },
            (Ptr(_, a), k) if int_like(&k) => self.is_thin(a)?,
            (Int(_) | Var(_), Ptr(..)) => true,
            (FnDef(..) | FnPtr(_), Int(_)) => true,
            (FnDef(..) | FnPtr(_), Ptr(_, b)) => self.is_var(b) || self.is_thin(b)?,
            (Closure(id, args), Int(_) | Ptr(..)) => {
                let is_plain = self
                    .closure_sig(id, &args)
                    .is_some_and(|c| c.futures.is_none());
                let at = self.span;
                self.cx.pointers.push((id, at));
                is_plain
            }
            _ => false,
        })
    }

    /// What is wrong with a cast that does not exist.
    fn invalid_cast(&mut self, from: Ty, to: Ty) -> String {
        use TyKind::*;
        let (a, b) = (self.kind(from), self.kind(to));
        let mut is_basic = |kind: &TyKind| match kind {
            Int(_) | Float(_) | Bool | Char | Ptr(..) | FnPtr(_) | FnDef(..) => true,
            Var(_) => true,
            Adt(id, _) => self.is_number(*id),
            _ => false,
        };
        let is_from_basic = is_basic(&a);
        let is_to_basic = !matches!(b, Adt(..) | FnDef(..)) && is_basic(&b);
        let is_reference = matches!(a, Ref(..)) && !matches!(b, Bool | Char | FnPtr(_));
        let (from, to) = (self.show(from), self.show(to));
        match b {
            Bool if is_from_basic => format!("cannot cast `{from}` as `bool`"),
            Char if matches!(a, Int(_)) => {
                format!("only `u8` can be cast as `char`, not `{from}`")
            }
            _ if is_to_basic && (is_from_basic || is_reference) => {
                format!("casting `{from}` as `{to}` is invalid")
            }
            _ => format!("non-primitive cast: `{from}` as `{to}`"),
        }
    }

    /// Whether a pointer to the type has no metadata.
    fn is_thin(&mut self, ty: Ty) -> Res<bool> {
        Ok(self.tail(ty)?.0 == Tail::Foreign || !self.is_unsized(ty))
    }

    /// Checks the cast of the raw pointer type `from`, which points to `a`, to `to`, which points
    /// to `b`: the metadata of a wide pointer stays, so both need the same kind of it.
    fn cast_pointee(&mut self, (from, a): (Ty, Ty), (to, b): (Ty, Ty)) -> Res<()> {
        let ((tail_a, end_a), (tail_b, end_b)) = (self.tail(a)?, self.tail(b)?);
        if self.is_thin(b)? {
            return Ok(());
        }
        let (shown_from, shown_to) = (self.show(from), self.show(to));
        if self.is_thin(a)? {
            return self.err(format!(
                "cannot cast thin pointer `{shown_from}` to wide pointer `{shown_to}`"
            ));
        }
        let (end_a, end_b) = (self.normalize(end_a), self.normalize(end_b));
        let is_same = match (self.kind(end_a), self.kind(end_b)) {
            _ if (tail_a, tail_b) == (Tail::Elements, Tail::Elements) => true,
            (TyKind::Dyn(a), TyKind::Dyn(b)) => {
                let without = |d: &DynTy| {
                    TyKind::Dyn(Rc::new(DynTy {
                        autos: Vec::new(),
                        ..d.clone()
                    }))
                };
                let (one, other) = (without(&a), without(&b));
                let (one, other) = (self.sema.tys.mk(one), self.sema.tys.mk(other));
                if !self.unify(one, other) {
                    false
                } else if b.principal != Principal::None
                    && let Some(&auto) = self.added_auto(end_a, &a, &b).first()
                {
                    let name = &self.sema.traits[auto.0 as usize].decl.name;
                    let message =
                        format!("cannot add auto trait `{name}` to dyn bound via pointer cast");
                    return self.err(message);
                } else {
                    true
                }
            }
            _ => self.unify(end_a, end_b),
        };
        match is_same {
            true => Ok(()),
            false => self.err(format!("casting `{shown_from}` as `{shown_to}` is invalid")),
        }
    }

    /// The auto traits of the object type `to` that neither the type `from` has nor a
    /// supertrait of its trait.
    fn added_auto(&mut self, ty: Ty, from: &DynTy, to: &DynTy) -> Vec<TraitId> {
        let bounds = self.bounds_of(ty);
        let is_known = |auto: &TraitId| {
            let is_it = |p: &Pred| matches!(p, Pred::Trait(tr) if tr.trait_id == *auto);
            from.autos.contains(auto) || bounds.iter().any(is_it)
        };
        let added = to.autos.iter().filter(|auto| !is_known(auto));
        added.copied().collect()
    }
}
