//! The lifetimes of the types that projections stand for, and the bounds that types have
//! themselves.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::super::TraitId;
use super::super::declared::ImplId;
use super::super::defs::Def;
use super::super::lifetimes::{Demands, Lt, LtPred};
use super::super::positions::{Nested, Part};
use super::super::select::{Answer, FN_ONCE, Selection, is_call};
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Given, Known};
use super::lives::{Life, Live};
use crate::rust::ast::{Family, ItemKind};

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
        let to = self.cx.normalize(live.ty);
        let to = self.cx.resolve(to);
        let lives = self.lives_after(live.ty, &live.lives, to);
        Live { ty: to, lives }
    }

    /// The lifetimes of `to`, the normal form of `from` with the lifetimes `lives`.
    fn lives_after(&mut self, from: Ty, lives: &[Life], to: Ty) -> Vec<Life> {
        if from == to || lives.is_empty() && self.count(to) == 0 {
            return lives.to_vec();
        }
        let kinds = (self.cx.kind(from), self.cx.kind(to));
        if let (TyKind::Proj(..) | TyKind::Opaque(..), _) = kinds {
            return self.projected(from, lives, to);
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
                (Part::Type(from, _), Part::Type(to, _)) => {
                    let own = rest.take(self.count(*from));
                    out.extend(self.lives_after(*from, own, *to));
                }
                _ => {}
            }
        }
        out
    }

    /// The lifetimes of the type `to` for which nothing tells how they follow from `lives`: each
    /// can be any of them.
    fn mixed(&mut self, lives: &[Life], to: Ty) -> Vec<Life> {
        let count = self.count(to);
        let out = self.lives.open_list(count);
        for &shorter in &out {
            for &longer in lives.iter().filter(|l| !l.is_bound()) {
                self.lives.outlives(longer, shorter);
            }
        }
        out
    }

    /// The lifetimes of `to`, for which the projection `from` stands.
    fn projected(&mut self, from: Ty, lives: &[Life], to: Ty) -> Vec<Life> {
        let found = match self.cx.kind(from) {
            TyKind::Proj(tid, _, args) if is_call(tid) => self.called(tid, &args, lives),
            TyKind::Proj(tid, name, args) => self.associated((tid, name, &args), lives),
            _ => None,
        };
        match found {
            Some(found) if found.ty == to => found.lives,
            // The arguments can have projections themselves.
            _ if self.count(from) == lives.len() && self.cx.kind(from) == self.cx.kind(to) => {
                lives.to_vec()
            }
            _ => self.mixed(lives, to),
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
        let family = match tid {
            FN_ONCE => Family::Plain,
            _ => Family::Async,
        };
        let sig = self.signature(&callee, family, None)?;
        if let Some(TyKind::Tuple(ts)) = args.get(1).and_then(Arg::ty).map(|t| self.cx.kind(t)) {
            for (&t, param) in ts.iter().zip(&sig.params) {
                let lives = rest.take(self.count(t)).to_vec();
                let given = self.normalized(Live { ty: t, lives });
                if given.ty == param.ty {
                    self.flow(param.ty, &given.lives, &param.lives);
                }
            }
        }
        // TODO: the futures of the `AsyncFn` traits that can borrow from the callee.
        Some(sig.ret)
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
        let normal = self.cx.normalize_args(args);
        for k in self.known_of(&own_ty) {
            let Pred::Proj(q, ty) = k.pred else {
                continue;
            };
            let fits = matches!(self.cx.kind(q), TyKind::Proj(t, n, a)
                if (t, n) == (tid, name) && (a == *args || a[..] == normal[..]));
            if !fits {
                continue;
            }
            let shape = self.shape_of(&k.pred);
            let known = self.lives.release(&shape, &k.lives, 0, |s, _| s.open());
            let (of_proj, of_type) = known.split_at(self.count(q));
            if of_proj.len() == lives.len() {
                self.equate(q, of_proj, lives);
            }
            let lives = of_type.to_vec();
            return Some(self.normalized(Live { ty, lives }));
        }
        let count = self.cx.sema.trait_info(tid).ok()?.generics.params.len();
        let tr = TraitRef {
            trait_id: tid,
            args: normal[..count].into(),
        };
        let of_trait = self.trait_lives(tid, &args[..count], lives);
        let selection = self.cx.probe(|cx| match cx.select(&tr, 0) {
            Answer::Yes(s) => Some(s),
            _ => None,
        });
        let Selection::Impl(idx) = selection? else {
            return match self.cx.kind(self_ty) {
                TyKind::Coroutine(id, _) if Some(tid) == self.cx.lang.future => {
                    self.output_of(id, &own_ty)
                }
                _ => None,
            };
        };
        let (mut impl_args, mut given) = self.by_impl(idx, &tr, &of_trait)?;
        let block = Rc::clone(&self.cx.sema.trait_impls[idx].block);
        let name = String::from(self.cx.sema.tys.name(name));
        let item = block
            .items
            .iter()
            .position(|i| matches!(&i.kind, ItemKind::TypeAlias(a) if a.name == name))?;
        let of = self.cx.sema.impl_lifetimes(ImplId::Trait(idx));
        let of = self.ok(of)?;
        // The bounds of the impl can determine arguments that its header does not.
        let projections = of.demands.preds.iter();
        let projections = projections
            .filter(|p| matches!(p.pred, Pred::Proj(..)))
            .cloned();
        let demands = Demands {
            preds: projections.collect(),
            outlives: Vec::new(),
        };
        self.demand(&demands, &impl_args, &given);
        let def = self.cx.sema.def_id(Def::ImplItem(idx, item as u32));
        let output = self.cx.sema.def_lifetimes(def);
        let output = self.ok(output)?;
        // The arguments of the associated type itself come last.
        let own_args = &args[count..];
        let own = output.params.len() - output.parent;
        let mut rest = Rest(&lives[lives.len() - own - self.count_all(own_args)..]);
        given.lifetimes.extend_from_slice(rest.take(own));
        given.args.extend(self.split(own_args, rest.0));
        impl_args.extend(normal[count..].iter().copied());
        Some(self.instance(&output.output, &impl_args, &given))
    }

    fn count_all(&mut self, args: &[Arg]) -> usize {
        let types = args.iter().filter_map(Arg::ty);
        types.map(|t| self.count(t)).sum()
    }

    /// The lifetimes of a trait at the start of `lives`, for the normal forms of its arguments.
    fn trait_lives(&mut self, tid: TraitId, args: &[Arg], lives: &[Life]) -> Vec<Life> {
        let own = self.cx.sema.traits[tid.0 as usize]
            .decl
            .generics
            .lifetimes
            .len();
        let mut rest = Rest(lives);
        let mut out = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            if let Arg::Ty(ty) = *arg {
                let lives = rest.take(self.count(ty)).to_vec();
                out.extend(self.normalized(Live { ty, lives }).lives);
            }
            if i == 0 {
                out.extend_from_slice(rest.take(own));
            }
        }
        out
    }

    /// The bounds that the type itself has: those of the associated type that a projection
    /// names, of an `impl Trait` type, or of the trait of an object.
    pub(super) fn own_bounds(&mut self, live: &Live) -> Vec<Known> {
        let known = match self.cx.kind(live.ty) {
            TyKind::Proj(tid, name, args) if !is_call(tid) => {
                let of = self.cx.sema.assoc_lifetimes(tid, name);
                let Some(of) = self.ok(of) else {
                    return Vec::new();
                };
                let given = self.given_to_projection(tid, &args, &live.lives);
                self.instances(&of.demands, &args, &given)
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
            TyKind::Dyn(d) => self.bounds_of_object(live, &d),
            _ => return Vec::new(),
        };
        self.with_supertraits(known)
    }

    /// The parameters of a trait and of its associated type for the projection with `lives`.
    fn given_to_projection(&mut self, tid: TraitId, args: &[Arg], lives: &[Life]) -> Given {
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
        preds.map(|p| self.goal(p, args, given)).collect()
    }

    /// The principal trait of an object with its associated types.
    fn bounds_of_object(&mut self, live: &Live, d: &DynTy) -> Vec<Known> {
        // The lifetimes of the type are now in the binder of a bound.
        let own: Vec<Life> = live.lives.iter().map(|l| l.under(1)).collect();
        // Those of its trait are in the binder of the object, which becomes that of the bound.
        let of_trait = &live.lives[..live.lives.len() - 1];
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
                    let owner = self.with_supertraits(alloc::vec![out[0].clone()]);
                    let owner = owner.into_iter().find(|k| {
                        matches!(&k.pred, Pred::Trait(t) if t.trait_id == tid && t.args == args)
                    });
                    let Some(owner) = owner else {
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

    /// `known` and the bounds of the supertraits.
    pub(super) fn with_supertraits(&mut self, mut known: Vec<Known>) -> Vec<Known> {
        let mut next = 0;
        while let Some(k) = known.get(next).cloned() {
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
            let bound = self.lives.count_bound(&shape, &k.lives);
            let outer: Vec<Life> = k.lives.clone();
            let given = self.given_to_projection(tr.trait_id, &tr.args, &outer);
            for p in &supers.demands.preds {
                let sup = self.super_goal(p, &tr.args, &given, bound);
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
        let lives = &mut self.lives;
        let lives = shape.fill(&lts, &given.lifetimes, &given.args, |lt| lives.declared(lt));
        let pred = p.pred.subst(&mut self.cx.sema.tys, args);
        self.normalized_goal(Known { pred, lives })
    }
}
