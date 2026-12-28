use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::thread::LocalKey;

type RuntimeCacheKey = (&'static str, String, bool, bool);
type PoolCacheKey = (&'static str, bool, bool, bool, bool);
type CachedEtRels = Vec<(String, Vec<u8>)>;
type ObjectCache<K> = RefCell<BTreeMap<K, Rc<CachedEtRels>>>;

thread_local! {
    static RUNTIME_ET_REL_CACHE: ObjectCache<RuntimeCacheKey> =
        const { RefCell::new(BTreeMap::new()) };
    static POOL_ET_REL_CACHE: ObjectCache<PoolCacheKey> =
        const { RefCell::new(BTreeMap::new()) };
}

use badc::diag::{Code, Diagnostic, Level, Loc};
use badc::{
    BinaryFormat, C5Error, CompileOptions, Compiler, ExecForm, ImageOptions, LinkOptions,
    NativeMachine, NativeObject, NativeOptions, NativeSymSection, OutputKind, Preemption, Program,
    RelinkOptions, SharedLibrary, Subsystem, Target, TargetCLibrary, c_library_part,
    copy_candidates, embedded_compiler_rt, embedded_libc, embedded_runtime, embedded_source_label,
    emit_native_reporting, emit_plt_for, link_native_objects_with, link_relocatable,
    link_resolves_symbol, parse_et_rel, parse_native_elf, system_dll,
    write_native_image_from_merged_ex,
};

use crate::bindings;
use crate::flags::{BinaryKind, FrontendOptions, LanguageOptions};
use crate::gfx::PlaygroundGfx;
use crate::hare::{self, HareModule};
use crate::rust;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitKind {
    C,
    Asm,
    AsmWithCpp,
    HeaderOrData,
    Modula2,
    Hare,
    C3,
    Zig,
    Fortran,
    Rust,
}

impl UnitKind {
    /// A language whose files compile together into one program.
    pub fn is_frontend(self) -> bool {
        matches!(
            self,
            Self::Modula2 | Self::Hare | Self::C3 | Self::Zig | Self::Fortran | Self::Rust
        )
    }

    /// The language's name, for a message.
    pub fn language(self) -> &'static str {
        match self {
            Self::C | Self::HeaderOrData => "C",
            Self::Asm | Self::AsmWithCpp => "assembly",
            Self::Modula2 => "Modula-2",
            Self::Hare => "Hare",
            Self::C3 => "C3",
            Self::Zig => "Zig",
            Self::Fortran => "Fortran",
            Self::Rust => "Rust",
        }
    }
}

pub struct ProjectFile {
    pub name: String,
    pub content: String,
    pub kind: UnitKind,
    /// For a frontend unit, every file of its language, as (name, text).
    pub group: Vec<(String, String)>,
    /// For a frontend unit, how its language compiles.
    pub frontend: FrontendOptions,
    /// For a Hare unit, the module it is.
    pub hare: Option<HareModule>,
    /// Warnings of the command line, reported with this unit's own.
    pub option_warnings: Vec<Diagnostic>,
}

/// The units of the frontend languages among `files`: one per Hare module, and
/// one per other language, holding all its files and named after its program
/// module or its first file. `active` is the file that the request names.
fn frontend_units(
    files: &[ProjectFile],
    active: Option<&str>,
    frontend: FrontendOptions,
) -> Vec<ProjectFile> {
    let hare_files: Vec<&ProjectFile> = (files.iter())
        .filter(|f| f.kind == UnitKind::Hare)
        .collect();
    let others = [
        UnitKind::Modula2,
        UnitKind::C3,
        UnitKind::Zig,
        UnitKind::Fortran,
        UnitKind::Rust,
    ]
    .into_iter()
    .filter_map(|kind| {
        let members: Vec<&ProjectFile> = files.iter().filter(|f| f.kind == kind).collect();
        let lead = (members.iter())
            .find(|f| match kind {
                UnitKind::Modula2 => is_m2_program(&f.content),
                UnitKind::Zig => f.name == "main.zig" || f.name.ends_with("/main.zig"),
                UnitKind::Fortran => f.name.starts_with("main.") || is_fortran_program(&f.content),
                _ => false,
            })
            .or_else(|| match kind {
                UnitKind::Zig => {
                    let is_root = |f: &&&ProjectFile| is_zig_root(&f.content, frontend.zig_test);
                    members.iter().find(is_root)
                }
                UnitKind::Rust => {
                    let names: Vec<&str> = members.iter().map(|f| f.name.as_str()).collect();
                    rust::root(&names, active).map(|i| &members[i])
                }
                _ => None,
            })
            .or(members.first())?;
        Some(ProjectFile {
            name: lead.name.clone(),
            content: lead.content.clone(),
            kind,
            group: (members.iter())
                .map(|f| (f.name.clone(), f.content.clone()))
                .collect(),
            frontend,
            hare: None,
            option_warnings: Vec::new(),
        })
    });
    others.chain(hare::units(&hare_files, frontend)).collect()
}

fn is_zig_root(text: &str, test_mode: bool) -> bool {
    for line in text.lines() {
        let s = line.trim_start();
        if s.starts_with("//") {
            continue;
        }
        if test_mode && (s.starts_with("test ") || s.starts_with("test\"")) {
            return true;
        }
        if s.contains("fn main(")
            || s.contains("fn _start(")
            || s.contains("fn WinMain(")
            || s.contains("fn DriverEntry(")
            || s.contains("fn efi_main(")
        {
            return true;
        }
    }
    false
}

/// Whether a Fortran source contains a `PROGRAM` main-unit header.
fn is_fortran_program(text: &str) -> bool {
    for raw_line in text.lines() {
        let line = raw_line.trim_start();
        if line.is_empty() || line.starts_with('!') || line.starts_with('#') {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("program")
            && (rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_whitespace()))
        {
            return true;
        }
    }
    false
}

/// Whether a Modula-2 source is a program module: its first keyword is
/// `MODULE` rather than `DEFINITION` or `IMPLEMENTATION`.
fn is_m2_program(text: &str) -> bool {
    let mut rest = text.trim_start();
    while let Some(after) = rest.strip_prefix("(*") {
        rest = after.split_once("*)").map_or("", |(_, r)| r).trim_start();
    }
    rest.starts_with("MODULE")
}

pub fn frontend_error(code: Code, file: &str, line: u32, text: &str) -> Diagnostic {
    Diagnostic::new(code, Level::Error, Some(Loc::new(file, line)), text)
}

fn compile_modula2(unit: &ProjectFile, target: Target, hosted: bool) -> Result<Program, C5Error> {
    use badc::m2::{self, LineMap, ParseError};
    let mut opts = m2::CompileOptions::default().with_dialect(unit.frontend.m2_dialect);
    opts.target = target;
    opts.parse.target = Some(target);
    opts.runtime_checks = unit.frontend.m2_checks;
    opts.hosted = hosted;
    // Parse units are numbered from 1, in the group's order.
    opts.source_names = (unit.group.iter().enumerate())
        .map(|(k, (name, _))| (k as u32 + 1, name.clone()))
        .collect();
    let maps: Vec<LineMap> = (unit.group.iter()).map(|(_, s)| LineMap::new(s)).collect();
    // Parse units are numbered from 1; an error's span names its file.
    let report = |errors: Vec<ParseError>| {
        let diags = (errors.iter())
            .map(|e| {
                let k = (e.span.unit as usize).wrapping_sub(1);
                let k = if k < unit.group.len() { k } else { 0 };
                e.to_diagnostic(&unit.group[k].0, &unit.group[k].1, &maps[k])
            })
            .collect();
        C5Error::Compile(diags)
    };
    let (mut defs, mut impls, mut mains, mut errors) = (vec![], vec![], vec![], vec![]);
    for (k, (_, text)) in unit.group.iter().enumerate() {
        match m2::parse_with_options(text, opts.parse.clone().with_unit(k as u32 + 1)) {
            Ok(u) => match u.kind {
                m2::UnitKind::Definition(_) => defs.push(u),
                m2::UnitKind::Implementation(_) => impls.push(u),
                m2::UnitKind::Program(_) => mains.push(u),
            },
            Err(e) => errors.extend(e),
        }
    }
    if !errors.is_empty() {
        return Err(report(errors));
    }
    // Inject the built-in Playground graphics definition module when imported
    // and not supplied by the user.
    let m2_imports_pg = |imports: &[m2::Import]| {
        imports.iter().any(|imp| {
            imp.from.as_ref().is_some_and(|id| id.name == "Playground")
                || (imp.from.is_none() && imp.names.iter().any(|id| id.name == "Playground"))
        })
    };
    let uses_playground = defs
        .iter()
        .chain(&impls)
        .chain(&mains)
        .any(|u| match &u.kind {
            m2::UnitKind::Definition(d) => m2_imports_pg(&d.imports),
            m2::UnitKind::Implementation(m) | m2::UnitKind::Program(m) => m2_imports_pg(&m.imports),
        });
    let has_user_pg = defs
        .iter()
        .chain(&impls)
        .chain(&mains)
        .any(|u| match &u.kind {
            m2::UnitKind::Definition(d) => d.name.name == "Playground",
            m2::UnitKind::Implementation(m) | m2::UnitKind::Program(m) => {
                m.name.name == "Playground"
            }
        });
    if uses_playground && !has_user_pg {
        let pg_unit_id = unit.group.len() as u32 + 1;
        opts.source_names
            .push((pg_unit_id, String::from("<Playground.def>")));
        let u = m2::parse_with_options(
            bindings::PLAYGROUND_MODULA2_DEF,
            opts.parse.clone().with_unit(pg_unit_id),
        )
        .map_err(|_| {
            C5Error::Runtime(String::from(
                "internal error: Playground.def failed to parse",
            ))
        })?;
        defs.push(u);
    }
    // Without a program module the files are a library; the binary kind
    // decides whether that links.
    if mains.len() > 1 {
        let text = "more than one program module (`MODULE name;`) among the Modula-2 files";
        return Err(C5Error::Compile(vec![frontend_error(
            Code::SYNTAX,
            &unit.name,
            1,
            text,
        )]));
    }
    m2::compile_parsed_modules(&defs, &impls, mains.first(), opts).map_err(report)
}

fn compile_c3(
    unit: &ProjectFile,
    target: Target,
    copts: &CompileOptions,
) -> Result<Program, C5Error> {
    use badc::c3::{self, LineMap, SourceUnit};
    let maps: Vec<LineMap> = (unit.group.iter()).map(|(_, s)| LineMap::new(s)).collect();
    let diag = |e: &c3::C3Error, fallback: usize| {
        let k = (e.file.as_ref())
            .and_then(|f| unit.group.iter().position(|(n, _)| n == f))
            .unwrap_or(fallback);
        e.to_diagnostic(&unit.group[k].0, &unit.group[k].1, &maps[k])
    };
    let mut units = Vec::new();
    let mut errors = Vec::new();
    for (k, (name, text)) in unit.group.iter().enumerate() {
        match c3::parse(text) {
            Ok(file) => units.push(SourceUnit {
                default_module: c3_module_name(name),
                file_name: name.clone(),
                external_only: false,
                is_stdlib: false,
                is_interface: false,
                file,
            }),
            Err(errs) => errors.extend(errs.iter().map(|e| diag(e, k))),
        }
    }
    if !errors.is_empty() {
        return Err(C5Error::Compile(errors));
    }
    let mut debug_sources: Vec<(String, LineMap)> = unit
        .group
        .iter()
        .map(|(n, _)| n.clone())
        .zip(maps.iter().cloned())
        .collect();
    let mut debug_texts: Vec<String> = unit.group.iter().map(|(_, s)| s.clone()).collect();
    let uses_playground = units.iter().any(|u| {
        u.file.sections.iter().any(|sec| {
            sec.imports
                .iter()
                .any(|imp| imp.path.first().map(String::as_str) == Some("playground"))
        })
    });
    let has_user_pg = units.iter().any(|u| {
        u.default_module == "playground"
            || u.file
                .sections
                .iter()
                .any(|sec| sec.name.len() == 1 && sec.name[0] == "playground")
    });
    if uses_playground && !has_user_pg {
        let pg_file = c3::parse(bindings::PLAYGROUND_C3).map_err(|_| {
            C5Error::Runtime(String::from(
                "internal error: playground.c3 failed to parse",
            ))
        })?;
        units.push(SourceUnit {
            default_module: String::from("playground"),
            file_name: String::from("<playground.c3>"),
            external_only: false,
            is_stdlib: false,
            is_interface: false,
            file: pg_file,
        });
        debug_sources.push((
            String::from("<playground.c3>"),
            LineMap::new(bindings::PLAYGROUND_C3),
        ));
        debug_texts.push(String::from(bindings::PLAYGROUND_C3));
    }
    let opts = c3::CompileOptions::default()
        .with_target(target)
        .with_stdlib(true)
        .with_runtime_checks(unit.frontend.c3_checks)
        .with_optimize(copts.optimize)
        .with_translation_time(copts.translation_time)
        .with_debug_sources(debug_sources)
        .with_debug_texts(debug_texts);
    c3::compile_units(&units, &opts)
        .map_err(|errs| C5Error::Compile(errs.iter().map(|e| diag(e, 0)).collect()))
}

fn effective_fortran_form_and_cpp(
    name: &str,
    frontend: FrontendOptions,
) -> (badc::fortran::SourceForm, bool) {
    use badc::fortran::SourceForm;
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    let (mut form, mut cpp) = SourceForm::for_extension(ext).unwrap_or((SourceForm::Free, false));
    if let Some(override_form) = frontend.fortran_form {
        form = override_form;
    }
    if let SourceForm::Fixed { line_length } = &mut form
        && let Some(ll) = frontend.fortran_fixed_line_length
    {
        *line_length = ll;
    }
    if let Some(override_cpp) = frontend.fortran_cpp {
        cpp = override_cpp;
    }
    (form, cpp)
}

fn fortran_pp_options(
    name: &str,
    base_copts: &CompileOptions,
    frontend: FrontendOptions,
) -> badc::fortran::PreprocessOptions {
    let (form, enable_cpp) = effective_fortran_form_and_cpp(name, frontend);
    let defines: BTreeMap<String, String> = base_copts.defines.iter().cloned().collect();
    let include_files: BTreeMap<String, String> = base_copts
        .files
        .iter()
        .map(|(k, bytes)| {
            let s = String::from_utf8(bytes.clone())
                .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect());
            (k.clone(), s)
        })
        .collect();
    badc::fortran::PreprocessOptions {
        enable_cpp,
        defines,
        include_files,
        form,
    }
}

