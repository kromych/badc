//! What bounds demand of the lifetimes in the types for which they have to hold.
//!
//! No lifetime decides which impl or which bound in scope makes a bound hold. So the solver
//! finds that for the types without lifetimes, and what it means for the lifetimes follows here.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::super::TraitId;
use super::super::declared::ImplId;
use super::super::defs::{DefId, Res};
use super::super::implied::{Longest, Relation};
use super::super::lifetimes::{Demands, Longer, Lt, LtPred, LtTy, Outlives};
use super::super::positions::{Shape, Variance};
use super::super::select::{Answer, Selection, is_async_call};
use super::super::ty::*;
use super::Borrows;
use super::choose::Reason;
use super::closures::{Asks, CalledBy};
use super::items::Header;
use super::lives::{Binder, Life, Live, Lives, Opened, Origin, Why};
use super::normal::Rest;
use crate::hash::HashMap;
use crate::rust::ast::{Family, FnKind};

/// A bound with its lifetimes. Those that it binds are in its own binder.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Known {
    pub pred: Pred,
    pub lives: Vec<Life>,
}

/// `longer` has to outlive `shorter`. Both can be of the binder of a bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Need {
    longer: Longest<Life>,
    shorter: Life,
}

impl Need {
    /// What makes two lifetimes the same.
    pub fn equal(a: Life, b: Life) -> [Self; 2] {
        [(a, b), (b, a)].map(|(longer, shorter)| Self {
            longer: Longest::Lifetime(longer),
            shorter,
        })
    }
}

/// A bound that holds. One for the lifetimes of a binder is one for those with which its types
/// are well-formed. `needs` tells which ones these are, and whoever uses the bound for certain
/// lifetimes has to see to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Fact {
    pub bound: Known,
    pub needs: Rc<Needs>,
}

/// What has to hold where a bound is used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Needs {
    pub outlives: Vec<Need>,
    /// The types that an object type states for associated types. They have to be some that the
    /// trait allows.
    pub stated: Vec<Known>,
}

impl Needs {
    pub fn is_empty(&self) -> bool {
        self.outlives.is_empty() && self.stated.is_empty()
    }
}

/// The lifetimes with which a declaration is used: its own parameters, and those in its
/// arguments.
#[derive(Debug, Clone, Default)]
pub(in super::super) struct Given {
    pub lifetimes: Vec<Life>,
    pub args: Vec<Vec<Life>>,
}

impl Given {
    /// The lifetimes of a type that depends on all of them.
    pub fn all(&self) -> impl Iterator<Item = Life> {
        let args = self.args.iter().flatten();
        self.lifetimes.iter().chain(args).copied()
    }
}

/// The parameters and the result of a call.
#[derive(Debug, Clone)]
pub(super) struct Signature {
    pub params: Vec<Live>,
    pub gives: Gives,
}

/// The result of a call.
#[derive(Debug, Clone)]
pub(in super::super) enum Gives {
    Is(Live),
    /// That of a function, whose bounds are not demanded yet: the arguments have to tell first
    /// what the binders in the types have.
    Of {
        def: DefId,
        args: Args,
        given: Given,
    },
}

/// The bounds of which it is not known yet whether they hold for all lifetimes. One that needs
/// itself does, unless something else is against it.
#[derive(Default)]
pub(super) struct OpenBounds {
    /// Those that are looked at, each with the place of the first one here that it needs.
    open: Vec<(Pred, usize)>,
    /// Those that do if the open one at this place does.
    resting: HashMap<Pred, usize>,
    /// The same ones, in the order in which they were found.
    order: Vec<Pred>,
}

impl OpenBounds {
    pub(super) fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    /// Whether the bound does if the open ones do.
    fn is_assumed(&mut self, pred: &Pred) -> bool {
        let is_open = || self.open.iter().position(|(open, _)| open == pred);
        let place = self.resting.get(pred).copied().or_else(is_open);
        place.is_some_and(|place| {
            self.need(place);
            true
        })
    }

    /// The innermost open one needs that at `place`.
    fn need(&mut self, place: usize) {
        if let Some((_, first)) = self.open.last_mut() {
            *first = place.min(*first);
        }
    }

    /// Returns what `end` has to know.
    fn begin(&mut self, pred: &Pred) -> usize {
        self.open.push((pred.clone(), self.open.len()));
        self.order.len()
    }

    /// Ends the innermost one. Returns the bounds for which the answer is known now.
    fn end(&mut self, is_free: bool, resting: usize) -> Vec<Pred> {
        let Some((pred, first)) = self.open.pop() else {
            return Vec::new();
        };
        let mut found = self.order.split_off(resting);
        if !is_free {
            // Those that rest on it have to be looked at again.
            self.resting.retain(|pred, _| !found.contains(pred));
            return Vec::from([pred]);
        }
        found.push(pred);
        if first >= self.open.len() {
            self.resting.retain(|pred, _| !found.contains(pred));
            return found;
        }
        for pred in found {
            let place = self.resting.entry(pred.clone()).or_insert(first);
            *place = first.min(*place);
            self.order.push(pred);
        }
        self.need(first);
        Vec::new()
    }
}

