//! An associated type or an `impl Trait` type can outlive a lifetime for several reasons: all
//! that it depends on does, or a bound tells it. Each reason is enough. Which one the body can
//! give is known once all its flows are.

use alloc::vec::Vec;

use super::super::ty::Ty;
use super::Borrows;
use super::closures::{Deferred, End};
use super::lives::{Cause, Flow, Life, Lives, Origin};
use super::solve::Solver;

/// The pairs of lifetimes of which the first one has to outlive the second one.
pub(super) type Reason = Vec<(Life, Life)>;

/// Reasons of which one has to hold.
#[derive(Debug, Clone)]
pub(super) struct Choice {
    /// The associated or `impl Trait` type that outlives something then.
    of: Option<Ty>,
    reasons: Vec<Reason>,
    cause: Cause,
}

/// What a reason demands of the body, the least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cost {
    Nothing,
    /// Something keeps a loan for longer.
    Loans,
    /// The closure demands something of its signature.
    Demand,
    /// It contradicts the declarations.
    Error,
}

impl Lives {
    /// Demands that one of `reasons` holds. If it is for a type, that is `of`.
    pub fn one_of(&mut self, of: Option<Ty>, mut reasons: Vec<Reason>) {
        for r in &mut reasons {
            r.retain(|&(longer, shorter)| {
                let (longer, shorter) = (self.known(longer), self.known(shorter));
                longer != shorter && longer != Life::STATIC && !longer.is_bound()
            });
        }
        if reasons.iter().any(Vec::is_empty) {
            return;
        }
        reasons.dedup();
        if let [only] = &reasons[..] {
            let pairs = only.iter();
            return pairs.for_each(|&(longer, shorter)| self.outlives(longer, shorter));
        }
        let cause = self.cause;
        self.choices.push(Choice { of, reasons, cause });
    }
}

/// The flows of a body from each lifetime, and those to it.
struct Ways {
    from: Vec<Vec<u32>>,
    to: Vec<Vec<u32>>,
}

impl Ways {
    fn add(&mut self, longer: u32, shorter: u32) {
        self.from[longer as usize].push(shorter);
        self.to[shorter as usize].push(longer);
    }
}

/// All that can be reached from `first`. What is behind a lifetime for which `is_end` holds is not
/// looked at.
fn reached(links: &[Vec<u32>], first: u32, is_end: &dyn Fn(u32) -> bool) -> Vec<u32> {
    let mut seen = alloc::vec![false; links.len()];
    seen[first as usize] = true;
    let mut out = alloc::vec![first];
    let mut next = 0;
    while let Some(&at) = out.get(next) {
        next += 1;
        if is_end(at) {
            continue;
        }
        for &to in &links[at as usize] {
            if !core::mem::replace(&mut seen[to as usize], true) {
                out.push(to);
            }
        }
    }
    out
}

/// What a reason demands, and the pairs of lifetimes for which that is a matter of the
/// signature of the closure.
struct Price {
    cost: Cost,
    of_signature: Vec<(Life, Life)>,
}

impl Borrows<'_, '_> {
    /// Takes for each choice the reason that demands the least of the body. The result are those
    /// of a closure of which its signature decides.
    pub(super) fn choose(&mut self, solver: &Solver<'_>) -> Vec<Deferred> {
        let choices = core::mem::take(&mut self.lives.choices);
        let mut deferred = Vec::new();
        if choices.is_empty() {
            return deferred;
        }
        let none = alloc::vec![Vec::new(); solver.count()];
        let mut ways = Ways {
            from: none.clone(),
            to: none,
        };
        for f in &self.lives.flows {
            ways.add(solver.number(f.longer), solver.number(f.shorter));
        }
        for Choice { of, reasons, cause } in choices {
            let reasons = reasons.into_iter().map(|r| self.settled(r));
            let reasons: Vec<Reason> = reasons.collect();
            let prices = reasons.iter().map(|r| self.price(solver, &ways, r));
            let prices: Vec<Price> = prices.collect();
            let least = (0..reasons.len()).min_by_key(|&i| prices[i].cost);
            if least.is_some_and(|i| prices[i].cost == Cost::Demand) {
                let open = prices.iter().filter(|p| p.cost == Cost::Demand);
                let ends = |&(a, b): &(Life, Life)| (self.end_of(a), self.end_of(b));
                let reasons = open.map(|p| p.of_signature.iter().map(ends).collect());
                let reasons: Vec<Vec<(End, End)>> = reasons.collect();
                if reasons.len() > 1 {
                    let span = cause.span;
                    deferred.push(Deferred { of, reasons, span });
                    continue;
                }
            }
            for &(longer, shorter) in least.map_or(&[][..], |i| &reasons[i]) {
                ways.add(solver.number(longer), solver.number(shorter));
                self.lives.flows.push(Flow {
                    longer,
                    shorter,
                    cause,
                    alias: of,
                });
            }
        }
        deferred
    }

    fn settled(&self, reason: Reason) -> Reason {
        let pairs = reason.into_iter();
        let pairs = pairs.map(|(a, b)| (self.lives.known(a), self.lives.known(b)));
        let is_open = |(a, b): &(Life, Life)| a != b && *a != Life::STATIC;
        pairs
            .filter(|p| is_open(p) && !p.0.is_bound() && !p.1.is_bound())
            .collect()
    }

    fn price(&self, solver: &Solver<'_>, ways: &Ways, reason: &Reason) -> Price {
        let mut price = Price {
            cost: Cost::Nothing,
            of_signature: Vec::new(),
        };
        for &pair in reason {
            self.add_price(solver, ways, pair, &mut price);
        }
        price
    }

    fn add_price(
        &self,
        solver: &Solver<'_>,
        ways: &Ways,
        (longer, shorter): (Life, Life),
        price: &mut Price,
    ) {
        let origin = |l: Life| self.lives.origins[l.index()];
        // What a lifetime of a binder demands is a matter of its own.
        let is_end = |n: u32| matches!(origin(solver.life(n)), Origin::Any(_));
        let of = |links: &[Vec<u32>], life: Life| -> Vec<Life> {
            let numbers = reached(links, solver.number(life), &is_end).into_iter();
            numbers.map(|n| solver.life(n)).collect()
        };
        let longer = of(&ways.to, longer);
        let shorter = of(&ways.from, shorter);
        if self.loans.iter().any(|l| longer.contains(&l.life)) {
            price.cost = price.cost.max(Cost::Loans);
        }
        for &a in &longer {
            // What follows already costs nothing.
            let known = match matches!(origin(a), Origin::Any(_)) || self.is_universal(a) {
                true => of(&ways.from, a),
                false => continue,
            };
            for &b in shorter.iter().filter(|b| !known.contains(b)) {
                let is_demand = match (origin(a), origin(b)) {
                    (Origin::Any(level), Origin::Open(of)) => of < level,
                    // It would have to outlive all.
                    (_, Origin::Any(_)) => true,
                    _ => self.is_universal(b),
                };
                // It can outlive what is known to outlive the other one.
                if is_demand && !known.iter().any(|&l| self.is_known(l, b)) {
                    let is_slot = |l: Life| matches!(origin(l), Origin::Slot(_) | Origin::Outer(_));
                    let is_of_signature = is_slot(a) || is_slot(b);
                    price.cost = price.cost.max(match is_of_signature {
                        true => Cost::Demand,
                        false => Cost::Error,
                    });
                    if is_of_signature {
                        price.of_signature.push((a, b));
                    }
                }
            }
        }
    }
}
