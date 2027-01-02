use badc::{Compiler, OutputKind};

use super::args::Cli;
use super::compile::{
    CompileCfg, Recompile, compile_native_tu, compile_units, compile_wasm_tu, worker_count,
};
use super::diag::{color_diagnostics, eprint_diagnostic, eprint_error, rendered};

use super::inputs::{
    Inputs, LinkInput, StdinSource, fat_slice_for_target, find_library, foreign_object_reason,
    machine_label, read_shared_library, target_machine, unreadable_object_reason,
};
use super::options::Mode;
use super::output::{post_write_native, write_output};
use super::paths::default_output_path;
use super::stats::LinkStats;

/// The native-link path produces every executable and shared
/// library on every target: ELF for Linux, the MergedNative-to-
/// Build synthesizer for Mach-O / PE.
///   .c sources -> Compiler::compile() -> ET_REL bytes
///                                     -> parse_native_elf
///   .o inputs  -> parse_native_elf
///   .a inputs  -> read_indexed_archive_at -> parse_native_elf per
///                 member the link pulls
/// All collected NativeObjects feed link_native_objects, the
/// per-arch PLT pass, and write_native_image_from_merged. The
/// image carries DWARF (subprogram + variable + type DIEs ride
/// the merged per-`.o` `.debug_info`; `.debug_frame` keeps the
/// inputs' records and adds the writer's for the functions badc
/// lowered), every input's `.eh_frame` as one table under
/// `PT_GNU_EH_FRAME`, on Mach-O an `__unwind_info` over every function
/// beside the inputs' `__eh_frame`,
/// variadic libc imports, `#pragma` exports, and `_Thread_local`
/// storage in each format's native shape: ELF PT_TLS, the PE TLS
/// directory + `_tls_index`, the Mach-O TLV descriptors and code
/// signature. `--jit` / `--interp` and `-c` / `--ar` take their own paths.
pub(crate) fn link_image(cli: &Cli, inputs: Inputs, stdin: &StdinSource) {
    link_image_with_prebuilt(cli, inputs, stdin, Vec::new(), None);
}

/// [`link_image`] with `prebuilt` objects linked ahead of the inputs, and
/// `default_first_source` naming the image when no source does.
pub(crate) fn link_image_with_prebuilt(
    cli: &Cli,
    inputs: Inputs,
    stdin: &StdinSource,
    prebuilt: Vec<badc::NativeObject>,
    default_first_source: Option<&str>,
) {
    let Inputs {
        sources,
        ordered,
        mut shared_libs,
        mut target_libc,
        ..
    } = inputs;
    super::driver::refuse_link_options(cli, false);
    if cli.target.is_wasm() {
        return link_wasm_image(
            cli,
            sources,
            ordered,
            Vec::new(),
            default_first_source,
            stdin,
        );
    }
    let mut stats = LinkStats::new();

    // These objects are linked into an image below. A position-
    // independent one takes its data relocations at load time (ELF
    // ET_DYN, PE base relocations, Mach-O dyld rebases), so a relocated
    // `const` cannot ride the read-only prefix and must not cost the
    // unit's pure `const` objects their place in it. A placed ELF image
    // resolves every address at link time, so its sources compile as a
    // static link's `-fno-pic -c` objects do.
    let placed = cli.mode == Mode::NativeExecutable
        && cli.exec_form().placed()
        && cli.target.binary_format() == badc::BinaryFormat::Elf;
    let mut reloc_opts =
        cli.codegen
            .relocatable_options(cli.front.optimize, !placed, &cli.front.diag);
    // A shared library's sources compile as `-fPIC` ones, so the link
    // decides which of their own definitions another component preempts.
    if cli.mode == Mode::SharedLibrary {
        reloc_opts.pic = true;
        reloc_opts.pie = false;
    }
    // `.c` -> in-memory native ELF64 ET_REL: each source compiles
    // straight to ET_REL bytes that `parse_native_elf` reads back, so no
    // intermediate `.o` is written to disk.
    let stdin_src = stdin.for_sources(&sources);
    let cfg = CompileCfg::new(cli, reloc_opts.clone(), &sources, stdin_src.as_deref());
    let mut embedded = EmbeddedSources {
        cli,
        // The functions of a `--guard-cf` image are aligned, which the runtime's build does not do.
        own_build: badc::RuntimeAbi::serves(&reloc_opts) && !cli.link.pe.guard_cf,
        reloc_opts,
        set: None,
        pool_slot: None,
        efi: false,
    };
    // `#pragma entrypoint(<name>)` names the entry function (C99 5.1.2.2.1), the
    // first unit's winning; without one `program_entry` chooses.
    // A CLI `--entry=` / `--subsystem=` seeds the override and wins
    // over any per-TU pragma (the loop below only fills a `None`).
    let mut entry_override: Option<String> = cli.link.entry.clone();
    // `#pragma subsystem(<kind>)` selects the Windows PE subsystem.
    // Like the entry pragma it is per-TU; the first TU that names
    // one wins. Captured here from the compiled `Program` because
    // the ET_REL round-trip the native path takes does not carry
    // it (the source-level pragma rides the in-memory `Program`,
    // not a section), then threaded to the PE writer.
    let mut subsystem_override: Option<badc::Subsystem> = cli.link.subsystem;
    let mut source_auto_includes: Vec<Vec<badc::AutoInclude>> = Vec::with_capacity(sources.len());
    // Compile every source (concurrently under `--jobs`), then fold
    // the per-unit facts in source order so entry / subsystem
    // resolution and object order stay scheduling-independent. A
    // multi-source build prints `info: compiling <path>` per unit, the
    // resolved `#include` trace under `-H`, and the compiler's warnings
    // to stderr, as the JIT / interp paths do.
    let workers = worker_count(cli.jobs, sources.len());
    let tus = compile_units(&sources, workers, |_, src| {
        compile_native_tu(src, None, &cfg)
    });
    let mut source_objs: Vec<Option<badc::NativeObject>> = Vec::with_capacity(sources.len());
    let mut ssa_dumps: Vec<String> = Vec::with_capacity(sources.len());
    for (i, mut tu) in tus.into_iter().enumerate() {
        if entry_override.is_none() {
            entry_override = tu.entry;
        }
        if subsystem_override.is_none() {
            subsystem_override = tu.subsystem;
        }
        source_auto_includes.push(tu.auto_includes);
        ssa_dumps.push(core::mem::take(&mut tu.ssa_dump));
        tu.obj.source = sources[i].clone();
        source_objs.push(Some(tu.obj));
    }
    stats.mark("compile");
    // The firmware runs an application that starts at `efi_main`, unless the
    // program or an option asks for something else.
    if cli.target.is_uefi() {
        entry_override.get_or_insert_with(|| String::from("efi_main"));
        subsystem_override.get_or_insert(badc::Subsystem::EfiApplication);
    }
    // `--freestanding` drops the embedded startup runtime: the
    // program's own entry becomes the image entry and the entry
    // adapter resolves to it. A freestanding build is requested only
    // by the flag. A program that merely defines `__c5_entry`
    // without the flag keeps the runtime, so its definition collides
    // with the runtime's `__c5_entry` -- a duplicate-symbol link
    // error rather than a silent switch to a freestanding image.
    //
    // Without an explicit `#pragma entrypoint`, a freestanding image
    // enters at `__c5_entry` (the default `main` need not exist).
    if cli.freestanding && entry_override.is_none() {
        entry_override = Some("__c5_entry".to_string());
    }
    // A freestanding image must supply its own entry symbol; the
    // embedded runtime that would otherwise define `__c5_entry` is
    // not linked. The entry may come from any input -- a compiled
    // source, a `.o`, or an archive member -- so the defined-entry
    // check runs below, after objects and archive members are
    // parsed, rather than as a bare undefined-symbol relocation at
    // link time.
    let freestanding_entry = cli.freestanding.then(|| {
        entry_override
            .as_deref()
            .unwrap_or("__c5_entry")
            .to_string()
    });
    // A named entry (`/ENTRY`, `-e`) is a link root as well: a WDK driver
    // enters at `GsDriverEntry`, an archive member of
    // BufferOverflowFastFailK.lib.
    let entry_root = freestanding_entry
        .clone()
        .or_else(|| entry_override.clone());
    // Link order: the startup runtime where crt1.o stands, the prebuilt
    // objects, then the inputs.
    let mut slots = vec![Slot::Fixed(Vec::new())];
    if !prebuilt.is_empty() {
        slots.push(Slot::Fixed(prebuilt));
    }
    let mut source_slots = vec![0; sources.len()];
    // Compiled resource files, which link.exe takes for the image's `.rsrc`.
    let mut resources = Vec::new();
    // A module-definition file's `LIBRARY` name, for the export directory.
    let mut def_image_name: Option<String> = None;
    let mut vcrt = false;
    for input in ordered {
        if let LinkInput::Object(path) = &input
            && let Some(res) = read_resource_input(path, cli.target)
        {
            resources.push(res);
            continue;
        }
        if let LinkInput::Object(path) = &input
            && let Some((obj, name)) = read_definition_input(path, cli.target)
        {
            def_image_name = def_image_name.or(name);
            slots.push(Slot::Fixed(vec![obj]));
            continue;
        }
        let slot = match input {
            LinkInput::Source(i) => {
                source_slots[i] = slots.len();
                Slot::Fixed(source_objs[i].take().into_iter().collect())
            }
            LinkInput::Object(path) => Slot::Fixed(vec![read_object_input(&path, cli.target)]),
            LinkInput::Archive { path, whole } => {
                vcrt |= is_static_vc_runtime(&path);
                let joins =
                    |member: &[u8]| whole || cli.link.objc_members && badc::has_objc_code(member);
                let archive = read_archive(&path, cli.target, joins);
                for lib in archive.imports {
                    shared_libs.push(lib);
                    slots.push(Slot::Shared(shared_libs.len() - 1));
                }
                slots.push(Slot::Fixed(archive.joined));
                Slot::Lazy {
                    members: archive.members,
                    pulled: Vec::new(),
                }
            }
            LinkInput::Shared(i) => Slot::Shared(i),
            LinkInput::Group(open) => Slot::Group(open),
        };
        slots.push(slot);
    }
    // The delay-load helper joins as `/INCLUDE:` would make it.
    if !cli.link.delay_load.is_empty() {
        slots.push(Slot::Fixed(vec![badc::delay_load_root(target_machine(
            cli.target,
        ))]));
    }
    // ld64 checks a bundle's references against its loader as against a
    // library on the command line.
    if let Some(path) = &cli.link.bundle_loader {
        shared_libs.push(read_bundle_loader(path, cli.target));
        slots.push(Slot::Shared(shared_libs.len() - 1));
    }
    stats.mark("parse");
    if entry_override.is_none() && cli.mode != Mode::SharedLibrary {
        entry_override = program_entry(&mut slots, cli.target).map(str::to_string);
    }
    // link.exe infers the GUI subsystem from a `WinMain` / `wWinMain` entry.
    if subsystem_override.is_none()
        && cli.target.binary_format() == badc::BinaryFormat::Pe
        && matches!(entry_override.as_deref(), Some("WinMain" | "wWinMain"))
    {
        subsystem_override = Some(badc::Subsystem::Windows);
    }
    embedded.efi = matches!(
        subsystem_override,
        Some(
            badc::Subsystem::EfiApplication
                | badc::Subsystem::EfiBootServiceDriver
                | badc::Subsystem::EfiRuntimeDriver
                | badc::Subsystem::EfiRom
        )
    );
    if let Some(lib) = target_libc.as_mut()
        && !loads_user_mode_crt(cli, subsystem_override)
    {
        lib.drop_default_dll();
    }
    // The startup runtime calls the C runtime the link's own libraries supply
    // when they supply the UCRT's startup interface (ucrt.lib, ucrtbase.dll).
    let ucrt = cli.target.binary_format() == badc::BinaryFormat::Pe
        && (shared_libs.iter()).any(|l| l.exports.contains("_configure_narrow_argv"));
    let vcrt = vcrt && cli.target.binary_format() == badc::BinaryFormat::Pe;
    let mut runtime = Vec::new();
    let runtime_dump = embedded.push_runtime(
        entry_override.as_deref(),
        subsystem_override,
        (ucrt, vcrt),
        &mut runtime,
    );
    slots[0] = Slot::Fixed(runtime);
    stats.mark(if embedded.set.is_some() {
        "runtime(set)"
    } else {
        "runtime"
    });
    let recompiled = rebind_auto_includes(
        &cfg,
        &mut embedded,
        &mut slots,
        &source_slots,
        &source_auto_includes,
        &sources,
        &mut stats,
    );
    for (i, dump) in recompiled {
        ssa_dumps[i] = dump;
    }
    // Each unit's dump is that of the compile the link keeps, then the
    // runtime's.
    for dump in ssa_dumps.iter().chain([&runtime_dump]) {
        eprint!("{dump}");
    }
    let (native_objs, archive_inclusions) = select_archive_members(
        &mut embedded,
        slots,
        &mut shared_libs,
        &mut target_libc,
        entry_root.as_deref(),
        &mut stats,
    );
    stats.mark("select");
    if native_objs.is_empty() {
        eprint_diagnostic("badc: error: no inputs");
        std::process::exit(1);
    }
    // With every source, object, and pulled archive member now
    // parsed, a named or freestanding image's entry must be defined.
    if let Some(entry) = &entry_root {
        let defined = native_objs.iter().any(|o| {
            o.symbols
                .iter()
                .any(|s| s.name == *entry && s.section == badc::NativeSymSection::Text)
        });
        if !defined {
            eprint_diagnostic(match cli.freestanding {
                true => format!(
                    "badc: error: --freestanding: image entry `{entry}` is not defined; \
                     a freestanding image must provide its own entry point"
                ),
                false => {
                    format!("badc: error: the image entry `{entry}` is not defined in any input")
                }
            });
            std::process::exit(1);
        }
    }
    emit_image(
        cli,
        ImageInputs {
            objs: &native_objs,
            shared_libs: &shared_libs,
            inclusions: &archive_inclusions,
            entry: entry_override.as_deref(),
            subsystem: subsystem_override,
            first_source: default_first_source
                .or_else(|| sources.first().map(|s| s.as_str()))
                .unwrap_or("a"),
            resources: &resources,
            library: def_image_name.as_deref(),
        },
        &mut stats,
    );
}