impl Borrows<'_, '_> {
    pub(super) fn shape(&mut self, ty: Ty) -> Rc<Shape> {
        let shape = self.cx.sema.shape(ty);
        shape.unwrap_or_else(|e| {
            self.failed(e);
            // An error in a declaration does not change how many lifetimes the type has.
            let places = self.cx.sema.places(ty);
            places.map(Rc::new).unwrap_or_default()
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
        let lifetimes = (0..lifetimes).map(|_| self.lives.open()).collect();
        let open = |a: &Arg| a.ty().map_or_else(Vec::new, |t| self.open_live(t).lives);
        let args = args.iter().map(open).collect();
        Given { lifetimes, args }
    }

    /// The lifetimes `lts` of a declaration with the shape `shape`, for the arguments `given`.
    pub(super) fn filled(
        &mut self,
        shape: &Shape,
        lts: &[Lt],
        args: &[Arg],
        given: &Given,
    ) -> Vec<Life> {
        let (lives, sema) = (&mut self.lives, &mut *self.cx.sema);
        let depths = |i: u32| sema.depths_of(args[i as usize]);
        let Given {
            lifetimes,
            args: of_args,
        } = given;
        shape.fill(lts, lifetimes, of_args, depths, |lt| lives.declared(lt))
    }

    /// The type `t` of a declaration for the arguments `args`.
    pub(super) fn instance(&mut self, t: &LtTy, args: &[Arg], given: &Given) -> Live {
        let live = self.written_instance(t, args, given);
        self.normalized(live)
    }

    /// The same with the projections that the declaration has.
    pub(super) fn written_instance(&mut self, t: &LtTy, args: &[Arg], given: &Given) -> Live {
        let shape = self.shape(t.ty);
        let lives = self.filled(&shape, &t.lts, args, given);
        let ty = self.cx.sema.tys.subst(t.ty, args);
        Live { ty, lives }
    }

    /// Demands the bounds of a declaration for the arguments `args`.
    pub(super) fn demand(&mut self, demands: &Demands, args: &[Arg], given: &Given) {
        self.demand_all((&demands.preds, &demands.outlives), args, given);
    }

    pub(super) fn demand_all(
        &mut self,
        (preds, outlives): (&[LtPred], &[Outlives]),
        args: &[Arg],
        given: &Given,
    ) {
        for p in preds {
            if self.is_trivial(&p.pred) {
                continue;
            }
            let goal = self.as_written(p, args, given);
            self.prove(&goal);
        }
        for o in outlives {
            // It is in the binder of a bound as well, and holds for all of its lifetimes.
            self.lives.enter();
            let mut binder = Binder::default();
            let mut of = |s: &mut Self, lt: Lt| {
                let life = s.lives.of_parameter(lt, &given.lifetimes);
                s.lives
                    .release_one(&mut binder, (life, 0), 0, &mut Lives::any)
            };
            let shorter = of(self, o.shorter);
            match &o.longer {
                Longer::Lifetime(l) => {
                    let longer = of(self, *l);
                    self.outlives(longer, shorter);
                }
                Longer::Type(t) => {
                    let mut live = self.instance(t, args, given);
                    let shape = self.shape(live.ty);
                    let lives = &live.lives;
                    live.lives = self
                        .lives
                        .release_for(&mut binder, &shape, lives, 0, Lives::any);
                    self.type_outlives(&live, shorter);
                }
            }
            self.lives.leave();
        }
    }

    /// Demands that the type is `Copy` for its lifetimes.
    pub(super) fn demand_copy(&mut self, live: &Live) {
        let Some(trait_id) = self.cx.lang.copy.filter(|_| !live.lives.is_empty()) else {
            return;
        };
        let pred = Pred::Trait(TraitRef {
            trait_id,
            args: Rc::new([Arg::Ty(live.ty)]),
        });
        if !self.is_free(&pred) {
            let lives = live.lives.clone();
            self.prove(&Known { pred, lives });
        }
    }

    /// Whether the bound, which holds, holds for all lifetimes in its types. That says nothing of
    /// types that bind lifetimes themselves, which are not lifetimes like the others.
    pub(super) fn is_free(&mut self, pred: &Pred) -> bool {
        if !self.shape_of(pred).binders.is_empty() {
            return false;
        }
        if let Some(known) = self.free_bounds(pred).get(pred) {
            return *known;
        }
        if self.open_bounds.is_assumed(pred) {
            return true;
        }
        let resting = self.open_bounds.begin(pred);
        let shape = self.shape_of(pred);
        let trial = self.begin_trial();
        let before = (self.lives.flows.len(), self.lives.choices.len());
        let lives = shape.positions.iter().map(|_| self.lives.open());
        let lives = lives.collect();
        let pred_for = pred.clone();
        self.prove_at(&Known {
            pred: pred_for,
            lives,
        });
        let is_free = before == (self.lives.flows.len(), self.lives.choices.len());
        self.end_trial(trial);
        for pred in self.open_bounds.end(is_free, resting) {
            self.free_bounds(&pred).insert(pred, is_free);
        }
        is_free
    }

    /// Whether bounds hold for all lifetimes: those without parameters like `pred`, or those with.
    fn free_bounds(&mut self, pred: &Pred) -> &mut HashMap<Pred, bool> {
        match pred.has(&self.cx.sema.tys, HAS_PARAM) {
            true => &mut self.free,
            false => &mut self.cx.sema.defs.free_bounds,
        }
    }

    /// Whether no impl makes the bound depend on lifetimes.
    pub(super) fn is_trivial(&self, pred: &Pred) -> bool {
        let lang = &self.cx.lang;
        matches!(pred, Pred::Trait(t)
            if Some(t.trait_id) == lang.sized || lang.always.contains(&t.trait_id))
    }

    pub(super) fn outlives(&mut self, longer: Life, shorter: Life) {
        // What holds for all lifetimes of a binder says nothing about those outside.
        if longer.is_bound() || shorter.is_bound() {
            return;
        }
        let premises = self.premises.iter();
        let premises = premises.map(|&(a, b)| alloc::vec![(longer, a), (b, shorter)]);
        let mut others: Vec<Reason> = premises.collect();
        // The types of the parameters of a closure are well-formed in its body.
        let first = self.first_life() as usize;
        let is_slot = |l: Life| {
            // Everything around a call outlives its borrow of the closure.
            l.index() >= first
                && matches!(self.lives.origins[l.index()], Origin::Slot(_))
                && !self.is_of_call(l)
        };
        if !is_slot(longer) {
            let known = self.outlived.get(&longer).into_iter().flatten();
            let known = known.filter(|l| !l.is_bound() && is_slot(**l));
            others.extend(known.map(|&b| alloc::vec![(b, shorter)]));
        }
        if others.is_empty() {
            return self.lives.outlives(longer, shorter);
        }
        // The direct one comes first: of several that are as good, it is the one to look at.
        others.insert(0, alloc::vec![(longer, shorter)]);
        self.lives.one_of(None, others);
    }

    /// Within the proof at hand the type is well-formed: whoever uses what is proven sees to
    /// that.
    fn give(&mut self, live: &Live) {
        for (longer, shorter) in self.relations_of(live) {
            self.give_part(longer, shorter);
        }
    }

    pub(super) fn give_part(&mut self, longer: Longest<Life>, shorter: Life) {
        let is_any = |s: &Self, l: Life| matches!(s.lives.origins[l.index()], Origin::Any(_));
        let own = match &longer {
            Longest::Lifetime(l) => *l,
            Longest::Param(p) => self.types[*p as usize],
            // The others end with the proof.
            Longest::Alias(..) => return self.know_part(longer, shorter),
        };
        if is_any(self, own) || is_any(self, shorter) {
            self.know(own, shorter);
        } else if !self.is_known(own, shorter) {
            self.premises.push((own, shorter));
        }
    }

    pub(super) fn goal(&mut self, p: &LtPred, args: &[Arg], given: &Given) -> Known {
        let goal = self.as_written(p, args, given);
        self.normalized_goal(goal)
    }

    /// The bound `p` of a declaration for the arguments `args`, whose types are not normalized.
    /// Those of the bounds in scope are when they are looked at: that can need other bounds.
    pub(super) fn as_written(&mut self, p: &LtPred, args: &[Arg], given: &Given) -> Known {
        let shape = self.shape_of(&p.pred);
        let lives = self.filled(&shape, &p.lts, args, given);
        let pred = p.pred.subst(&mut self.cx.sema.tys, args);
        Known { pred, lives }
    }

    pub(super) fn shape_of(&mut self, pred: &Pred) -> Rc<Shape> {
        let shape = self.cx.sema.shape_of_pred(pred);
        shape.unwrap_or_else(|e| {
            self.failed(e);
            let places = self.cx.sema.places_of_pred(pred);
            places.map(Rc::new).unwrap_or_default()
        })
    }

    /// Demands what makes the bound hold.
    pub(super) fn prove(&mut self, goal: &Known) {
        let depth = self.open_goals.len() as u32;
        if self.open_goals.contains(goal) || self.cx.is_too_deep(&goal.pred, depth) {
            return;
        }
        // Most bounds hold for all lifetimes, which has to be found only once. That is different
        // for what a body tells, and for bounds that are themselves for all lifetimes.
        let of_body = HAS_PARAM | HAS_LOCAL | HAS_OPAQUE;
        let is_closed =
            !goal.pred.has(&self.cx.sema.tys, of_body) && !goal.lives.iter().any(|l| l.is_bound());
        if is_closed && self.is_free(&goal.pred) {
            return;
        }
        self.prove_at(goal);
    }

    fn prove_at(&mut self, goal: &Known) {
        if !self.done.proven.insert((self.context(), goal.clone())) {
            return;
        }
        self.open_goals.push(goal.clone());
        self.in_binder_of(goal, |s, goal| {
            let lives = &goal.lives[..];
            match &goal.pred {
                Pred::Trait(tr) => s.prove_trait(tr, lives),
                Pred::Proj(p, t) => {
                    let (of_proj, of_type) = lives.split_at(s.count(*p));
                    let lives = of_proj.to_vec();
                    let found = s.normalized(Live { ty: *p, lives });
                    let (ty, lives) = (*t, of_type.to_vec());
                    s.relate_same(Variance::Invariant, &found, &Live { ty, lives });
                }
                // The types of a trait are invariant.
                Pred::Fn(f) => s.prove_call(f, lives, Variance::Invariant),
            }
        });
        self.open_goals.pop();
    }

    /// Runs `f` with the goal for any lifetimes in the place of those of its binder, and with
    /// normal types.
    fn in_binder_of(&mut self, goal: &Known, f: impl FnOnce(&mut Self, &Known)) {
        let shape = self.shape_of(&goal.pred);
        let outer = (self.aliases.len(), self.premises.len());
        // Without a binder, the proof is one for the lifetimes around it.
        let mut lives = goal.lives.clone();
        let has_binder = lives.iter().any(|l| l.is_bound());
        if has_binder {
            self.lives.enter();
            lives = self.lives.release(&shape, &lives, 0, Lives::any);
            self.give_goal(&goal.pred, &lives);
        }
        // What the types turn out to be says nothing about how they are written.
        let pred = goal.pred.clone();
        let goal = self.normalized_goal(Known { pred, lives });
        f(self, &goal);
        if has_binder {
            self.lives.leave();
        }
        self.aliases.truncate(outer.0);
        self.premises.truncate(outer.1);
    }

    /// A bound for all lifetimes is one for those with which its types are well-formed.
    fn give_goal(&mut self, pred: &Pred, lives: &[Life]) {
        for (i, live) in self.types_in(pred, lives).iter().enumerate() {
            let outer = self.premises.len();
            self.give(live);
            // The type that has the bound is well-formed anyway, but for those lifetimes.
            if i == 0 && !matches!(pred, Pred::Proj(..)) {
                self.premises.truncate(outer);
            }
        }
        if let Pred::Trait(tr) = pred {
            for (longer, shorter) in self.clauses_of(tr, lives) {
                self.give_part(longer, shorter);
            }
        }
    }

    /// The types in a bound with `lives`.
    pub(super) fn types_in(&mut self, pred: &Pred, lives: &[Life]) -> Vec<Live> {
        match pred {
            Pred::Trait(tr) => {
                let header = self.header_of(tr, lives);
                header.types().collect()
            }
            Pred::Proj(p, t) => self.split_types(&[*p, *t], lives),
            Pred::Fn(f) => {
                let types = [f.callee].into_iter().chain(f.params.iter().copied());
                let types: Vec<Ty> = types.chain([f.ret]).collect();
                self.split_types(&types, lives)
            }
        }
    }

    /// The bound `k`, which something states.
    pub(super) fn stated(&mut self, k: Known) -> Fact {
        let needs = Rc::new(Needs {
            outlives: self.premises_of(&k),
            ..Needs::default()
        });
        Fact { bound: k, needs }
    }

    /// What the lifetimes in the binder of a bound have to meet for its types to be well-formed
    /// and for the trait to be one for them.
    fn premises_of(&mut self, k: &Known) -> Vec<Need> {
        if !k.lives.iter().any(|l| l.is_bound()) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for live in &self.types_in(&k.pred, &k.lives) {
            let relations = self.cx.sema.relations(live.ty);
            let shape = self.shape(live.ty);
            for r in self.ok(relations).iter().flat_map(|r| r.iter()) {
                out.extend(self.need(&shape, &live.lives, r));
            }
        }
        if let Pred::Trait(tr) = &k.pred {
            for (longer, shorter) in self.clauses_of(tr, &k.lives) {
                if shorter.is_bound() || !self.is_outside(&longer) {
                    out.push(Need { longer, shorter });
                }
            }
        }
        out
    }

    /// What the type with the bound `k` has to outlive because the trait or one of its
    /// supertraits says so.
    pub(super) fn demands_on_self(&mut self, k: &Known) -> Vec<Need> {
        let Pred::Trait(tr) = &k.pred else {
            return Vec::new();
        };
        let outlived = self.cx.sema.trait_outlives(tr.trait_id);
        let outlived = self.ok(outlived).unwrap_or_default();
        if outlived.is_empty() {
            return Vec::new();
        }
        let header = self.header_of(tr, &k.lives);
        let own = self.types_in(&k.pred, &k.lives).swap_remove(0);
        let parts = self.parts_that_outlive(&own);
        let mut out = Vec::new();
        for lt in outlived.iter() {
            let shorter = self.lives.of_parameter(*lt, &header.given.lifetimes);
            let needs = parts.iter().cloned();
            out.extend(needs.map(|longer| Need { longer, shorter }));
        }
        out
    }

    pub(super) fn split_types(&mut self, types: &[Ty], lives: &[Life]) -> Vec<Live> {
        let mut rest = Rest(lives);
        let live = |ty: &Ty| Live {
            ty: *ty,
            lives: rest.take(self.count(*ty)).to_vec(),
        };
        types.iter().map(live).collect()
    }

    /// The relation between two positions of a type with `lives`, if a binder around the type
    /// has one of the lifetimes, and none around the place in the type that demands it does.
    fn need(&mut self, shape: &Shape, lives: &[Life], of: &Relation<Lt>) -> Option<Need> {
        let mut has_bound = false;
        // `inner` is the number of the binders between that place and the position.
        let mut at = |lt: Lt, inner: u32| match lt {
            Lt::Param(i) => {
                let (life, depth) = (lives[i as usize], shape.positions[i as usize].depth);
                if life.is_bound_within(inner) {
                    return Some(life);
                }
                has_bound |= life.is_bound();
                let is_between = life.is_bound_within(depth);
                (!is_between).then(|| life.outside(depth - inner))
            }
            _ => Some(Life::of_relation(lt, lives)),
        };
        let shorter = at(of.shorter, 0)?;
        let longer = match &of.longer {
            Longest::Lifetime(l) => Longest::Lifetime(at(*l, 0)?),
            Longest::Param(p) => Longest::Param(*p),
            Longest::Alias(ty, lts, inside) => {
                let own = self.shape(*ty);
                let positions = own.positions.iter().zip(lts);
                let lives = positions.map(|(p, l)| at(*l, p.depth + inside));
                let lives: Option<Vec<Life>> = lives.collect();
                self.settled(Longest::Alias(*ty, lives?, *inside))
            }
        };
        has_bound.then_some(Need { longer, shorter })
    }

    /// What has to outlive what for the trait `tr` to be one for its arguments.
    fn clauses_of(&mut self, tr: &TraitRef, lives: &[Life]) -> Vec<(Longest<Life>, Life)> {
        let clauses = self.cx.sema.trait_clauses(tr.trait_id, None);
        let Some(clauses) = self.ok(clauses) else {
            return Vec::new();
        };
        let header = self.header_of(tr, lives);
        self.clauses_for(&clauses, &header)
    }

    pub(super) fn clauses_for(
        &mut self,
        clauses: &Demands,
        header: &Header,
    ) -> Vec<(Longest<Life>, Life)> {
        let mut out = Vec::new();
        for o in clauses.own().1 {
            let lifetimes = &header.given.lifetimes;
            let shorter = self.lives.of_parameter(o.shorter, lifetimes);
            match &o.longer {
                Longer::Lifetime(l) => {
                    let longer = self.lives.of_parameter(*l, lifetimes);
                    out.push((Longest::Lifetime(longer), shorter));
                }
                Longer::Type(t) => {
                    let live = self.written_instance(t, &header.args, &header.given);
                    let parts = self.parts_that_outlive(&live).into_iter();
                    out.extend(parts.map(|longer| (longer, shorter)));
                }
            }
        }
        out
    }

    fn released_need(
        &mut self,
        binder: &mut Binder,
        need: &Need,
        mut f: impl FnMut(&mut Lives) -> Life,
    ) -> Need {
        let shorter = (need.shorter, 0);
        let shorter = self.lives.release_one(binder, shorter, 0, &mut f);
        let longer = match &need.longer {
            Longest::Lifetime(l) => {
                Longest::Lifetime(self.lives.release_one(binder, (*l, 0), 0, &mut f))
            }
            Longest::Param(p) => Longest::Param(*p),
            Longest::Alias(ty, of, inside) => {
                let shape = self.shape(*ty);
                let positions = shape.positions.iter().zip(of);
                let positions = positions.map(|(p, l)| (*l, p.depth + inside));
                let of = positions.map(|at| self.lives.release_one(binder, at, 0, &mut f));
                let of = of.collect();
                self.settled(Longest::Alias(*ty, of, *inside))
            }
        };
        Need { longer, shorter }
    }

    /// The lifetimes of the bound for some of its binder: those with which its first positions
    /// have the lifetimes `first`. The check finds the others.
    pub(super) fn use_fact(&mut self, fact: &Fact, first: &[Life]) -> Vec<Life> {
        let shape = self.shape_of(&fact.bound.pred);
        let mut binder = Binder::default();
        let lives = &fact.bound.lives;
        for ((p, own), life) in shape.positions.iter().zip(lives).zip(first) {
            // Nothing outside of a binder is one of its lifetimes.
            let is_inner = life.in_binder().is_some_and(|(depth, _)| depth < p.depth);
            if let Some((depth, index)) = own.in_binder()
                && depth == p.depth
                && !is_inner
            {
                binder.tell(index, life.outside(p.depth));
            }
        }
        let lives = self
            .lives
            .release_for(&mut binder, &shape, lives, 0, Lives::open);
        for need in &fact.needs.outlives {
            let Need { longer, shorter } = self.released_need(&mut binder, need, Lives::open);
            self.part_outlives(longer, shorter);
        }
        for Known { pred, lives } in &fact.needs.stated {
            let shape = self.shape_of(pred);
            let lives = self
                .lives
                .release_for(&mut binder, &shape, lives, 0, Lives::open);
            let pred = pred.clone();
            self.demand_stated(Known { pred, lives });
        }
        lives
    }

    /// Demands what has to hold for an object type because it has the bound `stated` without an
    /// impl that has shown it.
    fn demand_stated(&mut self, stated: Known) {
        // To find the type itself takes the same statement again.
        if self.open_stated.contains(&stated)
            || !self.done.stated.insert((self.context(), stated.clone()))
        {
            return;
        }
        self.open_stated.push(stated.clone());
        match &stated.pred {
            Pred::Trait(tr) => self.demand_clauses_about_types(tr, &stated.lives),
            Pred::Proj(p, ty) => self.demand_of_stated_type(*p, *ty, &stated.lives),
            Pred::Fn(_) => {}
        }
        self.open_stated.pop();
    }

    /// Demands the bounds of the associated type `p` for which an object type states the type
    /// `ty`, and that the impls that are for the object type as well give it the same type.
    fn demand_of_stated_type(&mut self, p: Ty, ty: Ty, lives: &[Life]) {
        let TyKind::Proj(tid, name, args) = self.cx.kind(p) else {
            return;
        };
        let of = self.cx.sema.assoc_lifetimes(tid, name);
        let clauses = self.cx.sema.assoc_clauses(tid, name);
        let (Some(of), Some(clauses)) = (self.ok(of), self.ok(clauses)) else {
            return;
        };
        let (of_proj, of_type) = lives.split_at(self.count(p));
        let given = self.given_to_projection(tid, &args, of_proj);
        self.demand(&of.demands, &args, &given);
        self.demand(&clauses, &args, &given);
        let count = self.cx.sema.trait_info(tid);
        let count = count.map_or(0, |info| info.generics.params.len());
        let tr = TraitRef {
            trait_id: tid,
            args: args[..count].into(),
        };
        for idx in self.cx.impls_beside_object(&tr, 0) {
            if let Some(found) = self.type_by_impl(idx, (tid, name, &args), of_proj) {
                let found = self.normalized(found);
                if found.ty == ty {
                    self.equate(ty, &found.lives, of_type);
                }
            }
        }
    }

    /// The bounds of the trait, and its demands on lifetimes, that are not about `Self` but about
    /// its associated types.
    fn clauses_about_types(&mut self, id: TraitId) -> Option<(Vec<LtPred>, Vec<Outlives>)> {
        let all = self.cx.sema.trait_lifetimes(id);
        let all = self.ok(all)?;
        let is_self = |ty: Ty| matches!(self.cx.kind(ty), TyKind::Param(0, _));
        let preds = all.demands.preds.iter().filter(|p| {
            matches!(p.pred, Pred::Trait(_)) && !is_self(p.pred.self_ty(&self.cx.sema.tys))
        });
        let outlives = all.demands.outlives.iter().filter(|o| match &o.longer {
            Longer::Type(t) => !is_self(t.ty),
            Longer::Lifetime(_) => false,
        });
        let clauses: (Vec<_>, Vec<_>) = (preds.cloned().collect(), outlives.cloned().collect());
        (!clauses.0.is_empty() || !clauses.1.is_empty()).then_some(clauses)
    }

    pub(super) fn has_clauses_about_types(&mut self, id: TraitId) -> bool {
        self.clauses_about_types(id).is_some()
    }

    /// Demands these for `tr`, whose lifetimes are `lives`.
    fn demand_clauses_about_types(&mut self, tr: &TraitRef, lives: &[Life]) {
        if let Some((preds, outlives)) = self.clauses_about_types(tr.trait_id) {
            let given = self.given_to_projection(tr.trait_id, &tr.args, lives);
            self.demand_all((&preds, &outlives), &tr.args, &given);
        }
    }

    /// Demands that two types are equal which are equal without lifetimes.
    pub(super) fn equate(&mut self, ty: Ty, a: &[Life], b: &[Life]) {
        self.flow_at(Variance::Invariant, ty, a, b);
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
        self.flow_at(Variance::Covariant, ty, from, to);
    }

    /// The same for a type that is a part of another one, at a place with this variance.
    pub(super) fn flow_at(&mut self, place: Variance, ty: Ty, from: &[Life], to: &[Life]) {
        if from == to {
            return;
        }
        let shape = self.shape(ty);
        let opened = match place {
            Variance::Covariant => self.lives.flow(&shape, from, to),
            _ => self.lives.flow(&shape.in_place(place), from, to),
        };
        // What is known for all lifetimes of one side can be a reason for the other one.
        for is_open in [false, true] {
            for side in opened.iter().flatten() {
                self.relate_opened(ty, side, is_open);
            }
        }
    }

    /// Something for all lifetimes of a binder in the type is one for those with which the types
    /// inside are well-formed. For the lifetimes that the check finds, the open ones, they have to
    /// be.
    fn relate_opened(&mut self, ty: Ty, side: &Opened, is_open: bool) {
        let relations = self.cx.sema.relations(ty);
        for r in self.ok(relations).iter().flat_map(|r| r.iter()) {
            let binder = |lt: &Lt| match lt {
                Lt::Param(i) => side.binders[*i as usize],
                _ => None,
            };
            let life = |lt: &Lt| Life::of_relation(*lt, &side.lives);
            let written = |lt: &Lt| Life::of_relation(*lt, &side.written);
            // One of a binder further inside than the place that demands it does not have to.
            let is_inner = |b: &(u32, bool)| b.0 > r.depth;
            let mut inner = Vec::new();
            let (of, longer) = match &r.longer {
                Longest::Lifetime(l) if binder(l).as_ref().is_some_and(is_inner) => continue,
                Longest::Lifetime(l) => (binder(l), Longest::Lifetime(life(l))),
                Longest::Param(p) => (None, Longest::Param(*p)),
                Longest::Alias(ty, lts, inside) => {
                    let mut of = None;
                    let lives = lts.iter().map(|lt| {
                        match binder(lt) {
                            // One of a binder in the alias itself is a part of what that is.
                            Some((level, _)) if level > r.depth + inside => return written(lt),
                            Some(b) if is_inner(&b) => inner.push(life(lt)),
                            tells => of = of.max(tells),
                        }
                        life(lt)
                    });
                    let lives = lives.collect();
                    (of, self.settled(Longest::Alias(*ty, lives, *inside)))
                }
            };
            let shorter = life(&r.shorter);
            // The innermost of the others is the one that tells.
            match of.max(binder(&r.shorter)) {
                Some((_, of)) if of != is_open => {}
                Some((_, true)) => self.part_outlives_but(longer, shorter, &inner),
                Some((_, false)) if inner.is_empty() => self.know_part(longer, shorter),
                Some(_) | None => {}
            }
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
                    self.demand_relied_of_impl((idx, &args, &given), (tr, lives));
                }
            }
            Some(Selection::Builtin(_)) if self.is_trait_alias(tr.trait_id) => {
                let of = self.cx.sema.trait_lifetimes(tr.trait_id);
                let Some(of) = self.ok(of) else {
                    return;
                };
                let given = self.given_to_projection(tr.trait_id, &tr.args, lives);
                self.demand(&of.demands, &tr.args, &given);
            }
            Some(Selection::Builtin(nested)) => self.prove_parts(tr, lives, &nested),
            None => self.prove_unselected(tr, lives),
        }
    }

