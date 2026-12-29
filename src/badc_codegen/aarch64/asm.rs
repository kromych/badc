//! GNU C extended inline asm (AArch64): ARM-syntax template parsing and
//! operand assignment.
//!
//! [`parse_template`] turns a template into a sequence of [`AsmInsnA64`]s with
//! symbolic operand references (`%N` / `%wN` / `%xN`), explicit registers
//! (`x5`, `w5`, `sp`, `xzr`), and immediates (`#imm`). The emitter
//! ([`super::emit`](mod@super::emit)) assigns a machine register to each register operand per
//! [`assign_operand_regs`], resolves each reference, and encodes the
//! register-concrete instruction through the table encoder
//! ([`super::table`]). Raw-byte pieces (a `.byte` directive or a hex-byte run)
//! ride the same stream so a template may mix them with mnemonics.
//!
//! The VM does not interpret this path (its inline-asm evaluator is x86-only),
//! so AArch64 mnemonic inline asm is native-only.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The lane of an operand-reference element: a literal, or `[%N]` / `[%cN]`,
/// the constant of `i` operand N, which the emitter bounds by the element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    At(u8),
    Operand(u8),
}

/// Parse the text between the brackets of a lane: a literal below `16 >>
/// size`, or an operand reference.
fn parse_lane(lane: &str, size: u8) -> Option<Lane> {
    let lane = lane.trim();
    if let Some(r) = lane.strip_prefix('%') {
        let digits = r.strip_prefix('c').unwrap_or(r);
        return digits.parse().ok().map(Lane::Operand);
    }
    let index: u8 = lane.parse().ok()?;
    (index < (16u8 >> size)).then_some(Lane::At(index))
}

/// One symbolic operand of a template instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsmOpndA64 {
    /// `%N` / `%wN` / `%xN`: operand N of the statement, at the register width
    /// named by the modifier (or the operand's own width when unmodified).
    Ref { idx: u8, is64: Option<bool> },
    /// `%N.T` (e.g. `%0.16b`): operand N as a SIMD vector register in the
    /// named arrangement. Valid for `w`-constraint operands only.
    RefVec { idx: u8, size: u8, q: bool },
    /// `%N.2h`: the two low halfwords of operand N, a source of `fmlal`.
    RefVecPair(u8),
    /// `%N.T[i]` (e.g. `%1.d[0]`): one lane of operand N, the element view the
    /// lane-transfer forms take. Valid for `w`-constraint operands only.
    RefVecElem { idx: u8, size: u8, index: Lane },
    /// `%qN`: operand N's 128-bit `q` register view (`w` operands).
    RefQ(u8),
    /// `%bN` / `%hN`: operand N's byte or half view (`size` 0 or 1) of a `w`
    /// operand.
    RefScalar { idx: u8, size: u8 },
    /// `{%N.T}`: a one-register table list whose register is operand N
    /// (the tbl/tbx table when the wrapper passes it as a `w` operand).
    RefVecList { idx: u8, size: u8, q: bool },
    /// `{%N.T}[i]`: a one-register lane list whose register is operand N, the
    /// operand the single-structure load/stores take.
    RefVecListLane { idx: u8, size: u8, index: Lane },
    /// `%cN` / `%PN`: operand N substituted as a bare constant, without
    /// immediate syntax. Valid on an `i`-class operand; the emitter
    /// resolves the compile-time constant value.
    RefConst(u8),
    /// An explicit register: `x5` / `w5` / `sp` / `xzr`. `num == 31` is the
    /// zero register or SP per the instruction, so `sp` records which spelling
    /// was written; the encoder picks the form that reads it that way.
    Reg { num: u8, is64: bool, sp: bool },
    /// `Xn!`: a 64-bit register operand the instruction writes back, as the
    /// memory copy/set family spells its size and pointer operands.
    RegWb(u8),
    /// A shifted-register `<lsr|asr|ror> #amount` modifier (`kind` 1..3; `lsl`
    /// stays [`AsmOpndA64::Lsl`], which the extended forms also take).
    Shift { kind: u8, amount: u8 },
    /// An extended-register `<extend> {#amount}` modifier; `option` is the
    /// 3-bit extend selector.
    Extend { option: u8, amount: u8 },
    /// A SIMD/FP register: `d5` (64-bit) or `s5` (32-bit). `is_d` selects the
    /// double vs single view; the register file is separate from the GP one.
    VReg { num: u8, is_d: bool },
    /// The 128-bit `q5` view of a SIMD register, used by the vector load/store
    /// forms (`ldr`/`str qN`).
    QReg(u8),
    /// A SIMD register `v5` without an arrangement, as the Apple syntax writes
    /// one after an arranged mnemonic.
    VBare(u8),
    /// A byte/half scalar-SIMD view `b5`/`h5` (`size` 0 or 1); `s`/`d` views are
    /// `VReg`. These name the scalar destination of the across-lane reductions.
    VScalar { num: u8, size: u8 },
    /// A SIMD vector-arrangement register view `v5.4s`: `size` is the element
    /// size log2 (byte 0, half 1, word 2, dword 3), `q` selects the 128- vs
    /// 64-bit register (16 vs 8 bytes).
    VecReg { num: u8, size: u8, q: bool },
    /// The two low halfwords `v5.2h` of a SIMD register.
    VecPair(u8),
    /// A single SIMD element `v5.s[3]`: `size` is the element-size log2, `index`
    /// the lane. Used by the lane-transfer forms (umov/smov/ins).
    VecElem { num: u8, size: u8, index: u8 },
    /// A SIMD register list `{v0.T, ..}` of `count` consecutive registers (1..4)
    /// starting at `first`, all of one arrangement. Used by ld1..ld4/st1..st4.
    VecList {
        first: u8,
        count: u8,
        size: u8,
        q: bool,
    },
    /// A SIMD register list with a lane `{v0.T, ..}[i]` of `count` consecutive
    /// registers (1..4) sharing one element size, plus the lane index. Used by
    /// the single-structure ld1..ld4/st1..st4.
    VecListLane {
        first: u8,
        count: u8,
        size: u8,
        index: u8,
    },
    /// A literal immediate `#imm`.
    Imm(i64),
    /// A floating-point immediate `#1.5`, resolved at parse time to its 8-bit
    /// VFP encoding (`fmov Vd, #imm`).
    FpImm(u8),
    /// A `lsl #n` shift modifier (move-wide).
    Lsl(u32),
    /// A `msl #n` modifier of `movi` / `mvni`.
    Msl(u32),
    /// A system register named in a `mrs` / `msr`, resolved to its 16-bit
    /// `op0:op1:CRn:CRm:op2` field.
    SysReg(u16),
    /// A `dc` / `ic` / `tlbi` system operation, resolved to its base word
    /// (`0xD5080000 | op1<<16 | CRn<<12 | CRm<<8 | op2<<5`, Rt absent). The
    /// encoder folds in the register operand (or xzr when there is none).
    SysOp(u32),
    /// A memory reference `[base, #off]` (the `off` defaults to 0). The base is
    /// an operand reference or an explicit register. `pre` marks the
    /// pre-index writeback form `[base, #off]!`; post-index (`[base], #off`)
    /// is the separate trailing-immediate operand shape the encoder folds in.
    Mem { base: MemBase, off: i64, pre: bool },
    /// A register-offset memory reference `[base, index, <ext> {#shift}]`. The
    /// `option` is the resolved 3-bit extend selector; `shift` is the written
    /// scale amount, checked against the access size by the encoder.
    MemReg {
        base: MemBase,
        index: MemBase,
        option: u8,
        shift: Option<u8>,
    },
    /// A condition code (`eq`, `ne`, ...) as its 4-bit encoding, for the
    /// conditional-select forms.
    Cond(u8),
    /// A local-label reference `Nb` / `Nf`: label number plus direction
    /// (`forward` selects the next definition after the branch, otherwise the
    /// most recent one at or before it).
    Label { num: u32, forward: bool },
    /// The location counter `.` as a branch target, with an optional signed
    /// byte offset: the address of the branch instruction itself (`cbnz %0,
    /// .`) or a fixed displacement from it (`bl . + 4`, a branch to the next
    /// instruction that only records a return address).
    Here(i32),
    /// `%lK`: an `asm goto` label reference by label-list index (the
    /// frontend canonicalizes `%l[name]` and operand-relative `%lN` to
    /// this form). The emitter branches to the label's target block.
    GotoLabel(u8),
    /// A symbol expression operand (`sym`, `sym + 24`, `sym + (2f - 1f)`):
    /// a branch / `adr` / `adrp` target, or the part of the value `spec`
    /// names. Section code and function bodies both encode these to a
    /// relocation; a function body admits only the `sym + constant` form,
    /// having no layout to fold a label difference against.
    Sym { expr: String, spec: SymSpec },
    /// `[base, :lo12:sym]`: a load/store whose scaled immediate is the low
    /// 12 bits of a symbol expression. The base is an operand reference or
    /// an explicit register, as for [`AsmOpndA64::Mem`]. `spec` is
    /// [`SymSpec::Lo12`], [`SymSpec::Got`] for `:got_lo12:`, the offset of
    /// the symbol's GOT slot in its page, or a thread-local operator.
    MemSymLo12 {
        base: MemBase,
        expr: String,
        spec: SymSpec,
    },
    /// An immediate written as an expression over labels (`#(1b - vs + 4)`):
    /// absolute, but only the section layout knows the value, and on A64 the
    /// value selects the encoding, so the section path folds it before
    /// encoding.
    ImmExpr(String),
    /// A memory offset written as such an expression (`[x30, #(1b - vs)]`),
    /// folded the same way.
    MemExpr {
        base: MemBase,
        expr: String,
        pre: bool,
    },
    /// `ldr Rt, =value`: the value goes in the section's literal pool and the
    /// load reads it PC-relatively. The expression text is resolved when the
    /// pool is assigned, before layout.
    LitPool(String),
    /// An SVE predicate-constraint pattern, 0..31, written by name (`vl4`,
    /// `all`) or as `#imm`.
    SvePattern(u8),
    /// An SVE element-count multiplier `mul #imm`, as written.
    SveMul(i64),
    /// An SVE vector register `zN`, with the element-size log2 of a `.b`,
    /// `.h`, `.s`, `.d` or `.q` suffix, if one is written.
    ZReg { num: u8, size: Option<u8> },
    /// An SVE predicate register `pN` (0..15), with its element-size suffix.
    PReg { num: u8, size: Option<u8> },
    /// A governing predicate `pN/m` (`merge`) or `pN/z`.
    PRegQ { num: u8, merge: bool },
    /// An SVE register list `{zN.T, ..}` of `count` consecutive registers.
    ZList { first: u8, count: u8, size: u8 },
    /// An element `zN.T[index]` of an SVE vector.
    ZElem { num: u8, size: u8, index: u8 },
    /// `[zN.T{, #off}]`: an SVE vector base.
    ZMem { base: u8, size: u8, off: i64 },
    /// `[Xn|SP, zM.T{, <mod> {#amount}}]`: a scalar base and an SVE vector
    /// index; `ext` is 0 none, 1 `lsl`, 2 `uxtw`, 3 `sxtw`.
    ZMemReg {
        base: u8,
        index: u8,
        size: u8,
        ext: u8,
        amount: Option<u8>,
    },
    /// `[base, #imm, mul vl]`: a memory reference whose offset counts vector
    /// or predicate lengths, as the SVE and SME loads and stores scale it.
    MemVl { base: MemBase, off: i64 },
    /// An SME ZA array vector `za[Wv, #off]`: the vector-select register
    /// (w12..w15, an operand reference or explicit) and the offset.
    ZaVec { select: MemBase, off: i64 },
}

/// Which part of a symbol expression's value an operand takes, from the
/// relocation specifier written before the expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymSpec {
    /// No specifier: the address itself, for a branch / `adr` / `adrp`.
    Addr,
    /// `:lo12:` -- the low 12 bits, for an `add` or a load/store immediate.
    Lo12,
    /// `:got:` -- the page of the symbol's GOT slot, for `adrp`.
    Got,
    /// `:abs_gN[_s|_nc]:` -- the `group`th 16-bit group of the value, for a
    /// `movz` / `movk` immediate. `signed` marks the `_s` forms, whose
    /// negative values encode as `movn`; `check` is the value width
    /// admitted when the expression folds, `None` for the `_nc` forms and
    /// `:abs_g3:`.
    MovwAbs {
        group: u8,
        signed: bool,
        check: Option<u32>,
    },
    /// A thread-local operator (`:tprel_hi12:`, `:gottprel:`, ...), which
    /// the link resolves.
    Tls(TlsOp),
}

/// An AArch64 ELF thread-local relocation operator (AAELF64, "Assembler
/// language operators"): the part of a thread-local variable's location an
/// operand takes, by access model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsOp {
    /// `:tlsgd:`, `:tlsgd_lo12:`: the page and offset of the GOT pair
    /// `__tls_get_addr` takes.
    Gd { lo12: bool },
    /// `:tlsdesc:`, `:tlsdesc_lo12:`: those of the TLS descriptor.
    Desc { lo12: bool },
    /// `:gottprel:`, `:gottprel_lo12:`: those of the GOT slot holding the
    /// thread-pointer offset.
    GotTprel { lo12: bool },
    /// `:tprel_<part>:`: part of the offset from the thread pointer.
    Tprel(TlsPart),
    /// `:dtprel_<part>:`: part of the offset in the module's block.
    Dtprel(TlsPart),
}

/// The part of an offset a `tprel` / `dtprel` operator names: the high or
/// low 12 bits of an `add` (`_nc`: unchecked), or a 16-bit `movz` / `movk`
/// group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsPart {
    Hi12,
    Lo12 { check: bool },
    Group { group: u8, check: bool },
}

