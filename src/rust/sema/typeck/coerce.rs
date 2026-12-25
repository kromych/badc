//! Dereferences, coercions, and the common type of branches.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::TraitId;
use super::body::{Cast, Checker, Expect, Key, expr_key};
use super::defs::*;
use super::infer::VarKind;
use super::select::{Answer, Cx, Holds, Projected};
use super::ty::*;
use crate::rust::ast::Expr;
use crate::rust::call_kind::{Abi, CallKind};
use crate::rust::types::{FloatKind, IntKind, Metadata};

const MAX_DEREFS: usize = 64;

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

/// The common type of the expressions whose values meet in one place.
#[derive(Debug, Clone)]
pub(crate) struct Join {
    pub target: Ty,
    merged: Option<Ty>,
    /// The expressions that a later one can still give another type.
    values: Vec<Key>,
    /// Whether every expression so far has the common type without a coercion.
    is_exact: bool,
}

impl Join {
    pub fn new(target: Ty) -> Self {
        Self {
            target,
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

/// A type and what repeated dereferences of it give, one after the other. What a dereference
/// requires becomes an obligation when it is taken.
pub(crate) struct Derefs {
    first: Ty,
    seen: Vec<Ty>,
}

impl Derefs {
    pub fn new(first: Ty) -> Self {
        let seen = Vec::new();
        Self { first, seen }
    }

    /// The next type and the number of dereferences that lead to it.
    pub fn next(&mut self, cx: &mut Cx<'_>) -> Option<(u32, Ty)> {
        let ty = match self.seen.last() {
            None => self.first,
            Some(&last) if self.seen.len() < MAX_DEREFS => cx.deref(last)?,
            Some(_) => return None,
        };
        let ty = cx.shallow(ty);
        if self.seen.contains(&ty) {
            return None;
        }
        self.seen.push(ty);
        Some((self.seen.len() as u32 - 1, ty))
    }
}

impl Cx<'_> {
    /// `ty` as far as the obligations determine it.
    pub fn structural(&mut self, ty: Ty) -> Res<Ty> {
        let ty = self.resolve(ty);
        if self.pending.is_empty() || !self.sema.tys.has(ty, HAS_VAR) {
            return Ok(ty);
        }
        self.solve()?;
        Ok(self.resolve(ty))
    }

    pub fn known(&mut self, ty: Ty) -> Res<Ty> {
        let ty = self.structural(ty)?;
        if self.is_var(ty) {
            let msg = "type annotations needed: the type must be known at this point";
            return Err(crate::rust::diag::RustError::new(
                crate::rust::diag::Phase::Sema,
                self.span,
                msg,
            ));
        }
        Ok(ty)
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
            if inside.contains(&ty) {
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
            // The length of an array need not have a value.
            if matches!(self.sema.tys.kind(last), TyKind::Array(..)) {
                return Ok(Tail::Sized);
            }
            if !self.sema.tys.has(last, HAS_PROJ | HAS_OPAQUE) {
                ty = last;
                continue;
            }
            // The declaration of the struct answers for what the projection requires.
            let known = self.probe(|s| {
                let ty = s.normalize(last);
                let ty = s.resolve(ty);
                (!s.sema.tys.has(ty, HAS_VAR)).then_some(ty)
            });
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
            (TyKind::Dyn(a), TyKind::Dyn(b)) => {
                let bounds = self.bounds_of(from);
                let holds = match &b.principal {
                    Principal::None => true,
                    Principal::Trait(t, _) => bounds
                        .iter()
                        .any(|p| matches!(p, Pred::Trait(tr) if tr.trait_id == *t)),
                    Principal::Fn(kind, ..) => bounds
                        .iter()
                        .any(|p| matches!(p, Pred::Fn(f) if f.kind <= *kind)),
                };
                // The auto traits are those of the object or of its traits.
                let has = |t: &TraitId| {
                    let is_it = |p: &Pred| matches!(p, Pred::Trait(tr) if tr.trait_id == *t);
                    bounds.iter().any(is_it)
                };
                if !holds || !b.autos.iter().all(has) {
                    return false;
                }
                if a.principal == b.principal && a.assocs == b.assocs {
                    return true;
                }
                self.require_object(from, &b);
                true
            }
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

    fn require_object(&mut self, ty: Ty, d: &DynTy) {
        for p in self.object_bounds(ty, d) {
            let p = self.normalize_goal(&p);
            self.require(p, 0);
        }
    }

    /// `S<.., T, ..>: Unsize<S<.., U, ..>>` if the last field makes that step.
    fn unsize_tail(&mut self, id: AdtId, from: &[Arg], to: &[Arg]) -> bool {
        let Ok(info) = self.sema.adt_info(id) else {
            return false;
        };
        let tail = match (&info.variants[..], info.kind) {
            ([v], AdtKind::Struct) => v.fields.last(),
            _ => None,
        };
        let Some(tail) = tail.map(|f| f.ty) else {
            return false;
        };
        let mut in_tail = Vec::new();
        self.sema.tys.params_of(tail, &mut in_tail);
        for (i, pair) in from.iter().zip(to).enumerate() {
            let (a, b) = pair;
            let same = [*a];
            if !in_tail.contains(&(i as u32))
                && !self.infer.unify_args(&mut self.sema.tys, &same, &[*b])
            {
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
                m >= n && !self.is_var(a) && !self.is_var(b) && self.unsize(a, b)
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
                        _ => return false,
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// The type of the coercion site if a value of type `from` can be used where `to` is
    /// expected.
    pub fn try_coerce(&mut self, from: Ty, to: Ty) -> bool {
        let (from, to) = (self.shallow(from), self.shallow(to));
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
            (TyKind::Ref(m, a), TyKind::Ref(n, b)) => {
                if n && !m {
                    return false;
                }
                if self.unify(a, b) {
                    return true;
                }
                self.attempt(|s| {
                    let mut steps = Derefs::new(a);
                    while let Some((n, t)) = steps.next(s) {
                        if n > 0 && s.unify(t, b) {
                            return Some(());
                        }
                    }
                    None
                })
                .is_some()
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
        let (expected, found) = (self.show(expected), self.show(found));
        self.err(alloc::format!(
            "mismatched types: expected `{expected}`, found `{found}`"
        ))
    }

    pub(super) fn coerce(&mut self, from: Ty, to: Ty) -> Res<()> {
        let from = self.structural(from)?;
        let to = self.structural(to)?;
        match self.try_coerce(from, to) {
            true => Ok(()),
            false => self.mismatch(to, from),
        }
    }

    /// Coerces `e` of type `from`.
    pub(super) fn coerce_expr(&mut self, e: &Expr, from: Ty, to: Ty) -> Res<()> {
        self.span = e.span;
        self.reborrow(e, from, to);
        self.coerce(from, to)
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
        join.values.push(expr_key(e));
        self.join(join, ty)
    }

    /// Adds a value of type `ty` to those that meet at `join`.
    pub(super) fn join(&mut self, join: &mut Join, ty: Ty) -> Res<()> {
        let new = self.structural(ty)?;
        let never = self.sema.tys.never;
        let Some(prev) = join.merged else {
            self.coerce(new, join.target)?;
            join.is_exact = new == never || self.same(new, join.target);
            join.merged = Some(join.target);
            return Ok(());
        };
        let prev = self.structural(prev)?;
        if prev == new {
            return Ok(());
        }
        if let (Some(a), Some(b)) = (self.fn_item_sig(prev), self.fn_item_sig(new)) {
            if self.unify(prev, new) {
                return Ok(());
            }
            self.equate(a, b)?;
            for ty in [prev, new] {
                if let TyKind::Closure(id, _) = self.kind(ty) {
                    let at = self.span;
                    self.cx.pointers.push((id, at));
                }
            }
            join.merged = Some(a);
            return Ok(());
        }
        if self.try_coerce(new, prev) {
            join.is_exact &= new == never || self.same(new, prev);
            return Ok(());
        }
        if join.is_exact && self.try_coerce(prev, new) {
            let earlier = join.values.split_last().map_or(&[][..], |(_, l)| l);
            for &e in earlier {
                self.reborrow_at(e, prev, new);
            }
            join.merged = Some(new);
            join.is_exact = false;
            return Ok(());
        }
        self.mismatch(prev, new)
    }

    pub(super) fn join_unit(&mut self, join: &mut Join) -> Res<()> {
        let unit = self.sema.tys.unit;
        self.join(join, unit)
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
        for Cast { from, to, span } in core::mem::take(&mut self.casts) {
            self.span = span;
            let from = self.known(from)?;
            let to = self.structural(to)?;
            if !self.try_coerce(from, to) && !self.cast_by_kind(from, to) {
                let (from, to) = (self.show(from), self.show(to));
                return self.err(alloc::format!("non-primitive cast: `{from}` as `{to}`"));
            }
        }
        Ok(())
    }

    /// A type that is cast like `f64`, as which the library defines it.
    fn float_of_library(&mut self, ty: Ty) -> Option<Ty> {
        let TyKind::Adt(id, _) = self.kind(ty) else {
            return None;
        };
        let found = self.sema.f16_type();
        (found == Some(id)).then(|| self.sema.tys.mk(TyKind::Float(FloatKind::F64)))
    }

    fn cast_by_kind(&mut self, from: Ty, to: Ty) -> bool {
        use TyKind::*;
        let from = self.float_of_library(from).unwrap_or(from);
        let to = self.float_of_library(to).unwrap_or(to);
        let int_like = |k: &TyKind| matches!(k, Int(_) | Var(_));
        match (self.kind(from), self.kind(to)) {
            (Int(_) | Float(_) | Var(_), Int(_) | Float(_) | Var(_)) => true,
            (Bool | Char, k) if int_like(&k) => true,
            (Int(IntKind::U8), Char) => true,
            (Var(_), Char) => {
                let u8_ty = self.sema.tys.int(IntKind::U8);
                self.unify(from, u8_ty)
            }
            (Adt(id, _), Int(_)) => self.sema.adt_info(id).is_ok_and(|a| {
                a.kind == AdtKind::Enum && a.variants.iter().all(|v| v.fields.is_empty())
            }),
            (Ptr(_, a), Ptr(_, b)) => {
                if self.is_var(b) {
                    self.unify(a, b);
                }
                true
            }
            // `&[T; N]` as `*const T`, and a reference whose pointer is then cast.
            (Ref(m, a), Ptr(n, b)) => match self.kind(a) {
                Array(elem, _) if m >= n => self.unify(elem, b),
                _ => false,
            },
            (Ptr(..), k) if int_like(&k) => true,
            (Int(_) | Var(_), Ptr(..)) => true,
            (FnDef(..) | FnPtr(_), Int(_) | Ptr(..)) => true,
            (Closure(id, args), Int(_) | Ptr(..)) => {
                let is_plain = self
                    .closure_sig(id, &args)
                    .is_some_and(|c| c.futures.is_none());
                let at = self.span;
                self.cx.pointers.push((id, at));
                is_plain
            }
            _ => false,
        }
    }
}
