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

mod encoding;

pub use encoding::*;

/// Base mnemonic of a template instruction (AT&T size suffix folded
/// out into [`AsmInsn::suffix`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mnemonic {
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
    /// The operand-size (0x66) or address-size (0x67) prefix by the width in
    /// bytes that it selects: `data16`, `addr32`. An entry of its own, as
    /// [`Mnemonic::Prefix`] is.
    WidthPrefix(u8, u8),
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

impl Mnemonic {
    /// Whether this is an instruction prefix, an entry of its own that the
    /// next instruction follows.
    pub(crate) fn is_prefix(self) -> bool {
        matches!(self, Mnemonic::Prefix(_) | Mnemonic::WidthPrefix(..))
    }

    /// The byte of an instruction prefix, `None` for an instruction.
    pub(crate) fn prefix_byte(self, mode: super::table::Mode) -> Result<Option<u8>, String> {
        let (byte, width) = match self {
            Mnemonic::Prefix(b) => return Ok(Some(b)),
            Mnemonic::WidthPrefix(b, width) => (b, width),
            _ => return Ok(None),
        };
        let (dflt, what) = match byte {
            0x66 => (mode.opsize(), "data"),
            _ => (mode.addrsize(), "addr"),
        };
        // The prefix selects the width that is not the mode's own, and long
        // mode has no 16-bit addresses.
        if width == dflt || (what, width, mode) == ("addr", 2, super::table::Mode::Bits64) {
            return Err(format!(
                "inline asm: `{what}{}` is no prefix in this mode",
                width * 8
            ));
        }
        Ok(Some(byte))
    }
}

/// One symbolic operand of a template instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsmOpnd {
    /// `%N` / `%<size>N`: operand N of the asm statement, at the named
    /// register-name size (or the operand's own width when unmodified).
    Ref { idx: u8, size: Option<AsmRegSize> },
    /// `%xN` / `%tN` / `%gN`: the xmm, ymm or zmm name, of 16, 32 or 64
    /// bytes, of operand N's vector register.
    VectorRef { idx: u8, bytes: u8 },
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
pub enum AsmMemBase {
    /// An explicit `%%reg` (architectural GP number) at the width it was
    /// written, which selects the instruction's address size.
    Reg { num: u8, size: AsmRegSize },
    /// An operand reference; the emitter substitutes its assigned register.
    /// `%kN` names its 32-bit register, `%N` and `%qN` the 64-bit one.
    Ref { operand: u8, is_long: bool },
    /// `%xN` / `%tN` / `%gN`: a vector operand by its xmm, ymm or zmm name, the
    /// index of a VSIB address.
    VectorRef { operand: u8, bytes: u8 },
}

/// The operand and the width in bytes that `%xN` / `%tN` / `%gN` names,
/// `body` being the reference without its `%`.
fn vector_ref(body: &str) -> Option<(u8, u8)> {
    let bytes = match body.as_bytes().first()? {
        b'x' => 16,
        b't' => 32,
        b'g' => 64,
        _ => return None,
    };
    let is_number = body.len() > 1 && body[1..].bytes().all(|c| c.is_ascii_digit());
    is_number
        .then(|| body[1..].parse().ok())
        .flatten()
        .map(|idx| (idx, bytes))
}

/// Vector register `n` by its xmm, ymm or zmm name, whichever has `bytes`.
pub(crate) fn vector_reg(n: u8, bytes: u8) -> u8 {
    n + match bytes {
        64 => ZMM_BASE,
        32 => YMM_BASE,
        _ => XMM_BASE,
    }
}