/// `e` in the source it names, or the `fallback`th: each source is its
/// name, its text, and its line map.
fn fortran_error_to_diag(
    e: &badc::fortran::FortranError,
    sources: &[(&str, &str, &badc::fortran::LineMap)],
    fallback: usize,
) -> Diagnostic {
    let k = (e.file.as_deref())
        .and_then(|f| sources.iter().position(|s| s.0 == f))
        .unwrap_or(fallback.min(sources.len().saturating_sub(1)));
    match sources.get(k) {
        Some(&(name, text, map)) => e.to_diagnostic(name, text, map),
        None => frontend_error(e.phase.diag_code(), "<fortran>", 1, &e.message),
    }
}

pub fn preprocess_fortran(
    file: &ProjectFile,
    base_copts: &CompileOptions,
    frontend: FrontendOptions,
) -> Result<String, C5Error> {
    let pp_opts = fortran_pp_options(&file.name, base_copts, frontend);
    let raw_map = badc::fortran::LineMap::new(&file.content);
    badc::fortran::preprocess(&file.content, &pp_opts).map_err(|errs| {
        let srcs = [(file.name.as_str(), file.content.as_str(), &raw_map)];
        C5Error::Compile(
            errs.iter()
                .map(|e| fortran_error_to_diag(e, &srcs, 0))
                .collect(),
        )
    })
}

