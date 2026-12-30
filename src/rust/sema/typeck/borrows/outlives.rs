//! Which lifetimes a type outlives (Reference, `bound.lifetime.outlive-type`), and what the
//! declarations tell about that.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::flow::Typed;
use super::super::implied::Longest;
use super::super::lifetimes::{Longer, Lt, Outlives};
use super::super::positions::{Part, Variance};
use super::super::select::is_async_call;
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Fact, Given};
use super::choose::Reason;
use super::lives::{Life, Live};

impl Longest<Life> {
    /// Whether no binder around the type has a lifetime in it.
    pub(super) fn is_free(&self) -> bool {
        match self {
            Longest::Lifetime(l) => !l.is_bound(),
            Longest::Param(_) => true,
            Longest::Alias(_, lives) => !lives.iter().any(|l| l.is_bound()),
        }
    }
}

/// A lifetime that an associated type or an `impl Trait` type is declared to outlive.
struct Declared {
    bound: Life,
    /// The lifetimes of the type for which that is declared, if they are not those at hand.
    of: Option<Vec<Life>>,
}

impl Declared {
    /// What the bound `bound` of the type with the lifetimes `of` says about the same type with
    /// the lifetimes `at_hand`. It holds for whatever a binder of the bound binds: for those at
    /// hand in their places, and thus for `'static` if it has no place in the type.
    fn stated(of: &[Life], bound: Life, at_hand: &[Life]) -> Self {
        let places = of.iter().zip(at_hand).filter(|(o, _)| o.is_bound());
        let found = |l: Life| places.clone().find(|(o, _)| **o == l).map(|(_, h)| *h);
        let of: Vec<Life> = of.iter().map(|l| found(*l).unwrap_or(*l)).collect();
        let bound = match bound.is_bound() {
            true => found(bound).unwrap_or(Life::STATIC),
            false => bound,
        };
        let of = (*of != *at_hand).then_some(of);
        Self { bound, of }
    }
}

impl Borrows<'_, '_> {
    /// It is known that `longer` outlives `shorter`.
    pub(super) fn know(&mut self, longer: Life, shorter: Life) {
        if longer != shorter {
            self.outlived.entry(longer).or_default().push(shorter);
        }
    }

    pub(super) fn know_part(&mut self, longer: Longest<Life>, shorter: Life) {
        match longer {
            Longest::Lifetime(l) => self.know(l, shorter),
            Longest::Param(p) => self.know(self.types[p as usize], shorter),
            Longest::Alias(ty, lives) => {
                let of = Live { ty, lives };
                let first = self.lives.flows.len();
                let Some(mut live) = self.assumed_form(&of) else {
                    return self.aliases.push((of, shorter));
                };
                // The bounds of an impl can say which lifetimes the type has.
                for life in &mut live.lives {
                    *life = self.lives.told(*life, first, self.universal as usize);
                }
                match self.cx.kind(live.ty) {
                    TyKind::Proj(..) | TyKind::Opaque(..) => self.aliases.push((live, shorter)),
                    _ => self.know_type(&live, shorter),
                }
            }
        }
    }

    /// It is known that the type outlives `shorter`. A binder around both can have lifetimes in
    /// them, for each of which that holds.
    pub(super) fn know_type(&mut self, live: &Live, shorter: Life) {
        // What outlives every lifetime outlives `'static`.
        let least = match shorter.is_bound() {
            true => Life::STATIC,
            false => shorter,
        };
        for part in self.parts_that_outlive(live) {
            match &part {
                Longest::Lifetime(l) if l.is_bound() => {}
                Longest::Alias(..) if !part.is_free() => self.know_part(part, shorter),
                _ => self.know_part(part, least),
            }
        }
    }

    /// The type is well-formed.
    pub(super) fn assume(&mut self, live: &Live) {
        for (longer, shorter) in self.relations_of(live) {
            self.know_part(longer, shorter);
        }
    }

    /// The same for what it demands of parameters, and not for what has to outlive `'static`.
    pub(super) fn assume_between(&mut self, live: &Live) {
        for (longer, shorter) in self.relations_of(live) {
            if shorter != Life::STATIC {
                self.know_part(longer, shorter);
            }
        }
    }

    /// Something relies on the type being well-formed.
    pub(super) fn demand_well_formed(&mut self, live: &Live) {
        for (longer, shorter) in self.relations_of(live) {
            self.part_outlives(longer, shorter);
        }
    }

