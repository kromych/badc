/// Top-level mode picked from the argv flag set. Mutual
/// exclusion is enforced once during arg parsing so the rest
/// of `main` can match on a single `Mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Default -- lower to a native executable on disk.
    NativeExecutable,
    /// `--shared` -- lower to a native shared library on
    /// disk. Same writer pipeline as `NativeExecutable` plus
    /// `OutputKind::SharedLibrary`.
    SharedLibrary,
    /// `--interp` -- run under the SSA interpreter (`vm::ssa`),
    /// walking `FunctionSsa` directly via `produce_ssa_funcs`.
    Interp,
    /// `--jit` -- lower in-process and call main directly.
    Jit,
    /// `--list-symbols` -- print the pre-defined symbol table
    /// and exit. Takes no source file.
    ListSymbols,
    /// `--dump-headers` -- print every bundled header (with
    /// file separators) to stdout and exit. Takes no source.
    DumpHeaders,
    /// `--dump-bindings` -- print the target's library bindings, one
    /// `<soname> <symbol>` per line, and exit. Takes no source.
    DumpBindings,
    /// `--dump-c-library` -- print the C library the bundled headers
    /// describe for the target, as `src/badc_codegen/bindings/<target>.txt` records
    /// it, and exit. Takes no source.
    DumpCLibrary,
    /// `--install [<dir>]` -- write every embedded header and the
    /// runtime source under `<dir>` (default `$BADC_HOME`, else
    /// `~/.badc`), recreating the `include/` + `lib/` hierarchy, and
    /// exit. A run that names the tree (`--badc-home`, `$BADC_HOME`)
    /// prefers those on-disk copies over the embedded ones.
    Install,
    /// `--dump-pp` -- run the preprocessor on the input and
    /// print the expanded source to stdout, for inspecting macro
    /// expansion and include resolution.
    DumpPp,
    /// `--ar` -- bundle every input (compiled `.c` plus any
    /// `.o`) into a single `.a` archive named by `-o`. No
    /// linking; the archive is meant to be passed back as
    /// input to a future link.
    BuildArchive,
    /// `--list-diagnostics` -- print the diagnostic catalog and
    /// exit. Takes no source file.
    ListDiagnostics,
    /// `--explain <selector>` -- print one catalog row and exit.
    /// The selector is a name, an alias, or a `B` code.
    Explain,
    /// `--dump-native-link` -- parse a list of native ELF
    /// `.o` files (produced by `-c`), merge them via
    /// `link_native_objects`, and print a summary of the
    /// resulting `MergedNative`: per-section sizes, defined
    /// symbols, and pending import resolutions. No output
    /// file; diagnostic only.
    DumpNativeLink,
}

impl Mode {
    /// Whether this mode writes an object or an image, and so a DWARF
    /// section. The modes that print text or run in process write none,
    /// whatever `-g` asked for.
    pub(crate) fn writes_debug_info(self) -> bool {
        matches!(
            self,
            Mode::NativeExecutable | Mode::SharedLibrary | Mode::BuildArchive
        )
    }

    pub(crate) fn flag_name(self) -> &'static str {
        match self {
            Mode::NativeExecutable => "(default)",
            Mode::SharedLibrary => "--shared",
            Mode::Interp => "--interp",
            Mode::Jit => "--jit",
            Mode::ListSymbols => "--list-symbols",
            Mode::DumpHeaders => "--dump-headers",
            Mode::DumpBindings => "--dump-bindings",
            Mode::DumpCLibrary => "--dump-c-library",
            Mode::Install => "--install",
            Mode::DumpPp => "--dump-pp",
            Mode::BuildArchive => "--ar",
            Mode::ListDiagnostics => "--list-diagnostics",
            Mode::Explain => "--explain",
            Mode::DumpNativeLink => "--dump-native-link",
        }
    }
}

/// The language a positional input's suffix selects. `.i` is C that
/// needs no preprocessing; `.S` and `.sx` are assembler with the
/// preprocessor run first; `.s` is assembler taken verbatim; `.c3` / `.c3i`
/// are C3 sources under the `c3` feature.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceKind {
    C {
        preprocessed: bool,
    },
    Asm {
        preprocess: bool,
    },
    #[cfg(feature = "modula2")]
    Modula2 {
        dialect: Option<badc::m2::Dialect>,
    },
    #[cfg(feature = "hare")]
    Hare,
    #[cfg(feature = "c3")]
    C3 {
        /// A `.c3i` interface file: its declarations name another object's
        /// definitions.
        interface: bool,
    },
    #[cfg(feature = "zig")]
    Zig,
    #[cfg(feature = "rust")]
    Rust,
    #[cfg(feature = "fortran")]
    Fortran {
        form: badc::fortran::SourceForm,
        cpp: bool,
    },
}