/// Whether an image may import the user-mode C library: it is neither
/// freestanding nor of a passthrough-entry subsystem (native / EFI).
fn loads_user_mode_crt(cli: &Cli, subsystem: Option<badc::Subsystem>) -> bool {
    !cli.freestanding
        && !matches!(
            subsystem,
            Some(
                badc::Subsystem::Native
                    | badc::Subsystem::Driver
                    | badc::Subsystem::EfiApplication
                    | badc::Subsystem::EfiBootServiceDriver
                    | badc::Subsystem::EfiRuntimeDriver
                    | badc::Subsystem::EfiRom
            )
        )
}

/// The front end the driver's own sources compile under: the library's
/// [`badc::embedded_unit_options`], on the link's header search.
pub(crate) fn embedded_compile_options(cli: &Cli, label: &str) -> badc::CompileOptions {
    // The target as the user's units see it: a runtime source tests the
    // macros these settings predefine, and is emitted under them.
    badc::embedded_unit_options(label, cli.front.optimize)
        .with_system_include_paths(cli.front.system_include_paths.clone())
        .with_own_header_roots(cli.front.own_header_roots.clone())
        .with_translation_time(cli.front.translation_time)
        .with_no_fp_regs(cli.codegen.no_fp_regs)
        .with_x86_features(cli.codegen.x86_features)
        .with_wasm_simd128(cli.codegen.wasm_simd128)
        .with_wasm_tail_call(cli.codegen.wasm_tail_call)
        .with_wasm_exceptions(cli.codegen.wasm_exceptions)
        .with_wasm_atomics(cli.codegen.wasm_atomics)
        .with_elf_class(cli.codegen.elf_class)
        .with_code_model(cli.codegen.code_model)
}

/// The sources the driver compiles itself: the startup runtime, and the
/// compiler-runtime + libc pool a link pulls only when its own inputs
/// leave symbols undefined.
struct EmbeddedSources<'a> {
    cli: &'a Cli,
    reloc_opts: badc::NativeOptions,
    /// The runtime's own build serves the link: its ABI options are the
    /// build's. The sources then compile as that build does, whatever the
    /// link tunes, from the installed copy of the bundled headers where the
    /// link reads one; otherwise under the link's options.
    own_build: bool,
    /// The runtime's own build, compiled ahead from the bundled headers, when
    /// one is provided and the link reads no installed copy of them.
    set: Option<badc::RuntimeSet>,
    /// The slot the pool joined; it is compiled at most once per link.
    pool_slot: Option<usize>,
    /// The image is a UEFI one: the pool compiles with `__BADC_EFI__`.
    efi: bool,
}

impl EmbeddedSources<'_> {
    /// Compile one embedded source to relocatable bytes: the same
    /// compile and emit chain as a file, with no filesystem read.
    /// `dump` clears `--dump-ssa` for a speculative compile; the dump text
    /// comes back with the bytes.
    fn compile(
        &self,
        label: &str,
        src: String,
        extra: &[(&str, &str)],
        dump: bool,
    ) -> Result<(Vec<u8>, String), badc::C5Error> {
        let copts = self.source_options(label, extra);
        let program = Compiler::with_options(src, self.cli.target, copts).compile()?;
        let mut opts = self.emit_options();
        opts.dump_ssa = self.reloc_opts.dump_ssa && dump;
        badc::emit_native_reporting(program, self.cli.target, opts, None)
            .map(|e| (e.image, e.ssa_dump))
    }

    /// The object of a source that the driver has made.
    fn object(&self, label: &str, src: String) -> badc::NativeObject {
        let object = self
            .compile(label, src, &[], false)
            .and_then(|(bytes, _)| badc::parse_native_elf(&bytes));
        match object {
            Ok(mut o) => {
                o.source = label.to_string();
                o
            }
            Err(e) => {
                eprint_error("", &e);
                std::process::exit(1);
            }
        }
    }

    /// What an embedded source compiles under. The embedded runtime gates
    /// its sections on macros the driver sets per image in `extra`:
    /// `__BADC_C5_START__` (an entry stub is emitted), `__BADC_SHARED__` (a
    /// shared library that loads the user-mode CRT),
    /// `__BADC_WIN_WINMAIN__` (WinMain-shaped entry), `__BADC_WIN_WIDE__`
    /// (wide `wmain` / `wWinMain` entry), `__BADC_WIN_UCRT__` (the link
    /// supplies the UCRT), `__BADC_WIN_VCRT__` (the link names the static
    /// VC runtime).
    fn source_options(&self, label: &str, extra: &[(&str, &str)]) -> badc::CompileOptions {
        let defines = (extra.iter()).map(|(k, v)| (k.to_string(), v.to_string()));
        // The sysroot's headers are searched after the bundled ones, which
        // the runtime's sources never leave, so the own build takes none.
        let front = if self.own_build {
            badc::embedded_unit_options(label, self.reloc_opts.optimize)
                .with_own_header_roots(self.cli.front.own_header_roots.clone())
        } else {
            embedded_compile_options(self.cli, label)
        };
        front
            .with_defines(defines.collect())
            .with_no_entry_point(true)
    }

    /// What an embedded source is emitted under: the runtime's own build's
    /// options when they serve the link, else the link's.
    fn emit_options(&self) -> badc::NativeOptions {
        if self.own_build {
            badc::runtime_emit_options(self.reloc_opts.optimize, self.reloc_opts.debug_info)
        } else {
            self.reloc_opts.clone().for_embedded_sources()
        }
    }

    /// Compile the startup runtime for this image and append its
    /// objects. The runtime source compiles to nothing unless one of
    /// the gate macros below is set.
    /// The `--dump-ssa` text of the runtime's units comes back, for the
    /// link to print after its own units'.
    fn push_runtime(
        &mut self,
        entry_override: Option<&str>,
        subsystem_override: Option<badc::Subsystem>,
        (ucrt, vcrt): (bool, bool),
        objs: &mut Vec<badc::NativeObject>,
    ) -> String {
        let mut dumps = String::new();
        if self.own_build && self.cli.front.own_header_roots.is_empty() {
            self.set = super::runtime_sets::runtime_set(self.cli.target, self.reloc_opts.optimize);
        }
        let links_crt = loads_user_mode_crt(self.cli, subsystem_override);
        let shared = self.cli.mode == Mode::SharedLibrary;
        // The startup section (`__c5_entry`, `__c5_exit`, `environ`) links
        // only when the writer emits an entry stub -- not into shared
        // libraries. `__c5_entry` calls the entry, `main` unless
        // `#pragma entrypoint` names another, in the shape its name selects:
        // a GUI-subsystem program with a plain `main` still receives
        // argc/argv.
        let entry = entry_override.unwrap_or("main");
        let start = (!shared && links_crt).then(|| badc::EntryShape::of(entry, self.cli.target));
        let variant = badc::RuntimeVariant {
            start,
            shared: shared && links_crt,
            ucrt,
            vcrt: vcrt && start.is_some(),
        };
        let runtime_defines = variant.defines();
        let runtime_defines: Vec<(&str, &str)> = (runtime_defines.iter())
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        // An installed runtime source (`<badc-home>/lib/<name>`) replaces
        // the embedded body on the header overlay's terms: the unit keeps
        // the embedded source's label, so the DWARF unit name, the line
        // table and the link map carry no path of the build machine.
        let runtime_dir = self.cli.badc_home.as_ref().map(|h| h.join("lib"));
        for (name, body) in badc::embedded_runtime().iter() {
            let label = badc::embedded_source_label("runtime", name, self.cli.target);
            let installed = runtime_dir.as_ref().map(|d| d.join(name));
            let built = (self.set.as_ref())
                .filter(|_| {
                    !self.reloc_opts.dump_ssa && !installed.as_ref().is_some_and(|p| p.is_file())
                })
                .and_then(|set| set.variant(name, &variant));
            if let Some(bytes) = built {
                objs.push(self.built_object(bytes, &label));
                badc::bind_runtime_entry(objs.last_mut().expect("pushed"), entry);
                continue;
            }
            let src = match &installed {
                Some(p) if p.is_file() => match std::fs::read_to_string(p) {
                    Ok(s) => s,
                    Err(e) => {
                        eprint_diagnostic(format!(
                            "badc: error: cannot read installed runtime {}: {e}",
                            p.display()
                        ));
                        std::process::exit(1);
                    }
                },
                _ => body.to_string(),
            };
            let (bytes, dump) = self
                .compile(&label, src, &runtime_defines, true)
                .unwrap_or_else(|e| {
                    eprint_error("", &e);
                    if let Some(p) = installed.filter(|p| p.is_file()) {
                        eprint_diagnostic(format!(
                            "badc: note: {label} was read from {}",
                            p.display()
                        ));
                    }
                    std::process::exit(1);
                });
            dumps.push_str(&dump);
            match badc::parse_native_elf(&bytes) {
                Ok(mut o) => {
                    o.source = label.clone();
                    badc::bind_runtime_entry(&mut o, entry);
                    objs.push(o);
                }
                Err(e) => {
                    eprint_diagnostic(format!("badc: {label}: {e}"));
                    std::process::exit(1);
                }
            }
        }
        dumps
    }

    /// A runtime object of the set, read as its source's compile would be.
    fn built_object(&self, bytes: &[u8], label: &str) -> badc::NativeObject {
        let mut o = badc::parse_native_elf(bytes).unwrap_or_else(|e| {
            eprint_diagnostic(format!("badc: {label}: {e}"));
            std::process::exit(1);
        });
        if !self.reloc_opts.debug_info {
            o.drop_debug_info();
        }
        o.source = label.to_string();
        o
    }

    /// Compiler-runtime helpers (a libgcc / compiler-rt subset) and the
    /// bundled C-library sources join the pool on demand, after the
    /// user's archives so a real libgcc on the link line wins. Each source
    /// is a member whose index lists the names it defines for this image, a
    /// source gating itself off for the target none, and compiles once the
    /// link wants one of them. Whether the selection stalls turns on the
    /// link's inputs, the host's C library among them, so these compiles
    /// stay out of the `--dump-ssa` output. The pool joins `slots` as its
    /// last archive.
    fn push_pool(&mut self, slots: &mut Vec<Slot>, stats: &mut LinkStats) {
        self.pool_slot = Some(slots.len());
        let target = self.cli.target;
        // The set's pool is built without `__BADC_EFI__`.
        if let Some(set) = self.set.as_mut().filter(|_| !self.efi) {
            let drop_debug = !self.reloc_opts.debug_info;
            let members = (core::mem::take(&mut set.pool).into_iter())
                .map(|(label, bytes, names)| {
                    Member::Source(Box::new(PoolSource {
                        label,
                        unit: PoolUnit::Built { bytes, drop_debug },
                        target,
                        names: names.into_iter().collect(),
                    }))
                })
                .collect();
            stats.mark("rtlib(set)");
            slots.push(Slot::Lazy {
                members,
                pulled: Vec::new(),
            });
            return;
        }
        let label = |dir, name| badc::embedded_source_label(dir, name, target);
        let sources: Vec<(String, &'static str)> = (badc::embedded_compiler_rt().iter())
            .map(|(name, body)| (label("compiler-rt", name), *body))
            .chain((badc::embedded_libc().iter()).map(|(name, body)| (label("libc", name), *body)))
            .collect();
        let extra: &[(&str, &str)] = if self.efi {
            &[("__BADC_EFI__", "1")]
        } else {
            &[]
        };
        let mut emit = self.emit_options();
        emit.dump_ssa = false;
        let emit = std::sync::Arc::new(emit);
        let this = &*self;
        // Hidden, as libgcc.a's and libc_nonshared.a's definitions are: a
        // shared library exports none of them.
        let hidden = Some(badc::SymVisibility::Hidden);
        let indexed = badc::map_concurrently(&sources, |(label, body)| {
            let options = this
                .source_options(label, extra)
                .with_default_visibility(hidden);
            badc::source_definitions(body, target, &options).map(|names| (options, names))
        });
        let mut members = Vec::new();
        for ((label, body), indexed) in sources.into_iter().zip(indexed) {
            let (options, names) = indexed.unwrap_or_else(|e| {
                eprint_error("", &e);
                std::process::exit(1);
            });
            if !names.is_empty() {
                let emit = emit.clone();
                let source = PoolSource {
                    label,
                    unit: PoolUnit::Source {
                        body,
                        options: Box::new(options),
                        emit,
                    },
                    target,
                    names,
                };
                members.push(Member::Source(Box::new(source)));
            }
        }
        stats.mark("rtlib");
        slots.push(Slot::Lazy {
            members,
            pulled: Vec::new(),
        });
    }
}

