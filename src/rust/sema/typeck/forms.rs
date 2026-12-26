//! Which lifetimes function pointers and object types bind. That is the form of a type.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::Sema;
use super::defs::{DefId, Res};
use super::lifetimes::Lt;
use super::positions::Part;
use super::select::Cx;
use super::ty::*;
use crate::rust::types::{BoundAt, BoundLifetimes};

/// Finds the places of the lifetimes of one binder.
struct Search<'l> {
    /// The lifetimes that follow, in the order of the positions.
    lts: core::slice::Iter<'l, Lt>,
    /// The number of a lifetime in the binder, given the number of the binders in between.
    number: &'l dyn Fn(Lt, u32) -> Option<u32>,
    /// The parts that lead to the current type.
    way: Vec<u16>,
    /// The lifetimes of the binder that have a place, in the order of the first ones.
    seen: Vec<u32>,
    found: Vec<BoundAt>,
    /// Whether projections and `impl Trait` types do not count: the types for which they stand
    /// can lack their lifetimes.
    is_fixed: bool,
}

/// The number of a lifetime that a binder with `between` others inside of it has.
fn number_in_binder(lt: Lt, between: u32) -> Option<u32> {
    match lt {
        Lt::Bound { depth, index } if depth == between => Some(index),
        _ => None,
    }
}

impl Search<'_> {
    /// Looks at `count` lifetimes of the current type, which come after `before` others.
    fn lifetimes(&mut self, before: usize, count: usize, depth: u32) {
        for i in before..before + count {
            let Some(lt) = self.lts.next() else {
                return;
            };
            let Some(number) = (self.number)(*lt, depth) else {
                continue;
            };
            let known = self.seen.iter().position(|n| *n == number);
            let lifetime = known.unwrap_or_else(|| {
                self.seen.push(number);
                self.seen.len() - 1
            });
            let mut way = self.way.clone();
            way.push(i as u16);
            let lifetime = lifetime as u16;
            self.found.push(BoundAt { way, lifetime });
        }
    }

    fn part(&mut self, sema: &mut Sema, number: u16, ty: Ty, depth: u32) -> Res<()> {
        if self.is_fixed && matches!(sema.tys.kind(ty), TyKind::Proj(..) | TyKind::Opaque(..)) {
            let count = sema.places(ty)?.positions.len();
            self.lts.by_ref().take(count).for_each(drop);
            return Ok(());
        }
        self.way.push(number);
        let (mut inner, mut own, mut next) = (depth, 0, 0);
        for part in sema.parts(ty)? {
            match part {
                Part::Lifetimes(count, _) => {
                    self.lifetimes(own, count, inner);
                    own += count;
                }
                Part::Type(ty, _) | Part::Result(ty) => {
                    self.part(sema, next, ty, inner)?;
                    next += 1;
                }
                Part::Binder => inner += 1,
                Part::EndOfBinder => inner -= 1,
            }
        }
        self.way.pop();
        Ok(())
    }
}

impl Sema {
    /// What a type binds that has `own` lifetimes itself and then the types `parts`, with the
    /// lifetimes `lts`. `number` gives the number of a lifetime in its binder, given how many
    /// other binders are in between.
    fn find_bound(
        &mut self,
        own: usize,
        parts: &[Ty],
        lts: &[Lt],
        number: &dyn Fn(Lt, u32) -> Option<u32>,
    ) -> Res<OwnLifetimes> {
        let mut search = Search {
            lts: lts.iter(),
            number,
            way: Vec::new(),
            seen: Vec::new(),
            found: Vec::new(),
            is_fixed: false,
        };
        search.lifetimes(0, own, 0);
        for (i, &ty) in parts.iter().enumerate() {
            search.part(self, i as u16, ty, 0)?;
        }
        Ok(OwnLifetimes(match search.found.is_empty() {
            true => BoundLifetimes::None,
            false => BoundLifetimes::At(search.found.into()),
        }))
    }

    /// The number of the lifetimes that the principal trait of an object has itself.
    pub(super) fn own_lifetimes(&self, principal: &Principal) -> usize {
        match principal {
            Principal::Trait(tid, _) => {
                let decl = &self.traits[tid.0 as usize].decl;
                decl.generics.lifetimes.len()
            }
            _ => 0,
        }
    }

    /// The same for a type that the source writes, or for the parameters and the result in a
    /// bound with a function trait.
    pub(super) fn binds(&mut self, own: usize, parts: &[Ty], lts: &[Lt]) -> Res<OwnLifetimes> {
        if !lts.iter().any(|lt| matches!(lt, Lt::Bound { .. })) {
            return Ok(OwnLifetimes::default());
        }
        self.find_bound(own, parts, lts, &number_in_binder)
    }