/// The instruction a thread-local operator sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TlsSite {
    Adrp,
    Add,
    /// A load or store of the access size in bytes.
    Ldst(u8),
    Movz,
    Movk,
}

impl TlsOp {
    /// The operator `name` spells, without its colons.
    fn parse(name: &str) -> Option<Self> {
        let part = |p: &str| {
            Some(match p {
                "hi12" => TlsPart::Hi12,
                "lo12" => TlsPart::Lo12 { check: true },
                "lo12_nc" => TlsPart::Lo12 { check: false },
                "g2" => TlsPart::Group {
                    group: 2,
                    check: true,
                },
                "g1" => TlsPart::Group {
                    group: 1,
                    check: true,
                },
                "g1_nc" => TlsPart::Group {
                    group: 1,
                    check: false,
                },
                "g0" => TlsPart::Group {
                    group: 0,
                    check: true,
                },
                "g0_nc" => TlsPart::Group {
                    group: 0,
                    check: false,
                },
                _ => return None,
            })
        };
        Some(match name {
            "tlsgd" => TlsOp::Gd { lo12: false },
            "tlsgd_lo12" => TlsOp::Gd { lo12: true },
            "tlsdesc" => TlsOp::Desc { lo12: false },
            "tlsdesc_lo12" => TlsOp::Desc { lo12: true },
            "gottprel" => TlsOp::GotTprel { lo12: false },
            "gottprel_lo12" => TlsOp::GotTprel { lo12: true },
            _ => match name.split_once('_')? {
                ("tprel", p) => TlsOp::Tprel(part(p)?),
                ("dtprel", p) => TlsOp::Dtprel(part(p)?),
                _ => return None,
            },
        })
    }

