//! Native emission options, frame protection, and function entry policy.

use super::*;

/// Which x86-64 jump groups keep off 32-byte boundaries, which a core with
/// the update for Intel erratum SKX102 otherwise decodes on every pass
/// through: none, those of blocks inside a loop or of a function that calls
/// itself, or all. Calls and returns pad in those blocks unless it is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BranchPadding {
    Off,
    Loops,
    All,
}

/// Native code hardening, off in every field by default: with no
/// flag present the emitted code is byte-identical to an unhardened
/// build. Fields name the construct the backend changes rather than the
/// flag, so one field serves several spellings.
///
/// The x86_64 extern thunks are external by contract -- those flags
/// request a branch to a name the execution environment defines, so the
/// object carries an undefined symbol and a branch relocation, not a
/// generated thunk body. The inline form embeds the sequence at each
/// site and names nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hardening {
    /// `-mindirect-branch=`: how an indirect call or jump transfers.
    pub indirect_branch: IndirectBranch,
    /// `-mfunction-return=thunk-extern`: a return transfers to
    /// `__x86_return_thunk` instead of executing `ret`.
    pub function_return_thunk: bool,
    /// `-mharden-sls=return`: a trapping instruction follows a `ret`,
    /// leaving no architectural successor to speculate into.
    pub sls_return: bool,
    /// `-mharden-sls=indirect-jmp`: the same trap after an indirect
    /// jump, including the jump that enters an indirect-branch thunk.
    pub sls_indirect_jmp: bool,
    /// `-mbranch-protection=bti`: AArch64 BTI landing pads at function
    /// entries and at indirect-branch targets (Arm ARM D24.2.2).
    pub bti: bool,
    /// `-mbranch-protection=pac-ret`: AArch64 return-address signing.
    /// A function that spills the link register signs it against sp on
    /// entry (`paciasp`) and authenticates it before `ret` (`autiasp`).
    pub pac_ret: bool,
    /// `-mbranch-protection=pac-ret+leaf`: a function that keeps its
    /// return address in the link register signs it as well.
    pub pac_ret_leaf: bool,
    /// The return address is signed with key B (`pacibsp` / `autibsp`), as
    /// on Windows, where unwind code `pac_sign_lr` names that key and MSVC
    /// signs with it; key A elsewhere.
    pub pac_b_key: bool,
    /// `-fsanitize=shadow-call-stack`: on Linux AArch64 keep a second
    /// copy of a spilled return address on a per-thread stack. The runtime
    /// must initialize x18 to its next free slot and reserve x18 throughout.
    pub shadow_call_stack: bool,
    /// `-fzero-call-used-regs=used-gpr`: clear used volatile integer
    /// registers before a normal return. ABI result registers and
    /// registers reserved by `-ffixed-` are excluded.
    pub zero_call_used_gprs: bool,
    /// `-fcf-protection=branch`: x86_64 indirect-branch tracking. An
    /// `endbr64` opens every function and every indirect-branch target,
    /// which is the only instruction CET permits an indirect transfer to
    /// land on (Intel SDM Vol. 1, 18.3.1).
    pub cf_protection_branch: bool,
    /// `-mguard=cf`: a PE image's indirect call reaches its target through
    /// Control Flow Guard's check, as MSVC's `/guard:cf` makes it -- on
    /// x86-64 the call goes to `__guard_dispatch_icall_fptr` with the target
    /// in rax, on AArch64 `__guard_check_icall_fptr` takes it in x15 ahead
    /// of the `blr`.
    pub guard_cf: bool,
}

impl Hardening {
    /// Every mitigation off: the emitters keep their unhardened forms.
    pub const NONE: Self = Self {
        indirect_branch: IndirectBranch::Keep,
        function_return_thunk: false,
        sls_return: false,
        sls_indirect_jmp: false,
        bti: false,
        pac_ret: false,
        pac_ret_leaf: false,
        pac_b_key: false,
        shadow_call_stack: false,
        zero_call_used_gprs: false,
        cf_protection_branch: false,
        guard_cf: false,
    };
}

/// `-mindirect-branch=` lowering of an indirect call or jump (`thunk`,
/// which generates a comdat thunk body, is not implemented).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IndirectBranch {
    /// `keep`: the plain `call *%reg` / `jmp *%reg` forms.
    #[default]
    Keep,
    /// `thunk-extern`: transfer through `__x86_indirect_thunk_<reg>`.
    ThunkExtern,
    /// `thunk-inline`: the retpoline sequence embedded at the site,
    /// for objects that may not reference external symbols (a vDSO).
    ThunkInline,
}

/// `-fstack-protector*`: which functions get a stack canary. The per-
/// function decision reads `crate::badc_codegen::ir::SspFacts`, which the front
/// end records from the declared automatic objects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StackProtector {
    /// `-fno-stack-protector`: no function is protected.
    #[default]
    Off,
    /// `-fstack-protector`: a function holding a character array of at
    /// least [`StackProtect::buffer_size`] bytes (directly or as an
    /// aggregate member), or one that calls `alloca` / declares a
    /// variable-length array.
    Basic,
    /// `-fstack-protector-strong`: the above, plus a function holding an
    /// array of any element type, an aggregate with an array member, or
    /// an automatic object whose address the body takes.
    Strong,
    /// `-fstack-protector-all`: every function that has a frame.
    All,
}

/// `-mstack-protector-guard=`: where the canary value is read from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StackGuard {
    /// The target's ABI: `%fs:0x28` on Linux/x86-64 (`%gs:0x28` under
    /// the kernel code model), the `__stack_chk_guard` object on every
    /// other target.
    #[default]
    Abi,
    /// `global`: the `__stack_chk_guard` object, or the
    /// `-mstack-protector-guard-symbol=` name when one is given.
    Global,
    /// `tls` (x86-64): thread storage reached through a segment
    /// register. With a guard symbol the reference is `%seg:sym(%rip)`;
    /// without one it is `%seg:offset`.
    Tls { seg: GuardSeg, offset: i32 },
    /// `sysreg` (aarch64): `mrs` the system register whose `mrs`/`msr`
    /// selector field is `sysreg`, then load `offset` bytes above the
    /// value it yields.
    Sysreg { sysreg: u16, offset: i32 },
}

