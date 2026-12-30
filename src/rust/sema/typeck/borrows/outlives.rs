//! Which lifetimes a type outlives (Reference, `bound.lifetime.outlive-type`), and what the
//! declarations tell about that.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::declared::DefLifetimes;
use super::super::flow::Typed;
use super::super::implied::Longest;
use super::super::lifetimes::{Longer, Lt, Outlives};
use super::super::positions::{Part, Shape, Variance};
use super::super::select::is_async_call;
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Fact, Given};
use super::choose::Reason;
use super::lives::{Binder, Life, Live, Lives};

/// How many reasons for one demand are looked at.
const MAX_WAYS: usize = 64;

/// Each reason of `a` with each one of `b`.
fn both(a: &[Reason], b: &[Reason]) -> Vec<Reason> {
    let pairs = a.iter().flat_map(|a| b.iter().map(move |b| (a, b)));
    let pairs = pairs.take(MAX_WAYS);
    pairs.map(|(a, b)| [&a[..], &b[..]].concat()).collect()
}

/// A lifetime that an associated type or an `impl Trait` type is declared to outlive.
pub(super) struct Declared {
    pub bound: Life,
    /// The lifetimes that have to be equal for it to be declared for the type at hand.
    pub equal: Vec<(Life, Life)>,
}