    /// The ELF relocation the operator takes at `site`, or `None` where the
    /// ABI defines none or the link applies none (the checked `tprel` and
    /// the `dtprel` load / store offsets).
    pub(crate) fn rtype(self, site: TlsSite) -> Option<u32> {
        use crate::badc_codegen::elf_reloc_types as rt;
        let tprel_ldst = |bytes: u8| match bytes {
            1 => rt::R_AARCH64_TLSLE_LDST8_TPREL_LO12_NC,
            2 => rt::R_AARCH64_TLSLE_LDST16_TPREL_LO12_NC,
            4 => rt::R_AARCH64_TLSLE_LDST32_TPREL_LO12_NC,
            8 => rt::R_AARCH64_TLSLE_LDST64_TPREL_LO12_NC,
            _ => rt::R_AARCH64_TLSLE_LDST128_TPREL_LO12_NC,
        };
        Some(match (self, site) {
            (TlsOp::Gd { lo12: false }, TlsSite::Adrp) => rt::R_AARCH64_TLSGD_ADR_PAGE21,
            (TlsOp::Gd { lo12: true }, TlsSite::Add) => rt::R_AARCH64_TLSGD_ADD_LO12_NC,
            (TlsOp::Desc { lo12: false }, TlsSite::Adrp) => rt::R_AARCH64_TLSDESC_ADR_PAGE21,
            (TlsOp::Desc { lo12: true }, TlsSite::Ldst(8)) => rt::R_AARCH64_TLSDESC_LD64_LO12,
            (TlsOp::Desc { lo12: true }, TlsSite::Add) => rt::R_AARCH64_TLSDESC_ADD_LO12,
            (TlsOp::GotTprel { lo12: false }, TlsSite::Adrp) => {
                rt::R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21
            }
            (TlsOp::GotTprel { lo12: true }, TlsSite::Ldst(8)) => {
                rt::R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC
            }
            (TlsOp::Tprel(TlsPart::Hi12), TlsSite::Add) => rt::R_AARCH64_TLSLE_ADD_TPREL_HI12,
            (TlsOp::Tprel(TlsPart::Lo12 { check: true }), TlsSite::Add) => {
                rt::R_AARCH64_TLSLE_ADD_TPREL_LO12
            }
            (TlsOp::Tprel(TlsPart::Lo12 { check: false }), TlsSite::Add) => {
                rt::R_AARCH64_TLSLE_ADD_TPREL_LO12_NC
            }
            (TlsOp::Tprel(TlsPart::Lo12 { check: false }), TlsSite::Ldst(n)) => tprel_ldst(n),
            (TlsOp::Dtprel(TlsPart::Hi12), TlsSite::Add) => rt::R_AARCH64_TLSLD_ADD_DTPREL_HI12,
            (TlsOp::Dtprel(TlsPart::Lo12 { check: true }), TlsSite::Add) => {
                rt::R_AARCH64_TLSLD_ADD_DTPREL_LO12
            }
            (TlsOp::Dtprel(TlsPart::Lo12 { check: false }), TlsSite::Add) => {
                rt::R_AARCH64_TLSLD_ADD_DTPREL_LO12_NC
            }
            (TlsOp::Tprel(TlsPart::Group { group, check }), TlsSite::Movz | TlsSite::Movk) => {
                match (group, check, site == TlsSite::Movz) {
                    (2, true, true) => rt::R_AARCH64_TLSLE_MOVW_TPREL_G2,
                    (1, true, true) => rt::R_AARCH64_TLSLE_MOVW_TPREL_G1,
                    (0, true, true) => rt::R_AARCH64_TLSLE_MOVW_TPREL_G0,
                    (1, false, _) => rt::R_AARCH64_TLSLE_MOVW_TPREL_G1_NC,
                    (0, false, _) => rt::R_AARCH64_TLSLE_MOVW_TPREL_G0_NC,
                    _ => return None,
                }
            }
            (TlsOp::Dtprel(TlsPart::Group { group, check }), TlsSite::Movz | TlsSite::Movk) => {
                match (group, check, site == TlsSite::Movz) {
                    (2, true, true) => rt::R_AARCH64_TLSLD_MOVW_DTPREL_G2,
                    (1, true, true) => rt::R_AARCH64_TLSLD_MOVW_DTPREL_G1,
                    (0, true, true) => rt::R_AARCH64_TLSLD_MOVW_DTPREL_G0,
                    (1, false, _) => rt::R_AARCH64_TLSLD_MOVW_DTPREL_G1_NC,
                    (0, false, _) => rt::R_AARCH64_TLSLD_MOVW_DTPREL_G0_NC,
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// The `movz` / `movk` group the operator names, which the instruction
    /// carries as its shift.
    pub(crate) fn group(self) -> u8 {
        match self {
            TlsOp::Tprel(TlsPart::Group { group, .. })
            | TlsOp::Dtprel(TlsPart::Group { group, .. }) => group,
            _ => 0,
        }
    }

    /// Whether the operator takes the high 12 bits, which the `add` carries
    /// as its `lsl #12`.
    pub(crate) fn hi12(self) -> bool {
        matches!(
            self,
            TlsOp::Tprel(TlsPart::Hi12) | TlsOp::Dtprel(TlsPart::Hi12)
        )
    }
}

/// The base register of a memory operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemBase {
    Ref(u8),
    Reg(u8),
}

/// The 16-bit `mrs`/`msr` system-register field for a name, or the generic
/// `s<op0>_<op1>_c<CRn>_c<CRm>_<op2>` spelling that names any register.
/// `field = op0<<14 | op1<<11 | CRn<<7 | CRm<<3 | op2` (op0 is the full two
/// bits; the generic spelling reaches op0 0/1, named registers use 2/3).
pub fn sysreg_field(name: &str) -> Option<u16> {
    // Register names are case-insensitive in the architecture; normalize before
    // matching either the named table or the generic spelling.
    let lower = name.to_ascii_lowercase();
    let name = lower.as_str();
    if let Ok(i) = super::sysreg_a64_table::SYSREGS.binary_search_by_key(&name, |&(n, _)| n) {
        return Some(super::sysreg_a64_table::SYSREGS[i].1);
    }
    let p: Vec<&str> = name.split('_').collect();
    if p.len() == 5
        && let Some(op0) = p[0].strip_prefix('s').and_then(|s| s.parse::<u16>().ok())
        && let Ok(op1) = p[1].parse::<u16>()
        && let Some(crn) = p[2].strip_prefix('c').and_then(|s| s.parse::<u16>().ok())
        && let Some(crm) = p[3].strip_prefix('c').and_then(|s| s.parse::<u16>().ok())
        && let Ok(op2) = p[4].parse::<u16>()
        && op0 <= 3
        && op1 <= 7
        && crn <= 15
        && crm <= 15
        && op2 <= 7
    {
        return Some((op0 << 14) | (op1 << 11) | (crn << 7) | (crm << 3) | op2);
    }
    None
}

/// The (op1, op2) selector of an MSR-immediate PSTATE field, or None if the
/// name is an ordinary system register. The immediate form is
/// `1101 0101 0000 0 op1 0100 CRm op2 11111` with CRm the 4-bit operand;
/// `daifset` / `daifclr` mask and unmask interrupts, the common handler idiom.
fn pstate_field(name: &str) -> Option<(u16, u16)> {
    Some(match name.to_ascii_lowercase().as_str() {
        "spsel" => (0, 5),
        "daifset" => (3, 6),
        "daifclr" => (3, 7),
        "uao" => (0, 3),
        "pan" => (0, 4),
        "dit" => (3, 2),
        "ssbs" => (3, 1),
        "tco" => (3, 4),
        "allint" => (1, 0),
        _ => return None,
    })
}

/// The base word of a `dc` / `ic` / `at` / `tlbi` system operation
/// (`0xD5080000 | op1<<16 | CRn<<12 | CRm<<8 | op2<<5`, no Rt), or None if the
/// mnemonic/op pair is not a known one.
pub fn sysop_base(mnem: &str, op: &str) -> Option<u32> {
    use super::sysreg_a64_table::{AT_OPS, DC_OPS, IC_OPS, TLBI_OPS};
    let table = match mnem {
        "dc" => DC_OPS,
        "ic" => IC_OPS,
        "at" => AT_OPS,
        "tlbi" => TLBI_OPS,
        _ => return None,
    };
    let lower = op.to_ascii_lowercase();
    let i = table
        .binary_search_by_key(&lower.as_str(), |&(n, _)| n)
        .ok()?;
    let sel = u32::from(table[i].1);
    Some(sysop_word(
        sel >> 11,
        (sel >> 7) & 15,
        (sel >> 3) & 15,
        sel & 7,
    ))
}

/// The `sys` base word for an (op1, CRn, CRm, op2) selector, Rt left zero.
fn sysop_word(op1: u32, crn: u32, crm: u32, op2: u32) -> u32 {
    0xD508_0000 | (op1 << 16) | (crn << 12) | (crm << 8) | (op2 << 5)
}

/// The base word of a `sys #op1, cN, cM, #op2` operand list (`op1`, `crn`,
/// `crm`, `op2` fields, Rt left zero), or None if a field is malformed / out of
/// range. `#` on the immediates is optional.
fn sys_op_base(op1: &str, crn: &str, crm: &str, op2: &str) -> Option<u32> {
    let imm = |t: &str| -> Option<u32> {
        parse_int(t.strip_prefix('#').unwrap_or(t))
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v <= 7)
    };
    let cn = |t: &str| -> Option<u32> {
        t.strip_prefix('c')
            .or_else(|| t.strip_prefix('C'))
            .and_then(|d| d.parse::<u32>().ok())
            .filter(|v| *v <= 15)
    };
    let (op1, crn, crm, op2) = (imm(op1)?, cn(crn)?, cn(crm)?, imm(op2)?);
    Some(sysop_word(op1, crn, crm, op2))
}

/// The 4-bit CRm value of a `dmb` / `dsb` barrier option, or None if the
/// name is not one. `isb` takes only `sy`; `clrex` only a numeric imm.
/// The spelling of PSTATE field `(op1, op2)` in `msr <field>, #imm`.
fn pstate_name(op1: u16, op2: u16) -> &'static str {
    match (op1, op2) {
        (0, 5) => "SPSel",
        (3, 6) => "DAIFSet",
        (3, 7) => "DAIFClr",
        (0, 3) => "UAO",
        (0, 4) => "PAN",
        (3, 2) => "DIT",
        (3, 1) => "SSBS",
        (3, 4) => "TCO",
        _ => "ALLINT",
    }
}

/// The text of barrier `mnem` with option `crm`: a named domain, the
/// speculation barriers `dsb #0` / `dsb #4` are, or the bare number.
fn barrier_text(mnem: &str, crm: u32) -> String {
    const NAMES: [(u32, &str); 12] = [
        (15, "sy"),
        (14, "st"),
        (13, "ld"),
        (11, "ish"),
        (10, "ishst"),
        (9, "ishld"),
        (7, "nsh"),
        (6, "nshst"),
        (5, "nshld"),
        (3, "osh"),
        (2, "oshst"),
        (1, "oshld"),
    ];
    let name = NAMES.iter().find(|(v, _)| *v == crm).map(|(_, n)| *n);
    match (mnem, crm, name) {
        ("dsb", 0, _) => String::from("ssbb"),
        ("dsb", 4, _) => String::from("pssbb"),
        ("dmb" | "dsb", _, Some(n)) => format!("{mnem} {n}"),
        ("isb" | "clrex", 15, _) => String::from(mnem),
        ("clrex", _, _) => format!("clrex #{crm:#x}"),
        _ => format!("{mnem} #{crm}"),
    }
}

fn barrier_option(name: &str) -> Option<u32> {
    Some(match name.to_ascii_lowercase().as_str() {
        "sy" => 15,
        "st" => 14,
        "ld" => 13,
        "ish" => 11,
        "ishst" => 10,
        "ishld" => 9,
        "nsh" => 7,
        "nshst" => 6,
        "nshld" => 5,
        "osh" => 3,
        "oshst" => 2,
        "oshld" => 1,
        _ => return None,
    })
}

/// The 5-bit prefetch-operation code of a `prfm` op name
/// (`<pld|pli|pst><l1|l2|l3><keep|strm>` = type<<3 | target<<1 | policy), or
/// None if the name is not one.
fn prfop_code(name: &str) -> Option<u32> {
    let n = name.to_ascii_lowercase();
    if n.len() != 9 {
        return None;
    }
    let ty = match &n[0..3] {
        "pld" => 0u32,
        "pli" => 1,
        "pst" => 2,
        _ => return None,
    };
    let target = match &n[3..5] {
        "l1" => 0u32,
        "l2" => 1,
        "l3" => 2,
        _ => return None,
    };
    let policy = match &n[5..9] {
        "keep" => 0u32,
        "strm" => 1,
        _ => return None,
    };
    Some((ty << 3) | (target << 1) | policy)
}

/// One instruction of a parsed template.
#[derive(Debug, Clone, Default)]
pub struct AsmInsnA64 {
    /// Empty for a raw-byte piece (`bytes` carries the payload) and for a
    /// local-label definition (`label_def` carries the number); the whole
    /// text of an instruction the parser encodes itself.
    pub mnemonic: String,
    pub operands: Vec<AsmOpndA64>,
    /// Literal bytes for a raw-byte piece; empty for a mnemonic.
    pub bytes: Vec<u8>,
    /// A local-label definition `N:`; the emitter records the code offset it
    /// stands at.
    pub label_def: Option<u32>,
    /// For a direct `bl` / `b` to a bare identifier (`bl schedule`), the target
    /// symbol name; the emitter resolves it to a rel26 through the same fixup
    /// pass as a compiler-emitted call. `None` for every other instruction.
    pub sym_target: Option<String>,
    /// A layout directive (`.balign`, `.skip`, `.org`, ...), which moves the
    /// location counter rather than depositing an encoding, or a `.reloc` /
    /// `.tlsdesccall`. Carried in the section engine's form so both paths
    /// lay it down the same way.
    pub layout: Option<crate::badc_codegen::asm::AsmSectionItem>,
}

impl AsmInsnA64 {
    /// An instruction the encoder builds from its mnemonic and operands.
    fn op(mnemonic: &str, operands: Vec<AsmOpndA64>) -> Self {
        Self {
            mnemonic: String::from(mnemonic),
            operands,
            ..Self::default()
        }
    }

    /// An instruction encoded here: its text and its word.
    fn word(text: String, word: u32) -> Self {
        Self {
            mnemonic: text,
            bytes: word.to_le_bytes().to_vec(),
            ..Self::default()
        }
    }
}

/// A condition-code mnemonic, in either case, to its 4-bit encoding.
pub(crate) fn cond_code(name: &str) -> Option<u8> {
    Some(match name.to_ascii_lowercase().as_str() {
        "eq" => 0,
        "ne" => 1,
        "cs" | "hs" => 2,
        "cc" | "lo" => 3,
        "mi" => 4,
        "pl" => 5,
        "vs" => 6,
        "vc" => 7,
        "hi" => 8,
        "ls" => 9,
        "ge" => 10,
        "lt" => 11,
        "gt" => 12,
        "le" => 13,
        "al" => 14,
        "nv" => 15,
        _ => return None,
    })
}

/// The condition of a conditional branch, spelled `b.<cond>` or `b<cond>`.
pub fn branch_cond(mnem: &str) -> Option<u8> {
    (mnem.strip_prefix("b.").or_else(|| mnem.strip_prefix('b'))).and_then(cond_code)
}

/// A general register token: `(number, is64, written as sp)`.
fn parse_reg(tok: &str) -> Option<(u8, bool, bool)> {
    match tok {
        "sp" => return Some((31, true, true)),
        "xzr" => return Some((31, true, false)),
        "wsp" => return Some((31, false, true)),
        "wzr" => return Some((31, false, false)),
        // The AAPCS64 names for the procedure-call registers (6.2).
        "ip0" => return Some((16, true, false)),
        "ip1" => return Some((17, true, false)),
        "fp" => return Some((29, true, false)),
        "lr" => return Some((30, true, false)),
        _ => {}
    }
    let (is64, rest) = match tok.as_bytes().first()? {
        b'x' => (true, &tok[1..]),
        b'w' => (false, &tok[1..]),
        _ => return None,
    };
    let n: u8 = rest.parse().ok()?;
    (n <= 30).then_some((n, is64, false))
}

/// The 3-bit extend selector of an `<extend> {#amount}` operand group.
fn extend_option(kw: &str) -> Option<u8> {
    Some(match kw {
        "uxtb" => 0,
        "uxth" => 1,
        "uxtw" => 2,
        "uxtx" => 3,
        "sxtb" => 4,
        "sxth" => 5,
        "sxtw" => 6,
        "sxtx" => 7,
        _ => return None,
    })
}

/// A SIMD/FP register: `d0`..`d31` (returns `is_d = true`) or `s0`..`s31`
/// (`is_d = false`). `sp`/`sN`-vs-`s` is disambiguated by the numeric parse.
fn parse_vreg(tok: &str) -> Option<(u8, bool)> {
    let (is_d, rest) = match tok.as_bytes().first()? {
        b'd' => (true, &tok[1..]),
        b's' => (false, &tok[1..]),
        _ => return None,
    };
    let n: u8 = rest.parse().ok()?;
    (n <= 31).then_some((n, is_d))
}

/// The 128-bit SIMD register `q0`..`q31`.
fn parse_qreg(tok: &str) -> Option<u8> {
    let n: u8 = tok.strip_prefix('q')?.parse().ok()?;
    (n <= 31).then_some(n)
}

/// A byte/half scalar-SIMD register `b0`..`b31` / `h0`..`h31` (the `s`/`d`
/// views are `VReg`). Returns the register number and the element-size log2.
fn parse_vscalar(tok: &str) -> Option<(u8, u8)> {
    let (size, rest) = match tok.as_bytes().first()? {
        b'b' => (0u8, &tok[1..]),
        b'h' => (1, &tok[1..]),
        _ => return None,
    };
    let n: u8 = rest.parse().ok()?;
    (n <= 31).then_some((n, size))
}

/// Resolve an AArch64 clobber register name to `(is_fp, number)`. GP names
/// (`x0`..`x30`, `w0`..`w30`, `sp`) map to the GP file; the SIMD/FP views
/// (`b`/`h`/`s`/`d`/`q`/`vN`) map to the FP file. Returns None for a name that
/// is not a register (e.g. `cc`).
pub(crate) fn clobber_reg_name(name: &str) -> Option<(bool, u8)> {
    if let Some((num, ..)) = parse_reg(name) {
        return Some((false, num));
    }
    if let Some((num, _)) = parse_vreg(name) {
        return Some((true, num));
    }
    if let Some(num) = parse_qreg(name) {
        return Some((true, num));
    }
    if let Some((num, _)) = parse_vscalar(name) {
        return Some((true, num));
    }
    // A bare `vN` names the same SIMD register file as `dN`/`qN`.
    if let Some(num) = name.strip_prefix('v').and_then(|s| s.parse::<u8>().ok())
        && num <= 31
    {
        return Some((true, num));
    }
    None
}

/// The `(gpr, fpr)` masks a clobber name names, none for an SVE predicate, FFR,
/// ZA, ZT0 or FPMR ([`crate::badc_codegen::clobber_registers`]).
pub(crate) fn clobber_by_name(name: &str) -> Option<(u32, u32)> {
    use crate::badc_codegen::clobber_index as index;
    let numbered = |prefixes: &[&str], max: u32| {
        prefixes
            .iter()
            .find_map(|p| name.strip_prefix(p).and_then(index))
            .filter(|&n| n <= max)
    };
    match name {
        "sp" | "wsp" => return Some((1 << 31, 0)),
        "fp" => return Some((1 << 29, 0)),
        "lr" => return Some((1 << 30, 0)),
        "ffr" | "za" | "zt0" | "fpmr" => return Some((0, 0)),
        _ => {}
    }
    if let Some(n) = numbered(&["x", "w", "r"], 30) {
        return Some((1 << n, 0));
    }
    if let Some(n) = numbered(&["v", "q", "d", "s", "h", "b", "z"], 31) {
        return Some((0, 1 << n));
    }
    numbered(&["pn", "p"], 15).map(|_| (0, 0))
}

/// The `(gpr, fpr)` masks of the registers instruction `name` writes without
/// an operand naming them (Arm ARM C6.2): the branch-with-link forms and the
/// LR-signing hints write x30, the `1716` pointer-authentication hints x17.
pub(crate) fn implicit_writes(name: &str) -> (u32, u32) {
    match name {
        "bl" | "blr" | "blraa" | "blraaz" | "blrab" | "blrabz" | "paciasp" | "pacibsp"
        | "autiasp" | "autibsp" | "paciaz" | "pacibz" | "autiaz" | "autibz" | "xpaclri" => {
            (1 << 30, 0)
        }
        "pacia1716" | "pacib1716" | "autia1716" | "autib1716" => (1 << 17, 0),
        _ => (0, 0),
    }
}

/// The masks of gcc 16's register `n` (`REGISTER_NAMES`, config/aarch64/aarch64.h)
/// or clang 22's (`GCCRegNames`, lib/Basic/Targets/AArch64.cpp).
pub(crate) fn numbered_clobber(n: u32, clang: bool) -> Option<(u32, u32)> {
    Some(match (clang, n) {
        (_, 0..=31) => (1 << n, 0),
        (false, 32..=63) => (0, 1 << (n - 32)),
        (false, 64..=94) | (true, 192..=225) => (0, 0),
        (true, 32..=63) => (1 << (n - 32), 0),
        (true, 64..=191) => (0, 1 << (n % 32)),
        _ => return None,
    })
}

/// Parse a decimal floating-point immediate (e.g. `1.5`, `-2.0`) to its 8-bit
/// VFP encoding, or None if the value is not one of the representable
/// +/-(16+m)/16 * 2^e forms (m in 0..=15, e in -3..=4). Uses exact rational
/// arithmetic on the decimal (num/den, den a power of ten) to avoid rounding.
fn parse_fp_imm(s: &str) -> Option<u8> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    // A decimal exponent, which gcc writes on every one (`1.0e+0`).
    let (s, exp10) = match s.split_once(['e', 'E']) {
        Some((mantissa, exp)) => (mantissa, exp.parse::<i32>().ok()?),
        None => (s, 0),
    };
    let (int_part, frac_part) = s.split_once('.').unwrap_or((s, ""));
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    let mut num: i64 = 0;
    for c in int_part.bytes().chain(frac_part.bytes()) {
        if !c.is_ascii_digit() {
            return None;
        }
        num = num.checked_mul(10)?.checked_add((c - b'0') as i64)?;
    }
    if num == 0 {
        return None; // 0.0 is not representable (its own fcmp marker elsewhere)
    }
    let mut den: i64 = 1;
    for _ in 0..frac_part.len() {
        den = den.checked_mul(10)?;
    }
    for _ in 0..exp10.unsigned_abs() {
        match exp10 > 0 {
            true => num = num.checked_mul(10)?,
            false => den = den.checked_mul(10)?,
        }
    }
    // value = num/den = (16+m) * 2^(e-4); for each e, num * 2^(4-e) must be a
    // multiple of den whose quotient is in 16..=31.
    for e in -3i32..=4 {
        let scaled = num.checked_mul(1i64 << (4 - e))?;
        if scaled % den != 0 {
            continue;
        }
        let q = scaled / den;
        if (16..=31).contains(&q) {
            let m = (q - 16) as u8;
            let exp3 = (if e <= 0 { 4u8 } else { 0 }) | (((e + 3) & 3) as u8);
            return Some((if neg { 0x80u8 } else { 0 }) | (exp3 << 4) | m);
        }
    }
    None
}

/// A vector arrangement name, in either case, to (element-size log2, 128-bit
/// flag).
fn arrangement(arr: &str) -> Option<(u8, bool)> {
    Some(match arr.to_ascii_lowercase().as_str() {
        "8b" => (0, false),
        "16b" => (0, true),
        "4h" => (1, false),
        "8h" => (1, true),
        "2s" => (2, false),
        "4s" => (2, true),
        "1d" => (3, false),
        "2d" => (3, true),
        // The 128-bit single element `.1q` (size log2 4) exists only as the
        // pmull/pmull2 destination; other arms bound size to 0..3 and reject it.
        "1q" => (4, true),
        _ => return None,
    })
}

/// The element-size log2 of a lane suffix (`b`/`h`/`s`/`d`, either case).
fn element_size(letter: &str) -> Option<u8> {
    Some(match letter.to_ascii_lowercase().as_str() {
        "b" => 0,
        "h" => 1,
        "s" => 2,
        "d" => 3,
        _ => return None,
    })
}

/// An SVE register `<prefix>N` below `count` (`z0`..`z31`, `p0`..`p15`),
/// case-blind, with the element-size log2 of a `.b`/`.h`/`.s`/`.d` suffix.
fn parse_sve_reg(tok: &str, prefix: char, count: u8) -> Option<(u8, Option<u8>)> {
    let rest = tok
        .strip_prefix(prefix)
        .or_else(|| tok.strip_prefix(prefix.to_ascii_uppercase()))?;
    let (digits, size) = match rest.split_once('.') {
        Some((digits, "q" | "Q")) if prefix == 'z' => (digits, Some(4)),
        Some((digits, letter)) => (digits, Some(element_size(&letter.to_ascii_lowercase())?)),
        None => (rest, None),
    };
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let num = digits.parse::<u8>().ok().filter(|&n| n < count)?;
    Some((num, size))
}

/// The body of an SME ZA array vector `za[Wv, #off]`, the `#` optional: the
/// select register as a W register or an operand reference, and the offset.
fn parse_za_vec(inner: &str) -> Result<AsmOpndA64, String> {
    let bad = || format!("inline asm: bad ZA array vector `za[{inner}]`");
    let [select, off] = split_operands(inner)[..] else {
        return Err(bad());
    };
    let select = match parse_operand(select)? {
        AsmOpndA64::Reg {
            num, is64: false, ..
        } => MemBase::Reg(num),
        AsmOpndA64::Ref { idx, .. } => MemBase::Ref(idx),
        _ => return Err(bad()),
    };
    let off = crate::badc_codegen::asm::eval_const_expr_ops(
        off.strip_prefix('#').unwrap_or(off).trim(),
        &|_| None,
    )
    .ok_or_else(bad)?;
    Ok(AsmOpndA64::ZaVec { select, off })
}

/// A SIMD vector-arrangement register `vN.T` (e.g. `v5.4s`): the register
/// number, the element-size log2, and the 128-bit flag.
fn parse_vec_reg(tok: &str) -> Option<(u8, u8, bool)> {
    let (num_s, arr) = tok.strip_prefix('v')?.split_once('.')?;
    let num: u8 = num_s.parse().ok()?;
    if num > 31 {
        return None;
    }
    let (size, q) = arrangement(arr)?;
    Some((num, size, q))
}

/// The register of `vN.2h`.
fn parse_vec_pair(tok: &str) -> Option<u8> {
    let (num, arr) = tok.strip_prefix('v')?.split_once('.')?;
    let num = num.parse().ok().filter(|&n| n < 32)?;
    arr.eq_ignore_ascii_case("2h").then_some(num)
}

/// The size log2 of the lanes that `T` names in `vN.T[index]`. A dot product's
/// group of four bytes or two halfwords is a word.
fn lane_size(name: &str) -> Option<u8> {
    match name.to_ascii_lowercase().as_str() {
        "4b" | "2h" => Some(2),
        _ => element_size(name),
    }
}

/// Parse a single SIMD element `vN.T[index]` (e.g. `v5.s[3]`) into register
/// number, element-size log2, and lane index. The element letter selects the
/// size; the bracketed index selects the lane, checked against the lane count.
fn parse_vec_elem(tok: &str) -> Option<(u8, u8, u8)> {
    let (num_s, rest) = tok.strip_prefix('v')?.split_once('.')?;
    let num: u8 = num_s.parse().ok()?;
    if num > 31 {
        return None;
    }
    let (letter, idx_s) = rest.split_once('[')?;
    let size = lane_size(letter)?;
    let index: u8 = idx_s.strip_suffix(']')?.trim().parse().ok()?;
    if index >= (16u8 >> size) {
        return None;
    }
    Some((num, size, index))
}

/// Split a lane list `{..}[i]` into its brace body and the lane index, checked
/// against the lane count of `size`.
fn split_lane_list(tok: &str) -> Option<(&str, u8, u8)> {
    let (body, lane_part) = tok.strip_prefix('{')?.split_once('}')?;
    let lane = lane_part
        .trim()
        .strip_prefix('[')?
        .strip_suffix(']')?
        .trim();
    let index: u8 = lane.parse().ok()?;
    // The element letter is the same for every register of the list, so read
    // the size off the first one to bound the index.
    let letter = body
        .split(&[',', '-'][..])
        .next()?
        .trim()
        .split_once('.')?
        .1;
    let size = element_size(letter.trim())?;
    if index >= (16u8 >> size) {
        return None;
    }
    Some((body, size, index))
}

/// One member of a lane list: `vN.<b|h|s|d>`, which names an element size
/// rather than an arrangement.
fn parse_vec_elem_reg(tok: &str) -> Option<(u8, u8)> {
    let (num_s, letter) = tok.strip_prefix('v')?.split_once('.')?;
    let num: u8 = num_s.trim().parse().ok()?;
    if num > 31 {
        return None;
    }
    Some((num, element_size(letter.trim())?))
}

/// Parse a register list with a lane `{v0.s, v1.s, ..}[2]` (or the range form
/// `{v0.s-v3.s}[2]`) into the first register number, the count (1..4), the
/// element-size log2, and the lane index. The registers must be consecutive
/// modulo 32 and share one element size. This is the operand of the
/// single-structure ld1..ld4/st1..st4; the lane rides outside the braces,
/// unlike the arrangement lists `parse_vec_list` handles.
fn parse_vec_list_lane(tok: &str) -> Option<(u8, u8, u8, u8)> {
    let (body, size, index) = split_lane_list(tok)?;
    let inner = body.trim();
    let regs: Vec<(u8, u8)> = if let Some((lo, hi)) = inner.split_once('-') {
        let (f, fs) = parse_vec_elem_reg(lo.trim())?;
        let (l, ls) = parse_vec_elem_reg(hi.trim())?;
        if fs != ls {
            return None;
        }
        let count = (l.wrapping_sub(f) & 31) as usize + 1;
        (0..count)
            .map(|i| (f.wrapping_add(i as u8) & 31, fs))
            .collect()
    } else {
        inner
            .split(',')
            .map(|p| parse_vec_elem_reg(p.trim()))
            .collect::<Option<Vec<_>>>()?
    };
    if regs.is_empty() || regs.len() > 4 {
        return None;
    }
    let (first, _) = regs[0];
    for (i, &(n, s)) in regs.iter().enumerate() {
        if s != size || n != (first.wrapping_add(i as u8) & 31) {
            return None;
        }
    }
    Some((first, regs.len() as u8, size, index))
}

/// Parse a SIMD register list `{v0.T, v1.T, ..}` or the range form
/// `{v0.T-v3.T}` into the first register number, the count (1..4), and the
/// shared arrangement. The registers must be consecutive (modulo 32) and share
/// one arrangement.
fn parse_vec_list(tok: &str) -> Option<(u8, u8, u8, bool)> {
    let inner = tok.strip_prefix('{')?.strip_suffix('}')?.trim();
    let regs: Vec<(u8, u8, bool)> = if let Some((lo, hi)) = inner.split_once('-') {
        let (f, fs, fq) = parse_vec_reg(lo.trim())?;
        let (l, ls, lq) = parse_vec_reg(hi.trim())?;
        if fs != ls || fq != lq {
            return None;
        }
        let count = (l.wrapping_sub(f) & 31) as usize + 1;
        (0..count)
            .map(|i| (f.wrapping_add(i as u8) & 31, fs, fq))
            .collect()
    } else {
        inner
            .split(',')
            .map(|p| parse_vec_reg(p.trim()))
            .collect::<Option<Vec<_>>>()?
    };
    if regs.is_empty() || regs.len() > 4 {
        return None;
    }
    let (first, size, q) = regs[0];
    for (i, &(n, s, qq)) in regs.iter().enumerate() {
        if s != size || qq != q || n != (first.wrapping_add(i as u8) & 31) {
            return None;
        }
    }
    Some((first, regs.len() as u8, size, q))
}

/// An SVE register list `{zN.T, ..}` or `{zN.T-zM.T}`: up to four
/// consecutive registers (wrapping from z31 to z0) of one element size.
fn parse_sve_list(tok: &str) -> Option<(u8, u8, u8)> {
    let inner = tok.strip_prefix('{')?.strip_suffix('}')?.trim();
    let regs = |p: &str| match parse_sve_reg(p.trim(), 'z', 32)? {
        (n, Some(s)) => Some((n, s)),
        _ => None,
    };
    let list: Vec<(u8, u8)> = if let Some((lo, hi)) = inner.split_once('-') {
        let ((f, fs), (l, ls)) = (regs(lo)?, regs(hi)?);
        if fs != ls {
            return None;
        }
        (0..=(l.wrapping_sub(f) & 31))
            .map(|i| ((f + i) & 31, fs))
            .collect()
    } else {
        inner.split(',').map(regs).collect::<Option<Vec<_>>>()?
    };
    let &(first, size) = list.first()?;
    let consecutive = list
        .iter()
        .enumerate()
        .all(|(i, &(n, s))| s == size && n == (first + i as u8) & 31);
    (list.len() <= 4 && consecutive).then_some((first, list.len() as u8, size))
}

/// An SVE address with a vector part: `[zN.T{, #off}]` or `[Xn|SP, zM.T{,
/// <mod> {#amount}}]`. `None` when no part is a vector; `Some(None)` when
/// one is and the rest is malformed.
fn parse_sve_vector_address(parts: &[&str]) -> Option<Option<AsmOpndA64>> {
    let zreg = |t: &str| match parse_sve_reg(t.trim(), 'z', 32) {
        Some((n, Some(s))) => Some((n, s)),
        _ => None,
    };
    if let Some((base, size)) = zreg(parts[0]) {
        let off = match parts.get(1) {
            None => Some(0),
            Some(o) => o.trim().strip_prefix('#').and_then(parse_int),
        };
        return Some(
            off.filter(|_| parts.len() <= 2)
                .map(|off| AsmOpndA64::ZMem { base, size, off }),
        );
    }
    let (index, size) = zreg(parts.get(1)?)?;
    let base = match parse_reg(parts[0].trim()) {
        Some((num, true, _)) => num,
        _ => return Some(None),
    };
    let (ext, amount) = match parts.get(2).map(|m| m.trim().to_ascii_lowercase()) {
        None => (0, None),
        Some(m) => {
            let (kind, rest) = m.split_once([' ', '\t', '#']).unwrap_or((m.as_str(), ""));
            let ext = match kind {
                "lsl" => 1,
                "uxtw" => 2,
                "sxtw" => 3,
                _ => return Some(None),
            };
            let rest = rest.trim().trim_start_matches('#');
            let amount = if rest.is_empty() {
                None
            } else {
                match parse_int(rest).and_then(|a| u8::try_from(a).ok()) {
                    Some(a) => Some(a),
                    None => return Some(None),
                }
            };
            (ext, amount)
        }
    };
    Some(Some(AsmOpndA64::ZMemReg {
        base,
        index,
        size,
        ext,
        amount,
    }))
}

/// An assembler integer operand: a literal or an assembler constant expression
/// (`(1 << 16)`, `4 * 0`). Operand references do not appear here, so the
/// expression resolver yields None for them.
fn parse_int(s: &str) -> Option<i64> {
    crate::badc_codegen::asm::eval_const_expr(s.trim())
}

/// Split an operand list on commas, but not commas inside `[...]` / `{...}`
/// or double-quoted symbol names.
fn split_operands(rest: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    let (mut quoted, mut esc) = (false, false);
    for (i, c) in rest.char_indices() {
        if quoted {
            match c {
                _ if esc => esc = false,
                '\\' => esc = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            '[' | '{' => depth += 1,
            ']' | '}' => depth -= 1,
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

/// Parse a `[base]` / `[base, #off]` memory reference; `pre` is the pre-index
/// writeback (`[base, #off]!`).
fn parse_mem(inner: &str, pre: bool) -> Result<AsmOpndA64, String> {
    let parts = split_operands(inner);
    if parts.is_empty() || parts.len() > 3 {
        return Err(format!("inline asm: bad memory operand `[{inner}]`"));
    }
    if !pre && let Some(sve) = parse_sve_vector_address(&parts) {
        return sve.ok_or_else(|| format!("inline asm: bad SVE address `[{inner}]`"));
    }
    let mem_base = |tok: &str| match parse_operand(tok) {
        Ok(AsmOpndA64::Ref { idx, .. }) => Ok(MemBase::Ref(idx)),
        Ok(AsmOpndA64::Reg { num, .. }) => Ok(MemBase::Reg(num)),
        _ => Err(format!("inline asm: expected a register `[{inner}]`")),
    };
    let base = mem_base(parts[0])?;
    // `[base, sym@PAGEOFF]`: Apple's spelling of the same field.
    if parts.len() == 2
        && let Some((expr, SymSpec::Lo12)) = apple_page_operand(parts[1])
    {
        if pre {
            return Err(format!(
                "inline asm: `@PAGEOFF` has no writeback `[{inner}]`"
            ));
        }
        return Ok(AsmOpndA64::MemSymLo12 {
            base,
            expr,
            spec: SymSpec::Lo12,
        });
    }
    // `[base, :lo12:sym]`: the symbol's low 12 bits as the scaled immediate;
    // `[base, :got_lo12:sym]`, those of its GOT slot; `[base,
    // :tprel_lo12_nc:sym]`, a thread-local operator's.
    let field = parts.get(1).map(|p| p.strip_prefix('#').unwrap_or(p));
    let lo12 = field.and_then(|f| {
        let (name, rest) = f.strip_prefix(':')?.split_once(':')?;
        let spec = match name {
            "lo12" => SymSpec::Lo12,
            "got_lo12" => SymSpec::Got,
            _ => SymSpec::Tls(TlsOp::parse(name)?),
        };
        Some((name, rest, spec))
    });
    if parts.len() == 2
        && let Some((op, rest, spec)) = lo12
    {
        if pre {
            return Err(format!("inline asm: `:{op}:` has no writeback `[{inner}]`"));
        }
        let expr = split_sym_addend(rest)
            .ok_or_else(|| format!("inline asm: bad `:{op}:` symbol `[{inner}]`"))?;
        return Ok(AsmOpndA64::MemSymLo12 {
            base,
            expr: String::from(expr),
            spec,
        });
    }
    // A second part that is a register or an operand reference is an index:
    // the register-offset form `[base, Rm{, <extend> #s}]`. The `#` on an
    // offset is optional, so a bare integer (`[x4, -16]`) or label
    // difference (`[sp, .L1 - .L0]`) is an offset, not an index.
    let index = match parts.get(1).filter(|p| !p.starts_with('#')) {
        Some(p) => match parse_operand(p) {
            Ok(o @ (AsmOpndA64::Reg { .. } | AsmOpndA64::Ref { .. })) => Some(o),
            _ if crate::badc_codegen::asm::eval_const_expr_ops(p, &|_| None).is_some()
                || is_layout_expr(p) =>
            {
                None
            }
            Ok(_) => return Err(format!("inline asm: bad index register `{p}`")),
            Err(e) => return Err(e),
        },
        None => None,
    };
    if let Some(index) = index {
        if pre {
            return Err(format!(
                "inline asm: register offset has no writeback `[{inner}]`"
            ));
        }
        let (index, idx_is64) = match index {
            // The index field reads 31 as the zero register, never as SP.
            AsmOpndA64::Reg { sp: true, .. } => {
                return Err(format!(
                    "inline asm: sp is not an index register `[{inner}]`"
                ));
            }
            AsmOpndA64::Reg { num, is64, .. } => (MemBase::Reg(num), is64),
            AsmOpndA64::Ref { idx, is64 } => (MemBase::Ref(idx), is64.unwrap_or(true)),
            _ => return Err(format!("inline asm: bad index register `{}`", parts[1])),
        };
        let (option, shift) = if parts.len() == 3 {
            parse_extend(parts[2], idx_is64)?
        } else if idx_is64 {
            (0b011, None) // LSL / UXTX #0
        } else {
            return Err(format!(
                "inline asm: a 32-bit index needs uxtw/sxtw `[{inner}]`"
            ));
        };
        return Ok(AsmOpndA64::MemReg {
            base,
            index,
            option,
            shift,
        });
    }
    // `[base, #imm, mul vl]`: the SVE and SME loads and stores count the
    // offset in vector or predicate lengths; they have no writeback form.
    if parts.len() == 3 {
        let mul_vl = parts[2]
            .split_ascii_whitespace()
            .map(str::to_ascii_lowercase)
            .eq(["mul", "vl"]);
        let expr = parts[1].strip_prefix('#').unwrap_or(parts[1]).trim();
        return match crate::badc_codegen::asm::eval_const_expr_ops(expr, &|_| None) {
            Some(off) if mul_vl && !pre => Ok(AsmOpndA64::MemVl { base, off }),
            _ => Err(format!("inline asm: bad memory operand `[{inner}]`")),
        };
    }
    let off = if parts.len() == 2 {
        // The offset is an assembler constant expression, not just a literal
        // (`[xN, #4 * 0]` folds to 0), with the `#` optional. Operand
        // references do not appear in an offset, so the resolver yields None.
        let expr = parts[1].strip_prefix('#').unwrap_or(parts[1]).trim();
        match crate::badc_codegen::asm::eval_const_expr_ops(expr, &|_| None) {
            Some(v) => v,
            // An expression over labels: the value is the section layout's.
            None if is_layout_expr(expr) => {
                return Ok(AsmOpndA64::MemExpr {
                    base,
                    expr: String::from(expr),
                    pre,
                });
            }
            None => return Err(format!("inline asm: bad memory offset `{}`", parts[1])),
        }
    } else {
        0
    };
    Ok(AsmOpndA64::Mem { base, off, pre })
}

/// Parse the index extend of a register-offset memory operand (`<kw> {#amt}`).
/// The keyword resolves to the 3-bit option and must match the index width:
/// `uxtw`/`sxtw` take a 32-bit index, `lsl`/`uxtx`/`sxtx` a 64-bit one.
fn parse_extend(spec: &str, idx_is64: bool) -> Result<(u8, Option<u8>), String> {
    let spec = spec.to_ascii_lowercase();
    let mut it = spec.split_ascii_whitespace();
    let kw = it.next().unwrap_or("");
    let option = match kw {
        "lsl" => 0b011,
        // The index takes the word and doubleword extends only.
        _ => extend_option(kw)
            .filter(|o| matches!(o, 0b010 | 0b011 | 0b110 | 0b111))
            .ok_or_else(|| format!("inline asm: bad index extend `{kw}`"))?,
    };
    if (option & 1 == 1) != idx_is64 {
        return Err(format!(
            "inline asm: extend `{kw}` does not match the index width"
        ));
    }
    let shift = match it.next() {
        Some(a) => Some(
            shift_amount(a)
                .filter(|v| (0..=4).contains(v))
                .ok_or_else(|| format!("inline asm: bad index shift `{a}`"))? as u8,
        ),
        None => None,
    };
    Ok((option, shift))
}

/// The amount of a shift / extend modifier. The `#` is optional here as on an
/// immediate operand, so `lsl 12` and `lsl #12` are one form.
fn shift_amount(rest: &str) -> Option<i64> {
    let rest = rest.trim();
    parse_int(rest.strip_prefix('#').unwrap_or(rest))
}

/// Whether `mnem` counts SVE elements: `cnt`, `inc`, `dec` and the saturating
/// `sqinc`, `sqdec`, `uqinc`, `uqdec`, each by byte, halfword, word or
/// doubleword.
fn is_sve_count(mnem: &str) -> bool {
    matches!(mnem, "ptrue" | "ptrues")
        || ["cnt", "inc", "dec", "sqinc", "sqdec", "uqinc", "uqdec"]
            .iter()
            .any(|stem| {
                mnem.strip_prefix(stem)
                    .is_some_and(|t| matches!(t, "b" | "h" | "w" | "d"))
            })
}

/// The pattern or multiplier operand of an SVE element count, `None` for any
/// other token. A pattern is one of the architecture's names, case-blind, or
/// `#imm` in 0..=31; the multiplier is `mul #imm` (Arm ARM C8.2 predicate
/// constraints).
fn sve_count_operand(tok: &str) -> Result<Option<AsmOpndA64>, String> {
    let lower = tok.trim().to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("mul")
        && rest.starts_with([' ', '\t', '#'])
    {
        let v = shift_amount(rest).ok_or_else(|| format!("inline asm: bad multiplier `{tok}`"))?;
        return Ok(Some(AsmOpndA64::SveMul(v)));
    }
    if let Some(v) = lower.strip_prefix('#').and_then(parse_int) {
        return match u8::try_from(v).ok().filter(|p| *p < 32) {
            Some(p) => Ok(Some(AsmOpndA64::SvePattern(p))),
            None => Err(format!("inline asm: bad SVE pattern `{tok}`")),
        };
    }
    let pattern = match lower.as_str() {
        "pow2" => 0,
        "vl1" => 1,
        "vl2" => 2,
        "vl3" => 3,
        "vl4" => 4,
        "vl5" => 5,
        "vl6" => 6,
        "vl7" => 7,
        "vl8" => 8,
        "vl16" => 9,
        "vl32" => 10,
        "vl64" => 11,
        "vl128" => 12,
        "vl256" => 13,
        "mul4" => 29,
        "mul3" => 30,
        "all" => 31,
        _ => return Ok(None),
    };
    Ok(Some(AsmOpndA64::SvePattern(pattern)))
}

/// Apple's `sym@PAGE` (the page of the address, for `adrp`) and
/// `sym@PAGEOFF` (its offset in the page, the `:lo12:` field), with an addend
/// on either side of the specifier (`sym+16@PAGE`, `sym@PAGEOFF+16`).
fn apple_page_operand(tok: &str) -> Option<(String, SymSpec)> {
    let at = crate::badc_codegen::asm::find_unquoted_byte(tok, b'@')?;
    let (sym, rest) = (&tok[..at], &tok[at + 1..]);
    let (spec, addend) = match rest.get(..7) {
        Some(p) if p.eq_ignore_ascii_case("PAGEOFF") => (SymSpec::Lo12, &rest[7..]),
        _ => match rest.get(..4) {
            Some(p) if p.eq_ignore_ascii_case("PAGE") => (SymSpec::Addr, &rest[4..]),
            _ => return None,
        },
    };
    let expr = format!("{}{}", sym.trim(), addend.trim());
    let expr = split_sym_addend(&expr)?;
    Some((String::from(expr), spec))
}

/// The text after the keyword `kw` that starts `tok`, when the keyword is a
/// whole word: a shift or extend keyword, not a symbol spelled from one.
fn keyword_rest<'a>(tok: &'a str, kw: &str) -> Option<&'a str> {
    let rest = tok.strip_prefix(kw)?;
    (rest.is_empty() || rest.starts_with([' ', '\t', '#'])).then_some(rest)
}

/// Parse one operand token (already trimmed).
fn parse_operand(tok: &str) -> Result<AsmOpndA64, String> {
    // `=value`: the literal-pool request of `ldr`. No other operand starts
    // with `=`, so the expression carries through unparsed.
    if let Some(expr) = tok.strip_prefix('=') {
        return Ok(AsmOpndA64::LitPool(String::from(expr.trim())));
    }
    // `[...]` is an offset reference; `[...]!` a pre-index writeback.
    if let Some(inner) = tok.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        return parse_mem(inner, false);
    }
    if let Some(inner) = tok
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix('!'))
        .and_then(|t| t.strip_suffix(']'))
    {
        return parse_mem(inner, true);
    }
    // `#%N` / `#%cN`: the optional `#` before an operand reference, which an
    // `i` operand substitutes as its constant.
    if let Some(rest) = tok.strip_prefix('#')
        && rest.starts_with('%')
    {
        return match parse_operand(rest)? {
            r @ (AsmOpndA64::Ref { is64: None, .. } | AsmOpndA64::RefConst(_)) => Ok(r),
            _ => Err(format!("inline asm: bad immediate `{tok}`")),
        };
    }
    // The `#` on an immediate is optional, including on one written as a
    // relocation specifier (`#:lo12:sym`), so a `:`-led remainder falls through
    // to the specifier handling below.
    if let Some(rest) = tok.strip_prefix('#')
        && !rest.starts_with(':')
    {
        if let Some(v) = parse_int(rest) {
            return Ok(AsmOpndA64::Imm(v));
        }
        // A floating-point zero (`#0.0`) is the immediate form of fcmp/fcmpe;
        // it carries no other value, so it maps to the integer marker 0.
        if rest.bytes().any(|c| c == b'0')
            && rest
                .bytes()
                .all(|c| matches!(c, b'0' | b'.' | b'+' | b'-' | b'e' | b'E'))
        {
            return Ok(AsmOpndA64::Imm(0));
        }
        // A representable floating-point immediate (`fmov Vd, #1.5`).
        if let Some(fp) = parse_fp_imm(rest) {
            return Ok(AsmOpndA64::FpImm(fp));
        }
        // An expression over labels: the value is the section layout's.
        if is_layout_expr(rest.trim()) {
            return Ok(AsmOpndA64::ImmExpr(String::from(rest.trim())));
        }
        return Err(format!("inline asm: bad immediate `{tok}`"));
    }
    if let Some(rest) = tok.strip_prefix('%') {
        // `%lK`: an `asm goto` label-list reference.
        if let Some(digits) = rest.strip_prefix('l')
            && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            let k: u8 = digits
                .parse()
                .map_err(|_| format!("inline asm: bad goto-label reference `{tok}`"))?;
            return Ok(AsmOpndA64::GotoLabel(k));
        }
        // `%cN` / `%PN`: a bare-constant substitution.
        if let Some(&m) = rest.as_bytes().first()
            && matches!(m, b'c' | b'P')
            && rest.len() > 1
            && rest[1..].bytes().all(|c| c.is_ascii_digit())
        {
            let idx: u8 = rest[1..]
                .parse()
                .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
            return Ok(AsmOpndA64::RefConst(idx));
        }
        // `%aN`: operand N rendered as an address reference. The operand holds
        // an address in a general register, so this is the base-only memory
        // form `[xN]`.
        if let Some(digits) = rest.strip_prefix('a')
            && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            let idx: u8 = digits
                .parse()
                .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
            return Ok(AsmOpndA64::Mem {
                base: MemBase::Ref(idx),
                off: 0,
                pre: false,
            });
        }
        // `%N.T` (e.g. `%0.16b`): a vector-register view of operand N in the
        // named arrangement, or `%N.T[i]` naming one lane of it.
        if let Some((digits, arr)) = rest.split_once('.')
            && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            let idx: u8 = digits
                .parse()
                .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
            if let Some((elem, lane)) = arr.split_once('[')
                && let Some(lane) = lane.strip_suffix(']')
            {
                let Some(size) = lane_size(elem.trim()) else {
                    return Err(format!("inline asm: bad vector element `{tok}`"));
                };
                let Some(index) = parse_lane(lane, size) else {
                    return Err(format!("inline asm: bad lane index `{tok}`"));
                };
                return Ok(AsmOpndA64::RefVecElem { idx, size, index });
            }
            if arr.eq_ignore_ascii_case("2h") {
                return Ok(AsmOpndA64::RefVecPair(idx));
            }
            let Some((size, q)) = arrangement(arr) else {
                return Err(format!("inline asm: bad vector arrangement `{tok}`"));
            };
            return Ok(AsmOpndA64::RefVec { idx, size, q });
        }
        // `%qN`: the 128-bit q view of operand N.
        if let Some(digits) = rest.strip_prefix('q')
            && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            let idx: u8 = digits
                .parse()
                .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
            return Ok(AsmOpndA64::RefQ(idx));
        }
        // `%bN` / `%hN`: the byte and half views of a SIMD operand.
        if let Some((size, digits)) = match rest.as_bytes().first() {
            Some(b'b') => Some((0u8, &rest[1..])),
            Some(b'h') => Some((1, &rest[1..])),
            _ => None,
        } && !digits.is_empty()
            && digits.bytes().all(|c| c.is_ascii_digit())
        {
            let idx: u8 = digits
                .parse()
                .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
            return Ok(AsmOpndA64::RefScalar { idx, size });
        }
        // `%N` (natural width); the GP views `%wN` (32) / `%xN` (64); and the FP
        // scalar views `%sN` (single) / `%dN` (double). A view flag rides `is64`
        // (w/s = 32, x/d = 64) and the emitter resolves it against the operand's
        // register file (GP -> W/X, FP -> S/D).
        let (is64, digits) = match rest.as_bytes().first() {
            Some(b'w') | Some(b's') => (Some(false), &rest[1..]),
            Some(b'x') | Some(b'd') => (Some(true), &rest[1..]),
            _ => (None, rest),
        };
        let idx: u8 = digits
            .parse()
            .map_err(|_| format!("inline asm: bad operand reference `{tok}`"))?;
        return Ok(AsmOpndA64::Ref { idx, is64 });
    }
    // Register names, arrangements, shift and extend keywords and condition
    // codes read in either case; labels and symbols keep their spelling.
    let symbolic = tok;
    let folded = tok.to_ascii_lowercase();
    let tok = folded.as_str();
    // `lsl #n` shift modifier: the move-wide `hw` amount, the shifted-register
    // LSL kind, and the extended-register identity extend all spell it this
    // way, so it keeps its own operand kind.
    if let Some(rest) = keyword_rest(tok, "lsl") {
        let amt = shift_amount(rest).ok_or_else(|| format!("inline asm: bad shift `{tok}`"))?;
        return Ok(AsmOpndA64::Lsl(amt as u32));
    }
    if let Some(rest) = keyword_rest(tok, "msl") {
        let amt = shift_amount(rest).ok_or_else(|| format!("inline asm: bad shift `{tok}`"))?;
        return Ok(AsmOpndA64::Msl(amt as u32));
    }
    // The remaining shifted-register kinds `<lsr|asr|ror> #n`.
    if let Some(kind) = ["lsr", "asr", "ror"]
        .iter()
        .position(|kw| keyword_rest(tok, kw).is_some())
    {
        let kind = kind as u8 + 1;
        let amt = shift_amount(&tok[3..])
            .filter(|v| (0..64).contains(v))
            .ok_or_else(|| format!("inline asm: bad shift `{tok}`"))?;
        return Ok(AsmOpndA64::Shift {
            kind,
            amount: amt as u8,
        });
    }
    // An extended-register `<extend> {#n}` group; the amount defaults to 0.
    if let Some(option) = tok.get(..4).and_then(extend_option)
        && keyword_rest(tok, &tok[..4]).is_some()
    {
        let rest = tok[4..].trim();
        let amount = if rest.is_empty() {
            0
        } else {
            shift_amount(rest)
                .filter(|v| (0..=4).contains(v))
                .ok_or_else(|| format!("inline asm: bad extend amount `{tok}`"))? as u8
        };
        return Ok(AsmOpndA64::Extend { option, amount });
    }
    // `{%N.T}`: a one-register list whose register is an operand reference.
    if let Some(inner) = tok.strip_prefix('{').and_then(|t| t.strip_suffix('}'))
        && let Ok(AsmOpndA64::RefVec { idx, size, q }) = parse_operand(inner.trim())
    {
        return Ok(AsmOpndA64::RefVecList { idx, size, q });
    }
    // `{%N.T}[i]`: the same list with a lane, the single-structure operand. A
    // list of several operand references has no consecutive-register guarantee,
    // so the element letter must be the whole brace body.
    if let Some((body, lane_part)) = tok.strip_prefix('{').and_then(|t| t.split_once('}'))
        && let Some((digits, letter)) = body
            .trim()
            .strip_prefix('%')
            .and_then(|r| r.split_once('.'))
        && !digits.is_empty()
        && digits.bytes().all(|c| c.is_ascii_digit())
        && let Some(size) = element_size(letter.trim())
        && let Some(lane) = lane_part
            .trim()
            .strip_prefix('[')
            .and_then(|l| l.strip_suffix(']'))
        && let Some(index) = parse_lane(lane, size)
        && let Ok(idx) = digits.parse::<u8>()
    {
        return Ok(AsmOpndA64::RefVecListLane { idx, size, index });
    }
    if let Some((first, count, size, index)) = parse_vec_list_lane(tok) {
        return Ok(AsmOpndA64::VecListLane {
            first,
            count,
            size,
            index,
        });
    }
    if let Some((reg, index)) = tok.strip_suffix(']').and_then(|t| t.split_once('['))
        && let Some((num, Some(size))) = parse_sve_reg(reg.trim(), 'z', 32)
        && let Some(index) =
            parse_int(index.trim().trim_start_matches('#')).and_then(|i| u8::try_from(i).ok())
    {
        return Ok(AsmOpndA64::ZElem { num, size, index });
    }
    if let Some((first, count, size)) = parse_sve_list(tok) {
        return Ok(AsmOpndA64::ZList { first, count, size });
    }
    if let Some((first, count, size, q)) = parse_vec_list(tok) {
        return Ok(AsmOpndA64::VecList {
            first,
            count,
            size,
            q,
        });
    }
    if let Some((num, size, index)) = parse_vec_elem(tok) {
        return Ok(AsmOpndA64::VecElem { num, size, index });
    }
    if let Some(num) = parse_vec_pair(tok) {
        return Ok(AsmOpndA64::VecPair(num));
    }
    if let Some((num, size, q)) = parse_vec_reg(tok) {
        return Ok(AsmOpndA64::VecReg { num, size, q });
    }
    if let Some((num, is_d)) = parse_vreg(tok) {
        return Ok(AsmOpndA64::VReg { num, is_d });
    }
    if let Some(num) = parse_qreg(tok) {
        return Ok(AsmOpndA64::QReg(num));
    }
    if let Some(num) = tok.strip_prefix('v').and_then(|n| n.parse::<u8>().ok()) {
        return match num {
            0..=31 => Ok(AsmOpndA64::VBare(num)),
            _ => Err(format!("inline asm: no register `{tok}`")),
        };
    }
    if let Some((num, size)) = parse_vscalar(tok) {
        return Ok(AsmOpndA64::VScalar { num, size });
    }
    if let Some((num, size)) = parse_sve_reg(tok, 'z', 32) {
        return Ok(AsmOpndA64::ZReg { num, size });
    }
    if let Some((num, size)) = parse_sve_reg(tok, 'p', 16) {
        return Ok(AsmOpndA64::PReg { num, size });
    }
    if let Some((pred, qual)) = tok.split_once('/')
        && let Some((num, None)) = parse_sve_reg(pred.trim(), 'p', 16)
        && let Some(merge) = match qual.trim() {
            "m" | "M" => Some(true),
            "z" | "Z" => Some(false),
            _ => None,
        }
    {
        return Ok(AsmOpndA64::PRegQ { num, merge });
    }
    if let Some(inner) = tok
        .get(..3)
        .filter(|za| za.eq_ignore_ascii_case("za["))
        .and_then(|_| tok[3..].strip_suffix(']'))
    {
        return parse_za_vec(inner);
    }
    if let Some((num, is64, sp)) = parse_reg(tok) {
        return Ok(AsmOpndA64::Reg { num, is64, sp });
    }
    // `Xn!`: a register the instruction writes back, the size and pointer
    // operands of the memory copy/set family.
    if let Some(base) = tok.strip_suffix('!')
        && let Some((num, true, false)) = parse_reg(base)
    {
        return Ok(AsmOpndA64::RegWb(num));
    }
    // A system-register name (for mrs / msr).
    if let Some(field) = sysreg_field(tok) {
        return Ok(AsmOpndA64::SysReg(field));
    }
    // A condition code (for csel and other conditional forms). It reads as
    // one only where the instruction takes it; elsewhere it stays a symbol.
    let tok = symbolic;
    if let Some(c) = cond_code(tok) {
        return Ok(AsmOpndA64::Cond(c));
    }
    // The location counter `.` names the current instruction as a branch
    // target (`b .`, `cbnz %0, .`), optionally displaced by a signed byte
    // offset (`bl . + 4`); the emitter encodes the displacement.
    if tok == "." {
        return Ok(AsmOpndA64::Here(0));
    }
    if let Some(rest) = tok.strip_prefix('.').map(str::trim_start)
        && let Some(body) = rest.strip_prefix(['+', '-'])
        && let Some(v) = parse_int(body.trim_start())
        && let Ok(off) = i32::try_from(if rest.starts_with('-') { -v } else { v })
    {
        return Ok(AsmOpndA64::Here(off));
    }
    // A local-label reference `Nb` / `Nf` (mnemonics never start with a digit).
    if let Some((digits, dir)) = tok
        .strip_suffix('b')
        .map(|d| (d, false))
        .or_else(|| tok.strip_suffix('f').map(|d| (d, true)))
        && !digits.is_empty()
        && digits.bytes().all(|c| c.is_ascii_digit())
        && let Ok(num) = digits.parse::<u32>()
    {
        return Ok(AsmOpndA64::Label { num, forward: dir });
    }
    // The `#` on an immediate is optional, so a bare integer literal is
    // an immediate (`brk 0x800`, `hlt 0xf000`). Checked last: registers,
    // system registers and local labels are matched above.
    if let Some(v) = parse_int(tok) {
        return Ok(AsmOpndA64::Imm(v));
    }
    // A floating-point immediate without the `#` (`fmov d0, 1.0e+0`).
    if tok.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'))
        && let Some(fp) = parse_fp_imm(tok)
    {
        return Ok(AsmOpndA64::FpImm(fp));
    }
    // `:lo12:sym` (with an optional `#`): a symbol's low 12 bits.
    let bare = tok.strip_prefix('#').unwrap_or(tok);
    for (op, spec) in [(":lo12:", SymSpec::Lo12), (":got:", SymSpec::Got)] {
        if let Some(rest) = bare.strip_prefix(op)
            && let Some(expr) = split_sym_addend(rest)
        {
            return Ok(AsmOpndA64::Sym {
                expr: String::from(expr),
                spec,
            });
        }
    }
    // A thread-local operator (`:tprel_hi12:sym`, with an optional `#`).
    if let Some((name, rest)) = bare.strip_prefix(':').and_then(|t| t.split_once(':'))
        && let Some(op) = TlsOp::parse(name)
    {
        let expr = split_sym_addend(rest)
            .ok_or_else(|| format!("inline asm: bad `:{name}:` symbol `{tok}`"))?;
        return Ok(AsmOpndA64::Sym {
            expr: String::from(expr),
            spec: SymSpec::Tls(op),
        });
    }
    if let Some((expr, spec)) = apple_page_operand(bare) {
        return Ok(AsmOpndA64::Sym { expr, spec });
    }
    // `:abs_gN[_s|_nc]:expr`: one 16-bit group of the value. The expression
    // is kept whole -- it may be a parenthesized constant or reach a symbol
    // -- and resolved where the section is laid out.
    if let Some(rest) = bare.strip_prefix(":abs_g") {
        let (group, expr) = rest
            .split_once(':')
            .ok_or_else(|| format!("inline asm: `:abs_g` specifier `{tok}` is unterminated"))?;
        return Ok(AsmOpndA64::Sym {
            expr: String::from(expr.trim()),
            spec: parse_movw_group(group)
                .ok_or_else(|| format!("inline asm: unknown relocation modifier `{tok}`"))?,
        });
    }
    // A symbol name with an optional constant addend (`sym + 24`): a
    // branch / adr / adrp target the encoder relocates. A PSTATE field
    // name reaching here is a malformed `msr` (the immediate form is
    // matched before the operand parse), not a symbol.
    if let Some(expr) = split_sym_addend(tok)
        && pstate_field(expr).is_none()
    {
        return Ok(AsmOpndA64::Sym {
            expr: String::from(expr),
            spec: SymSpec::Addr,
        });
    }
    // The `#` is optional, so an immediate written as an expression
    // over labels also reaches here without one. A lone name is not one of
    // these: the symbol form above already took it, or it is a bad operand.
    if !crate::badc_codegen::asm::is_asm_symbol_name(tok) && is_layout_expr(tok) {
        return Ok(AsmOpndA64::ImmExpr(String::from(tok)));
    }
    Err(format!("inline asm: unsupported operand `{tok}`"))
}