/// Segment register a `tls` stack guard is read through
/// (`-mstack-protector-guard-reg=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardSeg {
    /// `%fs`, the System V x86-64 thread pointer.
    Fs,
    /// `%gs`, the per-CPU base `swapgs` installs in kernel mode.
    Gs,
}

impl GuardSeg {
    /// The segment a guard is read through when none is named: `%gs`
    /// under the kernel code model, `%fs` otherwise.
    pub fn for_code_model(code_model: CodeModel) -> Self {
        match code_model {
            CodeModel::Kernel => GuardSeg::Gs,
            CodeModel::Small => GuardSeg::Fs,
        }
    }
}

/// Guard object name for `-mstack-protector-guard-symbol=`. Held inline
/// so [`NativeOptions`] stays `Copy` and const-constructible; a name
/// longer than [`Self::CAP`] is rejected by [`Self::new`] rather than
/// truncated.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct GuardSymbol {
    name: [u8; Self::CAP],
    len: u8,
}

impl Default for GuardSymbol {
    fn default() -> Self {
        Self::NONE
    }
}

impl GuardSymbol {
    /// Bytes a guard object name may occupy.
    pub const CAP: usize = 63;
    /// No name: the guard is reached by the form the mode implies.
    pub const NONE: Self = Self {
        name: [0; Self::CAP],
        len: 0,
    };

    /// `None` when `name` does not fit; the caller reports it.
    pub fn new(name: &str) -> Option<Self> {
        if name.is_empty() || name.len() > Self::CAP {
            return None;
        }
        let mut out = Self::NONE;
        out.name[..name.len()].copy_from_slice(name.as_bytes());
        out.len = name.len() as u8;
        Some(out)
    }

    /// The name, empty when none was given.
    pub fn as_str(&self) -> &str {
        // Only `new` writes the buffer, and it copies from a `&str`.
        core::str::from_utf8(&self.name[..self.len as usize]).unwrap_or("")
    }

    /// True when no name was given.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl core::fmt::Debug for GuardSymbol {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), f)
    }
}

/// The `-fstack-protector*` / `-mstack-protector-guard*` configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackProtect {
    /// Which functions are protected.
    pub mode: StackProtector,
    /// `--param ssp-buffer-size=`: least character-array size, in bytes,
    /// that makes a function eligible under [`StackProtector::Basic`].
    /// The default is 8.
    pub buffer_size: u32,
    /// Where the canary value is read from.
    pub guard: StackGuard,
    /// `-mstack-protector-guard-symbol=`: the object holding the guard.
    /// Empty selects the plain offset form of [`StackGuard::Tls`] and
    /// `__stack_chk_guard` for [`StackGuard::Global`].
    pub guard_symbol: GuardSymbol,
}

impl Default for StackProtect {
    fn default() -> Self {
        Self::OFF
    }
}

impl StackProtect {
    /// Every function unprotected, which is what a build with no
    /// `-fstack-protector*` flag gets.
    pub const OFF: Self = Self {
        mode: StackProtector::Off,
        buffer_size: DEFAULT_SSP_BUFFER_SIZE,
        guard: StackGuard::Abi,
        guard_symbol: GuardSymbol::NONE,
    };

    /// Replace [`StackGuard::Abi`] with the target's own form, so the
    /// emitters see a concrete one. Linux/x86-64 keeps the canary at
    /// [`SYSV_TLS_GUARD_OFFSET`] from the base of the segment
    /// [`GuardSeg::for_code_model`] names; every other target reads the
    /// C library's `__stack_chk_guard` object.
    pub(crate) fn resolved_for(self, target: Target, code_model: CodeModel) -> Self {
        if self.guard != StackGuard::Abi {
            return self;
        }
        let guard = match target {
            Target::ElfX64(_) => StackGuard::Tls {
                seg: GuardSeg::for_code_model(code_model),
                offset: SYSV_TLS_GUARD_OFFSET,
            },
            _ => StackGuard::Global,
        };
        Self { guard, ..self }
    }

    /// True when `facts` make the function eligible under the selected
    /// mode. `has_frame` is false for a function the lowering leaves
    /// frameless, which only [`StackProtector::All`] still protects.
    pub(crate) fn protects(
        &self,
        facts: crate::badc_codegen::ir::SspFacts,
        has_frame: bool,
    ) -> bool {
        match self.mode {
            StackProtector::Off => false,
            StackProtector::All => true,
            StackProtector::Strong => {
                has_frame
                    && (facts.has_array
                        || facts.addr_taken
                        || facts.dynamic_alloca
                        || facts.char_array_bytes >= self.buffer_size)
            }
            StackProtector::Basic => {
                has_frame && (facts.dynamic_alloca || facts.char_array_bytes >= self.buffer_size)
            }
        }
    }
}

/// `mrs` / `msr` selector field of the AArch64 system register `name`, for
/// `-mstack-protector-guard-reg=`. `None` when the architecture has no such
/// register, which the driver reports.
pub fn stack_guard_sysreg(name: &str) -> Option<u16> {
    aarch64::asm::sysreg_field(name)
}

/// Registers kept out of the allocator, one bit per architectural number:
/// `gpr` / `fpr` the general / floating-point ones `-ffixed-REG` names,
/// `frame` the GPRs the function's code keeps for itself
/// (`emit_common::fixed_for_function`). The ABI still passes arguments and
/// results through a reserved register; only the allocator's own choices,
/// the emitters' scratch picks and the inline-asm operand pools exclude it.
/// An asm statement that writes the realigned frame's base saves and
/// restores it, a `-ffixed-` register is the program's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FixedRegs {
    pub gpr: u32,
    pub fpr: u32,
    pub frame: u32,
}

impl FixedRegs {
    /// No register reserved.
    pub const NONE: Self = Self {
        gpr: 0,
        fpr: 0,
        frame: 0,
    };

    pub const fn has_gpr(self, r: u8) -> bool {
        r < 32 && self.kept_gpr() & (1 << r) != 0
    }

    /// Every GPR kept out: the `-ffixed-` ones and the frame's.
    pub const fn kept_gpr(self) -> u32 {
        self.gpr | self.frame
    }

