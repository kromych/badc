//! What has to outlive what in a type that is well-formed: what a reference points to outlives
//! the reference (Reference, `bound.lifetime` and `items.generics`). A function can rely on that
//! for the types of its parameters, and its callers have to see to it.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::{Sema, TraitId};
use super::defs::*;
use super::lifetimes::{Longer, Lt, Outlives};
use super::positions::{Nested, Part, Position, Shape, nested};
use super::select::is_async_call;
use super::ty::*;
use crate::hash::{HashMap, HashSet};
use crate::rust::diag::{Phase, RustError};

/// A lifetime of a type, or all of those in the type that a parameter, an associated type, or
/// an `impl Trait` type stands for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Longest<L> {
    Lifetime(L),
    Param(u32),
    /// The number is that of the binders around it in the type that it is a part of. A lifetime
    /// that one of these has does not have to outlive what that type does.
    Alias(Ty, Vec<L>, u32),
}

impl<L: Nested> Longest<L> {
    /// The same, as if no binder were around it if it has a lifetime of none of them. `shape` is
    /// that of the associated type or the `impl Trait` type.
    pub fn settled(self, shape: &Shape) -> Self {
        let Longest::Alias(ty, lives, inside @ 1..) = self else {
            return self;
        };
        let of = |(p, l): (&Position, &L)| match l.binder() {
            Some(depth) if depth < p.depth => Some(*l),
            Some(depth) if depth < p.depth + inside => None,
            _ => Some(l.outside(inside)),
        };
        let settled: Option<Vec<L>> = shape.positions.iter().zip(&lives).map(of).collect();
        match settled {
            Some(lives) => Longest::Alias(ty, lives, 0),
            None => Longest::Alias(ty, lives, inside),
        }
    }
}

/// For each struct, enum, and union what its declaration and the types of its fields demand,
/// in its own parameters.
pub(crate) type AdtRelations = HashMap<AdtId, Relations>;

/// In a type that is well-formed, `longer` outlives `shorter`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Relation<L> {
    pub longer: Longest<L>,
    pub shorter: L,
    /// The number of the binders in the type around the place that demands it. Those further
    /// inside have nothing to do with it.
    pub depth: u32,
}

/// The relations of a type between its positions, whose numbers are those of parameters here.
pub(crate) type Relations = Rc<[Relation<Lt>]>;

/// A type at a place in another one, with its lifetimes.
#[derive(Clone, Copy)]
struct At<'l, L> {
    ty: Ty,
    lives: &'l [L],
    /// The number of the binders around it.
    depth: u32,
}

impl<'l, L> At<'l, L> {
    /// The type `ty` with `lives` in the same binders.
    fn part<'m>(&self, ty: Ty, lives: &'m [L]) -> At<'m, L> {
        let depth = self.depth;
        At { ty, lives, depth }
    }
}

/// A type that contains itself with an associated type as argument demands something of ever
/// longer ones. After this many rounds, only what does not follow from the rest is added.
const SIMPLE_ROUNDS: usize = 8;

/// Whether the lifetime is none of the parameters of a declaration.
fn is_of_binder(lt: Lt) -> bool {
    !matches!(lt, Lt::Param(_) | Lt::Static)
}

impl Sema {
    /// The pairs in the type `ty` of which the first one has to outlive the second one. Those
    /// of a binder in the type are pairs like the others.
    pub(crate) fn relations(&mut self, ty: Ty) -> Res<Relations> {
        if let Some(known) = self.defs.type_relations.get(&ty) {
            return Ok(Rc::clone(known));
        }
        let count = self.places(ty)?.positions.len();
        let lives: Vec<Lt> = (0..count as u32).map(Lt::Param).collect();
        let mut out = Vec::new();
        if self.can_have_relations(ty, &lives) {
            let mut found = Vec::new();
            self.find_related_adts(ty, &mut found);
            self.find_relations(found)?;
            let (lives, depth) = (&lives[..], 0);
            let mut seen = HashSet::default();
            self.relations_at(At { ty, lives, depth }, &|_| false, &mut |relation| {
                if seen.insert(relation.clone()) {
                    out.push(relation);
                }
            })?;
        }
        let out: Relations = out.into();
        self.defs.type_relations.insert(ty, Rc::clone(&out));
        Ok(out)
    }

