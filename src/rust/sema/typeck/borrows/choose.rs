//! An associated type or an `impl Trait` type can outlive a lifetime for several reasons: all
//! that it depends on does, or a bound tells it. Each reason is enough. Which one the body can
//! give is known once all its flows are.

use alloc::vec::Vec;

use super::super::ty::Ty;
use super::Borrows;
use super::closures::{Deferred, End};
use super::graph::Marks;
use super::lives::{At, Cause, Flow, Life, Lives, Origin};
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
                let is_bound = longer.is_bound() || shorter.is_bound();
                longer != shorter && longer != Life::STATIC && !is_bound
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
        if cause.at != At::Nowhere {
            self.choices.push(Choice { of, reasons, cause });
        }
    }
}

/// The flows of a body from each lifetime, and those to it.
struct Ways {
    from: Vec<Vec<u32>>,
    to: Vec<Vec<u32>>,
    marks: Marks,
    /// Whether the lifetime is the one of a loan.
    is_lent: Vec<bool>,
}

/// The direction in which to follow the flows.
#[derive(Clone, Copy)]
enum Side {
    Shorter,
    Longer,
}

impl Ways {
    fn add(&mut self, longer: u32, shorter: u32) {
        self.from[longer as usize].push(shorter);
        self.to[shorter as usize].push(longer);
    }

    /// Takes back the last [`Self::add`], which was for these lifetimes.
    fn remove(&mut self, longer: u32, shorter: u32) {
        self.from[longer as usize].pop();
        self.to[shorter as usize].pop();
    }

    /// All that can be reached from `first`, which is what has a mark then. What is behind a
    /// lifetime for which `is_end` holds is not looked at.
    fn reached(&mut self, side: Side, first: u32, is_end: &dyn Fn(u32) -> bool) -> Vec<u32> {
        let links = match side {
            Side::Shorter => &self.from,
            Side::Longer => &self.to,
        };
        self.marks.clear();
        self.marks.mark(first);
        let mut out = alloc::vec![first];
        let mut next = 0;
        while let Some(&at) = out.get(next) {
            next += 1;
            if is_end(at) {
                continue;
            }
            let new = links[at as usize].iter().copied();
            out.extend(new.filter(|&to| self.marks.mark(to)));
        }
        out
    }
}