/// Whether a token is a well-formed assembler expression whose value only the
/// section layout knows. Leaves stand in as zero, so this checks the syntax
/// alone; the constant folder has already run.
fn is_layout_expr(tok: &str) -> bool {
    crate::badc_codegen::asm::is_asm_layout_expr(tok)
}

/// The group part of an `:abs_gN[_s|_nc]:` specifier. The specifier has
/// unsuffixed and `_nc` forms for groups 0..2, `_s` for groups 0..2, and
/// `:abs_g3:` alone for the top group; every other spelling is an unknown
/// modifier. The check width is the group's cumulative one, which for a
/// signed group leaves its top bit to the sign.
fn parse_movw_group(group: &str) -> Option<SymSpec> {
    let (digits, signed, checked) = match group.strip_suffix("_s") {
        Some(d) => (d, true, true),
        None => match group.strip_suffix("_nc") {
            Some(d) => (d, false, false),
            None => (group, false, true),
        },
    };
    let group: u8 = digits.parse().ok().filter(|g| *g <= 3)?;
    if group == 3 && (signed || !checked) {
        return None;
    }
    Some(SymSpec::MovwAbs {
        group,
        signed,
        check: (checked && group < 3).then(|| 16 * (group as u32 + 1)),
    })
}

/// Drop parentheses enclosing a whole expression: `:lo12:(sym + 8)` and
/// `:lo12:sym + 8` name the same value.
fn strip_outer_parens(s: &str) -> &str {
    let mut s = s.trim();
    while let Some(inner) = s.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        // Only when the leading `(` is the one the trailing `)` closes.
        let mut depth = 0i32;
        if inner.chars().any(|c| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth < 0
        }) {
            break;
        }
        s = inner.trim();
    }
    s
}