    /// The type check has found that the goal holds, but no impl or bound is selected for it.
    fn prove_unselected(&mut self, tr: &TraitRef, lives: &[Life]) {
        if self.cx.is_unsizing(tr) {
            let types: Vec<Live> = self.header_of(tr, lives).types().collect();
            if let [from, to] = &types[..] {
                let is_unsize = Some(tr.trait_id) == self.cx.lang.unsize;
                self.unsize_or_coerce(is_unsize, from, to);
            }
            return;
        }
        let (pred, lives) = (Pred::Trait(tr.clone()), lives.to_vec());
        let goal = self.revealed_goal(Known {
            pred: pred.clone(),
            lives,
        });
        if goal.pred != pred {
            return self.prove(&goal);
        }
        // The goal comes again when all is known, such as what a future holds.
        let is_open = self
            .cx
            .probe(|cx| matches!(cx.select(tr, 0), Answer::Maybe));
        if !is_open && !pred.has(&self.cx.sema.tys, HAS_OPAQUE) {
            self.not_found(&goal.lives);
        }
    }

    /// Nothing tells why something with `lives` holds, so nothing tells that it does for them.
    fn not_found(&mut self, lives: &[Life]) {
        if !lives.is_empty() {
            self.lives.never();
        }
    }

    /// The type `from` is `to` for the type check, and has its lifetimes at a place with this
    /// variance.
    fn relate_same(&mut self, place: Variance, from: &Live, to: &Live) {
        if from.ty == to.ty {
            return self.flow_at(place, from.ty, &from.lives, &to.lives);
        }
        if let Some((from, to)) = self.both_revealed(from, to) {
            return self.flow_at(place, from.ty, &from.lives, &to.lives);
        }
        let tys = &self.cx.sema.tys;
        if !tys.has(from.ty, HAS_OPAQUE) && !tys.has(to.ty, HAS_OPAQUE) {
            self.not_found(&[&from.lives[..], &to.lives].concat());
        }
    }

