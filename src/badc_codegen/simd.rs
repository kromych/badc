//! The SIMD operation vocabulary the target intrinsic tables share: a
//! row's operand shape ([`Form`]), result type ([`Ret`]), and value
//! semantics ([`Sem`]), which the interpreter and constant folding
//! evaluate here, so a table names only the builtin and the instruction.
//! A row of any target computes the [`Sem`] it names, whatever the
//! instruction, so a consumer that wants an operation can ask a target
//! for a row by its semantics.

use crate::badc_codegen::types::Ty;

pub mod x86;

/// The first op id of the AArch64 rows; the x86 rows number from 0, so one
/// id names a row of either table.
pub(crate) const A64_BASE: u32 = 1 << 16;
/// The first op id of the SVE rows.
pub(crate) const SVE_BASE: u32 = 2 << 16;
/// The first op id of the WebAssembly 128-bit SIMD rows.
pub(crate) const WASM_BASE: u32 = 3 << 16;

/// The row an op id names.
pub fn get(op: u32) -> &'static SimdOp {
    if let Some(i) = op.checked_sub(WASM_BASE) {
        return crate::badc_codegen::wasm_simd::get(i as usize);
    }
    if let Some(i) = op.checked_sub(SVE_BASE) {
        return crate::badc_codegen::aarch64_sve::get(i as usize);
    }
    match op.checked_sub(A64_BASE) {
        Some(i) => crate::badc_codegen::aarch64_simd::get(i as usize),
        None => &crate::badc_codegen::x86_simd::OPS[op as usize],
    }
}

/// The op id of the SIMD builtin `name` of any target, or `None`; an SVE
/// builtin's is the first row of its family.
pub fn lookup(name: &str) -> Option<u32> {
    crate::badc_codegen::x86_simd::lookup(name)
        .or_else(|| crate::badc_codegen::aarch64_simd::lookup(name).map(|i| i + A64_BASE))
        .or_else(|| crate::badc_codegen::aarch64_sve::lookup(name).map(|i| i + SVE_BASE))
}

/// The op id of the row of SVE builtin `name` over lanes of `lane` bytes
/// of element `kind` whose shape `fits`.
pub fn select_sve(
    name: &str,
    lane: u8,
    kind: SveElem,
    fits: impl Fn(SveShape) -> bool,
) -> Option<u32> {
    crate::badc_codegen::aarch64_sve::select(name, lane, kind, fits).map(|i| i + SVE_BASE)
}

/// The architecture whose instruction an op id's row names.
pub fn arch(op: u32) -> &'static str {
    if op >= WASM_BASE {
        "WebAssembly"
    } else if op >= A64_BASE {
        "AArch64"
    } else {
        "x86"
    }
}

/// The op id of a row of `target` that computes `sem` in `form` over
/// `bytes`-byte vectors, among the rows the unit's x86 extensions `x86`
/// enable: x86-64 code assumes AVX2, and a 64-byte row needs AVX-512F, or
/// AVX-512BW for byte and word lanes. The shorter rows that are AVX-512 as
/// well are left to those who name them. `None` when the target has no such
/// row; a consumer then computes the operation another way.
pub fn find(
    target: crate::badc_codegen::Target,
    x86: crate::badc_codegen::X86Features,
    sem: Sem,
    form: Form,
    bytes: u8,
) -> Option<u32> {
    let fits = |o: &SimdOp| o.sem == sem && o.form == form && o.bytes == bytes;
    if target.is_aarch64() {
        let i = crate::badc_codegen::aarch64_simd::rows().position(fits)?;
        return Some(i as u32 + A64_BASE);
    }
    if target.is_wasm() {
        let i = crate::badc_codegen::wasm_simd::OPS.iter().position(fits)?;
        return Some(i as u32 + WASM_BASE);
    }
    if !target.is_x86_64() {
        return None;
    }
    let enabled = |o: &SimdOp| {
        if o.bytes < 64 {
            return !crate::badc_codegen::x86_64::simd::is_avx512_name(o.mnem);
        }
        x86.avx512f() && (o.ret.lane_bytes() >= 4 || x86.avx512bw())
    };
    let i = crate::badc_codegen::x86_simd::OPS
        .iter()
        .position(|o| fits(o) && enabled(o))?;
    Some(i as u32)
}

/// Whether `target` runs the instruction an op id's row names.
pub fn on_target(op: u32, target: crate::badc_codegen::Target) -> bool {
    if op >= WASM_BASE {
        target.is_wasm()
    } else if op >= A64_BASE {
        target.is_aarch64()
    } else {
        target.is_x86_64()
    }
}

/// Operand and result shape. `Shift` takes an immediate count when the
/// operand is a constant expression and the low quad of a register
/// otherwise; the byte-granular shift has the immediate form only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// `v128 = op(v128, v128)`.
    Vv,
    /// `v128 = op(v128, v128, imm8)`.
    VvI,
    /// `v = op(acc, a, b)`: the accumulator is the first source and the
    /// destination (`vpdpbusd`).
    Vvv,
    /// [`Form::Vvv`] with an imm8 (`vpternlogd`).
    VvvI,
    /// `mask = op(a, b, imm8)`: a bit per lane of the row's `int_width`
    /// where the imm8 predicate holds (`vpcmpub` into an opmask).
    CmpMask,
    /// `v = op(src, mask, a)`: lane `i` of `a` where mask bit `i` is set,
    /// of `src` elsewhere (`vpblendmb`).
    MaskBlend,
    /// `v = op(mask, p)`: the lanes the mask selects read from `p`, the
    /// others zero and not read (`vmovdqu8 {k}{z}`).
    MaskLoad,
    /// `op(p, mask, v)`: the lanes the mask selects written to `p`, the
    /// others not touched (`vmovdqu8 {k}`).
    MaskStore,
    /// `v128 = op(v128, imm8)`.
    VI,
    /// `v128 = op(v128)`.
    V,
    /// `v128 = op(v128, int)`.
    Shift,
    /// `v = op(v, v128)`: every lane shifted by the low quadword of the
    /// second operand (`vpslld ymm, ymm, xmm`).
    Count,
    /// `v128 = *p`, unaligned.
    Load,
    /// `*p = v128`, unaligned.
    Store,
    /// `int = lane imm8 of v128`.
    Extract,
    /// `v128 = v128 with lane imm8 replaced by an int operand`.
    Insert,
    /// `int = the sign bits of the byte lanes of v128`.
    MoveMask,
    /// `int = carry`, the random value stored through the pointer operand.
    RdRand,
    /// `int` or `long long` = the low lane of v128 converted.
    ToInt,
    /// `v128 = op(v128, int)`: the integer converted into the low lane
    /// (`cvtsi2ss`).
    FromInt,
    /// `int = op(v, v)`: whether the condition holds that the instruction's
    /// flags tell (`ptest`).
    Flag,
    /// `part = op(v, imm8)`: part imm8 of `v`, `int_width` bytes each
    /// (`vextracti128`); part 0 is the low bytes of the register.
    Narrow,
    /// `v = op(v, part, imm8)`: `v` with part imm8 replaced (`vinserti128`).
    Widen,
    /// `v = op(part)`: the part zero-extended (`vmovdqa` of the xmm form).
    Zext,
    /// An SVE row: vectors of the run's vector length (ACLE).
    Sve(SveForm),
}

/// An SVE row's operand shape and the element kinds its vectors take. A
/// governing predicate leads the operands of the shapes that have one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SveForm {
    pub shape: SveShape,
    pub elems: SveElems,
}

/// The operands and result of an SVE row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SveShape {
    /// `v = op(pg, a, b)`, the inactive lanes as the predication says.
    Binary(SvePred),
    /// `v = op(pg, a)`, or `op(pg, inactive, a)` in the merging form, the
    /// inactive lanes as the predication says.
    Unary(SvePred),
    /// `p = op(pg, a, b)`: the active lanes where the relation holds.
    Compare,
    /// `p = op()`: the lanes of the width the pattern immediate selects.
    PTrue,
    /// `p = op(a, b)`: lane `i` while `a + i < b`, of `bits`-wide signed or
    /// unsigned integers.
    While { signed: bool, bits: u8 },
    /// `n = op()`: the count of the lanes the pattern immediate selects.
    Count,
    /// `v = op(pg, p)`: the active lanes loaded, the others zero.
    Load,
    /// `op(pg, p, v)`: the active lanes stored.
    Store,
    /// `n = op(pg, v)`: the sum of the active lanes, signed or unsigned
    /// into 64 bits, or floating in the lane's width.
    Reduce,
    /// `v = op(x)`: the scalar in every lane.
    Dup,
    /// `v = op(pg, a, b)`: the active lanes of `a`, the others of `b`.
    Select,
    /// `p = op(pg, a, b)` over predicates: the bits `pg` sets of `a`, the
    /// others of `b`.
    PredSelect,
    /// `p = op(pg, a, b)` over predicates: `a op b` at the bits `pg` sets,
    /// zero at the others.
    PredLogic,
    /// `p = op(pg, a)`: [`Self::PredLogic`] with `pg` as `b`, whose `eor`
    /// is `not`.
    PredNot,
    /// `n = op(pg, p)`: whether `p` sets a bit `pg` sets: any, the first
    /// or the last of them.
    Test(SveTest),
    /// `v = op(a, i)`: lane `i` of `a` in every lane, zero where `i` is past
    /// the vector (`tbl` of the index in every lane).
    DupLane,
    /// `v = op(a)`: the bits of a vector of any type.
    Reinterpret,
    /// `v = op(a, b)`: a permutation of the lanes of `a` and `b`.
    Permute,
    /// `v = op(a)`: the lanes in reverse order.
    Reverse,
    /// `v = op(a, b)`: the lanes of `a` from the immediate's on, then those
    /// of `b`; an immediate past the vector takes `a` whole.
    Extract,
    /// `v = op(a, b)`, unpredicated, lane by lane.
    Lanewise,
    /// `v = op(a, b)`: lane `i` the scalar `a + i * b`, wrapping.
    Index,
    /// `p = op(a, b)` over predicates: a permutation of their lanes.
    PredPermute,
    /// `p = op(a)`: the lanes of a predicate in reverse order.
    PredReverse,
    /// `p = op()`: no lane set.
    PFalse,
    /// `v = op(pg, a, b, c)`: a product of two operands added to or taken
    /// from the third, `a` (`mla`) or, where set, `c` (`mad`); the inactive
    /// lanes as the predication says, `a`'s where they merge.
    Ternary(SvePred, bool),
}

/// The bits of a predicate a test reads (`ptest`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SveTest {
    Any,
    First,
    Last,
}

/// The inactive lanes of a predicated result: the first operand's (`_m`),
/// zero (`_z`), or any value (`_x`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SvePred {
    Merge,
    Zero,
    Any,
}

/// The element kinds of the vector types an SVE row takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SveElems {
    /// Signed and unsigned integers, whose operation does not tell them apart.
    Int,
    Signed,
    Unsigned,
    Float,
    /// Every element kind: a load or store moves the bits.
    Any,
}

impl SveShape {
    /// Whether the result is a vector, a predicate, or neither.
    pub(crate) fn result(self) -> Option<crate::badc_codegen::ir::LoadKind> {
        use crate::badc_codegen::ir::LoadKind;
        match self {
            SveShape::Binary(_)
            | SveShape::Unary(_)
            | SveShape::Load
            | SveShape::Dup
            | SveShape::Select
            | SveShape::DupLane
            | SveShape::Reinterpret
            | SveShape::Permute
            | SveShape::Reverse
            | SveShape::Extract
            | SveShape::Lanewise
            | SveShape::Index
            | SveShape::Ternary(..) => Some(LoadKind::SveVector),
            SveShape::Compare
            | SveShape::PTrue
            | SveShape::While { .. }
            | SveShape::PredSelect
            | SveShape::PredLogic
            | SveShape::PredNot
            | SveShape::PredPermute
            | SveShape::PredReverse
            | SveShape::PFalse => Some(LoadKind::SvePredicate),
            SveShape::Count | SveShape::Store | SveShape::Reduce | SveShape::Test(_) => None,
        }
    }

    /// Whether a governing predicate is operand 0.
    pub fn governed(self) -> bool {
        self.governs_low() || self.on_predicates() || self == SveShape::Select
    }

    /// Whether operand 0 governs through a 3-bit field, which reaches
    /// p0-p7; the other shapes' fields reach p0-p15.
    pub(crate) fn governs_low(self) -> bool {
        matches!(
            self,
            SveShape::Binary(_)
                | SveShape::Unary(_)
                | SveShape::Ternary(..)
                | SveShape::Compare
                | SveShape::Load
                | SveShape::Store
                | SveShape::Reduce
        )
    }

    /// Whether every operand is a predicate.
    pub fn on_predicates(self) -> bool {
        matches!(
            self,
            SveShape::PredSelect
                | SveShape::PredLogic
                | SveShape::PredNot
                | SveShape::Test(_)
                | SveShape::PredPermute
                | SveShape::PredReverse
        )
    }
}

/// Whether op id `op` names an SVE row.
pub fn sve_row(op: u32) -> bool {
    (SVE_BASE..WASM_BASE).contains(&op)
}

/// Whether SVE row `op` defines a floating-point scalar: a floating sum.
pub(crate) fn sve_float_result(op: u32) -> bool {
    matches!(get(op).form, Form::Sve(f) if f.shape == SveShape::Reduce && f.elems == SveElems::Float)
}

/// Whether SVE row `op` is a reduction into 64 bits whatever its lanes'
/// width: the integer sum (`saddv`, `uaddv`); the others reduce into a
/// value of the lane's type.
pub fn sve_widening_sum(op: u32) -> bool {
    matches!(get(op).sem, Sem::Across(AcrossOp::Add, ..))
}