/// A symbol reference with an optional addend (`sym`, `sym + 24`,
/// `sym + (2f - 1f)`), returned as written: the section engine evaluates it
/// once the layout is known, folding a same-section label difference and
/// relocating what is left. `None` when the head is not a symbol name, the
/// tail is not `+`/`-` an expression the assembler's grammar accepts, or
/// the tail names one symbol more than it subtracts or the reverse, which
/// makes the whole a difference (`.L1 - .L0`) or no value at all.
pub(super) fn split_sym_addend(s: &str) -> Option<&str> {
    let s = strip_outer_parens(s);
    let end = if s.starts_with('"') {
        crate::badc_codegen::asm::scan_quoted_symbol(s)?.1
    } else {
        let e = s
            .find(|c: char| !crate::badc_codegen::asm::is_symbol_char(c))
            .unwrap_or(s.len());
        if e == 0 || s.as_bytes()[0].is_ascii_digit() {
            return None;
        }
        e
    };
    let rest = s[end..].trim();
    if rest.is_empty() {
        return Some(s);
    }
    if !rest.starts_with(['+', '-']) {
        return None;
    }
    // Each name stands for a location of its own, so only a difference in
    // the tail leaves it a constant.
    let ctx = crate::badc_codegen::asm::AsmExprCtx {
        resolve: &|n| {
            Some(crate::badc_codegen::asm::AsmExprLeaf::Loc(
                crate::badc_codegen::asm::AsmExprTerm {
                    space: None,
                    target: crate::badc_codegen::asm::AsmSectionTarget::Symbol(String::from(n)),
                },
            ))
        },
        const_of: &|_| None,
        lax_div: true,
    };
    let tail = crate::badc_codegen::asm::eval_asm_value(&format!("0{rest}"), &ctx).ok()?;
    (tail.pos.is_some() == tail.neg.is_some()).then_some(s)
}

