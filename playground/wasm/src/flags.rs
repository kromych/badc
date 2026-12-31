use badc::diag::{Code, Config as DiagConfig, Diagnostic, Level, WarningOption};
use badc::{
    Aarch64Features, AutoVarInit, BinaryFormat, CStd, CodeModel, CompileOptions, ExecForm,
    FpContract, NativeOptions, Sanitize, SanitizerCheck, StackProtector, Target, X86ExtOption,
    X86Features,
};

use crate::link::UnitKind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RequestMode {
    Run,
    Asm,
    Ssa,
    Preprocess,
    Build,
    /// Each unit through its front end, nothing emitted or run, as
    /// `-fsyntax-only` does.
    Check,
}

impl RequestMode {
    pub fn parse(s: &str) -> Self {
        match s {
            "asm" => Self::Asm,
            "ssa" => Self::Ssa,
            "pp" | "preprocess" => Self::Preprocess,
            "build" | "binary" => Self::Build,
            "check" => Self::Check,
            _ => Self::Run,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Asm => "asm",
            Self::Ssa => "ssa",
            Self::Preprocess => "pp",
            Self::Build => "build",
            Self::Check => "check",
        }
    }
}

/// What executes a run's program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    /// badc's SSA interpreter.
    Interp,
    /// A Wasm module the host runs, or the interpreter where the flags need
    /// it or the program does not build for `wasm32-wasi`.
    Auto,
    /// A Wasm module; a program that does not build is an error.
    Wasm,
}

