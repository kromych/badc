//! Which lifetimes a type outlives (Reference, `bound.lifetime.outlive-type`), and what the
//! declarations tell about that.

use alloc::vec::Vec;

use super::super::flow::Typed;
use super::super::implied::Longest;
use super::super::lifetimes::{Demands, Longer};
use super::super::positions::{Part, Variance};
use super::super::select::is_call;
use super::super::ty::*;
use super::Borrows;
use super::bounds::Given;
use super::choose::Reason;
use super::lives::{Life, Live};

/// A lifetime that an associated type or an `impl Trait` type is declared to outlive.
struct Declared {
    bound: Life,
    /// The lifetimes of the type for which that is declared, if they are not those at hand.
    of: Option<Vec<Life>>,
}

impl Borrows<'_, '_> {
    /// It is known that `longer` outlives `shorter`.
    pub(super) fn know(&mut self, longer: Life, shorter: Life) {
        if longer != shorter {
            self.outlived.entry(longer).or_default().push(shorter);
        }
    }

    fn know_part(&mut self, longer: Longest<Life>, shorter: Life) {
        match longer {
            Longest::Lifetime(l) => self.know(l, shorter),
            Longest::Param(p) => self.know(self.types[p as usize], shorter),
            Longest::Alias(ty, lives) => {
                let live = self.normalized(Live { ty, lives });
                match self.cx.kind(live.ty) {
                    TyKind::Proj(..) | TyKind::Opaque(..) => self.aliases.push((live, shorter)),
                    _ => self.know_type(&live, shorter),
                }
            }
        }
    }

    /// It is known that the type outlives `shorter`.
    pub(super) fn know_type(&mut self, live: &Live, shorter: Life) {
        for part in self.components_of(live) {
            self.know_part(part, shorter);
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

    fn part_outlives(&mut self, longer: Longest<Life>, shorter: Life) {
        match longer {
            Longest::Lifetime(l) => self.outlives(l, shorter),
            Longest::Param(p) => self.outlives(self.types[p as usize], shorter),
            Longest::Alias(ty, lives) => self.alias_outlives(Live { ty, lives }, shorter),
        }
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
    fn relations_of(&mut self, live: &Live) -> Vec<(Longest<Life>, Life)> {
        let mut out = Vec::new();
        let found = self.cx.sema.relations(
            live.ty,
            &live.lives,
            &|l: Life| l.is_bound(),
            &mut |longer, shorter| out.push((longer, shorter)),
        );
        self.ok(found);
        out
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

    /// The lifetimes that a value of the type `of` needs, each with the number of its position,
    /// or of one next to it. What a bound states for an associated type or an `impl Trait` type
    /// is enough for such a value, whatever its type depends on.
    pub(super) fn needs_of(&mut self, of: Typed) -> Vec<(Life, usize)> {
        let live = self.live(of);
        let mut out = Vec::with_capacity(live.lives.len());
        self.add_needs(&live, 0, &mut out);
        out
    }

    fn add_needs(&mut self, live: &Live, at: usize, out: &mut Vec<(Life, usize)>) {
        if !self.cx.sema.tys.has(live.ty, HAS_PROJ | HAS_OPAQUE) {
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
            let shape = self.shape(live.ty);
            let own = shape.positions.iter().zip(&live.lives);
            let own = own.filter(|(p, _)| p.variance != Variance::Independent);
            out.extend(own.map(|(_, l)| (*l, at)));
            return;
        }
        let parts = self.cx.sema.parts(live.ty);
        let mut next = 0;
        for part in self.ok(parts).unwrap_or_default() {
            match part {
                Part::Lifetimes(count, _) => {
                    let own = &live.lives[next..next + count];
                    out.extend(own.iter().copied().zip(at + next..));
                    next += count;
                }
                Part::Type(ty, _) => {
                    let count = self.count(ty);
                    let lives = live.lives[next..next + count].to_vec();
                    self.add_needs(&Live { ty, lives }, at + next, out);
                    next += count;
                }
                Part::Binder | Part::EndOfBinder => {}
            }
        }
    }

    /// The lifetimes that the type outlives by its bounds and by those in scope.
    fn declared_bounds(&mut self, live: &Live) -> Vec<Declared> {
        let for_other = |lives: &[Life]| (*lives != *live.lives).then(|| lives.to_vec());
        let known = self.aliases.iter().filter(|(of, _)| of.ty == live.ty);
        let known = known.map(|(of, bound)| Declared {
            bound: *bound,
            of: for_other(&of.lives),
        });
        let mut out: Vec<Declared> = known.collect();
        let mut own = Vec::new();
        match self.cx.kind(live.ty) {
            TyKind::Proj(tid, name, args) if !is_call(tid) => {
                let of = self.cx.sema.assoc_lifetimes(tid, name);
                if let Some(of) = self.ok(of) {
                    let given = self.given_to_projection(tid, &args, &live.lives);
                    own = self.outlived_by_itself(&of.demands, &given);
                }
            }
            TyKind::Opaque(def, i, args) => {
                let of = self.cx.sema.def_lifetimes(def);
                if let Some(of) = self.ok(of) {
                    let (lifetimes, rest) = live.lives.split_at(of.params.len());
                    let given = Given {
                        lifetimes: lifetimes.to_vec(),
                        args: self.split(&args, rest),
                    };
                    let demands = &of.opaques[i as usize].demands;
                    own = self.outlived_by_itself(demands, &given);
                }
            }
            _ => {}
        }
        let own = own.into_iter();
        out.extend(own.map(|bound| Declared { bound, of: None }));
        // What has a trait outlives what the trait demands.
        for k in self.known_of(live) {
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
                out.push(Declared {
                    bound: self.lives.of_parameter(*lt, rest),
                    of: for_other(first),
                });
            }
        }
        let is_bound = |l: &Life| l.is_bound();
        out.retain(|d| !d.bound.is_bound() && !d.of.iter().flatten().any(is_bound));
        out
    }

    /// The lifetimes that the bounds of an associated type or an `impl Trait` type state for the
    /// type itself.
    fn outlived_by_itself(&mut self, demands: &Demands, given: &Given) -> Vec<Life> {
        let is_alias =
            |s: &Self, t: Ty| matches!(s.cx.kind(t), TyKind::Proj(..) | TyKind::Opaque(..));
        let outlives = demands.outlives.iter();
        let own = outlives.filter(|o| matches!(&o.longer, Longer::Type(t) if is_alias(self, t.ty)));
        let own: Vec<_> = own.map(|o| o.shorter).collect();
        own.into_iter()
            .map(|lt| self.lives.of_parameter(lt, &given.lifetimes))
            .collect()
    }
}
