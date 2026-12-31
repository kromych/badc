//! What the variables of a coroutine hold where the stretches of its body begin and end.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::state::{Act, Ranges, Stretch};
use crate::hash::HashMap;
use crate::rust::hir::{CleanupId, HirCleanup, HirExprKind};
use crate::rust::sema::reach::Bits;
use crate::rust::types::Places;

/// The variables with a property at the start and at the end of each stretch.
struct Sets {
    starts: Vec<Bits>,
    ends: Vec<Bits>,
}

pub(super) struct Flow {
    /// A path from there uses the value.
    used: Sets,
    /// Something can have the address.
    lent: Sets,
    /// What each cleanup uses, and what those use that follow it.
    cleanups: Vec<Bits>,
    /// The variables that a flag guards, and where the flag can be true.
    guarded: Bits,
    there: Sets,
}

impl Sets {
    /// Those that the stretches begin or stop to have, in the order in which `acts` gives what
    /// happens in one.
    fn changed(
        stretches: &[Stretch],
        [begin, stop]: [Act; 2],
        is_backward: bool,
    ) -> (Vec<Bits>, Vec<Bits>) {
        let of = |s: &Stretch| {
            let (mut begun, mut stopped) = (Bits::default(), Bits::default());
            let mut visit = |&(_, id, act): &(u32, _, Act)| {
                let crate::rust::hir::LocalId(id) = id;
                if act == begin {
                    begun.insert(id);
                    stopped.remove(id);
                } else if act == stop {
                    stopped.insert(id);
                    begun.remove(id);
                }
            };
            match is_backward {
                true => s.acts.iter().rev().for_each(&mut visit),
                false => s.acts.iter().for_each(&mut visit),
            }
            (begun, stopped)
        };
        stretches.iter().map(of).unzip()
    }

    fn used(stretches: &[Stretch]) -> Self {
        let (mut starts, set) = Self::changed(stretches, [Act::Use, Act::Set], true);
        let mut ends: Vec<Bits> = stretches.iter().map(|_| Bits::default()).collect();
        let mut is_new = true;
        while core::mem::take(&mut is_new) {
            for (i, s) in stretches.iter().enumerate().rev() {
                for &next in &s.next {
                    is_new |= ends[i].add(&starts[next], None);
                }
                starts[i].add(&ends[i], Some(&set[i]));
            }
        }
        Self { starts, ends }
    }

    /// Where a variable can have what `acts` give and take. Those in `first` begin with it.
    fn forward(stretches: &[Stretch], acts: [Act; 2], first: Bits) -> Self {
        let (mut ends, over) = Self::changed(stretches, acts, false);
        let mut starts: Vec<Bits> = stretches.iter().map(|_| Bits::default()).collect();
        starts.iter_mut().take(1).for_each(|s| *s = first.clone());
        let mut is_new = true;
        while core::mem::take(&mut is_new) {
            for (i, s) in stretches.iter().enumerate() {
                ends[i].add(&starts[i], Some(&over[i]));
                for &next in &s.next {
                    is_new |= starts[next].add(&ends[i], None);
                }
            }
        }
        Self { starts, ends }
    }
}

impl Flow {
    pub fn of(
        stretches: &[Stretch],
        cleanups: &[HirCleanup],
        guarded: impl Iterator<Item = u32>,
    ) -> Self {
        let mut uses: Vec<Bits> = Vec::with_capacity(cleanups.len());
        for cleanup in cleanups {
            let (mut of, mut own) = (Bits::default(), Vec::new());
            cleanup.block.any(&mut |e| {
                match &e.kind {
                    HirExprKind::Local(id) => _ = of.insert(id.0),
                    HirExprKind::Match(m) => {
                        own.extend(m.arms.iter().flat_map(|a| a.pat.variables()));
                    }
                    _ => {}
                }
                false
            });
            own.into_iter().for_each(|id| of.remove(id.0));
            // One that follows another one was made before it.
            if let Some(outer) = cleanup.outer {
                of.add(&uses[outer.0 as usize], None);
            }
            uses.push(of);
        }
        let mut all = Bits::default();
        guarded.for_each(|id| _ = all.insert(id));
        Self {
            used: Sets::used(stretches),
            lent: Sets::forward(stretches, [Act::Lend, Act::End], Bits::default()),
            cleanups: uses,
            there: Sets::forward(stretches, [Act::There, Act::Gone], all.clone()),
            guarded: all,
        }
    }

    /// The variables that have no value at the end of the stretch `i`. No use of one runs before
    /// it gets one, as it would be behind the flag.
    fn gone(&self, i: usize) -> Bits {
        let mut gone = Bits::default();
        gone.add(&self.guarded, Some(&self.there.ends[i]));
        gone
    }

