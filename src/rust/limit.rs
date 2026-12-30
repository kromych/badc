//! The limit for what the compiler does at compile time and need not end.

use alloc::string::String;

use super::attr::Attr;
use super::diag::{Phase, RustError};
use super::span::Span;

/// How deep such operations can nest: the expansion of macros, dereferences, bounds that need
/// others, and calls in constants. Each crate can set it with the attribute `recursion_limit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecursionLimit(u32);

impl Default for RecursionLimit {
    fn default() -> Self {
        Self(128)
    }
}

impl RecursionLimit {
    pub(super) fn number(self) -> u32 {
        self.0
    }

    pub(super) fn of_number(n: u32) -> Self {
        Self(n)
    }

    /// The stack of the compiler has no room for more.
    const MAX: u32 = 4096;

    /// The limit that the attributes of a crate set. The first one counts.
    pub fn of(attrs: &[Attr]) -> Result<Self, RustError> {
        let is_it = |a: &&Attr| a.path == ["recursion_limit"];
        let Some(attr) = attrs.iter().find(is_it) else {
            return Ok(Self::default());
        };
        let Some(text) = attr.args.text() else {
            return Err(error(
                attr.at,
                "malformed `recursion_limit` attribute input",
            ));
        };
        // No program needs to know by how much a number is too large.
        let number = text.parse::<u64>();
        let number = number.map_err(|_| error(attr.span, "`limit` must be a non-negative integer"));
        Ok(Self(number?.min(u64::from(Self::MAX)) as u32))
    }

    pub fn allows(self, depth: usize) -> bool {
        depth <= self.0 as usize
    }
}

fn error(span: Span, message: &str) -> RustError {
    RustError::new(Phase::Parse, span, String::from(message))
}
