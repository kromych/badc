use super::args::Cli;
use super::compile::{CompileCfg, compile_object_tu, compile_units, translate_tu, worker_count};
use super::diag::{TuLog, eprint_diagnostic};
use super::inputs::{Inputs, StdinSource, native_defined_globals, unreadable_object_reason};
use super::output::write_output;

/// `-c` / `--compile-only`: compile each `.c` source to a native
/// ELF64 ET_REL object on disk and exit. Archive / `-l` inputs
/// aren't meaningful here -- the caller is asking for the per-
/// source object emit, not a link.
pub(crate) fn compile_objects(cli: &Cli, inputs: &Inputs, stdin: &StdinSource) {
    let Inputs {
        sources, archives, ..
    } = inputs;
    if !archives.is_empty() || cli.link.names_libraries() {
        eprintln!(
            "badc: -c is incompatible with archive inputs / -l and -framework flags \
             (object emit doesn't involve linking)"
        );
        std::process::exit(1);
    }
    if sources.is_empty() {
        eprint_diagnostic("badc: error: -c requires at least one source input");
        std::process::exit(1);
    }
    let source_count = sources.len();
    let stdin_src = stdin.for_sources(sources);
    // Relocatable `-c` builds do not require `main`; the linker
    // picks the entry once it merges every TU.
    let mut reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link_default(cli), &cli.front.diag);
    reloc_opts.listing = cli.assembly;
    let extension = if cli.assembly { "s" } else { "o" };
    let mut cfg = CompileCfg::new(cli, reloc_opts, sources, stdin_src.as_deref());
    // `--export-all` widens an image's dynamic symbol table; a
    // relocatable object exports what its source declares.
    cfg.export_all = false;
    cfg.reloc_opts.freed_by_exit = source_count == 1;
    if let Some(out) = cli.output_path.as_deref() {
        if source_count != 1 {
            eprintln!(
                "badc: `-o <path>` together with `-c` requires exactly one \
                 source input ({} given)",
                source_count
            );
            std::process::exit(1);
        }
        let (log, res) = compile_object_tu(&sources[0], &cfg);
        log.flush();
        let bytes = match res {
            Ok(b) => b,
            Err(()) => std::process::exit(1),
        };
        // `-S -o -` writes the listing to standard output.
        if cli.assembly && out == std::path::Path::new("-") {
            use std::io::Write;
            if let Err(e) = std::io::stdout().write_all(&bytes) {
                eprint_diagnostic(format!("badc: error: failed to write the listing: {e}"));
                std::process::exit(1);
            }
            return;
        }
        write_output(out, &bytes, cli.target, cli.quiet, false);
    } else {
        // Each worker writes its own `<stem>.o`, so write I/O runs in
        // the pool and each `info: wrote file` line stays grouped
        // with its source's diagnostics.
        let workers = worker_count(cli.jobs, source_count);
        compile_units(sources, workers, |_, src| {
            let (mut log, res) = compile_object_tu(src, &cfg);
            let bytes = match res {
                Ok(b) => b,
                Err(()) => return (log, Err(())),
            };
            // `-c` without `-o` names the object after the source in
            // the current directory, as the other C compilers do; a
            // makefile links `foo.o` from wherever it ran the compile.
            let out = std::path::Path::new(src)
                .with_extension(extension)
                .file_name()
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::path::Path::new(src).with_extension(extension));
            match badc::write_output_file(&out, &bytes, false) {
                Ok(()) => {
                    if !cfg.quiet {
                        log.diag(
                            cfg.stderr_is_tty,
                            format!(
                                "info: wrote file {} for target {}",
                                out.display(),
                                cfg.target.id_str()
                            ),
                        );
                    }
                    (log, Ok(()))
                }
                Err(e) => {
                    log.diag(
                        cfg.stderr_is_tty,
                        format!("badc: error: failed to write {}: {e}", out.display()),
                    );
                    (log, Err(()))
                }
            }
        });
    }
}

