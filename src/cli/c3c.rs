//! CLI driver entry point for C3 (`.c3` / `.c3i`) translation units.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use badc::c3c::{
    C3Error, CompileOptions, LineMap, SourceUnit, collect_unit_embeds, collect_unit_imports,
    compile_units, is_stdlib_module, parse,
};
use badc::{NativeOptions, OnDemandSources, OutputKind, Vm, jit_run_with_sources};

use super::args::Cli;
use super::diag::{eprint_diagnostic, rendered};
use super::inputs::{
    Inputs, LinkInput, StdinSource, native_defined_globals, unreadable_object_reason,
};
use super::options::Mode;
use super::output::write_output;

struct LoadedUnit {
    path: String,
    source: String,
    map: LineMap,
    unit: SourceUnit,
}

/// Dispatch a CLI invocation containing one or more C3 sources.
pub(crate) fn run_c3c(cli: &Cli, mut inputs: Inputs, stdin: &StdinSource) {
    let mut c3_sources: Vec<String> = Vec::new();
    let mut remaining_sources: Vec<String> = Vec::new();
    let mut remap: Vec<Option<usize>> = Vec::with_capacity(inputs.sources.len());
    for src in core::mem::take(&mut inputs.sources) {
        if cli.front.source_kind(&src).is_c3() {
            remap.push(None);
            c3_sources.push(src);
        } else {
            let new_idx = remaining_sources.len();
            remap.push(Some(new_idx));
            remaining_sources.push(src);
        }
    }
    inputs.sources = remaining_sources;
    let mut new_ordered = Vec::with_capacity(inputs.ordered.len());
    for item in core::mem::take(&mut inputs.ordered) {
        match item {
            LinkInput::Source(old) => {
                if let Some(new_idx) = remap.get(old).copied().flatten() {
                    new_ordered.push(LinkInput::Source(new_idx));
                }
            }
            other => new_ordered.push(other),
        }
    }
    inputs.ordered = new_ordered;

    if cli.syntax_only {
        let _ = compile_c3_sources(cli, &c3_sources, stdin, false);
        return;
    }

    if matches!(cli.mode, Mode::Jit | Mode::Interp) {
        run_c3_in_process(cli, &c3_sources, &inputs, stdin);
    }

    if cli.compile_only {
        compile_c3_objects(cli, &c3_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::BuildArchive {
        build_c3_archive(cli, &c3_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::NativeExecutable || cli.mode == Mode::SharedLibrary {
        link_c3_image(cli, &c3_sources, inputs, stdin);
        return;
    }

    eprint_diagnostic(format!(
        "badc: error: {} is not supported for C3 sources",
        cli.mode.flag_name()
    ));
    std::process::exit(1);
}

fn default_module_name(path: &str) -> String {
    if path == "-" {
        return String::from("main");
    }
    let stem = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main");
    let mut out = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        format!("m_{out}")
    } else {
        out
    }
}

fn load_unit(path: &str, stdin: &StdinSource) -> LoadedUnit {
    let source = if path == "-" {
        stdin.read()
    } else {
        match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprint_diagnostic(format!("badc: error: cannot read `{path}`: {e}"));
                std::process::exit(1);
            }
        }
    };
    let map = LineMap::new(&source);
    let file = match parse(&source) {
        Ok(f) => f,
        Err(errs) => {
            report_c3_errors(&errs, path, &source, &map, &BTreeMap::new());
            std::process::exit(1);
        }
    };
    let unit = SourceUnit {
        default_module: default_module_name(path),
        file_name: path.to_string(),
        external_only: false,
        file,
    };
    LoadedUnit {
        path: path.to_string(),
        source,
        map,
        unit,
    }
}

fn unit_defined_modules(unit: &SourceUnit) -> Vec<String> {
    let mut mods = Vec::new();
    for sec in &unit.file.sections {
        if !sec.name.is_empty() {
            mods.push(sec.name.join("::"));
        } else {
            mods.push(unit.default_module.clone());
        }
    }
    if mods.is_empty() {
        mods.push(unit.default_module.clone());
    }
    mods
}

fn find_module_file(mod_path: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
    let rel: PathBuf = mod_path.split("::").collect();
    for dir in search_dirs {
        for ext in ["c3", "c3i"] {
            let candidate = dir.join(&rel).with_extension(ext);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let mod_file = dir.join(&rel).join("mod.c3");
        if mod_file.is_file() {
            return Some(mod_file);
        }
    }
    None
}

fn load_embedded_file(
    rel: &str,
    base_dir: Option<&Path>,
    search_dirs: &[PathBuf],
) -> Option<Vec<u8>> {
    if let Some(dir) = base_dir
        && let Ok(bytes) = std::fs::read(dir.join(rel))
    {
        return Some(bytes);
    }
    for dir in search_dirs {
        if let Ok(bytes) = std::fs::read(dir.join(rel)) {
            return Some(bytes);
        }
    }
    std::fs::read(Path::new(rel)).ok()
}

fn collect_search_dirs(cli: &Cli, sources: &[String]) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = BTreeSet::new();
    for src in sources {
        if src == "-" {
            continue;
        }
        if let Some(parent) = Path::new(src).parent() {
            let p = if parent.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                parent.to_path_buf()
            };
            if seen.insert(p.clone()) {
                dirs.push(p);
            }
        }
    }
    for inc in cli
        .front
        .include_paths
        .iter()
        .chain(cli.front.quote_include_paths.iter())
    {
        let p = PathBuf::from(inc);
        if seen.insert(p.clone()) {
            dirs.push(p);
        }
    }
    dirs
}

