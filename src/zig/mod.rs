//! Zig language frontend lowering directly onto `badc`'s SSA middle-end and native backends.
//!
//! Pipeline:
//! `source -> lexer::lex -> parser::parse -> sema::analyze -> irgen::lower_to_program -> badc::Program`
//!
//! Runs under `no_std + alloc` (`--no-default-features --features zig`) as well as with `full`.

pub mod diag;
pub mod lexer;
pub mod span;
pub mod token;

pub use diag::{Phase, ZigError};
pub use span::{LineCol, LineMap, Span};