    /// Demands that all in the type outlives `shorter`.
    pub(super) fn type_outlives(&mut self, live: &Live, shorter: Life) {
        for part in self.components_of(live) {
            self.part_outlives(part, shorter);
        }
    }

    pub(super) fn part_outlives(&mut self, longer: Longest<Life>, shorter: Life) {
        match longer {
            Longest::Lifetime(l) => self.outlives(l, shorter),
            Longest::Param(p) => self.outlives(self.types[p as usize], shorter),
            Longest::Alias(ty, lives) => self.alias_outlives(Live { ty, lives }, shorter),
        }
    }

    /// All in the type that has to outlive what the type outlives, also that of a binder around it.
    pub(super) fn parts_that_outlive(&mut self, live: &Live) -> Vec<Longest<Life>> {
        let mut out = Vec::new();
        let shape = self.shape(live.ty);
        let lives: Vec<Lt> = (0..live.lives.len() as u32).map(Lt::Param).collect();
        let found = self
            .cx
            .sema
            .components(live.ty, &lives, &|_| false, &mut |part| out.push(part));
        self.ok(found);
        let of = |lt: &Lt| match lt {
            Lt::Param(i) => (live.lives[*i as usize], shape.positions[*i as usize].depth),
            _ => (Life::STATIC, 0),
        };
        let parts = out.into_iter().filter_map(|part| {
            Some(match part {
                Longest::Lifetime(l) => {
                    let (life, depth) = of(&l);
                    let is_own = life.is_bound_within(depth);
                    Longest::Lifetime((!is_own).then(|| life.outside(depth))?)
                }
                Longest::Param(p) => Longest::Param(p),
                Longest::Alias(ty, lts) => {
                    let lives: Vec<Life> = lts.iter().map(|l| of(l).0).collect();
                    let part = Longest::Alias(ty, lives);
                    // Whether a binder in the type has a lifetime of it is not looked at.
                    (shape.binders.is_empty() || part.is_free()).then_some(part)?
                }
            })
        });
        parts.collect()
    }

    fn components_of(&mut self, live: &Live) -> Vec<Longest<Life>> {
        let mut out = Vec::new();
        let found =
            self.cx
                .sema
                .components(live.ty, &live.lives, &|l: Life| l.is_bound(), &mut |part| {
                    out.push(part)
                });
        self.ok(found);
        out
    }

    /// The pairs of which the first one outlives the second one if the type is well-formed.
    pub(super) fn relations_of(&mut self, live: &Live) -> Vec<(Longest<Life>, Life)> {
        let relations = self.cx.sema.relations(live.ty);
        let Some(relations) = self.ok(relations).filter(|r| !r.is_empty()) else {
            return Vec::new();
        };
        let of = |lt: &Lt| match lt {
            Lt::Param(i) => live.lives[*i as usize],
            _ => Life::STATIC,
        };
        let is_free = |(longer, shorter): &(Longest<Life>, Life)| {
            !shorter.is_bound() && longer.is_free() && *longer != Longest::Lifetime(*shorter)
        };
        let pairs = relations.iter().map(|r| {
            let longer = match &r.longer {
                Longest::Lifetime(l) => Longest::Lifetime(of(l)),
                Longest::Param(p) => Longest::Param(*p),
                Longest::Alias(ty, lts) => Longest::Alias(*ty, lts.iter().map(of).collect()),
            };
            (longer, of(&r.shorter))
        });
        // What a binder in the type has is looked at where something opens the binder.
        pairs.filter(is_free).collect()
    }

    /// An associated type or an `impl Trait` type outlives what its bounds state, or what all
    /// that it depends on outlives.
    fn alias_outlives(&mut self, live: Live, shorter: Life) {
        let live = self.normalized(live);
        if !matches!(self.cx.kind(live.ty), TyKind::Proj(..) | TyKind::Opaque(..)) {
            return self.type_outlives(&live, shorter);
        }
        let shape = self.shape(live.ty);
        let positions = shape.positions.iter().zip(&live.lives);
        let positions = positions.filter(|(p, _)| p.variance != Variance::Independent);
        let params = shape.holes.iter().map(|h| self.types[h.param as usize]);
        let all = positions.map(|(_, life)| *life).chain(params);
        let mut reasons: Vec<Reason> = alloc::vec![all.map(|l| (l, shorter)).collect()];
        for Declared { bound, of } in self.declared_bounds(&live) {
            let mut reason = alloc::vec![(bound, shorter)];
            for (&a, &b) in of.iter().flatten().zip(&live.lives) {
                reason.extend([(a, b), (b, a)]);
            }
            reasons.push(reason);
        }
        self.lives.one_of(Some(live.ty), reasons);
    }