/// `-fsyntax-only`: each source through the preprocessor and the front end,
/// or through the assembler, with their diagnostics; no output is written
/// and the status is the units'.
pub(crate) fn check_syntax(cli: &Cli, inputs: &Inputs, stdin: &StdinSource) {
    let sources = &inputs.sources;
    if sources.is_empty() {
        eprint_diagnostic("badc: error: -fsyntax-only requires at least one source input");
        std::process::exit(1);
    }
    let stdin_src = stdin.for_sources(sources);
    let reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link_default(cli), &cli.front.diag);
    let cfg = CompileCfg::new(cli, reloc_opts, sources, stdin_src.as_deref());
    let workers = worker_count(cli.jobs, sources.len());
    compile_units(sources, workers, |_, src| {
        // An assembler unit is checked by assembling it, which happens as
        // its object is encoded.
        if cli.front.source_kind(src).is_asm() {
            let (log, res) = compile_object_tu(src, &cfg);
            return (log, res.map(drop));
        }
        let mut log = TuLog::default();
        let res = translate_tu(src, None, &cfg, &mut log).map(drop);
        (log, res)
    });
}

/// `--dump-records`: each C source through the front end, then one
/// `struct|union <tag> <size> <align>` line per complete tagged record, in
/// definition order, and `typedef <name> <size> <align>` per file-scope
/// typedef naming a record, each followed by `  <member> <offset>` for each named member,
/// or `  <member> <offset> <bit offset> <width>` for a bit-field, the offset
/// being its storage unit's.
pub(crate) fn dump_records(cli: &Cli, inputs: &Inputs, stdin: &StdinSource) {
    let sources = &inputs.sources;
    if sources.is_empty() {
        eprint_diagnostic("badc: error: --dump-records requires at least one source input");
        std::process::exit(1);
    }
    let stdin_src = stdin.for_sources(sources);
    let reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link_default(cli), &cli.front.diag);
    let cfg = CompileCfg::new(cli, reloc_opts, sources, stdin_src.as_deref());
    let workers = worker_count(cli.jobs, sources.len());
    let dumps = compile_units(sources, workers, |_, src| {
        let mut log = TuLog::default();
        let res = translate_tu(src, None, &cfg, &mut log).map(|p| record_layouts(&p));
        (log, res)
    });
    for dump in dumps {
        outln!("{dump}");
    }
}

/// Each C source through the front end, then one `<name>\t<text>` line per
/// entry `entries` takes from its program.
fn dump_units(
    cli: &Cli,
    inputs: &Inputs,
    stdin: &StdinSource,
    flag: &str,
    entries: fn(&badc::Program) -> Vec<(String, String)>,
) {
    let tabbed = |p: &badc::Program| {
        (entries(p).iter())
            .map(|(name, text)| format!("{name}\t{text}\n"))
            .chain(["\n".to_string()])
            .collect::<String>()
    };
    render_units(cli, inputs, stdin, flag, tabbed);
}

/// Each C source through the front end, then the text `render` makes of
/// its program.
fn render_units(
    cli: &Cli,
    inputs: &Inputs,
    stdin: &StdinSource,
    flag: &str,
    render: impl Fn(&badc::Program) -> String + Sync,
) {
    let sources = &inputs.sources;
    if sources.is_empty() {
        eprint_diagnostic(format!(
            "badc: error: {flag} requires at least one source input"
        ));
        std::process::exit(1);
    }
    let stdin_src = stdin.for_sources(sources);
    let reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link_default(cli), &cli.front.diag);
    let cfg = CompileCfg::new(cli, reloc_opts, sources, stdin_src.as_deref());
    let workers = worker_count(cli.jobs, sources.len());
    let dumps = compile_units(sources, workers, |_, src| {
        let mut log = TuLog::default();
        let res = translate_tu(src, None, &cfg, &mut log).map(|p| render(&p));
        (log, res)
    });
    for dump in dumps {
        out!("{dump}");
    }
}

/// `--dump-prototypes`: one `<name>\t<type>` line per function and extern
/// object each source declares, the type that of its address.
pub(crate) fn dump_prototypes(cli: &Cli, inputs: &Inputs, stdin: &StdinSource) {
    dump_units(cli, inputs, stdin, "--dump-prototypes", |p| {
        p.prototypes.clone()
    });
}

/// `--zig-translate-c`: each source's declarations and macros as a Zig
/// module.
#[cfg(feature = "zig")]
pub(crate) fn zig_translate_c(cli: &Cli, inputs: &Inputs, stdin: &StdinSource) {
    render_units(cli, inputs, stdin, "--zig-translate-c", |p| {
        p.zig_translation.clone()
    });
}