impl SourceKind {
    pub(crate) fn of(path: &str) -> Self {
        match std::path::Path::new(path)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
        {
            "i" => SourceKind::C { preprocessed: true },
            "s" => SourceKind::Asm { preprocess: false },
            "S" | "sx" => SourceKind::Asm { preprocess: true },
            #[cfg(feature = "modula2")]
            ext if super::m2::is_modula2_impl_ext(ext) || super::m2::is_modula2_def_ext(ext) => {
                SourceKind::Modula2 { dialect: None }
            }
            #[cfg(feature = "hare")]
            "ha" => SourceKind::Hare,
            #[cfg(feature = "c3")]
            "c3" => SourceKind::C3 { interface: false },
            #[cfg(feature = "c3")]
            "c3i" => SourceKind::C3 { interface: true },
            #[cfg(feature = "zig")]
            "zig" => SourceKind::Zig,
            #[cfg(feature = "rust")]
            "rs" => SourceKind::Rust,
            #[cfg(feature = "fortran")]
            ext if let Some((form, cpp)) = badc::fortran::SourceForm::for_extension(ext) => {
                SourceKind::Fortran { form, cpp }
            }
            _ => SourceKind::C {
                preprocessed: false,
            },
        }
    }

    pub(crate) fn is_asm(self) -> bool {
        matches!(self, SourceKind::Asm { .. })
    }

    pub(crate) fn is_preprocessed(self) -> bool {
        matches!(self, SourceKind::C { preprocessed: true })
    }

    #[cfg(feature = "modula2")]
    pub(crate) fn is_modula2(self) -> bool {
        matches!(self, SourceKind::Modula2 { .. })
    }

    #[cfg(feature = "modula2")]
    pub(crate) fn m2_dialect(self) -> Option<badc::m2::Dialect> {
        match self {
            SourceKind::Modula2 { dialect } => dialect,
            _ => None,
        }
    }

    /// The C preprocessor runs over the source, so `-D` defines a macro there.
    #[cfg(feature = "c3")]
    pub(crate) fn takes_macros(self) -> bool {
        match self {
            SourceKind::C { preprocessed } => !preprocessed,
            SourceKind::Asm { preprocess } => preprocess,
            #[cfg(feature = "fortran")]
            SourceKind::Fortran { cpp, .. } => cpp,
            _ => false,
        }
    }

    #[cfg(feature = "hare")]
    pub(crate) fn is_hare(self) -> bool {
        matches!(self, SourceKind::Hare)
    }

    #[cfg(feature = "c3")]
    pub(crate) fn is_c3(self) -> bool {
        matches!(self, SourceKind::C3 { .. })
    }

    #[cfg(feature = "zig")]
    pub(crate) fn is_zig(self) -> bool {
        matches!(self, SourceKind::Zig)
    }

    #[cfg(feature = "rust")]
    pub(crate) fn is_rust(self) -> bool {
        matches!(self, SourceKind::Rust)
    }

    #[cfg(feature = "fortran")]
    pub(crate) fn is_fortran(self) -> bool {
        matches!(self, SourceKind::Fortran { .. })
    }
}

/// What one accepted `-Wa,` / `-Xassembler` option asks for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssemblerOption {
    /// Selects nothing badc's assembler does differently.
    NoEffect,
    /// `-L` / `--keep-locals`.
    KeepLocals,
}

/// Check one `-Wa,` / `-Xassembler` option against what badc's assembler
/// implements. The accepted set is what its behavior already matches:
///
/// * `--fatal-warnings` -- every construct badc's assembler declines is
///   already an error, so warnings never downgrade a failure.
/// * `-mrelax-relocations=` -- selects the relaxable x86-64 GOT relocation
///   forms, which an assembled unit never produces.
/// * `--noexecstack` / `--no-warn-rwx-segments` -- `.text` is the only
///   executable section an assembled unit gets, and no `PT_GNU_STACK`
///   program header rides a relocatable object.
/// * `-march=` -- a ceiling on the instructions the assembler admits, not
///   a change to how one assembles. badc implements a fixed set and admits
///   each member unconditionally, so a ceiling at or above that set selects
///   nothing. It does not reject an instruction above a lower ceiling.
/// * `-L` / `--keep-locals` -- keeps the local-label temporaries in the
///   object's `.symtab`; see [`badc::NativeOptions::keep_local_labels`].
///
/// Anything else is refused: passing it on is not an option, and accepting
/// it would claim behavior badc does not have.
pub(crate) fn accept_assembler_option(opt: &str) -> Result<AssemblerOption, String> {
    let name = opt.split_once('=').map_or(opt, |(n, _)| n);
    match name {
        "-L" | "--keep-locals" => Ok(AssemblerOption::KeepLocals),
        "--fatal-warnings"
        | "-mrelax-relocations"
        | "--noexecstack"
        | "--no-warn-rwx-segments"
        | "-march" => Ok(AssemblerOption::NoEffect),
        _ => Err(format!("badc: error: unsupported assembler option `{opt}`")),
    }
}

/// Parse an option operand written as a C integer: optional sign, then
/// decimal or `0x`-prefixed hexadecimal.
pub(crate) fn parse_c_integer(spec: &str) -> Option<i32> {
    let (neg, body) = match spec.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, spec.strip_prefix('+').unwrap_or(spec)),
    };
    let magnitude = match body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(hex, 16).ok()?,
        None => body.parse::<i64>().ok()?,
    };
    i32::try_from(if neg { -magnitude } else { magnitude }).ok()
}
