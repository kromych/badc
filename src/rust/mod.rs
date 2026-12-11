//! Rust language frontend lowering directly onto `badc`'s SSA middle-end and native backends.

pub mod diag;
pub mod lexer;
pub mod span;
pub mod token;

pub use diag::{Phase, RustError};
pub use span::{LineCol, LineMap, Span};
