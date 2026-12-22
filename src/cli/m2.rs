use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use badc::m2::{
    CompilationUnit, Dialect, LineMap, ParseError, ParseOptions, STDLIB_UNIT, TypedProgram,
    UnitKind, analyze_modules_with_external, is_stdlib_module, lower_to_program_named,
    parse_with_options, resolve_stdlib_modules_for_target, stdlib::collect_unit_imports,
};
use badc::{
    BinaryFormat, Compiler, NativeOptions, OnDemandSources, Vm, emit_native_with_options,
    parse_native_elf,
};

use super::args::Cli;
use super::diag::{
    color_diagnostics, colorize_diagnostic, eprint_diagnostic, eprint_diagnostics, eprint_error,
    rendered,
};
use super::inputs::{Inputs, LinkInput, StdinSource};
use super::options::Mode;
use super::output::write_output;

/// The text diagnostics quote from a source: the source when it is UTF-8,
/// else its bytes with each one above 0x7F shown as `?`, so offsets match.
fn display_text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes
            .iter()
            .map(|&b| if b.is_ascii() { char::from(b) } else { '?' })
            .collect(),
    }
}

/// Unambiguous Modula-2 program/implementation source extensions
/// (case-insensitive): `.mod`, `.m2`, and `.mi`.
pub(crate) fn is_modula2_impl_ext(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("mod")
        || ext.eq_ignore_ascii_case("m2")
        || ext.eq_ignore_ascii_case("mi")
}

/// Definition-module extensions that can overlap with non-Modula-2 files
/// (Windows PE `.def`, Markdown `.md`).
pub(crate) fn is_modula2_def_ext(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("def") || ext.eq_ignore_ascii_case("md")
}

/// Return `true` when `path`'s extension selects the Modula-2 frontend
/// (inspecting leading keywords for `.def`/`.md` to avoid matching Windows PE
/// module-definition files or Markdown documents).
pub(crate) fn is_modula2_path(path: &str) -> bool {
    let Some(ext) = Path::new(path).extension().and_then(|s| s.to_str()) else {
        return false;
    };
    if is_modula2_impl_ext(ext) {
        true
    } else if is_modula2_def_ext(ext) {
        is_modula2_def_file(path)
    } else {
        false
    }
}

fn skip_m2_trivia(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'(' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'(' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b')' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if b == b'<' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'>') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        break;
    }
    i
}

fn read_leading_m2_keywords(path: &str) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let mut file = std::fs::File::open(Path::new(path)).ok()?;
    let mut buf = [0u8; 16_384];
    let n = file.read(&mut buf).ok()?;
    let bytes = &buf[..n];
    let mut i = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    i = skip_m2_trivia(bytes, i);
    let start1 = i;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    if i == start1 {
        return None;
    }
    let kw1 = bytes[start1..i].to_vec();
    i = skip_m2_trivia(bytes, i);
    let start2 = i;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    let kw2 = (i > start2).then(|| bytes[start2..i].to_vec());
    Some((kw1, kw2))
}

/// Distinguish a Modula-2 `DEFINITION MODULE` or `FOREIGN MODULE` `.def`/`.md`
/// file from a Windows PE module-definition or Markdown file by inspecting its
/// leading keywords.
pub(crate) fn is_modula2_def_file(path: &str) -> bool {
    matches!(
        read_leading_m2_keywords(path),
        Some((kw1, Some(kw2)))
            if (kw1.as_slice() == b"DEFINITION" || kw1.as_slice() == b"FOREIGN")
                && kw2.as_slice() == b"MODULE"
    )
}

/// Check that an existing file starts with a Modula-2 compilation-unit header
/// (`MODULE`, `DEFINITION MODULE`, `IMPLEMENTATION MODULE`, or `FOREIGN MODULE`).
pub(crate) fn is_modula2_source_file(path: &str) -> bool {
    match read_leading_m2_keywords(path) {
        Some((kw1, _)) if kw1.as_slice() == b"MODULE" => true,
        Some((kw1, Some(kw2)))
            if matches!(
                kw1.as_slice(),
                b"DEFINITION" | b"IMPLEMENTATION" | b"FOREIGN"
            ) && kw2.as_slice() == b"MODULE" =>
        {
            true
        }
        _ => false,
    }
}

struct LoadedUnit {
    path: String,
    source: String,
    line_map: LineMap,
    unit: CompilationUnit,
}

