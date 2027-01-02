//! The crates of `--extern` options, by the numbers of the options: which of them can use which
//! others, and in which order they are parsed.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Condvar, Mutex, PoisonError};

use badc::rust::span::Edition;

use super::args::Cli;
use super::rust_crates::crate_names;
use super::rust_macros::lock;

pub(super) struct Externs {
    /// Those that each one can use. All of them come before it.
    uses: Vec<Vec<usize>>,
    /// Those that the crate to compile can use.
    used: Vec<usize>,
    /// Whether a program is needed for its macros.
    has_macros: Vec<bool>,
}

impl Externs {
    /// `macros` are the names of the crates with procedural macros.
    pub(super) fn new(cli: &Cli, macros: &BTreeSet<&str>) -> Self {
        let externs = &cli.front.rust.externs;
        let numbers = (0..).zip(externs).map(|(i, (name, _))| (name.as_str(), i));
        let numbers: BTreeMap<&str, usize> = numbers.collect();
        // Those that the crate `name` can use, before which come `before`.
        let uses_of = |name: &str, before: usize| {
            let names = crate_names(cli, name);
            // Without a list these are all of them.
            if !names.is_complete {
                return (0..before).collect();
            }
            let used = names.known.values();
            let used = used.filter_map(|used| numbers.get(used.as_str()).copied());
            used.filter(|&used| used < before).collect()
        };
        // A program that runs macros names nothing else, and is made of their crate itself.
        let own = cli.front.rust.runs_macros_of.as_deref();
        let own_number = own.and_then(|own| numbers.get(own));
        let is_macros = |name: &str| macros.contains(name) && own != Some(name);
        let names = externs.iter().map(|(name, _)| name.as_str());
        let uses = names.clone().enumerate();
        Self {
            uses: uses.map(|(i, name)| uses_of(name, i)).collect(),
            used: own_number.map_or_else(|| uses_of("", externs.len()), |&own| vec![own]),
            has_macros: names.map(is_macros).collect(),
        }
    }

    pub(super) fn has_macros(&self, i: usize) -> bool {
        self.has_macros[i]
    }

    /// The crate `i` and those that it can use, themselves or through others.
    pub(super) fn closure(&self, i: usize) -> BTreeSet<usize> {
        let mut found = BTreeSet::from([i]);
        let mut open = vec![i];
        while let Some(next) = open.pop() {
            let new = self.uses[next].iter().filter(|&&used| found.insert(used));
            open.extend(new);
        }
        found
    }

    /// The crates whose names the crate `i` can see: those that it can use, themselves or through
    /// others. What macros are made of is not seen through their crate.
    pub(super) fn seen_by(&self, i: usize) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        let mut open = vec![i];
        while let Some(next) = open.pop() {
            let new = self.uses[next].iter().filter(|&&used| found.insert(used));
            open.extend(new.filter(|&&used| !self.has_macros[used]));
        }
        found
    }

    /// Whether the compilation needs each crate if it has records of the macros of those with
    /// `is_recorded`. It does not need what only they are made of. Any other crate is needed even
    /// if nothing uses it, for its errors.
    pub(super) fn needs(&self, is_recorded: &[bool]) -> Vec<bool> {
        let all = 0..self.uses.len();
        let recorded = all.clone().filter(|&i| is_recorded[i]);
        let in_records: BTreeSet<usize> = recorded.flat_map(|i| self.closure(i)).collect();
        let mut open: Vec<usize> = all.filter(|i| !in_records.contains(i)).collect();
        open.extend(&self.used);
        let mut is_needed = vec![false; self.uses.len()];
        while let Some(i) = open.pop() {
            if !core::mem::replace(&mut is_needed[i], true) && !is_recorded[i] {
                open.extend(&self.uses[i]);
            }
        }
        is_needed
    }

    /// The order in which they are parsed. The programs for procedural macros are built while the
    /// parse goes on, and it waits when it needs one that is not ready. So a crate comes after
    /// those that need fewer builds one after another. Among the rest, what the macros are made
    /// of comes first, so that the builds begin.
    pub(super) fn order(&self) -> Vec<usize> {
        let mut builds = vec![0; self.uses.len()];
        for (i, uses) in self.uses.iter().enumerate() {
            let of_used = uses
                .iter()
                .map(|&j| builds[j] + usize::from(self.has_macros[j]));
            builds[i] = of_used.max().unwrap_or(0);
        }
        let mut is_in_macros = self.has_macros.clone();
        for (i, uses) in self.uses.iter().enumerate().rev() {
            if is_in_macros[i] {
                uses.iter().for_each(|&j| is_in_macros[j] = true);
            }
        }
        let mut order: Vec<usize> = (0..self.uses.len()).collect();
        order.sort_by_key(|&i| (builds[i], !is_in_macros[i]));
        order
    }
}

