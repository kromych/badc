//! The crates of a Rust compilation: where their files, their environment, and the expansions
//! of procedural macros come from.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use badc::rust::diag::Phase;
use badc::rust::links::GivenLink;
use badc::rust::span::{CrateText, Edition, Span};
use badc::rust::{
    CfgContext, CompileOptions, CrateGraph, CrateNames, Errors, MacroNames, Next, Origin, ParseEnv,
    ParseHost, ProcMacro, RustError, Source, SourceMap,
};

use super::args::Cli;
use super::diag::eprint_diagnostic;
use super::inputs::StdinSource;
use super::rust_macros::{Counts, Digest, PipeErrors, ProcMacros, Runners};

/// What one crate asks for.
struct Host<'a> {
    env: Vec<(&'a str, &'a str)>,
    runners: Runners<'a>,
    /// Everything that the crate was made from so far.
    digest: Cell<Digest>,
}

impl Host<'_> {
    fn note(&self, parts: &[&[u8]]) {
        let mut digest = self.digest.get();
        parts.iter().for_each(|part| digest.add(part));
        self.digest.set(digest);
    }
}

impl ParseHost for Host<'_> {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(path) {
            Ok(bytes) => {
                self.note(&[path.as_bytes(), &bytes]);
                Ok(Some(bytes))
            }
            Err(e) => match e.kind() {
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => Ok(None),
                _ => Err(e.to_string()),
            },
        }
    }

    fn env(&self, key: &str) -> Option<String> {
        // The last definition counts.
        let given = self.env.iter().rev().find(|(k, _)| *k == key);
        let value = match given {
            Some((_, value)) => Some(String::from(*value)),
            None => std::env::var(key).ok(),
        };
        self.note(&[
            key.as_bytes(),
            value.as_deref().unwrap_or_default().as_bytes(),
        ]);
        value
    }

    fn expand(
        &self,
        mac: &ProcMacro,
        request: &[u8],
        reply: &mut dyn FnMut(&[u8]) -> Next,
    ) -> Result<(), String> {
        self.runners.expand(mac, request, reply)
    }
}

/// Counts for `BADC_RUST_STATS`.
#[derive(Default)]
pub(super) struct LoadStats {
    pub(super) files: usize,
    pub(super) macros: Counts,
}

pub(super) struct Loader<'a> {
    cli: &'a Cli,
    cfg: CfgContext,
    /// For the crates of `--extern` options in the program.
    program_cfg: CfgContext,
    /// For those that run in the compiler, by name.
    compiler_cfg: (CfgContext, BTreeSet<&'a str>),
    sources: Rc<SourceMap>,
    names: RefCell<MacroNames>,
    macros: ProcMacros<'a>,
    expanded: Cell<Counts>,
}

impl<'a> Loader<'a> {
    pub(super) fn new(cli: &'a Cli, opts: &CompileOptions) -> Result<Self, Errors> {
        let sources = Rc::new(SourceMap::default());
        let names = sources
            .add_library(&opts.library, opts.target)
            .and_then(|()| MacroNames::new(&sources));
        let names = names.map_err(|e| Errors {
            list: vec![e],
            sources: Rc::clone(&sources),
        })?;
        let mut library = Digest::new();
        for source in sources.all() {
            library.add(source.text.as_bytes());
        }
        let cfg = opts.cfg_context();
        // All code of the program is for the same processor and treats a panic in the same way.
        let program_cfg = CfgContext {
            test_mode: false,
            flags: BTreeSet::new(),
            key_values: BTreeMap::new(),
            ..cfg.clone()
        };
        // The command that compiles procedural macros has no options for either.
        let compiler_cfg = CfgContext {
            debug_assertions: cfg.debug_assertions,
            ..CfgContext::for_target(badc::Target::host())
        };
        let in_compiler = match program_cfg == compiler_cfg {
            true => BTreeSet::new(),
            false => crates_in_compiler(cli),
        };
        Ok(Self {
            cli,
            cfg,
            program_cfg,
            compiler_cfg: (compiler_cfg, in_compiler),
            sources,
            names: RefCell::new(names),
            macros: ProcMacros::new(cli, library),
            expanded: Cell::default(),
        })
    }

