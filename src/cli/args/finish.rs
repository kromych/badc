//! Final mode selection, option compatibility and target defaults.

use super::{
    Cli, DepOptions, Mode, ParseError, Parsed, Parser, PathBuf, Target, march,
    native_aarch64_features, resolve_color,
};

impl Parser {
    /// Render the catalog text `--list-diagnostics` / `--explain`
    /// asked for. An unknown selector is refused, matching the
    /// driver's policy of rejecting what it does not implement.
    fn catalog_query(&self, mode: Mode) -> Result<Option<String>, ParseError> {
        let mut out = String::new();
        match mode {
            Mode::ListDiagnostics => {
                let _ = badc::diag::list_catalog(&mut out);
            }
            Mode::Explain => {
                let selector = self.explain.as_deref().unwrap_or_default();
                let Some(code) = badc::diag::Code::from_selector(selector) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: unknown diagnostic `{selector}`"
                    )));
                };
                let _ = badc::diag::explain(&mut out, code);
            }
            _ => return Ok(None),
        }
        Ok(Some(out))
    }

    /// Report the options the line asked for and badc does not honor: a
    /// warning it does not implement, and what the `-gdwarf` family asked
    /// of the emitter. Resolved after the whole line is read, so a `-Wno-`
    /// or `-Werror=` of the row written later on it applies; a row that
    /// resolves to an error rejects the line, as `-Werror` does at any
    /// other phase boundary.
    fn report_option_requests(&self, mode: Mode) -> Result<Vec<String>, ParseError> {
        let mut sink = badc::diag::Sink::new(self.front.diag.clone(), Default::default());
        super::super::diag::report_unimplemented_warnings(&mut sink, &self.unimplemented_warnings);
        for (code, text) in &self.unapplied {
            sink.emit(*code, None, text.clone());
        }
        // Nothing is written without debug information, so nothing can
        // differ from a DWARF request.
        let dwarf = self.codegen.emit_debug_info && mode.writes_debug_info();
        if let Some((version, spelling)) = self.dwarf.version.as_ref().filter(|_| dwarf)
            && *version != badc::DWARF_VERSION
        {
            sink.emit(
                badc::diag::Code::DWARF_OUTPUT,
                None,
                format!(
                    "`{spelling}` asks for DWARF version {version}; badc emits version {}",
                    badc::DWARF_VERSION
                ),
            );
        }
        if let Some((bits, spelling)) = self.dwarf.format_bits.as_ref().filter(|_| dwarf)
            && *bits != badc::DWARF_FORMAT_BITS
        {
            sink.emit(
                badc::diag::Code::DWARF_OUTPUT,
                None,
                format!(
                    "`{spelling}` asks for the {bits}-bit DWARF format; badc emits \
                     the {}-bit format",
                    badc::DWARF_FORMAT_BITS
                ),
            );
        }
        let tty = resolve_color(self.color);
        let mut lines: Vec<String> = sink
            .diagnostics()
            .iter()
            .map(|d| super::super::diag::rendered(d, tty))
            .collect();
        if sink.has_errors() {
            lines.push(String::from("badc: error: warnings treated as errors"));
            return Err(ParseError::plain(lines.join("\n")));
        }
        Ok(lines)
    }

    /// Resolve the target, check every flag combination the argument
    /// vector alone decides, and hand back the parsed command line.
    pub(super) fn finish(mut self) -> Result<Parsed, ParseError> {
        #[cfg(feature = "modula2")]
        {
            let mut dialect = self.m2_dialect;
            for (path, kind) in &self.front.languages {
                if let Some(implied) = kind.m2_dialect() {
                    if dialect.is_some_and(|given| given != implied) {
                        return Err(ParseError::diag(format!(
                            "badc: error: conflicting Modula-2 dialects: -x for `{path}` disagrees with another -x or --m2-dialect"
                        )));
                    }
                    dialect = Some(implied);
                }
            }
            self.front.m2_dialect = dialect.unwrap_or_default();
        }
        // A Zig release mode selects the optimizer unless an `-O` option names a level.
        #[cfg(feature = "zig")]
        let release = self.front.zig_translate_mode() != badc::c5::aro::Mode::Debug;
        #[cfg(not(feature = "zig"))]
        let release = false;
        self.front.optimize |= release && !self.optimize_given;
        if let Some(name) = self.print_file_name.take() {
            return Ok(Parsed::PrintFileName(name));
        }
        if let Some(dir) = self.emit_runtime_sets.take() {
            return Ok(Parsed::EmitRuntimeSets(dir));
        }
        if self.verify_runtime_sets {
            return Ok(Parsed::VerifyRuntimeSets);
        }
        let mode = self.mode.map(|(m, _)| m).unwrap_or(Mode::NativeExecutable);
        if mode == Mode::Install {
            return Ok(Parsed::Install {
                dir: self.positional.get(1).map(PathBuf::from),
                quiet: self.quiet,
            });
        }
        if let Some(text) = self.catalog_query(mode)? {
            return Ok(Parsed::Diagnostics(text));
        }
        // `-v` with nothing to build reports the version.
        if (self.verbose || self.verbose_ld) && self.positional.len() <= 1 {
            return Ok(Parsed::Print(badc::BUILD_INFO));
        }
        let target = Target::parse(self.target_spec.as_deref()).ok_or_else(|| {
            let names = Target::ALL
                .iter()
                .map(|t| format!("`{}`", t.id_str()))
                .collect::<Vec<_>>()
                .join(", ");
            ParseError::diag(format!(
                "badc: error: unknown target `{}` (--target=); badc targets {names}",
                self.target_spec.as_deref().unwrap_or_default()
            ))
        })?;
        // These systems have no C library and no runtime that starts a program.
        if target.is_corgos() || target.is_uefi() {
            self.freestanding = true;
            self.front.freestanding = true;
        }
        // The images of this one are position-independent.
        if target.is_corgos() {
            let code = &mut self.codegen;
            if !code.fpic && !code.fno_pic {
                (code.fpic, code.fpie, code.pic_level) = (true, true, 2);
            }
        }
        // A hosted executable badc links reports a fatal signal it takes
        // under -fcrash-report, on by default while a -fsanitize check runs:
        // the runtime's handler joins the link.
        let crash_report = (self.link.crash_report).unwrap_or(self.front.sanitize.enabled != 0);
        if crash_report
            && mode == Mode::NativeExecutable
            && !self.compile_only
            && !self.freestanding
        {
            self.link.required.push(String::from("__badc_crash_report"));
        }
        for name in &self.fixed_reg_names {
            match badc::fixed_register(target, name) {
                Ok(reg) => self.codegen.fixed_regs.insert(reg),
                Err(e) => return Err(ParseError::diag(format!("badc: error: {e}"))),
            }
        }
        self.check_arch(target)?;
        if self.front.msvc && !target.is_windows() {
            return Err(ParseError::diag(format!(
                "badc: error: `--msvc` applies to the Windows targets, not `{}`",
                target.id_str()
            )));
        }
        self.front.diag.msvc_levels(self.front.msvc);
        #[cfg(feature = "zig")]
        {
            self.front.zig_link_libc = self.link.lib_names().any(|name| name == "c");
        }
        self.check_jit_target(mode, target)?;
        if self.program_args_from.is_some() && !matches!(mode, Mode::Jit | Mode::Interp) {
            return Err(ParseError::diag(
                "badc: error: `--` passes arguments to a --jit or --interp program, \
                 and no such mode was selected before it",
            ));
        }
        self.check_profiling_and_protection(mode, target)?;
        // Control Flow Guard's bitmap covers code in 16-byte blocks, and a
        // listed target off a block's start opens the whole block.
        if self.link.pe.guard_cf && target.is_windows() {
            self.codegen.min_function_alignment = self.codegen.min_function_alignment.max(16);
        }
        self.resolve_stack_guard(target)?;
        self.apply_aarch64_isa(target)?;
        self.apply_x86_isa(target)?;
        self.apply_wasm_isa(target)?;
        self.define_pic_macros(target);
        self.check_code_model(mode, target)?;
        self.check_exec_form(mode, target)?;
        self.link.check_groups()?;
        // After the target's resolution, which reports what it does not apply.
        let mut diagnostics = self.report_option_requests(mode)?;
        if self.verbose {
            diagnostics.insert(0, String::from(badc::BUILD_INFO));
        }
        if self.verbose_ld {
            diagnostics.push(badc::ld_identity());
        }
        // VM-only flags.
        if (self.track_pointers || self.trace) && mode != Mode::Interp {
            return Err(ParseError::plain(format!(
                "badc: --track-pointers / --trace require --interp \
                 (current mode is {})",
                mode.flag_name()
            )));
        }
        // -o makes no sense for modes that don't write to disk.
        if self.output_path.is_some()
            && matches!(
                mode,
                Mode::Interp
                    | Mode::ListSymbols
                    | Mode::DumpHeaders
                    | Mode::DumpBindings
                    | Mode::DumpCLibrary
                    | Mode::Jit
                    | Mode::DumpNativeLink
            )
        {
            return Err(ParseError::plain(format!(
                "badc: -o is only meaningful for native compilation \
                 (current mode is {})",
                mode.flag_name()
            )));
        }
        // The link map describes a completed link.
        if (self.link.map_path.is_some() || self.link.print_map)
            && (self.compile_only || !matches!(mode, Mode::NativeExecutable | Mode::SharedLibrary))
        {
            return Err(ParseError::plain(format!(
                "badc: -Map / --print-map require a link (current mode is {})",
                if self.compile_only {
                    "-c"
                } else {
                    mode.flag_name()
                }
            )));
        }
        // A `-c` object under `-m16` / `-m32` is ELFCLASS32; the flag's
        // remaining restrictions need the classified inputs and are
        // checked once those are known.
        self.codegen.elf_class = match self.codegen.code_mode_flag {
            Some(_) => badc::ElfClass::Elf32,
            None => badc::ElfClass::Elf64,
        };
        let deps = self.dep.kind.map(|kind| DepOptions {
            kind,
            system: self.dep.system,
            file: self.dep.file,
            targets: self.dep.targets,
            phony: self.dep.phony,
            // Under `-E` the `-o` operand names the preprocessed text,
            // not an object, so the rule keeps the default target --
            // the source stem with `.o` -- rather than naming a file no
            // rule builds.
            target_from_output: self.dep.target_from_output && mode != Mode::DumpPp,
        });
        Ok(Parsed::Run(Box::new(Cli {
            mode,
            target,
            color: self.color,
            output_path: self.output_path,
            compile_only: self.compile_only,
            assembly: self.assembly,
            syntax_only: self.syntax_only,
            dump_records: self.dump_records,
            dump_prototypes: self.dump_prototypes,
            dump_enumerators: self.dump_enumerators,
            freestanding: self.freestanding,
            quiet: self.quiet,
            badc_home: self.badc_home,
            sysroot: self.sysroot,
            jobs: self.jobs,
            backend_threads: self.backend_threads,
            track_pointers: self.track_pointers,
            trace: self.trace,
            deps,
            front: self.front,
            codegen: self.codegen,
            link: self.link,
            positional: self.positional,
            program_args_from: self.program_args_from,
            diagnostics,
            #[cfg(feature = "codegen_test")]
            pressure_caps: self.pressure_caps,
        })))
    }

    /// Apple clang's `-arch <name>`: a Darwin target's own architecture; any
    /// other, or any other target, is refused.
    fn check_arch(&self, target: Target) -> Result<(), ParseError> {
        const DARWIN: [&str; 15] = [
            "i386", "x86_64", "x86_64h", "arm64", "arm64e", "arm64_32", "armv6", "armv6m", "armv7",
            "armv7s", "armv7k", "armv7m", "armv7em", "ppc", "ppc64",
        ];
        let Some(arch) = self.arch.as_deref() else {
            return Ok(());
        };
        let message = match target {
            Target::MacOSAarch64 if arch == "arm64" => return Ok(()),
            Target::MacOSAarch64 if DARWIN.contains(&arch) => {
                format!(
                    "`-arch {arch}` names an architecture badc does not build for macOS; its macOS target is arm64"
                )
            }
            Target::MacOSAarch64 => format!("invalid arch name `-arch {arch}`"),
            other => format!("unsupported option `-arch` for target `{}`", other.id_str()),
        };
        Err(ParseError::diag(format!("badc: error: {message}")))
    }

    /// `--jit` runs the code it lowers in this process, so it lowers for
    /// the target this host runs. Another OS on the same architecture has
    /// another calling convention, data model and C library, so it is
    /// refused as another architecture is.
    fn check_jit_target(&self, mode: Mode, target: Target) -> Result<(), ParseError> {
        if mode != Mode::Jit || Target::native_host() == Some(target) {
            return Ok(());
        }
        let message = match Target::native_host() {
            Some(host) => format!(
                "`--jit` runs the program in this process, which runs {} code; \
                 `--target={}` cannot run here: build an image for it, or \
                 interpret it with `--interp`",
                host.id_str(),
                target.id_str()
            ),
            None => "`--jit` runs the program in this process, and badc has no \
                     target for this host"
                .to_string(),
        };
        Err(ParseError::diag(format!("badc: error: {message}")))
    }

    /// `-pg`, `-fpatchable-function-entry=` and `-fstack-protector*`
    /// name object-level contracts, so each is checked against the
    /// output mode and the target.
    fn check_profiling_and_protection(&self, mode: Mode, target: Target) -> Result<(), ParseError> {
        // `--jit` and `--interp` execute in this process: the JIT
        // resolves no undefined symbol and the interpreter has no
        // machine frame at all, so neither can carry a canary.
        if self.codegen.stack_protect.mode != badc::StackProtector::Off
            && matches!(mode, Mode::Jit | Mode::Interp)
        {
            return Err(ParseError::diag(
                "badc: error: `-fstack-protector*` needs a compiled output: \
                 `--jit` and `--interp` execute in this process and reach no \
                 `__stack_chk_fail`",
            ));
        }
        // The profiling call and the patchable-entry records are ELF
        // object contracts: the call names `__fentry__` / `mcount` for
        // the link and the records are sections of the object.
        // TODO: the aarch64 `-pg` form and the PE / Mach-O records.
        let is_elf_target = matches!(target, Target::ElfX64(_) | Target::ElfAarch64(_));
        if self.codegen.profiling.enabled && matches!(mode, Mode::Jit | Mode::Interp) {
            return Err(ParseError::diag(
                "badc: error: `-pg` needs a compiled output: `--jit` and `--interp` \
                 execute in this process and reach no `__fentry__`",
            ));
        }
        if self.codegen.profiling.enabled && (!is_elf_target || target.is_aarch64()) {
            return Err(ParseError::diag(format!(
                "badc: error: `-pg` is not implemented for {}",
                target.id_str()
            )));
        }
        // A build asking for return-address signing or landing pads must
        // not get an image without them, so an x86-64 target refuses the
        // request.
        if let Some(flag) = &self.macos_min_flag
            && target != Target::MacOSAarch64
        {
            return Err(ParseError::diag(format!(
                "badc: error: `{flag}` is a macOS option; {} has no deployment target",
                target.id_str()
            )));
        }
        if let Some(flag) = &self.branch_protection_flag
            && !target.is_aarch64()
        {
            return Err(ParseError::diag(format!(
                "badc: error: `{flag}` is an AArch64 option; {} has no branch protection",
                target.id_str()
            )));
        }
        let h = &self.codegen.hardening;
        if h.zero_call_used_gprs && (!is_elf_target || matches!(mode, Mode::Jit | Mode::Interp)) {
            return Err(ParseError::diag(
                "badc: error: `-fzero-call-used-regs=used-gpr` needs compiled Linux x86-64 or AArch64 output",
            ));
        }
        if h.shadow_call_stack {
            if !matches!(target, Target::ElfAarch64(_)) {
                return Err(ParseError::diag(format!(
                    "badc: error: `-fsanitize=shadow-call-stack` needs linux-aarch64, got {}",
                    target.id_str()
                )));
            }
            if matches!(mode, Mode::Jit | Mode::Interp)
                || (mode == Mode::NativeExecutable && !self.compile_only && !self.freestanding)
            {
                return Err(ParseError::diag(
                    "badc: error: `-fsanitize=shadow-call-stack` needs a runtime that initializes \
                     and reserves x18, e.g. compile with `-c` and link with that runtime",
                ));
            }
        }
        let x86_on = h.indirect_branch != badc::IndirectBranch::Keep
            || h.function_return_thunk
            || h.sls_return
            || h.sls_indirect_jmp
            || h.cf_protection_branch;
        if x86_on
            && target.is_aarch64()
            && let Some(flag) = (self.x86_mitigation_flags.iter())
                .find(|f| !f.ends_with("=keep") && !f.ends_with("=none"))
        {
            return Err(ParseError::diag(format!(
                "badc: error: `{flag}` is an x86-64 mitigation; {} does not implement it",
                target.id_str()
            )));
        }
        if h.guard_cf && !target.is_windows() {
            return Err(ParseError::diag(format!(
                "badc: error: `-mguard=cf` checks indirect calls through the Windows \
                 loader's Control Flow Guard; {} has none",
                target.id_str()
            )));
        }
        if h.guard_cf && h.indirect_branch != badc::IndirectBranch::Keep {
            return Err(ParseError::diag(
                "badc: error: `-mguard=cf` and `-mindirect-branch=` both decide how an \
                 indirect call transfers"
                    .to_string(),
            ));
        }
        if h.guard_cf && matches!(mode, Mode::Jit | Mode::Interp) {
            return Err(ParseError::diag(
                "badc: error: `-mguard=cf` checks calls against the table of an image \
                 badc links; `--jit` and `--interp` link none"
                    .to_string(),
            ));
        }
        if let Some(flag) = self.mcount_modifiers.first()
            && target.is_aarch64()
        {
            return Err(ParseError::diag(format!(
                "badc: error: `{flag}` is an x86-64 option; the AArch64 targets take none"
            )));
        }
        if self.codegen.patchable_function_entry != badc::PatchableEntry::NONE && !is_elf_target {
            return Err(ParseError::diag(format!(
                "badc: error: `-fpatchable-function-entry=` is not implemented for {}",
                target.id_str()
            )));
        }
        // The canary sequences name the System V handler and guard
        // object. Windows targets link against msvcrt, which exports
        // neither (the Microsoft scheme is `__security_cookie` /
        // `__security_check_cookie`, which badc does not emit), so an
        // object built here would reference symbols nothing defines.
        // TODO: emit the Microsoft cookie sequence for Windows targets.
        if self.codegen.stack_protect.mode != badc::StackProtector::Off && target.is_windows() {
            return Err(ParseError::diag(
                "badc: error: `-fstack-protector*` is not implemented for the Windows \
                 targets: their C library exports neither `__stack_chk_guard` nor \
                 `__stack_chk_fail`",
            ));
        }
        Ok(())
    }

    /// `-mstack-protector-guard*`: the operands only make sense together
    /// and only on the architecture whose form they name, so the
    /// combination is checked once the target is known. An unusable one
    /// is an error rather than a default, since a guard read from the
    /// wrong place would leave the image claiming a protection it does
    /// not have.
    fn resolve_stack_guard(&mut self, target: Target) -> Result<(), ParseError> {
        // The x86 default for `-mstack-protector-guard=` is `tls`, so a
        // register, an offset or a symbol named alone selects it, as when
        // a build names only the register and the symbol.
        let kind = self.ssp_guard_kind.or_else(|| {
            let named = self.ssp_guard_reg.is_some()
                || self.ssp_guard_offset.is_some()
                || !self.codegen.stack_protect.guard_symbol.is_empty();
            (named && target.is_x86_64()).then_some("tls")
        });
        if let Some(kind) = kind {
            self.codegen.stack_protect.guard = match kind {
                "global" => badc::StackGuard::Global,
                "tls" => {
                    if !target.is_x86_64() {
                        return Err(ParseError::diag(
                            "badc: error: `-mstack-protector-guard=tls` is an x86-64 form; \
                             use `global` or `sysreg`",
                        ));
                    }
                    let seg = match self.ssp_guard_reg.as_deref() {
                        None => badc::GuardSeg::for_code_model(self.codegen.code_model),
                        Some("fs") => badc::GuardSeg::Fs,
                        Some("gs") => badc::GuardSeg::Gs,
                        Some(other) => {
                            return Err(ParseError::diag(format!(
                                "badc: error: unsupported argument `{other}` to \
                                 `-mstack-protector-guard-reg=` under `=tls` (supported: fs, gs)"
                            )));
                        }
                    };
                    badc::StackGuard::Tls {
                        seg,
                        offset: self.ssp_guard_offset.unwrap_or(badc::SYSV_TLS_GUARD_OFFSET),
                    }
                }
                _ => {
                    if !target.is_aarch64() {
                        return Err(ParseError::diag(
                            "badc: error: `-mstack-protector-guard=sysreg` is an aarch64 form; \
                             use `global` or `tls`",
                        ));
                    }
                    let (Some(reg), Some(offset)) =
                        (self.ssp_guard_reg.as_deref(), self.ssp_guard_offset)
                    else {
                        return Err(ParseError::diag(
                            "badc: error: `-mstack-protector-guard=sysreg` needs both \
                             `-mstack-protector-guard-reg=` and `-mstack-protector-guard-offset=`",
                        ));
                    };
                    let Some(sysreg) = badc::stack_guard_sysreg(reg) else {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-mstack-protector-guard-reg={reg}` names no \
                             AArch64 system register"
                        )));
                    };
                    badc::StackGuard::Sysreg { sysreg, offset }
                }
            };
        } else if self.ssp_guard_reg.is_some() || self.ssp_guard_offset.is_some() {
            return Err(ParseError::diag(
                "badc: error: `-mstack-protector-guard-reg=` / \
                 `-mstack-protector-guard-offset=` need `-mstack-protector-guard=`",
            ));
        }
        if !self.codegen.stack_protect.guard_symbol.is_empty() && self.ssp_guard_offset.is_some() {
            return Err(ParseError::diag(
                "badc: error: `-mstack-protector-guard-symbol=` and \
                 `-mstack-protector-guard-offset=` are mutually exclusive",
            ));
        }
        if !self.codegen.stack_protect.guard_symbol.is_empty()
            && !matches!(
                self.codegen.stack_protect.guard,
                badc::StackGuard::Global | badc::StackGuard::Tls { .. }
            )
        {
            return Err(ParseError::diag(
                "badc: error: `-mstack-protector-guard-symbol=` applies to the \
                 `global` and `tls` guard forms only",
            ));
        }
        Ok(())
    }

    /// The AArch64 architecture options: `-march=<arch>[+<mod>...]` or,
    /// without one, `-mcpu=<cpu>[+<mod>...]` gives the extensions, the last
    /// of each counting; a modifier `<ext>` enables and `no<ext>` disables,
    /// in order, with the dependencies between extensions. `native` names
    /// the host's.
    /// `-mtune=` takes a CPU and changes nothing. An extension whose
    /// intrinsics badc does not implement in full is refused when a modifier
    /// enables it.
    fn apply_aarch64_isa(&mut self, target: Target) -> Result<(), ParseError> {
        if !target.is_aarch64() {
            if self.mcpu.is_some() {
                return Err(ParseError::diag(
                    "badc: error: `-mcpu=` names an AArch64 CPU; the x86-64 targets take none",
                ));
            }
            if let Some(arg) = self.aarch64_args.first() {
                return Err(ParseError::diag(format!(
                    "badc: error: `{arg}` is an AArch64 option; the x86-64 targets take none"
                )));
            }
            return Ok(());
        }
        let mut march = None;
        for arg in &self.isa_args {
            if let Some(spec) = arg.strip_prefix("-march=") {
                march = Some(spec.to_string());
            } else if matches!(&arg[..], "-mno-sse" | "-mgeneral-regs-only") {
                // Each keeps the code off the FP / SIMD registers, set as it
                // was read; neither names an extension here.
            } else if let Some(cpu) = arg.strip_prefix("-mtune=") {
                if !(badc::Aarch64Features::is_cpu(cpu) || cpu == "native") {
                    return Err(ParseError::diag(format!(
                        "badc: error: unknown CPU `{cpu}` (-mtune=)"
                    )));
                }
            } else {
                let ext = arg.strip_prefix("-mno-").or(arg.strip_prefix("-m"));
                let what = match ext.map(badc::X86Features::classify) {
                    Some(badc::X86ExtOption::Unknown) | None => "is an x86 option",
                    Some(_) => "names an x86 extension",
                };
                return Err(ParseError::diag(format!(
                    "badc: error: `{arg}` {what}; the AArch64 targets take `-march=` and `-mcpu=`"
                )));
            }
        }
        let (option, spec) = match (march, &self.mcpu) {
            (Some(spec), _) => ("-march", spec),
            (None, Some(spec)) => ("-mcpu", spec.clone()),
            (None, None) => return Ok(()),
        };
        // The CPU `-march=` overrides is still checked.
        if let Some(cpu) = self
            .mcpu
            .as_deref()
            .map(|s| s.split('+').next().unwrap_or(""))
            && !(badc::Aarch64Features::is_cpu(cpu) || cpu == "native")
        {
            return Err(ParseError::diag(format!(
                "badc: error: unknown CPU `{cpu}` (-mcpu=)"
            )));
        }
        let mut parts = spec.split('+');
        let base = parts.next().unwrap_or("");
        let mut features = match base {
            "native" => native_aarch64_features().ok_or_else(|| {
                ParseError::diag(format!(
                    "badc: error: `{option}=native` names the host's CPU, and the host is \
                     not AArch64"
                ))
            })?,
            _ if option == "-march" => badc::Aarch64Features::for_arch(base).ok_or_else(|| {
                ParseError::diag(format!(
                    "badc: error: unknown architecture `{base}` (-march=)"
                ))
            })?,
            _ => badc::Aarch64Features::for_cpu(base).ok_or_else(|| {
                ParseError::diag(format!("badc: error: unknown CPU `{base}` (-mcpu=)"))
            })?,
        };
        for modifier in parts {
            features.apply(modifier).map_err(|e| {
                ParseError::diag(match e {
                    badc::Aarch64ExtError::Unknown => {
                        format!("badc: error: unknown extension `{modifier}` ({option}={spec})")
                    }
                    badc::Aarch64ExtError::Unimplemented(f) => format!(
                        "badc: error: `+{modifier}` ({option}={spec}) enables `{f}`, whose \
                         intrinsics badc does not implement in full"
                    ),
                })
            })?;
        }
        self.front.aarch64_features = Some(features);
        if option == "-mcpu" && base != "native" {
            self.front.cpu_name = Some(base.to_string());
        }
        Ok(())
    }

    /// The x86 extension options: the last `-march=` gives the base set,
    /// and each `-m<ext>` / `-mno-<ext>` adds or removes on top in order.
    /// `-mtune=` changes nothing. An extension outside
    /// [`badc::X86Features`] is refused when enabled. x86-64 code assumes
    /// x86-64-v3: a CPU without it is not applied, an unsupported option
    /// `-Wno-error=` lowers, and `-mno-<ext>` of an extension of it the code
    /// generator emits is refused, unless `-mno-sse` keeps the code off the
    /// vector registers it uses. `-mno-sse` and
    /// `-mgeneral-regs-only` withdraw the extensions that need SSE; `-msse`,
    /// `-msse2` and an extension that needs SSE bring the registers back, in
    /// command-line order.
    fn apply_x86_isa(&mut self, target: Target) -> Result<(), ParseError> {
        // The firmware does not enable the state of the vector registers.
        if target == Target::UefiX64 {
            let general = String::from("-mgeneral-regs-only");
            self.isa_args.insert(0, general);
        }
        if self.isa_args.is_empty() || !target.is_x86_64() {
            return Ok(());
        }
        // `-m16` / `-m32` units are assembly, which these options name the
        // CPU and conventions of; the assembler encodes each instruction as
        // written, so they change nothing.
        if self.codegen.code_mode_flag.is_some() {
            return Ok(());
        }
        let mut features = badc::X86Features::NONE;
        let mut no_fp = false;
        for arg in self.isa_args.iter().rev() {
            if let Some(cpu) = arg.strip_prefix("-march=") {
                let named = march(cpu)?;
                if named.covers_baseline() {
                    features = named;
                    self.front.cpu_name = (cpu != "native").then(|| cpu.to_string());
                } else {
                    let text = format!(
                        "`{arg}` is not applied: x86-64 code assumes x86-64-v3, which the CPU lacks"
                    );
                    self.unapplied
                        .push((badc::diag::Code::UNSUPPORTED_OPTION, text));
                }
                break;
            }
        }
        let cpu = features;
        for arg in &self.isa_args.clone() {
            if matches!(&arg[..], "-mno-sse" | "-mgeneral-regs-only") {
                no_fp = true;
                features = features.without_sse(cpu);
                if arg == "-mgeneral-regs-only" {
                    features = features.with_mmx(false);
                }
            } else if matches!(&arg[..], "-msse" | "-msse2") {
                no_fp = false;
            } else if arg == "-mno-mmx" {
                features = features.with_mmx(false);
            } else if matches!(&arg[..], "-mno-sse2" | "-mno-80387" | "-mno-fp-ret-in-387") {
                // Floating point uses SSE2, and `long double` the x87; under
                // `-mno-sse` no code uses either.
                if !no_fp {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{arg}` needs `-mno-sse` before it: badc's floating-point \
                         code uses SSE2 and the x87"
                    )));
                }
            } else if arg == "-mhard-float" {
            } else if arg == "-mskip-rax-setup" {
                let text = format!("`{arg}` is not applied: badc sets `al` before a variadic call");
                self.unapplied
                    .push((badc::diag::Code::IGNORED_OPTIMIZATION_ARGUMENT, text));
            } else if let Some((option, n)) = arg.split_once('=')
                && matches!(
                    option,
                    "-mregparm" | "-mpreferred-stack-boundary" | "-mincoming-stack-boundary"
                )
            {
                self.x86_convention(option, n, arg)?;
            } else if let Some(cpu) = arg.strip_prefix("-mtune=") {
                if !(badc::X86Features::is_cpu(cpu)
                    || matches!(cpu, "generic" | "intel" | "native"))
                {
                    return Err(ParseError::diag(format!(
                        "badc: error: unknown CPU `{cpu}` (-mtune=)"
                    )));
                }
            } else if let Some(ext) = arg.strip_prefix("-mno-") {
                match badc::X86Features::baseline_ext(ext) {
                    Some(true) if no_fp => {}
                    Some(_) => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `{arg}`: x86-64 code assumes x86-64-v3, which \
                             includes the extension"
                        )));
                    }
                    None => {}
                }
                features.disable(ext);
            } else if arg == "-mmmx" {
                features = features.with_mmx(true);
            } else if arg.starts_with("-march=") {
            } else if let Some(ext) = arg.strip_prefix("-m") {
                if matches!(badc::X86Features::classify(ext), badc::X86ExtOption::Absent) {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{arg}`: badc does not implement the extension's \
                         intrinsics"
                    )));
                }
                features.enable(ext);
                no_fp &= !badc::X86Features::needs_sse(ext);
            }
        }
        self.codegen.x86_features = features;
        self.codegen.no_fp_regs = no_fp;
        self.front.x86_isa_chosen = true;
        Ok(())
    }

    /// WebAssembly proposal flags (`-msimd128`, `-mtail-call`, `-matomics`,
    /// `-fwasm-exceptions` and their negated forms), resolved in command-line
    /// order and refused on non-WebAssembly targets.
    fn apply_wasm_isa(&mut self, target: Target) -> Result<(), ParseError> {
        if !target.is_wasm() {
            if let Some(arg) = self.wasm_args.first() {
                return Err(ParseError::diag(format!(
                    "badc: error: `{arg}` is a WebAssembly option; only WebAssembly targets take it"
                )));
            }
            return Ok(());
        }
        let mut simd128 = false;
        let mut tail_call = false;
        let mut exceptions = false;
        let mut atomics = false;
        for arg in &self.wasm_args {
            match arg.as_str() {
                "-msimd128" => simd128 = true,
                "-mno-simd128" => simd128 = false,
                "-mtail-call" => tail_call = true,
                "-mno-tail-call" => tail_call = false,
                "-fwasm-exceptions" => exceptions = true,
                "-fno-wasm-exceptions" => exceptions = false,
                "-matomics" => atomics = true,
                "-mno-atomics" => atomics = false,
                _ => {}
            }
        }
        self.codegen.wasm_simd128 = simd128;
        self.codegen.wasm_tail_call = tail_call;
        self.codegen.wasm_exceptions = exceptions;
        self.codegen.wasm_atomics = atomics;
        Ok(())
    }

    /// `-mregparm=` and the stack-boundary options on x86-64: `-mregparm=`
    /// is an i386 convention; badc keeps the psABI's 16-byte stack
    /// alignment, which satisfies a boundary up to 2^4 at a call and assumes
    /// it on entry.
    fn x86_convention(&mut self, option: &str, n: &str, arg: &str) -> Result<(), ParseError> {
        let range = if option == "-mregparm" { 0..=3 } else { 3..=12 };
        let n = n
            .parse::<u32>()
            .ok()
            .filter(|n| range.contains(n))
            .ok_or_else(|| {
                ParseError::diag(format!(
                    "badc: error: `{arg}` takes {} to {}",
                    range.start(),
                    range.end()
                ))
            })?;
        let why = match option {
            "-mregparm" => "it is an i386 convention",
            _ if n == 4 => return Ok(()),
            "-mpreferred-stack-boundary" if n > 4 => return Ok(()),
            _ => "badc assumes the psABI's 16-byte stack alignment on entry",
        };
        let text = format!("`{arg}` is not applied: {why}");
        self.unapplied
            .push((badc::diag::Code::UNSUPPORTED_OPTION, text));
        Ok(())
    }

    /// gcc's `__pic__` / `__PIC__` and, for the PIE flags, `__pie__` /
    /// `__PIE__` on an ELF target, valued by the last PIC flag; the
    /// Mach-O and PE targets predefine `__PIC__` whatever the flags.
    /// `-D` and `-U` still win.
    fn define_pic_macros(&mut self, target: Target) {
        if target.binary_format() != badc::BinaryFormat::Elf || !self.codegen.fpic {
            return;
        }
        let pic = self.codegen.pic_level;
        let pie = if self.codegen.fpie { pic } else { 0 };
        for (name, value) in [
            ("__pic__", pic),
            ("__PIC__", pic),
            ("__pie__", pie),
            ("__PIE__", pie),
        ] {
            if value != 0 && !self.front.defines.iter().any(|(n, _)| n == name) {
                self.front
                    .defines
                    .push((name.to_string(), value.to_string()));
            }
        }
    }

    /// `-pie` / `-no-pie` pick the form of an executable the link
    /// writes, which `--freestanding` fixes and only ELF leaves open.
    fn check_exec_form(&self, mode: Mode, target: Target) -> Result<(), ParseError> {
        if mode != Mode::NativeExecutable || self.compile_only {
            return Ok(());
        }
        if self.freestanding && self.link.pie == Some(true) && self.link.script_path.is_none() {
            return Err(ParseError::diag(
                "badc: error: `-pie` contradicts `--freestanding`, whose image is \
                 placed at its link address",
            ));
        }
        let format = target.binary_format();
        if self.link.pie == Some(false) && format != badc::BinaryFormat::Elf {
            return Err(ParseError::diag(format!(
                "badc: error: `-no-pie` places an ELF executable at its link address; \
                 a {} executable is always position-independent",
                format.name()
            )));
        }
        Ok(())
    }

    /// The kernel model rewrites external addresses into sign-extended
    /// 32-bit absolutes, defined by the x86-64 psABI for images linked
    /// in the top 2GB. It shapes relocatable output only, since badc
    /// links no image there, and `-fPIC` contradicts it. `tiny` is an
    /// aarch64 model.
    fn check_code_model(&self, mode: Mode, target: Target) -> Result<(), ParseError> {
        if self.code_model_tiny && !matches!(target, Target::ElfAarch64(_)) {
            return Err(ParseError::diag(
                "badc: error: `-mcmodel=tiny` requires an aarch64 ELF target \
                 (--target=linux-aarch64)",
            ));
        }
        if self.codegen.code_model != badc::CodeModel::Kernel {
            return Ok(());
        }
        if !matches!(target, Target::ElfX64(_)) {
            return Err(ParseError::diag(
                "badc: error: `-mcmodel=kernel` requires an x86-64 ELF target \
                 (--target=linux-x64)",
            ));
        }
        if self.codegen.fpic {
            return Err(ParseError::diag(
                "badc: error: code model `kernel` does not support \
                 position-independent output (-fPIC/-fPIE)",
            ));
        }
        // Modes that emit no native code (`-E`, --list-symbols, ...)
        // leave the flag inert.
        let emits_native = matches!(
            mode,
            Mode::NativeExecutable | Mode::SharedLibrary | Mode::Jit | Mode::Interp
        );
        if emits_native && !self.compile_only {
            return Err(ParseError::diag(
                "badc: error: `-mcmodel=kernel` shapes relocatable objects; \
                 it requires `-c` or `--ar`",
            ));
        }
        Ok(())
    }
}
