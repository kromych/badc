//! The exact rule for a loan. The first look at it takes a flow between two lifetimes for one
//! that holds everywhere. Here a lifetime has a loan only behind the point at which it gets it:
//! what one branch returns is not lent in the others.

use alloc::vec::Vec;

use crate::hash::HashMap;

use super::Borrows;
use super::solve::Solver;

/// With more lifetimes than that, the first look decides.
const MAX_LIFETIMES: usize = 512;
/// The same for the number of bits that the states of all points would have.
const MAX_BITS: usize = 1 << 30;

/// Sets of the lifetimes that a loan can reach, and pairs of them, one row for each first one.
#[derive(Clone, PartialEq, Eq)]
struct State {
    /// Those that have the loan.
    has: Vec<u64>,
    /// The second one of a pair has all loans of the first one.
    flows: Vec<u64>,
}

struct Rows {
    count: usize,
    width: usize,
}

impl Rows {
    fn row(&self, i: usize) -> core::ops::Range<usize> {
        i * self.width..(i + 1) * self.width
    }

    fn bits(row: &[u64]) -> impl Iterator<Item = usize> + '_ {
        row.iter().enumerate().flat_map(|(i, &word)| {
            let mut word = word;
            core::iter::from_fn(move || {
                let bit = (word != 0).then(|| word.trailing_zeros() as usize)?;
                word &= word - 1;
                Some(i * 64 + bit)
            })
        })
    }

    /// Adds the pairs that follow from others.
    fn close(&self, flows: &mut [u64]) {
        for via in 0..self.count {
            let through = flows[self.row(via)].to_vec();
            for from in 0..self.count {
                let row = self.row(from);
                if flows[row.start + via / 64] >> (via % 64) & 1 != 0 {
                    for (a, b) in flows[row].iter_mut().zip(&through) {
                        *a |= b;
                    }
                }
            }
        }
    }

    /// Gives the loans of each lifetime to those that it flows into.
    fn spread(&self, state: &mut State) {
        let mut has = state.has.clone();
        for i in Self::bits(&state.has) {
            for (a, b) in has.iter_mut().zip(&state.flows[self.row(i)]) {
                *a |= b;
            }
        }
        state.has = has;
    }
}

fn set(bits: &mut [u64], i: usize) -> bool {
    let (word, bit) = (&mut bits[i / 64], 1 << (i % 64));
    let is_new = *word & bit == 0;
    *word |= bit;
    is_new
}

impl Borrows<'_, '_> {
    /// Keeps those of the points `found` at which the loan `loan` is still needed, and those of
    /// `lost` after which it is: by a lifetime from outside, or by one of the variables `later`.
    /// The lifetimes `reached` can have it.
    pub(super) fn keep_needed(
        &mut self,
        solver: &mut Solver<'_>,
        loan: usize,
        reached: &[u32],
        (found, lost): (&mut Vec<u32>, &mut Vec<u32>),
        later: &[u32],
    ) {
        let rows = Rows {
            count: reached.len(),
            width: reached.len().div_ceil(64),
        };
        let points = solver.graph.len as usize;
        if rows.count > MAX_LIFETIMES || points * rows.count * rows.width * 64 > MAX_BITS {
            return;
        }
        let numbers: HashMap<u32, usize> = reached.iter().copied().zip(0..).collect();
        let start = solver.graph.start;
        // The flows by their points, and those that hold everywhere.
        let mut arise: HashMap<u32, Vec<(usize, usize)>> = HashMap::default();
        let mut always = alloc::vec![0u64; rows.count * rows.width];
        for (i, &life) in reached.iter().enumerate() {
            set(&mut always[rows.row(i)], i);
            for (to, flow) in solver.flows_from(life) {
                let to = numbers[&to];
                match self.lives.flows[flow as usize].cause.point {
                    Some(p) => arise.entry(p - start).or_default().push((i, to)),
                    None => {
                        set(&mut always[rows.row(i)], to);
                    }
                }
            }
        }
        rows.close(&mut always);
        let live = self.live_sets(solver, reached, &rows);
        let (own, at) = (0, self.loans[loan].at.0 - start);
        let mut states: Vec<Option<State>> = alloc::vec![None; points];
        states[0] = Some(State {
            has: alloc::vec![0; rows.width],
            flows: always.clone(),
        });
        let mut open = alloc::vec![0u32];
        let mut is_lost: Vec<u32> = Vec::new();
        while let Some(p) = open.pop() {
            let Some(mut state) = states[p as usize].clone() else {
                continue;
            };
            let mut has_new = false;
            for &(from, to) in arise.get(&p).into_iter().flatten() {
                has_new |= set(&mut state.flows[rows.row(from)], to);
            }
            if has_new {
                rows.close(&mut state.flows);
            }
            if p == at {
                set(&mut state.has, own);
            }
            rows.spread(&mut state);
            if p != at && self.is_ended_at(solver, p, loan) {
                state.has.iter_mut().for_each(|w| *w = 0);
            }
            if lost.contains(&p) && !is_lost.contains(&p) {
                let lives = Rows::bits(&state.has).map(|i| reached[i]);
                let is_held = |l: u32| {
                    self.is_universal(solver.life(l))
                        || later.iter().any(|&v| solver.is_dropped_with(v, l))
                };
                if lives.into_iter().any(is_held) {
                    is_lost.push(p);
                }
            }
            for k in solver.graph.next.edges_of(p) {
                let q = solver.graph.next.target(k);
                let live = &live[rows.row(q as usize)];
                // Only what can still be used counts.
                let mut next = State {
                    has: state.has.iter().zip(live).map(|(a, b)| a & b).collect(),
                    flows: always.clone(),
                };
                for i in Rows::bits(live) {
                    let row = rows.row(i);
                    let own = next.flows[row.clone()].iter_mut().zip(&state.flows[row]);
                    own.zip(live).for_each(|((a, b), l)| *a |= b & l);
                }
                let known = &mut states[q as usize];
                match known {
                    None => *known = Some(next),
                    Some(known) => {
                        let mut is_changed = false;
                        let words = known.has.iter_mut().chain(&mut known.flows);
                        for (a, b) in words.zip(next.has.iter().chain(&next.flows)) {
                            is_changed |= *b & !*a != 0;
                            *a |= b;
                        }
                        if !is_changed {
                            continue;
                        }
                    }
                }
                open.push(q);
            }
        }
        found.retain(|&p| {
            let state = states[p as usize].as_ref();
            state.is_some_and(|s| s.has.iter().any(|w| *w != 0))
        });
        lost.retain(|p| is_lost.contains(p));
    }

    /// For each point which of the lifetimes `reached` something has that can still be used.
    fn live_sets(&mut self, solver: &mut Solver<'_>, reached: &[u32], rows: &Rows) -> Vec<u64> {
        let points = solver.graph.len;
        let mut out = alloc::vec![0u64; points as usize * rows.width];
        for (i, &life) in reached.iter().enumerate() {
            if self.is_universal(solver.life(life)) {
                for p in 0..points as usize {
                    set(&mut out[rows.row(p)], i);
                }
                continue;
            }
            for holder in solver.holders_of(&[life]) {
                for p in solver.points_of(holder).iter() {
                    set(&mut out[rows.row(p as usize)], i);
                }
            }
        }
        out
    }
}
