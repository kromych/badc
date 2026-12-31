//! A project's Rust crate: its root is `main.rs` or `lib.rs`, whose modules are
//! other files of the project, and it can use the crate `playground`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use badc::rust::span::CrateText;
use badc::rust::{
    self, CfgContext, CompileOptions, CrateEnv, CrateGraph, Errors, MacroNames, Next, Origin,
    ParseEnv, ParseHost, ProcMacro, RustError, SourceMap, ast::Crate,
};
use badc::{C5Error, Program, Target};

use crate::bindings;
use crate::link::{ProjectFile, resolve_rel_path};

/// The crate that the page supplies.
const PLAYGROUND: &str = "playground";

/// The names of a crate's root, the first before the second.
const ROOTS: [&str; 2] = ["main.rs", "lib.rs"];

/// Which of the Rust `files` of a project its crate starts at: the nearest root's name in the
/// directory of the active file or above, else the active file. If that is none of them, the
/// first with a root's name, else the first.
pub fn root(files: &[&str], active: Option<&str>) -> Option<usize> {
    let find = |name: &str| files.iter().position(|f| *f == name);
    let Some(active) = active.and_then(find) else {
        let is_root = |f: &&str| ROOTS.contains(&f.rsplit('/').next().unwrap_or(f));
        let first = (!files.is_empty()).then_some(0);
        return files.iter().position(is_root).or(first);
    };
    let mut dir = files[active];
    loop {
        dir = dir.rfind('/').map_or("", |end| &dir[..end]);
        let slash = if dir.is_empty() { "" } else { "/" };
        let found = ROOTS
            .iter()
            .find_map(|name| find(&format!("{dir}{slash}{name}")));
        if found.is_some() || dir.is_empty() {
            return found.or(Some(active));
        }
    }
}

/// The files of a project, by their paths from its root.
struct Project<'a> {
    sources: &'a [(String, String)],
    others: &'a BTreeMap<String, Vec<u8>>,
}

impl ParseHost for Project<'_> {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let path = resolve_rel_path("", path);
        let source = self.sources.iter().find(|(name, _)| *name == path);
        let source = source.map(|(_, text)| text.clone().into_bytes());
        Ok(source.or_else(|| self.others.get(&path).cloned()))
    }

    fn env(&self, _: &str) -> Option<String> {
        None
    }

    fn expand(
        &self,
        _: &ProcMacro,
        _: &[u8],
        _: &mut dyn FnMut(&[u8]) -> Next,
    ) -> Result<(), String> {
        Err("procedural macros do not run in the playground".into())
    }
}

/// Parses the crate of `unit`, and `playground` if the unit names it and has no module of this
/// name.
fn parse(
    unit: &ProjectFile,
    host: &Project<'_>,
    opts: &CompileOptions,
    sources: &Rc<SourceMap>,
) -> Result<CrateGraph, Vec<RustError>> {
    sources.add_library(&opts.library, opts.target)?;
    let names = Rc::new(RefCell::new(MacroNames::new(sources)?));
    let crate_ = |name: &str, text: &str, of: CrateText| -> Result<Crate, Vec<RustError>> {
        let source = sources.add(String::from(name), String::from(text), of)?;
        let cfg = match of.origin {
            Origin::Own => opts.cfg_context(),
            _ => CfgContext::for_target(opts.target),
        };
        let mut env = CrateEnv::new(sources, &names, cfg);
        env.part = of;
        match of.origin {
            Origin::Own => env.crate_name = Some("main".into()),
            _ => {
                env.crate_name = Some(PLAYGROUND.into());
                env.root = names.borrow_mut().crate_root(PLAYGROUND);
            }
        }
        ParseEnv::new(env, Some(host)).parse(&source)
    };
    let mut others = Vec::new();
    let mut extern_crates = BTreeMap::new();
    let mentions = |what: &str| unit.group.iter().any(|(_, text)| text.contains(what));
    if mentions(PLAYGROUND) && !mentions("mod playground") {
        let of = CrateText {
            origin: Origin::Extern,
            edition: Default::default(),
        };
        others.push(crate_("<playground.rs>", bindings::PLAYGROUND_RUST, of)?);
        extern_crates.insert(PLAYGROUND.into(), 1);
    }
    let of = CrateText {
        origin: Origin::Own,
        edition: unit.frontend.rust_edition,
    };
    let mut crates = vec![crate_(&unit.name, &unit.content, of)?];
    crates.append(&mut others);
    let macro_imports = names.borrow().macro_imports(&sources.expansions);
    Ok(CrateGraph {
        sources: Rc::clone(sources),
        crates,
        extern_crates,
        crate_names: BTreeMap::new(),
        macro_imports,
    })
}

pub fn compile(
    unit: &ProjectFile,
    target: Target,
    base: &badc::CompileOptions,
) -> Result<Program, C5Error> {
    let frontend = &unit.frontend;
    let checks = frontend.rust_debug_assertions.unwrap_or(!base.optimize);
    let mut opts = CompileOptions::default()
        .with_target(target)
        .with_test_mode(frontend.rust_test)
        .with_runtime_checks(frontend.rust_checks)
        .with_debug_assertions(checks)
        .with_freestanding(base.freestanding);
    opts.library_image = rust::embedded_image(opts.image_key());
    let host = Project {
        sources: &unit.group,
        others: &base.files,
    };
    let sources = Rc::new(SourceMap::default());
    let graph = parse(unit, &host, &opts, &sources);
    let hir = graph.map_err(|list| Errors {
        list,
        sources: Rc::clone(&sources),
    });
    let mut hir = hir
        .and_then(|graph| rust::analyze_graph(graph, &opts))
        .map_err(|errors| {
            let list = errors.list.iter();
            C5Error::Compile(list.map(|e| e.to_diagnostic(&errors.sources)).collect())
        })?;
    drop(sources);
    let reach = rust::irgen::prune_unreachable(&mut hir, opts.freestanding);
    let lower = (&opts).into();
    Ok(rust::irgen::lower_to_program_consuming(
        &mut hir, target, lower, reach,
    ))
}