impl Lives {
    /// What the bound `bound` of the type of `live` with the lifetimes `of` says about `live`, if
    /// it is one for it. It holds for whatever a binder of the bound binds: for those at hand in
    /// their places, and thus for `'static` if it has no place in the type.
    fn declared_for(
        &mut self,
        (shape, of, bound): (&Shape, &[Life], Life),
        live: &Live,
    ) -> Option<Declared> {
        let mut binder = Binder::default();
        for ((p, &own), &life) in shape.positions.iter().zip(of).zip(&live.lives) {
            let is_inner = life.is_bound_within(p.depth);
            match own.in_binder() {
                Some((depth, index)) if depth == p.depth && !is_inner => {
                    binder.tell(index, life.outside(p.depth));
                }
                // What a binder in the type has is a part of what the type is.
                _ if own != life && (is_inner || own.is_bound_within(p.depth)) => return None,
                _ => {}
            }
        }
        let of = self.release_for(&mut binder, shape, of, 0, |_| Life::STATIC);
        let bound = self.release_one(&mut binder, (bound, 0), 0, &mut |_| Life::STATIC);
        let equal = of.into_iter().zip(live.lives.iter().copied());
        let equal = equal.filter(|(a, b)| a != b).collect();
        Some(Declared { bound, equal })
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
            // Nothing tells that it does if a binder in the type has one of its lifetimes.
            Longest::Alias(_, _, 1..) => {}
            Longest::Alias(ty, lives, 0) => {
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
                Longest::Alias(..) if !self.is_outside(&part) => self.know_part(part, shorter),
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

    /// Whether the type can only be well-formed if something in a binder in it outlives a lifetime
    /// that is outside. Nothing can take that as known, see [`Self::know_part`].
    pub(super) fn has_inner_demands(&mut self, ty: Ty) -> bool {
        if !self.cx.sema.tys.has(ty, HAS_PROJ | HAS_OPAQUE) {
            return false;
        }
        let relations = self.cx.sema.relations(ty);
        let relations = self.ok(relations);
        let mut relations = relations.iter().flat_map(|r| r.iter());
        relations.any(|r| matches!(r.longer, Longest::Alias(_, _, 1..)))
    }

    /// Demands that.
    pub(super) fn demand_inner(&mut self, live: &Live) {
        for (longer, shorter) in self.relations_of(live) {
            if matches!(longer, Longest::Alias(_, _, 1..)) {
                self.part_outlives(longer, shorter);
            }
        }
    }

    /// Demands that all in the type outlives `shorter`.
    pub(super) fn type_outlives(&mut self, live: &Live, shorter: Life) {
        self.type_outlives_but(live, shorter, &[]);
    }

    /// The same for all but the lifetimes `inner`, which a binder has that is further inside than
    /// what demands it.
    fn type_outlives_but(&mut self, live: &Live, shorter: Life, inner: &[Life]) {
        for part in self.parts_that_outlive(live) {
            self.part_outlives_but(part, shorter, inner);
        }
    }

    pub(super) fn part_outlives(&mut self, longer: Longest<Life>, shorter: Life) {
        self.part_outlives_but(longer, shorter, &[]);
    }

    pub(super) fn part_outlives_but(
        &mut self,
        longer: Longest<Life>,
        shorter: Life,
        inner: &[Life],
    ) {
        match longer {
            Longest::Lifetime(l) if inner.contains(&l) => {}
            Longest::Lifetime(l) => self.outlives(l, shorter),
            Longest::Param(p) => self.outlives(self.types[p as usize], shorter),
            Longest::Alias(ty, lives, 0) => {
                self.alias_outlives(Live { ty, lives }, shorter, inner);
            }
            // It has to for all lifetimes of the binders around it.
            Longest::Alias(ty, mut lives, inside) => {
                let shape = self.shape(ty);
                self.lives.enter();
                let first = self.lives.origins.len();
                for _ in 0..inside {
                    lives = self.lives.release(&shape, &lives, 0, Lives::any);
                }
                let opened = (first..self.lives.origins.len()).map(Life::at);
                let inner: Vec<Life> = inner.iter().copied().chain(opened).collect();
                self.alias_outlives(Live { ty, lives }, shorter, &inner);
                self.lives.leave();
            }
        }
    }

    /// All in the type that has to outlive what the type outlives, also that of a binder around it.
    pub(super) fn parts_that_outlive(&mut self, live: &Live) -> Vec<Longest<Life>> {
        let mut out = Vec::new();
        let sema = &mut self.cx.sema;
        let found = sema.components(live.ty, &live.lives, &mut |part| out.push(part));
        self.ok(found);
        out.into_iter().map(|part| self.settled(part)).collect()
    }

    /// See [`Longest::settled`].
    pub(super) fn settled(&mut self, part: Longest<Life>) -> Longest<Life> {
        match part {
            Longest::Alias(ty, _, 1..) => part.settled(&self.shape(ty)),
            _ => part,
        }
    }

    /// Whether no binder around the type that `part` is a part of has a lifetime in it.
    pub(super) fn is_outside(&mut self, part: &Longest<Life>) -> bool {
        match part {
            Longest::Lifetime(l) => !l.is_bound(),
            Longest::Param(_) => true,
            Longest::Alias(ty, lives, inside) => {
                let shape = self.shape(*ty);
                let mut lives = shape.positions.iter().zip(lives);
                lives.all(|(p, l)| !l.is_bound() || l.is_bound_within(p.depth + inside))
            }
        }
    }

    /// The pairs of which the first one outlives the second one if the type is well-formed.
    pub(super) fn relations_of(&mut self, live: &Live) -> Vec<(Longest<Life>, Life)> {
        let relations = self.cx.sema.relations(live.ty);
        let Some(relations) = self.ok(relations).filter(|r| !r.is_empty()) else {
            return Vec::new();
        };
        let of = |lt: &Lt| Life::of_relation(*lt, &live.lives);
        let mut out = Vec::new();
        for r in relations.iter() {
            let longer = match &r.longer {
                Longest::Lifetime(l) => Longest::Lifetime(of(l)),
                Longest::Param(p) => Longest::Param(*p),
                Longest::Alias(ty, lts, inside) => {
                    Longest::Alias(*ty, lts.iter().map(of).collect(), *inside)
                }
            };
            let shorter = of(&r.shorter);
            // What a binder around the place in the type has is looked at where something opens
            // the binder.
            if !shorter.is_bound()
                && longer != Longest::Lifetime(shorter)
                && self.is_outside(&longer)
            {
                out.push((self.settled(longer), shorter));
            }
        }
        out
    }

    /// An associated type or an `impl Trait` type outlives what its bounds state, or what all
    /// that it depends on outlives, but for the lifetimes `inner`.
    fn alias_outlives(&mut self, live: Live, shorter: Life, inner: &[Life]) {
        let first = self.lives.flows.len();
        let mut live = self.normalized(live);
        // What the type turns out to be can have others that are equal to these.
        if !inner.is_empty() {
            for life in &mut live.lives {
                *life = self.lives.told_to_be(*life, first, |l| inner.contains(&l));
            }
        }
        if !matches!(self.cx.kind(live.ty), TyKind::Proj(..) | TyKind::Opaque(..)) {
            return self.type_outlives_but(&live, shorter, inner);
        }
        let ways = self.ways_to_outlive(&live, shorter, inner);
        self.lives.one_of(Some(live.ty), ways);
    }

    /// The reasons for which an associated type or an `impl Trait` type outlives `shorter`, but
    /// for the lifetimes `inner`. One of them is enough: that all does on which it depends, which
    /// comes first, or a bound that states it.
    fn ways_to_outlive(&mut self, live: &Live, shorter: Life, inner: &[Life]) -> Vec<Reason> {
        let mut ways = self.ways_of_arguments(live, shorter, inner);
        for Declared { bound, equal } in self.declared_bounds(live) {
            let mut reason = alloc::vec![(bound, shorter)];
            reason.extend(equal.into_iter().flat_map(|(a, b)| [(a, b), (b, a)]));
            ways.push(reason);
        }
        ways
    }

    /// The same without the bounds of the type itself. The types among its arguments can have
    /// some, too.
    pub(super) fn ways_of_arguments(
        &mut self,
        live: &Live,
        shorter: Life,
        inner: &[Life],
    ) -> Vec<Reason> {
        if let Some(life) = self.relied_life(live, false) {
            return alloc::vec![alloc::vec![(life, shorter)]];
        }
        let (shape, parts) = (self.shape(live.ty), self.cx.sema.parts(live.ty));
        let mut positions = shape.positions.iter().zip(&live.lives);
        let mut ways: Vec<Reason> = alloc::vec![Vec::new()];
        for part in self.ok(parts).unwrap_or_default() {
            let more = match part {
                Part::Lifetimes(count, _) => {
                    let own = positions.by_ref().take(count);
                    let own = own
                        .filter(|(p, l)| p.variance != Variance::Independent && !inner.contains(l));
                    alloc::vec![own.map(|(_, l)| (*l, shorter)).collect()]
                }
                Part::Type(ty, _) | Part::Result(ty) => {
                    let lives = positions.by_ref().take(self.count(ty));
                    let lives = lives.map(|(_, l)| *l).collect();
                    self.ways_of_type(&Live { ty, lives }, shorter, inner)
                }
                Part::Binder | Part::EndOfBinder => continue,
            };
            ways = both(&ways, &more);
        }
        ways
    }

    /// The same for all in the type.
    fn ways_of_type(&mut self, live: &Live, shorter: Life, inner: &[Life]) -> Vec<Reason> {
        let mut all = Vec::new();
        let sema = &mut self.cx.sema;
        let found = sema.all_parts(live.ty, &live.lives, &mut |part| all.push(part));
        self.ok(found);
        let mut ways: Vec<Reason> = alloc::vec![Vec::new()];
        for part in all {
            let more = match self.settled(part) {
                Longest::Lifetime(l) if inner.contains(&l) => continue,
                Longest::Lifetime(l) => alloc::vec![alloc::vec![(l, shorter)]],
                Longest::Param(p) => alloc::vec![alloc::vec![(self.all_of(p), shorter)]],
                Longest::Alias(ty, lives, 0) => {
                    self.ways_to_outlive(&Live { ty, lives }, shorter, inner)
                }
                // Its bounds would have to hold for all lifetimes of the binders around it.
                Longest::Alias(ty, lives, inside) => {
                    let shape = self.shape(ty);
                    let own = shape.positions.iter().zip(&lives);
                    let own = own.filter(|(p, l)| {
                        !l.is_bound_within(p.depth + inside) && !inner.contains(l)
                    });
                    let own = own.map(|(_, l)| l.outside(inside));
                    let params = shape.holes.iter().map(|h| self.all_of(h.param));
                    alloc::vec![own.chain(params).map(|l| (l, shorter)).collect()]
                }
            };
            ways = both(&ways, &more);
        }
        ways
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
            let declared = declared.filter(|d| d.equal.is_empty()).map(|d| d.bound);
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
    pub(super) fn declared_bounds(&mut self, live: &Live) -> Vec<Declared> {
        let shape = self.shape(live.ty);
        let known = self.aliases.iter().filter(|(of, _)| of.ty == live.ty);
        let known: Vec<(Vec<Life>, Life)> = known.map(|(of, l)| (of.lives.clone(), *l)).collect();
        let known = known.into_iter();
        let known =
            known.filter_map(|(of, l)| self.lives.declared_for((&*shape, &of[..], l), live));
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
                out.extend(self.lives.declared_for((&*shape, first, bound), live));
            }
        }
        let is_bound = |(a, b): &(Life, Life)| a.is_bound() || b.is_bound();
        out.retain(|d| !d.bound.is_bound() && !d.equal.iter().any(is_bound));
        out
    }

    /// The parts of `lives`, those of an `impl Trait` type with the arguments `args`.
    pub(super) fn given_to_opaque(
        &mut self,
        of: &DefLifetimes,
        args: &[Arg],
        lives: &[Life],
    ) -> Given {
        let (lifetimes, rest) = lives.split_at(of.params.len());
        Given {
            lifetimes: lifetimes.to_vec(),
            args: self.split(args, rest),
        }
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
                        let given = self.given_to_opaque(&declared, args, &of.lives);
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
                        let shape = self.shape(live.ty);
                        let bound = self.lives.of_parameter(o.shorter, &given.lifetimes);
                        let declared = (&*shape, &longer.lives[..], bound);
                        out.extend(self.lives.declared_for(declared, live));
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