    /// The types of which bounds can say more than their arguments, and those that can contain one.
    pub(super) const HAS_BOUNDS: u8 = HAS_PROJ | HAS_OPAQUE | HAS_LOCAL;

    /// The lifetimes that a value of the type `of` needs, each with the number of its position,
    /// or of one next to it. What a bound states for an associated type or an `impl Trait` type
    /// is enough for such a value, whatever its type depends on.
    pub(super) fn needs_of(&mut self, of: Typed) -> Vec<(Life, usize)> {
        let live = self.live(of);
        let mut out = Vec::with_capacity(live.lives.len());
        self.add_needs(&live, (0, false), &mut out);
        out
    }

    /// `at` is the number of the first position of `live`. If `is_arg`, the type is the argument
    /// of another one, whose values can have what a call of the closure gives.
    fn add_needs(
        &mut self,
        live: &Live,
        (at, is_arg): (usize, bool),
        out: &mut Vec<(Life, usize)>,
    ) {
        if !self.cx.sema.tys.has(live.ty, Self::HAS_BOUNDS) {
            out.extend(live.lives.iter().copied().zip(at..));
            return;
        }
        if matches!(self.cx.kind(live.ty), TyKind::Proj(..) | TyKind::Opaque(..)) {
            if live.lives.is_empty() {
                return;
            }
            let declared = self.declared_bounds(live).into_iter();
            let declared = declared.filter(|d| d.of.is_none()).map(|d| d.bound);
            let declared: Vec<Life> = declared.collect();
            if declared.contains(&Life::STATIC) {
                return;
            }
            if let Some((&first, rest)) = declared.split_first()
                && rest.iter().all(|l| *l == first)
            {
                out.push((first, at));
                return;
            }
        }
        let parts = self.cx.sema.parts(live.ty);
        // An `impl Trait` type does not depend on the lifetimes that it does not capture.
        let shape = self.shape(live.ty);
        let is_used = |i: usize| shape.positions[i].variance != Variance::Independent;
        let kind = self.cx.kind(live.ty);
        let is_arg = is_arg
            || !matches!(
                kind,
                TyKind::Ref(..)
                    | TyKind::Tuple(_)
                    | TyKind::Array(..)
                    | TyKind::Closure(..)
                    | TyKind::Coroutine(..)
            );
        let mut next = 0;
        for part in self.ok(parts).unwrap_or_default() {
            match part {
                Part::Lifetimes(count, _) => {
                    let own = (next..next + count).filter(|&i| is_used(i));
                    out.extend(own.map(|i| (live.lives[i], at + i)));
                    next += count;
                }
                Part::Type(ty, _) => {
                    let count = self.count(ty);
                    if (next..next + count).any(is_used) {
                        let lives = live.lives[next..next + count].to_vec();
                        self.add_needs(&Live { ty, lives }, (at + next, is_arg), out);
                    }
                    next += count;
                }
                Part::Result(ty) => {
                    let count = self.count(ty);
                    if is_arg {
                        let lives = live.lives[next..next + count].to_vec();
                        self.add_needs(&Live { ty, lives }, (at + next, true), out);
                    }
                    next += count;
                }
                Part::Binder | Part::EndOfBinder => {}
            }
        }
    }

    /// Whether no binder around the type has one of its lifetimes.
    pub(super) fn is_closed(&mut self, live: &Live) -> bool {
        let shape = self.shape(live.ty);
        let mut lives = shape.positions.iter().zip(&live.lives);
        lives.all(|(p, l)| !l.is_bound() || l.is_bound_within(p.depth))
    }

    /// The types that the type consists of.
    pub(super) fn parts_of(&mut self, live: &Live) -> Vec<Live> {
        let parts = self.cx.sema.parts(live.ty);
        let (mut out, mut next) = (Vec::new(), 0);
        for part in self.ok(parts).unwrap_or_default() {
            match part {
                Part::Lifetimes(count, _) => next += count,
                Part::Type(ty, _) | Part::Result(ty) => {
                    let count = self.count(ty);
                    let lives = live.lives[next..next + count].to_vec();
                    out.push(Live { ty, lives });
                    next += count;
                }
                Part::Binder | Part::EndOfBinder => {}
            }
        }
        out
    }

