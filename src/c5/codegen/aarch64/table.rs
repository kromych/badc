//! Table-driven AArch64 (A64) encoder.
//!
//! Every A64 instruction is one 32-bit little-endian word: a fixed base with
//! named bit-fields spliced in. The catalog in [`super::isa_a64_table`] is
//! generated from an external instruction-set database (see
//! `tools/gen_isa_a64.py`) as a base word plus a field list; this module packs
//! concrete operand values into those fields. Some fields need a computed
//! encoding rather than a raw value -- the logical-immediate bitmask, the
//! move-wide `hw` shift -- which the field kind selects.
//!
//! Register numbers are architectural (0..31, 31 = xzr/sp per context). The
//! `sf` bit (W vs X) is baked into the two separate catalog rows.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::encode::encode_logical_imm;

/// A field of a form: where a value lands in the 32-bit word and how the
/// operand that feeds it is encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    /// A register spliced at bit `shift`, fed by the operand at index `op`.
    /// The value is a plain register's number or a memory operand's base
    /// register; the operand widths (`sf`) are baked into the base word.
    Reg { op: u8, shift: u8 },
    /// A raw unsigned immediate: `shift` = low bit, `width` = bit count. Fed by
    /// the operand at `op` (index into the instruction's operand list).
    UImm { op: u8, shift: u8, width: u8 },
    /// The add/sub-immediate value group: the 12-bit field at bit 10 plus the
    /// `sh` bit at 22 selecting a left shift of 12. An optional `lsl #0|#12` at
    /// `shift_op` fixes the shift; without one it comes from the value.
    AddSubImm { op: u8, shift_op: u8 },
    /// A two's-complement signed immediate: `shift` = low bit, `width` = bit
    /// count. Fed by the operand at `op` -- either a plain immediate (`smax`
    /// imm8) or a memory reference's offset (`ldur`/`ldtr` unscaled imm9).
    SImm { op: u8, shift: u8, width: u8 },
    /// A scaled unsigned immediate offset: the written byte offset must be a
    /// non-negative multiple of `scale`, and the `width`-bit field at `shift`
    /// holds offset/scale (the `ldrh` #imm*2, `ldrsw` #imm*4 loads/stores).
    ScaledUImm {
        op: u8,
        shift: u8,
        width: u8,
        scale: u16,
    },
    /// A scaled two's-complement immediate offset: the written byte offset
    /// must be a multiple of `scale`, and the signed `width`-bit field at
    /// `shift` holds offset/scale (the `ldp`/`stp` imm7 pair offsets).
    ScaledSImm {
        op: u8,
        shift: u8,
        width: u8,
        scale: u16,
    },
    /// The index-register group of a register-offset memory operand: Rm at
    /// bit 16, the extend option at 13, and the S bit at 12. A written shift
    /// must be the access-size log2 `sl2` (S = 1) or 0 (S = 0; for a byte
    /// access `lsl #0` written out is the S = 1 form, as the assembler
    /// encodes it). The base register is a separate `Reg` field.
    MemRegIdx { op: u8, sl2: u8 },
    /// The 13-bit logical-immediate bitmask field (`N:immr:imms` at bit 10),
    /// computed from the operand value. `is64` selects the 64/32-bit element.
    LogicalImm { op: u8, is64: bool },
    /// Like [`Field::LogicalImm`] but encoding the bitwise complement of the
    /// operand value at the `is64` element width. The `bic`/`bics` immediate
    /// aliases assemble as `and`/`ands` with the inverted bitmask.
    LogicalImmNot { op: u8, is64: bool },
    /// Move-wide 16-bit immediate at bit 5.
    MovImm { op: u8 },
    /// Move-wide `hw` shift-amount/16 at bit 21, from an optional `lsl #s`
    /// operand (absent = 0).
    MovHw { op: u8 },
    /// Left-shift amount for a `lsl #n` alias encoded through `ubfm`/`ubfm`:
    /// `immr = (-n) mod width` at bit 16, `imms = width-1-n` at bit 10.
    LslAlias { op: u8, is64: bool },
    /// Logical/arithmetic right-shift `#n` for the `lsr`/`asr` aliases: `immr`
    /// at bit 16 (imms is baked in the base word).
    ShrAlias { op: u8 },
    /// 4-bit condition code at bit 12, fed by the operand at `op`. `inv` stores
    /// the inverted condition for the aliases whose written condition flips
    /// (`cset`/`csetm`); al/nv have no inversion and are rejected there.
    Cond { op: u8, inv: bool },
    /// The shifted-register group: the 2-bit shift kind at bit 22 and the
    /// 6-bit amount at bit 10, fed by an optional trailing operand (absent =
    /// LSL #0). `is64` bounds the amount (0..63 vs 0..31); `ror` admits the
    /// fourth kind, which the arithmetic forms reserve.
    Shift { op: u8, is64: bool, ror: bool },
    /// The extended-register group: the 3-bit extend option at bit 13 and the
    /// 3-bit amount at bit 10, fed by an optional trailing operand (absent =
    /// UXTX #0 at 64 bits, UXTW #0 at 32). The option also fixes the width of
    /// the extended register at slot `rm`.
    Extend { op: u8, rm: u8, is64: bool },
    /// The SVE predicate-constraint pattern, 5 bits at `shift`, from an
    /// optional operand (absent = ALL, 31).
    SvePattern { op: u8, shift: u8 },
    /// The SVE element-count multiplier `mul #imm` (1..16), stored as imm - 1
    /// in 4 bits at `shift`, from an optional operand (absent = 1).
    SveMul { op: u8, shift: u8 },
    /// A second spelling of the register at slot `first` -- the `Wdn` of the
    /// signed saturating `Xdn, Wdn` pair -- which must name the same register
    /// and encodes nothing of its own.
    SameReg { op: u8, first: u8 },
    /// A governing predicate in the three-bit field at `shift`: p0 to p7.
    PLow { op: u8, shift: u8 },
    /// The merging (`/m`) bit of a `/m`-or-`/z` predicate at `op`.
    PredMerge { op: u8, shift: u8 },
    /// The SVE element size: the value `k` at `shift` whose `sizes[k]` is
    /// the size log2 of the operands in bitmask `a`, which agree, plus that
    /// of the operands in `b` (a widening form's narrow ones) shifted by 4.
    /// An unallocated value is 0xFF.
    SveSize {
        a: u8,
        b: u8,
        shift: u8,
        sizes: [u8; 4],
    },
    /// The SVE 8-bit immediate at bit 5 and its `lsl #8` bit at 13. An
    /// absent shift is taken when the value needs it; a byte element has
    /// none. `zop` is an operand giving the element size.
    SveImm8 {
        op: u8,
        shift_op: u8,
        signed: bool,
        zop: u8,
    },
    /// An SVE shift by an immediate: `tsz:imm3`, the low five bits at `lo`
    /// and the high two at `hi`, from the element size of operand `zop`
    /// and the shift, `2 * esize - shift` right and `esize + shift` left.
    SveShiftImm {
        op: u8,
        zop: u8,
        left: bool,
        lo: u8,
        hi: u8,
    },
    /// The 13-bit logical immediate at bit 5 of a value replicated across
    /// the element size of operand `zop`, complemented first for `bic`.
    SveLogicalImm { op: u8, zop: u8, invert: bool },
    /// One bit at `shift` choosing the constant `one` over `zero`, as VFP
    /// imm8 codes; 0xFF is 0.0.
    SveFpPair {
        op: u8,
        shift: u8,
        zero: u8,
        one: u8,
    },
    /// A VFP imm8 constant at `shift`.
    VfpImm8 { op: u8, shift: u8 },
    /// A vector register in a field of `width` bits at `shift`, z0 up to
    /// z(2^width - 1).
    ZLow { op: u8, shift: u8, width: u8 },
    /// The element index of operand `op`: its low `lo_w` bits at `lo` and
    /// the next `hi_w` at `hi`.
    SveIndex {
        op: u8,
        lo: u8,
        lo_w: u8,
        hi: u8,
        hi_w: u8,
    },
    /// The indexed dup's imm2:tsz, `index << (size + 1) | 1 << size`: its
    /// low five bits at `lo` and the high two at `hi`.
    SveDupIndex { op: u8, lo: u8, hi: u8 },
    /// An unsigned immediate split in two: its low `lo_w` bits at `lo` and
    /// the next `hi_w` at `hi`.
    SplitImm {
        op: u8,
        lo: u8,
        lo_w: u8,
        hi: u8,
        hi_w: u8,
    },
    /// The operands in bitmask `a` agree on an element size of the
    /// `sizes` bitmask, which the form's immediate encodes.
    SveSizeAgree { a: u8, sizes: u8 },
    /// The base at bit 5 and the signed 4-bit offset at `shift` of an
    /// [`A64Op::MemVl`] operand, in multiples of `scale` vector lengths.
    SveMemVl { op: u8, shift: u8, scale: u8 },
    /// A vector base at bit 5 and its offset at 16, scaled by the memory
    /// size log2 `msz`.
    SveZMem { op: u8, msz: u8 },
    /// A scalar base at bit 5 and a vector index at 16, the index's shift
    /// the memory size log2 `msz`, and a `sxtw` index's bit at `xs`.
    SveZMemReg { op: u8, msz: u8, xs: u8 },
    /// The base at bit 5 and the index at 16 of a register-offset address
    /// whose index is shifted left by the memory size log2 `msz`; `xzr`
    /// admits the zero register as the index.
    SveMemReg { op: u8, msz: u8, xzr: bool },
}

/// One catalog entry: a base word and the fields spliced into it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Form {
    pub mnemonic: &'static str,
    /// Operand shapes this form accepts, in written order.
    pub ops: &'static [A64Op],
    pub base: u32,
    /// Bitmask of operand slots whose register field reads 31 as the stack
    /// pointer. Register 31 is the zero register in every other slot, so a
    /// written `sp` there does not name this form.
    pub sp: u8,
    pub fields: &'static [Field],
}

/// Operand-shape a form slot accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum A64Op {
    /// A 64-bit `X` register.
    X,
    /// A 32-bit `W` register.
    W,
    /// A register of either width: the extended-register second source, whose
    /// width the written extend selects.
    RegAny,
    /// An immediate.
    Imm,
    /// An optional `lsl #s` shift (move-wide / add-sub-imm); absent = 0.
    OptLsl,
    /// An optional shifted-register `<lsl|lsr|asr|ror> #n` group; absent = 0.
    OptShift,
    /// An optional extended-register `<extend> {#n}` group; absent = the
    /// width's identity extend.
    OptExt,
    /// A condition code.
    Cond,
    /// A base-register memory reference `[Xn|SP]`, with or without an
    /// immediate offset.
    Mem,
    /// A pre-index writeback memory reference `[Xn|SP, #off]!`.
    MemPre,
    /// A register-offset memory reference `[Xn|SP, Rm{, <ext> #s}]`.
    MemReg,
    /// An optional SVE predicate-constraint pattern (`all`, `vl4`, `#imm`).
    OptPattern,
    /// An optional SVE element-count multiplier `mul #imm`.
    OptMul,
    /// An SVE vector register written without an element size.
    Z,
    /// An SVE vector register of the form's element size (`zN.T`).
    Zt,
    /// An SVE vector register of a fixed element size log2 (Q = 4).
    Zs(u8),
    /// An SVE predicate register written without an element size.
    P,
    /// An SVE predicate register of the form's element size (`pN.T`).
    Pt,
    /// An SVE predicate register of a fixed element size log2.
    Ps(u8),
    /// A merging governing predicate `pN/m`.
    PgM,
    /// A zeroing governing predicate `pN/z`.
    PgZ,
    /// A governing predicate `pN/m` or `pN/z`.
    PgMZ,
    /// A scalar SIMD&FP register of the element size log2 (`bN` .. `dN`).
    Fpr(u8),
    /// A list of a count of consecutive SVE vector registers of the
    /// element size log2.
    ZList(u8, u8),
    /// An element `zN.T[i]` of an SVE vector of a fixed size log2.
    ZElem(u8),
    /// An element `zN.T[i]` of the form's element size.
    ZtElem,
    /// A floating-point immediate: an imm8 VFP constant or `#0.0`.
    FImm,
    /// An imm8 VFP constant.
    FImm8,
    /// `#0.0`.
    Zero,
    /// `[Xn|SP{, #imm, mul vl}]`: a base and an offset in vector lengths.
    MemVl,
    /// `[zN.T{, #imm}]`: a vector base of the element size log2.
    ZMem(u8),
    /// `[Xn|SP, zM.T{, <mod>}]`: a scalar base and a vector index of the
    /// element size log2; the kind is 0 for a 64-bit index, 1 for one
    /// shifted by `lsl`, 2 for a 32-bit `uxtw`/`sxtw` one, 3 scaled.
    ZMemReg(u8, u8),
}

/// A resolved operand handed to [`encode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opnd {
    /// Register: `num` 0..31, `is64` selects X vs W. `sp` records that
    /// register 31 was written as `sp`/`wsp` rather than `xzr`/`wzr`; the two
    /// spellings share the field value and differ only by form.
    Reg {
        num: u8,
        is64: bool,
        sp: bool,
    },
    /// `Xn!`: a 64-bit register the instruction writes back, as the memory
    /// copy/set family spells its size and pointer operands.
    RegWb(u8),
    /// SIMD/FP register: `num` 0..31, `is_d` selects the D (64) vs S (32) view.
    VReg {
        num: u8,
        is_d: bool,
    },
    /// The 128-bit `qN` view of a SIMD register, used by the vector load/store
    /// forms (`ldr`/`str qN`).
    QReg(u8),
    /// A byte/half scalar-SIMD view `bN`/`hN` (`size` 0 or 1). The word/dword
    /// views `sN`/`dN` are `VReg`; together they name the scalar destination of
    /// the across-lane reductions.
    VScalar {
        num: u8,
        size: u8,
    },
    /// SIMD vector-arrangement register view `vN.T`: `size` is the element-size
    /// log2 (byte 0 .. dword 3), `q` selects the 128- vs 64-bit register.
    VecReg {
        num: u8,
        size: u8,
        q: bool,
    },
    /// A single SIMD element `vN.T[index]`: `size` is the element-size log2,
    /// `index` the lane. Used by the lane-transfer forms (umov/smov/ins).
    VecElem {
        num: u8,
        size: u8,
        index: u8,
    },
    /// A SIMD register list `{v0.T, ..}` of `count` consecutive registers (1..4)
    /// starting at `first`, all of one arrangement. Used by ld1..ld4/st1..st4.
    VecList {
        first: u8,
        count: u8,
        size: u8,
        q: bool,
    },
    /// A SIMD register list with a lane `{v0.T, ..}[index]`: `count`
    /// consecutive registers (1..4) starting at `first`, one element each, of
    /// element-size log2 `size`. The operand of the single-structure
    /// ld1..ld4/st1..st4.
    VecListLane {
        first: u8,
        count: u8,
        size: u8,
        index: u8,
    },
    Imm(i64),
    /// A floating-point immediate as its 8-bit VFP encoding (`fmov Vd, #imm`).
    FpImm(u8),
    /// An `lsl #shift` modifier operand. In a shifted-register group it is the
    /// LSL kind; in an extended-register one, the width's identity extend.
    Lsl(u32),
    /// An `msl #shift` modifier operand of `movi` / `mvni`.
    Msl(u32),
    /// A shifted-register `<lsr|asr|ror> #amount` modifier (`kind` 1..3; LSL
    /// arrives as [`Opnd::Lsl`], which the extended forms also accept).
    Shift {
        kind: u8,
        amount: u8,
    },
    /// An extended-register `<extend> {#amount}` modifier; `option` is the
    /// 3-bit extend selector (UXTB 0 .. UXTX 3, SXTB 4 .. SXTX 7).
    Extend {
        option: u8,
        amount: u8,
    },
    /// A system register, as its 16-bit `mrs`/`msr` field
    /// (`op0<<14 | op1<<11 | CRn<<7 | CRm<<3 | op2`).
    SysReg(u16),
    /// A `dc`/`ic`/`tlbi`/`at`/`sys` system-operation base word (Rt field left
    /// zero); the encoder ORs in the register operand or xzr.
    SysOp(u32),
    /// A memory reference `[base, #off]` (`off` in bytes, signed); the form's
    /// offset field decides the scaling and range.
    Mem {
        base: u8,
        off: i64,
        /// Pre-index writeback (`[base, #off]!`); the offset forms leave it
        /// false.
        pre: bool,
    },
    /// A register-offset memory reference `[base, Rm, <option> {#shift}]`. The
    /// `option` is the 3-bit extend selector (UXTW 2, LSL/UXTX 3, SXTW 6,
    /// SXTX 7); `shift` is the written scale amount, `None` when absent.
    MemReg {
        base: u8,
        index: u8,
        option: u8,
        shift: Option<u8>,
    },
    /// A 4-bit condition code for the conditional-select forms.
    Cond(u8),
    /// An SVE predicate-constraint pattern, 0..31.
    SvePattern(u8),
    /// An SVE element-count multiplier `mul #imm`, as written.
    SveMul(i64),
    /// An SVE vector register `zN`, with its element-size log2, if written.
    ZReg {
        num: u8,
        size: Option<u8>,
    },
    /// An SVE predicate register `pN`, with its element-size log2, if written.
    PReg {
        num: u8,
        size: Option<u8>,
    },
    /// A governing predicate `pN/m` (`merge`) or `pN/z`.
    PRegQ {
        num: u8,
        merge: bool,
    },
    /// `[zN.T{, #off}]`: a vector base.
    ZMem {
        base: u8,
        size: u8,
        off: i64,
    },
    /// `[Xn|SP, zM.T{, <mod> {#amount}}]`: a scalar base and a vector
    /// index; `ext` is 0 none, 1 `lsl`, 2 `uxtw`, 3 `sxtw`.
    ZMemReg {
        base: u8,
        index: u8,
        size: u8,
        ext: u8,
        amount: Option<u8>,
    },
    /// An element `zN.T[index]` of an SVE vector.
    ZElem {
        num: u8,
        size: u8,
        index: u8,
    },
    /// An SVE register list `{zN.T, ..}` of `count` consecutive registers.
    ZList {
        first: u8,
        count: u8,
        size: u8,
    },
    /// `[base, #off, mul vl]`: an offset in vector or predicate lengths.
    MemVl {
        base: u8,
        off: i64,
    },
    /// An SME ZA array vector `za[Wv, #off]`; `select` is the W register.
    ZaVec {
        select: u8,
        off: i64,
    },
}

fn reg(o: Opnd) -> Result<u8, String> {
    match o {
        Opnd::Reg { num, .. }
        | Opnd::ZReg { num, .. }
        | Opnd::PReg { num, .. }
        | Opnd::PRegQ { num, .. }
        | Opnd::VReg { num, .. }
        | Opnd::VScalar { num, .. }
        | Opnd::ZElem { num, .. } => Ok(num),
        Opnd::ZList { first, .. } => Ok(first),
        // A memory reference contributes its base register (the Rn field).
        Opnd::Mem { base, .. } | Opnd::MemReg { base, .. } => Ok(base),
        _ => Err(String::from("inline asm: register operand expected")),
    }
}

fn imm(o: Opnd) -> Result<i64, String> {
    match o {
        Opnd::Imm(v) => Ok(v),
        _ => Err(String::from("inline asm: immediate operand expected")),
    }
}

/// An immediate field's value: a plain immediate, or a memory reference's
/// offset (the imm9/imm12 offset of the load-store forms). Used by the raw
/// unsigned and signed immediate fields, which a memory operand may feed.
fn imm_or_off(o: Opnd) -> Result<i64, String> {
    match o {
        Opnd::Imm(v) => Ok(v),
        Opnd::Mem { off, .. } => Ok(off),
        _ => Err(String::from("inline asm: immediate operand expected")),
    }
}

fn cond(o: Opnd) -> Result<u8, String> {
    match o {
        Opnd::Cond(c) => Ok(c),
        _ => Err(String::from("inline asm: condition operand expected")),
    }
}