    pub const fn has_fpr(self, r: u8) -> bool {
        r < 32 && self.fpr & (1 << r) != 0
    }

    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }

    /// Add the register `reg` names.
    pub fn insert(&mut self, reg: FixedReg) {
        match reg {
            FixedReg::Gpr(r) => self.gpr |= 1 << r,
            FixedReg::Fpr(r) => self.fpr |= 1 << r,
        }
    }
}

/// A register `-ffixed-REG` may name, by file and architectural number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedReg {
    Gpr(u8),
    Fpr(u8),
}

/// Resolve the operand of `-ffixed-REG` on `target`. Every architectural
/// spelling of a register names it: `x9` / `w9` and `q16` / `v16` / `d16`
/// / `s16` / `h16` / `b16` on AArch64, `rax` / `eax` / `ax` / `al` and
/// `r8` / `r8d` / `r8w` / `r8b` on x86-64. The stack and frame pointers,
/// the AArch64 link register and the registers the code generator keeps
/// as its own scratch are refused; an unknown name is reported by name.
pub fn fixed_register(target: Target, name: &str) -> Result<FixedReg, String> {
    let refuse = |what: &str| {
        Err(alloc::format!(
            "`-ffixed-{name}`: {what} cannot be reserved"
        ))
    };
    let unknown = || Err(alloc::format!("`-ffixed-{name}`: unknown register name"));
    if target.is_aarch64() {
        // gcc's `rN` alias and the `fp` / `lr` names spell x registers.
        let canonical: alloc::string::String = match name {
            "fp" => "x29".into(),
            "lr" => "x30".into(),
            _ => match name.strip_prefix('r') {
                Some(rest) if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) => {
                    alloc::format!("x{rest}")
                }
                _ => name.into(),
            },
        };
        if matches!(canonical.as_str(), "xzr" | "wzr") {
            return unknown();
        }
        let Some((is_fp, num)) = aarch64::asm::clobber_reg_name(&canonical) else {
            return unknown();
        };
        if is_fp {
            return Ok(FixedReg::Fpr(num));
        }
        match num {
            31 => refuse("the stack pointer"),
            29 => refuse("the frame pointer"),
            30 => refuse("the link register"),
            16 | 17 | 19 => refuse("the code generator's scratch register"),
            _ => Ok(FixedReg::Gpr(num)),
        }
    } else {
        use x86_64::asm::{XMM_BASE, YMM_BASE, high_byte_reg_by_name, reg_by_name};
        let num = match reg_by_name(name) {
            Some((r, _)) if r < 16 => r,
            Some((r, _)) if (XMM_BASE..XMM_BASE + 32).contains(&r) => {
                return Ok(FixedReg::Fpr(r - XMM_BASE));
            }
            Some((r, _)) if (YMM_BASE..YMM_BASE + 32).contains(&r) => {
                return Ok(FixedReg::Fpr(r - YMM_BASE));
            }
            _ => match high_byte_reg_by_name(name) {
                // The ModRM field of `ah`..`bh` is the register number plus 4.
                Some(field) => field - 4,
                None => return unknown(),
            },
        };
        match num {
            4 => refuse("the stack pointer"),
            5 => refuse("the frame pointer"),
            10 | 11 => refuse("the code generator's scratch register"),
            _ => Ok(FixedReg::Gpr(num)),
        }
    }
}

/// The `(gpr, fpr)` masks a clobber names, `None` where gcc and clang both refuse it or badc
/// never took a one-sided name; digits name gcc's register (base 10) and clang's (C literal).
pub fn clobber_registers(target: Target, name: &str) -> Option<(u32, u32)> {
    if target.is_wasm() {
        return None;
    }
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()) {
        let gcc: u32 = name.parse().ok()?;
        let clang = match name.strip_prefix('0') {
            Some(rest) if !rest.is_empty() => u32::from_str_radix(rest, 8).ok()?,
            _ => gcc,
        };
        let numbered = if target.is_aarch64() {
            aarch64::asm::numbered_clobber
        } else {
            x86_64::asm::numbered_clobber
        };
        let ((g, f), (cg, cf)) = (numbered(gcc, false)?, numbered(clang, true)?);
        return Some((g | cg, f | cf));
    }
    if target.is_aarch64() {
        aarch64::asm::clobber_by_name(name)
    } else {
        x86_64::asm::clobber_by_name(name)
    }
}

pub(crate) fn clobber_index(digits: &str) -> Option<u32> {
    let plain = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));
    plain.then(|| digits.parse().ok()).flatten()
}

/// gcc's `--param ssp-buffer-size=` default.
pub const DEFAULT_SSP_BUFFER_SIZE: u32 = 8;

/// Byte offset of the canary from the guard segment's base: its slot in
/// the System V x86-64 thread control block, which glibc and musl both
/// honor, and in the per-CPU area Linux reaches through `%gs`.
pub const SYSV_TLS_GUARD_OFFSET: i32 = 0x28;

/// The object a `global` stack guard is read from, and the name
/// `-mstack-protector-guard-symbol=` overrides.
pub(crate) const STACK_GUARD_SYMBOL: &str = "__stack_chk_guard";

/// The handler a failed canary check branches to (System V ABI).
pub(crate) const STACK_CHK_FAIL_SYMBOL: &str = "__stack_chk_fail";

/// Bytes the protected frame reserves above its locals for the canary.
/// One 8-byte slot at `fp - 8`, padded to the 16-byte frame granule so
/// every region below keeps its alignment.
pub(crate) const CANARY_REGION_BYTES: u32 = 16;

