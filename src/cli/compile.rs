use badc::{NativeOptions, Target};

use super::args::{Cli, FrontEnd};

use super::deps::{DepOptions, emit_deps};
use super::diag::{TuLog, rendered, report_diagnostics, report_unit_diagnostics};
use super::options::SourceKind;

/// Native-stack reservation shared by the driver thread and every
/// `--jobs` compile worker. The parser caps nesting at `MAX_NEST_DEPTH`
/// (512); at a measured ~33 KiB/level a debug build's deepest
/// diagnosable unit needs ~24 MiB. An expression tree is capped at
/// `MAX_EXPR_DEPTH` (65,536) levels, and the walk of an `int` sum, two
/// levels a term, overflowed 64 MiB at 7,900 terms in a debug build on
/// aarch64 and at 26,700 in a release one: 4.1 KiB a level and 270 MiB
/// at the cap, so 1 GiB holds both with a cross-ISA margin.
/// A worker must match the driver, else a deep unit overflows only
/// under `--jobs`; the reservation is lazily committed, so resident
/// stack stays at what the compile touches.
pub(crate) const DRIVER_STACK_SIZE: usize = 1024 * 1024 * 1024;

/// The reservations tried for the driver thread, largest first. A system
/// that refuses the full one still compiles, its expression trees bounded
/// to what the stack it gave holds (`fit_expr_depth_to_stack`).
pub(crate) const DRIVER_STACKS: [usize; 3] = [DRIVER_STACK_SIZE, 256 << 20, 64 << 20];

/// The reservation the driver thread got, which each worker takes too.
pub(crate) static STACK_GRANTED: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(DRIVER_STACK_SIZE);

/// The `-D` list one translation unit preprocesses under. A `.S` has
/// `__ASSEMBLER__` predefined, and a header shared with assembly gates its
/// C-only content on it. It goes ahead of the command-line list so
/// `-U__ASSEMBLER__` and an explicit `-D__ASSEMBLER__=<v>` both still win.
pub(crate) fn tu_defines(kind: SourceKind, defines: &[(String, String)]) -> Vec<(String, String)> {
    if !kind.is_asm() {
        return defines.to_vec();
    }
    let mut out = Vec::with_capacity(defines.len() + 1);
    out.push(("__ASSEMBLER__".to_string(), "1".to_string()));
    out.extend_from_slice(defines);
    out
}

/// Worker-thread count for `count` independent units: N capped at the
/// unit count, where N is `--jobs` or the host's available parallelism.
pub(crate) fn worker_count(jobs: Option<usize>, count: usize) -> usize {
    let n = jobs.unwrap_or_else(|| {
        std::thread::available_parallelism()
            .map(|p| p.get())
            .unwrap_or(1)
    });
    n.min(count).max(1)
}

/// Lend compiles the threads past the driver's: `--jobs` or the host's
/// parallelism, less the one that calls in.
pub(crate) fn set_thread_budget(jobs: Option<usize>) {
    badc::set_thread_budget(worker_count(jobs, usize::MAX) - 1);
}

/// Per-invocation compile inputs shared across `--jobs` workers by
/// reference. Fixed before the first unit compiles and never mutated
/// while one is in flight.
pub(crate) struct CompileCfg<'a> {
    pub(crate) target: Target,
    pub(crate) reloc_opts: NativeOptions,
    pub(crate) front: &'a FrontEnd,
    /// The translated header is compiled into a Zig module for the link.
    #[cfg(feature = "zig")]
    pub(crate) zig_dependency: bool,
    /// `--export-all` applies to an image, so a `-c` / `--ar` object
    /// emit clears it.
    pub(crate) export_all: bool,
    pub(crate) multi_tu: bool,
    pub(crate) quiet: bool,
    pub(crate) stderr_is_tty: bool,
    /// `-MD` / `-MMD` request, `None` when no dependency output was
    /// asked for. Each unit writes its own file.
    pub(crate) deps: Option<&'a DepOptions>,
    /// `-o`, which names the dependency file and its rule target.
    pub(crate) dep_output: Option<&'a std::path::Path>,
    /// Pre-read stdin bytes for a `-` source; `None` when no input is
    /// stdin. Keeps a worker off the process stdin stream.
    pub(crate) stdin_src: Option<&'a str>,
}