impl Engine {
    /// A debug build must return the module before any user code executes.
    pub fn of_mode(mode: &str) -> Self {
        match mode {
            "run-auto" => Self::Auto,
            "run-wasm" | "debug-wasm" => Self::Wasm,
            _ => Self::Interp,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Interp => "interp",
            Self::Auto => "auto",
            Self::Wasm => "wasm",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinaryKind {
    Exe,
    Shared,
    Obj,
    WinGui,
    WinDriver,
    WinNative,
    EfiApp,
    EfiBoot,
    EfiRuntime,
    EfiRom,
    Freestanding,
    MacosBundle,
}

impl BinaryKind {
    pub fn parse(s: &str) -> Self {
        match s.trim() {
            "shared" | "so" | "dylib" | "dll" => Self::Shared,
            "obj" | "object" | "relocatable" | "o" => Self::Obj,
            "win-gui" | "windows" | "gui" => Self::WinGui,
            "win-driver" | "driver" | "sys" => Self::WinDriver,
            "win-native" | "native" | "nt" => Self::WinNative,
            "efi-app" | "efi_application" | "efi" | "uefi" => Self::EfiApp,
            "efi-boot" | "efi_boot_service_driver" => Self::EfiBoot,
            "efi-runtime" | "efi_runtime_driver" => Self::EfiRuntime,
            "efi-rom" | "efi_rom" => Self::EfiRom,
            "freestanding" | "elf-freestanding" => Self::Freestanding,
            "macos-bundle" | "bundle" => Self::MacosBundle,
            _ => Self::Exe,
        }
    }

    pub fn parse_subsystem(s: &str) -> Option<Self> {
        let key: String = s
            .trim()
            .chars()
            .map(|c| {
                if c == '-' {
                    '_'
                } else {
                    c.to_ascii_lowercase()
                }
            })
            .collect();
        Some(match key.as_str() {
            "console" | "cui" => Self::Exe,
            "windows" | "gui" => Self::WinGui,
            "native" | "nt" => Self::WinNative,
            "driver" => Self::WinDriver,
            "efi_application" | "efi_app" => Self::EfiApp,
            "efi_boot_service_driver" | "efi_boot" => Self::EfiBoot,
            "efi_runtime_driver" | "efi_runtime" => Self::EfiRuntime,
            "efi_rom" => Self::EfiRom,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exe => "exe",
            Self::Shared => "shared",
            Self::Obj => "obj",
            Self::WinGui => "win-gui",
            Self::WinDriver => "win-driver",
            Self::WinNative => "win-native",
            Self::EfiApp => "efi-app",
            Self::EfiBoot => "efi-boot",
            Self::EfiRuntime => "efi-runtime",
            Self::EfiRom => "efi-rom",
            Self::Freestanding => "freestanding",
            Self::MacosBundle => "macos-bundle",
        }
    }

    /// Whether the image has the C library: a driver, a native program, an
    /// EFI image and a freestanding one do not.
    pub fn hosted(self) -> bool {
        !matches!(
            self,
            Self::WinDriver
                | Self::WinNative
                | Self::EfiApp
                | Self::EfiBoot
                | Self::EfiRuntime
                | Self::EfiRom
                | Self::Freestanding
        )
    }

    pub fn pe_subsystem(self) -> Option<badc::Subsystem> {
        match self {
            Self::WinGui => Some(badc::Subsystem::Windows),
            Self::WinDriver => Some(badc::Subsystem::Driver),
            Self::WinNative => Some(badc::Subsystem::Native),
            Self::EfiApp => Some(badc::Subsystem::EfiApplication),
            Self::EfiBoot => Some(badc::Subsystem::EfiBootServiceDriver),
            Self::EfiRuntime => Some(badc::Subsystem::EfiRuntimeDriver),
            Self::EfiRom => Some(badc::Subsystem::EfiRom),
            _ => None,
        }
    }

    pub fn pe_subsystem_pragma(self) -> Option<&'static str> {
        match self {
            Self::WinGui => Some("windows"),
            Self::WinDriver => Some("driver"),
            Self::WinNative => Some("native"),
            Self::EfiApp => Some("efi_application"),
            Self::EfiBoot => Some("efi_boot_service_driver"),
            Self::EfiRuntime => Some("efi_runtime_driver"),
            Self::EfiRom => Some("efi_rom"),
            _ => None,
        }
    }

    pub fn is_pe_only(self) -> bool {
        self.pe_subsystem_pragma().is_some()
    }

    pub fn is_shared(self) -> bool {
        matches!(self, Self::Shared | Self::MacosBundle)
    }

    pub fn validate_target(self, target: Target) -> Result<(), String> {
        if self.is_pe_only() && !target.is_windows() {
            return Err(format!(
                "binary type `{}` requires a Windows PE target (`windows-x64` or `windows-arm64`), not `{}`",
                self.as_str(),
                target.id_str()
            ));
        }
        if self == Self::MacosBundle && target != Target::MacOSAarch64 {
            return Err(format!(
                "binary type `macos-bundle` (`-bundle`) requires target `macos-aarch64`, not `{}`",
                target.id_str()
            ));
        }
        if self == Self::Freestanding && target.binary_format() != BinaryFormat::Elf {
            return Err(format!(
                "binary type `freestanding` (`--freestanding`) requires a Linux ELF target (`linux-x64` or `linux-aarch64`), not `{}`",
                target.id_str()
            ));
        }
        Ok(())
    }
}

/// How the frontends compile a project's Modula-2, C3, Zig, Fortran and Rust
/// files: the CLI's `--m2-dialect=`, `--m2-checks` / `--m2-no-checks`,
/// `--c3-checks` / `--c3-no-checks`, `--zig-no-stdlib`, `--zig-test` and
/// `--zig-mode=`, the Fortran source form, line length, default kinds,
/// `-fimplicit-none` and `-cpp` / `-nocpp`, and `--edition=`, `--rust-test`,
/// `--rust-no-checks`, and `--rust-debug-assertions` /
/// `--rust-no-debug-assertions`.
#[derive(Clone, Copy, Debug)]
pub struct FrontendOptions {
    pub m2_dialect: badc::m2::Dialect,
    pub m2_checks: bool,
    pub c3_checks: bool,
    pub zig_stdlib: bool,
    pub zig_test: bool,
    pub zig_mode: Option<badc::zig::BuildMode>,
    pub fortran_form: Option<badc::fortran::SourceForm>,
    pub fortran_fixed_line_length: Option<usize>,
    pub fortran_default_real_kind: Option<u8>,
    pub fortran_default_int_kind: Option<u8>,
    pub fortran_implicit_none: bool,
    pub fortran_cpp: Option<bool>,
    pub rust_edition: badc::rust::span::Edition,
    pub rust_test: bool,
    pub rust_checks: bool,
    /// Without an option they are on unless the program is optimized.
    pub rust_debug_assertions: Option<bool>,
}

impl Default for FrontendOptions {
    fn default() -> Self {
        Self {
            m2_dialect: badc::m2::Dialect::Iso,
            m2_checks: true,
            c3_checks: true,
            zig_stdlib: true,
            zig_test: false,
            zig_mode: None,
            fortran_form: None,
            fortran_fixed_line_length: None,
            fortran_default_real_kind: None,
            fortran_default_int_kind: None,
            fortran_implicit_none: false,
            fortran_cpp: None,
            rust_edition: Default::default(),
            rust_test: false,
            rust_checks: true,
            rust_debug_assertions: None,
        }
    }
}

/// The languages that take `option`, or `None` for one that goes to every unit
/// or to the link.
fn languages_of(option: &str) -> Option<&'static [UnitKind]> {
    use UnitKind::{AsmWithCpp, C, C3, Fortran, Modula2, Rust, Zig};
    const C_ONLY: &[&str] = &[
        "-std=",
        "-ansi",
        "--gnu",
        "-trigraphs",
        "-ftrigraphs",
        "-fno-trigraphs",
        "-fno-builtin",
        "-fbuiltin",
        "-fwrapv",
        "-fno-wrapv",
        "-fstrict-overflow",
        "-fno-strict-overflow",
        "-fsigned-char",
        "-funsigned-char",
        "-fshort-wchar",
        "-fno-short-wchar",
        "-fms-extensions",
        "-fno-ms-extensions",
        "-ffp-contract=",
        "-ftrivial-auto-var-init=",
        "-fsanitize",
        "-fno-sanitize",
    ];
    const FORTRAN: &[&str] = &[
        "--fortran-",
        "-ffree-form",
        "-ffixed-",
        "-fdefault-",
        "-fimplicit-none",
        "-cpp",
        "-nocpp",
    ];
    let is = |prefixes: &[&str]| prefixes.iter().any(|p| option.starts_with(p));
    if is(C_ONLY) {
        Some(&[C])
    } else if is(&["-D", "-U", "-I", "-iquote", "-isystem"]) {
        Some(&[C, AsmWithCpp, Fortran])
    } else if is(FORTRAN) {
        Some(&[Fortran])
    } else if is(&["--m2-"]) {
        Some(&[Modula2])
    } else if is(&["--c3-"]) {
        Some(&[C3])
    } else if is(&["--zig-"]) {
        Some(&[Zig])
    } else if is(&["--rust-", "--edition="]) {
        Some(&[Rust])
    } else {
        None
    }
}

pub struct ParsedFlags {
    pub target: Target,
    /// A `--target` flag names it.
    pub names_target: bool,
    pub frontend: FrontendOptions,
    pub mode_override: Option<RequestMode>,
    pub binary_kind_override: Option<BinaryKind>,
    pub export_all: bool,
    pub no_pie: bool,
    pub entry_symbol: Option<String>,
    pub track_pointers: bool,
    pub trace: bool,
    pub dump_ssa: bool,
    pub asm_preprocess: bool,
    pub explain: Option<String>,
    pub copts: CompileOptions,
    pub nopts: NativeOptions,
    pub prog_args: Vec<String>,
    /// The `-l<name>` libraries, which the link resolves against what the
    /// target describes: its C library and, on Windows, the system DLLs.
    pub libs: Vec<String>,
    pub language_options: LanguageOptions,
}

/// The options given that only some languages take, with those languages.
pub struct LanguageOptions {
    given: Vec<(String, &'static [UnitKind])>,
    /// The level of the warning for one without effect.
    level: Level,
}

impl LanguageOptions {
    /// A warning for each option that no unit of `kinds` takes.
    pub fn unused(&self, kinds: &[UnitKind]) -> Vec<Diagnostic> {
        let (code, level) = (Code::UNUSED_COMMAND_LINE_ARGUMENT, self.level);
        (self.given.iter())
            .filter(|(_, takers)| {
                level > Level::Ignore && !takers.iter().any(|k| kinds.contains(k))
            })
            .map(|(option, takers)| {
                let names: Vec<&str> = (takers.iter())
                    .map(|kind| match kind {
                        UnitKind::AsmWithCpp => "preprocessed assembly",
                        other => other.language(),
                    })
                    .collect();
                let names = match names.as_slice() {
                    [start @ .., last] if start.len() > 1 => {
                        format!("{}, and {last}", start.join(", "))
                    }
                    _ => names.join(" and "),
                };
                let text = format!("`{option}` has no effect here: it applies to {names} sources");
                Diagnostic::new(code, level, None, text)
            })
            .collect()
    }
}

/// Split a shell-like CLI options string into tokens, honoring single/double
/// quotes and backslash escapes.
pub fn split_shell_words(input: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some('\'') => {
                if c == '\'' {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            Some('"') => {
                if c == '"' {
                    quote = None;
                } else if c == '\\' {
                    if let Some(&next) = chars.peek() {
                        if matches!(next, '"' | '\\' | '$' | '`') {
                            chars.next();
                            cur.push(next);
                        } else {
                            cur.push('\\');
                        }
                    } else {
                        return Err("unterminated escape in command-line options".into());
                    }
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                c if c.is_whitespace() => {
                    if in_word {
                        out.push(core::mem::take(&mut cur));
                        in_word = false;
                    }
                }
                '\'' | '"' => {
                    quote = Some(c);
                    in_word = true;
                }
                '\\' => {
                    in_word = true;
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    } else {
                        return Err("trailing backslash in command-line options".into());
                    }
                }
                _ => {
                    in_word = true;
                    cur.push(c);
                }
            },
            Some(_) => unreachable!(),
        }
    }
    if quote.is_some() {
        return Err("unterminated quote in command-line options".into());
    }
    if in_word {
        out.push(cur);
    }
    Ok(out)
}

fn parse_define(spec: &str) -> Result<(String, String), String> {
    if spec.is_empty() {
        return Err("`-D` requires a macro name".into());
    }
    if let Some((name, val)) = spec.split_once('=') {
        if name.is_empty() {
            return Err("`-D` requires a macro name before `=`".into());
        }
        Ok((name.to_string(), val.to_string()))
    } else {
        Ok((spec.to_string(), "1".to_string()))
    }
}

/// The `-W` family as the command-line driver reads it
/// ([`DiagConfig::apply_option`]), with `-pedantic` and `-pedantic-errors`.
/// A warning gcc or clang defines and badc does not implement is taken.
fn apply_warning_flag(diag: &mut DiagConfig, flag: &str) -> Result<(), String> {
    let effect = match flag {
        "-pedantic" => diag.apply_level("pedantic", flag, Level::Warning),
        "-pedantic-errors" => diag.apply_error("pedantic", flag, true),
        _ => diag.apply_option(flag),
    }?;
    match effect {
        WarningOption::Other => Err(format!("unknown option `{flag}`")),
        WarningOption::Applied | WarningOption::Unimplemented => Ok(()),
    }
}

fn apply_sanitize(san: &mut Sanitize, spec: &str, enable: bool, trap: bool) -> Result<(), String> {
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let bits =
            SanitizerCheck::named(part).ok_or_else(|| format!("unknown sanitizer `{part}`"))?;
        if trap {
            if enable {
                san.trap |= bits;
            } else {
                san.trap &= !bits;
            }
        } else if enable {
            san.enabled |= bits;
        } else {
            san.enabled &= !bits;
        }
    }
    Ok(())
}

/// The directory of a `-I`, `-iquote` or `-isystem` option: a directory of
/// the project, `.` for its root, as the module has no host filesystem.
fn project_include_dir(opt: &str, dir: &str) -> Result<String, String> {
    if dir.trim() == "." {
        return Ok(String::from("."));
    }
    crate::sanitize_project_path(dir)
        .map_err(|_| format!("`{opt} {dir}`: an include directory is a directory of the project"))
}

pub fn parse_cli_flags(
    flags_str: &str,
    default_target: Target,
    epoch_secs: i64,
) -> Result<ParsedFlags, String> {
    let tokens = split_shell_words(flags_str)?;

    let mut target = default_target;
    let mut names_target = false;
    let mut mode_override = None;
    let mut binary_kind_override: Option<BinaryKind> = None;
    let mut export_all = false;
    let mut no_pie = false;
    let mut entry_symbol: Option<String> = None;
    let mut optimize = false;
    let mut track_pointers = false;
    let mut frontend = FrontendOptions::default();
    let mut trace = false;
    let mut dump_ssa = false;
    let mut explain: Option<String> = None;
    let mut syntax_only = false;

    let mut defines: Vec<(String, String)> = Vec::new();
    let mut undefines: Vec<String> = Vec::new();
    let mut diag = DiagConfig::new();
    // On without `-Wall`: an option without effect is otherwise not noticed.
    diag.set_level(Code::UNUSED_COMMAND_LINE_ARGUMENT, Level::Warning);
    let mut language_options = Vec::new();
    let mut std_ver = CStd::default();
    let mut gnu_dialect = false;
    let mut gnu_compat = false;
    let mut ms_ext: Option<bool> = None;
    let mut trigraphs = false;
    let mut freestanding = false;
    let mut no_builtin = false;
    let mut no_builtin_fns: Vec<String> = Vec::new();
    let mut wrapv = false;
    let mut char_signed: Option<bool> = None;
    let mut short_wchar = false;
    let mut fp_contract = FpContract::default();
    let mut auto_var_init = AutoVarInit::default();
    let mut sanitize = Sanitize::default();
    let mut asm_source = false;
    let mut asm_preprocess = false;

    let mut code_model = CodeModel::Small;
    let mut pic_link = true;
    let mut omit_fp: Option<bool> = None;
    let mut strict_align = false;
    let mut no_fp_regs = false;
    let mut jump_tables = true;
    let mut unroll_loops = true;
    let mut vectorize_loops = true;
    let mut vectorize_slp = true;
    let mut inline_cap: Option<u32> = None;
    let mut stack_protector = StackProtector::Off;
    let mut x86_features = X86Features::NONE;
    let mut x86_arch: Option<String> = None;
    let mut x86_ext_ops: Vec<(String, bool)> = Vec::new();
    let mut aarch64_arch: Option<String> = None;
    let mut aarch64_cpu: Option<String> = None;
    let mut prog_args: Vec<String> = Vec::new();
    let mut libs: Vec<String> = Vec::new();
    let mut include_paths: Vec<String> = Vec::new();
    let mut quote_include_paths: Vec<String> = Vec::new();
    let mut isystem_paths: Vec<String> = Vec::new();

    let mut i = 0;
    while i < tokens.len() {
        let arg = tokens[i].as_str();
        i += 1;

        if arg == "--" {
            prog_args.extend(tokens[i..].iter().cloned());
            break;
        }
        if let Some(languages) = languages_of(arg) {
            let separate = matches!(arg, "-D" | "-U" | "-I" | "-iquote" | "-isystem");
            let value = tokens.get(i).filter(|_| separate);
            let option = value.map_or(arg.to_string(), |value| format!("{arg} {value}"));
            if !language_options.iter().any(|(given, _)| *given == option) {
                language_options.push((option, languages));
            }
        }

        if let Some(opt) = ["-I", "-iquote", "-isystem"]
            .into_iter()
            .find(|o| arg.starts_with(o))
        {
            let dir = if arg.len() > opt.len() {
                &arg[opt.len()..]
            } else {
                i += 1;
                tokens
                    .get(i - 1)
                    .ok_or_else(|| format!("`{opt}` requires a directory"))?
            };
            let dir = project_include_dir(opt, dir)?;
            match opt {
                "-I" => include_paths.push(dir),
                "-iquote" => quote_include_paths.push(dir),
                _ => isystem_paths.push(dir),
            }
            continue;
        }

        // Reject host / filesystem / linker flags cleanly.
        if matches!(
            arg,
            "-include"
                | "-o"
                | "-L"
                | "--jit"
                | "--install"
                | "--badc-home"
                | "-MD"
                | "-MMD"
                | "-MF"
                | "-MT"
                | "-MQ"
                | "-M"
                | "-MM"
                | "-J"
        ) || arg.starts_with("-J")
            || arg.starts_with("-L")
            || arg.starts_with("-o")
            || arg.starts_with("-Wl,")
            || arg.starts_with("--badc-home=")
            || arg.starts_with('@')
        {
            return Err(format!(
                "`{arg}` is not available in the browser playground (no host filesystem or external linker)"
            ));
        }

        match arg {
            "-O" | "-O1" | "-O2" | "-O3" | "-Os" | "-Oz" => optimize = true,
            "-O0" => optimize = false,
            "-S" => mode_override = Some(RequestMode::Asm),
            "-fsyntax-only" => syntax_only = true,
            "-E" | "--dump-pp" => mode_override = Some(RequestMode::Preprocess),
            "-c" => binary_kind_override = Some(BinaryKind::Obj),
            "--shared" | "-shared" | "-dynamiclib" => {
                binary_kind_override = Some(BinaryKind::Shared);
            }
            "-bundle" => binary_kind_override = Some(BinaryKind::MacosBundle),
            "--freestanding" => {
                binary_kind_override = Some(BinaryKind::Freestanding);
                freestanding = true;
            }
            "--export-all" => export_all = true,
            "-mwindows" => binary_kind_override = Some(BinaryKind::WinGui),
            "-mconsole" => binary_kind_override = Some(BinaryKind::Exe),
            "--interp" => mode_override = Some(RequestMode::Run),
            "--track-pointers" => track_pointers = true,
            "--m2-checks" => frontend.m2_checks = true,
            "--m2-no-checks" => frontend.m2_checks = false,
            "--c3-checks" => frontend.c3_checks = true,
            "--c3-no-checks" => frontend.c3_checks = false,
            "--zig-no-stdlib" => frontend.zig_stdlib = false,
            "--zig-test" => frontend.zig_test = true,
            "--rust-test" => frontend.rust_test = true,
            "--rust-checks" => frontend.rust_checks = true,
            "--rust-no-checks" => frontend.rust_checks = false,
            "--rust-debug-assertions" => frontend.rust_debug_assertions = Some(true),
            "--rust-no-debug-assertions" => frontend.rust_debug_assertions = Some(false),
            "-ffree-form" | "--fortran-form=free" => {
                frontend.fortran_form = Some(badc::fortran::SourceForm::Free);
            }
            "-ffixed-form" | "--fortran-form=fixed" => {
                let ll = frontend.fortran_fixed_line_length.unwrap_or(72);
                frontend.fortran_form = Some(badc::fortran::SourceForm::Fixed { line_length: ll });
            }
            "-ffixed-line-length-none" | "-ffixed-line-length-0" => {
                frontend.fortran_fixed_line_length = Some(0);
            }
            _ if arg.starts_with("-ffixed-line-length-") => {
                let nstr = &arg["-ffixed-line-length-".len()..];
                let n: usize = nstr
                    .parse()
                    .map_err(|_| format!("invalid line length in `{arg}`"))?;
                frontend.fortran_fixed_line_length = Some(n);
            }
            "-fdefault-real-8" => frontend.fortran_default_real_kind = Some(8),
            "-fdefault-double-8" => {}
            "-fdefault-integer-8" => frontend.fortran_default_int_kind = Some(8),
            "-fimplicit-none" => frontend.fortran_implicit_none = true,
            "-cpp" => frontend.fortran_cpp = Some(true),
            "-nocpp" => frontend.fortran_cpp = Some(false),
            "--trace" => trace = true,
            "--dump-ssa" => dump_ssa = true,
            "--explain" => {
                let sel = tokens
                    .get(i)
                    .ok_or_else(|| "`--explain` requires a diagnostic code or name".to_string())?;
                i += 1;
                explain = Some(sel.clone());
            }
            "--gnu" => {
                gnu_compat = true;
                gnu_dialect = true;
            }
            "-ansi" => {
                std_ver = CStd::from_dialect("c90").unwrap_or_default();
                gnu_dialect = false;
                trigraphs = true;
            }
            "-trigraphs" | "-ftrigraphs" => trigraphs = true,
            "-fno-trigraphs" => trigraphs = false,
            "-ffreestanding" => {
                freestanding = true;
                no_builtin = true;
            }
            "-fhosted" => freestanding = false,
            "-fno-builtin" => no_builtin = true,
            "-fbuiltin" => no_builtin = false,
            "-fwrapv" | "-fno-strict-overflow" => wrapv = true,
            "-fno-wrapv" | "-fstrict-overflow" => wrapv = false,
            "-fsigned-char" => char_signed = Some(true),
            "-funsigned-char" => char_signed = Some(false),
            "-fshort-wchar" => short_wchar = true,
            "-fno-short-wchar" => short_wchar = false,
            "-fms-extensions" => ms_ext = Some(true),
            "-fno-ms-extensions" => ms_ext = Some(false),
            "-fPIC" | "-fpic" | "-fPIE" | "-fpie" => pic_link = true,
            "-pie" => {
                pic_link = true;
                no_pie = false;
            }
            "-no-pie" | "-nopie" => {
                pic_link = false;
                no_pie = true;
            }
            "-fno-pic" | "-fno-PIC" | "-fno-pie" | "-fno-PIE" => pic_link = false,
            "-fomit-frame-pointer" => omit_fp = Some(true),
            "-fno-omit-frame-pointer" => omit_fp = Some(false),
            "-mstrict-align" => strict_align = true,
            "-mno-strict-align" => strict_align = false,
            "-mgeneral-regs-only" | "-mno-sse" => no_fp_regs = true,
            "-fjump-tables" => jump_tables = true,
            "-fno-jump-tables" => jump_tables = false,
            "-funroll-loops" => unroll_loops = true,
            "-fno-unroll-loops" => unroll_loops = false,
            "-ftree-vectorize" | "-fvectorize" => {
                vectorize_loops = true;
                vectorize_slp = true;
            }
            "-fno-tree-vectorize" | "-fno-vectorize" => {
                vectorize_loops = false;
                vectorize_slp = false;
            }
            "-fstack-protector" => stack_protector = StackProtector::Basic,
            "-fstack-protector-strong" => stack_protector = StackProtector::Strong,
            "-fstack-protector-all" => stack_protector = StackProtector::All,
            "-fno-stack-protector" => stack_protector = StackProtector::Off,
            "-g" | "-g0" | "-g1" | "-g2" | "-g3" | "-DNDEBUG" => {
                if arg == "-DNDEBUG" {
                    defines.push(("NDEBUG".into(), "1".into()));
                }
            }
            "-D" => {
                let val = tokens
                    .get(i)
                    .ok_or_else(|| "`-D` requires an argument".to_string())?;
                i += 1;
                defines.push(parse_define(val)?);
            }
            "-U" => {
                let val = tokens
                    .get(i)
                    .ok_or_else(|| "`-U` requires a macro name".to_string())?;
                i += 1;
                undefines.push(val.clone());
            }
            "--target" => {
                let spec = tokens
                    .get(i)
                    .ok_or_else(|| "`--target` requires a target name".to_string())?;
                i += 1;
                names_target = true;
                target = Target::parse(Some(spec.as_str()))
                    .ok_or_else(|| format!("unknown target `{spec}`"))?;
            }
            "--subsystem" => {
                let kind = tokens
                    .get(i)
                    .ok_or_else(|| "`--subsystem` requires a subsystem kind".to_string())?;
                i += 1;
                binary_kind_override = Some(BinaryKind::parse_subsystem(kind).ok_or_else(|| {
                    format!(
                        "unknown `--subsystem` kind `{kind}`; expected console, windows, native, \
                         driver, efi_application, efi_boot_service_driver, efi_runtime_driver, or efi_rom"
                    )
                })?);
            }
            "-l" => {
                let name = tokens.get(i).ok_or("`-l` requires a library name")?;
                i += 1;
                libs.push(name.clone());
            }
            _ if arg.starts_with("-l") => libs.push(String::from(&arg[2..])),
            "--entry" | "-e" => {
                let sym = tokens
                    .get(i)
                    .ok_or_else(|| format!("`{arg}` requires a symbol name"))?;
                i += 1;
                if !is_valid_c_ident(sym) {
                    return Err(format!("invalid entry symbol `{sym}`"));
                }
                entry_symbol = Some(sym.clone());
            }
            "-x" => {
                let lang = tokens
                    .get(i)
                    .ok_or_else(|| "`-x` requires a language (`c` or `assembler`)".to_string())?;
                i += 1;
                match lang.as_str() {
                    "c" | "none" => {
                        asm_source = false;
                        asm_preprocess = false;
                    }
                    "assembler" => {
                        asm_source = true;
                        asm_preprocess = false;
                    }
                    "assembler-with-cpp" => {
                        asm_source = true;
                        asm_preprocess = true;
                    }
                    other => return Err(format!("unsupported `-x {other}`")),
                }
            }
            "-w" | "-pedantic" | "-pedantic-errors" => apply_warning_flag(&mut diag, arg)?,
            _ if arg.starts_with("--target=") => {
                let spec = &arg["--target=".len()..];
                names_target = true;
                target =
                    Target::parse(Some(spec)).ok_or_else(|| format!("unknown target `{spec}`"))?;
            }
            _ if arg.starts_with("--m2-dialect=") => {
                use badc::m2::Dialect;
                frontend.m2_dialect = match &arg["--m2-dialect=".len()..] {
                    "iso" => Dialect::Iso,
                    "pim" => Dialect::Pim,
                    "gm2-iso" => Dialect::Gm2Iso,
                    "gm2-pim" => Dialect::Gm2Pim,
                    other => {
                        return Err(format!(
                            "unknown Modula-2 dialect `{other}` (iso, pim, gm2-iso, gm2-pim)"
                        ));
                    }
                };
            }
            _ if arg.starts_with("--zig-mode=") => {
                use badc::zig::BuildMode;
                frontend.zig_mode = Some(match &arg["--zig-mode=".len()..] {
                    "debug" | "Debug" => BuildMode::Debug,
                    "release-safe" | "ReleaseSafe" => BuildMode::ReleaseSafe,
                    "release-fast" | "ReleaseFast" => BuildMode::ReleaseFast,
                    "release-small" | "ReleaseSmall" => BuildMode::ReleaseSmall,
                    other => {
                        return Err(format!(
                            "unknown Zig mode `{other}` (debug, release-safe, release-fast, release-small)"
                        ));
                    }
                });
            }
            _ if arg.starts_with("--edition=") => {
                let year = &arg["--edition=".len()..];
                let edition = badc::rust::span::Edition::named(year);
                frontend.rust_edition = edition.ok_or_else(|| {
                    format!("unknown Rust edition `{year}` (2015, 2018, 2021, 2024)")
                })?;
            }
            _ if arg.starts_with("--subsystem=") => {
                let kind = &arg["--subsystem=".len()..];
                binary_kind_override = Some(BinaryKind::parse_subsystem(kind).ok_or_else(|| {
                    format!(
                        "unknown `--subsystem` kind `{kind}`; expected console, windows, native, \
                         driver, efi_application, efi_boot_service_driver, efi_runtime_driver, or efi_rom"
                    )
                })?);
            }
            _ if arg.starts_with("--entry=") => {
                let sym = &arg["--entry=".len()..];
                if !is_valid_c_ident(sym) {
                    return Err(format!("invalid entry symbol `{sym}`"));
                }
                entry_symbol = Some(sym.to_string());
            }
            _ if arg.starts_with("-D") => {
                defines.push(parse_define(&arg[2..])?);
            }
            _ if arg.starts_with("-U") => {
                let name = &arg[2..];
                if name.is_empty() {
                    return Err("`-U` requires a macro name".into());
                }
                undefines.push(name.to_string());
            }
            _ if arg.starts_with("-std=") => {
                let dialect = &arg["-std=".len()..];
                std_ver = CStd::from_dialect(dialect)
                    .ok_or_else(|| format!("unknown C standard `{dialect}`"))?;
                gnu_dialect = dialect.starts_with("gnu");
                if !gnu_dialect {
                    trigraphs = !std_ver.c23_keywords();
                }
            }
            _ if arg.starts_with("-W") => {
                apply_warning_flag(&mut diag, arg)?;
            }
            _ if arg.starts_with("-fno-builtin-") => {
                no_builtin_fns.push(arg["-fno-builtin-".len()..].to_string());
            }
            _ if arg.starts_with("-ffp-contract=") => {
                fp_contract = match &arg["-ffp-contract=".len()..] {
                    "off" => FpContract::Off,
                    "on" => FpContract::On,
                    "fast" => FpContract::Fast,
                    other => return Err(format!("unknown `-ffp-contract={other}`")),
                };
            }
            _ if arg.starts_with("-ftrivial-auto-var-init=") => {
                auto_var_init = match &arg["-ftrivial-auto-var-init=".len()..] {
                    "uninitialized" => AutoVarInit::Uninitialized,
                    "zero" => AutoVarInit::Zero,
                    "pattern" => AutoVarInit::Pattern,
                    other => return Err(format!("unknown `-ftrivial-auto-var-init={other}`")),
                };
            }
            _ if arg.starts_with("-fsanitize=") => {
                apply_sanitize(&mut sanitize, &arg["-fsanitize=".len()..], true, false)?;
            }
            _ if arg.starts_with("-fno-sanitize=") => {
                apply_sanitize(&mut sanitize, &arg["-fno-sanitize=".len()..], false, false)?;
            }
            _ if arg.starts_with("-fsanitize-trap=") => {
                apply_sanitize(&mut sanitize, &arg["-fsanitize-trap=".len()..], true, true)?;
            }
            _ if arg == "-fsanitize-trap" => {
                sanitize.trap = u32::MAX;
            }
            _ if arg.starts_with("-mcmodel=") => {
                code_model = match &arg["-mcmodel=".len()..] {
                    "small" => CodeModel::Small,
                    "kernel" => CodeModel::Kernel,
                    other => return Err(format!("unsupported `-mcmodel={other}`")),
                };
            }
            _ if arg.starts_with("--inline-cap=") => {
                let n: u32 = arg["--inline-cap=".len()..]
                    .parse()
                    .map_err(|_| format!("invalid `--inline-cap` value in `{arg}`"))?;
                inline_cap = Some(n);
            }
            _ if arg.starts_with("-march=") => {
                let spec = &arg["-march=".len()..];
                if spec == "native" {
                    return Err("`-march=native` is not available in WebAssembly; pick an explicit architecture (e.g. `-march=x86-64-v3` or `-march=armv8.4-a`)".into());
                }
                if target.is_x86_64() {
                    x86_arch = Some(spec.to_string());
                } else {
                    aarch64_arch = Some(spec.to_string());
                }
            }
            _ if arg.starts_with("-mcpu=") => {
                let spec = &arg["-mcpu=".len()..];
                if target.is_aarch64() {
                    aarch64_cpu = Some(spec.to_string());
                } else {
                    x86_arch = Some(spec.to_string());
                }
            }
            _ if arg.starts_with("-mno-") && target.is_x86_64() => {
                let ext = &arg["-mno-".len()..];
                match X86Features::classify(ext) {
                    X86ExtOption::Known => {
                        x86_ext_ops.push((ext.to_string(), false));
                    }
                    X86ExtOption::Absent => {}
                    X86ExtOption::Unknown => return Err(format!("unknown x86 option `{arg}`")),
                }
            }
            _ if arg.starts_with("-m") && target.is_x86_64() => {
                let ext = &arg[2..];
                match X86Features::classify(ext) {
                    X86ExtOption::Known => {
                        x86_ext_ops.push((ext.to_string(), true));
                    }
                    X86ExtOption::Absent => {}
                    X86ExtOption::Unknown => return Err(format!("unknown option `{arg}`")),
                }
            }
            _ => {
                return Err(format!("unknown or unsupported option `{arg}`"));
            }
        }
    }

    // Resolve target CPU/architecture features.
    if target.is_x86_64() {
        if let Some(cpu) = &x86_arch {
            x86_features = X86Features::for_cpu(cpu)
                .ok_or_else(|| format!("unknown x86-64 CPU/arch `{cpu}` in `-march=`"))?;
        }
        for (ext, on) in &x86_ext_ops {
            if *on {
                x86_features.enable(ext);
            } else {
                x86_features.disable(ext);
            }
        }
    }

    let mut aarch64_features: Option<Aarch64Features> = None;
    if target.is_aarch64() {
        if let Some(spec) = aarch64_arch.as_deref() {
            let mut parts = spec.split('+');
            let base = parts.next().unwrap_or("");
            let mut feats = Aarch64Features::for_arch(base)
                .ok_or_else(|| format!("unknown AArch64 arch `{base}` in `-march=`"))?;
            for modifier in parts {
                feats
                    .apply(modifier)
                    .map_err(|e| format!("invalid AArch64 modifier `+{modifier}`: {e:?}"))?;
            }
            aarch64_features = Some(feats);
        } else if let Some(spec) = aarch64_cpu.as_deref() {
            let mut parts = spec.split('+');
            let base = parts.next().unwrap_or("");
            let mut feats = Aarch64Features::for_cpu(base)
                .ok_or_else(|| format!("unknown AArch64 CPU `{base}` in `-mcpu=`"))?;
            for modifier in parts {
                feats
                    .apply(modifier)
                    .map_err(|e| format!("invalid AArch64 modifier `+{modifier}`: {e:?}"))?;
            }
            aarch64_features = Some(feats);
        }
    }

    if std_ver.pre_c99() {
        diag.pre_c99(true);
    }

    let language_options = LanguageOptions {
        given: language_options,
        level: diag.level(Code::UNUSED_COMMAND_LINE_ARGUMENT),
    };
    let mut copts = CompileOptions::default()
        .with_source_label("playground.c")
        .with_defines(defines)
        .with_undefines(undefines)
        .with_optimize(optimize)
        .with_std(std_ver)
        .with_gnu_dialect(gnu_dialect)
        .with_trigraphs(trigraphs)
        .with_freestanding(freestanding)
        .with_no_builtin(no_builtin)
        .with_no_builtin_fns(no_builtin_fns)
        .with_wrapv(wrapv)
        .with_char_signed(char_signed)
        .with_fp_contract(fp_contract)
        .with_auto_var_init(auto_var_init)
        .with_sanitize(sanitize)
        .with_asm_source(asm_source)
        .with_x86_features(x86_features)
        .with_aarch64_features(aarch64_features)
        .with_translation_time(Some(epoch_secs))
        .with_include_paths(include_paths)
        .with_quote_include_paths(quote_include_paths)
        .with_isystem_paths(isystem_paths)
        .with_diag(diag.clone());

    if gnu_compat {
        copts.gnu = true;
    }
    if short_wchar {
        copts.short_wchar = true;
    }
    if let Some(ms) = ms_ext {
        copts.msvc = ms;
    }

    let mut nopts = NativeOptions::new().with_diag(diag);
    if optimize {
        nopts = nopts.with_optimize();
    }
    if let Some(cap) = inline_cap {
        nopts = nopts.with_inline_cap(cap);
    }
    nopts.code_model = code_model;
    nopts.pic_link = pic_link;
    nopts.omit_frame_pointer = omit_fp;
    nopts.strict_align = strict_align;
    nopts.no_fp_regs = no_fp_regs;
    nopts.jump_tables = jump_tables;
    nopts.unroll_loops = unroll_loops;
    nopts.vectorize_loops = vectorize_loops;
    nopts.vectorize_slp = vectorize_slp;
    nopts.x86_features = x86_features;
    nopts.stack_protect.mode = stack_protector;
    if no_pie {
        nopts.exec_form = ExecForm::Placed;
    }
    // `-E` takes precedence over `-fsyntax-only`, as on the command line.
    if syntax_only && mode_override != Some(RequestMode::Preprocess) {
        mode_override = Some(RequestMode::Check);
    }

    Ok(ParsedFlags {
        libs,
        language_options,
        target,
        names_target,
        frontend,
        mode_override,
        binary_kind_override,
        export_all,
        no_pie,
        entry_symbol,
        track_pointers,
        trace,
        dump_ssa,
        asm_preprocess,
        explain,
        copts,
        nopts,
        prog_args,
    })
}

fn is_valid_c_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
