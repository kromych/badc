//! The types that the `impl Trait` types of a function stand for in its own body. Outside, such
//! a type is known by the lifetimes that it captures, so what it stands for can have only these.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::body::RevealOpaque;
use super::super::lifetimes::{Longer, Lt};
use super::super::positions::{Part, Variance};
use super::super::ty::*;
use super::Borrows;
use super::bounds::Known;
use super::lives::{Life, Live, Origin, Why};
use super::normal::Rest;
use crate::rust::span::Span;

impl Borrows<'_, '_> {
    /// `live` with the `impl Trait` types of the function replaced by what they stand for.
    pub(super) fn revealed(&mut self, live: Live) -> Live {
        let tys = &mut self.cx.sema.tys;
        let Some(def) = self.def.filter(|_| tys.has(live.ty, HAS_OPAQUE)) else {
            return live;
        };
        let mut f = RevealOpaque::new(def, self.out.opaques.clone());
        let ty = tys.fold(live.ty, &mut f);
        let lives = self.revealed_lives(live.ty, &live.lives, ty);
        self.normalized(Live { ty, lives })
    }

    /// The lifetimes of `to`, which is `from` with what these types stand for.
    fn revealed_lives(&mut self, from: Ty, lives: &[Life], to: Ty) -> Vec<Life> {
        if from == to {
            return lives.to_vec();
        }
        if let TyKind::Opaque(def, i, _) = self.cx.kind(from)
            && Some(def) == self.def
        {
            let ty = self.out.opaques[i as usize];
            let lives = self.hidden_lives(i, from, lives);
            return match ty == from {
                true => lives,
                false => self.revealed_lives(ty, &lives, to),
            };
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
                    out.extend(self.revealed_lives(*from, own, *to));
                }
                _ => {}
            }
        }
        out
    }

    /// New lifetimes for what these types stand for.
    pub(super) fn lives_of_hidden(&mut self) -> Vec<Vec<Life>> {
        let types = self.out.opaques.iter();
        types.map(|&ty| self.open_live(ty).lives).collect()
    }

    /// The lifetimes in what the type `index` of the function stands for, which is `ty` with
    /// `lives`. The function knows that for its own lifetimes only.
    pub(super) fn hidden_lives(&mut self, index: u32, ty: Ty, lives: &[Life]) -> Vec<Life> {
        let shape = self.shape(ty);
        let own = self.own.lifetimes.clone();
        for ((place, &life), own) in shape.positions.iter().zip(lives).zip(own) {
            if place.variance != Variance::Independent {
                self.lives.equal(life, own);
            }
        }
        self.hidden[index as usize].clone()
    }

    /// The types `from` and `to` with what the function hides behind its `impl Trait` types, if
    /// they are one type then.
    pub(super) fn both_revealed(&mut self, from: &Live, to: &Live) -> Option<(Live, Live)> {
        let has_opaque = |s: &Self, ty: Ty| s.cx.sema.tys.has(ty, HAS_OPAQUE);
        let def = self.def?;
        if self.out.opaques.is_empty() || !has_opaque(self, from.ty) && !has_opaque(self, to.ty) {
            return None;
        }
        let mut f = RevealOpaque::new(def, self.out.opaques.clone());
        let tys = &mut self.cx.sema.tys;
        let is_same = tys.fold(from.ty, &mut f) == tys.fold(to.ty, &mut f);
        is_same.then(|| (self.revealed(from.clone()), self.revealed(to.clone())))
    }

    /// Demands what the declaration says of the calls of the values of its `impl Trait` types that
    /// stand for `ty`.
    pub(in super::super) fn demand_of_results(&mut self, ty: Ty) {
        let Some(of) = self
            .declared
            .clone()
            .filter(|_| self.out.opaques.contains(&ty))
        else {
            return;
        };
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let own = self.out.opaques.iter().zip(&of.opaques);
        for (_, opaque) in own.filter(|(hidden, _)| **hidden == ty) {
            let preds = opaque.demands.preds.iter();
            for p in preds.filter(|p| matches!(p.pred, Pred::Fn(_))) {
                let goal = self.goal(p, &args, &given);
                let goal = self.revealed_goal(goal);
                self.prove(&goal);
            }
        }
    }

    /// Demands what the declaration says about these types.
    pub(super) fn check_hidden(&mut self) {
        let Some(of) = self.declared.clone() else {
            return;
        };
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        self.lives.cause = super::lives::Cause::always(self.span_of_result());
        for i in 0..self.hidden.len() {
            let Some(opaque) = of.opaques.get(i) else {
                continue;
            };
            let captures = opaque.captures.as_ref();
            let is_captured = |k: usize| captures.is_none_or(|c| c.contains(&Lt::Param(k as u32)));
            let captured = (0..given.lifetimes.len()).filter(|&k| is_captured(k));
            let captured: Vec<Life> = captured.map(|k| given.lifetimes[k]).collect();
            let tells_all = captured.len() == given.lifetimes.len();
            let live = Live {
                ty: self.out.opaques[i],
                lives: self.hidden[i].clone(),
            };
            let outer = self.lives.cause;
            self.lives.cause.why = Why::Hidden(i as u32);
            self.tell_hidden(i, &live, (&captured, tells_all));
            self.lives.cause = outer;
            for p in &opaque.demands.preds {
                let goal = self.goal(p, &args, &given);
                let goal = self.revealed_goal(goal);
                self.prove(&goal);
            }
            for o in &opaque.demands.outlives {
                let shorter = self.lives.of_parameter(o.shorter, &given.lifetimes);
                match &o.longer {
                    Longer::Lifetime(l) => {
                        let longer = self.lives.of_parameter(*l, &given.lifetimes);
                        self.lives.outlives(longer, shorter);
                    }
                    Longer::Type(t) => {
                        let live = self.instance(t, &args, &given);
                        let live = self.revealed(live);
                        self.type_outlives(&live, shorter);
                    }
                }
            }
            self.check_all_hidden(i, &of, &live);
        }
    }

    /// Demands that the lifetimes `captured`, which are all that the function has if `tells_all`,
    /// tell those of the type `live`, for which the `impl Trait` type `i` stands. Two such types
    /// that capture the same are equal. So each is one of them, or what they have in common.
    pub(super) fn tell_hidden(
        &mut self,
        i: usize,
        live: &Live,
        (captured, tells_all): (&[Life], bool),
    ) {
        let all = self.lives.add(Origin::Hidden(i as u32));
        for &life in captured {
            self.know(life, all);
        }
        for k in 0..self.types.len() {
            self.know(self.types[k], all);
        }
        let shape = self.shape(live.ty);
        for (place, &life) in shape.positions.iter().zip(&live.lives) {
            if place.variance == Variance::Independent {
                continue;
            }
            if tells_all {
                self.lives.outlives(life, all);
                continue;
            }
            let mut common = alloc::vec![(life, all)];
            common.extend(captured.iter().map(|&c| (c, life)));
            let mut reasons = alloc::vec![common];
            let one = captured.iter().map(|&c| alloc::vec![(life, c), (c, life)]);
            reasons.extend(one);
            reasons.push(alloc::vec![(life, Life::STATIC)]);
            self.lives.one_of(None, reasons);
        }
    }

    fn span_of_result(&self) -> Span {
        let decl = self
            .def
            .and_then(|d| self.cx.sema.fn_decl(self.cx.sema.def(d)));
        let ret = decl.and_then(|f| f.ret.as_ref());
        ret.map_or(Span::DUMMY, |te| te.span)
    }

    pub(super) fn revealed_goal(&mut self, goal: Known) -> Known {
        let Known { pred, lives } = goal;
        let mut rest = Rest(&lives);
        let mut out = Vec::with_capacity(lives.len());
        let mut part = |s: &mut Self, ty: Ty| {
            let own = rest.take(s.count(ty)).to_vec();
            let live = s.revealed(Live { ty, lives: own });
            out.extend(live.lives);
            live.ty
        };
        let pred = match pred {
            Pred::Proj(p, t) => {
                let p = part(self, p);
                Pred::Proj(p, part(self, t))
            }
            Pred::Fn(f) => {
                let callee = part(self, f.callee);
                let params = f.params.iter().map(|&t| part(self, t)).collect();
                let ret = part(self, f.ret);
                f.with(&self.cx.sema.tys, callee, params, ret)
            }
            Pred::Trait(t) => {
                let own = self.cx.sema.traits[t.trait_id.0 as usize]
                    .decl
                    .generics
                    .lifetimes
                    .len();
                let mut args = Vec::with_capacity(t.args.len());
                for (i, a) in t.args.iter().enumerate() {
                    args.push(match a {
                        Arg::Ty(ty) => {
                            let live = Live {
                                ty: *ty,
                                lives: rest.take(self.count(*ty)).to_vec(),
                            };
                            let live = self.revealed(live);
                            out.extend(live.lives);
                            Arg::Ty(live.ty)
                        }
                        other => *other,
                    });
                    if i == 0 {
                        out.extend_from_slice(rest.take(own));
                    }
                }
                Pred::Trait(TraitRef {
                    trait_id: t.trait_id,
                    args: args.into(),
                })
            }
        };
        Known { pred, lives: out }
    }
}