impl<'a> CompileCfg<'a> {
    /// The inputs a mode's units share, under the emitter
    /// configuration the mode built.
    pub(crate) fn new(
        cli: &'a Cli,
        reloc_opts: NativeOptions,
        sources: &[String],
        stdin_src: Option<&'a str>,
    ) -> Self {
        Self {
            target: cli.target,
            reloc_opts,
            front: &cli.front,
            #[cfg(feature = "zig")]
            zig_dependency: false,
            export_all: cli.link.export_all,
            multi_tu: sources.len() > 1,
            quiet: cli.quiet,
            stderr_is_tty: super::diag::color_diagnostics(),
            deps: cli.deps.as_ref(),
            dep_output: cli.output_path.as_deref(),
            stdin_src,
        }
    }
}

/// One compiled native-link translation unit: the parsed object plus
/// the entry / subsystem / auto-include facts the driver folds across
/// units in source order.
pub(crate) struct NativeTu {
    pub(crate) obj: badc::NativeObject,
    pub(crate) entry: Option<String>,
    pub(crate) subsystem: Option<badc::Subsystem>,
    pub(crate) auto_includes: Vec<badc::AutoInclude>,
    /// `--dump-ssa` text, printed once the link keeps this compile.
    pub(crate) ssa_dump: String,
}

/// One compiled WebAssembly translation unit for the Wasm linker path.
pub(crate) struct WasmTu {
    pub(crate) obj: badc::WasmObject,
    pub(crate) entry: Option<String>,
    pub(crate) ssa_dump: String,
}

/// Compile `units` and return each payload in unit order. `compile`
/// yields a per-unit log and either a payload or an error marker (its
/// message already in the log). `workers <= 1` runs inline and stops at
/// the first failing unit, matching the sequential driver exactly.
/// `workers > 1` runs a bounded pool -- each worker on the driver's
/// stack reservation -- pulling units off a shared cursor and replaying
/// logs in unit order, so the first failure in source order fails the
/// build with identical stderr regardless of scheduling.
pub(crate) fn compile_units<U, P>(
    units: &[U],
    workers: usize,
    compile: impl Fn(usize, &U) -> (TuLog, Result<P, ()>) + Sync,
) -> Vec<P>
where
    U: Sync,
    P: Send,
{
    if workers <= 1 {
        let mut out = Vec::with_capacity(units.len());
        for (i, u) in units.iter().enumerate() {
            let (log, res) = compile(i, u);
            log.flush();
            match res {
                Ok(p) => out.push(p),
                Err(()) => std::process::exit(1),
            }
        }
        return out;
    }
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    // Workers pull units off a monotonic cursor. `failed` stops new
    // pickups once any unit errors so a doomed build stops early; the
    // cursor guarantees a filled slot implies every lower slot was
    // handed out (and thus fills), so the first error in source order is
    // still the one reported.
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    // The workers take the waiting driver thread's place and W - 1 lent
    // ones, each handed back as a worker finishes, for the units' backends.
    let lent = badc::LentThreads::take(workers - 1);
    let (tx, rx) = std::sync::mpsc::channel::<(usize, TuLog, Result<P, ()>)>();
    let mut slots: Vec<Option<(TuLog, Result<P, ()>)>> = (0..units.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let tx = tx.clone();
            let next = &next;
            let failed = &failed;
            let compile = &compile;
            let lent = &lent;
            std::thread::Builder::new()
                .stack_size(STACK_GRANTED.load(Ordering::Relaxed))
                .spawn_scoped(scope, move || {
                    while !failed.load(Ordering::Relaxed) {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= units.len() {
                            break;
                        }
                        let (log, res) = compile(i, &units[i]);
                        let is_err = res.is_err();
                        if tx.send((i, log, res)).is_err() {
                            break;
                        }
                        if is_err {
                            failed.store(true, Ordering::Relaxed);
                        }
                    }
                    lent.give_back_one();
                })
                .expect("spawn compile worker");
        }
        drop(tx);
        for (i, log, res) in rx {
            slots[i] = Some((log, res));
        }
    });
    // Replay logs in source order; exit at the first failing unit. A
    // `None` occurs only past that unit (workers stopped early), so it
    // is never reached before the exit.
    let mut out = Vec::with_capacity(units.len());
    for slot in slots {
        match slot {
            Some((log, res)) => {
                log.flush();
                match res {
                    Ok(p) => out.push(p),
                    Err(()) => std::process::exit(1),
                }
            }
            None => break,
        }
    }
    out
}

