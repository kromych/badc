//! Rust language frontend lowering directly onto `badc`'s SSA middle-end and native backends.
//!
//! Pipeline:
//! `source -> lexer::lex (ra-ap-rustc_lexer) -> parser::parse (+ macro_rules!) -> sema::analyze (+ exhaustiveness) -> irgen::lower_to_program -> badc::Program`

mod arch_items;
pub mod ast;
pub mod attr;
pub mod builtin_attrs;
pub mod call_kind;
mod cursor;
mod detection;
pub mod diag;
pub mod expansions;
pub mod hir;
pub mod hygiene;
pub mod image;
pub mod irgen;
pub mod lexer;
mod library;
pub mod limit;
pub mod links;
pub mod lints;
pub mod macro_names;
pub mod macros;
mod names;
pub mod parser;
pub mod process;
pub mod sema;
pub mod span;
mod target_features;
pub mod text;
pub mod token;
pub mod types;
mod unstable;

use alloc::borrow::Cow;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::badc_codegen::program::Program;
use crate::badc_codegen::target::Target;

use target_features::available;

pub use diag::{Errors, Phase, RustError};
pub use hir::HirProgram;
pub use image::{CrateImage, Crates, Image, Key};
pub use irgen::{LowerOptions, lower_to_program};
pub use library::{embedded_bytes, embedded_image, library_image};
pub use macro_names::{MacroImports, MacroKind, MacroNames, ProcMacro, is_macro_crate};
pub use parser::{CfgContext, CrateEnv, NESTED_REQUEST, Next, ParseEnv, ParseHost, cfg_name};
pub use sema::{SemaConfig, analyze};
pub use span::{LineCol, Origin, Source, SourceMap, Span};

/// Options for analyzing and compiling Rust sources.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub target: Target,
    pub runtime_checks: bool,
    pub test_mode: bool,
    pub debug_assertions: bool,
    /// Whether a panic unwinds where it can, see [`CompileOptions::unwinds`].
    pub unwinds: bool,
    pub freestanding: bool,
    /// Whether the code of a crate without `main` has what other crates can use of it, as that of
    /// a library does, and not only what has a symbol of its own.
    pub public_items: bool,
    pub no_fp_regs: bool,
    pub extensions: Vec<&'static str>,
    /// The program describes its types and variables to a debugger.
    pub debug_info: bool,
    pub library: LibrarySources,
    /// The parsed form of `library` for [`CompileOptions::image_key`], if there is one.
    pub library_image: Option<Arc<Image>>,
    pub cfg_flags: BTreeSet<String>,
    pub cfg_kvs: BTreeMap<String, BTreeSet<String>>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            runtime_checks: true,
            test_mode: false,
            debug_assertions: true,
            unwinds: true,
            freestanding: false,
            public_items: true,
            no_fp_regs: false,
            extensions: Vec::new(),
            debug_info: true,
            library: LibrarySources::default(),
            library_image: None,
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

    pub fn with_unwinding(mut self, enabled: bool) -> Self {
        self.unwinds = enabled;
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

    pub fn with_public_items(mut self, enabled: bool) -> Self {
        self.public_items = enabled;
        self
    }

    pub fn with_no_fp_regs(mut self, enabled: bool) -> Self {
        self.no_fp_regs = enabled;
        self
    }

    /// The extensions of the processor that the code can use, by the names of C's options.
    pub fn with_extensions(mut self, names: Vec<&'static str>) -> Self {
        self.extensions = names;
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
        let values = self.cfg_kvs.entry(key.into()).or_default();
        values.insert(val.into());
        self
    }

    /// Whether a panic runs destructors and can be caught.
    pub fn unwinds(&self) -> bool {
        // TODO: unwinding with the exceptions of WebAssembly.
        self.unwinds && !self.freestanding && !self.target.is_wasm()
    }

    /// What the parsed form of the library depends on.
    pub fn image_key(&self) -> Key {
        Key {
            target: self.target,
            checks: self.debug_assertions,
            unwinds: self.unwinds(),
        }
    }

    pub fn cfg_context(&self) -> CfgContext {
        CfgContext {
            target: self.target,
            debug_assertions: self.debug_assertions,
            unwinds: self.unwinds(),
            features: available(self.target, &self.extensions, self.no_fp_regs),
            test_mode: self.test_mode,
            flags: self.cfg_flags.clone(),
            key_values: self.cfg_kvs.clone(),
        }
    }
}

