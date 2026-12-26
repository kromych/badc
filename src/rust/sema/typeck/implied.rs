//! What has to outlive what in a type that is well-formed: what a reference points to outlives
//! the reference (Reference, `bound.lifetime` and `items.generics`). A function can rely on that
//! for the types of its parameters, and its callers have to see to it.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::Sema;
use super::defs::*;
use super::lifetimes::{Longer, Lt};
use super::positions::{Nested, Part};
use super::ty::*;
use crate::hash::HashMap;

/// A lifetime of a type, or all of those in the type that a parameter, an associated type, or
/// an `impl Trait` type stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Longest<L> {
    Lifetime(L),
    Param(u32),
    Alias(Ty, Vec<L>),
}

/// For each struct, enum, and union what its declaration and the types of its fields demand,
/// in its own parameters.
pub(crate) type AdtRelations = HashMap<AdtId, Rc<[(Longest<Lt>, Lt)]>>;

/// A type at a place in another one, with its lifetimes.
#[derive(Clone, Copy)]
struct At<'l, L> {
    ty: Ty,
    lives: &'l [L],
}

impl Sema {
    /// Calls `f` with each pair in the type `ty` with the lifetimes `lives` of which the first
    /// one has to outlive the second one. Lifetimes of binders in the type are left out.
    pub(crate) fn relations<L: Nested + PartialEq>(
        &mut self,
        ty: Ty,
        lives: &[L],
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Longest<L>, L),
    ) -> Res<()> {
        if !self.can_have_relations(ty, lives) {
            return Ok(());
        }
        let mut found = Vec::new();
        self.find_related_adts(ty, &mut found);
        self.find_relations(found)?;
        self.relations_at(At { ty, lives }, is_bound, f)
    }

    /// Without lifetimes, a type can still demand that a parameter outlives `'static`.
    fn can_have_relations<L>(&self, ty: Ty, lives: &[L]) -> bool {
        !lives.is_empty() || self.tys.has(ty, HAS_PARAM)
    }

    fn relations_at<L: Nested + PartialEq>(
        &mut self,
        at: At<'_, L>,
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Longest<L>, L),
    ) -> Res<()> {
        let At { ty, lives } = at;
        if !self.can_have_relations(ty, lives) {
            return Ok(());
        }
        match self.tys.kind(ty).clone() {
            TyKind::Ref(_, t) => {
                let of = At {
                    ty: t,
                    lives: &lives[1..],
                };
                self.outlive(of, lives[0], is_bound, f)?;
                self.relations_at(of, is_bound, f)
            }
            TyKind::Ptr(_, ty) | TyKind::Slice(ty) | TyKind::Array(ty, _) => {
                self.relations_at(At { ty, lives }, is_bound, f)
            }
            TyKind::Tuple(ts) => {
                let args: Vec<Arg> = ts.iter().map(|&t| Arg::Ty(t)).collect();
                self.relations_of_args(&args, lives, is_bound, f)
            }
            TyKind::Adt(id, args) => {
                let own = self.adt_decl(id)?.generics.lifetimes.len();
                let (own, rest) = lives.split_at(own);
                let known = self.defs.relations.get(&id).cloned().unwrap_or_default();
                let parts = self.split_lives(&args, rest)?;
                for (longer, shorter) in known.iter() {
                    let shorter = match *shorter {
                        Lt::Param(i) => own[i as usize],
                        Lt::Static => L::STATIC,
                        _ => continue,
                    };
                    match longer {
                        Longest::Lifetime(Lt::Param(i)) => {
                            let of = own[*i as usize];
                            if of != shorter && !is_bound(of) && !is_bound(shorter) {
                                f(Longest::Lifetime(of), shorter);
                            }
                        }
                        Longest::Lifetime(_) => {}
                        Longest::Param(p) => {
                            if let Some(Arg::Ty(ty)) = args.get(*p as usize) {
                                let (ty, lives) = (*ty, parts[*p as usize]);
                                self.outlive(At { ty, lives }, shorter, is_bound, f)?;
                            }
                        }
                        Longest::Alias(ty, lts) => {
                            let shape = self.places(*ty)?;
                            let depths = |i: u32| self.depths_of(args[i as usize]);
                            let lives = shape.fill(lts, own, &parts, depths, |_| L::STATIC);
                            let ty = self.tys.subst(*ty, &args);
                            if !is_bound(shorter) {
                                f(Longest::Alias(ty, lives), shorter);
                            }
                        }
                    }
                }
                self.relations_of_args(&args, rest, is_bound, f)
            }
            // The type has the trait, and the arguments are well-formed.
            TyKind::Proj(tid, ..) => {
                let (mut rest, mut own) = (lives, None);
                for part in self.parts(ty)? {
                    let count = match part {
                        Part::Lifetimes(count, _) => count,
                        Part::Type(t, _) => self.places(t)?.positions.len(),
                        Part::Binder | Part::EndOfBinder => 0,
                    };
                    let (lives, after) = rest.split_at(count);
                    rest = after;
                    if let Part::Type(ty, _) = part {
                        own.get_or_insert(At { ty, lives });
                        self.relations_at(At { ty, lives }, is_bound, f)?;
                    }
                }
                let Some(own) = own.filter(|_| !super::select::is_call(tid)) else {
                    return Ok(());
                };
                for lt in self.trait_outlives(tid)?.iter() {
                    let shorter = match *lt {
                        Lt::Param(i) => lives[own.lives.len() + i as usize],
                        Lt::Static => L::STATIC,
                        _ => continue,
                    };
                    self.outlive(own, shorter, is_bound, f)?;
                }
                Ok(())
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
                        f(Longest::Lifetime(bound), shorter);
                    }
                }
                Ok(())
            }
            _ => self.relations_of_parts(at, is_bound, f),
        }
    }

    fn relations_of_parts<L: Nested + PartialEq>(
        &mut self,
        at: At<'_, L>,
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Longest<L>, L),
    ) -> Res<()> {
        let mut rest = at.lives;
        for part in self.parts(at.ty)? {
            let count = match part {
                Part::Lifetimes(count, _) => count,
                Part::Type(t, _) => self.places(t)?.positions.len(),
                Part::Binder | Part::EndOfBinder => 0,
            };
            let (lives, after) = rest.split_at(count);
            rest = after;
            if let Part::Type(ty, _) = part {
                self.relations_at(At { ty, lives }, is_bound, f)?;
            }
        }
        Ok(())
    }

    fn relations_of_args<L: Nested + PartialEq>(
        &mut self,
        args: &[Arg],
        lives: &[L],
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Longest<L>, L),
    ) -> Res<()> {
        let parts = self.split_lives(args, lives)?;
        for (arg, lives) in args.iter().zip(parts) {
            if let Arg::Ty(ty) = *arg {
                self.relations_at(At { ty, lives }, is_bound, f)?;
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
        f: &mut dyn FnMut(Longest<L>, L),
    ) -> Res<()> {
        if is_bound(shorter) {
            return Ok(());
        }
        self.components(of.ty, of.lives, is_bound, &mut |part| {
            if part != Longest::Lifetime(shorter) {
                f(part, shorter);
            }
        })
    }

    /// Calls `f` with all in the type `ty` with the lifetimes `lives` that has to outlive what
    /// the type outlives. Lifetimes of binders in the type are left out.
    pub(crate) fn components<L: Nested + PartialEq>(
        &mut self,
        ty: Ty,
        lives: &[L],
        is_bound: &dyn Fn(L) -> bool,
        f: &mut dyn FnMut(Longest<L>),
    ) -> Res<()> {
        match self.tys.kind(ty) {
            TyKind::Param(p, _) => {
                f(Longest::Param(*p));
                return Ok(());
            }
            TyKind::Proj(..) | TyKind::Opaque(..) => {
                if !lives.iter().any(|l| is_bound(*l)) {
                    f(Longest::Alias(ty, lives.to_vec()));
                }
                return Ok(());
            }
            _ => {}
        }
        let mut rest = lives;
        // As in rustc, those of a function item itself do not count.
        let is_item = matches!(self.tys.kind(ty), TyKind::FnDef(..));
        for part in self.parts(ty)? {
            let count = match part {
                Part::Lifetimes(count, _) => {
                    let own = rest[..count].iter();
                    let own = own.filter(|l| !is_item && !is_bound(**l));
                    own.for_each(|l| f(Longest::Lifetime(*l)));
                    count
                }
                Part::Type(ty, _) => {
                    let count = self.places(ty)?.positions.len();
                    self.components(ty, &rest[..count], is_bound, f)?;
                    count
                }
                Part::Binder | Part::EndOfBinder => 0,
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
        while is_changed {
            is_changed = false;
            for &id in &found {
                let new = self.relations_by_fields(id)?;
                let old = self.defs.relations.get_mut(&id).expect("was put in");
                if old.len() != new.len() {
                    *old = new.into();
                    is_changed = true;
                }
            }
        }
        Ok(())
    }

    fn relations_by_fields(&mut self, id: AdtId) -> Res<Vec<(Longest<Lt>, Lt)>> {
        let is_bound = |l: Lt| !matches!(l, Lt::Param(_) | Lt::Static);
        let mut out: Vec<(Longest<Lt>, Lt)> = Vec::new();
        let mut add = |longer: Longest<Lt>, shorter: Lt| {
            let pair = (longer, shorter);
            if !out.contains(&pair) {
                out.push(pair);
            }
        };
        let declared = self.adt_lifetimes(id)?;
        for o in &declared.demands.outlives {
            match &o.longer {
                Longer::Lifetime(l) if !is_bound(*l) && !is_bound(o.shorter) => {
                    add(Longest::Lifetime(*l), o.shorter);
                }
                Longer::Lifetime(_) => {}
                Longer::Type(t) => {
                    let (ty, lives) = (t.ty, &t.lts[..]);
                    self.outlive(At { ty, lives }, o.shorter, &is_bound, &mut add)?;
                }
            }
        }
        for field in declared.fields.iter().flatten() {
            let (ty, lives) = (field.ty, &field.lts[..]);
            self.relations_at(At { ty, lives }, &is_bound, &mut add)?;
        }
        Ok(out)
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