    /// The lifetimes of the binder around `types` that these name, which have the lifetimes
    /// `lts`: with `is_fixed` those that every type for which they stand has.
    pub(super) fn named(&mut self, types: &[Ty], lts: &[Lt], is_fixed: bool) -> Res<Vec<u32>> {
        self.numbers(types, lts, &number_in_binder, is_fixed)
    }

    /// The lifetime parameters that every type has for which `ty` with the lifetimes `lts`
    /// stands.
    pub(super) fn fixed_params(&mut self, ty: Ty, lts: &[Lt]) -> Res<Vec<u32>> {
        let number = |lt, _| match lt {
            Lt::Param(i) => Some(i),
            _ => None,
        };
        self.numbers(&[ty], lts, &number, true)
    }

    /// The numbers that `number` gives the lifetimes `lts` of `types`.
    fn numbers(
        &mut self,
        types: &[Ty],
        lts: &[Lt],
        number: &dyn Fn(Lt, u32) -> Option<u32>,
        is_fixed: bool,
    ) -> Res<Vec<u32>> {
        let mut search = Search {
            lts: lts.iter(),
            number,
            way: Vec::new(),
            seen: Vec::new(),
            found: Vec::new(),
            is_fixed,
        };
        for &ty in types {
            search.part(self, 0, ty, 0)?;
        }
        Ok(search.seen)
    }

    /// The same for the types among `args`, whose lifetimes are the last ones of `lts`. The
    /// others come second.
    fn named_by_args<'l>(&mut self, args: &[Arg], lts: &'l [Lt]) -> Res<(Vec<u32>, &'l [Lt])> {
        let types: Vec<Ty> = args.iter().filter_map(Arg::ty).collect();
        let mut count = 0;
        for &ty in &types {
            count += self.places(ty)?.positions.len();
        }
        let (others, of_types) = lts.split_at(lts.len() - count);
        Ok((self.named(&types, of_types, true)?, others))
    }

    /// The same for the trait `tr`, whose types every impl for the lifetimes has.
    pub(super) fn named_by_trait(&mut self, tr: &TraitRef, lts: &[Lt]) -> Res<Vec<u32>> {
        let (mut out, rest) = self.named_by_args(&tr.args[1..], lts)?;
        let own = self.own_lifetimes(&Principal::Trait(tr.trait_id, Vec::new()));
        let (of_self, own) = rest.split_at(rest.len() - own);
        out.extend(own.iter().filter_map(|lt| number_in_binder(*lt, 0)));
        out.extend(self.named_by_self((tr.self_ty(), of_self))?);
        Ok(out)
    }

    /// The same for the arguments that the associated type `proj` of the trait `tr` has itself.
    pub(super) fn named_by_projection(
        &mut self,
        (tr, proj): (&TraitRef, Ty),
        lts: &[Lt],
    ) -> Res<Vec<u32>> {
        let TyKind::Proj(_, _, args) = self.tys.kind(proj).clone() else {
            return Ok(Vec::new());
        };
        let (mut out, own) = self.named_by_args(&args[tr.args.len()..], lts)?;
        out.extend(own.iter().filter_map(|lt| number_in_binder(*lt, 0)));
        Ok(out)
    }

    /// The same for the type that a bound is for. An `impl Trait` type tells none, and its
    /// declaration can be the one with the bound.
    pub(super) fn named_by_self(&mut self, (ty, lts): (Ty, &[Lt])) -> Res<Vec<u32>> {
        match self.tys.kind(ty) {
            TyKind::Opaque(..) => Ok(Vec::new()),
            _ => self.named(&[ty], lts, true),
        }
    }

    /// The lifetimes that the pointer type of the function `def` binds: those that are no
    /// arguments of the function.
    pub(super) fn binds_of_fn(&mut self, def: DefId) -> Res<OwnLifetimes> {
        let of = self.def_lifetimes(def)?;
        if !of.is_late.contains(&true) {
            return Ok(OwnLifetimes::default());
        }
        let types = || of.inputs.iter().chain([&of.output]);
        let parts: Vec<Ty> = types().map(|t| t.ty).collect();
        let lts: Vec<Lt> = types().flat_map(|t| t.lts.iter().copied()).collect();
        self.find_bound(0, &parts, &lts, &|lt, _| match lt {
            Lt::Param(i) if of.is_late.get(i as usize) == Some(&true) => Some(i),
            _ => None,
        })
    }
}

/// For each position of a type how many binders are between it and the one that has the lifetime,
/// and the number of the lifetime there.
pub(super) type InBinders = Rc<[Option<(u32, u32)>]>;