/// User-controllable knobs for the native lowering pass; the platform
/// ABI comes from the [`Target`]. Threaded through
/// `badc::emit_native_with_options` and `badc::jit_run_with_options`;
/// the zero-arg public functions (`emit_native`, ...) construct
/// `NativeOptions::default()` and delegate.
#[derive(Debug, Clone)]
pub struct NativeOptions {
    /// Run the SSA optimization passes before register allocation:
    /// mem2reg promotion of address-free local slots, function
    /// inlining (bounded by `inline_cap`), rotate-idiom recognition,
    /// branch const-folding, and immediate deduplication. Off by
    /// default; the per-arch lowering runs these passes only when set.
    /// A build without the `optimizer` feature refuses the lowering.
    pub optimize: bool,
    /// Pick the kind of binary the writer should produce.
    /// Default is [`OutputKind::Executable`] -- a normal
    /// runnable program. [`OutputKind::SharedLibrary`] swaps
    /// the writer to dylib / .so / DLL output, drops the
    /// entry-point machinery, and promotes
    /// `Program::exports` to externally visible symbols.
    pub output_kind: OutputKind,
    /// Emit DWARF (`.debug_info` + `.debug_abbrev` + `.debug_line`
    /// + `.debug_str` + `.debug_frame`) into the output binary.
    ///
    /// Off by default. Enabling it via `-g` / `--debug` adds
    /// compile time (the type-catalog walk is non-trivial on big
    /// inputs) and artifact size (~10-30% on a large translation
    /// unit). The default keeps builds fast and binaries small;
    /// because the DWARF blob is the only output that varies with
    /// the source path, a no-DWARF build is also byte-identical
    /// across runs, useful for golden-hash bisection.
    pub debug_info: bool,
    /// `.eh_frame` in a Linux object, rules for every instruction of each
    /// function (`-fasynchronous-unwind-tables`); on by default.
    pub unwind_tables: bool,
    /// Print each SSA function's IR + allocator output to stderr
    /// before lowering. Off by default.
    pub dump_ssa: bool,
    /// Record each instruction's text for the assembly listing (`-S`) of a
    /// relocatable object. A build without the `listing` feature refuses
    /// the lowering.
    pub listing: bool,
    /// Check the SSA rules after each pass and stop at the first pass
    /// that breaks them. A debug build of badc always checks.
    pub verify_ssa: bool,
    /// Upper bound (in SSA `Inst` count) on a size-driven leaf function
    /// body that may be inlined at its call sites under `-O`. A body the
    /// source marked `inline` is measured against a multiple of it, and
    /// a mandatory (`always_inline`) request against no bound. The
    /// `--inline-cap=N` CLI flag drives this; 0 leaves only the
    /// mandatory requests. Default 64.
    pub inline_cap: u32,
    /// `-Wframe-larger-than=<n>`: report a function whose stack frame --
    /// what its prologue reserves below the return address, saved
    /// registers and frame record included, `alloca` and variable-length
    /// arrays excluded -- exceeds `n` bytes. `None` reports nothing.
    pub frame_larger_than: Option<u64>,
    /// The level each diagnostic the lowering reports resolves to, as
    /// the `-W` family left it. A lowering reports through a sink built
    /// from this and hands the results to its caller; a row this raised
    /// to an error fails the lowering. See `badc::emit_native_reporting`.
    pub diag: crate::badc_codegen::diag::Config,
    /// Segregate wholly-zero data objects into a no-file-backing
    /// `.bss` region instead of packing them into the file image.
    /// On by default; under the `codegen_test` feature
    /// `BADC_NO_BSS_SEGREGATE` forces it off.
    pub bss_segregate: bool,
    /// Whether an object whose initializer is all zeros takes zero-fill
    /// storage as an uninitialized one does. `-fno-zero-initialized-in-bss`
    /// clears it, which keeps such an object in `.data`.
    pub zero_init_in_bss: bool,
    /// Keep compiler-generated code off the floating-point / SIMD
    /// register file (`-mno-sse` on x86_64, `-mgeneral-regs-only` on
    /// aarch64). See `Abi::no_fp_regs`, which this sets.
    pub no_fp_regs: bool,
    /// The x86 extensions `-m<ext>` and `-march=` select; under AVX the
    /// 32-byte vectors are values in ymm registers.
    pub x86_features: crate::badc_codegen::X86Features,
    /// Enable WebAssembly 128-bit SIMD (`-msimd128`).
    pub wasm_simd128: bool,
    /// Enable WebAssembly tail calls (`-mtail-call`): `return_call` and
    /// `return_call_indirect`.
    pub wasm_tail_call: bool,
    /// Enable WebAssembly exception handling (`-fwasm-exceptions`): `setjmp` and
    /// `longjmp` through `try_table` and `throw`.
    pub wasm_exceptions: bool,
    /// Enable WebAssembly threads and atomics (`-matomics`): the `0xFE` atomic
    /// instructions, shared memory and `$__tls_base`.
    pub wasm_atomics: bool,
    /// Keep every compiler-generated memory access naturally aligned for
    /// its width (`-mstrict-align`). Code that runs with the MMU off maps
    /// memory as Device type, where an unaligned access raises an
    /// alignment fault rather than being fixed up in hardware. The
    /// byte-moving lowerings (aggregate copy, by-value aggregate argument
    /// and return marshalling) then cap their transfer width at the
    /// alignment the operand types guarantee instead of using 8-byte
    /// units, and a register-passed eightbyte or HFA member composes
    /// from accesses of that width. See `access_chunk` and
    /// `access_pieces`.
    pub strict_align: bool,
    /// `-ffunction-sections`: an ELF object has each function in a section
    /// `.text.<name>` of its own, which a link with `--gc-sections` drops
    /// if nothing refers to it.
    pub function_sections: bool,
    /// `-fdata-sections`: the same for objects, in `.data.<name>` and so on.
    pub data_sections: bool,
    /// Whether a switch may dispatch through a jump table
    /// (`-fno-jump-tables` clears it). Cleared, a dense switch lowers
    /// to the compare tree a sparse one gets, so no indirect branch is
    /// taken and no table reaches the image -- what a build under
    /// retpolines or indirect-branch tracking requires.
    pub jump_tables: bool,
    /// `-fconserve-stack`: the inliner refuses an optional splice that
    /// takes the caller's frame past 100 bytes and 400% growth over its
    /// own, gcc's `large-stack-frame` and `large-stack-frame-growth` under
    /// the option, in place of their defaults, 256 bytes and 1000%.
    pub conserve_stack: bool,
    /// Whether a call whose result the function returns unchanged may
    /// become a jump after the epilogue (`-foptimize-sibling-calls`,
    /// `-fno-optimize-sibling-calls`), `None` for the level's default: with
    /// optimization, as in gcc and clang. Without the jump, every call
    /// returns into the frame that made it, which a frame-pointer unwinder
    /// walking the call chain relies on.
    pub sibling_calls: Option<bool>,
    /// `-fomit-frame-pointer` (`Some(true)`) or `-fno-omit-frame-pointer`
    /// (`Some(false)`); `None` omits it under `-O`. An x86-64 System V,
    /// Win64, or Linux AArch64 function whose body keeps the stack pointer
    /// fixed then addresses its frame from sp and keeps no frame record
    /// (`x86_64::emit::frame`, `aarch64::emit::frame`); macOS and Windows
    /// ARM64 keep the x29 frame record as those ABIs require.
    pub omit_frame_pointer: Option<bool>,
    /// `-mno-red-zone` (false): x86-64 code stores nothing below rsp, as
    /// code that runs where an interrupt or exception pushes onto the
    /// current stack must (System V AMD64 3.2.2 grants the 128 bytes below
    /// rsp to the function). A frame with no pointer then keeps what its
    /// lowerings borrow in slots of its own.
    pub red_zone: bool,
    /// `-fno-plt`: a call to a function the link resolves loads the
    /// callee's address from its GOT entry and calls through it, with no
    /// PLT stub between, in x86-64 ELF objects and in aarch64 ELF objects
    /// under `-fPIC`. PE and Mach-O have no PLT.
    pub no_plt: bool,
    /// `-funroll-loops` / `-fno-unroll-loops`: whether `-O` fully unrolls
    /// a constant-trip loop.
    pub unroll_loops: bool,
    /// `-ftree-loop-vectorize` / `-fno-tree-loop-vectorize` (and
    /// `-ftree-vectorize` / `-fno-tree-vectorize`): whether `-O` vectorizes
    /// counted loops.
    pub vectorize_loops: bool,
    /// `-ftree-slp-vectorize` / `-fno-tree-slp-vectorize` (and
    /// `-ftree-vectorize` / `-fno-tree-vectorize`): whether `-O` pairs
    /// isomorphic straight-line scalar lanes into SIMD operations.
    pub vectorize_slp: bool,
    /// Position-independent relocatable output (`-fPIC` / `-fpic`).
    /// A switch table then emits in the label-difference form the
    /// final images use -- no absolute relocation reaches the object,
    /// so a consumer that relocates it wholesale at load (or forbids
    /// absolute references outright) can take it. The default keeps
    /// the absolute 8-byte form whose relocations name the branch
    /// targets directly, which unwind-data discovery requires. The
    /// image's own form is the link's; see [`ExecForm`].
    pub pic: bool,
    /// `-fPIE` / `-fpie`: with [`Self::pic`], the code is for an
    /// executable, whose own definitions no other module preempts (System
    /// V gABI symbol resolution). They bind directly instead of through
    /// ELF symbol interposition, and a thread-local takes the executable
    /// TLS models (local-exec for the unit's own, initial-exec for
    /// another module's) instead of a TLS descriptor.
    pub pie: bool,
    /// The object is compiled for a link that applies its relocations
    /// after mapping, as a position-independent image does (ELF
    /// `ET_DYN`, PE base relocations, Mach-O dyld rebases). `const`
    /// storage carrying a relocation then goes to `.data.rel.ro`
    /// instead of `.rodata`, so the linker places only that storage in
    /// the re-protected region and leaves the unit's pure `const`
    /// objects in the read-only prefix. [`Self::pic`] implies it;
    /// unlike `pic` it does not change the switch-table form. A `-c`
    /// object for a link that resolves the relocation statically
    /// leaves it clear and keeps such storage in `.rodata`.
    pub pic_link: bool,
    /// Code model (`-mcmodel=`); see [`CodeModel`]. Like [`Self::pic`]
    /// it chooses the `-c` object's relocation shapes; final images are
    /// unaffected.
    pub code_model: CodeModel,
    /// Native code hardening, including return-address protection.
    /// Default is every field off; see [`Hardening`].
    pub hardening: Hardening,
    /// Stack-canary configuration (`-fstack-protector*` /
    /// `-mstack-protector-guard*`); see [`StackProtect`].
    pub stack_protect: StackProtect,
    /// Registers `-ffixed-REG` keeps out of the allocator; see
    /// [`FixedRegs`].
    pub fixed_regs: FixedRegs,
    /// ELF class of a relocatable object (`-m32` / `-m16` on an
    /// assembly unit). An ELFCLASS32 x86 object is an i386 object:
    /// `EM_386`, `SHT_REL` relocation tables whose addend lives in
    /// the relocated field, and the `R_386_*` type numbers. Final
    /// images are unaffected.
    pub elf_class: ElfClass,
    /// `-Wa,-L` / `-Wa,--keep-locals`: keep the assembler's local-label
    /// temporaries (the `.L`-prefixed names) in a relocatable object's
    /// `.symtab`. Off by default. The relocations are the
    /// same either way -- a reference to one reduces to its section plus
    /// an addend regardless -- so this only changes what a symbol dump
    /// shows.
    pub keep_local_labels: bool,
    /// Least alignment every function's entry gets in `.text`
    /// (`-fmin-function-alignment=N` / `-falign-functions=N`). 1 is the
    /// default and pads nothing, which is what a function packed against
    /// its predecessor gets. A larger value fills the gap with the
    /// target's NOP encoding and raises `Build::text_align` to match,
    /// so the alignment holds absolutely once the section is placed.
    /// A symbol's `st_size`
    /// covers its code only; the fill belongs to no function.
    pub min_function_alignment: u32,
    /// x86-64 `-m[no-]branches-within-32B-boundaries`: function entries on
    /// 32 bytes, and no jump or fused compare-and-jump crossing or ending on
    /// a 32-byte boundary, everywhere or nowhere; unset, those of the blocks
    /// that run repeatedly under `-O` (`Self::branch_padding`).
    pub branches_within_32b: Option<bool>,
    /// Leave the program, the lowering and dead bodies unfreed to the process exit.
    pub freed_by_exit: bool,
    /// The executable's loading form, which a direct `Executable` emission
    /// takes from here as a link takes it from `ImageOptions::exec_form`.
    pub exec_form: ExecForm,
    /// A Mach-O image's container options, as `ImageOptions::mach_o`.
    pub mach_o: MachOImageOptions,
    /// `-fpatchable-function-entry=N,M`: the NOP area at every function
    /// entry. A function's own `patchable_function_entry` attribute
    /// replaces it.
    pub patchable_function_entry: PatchableEntry,
    /// `-pg` and its x86-64 modifiers.
    pub profiling: Profiling,
    /// The image runs in this process (`--jit`), whose code no function
    /// table describes to the unwinder (TODO #1860), so `setjmp` keeps a
    /// `longjmp` from unwinding.
    pub in_process: bool,
}