/// An on-demand source of the pool and the names its index lists.
struct PoolSource {
    label: String,
    unit: PoolUnit,
    target: badc::Target,
    names: std::collections::BTreeSet<String>,
}

/// How a pool member's object is had: compiled from its source, or taken
/// from the runtime set, whose `-O0` objects carry debug information the
/// link may not want.
enum PoolUnit {
    Source {
        body: &'static str,
        options: Box<badc::CompileOptions>,
        emit: std::sync::Arc<badc::NativeOptions>,
    },
    Built {
        bytes: Vec<u8>,
        drop_debug: bool,
    },
}

impl PoolSource {
    /// The unit's object compiled from its source; `None` for a built one.
    fn compile(&self) -> Result<Option<Vec<u8>>, badc::C5Error> {
        let PoolUnit::Source {
            body,
            options,
            emit,
        } = &self.unit
        else {
            return Ok(None);
        };
        let program =
            Compiler::with_options(body.to_string(), self.target, (**options).clone()).compile()?;
        badc::emit_native_reporting(program, self.target, (**emit).clone(), None)
            .map(|e| Some(e.image))
    }
}

/// Compile, together, the on-demand sources of `members` whose index lists
/// a name `wanted` holds; read the built ones.
fn read_sources(members: &mut [Member], wanted: impl Fn(&str) -> bool) {
    let due: Vec<usize> = (0..members.len())
        .filter(|&i| matches!(&members[i], Member::Source(s) if s.names.iter().any(|n| wanted(n))))
        .collect();
    let jobs: Vec<&PoolSource> = (due.iter())
        .filter_map(|&i| match &members[i] {
            Member::Source(s) => Some(&**s),
            _ => None,
        })
        .collect();
    let compiled = badc::map_concurrently(&jobs, |s| s.compile());
    for (i, bytes) in due.into_iter().zip(compiled) {
        let Member::Source(s) = core::mem::replace(&mut members[i], Member::Absent) else {
            continue;
        };
        let PoolSource { label, unit, .. } = *s;
        let (bytes, drop_debug) = match (bytes, unit) {
            (Ok(Some(bytes)), _) => (bytes, false),
            (Ok(None), PoolUnit::Built { bytes, drop_debug }) => (bytes, drop_debug),
            (Ok(None), PoolUnit::Source { .. }) => unreachable!("a source unit compiles"),
            // A source that needs the FP registers the image withholds
            // is no member: an image needing one of its symbols finds
            // that symbol undefined.
            (Err(e), _) if e.needs_withheld_fp() => continue,
            (Err(e), _) => {
                eprint_error("", &e);
                std::process::exit(1);
            }
        };
        match badc::parse_native_elf(&bytes) {
            Ok(mut o) => {
                if drop_debug {
                    o.drop_debug_info();
                }
                o.source = label;
                members[i] = Member::Read(Box::new(o));
            }
            Err(e) => {
                eprint_diagnostic(format!("badc: {label}: {e}"));
                std::process::exit(1);
            }
        }
    }
}

/// Parse the object `label` names, refusing one foreign to `target`.
fn parse_input_object(bytes: &[u8], label: String, target: badc::Target) -> badc::NativeObject {
    let mut o = badc::parse_native_object_for(bytes, target_machine(target)).unwrap_or_else(|e| {
        eprint_diagnostic(format!("badc: {label}: {e}"));
        std::process::exit(1);
    });
    if let Some(why) = foreign_object_reason(bytes, &o, target) {
        eprint_diagnostic(format!("badc: error: `{label}` {why}"));
        std::process::exit(1);
    }
    o.source = label;
    o
}

/// A compiled resource file's bytes, when the input is one: a PE image
/// takes it into `.rsrc`, and another image refuses it.
fn read_resource_input(path: &str, target: badc::Target) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut head = [0u8; 32];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    if !badc::is_resource_file(&head) {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if target.binary_format() != badc::BinaryFormat::Pe {
        eprint_diagnostic(format!(
            "badc: error: `{path}` is a compiled resource file, which only a PE image takes"
        ));
        std::process::exit(1);
    }
    Some(bytes)
}

/// A module-definition file's exports as an object, and its image name, when
/// the input is one (by its `.def` suffix): a PE image takes it, as
/// link.exe's `/DEF:` does, and another image refuses it.
fn read_definition_input(
    path: &str,
    target: badc::Target,
) -> Option<(badc::NativeObject, Option<String>)> {
    let is_def = std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("def"));
    if !is_def {
        return None;
    }
    let fail = |why: String| -> ! {
        eprint_diagnostic(format!("badc: error: `{path}`: {why}"));
        std::process::exit(1);
    };
    if target.binary_format() != badc::BinaryFormat::Pe {
        fail("a module-definition file applies to a PE image".to_string());
    }
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(e.to_string()));
    let (mut obj, name) = badc::module_definition(&text, target_machine(target))
        .unwrap_or_else(|e| fail(e.to_string()));
    obj.source = path.to_string();
    Some((obj, name))
}

/// Read the executable `-bundle_loader` names, whose exports a bundle
/// binds to the main executable.
fn read_bundle_loader(path: &std::path::Path, target: badc::Target) -> badc::SharedLibrary {
    let fail = |why: String| -> ! {
        eprint_diagnostic(format!(
            "badc: error: -bundle_loader `{}`: {why}",
            path.display()
        ));
        std::process::exit(1);
    };
    let bytes = std::fs::read(path).unwrap_or_else(|e| fail(e.to_string()));
    let mut lib = badc::parse_mach_o_loader(&bytes).unwrap_or_else(|e| fail(e.to_string()));
    if lib.machine != super::inputs::target_machine(target) {
        fail(format!(
            "an executable for {}; the link targets {}",
            super::inputs::machine_label(lib.machine),
            super::inputs::machine_label(super::inputs::target_machine(target)),
        ));
    }
    lib.soname = path.display().to_string();
    lib
}

/// Read and parse a `.o` input.
fn read_object_input(obj_path: &str, target: badc::Target) -> badc::NativeObject {
    let bytes = match std::fs::read(obj_path) {
        Ok(b) => b,
        Err(e) => {
            eprint_diagnostic(format!("badc: error: cannot read `{obj_path}`: {e}"));
            std::process::exit(1);
        }
    };
    let bytes = fat_slice_for_target(bytes, target);
    if !badc::is_native_object(&bytes) {
        eprint_diagnostic(format!(
            "badc: error: `{obj_path}`: {}",
            unreadable_object_reason(&bytes, target)
        ));
        std::process::exit(1);
    }
    parse_input_object(&bytes, obj_path.to_string(), target)
}

/// An `.a` / `.lib` input.
struct Archive {
    /// The members that join the link without a reference to them.
    joined: Vec<badc::NativeObject>,
    /// The others.
    members: Vec<Member>,
    /// The DLLs that its import members name.
    imports: Vec<badc::SharedLibrary>,
}

