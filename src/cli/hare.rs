//! Hare compiler driver persona (`badc --hare ...`, `harec`, or direct `.ha` inputs).

use std::io::{Read, Write};
use std::path::PathBuf;

use badc::hare::{CheckOptions, ErrorKind, HareError, compile, parse_and_check};
use badc::{NativeOptions, OutputKind, Target, Vm, emit_native_reporting, jit_run_with_options};

use super::diag::eprint_diagnostic;

fn exit_code_for_error(err: &HareError) -> i32 {
    match err.kind {
        ErrorKind::Lex => 2,
        ErrorKind::Parse => 3,
        ErrorKind::Check => 4,
        ErrorKind::User | ErrorKind::Lower => 1,
    }
}

/// Detect whether this CLI invocation targets the Hare frontend.
/// Returns `Some(skip)` where `skip` is the index of the first Hare argument.
pub(crate) fn detect(raw: &[String]) -> Option<usize> {
    let argv0 = raw.first().map(String::as_str).unwrap_or("");
    let base = std::path::Path::new(argv0)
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
    // when at least one positional `.ha` input is given and no C/asm/object input is mixed in.
    let mut saw_ha = false;
    let mut i = 1;
    while i < raw.len() {
        let a = raw[i].as_str();
        if a == "--" {
            for rest in &raw[i + 1..] {
                if rest.ends_with(".ha") {
                    saw_ha = true;
                } else {
                    return None;
                }
            }
            break;
        }
        if matches!(
            a,
            "-o" | "-N" | "-t" | "-D" | "-m" | "-M" | "-a" | "--target"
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
    inputs: Vec<PathBuf>,
    prog_args: Vec<String>,
}

pub(crate) fn parse_target(s: &str) -> Result<Target, String> {
    match s {
        "linux-x64" | "x86_64" | "x64" | "amd64" => Ok(Target::LinuxX64),
        "linux-aarch64" | "aarch64" | "arm64" => Ok(Target::LinuxAarch64),
        "macos-aarch64" | "darwin-aarch64" => Ok(Target::MacOSAarch64),
        "windows-x64" | "win64" => Ok(Target::WindowsX64),
        "windows-aarch64" => Ok(Target::WindowsAarch64),
        _ => Err(format!("unknown target/architecture '{s}'")),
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
       -a <arch>        Target architecture (x86_64, aarch64)\n\
       --target=<t>     Target platform (linux-x64, linux-aarch64, macos-aarch64, windows-x64, windows-aarch64)\n\
       -c               Emit relocatable object file (.o)\n\
       -S               Emit assembly listing (.s)\n\
       -o <path>        Output file path ('-' for stdout with -S)\n\
       -O / -O0 / -O2   Toggle SSA optimization\n\
       -g / -g0         Emit / disable DWARF debug info\n\
       --jit            Compile and execute in-process via native JIT\n\
       --interp, --vm   Execute in badc's SSA VM\n\
       --verify-ssa     Verify SSA invariants before and after optimization\n\
       --dump-ssa       Print lowered SSA IR to stderr\n\
       --strict-const   Reject mutations to const bindings and const slices\n\
       -fsyntax-only    Parse and type-check only\n\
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
        inputs: Vec::new(),
        prog_args: Vec::new(),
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
            "-T" => cli.is_test = true,
            "-O" | "-O1" | "-O2" | "-O3" | "-Os" => cli.optimize = true,
            "-O0" => cli.optimize = false,
            "-g" | "-g1" | "-g2" | "-g3" | "-ggdb" | "--debug" => cli.debug_info = true,
            "-g0" | "-ggdb0" => cli.debug_info = false,
            "--verify-ssa" => cli.verify_ssa = true,
            "--dump-ssa" => cli.dump_ssa = true,
            "--strict-const" => cli.strict_const = true,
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
            "-" => cli.inputs.push(PathBuf::from("-")),
            s if s.starts_with('-') => return Err(format!("unknown Hare option '{s}'")),
            path => cli.inputs.push(PathBuf::from(path)),
        }
        i += 1;
    }
    if cli.inputs.is_empty() {
        return Err(String::from("no Hare input files"));
    }
    if matches!(cli.mode, HareMode::Executable)
        && cli
            .output
            .as_deref()
            .is_some_and(|p| p == std::path::Path::new("/dev/null"))
    {
        cli.mode = HareMode::Object;
    }
    Ok(Some(cli))
}

pub(crate) fn run(args: &[String]) -> i32 {
    if let Some(first) = args.first().map(String::as_str) {
        let sub = match first {
            "build" => Some(super::hare_build::SubCmd::Build),
            "run" => Some(super::hare_build::SubCmd::Run),
            "test" => Some(super::hare_build::SubCmd::Test),
            _ => None,
        };
        if let Some(subcmd) = sub {
            return super::hare_build::run(subcmd, &args[1..]);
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

    let mut owned_sources = Vec::with_capacity(cli.inputs.len());
    for path in &cli.inputs {
        if path == std::path::Path::new("-") {
            let mut src = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut src) {
                eprint_diagnostic(format!("badc: hare: error: failed to read stdin: {e}"));
                return 1;
            }
            owned_sources.push((String::from("<stdin>"), src));
            continue;
        }
        match std::fs::read_to_string(path) {
            Ok(src) => owned_sources.push((path.to_string_lossy().into_owned(), src)),
            Err(e) => {
                eprint_diagnostic(format!(
                    "badc: hare: error: failed to read '{}': {e}",
                    path.display()
                ));
                return 1;
            }
        }
    }
    let refs: Vec<(&str, &str)> = owned_sources
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();

    let mut opts = CheckOptions::new(cli.target);
    opts.ns = cli.ns;
    opts.defines = cli.defines;
    opts.is_test = cli.is_test;
    opts.main_sym = cli.main_sym;
    opts.mod_path = cli.mod_path;
    opts.strict_const = cli.strict_const;
    if matches!(
        cli.mode,
        HareMode::Vm | HareMode::Jit | HareMode::Executable
    ) {
        opts.emit_native_init_funcs = true;
    }

    if matches!(cli.mode, HareMode::CheckOnly) {
        match parse_and_check(&refs, opts) {
            Ok((_, td)) => {
                if let Some(ref td_path) = cli.typedef_out
                    && let Err(e) = std::fs::write(td_path, td)
                {
                    eprint_diagnostic(format!(
                        "badc: hare: error: failed to write typedef '{}': {e}",
                        td_path.display()
                    ));
                    return 1;
                }
                return 0;
            }
            Err(e) => {
                eprint_diagnostic(format!("badc: hare: {}", e.render_with_sources(&refs)));
                return exit_code_for_error(&e);
            }
        }
    }

    let out = match compile(&refs, opts) {
        Ok(o) => o,
        Err(e) => {
            eprint_diagnostic(format!("badc: hare: {}", e.render_with_sources(&refs)));
            return exit_code_for_error(&e);
        }
    };

    if let Some(ref td_path) = cli.typedef_out
        && let Err(e) = std::fs::write(td_path, &out.typedefs)
    {
        eprint_diagnostic(format!(
            "badc: hare: error: failed to write typedef '{}': {e}",
            td_path.display()
        ));
        return 1;
    }

    match cli.mode {
        HareMode::CheckOnly => unreachable!(),
        HareMode::Vm => match Vm::new(out.program).run() {
            Ok(rc) => rc as i32,
            Err(e) => {
                eprint_diagnostic(format!("badc: hare: vm error: {e}"));
                1
            }
        },
        HareMode::Jit => {
            let mut nopts = NativeOptions {
                optimize: cli.optimize,
                verify_ssa: cli.verify_ssa,
                ..NativeOptions::default()
            };
            if cli.dump_ssa {
                nopts = nopts.with_dump_ssa();
            }
            match jit_run_with_options(&out.program, &cli.prog_args, nopts, &mut |d| {
                eprint_diagnostic(format!("{d}"));
            }) {
                Ok(rc) => rc,
                Err(e) => {
                    eprint_diagnostic(format!("badc: hare: jit error: {e}"));
                    1
                }
            }
        }
        HareMode::Object | HareMode::Listing | HareMode::Executable => {
            let needs_pe_link = matches!(cli.mode, HareMode::Executable)
                && matches!(cli.target, Target::WindowsX64 | Target::WindowsAarch64);
            let (output_kind, listing) = match cli.mode {
                HareMode::Object => (OutputKind::Relocatable, false),
                HareMode::Listing => (OutputKind::Relocatable, true),
                HareMode::Executable if needs_pe_link => (OutputKind::Relocatable, false),
                HareMode::Executable => (OutputKind::Executable, false),
                _ => unreachable!(),
            };
            let mut nopts = NativeOptions {
                optimize: cli.optimize,
                debug_info: cli.debug_info,
                verify_ssa: cli.verify_ssa,
                output_kind,
                listing,
                ..NativeOptions::default()
            };
            if cli.dump_ssa {
                nopts = nopts.with_dump_ssa();
            }
            let emitted = match emit_native_reporting(out.program, cli.target, nopts, None) {
                Ok(e) => e,
                Err(e) => {
                    eprint_diagnostic(format!("badc: hare: codegen error: {e}"));
                    return 1;
                }
            };
            if !emitted.ssa_dump.is_empty() {
                eprintln!("{}", emitted.ssa_dump);
            }
            let out_path = cli.output.unwrap_or_else(|| {
                let first = &cli.inputs[0];
                match cli.mode {
                    HareMode::Object => first.with_extension("o"),
                    HareMode::Listing => first.with_extension("s"),
                    HareMode::Executable if needs_pe_link => PathBuf::from("a.exe"),
                    HareMode::Executable => PathBuf::from("a.out"),
                    _ => unreachable!(),
                }
            });
            if needs_pe_link {
                let tmp_obj = std::env::temp_dir().join(format!(
                    "badc-hare-pe-{}-{}.o",
                    std::process::id(),
                    out_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("out")
                ));
                if let Err(e) = std::fs::write(&tmp_obj, &emitted.image) {
                    eprint_diagnostic(format!(
                        "badc: hare: error: failed to write temp object '{}': {e}",
                        tmp_obj.display()
                    ));
                    return 1;
                }
                let exe = match std::env::current_exe() {
                    Ok(p) => p,
                    Err(e) => {
                        let _ = std::fs::remove_file(&tmp_obj);
                        eprint_diagnostic(format!(
                            "badc: hare: error: failed to locate badc binary: {e}"
                        ));
                        return 1;
                    }
                };
                let link_res = std::process::Command::new(exe)
                    .args([&format!("--target={}", cli.target.id_str()), "-o"])
                    .arg(&out_path)
                    .arg(&tmp_obj)
                    .output();
                let _ = std::fs::remove_file(&tmp_obj);
                match link_res {
                    Ok(o) if o.status.success() => return 0,
                    Ok(o) => {
                        eprint_diagnostic(format!(
                            "badc: hare: link error: {}",
                            String::from_utf8_lossy(&o.stderr)
                        ));
                        return 1;
                    }
                    Err(e) => {
                        eprint_diagnostic(format!(
                            "badc: hare: error: failed to invoke badc linker: {e}"
                        ));
                        return 1;
                    }
                }
            }
            let payload: &[u8] = if matches!(cli.mode, HareMode::Listing) {
                emitted.listing.as_bytes()
            } else {
                &emitted.image
            };
            if matches!(cli.mode, HareMode::Listing) && out_path.as_os_str() == "-" {
                if let Err(e) = std::io::stdout().write_all(payload) {
                    eprint_diagnostic(format!("badc: hare: error: write stdout: {e}"));
                    return 1;
                }
                return 0;
            }
            if let Err(e) = std::fs::write(&out_path, payload) {
                eprint_diagnostic(format!(
                    "badc: hare: error: failed to write '{}': {e}",
                    out_path.display()
                ));
                return 1;
            }
            #[cfg(unix)]
            if matches!(cli.mode, HareMode::Executable) {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(meta) = std::fs::metadata(&out_path) {
                    let mut perm = meta.permissions();
                    perm.set_mode(perm.mode() | 0o111);
                    let _ = std::fs::set_permissions(&out_path, perm);
                }
            }
            0
        }
    }
}
