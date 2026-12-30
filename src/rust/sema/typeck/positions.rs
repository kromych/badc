//! Where a type has lifetimes, and how they decide which types are its subtypes.
//!
//! Without lifetimes, subtyping is equality (Reference, `subtype.kinds`). So a type with
//! lifetimes is a type of the checker and a list with one lifetime for each of its positions,
//! which follow from the type alone. Their order is that of the source: `&'a T` has `'a` and
//! then the positions of `T`, a named type has its lifetime arguments first, and an object type
//! has its own bound last.

use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::{Sema, TraitId};
use super::defs::{AdtKind, ClosureDef, Res};
use super::lifetimes::Lt;
use super::select::{ASYNC_FN_MUT, is_async_call};
use super::ty::*;
use crate::rust::ast::TraitItem;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// How subtyping of a part affects the subtyping of the whole (Reference,
/// `subtyping.variance`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Variance {
    /// The whole does not depend on the part.
    Independent,
    Covariant,
    Contravariant,
    Invariant,
}

impl Variance {
    /// That of a part with the variance `inner` in a part with this one.
    pub fn of(self, inner: Self) -> Self {
        use Variance::*;
        match (self, inner) {
            (Independent, _) | (_, Independent) => Independent,
            (Invariant, _) | (_, Invariant) => Invariant,
            (a, b) if a == b => Covariant,
            _ => Contravariant,
        }
    }

    /// That of a part which is in two places.
    pub fn and(self, other: Self) -> Self {
        use Variance::*;
        match (self, other) {
            (Independent, v) | (v, Independent) => v,
            (a, b) if a == b => a,
            _ => Invariant,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Position {
    pub variance: Variance,
    /// How many binders of the type are around it.
    pub depth: u32,
    /// The innermost of them.
    pub binder: Option<u32>,
}

/// A function type or the trait of an object type, which can bind lifetimes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BinderAt {
    pub outer: Option<u32>,
    /// That of the type which has the binder.
    pub variance: Variance,
}

/// Where the positions of the type are that a parameter stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hole {
    /// The number of the positions before it.
    pub at: u32,
    pub param: u32,
    pub place: Position,
}

/// The positions of a type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Shape {
    pub positions: Vec<Position>,
    pub holes: Vec<Hole>,
    pub binders: Vec<BinderAt>,
}

impl Shape {
    /// The lifetimes `lts` of the type after its parameters are replaced by arguments: the
    /// lifetime parameters by `lifetimes`, and the others by types with the lifetimes `args`.
    /// `depths` tells for each position of the argument with this index in how many binders of
    /// the argument itself it is, and `other` gives the lifetimes that are no parameters.
    pub fn fill<L: Nested, A: AsRef<[L]>>(
        &self,
        lts: &[Lt],
        lifetimes: &[L],
        args: &[A],
        mut depths: impl FnMut(u32) -> Vec<u32>,
        mut other: impl FnMut(Lt) -> L,
    ) -> Vec<L> {
        debug_assert_eq!(self.positions.len(), lts.len());
        let mut out = Vec::with_capacity(lts.len());
        let mut holes = self.holes.iter().peekable();
        let mut arguments = |out: &mut Vec<L>, at: usize| {
            while let Some(h) = holes.next_if(|h| h.at as usize == at) {
                let list = args.get(h.param as usize).map_or(&[][..], A::as_ref);
                if h.place.depth == 0 || list.iter().all(|l| l.binder().is_none()) {
                    out.extend_from_slice(list);
                } else {
                    out.extend(nested(list, &depths(h.param), h.place.depth));
                }
            }
        };
        for (i, (place, lt)) in self.positions.iter().zip(lts).enumerate() {
            arguments(&mut out, i);
            out.push(match lt {
                Lt::Param(p) => lifetimes[*p as usize].under(place.depth),
                lt => other(*lt),
            });
        }
        arguments(&mut out, lts.len());
        out
    }

    /// That of the type as a part with this variance.
    pub fn in_place(&self, variance: Variance) -> Self {
        let of = |v: &mut Variance| *v = variance.of(*v);
        let mut out = self.clone();
        out.positions.iter_mut().for_each(|p| of(&mut p.variance));
        out.holes.iter_mut().for_each(|h| of(&mut h.place.variance));
        out.binders.iter_mut().for_each(|b| of(&mut b.variance));
        out
    }
}

/// A lifetime that can be one of a binder.
pub(crate) trait Nested: Copy {
    /// `'static`
    const STATIC: Self;