    /// Without lifetimes, a type can still demand that a parameter outlives `'static`.
    fn can_have_relations<L>(&self, ty: Ty, lives: &[L]) -> bool {
        !lives.is_empty() || self.tys.has(ty, HAS_PARAM)
    }

    fn relations_at<L: Nested + PartialEq>(
        &mut self,
        at: At<'_, L>,
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Relation<L>),
    ) -> Res<()> {
        let At { ty, lives, depth } = at;
        if !self.can_have_relations(ty, lives) {
            return Ok(());
        }
        match self.tys.kind(ty).clone() {
            TyKind::Ref(_, t) => {
                let of = at.part(t, &lives[1..]);
                self.outlive(of, lives[0], is_bound, f)?;
                self.relations_at(of, is_bound, f)
            }
            TyKind::Ptr(_, ty) | TyKind::Slice(ty) | TyKind::Array(ty, _) => {
                self.relations_at(at.part(ty, lives), is_bound, f)
            }
            TyKind::Tuple(ts) => {
                let args: Vec<Arg> = ts.iter().map(|&t| Arg::Ty(t)).collect();
                self.relations_of_args(&args, (lives, depth), is_bound, f)
            }
            TyKind::Adt(id, args) => {
                let own = self.adt_decl(id)?.generics.lifetimes.len();
                let (own, rest) = lives.split_at(own);
                let known = self.defs.relations.get(&id).cloned().unwrap_or_default();
                let parts = self.split_lives(&args, rest)?;
                self.declared_relations(&known, (&args, own, &parts), depth, is_bound, f)?;
                self.relations_of_args(&args, (rest, depth), is_bound, f)
            }
            // The type has the trait, and the arguments are well-formed.
            TyKind::Proj(tid, name, args) => {
                let (mut rest, mut own, mut types) = (lives, Vec::new(), Vec::new());
                for part in self.parts(ty)? {
                    let count = match part {
                        Part::Lifetimes(count, _) => count,
                        Part::Type(t, _) | Part::Result(t) => self.places(t)?.positions.len(),
                        Part::Binder | Part::EndOfBinder => 0,
                    };
                    let (lives, after) = rest.split_at(count);
                    rest = after;
                    match part {
                        Part::Type(ty, _) => {
                            types.push(lives);
                            self.relations_at(at.part(ty, lives), is_bound, f)?;
                        }
                        _ => own.extend_from_slice(lives),
                    }
                }
                let Some(self_ty) = args[0].ty().filter(|_| !is_async_call(tid)) else {
                    return Ok(());
                };
                let self_ty = at.part(self_ty, types[0]);
                for lt in self.trait_outlives(tid)?.iter() {
                    let shorter = match *lt {
                        Lt::Param(i) => own[i as usize],
                        Lt::Static => L::STATIC,
                        _ => continue,
                    };
                    self.outlive(self_ty, shorter, is_bound, f)?;
                }
                let known = self.assoc_relations(tid, name)?;
                let mut types = types.into_iter();
                let parts = args.iter().map(|arg| match arg {
                    Arg::Ty(_) => types.next().unwrap_or_default(),
                    Arg::Const(_) => &[],
                });
                let parts: Vec<&[L]> = parts.collect();
                self.declared_relations(&known, (&args, &own, &parts), depth, is_bound, f)
            }
            // The types in its bounds are a part of the signature that has the type.
            TyKind::Opaque(def, index, args) => {
                self.relations_of_parts(at, is_bound, f)?;
                let known = self.opaque_relations(def, index)?;
                let count = self.count_of_args(&args)?;
                let (own, rest) = lives.split_at(lives.len() - count);
                let parts = self.split_lives(&args, rest)?;
                self.declared_relations(&known, (&args, own, &parts), depth, is_bound, f)
            }
            // What the trait demands of every type that has it.
            TyKind::Dyn(d) => {
                self.relations_of_parts(at, is_bound, f)?;
                let Principal::Trait(tid, _) = &d.principal else {
                    return Ok(());
                };
                let bound = lives[lives.len() - 1];
                for lt in self.trait_outlives(*tid)?.iter() {
                    let shorter = match *lt {
                        Lt::Param(i) => lives[i as usize],
                        Lt::Static => L::STATIC,
                        _ => continue,
                    };
                    if shorter != bound && !is_bound(shorter) && !is_bound(bound) {
                        let longer = Longest::Lifetime(bound);
                        f(Relation {
                            longer,
                            shorter,
                            depth,
                        });
                    }
                }
                Ok(())
            }
            _ => self.relations_of_parts(at, is_bound, f),
        }
    }

    /// The relations `known` between the parameters of a declaration, for these arguments with
    /// the lifetimes `own` and those of each argument.
    fn declared_relations<L: Nested + PartialEq>(
        &mut self,
        known: &[Relation<Lt>],
        (args, own, parts): (&Args, &[L], &[&[L]]),
        depth: u32,
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Relation<L>),
    ) -> Res<()> {
        for Relation {
            longer, shorter, ..
        } in known
        {
            let shorter = match *shorter {
                Lt::Param(i) => own[i as usize],
                Lt::Static => L::STATIC,
                _ => continue,
            };
            match longer {
                Longest::Lifetime(Lt::Param(i)) => {
                    let of = own[*i as usize];
                    if of != shorter && !is_bound(of) && !is_bound(shorter) {
                        let longer = Longest::Lifetime(of);
                        f(Relation {
                            longer,
                            shorter,
                            depth,
                        });
                    }
                }
                Longest::Lifetime(_) => {}
                Longest::Param(p) => {
                    if let Some(Arg::Ty(ty)) = args.get(*p as usize) {
                        let (ty, lives) = (*ty, parts[*p as usize]);
                        self.outlive(At { ty, lives, depth }, shorter, is_bound, f)?;
                    }
                }
                Longest::Alias(ty, lts, inside) => {
                    let shape = self.places(*ty)?;
                    let own: Vec<L> = own.iter().map(|l| l.under(*inside)).collect();
                    let depths: Vec<_> = args.iter().map(|a| self.depths_of(*a)).collect();
                    let parts = parts.iter().zip(&depths);
                    let parts = parts.map(|(p, depths)| nested(p, depths, *inside).collect());
                    let parts: Vec<Vec<L>> = parts.collect();
                    let other = |lt| match lt {
                        Lt::Bound { depth, index } => L::bound(depth, index),
                        _ => L::STATIC,
                    };
                    let depths = |i: u32| depths[i as usize].clone();
                    let lives = shape.fill(lts, &own, &parts, depths, other);
                    let longer = Longest::Alias(self.tys.subst(*ty, args), lives, *inside);
                    if !is_bound(shorter) && self.is_outside(&longer, is_bound)? {
                        f(Relation {
                            longer,
                            shorter,
                            depth,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// What the types in the bounds of an `impl Trait` type demand, in the parameters of its
    /// function. Those of `impl Fn(T)` demand nothing: whoever calls the value has a `T`.
    fn opaque_relations(&mut self, def: DefId, index: u32) -> Res<Relations> {
        if let Some(known) = self.defs.opaque_relations.get(&(def, index)) {
            return Ok(Rc::clone(known));
        }
        // The bounds name the type itself.
        let known = &mut self.defs.opaque_relations;
        known.insert((def, index), Rc::new([]));
        let declared = self.def_lifetimes(def)?;
        let (mut out, mut types, mut adts) = (Vec::new(), Vec::new(), Vec::new());
        for p in &declared.opaques[index as usize].demands.preds {
            if matches!(p.pred, Pred::Fn(_)) {
                continue;
            }
            let mut rest = &p.lts[..];
            for part in self.parts_of_pred(&p.pred)? {
                let count = match part {
                    Part::Lifetimes(count, _) => count,
                    Part::Type(t, _) | Part::Result(t) => self.places(t)?.positions.len(),
                    Part::Binder | Part::EndOfBinder => 0,
                };
                let (lives, after) = rest.split_at(count);
                rest = after;
                if let Part::Type(ty, _) | Part::Result(ty) = part {
                    let depth = 0;
                    self.find_related_adts(ty, &mut adts);
                    types.push(At { ty, lives, depth });
                }
            }
        }
        self.find_relations(adts)?;
        for at in types {
            self.relations_at(at, &is_of_binder, &mut |found| {
                if !out.contains(&found) {
                    out.push(found);
                }
            })?;
        }
        let out: Relations = out.into();
        let known = &mut self.defs.opaque_relations;
        known.insert((def, index), Rc::clone(&out));
        Ok(out)
    }

    fn count_of_args(&mut self, args: &[Arg]) -> Res<usize> {
        let mut count = 0;
        for ty in args.iter().filter_map(Arg::ty) {
            count += self.places(ty)?.positions.len();
        }
        Ok(count)
    }

    /// What the trait demands of its parameters, and its associated type `name` of all of them.
    fn assoc_relations(&mut self, tid: TraitId, name: Symbol) -> Res<Relations> {
        if let Some(known) = self.defs.assoc_relations.get(&(tid, name)) {
            return Ok(Rc::clone(known));
        }
        let mut out = Vec::new();
        for of in [None, Some(name)] {
            let clauses = self.trait_clauses(tid, of)?;
            self.relations_in_clauses(clauses.own().1, &mut |found| {
                if !out.contains(&found) {
                    out.push(found);
                }
            })?;
        }
        let out: Relations = out.into();
        let known = &mut self.defs.assoc_relations;
        known.insert((tid, name), Rc::clone(&out));
        Ok(out)
    }

    /// Those that the clauses `outlives` of a declaration state between its parameters.
    fn relations_in_clauses(
        &mut self,
        outlives: &[Outlives],
        add: &mut dyn FnMut(Relation<Lt>),
    ) -> Res<()> {
        for o in outlives {
            match &o.longer {
                Longer::Lifetime(l) if !is_of_binder(*l) && !is_of_binder(o.shorter) => {
                    add(Relation {
                        longer: Longest::Lifetime(*l),
                        shorter: o.shorter,
                        depth: 0,
                    });
                }
                Longer::Lifetime(_) => {}
                Longer::Type(t) => {
                    let (ty, lives, depth) = (t.ty, &t.lts[..], 0);
                    self.outlive(At { ty, lives, depth }, o.shorter, &is_of_binder, add)?;
                }
            }
        }
        Ok(())
    }

    fn relations_of_parts<L: Nested + PartialEq>(
        &mut self,
        at: At<'_, L>,
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Relation<L>),
    ) -> Res<()> {
        let (mut rest, mut depth) = (at.lives, at.depth);
        for part in self.parts(at.ty)? {
            let count = match part {
                Part::Lifetimes(count, _) => count,
                Part::Type(t, _) | Part::Result(t) => self.places(t)?.positions.len(),
                Part::Binder | Part::EndOfBinder => 0,
            };
            let (lives, after) = rest.split_at(count);
            rest = after;
            match part {
                Part::Type(ty, _) => self.relations_at(At { ty, lives, depth }, is_bound, f)?,
                Part::Binder => depth += 1,
                Part::EndOfBinder => depth -= 1,
                // Whoever uses the result demands that its type is well-formed.
                Part::Lifetimes(..) | Part::Result(_) => {}
            }
        }
        Ok(())
    }

    fn relations_of_args<L: Nested + PartialEq>(
        &mut self,
        args: &[Arg],
        (lives, depth): (&[L], u32),
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Relation<L>),
    ) -> Res<()> {
        let parts = self.split_lives(args, lives)?;
        for (arg, lives) in args.iter().zip(parts) {
            if let Arg::Ty(ty) = *arg {
                self.relations_at(At { ty, lives, depth }, is_bound, f)?;
            }
        }
        Ok(())
    }

    /// All that is in the type outlives `shorter`.
    fn outlive<L: Nested + PartialEq>(
        &mut self,
        of: At<'_, L>,
        shorter: L,
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Relation<L>),
    ) -> Res<()> {
        if is_bound(shorter) {
            return Ok(());
        }
        let depth = of.depth;
        let mut found = Vec::new();
        self.components(of.ty, of.lives, &mut |longer| found.push(longer))?;
        for longer in found {
            if longer != Longest::Lifetime(shorter) && self.is_outside(&longer, is_bound)? {
                f(Relation {
                    longer,
                    shorter,
                    depth,
                });
            }
        }
        Ok(())
    }

    /// Whether no binder around the type that `part` is a part of has a lifetime in it.
    fn is_outside<L: Nested>(
        &mut self,
        part: &Longest<L>,
        is_bound: &dyn Fn(L) -> bool,
    ) -> Res<bool> {
        Ok(match part {
            Longest::Lifetime(l) => !is_bound(*l),
            Longest::Param(_) => true,
            Longest::Alias(_, lives, _) if !lives.iter().any(|l| is_bound(*l)) => true,
            Longest::Alias(ty, lives, inside) => {
                let shape = self.places(*ty)?;
                let mut lives = shape.positions.iter().zip(lives);
                lives.all(|(p, l)| match l.binder() {
                    Some(depth) => depth < p.depth + inside,
                    None => !is_bound(*l),
                })
            }
        })
    }

    /// Calls `f` with all in the type `ty` with the lifetimes `lives` that has to outlive what
    /// the type outlives. Lifetimes of binders in the type are left out.
    pub(crate) fn components<L: Nested + PartialEq>(
        &mut self,
        ty: Ty,
        lives: &[L],
        f: &mut dyn FnMut(Longest<L>),
    ) -> Res<()> {
        let depth = 0;
        self.components_at(At { ty, lives, depth }, false, f)
    }

    /// The same for all in the type, also what the type of a closure, a coroutine, or a function
    /// item names without having to outlive it.
    pub(crate) fn all_parts<L: Nested + PartialEq>(
        &mut self,
        ty: Ty,
        lives: &[L],
        f: &mut dyn FnMut(Longest<L>),
    ) -> Res<()> {
        let depth = 0;
        self.components_at(At { ty, lives, depth }, true, f)
    }

    fn components_at<L: Nested + PartialEq>(
        &mut self,
        at: At<'_, L>,
        is_all: bool,
        f: &mut dyn FnMut(Longest<L>),
    ) -> Res<()> {
        let (ty, mut depth) = (at.ty, at.depth);
        match self.tys.kind(ty) {
            TyKind::Param(p, _) => {
                f(Longest::Param(*p));
                return Ok(());
            }
            TyKind::Proj(..) | TyKind::Opaque(..) => {
                f(Longest::Alias(ty, at.lives.to_vec(), depth));
                return Ok(());
            }
            _ => {}
        }
        let mut rest = at.lives;
        // As in rustc, those of a function item itself do not count.
        let is_item = !is_all && matches!(self.tys.kind(ty), TyKind::FnDef(..));
        for part in self.parts(ty)? {
            let count = match part {
                Part::Lifetimes(count, _) => {
                    let is_inner = |l: &L| l.binder().is_some_and(|of| of < depth);
                    let own = rest[..count].iter();
                    let own = own.filter(|l| !is_item && !is_inner(l));
                    own.for_each(|l| f(Longest::Lifetime(l.outside(depth))));
                    count
                }
                // As in rustc, a closure outlives what its captures do.
                Part::Result(ty) if !is_all => self.places(ty)?.positions.len(),
                Part::Type(ty, _) | Part::Result(ty) => {
                    let count = self.places(ty)?.positions.len();
                    let lives = &rest[..count];
                    self.components_at(At { ty, lives, depth }, is_all, f)?;
                    count
                }
                Part::Binder => {
                    depth += 1;
                    0
                }
                Part::EndOfBinder => {
                    depth -= 1;
                    0
                }
            };
            rest = &rest[count..];
        }
        Ok(())
    }

    fn find_related_adts(&mut self, ty: Ty, found: &mut Vec<AdtId>) {
        let kind = self.tys.kind(ty);
        if let TyKind::Adt(id, _) = kind
            && !self.defs.relations.contains_key(id)
            && !found.contains(id)
        {
            found.push(*id);
        }
        let mut parts = Vec::new();
        super::infer::parts(kind, &mut |t| parts.push(t));
        parts
            .into_iter()
            .for_each(|t| self.find_related_adts(t, found));
    }

    /// Finds the relations of the types `found` and of those of their fields.
    fn find_relations(&mut self, mut found: Vec<AdtId>) -> Res<()> {
        let mut next = 0;
        while let Some(&id) = found.get(next) {
            next += 1;
            for field in self.adt_lifetimes(id)?.fields.iter().flatten() {
                self.find_related_adts(field.ty, &mut found);
            }
        }
        for &id in &found {
            self.defs.relations.insert(id, Rc::new([]));
        }
        let mut is_changed = !found.is_empty();
        let mut rounds = 0;
        while is_changed {
            is_changed = false;
            rounds += 1;
            // Those that a type has as fields come after it, and what they demand is a part of
            // what it does.
            for &id in found.iter().rev() {
                let mut new = self.relations_by_fields(id)?;
                let old = Rc::clone(&self.defs.relations[&id]);
                if rounds > SIMPLE_ROUNDS {
                    new = self.not_implied(new, &old);
                }
                if old.len() == new.len() {
                    continue;
                }
                if !self.limit().allows(rounds) {
                    let decl = self.adt_decl(id)?;
                    let message =
                        alloc::format!("overflow evaluating what `{}` demands", decl.name);
                    return Err(RustError::new(Phase::Sema, decl.span, message));
                }
                self.defs.relations.insert(id, new.into());
                is_changed = true;
            }
        }
        Ok(())
    }

    fn relations_by_fields(&mut self, id: AdtId) -> Res<Vec<Relation<Lt>>> {
        let mut out: Vec<Relation<Lt>> = Vec::new();
        // In the declaration, these are about the parameters alone.
        let mut add = |found: Relation<Lt>| {
            let found = Relation { depth: 0, ..found };
            if !out.contains(&found) {
                out.push(found);
            }
        };
        let declared = self.adt_lifetimes(id)?;
        self.relations_in_clauses(&declared.demands.outlives, &mut add)?;
        for field in declared.fields.iter().flatten() {
            let (ty, lives, depth) = (field.ty, &field.lts[..], 0);
            self.relations_at(At { ty, lives, depth }, &is_of_binder, &mut add)?;
        }
        Ok(out)
    }

    /// The relations `found` without those that are not in `old` and follow from others.
    fn not_implied(&self, found: Vec<Relation<Lt>>, old: &[Relation<Lt>]) -> Vec<Relation<Lt>> {
        let is_kept = |r: &&Relation<Lt>| old.contains(r) || !self.follows(r, &found);
        found.iter().filter(is_kept).cloned().collect()
    }

    /// Whether the relation is one of an associated type that holds because all that the type
    /// depends on outlives the lifetime.
    fn follows(&self, of: &Relation<Lt>, known: &[Relation<Lt>]) -> bool {
        let Longest::Alias(ty, lts, _) = &of.longer else {
            return false;
        };
        let outlives = |longer: Longest<Lt>| {
            let mut known = known.iter();
            known.any(|r| (&r.longer, r.shorter) == (&longer, of.shorter))
        };
        let mut params = Vec::new();
        self.tys.params_of(*ty, &mut params);
        let is_longer = |l: &Lt| {
            *l == of.shorter || !matches!(l, Lt::Param(_)) || outlives(Longest::Lifetime(*l))
        };
        lts.iter().all(is_longer) && params.into_iter().all(|p| outlives(Longest::Param(p)))
    }

    /// The parts of `lives` that belong to each of `args`.
    fn split_lives<'l, L>(&mut self, args: &[Arg], mut lives: &'l [L]) -> Res<Vec<&'l [L]>> {
        let mut out = Vec::with_capacity(args.len());
        for arg in args {
            let count = match arg {
                Arg::Ty(t) => self.places(*t)?.positions.len(),
                Arg::Const(_) => 0,
            };
            let (own, rest) = lives.split_at(count);
            out.push(own);
            lives = rest;
        }
        Ok(out)
    }
}
