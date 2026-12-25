use std::path::PathBuf;

use super::args::{Cli, Parsed, parse_args};
use super::deps::DepKind;
use super::diag::eprint_diagnostic;
use super::dump::{dump_bundled_headers, dump_native_link, print_predefined_symbols};
use super::inputs::{Inputs, StdinSource};
use super::native_link::link_image;
use super::objects::{
    build_archive, check_syntax, compile_objects, dump_enumerators, dump_prototypes, dump_records,
};
use super::options::Mode;
use super::paths::{
    compiler_include_dir, declared_home, declared_sysroot, install_dir, install_embedded,
    print_file_name, sdk_version, sysroot_include_paths,
};
use super::preprocess::{dump_dependencies, preprocess};
use super::script_link::run_script_link;
use super::vm::run_in_process;

pub(crate) fn run() {
    let raw = super::rsp::expand(std::env::args().collect()).unwrap_or_else(|e| {
        eprintln!("badc: error: {e}");
        std::process::exit(1)
    });
    super::compile::set_thread_budget(None);
    if let Ok(flags) = std::env::var("MAKEFLAGS") {
        badc::use_jobserver(&flags);
    }

    // Linker-driver dispatch: invoked as `ld` (argv[0]) or with a
    // leading `--ld`, the remaining arguments follow GNU ld's
    // surface so a build system can set `LD=badc --ld` or symlink
    // `ld` to badc.
    if badc::is_ld_invocation(
        raw.first().map(String::as_str).unwrap_or(""),
        raw.get(1).map(String::as_str),
    ) {
        let skip = if raw.get(1).map(String::as_str) == Some("--ld") {
            2
        } else {
            1
        };
        std::process::exit(badc::run_ld(&raw[skip..]));
    }

    // Archiver dispatch: as `ar` / `ranlib` (argv[0]) or `--ar <key>`.
    let arg = |k: usize| raw.get(k).map(String::as_str);
    if let Some(ranlib) = super::ar::persona(arg(0).unwrap_or(""), arg(1), arg(2)) {
        let skip = if arg(1) == Some("--ar") { 2 } else { 1 };
        std::process::exit(super::ar::run(ranlib, &raw[skip..]));
    }

    // Hare frontend dispatch: as `harec` (argv[0]), `--hare`, or direct `.ha` inputs.
    #[cfg(feature = "hare")]
    if let Some(skip) = super::hare::detect(&raw) {
        let status = super::hare::run(&raw[skip..]);
        if !super::exec_pending() {
            std::process::exit(status);
        }
        return;
    }

    let mut cli = match parse_args(raw) {
        Ok(Parsed::Run(cli)) => cli,
        Ok(Parsed::Print(text)) => {
            outln!("{text}");
            return;
        }
        Ok(Parsed::Diagnostics(text)) => {
            out!("{text}");
            return;
        }
        Ok(Parsed::Install { dir, quiet }) => return install(dir, quiet),
        Ok(Parsed::PrintFileName(name)) => {
            outln!("{}", print_file_name(&name));
            return;
        }
        Ok(Parsed::VerifyRuntimeSets) => match super::runtime_sets::verify_runtime_sets() {
            Ok(n) => {
                outln!("badc: {n} embedded runtime sets match this binary's build");
                return;
            }
            Err(e) => {
                eprint_diagnostic(format!("badc: error: --verify-runtime-sets: {e}"));
                std::process::exit(1);
            }
        },
        Ok(Parsed::EmitRuntimeSets(dir)) => {
            if let Err(e) = super::runtime_sets::emit_runtime_sets(&dir) {
                eprint_diagnostic(format!("badc: error: --emit-runtime-sets: {e}"));
                std::process::exit(1);
            }
            return;
        }
        Err(e) => e.report(),
    };
    super::diag::set_color(cli.color);
    #[cfg(all(target_os = "macos", feature = "rust"))]
    super::rust::return_freed_memory(&cli);
    super::compile::set_thread_budget(cli.jobs);
    if let Some(n) = cli.backend_threads {
        badc::set_backend_threads(n);
    }
    // What the command line itself raised, before any input is opened.
    for line in &cli.diagnostics {
        eprintln!("{line}");
    }
    // The allocator reads the pressure caps from the environment, so
    // they are published before any compile worker starts.
    #[cfg(feature = "codegen_test")]
    for (var, value) in &cli.pressure_caps {
        unsafe { std::env::set_var(var, value) };
    }
    resolve_search_paths(&mut cli);
    cli.front.translation_time = Some(translation_time().unwrap_or_else(|e| {
        eprint_diagnostic(format!("badc: error: {e}"));
        std::process::exit(1);
    }));
    dispatch(*cli);
}