    /// The same lifetime inside of `binders` more binders.
    fn under(self, binders: u32) -> Self;

    /// The one with the number `index` of the binder outside of `depth` others.
    fn bound(depth: u32, index: u32) -> Self;

    /// The same lifetime outside of the innermost `binders` binders, for one that none of them
    /// has.
    fn outside(self, binders: u32) -> Self;

    /// For one of a binder, the number of other binders between it and that.
    fn binder(self) -> Option<u32>;
}

/// The lifetimes `lives` of a type inside of `binders` more binders. `depths` tells for each one
/// in how many binders of the type itself it is. These stay as they are.
pub(crate) fn nested<'l, L: Nested>(
    lives: &'l [L],
    depths: &'l [u32],
    binders: u32,
) -> impl Iterator<Item = L> + 'l {
    let lives = lives.iter().zip(depths);
    lives.map(move |(l, &own)| match l.binder() {
        Some(depth) if depth < own => *l,
        _ => l.under(binders),
    })
}

impl Nested for Lt {
    const STATIC: Self = Lt::Static;

    fn under(self, binders: u32) -> Self {
        Lt::under(self, binders)
    }

    fn bound(depth: u32, index: u32) -> Self {
        Lt::Bound { depth, index }
    }

    fn outside(self, binders: u32) -> Self {
        match self {
            Lt::Bound { depth, index } => Lt::Bound {
                depth: depth - binders,
                index,
            },
            _ => self,
        }
    }

    fn binder(self) -> Option<u32> {
        match self {
            Lt::Bound { depth, .. } => Some(depth),
            _ => None,
        }
    }
}

/// The variance of a struct, enum, or union in its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AdtVariance {
    pub lifetimes: Vec<Variance>,
    pub params: Vec<Variance>,
}

#[derive(Default)]
pub(crate) struct Shapes {
    of_types: HashMap<Ty, Rc<Shape>>,
    of_preds: HashMap<Pred, Rc<Shape>>,
    of_adts: HashMap<AdtId, Rc<AdtVariance>>,
    /// The shape of the types without lifetimes and parameters.
    none: Rc<Shape>,
}

/// What a walk has to find out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    /// Only where the positions are. This needs the headers of the types that it meets, and not
    /// their fields.
    Places,
    Variance,
    /// The variance as far as it is known while that of the types is being found. What is in an
    /// invariant type is fixed even if nothing else uses it.
    Uses,
}

/// What a type consists of, in the order of its positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// This many positions of the type itself.
    Lifetimes(usize, Variance),
    Type(Ty, Variance),
    /// What a call of the closure gives, or the output of the coroutine. A value of the type
    /// does not have it.
    Result(Ty),
    /// The parts up to the end of the binder are in one.
    Binder,
    EndOfBinder,
}

/// Collects the parts of one type.
struct Parts<'a> {
    sema: &'a mut Sema,
    need: Need,
    out: Vec<Part>,
}

