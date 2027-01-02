//! Linker arguments and driver options passed through to the linker.

use super::{
    Args, LinkMarker, LinkerArgs, Mode, ParseError, Parser, PathBuf, Peekable, Undefined, VecDeque,
    operand, parse_stack, parse_wasm_u32,
};

/// What an option of link.exe stands for.
enum FromLinkExe {
    /// This option of the link.
    Option(String),
    Input(String),
}

/// The meaning of a linker argument in the form of link.exe's options, `/NAME[:value]` with the
/// name in any case, which build systems pass for the Windows targets. What every image has is
/// no option. Any other argument, such as a path, is `None`.
fn link_exe_options(arg: &str) -> Option<Vec<FromLinkExe>> {
    let (name, value) = match arg.strip_prefix('/')?.split_once(':') {
        Some((name, value)) => (name, Some(value)),
        None => (&arg[1..], None),
    };
    let value_lower = value.map(str::to_ascii_lowercase);
    let option = |text: String| Some(vec![FromLinkExe::Option(text)]);
    match (name.to_ascii_lowercase().as_str(), value) {
        ("stack", Some(v)) => option(format!("--stack={v}")),
        ("entry", Some(v)) => option(format!("--entry={v}")),
        ("delayload", Some(v)) => option(format!("--delayload={v}")),
        ("implib", Some(v)) => option(format!("--out-implib={v}")),
        ("include", Some(v)) => option(format!("--undefined={v}")),
        ("libpath", Some(v)) => option(format!("-L{v}")),
        // The version behind the comma is that of the system.
        ("subsystem", Some(_)) => {
            let kind = value_lower?;
            let kind = kind.split(',').next().unwrap_or_default();
            option(format!("--subsystem={kind}"))
        }
        ("integritycheck", None) => option("--force-integrity".into()),
        ("wx", None) => option("--fatal-warnings".into()),
        ("guard", Some(_)) => match value_lower?.as_str() {
            "cf" => option("--guard-cf".into()),
            "no" => option("--no-guard-cf".into()),
            _ => None,
        },
        ("opt", Some(_)) => {
            let mut options = Vec::new();
            for part in value_lower?.split(',') {
                match part {
                    "ref" => options.push(FromLinkExe::Option("--gc-sections".into())),
                    "noref" => options.push(FromLinkExe::Option("--no-gc-sections".into())),
                    part if part.trim_start_matches("no").starts_with("icf") => {}
                    _ => return None,
                }
            }
            Some(options)
        }
        ("def", Some(v)) => Some(vec![FromLinkExe::Input(v.into())]),
        ("nologo" | "dynamicbase" | "nxcompat" | "highentropyva" | "largeaddressaware", None) => {
            Some(Vec::new())
        }
        ("incremental", Some(_)) if value_lower.as_deref() == Some("no") => Some(Vec::new()),
        _ => None,
    }
}

impl Parser {
    /// The linker's arguments from `-Wl,` and `-Xlinker`: each option is
    /// one the link implements, or is refused by name, and those of
    /// link.exe have their form; any other argument is an input, in its
    /// place among the others.
    pub(super) fn linker_args<I: Iterator<Item = String>>(
        &mut self,
        first: &str,
        rest: &mut Peekable<I>,
    ) -> Result<(), ParseError> {
        let mut args = LinkerArgs {
            pieces: VecDeque::new(),
            rest,
            dangling: false,
        };
        args.queue(first);
        while let Some(arg) = args.next() {
            if arg.is_empty() {
                return Err(ParseError::diag(
                    "badc: error: `-Wl,` passes the linker an empty argument",
                ));
            }
            if let Some(options) = link_exe_options(&arg) {
                for option in options {
                    match option {
                        FromLinkExe::Option(option) => {
                            self.link_option(&option, &mut args)?;
                        }
                        FromLinkExe::Input(path) => self.positional.push(path),
                    }
                }
            } else if !arg.starts_with('-') {
                self.positional.push(arg);
            } else if !self.linker_only_option(&arg) && !self.link_option(&arg, &mut args)? {
                return Err(ParseError::diag(format!(
                    "badc: error: unsupported linker option `{arg}`"
                )));
            }
        }
        if args.dangling {
            return Err(ParseError::diag(
                "badc: error: -Xlinker requires an argument",
            ));
        }
        Ok(())
    }