fn op_matches(p: A64Op, o: Opnd) -> bool {
    match (p, o) {
        (A64Op::X, Opnd::Reg { is64, .. }) => is64,
        (A64Op::W, Opnd::Reg { is64, .. }) => !is64,
        (A64Op::RegAny, Opnd::Reg { .. }) => true,
        (A64Op::Imm, Opnd::Imm(_)) => true,
        (A64Op::OptLsl, Opnd::Lsl(_)) => true,
        (A64Op::OptShift, Opnd::Lsl(_) | Opnd::Shift { .. }) => true,
        (A64Op::OptExt, Opnd::Lsl(_) | Opnd::Extend { .. }) => true,
        (A64Op::Cond, Opnd::Cond(_)) => true,
        // The offset and writeback addressing modes are distinct catalog
        // shapes, so a pre-index operand never takes an offset-only encoding.
        (A64Op::Mem, Opnd::Mem { pre, .. }) => !pre,
        (A64Op::MemPre, Opnd::Mem { pre, .. }) => pre,
        (A64Op::MemReg, Opnd::MemReg { .. }) => true,
        (A64Op::OptPattern, Opnd::SvePattern(_)) => true,
        (A64Op::OptMul, Opnd::SveMul(_)) => true,
        (A64Op::Z, Opnd::ZReg { size: None, .. }) => true,
        (A64Op::Zt, Opnd::ZReg { size: Some(_), .. })
        | (A64Op::Pt, Opnd::PReg { size: Some(_), .. }) => true,
        (A64Op::Zs(k), Opnd::ZReg { size: Some(s), .. })
        | (A64Op::Ps(k), Opnd::PReg { size: Some(s), .. }) => s == k,
        (A64Op::P, Opnd::PReg { size: None, .. }) => true,
        (A64Op::PgM, Opnd::PRegQ { merge, .. }) => merge,
        (A64Op::PgZ, Opnd::PRegQ { merge, .. }) => !merge,
        (A64Op::PgMZ, Opnd::PRegQ { .. }) => true,
        (A64Op::Fpr(k), Opnd::VReg { is_d, .. }) => k == 2 + u8::from(is_d),
        (A64Op::Fpr(k), Opnd::VScalar { size, .. }) => k == size,
        (A64Op::ZList(c, k), Opnd::ZList { count, size, .. }) => count == c && size == k,
        (A64Op::FImm, Opnd::FpImm(_) | Opnd::Imm(0)) | (A64Op::FImm8, Opnd::FpImm(_)) => true,
        (A64Op::ZElem(k), Opnd::ZElem { size, .. }) => size == k,
        (A64Op::ZMem(k), Opnd::ZMem { size, .. }) => size == k,
        (
            A64Op::ZMemReg(k, kind),
            Opnd::ZMemReg {
                size, ext, amount, ..
            },
        ) => {
            size == k
                && match kind {
                    0 => ext == 0,
                    1 => ext == 1 && amount.is_some(),
                    2 => ext >= 2 && amount.is_none(),
                    _ => ext >= 2 && amount.is_some(),
                }
        }
        (A64Op::ZtElem, Opnd::ZElem { .. }) => true,
        (A64Op::Zero, Opnd::Imm(0)) => true,
        (
            A64Op::MemVl,
            Opnd::MemVl { .. }
            | Opnd::Mem {
                off: 0, pre: false, ..
            },
        ) => true,
        _ => false,
    }
}

/// A memory operand with a nonzero offset must feed an immediate field of the
/// form; otherwise a base-only shape would silently drop the written offset.
fn mem_offsets_consumed(f: &Form, ops: &[Opnd]) -> bool {
    ops.iter().enumerate().all(|(i, o)| {
        let Opnd::Mem { off, .. } = o else {
            return true;
        };
        *off == 0
            || f.fields.iter().any(|fl| match *fl {
                Field::UImm { op, .. }
                | Field::SImm { op, .. }
                | Field::ScaledUImm { op, .. }
                | Field::ScaledSImm { op, .. } => op as usize == i,
                _ => false,
            })
    })
}

/// The unscaled-offset (simm9) sibling of a scaled-offset load/store. The
/// assembler encodes a written offset the scaled uimm12 form cannot represent
/// through the sibling when simm9 can; the encoder does the same after the
/// scaled form's fields reject.
fn unscaled_sibling(mnem: &str) -> Option<&'static str> {
    Some(match mnem {
        "ldr" => "ldur",
        "ldrb" => "ldurb",
        "ldrh" => "ldurh",
        "ldrsb" => "ldursb",
        "ldrsh" => "ldursh",
        "ldrsw" => "ldursw",
        "str" => "stur",
        "strb" => "sturb",
        "strh" => "sturh",
        "prfm" => "prfum",
        _ => return None,
    })
}

/// Split the trailing `2` off a widening/narrowing mnemonic (`saddl2` yields
/// `("saddl", true)`); a plain mnemonic yields `is_upper = false`. Always
/// returns a value; the caller's own opcode table decides which names are real.
fn strip_widen2(mnem: &str) -> Option<(&str, bool)> {
    Some(match mnem.strip_suffix('2') {
        Some(base) => (base, true),
        None => (mnem, false),
    })
}

/// For an FP/SIMD `ldr`/`ldur`/`str`/`stur` whose transfer register is `rt`,
/// resolve the register number, the access-size log2 (0 for b, 1 for h, 2 for
/// s, 3 for d, 4 for q), and the immediate- and register-offset base words.
/// Returns None for a non-FP operand.
fn fp_ldst_reg(mnem: &str, rt: &Opnd) -> Option<(u8, u32, u32, u32)> {
    let is_ld = matches!(mnem, "ldr" | "ldur");
    Some(match *rt {
        Opnd::VScalar { num, size: 0 } => (
            num,
            0,
            if is_ld { 0x3D40_0000 } else { 0x3D00_0000 },
            if is_ld { 0x3C60_0800 } else { 0x3C20_0800 },
        ),
        Opnd::VScalar { num, size: 1 } => (
            num,
            1,
            if is_ld { 0x7D40_0000 } else { 0x7D00_0000 },
            if is_ld { 0x7C60_0800 } else { 0x7C20_0800 },
        ),
        Opnd::VReg { num, is_d: false } => (
            num,
            2,
            if is_ld { 0xBD40_0000 } else { 0xBD00_0000 },
            if is_ld { 0xBC60_0800 } else { 0xBC20_0800 },
        ),
        Opnd::VReg { num, is_d: true } => (
            num,
            3,
            if is_ld { 0xFD40_0000 } else { 0xFD00_0000 },
            if is_ld { 0xFC60_0800 } else { 0xFC20_0800 },
        ),
        Opnd::QReg(num) => (
            num,
            4,
            if is_ld { 0x3DC0_0000 } else { 0x3D80_0000 },
            if is_ld { 0x3CE0_0800 } else { 0x3CA0_0800 },
        ),
        _ => return None,
    })
}

/// Register number and `opc` selector (s 0, d 1, q 2) of a SIMD register-pair
/// transfer operand; `None` for a non-FP operand.
fn fp_pair_reg(o: &Opnd) -> Option<(u8, u8)> {
    Some(match *o {
        Opnd::VReg { num, is_d: false } => (num, 0),
        Opnd::VReg { num, is_d: true } => (num, 1),
        Opnd::QReg(num) => (num, 2),
        _ => return None,
    })
}

