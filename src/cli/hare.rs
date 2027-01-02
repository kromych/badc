//! The Hare compiler driver (`badc --hare ...`, `harec`, or direct `.ha` inputs).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use badc::hare::{CheckOptions, compile, parse_and_check};
use badc::{NativeOptions, Target, Vm, emit_native_reporting};

use super::diag::{eprint_diagnostic, eprint_diagnostics, report_unimplemented_warnings};
use super::hare_build;

/// The exit status of a module that fails its check, as `harec` exits.
const CHECK_FAILED: i32 = 4;

/// A Hare driver's `-W` family options, read with the C driver's grammar.
#[derive(Default)]
pub(crate) struct WarningOptions {
    pub(crate) config: badc::diag::Config,
    unimplemented: Vec<String>,
}

impl WarningOptions {
    /// Read `arg`, `-w` or a `-W` option.
    pub(crate) fn read(&mut self, arg: &str) -> Result<(), String> {
        if self.config.apply_option(arg)? == badc::diag::WarningOption::Unimplemented {
            self.unimplemented.push(arg.to_string());
        }
        Ok(())
    }

    /// Print what the options themselves report, and whether none of it
    /// is an error.
    pub(crate) fn report(&self) -> Result<(), ()> {
        let mut sink = badc::diag::Sink::new(self.config.clone(), Default::default());
        report_unimplemented_warnings(&mut sink, &self.unimplemented);
        eprint_diagnostics(sink.diagnostics())
    }
}

/// Print the warnings reported before `e`, and return `e` rendered against
/// `sources`.
pub(crate) fn hare_error_text(e: &badc::hare::HareError, sources: &[(&str, &str)]) -> String {
    let _ = eprint_diagnostics(&e.warnings);
    e.render_with_sources(sources)
}

/// Internal environment variable set when the Hare driver re-invokes `badc`
/// to assemble `.s` files or link objects so a `harec`-named executable does
/// not re-enter the Hare driver.
pub(crate) const NO_HARE_DRIVER_ENV: &str = "BADC_NO_HARE_DRIVER";