/// Read an archive; `joins` tells by a member's bytes whether the link takes it
/// without a reference to it. Another one is read when the link pulls it through
/// the archive's symbol index; without an index each is read now.
fn read_archive(a_path: &str, target: badc::Target, joins: impl Fn(&[u8]) -> bool) -> Archive {
    let bytes = match std::fs::read(a_path) {
        Ok(b) => b,
        Err(e) => {
            eprint_diagnostic(format!("badc: error: cannot read `{a_path}`: {e}"));
            std::process::exit(1);
        }
    };
    // A universal (fat) archive wraps one archive per
    // architecture; read the slice matching the target.
    if badc::is_mach_o_fat(&bytes)
        && badc::mach_o_fat_slice(&bytes, target_machine(target)).is_none()
    {
        eprint_diagnostic(format!(
            "badc: error: `{a_path}` is a universal (fat) container with no {} slice",
            machine_label(target_machine(target)),
        ));
        std::process::exit(1);
    }
    let bytes = fat_slice_for_target(bytes, target);
    // A GNU thin archive stores only member paths; resolve them
    // against the archive's own directory.
    let base_dir = std::path::Path::new(a_path).parent();
    let badc::IndexedArchive { members, symbols } =
        match badc::read_indexed_archive_at(&bytes, base_dir) {
            Ok(a) => a,
            Err(e) => {
                eprint_diagnostic(format!("badc: {a_path}: {e}"));
                std::process::exit(1);
            }
        };
    let mut out = Vec::with_capacity(members.len());
    let mut joined = Vec::new();
    let mut imports = Vec::new();
    // A traditional import member is read as its import, as a short one is.
    let mut taken = Vec::new();
    if target.binary_format() == badc::BinaryFormat::Pe {
        let bytes: Vec<&[u8]> = members.iter().map(|m| &m.bytes[..]).collect();
        let traditional;
        (traditional, taken) =
            badc::traditional_imports(&bytes, symbols.as_deref(), target_machine(target));
        imports.extend(traditional);
    }
    let arm64x = !target.is_x86_64() && badc::is_arm64x_archive(&bytes);
    let indexed = symbols.is_some();
    let mut symbols = symbols.unwrap_or_default().into_iter();
    for (i, m) in members.into_iter().enumerate() {
        let names = symbols.next().unwrap_or_default();
        if taken.binary_search(&i).is_ok() {
            continue;
        }
        // A member may itself be a fat object (`lipo` output
        // archived as-is).
        let member_bytes = fat_slice_for_target(m.bytes, target);
        if arm64x && !badc::is_arm64x_native_member(&member_bytes) {
            continue;
        }
        if badc::is_coff_import_member(&member_bytes) {
            match badc::parse_import_member(&member_bytes) {
                Ok(None) => {}
                Ok(Some(i)) if i.machine == target_machine(target) => imports.push(i),
                Ok(Some(i)) => {
                    eprint_diagnostic(format!(
                        "badc: error: archive `{a_path}` member `{}` imports `{}` for {}; the \
                         link targets {}",
                        m.name,
                        i.symbol,
                        machine_label(i.machine),
                        machine_label(target_machine(target))
                    ));
                    std::process::exit(1);
                }
                Err(e) => {
                    eprint_diagnostic(format!("badc: {a_path}({}): {e}", m.name));
                    std::process::exit(1);
                }
            }
            continue;
        }
        // An index entry spells a Mach-O symbol as the file does: it stands
        // for the name the reader gives the symbol, and for itself.
        let names = if badc::is_mach_o_object(&member_bytes) {
            let both = |n: String| [badc::mach_o_symbol_name(&n).into_owned(), n];
            names.into_iter().flat_map(both).collect()
        } else {
            names
        };
        let is_joined = joins(&member_bytes);
        let mut member = Member::Unread(Unread {
            archive: a_path.to_string(),
            name: m.name,
            bytes: member_bytes,
            names,
        });
        if is_joined {
            joined.extend(member.read(target));
            continue;
        }
        if !indexed {
            member.read_now(target);
        }
        out.push(member);
    }
    Archive {
        joined,
        members: out,
        imports: badc::import_libraries(&imports),
    }
}

/// An archive member the link has not read, with the names the archive's
/// symbol index lists for it.
struct Unread {
    archive: String,
    name: String,
    bytes: Vec<u8>,
    names: Vec<String>,
}

/// An archive member: unread, read, or moved into the link; an on-demand
/// source before it compiles, or one that compiles to nothing.
enum Member {
    Unread(Unread),
    Source(Box<PoolSource>),
    Read(Box<badc::NativeObject>),
    Pulled,
    Absent,
}

impl Member {
    /// Read the member if it is unread and its index lists a name `wanted`
    /// holds.
    fn read_if(&mut self, target: badc::Target, wanted: impl Fn(&str) -> bool) {
        if let Member::Unread(m) = self
            && m.names.iter().any(|n| wanted(n))
        {
            self.read_now(target);
        }
    }

    fn read_now(&mut self, target: badc::Target) {
        let Member::Unread(m) = self else {
            return;
        };
        if !badc::is_native_object(&m.bytes) {
            eprint_diagnostic(format!(
                "badc: error: archive `{}` member `{}`: {}",
                m.archive,
                m.name,
                unreadable_object_reason(&m.bytes, target)
            ));
            std::process::exit(1);
        }
        let label = format!("{}({})", m.archive, m.name);
        let mut o = parse_input_object(&m.bytes, label, target);
        if target.binary_format() == badc::BinaryFormat::Pe {
            badc::alias_crt_definitions(&mut o);
        }
        *self = Member::Read(Box::new(o));
    }

    fn object(&self) -> Option<&badc::NativeObject> {
        match self {
            Member::Read(o) => Some(o),
            _ => None,
        }
    }

    /// The member's object, read now if it was not.
    fn read(mut self, target: badc::Target) -> Option<badc::NativeObject> {
        self.read_now(target);
        match self {
            Member::Read(o) => Some(*o),
            _ => None,
        }
    }
}

/// One link input in command-line order, read.
enum Slot {
    /// Objects the link includes whole: the startup runtime, a source's,
    /// a `.o`, a `--whole-archive` archive's members.
    Fixed(Vec<badc::NativeObject>),
    /// An archive's members, each moved to `pulled` when the link needs it.
    Lazy {
        members: Vec<Member>,
        pulled: Vec<badc::NativeObject>,
    },
    /// `shared_libs[i]`.
    Shared(usize),
    /// A group opens (true) or closes.
    Group(bool),
}

impl Slot {
    /// The objects the slot holds or may pull, of the members read.
    fn objects(&self) -> impl Iterator<Item = &badc::NativeObject> {
        let (fixed, members): (&[_], &[_]) = match self {
            Slot::Fixed(objs) => (objs, &[]),
            Slot::Lazy { members, .. } => (&[], members),
            Slot::Shared(_) | Slot::Group(_) => (&[], &[]),
        };
        fixed
            .iter()
            .chain(members.iter().filter_map(Member::object))
    }
}

/// Read every archive member of `slots` whose index lists one of `names`.
fn read_members_naming(slots: &mut [Slot], names: &[&str], target: badc::Target) {
    for slot in slots.iter_mut() {
        if let Slot::Lazy { members, .. } = slot {
            read_sources(members, |n| names.contains(&n));
            for m in members.iter_mut() {
                m.read_if(target, |n| names.contains(&n));
            }
        }
    }
}

/// A PE program's entry function as link.exe chooses it: `main`, else `wmain`,
/// `WinMain`, `wWinMain`, defined by any input; `None` is `main`.
fn program_entry(slots: &mut [Slot], target: badc::Target) -> Option<&'static str> {
    if target.binary_format() != badc::BinaryFormat::Pe {
        return None;
    }
    const ENTRIES: [&str; 4] = ["main", "wmain", "WinMain", "wWinMain"];
    read_members_naming(slots, &ENTRIES, target);
    let slots = &*slots;
    let defines = |name: &str| {
        (slots.iter().flat_map(Slot::objects)).any(|o| {
            o.symbols.iter().any(|s| {
                s.name == name && s.binding != 0 && s.section == badc::NativeSymSection::Text
            })
        })
    };
    ENTRIES
        .into_iter()
        .find(|n| defines(n))
        .filter(|&n| n != "main")
}

/// A definition anywhere in the link satisfies a call to a library
/// function. A unit whose auto-included header binds such a function to
/// its library is compiled again with that binding dropped and the same
/// headers included, so the call keeps the header's declaration and
/// resolves to the link's definition.
fn rebind_auto_includes(
    cfg: &CompileCfg,
    embedded: &mut EmbeddedSources,
    slots: &mut Vec<Slot>,
    source_slots: &[usize],
    source_auto_includes: &[Vec<badc::AutoInclude>],
    sources: &[String],
    stats: &mut LinkStats,
) -> Vec<(usize, String)> {
    let bound: Vec<&str> = (source_auto_includes.iter().flatten())
        .filter(|a| a.bound)
        .map(|a| a.name.as_str())
        .collect();
    let mut recompiled = Vec::new();
    if bound.is_empty() {
        return recompiled;
    }
    // The scan folds unpulled pool members into `defined_fns`, so the
    // on-demand sources join the link here, as its last archive.
    if embedded.pool_slot.is_none() {
        embedded.push_pool(slots, stats);
    }
    read_members_naming(slots, &bound, embedded.cli.target);
    let mut defined_fns = badc::hash::HashSet::<String>::default();
    for slot in slots.iter() {
        for o in slot.objects() {
            for s in &o.symbols {
                // STB_GLOBAL STT_FUNC section-resident definitions.
                if s.binding == 1
                    && s.kind == 2
                    && !matches!(
                        s.section,
                        badc::NativeSymSection::Undef | badc::NativeSymSection::Abs
                    )
                {
                    defined_fns.insert(s.name.clone());
                }
            }
        }
    }
    for (i, autos) in source_auto_includes.iter().enumerate() {
        let link_defined: Vec<String> = (autos.iter())
            .filter(|a| a.bound && defined_fns.contains(a.name.as_str()))
            .map(|a| a.name.clone())
            .collect();
        if link_defined.is_empty() {
            continue;
        }
        if !cfg.quiet {
            for n in &link_defined {
                eprint_diagnostic(format!(
                    "info: the link defines `{n}`; rebinding the call in {} to it",
                    sources[i]
                ));
            }
        }
        let recompile = Recompile {
            auto_headers: autos.iter().map(|a| a.header.clone()).collect(),
            link_defined,
        };
        // The unit's diagnostics are its first compile's; this one reports
        // only a failure.
        let (log, res) = compile_native_tu(&sources[i], Some(&recompile), cfg);
        match res {
            Ok(mut tu) => {
                tu.obj.source = sources[i].clone();
                recompiled.push((i, tu.ssa_dump));
                slots[source_slots[i]] = Slot::Fixed(vec![tu.obj]);
            }
            Err(()) => {
                log.flush();
                std::process::exit(1)
            }
        }
    }
    recompiled
}

/// What archive selection knows as it walks the inputs: names defined so
/// far, strong references still unresolved (each keyed to the first
/// input that made it, the link map's "referenced by" file), and the
/// names a shared library earlier on the line exports.
struct Selection {
    target: badc::Target,
    defined: badc::hash::HashSet<String>,
    undefined: badc::hash::HashMap<String, String>,
    shared: badc::hash::HashSet<String>,
    /// A COFF alternate name: what a name no member defines stands for.
    alternates: badc::hash::HashMap<String, String>,
    inclusions: Vec<badc::ArchiveInclusion>,
}

impl Selection {
    fn new(target: badc::Target) -> Self {
        Selection {
            target,
            defined: Default::default(),
            undefined: Default::default(),
            shared: Default::default(),
            alternates: Default::default(),
            inclusions: Vec::new(),
        }
    }

    /// A global or weak definition satisfies references. A strong
    /// (STB_GLOBAL) undefined reference pulls a member, and in a Mach-O link
    /// a weak one does too, as under ld64: a declaration with an
    /// availability attribute makes its references weak. An import the
    /// object routes to a library is resolved at load time.
    fn account(&mut self, o: &badc::NativeObject) {
        for (name, _) in &o.import_dylib_map {
            self.shared.insert(name.clone());
        }
        // A `__try` scope table names the language handler.
        const HANDLER: &str = "__C_specific_handler";
        if !o.seh_rows.is_empty() && !self.defined.contains(HANDLER) {
            (self.undefined.entry(HANDLER.to_string())).or_insert_with(|| o.source.clone());
        }
        for (name, alt) in &o.alternate_names {
            self.alternates.insert(name.clone(), alt.clone());
        }
        for s in &o.symbols {
            if s.binding == 0 {
                continue;
            }
            if s.section != badc::NativeSymSection::Undef {
                self.defined.insert(s.name.clone());
                self.undefined.remove(&s.name);
            } else if (s.binding == 1 || self.target.binary_format() == badc::BinaryFormat::MachO)
                && !self.defined.contains(&s.name)
                && !self.shared.contains(&s.name)
                && !(self.target.binary_format() == badc::BinaryFormat::Pe
                    && badc::pe_link_supplies_tls_support(&s.name))
            {
                self.undefined
                    .entry(s.name.clone())
                    .or_insert_with(|| o.source.clone());
                // The import-address slot `__imp_X` no input defines reads
                // `X`'s, so it also asks for `X`, as under lld.
                if let Some(target) = s.name.strip_prefix("__imp_")
                    && !self.defined.contains(target)
                    && !self.shared.contains(target)
                {
                    self.undefined
                        .entry(target.to_string())
                        .or_insert_with(|| o.source.clone());
                }
            }
        }
    }