/// The template's text with its comments stripped and each `%=` expanded
/// to the instance's number.
fn template_text(tmpl: &[u8]) -> Result<String, String> {
    let text =
        core::str::from_utf8(tmpl).map_err(|_| String::from("inline asm: non-UTF8 template"))?;
    let text = crate::badc_codegen::asm::strip_asm_comments(
        text,
        crate::badc_codegen::asm::AsmComments::A64,
    )
    .unwrap_or_else(|| String::from(text));
    Ok(crate::badc_codegen::asm::expand_template_uniq(&text).unwrap_or(text))
}

/// Parse an AArch64 inline-asm template into its instruction sequence.
/// Instructions are separated by `;` or newlines; operands by commas. A piece
/// that is all raw bytes (a `.byte`-family directive or a hex-byte run) becomes
/// a raw-byte instruction.
pub fn parse_template(tmpl: &[u8]) -> Result<Vec<AsmInsnA64>, String> {
    let text = template_text(tmpl)?;
    // Pre-scan the label definitions so an operand naming one resolves to a
    // template label rather than a symbol; named labels intern in definition
    // order.
    if let Some(dup) = crate::badc_codegen::asm::duplicate_label_name(&text) {
        return Err(format!("inline asm: symbol `{dup}` is already defined"));
    }
    parse_template_piece(&text, &crate::badc_codegen::asm::scan_label_names(&text))
}