/// The reasons that choices take, one after the other.
#[derive(Default)]
struct Decisions {
    /// The numbers of the choices, each with that of its reason.
    taken: Vec<(usize, usize)>,
    deferred: Vec<Deferred>,
    /// The first choice for which every reason contradicts the declarations.
    failed: Option<usize>,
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
        if choices.is_empty() {
            return Vec::new();
        }
        let count = solver.count();
        let none = alloc::vec![Vec::new(); count];
        let mut ways = Ways {
            from: none.clone(),
            to: none,
            marks: Marks::new(count),
            is_lent: alloc::vec![false; count],
        };
        for loan in &self.loans {
            ways.is_lent[solver.number(loan.life) as usize] = true;
        }
        for f in &self.lives.flows {
            ways.add(solver.number(f.longer), solver.number(f.shorter));
        }
        let mut order: Vec<usize> = (0..choices.len()).collect();
        let mut found = self.decide(solver, &mut ways, &choices, &order, false);
        // What another one has taken can contradict the only reason that is left for a choice.
        let mut failed = found.failed;
        let mut earlier = 0;
        while let Some(at) = failed.and_then(|n| order[earlier..].iter().position(|&o| o == n)) {
            order[..=earlier + at].rotate_right(1);
            earlier += 1;
            let next = self.decide(solver, &mut ways, &choices, &order, true);
            failed = next.failed;
            if failed.is_none() {
                found = next;
            }
        }
        for (choice, reason) in found.taken {
            let Choice { of, reasons, cause } = &choices[choice];
            let flows = reasons[reason].iter().map(|&(longer, shorter)| Flow {
                longer,
                shorter,
                cause: *cause,
                alias: *of,
            });
            self.lives.flows.extend(flows);
        }
        found.deferred
    }

    /// Goes through the choices in this order, or only up to the first one that fails if
    /// `until_failed`. `ways` are as before then.
    fn decide(
        &self,
        solver: &Solver<'_>,
        ways: &mut Ways,
        choices: &[Choice],
        order: &[usize],
        until_failed: bool,
    ) -> Decisions {
        let mut found = Decisions::default();
        for &number in order {
            let Choice { of, reasons, cause } = &choices[number];
            let prices = reasons.iter().map(|r| self.price(solver, ways, r));
            let prices: Vec<Price> = prices.collect();
            let Some(least) = (0..reasons.len()).min_by_key(|&i| prices[i].cost) else {
                continue;
            };
            if prices[least].cost == Cost::Demand {
                let open = prices.iter().filter(|p| p.cost == Cost::Demand);
                let ends = |&(a, b): &(Life, Life)| (self.end_of(a), self.end_of(b));
                let reasons = open.map(|p| p.of_signature.iter().map(ends).collect());
                let reasons: Vec<Vec<(End, End)>> = reasons.collect();
                if reasons.len() > 1 {
                    let (of, span) = (*of, cause.span);
                    found.deferred.push(Deferred { of, reasons, span });
                    continue;
                }
            }
            if prices[least].cost == Cost::Error && found.failed.is_none() {
                found.failed = Some(number);
                if until_failed {
                    break;
                }
            }
            for &(longer, shorter) in &reasons[least] {
                ways.add(solver.number(longer), solver.number(shorter));
            }
            found.taken.push((number, least));
        }
        for &(number, reason) in found.taken.iter().rev() {
            for &(longer, shorter) in choices[number].reasons[reason].iter().rev() {
                ways.remove(solver.number(longer), solver.number(shorter));
            }
        }
        found
    }

    fn price(&self, solver: &Solver<'_>, ways: &mut Ways, reason: &Reason) -> Price {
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
        ways: &mut Ways,
        (longer, shorter): (Life, Life),
        price: &mut Price,
    ) {
        let origin = |l: Life| self.lives.origins[l.index()];
        // What a lifetime of a binder demands is a matter of its own.
        let is_end = |n: u32| matches!(origin(solver.life(n)), Origin::Any(_));
        let longer = ways.reached(Side::Longer, solver.number(longer), &is_end);
        let shorter = ways.reached(Side::Shorter, solver.number(shorter), &is_end);
        if longer.iter().any(|&l| ways.is_lent[l as usize]) {
            price.cost = price.cost.max(Cost::Loans);
        }
        for a in longer {
            let number = a;
            let a = solver.life(a);
            if !matches!(origin(a), Origin::Any(_)) && !self.is_universal(a) {
                continue;
            }
            // What follows already costs nothing.
            let known = ways.reached(Side::Shorter, number, &is_end);
            for &below in shorter.iter().filter(|b| !ways.marks.has(**b)) {
                let b = solver.life(below);
                let is_demand = match (origin(a), origin(b)) {
                    (Origin::Any(level), Origin::Open(of)) => of < level,
                    // It would have to outlive all.
                    (_, Origin::Any(_)) => true,
                    _ => self.is_universal(b),
                };
                // It can outlive what is known to outlive the other one, or have to by the reason.
                let is_met = || {
                    let tells = |l: Life| self.is_known(l, b) && !self.is_known(b, l);
                    known.iter().any(|&l| self.is_known(solver.life(l), b))
                        || shorter.iter().any(|&l| tells(solver.life(l)))
                };
                if is_demand && !is_met() {
                    let is_slot = |l: Life| matches!(origin(l), Origin::Slot(_) | Origin::Outer(_));
                    let is_any = |l: Life| matches!(origin(l), Origin::Any(_));
                    // Nothing outside of a binder is as short as each of its lifetimes.
                    let is_of_signature = !is_any(a) && (is_slot(a) || is_slot(b));
                    price.cost = price.cost.max(match is_of_signature {
                        true => Cost::Demand,
                        false => Cost::Error,
                    });
                    if is_of_signature {
                        // Only `'static` outlives all of them.
                        let least = if is_any(b) { Life::STATIC } else { b };
                        price.of_signature.push((a, least));
                    }
                }
            }
        }
    }
}