/// `-fpatchable-function-entry=N,M`: `nops` NOPs at a function's entry,
/// `before` of them ahead of the symbol. The function alignment applies
/// to the area's first byte; the symbol's size covers the NOPs after it,
/// which run ahead of the prologue and of any profiling call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchableEntry {
    pub nops: u32,
    pub before: u32,
}

impl PatchableEntry {
    pub const NONE: Self = Self { nops: 0, before: 0 };
}

/// `-pg`: a call to the profiling entry point in every function not
/// marked `no_instrument_function`. The modifiers are x86-64's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profiling {
    pub enabled: bool,
    /// `-mfentry`: `call __fentry__` at the symbol, ahead of the
    /// prologue. Off, `call mcount` follows the prologue.
    pub fentry: bool,
    /// `-mrecord-mcount`: an `__mcount_loc` entry per call site.
    pub record_mcount: bool,
    /// `-mnop-mcount`: a NOP of the call's width in the call's place.
    pub nop_mcount: bool,
}

impl Profiling {
    pub const OFF: Self = Self {
        enabled: false,
        fentry: true,
        record_mcount: false,
        nop_mcount: false,
    };
}

/// A function's `-fpatchable-function-entry` NOP area: the index into
/// `Build::func_ent_pcs` and the area's first byte in `Build::text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryArea {
    pub func: usize,
    pub start: usize,
}