/// Read a translation unit's source: the pre-read stdin bytes for `-`,
/// else the file. Records a read error in `log`.
pub(crate) fn read_tu_source(
    src_path: &str,
    cfg: &CompileCfg,
    log: &mut TuLog,
) -> Result<String, ()> {
    if src_path == "-" {
        return match cfg.stdin_src {
            Some(s) => Ok(s.to_string()),
            None => {
                log.diag(cfg.stderr_is_tty, "badc: error: cannot read `-`: no stdin");
                Err(())
            }
        };
    }
    match std::fs::read(src_path) {
        Ok(b) => Ok(badc::source_text(b)),
        Err(e) => {
            log.diag(
                cfg.stderr_is_tty,
                format!("badc: error: cannot read `{src_path}`: {e}"),
            );
            Err(())
        }
    }
}

/// A second compile of a C unit, which the link needs when it defines a
/// library function the unit's auto-included header binds. It keeps the
/// first compile's declarations: the same headers are force-included.
/// The include trace and the dependency rule are the first compile's.
pub(crate) struct Recompile {
    pub(crate) auto_headers: Vec<String>,
    pub(crate) link_defined: Vec<String>,
}

/// The front-end options one translation unit compiles (or preprocesses)
/// under. `recompile` applies to the C front end only.
pub(crate) fn tu_compile_options(
    src_path: &str,
    recompile: Option<&Recompile>,
    cfg: &CompileCfg,
) -> badc::CompileOptions {
    let traced = recompile.is_none() && (cfg.front.show_includes || cfg.deps.is_some());
    let mut opts = (cfg.front.compile_options(src_path))
        .with_asm_source(cfg.front.source_kind(src_path).is_asm())
        .with_track_includes(traced)
        .with_export_all_functions(cfg.export_all)
        .with_no_entry_point(true)
        .with_elf_class(cfg.reloc_opts.elf_class)
        .with_no_fp_regs(cfg.reloc_opts.no_fp_regs)
        .with_x86_features(cfg.reloc_opts.x86_features)
        .with_wasm_simd128(cfg.reloc_opts.wasm_simd128)
        .with_wasm_tail_call(cfg.reloc_opts.wasm_tail_call)
        .with_wasm_exceptions(cfg.reloc_opts.wasm_exceptions)
        .with_wasm_atomics(cfg.reloc_opts.wasm_atomics)
        .with_code_model(cfg.reloc_opts.code_model);
    if let Some(r) = recompile {
        opts.force_includes.extend(r.auto_headers.iter().cloned());
        opts = opts.with_link_defined_fns(r.link_defined.clone());
    }
    opts
}

/// Assemble one `.s` / `.S` source to a `Program` the object writers consume,
/// writing its dependency rule on the way. `.S` runs through the preprocessor
/// first, and the assembler follows its line markers back to the original
/// lines; `.s` is taken verbatim.
pub(crate) fn assemble_tu(
    src_path: &str,
    cfg: &CompileCfg,
    log: &mut TuLog,
) -> Result<badc::Program, ()> {
    let src_bytes = read_tu_source(src_path, cfg, log)?;
    let copts = tu_compile_options(src_path, None, cfg);
    let text = if cfg.front.source_kind(src_path) == (SourceKind::Asm { preprocess: true }) {
        let pp = badc::Compiler::preprocess_unit(src_bytes, cfg.target, copts.clone(), false);
        let unit = pp.map_err(|e| log.error(cfg.stderr_is_tty, "", &e))?;
        // The preprocessor's diagnostics, as a C unit's are reported.
        report_diagnostics(log, cfg.stderr_is_tty, &unit.diagnostics)?;
        let (text, records) = (unit.text, unit.include_records);
        if let Some(d) = cfg.deps
            && emit_deps(
                src_path,
                &records,
                d,
                cfg.dep_output,
                log,
                cfg.stderr_is_tty,
            )
            .is_err()
        {
            return Err(());
        }
        text
    } else {
        // A `.s` unit opens no header, so its rule names only the source.
        if let Some(d) = cfg.deps
            && emit_deps(src_path, &[], d, cfg.dep_output, log, cfg.stderr_is_tty).is_err()
        {
            return Err(());
        }
        src_bytes
    };
    let program = badc::assemble(&text, copts.into_assembler_options(cfg.target)).map_err(|e| {
        log.error(cfg.stderr_is_tty, "", &e);
    })?;
    report_unit_diagnostics(log, cfg.stderr_is_tty, &program)?;
    Ok(program)
}

