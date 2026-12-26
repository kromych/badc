//! The types that the `impl Trait` types of a function stand for in its own body. Outside, such
//! a type is known by the lifetimes that it captures, so what it stands for can have only these.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::body::RevealOpaque;
use super::super::lifetimes::{Longer, Lt};
use super::super::ty::*;
use super::Borrows;
use super::bounds::Known;
use super::lives::{Life, Live, Origin};
use crate::rust::span::Span;

impl Borrows<'_, '_> {
    /// `ty` with the `impl Trait` types of the function replaced by what they stand for.
    fn revealed_ty(&mut self, ty: Ty) -> Ty {
        match self.def {
            Some(def) if !self.hidden.is_empty() && self.cx.sema.tys.has(ty, HAS_OPAQUE) => {
                let mut f = RevealOpaque::new(def, self.out.opaques.clone());
                let ty = self.cx.sema.tys.fold(ty, &mut f);
                self.cx.normalize(ty)
            }
            _ => ty,
        }
    }

    pub(super) fn revealed(&mut self, live: Live) -> Live {
        let to = self.revealed_ty(live.ty);
        if to == live.ty {
            return live;
        }
        let lives = self.lives_after(live.ty, &live.lives, to);
        Live { ty: to, lives }
    }

    /// The lifetimes in what the type `index` of the function stands for.
    pub(super) fn hidden_lives(&mut self, index: u32) -> Vec<Life> {
        if let Some(known) = &self.hidden[index as usize] {
            return known.clone();
        }
        let shape = self.shape(self.out.opaques[index as usize]);
        let lives = self.lives.open_list(&shape);
        self.hidden[index as usize] = Some(lives.clone());
        lives
    }

    /// Demands what the declaration says about these types.
    pub(super) fn check_hidden(&mut self) {
        let Some(of) = self.declared.clone() else {
            return;
        };
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        self.lives.cause = super::lives::Cause::always(self.span_of_result());
        for i in 0..self.hidden.len() {
            let (Some(lives), Some(opaque)) = (self.hidden[i].clone(), of.opaques.get(i)) else {
                continue;
            };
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
        let mut rest = super::normal::Rest(&lives);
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
