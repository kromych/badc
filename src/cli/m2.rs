use std::collections::BTreeSet;
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};

use badc::m2::{
    CompilationUnit, Dialect, LineMap, ParseError, ParseOptions, UnitKind,
    analyze_modules_with_external, is_stdlib_module, lower_to_program_with_options,
    parse_with_options, resolve_stdlib_modules_opt, stdlib::collect_unit_imports,
};
use badc::{
    BinaryFormat, Compiler, NativeOptions, OnDemandSources, Vm, emit_native_with_options,
    jit_run_with_sources, parse_native_elf,
};

use super::args::Cli;
use super::diag::{colorize_diagnostic, eprint_diagnostic, eprint_error, rendered};
use super::inputs::{Inputs, LinkInput, StdinSource};
use super::options::Mode;
use super::output::write_output;

fn read_source_text(path: &Path) -> Result<String, std::io::Error> {
    let bytes = std::fs::read(path)?;
    match String::from_utf8(bytes) {
        Ok(s) => Ok(s),
        Err(e) => Ok(e.into_bytes().into_iter().map(char::from).collect()),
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

fn print_m2_errors(errors: &[ParseError], file: &str, source: &str, line_map: &LineMap) {
    let tty = std::io::stderr().is_terminal();
    for err in errors {
        let diag = err.to_diagnostic(file, source, line_map);
        eprintln!("{}", rendered(&diag, tty));
    }
}

fn load_and_parse(path: &str, source: String, opts: &ParseOptions) -> LoadedUnit {
    let line_map = LineMap::new(&source);
    match parse_with_options(&source, opts.clone()) {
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

pub(crate) fn run_modula2(cli: Cli, mut inputs: Inputs, stdin: &StdinSource) {
    let mut m2_sources: Vec<String> = Vec::new();
    let mut non_m2_sources: Vec<String> = Vec::new();
    let mut old_to_new: Vec<Option<usize>> = Vec::with_capacity(inputs.sources.len());
    for src in &inputs.sources {
        if cli.front.source_kind(src).is_modula2() {
            m2_sources.push(src.clone());
            old_to_new.push(None);
        } else {
            old_to_new.push(Some(non_m2_sources.len()));
            non_m2_sources.push(src.clone());
        }
    }
    let has_c_sources = !non_m2_sources.is_empty();
    let has_objects_or_archives = !inputs.objects.is_empty() || !inputs.archives.is_empty();
    let has_binary_inputs = has_objects_or_archives || !inputs.shared_libs.is_empty();
    let has_asm = non_m2_sources
        .iter()
        .any(|s| cli.front.source_kind(s).is_asm());
    let has_mixed = has_c_sources || has_binary_inputs;

    let in_process = matches!(cli.mode, Mode::Interp | Mode::Jit);
    if cli.mode == Mode::Interp && (has_binary_inputs || has_asm) {
        eprint_diagnostic(
            "badc: error: mixing Modula-2 with assembly, object, archive, or library inputs requires --jit or native linking",
        );
        std::process::exit(1);
    }
    if let Some(flag) = &cli.codegen.code_mode_flag {
        eprint_diagnostic(format!(
            "badc: error: `{flag}` is not supported for Modula-2 inputs"
        ));
        std::process::exit(1);
    }
    if cli.deps.is_some() || cli.dump_records || cli.dump_prototypes || cli.dump_enumerators {
        eprint_diagnostic(
            "badc: error: dependency and C metadata dump options are not supported for Modula-2 inputs",
        );
        std::process::exit(1);
    }
    if cli.compile_only {
        if !inputs.archives.is_empty() || cli.link.lib_names().next().is_some() {
            eprintln!(
                "badc: -c is incompatible with archive inputs / -l flags \
                 (object emit doesn't involve linking)"
            );
            std::process::exit(1);
        }
        if has_c_sources && cli.output_path.is_some() {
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
        eprint_diagnostic(format!(
            "badc: error: mode {} is not supported for Modula-2 inputs",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }

    let dialect = select_dialect(&cli, &m2_sources);
    let use_stdlib = !cli.front.m2_no_stdlib;
    let parse_opts = ParseOptions {
        dialect,
        defines: cli.front.defines.clone(),
        undefines: cli.front.undefines.clone(),
        ..ParseOptions::default()
    };

    let mut search_dirs: Vec<PathBuf> = Vec::new();
    let mut push_dir = |dir: PathBuf| {
        if !search_dirs.contains(&dir) {
            search_dirs.push(dir);
        }
    };
    for s in &m2_sources {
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

    let mut def_units: Vec<LoadedUnit> = Vec::new();
    let mut impl_units: Vec<LoadedUnit> = Vec::new();
    let mut main_units: Vec<LoadedUnit> = Vec::new();
    let mut loaded_defs: BTreeSet<String> = BTreeSet::new();
    let mut loaded_impls: BTreeSet<String> = BTreeSet::new();
    let mut import_queue: Vec<String> = Vec::new();

    for src_path in &m2_sources {
        let contents = if src_path == "-" {
            stdin.read()
        } else {
            match read_source_text(Path::new(src_path)) {
                Ok(s) => s,
                Err(e) => {
                    eprint_diagnostic(format!("badc: error: cannot read `{src_path}`: {e}"));
                    std::process::exit(1);
                }
            }
        };
        let loaded = load_and_parse(src_path, contents, &parse_opts);
        collect_unit_imports(&loaded.unit, &mut import_queue);
        match &loaded.unit.kind {
            UnitKind::Definition(dm) => {
                loaded_defs.insert(dm.name.name.clone());
                def_units.push(loaded);
            }
            UnitKind::Implementation(im) => {
                import_queue.push(im.name.name.clone());
                loaded_impls.insert(im.name.name.clone());
                impl_units.push(loaded);
            }
            UnitKind::Program(_) => main_units.push(loaded),
        }
    }

    // Auto-discover imported non-stdlib modules from source and `-I` directories.
    let mut seen_imports: BTreeSet<String> = BTreeSet::new();
    let mut external_m2_mods: BTreeSet<String> = BTreeSet::new();
    let mut q_idx = 0usize;
    while q_idx < import_queue.len() {
        let mod_name = import_queue[q_idx].clone();
        q_idx += 1;
        if !seen_imports.insert(mod_name.clone()) {
            continue;
        }
        if mod_name == "SYSTEM" || mod_name == "__M2RT" {
            continue;
        }
        if use_stdlib && is_stdlib_module(&mod_name) {
            continue;
        }
        if !loaded_defs.contains(&mod_name)
            && let Some(def_path) = find_module_file(&search_dirs, &mod_name, true)
        {
            let path_str = def_path.to_string_lossy().into_owned();
            let text = match read_source_text(&def_path) {
                Ok(s) => s,
                Err(e) => {
                    eprint_diagnostic(format!("badc: error: cannot read `{path_str}`: {e}"));
                    std::process::exit(1);
                }
            };
            let loaded = load_and_parse(&path_str, text, &parse_opts);
            if matches!(loaded.unit.kind, UnitKind::Definition(_)) {
                collect_unit_imports(&loaded.unit, &mut import_queue);
                loaded_defs.insert(mod_name.clone());
                def_units.push(loaded);
            }
        }
        if !loaded_impls.contains(&mod_name)
            && let Some(imp_path) = find_module_file(&search_dirs, &mod_name, false)
        {
            if cli.compile_only {
                external_m2_mods.insert(mod_name.clone());
            } else {
                let path_str = imp_path.to_string_lossy().into_owned();
                let text = match read_source_text(&imp_path) {
                    Ok(s) => s,
                    Err(e) => {
                        eprint_diagnostic(format!("badc: error: cannot read `{path_str}`: {e}"));
                        std::process::exit(1);
                    }
                };
                let loaded = load_and_parse(&path_str, text, &parse_opts);
                if matches!(loaded.unit.kind, UnitKind::Implementation(_)) {
                    collect_unit_imports(&loaded.unit, &mut import_queue);
                    loaded_impls.insert(mod_name.clone());
                    impl_units.push(loaded);
                }
            }
        }
    }

    if main_units.len() > 1 {
        eprint_diagnostic(format!(
            "badc: error: expected at most one program MODULE, found {}",
            main_units.len()
        ));
        std::process::exit(1);
    }
    let main_loaded = main_units.pop();
    if main_loaded.is_none()
        && !cli.syntax_only
        && !cli.compile_only
        && !has_mixed
        && !matches!(cli.mode, Mode::SharedLibrary | Mode::BuildArchive)
    {
        eprint_diagnostic(
            "badc: error: no program MODULE found (provide a program MODULE, a C input defining main, or -c / -S / -fsyntax-only / --shared / --ar)",
        );
        std::process::exit(1);
    }
    let primary_path = main_loaded
        .as_ref()
        .or_else(|| impl_units.first())
        .or_else(|| def_units.first())
        .map(|u| u.path.clone())
        .unwrap_or_else(|| String::from("<modula2>"));

    let raw_defs: Vec<CompilationUnit> = def_units.iter().map(|u| u.unit.clone()).collect();
    let raw_impls: Vec<CompilationUnit> = impl_units.iter().map(|u| u.unit.clone()).collect();
    let main_unit_ref = main_loaded.as_ref().map(|m| &m.unit);
    let (std_defs, std_impls) = if use_stdlib {
        match resolve_stdlib_modules_opt(&raw_defs, &raw_impls, main_unit_ref) {
            Ok(pair) => pair,
            Err(errs) => {
                let empty_map = LineMap::new("");
                print_m2_errors(&errs, "<stdlib>", "", &empty_map);
                std::process::exit(1);
            }
        }
    } else {
        (Vec::new(), Vec::new())
    };

    let mut def_refs: Vec<&CompilationUnit> = Vec::with_capacity(std_defs.len() + def_units.len());
    for u in &std_defs {
        def_refs.push(u);
    }
    for u in &def_units {
        def_refs.push(&u.unit);
    }
    let mut impl_refs: Vec<&CompilationUnit> =
        Vec::with_capacity(std_impls.len() + impl_units.len());
    for u in &std_impls {
        impl_refs.push(u);
    }
    for u in &impl_units {
        impl_refs.push(&u.unit);
    }

    let typed = match analyze_modules_with_external(
        &def_refs,
        &impl_refs,
        main_unit_ref,
        &external_m2_mods,
    ) {
        Ok(t) => t,
        Err(errs) => {
            if let Some(u) = main_loaded
                .as_ref()
                .or_else(|| impl_units.first())
                .or_else(|| def_units.first())
            {
                print_m2_errors(&errs, &u.path, &u.source, &u.line_map);
            } else {
                let empty_map = LineMap::new("");
                print_m2_errors(&errs, &primary_path, "", &empty_map);
            }
            std::process::exit(1);
        }
    };

    if cli.syntax_only {
        if has_c_sources {
            inputs.sources = non_m2_sources;
            super::objects::check_syntax(&cli, &inputs, stdin);
        }
        return;
    }

    let program = lower_to_program_with_options(&typed, cli.target, !cli.front.m2_no_checks);

    let argv0 = main_loaded
        .as_ref()
        .map(|m| m.path.clone())
        .or_else(|| non_m2_sources.first().cloned())
        .unwrap_or_else(|| primary_path.clone());
    let mut prog_args: Vec<String> = vec![argv0];
    if inputs.prog_args_start < cli.positional.len() {
        prog_args.extend(cli.positional[inputs.prog_args_start..].iter().cloned());
    }

    if in_process {
        if cli.mode == Mode::Jit && (has_objects_or_archives || has_asm) {
            run_jit_linked(
                cli,
                inputs,
                stdin,
                program,
                &primary_path,
                main_loaded.as_ref().map(|m| m.path.as_str()),
                non_m2_sources,
                &old_to_new,
                &prog_args,
            );
        }

        let (mut primary_prog, mut extra_progs) = if non_m2_sources.is_empty() {
            if program.entry_name.is_none() {
                eprint_diagnostic(
                    "badc: error: no main() entry point defined across C and Modula-2 inputs",
                );
                std::process::exit(1);
            }
            (program, Vec::new())
        } else {
            let run_macro = match cli.mode {
                Mode::Jit => "__BADC_JIT__",
                _ => "__BADC_INTERP__",
            };
            let stderr_is_tty = std::io::stderr().is_terminal();
            let mut all_progs = vec![program];
            for c_path in &non_m2_sources {
                let contents = if c_path == "-" {
                    stdin.read()
                } else {
                    match std::fs::read_to_string(c_path) {
                        Ok(s) => s,
                        Err(e) => {
                            eprint_diagnostic(format!("badc: error: cannot read `{c_path}`: {e}"));
                            std::process::exit(1);
                        }
                    }
                };
                let base_opts = cli.front.compile_options(c_path);
                let mut defines = vec![(run_macro.to_string(), "1".to_string())];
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
                if c_prog
                    .warnings
                    .iter()
                    .any(|d| d.level == badc::diag::Level::Error)
                {
                    eprint_diagnostic("badc: error: warnings treated as errors");
                    std::process::exit(1);
                }
                all_progs.push(c_prog);
            }
            let mut entry_prog = None;
            let mut extras = Vec::new();
            for p in all_progs {
                if p.entry_name.is_some() {
                    if entry_prog.is_some() {
                        eprint_diagnostic(
                            "badc: error: multiple main() definitions across C and Modula-2 inputs",
                        );
                        std::process::exit(1);
                    }
                    entry_prog = Some(p);
                } else {
                    extras.push(p);
                }
            }
            let Some(primary) = entry_prog else {
                eprint_diagnostic(
                    "badc: error: no main() entry point defined across C and Modula-2 inputs",
                );
                std::process::exit(1);
            };
            (primary, extras)
        };

        if cli.mode == Mode::Jit && !inputs.shared_libs.is_empty() {
            let jit_dylibs: Vec<(String, String)> = inputs
                .shared_libs
                .iter()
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
                .collect();
            for (name, path) in &jit_dylibs {
                primary_prog.add_runtime_dylib(name.clone(), path.clone());
                for extra in &mut extra_progs {
                    extra.add_runtime_dylib(name.clone(), path.clone());
                }
            }
        }

        let make_sources = |target: badc::Target, extras: Vec<badc::Program>| {
            let run_macro = match cli.mode {
                Mode::Jit => "__BADC_JIT__",
                _ => "__BADC_INTERP__",
            };
            let base = super::native_link::embedded_compile_options(&cli, "on-demand.c");
            let mut defines = vec![(run_macro.to_string(), "1".to_string())];
            defines.extend(base.defines.iter().cloned());
            OnDemandSources::new(target, base.with_defines(defines))
                .with_required(cli.link.required.clone())
                .with_programs(extras)
        };

        if cli.mode == Mode::Interp {
            let sources = make_sources(primary_prog.target, extra_progs);
            let mut vm = Vm::with_sources(primary_prog, badc::StdHost::default(), &sources)
                .with_args(prog_args);
            if cli.track_pointers {
                vm = vm.with_pointer_tracking();
            }
            if cli.trace {
                vm = vm.with_trace();
            }
            match vm.run() {
                Ok(res) => {
                    use std::io::Write;
                    let _ = std::io::stdout().flush();
                    let _ = std::io::stderr().flush();
                    std::process::exit(res as i32);
                }
                Err(e) => {
                    eprint_diagnostic(e);
                    std::process::exit(1);
                }
            }
        }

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
        let tty = std::io::stderr().is_terminal();
        let mut report = |d: &badc::diag::Diagnostic| {
            eprintln!("{}", rendered(d, tty));
        };
        let sources = make_sources(badc::Target::host(), extra_progs);
        match jit_run_with_sources(&primary_prog, &prog_args, jit_opts, &sources, &mut report) {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprint_diagnostic(e);
                std::process::exit(1);
            }
        }
    }

    if cli.compile_only {
        let pic_link = super::objects::pic_link_default(&cli);
        let mut reloc_opts =
            cli.codegen
                .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
        reloc_opts.listing = cli.assembly;
        let bytes = match badc::emit_native_reporting(program, cli.target, reloc_opts, None) {
            Ok(emit) => {
                if cli.assembly {
                    emit.listing.into_bytes()
                } else {
                    emit.image
                }
            }
            Err(e) => {
                eprint_diagnostic(format!("badc: error: {e}"));
                std::process::exit(1);
            }
        };
        let ext = if cli.assembly { "s" } else { "o" };
        if let Some(out) = cli.output_path.as_deref() {
            if cli.assembly && out == Path::new("-") {
                use std::io::Write;
                if let Err(e) = std::io::stdout().write_all(&bytes) {
                    eprint_diagnostic(format!("badc: error: failed to write the listing: {e}"));
                    std::process::exit(1);
                }
                return;
            }
            write_output(out, &bytes, cli.target, cli.quiet, false);
        } else {
            let out = Path::new(&primary_path)
                .with_extension(ext)
                .file_name()
                .map(PathBuf::from)
                .unwrap_or_else(|| Path::new(&primary_path).with_extension(ext));
            write_output(&out, &bytes, cli.target, cli.quiet, false);
        }
        if has_c_sources {
            inputs.sources = non_m2_sources;
            super::objects::compile_objects(&cli, &inputs, stdin);
        }
        return;
    }

    if cli.mode == Mode::BuildArchive {
        let pic_link = super::objects::pic_link_default(&cli);
        let reloc_opts =
            cli.codegen
                .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
        let bytes = match emit_native_with_options(&program, cli.target, reloc_opts) {
            Ok(b) => b,
            Err(e) => {
                eprint_diagnostic(format!("badc: error: {e}"));
                std::process::exit(1);
            }
        };
        let base = Path::new(&primary_path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| String::from("modula2"));
        inputs.sources = non_m2_sources;
        super::objects::build_archive_with_prebuilt(
            &cli,
            &inputs,
            stdin,
            vec![(format!("{base}.o"), bytes)],
        );
        return;
    }

    if matches!(cli.mode, Mode::NativeExecutable | Mode::SharedLibrary) {
        let placed = cli.exec_form().placed() && cli.target.binary_format() == BinaryFormat::Elf;
        let m2_obj = emit_m2_object(
            &cli,
            &program,
            &primary_path,
            cli.mode == Mode::SharedLibrary,
            !placed,
        );
        let default_stem = remap_inputs_for_link(
            &mut inputs,
            non_m2_sources,
            &old_to_new,
            main_loaded.as_ref().map(|m| m.path.as_str()),
            &primary_path,
        );
        super::native_link::link_image_with_prebuilt(
            &cli,
            inputs,
            stdin,
            vec![m2_obj],
            Some(&default_stem),
        );
        return;
    }

    unreachable!(
        "every supported Modula-2 mode was handled above: {}",
        cli.mode.flag_name()
    );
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
            eprint_diagnostic(format!("badc: error: {e}"));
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

fn create_private_jit_dir() -> Result<PathBuf, std::io::Error> {
    static JIT_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for _ in 0..64 {
        let seq = JIT_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = base.join(format!("badc_jit_{pid}_{nanos:x}_{seq}"));
        match std::fs::create_dir(&dir) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
                }
                return Ok(dir);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not allocate temporary JIT directory",
    ))
}

/// Link Modula-2 together with precompiled `.o` / `.a` / `.s` / shared-library
/// inputs into a temporary host shared library, load it in-process, and invoke
/// its `main(argc, argv)`. On POSIX the temporary file and directory are
/// unlinked immediately after `dlopen` so no files leak even on `HALT` / `exit`.
#[allow(clippy::too_many_arguments)]
fn run_jit_linked(
    mut cli: Cli,
    mut inputs: Inputs,
    stdin: &StdinSource,
    program: badc::Program,
    primary_path: &str,
    main_path: Option<&str>,
    non_m2_sources: Vec<String>,
    old_to_new: &[Option<usize>],
    prog_args: &[String],
) -> ! {
    let m2_obj = emit_m2_object(&cli, &program, primary_path, true, true);
    let default_stem = remap_inputs_for_link(
        &mut inputs,
        non_m2_sources,
        old_to_new,
        main_path,
        primary_path,
    );
    if !cli.freestanding && cli.target.binary_format() != BinaryFormat::Elf {
        inputs.target_libc = Some(badc::TargetCLibrary::new(cli.target));
    }
    let mut preload_dlls: Vec<PathBuf> = Vec::new();
    for (lib, raw_path) in inputs.shared_libs.iter_mut().zip(&inputs.shared_lib_paths) {
        if raw_path.ends_with(".tbd") {
            continue;
        }
        let abs =
            std::path::absolute(Path::new(raw_path)).unwrap_or_else(|_| PathBuf::from(raw_path));
        if cli.target.binary_format() == BinaryFormat::Pe {
            preload_dlls.push(abs);
        } else {
            lib.soname = abs.to_string_lossy().into_owned();
        }
    }

    let tmp_dir = match create_private_jit_dir() {
        Ok(d) => d,
        Err(e) => {
            eprint_diagnostic(format!("badc: error: {e}"));
            std::process::exit(1);
        }
    };
    let ext = cli.target.binary_format().shared_lib_ext();
    let tmp_path = tmp_dir.join(format!("jit_image.{ext}"));

    cli.mode = Mode::SharedLibrary;
    cli.output_path = Some(tmp_path.clone());
    cli.quiet = true;
    cli.link.export_all = true;
    cli.link.export_data = true;
    if !cli.link.required.iter().any(|s| s == "main") {
        cli.link.required.push(String::from("main"));
    }

    let mut prebuilt = vec![m2_obj];
    let run_init_arrays = cli.target.binary_format() != BinaryFormat::Elf;
    let entry_sym = if run_init_arrays {
        const TRAMPOLINE_SRC: &str = "\
typedef void (*__badc_fn)(void);\n\
extern __badc_fn __init_array_start[];\n\
extern __badc_fn __init_array_end[];\n\
extern __badc_fn __fini_array_start[];\n\
extern __badc_fn __fini_array_end[];\n\
extern int atexit(void (*)(void));\n\
extern int main(int argc, char **argv);\n\
static int __badc_m2_fini_ran = 0;\n\
static void __badc_m2_run_fini(void) {\n\
    if (__badc_m2_fini_ran) return;\n\
    __badc_m2_fini_ran = 1;\n\
    for (__badc_fn *p = __fini_array_end; p > __fini_array_start; ) {\n\
        --p;\n\
        if (*p) (*p)();\n\
    }\n\
}\n\
int __badc_m2_jit_entry(int argc, char **argv) {\n\
    atexit(__badc_m2_run_fini);\n\
    for (__badc_fn *p = __init_array_start; p < __init_array_end; ++p) {\n\
        if (*p) (*p)();\n\
    }\n\
    int rc = main(argc, argv);\n\
    __badc_m2_run_fini();\n\
    return rc;\n\
}\n";
        let copts = badc::CompileOptions::default().with_no_entry_point(true);
        let tramp_prog =
            match Compiler::with_options(TRAMPOLINE_SRC.to_string(), cli.target, copts).compile() {
                Ok(p) => p,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&tmp_dir);
                    eprint_error("", &e);
                    std::process::exit(1);
                }
            };
        let tramp_obj = emit_m2_object(&cli, &tramp_prog, "<jit-entry>", true, true);
        prebuilt.push(tramp_obj);
        c"__badc_m2_jit_entry"
    } else {
        c"main"
    };

    super::native_link::link_image_with_prebuilt(
        &cli,
        inputs,
        stdin,
        prebuilt,
        Some(&default_stem),
    );
    exec_linked_jit_image(&tmp_dir, &tmp_path, &preload_dlls, entry_sym, prog_args)
}

#[cfg(any(unix, windows))]
fn invoke_main(sym: *mut std::ffi::c_void, prog_args: &[String]) -> i32 {
    use std::ffi::{c_char, c_int, c_void};
    use std::io::Write;

    let mut bufs: Vec<Vec<u8>> = prog_args
        .iter()
        .map(|arg| {
            let mut b: Vec<u8> = arg.bytes().filter(|&c| c != 0).collect();
            b.push(0);
            b
        })
        .collect();
    let mut argv: Vec<*mut c_char> = bufs
        .iter_mut()
        .map(|b| b.as_mut_ptr() as *mut c_char)
        .collect();
    argv.push(std::ptr::null_mut());

    type MainFn = extern "C" fn(c_int, *mut *mut c_char) -> c_int;
    let main_fn: MainFn = unsafe { core::mem::transmute::<*mut c_void, MainFn>(sym) };
    let rc = main_fn(bufs.len() as c_int, argv.as_mut_ptr());
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    rc
}

#[cfg(unix)]
fn exec_linked_jit_image(
    tmp_dir: &Path,
    path: &Path,
    _preload_dlls: &[PathBuf],
    entry_sym: &std::ffi::CStr,
    prog_args: &[String],
) -> ! {
    use std::ffi::{CStr, CString, c_char, c_int, c_void};

    const RTLD_NOW: c_int = 2;
    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
        fn dlerror() -> *const c_char;
    }

    let c_path = match CString::new(path.to_string_lossy().as_bytes()) {
        Ok(s) => s,
        Err(_) => {
            let _ = std::fs::remove_dir_all(tmp_dir);
            eprint_diagnostic("badc: error: temporary JIT library path contains NUL byte");
            std::process::exit(1);
        }
    };
    let handle = unsafe { dlopen(c_path.as_ptr(), RTLD_NOW) };
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir(tmp_dir);
    if handle.is_null() {
        let detail = unsafe {
            let err = dlerror();
            if err.is_null() {
                String::from("dlopen failed")
            } else {
                CStr::from_ptr(err).to_string_lossy().into_owned()
            }
        };
        eprint_diagnostic(format!("badc: error: JIT load failed: {detail}"));
        std::process::exit(1);
    }

    let sym = unsafe { dlsym(handle, entry_sym.as_ptr()) };
    if sym.is_null() {
        unsafe {
            dlclose(handle);
        }
        eprint_diagnostic("badc: error: no main() entry point defined across inputs");
        std::process::exit(1);
    }

    let rc = invoke_main(sym, prog_args);
    // Keep the image mapped across process exit so guest `atexit` handlers and
    // ELF `DT_FINI_ARRAY` destructors run against valid code pages.
    std::process::exit(rc);
}

#[cfg(windows)]
fn exec_linked_jit_image(
    tmp_dir: &Path,
    path: &Path,
    preload_dlls: &[PathBuf],
    entry_sym: &std::ffi::CStr,
    prog_args: &[String],
) -> ! {
    use std::ffi::{c_char, c_int, c_void};
    use std::os::windows::ffi::OsStrExt;

    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn FreeLibrary(handle: *mut c_void) -> c_int;
        fn GetProcAddress(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    let encode_wide = |p: &Path| -> Vec<u16> {
        p.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };

    for dll in preload_dlls {
        let w = encode_wide(dll);
        let _ = unsafe { LoadLibraryW(w.as_ptr()) };
    }

    let w_path = encode_wide(path);
    let handle = unsafe { LoadLibraryW(w_path.as_ptr()) };
    if handle.is_null() {
        let err = std::io::Error::last_os_error();
        let _ = std::fs::remove_dir_all(tmp_dir);
        eprint_diagnostic(format!("badc: error: JIT load failed: {err}"));
        std::process::exit(1);
    }

    let sym = unsafe { GetProcAddress(handle, entry_sym.as_ptr()) };
    if sym.is_null() {
        unsafe {
            FreeLibrary(handle);
        }
        let _ = std::fs::remove_dir_all(tmp_dir);
        eprint_diagnostic("badc: error: no main() entry point defined across inputs");
        std::process::exit(1);
    }

    let rc = invoke_main(sym, prog_args);
    std::process::exit(rc);
}

#[cfg(not(any(unix, windows)))]
fn exec_linked_jit_image(
    tmp_dir: &Path,
    _path: &Path,
    _preload_dlls: &[PathBuf],
    _entry_sym: &std::ffi::CStr,
    _prog_args: &[String],
) -> ! {
    let _ = std::fs::remove_dir_all(tmp_dir);
    eprint_diagnostic(
        "badc: error: --jit with precompiled objects or archives is unsupported on this host",
    );
    std::process::exit(1);
}