    fn is_trait_alias(&self, id: TraitId) -> bool {
        self.cx.sema.traits[id.0 as usize].decl.is_alias
    }

    /// The bounds that the solver finds for the parts of a type, such as the elements of a tuple.
    fn prove_parts(&mut self, tr: &TraitRef, lives: &[Life], nested: &[Pred]) {
        if self.is_trivial(&Pred::Trait(tr.clone())) {
            return;
        }
        let ty = tr.self_ty();
        let count = self.count(ty);
        let of = Live {
            ty,
            lives: lives[..count].to_vec(),
        };
        let values = match nested.is_empty() {
            true => Vec::new(),
            false => self.values_in(&of),
        };
        let held = self.held_in(ty);
        for p in nested {
            let n = match p {
                Pred::Trait(n) => n,
                // The trait of a call says nothing of the result.
                Pred::Fn(f) => {
                    let ret = self.open_live(f.ret);
                    let (pred, lives) = (p.clone(), [lives, &ret.lives].concat());
                    self.prove(&Known { pred, lives });
                    continue;
                }
                Pred::Proj(..) => continue,
            };
            let part = n.self_ty();
            let mut own: Vec<Vec<Life>> = match part == ty {
                // A function item as its pointer type.
                true => alloc::vec![lives.to_vec()],
                false => {
                    let own = values.iter().filter(|v| v.ty == part);
                    own.map(|v| v.lives.clone()).collect()
                }
            };
            if own.is_empty() || held.contains(&part) {
                self.prove_for_all(p, part);
            }
            own.retain(|l| Ok(l.len()) == self.positions_of(p));
            for lives in own {
                let pred = p.clone();
                self.prove(&Known { pred, lives });
            }
        }
    }