    /// Reads and parses the crate with the root file `root` and those of the `--extern` options.
    pub(super) fn load(
        &self,
        root: &str,
        stdin: &StdinSource,
    ) -> Result<(CrateGraph, LoadStats), Errors> {
        let fail = |list: Vec<RustError>| Errors {
            list,
            sources: Rc::clone(&self.sources),
        };
        let _pipes = PipeErrors::new();
        let front = &self.cli.front;
        let mut extern_crates = BTreeMap::new();
        let mut loaded: BTreeMap<Ingredients, (usize, &str)> = BTreeMap::new();
        let mut externs = Vec::new();
        for (name, path) in &front.rust.externs {
            let made_of = Ingredients::new(self.cli, name, path, self.cfg_of(name), &extern_crates);
            if let Some(&(index, key)) = loaded.get(&made_of) {
                self.names.borrow_mut().name_crate(name, key);
                self.macros.name_crate(name, key);
                extern_crates.insert(name.clone(), index);
                continue;
            }
            let text = CrateText {
                origin: Origin::Extern,
                edition: made_of.edition,
            };
            let source = self.root_source(path, text, stdin).map_err(fail)?;
            let parsed = self.parse(&source, Some(name), &made_of.cfg);
            externs.push(parsed.map_err(fail)?);
            loaded.insert(made_of, (externs.len(), name));
            extern_crates.insert(name.clone(), externs.len());
        }
        let text = CrateText {
            origin: Origin::Own,
            edition: front.rust.edition,
        };
        let source = self.root_source(root, text, stdin).map_err(fail)?;
        let mut crates = vec![self.parse(&source, None, &self.cfg).map_err(fail)?];
        crates.append(&mut externs);
        if let Some(name) = &front.rust.crate_name {
            extern_crates.entry(name.clone()).or_insert(0);
        }
        let owners = front.rust.extern_deps.iter().map(|(owner, ..)| owner);
        let owners = owners.chain(front.rust.extern_lists.iter().map(|(owner, _)| owner));
        let crate_names = owners.map(|owner| {
            let key = (!owner.is_empty()).then(|| owner.clone());
            (key, crate_names(self.cli, owner))
        });
        let stats = LoadStats {
            files: self.sources.all().len(),
            macros: self.expanded.get(),
        };
        let graph = CrateGraph {
            sources: Rc::clone(&self.sources),
            crates,
            extern_crates,
            crate_names: crate_names.collect(),
            macro_imports: self.names.borrow().macro_imports(&self.sources.expansions),
        };
        Ok((graph, stats))
    }

    /// The root file of a crate, which the command line names.
    fn root_source(
        &self,
        path: &str,
        of: CrateText,
        stdin: &StdinSource,
    ) -> Result<Rc<Source>, Vec<RustError>> {
        let (name, text) = match path {
            "-" => (String::from("<stdin>"), stdin.read()),
            _ => match std::fs::read_to_string(path) {
                Ok(text) => (String::from(path), text),
                Err(e) => {
                    eprint_diagnostic(format!("badc: error: cannot read `{path}`: {e}"));
                    std::process::exit(1);
                }
            },
        };
        Ok(self.sources.add(name, text, of)?)
    }

    /// Parses the crate `name` of an `--extern` option, or the one to compile.
    fn parse(
        &self,
        source: &Source,
        name: Option<&str>,
        cfg: &CfgContext,
    ) -> Result<badc::rust::ast::Crate, Vec<RustError>> {
        let front = &self.cli.front;
        let given = front.rust.extern_envs.iter();
        let given = given.filter(|(owner, ..)| Some(owner.as_str()) == name);
        let env: Vec<_> = given.map(|(_, k, v)| (k.as_str(), v.as_str())).collect();
        let host = Host {
            runners: Runners::new(&self.macros, env.clone()),
            env,
            digest: Cell::new(Digest::new()),
        };
        host.note(&[source.name.as_bytes(), source.text.as_bytes()]);

        let mut parse = ParseEnv::new(&self.sources, &self.names, cfg);
        parse.host = Some(&host);
        parse.part = CrateText {
            origin: source.origin,
            edition: source.edition,
        };
        let own_name = front.rust.crate_name.clone();
        let own_name = own_name.unwrap_or_else(|| crate_name_of(&source.name));
        parse.crate_name = Some(name.unwrap_or(&own_name));
        let mut names = front.rust.extern_names.iter();
        let given = names.find(|(owner, _)| Some(owner.as_str()) == name);
        parse.own_name = match name {
            Some(_) => given.map(|(_, own)| own.as_str()),
            None => front.rust.crate_name.as_deref(),
        };
        {
            let mut names = self.names.borrow_mut();
            match name {
                Some(name) => parse.root = names.crate_root(name),
                // A dependency with the same name comes first.
                None if front.rust.crate_name.is_some() => names.name_crate(&own_name, "crate"),
                None => {}
            }
            let rust = &front.rust;
            names.has_crate_names |= !rust.extern_deps.is_empty() || !rust.extern_lists.is_empty();
            let known = crate_names(self.cli, name.unwrap_or_default());
            for (alias, target) in &known.known {
                names.add_extern(parse.root, alias, target);
            }
            if known.is_complete {
                names.close_externs(parse.root);
            }
        }
        let links = front.rust.extern_links.iter();
        let links = links.filter(|(owner, _)| owner == name.unwrap_or_default());
        let links = links.map(|(owner, library)| {
            GivenLink::parse(library, self.cli.target).map_err(|message| {
                let message = format!("--extern-link {owner}:{library}: {message}");
                vec![RustError::new(Phase::Parse, Span::DUMMY, message)]
            })
        });
        let links = links.collect::<Result<Vec<_>, _>>()?;
        let mut krate = parse.parse(source);
        if let Ok(krate) = &mut krate {
            krate.links = links;
        }
        let mut expanded = self.expanded.get();
        expanded += host.runners.counts.get();
        self.expanded.set(expanded);
        if let Some(name) = name {
            let macros = self.names.borrow().proc_macros(name);
            // Such a crate exports nothing else (Reference, `macro.proc.proc_macro.crate-type`).
            let is_run = front.rust.runs_macros_of.as_deref() == Some(name);
            if let (Ok(krate), false) = (&mut krate, macros.is_empty() || is_run) {
                krate.items = Vec::new();
                krate.path_roots.clear();
                krate.links.clear();
                krate.is_for_host = true;
            }
            self.macros
                .add_crate(name, host.digest.get(), &parse.path_roots(), &macros);
        }
        krate
    }