impl Parts<'_> {
    fn lifetimes(&mut self, count: usize, variance: Variance) {
        if count > 0 {
            self.out.push(Part::Lifetimes(count, variance));
        }
    }

    fn args(&mut self, args: &[Arg], variance: Variance) {
        let types = args.iter().filter_map(Arg::ty);
        self.out.extend(types.map(|t| Part::Type(t, variance)));
    }

    /// The arguments of a trait, `Self` first.
    fn trait_ref(&mut self, tid: TraitId, args: &[Arg]) {
        self.args(&args[..1], Variance::Invariant);
        if !is_async_call(tid) {
            let lifetimes = self.sema.traits[tid.0 as usize]
                .decl
                .generics
                .lifetimes
                .len();
            self.lifetimes(lifetimes, Variance::Invariant);
        }
        self.args(&args[1..], Variance::Invariant);
    }

    /// The arguments of a trait, `Self` first, and those of its associated type `name`.
    fn projection(&mut self, tid: TraitId, name: Symbol, args: &[Arg]) {
        if is_async_call(tid) {
            self.args(args, Variance::Invariant);
            // The future of a call that borrows the callee has the lifetime of that.
            let own = usize::from(tid == ASYNC_FN_MUT);
            return self.lifetimes(own, Variance::Invariant);
        }
        let decl = Rc::clone(&self.sema.traits[tid.0 as usize].decl);
        let name = self.sema.tys.name(name);
        let own = decl.items.iter().find_map(|item| match item {
            TraitItem::Type {
                name: n, generics, ..
            } if n == name => Some(generics),
            _ => None,
        });
        let (of_trait, own_args) = args.split_at(decl.generics.len() + 1);
        self.trait_ref(tid, of_trait);
        self.lifetimes(own.map_or(0, |g| g.lifetimes.len()), Variance::Invariant);
        self.args(own_args, Variance::Invariant);
    }

    fn pred(&mut self, pred: &Pred) {
        let mut list = |ts: &[Ty]| {
            let types = ts.iter().map(|&t| Part::Type(t, Variance::Invariant));
            self.out.extend(types);
        };
        match pred {
            Pred::Trait(t) => self.trait_ref(t.trait_id, &t.args),
            Pred::Proj(p, t) => list(&[*p, *t]),
            Pred::Fn(f) => {
                list(&[f.callee]);
                list(&f.params);
                list(&[f.ret]);
            }
        }
    }

    fn ty(&mut self, ty: Ty) -> Res<()> {
        use Variance::*;
        match self.sema.tys.kind(ty).clone() {
            TyKind::Never
            | TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Float(_)
            | TyKind::Str
            | TyKind::Param(..)
            | TyKind::Var(_)
            | TyKind::Error => {}
            TyKind::Slice(t) | TyKind::Array(t, _) => self.out.push(Part::Type(t, Covariant)),
            TyKind::Ptr(mutable, t) => self.out.push(Part::Type(t, target(mutable))),
            TyKind::Ref(mutable, t) => {
                self.lifetimes(1, Covariant);
                self.out.push(Part::Type(t, target(mutable)));
            }
            TyKind::Tuple(ts) => {
                let types = ts.iter().map(|&t| Part::Type(t, Covariant));
                self.out.extend(types);
            }
            TyKind::FnPtr(f) => {
                self.out.push(Part::Binder);
                let params = f.params.iter().map(|&t| Part::Type(t, Contravariant));
                self.out.extend(params);
                self.out.push(Part::Type(f.ret, Covariant));
                self.out.push(Part::EndOfBinder);
            }
            TyKind::Adt(id, args) => match self.need {
                Need::Places => {
                    let decl = self.sema.adt_decl(id)?;
                    self.lifetimes(decl.generics.lifetimes.len(), Covariant);
                    self.args(&args, Covariant);
                }
                Need::Variance | Need::Uses => {
                    let of = self.sema.adt_variance(id)?;
                    of.lifetimes.iter().for_each(|&v| self.lifetimes(1, v));
                    for (arg, &v) in args.iter().zip(&of.params) {
                        self.args(core::slice::from_ref(arg), v);
                    }
                }
            },
            TyKind::Proj(tid, name, args) => self.projection(tid, name, &args),
            // Each use of a function chooses the other lifetimes.
            TyKind::FnDef(def, args) => {
                let of = self.sema.def_lifetimes(def)?;
                let own = of.is_late.iter().filter(|is_late| !**is_late).count();
                self.lifetimes(own, Invariant);
                self.args(&args, Invariant);
            }
            TyKind::Opaque(def, i, args) => {
                match self.need {
                    Need::Places => {
                        let count = self.sema.count_of_lifetimes(def)?;
                        self.lifetimes(count, Invariant);
                    }
                    // The type does not depend on lifetimes that it does not capture.
                    Need::Variance | Need::Uses => {
                        let of = self.sema.def_lifetimes(def)?;
                        let captures = of.opaques.get(i as usize).and_then(|o| o.captures.clone());
                        for k in 0..of.params.len() as u32 {
                            let is_captured = |c: &Rc<[Lt]>| c.contains(&Lt::Param(k));
                            self.lifetimes(
                                1,
                                match captures.as_ref().is_none_or(is_captured) {
                                    true => Invariant,
                                    false => Independent,
                                },
                            );
                        }
                    }
                }
                self.args(&args, Invariant);
            }
            // They are like structs whose fields are the captures. The type also tells what a
            // call or the future gives.
            TyKind::Closure(id, args) | TyKind::Coroutine(id, args) => {
                for t in self.sema.fields_of_closure(id, &args)? {
                    self.out.push(Part::Type(t, Covariant));
                }
                let result = self.sema.result_of_closure(id, &args)?;
                self.out.push(Part::Result(result));
            }
            TyKind::Dyn(d) => {
                self.out.push(Part::Binder);
                match &d.principal {
                    Principal::Trait(tid, args) => {
                        let decl = &self.sema.traits[tid.0 as usize].decl;
                        self.lifetimes(decl.generics.lifetimes.len(), Invariant);
                        self.args(args, Invariant);
                    }
                    Principal::Fn(_, params, ret) => {
                        let types = params.iter().chain([ret]);
                        self.out.extend(types.map(|&t| Part::Type(t, Invariant)));
                    }
                    Principal::None => {}
                }
                let assocs = d.assocs.iter().map(|a| Part::Type(a.1, Invariant));
                self.out.extend(assocs);
                self.out.push(Part::EndOfBinder);
                self.lifetimes(1, Covariant);
            }
        }
        Ok(())
    }
}

