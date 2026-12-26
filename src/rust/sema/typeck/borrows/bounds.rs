//! What bounds demand of the lifetimes in the types for which they have to hold.
//!
//! No lifetime decides which impl or which bound in scope makes a bound hold. So the solver
//! finds that for the types without lifetimes, and what it means for the lifetimes follows here.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::declared::ImplId;
use super::super::defs::{DefId, Res};
use super::super::lifetimes::{Demands, Longer, Lt, LtPred, LtTy};
use super::super::positions::{Shape, Variance};
use super::super::select::{Answer, Selection};
use super::super::ty::*;
use super::Borrows;
use super::lives::{Life, Live};
use super::normal::Rest;
use crate::rust::ast::Family;

/// A bound in scope, with its lifetimes. Those that it binds are in its own binder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Known {
    pub pred: Pred,
    pub lives: Vec<Life>,
}

/// The lifetimes with which a declaration is used: its own parameters, and those in its
/// arguments.
#[derive(Debug, Clone, Default)]
pub(super) struct Given {
    pub lifetimes: Vec<Life>,
    pub args: Vec<Vec<Life>>,
}

/// The parameters and the result of a call.
#[derive(Debug, Clone)]
pub(super) struct Signature {
    pub params: Vec<Live>,
    pub ret: Live,
}

const MAX_DEPTH: usize = 64;

impl Borrows<'_, '_> {
    pub(super) fn shape(&mut self, ty: Ty) -> Rc<Shape> {
        let shape = self.cx.sema.shape(ty);
        shape.unwrap_or_else(|e| {
            self.failed(e);
            Rc::default()
        })
    }

    pub(super) fn count(&mut self, ty: Ty) -> usize {
        self.shape(ty).positions.len()
    }

    /// The parts of `lives` that belong to each of `args`.
    pub(super) fn split(&mut self, args: &[Arg], lives: &[Life]) -> Vec<Vec<Life>> {
        let mut at = 0;
        let mut out = Vec::with_capacity(args.len());
        for arg in args {
            let count = arg.ty().map_or(0, |t| self.count(t));
            out.push(lives[at..at + count].to_vec());
            at += count;
        }
        out
    }

    /// Lifetimes that the check finds for the parameters of a declaration.
    pub(super) fn open_given(&mut self, lifetimes: usize, args: &[Arg]) -> Given {
        let lifetimes = self.lives.open_list(lifetimes);
        let mut open = |a: &Arg| {
            let count = a.ty().map_or(0, |t| self.count(t));
            self.lives.open_list(count)
        };
        let args = args.iter().map(&mut open).collect();
        Given { lifetimes, args }
    }

    /// The lifetimes `lts` of a declaration with the shape `shape`, for the arguments `given`.
    fn filled(&mut self, shape: &Shape, lts: &[Lt], given: &Given) -> Vec<Life> {
        let lives = &mut self.lives;
        shape.fill(lts, &given.lifetimes, &given.args, |lt| lives.declared(lt))
    }

    /// The type `t` of a declaration for the arguments `args`.
    pub(super) fn instance(&mut self, t: &LtTy, args: &[Arg], given: &Given) -> Live {
        let shape = self.shape(t.ty);
        let lives = self.filled(&shape, &t.lts, given);
        let ty = self.cx.sema.tys.subst(t.ty, args);
        self.normalized(Live { ty, lives })
    }

    /// Demands the bounds of a declaration for the arguments `args`.
    pub(super) fn demand(&mut self, demands: &Demands, args: &[Arg], given: &Given) {
        for p in &demands.preds {
            if self.is_trivial(&p.pred) {
                continue;
            }
            let goal = self.goal(p, args, given);
            self.prove(&goal);
        }
        for o in &demands.outlives {
            // It is in the binder of a bound as well.
            let of = |s: &mut Self, lt: Lt| match lt {
                Lt::Param(i) => given.lifetimes[i as usize],
                other => s.lives.declared(other),
            };
            let shorter = of(self, o.shorter);
            match &o.longer {
                Longer::Lifetime(l) => {
                    let longer = of(self, *l);
                    self.outlives(longer, shorter);
                }
                Longer::Type(t) => {
                    let live = self.instance(t, args, given);
                    self.type_outlives(&live, shorter);
                }
            }
        }
    }