    /// Pull the members of the archives at `span` that define a name
    /// still undefined, until a pass over all of them pulls none. A
    /// member is pulled on its non-local definitions, global or weak and
    /// absolute ones included (gABI, Symbol Table), and its COFF alias
    /// weak externals, and read first when the archive's index lists a
    /// name still undefined. A name a shared library before the archive
    /// exports does not pull it: each name resolves from the first library
    /// on the line that defines it, the order GNU ld, ld64 and link.exe
    /// search libraries in.
    fn pull(&mut self, slots: &mut [Slot], span: &[usize], shared: &[badc::SharedLibrary]) {
        let at: Vec<(usize, usize)> = (span.iter())
            .filter_map(|&k| match &slots[k] {
                Slot::Lazy { members, .. } => Some((k, members.len())),
                _ => None,
            })
            .flat_map(|(k, n)| (0..n).map(move |i| (k, i)))
            .collect();
        let Ok(()) = badc::rescan_members(
            at.len(),
            &mut (self, slots),
            |(sel, slots), m| {
                Ok::<_, core::convert::Infallible>(sel.pull_member(slots, at[m], shared))
            },
            |(sel, _)| sel.take_alternates(),
        );
    }

    /// Pull member `i` of the lazy slot `k` if it defines a name still
    /// undefined that no shared library before the slot exports, reading it
    /// first when its index names one.
    fn pull_member(
        &mut self,
        slots: &mut [Slot],
        (k, i): (usize, usize),
        shared: &[badc::SharedLibrary],
    ) -> bool {
        let (before, rest) = slots.split_at_mut(k);
        let Slot::Lazy { members, pulled } = &mut rest[0] else {
            return false;
        };
        let before = &*before;
        let exported = |n: &str| {
            (before.iter()).any(|s| matches!(s, Slot::Shared(j) if shared[*j].exports.contains(n)))
        };
        let undefined = &self.undefined;
        let want = |n: &str| undefined.contains_key(n) && !exported(n);
        // A table function's definition answers its other name too.
        let pe = self.target.binary_format() == badc::BinaryFormat::Pe;
        let alias = |n: &str| pe.then(|| badc::crt_program_alias(n, |_| false)).flatten();
        let wanted = |n: &str| want(n) || alias(n).is_some_and(|a| want(&a));
        if matches!(&members[i], Member::Source(s) if s.names.iter().any(|n| wanted(n))) {
            read_sources(members, wanted);
        }
        let member = &mut members[i];
        member.read_if(self.target, wanted);
        let wanted = member.object().and_then(|o| {
            let defined = o.symbols.iter().find_map(|s| {
                (s.binding != 0 && s.section != badc::NativeSymSection::Undef && wanted(&s.name))
                    .then(|| s.name.clone())
            });
            let aliased = || o.weak_aliases.iter().find(|n| wanted(n)).cloned();
            defined.or_else(aliased)
        });
        let Some(symbol) = wanted else {
            return false;
        };
        let Member::Read(o) = core::mem::replace(member, Member::Pulled) else {
            unreachable!("a wanted member is read")
        };
        self.inclusions.push(badc::ArchiveInclusion {
            member: o.source.clone(),
            referenced_by: self.undefined.get(&symbol).cloned().unwrap_or_default(),
            symbol,
        });
        self.account(&o);
        pulled.push(*o);
        true
    }

    /// Undefined names with an alternate ask for it once the archives stall.
    fn take_alternates(&mut self) -> bool {
        let mut stalled: Vec<(String, String)> = (self.alternates.iter())
            .filter(|(name, _)| self.undefined.contains_key(*name))
            .map(|(n, a)| (n.clone(), a.clone()))
            .collect();
        stalled.sort();
        let mut progress = false;
        for (name, alt) in stalled {
            let by = self.undefined.remove(&name).unwrap_or_default();
            if !self.defined.contains(&alt) && !self.shared.contains(&alt) {
                progress |= self.undefined.insert(alt, by).is_none();
            }
        }
        progress
    }
}

/// Pull the archive members the link needs and materialize the target C
/// library over whatever stays undefined; the included objects come back
/// in link order, each archive's members at its place in pull order. An
/// ELF link resolves in command-line order: an archive answers the references
/// made before it, rescanning itself (a group, its archives together)
/// until it pulls nothing, and a shared library the names it exports
/// from its place on. Mach-O and PE links search every archive until
/// nothing changes, as ld64 and link.exe do; a shared library answers the
/// names it exports before any archive after it on the line.
fn select_archive_members(
    embedded: &mut EmbeddedSources,
    mut slots: Vec<Slot>,
    shared_libs: &mut Vec<badc::SharedLibrary>,
    target_libc: &mut Option<badc::TargetCLibrary>,
    entry_root: Option<&str>,
    stats: &mut LinkStats,
) -> (Vec<badc::NativeObject>, Vec<badc::ArchiveInclusion>) {
    let in_order = embedded.cli.target.binary_format() == badc::BinaryFormat::Elf;
    let mut sel = Selection::new(embedded.cli.target);
    // The entry is a link root: seed it as undefined so an archive member
    // that only defines the entry is pulled.
    if let Some(entry) = entry_root {
        sel.undefined
            .insert(entry.to_string(), "<command line>".to_string());
    }
    // A PE image takes the runtime's load-config structure where a library
    // defines it, as link.exe does whether or not anything names it: the
    // kernel's loader seeds a driver's stack cookie through it.
    const LOAD_CONFIG: &str = "_load_config_used";
    let image_root = String::from("<image>");
    if embedded.cli.target.binary_format() == badc::BinaryFormat::Pe {
        (sel.undefined).insert(LOAD_CONFIG.to_string(), image_root.clone());
    }
    // So is a name `-u` lists.
    for name in &embedded.cli.link.required {
        sel.undefined
            .insert(name.clone(), "<command line>".to_string());
    }
    if embedded.cli.target.binary_format() == badc::BinaryFormat::Pe {
        for (k, slot) in slots.iter_mut().enumerate() {
            if let Slot::Fixed(objs) = slot
                && embedded.pool_slot != Some(k)
            {
                objs.iter_mut().for_each(badc::alias_crt_definitions);
            }
        }
    }
    let (mut depth, mut group) = (0usize, Vec::new());
    for k in 0..slots.len() {
        match &slots[k] {
            Slot::Fixed(objs) => objs.iter().for_each(|o| sel.account(o)),
            Slot::Lazy { .. } if !in_order => {}
            Slot::Lazy { .. } if depth > 0 => group.push(k),
            Slot::Lazy { .. } => sel.pull(&mut slots, &[k], shared_libs),
            Slot::Shared(i) if in_order => {
                for name in &shared_libs[*i].exports {
                    sel.undefined.remove(name);
                    sel.shared.insert(name.clone());
                }
            }
            Slot::Shared(_) => {}
            // The bounds pair up; a script's group joins the one it is in.
            Slot::Group(true) => depth += 1,
            Slot::Group(false) => {
                depth -= 1;
                if depth == 0 {
                    sel.pull(&mut slots, &core::mem::take(&mut group), shared_libs);
                }
            }
        }
    }
    let all_lazy = |slots: &[Slot]| -> Vec<usize> {
        (0..slots.len())
            .filter(|&k| matches!(slots[k], Slot::Lazy { .. }))
            .collect()
    };
    if !in_order {
        let span = all_lazy(&slots);
        sel.pull(&mut slots, &span, shared_libs);
    }
    pull_default_libraries(embedded.cli, &mut sel, &mut slots, shared_libs);
    // An image no library gives one goes without it, unless it claims
    // Control Flow Guard: the loader reads the guard table through it, and
    // the runtime's is offered with the on-demand sources.
    if sel.undefined.get(LOAD_CONFIG) == Some(&image_root) && !embedded.cli.link.pe.guard_cf {
        sel.undefined.remove(LOAD_CONFIG);
    }
    // The inputs stalled; offer the on-demand sources once, as the last
    // archive. A name a `-l` shared library or the target's C library
    // exports resolves as a load-time import, so it does not call for
    // them -- matching a system linker, where the implicit C library
    // sits after the archives on the line.
    // An import-address slot asks for its name, which the check covers.
    // A UEFI image's language handler is its own (`__BADC_EFI__`).
    let own = |n: &str| embedded.efi && n == "__C_specific_handler";
    if embedded.pool_slot.is_none()
        && !sel.undefined.keys().all(|n| {
            n.starts_with("__imp_")
                || badc::link_resolves_symbol(n)
                || shared_libs.iter().any(|l| l.exports.contains(n))
                || (!own(n) && target_libc.as_mut().is_some_and(|l| l.admit(n)))
        })
    {
        embedded.push_pool(&mut slots, stats);
        let span = if in_order {
            vec![slots.len() - 1]
        } else {
            all_lazy(&slots)
        };
        sel.pull(&mut slots, &span, shared_libs);
        if embedded.cli.target.binary_format() == badc::BinaryFormat::Pe {
            pull_c_runtime(embedded.cli, &mut sel, &mut slots, shared_libs);
        }
    }
    let mut native_objs: Vec<badc::NativeObject> = Vec::new();
    let mut pool = 0..0;
    for (k, slot) in slots.into_iter().enumerate() {
        let start = native_objs.len();
        match slot {
            Slot::Fixed(objs) => native_objs.extend(objs),
            Slot::Lazy { pulled, .. } => native_objs.extend(pulled),
            Slot::Shared(_) | Slot::Group(_) => {}
        }
        if embedded.pool_slot == Some(k) {
            pool = start..native_objs.len();
        }
    }
    yield_pool_definitions(&mut native_objs, pool, shared_libs);
    bind_alternates(&mut native_objs, &sel, shared_libs);
    if let Some(src) = selector_stubs(&sel) {
        let stubs = embedded.object("<selector stubs>", src);
        sel.account(&stubs);
        native_objs.push(stubs);
    }
    // Whatever the selection left undefined is what the target's C
    // library has to cover for the link to resolve it as an import, and
    // on Mach-O then libSystem, which ld64 takes after the named libraries.
    // Weak references count: a system linker binds one the implicit
    // C library defines rather than resolving it to zero.
    if let Some(lib) = target_libc.as_mut() {
        for o in native_objs.iter() {
            for s in &o.symbols {
                // An import-address slot `__imp_X` reads `X`'s, which the
                // C library supplies ahead of a definition in the link.
                let slot = s.name.strip_prefix("__imp_");
                let name = slot.unwrap_or(&s.name);
                if s.binding != 0
                    && s.section == badc::NativeSymSection::Undef
                    && !sel.defined.contains(&s.name)
                    && (slot.is_some() || !sel.defined.contains(name))
                    && !badc::link_resolves_symbol(name)
                    && !lib.admit(name)
                    && !shared_libs.iter().any(|l| l.exports.contains(name))
                {
                    lib.admit_system(name);
                }
            }
        }
        // An object reading a C library data object in place has an ELF image
        // hold a copy of it, defined with the type the header declares.
        let wanted = if embedded.cli.target.binary_format() == badc::BinaryFormat::Elf {
            badc::copy_candidates(&native_objs, core::slice::from_ref(lib.library()))
        } else {
            Default::default()
        };
        if let Some(src) = lib.copy_definitions(&wanted) {
            native_objs.push(embedded.object("<copies>", src));
        }
        for l in lib.libraries().filter(|l| !l.exports.is_empty()) {
            shared_libs.push(l.clone());
        }
    }
    (native_objs, sel.inclusions)
}

