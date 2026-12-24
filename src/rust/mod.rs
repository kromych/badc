//! Rust language frontend lowering directly onto `badc`'s SSA middle-end and native backends.
//!
//! Pipeline:
//! `source -> lexer::lex (ra-ap-rustc_lexer) -> parser::parse (+ macro_rules!) -> sema::analyze (+ exhaustiveness) -> irgen::lower_to_program -> badc::Program`

pub mod ast;
pub mod diag;
pub mod hir;
pub mod irgen;
pub mod lexer;
pub mod macros;
pub mod parser;
pub mod sema;
pub mod span;
pub mod token;
pub mod types;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::c5::codegen::Target;
use crate::c5::program::Program;

pub use diag::{Phase, RustError};
pub use hir::HirProgram;
pub use irgen::{LowerOptions, lower_to_program};
pub use macros::{MacroDef, StdMacros};
pub use parser::{
    CfgContext, ParseEnv, ParseOutput, ProcMacroExpanderFn, parse, parse_with_cfg, parse_with_env,
    prescan_exported_macros, prescan_local_macro_aliases,
};
pub use sema::{SemaConfig, SourceFile, analyze};
pub use span::{LineCol, LineMap, Span};
pub use types::FileId;

/// TODO: remove with the old checker. Whether bodies are checked once with their type parameters
/// and lowered for each instance.
pub(crate) fn next() -> bool {
    static NEXT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NEXT.get_or_init(|| std::env::var_os("BADC_RUST_NEXT").is_some())
}

/// Options for analyzing and compiling Rust sources.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub target: Target,
    pub runtime_checks: bool,
    pub test_mode: bool,
    pub debug_assertions: bool,
    pub freestanding: bool,
    pub no_fp_regs: bool,
    pub library: LibrarySources,
    pub cfg_flags: BTreeSet<String>,
    pub cfg_kvs: BTreeMap<String, Vec<String>>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            runtime_checks: true,
            test_mode: false,
            debug_assertions: true,
            freestanding: false,
            no_fp_regs: false,
            library: LibrarySources::default(),
            cfg_flags: BTreeSet::new(),
            cfg_kvs: BTreeMap::new(),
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

    pub fn with_test_mode(mut self, enabled: bool) -> Self {
        self.test_mode = enabled;
        self
    }

    pub fn with_debug_assertions(mut self, enabled: bool) -> Self {
        self.debug_assertions = enabled;
        self
    }

    pub fn with_freestanding(mut self, enabled: bool) -> Self {
        self.freestanding = enabled;
        self
    }

    pub fn with_no_fp_regs(mut self, enabled: bool) -> Self {
        self.no_fp_regs = enabled;
        self
    }

    pub fn with_library(mut self, sources: LibrarySources) -> Self {
        self.library = sources;
        self
    }

    pub fn with_cfg_flag(mut self, flag: impl Into<String>) -> Self {
        self.cfg_flags.insert(flag.into());
        self
    }

    pub fn with_cfg_kv(mut self, key: impl Into<String>, val: impl Into<String>) -> Self {
        self.cfg_kvs.entry(key.into()).or_default().push(val.into());
        self
    }

    pub fn cfg_context(&self) -> CfgContext {
        CfgContext {
            target: self.target,
            debug_assertions: self.debug_assertions,
            test_mode: self.test_mode,
            flags: self.cfg_flags.clone(),
            key_values: self.cfg_kvs.clone(),
            macros: Rc::clone(&self.library.macros),
        }
    }
}

/// A parsed multi-file Rust crate ready for semantic analysis and lowering.
#[derive(Debug, Clone)]
pub struct ModuleGraph {
    pub files: Vec<SourceFile>,
    pub child_files: BTreeMap<(FileId, String), FileId>,
    pub extern_crates: BTreeMap<String, FileId>,
    /// Per-crate dependency remappings: `(owner_crate_or_None_for_primary, alias) -> target_extern_id`.
    pub extern_crate_deps: BTreeMap<(Option<String>, String), String>,
}

/// Build a single-file `ModuleGraph` from `source`.
pub fn root_graph(source: &str, opts: &CompileOptions) -> Result<ModuleGraph, Vec<RustError>> {
    let cfg = opts.cfg_context();
    let ast = parse_with_cfg(source, "<rust>", &cfg)?;
    let root = SourceFile {
        name: String::from("crate"),
        path: String::from("<rust>"),
        ast,
        line_map: LineMap::new(source),
    };
    Ok(ModuleGraph {
        files: vec![root],
        child_files: BTreeMap::new(),
        extern_crates: BTreeMap::new(),
        extern_crate_deps: BTreeMap::new(),
    })
}

/// Analyze a parsed `ModuleGraph` into typed HIR.
pub fn analyze_graph(
    graph: ModuleGraph,
    opts: &CompileOptions,
) -> Result<HirProgram, Vec<RustError>> {
    let config = SemaConfig {
        target: opts.target,
        test_mode: opts.test_mode,
        freestanding: opts.freestanding,
        overflow_checks: opts.debug_assertions,
        library: opts.library.clone(),
        child_files: graph.child_files,
        extern_crates: graph.extern_crates,
        extern_crate_deps: graph.extern_crate_deps,
    };
    analyze(graph.files, config)
}

/// Compile a single Rust source string into a `badc::Program` for the host target.
pub fn compile_source(source: &str) -> Result<Program, Vec<RustError>> {
    compile_source_with_options(source, &CompileOptions::default())
}

/// Compile a single Rust source string into a `badc::Program` with explicit options.
pub fn compile_source_with_options(
    source: &str,
    opts: &CompileOptions,
) -> Result<Program, Vec<RustError>> {
    compile_graph(root_graph(source, opts)?, opts)
}