fn compile_c3_sources(
    cli: &Cli,
    c3_sources: &[String],
    stdin: &StdinSource,
    discovered_external_only: bool,
) -> badc::Program {
    let mut loaded: Vec<LoadedUnit> = Vec::new();
    let mut loaded_paths: BTreeSet<PathBuf> = BTreeSet::new();
    let mut defined_mods: BTreeSet<String> = BTreeSet::new();

    for src in c3_sources {
        if src != "-" {
            let p = std::fs::canonicalize(src).unwrap_or_else(|_| PathBuf::from(src));
            loaded_paths.insert(p);
        }
        let lu = load_unit(src, stdin);
        for m in unit_defined_modules(&lu.unit) {
            defined_mods.insert(m);
        }
        loaded.push(lu);
    }

    // Recursively discover imported `.c3` / `.c3i` files from search dirs.
    let search_dirs = collect_search_dirs(cli, c3_sources);
    let mut queue: VecDeque<String> = VecDeque::new();
    for lu in &loaded {
        for imp in collect_unit_imports(&lu.unit.file) {
            queue.push_back(imp);
        }
    }
    let mut queued: BTreeSet<String> = queue.iter().cloned().collect();
    while let Some(mod_path) = queue.pop_front() {
        if defined_mods.contains(&mod_path) {
            continue;
        }
        if let Some(found) = find_module_file(&mod_path, &search_dirs) {
            let canon = std::fs::canonicalize(&found).unwrap_or_else(|_| found.clone());
            if !loaded_paths.insert(canon) {
                continue;
            }
            let path_str = found.to_string_lossy().into_owned();
            let mut lu = load_unit(&path_str, stdin);
            if discovered_external_only {
                lu.unit.external_only = true;
            }
            for m in unit_defined_modules(&lu.unit) {
                defined_mods.insert(m);
            }
            for imp in collect_unit_imports(&lu.unit.file) {
                if queued.insert(imp.clone()) {
                    queue.push_back(imp);
                }
            }
            loaded.push(lu);
        } else if !cli.front.c3_no_stdlib && is_stdlib_module(&mod_path) {
            // Bundled stdlib module will be attached automatically by compile_units.
        }
    }

    let units: Vec<SourceUnit> = loaded.iter().map(|l| l.unit.clone()).collect();
    let debug_sources: Vec<(String, LineMap)> = loaded
        .iter()
        .map(|l| (l.path.clone(), l.map.clone()))
        .collect();
    let mut opts = CompileOptions::default()
        .with_target(cli.target)
        .with_runtime_checks(!cli.front.c3_no_checks)
        .with_stdlib(!cli.front.c3_no_stdlib)
        .with_test_mode(cli.front.c3_test)
        .with_debug_sources(debug_sources);
    for (name, _) in &cli.front.defines {
        if !cli.front.undefines.iter().any(|u| u == name) {
            opts = opts.with_feature(name.clone());
        }
    }
    for lu in &loaded {
        let base_dir = Path::new(&lu.path).parent().map(Path::to_path_buf);
        for ep in collect_unit_embeds(&lu.unit.file) {
            if opts.embedded_files.contains_key(&ep) {
                continue;
            }
            if let Some(bytes) = load_embedded_file(&ep, base_dir.as_deref(), &search_dirs) {
                opts = opts.with_embedded_file(ep, bytes);
            }
        }
    }

    match compile_units(&units, &opts) {
        Ok(program) => program,
        Err(errs) => {
            let mut by_file: BTreeMap<String, (&str, &LineMap)> = BTreeMap::new();
            for lu in &loaded {
                by_file.insert(lu.path.clone(), (&lu.source, &lu.map));
            }
            let first = &loaded[0];
            report_c3_errors(&errs, &first.path, &first.source, &first.map, &by_file);
            std::process::exit(1);
        }
    }
}