/// The stubs that clang leaves to the linker for Objective-C messages, or
/// `None` if nothing refers to one. A call of `_objc_msgSend$<selector>` loads
/// the selector and goes on in `_objc_msgSend`, as in the small stubs of ld64.
/// The runtime binds the references in `__objc_selrefs` to its selectors.
fn selector_stubs(sel: &Selection) -> Option<String> {
    if sel.target.binary_format() != badc::BinaryFormat::MachO {
        return None;
    }
    let is_selector = |s: &&str| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_:$".contains(&b))
    };
    let selectors: std::collections::BTreeSet<&str> = (sel.undefined.keys())
        .filter_map(|name| name.strip_prefix("objc_msgSend$"))
        .filter(is_selector)
        .collect();
    if selectors.is_empty() {
        return None;
    }
    let (mut names, mut refs, mut stubs) = (String::new(), String::new(), String::new());
    for (i, selector) in selectors.iter().enumerate() {
        names += &format!("l_name_{i}: .asciz \"{selector}\"\n");
        refs += &format!("l_ref_{i}: .quad l_name_{i}\n");
        let symbol = format!("\"_objc_msgSend${selector}\"");
        stubs += &format!(".globl {symbol}\n.private_extern {symbol}\n{symbol}:\n");
        stubs += &format!("adrp x1, l_ref_{i}@PAGE\nldr x1, [x1, l_ref_{i}@PAGEOFF]\n");
        stubs += "b _objc_msgSend\n";
    }
    let text = format!(
        ".section __TEXT,__objc_methname,cstring_literals\n{names}\
         .section __DATA,__objc_selrefs,regular,no_dead_strip\n.p2align 3\n{refs}\
         .section __TEXT,__objc_stubs,regular,pure_instructions\n.p2align 2\n{stubs}"
    );
    Some(format!("__asm__({text:?});\n"))
}

/// A reference to a name nothing defines or exports binds to its COFF
/// alternate (a weak external's default or a `/alternatename:`), followed
/// transitively, when the alternate is defined or a shared library exports
/// it, as link.exe resolves one; `__imp_X` stands for an export `X`.
fn bind_alternates(
    objs: &mut [badc::NativeObject],
    sel: &Selection,
    shared_libs: &[badc::SharedLibrary],
) {
    if sel.alternates.is_empty() {
        return;
    }
    let exported = |n: &str| shared_libs.iter().any(|l| l.exports.contains(n));
    let resolved = |n: &str| {
        sel.defined.contains(n) || exported(n) || n.strip_prefix("__imp_").is_some_and(exported)
    };
    let mut bound: badc::hash::HashMap<&str, &str> = badc::hash::HashMap::default();
    for name in sel.alternates.keys().filter(|n| !resolved(n)) {
        let mut alt = name.as_str();
        for _ in 0..sel.alternates.len() {
            match sel.alternates.get(alt) {
                Some(next) if !resolved(alt) => alt = next,
                _ => break,
            }
        }
        if resolved(alt) {
            bound.insert(name, alt);
        }
    }
    for o in objs.iter_mut() {
        for s in &mut o.symbols {
            if s.section == badc::NativeSymSection::Undef
                && let Some(alt) = bound.get(s.name.as_str())
            {
                s.name = alt.to_string();
            }
        }
        for n in &mut o.extern_data_names {
            if let Some(alt) = bound.get(n.as_str()) {
                *n = alt.to_string();
            }
        }
    }
}

/// A pulled on-demand source's definition of a name the program defines is
/// weak, as a C library archive's one-function member would stay unpulled.
/// One of a name a library on the line exports, which the source was not
/// pulled for, yields the name to the library: the definition and the
/// sources' references to it take an internal name (GCC's `.localalias`), as
/// a C library's internal calls bypass interposition. An interposer
/// ([`badc::CRT_INTERPOSERS`]) stays the program's whatever the line names.
fn yield_pool_definitions(
    objs: &mut [badc::NativeObject],
    pool: core::ops::Range<usize>,
    shared: &[badc::SharedLibrary],
) {
    let defines =
        |s: &badc::NativeSymbol| s.binding != 0 && s.section != badc::NativeSymSection::Undef;
    let program: badc::hash::HashSet<String> = (objs[..pool.start].iter())
        .chain(&objs[pool.end..])
        .flat_map(|o| {
            o.symbols
                .iter()
                .filter(|s| defines(s))
                .map(|s| s.name.clone())
        })
        .collect();
    let exported = |n: &str| shared.iter().any(|l| l.exports.contains(n));
    let mut yielded = badc::hash::HashSet::<String>::default();
    for s in objs[pool.clone()]
        .iter_mut()
        .flat_map(|o| o.symbols.iter_mut())
    {
        if s.binding == 1 && defines(s) && program.contains(&s.name) {
            s.binding = 2;
        } else if defines(s)
            && !program.contains(&s.name)
            && exported(&s.name)
            && !badc::CRT_INTERPOSERS.contains(&s.name.as_str())
        {
            yielded.insert(s.name.clone());
        }
    }
    for o in &mut objs[pool] {
        let names = (o.symbols.iter_mut().map(|s| &mut s.name)).chain(&mut o.extern_data_names);
        for n in names.filter(|n| yielded.contains(n.as_str())) {
            n.push_str(".localalias");
        }
    }
}

fn default_library_dirs(cli: &Cli) -> Vec<String> {
    let mut dirs: Vec<String> = vec![String::new()];
    dirs.extend(cli.link.library_paths.iter().cloned());
    if let Some(root) = &cli.sysroot {
        dirs.extend(super::paths::sysroot_library_paths(cli.target, root));
    }
    dirs.extend(super::paths::pe_lib_env_paths(cli.target));
    dirs
}

/// The default libraries that the included units name.
fn asked_for(slots: &[Slot]) -> impl Iterator<Item = String> {
    let units = slots.iter().flat_map(|slot| match slot {
        Slot::Fixed(objs) => &objs[..],
        Slot::Lazy { pulled, .. } => pulled,
        Slot::Shared(_) | Slot::Group(_) => &[],
    });
    units.flat_map(|o| o.default_libs.iter().cloned())
}

/// The units' default libraries -- COFF `/DEFAULTLIB:`, ELF `.deplibs`, which
/// C's `#pragma comment(lib)`, C3's `@link` and Modula-2's `<* LINK *>` write
/// -- added after the inputs, as link.exe and lld add them, in the working
/// directory, on `-L` and on PE's `LIB`. On PE a name is `<name>[.lib]` or
/// `lib<name>.a`, else a system DLL badc describes; elsewhere it is found as
/// `-l<name>` is, and a part of the target's C library needs nothing. The C
/// runtime's are left to badc's, and a name found nowhere is passed over.
fn pull_default_libraries(
    cli: &Cli,
    sel: &mut Selection,
    slots: &mut Vec<Slot>,
    shared_libs: &mut Vec<badc::SharedLibrary>,
) {
    let fmt = cli.target.binary_format();
    let dirs = default_library_dirs(cli);
    let mut searched = badc::hash::HashSet::<String>::default();
    loop {
        let named: Vec<String> = asked_for(slots)
            .filter(|n| searched.insert(n.to_ascii_lowercase()) && !is_c_runtime_library(n))
            .collect();
        let first = slots.len();
        for name in named {
            let found = if fmt == badc::BinaryFormat::Pe {
                let file = if std::path::Path::new(&name).extension().is_some() {
                    vec![name.clone()]
                } else {
                    vec![format!("{name}.lib"), format!("lib{name}.a")]
                };
                super::inputs::find_pe_file(&dirs, &file)
            } else if badc::c_library_part(&name, cli.target) {
                continue;
            } else {
                find_library(&name, &dirs, cli.target)
            };
            let shared = match &found {
                Some(path) => std::fs::read(path)
                    .ok()
                    .and_then(|b| read_shared_library(path, &b, cli.target).ok().flatten()),
                None => super::inputs::find_windows_system_dll(&name, cli.target),
            };
            if let Some(lib) = shared {
                if fmt == badc::BinaryFormat::Elf {
                    for n in &lib.exports {
                        sel.undefined.remove(n);
                        sel.shared.insert(n.clone());
                    }
                }
                shared_libs.push(lib);
                slots.push(Slot::Shared(shared_libs.len() - 1));
                continue;
            }
            let Some(path) = found else { continue };
            let archive = read_archive(&path, cli.target, |_| false);
            for lib in archive.imports {
                shared_libs.push(lib);
                slots.push(Slot::Shared(shared_libs.len() - 1));
            }
            slots.push(Slot::Lazy {
                members: archive.members,
                pulled: Vec::new(),
            });
        }
        if slots.len() == first {
            return;
        }
        // An ELF link takes the added archives in order after the inputs;
        // the others search every archive.
        let from = if fmt == badc::BinaryFormat::Elf {
            first
        } else {
            0
        };
        let span: Vec<usize> = (from..slots.len())
            .filter(|&k| matches!(slots[k], Slot::Lazy { .. }))
            .collect();
        sel.pull(slots, &span, shared_libs);
    }
}

/// Adds what a PE link still lacks from the library of the C runtime that a unit asks for,
/// `libcmt` or `msvcrt`: the support of C++ that no DLL exports, such as the `operator delete`
/// that takes a size, and the guards of local statics. The DLLs of the C library come first,
/// and the startup is badc's, so the library is not searched as the others are.
fn pull_c_runtime(
    cli: &Cli,
    sel: &mut Selection,
    slots: &mut Vec<Slot>,
    libs: &[badc::SharedLibrary],
) {
    let dirs = default_library_dirs(cli);
    let is_startup = |name: &String| {
        let name = name.to_ascii_lowercase();
        let stem = name.strip_suffix(".lib").unwrap_or(&name);
        matches!(stem, "libcmt" | "libcmtd" | "msvcrt" | "msvcrtd")
    };
    let Some(name) = asked_for(slots).find(is_startup) else {
        return;
    };
    let file = std::path::Path::new(&name).with_extension("lib");
    let file = file.to_string_lossy().into_owned();
    let Some(path) = super::inputs::find_pe_file(&dirs, &[file]) else {
        return;
    };
    let dll = |name| super::inputs::find_windows_system_dll(name, cli.target);
    let dlls = ["msvcrt", "ucrtbase", "kernel32"]
        .into_iter()
        .filter_map(dll);
    let known: Vec<badc::SharedLibrary> = libs.iter().cloned().chain(dlls).collect();
    let mut added: Vec<Slot> = (0..known.len()).map(Slot::Shared).collect();
    let archive = read_archive(&path, cli.target, |_| false);
    added.push(Slot::Lazy {
        members: archive.members,
        pulled: Vec::new(),
    });
    sel.pull(&mut added, &[known.len()], &known);
    slots.extend(added.pop());
}

/// The MSVC C runtime's libraries, static and DLL, release and debug.
/// Whether the archive at `path` is the static VC runtime, `libvcruntime`
/// (`libvcruntimed` for debug), whose initialization the startup runs.
fn is_static_vc_runtime(path: &str) -> bool {
    let stem = std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str());
    stem.is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "libvcruntime" | "libvcruntimed"
        )
    })
}

fn is_c_runtime_library(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let stem = name.strip_suffix(".lib").unwrap_or(&name);
    let stem = stem.strip_suffix('d').unwrap_or(stem);
    matches!(
        stem,
        "libcmt"
            | "msvcrt"
            | "msvcmrt"
            | "msvcurt"
            | "libvcruntime"
            | "vcruntime"
            | "libucrt"
            | "ucrt"
            | "oldnames"
    )
}