/// The parsed crates of a compilation.
#[derive(Debug, Clone)]
pub struct CrateGraph {
    pub sources: Rc<SourceMap>,
    /// The crate to compile, then those that it uses.
    pub crates: Vec<ast::Crate>,
    /// The names of the crates with their places in `crates`.
    pub extern_crates: BTreeMap<String, usize>,
    /// The names by which a crate, or the one to compile (`None`), knows others.
    pub crate_names: BTreeMap<Option<String>, CrateNames>,
    pub macro_imports: MacroImports,
}

impl CrateGraph {
    /// Leaves out the crates to which no path leads from the first one. They are not a part
    /// of the program, so that what a program has once can be in one of them, such as a
    /// panic handler.
    fn drop_unused(&mut self) {
        let any = CrateNames::default();
        let mut is_used = vec![false; self.crates.len()];
        is_used[0] = true;
        let mut open = vec![0];
        while let Some(next) = open.pop() {
            let own = self.extern_crates.iter().filter(|c| *c.1 == next);
            let own = own.map(|c| Some(c.0.clone()));
            let own: Vec<_> = own.chain((next == 0).then_some(None)).collect();
            let names = own.iter().filter_map(|name| self.crate_names.get(name));
            let mut names: Vec<&CrateNames> = names.collect();
            if names.is_empty() {
                names.push(&any);
            }
            for first in &self.crates[next].path_roots {
                for name in names.iter().filter_map(|names| names.crate_of(first)) {
                    if let Some(&crate_) = self.extern_crates.get(name)
                        && !core::mem::replace(&mut is_used[crate_], true)
                    {
                        open.push(crate_);
                    }
                }
            }
        }
        let mut places = Vec::with_capacity(is_used.len());
        let mut count = 0;
        for is_used in &is_used {
            places.push(is_used.then_some(count));
            count += usize::from(*is_used);
        }
        let mut place = places.iter();
        self.crates
            .retain(|_| place.next().is_some_and(Option::is_some));
        self.extern_crates.retain(|_, index| {
            let place = places[*index];
            *index = place.unwrap_or_default();
            place.is_some()
        });
    }
}

/// The names of other crates that the paths of one crate can begin with.
#[derive(Debug, Clone, Default)]
pub struct CrateNames {
    /// Names with those of the crates in `extern_crates`.
    pub known: BTreeMap<String, String>,
    /// There are no others. Otherwise each name in `extern_crates` is one, too.
    pub is_complete: bool,
}

impl CrateNames {
    /// The crate for which the first name `root` of a path can stand, with `Crate::path_roots`.
    pub fn crate_of<'n>(&'n self, root: &'n str) -> Option<&'n str> {
        let known = || self.known.get(root).map(String::as_str);
        // A macro of another crate can name one that this crate does not know.
        let named = names::crate_key(root).or_else(known);
        named.or((!self.is_complete).then_some(root))
    }
}

/// Parses `source` as a crate without dependencies.
pub fn parse_source(source: &str, opts: &CompileOptions) -> Result<CrateGraph, Errors> {
    let sources = Rc::new(SourceMap::default());
    let parse = || -> Result<(ast::Crate, MacroImports), Vec<RustError>> {
        sources.add_library(&opts.library, opts.target)?;
        let source = sources.add("<rust>", source, Origin::Own)?;
        let names = Rc::new(RefCell::new(MacroNames::new(&sources)?));
        let env = CrateEnv::new(&sources, &names, opts.cfg_context());
        let krate = ParseEnv::new(env, None).parse(&source)?;
        let imports = names.borrow().macro_imports(&sources.expansions);
        Ok((krate, imports))
    };
    match parse() {
        Ok((ast, macro_imports)) => Ok(CrateGraph {
            sources,
            crates: vec![ast],
            extern_crates: BTreeMap::new(),
            crate_names: BTreeMap::new(),
            macro_imports,
        }),
        Err(list) => Err(Errors { list, sources }),
    }
}