/// Produce one translation unit's `Program` and write its dependency rule:
/// a `.c` source through the C front end, a `.s` / `.S` source through the
/// assembler.
pub(crate) fn translate_tu(
    src_path: &str,
    recompile: Option<&Recompile>,
    cfg: &CompileCfg,
    log: &mut TuLog,
) -> Result<badc::Program, ()> {
    if cfg.front.source_kind(src_path).is_asm() {
        return assemble_tu(src_path, cfg, log);
    }
    #[cfg(feature = "hare")]
    if cfg.front.source_kind(src_path).is_hare() {
        let src_bytes = read_tu_source(src_path, cfg, log)?;
        let mut opts = badc::hare::CheckOptions::new(cfg.target);
        opts.read_env_tds = false;
        opts.emit_native_init_funcs = true;
        opts.runtime_fallback = true;
        opts.diag = cfg.front.diag.clone();
        let out = badc::hare::compile(&[(src_path, &src_bytes)], opts).map_err(|e| {
            log.diag(
                cfg.stderr_is_tty,
                format!(
                    "badc: hare: error: {}",
                    e.render_with_sources(&[(src_path, &src_bytes)])
                ),
            );
        })?;
        report_unit_diagnostics(log, cfg.stderr_is_tty, &out.program)?;
        return Ok(out.program);
    }
    let src_bytes = read_tu_source(src_path, cfg, log)?;
    let copts = tu_compile_options(src_path, recompile, cfg);
    let compiler = badc::Compiler::with_options(src_bytes, cfg.target, copts);
    #[cfg(feature = "zig")]
    let compiler = compiler.with_zig_dependency(cfg.zig_dependency);
    if cfg.front.show_includes && recompile.is_none() {
        for line in compiler.include_trace() {
            log.raw(line);
        }
    }
    if let Some(d) = cfg.deps.filter(|_| recompile.is_none())
        && compiler.preprocess_error().is_none()
        && emit_deps(
            src_path,
            compiler.include_records(),
            d,
            cfg.dep_output,
            log,
            cfg.stderr_is_tty,
        )
        .is_err()
    {
        return Err(());
    }
    let program = match compiler.compile() {
        Ok(p) => p,
        Err(e) => {
            log.error(cfg.stderr_is_tty, "", &e);
            return Err(());
        }
    };
    report_unit_diagnostics(log, cfg.stderr_is_tty, &program)?;
    Ok(program)
}

/// Compile one `.c` source to an in-memory relocatable object for the
/// native-link path, capturing every diagnostic in the returned log.
pub(crate) fn compile_native_tu(
    src_path: &str,
    recompile: Option<&Recompile>,
    cfg: &CompileCfg,
) -> (TuLog, Result<NativeTu, ()>) {
    let mut log = TuLog::default();
    if cfg.multi_tu && !cfg.quiet && recompile.is_none() {
        log.diag(cfg.stderr_is_tty, format!("info: compiling {src_path}"));
    }
    let program = match translate_tu(src_path, recompile, cfg, &mut log) {
        Ok(p) => p,
        Err(()) => return (log, Err(())),
    };
    // A unit names the entry by `#pragma entrypoint` alone; the link picks the default.
    let entry = program.entry_pragma.clone();
    let subsystem = program.subsystem;
    let auto_includes = program.auto_includes.clone();
    match badc::emit_native_reporting(program, cfg.target, cfg.reloc_opts.clone(), None) {
        Ok(emit) => {
            log_codegen_diagnostics(&emit, cfg, &mut log);
            match badc::parse_native_elf(&emit.image) {
                Ok(obj) => (
                    log,
                    Ok(NativeTu {
                        obj,
                        entry,
                        subsystem,
                        auto_includes,
                        ssa_dump: emit.ssa_dump,
                    }),
                ),
                Err(e) => {
                    log.error(cfg.stderr_is_tty, &format!("badc: {src_path}: "), &e);
                    (log, Err(()))
                }
            }
        }
        Err(e) => {
            log.error(cfg.stderr_is_tty, "", &e);
            (log, Err(()))
        }
    }
}

