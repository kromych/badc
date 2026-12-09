//! Zig language frontend lowering directly onto `badc`'s SSA middle-end and native backends.
//!
//! Pipeline:
//! `source -> lexer::lex -> parser::parse -> sema::analyze -> irgen::lower_to_program -> badc::Program`
//!
//! Runs under `no_std + alloc` (`--no-default-features --features zig`) as well as with `full`.

pub mod ast;
pub mod diag;
pub mod hir;
pub mod lexer;
pub mod parser;
pub mod sema;
pub mod span;
pub mod token;
pub mod types;

pub use diag::{Phase, ZigError};
pub use parser::parse;
pub use sema::{BuildMode, SemaConfig, SourceFile, analyze};
pub use span::{LineCol, LineMap, Span};
pub use types::FileId;