/// What the image writer needs once member selection is done.
struct ImageInputs<'a> {
    objs: &'a [badc::NativeObject],
    shared_libs: &'a [badc::SharedLibrary],
    inclusions: &'a [badc::ArchiveInclusion],
    entry: Option<&'a str>,
    subsystem: Option<badc::Subsystem>,
    /// Names the default output path when `-o` is absent.
    first_source: &'a str,
    /// Compiled resource files for a PE image's `.rsrc`.
    resources: &'a [Vec<u8>],
    /// A module-definition file's `LIBRARY` name, which the export
    /// directory takes over the output's.
    library: Option<&'a str>,
}

/// A freestanding Linux image runs without the dynamic loader unless it
/// binds a shared-library symbol; report what it binds, since the image
/// then needs the loader the program was built to do without.
fn warn_freestanding_imports(cli: &Cli, merged: &badc::MergedNative) {
    if !cli.freestanding
        || cli.mode == Mode::SharedLibrary
        || merged.imports.is_empty()
        || !matches!(
            cli.target,
            badc::Target::ElfAarch64(_) | badc::Target::ElfX64(_)
        )
    {
        return;
    }
    let mut by_library: Vec<(String, Vec<String>)> = Vec::new();
    for name in &merged.imports {
        let library = merged
            .import_dylib_map
            .get(name)
            .and_then(|&i| merged.dylibs.get(i as usize))
            .map_or_else(|| "a shared library".to_string(), |lib| format!("`{lib}`"));
        match by_library.iter_mut().find(|(l, _)| *l == library) {
            Some((_, names)) => names.push(format!("`{name}`")),
            None => by_library.push((library, vec![format!("`{name}`")])),
        }
    }
    let warnings = by_library.into_iter().map(|(library, names)| {
        let verb = if names.len() == 1 { "binds" } else { "bind" };
        let message = format!(
            "--freestanding: {} {verb} to {library}, so the image runs through the dynamic loader",
            names.join(", ")
        );
        (badc::diag::Code::FREESTANDING_IMPORT, message)
    });
    emit_link_warnings(cli, warnings);
}

/// `--out-implib`: the import library of the DLL just written, read back
/// from its export directory; `data` names the exports it imports as data,
/// and `forms` those it leaves out (`PRIVATE`) or imports by ordinal
/// (`NONAME`).
fn write_import_library(
    path: &std::path::Path,
    dll: &[u8],
    data: &[&str],
    forms: &[badc::ExportForm],
    cli: &Cli,
) {
    if cli.mode != Mode::SharedLibrary || !badc::is_pe_dll(dll) {
        eprint_diagnostic("badc: error: --out-implib applies to a PE shared library");
        std::process::exit(1);
    }
    let mut lib = badc::parse_pe_dll(dll).unwrap_or_else(|e| {
        eprint_diagnostic(format!("badc: {e}"));
        std::process::exit(1);
    });
    lib.data_exports.extend(data.iter().map(|n| n.to_string()));
    for f in forms {
        if f.private {
            lib.exports.remove(&f.name);
        } else if let Some(ordinal) = f.ordinal.filter(|_| f.noname) {
            lib.exports.insert(f.name.clone());
            lib.export_ordinals.insert(f.name.clone(), ordinal);
        }
    }
    write_output(
        path,
        &badc::write_import_library(&lib),
        cli.target,
        cli.quiet,
        false,
    );
}

/// Write `dsym` as the bundle `<out>.dSYM` beside `out`, with the property
/// list `dsymutil` gives one, where debuggers look for it.
fn write_dsym(out: &std::path::Path, dsym: &[u8], cli: &Cli) {
    let name = out.file_name().unwrap_or_default();
    let mut bundle = out.as_os_str().to_owned();
    bundle.push(".dSYM");
    let contents = std::path::PathBuf::from(bundle).join("Contents");
    let dwarf = contents.join("Resources").join("DWARF");
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple Computer//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\t<dict>\n\
         \t\t<key>CFBundleDevelopmentRegion</key>\n\t\t<string>English</string>\n\
         \t\t<key>CFBundleIdentifier</key>\n\t\t<string>com.apple.xcode.dsym.{}</string>\n\
         \t\t<key>CFBundleInfoDictionaryVersion</key>\n\t\t<string>6.0</string>\n\
         \t\t<key>CFBundlePackageType</key>\n\t\t<string>dSYM</string>\n\
         \t\t<key>CFBundleSignature</key>\n\t\t<string>????</string>\n\
         \t\t<key>CFBundleShortVersionString</key>\n\t\t<string>1.0</string>\n\
         \t\t<key>CFBundleVersion</key>\n\t\t<string>1</string>\n\
         \t</dict>\n</plist>\n",
        name.to_string_lossy()
    );
    let made = std::fs::create_dir_all(&dwarf)
        .and_then(|()| std::fs::write(contents.join("Info.plist"), plist));
    if let Err(e) = made {
        eprint_diagnostic(format!(
            "badc: error: failed to write {}: {e}",
            contents.display()
        ));
        std::process::exit(1);
    }
    write_output(&dwarf.join(name), dsym, cli.target, cli.quiet, false);
}

/// Report link warnings at the levels the command line set; under
/// `--fatal-warnings` or `-Werror` one fails the link.
fn emit_link_warnings(cli: &Cli, warnings: impl IntoIterator<Item = (badc::diag::Code, String)>) {
    let mut config = cli.front.diag.clone();
    if cli.link.fatal_warnings {
        config.warnings_as_errors(true);
    }
    let mut sink = badc::diag::Sink::new(config, Default::default());
    for (code, message) in warnings {
        sink.emit(code, None, message);
    }
    let tty = color_diagnostics();
    for d in sink.diagnostics() {
        eprintln!("{}", rendered(d, tty));
    }
    if sink.has_errors() {
        eprint_diagnostic("badc: error: warnings treated as errors");
        std::process::exit(1);
    }
}

/// Merge the selected objects, lower the PLT, and write the image.
fn emit_image(cli: &Cli, image: ImageInputs, stats: &mut LinkStats) {
    // TODO(#2824): a Mach-O and a PE link keep the sections that
    // `cli.gc_sections()` asks to drop.
    // A shared library may reference symbols the host executable
    // supplies at load time, as the format's linker allows it.
    let opts = badc::LinkOptions {
        allow_undefined: cli.allows_undefined(),
        shared: cli.mode == Mode::SharedLibrary,
        preemption: cli.preemption(),
        export_all: cli.link.export_all || cli.exports_definitions(),
        export_data: cli.link.export_data || cli.exports_definitions(),
        format: cli.target.binary_format(),
        delay_load: cli.link.delay_load.clone(),
        guard_cf: cli.link.pe.guard_cf,
        dead_strip_dylibs: cli.link.dead_strip_dylibs,
        rpath: cli.link.rpath.clone(),
        gc_roots: cli.gc_sections().then(|| {
            let entry = image.entry.unwrap_or("main");
            let named = cli.link.required.iter().map(String::as_str);
            named
                .chain([entry, "__c5_exit"])
                .map(String::from)
                .collect()
        }),
    };
    let mut merged = match badc::link_native_objects_with(image.objs, image.shared_libs, &opts) {
        Ok(m) => m,
        Err(e) => {
            eprint_error("badc: ", &e);
            std::process::exit(1);
        }
    };
    stats.mark("merge");
    emit_link_warnings(cli, core::mem::take(&mut merged.warnings));
    if cli.link.undefined == Some(super::args::Undefined::Warning) {
        let looked_up = merged.flat_imports.iter().map(|name| {
            let text = format!("undefined reference to `{name}`, looked up at load time");
            (badc::diag::Code::UNDEFINED_LOOKUP, text)
        });
        emit_link_warnings(cli, looked_up);
    }
    let (exec_stack, stack_warning) = badc::resolve_exec_stack(
        cli.link.z.exec_stack(),
        merged.exec_stack_input.as_deref(),
        cli.link.warn_execstack,
    );
    emit_link_warnings(
        cli,
        stack_warning.map(|w| (badc::diag::Code::EXEC_STACK, w)),
    );
    let placed = cli.mode != Mode::SharedLibrary && cli.exec_form().placed();
    let plt = match badc::emit_plt_for(&mut merged, cli.target, placed) {
        Ok(p) => p,
        Err(e) => {
            eprint_diagnostic(format!("badc: {e}"));
            std::process::exit(1);
        }
    };
    stats.mark("plt");
    let entry_name = image.entry.unwrap_or("main");
    let native_output_kind = if cli.mode == Mode::SharedLibrary {
        OutputKind::SharedLibrary
    } else {
        OutputKind::Executable
    };
    // A shared library records its own name so a consumer that links
    // against it by name (PE export-directory Name, Mach-O
    // LC_ID_DYLIB install name) references the file it loads at
    // runtime. Use the `-o` basename, or the default output name when
    // `-o` is absent.
    let shared_default_path;
    let shared_lib_name: Option<&str> = if native_output_kind == OutputKind::SharedLibrary {
        let path: &std::path::Path = match cli.output_path.as_deref() {
            Some(o) => o,
            None => {
                shared_default_path = default_output_path(image.first_source, cli.target, cli.mode);
                &shared_default_path
            }
        };
        image.library.or(path.file_name().and_then(|n| n.to_str()))
    } else {
        None
    };
    let default_path;
    let out: &std::path::Path = match cli.output_path.as_deref() {
        Some(o) => o,
        None => {
            default_path = default_output_path(image.first_source, cli.target, cli.mode);
            &default_path
        }
    };
    let image_options = cli.image_options(exec_stack);
    // A PE image linked with -g names the program database beside it by
    // its absolute path, as its debug directory records it.
    let pdb_path = (cli.target.binary_format() == badc::BinaryFormat::Pe
        && cli.codegen.emit_debug_info
        && !image_options.strip_debug)
        .then(|| out.with_extension("pdb"));
    let pdb_name = (pdb_path.as_deref())
        .map(|p| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()))
        .map(|p| p.to_string_lossy().into_owned());
    let write_result = badc::write_native_image_and_pdb(
        &mut merged,
        &plt,
        entry_name,
        image.subsystem,
        native_output_kind,
        cli.target,
        shared_lib_name,
        &image_options,
        pdb_name.as_deref(),
        image.resources,
    );

    let linked = match write_result {
        Ok(b) => b,
        Err(e) => {
            eprint_diagnostic(format!("badc: {e}"));
            std::process::exit(1);
        }
    };
    // After the write, which refuses what a freestanding image cannot bind.
    warn_freestanding_imports(cli, &merged);
    let bytes = &linked.image;
    stats.mark("image");
    write_output(out, bytes, cli.target, cli.quiet, true);
    if let Some(path) = &cli.link.out_implib {
        // A forwarder's slot does not say what it forwards; `,DATA` does.
        let data: Vec<&str> = (merged.export_aliases.iter())
            .filter(|a| a.data)
            .map(|a| a.name.as_str())
            .collect();
        write_import_library(path, bytes, &data, &merged.export_forms, cli);
    }
    if let (Some(path), Some(pdb)) = (&pdb_path, &linked.pdb) {
        write_output(path, pdb, cli.target, cli.quiet, false);
    }
    if let Some(dsym) = &linked.dsym {
        write_dsym(out, dsym, cli);
    }
    post_write_native(out, cli.target, &cli.front.diag, cli.quiet);
    if cli.link.map_path.is_some() || cli.link.print_map {
        let out_name = out.file_name().and_then(|n| n.to_str()).unwrap_or("a.out");
        let map = match badc::render_link_map(&merged, &linked, image.inclusions, out_name) {
            Ok(m) => m,
            Err(e) => {
                eprint_diagnostic(format!("badc: {e}"));
                std::process::exit(1);
            }
        };
        if let Some(p) = &cli.link.map_path
            && let Err(e) = std::fs::write(p, &map)
        {
            eprint_diagnostic(format!(
                "badc: error: cannot write map file `{}`: {e}",
                p.display()
            ));
            std::process::exit(1);
        }
        if cli.link.print_map {
            out!("{map}");
        }
    }
    stats.mark("write");
    stats.report(image.objs.len());
}