fn report_c3_errors(
    errs: &[C3Error],
    default_file: &str,
    default_src: &str,
    default_map: &LineMap,
    by_file: &BTreeMap<String, (&str, &LineMap)>,
) {
    for err in errs {
        let (file, src, map) = if let Some(f) = &err.file
            && let Some(&(s, m)) = by_file.get(f)
        {
            (f.as_str(), s, m)
        } else {
            (default_file, default_src, default_map)
        };
        eprint_diagnostic(err.render_rich(file, src, map));
    }
}

fn run_c3_in_process(cli: &Cli, c3_sources: &[String], inputs: &Inputs, stdin: &StdinSource) -> ! {
    if !inputs.sources.is_empty() || !inputs.objects.is_empty() || !inputs.archives.is_empty() {
        eprint_diagnostic(format!(
            "badc: error: {} runs C3 sources directly and does not mix C/object/archive inputs",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }
    let program = compile_c3_sources(cli, c3_sources, stdin, false);
    let mut prog_args: Vec<String> = vec![c3_sources[0].clone()];
    if inputs.prog_args_start < cli.positional.len() {
        prog_args.extend(cli.positional[inputs.prog_args_start..].iter().cloned());
    }
    let front = super::native_link::embedded_compile_options(cli, "on-demand.c");
    if cli.mode == Mode::Jit {
        let mut jit_opts = NativeOptions::new()
            .with_inline_cap(cli.codegen.inline_cap)
            .with_diag(cli.front.diag.clone());
        jit_opts.fixed_regs = cli.codegen.fixed_regs;
        jit_opts.frame_larger_than = cli.codegen.frame_larger_than;
        jit_opts.dump_ssa = cli.codegen.dump_ssa;
        jit_opts.verify_ssa = cli.codegen.verify_ssa;
        if cli.front.optimize {
            jit_opts = jit_opts.with_optimize();
        }
        let tty = std::io::stderr().is_terminal();
        let mut report = |d: &badc::diag::Diagnostic| {
            eprintln!("{}", rendered(d, tty));
        };
        let sources = OnDemandSources::new(badc::Target::host(), front)
            .with_required(cli.link.required.clone());
        match jit_run_with_sources(&program, &prog_args, jit_opts, &sources, &mut report) {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprint_diagnostic(e);
                std::process::exit(1);
            }
        }
    }
    let sources =
        OnDemandSources::new(program.target, front).with_required(cli.link.required.clone());
    let mut vm = Vm::with_sources(program, badc::StdHost::default(), &sources).with_args(prog_args);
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

fn c3_reloc_options(cli: &Cli, pic_link: bool) -> NativeOptions {
    let mut opts = cli
        .codegen
        .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
    opts.output_kind = OutputKind::Relocatable;
    opts
}

fn emit_c3_reloc_bytes(
    cli: &Cli,
    program: badc::Program,
    mut opts: NativeOptions,
) -> (Vec<u8>, String) {
    let want_listing = opts.listing;
    opts.output_kind = OutputKind::Relocatable;
    match badc::emit_native_reporting(program, cli.target, opts, None) {
        Ok(emitted) => {
            let bytes = if want_listing {
                emitted.listing.into_bytes()
            } else {
                emitted.image
            };
            (bytes, emitted.ssa_dump)
        }
        Err(e) => {
            eprint_diagnostic(format!("badc: error: {e}"));
            std::process::exit(1);
        }
    }
}

fn compile_c3_objects(cli: &Cli, c3_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    if !inputs.archives.is_empty() || cli.link.lib_names().next().is_some() {
        eprintln!(
            "badc: -c is incompatible with archive inputs / -l flags \
             (object emit doesn't involve linking)"
        );
        std::process::exit(1);
    }
    if !inputs.sources.is_empty() && cli.output_path.is_some() {
        eprint_diagnostic(
            "badc: error: -c -o cannot mix C and C3 inputs into a single output file",
        );
        std::process::exit(1);
    }
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let mut opts = c3_reloc_options(cli, pic_link);
    opts.listing = cli.assembly;
    let extension = if cli.assembly { "s" } else { "o" };

    if let Some(out) = cli.output_path.as_deref() {
        let program = compile_c3_sources(cli, c3_sources, stdin, true);
        let (bytes, dump) = emit_c3_reloc_bytes(cli, program, opts);
        eprint!("{dump}");
        if cli.assembly && out == Path::new("-") {
            use std::io::Write;
            if let Err(e) = std::io::stdout().write_all(&bytes) {
                eprint_diagnostic(format!("badc: error: failed to write the listing: {e}"));
                std::process::exit(1);
            }
            return;
        }
        write_output(out, &bytes, cli.target, cli.quiet, false);
        return;
    }

    for src in c3_sources {
        let program = compile_c3_sources(cli, core::slice::from_ref(src), stdin, true);
        let (bytes, dump) = emit_c3_reloc_bytes(cli, program, opts.clone());
        eprint!("{dump}");
        let out = Path::new(src)
            .with_extension(extension)
            .file_name()
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(src).with_extension(extension));
        write_output(&out, &bytes, cli.target, cli.quiet, false);
    }
    if !inputs.sources.is_empty() {
        super::objects::compile_objects(cli, inputs, stdin);
    }
}

fn build_c3_archive(cli: &Cli, c3_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    if !inputs.archives.is_empty() || cli.link.lib_names().next().is_some() {
        eprintln!(
            "badc: --ar can't be combined with archive inputs / -l flags \
             (the archive is an output, not a link target)"
        );
        std::process::exit(1);
    }
    let Some(out_path) = cli.output_path.clone() else {
        eprint_diagnostic("badc: error: --ar requires -o <archive>.a");
        std::process::exit(1);
    };
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let opts = c3_reloc_options(cli, pic_link);
    let program = compile_c3_sources(cli, c3_sources, stdin, false);
    let (bytes, dump) = emit_c3_reloc_bytes(cli, program, opts);
    eprint!("{dump}");
    let first = &c3_sources[0];
    let defined = native_defined_globals(&bytes, first, cli.target).unwrap_or_else(|e| {
        eprint_diagnostic(e);
        std::process::exit(1);
    });
    let base = Path::new(first)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("c3"));
    let mut members = vec![badc::ArchiveMember {
        name: format!("{base}.o"),
        bytes,
    }];
    let mut sym_index = vec![(0usize, defined)];
    for (member, c_defined) in
        super::objects::compile_c_archive_members(cli, &inputs.sources, stdin)
    {
        sym_index.push((members.len(), c_defined));
        members.push(member);
    }
    for (i, obj_path) in inputs.objects.iter().enumerate() {
        let obase = Path::new(obj_path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("obj{i}"));
        let obytes = std::fs::read(obj_path).unwrap_or_else(|e| {
            eprint_diagnostic(format!("badc: error: cannot read `{obj_path}`: {e}"));
            std::process::exit(1);
        });
        if !badc::is_native_object(&obytes) {
            eprint_diagnostic(format!(
                "badc: error: `{obj_path}`: {}",
                unreadable_object_reason(&obytes, cli.target)
            ));
            std::process::exit(1);
        }
        let odef = native_defined_globals(&obytes, obj_path, cli.target).unwrap_or_else(|e| {
            eprint_diagnostic(e);
            std::process::exit(1);
        });
        sym_index.push((members.len(), odef));
        members.push(badc::ArchiveMember {
            name: format!("{obase}.o"),
            bytes: obytes,
        });
    }
    let blob = badc::write_archive(&members, &sym_index);
    write_output(&out_path, &blob, cli.target, cli.quiet, false);
}

fn link_c3_image(cli: &Cli, c3_sources: &[String], inputs: Inputs, stdin: &StdinSource) {
    let program = compile_c3_sources(cli, c3_sources, stdin, false);
    let placed = cli.mode == Mode::NativeExecutable
        && cli.exec_form().placed()
        && cli.target.binary_format() == badc::BinaryFormat::Elf;
    let mut reloc_opts = c3_reloc_options(cli, !placed);
    if cli.mode == Mode::SharedLibrary {
        reloc_opts.pic = true;
        reloc_opts.pie = false;
    }
    let (bytes, dump) = emit_c3_reloc_bytes(cli, program, reloc_opts);
    eprint!("{dump}");
    let first = &c3_sources[0];
    let mut obj = match badc::parse_native_elf(&bytes) {
        Ok(o) => o,
        Err(e) => {
            eprint_diagnostic(format!("badc: {first}: {e}"));
            std::process::exit(1);
        }
    };
    obj.source = first.clone();
    super::native_link::link_image_with_prebuilt(cli, inputs, stdin, vec![obj], Some(first));
}
