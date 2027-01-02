//! CLI driver entry point for Rust (`.rs`) translation units.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use badc::rust::hir::HirGlobalDef;
use badc::rust::links::{LinkKind, NativeLink};
use badc::rust::{CompileOptions, HirProgram, LibraryFile, LibrarySources, analyze_graph};
use badc::{NativeOptions, OnDemandSources, OutputKind};

use super::args::Cli;
use super::diag::{eprint_diagnostic, rendered};
use super::inputs::{
    Inputs, LinkInput, StdinSource, ingest_rust_native_links, native_defined_globals,
    target_machine, unreadable_object_reason,
};
use super::options::Mode;
use super::output::write_output;
use super::rust_crates::Loader;
use super::rust_library;

/// Dispatch a CLI invocation containing one or more Rust sources.
pub(crate) fn run_rust(mut cli: Cli, mut inputs: Inputs, stdin: &StdinSource) {
    // rustc links an ELF program so: a native library can refer to what only code that the
    // program does not reach needs.
    if cli.target.binary_format() == badc::BinaryFormat::Elf && cli.link.script_path.is_none() {
        cli.link.gc_sections.get_or_insert(true);
    }
    let mut rust_sources: Vec<String> = Vec::new();
    let mut remaining_sources: Vec<String> = Vec::new();
    let mut remap: Vec<Option<usize>> = Vec::with_capacity(inputs.sources.len());
    for src in core::mem::take(&mut inputs.sources) {
        if cli.front.source_kind(&src).is_rust() {
            remap.push(None);
            rust_sources.push(src);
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

    if rust_sources.is_empty() {
        eprint_diagnostic("badc: error: no Rust source files specified");
        std::process::exit(1);
    }
    if let [root, next, ..] = rust_sources.as_slice()
        && !(cli.compile_only && cli.output_path.is_none())
    {
        eprint_diagnostic(format!(
            "badc: error: `{next}` follows the crate root `{root}`; \
             a Rust crate reaches other files through `mod <name>;`"
        ));
        std::process::exit(1);
    }

    if cli.syntax_only {
        let _ = analyze_rust_sources(&cli, &rust_sources, stdin);
        return;
    }

    if matches!(cli.mode, Mode::Jit | Mode::Interp) {
        let exec = run_rust_in_process(&cli, &rust_sources, &inputs, stdin);
        return super::hand_off(exec);
    }

    if cli.compile_only {
        compile_rust_objects(&cli, &rust_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::BuildArchive {
        build_rust_archive(&cli, &rust_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::NativeExecutable || cli.mode == Mode::SharedLibrary {
        link_rust_image(&cli, &rust_sources, inputs, stdin);
        return;
    }

    eprint_diagnostic(format!(
        "badc: error: {} is not supported for Rust sources",
        cli.mode.flag_name()
    ));
    std::process::exit(1);
}

/// The number of crates from which a unit is taken to be large.
#[cfg(target_os = "macos")]
const LARGE_UNIT: usize = 32;

/// Starts the compiler again for a large unit, so that freed memory goes back to the system.
///
/// The allocator of macOS keeps all of it, each block for requests of about its size, which
/// can double the peak. Only the environment of a new process turns that off. The unit takes a
/// few percent longer then.
#[cfg(target_os = "macos")]
pub(super) fn return_freed_memory(cli: &Cli) {
    use std::os::unix::process::CommandExt;
    const SETTING: &str = "MallocLargeCache";
    if cli.front.rust.externs.len() < LARGE_UNIT || std::env::var_os(SETTING).is_some() {
        return;
    }
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let mut args = std::env::args_os();
    let mut command = std::process::Command::new(program);
    command.env(SETTING, "0");
    if let Some(name) = args.next() {
        command.arg0(name);
    }
    // This returns only if the program does not start. The unit compiles without it, too.
    let _ = command.args(args).exec();
}

pub(crate) fn rust_debug_assertions_enabled(cli: &Cli) -> bool {
    cli.front
        .rust
        .debug_assertions
        .unwrap_or(!cli.front.optimize)
}

/// The bundled library: each file is read from `<badc-home>/lib/rust` if it is there, as the
/// C runtime's sources are from `<badc-home>/lib`.
/// The result also tells whether all files are the bundled ones.
fn library_sources(cli: &Cli) -> (LibrarySources, bool) {
    let mut is_bundled = true;
    let dir = cli.badc_home.as_ref().map(|h| h.join("lib").join("rust"));
    let sources = LibrarySources::assemble(|name| {
        let Some(path) = dir.as_ref().map(|d| d.join(name)).filter(|p| p.is_file()) else {
            return Ok(None);
        };
        is_bundled = false;
        let path_text = path.display().to_string();
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(LibraryFile {
                path: path_text,
                text,
            })),
            Err(e) => Err(format!("{path_text}: {e}")),
        }
    });
    let sources = sources.unwrap_or_else(|e| {
        eprint_diagnostic(format!(
            "badc: error: cannot read the installed library: {e}"
        ));
        std::process::exit(1);
    });
    (sources, is_bundled)
}

/// The extensions of a processor that are on.
fn named_extensions(all: Option<impl Iterator<Item = (&'static str, bool)>>) -> Vec<&'static str> {
    let all = all.into_iter().flatten();
    all.filter(|&(_, is_on)| is_on)
        .map(|(name, _)| name)
        .collect()
}

/// Whether the result is an image, from which other programs take only what has a symbol of its
/// own, unless it exports all. An object can have what other crates use of a library.
fn makes_image(cli: &Cli) -> bool {
    let links = matches!(cli.mode, Mode::NativeExecutable | Mode::SharedLibrary);
    links && !cli.compile_only && !cli.syntax_only
}

fn build_compile_options(cli: &Cli) -> CompileOptions {
    if cli.front.rust.aborts == Some(false) && cli.target.is_wasm() {
        eprint_diagnostic(format!(
            "badc: error: --rust-panic=unwind is not supported for {}",
            cli.target.id_str()
        ));
        std::process::exit(1);
    }
    let (library, is_bundled) = library_sources(cli);
    let mut opts = CompileOptions::default()
        .with_library(library)
        .with_target(cli.target)
        .with_runtime_checks(!cli.front.rust.no_checks)
        .with_test_mode(cli.front.rust.test)
        .with_debug_assertions(rust_debug_assertions_enabled(cli))
        .with_unwinding(cli.front.rust.aborts != Some(true))
        .with_freestanding(cli.front.freestanding || cli.freestanding)
        .with_public_items(!makes_image(cli) || cli.link.export_all)
        .with_no_fp_regs(cli.codegen.no_fp_regs);
    opts.debug_info = cli.codegen.emit_debug_info || cli.assembly;
    opts = opts.with_extensions(match cli.target.is_aarch64() {
        true => named_extensions(cli.front.aarch64_features.map(|f| f.names())),
        false => named_extensions(Some(cli.codegen.x86_features.names())),
    });
    for (k, v) in &cli.front.rust.cfgs {
        match v {
            Some(val) => {
                opts = opts.with_cfg_kv(k.clone(), val.clone());
            }
            None => {
                opts = opts.with_cfg_flag(k.clone());
            }
        }
    }
    opts.library_image = rust_library::image(&opts, is_bundled);
    opts
}

struct RustCompileResult {
    program: badc::Program,
    /// See [`HirProgram::lacks_main`].
    lacks_main: Option<String>,
    native_links: Vec<std::sync::Arc<NativeLink>>,
    /// The DLLs that only the program describes.
    raw_dylibs: Vec<badc::SharedLibrary>,
}

fn compile_rust_sources(cli: &Cli, rust_sources: &[String], stdin: &StdinSource) -> badc::Program {
    compile_rust_sources_with_links(cli, rust_sources, stdin).program
}

/// Ends the compilation if nothing starts the program (Reference, `crate.main.executable`).
fn expect_main(compiled: &RustCompileResult) {
    if let Some(name) = &compiled.lacks_main {
        eprint_diagnostic(format!(
            "badc: error: `main` function not found in crate `{name}`"
        ));
        std::process::exit(1);
    }
}

fn rust_stats_enabled() -> bool {
    std::env::var_os("BADC_RUST_STATS").is_some()
}

fn compile_rust_sources_with_links(
    cli: &Cli,
    rust_sources: &[String],
    stdin: &StdinSource,
) -> RustCompileResult {
    let stats = rust_stats_enabled();
    let (mut hir, opts) = analyze_rust_sources(cli, rust_sources, stdin);
    let t_prune = stats.then(std::time::Instant::now);
    let reach = badc::rust::irgen::prune_unreachable(&mut hir);
    let (kept_fns, total_fns) = (reach.functions(), hir.fns.len());
    badc::rust::process::trim_heap();
    let prune_ms = t_prune.map(|t| t.elapsed().as_secs_f64() * 1000.0);
    let prune_rss = stats.then(badc::rust::process::memory_mib);
    let native_links = hir.native_links.clone();
    let lacks_main = hir.lacks_main.take();
    let raw_dylibs = match opts.target.binary_format() {
        badc::BinaryFormat::Pe => raw_dylibs(&hir, opts.target),
        _ => Vec::new(),
    };
    let t_lower = stats.then(std::time::Instant::now);
    let lower = (&opts).into();
    let program =
        badc::rust::irgen::lower_to_program_consuming(&mut hir, opts.target, lower, reach);
    drop(hir);
    badc::rust::process::trim_heap();
    if let (Some(pm), Some(tl)) = (prune_ms, t_lower) {
        let lower_ms = tl.elapsed().as_secs_f64() * 1000.0;
        let post_lower_rss = badc::rust::process::memory_mib();
        eprintln!(
            "rust-stats: prune={pm:.1}ms(rss={}MiB fns={kept_fns}/{total_fns}) lower={lower_ms:.1}ms(rss={post_lower_rss}MiB)",
            prune_rss.unwrap_or(0),
        );
    }
    RustCompileResult {
        program,
        lacks_main,
        native_links,
        raw_dylibs,
    }
}

/// The DLLs of which the program imports something without an import library.
fn raw_dylibs(hir: &HirProgram, target: badc::Target) -> Vec<badc::SharedLibrary> {
    let mut found: BTreeMap<String, badc::SharedLibrary> = BTreeMap::new();
    let functions = hir.extern_fns.iter().map(|f| (&f.import, false));
    let variables = hir.globals.iter().filter_map(|g| match &g.def {
        HirGlobalDef::Extern(import) => Some((import, true)),
        HirGlobalDef::Here { .. } => None,
    });
    for (import, is_variable) in functions.chain(variables) {
        let Some(library) = import.library.as_deref() else {
            continue;
        };
        let mut file = library.name.to_ascii_lowercase();
        let has_suffix = file.ends_with(".dll");
        if library.kind != LinkKind::RawDylib && !has_suffix {
            continue;
        }
        if !library.is_verbatim && !has_suffix {
            file += ".dll";
        }
        let described = || badc::SharedLibrary::described(file.clone(), target_machine(target));
        let library = found.entry(file.clone()).or_insert_with(described);
        library.exports.insert(import.symbol.clone());
        if is_variable {
            library.data_exports.insert(import.symbol.clone());
        }
        if let Some(ordinal) = import.ordinal {
            let ordinals = &mut library.export_ordinals;
            ordinals.insert(import.symbol.clone(), ordinal);
        }
    }
    found.into_values().collect()
}

fn analyze_rust_sources(
    cli: &Cli,
    rust_sources: &[String],
    stdin: &StdinSource,
) -> (HirProgram, CompileOptions) {
    let stats = rust_stats_enabled();
    let ms = |since: std::time::Instant| since.elapsed().as_secs_f64() * 1000.0;
    let opts = build_compile_options(cli);
    let analyze = || {
        let start = std::time::Instant::now();
        let loaded = Loader::new(cli, &opts).load(&rust_sources[0], stdin);
        let parse_ms = ms(start);
        badc::rust::process::trim_heap();
        let (graph, counts) = loaded?;
        if stats {
            eprintln!(
                "rust-stats: parse={parse_ms:.1}ms rss={}MiB files={} parsed={} proc_macros={} (questions={} built={}ms ran={}ms)",
                badc::rust::process::memory_mib(),
                counts.files,
                counts.parsed,
                counts.macros.expansions,
                counts.macros.questions,
                counts.macros.built.as_millis(),
                counts.macros.ran.as_millis()
            );
        }
        let start = std::time::Instant::now();
        let analyzed = analyze_graph(graph, &opts);
        if stats {
            eprintln!(
                "rust-stats: sema={:.1}ms rss={}MiB",
                ms(start),
                badc::rust::process::memory_mib()
            );
        }
        analyzed
    };
    match analyze() {
        Ok(hir) => {
            badc::rust::process::trim_heap();
            (hir, opts)
        }
        Err(errors) => {
            for error in &errors.list {
                eprint_diagnostic(error.render(&errors.sources));
            }
            std::process::exit(1);
        }
    }
}

fn run_rust_in_process(
    cli: &Cli,
    rust_sources: &[String],
    inputs: &Inputs,
    stdin: &StdinSource,
) -> super::Exec {
    if !inputs.sources.is_empty() || !inputs.objects.is_empty() || !inputs.archives.is_empty() {
        eprint_diagnostic(format!(
            "badc: error: {} runs Rust sources directly and does not mix C/object/archive inputs",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }
    super::native_link::refuse_in_process_wasm_target(cli);
    let compiled = compile_rust_sources_with_links(cli, rust_sources, stdin);
    expect_main(&compiled);
    let program = compiled.program;
    let mut prog_args: Vec<String> = vec![rust_sources[0].clone()];
    if inputs.prog_args_start < cli.positional.len() {
        prog_args.extend(cli.positional[inputs.prog_args_start..].iter().cloned());
    }
    let front = super::native_link::embedded_compile_options(cli, "on-demand.c");
    if cli.mode == Mode::Jit {
        let mut jit_opts = NativeOptions::new()
            .with_inline_cap(cli.codegen.inline_cap)
            .with_diag(rust_diag(cli));
        jit_opts.fixed_regs = cli.codegen.fixed_regs;
        jit_opts.frame_larger_than = cli.codegen.frame_larger_than;
        jit_opts.dump_ssa = cli.codegen.dump_ssa;
        jit_opts.verify_ssa = cli.codegen.verify_ssa;
        if cli.front.optimize {
            jit_opts = jit_opts.with_optimize();
        }
        let mut report = reporter();
        let sources = OnDemandSources::new(badc::Target::host(), front)
            .with_required(cli.link.required.clone());
        return super::jit_exec(&program, &prog_args, jit_opts, &sources, &mut report);
    }
    let sources =
        OnDemandSources::new(program.target, front).with_required(cli.link.required.clone());
    super::vm::interpret(cli, program, &sources, prog_args)
}

/// The levels of the warnings about code. `#[inline(always)]` is a hint (Reference,
/// `attributes.codegen.inline`), so a call that stays one is nothing to report.
fn rust_diag(cli: &Cli) -> badc::diag::Config {
    let mut diag = cli.front.diag.clone();
    diag.set_level(badc::diag::Code::ALWAYS_INLINE, badc::diag::Level::Ignore);
    diag
}

fn reporter() -> impl FnMut(&badc::diag::Diagnostic) {
    let tty = super::diag::color_diagnostics();
    move |d| eprintln!("{}", rendered(d, tty))
}

fn rust_reloc_options(cli: &Cli, pic_link: bool) -> NativeOptions {
    let mut opts = cli
        .codegen
        .relocatable_options(cli.front.optimize, pic_link, &rust_diag(cli));
    opts.output_kind = OutputKind::Relocatable;
    opts
}

fn emit_rust_reloc_bytes(
    cli: &Cli,
    program: badc::Program,
    mut opts: NativeOptions,
) -> (Vec<u8>, String) {
    let want_listing = opts.listing;
    opts.output_kind = OutputKind::Relocatable;
    let t_emit = rust_stats_enabled().then(std::time::Instant::now);
    match badc::emit_native_reporting(program, cli.target, opts, None) {
        Ok(emitted) => {
            emitted.diagnostics.iter().for_each(reporter());
            if (emitted.diagnostics.iter()).any(|d| d.level == badc::diag::Level::Error) {
                std::process::exit(1);
            }
            if let Some(te) = t_emit {
                let emit_ms = te.elapsed().as_secs_f64() * 1000.0;
                eprintln!(
                    "rust-stats: emit={emit_ms:.1}ms rss={}MiB obj_bytes={}",
                    badc::rust::process::memory_mib(),
                    emitted.image.len()
                );
            }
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

fn compile_rust_objects(cli: &Cli, rust_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let mut opts = rust_reloc_options(cli, pic_link);
    opts.listing = cli.assembly;
    let extension = if cli.assembly { "s" } else { "o" };

    if let Some(out) = cli.output_path.as_deref() {
        if !inputs.sources.is_empty() {
            eprint_diagnostic(
                "badc: error: -c -o cannot mix C and Rust inputs into a single output file",
            );
            std::process::exit(1);
        }
        let program = compile_rust_sources(cli, rust_sources, stdin);
        let (bytes, dump) = emit_rust_reloc_bytes(cli, program, opts);
        eprint!("{dump}");
        if cli.assembly && out == Path::new("-") {
            use std::io::Write;
            let _ = std::io::stdout().write_all(&bytes);
            return;
        }
        write_output(out, &bytes, cli.target, cli.quiet, false);
        return;
    }

    for src in rust_sources {
        let program = compile_rust_sources(cli, core::slice::from_ref(src), stdin);
        let (bytes, dump) = emit_rust_reloc_bytes(cli, program, opts.clone());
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

fn build_rust_archive(cli: &Cli, rust_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    let Some(out_path) = cli.output_path.clone() else {
        eprint_diagnostic("badc: error: --ar requires -o <archive>.a");
        std::process::exit(1);
    };
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let opts = rust_reloc_options(cli, pic_link);
    let program = compile_rust_sources(cli, rust_sources, stdin);
    let (bytes, dump) = emit_rust_reloc_bytes(cli, program, opts);
    eprint!("{dump}");
    let first = &rust_sources[0];
    let defined = native_defined_globals(&bytes, first, cli.target).unwrap_or_else(|e| {
        eprint_diagnostic(e);
        std::process::exit(1);
    });
    let base = Path::new(first)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("rust"));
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

fn link_rust_image(cli: &Cli, rust_sources: &[String], mut inputs: Inputs, stdin: &StdinSource) {
    let compiled = compile_rust_sources_with_links(cli, rust_sources, stdin);
    // Another input can have `main`, or the program another entry.
    let others = [&inputs.sources, &inputs.objects, &inputs.archives];
    let is_whole = others.iter().all(|inputs| inputs.is_empty());
    let starts_with_main = cli.link.entry.is_none()
        && !cli.link.no_entry
        && !cli.freestanding
        && cli.link.script_path.is_none();
    if cli.mode == Mode::NativeExecutable && is_whole && starts_with_main {
        expect_main(&compiled);
    }
    ingest_rust_native_links(
        &mut inputs,
        cli,
        &compiled.native_links,
        compiled.raw_dylibs,
    );
    let program = compiled.program;
    let placed = cli.mode == Mode::NativeExecutable
        && cli.exec_form().placed()
        && cli.target.binary_format() == badc::BinaryFormat::Elf;
    let mut reloc_opts = rust_reloc_options(cli, !placed);
    if cli.mode == Mode::SharedLibrary {
        reloc_opts.pic = true;
        reloc_opts.pie = false;
    }
    let (bytes, dump) = emit_rust_reloc_bytes(cli, program, reloc_opts);
    eprint!("{dump}");
    let first = &rust_sources[0];
    if cli.target.is_wasm() {
        super::driver::refuse_link_options(cli, false);
        let obj = badc::parse_wasm_object(&bytes, first).unwrap_or_else(|e| {
            eprint_diagnostic(format!("badc: {first}: {e}"));
            std::process::exit(1);
        });
        let (sources, ordered) = (inputs.sources, inputs.ordered);
        let objects = vec![obj];
        super::native_link::link_wasm_image(cli, sources, ordered, objects, Some(first), stdin);
        return;
    }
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