fn compile_fortran(
    unit: &ProjectFile,
    target: Target,
    base_copts: &CompileOptions,
) -> Result<Program, C5Error> {
    use badc::fortran::{self, LineMap, SourceUnit};
    let mut parsed_units: Vec<SourceUnit> = Vec::with_capacity(unit.group.len());
    let mut debug_sources: Vec<(String, LineMap)> = Vec::with_capacity(unit.group.len());
    let mut expanded_texts: Vec<String> = Vec::with_capacity(unit.group.len());
    let mut errors: Vec<Diagnostic> = Vec::new();

    for (name, text) in &unit.group {
        let pp_opts = fortran_pp_options(name, base_copts, unit.frontend);
        let form = pp_opts.form;
        let raw_map = LineMap::new(text);
        let expanded = match fortran::preprocess(text, &pp_opts) {
            Ok(s) => s,
            Err(errs) => {
                let srcs = [(name.as_str(), text.as_str(), &raw_map)];
                errors.extend(errs.iter().map(|e| fortran_error_to_diag(e, &srcs, 0)));
                continue;
            }
        };
        let exp_map = LineMap::new(&expanded);
        match fortran::parse(&expanded, form) {
            Ok(file) => {
                parsed_units.push(SourceUnit {
                    file_name: name.clone(),
                    external_only: false,
                    file,
                });
                debug_sources.push((name.clone(), exp_map));
                expanded_texts.push(expanded);
            }
            Err(errs) => {
                let srcs = [(name.as_str(), expanded.as_str(), &exp_map)];
                errors.extend(errs.iter().map(|e| fortran_error_to_diag(e, &srcs, 0)));
            }
        }
    }
    if !errors.is_empty() {
        return Err(C5Error::Compile(errors));
    }

    let uses_playground = parsed_units.iter().any(|su| {
        fortran::collect_unit_uses(&su.file)
            .iter()
            .any(|name| name.eq_ignore_ascii_case("playground"))
    });
    let has_user_pg = parsed_units.iter().any(|su| {
        fortran::collect_defined_modules(&su.file)
            .iter()
            .any(|name| name.eq_ignore_ascii_case("playground"))
    });
    if uses_playground && !has_user_pg {
        let pg_file = fortran::parse(bindings::PLAYGROUND_FORTRAN, fortran::SourceForm::Free)
            .map_err(|_| {
                C5Error::Runtime(String::from(
                    "internal error: playground.f90 failed to parse",
                ))
            })?;
        parsed_units.insert(
            0,
            SourceUnit {
                file_name: String::from("<playground.f90>"),
                external_only: false,
                file: pg_file,
            },
        );
        debug_sources.insert(
            0,
            (
                String::from("<playground.f90>"),
                LineMap::new(bindings::PLAYGROUND_FORTRAN),
            ),
        );
        expanded_texts.insert(0, String::from(bindings::PLAYGROUND_FORTRAN));
    }

    let primary_idx = (parsed_units.iter())
        .position(|u| u.file_name == unit.name)
        .unwrap_or(0);

    let mut opts = fortran::CompileOptions::default()
        .with_target(target)
        .with_implicit_none(unit.frontend.fortran_implicit_none)
        .with_debug_sources(debug_sources.clone());
    opts.primary_source_idx = primary_idx;
    if let Some(rk) = unit.frontend.fortran_default_real_kind {
        opts = opts.with_default_real_kind(rk);
    }
    if let Some(ik) = unit.frontend.fortran_default_int_kind {
        opts = opts.with_default_int_kind(ik);
    }

    fortran::compile_units(&parsed_units, &opts).map_err(|errs| {
        let srcs: Vec<_> = (debug_sources.iter().zip(&expanded_texts))
            .map(|((name, map), text)| (name.as_str(), text.as_str(), map))
            .collect();
        C5Error::Compile(
            errs.iter()
                .map(|e| fortran_error_to_diag(e, &srcs, primary_idx))
                .collect(),
        )
    })
}

