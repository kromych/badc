//! The lifetimes of the types that projections stand for, and the bounds that types have
//! themselves.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::super::TraitId;
use super::super::defs::{Def, DefId};
use super::super::lifetimes::{Demands, Lt, LtPred};
use super::super::positions::{Part, Variance, nested};
use super::super::select::{ASYNC_FN_MUT, ASYNC_FN_ONCE, Answer, Selection, is_async_call};
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Fact, Given, Known, Need, Needs};
use super::closures::{Asks, CalledBy};
use super::lives::{Life, Live};
use crate::rust::ast::{Family, ItemKind};

/// Whether the normal form of a type is for what is assumed about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Assumed {
    /// It is for a proof, which demands what the normal form needs.
    No,
    /// It is, and what is known has told it so far.
    Told,
    /// It is, and something else would be needed to tell it.
    Open,
}

/// The parts of a list of lifetimes, one after the other.
pub(super) struct Rest<'l>(pub &'l [Life]);

impl<'l> Rest<'l> {
    pub fn take(&mut self, count: usize) -> &'l [Life] {
        let (first, rest) = self.0.split_at(count);
        self.0 = rest;
        first
    }
}

impl Borrows<'_, '_> {
    /// The type with its projections replaced by what they stand for.
    pub(super) fn normalized(&mut self, live: Live) -> Live {
        if !self.cx.sema.tys.has(live.ty, HAS_PROJ | HAS_OPAQUE) {
            return live;
        }
        if live.lives.is_empty() || self.assumed != Assumed::No {
            return self.normal_form(live);
        }
        let key = (self.context(), live);
        if let Some(known) = self.done.normal.get(&key) {
            return known.clone();
        }
        let normal = self.normal_form(key.1.clone());
        self.done.normal.insert(key, normal.clone());
        normal
    }

    /// The normal form of a type that is taken as well-formed, if what is known tells it. A bound
    /// in scope for other lifetimes says nothing about the type: whoever calls the function shows
    /// that the type is well-formed, and not that the lifetimes are the same.
    pub(super) fn assumed_form(&mut self, live: &Live) -> Option<Live> {
        let outer = core::mem::replace(&mut self.assumed, Assumed::Told);
        let normal = self.normalized(live.clone());
        let found = core::mem::replace(&mut self.assumed, outer);
        (found == Assumed::Told).then_some(normal)
    }

    /// The normal form of `ty` without lifetimes.
    pub(super) fn normal_ty(&mut self, ty: Ty) -> Ty {
        let to = self.cx.normalize(ty);
        let to = self.cx.resolve(to);
        if !self.cx.sema.tys.has(to, HAS_VAR) {
            return to;
        }
        // A bound tells the type.
        let _ = self.cx.solve();
        self.cx.resolve(to)
    }

    fn normal_form(&mut self, live: Live) -> Live {
        let to = self.normal_ty(live.ty);
        // What needs itself has no normal form.
        let is_known = self.cx.no_overflow();
        if self.ok(is_known).is_none() {
            let (ty, lives) = (self.cx.sema.tys.error, Vec::new());
            return Live { ty, lives };
        }
        let lives = self.lives_after(live.ty, &live.lives, to);
        Live { ty: to, lives }
    }

    /// The lifetimes of `to`, the normal form of `from` with the lifetimes `lives`.
    pub(super) fn lives_after(&mut self, from: Ty, lives: &[Life], to: Ty) -> Vec<Life> {
        if from == to || lives.is_empty() && self.count(to) == 0 {
            return lives.to_vec();
        }
        match self.cx.kind(from) {
            TyKind::Opaque(def, i, _) if Some(def) == self.def => {
                return self.hidden_lives(i, from, lives);
            }
            TyKind::Proj(..) | TyKind::Opaque(..) => return self.projected(from, lives, to),
            // Nothing has written it.
            TyKind::Var(_) => return self.open_live(to).lives,
            _ => {}
        }
        let parts = (self.cx.sema.parts(from), self.cx.sema.parts(to));
        let (Some(from), Some(to)) = (self.ok(parts.0), self.ok(parts.1)) else {
            return Vec::new();
        };
        let mut rest = Rest(lives);
        let mut out = Vec::new();
        for (from, to) in from.iter().zip(&to) {
            match (from, to) {
                (Part::Lifetimes(n, _), _) => out.extend_from_slice(rest.take(*n)),
                (Part::Type(from, _), Part::Type(to, _))
                | (Part::Result(from), Part::Result(to)) => {
                    let own = rest.take(self.count(*from));
                    out.extend(self.lives_after(*from, own, *to));
                }
                _ => {}
            }
        }
        out
    }

