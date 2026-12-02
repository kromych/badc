//! C3 language frontend lowering directly onto `badc`'s SSA middle-end and native backends.
//!
//! Pipeline:
//! `source -> lexer::lex -> parser::parse -> sema::analyze_units -> irgen::lower_to_program -> badc::Program`
//!
//! Runs under `no_std + alloc` (`--no-default-features --features c3c`) as well as `full`.

pub mod ast;
pub mod diag;
pub mod dump;
pub mod hir;
pub mod irgen;
pub mod lexer;
pub mod parser;
pub mod sema;
pub mod span;
pub mod stdlib;
pub mod token;
pub mod types;

use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::Target;
use crate::c5::program::Program;

pub use diag::{C3Error, Phase};
pub use dump::dump_file;
pub use irgen::{LowerOptions, lower_to_program};
pub use parser::parse;
pub use sema::{SourceUnit, analyze_units};
pub use span::{LineCol, LineMap, Span};
pub use stdlib::{collect_unit_imports, is_stdlib_module, resolve_stdlib_units};

/// Options for compiling C3 source code to a `badc::Program`.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub target: Target,
    pub runtime_checks: bool,
    pub include_stdlib: bool,
    pub default_module: String,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            runtime_checks: true,
            include_stdlib: true,
            default_module: String::from("main"),
        }
    }
}

impl CompileOptions {
    pub fn with_target(mut self, target: Target) -> Self {
        self.target = target;
        self
    }

    pub fn with_runtime_checks(mut self, enabled: bool) -> Self {
        self.runtime_checks = enabled;
        self
    }

    pub fn with_stdlib(mut self, enabled: bool) -> Self {
        self.include_stdlib = enabled;
        self
    }

    pub fn with_default_module(mut self, name: impl Into<String>) -> Self {
        self.default_module = name.into();
        self
    }
}

/// Compile a single C3 source string into a `badc::Program` for the host target.
pub fn compile_source(source: &str) -> Result<Program, Vec<C3Error>> {
    compile_source_with_options(source, &CompileOptions::default())
}

/// Compile a single C3 source string into a `badc::Program` with explicit options.
pub fn compile_source_with_options(
    source: &str,
    opts: &CompileOptions,
) -> Result<Program, Vec<C3Error>> {
    let file = parse(source)?;
    let unit = SourceUnit {
        default_module: opts.default_module.clone(),
        file,
    };
    compile_units(&[unit], opts)
}

/// Compile multiple parsed C3 source units into a single `badc::Program`.
pub fn compile_units(units: &[SourceUnit], opts: &CompileOptions) -> Result<Program, Vec<C3Error>> {
    let mut all_units = Vec::with_capacity(units.len());
    if opts.include_stdlib {
        all_units.extend(resolve_stdlib_units(units));
    }
    all_units.extend_from_slice(units);
    let typed = analyze_units(&all_units, opts.target)?;
    Ok(lower_to_program(
        &typed,
        opts.target,
        LowerOptions {
            runtime_checks: opts.runtime_checks,
        },
    ))
}

#[cfg(test)]
mod tests;
