//! C3 frontend lowering directly to `badc`'s SSA for native code and WebAssembly.
//!
//! Pipeline:
//! `source -> lexer::lex -> parser::parse -> sema::analyze_units -> irgen::lower_to_program -> badc::Program`
//!
//! Runs under `no_std + alloc` (`--no-default-features --features c3`) as well as with `full`.

pub mod ast;
pub mod diag;
pub mod dump;
pub mod float16;
pub mod hir;
pub mod irgen;
pub mod lexer;
pub mod parser;
pub mod sema;
pub mod span;
pub mod stdlib;
pub mod token;
pub mod types;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::program::Program;
use crate::badc_codegen::target::Target;

pub use diag::{C3Error, Phase};
pub use dump::dump_file;
pub use irgen::{LowerOptions, ObjectGroup, lower_to_program};
pub use parser::parse;
pub use sema::{
    SemaConfig, SourceUnit, analyze_units, analyze_units_with_config, analyze_units_with_warnings,
    is_builtin_feature,
};
pub use span::{LineCol, LineMap, Span};
pub use stdlib::{
    collect_unit_embeds, collect_unit_imports, is_stdlib_module, resolve_stdlib_units,
};

/// Options for compiling C3 source code to a `badc::Program`.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub target: Target,
    pub runtime_checks: bool,
    /// Select the optimized value of `$$COMPILER_OPT_LEVEL`.
    pub optimize: bool,
    /// UTC seconds since the Unix epoch for `$$DATE` and `$$TIME`.
    /// Absent an override, read the host clock once during analysis.
    pub translation_time: Option<i64>,
    pub include_stdlib: bool,
    pub test_mode: bool,
    /// For separate object emission, the explicit inputs precede imports.
    pub object_group: Option<ObjectGroup>,
    pub default_module: String,
    pub debug_sources: Vec<(String, LineMap)>,
    pub debug_texts: Vec<String>,
    pub features: BTreeSet<String>,
    pub removed_features: BTreeSet<String>,
    /// The `-D` options that set `features` also define C macros.
    pub defines_reach_c: bool,
    /// The `$featdef`s of library files the program does not load.
    pub library_feature_defs: Vec<ast::FeatDefDecl>,
    pub embedded_files: BTreeMap<String, Vec<u8>>,
    pub compiler_rt_module: Option<String>,
    /// The levels the `-W` options give the cataloged warnings.
    pub diag: crate::diag::Config,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            runtime_checks: true,
            optimize: false,
            translation_time: None,
            include_stdlib: true,
            test_mode: false,
            object_group: None,
            default_module: String::from("main"),
            debug_sources: Vec::new(),
            debug_texts: Vec::new(),
            features: BTreeSet::new(),
            removed_features: BTreeSet::new(),
            defines_reach_c: false,
            library_feature_defs: Vec::new(),
            embedded_files: BTreeMap::new(),
            compiler_rt_module: None,
            diag: crate::diag::Config::default(),
        }
    }
}

impl CompileOptions {
    pub fn with_target(mut self, target: Target) -> Self {
        self.target = target;
        self
    }

    pub fn with_optimize(mut self, optimize: bool) -> Self {
        self.optimize = optimize;
        self
    }

    pub fn with_translation_time(mut self, seconds: Option<i64>) -> Self {
        self.translation_time = seconds;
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

    pub fn with_test_mode(mut self, enabled: bool) -> Self {
        self.test_mode = enabled;
        self
    }

    pub fn with_default_module(mut self, name: impl Into<String>) -> Self {
        self.default_module = name.into();
        self
    }

    pub fn with_debug_sources(mut self, sources: Vec<(String, LineMap)>) -> Self {
        self.debug_sources = sources;
        self
    }

    pub fn with_debug_texts(mut self, texts: Vec<String>) -> Self {
        self.debug_texts = texts;
        self
    }

    pub fn with_feature(mut self, name: impl Into<String>) -> Self {
        self.features.insert(name.into());
        self
    }

    pub fn with_library_feature_defs(mut self, defs: Vec<ast::FeatDefDecl>) -> Self {
        self.library_feature_defs = defs;
        self
    }

    /// Removes a feature as `-U` does; a derived `$featdef` may not be removed.
    pub fn with_removed_feature(mut self, name: impl Into<String>) -> Self {
        self.removed_features.insert(name.into());
        self
    }

    pub fn with_defines_reach_c(mut self, yes: bool) -> Self {
        self.defines_reach_c = yes;
        self
    }

    pub fn with_embedded_file(mut self, path: impl Into<String>, bytes: Vec<u8>) -> Self {
        self.embedded_files.insert(path.into(), bytes);
        self
    }

    pub fn with_diag(mut self, diag: crate::diag::Config) -> Self {
        self.diag = diag;
        self
    }

    pub fn with_compiler_rt_module(mut self, module: impl Into<String>) -> Self {
        self.compiler_rt_module = Some(module.into());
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
        file_name: String::from("<c3>"),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file,
    };
    let mut effective = opts.clone();
    if effective.debug_sources.is_empty() {
        effective.debug_sources = alloc::vec![(String::from("<c3>"), LineMap::new(source))];
    }
    if effective.debug_texts.is_empty() {
        effective.debug_texts = alloc::vec![String::from(source)];
    }
    compile_units(&[unit], &effective)
}

/// Compile multiple parsed C3 source units into a single `badc::Program`.
pub fn compile_units(units: &[SourceUnit], opts: &CompileOptions) -> Result<Program, Vec<C3Error>> {
    compile_units_with_warnings(units, opts).0
}

/// [`compile_units`], with the cataloged warnings reported whether or not
/// compilation succeeds.
pub fn compile_units_with_warnings(
    units: &[SourceUnit],
    opts: &CompileOptions,
) -> (Result<Program, Vec<C3Error>>, Vec<crate::diag::Diagnostic>) {
    let (checked, warnings) = check_units_with_warnings(units, opts);
    (checked.map(CheckedUnits::into_program), warnings)
}

/// Immutable semantic results, shared by the workers emitting separate objects.
pub struct CheckedUnits {
    typed: hir::TypedProgram,
    target: Target,
    facts: sema::LoweringFacts,
    options: LowerOptions,
    object_units: core::ops::Range<usize>,
}

impl CheckedUnits {
    /// Lower all definitions into a single program.
    pub fn into_program(self) -> Program {
        irgen::lower_with_facts(
            &self.typed,
            self.target,
            self.options,
            Some(&self.facts),
            0..0,
        )
    }

