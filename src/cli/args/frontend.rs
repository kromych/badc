//! Preprocessor, language and assembler options.

#[cfg(feature = "zig")]
use super::ZigModuleArg;
use super::{
    Args, AssemblerOption, DepKind, ParseError, Parser, accept_assembler_option, gnuc_version,
    operand, sanitize_option, source_language,
};

impl Parser {
    /// Preprocessor and language-dialect options.
    pub(super) fn preprocess_option(
        &mut self,
        arg: &str,
        iter: &mut Args<'_>,
    ) -> Result<bool, ParseError> {
        if arg == "-arch" {
            self.arch = Some(operand(iter, "badc: error: -arch requires a name")?);
            return Ok(true);
        }
        if let Some(joined) = arg.strip_prefix("-x") {
            let name = match joined {
                "" => operand(iter, "badc: error: -x requires a language")?,
                _ => joined.to_string(),
            };
            self.language = source_language(&name)?;
            return Ok(true);
        }
        let front = &mut self.front;
        match arg {
            // `-pthread`; the threads live in the target's C library as badc
            // describes it, so the link adds no library.
            "-pthread" => front.defines.push(("_REENTRANT".into(), "1".into())),
            "-dM" => front.dump_macros = true,
            "-D" => {
                let s = operand(iter, "badc: error: -D requires NAME[=VALUE]")?;
                match s.split_once('=') {
                    Some((name, body)) => front.defines.push((name.to_string(), body.to_string())),
                    None => front.defines.push((s, String::from("1"))),
                }
            }
            s if s.starts_with("-D") && s.len() > 2 => {
                let body = &s[2..];
                match body.split_once('=') {
                    Some((name, body)) => front.defines.push((name.to_string(), body.to_string())),
                    None => front.defines.push((body.to_string(), String::from("1"))),
                }
            }
            "-U" => front
                .undefines
                .push(operand(iter, "badc: error: -U requires a NAME")?),
            s if s.starts_with("-U") && s.len() > 2 => front.undefines.push(s[2..].to_string()),
            // A driver -F applies to both phases. A linker-only -Wl,-F
            // goes straight to link_option and leaves header lookup alone.
            s if s.starts_with("-F") => {
                let dir = match &s[2..] {
                    "" => operand(iter, "badc: error: -F requires a directory")?,
                    dir => dir.to_string(),
                };
                front.framework_include_paths.push(dir.clone());
                self.link.framework_paths.push(dir);
            }
            "-I" => front
                .include_paths
                .push(operand(iter, "badc: error: -I requires a path argument")?),
            s if s.starts_with("-I") && s.len() > 2 => {
                front.include_paths.push(s[2..].to_string());
            }
            // -iquote DIR: a search path for `#include "..."` only,
            // probed after the including file's directory and
            // before the -I paths.
            "-iquote" => front.quote_include_paths.push(operand(
                iter,
                "badc: error: -iquote requires a path argument",
            )?),
            s if s.starts_with("-iquote") && s.len() > 7 => {
                front.quote_include_paths.push(s[7..].to_string());
            }
            // --embed-dir DIR: a search path for `#embed`.
            "--embed-dir" => front.embed_paths.push(operand(
                iter,
                "badc: error: --embed-dir requires a path argument",
            )?),
            s if s.starts_with("--embed-dir=") => {
                front
                    .embed_paths
                    .push(s["--embed-dir=".len()..].to_string());
            }
            // -isystem DIR: a directory of system headers, probed after
            // the -I paths and before the bundled headers.
            "-isystem" => front.isystem_paths.push(operand(
                iter,
                "badc: error: -isystem requires a path argument",
            )?),
            s if s.starts_with("-isystem") && s.len() > 8 => {
                front.isystem_paths.push(s[8..].to_string());
            }
            // -include FILE: splice the named header in front of the
            // source. Repeatable; later flags expand top-to-bottom.
            "-include" => front.force_includes.push(operand(
                iter,
                "badc: error: -include requires a header name",
            )?),
            "-H" | "--show-includes" => front.show_includes = true,
            // The `-M` family -- make-syntax dependency output. `-M` /
            // `-MM` write the rule and compile nothing; `-MD` / `-MMD`
            // write it beside the normal output. The `MM` spellings drop
            // system headers. Later flags win.
            "-M" | "-MM" | "-MD" | "-MMD" => {
                self.dep.kind = Some(if arg == "-M" || arg == "-MM" {
                    DepKind::Only
                } else {
                    DepKind::WithOutput
                });
                self.dep.system = arg == "-M" || arg == "-MD";
                // The compile-too spellings name the rule after `-o`, as
                // an injected `-MQ <object>` would.
                self.dep.target_from_output = matches!(arg, "-MD" | "-MMD");
            }
            "-MP" => self.dep.phony = true,
            "-MF" | "-MT" | "-MQ" => {
                let v = operand(iter, &format!("badc: error: {arg} requires an argument"))?;
                match arg {
                    "-MF" => self.dep.file = Some(v),
                    // `-MT` takes the target verbatim; `-MQ` quotes it
                    // for make.
                    "-MT" => self.dep.targets.push(v),
                    _ => self.dep.targets.push(badc::dep_escape(&v)),
                }
            }
            // A `-Wp,` payload's comma-separated pieces go to the
            // preprocessor. There `-MD` / `-MMD` take the output path as
            // an operand. Reaching the preprocessor directly means no
            // `-o`-derived rule name applies, so the rule keeps the
            // source-derived default.
            s if s.starts_with("-Wp,") => {
                let mut parts = s["-Wp,".len()..].split(',');
                while let Some(part) = parts.next() {
                    match part {
                        "-MD" | "-MMD" => match parts.next() {
                            Some(path) => {
                                self.dep.kind = Some(DepKind::WithOutput);
                                self.dep.system = part == "-MD";
                                self.dep.file = Some(path.to_string());
                                self.dep.target_from_output = false;
                            }
                            None => {
                                return Err(ParseError::diag(format!(
                                    "badc: error: `-Wp,{part}` requires a file operand"
                                )));
                            }
                        },
                        "-MP" => self.dep.phony = true,
                        _ => {
                            return Err(ParseError::diag(format!(
                                "badc: error: unsupported preprocessor option `{part}` in `{s}`"
                            )));
                        }
                    }
                }
            }
            // Define the GCC identity macros (`__GNUC__`, `__VERSION__`,
            // `__extension__`, ...). Off by default: badc implements most
            // but not all of the GNU C surface, so code that gates a
            // feature badc lacks on `__GNUC__` keeps compiling unless
            // this is requested.
            "--gnu" => front.gnu = true,
            // clang's `-fgnuc-version=`: the GNU C version the identity
            // macros claim, which turns the identity on; `0` turns it off.
            s if s.starts_with("-fgnuc-version=") => {
                let spec = &s["-fgnuc-version=".len()..];
                let version = gnuc_version(spec).ok_or_else(|| {
                    ParseError::diag(format!(
                        "badc: error: `{spec}` is not a version (-fgnuc-version=major[.minor[.patch]])"
                    ))
                })?;
                front.gnu = version != [0, 0, 0];
                front.gnuc_version = front.gnu.then_some(version);
            }
            // Trigraph replacement (C17 5.2.1.1); otherwise an ISO dialect
            // before C23, which removed them, turns it on.
            "-trigraphs" | "-ftrigraphs" => front.trigraphs = Some(true),
            "-fno-trigraphs" => front.trigraphs = Some(false),
            // The MSVC identity: `_MSC_VER` and the rest, `__STDC__` left
            // undefined as cl leaves it.
            "--msvc" => front.msvc = true,
            // `-fgnu89-inline`: make the GNU89 inline linkage model the
            // unit default in place of C99's.
            "-fgnu89-inline" => front.gnu89_inline = Some(true),
            // In C, the option enables the unnamed members of a tagged or
            // typedef'd structure or union type, which badc takes with or
            // without it.
            "-fms-extensions" => {}
            "-fno-gnu89-inline" => front.gnu89_inline = Some(false),
            // gcc `-fstrict-flex-arrays[=N]`: which trailing array members
            // `__builtin_object_size` treats as unbounded. The bare form
            // is level 3.
            "-fstrict-flex-arrays" => front.strict_flex_arrays = 3,
            s if s.starts_with("-fstrict-flex-arrays=") => {
                let spec = &s["-fstrict-flex-arrays=".len()..];
                front.strict_flex_arrays = match spec.parse::<u8>() {
                    Ok(n) if n <= 3 => n,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-fstrict-flex-arrays=` takes a level \
                             0..=3, got `{spec}`"
                        )));
                    }
                };
            }
            // `-fshort-wchar`: `wchar_t` becomes an unsigned 16-bit type
            // on every target. It changes the layout of every object
            // holding a `wchar_t` or a wide literal, so it reaches the
            // front end rather than being dropped as a no-op.
            // The deployment target: the predefined version macros and the
            // minimum `LC_BUILD_VERSION` records follow it.
            s if s.starts_with("-mmacosx-version-min=")
                || s.starts_with("-mmacos-version-min=") =>
            {
                let version = &s[s.find('=').unwrap_or(0) + 1..];
                let Some(v) = super::super::paths::nibble_version(version) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: invalid version number in '{s}'"
                    )));
                };
                front.macos_min = Some(v);
                self.macos_min_flag = Some(s.to_string());
            }
            "-fshort-wchar" => front.short_wchar = true,
            "-fno-short-wchar" => front.short_wchar = false,
            // `-ftrivial-auto-var-init=`: the front end supplies the
            // initializer, so every output mode carries it.
            s if s.starts_with("-ftrivial-auto-var-init=") => {
                let spec = &s["-ftrivial-auto-var-init=".len()..];
                front.auto_var_init = match spec {
                    "uninitialized" => badc::AutoVarInit::Uninitialized,
                    "zero" => badc::AutoVarInit::Zero,
                    "pattern" => badc::AutoVarInit::Pattern,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{spec}` to \
                             `-ftrivial-auto-var-init=` (supported: uninitialized, \
                             zero, pattern)"
                        )));
                    }
                };
            }
            // gcc `-fzero-init-padding-bits=`: measured on all three
            // targets at both optimization levels, a partially initialized
            // automatic struct or union has zero padding whichever value
            // is named, since the whole object is zero-filled before its
            // members are stored. The argument is checked and nothing
            // changes.
            s if s.starts_with("-fzero-init-padding-bits=") => {
                let spec = &s["-fzero-init-padding-bits=".len()..];
                if !matches!(spec, "standard" | "unions" | "all") {
                    return Err(ParseError::diag(format!(
                        "badc: error: unsupported argument `{spec}` to \
                         `-fzero-init-padding-bits=` (supported: standard, unions, all)"
                    )));
                }
            }
            // `-fsigned-char` / `-funsigned-char`: C99 6.2.5p15 leaves
            // plain `char`'s signedness to the implementation, and each
            // selects one over the target default. It changes every
            // `char`-to-`int` conversion, so it reaches the front end
            // rather than being dropped.
            "-fsigned-char" | "-fno-unsigned-char" => front.char_signed = Some(true),
            "-funsigned-char" | "-fno-signed-char" => front.char_signed = Some(false),
            // The signed-overflow pair, the last one given winning:
            // `-fno-strict-overflow` means `-fwrapv -fwrapv-pointer`, and
            // badc derives nothing from pointer overflow (C99 6.5p5).
            "-fwrapv" | "-fno-strict-overflow" => front.wrapv = true,
            "-fno-wrapv" | "-fstrict-overflow" => front.wrapv = false,
            s if s.starts_with("-fsanitize")
                || s.starts_with("-fno-sanitize")
                || s == "-fsanitize-undefined-trap-on-error" =>
            {
                let absent = sanitize_option(
                    &mut front.sanitize,
                    &mut self.codegen.hardening.shadow_call_stack,
                    s,
                )?;
                self.unapplied.extend(absent.into_iter().map(|name| {
                    let text = format!("`{s}`: badc does not emit `{name}` instrumentation");
                    (badc::diag::Code::UNSUPPORTED_OPTION, text)
                }));
            }
            s if s.starts_with("-fvisibility=") => {
                let spec = &s["-fvisibility=".len()..];
                front.default_visibility =
                    badc::SymVisibility::from_gcc_name(spec).ok_or_else(|| {
                        ParseError::diag(format!(
                            "badc: error: unrecognized visibility value `{spec}` (default, hidden, \
                         protected or internal)"
                        ))
                    })?;
            }
            // `-ffp-contract=`: where `-O` contracts a product with the add
            // or subtract using it (C99 6.5p8).
            s if s.starts_with("-ffp-contract=") => {
                front.fp_contract = match &s["-ffp-contract=".len()..] {
                    "off" => badc::FpContract::Off,
                    "on" => badc::FpContract::On,
                    "fast" => badc::FpContract::Fast,
                    spec => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{spec}` to `-ffp-contract=` \
                             (supported: off, on, fast)"
                        )));
                    }
                };
            }
            // badc makes no type-based aliasing assumption (C17 6.5p7) and
            // has no `-ffast-math`; `-fno-fast-math` withdraws an earlier
            // `-ffp-contract=fast`.
            "-fno-strict-aliasing" => {}
            "-fno-fast-math" => {
                if front.fp_contract == badc::FpContract::Fast {
                    front.fp_contract = badc::FpContract::On;
                }
            }
            // `-fno-builtin`: a call spelled with a library function's own
            // name is an ordinary call the compiler may not fold; the
            // `__builtin_` spellings are unaffected. `-ffreestanding`
            // (`-fno-hosted`) implies it and makes the implementation
            // freestanding; `-fhosted` (`-fno-freestanding`) undoes both.
            "-fno-builtin" => front.no_builtin = true,
            "-fbuiltin" => front.no_builtin = false,
            "-ffreestanding" | "-fno-hosted" => {
                front.freestanding = true;
                front.no_builtin = true;
            }
            "-fhosted" | "-fno-freestanding" => {
                front.freestanding = false;
                front.no_builtin = false;
            }
            s if s.starts_with("-fno-builtin-") => {
                front
                    .no_builtin_fns
                    .push(s["-fno-builtin-".len()..].to_string());
            }
            s if s.starts_with("-finline-stringops") || s.starts_with("-fno-inline-stringops") => {
                let (flag, list) = s.split_once('=').unwrap_or((s, ""));
                let mut named = badc::InlineStringOps::default();
                for name in list.split(',').filter(|n| !n.is_empty()) {
                    named = named.with(badc::InlineStringOps::named(name).ok_or_else(|| {
                        ParseError::diag(format!(
                            "badc: error: `{s}`: `{name}` is none of {}",
                            badc::InlineStringOps::NAMES.join(", ")
                        ))
                    })?);
                }
                if list.is_empty() {
                    named = badc::InlineStringOps::ALL;
                }
                front.inline_stringops = match flag {
                    "-finline-stringops" => front.inline_stringops.with(named),
                    "-fno-inline-stringops" => front.inline_stringops.without(named),
                    _ => return Err(ParseError::plain(format!("badc: unknown option `{s}`"))),
                };
            }
            // gcc's `-flax-vector-conversions` lets any two vector types of
            // one size convert; clang's `=integer` only two integer ones.
            "-flax-vector-conversions" | "-flax-vector-conversions=all" => {
                front.lax_vectors = Some(badc::LaxVectors::All);
            }
            "-flax-vector-conversions=integer" => {
                front.lax_vectors = Some(badc::LaxVectors::Integer);
            }
            "-fno-lax-vector-conversions" | "-flax-vector-conversions=none" => {
                front.lax_vectors = Some(badc::LaxVectors::None);
            }
            // `-nostdinc`: the bundled headers leave the `#include`
            // search, so a name no `-I` / `-iquote` path carries is an
            // error rather than a bind to badc's bundled libc. clang's
            // `-nostdlibinc` keeps the compiler's own.
            "-nostdinc" => front.nostdinc = true,
            "-nostdlibinc" => front.nostdlibinc = true,
            // `-P`: `-E` prints no line markers, for inputs that are not C
            // (linker scripts, generated headers). Without `-E` it has no
            // effect.
            "-P" => front.no_line_markers = true,
            // `-std=<dialect>`: the edition, which sets `__STDC_VERSION__`
            // and the C23 keywords, and the GNU dialect, which suppresses
            // `__STRICT_ANSI__`; the GNU extensions stay available either
            // way. Any other name is rejected, since a caller
            // that misspells the dialect gets another one.
            s if s.starts_with("-std=") => {
                let dialect = &s["-std=".len()..];
                let Some(std) = badc::CStd::from_dialect(dialect) else {
                    return Err(ParseError::plain(format!(
                        "badc: error: unknown C dialect `{dialect}` (-std=)"
                    )));
                };
                front.std = std;
                front.gnu_dialect = dialect.starts_with("gnu");
                front.iso_dialect = !front.gnu_dialect;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    #[cfg(feature = "c3")]
    pub(super) fn c3_option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        let front = &mut self.front;
        match arg {
            "--c3-no-stdlib" => front.c3_no_stdlib = true,
            "--c3-stdlib" => {
                front.c3_stdlib = Some(operand(
                    iter,
                    "badc: error: --c3-stdlib requires a directory path",
                )?);
            }
            s if s.starts_with("--c3-stdlib=") => {
                front.c3_stdlib = Some(s["--c3-stdlib=".len()..].to_string());
            }
            "--c3-lib" => {
                front.c3_libs.push(operand(
                    iter,
                    "badc: error: --c3-lib requires a library path",
                )?);
            }
            s if s.starts_with("--c3-lib=") => {
                front.c3_libs.push(s["--c3-lib=".len()..].to_string());
            }
            "--c3-project" => {
                front.c3_project = Some(operand(
                    iter,
                    "badc: error: --c3-project requires a directory or project.json path",
                )?);
            }
            s if s.starts_with("--c3-project=") => {
                front.c3_project = Some(s["--c3-project=".len()..].to_string());
            }
            "--c3-target" => {
                front.c3_target = Some(operand(
                    iter,
                    "badc: error: --c3-target requires a target name",
                )?);
            }
            s if s.starts_with("--c3-target=") => {
                front.c3_target = Some(s["--c3-target=".len()..].to_string());
            }
            "--c3-checks" => front.c3_no_checks = false,
            "--c3-no-checks" => front.c3_no_checks = true,
            "--c3-test" => front.c3_test = true,
            "--compiler-rt-module" => {
                front.c3_compiler_rt_module = Some(operand(
                    iter,
                    "badc: error: --compiler-rt-module requires a module name",
                )?);
            }
            s if s.starts_with("--compiler-rt-module=") => {
                front.c3_compiler_rt_module = Some(s["--compiler-rt-module=".len()..].to_string());
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    #[cfg(not(feature = "c3"))]
    pub(super) fn c3_option(&mut self, _: &str, _: &mut Args<'_>) -> Result<bool, ParseError> {
        Ok(false)
    }

    #[cfg(feature = "zig")]
    pub(super) fn zig_option(
        &mut self,
        arg: &str,
        iter: &mut Args<'_>,
    ) -> Result<bool, ParseError> {
        let front = &mut self.front;
        match arg {
            "--zig-no-stdlib" => front.zig_no_stdlib = true,
            "--zig-std" => {
                front.zig_std = Some(operand(
                    iter,
                    "badc: error: --zig-std requires a directory path",
                )?);
            }
            s if s.starts_with("--zig-std=") => {
                front.zig_std = Some(s["--zig-std=".len()..].to_string());
            }
            "--zig-dep" | "--zig-module" => {
                let missing = format!("badc: error: {arg} requires <name>=<path>");
                let spec = operand(iter, &missing)?;
                front.zig_modules.push(ZigModuleArg::parse(arg, &spec)?);
            }
            s if s.starts_with("--zig-dep=") || s.starts_with("--zig-module=") => {
                let (flag, spec) = s.split_once('=').unwrap_or((s, ""));
                front.zig_modules.push(ZigModuleArg::parse(flag, spec)?);
            }
            "--zig-test" => front.zig_test = true,
            "--zig-translate-c" => front.zig_translate_c = true,
            "--zig-test-filter" => {
                front.zig_test_filter = Some(operand(
                    iter,
                    "badc: error: --zig-test-filter requires a pattern",
                )?);
            }
            s if s.starts_with("--zig-test-filter=") => {
                front.zig_test_filter = Some(s["--zig-test-filter=".len()..].to_string());
            }
            s if s.starts_with("--zig-test-runner=") => {
                front.zig_test_runner = Some(s["--zig-test-runner=".len()..].to_string());
            }
            "--zig-mode" => {
                front.zig_mode = Some(operand(
                    iter,
                    "badc: error: --zig-mode requires debug|release-safe|release-fast|release-small",
                )?);
            }
            s if s.starts_with("--zig-mode=") => {
                front.zig_mode = Some(s["--zig-mode=".len()..].to_string());
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    #[cfg(not(feature = "zig"))]
    pub(super) fn zig_option(&mut self, _: &str, _: &mut Args<'_>) -> Result<bool, ParseError> {
        Ok(false)
    }

    /// The Fortran frontend's options: source form and fixed-form line
    /// length, default kinds, implicit typing, preprocessing, and the
    /// `.mod` directory.
    #[cfg(feature = "fortran")]
    pub(super) fn fortran_option(
        &mut self,
        arg: &str,
        iter: &mut Args<'_>,
    ) -> Result<bool, ParseError> {
        let front = &mut self.front;
        match arg {
            "-ffree-form" | "--fortran-form=free" => {
                front.fortran_form = Some(badc::fortran::SourceForm::Free);
            }
            "-ffixed-form" | "--fortran-form=fixed" => {
                let ll = front.fortran_fixed_line_length.unwrap_or(72);
                front.fortran_form = Some(badc::fortran::SourceForm::Fixed { line_length: ll });
            }
            "-ffixed-line-length-none" | "-ffixed-line-length-0" => {
                front.fortran_fixed_line_length = Some(0);
            }
            s if s.starts_with("-ffixed-line-length-") => {
                let nstr = &s["-ffixed-line-length-".len()..];
                let n: usize = nstr.parse().map_err(|_| {
                    ParseError::diag(format!("badc: error: invalid line length in `{s}`"))
                })?;
                front.fortran_fixed_line_length = Some(n);
            }
            "-fdefault-real-8" => {
                front.fortran_default_real_kind = Some(8);
            }
            // DOUBLE PRECISION stays 8 bytes; badc does not widen it with -fdefault-real-8.
            "-fdefault-double-8" => {}
            "-fdefault-integer-8" => {
                front.fortran_default_int_kind = Some(8);
            }
            "-fimplicit-none" => front.fortran_implicit_none = true,
            "-cpp" => front.fortran_cpp = Some(true),
            "-nocpp" => front.fortran_cpp = Some(false),
            "-J" => {
                let dir = operand(iter, "badc: error: -J requires a directory path")?;
                if dir.is_empty() {
                    return Err(ParseError::diag(
                        "badc: error: -J requires a non-empty directory path",
                    ));
                }
                front.fortran_mod_dir = Some(dir);
            }
            s if s.starts_with("-J") && s.len() > 2 => {
                front.fortran_mod_dir = Some(s[2..].to_string());
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    #[cfg(not(feature = "fortran"))]
    pub(super) fn fortran_option(&mut self, _: &str, _: &mut Args<'_>) -> Result<bool, ParseError> {
        Ok(false)
    }

    #[cfg(not(feature = "rust"))]
    pub(super) fn rust_option(&mut self, _: &str, _: &mut Args<'_>) -> Result<bool, ParseError> {
        Ok(false)
    }

    /// `-Wa,<opt>[,<opt>...]` and `-Xassembler <opt>`: the two
    /// spellings for handing an option to the assembler. badc's
    /// assembler is built in, so each option is checked against what it
    /// implements rather than passed on.
    pub(super) fn assembler_option(
        &mut self,
        arg: &str,
        iter: &mut Args<'_>,
    ) -> Result<bool, ParseError> {
        let opts: Vec<String> = match arg {
            s if s.starts_with("-Wa,") => s["-Wa,".len()..].split(',').map(String::from).collect(),
            "-Xassembler" => vec![operand(
                iter,
                "badc: error: -Xassembler requires an option",
            )?],
            _ => return Ok(false),
        };
        for opt in &opts {
            let accepted = accept_assembler_option(opt).map_err(ParseError::diag)?;
            self.codegen.keep_local_labels |= accepted == AssemblerOption::KeepLocals;
        }
        Ok(true)
    }
}
