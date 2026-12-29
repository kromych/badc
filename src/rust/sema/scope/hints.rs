//! What a name could stand for that is not in scope: a name that is written nearly like it, or an
//! item that an import would bring into scope. Only messages use this.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Entry, Sema, Space, TypeName};
use crate::hash::HashSet;
use crate::rust::diag::RustError;
use crate::rust::span::Span;

/// The number of letters to change, to add, to leave out, or to exchange with the next one that
/// makes `b` of `a`.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut before = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() {
        let mut row = alloc::vec![i + 1];
        for j in 0..b.len() {
            let changed = last[j] + usize::from(a[i] != b[j]);
            let mut least = changed.min(last[j + 1] + 1).min(row[j] + 1);
            if i > 0 && j > 0 && a[i] == b[j - 1] && a[i - 1] == b[j] {
                least = least.min(before[j - 1] + 1);
            }
            row.push(least);
        }
        before = core::mem::replace(&mut last, row);
    }
    last[b.len()]
}

/// The one of `names` that is written most like `name`, unless more than a third of it differs.
/// The case of the letters does not count.
pub(crate) fn nearest(name: &str, names: impl IntoIterator<Item = String>) -> Option<String> {
    let limit = name.chars().count().max(3) / 3;
    let wanted = name.to_lowercase();
    let near = names.into_iter().filter_map(|other| {
        let distance = distance(&wanted, &other.to_lowercase());
        (other != name && distance <= limit).then_some((distance, other))
    });
    near.min().map(|(_, other)| other)
}

/// The names of types in other languages, and those of Rust.
const TYPES: [(&str, &str); 9] = [
    ("boolean", "bool"),
    ("byte", "u8"),
    ("double", "f64"),
    ("float", "f32"),
    ("int", "i32"),
    ("long", "i64"),
    ("short", "i16"),
    ("string", "String"),
    ("uint", "u32"),
];

/// The type of Rust for one that another language calls `name`.
pub(crate) fn type_for(name: &str) -> Option<&'static str> {
    let mut all = TYPES.into_iter();
    all.find(|(other, _)| *other == name).map(|(_, own)| own)
}

impl Sema {
    /// Adds to `error`, that `name` is not in scope in the module `from`, what could be meant:
    /// the items with this name that can be imported, or one of the names in scope or of `more`.
    /// Only what `fits` holds for can be meant.
    pub(crate) fn with_hint<T: Space>(
        &self,
        error: RustError,
        name: &str,
        from: usize,
        (fits, more): (fn(T) -> bool, Vec<String>),
    ) -> RustError {
        let imports = self.imports_of(name, from, fits);
        if let Some((kind, _)) = imports.first() {
            let paths = imports.iter().map(|(_, path)| format!("`use {path};`"));
            let paths: Vec<String> = paths.collect();
            let message = format!("consider importing the {kind}: {}", paths.join(" or "));
            return error.with_note(Span::DUMMY, message);
        }
        let known = self
            .names_seen_from::<T>(from, fits)
            .into_iter()
            .chain(more);
        match nearest(name, known) {
            Some(other) => {
                error.with_note(Span::DUMMY, format!("there is a similar name: `{other}`"))
            }
            None => error,
        }
    }

    /// The names that a plain path in the module `from` can begin with.
    fn names_seen_from<T: Space>(&self, from: usize, fits: fn(T) -> bool) -> Vec<String> {
        let mut modules = alloc::vec![from];
        let mut m = from;
        while let (true, Some(parent)) =
            (self.modules[m].is_transparent_scope, self.modules[m].parent)
        {
            m = parent;
            modules.push(m);
        }
        modules.extend(self.prelude_of(from));
        let names = modules.into_iter();
        names
            .flat_map(|m| self.usable::<T>(m, from))
            .filter(|(_, to)| fits(*to))
            .map(|(name, _)| name)
            .collect()
    }

    /// The names of the module `m` that the module `from` can use, in their order.
    fn usable<T: Space>(&self, m: usize, from: usize) -> Vec<(String, T)> {
        let table = T::table(&self.modules[m].names).iter();
        let usable = table.filter_map(|(&name, entry)| {
            let to = self.first_usable(entry, from)?;
            let name = self.tys.name(name);
            // Those of the compiler and of the library itself.
            let is_hidden = name.contains('$') || name.starts_with('_');
            (!is_hidden).then(|| (String::from(name), to))
        });
        let mut usable: Vec<(String, T)> = usable.collect();
        usable.sort_by(|a, b| a.0.cmp(&b.0));
        usable
    }

    fn first_usable<T: Space>(&self, entry: &Entry<T>, from: usize) -> Option<T> {
        let first = entry.visible().first()?;
        self.reaches(first.reach, from).then_some(first.to)
    }

    /// The shortest paths by which the module `from` can import something called `name` for which
    /// `is_it` holds, each with what it is.
    pub(crate) fn imports_of<T: Space>(
        &self,
        name: &str,
        from: usize,
        is_it: impl Fn(T) -> bool,
    ) -> Vec<(&'static str, String)> {
        let Some(symbol) = self.tys.find_symbol(name) else {
            return Vec::new();
        };
        let own = self.modules[from].crate_root;
        let others = ["std", "core"].into_iter();
        let mut others = others.filter_map(|n| Some((self.crate_named(n, from)?, n)));
        let roots = [(own, "crate")].into_iter().chain(others.next());
        let mut open: Vec<(usize, String)> = roots.map(|(m, n)| (m, n.into())).collect();
        let mut seen: HashSet<usize> = open.iter().map(|m| m.0).collect();
        let mut found = Vec::new();
        while found.is_empty() && !open.is_empty() {
            let mut inner = Vec::new();
            for (m, path) in open {
                let entry = T::table(&self.modules[m].names).get(&symbol);
                let to = entry.and_then(|e| self.first_usable(e, from));
                if let Some(to) = to.filter(|&to| is_it(to)) {
                    found.push((to.kind(self), format!("{path}::{name}")));
                }
                for (name, to) in self.usable::<TypeName>(m, from) {
                    // Another crate has its own root.
                    if let TypeName::Module(next) = to
                        && self.modules[next].crate_root == self.modules[m].crate_root
                        && seen.insert(next)
                    {
                        inner.push((next, format!("{path}::{name}")));
                    }
                }
            }
            open = inner;
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::String;

    use super::{distance, nearest};

    #[test]
    fn a_name_with_a_slip_is_near() {
        assert_eq!(distance("colect", "collect"), 1);
        assert_eq!(distance("pirntln", "println"), 1);
        assert_eq!(distance("", "abc"), 3);
        let names = ["count", "total", "Tally"].map(String::from);
        let near = |name| nearest(name, names.clone());
        assert_eq!(near("cuont").as_deref(), Some("count"));
        assert_eq!(near("tally").as_deref(), Some("Tally"));
        assert_eq!(near("sum"), None);
    }
}