/// A file's default C3 module: its stem, lowercased, other characters as `_`.
fn c3_module_name(name: &str) -> String {
    let stem = name.rsplit('/').next().unwrap_or(name);
    let stem = stem.split('.').next().unwrap_or(stem);
    let mut out = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() {
            out.push('_');
        }
    }
    if out.is_empty() {
        String::from("main")
    } else {
        out
    }
}

/// The path from the project's root of what the file `from` calls `rel`.
pub fn resolve_rel_path(from: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = match from.rsplit_once('/') {
        Some((dir, _)) => dir.split('/').filter(|s| !s.is_empty()).collect(),
        None => Vec::new(),
    };
    for seg in rel.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// A project's Zig files, and the files it holds for `@embedFile`, by path
/// from the project's root.
struct ProjectLoader<'a> {
    group: &'a [(String, String)],
    virtual_files: &'a BTreeMap<String, Vec<u8>>,
}

impl badc::zig::Loader for ProjectLoader<'_> {
    fn load(
        &mut self,
        from: Option<&str>,
        path: &str,
    ) -> Result<Option<badc::zig::Loaded>, String> {
        if from.is_none() && path == "<playground.zig>" {
            return Ok(Some(badc::zig::Loaded {
                key: String::from("<playground.zig>"),
                path: String::from("<playground.zig>"),
                text: String::from(bindings::PLAYGROUND_ZIG),
            }));
        }
        let key = from.map_or_else(|| path.to_string(), |f| resolve_rel_path(f, path));
        let found = self.group.iter().find(|(name, _)| *name == key);
        Ok(found.map(|(name, text)| badc::zig::Loaded {
            key: name.clone(),
            path: name.clone(),
            text: text.clone(),
        }))
    }

    fn embed(&mut self, from: &str, path: &str) -> Option<Vec<u8>> {
        self.virtual_files
            .get(&resolve_rel_path(from, path))
            .cloned()
    }
}

/// `errs` as diagnostics in `sources`, each a file's name, text and line
/// map; an error that names no file is in the first.
fn zig_diagnostics(
    errs: &[badc::zig::ZigError],
    sources: &[(&str, &str, &badc::zig::LineMap)],
) -> Vec<Diagnostic> {
    let source_of = |file: Option<&str>| {
        let k = file.and_then(|f| sources.iter().position(|s| s.0 == f));
        sources[k.unwrap_or(0)]
    };
    errs.iter().map(|e| e.to_diagnostic(source_of)).collect()
}

fn compile_zig(
    unit: &ProjectFile,
    target: Target,
    virtual_files: &BTreeMap<String, Vec<u8>>,
) -> Result<Program, C5Error> {
    use badc::zig::{
        self, BuildMode, CompileOptions as ZigOpts, GraphBuilder, GraphError, LineMap,
    };
    let mut loader = ProjectLoader {
        group: &unit.group,
        virtual_files,
    };
    let mut builder = GraphBuilder::new();
    let missing = |text: String| {
        C5Error::Compile(vec![frontend_error(
            Code::INVALID_DECLARATION,
            &unit.name,
            1,
            &text,
        )])
    };
    let root_id = builder
        .add_module(&mut loader, "root", &unit.name)
        .map_err(missing)?;
    if root_id.is_none() {
        // A root that does not parse is reported with the walk's errors.
        if !unit.group.iter().any(|(name, _)| *name == unit.name) {
            return Err(missing(format!("the project has no file `{}`", unit.name)));
        }
    }
    let uses_playground = unit.group.iter().any(|(_, s)| {
        s.lines().any(|line| {
            let code = line.split("//").next().unwrap_or("");
            code.contains("@import(\"playground\")")
        })
    });
    let has_user_pg = unit.group.iter().any(|(n, _)| n == "playground.zig");
    if let Some(root_mod) = root_id
        && uses_playground
        && !has_user_pg
        && let Some(pg_mod) = builder
            .add_module(&mut loader, "playground", "<playground.zig>")
            .map_err(missing)?
    {
        builder.add_dep(root_mod, "playground", pg_mod);
    }
    let loaded = match builder.finish(&mut loader, None) {
        Ok(loaded) => loaded,
        Err(GraphError::Read(e)) => return Err(missing(e)),
        Err(GraphError::Parse(errs, sources)) => {
            let sources: Vec<_> = sources
                .iter()
                .map(|(n, t, m)| (n.as_str(), t.as_str(), m))
                .collect();
            return Err(C5Error::Compile(zig_diagnostics(&errs, &sources)));
        }
    };

    let mode = unit.frontend.zig_mode.unwrap_or(BuildMode::Debug);
    let mut opts = ZigOpts::default()
        .with_target(target)
        .with_stdlib(unit.frontend.zig_stdlib)
        .with_test_mode(unit.frontend.zig_test)
        .with_build_mode(mode);
    opts.embedded_files = loaded.embedded_files;

    zig::compile_graph(loaded.graph, &opts).map_err(|errs| {
        // A diagnostic in `builtin` or the bundled `std` points into that module.
        let added: Vec<(&str, _, LineMap)> = (["builtin", "std"].into_iter())
            .filter_map(|m| zig::added_module(m, &opts))
            .map(|(path, text)| {
                let map = LineMap::new(&text);
                (path, text, map)
            })
            .collect();
        let sources: Vec<_> = (loaded
            .sources
            .iter()
            .map(|(n, t, m)| (n.as_str(), t.as_str(), m)))
        .chain(added.iter().map(|(path, text, map)| (*path, &**text, map)))
        .collect();
        C5Error::Compile(zig_diagnostics(&errs, &sources))
    })
}