/// Checks the crates of `graph` and lowers them to typed HIR.
pub fn analyze_graph(mut graph: CrateGraph, opts: &CompileOptions) -> Result<HirProgram, Errors> {
    let config = SemaConfig {
        target: opts.target,
        test_mode: opts.test_mode,
        freestanding: opts.freestanding,
        public_items: opts.public_items,
        overflow_checks: opts.debug_assertions,
        unwinds: opts.unwinds(),
        features: available(opts.target, &opts.extensions, opts.no_fp_regs),
        library: opts.library_image.clone(),
    };
    let sources = Rc::clone(&graph.sources);
    graph.drop_unused();
    analyze(graph, config).map_err(|list| Errors { list, sources })
}

/// Compiles a Rust source for the host target.
pub fn compile_source(source: &str) -> Result<Program, Errors> {
    compile_source_with_options(source, &CompileOptions::default())
}

/// Compiles a Rust source.
pub fn compile_source_with_options(source: &str, opts: &CompileOptions) -> Result<Program, Errors> {
    let hir = analyze_graph(parse_source(source, opts)?, opts)?;
    Ok(irgen::lower_to_program(&hir, opts.target, opts.into()))
}

/// The texts of the bundled library: the macros that are defined by rules, `core` with `alloc`,
/// the module of `core::arch` for each architecture, and `std`.
#[derive(Clone)]
pub struct LibrarySources {
    pub macros: LibraryText,
    pub core: LibraryText,
    pub aarch64: LibraryText,
    pub x86_64: LibraryText,
    pub std: LibraryText,
}

/// The texts of files, one behind the other.
#[derive(Debug, Clone, Default)]
pub struct LibraryText {
    pub text: Arc<str>,
    /// The names of the files, and the offsets at which their texts start.
    pub files: Arc<[(String, u32)]>,
}

/// A file that takes the place of one of the bundled library.
pub struct LibraryFile {
    pub path: String,
    pub text: String,
}

impl LibrarySources {
    /// The folder in which the names of the bundled files are, as in an installed tree.
    const FOLDER: &str = "/badc/lib/rust/";

    /// Assembles the texts from [`library_files`]; `replace` may give another file for one
    /// by its name.
    pub fn assemble<E>(
        mut replace: impl FnMut(&str) -> Result<Option<LibraryFile>, E>,
    ) -> Result<LibrarySources, E> {
        let mut parts = [const { (String::new(), Vec::new()) }; 5];
        for (name, body) in library_files() {
            let file = replace(name)?;
            let (path, text) = match &file {
                Some(file) => (file.path.clone(), &*file.text),
                None => (format!("{}{name}", Self::FOLDER), body),
            };
            let text = lexer::normalized(text).map_or(Cow::Borrowed(text), Cow::Owned);
            let part = match name {
                "core/macros.rs" => 0,
                "core/arch_neon.rs" => 2,
                "core/arch_x86.rs" => 3,
                _ if name.starts_with("std/") => 4,
                _ => 1,
            };
            let (all, files) = &mut parts[part];
            files.push((path, all.len() as u32));
            all.push_str(&text);
        }
        let [macros, core, aarch64, x86_64, std] = parts.map(|(text, files)| LibraryText {
            text: text.into(),
            files: files.into(),
        });
        Ok(LibrarySources {
            macros,
            core,
            aarch64,
            x86_64,
            std,
        })
    }
}

impl LibrarySources {
    /// The texts for all targets.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        let all = [
            &self.macros,
            &self.core,
            &self.aarch64,
            &self.x86_64,
            &self.std,
        ];
        all.into_iter().map(|text| &*text.text)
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

#[cfg(test)]
mod tests;