/// The narrow integer type SVE row `op` reduces into, as a load of it
/// extends: its lanes' type, below 64 bits.
pub(crate) fn sve_narrow_result(op: u32) -> Option<crate::badc_codegen::ir::LoadKind> {
    use crate::badc_codegen::ir::LoadKind as K;
    let row = get(op);
    match row.form {
        Form::Sve(f) if f.shape == SveShape::Reduce && !sve_widening_sum(op) => {
            match (f.elems, row.int_width) {
                (SveElems::Signed, 1) => Some(K::I8),
                (SveElems::Signed, 2) => Some(K::I16),
                (SveElems::Signed, 4) => Some(K::I32),
                (SveElems::Unsigned, 1) => Some(K::U8),
                (SveElems::Unsigned, 2) => Some(K::U16),
                (SveElems::Unsigned, 4) => Some(K::U32),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The bits that the integer result of x86 row `op` can have, all others of
/// its 64-bit register being zero: a flag, a sign mask, or a lane.
pub(crate) fn int_bits(op: u32) -> Option<u32> {
    let row = get(op);
    let bits = match (row.form, row.sem) {
        _ if op >= A64_BASE => return None,
        (Form::Flag, _) => 1,
        (Form::MoveMask, Sem::SignBits(w)) => row.bytes / w,
        (Form::MoveMask, _) => row.bytes,
        (Form::Extract, _) => 8 * row.int_width,
        _ => return None,
    };
    (bits < 64).then_some(u32::from(bits))
}

/// The x86 condition code under which the [`Form::Flag`] row `op` holds
/// after its instruction: ZF for no bit in both operands, CF for none in
/// the second alone.
pub(crate) fn flag_condition(op: u32) -> Option<u8> {
    match get(op).sem {
        Sem::Test(TestFlag::Zero, _) => Some(4),
        Sem::Test(TestFlag::Carry, _) => Some(2),
        Sem::Test(TestFlag::Neither, _) => Some(7),
        _ => None,
    }
}

/// The element kind of the vectors SVE row `op` gives where it is not its
/// operands' (ACLE): an unsigned count of bits (svcnt, svclz, svcls), or
/// a conversion's type.
pub fn sve_result_elems(op: u32) -> Option<SveElem> {
    use crate::badc_codegen::simd::SveElem as E;
    if !sve_row(op) {
        return None;
    }
    match get(op).sem {
        Sem::Clz(_) | Sem::Cls(_) | Sem::PopCnt(_) => Some(E::Unsigned),
        Sem::Convert(Cvt::FixedToFloat { .. }) => Some(E::Float),
        Sem::Convert(Cvt::ToIntSat { signed: true, .. }) => Some(E::Signed),
        Sem::Convert(Cvt::ToIntSat { signed: false, .. }) => Some(E::Unsigned),
        _ => None,
    }
}

/// Whether SVE row `op` reads only the low 32 bits of operand `k`: the
/// bounds of a 32-bit `while`, the scalar a `dup` puts in lanes of up to 4
/// bytes.
pub(crate) fn sve_low_word(op: u32, k: usize) -> bool {
    let row = get(op);
    match row.form {
        Form::Sve(f) => match f.shape {
            SveShape::While { bits, .. } => bits == 32 && k < 2,
            SveShape::Dup => f.elems != SveElems::Float && row.int_width <= 4,
            SveShape::DupLane => k == 1 && row.int_width <= 4,
            SveShape::Index => row.int_width <= 4,
            _ => false,
        },
        _ => false,
    }
}

/// The SVE kind of the value row `op` defines, `None` for another row or
/// a result of no SVE type.
pub(crate) fn sve_result(op: u32) -> Option<crate::badc_codegen::ir::LoadKind> {
    match get(op).form {
        Form::Sve(f) => f.shape.result(),
        _ => None,
    }
}

/// Result type, as the builtin's prototype declares it: one of the headers'
/// `vector_size(16)` typedefs, `int`, or `void` for the store.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ret {
    V16qi,
    V8hi,
    V4si,
    V2di,
    V2df,
    V4sf,
    /// The 8-byte vectors of the MMX forms, and AArch64's 64-bit
    /// floating vectors.
    V2sf,
    V1df,
    V8qi,
    V4hi,
    V2si,
    V1di,
    /// The 32-byte vectors of the AVX2 forms.
    V32qi,
    V16hi,
    V8si,
    V4di,
    V8sf,
    V4df,
    /// The 64-byte vectors of the AVX-512 forms.
    V64qi,
    V32hi,
    V16si,
    V8di,
    Int,
    Int64,
    Void,
}

impl Ret {
    /// Width in bytes of a vector result; 0 for a scalar or void one.
    pub(crate) fn bytes(self) -> u8 {
        match self {
            Ret::V8qi | Ret::V4hi | Ret::V2si | Ret::V1di | Ret::V2sf | Ret::V1df => 8,
            Ret::V32qi | Ret::V16hi | Ret::V8si | Ret::V4di | Ret::V8sf | Ret::V4df => 32,
            Ret::V64qi | Ret::V32hi | Ret::V16si | Ret::V8di => 64,
            Ret::Int | Ret::Int64 | Ret::Void => 0,
            _ => 16,
        }
    }

    /// Width in bytes of a vector result's lanes; 0 for a scalar or void one.
    pub(crate) fn lane_bytes(self) -> u8 {
        match self.lane_ty() {
            Some(Ty::Char) => 1,
            Some(Ty::Short) => 2,
            Some(Ty::Int | Ty::Float) => 4,
            Some(_) => 8,
            None => 0,
        }
    }

    /// Lane type of a vector result; `None` for a scalar or void one.
    pub fn lane_ty(self) -> Option<Ty> {
        match self {
            Ret::V16qi => Some(Ty::Char),
            Ret::V8hi => Some(Ty::Short),
            Ret::V4si => Some(Ty::Int),
            Ret::V2di => Some(Ty::LongLong),
            Ret::V2df => Some(Ty::Double),
            Ret::V4sf => Some(Ty::Float),
            Ret::V2sf => Some(Ty::Float),
            Ret::V1df => Some(Ty::Double),
            Ret::V8qi => Some(Ty::Char),
            Ret::V4hi => Some(Ty::Short),
            Ret::V2si => Some(Ty::Int),
            Ret::V1di => Some(Ty::LongLong),
            Ret::V32qi => Some(Ty::Char),
            Ret::V16hi => Some(Ty::Short),
            Ret::V8si => Some(Ty::Int),
            Ret::V4di => Some(Ty::LongLong),
            Ret::V8sf => Some(Ty::Float),
            Ret::V4df => Some(Ty::Double),
            Ret::V64qi => Some(Ty::Char),
            Ret::V32hi => Some(Ty::Short),
            Ret::V16si => Some(Ty::Int),
            Ret::V8di => Some(Ty::LongLong),
            Ret::Int | Ret::Int64 | Ret::Void => None,
        }
    }
}

/// Value semantics, evaluated by the interpreter. Lane widths are in bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sem {
    Add(u8),
    Sub(u8),
    /// Low half of the lane-wise product.
    MulLo(u8),
    /// Low half of the lane-wise carry-less (polynomial) product.
    PolyMul(u8),
    /// High half of the lane-wise product, signed (`true`) or unsigned.
    MulHi(u8, bool),
    /// Unsigned lane average, rounded up.
    Avg(u8),
    /// Lane-wise minimum and maximum, signed (`true`) or unsigned.
    Min(u8, bool),
    Max(u8, bool),
    /// Lane-wise quotient rounded toward zero, signed (`true`) or unsigned;
    /// a zero divisor gives zero, the signed minimum over -1 itself
    /// (`sdiv`, `udiv`).
    Div(u8, bool),
    /// Signed products of adjacent word pairs, summed into doublewords.
    MulAddWords,
    /// Products of the first operand's unsigned bytes and the second's
    /// signed bytes, adjacent pairs summed into words with signed saturation.
    MulAddBytes,
    /// Lane-wise sum and difference, saturated to the signed (`true`) or
    /// unsigned range of the lane.
    AddSat(u8, bool),
    SubSat(u8, bool),
    /// Sum of the absolute byte differences of each quad, in its low word.
    SadBytes,
    And,
    AndNot,
    Or,
    Xor,
    CmpEq(u8),
    /// A lane of ones where `a != b` holds (SVE `cmpne`).
    CmpNe(u8),
    /// Signed lane comparison.
    CmpGt(u8),
    Shl(u8),
    Shr(u8),
    /// Arithmetic (sign-propagating) right shift.
    Sar(u8),
    /// Each lane shifted by the unsigned count in the same lane of the
    /// second operand, left, right, or right propagating the sign; a count
    /// past the lane width gives zero, or the sign in every bit
    /// (`vpsllvd`, `vpsrlvq`, `vpsravd`).
    ShlVar(u8),
    ShrVar(u8),
    SarVar(u8),
    /// Left shift of the whole register by a byte count.
    ShlBytes,
    /// Right shift of the whole register by a byte count.
    ShrBytes,
    /// Saturating pack of signed lanes into signed lanes of half the width,
    /// the first operand's lanes first.
    PackSigned(u8),
    /// Saturating pack of signed lanes into unsigned lanes of half the width.
    PackUnsigned(u8),
    /// Interleave the lanes of the low half of each operand.
    UnpackLo(u8),
    /// Interleave the lanes of the high half of each operand.
    UnpackHi(u8),
    /// Doubleword shuffle by an immediate selector.
    ShufD,
    /// Word shuffle of the high / low quad, the other quad copied.
    ShufHi,
    ShufLo,
    /// Byte shuffle by a vector index, a set index bit 7 zeroing the byte.
    ShufB,
    /// Lane magnitude, the most negative value its own.
    Abs(u8),
    /// The first operand's lane negated, kept or zeroed by the second's sign.
    Sign(u8),
    /// Adjacent-lane sums or differences, the first operand's low; `true` saturates.
    HAdd(u8, bool),
    HSub(u8, bool),
    /// Signed word products, bits 30:15 rounded at bit 14.
    MulHrs,
    /// The operands concatenated, the first high, shifted right by imm8 bytes.
    AlignR,
    /// Double-precision element select from two sources.
    ShufPd,
    /// Two lanes of the first operand, then two of the second, as the pairs
    /// of bits of imm8 select them (`shufps`).
    ShufPs,
    /// Lane `i` of each 128-bit part is the lane of the part that imm8 bit
    /// `i` selects, the bits counted through all parts (`vpermilpd` by an
    /// immediate).
    PermilImm,
    /// The low lane of each pair of lanes of the width in both of them, or
    /// the high one when `true` (`movsldup`, `movshdup`, `movddup`).
    DupPair(u8, bool),
    /// Lane 0 of the source in every lane of the result (`vpbroadcastb`).
    Broadcast(u8),
    /// Lane 0 of the source, the other lanes zero (`movq`).
    Low(u8),
    /// The two 16-byte sources as the halves of a 32-byte vector.
    Concat,
    /// The sign bit of each lane of the width, for [`Form::MoveMask`]
    /// (`movmskps`).
    SignBits(u8),
    /// A flag that `ptest` sets for all bits of the operands, the width 0, or
    /// `vtestps` and `vtestpd` for the sign bits of the lanes of the width.
    Test(TestFlag, u8),
    /// A step of SHA-1 or SHA-256 (`sha1msg1`, `sha256msg2`, ...).
    Sha(ShaStep),
    /// The product of bytes in GF(2^8) (`gf2p8mulb`).
    GfMul,
    /// Each byte of the first operand, or its inverse in GF(2^8) when `true`,
    /// times the bit matrix in the same quadword of the second, plus imm8
    /// (`gf2p8affineqb`, `gf2p8affineinvqb`).
    GfAffine(bool),
    /// Carry-less multiply of the selected quads.
    ClMul,
    AesEnc,
    AesEncLast,
    AesDec,
    AesDecLast,
    AesImc,
    AesKeygen,
    /// AArch64's `aese` (`false`) and `aesd`: the state xor the round key,
    /// then ShiftRows and SubBytes or their inverses.
    AesRound(bool),
    /// AArch64's `aesmc`: MixColumns.
    AesMix,
    /// FEAT_SHA3: the three-way xor (`eor3`), the first operand xor the
    /// second with the third's bits cleared (`bcax`), the first xor the
    /// second rotated left by one in each 64-bit lane (`rax1`), and the xor
    /// of the two rotated right by the immediate in each 64-bit lane (`xar`).
    Eor3,
    Bcax,
    Rax1,
    Xar,
    /// FEAT_SHA256: four rounds of the hash on the state halves, the
    /// accumulator `abcd` with `efgh` (`sha256h`, `true`) or `efgh` with
    /// `abcd` (`sha256h2`), and the two message schedule updates.
    Sha256Hash(bool),
    Sha256Su0,
    Sha256Su1,
    /// FEAT_SHA1: four rounds of the hash on the state `abcd` and `e` in the
    /// second operand's low word, with the round function `sha1c`
    /// (choose), `sha1p` (parity) or `sha1m` (majority) names, and the two
    /// message schedule updates.
    Sha1Hash(Sha1F),
    Sha1Su0,
    Sha1Su1,
    /// FEAT_SHA512: the two halves of two hash rounds (`sha512h`, `true`,
    /// and `sha512h2`), and the two message schedule updates.
    Sha512Hash(bool),
    Sha512Su0,
    Sha512Su1,
    /// Data movement: the form carries the direction.
    Move,
    /// Hardware random number generator.
    Rand,
    /// Products of each quadword's low doubleword, signed when `true`.
    MulEven(bool),
    /// The low lanes widened from the first width to the second, signed when
    /// the first flag is set; the high half's lanes when the second is. A
    /// shift form shifts each left by its count (`sshll`, `shll`).
    Extend(u8, u8, bool, bool),
    /// Lane `i` of the second operand where immediate bit `i` is set; past
    /// eight lanes the bits repeat (`vpblendw` on each 128-bit lane).
    Blend(u8),
    /// The sum of the products of the lanes `imm8[7:4]` selects, the others
    /// +0.0, added in pairs and the pair sums added, in each lane `imm8[3:0]`
    /// selects and +0.0 in the others, per 128-bit part (`dpps`, `dppd`).
    DotFloat(u8),
    /// Lane `imm8[7:6]` of the second operand into lane `imm8[5:4]` of the
    /// first, then the lanes `imm8[3:0]` names cleared (`insertps`).
    InsertPs,
    /// The least unsigned word in word 0 and the index of its first
    /// occurrence in word 1, the rest zero (`phminposuw`).
    MinPos,
    /// Eight sums of the absolute differences between the four bytes of
    /// the second operand at 4 * `imm8[1:0]` and the four-byte windows of the
    /// first from 4 * `imm8[2]` on (`mpsadbw`).
    MpSad,
    /// Each lane of the width taken from the lane of the first operand's
    /// 128-bit part that the same lane of the second selects, by its bits
    /// 1:0 for a 4-byte lane and its bit 1 for an 8-byte one
    /// (`vpermilps`, `vpermilpd` by a register).
    PermilVar(u8),
    /// Each lane, or lane 0 of the second operand over the first when
    /// `true`, rounded to an integral value in the direction `imm8[1:0]`
    /// names (to nearest even, down, up, toward zero), or MXCSR's when
    /// imm8 bit 2 is set; inexact unless imm8 bit 3 suppresses it
    /// (`roundps`, `roundsd`).
    RoundImm(u8, bool),
    /// The lane of the second operand where the top bit of the same lane
    /// of the third (the mask) is set, else the first's (`pblendvb`,
    /// `blendvps`, `vblendvpd`).
    BlendVar(u8),
    /// Floating-point arithmetic on lanes of the width; the scalar form
    /// computes lane 0 alone, the others from the first operand.
    Float(FOp, u8, bool),
    /// A floating-point comparison by the imm8 predicate (0 eq, 1 lt, 2 le,
    /// 3 unord, 4 neq, 5 nlt, 6 nle, 7 ord): a lane of ones where it holds.
    FloatCmp(u8, bool),
    /// The difference of the floating lanes in the even ones, the sum in the
    /// odd ones (`addsubps`).
    AddSub(u8),
    /// An approximation of the reciprocal of each `float` lane, or of its
    /// square root when `root`; the scalar form computes lane 0 alone
    /// (`rcpps`, `rsqrtss`).
    Approx {
        root: bool,
        scalar: bool,
    },
    /// A conversion between integer and floating lanes.
    Convert(Cvt),
    /// [`Sem::Convert`] of lane 0 of the second operand, the other lanes from
    /// the first (`cvtsd2ss`).
    ConvertLow(Cvt),
    /// An integer converted into the floating lane 0 of the width, for
    /// [`Form::FromInt`].
    FromInt(u8),
    /// The low lane of the width converted to an integer of the row's
    /// `int_width`, by the rounding direction or truncating.
    ToInt(u8, bool),
    /// The forms that cross the 128-bit lanes: quadword `i` of each 256-bit
    /// half is that half's quadword `imm[2i+1:2i]` (`vpermq`).
    Perm4x64,
    /// Doubleword `i` is the first operand's doubleword the second operand's
    /// doubleword `i` selects, modulo the count (`vpermd`).
    PermVar32,
    /// 128-bit lane `i` is lane `imm[2i+1:2i]` of the first operand for the
    /// low half of the lanes and of the second for the high (`vshufi64x2`).
    ShufLanes128,
    /// Each doubleword of the accumulator plus its four products of an
    /// unsigned byte of the first source and a signed byte of the second,
    /// saturating when `true` (`vpdpbusd`, `vpdpbusds`).
    DotBytes(bool),
    /// The same of two signed word products (`vpdpwssd`, `vpdpwssds`).
    DotWords(bool),
    /// Each bit is `imm` bit `(acc << 2) | (a << 1) | b` of the three
    /// operands' bits (`vpternlogd`).
    TernLog,
    /// The imm8 predicate of `vpcmp` / `vpcmpu` over lanes of the width,
    /// signed when `true`: 0 eq, 1 lt, 2 le, 3 false, 4 ne, 5 nlt, 6 nle,
    /// 7 true.
    CmpPred(u8, bool),
    /// Each 128-bit half is the half of either source, or zero, that the
    /// immediate's nibble selects (`vperm2i128`).
    Perm2x128,
    /// Lane-wise `(a + b) >> 1` of the signed (`true`) or unsigned lanes,
    /// rounded up when the second flag is set (`shadd`, `urhadd`).
    HalvingAdd(u8, bool, bool),
    /// Lane-wise `(a - b) >> 1`, signed when `true` (`shsub`, `uhsub`).
    HalvingSub(u8, bool),
    /// Lane-wise `|a - b|`, signed when `true` (`sabd`, `uabd`).
    AbsDiff(u8, bool),
    /// `a & !b` (`bic`).
    BitClear,
    /// `a | !b` (`orn`).
    OrNot,
    /// `!(a & b)` (`nand`).
    Nand,
    /// `!(a | b)` (`nor`).
    Nor,
    /// A lane of ones where signed `a >= b` holds (`cmge`).
    CmpGe(u8),
    /// A lane of ones where unsigned `a > b` holds (`cmhi`).
    CmpHi(u8),
    /// A lane of ones where unsigned `a >= b` holds (`cmhs`).
    CmpHs(u8),
    /// A lane of ones where `a & b` is nonzero (`cmtst`).
    CmpTst(u8),
    /// A lane of ones where signed `a <= b` or `a < b` holds, the forms
    /// against zero only (`cmle`, `cmlt` #0).
    CmpLe(u8),
    CmpLt(u8),
    /// The larger or the smaller lane of each adjacent pair, signed when
    /// `true`, the first operand's pairs low (`smaxp`, `uminp`).
    PairMax(u8, bool),
    PairMin(u8, bool),
    /// Lane-wise negation, wrapping (`neg`) or saturating (`sqneg`).
    Neg(u8),
    NegSat(u8),
    /// Lane magnitude saturated, the most negative lane the largest (`sqabs`).
    AbsSat(u8),
    /// Lane-wise count of leading zero bits (`clz`) and of the leading bits
    /// below the sign that equal it (`cls`).
    Clz(u8),
    Cls(u8),
    /// The number of set bits of each lane (`cnt`).
    PopCnt(u8),
    /// The complement of each bit (`mvn`).
    Not,
    /// The accumulator plus or minus the lane-wise product of the other two
    /// operands, wrapping (`mla`, `mls`).
    MulAcc(u8),
    MulSub(u8),
    /// The accumulator plus `|a - b|` of the other two operands, signed when
    /// `true` (`saba`, `uaba`).
    AbsDiffAcc(u8, bool),
    /// Each bit of the accumulator selects the first operand's bit where
    /// set and the second's where clear (`bsl`).
    BitSelect,
    /// The floating lanes' magnitude and negation, the sign bit cleared or
    /// flipped, a NaN's included (`fabs`, `fneg`).
    FAbs(u8),
    FNeg(u8),
    /// A floating comparison by a fixed predicate, numbered as
    /// [`Sem::FloatCmp`]'s immediate (`fcmeq` 0, `fcmge` 13, `fcmgt` 14).
    FloatRel(u8, u8),
    /// The product of the second and third operands, negated when `true`,
    /// plus the accumulator with the sign [`Addend`] gives each lane, rounded
    /// once (`fmla`, `fmls`, `vfmadd231ps` and the other FMA forms).
    FloatFma(u8, bool, Addend),
    /// The product of the first two operands, negated when `true`, plus the
    /// third with the sign [`Addend`] gives, rounded once, in lane 0; the
    /// others from the first operand (`vfmadd213ss`).
    FloatFmaLow(u8, bool, Addend),
    /// Lanes of the source width, signed when the first flag is set, taken
    /// from the low half of their 16 bytes or from the high half when the
    /// second is: `op` of each pair into a lane twice as wide (`saddl`,
    /// `umull2`).
    Long(LongOp, u8, bool, bool),
    /// The first operand's lanes, twice the source width, with `op` of the
    /// second's narrow lanes (`saddw`, `usubw2`).
    Wide(LongOp, u8, bool, bool),
    /// The accumulator's wide lanes plus `op` of the narrow lanes of the
    /// other two operands (`smlal`, `uabal2`); `op` is `Mul`, `MulSub` or
    /// `AbsDiff`.
    LongAcc(LongOp, u8, bool, bool),
    /// Each lane of the source width into a lane half as wide, in the low 8
    /// bytes of the result (`xtn`, `sqxtn`, `uqxtn`, `sqxtun`).
    Narrow(u8, NarrowKind),
    /// Each lane, signed when the first flag is set, shifted by the signed
    /// low byte of the second operand's lane: left when positive, right
    /// when negative, rounding a right shift when the second flag is set
    /// and saturating a left one when the third is (`sshl`, `urshl`,
    /// `sqshl`).
    ShlReg(u8, bool, bool, bool),
    /// The sum, largest or smallest of the source's lanes of the width,
    /// signed when `true`, over its first `bytes`, into lane 0, the rest
    /// zero; a long sum is as wide as twice the lanes (`addv`, `smaxv`,
    /// `uaddlv`).
    Across(AcrossOp, u8, bool, u8),
    /// The sums of adjacent lane pairs into lanes twice as wide, signed
    /// when `true` (`saddlp`, `uaddlp`).
    PairAddLong(u8, bool),
    /// The accumulator plus [`Sem::PairAddLong`] of the second operand
    /// (`sadalp`, `uadalp`).
    PairAddLongAcc(u8, bool),
    /// The lanes of the width reversed within each group of the second
    /// width (`rev16`, `rev32`, `rev64`).
    Rev(u8, u8),
    /// A permutation of two vectors' lanes of the width, the second form
    /// when `true`, over vectors of the last width (`zip1`, `uzp2`, ...).
    Perm(PermOp, u8, bool, u8),
    /// The bytes of two vectors of the width, the first low, from the
    /// immediate's byte on (`ext`).
    Ext(u8),
    /// The source's lane of the width the immediate names, in every lane
    /// of the result (`dup` from an element).
    DupLane(u8),
    /// A right shift by the immediate, rounding, signed when `true`
    /// (`srshr`, `urshr`).
    ShrRound(u8, bool),
    /// A left shift by the immediate saturating to the lane, signed when
    /// `true` (`sqshl`, `uqshl` by an immediate).
    ShlSat(u8, bool),
    /// A left shift by the immediate of signed lanes saturating to the
    /// unsigned range of the lane (`sqshlu`).
    ShlSatU(u8),
    /// A right shift by the immediate of lanes of the width into lanes half
    /// as wide, rounding when `true`, truncated or saturated as the kind
    /// says (`shrn`, `rshrn`, `sqshrn`, `uqrshrn`, `sqshrun`); a saturating
    /// kind shifts signed lanes arithmetically.
    ShrNarrow(u8, bool, NarrowKind),
    /// The bytes of a 16-byte table the second operand's bytes index, zero
    /// for an index past it, over results of the width (`tbl`).
    Tbl(u8),
    /// [`Sem::Tbl`] keeping the accumulator's byte for an index past the
    /// table (`tbx`).
    Tbx(u8),
    /// The first operand plus each lane of the second shifted right by the
    /// immediate, signed when the first flag is set and rounding when the
    /// second is (`ssra`, `ursra`).
    ShrAcc(u8, bool, bool),
    /// Each lane of the second operand shifted by the immediate, left when
    /// `true`, into the first's, which keeps the bits the shift vacates
    /// (`sli`, `sri`).
    ShiftInsert(u8, bool),
    /// The reciprocal, or reciprocal square root when `true`, estimate of
    /// each floating lane from the Arm ARM's 8-bit tables (`frecpe`,
    /// `frsqrte`).
    Estimate(u8, bool),
    /// The Newton-Raphson step of each floating lane pair, rounded once:
    /// `2 - a * b`, or `(3 - a * b) / 2` when `true`; infinity times zero
    /// gives 2 or 1.5 (`frecps`, `frsqrts`).
    Step(u8, bool),
    /// Each floating lane rounded to an integral value in the direction,
    /// raising inexact when `true` and the value changed (`frintn`,
    /// `frintx`, `frinti`).
    RoundInt(RoundTo, u8, bool),
    /// Each floating lane rounded to an integral value in the direction
    /// that fits an integer of the bits, the integer minimum with invalid
    /// for a NaN, an infinity or a value out of range (`frint32z`,
    /// `frint64x`).
    RoundIntN(RoundTo, u8, u8),
    /// The floating operation of each adjacent lane pair, the first
    /// operand's pairs low (`faddp`, `fmaxnmp`).
    FloatPair(FOp, u8),
    /// The floating operation across the lanes, as halves combined, into
    /// lane 0, the rest zero (`fmaxv`, `fminnmv`).
    FloatAcross(FOp, u8),
    /// The operation with its last vector operand's lane the immediate
    /// names, of the width, in every lane (`mul`, `fmla`, `smull` by
    /// element). The interpreter broadcasts the lane ([`by_element`]); a row
    /// without an index is the operation's vector form over an operand the
    /// lane fills.
    ByElement(&'static Sem, u8),
    /// Each 32-bit lane of the accumulator plus the sum of the four products
    /// of the other two operands' bytes in it, each operand's bytes signed
    /// when its flag is set (`sdot`, `udot`, `usdot`).
    Dot(bool, bool),
    /// The accumulator's 2x2 matrix of 32-bit lanes plus the product of
    /// the first operand's 2x8 byte matrix and the second's transposed,
    /// rows in the order of the lanes, signedness as [`Sem::Dot`]'s
    /// (`smmla`, `ummla`, `usmmla`).
    MatMul(bool, bool),
    /// A floating comparison of the lanes' magnitudes by a fixed predicate,
    /// numbered as [`Sem::FloatRel`]'s (`facge` 13, `facgt` 14).
    FloatAbsRel(u8, u8),
    /// The high half of the sum, or difference when the first flag is set,
    /// of lanes of the width, rounded when the second is, in lanes half as
    /// wide (`addhn`, `rsubhn`).
    NarrowHigh(u8, bool, bool),
    /// The accumulator plus the other operand, the accumulator signed and
    /// the operand unsigned when `true` or the converse, saturated to the
    /// accumulator's range (`suqadd`, `usqadd`).
    SatAccMixed(u8, bool),
    /// Each byte with its bits reversed (`rbit`).
    BitReverse,
    /// The reciprocal exponent of the floating lane 0, the rest zero: the
    /// sign kept, the exponent inverted (one less than all ones for a zero
    /// or a subnormal), the fraction zero (`frecpx`, a scalar form only).
    RecipExponent(u8),
    /// The high half of twice the signed product of each lane pair, rounded
    /// when `true`, saturated (`sqdmulh`, `sqrdmulh`).
    SatDoublingMulHigh(u8, bool),
    /// The accumulator's lane as the high half plus, or minus when `true`,
    /// twice the signed product of the other two, rounded to the high half
    /// and saturated (`sqrdmlah`, `sqrdmlsh`).
    SatRoundingDoublingMulAcc(u8, bool),
    /// The estimate of each 32-bit lane as an unsigned fraction below 1,
    /// all ones for an operand under 1/2, or 1/4 when `true` (`urecpe`,
    /// `ursqrte`).
    FractionEstimate(u8, bool),
}

/// The permutation of a [`Sem::Perm`] form.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PermOp {
    /// The lanes of one half of each vector, interleaved: the low half,
    /// or the high in the second form.
    Zip,
    /// The even lanes of the two vectors' concatenation, or the odd ones.
    Uzp,
    /// The even lanes of each vector, alternated, or the odd ones.
    Trn,
}

/// The reduction of an across-lanes form.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AcrossOp {
    Add,
    AddLong,
    Max,
    Min,
    And,
    Or,
    Xor,
}

/// The operation of a widening form: on the narrow lanes, its result as
/// wide as their double.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LongOp {
    Add,
    Sub,
    Mul,
    /// The product subtracted from the accumulator (`smlsl`).
    MulSub,
    AbsDiff,
    /// The carry-less (polynomial) product (`pmull`).
    PolyMul,
    /// Twice the signed product, saturated to the wide lane, added to the
    /// accumulator or, `Sub`, taken from it, saturating again (`sqdmull`,
    /// `sqdmlal`, `sqdmlsl`).
    SatDoublingMul,
    SatDoublingMulSub,
}