    /// The lifetimes of the type `to` for which nothing tells how they follow from `lives`. Each
    /// can be any of them, and has to do for all.
    pub(super) fn mixed(&mut self, lives: &[Life], to: Ty) -> Vec<Life> {
        self.is_unsure |= lives.iter().any(|l| l.is_bound());
        let shape = self.shape(to);
        let out = self.open_live(to).lives;
        for (&own, place) in out.iter().zip(&shape.positions) {
            for &given in lives.iter().filter(|l| !l.is_bound()) {
                match place.variance {
                    Variance::Independent => {}
                    Variance::Covariant => self.lives.outlives(given, own),
                    _ => self.lives.equal(given, own),
                }
            }
        }
        out
    }

    /// The lifetimes of `to`, for which the projection `from` stands.
    fn projected(&mut self, from: Ty, lives: &[Life], to: Ty) -> Vec<Life> {
        let found = match self.cx.kind(from) {
            TyKind::Proj(tid, _, args) if is_async_call(tid) => self.called(tid, &args, lives),
            TyKind::Proj(tid, name, args) => {
                let is_call = Some(tid) == self.cx.lang.fn_once();
                let found = is_call.then(|| self.called(tid, &args, lives)).flatten();
                found.or_else(|| self.associated((tid, name, &args), lives))
            }
            TyKind::Opaque(def, i, args) => self.opaque_of_impl(def, i, &args, lives),
            _ => None,
        };
        match found {
            Some(found) if found.ty == to => return found.lives,
            _ => {}
        }
        // Only its arguments have other normal forms.
        let (normal, lives_of_normal) = match self.cx.kind(from) {
            TyKind::Proj(tid, name, args) => {
                let (args, lives) = self.normalized_args(tid, &args, lives);
                (TyKind::Proj(tid, name, args.into()), lives)
            }
            TyKind::Opaque(def, i, args) => {
                let (own, of_args) = lives.split_at(lives.len() - self.count_all(&args));
                let (args, of_args) = self.normalized_list(&args, of_args);
                let lives = [own, &of_args].concat();
                (TyKind::Opaque(def, i, args.into()), lives)
            }
            _ => return self.mixed(lives, to),
        };
        match self.cx.sema.tys.mk(normal) == to {
            true => lives_of_normal,
            false => self.mixed(lives, to),
        }
    }

    /// The result of the call of a value, or the future that the call gives.
    fn called(&mut self, tid: TraitId, args: &[Arg], lives: &[Life]) -> Option<Live> {
        let mut rest = Rest(lives);
        let ty = args[0].ty()?;
        let callee = Live {
            ty,
            lives: rest.take(self.count(ty)).to_vec(),
        };
        let callee = self.normalized(callee);
        let family = match is_async_call(tid) {
            true => Family::Async,
            false => Family::Plain,
        };
        // The lifetime for which the call borrows the callee is the last one.
        let life = lives.last().filter(|_| tid == ASYNC_FN_MUT);
        let by = life.map_or(CalledBy::Value, |l| CalledBy::Borrow(*l));
        let sig = self.signature(&callee, family, Asks::Output, by)?;
        if let Some(TyKind::Tuple(ts)) = args.get(1).and_then(Arg::ty).map(|t| self.cx.kind(t)) {
            for (&t, param) in ts.iter().zip(&sig.params) {
                let lives = rest.take(self.count(t)).to_vec();
                let given = self.normalized(Live { ty: t, lives });
                if given.ty == param.ty {
                    self.equate(param.ty, &given.lives, &param.lives);
                }
            }
        }
        Some(self.finish(sig.gives))
    }

    /// The future of a call of `callee`, of which only bounds are known.
    pub(super) fn future_of_call(&mut self, callee: &Live, params: &[Live], by: CalledBy) -> Live {
        let (tid, name, own) = match by {
            CalledBy::Value => (ASYNC_FN_ONCE, "CallOnceFuture", None),
            CalledBy::Borrow(life) => (ASYNC_FN_MUT, "CallRefFuture", Some(life)),
        };
        let tys = &mut self.cx.sema.tys;
        let types = tys.tuple(params.iter().map(|p| p.ty).collect());
        let name = tys.symbol(name);
        let args = Rc::new([Arg::Ty(callee.ty), Arg::Ty(types)]);
        let ty = tys.mk(TyKind::Proj(tid, name, args));
        let lives = callee.lives.iter();
        let lives = lives.chain(params.iter().flat_map(|p| &p.lives)).copied();
        let lives = lives.chain(own).collect();
        Live { ty, lives }
    }