    /// Whether no impl makes the bound depend on lifetimes.
    fn is_trivial(&self, pred: &Pred) -> bool {
        let lang = &self.cx.lang;
        matches!(pred, Pred::Trait(t)
            if Some(t.trait_id) == lang.sized || lang.always.contains(&t.trait_id))
    }

    fn outlives(&mut self, longer: Life, shorter: Life) {
        // What holds for all lifetimes of a binder says nothing about those outside.
        if !longer.is_bound() && !shorter.is_bound() {
            self.lives.outlives(longer, shorter);
        }
    }

    /// All lifetimes in the type outlive `shorter` (Reference, `bound.lifetime.outlive-type`).
    pub(super) fn type_outlives(&mut self, live: &Live, shorter: Life) {
        let shape = self.shape(live.ty);
        for &l in &live.lives {
            self.outlives(l, shorter);
        }
        for h in &shape.holes {
            let longer = self.of_type(h.param);
            self.outlives(longer, shorter);
        }
    }

    pub(super) fn goal(&mut self, p: &LtPred, args: &[Arg], given: &Given) -> Known {
        let shape = self.shape_of(&p.pred);
        let lives = self.filled(&shape, &p.lts, given);
        let pred = p.pred.subst(&mut self.cx.sema.tys, args);
        self.normalized_goal(Known { pred, lives })
    }

    pub(super) fn shape_of(&mut self, pred: &Pred) -> Rc<Shape> {
        let shape = self.cx.sema.shape_of_pred(pred);
        shape.unwrap_or_else(|e| {
            self.failed(e);
            Rc::default()
        })
    }

    /// Demands what makes the bound hold.
    pub(super) fn prove(&mut self, goal: &Known) {
        if self.open_goals.len() >= MAX_DEPTH || self.open_goals.contains(goal) {
            return;
        }
        // Without lifetimes, the bound holds as the type check has found.
        if goal.lives.is_empty() && !goal.pred.has(&self.cx.sema.tys, HAS_PARAM) {
            return;
        }
        self.open_goals.push(goal.clone());
        let shape = self.shape_of(&goal.pred);
        self.lives.enter();
        let lives = self.lives.release(&shape, &goal.lives, 0, |s, _| s.any());
        match &goal.pred {
            Pred::Trait(tr) => self.prove_trait(tr, &lives),
            Pred::Proj(p, t) => {
                let (of_proj, of_type) = lives.split_at(self.count(*p));
                let lives = of_proj.to_vec();
                let found = self.normalized(Live { ty: *p, lives });
                if found.ty == *t {
                    self.equate(*t, &found.lives, of_type);
                }
            }
            Pred::Fn(f) => self.prove_call(f, &lives),
        }
        self.lives.leave();
        self.open_goals.pop();
    }

    /// Demands that two types are equal which are equal without lifetimes.
    pub(super) fn equate(&mut self, ty: Ty, a: &[Life], b: &[Life]) {
        let shape = self.shape(ty);
        self.equate_all(&shape, a, b);
    }

    fn equate_all(&mut self, shape: &Shape, a: &[Life], b: &[Life]) {
        if a != b {
            let shape = shape.in_place(Variance::Invariant);
            self.lives.flow(&shape, a, b);
        }
    }

    /// Demands what follows from the use of a value of the type `ty` where the same type with
    /// other lifetimes is expected.
    pub(super) fn flow(&mut self, ty: Ty, from: &[Life], to: &[Life]) {
        if from != to {
            let shape = self.shape(ty);
            self.lives.flow(&shape, from, to);
        }
    }

    fn prove_trait(&mut self, tr: &TraitRef, lives: &[Life]) {
        let selection = self.cx.probe(|cx| match cx.select(tr, 0) {
            Answer::Yes(s) => Some(s),
            _ => None,
        });
        match selection {
            Some(Selection::Bound(b)) => self.prove_by_bound((tr, lives), &b),
            Some(Selection::Impl(idx)) => {
                if let Some((args, given)) = self.by_impl(idx, tr, lives) {
                    let of = self.cx.sema.impl_lifetimes(ImplId::Trait(idx));
                    let Some(of) = self.ok(of) else {
                        return;
                    };
                    self.demand(&of.demands, &args, &given);
                }
            }
            Some(Selection::Builtin(nested)) => self.prove_parts(tr, lives, &nested),
            None => {}
        }
    }