/// The Zig translation of the C header `path` a Zig module binds, under
/// the C options; its diagnostics are written and an error exits.
#[cfg(feature = "zig")]
pub(crate) fn zig_translate_header(cli: &Cli, path: &str) -> String {
    let mut front = cli.front.clone();
    front.zig_translate_c = true;
    let sources = [path.to_string()];
    let reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link_default(cli), &cli.front.diag);
    let mut cfg = CompileCfg::new(cli, reloc_opts, &sources, None);
    (cfg.front, cfg.deps) = (&front, None);
    cfg.zig_dependency = true;
    let mut log = TuLog::default();
    let res = translate_tu(path, None, &cfg, &mut log);
    log.flush();
    match res {
        Ok(p) => p.zig_translation,
        Err(()) => std::process::exit(1),
    }
}

/// `--dump-enumerators`: one `<name>\t<value>` line per enumeration
/// constant each source declares at file scope.
pub(crate) fn dump_enumerators(cli: &Cli, inputs: &Inputs, stdin: &StdinSource) {
    dump_units(cli, inputs, stdin, "--dump-enumerators", |p| {
        (p.enumerators())
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    });
}

fn record_layouts(program: &badc::Program) -> String {
    use core::fmt::Write;
    let mut out = String::new();
    let tagged = (program.structs.iter())
        .filter(|s| s.is_complete && !s.is_anonymous && !s.is_vector && !s.is_array)
        .map(|s| {
            (
                if s.is_union { "union" } else { "struct" },
                s.name.as_str(),
                s,
            )
        });
    for s in tagged {
        let (kind, name, s) = s;
        let _ = writeln!(out, "{kind} {name} {} {}", s.size, s.align);
        write_members(&mut out, s);
    }
    for t in &program.typedefs {
        let sign = match t.signed {
            Some(true) => " signed",
            Some(false) => " unsigned",
            None => "",
        };
        let _ = writeln!(out, "typedef {} {} {}{sign}", t.name, t.size, t.align);
        if let Some(id) = t.record {
            write_members(&mut out, &program.structs[id]);
        }
    }
    out
}

fn write_members(out: &mut String, s: &badc::StructDef) {
    use core::fmt::Write;
    for f in &s.fields {
        if f.bit_width > 0 {
            let _ = writeln!(
                out,
                "  {} {} {} {}",
                f.name, f.offset, f.bit_offset, f.bit_width
            );
        } else {
            let _ = writeln!(out, "  {} {}", f.name, f.offset);
        }
    }
}

/// Compile a slice of C sources into archive members and their defined global symbols.
pub(crate) fn compile_c_archive_members(
    cli: &Cli,
    sources: &[String],
    stdin: &StdinSource,
) -> Vec<(badc::ArchiveMember, Vec<String>)> {
    if sources.is_empty() {
        return Vec::new();
    }
    let stdin_src = stdin.for_sources(sources);
    let reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, pic_link_default(cli), &cli.front.diag);
    let mut cfg = CompileCfg::new(cli, reloc_opts, sources, stdin_src.as_deref());
    // `--export-all` widens an image's dynamic symbol table; a
    // relocatable object exports what its source declares.
    cfg.export_all = false;
    // `--ar` bundles objects; archive assembly has no dependency output.
    cfg.deps = None;
    cfg.dep_output = None;
    // Compile every source (concurrently under `--jobs`), folding the
    // member bytes + defined-symbol index in source order. The member
    // name is the input's file stem with a `.o` suffix, matching a
    // plain `-c` per-source output.
    let workers = worker_count(cli.jobs, sources.len());
    let compiled = compile_units(sources, workers, |_, src| {
        let (mut log, res) = compile_object_tu(src, &cfg);
        match res {
            Ok(bytes) => match native_defined_globals(&bytes, src, cli.target) {
                Ok(defined) => (log, Ok((bytes, defined))),
                Err(e) => {
                    log.diag(cfg.stderr_is_tty, e);
                    (log, Err(()))
                }
            },
            Err(()) => (log, Err(())),
        }
    });
    compiled
        .into_iter()
        .enumerate()
        .map(|(i, (bytes, defined))| {
            let base = std::path::Path::new(&sources[i])
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| format!("tu{i}"));
            (
                badc::ArchiveMember {
                    name: format!("{base}.o"),
                    bytes,
                },
                defined,
            )
        })
        .collect()
}