/// Compile a pre-parsed multi-file Rust `ModuleGraph` into a `badc::Program`.
pub fn compile_graph(graph: ModuleGraph, opts: &CompileOptions) -> Result<Program, Vec<RustError>> {
    Ok(compile_graph_with_links(graph, opts)?.0)
}

/// Compiled program together with native library/framework link directives (`#[link(...)]`).
pub type CompiledProgramWithLinks = (Program, Vec<(String, Option<String>)>);

/// Compile a pre-parsed multi-file Rust `ModuleGraph` into a `badc::Program`,
/// also returning native library/framework link directives from `#[link(...)]`.
pub fn compile_graph_with_links(
    graph: ModuleGraph,
    opts: &CompileOptions,
) -> Result<CompiledProgramWithLinks, Vec<RustError>> {
    let mut hir = analyze_graph(graph, opts)?;
    let lower = LowerOptions {
        runtime_checks: opts.runtime_checks,
        test_mode: opts.test_mode,
        freestanding: opts.freestanding,
        no_fp_regs: opts.no_fp_regs,
        debug_info: true,
    };
    let links = core::mem::take(&mut hir.native_links);
    Ok((
        irgen::lower_to_program_consuming(&mut hir, opts.target, lower),
        links,
    ))
}

/// The text of the bundled library's crates: `<core>` holds `core` and `alloc`.
#[derive(Clone)]
pub struct LibrarySources {
    pub core: Rc<str>,
    pub std: Rc<str>,
    pub macros: Rc<StdMacros>,
}

impl LibrarySources {
    /// Assembles the crates from [`library_files`]; `replace` may give another text for a
    /// file by its name.
    pub fn assemble<E>(
        mut replace: impl FnMut(&str) -> Result<Option<String>, E>,
    ) -> Result<LibrarySources, E> {
        let mut parts = [String::from("\n"), String::from("\n"), String::new()];
        for (name, body) in library_files() {
            let text = replace(name)?;
            let part = match name {
                "core/macros.rs" => 2,
                _ => usize::from(name.starts_with("std/")),
            };
            parts[part].push_str(text.as_deref().unwrap_or(body));
        }
        let [core, std, macros] = parts;
        Ok(LibrarySources {
            core: core.into(),
            std: std.into(),
            macros: Rc::new(StdMacros::new(macros.into())),
        })
    }

    /// The text of the diagnostic file `<core>` or `<std>`.
    pub fn text(&self, file: &str) -> Option<&str> {
        match file {
            "<core>" => Some(&self.core),
            "<std>" => Some(&self.std),
            _ => None,
        }
    }
}

impl Default for LibrarySources {
    fn default() -> Self {
        match Self::assemble(|_| Ok::<_, core::convert::Infallible>(None)) {
            Ok(sources) => sources,
            Err(e) => match e {},
        }
    }
}

impl core::fmt::Debug for LibrarySources {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("LibrarySources")
    }
}

/// Name, under `core/` or `std/`, and text of each file of the bundled library.
pub fn library_files() -> impl Iterator<Item = (&'static str, &'static str)> {
    let files = [sema::core_prelude::FILES, sema::std_prelude::FILES];
    files.into_iter().flatten().copied()
}

/// External `mod` declaration discovered in a parsed AST.
pub type ModDeclInfo = (Vec<String>, String, Option<String>, Option<String>);

/// Collect external `mod name;` declarations from a parsed crate (including
/// function-local `#[path = "..."] mod name;` declarations).
/// Each entry is `(inline_mod_prefix, external_mod_name, optional_path_attr, optional_include_dir)`.
pub fn collect_mod_decls(ast: &ast::Crate) -> Vec<ModDeclInfo> {
    let mut out = Vec::new();
    let mut prefix = Vec::new();
    collect_mod_decls_in_items(&ast.items, &mut prefix, None, &mut out);
    out
}

fn collect_mod_decls_in_items(
    items: &[ast::Item],
    prefix: &mut Vec<String>,
    cur_inc_dir: Option<&str>,
    out: &mut Vec<ModDeclInfo>,
) {
    for item in items {
        ast::BlockItems::visit(&item.blocks, &mut |inner| {
            collect_mod_decls_in_items(inner, prefix, cur_inc_dir, out);
        });
        match &item.kind {
            ast::ItemKind::Mod(__md) => {
                let ast::ModDecl { name, items: sub } = __md.as_ref();
                let path_attr = item.attrs.iter().find_map(|a| {
                    if a.path.len() == 1
                        && a.path[0] == "path"
                        && let ast::AttrArgs::EqStr(s) = &a.args
                    {
                        Some(s.clone())
                    } else {
                        None
                    }
                });
                let inc_attr = item.attrs.iter().find_map(|a| {
                    if a.path.len() == 1
                        && a.path[0] == "__badc_include_dir"
                        && let ast::AttrArgs::EqStr(s) = &a.args
                    {
                        Some(s.as_str())
                    } else {
                        None
                    }
                });
                let eff_inc = inc_attr.or(cur_inc_dir);
                match sub {
                    Some(inner) => {
                        prefix.push(path_attr.unwrap_or_else(|| name.clone()));
                        collect_mod_decls_in_items(inner, prefix, eff_inc, out);
                        prefix.pop();
                    }
                    None => {
                        out.push((
                            prefix.clone(),
                            name.clone(),
                            path_attr,
                            eff_inc.map(String::from),
                        ));
                    }
                }
            }
            ast::ItemKind::Impl(imp) => {
                collect_mod_decls_in_items(&imp.items, prefix, cur_inc_dir, out);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
