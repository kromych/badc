//! C3 language frontend lowering directly onto `badc`'s SSA middle-end and native backends.
//!
//! Runs under `no_std + alloc` (`--no-default-features --features c3`) as well as with `full`.

pub mod diag;
pub mod lexer;
pub mod span;
pub mod token;

pub use diag::{C3Error, Phase};
pub use span::{LineCol, LineMap, Span};

#[cfg(test)]
mod tests;
