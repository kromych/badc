//! Zig frontend lowering directly to `badc`'s SSA for native code and WebAssembly.
//!
//! Pipeline:
//! `source -> lexer::lex -> parser::parse -> sema::analyze -> irgen::lower_to_program -> badc::Program`
//!
//! Runs under `no_std + alloc` (`--no-default-features --features zig`) as well as with `full`.

pub mod asm;
pub mod ast;
pub mod cpu;
mod cpu_features;
pub mod diag;
pub mod graph;
pub mod hir;
pub mod irgen;
pub mod lexer;
mod locals;
mod number_literal;
pub mod parser;
pub mod rt_routines;
pub mod sema;
pub mod span;
pub mod stdlib;
pub mod token;
pub mod types;

use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::program::Program;
use crate::badc_codegen::target::Target;

pub use diag::{Phase, SourceRef, ZigError, ZigNote};
pub use graph::{FilePaths, GraphBuilder, GraphError, Loaded, LoadedGraph, Loader};
pub use hir::HirProgram;
pub use irgen::{LowerOptions, lower_to_program};
use parser::parse_own_module;
pub use parser::{parse, parse_zon};
pub use sema::{BuildMode, SemaConfig, SourceFile, analyze, fit_comptime_depth_to_stack};
pub use span::{LineCol, LineMap, Span};
pub use types::FileId;

/// Reads the file `@embedFile(name)` takes in a file, for a name that only
/// comptime evaluation gives.
#[derive(Clone)]
pub struct EmbedLoader(pub Rc<EmbedFn>);

/// The bytes a name takes in the file with the id ([`FilePaths::embed_target`]).
pub type EmbedFn = dyn Fn(FileId, &str) -> Option<Vec<u8>>;

impl core::fmt::Debug for EmbedLoader {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("EmbedLoader")
    }
}

/// Options for analyzing and compiling Zig sources.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub target: Target,
    pub include_stdlib: bool,
    /// The graph's `std` is Zig's own library, whose `builtin` module has
    /// the form Zig's compiler generates.
    pub upstream_std: bool,
    pub test_mode: bool,
    pub test_filter: Option<String>,
    pub build_mode: BuildMode,
    pub output_mode: OutputMode,
    pub embedded_files: BTreeMap<(FileId, String), Vec<u8>>,
    pub embed_loader: Option<EmbedLoader>,
    /// The CPU `builtin.cpu` describes.
    pub cpu: cpu::CpuChoice,
    /// The x86 extensions code generation takes, as for a C unit.
    pub x86_features: crate::badc_codegen::X86Features,
}

/// What a build makes, as `builtin.output_mode` and `builtin.link_mode`
/// describe it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    Exe,
    Obj,
    StaticLib,
    DynamicLib,
}

impl OutputMode {
    /// The `std.lang.OutputMode` and `std.lang.LinkMode` tags, as Zig's
    /// compiler resolves them for a build that links libc.
    pub fn tags(self) -> (&'static str, &'static str) {
        match self {
            OutputMode::Exe => ("Exe", "dynamic"),
            OutputMode::Obj => ("Obj", "static"),
            OutputMode::StaticLib => ("Lib", "static"),
            OutputMode::DynamicLib => ("Lib", "dynamic"),
        }
    }
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            include_stdlib: true,
            upstream_std: false,
            test_mode: false,
            test_filter: None,
            build_mode: BuildMode::Debug,
            output_mode: OutputMode::Exe,
            embedded_files: BTreeMap::new(),
            embed_loader: None,
            cpu: cpu::CpuChoice::default(),
            x86_features: crate::badc_codegen::X86Features::NONE,
        }
    }
}

impl CompileOptions {
    pub fn with_target(mut self, target: Target) -> Self {
        self.target = target;
        self
    }

    pub fn with_stdlib(mut self, enabled: bool) -> Self {
        self.include_stdlib = enabled;
        self
    }

    pub fn with_upstream_std(mut self, enabled: bool) -> Self {
        self.upstream_std = enabled;
        self
    }

