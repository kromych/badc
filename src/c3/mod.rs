//! C3 language frontend lowering directly onto `badc`'s SSA middle-end and native backends.
//!
//! Runs under `no_std + alloc` (`--no-default-features --features c3`) as well as with `full`.

pub mod ast;
pub mod diag;
pub mod dump;
pub mod float16;
pub mod hir;
pub mod lexer;
pub mod parser;
pub mod sema;
pub mod span;
pub mod stdlib;
pub mod token;
pub mod types;

pub use diag::{C3Error, Phase};
pub use dump::dump_file;
pub use parser::parse;
pub use sema::{SemaConfig, SourceUnit, analyze_units, analyze_units_with_config};
pub use span::{LineCol, LineMap, Span};
pub use stdlib::{
    collect_unit_embeds, collect_unit_imports, is_stdlib_module, resolve_stdlib_units,
};

#[cfg(test)]
mod tests;