    /// Demands the bound for a type whose lifetimes nothing tells: for all of those with which
    /// the type is well-formed.
    fn prove_for_all(&mut self, p: &Pred, ty: Ty) {
        if !p.has(&self.cx.sema.tys, HAS_LOCAL) && self.is_free(p) {
            return;
        }
        let outer = (self.aliases.len(), self.premises.len());
        self.lives.enter();
        let lives = self.lives_with(ty, |lives, _| lives.any());
        let live = Live { ty, lives };
        self.give(&live);
        let (pred, lives) = (p.clone(), live.lives);
        if Ok(lives.len()) == self.positions_of(p) {
            self.prove(&Known { pred, lives });
        }
        self.lives.leave();
        self.aliases.truncate(outer.0);
        self.premises.truncate(outer.1);
    }

    /// The types of what a value of the type consists of or points to.
    fn values_in(&mut self, of: &Live) -> Vec<Live> {
        let behind = |ty: Ty, first: usize| {
            let lives = of.lives[first..].to_vec();
            alloc::vec![Live { ty, lives }]
        };
        match self.cx.kind(of.ty) {
            TyKind::Ref(_, t) => behind(t, 1),
            TyKind::Ptr(_, t) | TyKind::Array(t, _) | TyKind::Slice(t) => behind(t, 0),
            TyKind::Tuple(ts) => self.split_types(&ts, &of.lives),
            TyKind::Adt(id, args) if Some(id) == self.cx.lang.phantom_data => {
                let types: Vec<Ty> = args.iter().filter_map(Arg::ty).collect();
                self.split_types(&types, &of.lives)
            }
            TyKind::Adt(id, args) => {
                let info = self.cx.sema.adt_info(id);
                let Some(info) = self.ok(info) else {
                    return Vec::new();
                };
                let owner = self.typed(of);
                let mut out = Vec::new();
                for (v, variant) in (0..).zip(&info.variants) {
                    for (i, field) in (0..).zip(&variant.fields) {
                        let ty = self.cx.sema.tys.subst(field.ty, &args);
                        let ty = self.normal_ty(ty);
                        let field = self.field_type(owner, v, i, ty);
                        out.push(self.live(field));
                    }
                }
                out
            }
            TyKind::Closure(id, _) | TyKind::Coroutine(id, _) => self.captured_by(id, &of.lives),
            _ => Vec::new(),
        }
    }

    /// The types of what a coroutine keeps while it waits.
    fn held_in(&mut self, ty: Ty) -> Vec<Ty> {
        let TyKind::Coroutine(id, args) = self.cx.kind(ty) else {
            return Vec::new();
        };
        let held = self.cx.sema.held_by(id);
        let held = held.iter().flat_map(|types| types.iter());
        let held: Vec<Ty> = held.map(|&t| self.cx.sema.tys.subst(t, &args)).collect();
        held.into_iter().map(|t| self.normal_ty(t)).collect()
    }

