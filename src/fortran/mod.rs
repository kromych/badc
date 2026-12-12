//! Fortran 90 (and Fortran 77) language frontend lowering directly onto `badc`'s
//! SSA middle-end and native backends.
//!
//! Pipeline:
//! `source -> preprocess -> lexer::lex -> parser::parse -> sema::analyze_units -> irgen::lower_to_program -> badc::Program`
//!
//! Runs under `no_std + alloc` (`--no-default-features --features fortran`) as well as with `full`.

pub mod diag;
pub mod lexer;
pub mod preprocess;
pub mod span;
pub mod token;

pub use diag::{FortranError, Phase};
pub use preprocess::{PreprocessOptions, collect_include_names, preprocess};
pub use span::{LineCol, LineMap, Span};
pub use token::SourceForm;

#[cfg(test)]
mod tests;