/// The translation time this invocation's units report through
/// `__DATE__` / `__TIME__`: `SOURCE_DATE_EPOCH` when set, the
/// reproducible-build convention, with the same bound on its value,
/// else the clock, read once so every unit of a multi-source build
/// reports one time.
fn translation_time() -> Result<i64, String> {
    const MAX: i64 = 253_402_300_799;
    let Some(raw) = std::env::var_os("SOURCE_DATE_EPOCH") else {
        return Ok(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0));
    };
    raw.to_str()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|&t| (0..=MAX).contains(&t))
        .ok_or_else(|| {
            format!(
                "SOURCE_DATE_EPOCH must be a non-negative integer no larger than {MAX}, \
                 got `{}`",
                raw.to_string_lossy()
            )
        })
}

/// `--install [<dir>]` copies the embedded headers and runtime sources
/// to disk. The destination is the first positional token, else
/// `$BADC_HOME`, else ~/.badc.
fn install(dir: Option<PathBuf>, quiet: bool) {
    let Some(dir) = dir.or_else(install_dir) else {
        eprint_diagnostic(
            "badc: error: --install: no home directory -- set HOME / USERPROFILE / \
             BADC_HOME or pass an explicit <dir>",
        );
        std::process::exit(1);
    };
    match install_embedded(&dir) {
        Ok((headers, runtime)) => {
            if !quiet {
                eprint_diagnostic(format!(
                    "info: installed {headers} header(s) + {runtime} runtime source(s) under {}; \
                     a build reads them with --badc-home={} or BADC_HOME",
                    dir.display(),
                    dir.display()
                ));
            }
        }
        Err(e) => {
            eprint_diagnostic(format!("badc: error: --install to {}: {e}", dir.display()));
            std::process::exit(1);
        }
    }
}

/// Fill the search paths the command line does not name directly: the
/// installed tree's `include/` (a bundled header found there replaces
/// the in-binary body; an explicit -I still shadows a bundled name, as
/// in every other compiler, and only a bundled header's own includes
/// stay inside the set), its `lib/` after the explicit -L directories,
/// and the sysroot's standard header directories. The tree is the one
/// `--badc-home` or `$BADC_HOME` declares and the root the one
/// `--sysroot` or `$SDKROOT` declares; see [`declared_home`] and
/// [`declared_sysroot`]. The sysroot's library directories are joined
/// at the link, after `-L`.
fn resolve_search_paths(cli: &mut Cli) {
    cli.badc_home = declared_home(cli.badc_home.as_deref());
    if let Some(home) = &cli.badc_home {
        // An installed tree holds every header in `include`; a source
        // tree's `libc` keeps the compiler's own in `compiler/include`.
        for include in [home.join("include"), home.join("compiler").join("include")] {
            if include.is_dir() {
                cli.front
                    .own_header_roots
                    .push(include.to_string_lossy().into_owned());
            }
        }
        let lib = home.join("lib");
        if lib.is_dir() {
            let s = lib.to_string_lossy().into_owned();
            if !cli.link.library_paths.contains(&s) {
                cli.link.library_paths.push(s);
            }
        }
    }
    cli.front.compiler_include_dir =
        compiler_include_dir().map(|d| d.to_string_lossy().into_owned());
    cli.sysroot = declared_sysroot(cli.sysroot.as_deref(), cli.target);
    if cli.target.binary_format() == badc::BinaryFormat::MachO {
        cli.link.mach_o.sdk = cli.sysroot.as_deref().and_then(sdk_version);
        // The deployment target the option leaves unset comes from the
        // environment.
        if cli.front.macos_min.is_none()
            && let Ok(text) = std::env::var("MACOSX_DEPLOYMENT_TARGET")
            && !text.is_empty()
        {
            let Some(v) = super::paths::nibble_version(&text) else {
                eprintln!(
                    "badc: error: invalid version number in 'MACOSX_DEPLOYMENT_TARGET={text}'"
                );
                std::process::exit(1);
            };
            cli.front.macos_min = Some(v);
        }
        cli.link.mach_o.min_os = cli.front.macos_min;
    }
    cli.front.system_include_paths = match &cli.sysroot {
        Some(root) => sysroot_include_paths(cli.target, root),
        None => Vec::new(),
    };
}

/// Stop a link asked for an option it does not implement, naming it.
pub(crate) fn refuse_link_options(cli: &Cli, script: bool) {
    if let Some((opt, why)) = cli.link_refusal(script) {
        let path = if script {
            "a -T link"
        } else {
            "a link without -T"
        };
        eprint_diagnostic(format!(
            "badc: error: `{opt}` is not supported by {path}: {why}"
        ));
        std::process::exit(1);
    }
}

