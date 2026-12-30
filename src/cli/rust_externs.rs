//! The crates of `--extern` options, by the numbers of the options: which of them can use which
//! others, and in which order they are parsed.

use std::collections::{BTreeMap, BTreeSet};

use badc::rust::span::Edition;

use super::args::Cli;
use super::rust_crates::crate_names;

pub(super) struct Externs {
    /// Those that each one can use. All of them come before it.
    uses: Vec<Vec<usize>>,
    has_macros: Vec<bool>,
}

impl Externs {
    /// `macros` are the names of the crates with procedural macros.
    pub(super) fn new(cli: &Cli, macros: &BTreeSet<&str>) -> Self {
        let externs = &cli.front.rust.externs;
        let numbers = (0..).zip(externs).map(|(i, (name, _))| (name.as_str(), i));
        let numbers: BTreeMap<&str, usize> = numbers.collect();
        let uses_of = |(i, (name, _)): (usize, &(String, String))| {
            let names = crate_names(cli, name);
            // Without a list a crate can use each one before it.
            if !names.is_complete {
                return (0..i).collect();
            }
            let used = names.known.values();
            let used = used.filter_map(|used| numbers.get(used.as_str()).copied());
            used.filter(|&used| used < i).collect()
        };
        let has_macros = externs
            .iter()
            .map(|(name, _)| macros.contains(name.as_str()));
        Self {
            uses: externs.iter().enumerate().map(uses_of).collect(),
            has_macros: has_macros.collect(),
        }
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
    use super::Externs;

    /// Crates with these uses, of which those at `macros` have procedural macros.
    fn crates(uses: &[&[usize]], macros: &[usize]) -> Externs {
        Externs {
            uses: uses.iter().map(|uses| uses.to_vec()).collect(),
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
}
