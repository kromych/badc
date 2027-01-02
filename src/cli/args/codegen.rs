//! Code generation, hardening and instrumentation options.

use super::{Args, ParseError, Parser, operand, parse_c_integer};

impl Parser {
    /// Optimization, machine and hardening options.
    pub(super) fn codegen_option(&mut self, arg: &str) -> Result<bool, ParseError> {
        let code = &mut self.codegen;
        match arg {
            // The optimizer has a single level; every `-O<n>` form maps
            // onto it, since a build system may pass any of them. `-O0`
            // explicitly disables it (and overrides an earlier `-O` on
            // the same command line).
            "--optimize" | "-O" | "-O1" | "-O2" | "-O3" | "-Os" | "-Oz" | "-Ofast" | "-Og" => {
                (self.front.optimize, self.optimize_given) = (true, true);
            }
            "-O0" => (self.front.optimize, self.optimize_given) = (false, true),
            s if s.starts_with("--target=") => {
                self.target_spec = Some(s["--target=".len()..].to_string());
            }
            #[cfg(feature = "modula2")]
            "--m2-dialect=iso" => self.m2_dialect = Some(badc::m2::Dialect::Iso),
            #[cfg(feature = "modula2")]
            "--m2-dialect=pim" => self.m2_dialect = Some(badc::m2::Dialect::Pim),
            #[cfg(feature = "modula2")]
            "--m2-dialect=gm2-iso" => self.m2_dialect = Some(badc::m2::Dialect::Gm2Iso),
            #[cfg(feature = "modula2")]
            "--m2-dialect=gm2-pim" => self.m2_dialect = Some(badc::m2::Dialect::Gm2Pim),
            #[cfg(feature = "modula2")]
            "-fextended-opaque" | "-fno-extended-opaque" => {
                self.front.m2_extended_opaque = arg == "-fextended-opaque";
            }
            #[cfg(feature = "modula2")]
            s if s.starts_with("--m2-dialect=") => {
                return Err(ParseError::diag(format!(
                    "badc: error: unknown Modula-2 dialect `{}` (expected `iso`, `pim`, \
                     `gm2-iso` or `gm2-pim`)",
                    &s["--m2-dialect=".len()..]
                )));
            }
            #[cfg(feature = "modula2")]
            "--m2-no-stdlib" => self.front.m2_no_stdlib = true,
            #[cfg(feature = "modula2")]
            "--m2-checks" => self.front.m2_no_checks = false,
            #[cfg(feature = "modula2")]
            "--m2-no-checks" => self.front.m2_no_checks = true,
            // The x86 code-mode selectors. `-m16` and `-m32` both put
            // the object out as ELFCLASS32 / EM_386; the encoding mode
            // itself comes from `.code16` / `.code32` in the source.
            // `-m31` (s390) and `-mx32` name ABIs badc has no encoder or
            // container for.
            "-m64" => {}
            "-m16" | "-m32" => code.code_mode_flag = Some(arg.to_string()),
            "-m31" | "-mx32" => {
                return Err(ParseError::diag(format!(
                    "badc: error: `{arg}` selects an ABI badc does not emit"
                )));
            }
            // Keep compiler-generated code off the floating-point / SIMD
            // register file: `-mno-sse` on x86_64 and `-mgeneral-regs-only`
            // on aarch64. Freestanding environments run with that register
            // file trapped, so any access faults.
            "-mno-sse" | "-mgeneral-regs-only" => {
                code.no_fp_regs = true;
                self.isa_args.push(arg.to_string());
            }
            // Keep a register out of the allocator.
            s if s.starts_with("-ffixed-") => {
                let name = &s["-ffixed-".len()..];
                if name.is_empty() {
                    return Err(ParseError::diag(
                        "badc: error: `-ffixed-` requires a register name",
                    ));
                }
                self.fixed_reg_names.push(name.to_string());
            }
            // AArch64 CPU selection. The base name picks a scheduling
            // model badc does not differentiate; the extensions decide
            // the feature macros, resolved once the target is known.
            s if s.starts_with("-mcpu=") => self.mcpu = Some(s["-mcpu=".len()..].to_string()),
            // Keep every compiler-generated memory access naturally
            // aligned for its width. Code that runs with the MMU off
            // sees Device-typed memory, where an unaligned access raises
            // an alignment fault instead of being fixed up.
            "-mstrict-align" => code.strict_align = true,
            "-mno-strict-align" => code.strict_align = false,
            "-ffunction-sections" => code.function_sections = true,
            "-fno-function-sections" => code.function_sections = false,
            "-fdata-sections" => code.data_sections = true,
            "-fno-data-sections" => code.data_sections = false,
            // No jump or fused compare-and-jump crosses or ends on a
            // 32-byte boundary.
            "-mbranches-within-32B-boundaries" => code.branches_within_32b = Some(true),
            "-mno-branches-within-32B-boundaries" => code.branches_within_32b = Some(false),
            // The x86 baseline, which every x86-64 unit already targets,
            // the x87 and MMX register files, and the stack and register
            // conventions of a function.
            "-mmmx" | "-msse" | "-msse2" | "-mno-mmx" | "-mno-sse2" | "-mno-80387"
            | "-mno-fp-ret-in-387" | "-mhard-float" | "-mskip-rax-setup" => {
                self.isa_args.push(arg.to_string())
            }
            s if [
                "-mregparm=",
                "-mpreferred-stack-boundary=",
                "-mincoming-stack-boundary=",
            ]
            .iter()
            .any(|p| s.starts_with(p)) =>
            {
                self.isa_args.push(arg.to_string())
            }
            // The AArch64 data model badc emits, little-endian LP64.
            "-mlittle-endian" | "-mabi=lp64" => self.aarch64_args.push(arg.to_string()),
            // WebAssembly proposal feature toggles.
            "-msimd128"
            | "-mno-simd128"
            | "-mtail-call"
            | "-mno-tail-call"
            | "-matomics"
            | "-mno-atomics"
            | "-fwasm-exceptions"
            | "-fno-wasm-exceptions" => self.wasm_args.push(arg.to_string()),
            s if s.starts_with("-march=") || s.starts_with("-mtune=") => {
                self.isa_args.push(arg.to_string())
            }
            s if s
                .strip_prefix("-mno-")
                .or(s.strip_prefix("-m"))
                .is_some_and(|e| {
                    !matches!(badc::X86Features::classify(e), badc::X86ExtOption::Unknown)
                }) =>
            {
                self.isa_args.push(arg.to_string())
            }
            // Position-independent relocatable output: no absolute
            // relocation reaches the object, so a consumer that relocates
            // it wholesale at load can take it. The flags choose
            // relocation shapes; an executable's form is `-pie` /
            // `-no-pie`. The last one given wins.
            "-fPIC" | "-fpic" | "-fPIE" | "-fpie" => {
                code.fpic = true;
                code.fpie = matches!(arg, "-fPIE" | "-fpie");
                code.pic_level = if matches!(arg, "-fpic" | "-fpie") {
                    1
                } else {
                    2
                };
                code.fno_pic = false;
            }
            "-fno-pic" | "-fno-PIC" | "-fno-pie" | "-fno-PIE" => {
                code.fpic = false;
                code.fpie = false;
                code.fno_pic = true;
            }
            // `-fno-jump-tables`: a switch never dispatches through a
            // table, only through the compare tree. A build under
            // retpolines or indirect-branch tracking passes it, because a
            // table dispatch is an indirect branch such a build must not
            // take.
            "-fjump-tables" => code.jump_tables = true,
            "-fno-jump-tables" => code.jump_tables = false,
            // `-fconserve-stack`: the inliner's stack-growth bounds
            // tighten to gcc's values under the option.
            "-fconserve-stack" => code.conserve_stack = true,
            "-fno-conserve-stack" => code.conserve_stack = false,
            // gcc `-fno-zero-initialized-in-bss`: an object initialized to
            // zero stays in `.data`.
            "-fzero-initialized-in-bss" => code.zero_init_in_bss = true,
            "-fno-zero-initialized-in-bss" => code.zero_init_in_bss = false,
            // `-fno-optimize-sibling-calls`: every call returns into its
            // caller's frame, so a frame-pointer unwinder sees each caller
            // on the chain.
            "-foptimize-sibling-calls" => code.sibling_calls = Some(true),
            "-fno-optimize-sibling-calls" => code.sibling_calls = Some(false),
            "-fomit-frame-pointer" => code.omit_frame_pointer = Some(true),
            "-fno-omit-frame-pointer" => code.omit_frame_pointer = Some(false),
            "-mred-zone" => code.red_zone = true,
            "-mno-red-zone" => code.red_zone = false,
            "-fplt" => code.no_plt = false,
            "-fno-plt" => code.no_plt = true,
            "-fasynchronous-unwind-tables" => code.async_unwind_tables = true,
            "-fno-asynchronous-unwind-tables" => code.async_unwind_tables = false,
            "-funwind-tables" => code.unwind_tables = true,
            "-fno-unwind-tables" => code.unwind_tables = false,
            "-funroll-loops" => code.unroll_loops = true,
            "-fno-unroll-loops" => code.unroll_loops = false,
            "-ftree-vectorize" => {
                code.vectorize_loops = true;
                code.vectorize_slp = true;
            }
            "-fno-tree-vectorize" => {
                code.vectorize_loops = false;
                code.vectorize_slp = false;
            }
            "-ftree-loop-vectorize" => code.vectorize_loops = true,
            "-fno-tree-loop-vectorize" => code.vectorize_loops = false,
            "-ftree-slp-vectorize" => code.vectorize_slp = true,
            "-fno-tree-slp-vectorize" => code.vectorize_slp = false,
            // badc emits every atomic operation inline and never calls the
            // `__aarch64_*` helpers `-moutline-atomics` selects.
            "-mno-outline-atomics" => self.aarch64_args.push(arg.to_string()),
            // gcc `-fmin-function-alignment=N`: every function entry
            // lands on a multiple of N, never skipping a large gap as
            // `-falign-functions` may.
            s if s.starts_with("-fmin-function-alignment=") => {
                let spec = &s["-fmin-function-alignment=".len()..];
                code.min_function_alignment = match spec.parse::<u32>() {
                    Ok(n) if n.is_power_of_two() => n,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-fmin-function-alignment=` takes a \
                             power of two, got `{spec}`"
                        )));
                    }
                };
            }
            // `-falign-functions=N[:M[:N2[:M2]]]`: function entries on the
            // power of two at or above N. The option lets an entry stay
            // unaligned when that pads past M - 1 bytes; badc always aligns,
            // which a reader of the entry addresses (patch sites aligned for
            // `-fpatchable-function-entry`) relies on.
            s if s.starts_with("-falign-functions=") => {
                let spec = &s["-falign-functions=".len()..];
                code.align_functions = match spec.split(':').next().map(str::parse::<u32>) {
                    Some(Ok(n)) => n.max(1).next_power_of_two(),
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-falign-functions=` takes a byte count, got `{spec}`"
                        )));
                    }
                };
            }
            "-falign-functions" | "-fno-align-functions" => code.align_functions = 1,
            // `-fpatchable-function-entry=N[,M]`: N NOPs at every
            // function entry, M of them ahead of the symbol, recorded per
            // function in `__patchable_function_entries`.
            s if s.starts_with("-fpatchable-function-entry=") => {
                let spec = &s["-fpatchable-function-entry=".len()..];
                let (n, m) = spec.split_once(',').unwrap_or((spec, "0"));
                code.patchable_function_entry = match (n.parse::<u32>(), m.parse::<u32>()) {
                    (Ok(nops), Ok(before)) if before <= nops => {
                        badc::PatchableEntry { nops, before }
                    }
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-fpatchable-function-entry=` takes `N[,M]` \
                             with M <= N, got `{spec}`"
                        )));
                    }
                };
            }
            "-pg" => code.profiling.enabled = true,
            "-mfentry" | "-mno-fentry" => {
                code.profiling.fentry = arg == "-mfentry";
                self.mcount_modifiers.push(arg.to_string());
            }
            "-mrecord-mcount" | "-mno-record-mcount" => {
                code.profiling.record_mcount = arg == "-mrecord-mcount";
                self.mcount_modifiers.push(arg.to_string());
            }
            "-mnop-mcount" | "-mno-nop-mcount" => {
                code.profiling.nop_mcount = arg == "-mnop-mcount";
                self.mcount_modifiers.push(arg.to_string());
            }
            // Code model for `-c` objects. `small` is the default;
            // `kernel` switches external-address materialization to the
            // sign-extended 32-bit absolute form and is validated against
            // the target below. The remaining psABI models are not
            // implemented.
            s if s.starts_with("-mcmodel=") => {
                code.code_model = match &s["-mcmodel=".len()..] {
                    "small" => badc::CodeModel::Small,
                    "kernel" => badc::CodeModel::Kernel,
                    // aarch64 `tiny` narrows the layout contract to
                    // +/-1MiB; the small-model form stays valid under it,
                    // so it lowers as small. Validated against the target
                    // below.
                    "tiny" => {
                        self.code_model_tiny = true;
                        badc::CodeModel::Small
                    }
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported code model `{other}` in \
                             `-mcmodel=` (supported: small, kernel; \
                             aarch64 also: tiny)"
                        )));
                    }
                };
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Speculative-execution mitigations and the stack protector, in
    /// gcc's spellings. An argument that is not implemented is rejected
    /// rather than ignored: a hardening flag that compiles but does
    /// nothing leaves the caller believing the output is mitigated.
    pub(super) fn hardening_option(
        &mut self,
        arg: &str,
        iter: &mut Args<'_>,
    ) -> Result<bool, ParseError> {
        const X86: [&str; 4] = [
            "-mindirect-branch=",
            "-mfunction-return=",
            "-mharden-sls=",
            "-fcf-protection=",
        ];
        if X86.iter().any(|p| arg.starts_with(p)) {
            self.x86_mitigation_flags.push(arg.to_string());
        }
        let code = &mut self.codegen;
        match arg {
            // clang's MinGW `-mguard=`: `cf` checks the image's indirect calls
            // and links the guard tables, `cf-nochecks` only links them.
            "-mguard=cf" | "-mguard=cf-nochecks" | "-mguard=none" => {
                code.hardening.guard_cf = arg == "-mguard=cf";
                self.link.pe.guard_cf = arg != "-mguard=none";
            }
            s if s.starts_with("-mguard=") => {
                return Err(ParseError::diag(format!(
                    "badc: error: unsupported argument `{}` to `-mguard=` \
                     (supported: cf, cf-nochecks, none)",
                    &s["-mguard=".len()..]
                )));
            }
            // Speculative-execution mitigations. An argument that is not
            // implemented is rejected rather than ignored: a hardening
            // flag that compiles but does nothing leaves the caller
            // believing the output is mitigated. The `thunk` kind wants a
            // comdat thunk body in the object, which badc does not
            // produce.
            s if s.starts_with("-mindirect-branch=") => {
                code.hardening.indirect_branch = match &s["-mindirect-branch=".len()..] {
                    "keep" => badc::IndirectBranch::Keep,
                    "thunk-extern" => badc::IndirectBranch::ThunkExtern,
                    "thunk-inline" => badc::IndirectBranch::ThunkInline,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{other}` to `-mindirect-branch=` \
                             (supported: keep, thunk-extern, thunk-inline)"
                        )));
                    }
                };
            }
            s if s.starts_with("-mfunction-return=") => {
                code.hardening.function_return_thunk = match &s["-mfunction-return=".len()..] {
                    "keep" => false,
                    "thunk-extern" => true,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{other}` to `-mfunction-return=` \
                             (supported: keep, thunk-extern)"
                        )));
                    }
                };
            }
            // Already unconditional: every compiler-generated indirect
            // branch takes its target from a register. The CS prefix
            // applies to the generated-thunk kinds only, none to
            // `thunk-extern`.
            "-mindirect-branch-register" | "-mindirect-branch-cs-prefix" => {}
            s if s.starts_with("-mharden-sls=") => {
                for kind in s["-mharden-sls=".len()..].split(',') {
                    match kind {
                        "none" => {
                            code.hardening.sls_return = false;
                            code.hardening.sls_indirect_jmp = false;
                        }
                        "return" => code.hardening.sls_return = true,
                        "indirect-jmp" => code.hardening.sls_indirect_jmp = true,
                        "all" => {
                            code.hardening.sls_return = true;
                            code.hardening.sls_indirect_jmp = true;
                        }
                        other => {
                            return Err(ParseError::diag(format!(
                                "badc: error: unsupported argument `{other}` to `-mharden-sls=` \
                                 (supported: none, return, indirect-jmp, all)"
                            )));
                        }
                    }
                }
            }
            // `-fcf-protection=<kind>`: x86 control-flow enforcement.
            // `branch` is indirect-branch tracking, the `endbr64` landing
            // pads. `return` and `full` add the shadow stack, which needs
            // a return path badc does not emit.
            s if s.starts_with("-fcf-protection=") => {
                code.hardening.cf_protection_branch = match &s["-fcf-protection=".len()..] {
                    "none" => false,
                    "branch" => true,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{other}` to `-fcf-protection=` \
                             (supported: none, branch)"
                        )));
                    }
                };
            }
            // A `+`-joined AArch64 feature list. `standard` stands for
            // `bti+pac-ret`; `leaf` modifies the `pac-ret` before
            // it. The `b-key` modifier and `gcs` are rejected: an
            // accepted-but-ignored spelling would build an object that
            // claims a protection it does not carry.
            s if s.starts_with("-mbranch-protection=") => {
                self.branch_protection_flag = Some(s.to_string());
                let mut prev = "";
                for feature in s["-mbranch-protection=".len()..].split('+') {
                    match feature {
                        "none" => {
                            code.hardening.bti = false;
                            code.hardening.pac_ret = false;
                            code.hardening.pac_ret_leaf = false;
                        }
                        "bti" => code.hardening.bti = true,
                        "pac-ret" => code.hardening.pac_ret = true,
                        "leaf" if prev == "pac-ret" => code.hardening.pac_ret_leaf = true,
                        "standard" => {
                            code.hardening.bti = true;
                            code.hardening.pac_ret = true;
                        }
                        other => {
                            return Err(ParseError::diag(format!(
                                "badc: error: unsupported feature `{other}` in \
                                 `-mbranch-protection=` (supported: none, bti, \
                                 pac-ret, pac-ret+leaf, standard)"
                            )));
                        }
                    }
                    prev = feature;
                }
            }
            // `-fstack-protector*`: which functions carry a stack
            // canary, judged by their declared automatic objects.
            "-fno-stack-protector" => code.stack_protect.mode = badc::StackProtector::Off,
            "-fstack-protector" => code.stack_protect.mode = badc::StackProtector::Basic,
            "-fstack-protector-strong" => code.stack_protect.mode = badc::StackProtector::Strong,
            "-fstack-protector-all" => code.stack_protect.mode = badc::StackProtector::All,
            // Every stack allocation past a page probes each page it enters,
            // so the protection is in place whatever the option says.
            "-fstack-clash-protection" | "-fno-stack-clash-protection" => {}
            // gcc `--param <name>=<value>`, in both the separate-argument
            // and joined spellings. `ssp-buffer-size` is the only name
            // with an effect here; an unrecognized one is rejected rather
            // than dropped, so a tuning request cannot pass silently.
            s if s == "--param" || s.starts_with("--param=") => {
                let spec = if s == "--param" {
                    operand(iter, "badc: error: `--param` takes an argument")?
                } else {
                    s["--param=".len()..].to_string()
                };
                let Some((name, value)) = spec.split_once('=') else {
                    return Err(ParseError::diag(format!(
                        "badc: error: `--param` takes `<name>=<value>`, got `{spec}`"
                    )));
                };
                // A sanitizer's tuning applies to instrumentation badc does
                // not emit, which the sanitizer's own option reports.
                if ["asan-", "hwasan-", "tsan-"]
                    .iter()
                    .any(|p| name.starts_with(p))
                {
                    return Ok(true);
                }
                if name != "ssp-buffer-size" {
                    return Err(ParseError::diag(format!(
                        "badc: error: unsupported `--param` name `{name}` \
                         (supported: ssp-buffer-size)"
                    )));
                }
                code.stack_protect.buffer_size = match value.parse::<u32>() {
                    Ok(n) if n > 0 => n,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `ssp-buffer-size` takes a positive \
                             integer, got `{value}`"
                        )));
                    }
                };
            }
            // `-mstack-protector-guard=`: where the guard value lives.
            // `tls` is the x86-64 segment-relative form, `sysreg` the
            // aarch64 system-register form, `global` the
            // `__stack_chk_guard` object. Validated against the target
            // once the loop ends.
            s if s.starts_with("-mstack-protector-guard=") => {
                self.ssp_guard_kind = Some(match &s["-mstack-protector-guard=".len()..] {
                    "global" => "global",
                    "tls" => "tls",
                    "sysreg" => "sysreg",
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{other}` to \
                             `-mstack-protector-guard=` (supported: global, tls, sysreg)"
                        )));
                    }
                });
            }
            s if s.starts_with("-mstack-protector-guard-reg=") => {
                self.ssp_guard_reg = Some(s["-mstack-protector-guard-reg=".len()..].to_string());
            }
            s if s.starts_with("-mstack-protector-guard-offset=") => {
                let spec = &s["-mstack-protector-guard-offset=".len()..];
                self.ssp_guard_offset = Some(parse_c_integer(spec).ok_or_else(|| {
                    ParseError::diag(format!(
                        "badc: error: `-mstack-protector-guard-offset=` takes \
                         an integer, got `{spec}`"
                    ))
                })?);
            }
            s if s.starts_with("-mstack-protector-guard-symbol=") => {
                let spec = &s["-mstack-protector-guard-symbol=".len()..];
                code.stack_protect.guard_symbol =
                    badc::GuardSymbol::new(spec).ok_or_else(|| {
                        ParseError::diag(format!(
                            "badc: error: `-mstack-protector-guard-symbol=` takes \
                             a symbol name of 1 to {} bytes, got `{spec}`",
                            badc::GuardSymbol::CAP
                        ))
                    })?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// The checks and groups a `-fsanitize=` list names, and where `all` may
/// stand, for a refusal to show.
fn sanitize_choices() -> String {
    let checks: Vec<&str> = (badc::SanitizerCheck::ALL.iter())
        .map(|c| c.name())
        .collect();
    format!(
        "\n  checks: {}\n  Linux AArch64: shadow-call-stack\n  groups: {}\n  `all` (every check): -fno-sanitize=, -fsanitize-trap=, \
         -fno-sanitize-trap=, -fsanitize-recover=, -fno-sanitize-recover=",
        checks.join(", "),
        badc::SanitizerCheck::GROUPS.join(", ")
    )
}

/// gcc's `-fsanitize=` names (GCC manual, "Instrumentation Options").
const GCC_SANITIZERS: &[&str] = &[
    "address",
    "kernel-address",
    "hwaddress",
    "kernel-hwaddress",
    "pointer-compare",
    "pointer-subtract",
    "thread",
    "leak",
    "undefined",
    "shift",
    "shift-exponent",
    "shift-base",
    "integer-divide-by-zero",
    "unreachable",
    "vla-bound",
    "null",
    "return",
    "signed-integer-overflow",
    "bounds",
    "bounds-strict",
    "alignment",
    "object-size",
    "float-divide-by-zero",
    "float-cast-overflow",
    "nonnull-attribute",
    "returns-nonnull-attribute",
    "bool",
    "enum",
    "vptr",
    "pointer-overflow",
    "builtin",
];

/// Apply a `-fsanitize` family option to `s`, a list of checks and groups.
/// Enabling a gcc sanitizer badc does not implement returns its name, for
/// the caller to report; enabling any other name that is neither a check
/// nor a group is refused; disabling, trapping or recovering one is
/// accepted, as it is never on. `all`, as an empty list, names every check
/// where checks are turned off, trapped or recovered; it enables nothing,
/// so `-fsanitize=all` is refused.
pub(super) fn sanitize_option(
    s: &mut badc::Sanitize,
    shadow_call_stack: &mut bool,
    arg: &str,
) -> Result<Vec<String>, ParseError> {
    let (flag, list) = arg.split_once('=').unwrap_or((arg, ""));
    let every = (badc::SanitizerCheck::ALL.iter()).fold(0, |m, c| m | c.bit());
    let mut bits = 0;
    let mut absent = Vec::new();
    for name in list.split(',').filter(|n| !n.is_empty()) {
        // This sanitizer has no reporting checks, so it is separate
        // from the UBSan groups and their trap and recovery policies.
        if name == "shadow-call-stack" {
            match flag {
                "-fsanitize" => *shadow_call_stack = true,
                "-fno-sanitize" => *shadow_call_stack = false,
                _ => {}
            }
            continue;
        }
        match badc::SanitizerCheck::named(name) {
            Some(b) => bits |= b,
            None if GCC_SANITIZERS.contains(&name) => {
                if flag == "-fsanitize" {
                    absent.push(name.to_string());
                }
            }
            None if name == "all" && flag == "-fsanitize" => {
                return Err(ParseError::plain(format!(
                    "badc: error: -fsanitize=all: `all` enables no check; name the checks or \
                     a group{}",
                    sanitize_choices()
                )));
            }
            None if name == "all" => bits |= every,
            None if flag.starts_with("-fno-") => {}
            None => {
                return Err(ParseError::plain(format!(
                    "badc: error: {flag}={name}: `{name}` is neither a check nor a group{}",
                    sanitize_choices()
                )));
            }
        }
    }
    let some = if list.is_empty() { every } else { bits };
    match flag {
        "-fsanitize" if !list.is_empty() => s.enabled |= bits,
        "-fno-sanitize" => {
            s.enabled &= !some;
            if list.is_empty() || list.split(',').any(|n| n == "all") {
                *shadow_call_stack = false;
            }
        }
        "-fsanitize-trap" | "-fsanitize-undefined-trap-on-error" => s.trap |= some,
        "-fno-sanitize-trap" => s.trap &= !some,
        "-fsanitize-recover" => s.recover |= some,
        "-fno-sanitize-recover" => s.recover &= !some,
        _ => return Err(ParseError::plain(format!("badc: unknown option `{arg}`"))),
    }
    Ok(absent)
}