/// `--ar` mode: bundle each `.c` input (compiled to a native
/// relocatable object) plus any passed-in `.o` into a single
/// SysV `ar` archive named by `-o`. Member bytes are the
/// exact same blob `-c` would have written to disk; the
/// symbol index lists the names [`native_defined_globals`]
/// gives for each member.
pub(crate) fn build_archive(cli: &Cli, inputs: &Inputs, stdin: &StdinSource) {
    build_archive_inner(cli, inputs, stdin, Vec::new());
}

#[cfg(any(feature = "modula2", feature = "fortran"))]
pub(crate) fn build_archive_with_prebuilt(
    cli: &Cli,
    inputs: &Inputs,
    stdin: &StdinSource,
    prebuilt: Vec<(String, Vec<u8>)>,
) {
    build_archive_inner(cli, inputs, stdin, prebuilt);
}

fn build_archive_inner(
    cli: &Cli,
    inputs: &Inputs,
    stdin: &StdinSource,
    prebuilt: Vec<(String, Vec<u8>)>,
) {
    let Inputs {
        sources,
        objects,
        archives,
        ..
    } = inputs;
    if !archives.is_empty() || cli.link.names_libraries() {
        eprintln!(
            "badc: --ar can't be combined with archive inputs / -l and -framework flags \
             (the archive is an output, not a link target)"
        );
        std::process::exit(1);
    }
    let Some(out_path) = cli.output_path.clone() else {
        eprint_diagnostic("badc: error: --ar requires -o <archive>.a");
        std::process::exit(1);
    };
    let total_inputs = sources.len() + objects.len() + prebuilt.len();
    if total_inputs == 0 {
        eprint_diagnostic("badc: error: --ar requires at least one input");
        std::process::exit(1);
    }
    let mut members: Vec<badc::ArchiveMember> = Vec::with_capacity(total_inputs);
    let mut sym_index: Vec<(usize, Vec<String>)> = Vec::with_capacity(total_inputs);
    for (member, defined) in compile_c_archive_members(cli, sources, stdin) {
        sym_index.push((members.len(), defined));
        members.push(member);
    }
    for (name, bytes) in prebuilt {
        let defined = match native_defined_globals(&bytes, &name, cli.target) {
            Ok(d) => d,
            Err(e) => {
                eprint_diagnostic(e);
                std::process::exit(1);
            }
        };
        sym_index.push((members.len(), defined));
        members.push(badc::ArchiveMember { name, bytes });
    }
    for (i, obj_path) in objects.iter().enumerate() {
        let base = std::path::Path::new(obj_path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("obj{i}"));
        let bytes = match std::fs::read(obj_path) {
            Ok(b) => b,
            Err(e) => {
                eprint_diagnostic(format!("badc: error: cannot read `{obj_path}`: {e}"));
                std::process::exit(1);
            }
        };
        if !badc::is_native_object(&bytes) {
            eprint_diagnostic(format!(
                "badc: error: `{obj_path}`: {}",
                unreadable_object_reason(&bytes, cli.target)
            ));
            std::process::exit(1);
        }
        let defined = match native_defined_globals(&bytes, obj_path, cli.target) {
            Ok(d) => d,
            Err(e) => {
                eprint_diagnostic(e);
                std::process::exit(1);
            }
        };
        sym_index.push((members.len(), defined));
        members.push(badc::ArchiveMember {
            name: format!("{base}.o"),
            bytes,
        });
    }
    let blob = badc::write_archive(&members, &sym_index);
    write_output(&out_path, &blob, cli.target, cli.quiet, false);
}

/// Whether a `-c` / `--ar` object is laid out for a link that applies
/// its relocations after mapping; see [`badc::NativeOptions::pic_link`].
///
/// The default is that it is: this toolchain's own linker is the usual
/// consumer and its default executable is `ET_DYN`, so a `const` object
/// carrying a relocation cannot ride the read-only prefix and would
/// otherwise cost its whole `.rodata` that placement.
///
/// Two inputs state the opposite -- a link that resolves the relocation
/// statically -- and keep such storage in `.rodata`: an explicit
/// `-fno-pic` / `-fno-pie`, and the kernel code model, which by
/// definition names a static link at fixed addresses.
pub(crate) fn pic_link_default(cli: &Cli) -> bool {
    !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel
}