/// Compile one `.c` source to an in-memory relocatable `linking` v2 WebAssembly
/// object for the Wasm link path.
pub(crate) fn compile_wasm_tu(src_path: &str, cfg: &CompileCfg) -> (TuLog, Result<WasmTu, ()>) {
    let mut log = TuLog::default();
    if cfg.multi_tu && !cfg.quiet {
        log.diag(cfg.stderr_is_tty, format!("info: compiling {src_path}"));
    }
    let program = match translate_tu(src_path, None, cfg, &mut log) {
        Ok(p) => p,
        Err(()) => return (log, Err(())),
    };
    let entry = program.entry_pragma.clone();
    match badc::emit_native_reporting(program, cfg.target, cfg.reloc_opts.clone(), None) {
        Ok(emit) => {
            log_codegen_diagnostics(&emit, cfg, &mut log);
            match badc::parse_wasm_object(&emit.image, src_path) {
                Ok(obj) => (
                    log,
                    Ok(WasmTu {
                        obj,
                        entry,
                        ssa_dump: emit.ssa_dump,
                    }),
                ),
                Err(e) => {
                    log.error(cfg.stderr_is_tty, &format!("badc: {src_path}: "), &e);
                    (log, Err(()))
                }
            }
        }
        Err(e) => {
            log.error(cfg.stderr_is_tty, "", &e);
            (log, Err(()))
        }
    }
}

/// Record what the lowering reported. A row the command line raised to
/// an error failed the emit instead, and travels in its `C5Error`.
fn log_codegen_diagnostics(emit: &badc::NativeEmit, cfg: &CompileCfg, log: &mut TuLog) {
    for d in &emit.diagnostics {
        log.raw(rendered(d, cfg.stderr_is_tty));
    }
}

/// Translate one source to relocatable object bytes for the `-c` /
/// `--ar` paths, capturing every diagnostic in the returned log.
pub(crate) fn compile_object_tu(src_path: &str, cfg: &CompileCfg) -> (TuLog, Result<Vec<u8>, ()>) {
    let mut log = TuLog::default();
    if cfg.multi_tu && !cfg.quiet {
        log.diag(cfg.stderr_is_tty, format!("info: compiling {src_path}"));
    }
    let program = match translate_tu(src_path, None, cfg, &mut log) {
        Ok(p) => p,
        Err(()) => return (log, Err(())),
    };
    if warn_dropped_link_pragmas(&program, src_path, cfg, &mut log).is_err() {
        return (log, Err(()));
    }
    match badc::emit_native_reporting(program, cfg.target, cfg.reloc_opts.clone(), None) {
        Ok(emit) => {
            log_codegen_diagnostics(&emit, cfg, &mut log);
            eprint!("{}", emit.ssa_dump);
            // `-S` writes the object's listing in its place.
            if cfg.reloc_opts.listing {
                return (log, Ok(emit.listing.into_bytes()));
            }
            (log, Ok(emit.image))
        }
        Err(e) => {
            log.error(cfg.stderr_is_tty, "", &e);
            (log, Err(()))
        }
    }
}

/// `#pragma entrypoint` / `#pragma subsystem` ride the in-memory
/// `Program` of the invocation that links; an ET_REL object carries
/// neither. Warn when a relocatable emit drops them so the TU is
/// recompiled in the link invocation instead of silently producing a
/// console-subsystem / default-entry image.
/// The source is named inside the message: the pragma's line does not
/// reach the driver, so the diagnostic carries no position.
pub(crate) fn warn_dropped_link_pragmas(
    program: &badc::Program,
    src_path: &str,
    cfg: &CompileCfg,
    log: &mut TuLog,
) -> Result<(), ()> {
    let mut dropped: Vec<&str> = Vec::new();
    if program.entry_pragma.is_some() {
        dropped.push("entrypoint");
    }
    if program.subsystem.is_some() {
        dropped.push("subsystem");
    }
    let mut sink = badc::diag::Sink::new(cfg.front.diag.clone(), Default::default());
    for p in dropped {
        sink.emit(
            badc::diag::Code::LINK_PRAGMA_IGNORED,
            None,
            format!(
                "`#pragma {p}(...)` in `{src_path}` is not carried by an object \
                 file; compile this source in the link invocation for it to take effect"
            ),
        );
    }
    for d in sink.diagnostics() {
        log.raw(rendered(d, cfg.stderr_is_tty));
    }
    if sink.has_errors() {
        log.diag(cfg.stderr_is_tty, "badc: error: warnings treated as errors");
        return Err(());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// `-jN` compiles at most N units at once and `-j1` one: the count was
    /// `2 * N`, which left no option that asked for a sequential build of
    /// two sources.
    #[test]
    fn jobs_bounds_the_units_compiled_at_once() {
        use super::worker_count;
        assert_eq!(worker_count(Some(1), 8), 1);
        assert_eq!(worker_count(Some(3), 8), 3);
        assert_eq!(worker_count(Some(16), 2), 2);
        assert_eq!(worker_count(Some(4), 0), 1);
        let host = std::thread::available_parallelism().map_or(1, |p| p.get());
        assert_eq!(worker_count(None, usize::MAX), host);
    }
}
