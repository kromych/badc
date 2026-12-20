//! CLI driver entry point for Fortran 90/77 translation units.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use badc::fortran::{
    CompileOptions, FortranError, LineMap, MOD_MAGIC, ModuleInterface, PreprocessOptions,
    SourceForm, SourceUnit, collect_defined_modules, collect_include_names, collect_unit_uses,
    compile_units_with_mods, deserialize_mod, is_intrinsic_module, parse, preprocess,
    serialize_mod,
};
use badc::{NativeOptions, OnDemandSources, OutputKind, Vm};

use super::args::Cli;
use super::diag::{eprint_diagnostic, eprint_diagnostics, rendered};
use super::inputs::{Inputs, LinkInput, StdinSource};
use super::objects::pic_link_default;
use super::options::{Mode, SourceKind};
use super::output::write_output;

pub(crate) fn is_fortran_ext(ext: &str) -> bool {
    SourceForm::for_extension(ext).is_some()
}

#[derive(Clone)]
struct LoadedUnit {
    path: String,
    source: String,
    map: LineMap,
    unit: SourceUnit,
}

/// Dispatch a CLI invocation containing one or more Fortran sources.
pub(crate) fn run_fortran(cli: Cli, mut inputs: Inputs, stdin: &StdinSource) {
    let mut f_sources: Vec<String> = Vec::new();
    let mut remaining_sources: Vec<String> = Vec::new();
    let mut remap: Vec<Option<usize>> = Vec::with_capacity(inputs.sources.len());
    for src in core::mem::take(&mut inputs.sources) {
        if cli.front.source_kind(&src).is_fortran() {
            remap.push(None);
            f_sources.push(src);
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

    if f_sources.is_empty() {
        eprint_diagnostic("badc: error: no Fortran source files specified");
        std::process::exit(1);
    }

    if let Some(flag) = &cli.codegen.code_mode_flag {
        eprint_diagnostic(format!(
            "badc: error: `{flag}` is not supported for Fortran sources (badc emits 64-bit code)"
        ));
        std::process::exit(1);
    }
    if cli.deps.is_some() {
        eprint_diagnostic(
            "badc: error: dependency generation (-M / -MM / -MD / -MMD) is not supported for Fortran sources",
        );
        std::process::exit(1);
    }
    if cli.mode == Mode::DumpPp {
        eprint_diagnostic(format!(
            "badc: error: {} is not supported for Fortran sources",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }
    if matches!(cli.mode, Mode::BuildArchive | Mode::Jit | Mode::Interp) && cli.compile_only {
        eprint_diagnostic(format!(
            "badc: error: {} cannot be combined with -c or -S",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }
    if cli.dump_records {
        eprint_diagnostic("badc: error: --dump-records is not supported for Fortran sources");
        std::process::exit(1);
    }
    if cli.dump_prototypes {
        eprint_diagnostic("badc: error: --dump-prototypes is not supported for Fortran sources");
        std::process::exit(1);
    }
    if cli.dump_enumerators {
        eprint_diagnostic("badc: error: --dump-enumerators is not supported for Fortran sources");
        std::process::exit(1);
    }

    if cli.syntax_only {
        let _ = compile_fortran_sources(&cli, &f_sources, stdin, false, false, false);
        if !inputs.sources.is_empty() {
            super::objects::check_syntax(&cli, &inputs, stdin);
        }
        return;
    }

    if matches!(cli.mode, Mode::Jit | Mode::Interp) {
        let exec = run_fortran_in_process(&cli, &f_sources, &inputs, stdin);
        return super::hand_off(exec);
    }

    if cli.compile_only {
        compile_fortran_objects(&cli, &f_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::BuildArchive {
        build_fortran_archive(&cli, &f_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::NativeExecutable || cli.mode == Mode::SharedLibrary {
        link_fortran_image(&cli, &f_sources, inputs, stdin);
        return;
    }

    eprint_diagnostic(format!(
        "badc: error: {} is not supported for Fortran sources",
        cli.mode.flag_name()
    ));
    std::process::exit(1);
}

fn bytes_to_latin1(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => e.into_bytes().into_iter().map(char::from).collect(),
    }
}

fn read_source_lossy(path: &str, stdin: &StdinSource) -> String {
    if path == "-" {
        return stdin.read();
    }
    match std::fs::read(path) {
        Ok(bytes) => bytes_to_latin1(bytes),
        Err(e) => {
            eprint_diagnostic(format!("badc: error: cannot read `{path}`: {e}"));
            std::process::exit(1);
        }
    }
}

fn effective_form_and_cpp(cli: &Cli, path: &str) -> (SourceForm, bool) {
    let (mut form, mut cpp) = match cli.front.source_kind(path) {
        SourceKind::Fortran { form, cpp } => (form, cpp),
        _ => (SourceForm::Free, false),
    };
    if let Some(override_form) = cli.front.fortran_form {
        form = override_form;
    }
    if let SourceForm::Fixed { line_length } = &mut form
        && let Some(ll) = cli.front.fortran_fixed_line_length
    {
        *line_length = ll;
    }
    if let Some(override_cpp) = cli.front.fortran_cpp {
        cpp = override_cpp;
    }
    (form, cpp)
}

fn collect_search_dirs(cli: &Cli, sources: &[String]) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(ref j) = cli.front.fortran_mod_dir {
        let p = PathBuf::from(j);
        if seen.insert(p.clone()) {
            dirs.push(p);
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
    let dot = PathBuf::from(".");
    if seen.insert(dot.clone()) {
        dirs.push(dot);
    }
    dirs
}

fn collect_defines(cli: &Cli) -> BTreeMap<String, String> {
    let mut defs = BTreeMap::new();
    for (k, v) in &cli.front.defines {
        defs.insert(k.clone(), v.clone());
    }
    for u in &cli.front.undefines {
        defs.remove(u);
    }
    defs
}

fn load_includes_recursive(
    source: &str,
    base_dir: Option<&Path>,
    search_dirs: &[PathBuf],
    form: SourceForm,
    enable_cpp: bool,
    out: &mut BTreeMap<String, String>,
) {
    let init_dir = base_dir.map(Path::to_path_buf);
    let mut queue: VecDeque<(String, Option<PathBuf>)> =
        collect_include_names(source, form, enable_cpp)
            .into_iter()
            .map(|n| (n, init_dir.clone()))
            .collect();
    let mut visited: BTreeSet<String> = BTreeSet::new();
    while let Some((name, cur_dir)) = queue.pop_front() {
        if !visited.insert(name.clone()) || out.contains_key(&name) {
            continue;
        }
        let mut found = None;
        if let Some(dir) = cur_dir.as_deref() {
            let cand = dir.join(&name);
            if cand.is_file() {
                found = Some(cand);
            }
        }
        if found.is_none()
            && let Some(dir) = base_dir
        {
            let cand = dir.join(&name);
            if cand.is_file() {
                found = Some(cand);
            }
        }
        if found.is_none() {
            for d in search_dirs {
                let cand = d.join(&name);
                if cand.is_file() {
                    found = Some(cand);
                    break;
                }
            }
        }
        if let Some(p) = found
            && let Ok(bytes) = std::fs::read(&p)
        {
            let text = bytes_to_latin1(bytes);
            let nested_dir = p
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .or_else(|| cur_dir.clone());
            for n in collect_include_names(&text, form, enable_cpp) {
                if !visited.contains(&n) {
                    queue.push_back((n, nested_dir.clone()));
                }
            }
            out.insert(name, text);
        }
    }
}

fn load_unit(
    cli: &Cli,
    path: &str,
    search_dirs: &[PathBuf],
    stdin: &StdinSource,
    external_only: bool,
) -> LoadedUnit {
    let raw = read_source_lossy(path, stdin);
    let (form, enable_cpp) = effective_form_and_cpp(cli, path);
    let base_dir = (path != "-").then(|| {
        Path::new(path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    });
    let mut include_files = BTreeMap::new();
    load_includes_recursive(
        &raw,
        base_dir.as_deref(),
        search_dirs,
        form,
        enable_cpp,
        &mut include_files,
    );
    let pp_opts = PreprocessOptions {
        enable_cpp,
        defines: collect_defines(cli),
        include_files,
        form,
    };
    let expanded = match preprocess(&raw, &pp_opts) {
        Ok(s) => s,
        Err(errs) => {
            let map = LineMap::new(&raw);
            report_fortran_errors(&errs, path, &raw, &map, &BTreeMap::new());
            std::process::exit(1);
        }
    };
    let map = LineMap::new(&expanded);
    let file = match parse(&expanded, form) {
        Ok(f) => f,
        Err(errs) => {
            report_fortran_errors(&errs, path, &expanded, &map, &BTreeMap::new());
            std::process::exit(1);
        }
    };
    let unit = SourceUnit {
        file_name: path.to_string(),
        external_only,
        file,
    };
    LoadedUnit {
        path: path.to_string(),
        source: expanded,
        map,
        unit,
    }
}

fn is_badc_fortran_mod(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let magic = MOD_MAGIC.as_bytes();
    let mut buf = [0u8; 32];
    let Ok(n) = f.read(&mut buf[..magic.len() + 1]) else {
        return false;
    };
    n >= magic.len()
        && &buf[..magic.len()] == magic
        && (n == magic.len() || matches!(buf[magic.len()], b'\n' | b'\r'))
}

fn find_mod_file(mod_name: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
    let lower = format!("{}.mod", mod_name.to_ascii_lowercase());
    for d in search_dirs {
        let cand = d.join(&lower);
        if cand.is_file() && is_badc_fortran_mod(&cand) {
            return Some(cand);
        }
    }
    None
}

fn find_sibling_fortran_source(mod_name: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
    let lower = mod_name.to_ascii_lowercase();
    for d in search_dirs {
        for ext in SourceForm::extensions() {
            let cand = d.join(format!("{lower}.{ext}"));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn write_emitted_mods(cli: &Cli, mods: &[ModuleInterface]) {
    if mods.is_empty() {
        return;
    }
    let dir = cli
        .front
        .fortran_mod_dir
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    if cli.front.fortran_mod_dir.is_some()
        && let Err(e) = std::fs::create_dir_all(&dir)
    {
        eprint_diagnostic(format!(
            "badc: error: cannot create module directory `{}`: {e}",
            dir.display()
        ));
        std::process::exit(1);
    }
    for m in mods {
        let out_path = dir.join(format!("{}.mod", m.name.to_ascii_lowercase()));
        let text = serialize_mod(m);
        if let Err(e) = std::fs::write(&out_path, text.as_bytes()) {
            eprint_diagnostic(format!(
                "badc: error: cannot write `{}`: {e}",
                out_path.display()
            ));
            std::process::exit(1);
        }
    }
}

fn compile_loaded_fortran(
    cli: &Cli,
    mut loaded: Vec<LoadedUnit>,
    search_dirs: &[PathBuf],
    stdin: &StdinSource,
    discovered_external_only: bool,
    emit_mods: bool,
    weak_refs_by_name: bool,
) -> badc::Program {
    let mut loaded_paths: BTreeSet<PathBuf> = BTreeSet::new();
    let mut defined_mods: BTreeSet<String> = BTreeSet::new();

    for lu in &loaded {
        if lu.path != "-" {
            let canon = std::fs::canonicalize(&lu.path).unwrap_or_else(|_| PathBuf::from(&lu.path));
            loaded_paths.insert(canon);
        }
        for m in collect_defined_modules(&lu.unit.file) {
            defined_mods.insert(m);
        }
    }

    // Resolve `USE` dependencies via `.mod` files first, falling back to sibling Fortran files.
    let mut external_modules: Vec<ModuleInterface> = Vec::new();
    let mut loaded_ext_mods: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for lu in &loaded {
        for u in collect_unit_uses(&lu.unit.file) {
            queue.push_back(u);
        }
    }
    while let Some(mod_name) = queue.pop_front() {
        if is_intrinsic_module(&mod_name)
            || defined_mods.contains(&mod_name)
            || loaded_ext_mods.contains(&mod_name)
        {
            continue;
        }
        if let Some(mod_path) = find_mod_file(&mod_name, search_dirs) {
            let text = match std::fs::read_to_string(&mod_path) {
                Ok(t) => t,
                Err(e) => {
                    eprint_diagnostic(format!(
                        "badc: error: cannot read `{}`: {e}",
                        mod_path.display()
                    ));
                    std::process::exit(1);
                }
            };
            match deserialize_mod(&text) {
                Some(mi) => {
                    loaded_ext_mods.insert(mod_name);
                    external_modules.push(mi);
                    continue;
                }
                None => {
                    eprint_diagnostic(format!(
                        "badc: error: invalid module file `{}`",
                        mod_path.display()
                    ));
                    std::process::exit(1);
                }
            }
        }
        if let Some(sib_path) = find_sibling_fortran_source(&mod_name, search_dirs) {
            let canon = std::fs::canonicalize(&sib_path).unwrap_or_else(|_| sib_path.clone());
            if loaded_paths.insert(canon) {
                let pstr = sib_path.to_string_lossy().into_owned();
                let lu = load_unit(cli, &pstr, search_dirs, stdin, discovered_external_only);
                for m in collect_defined_modules(&lu.unit.file) {
                    defined_mods.insert(m);
                }
                for u in collect_unit_uses(&lu.unit.file) {
                    queue.push_back(u);
                }
                loaded.push(lu);
            }
        }
    }

    let units: Vec<SourceUnit> = loaded.iter().map(|l| l.unit.clone()).collect();
    let debug_sources: Vec<(String, LineMap)> = loaded
        .iter()
        .map(|l| (l.path.clone(), l.map.clone()))
        .collect();
    let opts = CompileOptions::default()
        .with_target(cli.target)
        .with_default_real_kind(cli.front.fortran_default_real_kind.unwrap_or(4))
        .with_default_int_kind(cli.front.fortran_default_int_kind.unwrap_or(4))
        .with_implicit_none(cli.front.fortran_implicit_none)
        .with_external_modules(external_modules)
        .with_debug_sources(debug_sources)
        .with_weak_refs_by_name(weak_refs_by_name);

    match compile_units_with_mods(&units, &opts) {
        Ok((program, emitted_mods)) => {
            if emit_mods {
                write_emitted_mods(cli, &emitted_mods);
            }
            program
        }
        Err(errs) => {
            let mut by_file: BTreeMap<String, (&str, &LineMap)> = BTreeMap::new();
            for lu in &loaded {
                by_file.insert(lu.path.clone(), (&lu.source, &lu.map));
            }
            let first = &loaded[0];
            report_fortran_errors(&errs, &first.path, &first.source, &first.map, &by_file);
            std::process::exit(1);
        }
    }
}

fn compile_fortran_sources(
    cli: &Cli,
    f_sources: &[String],
    stdin: &StdinSource,
    discovered_external_only: bool,
    emit_mods: bool,
    weak_refs_by_name: bool,
) -> badc::Program {
    let search_dirs = collect_search_dirs(cli, f_sources);
    let loaded: Vec<LoadedUnit> = f_sources
        .iter()
        .map(|src| load_unit(cli, src, &search_dirs, stdin, false))
        .collect();
    compile_loaded_fortran(
        cli,
        loaded,
        &search_dirs,
        stdin,
        discovered_external_only,
        emit_mods,
        weak_refs_by_name,
    )
}

fn report_fortran_errors(
    errs: &[FortranError],
    default_file: &str,
    default_src: &str,
    default_map: &LineMap,
    by_file: &BTreeMap<String, (&str, &LineMap)>,
) {
    let mut diags = Vec::with_capacity(errs.len());
    for err in errs {
        let (file, src, map) = if let Some(f) = &err.file
            && let Some(&(s, m)) = by_file.get(f)
        {
            (f.as_str(), s, m)
        } else {
            (default_file, default_src, default_map)
        };
        diags.push(err.to_diagnostic(file, src, map));
    }
    let _ = eprint_diagnostics(&diags);
}

fn run_fortran_in_process(
    cli: &Cli,
    f_sources: &[String],
    inputs: &Inputs,
    stdin: &StdinSource,
) -> super::Exec {
    if !inputs.sources.is_empty() || !inputs.objects.is_empty() || !inputs.archives.is_empty() {
        eprint_diagnostic(format!(
            "badc: error: {} runs Fortran sources directly and does not mix C/object/archive inputs",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }
    super::native_link::refuse_in_process_wasm_target(cli);
    let program = compile_fortran_sources(
        cli,
        f_sources,
        stdin,
        false,
        cli.front.fortran_mod_dir.is_some(),
        false,
    );
    let mut prog_args: Vec<String> = vec![f_sources[0].clone()];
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
        let tty = super::diag::color_diagnostics();
        let mut report = |d: &badc::diag::Diagnostic| {
            eprintln!("{}", rendered(d, tty));
        };
        let sources = OnDemandSources::new(badc::Target::host(), front)
            .with_required(cli.link.required.clone());
        return super::jit_exec(&program, &prog_args, jit_opts, &sources, &mut report);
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
        Err(e) => {
            eprint_diagnostic(e);
            std::process::exit(1);
        }
    }
}

fn emit_fortran_reloc_bytes(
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

fn compile_each_fortran_unit<F>(
    cli: &Cli,
    f_sources: &[String],
    stdin: &StdinSource,
    mut on_unit: F,
) where
    F: FnMut(usize, &str, badc::Program),
{
    let search_dirs = collect_search_dirs(cli, f_sources);
    let preloaded: Vec<LoadedUnit> = f_sources
        .iter()
        .map(|src| load_unit(cli, src, &search_dirs, stdin, true))
        .collect();
    for (idx, src) in f_sources.iter().enumerate() {
        let mut units = Vec::with_capacity(preloaded.len());
        let mut primary = preloaded[idx].clone();
        primary.unit.external_only = false;
        units.push(primary);
        for (j, other) in preloaded.iter().enumerate() {
            if j != idx {
                units.push(other.clone());
            }
        }
        let program = compile_loaded_fortran(cli, units, &search_dirs, stdin, true, true, true);
        on_unit(idx, src, program);
    }
}

fn compile_fortran_objects(cli: &Cli, f_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    if !inputs.archives.is_empty() || cli.link.names_libraries() {
        eprintln!(
            "badc: -c is incompatible with archive inputs / -l and -framework flags \
             (object emit doesn't involve linking)"
        );
        std::process::exit(1);
    }
    if cli.output_path.is_some() && (f_sources.len() + inputs.sources.len()) > 1 {
        eprintln!(
            "badc: `-o <path>` together with `-c` requires exactly one \
             source input ({} given)",
            f_sources.len() + inputs.sources.len()
        );
        std::process::exit(1);
    }
    let mut opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link_default(cli), &cli.front.diag);
    opts.listing = cli.assembly;
    let extension = if cli.assembly { "s" } else { "o" };

    if let Some(out) = cli.output_path.as_deref() {
        let program = compile_fortran_sources(cli, f_sources, stdin, true, true, true);
        let (bytes, dump) = emit_fortran_reloc_bytes(cli, program, opts);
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

    compile_each_fortran_unit(cli, f_sources, stdin, |_, src, program| {
        let (bytes, dump) = emit_fortran_reloc_bytes(cli, program, opts.clone());
        eprint!("{dump}");
        let out = Path::new(src)
            .with_extension(extension)
            .file_name()
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(src).with_extension(extension));
        write_output(&out, &bytes, cli.target, cli.quiet, false);
    });
    if !inputs.sources.is_empty() {
        super::objects::compile_objects(cli, inputs, stdin);
    }
}

fn build_fortran_archive(cli: &Cli, f_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    if !inputs.archives.is_empty() || cli.link.names_libraries() {
        eprintln!(
            "badc: --ar can't be combined with archive inputs / -l and -framework flags \
             (the archive is an output, not a link target)"
        );
        std::process::exit(1);
    }
    if cli.output_path.is_none() {
        eprint_diagnostic("badc: error: --ar requires -o <archive>.a");
        std::process::exit(1);
    }
    let opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link_default(cli), &cli.front.diag);
    let mut prebuilt: Vec<(String, Vec<u8>)> = Vec::with_capacity(f_sources.len());
    // Compile each Fortran file into its own object member so selective archive
    // linking only pulls in routines referenced by the final link.
    compile_each_fortran_unit(cli, f_sources, stdin, |idx, src, program| {
        let (bytes, dump) = emit_fortran_reloc_bytes(cli, program, opts.clone());
        eprint!("{dump}");
        let base = Path::new(src)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("fortran_{idx}"));
        prebuilt.push((format!("{base}.o"), bytes));
    });
    super::objects::build_archive_with_prebuilt(cli, inputs, stdin, prebuilt);
}

fn link_fortran_image(cli: &Cli, f_sources: &[String], inputs: Inputs, stdin: &StdinSource) {
    let program = compile_fortran_sources(
        cli,
        f_sources,
        stdin,
        false,
        cli.front.fortran_mod_dir.is_some(),
        true,
    );
    let first = &f_sources[0];
    if cli.target.is_wasm() {
        let reloc_opts =
            cli.codegen
                .relocatable_options(cli.front.optimize, false, &cli.front.diag);
        let (bytes, dump) = emit_fortran_reloc_bytes(cli, program, reloc_opts);
        eprint!("{dump}");
        super::native_link::link_wasm_bytes_with_prebuilt(
            cli,
            inputs,
            stdin,
            &bytes,
            first,
            Some(first),
        );
        return;
    }
    let placed = cli.mode == Mode::NativeExecutable
        && cli.exec_form().placed()
        && cli.target.binary_format() == badc::BinaryFormat::Elf;
    let mut reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, !placed, &cli.front.diag);
    if cli.mode == Mode::SharedLibrary {
        reloc_opts.pic = true;
        reloc_opts.pie = false;
    }
    let (bytes, dump) = emit_fortran_reloc_bytes(cli, program, reloc_opts);
    eprint!("{dump}");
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