/// Print each diagnostic against the loaded unit its span names, the
/// bundled library's and unknown units' against `fallback`, at the level
/// the `-W` options give its code; `Err` when one is an error.
fn report_m2_diagnostics(
    cli: &Cli,
    diagnostics: &[ParseError],
    units: &[&LoadedUnit],
    fallback: &str,
) -> Result<(), ()> {
    let empty = LineMap::new("");
    let located = |err: &ParseError| {
        let level = cli.front.diag.level(err.kind.diag_code());
        let mut diag = match units.iter().find(|u| u.unit.span.unit == err.span.unit) {
            Some(u) => err.to_diagnostic(&u.path, &u.source, &u.line_map),
            None if err.span.unit == STDLIB_UNIT => err.to_diagnostic("<stdlib>", "", &empty),
            None => err.to_diagnostic(fallback, "", &empty),
        };
        diag.level = level;
        (level != badc::diag::Level::Ignore).then_some(diag)
    };
    eprint_diagnostics(&diagnostics.iter().filter_map(located).collect::<Vec<_>>())
}

/// The number the next loaded unit's spans carry; 0 is left to parses that
/// name no file.
fn next_unit_number() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn print_m2_errors(errors: &[ParseError], file: &str, source: &str, line_map: &LineMap) {
    let tty = color_diagnostics();
    for err in errors {
        let diag = err.to_diagnostic(file, source, line_map);
        eprintln!("{}", rendered(&diag, tty));
    }
}

/// Parse a source file's bytes: each byte between a string literal's quotes is one CHAR.
fn load_and_parse(path: &str, bytes: Vec<u8>, opts: &ParseOptions) -> LoadedUnit {
    let line_map = LineMap::new(&bytes);
    let source = display_text(&bytes);
    match parse_with_options(&bytes, opts.clone().with_unit(next_unit_number())) {
        Ok(unit) => LoadedUnit {
            path: path.to_string(),
            source,
            line_map,
            unit,
        },
        Err(errs) => {
            print_m2_errors(&errs, path, &source, &line_map);
            std::process::exit(1);
        }
    }
}