fn read_wasm_object_file(path: &str) -> badc::WasmObject {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprint_diagnostic(format!("badc: error: cannot read `{path}`: {e}"));
            std::process::exit(1);
        }
    };
    if !badc::is_wasm_object(&bytes) {
        let why = if badc::is_wasm_binary(&bytes) {
            String::from("is a linked WebAssembly module, not a relocatable `linking` v2 object")
        } else if let Some(fmt) = badc::detect_binary_format(&bytes) {
            format!(
                "is a {} binary; WebAssembly links require `linking` v2 `.o` objects",
                fmt.name()
            )
        } else {
            String::from("is not a relocatable WebAssembly `linking` v2 object")
        };
        eprint_diagnostic(format!("badc: error: `{path}` {why}"));
        std::process::exit(1);
    }
    match badc::parse_wasm_object(&bytes, path) {
        Ok(o) => o,
        Err(e) => {
            eprint_error(&format!("badc: {path}: "), &e);
            std::process::exit(1);
        }
    }
}

fn read_wasm_archive_file(path: String, whole: bool) -> badc::WasmLinkItem {
    let blob = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            eprint_diagnostic(format!("badc: error: cannot read `{path}`: {e}"));
            std::process::exit(1);
        }
    };
    let base_dir = std::path::Path::new(&path).parent();
    let indexed = match badc::read_indexed_archive_at(&blob, base_dir) {
        Ok(a) => a,
        Err(e) => {
            eprint_error(&format!("badc: {path}: "), &e);
            std::process::exit(1);
        }
    };
    let mut members = Vec::with_capacity(indexed.members.len());
    for (mi, m) in indexed.members.into_iter().enumerate() {
        let syms = match indexed.symbols.as_ref().and_then(|v| v.get(mi)) {
            Some(s) => s.clone(),
            None if badc::is_wasm_object(&m.bytes) => {
                badc::wasm_archive_symbols(&m.bytes).unwrap_or_default()
            }
            None => Vec::new(),
        };
        members.push(badc::WasmArchiveMember {
            name: m.name,
            symbols: syms,
            bytes: m.bytes,
        });
    }
    badc::WasmLinkItem::Archive {
        path,
        members,
        whole,
    }
}

fn find_wasi_sysroot_files(cli: &Cli) -> (Option<String>, Option<String>) {
    let Some(root) = cli.sysroot.as_deref() else {
        return (None, None);
    };
    let dirs = super::paths::sysroot_library_paths(cli.target, root);
    let mut crt1 = None;
    let mut libc = None;
    for dir in &dirs {
        let d = std::path::Path::new(dir);
        if crt1.is_none() {
            for cand in ["crt1.o", "crt1-command.o"] {
                let p = d.join(cand);
                if p.is_file() {
                    crt1 = Some(p.to_string_lossy().into_owned());
                    break;
                }
            }
        }
        if libc.is_none() {
            let p = d.join("libc.a");
            if p.is_file() {
                libc = Some(p.to_string_lossy().into_owned());
            }
        }
    }
    (crt1, libc)
}

fn compile_wasi_runtime(
    cli: &Cli,
    entry_override: Option<&str>,
    reloc_opts: &badc::NativeOptions,
) -> badc::WasmObject {
    let runtime_dir = cli.badc_home.as_ref().map(|h| h.join("lib"));
    let (name, body) = badc::embedded_runtime()[0];
    let label = badc::embedded_source_label("runtime", name, cli.target);
    let installed = runtime_dir.as_ref().map(|d| d.join(name));
    let src = match &installed {
        Some(p) if p.is_file() => match std::fs::read_to_string(p) {
            Ok(s) => s,
            Err(e) => {
                eprint_diagnostic(format!(
                    "badc: error: cannot read installed runtime {}: {e}",
                    p.display()
                ));
                std::process::exit(1);
            }
        },
        _ => body.to_string(),
    };
    let defines = vec![
        ("__BADC_C5_START__".to_string(), "1".to_string()),
        (
            "__BADC_ENTRY__".to_string(),
            entry_override.unwrap_or("main").to_string(),
        ),
    ];
    let copts = embedded_compile_options(cli, &label)
        .with_defines(defines)
        .with_no_entry_point(true);
    let program = Compiler::with_options(src, cli.target, copts)
        .compile()
        .unwrap_or_else(|e| {
            eprint_error("", &e);
            std::process::exit(1);
        });
    let opts = reloc_opts.clone().for_embedded_sources();
    let emitted =
        badc::emit_native_reporting(program, cli.target, opts, None).unwrap_or_else(|e| {
            eprint_error("", &e);
            std::process::exit(1);
        });
    if !emitted.ssa_dump.is_empty() {
        eprint!("{}", emitted.ssa_dump);
    }
    badc::parse_wasm_object(&emitted.image, &label).unwrap_or_else(|e| {
        eprint_error(&format!("badc: {label}: "), &e);
        std::process::exit(1);
    })
}

/// Refuse `--jit` on WebAssembly targets and `--interp` on 32-bit targets for
/// non-C frontends.
#[cfg(any(
    feature = "modula2",
    feature = "c3",
    feature = "zig",
    feature = "fortran",
    feature = "rust"
))]
pub(crate) fn refuse_in_process_wasm_target(cli: &Cli) {
    if cli.mode == Mode::Jit && cli.target.is_wasm() {
        eprint_diagnostic("badc: error: --jit is not supported for WebAssembly targets");
        std::process::exit(1);
    }
    if cli.mode == Mode::Interp && cli.target.is_ilp32() {
        eprint_diagnostic(format!(
            "badc: error: --interp is not supported for 32-bit target {}",
            cli.target.id_str()
        ));
        std::process::exit(1);
    }
}

/// WebAssembly static link path (`--target=wasm32*` / `--target=wasm64*`):
/// compiles `.c` sources to relocatable `linking` v2 `.o` objects in memory,
/// reads `.o` and `.a` inputs in command-line order, runs `badc::link_wasm_items`,
/// and writes the resulting `.wasm` module without setting the executable bit.
pub(super) fn link_wasm_image(
    cli: &Cli,
    sources: Vec<String>,
    ordered: Vec<LinkInput>,
    prebuilt: Vec<badc::WasmObject>,
    default_first_source: Option<&str>,
    stdin: &StdinSource,
) {
    let reloc_opts = cli
        .codegen
        .relocatable_options(cli.front.optimize, false, &cli.front.diag);
    let stdin_src = stdin.for_sources(&sources);
    let mut cfg = CompileCfg::new(cli, reloc_opts.clone(), &sources, stdin_src.as_deref());
    // `--export-all` is applied by `link_wasm_items` respecting `VISIBILITY_HIDDEN`.
    cfg.export_all = false;
    let workers = worker_count(cli.jobs, sources.len());
    let tus = compile_units(&sources, workers, |_, src| compile_wasm_tu(src, &cfg));

    let mut entry_override: Option<String> = cli.link.entry.clone();
    let mut source_objs: Vec<Option<badc::WasmObject>> = Vec::with_capacity(tus.len());
    for tu in tus {
        if entry_override.is_none() {
            entry_override = tu.entry;
        }
        if !tu.ssa_dump.is_empty() {
            eprint!("{}", tu.ssa_dump);
        }
        source_objs.push(Some(tu.obj));
    }

    let mut first_input: Option<String> = default_first_source
        .map(str::to_string)
        .or_else(|| sources.first().cloned());

    let no_entry = cli.link.no_entry || cli.mode == Mode::SharedLibrary;
    let hosted_wasi = cli.target.is_wasi() && !cli.freestanding;
    let (sysroot_crt1, sysroot_libc) = if hosted_wasi {
        find_wasi_sysroot_files(cli)
    } else {
        (None, None)
    };
    let use_wasi_start = hosted_wasi && !no_entry;

    let mut items: Vec<badc::WasmLinkItem> = Vec::with_capacity(ordered.len() + prebuilt.len() + 2);
    if use_wasi_start {
        if let Some(ref crt1_path) = sysroot_crt1 {
            items.push(badc::WasmLinkItem::Object(Box::new(read_wasm_object_file(
                crt1_path,
            ))));
        } else {
            items.push(badc::WasmLinkItem::Object(Box::new(compile_wasi_runtime(
                cli,
                entry_override.as_deref(),
                &reloc_opts,
            ))));
        }
    }
    for obj in prebuilt {
        items.push(badc::WasmLinkItem::Object(Box::new(obj)));
    }

    for input in ordered {
        match input {
            LinkInput::Source(i) => {
                if let Some(obj) = source_objs[i].take() {
                    items.push(badc::WasmLinkItem::Object(Box::new(obj)));
                }
            }
            LinkInput::Object(path) => {
                if first_input.is_none() {
                    first_input = Some(path.clone());
                }
                items.push(badc::WasmLinkItem::Object(Box::new(read_wasm_object_file(
                    &path,
                ))));
            }
            LinkInput::Archive { path, whole } => {
                if first_input.is_none() {
                    first_input = Some(path.clone());
                }
                items.push(read_wasm_archive_file(path, whole));
            }
            LinkInput::Group(open) => items.push(badc::WasmLinkItem::Group(open)),
            LinkInput::Shared(_) => {
                eprint_diagnostic(
                    "badc: error: WebAssembly static linking does not accept native shared libraries",
                );
                std::process::exit(1);
            }
        }
    }

    if let Some(ref libc_path) = sysroot_libc {
        items.push(read_wasm_archive_file(libc_path.clone(), false));
    }

    let program_entry = entry_override.clone().unwrap_or_else(|| "main".to_string());
    let link_entry = if use_wasi_start {
        Some(String::from("_start"))
    } else {
        entry_override
    };

    let mut link_opts = badc::WasmLinkOptions {
        target: cli.target,
        gc_sections: cli.gc_sections(),
        entry: link_entry,
        no_entry,
        exports: cli.link.wasm_exports.clone(),
        export_all: cli.link.export_all,
        import_memory: cli.link.import_memory,
        initial_memory: cli.link.initial_memory,
        max_memory: cli.link.max_memory,
        allow_undefined: cli.link.allow_undefined,
        pull_compiler_rt: true,
        pull_wasi_libc: hosted_wasi && sysroot_libc.is_none(),
        strip_debug: cli.link.strip_debug,
        required: cli.link.required.clone(),
        shared_memory: cli.codegen.wasm_atomics,
        program_entry,
        ..badc::WasmLinkOptions::default()
    };
    if let Some(sz) = cli.link.stack_size {
        link_opts.stack_size = sz;
    } else if let Some(sz) = cli.link.z.stack_size() {
        link_opts.stack_size = u32::try_from(sz).unwrap_or_else(|_| {
            eprintln!("badc: error: -z stack-size={sz} exceeds a 32-bit byte size");
            std::process::exit(1);
        });
    }

    // The bundled WASI library uses optimized objects even for a user's
    // -O0 build, just as the source pool does.
    let linked = if link_opts.pull_wasi_libc
        && let Some(set) = super::runtime_sets::runtime_set(cli.target, true)
    {
        set.link_wasm_items(items, &link_opts)
    } else {
        badc::link_wasm_items(items, &link_opts)
    };
    let linked = match linked {
        Ok(linked) => linked,
        Err(e) => {
            eprint_error("badc: ", &e);
            std::process::exit(1);
        }
    };
    emit_link_warnings(cli, linked.warnings);

    let out_path = cli.output_path.clone().unwrap_or_else(|| {
        let base = first_input.as_deref().unwrap_or("a");
        default_output_path(base, cli.target, cli.mode)
    });
    write_output(&out_path, &linked.module, cli.target, cli.quiet, false);
}