    /// The bounds that the solver finds for the parts of a type, such as the elements of a tuple.
    fn prove_parts(&mut self, tr: &TraitRef, lives: &[Life], nested: &[Pred]) {
        let ty = tr.self_ty();
        for p in nested {
            let Pred::Trait(n) = p else {
                continue;
            };
            let of = match n.self_ty() == ty {
                // The supertraits of an alias, or a function item as its pointer type.
                true => Some(lives.to_vec()),
                false => self.part(ty, lives, n.self_ty()),
            };
            if let Some(lives) = of.filter(|l| Ok(l.len()) == self.positions_of(p)) {
                let pred = p.clone();
                self.prove(&Known { pred, lives });
            }
        }
    }

    fn positions_of(&mut self, pred: &Pred) -> Res<usize> {
        Ok(self.cx.sema.shape_of_pred(pred)?.positions.len())
    }

    /// The lifetimes of the part `part` of the tuple or array type `ty`.
    fn part(&mut self, ty: Ty, lives: &[Life], part: Ty) -> Option<Vec<Life>> {
        let parts = match self.cx.kind(ty) {
            TyKind::Tuple(ts) => ts.to_vec(),
            TyKind::Array(t, _) => alloc::vec![t],
            _ => return None,
        };
        let mut at = 0;
        for t in parts {
            let count = self.count(t);
            if t == part {
                return Some(lives[at..at + count].to_vec());
            }
            at += count;
        }
        None
    }

    /// The arguments with which the impl `idx` is for `tr`, and their lifetimes.
    pub(super) fn by_impl(
        &mut self,
        idx: usize,
        tr: &TraitRef,
        lives: &[Life],
    ) -> Option<(Vec<Arg>, Given)> {
        let args = self.cx.probe(|cx| {
            let args = cx.match_impl(idx, tr)?;
            for p in cx.impl_bounds(idx, &args) {
                cx.require(p, 0);
            }
            let _ = cx.solve();
            Some(cx.infer.resolve_args(&mut cx.sema.tys, &args))
        })?;
        let of = self.cx.sema.impl_lifetimes(ImplId::Trait(idx));
        let of = self.ok(of)?;
        let info = self.cx.sema.trait_impl(idx).ok()?;
        let header = info.trait_ref.clone()?;
        let given = self.bind((&header, &of.of_trait), &args, (tr, lives), of.params.len());
        // Bounds can determine the arguments that the header does not.
        Some((args, given))
    }

    /// The lifetimes for which a header of an impl is `tr` with the lifetimes `lives`.
    fn bind(
        &mut self,
        (header, lts): (&TraitRef, &[Lt]),
        args: &[Arg],
        (tr, lives): (&TraitRef, &[Life]),
        params: usize,
    ) -> Given {
        let shape = self.shape_of(&Pred::Trait(header.clone()));
        if self.cx.sema.tys.args_have(&header.args, HAS_PROJ) {
            // The projections have other positions than the types that they are.
            let given = self.open_given(params, args);
            let own = self.filled(&shape, lts, &given);
            let pred = Pred::Trait(TraitRef {
                trait_id: header.trait_id,
                args: self.cx.sema.tys.subst_args(&header.args, args),
            });
            let own = self.normalized_goal(Known { pred, lives: own });
            let of_goal = self.shape_of(&Pred::Trait(tr.clone()));
            if own.lives.len() == lives.len() {
                self.equate_all(&of_goal, &own.lives, lives);
            }
            return given;
        }
        let mut lifetimes: Vec<Option<Life>> = alloc::vec![None; params];
        let mut found: Vec<Option<Vec<Life>>> = alloc::vec![None; args.len()];
        let (mut at, mut next) = (0, 0);
        for i in 0..=lts.len() {
            while let Some(h) = shape.holes.get(next).filter(|h| h.at as usize == i) {
                next += 1;
                let of = args[h.param as usize].ty();
                let count = of.map_or(0, |t| self.count(t));
                let part = &lives[at..at + count];
                let part: Vec<Life> = part.iter().map(|l| l.outside(h.place.depth)).collect();
                at += count;
                match (&found[h.param as usize], of) {
                    (Some(known), Some(t)) => {
                        let known = known.clone();
                        self.equate(t, &known, &part);
                    }
                    _ => found[h.param as usize] = Some(part),
                }
            }
            let Some(lt) = lts.get(i) else {
                break;
            };
            let life = lives[at].outside(shape.positions[i].depth);
            at += 1;
            match lt {
                Lt::Static => self.lives.equal(life, Life::STATIC),
                Lt::Param(p) => match lifetimes[*p as usize] {
                    Some(known) => self.lives.equal(known, life),
                    None => lifetimes[*p as usize] = Some(life),
                },
                Lt::Bound { .. } | Lt::Open | Lt::Error => {}
            }
        }
        let lifetimes = lifetimes.into_iter();
        let lifetimes = lifetimes
            .map(|l| l.unwrap_or_else(|| self.lives.open()))
            .collect();
        let args = found.into_iter().zip(args).map(|(known, arg)| {
            let count = arg.ty().map_or(0, |t| self.count(t));
            known.unwrap_or_else(|| self.lives.open_list(count))
        });
        Given {
            args: args.collect(),
            lifetimes,
        }
    }