pub struct LinkedBuild {
    pub image: Vec<u8>,
    pub ssa_dump: String,
    pub diagnostics: Vec<Diagnostic>,
}

/// The units a project's files compile as, the C and assembly files first.
/// The first one carries the warnings of the command line.
pub fn project_units(
    files: Vec<ProjectFile>,
    active: Option<&str>,
    frontend: FrontendOptions,
    options: &LanguageOptions,
) -> Vec<ProjectFile> {
    let frontend_units = frontend_units(&files, active, frontend);
    let mut units: Vec<ProjectFile> = (files.into_iter())
        .filter(|f| f.kind != UnitKind::HeaderOrData && !f.kind.is_frontend())
        .chain(frontend_units)
        .collect();
    let kinds: Vec<UnitKind> = units.iter().map(|u| u.kind).collect();
    if let Some(first) = units.first_mut() {
        first.option_warnings = options.unused(&kinds);
    }
    units
}

/// Compile one unit; `hosted` says whether the image has the C library.
pub fn compile_unit(
    file: &ProjectFile,
    target: Target,
    base_copts: &CompileOptions,
    hosted: bool,
) -> Result<Program, C5Error> {
    let mut program = compile_source(file, target, base_copts, hosted)?;
    program
        .warnings
        .splice(0..0, file.option_warnings.iter().cloned());
    Ok(program)
}

fn compile_source(
    file: &ProjectFile,
    target: Target,
    base_copts: &CompileOptions,
    hosted: bool,
) -> Result<Program, C5Error> {
    let mut copts = base_copts.clone().with_source_label(file.name.clone());
    match file.kind {
        UnitKind::C => Compiler::with_options(file.content.clone(), target, copts).compile(),
        UnitKind::Asm => {
            copts = copts.with_asm_source(true);
            Compiler::assemble(&file.content, target, copts)
        }
        UnitKind::AsmWithCpp => {
            let mut defines = vec![("__ASSEMBLER__".to_string(), "1".to_string())];
            defines.extend(copts.defines.iter().cloned());
            let pp_opts = copts.clone().with_asm_source(true).with_defines(defines);
            let preprocessed = Compiler::preprocess(file.content.clone(), target, pp_opts)?;
            copts = copts.with_asm_source(true);
            Compiler::assemble(&preprocessed, target, copts)
        }
        UnitKind::Modula2 => compile_modula2(file, target, hosted),
        UnitKind::Hare => hare::compile(file, target, &copts.diag),
        UnitKind::C3 => compile_c3(file, target, &copts),
        UnitKind::Zig => compile_zig(file, target, &base_copts.files),
        UnitKind::Fortran => compile_fortran(file, target, &copts),
        UnitKind::Rust => rust::compile(file, target, &copts),
        UnitKind::HeaderOrData => Err(C5Error::Runtime(format!(
            "`{}` is not a compilable translation unit",
            file.name
        ))),
    }
}

/// A direct Cargo build may omit the precompiled archives.
pub(crate) fn runtime_set(target: Target, optimize: bool) -> Option<badc::RuntimeSet> {
    let bytes = badc::embedded_runtime_set(target, optimize)?;
    badc::RuntimeSet::read(&bytes, target, optimize).ok()
}

/// Keep the objects in this worker and borrow their bytes for each link.
/// Nonstandard ABI options do not share the worker's default runtime.
fn runtime_objects<K: Ord + 'static>(
    cache: &'static LocalKey<ObjectCache<K>>,
    key: K,
    limit: usize,
    standard: bool,
    build: impl FnOnce() -> Result<CachedEtRels, C5Error>,
) -> Result<Rc<CachedEtRels>, C5Error> {
    if !standard {
        return build().map(Rc::new);
    }
    if let Some(objects) = cache.with_borrow(|map| map.get(&key).cloned()) {
        return Ok(objects);
    }
    let objects = Rc::new(build()?);
    cache.with_borrow_mut(|map| {
        if map.len() >= limit {
            map.clear();
        }
        map.insert(key, objects.clone());
    });
    Ok(objects)
}

pub fn compile_embedded_reloc(
    label: &str,
    src: String,
    target: Target,
    epoch_secs: i64,
    extra_defines: &[(&str, &str)],
    reloc_opts: &NativeOptions,
) -> Result<(Vec<u8>, String), C5Error> {
    let defines: Vec<(String, String)> = extra_defines
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    let copts = CompileOptions::default()
        .with_source_label(label)
        .with_defines(defines)
        .with_no_entry_point(true)
        .with_own_source(true)
        .with_translation_time(Some(epoch_secs));
    let program = Compiler::with_options(src, target, copts).compile()?;
    let mut opts = reloc_opts.clone().for_embedded_sources();
    opts.output_kind = OutputKind::Relocatable;
    opts.listing = false;
    opts.dump_ssa = false;
    emit_native_reporting(program, target, opts, None).map(|e| (e.image, e.ssa_dump))
}

fn has_defined_text_sym(objs: &[NativeObject], name: &str) -> bool {
    objs.iter().any(|o| {
        o.symbols
            .iter()
            .any(|s| s.name == name && s.section == NativeSymSection::Text)
    })
}

fn has_defined_sym(objs: &[NativeObject], name: &str) -> bool {
    objs.iter().any(|o| {
        o.symbols
            .iter()
            .any(|s| s.binding != 0 && s.section != NativeSymSection::Undef && s.name == name)
    })
}

fn collect_defs_and_undefs(objs: &[NativeObject]) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut defined = BTreeSet::new();
    for o in objs {
        for s in &o.symbols {
            if s.binding != 0 && s.section != NativeSymSection::Undef && !s.name.is_empty() {
                defined.insert(s.name.clone());
            }
        }
    }
    let mut undef = BTreeSet::new();
    for o in objs {
        for s in &o.symbols {
            if s.binding == 1
                && s.section == NativeSymSection::Undef
                && !s.name.is_empty()
                && !defined.contains(&s.name)
            {
                undef.insert(s.name.clone());
            }
        }
    }
    (defined, undef)
}

/// The relocatable objects of a project's units, in order, with what the link
/// takes from the units.
pub struct UnitObjects {
    /// Each object's bytes, after its unit's name.
    pub objects: Vec<(String, Vec<u8>)>,
    pub ssa_parts: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
    /// The entry a unit names by `#pragma entrypoint`; the binary kind picks
    /// the default, so a defined `main` does not outrank it.
    pub entry: Option<String>,
    pub subsystem: Option<Subsystem>,
}