    /// The configuration of a crate of an `--extern` option.
    fn cfg_of(&self, name: &str) -> CfgContext {
        let (compiler_cfg, in_compiler) = &self.compiler_cfg;
        let mut cfg = match in_compiler.contains(name) {
            true => compiler_cfg.clone(),
            false => self.program_cfg.clone(),
        };
        for (owner, (key, value)) in &self.cli.front.rust.extern_cfgs {
            if owner != name {
                continue;
            }
            match value {
                Some(value) => {
                    let values = cfg.key_values.entry(key.clone()).or_default();
                    values.insert(value.clone());
                }
                None => {
                    cfg.flags.insert(key.clone());
                }
            }
        }
        cfg
    }
}

/// The crates of `--extern` options that run in the compiler: those of procedural macros, and
/// those that the program does not use itself. A crate that has no list of the names that it knows
/// can use each other one.
fn crates_in_compiler(cli: &Cli) -> BTreeSet<&str> {
    let externs = &cli.front.rust.externs;
    let is_macro_crate = |(name, path): &&(String, String)| {
        let text = std::fs::read_to_string(path);
        text.is_ok_and(|text| badc::rust::is_macro_crate(&text, edition_of(cli, name)))
    };
    let macros = externs.iter().filter(is_macro_crate);
    let macros: BTreeSet<&str> = macros.map(|(name, _)| name.as_str()).collect();
    let mut in_program = BTreeSet::new();
    let mut open = vec![String::new()];
    while let Some(name) = open.pop() {
        let names = crate_names(cli, &name);
        if macros.is_empty() || !names.is_complete {
            return macros;
        }
        for used in names.known.into_values() {
            if !macros.contains(used.as_str()) && in_program.insert(used.clone()) {
                open.push(used);
            }
        }
    }
    let externs = externs.iter().map(|(name, _)| name.as_str());
    externs.filter(|name| !in_program.contains(*name)).collect()
}

/// The edition of the crate `name` of an `--extern` option.
fn edition_of(cli: &Cli, name: &str) -> Edition {
    let mut editions = cli.front.rust.extern_editions.iter();
    let edition = editions.rfind(|(of, _)| of == name);
    edition.map(|e| e.1).unwrap_or_default()
}

/// What a crate is made of. Two names with the same ingredients, such as a renamed dependency
/// has, are one crate. A package that Cargo builds for this machine and for the target is two if
/// it has other features, or if the machine has another configuration.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Ingredients<'a> {
    file: PathBuf,
    edition: Edition,
    cfg: CfgContext,
    env: Vec<(&'a str, &'a str)>,
    links: Vec<&'a str>,
    /// The names that it has for others, with the numbers of those, and whether these are all.
    names: (BTreeMap<String, Option<usize>>, bool),
}

impl<'a> Ingredients<'a> {
    /// Those of the crate `name`. `known` has the numbers of the crates before it.
    fn new(
        cli: &'a Cli,
        name: &str,
        path: &str,
        cfg: CfgContext,
        known: &BTreeMap<String, usize>,
    ) -> Self {
        let rust = &cli.front.rust;
        let env = rust.extern_envs.iter().filter(|(of, ..)| of == name);
        let links = rust.extern_links.iter().filter(|(of, _)| of == name);
        let names = crate_names(cli, name);
        let numbers = (names.known.into_iter()).map(|(name, of)| (name, known.get(&of).copied()));
        Self {
            file: canonical(Path::new(path)),
            edition: edition_of(cli, name),
            cfg,
            env: env.map(|(_, k, v)| (k.as_str(), v.as_str())).collect(),
            links: links.map(|(_, library)| library.as_str()).collect(),
            names: (numbers.collect(), names.is_complete),
        }
    }
}

/// The names that the options give the crate `owner`, or with "" the one to compile, for others.
pub(super) fn crate_names(cli: &Cli, owner: &str) -> CrateNames {
    let front = &cli.front;
    let mut names = CrateNames::default();
    for (of, list) in &front.rust.extern_lists {
        if of == owner {
            names.is_complete = true;
            let list = list.iter().map(|name| (name.clone(), name.clone()));
            names.known.extend(list);
        }
    }
    for (of, alias, target) in &front.rust.extern_deps {
        if of == owner {
            names.known.insert(alias.clone(), target.clone());
        }
    }
    names
}

/// The name of a crate for which there is no `--crate-name`.
fn crate_name_of(path: &str) -> String {
    let stem = Path::new(path).file_stem().and_then(|s| s.to_str());
    match stem {
        Some(stem) if !stem.starts_with('<') => stem.replace('-', "_"),
        _ => String::from("main"),
    }
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