/// The crates that are left to parse. A crate comes after those that it can use.
pub(super) struct Queue {
    state: Mutex<State>,
    changed: Condvar,
    /// For each crate, those that can use it and are parsed.
    users: Vec<Vec<usize>>,
    /// The place of each crate in the order.
    places: Vec<usize>,
}

/// A crate that a thread parses. What waits for it is ready when the turn is over.
pub(super) struct Turn<'q> {
    queue: &'q Queue,
    pub(super) number: usize,
    /// Whether the crate has no errors. It stays unknown if the thread panics.
    is_right: Option<bool>,
}

struct State {
    /// Those that wait for no other one: the first one is that with the longest way to a crate
    /// that nothing uses, and among such the first in the order.
    ready: BTreeSet<(Reverse<usize>, usize, usize)>,
    /// For each crate, how many others it waits for.
    waits: Vec<usize>,
    running: usize,
    /// The place of the first crate with errors.
    failed: usize,
    ways: Vec<usize>,
}

impl Queue {
    /// `is_parsed` tells which crates are parsed, and `same_as` which earlier crate of the order
    /// one is the same as. Its users need that one.
    pub(super) fn new(
        externs: &Externs,
        order: &[usize],
        is_parsed: impl Fn(usize) -> bool,
        same_as: impl Fn(usize) -> Option<usize>,
    ) -> Self {
        let count = externs.uses.len();
        let (mut users, mut waits) = (vec![Vec::new(); count], vec![0; count]);
        let (mut places, mut ways) = (vec![0; count], vec![0; count]);
        for (place, &i) in order.iter().enumerate() {
            places[i] = place;
            if is_parsed(i) {
                let used = externs.uses[i]
                    .iter()
                    .copied()
                    .filter(|&used| is_parsed(used));
                let used = used.chain(same_as(i));
                used.clone().for_each(|used| users[used].push(i));
                waits[i] = used.count();
            }
        }
        for &i in order.iter().rev() {
            let behind = users[i].iter().map(|&user| ways[user] + 1);
            ways[i] = behind.max().unwrap_or(0);
        }
        let ready = order.iter().filter(|&&i| is_parsed(i) && waits[i] == 0);
        let state = State {
            ready: ready.map(|&i| (Reverse(ways[i]), places[i], i)).collect(),
            waits,
            running: 0,
            failed: usize::MAX,
            ways,
        };
        Self {
            state: Mutex::new(state),
            changed: Condvar::new(),
            users,
            places,
        }
    }

    /// The next crate to parse, or none if there is nothing left to do.
    pub(super) fn next(&self) -> Option<Turn<'_>> {
        let mut state = lock(&self.state);
        loop {
            // After an error, only the crates before it matter.
            let failed = state.failed;
            state.ready.retain(|&(_, place, _)| place < failed);
            if let Some((.., i)) = state.ready.pop_first() {
                state.running += 1;
                return Some(Turn {
                    queue: self,
                    number: i,
                    is_right: None,
                });
            }
            if state.running == 0 {
                return None;
            }
            let changed = self.changed.wait(state);
            state = changed.unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Leaves out all that is left.
    pub(super) fn stop(&self) {
        lock(&self.state).failed = 0;
        self.changed.notify_all();
    }
}

impl Turn<'_> {
    pub(super) fn end(mut self, is_right: bool) {
        self.is_right = Some(is_right);
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let queue = self.queue;
        let mut state = lock(&queue.state);
        state.running -= 1;
        match self.is_right {
            Some(true) => {
                for &user in &queue.users[self.number] {
                    state.waits[user] -= 1;
                    if state.waits[user] == 0 {
                        let way = Reverse(state.ways[user]);
                        state.ready.insert((way, queue.places[user], user));
                    }
                }
            }
            Some(false) => state.failed = state.failed.min(queue.places[self.number]),
            None => state.failed = 0,
        }
        queue.changed.notify_all();
    }
}

/// The names of the crates with procedural macros.
pub(super) fn macro_crates(cli: &Cli) -> BTreeSet<&str> {
    let is_macro_crate = |(name, path): &&(String, String)| {
        let text = std::fs::read_to_string(path);
        text.is_ok_and(|text| badc::rust::is_macro_crate(&text, edition_of(cli, name)))
    };
    let macros = cli.front.rust.externs.iter().filter(is_macro_crate);
    macros.map(|(name, _)| name.as_str()).collect()
}