/// Finds the binders that have the lifetimes of a type.
struct Places<'s> {
    sema: &'s mut Sema,
    /// What the binders around the current part bind, and the length of the way to each.
    around: Vec<(BoundLifetimes, usize)>,
    way: Vec<u16>,
    found: Vec<Option<(u32, u32)>>,
}

impl Places<'_> {
    fn ty(&mut self, ty: Ty) -> Res<()> {
        let (mut own, mut next) = (0, 0);
        for part in self.sema.parts(ty)? {
            match part {
                Part::Lifetimes(count, _) => {
                    for i in own..own + count {
                        self.way.push(i as u16);
                        let found = self.binder();
                        self.found.push(found);
                        self.way.pop();
                    }
                    own += count;
                }
                Part::Type(ty, _) | Part::Result(ty) => {
                    self.way.push(next);
                    self.ty(ty)?;
                    self.way.pop();
                    next += 1;
                }
                Part::Binder => {
                    let binds = self.sema.tys.kind(ty).binds().clone();
                    self.around.push((binds, self.way.len()));
                }
                Part::EndOfBinder => _ = self.around.pop(),
            }
        }
        Ok(())
    }

    /// The binder that has the lifetime at the end of the current way.
    fn binder(&self) -> Option<(u32, u32)> {
        let binders = || self.around.iter().rev().zip(0..);
        let known = binders().find_map(|((binds, start), depth)| {
            let BoundLifetimes::At(list) = binds else {
                return None;
            };
            let at = list.iter().find(|at| at.way == self.way[*start..])?;
            Some((depth, u32::from(at.lifetime)))
        });
        // Where nothing tells the places, the most general type has each lifetime for all.
        let is_lost =
            |b: &(&(BoundLifetimes, usize), u32)| matches!(b.0.0, BoundLifetimes::Lost(_));
        known.or_else(|| Some((binders().find(is_lost)?.1, self.found.len() as u32)))
    }
}

impl Sema {
    /// For each position of `ty` the binder in the type that has it, if one has.
    pub(super) fn in_binders(&mut self, ty: Ty) -> Res<InBinders> {
        if let Some(known) = self.defs.in_binders.get(&Exact(ty)) {
            return Ok(Rc::clone(known));
        }
        let mut places = Places {
            sema: self,
            around: Vec::new(),
            way: Vec::new(),
            found: Vec::new(),
        };
        places.ty(ty)?;
        let found: InBinders = places.found.into();
        self.defs.in_binders.insert(Exact(ty), Rc::clone(&found));
        Ok(found)
    }
}

impl Cx<'_> {
    /// `to`, which is `from` with other parts. If that has lost the places of lifetimes that it
    /// binds, the projections whose types are in it now tell them.
    pub(super) fn with_places(&mut self, from: Ty, to: Ty) -> Ty {
        let binds = |ty: Ty| self.sema.tys.kind(ty).binds();
        let has_lost = matches!(binds(to), BoundLifetimes::Lost(_));
        if !has_lost || !matches!(binds(from), BoundLifetimes::At(_)) {
            return to;
        }
        // The parameters of an impl are variables that its trait has told.
        let (from, to) = (self.resolve(from), self.resolve(to));
        let places = super::borrows::places_after(self, from, to);
        let found = places.map(|places| self.bound_at(to, places));
        found.and_then(Res::ok).unwrap_or(to)
    }

    /// `ty`, whose positions are in the binders `places`.
    fn bound_at(&mut self, ty: Ty, places: Vec<Option<(u32, u32)>>) -> Res<Ty> {
        let lts = places.into_iter().map(|place| match place {
            Some((depth, index)) => Lt::Bound { depth, index },
            None => Lt::Open,
        });
        let lts: Vec<Lt> = lts.collect();
        let kind = match self.sema.tys.kind(ty).clone() {
            TyKind::FnPtr(f) => {
                let parts: Vec<Ty> = f.params.iter().chain([&f.ret]).copied().collect();
                let binds = self.sema.binds(0, &parts, &lts)?;
                TyKind::FnPtr(Rc::new(FnPtrTy {
                    binds,
                    ..(*f).clone()
                }))
            }
            TyKind::Dyn(d) => {
                let own = self.sema.own_lifetimes(&d.principal);
                let binds = self.sema.binds(own, &d.parts(), &lts)?;
                TyKind::Dyn(Rc::new(DynTy {
                    binds,
                    ..(*d).clone()
                }))
            }
            _ => return Ok(ty),
        };
        Ok(self.sema.tys.mk(kind))
    }
}