/// Encode one A64 instruction to its 32-bit word. Operand order is the written
/// (assembly) order. `OptLsl` slots may be omitted by the caller (a missing
/// trailing shift defaults to 0).
pub(crate) fn encode(mnemonic: &str, ops: &[Opnd]) -> Result<u32, String> {
    // The add/sub immediate field is unsigned, so a negative immediate
    // encodes as the opposite operation on the negated value: `cmp x0, #-16`
    // assembles as `cmn x0, #16`. The immediate is last, or last before an
    // explicit `lsl`.
    if let Some(opposite) = match mnemonic {
        "add" => Some("sub"),
        "sub" => Some("add"),
        "adds" => Some("subs"),
        "subs" => Some("adds"),
        "cmp" => Some("cmn"),
        "cmn" => Some("cmp"),
        _ => None,
    } && let Some(at) = ops
        .iter()
        .rposition(|o| !matches!(o, Opnd::Lsl(_)))
        .filter(|&i| matches!(ops[i], Opnd::Imm(v) if v < 0))
        && let Opnd::Imm(v) = ops[at]
        && let Some(neg) = v.checked_neg()
    {
        let mut swapped = ops.to_vec();
        swapped[at] = Opnd::Imm(neg);
        return encode(opposite, &swapped);
    }
    // A written `sp` is only ever a catalog form's business: the bespoke
    // arms below all encode register 31 as the zero register, so routing an sp
    // operand past them would silently drop the stack pointer.
    if ops.iter().any(|o| matches!(o, Opnd::Reg { sp: true, .. })) {
        return encode_catalog(mnemonic, ops);
    }
    if let Some(word) = encode_sve_state(mnemonic, ops) {
        return word;
    }
    // `mov Zd.T, #imm` is `dup` of an 8-bit immediate, else `dupm` of a
    // logical one.
    if mnemonic == "mov"
        && let [Opnd::ZReg { .. }, Opnd::Imm(_), ..] = ops
    {
        return encode_catalog("dup", ops).or_else(|e| encode_catalog("dupm", ops).map_err(|_| e));
    }
    if ops.iter().any(|o| {
        matches!(
            o,
            Opnd::ZReg { .. } | Opnd::PReg { .. } | Opnd::PRegQ { .. }
        )
    }) {
        return encode_catalog(mnemonic, ops);
    }
    // System-register move: `mrs Xt, <sysreg>` / `msr <sysreg>, Xt`. The
    // register is always 64-bit; the 16-bit `op0:op1:CRn:CRm:op2` field sits at
    // bit 5, with the L bit (read/write) fixed by the base word.
    if mnemonic == "mrs" || mnemonic == "msr" {
        let (base, rt, field) = match (mnemonic, ops) {
            ("mrs", [Opnd::Reg { num, .. }, Opnd::SysReg(f)]) => (0xD520_0000u32, *num, *f),
            ("msr", [Opnd::SysReg(f), Opnd::Reg { num, .. }]) => (0xD500_0000u32, *num, *f),
            _ => return Err(String::from("inline asm: bad mrs/msr operands")),
        };
        return Ok(base | ((field as u32) << 5) | (rt as u32 & 31));
    }
    // `casp{,a,l,al} <Rs>, <R(s+1)>, <Rt>, <R(t+1)>, [<Xn|SP>]` -- the LSE
    // compare-and-swap-pair. Only Rs (bit 16), Rt (bit 0) and Rn (bit 5) are
    // encoded; the second and fourth operands are the implied Rs+1 / Rt+1 and
    // are validated, not stored. Rs and Rt must be even. Byte-identical to GNU
    // as: `casp x0,x1,x2,x3,[x4]` is 0x4820_7C82.
    if let "casp" | "caspa" | "caspl" | "caspal" = mnemonic {
        let [
            Opnd::Reg { num: rs, is64, .. },
            Opnd::Reg {
                num: rs2, is64: w1, ..
            },
            Opnd::Reg {
                num: rt, is64: w2, ..
            },
            Opnd::Reg {
                num: rt2, is64: w3, ..
            },
            Opnd::Mem {
                base: rn,
                off: 0,
                pre: false,
            },
        ] = *ops
        else {
            return Err(String::from(
                "inline asm: casp needs <Rs>, <Rs+1>, <Rt>, <Rt+1>, [Xn]",
            ));
        };
        if is64 != w1 || is64 != w2 || is64 != w3 {
            return Err(String::from("inline asm: casp register widths differ"));
        }
        if rs % 2 != 0 || rt % 2 != 0 {
            return Err(String::from("inline asm: casp Rs and Rt must be even"));
        }
        if rs2 != rs + 1 || rt2 != rt + 1 {
            return Err(String::from(
                "inline asm: casp second/fourth register must be Rs+1 / Rt+1",
            ));
        }
        let acquire = matches!(mnemonic, "caspa" | "caspal");
        let release = matches!(mnemonic, "caspl" | "caspal");
        let base = 0x0820_7C00u32
            | if is64 { 1 << 30 } else { 0 }
            | if acquire { 1 << 22 } else { 0 }
            | if release { 1 << 15 } else { 0 };
        return Ok(base | ((rs as u32) << 16) | ((rn as u32) << 5) | (rt as u32));
    }
    // Memory copy / set (FEAT_MOPS). Every mnemonic shares one field layout --
    // destination pointer at bit 0, size at bit 5, source pointer or set value
    // at bit 16 -- so the option and stage suffixes only pick the base word.
    // `cpy` takes `[Xd]!, [Xs]!, Xn!` and `set` takes `[Xd]!, Xn!, Xs`.
    if let Some(base) = mops_base(mnemonic) {
        let (rd, rn, rs, set) = match ops {
            [
                Opnd::Mem {
                    base: rd,
                    off: 0,
                    pre: true,
                },
                Opnd::Mem {
                    base: rs,
                    off: 0,
                    pre: true,
                },
                Opnd::RegWb(rn),
            ] => (*rd, *rn, *rs, false),
            [
                Opnd::Mem {
                    base: rd,
                    off: 0,
                    pre: true,
                },
                Opnd::RegWb(rn),
                Opnd::Reg {
                    num: rs,
                    is64: true,
                    sp: false,
                },
            ] => (*rd, *rn, *rs, true),
            _ => {
                return Err(format!(
                    "inline asm: `{mnemonic}` needs `[Xd]!, [Xs]!, Xn!` or `[Xd]!, Xn!, Xs`"
                ));
            }
        };
        // Register 31 is rejected wherever the operand is a pointer or the
        // size; only the set value reads it, as xzr.
        if rd == 31 || rn == 31 || (!set && rs == 31) {
            return Err(format!(
                "inline asm: `{mnemonic}` needs a 64-bit integer register here"
            ));
        }
        if rd == rn || rd == rs || rn == rs {
            return Err(format!(
                "inline asm: `{mnemonic}` operands must be distinct registers"
            ));
        }
        return Ok(base | ((rs as u32) << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // fmov between a SIMD/FP register and a GP register (bridging the two
    // register files), or an FP-to-FP move. The GP<->FP forms require matching
    // widths (Xd<->Dn, Wd<->Sn), or name the top half of a vector
    // (Vd.D[1]<->Xn); Rn/Rd sit at their usual positions. Register 31 there
    // is the zero register, so `sp` is refused.
    if mnemonic == "fmov" {
        return match ops {
            [
                Opnd::Reg {
                    num: rd,
                    is64,
                    sp: false,
                },
                Opnd::VReg { num: vn, is_d },
            ] if is64 == is_d => {
                let base = if *is64 { 0x9E66_0000u32 } else { 0x1E26_0000 };
                Ok(base | ((*vn as u32) << 5) | (*rd as u32))
            }
            [
                Opnd::VReg { num: vd, is_d },
                Opnd::Reg {
                    num: rn,
                    is64,
                    sp: false,
                },
            ] if is64 == is_d => {
                let base = if *is_d { 0x9E67_0000u32 } else { 0x1E27_0000 };
                Ok(base | ((*rn as u32) << 5) | (*vd as u32))
            }
            [
                Opnd::Reg {
                    num: rd,
                    is64: true,
                    sp: false,
                },
                Opnd::VecElem {
                    num: vn,
                    size: 3,
                    index: 1,
                },
            ] => Ok(0x9EAE_0000 | ((*vn as u32) << 5) | (*rd as u32)),
            [
                Opnd::VecElem {
                    num: vd,
                    size: 3,
                    index: 1,
                },
                Opnd::Reg {
                    num: rn,
                    is64: true,
                    sp: false,
                },
            ] => Ok(0x9EAF_0000 | ((*rn as u32) << 5) | (*vd as u32)),
            [
                Opnd::VReg { num: vd, is_d: d1 },
                Opnd::VReg { num: vn, is_d: d2 },
            ] if d1 == d2 => {
                let base = if *d1 { 0x1E60_4000u32 } else { 0x1E20_4000 };
                Ok(base | ((*vn as u32) << 5) | (*vd as u32))
            }
            // Scalar FP immediate `fmov Dd|Sd, #imm`: type bit selects double,
            // the 8-bit VFP value sits at bit 13.
            [Opnd::VReg { num: rd, is_d }, Opnd::FpImm(imm8)] => {
                let base = if *is_d { 0x1E60_1000u32 } else { 0x1E20_1000 };
                Ok(base | ((*imm8 as u32) << 13) | (*rd as u32))
            }
            // Vector FP immediate `fmov Vd.T, #imm` (T = 2s/4s/2d): the modified-
            // immediate cmode 1111; op (bit 29) selects the .2d double form and
            // the 8-bit value splits abc:defgh.
            [Opnd::VecReg { num: rd, size, q }, Opnd::FpImm(imm8)] => {
                if *size < 2 {
                    return Err(String::from(
                        "inline asm: vector fmov immediate needs 2s/4s/2d",
                    ));
                }
                if *size == 3 && !*q {
                    return Err(String::from("inline asm: .1d is reserved (use .2d)"));
                }
                let v = *imm8 as u32;
                Ok(0x0F00_F400
                    | (if *size == 3 { 1u32 << 29 } else { 0 })
                    | (if *q { 1u32 << 30 } else { 0 })
                    | ((v >> 5) << 16)
                    | ((v & 0x1F) << 5)
                    | (*rd as u32))
            }
            _ => Err(String::from(
                "inline asm: bad fmov operands (D<->X, S<->W, V.D[1]<->X, D<->D, S<->S, or #imm)",
            )),
        };
    }
    // Scalar FP two-source: `<fadd|fsub|fmul|fdiv|fmax|fmin|fmaxnm|fminnm|fnmul> Dd|Sd, ...`,
    // one width. `type` bit 22 selects double; the opcode sits at bit 12. The
    // same mnemonics on vector (VecReg) operands fall through to the SIMD arm.
    if let Some(opc) = match mnemonic {
        "fmul" => Some(0u32),
        "fdiv" => Some(1),
        "fadd" => Some(2),
        "fsub" => Some(3),
        "fmax" => Some(4),
        "fmin" => Some(5),
        "fmaxnm" => Some(6),
        "fminnm" => Some(7),
        "fnmul" => Some(8),
        _ => None,
    } && let [
        Opnd::VReg { num: rd, is_d: d0 },
        Opnd::VReg { num: rn, is_d: d1 },
        Opnd::VReg { num: rm, is_d: d2 },
    ] = *ops
    {
        if d0 != d1 || d1 != d2 {
            return Err(String::from(
                "inline asm: FP arithmetic operand widths differ",
            ));
        }
        let base = 0x1E20_0800u32 | if d0 { 0x40_0000 } else { 0 };
        return Ok(base | (opc << 12) | ((rm as u32) << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // Scalar FP fused multiply-add: `<fmadd|fmsub|fnmadd|fnmsub> Dd, Dn, Dm,
    // Da`, one width. o1 (bit 21) negates the product, o0 (bit 15) subtracts
    // it.
    if let Some(op) = match mnemonic {
        "fmadd" => Some(0u32),
        "fmsub" => Some(0x8000),
        "fnmadd" => Some(0x20_0000),
        "fnmsub" => Some(0x20_8000),
        _ => None,
    } && let [
        Opnd::VReg { num: rd, is_d: d0 },
        Opnd::VReg { num: rn, is_d: d1 },
        Opnd::VReg { num: rm, is_d: d2 },
        Opnd::VReg { num: ra, is_d: d3 },
    ] = *ops
    {
        if d0 != d1 || d1 != d2 || d2 != d3 {
            return Err(String::from(
                "inline asm: FP arithmetic operand widths differ",
            ));
        }
        let base = 0x1F00_0000u32 | if d0 { 0x40_0000 } else { 0 } | op;
        let sources = ((rm as u32) << 16) | ((ra as u32) << 10) | ((rn as u32) << 5);
        return Ok(base | sources | (rd as u32));
    }
    // Scalar FP conditional select `fcsel Dd, Dn, Dm, cond` and conditional
    // compare `fccmp|fccmpe Dn, Dm, #nzcv, cond`, one width.
    if mnemonic == "fcsel"
        && let [
            Opnd::VReg { num: rd, is_d: d0 },
            Opnd::VReg { num: rn, is_d: d1 },
            Opnd::VReg { num: rm, is_d: d2 },
            Opnd::Cond(cond),
        ] = *ops
        && d0 == d1
        && d1 == d2
    {
        let base = 0x1E20_0C00u32 | if d0 { 0x40_0000 } else { 0 };
        let sources = ((rm as u32) << 16) | ((cond as u32) << 12) | ((rn as u32) << 5);
        return Ok(base | sources | (rd as u32));
    }
    if let "fccmp" | "fccmpe" = mnemonic
        && let [
            Opnd::VReg { num: rn, is_d: d0 },
            Opnd::VReg { num: rm, is_d: d1 },
            Opnd::Imm(nzcv @ 0..=15),
            Opnd::Cond(cond),
        ] = *ops
        && d0 == d1
    {
        let base = 0x1E20_0400u32 | if d0 { 0x40_0000 } else { 0 };
        let signaling = if mnemonic == "fccmpe" { 0x10 } else { 0 };
        let sources = ((rm as u32) << 16) | ((cond as u32) << 12) | ((rn as u32) << 5);
        return Ok(base | sources | signaling | (nzcv as u32));
    }
    // `movi Dd, #imm`: each byte of the 64-bit immediate is all ones or all
    // zeros, a bit a byte in a:b:c (bits 18..16) and d:e:f:g:h (bits 9..5).
    if mnemonic == "movi"
        && let [
            Opnd::VReg {
                num: rd,
                is_d: true,
            },
            Opnd::Imm(imm),
        ] = *ops
    {
        let mut bits = 0u32;
        for (k, byte) in imm.to_le_bytes().into_iter().enumerate() {
            match byte {
                0 => {}
                0xff => bits |= 1 << k,
                _ => return Err(String::from("inline asm: bad movi immediate")),
            }
        }
        return Ok(0x2F00_E400 | ((bits >> 5) << 16) | ((bits & 0x1f) << 5) | (rd as u32));
    }
    // Scalar FP one-source: `<fneg|fabs|fsqrt> Dd|Sd, ...`, one width (single =
    // double base less the type bit). The same mnemonics on vector (VecReg)
    // operands fall through to the SIMD two-register-misc arm.
    if let Some(base_d) = match mnemonic {
        "fabs" => Some(0x1E60_C000u32),
        "fneg" => Some(0x1E61_4000),
        "fsqrt" => Some(0x1E61_C000),
        "frintn" => Some(0x1E64_4000),
        "frintp" => Some(0x1E64_C000),
        "frintm" => Some(0x1E65_4000),
        "frintz" => Some(0x1E65_C000),
        "frinta" => Some(0x1E66_4000),
        "frintx" => Some(0x1E67_4000),
        "frinti" => Some(0x1E67_C000),
        "frint32z" => Some(0x1E68_4000),
        "frint32x" => Some(0x1E68_C000),
        "frint64z" => Some(0x1E69_4000),
        "frint64x" => Some(0x1E69_C000),
        _ => None,
    } && let [
        Opnd::VReg { num: rd, is_d: d0 },
        Opnd::VReg { num: rn, is_d: d1 },
    ] = *ops
    {
        if d0 != d1 {
            return Err(String::from("inline asm: FP unary operand widths differ"));
        }
        let base = if d0 { base_d } else { base_d - 0x40_0000 };
        return Ok(base | ((rn as u32) << 5) | (rd as u32));
    }
    // FP compare `fcmp`/`fcmpe Vn, {Vm | #0.0}` sets the flags. The result field
    // is the compare opcode: the register form is zero, the `#0.0` form sets
    // bit 3, and the exception-signaling `fcmpe` adds bit 4.
    if let "fcmp" | "fcmpe" = mnemonic {
        let e = if mnemonic == "fcmpe" { 0x10u32 } else { 0 };
        return match *ops {
            [
                Opnd::VReg { num: rn, is_d },
                Opnd::VReg { num: rm, is_d: d2 },
            ] if is_d == d2 => {
                let base = if is_d { 0x1E60_2000u32 } else { 0x1E20_2000 };
                Ok(base | ((rm as u32) << 16) | ((rn as u32) << 5) | e)
            }
            [Opnd::VReg { num: rn, is_d }, Opnd::Imm(0)] => {
                let base = if is_d { 0x1E60_2000u32 } else { 0x1E20_2000 };
                Ok(base | ((rn as u32) << 5) | 8 | e)
            }
            _ => Err(String::from("inline asm: bad fcmp/fcmpe operands")),
        };
    }
    // SIMD conversions between integer and FP lanes of one width: the vector
    // `Vd.T, Vn.T` (T = 2s/4s/2d) and the scalar `Rd, Rn` over the s or d
    // view (bits 30 and 28 set); sz (bit 22) selects double. A `#fbits`
    // operand makes the fixed-point form, whose immh:immb is 2 * esize -
    // fbits.
    if let Some((base, fixed)) = match mnemonic {
        "scvtf" => Some((0x0E21_D800u32, Some(0x0F00_E400u32))),
        "ucvtf" => Some((0x2E21_D800, Some(0x2F00_E400))),
        "fcvtzs" => Some((0x0EA1_B800, Some(0x0F00_FC00))),
        "fcvtzu" => Some((0x2EA1_B800, Some(0x2F00_FC00))),
        "fcvtns" => Some((0x0E21_A800, None)),
        "fcvtnu" => Some((0x2E21_A800, None)),
        "fcvtms" => Some((0x0E21_B800, None)),
        "fcvtmu" => Some((0x2E21_B800, None)),
        "fcvtps" => Some((0x0EA1_A800, None)),
        "fcvtpu" => Some((0x2EA1_A800, None)),
        "fcvtas" => Some((0x0E21_C800, None)),
        "fcvtau" => Some((0x2E21_C800, None)),
        _ => None,
    } && let Some((rd, rn, size, q, fbits)) = match *ops {
        [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
            ref rest @ ..,
        ] if size == s1 && q == q1 => Some((rd, rn, size, Some(q), rest.first().copied())),
        [
            Opnd::VReg { num: rd, is_d },
            Opnd::VReg { num: rn, is_d: d1 },
            ref rest @ ..,
        ] if is_d == d1 => Some((rd, rn, 2 + u8::from(is_d), None, rest.first().copied())),
        _ => None,
    } {
        if size < 2 || (size == 3 && q == Some(false)) {
            return Err(String::from(
                "inline asm: vector conversions take 2s/4s/2d on both sides",
            ));
        }
        let form = match q {
            Some(q) => u32::from(q) << 30,
            None => 0x5000_0000,
        };
        let esize = 8i64 << size;
        let word = match (fbits, fixed) {
            (None, _) => base | if size == 3 { 0x40_0000 } else { 0 },
            (Some(Opnd::Imm(f)), Some(fixed)) if (1..=esize).contains(&f) => {
                fixed | ((2 * esize - f) as u32) << 16
            }
            _ => return Err(format!("inline asm: bad `{mnemonic}` fraction bits")),
        };
        return Ok(word | form | (u32::from(rn) << 5) | u32::from(rd));
    }
    // SIMD single <-> double: `fcvtl{2} Vd.2d, Vn.2s|4s` widens the lower (upper)
    // half, `fcvtn{2} Vd.2s|4s, Vn.2d` narrows into it.
    if let Some((base, upper, widen)) = match mnemonic {
        "fcvtl" => Some((0x0E61_7800u32, false, true)),
        "fcvtl2" => Some((0x0E61_7800, true, true)),
        "fcvtn" => Some((0x0E61_6800, false, false)),
        "fcvtn2" => Some((0x0E61_6800, true, false)),
        "fcvtxn" => Some((0x2E61_6800, false, false)),
        "fcvtxn2" => Some((0x2E61_6800, true, false)),
        _ => None,
    } {
        let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
        ] = *ops
        else {
            return Err(String::from("inline asm: bad fcvtl/fcvtn operands"));
        };
        let (dst, src) = ((size, q), (s1, q1));
        let (wide, narrow) = if widen { (dst, src) } else { (src, dst) };
        if wide != (3, true) || narrow != (2, upper) {
            return Err(String::from(
                "inline asm: fcvtl/fcvtn pair 2d with 2s (4s for the `2` forms)",
            ));
        }
        return Ok(base | (u32::from(upper) << 30) | ((rn as u32) << 5) | (rd as u32));
    }
    // Integer -> FP: `scvtf|ucvtf Vd, Rn`. sf (bit 31) is the integer width,
    // the type bit (22) the FP width, bit 16 selects unsigned.
    if let Some(uns) = match mnemonic {
        "scvtf" => Some(0u32),
        "ucvtf" => Some(0x1_0000),
        _ => None,
    } {
        // The fixed-point form `Vd, Rn, #fbits` holds 64 - fbits in `scale`
        // (bits 15..10); fbits is at most the integer's width.
        if let [
            Opnd::VReg { num: rd, is_d },
            Opnd::Reg { num: rn, is64, .. },
            Opnd::Imm(fbits),
        ] = *ops
        {
            if !(1..=if is64 { 64 } else { 32 }).contains(&fbits) {
                return Err(String::from("inline asm: bad scvtf/ucvtf fraction bits"));
            }
            let base = if is64 { 0x8000_0000u32 } else { 0 }
                | 0x1E02_0000
                | if is_d { 0x40_0000 } else { 0 }
                | uns;
            let scale = (64 - fbits) as u32;
            return Ok(base | (scale << 10) | ((rn as u32) << 5) | (rd as u32));
        }
        let [
            Opnd::VReg { num: rd, is_d },
            Opnd::Reg { num: rn, is64, .. },
        ] = *ops
        else {
            return Err(String::from("inline asm: bad scvtf/ucvtf operands"));
        };
        let base = if is64 { 0x8000_0000u32 } else { 0 }
            | 0x1E22_0000
            | if is_d { 0x40_0000 } else { 0 }
            | uns;
        return Ok(base | ((rn as u32) << 5) | (rd as u32));
    }
    // FP -> integer, rounding toward zero: `fcvtzs|fcvtzu Rd, Vn`.
    if let Some(uns) = match mnemonic {
        "fcvtzs" => Some(0u32),
        "fcvtzu" => Some(0x1_0000),
        _ => None,
    } {
        // The fixed-point form `Rd, Vn, #fbits`, as for `scvtf`.
        if let [
            Opnd::Reg { num: rd, is64, .. },
            Opnd::VReg { num: rn, is_d },
            Opnd::Imm(fbits),
        ] = *ops
        {
            if !(1..=if is64 { 64 } else { 32 }).contains(&fbits) {
                return Err(String::from("inline asm: bad fcvtzs/fcvtzu fraction bits"));
            }
            let base = if is64 { 0x8000_0000u32 } else { 0 }
                | 0x1E18_0000
                | if is_d { 0x40_0000 } else { 0 }
                | uns;
            let scale = (64 - fbits) as u32;
            return Ok(base | (scale << 10) | ((rn as u32) << 5) | (rd as u32));
        }
        let [
            Opnd::Reg { num: rd, is64, .. },
            Opnd::VReg { num: rn, is_d },
        ] = *ops
        else {
            return Err(String::from("inline asm: bad fcvtzs/fcvtzu operands"));
        };
        let base = if is64 { 0x8000_0000u32 } else { 0 }
            | 0x1E38_0000
            | if is_d { 0x40_0000 } else { 0 }
            | uns;
        return Ok(base | ((rn as u32) << 5) | (rd as u32));
    }
    // FP size conversion between single and double: `fcvt Vd, Vn`.
    if mnemonic == "fcvt" {
        let [
            Opnd::VReg {
                num: rd,
                is_d: dst_d,
            },
            Opnd::VReg {
                num: rn,
                is_d: src_d,
            },
        ] = *ops
        else {
            return Err(String::from("inline asm: bad fcvt operands"));
        };
        let base = match (dst_d, src_d) {
            (false, true) => 0x1E62_4000u32, // Sd, Dn (double -> single)
            (true, false) => 0x1E22_C000,    // Dd, Sn (single -> double)
            _ => {
                return Err(String::from(
                    "inline asm: fcvt needs different source and destination widths",
                ));
            }
        };
        return Ok(base | ((rn as u32) << 5) | (rd as u32));
    }
    // SIMD `dup Vd.T, Rn`: broadcast a GP register into every lane. The imm5
    // field carries the element size as a one-hot bit. Valid targets are
    // 8b/16b/4h/8h/2s/4s/2d; the single-lane .1d is not a broadcast target.
    // The element form `dup Bd|Hd|Sd|Dd, Vn.T[i]` is handled with its `mov`
    // spelling below, so a non-GP source falls through rather than erroring.
    if mnemonic == "dup"
        && let [Opnd::VecReg { num: rd, size, q }, Opnd::Reg { num: rn, .. }] = *ops
    {
        if size > 3 || (size == 3 && !q) {
            return Err(String::from(
                "inline asm: bad dup arrangement (8b/16b/4h/8h/2s/4s/2d)",
            ));
        }
        let imm5 = 1u32 << size;
        return Ok((if q { 1u32 << 30 } else { 0 })
            | 0x0E00_0C00
            | (imm5 << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD `dup Vd.T, Vn.Ts[i]`: broadcast one lane across the destination.
    // Same imm5 encoding as the scalar `dup Bd|Hd|Sd|Dd, Vn.T[i]` below but
    // with a vector destination, so Q comes from the arrangement. The
    // destination element size must equal the source's; .1d is not a target.
    if mnemonic == "dup"
        && let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecElem {
                num: rn,
                size: esize,
                index,
            },
        ] = *ops
    {
        if size != esize {
            return Err(String::from(
                "inline asm: dup arrangement must name the source element size",
            ));
        }
        if size > 3 || (size == 3 && !q) {
            return Err(String::from(
                "inline asm: bad dup arrangement (8b/16b/4h/8h/2s/4s/2d)",
            ));
        }
        let imm5 = ((index as u32) << (size + 1)) | (1u32 << size);
        return Ok((if q { 1u32 << 30 } else { 0 })
            | 0x0E00_0400
            | (imm5 << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD `rbit Vd.T, Vn.T`: reverse the bits of every byte. Byte
    // arrangements only, so Q is the sole size input; the GP `rbit Wd, Wn`
    // and `rbit Xd, Xn` stay in the catalog.
    if mnemonic == "rbit"
        && let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
        ] = *ops
    {
        if size != 0 || s1 != 0 || q != q1 {
            return Err(String::from("inline asm: bad rbit arrangement (8b/16b)"));
        }
        return Ok((if q { 1u32 << 30 } else { 0 })
            | 0x2E60_5800
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // The dot products `<sdot|udot|usdot> Vd.2s|4s, Vn.8b|16b, Vm.8b|16b`, by
    // element `Vm.4b[i]` (an s element, H:L the index, M Vm's high bit;
    // sudot only by element), and the FEAT_I8MM matrix products
    // `<smmla|ummla|usmmla> Vd.4s, Vn.16b, Vm.16b`.
    if let Some((vector, element, matrix)) = match mnemonic {
        "sdot" => Some((Some(0x0E80_9400u32), Some(0x0F80_E000u32), false)),
        "udot" => Some((Some(0x2E80_9400), Some(0x2F80_E000), false)),
        "usdot" => Some((Some(0x0E80_9C00), Some(0x0F80_F000), false)),
        "sudot" => Some((None, Some(0x0F00_F000), false)),
        "smmla" => Some((Some(0x4E80_A400), None, true)),
        "ummla" => Some((Some(0x6E80_A400), None, true)),
        "usmmla" => Some((Some(0x4E80_AC00), None, true)),
        _ => None,
    } && let [
        Opnd::VecReg {
            num: rd,
            size: 2,
            q,
        },
        Opnd::VecReg {
            num: rn,
            size: 0,
            q: q1,
        },
        m,
    ] = *ops
        && q == q1
        && (q || !matrix)
    {
        let qbit = u32::from(q) << 30;
        let word = match (m, vector, element) {
            (
                Opnd::VecReg {
                    num: rm,
                    size: 0,
                    q: q2,
                },
                Some(base),
                _,
            ) if q2 == q => base | (u32::from(rm) << 16),
            (
                Opnd::VecElem {
                    num: rm,
                    size: 2,
                    index: i @ 0..=3,
                },
                _,
                Some(base),
            ) => {
                base | (u32::from(i & 1) << 21) | (u32::from(rm) << 16) | (u32::from(i >> 1) << 11)
            }
            _ => return Err(format!("inline asm: bad `{mnemonic}` operands")),
        };
        return Ok(word | qbit | (u32::from(rn) << 5) | u32::from(rd));
    }
    // SIMD high-half narrowing `<addhn|raddhn|subhn|rsubhn>{2} Vd.<Tb>, Vn.<Ta>,
    // Vm.<Ta>`: size (bit 22) is the destination width, the sources one size
    // wider; the `2` form writes the upper half (Q at 30).
    if let Some((nmnem, upper)) = strip_widen2(mnemonic)
        && let Some(base) = match nmnem {
            "addhn" => Some(0x0E20_4000u32),
            "raddhn" => Some(0x2E20_4000),
            "subhn" => Some(0x0E20_6000),
            "rsubhn" => Some(0x2E20_6000),
            _ => None,
        }
        && let [
            Opnd::VecReg {
                num: rd,
                size: ds,
                q: dq,
            },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: true,
            },
            Opnd::VecReg {
                num: rm,
                size: s2,
                q: true,
            },
        ] = *ops
        && s1 == s2
        && s1 == ds + 1
        && ds < 3
        && dq == upper
    {
        return Ok(base
            | (u32::from(upper) << 30)
            | (u32::from(ds) << 22)
            | (u32::from(rm) << 16)
            | (u32::from(rn) << 5)
            | u32::from(rd));
    }
    // SIMD by element `<op> Vd.T, Vn.T, Vm.Ts[i]`, and the FP forms' scalar
    // `Rd, Rn, Vm.Ts[i]` (bits 30 and 28 set): size at 22 (1:sz for FP),
    // opcode at 12 and U at 29 name the operation. The index is H:L:M for a
    // halfword element, whose Vm is bounded to v0..v15, H:L for a word one
    // and H for a doubleword, M carrying Vm's high bit.
    if let Some((u, opcode, fp)) = match mnemonic {
        "mul" => Some((0u32, 0b1000u32, false)),
        "mla" => Some((1, 0b0000, false)),
        "mls" => Some((1, 0b0100, false)),
        "sqdmulh" => Some((0, 0b1100, false)),
        "sqrdmulh" => Some((0, 0b1101, false)),
        "sqrdmlah" => Some((1, 0b1101, false)),
        "sqrdmlsh" => Some((1, 0b1111, false)),
        "fmul" => Some((0, 0b1001, true)),
        "fmulx" => Some((1, 0b1001, true)),
        "fmla" => Some((0, 0b0001, true)),
        "fmls" => Some((0, 0b0101, true)),
        _ => None,
    } && let [
        dst,
        src,
        Opnd::VecElem {
            num: rm,
            size: es,
            index,
        },
    ] = *ops
    {
        let (rd, rn, size, form) = match (dst, src) {
            (
                Opnd::VecReg { num: rd, size, q },
                Opnd::VecReg {
                    num: rn,
                    size: s1,
                    q: q1,
                },
            ) if size == s1 && q == q1 && (size < 3 || q) => (rd, rn, size, u32::from(q) << 30),
            (Opnd::VReg { num: rd, is_d }, Opnd::VReg { num: rn, is_d: d1 })
                if fp && is_d == d1 =>
            {
                (rd, rn, 2 + u8::from(is_d), 0x5000_0000)
            }
            _ => return Err(format!("inline asm: bad `{mnemonic}` by-element operands")),
        };
        let sizes = if fp { 2..=3 } else { 1..=2 };
        if es != size || !sizes.contains(&size) || index >= 16 >> size {
            return Err(format!("inline asm: bad `{mnemonic}` element"));
        }
        if size == 1 && rm > 15 {
            return Err(String::from(
                "inline asm: a halfword element selects Vm from v0..v15",
            ));
        }
        let (h, l, m) = match size {
            1 => (index >> 2 & 1, index >> 1 & 1, index & 1),
            2 => (index >> 1 & 1, index & 1, rm >> 4 & 1),
            _ => (index & 1, 0, rm >> 4 & 1),
        };
        let field = match fp {
            true => (2 | u32::from(size == 3)) << 22,
            false => u32::from(size) << 22,
        };
        return Ok(0x0F00_0000
            | form
            | (u << 29)
            | field
            | (u32::from(l) << 21)
            | (u32::from(m) << 20)
            | (u32::from(rm & 0xF) << 16)
            | (opcode << 12)
            | (u32::from(h) << 11)
            | (u32::from(rn) << 5)
            | u32::from(rd));
    }
    // The reciprocal exponent `frecpx Rd, Rn`, scalar only: sz (bit 22)
    // selects the d view.
    if mnemonic == "frecpx"
        && let [
            Opnd::VReg { num: rd, is_d },
            Opnd::VReg { num: rn, is_d: d1 },
        ] = *ops
        && is_d == d1
    {
        return Ok(0x5EA1_F800 | (u32::from(is_d) << 22) | (u32::from(rn) << 5) | u32::from(rd));
    }
    // SIMD compares with zero `Vd.T, Vn.T, #0` (`#0.0` for the FP forms), and
    // the scalar `Rd, Rn, #0` over the d view (s or d for FP): size at bit 22,
    // or sz for FP, Q at 30, the scalar form at bits 30 and 28.
    if let Some((base, fp)) = match mnemonic {
        "cmgt" => Some((0x0E20_8800u32, false)),
        "cmeq" => Some((0x0E20_9800, false)),
        "cmlt" => Some((0x0E20_A800, false)),
        "cmge" => Some((0x2E20_8800, false)),
        "cmle" => Some((0x2E20_9800, false)),
        "fcmgt" => Some((0x0EA0_C800, true)),
        "fcmeq" => Some((0x0EA0_D800, true)),
        "fcmlt" => Some((0x0EA0_E800, true)),
        "fcmge" => Some((0x2EA0_C800, true)),
        "fcmle" => Some((0x2EA0_D800, true)),
        _ => None,
    } && let [dst, src, Opnd::Imm(0)] = *ops
    {
        let field = |size: u8| match fp {
            true => u32::from(size == 3) << 22,
            false => u32::from(size) << 22,
        };
        return match (dst, src) {
            (
                Opnd::VecReg { num: rd, size, q },
                Opnd::VecReg {
                    num: rn,
                    size: s1,
                    q: q1,
                },
            ) if size == s1 && q == q1 && (size < 3 || q) && (!fp || size >= 2) => Ok(base
                | (u32::from(q) << 30)
                | field(size)
                | (u32::from(rn) << 5)
                | u32::from(rd)),
            (Opnd::VReg { num: rd, is_d }, Opnd::VReg { num: rn, is_d: d1 })
                if is_d == d1 && (fp || is_d) =>
            {
                let size = if is_d { 3 } else { 2 };
                Ok(base | 0x5000_0000 | field(size) | (u32::from(rn) << 5) | u32::from(rd))
            }
            _ => Err(format!("inline asm: bad `{mnemonic}` compare with zero")),
        };
    }
    // SIMD three-same extension `<sqrdmlah|sqrdmlsh> Vd.T, Vn.T, Vm.T`
    // (FEAT_RDM) on halfword and word lanes: size at 22, Q at 30.
    if let Some(base) = match mnemonic {
        "sqrdmlah" => Some(0x2E00_8400u32),
        "sqrdmlsh" => Some(0x2E00_8C00),
        _ => None,
    } && let [
        Opnd::VecReg { num: rd, size, q },
        Opnd::VecReg {
            num: rn,
            size: s1,
            q: q1,
        },
        Opnd::VecReg {
            num: rm,
            size: s2,
            q: q2,
        },
    ] = *ops
    {
        if size != s1 || size != s2 || q != q1 || q != q2 || !(1..=2).contains(&size) {
            return Err(format!("inline asm: bad `{mnemonic}` arrangement"));
        }
        return Ok(base
            | (u32::from(q) << 30)
            | (u32::from(size) << 22)
            | (u32::from(rm) << 16)
            | (u32::from(rn) << 5)
            | u32::from(rd));
    }
    // SIMD three-same integer ops `Vd.T, Vn.T, Vm.T`, one arrangement. size at
    // bit 22, Q at 30, U at 29, the opcode in the base word; `lo..=hi` bounds
    // the element size (mul/min/max/mla/abd have no 64-bit form). GP add/sub/mul
    // (Reg operands) fall through to the catalog below. `scalar` is the
    // smallest element of the scalar form `Rd, Rn, Rm` over the s or d view
    // (bits 30 and 28 set), where the instruction has one.
    let three_same = match mnemonic {
        "add" => Some((0x0E20_8400u32, 0u32, 0u8, 3u8, Some(3u8))),
        "sub" => Some((0x0E20_8400, 1, 0, 3, Some(3))),
        "mul" => Some((0x0E20_9C00, 0, 0, 2, None)),
        "pmul" => Some((0x0E20_9C00, 1, 0, 0, None)),
        "cmeq" => Some((0x0E20_8C00, 1, 0, 3, Some(3))),
        "cmtst" => Some((0x0E20_8C00, 0, 0, 3, Some(3))),
        "cmgt" => Some((0x0E20_3400, 0, 0, 3, Some(3))),
        "cmge" => Some((0x0E20_3C00, 0, 0, 3, Some(3))),
        "cmhi" => Some((0x0E20_3400, 1, 0, 3, Some(3))),
        "cmhs" => Some((0x0E20_3C00, 1, 0, 3, Some(3))),
        "smax" => Some((0x0E20_6400, 0, 0, 2, None)),
        "smin" => Some((0x0E20_6C00, 0, 0, 2, None)),
        "umax" => Some((0x0E20_6400, 1, 0, 2, None)),
        "umin" => Some((0x0E20_6C00, 1, 0, 2, None)),
        "sqadd" => Some((0x0E20_0C00, 0, 0, 3, Some(2))),
        "uqadd" => Some((0x0E20_0C00, 1, 0, 3, Some(2))),
        "sqsub" => Some((0x0E20_2C00, 0, 0, 3, Some(2))),
        "uqsub" => Some((0x0E20_2C00, 1, 0, 3, Some(2))),
        "mla" => Some((0x0E20_9400, 0, 0, 2, None)),
        "mls" => Some((0x0E20_9400, 1, 0, 2, None)),
        "sabd" => Some((0x0E20_7400, 0, 0, 2, None)),
        "uabd" => Some((0x0E20_7400, 1, 0, 2, None)),
        "saba" => Some((0x0E20_7C00, 0, 0, 2, None)),
        "uaba" => Some((0x0E20_7C00, 1, 0, 2, None)),
        "addp" => Some((0x0E20_BC00, 0, 0, 3, None)),
        "smaxp" => Some((0x0E20_A400, 0, 0, 2, None)),
        "umaxp" => Some((0x0E20_A400, 1, 0, 2, None)),
        "sminp" => Some((0x0E20_AC00, 0, 0, 2, None)),
        "uminp" => Some((0x0E20_AC00, 1, 0, 2, None)),
        "shadd" => Some((0x0E20_0400, 0, 0, 2, None)),
        "uhadd" => Some((0x0E20_0400, 1, 0, 2, None)),
        "srhadd" => Some((0x0E20_1400, 0, 0, 2, None)),
        "urhadd" => Some((0x0E20_1400, 1, 0, 2, None)),
        "shsub" => Some((0x0E20_2400, 0, 0, 2, None)),
        "uhsub" => Some((0x0E20_2400, 1, 0, 2, None)),
        "sshl" => Some((0x0E20_4400, 0, 0, 3, Some(3))),
        "ushl" => Some((0x0E20_4400, 1, 0, 3, Some(3))),
        "sqshl" => Some((0x0E20_4C00, 0, 0, 3, Some(2))),
        "uqshl" => Some((0x0E20_4C00, 1, 0, 3, Some(2))),
        "sqrshl" => Some((0x0E20_5C00, 0, 0, 3, Some(2))),
        "uqrshl" => Some((0x0E20_5C00, 1, 0, 3, Some(2))),
        "sqdmulh" => Some((0x0E20_B400, 0, 1, 2, None)),
        "sqrdmulh" => Some((0x0E20_B400, 1, 1, 2, None)),
        "srshl" => Some((0x0E20_5400, 0, 0, 3, Some(3))),
        "urshl" => Some((0x0E20_5400, 1, 0, 3, Some(3))),
        _ => None,
    };
    if let Some((op_base, u, _, _, Some(lo))) = three_same
        && let [
            Opnd::VReg { num: rd, is_d },
            Opnd::VReg { num: rn, is_d: b },
            Opnd::VReg { num: rm, is_d: c },
        ] = *ops
        && is_d == b
        && is_d == c
    {
        let size = if is_d { 3u32 } else { 2 };
        if size < lo as u32 {
            return Err(format!("inline asm: `{mnemonic}` has no s-register form"));
        }
        return Ok(op_base
            | 0x5000_0000
            | (u << 29)
            | (size << 22)
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    if let Some((op_base, u, lo, hi, _)) = three_same
        && let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
            Opnd::VecReg {
                num: rm,
                size: s2,
                q: q2,
            },
        ] = *ops
    {
        if size != s1 || size != s2 || q != q1 || q != q2 {
            return Err(String::from(
                "inline asm: vector arithmetic arrangements differ",
            ));
        }
        if size < lo || size > hi {
            return Err(String::from(
                "inline asm: element size invalid for this vector op",
            ));
        }
        if size == 3 && !q {
            return Err(String::from(
                "inline asm: .1d arrangement is reserved (use .2d)",
            ));
        }
        return Ok((if q { 1u32 << 30 } else { 0 })
            | op_base
            | (u << 29)
            | ((size as u32) << 22)
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD logical `<and|bic|orr|orn|eor|bsl|bit|bif> Vd.T, Vn.T, Vm.T`, byte
    // arrangement only; the (U, size) fields select the operation. GP forms
    // (Reg operands) fall through to the catalog.
    if let Some(variant) = match mnemonic {
        "and" => Some(0u32),
        "bic" => Some(0x0040_0000),
        "orr" => Some(0x0080_0000),
        "orn" => Some(0x00C0_0000),
        "eor" => Some(0x2000_0000),
        "bsl" => Some(0x2040_0000),
        "bit" => Some(0x2080_0000),
        "bif" => Some(0x20C0_0000),
        _ => None,
    } && let [
        Opnd::VecReg { num: rd, size, q },
        Opnd::VecReg {
            num: rn,
            size: s1,
            q: q1,
        },
        Opnd::VecReg {
            num: rm,
            size: s2,
            q: q2,
        },
    ] = *ops
    {
        if size != 0 || s1 != 0 || s2 != 0 || q != q1 || q != q2 {
            return Err(String::from(
                "inline asm: vector logical ops are 8b/16b only",
            ));
        }
        return Ok((if q { 1u32 << 30 } else { 0 })
            | 0x0E20_1C00
            | variant
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD register-pair load/store `<ldp|stp> <St1|Dt1|Qt1>, <t2>, [Xn|SP..]`.
    // `opc` selects the register view and the scale (4 << opc); the addressing
    // mode sits at bit 23 (post-index 1, signed offset 2, pre-index 3) and the
    // load bit at 22. Byte-identical to GNU as: `ldp q0, q1, [x2, #16]` is
    // 0xAD408440 and `stp d2, d3, [x2, #-16]!` is 0x6DBF0C42.
    if let ("ldp" | "stp", [t1, t2, mem, rest @ ..]) = (mnemonic, ops)
        && let Some((rt, opc)) = fp_pair_reg(t1)
        && let Some((rt2, opc2)) = fp_pair_reg(t2)
    {
        if opc != opc2 {
            return Err(String::from("inline asm: register-pair widths differ"));
        }
        let (rn, off, mode) = match (mem, rest) {
            (
                Opnd::Mem {
                    base,
                    off,
                    pre: true,
                },
                [],
            ) => (*base, *off, 3u32),
            (
                Opnd::Mem {
                    base,
                    off: 0,
                    pre: false,
                },
                [Opnd::Imm(n)],
            ) => (*base, *n, 1),
            (
                Opnd::Mem {
                    base,
                    off,
                    pre: false,
                },
                [],
            ) => (*base, *off, 2),
            _ => {
                return Err(format!(
                    "inline asm: no A64 encoding for `{mnemonic}` with these operands"
                ));
            }
        };
        let scale = 4i64 << opc;
        if off % scale != 0 || !(-64..=63).contains(&(off / scale)) {
            return Err(format!(
                "inline asm: `{mnemonic}` offset {off} is not a signed 7-bit multiple of {scale}"
            ));
        }
        let imm7 = ((off / scale) as u32) & 0x7F;
        let load = u32::from(mnemonic == "ldp");
        return Ok(0x2C00_0000
            | ((opc as u32) << 30)
            | (mode << 23)
            | (load << 22)
            | (imm7 << 15)
            | ((rt2 as u32) << 10)
            | ((rn as u32) << 5)
            | (rt as u32));
    }
    // SIMD shift-and-insert by immediate. `sri` counts from the right, so the
    // immh:immb field holds `2 * esize - shift` for a shift of 1..=esize;
    // `sli` counts from the left, holding `esize + shift` for 0..=esize-1.
    // Byte-identical to GNU as: `sri v1.4s, v17.4s, #20` is 0x6F2C4621 and
    // `sli v1.4s, v17.4s, #20` is 0x6F345621.
    let insert = match mnemonic {
        "sri" => Some((0x2F00_4400u32, true)),
        "sli" => Some((0x2F00_5400u32, false)),
        _ => None,
    };
    // The scalar form `Dd, Dn, #shift` (bits 30 and 28 set): a 64-bit element.
    if let Some((base, right)) = insert
        && let [
            Opnd::VReg {
                num: rd,
                is_d: true,
            },
            Opnd::VReg {
                num: rn,
                is_d: true,
            },
            Opnd::Imm(shift),
        ] = *ops
    {
        let field = match right {
            true if (1..=64).contains(&shift) => 128 - shift,
            false if (0..64).contains(&shift) => 64 + shift,
            _ => {
                return Err(format!(
                    "inline asm: `{mnemonic}` shift {shift} out of range"
                ));
            }
        };
        return Ok(base | 0x5000_0000 | ((field as u32) << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    if let Some((base, right)) = insert
        && let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
            Opnd::Imm(shift),
        ] = *ops
    {
        if size != s1 || q != q1 {
            return Err(String::from("inline asm: vector shift arrangements differ"));
        }
        if size == 3 && !q {
            return Err(String::from(
                "inline asm: .1d arrangement is reserved (use .2d)",
            ));
        }
        let esize = 8i64 << size;
        let range = if right { 1..=esize } else { 0..=esize - 1 };
        if !range.contains(&shift) {
            return Err(format!(
                "inline asm: `{mnemonic}` shift {shift} out of range for this arrangement"
            ));
        }
        let field = if right {
            2 * esize - shift
        } else {
            esize + shift
        } as u32;
        return Ok((if q { 1u32 << 30 } else { 0 })
            | base
            | (field << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SHA1 / SHA512 schedule and hash updates: the arrangement is fixed by the
    // instruction, so only the register fields vary. `sha512h` / `sha512h2`
    // take their two sources as q registers. Byte-identical to GNU as:
    // `sha1su0 v0.4s, v1.4s, v2.4s` is 0x5E023020 and `sha512h q3, q6, v7.2d`
    // is 0xCE6780C3.
    // The SHA1 hash update `sha1h Sd, Sn`. Byte-identical to GNU as: `sha1h
    // s14, s12` is 0x5E28098E.
    if mnemonic == "sha1h"
        && let [
            Opnd::VReg {
                num: rd,
                is_d: false,
            },
            Opnd::VReg {
                num: rn,
                is_d: false,
            },
        ] = *ops
    {
        return Ok(0x5E28_0800 | ((rn as u32) << 5) | (rd as u32));
    }
    if let Some((base, esize)) = match mnemonic {
        "sha1su0" => Some((0x5E00_3000u32, 2u8)),
        "sha1su1" => Some((0x5E28_1800, 2)),
        "sha512su0" => Some((0xCEC0_8000, 3)),
        "sha512su1" => Some((0xCE60_8800, 3)),
        "sha512h" => Some((0xCE60_8000, 3)),
        "sha512h2" => Some((0xCE60_8400, 3)),
        _ => None,
    } {
        let vec_of = |o: &Opnd| match *o {
            Opnd::VecReg { num, size, q } if size == esize && q => Some(num),
            _ => None,
        };
        let fields = match *ops {
            [ref d, ref n] => vec_of(d).zip(vec_of(n)).map(|(d, n)| (d, n, 0)),
            [Opnd::QReg(d), Opnd::QReg(n), ref m] => vec_of(m).map(|m| (d, n, m)),
            [ref d, ref n, ref m] => vec_of(d)
                .zip(vec_of(n))
                .zip(vec_of(m))
                .map(|((d, n), m)| (d, n, m)),
            _ => None,
        };
        let (rd, rn, rm) = fields.ok_or_else(|| {
            format!("inline asm: no A64 encoding for `{mnemonic}` with these operands")
        })?;
        return Ok(base | ((rm as u32) << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // SIMD permute `<zip1|zip2|uzp1|uzp2|trn1|trn2> Vd.T, Vn.T, Vm.T`, one
    // arrangement. size at bit 22, Q at 30; each op's base word carries its
    // opcode. The .1d arrangement (size 3 without Q) is reserved.
    if let Some(base) = match mnemonic {
        "uzp1" => Some(0x0E00_1800u32),
        "trn1" => Some(0x0E00_2800),
        "zip1" => Some(0x0E00_3800),
        "uzp2" => Some(0x0E00_5800),
        "trn2" => Some(0x0E00_6800),
        "zip2" => Some(0x0E00_7800),
        _ => None,
    } && let [
        Opnd::VecReg { num: rd, size, q },
        Opnd::VecReg {
            num: rn,
            size: s1,
            q: q1,
        },
        Opnd::VecReg {
            num: rm,
            size: s2,
            q: q2,
        },
    ] = *ops
    {
        if size != s1 || size != s2 || q != q1 || q != q2 {
            return Err(String::from(
                "inline asm: vector permute arrangements differ",
            ));
        }
        if size == 3 && !q {
            return Err(String::from(
                "inline asm: vector permute .1d is reserved (use .2d)",
            ));
        }
        return Ok(base
            | (if q { 1u32 << 30 } else { 0 })
            | ((size as u32) << 22)
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD extract `ext Vd.16b, Vn.16b, Vm.16b, #imm`: a byte-granular window
    // starting at byte `imm` of the concatenation Vm:Vn. Byte arrangement only;
    // the imm4 index is 0..15 (Q=1) or 0..7 (Q=0).
    if mnemonic == "ext"
        && let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
            Opnd::VecReg {
                num: rm,
                size: s2,
                q: q2,
            },
            Opnd::Imm(index),
        ] = *ops
    {
        if size != 0 || s1 != 0 || s2 != 0 || q != q1 || q != q2 {
            return Err(String::from("inline asm: ext operands must be 8b/16b"));
        }
        let lanes = if q { 16 } else { 8 };
        if index < 0 || index >= lanes {
            return Err(String::from("inline asm: ext index out of range"));
        }
        return Ok(0x2E00_0000
            | (if q { 1u32 << 30 } else { 0 })
            | ((rm as u32) << 16)
            | ((index as u32) << 11)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD FP three-same `Vd.T, Vn.T, Vm.T` (T = 2s/4s/2d): fadd/fsub/fmul/fdiv,
    // fmax/fmin, the compares fcmeq/fcmgt/fcmge, the multiply-accumulates fmla/
    // fmls, absolute difference fabd, and pairwise faddp. The sz bit (22) selects
    // double; each op's base word carries its opcode plus the U and sub/min
    // flags. Scalar f-arith (VReg operands) is handled elsewhere; VReg here
    // falls through.
    if let Some(base) = match mnemonic {
        "fadd" => Some(0x0E20_D400u32),
        "fsub" => Some(0x0EA0_D400),
        "fmul" => Some(0x2E20_DC00),
        "fdiv" => Some(0x2E20_FC00),
        "fmax" => Some(0x0E20_F400),
        "fmin" => Some(0x0EA0_F400),
        "fcmeq" => Some(0x0E20_E400),
        "fcmgt" => Some(0x2EA0_E400),
        "fcmge" => Some(0x2E20_E400),
        "fmla" => Some(0x0E20_CC00),
        "fmls" => Some(0x0EA0_CC00),
        "fabd" => Some(0x2EA0_D400),
        "faddp" => Some(0x2E20_D400),
        "frecps" => Some(0x0E20_FC00),
        "frsqrts" => Some(0x0EA0_FC00),
        "fmaxnm" => Some(0x0E20_C400),
        "fminnm" => Some(0x0EA0_C400),
        "fmaxp" => Some(0x2E20_F400),
        "fminp" => Some(0x2EA0_F400),
        "fmaxnmp" => Some(0x2E20_C400),
        "fminnmp" => Some(0x2EA0_C400),
        "fmulx" => Some(0x0E20_DC00),
        "facge" => Some(0x2E20_EC00),
        "facgt" => Some(0x2EA0_EC00),
        _ => None,
    } && let [
        Opnd::VecReg { num: rd, size, q },
        Opnd::VecReg {
            num: rn,
            size: s1,
            q: q1,
        },
        Opnd::VecReg {
            num: rm,
            size: s2,
            q: q2,
        },
    ] = *ops
    {
        if size != s1 || size != s2 || q != q1 || q != q2 {
            return Err(String::from("inline asm: FP vector arrangements differ"));
        }
        if size < 2 {
            return Err(String::from("inline asm: FP vector ops are 2s/4s/2d only"));
        }
        let sz = if size == 3 { 0x40_0000u32 } else { 0 };
        return Ok(base
            | (if q { 1u32 << 30 } else { 0 })
            | sz
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // The Newton-Raphson steps, fmulx and fabd also have a scalar form over
    // the s or d view (bits 30 and 28 set, sz at 22).
    if let Some(base) = match mnemonic {
        "frecps" => Some(0x5E20_FC00u32),
        "frsqrts" => Some(0x5EA0_FC00),
        "fmulx" => Some(0x5E20_DC00),
        "fabd" => Some(0x7EA0_D400),
        "facge" => Some(0x7E20_EC00),
        "facgt" => Some(0x7EA0_EC00),
        _ => None,
    } && let [
        Opnd::VReg { num: rd, is_d },
        Opnd::VReg { num: rn, is_d: b },
        Opnd::VReg { num: rm, is_d: c },
    ] = *ops
        && is_d == b
        && is_d == c
    {
        return Ok(base
            | if is_d { 0x40_0000 } else { 0 }
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD shift by immediate `<op> Vd.T, Vn.T, #shift`: the left shifts shl and
    // [us]qshl, the right shifts [us]shr, the accumulating [us]sra, the
    // rounding [us]rshr and [us]rsra. The immh:immb field (bits 22..16) encodes
    // both element size and amount: left shifts use esize+shift, right shifts
    // use 2*esize-shift. U at bit 29 selects the unsigned op; the .1d
    // arrangement is reserved (only .2d exists for vectors).
    let shift_imm = match mnemonic {
        "shl" => Some((0x0F00_5400u32, 0u32, true)),
        "sqshl" => Some((0x0F00_7400, 0, true)),
        "uqshl" => Some((0x0F00_7400, 1, true)),
        "sqshlu" => Some((0x0F00_6400, 1, true)),
        "sshr" => Some((0x0F00_0400, 0, false)),
        "ushr" => Some((0x0F00_0400, 1, false)),
        "ssra" => Some((0x0F00_1400, 0, false)),
        "usra" => Some((0x0F00_1400, 1, false)),
        "srshr" => Some((0x0F00_2400, 0, false)),
        "urshr" => Some((0x0F00_2400, 1, false)),
        "srsra" => Some((0x0F00_3400, 0, false)),
        "ursra" => Some((0x0F00_3400, 1, false)),
        _ => None,
    };
    // The scalar form `Dd, Dn, #shift` (bits 30 and 28 set) exists for the
    // 64-bit element only.
    if let Some((base, u, left)) = shift_imm
        && let [
            Opnd::VReg {
                num: rd,
                is_d: true,
            },
            Opnd::VReg {
                num: rn,
                is_d: true,
            },
            Opnd::Imm(shift),
        ] = *ops
    {
        let immhb = match left {
            true if (0..64).contains(&shift) => 64 + shift,
            false if (1..=64).contains(&shift) => 128 - shift,
            _ => {
                return Err(String::from("inline asm: scalar shift amount out of range"));
            }
        };
        return Ok(base
            | 0x5000_0000
            | (u << 29)
            | ((immhb as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    if let Some((base, u, left)) = shift_imm
        && let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
            Opnd::Imm(shift),
        ] = *ops
    {
        if size != s1 || q != q1 {
            return Err(String::from("inline asm: vector shift arrangements differ"));
        }
        if size > 3 || (size == 3 && !q) {
            return Err(String::from(
                "inline asm: vector shift .1d is reserved (use .2d)",
            ));
        }
        let esize = 8i64 << size;
        let immhb = if left {
            if shift < 0 || shift >= esize {
                return Err(String::from(
                    "inline asm: vector left-shift amount out of range",
                ));
            }
            esize + shift
        } else {
            if shift < 1 || shift > esize {
                return Err(String::from(
                    "inline asm: vector right-shift amount out of range",
                ));
            }
            2 * esize - shift
        };
        return Ok(base
            | (u << 29)
            | (if q { 1u32 << 30 } else { 0 })
            | ((immhb as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD narrowing shift right by immediate `<shrn|rshrn> Vd.<Tb>, Vn.<Ta>,
    // #shift`: shift each wide element right and write the low half of the
    // result. immh:immb is 2*esize-shift over the DESTINATION element size, the
    // source being one size wider; opcode (15..11) is 10000, or 10001 for the
    // rounding form, 1001x for the saturating sqshrn/uqshrn (U at 29), and
    // sqshrun/sqrshrun are the 1000x opcodes with U set. The `2` mnemonic writes the top half of a 128-bit
    // destination (Q at 30).
    if let Some((nmnem, upper)) = strip_widen2(mnemonic)
        && let Some((opcode, u)) = match nmnem {
            "shrn" => Some((0b10000u32, 0u32)),
            "rshrn" => Some((0b10001, 0)),
            "sqshrun" => Some((0b10000, 1)),
            "sqrshrun" => Some((0b10001, 1)),
            "sqshrn" => Some((0b10010, 0)),
            "sqrshrn" => Some((0b10011, 0)),
            "uqshrn" => Some((0b10010, 1)),
            "uqrshrn" => Some((0b10011, 1)),
            _ => None,
        }
        && let [
            Opnd::VecReg {
                num: rd,
                size: ds,
                q: dq,
            },
            Opnd::VecReg {
                num: rn,
                size: ss,
                q: sq,
            },
            Opnd::Imm(shift),
        ] = *ops
    {
        if ss != ds + 1 || ds > 2 || !sq {
            return Err(String::from(
                "inline asm: narrowing shift source must be one element size wider and 128-bit",
            ));
        }
        if dq != upper {
            return Err(String::from(
                "inline asm: the `2` form writes a 128-bit destination; the base form writes 64-bit",
            ));
        }
        let esize = 8i64 << ds;
        if shift < 1 || shift > esize {
            return Err(String::from(
                "inline asm: narrowing shift amount out of range",
            ));
        }
        return Ok(0x0F00_0000
            | (u << 29)
            | (opcode << 11)
            | (1u32 << 10)
            | (if upper { 1u32 << 30 } else { 0 })
            | (((2 * esize - shift) as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD shift left long `<sshll|ushll>{2} Vd.<Ta>, Vn.<Tb>, #shift` and its
    // `<sxtl|uxtl>{2} Vd.<Ta>, Vn.<Tb>` alias (shift 0): immh:immb is
    // esize+shift over the source element size, the destination one size
    // wider and 128-bit; the `2` form reads the source's upper half.
    if let Some((wmnem, upper)) = strip_widen2(mnemonic)
        && let Some((u, alias)) = match wmnem {
            "sshll" => Some((0u32, false)),
            "ushll" => Some((1, false)),
            "sxtl" => Some((0, true)),
            "uxtl" => Some((1, true)),
            _ => None,
        }
        && let Some((rd, ds, dq, rn, ss, sq, shift)) = match *ops {
            [
                Opnd::VecReg { num, size, q },
                Opnd::VecReg {
                    num: n,
                    size: s,
                    q: sq,
                },
                Opnd::Imm(shift),
            ] if !alias => Some((num, size, q, n, s, sq, shift)),
            [
                Opnd::VecReg { num, size, q },
                Opnd::VecReg {
                    num: n,
                    size: s,
                    q: sq,
                },
            ] if alias => Some((num, size, q, n, s, sq, 0)),
            _ => None,
        }
    {
        if ds != ss + 1 || ss > 2 || !dq {
            return Err(String::from(
                "inline asm: widening shift destination must be one element size wider and 128-bit",
            ));
        }
        if sq != upper {
            return Err(String::from(
                "inline asm: the `2` form reads a 128-bit source; the base form a 64-bit one",
            ));
        }
        let esize = 8i64 << ss;
        if !(0..esize).contains(&shift) {
            return Err(String::from(
                "inline asm: widening shift amount out of range",
            ));
        }
        return Ok(0x0F00_A400
            | (u << 29)
            | (if upper { 1u32 << 30 } else { 0 })
            | (((esize + shift) as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD shift left long by the element width `shll{2} Vd.<Ta>, Vn.<Tb>,
    // #esize`: size (bit 22) is the source element, the destination one size
    // wider and 128-bit; the `2` form reads the source's upper half.
    if let Some(("shll", upper)) = strip_widen2(mnemonic)
        && let [
            Opnd::VecReg {
                num: rd,
                size: ds,
                q: dq,
            },
            Opnd::VecReg {
                num: rn,
                size: ss,
                q: sq,
            },
            Opnd::Imm(shift),
        ] = *ops
    {
        if ds != ss + 1 || ss > 2 || !dq || sq != upper || shift != 8 << ss {
            return Err(String::from("inline asm: bad `shll` operands"));
        }
        return Ok(0x2E21_3800
            | (if upper { 1u32 << 30 } else { 0 })
            | (u32::from(ss) << 22)
            | (u32::from(rn) << 5)
            | u32::from(rd));
    }
    // SIMD modified immediate `<movi|mvni|orr|bic> Vd.T, #imm{, lsl #s}`. The
    // 8-bit value splits abc:defgh across bits 18..16 and 9..5; cmode selects
    // the element size and shift, op (bit 29) the inverting variant (mvni,
    // bic). movi/mvni byte and .2d use cmode 1110 (the .2d form, op=1,
    // replicates each immediate bit to a byte); half/word use the shifted-
    // immediate cmodes. mvni is not defined for byte or .2d. The logical
    // immediates orr/bic take the odd cmodes and only the half/word
    // arrangements.
    // `<movi|mvni> Vd.<2s|4s>, #imm8, msl #<8|16>`: the shift that fills the
    // vacated low bits with ones, cmode 110x.
    if let "movi" | "mvni" = mnemonic
        && let [
            Opnd::VecReg {
                num: rd,
                size: 2,
                q,
            },
            Opnd::Imm(imm @ 0..=0xFF),
            Opnd::Msl(shift @ (8 | 16)),
        ] = *ops
    {
        let fixed = 0x0F00_C400u32 | if q { 1 << 30 } else { 0 };
        let op = if mnemonic == "mvni" { 1u32 << 29 } else { 0 };
        let (v, by16) = (imm as u32, u32::from(shift == 16) << 12);
        return Ok(fixed | op | by16 | ((v >> 5) << 16) | ((v & 0x1F) << 5) | (rd as u32));
    }
    if let "movi" | "mvni" | "orr" | "bic" = mnemonic
        && let Some((rd, size, q, imm, shift)) = match *ops {
            [Opnd::VecReg { num, size, q }, Opnd::Imm(v)] => Some((num, size, q, v, 0i64)),
            [Opnd::VecReg { num, size, q }, Opnd::Imm(v), Opnd::Lsl(s)] => {
                Some((num, size, q, v, s as i64))
            }
            _ => None,
        }
    {
        let logical = matches!(mnemonic, "orr" | "bic");
        let is_mvni = mnemonic == "mvni";
        let qbit = if q { 1u32 << 30 } else { 0 };
        let opbit = if is_mvni || mnemonic == "bic" {
            1u32 << 29
        } else {
            0
        };
        if size == 3 && !logical {
            if is_mvni || shift != 0 {
                return Err(String::from(
                    "inline asm: movi .2d takes no shift; mvni .2d is not defined",
                ));
            }
            // Each of the 8 immediate bits fills a byte of the 64-bit element.
            let mut bits = 0u32;
            for (i, b) in (imm as u64).to_le_bytes().iter().enumerate() {
                match b {
                    0x00 => {}
                    0xFF => bits |= 1 << i,
                    _ => {
                        return Err(String::from(
                            "inline asm: movi .2d immediate bytes must be 0x00 or 0xFF",
                        ));
                    }
                }
            }
            return Ok(0x2F00_E400
                | qbit
                | ((bits >> 5) << 16)
                | ((bits & 0x1F) << 5)
                | (rd as u32));
        }
        if !(0..=0xFF).contains(&imm) {
            return Err(String::from(
                "inline asm: SIMD modified immediate must be 0..255",
            ));
        }
        let cmode = match (logical, size, shift) {
            (false, 0, 0) => 0b1110u32,
            (false, 1, 0) => 0b1000,
            (false, 1, 8) => 0b1010,
            (false, 2, 0) => 0b0000,
            (false, 2, 8) => 0b0010,
            (false, 2, 16) => 0b0100,
            (false, 2, 24) => 0b0110,
            (true, 1, 0 | 8) => 0b1001 | (((shift as u32) / 8) << 1),
            (true, 2, 0 | 8 | 16 | 24) => 0b0001 | (((shift as u32) / 8) << 1),
            _ => {
                return Err(String::from(
                    "inline asm: invalid shift or arrangement for this SIMD immediate",
                ));
            }
        };
        if is_mvni && size == 0 {
            return Err(String::from(
                "inline asm: mvni is not defined for a byte arrangement",
            ));
        }
        let v = imm as u32;
        return Ok(0x0F00_0400
            | qbit
            | opbit
            | ((v >> 5) << 16)
            | (cmode << 12)
            | ((v & 0x1F) << 5)
            | (rd as u32));
    }
    // The vector FP roundings `frint<n|p|m|z|a|x|i|32z|32x|64z|64x> Vd.T, Vn.T`
    // on 2s/4s/2d: sz at bit 22, the opcode's bit 23 in the base word.
    if let Some(base) = match mnemonic {
        "frintn" => Some(0x0E21_8800u32),
        "frintm" => Some(0x0E21_9800),
        "frintp" => Some(0x0EA1_8800),
        "frintz" => Some(0x0EA1_9800),
        "frinta" => Some(0x2E21_8800),
        "frintx" => Some(0x2E21_9800),
        "frinti" => Some(0x2EA1_9800),
        "frint32z" => Some(0x0E21_E800),
        "frint32x" => Some(0x2E21_E800),
        "frint64z" => Some(0x0E21_F800),
        "frint64x" => Some(0x2E21_F800),
        _ => None,
    } && let [
        Opnd::VecReg { num: rd, size, q },
        Opnd::VecReg {
            num: rn,
            size: s1,
            q: q1,
        },
    ] = *ops
    {
        if size != s1 || q != q1 || size < 2 || (size == 3 && !q) {
            return Err(format!("inline asm: bad `{mnemonic}` arrangement"));
        }
        return Ok(base
            | (if q { 1u32 << 30 } else { 0 })
            | (if size == 3 { 1u32 << 22 } else { 0 })
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD two-register misc (one source): the sign ops abs/neg and their
    // saturating sqabs/sqneg, bitwise not/mvn, popcount cnt, the leading-bit
    // counts cls/clz, the reverses rev16/rev32/rev64, the FP unary
    // fabs/fneg/fsqrt and the estimates frecpe/frsqrte/urecpe/ursqrte. Each base word bakes U
    // and the opcode; `lo..=hi` bounds the element size (byte-only for
    // not/cnt/rev16, up to word for rev64 and cls/clz, all sizes for the sign
    // ops, 2s/4s/2d for the FP ops, whose sz lands at bit 22). GP neg/mvn/cls/
    // clz and scalar fabs/fneg/fsqrt (Reg/VReg operands) fall through.
    let misc = match mnemonic {
        "rev64" => Some((0x0E20_0800u32, 0u8, 2u8, None)),
        "rev32" => Some((0x2E20_0800, 0, 1, None)),
        "rev16" => Some((0x0E20_1800, 0, 0, None)),
        "cnt" => Some((0x0E20_5800, 0, 0, None)),
        "not" | "mvn" => Some((0x2E20_5800, 0, 0, None)),
        "cls" => Some((0x0E20_4800, 0, 2, None)),
        "clz" => Some((0x2E20_4800, 0, 2, None)),
        "abs" => Some((0x0E20_B800, 0, 3, Some(3u8))),
        "neg" => Some((0x2E20_B800, 0, 3, Some(3))),
        "sqabs" => Some((0x0E20_7800, 0, 3, Some(3))),
        "sqneg" => Some((0x2E20_7800, 0, 3, Some(3))),
        "fabs" => Some((0x0E20_F800, 2, 3, None)),
        "fneg" => Some((0x2E20_F800, 2, 3, None)),
        "fsqrt" => Some((0x2E21_F800, 2, 3, None)),
        "frecpe" => Some((0x0E21_D800, 2, 3, Some(2))),
        "frsqrte" => Some((0x2E21_D800, 2, 3, Some(2))),
        "suqadd" => Some((0x0E20_3800, 0, 3, Some(0))),
        "usqadd" => Some((0x2E20_3800, 0, 3, Some(0))),
        "urecpe" => Some((0x0E21_C800, 2, 2, None)),
        "ursqrte" => Some((0x2E21_C800, 2, 2, None)),
        _ => None,
    };
    // The scalar form `Rd, Rn` over the s or d view (bits 30 and 28 set), from
    // the element size `scalar` up, where the instruction has one.
    if let Some((base, _, _, Some(lo))) = misc
        && let [
            Opnd::VReg { num: rd, is_d },
            Opnd::VReg { num: rn, is_d: b },
        ] = *ops
        && is_d == b
    {
        let size = if is_d { 3u32 } else { 2 };
        if size < lo as u32 {
            return Err(format!("inline asm: `{mnemonic}` has no s-register form"));
        }
        return Ok(base | 0x5000_0000 | (size << 22) | ((rn as u32) << 5) | (rd as u32));
    }
    if let Some((base, lo, hi, _)) = misc
        && let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
        ] = *ops
    {
        if size != s1 || q != q1 {
            return Err(String::from(
                "inline asm: vector 1-source arrangements differ",
            ));
        }
        if size < lo || size > hi {
            return Err(String::from(
                "inline asm: element size invalid for this vector op",
            ));
        }
        if size == 3 && !q {
            return Err(String::from(
                "inline asm: .1d arrangement is reserved (use .2d)",
            ));
        }
        return Ok(base
            | (if q { 1u32 << 30 } else { 0 })
            | ((size as u32) << 22)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD across-lane reduction `<addv|smaxv|sminv|umaxv|uminv> Vd, Vn.T`
    // reduces a vector to a scalar at the source element size; the long
    // reductions saddlv/uaddlv widen the scalar one size. size (bit 22) is the
    // source element (8b/16b/4h/8h/4s only), U at 29 selects unsigned, and the
    // destination is a scalar-SIMD register whose width must match (b/h are
    // VScalar, s/d are VReg).
    if let Some((base, u, widen)) = match mnemonic {
        "addv" => Some((0x0E31_B800u32, 0u32, false)),
        "smaxv" => Some((0x0E30_A800, 0, false)),
        "sminv" => Some((0x0E31_A800, 0, false)),
        "umaxv" => Some((0x0E30_A800, 1, false)),
        "uminv" => Some((0x0E31_A800, 1, false)),
        "saddlv" => Some((0x0E30_3800, 0, true)),
        "uaddlv" => Some((0x0E30_3800, 1, true)),
        _ => None,
    } && let [
        dst,
        Opnd::VecReg {
            num: rn,
            size: ss,
            q,
        },
    ] = ops
    {
        let (rd, dsize) = match dst {
            Opnd::VScalar { num, size } => (*num, *size),
            Opnd::VReg { num, is_d } => (*num, if *is_d { 3u8 } else { 2 }),
            _ => {
                return Err(String::from(
                    "inline asm: reduction destination must be a scalar-SIMD register (b/h/s/d)",
                ));
            }
        };
        if *ss > 2 {
            return Err(String::from(
                "inline asm: reduction source must be 8b/16b/4h/8h/4s",
            ));
        }
        if dsize != ss + if widen { 1 } else { 0 } {
            return Err(String::from(
                "inline asm: reduction destination width must match the source element",
            ));
        }
        return Ok(base
            | (u << 29)
            | (if *q { 1u32 << 30 } else { 0 })
            | ((*ss as u32) << 22)
            | ((*rn as u32) << 5)
            | (rd as u32));
    }
    // The pairwise sum of a 2-lane doubleword vector into a scalar, `addp Dd,
    // Vn.2d`.
    if mnemonic == "addp"
        && let [
            Opnd::VReg {
                num: rd,
                is_d: true,
            },
            Opnd::VecReg {
                num: rn,
                size: 3,
                q: true,
            },
        ] = *ops
    {
        return Ok(0x5EF1_B800 | ((rn as u32) << 5) | (rd as u32));
    }
    // SIMD FP across-lane reduction `<fmaxv|fminv|fmaxnmv|fminnmv> Sd, Vn.4s`.
    if let Some(base) = match mnemonic {
        "fmaxv" => Some(0x6E30_F800u32),
        "fminv" => Some(0x6EB0_F800),
        "fmaxnmv" => Some(0x6E30_C800),
        "fminnmv" => Some(0x6EB0_C800),
        _ => None,
    } && let [
        Opnd::VReg {
            num: rd,
            is_d: false,
        },
        Opnd::VecReg {
            num: rn,
            size: 2,
            q: true,
        },
    ] = *ops
    {
        return Ok(base | (u32::from(rn) << 5) | u32::from(rd));
    }
    // SIMD long pairwise add `<saddlp|uaddlp> Vd.<Ta>, Vn.<Tb>`: each pair of
    // adjacent elements summed into one of twice the width, so the
    // destination has half the lanes in the same register size (.1d from .2s
    // included); sadalp/uadalp add them into the destination. size (bit 22)
    // is the source width, U at 29 the unsigned op.
    if let Some((u, base)) = match mnemonic {
        "saddlp" => Some((0u32, 0x0E20_2800u32)),
        "uaddlp" => Some((1, 0x0E20_2800)),
        "sadalp" => Some((0, 0x0E20_6800)),
        "uadalp" => Some((1, 0x0E20_6800)),
        _ => None,
    } && let [
        Opnd::VecReg {
            num: rd,
            size: ds,
            q: dq,
        },
        Opnd::VecReg {
            num: rn,
            size: ss,
            q: sq,
        },
    ] = *ops
    {
        if ss > 2 || ds != ss + 1 || dq != sq {
            return Err(String::from(
                "inline asm: long pairwise destination must be one element size wider",
            ));
        }
        return Ok(base
            | (u << 29)
            | (if sq { 1u32 << 30 } else { 0 })
            | ((ss as u32) << 22)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // Crypto two-register, fixed arrangement `<op> Vd.T, Vn.T`: the AES round
    // steps aese/aesd/aesmc/aesimc (.16b) and the SHA update steps sha256su0/
    // sha1su1 (.4s). The whole encoding but Rn/Rd is fixed per op.
    if let Some((base, req)) = match mnemonic {
        "aese" => Some((0x4E28_4800u32, 0u8)),
        "aesd" => Some((0x4E28_5800, 0)),
        "aesmc" => Some((0x4E28_6800, 0)),
        "aesimc" => Some((0x4E28_7800, 0)),
        "sha256su0" => Some((0x5E28_2800, 2)),
        "sha1su1" => Some((0x5E28_1800, 2)),
        _ => None,
    } && let [
        Opnd::VecReg { num: rd, size, q },
        Opnd::VecReg {
            num: rn,
            size: s1,
            q: q1,
        },
    ] = *ops
    {
        if size != req || s1 != req || !q || !q1 {
            return Err(String::from(
                "inline asm: crypto operands need the op's fixed arrangement (.16b for AES, .4s for SHA)",
            ));
        }
        return Ok(base | ((rn as u32) << 5) | (rd as u32));
    }
    // SHA256 hash update `<sha256h|sha256h2> Qd, Qn, Vm.4s`: the accumulator is a
    // 128-bit Q register, the schedule a word vector.
    if let Some(base) = match mnemonic {
        "sha256h" => Some(0x5E00_4000u32),
        "sha256h2" => Some(0x5E00_5000),
        _ => None,
    } && let [
        Opnd::QReg(rd),
        Opnd::QReg(rn),
        Opnd::VecReg {
            num: rm,
            size: 2,
            q: true,
        },
    ] = *ops
    {
        return Ok(base | ((rm as u32) << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // SHA1 hash update `<sha1c|sha1p|sha1m> Qd, Sn, Vm.4s`: the state is a
    // 128-bit Q register, the round value a single-word scalar. The base word
    // selects the round function.
    if let Some(base) = match mnemonic {
        "sha1c" => Some(0x5E00_0000u32),
        "sha1p" => Some(0x5E00_1000),
        "sha1m" => Some(0x5E00_2000),
        _ => None,
    } && let [
        Opnd::QReg(rd),
        Opnd::VReg {
            num: rn,
            is_d: false,
        },
        Opnd::VecReg {
            num: rm,
            size: 2,
            q: true,
        },
    ] = *ops
    {
        return Ok(base | ((rm as u32) << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // SHA256 schedule update `sha256su1 Vd.4s, Vn.4s, Vm.4s`.
    if mnemonic == "sha256su1"
        && let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
            Opnd::VecReg {
                num: rm,
                size: s2,
                q: q2,
            },
        ] = *ops
    {
        if size != 2 || s1 != 2 || s2 != 2 || !q || !q1 || !q2 {
            return Err(String::from("inline asm: sha256su1 operands must be .4s"));
        }
        return Ok(0x5E00_6000 | ((rm as u32) << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // SIMD widening three-register (long) `Vd.<2T>, Vn.<T>, Vm.<T>`: the sum,
    // difference, product, or multiply-accumulate of two narrow vectors into a
    // vector whose element is twice as wide. size (bit 22) is the SOURCE width;
    // the `2` mnemonic reads the top half of 128-bit sources (Q at 30). U at 29
    // selects the unsigned op.
    if let Some((wmnem, upper)) = strip_widen2(mnemonic)
        && let Some((base, u)) = match wmnem {
            "saddl" => Some((0x0E20_0000u32, 0u32)),
            "uaddl" => Some((0x0E20_0000, 1)),
            "ssubl" => Some((0x0E20_2000, 0)),
            "usubl" => Some((0x0E20_2000, 1)),
            "smull" => Some((0x0E20_C000, 0)),
            "umull" => Some((0x0E20_C000, 1)),
            "smlal" => Some((0x0E20_8000, 0)),
            "umlal" => Some((0x0E20_8000, 1)),
            "smlsl" => Some((0x0E20_A000, 0)),
            "umlsl" => Some((0x0E20_A000, 1)),
            "sabal" => Some((0x0E20_5000, 0)),
            "uabal" => Some((0x0E20_5000, 1)),
            "sabdl" => Some((0x0E20_7000, 0)),
            "uabdl" => Some((0x0E20_7000, 1)),
            "sqdmull" => Some((0x0E20_D000, 0)),
            "sqdmlal" => Some((0x0E20_9000, 0)),
            "sqdmlsl" => Some((0x0E20_B000, 0)),
            _ => None,
        }
        && let [
            Opnd::VecReg {
                num: rd,
                size: ds,
                q: dq,
            },
            Opnd::VecReg {
                num: rn,
                size: ss,
                q: sq,
            },
            Opnd::VecReg {
                num: rm,
                size: ms,
                q: mq,
            },
        ] = *ops
    {
        if ss != ms || sq != mq {
            return Err(String::from(
                "inline asm: widening source arrangements differ",
            ));
        }
        if !dq || ds != ss + 1 || ss > 2 {
            return Err(String::from(
                "inline asm: widening destination must be one element size wider (8h/4s/2d)",
            ));
        }
        if sq != upper {
            return Err(String::from(
                "inline asm: the `2` form reads 128-bit sources; the base form reads 64-bit",
            ));
        }
        return Ok(base
            | (u << 29)
            | (if upper { 1u32 << 30 } else { 0 })
            | ((ss as u32) << 22)
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD wide add and subtract `<saddw|uaddw|ssubw|usubw>{2} Vd.<2T>,
    // Vn.<2T>, Vm.<T>`: a wide vector and the widened elements of a narrow one.
    // size (bit 22) is the narrow width; the `2` form reads the upper half of a
    // 128-bit Vm (Q at 30).
    if let Some((wmnem, upper)) = strip_widen2(mnemonic)
        && let Some((base, u)) = match wmnem {
            "saddw" => Some((0x0E20_1000u32, 0u32)),
            "uaddw" => Some((0x0E20_1000, 1)),
            "ssubw" => Some((0x0E20_3000, 0)),
            "usubw" => Some((0x0E20_3000, 1)),
            _ => None,
        }
        && let [
            Opnd::VecReg {
                num: rd,
                size: ds,
                q: dq,
            },
            Opnd::VecReg {
                num: rn,
                size: ns,
                q: nq,
            },
            Opnd::VecReg {
                num: rm,
                size: ms,
                q: mq,
            },
        ] = *ops
    {
        if !dq || !nq || ds != ns || ms > 2 || ds != ms + 1 || mq != upper {
            return Err(String::from(
                "inline asm: wide operands must be 8h/4s/2d over 8b/4h/2s (16b/8h/4s for `2`)",
            ));
        }
        return Ok(base
            | (u << 29)
            | (if upper { 1u32 << 30 } else { 0 })
            | ((ms as u32) << 22)
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD widening multiply by element `Vd.<2T>, Vn.<T>, Vm.Ts[i]`: the same
    // widening products against one broadcast element of Vm. size (23..22) is
    // the source width and Q (30) the `2` form, as in the vector arm; opcode
    // (15..12) and U (29) name the operation. The element index is split across
    // H (11), L (21) and M (20): H:L:M for a halfword element, whose Vm is
    // bounded to v0..v15, and H:L for a word element, whose M carries Vm's high
    // bit.
    if let Some((wmnem, upper)) = strip_widen2(mnemonic)
        && let Some((opcode, u)) = match wmnem {
            "smull" => Some((0b1010u32, 0u32)),
            "umull" => Some((0b1010, 1)),
            "smlal" => Some((0b0010, 0)),
            "umlal" => Some((0b0010, 1)),
            "smlsl" => Some((0b0110, 0)),
            "umlsl" => Some((0b0110, 1)),
            "sqdmull" => Some((0b1011, 0)),
            "sqdmlal" => Some((0b0011, 0)),
            "sqdmlsl" => Some((0b0111, 0)),
            _ => None,
        }
        && let [
            Opnd::VecReg {
                num: rd,
                size: ds,
                q: dq,
            },
            Opnd::VecReg {
                num: rn,
                size: ss,
                q: sq,
            },
            Opnd::VecElem {
                num: rm,
                size: ms,
                index,
            },
        ] = *ops
    {
        if ss != ms {
            return Err(String::from(
                "inline asm: widening by-element source and element sizes differ",
            ));
        }
        if !dq || ds != ss + 1 || !(1..=2).contains(&ss) {
            return Err(String::from(
                "inline asm: widening by-element destination must be .4s (halfword sources) \
                 or .2d (word sources)",
            ));
        }
        if sq != upper {
            return Err(String::from(
                "inline asm: the `2` form reads 128-bit sources; the base form reads 64-bit",
            ));
        }
        if index >= (16u8 >> ss) {
            return Err(String::from("inline asm: lane index out of range"));
        }
        if ss == 1 && rm > 15 {
            return Err(String::from(
                "inline asm: a halfword element selects Vm from v0..v15",
            ));
        }
        let (l, h, mbit) = if ss == 1 {
            (
                ((index >> 1) & 1) as u32,
                ((index >> 2) & 1) as u32,
                (index & 1) as u32,
            )
        } else {
            (
                (index & 1) as u32,
                ((index >> 1) & 1) as u32,
                ((rm >> 4) & 1) as u32,
            )
        };
        return Ok(0x0F00_0000
            | (u << 29)
            | (if upper { 1u32 << 30 } else { 0 })
            | ((ss as u32) << 22)
            | (l << 21)
            | (mbit << 20)
            | (((rm & 0xF) as u32) << 16)
            | (opcode << 12)
            | (h << 11)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD narrowing two-register `Vd.<T>, Vn.<2T>`: extract narrow elements
    // from a wide vector. size (bit 22) is the DESTINATION width; the `2`
    // mnemonic writes the top half of a 128-bit destination (Q at 30). U at 29
    // selects the unsigned-saturating (uqxtn) or signed-to-unsigned (sqxtun) op.
    if let Some((nmnem, upper)) = strip_widen2(mnemonic)
        && let Some((base, u)) = match nmnem {
            "xtn" => Some((0x0E21_2800u32, 0u32)),
            "sqxtun" => Some((0x0E21_2800, 1)),
            "sqxtn" => Some((0x0E21_4800, 0)),
            "uqxtn" => Some((0x0E21_4800, 1)),
            _ => None,
        }
        && let [
            Opnd::VecReg {
                num: rd,
                size: ds,
                q: dq,
            },
            Opnd::VecReg {
                num: rn,
                size: ss,
                q: sq,
            },
        ] = *ops
    {
        if !sq || ss == 0 || ds + 1 != ss {
            return Err(String::from(
                "inline asm: narrowing source must be one element size wider (8h/4s/2d)",
            ));
        }
        if dq != upper {
            return Err(String::from(
                "inline asm: the `2` form writes the top half; the base form writes the low half",
            ));
        }
        return Ok(base
            | (u << 29)
            | (if upper { 1u32 << 30 } else { 0 })
            | ((ds as u32) << 22)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // Polynomial (carryless) multiply long `pmull|pmull2 Vd, Vn, Vm`: the byte
    // form widens .8b/.16b to .8h, the dword form widens .1d/.2d to .1q (used
    // for GHASH). pmull2 (Q=1) reads the upper-half source lanes. The size field
    // is the source width; the destination is one element class wider.
    if let "pmull" | "pmull2" = mnemonic
        && let [
            Opnd::VecReg {
                num: rd,
                size: ds,
                q: dq,
            },
            Opnd::VecReg {
                num: rn,
                size: ss,
                q: sq,
            },
            Opnd::VecReg {
                num: rm,
                size: ms,
                q: mq,
            },
        ] = *ops
    {
        let upper = mnemonic == "pmull2";
        if ss != ms || sq != mq {
            return Err(String::from("inline asm: pmull source arrangements differ"));
        }
        if sq != upper {
            return Err(String::from(
                "inline asm: the `2` form reads 128-bit sources; the base form reads 64-bit",
            ));
        }
        let want_dst = match ss {
            0 => (1u8, true),
            3 => (4, true),
            _ => {
                return Err(String::from(
                    "inline asm: pmull source must be .8b/.16b or .1d/.2d",
                ));
            }
        };
        if (ds, dq) != want_dst {
            return Err(String::from(
                "inline asm: pmull destination must be .8h (byte source) or .1q (dword source)",
            ));
        }
        return Ok(0x0E20_E000
            | (if upper { 1u32 << 30 } else { 0 })
            | ((ss as u32) << 22)
            | ((rm as u32) << 16)
            | ((rn as u32) << 5)
            | (rd as u32));
    }
    // SIMD element to GP register: `umov Rd, Vn.T[i]` (zero-extended) or
    // `smov Rd, Vn.T[i]` (sign-extended). imm5 = (index << (size+1)) | (1<<size)
    // carries element size and lane. umov's destination width is fixed by the
    // element (X for d, W otherwise), Q following; smov's Q follows the chosen
    // destination, which must be wider than the element.
    if let Some((base, signed)) = match mnemonic {
        "umov" | "mov" => Some((0x0E00_3C00u32, false)),
        "smov" => Some((0x0E00_2C00, true)),
        _ => None,
    } && let [
        Opnd::Reg { num: rd, is64, .. },
        Opnd::VecElem {
            num: rn,
            size,
            index,
        },
    ] = *ops
    {
        if signed {
            if size as u32 >= if is64 { 3 } else { 2 } {
                return Err(String::from(
                    "inline asm: smov element must be narrower than the destination",
                ));
            }
        } else if is64 != (size == 3) {
            return Err(String::from(
                "inline asm: umov destination width must match the element (X for d, W otherwise)",
            ));
        }
        let imm5 = ((index as u32) << (size + 1)) | (1u32 << size);
        let q = if is64 { 1u32 << 30 } else { 0 };
        return Ok(base | q | (imm5 << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // SIMD element to SIMD element: `ins Vd.T[i], Vn.T[j]` (also spelled
    // `mov`). imm5 carries the destination element size and lane, imm4 the
    // source lane scaled by the element size. Byte-identical to GNU as:
    // `mov v2.s[1], v5.s[3]` is 0x6E0C64A2.
    if let "ins" | "mov" = mnemonic
        && let [
            Opnd::VecElem {
                num: rd,
                size,
                index,
            },
            Opnd::VecElem {
                num: rn,
                size: s1,
                index: index2,
            },
        ] = *ops
    {
        if size != s1 {
            return Err(String::from("inline asm: ins element sizes differ"));
        }
        let imm5 = ((index as u32) << (size + 1)) | (1u32 << size);
        let imm4 = (index2 as u32) << size;
        return Ok(0x6E00_0400 | (imm5 << 16) | (imm4 << 11) | ((rn as u32) << 5) | (rd as u32));
    }
    // SIMD element to scalar: `mov Bd|Hd|Sd|Dd, Vn.T[i]`, the `dup` element
    // alias. imm5 carries the element size and lane; the destination view must
    // name the same element size. Byte-identical to GNU as: `mov d19, v0.d[1]`
    // is 0x5E180413.
    if let "mov" | "dup" = mnemonic
        && let [dst, src] = ops
        && let Opnd::VecElem {
            num: rn,
            size,
            index,
        } = *src
        && let Some(dsize) = match *dst {
            Opnd::VScalar { size: s, .. } => Some(s),
            Opnd::VReg { is_d, .. } => Some(if is_d { 3 } else { 2 }),
            _ => None,
        }
    {
        let rd = match *dst {
            Opnd::VScalar { num, .. } | Opnd::VReg { num, .. } => num,
            _ => unreachable!("guarded by the size match"),
        };
        if dsize != size {
            return Err(String::from(
                "inline asm: scalar destination must name the source element size",
            ));
        }
        let imm5 = ((index as u32) << (size + 1)) | (1u32 << size);
        return Ok(0x5E00_0400 | (imm5 << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // GP register to SIMD element: `ins Vd.T[i], Rn` (also spelled `mov`). The
    // vector register is 128-bit so Q is fixed; imm5 carries element size and
    // lane. The source width follows the element (X for d, W otherwise).
    if let "ins" | "mov" = mnemonic
        && let [
            Opnd::VecElem {
                num: rd,
                size,
                index,
            },
            Opnd::Reg { num: rn, is64, .. },
        ] = *ops
    {
        if is64 != (size == 3) {
            return Err(String::from(
                "inline asm: ins source width must match the element (X for d, W otherwise)",
            ));
        }
        let imm5 = ((index as u32) << (size + 1)) | (1u32 << size);
        return Ok(0x4E00_1C00 | (imm5 << 16) | ((rn as u32) << 5) | (rd as u32));
    }
    // System operation: `dc`/`ic`/`tlbi`/`at`/`sys <op>{, Xt}`. The op is a base
    // word; the Rt field takes the register operand or xzr (31) when absent.
    if let "dc" | "ic" | "tlbi" | "at" | "sys" = mnemonic {
        let (base, rt) = match ops {
            [Opnd::SysOp(b)] => (*b, 31u32),
            [Opnd::SysOp(b), Opnd::Reg { num, .. }] => (*b, *num as u32),
            _ => return Err(String::from("inline asm: bad sys-op operands")),
        };
        return Ok(base | (rt & 31));
    }
    // `uxtw Xd, Wn`: the 32-bit `orr Wd, wzr, Wn`, whose W-register write
    // zeroes the upper half. Unlike uxtb / uxth there is no ubfm form, since
    // the widening is the register write itself.
    if mnemonic == "uxtw"
        && let [
            Opnd::Reg {
                num: rd,
                is64: true,
                ..
            },
            Opnd::Reg {
                num: rn,
                is64: false,
                ..
            },
        ] = *ops
    {
        return Ok(0x2A00_03E0 | ((rn as u32) << 16) | (rd as u32));
    }
    // Bitfield extract / insert aliases of sbfm/bfm/ubfm: the written
    // `Xd, Xn, #lsb, #width` becomes immr/imms. Extract (ubfx/sbfx/bfxil) keeps
    // immr=lsb, imms=lsb+width-1; insert (ubfiz/sbfiz/bfi) sets immr=-lsb mod
    // regsize, imms=width-1. The register width picks the field-mask bit N.
    if let "ubfx" | "sbfx" | "bfxil" | "ubfiz" | "sbfiz" | "bfi" = mnemonic {
        let [
            Opnd::Reg { num: rd, is64, .. },
            Opnd::Reg {
                num: rn, is64: n2, ..
            },
            Opnd::Imm(lsb),
            Opnd::Imm(width),
        ] = *ops
        else {
            return Err(String::from("inline asm: bad bitfield operands"));
        };
        if is64 != n2 {
            return Err(String::from("inline asm: bitfield operand widths differ"));
        }
        let regsize = if is64 { 64i64 } else { 32 };
        if lsb < 0 || width < 1 || lsb >= regsize || lsb + width > regsize {
            return Err(String::from("inline asm: bitfield lsb/width out of range"));
        }
        let (opc, insert): (u32, bool) = match mnemonic {
            "sbfx" => (0, false),
            "sbfiz" => (0, true),
            "bfxil" => (1, false),
            "bfi" => (1, true),
            "ubfx" => (2, false),
            _ => (2, true), // ubfiz
        };
        let (immr, imms) = if insert {
            (((regsize - lsb) % regsize) as u32, (width - 1) as u32)
        } else {
            (lsb as u32, (lsb + width - 1) as u32)
        };
        let base = 0x1300_0000u32 | (opc << 29) | if is64 { 0x8040_0000 } else { 0 };
        return Ok(base | (immr << 16) | (imms << 10) | ((rn as u32) << 5) | (rd as u32));
    }
    // FP/SIMD load/store: `ldr|str Bt|Ht|St|Dt|Qt, [Xn{, #off | , Rm}]` and the
    // writeback forms `[Xn], #off` / `[Xn, #off]!`. These use the FP register
    // file; the offset form scales the immediate by the access size (1 for b, 2
    // for h, 4 for s, 8 for d, 16 for q), a register offset feeds Rm with the
    // size-scaled shift. An offset the scaled uimm12 field cannot hold --
    // negative, not a multiple of the access size, or too large -- takes the
    // unscaled signed imm9 group instead, which `ldur`/`stur` name directly.
    // That group is the offset form's base word with bit 24 clear and the mode
    // at bit 10 (00 unscaled, 01 post-index, 11 pre-index).
    if let ("ldr" | "ldur" | "str" | "stur", [rt_opnd, mem, rest @ ..]) = (mnemonic, ops)
        && let Some((rt, log2, imm_base, reg_base)) = fp_ldst_reg(mnemonic, rt_opnd)
    {
        let unscaled = |rn: u8, off: i64, mode: u32| {
            if !(-256..=255).contains(&off) {
                return Err(String::from(
                    "inline asm: FP load/store offset out of the unscaled range -256 to 255",
                ));
            }
            Ok((imm_base & !(1 << 24))
                | (((off as u32) & 0x1FF) << 12)
                | (mode << 10)
                | ((rn as u32) << 5)
                | (rt as u32))
        };
        let unscaled_only = matches!(mnemonic, "ldur" | "stur");
        return match (mem, rest) {
            (
                Opnd::Mem {
                    base,
                    off,
                    pre: false,
                },
                [],
            ) => {
                if unscaled_only || *off < 0 || off % (1i64 << log2) != 0 || (off >> log2) > 0xFFF {
                    return unscaled(*base, *off, 0b00);
                }
                Ok(imm_base | (((off >> log2) as u32) << 10) | ((*base as u32) << 5) | (rt as u32))
            }
            _ if unscaled_only => Err(String::from(
                "inline asm: `ldur`/`stur` take an immediate offset only",
            )),
            (
                Opnd::MemReg {
                    base,
                    index,
                    option,
                    shift,
                },
                [],
            ) => {
                let s = match shift {
                    None => 0u32,
                    Some(0) if log2 > 0 => 0,
                    Some(a) if *a as u32 == log2 => 1,
                    Some(_) => {
                        return Err(String::from(
                            "inline asm: FP load/store register-offset shift must match the access size",
                        ));
                    }
                };
                Ok(reg_base
                    | ((*index as u32) << 16)
                    | ((*option as u32) << 13)
                    | (s << 12)
                    | ((*base as u32) << 5)
                    | (rt as u32))
            }
            (
                Opnd::Mem {
                    base,
                    off,
                    pre: true,
                },
                [],
            ) => unscaled(*base, *off, 0b11),
            (
                Opnd::Mem {
                    base,
                    off: 0,
                    pre: false,
                },
                [Opnd::Imm(n)],
            ) => unscaled(*base, *n, 0b01),
            _ => Err(String::from("inline asm: bad FP load/store operands")),
        };
    }
    // SIMD multiple-structures load/store `<ld1..ld4|st1..st4> {Vt.T, ..}, [Xn]`
    // with an optional post-index. The structure (1..4, from the mnemonic) and
    // register count select the opcode; L (bit 22) is load vs store, Q and size
    // come from the arrangement, and Rt is the first register of the list. A
    // trailing `, #imm` (increment = list byte size, Rm = 31) or `, Xm` (Rm =
    // Xm) is the writeback form (bit 23), leaving the base register incremented.
    if let "ld1" | "st1" | "ld2" | "st2" | "ld3" | "st3" | "ld4" | "st4" = mnemonic
        && let [
            Opnd::VecList {
                first,
                count,
                size,
                q,
            },
            mem,
            post @ ..,
        ] = ops
    {
        let is_ld = mnemonic.as_bytes()[0] == b'l';
        let structure = mnemonic.as_bytes()[2] - b'0';
        let opcode = match (structure, *count) {
            (1, 1) => 0x7u32,
            (1, 2) => 0xA,
            (1, 3) => 0x6,
            (1, 4) => 0x2,
            (2, 2) => 0x8,
            (3, 3) => 0x4,
            (4, 4) => 0x0,
            _ => {
                return Err(String::from(
                    "inline asm: register count does not match the ld/st structure",
                ));
            }
        };
        let base = match mem {
            Opnd::Mem {
                base,
                off: 0,
                pre: false,
            } => *base,
            _ => {
                return Err(String::from(
                    "inline asm: ld1/st1 need a plain [Xn] address",
                ));
            }
        };
        let (rm, wb) = match post {
            [] => (0u32, 0u32),
            [Opnd::Imm(inc)] => {
                if *inc != (*count as i64) * if *q { 16 } else { 8 } {
                    return Err(String::from(
                        "inline asm: ld1/st1 immediate post-index must equal the list byte size",
                    ));
                }
                (31, 1u32 << 23)
            }
            [
                Opnd::Reg {
                    num, is64: true, ..
                },
            ] => (*num as u32, 1u32 << 23),
            _ => {
                return Err(String::from(
                    "inline asm: bad ld1/st1 post-index (want `, #imm` or `, Xm`)",
                ));
            }
        };
        return Ok(0x0C00_0000
            | wb
            | (if is_ld { 1u32 << 22 } else { 0 })
            | (if *q { 1u32 << 30 } else { 0 })
            | (rm << 16)
            | (opcode << 12)
            | ((*size as u32) << 10)
            | ((base as u32) << 5)
            | (*first as u32));
    }
    // SIMD load-replicate `ld1r..ld4r {Vt.T, ..}, [Xn]{, #inc | , Xm}`: load one
    // element per register and broadcast it to every lane. The count must match
    // the structure; opcode (15..12) is 0xC for 1/2 registers and 0xE for 3/4,
    // with R (bit 21) set for the even counts. An immediate post-index equals the
    // replicated byte size (count << size, Rm = 31), a register post-index gives
    // Rm, and either sets the writeback bit (23).
    if let "ld1r" | "ld2r" | "ld3r" | "ld4r" = mnemonic
        && let [
            Opnd::VecList {
                first,
                count,
                size,
                q,
            },
            mem,
            post @ ..,
        ] = ops
    {
        if *count != mnemonic.as_bytes()[2] - b'0' {
            return Err(String::from(
                "inline asm: ldNr register count must match the structure",
            ));
        }
        let base = match mem {
            Opnd::Mem {
                base,
                off: 0,
                pre: false,
            } => *base,
            _ => return Err(String::from("inline asm: ldNr needs a plain [Xn] address")),
        };
        let (rm, wb) = match post {
            [] => (0u32, 0u32),
            [Opnd::Imm(inc)] => {
                if *inc != (*count as i64) << size {
                    return Err(String::from(
                        "inline asm: ldNr immediate post-index must equal the replicated byte size",
                    ));
                }
                (31, 1u32 << 23)
            }
            [
                Opnd::Reg {
                    num, is64: true, ..
                },
            ] => (*num as u32, 1u32 << 23),
            _ => {
                return Err(String::from(
                    "inline asm: bad ldNr post-index (want `, #imm` or `, Xm`)",
                ));
            }
        };
        let opcode = if *count <= 2 { 0xCu32 } else { 0xE };
        let r_bit = if count % 2 == 0 { 1u32 << 21 } else { 0 };
        return Ok(0x0D40_0000
            | wb
            | r_bit
            | (opcode << 12)
            | (if *q { 1u32 << 30 } else { 0 })
            | (rm << 16)
            | ((*size as u32) << 10)
            | ((base as u32) << 5)
            | (*first as u32));
    }
    // SIMD single-structure lane load/store `<ld1..ld4|st1..st4> {Vt.T, ..}[i],
    // [Xn]{, #inc | , Xm}`: one element per register of the list. The structure
    // (1..4, from the mnemonic) must match the register count; it splits across
    // R (21) and the low opcode bit (13). The lane index is bit-sliced across Q
    // (30), S (12) and the size field (11..10): field4 = (index << size) |
    // (size==3 ? 1 : 0), with the element class in opcode bits 15..14. L (bit
    // 22) marks the load. The immediate post-index increment is the transferred
    // byte count, structure * element size.
    if let "ld1" | "st1" | "ld2" | "st2" | "ld3" | "st3" | "ld4" | "st4" = mnemonic
        && let [
            Opnd::VecListLane {
                first,
                count,
                size,
                index,
            },
            mem,
            post @ ..,
        ] = ops
    {
        let structure = mnemonic.as_bytes()[2] - b'0';
        if *count != structure {
            return Err(String::from(
                "inline asm: register count does not match the ld/st structure",
            ));
        }
        let base = match mem {
            Opnd::Mem {
                base,
                off: 0,
                pre: false,
            } => *base,
            _ => {
                return Err(String::from(
                    "inline asm: single-structure ld/st need a plain [Xn] address",
                ));
            }
        };
        let (rm, wb) = match post {
            [] => (0u32, 0u32),
            [Opnd::Imm(inc)] => {
                if *inc != (*count as i64) << size {
                    return Err(String::from(
                        "inline asm: single-structure post-index must equal the transferred size",
                    ));
                }
                (31, 1u32 << 23)
            }
            [
                Opnd::Reg {
                    num, is64: true, ..
                },
            ] => (*num as u32, 1u32 << 23),
            _ => {
                return Err(String::from(
                    "inline asm: bad single-structure post-index (want `, #imm` or `, Xm`)",
                ));
            }
        };
        let field4 = ((*index as u32) << size) | if *size == 3 { 1 } else { 0 };
        let element_class = if *size == 3 {
            0b100u32
        } else {
            (*size as u32) << 1
        };
        let opcode = element_class | ((structure as u32 - 1) >> 1);
        return Ok(0x0D00_0000
            | wb
            | (if mnemonic.as_bytes()[0] == b'l' {
                1u32 << 22
            } else {
                0
            })
            | (((structure as u32 - 1) & 1) << 21)
            | (((field4 >> 3) & 1) << 30)
            | (opcode << 13)
            | (rm << 16)
            | (((field4 >> 2) & 1) << 12)
            | ((field4 & 0b11) << 10)
            | ((base as u32) << 5)
            | (*first as u32));
    }
    // The four-register crypto forms `op Vd.T, Vn.T, Vm.T, Va.T`: the SHA3
    // `eor3` (Vn ^ Vm ^ Va) and `bcax` (Vn ^ (Vm & ~Va)) on .16b, and
    // `sm3ss1` on .4s.
    if let Some((base, esize)) = match mnemonic {
        "eor3" => Some((0xCE00_0000u32, 0u8)),
        "bcax" => Some((0xCE20_0000, 0)),
        "sm3ss1" => Some((0xCE40_0000, 2)),
        _ => None,
    } {
        let reg = |o: &Opnd| match *o {
            Opnd::VecReg { num, size, q: true } if size == esize => Some(num as u32),
            _ => None,
        };
        let regs: Option<Vec<u32>> = ops.iter().map(reg).collect();
        let [rd, rn, rm, ra] = regs.as_deref().unwrap_or(&[]) else {
            return Err(format!(
                "inline asm: `{mnemonic}` takes four {} registers",
                if esize == 0 { ".16b" } else { ".4s" }
            ));
        };
        return Ok(base | (rm << 16) | (ra << 10) | (rn << 5) | rd);
    }
    // The SHA3 and SM3/SM4 forms on whole registers: `rax1` / `xar` (with a
    // rotate amount, 0..63) on .2d, `sm3partw1` / `sm3partw2` / `sm4ekey`
    // and the two-register `sm4e` on .4s, and `sm3tt1a` .. `sm3tt2b`, whose
    // third source is a .s element.
    if let Some((base, esize)) = match mnemonic {
        "rax1" => Some((0xCE60_8C00u32, 3u8)),
        "xar" => Some((0xCE80_0000, 3)),
        "sm3partw1" => Some((0xCE60_C000, 2)),
        "sm3partw2" => Some((0xCE60_C400, 2)),
        "sm4ekey" => Some((0xCE60_C800, 2)),
        "sm4e" => Some((0xCEC0_8400, 2)),
        "sm3tt1a" => Some((0xCE40_8000, 2)),
        "sm3tt1b" => Some((0xCE40_8400, 2)),
        "sm3tt2a" => Some((0xCE40_8800, 2)),
        "sm3tt2b" => Some((0xCE40_8C00, 2)),
        _ => None,
    } {
        let reg = |o: &Opnd| match *o {
            Opnd::VecReg { num, size, q: true } if size == esize => Some(num as u32),
            _ => None,
        };
        // The register fields and the immediate field: imm6 at bit 10 for
        // `xar`, the element index at bit 12 for `sm3tt*`.
        let fields = match (mnemonic, ops) {
            ("sm4e", [d, n]) => reg(d).zip(reg(n)).map(|(d, n)| (d, n, 0, 0)),
            ("xar", [d, n, m, Opnd::Imm(i @ 0..=63)]) => reg(d)
                .zip(reg(n))
                .zip(reg(m))
                .map(|((d, n), m)| (d, n, m, (*i as u32) << 10)),
            (
                "sm3tt1a" | "sm3tt1b" | "sm3tt2a" | "sm3tt2b",
                [
                    d,
                    n,
                    Opnd::VecElem {
                        num,
                        size: 2,
                        index: index @ 0..=3,
                    },
                ],
            ) => reg(d)
                .zip(reg(n))
                .map(|(d, n)| (d, n, *num as u32, (*index as u32) << 12)),
            ("rax1" | "sm3partw1" | "sm3partw2" | "sm4ekey", [d, n, m]) => reg(d)
                .zip(reg(n))
                .zip(reg(m))
                .map(|((d, n), m)| (d, n, m, 0)),
            _ => None,
        };
        let (rd, rn, rm, imm) = fields.ok_or_else(|| {
            format!("inline asm: no A64 encoding for `{mnemonic}` with these operands")
        })?;
        return Ok(base | (rm << 16) | imm | (rn << 5) | rd);
    }
    // Javascript conversion `fjcvtzs Wd, Dn` (FEAT_JSCVT): the double to a
    // 32-bit integer, rounding toward zero, modulo 2^32.
    if mnemonic == "fjcvtzs" {
        let [
            Opnd::Reg {
                num: rd,
                is64: false,
                ..
            },
            Opnd::VReg {
                num: rn,
                is_d: true,
            },
        ] = *ops
        else {
            return Err(String::from(
                "inline asm: `fjcvtzs` takes a W and a D register",
            ));
        };
        return Ok(0x1E7E_0000 | ((rn as u32) << 5) | (rd as u32));
    }
    // SIMD table lookup `<tbl|tbx> Vd.T, {Vn.16b, ..}, Vm.T` (T = 8b/16b): each
    // byte of the index Vm selects a byte from the table register list. `len`
    // (bits 14..13) is the table count minus one; bit 12 selects tbx (which
    // keeps the destination byte for an out-of-range index) over tbl (zero).
    if let (
        "tbl" | "tbx",
        [
            Opnd::VecReg {
                num: rd,
                size: 0,
                q,
            },
            Opnd::VecList {
                first,
                count,
                size: tsize,
                q: tq,
            },
            Opnd::VecReg {
                num: rm,
                size: 0,
                q: mq,
            },
        ],
    ) = (mnemonic, ops)
    {
        if q != mq {
            return Err(String::from(
                "inline asm: table lookup destination and index must share the arrangement",
            ));
        }
        if *tsize != 0 || !*tq {
            return Err(String::from(
                "inline asm: table lookup registers must be .16b",
            ));
        }
        let op = if mnemonic == "tbx" { 1u32 << 12 } else { 0 };
        return Ok(0x0E00_0000
            | (if *q { 1u32 << 30 } else { 0 })
            | op
            | ((*rm as u32) << 16)
            | (((*count - 1) as u32) << 13)
            | ((*first as u32) << 5)
            | (*rd as u32));
    }
    // `mov` is an alias whose expansion is value-dependent, so the generator
    // omits it. A register move is `orr Rd, xzr, Rm`; a small immediate is
    // `movz Rd, #imm`. The width comes from the resolved destination register.
    // The `mov Rd, sp` / `mov sp, Rd` stack-pointer forms are rewritten to
    // `add ..., #0` earlier (the parser, which can tell `sp` from `xzr`).
    if mnemonic == "mov" {
        // `mov Vd.T, Vn.T` is the vector ORR alias (byte arrangements).
        if let [
            Opnd::VecReg { num: rd, size, q },
            Opnd::VecReg {
                num: rn,
                size: s1,
                q: q1,
            },
        ] = *ops
        {
            if size != 0 || s1 != 0 || q != q1 {
                return Err(String::from("inline asm: vector mov must be 8b/16b"));
            }
            return Ok((if q { 1u32 << 30 } else { 0 })
                | 0x0EA0_1C00
                | ((rn as u32) << 16)
                | ((rn as u32) << 5)
                | (rd as u32));
        }
        match *ops {
            [Opnd::Reg { num: rd, is64, .. }, Opnd::Reg { num: rm, .. }] => {
                let base = if is64 { 0xAA00_03E0u32 } else { 0x2A00_03E0 };
                return Ok(base | ((rm as u32) << 16) | (rd as u32));
            }
            [dst @ Opnd::Reg { is64, .. }, Opnd::Imm(v)] => return encode_mov_imm(dst, is64, v),
            _ => return Err(String::from("inline asm: bad mov operands")),
        }
    }
    // `ror Rd, Rn, #n` is the immediate alias of `extr Rd, Rn, Rn, #n`; the
    // register form (`rorv`) is in the catalog under the same mnemonic.
    if mnemonic == "ror"
        && let [dst, src @ Opnd::Reg { .. }, imm @ Opnd::Imm(_)] = *ops
    {
        return encode_catalog("extr", &[dst, src, src, imm]);
    }
    encode_catalog(mnemonic, ops)
}

/// `mov Rd, #imm`: the move alias the value admits, in the order the
/// architecture prefers -- a 16-bit chunk (`movz`), the complement of one
/// (`movn`), then a bitmask immediate (`orr Rd, ZR, #imm`).
fn encode_mov_imm(dst: Opnd, is64: bool, v: i64) -> Result<u32, String> {
    let width = if is64 { 64u32 } else { 32 };
    let value = if is64 { v as u64 } else { v as u32 as u64 };
    let chunk =
        |x: u64| -> Option<u32> { (0..width / 16).find(|hw| x & !(0xFFFFu64 << (hw * 16)) == 0) };
    for (mnem, x) in [
        ("movz", value),
        ("movn", !value & (u64::MAX >> (64 - width))),
    ] {
        if let Some(hw) = chunk(x) {
            let imm = Opnd::Imm(((x >> (hw * 16)) & 0xFFFF) as i64);
            return encode_catalog(mnem, &[dst, imm, Opnd::Lsl(hw * 16)]);
        }
    }
    if encode_logical_imm(value, is64).is_some() {
        let zr = Opnd::Reg {
            num: 31,
            is64,
            sp: false,
        };
        return encode_catalog("orr", &[dst, zr, Opnd::Imm(v)]);
    }
    Err(String::from(
        "inline asm: mov immediate is not a move-wide or bitmask immediate",
    ))
}

/// Look the operand shape up in the generated catalog and pack it. A form
/// only matches when every written `sp` lands in a slot its `sp` mask marks,
/// which is what selects the extended-register add/sub over the shifted one.
/// The extended-register forms are tried second: an operand list that both
/// can express (no `sp`, no written extend) takes the shifted encoding, as the
/// assembler does.
fn encode_catalog(mnemonic: &str, ops: &[Opnd]) -> Result<u32, String> {
    // The catalog is sorted by mnemonic (enforced by the generator and the
    // `catalog_is_sorted` test): binary-search to the mnemonic's run of forms.
    let forms = super::isa_a64_table::FORMS;
    let start = forms.partition_point(|f| f.mnemonic < mnemonic);
    let mut sp_rejected = false;
    for extended in [false, true] {
        for f in &forms[start..] {
            if f.mnemonic != mnemonic {
                break;
            }
            if f.ops.contains(&A64Op::OptExt) != extended {
                continue;
            }
            // Match, allowing trailing optional slots to be absent.
            let required = f
                .ops
                .iter()
                .filter(|o| {
                    !matches!(
                        o,
                        A64Op::OptLsl
                            | A64Op::OptShift
                            | A64Op::OptExt
                            | A64Op::OptPattern
                            | A64Op::OptMul
                    )
                })
                .count();
            if ops.len() < required || ops.len() > f.ops.len() {
                continue;
            }
            if !f
                .ops
                .iter()
                .zip(ops.iter())
                .all(|(&p, &o)| op_matches(p, o))
                || !mem_offsets_consumed(f, ops)
                || !sve_sizes_agree(f, ops)
            {
                continue;
            }
            if !sp_slots_allowed(f, ops) {
                sp_rejected = true;
                continue;
            }
            return match pack(f, ops) {
                // An offset the scaled uimm12 field rejects may still have the
                // sibling's unscaled simm9 encoding; keep the scaled form's
                // error when the sibling rejects too.
                Err(e) => match unscaled_sibling(mnemonic) {
                    Some(sib) => encode(sib, ops).map_err(|_| e),
                    None => Err(e),
                },
                ok => ok,
            };
        }
    }
    if sp_rejected {
        return Err(format!(
            "inline asm: `{mnemonic}` reads register 31 as the zero register here, not sp"
        ));
    }
    Err(format!(
        "inline asm: no A64 encoding for `{mnemonic}` with these operands"
    ))
}

/// Base word of a FEAT_MOPS memory copy / set mnemonic, with the destination,
/// size and source fields clear. Measured from GNU as; the suffixes select the
/// stage (`p`/`m`/`e`) and the read/write temporal-hint options.
#[rustfmt::skip]
static MOPS_FORMS: &[(&str, u32)] = &[
    ("cpye", 0x1D800400), ("cpyen", 0x1D80C400), ("cpyern", 0x1D808400),
    ("cpyert", 0x1D802400), ("cpyertwn", 0x1D806400), ("cpyet", 0x1D803400),
    ("cpyetn", 0x1D80F400), ("cpyewn", 0x1D804400), ("cpyewt", 0x1D801400),
    ("cpyfe", 0x19800400), ("cpyfen", 0x1980C400), ("cpyfern", 0x19808400),
    ("cpyfert", 0x19802400), ("cpyfertwn", 0x19806400), ("cpyfet", 0x19803400),
    ("cpyfetn", 0x1980F400), ("cpyfewn", 0x19804400), ("cpyfewt", 0x19801400),
    ("cpyfm", 0x19400400), ("cpyfmn", 0x1940C400), ("cpyfmrn", 0x19408400),
    ("cpyfmrt", 0x19402400), ("cpyfmrtwn", 0x19406400), ("cpyfmt", 0x19403400),
    ("cpyfmtn", 0x1940F400), ("cpyfmwn", 0x19404400), ("cpyfmwt", 0x19401400),
    ("cpyfp", 0x19000400), ("cpyfpn", 0x1900C400), ("cpyfprn", 0x19008400),
    ("cpyfprt", 0x19002400), ("cpyfprtwn", 0x19006400), ("cpyfpt", 0x19003400),
    ("cpyfptn", 0x1900F400), ("cpyfpwn", 0x19004400), ("cpyfpwt", 0x19001400),
    ("cpym", 0x1D400400), ("cpymn", 0x1D40C400), ("cpymrn", 0x1D408400),
    ("cpymrt", 0x1D402400), ("cpymrtwn", 0x1D406400), ("cpymt", 0x1D403400),
    ("cpymtn", 0x1D40F400), ("cpymwn", 0x1D404400), ("cpymwt", 0x1D401400),
    ("cpyp", 0x1D000400), ("cpypn", 0x1D00C400), ("cpyprn", 0x1D008400),
    ("cpyprt", 0x1D002400), ("cpyprtwn", 0x1D006400), ("cpypt", 0x1D003400),
    ("cpyptn", 0x1D00F400), ("cpypwn", 0x1D004400), ("cpypwt", 0x1D001400),
    ("sete", 0x19C08400), ("seten", 0x19C0A400), ("setet", 0x19C09400),
    ("setetn", 0x19C0B400), ("setm", 0x19C04400), ("setmn", 0x19C06400),
    ("setmt", 0x19C05400), ("setmtn", 0x19C07400), ("setp", 0x19C00400),
    ("setpn", 0x19C02400), ("setpt", 0x19C01400), ("setptn", 0x19C03400),
];

/// The SVE and SME forms over vector, predicate and ZA operands, which the
/// instruction database the catalog is generated from does not carry: LDR
/// and STR of a vector or predicate register at a vector-length-scaled
/// offset, the FFR moves and `pfalse` (Arm ARM C8.2), and SME `rdsvl` and
/// LDR/STR of a ZA array vector. `None` for any other mnemonic or shape.
fn encode_sve_state(mnemonic: &str, ops: &[Opnd]) -> Option<Result<u32, String>> {
    // A base-only reference is offset 0.
    let vl_mem = |o: Opnd| match o {
        Opnd::Mem {
            base,
            off: 0,
            pre: false,
        } => Some((base, 0)),
        Opnd::MemVl { base, off } => Some((base, off)),
        _ => None,
    };
    let store = mnemonic == "str";
    // The 9-bit signed offset splits into bits 21:16 and 12:10.
    let scaled = |word: u32, rt: u8, m: Opnd| match vl_mem(m) {
        Some((rn, off)) if (-256..=255).contains(&off) => {
            let imm9 = off as u32 & 0x1FF;
            Ok(word | (imm9 >> 3) << 16 | (imm9 & 7) << 10 | u32::from(rn) << 5 | u32::from(rt))
        }
        _ => Err(format!(
            "inline asm: `{mnemonic}` needs `[Xn|SP{{, #-256..255, mul vl}}]`"
        )),
    };
    Some(match (mnemonic, ops) {
        ("ldr" | "str", &[Opnd::ZReg { num, size: None }, m]) => {
            scaled(if store { 0xE580_4000 } else { 0x8580_4000 }, num, m)
        }
        ("ldr" | "str", &[Opnd::PReg { num, size: None }, m]) => {
            scaled(if store { 0xE580_0000 } else { 0x8580_0000 }, num, m)
        }
        // The vector offset is repeated in the address, 0..15 both.
        ("ldr" | "str", &[Opnd::ZaVec { select, off }, m]) => match vl_mem(m) {
            Some((rn, at))
                if (12..=15).contains(&select) && (0..=15).contains(&off) && at == off =>
            {
                let word = if store { 0xE120_0000 } else { 0xE100_0000 };
                Ok(word | u32::from(select - 12) << 13 | u32::from(rn) << 5 | off as u32)
            }
            _ => Err(format!(
                "inline asm: `{mnemonic}` needs `za[w12..w15, #off], [Xn|SP{{, #off, mul vl}}]`, off 0..15"
            )),
        },
        ("rdffr", &[Opnd::PReg { num, size: Some(0) }]) => Ok(0x2519_F000 | u32::from(num)),
        ("pfalse", &[Opnd::PReg { num, size: Some(0) }]) => Ok(0x2518_E400 | u32::from(num)),
        ("wrffr", &[Opnd::PReg { num, size: Some(0) }]) => Ok(0x2528_9000 | u32::from(num) << 5),
        (
            "rdsvl",
            &[
                Opnd::Reg {
                    num, is64: true, ..
                },
                Opnd::Imm(v),
            ],
        ) => {
            if (-32..=31).contains(&v) {
                Ok(0x04BF_5800 | (v as u32 & 63) << 5 | u32::from(num))
            } else {
                Err(format!(
                    "inline asm: `rdsvl` multiplier {v} outside -32..31"
                ))
            }
        }
        _ => return None,
    })
}

/// Look up a memory copy / set base word by mnemonic.
fn mops_base(mnemonic: &str) -> Option<u32> {
    MOPS_FORMS
        .binary_search_by(|(m, _)| (*m).cmp(mnemonic))
        .ok()
        .map(|i| MOPS_FORMS[i].1)
}

/// Every operand written as `sp`/`wsp` must land in a slot the form encodes as
/// the stack pointer.
fn sp_slots_allowed(f: &Form, ops: &[Opnd]) -> bool {
    ops.iter().enumerate().all(|(i, o)| match *o {
        Opnd::Reg { sp: true, .. } => f.sp & (1 << i) != 0,
        _ => true,
    })
}

fn pack(f: &Form, ops: &[Opnd]) -> Result<u32, String> {
    let mut word = f.base;
    for field in f.fields {
        match *field {
            Field::Reg { op, shift } => {
                word |= (reg(ops[op as usize])? as u32 & 31) << shift;
            }
            Field::AddSubImm { op, shift_op } => {
                let v = imm_or_off(ops[op as usize])?;
                let written = match ops.get(shift_op as usize) {
                    None => None,
                    Some(Opnd::Lsl(n @ (0 | 12))) => Some(*n == 12),
                    Some(_) => {
                        return Err(String::from(
                            "inline asm: add/sub immediate shift must be lsl #0 or #12",
                        ));
                    }
                };
                let (v, sh) = match written {
                    Some(sh) => (v, sh),
                    None if (0..=0xFFF).contains(&v) => (v, false),
                    None if v > 0 && v & 0xFFF == 0 && v >> 12 <= 0xFFF => (v >> 12, true),
                    None => {
                        return Err(String::from("inline asm: immediate out of 12-bit range"));
                    }
                };
                if !(0..=0xFFF).contains(&v) {
                    return Err(String::from("inline asm: immediate out of 12-bit range"));
                }
                word |= ((v as u32) << 10) | (u32::from(sh) << 22);
            }
            Field::UImm { op, shift, width } => {
                let v = imm_or_off(ops[op as usize])?;
                let mask = (1u64 << width) - 1;
                if (v as u64) & !mask != 0 {
                    return Err(format!("inline asm: immediate out of {width}-bit range"));
                }
                word |= ((v as u32) & mask as u32) << shift;
            }
            Field::SImm { op, shift, width } => {
                let v = imm_or_off(ops[op as usize])?;
                let lo = -(1i64 << (width - 1));
                let hi = (1i64 << (width - 1)) - 1;
                if v < lo || v > hi {
                    return Err(format!(
                        "inline asm: signed immediate out of {width}-bit range"
                    ));
                }
                let mask = (1u64 << width) - 1;
                word |= (((v as u64) & mask) as u32) << shift;
            }
            Field::ScaledUImm {
                op,
                shift,
                width,
                scale,
            } => {
                let v = imm_or_off(ops[op as usize])?;
                let scale = scale as i64;
                if v < 0 || v % scale != 0 {
                    return Err(format!(
                        "inline asm: offset must be a non-negative multiple of {scale}"
                    ));
                }
                let f = v / scale;
                let mask = (1u64 << width) - 1;
                if (f as u64) & !mask != 0 {
                    return Err(format!(
                        "inline asm: scaled immediate out of {width}-bit range"
                    ));
                }
                word |= ((f as u32) & mask as u32) << shift;
            }
            Field::ScaledSImm {
                op,
                shift,
                width,
                scale,
            } => {
                let v = imm_or_off(ops[op as usize])?;
                let scale = scale as i64;
                if v % scale != 0 {
                    return Err(format!("inline asm: offset must be a multiple of {scale}"));
                }
                let q = v / scale;
                let bound = 1i64 << (width - 1);
                if q < -bound || q >= bound {
                    return Err(format!(
                        "inline asm: scaled offset out of the signed {width}-bit range"
                    ));
                }
                let mask = (1u64 << width) - 1;
                word |= (((q as u64) & mask) as u32) << shift;
            }
            Field::MemRegIdx { op, sl2 } => {
                let Opnd::MemReg {
                    index,
                    option,
                    shift,
                    ..
                } = ops[op as usize]
                else {
                    return Err(String::from(
                        "inline asm: register-offset memory operand expected",
                    ));
                };
                let s = match shift {
                    None => 0u32,
                    Some(0) if sl2 > 0 => 0,
                    Some(a) if a == sl2 => 1,
                    Some(_) => {
                        return Err(String::from(
                            "inline asm: register-offset shift must match the access size",
                        ));
                    }
                };
                word |= ((index as u32) << 16) | ((option as u32) << 13) | (s << 12);
            }
            Field::LogicalImm { op, is64 } => {
                let v = imm(ops[op as usize])? as u64;
                let enc = encode_logical_imm(v, is64)
                    .ok_or_else(|| String::from("inline asm: not a logical immediate"))?;
                word |= enc << 10;
            }
            Field::LogicalImmNot { op, is64 } => {
                let v = imm(ops[op as usize])? as u64;
                let mask = if is64 { u64::MAX } else { 0xFFFF_FFFF };
                let enc = encode_logical_imm(!v & mask, is64)
                    .ok_or_else(|| String::from("inline asm: not a logical immediate"))?;
                word |= enc << 10;
            }
            Field::MovImm { op } => {
                let v = imm(ops[op as usize])?;
                if !(0..=0xFFFF).contains(&v) {
                    return Err(String::from("inline asm: move-wide immediate out of range"));
                }
                word |= (v as u32) << 5;
            }
            Field::MovHw { op } => {
                let s = match ops.get(op as usize) {
                    Some(Opnd::Lsl(s)) => *s,
                    None => 0,
                    _ => return Err(String::from("inline asm: expected lsl shift")),
                };
                if s % 16 != 0 {
                    return Err(String::from(
                        "inline asm: move-wide shift not a multiple of 16",
                    ));
                }
                word |= (s / 16) << 21;
            }
            Field::LslAlias { op, is64 } => {
                let n = imm(ops[op as usize])? as u32;
                let width = if is64 { 64 } else { 32 };
                if n >= width {
                    return Err(String::from("inline asm: shift amount out of range"));
                }
                let immr = (width - n) % width;
                let imms = width - 1 - n;
                word |= (immr << 16) | (imms << 10);
            }
            Field::ShrAlias { op } => {
                let n = imm(ops[op as usize])? as u32;
                word |= (n & 63) << 16;
            }
            Field::Cond { op, inv } => {
                let c = cond(ops[op as usize])?;
                let c = if inv {
                    if c >= 14 {
                        return Err(String::from(
                            "inline asm: al/nv condition is invalid for this alias",
                        ));
                    }
                    c ^ 1
                } else {
                    c
                };
                word |= ((c as u32) & 15) << 12;
            }
            Field::Shift { op, is64, ror } => {
                let (kind, amount) = match ops.get(op as usize) {
                    None => (0u8, 0u32),
                    Some(Opnd::Lsl(n)) => (0, *n),
                    Some(Opnd::Shift { kind, amount }) => (*kind, *amount as u32),
                    Some(_) => return Err(String::from("inline asm: shift operand expected")),
                };
                if kind == 3 && !ror {
                    return Err(String::from(
                        "inline asm: ror is not a valid shift for this instruction",
                    ));
                }
                if amount >= if is64 { 64 } else { 32 } {
                    return Err(String::from("inline asm: shift amount out of range"));
                }
                word |= ((kind as u32) << 22) | (amount << 10);
            }
            Field::Extend { op, rm, is64 } => {
                let ident = if is64 { 3u8 } else { 2 };
                let (option, amount) = match ops.get(op as usize) {
                    None => (ident, 0u8),
                    Some(Opnd::Lsl(n)) => (ident, u8::try_from(*n).unwrap_or(u8::MAX)),
                    Some(Opnd::Extend { option, amount }) => (*option, *amount),
                    Some(_) => return Err(String::from("inline asm: extend operand expected")),
                };
                if amount > 4 {
                    return Err(String::from("inline asm: extend amount out of range"));
                }
                // The option fixes the extended register's width: the
                // doubleword extends (uxtx/sxtx) take an X register, the
                // narrowing ones a W. A 32-bit instruction extends from W
                // whatever the option.
                let want64 = is64 && (option & 3) == 3;
                match ops.get(rm as usize) {
                    Some(Opnd::Reg { is64: w, .. }) if *w == want64 => {}
                    Some(Opnd::Reg { .. }) => {
                        return Err(String::from(
                            "inline asm: extended register width does not match the extend",
                        ));
                    }
                    _ => return Err(String::from("inline asm: extended register expected")),
                }
                word |= ((option as u32) << 13) | ((amount as u32) << 10);
            }
            Field::SvePattern { op, shift } => {
                let p = match ops.get(op as usize) {
                    None => 31,
                    Some(Opnd::SvePattern(p)) => *p,
                    Some(_) => return Err(String::from("inline asm: SVE pattern expected")),
                };
                word |= (p as u32 & 31) << shift;
            }
            Field::SveMul { op, shift } => {
                let m = match ops.get(op as usize) {
                    None => 1,
                    Some(Opnd::SveMul(m)) => *m,
                    Some(_) => return Err(String::from("inline asm: `mul #imm` expected")),
                };
                if !(1..=16).contains(&m) {
                    return Err(String::from("inline asm: multiplier out of range 1 to 16"));
                }
                word |= ((m - 1) as u32) << shift;
            }
            Field::SameReg { op, first } => {
                if reg(ops[op as usize])? != reg(ops[first as usize])? {
                    return Err(format!(
                        "inline asm: operand {} must be the same register as operand {}",
                        op + 1,
                        first + 1
                    ));
                }
            }
            Field::PLow { op, shift } => {
                let num = reg(ops[op as usize])?;
                if num > 7 {
                    return Err(String::from(
                        "inline asm: the governing predicate must be p0 to p7",
                    ));
                }
                word |= u32::from(num) << shift;
            }
            Field::PredMerge { op, shift } => {
                if let Opnd::PRegQ { merge: true, .. } = ops[op as usize] {
                    word |= 1 << shift;
                }
            }
            Field::SveSize { a, b, shift, sizes } => {
                // `sve_sizes_agree` admitted the form.
                word |= sve_size_code(a, b, sizes, ops).unwrap_or(0) << shift;
            }
            Field::SveShiftImm {
                op,
                zop,
                left,
                lo,
                hi,
            } => {
                let esize = 8i64 << sve_size(1 << zop, ops).unwrap_or(0);
                let shift = imm(ops[op as usize])?;
                let range = if left { 0..esize } else { 1..esize + 1 };
                if !range.contains(&shift) {
                    return Err(format!(
                        "inline asm: the shift must be {} to {}",
                        range.start,
                        range.end - 1
                    ));
                }
                let v = if left {
                    esize + shift
                } else {
                    2 * esize - shift
                } as u32;
                word |= (v & 31) << lo | (v >> 5) << hi;
            }
            Field::SveLogicalImm { op, zop, invert } => {
                let bits = 8u32 << sve_size(1 << zop, ops).unwrap_or(0);
                let v = imm(ops[op as usize])?;
                let fits = bits == 64 || matches!(v >> bits, 0 | -1);
                let mut rep = if bits == 64 {
                    v as u64
                } else {
                    v as u64 & ((1 << bits) - 1)
                };
                let mut width = bits;
                while width < 64 {
                    rep |= rep << width;
                    width *= 2;
                }
                let enc = encode_logical_imm(if invert { !rep } else { rep }, true)
                    .filter(|_| fits)
                    .ok_or_else(|| String::from("inline asm: not a logical immediate"))?;
                word |= enc << 5;
            }
            Field::SveFpPair {
                op,
                shift,
                zero,
                one,
            } => {
                let code = match ops[op as usize] {
                    Opnd::FpImm(c) => c,
                    _ => 0xFF,
                };
                if code != zero && code != one {
                    return Err(String::from(
                        "inline asm: the floating-point immediate is not one of the form's two",
                    ));
                }
                word |= u32::from(code == one) << shift;
            }
            Field::VfpImm8 { op, shift } => {
                let Opnd::FpImm(code) = ops[op as usize] else {
                    return Err(String::from(
                        "inline asm: an 8-bit floating-point constant expected",
                    ));
                };
                word |= u32::from(code) << shift;
            }
            Field::SveSizeAgree { .. } => {}
            Field::ZLow { op, shift, width } => {
                let num = reg(ops[op as usize])?;
                if num >> width != 0 {
                    return Err(format!(
                        "inline asm: the indexed vector must be z0 to z{}",
                        (1 << width) - 1
                    ));
                }
                word |= u32::from(num) << shift;
            }
            Field::SveIndex {
                op,
                lo,
                lo_w,
                hi,
                hi_w,
            } => {
                let Opnd::ZElem { index, .. } = ops[op as usize] else {
                    return Err(String::from("inline asm: an indexed vector expected"));
                };
                let index = u32::from(index);
                if index >> (lo_w + hi_w) != 0 {
                    return Err(format!(
                        "inline asm: the index must be 0 to {}",
                        (1 << (lo_w + hi_w)) - 1
                    ));
                }
                word |= (index & ((1 << lo_w) - 1)) << lo | (index >> lo_w) << hi;
            }
            Field::SveDupIndex { op, lo, hi } => {
                let Opnd::ZElem { size, index, .. } = ops[op as usize] else {
                    return Err(String::from("inline asm: an indexed vector expected"));
                };
                if u32::from(index) >= 64 >> size {
                    return Err(format!(
                        "inline asm: the index must be 0 to {}",
                        (64 >> size) - 1
                    ));
                }
                let v = u32::from(index) << (size + 1) | 1 << size;
                word |= (v & 31) << lo | (v >> 5) << hi;
            }
            Field::SplitImm {
                op,
                lo,
                lo_w,
                hi,
                hi_w,
            } => {
                let v = imm(ops[op as usize])?;
                if !(0..1 << (lo_w + hi_w)).contains(&v) {
                    return Err(format!(
                        "inline asm: immediate out of range 0 to {}",
                        (1 << (lo_w + hi_w)) - 1
                    ));
                }
                let v = v as u32;
                word |= (v & ((1 << lo_w) - 1)) << lo | (v >> lo_w) << hi;
            }
            Field::SveMemVl { op, shift, scale } => {
                let (base, off) = match ops[op as usize] {
                    Opnd::MemVl { base, off } => (base, off),
                    Opnd::Mem { base, .. } => (base, 0),
                    _ => return Err(String::from("inline asm: SVE address expected")),
                };
                let scale = i64::from(scale);
                if off % scale != 0 || !(-8..=7).contains(&(off / scale)) {
                    return Err(format!(
                        "inline asm: the offset must be a multiple of {scale} from {} to {} vector lengths",
                        -8 * scale,
                        7 * scale
                    ));
                }
                word |= u32::from(base) << 5 | ((off / scale) as u32 & 0xF) << shift;
            }
            Field::SveZMem { op, msz } => {
                let Opnd::ZMem { base, off, .. } = ops[op as usize] else {
                    return Err(String::from("inline asm: a vector base expected"));
                };
                let scale = 1i64 << msz;
                if off % scale != 0 || !(0..=31).contains(&(off / scale)) {
                    return Err(format!(
                        "inline asm: the offset must be a multiple of {scale} from 0 to {}",
                        31 * scale
                    ));
                }
                word |= u32::from(base) << 5 | ((off / scale) as u32) << 16;
            }
            Field::SveZMemReg { op, msz, xs } => {
                let Opnd::ZMemReg {
                    base,
                    index,
                    ext,
                    amount,
                    ..
                } = ops[op as usize]
                else {
                    return Err(String::from("inline asm: a vector index expected"));
                };
                if amount.is_some_and(|a| a != msz) {
                    return Err(format!("inline asm: the index shift must be #{msz}"));
                }
                word |= u32::from(base) << 5 | u32::from(index) << 16 | u32::from(ext == 3) << xs;
            }
            Field::SveMemReg { op, msz, xzr } => {
                let Opnd::MemReg {
                    base,
                    index,
                    option: 3,
                    shift,
                } = ops[op as usize]
                else {
                    return Err(String::from("inline asm: SVE index must be `lsl`"));
                };
                if shift.unwrap_or(0) != msz || (index == 31 && !xzr) {
                    return Err(format!(
                        "inline asm: SVE index must be an X register shifted by lsl #{msz}"
                    ));
                }
                word |= u32::from(base) << 5 | u32::from(index) << 16;
            }
            Field::SveImm8 {
                op,
                shift_op,
                signed,
                zop,
            } => {
                let v = imm(ops[op as usize])?;
                let byte = matches!(ops[zop as usize], Opnd::ZReg { size: Some(0), .. });
                let fits = |v: i64| {
                    if signed {
                        (-128..=127).contains(&v)
                    } else {
                        (0..=255).contains(&v)
                    }
                };
                let sh = match ops.get(shift_op as usize) {
                    None => !fits(v) && v & 0xFF == 0 && fits(v >> 8),
                    Some(Opnd::Lsl(0)) => false,
                    Some(Opnd::Lsl(8)) => true,
                    Some(_) => {
                        return Err(String::from(
                            "inline asm: the SVE immediate shift must be lsl #0 or #8",
                        ));
                    }
                };
                let v = if sh && ops.get(shift_op as usize).is_none() {
                    v >> 8
                } else {
                    v
                };
                if !fits(v) || (sh && byte) {
                    return Err(String::from("inline asm: SVE immediate out of range"));
                }
                word |= ((v as u32 & 0xFF) << 5) | (u32::from(sh) << 13);
            }
        }
    }
    Ok(word)
}

/// The element size of the operands in `mask`, when they all have one and
/// it is the same.
fn sve_size(mask: u8, ops: &[Opnd]) -> Option<u8> {
    let mut size = None;
    for (_, o) in ops.iter().enumerate().filter(|(i, _)| mask >> i & 1 != 0) {
        let s = match *o {
            Opnd::ZReg { size: Some(s), .. }
            | Opnd::PReg { size: Some(s), .. }
            | Opnd::ZElem { size: s, .. } => s,
            _ => return None,
        };
        if size.is_some_and(|z| z != s) {
            return None;
        }
        size = Some(s);
    }
    size
}

/// The size field value of an [`Field::SveSize`] for the operands.
fn sve_size_code(a: u8, b: u8, sizes: [u8; 4], ops: &[Opnd]) -> Option<u32> {
    let sa = sve_size(a, ops)?;
    let sb = if b == 0 { 0 } else { sve_size(b, ops)? };
    let code = sa | sb << 4;
    sizes.iter().position(|&s| s == code).map(|k| k as u32)
}

/// A form with an SVE element size admits the operands when their sizes
/// agree and are among the form's.
fn sve_sizes_agree(f: &Form, ops: &[Opnd]) -> bool {
    f.fields.iter().all(|fl| match *fl {
        Field::SveSize { a, b, sizes, .. } => sve_size_code(a, b, sizes, ops).is_some(),
        Field::SveSizeAgree { a, sizes } => sve_size(a, ops).is_some_and(|s| sizes >> s & 1 != 0),
        _ => true,
    })
}

#[cfg(test)]
mod tests;
