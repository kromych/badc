//! GNU C extended inline asm (x86_64): template parsing and instruction
//! encoding.
//!
//! [`parse_template`] turns an AT&T template into a sequence of
//! [`AsmInsn`]s with symbolic operand references (`%N`), explicit
//! registers (`%%reg`), immediates (`$imm`), explicit memory references
//! (`disp(%%reg)` / `disp(%N)`), and local labels -- numeric (`1:`,
//! `1b`/`1f`) and named (`name:`, addressable as `name(%%rip)`), with
//! the `%=` escape expanding to a per-instance number. The emitter
//! ([`super::emit`]) resolves each reference to a machine register per
//! the operand constraint, builds a [`Concrete`] operand list, and
//! calls [`encode`]. The SSA interpreter reuses the same parse to
//! evaluate the semantics, so both paths agree on operand order and
//! width.
//!
//! [`encode`] routes the general-purpose and system mnemonics through the
//! shared table encoder ([`super::table`]) via [`to_table`], transposing the
//! AT&T (`src, dst`) operands to the table's Intel (`dst, src`) order. What
//! stays here is what the table does not cover: the double-precision shifts,
//! the port I/O and privileged prefix forms, the MMX and control / debug /
//! segment register moves, and the interrupt / stack ops.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::asm::AsmSectionItem;
use crate::badc_codegen::asm::data_directive_width;
use crate::badc_codegen::ir::AsmRegSize;

/// Base mnemonic of a template instruction (AT&T size suffix folded
/// out into [`AsmInsn::suffix`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mnemonic {
    Shl,
    Shr,
    Sar,
    Or,
    And,
    Add,
    Sub,
    Xor,
    Mov,
    Bswap,
    Rdtscp,
    Rdtsc,
    Cpuid,
    Xgetbv,
    Nop,
    /// Port input `in al/ax/eax, dx` (variable-port form). The
    /// accumulator and DX are implicit; the operands' `a`/`d`
    /// constraints tie the values there.
    In,
    /// Port output `out dx, al/ax/eax` (variable-port form).
    Out,
    /// Software interrupt `int $imm` (int3 breakpoint is `int $3`).
    Int,
    /// Spin-loop hint `pause`.
    Pause,
    /// An operandless form whose operand size the mnemonic spells rather than
    /// implies: the flag and general-register stack pushes, whose default size
    /// is the stack's (64-bit in long mode), and the interrupt / far return,
    /// whose default is the mode's operand size. `opw` of `None` takes that
    /// default; another width takes the operand-size prefix, or REX.W for 64.
    SizedNullary {
        opcode: u8,
        opw: Option<u8>,
        stack: bool,
    },
    /// An AVX-512 instruction of the EVEX catalog ([`super::simd`]): its
    /// catalog spelling, the decorators written, and the memory width an
    /// `x` / `y` / `z` suffix states.
    Avx512 {
        name: &'static str,
        decor: super::simd::Decor,
        width: Option<u8>,
    },
    /// Privileged / model-specific operandless forms (operands, where any,
    /// ride fixed registers via the statement's constraints). `cli` / `sti`
    /// clear / set the interrupt flag; `invd` / `wbinvd` invalidate caches;
    /// `rdmsr` / `wrmsr` / `rdpmc` access MSRs / performance counters;
    /// `monitor` / `mwait` arm the monitor-wait pair.
    Cli,
    Sti,
    Invd,
    Wbinvd,
    Rdmsr,
    Wrmsr,
    Rdpmc,
    Monitor,
    Mwait,
    /// Halt, `hlt`.
    Hlt,
    /// A legacy prefix byte: `lock` (0xF0), `rep` / `repe` / `repz` (0xF3),
    /// `repne` / `repnz` (0xF2). A prefix is a statement of its own
    /// (`repe; cmpsb`) or leads the instruction it applies to on the same
    /// statement (`rep stosw`); the parser emits it as its own entry either
    /// way, so it precedes the operand-size prefix the instruction adds.
    Prefix(u8),
    /// An x87 instruction ([`super::x87`]), with the memory width its
    /// suffix names.
    X87 {
        op: &'static super::x87::X87,
        width: Option<u8>,
    },
    /// SSE4.2 accumulate-CRC32 (F2 0F 38 F0 / F1 /r). The accumulator is a
    /// general register in ModR/M.reg and the source the r/m; the AT&T size
    /// suffix is the source width, and only `q` widens the accumulator.
    Crc32,
    /// A string primitive (`movs` / `cmps` / `stos` / `lods` / `scas`), or
    /// `xlat`. Its operands are the fixed `%rsi` / `%rdi` (`%rbx` for `xlat`)
    /// / accumulator registers, so the AT&T size suffix alone picks the opcode
    /// and the operand-size prefix; a written memory operand names the
    /// address size and the segment.
    StringOp {
        opcode: u8,
        /// Operand width in bytes the size letter names, 0 for an unsuffixed
        /// mnemonic, whose accumulator operand states it, else `l`.
        opw: u8,
        /// Whether the operation has a 64-bit form.
        quad: bool,
    },
    /// A far branch, `lcall` / `ljmp`. Two forms share the mnemonic: the
    /// indirect `*m16:N` through a ModR/M (FF /3, /5) and the direct
    /// `$seg, $off` immediate pair (9A, EA), which is `ptr16:16` or
    /// `ptr16:32` and has no 64-bit-mode encoding. `opw` is the offset width
    /// the AT&T suffix names, `None` for the mode default; the 0x66 prefix
    /// follows from it and a 64-bit offset takes REX.W.
    FarBranch {
        /// ModR/M.reg extension of the indirect form: 3 `lcall`, 5 `ljmp`.
        ext: u8,
        /// Opcode of the direct form: 0x9A `lcall`, 0xEA `ljmp`.
        far: u8,
        opw: Option<u8>,
    },
    /// An instruction whose one register operand holds an address, in
    /// ModR/M.rm under a mandatory prefix and an opcode extension: `umonitor`
    /// (F3 0F AE /6). The register's width is the address size, so the width
    /// the mode does not default to takes the 0x67 prefix, as a memory operand
    /// does.
    AddrReg {
        pp: u8,
        opcode: &'static [u8],
        ext: u8,
    },
    /// `xadd r, r/m` (0F C0/C1): exchange-and-add, the atomic primitive of
    /// the interlocked increment / decrement.
    Xadd,
    /// `cmpxchg r, r/m` (0F B0/B1): compare-and-exchange against the
    /// accumulator, the atomic primitive of interlocked compare-exchange.
    Cmpxchg,
    /// `inc r/m` / `dec r/m` (FF /0, /1). The single-byte 0x40+r forms are
    /// REX prefixes in 64-bit mode, so the ModRM forms are always used.
    Inc,
    Dec,
    /// Literal machine bytes, carried in [`AsmInsn::bytes`]. Produced for a
    /// template piece that is a run of hex-byte tokens (`CC; C3; 90`) or a
    /// `.byte` / `.word` / `.long` / `.quad` directive. An escape hatch for
    /// instructions the mnemonic catalog does not cover; the bytes are
    /// emitted verbatim.
    RawBytes,
    /// A `.byte`-family data directive whose arguments reference operands
    /// (`.long %c0`), so the values resolve at emit time. The payload is the
    /// element width in bytes; the operands are the directive arguments.
    Data(u8),
    /// `.skip count, fill`: emit `count` bytes of `fill`. `count` is a
    /// constant expression over template and section labels, resolved at emit
    /// time (a patch site pads its original to the replacement length). The
    /// expression text is carried in [`AsmInsn::sym_exprs`] and the fill byte
    /// in [`AsmInsn::bytes`].
    Skip,
    /// A general-purpose / system mnemonic recognized straight from the
    /// catalog, not one of the bespoke forms above. The string is the
    /// catalog mnemonic; [`encode`] routes it through the table encoder with
    /// a generic AT&T-to-Intel operand transpose. This is what lets inline asm
    /// reach every instruction the table encodes without a per-mnemonic arm.
    Table(&'static str),
    /// An AT&T zero/sign-extending move spelling source and destination
    /// widths (`movzbl` = `movzx r32, r/m8`, `movslq` = `movsxd r64,
    /// r/m32`). `name` is the catalog's Intel mnemonic; the source width
    /// is applied to the r/m operand before the table encode, since AT&T
    /// syntax carries it only in the mnemonic.
    ExtMov {
        name: &'static str,
        src: AsmRegSize,
    },
    /// An SSE / AVX / opmask instruction of the SIMD catalog ([`super::simd`]).
    Simd(super::simd::SMnem),
}

/// One symbolic operand of a template instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AsmOpnd {
    /// `%N` / `%<size>N`: operand N of the asm statement, at the named
    /// register-name size (or the operand's own width when unmodified).
    Ref { idx: u8, size: Option<AsmRegSize> },
    /// `%cN` / `%PN`: operand N substituted as a bare constant (`%c`) or a
    /// bare symbol / constant address (`%P`), without the `$` immediate
    /// syntax. Valid on an `i`-class operand; the emitter resolves a
    /// compile-time constant to an immediate and an address value to the
    /// operand's captured value (`lea` / `call` / `jmp` positions).
    RefConst { idx: u8, symbolic: bool },
    /// `%%reg`: an explicit register named in the template.
    Reg { reg: u8, size: AsmRegSize },
    /// `%ah` / `%ch` / `%dh` / `%bh`, held as the ModRM field value 4..8.
    HighReg(u8),
    /// `%hN`: the high byte of operand N's register, which must be one of
    /// the four legacy byte-addressable registers.
    HighRef(u8),
    /// `$imm`: a literal immediate.
    Imm(i64),
    /// `disp(%%reg)` / `disp(%N)`: an explicit memory reference written in
    /// the template -- a byte displacement off a 64-bit base register (named
    /// directly or through a register-class operand reference), with an
    /// optional scaled index (`disp(%%base, %%index, scale)`).
    Mem {
        base: AsmMemBase,
        index: Option<AsmMemBase>,
        scale: u8,
        disp: i32,
    },
    /// An absolute address with no base register: a bare displacement, written
    /// as a literal (`%%gs:0x28`, `movl %eax, 0x1234`) or as a symbol
    /// expression (`btsl $0, tr_lock`). `sym` names the instruction's
    /// displacement expression by index; otherwise `disp` is the whole
    /// address, narrowed to the mode's field by [`abs_operand`].
    AbsMem { disp: i64, sym: Option<u8> },
    /// `%cN` / `%PN` as a bare instruction operand (`%%gs:%c1`, `movq %c1, %0`):
    /// a memory reference whose displacement is the substituted operand -- AT&T
    /// marks an immediate with `$`. The emitter resolves a compile-time constant
    /// to the absolute disp32 form and a link-time address to a RIP-relative
    /// relocation.
    AbsMemRef { idx: u8, symbolic: bool },
    /// `disp(%%base, %%vreg, scale)`: a VSIB address, whose index is a
    /// vector register (its number in [`reg_by_name`]'s banks).
    Vsib {
        base: AsmMemBase,
        index: u8,
        scale: u8,
        disp: i32,
    },
    /// `disp(,%%index,scale)`: a scaled-index memory reference with no base
    /// register (SIB base=101, mod=00, disp32). `sym` names the instruction's
    /// displacement expression by index, taken as an absolute reference;
    /// otherwise `disp` is a literal.
    IndexMem {
        index: AsmMemBase,
        scale: u8,
        disp: i32,
        sym: Option<u8>,
    },
    /// `sym(%%base)` / `disp+sym(%%base, %%index, scale)`: a based memory
    /// reference whose displacement is the instruction's expression named by
    /// `expr`. Taken as an absolute reference through a disp32 relocation.
    SymMem {
        base: AsmMemBase,
        index: Option<AsmMemBase>,
        scale: u8,
        expr: u8,
    },
    /// `sym(%%rip)` / `(sym - 1b)(%%rip)`: a RIP-relative reference whose
    /// displacement is the instruction's expression named by `expr`. The
    /// disp32 field takes a PC-relative relocation against what the
    /// expression leaves symbolic.
    SymRipRel { expr: u8 },
    /// `%cN(%%rip)` / `%PN(%%rip)`: a RIP-relative memory reference whose
    /// displacement is an `i`-class operand substituted as a bare constant
    /// (`%c`) or a symbol / constant address (`%P`). The emitter resolves a
    /// compile-time constant to the disp32 literal and a link-time address to
    /// a RIP-relative relocation.
    RipRelRef { idx: u8, symbolic: bool },
    /// `disp(%%rip)` with a literal numeric displacement (`lea 0(%%rip), %0`,
    /// the current instruction address): the effective address is
    /// `rip + disp`, a self-relative computation the CPU performs at run time
    /// with no relocation. Distinct from [`AsmOpnd::LabelAddr`] (a template
    /// label) and from a `%a` / `%c` symbolic RIP-relative reference (which
    /// carries a relocation).
    RipRel { disp: i32 },
    /// `Nf` / `Nb`: a local-label reference (label number plus direction --
    /// `f` forward, `b` backward), the target of a `jmp` / `jcc` within the
    /// block. The emitter resolves it to a rel32 against the label definition.
    /// Named labels carry `NAMED_LABEL_BASE + intern-index` (direction is
    /// ignored: a name has exactly one definition).
    Label { num: u32, forward: bool },
    /// `LABEL(%%rip)`: the address of a template-local label, the source of a
    /// `lea`. Resolved to a RIP-relative rel32 against the label definition.
    LabelAddr { num: u32, forward: bool },
    /// `$LABEL`: the address of a template-local label as an absolute
    /// immediate (`pushq $1f`). The value is a link-time address even though
    /// the label shares `.text` with the reference, so the emitter zeroes the
    /// imm32 field and records an absolute relocation against the label's
    /// text offset. `num` / `forward` follow [`AsmOpnd::Label`].
    ImmLabel { num: u32, forward: bool },
    /// `$expr`: a symbol expression as an absolute immediate (`pushq
    /// $arch_rethook_trampoline`, `movw $_end+3, %cx`, `addq $(a - b)`).
    /// `expr` names the instruction's expression by index; the emitter zeroes
    /// the immediate field and either folds the expression into it or records
    /// an absolute relocation of the field's width.
    ImmSym { expr: u8 },
    /// `%lK`: an `asm goto` label reference by label-list index (the
    /// frontend canonicalizes `%l[name]` and operand-relative `%lN` to
    /// this form). The emitter branches to the label's target block.
    GotoLabel(u8),
}

/// Base register of an explicit template memory operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AsmMemBase {
    /// An explicit `%%reg` (architectural GP number) at the width it was
    /// written, which selects the instruction's address size.
    Reg { num: u8, size: AsmRegSize },
    /// An operand reference `%N`; the emitter substitutes its assigned
    /// register.
    Ref(u8),
}

/// One instruction of a parsed template, in AT&T operand order.
#[derive(Debug, Clone)]
pub(crate) struct AsmInsn {
    pub mnemonic: Mnemonic,
    /// The mnemonic as the template spells it; empty for a label, a
    /// directive or a raw-byte piece.
    pub name: String,
    pub suffix: Option<AsmRegSize>,
    /// Segment-override prefix byte (0x64 `%%fs:`, 0x65 `%%gs:`) written on
    /// the instruction's memory operand; emitted before the opcode.
    pub seg: Option<u8>,
    /// REX byte of a `rex[.WRXB]` prefix leading the instruction on its own
    /// statement; merged into the instruction's own REX byte.
    pub rex: Option<u8>,
    pub operands: Vec<AsmOpnd>,
    /// Literal bytes for a [`Mnemonic::RawBytes`] piece; empty otherwise.
    pub bytes: Vec<u8>,
    /// Symbol expressions the instruction's relocatable fields take, named by
    /// index from the operands that carry one. A direct `call` / `jmp` /
    /// `jcc` to a bare identifier (`call schedule`) has no operands and puts
    /// its target here alone, as does a `.skip` count. An x86 instruction
    /// relocates its displacement and its immediate independently, so it may
    /// carry two (`movq $.Lresume, saved_rip(%rip)`).
    pub sym_exprs: Vec<alloc::string::String>,
    /// A local-label definition `N:` at this point; the emitter records the
    /// code offset it stands at. Such a piece carries no mnemonic operands.
    pub label_def: Option<u32>,
    /// A layout directive, which moves the location counter instead of
    /// encoding: the section engine's parse of it, laid down by the emitter.
    /// The piece carries no mnemonic.
    pub layout: Option<AsmSectionItem>,
    /// The `{disp32}` pseudo-prefix: a direct `jmp` / `jcc` keeps its rel32
    /// form and a memory operand its 32-bit displacement (GNU as).
    pub disp32: bool,
}

/// A resolved operand: a concrete register (with its access size) or an
/// immediate. Produced by the emitter / interpreter from an [`AsmOpnd`]
/// once the operand's register assignment (or constant value) is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Concrete {
    Reg {
        reg: u8,
        size: AsmRegSize,
    },
    /// A legacy high-byte register `%ah` / `%ch` / `%dh` / `%bh`, carried by
    /// its ModRM field value 4..8. Not a `Reg`: those field values mean
    /// `spl` / `bpl` / `sil` / `dil` under a REX prefix, so the two are
    /// distinct operand classes and no form carrying a REX can name one.
    HighReg(u8),
    /// A memory reference `disp(%base)` / `disp(%base, %index, scale)`:
    /// `base` holds the address, `disp` a byte displacement (0 for a
    /// memory-constrained `m` template operand).
    Mem {
        base: u8,
        index: Option<u8>,
        scale: u8,
        disp: i32,
        size: AsmRegSize,
    },
    /// An absolute displacement (`%%gs:0x28`), addressed with no base
    /// register; meaningful under a segment override.
    AbsMem {
        disp: i32,
        size: AsmRegSize,
    },
    /// The 64-bit absolute address of long mode's `mov` between the
    /// accumulator and memory, the `A0`..`A3` moffs forms.
    Moffs {
        addr: i64,
        size: AsmRegSize,
    },
    /// A VSIB address of the gathers and scatters: `index` is a vector
    /// register, numbered in its bank as [`reg_by_name`] numbers it.
    Vsib {
        base: u8,
        index: u8,
        scale: u8,
        disp: i32,
    },
    /// A scaled-index memory reference with no base register
    /// (`disp(,%index,scale)`): SIB base=101, mod=00, disp32. `disp` is a
    /// literal or a relocation-patched symbol offset (the reloc rides the
    /// emitter side, not this operand).
    IndexMem {
        index: u8,
        scale: u8,
        disp: i32,
        size: AsmRegSize,
    },
    /// A RIP-relative reference `disp(%rip)` to a link-time symbol address:
    /// a `%a`-modified `i`-class operand naming `&global` (the x86 percpu
    /// `%%gs:%a[var]` shape). `disp` is the in-instruction displacement (0;
    /// the symbol resolves through a relocation the emitter records at the
    /// disp32 field). The reloc target and addend ride the emitter side, not
    /// this operand.
    RipRel {
        disp: i32,
        size: AsmRegSize,
    },
    Imm(i64),
}

/// Reject any `%N` template reference past the end of the operand list.
/// Both the native emitter and the interpreter index the operand list by
/// a reference's number, so the bound is checked once, up front.
pub(crate) fn check_operand_refs(insns: &[AsmInsn], n_operands: usize) -> Result<(), String> {
    for insn in insns {
        for o in &insn.operands {
            if let AsmOpnd::Ref { idx, .. } | AsmOpnd::HighRef(idx) = *o
                && idx as usize >= n_operands
            {
                return Err(alloc::format!(
                    "inline asm: `%{idx}` names no operand ({n_operands} operands)"
                ));
            }
        }
    }
    Ok(())
}

/// Map the condition suffix of a `=@cc<cond>` flag-output constraint to
/// its x86_64 condition-code nibble (the value shared by `Jcc`, `SETcc`
/// and `CMOVcc`). Covers the synonym spellings GCC accepts.
pub(crate) fn flag_cond_code(cond: &str) -> Option<u8> {
    Some(match cond {
        "o" => 0x0,
        "no" => 0x1,
        "b" | "c" | "nae" => 0x2,
        "ae" | "nb" | "nc" => 0x3,
        "e" | "z" => 0x4,
        "ne" | "nz" => 0x5,
        "be" | "na" => 0x6,
        "a" | "nbe" => 0x7,
        "s" => 0x8,
        "ns" => 0x9,
        "p" | "pe" => 0xA,
        "np" | "po" => 0xB,
        "l" | "nge" => 0xC,
        "ge" | "nl" => 0xD,
        "le" | "ng" => 0xE,
        "g" | "nle" => 0xF,
        _ => return None,
    })
}

/// AT&T names of the 16 GPRs, indexed by architectural number, per access
/// size. The 8-bit row uses the REX-form low-byte names for rsp/rbp/rsi/rdi.
const GPR_Q: [&str; 16] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15",
];
const GPR_D: [&str; 16] = [
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d",
    "r13d", "r14d", "r15d",
];
const GPR_W: [&str; 16] = [
    "ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w",
    "r14w", "r15w",
];
const GPR_B: [&str; 16] = [
    "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b",
    "r13b", "r14b", "r15b",
];
/// Legacy high-byte registers, indexed by ModRM field value minus 4.
pub(crate) const GPR_HB: [&str; 4] = ["ah", "ch", "dh", "bh"];

/// ModRM field value of a legacy high-byte register name. Kept out of
/// [`reg_by_name`]: those field values also name the REX-only low-byte
/// registers, so the two are separate operand classes.
pub(crate) fn high_byte_reg_by_name(name: &str) -> Option<u8> {
    GPR_HB.iter().position(|&r| r == name).map(|i| i as u8 + 4)
}

/// The `(gpr, fpr)` masks a clobber name overlaps, none for an x87, MMX, mask,
/// control, debug or pseudo register ([`crate::badc_codegen::clobber_registers`]).
pub(crate) fn clobber_by_name(name: &str) -> Option<(u32, u32)> {
    use crate::badc_codegen::clobber_index as index;
    if let Some(field) = high_byte_reg_by_name(name) {
        return Some((1 << (field - 4), 0));
    }
    let numbered = |prefix: &str, ok: fn(u32) -> bool| {
        name.strip_prefix(prefix).and_then(index).is_some_and(ok)
    };
    let st = name
        .strip_prefix("st(")
        .and_then(|r| r.strip_suffix(')'))
        .and_then(index)
        .is_some_and(|n| (1..8).contains(&n));
    if st
        || numbered("mm", |n| n < 8)
        || numbered("k", |n| n < 8)
        || numbered("cr", |n| matches!(n, 0 | 2 | 3 | 4 | 8))
        || numbered("dr", |n| matches!(n, 0..=3 | 6 | 7))
        || matches!(
            name,
            "st" | "flags" | "fpsr" | "fpcr" | "dirflag" | "argp" | "frame"
        )
    {
        return Some((0, 0));
    }
    if let Some(rest) = ["xmm", "ymm", "zmm"]
        .iter()
        .find_map(|p| name.strip_prefix(p))
    {
        return index(rest).filter(|&n| n < 32).map(|n| (0, 1 << n));
    }
    match reg_by_name(name)? {
        (reg, _) if reg < 16 => Some((1 << reg, 0)),
        _ => None,
    }
}

/// The masks of gcc 16's register `n` (`REGISTER_NAMES`, config/i386/i386.h; 52-91 clobber
/// only under AVX-512 or APX) or clang 22's (`GCCRegNames`, lib/Basic/Targets/X86.cpp).
pub(crate) fn numbered_clobber(n: u32, clang: bool) -> Option<(u32, u32)> {
    const AX_DX_CX_BX_SI_DI_BP_SP: [u8; 8] = [0, 2, 1, 3, 6, 7, 5, 4];
    Some(match (clang, n) {
        (_, 0..=7) => (1 << AX_DX_CX_BX_SI_DI_BP_SP[n as usize], 0),
        (false, 8..=19 | 28..=35) | (true, 8 | 15..=21 | 30..=37) => (0, 0),
        (false, 20..=27) => (0, 1 << (n - 20)),
        (false, 36..=43) => (1 << (n - 28), 0),
        (false, 44..=51) => (0, 1 << (n - 36)),
        (true, 22..=29) => (0, 1 << (n - 22)),
        (true, 38..=45) => (1 << (n - 30), 0),
        (true, 46..=51) => (0, 1 << (n - 38)),
        _ => return None,
    })
}

/// Whether `name` is an instruction prefix written as its own word (`lock`,
/// `rep`, a segment override), and whether it repeats a string operation.
#[cfg(feature = "c3")]
pub(crate) fn prefix_kind(name: &str) -> Option<bool> {
    match mnemonic_by_name(name)? {
        Mnemonic::Prefix(b) => Some(matches!(b, 0xF2 | 0xF3)),
        _ => None,
    }
}

/// The `(gpr, fpr)` masks of the registers instruction `name` writes without
/// an operand naming them (SDM vol. 2, each instruction's Operation section).
/// `operands` counts its explicit operands; `rep` marks a repeat prefix. The
/// TDX calls return in registers their leaf selects, so they take every
/// general register but the stack and frame pointers.
#[cfg(feature = "c3")]
pub(crate) fn implicit_writes(name: &str, operands: usize, rep: bool) -> (u32, u32) {
    const AX: u32 = 1;
    const CX: u32 = 1 << 1;
    const DX: u32 = 1 << 2;
    const BX: u32 = 1 << 3;
    const SI: u32 = 1 << 6;
    const DI: u32 = 1 << 7;
    if let Some(Mnemonic::StringOp { opcode, .. }) = string_op(name) {
        let rcx = if rep { CX } else { 0 };
        return match opcode & !1 {
            0xA4 | 0xA6 => (SI | DI | rcx, 0),
            0xAC => (SI | AX | rcx, 0),
            0xAA | 0xAE | 0x6C => (DI | rcx, 0),
            0x6E => (SI | rcx, 0),
            // `xlat` (D7) loads AL.
            _ => (AX, 0),
        };
    }
    // The accumulator forms, sized by an AT&T suffix (`mulq`, `cmpxchgb`); the
    // byte multiply and divide write AX alone.
    let sized = name.strip_suffix(['b', 'w', 'l', 'q']);
    let pair = if name.ends_with('b') { AX } else { AX | DX };
    for base in core::iter::once(name).chain(sized) {
        match base {
            "mul" | "div" | "idiv" => return (pair, 0),
            "imul" if operands == 1 => return (pair, 0),
            "cmpxchg" => return (AX, 0),
            _ => {}
        }
    }
    let gpr = match name {
        "syscall" => CX | 1 << 11,
        "cpuid" | "encls" | "enclu" | "enclv" => AX | BX | CX | DX,
        "rdtsc" | "rdpmc" | "rdmsr" | "xgetbv" | "rdpkru" | "rdpru" => AX | DX,
        "rdtscp" => AX | CX | DX,
        "getsec" => AX | BX | CX,
        "cwd" | "cdq" | "cqo" | "cwtd" | "cltd" | "cqto" => DX,
        "cbw" | "cwde" | "cdqe" | "cbtw" | "cwtl" | "cltq" | "lahf" | "xbegin" | "pconfig" => AX,
        "cmpxchg8b" | "cmpxchg16b" => AX | DX,
        "loop" | "loope" | "loopz" | "loopne" | "loopnz" => CX,
        "tdcall" | "seamcall" => 0xffff & !(1 << 4 | 1 << 5),
        "pcmpestri" | "pcmpistri" | "vpcmpestri" | "vpcmpistri" => CX,
        "pcmpestrm" | "pcmpistrm" | "vpcmpestrm" | "vpcmpistrm" => return (0, 1),
        "vzeroall" | "vzeroupper" | "fxrstor" | "fxrstor64" | "xrstor" | "xrstor64" | "xrstors"
        | "xrstors64" => return (0, u32::MAX),
        _ => 0,
    };
    (gpr, 0)
}

/// AT&T name (without the `%` prefix) of a GPR by architectural number and
/// byte width, the inverse of the width tables in [`reg_by_name`]. `None` for
/// a width other than 1/2/4/8 or a number outside 0..16.
pub(crate) fn gpr_att_name(num: u8, width: u8) -> Option<&'static str> {
    let table = match width {
        8 => &GPR_Q,
        4 => &GPR_D,
        2 => &GPR_W,
        1 => &GPR_B,
        _ => return None,
    };
    table.get(num as usize).copied()
}

/// AT&T operand-size suffix of a `width`-byte integer operand, the letter
/// a `%z` reference prints. `None` for a width with no suffix.
pub(crate) fn att_size_suffix(width: u8) -> Option<&'static str> {
    Some(match width {
        1 => "b",
        2 => "w",
        4 => "l",
        8 => "q",
        _ => return None,
    })
}

/// Resolve a `%h` reference: the high byte of operand `idx`'s register,
/// which must be one of rax / rcx / rdx / rbx.
pub(crate) fn resolve_high_ref(
    idx: u8,
    operands: &[crate::badc_codegen::ir::AsmOperand],
    op_reg: &[Option<u8>],
) -> Result<Concrete, String> {
    use crate::badc_codegen::ir::AsmConstraint as C;
    operands
        .get(idx as usize)
        .filter(|op| !matches!(op.constraint, C::Fp | C::Mem))
        .and_then(|_| op_reg.get(idx as usize).copied().flatten())
        .filter(|&r| r < 4)
        .map(|r| Concrete::HighReg(r + 4))
        .ok_or_else(|| format!("inline asm: `%h{idx}` needs its operand in rax, rcx, rdx or rbx"))
}

/// A register name as the tables spell it: register names match without
/// regard to case, so an upper-case spelling folds to lower.
fn fold_reg_case(name: &str) -> alloc::borrow::Cow<'_, str> {
    if name.bytes().any(|c| c.is_ascii_uppercase()) {
        alloc::borrow::Cow::Owned(name.to_ascii_lowercase())
    } else {
        alloc::borrow::Cow::Borrowed(name)
    }
}

/// Operand for a register named in a template, covering both register
/// classes an 8-bit name can denote.
fn named_reg_operand(name: &str) -> Option<AsmOpnd> {
    let name = fold_reg_case(name);
    match reg_by_name(&name) {
        Some((reg, size)) => Some(AsmOpnd::Reg { reg, size }),
        None => high_byte_reg_by_name(&name).map(AsmOpnd::HighReg),
    }
}

/// Map an AT&T register name (without the `%` prefix) to its
/// architectural number and access size. Covers the 8/16/32/64-bit
/// names for the 16 GPRs.
pub(crate) fn reg_by_name(name: &str) -> Option<(u8, AsmRegSize)> {
    use AsmRegSize::*;
    let n = name;
    if let Some(i) = GPR_Q.iter().position(|&r| r == n) {
        return Some((i as u8, Quad));
    }
    if let Some(i) = GPR_D.iter().position(|&r| r == n) {
        return Some((i as u8, Long));
    }
    if let Some(i) = GPR_W.iter().position(|&r| r == n) {
        return Some((i as u8, Word));
    }
    if let Some(i) = GPR_B.iter().position(|&r| r == n) {
        return Some((i as u8, Byte));
    }
    // MMX registers mm0..mm7. Marked with register numbers 16..24 so they
    // never collide with the 0..16 GPRs; only `movd` reads them, masking
    // the mark back to the 0..8 ModRM.reg field.
    if let Some(rest) = n.strip_prefix("xmm")
        && let Ok(i) = rest.parse::<u8>()
        && i < 32
    {
        // XMM registers, marked with XMM_BASE so they never collide with the
        // GPRs/MMX; the SSE encode arms mask back to the ModRM field and set
        // REX.R/REX.B for xmm8..15. The size marker is unused (the mnemonic
        // fixes the operation width). xmm16..31 exist only under EVEX.
        return Some((XMM_BASE + i, Quad));
    }
    if let Some(rest) = n.strip_prefix("ymm")
        && let Ok(i) = rest.parse::<u8>()
        && i < 32
    {
        // YMM registers, marked with YMM_BASE; the VEX encode arm reads the mark
        // to set the 256-bit `L` bit and masks back to the ModRM / vvvv field.
        return Some((YMM_BASE + i, Quad));
    }
    if let Some(rest) = n.strip_prefix("zmm")
        && let Ok(i) = rest.parse::<u8>()
        && i < 32
    {
        return Some((ZMM_BASE + i, Quad));
    }
    if let Some(rest) = n.strip_prefix("mm")
        && let Ok(i) = rest.parse::<u8>()
        && i < 8
    {
        return Some((16 + i, Quad));
    }
    if n == "st" {
        return Some((ST_BASE, Quad));
    }
    if let Some(rest) = n.strip_prefix("st(")
        && let Some(d) = rest.strip_suffix(')')
        && let Ok(i) = d.parse::<u8>()
        && i < 8
    {
        return Some((ST_BASE + i, Quad));
    }
    // Control (cr0..cr15) and debug (db0..db7) registers, marked with the
    // bases below so they never collide with the GPRs. Only `mov` reads /
    // writes them, masking the mark back to the 0..16 ModRM.reg field. They
    // are inherently 64-bit in long mode. AT&T syntax spells the debug
    // registers `db0..db7` or `dr0..dr7`; both name DR0..DR7.
    if let Some(rest) = n.strip_prefix("cr")
        && let Ok(i) = rest.parse::<u8>()
        && i < 16
    {
        return Some((CR_BASE + i, Quad));
    }
    if let Some(rest) = n.strip_prefix("db").or_else(|| n.strip_prefix("dr"))
        && let Ok(i) = rest.parse::<u8>()
        && i < 8
    {
        return Some((DR_BASE + i, Quad));
    }
    // Segment registers, marked with SEG_BASE + the architectural Sreg code
    // (ES=0, CS=1, SS=2, DS=3, FS=4, GS=5) used as the ModRM.reg field of the
    // `mov Sreg, r/m` (8C) / `mov r/m, Sreg` (8E) forms.
    let seg = ["es", "cs", "ss", "ds", "fs", "gs"];
    if let Some(i) = seg.iter().position(|&r| r == n) {
        return Some((SEG_BASE + i as u8, Word));
    }
    None
}

/// The register number a `reg_by_name` result carries for `mm0`; MMX
/// registers occupy `MMX_BASE..MMX_BASE+8`.
pub(crate) const MMX_BASE: u8 = 16;
/// XMM registers occupy `XMM_BASE..XMM_BASE+32`, clear of the GPR/MMX/CR/DR/SEG
/// marks below.
pub(crate) const XMM_BASE: u8 = 64;
/// YMM registers (AVX 256-bit) occupy `YMM_BASE..YMM_BASE+32`. A VEX-encoded op
/// reads the mark to set the `L` bit (256-bit) and masks back to the low xmm
/// number for ModRM / VEX.vvvv.
pub(crate) const YMM_BASE: u8 = 96;
/// ZMM registers (AVX-512 512-bit) occupy `ZMM_BASE..ZMM_BASE+32`; only EVEX
/// encodes them.
pub(crate) const ZMM_BASE: u8 = 136;
/// Opmask registers `k0`..`k7` occupy `MASK_BASE..MASK_BASE+8`.
pub(crate) const MASK_BASE: u8 = 168;
/// Control / debug / segment registers occupy the ranges below; each is
/// marked so it never collides with the 0..16 GPRs or the MMX marks.
const CR_BASE: u8 = 24;
/// x87 stack registers st / st(0)..st(7), marked so they never collide
/// with the GPR/MMX codes; only the x87 register-form arms read them.
const ST_BASE: u8 = 128;
const DR_BASE: u8 = 40;
const SEG_BASE: u8 = 48;

/// The number of an opmask register `kN`. Opmasks are deliberately absent from
/// [`reg_by_name`]: under a single `%` their spelling collides with the
/// `%k<N>` operand modifier, which selects the 32-bit form of operand N and is
/// what the spelling means in extended asm. There they reach the encoder
/// as `%%kN` operands and through the `{%kN}` write-mask decorator; only the
/// file-scope parse, where basic asm makes a single `%` a register sigil,
/// reads `%kN` as a register.
fn mask_by_name(name: &str) -> Option<u8> {
    let rest = name.strip_prefix('k')?;
    rest.parse::<u8>().ok().filter(|&i| i < 8)
}

/// Whether a register number names an opmask register.
pub(crate) fn is_mask_reg(reg: u8) -> bool {
    (MASK_BASE..MASK_BASE + 8).contains(&reg)
}

/// Operand for an opmask register named in a template. The size marker is
/// unused: the mnemonic's width letter fixes the operation width.
fn mask_reg_operand(name: &str) -> Option<AsmOpnd> {
    mask_by_name(&fold_reg_case(name)).map(|k| AsmOpnd::Reg {
        reg: MASK_BASE + k,
        size: AsmRegSize::Quad,
    })
}

/// The GP pools `r` operands draw from: the caller-saved registers in
/// register-number order, then the callee-saved bank. An operand in a
/// caller-saved register costs no save / restore and no frame; rax heads
/// the order so that an operand constrained `rax` -- the r|a|x
/// alternatives -- sits in the accumulator a template may read by name.
/// r10 / r11 are usable: the stage picker excludes operand registers, so
/// it moves on when an operand sits in one. rsp / rbp stay out (stack
/// pointer, frame pointer the scratch region hangs off).
const SYSV_POOL: [u8; 14] = [0, 1, 2, 6, 7, 8, 9, 10, 11, 3, 12, 13, 14, 15];
/// Win64: rsi and rdi are callee-saved, so the caller-saved set is
/// rax rcx rdx r8..r11, and rsi / rdi join the callee-saved bank.
const WIN64_POOL: [u8; 14] = [0, 1, 2, 8, 9, 10, 11, 3, 6, 7, 12, 13, 14, 15];

/// Assign an x86 register number to each register operand of an
/// extended-asm statement, per its constraint. Returns a vector
/// parallel to `operands`: `Some(reg)` for a register operand, `None`
/// for an immediate. Fixed and matching constraints take their required
/// register; `r` operands take free registers from a pool ordered by
/// `target`'s calling convention (never rsp / rbp, nor any GP register
/// named in the clobber list). A register-or-immediate operand is the
/// immediate when `const_of` yields a constant its immediate class
/// admits, and takes no register then; nor does a memory operand
/// `mem_direct` names RIP-relative. Shared by the emitter and the
/// interpreter so both resolve `%N` alike.
pub(crate) fn assign_operand_regs(
    operands: &[crate::badc_codegen::ir::AsmOperand],
    clobber_regs: u32,
    clobber_fp_regs: u32,
    const_of: &dyn Fn(usize) -> Option<i64>,
    mem_direct: &dyn Fn(usize) -> bool,
    target: crate::badc_codegen::target::Target,
) -> Result<Vec<Option<u8>>, String> {
    use crate::badc_codegen::ir::AsmConstraint as C;
    let mut assigned: Vec<Option<u8>> = alloc::vec![None; operands.len()];
    let mut used = [false; 16];
    let takes_imm = |i: usize, imm: char| {
        const_of(i).is_some_and(|v| crate::badc_codegen::asm::x86_imm_alternative_accepts(imm, v))
    };
    // Fixed / bound / register-or-immediate operands take their named
    // register.
    for (i, op) in operands.iter().enumerate() {
        let named = match op.constraint {
            C::Fixed(r) | C::Bound(r) => Some(r),
            C::RegOrImm { reg: Some(r), imm } if !takes_imm(i, imm) => Some(r),
            _ => None,
        };
        if let Some(r) = named {
            assigned[i] = Some(r);
            used[r as usize] = true;
        }
    }
    // A clobbered GP register is unavailable for an operand: the template
    // overwrites it, so an operand placed there would be corrupted. Marked
    // after the fixed operands, whose register may itself be clobbered.
    for r in 0..16u8 {
        if clobber_regs & (1 << r) != 0 {
            used[r as usize] = true;
        }
    }
    // `r` operands take free pool registers; a memory operand takes one too, to
    // hold its address, and a flag output one to receive its `setcc` result.
    // Every pool register is byte addressable under REX, as `setcc` requires.
    // A callee-saved register is usable too: the emitter saves and restores
    // every operand register in the frame's asm scratch region, so one is
    // preserved across the block; the pool order makes that the last resort.
    let pool = if target.is_windows() {
        &WIN64_POOL
    } else {
        &SYSV_POOL
    };
    for (i, op) in operands.iter().enumerate() {
        let pooled = match op.constraint {
            C::Reg | C::Flags(_) => true,
            C::Mem => !mem_direct(i),
            C::RegOrImm { reg: None, imm } => !takes_imm(i, imm),
            _ => false,
        };
        if pooled {
            let r = pool
                .iter()
                .copied()
                .find(|&r| !used[r as usize])
                .ok_or_else(|| String::from("inline asm: out of registers for operands"))?;
            used[r as usize] = true;
            assigned[i] = Some(r);
        }
    }
    // `x` operands take an XMM register (xmm0..15), `Yz` and a named register
    // theirs. The GP and XMM files are independent, so a number here does not
    // clash with a GP assignment; the emitter tells them apart by the
    // operand's constraint. Skip any xmm named in the clobber list.
    let mut fp_used = [false; 32];
    for r in 0..16u8 {
        if clobber_fp_regs & (1 << r) != 0 {
            fp_used[r as usize] = true;
        }
    }
    crate::badc_codegen::asm::assign_fp_operands(operands, &mut fp_used, 0xffff, &mut assigned)?;
    // Matching constraints alias the register of the operand they name
    // (an earlier output, already assigned above).
    for i in 0..operands.len() {
        if let C::Match(n) = operands[i].constraint {
            let r = assigned.get(n as usize).copied().flatten().ok_or_else(|| {
                String::from("inline asm: matching constraint on a non-register operand")
            })?;
            assigned[i] = Some(r);
        }
    }
    Ok(assigned)
}

/// Known base mnemonic for a template token, if any.
/// The string primitives as `(base name, byte-form opcode, has-quad-form)`.
/// Their operands are the fixed string-pointer, accumulator, and `%dx` port
/// registers, so the whole encoding is the opcode plus an operand-size prefix:
/// the byte form is the opcode itself, and the wider forms are `opcode + 1`
/// under 0x66 (word) or REX.W (quad). The size always comes from the AT&T
/// suffix, which is part of the name here rather than a separate suffix, so
/// `movsbl` stays a sign-extending move and never parses as `movsb` plus a
/// long suffix. The port-I/O members `ins` / `outs` have no 64-bit form (port
/// width is at most 32 bits), hence no quad suffix.
const STRING_OPS: &[(&str, u8, bool)] = &[
    ("movs", 0xA4, true),
    ("cmps", 0xA6, true),
    ("stos", 0xAA, true),
    ("lods", 0xAC, true),
    ("scas", 0xAE, true),
    ("ins", 0x6C, false),
    ("outs", 0x6E, false),
];

/// An operandless form whose AT&T spelling names its operand size.
fn sized_nullary(name: &str) -> Option<Mnemonic> {
    let (base, opw) = match name.as_bytes().last() {
        Some(b'w') => (&name[..name.len() - 1], Some(2)),
        Some(b'l' | b'd') => (&name[..name.len() - 1], Some(4)),
        Some(b'q') => (&name[..name.len() - 1], Some(8)),
        _ => (name, None),
    };
    let (opcode, stack) = match base {
        "pushf" => (0x9C, true),
        "popf" => (0x9D, true),
        "pusha" => (0x60, true),
        "popa" => (0x61, true),
        "iret" => (0xCF, false),
        "lret" => (0xCB, false),
        _ => return None,
    };
    Some(Mnemonic::SizedNullary { opcode, opw, stack })
}

/// The unsuffixed name of the string operation whose byte form is `opcode`.
pub(super) fn string_op_name(opcode: u8) -> Option<&'static str> {
    STRING_OPS
        .iter()
        .find(|&&(_, op, _)| op == opcode)
        .map(|&(n, ..)| n)
}

fn string_op(name: &str) -> Option<Mnemonic> {
    // `xlat` replaces AL with the byte at rBX + AL; its one width is the byte.
    if matches!(name, "xlat" | "xlatb") {
        return Some(Mnemonic::StringOp {
            opcode: 0xD7,
            opw: 1,
            quad: false,
        });
    }
    if let Some(&(_, opcode, quad)) = STRING_OPS.iter().find(|(n, ..)| *n == name) {
        return Some(Mnemonic::StringOp {
            opcode,
            opw: 0,
            quad,
        });
    }
    let (base, suffix) = name.split_at(name.len().checked_sub(1)?);
    let &(_, op, quad) = STRING_OPS.iter().find(|(n, ..)| *n == base)?;
    let (opcode, opw) = match suffix {
        "b" => (op, 1),
        "w" => (op + 1, 2),
        "l" => (op + 1, 4),
        "q" if quad => (op + 1, 8),
        _ => return None,
    };
    Some(Mnemonic::StringOp { opcode, opw, quad })
}

pub(crate) fn mnemonic_by_name(name: &str) -> Option<Mnemonic> {
    if let Some((op, width)) = super::x87::lookup(name) {
        return Some(Mnemonic::X87 { op, width });
    }
    // The flag / general-register stack pushes and the interrupt / far return
    // spell their operand size in the mnemonic and take no operands; the
    // catalog is generated for long mode and carries only some of the
    // spellings, so all of them resolve here.
    if let Some(m) = sized_nullary(name) {
        return Some(m);
    }
    Some(match name {
        "shl" | "sal" => Mnemonic::Shl,
        "shr" => Mnemonic::Shr,
        "sar" => Mnemonic::Sar,
        "or" => Mnemonic::Or,
        "and" => Mnemonic::And,
        "add" => Mnemonic::Add,
        "sub" => Mnemonic::Sub,
        "xor" => Mnemonic::Xor,
        "mov" => Mnemonic::Mov,
        "bswap" => Mnemonic::Bswap,
        "rdtscp" => Mnemonic::Rdtscp,
        "rdtsc" => Mnemonic::Rdtsc,
        "cpuid" => Mnemonic::Cpuid,
        "xgetbv" => Mnemonic::Xgetbv,
        "nop" => Mnemonic::Nop,
        "in" => Mnemonic::In,
        "out" => Mnemonic::Out,
        "int" => Mnemonic::Int,
        "pause" => Mnemonic::Pause,
        "cli" => Mnemonic::Cli,
        "sti" => Mnemonic::Sti,
        "invd" => Mnemonic::Invd,
        "wbinvd" => Mnemonic::Wbinvd,
        "rdmsr" => Mnemonic::Rdmsr,
        "wrmsr" => Mnemonic::Wrmsr,
        "rdpmc" => Mnemonic::Rdpmc,
        "monitor" => Mnemonic::Monitor,
        "mwait" => Mnemonic::Mwait,
        // The user-mode monitor arm (WAITPKG).
        "umonitor" => Mnemonic::AddrReg {
            pp: 0xF3,
            opcode: &[0x0F, 0xAE],
            ext: 6,
        },
        "hlt" => Mnemonic::Hlt,
        "lock" => Mnemonic::Prefix(0xF0),
        "rep" | "repe" | "repz" => Mnemonic::Prefix(0xF3),
        "repne" | "repnz" => Mnemonic::Prefix(0xF2),
        // Segment overrides lead the instruction they apply to, the same
        // shape as `lock` / `rep`. The name is a register only in an operand
        // position, which this table is never consulted for. `es` and `ss`
        // are omitted: 64-bit mode ignores them, so both are rejected.
        "cs" => Mnemonic::Prefix(0x2E),
        "ds" => Mnemonic::Prefix(0x3E),
        "fs" => Mnemonic::Prefix(0x64),
        "gs" => Mnemonic::Prefix(0x65),
        "crc32" => Mnemonic::Crc32,
        // Far branch: FF /3 indirect and 9A direct for `lcall`, FF /5 and EA
        // for `ljmp`. The AT&T suffix sets the offset width, absent it the
        // mode default.
        "lcall" | "lcallw" | "lcalll" | "lcallq" | "ljmp" | "ljmpw" | "ljmpl" | "ljmpq" => {
            let (ext, far, sfx) = match name.strip_prefix("lcall") {
                Some(s) => (3, 0x9A, s),
                None => (5, 0xEA, &name["ljmp".len()..]),
            };
            Mnemonic::FarBranch {
                ext,
                far,
                opw: match sfx {
                    "w" => Some(2),
                    "l" => Some(4),
                    "q" => Some(8),
                    _ => None,
                },
            }
        }
        "xadd" => Mnemonic::Xadd,
        "cmpxchg" => Mnemonic::Cmpxchg,
        "inc" => Mnemonic::Inc,
        "dec" => Mnemonic::Dec,
        _ => {
            return rex_prefix_byte(name)
                .map(Mnemonic::Prefix)
                .or_else(|| string_op(name))
                .or_else(|| simd_by_name(name))
                .or_else(|| {
                    super::simd::evex_mnemonic(name).map(|(name, width)| Mnemonic::Avx512 {
                        name,
                        decor: super::simd::Decor::default(),
                        width,
                    })
                });
        }
    })
}

/// The REX byte of the `rex[.WRXB]` prefix spelling. The letters name the
/// bits of `0100WRXB` and appear in that order, each at most once.
fn rex_prefix_byte(name: &str) -> Option<u8> {
    let rest = name.strip_prefix("rex")?;
    if rest.is_empty() {
        return Some(0x40);
    }
    let letters = rest.strip_prefix('.').filter(|l| !l.is_empty())?;
    let (mut bits, mut next) = (0x40u8, 0usize);
    for c in letters.bytes() {
        let i = b"WRXB"
            .iter()
            .position(|&w| w == c.to_ascii_uppercase())
            .filter(|&i| i >= next)?;
        bits |= 1 << (3 - i);
        next = i + 1;
    }
    Some(bits)
}

/// Merge an explicit REX prefix into the instruction encoded from `at`: the
/// bits join the instruction's own REX byte, which follows the legacy
/// prefixes and immediately precedes the opcode. A VEX / EVEX
/// encoding carries the same bits in its own prefix and admits no REX byte.
pub(crate) fn splice_rex(code: &mut Vec<u8>, at: usize, rex: u8) -> Result<(), String> {
    let mut i = at;
    while i < code.len()
        && matches!(
            code[i],
            0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3 | 0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65
        )
    {
        i += 1;
    }
    match code.get(i) {
        Some(&b) if (0x40..=0x4F).contains(&b) => code[i] = b | (rex & 0x0F),
        Some(0xC4 | 0xC5 | 0x62) => {
            return Err(String::from(
                "inline asm: a `rex` prefix is invalid with a VEX / EVEX instruction",
            ));
        }
        _ => code.insert(i, rex),
    }
    Ok(())
}

/// The compare and imm8 predicate a `cmp<predicate>{ss,sd,ps,pd}` mnemonic
/// spells (Intel SDM, CMPPS).
fn sse_cmp_predicate(name: &str) -> Option<(&'static str, usize)> {
    const PREDICATES: [&str; 8] = ["eq", "lt", "le", "unord", "neq", "nlt", "nle", "ord"];
    let body = name.strip_prefix("cmp")?;
    ["cmpss", "cmpsd", "cmpps", "cmppd"]
        .into_iter()
        .find_map(|compare| {
            let predicate = body.strip_suffix(&compare[3..])?;
            Some((compare, PREDICATES.iter().position(|p| *p == predicate)?))
        })
}

/// The VEX form `{vex}` selects, also of a name whose bare spelling is EVEX.
fn vex_requested(name: &str) -> Option<Mnemonic> {
    super::simd::vex_mnemonic(name).map(Mnemonic::Simd)
}

/// The catalog mnemonic matching `name`, as a `'static` string, or `None`.
/// Lets a mnemonic the table encodes but that has no bespoke [`Mnemonic`]
/// variant still be parsed and routed through the table.
/// The VEX form of SSE mnemonic `sse`, its name with a `v` before it, when
/// the encoder has one.
pub(crate) fn vex_mnemonic(sse: &str) -> Option<Mnemonic> {
    let mut name = alloc::string::String::with_capacity(sse.len() + 1);
    name.push('v');
    name.push_str(sse);
    mnemonic_by_name(&name)
}

fn table_mnemonic(name: &str) -> Option<&'static str> {
    // The catalog is sorted by mnemonic; binary-search rather than scan.
    let forms = super::isa_x86_table::FORMS;
    let start = forms.partition_point(|f| f.mnemonic < name);
    forms.get(start).map(|f| f.mnemonic).filter(|&m| m == name)
}

/// The lower-case spelling of a mnemonic token, or `None` when the token is
/// already the spelling to resolve. Mnemonics match without regard to case;
/// symbol names are case-sensitive, so a token is folded only when it is
/// not a mnemonic as written and the folded spelling is one.
pub(crate) fn fold_mnemonic_case(tok: &str) -> Option<alloc::string::String> {
    if !tok.bytes().any(|c| c.is_ascii_uppercase()) || split_mnemonic_exact(tok).is_some() {
        return None;
    }
    let lower = tok.to_ascii_lowercase();
    split_mnemonic_exact(&lower).is_some().then_some(lower)
}

/// Whether `m` shifts or rotates by a count its first AT&T operand gives.
pub(crate) fn shifts_by_count(m: Mnemonic) -> bool {
    matches!(
        m,
        Mnemonic::Shl
            | Mnemonic::Shr
            | Mnemonic::Sar
            | Mnemonic::Table("rol" | "ror" | "rcl" | "rcr" | "shld" | "shrd")
    )
}

/// Whether `mnem` names a catalog instruction rather than one the assembler
/// parses itself.
pub(crate) fn catalog_mnemonic(mnem: &str) -> bool {
    matches!(split_mnemonic(mnem), Some((Mnemonic::Table(_), None)))
}

/// Whether `sized`, `mnem` with an AT&T size letter, names `mnem` at that
/// size.
pub(crate) fn accepts_size_suffix(mnem: &str, sized: &str) -> bool {
    match (split_mnemonic(mnem), split_mnemonic(sized)) {
        (Some((a, None)), Some((b, Some(_)))) => a == b,
        // `movq` is a whole mnemonic, the integer `mov` at 64 bits too.
        (Some((Mnemonic::Mov, None)), Some(_)) => sized == "movq",
        _ => false,
    }
}

/// Resolve a mnemonic token to its base form plus any AT&T size suffix,
/// folding case.
fn split_mnemonic(tok: &str) -> Option<(Mnemonic, Option<AsmRegSize>)> {
    match split_mnemonic_exact(tok) {
        Some(m) => Some(m),
        None => split_mnemonic_exact(&fold_mnemonic_case(tok)?),
    }
}

/// Resolve a mnemonic token to its base form plus any AT&T size suffix.
/// A trailing `b`/`w`/`l`/`q` is a suffix only when the token is not a
/// mnemonic as written (so `shl` stays `shl`, but `bswapl` is
/// `bswap` + long). A token that is not a bespoke mnemonic but names a
/// catalog instruction resolves to [`Mnemonic::Table`].
fn split_mnemonic_exact(tok: &str) -> Option<(Mnemonic, Option<AsmRegSize>)> {
    if let Some(m) = mnemonic_by_name(tok) {
        return Some((m, None));
    }
    // AT&T reads the size letter on a stack op as a suffix of `push` / `pop`.
    // The catalog also carries Intel's own `pushw` spelling (its imm16 row
    // only), which must not swallow the suffix, so these skip the whole-name
    // match and take the split below.
    let att_suffixed = matches!(tok, "pushw" | "pushl" | "pushq" | "popw" | "popl" | "popq");
    if !att_suffixed && let Some(name) = table_mnemonic(tok) {
        return Some((Mnemonic::Table(name), None));
    }
    // Unsuffixed flag push / pop: in 64-bit mode the operand size defaults to
    // 64-bit, so these name the `q` forms. The catalog is Intel-syntax and
    // carries only the explicitly sized spellings.
    if let Some(sized) = match tok {
        "pushf" => Some("pushfq"),
        "popf" => Some("popfq"),
        // `ud2a` and `ud2b` spell the two undefined-opcode instructions. Checked
        // before the size-suffix split, which would otherwise read `ud2b` as
        // `ud2` with a byte suffix.
        "ud2a" => Some("ud2"),
        "ud2b" => Some("ud1"),
        // Flag aliases of the `loop` conditionals.
        "loopz" => Some("loope"),
        "loopnz" => Some("loopne"),
        _ => None,
    } {
        return Some((Mnemonic::Table(table_mnemonic(sized)?), None));
    }
    // The narrower counter widths of the `E3 rel8` branch. The catalog row
    // is `jrcxz`; these differ from it only by the address-size prefix, which
    // the encoder selects from the mode, so they carry no row of their own.
    if let Some(name) = match tok {
        "jcxz" => Some("jcxz"),
        "jecxz" => Some("jecxz"),
        _ => None,
    } {
        return Some((Mnemonic::Table(name), None));
    }
    // AT&T zero/sign-extending moves; the second width letter is the
    // operation width, the first rides the mnemonic to the r/m operand.
    {
        use AsmRegSize::{Byte, Long, Quad, Word};
        let ext = |name: &'static str, src: AsmRegSize, dst: AsmRegSize| {
            Some((Mnemonic::ExtMov { name, src }, Some(dst)))
        };
        let m = match tok {
            "movzbw" => ext("movzx", Byte, Word),
            "movzbl" => ext("movzx", Byte, Long),
            "movzbq" => ext("movzx", Byte, Quad),
            "movzwl" => ext("movzx", Word, Long),
            "movzwq" => ext("movzx", Word, Quad),
            "movsbw" => ext("movsx", Byte, Word),
            "movsbl" => ext("movsx", Byte, Long),
            "movsbq" => ext("movsx", Byte, Quad),
            "movswl" => ext("movsx", Word, Long),
            "movswq" => ext("movsx", Word, Quad),
            "movslq" => ext("movsxd", Long, Quad),
            _ => None,
        };
        if m.is_some() {
            return m;
        }
    }
    let (base, suffix) = match tok.as_bytes().last() {
        Some(b'b') => (&tok[..tok.len() - 1], Some(AsmRegSize::Byte)),
        Some(b'w') => (&tok[..tok.len() - 1], Some(AsmRegSize::Word)),
        Some(b'l') => (&tok[..tok.len() - 1], Some(AsmRegSize::Long)),
        Some(b'q') => (&tok[..tok.len() - 1], Some(AsmRegSize::Quad)),
        _ => return None,
    };
    if let Some(m) = mnemonic_by_name(base) {
        // A string primitive carries its size in its own name, so a further
        // suffix does not apply: `movsbl` is a sign-extending move, not
        // `movsb` widened to long. A prefix has no operand to size, so a
        // suffixed spelling of one (`rex.BW`, `lockw`) is no mnemonic.
        if matches!(m, Mnemonic::StringOp { .. } | Mnemonic::Prefix(_)) {
            return None;
        }
        return Some((m, suffix));
    }
    table_mnemonic(base).map(|name| (Mnemonic::Table(name), suffix))
}

/// A SIMD-catalog instruction, unless the name is a general-purpose
/// mnemonic with a size suffix (`movq` is `mov` + `q`).
fn simd_by_name(name: &str) -> Option<Mnemonic> {
    let base = name.strip_suffix(['b', 'w', 'l', 'q']);
    let gp = base.is_some_and(|b| {
        table_mnemonic(b).is_some()
            || mnemonic_by_name(b)
                .is_some_and(|m| !matches!(m, Mnemonic::Simd(_) | Mnemonic::Avx512 { .. }))
    });
    super::simd::mnemonic(name)
        .filter(|_| !gp)
        .map(Mnemonic::Simd)
}

/// An assembler label reference: a numeric local `Nf` / `Nb` (digits then a single
/// direction letter) or a named label from `labels`. Returns the label number
/// and direction (a name has one definition, so its direction is forward).
fn parse_label_ref(tok: &str, labels: &[&str]) -> Option<(u32, bool)> {
    if let Some((digits, dir)) = tok
        .strip_suffix('f')
        .map(|d| (d, true))
        .or_else(|| tok.strip_suffix('b').map(|d| (d, false)))
        && !digits.is_empty()
        && digits.bytes().all(|c| c.is_ascii_digit())
        && let Ok(num) = digits.parse::<u32>()
    {
        return Some((num, dir));
    }
    labels
        .iter()
        .position(|&n| n == tok)
        .map(|idx| (NAMED_LABEL_BASE + idx as u32, true))
}

/// Parse one operand token (already trimmed). `labels` is the template's
/// named-label intern table (from the definition pre-scan); a bare token
/// matching an entry is a local-label reference, not a symbol. `file_scope`
/// selects the basic-asm reading of a single `%`, where `%kN` is an opmask
/// register rather than the operand modifier.
fn parse_operand(tok: &str, labels: &[&str], file_scope: bool) -> Result<AsmOpnd, String> {
    // A leading `*` is AT&T's indirect-branch marker (`jmp *%rax`,
    // `call *8(%rbx)`); the operand kind alone selects the encoding.
    let tok = tok.strip_prefix('*').unwrap_or(tok);
    let bytes = tok.as_bytes();
    if let Some(rest) = tok.strip_prefix('$') {
        if let Some(v) = parse_int(rest) {
            return Ok(AsmOpnd::Imm(v));
        }
        // `$LABEL`: the label's address as an absolute immediate (`pushq $1f`).
        if let Some((num, forward)) = parse_label_ref(rest, labels) {
            return Ok(AsmOpnd::ImmLabel { num, forward });
        }
        return Err(format!("inline asm: bad immediate `{tok}`"));
    }
    // x87 stack registers spell an index in parentheses (`%%st(1)`):
    // register syntax, not a memory reference.
    if let Some(body) = tok.strip_prefix("%%").or_else(|| tok.strip_prefix('%'))
        && body.starts_with("st(")
        && let Some(op) = named_reg_operand(body)
    {
        return Ok(op);
    }
    // `prefix(inner)`: a memory reference (displacement off a base register)
    // or, with an `(%rip)` base, the address of a template-local label.
    // The reference's `(` is the one matching the trailing `)`, not the first
    // in the token: a displacement may itself be a parenthesized expression.
    if let Some(open) = matching_open_paren(tok) {
        return parse_mem_operand(&tok[..open], &tok[open + 1..tok.len() - 1], labels)
            .ok_or_else(|| format!("inline asm: unsupported operand `{tok}`"));
    }
    // A local-label reference `Nf` / `Nb` (jmp / jcc target) or a named label.
    if let Some((num, forward)) = parse_label_ref(tok, labels) {
        return Ok(AsmOpnd::Label { num, forward });
    }
    if let Some(rest) = tok.strip_prefix("%%") {
        return named_reg_operand(rest)
            .or_else(|| mask_reg_operand(rest))
            .ok_or_else(|| format!("inline asm: unknown register `{tok}`"));
    }
    if bytes.first() == Some(&b'%') {
        let body = &tok[1..];
        // A single `%` before a register name is an explicit register, the
        // *basic* asm (no operand list) spelling; extended asm spells it
        // `%%reg`. Operand references (`%0`, `%w1`) are never register names,
        // so trying the register table first is unambiguous -- except for
        // `%k0`..`%k7`, which extended asm reads as the operand modifier and
        // only basic asm reads as opmask registers.
        if let Some(op) = named_reg_operand(body) {
            return Ok(op);
        }
        if file_scope && let Some(op) = mask_reg_operand(body) {
            return Ok(op);
        }
        // `%lK`: an `asm goto` label-list reference.
        if let Some(digits) = body.strip_prefix('l')
            && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            let k: u8 = digits
                .parse()
                .map_err(|_| format!("inline asm: bad goto-label reference `{tok}`"))?;
            return Ok(AsmOpnd::GotoLabel(k));
        }
        // `%cN` / `%PN`: a bare-constant / bare-symbol substitution.
        if let Some(&m) = body.as_bytes().first()
            && matches!(m, b'c' | b'P')
            && body.len() > 1
            && body[1..].bytes().all(|c| c.is_ascii_digit())
        {
            let idx: u8 = body[1..]
                .parse()
                .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
            return Ok(AsmOpnd::RefConst {
                idx,
                symbolic: m == b'P',
            });
        }
        // `%aN`: operand N rendered as an address reference. The operand holds
        // an address in a general register, so this is the base-only memory
        // form `(%reg)`. The address may also print with a constant
        // displacement or a symbol folded into the addressing expression
        // (`64(%rdi)`, `sym(%rip)`); the register form names the same address.
        if let Some(digits) = body.strip_prefix('a')
            && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            let idx: u8 = digits
                .parse()
                .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
            return Ok(AsmOpnd::Mem {
                base: AsmMemBase::Ref(idx),
                index: None,
                scale: 1,
                disp: 0,
            });
        }
        // `%hN`: the high byte of operand N's register.
        if let Some(digits) = body.strip_prefix('h')
            && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            let idx: u8 = digits
                .parse()
                .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
            return Ok(AsmOpnd::HighRef(idx));
        }
        // `%N` or `%<size>N`. A leading size modifier is a single
        // letter b/w/k/q before the operand digits.
        let (size, digits) = match body.as_bytes().first() {
            Some(&b'b') if body.len() > 1 => (Some(AsmRegSize::Byte), &body[1..]),
            Some(&b'w') if body.len() > 1 => (Some(AsmRegSize::Word), &body[1..]),
            Some(&b'k') if body.len() > 1 => (Some(AsmRegSize::Long), &body[1..]),
            Some(&b'q') if body.len() > 1 => (Some(AsmRegSize::Quad), &body[1..]),
            _ => (None, body),
        };
        let idx: u8 = digits
            .parse()
            .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
        return Ok(AsmOpnd::Ref { idx, size });
    }
    Err(format!("inline asm: unsupported operand `{tok}`"))
}

/// Split an operand list on commas, but not commas inside `(...)` (a
/// scaled-index memory operand carries its own commas, as in
/// `8(%%rax, %%rbx, 4)`).
fn split_asm_operands(rest: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    // Single-quoted character constants and double-quoted symbol names are
    // opaque to comma and parenthesis scanning.
    let mut quote: Option<char> = None;
    let mut esc = false;
    for (i, c) in rest.char_indices() {
        if let Some(q) = quote {
            match c {
                _ if esc => esc = false,
                '\\' => esc = true,
                c if c == q => quote = None,
                _ => {}
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(rest[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = rest[start..].trim();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

/// The branches: a bare (non-`$`) operand is the address transferred to,
/// `xbegin`'s being the one an abort transfers to.
fn is_branch(mnem: &str) -> bool {
    matches!(
        mnem,
        "call" | "callw" | "calll" | "callq" | "jmp" | "jmpw" | "jmpl" | "jmpq" | "xbegin"
    ) || super::emit::jcc_cond(mnem).is_some()
        || super::emit::short_branch_opcode(mnem).is_some()
}

/// Mnemonics that take a substituted `%cN` / `%PN` as an address rather
/// than dereference it: the branches, and `lea`.
fn takes_bare_address(mnem: &str) -> bool {
    matches!(mnem, "lea" | "leaw" | "leal" | "leaq") || is_branch(mnem)
}

/// Segment-override prefix byte for a leading `%%fs:` / `%%gs:` (or the
/// single-`%` basic-asm spelling), with the remainder of the token.
fn split_seg_prefix(tok: &str) -> Option<(u8, &str)> {
    for (name, byte) in [
        ("es:", 0x26u8),
        ("cs:", 0x2E),
        ("ss:", 0x36),
        ("ds:", 0x3E),
        ("fs:", 0x64),
        ("gs:", 0x65),
    ] {
        if let Some(rest) = tok
            .strip_prefix("%%")
            .or_else(|| tok.strip_prefix('%'))
            .and_then(|t| t.strip_prefix(name))
        {
            return Some((byte, rest));
        }
    }
    None
}

/// Strip the register sigil from a memory-operand register token: the
/// extended-asm `%%` or the basic-asm `%`, with any whitespace between the
/// sigil and the name (`x (% rip)`) removed.
fn strip_reg_sigil(tok: &str) -> Option<&str> {
    let t = tok.trim();
    Some(
        t.strip_prefix("%%")
            .or_else(|| t.strip_prefix('%'))?
            .trim_start(),
    )
}

/// Parse a base / index register of a memory operand: `%%reg` (a word, long or
/// quad GP name -- the width selects the address size) or an operand reference
/// `%N` (an optional `q` size letter is the 64-bit name the address requires
/// anyway).
fn parse_mem_base(tok: &str) -> Option<AsmMemBase> {
    let body = strip_reg_sigil(tok)?;
    let digits = body.strip_prefix('q').unwrap_or(body);
    if !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()) {
        return Some(AsmMemBase::Ref(digits.parse().ok()?));
    }
    let (num, size) = reg_by_name(&fold_reg_case(body))?;
    if num >= 16 || size == AsmRegSize::Byte {
        return None;
    }
    Some(AsmMemBase::Reg { num, size })
}

/// Byte offset of the `(` matching a token's trailing `)`, or `None` when the
/// token does not end in a balanced parenthesized group.
fn matching_open_paren(tok: &str) -> Option<usize> {
    if !tok.ends_with(')') {
        return None;
    }
    let b = tok.as_bytes();
    let mut depth = 0i32;
    for i in (0..b.len()).rev() {
        match b[i] {
            b')' => depth += 1,
            b'(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Parse `prefix(inner)`: the `disp(%%reg)` / `disp(%N)` /
/// `disp(%%base, %%index, scale)` memory forms and the `LABEL(%rip)`
/// label-address form. `None` for shapes not modeled.
fn parse_mem_operand(prefix: &str, inner: &str, labels: &[&str]) -> Option<AsmOpnd> {
    let prefix = strip_outer_parens(prefix);
    let inner = inner.trim();
    // `(base, index, scale)`: a SIB form. The bare `(base, index)` defaults
    // the scale to 1.
    let parts = split_asm_operands(inner);
    if parts.len() >= 2 {
        if parts.len() > 3 {
            return None;
        }
        let disp = if prefix.is_empty() {
            0i32
        } else {
            i32::try_from(parse_int(prefix)?).ok()?
        };
        let scale = match parts.get(2) {
            Some(s) => match parse_int(s)? {
                v @ (1 | 2 | 4 | 8) => v as u8,
                _ => return None,
            },
            None => 1,
        };
        // A vector index register makes a VSIB address.
        if let Some(index) = strip_reg_sigil(parts[1])
            .and_then(|r| reg_by_name(&fold_reg_case(r)))
            .map(|(num, _)| num)
            .filter(|&n| (XMM_BASE..ST_BASE).contains(&n) || (ZMM_BASE..MASK_BASE).contains(&n))
        {
            return Some(AsmOpnd::Vsib {
                base: parse_mem_base(parts[0])?,
                index,
                scale,
                disp,
            });
        }
        let index = parse_mem_base(parts[1])?;
        // An empty base field (`disp(,%index,scale)`) is the no-base
        // scaled-index form: SIB base=101, mod=00, disp32.
        if parts[0].trim().is_empty() {
            return Some(AsmOpnd::IndexMem {
                index,
                scale,
                disp,
                sym: None,
            });
        }
        return Some(AsmOpnd::Mem {
            base: parse_mem_base(parts[0])?,
            index: Some(index),
            scale,
            disp,
        });
    }
    let reg_body = strip_reg_sigil(inner)?;
    // `(%dx)`: the variable I/O port of in/out/ins/outs. dx is the only
    // register the port parentheses name; it denotes the same port as the bare
    // `%dx` spelling, so it resolves to that register operand.
    if prefix.is_empty() && reg_by_name(reg_body) == Some((2, AsmRegSize::Word)) {
        return Some(AsmOpnd::Reg {
            reg: 2,
            size: AsmRegSize::Word,
        });
    }
    if reg_body == "rip" {
        // The address of a template-local label (named or `Nf` / `Nb`).
        if let Some(idx) = labels.iter().position(|&n| n == prefix) {
            return Some(AsmOpnd::LabelAddr {
                num: NAMED_LABEL_BASE + idx as u32,
                forward: true,
            });
        }
        if let Some((digits, forward)) = prefix
            .strip_suffix('f')
            .map(|d| (d, true))
            .or_else(|| prefix.strip_suffix('b').map(|d| (d, false)))
            && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            return Some(AsmOpnd::LabelAddr {
                num: digits.parse().ok()?,
                forward,
            });
        }
        // `%cN(%%rip)` / `%PN(%%rip)`: the displacement is an operand
        // reference, resolved at emit (a constant becomes the disp32 literal,
        // an address a RIP-relative relocation).
        if let Some(body) = prefix.strip_prefix('%')
            && let Some(&m) = body.as_bytes().first()
            && matches!(m, b'c' | b'P')
            && body.len() > 1
            && body[1..].bytes().all(|c| c.is_ascii_digit())
        {
            return Some(AsmOpnd::RipRelRef {
                idx: body[1..].parse().ok()?,
                symbolic: m == b'P',
            });
        }
        // A literal-displacement RIP-relative reference `disp(%rip)`: the
        // address is `rip + disp`, computed at run time with no relocation. An
        // empty displacement is zero.
        let disp = if prefix.is_empty() {
            0
        } else {
            i32::try_from(parse_int(prefix)?).ok()?
        };
        return Some(AsmOpnd::RipRel { disp });
    }
    let disp = if prefix.is_empty() {
        0i32
    } else {
        i32::try_from(parse_int(prefix)?).ok()?
    };
    // An operand-reference base `%N` or an explicit base register at the
    // width it was written; the width selects the instruction's address size.
    Some(AsmOpnd::Mem {
        base: parse_mem_base(inner)?,
        index: None,
        scale: 1,
        disp,
    })
}

/// Drop parentheses enclosing a whole memory-operand displacement. The
/// displacement is an expression, so `(2f)(%rip)` and `2f(%rip)` name the
/// same address; the same holds for a symbol or an integer.
fn strip_outer_parens(s: &str) -> &str {
    let mut s = s.trim();
    while matching_open_paren(s) == Some(0) {
        s = s[1..s.len() - 1].trim();
    }
    s
}

/// Parse a decimal or `0x`-hex integer, optionally signed.
fn parse_int(s: &str) -> Option<i64> {
    crate::badc_codegen::asm::eval_const_expr(s.trim())
}

/// The location expression of an operand, or `None` when the text holds no
/// location: an integer constant, a register name, a lone template label
/// reference (which has its own operand forms), or an operand reference.
/// Anything else the assembler's expression grammar accepts and that names
/// at least one symbol or template label is returned as written; the
/// evaluator resolves it once the layout is known, folding a same-section
/// difference and relocating what is left.
fn sym_disp_expr<'a>(prefix: &'a str, labels: &[&str], const_refs: bool) -> Option<&'a str> {
    let prefix = prefix.trim();
    // A relocation operator (`sym@GOTPCREL`) stays on the text the encoder reads.
    if let Some((bare, _)) = crate::badc_codegen::asm::split_reloc_op(prefix) {
        return sym_disp_expr(&bare, labels, false).map(|_| prefix);
    }
    // `%` in a displacement is a register or an operand reference, never a
    // link-time symbol; `const_refs` admits `%cN` / `%PN`, valued at emit.
    let refs = const_refs && crate::badc_codegen::asm::only_const_refs(prefix);
    if prefix.is_empty()
        || (prefix.contains('%') && !refs)
        || parse_int(prefix).is_some()
        // A lone label reference has its own operand forms, parenthesized
        // (`lea (2f)(%rip)`) as much as bare.
        || parse_label_ref(strip_outer_parens(prefix), labels).is_some()
    {
        return None;
    }
    let named = core::cell::Cell::new(refs);
    let resolve = |t: &str| {
        named.set(
            named.get()
                || crate::badc_codegen::asm::is_asm_symbol_template(t)
                || parse_label_ref(t, labels).is_some()
                || (prefix.contains('"') && t != "."),
        );
        Some(crate::badc_codegen::asm::AsmExprLeaf::Abs(0))
    };
    let ctx = crate::badc_codegen::asm::AsmExprCtx {
        resolve: &resolve,
        const_of: &|_| Some(0),
        lax_div: true,
    };
    crate::badc_codegen::asm::eval_asm_value(prefix, &ctx).ok()?;
    named.get().then_some(prefix)
}

/// Parse a memory reference whose displacement carries a link-time symbol:
/// the RIP-relative `sym(%rip)`, the no-base `sym(,%index,scale)`, and the
/// based `disp+sym(%base[, %index, scale])` forms, the last also with a
/// constant operand's `%cN` / `%PN` in the displacement. Returns the displacement
/// expression and the operand, which names it by the index `expr` the caller
/// gives it; `None` for any other shape.
fn parse_sym_mem<'a>(tok: &'a str, labels: &[&str], expr: u8) -> Option<(&'a str, AsmOpnd)> {
    let open = matching_open_paren(tok)?;
    let prefix = tok[..open].trim();
    let inner = tok[open + 1..tok.len() - 1].trim();
    let rip = strip_reg_sigil(inner) == Some("rip");
    let parts = split_asm_operands(inner);
    let based = !rip && parts.first().is_some_and(|b| !b.trim().is_empty());
    let sym = sym_disp_expr(prefix, labels, based)?;
    if rip {
        return Some((sym, AsmOpnd::SymRipRel { expr }));
    }
    if parts.len() > 3 {
        return None;
    }
    let (base, index_scale) = if parts.len() >= 2 {
        let index = parse_mem_base(parts[1])?;
        let scale = match parts.get(2) {
            Some(s) => match parse_int(s)? {
                v @ (1 | 2 | 4 | 8) => v as u8,
                _ => return None,
            },
            None => 1,
        };
        let base = match parts[0].trim() {
            "" => None,
            b => Some(parse_mem_base(b)?),
        };
        (base, Some((index, scale)))
    } else {
        (Some(parse_mem_base(inner)?), None)
    };
    let opnd = match (base, index_scale) {
        (None, Some((index, scale))) => AsmOpnd::IndexMem {
            index,
            scale,
            disp: 0,
            sym: Some(expr),
        },
        (Some(base), index_scale) => AsmOpnd::SymMem {
            base,
            index: index_scale.map(|(i, _)| i),
            scale: index_scale.map(|(_, s)| s).unwrap_or(1),
            expr,
        },
        (None, None) => return None,
    };
    Some((sym, opnd))
}

/// Parse an alignment directive body through the grammar the section engine
/// reads, so a template and a named section admit the same forms. On x86
/// `.align` takes a byte count.
fn parse_align_directive(name: &str, rest: &str) -> Result<AsmSectionItem, String> {
    match crate::badc_codegen::asm::parse_stream_layout_item(name, rest.trim(), false) {
        Some(Ok(item @ AsmSectionItem::Align { .. })) => Ok(item),
        Some(Err(e)) => Err(e),
        _ => Err(format!("inline asm: bad alignment `{rest}`")),
    }
}

/// Literal machine bytes for a raw-byte template piece, or `None` when the
/// piece is a mnemonic instruction. Two forms are recognized:
///
/// * a run of bare 2-hex-digit tokens (`CC C3 90`), each a byte value, and
/// * a `.byte` / `.word` / `.long` / `.quad` directive whose comma-separated
///   arguments are integer constants emitted little-endian at the directive's
///   width (the assembler idiom for hand-placed data).
///
/// The bare form reads its tokens as hexadecimal (so `90` is `0x90`); the
/// directive form reads C-style integer constants (`0x`-prefixed or decimal).
/// A directive with an argument that is not constant is not a raw-byte piece;
/// its values resolve at emit time.
fn parse_raw_bytes(piece: &str) -> Option<Vec<u8>> {
    let width = data_directive_width(piece.split_whitespace().next()?, false);
    if let Some(w) = width {
        let args = piece[piece.find(char::is_whitespace)?..].trim();
        let mut out = Vec::new();
        for a in args.split(',') {
            let v = parse_int(a.trim())?;
            out.extend_from_slice(&(v as u64).to_le_bytes()[..w]);
        }
        return Some(out);
    }
    // Bare hex-byte run: every whitespace-delimited token must be exactly two
    // hex digits, so a normal mnemonic (letters) is never mistaken for one.
    let tokens: Vec<&str> = piece.split_whitespace().collect();
    if !tokens.is_empty()
        && tokens
            .iter()
            .all(|t| t.len() == 2 && t.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        let bytes = tokens
            .iter()
            .map(|t| u8::from_str_radix(t, 16).unwrap())
            .collect();
        return Some(bytes);
    }
    None
}

pub(crate) use crate::badc_codegen::asm::{NAMED_LABEL_BASE, scan_label_names, split_label_def};

/// Parse an AT&T extended-asm template into its instruction sequence.
/// Instructions are separated by `;` or newlines; operands by commas.
pub(crate) fn parse_template(tmpl: &[u8]) -> Result<Vec<AsmInsn>, String> {
    parse_template_in(tmpl, false)
}

/// Parse file-scope / section-unit asm text. Basic asm has no operand list,
/// so `%kN` is an opmask register there; everything else parses as
/// [`parse_template`] parses it.
pub(crate) fn parse_file_template(tmpl: &[u8]) -> Result<Vec<AsmInsn>, String> {
    parse_template_in(tmpl, true)
}

fn parse_template_in(tmpl: &[u8], file_scope: bool) -> Result<Vec<AsmInsn>, String> {
    let text =
        core::str::from_utf8(tmpl).map_err(|_| String::from("inline asm: non-UTF8 template"))?;
    let stripped;
    let text = match crate::badc_codegen::asm::strip_asm_comments(
        text,
        crate::badc_codegen::asm::AsmComments::X86,
    ) {
        Some(t) => {
            stripped = t;
            stripped.as_str()
        }
        None => text,
    };
    let expanded;
    let text = match crate::badc_codegen::asm::expand_template_uniq(text) {
        Some(t) => {
            expanded = t;
            expanded.as_str()
        }
        None => text,
    };
    // Pre-scan the label definitions so operand parsing can tell a local
    // label from a symbol; named labels intern in definition order.
    let names = scan_label_names(text);
    if let Some(dup) = crate::badc_codegen::asm::duplicate_label_name(text) {
        return Err(format!("inline asm: symbol `{dup}` is already defined"));
    }
    let mut insns = Vec::new();
    for piece in crate::badc_codegen::asm::split_asm_statements(text) {
        let mut piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        // A leading label definition marks this point; the rest of the
        // piece, if any, follows on the same line.
        while let Some((name, rest)) = split_label_def(piece) {
            let num = if name.as_bytes()[0].is_ascii_digit() {
                let n: u32 = name
                    .parse()
                    .ok()
                    .filter(|&n| n < NAMED_LABEL_BASE)
                    .ok_or_else(|| format!("inline asm: bad label `{piece}`"))?;
                n
            } else {
                // The pre-scan interned every named definition.
                NAMED_LABEL_BASE + names.iter().position(|&n| n == name).unwrap() as u32
            };
            insns.push(AsmInsn {
                name: String::new(),
                mnemonic: Mnemonic::RawBytes,
                suffix: None,
                seg: None,
                rex: None,
                operands: Vec::new(),
                bytes: Vec::new(),
                sym_exprs: Vec::new(),
                label_def: Some(num),
                layout: None,
                disp32: false,
            });
            piece = rest.trim();
        }
        if piece.is_empty() {
            continue;
        }
        // `.cfi_*` directives describe unwind state to a DWARF consumer and
        // carry no code bytes. badc emits no unwind info for asm bodies, so
        // they are accepted and ignored.
        if piece.starts_with(".cfi_") {
            continue;
        }
        // A `.byte`-family directive whose arguments are not all constant:
        // an operand reference (`.long %c0`) or an expression over template
        // labels (`.byte 662b-661b`) resolves its value at emit time.
        if let Some((tok, rest)) = piece.split_once(char::is_whitespace)
            && let Some(w) = data_directive_width(tok, false)
            && parse_raw_bytes(piece).is_none()
        {
            let mut operands = Vec::new();
            let mut sym_exprs = Vec::new();
            for a in rest.split(',') {
                // Directive arguments are bare integers, not `$`-prefixed.
                let a = a.trim();
                operands.push(match parse_int(a) {
                    Some(v) => AsmOpnd::Imm(v),
                    None if a.contains('%') => parse_operand(a, &names, file_scope)?,
                    None => {
                        let expr = sym_disp_expr(a, &names, false).ok_or_else(|| {
                            format!("inline asm: bad `{tok}`-directive value `{a}`")
                        })?;
                        let idx = u8::try_from(sym_exprs.len())
                            .map_err(|_| String::from("inline asm: too many symbol operands"))?;
                        sym_exprs.push(String::from(expr));
                        AsmOpnd::ImmSym { expr: idx }
                    }
                });
            }
            insns.push(AsmInsn {
                name: String::new(),
                mnemonic: Mnemonic::Data(w as u8),
                suffix: None,
                seg: None,
                rex: None,
                operands,
                bytes: Vec::new(),
                sym_exprs,
                label_def: None,
                layout: None,
                disp32: false,
            });
            continue;
        }
        // A raw-byte piece (hex-byte run or `.byte`-family directive) emits its
        // bytes verbatim with no operands.
        if let Some(bytes) = parse_raw_bytes(piece) {
            insns.push(AsmInsn {
                name: String::new(),
                mnemonic: Mnemonic::RawBytes,
                suffix: None,
                seg: None,
                rex: None,
                operands: Vec::new(),
                bytes,
                sym_exprs: Vec::new(),
                label_def: None,
                layout: None,
                disp32: false,
            });
            continue;
        }
        // The space-and-fill family (`.skip` / `.space` / `.zero` / `.fill`)
        // repeats a unit of bytes. The count is a constant expression over
        // labels resolved at emit time (a patch site pads its original to the
        // replacement length); `bytes` carries the unit to repeat.
        if let Some((dir, rest)) = piece
            .split_once(char::is_whitespace)
            .or(Some((piece, "")))
            .filter(|(d, _)| crate::badc_codegen::asm::is_fill_directive(d))
        {
            let (count_expr, unit, value) =
                crate::badc_codegen::asm::parse_fill_operands(dir, rest.trim())?;
            insns.push(AsmInsn {
                name: String::new(),
                mnemonic: Mnemonic::Skip,
                suffix: None,
                seg: None,
                rex: None,
                operands: Vec::new(),
                bytes: (value as u64).to_le_bytes()[..unit as usize].to_vec(),
                sym_exprs: alloc::vec![String::from(count_expr)],
                label_def: None,
                layout: None,
                disp32: false,
            });
            continue;
        }
        // The alignment directives inside the code stream pad to an alignment
        // boundary (a `.pushsection` block handles these on its own path).
        let (dir_tok, dir_rest) = match piece.split_once(char::is_whitespace) {
            Some((t, r)) => (t, r.trim()),
            None => (piece, ""),
        };
        if crate::badc_codegen::asm::align_directive(dir_tok).is_some() {
            insns.push(AsmInsn {
                name: String::new(),
                mnemonic: Mnemonic::RawBytes,
                suffix: None,
                seg: None,
                rex: None,
                operands: Vec::new(),
                bytes: Vec::new(),
                sym_exprs: Vec::new(),
                label_def: None,
                layout: Some(parse_align_directive(dir_tok, dir_rest)?),
                disp32: false,
            });
            continue;
        }
        // Mnemonic is the first whitespace-delimited token; the operand
        // list is the remainder, comma-separated.
        let (mut mnem_tok, mut rest) = match piece.find(char::is_whitespace) {
            Some(p) => (&piece[..p], piece[p..].trim()),
            None => (piece, ""),
        };
        // A prefix may lead the instruction it applies to on the same
        // statement (`rep stosw`, `lock xaddl ...`) as well as stand alone
        // (`repe; cmpsb`). Emit each leading prefix as its own entry and
        // carry on with the rest of the statement. A REX prefix is the
        // exception: leading an instruction it merges into that
        // instruction's own REX byte, and only a statement of its own
        // deposits a byte.
        // The `{vex}` pseudo-prefix asks for the VEX form of an instruction
        // otherwise encoded with EVEX: AVX-IFMA's, which takes only this way.
        // `{disp32}` asks for the 32-bit displacement and is a no-op on an
        // instruction that has none.
        let (mut force_vex, mut disp32) = (false, false);
        while !rest.is_empty() {
            match mnem_tok {
                "{vex}" => force_vex = true,
                "{disp32}" => disp32 = true,
                _ => break,
            }
            (mnem_tok, rest) = match rest.find(char::is_whitespace) {
                Some(p) => (&rest[..p], rest[p..].trim()),
                None => (rest, ""),
            };
        }
        let mut rex = None;
        while !rest.is_empty()
            && let Some((Mnemonic::Prefix(b), None)) = split_mnemonic(mnem_tok)
        {
            if (0x40..=0x4F).contains(&b) {
                rex = Some(rex.unwrap_or(0x40u8) | b);
            } else {
                insns.push(AsmInsn {
                    name: String::from(mnem_tok),
                    mnemonic: Mnemonic::Prefix(b),
                    suffix: None,
                    seg: None,
                    rex: None,
                    operands: Vec::new(),
                    bytes: Vec::new(),
                    sym_exprs: Vec::new(),
                    label_def: None,
                    layout: None,
                    disp32: false,
                });
            }
            (mnem_tok, rest) = match rest.find(char::is_whitespace) {
                Some(p) => (&rest[..p], rest[p..].trim()),
                None => (rest, ""),
            };
        }
        // The rest of the statement reads the mnemonic as text (the direct
        // branches below), so resolve its case once here.
        let folded = fold_mnemonic_case(mnem_tok);
        let mnem_tok = folded.as_deref().unwrap_or(mnem_tok);
        // `cmpneqsd a, b` is `cmpsd $4, a, b`.
        let spelled;
        let (mnem_tok, rest) = match sse_cmp_predicate(mnem_tok) {
            Some((compare, predicate)) => {
                spelled = format!("${predicate}, {rest}");
                (compare, spelled.as_str())
            }
            None => (mnem_tok, rest),
        };
        let (mnemonic, suffix) = match force_vex {
            true => vex_requested(mnem_tok).map(|m| (m, None)),
            false => split_mnemonic(mnem_tok),
        }
        .ok_or_else(|| format!("inline asm: unsupported instruction `{mnem_tok}`"))?;
        // A direct `call` / `jmp` / `jcc` to a symbol name or to an expression
        // over symbols and labels (`call schedule`, `jmp sym + 4`) is a symbol
        // reference; the target is resolved to a rel32 by a relocation, not
        // parsed as a register / immediate / memory operand. A name the
        // template defines as a label resolves locally instead. The name may
        // embed operand references (`call helper_%c0`), which are
        // substituted at emit time, so the text is kept verbatim here. A
        // name that spells a register is a symbol too: registers take `%`.
        let bare = crate::badc_codegen::asm::split_reloc_op(rest)
            .map_or_else(|| String::from(rest), |b| b.0);
        let is_symbol_target = !rest.is_empty()
            && (crate::badc_codegen::asm::is_asm_symbol_template(&bare)
                || crate::badc_codegen::asm::is_asm_branch_expr(&bare))
            && !names.contains(&bare.as_str());
        if is_branch(mnem_tok) && is_symbol_target {
            insns.push(AsmInsn {
                name: String::from(mnem_tok),
                mnemonic,
                suffix,
                seg: None,
                rex,
                operands: Vec::new(),
                bytes: Vec::new(),
                sym_exprs: alloc::vec![alloc::string::String::from(rest)],
                label_def: None,
                layout: None,
                disp32,
            });
            continue;
        }
        let mut operands = Vec::new();
        // The segment overrides written on the operands, by operand.
        let mut segs: Vec<(usize, u8)> = Vec::new();
        // Displacement and immediate expressions the operands name by index.
        let mut sym_exprs: Vec<String> = Vec::new();
        // `{%kN}` / `{z}` / `{1toN}` decorate an operand and a rounding
        // control stands alone, but each encodes as EVEX prefix fields, so
        // they are collected per instruction.
        let mut decor = super::simd::Decor::default();
        if !rest.is_empty() {
            for op in split_asm_operands(rest) {
                let op = strip_evex_decorators(op, &mut decor)?;
                if op.is_empty() {
                    continue;
                }
                // AT&T's indirect-branch marker `*` selects no encoding of
                // its own -- the operand kind does -- so it is stripped
                // before the operand forms are matched. It does decide how
                // a bare address reads: `jmp 0x1234` branches there,
                // `jmp *0x1234` through the word stored there.
                let (op, indirect) = match op.strip_prefix('*') {
                    Some(rest) => (rest, true),
                    None => (op, false),
                };
                // A `%%fs:` / `%%gs:` segment override rides the instruction
                // (one memory operand per instruction); the remainder is the
                // memory reference, a bare integer being an absolute
                // displacement.
                let tok = match split_seg_prefix(op) {
                    Some((byte, rem)) => {
                        segs.push((operands.len(), byte));
                        if let Some(disp) = parse_int(rem) {
                            operands.push(AsmOpnd::AbsMem { disp, sym: None });
                            continue;
                        }
                        rem
                    }
                    None => op,
                };
                let next = u8::try_from(sym_exprs.len())
                    .map_err(|_| String::from("inline asm: too many symbol operands"))?;
                // `$expr`: a symbol expression the instruction takes as an
                // absolute immediate, distinct from a `$int` / `$Nf` label.
                if let Some(expr) = tok.strip_prefix('$')
                    && parse_int(expr).is_none()
                    && reg_by_name(expr).is_none()
                    && let Some(sym) = sym_disp_expr(strip_outer_parens(expr), &names, false)
                {
                    sym_exprs.push(String::from(sym));
                    operands.push(AsmOpnd::ImmSym { expr: next });
                    continue;
                }
                // `sym(,%index,scale)` / `disp+sym(%base)`: a memory reference
                // whose displacement is a symbol expression; the operand marks
                // where its disp32 field goes.
                if let Some((sym, opnd)) = parse_sym_mem(tok, &names, next) {
                    sym_exprs.push(String::from(sym));
                    operands.push(opnd);
                    continue;
                }
                // A bare address with no base register: AT&T spells an
                // absolute memory reference without the `$` an immediate
                // carries. The literal form is the whole address; a symbol
                // form takes a relocation in the displacement field.
                if (indirect || !is_branch(mnem_tok)) && !tok.starts_with(['%', '$']) {
                    if let Some(disp) = parse_int(tok) {
                        operands.push(AsmOpnd::AbsMem { disp, sym: None });
                        continue;
                    }
                    if let Some(sym) = sym_disp_expr(tok, &names, false) {
                        sym_exprs.push(String::from(sym));
                        operands.push(AsmOpnd::AbsMem {
                            disp: 0,
                            sym: Some(next),
                        });
                        continue;
                    }
                }
                // A bare `%cN` / `%PN` dereferences, except where the
                // instruction consumes the value as an address.
                operands.push(match parse_operand(tok, &names, file_scope)? {
                    AsmOpnd::RefConst { idx, symbolic } if !takes_bare_address(mnem_tok) => {
                        AsmOpnd::AbsMemRef { idx, symbolic }
                    }
                    o => o,
                });
            }
        }
        let mnemonic = match force_vex {
            // Any operand the VEX form cannot take is the encoder's refusal.
            true if decor == super::simd::Decor::default() => mnemonic,
            true => {
                return Err(format!(
                    "inline asm: `{{vex}} {mnem_tok}` takes no EVEX decorator"
                ));
            }
            false => resolve_evex(mnemonic, mnem_tok, &operands, decor)?,
        };
        let seg = instruction_segment(mnemonic, &operands, &segs)?;
        insns.push(AsmInsn {
            name: String::from(mnem_tok),
            mnemonic,
            suffix,
            seg,
            rex,
            operands,
            bytes: Vec::new(),
            sym_exprs,
            label_def: None,
            layout: None,
            disp32,
        });
    }
    Ok(insns)
}

/// The rounding control a stand-alone `{...}` operand names.
fn rounding_control(group: &str) -> Option<super::simd::Rc> {
    use super::simd::Rc;
    Some(match group {
        "rn-sae" => Rc::Round(0),
        "rd-sae" => Rc::Round(1),
        "ru-sae" => Rc::Round(2),
        "rz-sae" => Rc::Round(3),
        "sae" => Rc::Sae,
        _ => return None,
    })
}

/// Strip the `{...}` decorator groups from an operand token, recording them in
/// `decor`. A rounding control stands alone as an operand of its own, which
/// leaves the token empty.
fn strip_evex_decorators<'a>(
    op: &'a str,
    decor: &mut super::simd::Decor,
) -> Result<&'a str, String> {
    let mut tok = op.trim_end();
    while let Some(body) = tok.strip_suffix('}') {
        let Some(at) = body.rfind('{') else {
            return Err(format!("inline asm: unbalanced `{{` in operand `{op}`"));
        };
        let (head, group) = (body[..at].trim_end(), &body[at + 1..]);
        if let Some(rc) = rounding_control(group) {
            if !head.is_empty() {
                return Err(format!(
                    "inline asm: `{{{group}}}` is an operand of its own, not a decorator"
                ));
            }
            if decor.rc.replace(rc).is_some() {
                return Err(String::from("inline asm: more than one rounding control"));
            }
            return Ok(head);
        }
        match group {
            "z" => decor.zeroing = true,
            // `{%kN}` or, in extended asm, the escaped `{%%kN}`.
            _ if group.starts_with("%k") || group.starts_with("%%k") => {
                let name = group.strip_prefix("%%").unwrap_or(&group[1..]);
                let Some(k) = mask_by_name(name) else {
                    return Err(format!("inline asm: `{{{group}}}` names no mask register"));
                };
                if k == 0 {
                    return Err(String::from("inline asm: `%k0` is not a write mask"));
                }
                decor.mask = k;
            }
            _ if group.starts_with("1to") => {
                let n: u8 = group[3..]
                    .parse()
                    .map_err(|_| format!("inline asm: bad broadcast `{{{group}}}`"))?;
                decor.bcast = n;
            }
            _ => {
                return Err(format!("inline asm: unknown decorator `{{{group}}}`"));
            }
        }
        if head.is_empty() {
            return Err(format!("inline asm: `{{{group}}}` decorates no operand"));
        }
        tok = head;
    }
    Ok(tok)
}

/// Settle a vector instruction's encoding. VEX stays where it reaches; a
/// mnemonic that names an EVEX-only register (zmm, xmm/ymm16..31), carries a
/// decorator, or takes an operand its VEX form has no encoding for must go
/// EVEX, and a name with no EVEX form in the table is refused rather than
/// truncated onto VEX.
fn resolve_evex(
    mnemonic: Mnemonic,
    name: &str,
    operands: &[AsmOpnd],
    d: super::simd::Decor,
) -> Result<Mnemonic, String> {
    // An opmask operand of a vector instruction (a compare or test
    // destination, a mask <-> vector move) has only an EVEX form; the `k*`
    // set itself is VEX-encoded.
    let native_mask = matches!(mnemonic, Mnemonic::Simd(n) if super::simd::takes_mask(n));
    let evex_reg = operands.iter().any(|o| match *o {
        AsmOpnd::Reg { reg, .. } => {
            super::evex::reg_needs_evex(reg) || (!native_mask && is_mask_reg(reg))
        }
        _ => false,
    });
    let is_mem = |o: &AsmOpnd| {
        matches!(
            o,
            AsmOpnd::Mem { .. }
                | AsmOpnd::AbsMem { .. }
                | AsmOpnd::IndexMem { .. }
                | AsmOpnd::SymMem { .. }
                | AsmOpnd::Vsib { .. }
        )
    };
    // Operands no VEX or legacy form takes, which AVX-512 added: a memory
    // source of a shift by immediate, a general-register broadcast source,
    // an index vector in a permute's immediate position.
    let evex_only_operand = match mnemonic {
        Mnemonic::Simd(n) => {
            use super::simd::Shape;
            let shapes: Vec<Option<Shape>> = (operands.iter().rev())
                .map(|o| match *o {
                    AsmOpnd::Reg { reg, size } => Some(Shape::Reg(Concrete::Reg { reg, size })),
                    AsmOpnd::Imm(_) => Some(Shape::Imm),
                    _ if is_mem(o) => Some(Shape::Mem),
                    _ => None,
                })
                .collect();
            super::simd::evex_only(n, &shapes)
        }
        _ => false,
    };
    match mnemonic {
        // A name only AVX-512 has; the catalog picks its row from the operands.
        Mnemonic::Avx512 { name, width, .. } => Ok(Mnemonic::Avx512 {
            name,
            decor: d,
            width,
        }),
        _ if evex_reg || evex_only_operand || d != super::simd::Decor::default() => {
            let (name, width) = super::simd::evex_mnemonic(name).ok_or_else(|| {
                format!("inline asm: `{name}` has no EVEX (AVX-512) form these operands can take")
            })?;
            Ok(Mnemonic::Avx512 {
                name,
                decor: d,
                width,
            })
        }
        _ => Ok(mnemonic),
    }
}

// ------------------------------------------------------------------
// Encoding primitives (local copies of the shared REX / ModR/M
// helpers so this module needs no wider visibility into `encode`).
// ------------------------------------------------------------------

/// Emit a VEX prefix. `r`/`x`/`b` are the (non-inverted) high bits of ModRM.reg,
/// SIB.index, and ModRM.rm/base; VEX stores them inverted. `map` is the opcode
/// map (1 = 0F, 2 = 0F38, 3 = 0F3A), `w` the VEX.W bit, `vvvv` the src1
/// register 0..15 (inverted here), `l` the 256-bit bit, `pp` the SSE-prefix
/// selector (0/1/2/3). Uses the 2-byte form (C5) when x, b, and w are clear and
/// the map is 0F; else the 3-byte form (C4).
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_vex(
    code: &mut impl super::table::Bytes,
    r: bool,
    x: bool,
    b: bool,
    map: u8,
    w: bool,
    vvvv: u8,
    l: u8,
    pp: u8,
) {
    let inv_vvvv = !vvvv & 0x0F;
    if !x && !b && !w && map == 1 {
        code.push(0xC5);
        code.push((u8::from(!r) << 7) | (inv_vvvv << 3) | (l << 2) | pp);
    } else {
        code.push(0xC4);
        code.push((u8::from(!r) << 7) | (u8::from(!x) << 6) | (u8::from(!b) << 5) | map);
        code.push((u8::from(w) << 7) | (inv_vvvv << 3) | (l << 2) | pp);
    }
}

pub(super) fn rex(w: bool, r: bool, x: bool, b: bool) -> u8 {
    let mut v = 0x40;
    if w {
        v |= 0x08;
    }
    if r {
        v |= 0x04;
    }
    if x {
        v |= 0x02;
    }
    if b {
        v |= 0x01;
    }
    v
}

pub(super) fn modrm_reg(reg: u8, rm: u8) -> u8 {
    // Register-direct form (mod = 11).
    0xC0 | ((reg & 7) << 3) | (rm & 7)
}

/// The disp8 field of a memory reference, or `None` when the displacement
/// needs the disp32 form. `n` is the scale the hardware multiplies the field
/// by: 1 everywhere but EVEX, where the tuple type fixes it, so a
/// displacement encodes as disp8 only when it is a multiple of `n` and the
/// quotient fits a signed byte.
pub(super) fn disp8_of(disp: i32, n: i32) -> Option<i8> {
    debug_assert!(n > 0);
    (disp % n == 0)
        .then(|| disp / n)
        .and_then(|q| i8::try_from(q).ok())
}

/// Emit a ModR/M (plus SIB / displacement as the base register and `disp`
/// require) for a `disp(%base)` memory reference with ModRM.reg = `reg`.
/// REX.B for `base >= 8` and any operand-size prefix are emitted by the
/// caller. rbp / r13 (rm=101) have no mod=00 form (that means RIP-relative),
/// so a zero displacement still encodes as disp8=0 there; rsp / r12 (rm=100)
/// take a no-index SIB byte. `n` is the disp8 scale (see [`disp8_of`]).
fn modrm_mem(code: &mut impl super::table::Bytes, reg: u8, base: u8, disp: i32, n: i32) {
    let rm = base & 7;
    let d8 = disp8_of(disp, n);
    let mod_: u8 = if disp == 0 && rm != 5 {
        0
    } else if d8.is_some() {
        1
    } else {
        2
    };
    code.push((mod_ << 6) | ((reg & 7) << 3) | rm);
    if rm == 4 {
        code.push(0x24);
    }
    match mod_ {
        1 => code.push(d8.unwrap_or_default() as u8),
        2 => code.extend_from_slice(&disp.to_le_bytes()),
        _ => {}
    }
}

/// The r/m addressing of a memory operand for the arms below: `disp(%base)`,
/// the scaled-index forms, the RIP-relative one, and the absolute address.
#[derive(Clone, Copy)]
pub(super) struct MemRm {
    /// Base register, or `None` for a RIP-relative, absolute, or base-less
    /// scaled-index reference.
    base: Option<u8>,
    /// Scaled index register and its scale.
    index: Option<(u8, u8)>,
    disp: i32,
    /// A reference with no base and no index is RIP-relative when set and an
    /// absolute address otherwise.
    riprel: bool,
}

impl MemRm {
    pub(super) fn of(c: &Concrete) -> Option<MemRm> {
        match *c {
            Concrete::Mem {
                base,
                index,
                scale,
                disp,
                ..
            } => Some(MemRm {
                base: Some(base),
                index: index.map(|i| (i, scale)),
                disp,
                riprel: false,
            }),
            Concrete::IndexMem {
                index, scale, disp, ..
            } => Some(MemRm {
                base: None,
                index: Some((index, scale)),
                disp,
                riprel: false,
            }),
            Concrete::RipRel { disp, .. } => Some(MemRm {
                base: None,
                index: None,
                disp,
                riprel: true,
            }),
            Concrete::AbsMem { disp, .. } => Some(MemRm {
                base: None,
                index: None,
                disp,
                riprel: false,
            }),
            _ => None,
        }
    }

    /// REX.B, set by a high base register. A base-less reference names none.
    pub(super) fn rex_b(self) -> bool {
        self.base.is_some_and(|b| b >= 8)
    }

    /// The addressing of a VSIB operand whose index is one of the `count`
    /// registers from `bank`.
    pub(super) fn vsib(c: &Concrete, bank: u8, count: u8) -> Option<MemRm> {
        match *c {
            Concrete::Vsib {
                base,
                index,
                scale,
                disp,
            } if (bank..bank + count).contains(&index) => Some(MemRm {
                base: Some(base),
                index: Some((index - bank, scale)),
                disp,
                riprel: false,
            }),
            _ => None,
        }
    }

    /// REX.X, set by bit 3 of the index register.
    pub(super) fn rex_x(self) -> bool {
        self.index.is_some_and(|(i, _)| i & 8 != 0)
    }

    /// Bit 4 of a VSIB index register, which EVEX.V' carries.
    pub(super) fn index_hi(self) -> bool {
        self.index.is_some_and(|(i, _)| i & 16 != 0)
    }

    /// Emit the ModR/M (plus SIB / displacement) with ModRM.reg = `reg` at
    /// address size `addr`, routing a 16-bit address through the fixed
    /// base / index pairs. RIP-relative is mod=00, r/m=101 with a disp32; an
    /// absolute address is mod=00, r/m=110 with a disp16 at the 16-bit
    /// address size and mod=00, r/m=101 with a disp32 outside long mode,
    /// where that encoding is not RIP-relative.
    pub(super) fn emit(
        self,
        code: &mut impl super::table::Bytes,
        mode: super::table::Mode,
        addr: u8,
        reg: u8,
    ) -> Result<(), String> {
        if addr == 2 {
            if self.riprel {
                return Err(String::from(
                    "inline asm: RIP-relative addressing exists only in 64-bit mode",
                ));
            }
            let (bytes, n) = super::table::modrm_mem16(reg, self.base, self.index, self.disp)?;
            code.extend_from_slice(&bytes[..n]);
        } else if (self.base, self.index, self.riprel) == (None, None, false)
            && mode != super::table::Mode::Bits64
        {
            code.push(((reg & 7) << 3) | 5);
            code.extend_from_slice(&self.disp.to_le_bytes());
        } else {
            self.emit_scaled(code, reg, 1);
        }
        Ok(())
    }

    /// As [`MemRm::emit`], with `n` the EVEX disp8 scale (see [`disp8_of`]).
    /// RIP-relative and the long-mode absolute form (mod=00, r/m=100, SIB
    /// base=101 index=100) take a disp32 whatever the tuple type, so `n` does
    /// not reach them.
    pub(super) fn emit_scaled(self, code: &mut impl super::table::Bytes, reg: u8, n: i32) {
        match (self.base, self.index) {
            (Some(base), None) => modrm_mem(code, reg, base, self.disp, n),
            (base, Some((index, scale))) => modrm_sib(code, reg, base, index, scale, self.disp, n),
            (None, None) => {
                if self.riprel {
                    code.push(((reg & 7) << 3) | 5);
                } else {
                    code.push(((reg & 7) << 3) | 4);
                    code.push(0x25);
                }
                code.extend_from_slice(&self.disp.to_le_bytes());
            }
        }
    }
}

/// Emit the ModR/M + SIB + displacement of a scaled-index reference. A
/// base-less one is mod=00 with SIB.base=101 and a disp32 (the absolute
/// `disp(,%index,scale)` form); rbp / r13 as a base has no zero-displacement
/// encoding, so it takes a disp8 of zero. `n` is the disp8 scale (see
/// [`disp8_of`]).
fn modrm_sib(
    code: &mut impl super::table::Bytes,
    reg: u8,
    base: Option<u8>,
    index: u8,
    scale: u8,
    disp: i32,
    n: i32,
) {
    let log_scale = match scale {
        1 => 0u8,
        2 => 1,
        4 => 2,
        _ => 3,
    };
    let d8 = disp8_of(disp, n);
    let mod_: u8 = match base {
        None => 0,
        Some(b) if disp == 0 && (b & 7) != 5 => 0,
        Some(_) if d8.is_some() => 1,
        Some(_) => 2,
    };
    code.push((mod_ << 6) | ((reg & 7) << 3) | 4);
    code.push((log_scale << 6) | ((index & 7) << 3) | base.map_or(5, |b| b & 7));
    match mod_ {
        1 => code.push(d8.unwrap_or_default() as u8),
        _ if base.is_none() || mod_ == 2 => code.extend_from_slice(&disp.to_le_bytes()),
        _ => {}
    }
}

/// The table encoder's name for a mnemonic that keeps a bespoke parse but
/// encodes through the catalog, or a catalog-passthrough mnemonic's own.
pub(crate) fn table_name(mnemonic: Mnemonic) -> Option<&'static str> {
    use Mnemonic as M;
    Some(match mnemonic {
        M::Table(name) => name,
        M::Add => "add",
        M::Sub => "sub",
        M::And => "and",
        M::Or => "or",
        M::Xor => "xor",
        M::Mov => "mov",
        M::Shl => "shl",
        M::Shr => "shr",
        M::Sar => "sar",
        M::Bswap => "bswap",
        M::Xadd => "xadd",
        M::Cmpxchg => "cmpxchg",
        M::Inc => "inc",
        M::Dec => "dec",
        M::Rdtsc => "rdtsc",
        M::Rdtscp => "rdtscp",
        M::Cpuid => "cpuid",
        M::Xgetbv => "xgetbv",
        M::Nop => "nop",
        M::Cli => "cli",
        M::Sti => "sti",
        M::Invd => "invd",
        M::Wbinvd => "wbinvd",
        M::Rdmsr => "rdmsr",
        M::Wrmsr => "wrmsr",
        M::Rdpmc => "rdpmc",
        M::Monitor => "monitor",
        M::Mwait => "mwait",
        M::Hlt => "hlt",
        M::Pause => "pause",
        M::Int => "int",
        _ => return None,
    })
}

/// Map a template instruction to the table encoder's mnemonic name and its
/// operands in Intel (`dst, src`) order, or `None` when this mnemonic keeps its
/// bespoke encoding below. Template operands are AT&T (`src, dst`), so a
/// two-operand form is transposed; a shift's count operand moves after the
/// destination, and an omitted count becomes the implicit `1`. Instructions
/// naming a control / debug / segment / MMX register (marked `reg >= 16`) stay
/// on the bespoke path.
pub(crate) fn to_table(
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Option<(&'static str, Option<u8>, Vec<super::table::Opnd>)> {
    use super::table::Opnd;
    use Mnemonic as M;
    // A catalog-passthrough mnemonic carries its own name; arrange the AT&T
    // operands into the table's Intel order by arity and route straight through.
    if let M::Table(name) = mnemonic {
        return to_table_generic(name, suffix, ops);
    }
    // `int $3` encodes as the one-byte breakpoint `int3`.
    if let (M::Int, [Concrete::Imm(3)]) = (mnemonic, ops) {
        return Some(("int3", None, Vec::new()));
    }
    let name = table_name(mnemonic)?;
    if ops
        .iter()
        .any(|o| matches!(o, Concrete::Reg { reg, .. } if *reg >= MMX_BASE))
    {
        return None;
    }
    let cvt = table_opnd;
    let tops: Vec<Opnd> = match mnemonic {
        M::Rdtsc
        | M::Rdtscp
        | M::Cpuid
        | M::Xgetbv
        | M::Cli
        | M::Sti
        | M::Invd
        | M::Wbinvd
        | M::Rdmsr
        | M::Wrmsr
        | M::Rdpmc
        | M::Monitor
        | M::Mwait
        | M::Hlt
        | M::Pause => Vec::new(),
        // An operand selects the multi-byte NOP, 0F 1F /0.
        M::Nop => match ops {
            [] => Vec::new(),
            [rm] => alloc::vec![cvt(rm)?],
            _ => return None,
        },
        M::Bswap | M::Inc | M::Dec | M::Int => match ops {
            [rm] => alloc::vec![cvt(rm)?],
            _ => return None,
        },
        M::Shl | M::Shr | M::Sar => match ops {
            [dst] => alloc::vec![cvt(dst)?, Opnd::Imm(1)],
            [count, dst] => {
                let c = match *count {
                    Concrete::Imm(v) => Opnd::Imm(v),
                    // The shift count is CL regardless of the register's name.
                    Concrete::Reg { reg: 1, .. } => Opnd::Reg { num: 1, width: 1 },
                    _ => return None,
                };
                alloc::vec![cvt(dst)?, c]
            }
            _ => return None,
        },
        // ALU / mov / xadd / cmpxchg: AT&T `op src, dst` -> Intel `op dst, src`.
        _ => match ops {
            [src, dst] => alloc::vec![cvt(dst)?, cvt(src)?],
            _ => return None,
        },
    };
    Some((name, suffix.map(|s| s.bytes()), tops))
}

/// Arrange the operands of a catalog-passthrough mnemonic
/// ([`Mnemonic::Table`]) into the table's Intel order, by arity: no operands
/// stay empty, a unary form passes its operand, a two-operand form transposes
/// AT&T `src, dst` to `dst, src`, and a shift / rotate takes its count (CL or an
/// immediate) after the destination with an omitted count meaning `1`. Operands
/// naming a register with no catalog form (MMX / control / debug / segment,
/// `reg >= MMX_BASE`) return `None`.
fn to_table_generic(
    name: &'static str,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Option<(&'static str, Option<u8>, Vec<super::table::Opnd>)> {
    use super::table::Opnd;
    if ops
        .iter()
        .any(|o| matches!(o, Concrete::Reg { reg, .. } if *reg >= MMX_BASE))
    {
        return None;
    }
    let shift_like = matches!(
        name,
        "shl" | "shr" | "sar" | "sal" | "rol" | "ror" | "rcl" | "rcr"
    );
    let tops = match ops {
        [] => Vec::new(),
        [rm] if shift_like => alloc::vec![table_opnd(rm)?, Opnd::Imm(1)],
        [rm] => alloc::vec![table_opnd(rm)?],
        [count, dst] if shift_like => {
            let c = match *count {
                Concrete::Imm(v) => Opnd::Imm(v),
                // The shift / rotate count is CL regardless of the register's name.
                Concrete::Reg { reg: 1, .. } => Opnd::Reg { num: 1, width: 1 },
                _ => return None,
            };
            alloc::vec![table_opnd(dst)?, c]
        }
        // `imul $imm, %reg` is the three-operand form with the destination
        // repeated as the source; only the two-operand spelling reaches here,
        // since the catalog has no immediate row of arity two.
        [Concrete::Imm(v), dst] if name == "imul" => {
            alloc::vec![table_opnd(dst)?, table_opnd(dst)?, Opnd::Imm(*v)]
        }
        // AT&T syntax keeps a pair of immediates (`enter`) and `bound`'s
        // operands in Intel order.
        [a @ Concrete::Imm(_), b @ Concrete::Imm(_)] => alloc::vec![table_opnd(a)?, table_opnd(b)?],
        [a, b] if name == "bound" => alloc::vec![table_opnd(a)?, table_opnd(b)?],
        [src, dst] => alloc::vec![table_opnd(dst)?, table_opnd(src)?],
        [src, rm, dst] => alloc::vec![table_opnd(dst)?, table_opnd(rm)?, table_opnd(src)?],
        _ => return None,
    };
    Some((name, suffix.map(|s| s.bytes()), tops))
}

/// Convert a resolved operand to the table encoder's operand form; `None` for
/// the moffs address, which no catalog form takes.
fn table_opnd(c: &Concrete) -> Option<super::table::Opnd> {
    use super::table::Opnd;
    Some(match *c {
        Concrete::Reg { reg, size } => Opnd::Reg {
            num: reg,
            width: size.bytes(),
        },
        Concrete::HighReg(n) => Opnd::HighByteReg(n),
        Concrete::Mem {
            base,
            index,
            scale,
            disp,
            size,
        } => Opnd::Mem {
            base,
            index,
            scale,
            disp,
            width: size.bytes(),
        },
        Concrete::AbsMem { disp, size } => Opnd::AbsMem {
            disp,
            width: size.bytes(),
        },
        Concrete::IndexMem {
            index,
            scale,
            disp,
            size,
        } => Opnd::IndexMem {
            index,
            scale,
            disp,
            width: size.bytes(),
        },
        Concrete::RipRel { disp, size } => Opnd::RipRel {
            disp,
            width: size.bytes(),
        },
        Concrete::Imm(v) => Opnd::Imm(v),
        Concrete::Moffs { .. } | Concrete::Vsib { .. } => return None,
    })
}

/// Bytes an encoding places after its immediate field. x86 puts the immediate
/// last, save for the direct far branch, whose 16-bit selector trails the
/// offset. The emitter needs it to settle a symbol immediate's field width by
/// re-encoding.
pub(crate) fn imm_field_tail(mnemonic: Mnemonic) -> usize {
    match mnemonic {
        Mnemonic::FarBranch { .. } => 2,
        _ => 0,
    }
}

/// The segment override an instruction carries, from those written on its
/// operands. A string operation's `rDI` operand is in the ES segment, which
/// no prefix overrides (SDM, MOVS / CMPS / STOS / SCAS / INS): `%es:` on it
/// emits nothing and another segment is an error, while its other operand's
/// override is the prefix. The memory operands of a string operation share
/// one address size.
fn instruction_segment(
    mnemonic: Mnemonic,
    operands: &[AsmOpnd],
    segs: &[(usize, u8)],
) -> Result<Option<u8>, String> {
    let Mnemonic::StringOp { opcode, .. } = mnemonic else {
        return match segs {
            [] => Ok(None),
            [(_, s), rest @ ..] if rest.iter().all(|(_, r)| r == s) => Ok(Some(*s)),
            _ => Err(String::from("inline asm: conflicting segment overrides")),
        };
    };
    let es_operand = match opcode & !1 {
        0xA4 | 0xAA | 0x6C => operands.len().checked_sub(1),
        0xA6 | 0xAE => Some(0),
        _ => None,
    };
    let mut seg = None;
    for &(at, byte) in segs {
        if Some(at) == es_operand {
            if byte != 0x26 {
                return Err(String::from(
                    "inline asm: a string operation's `rDI` operand is in the ES segment, \
                     which no prefix overrides",
                ));
            }
        } else if seg.replace(byte).is_some_and(|s| s != byte) {
            return Err(String::from("inline asm: conflicting segment overrides"));
        }
    }
    let sizes = operands.iter().filter_map(|o| match *o {
        AsmOpnd::Mem {
            base: AsmMemBase::Reg { size, .. },
            ..
        } => Some(size),
        _ => None,
    });
    let mut sizes = sizes.collect::<Vec<_>>();
    sizes.dedup();
    if sizes.len() > 1 {
        return Err(String::from(
            "inline asm: a string operation's operands differ in address size",
        ));
    }
    Ok(seg)
}

/// Address size of an instruction's memory operand in bytes: the width of the
/// base or index register it names, or the mode default when the operand names
/// no register or the register comes from a template operand (always 64-bit).
/// `encode_in` emits the `67` prefix when this differs from the mode default.
pub(crate) fn addr_size(insn: &AsmInsn, mode: super::table::Mode) -> u8 {
    let of = |b: AsmMemBase| match b {
        AsmMemBase::Reg { size, .. } => Some(size.bytes()),
        AsmMemBase::Ref(_) => None,
    };
    insn.operands
        .iter()
        .find_map(|o| match *o {
            AsmOpnd::Mem { base, index, .. } | AsmOpnd::SymMem { base, index, .. } => {
                of(base).or_else(|| index.and_then(of))
            }
            AsmOpnd::IndexMem { index, .. } => of(index),
            AsmOpnd::Vsib { base, .. } => of(base),
            _ => None,
        })
        .unwrap_or_else(|| mode.addrsize())
}

/// Encode one resolved instruction into `code` in 64-bit mode. Operands are in
/// AT&T order; `addr` is the address size in bytes the memory operand was
/// written at, from [`addr_size`]. Returns an error for an unsupported
/// mnemonic / operand form.
pub(crate) fn encode(
    code: &mut Vec<u8>,
    addr: u8,
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Result<(), String> {
    encode_in(
        code,
        super::table::Mode::Bits64,
        addr,
        mnemonic,
        suffix,
        ops,
    )
}

/// A literal absolute address as `mnemonic` addresses it in `mode`. Long mode
/// takes the 64-bit moffs operand for `movabs` and for an address a
/// sign-extended disp32 cannot hold, as GNU as selects; elsewhere the address
/// is a ModRM displacement, outside long mode the address truncated to 32 bits.
pub(crate) fn abs_operand(
    mode: super::table::Mode,
    mnemonic: Mnemonic,
    disp: i64,
    size: AsmRegSize,
) -> Result<Concrete, String> {
    if mode == super::table::Mode::Bits64 {
        return Ok(match i32::try_from(disp) {
            Ok(disp) if mnemonic != Mnemonic::Table("movabs") => Concrete::AbsMem { disp, size },
            _ => Concrete::Moffs { addr: disp, size },
        });
    }
    let field = u32::try_from(disp).or_else(|_| i32::try_from(disp).map(|v| v as u32));
    match field {
        Ok(v) => Ok(Concrete::AbsMem {
            disp: v as i32,
            size,
        }),
        Err(_) => Err(format!(
            "inline asm: absolute address {disp:#x} is wider than 32 bits"
        )),
    }
}

/// `mov` between the accumulator and an absolute address: the `A0`..`A3`
/// moffs forms. Outside long mode they are one byte shorter than the ModRM
/// forms and are taken for a plain `mov`; in long mode the address is 64 bits
/// and [`abs_operand`] has already chosen them. Returns whether the
/// instruction was encoded.
fn mov_moffs(
    code: &mut Vec<u8>,
    mode: super::table::Mode,
    addr: u8,
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> bool {
    let long = mode == super::table::Mode::Bits64;
    if !matches!(mnemonic, Mnemonic::Mov | Mnemonic::Table("movabs")) {
        return false;
    }
    let acc = |c: &Concrete| match *c {
        Concrete::Reg { reg: 0, size } => Some(size),
        _ => None,
    };
    let abs = |c: &Concrete| match *c {
        Concrete::AbsMem { disp, size } if !long => Some((i64::from(disp as u32), size)),
        Concrete::Moffs { addr, size } if long => Some((addr, size)),
        _ => None,
    };
    let (store, (disp, msize), rsize) = match ops {
        [src, dst] => match (acc(src), abs(dst), abs(src), acc(dst)) {
            (Some(r), Some(m), ..) => (true, m, r),
            (_, _, Some(m), Some(r)) => (false, m, r),
            _ => return false,
        },
        _ => return false,
    };
    // The accumulator and the memory operand must agree on the width; a
    // quadword needs REX.W, which only long mode has.
    if msize != rsize || suffix.is_some_and(|s| s != rsize) || (rsize == AsmRegSize::Quad && !long)
    {
        return false;
    }
    let byte = rsize == AsmRegSize::Byte;
    if !byte && (rsize == AsmRegSize::Word) != (mode == super::table::Mode::Bits16) {
        code.push(0x66);
    }
    if addr != mode.addrsize() {
        code.push(0x67);
    }
    if rsize == AsmRegSize::Quad {
        code.push(0x48);
    }
    code.push(match (byte, store) {
        (true, false) => 0xA0,
        (false, false) => 0xA1,
        (true, true) => 0xA2,
        (false, true) => 0xA3,
    });
    code.extend_from_slice(&disp.to_le_bytes()[..addr as usize]);
    true
}

/// Encode one resolved instruction in `mode`. `addr` is the address size in
/// bytes the instruction's memory operand was written at.
pub(crate) fn encode_in(
    code: &mut Vec<u8>,
    mode: super::table::Mode,
    addr: u8,
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Result<(), String> {
    if mov_moffs(code, mode, addr, mnemonic, suffix, ops) {
        return Ok(());
    }
    if ops.iter().any(|o| matches!(o, Concrete::Moffs { .. })) {
        return Err(String::from(
            "inline asm: a 64-bit absolute address is an operand only of `mov` and `movabs` \
             with the accumulator",
        ));
    }
    // An AT&T extending move: the spelled source width lands on the r/m
    // operand (AT&T first), then the catalog encodes the Intel form.
    if let Mnemonic::ExtMov { name, src } = mnemonic {
        let mut ops = ops.to_vec();
        if let Some(o) = ops.first_mut() {
            match o {
                Concrete::Reg { size, .. }
                | Concrete::Mem { size, .. }
                | Concrete::AbsMem { size, .. }
                | Concrete::IndexMem { size, .. }
                | Concrete::RipRel { size, .. } => *size = src,
                Concrete::HighReg(_)
                | Concrete::Imm(_)
                | Concrete::Moffs { .. }
                | Concrete::Vsib { .. } => {}
            }
        }
        return encode_in(code, mode, addr, Mnemonic::Table(name), suffix, &ops);
    }
    // AT&T `crc32<w> src, acc`: the suffix is the source's width, which the
    // catalog reads off the r/m operand; a register source names its own.
    if let Mnemonic::Crc32 = mnemonic {
        let mut ops = ops.to_vec();
        if let (Some(s), Some(src)) = (suffix, ops.first_mut()) {
            match src {
                Concrete::Reg { size, .. } if *size != s => {
                    return Err(String::from(
                        "inline asm: `crc32` size suffix disagrees with its source register",
                    ));
                }
                Concrete::Mem { size, .. }
                | Concrete::AbsMem { size, .. }
                | Concrete::IndexMem { size, .. }
                | Concrete::RipRel { size, .. } => *size = s,
                _ => {}
            }
        }
        return encode_in(code, mode, addr, Mnemonic::Table("crc32"), None, &ops);
    }
    // Mnemonics the table encoder covers route through it; the operands are
    // resolved to Intel order first.
    if let Some((name, width, tops)) = to_table(mnemonic, suffix, ops) {
        // The inline-asm path holds the mnemonic as text (a parsed token); map
        // it to the catalog enum at this one boundary.
        let mnem = super::table::Mnem::from_name(name)
            .ok_or_else(|| format!("inline asm: unknown catalog mnemonic `{name}`"))?;
        code.extend_from_slice(&super::table::encode_in(mode, addr, mnem, width, &tops)?);
        return Ok(());
    }
    let at = code.len();
    encode_bespoke(code, mode, addr, mnemonic, suffix, ops)?;
    // Outside long mode a REX byte is an `inc` / `dec` opcode, not a prefix, so
    // a bespoke form that emitted one has no encoding in this mode. Skipping
    // the legacy prefixes locates the byte the decoder would read as REX.
    if mode != super::table::Mode::Bits64 {
        let opcode = code[at..]
            .iter()
            .find(|b| {
                !matches!(
                    b,
                    0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3 | 0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65
                )
            })
            .copied();
        if opcode.is_some_and(|b| (0x40..0x50).contains(&b)) {
            code.truncate(at);
            return Err(String::from(
                "inline asm: this form needs a REX prefix, which 16- and 32-bit modes have not",
            ));
        }
    }
    Ok(())
}

/// Encode x87 `op` at `width` on `ops`, in AT&T order.
pub(crate) fn encode_x87(
    code: &mut Vec<u8>,
    mode: super::table::Mode,
    addr: u8,
    op: &super::x87::X87,
    width: Option<u8>,
    ops: &[Concrete],
) -> Result<(), String> {
    use super::x87::{Encoding, Operand};
    let mut operands = Vec::with_capacity(ops.len());
    for o in ops {
        operands.push(match *o {
            Concrete::Reg { reg, .. } if (ST_BASE..ST_BASE + 8).contains(&reg) => {
                Operand::St(reg - ST_BASE)
            }
            Concrete::Reg {
                reg: 0,
                size: AsmRegSize::Word,
            } => Operand::Ax,
            _ if MemRm::of(o).is_some() => Operand::Memory,
            _ => {
                return Err(format!(
                    "inline asm: `{}` does not take these operands",
                    op.name
                ));
            }
        });
    }
    match super::x87::encode(op, width, &operands)? {
        Encoding::Bytes(bytes) => code.extend_from_slice(&bytes),
        Encoding::Memory(opcode, reg) => {
            let mr = ops.iter().find_map(MemRm::of).expect("a memory operand");
            // A `wait` ahead of the opcode is an instruction of its
            // own; REX belongs to the opcode.
            let (wait, opcode) = opcode.split_at(opcode.len() - 1);
            code.extend_from_slice(wait);
            if mr.rex_x() || mr.rex_b() {
                code.push(rex(false, false, mr.rex_x(), mr.rex_b()));
            }
            code.push(opcode[0]);
            mr.emit(code, mode, addr, reg)?;
        }
    }
    Ok(())
}

/// The forms the catalog does not carry: the double-precision shifts, the
/// port I/O and privileged prefix forms, the MMX and control / debug / segment
/// register moves, and the interrupt / stack ops.
fn encode_bespoke(
    code: &mut Vec<u8>,
    mode: super::table::Mode,
    addr: u8,
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Result<(), String> {
    // Address-size prefix: `67` selects the non-default address size, ahead
    // of any operand-size prefix an arm emits. A form with no memory operand
    // addresses nothing and takes none. Long mode addresses at 64 or 32 bits,
    // the other modes at 32 or 16.
    let ok_addr: [u8; 2] = if mode == super::table::Mode::Bits64 {
        [8, 4]
    } else {
        [4, 2]
    };
    let addresses = ops.iter().any(|o| {
        matches!(
            o,
            Concrete::Mem { .. } | Concrete::AbsMem { .. } | Concrete::IndexMem { .. }
        )
    });
    if addresses && !ok_addr.contains(&addr) {
        return Err(format!(
            "inline asm: address size {addr} is not encodable in this mode"
        ));
    }
    if addresses && addr != mode.addrsize() {
        code.push(0x67);
    }
    match mnemonic {
        // Raw bytes carry their payload on the `AsmInsn`, not in `ops`; the
        // caller emits them directly and never routes them here.
        Mnemonic::RawBytes => Err(String::from(
            "inline asm: raw bytes not routed through encode",
        )),
        Mnemonic::Prefix(b) => {
            // The instruction it applies to is the next entry, so the prefix
            // byte precedes any operand-size prefix that instruction emits.
            code.push(b);
            Ok(())
        }
        // `encode_in` routes it to the catalog.
        Mnemonic::Crc32 => Err(String::from(
            "inline asm: `crc32` not routed through the catalog",
        )),
        Mnemonic::X87 { op, width } => encode_x87(code, mode, addr, op, width, ops),
        Mnemonic::StringOp { opcode, opw, quad } => {
            // The size letter fixes the operand width; unsuffixed, the
            // accumulator operand does, else `l`.
            let (opcode, opw) = match opw {
                0 => {
                    // `ins` / `outs` name the port `(%dx)`, which is no width.
                    let port = matches!(opcode, 0x6C | 0x6E);
                    let w = (ops.iter())
                        .find_map(|o| match *o {
                            Concrete::Reg { reg, size } if reg < 16 && !port => Some(size.bytes()),
                            _ => None,
                        })
                        .unwrap_or(4);
                    if w == 8 && !quad {
                        return Err(String::from(
                            "inline asm: this string operation has no 64-bit form",
                        ));
                    }
                    (if w == 1 { opcode } else { opcode + 1 }, w)
                }
                w => (opcode, w),
            };
            // The prefix selects the width when it is not the mode default.
            if opw == 2 || opw == 4 {
                if opw != mode.opsize() {
                    code.push(0x66);
                }
            } else if opw == 8 {
                code.push(rex(true, false, false, false));
            }
            code.push(opcode);
            Ok(())
        }
        Mnemonic::FarBranch { ext, far, opw } => {
            let w = opw.unwrap_or(mode.opsize());
            // `$seg, $off`: AT&T writes the selector first, the encoding puts
            // the offset first. The direct form is invalid in 64-bit mode.
            if let [Concrete::Imm(seg), Concrete::Imm(off)] = *ops {
                if mode == super::table::Mode::Bits64 {
                    return Err(String::from(
                        "inline asm: the direct far branch has no 64-bit-mode encoding",
                    ));
                }
                if w != 2 && w != 4 {
                    return Err(String::from(
                        "inline asm: a direct far branch takes a 16- or 32-bit offset",
                    ));
                }
                // The offset must fit the field either signed or unsigned; the
                // selector is truncated.
                let bits = u32::from(w) * 8;
                if off >> bits != 0 && off >> bits != -1 {
                    return Err(format!(
                        "inline asm: far branch offset `{off}` does not fit {bits} bits"
                    ));
                }
                if w != mode.opsize() {
                    code.push(0x66);
                }
                code.push(far);
                code.extend_from_slice(&(off as u64).to_le_bytes()[..w as usize]);
                code.extend_from_slice(&(seg as u16).to_le_bytes());
                return Ok(());
            }
            let Some(mr) = ops.first().and_then(MemRm::of) else {
                return Err(String::from(
                    "inline asm: a far branch takes a memory operand or `$seg, $off`",
                ));
            };
            if (w == 2 || w == 4) && w != mode.opsize() {
                code.push(0x66);
            }
            let rex_w = w == 8;
            if rex_w || mr.rex_x() || mr.rex_b() {
                code.push(rex(rex_w, false, mr.rex_x(), mr.rex_b()));
            }
            code.push(0xFF);
            mr.emit(code, mode, addr, ext)?;
            Ok(())
        }
        Mnemonic::AddrReg { pp, opcode, ext } => {
            let [op] = ops else {
                return Err(String::from(
                    "inline asm: this instruction takes one register operand",
                ));
            };
            let (reg, size) = as_reg(*op)?;
            // Long mode addresses at 64 or 32 bits, the other modes at 32 or
            // 16; the 0x67 prefix precedes the mandatory one.
            let width = size.bytes();
            let other = if mode == super::table::Mode::Bits32 {
                2
            } else {
                4
            };
            if reg >= MMX_BASE || (width != mode.addrsize() && width != other) {
                return Err(format!(
                    "inline asm: {}-bit addressing is unavailable for this instruction",
                    u32::from(width) * 8
                ));
            }
            if width != mode.addrsize() {
                code.push(0x67);
            }
            code.push(pp);
            if reg >= 8 {
                code.push(rex(false, false, false, true));
            }
            code.extend_from_slice(opcode);
            code.push(modrm_reg(ext, reg));
            Ok(())
        }
        Mnemonic::SizedNullary { opcode, opw, stack } => {
            let dflt = if stack {
                mode.stack_opsize()
            } else {
                mode.opsize()
            };
            // Long mode has no `pusha` / `popa` and no 32-bit flag push or
            // pop (Intel SDM PUSHA, PUSHF, POPF).
            if mode == super::table::Mode::Bits64
                && (matches!(opcode, 0x60 | 0x61) || stack && opw == Some(4))
            {
                return Err(String::from(
                    "inline asm: this form has no encoding in 64-bit mode",
                ));
            }
            // `lret $imm` is the far return's CA iw form; the other members
            // take no operands.
            let imm = match (opcode, ops) {
                (_, []) => None,
                (0xCB, [Concrete::Imm(v)]) => Some(*v),
                (0xCB, _) => {
                    return Err(String::from(
                        "inline asm: `lret` takes an immediate or no operand",
                    ));
                }
                _ => {
                    return Err(String::from("inline asm: this mnemonic takes no operands"));
                }
            };
            match opw.unwrap_or(dflt) {
                w if w == dflt => {}
                8 => code.push(rex(true, false, false, false)),
                _ => code.push(0x66),
            }
            match imm {
                None => code.push(opcode),
                Some(v) => {
                    if !(-0x8000..=0xffff).contains(&v) {
                        return Err(format!(
                            "inline asm: far return immediate `{v}` does not fit 16 bits"
                        ));
                    }
                    code.push(0xCA);
                    code.extend_from_slice(&(v as u16).to_le_bytes());
                }
            }
            Ok(())
        }
        Mnemonic::Avx512 { name, decor, width } => {
            let intel: Vec<Concrete> = ops.iter().rev().copied().collect();
            let width = width.or(suffix.map(|s| s.bytes()));
            super::simd::encode_evex(code, mode, name, &intel, decor, width)
        }
        // AT&T lists the operands in the reverse of the catalog's Intel order.
        Mnemonic::Simd(m) => {
            let intel: Vec<Concrete> = ops.iter().rev().copied().collect();
            super::simd::encode(code, mode, addr, m, &intel, suffix.map(|s| s.bytes()))
        }
        Mnemonic::In | Mnemonic::Out => {
            // AT&T `in port, acc` / `out acc, port`. `(%dx)` is the `%dx` port,
            // and the suffix gives the accumulator when it is not written; the
            // catalog refuses any other register.
            use super::table::Opnd;
            let is_in = matches!(mnemonic, Mnemonic::In);
            let (port, acc) = match ops {
                [port] => (Some(port), None),
                [port, acc] if is_in => (Some(port), Some(acc)),
                [acc, port] => (Some(port), Some(acc)),
                _ => (None, None),
            };
            let port = match port {
                Some(&Concrete::Mem {
                    base: 2,
                    index: None,
                    disp: 0,
                    ..
                }) => Opnd::Reg { num: 2, width: 2 },
                // The immediate port is a byte (Intel SDM, IN / OUT `imm8`).
                Some(&Concrete::Imm(v)) if !(0..=0xFF).contains(&v) => {
                    return Err(format!("inline asm: I/O port {v:#x} is not a byte"));
                }
                Some(p) => table_opnd(p)
                    .ok_or_else(|| String::from("inline asm: the port is not a byte or %dx"))?,
                None => return Err(String::from("inline asm: port I/O needs a port")),
            };
            let acc = match (acc, suffix) {
                (Some(&Concrete::Reg { size, .. }), Some(s)) if size != s => {
                    return Err(String::from(
                        "inline asm: the size suffix disagrees with the accumulator",
                    ));
                }
                (Some(a), _) => table_opnd(a)
                    .ok_or_else(|| String::from("inline asm: port I/O needs an accumulator"))?,
                (None, Some(s)) => Opnd::Reg {
                    num: 0,
                    width: s.bytes(),
                },
                (None, None) => {
                    return Err(String::from(
                        "inline asm: port I/O needs an accumulator or a suffix",
                    ));
                }
            };
            let (m, tops) = if is_in {
                (super::table::Mnem::In, [acc, port])
            } else {
                (super::table::Mnem::Out, [port, acc])
            };
            let width = suffix.map(|s| s.bytes());
            code.extend_from_slice(&super::table::encode_in(mode, addr, m, width, &tops)?);
            Ok(())
        }
        // Only control / debug / segment register moves reach here; the general
        // register / memory / immediate moves route through the table encoder.
        //   read  cr/dr -> gpr, seg -> r/m16 : 0F 20 / 0F 21 / 8C
        //   write gpr -> cr/dr, r/m16 -> seg : 0F 22 / 0F 23 / 8E
        Mnemonic::Mov => {
            let [src, dst] = two(ops)?;
            // `movq` with an xmm or MMX operand is the catalog's quadword move.
            let vector = |c: &Concrete| {
                matches!(*c, Concrete::Reg { reg, .. }
                    if (MMX_BASE..MMX_BASE + 8).contains(&reg) || (XMM_BASE..XMM_BASE + 16).contains(&reg))
            };
            if vector(&src) || vector(&dst) {
                let movq = super::simd::SMnem::Movq;
                return super::simd::encode(code, mode, addr, movq, &[dst, src], None);
            }
            {
                let class = |c: &Concrete| -> Option<(u8, u8)> {
                    let Concrete::Reg { reg, .. } = c else {
                        return None;
                    };
                    if (CR_BASE..CR_BASE + 16).contains(reg) {
                        Some((reg - CR_BASE, b'c'))
                    } else if (DR_BASE..DR_BASE + 8).contains(reg) {
                        Some((reg - DR_BASE, b'd'))
                    } else if (SEG_BASE..SEG_BASE + 6).contains(reg) {
                        Some((reg - SEG_BASE, b's'))
                    } else {
                        None
                    }
                };
                let special = match (class(&src), class(&dst)) {
                    (Some(s), None) => Some((s.0, s.1, true)),
                    (None, Some(d)) => Some((d.0, d.1, false)),
                    (Some(_), Some(_)) => {
                        return Err(String::from(
                            "inline asm: mov between two special registers",
                        ));
                    }
                    (None, None) => None,
                };
                if let Some((spec_idx, kind, spec_is_src)) = special {
                    let other = if spec_is_src { dst } else { src };
                    special_move_operand(kind, mode, &other, suffix)?;
                    if kind == b's' {
                        // The segment moves take a memory r/m, whose width the
                        // opcode fixes at 16 bits: no operand-size prefix, and
                        // a REX only where the address registers need one.
                        if let Some(mr) = MemRm::of(&other) {
                            if mr.rex_x() || mr.rex_b() {
                                code.push(rex(false, false, mr.rex_x(), mr.rex_b()));
                            }
                            code.push(if spec_is_src { 0x8C } else { 0x8E });
                            mr.emit(code, mode, addr, spec_idx)?;
                            return Ok(());
                        }
                    }
                    let (gp, gp_size) = as_reg(other)?;
                    if gp >= MMX_BASE {
                        return Err(String::from(
                            "inline asm: mov special-register GPR expected",
                        ));
                    }
                    if kind == b's' {
                        // 8C stores a selector to r/m, 8E loads one. A 64-bit
                        // register operand takes the SDM's `REX.W + 8C /r` /
                        // `REX.W + 8E /r` row; the 16-bit one takes the
                        // operand-size prefix, which only 8C reads.
                        let wide = matches!(gp_size, AsmRegSize::Quad);
                        if spec_is_src && !wide && gp_size.bytes() != mode.opsize() {
                            code.push(0x66);
                        }
                        if wide || gp >= 8 {
                            code.push(rex(wide, false, false, gp >= 8));
                        }
                        code.push(if spec_is_src { 0x8C } else { 0x8E });
                    } else {
                        // Control / debug moves are inherently 64-bit; REX.W is
                        // unused. REX.R extends the special register (cr8+),
                        // REX.B the GPR.
                        let base: u8 = if kind == b'c' { 0x20 } else { 0x21 };
                        if spec_idx >= 8 || gp >= 8 {
                            code.push(rex(false, spec_idx >= 8, false, gp >= 8));
                        }
                        code.push(0x0F);
                        code.push(if spec_is_src { base } else { base + 2 });
                    }
                    code.push(modrm_reg(spec_idx, gp));
                    return Ok(());
                }
            }
            Err(String::from("inline asm: unsupported mov operands"))
        }
        // The delegated general-purpose / system mnemonics are handled by the
        // table encoder above; reaching here means the catalog has no form
        // matching these operands. A push / pop of a segment register is the
        // one such form with a fixed encoding, so try it before reporting the
        // mnemonic as written.
        Mnemonic::Table(name) => {
            segment_stack_op(code, name, suffix, ops, mode).unwrap_or_else(|| {
                Err(format!(
                    "inline asm: `{name}` has no x86-64 encoding for these operands"
                ))
            })
        }
        _ => Err(format!(
            "inline asm: unsupported instruction `{mnemonic:?}`"
        )),
    }
}

/// The operand a `mov` pairs with a segment, control or debug register. `8C`
/// stores a selector into `r16/r32/r64/m16` and `8E` reads one from `r/m16`,
/// or `r/m64` on the REX.W row; `0F 20`-`0F 23` take one register width per
/// mode -- `r64` in 64-bit mode, `r32` in the other two -- and no memory.
/// Neither family has a byte row. An AT&T size suffix names the operand as
/// written: a register's own width, or the segment rows' 16-bit memory form.
/// Any other operand class is left to the caller's own diagnostics.
fn special_move_operand(
    kind: u8,
    mode: super::table::Mode,
    other: &Concrete,
    suffix: Option<AsmRegSize>,
) -> Result<(), String> {
    let mem = MemRm::of(other).is_some();
    let spelled = match *other {
        Concrete::Reg { reg, size } if reg < MMX_BASE => size,
        _ if mem => AsmRegSize::Word,
        _ => return Ok(()),
    };
    let rows: &[AsmRegSize] = match (kind, mem) {
        (b's', false) => &[AsmRegSize::Word, AsmRegSize::Long, AsmRegSize::Quad],
        (b's', true) => &[AsmRegSize::Word],
        (_, true) => &[],
        (_, false) if mode == super::table::Mode::Bits64 => &[AsmRegSize::Quad],
        (_, false) => &[AsmRegSize::Long],
    };
    if !rows.contains(&spelled) {
        return Err(match (kind, rows.first()) {
            (b's', _) => {
                String::from("inline asm: a segment-register `mov` takes no byte register")
            }
            (_, None) => {
                String::from("inline asm: a control / debug register `mov` takes no memory operand")
            }
            (_, Some(row)) => format!(
                "inline asm: a control / debug register `mov` takes a {}-bit register in this mode",
                u32::from(row.bytes()) * 8
            ),
        });
    }
    if suffix.is_some_and(|s| s != spelled) {
        return Err(String::from(
            "inline asm: `mov` size suffix disagrees with the special-register move's other operand",
        ));
    }
    Ok(())
}

/// Push / pop of a segment register (`pushw %fs`, `popw %ds`), the one stack
/// form the table's general-register / memory / immediate push / pop do not
/// carry. Only FS/GS have a 64-bit-mode encoding: 0F A0 / A1 (FS) and 0F A8 /
/// A9 (GS); the ES/CS/SS/DS one-byte forms are invalid in 64-bit mode, so the
/// assembler rejects them and this does too. A `w` mnemonic or size suffix
/// adds the 0x66 operand-size prefix. Returns `None` when the mnemonic is not
/// push / pop or the operand is not an FS/GS register, leaving the caller to
/// report the mnemonic unencodable.
fn segment_stack_op(
    code: &mut Vec<u8>,
    name: &str,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
    mode: super::table::Mode,
) -> Option<Result<(), String>> {
    let is_pop = match name {
        "push" | "pushw" | "pushl" | "pushq" => false,
        "pop" | "popw" | "popl" | "popq" => true,
        _ => return None,
    };
    let [Concrete::Reg { reg, .. }] = ops else {
        return None;
    };
    let sreg = reg.checked_sub(SEG_BASE).filter(|&s| s < 6)?;
    // A size letter or suffix names the stack operand size; without one it is
    // the mode default. Only the non-default width takes the `66` prefix.
    let opw = match name.as_bytes().last() {
        Some(b'w') => Some(2),
        Some(b'l') => Some(4),
        Some(b'q') => Some(8),
        _ => suffix.map(|s| s.bytes()),
    };
    let dflt = match mode {
        super::table::Mode::Bits16 => 2,
        super::table::Mode::Bits32 => 4,
        super::table::Mode::Bits64 => 8,
    };
    if opw.is_some_and(|w| w != dflt) {
        code.push(0x66);
    }
    // FS is Sreg 4, GS is Sreg 5, on the 0F map; es / cs / ss / ds are legacy
    // one-byte opcodes that long mode does not decode.
    if sreg >= 4 {
        code.extend_from_slice(&[0x0F, 0xA0 + (sreg - 4) * 8 + u8::from(is_pop)]);
    } else if mode == super::table::Mode::Bits64 {
        return None;
    } else if sreg == 1 && is_pop {
        // `pop %cs` has no encoding.
        return None;
    } else {
        code.push(0x06 + sreg * 8 + u8::from(is_pop));
    }
    Some(Ok(()))
}

fn as_reg(op: Concrete) -> Result<(u8, AsmRegSize), String> {
    match op {
        Concrete::Reg { reg, size } => Ok((reg, size)),
        // A high-byte register reaches only the catalog path; the bespoke
        // arms encode forms that cannot name one.
        Concrete::HighReg(_) => Err(String::from(
            "inline asm: high-byte register is not an operand of this instruction",
        )),
        Concrete::Mem { .. }
        | Concrete::AbsMem { .. }
        | Concrete::Moffs { .. }
        | Concrete::Vsib { .. }
        | Concrete::RipRel { .. }
        | Concrete::IndexMem { .. } => Err(String::from("inline asm: unexpected memory operand")),
        Concrete::Imm(_) => Err(String::from("inline asm: register operand expected")),
    }
}

fn two(ops: &[Concrete]) -> Result<[Concrete; 2], String> {
    if ops.len() != 2 {
        return Err(String::from("inline asm: instruction needs two operands"));
    }
    Ok([ops[0], ops[1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(m: Mnemonic, suffix: Option<AsmRegSize>, ops: &[Concrete]) -> Vec<u8> {
        let mut c = Vec::new();
        encode(&mut c, 8, m, suffix, ops).unwrap();
        c
    }

    fn raw(tmpl: &[u8]) -> Vec<u8> {
        // Concatenate the bytes of every piece; `;`-separated hex bytes parse
        // as one raw-byte piece each.
        let mut out = Vec::new();
        for i in parse_template(tmpl).unwrap() {
            assert_eq!(i.mnemonic, Mnemonic::RawBytes);
            out.extend_from_slice(&i.bytes);
        }
        out
    }

    /// Parse a template of explicit-operand instructions (no `%N` refs),
    /// resolve them the way the emitter does (memory width from the suffix,
    /// else a GP register operand, else the default width of an unsized
    /// operand), and encode. For templates whose expected bytes are byte-verified against
    /// clang.
    pub(super) fn asm_bytes(tmpl: &[u8]) -> Vec<u8> {
        mode_asm_bytes(super::super::table::Mode::Bits64, tmpl).unwrap()
    }

    /// As [`asm_bytes`], encoded in `mode`, returning the encode error.
    pub(super) fn mode_asm_bytes(
        mode: super::super::table::Mode,
        tmpl: &[u8],
    ) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        for insn in parse_template(tmpl).unwrap() {
            let mem_size = insn.suffix.or_else(|| {
                insn.operands.iter().find_map(|o| match *o {
                    AsmOpnd::HighReg(_) => Some(AsmRegSize::Byte),
                    AsmOpnd::Reg { reg, size } if reg < 16 => Some(size),
                    _ => None,
                })
            });
            let default_size = table_name(insn.mnemonic)
                .and_then(|name| super::super::table::unsized_memory_width(name, mode))
                .map_or(
                    AsmRegSize::from_width(mode.stack_opsize()),
                    AsmRegSize::from_width,
                );
            let reg_of = |b: AsmMemBase| match b {
                AsmMemBase::Reg { num, .. } => num,
                AsmMemBase::Ref(_) => panic!("explicit-register template expected"),
            };
            let ops: Vec<Concrete> = insn
                .operands
                .iter()
                .map(|o| match *o {
                    AsmOpnd::Reg { reg, size } => Ok(Concrete::Reg { reg, size }),
                    AsmOpnd::Imm(v) => Ok(Concrete::Imm(v)),
                    AsmOpnd::Mem {
                        base,
                        index,
                        scale,
                        disp,
                    } => Ok(Concrete::Mem {
                        base: reg_of(base),
                        index: index.map(reg_of),
                        scale,
                        disp,
                        size: mem_size.unwrap_or(default_size),
                    }),
                    AsmOpnd::AbsMem { disp, .. } => {
                        abs_operand(mode, insn.mnemonic, disp, mem_size.unwrap_or(default_size))
                    }
                    other => panic!("unexpected operand {other:?}"),
                })
                .collect::<Result<_, _>>()?;
            let at = out.len();
            if let Some(seg) = insn.seg {
                out.push(seg);
            }
            encode_in(
                &mut out,
                mode,
                addr_size(&insn, mode),
                insn.mnemonic,
                insn.suffix,
                &ops,
            )?;
            if let Some(rex) = insn.rex {
                splice_rex(&mut out, at, rex).unwrap();
            }
        }
        Ok(out)
    }

    /// One operandless template encoded in `mode`, for the forms whose width
    /// the mnemonic spells and the mode's default decides.
    fn nullary_bytes(mode: super::super::table::Mode, tmpl: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for insn in parse_template(tmpl).unwrap() {
            let ops: Vec<Concrete> = insn
                .operands
                .iter()
                .map(|o| match *o {
                    AsmOpnd::Reg { reg, size } => Concrete::Reg { reg, size },
                    other => panic!("unexpected operand {other:?}"),
                })
                .collect();
            encode_in(
                &mut out,
                mode,
                mode.addrsize(),
                insn.mnemonic,
                insn.suffix,
                &ops,
            )
            .unwrap();
        }
        out
    }

    /// The forms whose operand size the mnemonic spells and the mode's default
    /// decides: the flag and general-register stack pushes, the interrupt and
    /// far returns, and the segment-register pushes.
    #[test]
    fn mode_dependent_nullary_forms_assemble() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        #[rustfmt::skip]
        let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
            (Bits16, b"pushf",       &[0x9C]),
            (Bits16, b"pushfw",      &[0x9C]),
            (Bits16, b"pushfl",      &[0x66, 0x9C]),
            (Bits16, b"popf",        &[0x9D]),
            (Bits16, b"popfl",       &[0x66, 0x9D]),
            (Bits16, b"pusha",       &[0x60]),
            (Bits16, b"pushal",      &[0x66, 0x60]),
            (Bits16, b"popal",       &[0x66, 0x61]),
            (Bits16, b"iret",        &[0xCF]),
            (Bits16, b"iretw",       &[0xCF]),
            (Bits16, b"iretl",       &[0x66, 0xCF]),
            (Bits16, b"lret",        &[0xCB]),
            (Bits16, b"lretl",       &[0x66, 0xCB]),
            (Bits16, b"pushw %%ds",  &[0x1E]),
            (Bits16, b"popw %%ds",   &[0x1F]),
            (Bits16, b"popw %%es",   &[0x07]),
            (Bits16, b"pushw %%fs",  &[0x0F, 0xA0]),
            (Bits32, b"pushf",       &[0x9C]),
            (Bits32, b"pushfl",      &[0x9C]),
            (Bits32, b"pushfw",      &[0x66, 0x9C]),
            (Bits32, b"pushal",      &[0x60]),
            (Bits32, b"iret",        &[0xCF]),
            (Bits32, b"iretw",       &[0x66, 0xCF]),
            (Bits32, b"lret",        &[0xCB]),
            (Bits32, b"lretw",       &[0x66, 0xCB]),
            (Bits64, b"pushf",       &[0x9C]),
            (Bits64, b"pushfq",      &[0x9C]),
            (Bits64, b"pushfw",      &[0x66, 0x9C]),
            (Bits64, b"iret",        &[0xCF]),
            (Bits64, b"iretq",       &[0x48, 0xCF]),
            (Bits64, b"iretw",       &[0x66, 0xCF]),
            (Bits64, b"lretq",       &[0x48, 0xCB]),
            (Bits64, b"pushw %%fs",  &[0x66, 0x0F, 0xA0]),
            (Bits64, b"pushq %%fs",  &[0x0F, 0xA0]),
            (Bits32, b"pushw %%fs",  &[0x66, 0x0F, 0xA0]),
            (Bits32, b"pushl %%fs",  &[0x0F, 0xA0]),
            (Bits32, b"pushw %%ds",  &[0x66, 0x1E]),
            (Bits32, b"pushl %%ds",  &[0x1E]),
        ];
        for (mode, tmpl, want) in cases {
            let got = nullary_bytes(*mode, tmpl);
            assert_eq!(
                got.as_slice(),
                *want,
                "{mode:?} {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
        // `push %ds` has no long-mode encoding, and `pop %cs` none at all.
        let ds = [Concrete::Reg {
            reg: SEG_BASE + 3,
            size: AsmRegSize::Word,
        }];
        let cs = [Concrete::Reg {
            reg: SEG_BASE + 1,
            size: AsmRegSize::Word,
        }];
        let mut out = Vec::new();
        assert!(
            encode_in(
                &mut out,
                super::super::table::Mode::Bits64,
                8,
                Mnemonic::Table("push"),
                Some(AsmRegSize::Word),
                &ds
            )
            .is_err()
        );
        assert!(
            encode_in(
                &mut out,
                super::super::table::Mode::Bits16,
                2,
                Mnemonic::Table("pop"),
                Some(AsmRegSize::Word),
                &cs
            )
            .is_err()
        );
    }

    /// The stack-adjusting returns (`ret $imm` C2 iw, `lret` / `retf` `$imm`
    /// CA iw) and the bespoke single-memory-operand forms over an absolute
    /// address.
    /// `xlat` reads the byte at rBX + AL (SDM, XLAT). Its operand, when
    /// written, is that table: the base register's width is the address
    /// size and its segment the override, as for a string primitive.
    #[test]
    fn xlat_takes_its_table_as_an_operand() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
            (Bits64, b"xlat", &[0xD7]),
            (Bits64, b"xlatb", &[0xD7]),
            (Bits64, b"xlat (%%rbx)", &[0xD7]),
            (Bits64, b"xlatb (%%ebx)", &[0x67, 0xD7]),
            (Bits64, b"xlat %%ds:(%%rbx)", &[0x3E, 0xD7]),
            (Bits64, b"xlat %%es:(%%rbx)", &[0x26, 0xD7]),
            (Bits32, b"xlat (%%ebx)", &[0xD7]),
            (Bits32, b"xlat (%%bx)", &[0x67, 0xD7]),
            (Bits16, b"xlat (%%bx)", &[0xD7]),
            (Bits16, b"xlat %%cs:(%%ebx)", &[0x2E, 0x67, 0xD7]),
        ];
        for (mode, tmpl, want) in cases {
            let got = mode_asm_bytes(*mode, tmpl).unwrap();
            let text = core::str::from_utf8(tmpl).unwrap();
            assert_eq!(got.as_slice(), *want, "{mode:?} {text}");
        }
    }

    #[test]
    fn ret_imm_and_absolute_memory_forms_assemble() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        #[rustfmt::skip]
        let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
            (Bits64, b"ret $8",            &[0xC2, 0x08, 0x00]),
            (Bits64, b"retw $8",           &[0x66, 0xC2, 0x08, 0x00]),
            (Bits64, b"retq $8",           &[0xC2, 0x08, 0x00]),
            (Bits64, b"ret $-2",           &[0xC2, 0xFE, 0xFF]),
            (Bits64, b"ret $65535",        &[0xC2, 0xFF, 0xFF]),
            (Bits64, b"lret $8",           &[0xCA, 0x08, 0x00]),
            (Bits64, b"lretw $8",          &[0x66, 0xCA, 0x08, 0x00]),
            (Bits64, b"lretl $8",          &[0xCA, 0x08, 0x00]),
            (Bits64, b"lretq $8",          &[0x48, 0xCA, 0x08, 0x00]),
            (Bits64, b"retf $8",           &[0xCA, 0x08, 0x00]),
            (Bits16, b"ret $2",            &[0xC2, 0x02, 0x00]),
            (Bits16, b"retl $2",           &[0x66, 0xC2, 0x02, 0x00]),
            (Bits16, b"lret $2",           &[0xCA, 0x02, 0x00]),
            (Bits16, b"lretw $2",          &[0xCA, 0x02, 0x00]),
            (Bits16, b"lretl $2",          &[0x66, 0xCA, 0x02, 0x00]),
            (Bits32, b"ret $2",            &[0xC2, 0x02, 0x00]),
            (Bits32, b"retw $2",           &[0x66, 0xC2, 0x02, 0x00]),
            (Bits32, b"lret $2",           &[0xCA, 0x02, 0x00]),
            (Bits32, b"lretw $2",          &[0x66, 0xCA, 0x02, 0x00]),
            (Bits16, b"ljmp *0x1234",      &[0xFF, 0x2E, 0x34, 0x12]),
            (Bits16, b"ljmpw *0x1234",     &[0xFF, 0x2E, 0x34, 0x12]),
            (Bits16, b"ljmpl *0x1234",     &[0x66, 0xFF, 0x2E, 0x34, 0x12]),
            (Bits16, b"lcall *0x1234",     &[0xFF, 0x1E, 0x34, 0x12]),
            (Bits32, b"ljmp *0x1234",      &[0xFF, 0x2D, 0x34, 0x12, 0x00, 0x00]),
            (Bits64, b"ljmp *0x1234",      &[0xFF, 0x2C, 0x25, 0x34, 0x12, 0x00, 0x00]),
            (Bits64, b"lcall *0x1234",     &[0xFF, 0x1C, 0x25, 0x34, 0x12, 0x00, 0x00]),
            (Bits16, b"fnstcw 0x469",      &[0xD9, 0x3E, 0x69, 0x04]),
            (Bits16, b"fnstsw 0x469",      &[0xDD, 0x3E, 0x69, 0x04]),
            (Bits16, b"fldl 0x1234",       &[0xDD, 0x06, 0x34, 0x12]),
            (Bits32, b"fnstcw 0x469",      &[0xD9, 0x3D, 0x69, 0x04, 0x00, 0x00]),
            (Bits32, b"ldmxcsr 0x1234",    &[0x0F, 0xAE, 0x15, 0x34, 0x12, 0x00, 0x00]),
            (Bits64, b"fnstcw 0x469",      &[0xD9, 0x3C, 0x25, 0x69, 0x04, 0x00, 0x00]),
            (Bits64, b"fldl 0x1234",       &[0xDD, 0x04, 0x25, 0x34, 0x12, 0x00, 0x00]),
            (Bits64, b"fstpl 0x1234",      &[0xDD, 0x1C, 0x25, 0x34, 0x12, 0x00, 0x00]),
            (Bits64, b"ldmxcsr 0x1234",    &[0x0F, 0xAE, 0x14, 0x25, 0x34, 0x12, 0x00, 0x00]),
            (Bits64, b"stmxcsr 0x1234",    &[0x0F, 0xAE, 0x1C, 0x25, 0x34, 0x12, 0x00, 0x00]),
            (Bits64, b"cmpxchg16b 0x1234", &[0x48, 0x0F, 0xC7, 0x0C, 0x25, 0x34, 0x12, 0x00, 0x00]),
            (Bits64, b"invpcid 0x1234, %%rax",
                     &[0x66, 0x0F, 0x38, 0x82, 0x04, 0x25, 0x34, 0x12, 0x00, 0x00]),
        ];
        for (mode, tmpl, want) in cases {
            let got = mode_asm_bytes(*mode, tmpl).unwrap();
            assert_eq!(
                got.as_slice(),
                *want,
                "{mode:?} {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
        // The 16-bit immediate field bounds the value;
        // the other sized-nullary forms take no operands at all.
        for (mode, tmpl) in [
            (Bits64, b"ret $65536".as_slice()),
            (Bits64, b"lret $65536"),
            (Bits64, b"iret $8"),
            (Bits64, b"pushf $8"),
        ] {
            assert!(mode_asm_bytes(mode, tmpl).is_err(), "{tmpl:?}");
        }
    }

    /// The WAITPKG and SVM system forms. `umonitor` takes its address in a
    /// register whose width is the address size, so the mode's other width
    /// takes 0x67 ahead of the F3; `skinit` and the VMCB ops take their
    /// implicit register spelled or not.
    #[test]
    fn waitpkg_and_svm_forms_assemble() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        #[rustfmt::skip]
        let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
            (Bits64, b"umonitor %%rax",  &[0xF3, 0x0F, 0xAE, 0xF0]),
            (Bits64, b"umonitor %%eax",  &[0x67, 0xF3, 0x0F, 0xAE, 0xF0]),
            (Bits64, b"umonitor %%r10",  &[0xF3, 0x41, 0x0F, 0xAE, 0xF2]),
            (Bits64, b"umonitor %%r10d", &[0x67, 0xF3, 0x41, 0x0F, 0xAE, 0xF2]),
            (Bits32, b"umonitor %%eax",  &[0xF3, 0x0F, 0xAE, 0xF0]),
            (Bits32, b"umonitor %%ax",   &[0x67, 0xF3, 0x0F, 0xAE, 0xF0]),
            (Bits16, b"umonitor %%ax",   &[0xF3, 0x0F, 0xAE, 0xF0]),
            (Bits16, b"umonitor %%eax",  &[0x67, 0xF3, 0x0F, 0xAE, 0xF0]),
            (Bits64, b"skinit",          &[0x0F, 0x01, 0xDE]),
            (Bits64, b"skinit %%eax",    &[0x0F, 0x01, 0xDE]),
            (Bits32, b"skinit %%eax",    &[0x0F, 0x01, 0xDE]),
            (Bits64, b"umwait %%r9d",    &[0xF2, 0x41, 0x0F, 0xAE, 0xF1]),
            (Bits64, b"tpause %%ecx",    &[0x66, 0x0F, 0xAE, 0xF1]),
            (Bits64, b"invlpga %%rax, %%ecx", &[0x0F, 0x01, 0xDF]),
            (Bits64, b"vmrun %%rax",     &[0x0F, 0x01, 0xD8]),
            (Bits64, b"vmload %%rax",    &[0x0F, 0x01, 0xDA]),
            (Bits64, b"vmsave %%rax",    &[0x0F, 0x01, 0xDB]),
            (Bits64, b"stgi",            &[0x0F, 0x01, 0xDC]),
            (Bits64, b"clgi",            &[0x0F, 0x01, 0xDD]),
        ];
        for (mode, tmpl, want) in cases {
            let got = mode_asm_bytes(*mode, tmpl).unwrap();
            assert_eq!(
                got.as_slice(),
                *want,
                "{mode:?} {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
        // Long mode has no 16-bit addressing, and a 64-bit address needs
        // long mode.
        for (mode, tmpl) in [
            (Bits64, b"umonitor %%ax".as_slice()),
            (Bits32, b"umonitor %%rax"),
            (Bits64, b"umonitor %%xmm0"),
        ] {
            assert!(mode_asm_bytes(mode, tmpl).is_err(), "{tmpl:?}");
        }
    }

    /// `umwait` and `tpause` take their implicit `edx:eax` deadline spelled
    /// after the register, encoded as the one-operand form, in both modes.
    /// The register is any 32-bit GPR, and the deadline only `%edx, %eax`.
    /// llvm-mc 22.1.8 refuses the three-operand spelling.
    #[test]
    fn waitpkg_deadline_operands_assemble() {
        use super::super::table::Mode::{Bits32, Bits64};
        for (insn, prefix) in [("umwait", 0xF2u8), ("tpause", 0x66)] {
            #[rustfmt::skip]
            let cases: &[(super::super::table::Mode, &str, &[u8])] = &[
                (Bits64, "%%ecx", &[prefix, 0x0F, 0xAE, 0xF1]),
                (Bits64, "%%ecx, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF1]),
                (Bits64, "%%r9d, %%edx, %%eax", &[prefix, 0x41, 0x0F, 0xAE, 0xF1]),
                (Bits64, "%%r15d, %%edx, %%eax", &[prefix, 0x41, 0x0F, 0xAE, 0xF7]),
                (Bits64, "%%edx, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF2]),
                (Bits64, "%%eax, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF0]),
                (Bits32, "%%ecx", &[prefix, 0x0F, 0xAE, 0xF1]),
                (Bits32, "%%ecx, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF1]),
                (Bits32, "%%edx, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF2]),
            ];
            for (mode, ops, want) in cases {
                let tmpl = alloc::format!("{insn} {ops}");
                let got = mode_asm_bytes(*mode, tmpl.as_bytes()).unwrap();
                assert_eq!(got.as_slice(), *want, "{mode:?} {tmpl}");
            }
            // A 64- or 16-bit register, a deadline in other registers, at
            // another width or in the other order, two operands, and in
            // 32-bit mode a register only long mode has.
            #[rustfmt::skip]
            let refused: &[(super::super::table::Mode, &str)] = &[
                (Bits64, "%%rcx"), (Bits64, "%%cx"), (Bits64, "%%r9"),
                (Bits64, "%%rcx, %%edx, %%eax"), (Bits64, "%%cx, %%edx, %%eax"),
                (Bits64, "%%ecx, %%rdx, %%rax"), (Bits64, "%%rcx, %%rdx, %%rax"),
                (Bits64, "%%ecx, %%dx, %%ax"), (Bits64, "%%ecx, %%eax, %%edx"),
                (Bits64, "%%ecx, %%edx, %%ebx"), (Bits64, "%%ecx, %%ebx, %%eax"),
                (Bits64, "%%ecx, %%edx"), (Bits64, "%%ecx, %%eax"),
                (Bits32, "%%r9d"), (Bits32, "%%cx"), (Bits32, "%%r9d, %%edx, %%eax"),
                (Bits32, "%%ecx, %%rdx, %%rax"), (Bits32, "%%ecx, %%eax, %%edx"),
            ];
            for (mode, ops) in refused {
                let tmpl = alloc::format!("{insn} {ops}");
                assert!(
                    mode_asm_bytes(*mode, tmpl.as_bytes()).is_err(),
                    "{mode:?} {tmpl}"
                );
            }
        }
    }

    #[test]
    fn explicit_memory_operands() {
        // Every addressing shape: disp0 / disp8 / disp32, negative
        // displacements, and the rbp/r13 (no mod=00 form) and rsp/r12 (SIB)
        // corners. Expected bytes from `clang --target=x86_64-unknown-linux-gnu`.
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"mov %%rbx, (%%rdx)",      &[0x48, 0x89, 0x1a]),
            (b"mov %%rbp, 8(%%rdx)",     &[0x48, 0x89, 0x6a, 0x08]),
            (b"mov %%r12, 16(%%rdx)",    &[0x4c, 0x89, 0x62, 0x10]),
            (b"mov %%rsp, 24(%%rdx)",    &[0x48, 0x89, 0x62, 0x18]),
            (b"movq (%%rax), %%rbx",     &[0x48, 0x8b, 0x18]),
            (b"movq 72(%%rax), %%rsi",   &[0x48, 0x8b, 0x70, 0x48]),
            (b"mov %%rax, (%%rsp)",      &[0x48, 0x89, 0x04, 0x24]),
            (b"mov %%rax, 8(%%rsp)",     &[0x48, 0x89, 0x44, 0x24, 0x08]),
            (b"mov %%rax, (%%rbp)",      &[0x48, 0x89, 0x45, 0x00]),
            (b"mov %%rax, -16(%%rbp)",   &[0x48, 0x89, 0x45, 0xf0]),
            (b"mov %%rax, (%%r12)",      &[0x49, 0x89, 0x04, 0x24]),
            (b"mov %%rax, 8(%%r12)",     &[0x49, 0x89, 0x44, 0x24, 0x08]),
            (b"mov %%rax, (%%r13)",      &[0x49, 0x89, 0x45, 0x00]),
            (b"mov %%rax, -8(%%r13)",    &[0x49, 0x89, 0x45, 0xf8]),
            (b"mov %%rax, 127(%%rdx)",   &[0x48, 0x89, 0x42, 0x7f]),
            (b"mov %%rax, 128(%%rdx)",   &[0x48, 0x89, 0x82, 0x80, 0x00, 0x00, 0x00]),
            (b"mov %%rax, -128(%%rdx)",  &[0x48, 0x89, 0x42, 0x80]),
            (b"mov %%rax, -129(%%rdx)",  &[0x48, 0x89, 0x82, 0x7f, 0xff, 0xff, 0xff]),
            (b"mov %%rax, 4096(%%r15)",  &[0x49, 0x89, 0x87, 0x00, 0x10, 0x00, 0x00]),
            (b"movl %%ebx, 4(%%rdx)",    &[0x89, 0x5a, 0x04]),
            (b"movw %%ax, 2(%%rdx)",     &[0x66, 0x89, 0x42, 0x02]),
            (b"movb %%al, 1(%%rdx)",     &[0x88, 0x42, 0x01]),
            (b"movb %%al, 1(%%r13)",     &[0x41, 0x88, 0x45, 0x01]),
            (b"addq $7, 16(%%rdx)",      &[0x48, 0x83, 0x42, 0x10, 0x07]),
            (b"incq (%%r13)",            &[0x49, 0xff, 0x45, 0x00]),
            // Indirect branches through a register.
            (b"jmp *%%rdx",              &[0xff, 0xe2]),
            (b"jmp *%%r9",               &[0x41, 0xff, 0xe1]),
            (b"call *%%rax",             &[0xff, 0xd0]),
            // SSE moves / ops with a displaced memory operand (the bespoke
            // encode arms, not the table).
            (b"movdqa %%xmm1, 16(%%rdx)", &[0x66, 0x0f, 0x7f, 0x4a, 0x10]),
            (b"movdqa 32(%%rsp), %%xmm2", &[0x66, 0x0f, 0x6f, 0x54, 0x24, 0x20]),
            (b"movups %%xmm3, -16(%%rbp)", &[0x0f, 0x11, 0x5d, 0xf0]),
            (b"paddd 8(%%rcx), %%xmm5",  &[0x66, 0x0f, 0xfe, 0x69, 0x08]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "template {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    #[test]
    fn byte_word_imm_to_memory_alu() {
        // The 80 / 66 81 / 66 83 /digit immediate-to-memory family plus
        // mov (C6 / 66 C7) and test (F6 / 66 F7), with the access width
        // taken from the AT&T suffix or a register operand. Expected bytes
        // from `clang --target=x86_64-unknown-linux-gnu`.
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"addb $0x11, 16(%%rdx)",   &[0x80, 0x42, 0x10, 0x11]),
            (b"orb $0x22, (%%rdx)",      &[0x80, 0x0a, 0x22]),
            (b"adcb $0x33, (%%rdx)",     &[0x80, 0x12, 0x33]),
            (b"sbbb $0x44, (%%rdx)",     &[0x80, 0x1a, 0x44]),
            (b"andb $0x55, (%%rdx)",     &[0x80, 0x22, 0x55]),
            (b"subb $0x66, (%%rdx)",     &[0x80, 0x2a, 0x66]),
            (b"xorb $0x80, (%%rdx)",     &[0x80, 0x32, 0x80]),
            (b"cmpb $0x77, (%%rdx)",     &[0x80, 0x3a, 0x77]),
            (b"movb $0x42, (%%rdx)",     &[0xc6, 0x02, 0x42]),
            (b"testb $0x01, (%%rdx)",    &[0xf6, 0x02, 0x01]),
            (b"addw $0x1111, 16(%%rdx)", &[0x66, 0x81, 0x42, 0x10, 0x11, 0x11]),
            (b"orw $0x2222, (%%rdx)",    &[0x66, 0x81, 0x0a, 0x22, 0x22]),
            (b"adcw $0x3333, (%%rdx)",   &[0x66, 0x81, 0x12, 0x33, 0x33]),
            (b"sbbw $0x4444, (%%rdx)",   &[0x66, 0x81, 0x1a, 0x44, 0x44]),
            (b"andw $0x5555, (%%rdx)",   &[0x66, 0x81, 0x22, 0x55, 0x55]),
            (b"subw $0x6666, (%%rdx)",   &[0x66, 0x81, 0x2a, 0x66, 0x66]),
            (b"xorw $0x8000, (%%rdx)",   &[0x66, 0x81, 0x32, 0x00, 0x80]),
            (b"cmpw $0x7777, (%%rdx)",   &[0x66, 0x81, 0x3a, 0x77, 0x77]),
            (b"movw $0x4242, (%%rdx)",   &[0x66, 0xc7, 0x02, 0x42, 0x42]),
            (b"testw $0x0101, (%%rdx)",  &[0x66, 0xf7, 0x02, 0x01, 0x01]),
            // A small word immediate takes the 83 imms8 short form.
            (b"addw $8, (%%rdx)",        &[0x66, 0x83, 0x02, 0x08]),
            // REX.B bases (r13 forces disp8=0, r12 forces a SIB).
            (b"xorb $0x80, (%%r13)",     &[0x41, 0x80, 0x75, 0x00, 0x80]),
            (b"xorw $0x8000, 3(%%r12)",  &[0x66, 0x41, 0x81, 0x74, 0x24, 0x03, 0x00, 0x80]),
            // No suffix: a register operand fixes the access width.
            (b"xor %%bl, (%%rdx)",       &[0x30, 0x1a]),
            (b"xor %%cx, (%%rdx)",       &[0x66, 0x31, 0x0a]),
            // The same width selection drives the unary and shift groups.
            (b"notb (%%rdx)",            &[0xf6, 0x12]),
            (b"negb (%%rdx)",            &[0xf6, 0x1a]),
            (b"incb (%%rdx)",            &[0xfe, 0x02]),
            (b"decb (%%rdx)",            &[0xfe, 0x0a]),
            (b"shlb $3, (%%rdx)",        &[0xc0, 0x22, 0x03]),
            (b"shrw $3, (%%rdx)",        &[0x66, 0xc1, 0x2a, 0x03]),
            (b"notw (%%rdx)",            &[0x66, 0xf7, 0x12]),
            (b"incw (%%rdx)",            &[0x66, 0xff, 0x02]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "template {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    #[test]
    fn segment_and_sib_operands() {
        // Segment-override and scaled-index forms vs clang
        // (`clang --target=x86_64-unknown-linux-gnu`).
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            // %%gs:disp absolute (mod=00 rm=100, SIB 0x25, disp32), the
            // seg prefix first (before 66 / REX).
            (b"movq %%gs:0x28, %%rax", &[0x65, 0x48, 0x8b, 0x04, 0x25, 0x28, 0x00, 0x00, 0x00]),
            (b"movl %%gs:0x10, %%ecx", &[0x65, 0x8b, 0x0c, 0x25, 0x10, 0x00, 0x00, 0x00]),
            (b"movq %%rbx, %%gs:0x28", &[0x65, 0x48, 0x89, 0x1c, 0x25, 0x28, 0x00, 0x00, 0x00]),
            (b"movq %%fs:0x0, %%r9",   &[0x64, 0x4c, 0x8b, 0x0c, 0x25, 0x00, 0x00, 0x00, 0x00]),
            (b"addq $1, %%gs:0x30",
             &[0x65, 0x48, 0x83, 0x04, 0x25, 0x30, 0x00, 0x00, 0x00, 0x01]),
            (b"movw %%gs:0x40, %%dx",  &[0x65, 0x66, 0x8b, 0x14, 0x25, 0x40, 0x00, 0x00, 0x00]),
            (b"movb %%gs:0x5, %%al",   &[0x65, 0x8a, 0x04, 0x25, 0x05, 0x00, 0x00, 0x00]),
            (b"movq %%gs:0x28, %%r12", &[0x65, 0x4c, 0x8b, 0x24, 0x25, 0x28, 0x00, 0x00, 0x00]),
            // Segment prefix on a based reference.
            (b"movq %%gs:8(%%rdx), %%rax", &[0x65, 0x48, 0x8b, 0x42, 0x08]),
            // SIB forms `disp(%%base, %%index, scale)` / `(%%base, %%index)`.
            (b"movq (%%rax,%%rbx,4), %%rcx",    &[0x48, 0x8b, 0x0c, 0x98]),
            (b"movq 8(%%rax,%%rbx,8), %%rcx",   &[0x48, 0x8b, 0x4c, 0xd8, 0x08]),
            (b"movl -4(%%r8,%%r9,2), %%edx",    &[0x43, 0x8b, 0x54, 0x48, 0xfc]),
            (b"movq (%%rax,%%rbx), %%rcx",      &[0x48, 0x8b, 0x0c, 0x18]),
            (b"leaq (%%rax,%%rbx,4), %%rcx",    &[0x48, 0x8d, 0x0c, 0x98]),
            (b"movq %%rcx, 16(%%rsp,%%rdx)",    &[0x48, 0x89, 0x4c, 0x14, 0x10]),
            (b"movb %%cl, 3(%%rbp,%%rdi,2)",    &[0x88, 0x4c, 0x7d, 0x03]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "template {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    #[test]
    fn const_modifier_refs() {
        // `%cN` / `%PN` parse to bare-constant operand references.
        let insns = parse_template(b"lea %P0, %%rax").unwrap();
        assert_eq!(
            insns[0].operands[0],
            AsmOpnd::RefConst {
                idx: 0,
                symbolic: true
            }
        );
        // A data directive referencing an operand defers to emit time,
        // carrying the directive width.
        let insns = parse_template(b".long %c0").unwrap();
        assert_eq!(insns[0].mnemonic, Mnemonic::Data(4));
        assert_eq!(
            insns[0].operands[0],
            AsmOpnd::RefConst {
                idx: 0,
                symbolic: false
            }
        );
        let insns = parse_template(b".quad %c1, 7").unwrap();
        assert_eq!(insns[0].mnemonic, Mnemonic::Data(8));
        assert_eq!(insns[0].operands[1], AsmOpnd::Imm(7));
        // A constant-only directive stays on the raw-byte path.
        let insns = parse_template(b".long 42").unwrap();
        assert_eq!(insns[0].mnemonic, Mnemonic::RawBytes);
    }

    /// `nop` with an operand is the multi-byte NOP at the operand's width.
    #[test]
    fn nop_with_an_operand_is_the_multi_byte_form() {
        assert_eq!(asm_bytes(b"nop"), [0x90]);
        assert_eq!(
            asm_bytes(b"nopw (%%rax,%%rax)"),
            [0x66, 0x0F, 0x1F, 0x04, 0x00]
        );
        assert_eq!(asm_bytes(b"nopl (%%rax)"), [0x0F, 0x1F, 0x00]);
        assert_eq!(
            asm_bytes(b"nopl 8(%%rax,%%rax,1)"),
            [0x0F, 0x1F, 0x44, 0x00, 0x08]
        );
        assert_eq!(asm_bytes(b"nopw %%ax"), [0x66, 0x0F, 0x1F, 0xC0]);
        assert_eq!(
            asm_bytes(b"nopq 8(%%rsp)"),
            [0x48, 0x0F, 0x1F, 0x44, 0x24, 0x08]
        );
    }

    #[test]
    fn uniq_escape_and_labels() {
        // `%=` gets one number per parse, shared across the template; the
        // label definition and the `lea LABEL(%rip)` reference intern to the
        // same named-label id.
        let insns =
            parse_template(b"lea LJMPRET%=(%%rip), %%rcx\n\tmov %%rbx, (%%rdx)\n\tLJMPRET%=:\n\t")
                .unwrap();
        let AsmOpnd::LabelAddr { num, .. } = insns[0].operands[0] else {
            panic!("lea operand should be a label address");
        };
        assert!(num >= NAMED_LABEL_BASE);
        assert_eq!(insns[2].label_def, Some(num));
        // `.cfi_*` directives parse to nothing.
        let insns =
            parse_template(b".cfi_def_cfa %%rdx, 0\n\t.cfi_offset %%rbx, 0\n\tnop").unwrap();
        assert_eq!(insns.len(), 1);
        assert_eq!(insns[0].mnemonic, Mnemonic::Nop);
        // A jump to a named label parses as a label operand, not a symbol.
        let insns = parse_template(b"jmp done%=\n\tnop\n\tdone%=:").unwrap();
        assert!(insns[0].sym_exprs.is_empty());
        assert!(matches!(insns[0].operands[0], AsmOpnd::Label { .. }));
        // Numeric-label addresses take a direction suffix.
        let insns = parse_template(b"1:\n\tlea 1b(%%rip), %%rax").unwrap();
        assert!(matches!(
            insns[1].operands[0],
            AsmOpnd::LabelAddr {
                num: 1,
                forward: false
            }
        ));
    }

    #[test]
    fn rip_relative_numeric_displacement() {
        // `disp(%%rip)` with a literal displacement is a self-relative address
        // (`lea 0(%%rip), %0`, the current address), distinct from the
        // `LABEL(%%rip)` label-address form. Zero, decimal, and hex
        // displacements parse; a bare `Nb`/`Nf` before `(%%rip)` stays a
        // numeric-label address.
        let insns = parse_template(b"lea 0(%%rip), %0").unwrap();
        assert_eq!(insns[0].operands[0], AsmOpnd::RipRel { disp: 0 });
        let insns = parse_template(b"movl 16(%%rip), %%eax").unwrap();
        assert_eq!(insns[0].operands[0], AsmOpnd::RipRel { disp: 16 });
        let insns = parse_template(b"lea 0x20(%%rip), %%rax").unwrap();
        assert_eq!(insns[0].operands[0], AsmOpnd::RipRel { disp: 0x20 });
        let insns = parse_template(b"1:\n\tlea 1b(%%rip), %%rax").unwrap();
        assert!(matches!(
            insns[1].operands[0],
            AsmOpnd::LabelAddr { num: 1, .. }
        ));
    }

    #[test]
    fn port_dx_parenthesized() {
        // `(%dx)` names the variable I/O port, the same operand as bare
        // `%dx`; both `%%` and the basic-asm single-`%` spellings parse.
        // Encodings are the fixed EC..EF family (66-prefixed at word width).
        let dx = AsmOpnd::Reg {
            reg: 2,
            size: AsmRegSize::Word,
        };
        let insns = parse_template(b"inb (%%dx), %%al").unwrap();
        assert_eq!(insns[0].operands[0], dx);
        let insns = parse_template(b"outl %%eax, (%dx)").unwrap();
        assert_eq!(insns[0].operands[1], dx);
        let port = Concrete::Reg {
            reg: 2,
            size: AsmRegSize::Word,
        };
        let al = Concrete::Reg {
            reg: 0,
            size: AsmRegSize::Byte,
        };
        assert_eq!(
            enc(Mnemonic::In, Some(AsmRegSize::Byte), &[port, al]),
            [0xEC]
        );
        let ax = Concrete::Reg {
            reg: 0,
            size: AsmRegSize::Word,
        };
        assert_eq!(
            enc(Mnemonic::Out, Some(AsmRegSize::Word), &[ax, port]),
            [0x66, 0xEF]
        );
        // A suffix contradicting the accumulator is refused.
        assert!(
            encode(
                &mut Vec::new(),
                8,
                Mnemonic::Out,
                Some(AsmRegSize::Word),
                &[al, port]
            )
            .is_err()
        );
    }

    #[test]
    fn const_modifier_riprel() {
        // `%cN(%%rip)` / `%PN(%%rip)`: the displacement is an `i`-class
        // operand substituted bare (no `$`), resolved at emit time.
        let insns = parse_template(b"movl %c1(%%rip), %0").unwrap();
        assert_eq!(
            insns[0].operands[0],
            AsmOpnd::RipRelRef {
                idx: 1,
                symbolic: false
            }
        );
        let insns = parse_template(b"movq %P2(%%rip), %%rax").unwrap();
        assert_eq!(
            insns[0].operands[0],
            AsmOpnd::RipRelRef {
                idx: 2,
                symbolic: true
            }
        );
    }

    #[test]
    fn no_base_scaled_index() {
        // `disp(,%index,scale)`: SIB with no base (base=101, mod=00, disp32).
        // An r8+ index sets REX.X; a symbol displacement parses only with the
        // name carried on the instruction for the emitter's relocation.
        let insns = parse_template(b"movq 8(,%1,8), %0").unwrap();
        assert_eq!(
            insns[0].operands[0],
            AsmOpnd::IndexMem {
                index: AsmMemBase::Ref(1),
                scale: 8,
                disp: 8,
                sym: None
            }
        );
        let insns = parse_template(b"movq tab(,%%rcx,4), %%rbx").unwrap();
        assert_eq!(insns[0].sym_exprs, ["tab"]);
        assert_eq!(
            insns[0].operands[0],
            AsmOpnd::IndexMem {
                index: AsmMemBase::Reg {
                    num: 1,
                    size: AsmRegSize::Quad
                },
                scale: 4,
                disp: 0,
                sym: Some(0)
            }
        );
        // movq (,%r9,4), %rax -- REX.X extends the index register.
        let ops = [
            Concrete::IndexMem {
                index: 9,
                scale: 4,
                disp: 0,
                size: AsmRegSize::Quad,
            },
            Concrete::Reg {
                reg: 0,
                size: AsmRegSize::Quad,
            },
        ];
        assert_eq!(
            enc(Mnemonic::Mov, Some(AsmRegSize::Quad), &ops),
            [0x4A, 0x8B, 0x04, 0x8D, 0, 0, 0, 0]
        );
    }

    /// An SSE compare spelled with its predicate is the compare with that
    /// immediate first; `cmpsd` and `cmpss` themselves name none.
    #[test]
    fn a_compare_spelled_with_its_predicate_takes_that_immediate() {
        for (text, compare, predicate) in [
            ("cmpeqss %xmm1, %xmm2", "cmpss", 0),
            ("cmpltpd %xmm3, %xmm4", "cmppd", 1),
            ("cmplesd %xmm1, %xmm0", "cmpsd", 2),
            ("cmpunordps %xmm1, %xmm9", "cmpps", 3),
            ("cmpneqsd %xmm1, %xmm0", "cmpsd", 4),
            ("cmpnltps %xmm1, %xmm0", "cmpps", 5),
            ("cmpnless %xmm11, %xmm0", "cmpss", 6),
            ("cmpordsd %xmm1, %xmm0", "cmpsd", 7),
        ] {
            let spelled = parse_template(text.as_bytes()).expect(text);
            let (_, operands) = text.split_once(' ').unwrap();
            let plain = format!("{compare} ${predicate}, {operands}");
            let plain = parse_template(plain.as_bytes()).expect(text);
            assert_eq!(spelled[0].mnemonic, plain[0].mnemonic, "{text}");
            assert_eq!(spelled[0].operands, plain[0].operands, "{text}");
            assert_eq!(spelled[0].operands[0], AsmOpnd::Imm(predicate), "{text}");
        }
        assert_eq!(sse_cmp_predicate("cmpsd"), None);
        assert_eq!(sse_cmp_predicate("cmpxchg"), None);
        assert_eq!(sse_cmp_predicate("cmpneqsd"), Some(("cmpsd", 4)));
    }

    /// A register is written with `%`, so a direct branch target that
    /// spells one is a symbol; the indirect forms keep their register.
    #[test]
    fn a_branch_target_that_spells_a_register_is_a_symbol() {
        for (text, name) in [
            ("call dl", "dl"),
            ("jmp rax", "rax"),
            ("je cl", "cl"),
            ("callq r8", "r8"),
        ] {
            let insns = parse_template(text.as_bytes()).expect(text);
            assert_eq!(insns[0].sym_exprs, [name], "{text}");
            assert!(insns[0].operands.is_empty(), "{text}");
        }
        for text in ["call *%rax", "jmp *%r8"] {
            let insns = parse_template(text.as_bytes()).expect(text);
            assert!(insns[0].sym_exprs.is_empty(), "{text}");
            assert!(
                matches!(insns[0].operands[0], AsmOpnd::Reg { .. }),
                "{text}"
            );
        }
    }

    #[test]
    fn symbol_riprel_displacement() {
        // `sym(%rip)` / `(sym + disp)(%rip)`: a RIP-relative reference to a
        // link-time symbol, the name on the instruction, the folded constant
        // in the operand; a segment override rides the instruction.
        let insns = parse_template(b"sarq $5, %%gs:(percpu_obj + 16)(%%rip)").unwrap();
        assert_eq!(insns[0].seg, Some(0x65));
        assert_eq!(insns[0].sym_exprs, ["(percpu_obj + 16)"]);
        assert_eq!(insns[0].operands[0], AsmOpnd::Imm(5));
        assert_eq!(insns[0].operands[1], AsmOpnd::SymRipRel { expr: 0 });
        // The single-`%` basic-asm spelling and the unparenthesized form.
        let insns = parse_template(b"movq obj+8(%rip), %rax").unwrap();
        assert_eq!(insns[0].sym_exprs, ["obj+8"]);
        assert_eq!(insns[0].operands[0], AsmOpnd::SymRipRel { expr: 0 });
        let insns = parse_template(b"leaq (obj - 8)(%%rip), %%rdx").unwrap();
        assert_eq!(insns[0].sym_exprs, ["(obj - 8)"]);
        assert_eq!(insns[0].operands[0], AsmOpnd::SymRipRel { expr: 0 });
        // A template-local label keeps the label-address form; a literal
        // displacement keeps the relocation-free form.
        let insns = parse_template(b"lbl:\n\tleaq lbl(%%rip), %%rax").unwrap();
        assert!(matches!(insns[1].operands[0], AsmOpnd::LabelAddr { .. }));
        let insns = parse_template(b"movq 8(%%rip), %%rax").unwrap();
        assert_eq!(insns[0].operands[0], AsmOpnd::RipRel { disp: 8 });
    }

    #[test]
    fn align_directives() {
        // `.align` / `.balign` take a byte count on x86; `.p2align` an
        // exponent. Fill and max-skip operands carry through, and the `w` /
        // `l` spellings widen the fill unit without changing the alignment
        // operand's convention.
        use crate::badc_codegen::asm::AsmSectionItem;
        use crate::badc_codegen::asm::{AlignFill, AlignSpec};
        let align = |n: u32, fill, max| {
            Some(AsmSectionItem::Align {
                spec: AlignSpec::Bytes(n),
                fill,
                max,
                nops: crate::badc_codegen::asm::AlignNops::X86,
            })
        };
        let fill = |value: u32, width: u8| Some(AlignFill { value, width });
        let cases: &[(&[u8], Option<AsmSectionItem>)] = &[
            (b".align 8", align(8, None, None)),
            (b".p2align 4,,7", align(16, None, Some(7))),
            (b".balign 16, 0x90", align(16, fill(0x90, 1), None)),
            (
                b".p2alignl 4, 0x12345678",
                align(16, fill(0x12345678, 4), None),
            ),
            (
                b".balignw 16, 0x1234, 3",
                align(16, fill(0x1234, 2), Some(3)),
            ),
            // A zero count is an alignment of one, which moves nothing.
            (b".align 0", align(1, None, None)),
            (b".balign 0", align(1, None, None)),
        ];
        for (tmpl, want) in cases {
            let insns = parse_template(tmpl).unwrap();
            assert_eq!(
                &insns[0].layout,
                want,
                "template {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
        // An operand over labels is kept for the emitter to settle where the
        // directive stands.
        let insns = parse_template(b"nop\n\t1:\n\t.balign 1b-.").unwrap();
        assert!(matches!(
            insns.last().unwrap().layout,
            Some(AsmSectionItem::Align {
                spec: AlignSpec::Expr { pow2: false, .. },
                ..
            })
        ));
        // A non-power-of-two byte count is rejected, and `.alignw` /
        // `.alignl` are not directives.
        for t in [
            b".align 3".as_slice(),
            b".alignl 8".as_slice(),
            b".alignw 8".as_slice(),
        ] {
            assert!(
                parse_template(t).is_err(),
                "{}",
                core::str::from_utf8(t).unwrap()
            );
        }
    }

    #[test]
    fn raw_byte_templates() {
        // Bare hex-byte run: each token is one byte (read as hex, so `90` is
        // 0x90). `;` and whitespace both separate.
        assert_eq!(raw(b"CC; C3; 90"), [0xCC, 0xC3, 0x90]);
        assert_eq!(raw(b"cc c3 90"), [0xCC, 0xC3, 0x90]);
        // `.byte` / `.word` / `.long` / `.quad` directives, little-endian at
        // the directive width; C-style integer constants.
        assert_eq!(raw(b".byte 0x48, 0x89, 0xd8"), [0x48, 0x89, 0xd8]);
        assert_eq!(raw(b".word 0x1234"), [0x34, 0x12]);
        assert_eq!(raw(b".long 0xdeadbeef"), [0xef, 0xbe, 0xad, 0xde]);
        assert_eq!(raw(b".byte 144"), [0x90]); // decimal in the directive form
        // A run of hex bytes and a mnemonic can share one template.
        let mixed = parse_template(b".byte 0x90; nop").unwrap();
        assert_eq!(mixed.len(), 2);
        assert_eq!(mixed[0].mnemonic, Mnemonic::RawBytes);
        assert_eq!(mixed[1].mnemonic, Mnemonic::Nop);
        // A single alphabetic token stays a mnemonic, not a raw byte.
        assert_eq!(parse_template(b"nop").unwrap()[0].mnemonic, Mnemonic::Nop);
    }

    #[test]
    fn sse41_dot_insert_minpos_and_sad_ops() {
        let by_name = |name: &'static str, ops: &[Concrete]| {
            let m = mnemonic_by_name(name).unwrap_or(Mnemonic::Table(name));
            let mut code = Vec::new();
            encode(&mut code, 8, m, None, ops).expect(name);
            code
        };
        let xmm = |n: u8| Concrete::Reg {
            reg: XMM_BASE + n,
            size: AsmRegSize::Quad,
        };
        let ymm = |n: u8| Concrete::Reg {
            reg: YMM_BASE + n,
            size: AsmRegSize::Quad,
        };
        let i = Concrete::Imm;
        let cases: [(&'static str, Vec<Concrete>, &[u8]); 10] = [
            (
                "dpps",
                vec![i(0xf1), xmm(1), xmm(0)],
                &[0x66, 0x0F, 0x3A, 0x40, 0xC1, 0xF1],
            ),
            (
                "dppd",
                vec![i(0x31), xmm(9), xmm(8)],
                &[0x66, 0x45, 0x0F, 0x3A, 0x41, 0xC1, 0x31],
            ),
            (
                "insertps",
                vec![i(0x5a), xmm(1), xmm(0)],
                &[0x66, 0x0F, 0x3A, 0x21, 0xC1, 0x5A],
            ),
            (
                "phminposuw",
                vec![xmm(1), xmm(0)],
                &[0x66, 0x0F, 0x38, 0x41, 0xC1],
            ),
            (
                "mpsadbw",
                vec![i(5), xmm(1), xmm(0)],
                &[0x66, 0x0F, 0x3A, 0x42, 0xC1, 0x05],
            ),
            (
                "vdpps",
                vec![i(0xf1), ymm(2), ymm(1), ymm(0)],
                &[0xC4, 0xE3, 0x75, 0x40, 0xC2, 0xF1],
            ),
            (
                "vdppd",
                vec![i(0x31), xmm(2), xmm(1), xmm(0)],
                &[0xC4, 0xE3, 0x71, 0x41, 0xC2, 0x31],
            ),
            (
                "vinsertps",
                vec![i(0x5a), xmm(2), xmm(1), xmm(0)],
                &[0xC4, 0xE3, 0x71, 0x21, 0xC2, 0x5A],
            ),
            (
                "vmpsadbw",
                vec![i(5), xmm(10), xmm(9), xmm(8)],
                &[0xC4, 0x43, 0x31, 0x42, 0xC2, 0x05],
            ),
            (
                "dpps",
                vec![i(0x7f), xmm(3), xmm(2)],
                &[0x66, 0x0F, 0x3A, 0x40, 0xD3, 0x7F],
            ),
        ];
        for (name, ops, want) in cases {
            assert_eq!(by_name(name, &ops), want, "{name}");
        }
    }

    #[test]
    fn movq_xmm_forms() {
        let xmm = |n: u8| Concrete::Reg {
            reg: XMM_BASE + n,
            size: AsmRegSize::Quad,
        };
        let gp = |n: u8| Concrete::Reg {
            reg: n,
            size: AsmRegSize::Quad,
        };
        let mem = |base: u8| Concrete::Mem {
            base,
            index: None,
            scale: 1,
            disp: 0,
            size: AsmRegSize::Quad,
        };
        let mov = |ops: &[Concrete]| enc(Mnemonic::Mov, None, ops);
        // GP64<->xmm: 66 REX.W 0F 6E/7E.
        assert_eq!(mov(&[gp(0), xmm(0)]), [0x66, 0x48, 0x0F, 0x6E, 0xC0]); // movq %rax,%xmm0
        assert_eq!(mov(&[xmm(0), gp(0)]), [0x66, 0x48, 0x0F, 0x7E, 0xC0]); // movq %xmm0,%rax
        assert_eq!(mov(&[gp(9), xmm(3)]), [0x66, 0x49, 0x0F, 0x6E, 0xD9]); // movq %r9,%xmm3
        // xmm<->xmm and mem->xmm load: F3 0F 7E; xmm->mem store: 66 0F D6.
        assert_eq!(mov(&[xmm(0), xmm(1)]), [0xF3, 0x0F, 0x7E, 0xC8]); // movq %xmm0,%xmm1
        assert_eq!(mov(&[mem(0), xmm(0)]), [0xF3, 0x0F, 0x7E, 0x00]); // movq (%rax),%xmm0
        assert_eq!(mov(&[xmm(0), mem(0)]), [0x66, 0x0F, 0xD6, 0x00]); // movq %xmm0,(%rax)
        assert_eq!(mov(&[xmm(9), xmm(10)]), [0xF3, 0x45, 0x0F, 0x7E, 0xD1]); // high xmm
        // A plain GP move (no xmm) still encodes normally.
        assert_eq!(mov(&[gp(0), gp(3)]), [0x48, 0x89, 0xC3]); // movq %rax,%rbx
    }

    #[test]
    fn movq_mmx_forms() {
        // mm<->mem (0F 7F / 6F), mm<->mm (0F 6F), GP64<->mm (REX.W 0F 6E/7E),
        // and the WAIT prefix byte.
        assert_eq!(asm_bytes(b"movq %%mm0, (%%rdi)"), [0x0F, 0x7F, 0x07]);
        assert_eq!(asm_bytes(b"movq (%%rdi), %%mm1"), [0x0F, 0x6F, 0x0F]);
        assert_eq!(asm_bytes(b"movq %%mm2, %%mm3"), [0x0F, 0x6F, 0xDA]);
        assert_eq!(asm_bytes(b"movq %%mm4, %%rax"), [0x48, 0x0F, 0x7E, 0xE0]);
        assert_eq!(asm_bytes(b"movq %%rax, %%mm5"), [0x48, 0x0F, 0x6E, 0xE8]);
        assert_eq!(
            asm_bytes(b"movq %%mm0, 8(%%r10)"),
            [0x41, 0x0F, 0x7F, 0x42, 0x08]
        );
        assert_eq!(asm_bytes(b"fwait"), [0x9B]);
        assert_eq!(asm_bytes(b"fninit"), [0xDB, 0xE3]);
    }

    #[test]
    fn movq_rejects_operands_its_rows_do_not_name() {
        // The r/m64 row of the xmm and mm quadword moves names a 64-bit
        // general register: not a control, debug or segment register, not
        // a register of another class, and not a narrower spelling.
        let rejected: &[&[u8]] = &[
            b"movq %%cr0, %%xmm0",
            b"movq %%xmm0, %%cr0",
            b"movq %%ds, %%xmm0",
            b"movq %%dr7, %%xmm3",
            b"movq %%mm0, %%xmm0",
            b"movq %%xmm0, %%mm0",
            b"movq %%st, %%xmm0",
            b"movq %%ymm1, %%xmm0",
            b"movq %%eax, %%xmm0",
            b"movq %%xmm0, %%eax",
            b"movq $1, %%xmm0",
            b"movq %%cr0, %%mm0",
            b"movq %%es, %%mm0",
            b"movq %%st, %%mm0",
            b"movq %%eax, %%mm0",
            b"movq %%mm0, %%eax",
        ];
        for tmpl in rejected {
            let text = core::str::from_utf8(tmpl).unwrap();
            let e = mode_asm_bytes(super::super::table::Mode::Bits64, tmpl).expect_err(text);
            assert!(e.contains("`movq` takes ("), "{text}: {e}");
        }
    }

    #[test]
    fn x87_and_invept_forms() {
        // fnclex (DB E2), fdivl m64 (DC /6), and invept r64, m128
        // (66 0F 38 80 /r).
        assert_eq!(asm_bytes(b"fnclex"), [0xDB, 0xE2]);
        assert_eq!(asm_bytes(b"fdivl (%%rax)"), [0xDC, 0x30]);
        assert_eq!(asm_bytes(b"fdivl 8(%%rbx)"), [0xDC, 0x73, 0x08]);
        assert_eq!(
            asm_bytes(b"invept (%%rdi), %%rax"),
            [0x66, 0x0F, 0x38, 0x80, 0x07]
        );
    }

    #[test]
    fn port_io_variable_form() {
        // `in`/`out` DX-port form with the accumulator left to the AT&T
        // suffix; word takes the 0x66 prefix. A port I/O with no port, an
        // accumulator other than AL / AX / EAX, and an immediate port past a
        // byte are refused.
        let dx = Concrete::Reg {
            reg: 2,
            size: AsmRegSize::Word,
        };
        assert_eq!(enc(Mnemonic::In, Some(AsmRegSize::Byte), &[dx]), [0xEC]);
        assert_eq!(
            enc(Mnemonic::In, Some(AsmRegSize::Word), &[dx]),
            [0x66, 0xED]
        );
        assert_eq!(enc(Mnemonic::In, Some(AsmRegSize::Long), &[dx]), [0xED]);
        assert_eq!(enc(Mnemonic::Out, Some(AsmRegSize::Byte), &[dx]), [0xEE]);
        assert_eq!(
            enc(Mnemonic::Out, Some(AsmRegSize::Word), &[dx]),
            [0x66, 0xEF]
        );
        assert_eq!(enc(Mnemonic::Out, Some(AsmRegSize::Long), &[dx]), [0xEF]);
        let ebx = Concrete::Reg {
            reg: 3,
            size: AsmRegSize::Long,
        };
        let al = Concrete::Reg {
            reg: 0,
            size: AsmRegSize::Byte,
        };
        for (m, sfx, ops) in [
            (Mnemonic::In, Some(AsmRegSize::Byte), &[][..]),
            (Mnemonic::In, None, &[dx, ebx][..]),
            (
                Mnemonic::In,
                Some(AsmRegSize::Byte),
                &[Concrete::Imm(0x300), al][..],
            ),
        ] {
            assert!(
                encode(&mut Vec::new(), 8, m, sfx, ops).is_err(),
                "{m:?} {ops:?}"
            );
        }
    }

    #[test]
    fn catalog_passthrough() {
        let q = AsmRegSize::Quad;
        let rax = Concrete::Reg { reg: 0, size: q };
        let rbx = Concrete::Reg { reg: 3, size: q };
        // A non-bespoke catalog mnemonic parses to Mnemonic::Table, stripping
        // an AT&T size suffix; an unknown token stays unresolved.
        assert_eq!(split_mnemonic("cmp"), Some((Mnemonic::Table("cmp"), None)));
        assert_eq!(
            split_mnemonic("negq"),
            Some((Mnemonic::Table("neg"), Some(q)))
        );
        assert_eq!(split_mnemonic("bogusxyz"), None);
        // Encodings match the assembler (the table is the same core the
        // differential sweep checks): neg/not (F7 /3,/2), and AT&T
        // `op src, dst` transposed to Intel for cmp (39 /r) and adc (11 /r).
        assert_eq!(
            enc(Mnemonic::Table("neg"), None, &[rax]),
            [0x48, 0xF7, 0xD8]
        );
        assert_eq!(
            enc(Mnemonic::Table("not"), None, &[rax]),
            [0x48, 0xF7, 0xD0]
        );
        assert_eq!(
            enc(Mnemonic::Table("cmp"), None, &[rbx, rax]),
            [0x48, 0x39, 0xD8]
        );
        assert_eq!(
            enc(Mnemonic::Table("adc"), None, &[rbx, rax]),
            [0x48, 0x11, 0xD8]
        );
        // A rotate takes its count after the destination; `rol $1` selects the
        // D1 /0 rotate-by-one short form, `rol $4` the C1 /0 immediate form.
        assert_eq!(
            enc(Mnemonic::Table("rol"), None, &[Concrete::Imm(1), rax]),
            [0x48, 0xD1, 0xC0]
        );
        assert_eq!(
            enc(Mnemonic::Table("rol"), None, &[Concrete::Imm(4), rax]),
            [0x48, 0xC1, 0xC0, 0x04]
        );
    }

    /// Long mode has neither `pusha` / `popa` nor a 32-bit flag push or
    /// pop, and a 64-bit operand size needs REX, which only long mode has.
    #[test]
    fn sized_nullary_forms_follow_the_mode() {
        use super::super::table::Mode;
        let in_mode = |mode: Mode, name: &str| {
            let (m, suffix) = split_mnemonic(name).unwrap();
            let mut c = Vec::new();
            encode_in(&mut c, mode, mode.addrsize(), m, suffix, &[]).map(|()| c)
        };
        for name in ["pushfl", "popfl", "pusha", "popa", "pushaw", "popal"] {
            assert!(in_mode(Mode::Bits64, name).is_err(), "{name}");
        }
        assert_eq!(in_mode(Mode::Bits64, "pushfw"), Ok(vec![0x66, 0x9C]));
        assert_eq!(in_mode(Mode::Bits64, "iretq"), Ok(vec![0x48, 0xCF]));
        assert_eq!(in_mode(Mode::Bits64, "lretl"), Ok(vec![0xCB]));
        assert_eq!(in_mode(Mode::Bits32, "pushfl"), Ok(vec![0x9C]));
        assert_eq!(in_mode(Mode::Bits32, "pusha"), Ok(vec![0x60]));
        assert_eq!(in_mode(Mode::Bits16, "pushal"), Ok(vec![0x66, 0x60]));
        let e = in_mode(Mode::Bits32, "pushfq").unwrap_err();
        assert!(
            e.contains("needs a REX prefix") && !e.contains("SizedNullary"),
            "{e}"
        );
    }

    #[test]
    fn system_ops_encoding() {
        assert_eq!(enc(Mnemonic::Pause, None, &[]), [0xF3, 0x90]);
        assert_eq!(
            enc(
                Mnemonic::SizedNullary {
                    opcode: 0x9C,
                    opw: Some(8),
                    stack: true
                },
                None,
                &[]
            ),
            [0x9C]
        );
        assert_eq!(enc(Mnemonic::Int, None, &[Concrete::Imm(3)]), [0xCC]);
        assert_eq!(
            enc(Mnemonic::Int, None, &[Concrete::Imm(0x20)]),
            [0xCD, 0x20]
        );
        // pop rax = 0x58; pop r8 = REX.B 0x58.
        let rax = Concrete::Reg {
            reg: 0,
            size: AsmRegSize::Quad,
        };
        let r8 = Concrete::Reg {
            reg: 8,
            size: AsmRegSize::Quad,
        };
        assert_eq!(enc(Mnemonic::Table("pop"), None, &[rax]), [0x58]);
        assert_eq!(enc(Mnemonic::Table("pop"), None, &[r8]), [0x41, 0x58]);
    }

    /// Unsuffixed `pushf` / `popf` take the 64-bit operand size, and the AT&T
    /// word-suffixed push / pop of a register take the operand-size prefix.
    /// Bytes match gcc and clang for the same templates.
    #[test]
    fn flag_and_word_push_pop_encoding() {
        assert_eq!(asm_bytes(b"pushf"), [0x9C]);
        assert_eq!(asm_bytes(b"popf"), [0x9D]);
        assert_eq!(asm_bytes(b"pushfq"), [0x9C]);
        assert_eq!(asm_bytes(b"popfq"), [0x9D]);
        assert_eq!(asm_bytes(b"pushfw"), [0x66, 0x9C]);
        assert_eq!(asm_bytes(b"popfw"), [0x66, 0x9D]);
        // `pushw %ax` is `push` at word width; the Intel-syntax catalog
        // entry named `pushw` covers only the imm16 row, which still encodes.
        assert_eq!(asm_bytes(b"pushw %%ax"), [0x66, 0x50]);
        assert_eq!(asm_bytes(b"popw %%ax"), [0x66, 0x58]);
        assert_eq!(asm_bytes(b"pushw %%cx"), [0x66, 0x51]);
        assert_eq!(asm_bytes(b"pushw $0x1234"), [0x66, 0x68, 0x34, 0x12]);
        assert_eq!(asm_bytes(b"push %%rax"), [0x50]);
        assert_eq!(asm_bytes(b"pop %%rax"), [0x58]);
    }

    #[test]
    fn port_io_mnemonic_parse() {
        // AT&T `inb`/`inw`/`inl`, `outb`/... split to (In/Out, size).
        assert_eq!(
            split_mnemonic("inb"),
            Some((Mnemonic::In, Some(AsmRegSize::Byte)))
        );
        assert_eq!(
            split_mnemonic("inl"),
            Some((Mnemonic::In, Some(AsmRegSize::Long)))
        );
        assert_eq!(
            split_mnemonic("outb"),
            Some((Mnemonic::Out, Some(AsmRegSize::Byte)))
        );
        assert_eq!(split_mnemonic("in"), Some((Mnemonic::In, None)));
    }

    #[test]
    fn assign_fp_operands_to_xmm() {
        use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
        let op = |constraint| AsmOperand {
            constraint,
            is_output: false,
            is_rw: false,
            width: 16,
            seg: crate::badc_codegen::ir::AsmSeg::None,
            static_arg: false,
            value: false,
            volatile_object: false,
            early_clobber: false,
            fp_regs: 0,
        };
        // `x` operands take xmm0, xmm1, ... from a file independent of the GPRs,
        // so a mixed GP + xmm operand list assigns each from its own pool.
        let ops = [op(C::Reg), op(C::Fp), op(C::Reg), op(C::Fp)];
        let t = crate::badc_codegen::target::Target::LinuxX64;
        let a = assign_operand_regs(&ops, 0, 0, &|_| None, &|_| false, t).unwrap();
        assert_eq!(a, [Some(0), Some(0), Some(1), Some(1)]); // rax, xmm0, rcx, xmm1
        // An xmm named in the clobber list is skipped: xmm0 clobbered pushes the
        // first `x` operand onto xmm1.
        let a = assign_operand_regs(&[op(C::Fp), op(C::Fp)], 0, 1 << 0, &|_| None, &|_| false, t)
            .unwrap();
        assert_eq!(a, [Some(1), Some(2)]);
    }

    #[test]
    fn clobbered_gp_registers_are_excluded_from_the_operand_pool() {
        use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
        let op = |constraint| AsmOperand {
            constraint,
            is_output: false,
            is_rw: false,
            width: 8,
            seg: crate::badc_codegen::ir::AsmSeg::None,
            static_arg: false,
            value: false,
            volatile_object: false,
            early_clobber: false,
            fp_regs: 0,
        };
        // SysV pool order is rax(0) rcx(1) rdx(2) rsi(6) rdi(7) r8(8) r9(9)
        // r10(10) r11(11) rbx(3) r12(12) r13(13) r14(14) r15(15). With
        // rax/rbx/rcx/rdx clobbered, three `r` operands skip them and land on
        // rsi/rdi/r8 rather than reusing a clobbered register.
        let clob = (1 << 0) | (1 << 3) | (1 << 1) | (1 << 2);
        let gp = [op(C::Reg), op(C::Reg), op(C::Reg)];
        let t = crate::badc_codegen::target::Target::LinuxX64;
        let a = assign_operand_regs(&gp, clob, 0, &|_| None, &|_| false, t).unwrap();
        assert_eq!(a, [Some(6), Some(7), Some(8)]);
        // An asm that calls out clobbers the caller-saved bank
        // (rax rcx rdx rsi rdi r8 r9); its `r` operands then take r10 / r11,
        // and the callee-saved registers rbx r12 / r13 beyond them, which the
        // emitter saves and restores around the block.
        let caller_saved = [0u8, 1, 2, 6, 7, 8, 9]
            .iter()
            .fold(0u32, |m, &r| m | (1 << r));
        let five = [op(C::Reg), op(C::Reg), op(C::Reg), op(C::Reg), op(C::Reg)];
        let a = assign_operand_regs(&five, caller_saved, 0, &|_| None, &|_| false, t).unwrap();
        assert_eq!(a, [Some(10), Some(11), Some(3), Some(12), Some(13)]);
        // A clobber list covering every pool register leaves nothing to assign;
        // reject rather than reuse a clobbered register.
        let all = [0u8, 1, 2, 3, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
            .iter()
            .fold(0u32, |m, &r| m | (1 << r));
        assert!(assign_operand_regs(&[op(C::Reg)], all, 0, &|_| None, &|_| false, t).is_err());
        // Win64: rsi and rdi are callee-saved, so the caller-saved set
        // rax rcx rdx r8 r9 r10 r11 comes first and rsi / rdi join the
        // callee-saved bank behind rbx.
        let t = crate::badc_codegen::target::Target::WindowsX64;
        let a = assign_operand_regs(&gp, 0, 0, &|_| None, &|_| false, t).unwrap();
        assert_eq!(a, [Some(0), Some(1), Some(2)]);
        let all = [0u8, 1, 2, 8, 9, 10, 11]
            .iter()
            .fold(0u32, |m, &r| m | (1 << r));
        let a = assign_operand_regs(&gp, all, 0, &|_| None, &|_| false, t).unwrap();
        assert_eq!(a, [Some(3), Some(6), Some(7)]);
    }

    #[test]
    fn register_or_immediate_operands_take_a_register_only_without_a_constant() {
        use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand, AsmSeg};
        let op = |constraint: C| AsmOperand {
            constraint,
            is_output: false,
            is_rw: false,
            width: 8,
            seg: AsmSeg::None,
            static_arg: false,
            value: false,
            volatile_object: false,
            early_clobber: false,
            fp_regs: 0,
        };
        let any = C::RegOrImm {
            reg: None,
            imm: 'i',
        };
        let rcx = C::RegOrImm {
            reg: Some(1),
            imm: 'i',
        };
        let shift = C::RegOrImm {
            reg: None,
            imm: 'I',
        };
        let ops = [op(any), op(rcx), op(shift), op(shift), op(C::Reg)];
        // Every value a constant: operands 0..2 are immediates, 3 is outside
        // the `I` range and is loaded, 4 is a register operand.
        let consts = [Some(5), Some(7), Some(3), Some(40), Some(0)];
        let t = crate::badc_codegen::target::Target::LinuxX64;
        let a = assign_operand_regs(&ops, 0, 0, &|i| consts[i], &|_| false, t).unwrap();
        assert_eq!(a, [None, None, None, Some(0), Some(1)]);
        // No constants: the named register and the pool.
        let a = assign_operand_regs(&ops, 0, 0, &|_| None, &|_| false, t).unwrap();
        assert_eq!(a, [Some(0), Some(1), Some(2), Some(6), Some(7)]);
    }

    /// A link-time memory operand takes no register; a computed address does.
    #[test]
    fn direct_memory_operands_take_no_register() {
        use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand, AsmSeg};
        let op = |constraint: C| AsmOperand {
            constraint,
            is_output: false,
            is_rw: false,
            width: 8,
            seg: AsmSeg::None,
            static_arg: false,
            value: false,
            volatile_object: false,
            early_clobber: false,
            fp_regs: 0,
        };
        let ops = [op(C::Mem), op(C::Mem), op(C::Reg)];
        let t = crate::badc_codegen::target::Target::LinuxX64;
        let a = assign_operand_regs(&ops, 0, 0, &|_| None, &|i| i == 0, t).unwrap();
        assert_eq!(a, [None, Some(0), Some(1)]);
    }

    /// A VEX form's operands must carry the widths the form defines: the
    /// operands sharing the vector length have to agree, and the ones fixed
    /// at 128 bits -- the lane inserts' and extracts' r/m operand, the
    /// broadcasts' and packed extends' source, the variable shifts' count --
    /// have to be xmm. Every row below is refused, and every row of
    /// `vex_mixed_widths_that_are_legal` accepted.
    #[test]
    fn vex_operand_widths_must_agree() {
        let bits64 = super::super::table::Mode::Bits64;
        #[rustfmt::skip]
        let differ: &[&[u8]] = &[
            b"vpalignr $1, %%xmm1, %%ymm2, %%xmm3",
            b"vpaddb %%xmm1, %%ymm2, %%ymm3",
            b"vpaddb %%ymm1, %%xmm2, %%xmm3",
            b"vshufps $1, %%ymm1, %%xmm2, %%xmm3",
            b"vpblendvb %%xmm4, %%xmm1, %%ymm2, %%ymm3",
            b"vpshufd $1, %%ymm1, %%xmm3",
            b"vsqrtps %%ymm1, %%xmm3",
            b"vpsllw $1, %%ymm1, %%xmm3",
            b"vgf2p8affineqb $1, %%xmm1, %%ymm2, %%xmm3",
            b"vgf2p8mulb %%xmm1, %%ymm2, %%ymm3",
            b"vblendvps %%ymm4, %%xmm1, %%xmm2, %%xmm3",
            b"vcmpps $1, %%ymm1, %%ymm2, %%xmm3",
            b"vperm2f128 $1, %%ymm1, %%ymm2, %%xmm3",
            b"vpclmulqdq $1, %%xmm1, %%ymm2, %%ymm3",
            b"vpsllvd %%xmm1, %%ymm2, %%ymm3",
            b"vaesenc %%xmm1, %%ymm2, %%ymm3",
            b"vpermilps $1, %%ymm1, %%xmm2",
            b"vpsrldq $1, %%ymm1, %%xmm2",
            b"vmovaps %%xmm1, %%ymm2",
            b"vmovdqu %%ymm1, %%xmm2",
            b"vmovddup %%xmm1, %%ymm2",
            b"vpabsb %%xmm1, %%ymm2",
            b"vptest %%xmm1, %%ymm2",
            b"vaddps (%%rax), %%ymm1, %%xmm0",
        ];
        for tmpl in differ {
            let text = core::str::from_utf8(tmpl).unwrap();
            let e = mode_asm_bytes(bits64, tmpl).expect_err(text);
            assert!(e.contains(" takes ("), "{text}: {e}");
        }
        // The operands a form fixes at 128 bits, given as ymm.
        #[rustfmt::skip]
        let too_wide: &[&[u8]] = &[
            b"vinserti128 $1, %%ymm1, %%ymm2, %%ymm3",
            b"vinsertf128 $1, %%ymm1, %%ymm2, %%ymm3",
            b"vextracti128 $1, %%ymm2, %%ymm3",
            b"vextractf128 $1, %%ymm2, %%ymm3",
            b"vcvtps2pd %%ymm1, %%ymm2",
            b"vcvtdq2pd %%ymm1, %%ymm2",
            b"vpmovzxbw %%ymm1, %%ymm2",
            b"vpmovsxwd %%ymm1, %%ymm2",
            b"vbroadcastss %%ymm1, %%ymm2",
            b"vpbroadcastd %%ymm1, %%ymm2",
            b"vpsllw %%ymm1, %%ymm2, %%ymm3",
            b"vpsrad %%ymm1, %%ymm2, %%ymm3",
        ];
        for tmpl in too_wide {
            let text = core::str::from_utf8(tmpl).unwrap();
            let e = mode_asm_bytes(bits64, tmpl).expect_err(text);
            assert!(e.contains(" takes ("), "{text}: {e}");
        }
        // The message names the forms the operands miss.
        assert_eq!(
            mode_asm_bytes(bits64, b"vpaddb %%xmm1, %%ymm2, %%ymm3").unwrap_err(),
            "inline asm: `vpaddb` takes (xmm/m128, xmm, xmm) or (ymm/m256, ymm, ymm)"
        );
        assert_eq!(
            mode_asm_bytes(bits64, b"vpmovzxbw %%ymm1, %%ymm2").unwrap_err(),
            "inline asm: `vpmovzxbw` takes (xmm/m64, xmm) or (xmm/m128, ymm)"
        );
    }

    /// The forms whose operands are legitimately of two widths: the 128-bit
    /// lane inserts and extracts, the widening conversions, the packed
    /// extends, the broadcasts and the variable-count shifts, whose count is
    /// xmm/m128 at every destination width.
    #[test]
    fn vex_mixed_widths_that_are_legal() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"vinserti128 $1, %%xmm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x38, 0xD9, 0x01]),
            (b"vinsertf128 $1, %%xmm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x18, 0xD9, 0x01]),
            (b"vinserti128 $1, (%%rax), %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x38, 0x18, 0x01]),
            (b"vextracti128 $1, %%ymm2, %%xmm3", &[0xC4, 0xE3, 0x7D, 0x39, 0xD3, 0x01]),
            (b"vextractf128 $1, %%ymm2, %%xmm3", &[0xC4, 0xE3, 0x7D, 0x19, 0xD3, 0x01]),
            (b"vextracti128 $1, %%ymm2, (%%rax)", &[0xC4, 0xE3, 0x7D, 0x39, 0x10, 0x01]),
            (b"vcvtps2pd %%xmm1, %%ymm2", &[0xC5, 0xFC, 0x5A, 0xD1]),
            (b"vcvtps2pd %%xmm1, %%xmm2", &[0xC5, 0xF8, 0x5A, 0xD1]),
            (b"vcvtdq2pd %%xmm1, %%ymm2", &[0xC5, 0xFE, 0xE6, 0xD1]),
            (b"vpmovzxbw %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x30, 0xD1]),
            (b"vpmovzxbw %%xmm1, %%xmm2", &[0xC4, 0xE2, 0x79, 0x30, 0xD1]),
            (b"vpmovsxwd %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x23, 0xD1]),
            (b"vbroadcastss %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x18, 0xD1]),
            (b"vbroadcastsd %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x19, 0xD1]),
            (b"vpbroadcastd %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x58, 0xD1]),
            (b"vpbroadcastq %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x59, 0xD1]),
            (b"vpsllw %%xmm1, %%ymm2, %%ymm3", &[0xC5, 0xED, 0xF1, 0xD9]),
            (b"vpsllw %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xE9, 0xF1, 0xD9]),
            (b"vpsrad %%xmm1, %%ymm2, %%ymm3", &[0xC5, 0xED, 0xE2, 0xD9]),
            (b"vaddss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x58, 0xD9]),
            (b"vpblendvb %%ymm4, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x4C, 0xD9, 0x40]),
            (b"vmovntdqa (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x2A, 0x10]),
            (b"vbroadcasti128 (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x5A, 0x10]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// The narrowing converts take their source's width as VEX.L or
    /// EVEX.L'L: a register's own, a memory operand's from the AT&T `x` /
    /// `y` / `z` suffix, which an unsuffixed memory source lacks.
    #[test]
    fn narrowing_converts_take_the_sources_width() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"vcvtpd2psx (%%rax), %%xmm0", &[0xC5, 0xF9, 0x5A, 0x00]),
            (b"vcvtpd2psy (%%rax), %%xmm0", &[0xC5, 0xFD, 0x5A, 0x00]),
            (b"vcvtpd2dqx (%%rax), %%xmm0", &[0xC5, 0xFB, 0xE6, 0x00]),
            (b"vcvtpd2dqy (%%rax), %%xmm0", &[0xC5, 0xFF, 0xE6, 0x00]),
            (b"vcvttpd2dqx (%%rax), %%xmm0", &[0xC5, 0xF9, 0xE6, 0x00]),
            (b"vcvttpd2dqy (%%rax), %%xmm0", &[0xC5, 0xFD, 0xE6, 0x00]),
            (b"vcvtpd2ps %%xmm1, %%xmm0", &[0xC5, 0xF9, 0x5A, 0xC1]),
            (b"vcvtpd2psy %%ymm1, %%xmm0", &[0xC5, 0xFD, 0x5A, 0xC1]),
            (b"vcvtpd2dq %%ymm2, %%xmm1", &[0xC5, 0xFF, 0xE6, 0xCA]),
            (b"vcvtpd2dqy 16(%%r9,%%r10,4), %%xmm11", &[0xC4, 0x01, 0x7F, 0xE6, 0x5C, 0x91, 0x10]),
            (b"vcvttpd2dq %%ymm12, %%xmm9", &[0xC4, 0x41, 0x7D, 0xE6, 0xCC]),
            (b"vcvtqq2psx (%%rax), %%xmm0", &[0x62, 0xF1, 0xFC, 0x08, 0x5B, 0x00]),
            (b"vcvtqq2psy (%%rax), %%xmm0", &[0x62, 0xF1, 0xFC, 0x28, 0x5B, 0x00]),
            (b"vcvtpd2udqx (%%rax), %%xmm0", &[0x62, 0xF1, 0xFC, 0x08, 0x79, 0x00]),
            (b"vcvtuqq2psy (%%rax), %%xmm0", &[0x62, 0xF1, 0xFF, 0x28, 0x7A, 0x00]),
            (b"vcvtpd2phz (%%rax), %%xmm0", &[0x62, 0xF5, 0xFD, 0x48, 0x5A, 0x00]),
            (b"vcvtneps2bf16x (%%rax), %%xmm0", &[0x62, 0xF2, 0x7E, 0x08, 0x72, 0x00]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
        let bits64 = super::super::table::Mode::Bits64;
        for (tmpl, why) in [
            (&b"vcvtpd2ps (%%rax), %%xmm0"[..], "needs its vector length"),
            (b"vcvtqq2ps (%%rax), %%xmm0", "needs its vector length"),
            (b"vcvtpd2psx %%ymm1, %%xmm0", "`vcvtpd2psx` takes ("),
            (b"vcvtpd2ps %%ymm1, %%ymm0", "`vcvtpd2ps` takes ("),
        ] {
            let err = mode_asm_bytes(bits64, tmpl).unwrap_err();
            assert!(
                err.contains(why),
                "{}: {err}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// A VEX form encodes only at a vector length it has a member at: the
    /// scalar ops at 128 bits, the ops that cross the 128-bit lanes or read
    /// one lane at 256. Every row below is refused.
    #[test]
    fn vex_forms_refuse_absent_vector_lengths() {
        let bits64 = super::super::table::Mode::Bits64;
        #[rustfmt::skip]
        let no_256: &[&[u8]] = &[
            b"vaddss %%ymm1, %%ymm2, %%ymm3",
            b"vsubss %%ymm1, %%ymm2, %%ymm3",
            b"vmulss %%ymm1, %%ymm2, %%ymm3",
            b"vdivss %%ymm1, %%ymm2, %%ymm3",
            b"vaddsd %%ymm1, %%ymm2, %%ymm3",
            b"vsubsd %%ymm1, %%ymm2, %%ymm3",
            b"vmulsd %%ymm1, %%ymm2, %%ymm3",
            b"vdivsd %%ymm1, %%ymm2, %%ymm3",
            b"vaddss (%%rax), %%ymm2, %%ymm3",
            b"vcmpss $1, %%ymm1, %%ymm2, %%ymm3",
            b"vcmpsd $1, %%ymm1, %%ymm2, %%ymm3",
            b"vcmpss $1, (%%rax), %%ymm2, %%ymm3",
        ];
        for tmpl in no_256 {
            let text = core::str::from_utf8(tmpl).unwrap();
            let e = mode_asm_bytes(bits64, tmpl).expect_err(text);
            assert!(e.contains(" takes ("), "{text}: {e}");
        }
        #[rustfmt::skip]
        let no_128: &[&[u8]] = &[
            b"vpermd %%xmm1, %%xmm2, %%xmm3",
            b"vpermps %%xmm1, %%xmm2, %%xmm3",
            b"vpermd (%%rax), %%xmm2, %%xmm3",
            b"vpermq $1, %%xmm1, %%xmm2",
            b"vpermpd $1, %%xmm1, %%xmm2",
            b"vpermq $1, (%%rax), %%xmm2",
            b"vperm2f128 $1, %%xmm1, %%xmm2, %%xmm3",
            b"vperm2i128 $1, %%xmm1, %%xmm2, %%xmm3",
            b"vperm2f128 $1, (%%rax), %%xmm2, %%xmm3",
            b"vinsertf128 $1, %%xmm1, %%xmm2, %%xmm3",
            b"vinserti128 $1, %%xmm1, %%xmm2, %%xmm3",
            b"vinsertf128 $1, (%%rax), %%xmm2, %%xmm3",
            b"vextractf128 $1, %%xmm2, %%xmm3",
            b"vextracti128 $1, %%xmm2, %%xmm3",
            b"vextractf128 $1, %%xmm2, (%%rax)",
            b"vbroadcastsd %%xmm1, %%xmm2",
            b"vbroadcastsd (%%rax), %%xmm2",
            b"vbroadcastf128 (%%rax), %%xmm2",
            b"vbroadcasti128 (%%rax), %%xmm2",
        ];
        for tmpl in no_128 {
            let text = core::str::from_utf8(tmpl).unwrap();
            let e = mode_asm_bytes(bits64, tmpl).expect_err(text);
            assert!(e.contains(" takes ("), "{text}: {e}");
        }
        // The message names the mnemonic and the forms it has.
        assert_eq!(
            mode_asm_bytes(bits64, b"vperm2f128 $1, %%xmm1, %%xmm2, %%xmm3").unwrap_err(),
            "inline asm: `vperm2f128` takes (imm8, ymm/m256, ymm, ymm)"
        );
        assert_eq!(
            mode_asm_bytes(bits64, b"vcmpss $1, %%ymm1, %%ymm2, %%ymm3").unwrap_err(),
            "inline asm: `vcmpss` takes (imm8, xmm/m32, xmm, xmm)"
        );
    }

    /// Every vector length the forms above do have, and the forms that keep
    /// both members at either length.
    #[test]
    fn vex_form_vector_lengths_that_are_legal() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"vaddss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x58, 0xD9]),
            (b"vsubss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x5C, 0xD9]),
            (b"vmulss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x59, 0xD9]),
            (b"vdivss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x5E, 0xD9]),
            (b"vaddsd %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0x58, 0xD9]),
            (b"vsubsd %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0x5C, 0xD9]),
            (b"vmulsd %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0x59, 0xD9]),
            (b"vdivsd %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0x5E, 0xD9]),
            (b"vaddss (%%rax), %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x58, 0x18]),
            (b"vcmpss $1, %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0xC2, 0xD9, 0x01]),
            (b"vcmpsd $1, %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0xC2, 0xD9, 0x01]),
            (b"vcmpss $1, (%%rax), %%xmm2, %%xmm3", &[0xC5, 0xEA, 0xC2, 0x18, 0x01]),
            (b"vpermd %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE2, 0x6D, 0x36, 0xD9]),
            (b"vpermps %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE2, 0x6D, 0x16, 0xD9]),
            (b"vpermd (%%rax), %%ymm2, %%ymm3", &[0xC4, 0xE2, 0x6D, 0x36, 0x18]),
            (b"vpermq $1, %%ymm1, %%ymm2", &[0xC4, 0xE3, 0xFD, 0x00, 0xD1, 0x01]),
            (b"vpermpd $1, %%ymm1, %%ymm2", &[0xC4, 0xE3, 0xFD, 0x01, 0xD1, 0x01]),
            (b"vpermq $1, (%%rax), %%ymm2", &[0xC4, 0xE3, 0xFD, 0x00, 0x10, 0x01]),
            (b"vperm2f128 $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x06, 0xD9, 0x01]),
            (b"vperm2i128 $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x46, 0xD9, 0x01]),
            (b"vperm2f128 $1, (%%rax), %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x06, 0x18, 0x01]),
            (b"vinsertf128 $1, %%xmm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x18, 0xD9, 0x01]),
            (b"vinserti128 $1, %%xmm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x38, 0xD9, 0x01]),
            (b"vinsertf128 $1, (%%rax), %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x18, 0x18, 0x01]),
            (b"vextractf128 $1, %%ymm2, %%xmm3", &[0xC4, 0xE3, 0x7D, 0x19, 0xD3, 0x01]),
            (b"vextracti128 $1, %%ymm2, %%xmm3", &[0xC4, 0xE3, 0x7D, 0x39, 0xD3, 0x01]),
            (b"vextractf128 $1, %%ymm2, (%%rax)", &[0xC4, 0xE3, 0x7D, 0x19, 0x10, 0x01]),
            (b"vbroadcastsd %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x19, 0xD1]),
            (b"vbroadcastsd (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x19, 0x10]),
            (b"vbroadcastf128 (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x1A, 0x10]),
            (b"vbroadcasti128 (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x5A, 0x10]),
            (b"vpblendd $1, %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE3, 0x69, 0x02, 0xD9, 0x01]),
            (b"vpblendd $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x02, 0xD9, 0x01]),
            (b"vpblendw $1, %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE3, 0x69, 0x0E, 0xD9, 0x01]),
            (b"vpblendw $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x0E, 0xD9, 0x01]),
            (b"vpclmulqdq $1, %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE3, 0x69, 0x44, 0xD9, 0x01]),
            (b"vpclmulqdq $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x44, 0xD9, 0x01]),
            (b"vaesenc %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE2, 0x69, 0xDC, 0xD9]),
            (b"vaesenc %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE2, 0x6D, 0xDC, 0xD9]),
            (b"vmovddup %%xmm1, %%xmm2", &[0xC5, 0xFB, 0x12, 0xD1]),
            (b"vmovddup %%ymm1, %%ymm2", &[0xC5, 0xFF, 0x12, 0xD1]),
            (b"vpermilps $1, %%xmm1, %%xmm2", &[0xC4, 0xE3, 0x79, 0x04, 0xD1, 0x01]),
            (b"vpermilps $1, %%ymm1, %%ymm2", &[0xC4, 0xE3, 0x7D, 0x04, 0xD1, 0x01]),
            (b"vbroadcastss %%xmm1, %%xmm2", &[0xC4, 0xE2, 0x79, 0x18, 0xD1]),
            (b"vbroadcastss %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x18, 0xD1]),
            (b"vcmpps $1, %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xE8, 0xC2, 0xD9, 0x01]),
            (b"vcmpps $1, %%ymm1, %%ymm2, %%ymm3", &[0xC5, 0xEC, 0xC2, 0xD9, 0x01]),
            (b"vpalignr $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x0F, 0xD9, 0x01]),
            (b"vgf2p8affineqb $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0xED, 0xCE, 0xD9, 0x01]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// SSE and AVX integer rows: the packed compares, `ptest`, the widening
    /// and high multiplies, the non-temporal load and the word element pair.
    #[test]
    fn sse_and_avx_integer_rows() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"pcmpgtb %%xmm1, %%xmm0", &[0x66, 0x0F, 0x64, 0xC1]),
            (b"pcmpgtb 16(%%rsi), %%xmm9", &[0x66, 0x44, 0x0F, 0x64, 0x4E, 0x10]),
            (b"pcmpgtw %%xmm3, %%xmm12", &[0x66, 0x44, 0x0F, 0x65, 0xE3]),
            (b"ptest %%xmm0, %%xmm4", &[0x66, 0x0F, 0x38, 0x17, 0xE0]),
            (b"ptest (%%rdi), %%xmm11", &[0x66, 0x44, 0x0F, 0x38, 0x17, 0x1F]),
            (b"vpcmpgtb %%xmm11, %%xmm12, %%xmm13", &[0xC4, 0x41, 0x19, 0x64, 0xEB]),
            (b"vpcmpgtb %%ymm11, %%ymm12, %%ymm13", &[0xC4, 0x41, 0x1D, 0x64, 0xEB]),
            (b"vpcmpgtw %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xE9, 0x65, 0xD9]),
            (b"vpcmpeqb %%ymm0, %%ymm1, %%ymm2", &[0xC5, 0xF5, 0x74, 0xD0]),
            (b"vpcmpeqw %%xmm0, %%xmm1, %%xmm2", &[0xC5, 0xF1, 0x75, 0xD0]),
            (b"vpmuludq %%ymm12, %%ymm8, %%ymm8", &[0xC4, 0x41, 0x3D, 0xF4, 0xC4]),
            (b"vpmuludq %%xmm5, %%xmm14, %%xmm10", &[0xC5, 0x09, 0xF4, 0xD5]),
            (b"vpmulhw %%xmm5, %%xmm14, %%xmm10", &[0xC5, 0x09, 0xE5, 0xD5]),
            (b"vptest %%xmm1, %%xmm0", &[0xC4, 0xE2, 0x79, 0x17, 0xC1]),
            (b"vptest %%ymm1, %%ymm0", &[0xC4, 0xE2, 0x7D, 0x17, 0xC1]),
            (b"vptest (%%rax), %%ymm3", &[0xC4, 0xE2, 0x7D, 0x17, 0x18]),
            (b"vmovntdqa (%%rsi), %%ymm0", &[0xC4, 0xE2, 0x7D, 0x2A, 0x06]),
            (b"vmovntdqa 32(%%rdi), %%xmm3", &[0xC4, 0xE2, 0x79, 0x2A, 0x5F, 0x20]),
            (b"vmovntdqa (%%r11), %%ymm12", &[0xC4, 0x42, 0x7D, 0x2A, 0x23]),
            // The word element pair takes the 0F map, with the general
            // register in ModRM.reg for the extract and in r/m for the insert.
            (b"pextrw $3, %%xmm0, %%eax", &[0x66, 0x0F, 0xC5, 0xC0, 0x03]),
            (b"pextrw $7, %%xmm9, %%r10d", &[0x66, 0x45, 0x0F, 0xC5, 0xD1, 0x07]),
            (b"pinsrw $2, %%eax, %%xmm3", &[0x66, 0x0F, 0xC4, 0xD8, 0x02]),
            (b"pinsrw $5, %%r11d, %%xmm12", &[0x66, 0x45, 0x0F, 0xC4, 0xE3, 0x05]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// GFNI outside AVX-512: the legacy-SSE forms (128-bit, xmm0..15) and the
    /// VEX ones (128/256-bit). The affine transforms operate on qword
    /// elements, which VEX spells as W=1 and the legacy encoding leaves
    /// implicit; the field multiply operates on bytes and takes W=0.
    #[test]
    fn gfni_ops() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"gf2p8affineqb $0x2c, %%xmm4, %%xmm5", &[0x66, 0x0F, 0x3A, 0xCE, 0xEC, 0x2C]),
            (b"gf2p8affineqb $0x00, %%xmm12, %%xmm3",
             &[0x66, 0x41, 0x0F, 0x3A, 0xCE, 0xDC, 0x00]),
            (b"gf2p8affineinvqb $0xe2, %%xmm2, %%xmm13",
             &[0x66, 0x44, 0x0F, 0x3A, 0xCF, 0xEA, 0xE2]),
            (b"gf2p8affineinvqb $0x63, %%xmm11, %%xmm14",
             &[0x66, 0x45, 0x0F, 0x3A, 0xCF, 0xF3, 0x63]),
            (b"gf2p8affineqb $0x5a, 64(%%rdi), %%xmm7",
             &[0x66, 0x0F, 0x3A, 0xCE, 0x7F, 0x40, 0x5A]),
            (b"gf2p8affineqb $0x5a, 8(%%rax,%%r13,4), %%xmm9",
             &[0x66, 0x46, 0x0F, 0x3A, 0xCE, 0x4C, 0xA8, 0x08, 0x5A]),
            (b"gf2p8affineinvqb $0xff, (%%r12), %%xmm0",
             &[0x66, 0x41, 0x0F, 0x3A, 0xCF, 0x04, 0x24, 0xFF]),
            (b"gf2p8mulb %%xmm1, %%xmm0", &[0x66, 0x0F, 0x38, 0xCF, 0xC1]),
            (b"gf2p8mulb %%xmm9, %%xmm10", &[0x66, 0x45, 0x0F, 0x38, 0xCF, 0xD1]),
            (b"gf2p8mulb 32(%%r12), %%xmm3", &[0x66, 0x41, 0x0F, 0x38, 0xCF, 0x5C, 0x24, 0x20]),
            (b"gf2p8mulb (%%rbp,%%rsi,8), %%xmm15",
             &[0x66, 0x44, 0x0F, 0x38, 0xCF, 0x7C, 0xF5, 0x00]),
            (b"vgf2p8affineqb $0x2c, %%xmm4, %%xmm15, %%xmm15",
             &[0xC4, 0x63, 0x81, 0xCE, 0xFC, 0x2C]),
            (b"vgf2p8affineinvqb $0x00, %%xmm2, %%xmm15, %%xmm15",
             &[0xC4, 0x63, 0x81, 0xCF, 0xFA, 0x00]),
            (b"vgf2p8affineqb $0x05, %%xmm1, %%xmm14, %%xmm14",
             &[0xC4, 0x63, 0x89, 0xCE, 0xF1, 0x05]),
            (b"vgf2p8affineqb $0x2c, %%ymm4, %%ymm15, %%ymm15",
             &[0xC4, 0x63, 0x85, 0xCE, 0xFC, 0x2C]),
            (b"vgf2p8affineinvqb $0xe2, %%ymm0, %%ymm13, %%ymm13",
             &[0xC4, 0x63, 0x95, 0xCF, 0xE8, 0xE2]),
            (b"vgf2p8affineqb $0x5a, 48(%%rdx), %%ymm1, %%ymm10",
             &[0xC4, 0x63, 0xF5, 0xCE, 0x52, 0x30, 0x5A]),
            (b"vgf2p8affineinvqb $0x5a, 8(%%r14,%%r13,4), %%xmm0, %%xmm15",
             &[0xC4, 0x03, 0xF9, 0xCF, 0x7C, 0xAE, 0x08, 0x5A]),
            (b"vgf2p8mulb %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE2, 0x69, 0xCF, 0xD9]),
            (b"vgf2p8mulb %%xmm11, %%xmm12, %%xmm13", &[0xC4, 0x42, 0x19, 0xCF, 0xEB]),
            (b"vgf2p8mulb %%ymm11, %%ymm12, %%ymm13", &[0xC4, 0x42, 0x1D, 0xCF, 0xEB]),
            (b"vgf2p8mulb (%%rax), %%ymm0, %%ymm15", &[0xC4, 0x62, 0x7D, 0xCF, 0x38]),
            (b"vgf2p8mulb 64(%%r12,%%rbx,2), %%ymm8, %%ymm9",
             &[0xC4, 0x42, 0x3D, 0xCF, 0x4C, 0x5C, 0x40]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// The sign-mask extracts: the general register is ModRM.reg and the
    /// vector r/m, so a high general register sets REX.R and a high vector
    /// REX.B. Bytes from `llvm-mc --triple=x86_64 --show-encoding`.
    #[test]
    fn sign_mask_rows() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"pmovmskb %%xmm0, %%eax", &[0x66, 0x0F, 0xD7, 0xC0]),
            (b"pmovmskb %%xmm14, %%r11d", &[0x66, 0x45, 0x0F, 0xD7, 0xDE]),
            (b"movmskps %%xmm3, %%ecx", &[0x0F, 0x50, 0xCB]),
            (b"movmskpd %%xmm9, %%r8d", &[0x66, 0x45, 0x0F, 0x50, 0xC1]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// The conversions between the integer and floating forms, register and
    /// memory sources, 32- and 64-bit integers, and the float-width and
    /// packed ones. A memory integer without a suffix is 32 bits.
    #[test]
    fn scalar_and_packed_conversion_rows() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"cvttsd2si %xmm1, %eax", &[0xF2, 0x0F, 0x2C, 0xC1]),
            (b"cvttsd2si %xmm9, %r10", &[0xF2, 0x4D, 0x0F, 0x2C, 0xD1]),
            (b"cvttsd2siq %xmm2, %rax", &[0xF2, 0x48, 0x0F, 0x2C, 0xC2]),
            (b"cvttsd2si (%rdi), %ecx", &[0xF2, 0x0F, 0x2C, 0x0F]),
            (b"cvttsd2si 8(%rdi), %r11", &[0xF2, 0x4C, 0x0F, 0x2C, 0x5F, 0x08]),
            (b"cvttss2si %xmm3, %edx", &[0xF3, 0x0F, 0x2C, 0xD3]),
            (b"cvttss2si (%rsi), %r12", &[0xF3, 0x4C, 0x0F, 0x2C, 0x26]),
            (b"cvtsd2si %xmm15, %esi", &[0xF2, 0x41, 0x0F, 0x2D, 0xF7]),
            (b"cvtsd2si (%rdi,%rcx,8), %rdi", &[0xF2, 0x48, 0x0F, 0x2D, 0x3C, 0xCF]),
            (b"cvtss2si %xmm4, %r13d", &[0xF3, 0x44, 0x0F, 0x2D, 0xEC]),
            (b"cvtss2si 4(%rsi), %rbx", &[0xF3, 0x48, 0x0F, 0x2D, 0x5E, 0x04]),
            (b"cvtsi2sd %eax, %xmm0", &[0xF2, 0x0F, 0x2A, 0xC0]),
            (b"cvtsi2sd %r9, %xmm10", &[0xF2, 0x4D, 0x0F, 0x2A, 0xD1]),
            (b"cvtsi2sdl (%rdx), %xmm1", &[0xF2, 0x0F, 0x2A, 0x0A]),
            (b"cvtsi2sdq (%rcx), %xmm11", &[0xF2, 0x4C, 0x0F, 0x2A, 0x19]),
            (b"cvtsi2ss %ecx, %xmm2", &[0xF3, 0x0F, 0x2A, 0xD1]),
            (b"cvtsi2ssq %rdx, %xmm3", &[0xF3, 0x48, 0x0F, 0x2A, 0xDA]),
            (b"cvtsi2ssl 4(%rdx), %xmm12", &[0xF3, 0x44, 0x0F, 0x2A, 0x62, 0x04]),
            (b"cvtsi2sd (%rax), %xmm0", &[0xF2, 0x0F, 0x2A, 0x00]),
            (b"cvtsd2ss %xmm1, %xmm2", &[0xF2, 0x0F, 0x5A, 0xD1]),
            (b"cvtss2sd (%rsi), %xmm13", &[0xF3, 0x44, 0x0F, 0x5A, 0x2E]),
            (b"cvtpd2ps %xmm3, %xmm4", &[0x66, 0x0F, 0x5A, 0xE3]),
            (b"cvtps2pd %xmm5, %xmm14", &[0x44, 0x0F, 0x5A, 0xF5]),
            (b"cvtdq2pd (%rdi), %xmm6", &[0xF3, 0x0F, 0xE6, 0x37]),
            (b"cvtpd2dq %xmm7, %xmm8", &[0xF2, 0x44, 0x0F, 0xE6, 0xC7]),
            (b"cvttpd2dq %xmm9, %xmm10", &[0x66, 0x45, 0x0F, 0xE6, 0xD1]),
        ];
        for &(src, want) in cases {
            assert_eq!(asm_bytes(src), want, "{}", String::from_utf8_lossy(src));
        }
        for bad in [
            &b"cvttsd2sil %xmm0, %rax"[..],
            b"cvtsi2sd %ax, %xmm0",
            b"cvttsd2si %xmm0, %xmm1",
        ] {
            let got = mode_asm_bytes(super::super::table::Mode::Bits64, bad);
            assert!(got.is_err(), "{}", String::from_utf8_lossy(bad));
        }
    }

    /// The rows the instruction-set database omits or spells with an explicit
    /// ModRM byte: SGX's leaf dispatch (`encls`, `enclu`, `enclv`) and the
    /// shadow-stack stores.
    #[test]
    fn sgx_and_shadow_stack_rows() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"encls", &[0x0F, 0x01, 0xCF]),
            (b"enclu", &[0x0F, 0x01, 0xD7]),
            (b"enclv", &[0x0F, 0x01, 0xC0]),
            (b"wrssd %%eax, (%%rdi)", &[0x0F, 0x38, 0xF6, 0x07]),
            (b"wrssq %%rax, 8(%%rdi)", &[0x48, 0x0F, 0x38, 0xF6, 0x47, 0x08]),
            (b"wrussd %%r10d, (%%rbx)", &[0x66, 0x44, 0x0F, 0x38, 0xF5, 0x13]),
            (b"aadd %%eax, (%%rdi)", &[0x0F, 0x38, 0xFC, 0x07]),
            (b"aand %%rax, (%%rdi)", &[0x66, 0x48, 0x0F, 0x38, 0xFC, 0x07]),
            (b"movrs (%%rsi), %%rax", &[0x48, 0x0F, 0x38, 0x8B, 0x06]),
        ];
        for (tmpl, want) in cases {
            assert_eq!(
                asm_bytes(tmpl),
                *want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// Mnemonics match without regard to case. A token that is not
    /// a mnemonic in either case stays unresolved.
    #[test]
    fn mnemonic_case_is_folded() {
        assert_eq!(asm_bytes(b"NOP"), [0x90]);
        assert_eq!(asm_bytes(b"RET"), [0xC3]);
        assert_eq!(asm_bytes(b"MOVQ %%rax, %%rbx"), [0x48, 0x89, 0xC3]);
        assert_eq!(
            asm_bytes(b"PTEST %%xmm1, %%xmm0"),
            [0x66, 0x0F, 0x38, 0x17, 0xC1]
        );
        // A direct branch to a symbol keeps that shape through the fold.
        let insns = parse_template(b"CALL .Ldo_rebalance").unwrap();
        assert_eq!(insns.len(), 1);
        assert_eq!(insns[0].sym_exprs, [String::from(".Ldo_rebalance")]);
        assert!(parse_template(b"ANNOTATE type=2").is_err());
    }

    /// `mov %seg, r/m16` (8C) and `mov r/m16, %seg` (8E). A memory operand is
    /// 16-bit by opcode, so it takes no operand-size prefix and no REX.W; a
    /// 32-bit base adds the address-size prefix, and an 8C register
    /// destination keeps the width its name spells, a 64-bit one taking the
    /// REX.W row (see `segment_register_move_spellings`). 8E takes no
    /// operand-size prefix.
    #[test]
    fn segment_register_moves() {
        let sreg = |n: u8| Concrete::Reg {
            reg: SEG_BASE + n,
            size: AsmRegSize::Word,
        };
        let gp = |reg: u8, size: AsmRegSize| Concrete::Reg { reg, size };
        let mem = |base: u8, index: Option<u8>, scale: u8, disp: i32| Concrete::Mem {
            base,
            index,
            scale,
            disp,
            size: AsmRegSize::Word,
        };
        let e = |addr: u8, ops: &[Concrete]| {
            let mut c = Vec::new();
            encode_in(
                &mut c,
                super::super::table::Mode::Bits64,
                addr,
                Mnemonic::Mov,
                Some(AsmRegSize::Word),
                ops,
            )
            .unwrap();
            c
        };
        // movw %cs, 4(%eax) / 4(%rax): the 32-bit base takes 0x67.
        assert_eq!(
            e(4, &[sreg(1), mem(0, None, 1, 4)]),
            [0x67, 0x8C, 0x48, 0x04]
        );
        assert_eq!(e(8, &[sreg(1), mem(0, None, 1, 4)]), [0x8C, 0x48, 0x04]);
        // movw %ds, 8(%r12,%rbx,4): a high base takes REX.B, not REX.W.
        assert_eq!(
            e(8, &[sreg(3), mem(12, Some(3), 4, 8)]),
            [0x41, 0x8C, 0x5C, 0x9C, 0x08]
        );
        // movw 4(%rax), %ds loads the selector.
        assert_eq!(e(8, &[mem(0, None, 1, 4), sreg(3)]), [0x8E, 0x58, 0x04]);
        // The register forms: the 8C destination width alone selects 0x66.
        let mov = |ops: &[Concrete]| enc(Mnemonic::Mov, None, ops);
        assert_eq!(mov(&[sreg(3), gp(0, AsmRegSize::Word)]), [0x66, 0x8C, 0xD8]);
        assert_eq!(mov(&[sreg(1), gp(0, AsmRegSize::Long)]), [0x8C, 0xC8]);
        // mov %ds, %rax / mov %rax, %ds: the REX.W row.
        assert_eq!(mov(&[sreg(3), gp(0, AsmRegSize::Quad)]), [0x48, 0x8C, 0xD8]);
        assert_eq!(mov(&[gp(0, AsmRegSize::Quad), sreg(3)]), [0x48, 0x8E, 0xD8]);
        // mov %ax, %ds / mov %eax, %ds: 8E reads 16 bits whatever the name.
        assert_eq!(mov(&[gp(0, AsmRegSize::Word), sreg(3)]), [0x8E, 0xD8]);
        assert_eq!(mov(&[gp(0, AsmRegSize::Long), sreg(3)]), [0x8E, 0xD8]);
        // A high GPR takes REX.B in both directions; %r8w keeps 8C's 0x66.
        assert_eq!(mov(&[sreg(4), gp(8, AsmRegSize::Quad)]), [0x49, 0x8C, 0xE0]);
        assert_eq!(mov(&[sreg(4), gp(8, AsmRegSize::Long)]), [0x41, 0x8C, 0xE0]);
        assert_eq!(
            mov(&[sreg(4), gp(8, AsmRegSize::Word)]),
            [0x66, 0x41, 0x8C, 0xE0]
        );
        assert_eq!(mov(&[gp(8, AsmRegSize::Quad), sreg(4)]), [0x49, 0x8E, 0xE0]);
        assert_eq!(mov(&[gp(8, AsmRegSize::Word), sreg(4)]), [0x41, 0x8E, 0xE0]);
    }

    /// A 32-bit base or index takes the `67` address-size prefix in 64-bit
    /// mode, ahead of the operand-size prefix and REX.
    #[test]
    fn address_size_prefix_follows_the_base_register_width() {
        let forms: &[(&[u8], &[u8])] = &[
            (b"movl 2(%eax), %ebx", &[0x67, 0x8B, 0x58, 0x02]),
            (b"movl (%eax), %ebx", &[0x67, 0x8B, 0x18]),
            (b"movl (%eax,%ecx,4), %ebx", &[0x67, 0x8B, 0x1C, 0x88]),
            (
                b"movl 8(%eax,%ecx,8), %ebx",
                &[0x67, 0x8B, 0x5C, 0xC8, 0x08],
            ),
            (b"movl 2(%r8d), %ebx", &[0x67, 0x41, 0x8B, 0x58, 0x02]),
            (b"movl (%r8d,%r9d,2), %ebx", &[0x67, 0x43, 0x8B, 0x1C, 0x48]),
            (b"movl 2(%esp), %ebx", &[0x67, 0x8B, 0x5C, 0x24, 0x02]),
            (b"movl 2(%ebp), %ebx", &[0x67, 0x8B, 0x5D, 0x02]),
            (b"movq 2(%eax), %rbx", &[0x67, 0x48, 0x8B, 0x58, 0x02]),
            (b"movw 2(%eax), %bx", &[0x67, 0x66, 0x8B, 0x58, 0x02]),
            (b"movb 2(%eax), %bl", &[0x67, 0x8A, 0x58, 0x02]),
            (b"leal 4(%eax), %ebx", &[0x67, 0x8D, 0x58, 0x04]),
            (b"addl $1, 2(%eax)", &[0x67, 0x83, 0x40, 0x02, 0x01]),
            (b"movl %ebx, 2(%eax)", &[0x67, 0x89, 0x58, 0x02]),
            (b"movl %gs:2(%eax), %ebx", &[0x65, 0x67, 0x8B, 0x58, 0x02]),
            // A 64-bit base is the mode default and takes no prefix.
            (b"movl 2(%rax), %ebx", &[0x8B, 0x58, 0x02]),
            (b"movl (%rax,%rcx,4), %ebx", &[0x8B, 0x1C, 0x88]),
        ];
        for (text, want) in forms {
            assert_eq!(
                asm_bytes(text),
                *want,
                "{}",
                core::str::from_utf8(text).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod string_and_prefix_tests {
    use super::tests::{asm_bytes, mode_asm_bytes};
    use super::*;

    /// The string primitives over every AT&T size suffix. The byte form is
    /// the bare opcode; the wider forms take `opcode + 1` under 0x66 (word)
    /// or REX.W (quad). Byte-verified against clang.
    #[test]
    fn string_primitives() {
        for (tmpl, want) in [
            ("movsb", &[0xA4][..]),
            ("movsw", &[0x66, 0xA5]),
            ("movsl", &[0xA5]),
            ("movsq", &[0x48, 0xA5]),
            ("cmpsb", &[0xA6]),
            ("cmpsw", &[0x66, 0xA7]),
            ("cmpsl", &[0xA7]),
            ("cmpsq", &[0x48, 0xA7]),
            ("stosb", &[0xAA]),
            ("stosw", &[0x66, 0xAB]),
            ("stosl", &[0xAB]),
            ("stosq", &[0x48, 0xAB]),
            ("lodsb", &[0xAC]),
            ("lodsw", &[0x66, 0xAD]),
            ("lodsl", &[0xAD]),
            ("lodsq", &[0x48, 0xAD]),
            ("scasb", &[0xAE]),
            ("scasw", &[0x66, 0xAF]),
            ("scasl", &[0xAF]),
            ("scasq", &[0x48, 0xAF]),
        ] {
            assert_eq!(asm_bytes(tmpl.as_bytes()), want, "{tmpl}");
        }
    }

    /// The string port-I/O primitives over their AT&T size suffixes, plain and
    /// under `rep`. Byte and dword are the bare opcode; the word form takes
    /// `opcode + 1` under 0x66. There is no 64-bit form (port width is at most
    /// 32 bits). Byte-verified against clang.
    #[test]
    fn string_io_primitives() {
        for (tmpl, want) in [
            ("insb", &[0x6C][..]),
            ("insw", &[0x66, 0x6D]),
            ("insl", &[0x6D]),
            ("outsb", &[0x6E]),
            ("outsw", &[0x66, 0x6F]),
            ("outsl", &[0x6F]),
            ("rep insb", &[0xF3, 0x6C]),
            ("rep insw", &[0xF3, 0x66, 0x6D]),
            ("rep insl", &[0xF3, 0x6D]),
            ("rep outsb", &[0xF3, 0x6E]),
            ("rep outsw", &[0xF3, 0x66, 0x6F]),
            ("rep outsl", &[0xF3, 0x6F]),
        ] {
            assert_eq!(asm_bytes(tmpl.as_bytes()), want, "{tmpl}");
        }
        assert_eq!(split_mnemonic("insq"), None);
        assert_eq!(split_mnemonic("outsq"), None);
    }

    /// A prefix stands alone as a statement or leads its instruction on the
    /// same statement; either way the prefix byte comes first, before the
    /// operand-size prefix the instruction emits. Byte-verified against
    /// clang (`rep stosw` is `f3 66 ab`, not `66 f3 ab`).
    #[test]
    fn prefixes_compose_with_the_next_instruction() {
        assert_eq!(asm_bytes(b"repe; cmpsb"), [0xF3, 0xA6]);
        assert_eq!(asm_bytes(b"repe cmpsb"), [0xF3, 0xA6]);
        assert_eq!(asm_bytes(b"rep; stosl"), [0xF3, 0xAB]);
        assert_eq!(asm_bytes(b"rep stosw"), [0xF3, 0x66, 0xAB]);
        assert_eq!(asm_bytes(b"repz cmpsb"), [0xF3, 0xA6]);
        assert_eq!(asm_bytes(b"repne scasb"), [0xF2, 0xAE]);
        assert_eq!(asm_bytes(b"repnz scasb"), [0xF2, 0xAE]);
        assert_eq!(asm_bytes(b"rep movsq"), [0xF3, 0x48, 0xA5]);
        // `lock` is the same mechanism and keeps its standalone form.
        assert_eq!(asm_bytes(b"lock; stosb"), [0xF0, 0xAA]);
    }

    /// The packed-double moves in their register, load and store forms, the
    /// x87 constant loads, and the x87 loads and stores of each memory width,
    /// against llvm-mc 22.1.8.
    #[test]
    fn packed_double_moves_and_x87_constants_and_widths() {
        #[rustfmt::skip]
        let cases: &[(&[u8], &[u8])] = &[
            (b"movapd %xmm1, %xmm2", &[0x66, 0x0F, 0x28, 0xD1]),
            (b"movapd %xmm9, %xmm3", &[0x66, 0x41, 0x0F, 0x28, 0xD9]),
            (b"movapd %xmm1, %xmm12", &[0x66, 0x44, 0x0F, 0x28, 0xE1]),
            (b"movapd (%rax), %xmm3", &[0x66, 0x0F, 0x28, 0x18]),
            (b"movapd 16(%rbx,%rcx,8), %xmm9", &[0x66, 0x44, 0x0F, 0x28, 0x4C, 0xCB, 0x10]),
            (b"movapd %xmm3, (%rax)", &[0x66, 0x0F, 0x29, 0x18]),
            (b"movapd %xmm12, -8(%rsp)", &[0x66, 0x44, 0x0F, 0x29, 0x64, 0x24, 0xF8]),
            (b"movupd %xmm1, %xmm2", &[0x66, 0x0F, 0x10, 0xD1]),
            (b"movupd %xmm9, %xmm3", &[0x66, 0x41, 0x0F, 0x10, 0xD9]),
            (b"movupd %xmm1, %xmm12", &[0x66, 0x44, 0x0F, 0x10, 0xE1]),
            (b"movupd (%rax), %xmm3", &[0x66, 0x0F, 0x10, 0x18]),
            (b"movupd 16(%rbx,%rcx,8), %xmm9", &[0x66, 0x44, 0x0F, 0x10, 0x4C, 0xCB, 0x10]),
            (b"movupd %xmm3, (%rax)", &[0x66, 0x0F, 0x11, 0x18]),
            (b"movupd %xmm12, -8(%rsp)", &[0x66, 0x44, 0x0F, 0x11, 0x64, 0x24, 0xF8]),
            (b"fld1", &[0xD9, 0xE8]),
            (b"fldl2t", &[0xD9, 0xE9]),
            (b"fldl2e", &[0xD9, 0xEA]),
            (b"fldpi", &[0xD9, 0xEB]),
            (b"fldlg2", &[0xD9, 0xEC]),
            (b"fldln2", &[0xD9, 0xED]),
            (b"fldz", &[0xD9, 0xEE]),
            (b"flds (%rax)", &[0xD9, 0x00]),
            (b"flds 4(%r9)", &[0x41, 0xD9, 0x41, 0x04]),
            (b"fsts (%rax)", &[0xD9, 0x10]),
            (b"fsts -4(%rsp)", &[0xD9, 0x54, 0x24, 0xFC]),
            (b"fstps (%rax)", &[0xD9, 0x18]),
            (b"fstps (%r13)", &[0x41, 0xD9, 0x5D, 0x00]),
            (b"fstl (%rax)", &[0xDD, 0x10]),
            (b"fstl 8(%rdi,%rdx,4)", &[0xDD, 0x54, 0x97, 0x08]),
            (b"fldt (%rax)", &[0xDB, 0x28]),
            (b"fldt 8(%rbx)", &[0xDB, 0x6B, 0x08]),
            (b"fldt (%r14)", &[0x41, 0xDB, 0x2E]),
            (b"fldt -16(%rsp)", &[0xDB, 0x6C, 0x24, 0xF0]),
            (b"fstpt (%rax)", &[0xDB, 0x38]),
            (b"fstpt 16(%rsp)", &[0xDB, 0x7C, 0x24, 0x10]),
            (b"fstpt (%r12)", &[0x41, 0xDB, 0x3C, 0x24]),
            (b"fstpt 0x1234(%rbx,%rsi,2)", &[0xDB, 0xBC, 0x73, 0x34, 0x12, 0x00, 0x00]),
        ];
        for &(src, want) in cases {
            assert_eq!(asm_bytes(src), want, "{}", String::from_utf8_lossy(src));
        }
    }

    /// `fninit` and the x87 / far-call memory forms. Byte-verified against
    /// clang.
    #[test]
    fn fninit_and_memory_extension_forms() {
        assert_eq!(asm_bytes(b"fninit"), [0xDB, 0xE3]);
        assert_eq!(asm_bytes(b"fnstsw (%rax)"), [0xDD, 0x38]);
        assert_eq!(asm_bytes(b"fnstcw (%rax)"), [0xD9, 0x38]);
        assert_eq!(asm_bytes(b"fnstsw 8(%rbx)"), [0xDD, 0x7B, 0x08]);
        assert_eq!(asm_bytes(b"lcallw *(%rax)"), [0x66, 0xFF, 0x18]);
        assert_eq!(asm_bytes(b"lcallw *8(%rbx)"), [0x66, 0xFF, 0x5B, 0x08]);
        assert_eq!(asm_bytes(b"lcall *(%rax)"), [0xFF, 0x18]);
        assert_eq!(asm_bytes(b"lcalll *(%rax)"), [0xFF, 0x18]);
        // The `q` spelling is LLVM's, which its disassembler also prints;
        // `rex.W lcall` is the same encoding with the prefix written. Both are
        // accepted.
        assert_eq!(asm_bytes(b"lcallq *(%rax)"), [0x48, 0xFF, 0x18]);
        assert_eq!(asm_bytes(b"rex.W lcall *(%rax)"), [0x48, 0xFF, 0x18]);
        // x87 load / store-and-pop of a 64-bit float (DD /0, DD /3).
        assert_eq!(asm_bytes(b"fldl (%rax)"), [0xDD, 0x00]);
        assert_eq!(asm_bytes(b"fldl 8(%rbx)"), [0xDD, 0x43, 0x08]);
        assert_eq!(asm_bytes(b"fldl (%r14)"), [0x41, 0xDD, 0x06]);
        assert_eq!(asm_bytes(b"fstpl (%rax)"), [0xDD, 0x18]);
        assert_eq!(asm_bytes(b"fstpl 8(%rbx)"), [0xDD, 0x5B, 0x08]);
        assert_eq!(asm_bytes(b"fstpl (%r14)"), [0x41, 0xDD, 0x1E]);
        // Far indirect jump (FF /5); the AT&T suffix sets the operand size.
        // `ljmpq` is LLVM's spelling of the 64-bit offset form, kept beside
        // `rex.W ljmp`.
        assert_eq!(asm_bytes(b"ljmpl *(%rax)"), [0xFF, 0x28]);
        assert_eq!(asm_bytes(b"ljmpq *(%rax)"), [0x48, 0xFF, 0x28]);
        assert_eq!(asm_bytes(b"rex.W ljmp *(%rax)"), [0x48, 0xFF, 0x28]);
        assert_eq!(asm_bytes(b"ljmpl *(%r13)"), [0x41, 0xFF, 0x6D, 0x00]);
        assert_eq!(asm_bytes(b"ljmpw *(%rax)"), [0x66, 0xFF, 0x28]);
    }

    /// The `rex[.WRXB]` prefix. Leading an instruction on one statement its
    /// bits merge into that instruction's own REX byte; a statement of its
    /// own deposits the byte and the next instruction encodes independently.
    /// The letters name the bits in W, R, X, B order.
    #[test]
    fn rex_prefix_forms_assemble() {
        assert_eq!(asm_bytes(b"rex.W ljmp *(%rax)"), [0x48, 0xFF, 0x28]);
        // The prefix's B joins the instruction's own REX, so one byte
        // carries both and the operand register is extended.
        assert_eq!(asm_bytes(b"rex.WB ljmp *(%rax)"), [0x49, 0xFF, 0x28]);
        assert_eq!(asm_bytes(b"rex.W ljmp *(%r13)"), [0x49, 0xFF, 0x6D, 0x00]);
        assert_eq!(asm_bytes(b"rex ljmp *(%rax)"), [0x40, 0xFF, 0x28]);
        assert_eq!(asm_bytes(b"rex.R ljmp *(%rax)"), [0x44, 0xFF, 0x28]);
        assert_eq!(asm_bytes(b"rex.W nop"), [0x48, 0x90]);
        assert_eq!(asm_bytes(b"rex.wb nop"), [0x49, 0x90]);
        // Standalone, and so unmerged: the `ljmp` keeps its own REX.B.
        assert_eq!(
            asm_bytes(b"rex.W; ljmp *(%r13)"),
            [0x48, 0x41, 0xFF, 0x6D, 0x00]
        );
        // The prefix rides behind the mandatory and size prefixes, where the
        // instruction's own REX sits.
        assert_eq!(
            asm_bytes(b"rex.B movsd (%rax), %xmm0"),
            [0xF2, 0x41, 0x0F, 0x10, 0x00]
        );
        // Letters out of order name no prefix.
        assert!(split_mnemonic("rex.BW").is_none());
        assert!(split_mnemonic("rex.WW").is_none());
        assert!(split_mnemonic("rex.").is_none());
    }

    /// Register forms whose operand size is 64-bit by opcode in long mode:
    /// no REX.W, a REX only for the register extensions.
    #[test]
    fn fixed_64_bit_forms_take_no_rex_w() {
        assert_eq!(
            asm_bytes(b"urdmsr %rcx, %rax"),
            [0xF2, 0x0F, 0x38, 0xF8, 0xC8]
        );
        assert_eq!(
            asm_bytes(b"uwrmsr %rcx, %rax"),
            [0xF3, 0x0F, 0x38, 0xF8, 0xC1]
        );
        assert_eq!(
            asm_bytes(b"urdmsr %rbx, %r8"),
            [0xF2, 0x41, 0x0F, 0x38, 0xF8, 0xD8]
        );
        assert_eq!(
            asm_bytes(b"uwrmsr %rbx, %r8"),
            [0xF3, 0x44, 0x0F, 0x38, 0xF8, 0xC3]
        );
        assert_eq!(asm_bytes(b"rdpid %rax"), [0xF3, 0x0F, 0xC7, 0xF8]);
        assert_eq!(asm_bytes(b"rdpid %r8"), [0xF3, 0x41, 0x0F, 0xC7, 0xF8]);
        assert_eq!(asm_bytes(b"senduipi %rax"), [0xF3, 0x0F, 0xC7, 0xF0]);
        assert_eq!(asm_bytes(b"senduipi %r8"), [0xF3, 0x41, 0x0F, 0xC7, 0xF0]);
        assert_eq!(asm_bytes(b"vmread %rax, %rbx"), [0x0F, 0x78, 0xC3]);
        assert_eq!(asm_bytes(b"vmread %r8, (%rbx)"), [0x44, 0x0F, 0x78, 0x03]);
        assert_eq!(asm_bytes(b"vmwrite %rbx, %rax"), [0x0F, 0x79, 0xC3]);
        assert_eq!(asm_bytes(b"vmwrite (%rbx), %r8"), [0x44, 0x0F, 0x79, 0x03]);
        // A 64-bit register operand the database spells without `REX.W`
        // still takes it from the operand width.
        assert_eq!(
            asm_bytes(b"andq $0x7fffffff, %rax"),
            [0x48, 0x25, 0xFF, 0xFF, 0xFF, 0x7F]
        );
        assert_eq!(
            asm_bytes(b"andq $0x7fffffff, %rbx"),
            [0x48, 0x81, 0xE3, 0xFF, 0xFF, 0xFF, 0x7F]
        );
    }

    /// `push $imm`: the `6A` byte is sign-extended to the operand size, so it
    /// carries only a value that fits a signed byte; the rest take the `68`
    /// operand-width form.
    #[test]
    fn push_immediate_forms_assemble() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        #[rustfmt::skip]
        let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
            (Bits32, b"pushl $128",  &[0x68, 0x80, 0x00, 0x00, 0x00]),
            (Bits32, b"pushl $255",  &[0x68, 0xFF, 0x00, 0x00, 0x00]),
            (Bits32, b"pushl $127",  &[0x6A, 0x7F]),
            (Bits32, b"pushl $-128", &[0x6A, 0x80]),
            (Bits32, b"pushl $-129", &[0x68, 0x7F, 0xFF, 0xFF, 0xFF]),
            (Bits32, b"pushl $256",  &[0x68, 0x00, 0x01, 0x00, 0x00]),
            (Bits16, b"pushw $128",  &[0x68, 0x80, 0x00]),
            (Bits16, b"pushw $0xff", &[0x68, 0xFF, 0x00]),
            (Bits16, b"pushw $127",  &[0x6A, 0x7F]),
            (Bits16, b"pushw $-128", &[0x6A, 0x80]),
            (Bits16, b"pushw $-129", &[0x68, 0x7F, 0xFF]),
            (Bits64, b"pushw $128",  &[0x66, 0x68, 0x80, 0x00]),
            (Bits64, b"pushw $0xff", &[0x66, 0x68, 0xFF, 0x00]),
            (Bits64, b"pushq $128",  &[0x68, 0x80, 0x00, 0x00, 0x00]),
            (Bits64, b"pushq $255",  &[0x68, 0xFF, 0x00, 0x00, 0x00]),
            (Bits64, b"pushq $127",  &[0x6A, 0x7F]),
            (Bits64, b"pushq $-128", &[0x6A, 0x80]),
            (Bits64, b"pushq $-129", &[0x68, 0x7F, 0xFF, 0xFF, 0xFF]),
        ];
        for (mode, tmpl, want) in cases {
            assert_eq!(
                mode_asm_bytes(*mode, tmpl).unwrap().as_slice(),
                *want,
                "{mode:?} {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// The 16-bit descriptor fields. A selector store (`sldt`, `str`, `smsw`)
    /// is sized by its destination; a selector read (`lldt`, `ltr`, `verr`,
    /// `verw`) and the `lar` / `lsl` source name the same field at any
    /// register width, the `lar` / `lsl` destination picking the row. None
    /// takes the operand-size prefix outside the 16-bit spelling, and an AT&T
    /// size suffix names the operand as written.
    ///
    /// A 64-bit spelling takes the REX.W row the SDM gives it. Without REX.W
    /// (`str %rax` as `0f 00 c8`, `lsl %rbx, %rbx` as `0f 03 db`) the
    /// instruction stores the same zero-extended field. Taking the SDM row is
    /// what keeps one instruction to one encoding: without it
    /// `lsl %ebx, %rbx` and `lsl %rbx, %rbx` differ by the prefix.
    #[test]
    fn descriptor_field_spellings() {
        for (tmpl, want) in [
            (&b"sldt %bx"[..], &[0x66, 0x0F, 0x00, 0xC3][..]),
            (b"sldt %r9w", &[0x66, 0x41, 0x0F, 0x00, 0xC1][..]),
            (b"sldt %ebx", &[0x0F, 0x00, 0xC3][..]),
            (b"sldt %r9d", &[0x41, 0x0F, 0x00, 0xC1][..]),
            (b"sldt %rbx", &[0x48, 0x0F, 0x00, 0xC3][..]),
            (b"sldt %r9", &[0x49, 0x0F, 0x00, 0xC1][..]),
            (b"sldt (%rbx)", &[0x0F, 0x00, 0x03][..]),
            (b"sldtw %bx", &[0x66, 0x0F, 0x00, 0xC3][..]),
            (b"sldtl %ebx", &[0x0F, 0x00, 0xC3][..]),
            (b"sldtq %rbx", &[0x48, 0x0F, 0x00, 0xC3][..]),
            (b"str %bx", &[0x66, 0x0F, 0x00, 0xCB][..]),
            (b"str %r9w", &[0x66, 0x41, 0x0F, 0x00, 0xC9][..]),
            (b"str %ebx", &[0x0F, 0x00, 0xCB][..]),
            (b"str %r9d", &[0x41, 0x0F, 0x00, 0xC9][..]),
            (b"str %rax", &[0x48, 0x0F, 0x00, 0xC8][..]),
            (b"str %r8", &[0x49, 0x0F, 0x00, 0xC8][..]),
            (b"str %r8d", &[0x41, 0x0F, 0x00, 0xC8][..]),
            (b"str %rbx", &[0x48, 0x0F, 0x00, 0xCB][..]),
            (b"str %r9", &[0x49, 0x0F, 0x00, 0xC9][..]),
            (b"str (%rbx)", &[0x0F, 0x00, 0x0B][..]),
            (b"strw %bx", &[0x66, 0x0F, 0x00, 0xCB][..]),
            (b"strl %ebx", &[0x0F, 0x00, 0xCB][..]),
            (b"strq %rbx", &[0x48, 0x0F, 0x00, 0xCB][..]),
            (b"smsw %bx", &[0x66, 0x0F, 0x01, 0xE3][..]),
            (b"smsw %r9w", &[0x66, 0x41, 0x0F, 0x01, 0xE1][..]),
            (b"smsw %ebx", &[0x0F, 0x01, 0xE3][..]),
            (b"smsw %r9d", &[0x41, 0x0F, 0x01, 0xE1][..]),
            (b"smsw %rax", &[0x48, 0x0F, 0x01, 0xE0][..]),
            (b"smsw %rbx", &[0x48, 0x0F, 0x01, 0xE3][..]),
            (b"smsw %r9", &[0x49, 0x0F, 0x01, 0xE1][..]),
            (b"smsw (%rbx)", &[0x0F, 0x01, 0x23][..]),
            (b"smsww %bx", &[0x66, 0x0F, 0x01, 0xE3][..]),
            (b"smswl %ebx", &[0x0F, 0x01, 0xE3][..]),
            (b"smswq %rbx", &[0x48, 0x0F, 0x01, 0xE3][..]),
            (b"lldt %bx", &[0x0F, 0x00, 0xD3][..]),
            (b"lldt %r9w", &[0x41, 0x0F, 0x00, 0xD1][..]),
            (b"lldt %ebx", &[0x0F, 0x00, 0xD3][..]),
            (b"lldt %r9d", &[0x41, 0x0F, 0x00, 0xD1][..]),
            (b"lldt %rbx", &[0x0F, 0x00, 0xD3][..]),
            (b"lldt %r9", &[0x41, 0x0F, 0x00, 0xD1][..]),
            (b"lldt (%rbx)", &[0x0F, 0x00, 0x13][..]),
            (b"lldtw %bx", &[0x0F, 0x00, 0xD3][..]),
            (b"lldtl %ebx", &[0x0F, 0x00, 0xD3][..]),
            (b"lldtq %rbx", &[0x0F, 0x00, 0xD3][..]),
            (b"ltr %bx", &[0x0F, 0x00, 0xDB][..]),
            (b"ltr %r9w", &[0x41, 0x0F, 0x00, 0xD9][..]),
            (b"ltr %ebx", &[0x0F, 0x00, 0xDB][..]),
            (b"ltr %r9d", &[0x41, 0x0F, 0x00, 0xD9][..]),
            (b"ltr %rbx", &[0x0F, 0x00, 0xDB][..]),
            (b"ltr %r9", &[0x41, 0x0F, 0x00, 0xD9][..]),
            (b"ltr (%rbx)", &[0x0F, 0x00, 0x1B][..]),
            (b"ltrw %bx", &[0x0F, 0x00, 0xDB][..]),
            (b"ltrl %ebx", &[0x0F, 0x00, 0xDB][..]),
            (b"ltrq %rbx", &[0x0F, 0x00, 0xDB][..]),
            (b"verr %bx", &[0x0F, 0x00, 0xE3][..]),
            (b"verr %r9w", &[0x41, 0x0F, 0x00, 0xE1][..]),
            (b"verr %ebx", &[0x0F, 0x00, 0xE3][..]),
            (b"verr %r9d", &[0x41, 0x0F, 0x00, 0xE1][..]),
            (b"verr %rbx", &[0x0F, 0x00, 0xE3][..]),
            (b"verr %r9", &[0x41, 0x0F, 0x00, 0xE1][..]),
            (b"verr (%rbx)", &[0x0F, 0x00, 0x23][..]),
            (b"verrw %bx", &[0x0F, 0x00, 0xE3][..]),
            (b"verrl %ebx", &[0x0F, 0x00, 0xE3][..]),
            (b"verrq %rbx", &[0x0F, 0x00, 0xE3][..]),
            (b"verw %bx", &[0x0F, 0x00, 0xEB][..]),
            (b"verw %bp", &[0x0F, 0x00, 0xED][..]),
            (b"verw %r9w", &[0x41, 0x0F, 0x00, 0xE9][..]),
            (b"verw %ebx", &[0x0F, 0x00, 0xEB][..]),
            (b"verw %r9d", &[0x41, 0x0F, 0x00, 0xE9][..]),
            (b"verw %rbx", &[0x0F, 0x00, 0xEB][..]),
            (b"verw %r9", &[0x41, 0x0F, 0x00, 0xE9][..]),
            (b"verw (%rbx)", &[0x0F, 0x00, 0x2B][..]),
            (b"verwl %ebx", &[0x0F, 0x00, 0xEB][..]),
            (b"verwq %rbx", &[0x0F, 0x00, 0xEB][..]),
            (b"lmsw %bx", &[0x0F, 0x01, 0xF3][..]),
            (b"lmsw %r9w", &[0x41, 0x0F, 0x01, 0xF1][..]),
            (b"lmsw (%rbx)", &[0x0F, 0x01, 0x33][..]),
            (b"lmsww %bx", &[0x0F, 0x01, 0xF3][..]),
            (b"lar %bx, %bx", &[0x66, 0x0F, 0x02, 0xDB][..]),
            (b"lar %r9w, %bx", &[0x66, 0x41, 0x0F, 0x02, 0xD9][..]),
            (b"lar %ebx, %bx", &[0x66, 0x0F, 0x02, 0xDB][..]),
            (b"lar %rbx, %bx", &[0x66, 0x0F, 0x02, 0xDB][..]),
            (b"lar %bx, %eax", &[0x0F, 0x02, 0xC3][..]),
            (b"lar %ebx, %eax", &[0x0F, 0x02, 0xC3][..]),
            (b"lar %rbx, %eax", &[0x0F, 0x02, 0xC3][..]),
            (b"lar %r9d, %eax", &[0x41, 0x0F, 0x02, 0xC1][..]),
            (b"lar %bx, %rbx", &[0x48, 0x0F, 0x02, 0xDB][..]),
            (b"lar %ebx, %rbx", &[0x48, 0x0F, 0x02, 0xDB][..]),
            (b"lar %rbx, %rbx", &[0x48, 0x0F, 0x02, 0xDB][..]),
            (b"lar %r9w, %rbx", &[0x49, 0x0F, 0x02, 0xD9][..]),
            (b"lar %r9d, %rbx", &[0x49, 0x0F, 0x02, 0xD9][..]),
            (b"lar %r9, %rbx", &[0x49, 0x0F, 0x02, 0xD9][..]),
            (b"lar (%rbx), %bx", &[0x66, 0x0F, 0x02, 0x1B][..]),
            (b"lar (%rbx), %ebx", &[0x0F, 0x02, 0x1B][..]),
            (b"lar (%rbx), %rbx", &[0x48, 0x0F, 0x02, 0x1B][..]),
            (b"lsl %bx, %bx", &[0x66, 0x0F, 0x03, 0xDB][..]),
            (b"lsl %r9w, %bx", &[0x66, 0x41, 0x0F, 0x03, 0xD9][..]),
            (b"lsl %ebx, %bx", &[0x66, 0x0F, 0x03, 0xDB][..]),
            (b"lsl %rbx, %bx", &[0x66, 0x0F, 0x03, 0xDB][..]),
            (b"lsl %bx, %eax", &[0x0F, 0x03, 0xC3][..]),
            (b"lsl %ebx, %eax", &[0x0F, 0x03, 0xC3][..]),
            (b"lsl %rbx, %eax", &[0x0F, 0x03, 0xC3][..]),
            (b"lsl %r9d, %eax", &[0x41, 0x0F, 0x03, 0xC1][..]),
            (b"lsl %bx, %rbx", &[0x48, 0x0F, 0x03, 0xDB][..]),
            (b"lsl %ebx, %rbx", &[0x48, 0x0F, 0x03, 0xDB][..]),
            (b"lsl %rbx, %rbx", &[0x48, 0x0F, 0x03, 0xDB][..]),
            (b"lsl %r9w, %rbx", &[0x49, 0x0F, 0x03, 0xD9][..]),
            (b"lsl %r9d, %rbx", &[0x49, 0x0F, 0x03, 0xD9][..]),
            (b"lsl %r9, %rbx", &[0x49, 0x0F, 0x03, 0xD9][..]),
            (b"lsl (%rbx), %bx", &[0x66, 0x0F, 0x03, 0x1B][..]),
            (b"lsl (%rbx), %ebx", &[0x0F, 0x03, 0x1B][..]),
            (b"lsl (%rbx), %rbx", &[0x48, 0x0F, 0x03, 0x1B][..]),
        ] {
            assert_eq!(
                asm_bytes(tmpl),
                want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// Rejected spellings of the same fields: a byte register is narrower
    /// than the field, `lmsw` admits no wider spelling than the `r/m16` the
    /// SDM gives it, and a size suffix that does not name the operand as
    /// written selects no form.
    #[test]
    fn descriptor_field_spellings_rejected() {
        for tmpl in [
            &b"lldt %bl"[..],
            b"ltr %bl",
            b"verr %bl",
            b"verw %bl",
            b"lmsw %ebx",
            b"lmsw %rbx",
            b"sldtw %ebx",
            b"sldtl %bx",
            b"sldtq %ebx",
            b"strl %rbx",
            b"smsww %rbx",
            b"lldtl %bx",
            b"lldtw %ebx",
            b"verrw %rbx",
            b"sldtl (%rbx)",
            b"lldtq (%rbx)",
        ] {
            assert!(
                mode_asm_bytes(super::super::table::Mode::Bits64, tmpl).is_err(),
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// The descriptor-table ops address a pseudo-descriptor -- a 16-bit limit
    /// followed by a base whose width is the operation size -- so the AT&T
    /// size suffix names that base. Long mode has only the `m16&64` row, and
    /// the other modes the `m16&16` and `m16&32` ones, whichever of the two
    /// is not the mode default taking the operand-size prefix.
    #[test]
    fn pseudo_descriptor_spellings() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        for (mode, tmpl, want) in [
            (Bits64, &b"sgdt (%rbx)"[..], &[0x0F, 0x01, 0x03][..]),
            (Bits64, b"sgdtq (%rbx)", &[0x0F, 0x01, 0x03][..]),
            (Bits64, b"sidt (%rbx)", &[0x0F, 0x01, 0x0B][..]),
            (Bits64, b"sidtq (%rbx)", &[0x0F, 0x01, 0x0B][..]),
            (Bits64, b"lgdt (%rbx)", &[0x0F, 0x01, 0x13][..]),
            (Bits64, b"lgdtq (%rbx)", &[0x0F, 0x01, 0x13][..]),
            (Bits64, b"lidt (%rbx)", &[0x0F, 0x01, 0x1B][..]),
            (Bits64, b"lidtq (%rbx)", &[0x0F, 0x01, 0x1B][..]),
            (Bits64, b"sgdt 8(%r13)", &[0x41, 0x0F, 0x01, 0x45, 0x08][..]),
            (
                Bits64,
                b"sgdtq 8(%r13)",
                &[0x41, 0x0F, 0x01, 0x45, 0x08][..],
            ),
            (Bits64, b"lidt 8(%r13)", &[0x41, 0x0F, 0x01, 0x5D, 0x08][..]),
            (Bits32, b"sgdt (%ebx)", &[0x0F, 0x01, 0x03][..]),
            (Bits32, b"sgdtl (%ebx)", &[0x0F, 0x01, 0x03][..]),
            (Bits32, b"sgdtw (%ebx)", &[0x66, 0x0F, 0x01, 0x03][..]),
            (Bits32, b"sidt (%ebx)", &[0x0F, 0x01, 0x0B][..]),
            (Bits32, b"sidtl (%ebx)", &[0x0F, 0x01, 0x0B][..]),
            (Bits32, b"sidtw (%ebx)", &[0x66, 0x0F, 0x01, 0x0B][..]),
            (Bits32, b"lgdt (%ebx)", &[0x0F, 0x01, 0x13][..]),
            (Bits32, b"lgdtl (%ebx)", &[0x0F, 0x01, 0x13][..]),
            (Bits32, b"lgdtw (%ebx)", &[0x66, 0x0F, 0x01, 0x13][..]),
            (Bits32, b"lidt (%ebx)", &[0x0F, 0x01, 0x1B][..]),
            (Bits32, b"lidtl (%ebx)", &[0x0F, 0x01, 0x1B][..]),
            (Bits32, b"lidtw (%ebx)", &[0x66, 0x0F, 0x01, 0x1B][..]),
            (Bits32, b"sgdt 8(%ebp)", &[0x0F, 0x01, 0x45, 0x08][..]),
            (
                Bits32,
                b"sgdtw 8(%ebp)",
                &[0x66, 0x0F, 0x01, 0x45, 0x08][..],
            ),
            (Bits16, b"sgdt (%bx)", &[0x0F, 0x01, 0x07][..]),
            (Bits16, b"sgdtw (%bx)", &[0x0F, 0x01, 0x07][..]),
            (Bits16, b"sgdtl (%bx)", &[0x66, 0x0F, 0x01, 0x07][..]),
            (Bits16, b"sidt (%bx)", &[0x0F, 0x01, 0x0F][..]),
            (Bits16, b"sidtw (%bx)", &[0x0F, 0x01, 0x0F][..]),
            (Bits16, b"sidtl (%bx)", &[0x66, 0x0F, 0x01, 0x0F][..]),
            (Bits16, b"lgdt (%bx)", &[0x0F, 0x01, 0x17][..]),
            (Bits16, b"lgdtw (%bx)", &[0x0F, 0x01, 0x17][..]),
            (Bits16, b"lgdtl (%bx)", &[0x66, 0x0F, 0x01, 0x17][..]),
            (Bits16, b"lidt (%bx)", &[0x0F, 0x01, 0x1F][..]),
            (Bits16, b"lidtw (%bx)", &[0x0F, 0x01, 0x1F][..]),
            (Bits16, b"lidtl (%bx)", &[0x66, 0x0F, 0x01, 0x1F][..]),
            (Bits16, b"sgdt 8(%bp)", &[0x0F, 0x01, 0x46, 0x08][..]),
            (Bits16, b"sgdtl 8(%bp)", &[0x66, 0x0F, 0x01, 0x46, 0x08][..]),
        ] {
            assert_eq!(
                mode_asm_bytes(mode, tmpl).unwrap(),
                want,
                "{mode:?} {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// Size suffixes naming a pseudo-descriptor base the mode has no row for.
    /// Long mode has no `m16&16` or `m16&32` row and the other modes no
    /// `m16&64` one, so all of these are rejected.
    #[test]
    fn pseudo_descriptor_spellings_rejected() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        for (mode, tmpl) in [
            (Bits64, &b"sgdtw (%rbx)"[..]),
            (Bits64, b"sgdtl (%rbx)"),
            (Bits64, b"sidtw (%rbx)"),
            (Bits64, b"sidtl (%rbx)"),
            (Bits64, b"lgdtw (%rbx)"),
            (Bits64, b"lgdtl (%rbx)"),
            (Bits64, b"lidtw (%rbx)"),
            (Bits64, b"lidtl (%rbx)"),
            (Bits64, b"sgdtl 8(%r13)"),
            (Bits64, b"sgdtb (%rbx)"),
            (Bits32, b"sgdtq (%ebx)"),
            (Bits32, b"sidtq (%ebx)"),
            (Bits32, b"lgdtq (%ebx)"),
            (Bits32, b"lidtq (%ebx)"),
            (Bits32, b"sgdtb (%ebx)"),
            (Bits16, b"sgdtq (%bx)"),
            (Bits16, b"sidtq (%bx)"),
            (Bits16, b"lgdtq (%bx)"),
            (Bits16, b"lidtq (%bx)"),
            (Bits16, b"sgdtb (%bx)"),
        ] {
            assert!(
                mode_asm_bytes(mode, tmpl).is_err(),
                "{mode:?} {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// The segment-register moves over every segment register, every general
    /// register width and both memory shapes. `8C` stores a selector, `8E`
    /// loads one; the 16-bit register spelling takes the operand-size prefix
    /// on the store alone, and the 64-bit one the REX.W row the SDM gives
    /// both (`REX.W + 8C /r`, `REX.W + 8E /r`). A memory operand is `m16` in
    /// either row and takes neither prefix.
    ///
    /// An AT&T size suffix names the operand as written: a register's own
    /// width, or the 16 bits both rows give the memory form.
    ///
    /// A 64-bit spelling takes the REX.W row the SDM gives it, as in the
    /// `0F 00` / `0F 02` / `0F 03` descriptor-field group whose 64-bit rows
    /// `descriptor_field_spellings` pins. The encoding without REX.W moves the
    /// same 16 bits and zero-fills the rest of the destination.
    #[test]
    fn segment_register_move_spellings() {
        for (tmpl, want) in [
            (&b"mov %ds, %ax"[..], &[0x66, 0x8C, 0xD8][..]),
            (b"movw %ds, %ax", &[0x66, 0x8C, 0xD8][..]),
            (b"mov %ds, %eax", &[0x8C, 0xD8][..]),
            (b"movl %ds, %eax", &[0x8C, 0xD8][..]),
            (b"mov %ds, %rax", &[0x48, 0x8C, 0xD8][..]),
            (b"movq %ds, %rax", &[0x48, 0x8C, 0xD8][..]),
            (b"mov %ds, %r9w", &[0x66, 0x41, 0x8C, 0xD9][..]),
            (b"movw %ds, %r9w", &[0x66, 0x41, 0x8C, 0xD9][..]),
            (b"mov %ds, %r9d", &[0x41, 0x8C, 0xD9][..]),
            (b"movl %ds, %r9d", &[0x41, 0x8C, 0xD9][..]),
            (b"mov %ds, %r9", &[0x49, 0x8C, 0xD9][..]),
            (b"movq %ds, %r9", &[0x49, 0x8C, 0xD9][..]),
            (b"mov %ds, (%rax)", &[0x8C, 0x18][..]),
            (b"movw %ds, (%rax)", &[0x8C, 0x18][..]),
            (b"mov %ds, 8(%r13)", &[0x41, 0x8C, 0x5D, 0x08][..]),
            (b"movw %ds, 8(%r13)", &[0x41, 0x8C, 0x5D, 0x08][..]),
            (b"mov %ax, %ds", &[0x8E, 0xD8][..]),
            (b"movw %ax, %ds", &[0x8E, 0xD8][..]),
            (b"mov %eax, %ds", &[0x8E, 0xD8][..]),
            (b"movl %eax, %ds", &[0x8E, 0xD8][..]),
            (b"mov %rax, %ds", &[0x48, 0x8E, 0xD8][..]),
            (b"movq %rax, %ds", &[0x48, 0x8E, 0xD8][..]),
            (b"mov %r9w, %ds", &[0x41, 0x8E, 0xD9][..]),
            (b"movw %r9w, %ds", &[0x41, 0x8E, 0xD9][..]),
            (b"mov %r9d, %ds", &[0x41, 0x8E, 0xD9][..]),
            (b"movl %r9d, %ds", &[0x41, 0x8E, 0xD9][..]),
            (b"mov %r9, %ds", &[0x49, 0x8E, 0xD9][..]),
            (b"movq %r9, %ds", &[0x49, 0x8E, 0xD9][..]),
            (b"mov (%rax), %ds", &[0x8E, 0x18][..]),
            (b"movw (%rax), %ds", &[0x8E, 0x18][..]),
            (b"mov 8(%r13), %ds", &[0x41, 0x8E, 0x5D, 0x08][..]),
            (b"movw 8(%r13), %ds", &[0x41, 0x8E, 0x5D, 0x08][..]),
            // The reg field is the architectural Sreg code, across the six.
            (b"mov %es, %rax", &[0x48, 0x8C, 0xC0][..]),
            (b"mov %cs, %rax", &[0x48, 0x8C, 0xC8][..]),
            (b"mov %ss, %rax", &[0x48, 0x8C, 0xD0][..]),
            (b"mov %fs, %rax", &[0x48, 0x8C, 0xE0][..]),
            (b"mov %gs, %rax", &[0x48, 0x8C, 0xE8][..]),
            (b"mov %es, %r9", &[0x49, 0x8C, 0xC1][..]),
            (b"mov %cs, %r9", &[0x49, 0x8C, 0xC9][..]),
            (b"mov %ss, %r9", &[0x49, 0x8C, 0xD1][..]),
            (b"mov %fs, %r9", &[0x49, 0x8C, 0xE1][..]),
            (b"mov %gs, %r9", &[0x49, 0x8C, 0xE9][..]),
            (b"mov %rax, %es", &[0x48, 0x8E, 0xC0][..]),
            (b"mov %rax, %cs", &[0x48, 0x8E, 0xC8][..]),
            (b"mov %rax, %ss", &[0x48, 0x8E, 0xD0][..]),
            (b"mov %rax, %fs", &[0x48, 0x8E, 0xE0][..]),
            (b"mov %rax, %gs", &[0x48, 0x8E, 0xE8][..]),
            (b"mov %r9, %es", &[0x49, 0x8E, 0xC1][..]),
            (b"mov %r9, %gs", &[0x49, 0x8E, 0xE9][..]),
            (b"mov %es, (%rax)", &[0x8C, 0x00][..]),
            (b"mov %gs, (%rax)", &[0x8C, 0x28][..]),
            (b"mov (%rax), %es", &[0x8E, 0x00][..]),
            (b"mov (%rax), %gs", &[0x8E, 0x28][..]),
        ] {
            assert_eq!(
                asm_bytes(tmpl),
                want,
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// Segment-move spellings with no row: a byte register, which neither
    /// `r16/r32/r64/m16` nor `r/m16` covers, and a size suffix that does not
    /// name the operand as written. Every one of these is rejected.
    ///
    /// clang differs on four of them -- `movl %ax, %ds`, `movw %eax, %ds`,
    /// `movl %r9w, %ds` and `movw %r9d, %ds` -- which it takes as `8E` reading
    /// 16 bits whatever the suffix says. The SDM spells that source `r/m16`,
    /// so a `movl` names an operand the row has not, and the suffix rule here
    /// is the one `descriptor_field_spellings_rejected` already applies to the
    /// neighboring 16-bit fields.
    #[test]
    fn segment_register_move_spellings_rejected() {
        for tmpl in [
            &b"mov %ds, %al"[..],
            b"movb %ds, %al",
            b"movw %ds, %al",
            b"movl %ds, %al",
            b"movq %ds, %al",
            b"mov %ds, %r9b",
            b"movb %ds, %ax",
            b"movl %ds, %ax",
            b"movq %ds, %ax",
            b"movb %ds, %eax",
            b"movw %ds, %eax",
            b"movq %ds, %eax",
            b"movb %ds, %rax",
            b"movw %ds, %rax",
            b"movl %ds, %rax",
            b"movb %ds, %r9w",
            b"movl %ds, %r9w",
            b"movq %ds, %r9w",
            b"movw %ds, %r9d",
            b"movq %ds, %r9d",
            b"movw %ds, %r9",
            b"movb %ds, (%rax)",
            b"movl %ds, (%rax)",
            b"movq %ds, (%rax)",
            b"movl %ds, 8(%r13)",
            b"mov %al, %ds",
            b"movb %al, %ds",
            b"movw %al, %ds",
            b"movl %al, %ds",
            b"movq %al, %ds",
            b"mov %r9b, %ds",
            b"movb %ax, %ds",
            b"movl %ax, %ds",
            b"movq %ax, %ds",
            b"movb %eax, %ds",
            b"movw %eax, %ds",
            b"movq %eax, %ds",
            b"movb %rax, %ds",
            b"movw %rax, %ds",
            b"movl %rax, %ds",
            b"movb %r9w, %ds",
            b"movl %r9w, %ds",
            b"movq %r9w, %ds",
            b"movw %r9d, %ds",
            b"movq %r9d, %ds",
            b"movw %r9, %ds",
            b"movb (%rax), %ds",
            b"movl (%rax), %ds",
            b"movq (%rax), %ds",
            b"movl 8(%r13), %ds",
        ] {
            assert!(
                mode_asm_bytes(super::super::table::Mode::Bits64, tmpl).is_err(),
                "{}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// The control / debug register moves: `0F 20` / `0F 21` read one into a
    /// general register, `0F 22` / `0F 23` write one from it, the special
    /// register in ModRM.reg with REX.R reaching `cr8`. The row is `r64` in
    /// 64-bit mode and `r32` in the other two, and its width is the row's
    /// rather than the mode's, so the 64-bit rows carry no REX.W and
    /// `.code16` no `66`. An AT&T size suffix names that width.
    #[test]
    fn control_debug_register_move_spellings() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        for (mode, tmpl, want) in [
            (Bits64, &b"mov %cr0, %rax"[..], &[0x0F, 0x20, 0xC0][..]),
            (Bits64, b"movq %cr0, %rax", &[0x0F, 0x20, 0xC0][..]),
            (Bits64, b"mov %rax, %cr0", &[0x0F, 0x22, 0xC0][..]),
            (Bits64, b"movq %rax, %cr0", &[0x0F, 0x22, 0xC0][..]),
            (Bits64, b"mov %cr3, %rbx", &[0x0F, 0x20, 0xDB][..]),
            (Bits64, b"mov %cr4, %r9", &[0x41, 0x0F, 0x20, 0xE1][..]),
            (Bits64, b"mov %cr8, %rax", &[0x44, 0x0F, 0x20, 0xC0][..]),
            (Bits64, b"mov %rax, %cr8", &[0x44, 0x0F, 0x22, 0xC0][..]),
            (Bits64, b"mov %dr0, %rax", &[0x0F, 0x21, 0xC0][..]),
            (Bits64, b"movq %dr7, %rax", &[0x0F, 0x21, 0xF8][..]),
            (Bits64, b"mov %rax, %dr7", &[0x0F, 0x23, 0xF8][..]),
            (Bits64, b"movq %r9, %dr0", &[0x41, 0x0F, 0x23, 0xC1][..]),
            (Bits32, b"mov %cr0, %eax", &[0x0F, 0x20, 0xC0][..]),
            (Bits32, b"movl %cr0, %eax", &[0x0F, 0x20, 0xC0][..]),
            (Bits32, b"mov %eax, %cr0", &[0x0F, 0x22, 0xC0][..]),
            (Bits32, b"movl %eax, %cr0", &[0x0F, 0x22, 0xC0][..]),
            (Bits32, b"movl %cr4, %ebx", &[0x0F, 0x20, 0xE3][..]),
            (Bits32, b"movl %dr7, %eax", &[0x0F, 0x21, 0xF8][..]),
            (Bits32, b"movl %eax, %dr0", &[0x0F, 0x23, 0xC0][..]),
            // The row is `r32` outside 64-bit mode whatever the mode's own
            // default operand size, so no `66` in `.code16` either.
            (Bits16, b"mov %cr0, %eax", &[0x0F, 0x20, 0xC0][..]),
            (Bits16, b"movl %cr0, %eax", &[0x0F, 0x20, 0xC0][..]),
            (Bits16, b"movl %eax, %cr0", &[0x0F, 0x22, 0xC0][..]),
            (Bits16, b"movl %dr7, %eax", &[0x0F, 0x21, 0xF8][..]),
        ] {
            assert_eq!(
                mode_asm_bytes(mode, tmpl).unwrap(),
                want,
                "{mode:?} {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// Control / debug move spellings with no row: a register of any width
    /// but the mode's, a size suffix that does not name it, and a memory
    /// operand, which neither `0F 20`-`0F 23` row has.
    #[test]
    fn control_debug_register_move_spellings_rejected() {
        use super::super::table::Mode::{Bits16, Bits32, Bits64};
        for (mode, tmpl) in [
            (Bits64, &b"mov %cr0, %al"[..]),
            (Bits64, b"mov %cr0, %ax"),
            (Bits64, b"mov %cr0, %eax"),
            (Bits64, b"mov %cr0, %r9b"),
            (Bits64, b"mov %cr0, %r9d"),
            (Bits64, b"mov %al, %cr0"),
            (Bits64, b"mov %eax, %cr0"),
            (Bits64, b"mov %dr7, %eax"),
            (Bits64, b"mov %eax, %dr7"),
            (Bits64, b"movb %al, %cr0"),
            (Bits64, b"movb %cr0, %rax"),
            (Bits64, b"movw %cr0, %rax"),
            (Bits64, b"movl %cr0, %rax"),
            (Bits64, b"movl %rax, %cr0"),
            (Bits64, b"movl %dr7, %rax"),
            (Bits64, b"mov %cr0, (%rax)"),
            (Bits64, b"mov (%rax), %cr0"),
            (Bits64, b"movq %dr0, (%rax)"),
            (Bits32, b"mov %cr0, %al"),
            (Bits32, b"mov %cr0, %ax"),
            (Bits32, b"mov %ax, %cr0"),
            (Bits32, b"movb %cr0, %eax"),
            (Bits32, b"movw %cr0, %eax"),
            (Bits32, b"movq %cr0, %eax"),
            (Bits32, b"movq %eax, %cr0"),
            (Bits32, b"movw %dr7, %eax"),
            (Bits32, b"mov %cr0, (%eax)"),
            (Bits16, b"mov %cr0, %al"),
            (Bits16, b"mov %cr0, %ax"),
            (Bits16, b"mov %ax, %cr0"),
            (Bits16, b"movw %cr0, %eax"),
            (Bits16, b"movq %cr0, %eax"),
            (Bits16, b"movw %eax, %cr0"),
            (Bits16, b"mov %cr0, (%bx)"),
        ] {
            assert!(
                mode_asm_bytes(mode, tmpl).is_err(),
                "{mode:?} {}",
                core::str::from_utf8(tmpl).unwrap()
            );
        }
    }

    /// The accumulator self-exchanges: the 64-bit one is the one-byte `nop`
    /// both assemblers emit, the 16-bit one keeps its operand-size prefix,
    /// and the 32-bit one takes the 87 form, which zero-extends.
    #[test]
    fn accumulator_self_exchange_forms() {
        assert_eq!(asm_bytes(b"xchg %rax, %rax"), [0x90]);
        assert_eq!(asm_bytes(b"xchg %ax, %ax"), [0x66, 0x90]);
        assert_eq!(asm_bytes(b"xchg %eax, %eax"), [0x87, 0xC0]);
        assert_eq!(asm_bytes(b"xchg %rax, %r8"), [0x49, 0x90]);
        assert_eq!(asm_bytes(b"xchg %rbx, %rax"), [0x48, 0x93]);
    }

    /// System / SSE-control / invalidation memory forms on the 0F and 0F38
    /// maps. Byte-verified against clang.
    #[test]
    fn system_memory_extension_forms() {
        // 128-bit compare-and-exchange (REX.W 0F C7 /1), bare and lock-prefixed.
        assert_eq!(asm_bytes(b"cmpxchg16b (%rax)"), [0x48, 0x0F, 0xC7, 0x08]);
        assert_eq!(
            asm_bytes(b"cmpxchg16b (%r12)"),
            [0x49, 0x0F, 0xC7, 0x0C, 0x24]
        );
        assert_eq!(
            asm_bytes(b"cmpxchg16b 8(%rbx)"),
            [0x48, 0x0F, 0xC7, 0x4B, 0x08]
        );
        assert_eq!(
            asm_bytes(b"lock; cmpxchg16b (%rax)"),
            [0xF0, 0x48, 0x0F, 0xC7, 0x08]
        );
        // SSE control/status register load / store (0F AE /2, /3).
        assert_eq!(asm_bytes(b"ldmxcsr (%rax)"), [0x0F, 0xAE, 0x10]);
        assert_eq!(asm_bytes(b"ldmxcsr (%r13)"), [0x41, 0x0F, 0xAE, 0x55, 0x00]);
        assert_eq!(asm_bytes(b"stmxcsr (%rax)"), [0x0F, 0xAE, 0x18]);
        assert_eq!(asm_bytes(b"pause"), [0xF3, 0x90]);
        assert_eq!(asm_bytes(b"wrpkru"), [0x0F, 0x01, 0xEF]);
        // `int $3` is the one-byte breakpoint.
        assert_eq!(asm_bytes(b"int $3"), [0xCC]);
        assert_eq!(asm_bytes(b"int $0x80"), [0xCD, 0x80]);
        assert_eq!(
            asm_bytes(b"stmxcsr 128(%rdx)"),
            [0x0F, 0xAE, 0x9A, 0x80, 0x00, 0x00, 0x00]
        );
        // PCID / VPID invalidation reading a 128-bit descriptor (66 0F 38 82 /
        // 81 /r): the register in ModR/M.reg, the descriptor the r/m.
        assert_eq!(
            asm_bytes(b"invpcid (%rax), %rbx"),
            [0x66, 0x0F, 0x38, 0x82, 0x18]
        );
        assert_eq!(
            asm_bytes(b"invpcid (%r10), %r11"),
            [0x66, 0x45, 0x0F, 0x38, 0x82, 0x1A]
        );
        assert_eq!(
            asm_bytes(b"invpcid 16(%rbp), %rsi"),
            [0x66, 0x0F, 0x38, 0x82, 0x75, 0x10]
        );
        assert_eq!(
            asm_bytes(b"invvpid (%rax), %rbx"),
            [0x66, 0x0F, 0x38, 0x81, 0x18]
        );
        assert_eq!(
            asm_bytes(b"invvpid (%r10), %r11"),
            [0x66, 0x45, 0x0F, 0x38, 0x81, 0x1A]
        );
    }

    /// Segment-register push / pop. Only FS/GS have a 64-bit-mode encoding
    /// (0F A0 / A1, 0F A8 / A9); a `w` suffix adds the 0x66 operand-size
    /// prefix. Byte-verified against clang. The ES/CS/SS/DS forms are invalid
    /// in 64-bit mode, so the assembler rejects them and so does this.
    #[test]
    fn segment_register_push_pop() {
        assert_eq!(asm_bytes(b"push %fs"), [0x0F, 0xA0]);
        assert_eq!(asm_bytes(b"pop %fs"), [0x0F, 0xA1]);
        assert_eq!(asm_bytes(b"push %gs"), [0x0F, 0xA8]);
        assert_eq!(asm_bytes(b"pop %gs"), [0x0F, 0xA9]);
        assert_eq!(asm_bytes(b"pushw %fs"), [0x66, 0x0F, 0xA0]);
        assert_eq!(asm_bytes(b"popw %fs"), [0x66, 0x0F, 0xA1]);
        assert_eq!(asm_bytes(b"pushw %gs"), [0x66, 0x0F, 0xA8]);
        assert_eq!(asm_bytes(b"popw %gs"), [0x66, 0x0F, 0xA9]);
        // A `q` suffix is the 64-bit default: no operand-size prefix.
        assert_eq!(asm_bytes(b"pushq %fs"), [0x0F, 0xA0]);
        // ES(0) / CS(1) / SS(2) / DS(3) have no 64-bit push / pop encoding.
        let rejects = |tok: &str, sreg: u8| {
            let (m, sfx) = split_mnemonic(tok).unwrap();
            let mut c = Vec::new();
            encode(
                &mut c,
                8,
                m,
                sfx,
                &[Concrete::Reg {
                    reg: SEG_BASE + sreg,
                    size: AsmRegSize::Word,
                }],
            )
            .is_err()
        };
        assert!(rejects("pushw", 0));
        assert!(rejects("popw", 3));
        assert!(rejects("push", 2));
        assert!(rejects("pop", 1));
    }

    /// A string primitive names its own size, so a further AT&T suffix does
    /// not apply: `movsbl` is a sign-extending move rather than `movsb`
    /// widened to long.
    #[test]
    fn string_primitive_takes_no_further_suffix() {
        assert!(matches!(
            split_mnemonic("movsb"),
            Some((Mnemonic::StringOp { .. }, None))
        ));
        assert!(matches!(
            split_mnemonic("movsbl"),
            Some((Mnemonic::ExtMov { name: "movsx", .. }, _))
        ));
        assert!(matches!(
            split_mnemonic("movswl"),
            Some((Mnemonic::ExtMov { name: "movsx", .. }, _))
        ));
    }

    /// The FDIV-bug probe's x87 sequence.
    #[test]
    fn x87_fdiv_bug_probe_forms() {
        assert_eq!(asm_bytes(b"fmull (%%rax)"), [0xDC, 0x08]);
        assert_eq!(asm_bytes(b"fistpl (%%rax)"), [0xDB, 0x18]);
        assert_eq!(asm_bytes(b"fistpl 4(%%rbx)"), [0xDB, 0x5B, 0x04]);
        assert_eq!(asm_bytes(b"fsubp %%st,%%st(1)"), [0xDE, 0xE1]);
        assert_eq!(asm_bytes(b"fsubp"), [0xDE, 0xE1]);
        assert_eq!(asm_bytes(b"fildl (%%rax)"), [0xDB, 0x00]);
        assert_eq!(asm_bytes(b"emms"), [0x0F, 0x77]);
    }

    /// AT&T extending moves.
    #[test]
    fn extending_move_forms() {
        assert_eq!(
            asm_bytes(b"movzbl (%%rdi,%%rax), %%ecx"),
            [0x0F, 0xB6, 0x0C, 0x07]
        );
        assert_eq!(asm_bytes(b"movzbl (%%rdi), %%eax"), [0x0F, 0xB6, 0x07]);
        assert_eq!(asm_bytes(b"movsbl %%al, %%edx"), [0x0F, 0xBE, 0xD0]);
        assert_eq!(
            asm_bytes(b"movzwl 2(%%rsi), %%eax"),
            [0x0F, 0xB7, 0x46, 0x02]
        );
        assert_eq!(asm_bytes(b"movslq %%ecx, %%rax"), [0x48, 0x63, 0xC1]);
        assert_eq!(asm_bytes(b"movzbq %%dl, %%r9"), [0x4C, 0x0F, 0xB6, 0xCA]);
        assert_eq!(asm_bytes(b"movswq %%ax, %%rbx"), [0x48, 0x0F, 0xBF, 0xD8]);
    }

    /// The template shapes the sweep reported, end to end.
    #[test]
    fn reported_template_shapes() {
        assert_eq!(asm_bytes(b"repe; cmpsb"), [0xF3, 0xA6]);
        assert_eq!(
            asm_bytes(b"fninit ; fnstsw (%rax) ; fnstcw (%rbx)"),
            [0xDB, 0xE3, 0xDD, 0x38, 0xD9, 0x3B]
        );
        assert_eq!(asm_bytes(b"stosw \n\t rep;stosl"), [0x66, 0xAB, 0xF3, 0xAB]);
    }

    #[test]
    fn skip_directive_carries_count_and_fill() {
        // `.skip count, fill` parses to a `Skip` mnemonic; the count expression
        // is kept verbatim (its labels resolve at emit time) and the fill byte
        // is separated out. A missing fill defaults to zero.
        let insns = parse_template(
            b".skip -(((775f-774f)-(772b-771b)) > 0) * ((775f-774f)-(772b-771b)),0x90",
        )
        .unwrap();
        assert_eq!(insns.len(), 1);
        assert!(matches!(insns[0].mnemonic, Mnemonic::Skip));
        assert_eq!(insns[0].bytes, [0x90]);
        assert_eq!(
            insns[0].sym_exprs,
            ["-(((775f-774f)-(772b-771b)) > 0) * ((775f-774f)-(772b-771b))"]
        );
        let plain = parse_template(b".skip 8").unwrap();
        assert!(matches!(plain[0].mnemonic, Mnemonic::Skip));
        assert_eq!(plain[0].bytes, [0]);
        assert_eq!(plain[0].sym_exprs, ["8"]);
    }
}