/// Collects the positions of a type.
struct Walk<'a> {
    sema: &'a mut Sema,
    need: Need,
    out: Shape,
}

impl Walk<'_> {
    fn parts(&mut self, parts: &[Part], outer: Position) -> Res<()> {
        let mut at = outer;
        for part in parts {
            match *part {
                Part::Lifetimes(count, v) => {
                    let variance = outer.variance.of(v);
                    let position = Position { variance, ..at };
                    self.out.positions.extend((0..count).map(|_| position));
                }
                Part::Type(t, v) => {
                    let variance = outer.variance.of(v);
                    self.ty(t, Position { variance, ..at })?;
                }
                Part::Result(t) => {
                    let variance = outer.variance.of(Variance::Invariant);
                    self.ty(t, Position { variance, ..at })?;
                }
                Part::Binder => {
                    self.out.binders.push(BinderAt {
                        outer: outer.binder,
                        variance: outer.variance,
                    });
                    at.depth += 1;
                    at.binder = Some(self.out.binders.len() as u32 - 1);
                }
                Part::EndOfBinder => at = outer,
            }
        }
        Ok(())
    }

    fn ty(&mut self, ty: Ty, at: Position) -> Res<()> {
        if let TyKind::Param(param, _) = *self.sema.tys.kind(ty) {
            self.out.holes.push(Hole {
                at: self.out.positions.len() as u32,
                param,
                place: at,
            });
            return Ok(());
        }
        let mut parts = self.sema.collect_parts(self.need, |p| p.ty(ty))?;
        let adt = match self.sema.tys.kind(ty) {
            TyKind::Adt(id, _) => Some(*id),
            _ => None,
        };
        let is_adt = adt.is_some();
        if self.need == Need::Uses && is_adt && at.variance == Variance::Invariant {
            for part in &mut parts {
                if let Part::Lifetimes(_, v) | Part::Type(_, v) = part {
                    *v = Variance::Invariant;
                }
            }
        }
        let first = self.out.binders.len();
        self.parts(&parts, at)?;
        // What a pinned pointer promises depends on its impl of `Deref`. A type with another
        // binder can have another impl.
        if is_adt && adt == self.sema.lang().pin {
            let inside = self.out.binders[first..].iter_mut();
            inside.for_each(|b| b.variance = Variance::Invariant);
        }
        Ok(())
    }
}

/// The variance of a pointer in the type of its target.
fn target(mutable: bool) -> Variance {
    match mutable {
        true => Variance::Invariant,
        false => Variance::Covariant,
    }
}

impl Position {
    /// That of a type itself.
    const START: Self = Self {
        variance: Variance::Covariant,
        depth: 0,
        binder: None,
    };
}

