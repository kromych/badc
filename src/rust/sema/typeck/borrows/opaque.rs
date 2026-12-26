//! The types that the `impl Trait` types of a function stand for in its own body. Outside, such
//! a type is known by the lifetimes that it captures, so what it stands for can have only these.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::body::RevealOpaque;
use super::super::lifetimes::{Longer, Lt};
use super::super::positions::Part;
use super::super::ty::*;
use super::Borrows;
use super::bounds::Known;
use super::lives::{Life, Live, Origin};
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
            let (ty, lives) = (self.out.opaques[i as usize], self.hidden_lives(i));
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
                (Part::Type(from, _), Part::Type(to, _)) => {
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

    /// The lifetimes in what the type `index` of the function stands for.
    pub(super) fn hidden_lives(&self, index: u32) -> Vec<Life> {
        self.hidden[index as usize].clone()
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
            let lives = self.hidden[i].clone();
            let all = self.lives.add(Origin::Hidden(i as u32));
            for (k, &life) in given.lifetimes.iter().enumerate() {
                let is_it = |l: &Lt| *l == Lt::Param(k as u32);
                if opaque.captures.as_ref().is_none_or(|c| c.iter().any(is_it)) {
                    self.know(life, all);
                }
            }
            for k in 0..self.types.len() {
                self.know(self.types[k], all);
            }
            for life in lives {
                self.lives.outlives(life, all);
            }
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
        }
    }

    fn span_of_result(&self) -> Span {
        let decl = self
            .def
            .and_then(|d| self.cx.sema.fn_decl(self.cx.sema.def(d)));
        let ret = decl.and_then(|f| f.ret.as_ref());
        ret.map_or(Span::DUMMY, |te| te.span)
    }

    fn revealed_goal(&mut self, goal: Known) -> Known {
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
                FnPred {
                    family: f.family,
                    kind: f.kind,
                    callee,
                    params,
                    ret: part(self, f.ret),
                }
                .into_pred()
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