/// Run the output mode the command line selected.
fn dispatch(cli: Cli) {
    if cli.mode == Mode::ListSymbols {
        print_predefined_symbols();
        return;
    }

    if cli.mode == Mode::DumpHeaders {
        dump_bundled_headers();
        return;
    }

    if cli.mode == Mode::DumpBindings {
        for (soname, symbol) in badc::library_bindings(cli.target) {
            outln!("{soname} {symbol}");
        }
        return;
    }

    if cli.mode == Mode::DumpCLibrary {
        out!("{}", badc::c_library_table(cli.target));
        return;
    }

    if cli.mode == Mode::DumpNativeLink {
        dump_native_link(&cli.positional[1..], cli.target);
        return;
    }
    let mut inputs = Inputs::classify(&cli);

    // A linker script switches to the script-driven link engine:
    // object/archive inputs only, laid out exactly as the script
    // directs. The default (scriptless) path below is untouched.
    if let Some(spath) = &cli.link.script_path {
        if !matches!(cli.mode, Mode::NativeExecutable | Mode::SharedLibrary) {
            eprint_diagnostic(format!(
                "badc: error: -T/--script requires a native link (current mode is {})",
                cli.mode.flag_name()
            ));
            std::process::exit(1);
        }
        let format = cli.target.binary_format();
        if format != badc::BinaryFormat::Elf {
            eprint_diagnostic(format!(
                "badc: error: -T/--script links write ELF images; {} takes {}",
                cli.target.id_str(),
                format.name()
            ));
            std::process::exit(1);
        }
        if !inputs.sources.is_empty() {
            eprint_diagnostic(
                "badc: error: -T/--script links take .o/.a inputs; compile sources with -c first",
            );
            std::process::exit(1);
        }
        refuse_link_options(&cli, true);
        run_script_link(&cli, spath, inputs.link_inputs);
        return;
    }
    inputs.resolve_libraries(&cli);
    #[cfg(feature = "c3")]
    if cli.front.c3_project.is_some() {
        let stdin = StdinSource::default();
        return super::c3::run_c3(cli, inputs, &stdin);
    }
    inputs.fall_back_to_stdin();
    #[cfg(feature = "modula2")]
    if inputs
        .sources
        .iter()
        .any(|s| cli.front.source_kind(s).is_modula2())
    {
        let stdin = StdinSource::default();
        return super::m2::run_modula2(cli, inputs, &stdin);
    }
    #[cfg(feature = "c3")]
    if inputs
        .sources
        .iter()
        .any(|s| cli.front.source_kind(s).is_c3())
    {
        let stdin = StdinSource::default();
        return super::c3::run_c3(cli, inputs, &stdin);
    }
    #[cfg(feature = "zig")]
    if inputs
        .sources
        .iter()
        .any(|s| cli.front.source_kind(s).is_zig())
    {
        let stdin = StdinSource::default();
        return super::zig::run_zig(cli, inputs, &stdin);
    }
    #[cfg(feature = "fortran")]
    if inputs
        .sources
        .iter()
        .any(|s| cli.front.source_kind(s).is_fortran())
    {
        let stdin = StdinSource::default();
        return super::fortran::run_fortran(cli, inputs, &stdin);
    }
    #[cfg(feature = "rust")]
    if (inputs.sources.iter()).any(|s| cli.front.source_kind(s).is_rust()) {
        let stdin = StdinSource::default();
        return super::rust::run_rust(cli, inputs, &stdin);
    }
    // The VM has no assembler: it walks SSA and never sees an assembled
    // section, so an asm unit would run as an empty program. Refuse it
    // rather than run nothing.
    if matches!(cli.mode, Mode::Jit | Mode::Interp)
        && let Some(src) = inputs
            .sources
            .iter()
            .find(|s| cli.front.source_kind(s).is_asm())
    {
        eprint_diagnostic(format!(
            "badc: error: {} does not run assembly (`{src}`); assemble it with \
             -c and link the object",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }

    // badc generates no i386 machine code, so `-m16` / `-m32` reach
    // only the assembler, whose encoder already follows `.code16` /
    // `.code32`. A C source under either is refused by name rather
    // than compiled as x86-64 into an EM_386 container. The
    // preprocess-only modes are exempt from both restrictions: they emit
    // no code, and their output is a function of the predefine set the
    // flag selects.
    if let Some(flag) = &cli.codegen.code_mode_flag {
        // The flags name an x86 code model. AArch64 has no `-m32`, and
        // badc has no AArch32 encoder or predefine set.
        if !cli.target.is_x86_64() {
            eprint_diagnostic(format!(
                "badc: error: `{flag}` selects an x86 code model; target is `{}`",
                cli.target.id_str()
            ));
            std::process::exit(1);
        }
        let preprocess_only = cli.mode == Mode::DumpPp
            || cli.deps.as_ref().map(|d| d.kind) == Some(DepKind::Only) && !cli.compile_only;
        if !preprocess_only {
            if let Some(src) = inputs
                .sources
                .iter()
                .find(|s| !cli.front.source_kind(s).is_asm())
            {
                eprint_diagnostic(format!(
                    "badc: error: `{flag}` applies to assembly units only; `{src}` is a C source \
                     and badc emits no 32-bit code"
                ));
                std::process::exit(1);
            }
            // The class reaches the `-c` object only: badc writes no
            // 32-bit image, and its own linker reads ELFCLASS64 objects.
            if !cli.compile_only && cli.mode != Mode::BuildArchive {
                eprint_diagnostic(format!(
                    "badc: error: `{flag}` applies to `-c` output; badc links no 32-bit image"
                ));
                std::process::exit(1);
            }
        }
    }
    // One dependency file cannot describe several translation units, and
    // writing it per unit would race as units compile in parallel, so it
    // is refused.
    if let Some(d) = &cli.deps
        && d.file.is_some()
        && inputs.sources.len() > 1
    {
        eprint_diagnostic(format!(
            "badc: error: a single dependency file cannot describe {} translation \
             units (drop -MF / -Wp,-M[M]D or compile one source at a time)",
            inputs.sources.len()
        ));
        std::process::exit(1);
    }
    // `-MD` / `-MMD` describe a translation unit the run processes, which
    // `-c`, the executable / shared-library link and `-E` all do. Refuse the
    // other modes rather than accept the flag and write nothing.
    if let Some(d) = &cli.deps
        && d.kind == DepKind::WithOutput
        && !cli.compile_only
        && !matches!(
            cli.mode,
            Mode::NativeExecutable | Mode::SharedLibrary | Mode::DumpPp
        )
    {
        eprint_diagnostic(format!(
            "badc: error: {} produces no translation-unit output to describe, \
             so -MD / -MMD would write nothing (use -M / -MM for a rule \
             without compiling)",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }

    let stdin = StdinSource::default();

    if let Some(d) = &cli.deps
        && d.kind == DepKind::Only
    {
        return dump_dependencies(&cli, &inputs, &stdin, d);
    }
    // `-E` takes precedence; any other output is not written.
    if cli.dump_records && cli.mode != Mode::DumpPp {
        return dump_records(&cli, &inputs, &stdin);
    }
    if cli.dump_prototypes && cli.mode != Mode::DumpPp {
        return dump_prototypes(&cli, &inputs, &stdin);
    }
    #[cfg(feature = "zig")]
    if cli.front.zig_translate_c && cli.mode != Mode::DumpPp {
        return super::objects::zig_translate_c(&cli, &inputs, &stdin);
    }
    if cli.dump_enumerators && cli.mode != Mode::DumpPp {
        return dump_enumerators(&cli, &inputs, &stdin);
    }
    if cli.syntax_only && cli.mode != Mode::DumpPp {
        return check_syntax(&cli, &inputs, &stdin);
    }
    let links =
        !(inputs.objects.is_empty() && inputs.archives.is_empty() && inputs.shared_libs.is_empty());
    if cli.mode == Mode::Jit && links {
        return super::hand_off(super::jit_link::run_sources_linked(cli, inputs, &stdin));
    }
    if matches!(cli.mode, Mode::Jit | Mode::Interp) {
        return super::hand_off(run_in_process(&cli, &inputs, &stdin));
    }
    if cli.mode == Mode::DumpPp {
        return preprocess(&cli, &inputs, &stdin);
    }
    if (cli.mode == Mode::NativeExecutable || cli.mode == Mode::SharedLibrary) && !cli.compile_only
    {
        return link_image(&cli, inputs, &stdin);
    }
    if cli.compile_only {
        return compile_objects(&cli, &inputs, &stdin);
    }
    if cli.mode == Mode::BuildArchive {
        return build_archive(&cli, &inputs, &stdin);
    }

    // Every CLI mode is dispatched and returns above: --jit / --interp,
    // --list-symbols / --dump-headers / --dump-native-link, --dump-pp,
    // the native-link path (executable / shared library), `-c`, and
    // `--ar`. Reaching here means a mode was added without a handler.
    unreachable!("every CLI mode is handled and returns above");
}
