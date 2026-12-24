//! A project's Hare modules: each directory that holds `.ha` files is one, and
//! compiles to an object of its own.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use badc::diag::Code;
use badc::hare::ast::DeclKind;
use badc::hare::{self, ErrorKind, HareError, Loc};
use badc::{C5Error, Program, Target};

use crate::bindings;
use crate::flags::FrontendOptions;
use crate::link::{ProjectFile, UnitKind, frontend_error};

/// The module whose typedefs the page supplies.
const PLAYGROUND: &str = "playground";

/// What a module's unit knows of its project.
pub struct HareModule {
    /// The directory's path, its separators as `::`; empty for the top one.
    name: String,
    /// Some module of the project uses it.
    used: bool,
    /// The modules its files `use`, with the file and position of each.
    imports: Imports,
    project: Rc<HareProject>,
}

struct HareProject {
    modules: BTreeSet<String>,
    /// The runtime functions the project defines itself.
    runtime: Vec<String>,
    /// The typedefs of each module compiled so far; `None` for one that
    /// failed or is being compiled.
    typedefs: RefCell<BTreeMap<String, Option<String>>>,
}

type Sources = Vec<(String, String)>;
type Imports = Vec<(String, Loc)>;

/// The modules the files name by `use`, and to `runtime` the runtime functions
/// they define; a file that does not parse adds none, as its compilation
/// reports why.
fn scan(sources: &Sources, runtime: &mut Vec<String>) -> Imports {
    let mut imports = Vec::new();
    for (i, (_, text)) in sources.iter().enumerate() {
        let Ok(sub) = hare::parse::Parser::new(text, i).parse_subunit(i) else {
            continue;
        };
        imports.extend((sub.imports.iter()).map(|m| (m.ident.unparse(), m.loc)));
        runtime.extend(sub.decls.into_iter().filter_map(|decl| match decl.kind {
            DeclKind::Func {
                symbol: Some(symbol),
                body: Some(_),
                ..
            } if hare::RUNTIME_ENTRY_POINTS.contains(&symbol.as_str()) => Some(symbol),
            _ => None,
        }));
    }
    imports
}

/// One unit per module, each after the modules it uses. A module some `use`
/// names has its path as its namespace; the names another exports are plain,
/// as those of files `badc --hare` compiles without `-N`.
pub fn units(files: &[&ProjectFile], frontend: FrontendOptions) -> Vec<ProjectFile> {
    let mut dirs: BTreeMap<String, Sources> = BTreeMap::new();
    for f in files {
        let dir = f.name.rsplit_once('/').map_or("", |(dir, _)| dir);
        (dirs.entry(dir.replace('/', "::")).or_default()).push((f.name.clone(), f.content.clone()));
    }
    let modules = dirs.keys().cloned().collect();
    let mut runtime = Vec::new();
    let mut pending: BTreeMap<String, (Sources, Imports)> = (dirs.into_iter())
        .map(|(name, sources)| {
            let imports = scan(&sources, &mut runtime);
            (name, (sources, imports))
        })
        .collect();
    let used: BTreeSet<String> = (pending.values())
        .flat_map(|(_, imports)| imports.iter().map(|(name, _)| name.clone()))
        .collect();
    let project = Rc::new(HareProject {
        modules,
        runtime,
        typedefs: RefCell::default(),
    });
    let mut units = Vec::with_capacity(pending.len());
    // The program's own module comes last, so the `@init` functions of the
    // others run before its own.
    let names: Vec<String> = pending.keys().rev().cloned().collect();
    let mut stack = names;
    stack.sort_by_key(|name| !name.is_empty());
    let mut entered = BTreeSet::new();
    while let Some(name) = stack.last().cloned() {
        let Some((_, uses)) = pending.get(&name) else {
            stack.pop();
            continue;
        };
        if entered.insert(name.clone()) {
            let uses = uses.iter().map(|(n, _)| n);
            stack.extend(uses.filter(|n| pending.contains_key(*n)).cloned());
            continue;
        }
        stack.pop();
        let Some((group, imports)) = pending.remove(&name) else {
            continue;
        };
        units.push(ProjectFile {
            name: group[0].0.clone(),
            content: group[0].1.clone(),
            kind: UnitKind::Hare,
            group,
            frontend,
            hare: Some(HareModule {
                used: used.contains(&name),
                name,
                imports,
                project: project.clone(),
            }),
            option_warnings: Vec::new(),
        });
    }
    units
}

impl HareModule {
    /// Why the module cannot have the typedefs of `used`.
    fn unavailable(&self, used: &str) -> Option<String> {
        if !self.project.modules.contains(used) || used.is_empty() {
            return (used != PLAYGROUND).then(|| {
                format!(
                    "cannot find module '{used}': the project has no such directory of .ha files"
                )
            });
        }
        match self.project.typedefs.borrow().get(used) {
            Some(Some(_)) => None,
            Some(None) if used != self.name => Some(format!("module '{used}' did not compile")),
            _ => Some(format!("circular use of module '{used}'")),
        }
    }
}

pub fn compile(
    unit: &ProjectFile,
    target: Target,
    diag: &badc::diag::Config,
) -> Result<Program, C5Error> {
    let module = (unit.hare.as_ref())
        .ok_or_else(|| C5Error::Runtime(format!("`{}` is not a Hare module", unit.name)))?;
    let typedefs = &module.project.typedefs;
    typedefs.borrow_mut().insert(module.name.clone(), None);
    let place = |loc: &Loc| (unit.group.get(loc.file)).map_or(unit.name.as_str(), |s| &s.0);
    let refused: Vec<_> = (module.imports.iter())
        .filter_map(|(used, loc)| Some((module.unavailable(used)?, loc)))
        .map(|(text, loc)| frontend_error(Code::INVALID_DECLARATION, place(loc), loc.line, &text))
        .collect();
    if !refused.is_empty() {
        return Err(C5Error::Compile(refused));
    }

    let sources: Vec<(&str, &str)> = (unit.group.iter())
        .map(|(n, s)| (n.as_str(), s.as_str()))
        .collect();
    let mut opts = hare::CheckOptions::new(target);
    if module.used {
        opts.ns = module.name.split("::").map(String::from).collect();
    }
    // The program links without Hare's runtime: the library supplies its aborts.
    opts.read_env_tds = false;
    opts.emit_native_init_funcs = true;
    opts.runtime_fallback = true;
    opts.runtime_elsewhere = module.project.runtime.clone();
    opts.diag = diag.clone();
    (opts.module_tds).insert(PLAYGROUND.into(), bindings::PLAYGROUND_HARE_TD.into());
    (opts.module_tds).extend(
        (typedefs.borrow().iter()).filter_map(|(name, td)| Some((name.clone(), td.clone()?))),
    );
    let report = |e: &HareError| {
        let code = match e.kind {
            ErrorKind::Lex => Code::INVALID_TOKEN,
            ErrorKind::Parse => Code::SYNTAX,
            _ => Code::INVALID_DECLARATION,
        };
        frontend_error(code, place(&e.loc), e.loc.line, &e.message)
    };
    match hare::compile(&sources, opts) {
        Ok(out) => {
            (typedefs.borrow_mut()).insert(module.name.clone(), Some(out.typedefs));
            Ok(out.program)
        }
        Err(e) => Err(C5Error::Compile(
            (e.warnings.iter().cloned())
                .chain(std::iter::once(&e).chain(&e.extra).map(report))
                .collect(),
        )),
    }
}