/// The sign of the accumulator in each lane of [`Sem::FloatFma`]: added,
/// subtracted, or subtracted in the even or in the odd lanes only
/// (`vfmaddsub`, `vfmsubadd`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Addend {
    Plus,
    Minus,
    MinusEven,
    MinusOdd,
}

/// How a narrowing form fits a lane into half its width: the low bits, or
/// saturated to the signed or the unsigned range, from a signed or (`Uns`)
/// unsigned lane.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NarrowKind {
    Trunc,
    SatSigned,
    SatUns,
    SatSignedToUns,
}

/// The condition that [`Sem::Test`] asks for: no bit of `a & b` is set, no bit
/// of `!a & b` is, or neither of these holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TestFlag {
    Zero,
    Carry,
    Neither,
}

/// An instruction of the SHA extension, by its place in the hash.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShaStep {
    Sha1Msg1,
    Sha1Msg2,
    Sha1NextE,
    /// Four rounds with the function and the constant that imm8 selects.
    Sha1Rounds,
    Sha256Msg1,
    Sha256Msg2,
}

impl Sem {
    /// Whether the integer operation gives the same result with its two
    /// operands swapped, so a lowering may name either first.
    pub(crate) fn commutes(self) -> bool {
        matches!(
            self,
            Sem::Add(_)
                | Sem::MulLo(_)
                | Sem::MulHi(..)
                | Sem::Avg(_)
                | Sem::Min(..)
                | Sem::Max(..)
                | Sem::MulAddWords
                | Sem::AddSat(..)
                | Sem::SadBytes
                | Sem::And
                | Sem::Or
                | Sem::Xor
                | Sem::Nand
                | Sem::Nor
                | Sem::CmpEq(_)
                | Sem::HalvingAdd(..)
                | Sem::AbsDiff(..)
                | Sem::CmpTst(_)
        )
    }
}

/// A floating-point lane operation. MIN and MAX give the second operand
/// unless the first is strictly less (greater), a NaN or two zeros included.
/// MAXNAN and MINNAN propagate a NaN operand as arithmetic does and order
/// -0 below +0 (`fmax`, `fmin`); MAXNUM and MINNUM take the other operand
/// for a lone quiet NaN (`fmaxnm`, `fminnm`). ABSDIFF is `|a - b|`, a NaN's
/// sign cleared too (`fabd`), and MULX a product with infinity times zero 2
/// (`fmulx`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FOp {
    Add,
    Sub,
    Mul,
    Div,
    Min,
    Max,
    Sqrt,
    MaxNan,
    MinNan,
    MaxNum,
    MinNum,
    AbsDiff,
    MulX,
}

/// The direction a floating value rounds to an integral one in: to nearest
/// with ties to even or away from zero, toward +infinity, -infinity or
/// zero, or the environment's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoundTo {
    NearestEven,
    NearestAway,
    Up,
    Down,
    Zero,
    Current,
}

/// The round function of a SHA-1 hash update.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sha1F {
    Choose,
    Parity,
    Majority,
}

/// A conversion, from the low lanes of the source to the low lanes of the
/// result, the rest zero. An int32 result is 0x80000000 for a NaN or a value
/// out of range.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cvt {
    IntToSingle,
    SingleToInt {
        truncate: bool,
    },
    UIntToSingle,
    SingleToUInt {
        truncate: bool,
    },
    IntToDouble,
    DoubleToInt {
        truncate: bool,
    },
    SingleToDouble,
    /// The upper two singles.
    SingleToDoubleHigh,
    DoubleToSingle,
    /// [`Cvt::DoubleToSingle`] rounding to odd: toward zero, the low bit
    /// set when the value changed (`fcvtxn`).
    DoubleToSingleOdd,
    /// Every 8-byte integer lane to a `double`, signed when set.
    Int64ToDouble {
        signed: bool,
    },
    /// Every float lane of the width to an integer of that width, rounded
    /// in the direction, saturating, a NaN to zero: AArch64's `fcvtzs`,
    /// `fcvtns`, `fcvtau` and their kin.
    ToIntSat {
        w: u8,
        signed: bool,
        to: RoundTo,
    },
    /// Every integer lane of the width as a fixed-point value with the
    /// immediate's fraction bits, to a float of that width rounded once
    /// (`scvtf`, `ucvtf` #fbits).
    FixedToFloat {
        w: u8,
        signed: bool,
    },
    /// Every float lane of the width to a fixed-point integer with the
    /// immediate's fraction bits, toward zero, saturating (`fcvtzs`,
    /// `fcvtzu` #fbits).
    ToFixedSat {
        w: u8,
        signed: bool,
    },
    /// Every half-precision lane (`vcvtph2ps`).
    HalfToSingle,
    /// Every `float` lane to half precision, rounded as imm8 says
    /// (`vcvtps2ph`).
    SingleToHalf,
}

/// The floating-point environment a row's lanes compute in, which rounds in
/// its direction and raises its exceptions. A lane is a `double` bit
/// pattern, a `float` one widened.
pub trait FloatEnv {
    fn arith(&mut self, op: FOp, a: u64, b: u64, single: bool) -> u64;
    /// `None` when unordered. A signaling comparison raises invalid for
    /// any NaN, a quiet one for a signaling NaN.
    fn compare(&mut self, a: u64, b: u64, signaling: bool) -> Option<core::cmp::Ordering>;
    /// A `bits`-wide integer, at most 32 bits when unsigned; the integer
    /// indefinite, the signed minimum or the unsigned maximum, for a NaN or
    /// a value out of range.
    fn to_int(&mut self, a: u64, truncate: bool, bits: u32, signed: bool) -> i64;
    fn integer_to_float(&mut self, n: i64, single: bool) -> u64;
    fn to_single(&mut self, a: u64) -> u64;
    /// A `float` lane as a `double` result: a signaling NaN quieted, with
    /// invalid.
    fn widen(&mut self, a: u64) -> u64;
    /// `a * b + c` rounded once.
    fn fma(&mut self, a: u64, b: u64, c: u64, single: bool) -> u64;
    /// Whether a NaN operand a fused multiply-add negates propagates with
    /// its sign flipped, as AArch64's FPNeg does before the operation;
    /// x86-64 propagates the NaN operand unchanged.
    fn negates_nan(&self) -> bool {
        true
    }
    /// A `double` narrowed to a `float` rounding to odd: toward zero, with
    /// the low bit of an inexact result set; a NaN quieted, with invalid for
    /// a signaling one.
    fn narrow_odd(&mut self, a: u64) -> u64;
    /// `a` rounded to an integral value in direction `to`, a NaN quieted
    /// with invalid for a signaling one; inexact when `exact` and the value
    /// changed.
    fn round_to_integral(&mut self, a: u64, to: RoundTo, exact: bool) -> u64;
}

pub struct SimdOp {
    pub name: &'static str,
    /// Instruction mnemonic, resolved through the x86 assembler's tables.
    pub mnem: &'static str,
    pub form: Form,
    pub ret: Ret,
    pub sem: Sem,
    /// Width in bytes of the integer operand or result of the forms that
    /// have one (`Extract`, `Insert`, `Shift`, `RdRand`), of the lane of a
    /// masked form, and of the vector part of `Narrow`, `Widen` and `Zext`;
    /// 0 otherwise.
    pub int_width: u8,
    /// Width in bytes of the vector operands and result: 16, or 8 for an
    /// MMX form, which runs as the SSE instruction on the low half of the
    /// xmm registers, every lane of its result within that half.
    pub bytes: u8,
}

impl Sem {
    /// Whether the operation computes lane 0 of its one operand alone and
    /// keeps the other lanes (`sqrtss`).
    pub(crate) fn is_scalar(self) -> bool {
        matches!(
            self,
            Sem::Float(_, _, true) | Sem::Approx { scalar: true, .. }
        )
    }
}

impl SimdOp {
    /// Whether the instruction writes to memory that an operand points to.
    pub fn writes_memory(&self) -> bool {
        matches!(self.form, Form::Store | Form::MaskStore | Form::RdRand)
    }

    /// The stores the instruction performs, as `(operand index, bytes)`:
    /// the result through the destination address -- 16 bytes for a
    /// vector, 4 for an `int`, 8 for a `long long` -- and for `RdRand` the
    /// random value through
    /// the pointer operand as well. The store form has no destination of
    /// its own; its 16 bytes go through the pointer operand, its first.
    pub(crate) fn stores(&self) -> impl Iterator<Item = (usize, u8)> {
        // A result's own width: a narrowing or extracting row writes fewer
        // bytes than its operands hold.
        let width = if self.form.returns_vector() {
            self.ret_bytes()
        } else if matches!(self.form, Form::Store | Form::MaskStore) {
            self.bytes
        } else if self.form == Form::ToInt || self.int_width == 8 {
            self.int_width
        } else {
            4
        };
        let pointer = (self.form == Form::RdRand).then_some((1, self.int_width));
        core::iter::once((0, width)).chain(pointer)
    }
}

impl Form {
    /// Number of source operands the builtin call takes.
    pub fn arity(self) -> usize {
        match self {
            Form::V | Form::Load | Form::MoveMask | Form::RdRand | Form::ToInt | Form::Zext => 1,
            Form::Vv | Form::VI | Form::Shift | Form::Store | Form::Extract | Form::Narrow => 2,
            Form::Count | Form::FromInt | Form::Flag => 2,
            Form::VvI
            | Form::Insert
            | Form::Vvv
            | Form::CmpMask
            | Form::MaskBlend
            | Form::Widen => 3,
            Form::MaskStore => 3,
            Form::MaskLoad => 2,
            Form::VvvI => 4,
            Form::Sve(f) => match f.shape {
                SveShape::PTrue | SveShape::Count | SveShape::PFalse => 0,
                SveShape::PredReverse => 1,
                SveShape::PredPermute | SveShape::Index => 2,
                SveShape::Dup | SveShape::Reinterpret | SveShape::Reverse => 1,
                SveShape::DupLane | SveShape::Permute | SveShape::Extract | SveShape::Lanewise => 2,
                SveShape::Unary(SvePred::Merge) => 3,
                SveShape::Unary(_) => 2,
                SveShape::While { .. }
                | SveShape::Load
                | SveShape::Reduce
                | SveShape::PredNot
                | SveShape::Test(_) => 2,
                SveShape::Binary(_)
                | SveShape::Compare
                | SveShape::Store
                | SveShape::Select
                | SveShape::PredSelect
                | SveShape::PredLogic => 3,
                SveShape::Ternary(..) => 4,
            },
        }
    }

    /// Whether the form takes an opmask, which only EVEX encodes at every
    /// vector length.
    pub fn is_opmask(self) -> bool {
        matches!(
            self,
            Form::CmpMask | Form::MaskBlend | Form::MaskLoad | Form::MaskStore
        )
    }

    /// Whether the last operand must be an integer constant expression that
    /// the instruction encodes as `imm8`.
    pub fn takes_imm(self) -> bool {
        matches!(
            self,
            Form::VvI
                | Form::VI
                | Form::Extract
                | Form::Insert
                | Form::VvvI
                | Form::CmpMask
                | Form::Narrow
                | Form::Widen
        )
    }

    /// Whether the result is a vector rather than an `int`.
    pub fn returns_vector(self) -> bool {
        matches!(
            self,
            Form::Vv
                | Form::VvI
                | Form::Vvv
                | Form::VvvI
                | Form::MaskBlend
                | Form::MaskLoad
                | Form::VI
                | Form::V
                | Form::Shift
                | Form::Count
                | Form::FromInt
                | Form::Load
                | Form::Insert
                | Form::Narrow
                | Form::Widen
                | Form::Zext
        ) || matches!(self, Form::Sve(f) if f.shape.result() == Some(crate::badc_codegen::ir::LoadKind::SveVector))
    }
}

impl SimdOp {
    /// Whether the instruction has only a scalar form, which names the
    /// lane's s or d view (`frecpx`).
    pub(crate) fn scalar_only(&self) -> bool {
        matches!(self.sem, Sem::RecipExponent(_))
    }

    /// Whether the row compares its one source with zero, which the
    /// instruction names as its `#0` operand (`cmeq`, `fcmlt` #0).
    pub(crate) fn compares_with_zero(&self) -> bool {
        self.form == Form::V
            && matches!(
                self.sem,
                Sem::CmpEq(_)
                    | Sem::CmpGe(_)
                    | Sem::CmpGt(_)
                    | Sem::CmpLe(_)
                    | Sem::CmpLt(_)
                    | Sem::FloatRel(..)
            )
    }

    /// Width in bytes of vector source `i`, counted from 0 without the
    /// destination: `bytes`, `int_width` for a part, or the wide first
    /// operand of a form that adds narrow lanes to it or accumulates
    /// into it.
    pub fn arg_bytes(&self, i: usize) -> u8 {
        if let Sem::ByElement(..) = self.sem
            && i + 2 == self.form.arity()
        {
            return self.int_width;
        }
        match (self.form, self.base_sem()) {
            (Form::Widen, _) if i == 1 => self.int_width,
            (Form::Count, _) if i == 1 => 16,
            (_, Sem::Broadcast(_) | Sem::Concat) => 16,
            (
                Form::V,
                Sem::Extend(..)
                | Sem::Convert(Cvt::IntToDouble | Cvt::SingleToDouble | Cvt::HalfToSingle),
            ) if self.bytes == 32 => 16,
            (Form::Zext, _) => self.int_width,
            (_, Sem::Wide(..) | Sem::LongAcc(..)) if i == 0 => 16,
            // The table is a full register whatever the index width.
            (_, Sem::Tbl(_)) if i == 0 => 16,
            (_, Sem::Tbx(_)) if i == 1 => 16,
            _ => self.bytes,
        }
    }