    /// The lifetimes that the type outlives by its bounds and by those in scope.
    fn declared_bounds(&mut self, live: &Live) -> Vec<Declared> {
        let known = self.aliases.iter().filter(|(of, _)| of.ty == live.ty);
        let known = known.map(|(of, bound)| Declared::stated(&of.lives, *bound, &live.lives));
        let mut out: Vec<Declared> = known.collect();
        self.stated_by_declarations(live, &mut out);
        // What has a trait outlives what the trait demands.
        for Fact { bound: k, .. } in self.known_of(live) {
            let Pred::Trait(tr) = &k.pred else {
                continue;
            };
            if tr.self_ty() != live.ty {
                continue;
            }
            let outlives = self.cx.sema.trait_outlives(tr.trait_id);
            let Some(outlives) = self.ok(outlives) else {
                continue;
            };
            let (first, rest) = k.lives.split_at(live.lives.len());
            for lt in outlives.iter() {
                let bound = self.lives.of_parameter(*lt, rest);
                out.push(Declared::stated(first, bound, &live.lives));
            }
        }
        let is_bound = |l: &Life| l.is_bound();
        out.retain(|d| !d.bound.is_bound() && !d.of.iter().flatten().any(is_bound));
        out
    }

    /// Adds what declarations state for the type `live`: those of the associated type or the
    /// `impl Trait` type itself, those of the types that it is an associated type of, and the
    /// supertraits of the traits that these have.
    fn stated_by_declarations(&mut self, live: &Live, out: &mut Vec<Declared>) {
        let mut of = live.clone();
        loop {
            let mut found: Vec<(Vec<Outlives>, Args, Given)> = Vec::new();
            let kind = self.cx.kind(of.ty);
            match &kind {
                TyKind::Proj(tid, name, args) if !is_async_call(*tid) => {
                    let bounds = self.cx.sema.assoc_lifetimes(*tid, *name);
                    let bounds = self.ok(bounds).map(|of| of.demands.outlives.clone());
                    let clauses = self.cx.sema.assoc_clauses(*tid, *name);
                    let clauses = self.ok(clauses).map(|of| of.outlives.clone());
                    let stated = [bounds, clauses].into_iter().flatten().flatten();
                    let given = self.given_to_projection(*tid, args, &of.lives);
                    found.push((stated.collect(), Rc::clone(args), given));
                }
                TyKind::Opaque(def, i, args) => {
                    let declared = self.cx.sema.def_lifetimes(*def);
                    if let Some(declared) = self.ok(declared) {
                        let (lifetimes, rest) = of.lives.split_at(declared.params.len());
                        let given = Given {
                            lifetimes: lifetimes.to_vec(),
                            args: self.split(args, rest),
                        };
                        let stated = declared.opaques[*i as usize].demands.outlives.clone();
                        found.push((stated, Rc::clone(args), given));
                    }
                }
                _ => {}
            }
            if of.ty != live.ty {
                for Fact { bound: k, needs } in self.known_of(&of) {
                    let Pred::Trait(tr) = &k.pred else {
                        continue;
                    };
                    if tr.self_ty() != of.ty || !needs.is_empty() {
                        continue;
                    }
                    let supers = self.cx.sema.trait_lifetimes(tr.trait_id);
                    let supers = self.ok(supers).map(|of| of.demands.outlives.clone());
                    if let Some(stated) = supers.filter(|stated| !stated.is_empty()) {
                        let given = self.given_to_projection(tr.trait_id, &tr.args, &k.lives);
                        found.push((stated, Rc::clone(&tr.args), given));
                    }
                }
            }
            for (stated, args, given) in found {
                for o in &stated {
                    let Longer::Type(longer) = &o.longer else {
                        continue;
                    };
                    let longer = self.written_instance(longer, &args, &given);
                    if longer.ty == live.ty {
                        let bound = self.lives.of_parameter(o.shorter, &given.lifetimes);
                        out.push(Declared::stated(&longer.lives, bound, &live.lives));
                    }
                }
            }
            let owner = match &kind {
                TyKind::Proj(tid, _, args) if !is_async_call(*tid) => args[0].ty(),
                _ => None,
            };
            let Some(owner) = owner else {
                return;
            };
            of.lives.truncate(self.count(owner));
            of.ty = owner;
        }
    }
}