    /// Lower just the indexed explicit input in an object group. Imported
    /// units and the bundled standard library do not count toward the index.
    pub fn lower_object(&self, index: usize) -> Option<Program> {
        let primary = self.object_units.clone().nth(index)?;
        let mut options = self.options.clone();
        options.primary_source_idx = primary;
        options.object_group = Some(ObjectGroup {
            index,
            count: self.object_units.len(),
        });
        Some(irgen::lower_with_facts(
            &self.typed,
            self.target,
            options,
            Some(&self.facts),
            self.object_units.clone(),
        ))
    }
}

/// Analyze the inputs once before lowering individual objects. Set
/// [`CompileOptions::object_group`] to identify the explicit inputs.
pub fn check_units_with_warnings(
    units: &[SourceUnit],
    opts: &CompileOptions,
) -> (
    Result<CheckedUnits, Vec<C3Error>>,
    Vec<crate::diag::Diagnostic>,
) {
    let mut all_units = Vec::with_capacity(units.len());
    let mut debug_sources = Vec::new();
    let mut unit_sources = Vec::new();
    if opts.include_stdlib {
        let std_units = resolve_stdlib_units(units);
        for su in &std_units {
            debug_sources.push((
                alloc::format!("<stdlib:{}>", su.default_module),
                LineMap::new(""),
            ));
            unit_sources.push(String::new());
        }
        all_units.extend(std_units);
    }
    let primary_idx = debug_sources.len();
    for (i, u) in units.iter().enumerate() {
        if let Some(ds) = opts.debug_sources.get(i) {
            debug_sources.push(ds.clone());
        } else {
            debug_sources.push((alloc::format!("{}.c3", u.default_module), LineMap::new("")));
        }
        unit_sources.push(opts.debug_texts.get(i).cloned().unwrap_or_default());
    }
    all_units.extend_from_slice(units);
    let mut features = opts.features.clone();
    if opts.test_mode {
        features.insert(String::from("TESTING"));
    }
    let sema_cfg = SemaConfig {
        features,
        removed_features: opts.removed_features.clone(),
        defines_reach_c: opts.defines_reach_c,
        library_feature_defs: opts.library_feature_defs.clone(),
        embedded_files: opts.embedded_files.clone(),
        unit_line_maps: debug_sources.iter().map(|(_, m)| m.clone()).collect(),
        unit_sources,
        object_units: primary_idx
            ..primary_idx
                + opts
                    .object_group
                    .map_or(0, |group| group.count.min(units.len())),
        runtime_checks: opts.runtime_checks,
        optimize: opts.optimize,
        translation_time: opts.translation_time,
        compiler_rt_module: opts.compiler_rt_module.clone(),
        diag: opts.diag.clone(),
    };
    let mut facts = sema::LoweringFacts::default();
    let (typed, warnings) =
        sema::analyze_for_lowering(&all_units, opts.target, &sema_cfg, &mut facts);
    let checked = typed.map(|typed| CheckedUnits {
        typed,
        target: opts.target,
        facts,
        options: LowerOptions {
            runtime_checks: opts.runtime_checks,
            test_mode: opts.test_mode,
            object_group: opts.object_group,
            debug_sources,
            primary_source_idx: primary_idx,
        },
        object_units: sema_cfg.object_units,
    });
    (checked, warnings)
}

#[cfg(test)]
mod tests;