    /// The operation a by-element row applies, or the row's own.
    pub fn base_sem(&self) -> Sem {
        match self.sem {
            Sem::ByElement(base, _) => *base,
            sem => sem,
        }
    }

    /// Width in bytes of a vector result.
    pub fn ret_bytes(&self) -> u8 {
        match self.ret.bytes() {
            0 if self.form == Form::Narrow => self.int_width,
            0 => self.bytes,
            n => n,
        }
    }

    /// The lane width and the register width, in bytes, of operand `i`,
    /// the destination 0 and the sources from 1, as an instruction names
    /// its arrangements.
    pub(crate) fn arrangement(&self, i: usize) -> (u8, u8) {
        let lane = self.ret.lane_bytes();
        // A reduction writes the scalar view of its lane width.
        match self.base_sem() {
            Sem::Across(op, w, ..) if i == 0 => {
                let rw = if op == AcrossOp::AddLong { 2 * w } else { w };
                return (rw, rw);
            }
            Sem::FloatAcross(_, w) if i == 0 => return (w, w),
            _ => {}
        }
        if i == 0 {
            return (lane, self.ret_bytes());
        }
        let src = match self.base_sem() {
            Sem::Long(_, w, ..) | Sem::Across(_, w, ..) | Sem::PairAddLong(w, _) => w,
            Sem::PairAddLongAcc(w, _) if i > 1 => w,
            Sem::Dot(..) | Sem::MatMul(..) if i > 1 => 1,
            Sem::Wide(_, w, ..) | Sem::LongAcc(_, w, ..) if i > 1 => w,
            Sem::Narrow(w, _) | Sem::ShrNarrow(w, ..) | Sem::NarrowHigh(w, ..) => w,
            Sem::Extend(from, ..) => from,
            Sem::Convert(Cvt::SingleToDouble | Cvt::SingleToDoubleHigh) => 4,
            Sem::Convert(Cvt::DoubleToSingle | Cvt::DoubleToSingleOdd) => 8,
            _ => lane,
        };
        (src, self.arg_bytes(i - 1))
    }
}

// Value semantics over the 16-byte little-endian operand images.

fn lane(v: &[u8; 16], width: u8, i: usize) -> u64 {
    let off = i * width as usize;
    let mut x = 0u64;
    for k in 0..width as usize {
        x |= (v[off + k] as u64) << (8 * k);
    }
    x
}

fn set_lane(v: &mut [u8; 16], width: u8, i: usize, x: u64) {
    let off = i * width as usize;
    for k in 0..width as usize {
        v[off + k] = (x >> (8 * k)) as u8;
    }
}

/// Every lane of the width holding `x`.
fn splat(width: u8, x: i64) -> [u8; 16] {
    let mut o = [0u8; 16];
    for i in 0..16 / width as usize {
        set_lane(&mut o, width, i, x as u64 & mask(width));
    }
    o
}

fn mask(width: u8) -> u64 {
    if width >= 8 {
        u64::MAX
    } else {
        (1u64 << (8 * width as u32)) - 1
    }
}

/// Lane `i`, sign-extended from its width.
fn slane(v: &[u8; 16], width: u8, i: usize) -> i64 {
    let bits = 8 * width as u32;
    let x = lane(v, width, i);
    if bits >= 64 {
        x as i64
    } else {
        (x << (64 - bits)) as i64 >> (64 - bits)
    }
}

/// AES S-box (FIPS-197 figure 7).
#[rustfmt::skip]
const SBOX: [u8; 256] = [
    0x63,0x7c,0x77,0x7b,0xf2,0x6b,0x6f,0xc5,0x30,0x01,0x67,0x2b,0xfe,0xd7,0xab,0x76,
    0xca,0x82,0xc9,0x7d,0xfa,0x59,0x47,0xf0,0xad,0xd4,0xa2,0xaf,0x9c,0xa4,0x72,0xc0,
    0xb7,0xfd,0x93,0x26,0x36,0x3f,0xf7,0xcc,0x34,0xa5,0xe5,0xf1,0x71,0xd8,0x31,0x15,
    0x04,0xc7,0x23,0xc3,0x18,0x96,0x05,0x9a,0x07,0x12,0x80,0xe2,0xeb,0x27,0xb2,0x75,
    0x09,0x83,0x2c,0x1a,0x1b,0x6e,0x5a,0xa0,0x52,0x3b,0xd6,0xb3,0x29,0xe3,0x2f,0x84,
    0x53,0xd1,0x00,0xed,0x20,0xfc,0xb1,0x5b,0x6a,0xcb,0xbe,0x39,0x4a,0x4c,0x58,0xcf,
    0xd0,0xef,0xaa,0xfb,0x43,0x4d,0x33,0x85,0x45,0xf9,0x02,0x7f,0x50,0x3c,0x9f,0xa8,
    0x51,0xa3,0x40,0x8f,0x92,0x9d,0x38,0xf5,0xbc,0xb6,0xda,0x21,0x10,0xff,0xf3,0xd2,
    0xcd,0x0c,0x13,0xec,0x5f,0x97,0x44,0x17,0xc4,0xa7,0x7e,0x3d,0x64,0x5d,0x19,0x73,
    0x60,0x81,0x4f,0xdc,0x22,0x2a,0x90,0x88,0x46,0xee,0xb8,0x14,0xde,0x5e,0x0b,0xdb,
    0xe0,0x32,0x3a,0x0a,0x49,0x06,0x24,0x5c,0xc2,0xd3,0xac,0x62,0x91,0x95,0xe4,0x79,
    0xe7,0xc8,0x37,0x6d,0x8d,0xd5,0x4e,0xa9,0x6c,0x56,0xf4,0xea,0x65,0x7a,0xae,0x08,
    0xba,0x78,0x25,0x2e,0x1c,0xa6,0xb4,0xc6,0xe8,0xdd,0x74,0x1f,0x4b,0xbd,0x8b,0x8a,
    0x70,0x3e,0xb5,0x66,0x48,0x03,0xf6,0x0e,0x61,0x35,0x57,0xb9,0x86,0xc1,0x1d,0x9e,
    0xe1,0xf8,0x98,0x11,0x69,0xd9,0x8e,0x94,0x9b,0x1e,0x87,0xe9,0xce,0x55,0x28,0xdf,
    0x8c,0xa1,0x89,0x0d,0xbf,0xe6,0x42,0x68,0x41,0x99,0x2d,0x0f,0xb0,0x54,0xbb,0x16,
];

const fn inverse_sbox() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[SBOX[i] as usize] = i as u8;
        i += 1;
    }
    t
}

const INV_SBOX: [u8; 256] = inverse_sbox();

/// Multiply in GF(2^8) modulo the AES polynomial x^8 + x^4 + x^3 + x + 1.
fn gmul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    while b != 0 {
        if b & 1 != 0 {
            r ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1b;
        }
        b >>= 1;
    }
    r
}

/// The AES state is column-major: byte `4*c + r` is row `r` of column `c`.
fn shift_rows(s: &[u8; 16]) -> [u8; 16] {
    let mut o = [0u8; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[4 * c + r] = s[4 * ((c + r) % 4) + r];
        }
    }
    o
}

fn inv_shift_rows(s: &[u8; 16]) -> [u8; 16] {
    let mut o = [0u8; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[4 * ((c + r) % 4) + r] = s[4 * c + r];
        }
    }
    o
}

fn sub_bytes(s: &[u8; 16]) -> [u8; 16] {
    let mut o = [0u8; 16];
    for i in 0..16 {
        o[i] = SBOX[s[i] as usize];
    }
    o
}

fn inv_sub_bytes(s: &[u8; 16]) -> [u8; 16] {
    let mut o = [0u8; 16];
    for i in 0..16 {
        o[i] = INV_SBOX[s[i] as usize];
    }
    o
}

fn mix_columns(s: &[u8; 16], m: [[u8; 4]; 4]) -> [u8; 16] {
    let mut o = [0u8; 16];
    for c in 0..4 {
        for r in 0..4 {
            let mut acc = 0u8;
            for k in 0..4 {
                acc ^= gmul(m[r][k], s[4 * c + k]);
            }
            o[4 * c + r] = acc;
        }
    }
    o
}

const MIX: [[u8; 4]; 4] = [[2, 3, 1, 1], [1, 2, 3, 1], [1, 1, 2, 3], [3, 1, 1, 2]];

const INV_MIX: [[u8; 4]; 4] = [
    [14, 11, 13, 9],
    [9, 14, 11, 13],
    [13, 9, 14, 11],
    [11, 13, 9, 14],
];

fn xor16(a: &[u8; 16], b: &[u8; 16]) -> [u8; 16] {
    let mut o = [0u8; 16];
    for i in 0..16 {
        o[i] = a[i] ^ b[i];
    }
    o
}

fn rot_word(x: u32) -> u32 {
    x.rotate_right(8)
}

fn sub_word(x: u32) -> u32 {
    let b = x.to_le_bytes();
    u32::from_le_bytes([
        SBOX[b[0] as usize],
        SBOX[b[1] as usize],
        SBOX[b[2] as usize],
        SBOX[b[3] as usize],
    ])
}

/// Carry-less multiply of two 64-bit operands into 128 bits.
fn clmul(a: u64, b: u64) -> (u64, u64) {
    let mut lo = 0u64;
    let mut hi = 0u64;
    for i in 0..64 {
        if (b >> i) & 1 != 0 {
            lo ^= a << i;
            if i > 0 {
                hi ^= a >> (64 - i);
            }
        }
    }
    (lo, hi)
}

/// Evaluate one 128-bit-result builtin. `imm` is the encoded immediate (0
/// for the forms that take none) and `count` the shift count in the units
/// the instruction takes: bits for the lane shifts, bytes for the
/// whole-register pair.
/// Lane `i` of `a` and of `b`, signed or unsigned, widened so a sum or a
/// difference of two 64-bit lanes is exact.
fn wide_lanes(a: &[u8; 16], b: &[u8; 16], w: u8, i: usize, signed: bool) -> (i128, i128) {
    if signed {
        (i128::from(slane(a, w, i)), i128::from(slane(b, w, i)))
    } else {
        (i128::from(lane(a, w, i)), i128::from(lane(b, w, i)))
    }
}

/// A by-element row's operation and its last vector operand `last` with
/// the lane `imm` names in every lane, and no immediate left; any other
/// row's own.
pub fn by_element(sem: Sem, last: &[u8; 16], imm: u8) -> (Sem, [u8; 16], u8) {
    match sem {
        Sem::ByElement(base, w) => (*base, splat(w, lane(last, w, usize::from(imm)) as i64), 0),
        _ => (sem, *last, imm),
    }
}

/// Whether `sem` computes in a floating-point environment, whose rounding
/// direction and exception flags at run time its result depends on.
pub fn floating(sem: Sem) -> bool {
    struct Probe;
    impl FloatEnv for Probe {
        fn arith(&mut self, _: FOp, a: u64, _: u64, _: bool) -> u64 {
            a
        }
        fn compare(&mut self, _: u64, _: u64, _: bool) -> Option<core::cmp::Ordering> {
            None
        }
        fn to_int(&mut self, _: u64, _: bool, _: u32, _: bool) -> i64 {
            0
        }
        fn integer_to_float(&mut self, _: i64, _: bool) -> u64 {
            0
        }
        fn to_single(&mut self, a: u64) -> u64 {
            a
        }
        fn widen(&mut self, a: u64) -> u64 {
            a
        }
        fn fma(&mut self, a: u64, _: u64, _: u64, _: bool) -> u64 {
            a
        }
        fn narrow_odd(&mut self, a: u64) -> u64 {
            a
        }
        fn round_to_integral(&mut self, a: u64, _: RoundTo, _: bool) -> u64 {
            a
        }
    }
    let z = [0u8; 16];
    eval_float(&mut Probe, sem, &z, &z, 0).is_some()
        || eval_float_acc(&mut Probe, sem, (&z, &z, &z), 16).is_some()
        || eval_to_int(&mut Probe, sem, &z, 32).is_some()
}

/// The value of row `op` over the 16-byte constants `args` -- two for a
/// binary form, one for a unary form or a shift by `imm` -- as the
/// interpreter computes it; `None` for another form or width, or a row that
/// computes in a floating-point environment.
pub(crate) fn eval_constant(op: u32, imm: Option<u8>, args: &[[u8; 16]]) -> Option<[u8; 16]> {
    let row = get(op);
    if row.bytes != 16 || row.ret_bytes() != 16 || floating(row.base_sem()) {
        return None;
    }
    let imm8 = imm.unwrap_or(0);
    match (row.form, args) {
        (Form::Vv | Form::VvI, [a, b]) => {
            let (sem, b, imm8) = by_element(row.sem, b, imm8);
            Some(eval(sem, a, &b, imm8, 0))
        }
        (Form::V | Form::VI, [a]) => Some(eval(row.sem, a, &[0; 16], imm8, 0)),
        (Form::Shift, [a]) if imm.is_some() => Some(eval(row.sem, a, &[0; 16], 0, u64::from(imm8))),
        _ => None,
    }
}

/// The integer value of row `op`, a lane extract or a byte sign mask, over
/// the 16-byte constant `a`, as the interpreter computes it; `None` for
/// another form or width.
pub(crate) fn eval_constant_int(op: u32, imm: Option<u8>, a: &[u8; 16]) -> Option<i64> {
    let row = get(op);
    match (row.form, row.bytes) {
        (Form::Extract, 16) => Some(eval_extract(a, row.int_width, imm.unwrap_or(0)) as i64),
        (Form::MoveMask, 16) if !matches!(row.sem, Sem::SignBits(_)) => {
            Some(eval_movemask(a) as i64)
        }
        _ => None,
    }
}

/// [`eval`] over 8-byte operands, the low halves of `a` and `b`. A pairwise
/// form reads the two operands as one: its result is the 16-byte form's
/// over `a` and `b` side by side.
pub fn eval64(sem: Sem, a: &[u8; 16], b: &[u8; 16], imm: u8, count: u64) -> [u8; 16] {
    let pairwise = matches!(
        sem,
        Sem::HAdd(..) | Sem::HSub(..) | Sem::PairMax(..) | Sem::PairMin(..)
    );
    let mut o = if pairwise {
        let mut ab = *a;
        ab[8..].copy_from_slice(&b[..8]);
        eval(sem, &ab, &[0u8; 16], imm, count)
    } else {
        eval(sem, a, b, imm, count)
    };
    o[8..].fill(0);
    o
}

/// A form that accumulates into its first operand: `acc` combined with
/// the lane-wise result of `a` and `b` ([`Sem::MulAcc`], [`Sem::MulSub`],
/// [`Sem::AbsDiffAcc`], [`Sem::BitSelect`], [`Sem::LongAcc`]); `None` for
/// another semantics.
pub fn eval_acc(sem: Sem, acc: &[u8; 16], a: &[u8; 16], b: &[u8; 16]) -> Option<[u8; 16]> {
    let (w, part) = match sem {
        Sem::MulAcc(w) | Sem::MulSub(w) => (w, eval(Sem::MulLo(w), a, b, 0, 0)),
        Sem::AbsDiffAcc(w, signed) => (w, eval(Sem::AbsDiff(w, signed), a, b, 0, 0)),
        Sem::LongAcc(op, w, signed, high) => {
            let part_op = match op {
                LongOp::MulSub => LongOp::Mul,
                LongOp::SatDoublingMulSub => LongOp::SatDoublingMul,
                _ => op,
            };
            let part = eval(Sem::Long(part_op, w, signed, high), a, b, 0, 0);
            let combine = match op {
                LongOp::MulSub => Sem::Sub(2 * w),
                LongOp::SatDoublingMul => Sem::AddSat(2 * w, true),
                LongOp::SatDoublingMulSub => Sem::SubSat(2 * w, true),
                _ => Sem::Add(2 * w),
            };
            return Some(eval(combine, acc, &part, 0, 0));
        }
        Sem::Dot(sa, sb) | Sem::MatMul(sa, sb) => {
            let byte = |v: &[u8; 16], k: usize, signed: bool| match signed {
                true => i64::from(v[k] as i8),
                false => i64::from(v[k]),
            };
            let mut o = [0u8; 16];
            for i in 0..4 {
                // A dot product pairs the lane's own bytes; a matrix lane
                // pairs a row of the first operand with one of the second.
                let (ra, rb) = match sem {
                    Sem::Dot(..) => (4 * i, 4 * i),
                    _ => (8 * (i / 2), 8 * (i % 2)),
                };
                let n = if matches!(sem, Sem::Dot(..)) { 4 } else { 8 };
                let sum: i64 = (0..n)
                    .map(|k| byte(a, ra + k, sa) * byte(b, rb + k, sb))
                    .sum();
                let x = (lane(acc, 4, i) as i64).wrapping_add(sum);
                set_lane(&mut o, 4, i, x as u64 & mask(4));
            }
            return Some(o);
        }
        Sem::SatRoundingDoublingMulAcc(w, sub) => {
            let bits = 8 * u32::from(w);
            let max = (1i128 << (bits - 1)) - 1;
            let mut o = [0u8; 16];
            for i in 0..16 / w as usize {
                let p = 2 * i128::from(slane(a, w, i)) * i128::from(slane(b, w, i));
                let c = i128::from(slane(acc, w, i)) << bits;
                let r = (if sub { c - p } else { c + p }) + (1 << (bits - 1));
                set_lane(
                    &mut o,
                    w,
                    i,
                    (r >> bits).clamp(-max - 1, max) as u64 & mask(w),
                );
            }
            return Some(o);
        }
        Sem::BlendVar(w) => {
            let mut o = [0u8; 16];
            blend_var(w, (acc, a, b), &mut o);
            return Some(o);
        }
        Sem::BitSelect => {
            let mut o = [0u8; 16];
            for i in 0..16 {
                o[i] = (acc[i] & a[i]) | (!acc[i] & b[i]);
            }
            return Some(o);
        }
        Sem::Sha1Hash(f) => return Some(sha1_hash(acc, lane(a, 4, 0) as u32, b, f)),
        Sem::Sha512Hash(part1) => return Some(sha512_hash(acc, a, b, part1)),
        Sem::Sha512Su1 => {
            let sigma1 = |x: u64| x.rotate_right(19) ^ x.rotate_right(61) ^ x >> 6;
            let mut o = [0u8; 16];
            for e in 0..2 {
                let x = lane(acc, 8, e)
                    .wrapping_add(sigma1(lane(a, 8, e)))
                    .wrapping_add(lane(b, 8, e));
                set_lane(&mut o, 8, e, x);
            }
            return Some(o);
        }
        Sem::Sha1Su0 => {
            let w = |v: &[u8; 16], i: usize| lane(v, 4, i) as u32;
            let mut o = [0u8; 16];
            for e in 0..4 {
                let t = if e < 2 { w(acc, e + 2) } else { w(a, e - 2) };
                set_lane(&mut o, 4, e, u64::from(t ^ w(acc, e) ^ w(b, e)));
            }
            return Some(o);
        }
        Sem::Sha256Hash(part1) => {
            return Some(match part1 {
                true => sha256_hash(acc, a, b, true),
                false => sha256_hash(a, acc, b, false),
            });
        }
        Sem::Sha256Su1 => {
            let w = |v: &[u8; 16], i: usize| lane(v, 4, i) as u32;
            let sigma1 = |x: u32| x.rotate_right(17) ^ x.rotate_right(19) ^ x >> 10;
            let t0 = |e: usize| if e < 3 { w(a, e + 1) } else { w(b, 0) };
            let mut r = [0u32; 4];
            for e in 0..4 {
                let t1 = if e < 2 { w(b, e + 2) } else { r[e - 2] };
                r[e] = sigma1(t1).wrapping_add(w(acc, e)).wrapping_add(t0(e));
            }
            let mut o = [0u8; 16];
            r.iter()
                .enumerate()
                .for_each(|(e, &x)| set_lane(&mut o, 4, e, u64::from(x)));
            return Some(o);
        }
        Sem::Eor3 | Sem::Bcax => {
            let mut o = [0u8; 16];
            for i in 0..16 {
                o[i] = match sem {
                    Sem::Eor3 => acc[i] ^ a[i] ^ b[i],
                    _ => acc[i] ^ (a[i] & !b[i]),
                };
            }
            return Some(o);
        }
        Sem::Tbx(bytes) => {
            let mut o = [0u8; 16];
            for i in 0..usize::from(bytes) {
                o[i] = a.get(usize::from(b[i])).copied().unwrap_or(acc[i]);
            }
            return Some(o);
        }
        _ => return None,
    };
    let combine = if matches!(sem, Sem::MulSub(_)) {
        Sem::Sub(w)
    } else {
        Sem::Add(w)
    };
    Some(eval(combine, acc, &part, 0, 0))
}