/// Parse a piece of a text whose named labels, in all its pieces, are `names`.
pub(crate) fn parse_template_piece(text: &str, names: &[&str]) -> Result<Vec<AsmInsnA64>, String> {
    let text = template_text(text.as_bytes())?;
    let text = text.as_str();
    let label_num = |name: &str| -> Option<u32> {
        names
            .iter()
            .position(|&n| n == name)
            .map(|i| crate::badc_codegen::asm::NAMED_LABEL_BASE + i as u32)
    };
    let mut insns = Vec::new();
    for piece in crate::badc_codegen::asm::split_asm_statements(text) {
        let mut piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        // Leading `name:` / `N:` definitions mark this point; the rest of the
        // statement (possibly empty) follows on the same line.
        while let Some((name, rest)) = crate::badc_codegen::asm::split_label_def(piece) {
            let num = if name.as_bytes()[0].is_ascii_digit() {
                name.parse::<u32>()
                    .ok()
                    .filter(|&n| n < crate::badc_codegen::asm::NAMED_LABEL_BASE)
                    .ok_or_else(|| format!("inline asm: bad label `{piece}`"))?
            } else {
                label_num(name).expect("the pre-scan interned every named definition")
            };
            insns.push(AsmInsnA64 {
                label_def: Some(num),
                ..AsmInsnA64::default()
            });
            piece = rest.trim();
        }
        if piece.is_empty() {
            continue;
        }
        // `.arch` / `.arch_extension` / `.cpu` select the assembler's target
        // architecture or an ISA extension. The encoder admits every form its
        // table holds regardless, so these carry no code and are ignored.
        if let Some(tok) = piece.split_whitespace().next()
            && matches!(tok, ".arch" | ".arch_extension" | ".cpu")
        {
            continue;
        }
        if crate::badc_codegen::asm::describes_frame(piece) {
            continue;
        }
        // An alignment, space-and-fill or `.org` directive moves the location
        // counter; the section engine's parse gives the form the emitter lays
        // down.
        let (dir_tok, dir_rest) = match piece.split_once(char::is_whitespace) {
            Some((t, r)) => (t, r.trim()),
            None => (piece, ""),
        };
        if let Some(item) =
            crate::badc_codegen::asm::parse_stream_layout_item(dir_tok, dir_rest, true)
        {
            insns.push(AsmInsnA64 {
                mnemonic: String::from(dir_tok),
                layout: Some(item?),
                ..AsmInsnA64::default()
            });
            continue;
        }
        // `.reloc` and `.tlsdesccall` name a relocation and deposit nothing.
        if matches!(dir_tok, ".reloc" | ".tlsdesccall") {
            insns.push(AsmInsnA64 {
                mnemonic: String::from(dir_tok),
                layout: Some(crate::badc_codegen::asm::parse_section_item(
                    dir_tok, dir_rest, true,
                )?),
                ..AsmInsnA64::default()
            });
            continue;
        }
        // A `.byte`-family directive whose arguments are not all constant: an
        // operand reference (`.long %c0`) or an expression over template
        // labels (`.byte 662b-661b`) resolves its value at emit time; the
        // directive keyword rides the mnemonic field.
        if let Some((tok, rest)) = piece.split_once(char::is_whitespace)
            && crate::badc_codegen::asm::data_directive_width(tok, true).is_some()
            && crate::badc_codegen::asm::parse_raw_template(piece.as_bytes(), true).is_none()
        {
            let mut operands = Vec::new();
            for a in split_operands(rest) {
                // Directive arguments are bare integers, not `#`-prefixed.
                operands.push(match parse_int(a) {
                    Some(v) => AsmOpndA64::Imm(v),
                    None => parse_operand(a)?,
                });
            }
            insns.push(AsmInsnA64::op(tok, operands));
            continue;
        }
        // Reuse the shared raw-byte recognizer for a single piece. A data
        // directive of constants keeps its keyword in the mnemonic field so
        // the emitter classifies its bytes as it does the operand-referencing
        // form; a bare machine-byte run carries no keyword.
        if let Some(bytes) = crate::badc_codegen::asm::parse_raw_template(piece.as_bytes(), true) {
            let tok = piece.split_whitespace().next().unwrap_or_default();
            insns.push(AsmInsnA64 {
                mnemonic: match crate::badc_codegen::asm::data_directive_width(tok, true) {
                    Some(_) => String::from(tok),
                    None => String::new(),
                },
                bytes,
                ..AsmInsnA64::default()
            });
            continue;
        }
        let (mnem, rest) = match piece.find(char::is_whitespace) {
            Some(p) => (&piece[..p], piece[p..].trim()),
            None => (piece, ""),
        };
        // A mnemonic reads in either case.
        let mnem = &mnem.to_ascii_lowercase()[..];
        if let Some(insn) = parse_own_grammar(mnem, rest)? {
            insns.push(insn);
            continue;
        }
        // A direct `bl` / `b` to a symbol name is a call / tail-branch to a
        // symbol (`bl schedule`); the target is resolved to a rel26 by the fixup
        // pass, not parsed as a register operand. A local-label branch (`b 1f`)
        // starts with a digit, so it is excluded. The name may embed operand
        // references (`bl helper_%c0`), which are substituted at emit time,
        // so the text is kept verbatim here.
        if matches!(mnem, "bl" | "b") {
            let is_symbol_target = !rest.is_empty()
                && label_num(rest).is_none()
                && (crate::badc_codegen::asm::is_asm_symbol_template(rest)
                    || (rest.starts_with('"')
                        && crate::badc_codegen::asm::parse_asm_symbol(rest).is_some()));
            if is_symbol_target {
                insns.push(AsmInsnA64 {
                    mnemonic: String::from(mnem),
                    sym_target: Some(String::from(rest)),
                    ..AsmInsnA64::default()
                });
                continue;
            }
        }
        // A bare `ret` defaults its operand to the link register.
        let rest = if mnem == "ret" && rest.is_empty() {
            "x30"
        } else {
            rest
        };
        let mut operands = Vec::new();
        if !rest.is_empty() {
            let label_at = label_operand(mnem);
            for (k, op) in split_operands(rest).into_iter().enumerate() {
                // A template label named as an operand is a branch / `adr`
                // target this stream resolves; direction does not apply, a
                // name has one definition. Register names stay registers.
                let tok = op.trim();
                // An immediate there is the target's byte offset from the
                // instruction, as `.` plus that offset (`b #8`, `cbz x0, #-4`);
                // `adrp` takes a page, which no offset from here names.
                if label_at == Some(k)
                    && mnem != "adrp"
                    && let Some(off) = tok.strip_prefix('#').and_then(|v| parse_int(v.trim()))
                {
                    let off = i32::try_from(off).map_err(|_| {
                        format!("inline asm: branch offset `{tok}` is out of range")
                    })?;
                    operands.push(AsmOpndA64::Here(off));
                    continue;
                }
                if label_at == Some(k)
                    && label_num(tok).is_none()
                    && let Some(expr) = split_sym_addend(tok)
                {
                    // A register reading gives way to the name.
                    operands.push(match parse_operand(op) {
                        Ok(o @ (AsmOpndA64::Sym { .. } | AsmOpndA64::Here(_))) => o,
                        _ => AsmOpndA64::Sym {
                            expr: String::from(expr),
                            spec: SymSpec::Addr,
                        },
                    });
                    continue;
                }
                match label_num(tok).filter(|_| parse_reg(tok).is_none()) {
                    Some(num) => operands.push(AsmOpndA64::Label {
                        num,
                        forward: false,
                    }),
                    None => operands.push(parse_operand(op)?),
                }
            }
        }
        insns.push(AsmInsnA64::op(mnem, operands));
    }
    Ok(insns)
}