/// Detect whether this CLI invocation targets the Hare frontend.
/// Returns `Some(skip)` where `skip` is the index of the first Hare argument.
pub(crate) fn detect(raw: &[String]) -> Option<usize> {
    if std::env::var_os(NO_HARE_DRIVER_ENV).is_some() {
        return None;
    }
    let argv0 = raw.first().map(String::as_str).unwrap_or("");
    let base = Path::new(argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if base == "harec" || base == "harec.exe" {
        return Some(1);
    }
    if raw.get(1).map(String::as_str) == Some("--hare") {
        return Some(2);
    }
    // Route direct `.ha` invocations (`badc foo.ha --jit`, `badc -c foo.ha -o foo.o`, etc.)
    // when at least one positional `.ha` input precedes `--` and no C/asm/object input is mixed.
    let mut saw_ha = false;
    let mut i = 1;
    while i < raw.len() {
        let a = raw[i].as_str();
        if a == "--" {
            break;
        }
        if matches!(
            a,
            "-o" | "-N"
                | "-t"
                | "-D"
                | "-m"
                | "-M"
                | "-a"
                | "--target"
                | "-I"
                | "-isystem"
                | "-iquote"
                | "-idirafter"
                | "-include"
                | "-imacros"
                | "-MF"
                | "-MT"
                | "-MQ"
                | "-x"
                | "-u"
                | "-L"
                | "-l"
                | "--sysroot"
                | "-b"
                | "-V"
        ) {
            i += 2;
            continue;
        }
        if a.starts_with('-') {
            i += 1;
            continue;
        }
        if a.ends_with(".ha") {
            saw_ha = true;
        } else {
            return None;
        }
        i += 1;
    }
    saw_ha.then_some(1)
}

enum HareMode {
    Executable,
    SharedLibrary,
    Object,
    Listing,
    CheckOnly,
    Jit,
    Vm,
}

struct HareCli {
    target: Target,
    mode: HareMode,
    output: Option<PathBuf>,
    typedef_out: Option<PathBuf>,
    ns: Vec<String>,
    defines: Vec<String>,
    is_test: bool,
    main_sym: String,
    mod_path: Option<String>,
    optimize: bool,
    debug_info: bool,
    verify_ssa: bool,
    dump_ssa: bool,
    strict_const: bool,
    track_pointers: bool,
    trace: bool,
    warnings: WarningOptions,
    inputs: Vec<PathBuf>,
    prog_args: Vec<String>,
    /// Libraries `-l` names, linked into an executable.
    libs: Vec<String>,
    /// Link options and `-Wl,` / `-Xlinker` groups, passed to the link.
    link_args: Vec<String>,
}

pub(crate) fn parse_target(s: &str) -> Result<Target, String> {
    parse_target_with_host(s, false)
}

/// Parse an explicit target triple or architecture name. When `preserve_host_os`
/// is true (e.g. `-a aarch64` in `build`/`run`/`test`), bare architecture names
/// preserve the host OS when `badc` supports that `(os, arch)` pair.
pub(crate) fn parse_target_with_host(s: &str, preserve_host_os: bool) -> Result<Target, String> {
    match s {
        "darwin-aarch64" => Ok(Target::MacOSAarch64),
        "win64" => Ok(Target::WindowsX64),
        "x86_64" | "x64" | "amd64" => {
            if preserve_host_os
                && matches!(Target::host(), Target::WindowsX64 | Target::WindowsAarch64)
            {
                Ok(Target::WindowsX64)
            } else {
                Ok(Target::LinuxX64)
            }
        }
        "aarch64" | "arm64" => {
            if preserve_host_os {
                match Target::host() {
                    Target::MacOSAarch64 => Ok(Target::MacOSAarch64),
                    Target::WindowsX64 | Target::WindowsAarch64 => Ok(Target::WindowsAarch64),
                    _ => Ok(Target::LinuxAarch64),
                }
            } else {
                Ok(Target::LinuxAarch64)
            }
        }
        _ => Target::parse(Some(s)).ok_or_else(|| format!("unknown target/architecture '{s}'")),
    }
}

fn usage() -> &'static str {
    "Usage: badc --hare [options] <file.ha ...>\n\
            badc --hare <build|run|test> [options] [<dir|file.ha>] [-- <args...>]\n\
     \n\
     Options:\n\
       -N <ns>          Module namespace (e.g. -N foo::bar)\n\
       -t <file.td>     Write module typedefs (.td) to file\n\
       -T               Enable @test functions\n\
       -D <ident=expr>  Override constant declaration\n\
       -m <sym>         Entry symbol name (default: main)\n\
       -M <path>        Module path prefix stripped from abort/diagnostic paths\n\
       -a <arch>        Target architecture (x86_64, aarch64, wasm32, wasm64)\n\
       --target=<t>     Target platform (linux-x64, linux-aarch64, macos-aarch64, windows-x64, windows-aarch64, wasm32, wasm32-wasi, wasm64, wasm64-wasi)\n\
       -l <name>        Link the named library into the executable\n\
       -c               Emit relocatable object file (.o)\n\
       -S               Emit assembly listing (.s)\n\
       --shared         Link a shared library that exports the `export`ed functions\n\
       -o <path>        Output file path ('-' for stdout with -S)\n\
       -O / -O0 / -O2   Toggle SSA optimization\n\
       -g / -g0         Emit / disable DWARF debug info\n\
       --jit            Compile and execute in-process via native JIT\n\
       --interp, --vm   Execute in badc's SSA VM\n\
       --track-pointers Report the use of freed memory (with --interp)\n\
       --trace          Print each executed SSA instruction to stderr (with --interp)\n\
       --verify-ssa     Verify SSA invariants before and after optimization\n\
       --dump-ssa       Print lowered SSA IR to stderr\n\
       --strict-const   Reject mutations to const bindings and const slices\n\
       -W<name>, -Wno-<name>, -Werror=<name>, -w\n\
                        Control a diagnostic, as for C (badc --list-diagnostics)\n\
       -fsyntax-only    Parse and type-check only\n\
       -fdiagnostics-color=<always|never|auto>\n\
                        Color the diagnostics\n\
       -q               Accepted; the driver says nothing about its output files\n\
       -h, --help       Show this help\n"
}