    /// The variables that are needed at the ends of the stretches in `waits`, each with the
    /// cleanup in force there.
    pub fn kept(&self, waits: &[(usize, Option<CleanupId>)]) -> Bits {
        let mut kept = Bits::default();
        for (i, cleanup) in waits {
            let gone = self.gone(*i);
            kept.add(&self.used.ends[*i], Some(&gone));
            kept.add(&self.lent.ends[*i], None);
            if let Some(id) = cleanup {
                kept.add(&self.cleanups[id.0 as usize], Some(&gone));
            }
        }
        kept
    }

    /// Where the `wanted` variables are needed. They get values at the places in `needed`, and
    /// `in_force` has the cleanups, each from a place on.
    pub fn places(
        &self,
        mut needed: Vec<Ranges>,
        stretches: &[Stretch],
        in_force: &[(Option<CleanupId>, u32)],
        wanted: &Bits,
    ) -> Vec<Places> {
        let mut open: Vec<Option<u32>> = alloc::vec![None; needed.len()];
        let there = self.ranges_there(stretches);
        let mut add = |id: u32, from: u32, to: u32| {
            if from <= to && wanted.has(id) {
                needed[id as usize].push((from, to));
            }
        };
        for (i, s) in stretches.iter().enumerate() {
            let gone = self.gone(i);
            for id in self.used.ends[i].iter().filter(|&id| !gone.has(id)) {
                open[id as usize] = Some(s.last);
            }
            for &(at, id, act) in s.acts.iter().rev() {
                let to = &mut open[id.0 as usize];
                match act {
                    Act::Use => _ = to.get_or_insert(at),
                    Act::Set => to.take().into_iter().for_each(|to| add(id.0, at, to)),
                    Act::Lend | Act::End | Act::There | Act::Gone => {}
                }
            }
            for id in self.used.starts[i].iter() {
                let to = open[id as usize].take();
                to.into_iter().for_each(|to| add(id, s.first, to));
            }
            for id in self.lent.starts[i].iter() {
                open[id as usize] = Some(s.first);
            }
            for &(at, id, act) in &s.acts {
                let from = &mut open[id.0 as usize];
                match act {
                    Act::Lend => _ = from.get_or_insert(at),
                    Act::End => from.take().into_iter().for_each(|from| add(id.0, from, at)),
                    Act::Use | Act::Set | Act::There | Act::Gone => {}
                }
            }
            for id in self.lent.ends[i].iter() {
                let from = open[id as usize].take();
                from.into_iter().for_each(|from| add(id, from, s.last));
            }
        }
        let last = stretches.last().map_or(0, |s| s.last);
        for (i, (cleanup, from)) in in_force.iter().enumerate() {
            let to = in_force.get(i + 1).map_or(last, |next| next.1 - 1);
            let uses = cleanup
                .iter()
                .flat_map(|id| self.cleanups[id.0 as usize].iter());
            for id in uses {
                let Some(there) = there.get(&id) else {
                    add(id, *from, to);
                    continue;
                };
                let first = there.partition_point(|r| r.1 < *from);
                let within = there[first..].iter().take_while(|r| r.0 <= to);
                within.for_each(|r| add(id, r.0.max(*from), r.1.min(to)));
            }
        }
        needed.into_iter().map(Places::from).collect()
    }

    /// The parts of the text in which each guarded variable can have a value.
    fn ranges_there(&self, stretches: &[Stretch]) -> HashMap<u32, Ranges> {
        let mut ranges: HashMap<u32, Ranges> =
            self.guarded.iter().map(|id| (id, Vec::new())).collect();
        let mut add = |id: u32, from: u32, to: u32| {
            let of = ranges.entry(id).or_default();
            match of.last_mut() {
                Some(last) if from <= last.1 + 1 => last.1 = last.1.max(to),
                _ => of.push((from, to)),
            }
        };
        let mut open: BTreeMap<u32, u32> = BTreeMap::new();
        for (i, s) in stretches.iter().enumerate() {
            open.extend(self.there.starts[i].iter().map(|id| (id, s.first)));
            for &(at, id, act) in &s.acts {
                match act {
                    Act::There => _ = open.entry(id.0).or_insert(at),
                    Act::Gone => open
                        .remove(&id.0)
                        .into_iter()
                        .for_each(|from| add(id.0, from, at)),
                    Act::Use | Act::Set | Act::Lend | Act::End => {}
                }
            }
            let open = core::mem::take(&mut open).into_iter();
            open.for_each(|(id, from)| add(id, from, s.last));
        }
        ranges
    }
}