    /// The bounds in scope and those that the type itself has.
    pub(super) fn known_of(&mut self, live: &Live) -> Vec<Known> {
        let mut out: Vec<Known> = self.env.iter().cloned().collect();
        out.extend(self.own_bounds(live));
        out
    }

    /// The goal is the bound `b` in scope or of the type itself.
    fn prove_by_bound(&mut self, (tr, lives): (&TraitRef, &[Life]), b: &TraitRef) {
        let count = self.count(tr.self_ty());
        let of = Live {
            ty: tr.self_ty(),
            lives: lives[..count].to_vec(),
        };
        let known = self.known_of(&of).into_iter();
        let fits = |k: &Known| {
            matches!(&k.pred, Pred::Trait(t)
                if t.trait_id == b.trait_id && (t.args == b.args || t.args == tr.args))
        };
        let fitting: Vec<Known> = known.filter(fits).collect();
        // Of several that differ only in lifetimes, one with those of the goal is it.
        let exact = fitting.iter().position(|k| k.lives == lives);
        let Some(found) = fitting.get(exact.unwrap_or(0)) else {
            return;
        };
        let shape = self.shape_of(&found.pred);
        let own = self.lives.release(&shape, &found.lives, 0, |s, _| s.open());
        if own.len() == lives.len() {
            self.equate_all(&shape, &own, lives);
        }
    }

    /// Demands that the callee can be called as the bound says.
    fn prove_call(&mut self, f: &FnPred, lives: &[Life]) {
        let count = self.count(f.callee);
        let callee = Live {
            ty: f.callee,
            lives: lives[..count].to_vec(),
        };
        let Some(sig) = self.signature(&callee, f.family, Some(&f.params)) else {
            return;
        };
        let mut at = count;
        for (&ty, param) in f.params.iter().zip(&sig.params) {
            let count = self.count(ty);
            if param.ty == ty {
                self.flow(ty, &lives[at..at + count], &param.lives);
            }
            at += count;
        }
        if sig.ret.ty == f.ret {
            self.flow(f.ret, &sig.ret.lives, &lives[at..]);
        }
    }

    /// How a value of the type is called, for lifetimes that the check finds.
    pub(super) fn signature(
        &mut self,
        callee: &Live,
        family: Family,
        params: Option<&[Ty]>,
    ) -> Option<Signature> {
        match self.cx.kind(callee.ty) {
            TyKind::FnDef(def, args) => {
                let of_args = self.split(&args, &callee.lives);
                self.function(def, &args, of_args)
            }
            TyKind::FnPtr(f) => {
                let shape = self.shape(callee.ty);
                Some(self.released(&shape, &callee.lives, 1, 0, &f.params, f.ret))
            }
            TyKind::Closure(id, _) => self.closure_signature(id, callee, family),
            TyKind::Ref(_, t) => {
                let lives = callee.lives[1..].to_vec();
                self.signature(&Live { ty: t, lives }, family, params)
            }
            TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.cx.lang.boxed => {
                let ty = args[0].ty()?;
                let lives = callee.lives.clone();
                self.signature(&Live { ty, lives }, family, params)
            }
            _ => {
                let known = self.known_of(callee).into_iter().find(|k| {
                    matches!(&k.pred, Pred::Fn(f) if f.family == family
                        && f.callee == callee.ty && params.is_none_or(|p| f.params == p))
                });
                let known = known?;
                let Pred::Fn(f) = &known.pred else {
                    return None;
                };
                let shape = self.shape_of(&known.pred);
                let first = self.count(f.callee);
                Some(self.released(&shape, &known.lives, 0, first, &f.params, f.ret))
            }
        }
    }