/// The profiling call a function takes under `-pg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProfileCall {
    /// `call mcount` after the prologue; off, `call __fentry__` at the
    /// symbol ahead of it.
    pub after_prologue: bool,
    /// A NOP of the call's width stands in the call's place.
    pub nop: bool,
}

impl ProfileCall {
    pub(crate) fn symbol(self) -> &'static str {
        if self.after_prologue {
            "mcount"
        } else {
            "__fentry__"
        }
    }
}

/// A function's entry sequence, resolved from the options and the
/// function's own attributes. The NOPs ahead of the symbol are the
/// emit loop's; the rest is emitted with the function.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FunctionEntry {
    pub nops_before: u32,
    pub nops_after: u32,
    pub profile: Option<ProfileCall>,
}

impl FunctionEntry {
    pub(crate) fn of(func: &crate::badc_codegen::ir::FunctionSsa, native: &NativeOptions) -> Self {
        let (nops, before) = match func.patchable_entry {
            Some((n, m)) => (n, m),
            None => {
                let area = native.patchable_function_entry;
                (area.nops, area.before)
            }
        };
        let p = native.profiling;
        // A naked function's body is its own inline asm, with no frame
        // for `mcount` to read; the profiling call is not inserted.
        let profile = (p.enabled && !func.no_instrument && !func.is_naked).then_some(ProfileCall {
            after_prologue: !p.fentry,
            nop: p.nop_mcount,
        });
        Self {
            nops_before: before.min(nops),
            nops_after: nops - before.min(nops),
            profile,
        }
    }
}

/// Distinguishes "produce an executable" from "produce a
/// shared library" at the writer entry. Per format:
///
/// * **Mach-O**: `MH_EXECUTE` + `LC_MAIN` vs `MH_DYLIB` +
///   `LC_ID_DYLIB` + symbol-table N_EXT entries.
/// * **ELF**: an executable in the [`ExecForm`] the link picks vs
///   `ET_DYN` + `STB_GLOBAL` `STT_FUNC` exports in `.dynsym`.
/// * **PE**: regular console image vs `IMAGE_FILE_DLL`
///   characteristic + `IMAGE_DATA_DIRECTORY[0]` Export
///   Directory + DllMain stub.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputKind {
    #[default]
    Executable,
    /// Shared library: the writer emits a dylib (Mach-O), an
    /// `.so` (ELF), or a DLL (PE), exposing each
    /// [`Program::exports`] entry as an externally resolvable
    /// symbol. The program need not have a `main` function;
    /// every `#pragma export(<name>)` becomes a callable
    /// entry point.
    SharedLibrary,
    /// Relocatable native object (`.o` on ELF / Mach-O, `.obj` on
    /// PE). Each function emits with cross-TU references left
    /// as relocation entries against the unit's symbol table.
    /// Consumed by a system linker (`ld`, `lld`, `link.exe`) or by
    /// this compiler's `link_native_objects`. Locks the target at
    /// compile time -- a relocatable produced for one target can't
    /// be linked into a binary for a different one.
    Relocatable,
}

/// How an executable is loaded and entered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ExecForm {
    /// Loaded at a base of the loader's choosing -- ELF `ET_DYN` with
    /// `R_*_RELATIVE` fixups, PE base relocations, Mach-O `MH_PIE` --
    /// and entered through the startup runtime.
    #[default]
    Pie,
    /// `-no-pie`: an ELF `ET_EXEC` loaded at its link address, so every
    /// address is final at link time; entered through the startup
    /// runtime.
    Placed,
    /// `--freestanding`: entered at the program's own entry, with no
    /// startup runtime. An ELF image is placed as [`Self::Placed`] is,
    /// since no code of its own applies load-time fixups.
    Freestanding,
}

impl ExecForm {
    /// Whether an ELF executable of this form is loaded at its link
    /// address.
    pub fn placed(self) -> bool {
        self != ExecForm::Pie
    }
}

/// `--build-id` styles: GNU ld's SHA-1, which lld also writes for `tree`,
/// and lld's `fast`, an XXH3-64. Each hashes the image with its
/// descriptor zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BuildId {
    #[default]
    None,
    Sha1,
    Fast,
}

impl BuildId {
    /// The style a `--build-id=` value names; `None` when none does.
    pub fn parse(style: &str) -> Option<BuildId> {
        match style {
            "none" => Some(Self::None),
            "sha1" | "tree" => Some(Self::Sha1),
            "fast" => Some(Self::Fast),
            _ => None,
        }
    }