fn parse_hare_args(args: &[String]) -> Result<Option<HareCli>, String> {
    let mut cli = HareCli {
        target: Target::host(),
        mode: HareMode::Executable,
        output: None,
        typedef_out: None,
        ns: Vec::new(),
        defines: Vec::new(),
        is_test: false,
        main_sym: String::from("main"),
        mod_path: None,
        optimize: false,
        debug_info: false,
        verify_ssa: false,
        dump_ssa: false,
        strict_const: false,
        track_pointers: false,
        trace: false,
        warnings: WarningOptions::default(),
        inputs: Vec::new(),
        prog_args: Vec::new(),
        libs: Vec::new(),
        link_args: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let next_val = |idx: &mut usize, flag: &str| -> Result<String, String> {
            *idx += 1;
            args.get(*idx)
                .cloned()
                .ok_or_else(|| format!("missing argument for '{flag}'"))
        };
        match a {
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(None);
            }
            "-v" | "--version" => {
                println!("badc --hare {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "-c" | "--compile-only" => cli.mode = HareMode::Object,
            "-S" => cli.mode = HareMode::Listing,
            "-fsyntax-only" | "--check-only" => cli.mode = HareMode::CheckOnly,
            "--jit" => cli.mode = HareMode::Jit,
            "--interp" | "--vm" => cli.mode = HareMode::Vm,
            "--shared" | "-shared" => cli.mode = HareMode::SharedLibrary,
            "--track-pointers" => cli.track_pointers = true,
            "--trace" => cli.trace = true,
            "-T" => cli.is_test = true,
            "-O" | "-O1" | "-O2" | "-O3" | "-Os" => cli.optimize = true,
            "-O0" => cli.optimize = false,
            "-g" | "-g1" | "-g2" | "-g3" | "-ggdb" | "--debug" => cli.debug_info = true,
            "-g0" | "-ggdb0" => cli.debug_info = false,
            "--verify-ssa" => cli.verify_ssa = true,
            "--dump-ssa" => cli.dump_ssa = true,
            "--strict-const" => cli.strict_const = true,
            // Nothing is said about the files that are written.
            "-q" | "--quiet" => {}
            "-o" => cli.output = Some(PathBuf::from(next_val(&mut i, "-o")?)),
            "-t" => cli.typedef_out = Some(PathBuf::from(next_val(&mut i, "-t")?)),
            "-N" => {
                let ns_str = next_val(&mut i, "-N")?;
                cli.ns = if ns_str.is_empty() {
                    Vec::new()
                } else {
                    ns_str.split("::").map(String::from).collect()
                };
            }
            "-D" => cli.defines.push(next_val(&mut i, "-D")?),
            "-m" => cli.main_sym = next_val(&mut i, "-m")?,
            "-M" => cli.mod_path = Some(next_val(&mut i, "-M")?),
            "-l" => cli.libs.push(next_val(&mut i, "-l")?),
            "-a" => cli.target = parse_target(&next_val(&mut i, "-a")?)?,
            "--target" => cli.target = parse_target(&next_val(&mut i, "--target")?)?,
            "--" => {
                cli.prog_args.extend(args[i + 1..].iter().cloned());
                break;
            }
            s if s.starts_with("--target=") => {
                cli.target = parse_target(&s["--target=".len()..])?;
            }
            s if s.starts_with("-o") && s.len() > 2 => {
                cli.output = Some(PathBuf::from(&s[2..]));
            }
            s if s.starts_with("-t") && s.len() > 2 => {
                cli.typedef_out = Some(PathBuf::from(&s[2..]));
            }
            s if s.starts_with("-N") && s.len() > 2 => {
                cli.ns = s[2..].split("::").map(String::from).collect();
            }
            s if s.starts_with("-D") && s.len() > 2 => {
                cli.defines.push(String::from(&s[2..]));
            }
            s if s.starts_with("-a") && s.len() > 2 => {
                cli.target = parse_target(&s[2..])?;
            }
            s if s.starts_with("-m") && s.len() > 2 => {
                cli.main_sym = String::from(&s[2..]);
            }
            s if s.starts_with("-M") && s.len() > 2 => {
                cli.mod_path = Some(String::from(&s[2..]));
            }
            s if s.starts_with("-l") && s.len() > 2 => cli.libs.push(String::from(&s[2..])),
            "-" => cli.inputs.push(PathBuf::from("-")),
            s if s.starts_with("-fdiagnostics-color") || s == "-fno-diagnostics-color" => {
                super::diag::set_color(super::args::color_choice(s)?);
            }
            s if s.starts_with("-Wl,") => cli.link_args.push(String::from(s)),
            s if s == "-w" || s.starts_with("-W") => cli.warnings.read(s)?,
            s if s.starts_with('-') => {
                let n = super::args::link_option_len(s, &args[i + 1..])
                    .ok_or_else(|| format!("unknown Hare option '{s}'"))?;
                cli.link_args.extend_from_slice(&args[i..i + n]);
                i += n - 1;
            }
            path => cli.inputs.push(PathBuf::from(path)),
        }
        i += 1;
    }
    if cli.inputs.is_empty() {
        return Err(String::from("no Hare input files"));
    }
    if (cli.track_pointers || cli.trace) && !matches!(cli.mode, HareMode::Vm) {
        return Err(String::from("--track-pointers / --trace require --interp"));
    }
    if matches!(cli.mode, HareMode::Executable)
        && cli
            .output
            .as_deref()
            .is_some_and(|p| p == Path::new("/dev/null"))
    {
        cli.mode = HareMode::Object;
    }
    Ok(Some(cli))
}

fn read_hare_sources(inputs: &[PathBuf]) -> Result<Vec<(String, String)>, String> {
    let mut owned = Vec::with_capacity(inputs.len());
    for path in inputs {
        if path == Path::new("-") {
            let mut src = String::new();
            std::io::stdin()
                .read_to_string(&mut src)
                .map_err(|e| format!("failed to read stdin: {e}"))?;
            owned.push((String::from("<stdin>"), src));
        } else {
            let src = std::fs::read_to_string(path)
                .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
            owned.push((path.to_string_lossy().into_owned(), src));
        }
    }
    Ok(owned)
}

fn write_typedefs(path: Option<&Path>, td: &str) -> Result<(), String> {
    if let Some(td_path) = path {
        std::fs::write(td_path, td)
            .map_err(|e| format!("failed to write typedef '{}': {e}", td_path.display()))?;
    }
    Ok(())
}

fn emit_or_link_native(cli: &HareCli, program: badc::Program) -> Result<(), String> {
    // An executable links through badc's C driver, as `--hare build` links a
    // program without Hare's runtime: the startup code and the target's C
    // library, which the runtime fallback and `@symbol` declarations call.
    let is_shared = matches!(cli.mode, HareMode::SharedLibrary);
    let links = is_shared || matches!(cli.mode, HareMode::Executable);
    let listing = match cli.mode {
        HareMode::Object | HareMode::Executable | HareMode::SharedLibrary => false,
        HareMode::Listing => true,
        _ => unreachable!(),
    };
    // An object's link is not known; this driver's own link is the usual one.
    let pic_link =
        !links || hare_build::links_position_independent(cli.target, false, &cli.link_args);
    let mut nopts = hare_build::unit_options(
        (cli.optimize, cli.debug_info),
        (cli.verify_ssa, cli.dump_ssa),
        pic_link,
        &cli.warnings.config,
    );
    nopts.listing = listing;
    nopts.pic |= is_shared;
    nopts.pie &= !is_shared;
    let emitted = emit_native_reporting(program, cli.target, nopts, None)
        .map_err(|e| format!("codegen error: {e}"))?;
    if !emitted.ssa_dump.is_empty() {
        eprintln!("{}", emitted.ssa_dump);
    }
    let out_path = cli.output.clone().unwrap_or_else(|| {
        let first = &cli.inputs[0];
        match cli.mode {
            HareMode::Object => first.with_extension("o"),
            HareMode::Listing => first.with_extension("s"),
            HareMode::Executable if cli.target.is_windows() => PathBuf::from("a.exe"),
            HareMode::Executable if cli.target.is_wasm() => PathBuf::from("a.wasm"),
            HareMode::Executable => PathBuf::from("a.out"),
            HareMode::SharedLibrary => {
                first.with_extension(cli.target.binary_format().shared_lib_ext())
            }
            _ => unreachable!(),
        }
    });
    if links {
        let work_dir = hare_build::make_temp_dir("badc-hare-link")?;
        let tmp_obj = work_dir.join("out.o");
        let res = (|| -> Result<(), String> {
            std::fs::write(&tmp_obj, &emitted.image)
                .map_err(|e| format!("failed to write temp object '{}': {e}", tmp_obj.display()))?;
            let exe = std::env::current_exe()
                .map_err(|e| format!("failed to locate badc binary: {e}"))?;
            let shared = ["--shared", "--export-all"].map(String::from);
            let args: Vec<String> = (shared.into_iter().filter(|_| is_shared))
                .chain(cli.libs.iter().map(|l| format!("-l{l}")))
                .chain(cli.link_args.iter().cloned())
                .collect();
            hare_build::link_with_badc(&exe, cli.target, &[tmp_obj], &out_path, &args)
        })();
        let _ = std::fs::remove_dir_all(&work_dir);
        return res;
    }
    let payload: &[u8] = if matches!(cli.mode, HareMode::Listing) {
        emitted.listing.as_bytes()
    } else {
        &emitted.image
    };
    if matches!(cli.mode, HareMode::Listing) && out_path.as_os_str() == "-" {
        std::io::stdout()
            .write_all(payload)
            .map_err(|e| format!("write stdout: {e}"))?;
        return Ok(());
    }
    std::fs::write(&out_path, payload)
        .map_err(|e| format!("failed to write '{}': {e}", out_path.display()))?;
    Ok(())
}

pub(crate) fn run(args: &[String]) -> i32 {
    if let Some(first) = args.first().map(String::as_str) {
        let sub = match first {
            "build" => Some(hare_build::SubCmd::Build),
            "run" => Some(hare_build::SubCmd::Run),
            "test" => Some(hare_build::SubCmd::Test),
            _ => None,
        };
        if let Some(subcmd) = sub {
            return hare_build::run(subcmd, &args[1..]);
        }
    }
    let cli = match parse_hare_args(args) {
        Ok(Some(c)) => c,
        Ok(None) => return 0,
        Err(e) => {
            eprint_diagnostic(format!("badc: hare: error: {e}"));
            return 1;
        }
    };
    if cli.warnings.report().is_err() {
        return 1;
    }
    if matches!(cli.mode, HareMode::Jit) && cli.target != Target::host() {
        eprint_diagnostic(format!(
            "badc: hare: error: cannot JIT target '{}' on host '{}'",
            cli.target.id_str(),
            Target::host().id_str()
        ));
        return 1;
    }
    if matches!(cli.mode, HareMode::Vm) && cli.target.ptr_width_bytes() != 8 {
        eprint_diagnostic(format!(
            "badc: hare: error: --interp is not supported for 32-bit target '{}'",
            cli.target.id_str()
        ));
        return 1;
    }

    let owned_sources = match read_hare_sources(&cli.inputs) {
        Ok(s) => s,
        Err(e) => {
            eprint_diagnostic(format!("badc: hare: error: {e}"));
            return 1;
        }
    };
    let refs: Vec<(&str, &str)> = owned_sources
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();

    let mut opts = CheckOptions::new(cli.target);
    opts.ns = cli.ns.clone();
    opts.defines = cli.defines.clone();
    opts.is_test = cli.is_test;
    opts.main_sym = cli.main_sym.clone();
    opts.mod_path = cli.mod_path.clone();
    opts.strict_const = cli.strict_const;
    opts.diag = cli.warnings.config.clone();
    // A run resolves the fallback's C calls through the host's C library, an
    // image through the target's.
    let is_whole = matches!(
        cli.mode,
        HareMode::Vm | HareMode::Jit | HareMode::Executable | HareMode::SharedLibrary
    );
    opts.emit_native_init_funcs = is_whole;
    opts.runtime_fallback = is_whole;

    if matches!(cli.mode, HareMode::CheckOnly) {
        let (hir, td) = match parse_and_check(&refs, opts) {
            Ok(checked) => checked,
            Err(e) => {
                eprint_diagnostic(format!("badc: hare: {}", hare_error_text(&e, &refs)));
                return e.exit_code();
            }
        };
        if eprint_diagnostics(&hir.warnings).is_err() {
            return CHECK_FAILED;
        }
        return match write_typedefs(cli.typedef_out.as_deref(), &td) {
            Ok(()) => 0,
            Err(e) => {
                eprint_diagnostic(format!("badc: hare: error: {e}"));
                1
            }
        };
    }

    let out = match compile(&refs, opts) {
        Ok(o) => o,
        Err(e) => {
            eprint_diagnostic(format!("badc: hare: {}", hare_error_text(&e, &refs)));
            return e.exit_code();
        }
    };
    if eprint_diagnostics(&out.program.warnings).is_err() {
        return CHECK_FAILED;
    }
    if let Err(e) = write_typedefs(cli.typedef_out.as_deref(), &out.typedefs) {
        eprint_diagnostic(format!("badc: hare: error: {e}"));
        return 1;
    }
    // Running the module starts at its main function; there is no other
    // entry to fall back on.
    if matches!(cli.mode, HareMode::Vm | HareMode::Jit) && out.program.entry_name.is_none() {
        eprint_diagnostic(format!(
            "badc: hare: error: no `{}` function to run",
            cli.main_sym
        ));
        return 1;
    }

    match cli.mode {
        HareMode::CheckOnly => unreachable!(),
        HareMode::Vm => {
            let mut vm = Vm::new(out.program);
            if cli.track_pointers {
                vm = vm.with_pointer_tracking();
            }
            if cli.trace {
                vm = vm.with_trace();
            }
            if cli.dump_ssa {
                eprint!("{}", vm.ssa_dump());
            }
            match vm.run() {
                Ok(rc) => rc as i32,
                Err(e) => {
                    eprint_diagnostic(format!("badc: hare: vm error: {e}"));
                    1
                }
            }
        }
        HareMode::Jit => {
            let mut nopts = NativeOptions {
                optimize: cli.optimize,
                verify_ssa: cli.verify_ssa,
                omit_frame_pointer: Some(false),
                ..NativeOptions::default()
            };
            if cli.dump_ssa {
                nopts = nopts.with_dump_ssa();
            }
            let front = badc::CompileOptions::default().with_optimize(cli.optimize);
            let sources = badc::OnDemandSources::new(Target::host(), front);
            let mut report = |d: &badc::diag::Diagnostic| eprint_diagnostic(format!("{d}"));
            match badc::jit_load_process(&out.program, nopts, &sources, &mut report) {
                Ok(process) => {
                    let args = cli.prog_args.clone();
                    super::hand_off(Box::new(move || process.exec(&args)));
                    0
                }
                Err(e) => {
                    eprint_diagnostic(format!("badc: hare: jit error: {e}"));
                    1
                }
            }
        }
        HareMode::Object | HareMode::Listing | HareMode::Executable | HareMode::SharedLibrary => {
            match emit_or_link_native(&cli, out.program) {
                Ok(()) => 0,
                Err(e) => {
                    eprint_diagnostic(format!("badc: hare: {e}"));
                    1
                }
            }
        }
    }
}