    fn positions_of(&mut self, pred: &Pred) -> Res<usize> {
        Ok(self.cx.sema.shape_of_pred(pred)?.positions.len())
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
        if self.cx.sema.tys.args_have(&args, HAS_VAR) {
            // The bounds do not tell all arguments here.
            return None;
        }
        let of = self.cx.sema.impl_lifetimes(ImplId::Trait(idx));
        let of = self.ok(of)?;
        let info = self.cx.sema.trait_impl(idx).ok()?;
        let header = info.trait_ref.clone()?;
        let (given, is_told) =
            self.bind((&header, &of.of_trait), &args, (tr, lives), of.params.len());
        if !is_told {
            // Bounds determine the arguments that the header does not.
            let preds = of.demands.preds.iter();
            let preds = preds.filter(|p| matches!(p.pred, Pred::Proj(..) | Pred::Fn(_)));
            let preds: Vec<LtPred> = preds.cloned().collect();
            self.demand_all((&preds, &[]), &args, &given);
        }
        // The impl relies on well-formed types in its header and as its arguments. To tell whether
        // they are can take the same impl.
        let header = Known {
            pred: Pred::Trait(tr.clone()),
            lives: lives.to_vec(),
        };
        if self.done.headers.insert((self.context(), header)) {
            self.demand_arguments(&args, &given);
            for ty in self.header_of(tr, lives).types() {
                self.demand_well_formed(&ty);
            }
        }
        Some((args, given))
    }

    /// Whatever has type parameters relies on well-formed types for them.
    fn demand_arguments(&mut self, args: &[Arg], given: &Given) {
        for (arg, lives) in args.iter().zip(&given.args) {
            if let Some(ty) = arg.ty()
                && (!lives.is_empty() || self.cx.sema.tys.has(ty, HAS_PARAM))
            {
                let lives = lives.clone();
                self.demand_well_formed(&Live { ty, lives });
            }
        }
    }