/// One instruction of a parsed template, in AT&T operand order.
#[derive(Debug, Clone)]
pub struct AsmInsn {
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
pub enum Concrete {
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
pub fn check_operand_refs(insns: &[AsmInsn], n_operands: usize) -> Result<(), String> {
    for insn in insns {
        for o in &insn.operands {
            if let AsmOpnd::Ref { idx, .. } | AsmOpnd::VectorRef { idx, .. } | AsmOpnd::HighRef(idx) =
                *o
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
pub(crate) fn prefix_kind(name: &str) -> Option<bool> {
    match mnemonic_by_name(name)? {
        Mnemonic::Prefix(b) => Some(matches!(b, 0xF2 | 0xF3)),
        Mnemonic::WidthPrefix(..) => Some(false),
        _ => None,
    }
}

/// The `(gpr, fpr)` masks of the registers instruction `name` writes without
/// an operand naming them (SDM vol. 2, each instruction's Operation section).
/// `operands` counts its explicit operands; `rep` marks a repeat prefix. The
/// TDX calls return in registers their leaf selects, so they take every
/// general register but the stack and frame pointers.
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
pub fn att_size_suffix(width: u8) -> Option<&'static str> {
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
pub fn resolve_high_ref(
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
pub fn reg_by_name(name: &str) -> Option<(u8, AsmRegSize)> {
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
/// interpreter so both resolve `%N` alike. An input takes a clobbered
/// register of `late` if no other one is free
/// ([`AsmBlock::late_clobbers`](crate::badc_codegen::ir::AsmBlock)).
pub fn assign_operand_regs(
    operands: &[crate::badc_codegen::ir::AsmOperand],
    clobber_regs: u32,
    clobber_fp_regs: u32,
    mut late: (u32, u32),
    const_of: &dyn Fn(usize) -> Option<i64>,
    mem_direct: &dyn Fn(usize) -> bool,
    target: crate::badc_codegen::target::Target,
) -> Result<Vec<Option<u8>>, String> {
    use crate::badc_codegen::asm::{assign_fp_operands, take_late_register};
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
            late.0 &= !(1 << r);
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
    let pool = if target.is_pe() {
        &WIN64_POOL
    } else {
        &SYSV_POOL
    };
    let pool_mask = pool.iter().fold(0, |mask, r| mask | 1 << r);
    let allowed = |i: usize| match operands[i].regs {
        0 => pool_mask,
        some => some & pool_mask,
    };
    let is_pooled = |i: &usize| match operands[*i].constraint {
        C::Reg | C::Flags(_) => true,
        C::Mem => !mem_direct(*i),
        C::RegOrImm { reg: None, imm } => !takes_imm(*i, imm),
        _ => false,
    };
    let mut pooled: Vec<usize> = (0..operands.len()).filter(is_pooled).collect();
    // Those with few registers to choose from choose first.
    pooled.sort_by_key(|&i| allowed(i).count_ones());
    for i in pooled {
        let is_free = |r: &u8| !used[*r as usize] && allowed(i) & (1 << r) != 0;
        let r = (pool.iter().copied().find(is_free))
            .or_else(|| take_late_register(&operands[i], &mut late.0, allowed(i)))
            .ok_or_else(|| String::from("inline asm: out of registers for operands"))?;
        used[r as usize] = true;
        assigned[i] = Some(r);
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
    assign_fp_operands(operands, &mut fp_used, 0xffff, late.1, &mut assigned)?;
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
        "lret" | "retf" => (0xCB, false),
        _ => return None,
    };
    Some(Mnemonic::SizedNullary { opcode, opw, stack })
}

/// Whether `name` is a string operation without its size letter.
pub(super) fn is_string_op(name: &str) -> bool {
    STRING_OPS.iter().any(|&(n, ..)| n == name)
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
        "data16" => Mnemonic::WidthPrefix(0x66, 2),
        "data32" => Mnemonic::WidthPrefix(0x66, 4),
        "addr16" => Mnemonic::WidthPrefix(0x67, 2),
        "addr32" => Mnemonic::WidthPrefix(0x67, 4),
        "rep" | "repe" | "repz" | "xrelease" => Mnemonic::Prefix(0xF3),
        "repne" | "repnz" | "xacquire" => Mnemonic::Prefix(0xF2),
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
pub fn splice_rex(code: &mut Vec<u8>, at: usize, rex: u8) -> Result<(), String> {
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

/// The predicates of a floating-point compare, by the immediate (Intel SDM,
/// VCMPPD). The SSE instructions have the first eight.
const COMPARE_PREDICATES: [&str; 32] = [
    "eq_oq", "lt_os", "le_os", "unord_q", "neq_uq", "nlt_us", "nle_us", "ord_q", "eq_uq", "nge_us",
    "ngt_us", "false_oq", "neq_oq", "ge_os", "gt_os", "true_uq", "eq_os", "lt_oq", "le_oq",
    "unord_s", "neq_us", "nlt_uq", "nle_uq", "ord_s", "eq_us", "nge_uq", "ngt_uq", "false_os",
    "neq_os", "ge_oq", "gt_oq", "true_us",
];

/// The name of a predicate: the first word alone for the first one with it.
pub(crate) fn predicate_name(immediate: usize) -> &'static str {
    let stem = |i: usize| COMPARE_PREDICATES[i].split('_').next();
    match (0..immediate).any(|i| stem(i) == stem(immediate)) {
        true => COMPARE_PREDICATES[immediate],
        false => stem(immediate).unwrap_or_default(),
    }
}

/// The compare and the immediate that a mnemonic with a predicate in it
/// spells: `cmpneqsd`, `vcmpnge_uqps`, `vpcmpltud`.
fn compare_predicate(name: &str) -> Option<(String, usize)> {
    let (v, body) = name
        .strip_prefix('v')
        .map_or(("", name), |body| ("v", body));
    if let Some(body) = body.strip_prefix("cmp") {
        let is_sse = v.is_empty();
        let kinds = ["ss", "sd", "ps", "pd", "sh", "ph"];
        let mut kinds = kinds.into_iter().take(if is_sse { 4 } else { 6 });
        let kind = kinds.find(|k| body.ends_with(k))?;
        let named = body.strip_suffix(kind)?;
        let is_whole = |i: usize| !is_sse && COMPARE_PREDICATES[i] == named;
        let mut predicates = 0..if is_sse { 8 } else { 32 };
        let predicate = predicates.find(|&i| predicate_name(i) == named || is_whole(i))?;
        return Some((format!("{v}cmp{kind}"), predicate));
    }
    let body = name.strip_prefix("vpcmp")?;
    let mut kinds = ["ub", "uw", "ud", "uq", "b", "w", "d", "q"].into_iter();
    let kind = kinds.find(|k| body.ends_with(k))?;
    let predicate = match body.strip_suffix(kind)? {
        // The equality of signed numbers is an instruction of its own.
        "eq" if kind.len() == 2 => 0,
        "lt" => 1,
        "le" => 2,
        "neq" => 4,
        "nlt" => 5,
        "nle" => 6,
        _ => return None,
    };
    Some((format!("vpcmp{kind}"), predicate))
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
        if matches!(m, Mnemonic::StringOp { .. }) || m.is_prefix() {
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
                base: AsmMemBase::Ref {
                    operand: idx,
                    is_long: false,
                },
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
        if let Some((idx, bytes)) = vector_ref(body) {
            return Ok(AsmOpnd::VectorRef { idx, bytes });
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
    use crate::badc_codegen::asm::{parse_asm_char_const, quoted_run};
    let b = rest.as_bytes();
    let mut out = Vec::new();
    // `end` is past the last character that is no blank, or is one in a character constant.
    let (mut depth, mut start, mut end, mut i) = (0i32, 0usize, 0usize, 0usize);
    while i < b.len() {
        // Character constants and quoted symbol names are opaque to the scan for commas and
        // parentheses.
        let mut next = match b[i] {
            b'"' => quoted_run(b, i).0,
            b'\'' => parse_asm_char_const(b, i).map_or(i + 1, |(_, next)| next),
            _ => i + 1,
        };
        while !rest.is_char_boundary(next) {
            next += 1;
        }
        match b[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => {
                out.push(rest[start..end.max(start)].trim_start());
                start = next;
            }
            _ => {}
        }
        if !b[i].is_ascii_whitespace() && (b[i] != b',' || depth != 0) {
            end = next;
        }
        i = next;
    }
    let last = rest[start..end.max(start)].trim_start();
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
/// quad GP name) or an operand reference `%N`, `%qN`, or `%kN`. The width
/// selects the address size.
fn parse_mem_base(tok: &str) -> Option<AsmMemBase> {
    let body = strip_reg_sigil(tok)?;
    let digits = body.strip_prefix(['q', 'k']).unwrap_or(body);
    if !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()) {
        return Some(AsmMemBase::Ref {
            operand: digits.parse().ok()?,
            is_long: body.starts_with('k'),
        });
    }
    if let Some((operand, bytes)) = vector_ref(body) {
        return Some(AsmMemBase::VectorRef { operand, bytes });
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
    crate::badc_codegen::asm::eval_const_expr(s)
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

/// Parse an extended-asm template, in AT&T syntax or as `.intel_syntax`
/// says, into its instruction sequence.
/// Instructions are separated by `;` or newlines; operands by commas.
pub fn parse_template(tmpl: &[u8]) -> Result<Vec<AsmInsn>, String> {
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
    let text = match crate::badc_codegen::asm::scrub_asm_text(
        text,
        crate::badc_codegen::asm::AsmComments::X86,
    ) {
        Some(t) => {
            stripped = t;
            stripped.as_str()
        }
        None => text,
    };
    let mut errors = Vec::new();
    let restated = crate::badc_codegen::x86_64::intel::restate(text, &mut errors);
    if let Some(error) = errors.into_iter().next() {
        return Err(error.text);
    }
    let text = restated.as_deref().unwrap_or(text);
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
        if crate::badc_codegen::asm::describes_frame(piece) {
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
            && let Some((prefix, None)) = split_mnemonic(mnem_tok)
            && prefix.is_prefix()
        {
            if let Mnemonic::Prefix(b @ 0x40..=0x4F) = prefix {
                rex = Some(rex.unwrap_or(0x40u8) | b);
            } else {
                insns.push(AsmInsn {
                    name: String::from(mnem_tok),
                    mnemonic: prefix,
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
        let unspaced = crate::badc_codegen::asm::drop_operand_blanks(rest);
        let rest = unspaced.as_ref();
        // The rest of the statement reads the mnemonic as text (the direct
        // branches below), so resolve its case once here.
        let folded = fold_mnemonic_case(mnem_tok);
        let mnem_tok = folded.as_deref().unwrap_or(mnem_tok);
        // `cmpneqsd a, b` is `cmpsd $4, a, b`.
        let spelled = compare_predicate(mnem_tok);
        let spelled = spelled.map(|(compare, p)| (compare, format!("${p}, {rest}")));
        let (mnem_tok, rest) = match &spelled {
            Some((compare, rest)) => (compare.as_str(), rest.as_str()),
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
    let controls = (0..4).map(Rc::Round).chain([Rc::Sae]);
    controls.into_iter().find(|rc| rc.name() == group)
}

/// Strip the `{...}` decorator groups from an operand token, recording them in
/// `decor`. A rounding control stands alone as an operand of its own, which
/// leaves the token empty.
fn strip_evex_decorators<'a>(
    op: &'a str,
    decor: &mut super::simd::Decor,
) -> Result<&'a str, String> {
    let mut tok = op;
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
        AsmOpnd::VectorRef { bytes, .. } => bytes == 64,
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
            // The size letter of `vcvtsi2sdq` is not in the catalog's name.
            let base = match mnemonic {
                Mnemonic::Simd(n) => n.name(),
                _ => name,
            };
            let found = [name, base]
                .into_iter()
                .find_map(super::simd::evex_mnemonic);
            let (name, width) = found.ok_or_else(|| {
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

/// The EVEX form of a vector instruction whose operand references turned out
/// to name a register that only EVEX encodes or what no VEX form takes, or
/// `mnemonic` itself.
pub(crate) fn settle_registers(
    mnemonic: Mnemonic,
    operands: &[Concrete],
) -> Result<Mnemonic, String> {
    let Mnemonic::Simd(n) = mnemonic else {
        return Ok(mnemonic);
    };
    let needs_evex = |o: &Concrete| match *o {
        Concrete::Reg { reg, .. } | Concrete::Vsib { index: reg, .. } => {
            super::evex::reg_needs_evex(reg)
        }
        _ => false,
    };
    let shapes = operands.iter().rev().map(|o| {
        use super::simd::Shape;
        Some(match o {
            Concrete::Reg { .. } => Shape::Reg(*o),
            Concrete::Imm(_) => Shape::Imm,
            _ => Shape::Mem,
        })
    });
    let shapes: Vec<_> = shapes.collect();
    if !operands.iter().any(needs_evex) && !super::simd::evex_only(n, &shapes) {
        return Ok(mnemonic);
    }
    let (name, width) = super::simd::evex_mnemonic(n.name())
        .ok_or_else(|| format!("inline asm: `{}` has no EVEX (AVX-512) form", n.name()))?;
    Ok(Mnemonic::Avx512 {
        name,
        decor: super::simd::Decor::default(),
        width,
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod string_and_prefix_tests;