    pub fn with_test_mode(mut self, enabled: bool) -> Self {
        self.test_mode = enabled;
        self
    }

    pub fn with_test_filter(mut self, filter: Option<String>) -> Self {
        self.test_filter = filter;
        self
    }

    pub fn with_build_mode(mut self, mode: BuildMode) -> Self {
        self.build_mode = mode;
        self
    }

    pub fn with_output_mode(mut self, mode: OutputMode) -> Self {
        self.output_mode = mode;
        self
    }

    /// `bytes` as the contents `@embedFile(path)` names in `file`.
    pub fn with_embedded_file(
        mut self,
        file: FileId,
        path: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Self {
        self.embedded_files.insert((file, path.into()), bytes);
        self
    }
}

/// A parsed module bundle ready for semantic analysis and lowering.
#[derive(Debug, Clone)]
pub struct ModuleGraph {
    pub files: Vec<SourceFile>,
    /// The modules every file imports by name: `root`, `std` and `builtin`.
    pub named_modules: BTreeMap<String, FileId>,
    /// Each module's dependencies: `(m, name)` is the root file of the
    /// module that the files of the module rooted at `m` import as `name`.
    pub module_deps: BTreeMap<(FileId, String), FileId>,
    /// The root file of the module of each file that is not a module's
    /// root itself.
    pub file_modules: BTreeMap<FileId, FileId>,
    pub relative_imports: BTreeMap<(FileId, String), FileId>,
    /// In test mode with a test runner as `root`, the root file of the
    /// module whose tests the runner runs; none: the root's own.
    pub main_module: Option<FileId>,
}

/// A graph of one module, `source`, named `root`.
pub fn root_graph(source: &str) -> Result<ModuleGraph, Vec<ZigError>> {
    let root = SourceFile {
        name: String::from("root"),
        path: String::from("<zig>"),
        sub_path: String::from("root.zig"),
        ast: parse(source)?,
        line_map: LineMap::new(source),
    };
    let mut named_modules = BTreeMap::new();
    named_modules.insert(String::from("root"), FileId(0));
    Ok(ModuleGraph {
        files: vec![root],
        named_modules,
        module_deps: BTreeMap::new(),
        file_modules: BTreeMap::new(),
        relative_imports: BTreeMap::new(),
        main_module: None,
    })
}

/// Analyze `graph`, adding the `builtin` module and, unless `opts` leave it
/// out, the bundled `std` where the graph names none.
pub fn analyze_graph(
    mut graph: ModuleGraph,
    opts: &CompileOptions,
) -> Result<HirProgram, Vec<ZigError>> {
    for name in ["builtin", "std"] {
        if !graph.named_modules.contains_key(name)
            && let Some((path, source)) = added_module(name, opts)
        {
            let ast = parse_own_module(&source)?;
            add_module(&mut graph, name, path, &source, ast);
        }
    }
    let config = SemaConfig {
        target: opts.target,
        test_mode: opts.test_mode,
        test_filter: opts.test_filter.clone(),
        build_mode: opts.build_mode,
        output_mode: opts.output_mode,
        named_modules: graph.named_modules,
        module_deps: graph.module_deps,
        file_modules: graph.file_modules,
        relative_imports: graph.relative_imports,
        embedded_files: opts.embedded_files.clone(),
        embed_loader: opts.embed_loader.clone(),
        main_module: graph.main_module,
        upstream_std: opts.upstream_std,
    };
    analyze(graph.files, config)
}

/// The module `analyze_graph` adds as `name` to a graph that names none,
/// with the path its diagnostics carry: `builtin` always, and the bundled
/// `std` unless `opts` leave it out.
pub fn added_module(
    name: &str,
    opts: &CompileOptions,
) -> Option<(&'static str, Cow<'static, str>)> {
    match name {
        "builtin" => {
            let source = if opts.upstream_std {
                stdlib::upstream_builtin_source(opts)
            } else {
                stdlib::builtin_source(opts)
            };
            Some(("<builtin>", Cow::Owned(source)))
        }
        "std" if opts.include_stdlib => Some((
            stdlib::BUNDLED_STD_PATH,
            Cow::Borrowed(stdlib::BUNDLED_STD_SOURCE),
        )),
        _ => None,
    }
}

/// The path and the text of each file that `analyze_graph` can add to a graph
/// that names neither `builtin` nor `std`, for diagnostics that point into it.
pub fn added_sources(opts: &CompileOptions) -> Vec<(&'static str, Cow<'static, str>)> {
    let mut sources: Vec<_> = (["builtin", "std"].into_iter())
        .filter_map(|name| added_module(name, opts))
        .collect();
    if opts.include_stdlib {
        let files = stdlib::BUNDLED_STD_FILES.iter();
        sources.extend(files.map(|&(_, path, text)| (path, Cow::Borrowed(text))));
    }
    sources
}

/// Adds the module `name` rooted at `source`, which was parsed to `ast`.
/// Every file imports `root`, `std` and `builtin`; another module is imported
/// by the modules that bind it as a dependency.
fn add_module(
    graph: &mut ModuleGraph,
    name: &str,
    path: &str,
    source: &str,
    ast: ast::AstFile,
) -> FileId {
    let id = FileId(graph.files.len() as u32);
    graph.files.push(SourceFile {
        name: String::from(name),
        path: String::from(path),
        sub_path: format!("{name}.zig"),
        ast,
        line_map: LineMap::new(source),
    });
    if is_global_module(name) {
        graph.named_modules.insert(String::from(name), id);
    }
    id
}

/// Lets the files of the module rooted at `module` import the module rooted
/// at `dep` as `name`.
#[cfg(test)]
fn add_dep(graph: &mut ModuleGraph, module: FileId, name: &str, dep: FileId) {
    graph.module_deps.insert((module, String::from(name)), dep);
}

/// Whether every file imports the module `name`, whatever module it is in.
pub fn is_global_module(name: &str) -> bool {
    matches!(name, "root" | "std" | "builtin")
}

/// Compile a single Zig source string into a `badc::Program` for the host target.
pub fn compile_source(source: &str) -> Result<Program, Vec<ZigError>> {
    compile_source_with_options(source, &CompileOptions::default())
}

/// Compile a single Zig source string into a `badc::Program` with explicit options.
pub fn compile_source_with_options(
    source: &str,
    opts: &CompileOptions,
) -> Result<Program, Vec<ZigError>> {
    compile_graph(root_graph(source)?, opts)
}

/// Compile a pre-parsed multi-file Zig `ModuleGraph` into a `badc::Program`.
pub fn compile_graph(graph: ModuleGraph, opts: &CompileOptions) -> Result<Program, Vec<ZigError>> {
    // A test runner in the graph is the program's `main`.
    let test_mode = opts.test_mode && graph.main_module.is_none();
    let hir = analyze_graph(graph, opts)?;
    let lower = LowerOptions { test_mode };
    let mut program = lower_to_program(&hir, opts.target, lower)?;
    program.x86_features = opts.x86_features;
    Ok(program)
}

/// Collect literal `@import("...")` and `@embedFile("...")` string targets from a parsed AST.
pub fn collect_ast_imports(ast: &ast::AstFile) -> (Vec<String>, Vec<String>) {
    let mut imports = Vec::new();
    let mut embeds = Vec::new();
    for e in &ast.exprs {
        if let ast::ExprKind::BuiltinCall { name, args } = &e.kind
            && let Some(&arg0) = args.first()
            && let ast::ExprKind::StringLit(bytes) = &ast.expr(arg0).kind
            && let Ok(s) = core::str::from_utf8(bytes)
        {
            if name == "import" {
                imports.push(String::from(s));
            } else if name == "embedFile" {
                embeds.push(String::from(s));
            }
        }
    }
    (imports, embeds)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod translate_c_tests;
