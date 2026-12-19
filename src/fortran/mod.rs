//! Fortran 90 (and Fortran 77) language frontend lowering directly onto `badc`'s
//! SSA middle-end and native backends.
//!
//! Pipeline:
//! `source -> preprocess -> lexer::lex -> parser::parse -> sema::analyze_units -> irgen::lower_to_program -> badc::Program`
//!
//! Runs under `no_std + alloc` (`--no-default-features --features fortran`) as well as with `full`.

pub mod ast;
pub mod diag;
pub mod hir;
pub mod irgen;
pub mod kinds;
pub mod lexer;
pub mod modfile;
pub mod parser;
pub mod preprocess;
pub mod sema;
pub mod span;
pub mod token;
pub mod types;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::Target;
use crate::c5::program::Program;

pub use diag::{FortranError, Phase};
pub use hir::HirProgram;
pub use irgen::{LowerOptions, lower_to_program};
pub use modfile::{MOD_MAGIC, deserialize_mod, serialize_mod};
pub use parser::parse;
pub use preprocess::{PreprocessOptions, collect_include_names, preprocess};
pub use sema::{
    ModuleInterface, SemaOptions, SourceUnit, analyze_units, collect_defined_modules,
    collect_unit_uses, is_intrinsic_module,
};
pub use span::{LineCol, LineMap, Span};
pub use token::SourceForm;

/// Options for compiling Fortran 90/77 source code to a `badc::Program`.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub target: Target,
    pub form: SourceForm,
    pub enable_cpp: bool,
    pub default_int_kind: u8,
    pub default_real_kind: u8,
    pub implicit_none: bool,
    pub defines: BTreeMap<String, String>,
    pub include_files: BTreeMap<String, String>,
    pub external_modules: Vec<ModuleInterface>,
    pub debug_sources: Vec<(String, LineMap)>,
    pub primary_source_idx: usize,
    pub weak_refs_by_name: bool,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            form: SourceForm::Free,
            enable_cpp: false,
            default_int_kind: 4,
            default_real_kind: 4,
            implicit_none: false,
            defines: BTreeMap::new(),
            include_files: BTreeMap::new(),
            external_modules: Vec::new(),
            debug_sources: Vec::new(),
            primary_source_idx: 0,
            weak_refs_by_name: false,
        }
    }
}

impl CompileOptions {
    pub fn with_target(mut self, target: Target) -> Self {
        self.target = target;
        self
    }

    pub fn with_form(mut self, form: SourceForm) -> Self {
        self.form = form;
        self
    }

    pub fn with_cpp(mut self, enable: bool) -> Self {
        self.enable_cpp = enable;
        self
    }

    pub fn with_default_real_kind(mut self, kind: u8) -> Self {
        self.default_real_kind = kind;
        self
    }

    pub fn with_default_int_kind(mut self, kind: u8) -> Self {
        self.default_int_kind = kind;
        self
    }

    pub fn with_implicit_none(mut self, enable: bool) -> Self {
        self.implicit_none = enable;
        self
    }

    pub fn with_external_modules(mut self, mods: Vec<ModuleInterface>) -> Self {
        self.external_modules = mods;
        self
    }

    pub fn with_debug_sources(mut self, sources: Vec<(String, LineMap)>) -> Self {
        self.debug_sources = sources;
        self
    }

    pub fn with_weak_refs_by_name(mut self, enable: bool) -> Self {
        self.weak_refs_by_name = enable;
        self
    }
}

impl CompileOptions {
    fn sema_options(&self) -> SemaOptions {
        SemaOptions {
            kinds: kinds::Kinds {
                int: self.default_int_kind,
                real: self.default_real_kind,
            },
            implicit_none: self.implicit_none,
            external_modules: self.external_modules.clone(),
        }
    }
}

/// One source preprocessed and parsed, and its preprocessed text.
fn parse_source(
    source: &str,
    opts: &CompileOptions,
) -> Result<(SourceUnit, String), Vec<FortranError>> {
    let pp_opts = PreprocessOptions {
        enable_cpp: opts.enable_cpp,
        defines: opts.defines.clone(),
        include_files: opts.include_files.clone(),
        form: opts.form,
    };
    let expanded = preprocess(source, &pp_opts)?;
    let file = parse(&expanded, opts.form)?;
    let unit = SourceUnit {
        file_name: String::from("<fortran>"),
        external_only: false,
        file,
    };
    Ok((unit, expanded))
}

/// Preprocess, parse and analyze one source: every check compiling it makes.
pub fn analyze_source_with_options(
    source: &str,
    opts: &CompileOptions,
) -> Result<(HirProgram, Vec<ModuleInterface>), Vec<FortranError>> {
    let (unit, _) = parse_source(source, opts)?;
    analyze_units(&[unit], opts.sema_options())
}

/// Compile a single free-form Fortran 90 source string for the host target.
pub fn compile_source(source: &str) -> Result<Program, Vec<FortranError>> {
    compile_source_with_options(source, &CompileOptions::default())
}

/// Compile a single Fortran source string with explicit options.
pub fn compile_source_with_options(
    source: &str,
    opts: &CompileOptions,
) -> Result<Program, Vec<FortranError>> {
    let (unit, expanded) = parse_source(source, opts)?;
    let mut effective = opts.clone();
    if effective.debug_sources.is_empty() {
        effective.debug_sources = alloc::vec![(String::from("<fortran>"), LineMap::new(&expanded))];
    }
    let (prog, _) = compile_units_with_mods(&[unit], &effective)?;
    Ok(prog)
}

/// Compile multiple parsed Fortran source units into a [`Program`] plus any
/// emitted [`ModuleInterface`]s (for `.mod` output).
pub fn compile_units_with_mods(
    units: &[SourceUnit],
    opts: &CompileOptions,
) -> Result<(Program, Vec<ModuleInterface>), Vec<FortranError>> {
    if opts.target.is_wasm() {
        return Err(alloc::vec![FortranError::new(
            diag::Phase::Lower,
            Span { start: 0, end: 0 },
            "WebAssembly targets are not supported for Fortran",
        )]);
    }
    let (hir, emitted_mods) = analyze_units(units, opts.sema_options())?;
    let prog = lower_to_program(
        &hir,
        opts.target,
        LowerOptions {
            debug_sources: opts.debug_sources.clone(),
            primary_source_idx: opts.primary_source_idx,
            weak_refs_by_name: opts.weak_refs_by_name,
        },
    );
    Ok((prog, emitted_mods))
}

/// Compile multiple parsed Fortran source units into a [`Program`].
pub fn compile_units(
    units: &[SourceUnit],
    opts: &CompileOptions,
) -> Result<Program, Vec<FortranError>> {
    Ok(compile_units_with_mods(units, opts)?.0)
}

#[cfg(test)]
mod tests;