    /// The output of `future`.
    pub(super) fn output_of_future(&mut self, future: Live) -> Live {
        let Some(trait_id) = self.cx.lang.future else {
            return future;
        };
        let tys = &mut self.cx.sema.tys;
        let name = tys.symbol("Output");
        let of = TyKind::Proj(trait_id, name, Rc::new([Arg::Ty(future.ty)]));
        let ty = tys.mk(of);
        let lives = future.lives;
        self.normalized(Live { ty, lives })
    }

    /// What a bound of an `AsyncFn` trait says about `future`, the projection with these
    /// arguments.
    fn bounds_of_future(&mut self, future: &Live, args: &[Arg]) -> Option<Vec<Known>> {
        let trait_id = self.cx.lang.future?;
        let (ty, tuple) = (args[0].ty()?, args[1].ty()?);
        let TyKind::Tuple(types) = self.cx.kind(tuple) else {
            return None;
        };
        let mut rest = Rest(&future.lives);
        let lives = rest.take(self.count(ty)).to_vec();
        let callee = Live { ty, lives };
        let stated = self.stated_signature(&callee, Family::Async, Some(&types))?;
        for param in &stated.params {
            let given = rest.take(param.lives.len());
            self.equate(param.ty, given, &param.lives);
        }
        let output = self.finish(stated.gives);
        let tys = &mut self.cx.sema.tys;
        let args: Args = Rc::new([Arg::Ty(future.ty)]);
        let name = tys.symbol("Output");
        let of = tys.mk(TyKind::Proj(trait_id, name, Rc::clone(&args)));
        Some(alloc::vec![
            Known {
                pred: Pred::Trait(TraitRef { trait_id, args }),
                lives: future.lives.clone(),
            },
            Known {
                pred: Pred::Proj(of, output.ty),
                lives: [&future.lives[..], &output.lives[..]].concat(),
            },
        ])
    }

    /// The type that an impl gives the `impl Trait` type `i` of the method `def` of its trait.
    fn opaque_of_impl(&mut self, def: DefId, i: u32, args: &Args, lives: &[Life]) -> Option<Live> {
        let Def::Trait(tid, item) = self.cx.sema.def(def) else {
            return None;
        };
        let of = self.cx.sema.def_lifetimes(def);
        let of = self.ok(of)?;
        let count = self.cx.sema.trait_info(tid).ok()?.generics.params.len();
        let (lifetimes, rest) = lives.split_at(of.params.len());
        let (of_trait, own) = lifetimes.split_at(of.parent);
        let (first, others) = rest.split_at(self.count(args[0].ty()?));
        let (others, own_args) = others.split_at(self.count_all(&args[1..count]));
        let tr = TraitRef {
            trait_id: tid,
            args: args[..count].into(),
        };
        let of_trait = [first, of_trait, others].concat();
        let selection = self.cx.probe(|cx| match cx.select(&tr, 0) {
            Answer::Yes(s) => Some(s),
            _ => None,
        });
        let Selection::Impl(idx) = selection? else {
            return None;
        };
        let name = self.cx.sema.trait_item_name(tid, item);
        let given_item = self.cx.sema.impl_item(idx, &name)?;
        let (mut impl_args, mut given) = self.by_impl(idx, &tr, &of_trait)?;
        let impl_def = self.cx.sema.def_id(Def::ImplItem(idx, given_item));
        let method = self.cx.sema.def_lifetimes(impl_def);
        let method = self.ok(method)?;
        // Arguments can be written for the early lifetimes, in this order. The function of the
        // impl can declare the others in any way: it takes what that of the trait is given.
        let early = own.iter().zip(&of.is_late[of.parent..]);
        let mut early = early.filter(|(_, is_late)| !**is_late).map(|(l, _)| *l);
        for is_late in &method.is_late[method.parent..] {
            let life = match is_late {
                true => None,
                false => early.next(),
            };
            let life = life.unwrap_or_else(|| self.lives.open());
            given.lifetimes.push(life);
        }
        let of_method = self.split(&args[count..], own_args);
        given.args.extend(of_method.iter().cloned());
        impl_args.extend(args[count..].iter().copied());
        let mut of_args = alloc::vec![first.to_vec()];
        of_args.extend(self.split(&args[1..count], others));
        of_args.extend(of_method);
        let of_like = Given {
            lifetimes: lifetimes.to_vec(),
            args: of_args,
        };
        for (like, input) in of.inputs.iter().zip(&method.inputs) {
            let from = self.instance(like, args, &of_like);
            let to = self.instance(input, &impl_args, &given);
            self.used_as(&from, &to);
        }
        // The function of the impl relies on well-formed types in its own signature.
        for t in method.inputs.iter().chain([&method.output]) {
            let written = self.written_instance(t, &impl_args, &given);
            self.demand_well_formed(&written);
        }
        let output = self.instance(&method.output, &impl_args, &given);
        self.part_like((def, i), of.output.ty, output)
    }