    /// The descriptor's size in bytes.
    pub fn digest_len(self) -> usize {
        match self {
            Self::None => 0,
            Self::Sha1 => 20,
            Self::Fast => 8,
        }
    }

    /// The note's size: its 16-byte header and name, then the descriptor;
    /// nothing when no id is asked for.
    pub fn note_len(self) -> usize {
        match self {
            Self::None => 0,
            _ => 16 + self.digest_len(),
        }
    }

    /// `.note.gnu.build-id` with a zero descriptor.
    pub fn note(self) -> Vec<u8> {
        const NT_GNU_BUILD_ID: u32 = 3;
        let mut note = Vec::with_capacity(self.note_len());
        if self != Self::None {
            note.extend_from_slice(&4u32.to_le_bytes());
            note.extend_from_slice(&(self.digest_len() as u32).to_le_bytes());
            note.extend_from_slice(&NT_GNU_BUILD_ID.to_le_bytes());
            note.extend_from_slice(b"GNU\0");
            note.resize(self.note_len(), 0);
        }
        note
    }
}

/// The link options an ELF image's container takes: `--build-id`, `-z
/// max-page-size=` (`None` keeps the target's), `-z
/// pack-relative-relocs`, `--no-apply-dynamic-relocs`, `-z execstack`, `-z
/// stack-size=` (`PT_GNU_STACK`'s `p_memsz`), `-Bsymbolic` (`DT_SYMBOLIC`
/// and `DF_SYMBOLIC`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ElfImageOptions {
    pub build_id: BuildId,
    pub max_page_size: Option<u64>,
    pub pack_relative_relocs: bool,
    pub no_apply_dynamic_relocs: bool,
    pub exec_stack: bool,
    pub stack_size: u64,
    pub symbolic: bool,
}

/// A PE image's form: `--stack` reserve and commit, link.exe's `/STACK`
/// (`None` keeps the default), and `--force-integrity`, link.exe's
/// `/INTEGRITYCHECK`, which sets `IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY`:
/// the kernel registers a driver's process, thread and object callbacks only
/// for an image carrying it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PeImageOptions {
    pub stack: Option<(u64, u64)>,
    pub force_integrity: bool,
    /// `--guard-cf`, link.exe's `/guard:cf`: the image lists its valid
    /// indirect-call targets and claims `IMAGE_DLLCHARACTERISTICS_GUARD_CF`,
    /// so a process that requires Control Flow Guard loads it.
    pub guard_cf: bool,
}

/// Control Flow Guard's inputs from a PE link (`--guard-cf`): the merged
/// text offsets of the functions an indirect call may enter, the imports
/// whose address a reference other than a call takes, and the data slots
/// naming the symbols through which the load-config directory reads the
/// table. The image writer adds the entry point and fills the slots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuardCfLink {
    pub targets: Vec<u64>,
    pub imports: Vec<String>,
    pub slots: Vec<GuardSlot>,
}

/// An 8-byte data slot holding `symbol + addend`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardSlot {
    pub data_offset: u64,
    pub symbol: GuardTableSymbol,
    pub addend: i64,
}

/// The names link.exe defines for a `/guard:cf` image's load-config
/// directory (PE/COFF specification 6.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardTableSymbol {
    /// `__guard_fids_table`: the address of the sorted RVA table.
    FidsTable,
    /// `__guard_fids_count`: its entry count.
    FidsCount,
    /// `__guard_flags`: the `IMAGE_GUARD_*` flags.
    Flags,
}

impl GuardTableSymbol {
    pub fn named(name: &str) -> Option<GuardTableSymbol> {
        match name {
            "__guard_fids_table" => Some(GuardTableSymbol::FidsTable),
            "__guard_fids_count" => Some(GuardTableSymbol::FidsCount),
            "__guard_flags" => Some(GuardTableSymbol::Flags),
            _ => None,
        }
    }
}

/// The image forms ld64 selects with `-bundle`, a Mach-O image that only
/// `dlopen` loads (`MH_BUNDLE`), and `-flat_namespace`, whose imports name
/// no library and resolve in every image loaded (no `MH_TWOLEVEL`), and
/// the SDK version `LC_BUILD_VERSION` records (`xxxx.yy.zz` in nibbles),
/// by which libSystem selects its linked-on-or-after behaviors; none
/// stamps the writer's default. `header_pad` (`-headerpad`) is the least
/// free space after the load commands, and `header_pad_max_install_names`
/// (`-headerpad_max_install_names`) reserves room for every dylib path to
/// grow to MAXPATHLEN, as `install_name_tool` rewrites them in place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MachOImageOptions {
    pub bundle: bool,
    pub flat_namespace: bool,
    pub sdk: Option<u32>,
    /// The deployment target `LC_BUILD_VERSION` records as its minimum, in
    /// the same nibbles; none, or one before 11.0, records 11.0, the first
    /// macOS on arm64, as ld64 does.
    pub min_os: Option<u32>,
    pub header_pad: u64,
    pub header_pad_max_install_names: bool,
    /// `-stack_size`: the main thread's stack size `LC_MAIN` records;
    /// zero keeps the kernel's default.
    pub stack_size: u64,
}

impl MachOImageOptions {
    /// The size ld64's `-stack_size` takes: hexadecimal with or without
    /// `0x`, a multiple of the page, and on arm64 at most 512 MiB.
    pub fn parse_stack_size(size: &str) -> Result<u64, String> {
        let digits = size.strip_prefix("0x").unwrap_or(size);
        let n = u64::from_str_radix(digits, 16)
            .map_err(|_| format!("-stack_size `{size}` is not hexadecimal"))?;
        let page = crate::badc_codegen::layout::MACHO_PAGE_SIZE as u64;
        if n % page != 0 {
            return Err(format!(
                "-stack_size `{size}` is not a multiple of the {page:#x}-byte page"
            ));
        }
        if n > 0x2000_0000 {
            return Err(format!(
                "-stack_size `{size}` exceeds 512 MiB, the arm64 limit"
            ));
        }
        Ok(n)
    }
}

impl Default for NativeOptions {
    /// Defaults: executable output, DWARF off, optimizations off.
    fn default() -> Self {
        Self::new()
    }
}