pub fn eval(sem: Sem, a: &[u8; 16], b: &[u8; 16], imm: u8, count: u64) -> [u8; 16] {
    let mut o = [0u8; 16];
    match sem {
        Sem::Add(w) => {
            for i in 0..16 / w as usize {
                let x = lane(a, w, i).wrapping_add(lane(b, w, i)) & mask(w);
                set_lane(&mut o, w, i, x);
            }
        }
        Sem::Sub(w) => {
            for i in 0..16 / w as usize {
                let x = lane(a, w, i).wrapping_sub(lane(b, w, i)) & mask(w);
                set_lane(&mut o, w, i, x);
            }
        }
        Sem::MulLo(w) => {
            for i in 0..16 / w as usize {
                let x = lane(a, w, i).wrapping_mul(lane(b, w, i)) & mask(w);
                set_lane(&mut o, w, i, x);
            }
        }
        Sem::PolyMul(w) => {
            for i in 0..16 / w as usize {
                let (x, y) = (lane(a, w, i), lane(b, w, i));
                let p = (0..8 * w)
                    .filter(|k| y >> k & 1 != 0)
                    .fold(0, |p, k| p ^ x << k);
                set_lane(&mut o, w, i, p & mask(w));
            }
        }
        Sem::MulHi(w, signed) => {
            for i in 0..16 / w as usize {
                let x = match signed {
                    true => (i128::from(slane(a, w, i)) * i128::from(slane(b, w, i))) as u128,
                    false => u128::from(lane(a, w, i)) * u128::from(lane(b, w, i)),
                };
                set_lane(&mut o, w, i, (x >> (8 * w as u32)) as u64 & mask(w));
            }
        }
        Sem::Avg(w) => {
            for i in 0..16 / w as usize {
                let sum = u128::from(lane(a, w, i)) + u128::from(lane(b, w, i)) + 1;
                set_lane(&mut o, w, i, (sum >> 1) as u64);
            }
        }
        Sem::HalvingAdd(w, signed, round) => {
            for i in 0..16 / w as usize {
                let (x, y) = wide_lanes(a, b, w, i, signed);
                set_lane(
                    &mut o,
                    w,
                    i,
                    ((x + y + i128::from(round)) >> 1) as u64 & mask(w),
                );
            }
        }
        Sem::HalvingSub(w, signed) => {
            for i in 0..16 / w as usize {
                let (x, y) = wide_lanes(a, b, w, i, signed);
                set_lane(&mut o, w, i, ((x - y) >> 1) as u64 & mask(w));
            }
        }
        Sem::AbsDiff(w, signed) => {
            for i in 0..16 / w as usize {
                let (x, y) = wide_lanes(a, b, w, i, signed);
                set_lane(&mut o, w, i, (x - y).unsigned_abs() as u64 & mask(w));
            }
        }
        Sem::BitClear => {
            for i in 0..16 {
                o[i] = a[i] & !b[i];
            }
        }
        Sem::OrNot => {
            for i in 0..16 {
                o[i] = a[i] | !b[i];
            }
        }
        Sem::Nand => {
            for i in 0..16 {
                o[i] = !(a[i] & b[i]);
            }
        }
        Sem::Nor => {
            for i in 0..16 {
                o[i] = !(a[i] | b[i]);
            }
        }
        Sem::CmpGe(w)
        | Sem::CmpHi(w)
        | Sem::CmpHs(w)
        | Sem::CmpTst(w)
        | Sem::CmpLe(w)
        | Sem::CmpLt(w) => {
            for i in 0..16 / w as usize {
                let (x, y) = (lane(a, w, i), lane(b, w, i));
                let holds = match sem {
                    Sem::CmpGe(_) => slane(a, w, i) >= slane(b, w, i),
                    Sem::CmpLe(_) => slane(a, w, i) <= slane(b, w, i),
                    Sem::CmpLt(_) => slane(a, w, i) < slane(b, w, i),
                    Sem::CmpHi(_) => x > y,
                    Sem::CmpHs(_) => x >= y,
                    _ => x & y != 0,
                };
                set_lane(&mut o, w, i, if holds { mask(w) } else { 0 });
            }
        }
        Sem::Div(w, signed) => {
            for i in 0..16 / w as usize {
                let q = match (lane(b, w, i), signed) {
                    (0, _) => 0,
                    (_, true) => slane(a, w, i).wrapping_div(slane(b, w, i)) as u64,
                    (y, false) => lane(a, w, i) / y,
                };
                set_lane(&mut o, w, i, q & mask(w));
            }
        }
        Sem::Min(w, signed) | Sem::Max(w, signed) => {
            for i in 0..16 / w as usize {
                let less = if signed {
                    slane(a, w, i) < slane(b, w, i)
                } else {
                    lane(a, w, i) < lane(b, w, i)
                };
                let first = less == matches!(sem, Sem::Min(..));
                set_lane(&mut o, w, i, lane(if first { a } else { b }, w, i));
            }
        }
        Sem::MulAddWords => {
            for i in 0..4 {
                let lo = slane(a, 2, 2 * i) * slane(b, 2, 2 * i);
                let hi = slane(a, 2, 2 * i + 1) * slane(b, 2, 2 * i + 1);
                set_lane(&mut o, 4, i, (lo + hi) as u64 & mask(4));
            }
        }
        Sem::MulAddBytes => {
            for i in 0..8 {
                let p = |k: usize| a[k] as i64 * b[k] as i8 as i64;
                let s = (p(2 * i) + p(2 * i + 1)).clamp(-0x8000, 0x7fff);
                set_lane(&mut o, 2, i, s as u64 & mask(2));
            }
        }
        Sem::AddSat(w, signed) | Sem::SubSat(w, signed) => {
            let bits = 8 * w as u32;
            let (lo, hi) = if signed {
                (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
            } else {
                (0, (1i128 << bits) - 1)
            };
            for i in 0..16 / w as usize {
                let (x, y) = wide_lanes(a, b, w, i, signed);
                let r = if matches!(sem, Sem::AddSat(..)) {
                    x + y
                } else {
                    x - y
                };
                set_lane(&mut o, w, i, r.clamp(lo, hi) as u64 & mask(w));
            }
        }
        Sem::SadBytes => {
            for q in 0..2 {
                let s: u64 = (0..8)
                    .map(|k| a[8 * q + k].abs_diff(b[8 * q + k]) as u64)
                    .sum();
                set_lane(&mut o, 8, q, s);
            }
        }
        Sem::And => {
            for i in 0..16 {
                o[i] = a[i] & b[i];
            }
        }
        Sem::AndNot => {
            for i in 0..16 {
                o[i] = !a[i] & b[i];
            }
        }
        Sem::Or => {
            for i in 0..16 {
                o[i] = a[i] | b[i];
            }
        }
        Sem::Xor => o = xor16(a, b),
        Sem::CmpEq(w) => {
            for i in 0..16 / w as usize {
                let eq = lane(a, w, i) == lane(b, w, i);
                set_lane(&mut o, w, i, if eq { mask(w) } else { 0 });
            }
        }
        Sem::CmpNe(w) => {
            for i in 0..16 / w as usize {
                let ne = lane(a, w, i) != lane(b, w, i);
                set_lane(&mut o, w, i, if ne { mask(w) } else { 0 });
            }
        }
        Sem::CmpGt(w) => {
            for i in 0..16 / w as usize {
                let gt = slane(a, w, i) > slane(b, w, i);
                set_lane(&mut o, w, i, if gt { mask(w) } else { 0 });
            }
        }
        Sem::Shl(..)
        | Sem::Shr(..)
        | Sem::Sar(..)
        | Sem::ShlVar(..)
        | Sem::ShrVar(..)
        | Sem::SarVar(..) => return eval_shift(sem, a, b, count),
        Sem::InsertPs
        | Sem::MinPos
        | Sem::MpSad
        | Sem::PermilVar(..)
        | Sem::ShlBytes
        | Sem::ShrBytes
        | Sem::PackSigned(..)
        | Sem::PackUnsigned(..)
        | Sem::UnpackLo(..)
        | Sem::UnpackHi(..)
        | Sem::ShufD
        | Sem::ShufHi
        | Sem::ShufLo
        | Sem::ShufB => return eval_shuffle(sem, a, b, imm, count),
        Sem::ShufPs
        | Sem::PermilImm
        | Sem::DupPair(..)
        | Sem::Broadcast(_)
        | Sem::Low(_)
        | Sem::Sha(_)
        | Sem::GfMul
        | Sem::GfAffine(_) => o = x86::eval(sem, a, b, imm).unwrap_or(o),
        Sem::Abs(w) => {
            for i in 0..16 / w as usize {
                set_lane(&mut o, w, i, slane(a, w, i).unsigned_abs() & mask(w));
            }
        }
        Sem::Sign(w) => {
            for i in 0..16 / w as usize {
                let x = match slane(b, w, i).signum() {
                    -1 => slane(a, w, i).wrapping_neg(),
                    0 => 0,
                    _ => slane(a, w, i),
                };
                set_lane(&mut o, w, i, x as u64 & mask(w));
            }
        }
        Sem::HAdd(w, sat) | Sem::HSub(w, sat) => {
            let bits = 8 * w as u32;
            let pairs = 8 / w as usize;
            for i in 0..2 * pairs {
                let src = if i < pairs { a } else { b };
                let k = 2 * (i % pairs);
                let (x, y) = (
                    i128::from(slane(src, w, k)),
                    i128::from(slane(src, w, k + 1)),
                );
                let mut r = if matches!(sem, Sem::HAdd(..)) {
                    x + y
                } else {
                    x - y
                };
                if sat {
                    r = r.clamp(-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1);
                }
                set_lane(&mut o, w, i, r as u64 & mask(w));
            }
        }
        Sem::PairMax(w, signed) | Sem::PairMin(w, signed) => {
            let pairs = 8 / w as usize;
            for i in 0..2 * pairs {
                let src = if i < pairs { a } else { b };
                let k = 2 * (i % pairs);
                let less = if signed {
                    slane(src, w, k) < slane(src, w, k + 1)
                } else {
                    lane(src, w, k) < lane(src, w, k + 1)
                };
                let first = less == matches!(sem, Sem::PairMin(..));
                set_lane(&mut o, w, i, lane(src, w, if first { k } else { k + 1 }));
            }
        }
        Sem::Neg(w) | Sem::NegSat(w) | Sem::AbsSat(w) => {
            let bits = 8 * w as u32;
            let (lo, hi) = (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1);
            for i in 0..16 / w as usize {
                let x = i128::from(slane(a, w, i));
                let r = match sem {
                    Sem::Neg(_) => -x,
                    Sem::NegSat(_) => (-x).clamp(lo, hi),
                    _ => x.abs().clamp(lo, hi),
                };
                set_lane(&mut o, w, i, r as u64 & mask(w));
            }
        }
        Sem::Clz(w) | Sem::Cls(w) => {
            let bits = 8 * u32::from(w);
            for i in 0..16 / w as usize {
                let x = lane(a, w, i) << (64 - bits);
                let n = match sem {
                    Sem::Clz(_) => x.leading_zeros().min(bits),
                    // The bits after the sign that equal it: bit `k` of
                    // `x ^ x << 1` compares bits `k` and `k - 1`, and the
                    // set bit past the lane stops the count at its end.
                    _ => ((x ^ (x << 1)) | (1u64 << (64 - bits))).leading_zeros(),
                };
                set_lane(&mut o, w, i, u64::from(n));
            }
        }
        Sem::PopCnt(w) => {
            for i in 0..16 / w as usize {
                set_lane(&mut o, w, i, u64::from(lane(a, w, i).count_ones()));
            }
        }
        // A 64-bit polynomial product fills the 128-bit result.
        Sem::Long(..)
        | Sem::Wide(..)
        | Sem::ShlReg(..)
        | Sem::Across(..)
        | Sem::PairAddLong(..)
        | Sem::ShrRound(..)
        | Sem::ShlSat(..)
        | Sem::ShlSatU(..)
        | Sem::PairAddLongAcc(..)
        | Sem::ShrNarrow(..)
        | Sem::Tbl(..)
        | Sem::ShrAcc(..)
        | Sem::ShiftInsert(..)
        | Sem::DupLane(..)
        | Sem::Ext(..)
        | Sem::Perm(..)
        | Sem::Rev(..)
        | Sem::Narrow(..) => return eval_lane_shape(sem, a, b, imm, count),
        Sem::FAbs(w) | Sem::FNeg(w) => {
            let sign = 1u64 << (8 * u32::from(w) - 1);
            for i in 0..16 / w as usize {
                let x = lane(a, w, i);
                let r = if matches!(sem, Sem::FAbs(_)) {
                    x & !sign
                } else {
                    x ^ sign
                };
                set_lane(&mut o, w, i, r);
            }
        }
        Sem::Not => {
            for i in 0..16 {
                o[i] = !a[i];
            }
        }
        Sem::MulHrs => {
            for i in 0..8 {
                let p = slane(a, 2, i) * slane(b, 2, i);
                set_lane(&mut o, 2, i, (((p >> 14) + 1) >> 1) as u64 & mask(2));
            }
        }
        Sem::AlignR => {
            let n = imm as usize;
            for (i, byte) in o.iter_mut().enumerate() {
                *byte = match i + n {
                    k if k < 16 => b[k],
                    k if k < 32 => a[k - 16],
                    _ => 0,
                };
            }
        }
        Sem::ShufPd => {
            set_lane(&mut o, 8, 0, lane(a, 8, (imm & 1) as usize));
            set_lane(&mut o, 8, 1, lane(b, 8, ((imm >> 1) & 1) as usize));
        }
        Sem::ClMul
        | Sem::AesEnc
        | Sem::AesEncLast
        | Sem::AesDec
        | Sem::AesDecLast
        | Sem::AesImc
        | Sem::AesRound(..)
        | Sem::AesMix
        | Sem::Sha512Su0
        | Sem::Sha1Su1
        | Sem::Sha256Su0
        | Sem::Rax1
        | Sem::Xar
        | Sem::AesKeygen => return eval_crypto(sem, a, b, imm),
        Sem::MulEven(signed) => {
            for i in 0..2 {
                let x = if signed {
                    (slane(a, 4, 2 * i) * slane(b, 4, 2 * i)) as u64
                } else {
                    lane(a, 4, 2 * i) * lane(b, 4, 2 * i)
                };
                set_lane(&mut o, 8, i, x);
            }
        }
        Sem::Extend(from, to, signed, high) => {
            let base = if high { 8 / from as usize } else { 0 };
            for i in 0..16 / to as usize {
                let x = if signed {
                    slane(a, from, base + i) as u64
                } else {
                    lane(a, from, base + i)
                };
                set_lane(&mut o, to, i, x << count.min(63) & mask(to));
            }
        }
        Sem::Blend(w) => {
            for i in 0..16 / w as usize {
                let src = if imm >> i & 1 != 0 { b } else { a };
                set_lane(&mut o, w, i, lane(src, w, i));
            }
        }
        Sem::Move | Sem::Rand => o = *a,
        Sem::SatDoublingMulHigh(w, round) => {
            let bits = 8 * u32::from(w);
            let max = (1i128 << (bits - 1)) - 1;
            for i in 0..16 / w as usize {
                let p = 2 * i128::from(slane(a, w, i)) * i128::from(slane(b, w, i));
                let r = (p + if round { 1 << (bits - 1) } else { 0 }) >> bits;
                set_lane(&mut o, w, i, r.clamp(-max - 1, max) as u64 & mask(w));
            }
        }
        Sem::NarrowHigh(w, sub, round) => {
            let half = 4 * u32::from(w);
            for i in 0..16 / w as usize {
                let (x, y) = (lane(a, w, i), lane(b, w, i));
                let s = if sub {
                    x.wrapping_sub(y)
                } else {
                    x.wrapping_add(y)
                };
                let s = s.wrapping_add(if round { 1 << (half - 1) } else { 0 }) & mask(w);
                set_lane(&mut o, w / 2, i, s >> half);
            }
        }
        Sem::SatAccMixed(w, signed_acc) => {
            let bits = 8 * u32::from(w);
            for i in 0..16 / w as usize {
                let (x, y) = match signed_acc {
                    true => (i128::from(slane(a, w, i)), i128::from(lane(b, w, i))),
                    false => (i128::from(lane(a, w, i)), i128::from(slane(b, w, i))),
                };
                let (low, high) = match signed_acc {
                    true => (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1),
                    false => (0, (1i128 << bits) - 1),
                };
                set_lane(&mut o, w, i, (x + y).clamp(low, high) as u64 & mask(w));
            }
        }
        Sem::BitReverse => {
            for i in 0..16 {
                o[i] = a[i].reverse_bits();
            }
        }
        Sem::FractionEstimate(w, sqrt) => {
            for i in 0..16 / usize::from(w) {
                let x = lane(a, w, i);
                let r = match (x >> (31 - u32::from(sqrt)), sqrt) {
                    (0, _) => 0xFFFF_FFFF,
                    (_, false) => u64::from(recip_estimate(x >> 23)) << 23,
                    (_, true) => u64::from(rsqrt_estimate(x >> 23)) << 23,
                };
                set_lane(&mut o, w, i, r);
            }
        }
        // `eval_float` computes these in a floating-point environment,
        // `eval_acc` the accumulating forms, and `eval_wide` the
        // permutations across a 32-byte vector.
        Sem::Float(..) | Sem::FloatCmp(..) | Sem::Convert(_) | Sem::ToInt(..) => {}
        Sem::MulAcc(_) | Sem::MulSub(_) | Sem::AbsDiffAcc(..) | Sem::BitSelect | Sem::Tbx(_) => {}
        Sem::BlendVar(_) | Sem::RoundImm(..) | Sem::DotFloat(_) => {}
        Sem::Eor3 | Sem::Bcax | Sem::Sha256Hash(_) | Sem::Sha256Su1 => {}
        Sem::Sha1Hash(_) | Sem::Sha1Su0 | Sem::Sha512Hash(_) | Sem::Sha512Su1 => {}
        Sem::FloatRel(..) | Sem::FloatFma(..) | Sem::LongAcc(..) => {}
        Sem::Estimate(..) | Sem::Step(..) | Sem::FloatPair(..) | Sem::FloatAcross(..) => {}
        Sem::RoundInt(..) | Sem::RoundIntN(..) | Sem::SatRoundingDoublingMulAcc(..) => {}
        Sem::ByElement(..) | Sem::Dot(..) | Sem::MatMul(..) | Sem::FloatAbsRel(..) => {}
        Sem::RecipExponent(_) => {}
        Sem::AddSub(_) | Sem::Approx { .. } | Sem::ConvertLow(_) | Sem::FloatFmaLow(..) => {}
        // `x86` has these for forms of their own.
        Sem::FromInt(_) | Sem::SignBits(_) | Sem::Test(..) | Sem::Concat => {}
        Sem::Perm4x64
        | Sem::PermVar32
        | Sem::Perm2x128
        | Sem::ShufLanes128
        | Sem::DotBytes(_)
        | Sem::DotWords(_)
        | Sem::TernLog
        | Sem::CmpPred(..) => {}
    }
    o
}

/// The shifts of [`eval`]: by an immediate or `count`, and by a vector of counts.
fn eval_shift(sem: Sem, a: &[u8; 16], b: &[u8; 16], count: u64) -> [u8; 16] {
    let mut o = [0u8; 16];
    match sem {
        Sem::Shl(w) => {
            for i in 0..16 / w as usize {
                let x = if count >= 8 * w as u64 {
                    0
                } else {
                    (lane(a, w, i) << count) & mask(w)
                };
                set_lane(&mut o, w, i, x);
            }
        }
        Sem::Shr(w) => {
            for i in 0..16 / w as usize {
                let x = if count >= 8 * w as u64 {
                    0
                } else {
                    lane(a, w, i) >> count
                };
                set_lane(&mut o, w, i, x);
            }
        }
        Sem::Sar(w) => {
            let n = count.min(8 * w as u64 - 1) as u32;
            for i in 0..16 / w as usize {
                let x = (slane(a, w, i) >> n) as u64 & mask(w);
                set_lane(&mut o, w, i, x);
            }
        }
        Sem::ShlVar(w) | Sem::ShrVar(w) | Sem::SarVar(w) => {
            let bits = 8 * u64::from(w);
            for i in 0..16 / w as usize {
                let n = lane(b, w, i);
                let x = match sem {
                    Sem::ShlVar(_) if n < bits => lane(a, w, i) << n & mask(w),
                    Sem::ShrVar(_) if n < bits => lane(a, w, i) >> n,
                    Sem::SarVar(_) => (slane(a, w, i) >> n.min(bits - 1)) as u64 & mask(w),
                    _ => 0,
                };
                set_lane(&mut o, w, i, x);
            }
        }
        _ => unreachable!("eval_shift takes its own operations"),
    }
    o
}

/// The element moves and byte shuffles of [`eval`]: inserts, packs, unpacks, and
/// the shuffles by immediate and by control vector.
fn eval_shuffle(sem: Sem, a: &[u8; 16], b: &[u8; 16], imm: u8, count: u64) -> [u8; 16] {
    let mut o = [0u8; 16];
    match sem {
        Sem::InsertPs => {
            o = *a;
            set_lane(
                &mut o,
                4,
                usize::from(imm >> 4 & 3),
                lane(b, 4, usize::from(imm >> 6)),
            );
            for i in 0..4 {
                if imm >> i & 1 != 0 {
                    set_lane(&mut o, 4, i, 0);
                }
            }
        }
        Sem::MinPos => {
            let k = (0..8).min_by_key(|&i| (lane(a, 2, i), i)).unwrap_or(0);
            set_lane(&mut o, 2, 0, lane(a, 2, k));
            set_lane(&mut o, 2, 1, k as u64);
        }
        Sem::MpSad => {
            let (xo, yo) = (4 * usize::from(imm >> 2 & 1), 4 * usize::from(imm & 3));
            for i in 0..8 {
                let sum: u64 = (0..4)
                    .map(|k| u64::from(a[xo + i + k].abs_diff(b[yo + k])))
                    .sum();
                set_lane(&mut o, 2, i, sum);
            }
        }
        Sem::PermilVar(w) => {
            for i in 0..16 / w as usize {
                let k = match w {
                    4 => lane(b, 4, i) & 3,
                    _ => lane(b, 8, i) >> 1 & 1,
                };
                set_lane(&mut o, w, i, lane(a, w, k as usize));
            }
        }
        Sem::ShlBytes => {
            let n = (count as usize).min(16);
            o[n..].copy_from_slice(&a[..16 - n]);
        }
        Sem::ShrBytes => {
            let n = (count as usize).min(16);
            o[..16 - n].copy_from_slice(&a[n..]);
        }
        Sem::PackSigned(w) | Sem::PackUnsigned(w) => {
            let half = w / 2;
            let bits = 8 * half as u32;
            let (lo, hi) = if matches!(sem, Sem::PackSigned(_)) {
                (-(1i64 << (bits - 1)), (1i64 << (bits - 1)) - 1)
            } else {
                (0, (1i64 << bits) - 1)
            };
            let lanes = 16 / w as usize;
            for i in 0..lanes {
                let x = slane(a, w, i).clamp(lo, hi);
                set_lane(&mut o, half, i, x as u64 & mask(half));
                let y = slane(b, w, i).clamp(lo, hi);
                set_lane(&mut o, half, lanes + i, y as u64 & mask(half));
            }
        }
        Sem::UnpackLo(w) | Sem::UnpackHi(w) => {
            let lanes = 16 / w as usize;
            let base = if matches!(sem, Sem::UnpackHi(_)) {
                lanes / 2
            } else {
                0
            };
            for i in 0..lanes / 2 {
                set_lane(&mut o, w, 2 * i, lane(a, w, base + i));
                set_lane(&mut o, w, 2 * i + 1, lane(b, w, base + i));
            }
        }
        Sem::ShufD => {
            for i in 0..4 {
                let sel = ((imm >> (2 * i)) & 3) as usize;
                set_lane(&mut o, 4, i, lane(a, 4, sel));
            }
        }
        Sem::ShufHi => {
            for i in 0..4 {
                set_lane(&mut o, 2, i, lane(a, 2, i));
            }
            for i in 0..4 {
                let sel = ((imm >> (2 * i)) & 3) as usize;
                set_lane(&mut o, 2, 4 + i, lane(a, 2, 4 + sel));
            }
        }
        Sem::ShufLo => {
            for i in 0..4 {
                let sel = ((imm >> (2 * i)) & 3) as usize;
                set_lane(&mut o, 2, i, lane(a, 2, sel));
            }
            for i in 4..8 {
                set_lane(&mut o, 2, i, lane(a, 2, i));
            }
        }
        Sem::ShufB => {
            for i in 0..16 {
                o[i] = if b[i] & 0x80 != 0 {
                    0
                } else {
                    a[(b[i] & 0x0f) as usize]
                };
            }
        }
        _ => unreachable!("eval_shuffle takes its own operations"),
    }
    o
}

/// The lane-shaping operations of [`eval`]: lengthening and widening, shifts by
/// register, across-lane reductions, pairwise sums, narrowing, and the table
/// and permute forms.
fn eval_lane_shape(sem: Sem, a: &[u8; 16], b: &[u8; 16], imm: u8, count: u64) -> [u8; 16] {
    let mut o = [0u8; 16];
    match sem {
        Sem::Long(LongOp::PolyMul, 8, _, high) => {
            let (lo, hi) = clmul(lane(a, 8, high as usize), lane(b, 8, high as usize));
            set_lane(&mut o, 8, 0, lo);
            set_lane(&mut o, 8, 1, hi);
        }
        Sem::Long(op, w, signed, high) | Sem::Wide(op, w, signed, high) => {
            let base = if high { 8 / w as usize } else { 0 };
            let get = |v: &[u8; 16], i: usize| match signed {
                true => i128::from(slane(v, w, i)),
                false => i128::from(lane(v, w, i)),
            };
            for i in 0..8 / w as usize {
                let x = match sem {
                    Sem::Wide(..) if signed => i128::from(slane(a, 2 * w, i)),
                    Sem::Wide(..) => i128::from(lane(a, 2 * w, i)),
                    _ => get(a, base + i),
                };
                let y = get(b, base + i);
                let r = match op {
                    LongOp::Add => x + y,
                    LongOp::Sub => x - y,
                    LongOp::Mul | LongOp::MulSub => x * y,
                    LongOp::AbsDiff => (x - y).abs(),
                    LongOp::PolyMul => i128::from(clmul(x as u64, y as u64).0),
                    LongOp::SatDoublingMul | LongOp::SatDoublingMulSub => {
                        let max = (1i128 << (16 * u32::from(w) - 1)) - 1;
                        (2 * x * y).clamp(-max - 1, max)
                    }
                };
                set_lane(&mut o, 2 * w, i, r as u64 & mask(2 * w));
            }
        }
        Sem::ShlReg(w, signed, round, sat) => {
            let bits = 8 * i32::from(w);
            let (lo, hi) = match signed {
                true => (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1),
                false => (0, (1i128 << bits) - 1),
            };
            for i in 0..16 / w as usize {
                let x = match signed {
                    true => i128::from(slane(a, w, i)),
                    false => i128::from(lane(a, w, i)),
                };
                let s = i32::from(lane(b, w, i) as u8 as i8);
                // A left shift at or past the width keeps no bit of `x`, and
                // the saturating form saturates a nonzero one.
                let r = match s {
                    0.. if s >= bits && sat && x != 0 => {
                        if x < 0 {
                            lo - 1
                        } else {
                            hi + 1
                        }
                    }
                    0.. if s >= bits => 0,
                    0.. => x << s,
                    _ => {
                        let n = (-s).min(127);
                        let bias = if round { 1i128 << (n - 1) } else { 0 };
                        (x + bias) >> n
                    }
                };
                let r = if sat { r.clamp(lo, hi) } else { r };
                set_lane(&mut o, w, i, r as u64 & mask(w));
            }
        }
        Sem::Across(op, w, signed, bytes) => {
            let get = |i: usize| match signed {
                true => i128::from(slane(a, w, i)),
                false => i128::from(lane(a, w, i)),
            };
            let lanes = (0..usize::from(bytes / w)).map(get);
            let r = match op {
                AcrossOp::Add | AcrossOp::AddLong => lanes.sum(),
                AcrossOp::Max => lanes.max().unwrap_or(0),
                AcrossOp::Min => lanes.min().unwrap_or(0),
                AcrossOp::And => lanes.fold(-1, |x, y| x & y),
                AcrossOp::Or => lanes.fold(0, |x, y| x | y),
                AcrossOp::Xor => lanes.fold(0, |x, y| x ^ y),
            };
            let rw = if op == AcrossOp::AddLong { 2 * w } else { w };
            set_lane(&mut o, rw, 0, r as u64 & mask(rw));
        }
        Sem::PairAddLong(w, signed) => {
            for i in 0..8 / w as usize {
                let (x, y) = match signed {
                    true => (slane(a, w, 2 * i) as i128, slane(a, w, 2 * i + 1) as i128),
                    false => (lane(a, w, 2 * i) as i128, lane(a, w, 2 * i + 1) as i128),
                };
                set_lane(&mut o, 2 * w, i, (x + y) as u64 & mask(2 * w));
            }
        }
        // The shift forms carry their count in `count`.
        Sem::ShrRound(w, signed) => {
            let n = count.min(64) as i64;
            o = eval(Sem::ShlReg(w, signed, true, false), a, &splat(w, -n), 0, 0);
        }
        Sem::ShlSat(w, signed) => {
            let n = count.min(64) as i64;
            o = eval(Sem::ShlReg(w, signed, false, true), a, &splat(w, n), 0, 0);
        }
        Sem::ShlSatU(w) => {
            let umax = (1i128 << (8 * w)) - 1;
            for i in 0..16 / w as usize {
                let x = (i128::from(slane(a, w, i)) << count.min(64)).clamp(0, umax);
                set_lane(&mut o, w, i, x as u64);
            }
        }
        Sem::PairAddLongAcc(w, signed) => {
            let sums = eval(Sem::PairAddLong(w, signed), b, &[0; 16], 0, 0);
            o = eval(Sem::Add(2 * w), a, &sums, 0, 0);
        }
        Sem::ShrNarrow(w, round, kind) => {
            let (n, bits) = (count.min(64) as u32, 4 * u32::from(w));
            let signed = matches!(kind, NarrowKind::SatSigned | NarrowKind::SatSignedToUns);
            for i in 0..16 / w as usize {
                let x = match signed {
                    true => i128::from(slane(a, w, i)),
                    false => i128::from(lane(a, w, i)),
                };
                let r = (x + if round && n > 0 { 1 << (n - 1) } else { 0 }) >> n;
                let v = match kind {
                    NarrowKind::Trunc => r,
                    NarrowKind::SatSigned => r.clamp(-(1 << (bits - 1)), (1 << (bits - 1)) - 1),
                    NarrowKind::SatUns => r.min((1 << bits) - 1),
                    NarrowKind::SatSignedToUns => r.clamp(0, (1 << bits) - 1),
                };
                set_lane(&mut o, w / 2, i, v as u64 & mask(w / 2));
            }
        }
        Sem::Tbl(bytes) => {
            for i in 0..usize::from(bytes) {
                o[i] = a.get(usize::from(b[i])).copied().unwrap_or(0);
            }
        }
        Sem::ShrAcc(w, signed, round) => {
            let n = i64::from(imm);
            let part = eval(Sem::ShlReg(w, signed, round, false), b, &splat(w, -n), 0, 0);
            o = eval(Sem::Add(w), a, &part, 0, 0);
        }
        Sem::ShiftInsert(w, left) => {
            let n = u32::from(imm);
            let shift = |x: u64| match left {
                true => x.checked_shl(n).unwrap_or(0),
                false => x.checked_shr(n).unwrap_or(0),
            };
            let kept = !shift(mask(w)) & mask(w);
            for i in 0..16 / w as usize {
                let x = shift(lane(b, w, i)) & mask(w) | lane(a, w, i) & kept;
                set_lane(&mut o, w, i, x);
            }
        }
        Sem::DupLane(w) => {
            let x = lane(a, w, usize::from(imm));
            for i in 0..16 / w as usize {
                set_lane(&mut o, w, i, x);
            }
        }
        Sem::Ext(bytes) => {
            let (n, at) = (usize::from(bytes), usize::from(imm));
            for (i, byte) in o.iter_mut().take(n).enumerate() {
                *byte = match i + at {
                    k if k < n => a[k],
                    k if k < 2 * n => b[k - n],
                    _ => 0,
                };
            }
        }
        Sem::Perm(op, w, second, bytes) => {
            let (n, h) = (usize::from(bytes / w), usize::from(second));
            for i in 0..n {
                let (src, k) = match op {
                    PermOp::Zip => (if i % 2 == 0 { a } else { b }, i / 2 + h * n / 2),
                    PermOp::Uzp => match 2 * i + h {
                        j if j < n => (a, j),
                        j => (b, j - n),
                    },
                    PermOp::Trn => (if i % 2 == 0 { a } else { b }, (i & !1) + h),
                };
                set_lane(&mut o, w, i, lane(src, w, k));
            }
        }
        Sem::Rev(w, group) => {
            let per = usize::from(group / w);
            for i in 0..16 / w as usize {
                let base = i - i % per;
                set_lane(&mut o, w, i, lane(a, w, base + per - 1 - i % per));
            }
        }
        Sem::Narrow(w, kind) => {
            let h = w / 2;
            let bits = 8 * u32::from(h);
            for i in 0..16 / w as usize {
                let (s, u) = (i128::from(slane(a, w, i)), i128::from(lane(a, w, i)));
                let (smin, smax, umax) = (
                    -(1i128 << (bits - 1)),
                    (1i128 << (bits - 1)) - 1,
                    (1i128 << bits) - 1,
                );
                let r = match kind {
                    NarrowKind::Trunc => u,
                    NarrowKind::SatSigned => s.clamp(smin, smax),
                    NarrowKind::SatUns => u.min(umax),
                    NarrowKind::SatSignedToUns => s.clamp(0, umax),
                };
                set_lane(&mut o, h, i, r as u64 & mask(h));
            }
        }
        _ => unreachable!("eval_lane_shape takes its own operations"),
    }
    o
}

/// The carry-less multiply and the AES, SHA and SHA-3 rounds of [`eval`].
fn eval_crypto(sem: Sem, a: &[u8; 16], b: &[u8; 16], imm: u8) -> [u8; 16] {
    let mut o = [0u8; 16];
    match sem {
        Sem::ClMul => {
            let x = lane(a, 8, ((imm & 1) != 0) as usize);
            let y = lane(b, 8, ((imm & 0x10) != 0) as usize);
            let (lo, hi) = clmul(x, y);
            set_lane(&mut o, 8, 0, lo);
            set_lane(&mut o, 8, 1, hi);
        }
        Sem::AesEnc => {
            let s = mix_columns(&sub_bytes(&shift_rows(a)), MIX);
            o = xor16(&s, b);
        }
        Sem::AesEncLast => {
            let s = sub_bytes(&shift_rows(a));
            o = xor16(&s, b);
        }
        Sem::AesDec => {
            let s = mix_columns(&inv_sub_bytes(&inv_shift_rows(a)), INV_MIX);
            o = xor16(&s, b);
        }
        Sem::AesDecLast => {
            let s = inv_sub_bytes(&inv_shift_rows(a));
            o = xor16(&s, b);
        }
        Sem::AesImc => o = mix_columns(a, INV_MIX),
        Sem::AesRound(decrypt) => {
            let x = xor16(a, b);
            o = match decrypt {
                false => sub_bytes(&shift_rows(&x)),
                true => inv_sub_bytes(&inv_shift_rows(&x)),
            };
        }
        Sem::AesMix => o = mix_columns(a, MIX),
        Sem::Sha512Su0 => {
            let sigma0 = |x: u64| x.rotate_right(1) ^ x.rotate_right(8) ^ x >> 7;
            set_lane(
                &mut o,
                8,
                0,
                lane(a, 8, 0).wrapping_add(sigma0(lane(a, 8, 1))),
            );
            set_lane(
                &mut o,
                8,
                1,
                lane(a, 8, 1).wrapping_add(sigma0(lane(b, 8, 0))),
            );
        }
        Sem::Sha1Su1 => {
            let w = |v: &[u8; 16], i: usize| lane(v, 4, i) as u32;
            let t: [u32; 4] =
                core::array::from_fn(|i| w(a, i) ^ if i < 3 { w(b, i + 1) } else { 0 });
            for e in 0..4 {
                let mut x = t[e].rotate_left(1);
                if e == 3 {
                    x ^= t[0].rotate_left(2);
                }
                set_lane(&mut o, 4, e, u64::from(x));
            }
        }
        Sem::Sha256Su0 => {
            let w = |v: &[u8; 16], i: usize| lane(v, 4, i) as u32;
            for e in 0..4 {
                let t = if e < 3 { w(a, e + 1) } else { w(b, 0) };
                let x = t.rotate_right(7) ^ t.rotate_right(18) ^ t >> 3;
                set_lane(&mut o, 4, e, u64::from(x.wrapping_add(w(a, e))));
            }
        }
        Sem::Rax1 | Sem::Xar => {
            for i in 0..2 {
                let x = match sem {
                    Sem::Rax1 => lane(a, 8, i) ^ lane(b, 8, i).rotate_left(1),
                    _ => (lane(a, 8, i) ^ lane(b, 8, i)).rotate_right(u32::from(imm) & 63),
                };
                set_lane(&mut o, 8, i, x);
            }
        }
        Sem::AesKeygen => {
            let x1 = lane(a, 4, 1) as u32;
            let x3 = lane(a, 4, 3) as u32;
            set_lane(&mut o, 4, 0, sub_word(x1) as u64);
            set_lane(&mut o, 4, 1, (rot_word(sub_word(x1)) ^ imm as u32) as u64);
            set_lane(&mut o, 4, 2, sub_word(x3) as u64);
            set_lane(&mut o, 4, 3, (rot_word(sub_word(x3)) ^ imm as u32) as u64);
        }
        _ => unreachable!("eval_crypto takes its own operations"),
    }
    o
}

/// `Form::CmpMask`: bit `i` set where lane `i` of width `w` satisfies the
/// predicate between `a` and `b`, over the first `n` bytes.
pub fn eval_cmp_mask(sem: Sem, a: &[u8; 64], b: &[u8; 64], imm: u8, n: usize) -> u64 {
    let Sem::CmpPred(w, signed) = sem else {
        return 0;
    };
    let wd = usize::from(w);
    let mut m = 0u64;
    for i in 0..n / wd {
        let get = |v: &[u8; 64]| {
            let mut x = [0u8; 8];
            x[..wd].copy_from_slice(&v[i * wd..i * wd + wd]);
            let u = u64::from_le_bytes(x);
            if signed {
                let sh = 64 - 8 * u32::from(w);
                i128::from((u << sh) as i64 >> sh)
            } else {
                i128::from(u)
            }
        };
        let (x, y) = (get(a), get(b));
        let holds = match imm & 7 {
            0 => x == y,
            1 => x < y,
            2 => x <= y,
            3 => false,
            4 => x != y,
            5 => x >= y,
            6 => x > y,
            _ => true,
        };
        m |= u64::from(holds) << i;
    }
    m
}

/// A 32- or 64-byte form over the first `n` bytes: a permutation across the
/// 128-bit lanes or an operation of three sources over the whole vectors,
/// any other operation on each 16 bytes. `a` and `b` are the first two
/// operands (the data and indices of `vpermd`), `c` the third.
pub fn eval_wide(
    sem: Sem,
    (a, b, c): (&[u8; 64], &[u8; 64], &[u8; 64]),
    imm: u8,
    count: u64,
    n: usize,
) -> [u8; 64] {
    let mut o = [0u8; 64];
    let part = |v: &[u8; 64], k: usize| -> [u8; 16] { v[k..k + 16].try_into().unwrap() };
    let dword =
        |v: &[u8; 64], i: usize| i32::from_le_bytes(v[4 * i..4 * i + 4].try_into().unwrap());
    match sem {
        Sem::Perm4x64 => {
            for h in (0..n).step_by(32) {
                for i in 0..4 {
                    let s = h + 8 * usize::from(imm >> (2 * i) & 3);
                    o[h + 8 * i..h + 8 * i + 8].copy_from_slice(&a[s..s + 8]);
                }
            }
        }
        Sem::PermVar32 => {
            for i in 0..n / 4 {
                let s = (b[4 * i] as usize) % (n / 4);
                o[4 * i..4 * i + 4].copy_from_slice(&a[4 * s..4 * s + 4]);
            }
        }
        Sem::Concat => {
            o[..16].copy_from_slice(&a[..16]);
            o[16..32].copy_from_slice(&b[..16]);
        }
        Sem::Perm2x128 => {
            for h in 0..2 {
                let sel = imm >> (4 * h) & 0xF;
                if sel & 8 == 0 {
                    let src = if sel & 2 == 0 { a } else { b };
                    let k = 16 * usize::from(sel & 1);
                    o[16 * h..16 * h + 16].copy_from_slice(&src[k..k + 16]);
                }
            }
        }
        Sem::ShufLanes128 => {
            let lanes = n / 16;
            for i in 0..lanes {
                let src = if i < lanes / 2 { a } else { b };
                let k = 16 * (usize::from(imm >> (2 * i) & 3) % lanes);
                o[16 * i..16 * i + 16].copy_from_slice(&src[k..k + 16]);
            }
        }
        Sem::DotBytes(sat) | Sem::DotWords(sat) => {
            for i in 0..n / 4 {
                let mut sum = i64::from(dword(a, i));
                for j in 0..4 {
                    let k = 4 * i + j;
                    sum += match sem {
                        Sem::DotBytes(_) => i64::from(b[k]) * i64::from(c[k] as i8),
                        _ if j % 2 == 0 => {
                            let w = |v: &[u8; 64]| i64::from(i16::from_le_bytes([v[k], v[k + 1]]));
                            w(b) * w(c)
                        }
                        _ => 0,
                    };
                }
                let r = if sat {
                    sum.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
                } else {
                    sum as i32
                };
                o[4 * i..4 * i + 4].copy_from_slice(&r.to_le_bytes());
            }
        }
        Sem::Blend(w) => {
            for i in 0..n / usize::from(w) {
                let src = if imm >> (i % 8) & 1 != 0 { b } else { a };
                let k = i * usize::from(w);
                o[k..k + usize::from(w)].copy_from_slice(&src[k..k + usize::from(w)]);
            }
        }
        Sem::BlendVar(w) => blend_var(w, (&a[..n], &b[..n], &c[..n]), &mut o[..n]),
        Sem::TernLog => {
            for k in 0..n {
                for bit in 0..8 {
                    let idx = (a[k] >> bit & 1) << 2 | (b[k] >> bit & 1) << 1 | (c[k] >> bit & 1);
                    o[k] |= (imm >> idx & 1) << bit;
                }
            }
        }
        _ => {
            // Each part has immediate bits of its own in some.
            let own = match sem {
                Sem::ShufPd | Sem::PermilImm => 2,
                Sem::MpSad => 3,
                _ => 0,
            };
            for (i, k) in (0..n).step_by(16).enumerate() {
                let imm = imm >> (own * i);
                o[k..k + 16].copy_from_slice(&eval(sem, &part(a, k), &part(b, k), imm, count));
            }
        }
    }
    o
}

/// [`Sem::BlendVar`] over the `w`-byte lanes of `a`, `b` and the mask `m`.
fn blend_var(w: u8, (a, b, m): (&[u8], &[u8], &[u8]), o: &mut [u8]) {
    for k in (0..o.len()).step_by(usize::from(w)) {
        let src = if m[k + usize::from(w) - 1] & 0x80 != 0 {
            b
        } else {
            a
        };
        o[k..k + usize::from(w)].copy_from_slice(&src[k..k + usize::from(w)]);
    }
}

/// The Arm ARM's `SHA512H` (`part1`) and `SHA512H2` over the accumulator
/// `w` and the operands `x` and `y`, each a 64-bit lane pair.
fn sha512_hash(w: &[u8; 16], x: &[u8; 16], y: &[u8; 16], part1: bool) -> [u8; 16] {
    let l = |v: &[u8; 16], i: usize| lane(v, 8, i);
    let (x0, x1, y0, y1) = (l(x, 0), l(x, 1), l(y, 0), l(y, 1));
    let (lo, hi) = if part1 {
        let sigma1 = |v: u64| v.rotate_right(14) ^ v.rotate_right(18) ^ v.rotate_right(41);
        let hi = ((y1 & x0) ^ (!y1 & x1))
            .wrapping_add(sigma1(y1))
            .wrapping_add(l(w, 1));
        let t = hi.wrapping_add(y0);
        let lo = ((t & y1) ^ (!t & x0))
            .wrapping_add(sigma1(t))
            .wrapping_add(l(w, 0));
        (lo, hi)
    } else {
        let sigma0 = |v: u64| v.rotate_right(28) ^ v.rotate_right(34) ^ v.rotate_right(39);
        let hi = ((x0 & y1) ^ (x0 & y0) ^ (y1 & y0))
            .wrapping_add(sigma0(y0))
            .wrapping_add(l(w, 1));
        let lo = ((hi & y0) ^ (hi & y1) ^ (y1 & y0))
            .wrapping_add(sigma0(hi))
            .wrapping_add(l(w, 0));
        (lo, hi)
    };
    let mut o = [0u8; 16];
    set_lane(&mut o, 8, 0, lo);
    set_lane(&mut o, 8, 1, hi);
    o
}

/// Four SHA-1 rounds over the state `x` (`abcd`) and `y` (`e`) with the
/// schedule words of `w` and round function `f`, as the Arm ARM's
/// `SHA1C` / `SHA1P` / `SHA1M`: the state after them.
fn sha1_hash(x: &[u8; 16], mut y: u32, w: &[u8; 16], f: Sha1F) -> [u8; 16] {
    let word = |v: &[u8; 16], i: usize| lane(v, 4, i) as u32;
    let mut x: [u32; 4] = core::array::from_fn(|i| word(x, i));
    for e in 0..4 {
        let (b, c, d) = (x[1], x[2], x[3]);
        let t = match f {
            Sha1F::Choose => ((c ^ d) & b) ^ d,
            Sha1F::Parity => b ^ c ^ d,
            Sha1F::Majority => (b & c) | ((b | c) & d),
        };
        y = y
            .wrapping_add(x[0].rotate_left(5))
            .wrapping_add(t)
            .wrapping_add(word(w, e));
        x[1] = x[1].rotate_left(30);
        // The 160-bit y:x rotated left by one word.
        (x, y) = ([y, x[0], x[1], x[2]], x[3]);
    }
    let mut o = [0u8; 16];
    x.iter()
        .enumerate()
        .for_each(|(e, &v)| set_lane(&mut o, 4, e, u64::from(v)));
    o
}

/// Four SHA-256 rounds over state halves `x` (`abcd`) and `y` (`efgh`) with
/// the schedule words of `w`, as the Arm ARM's `SHA256hash`: `x` after
/// them when `part1`, else `y`.
fn sha256_hash(x: &[u8; 16], y: &[u8; 16], w: &[u8; 16], part1: bool) -> [u8; 16] {
    let word = |v: &[u8; 16], i: usize| lane(v, 4, i) as u32;
    let mut x: [u32; 4] = core::array::from_fn(|i| word(x, i));
    let mut y: [u32; 4] = core::array::from_fn(|i| word(y, i));
    for e in 0..4 {
        let chs = ((y[1] ^ y[2]) & y[0]) ^ y[2];
        let maj = (x[0] & x[1]) | ((x[0] | x[1]) & x[2]);
        let s1 = y[0].rotate_right(6) ^ y[0].rotate_right(11) ^ y[0].rotate_right(25);
        let s0 = x[0].rotate_right(2) ^ x[0].rotate_right(13) ^ x[0].rotate_right(22);
        let t = y[3]
            .wrapping_add(s1)
            .wrapping_add(chs)
            .wrapping_add(word(w, e));
        x[3] = t.wrapping_add(x[3]);
        y[3] = t.wrapping_add(s0).wrapping_add(maj);
        // The 256-bit y:x rotated left by one word.
        (x, y) = ([y[3], x[0], x[1], x[2]], [x[3], y[0], y[1], y[2]]);
    }
    let mut o = [0u8; 16];
    let r = if part1 { x } else { y };
    r.iter()
        .enumerate()
        .for_each(|(e, &v)| set_lane(&mut o, 4, e, u64::from(v)));
    o
}

/// An 8-byte integer lane as a `double` in `env`, rounded once: an
/// unsigned value from 2^63 up halves with its low bit kept sticky and
/// doubles back.
fn int64_to_double(env: &mut impl FloatEnv, n: u64, signed: bool) -> u64 {
    if signed || n >> 63 == 0 {
        return env.integer_to_float(n as i64, false);
    }
    let half = env.integer_to_float((n >> 1 | n & 1) as i64, false);
    env.arith(FOp::Add, half, half, false)
}

/// A `double` bit pattern to a `bits`-wide integer in `env`, rounded in
/// direction `to`, saturating to the range and a NaN to zero, as AArch64
/// converts: invalid for both, else inexact for a changed value.
fn saturate_to_int(env: &mut impl FloatEnv, a: u64, bits: u32, signed: bool, to: RoundTo) -> u64 {
    let r = match to {
        RoundTo::Zero => a,
        _ => env.round_to_integral(a, to, false),
    };
    let x = f64::from_bits(r);
    let half = (1u64 << (bits - 1)) as f64;
    let (low, high) = match signed {
        true => (-half, half),
        false => (0.0, 2.0 * half),
    };
    // Truncation keeps what lies above `low - 1`; a NaN fails every bound.
    if !(x < high && (x > low - 1.0 || x == low)) {
        // The environment's conversion of a NaN raises invalid.
        env.to_int(0x7FF8_0000_0000_0000, true, 32, true);
        return match () {
            _ if x.is_nan() => 0,
            _ if x > 0.0 && signed => (1 << (bits - 1)) - 1,
            _ if x > 0.0 => u64::MAX,
            _ if signed => 1 << (bits - 1),
            _ => 0,
        };
    }
    if r != a {
        env.round_to_integral(a, to, true);
    }
    if !signed && bits == 64 && x >= half {
        let d = env.arith(FOp::Sub, r, half.to_bits(), false);
        return env.to_int(d, true, 64, true) as u64 | 1 << 63;
    }
    env.to_int(r, true, if signed { bits } else { 64 }, true) as u64
}

/// The Arm ARM's RecipEstimate: the reciprocal of `a / 512`, `a` in
/// 256..512, in units of 1/256, rounded.
fn recip_estimate(a: u64) -> u32 {
    let b = (1 << 19) / (2 * a as u32 + 1);
    b.div_ceil(2)
}

/// The Arm ARM's RecipSqrtEstimate: the reciprocal square root of `a / 512`
/// (`a` in 128..256) or of `a / 256` with its low bit dropped (`a` in
/// 256..512), in units of 1/256, rounded.
fn rsqrt_estimate(a: u64) -> u32 {
    let a = if a < 256 {
        2 * a + 1
    } else {
        2 * ((a & !1) + 1)
    };
    let mut b = 512u64;
    while a * (b + 1) * (b + 1) < 1 << 28 {
        b += 1;
    }
    b.div_ceil(2) as u32
}

/// FPRecipEstimate, or FPRSqrtEstimate when `sqrt` (Arm ARM, FPCR.AH and FZ
/// clear), of the `w`-byte lane `x`, a `double` bit pattern, in `env`. A
/// NaN, a zero, an infinity, a negative square root operand and an operand
/// whose reciprocal overflows give what `1 / x` and `sqrt(x)` give, flags
/// included; the others take the 8-bit tables.
fn estimate(env: &mut impl FloatEnv, x: u64, w: u8, sqrt: bool) -> u64 {
    let single = w == 4;
    let bits = if single && !is_nan(x) {
        u64::from((f64::from_bits(x) as f32).to_bits())
    } else {
        x
    };
    let (frac_bits, exp_mask, top) = if single {
        (23, 0xFF, 31)
    } else {
        (52, 0x7FF, 63)
    };
    let sign = bits >> top;
    let mut exp = (bits >> frac_bits & exp_mask) as i64;
    // The fraction widened to 52 bits.
    let mut frac = (bits & ((1 << frac_bits) - 1)) << (52 - frac_bits);
    let one = 1f64.to_bits();
    let tiny = (bits & !(1 << top)) < 1 << (frac_bits - 2);
    if is_nan(x) {
        return env.widen(x);
    }
    if exp == exp_mask as i64 || frac == 0 && exp == 0 || sqrt && sign == 1 || !sqrt && tiny {
        return match sqrt {
            true if sign == 1 && x << 1 != 0 => env.arith(FOp::Sqrt, x, 0, single),
            true if exp == exp_mask as i64 => 0,
            _ => env.arith(FOp::Div, one, x, single),
        };
    }
    const MASK52: u64 = (1 << 52) - 1;
    let (scaled, rexp) = if sqrt {
        if exp == 0 {
            while frac >> 51 == 0 {
                frac = frac << 1 & MASK52;
                exp -= 1;
            }
            frac = frac << 1 & MASK52;
        }
        let scaled = match exp & 1 {
            0 => 256 | frac >> 44,
            _ => 128 | frac >> 45,
        };
        (
            rsqrt_estimate(scaled),
            ((if single { 380 } else { 3068 }) - exp) / 2,
        )
    } else {
        if exp == 0 {
            let shift = if frac >> 51 == 0 { 2 } else { 1 };
            exp -= shift - 1;
            frac = frac << shift & MASK52;
        }
        (
            recip_estimate(256 | frac >> 44),
            (if single { 253 } else { 2045 }) - exp,
        )
    };
    let mut frac = u64::from(scaled & 0xFF) << 44;
    let mut rexp = rexp;
    if rexp == 0 {
        frac = 1 << 51 | frac >> 1;
    } else if rexp == -1 {
        frac = 1 << 50 | frac >> 2;
        rexp = 0;
    }
    let r = sign << top | (rexp as u64) << frac_bits | frac >> (52 - frac_bits);
    match single {
        true => f64::from(f32::from_bits(r as u32)).to_bits(),
        false => r,
    }
}

/// FPRecipStepFused, or FPRSqrtStepFused when `sqrt`: `2 - a * b` or
/// `(3 - a * b) / 2` of the `double` bit patterns `a` and `b`, rounded once
/// in `env`. A NaN operand propagates with the first one negated, and
/// infinity times zero gives 2 or 1.5.
fn step(env: &mut impl FloatEnv, a: u64, b: u64, single: bool, sqrt: bool) -> u64 {
    let neg = a ^ 1 << 63;
    let inf = |x: u64| x << 1 == 0xFFE0_0000_0000_0000;
    let zero = |x: u64| x << 1 == 0;
    if !is_nan(a) && !is_nan(b) && (inf(a) && zero(b) || zero(a) && inf(b)) {
        return if sqrt { 1.5f64 } else { 2.0 }.to_bits();
    }
    if !sqrt || is_nan(a) || is_nan(b) {
        return env.fma(neg, b, 2f64.to_bits(), single);
    }
    // Halving the factor of the larger exponent is exact, so the sum rounds
    // once; with both tiny the product only nudges 3, halved exactly after.
    let half = |x: u64| (f64::from_bits(x) * 0.5).to_bits();
    let ea = (a >> 52 & 0x7FF).max(b >> 52 & 0x7FF);
    if ea > 1 {
        let (p, q) = if a >> 52 & 0x7FF == ea {
            (half(neg), b)
        } else {
            (neg, half(b))
        };
        return env.fma(p, q, 1.5f64.to_bits(), single);
    }
    let r = env.fma(neg, b, 3f64.to_bits(), single);
    env.arith(FOp::Mul, r, 0.5f64.to_bits(), single)
}

/// Lane `i` of width 4 or 8 as a `double` bit pattern; a NaN keeps its
/// payload and whether it signals.
fn flane(v: &[u8; 16], width: u8, i: usize) -> u64 {
    let x = lane(v, width, i);
    match width {
        4 if x & 0x7F80_0000 == 0x7F80_0000 && x & 0x7F_FFFF != 0 => {
            (x & 0x8000_0000) << 32 | 0x7FF0_0000_0000_0000 | (x & 0x7F_FFFF) << 29
        }
        4 => f64::from(f32::from_bits(x as u32)).to_bits(),
        _ => x,
    }
}

fn set_flane(v: &mut [u8; 16], width: u8, i: usize, x: u64) {
    match width {
        4 => set_lane(v, 4, i, u64::from((f64::from_bits(x) as f32).to_bits())),
        _ => set_lane(v, 8, i, x),
    }
}

/// `Form::ToInt`: the low lane converted, in `env`; `None` for another
/// semantics.
pub fn eval_to_int(env: &mut impl FloatEnv, sem: Sem, a: &[u8; 16], bits: u32) -> Option<i64> {
    match sem {
        Sem::ToInt(w, truncate) => Some(env.to_int(flane(a, w, 0), truncate, bits, true)),
        _ => None,
    }
}

/// The floating-point rows, in `env`; `None` for another semantics.
pub fn eval_float(
    env: &mut impl FloatEnv,
    sem: Sem,
    a: &[u8; 16],
    b: &[u8; 16],
    imm: u8,
) -> Option<[u8; 16]> {
    eval_float_in(env, sem, a, b, imm, 16)
}

/// One floating lane of `op` over the `double` bit patterns `x` and `y` in
/// `env`, for an operation that does not select an operand's bits (all but
/// MIN and MAX).
pub fn float_lane(env: &mut impl FloatEnv, op: FOp, x: u64, y: u64, single: bool) -> u64 {
    use core::cmp::Ordering::{Equal, Greater};
    let quiet = |v: u64| is_nan(v) && v & 1 << 51 != 0;
    let (inf, zero) = (
        |v: u64| v << 1 == 0xFFE0_0000_0000_0000,
        |v: u64| v << 1 == 0,
    );
    match op {
        FOp::MaxNum | FOp::MinNum => {
            let (max, nan) = match op {
                FOp::MaxNum => (FOp::MaxNan, 0xFFF0_0000_0000_0000),
                _ => (FOp::MinNan, 0x7FF0_0000_0000_0000),
            };
            let (x, y) = match (quiet(x), quiet(y)) {
                (true, false) => (nan, y),
                (false, true) => (x, nan),
                _ => (x, y),
            };
            float_lane(env, max, x, y, single)
        }
        // A NaN operand propagates as an addition's would.
        FOp::MaxNan | FOp::MinNan if is_nan(x) || is_nan(y) => env.arith(FOp::Add, x, y, single),
        FOp::MaxNan | FOp::MinNan => {
            let max = op == FOp::MaxNan;
            let first = match env.compare(x, y, false) {
                Some(Equal) => (x >> 63 == 0) == max,
                c => (c == Some(Greater)) == max,
            };
            if first { x } else { y }
        }
        FOp::AbsDiff => env.arith(FOp::Sub, x, y, single) & !(1 << 63),
        FOp::MulX if inf(x) && zero(y) || zero(x) && inf(y) => 2f64.to_bits() | (x ^ y) & 1 << 63,
        FOp::MulX => env.arith(FOp::Mul, x, y, single),
        FOp::Sqrt => env.arith(op, x, 0, single),
        _ => env.arith(op, x, y, single),
    }
}

/// FPRoundIntN: the `double` bit pattern `x` rounded to an integral value
/// in direction `to` that fits a `bits`-wide integer, in `env`; a NaN, an
/// infinity or a value out of range gives the integer minimum with
/// invalid, which `env` raises in converting the value, and a changed
/// value raises inexact.
fn round_int_n(env: &mut impl FloatEnv, x: u64, to: RoundTo, bits: u32) -> u64 {
    let min = 1 << 63 | u64::from(1022 + bits) << 52;
    let r = env.round_to_integral(x, to, false);
    let v = f64::from_bits(r);
    if !(v >= f64::from_bits(min) && v < -f64::from_bits(min)) {
        env.to_int(r, true, bits, true);
        return min;
    }
    env.round_to_integral(x, to, true)
}

/// Whether a lane's `double` bit pattern is a NaN.
fn is_nan(x: u64) -> bool {
    x & 0x7FF0_0000_0000_0000 == 0x7FF0_0000_0000_0000 && x & 0x000F_FFFF_FFFF_FFFF != 0
}

/// [`eval_float`] over the low `bytes` of the operands, the lanes of an
/// 8-byte form; the others keep the first operand's.
pub fn eval_float_in(
    env: &mut impl FloatEnv,
    sem: Sem,
    a: &[u8; 16],
    b: &[u8; 16],
    imm: u8,
    bytes: usize,
) -> Option<[u8; 16]> {
    use core::cmp::Ordering::{Equal, Greater, Less};
    if let Some(o) = x86::eval_float(env, sem, a, b) {
        return Some(o);
    }
    let mut o = *a;
    let lanes = |w: u8, scalar: bool| if scalar { 1 } else { bytes / w as usize };
    let (imm, cmp) = match sem {
        Sem::FloatCmp(w, scalar) => (imm, Some((w, scalar))),
        Sem::FloatRel(w, p) | Sem::FloatAbsRel(w, p) => (p, Some((w, false))),
        _ => (imm, None),
    };
    // The magnitude compares clear both lanes' signs, a NaN's included.
    let abs = match sem {
        Sem::FloatAbsRel(..) => !(1u64 << 63),
        _ => u64::MAX,
    };
    match sem {
        Sem::Float(op, w, scalar) => {
            for i in 0..lanes(w, scalar) {
                let (x, y) = (flane(a, w, i), flane(b, w, i));
                match op {
                    FOp::Min | FOp::Max => {
                        let c = env.compare(x, y, true);
                        let first = c == Some(if op == FOp::Min { Less } else { Greater });
                        set_lane(&mut o, w, i, lane(if first { a } else { b }, w, i));
                    }
                    _ => set_flane(&mut o, w, i, float_lane(env, op, x, y, w == 4)),
                }
            }
        }
        Sem::RecipExponent(w) => {
            let x = flane(a, w, 0);
            o = [0; 16];
            let (top, frac_bits, emask) = if w == 4 {
                (31, 23, 0xFF)
            } else {
                (63, 52, 0x7FF)
            };
            let bits = match w {
                4 if !is_nan(x) => u64::from((f64::from_bits(x) as f32).to_bits()),
                _ => x,
            };
            let r = match (bits >> frac_bits) & emask {
                _ if is_nan(x) => env.widen(x),
                exp => {
                    let e = if exp == 0 { emask - 1 } else { !exp & emask };
                    let r = bits >> top << top | e << frac_bits;
                    match w {
                        4 => f64::from(f32::from_bits(r as u32)).to_bits(),
                        _ => r,
                    }
                }
            };
            set_flane(&mut o, w, 0, r);
        }
        Sem::DotFloat(w) => {
            let n = 16 / usize::from(w);
            let p: alloc::vec::Vec<u64> = (0..n)
                .map(|i| match imm >> (4 + i) & 1 {
                    0 => 0,
                    _ => env.arith(FOp::Mul, flane(a, w, i), flane(b, w, i), w == 4),
                })
                .collect();
            let add = |env: &mut _, x, y| FloatEnv::arith(env, FOp::Add, x, y, w == 4);
            let sum = match n {
                4 => {
                    let (lo, hi) = (add(env, p[0], p[1]), add(env, p[2], p[3]));
                    add(env, lo, hi)
                }
                _ => add(env, p[0], p[1]),
            };
            for i in 0..n {
                set_flane(&mut o, w, i, if imm >> i & 1 != 0 { sum } else { 0 });
            }
        }
        Sem::RoundImm(w, scalar) => {
            let to = match (imm & 4, imm & 3) {
                (4, _) => RoundTo::Current,
                (_, 0) => RoundTo::NearestEven,
                (_, 1) => RoundTo::Down,
                (_, 2) => RoundTo::Up,
                _ => RoundTo::Zero,
            };
            let src = if scalar { b } else { a };
            for i in 0..lanes(w, scalar) {
                let x = env.round_to_integral(flane(src, w, i), to, imm & 8 == 0);
                set_flane(&mut o, w, i, x);
            }
        }
        Sem::RoundInt(to, w, exact) => {
            for i in 0..lanes(w, false) {
                let x = env.round_to_integral(flane(a, w, i), to, exact);
                set_flane(&mut o, w, i, x);
            }
        }
        Sem::RoundIntN(to, w, bits) => {
            for i in 0..lanes(w, false) {
                let x = round_int_n(env, flane(a, w, i), to, u32::from(bits));
                set_flane(&mut o, w, i, x);
            }
        }
        // The pairs of the first operand's lanes, then of the second's.
        Sem::FloatPair(op, w) => {
            let half = lanes(w, false) / 2;
            o = [0; 16];
            for i in 0..2 * half {
                let (src, j) = if i < half {
                    (a, 2 * i)
                } else {
                    (b, 2 * (i - half))
                };
                let x = float_lane(env, op, flane(src, w, j), flane(src, w, j + 1), w == 4);
                set_flane(&mut o, w, i, x);
            }
        }
        // The Arm ARM's Reduce: each half reduced, then the two combined.
        Sem::FloatAcross(op, w) => {
            let mut n = lanes(w, false);
            let mut v = [0u64; 4];
            for (i, x) in v.iter_mut().enumerate().take(n) {
                *x = flane(a, w, i);
            }
            while n > 1 {
                n /= 2;
                for k in 0..n {
                    v[k] = float_lane(env, op, v[2 * k], v[2 * k + 1], w == 4);
                }
            }
            o = [0; 16];
            set_flane(&mut o, w, 0, v[0]);
        }
        // The 32 predicates of the VEX form, 0 to 7 those of the SSE one:
        // the relation in bits 3:0, bit 4 flipping whether a quiet NaN
        // signals invalid.
        Sem::FloatCmp(..) | Sem::FloatRel(..) | Sem::FloatAbsRel(..) => {
            let (w, scalar) = cmp.unwrap_or((8, false));
            for i in 0..lanes(w, scalar) {
                let p = imm & 31;
                let signals = matches!(p & 3, 1 | 2) ^ (p & 16 != 0);
                let c = env.compare(flane(a, w, i) & abs, flane(b, w, i) & abs, signals);
                let holds = match p & 15 {
                    0 => c == Some(Equal),
                    1 => c == Some(Less),
                    2 => matches!(c, Some(Less | Equal)),
                    3 => c.is_none(),
                    4 => c != Some(Equal),
                    5 => c != Some(Less),
                    6 => !matches!(c, Some(Less | Equal)),
                    7 => c.is_some(),
                    8 => matches!(c, Some(Equal) | None),
                    9 => matches!(c, Some(Less) | None),
                    10 => c != Some(Greater),
                    11 => false,
                    12 => matches!(c, Some(Less | Greater)),
                    13 => matches!(c, Some(Greater | Equal)),
                    14 => c == Some(Greater),
                    _ => true,
                };
                set_lane(&mut o, w, i, if holds { mask(w) } else { 0 });
            }
        }
        Sem::Estimate(w, sqrt) => {
            for i in 0..lanes(w, false) {
                set_flane(&mut o, w, i, estimate(env, flane(a, w, i), w, sqrt));
            }
        }
        Sem::Step(w, sqrt) => {
            for i in 0..lanes(w, false) {
                let x = step(env, flane(a, w, i), flane(b, w, i), w == 4, sqrt);
                set_flane(&mut o, w, i, x);
            }
        }
        Sem::Convert(cvt) => {
            o = [0; 16];
            match cvt {
                Cvt::IntToSingle | Cvt::UIntToSingle => (0..4).for_each(|i| {
                    let n = match cvt {
                        Cvt::IntToSingle => slane(a, 4, i) as i32 as i64,
                        _ => slane(a, 4, i) as u32 as i64,
                    };
                    set_flane(&mut o, 4, i, env.integer_to_float(n, true));
                }),
                Cvt::SingleToInt { truncate } | Cvt::SingleToUInt { truncate } => {
                    let signed = matches!(cvt, Cvt::SingleToInt { .. });
                    (0..4).for_each(|i| {
                        let x = env.to_int(flane(a, 4, i), truncate, 32, signed);
                        set_lane(&mut o, 4, i, x as u64 & 0xFFFF_FFFF);
                    })
                }
                Cvt::IntToDouble => (0..2).for_each(|i| {
                    let x = env.integer_to_float(slane(a, 4, i) as i32 as i64, false);
                    set_flane(&mut o, 8, i, x);
                }),
                Cvt::DoubleToInt { truncate } => (0..2).for_each(|i| {
                    let x = env.to_int(flane(a, 8, i), truncate, 32, true);
                    set_lane(&mut o, 4, i, x as u64 & 0xFFFF_FFFF);
                }),
                Cvt::SingleToDouble | Cvt::SingleToDoubleHigh => (0..2).for_each(|i| {
                    let from = if cvt == Cvt::SingleToDoubleHigh { 2 } else { 0 };
                    let x = env.widen(flane(a, 4, from + i));
                    set_flane(&mut o, 8, i, x);
                }),
                Cvt::HalfToSingle | Cvt::SingleToHalf => {
                    let mut whole = [0u8; 64];
                    whole[..16].copy_from_slice(a);
                    if let Some(r) = x86::eval_resized(env, sem, &whole, imm, 16) {
                        o.copy_from_slice(&r[..16]);
                    }
                }
                Cvt::DoubleToSingleOdd => (0..2).for_each(|i| {
                    let x = env.narrow_odd(flane(a, 8, i));
                    set_flane(&mut o, 4, i, x);
                }),
                Cvt::DoubleToSingle => (0..2).for_each(|i| {
                    let x = env.to_single(flane(a, 8, i));
                    set_flane(&mut o, 4, i, x);
                }),
                Cvt::Int64ToDouble { signed } => (0..2).for_each(|i| {
                    let x = int64_to_double(env, lane(a, 8, i), signed);
                    set_flane(&mut o, 8, i, x);
                }),
                Cvt::ToIntSat { w, signed, to } => (0..16 / w as usize).for_each(|i| {
                    let x = saturate_to_int(env, flane(a, w, i), 8 * u32::from(w), signed, to);
                    set_lane(&mut o, w, i, x & mask(w));
                }),
                // Scaling by a power of two is exact for these values, so
                // the conversion rounds once.
                Cvt::FixedToFloat { w, signed } => (0..16 / w as usize).for_each(|i| {
                    let v = match (w, signed) {
                        (4, true) => env.integer_to_float(slane(a, 4, i), true),
                        (4, false) => env.integer_to_float(lane(a, 4, i) as i64, true),
                        _ => int64_to_double(env, lane(a, 8, i), signed),
                    };
                    let scale = f64::from_bits((1023 - u64::from(imm)) << 52);
                    set_flane(&mut o, w, i, (f64::from_bits(v) * scale).to_bits());
                }),
                Cvt::ToFixedSat { w, signed } => (0..16 / w as usize).for_each(|i| {
                    let scale = f64::from_bits((1023 + u64::from(imm)) << 52);
                    let x = (f64::from_bits(flane(a, w, i)) * scale).to_bits();
                    let x = saturate_to_int(env, x, 8 * u32::from(w), signed, RoundTo::Zero);
                    set_lane(&mut o, w, i, x & mask(w));
                }),
            }
        }
        _ => return None,
    }
    Some(o)
}

/// A form that accumulates into its first operand in `env`, over the low
/// `bytes` of the operands ([`Sem::FloatFma`], [`Sem::FloatFmaLow`]); `None`
/// for another semantics.
pub fn eval_float_acc(
    env: &mut impl FloatEnv,
    sem: Sem,
    (acc, a, b): (&[u8; 16], &[u8; 16], &[u8; 16]),
    bytes: usize,
) -> Option<[u8; 16]> {
    if let Sem::FloatFmaLow(w, negate, addend) = sem {
        return Some(x86::eval_fma_low(env, (w, negate, addend), (acc, a, b)));
    }
    let Sem::FloatFma(w, negate, addend) = sem else {
        return None;
    };
    let mut o = *acc;
    for i in 0..bytes / w as usize {
        let minus = match addend {
            Addend::Plus => false,
            Addend::Minus => true,
            Addend::MinusEven => i % 2 == 0,
            Addend::MinusOdd => i % 2 == 1,
        };
        let flip = |x: u64, neg: bool| match neg && (env.negates_nan() || !is_nan(x)) {
            true => x ^ 1 << 63,
            false => x,
        };
        let (x, c) = (flip(flane(a, w, i), negate), flip(flane(acc, w, i), minus));
        set_flane(&mut o, w, i, env.fma(x, flane(b, w, i), c, w == 4));
    }
    Some(o)
}

/// `Form::Extract`: the selected lane, zero-extended.
pub fn eval_extract(a: &[u8; 16], width: u8, imm: u8) -> u64 {
    let lanes = 16 / width as usize;
    lane(a, width, imm as usize % lanes)
}

/// `Form::MoveMask`: the sign bit of each byte lane, lane `i` at bit `i`.
pub fn eval_movemask(a: &[u8; 16]) -> u64 {
    let mut m = 0u64;
    for (i, &byte) in a.iter().enumerate() {
        m |= ((byte >> 7) as u64) << i;
    }
    m
}

/// `Form::Insert`: `a` with the selected lane replaced.
pub fn eval_insert(a: &[u8; 16], width: u8, imm: u8, value: u64) -> [u8; 16] {
    let lanes = 16 / width as usize;
    let mut o = *a;
    set_lane(&mut o, width, imm as usize % lanes, value & mask(width));
    o
}

/// The element kind of an SVE vector type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SveElem {
    Signed,
    Unsigned,
    Float,
    BFloat,
}