fn find_module_file(search_dirs: &[PathBuf], mod_name: &str, is_def: bool) -> Option<PathBuf> {
    let lower = mod_name.to_ascii_lowercase();
    let upper = mod_name.to_ascii_uppercase();
    let exts: &[&str] = if is_def {
        &["def", "DEF", "md", "MD"]
    } else {
        &["mod", "MOD", "mi", "MI", "m2", "M2"]
    };
    let mut stems: Vec<&str> = vec![mod_name];
    if lower != mod_name {
        stems.push(&lower);
    }
    if upper != mod_name && upper != lower {
        stems.push(&upper);
    }
    for dir in search_dirs {
        for &ext in exts {
            for &stem in &stems {
                let candidate = dir.join(format!("{stem}.{ext}"));
                if candidate.is_file() {
                    if is_def && !is_modula2_def_file(&candidate.to_string_lossy()) {
                        continue;
                    }
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn select_dialect(cli: &Cli, sources: &[String]) -> Dialect {
    let mut dialect = cli.front.m2_dialect;
    for s in sources {
        if let Some(d) = cli.front.source_kind(s).m2_dialect() {
            dialect = d;
        }
    }
    dialect
}

/// A run's sources, split by language.
struct Partition {
    m2: Vec<String>,
    other: Vec<String>,
    /// Each input source's index among `other`, `None` for a Modula-2 one.
    old_to_new: Vec<Option<usize>>,
    has_asm: bool,
    has_objects_or_archives: bool,
    has_binary_inputs: bool,
}

impl Partition {
    fn new(cli: &Cli, inputs: &Inputs) -> Self {
        let mut part = Partition {
            m2: Vec::new(),
            other: Vec::new(),
            old_to_new: Vec::with_capacity(inputs.sources.len()),
            has_asm: false,
            has_objects_or_archives: !inputs.objects.is_empty() || !inputs.archives.is_empty(),
            has_binary_inputs: false,
        };
        part.has_binary_inputs = part.has_objects_or_archives || !inputs.shared_libs.is_empty();
        for src in &inputs.sources {
            if cli.front.source_kind(src).is_modula2() {
                part.m2.push(src.clone());
                part.old_to_new.push(None);
            } else {
                part.old_to_new.push(Some(part.other.len()));
                part.other.push(src.clone());
            }
        }
        part.has_asm = (part.other.iter()).any(|s| cli.front.source_kind(s).is_asm());
        part
    }

    fn has_c_sources(&self) -> bool {
        !self.other.is_empty()
    }

    fn has_mixed(&self) -> bool {
        self.has_c_sources() || self.has_binary_inputs
    }
}

fn fail(message: impl core::fmt::Display) -> ! {
    eprint_diagnostic(message);
    std::process::exit(1);
}

/// Refuse the options and modes a run with Modula-2 sources does not take.
fn refuse_unsupported(cli: &Cli, inputs: &Inputs, part: &Partition) {
    let in_process = matches!(cli.mode, Mode::Interp | Mode::Jit);
    if cli.mode == Mode::Interp && (part.has_binary_inputs || part.has_asm) {
        fail(
            "badc: error: mixing Modula-2 with assembly, object, archive, or library inputs requires --jit or native linking",
        );
    }
    if let Some(flag) = &cli.codegen.code_mode_flag {
        fail(format!(
            "badc: error: `{flag}` is not supported for Modula-2 inputs"
        ));
    }
    if cli.deps.is_some() || cli.dump_records || cli.dump_prototypes || cli.dump_enumerators {
        fail(
            "badc: error: dependency and C metadata dump options are not supported for Modula-2 inputs",
        );
    }
    if cli.compile_only {
        if !inputs.archives.is_empty() || cli.link.names_libraries() {
            eprintln!(
                "badc: -c is incompatible with archive inputs / -l and -framework flags \
                 (object emit doesn't involve linking)"
            );
            std::process::exit(1);
        }
        if part.has_c_sources() && cli.output_path.is_some() {
            eprintln!(
                "badc: `-o <path>` together with `-c` / `-S` cannot combine C/assembly and Modula-2 sources into one file"
            );
            std::process::exit(1);
        }
    }
    if !in_process
        && !cli.syntax_only
        && !cli.compile_only
        && !matches!(
            cli.mode,
            Mode::NativeExecutable | Mode::SharedLibrary | Mode::BuildArchive
        )
    {
        fail(format!(
            "badc: error: mode {} is not supported for Modula-2 inputs",
            cli.mode.flag_name()
        ));
    }
}

/// The directories an import is looked up in: each source's own, then
/// each `-I` directory.
fn search_dirs(cli: &Cli, m2_sources: &[String]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut push_dir = |dir: PathBuf| {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    };
    for s in m2_sources {
        if s != "-"
            && let Some(parent) = Path::new(s).parent()
        {
            let p = if parent.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                parent.to_path_buf()
            };
            push_dir(p);
        }
    }
    for inc in &cli.front.include_paths {
        push_dir(PathBuf::from(inc));
    }
    dirs
}

fn read_or_exit(path: &Path) -> Vec<u8> {
    match std::fs::read(path) {
        Ok(s) => s,
        Err(e) => fail(format!(
            "badc: error: cannot read `{}`: {e}",
            path.display()
        )),
    }
}

/// The units of a run: the sources given and the modules their imports
/// reach through the search directories.
struct Loaded {
    defs: Vec<LoadedUnit>,
    impls: Vec<LoadedUnit>,
    main: Option<LoadedUnit>,
    /// Modules whose implementation is compiled separately (`-c`).
    external: BTreeSet<String>,
}

fn load_units(
    cli: &Cli,
    m2_sources: &[String],
    stdin: &StdinSource,
    opts: &ParseOptions,
) -> Loaded {
    let mut loaded = Loaded {
        defs: Vec::new(),
        impls: Vec::new(),
        main: None,
        external: BTreeSet::new(),
    };
    let mut mains: Vec<LoadedUnit> = Vec::new();
    let mut import_queue: Vec<String> = Vec::new();
    for src_path in m2_sources {
        let contents = if src_path == "-" {
            stdin.read().into_bytes()
        } else {
            read_or_exit(Path::new(src_path))
        };
        let unit = load_and_parse(src_path, contents, opts);
        collect_unit_imports(&unit.unit, &mut import_queue);
        match &unit.unit.kind {
            UnitKind::Definition(_) => loaded.defs.push(unit),
            UnitKind::Implementation(im) => {
                import_queue.push(im.name.name.clone());
                loaded.impls.push(unit);
            }
            UnitKind::Program(_) => mains.push(unit),
        }
    }
    load_imported(
        cli,
        opts,
        &search_dirs(cli, m2_sources),
        import_queue,
        &mut loaded,
    );
    if mains.len() > 1 {
        fail(format!(
            "badc: error: expected at most one program MODULE, found {}",
            mains.len()
        ));
    }
    loaded.main = mains.pop();
    loaded
}

/// Load the definition and implementation modules the imports in `queue`
/// name from `dirs`, and the ones theirs name; a bundled library module is
/// loaded from a directory only when one holds its definition.
fn load_imported(
    cli: &Cli,
    opts: &ParseOptions,
    dirs: &[PathBuf],
    mut queue: Vec<String>,
    loaded: &mut Loaded,
) {
    let unit_name = |u: &LoadedUnit| match &u.unit.kind {
        UnitKind::Definition(dm) => Some(dm.name.name.clone()),
        UnitKind::Implementation(im) => Some(im.name.name.clone()),
        UnitKind::Program(_) => None,
    };
    let mut loaded_defs: BTreeSet<String> = loaded.defs.iter().filter_map(unit_name).collect();
    let mut loaded_impls: BTreeSet<String> = loaded.impls.iter().filter_map(unit_name).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut q_idx = 0usize;
    while q_idx < queue.len() {
        let mod_name = queue[q_idx].clone();
        q_idx += 1;
        if !seen.insert(mod_name.clone()) || mod_name == "SYSTEM" || mod_name == "__M2RT" {
            continue;
        }
        if !cli.front.m2_no_stdlib
            && is_stdlib_module(&mod_name)
            && find_module_file(dirs, &mod_name, true).is_none()
        {
            continue;
        }
        if !loaded_defs.contains(&mod_name)
            && let Some(def_path) = find_module_file(dirs, &mod_name, true)
        {
            let path_str = def_path.to_string_lossy().into_owned();
            let unit = load_and_parse(&path_str, read_or_exit(&def_path), opts);
            if matches!(unit.unit.kind, UnitKind::Definition(_)) {
                collect_unit_imports(&unit.unit, &mut queue);
                loaded_defs.insert(mod_name.clone());
                loaded.defs.push(unit);
            }
        }
        if !loaded_impls.contains(&mod_name)
            && let Some(imp_path) = find_module_file(dirs, &mod_name, false)
        {
            if cli.compile_only {
                loaded.external.insert(mod_name.clone());
                continue;
            }
            let path_str = imp_path.to_string_lossy().into_owned();
            let unit = load_and_parse(&path_str, read_or_exit(&imp_path), opts);
            if matches!(unit.unit.kind, UnitKind::Implementation(_)) {
                collect_unit_imports(&unit.unit, &mut queue);
                loaded_impls.insert(mod_name.clone());
                loaded.impls.push(unit);
            }
        }
    }
}

/// Analyze the loaded units with the library modules they import.
fn analyze_loaded(cli: &Cli, loaded: &Loaded, primary_path: &str) -> TypedProgram {
    let raw_defs: Vec<CompilationUnit> = loaded.defs.iter().map(|u| u.unit.clone()).collect();
    let raw_impls: Vec<CompilationUnit> = loaded.impls.iter().map(|u| u.unit.clone()).collect();
    let main_unit = loaded.main.as_ref().map(|m| &m.unit);
    let (std_defs, std_impls) = if cli.front.m2_no_stdlib {
        (Vec::new(), Vec::new())
    } else {
        match resolve_stdlib_modules_for_target(&raw_defs, &raw_impls, main_unit, cli.target) {
            Ok(pair) => pair,
            Err(errs) => {
                print_m2_errors(&errs, "<stdlib>", "", &LineMap::new(""));
                std::process::exit(1);
            }
        }
    };
    let def_refs: Vec<&CompilationUnit> = (std_defs.iter())
        .chain(loaded.defs.iter().map(|u| &u.unit))
        .collect();
    let impl_refs: Vec<&CompilationUnit> = (std_impls.iter())
        .chain(loaded.impls.iter().map(|u| &u.unit))
        .collect();
    let analyzed = analyze_modules_with_external(
        &def_refs,
        &impl_refs,
        main_unit,
        &loaded.external,
        cli.target,
    );
    let units: Vec<&LoadedUnit> = (loaded.main.iter())
        .chain(loaded.impls.iter())
        .chain(loaded.defs.iter())
        .collect();
    let diagnostics = analyzed.as_ref().map_or_else(|e| e, |t| &t.warnings);
    match (
        report_m2_diagnostics(cli, diagnostics, &units, primary_path),
        analyzed,
    ) {
        (Ok(()), Ok(t)) => t,
        _ => std::process::exit(1),
    }
}

/// Compile, run or link a set of inputs with Modula-2 sources among them:
/// load the units and the modules their imports reach, analyze them, and
/// lower the program; C and assembly sources, objects, archives and
/// libraries join it as each mode joins them.
pub(crate) fn run_modula2(cli: Cli, mut inputs: Inputs, stdin: &StdinSource) {
    let part = Partition::new(&cli, &inputs);
    refuse_unsupported(&cli, &inputs, &part);
    let parse_opts = ParseOptions {
        dialect: select_dialect(&cli, &part.m2),
        defines: cli.front.defines.clone(),
        undefines: cli.front.undefines.clone(),
        target: Some(cli.target),
        ..ParseOptions::default()
    };
    let loaded = load_units(&cli, &part.m2, stdin, &parse_opts);
    if loaded.main.is_none()
        && !cli.syntax_only
        && !cli.compile_only
        && !part.has_mixed()
        && !cli.link.no_entry
        && !matches!(cli.mode, Mode::SharedLibrary | Mode::BuildArchive)
    {
        fail(
            "badc: error: no program MODULE found (provide a program MODULE, a C input defining main, or -c / -S / -fsyntax-only / --shared / --ar)",
        );
    }
    let primary_path = (loaded.main.as_ref())
        .or_else(|| loaded.impls.first())
        .or_else(|| loaded.defs.first())
        .map(|u| u.path.clone())
        .unwrap_or_else(|| String::from("<modula2>"));
    let typed = analyze_loaded(&cli, &loaded, &primary_path);
    if cli.syntax_only {
        if part.has_c_sources() {
            inputs.sources = part.other;
            super::objects::check_syntax(&cli, &inputs, stdin);
        }
        return;
    }
    let names: Vec<(u32, String)> = (loaded.main.iter())
        .chain(&loaded.impls)
        .chain(&loaded.defs)
        .map(|u| (u.unit.span.unit, u.path.clone()))
        .collect();
    use badc::Subsystem as S;
    let hosted = !cli.freestanding
        && (!cli.target.is_wasm() || cli.target.is_wasi())
        && matches!(cli.link.subsystem, None | Some(S::Console | S::Windows));
    let checks = !cli.front.m2_no_checks;
    let mut program = lower_to_program_named(&typed, cli.target, checks, hosted, &names);
    let units: Vec<&LoadedUnit> = (loaded.main.iter())
        .chain(loaded.impls.iter())
        .chain(loaded.defs.iter())
        .collect();
    match badc::m2::link_pragmas(units.iter().map(|u| &u.unit)) {
        Ok(libs) => program.default_libs = libs,
        Err(errs) => {
            let _ = report_m2_diagnostics(&cli, &errs, &units, &primary_path);
            std::process::exit(1);
        }
    }
    let main_path = loaded.main.as_ref().map(|m| m.path.as_str());
    if matches!(cli.mode, Mode::Interp | Mode::Jit) {
        super::native_link::refuse_in_process_wasm_target(&cli);
        let exec = run_in_process(cli, inputs, stdin, program, part, &primary_path, main_path);
        return super::hand_off(exec);
    }
    if cli.compile_only {
        return write_relocatable(&cli, inputs, stdin, program, part, &primary_path);
    }
    if cli.mode == Mode::BuildArchive {
        return write_archive(&cli, inputs, stdin, program, part, &primary_path);
    }
    if matches!(cli.mode, Mode::NativeExecutable | Mode::SharedLibrary) {
        let default_stem = remap_inputs_for_link(
            &mut inputs,
            part.other,
            &part.old_to_new,
            main_path,
            &primary_path,
        );
        let stem = Some(default_stem.as_str());
        if cli.target.is_wasm() {
            let bytes = emit_m2_wasm_bytes(&cli, &program);
            super::native_link::link_wasm_bytes_with_prebuilt(
                &cli,
                inputs,
                stdin,
                &bytes,
                &primary_path,
                stem,
            );
            return;
        }
        let placed = cli.exec_form().placed() && cli.target.binary_format() == BinaryFormat::Elf;
        let shared = cli.mode == Mode::SharedLibrary;
        let m2_obj = emit_m2_object(&cli, &program, &primary_path, shared, !placed);
        super::native_link::link_image_with_prebuilt(&cli, inputs, stdin, vec![m2_obj], stem);
        return;
    }
    unreachable!(
        "every supported Modula-2 mode was handled above: {}",
        cli.mode.flag_name()
    );
}

/// Run the program under `--interp` or `--jit`: with objects, archives or
/// assembly through the shared JIT link, otherwise with the C sources
/// compiled to programs joined to the run.
fn run_in_process(
    cli: Cli,
    inputs: Inputs,
    stdin: &StdinSource,
    program: badc::Program,
    part: Partition,
    primary_path: &str,
    main_path: Option<&str>,
) -> super::Exec {
    let argv0 = main_path
        .map(String::from)
        .or_else(|| part.other.first().cloned())
        .unwrap_or_else(|| primary_path.to_string());
    let mut prog_args: Vec<String> = vec![argv0];
    if inputs.prog_args_start < cli.positional.len() {
        prog_args.extend(cli.positional[inputs.prog_args_start..].iter().cloned());
    }
    if cli.mode == Mode::Jit && (part.has_objects_or_archives || part.has_asm) {
        return run_jit_linked(
            cli,
            inputs,
            stdin,
            program,
            primary_path,
            main_path,
            part.other,
            &part.old_to_new,
            &prog_args,
        );
    }
    let mut progs = vec![program];
    progs.extend(compile_c_for_run(&cli, stdin, &part.other));
    let (mut primary, mut extras) = split_entry(progs);
    if cli.mode == Mode::Jit {
        for (name, path) in jit_dylibs(&inputs) {
            primary.add_runtime_dylib(name.clone(), path.clone());
            for extra in &mut extras {
                extra.add_runtime_dylib(name.clone(), path.clone());
            }
        }
    }
    let base = super::native_link::embedded_compile_options(&cli, "on-demand.c");
    let mut defines = vec![(run_macro(&cli).to_string(), "1".to_string())];
    defines.extend(base.defines.iter().cloned());
    let target = if cli.mode == Mode::Interp {
        primary.target
    } else {
        badc::Target::host()
    };
    let sources = OnDemandSources::new(target, base.with_defines(defines))
        .with_required(cli.link.required.clone())
        .with_programs(extras);
    if cli.mode == Mode::Interp {
        run_vm(&cli, primary, &sources, prog_args)
    }
    run_jit(&cli, &primary, &sources, &prog_args)
}

/// The macro a C source of an in-process run sees defined.
fn run_macro(cli: &Cli) -> &'static str {
    match cli.mode {
        Mode::Jit => "__BADC_JIT__",
        _ => "__BADC_INTERP__",
    }
}

/// Each C source of an in-process run, compiled to a program of its own.
fn compile_c_for_run(cli: &Cli, stdin: &StdinSource, paths: &[String]) -> Vec<badc::Program> {
    let stderr_is_tty = color_diagnostics();
    let mut progs = Vec::with_capacity(paths.len());
    for c_path in paths {
        let contents = if c_path == "-" {
            stdin.read()
        } else {
            match std::fs::read_to_string(c_path) {
                Ok(s) => s,
                Err(e) => fail(format!("badc: error: cannot read `{c_path}`: {e}")),
            }
        };
        let base_opts = cli.front.compile_options(c_path);
        let mut defines = vec![(run_macro(cli).to_string(), "1".to_string())];
        defines.extend(base_opts.defines.iter().cloned());
        let copts = base_opts
            .with_defines(defines)
            .with_no_entry_point(true)
            .with_track_includes(cli.front.show_includes);
        let compiler = Compiler::with_options(contents, cli.target, copts);
        if cli.front.show_includes {
            for line in compiler.include_trace() {
                eprintln!("{line}");
            }
        }
        let c_prog = match compiler.compile() {
            Ok(p) => p,
            Err(e) => {
                eprint_error("", &e);
                std::process::exit(1);
            }
        };
        for line in &c_prog.notes {
            eprintln!("{}", colorize_diagnostic(line, stderr_is_tty));
        }
        for d in &c_prog.warnings {
            eprintln!("{}", rendered(d, stderr_is_tty));
        }
        if (c_prog.warnings.iter()).any(|d| d.level == badc::diag::Level::Error) {
            fail("badc: error: warnings treated as errors");
        }
        progs.push(c_prog);
    }
    progs
}

/// The one program defining `main`, and the others.
fn split_entry(progs: Vec<badc::Program>) -> (badc::Program, Vec<badc::Program>) {
    let mut entry = None;
    let mut extras = Vec::new();
    for p in progs {
        if p.entry_name.is_none() {
            extras.push(p);
        } else if entry.is_some() {
            fail("badc: error: multiple main() definitions across C and Modula-2 inputs");
        } else {
            entry = Some(p);
        }
    }
    let Some(entry) = entry else {
        fail("badc: error: no main() entry point defined across C and Modula-2 inputs");
    };
    (entry, extras)
}

/// The shared libraries a `--jit` run opens, each under a name of its own;
/// a `.tbd` stub stands for the library its install name names.
fn jit_dylibs(inputs: &Inputs) -> Vec<(String, String)> {
    (inputs.shared_libs.iter())
        .zip(&inputs.shared_lib_paths)
        .enumerate()
        .map(|(idx, (lib, raw_path))| {
            let path = if raw_path.ends_with(".tbd") {
                lib.soname.clone()
            } else {
                std::path::absolute(Path::new(raw_path))
                    .unwrap_or_else(|_| PathBuf::from(raw_path))
                    .to_string_lossy()
                    .into_owned()
            };
            (format!("__badc_m2_jit_dylib_{idx}"), path)
        })
        .collect()
}

fn run_vm(cli: &Cli, primary: badc::Program, sources: &OnDemandSources, args: Vec<String>) -> ! {
    let mut vm = Vm::with_sources(primary, badc::StdHost::default(), sources).with_args(args);
    if cli.track_pointers {
        vm = vm.with_pointer_tracking();
    }
    if cli.trace {
        vm = vm.with_trace();
    }
    if cli.codegen.dump_ssa {
        eprint!("{}", vm.ssa_dump());
    }
    match vm.run() {
        Ok(res) => {
            use std::io::Write;
            let _ = std::io::stdout().flush();
            let _ = std::io::stderr().flush();
            std::process::exit(res as i32);
        }
        Err(e) => fail(e),
    }
}

fn run_jit(
    cli: &Cli,
    primary: &badc::Program,
    sources: &OnDemandSources,
    args: &[String],
) -> super::Exec {
    let mut jit_opts = NativeOptions::new()
        .with_inline_cap(cli.codegen.inline_cap)
        .with_diag(cli.front.diag.clone());
    jit_opts.fixed_regs = cli.codegen.fixed_regs;
    jit_opts.frame_larger_than = cli.codegen.frame_larger_than;
    jit_opts.dump_ssa = cli.codegen.dump_ssa;
    if cli.codegen.verify_ssa {
        jit_opts = jit_opts.with_verify_ssa();
    }
    if cli.front.optimize {
        jit_opts = jit_opts.with_optimize();
    }
    let tty = color_diagnostics();
    let mut report = |d: &badc::diag::Diagnostic| {
        eprintln!("{}", rendered(d, tty));
    };
    super::jit_exec(primary, args, jit_opts, sources, &mut report)
}

/// `-c` / `-S`: the program's relocatable object or listing, then each C
/// or assembly source's.
fn write_relocatable(
    cli: &Cli,
    mut inputs: Inputs,
    stdin: &StdinSource,
    program: badc::Program,
    part: Partition,
    primary_path: &str,
) {
    let pic_link = super::objects::pic_link_default(cli);
    let mut reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
    reloc_opts.listing = cli.assembly;
    let bytes = match badc::emit_native_reporting(program, cli.target, reloc_opts, None) {
        Ok(emit) if cli.assembly => emit.listing.into_bytes(),
        Ok(emit) => emit.image,
        Err(e) => {
            eprint_error("badc: ", &e);
            std::process::exit(1);
        }
    };
    let ext = if cli.assembly { "s" } else { "o" };
    match cli.output_path.as_deref() {
        Some(out) if cli.assembly && out == Path::new("-") => {
            use std::io::Write;
            if let Err(e) = std::io::stdout().write_all(&bytes) {
                fail(format!("badc: error: failed to write the listing: {e}"));
            }
            return;
        }
        Some(out) => write_output(out, &bytes, cli.target, cli.quiet, false),
        None => {
            let out = Path::new(primary_path)
                .with_extension(ext)
                .file_name()
                .map(PathBuf::from)
                .unwrap_or_else(|| Path::new(primary_path).with_extension(ext));
            write_output(&out, &bytes, cli.target, cli.quiet, false);
        }
    }
    if part.has_c_sources() {
        inputs.sources = part.other;
        super::objects::compile_objects(cli, &inputs, stdin);
    }
}

/// `--ar`: the program's object as a member beside the other inputs'.
fn write_archive(
    cli: &Cli,
    mut inputs: Inputs,
    stdin: &StdinSource,
    program: badc::Program,
    part: Partition,
    primary_path: &str,
) {
    let pic_link = super::objects::pic_link_default(cli);
    let reloc_opts = cli
        .codegen
        .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
    let bytes = match emit_native_with_options(&program, cli.target, reloc_opts) {
        Ok(b) => b,
        Err(e) => {
            eprint_error("badc: ", &e);
            std::process::exit(1);
        }
    };
    let base = Path::new(primary_path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("modula2"));
    inputs.sources = part.other;
    let member = vec![(format!("{base}.o"), bytes)];
    super::objects::build_archive_with_prebuilt(cli, &inputs, stdin, member);
}

fn emit_m2_wasm_bytes(cli: &Cli, program: &badc::Program) -> Vec<u8> {
    let mut reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, false, &cli.front.diag);
    reloc_opts.dump_ssa = cli.codegen.dump_ssa;
    if cli.codegen.verify_ssa {
        reloc_opts = reloc_opts.with_verify_ssa();
    }
    match emit_native_with_options(program, cli.target, reloc_opts) {
        Ok(b) => b,
        Err(e) => {
            eprint_error("badc: ", &e);
            std::process::exit(1);
        }
    }
}

fn emit_m2_object(
    cli: &Cli,
    program: &badc::Program,
    source_name: &str,
    shared: bool,
    pic_link: bool,
) -> badc::NativeObject {
    let mut reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
    if shared {
        reloc_opts.pic = true;
        reloc_opts.pie = false;
    }
    reloc_opts.dump_ssa = cli.codegen.dump_ssa;
    if cli.codegen.verify_ssa {
        reloc_opts = reloc_opts.with_verify_ssa();
    }
    let bytes = match emit_native_with_options(program, cli.target, reloc_opts) {
        Ok(b) => b,
        Err(e) => {
            eprint_error("badc: ", &e);
            std::process::exit(1);
        }
    };
    let mut obj = match parse_native_elf(&bytes) {
        Ok(o) => o,
        Err(e) => {
            eprint_diagnostic(format!("badc: error: parse relocatable object: {e}"));
            std::process::exit(1);
        }
    };
    obj.source = source_name.to_string();
    obj
}

fn remap_inputs_for_link(
    inputs: &mut Inputs,
    non_m2_sources: Vec<String>,
    old_to_new: &[Option<usize>],
    main_path: Option<&str>,
    primary_path: &str,
) -> String {
    let mut remapped = Vec::with_capacity(inputs.ordered.len());
    for item in core::mem::take(&mut inputs.ordered) {
        match item {
            LinkInput::Source(old_idx) => {
                if let Some(new_idx) = old_to_new.get(old_idx).copied().flatten() {
                    remapped.push(LinkInput::Source(new_idx));
                }
            }
            other => remapped.push(other),
        }
    }
    let default_stem = main_path
        .map(String::from)
        .or_else(|| non_m2_sources.first().cloned())
        .unwrap_or_else(|| primary_path.to_string());
    inputs.sources = non_m2_sources;
    inputs.ordered = remapped;
    default_stem
}

/// Link Modula-2 with object, archive and library inputs and run it,
/// through the shared `--jit` link.
#[allow(clippy::too_many_arguments)]
fn run_jit_linked(
    cli: Cli,
    mut inputs: Inputs,
    stdin: &StdinSource,
    program: badc::Program,
    primary_path: &str,
    main_path: Option<&str>,
    non_m2_sources: Vec<String>,
    old_to_new: &[Option<usize>],
    prog_args: &[String],
) -> super::Exec {
    let m2_obj = emit_m2_object(&cli, &program, primary_path, true, true);
    let default_stem = remap_inputs_for_link(
        &mut inputs,
        non_m2_sources,
        old_to_new,
        main_path,
        primary_path,
    );
    super::jit_link::run_jit_linked(
        cli,
        inputs,
        stdin,
        vec![m2_obj],
        Some(&default_stem),
        prog_args,
    )
}
