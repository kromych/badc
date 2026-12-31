//! The lints that badc has: those of the reference compiler that are errors by default and show
//! that a program does something else than what it says.

/// A lint, which is an error where no attribute allows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lint {
    /// A binding in a pattern that has the name of a variant, and so matches everything.
    BindingsWithVariantName,
    /// A constant whose evaluation takes very long.
    LongRunningConstEval,
    /// A literal that its type cuts off.
    OverflowingLiterals,
}

impl Lint {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "bindings_with_variant_name" => Self::BindingsWithVariantName,
            "long_running_const_eval" => Self::LongRunningConstEval,
            "overflowing_literals" => Self::OverflowingLiterals,
            _ => return None,
        })
    }
}

/// The lints that a crate allows somewhere. It has none of them anywhere then: there are no
/// warnings that could tell what an attribute with a smaller scope leaves.
#[derive(Debug, Clone, Copy, Default)]
pub struct AllowedLints(u8);

impl AllowedLints {
    pub(super) fn bits(self) -> u8 {
        self.0
    }

    pub(super) fn of_bits(bits: u8) -> Self {
        Self(bits)
    }

    pub fn with(self, lint: Lint) -> Self {
        Self(self.0 | 1 << lint as u8)
    }

    /// What the crate allows when another one uses it. As with Cargo, lints are for those who
    /// change a crate. A constant that is never known is an error for everyone.
    pub fn of_dependency(self) -> Self {
        let own = [Lint::BindingsWithVariantName, Lint::OverflowingLiterals];
        own.into_iter().fold(self, Self::with)
    }

    pub fn has(self, lint: Lint) -> bool {
        self.0 & 1 << lint as u8 != 0
    }
}