/// Compile each unit to a relocatable object of `target`.
pub fn compile_unit_objects(
    units: &[&ProjectFile],
    target: Target,
    base_copts: &CompileOptions,
    reloc_opts: &NativeOptions,
    hosted: bool,
) -> Result<UnitObjects, (String, Vec<Diagnostic>)> {
    let copts = base_copts.clone().with_no_entry_point(true);
    let mut out = UnitObjects {
        objects: Vec::with_capacity(units.len()),
        ssa_parts: Vec::new(),
        diagnostics: Vec::new(),
        entry: None,
        subsystem: None,
    };
    let fail = |e: C5Error, diags: &[Diagnostic]| {
        let msg = e.to_string();
        (msg, [diags, e.diagnostics()].concat())
    };
    let warnings_as_errors = |diags: &[Diagnostic]| {
        if diags.iter().any(|d| d.level == Level::Error) {
            let msg = "badc: error: warnings treated as errors";
            return Err((msg.to_string(), diags.to_vec()));
        }
        Ok(())
    };
    for unit in units {
        let program =
            compile_unit(unit, target, &copts, hosted).map_err(|e| fail(e, &out.diagnostics))?;
        out.diagnostics.extend(program.warnings.iter().cloned());
        out.entry = out.entry.or_else(|| program.entry_pragma.clone());
        out.subsystem = out.subsystem.or(program.subsystem);
        warnings_as_errors(&out.diagnostics)?;
        let emitted = emit_native_reporting(program, target, reloc_opts.clone(), None)
            .map_err(|e| fail(e, &out.diagnostics))?;
        out.diagnostics.extend(emitted.diagnostics);
        warnings_as_errors(&out.diagnostics)?;
        if !emitted.ssa_dump.is_empty() {
            out.ssa_parts
                .push(format!("; ===== {} =====\n{}", unit.name, emitted.ssa_dump));
        }
        out.objects.push((unit.name.clone(), emitted.image));
    }
    Ok(out)
}

/// `err` with one diagnostic in place of those that name an undefined
/// function of `<playground.h>`, which only the page supplies.
fn undefined_graphics(err: C5Error) -> C5Error {
    let C5Error::Compile(mut diags) = err else {
        return err;
    };
    let mut said = false;
    diags.retain_mut(|d| {
        let name = (d.text.strip_prefix("undefined reference to `"))
            .and_then(|rest| rest.split('`').next())
            .filter(|_| d.code == Code::UNDEFINED_SYMBOL);
        if !name.is_some_and(PlaygroundGfx::supplies) {
            return true;
        }
        d.text = "Not implemented for this program just yet. Check back later!".into();
        !core::mem::replace(&mut said, true)
    });
    C5Error::Compile(diags)
}

