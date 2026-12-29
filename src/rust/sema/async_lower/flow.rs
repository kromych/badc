//! What the variables of a coroutine hold where the stretches of its body begin and end.

use alloc::vec::Vec;

use super::state::{Act, Ranges, Stretch};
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

    fn lent(stretches: &[Stretch]) -> Self {
        let (mut ends, over) = Self::changed(stretches, [Act::Lend, Act::End], false);
        let mut starts: Vec<Bits> = stretches.iter().map(|_| Bits::default()).collect();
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
    pub fn of(stretches: &[Stretch], cleanups: &[HirCleanup]) -> Self {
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
        Self {
            used: Sets::used(stretches),
            lent: Sets::lent(stretches),
            cleanups: uses,
        }
    }

    /// The variables that are needed at the ends of the stretches in `waits`, each with the
    /// cleanup in force there.
    pub fn kept(&self, waits: &[(usize, Option<CleanupId>)]) -> Bits {
        let mut kept = Bits::default();
        for (i, cleanup) in waits {
            kept.add(&self.used.ends[*i], None);
            kept.add(&self.lent.ends[*i], None);
            if let Some(id) = cleanup {
                kept.add(&self.cleanups[id.0 as usize], None);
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
        let mut add = |id: u32, from: u32, to: u32| {
            if from <= to && wanted.has(id) {
                needed[id as usize].push((from, to));
            }
        };
        for (i, s) in stretches.iter().enumerate() {
            for id in self.used.ends[i].iter() {
                open[id as usize] = Some(s.last);
            }
            for &(at, id, act) in s.acts.iter().rev() {
                let to = &mut open[id.0 as usize];
                match act {
                    Act::Use => _ = to.get_or_insert(at),
                    Act::Set => to.take().into_iter().for_each(|to| add(id.0, at, to)),
                    Act::Lend | Act::End => {}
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
                    Act::Use | Act::Set => {}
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
            if let Some(id) = cleanup {
                let uses = self.cleanups[id.0 as usize].iter();
                uses.for_each(|id| add(id, *from, to));
            }
        }
        needed.into_iter().map(Places::from).collect()
    }
}