    /// Linker options that exist only in the linker's argument list,
    /// where the compiler's spelling of the same letters means another
    /// thing.
    fn linker_only_option(&mut self, arg: &str) -> bool {
        match arg {
            // `-O<n>` sizes a shared object's hash tables; it changes no
            // symbol binding.
            s if s.len() > 2
                && s.starts_with("-O")
                && s[2..].bytes().all(|b| b.is_ascii_digit()) => {}
            // An ELF image names a `-l` shared library only when it
            // satisfies a reference, which is what `--as-needed` asks for.
            "--as-needed" => {}
            // The compiler's `-ObjC` names the language of the sources.
            "-ObjC" => self.link.objc_members = true,
            "-v" => self.verbose_ld = true,
            "-(" | "-)" => self
                .link
                .markers
                .push((self.positional.len(), LinkMarker::Group(arg == "-("))),
            _ => return false,
        }
        true
    }

    /// Options that shape a link, including the GNU ld surface a build
    /// system passes through the compiler driver.
    pub(super) fn link_option(
        &mut self,
        arg: &str,
        iter: &mut Args<'_>,
    ) -> Result<bool, ParseError> {
        if arg == "-bundle" {
            self.claim(Mode::SharedLibrary)?;
            self.link.mach_o.bundle = true;
            return Ok(true);
        }
        let link = &mut self.link;
        match arg {
            "-flat_namespace" => link.mach_o.flat_namespace = true,
            "-headerpad_max_install_names" => link.mach_o.header_pad_max_install_names = true,
            // ld64 reads the size as hexadecimal, with or without `0x`.
            "-headerpad" => {
                let size = operand(iter, "badc: error: -headerpad requires a size")?;
                let digits = size.strip_prefix("0x").unwrap_or(&size);
                link.mach_o.header_pad = u64::from_str_radix(digits, 16).map_err(|_| {
                    ParseError::diag(format!(
                        "badc: error: -headerpad size `{size}` is not hexadecimal"
                    ))
                })?;
            }
            "-stack_size" => {
                let size = operand(iter, "badc: error: -stack_size requires a size")?;
                link.mach_o.stack_size = badc::MachOImageOptions::parse_stack_size(&size)
                    .map_err(|e| ParseError::diag(format!("badc: error: {e}")))?;
            }
            // ld64 searches each directory for the dylib, then the archive,
            // before the next one; `find_library` keeps that order.
            "-search_paths_first" => {}
            "-bundle_loader" => {
                let exe = operand(iter, "badc: error: -bundle_loader requires an executable")?;
                link.bundle_loader = Some(PathBuf::from(exe));
            }
            "-Map" => {
                link.map_path = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: -Map requires a file argument",
                )?));
            }
            s if s.starts_with("-Map=") => {
                link.map_path = Some(PathBuf::from(&s["-Map=".len()..]));
            }
            // `-M` is the compiler's dependency-output flag, handled by the
            // preprocessor family. The link map keeps the long spelling;
            // GNU ld's `-M` belongs to the linker persona, which parses
            // separately.
            "--print-map" => link.print_map = true,
            "-pie" => link.pie = Some(true),
            "-no-pie" => link.pie = Some(false),
            "-l" => {
                let name = operand(iter, "badc: error: -l requires a library name")?;
                let is_weak = false;
                link.markers
                    .push((self.positional.len(), LinkMarker::Lib { name, is_weak }));
            }
            s if s.starts_with("-l") && s.len() > 2 => {
                let (name, is_weak) = (s[2..].to_string(), false);
                link.markers
                    .push((self.positional.len(), LinkMarker::Lib { name, is_weak }));
            }
            // ld64's: as `-l`, a path, and `-framework`, for a library that
            // may be missing when the program starts.
            s if s.starts_with("-weak-l") && s.len() > "-weak-l".len() => {
                let (name, is_weak) = (s["-weak-l".len()..].to_string(), true);
                link.markers
                    .push((self.positional.len(), LinkMarker::Lib { name, is_weak }));
            }
            "-weak_library" => {
                let path = operand(iter, "badc: error: -weak_library requires a path")?;
                link.markers
                    .push((self.positional.len(), LinkMarker::WeakPath(path)));
            }
            "-L" => link
                .library_paths
                .push(operand(iter, "badc: error: -L requires a directory")?),
            s if s.starts_with("-L") && s.len() > 2 => link.library_paths.push(s[2..].to_string()),
            "-F" => link
                .framework_paths
                .push(operand(iter, "badc: error: -F requires a directory")?),
            s if s.starts_with("-F") && s.len() > 2 => {
                link.framework_paths.push(s[2..].to_string())
            }
            "-rpath" | "--rpath" => {
                let dir = operand(iter, "badc: error: -rpath requires a directory")?;
                link.add_rpath(dir);
            }
            s if s.starts_with("-rpath=") || s.starts_with("--rpath=") => {
                let dir = s.split_once('=').map_or("", |(_, dir)| dir);
                link.add_rpath(dir.to_string());
            }
            "-framework" | "-weak_framework" => {
                let missing = format!("badc: error: {arg} requires a framework name");
                let name = operand(iter, &missing)?;
                let is_weak = arg == "-weak_framework";
                link.markers.push((
                    self.positional.len(),
                    LinkMarker::Framework { name, is_weak },
                ));
            }
            // `--entry=<sym>` fixes the image entry symbol at the link
            // step, so precompiled `.o` inputs need no `#pragma
            // entrypoint` stub. Mirrors the pragma but wins over it.
            s if s.starts_with("--entry=") => {
                link.entry = Some(s["--entry=".len()..].to_string());
            }
            // GNU ld's `-e <sym>` names the same entry.
            "-e" => {
                link.entry = Some(operand(iter, "badc: error: -e requires a symbol name")?);
            }
            // `--subsystem=<kind>` selects the PE subsystem; kinds match
            // `#pragma subsystem(<kind>)`. Needed to stamp EFI
            // application / boot-service-driver / runtime-driver images
            // built from precompiled objects.
            s if s.starts_with("--subsystem=") => {
                let kind = &s["--subsystem=".len()..];
                let Some(parsed) = badc::Subsystem::parse(kind) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: --subsystem=<kind>: unknown kind `{kind}`; expected one \
                         of {}",
                        badc::Subsystem::KINDS
                    )));
                };
                link.subsystem = Some(parsed);
            }
            "-mwindows" => link.subsystem = Some(badc::Subsystem::Windows),
            "-mconsole" => link.subsystem = Some(badc::Subsystem::Console),
            // GNU ld surface for script-driven links. `-T FILE` /
            // `--script=FILE` select the script; the rest mirror GNU ld's
            // options of the same names.
            "-T" | "--script" => {
                link.script_path = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: -T/--script requires a file argument",
                )?));
            }
            s if s.starts_with("--script=") => {
                link.script_path = Some(PathBuf::from(&s["--script=".len()..]));
            }
            s if s.starts_with("-T") && s.len() > 2 => {
                link.script_path = Some(PathBuf::from(&s[2..]));
            }
            s if s.starts_with("--orphan-handling=") => {
                link.orphan_handling = match &s["--orphan-handling=".len()..] {
                    "place" => badc::OrphanHandling::Place,
                    "warn" => badc::OrphanHandling::Warn,
                    "error" => badc::OrphanHandling::Error,
                    "discard" => badc::OrphanHandling::Discard,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: --orphan-handling=`{other}`: expected \
                             place, warn, error, or discard"
                        )));
                    }
                };
            }
            "--build-id" => link.build_id = badc::BuildId::Sha1,
            s if s.starts_with("--build-id=") => {
                let style = &s["--build-id=".len()..];
                link.build_id = badc::BuildId::parse(style).ok_or_else(|| {
                    ParseError::diag(format!(
                        "badc: error: --build-id=`{style}` is not supported \
                         (sha1, tree, fast, none)"
                    ))
                })?;
            }
            "-z" => {
                let kw = operand(iter, "badc: error: -z requires a keyword")?;
                link.z.push(
                    badc::parse_z_keyword(&kw)
                        .map_err(|e| ParseError::diag(format!("badc: error: {e}")))?,
                );
            }
            "--emit-relocs" => link.emit_relocs = true,
            "--no-dynamic-linker" => link.no_interp = true,
            "--gc-sections" | "-dead_strip" => link.gc_sections = Some(true),
            "-dead_strip_dylibs" => link.dead_strip_dylibs = true,
            "--no-gc-sections" => link.gc_sections = Some(false),
            // GNU ld's `--out-implib`: a PE DLL's import library, as link.exe
            // writes beside the DLL.
            "--out-implib" => {
                let path = operand(iter, "badc: error: --out-implib requires a file argument")?;
                link.out_implib = Some(PathBuf::from(path));
            }
            s if s.starts_with("--out-implib=") => {
                link.out_implib = Some(PathBuf::from(&s["--out-implib=".len()..]));
            }
            // GNU ld's PE `--stack reserve[,commit]`, link.exe's `/STACK`.
            "--stack" => {
                let value = operand(iter, "badc: error: --stack requires a size")?;
                link.pe.stack = Some(parse_stack(&value)?);
            }
            s if s.starts_with("--stack=") => {
                link.pe.stack = Some(parse_stack(&s["--stack=".len()..])?)
            }
            // GNU ld's PE `--force-integrity`, link.exe's `/INTEGRITYCHECK`.
            "--force-integrity" => link.pe.force_integrity = true,
            // lld's MinGW `--guard-cf`, link.exe's `/guard:cf`: the image lists
            // its valid indirect-call targets for Control Flow Guard.
            "--guard-cf" => link.pe.guard_cf = true,
            "--no-guard-cf" => link.pe.guard_cf = false,
            // lld's MinGW `--delayload`, link.exe's `/DELAYLOAD`.
            "--delayload" | "-delayload" => link.delay_load.push(operand(
                iter,
                "badc: error: --delayload requires a DLL name",
            )?),
            s if s.starts_with("--delayload=") || s.starts_with("-delayload=") => link
                .delay_load
                .push(s.split_once('=').map_or("", |(_, d)| d).to_string()),
            "--export-all" => link.export_all = true,
            "--export-data" => link.export_data = true,
            "--export" => {
                let name = operand(iter, "badc: error: --export requires a symbol name")?;
                link.wasm_exports.push(name);
            }
            s if s.starts_with("--export=") => {
                link.wasm_exports.push(s["--export=".len()..].to_string());
            }
            "--no-entry" => link.no_entry = true,
            "--import-memory" => link.import_memory = true,
            "--initial-memory" => {
                let val = operand(iter, "badc: error: --initial-memory requires a byte size")?;
                link.initial_memory = Some(parse_wasm_u32("--initial-memory", &val)?);
            }
            s if s.starts_with("--initial-memory=") => {
                link.initial_memory = Some(parse_wasm_u32(
                    "--initial-memory",
                    &s["--initial-memory=".len()..],
                )?);
            }
            "--max-memory" => {
                let val = operand(iter, "badc: error: --max-memory requires a byte size")?;
                link.max_memory = Some(parse_wasm_u32("--max-memory", &val)?);
            }
            s if s.starts_with("--max-memory=") => {
                link.max_memory =
                    Some(parse_wasm_u32("--max-memory", &s["--max-memory=".len()..])?);
            }
            "--stack-size" => {
                let val = operand(iter, "badc: error: --stack-size requires a byte size")?;
                link.stack_size = Some(parse_wasm_u32("--stack-size", &val)?);
            }
            s if s.starts_with("--stack-size=") => {
                link.stack_size =
                    Some(parse_wasm_u32("--stack-size", &s["--stack-size=".len()..])?);
            }
            "--allow-undefined" => link.allow_undefined = true,
            "--strip-debug" | "-S" => link.strip_debug = true,
            // The last of `-X` and `--discard-none` holds.
            "-X" | "--discard-locals" => (link.discard_locals, link.discard_none) = (true, false),
            "--discard-none" => (link.discard_locals, link.discard_none) = (false, true),
            "--warn-execstack" => link.warn_execstack = Some(true),
            "--no-warn-execstack" => link.warn_execstack = Some(false),
            "--no-apply-dynamic-relocs" => link.apply_dynamic_relocs = false,
            "--no-undefined" => link.z.push(badc::ZKeyword::Defs(true)),
            "-undefined" => {
                let treatment = operand(iter, "badc: error: -undefined requires a treatment")?;
                link.undefined = Some(match treatment.as_str() {
                    "error" => Undefined::Error,
                    "warning" => Undefined::Warning,
                    "suppress" => Undefined::Suppress,
                    "dynamic_lookup" => Undefined::DynamicLookup,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: -undefined `{other}`: expected error, warning, \
                             suppress or dynamic_lookup"
                        )));
                    }
                });
            }
            "--fatal-warnings" => link.fatal_warnings = true,
            "-Bsymbolic" => (link.symbolic, link.symbolic_functions) = (true, false),
            "-Bsymbolic-functions" => (link.symbolic, link.symbolic_functions) = (false, true),
            // A -T link warns of a read-write-execute segment, which the
            // image without -T never has.
            "--warn-rwx-segments" => link.warn_rwx_segments = true,
            "--no-warn-rwx-segments" => link.warn_rwx_segments = false,
            // Properties every badc image has: little-endian, no
            // generated unwind tables, and no veneer that is not
            // position-independent.
            "-EL" | "--pic-veneer" | "--no-ld-generated-unwind-info" => {}
            "--fix-cortex-a53-843419" => link.fix_cortex_a53_843419 = true,
            // ld accepts the emulation joined (`-maarch64linux`) or
            // separate (`-m aarch64linux`).
            "-melf_x86_64" | "-maarch64linux" | "-maarch64elf" => {
                let spec = if arg == "-melf_x86_64" {
                    "linux-x64"
                } else {
                    "linux-aarch64"
                };
                if self.target_spec.is_none() {
                    self.target_spec = Some(spec.to_string());
                }
            }
            "-fcrash-report" => link.crash_report = Some(true),
            "-fno-crash-report" => link.crash_report = Some(false),
            "-u" | "--undefined" => {
                link.required
                    .push(operand(iter, "badc: error: -u requires a symbol")?);
            }
            s if s.starts_with("--undefined=") => {
                link.required.push(s["--undefined=".len()..].to_string());
            }
            // gcc's preprocessor `-undef` is not `-u ndef`.
            s if s.starts_with("-u") && s.len() > 2 && s != "-undef" => {
                link.required.push(s[2..].to_string())
            }
            "-m" => {
                let emu = operand(iter, "badc: error: -m requires an emulation name")?;
                let spec = match emu.as_str() {
                    "elf_x86_64" => Some("linux-x64"),
                    "aarch64linux" | "aarch64elf" => Some("linux-aarch64"),
                    _ => None,
                };
                match spec {
                    Some(t) if self.target_spec.is_none() => {
                        self.target_spec = Some(t.to_string());
                    }
                    Some(_) => {}
                    None => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unknown emulation `{emu}`"
                        )));
                    }
                }
            }
            "--whole-archive" | "--no-whole-archive" => link.markers.push((
                self.positional.len(),
                LinkMarker::WholeArchive(arg == "--whole-archive"),
            )),
            "--start-group" | "--end-group" => link.markers.push((
                self.positional.len(),
                LinkMarker::Group(arg == "--start-group"),
            )),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