    /// The part of `live` at the place where the type `like` has the `impl Trait` type `opaque`.
    fn part_like(&mut self, opaque: (DefId, u32), like: Ty, live: Live) -> Option<Live> {
        if matches!(self.cx.kind(like), TyKind::Opaque(def, i, _) if (def, i) == opaque) {
            return Some(live);
        }
        let parts = (self.cx.sema.parts(like), self.cx.sema.parts(live.ty));
        let (like, parts) = (self.ok(parts.0)?, self.ok(parts.1)?);
        let mut rest = Rest(&live.lives);
        for (like, part) in like.iter().zip(&parts) {
            match (like, part) {
                (_, Part::Lifetimes(n, _)) => {
                    rest.take(*n);
                }
                (like, Part::Type(ty, _) | Part::Result(ty)) => {
                    let lives = rest.take(self.count(*ty)).to_vec();
                    if let Part::Type(like, _) | Part::Result(like) = like
                        && let Some(found) = self.part_like(opaque, *like, Live { ty: *ty, lives })
                    {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The associated type that a bound or an impl tells.
    fn associated(
        &mut self,
        (tid, name, args): (TraitId, Symbol, &Args),
        lives: &[Life],
    ) -> Option<Live> {
        let mut rest = Rest(lives);
        let self_ty = args[0].ty()?;
        let own_ty = Live {
            ty: self_ty,
            lives: rest.take(self.count(self_ty)).to_vec(),
        };
        let own_ty = self.normalized(own_ty);
        let (normal, own_lives) = self.normalized_args(tid, args, lives);
        let mut is_left_out = false;
        for k in self.known_of(&own_ty) {
            let is_it = |s: &Self, k: &Fact, of: &[Arg]| match k.bound.pred {
                Pred::Proj(q, _) => matches!(s.cx.kind(q), TyKind::Proj(t, n, a)
                    if (t, n) == (tid, name) && a[..] == *of),
                _ => false,
            };
            let known = match is_it(self, &k, &normal) {
                true => k,
                false => {
                    let is_other = matches!(k.bound.pred, Pred::Proj(q, _)
                        if matches!(self.cx.kind(q), TyKind::Proj(t, n, a)
                            if (t, n) == (tid, name)
                                && self.cx.sema.tys.args_have(&a, HAS_PROJ)));
                    match is_other.then(|| self.normalized_known(k)).flatten() {
                        Some(k) if is_it(self, &k, &normal) => k,
                        _ => continue,
                    }
                }
            };
            let Pred::Proj(q, ty) = known.bound.pred else {
                continue;
            };
            let is_whole = own_lives.len() == self.count(q);
            let first = if is_whole { &own_lives[..] } else { &[] };
            // What the bound itself needs follows from the type being well-formed.
            let lives = self.use_fact(&known, first);
            let (of_proj, of_type) = lives.split_at(self.count(q));
            let is_sure = is_whole && self.are_known_equal(q, of_proj, &own_lives);
            if self.assumed != Assumed::No && !is_sure {
                is_left_out = true;
                continue;
            }
            if is_whole {
                self.equate(q, of_proj, &own_lives);
            }
            let lives = of_type.to_vec();
            return Some(self.normalized(Live { ty, lives }));
        }
        if is_left_out {
            self.assumed = Assumed::Open;
            return None;
        }
        let count = self.cx.sema.trait_info(tid).ok()?.generics.params.len();
        let tr = TraitRef {
            trait_id: tid,
            args: normal[..count].into(),
        };
        let selection = self.cx.probe(|cx| match cx.select(&tr, 0) {
            Answer::Yes(s) => Some(s),
            _ => None,
        });
        let Selection::Impl(idx) = selection? else {
            return match self.cx.kind(own_ty.ty) {
                TyKind::Coroutine(id, _) if Some(tid) == self.cx.lang.future => {
                    Some(self.output_of(id, &own_ty))
                }
                _ => None,
            };
        };
        self.type_by_impl(idx, (tid, name, &normal), &own_lives)
    }

    /// The type that the impl `idx` gives the projection with these arguments and lifetimes.
    pub(super) fn type_by_impl(
        &mut self,
        idx: usize,
        (tid, name, args): (TraitId, Symbol, &[Arg]),
        lives: &[Life],
    ) -> Option<Live> {
        let count = self.cx.sema.trait_info(tid).ok()?.generics.params.len();
        let tr = TraitRef {
            trait_id: tid,
            args: args[..count].into(),
        };
        let generics = &self.cx.sema.traits[tid.0 as usize].decl.generics;
        let own = generics.lifetimes.len();
        let of_trait = lives[..self.count_all(&args[..count]) + own].to_vec();
        let (mut impl_args, mut given) = self.by_impl(idx, &tr, &of_trait)?;
        let block = Rc::clone(&self.cx.sema.trait_impls[idx].block);
        let name = String::from(self.cx.sema.tys.name(name));
        let item = block
            .items
            .iter()
            .position(|i| matches!(&i.kind, ItemKind::TypeAlias(a) if a.name == name));
        let Some(item) = item else {
            let symbol = self.cx.sema.tys.symbol(&name);
            let default = self.cx.sema.assoc_default(tid, symbol);
            let default = self.ok(default)??;
            let given = self.given_to_projection(tid, args, lives);
            return Some(self.instance(&default, args, &given));
        };
        let def = self.cx.sema.def_id(Def::ImplItem(idx, item as u32));
        let output = self.cx.sema.def_lifetimes(def);
        let output = self.ok(output)?;
        // The arguments of the associated type itself come last.
        let own_args = &args[count..];
        let own = output.params.len() - output.parent;
        // It is an error of the impl if its type has more lifetimes than that of the trait.
        let first = lives.len().checked_sub(own + self.count_all(own_args))?;
        let mut rest = Rest(&lives[first..]);
        given.lifetimes.extend_from_slice(rest.take(own));
        given.args.extend(self.split(own_args, rest.0));
        impl_args.extend_from_slice(own_args);
        Some(self.instance(&output.output, &impl_args, &given))
    }

    /// Whether the declarations tell that the lifetimes `a` and `b` of the type `ty` are the same
    /// wherever that matters.
    fn are_known_equal(&mut self, ty: Ty, a: &[Life], b: &[Life]) -> bool {
        let shape = self.shape(ty);
        let mut pairs = a.iter().zip(b).zip(&shape.positions);
        pairs.all(|((&a, &b), place)| {
            a == b
                || place.variance == Variance::Independent
                || !a.is_bound() && !b.is_bound() && self.is_known(a, b) && self.is_known(b, a)
        })
    }

    pub(super) fn count_all(&mut self, args: &[Arg]) -> usize {
        let types = args.iter().filter_map(Arg::ty);
        types.map(|t| self.count(t)).sum()
    }

    /// The bounds that the type itself has: those of the associated type that a projection
    /// names, of an `impl Trait` type, or of the trait of an object.
    pub(super) fn own_bounds(&mut self, live: &Live) -> Vec<Fact> {
        let mut of_owner = Vec::new();
        let known = match self.cx.kind(live.ty) {
            TyKind::Proj(ASYNC_FN_MUT | ASYNC_FN_ONCE, _, args) => {
                self.bounds_of_future(live, &args).unwrap_or_default()
            }
            TyKind::Proj(tid, name, args) if !is_async_call(tid) => {
                let of = self.cx.sema.assoc_lifetimes(tid, name);
                let Some(of) = self.ok(of) else {
                    return Vec::new();
                };
                let given = self.given_to_projection(tid, &args, &live.lives);
                // A bound `Trait<Name: ..>` of a type that this one belongs to.
                let mut owner = (args[0].ty(), live.lives.clone());
                while let (Some(ty), mut lives) = owner {
                    lives.truncate(self.count(ty));
                    let mut stated = self.own_bounds(&Live {
                        ty,
                        lives: lives.clone(),
                    });
                    stated.retain(|k| k.bound.pred.self_ty(&self.cx.sema.tys) == live.ty);
                    of_owner.append(&mut stated);
                    owner = match self.cx.kind(ty) {
                        TyKind::Proj(t, _, args) if !is_async_call(t) => (args[0].ty(), lives),
                        _ => (None, lives),
                    };
                }
                let mut known = self.instances(&of.demands, &args, &given);
                let clauses = self.cx.sema.assoc_clauses(tid, name);
                if let Some(clauses) = self.ok(clauses) {
                    known.extend(self.instances(&clauses, &args, &given));
                }
                known
            }
            TyKind::Opaque(def, i, args) => {
                let of = self.cx.sema.def_lifetimes(def);
                let Some(of) = self.ok(of) else {
                    return Vec::new();
                };
                let (lifetimes, rest) = live.lives.split_at(of.params.len());
                let given = Given {
                    lifetimes: lifetimes.to_vec(),
                    args: self.split(&args, rest),
                };
                self.instances(&of.opaques[i as usize].demands, &args, &given)
            }
            TyKind::Dyn(d) => return self.bounds_of_object(live, &d, true),
            _ => return Vec::new(),
        };
        let known = known.into_iter().map(|k| self.stated(k));
        let mut known: Vec<Fact> = known.collect();
        known.extend(of_owner);
        self.with_supertraits(known)
    }

    /// The bounds of the object type `d`, or those of the value in such an object. The type has
    /// them if it meets what the trait demands. That the value does is known.
    pub(super) fn bounds_of_object(&mut self, live: &Live, d: &DynTy, is_type: bool) -> Vec<Fact> {
        let of_trait = &live.lives[..live.lives.len() - 1];
        let known = self.bounds_with_self(live, d, of_trait).into_iter();
        let known: Vec<Fact> = known.map(|k| self.stated(k)).collect();
        let count = known.len();
        let mut known = self.with_supertraits(known);
        // It has its trait for those lifetimes with which its associated types are well-formed
        // as well.
        let own = known[..count].iter();
        let mut outlives: Vec<Need> = own.flat_map(|k| k.needs.outlives.iter().cloned()).collect();
        let bounds: Vec<Known> = known.iter().map(|k| k.bound.clone()).collect();
        if is_type {
            for bound in &bounds[..count] {
                outlives.extend(self.demands_on_self(bound));
            }
            outlives.extend(self.agreements(&bounds));
        }
        let states_type = bounds.iter().any(|k| matches!(k.pred, Pred::Proj(..)));
        let mut of_traits: Vec<(Option<TraitRef>, Rc<Needs>)> = Vec::new();
        for fact in &mut known {
            let of = match is_type && states_type {
                true => self.trait_of(&fact.bound.pred),
                false => None,
            };
            if let Some((_, needs)) = of_traits.iter().find(|(t, _)| *t == of) {
                fact.needs = Rc::clone(needs);
                continue;
            }
            let stated = of.as_ref().map(|tr| self.stated_for(tr, &bounds));
            fact.needs = Rc::new(Needs {
                outlives: outlives.clone(),
                stated: stated.unwrap_or_default(),
            });
            of_traits.push((of, Rc::clone(&fact.needs)));
        }
        known
    }

    /// The trait that the bound is of, or that of the associated type.
    fn trait_of(&mut self, pred: &Pred) -> Option<TraitRef> {
        let proj = match pred {
            Pred::Trait(tr) => return Some(tr.clone()),
            Pred::Proj(proj, _) => *proj,
            Pred::Fn(_) => return None,
        };
        let TyKind::Proj(trait_id, _, args) = self.cx.kind(proj) else {
            return None;
        };
        let count = self
            .cx
            .sema
            .trait_info(trait_id)
            .ok()?
            .generics
            .params
            .len();
        let args = args[..count].into();
        Some(TraitRef { trait_id, args })
    }

    /// What of the `bounds` of an object type tells what has to hold for it to have the trait of
    /// `tr`: the types that it states for this trait and its supertraits, and those of the traits
    /// that have clauses about them.
    fn stated_for(&mut self, tr: &TraitRef, bounds: &[Known]) -> Vec<Known> {
        let mut reached = alloc::vec![Pred::Trait(tr.clone())];
        self.cx.elaborate(&mut reached);
        let mut out = Vec::new();
        for k in bounds {
            let is_wanted = match &k.pred {
                Pred::Trait(t) => {
                    t.self_ty() == tr.self_ty() && self.has_clauses_about_types(t.trait_id)
                }
                _ => true,
            };
            let of = self.trait_of(&k.pred).map(Pred::Trait);
            if is_wanted && of.is_some_and(|of| reached.contains(&of)) {
                out.push(k.clone());
            }
        }
        out
    }

    /// What has to hold for no two of the types that an object type states to contradict one
    /// another: those for one projection are the same if the lifetimes of the projection are.
    fn agreements(&mut self, stated: &[Known]) -> Vec<Need> {
        let mut out = Vec::new();
        for (i, a) in stated.iter().enumerate() {
            let Pred::Proj(p, _) = a.pred else {
                continue;
            };
            let of_proj = self.count(p);
            for b in stated[..i].iter().filter(|b| b.pred == a.pred) {
                let lives = || a.lives.iter().copied().zip(b.lives.iter().copied());
                // The lifetimes that are one then.
                let mut classes: Vec<Vec<Life>> = Vec::new();
                for (x, y) in lives().take(of_proj) {
                    let has = |c: &Vec<Life>| c.contains(&x) || c.contains(&y);
                    let (joined, others): (Vec<_>, Vec<_>) = classes.into_iter().partition(has);
                    classes = others;
                    classes.push(joined.into_iter().flatten().chain([x, y]).collect());
                }
                let is_one = |(x, y): (Life, Life)| {
                    x == y || classes.iter().any(|c| c.contains(&x) && c.contains(&y))
                };
                let others = lives().skip(of_proj).filter(|&pair| !is_one(pair));
                out.extend(others.flat_map(|(x, y)| Need::equal(x, y)));
            }
        }
        out
    }

    /// The parameters of a trait and of its associated type for the projection with `lives`.
    pub(super) fn given_to_projection(
        &mut self,
        tid: TraitId,
        args: &[Arg],
        lives: &[Life],
    ) -> Given {
        let generics = &self.cx.sema.traits[tid.0 as usize].decl.generics;
        let (own, count) = (generics.lifetimes.len(), generics.len() + 1);
        let mut given = Given::default();
        let mut rest = Rest(lives);
        for (i, arg) in args.iter().enumerate() {
            if i == count {
                let after = self.count_all(&args[count..]);
                let of_type = rest.take(rest.0.len() - after);
                given.lifetimes.extend_from_slice(of_type);
            }
            let count = arg.ty().map_or(0, |t| self.count(t));
            given.args.push(rest.take(count).to_vec());
            if i == 0 {
                given.lifetimes.extend_from_slice(rest.take(own));
            }
        }
        given.lifetimes.extend_from_slice(rest.0);
        given
    }

    fn instances(&mut self, demands: &Demands, args: &[Arg], given: &Given) -> Vec<Known> {
        let preds = demands.preds.iter();
        preds.map(|p| self.as_written(p, args, given)).collect()
    }

    /// The principal trait of the object type `d`, which has the lifetimes `of_trait`, with its
    /// associated types, as bounds of the type `live`.
    pub(super) fn bounds_with_self(
        &mut self,
        live: &Live,
        d: &DynTy,
        of_trait: &[Life],
    ) -> Vec<Known> {
        // The lifetimes of the type are now in the binder of a bound.
        let depths = self.cx.sema.depths_of(Arg::Ty(live.ty));
        let own: Vec<Life> = nested(&live.lives, &depths, 1).collect();
        // Those of its trait are in the binder of the object, which becomes that of the bound.
        let with = |part: &[Life]| [&own[..], part].concat();
        let preds = self.cx.object_bounds(live.ty, d);
        let mut out = Vec::new();
        match &d.principal {
            Principal::Trait(tid, args) => {
                let lifetimes = self.cx.sema.traits[tid.0 as usize]
                    .decl
                    .generics
                    .lifetimes
                    .len();
                let count = lifetimes + self.count_all(args);
                let (of_principal, of_assocs) = of_trait.split_at(count);
                let mut all = alloc::vec![Arg::Ty(live.ty)];
                all.extend(args.iter().copied());
                let tr = TraitRef {
                    trait_id: *tid,
                    args: all.into(),
                };
                out.push(Known {
                    pred: Pred::Trait(tr),
                    lives: with(of_principal),
                });
                let mut rest = Rest(of_assocs);
                for &(name, ty) in &d.assocs {
                    let of_type = rest.take(self.count(ty));
                    // The trait that declares it can be a supertrait.
                    let pred = preds.iter().find(|p| {
                        matches!(p, Pred::Proj(q, _) if matches!(self.cx.kind(*q),
                            TyKind::Proj(_, n, _) if n == name))
                    });
                    let Some(Pred::Proj(q, _)) = pred.cloned() else {
                        continue;
                    };
                    let TyKind::Proj(tid, _, args) = self.cx.kind(q) else {
                        continue;
                    };
                    let owner = self.stated(out[0].clone());
                    let owner = self.with_supertraits(alloc::vec![owner]).into_iter();
                    let mut owner = owner.map(|k| k.bound).filter(|k| {
                        matches!(&k.pred, Pred::Trait(t) if t.trait_id == tid && t.args == args)
                    });
                    let Some(owner) = owner.next() else {
                        continue;
                    };
                    out.push(Known {
                        pred: Pred::Proj(q, ty),
                        lives: [&owner.lives[..], of_type].concat(),
                    });
                }
            }
            Principal::Fn(..) => {
                if let Some(pred) = preds.iter().find(|p| matches!(p, Pred::Fn(_))) {
                    out.push(Known {
                        pred: pred.clone(),
                        lives: with(of_trait),
                    });
                }
            }
            Principal::None => {}
        }
        out
    }

    /// The auto traits of the object type `d` as bounds of the type `live`.
    pub(super) fn auto_bounds(&mut self, live: &Live, d: &DynTy) -> Vec<Known> {
        let depths = self.cx.sema.depths_of(Arg::Ty(live.ty));
        let lives: Vec<Life> = nested(&live.lives, &depths, 1).collect();
        let bound = |&trait_id: &TraitId| {
            let args = Rc::new([Arg::Ty(live.ty)]);
            let pred = Pred::Trait(TraitRef { trait_id, args });
            let lives = lives.clone();
            Known { pred, lives }
        };
        d.autos.iter().map(bound).collect()
    }

    /// `known` and the bounds of the supertraits, which hold where those of the traits do.
    pub(super) fn with_supertraits(&mut self, mut known: Vec<Fact>) -> Vec<Fact> {
        let mut next = 0;
        while let Some(Fact { bound: k, needs }) = known.get(next).cloned() {
            next += 1;
            let Pred::Trait(tr) = &k.pred else {
                continue;
            };
            let supers = self.cx.sema.trait_lifetimes(tr.trait_id);
            let Some(supers) = self.ok(supers) else {
                continue;
            };
            // The lifetimes that the bound binds stay in the binder of each bound that follows.
            let shape = self.shape_of(&k.pred);
            let bound = self.lives.count_bound(&shape, &k.lives, 0);
            let outer: Vec<Life> = k.lives.clone();
            let given = self.given_to_projection(tr.trait_id, &tr.args, &outer);
            for p in &supers.demands.preds {
                let sup = self.super_goal(p, &tr.args, &given, bound);
                // What the supertrait itself needs, the declaration of the trait has.
                let sup = Fact {
                    bound: sup,
                    needs: Rc::clone(&needs),
                };
                if !known.contains(&sup) {
                    known.push(sup);
                }
            }
        }
        known
    }

    /// The bound `p` of a trait for `given`, which is in the binder of a bound with `bound`
    /// lifetimes. Those that `p` binds itself come after them.
    fn super_goal(&mut self, p: &LtPred, args: &[Arg], given: &Given, bound: u32) -> Known {
        let shape = self.shape_of(&p.pred);
        let depths = shape.positions.iter().map(|p| p.depth);
        let lts: Vec<Lt> = p
            .lts
            .iter()
            .zip(depths)
            .map(|(lt, of)| match lt {
                Lt::Bound { depth, index } if *depth == of => Lt::Bound {
                    depth: *depth,
                    index: index + bound,
                },
                other => *other,
            })
            .collect();
        // `given` is in the binder already.
        let lives = self.filled(&shape, &lts, args, given);
        let pred = p.pred.subst(&mut self.cx.sema.tys, args);
        Known { pred, lives }
    }
}
