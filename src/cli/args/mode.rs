//! Driver modes, input languages and GCC compatibility options.

use super::{Args, Mode, ParseError, Parser, PathBuf, USAGE, operand, parse_jobs, positive};

impl Parser {
    /// Claim the output mode. At most one mode-picking flag may appear;
    /// the diagnostic names both.
    pub(super) fn claim(&mut self, picked: Mode) -> Result<(), ParseError> {
        let flag = picked.flag_name();
        if let Some((existing, existing_flag)) = self.mode {
            return Err(ParseError::plain(format!(
                "badc: {flag} can't be combined with {existing_flag} -- both pick an \
                 output mode (Mode::{picked:?} vs Mode::{existing:?}). See --help."
            )));
        }
        self.mode = Some((picked, flag));
        Ok(())
    }

    /// Output mode, driver behavior, and the flags that shape the whole
    /// run rather than one phase.
    /// gcc options badc takes without a setting of its own. A request
    /// badc's output already satisfies is silent; an optimization request it
    /// does not follow is reported as `ignored-optimization-argument`, and
    /// instrumentation it does not emit as `unsupported-option`, an error
    /// `-Wno-error=unsupported-option` lowers so the unit builds without it.
    pub(super) fn gcc_option(&mut self, arg: &str) -> Result<bool, ParseError> {
        use badc::diag::Code;
        let (name, value) = arg.split_once('=').unwrap_or((arg, ""));
        let not_applied = |code, why: &str| Some((code, format!("`{arg}` is not applied: {why}")));
        let report = match name {
            // badc emits no common symbol and no `-fstack-check` probe,
            // invents no store, keeps every null check, and writes one text
            // and one data section per object.
            "-fno-common"
            | "-fno-stack-check"
            | "-fno-allow-store-data-races"
            | "-fno-delete-null-pointer-checks"
            | "-fno-function-sections"
            | "-fno-data-sections" => None,
            // Passes badc does not run: global CSE, loop-invariant motion,
            // code hoisting, IPA cloning, partial inlining and instruction
            // scheduling; its inliner weighs no call count.
            "-fno-gcse"
            | "-fno-tree-loop-im"
            | "-fno-code-hoisting"
            | "-fno-ipa-cp-clone"
            | "-fno-partial-inlining"
            | "-fno-schedule-insns"
            | "-fno-schedule-insns2"
            | "-fsched-pressure"
            | "-fno-inline-functions-called-once" => None,
            // badc writes one DWARF form per construct.
            "-fno-var-tracking"
            | "-femit-struct-debug-baseonly"
            | "-femit-struct-debug-detailed" => None,
            // Padding badc does not emit; an alignment of 1 asks for none.
            "-falign-jumps" | "-falign-loops" | "-falign-labels" => {
                match value.split(':').next().map(str::parse::<u32>) {
                    Some(Ok(0 | 1)) => None,
                    Some(Err(_)) if arg.contains('=') => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `{arg}` takes an alignment in bytes"
                        )));
                    }
                    _ => not_applied(
                        Code::IGNORED_OPTIMIZATION_ARGUMENT,
                        "badc pads no branch target",
                    ),
                }
            }
            "-fno-reorder-blocks" => not_applied(
                Code::IGNORED_OPTIMIZATION_ARGUMENT,
                "badc's block layout reorders blocks",
            ),
            "-fprofile-arcs"
            | "-ftest-coverage"
            | "-fprofile-update"
            | "-fsanitize-coverage"
            | "-fasan-shadow-offset" => not_applied(
                Code::UNSUPPORTED_OPTION,
                "badc does not emit this instrumentation",
            ),
            "-fzero-call-used-regs" => match value {
                "used-gpr" | "skip" => {
                    self.codegen.hardening.zero_call_used_gprs = value == "used-gpr";
                    None
                }
                _ => not_applied(
                    Code::UNSUPPORTED_OPTION,
                    "badc supports `used-gpr` and `skip`",
                ),
            },
            // How a diagnostic is presented: its color, which follows the
            // option, and its layout and annotations, of which badc has
            // one form, in text.
            "-fdiagnostics-color" | "-fno-diagnostics-color" => {
                self.color = match (name, value) {
                    ("-fno-diagnostics-color", "") | (_, "never") => Some(false),
                    ("-fdiagnostics-color", "" | "always") => Some(true),
                    (_, "auto") => None,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `{arg}` takes `always`, `never` or `auto`"
                        )));
                    }
                };
                None
            }
            "-fdiagnostics-format" if value != "text" => not_applied(
                Code::UNSUPPORTED_OPTION,
                "badc writes its diagnostics as text",
            ),
            _ if name == "-fmessage-length"
                || name.starts_with("-fdiagnostics-")
                || name.starts_with("-fno-diagnostics-") =>
            {
                None
            }
            _ => return Ok(false),
        };
        self.unapplied.extend(report);
        Ok(true)
    }

    pub(super) fn mode_option(
        &mut self,
        arg: &str,
        iter: &mut Args<'_>,
    ) -> Result<bool, ParseError> {
        match arg {
            "--interp" => self.claim(Mode::Interp)?,
            "--track-pointers" => self.track_pointers = true,
            "--trace" => self.trace = true,
            "--list-symbols" => self.claim(Mode::ListSymbols)?,
            "--dump-headers" => self.claim(Mode::DumpHeaders)?,
            "--dump-bindings" => self.claim(Mode::DumpBindings)?,
            "--dump-c-library" => self.claim(Mode::DumpCLibrary)?,
            // `--install [<dir>]`: the optional destination is the first
            // positional token; a bare `--install` defaults to $BADC_HOME,
            // else ~/.badc.
            "--install" => self.claim(Mode::Install)?,
            // `--badc-home=<dir>` names the installed tree a build reads;
            // an empty operand withdraws `$BADC_HOME`.
            "--badc-home" => {
                self.badc_home = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: --badc-home requires a directory",
                )?));
            }
            s if s.starts_with("--badc-home=") => {
                self.badc_home = Some(PathBuf::from(&s["--badc-home=".len()..]));
            }
            // `--sysroot=<dir>` and clang's `-isysroot <dir>` name the
            // target's root; an empty operand withdraws `$SDKROOT`.
            "--sysroot" | "-isysroot" => {
                self.sysroot = Some(PathBuf::from(operand(
                    iter,
                    &format!("badc: error: {arg} requires a directory"),
                )?));
            }
            s if s.starts_with("--sysroot=") => {
                self.sysroot = Some(PathBuf::from(&s["--sysroot=".len()..]));
            }
            "--target" | "-target" => {
                self.target_spec = Some(operand(
                    iter,
                    &format!("badc: error: {arg} requires a target"),
                )?);
            }
            "--dump-pp" | "-E" => self.claim(Mode::DumpPp)?,
            s if s.starts_with("-print-file-name=") => {
                self.print_file_name = Some(s["-print-file-name=".len()..].to_string());
            }
            "--emit-runtime-sets" => {
                self.emit_runtime_sets = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: --emit-runtime-sets requires a directory",
                )?));
            }
            "--verify-runtime-sets" => self.verify_runtime_sets = true,
            s if s.starts_with("--emit-runtime-sets=") => {
                self.emit_runtime_sets = Some(PathBuf::from(&s["--emit-runtime-sets=".len()..]));
            }
            "--jit" => self.claim(Mode::Jit)?,
            "--shared" | "-shared" => self.claim(Mode::SharedLibrary)?,
            "--ar" | "--archive" => self.claim(Mode::BuildArchive)?,
            "--dump-native-link" => self.claim(Mode::DumpNativeLink)?,
            "--list-diagnostics" => self.claim(Mode::ListDiagnostics)?,
            "--explain" => {
                self.claim(Mode::Explain)?;
                self.explain = Some(operand(
                    iter,
                    "badc: error: --explain requires a diagnostic name, alias or `B` code",
                )?);
            }
            s if s.starts_with("--explain=") => {
                self.claim(Mode::Explain)?;
                self.explain = Some(s["--explain=".len()..].to_string());
            }
            // `-c` emits one relocatable object per source instead of
            // linking through to a native binary.
            "-c" | "--compile-only" => self.compile_only = true,
            // `-S` compiles as `-c` does and writes the object's assembly
            // listing; ld's `-S` is `-Wl,-S` or `--strip-debug` here.
            "-S" => {
                self.compile_only = true;
                self.assembly = true;
            }
            "-fsyntax-only" => self.syntax_only = true,
            "--dump-records" => self.dump_records = true,
            "--dump-prototypes" => {
                self.dump_prototypes = true;
                self.front.prototypes = true;
            }
            "--dump-enumerators" => self.dump_enumerators = true,
            "--freestanding" => self.freestanding = true,
            "--dump-ssa" => self.codegen.dump_ssa = true,
            "--verify-ssa" => self.codegen.verify_ssa = true,
            // Silence informational output; errors and warnings stay.
            "-q" | "--quiet" => self.quiet = true,
            "-h" | "--help" => self.print = Some(USAGE),
            // gcc's `-v` reports the version and goes on with the build;
            // with no input it is all the run does. `--version` is.
            "-v" => self.verbose = true,
            "--version" => self.print = Some(badc::BUILD_INFO),
            "-o" => {
                self.output_path = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: -o requires a path argument",
                )?));
            }
            s if s.starts_with("--inline-cap=") => {
                let body = &s["--inline-cap=".len()..];
                self.codegen.inline_cap = body.parse::<u32>().map_err(|_| {
                    ParseError::diag("badc: error: --inline-cap=N requires a non-negative integer")
                })?;
            }
            // Build parallelism. `--jobs N` / `--jobs=N` / `-j N` / `-jN`
            // set N; the driver runs up to N compile workers. The
            // attached `-jN` form only matches an all-digit suffix so an
            // unknown `-jXXX` flag still reports as unknown.
            "--jobs" | "-j" => {
                let n = operand(
                    iter,
                    "badc: error: --jobs (-j) requires a positive integer N",
                )?;
                self.jobs = Some(parse_jobs(&n)?);
            }
            s if s.starts_with("--jobs=") => {
                self.jobs = Some(parse_jobs(&s["--jobs=".len()..])?);
            }
            "--backend-threads" => {
                let n = operand(
                    iter,
                    "badc: error: --backend-threads requires a positive integer N",
                )?;
                self.backend_threads = Some(positive("--backend-threads", &n)?);
            }
            s if s.starts_with("--backend-threads=") => {
                let n = &s["--backend-threads=".len()..];
                self.backend_threads = Some(positive("--backend-threads", n)?);
            }
            s if s.starts_with("-j")
                && s.len() > 2
                && s[2..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                self.jobs = Some(parse_jobs(&s[2..])?);
            }
            // Register-allocator pressure caps, gated behind the
            // `codegen_test` feature. Each truncates one allocator bank
            // to N entries. The value reaches the allocator through the
            // environment variable it reads.
            #[cfg(feature = "codegen_test")]
            s if s.starts_with("--max-gpr=") || s.starts_with("--max-fpr=") => {
                let (flag, var) = if s.starts_with("--max-gpr=") {
                    ("--max-gpr=", "BADC_MAX_GPR")
                } else {
                    ("--max-fpr=", "BADC_MAX_FPR")
                };
                match s[flag.len()..].parse::<usize>() {
                    Ok(n) if n >= 1 => self.pressure_caps.push((var, n.to_string())),
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: {flag}N requires an integer >= 1"
                        )));
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