#[allow(clippy::too_many_arguments)]
pub fn build_multi_unit(
    units: &[&ProjectFile],
    target: Target,
    binary_kind: BinaryKind,
    base_copts: &CompileOptions,
    base_nopts: &NativeOptions,
    entry_flag: Option<&str>,
    export_all: bool,
    no_pie: bool,
    dump_ssa: bool,
    epoch_secs: i64,
    shared_name: Option<&str>,
    libs: &[String],
) -> Result<LinkedBuild, (String, Vec<Diagnostic>)> {
    let placed = binary_kind == BinaryKind::Freestanding
        || (binary_kind == BinaryKind::Exe
            && no_pie
            && target.binary_format() == BinaryFormat::Elf);

    let mut reloc_opts = base_nopts.clone();
    reloc_opts.output_kind = OutputKind::Relocatable;
    reloc_opts.listing = false;
    reloc_opts.pic = binary_kind.is_shared();
    reloc_opts.pie = !placed && !binary_kind.is_shared();
    reloc_opts.pic_link = !placed;
    if dump_ssa {
        reloc_opts = reloc_opts.with_dump_ssa();
    }

    let mut copts = base_copts.clone();
    if binary_kind.is_shared() || export_all {
        copts = copts.with_export_all_functions(true);
    }
    let UnitObjects {
        objects: mut raw_et_rels,
        ssa_parts,
        diagnostics: all_diags,
        entry: unit_entry,
        subsystem: unit_subsystem,
    } = compile_unit_objects(units, target, &copts, &reloc_opts, binary_kind.hosted())?;

    // Relocatable object output (`-c` / `.o`): merge multiple ET_REL inputs via `ld -r`.
    if binary_kind == BinaryKind::Obj {
        if raw_et_rels.len() == 1 {
            return Ok(LinkedBuild {
                image: raw_et_rels.pop().unwrap().1,
                ssa_dump: ssa_parts.join("\n"),
                diagnostics: all_diags,
            });
        }
        let mut parsed_rels = Vec::with_capacity(raw_et_rels.len());
        for (name, bytes) in &raw_et_rels {
            let et = parse_et_rel(bytes, name).map_err(|e| (e.to_string(), all_diags.clone()))?;
            parsed_rels.push(et);
        }
        let merged_obj = link_relocatable(&parsed_rels, &RelinkOptions::default())
            .map_err(|e| (e.to_string(), all_diags.clone()))?;
        return Ok(LinkedBuild {
            image: merged_obj,
            ssa_dump: ssa_parts.join("\n"),
            diagnostics: all_diags,
        });
    }

    let mut user_objs: Vec<NativeObject> = Vec::with_capacity(raw_et_rels.len());
    for (name, bytes) in &raw_et_rels {
        let mut obj = parse_native_elf(bytes).map_err(|e| (e.to_string(), all_diags.clone()))?;
        obj.source = name.clone();
        user_objs.push(obj);
    }

    let mut subsystem = binary_kind.pe_subsystem().or(unit_subsystem);

    // Resolve entry symbol across explicit `--entry`, `#pragma entrypoint`, or known entry symbols.
    let entry_name: String = if let Some(sym) = entry_flag {
        sym.to_string()
    } else if let Some(sym) = unit_entry {
        sym
    } else {
        match binary_kind {
            BinaryKind::WinDriver => {
                if has_defined_text_sym(&user_objs, "DriverEntry") {
                    "DriverEntry"
                } else if has_defined_text_sym(&user_objs, "main") {
                    "main"
                } else {
                    "DriverEntry"
                }
            }
            BinaryKind::WinNative => {
                if has_defined_text_sym(&user_objs, "NtProcessStartup") {
                    "NtProcessStartup"
                } else if has_defined_text_sym(&user_objs, "main") {
                    "main"
                } else {
                    "NtProcessStartup"
                }
            }
            BinaryKind::EfiApp
            | BinaryKind::EfiBoot
            | BinaryKind::EfiRuntime
            | BinaryKind::EfiRom => {
                if has_defined_text_sym(&user_objs, "efi_main") {
                    "efi_main"
                } else if has_defined_text_sym(&user_objs, "EfiMain") {
                    "EfiMain"
                } else {
                    "efi_main"
                }
            }
            BinaryKind::Freestanding => {
                if has_defined_text_sym(&user_objs, "_start") {
                    "_start"
                } else if has_defined_text_sym(&user_objs, "__c5_entry") {
                    "__c5_entry"
                } else {
                    "_start"
                }
            }
            _ => {
                if has_defined_text_sym(&user_objs, "main") {
                    "main"
                } else if has_defined_text_sym(&user_objs, "wmain") {
                    "wmain"
                } else if has_defined_text_sym(&user_objs, "WinMain") {
                    "WinMain"
                } else if has_defined_text_sym(&user_objs, "wWinMain") {
                    "wWinMain"
                } else {
                    "main"
                }
            }
        }
        .to_string()
    };

    if subsystem.is_none()
        && target.is_windows()
        && matches!(entry_name.as_str(), "WinMain" | "wWinMain")
    {
        subsystem = Some(Subsystem::Windows);
    }

    let is_efi = matches!(
        subsystem,
        Some(
            Subsystem::EfiApplication
                | Subsystem::EfiBootServiceDriver
                | Subsystem::EfiRuntimeDriver
                | Subsystem::EfiRom
        )
    );
    let loads_user_crt = !binary_kind.is_shared()
        && binary_kind != BinaryKind::Freestanding
        && !matches!(
            subsystem,
            Some(
                Subsystem::Native
                    | Subsystem::Driver
                    | Subsystem::EfiApplication
                    | Subsystem::EfiBootServiceDriver
                    | Subsystem::EfiRuntimeDriver
                    | Subsystem::EfiRom
            )
        );

    if !binary_kind.is_shared() && !has_defined_text_sym(&user_objs, &entry_name) {
        return Err((
            format!("badc: error: entry symbol `{entry_name}` is not defined in any project file"),
            all_diags,
        ));
    }

    // Startup and the on-demand pool share one decompression on a cold
    // link. A warm link takes the worker's cached objects directly.
    let standard = badc::RuntimeAbi::serves(&reloc_opts);
    let runtime = std::cell::LazyCell::new(|| {
        if standard && !is_efi {
            runtime_set(target, reloc_opts.optimize)
        } else {
            None
        }
    });
    let mut objs: Vec<NativeObject> = Vec::with_capacity(user_objs.len() + 2);
    if loads_user_crt && !has_defined_sym(&user_objs, "__c5_entry") {
        let cache_key: RuntimeCacheKey = (
            target.id_str(),
            entry_name.clone(),
            placed,
            reloc_opts.optimize,
        );
        let rt_blobs = runtime_objects(&RUNTIME_ET_REL_CACHE, cache_key, 16, standard, || {
            let variant = badc::RuntimeVariant {
                start: Some(badc::EntryShape::of(&entry_name, target)),
                ..Default::default()
            };
            let mut built = Vec::new();
            for (name, body) in embedded_runtime() {
                let label = embedded_source_label("runtime", name, target);
                let bytes = if let Some(bytes) =
                    runtime.as_ref().and_then(|set| set.variant(name, &variant))
                {
                    bytes.to_vec()
                } else {
                    let defs = variant.defines();
                    let defs: Vec<_> = defs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                    compile_embedded_reloc(
                        &label,
                        (*body).to_string(),
                        target,
                        epoch_secs,
                        &defs,
                        &reloc_opts,
                    )?
                    .0
                };
                built.push((label, bytes));
            }
            Ok(built)
        })
        .map_err(|e| (e.to_string(), all_diags.clone()))?;
        for (label, bytes) in rt_blobs.iter() {
            let mut o = parse_native_elf(bytes).map_err(|e| (e.to_string(), all_diags.clone()))?;
            badc::bind_runtime_entry(&mut o, &entry_name);
            o.source = label.clone();
            objs.push(o);
        }
    }
    objs.extend(user_objs);

    // Resolve target C library imports & on-demand compiler-rt/libc pool.
    // Matches badc's CLI driver (`inputs.rs`): freestanding images and ELF shared
    // libraries do not link an implicit target C library.
    let use_target_libc = !base_copts.freestanding
        && binary_kind != BinaryKind::Freestanding
        && (!binary_kind.is_shared() || target.binary_format() != BinaryFormat::Elf);
    let mut target_libc = use_target_libc.then(|| {
        let mut lib = TargetCLibrary::new(target);
        if !loads_user_crt {
            lib.drop_default_dll();
        }
        lib
    });

    let (mut defined, mut undef) = collect_defs_and_undefs(&objs);
    let own_uefi_handler = |n: &str| is_efi && n == "__C_specific_handler";
    let needs_pool = !undef.iter().all(|n| {
        n.starts_with("__imp_")
            || link_resolves_symbol(n)
            || (!own_uefi_handler(n) && target_libc.as_mut().is_some_and(|l| l.admit(n)))
    });

    if needs_pool {
        let pool_key: PoolCacheKey = (
            target.id_str(),
            is_efi,
            placed,
            binary_kind.is_shared(),
            reloc_opts.optimize,
        );
        let pool_blobs = runtime_objects(&POOL_ET_REL_CACHE, pool_key, 4, standard, || {
            let built = if let Some(set) = runtime.as_ref() {
                set.pool
                    .iter()
                    .map(|(name, bytes, _)| (name.clone(), bytes.clone()))
                    .collect()
            } else {
                let extra: &[(&str, &str)] = if is_efi {
                    &[("__BADC_EFI__", "1")]
                } else {
                    &[]
                };
                let pool_sources = embedded_compiler_rt()
                    .iter()
                    .map(|(n, b)| (embedded_source_label("compiler-rt", n, target), *b))
                    .chain(
                        embedded_libc()
                            .iter()
                            .map(|(n, b)| (embedded_source_label("libc", n, target), *b)),
                    );
                let mut built = Vec::new();
                for (label, body) in pool_sources {
                    if let Ok((bytes, _)) = compile_embedded_reloc(
                        &label,
                        body.to_string(),
                        target,
                        epoch_secs,
                        extra,
                        &reloc_opts,
                    ) {
                        built.push((label, bytes));
                    }
                }
                built
            };
            Ok(built)
        })
        .map_err(|e| (e.to_string(), all_diags.clone()))?;
        let mut pool_objs: Vec<Option<NativeObject>> = Vec::with_capacity(pool_blobs.len());
        for (label, bytes) in pool_blobs.iter() {
            if let Ok(mut o) = parse_native_elf(bytes) {
                o.source = label.clone();
                pool_objs.push(Some(o));
            }
        }
        // Pull members on demand until fixed point.
        loop {
            let mut pulled_any = false;
            for slot in &mut pool_objs {
                let Some(o) = slot.as_ref() else { continue };
                let supplies = o.symbols.iter().any(|s| {
                    s.binding != 0
                        && s.section != NativeSymSection::Undef
                        && undef.contains(&s.name)
                });
                if !supplies {
                    continue;
                }
                let mut o = slot.take().unwrap();
                // Yield definitions already defined by user objects to weak so user wins.
                for s in &mut o.symbols {
                    if s.binding == 1
                        && s.section != NativeSymSection::Undef
                        && defined.contains(&s.name)
                    {
                        s.binding = 2;
                    }
                }
                for s in &o.symbols {
                    if s.binding != 0 && s.section != NativeSymSection::Undef && !s.name.is_empty()
                    {
                        defined.insert(s.name.clone());
                        undef.remove(&s.name);
                    }
                }
                for s in &o.symbols {
                    if s.binding == 1
                        && s.section == NativeSymSection::Undef
                        && !s.name.is_empty()
                        && !defined.contains(&s.name)
                    {
                        undef.insert(s.name.clone());
                    }
                }
                objs.push(o);
                pulled_any = true;
            }
            if !pulled_any {
                break;
            }
        }
    }

    // Admit any remaining undefined symbols against the target C library.
    if let Some(lib) = target_libc.as_mut() {
        for o in &objs {
            for s in &o.symbols {
                let name = s.name.strip_prefix("__imp_").unwrap_or(&s.name);
                if s.binding != 0
                    && s.section == NativeSymSection::Undef
                    && !defined.contains(&s.name)
                    && !defined.contains(name)
                {
                    lib.admit(name);
                }
            }
        }

        // ELF copy-reloc definitions for libc data exports (e.g. `stdout`, `stderr`, `environ`).
        if target.binary_format() == BinaryFormat::Elf {
            let wanted = copy_candidates(&objs, core::slice::from_ref(lib.library()));
            if let Some(src) = lib.copy_definitions(&wanted)
                && let Ok((bytes, _)) =
                    compile_embedded_reloc("<copies>", src, target, epoch_secs, &[], &reloc_opts)
                && let Ok(mut o) = parse_native_elf(&bytes)
            {
                o.source = "<copies>".to_string();
                objs.push(o);
            }
        }
    }

    let mut shared_libs: Vec<SharedLibrary> = target_libc
        .as_ref()
        .into_iter()
        .flat_map(|lib| lib.libraries())
        .filter(|l| !l.exports.is_empty())
        .cloned()
        .collect();
    // `-l<name>` and the units' default libraries resolve against what the
    // target describes, there being no files: its C library and, on Windows,
    // the system DLLs. A default library found nowhere is passed over.
    let machine = if target.is_x86_64() {
        NativeMachine::X86_64
    } else {
        NativeMachine::Aarch64
    };
    let defaults = objs.iter().flat_map(|o| o.default_libs.iter());
    let mut seen = BTreeSet::new();
    for (name, named) in libs
        .iter()
        .map(|n| (n, true))
        .chain(defaults.map(|n| (n, false)))
    {
        if !seen.insert(name.to_ascii_lowercase()) || c_library_part(name, target) {
            continue;
        }
        let stem = name.strip_suffix(".lib").unwrap_or(name);
        match (target.binary_format() == BinaryFormat::Pe)
            .then(|| system_dll(stem, machine))
            .flatten()
        {
            Some(lib) if !shared_libs.iter().any(|l| l.soname == lib.soname) => {
                shared_libs.push(lib)
            }
            Some(_) => {}
            None if named => {
                let msg = format!(
                    "`-l{name}`: the playground has no library files; it links the target's \
                     C library and, for Windows, the system DLLs (user32, gdi32, ...)"
                );
                return Err((msg, all_diags.clone()));
            }
            None => {}
        }
    }

    let link_opts = LinkOptions {
        allow_undefined: binary_kind.is_shared() && target.binary_format() == BinaryFormat::Elf,
        shared: binary_kind.is_shared(),
        preemption: if binary_kind.is_shared() && target.binary_format() == BinaryFormat::Elf {
            Preemption::All
        } else {
            Preemption::None
        },
        export_all: export_all || binary_kind.is_shared(),
        export_data: export_all || binary_kind.is_shared(),
        format: target.binary_format(),
        delay_load: Vec::new(),
        guard_cf: false,
    };

    let mut merged = link_native_objects_with(&objs, &shared_libs, &link_opts)
        .map_err(|e| (undefined_graphics(e).to_string(), all_diags.clone()))?;
    let plt = emit_plt_for(&mut merged, target, placed)
        .map_err(|e| (e.to_string(), all_diags.clone()))?;

    let mut image_opts = ImageOptions {
        export_all: export_all || binary_kind.is_shared(),
        export_data: export_all || binary_kind.is_shared(),
        exec_form: if binary_kind == BinaryKind::Freestanding {
            ExecForm::Freestanding
        } else if placed {
            ExecForm::Placed
        } else {
            ExecForm::Pie
        },
        ..ImageOptions::default()
    };
    if binary_kind == BinaryKind::MacosBundle {
        image_opts.mach_o.bundle = true;
    }

    let output_kind = if binary_kind.is_shared() {
        OutputKind::SharedLibrary
    } else {
        OutputKind::Executable
    };

    let image = write_native_image_from_merged_ex(
        &merged,
        &plt,
        &entry_name,
        subsystem,
        output_kind,
        target,
        shared_name,
        &image_opts,
    )
    .map_err(|e| (e.to_string(), all_diags.clone()))?;

    Ok(LinkedBuild {
        image,
        ssa_dump: ssa_parts.join("\n"),
        diagnostics: all_diags,
    })
}