    /// The lifetimes for which a header of an impl is `tr` with the lifetimes `lives`, and whether
    /// that tells all of them.
    fn bind(
        &mut self,
        (header, lts): (&TraitRef, &[Lt]),
        args: &[Arg],
        (tr, lives): (&TraitRef, &[Life]),
        params: usize,
    ) -> (Given, bool) {
        let shape = self.shape_of(&Pred::Trait(header.clone()));
        if self.cx.sema.tys.args_have(&header.args, HAS_PROJ) {
            // The projections have other positions than the types that they are.
            let given = self.open_given(params, args);
            let own = self.filled(&shape, lts, args, &given);
            let pred = Pred::Trait(TraitRef {
                trait_id: header.trait_id,
                args: self.cx.sema.tys.subst_args(&header.args, args),
            });
            let own = self.normalized_goal(Known { pred, lives: own });
            let of_goal = self.shape_of(&Pred::Trait(tr.clone()));
            if own.lives.len() == lives.len() {
                self.equate_all(&of_goal, &own.lives, lives);
            }
            return (given, false);
        }
        let mut lifetimes: Vec<Option<Life>> = alloc::vec![None; params];
        let mut found: Vec<Option<Vec<Life>>> = alloc::vec![None; args.len()];
        let (mut at, mut next) = (0, 0);
        // A parameter of the impl cannot stand for what a binder in the type has.
        let mut is_like = true;
        for i in 0..=lts.len() {
            while let Some(h) = shape.holes.get(next).filter(|h| h.at as usize == i) {
                next += 1;
                let of = args[h.param as usize].ty();
                let count = of.map_or(0, |t| self.count(t));
                let part = &lives[at..at + count];
                is_like &= !part.iter().any(|l| l.is_bound_within(h.place.depth));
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
            let depth = shape.positions[i].depth;
            is_like &= matches!(lt, Lt::Bound { .. }) || !lives[at].is_bound_within(depth);
            let life = lives[at].outside(depth);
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
        let mut is_told = lifetimes.iter().all(Option::is_some);
        let lifetimes = lifetimes.into_iter();
        let lifetimes = lifetimes
            .map(|l| l.unwrap_or_else(|| self.lives.open()))
            .collect();
        let of_impl = args;
        let args = found.into_iter().zip(args).map(|(known, arg)| {
            known.unwrap_or_else(|| {
                let lives = arg.ty().map_or_else(Vec::new, |t| self.open_live(t).lives);
                is_told &= lives.is_empty();
                lives
            })
        });
        let given = Given {
            args: args.collect(),
            lifetimes,
        };
        let outer = self.lives.cause;
        self.lives.cause.why = Why::Implemented(tr.trait_id);
        if !is_like {
            self.lives.never();
        } else if !shape.binders.is_empty() {
            // The type binds what the header does.
            let own = self.filled(&shape, lts, of_impl, &given);
            let of_goal = self.shape_of(&Pred::Trait(tr.clone()));
            if own.len() == lives.len() {
                self.equate_all(&of_goal, &own, lives);
            }
        }
        self.lives.cause = outer;
        (given, is_told)
    }

    /// The bounds in scope and those that the type itself has, as they are written.
    pub(super) fn known_of(&mut self, live: &Live) -> Vec<Fact> {
        let mut out: Vec<Fact> = self.env.iter().cloned().collect();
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
        // An object type has its auto traits for all lifetimes.
        if matches!(self.cx.kind(of.ty), TyKind::Dyn(d) if d.autos.contains(&b.trait_id)) {
            return;
        }
        let known = self.known_of(&of);
        let mut fitting: Vec<Fact> = Vec::new();
        for k in known {
            let Pred::Trait(t) = &k.bound.pred else {
                continue;
            };
            if t.trait_id != b.trait_id {
                continue;
            }
            if t.args == b.args || t.args == tr.args {
                fitting.push(k);
            } else if self.cx.sema.tys.args_have(&t.args, HAS_PROJ)
                && let Some(k) = self.normalized_known(k)
                && matches!(&k.bound.pred, Pred::Trait(t) if t.args == b.args || t.args == tr.args)
            {
                fitting.push(k);
            }
        }
        self.prove_by_one_of(&fitting, lives);
    }

    /// The goal with `lives` is each of the bounds `fitting` for some lifetimes.
    fn prove_by_one_of(&mut self, fitting: &[Fact], lives: &[Life]) {
        // Of several that differ only in lifetimes, one with those of the goal is it, and one
        // that needs nothing comes before the others.
        let rank = |k: &&Fact| (k.bound.lives != lives, !k.needs.is_empty());
        let Some(found) = fitting.iter().min_by_key(rank) else {
            return self.not_found(lives);
        };
        if found.bound.lives != lives && self.is_one_of(found, fitting, lives) {
            return;
        }
        let own = self.use_fact(found, lives);
        if own.len() == lives.len() {
            let shape = self.shape_of(&found.bound.pred);
            self.equate_all(&shape, &own, lives);
        } else {
            self.not_found(lives);
        }
    }

    /// Leaves it to the check of the whole body which of the bounds `fitting` that are `like` in
    /// all but lifetimes the goal is. That is only a question if several need nothing else.
    fn is_one_of(&mut self, like: &Fact, fitting: &[Fact], lives: &[Life]) -> bool {
        let mut others: Vec<&Fact> = Vec::new();
        for k in fitting {
            let is_like = k.needs.is_empty() && k.bound.pred == like.bound.pred;
            if is_like && !others.contains(&k) {
                others.push(k);
            }
        }
        if others.len() < 2 || lives.iter().any(|l| l.is_bound()) {
            return false;
        }
        let shape = self.shape_of(&like.bound.pred);
        let mut reasons = Vec::with_capacity(others.len());
        for k in others {
            let own = self.use_fact(k, lives);
            if own.len() != lives.len() || own.iter().any(|l| l.is_bound()) {
                return false;
            }
            let pairs = own.iter().zip(lives).zip(&shape.positions);
            let pairs = pairs.filter(|(_, p)| p.variance != Variance::Independent);
            reasons.push(pairs.flat_map(|((&a, &b), _)| [(a, b), (b, a)]).collect());
        }
        self.lives.one_of(None, reasons);
        true
    }

    fn revealed_fact(&mut self, k: Fact) -> Fact {
        let bound = self.revealed_goal(k.bound);
        Fact { bound, ..k }
    }

    /// Demands that the value of an object with the bounds `known` has the bound `goal`.
    pub(super) fn prove_for_value(&mut self, goal: &Known, known: &[Fact]) {
        self.in_binder_of(goal, |s, goal| {
            let fitting = known.iter().filter(|k| k.bound.pred == goal.pred);
            let mut fitting: Vec<Fact> = fitting.cloned().collect();
            if fitting.is_empty() {
                // The function can know what an `impl Trait` type in a bound stands for, but the
                // check does not look into an alias of one.
                let has_opaque = |s: &Self, k: &Fact| k.bound.pred.has(&s.cx.sema.tys, HAS_OPAQUE);
                let hidden = known.iter().filter(|k| has_opaque(s, k));
                let hidden: Vec<Fact> = hidden.cloned().collect();
                fitting = hidden.into_iter().map(|k| s.revealed_fact(k)).collect();
                let trait_of = |p: &Pred| match p {
                    Pred::Trait(t) => Some(t.trait_id),
                    _ => None,
                };
                let of_goal = trait_of(&goal.pred);
                if fitting
                    .iter()
                    .any(|k| trait_of(&k.bound.pred) == of_goal && has_opaque(s, k))
                {
                    return;
                }
                fitting.retain(|k| k.bound.pred == goal.pred);
            }
            match fitting.is_empty() {
                true => s.prove(goal),
                false => s.prove_by_one_of(&fitting, &goal.lives),
            }
        });
    }

    /// Demands that the callee can be called as the bound says. Its result is one of the type of
    /// that of the bound with this variance, and the other way around for its parameters.
    pub(super) fn prove_call(&mut self, f: &FnPred, lives: &[Life], variance: Variance) {
        let count = self.count(f.callee);
        let callee = Live {
            ty: f.callee,
            lives: lives[..count].to_vec(),
        };
        self.hint(&callee, f, &lives[count..]);
        let outer = (self.aliases.len(), self.premises.len(), self.lives.cause);
        let types = f.params.iter().chain([&f.ret]).copied();
        let types: Vec<Ty> = types.collect();
        for live in self.split_types(&types, &lives[count..]) {
            self.give(&live);
        }
        self.prove_signature(f, &callee, lives, variance);
        // The parameters are those of the bound.
        self.aliases.truncate(outer.0);
        self.premises.truncate(outer.1);
        self.lives.cause = outer.2;
    }

    fn prove_signature(&mut self, f: &FnPred, callee: &Live, lives: &[Life], variance: Variance) {
        self.lives.enter();
        let by = match f.kind {
            FnKind::FnOnce => CalledBy::Value,
            // Such a closure gives away nothing that it has borrowed for the call.
            _ if f.family == Family::Plain => CalledBy::Borrow(self.lives.open()),
            // The result is the same for every lifetime for which a call can borrow the callee.
            FnKind::Fn | FnKind::FnMut => {
                let life = self.lives.any();
                let ty = self.cx.sema.tys.mk(TyKind::Ref(false, callee.ty));
                let lives = [&[life], &callee.lives[..]].concat();
                self.give(&Live { ty, lives });
                CalledBy::Borrow(life)
            }
        };
        // A pointer has a type of its own, whatever that of the callee tells of its result.
        let asks = match variance {
            Variance::Covariant => Asks::Pointer,
            _ => Asks::Bound(&f.params),
        };
        let Some(sig) = self.signature(callee, f.family, asks, by) else {
            // The body of another function has the closure.
            if !matches!(self.cx.kind(callee.ty), TyKind::Closure(..)) {
                self.not_found(lives);
            }
            return self.lives.leave();
        };
        if let TyKind::FnDef(..) | TyKind::FnPtr(_) = self.cx.kind(callee.ty) {
            self.lives.cause.why = Why::Callable;
        }
        let mut at = callee.lives.len();
        for (&ty, param) in f.params.iter().zip(&sig.params) {
            let count = self.count(ty);
            let given = Live {
                ty,
                lives: lives[at..at + count].to_vec(),
            };
            self.relate_same(variance, &given, param);
            at += count;
            // The callee relies on that.
            self.demand_well_formed(param);
        }
        let mut ret = self.finish(sig.gives);
        self.demand_well_formed(&ret);
        if f.family == Family::Async {
            ret = self.output_of_future(ret);
        }
        let stated = Live {
            ty: f.ret,
            lives: lives[at..].to_vec(),
        };
        self.relate_same(variance, &ret, &stated);
        self.lives.leave();
    }

    /// How a value of the type is called, for lifetimes that the check finds.
    pub(super) fn signature(
        &mut self,
        callee: &Live,
        family: Family,
        asks: Asks<'_>,
        by: CalledBy,
    ) -> Option<Signature> {
        match self.cx.kind(callee.ty) {
            TyKind::FnDef(def, args) => {
                let given = self.given_to_function(def, &args, &callee.lives)?;
                self.function(def, &args, given)
            }
            TyKind::FnPtr(f) => {
                let shape = self.shape(callee.ty);
                Some(self.released(&shape, &callee.lives, 1, 0, &f.params, f.ret))
            }
            TyKind::Closure(id, _) => self.closure_signature(id, callee, (family, asks), by),
            TyKind::Ref(_, t) => {
                let lives = callee.lives[1..].to_vec();
                let by = CalledBy::Borrow(callee.lives[0]);
                self.signature(&Live { ty: t, lives }, family, asks, by)
            }
            TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.cx.lang.boxed => {
                let ty = args[0].ty()?;
                let lives = callee.lives[..self.count(ty)].to_vec();
                self.signature(&Live { ty, lives }, family, asks, by)
            }
            kind => {
                let params = match asks {
                    Asks::Bound(params) => Some(params),
                    Asks::Call | Asks::Pointer | Asks::Output => None,
                };
                let Some(mut stated) = self.stated_signature(callee, family, params) else {
                    let is_adt = matches!(kind, TyKind::Adt(..));
                    return is_adt.then(|| self.signature_by_impl(callee, asks, by))?;
                };
                if family == Family::Async {
                    stated.gives = Gives::Is(self.future_of_call(callee, &stated.params, by));
                }
                Some(stated)
            }
        }
    }

    /// The signature that impls of the function traits give a struct, enum, or union.
    fn signature_by_impl(
        &mut self,
        callee: &Live,
        asks: Asks<'_>,
        by: CalledBy,
    ) -> Option<Signature> {
        let types: Vec<Ty> = match asks {
            Asks::Bound(params) => params.to_vec(),
            Asks::Call | Asks::Pointer => {
                let found = self.cx.probe(|cx| match cx.callable(callee.ty, None, 0) {
                    Answer::Yes(c) => Some(c.params.iter().map(|&t| cx.resolve(t)).collect()),
                    _ => None,
                });
                // An impl for any parameters does not tell those of this call.
                let is_known = |t: &Vec<Ty>| !t.iter().any(|&t| self.cx.sema.tys.has(t, HAS_VAR));
                found.filter(is_known)?
            }
            // The impl itself tells the associated type.
            Asks::Output => return None,
        };
        let params: Vec<Live> = types.iter().map(|&t| self.open_live(t)).collect();
        let lives = params
            .iter()
            .flat_map(|p| p.lives.iter().copied())
            .collect();
        let ty = self.cx.sema.tys.tuple(types);
        let args = [self.typed(callee), self.typed(&Live { ty, lives })];
        self.require(("ops", "FnOnce"), &args);
        if matches!(by, CalledBy::Borrow(_)) {
            self.require(("ops", "FnMut"), &args);
        }
        let ret = self.projected_to(("ops", "FnOnce", "Output"), &args);
        let gives = Gives::Is(self.live(ret));
        Some(Signature { params, gives })
    }

    /// What a bound on the type of the callee says about its parameters and its result, or the
    /// output of its future.
    pub(super) fn stated_signature(
        &mut self,
        callee: &Live,
        family: Family,
        params: Option<&[Ty]>,
    ) -> Option<Signature> {
        let known = self.known_of(callee).into_iter();
        let known = known.filter(|k| {
                    matches!(&k.bound.pred, Pred::Fn(f)
                        if f.family == family && f.params.len() == params.map_or(f.params.len(), <[Ty]>::len))
                });
        let known: Vec<Fact> = known.collect();
        let known = known.into_iter().find_map(|k| {
            let k = self.normalized_known(k)?;
            let fits = matches!(&k.bound.pred, Pred::Fn(f)
                        if f.callee == callee.ty && params.is_none_or(|p| f.params == p));
            fits.then_some(k)
        })?;
        let Pred::Fn(f) = &known.bound.pred else {
            return None;
        };
        let shape = self.shape_of(&known.bound.pred);
        let first = self.count(f.callee);
        // Whoever uses the signature demands that its types are well-formed.
        Some(self.released(&shape, &known.bound.lives, 0, first, &f.params, f.ret))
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
        let lives = self.lives.release(shape, lives, inside, Lives::open);
        let mut at = first;
        let mut part = |s: &mut Self, ty: Ty| {
            let count = s.count(ty);
            at += count;
            Live {
                ty,
                lives: lives[at - count..at].to_vec(),
            }
        };
        let params: Vec<Live> = params.iter().map(|&t| part(self, t)).collect();
        let gives = Gives::Is(part(self, ret));
        Signature { params, gives }
    }

    /// What the function item of `def` with these arguments and the lifetimes `lives` gives for
    /// its parameters. Each use has its own ones for those that do not belong to the item.
    pub(super) fn given_to_function(
        &mut self,
        def: DefId,
        args: &[Arg],
        lives: &[Life],
    ) -> Option<Given> {
        let of = self.cx.sema.def_lifetimes(def);
        let of = self.ok(of)?;
        let early = of.is_late.iter().filter(|is_late| !**is_late).count();
        let (own, rest) = lives.split_at(early);
        let mut own = own.iter().copied();
        let lifetimes = of.is_late.iter().map(|is_late| match is_late {
            true => self.lives.open(),
            false => own.next().expect("the item has a lifetime for each"),
        });
        Some(Given {
            lifetimes: lifetimes.collect(),
            args: self.split(args, rest),
        })
    }

    /// The signature of the function `def` for `given`.
    pub(super) fn function(&mut self, def: DefId, args: &[Arg], given: Given) -> Option<Signature> {
        let of = self.cx.sema.def_lifetimes(def);
        let of = self.ok(of)?;
        let params = of.inputs.iter();
        let params: Vec<Live> = params.map(|t| self.instance(t, args, &given)).collect();
        let args = args.into();
        let gives = Gives::Of { def, args, given };
        Some(Signature { params, gives })
    }

    /// The result of a call whose arguments have been passed. The bounds of the function are
    /// demanded, and that the types that it writes with projections are well-formed.
    pub(super) fn finish(&mut self, gives: Gives) -> Live {
        if let Gives::Of { def, args, given } = &gives {
            let of = self.cx.sema.def_lifetimes(*def);
            if let Some(of) = self.ok(of) {
                self.demand(&of.demands, args, given);
                self.demand_relied(*def, args, given);
                self.demand_arguments(args, given);
                for t in of.inputs.iter().chain([&of.output]) {
                    if self.cx.sema.tys.has(t.ty, HAS_PROJ) {
                        let written = self.written_instance(t, args, given);
                        self.demand_well_formed(&written);
                    }
                }
            }
        }
        self.output_of_call(gives)
    }

    /// The result alone.
    pub(super) fn output_of_call(&mut self, gives: Gives) -> Live {
        let (def, args, given) = match gives {
            Gives::Is(live) => return live,
            Gives::Of { def, args, given } => (def, args, given),
        };
        let of = self.cx.sema.def_lifetimes(def);
        let Some(of) = self.ok(of) else {
            let (ty, lives) = (self.cx.sema.tys.unit, Vec::new());
            return Live { ty, lives };
        };
        self.instance(&of.output, &args, &given)
    }

    /// The normal form of `ty`, whose lifetimes are the next ones of `rest`. `out` gets its own.
    fn normalized_part(&mut self, ty: Ty, rest: &mut Rest<'_>, out: &mut Vec<Life>) -> Ty {
        let lives = rest.take(self.count(ty)).to_vec();
        let normal = self.normalized(Live { ty, lives });
        out.extend_from_slice(&normal.lives);
        normal.ty
    }

    /// The arguments with their types normalized, and the lifetimes of those.
    pub(super) fn normalized_list(
        &mut self,
        args: &[Arg],
        lives: &[Life],
    ) -> (Vec<Arg>, Vec<Life>) {
        let (mut rest, mut out) = (Rest(lives), Vec::with_capacity(lives.len()));
        let normal = args.iter().map(|a| match a {
            Arg::Ty(t) => Arg::Ty(self.normalized_part(*t, &mut rest, &mut out)),
            other => *other,
        });
        (normal.collect(), out)
    }

    /// The bound in scope `k` with its types normalized. None if that needs the bound itself.
    pub(super) fn normalized_known(&mut self, k: Fact) -> Option<Fact> {
        let Fact { bound, needs } = k;
        if self.normalizing.contains(&bound) {
            return None;
        }
        self.normalizing.push(bound.clone());
        let bound = self.normalized_goal(bound);
        self.normalizing.pop();
        Some(Fact { bound, needs })
    }

    /// The normal forms of the arguments of a trait, and of its associated type if there are
    /// more of them.
    pub(super) fn normalized_args(
        &mut self,
        tid: TraitId,
        args: &[Arg],
        lives: &[Life],
    ) -> (Vec<Arg>, Vec<Life>) {
        let (own, count) = match is_async_call(tid) {
            true => (0, args.len()),
            false => {
                let generics = &self.cx.sema.traits[tid.0 as usize].decl.generics;
                (generics.lifetimes.len(), generics.len() + 1)
            }
        };
        let mut rest = Rest(lives);
        let mut out = Vec::with_capacity(lives.len());
        let mut normal = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            if i == count {
                let after = self.count_all(&args[count..]);
                out.extend_from_slice(rest.take(rest.0.len() - after));
            }
            normal.push(match a {
                Arg::Ty(t) => Arg::Ty(self.normalized_part(*t, &mut rest, &mut out)),
                other => *other,
            });
            if i == 0 {
                out.extend_from_slice(rest.take(own));
            }
        }
        out.extend_from_slice(rest.0);
        (normal, out)
    }

    pub(super) fn normalized_goal(&mut self, goal: Known) -> Known {
        if !goal.pred.has(&self.cx.sema.tys, HAS_PROJ) {
            return goal;
        }
        let Known { pred, lives } = goal;
        let mut out = Vec::with_capacity(lives.len());
        let mut rest = Rest(&lives);
        let pred = match &pred {
            Pred::Trait(tr) => {
                let (args, lives) = self.normalized_args(tr.trait_id, &tr.args, &lives);
                out = lives;
                Pred::Trait(TraitRef {
                    trait_id: tr.trait_id,
                    args: args.into(),
                })
            }
            Pred::Proj(p, t) => {
                let of_proj = rest.take(self.count(*p));
                let p = match self.cx.kind(*p) {
                    TyKind::Proj(tid, name, args) => {
                        let (args, lives) = self.normalized_args(tid, &args, of_proj);
                        out.extend(lives);
                        self.cx.sema.tys.mk(TyKind::Proj(tid, name, args.into()))
                    }
                    _ => {
                        out.extend_from_slice(of_proj);
                        *p
                    }
                };
                Pred::Proj(p, self.normalized_part(*t, &mut rest, &mut out))
            }
            Pred::Fn(f) => {
                let mut part = |t: Ty| self.normalized_part(t, &mut rest, &mut out);
                let callee = part(f.callee);
                let params = f.params.iter().map(|&t| part(t)).collect();
                let ret = part(f.ret);
                f.with(&self.cx.sema.tys, callee, params, ret)
            }
        };
        Known { pred, lives: out }
    }
}