    /// The signature whose lifetimes begin at `first`, with open ones for those that it binds.
    /// `inside` is that of [`Lives::release`].
    #[allow(clippy::too_many_arguments)]
    fn released(
        &mut self,
        shape: &Shape,
        lives: &[Life],
        inside: u32,
        first: usize,
        params: &[Ty],
        ret: Ty,
    ) -> Signature {
        let lives = self.lives.release(shape, lives, inside, |s, _| s.open());
        let mut at = first;
        let mut part = |s: &mut Self, ty: Ty| {
            let count = s.count(ty);
            at += count;
            Live {
                ty,
                lives: lives[at - count..at].to_vec(),
            }
        };
        let params = params.iter().map(|&t| part(self, t)).collect();
        let ret = part(self, ret);
        Signature { params, ret }
    }

    /// The signature of the function `def`, for lifetimes of its own that the check finds. Its
    /// bounds are demanded.
    pub(super) fn function(
        &mut self,
        def: DefId,
        args: &[Arg],
        of_args: Vec<Vec<Life>>,
    ) -> Option<Signature> {
        let of = self.cx.sema.def_lifetimes(def);
        let of = self.ok(of)?;
        let given = Given {
            lifetimes: self.lives.open_list(of.params.len()),
            args: of_args,
        };
        Some(self.call(def, args, &given))
    }

    /// The signature of the function `def` for `given`. Its bounds are demanded.
    pub(super) fn call(&mut self, def: DefId, args: &[Arg], given: &Given) -> Signature {
        let nothing = Signature {
            params: Vec::new(),
            ret: Live {
                ty: self.cx.sema.tys.unit,
                lives: Vec::new(),
            },
        };
        let of = self.cx.sema.def_lifetimes(def);
        let Some(of) = self.ok(of) else {
            return nothing;
        };
        self.demand(&of.demands, args, given);
        Signature {
            params: of
                .inputs
                .iter()
                .map(|t| self.instance(t, args, given))
                .collect(),
            ret: self.instance(&of.output, args, given),
        }
    }

    /// The normal form of `ty`, whose lifetimes are the next ones of `rest`. `out` gets its own.
    fn normalized_part(&mut self, ty: Ty, rest: &mut Rest<'_>, out: &mut Vec<Life>) -> Ty {
        let lives = rest.take(self.count(ty)).to_vec();
        let normal = self.normalized(Live { ty, lives });
        out.extend_from_slice(&normal.lives);
        normal.ty
    }

    pub(super) fn normalized_goal(&mut self, goal: Known) -> Known {
        if !goal.pred.has(&self.cx.sema.tys, HAS_PROJ) {
            return goal;
        }
        let Known { pred, lives } = goal;
        let mut rest = Rest(&lives);
        let mut out = Vec::with_capacity(lives.len());
        let pred = match &pred {
            Pred::Trait(tr) => {
                let decl = &self.cx.sema.traits[tr.trait_id.0 as usize].decl;
                let own = decl.generics.lifetimes.len();
                let mut args = Vec::with_capacity(tr.args.len());
                for (i, a) in tr.args.iter().enumerate() {
                    args.push(match a {
                        Arg::Ty(t) => Arg::Ty(self.normalized_part(*t, &mut rest, &mut out)),
                        other => *other,
                    });
                    if i == 0 {
                        out.extend_from_slice(rest.take(own));
                    }
                }
                Pred::Trait(TraitRef {
                    trait_id: tr.trait_id,
                    args: args.into(),
                })
            }
            Pred::Proj(p, t) => {
                out.extend_from_slice(rest.take(self.count(*p)));
                Pred::Proj(*p, self.normalized_part(*t, &mut rest, &mut out))
            }
            Pred::Fn(f) => {
                let mut part = |t: Ty| self.normalized_part(t, &mut rest, &mut out);
                let callee = part(f.callee);
                let params = f.params.iter().map(|&t| part(t)).collect();
                FnPred {
                    family: f.family,
                    kind: f.kind,
                    callee,
                    params,
                    ret: part(f.ret),
                }
                .into_pred()
            }
        };
        Known { pred, lives: out }
    }
}