/// An instruction whose operands follow a grammar of their own: the
/// stack-pointer `mov`, the conditional aliases, the PSTATE `msr`, barriers
/// and hints encoded here, the system operations, `prfm` and the SVE
/// element-count family. `None` for one the generic operand parse reads.
fn parse_own_grammar(mnem: &str, rest: &str) -> Result<Option<AsmInsnA64>, String> {
    // `mov Rd, sp` / `mov sp, Rn` is `add Rd, Rn, #0`, distinct from the
    // register move `mov Rd, Rm` (`orr Rd, xzr, Rm`). Rewrite the
    // stack-pointer forms here; a plain register / immediate `mov` stays and
    // is encoded by the alias arm in `super::table::encode`.
    if mnem == "mov" {
        let toks: Vec<&str> = split_operands(rest);
        let written_sp = |t: &str| matches!(parse_operand(t), Ok(AsmOpndA64::Reg { sp: true, .. }));
        if toks.len() == 2 && (written_sp(toks[0]) || written_sp(toks[1])) {
            let dst = parse_operand(toks[0])?;
            let src = parse_operand(toks[1])?;
            return Ok(Some(AsmInsnA64::op(
                "add",
                alloc::vec![dst, src, AsmOpndA64::Imm(0)],
            )));
        }
    }
    // `cinc`/`cinv`/`cneg Xd, Xn, cond` are aliases of `csinc`/`csinv`/
    // `csneg Xd, Xn, Xn, invert(cond)` -- the same source twice, the
    // condition inverted. al/nv have no inverse and are rejected: the Arm
    // ARM defines the aliases for every condition but those two.
    if let "cinc" | "cinv" | "cneg" = mnem {
        let toks = split_operands(rest);
        if toks.len() == 3
            && let Some(c) = cond_code(toks[2])
        {
            if c >= 14 {
                return Err(format!("inline asm: `{mnem}` condition must not be al/nv"));
            }
            let dst = parse_operand(toks[0])?;
            let src = parse_operand(toks[1])?;
            let base = match mnem {
                "cinc" => "csinc",
                "cinv" => "csinv",
                _ => "csneg",
            };
            return Ok(Some(AsmInsnA64::op(
                base,
                alloc::vec![dst, src.clone(), src, AsmOpndA64::Cond(c ^ 1)],
            )));
        }
    }
    // `msr <pstate>, #imm` sets a PSTATE field. The immediate is a 4-bit
    // literal, never an operand reference, so the whole instruction is
    // constant and encodes to bytes here. `msr <sysreg>, Rn` (a register
    // move, e.g. `msr nzcv, %0`) names a system register, not a PSTATE
    // field, so it falls through to the operand parse.
    if mnem == "msr" {
        let toks = split_operands(rest);
        // A name that is both a PSTATE field and a system register (SPSel,
        // PAN, ...) takes this path only for the immediate form.
        if toks.len() == 2
            && let Some((op1, op2)) = pstate_field(toks[0])
            && let Ok(AsmOpndA64::Imm(v)) = parse_operand(toks[1])
        {
            if !(0..=15).contains(&v) {
                return Err(format!(
                    "inline asm: `msr {}` immediate out of range",
                    toks[0]
                ));
            }
            let word = 0xD500_401F | ((op1 as u32) << 16) | ((v as u32) << 8) | ((op2 as u32) << 5);
            return Ok(Some(AsmInsnA64::word(
                format!("msr {}, #{v:#x}", pstate_name(op1, op2)),
                word,
            )));
        }
    }
    // Barriers: `dmb` / `dsb` take a domain option (default `sy`), `isb`
    // takes only `sy`, `clrex` a numeric imm. All are constant and encode
    // to their word here: `1101 0101 0000 0011 0011 CRm opc 11111` with
    // opc 4 (dsb), 5 (dmb), 6 (isb), 2 (clrex).
    if matches!(mnem, "dmb" | "dsb" | "isb" | "clrex") {
        let toks = split_operands(rest);
        if toks.len() > 1 {
            return Err(format!("inline asm: `{mnem}` takes at most one option"));
        }
        let crm = match toks.first() {
            None => 15,
            Some(t) => match barrier_option(t) {
                Some(v) if matches!(mnem, "dmb" | "dsb") || (mnem == "isb" && v == 15) => v,
                _ => match t.strip_prefix('#').and_then(parse_int) {
                    Some(v) if (0..=15).contains(&v) => v as u32,
                    _ => return Err(format!("inline asm: bad `{mnem}` option `{t}`")),
                },
            },
        };
        let opc = match mnem {
            "dsb" => 4u32,
            "dmb" => 5,
            "isb" => 6,
            _ => 2, // clrex
        };
        let word = 0xD503_301F | (crm << 8) | (opc << 5);
        return Ok(Some(AsmInsnA64::word(barrier_text(mnem, crm), word)));
    }
    // Branch target identification `bti [c|j|jc]` and `xpaclri`: hints
    // whose operand is a keyword, `hint #32` + 2 * target and `hint #7`.
    if matches!(mnem, "bti" | "xpaclri") {
        let toks = split_operands(rest);
        let op = match (mnem, toks.as_slice()) {
            ("xpaclri", []) => 7u32,
            ("bti", []) | ("bti", ["r"]) => 32,
            ("bti", [t]) => match t.to_ascii_lowercase().as_str() {
                "c" => 34,
                "j" => 36,
                "jc" => 38,
                _ => return Err(format!("inline asm: bad `bti` target `{t}`")),
            },
            _ => return Err(format!("inline asm: bad `{mnem}` operands")),
        };
        let text = match op {
            7 => "xpaclri",
            34 => "bti c",
            36 => "bti j",
            38 => "bti jc",
            _ => "bti r",
        };
        return Ok(Some(AsmInsnA64::word(
            String::from(text),
            0xD503_201F | (op << 5),
        )));
    }
    // `dc` / `ic` / `tlbi` name a system operation as the first token and
    // take an optional address register. The op resolves to a base word; the
    // register -- explicit, an operand reference, or absent (xzr) -- is
    // folded in by the encoder. This is the general path; the frontend still
    // pattern-matches the bare `dc cvau, %0` / `ic ivau, %0` forms to
    // intrinsics before an inline-asm block reaches here.
    if matches!(mnem, "dc" | "ic" | "tlbi") {
        let toks = split_operands(rest);
        if toks.is_empty() || toks.len() > 2 {
            return Err(format!(
                "inline asm: `{mnem}` takes an op and an optional register"
            ));
        }
        let Some(base) = sysop_base(mnem, toks[0]) else {
            return Err(format!("inline asm: unknown `{mnem}` op `{}`", toks[0]));
        };
        let mut operands = alloc::vec![AsmOpndA64::SysOp(base)];
        if let Some(reg) = toks.get(1) {
            operands.push(parse_operand(reg)?);
        }
        return Ok(Some(AsmInsnA64::op(mnem, operands)));
    }
    // `at <op>, Xt` translates an address; Xt holds the input address.
    // Encoded as a `sys` instruction, sharing the dc/ic/tlbi encode path.
    if mnem == "at" {
        let toks = split_operands(rest);
        if toks.len() != 2 {
            return Err(String::from("inline asm: `at` takes an op and a register"));
        }
        let Some(base) = sysop_base(mnem, toks[0]) else {
            return Err(format!("inline asm: unknown `at` op `{}`", toks[0]));
        };
        return Ok(Some(AsmInsnA64::op(
            "at",
            alloc::vec![AsmOpndA64::SysOp(base), parse_operand(toks[1])?],
        )));
    }
    // `sys #op1, cN, cM, #op2{, Xt}` is the generic system instruction that
    // dc/ic/tlbi/at alias. The op fields form a base word; Xt (or xzr) is
    // folded in by the encoder.
    if mnem == "sys" {
        let toks = split_operands(rest);
        if !(4..=5).contains(&toks.len()) {
            return Err(String::from(
                "inline asm: `sys` takes #op1, cN, cM, #op2 and an optional register",
            ));
        }
        let Some(base) = sys_op_base(toks[0], toks[1], toks[2], toks[3]) else {
            return Err(String::from("inline asm: bad `sys` operands"));
        };
        let mut operands = alloc::vec![AsmOpndA64::SysOp(base)];
        if let Some(reg) = toks.get(4) {
            operands.push(parse_operand(reg)?);
        }
        return Ok(Some(AsmInsnA64::op("sys", operands)));
    }
    // `prfm <prfop>, [Xn{, #off | , Rm}]` prefetches; the prfop name (or a
    // raw #imm5) fills the Rt slot, and the memory operand is parsed as for
    // a load. The encoder scales `prfm`'s immediate offset by 8; `prfum`
    // takes the unscaled signed one.
    if mnem == "prfm" || mnem == "prfum" {
        let toks = split_operands(rest);
        if toks.len() != 2 {
            return Err(format!(
                "inline asm: `{mnem}` takes a prefetch op and a memory operand"
            ));
        }
        let code = match prfop_code(toks[0]) {
            Some(c) => c as i64,
            None => match parse_operand(toks[0])? {
                AsmOpndA64::Imm(v) if (0..=31).contains(&v) => v,
                _ => return Err(format!("inline asm: bad prefetch op `{}`", toks[0])),
            },
        };
        let mem = match parse_operand(toks[1])? {
            // A bare `%N` reference names the base-register form `[xN]`,
            // as `%aN` does: a `Q`/`m` operand holds the object's address
            // in the register the emitter resolves the reference to.
            AsmOpndA64::Ref { idx, .. } => AsmOpndA64::Mem {
                base: MemBase::Ref(idx),
                off: 0,
                pre: false,
            },
            m @ (AsmOpndA64::Mem { .. }
            | AsmOpndA64::MemReg { .. }
            | AsmOpndA64::MemExpr { .. }) => m,
            // `prfm` also prefetches a PC-relative literal: a label, the
            // location counter, an offset immediate or a symbol.
            t @ (AsmOpndA64::Label { .. } | AsmOpndA64::Here(_) | AsmOpndA64::Sym { .. })
                if mnem == "prfm" =>
            {
                t
            }
            _ if mnem == "prfm" && parse_reg(toks[1].trim()).is_none() => {
                let tok = toks[1].trim();
                if let Some(off) = tok.strip_prefix('#').and_then(|v| parse_int(v.trim())) {
                    AsmOpndA64::Here(i32::try_from(off).map_err(|_| {
                        format!("inline asm: branch offset `{tok}` is out of range")
                    })?)
                } else if let Some(expr) = split_sym_addend(tok) {
                    AsmOpndA64::Sym {
                        expr: String::from(expr),
                        spec: SymSpec::Addr,
                    }
                } else {
                    return Err(format!("inline asm: bad `{mnem}` target `{tok}`"));
                }
            }
            _ => return Err(format!("inline asm: `{mnem}` needs a memory operand")),
        };
        return Ok(Some(AsmInsnA64::op(
            mnem,
            alloc::vec![AsmOpndA64::Imm(code), mem],
        )));
    }
    // The SVE element-count family (`cntb`, `incw`, `sqdecd`, ...) ends in
    // an optional predicate-constraint pattern and an optional `mul #imm`,
    // which only these mnemonics read, so their operands parse here and a
    // label named like a pattern elsewhere stays a label.
    if is_sve_count(mnem) {
        let mut operands = Vec::new();
        for tok in split_operands(rest) {
            operands.push(match sve_count_operand(tok)? {
                Some(o) => o,
                None => parse_operand(tok)?,
            });
        }
        return Ok(Some(AsmInsnA64::op(mnem, operands)));
    }
    Ok(None)
}

/// The operand of `mnem` that is a label (Arm ARM C6.2). No register goes
/// there, so a name in it is a symbol whatever it spells.
fn label_operand(mnem: &str) -> Option<usize> {
    Some(match mnem {
        "b" | "bl" => 0,
        "cbz" | "cbnz" | "adr" | "adrp" | "ldr" | "ldrsw" | "prfm" => 1,
        "tbz" | "tbnz" => 2,
        m if branch_cond(m).is_some() => 0,
        _ => return None,
    })
}

/// The registers an `r` operand may take: the caller-saved ones, then the
/// callee-saved ones, which the prologue saves for a statement that writes
/// them. x16, x17 and x19 are the emitter's scratch, x18 the platform's.
#[rustfmt::skip]
const GP_POOL: [u8; 25] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    20, 21, 22, 23, 24, 25, 26, 27, 28,
];

/// Assign an AArch64 register number to each register operand of the statement,
/// per its constraint. Returns a vector parallel to `operands`: `Some(reg)` for
/// a register operand, `None` for an immediate-only operand. `r` operands take
/// free registers of [`GP_POOL`] and `w` operands those of the mask `fp_file`;
/// matching constraints alias the register of the operand they name. An input
/// takes a clobbered register of `late` if no other one is free
/// ([`AsmBlock::late_clobbers`](crate::badc_codegen::ir::AsmBlock)).
pub fn assign_operand_regs(
    operands: &[crate::badc_codegen::ir::AsmOperand],
    clobber_regs: u32,
    clobber_fp_regs: u32,
    mut late: (u32, u32),
    fp_file: u32,
    const_of: &dyn Fn(usize) -> Option<i64>,
) -> Result<Vec<Option<u8>>, String> {
    use crate::badc_codegen::asm::{assign_fp_operands, take_late_register};
    use crate::badc_codegen::ir::AsmConstraint as C;
    let mut assigned: Vec<Option<u8>> = alloc::vec![None; operands.len()];
    let mut used = [false; 32];
    // A register-or-immediate operand is the immediate when its value is a
    // constant the immediate class admits, and takes no register then.
    let takes_imm = |i: usize, imm: char| {
        const_of(i)
            .is_some_and(|v| crate::badc_codegen::asm::aarch64_imm_alternative_accepts(imm, v))
    };
    // Fixed constraints (register-asm variables) own their register;
    // assign them before the clobber marks, whose bits include the
    // fixed operands' own registers. Operands may share one register --
    // an input and an output pinned to the same register form a tied
    // pair (the register carries the input value in and the output
    // value out); the front end rejects two outputs on one register.
    for (i, op) in operands.iter().enumerate() {
        if let C::Fixed(r) = op.constraint {
            // A register-asm variable names its own register, which need not
            // be in the allocatable pool; only the emitter's scratch pair is
            // reserved.
            if r > 30 || matches!(r, 16 | 17) {
                return Err(String::from(
                    "inline asm: fixed operand register is not a general register",
                ));
            }
            used[r as usize] = true;
            late.0 &= !(1 << r);
            assigned[i] = Some(r);
        }
    }
    // A clobbered register is unavailable for an operand: the asm template
    // overwrites it, so an operand placed there would be corrupted.
    for r in 0..32u8 {
        if clobber_regs & (1 << r) != 0 {
            used[r as usize] = true;
        }
    }
    let pool = GP_POOL.iter().fold(0, |mask, r| mask | 1 << r);
    for (i, op) in operands.iter().enumerate() {
        let pooled = match op.constraint {
            C::Reg | C::Mem | C::MemBase => true,
            C::RegOrImm { reg: None, imm } => !takes_imm(i, imm),
            _ => false,
        };
        if pooled {
            let r = GP_POOL
                .into_iter()
                .find(|&r| !used[r as usize])
                .or_else(|| take_late_register(op, &mut late.0, pool))
                .ok_or_else(|| String::from("inline asm: out of registers for operands"))?;
            used[r as usize] = true;
            assigned[i] = Some(r);
        }
    }
    // SIMD/FP pool: v0..v7, then the callee-saved v8..v15, which the prologue
    // saves once a statement writes one, then those of v16 up that are not the
    // emitter's scratch. `y` takes v0..v7, `x` v0..v15 and a named register
    // itself, so the narrower classes choose first.
    // The GP and FP files are independent; the emitter tells them apart by
    // the operand's constraint.
    let mut fp_used = [false; 32];
    for r in 0..32u8 {
        if clobber_fp_regs & (1 << r) != 0 {
            fp_used[r as usize] = true;
        }
    }
    assign_fp_operands(operands, &mut fp_used, fp_file, late.1, &mut assigned)?;
    for i in 0..operands.len() {
        if let C::Match(n) = operands[i].constraint {
            let r = assigned.get(n as usize).copied().flatten().ok_or_else(|| {
                String::from("inline asm: matching constraint on a non-register operand")
            })?;
            assigned[i] = Some(r);
        }
    }
    // The register-class letters are x86-specific and do not occur in
    // AArch64 templates; reject rather than mis-assign.
    for op in operands {
        if matches!(op.constraint, C::RegOrImm { reg: Some(_), .. }) {
            return Err(String::from(
                "inline asm: register-class-letter constraint not supported on AArch64",
            ));
        }
    }
    Ok(assigned)
}

#[cfg(test)]
mod tests;