impl NativeOptions {
    /// Whether an x86-64 instruction may carry a link-time address as a
    /// sign-extended 32-bit displacement: a relocatable LP64 object linked
    /// statically, where the kernel code model places every symbol in the
    /// top 2 GiB and the small one in the bottom 2 GiB. A position-
    /// independent link resolves no such field.
    pub(crate) fn abs32_addrs(&self, target: Target) -> bool {
        matches!(target, Target::ElfX64(_))
            && self.output_kind == OutputKind::Relocatable
            && !self.pic
            && !self.pic_link
            && self.elf_class == ElfClass::Elf64
    }

    /// As a toolchain builds its C library: no canary (its handler would
    /// recurse), `-pg` call, patchable entry, or `-W` row.
    pub fn for_embedded_sources(mut self) -> Self {
        self.stack_protect = StackProtect::OFF;
        self.profiling = Profiling::OFF;
        self.patchable_function_entry = PatchableEntry::NONE;
        self.diag = crate::badc_codegen::diag::Config::new();
        self
    }

    /// Convenience builder. `NativeOptions::new().with_optimize()`.
    pub const fn new() -> Self {
        Self {
            optimize: false,
            output_kind: OutputKind::Executable,
            debug_info: false,
            unwind_tables: true,
            dump_ssa: false,
            listing: false,
            verify_ssa: false,
            inline_cap: 64,
            frame_larger_than: None,
            diag: crate::badc_codegen::diag::Config::new(),
            bss_segregate: true,
            zero_init_in_bss: true,
            no_fp_regs: false,
            x86_features: crate::badc_codegen::X86Features::NONE,
            wasm_simd128: false,
            wasm_tail_call: false,
            wasm_exceptions: false,
            wasm_atomics: false,
            strict_align: false,
            function_sections: false,
            data_sections: false,
            jump_tables: true,
            conserve_stack: false,
            sibling_calls: None,
            omit_frame_pointer: None,
            red_zone: true,
            no_plt: false,
            unroll_loops: true,
            vectorize_loops: true,
            vectorize_slp: true,
            pic: false,
            pie: false,
            pic_link: false,
            code_model: CodeModel::Small,
            elf_class: ElfClass::Elf64,
            keep_local_labels: false,
            hardening: Hardening::NONE,
            stack_protect: StackProtect::OFF,
            fixed_regs: FixedRegs::NONE,
            min_function_alignment: 1,
            branches_within_32b: None,
            freed_by_exit: false,
            exec_form: ExecForm::Pie,
            mach_o: MachOImageOptions {
                bundle: false,
                flat_namespace: false,
                sdk: None,
                min_os: None,
                header_pad: 0,
                header_pad_max_install_names: false,
                stack_size: 0,
            },
            patchable_function_entry: PatchableEntry::NONE,
            profiling: Profiling::OFF,
            in_process: false,
        }
    }

    /// Set [`Self::inline_cap`] and return self.
    pub const fn with_inline_cap(mut self, cap: u32) -> Self {
        self.inline_cap = cap;
        self
    }

    /// Set [`Self::diag`] and return self.
    pub fn with_diag(mut self, config: crate::badc_codegen::diag::Config) -> Self {
        self.diag = config;
        self
    }

    /// Print the SSA IR + allocation for every function.
    pub const fn with_dump_ssa(mut self) -> Self {
        self.dump_ssa = true;
        self
    }

    /// Check the SSA rules after each pass, as a debug build always does.
    pub const fn with_verify_ssa(mut self) -> Self {
        self.verify_ssa = true;
        self
    }

    /// Set [`Self::optimize`] = true and return self.
    pub const fn with_optimize(mut self) -> Self {
        self.optimize = true;
        self
    }

    /// Enable or disable WebAssembly 128-bit SIMD (`-msimd128`).
    pub const fn with_wasm_simd128(mut self, on: bool) -> Self {
        self.wasm_simd128 = on;
        self
    }

    /// Enable or disable WebAssembly tail calls (`-mtail-call`).
    pub const fn with_wasm_tail_call(mut self, on: bool) -> Self {
        self.wasm_tail_call = on;
        self
    }

    /// Enable or disable WebAssembly exception handling (`-fwasm-exceptions`).
    pub const fn with_wasm_exceptions(mut self, on: bool) -> Self {
        self.wasm_exceptions = on;
        self
    }

    /// Enable or disable WebAssembly threads/atomics (`-matomics`).
    pub const fn with_wasm_atomics(mut self, on: bool) -> Self {
        self.wasm_atomics = on;
        self
    }

    /// Whether the lowering runs the optimizer: [`Self::optimize`], in a
    /// build with the `optimizer` feature.
    pub(crate) const fn optimizes(&self) -> bool {
        cfg!(feature = "optimizer") && self.optimize
    }

    pub(crate) const fn branch_padding(&self) -> BranchPadding {
        match self.branches_within_32b {
            Some(true) => BranchPadding::All,
            Some(false) => BranchPadding::Off,
            None if self.optimizes() => BranchPadding::Loops,
            None => BranchPadding::Off,
        }
    }

    /// Whether a function may keep no frame pointer: as
    /// [`Self::omit_frame_pointer`] says, else under `-O`.
    pub(crate) const fn omits_frame_pointer(&self) -> bool {
        match self.omit_frame_pointer {
            Some(on) => on,
            None => self.optimizes(),
        }
    }

    /// Whether a tail call may be a jump: as [`Self::sibling_calls`] says,
    /// else under `-O`.
    pub(crate) const fn makes_sibling_calls(&self) -> bool {
        match self.sibling_calls {
            Some(on) => on,
            None => self.optimizes(),
        }
    }

    /// Set [`Self::output_kind`] = [`OutputKind::SharedLibrary`]
    /// and return self.
    pub const fn with_shared_library(mut self) -> Self {
        self.output_kind = OutputKind::SharedLibrary;
        self
    }

    /// Set [`Self::debug_info`] and return self. Pass `false`
    /// to skip DWARF emission -- the writer drops the
    /// debug sections entirely from the output image.
    pub const fn with_debug_info(mut self, on: bool) -> Self {
        self.debug_info = on;
        self
    }
}
