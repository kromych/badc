//! The expansions of macros in a program, each in the one that has its invocation.

use alloc::vec::Vec;
use core::cell::RefCell;

/// An expansion of a macro. The default is the text of the program, which no macro has made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ExpansionId(u32);

impl ExpansionId {
    /// Its number behind the first `before` ones; 0 for the text of the program.
    pub fn after(self, before: u32) -> u32 {
        self.0.saturating_sub(before)
    }

    /// The one with the number `n` behind this one, or for 0 the text of the program.
    pub fn nth_after(self, n: u32) -> Self {
        match n {
            0 => Self::default(),
            _ => Self(self.0 + n),
        }
    }
}

/// For each expansion, the one that it is in.
#[derive(Debug, Default)]
pub struct Expansions(RefCell<Vec<ExpansionId>>);

impl Expansions {
    /// A new expansion, of an invocation in `outer`.
    pub fn add(&self, outer: ExpansionId) -> ExpansionId {
        let mut all = self.0.borrow_mut();
        all.push(outer);
        ExpansionId(all.len() as u32)
    }

    pub fn count(&self) -> u32 {
        self.0.borrow().len() as u32
    }

    /// The expansions behind the first `before` ones, each by the number behind those of the one
    /// that it is in.
    pub fn after(&self, before: u32) -> Vec<u32> {
        let all = self.0.borrow();
        all[before as usize..]
            .iter()
            .map(|outer| outer.after(before))
            .collect()
    }

    /// Adds what `after` has given for others. The result is the last one before them.
    pub fn append(&self, outers: impl Iterator<Item = u32>) -> ExpansionId {
        let mut all = self.0.borrow_mut();
        let last = ExpansionId(all.len() as u32);
        all.extend(outers.map(|n| last.nth_after(n)));
        last
    }

    /// Removes the expansions behind the first `count` ones.
    pub fn truncate(&self, count: u32) {
        self.0.borrow_mut().truncate(count as usize);
    }

    /// Whether `inner` is `outer` or in it.
    pub fn is_inside(&self, mut inner: ExpansionId, outer: ExpansionId) -> bool {
        let all = self.0.borrow();
        // One in another has the greater number.
        while inner > outer {
            inner = all[inner.0 as usize - 1];
        }
        inner == outer
    }

    /// Whether a name that the expansion `declared` has hides the same name of `other` from a
    /// use in `used` (Reference, `names.resolution.expansion.macros.ambiguity`).
    pub fn hides(&self, declared: ExpansionId, other: ExpansionId, used: ExpansionId) -> bool {
        self.is_inside(used, declared) || self.is_inside(other, declared)
    }
}

#[cfg(test)]
mod tests {
    use super::{ExpansionId, Expansions};

    #[test]
    fn nesting() {
        let (all, text) = (Expansions::default(), ExpansionId::default());
        let a = all.add(text);
        let b = all.add(text);
        let in_a = all.add(a);
        let deep = all.add(in_a);
        for (inner, outer) in [(a, text), (a, a), (deep, a), (deep, in_a), (deep, text)] {
            assert!(all.is_inside(inner, outer));
        }
        for (inner, outer) in [(text, a), (a, b), (deep, b), (in_a, deep)] {
            assert!(!all.is_inside(inner, outer));
        }
    }
}