impl Sema {
    fn collect_parts(
        &mut self,
        need: Need,
        f: impl FnOnce(&mut Parts<'_>) -> Res<()>,
    ) -> Res<Vec<Part>> {
        let out = Vec::new();
        let sema = self;
        let mut parts = Parts { sema, need, out };
        f(&mut parts)?;
        Ok(parts.out)
    }

    /// The parts of `ty`, for which the variance is not known.
    pub(super) fn parts(&mut self, ty: Ty) -> Res<Vec<Part>> {
        self.collect_parts(Need::Places, |p| p.ty(ty))
    }

    fn walk(&mut self, parts: &[Part], need: Need) -> Res<Shape> {
        let out = Shape::default();
        let sema = self;
        let mut walk = Walk { sema, need, out };
        walk.parts(parts, Position::START)?;
        Ok(walk.out)
    }

    fn walk_type(&mut self, ty: Ty, need: Need) -> Res<Shape> {
        self.walk(&[Part::Type(ty, Variance::Covariant)], need)
    }

    /// The positions of the types in a bound. What the bound itself binds is outside of them.
    pub(super) fn shape_of_pred(&mut self, pred: &Pred) -> Res<Rc<Shape>> {
        if let Some(shape) = self.defs.shapes.of_preds.get(pred) {
            return Ok(Rc::clone(shape));
        }
        let parts = self.collect_parts(Need::Places, |p| {
            p.pred(pred);
            Ok(())
        })?;
        let shape = Rc::new(self.walk(&parts, Need::Variance)?);
        let known = &mut self.defs.shapes.of_preds;
        known.insert(pred.clone(), Rc::clone(&shape));
        Ok(shape)
    }

    pub(super) fn parts_of_pred(&mut self, pred: &Pred) -> Res<Vec<Part>> {
        self.collect_parts(Need::Places, |p| {
            p.pred(pred);
            Ok(())
        })
    }

    /// The same without the variances, which an error in a declaration can keep from being known.
    pub(super) fn places_of_pred(&mut self, pred: &Pred) -> Res<Shape> {
        let parts = self.parts_of_pred(pred)?;
        self.walk(&parts, Need::Places)
    }

    /// The closure or coroutine `id`. Its captures are not known before the check of the body
    /// around it has come to its flow.
    fn known_closure(&self, id: u32) -> Res<&Rc<ClosureDef>> {
        self.defs.closures.get(&id).ok_or_else(|| {
            let message = "internal error: the captures of a closure are not known yet";
            RustError::new(Phase::Sema, Span::DUMMY, message)
        })
    }

    /// The types of the fields that hold what a closure or a coroutine captures.
    pub(super) fn fields_of_closure(&mut self, id: u32, args: &[Arg]) -> Res<Vec<Ty>> {
        let captures = Rc::clone(&self.known_closure(id)?.captures);
        let fields = captures.iter().map(|c| c.field_ty(&mut self.tys));
        let fields: Vec<Ty> = fields.collect();
        let fields = fields.into_iter().map(|t| self.tys.subst(t, args));
        Ok(fields.collect())
    }

    /// The type of what a call of the closure `id` gives, or of the output of the coroutine.
    pub(super) fn result_of_closure(&mut self, id: u32, args: &Args) -> Res<Ty> {
        let c = self.known_closure(id)?;
        Ok(match (c.futures, c.ret) {
            (Some(f), _) => self.tys.mk(TyKind::Coroutine(f.lent, Rc::clone(args))),
            (None, ret) => self.tys.subst(ret, args),
        })
    }

    /// The parts of `lts` that belong to each of `args`.
    pub(super) fn split_lifetimes<'l>(
        &mut self,
        args: &[Arg],
        mut lts: &'l [Lt],
    ) -> Res<Vec<&'l [Lt]>> {
        let mut out = Vec::with_capacity(args.len());
        for arg in args {
            let count = match arg {
                Arg::Ty(t) => self.places(*t)?.positions.len(),
                Arg::Const(_) => 0,
            };
            let Some((own, rest)) = lts.split_at_checked(count) else {
                let what = "internal error: the lifetimes of the arguments are not known up to";
                let of = arg.ty().unwrap_or(self.tys.error);
                return Err(self.type_error(what, of));
            };
            out.push(own);
            lts = rest;
        }
        Ok(out)
    }

    /// The lifetimes of the trait `of` with the lifetimes `own`, both in the parameters of the
    /// trait `tr`, which has the lifetimes `lts`.
    pub(super) fn lifetimes_of(
        &mut self,
        (of, own): (&TraitRef, &[Lt]),
        (tr, lts): (&TraitRef, &[Lt]),
    ) -> Res<Vec<Lt>> {
        let shape = self.places_of(of)?;
        // `Self` comes before the lifetimes.
        let own_first = self.split_lifetimes(&tr.args[..1], lts)?[0];
        let decl = &self.traits[tr.trait_id.0 as usize].decl;
        let (lifetimes, rest) = lts[own_first.len()..].split_at(decl.generics.lifetimes.len());
        let mut args = alloc::vec![own_first];
        args.extend(self.split_lifetimes(&tr.args[1..], rest)?);
        let depths = |i: u32| self.depths_of(tr.args[i as usize]);
        Ok(shape.fill(own, lifetimes, &args, depths, |lt| lt))
    }

    /// The positions of a trait, for which the variance is not known.
    pub(super) fn places_of(&mut self, tr: &TraitRef) -> Res<Shape> {
        let parts = self.collect_parts(Need::Places, |p| {
            p.trait_ref(tr.trait_id, &tr.args);
            Ok(())
        })?;
        self.walk(&parts, Need::Places)
    }

    /// For each position of a type argument in how many binders of the type it is.
    pub(super) fn depths_of(&mut self, arg: Arg) -> Vec<u32> {
        let shape = arg.ty().and_then(|t| self.places(t).ok());
        let positions = shape.iter().flat_map(|s| &s.positions);
        positions.map(|p| p.depth).collect()
    }

    /// The positions of `ty`, for which the variance is not known.
    pub(super) fn places(&mut self, ty: Ty) -> Res<Shape> {
        self.walk_type(ty, Need::Places)
    }

    pub(crate) fn shape(&mut self, ty: Ty) -> Res<Rc<Shape>> {
        if let Some(shape) = self.defs.shapes.of_types.get(&ty) {
            return Ok(Rc::clone(shape));
        }
        let shape = self.walk_type(ty, Need::Variance)?;
        let shape = match shape.positions.is_empty() && shape.holes.is_empty() {
            true => Rc::clone(&self.defs.shapes.none),
            false => Rc::new(shape),
        };
        self.defs.shapes.of_types.insert(ty, Rc::clone(&shape));
        Ok(shape)
    }

    /// How a type depends on its parameters: as its fields do (Reference,
    /// `subtyping.variance.user-composite-types`).
    pub(crate) fn adt_variance(&mut self, id: AdtId) -> Res<Rc<AdtVariance>> {
        if let Some(v) = self.defs.shapes.of_adts.get(&id) {
            return Ok(Rc::clone(v));
        }
        // The types that depend on each other. What the fields are does not depend on variances.
        let mut found = alloc::vec![id];
        let mut next = 0;
        while let Some(&id) = found.get(next) {
            next += 1;
            for field in self.adt_lifetimes(id)?.fields.iter().flatten() {
                self.find_adts(field.ty, &mut found);
            }
        }
        for &id in &found {
            let decl = self.adt_decl(id)?;
            let none = AdtVariance {
                lifetimes: alloc::vec![Variance::Independent; decl.generics.lifetimes.len()],
                params: alloc::vec![Variance::Independent; decl.generics.len()],
            };
            self.defs.shapes.of_adts.insert(id, Rc::new(none));
        }
        let mut is_changed = true;
        while is_changed {
            is_changed = false;
            for &id in &found {
                let new = self.variance_by_fields(id)?;
                let old = self.defs.shapes.of_adts.get_mut(&id).expect("was put in");
                if **old != new {
                    *old = Rc::new(new);
                    is_changed = true;
                }
            }
        }
        Ok(Rc::clone(&self.defs.shapes.of_adts[&id]))
    }

    /// Adds the structs, enums, and unions in `ty` whose variance is not known.
    fn find_adts(&self, ty: Ty, found: &mut Vec<AdtId>) {
        let kind = self.tys.kind(ty);
        if let TyKind::Adt(id, _) = kind
            && !self.defs.shapes.of_adts.contains_key(id)
            && !found.contains(id)
        {
            found.push(*id);
        }
        super::infer::parts(kind, &mut |t| self.find_adts(t, found));
    }

    /// The variance that follows from the fields, with what is known so far of their types.
    fn variance_by_fields(&mut self, id: AdtId) -> Res<AdtVariance> {
        let mut out = AdtVariance::clone(&self.defs.shapes.of_adts[&id]);
        // The library gives both types their meaning (`subtyping.variance.builtin-types`).
        let lang = self.lang();
        if Some(id) == lang.phantom_data || Some(id) == lang.unsafe_cell {
            out.params = alloc::vec![target(Some(id) == lang.unsafe_cell)];
            return Ok(out);
        }
        if self.adt_info(id)?.kind == AdtKind::Foreign {
            return Ok(out);
        }
        // A box owns what its pointer, the first field, points to.
        let is_box = matches!(id, AdtId::Generic(g) if Some(g) == lang.boxed);
        if is_box {
            out.params[0] = target(false);
        }
        let declared = self.adt_lifetimes(id)?;
        let fields = declared.fields.iter().flatten();
        for field in fields.skip(usize::from(is_box)) {
            let shape = self.walk_type(field.ty, Need::Uses)?;
            for (p, lt) in shape.positions.iter().zip(field.lts.iter()) {
                if let Lt::Param(i) = lt {
                    let v = &mut out.lifetimes[*i as usize];
                    *v = v.and(p.variance);
                }
            }
            for h in &shape.holes {
                let v = &mut out.params[h.param as usize];
                *v = v.and(h.place.variance);
            }
        }
        Ok(out)
    }
}
