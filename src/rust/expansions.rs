//! The expansions of macros in a program, each in the one that has its invocation.

use alloc::vec::Vec;
use core::cell::RefCell;

/// An expansion of a macro. The default is the text of the program, which no macro has made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ExpansionId(u32);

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