/// The edition of the crate `name`.
pub(super) fn edition_of(cli: &Cli, name: &str) -> Edition {
    let mut editions = cli.front.rust.extern_editions.iter();
    let edition = editions.rfind(|(of, _)| of == name);
    edition.map(|e| e.1).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{Externs, Queue};

    /// Crates with these uses, of which those at `macros` have procedural macros. The crate to
    /// compile uses the last one.
    fn crates(uses: &[&[usize]], macros: &[usize]) -> Externs {
        Externs {
            uses: uses.iter().map(|uses| uses.to_vec()).collect(),
            used: Vec::from([uses.len() - 1]),
            has_macros: (0..uses.len()).map(|i| macros.contains(&i)).collect(),
        }
    }

    #[test]
    fn crates_are_parsed_in_the_order_of_the_builds_that_they_need() {
        // The macros of 2 are made of 1, and those of 5 are made of 4, which uses them.
        let uses: [&[usize]; 8] = [&[], &[], &[1], &[0], &[2], &[4], &[2, 3, 5], &[0]];
        let order = crates(&uses, &[2, 5]).order();
        assert_eq!(order, [1, 2, 0, 3, 7, 4, 5, 6]);
        for (at, &i) in order.iter().enumerate() {
            assert!(uses[i].iter().all(|used| order[..at].contains(used)));
        }
        assert_eq!(crates(&uses, &[]).order(), [0, 1, 2, 3, 4, 5, 6, 7]);
        // Crates without lists stay as they are given.
        assert_eq!(crates(&[&[], &[0], &[0, 1]], &[1]).order(), [0, 1, 2]);
    }

    #[test]
    fn a_crate_waits_for_those_that_it_uses() {
        let uses: [&[usize]; 6] = [&[], &[], &[1], &[0], &[2], &[3, 4]];
        let crates = crates(&uses, &[]);
        let order = crates.order();
        let queue = Queue::new(&crates, &order, |_| true, |_| None);
        let next = || queue.next().expect("a crate that is ready");
        // 1 has the longest way to a crate that nothing uses.
        let (one, zero) = (next(), next());
        assert_eq!([one.number, zero.number], [1, 0]);
        one.end(true);
        let two = next();
        assert_eq!(two.number, 2);
        zero.end(true);
        let three = next();
        assert_eq!(three.number, 3);
        three.end(true);
        two.end(true);
        for last in [4, 5] {
            let turn = next();
            assert_eq!(turn.number, last);
            turn.end(true);
        }
        assert!(queue.next().is_none());

        // 0 comes before 3, which has errors, and 4 behind it.
        let queue = Queue::new(&crates, &order, |i| i != 1, |_| None);
        let next = || queue.next().expect("a crate that is ready");
        let (zero, two) = (next(), next());
        assert_eq!([zero.number, two.number], [0, 2]);
        zero.end(true);
        let three = next();
        assert_eq!(three.number, 3);
        three.end(false);
        two.end(true);
        assert!(queue.next().is_none());
    }

    #[test]
    fn a_crate_that_is_the_same_as_another_one_waits_for_it() {
        let crates = crates(&[&[], &[], &[1]], &[]);
        let same_as = |i| (i == 1).then_some(0);
        let queue = Queue::new(&crates, &crates.order(), |_| true, same_as);
        for number in 0..3 {
            let turn = queue.next().expect("a crate that is ready");
            assert_eq!(turn.number, number);
            assert!(super::lock(&queue.state).ready.is_empty());
            turn.end(true);
        }
        assert!(queue.next().is_none());
    }

    #[test]
    fn a_thread_that_panics_leaves_none_waiting() {
        let crates = crates(&[&[], &[0]], &[]);
        let queue = Queue::new(&crates, &crates.order(), |_| true, |_| None);
        std::thread::scope(|scope| {
            let first = queue.next();
            let waits = scope.spawn(|| queue.next().is_none());
            let panics = scope.spawn(move || {
                let _turn = first;
                std::panic::resume_unwind(Box::new(()));
            });
            assert!(panics.join().is_err() && waits.join().unwrap());
        });
    }

    #[test]
    fn what_only_recorded_macros_are_made_of_is_not_needed() {
        // The macros of 3 are made of 0, 1, and 2, and those of 5 of 4, which uses them. The
        // program uses 8, which uses all macros and also 1. Nothing uses 7.
        let uses: [&[usize]; 9] = [&[], &[], &[0], &[1, 2], &[3], &[4], &[1, 3, 5], &[], &[6]];
        let crates = crates(&uses, &[3, 5]);
        let needed = |recorded: &[usize]| -> Vec<usize> {
            let is_recorded: Vec<bool> = (0..9).map(|i| recorded.contains(&i)).collect();
            let needs = crates.needs(&is_recorded);
            (0..9).filter(|&i| needs[i]).collect()
        };
        assert_eq!(needed(&[]), [0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(needed(&[3]), [1, 3, 4, 5, 6, 7, 8]);
        assert_eq!(needed(&[5]), [0, 1, 2, 3, 5, 6, 7, 8]);
        assert_eq!(needed(&[3, 5]), [1, 3, 5, 6, 7, 8]);
        assert_eq!(crates.closure(3), [0, 1, 2, 3].into());
        assert_eq!(crates.seen_by(8), [1, 3, 5, 6].into());
        assert_eq!(crates.seen_by(3), [0, 1, 2].into());
    }
}
