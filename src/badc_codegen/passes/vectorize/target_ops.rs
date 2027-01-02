//! Target-neutral SIMD lowering queries and cost estimates.

use alloc::vec;

use crate::badc_codegen::ir::{BinOp, Inst, LoadKind, StoreKind, ValueId, VecLane};
use crate::badc_codegen::simd::{self, AcrossOp, Addend, Cvt, FOp, Form, PermOp, Sem};
use crate::badc_codegen::{Target, X86Features};

pub(crate) fn vec_load_kind(bytes: u8) -> Option<LoadKind> {
    match bytes {
        16 => Some(LoadKind::V128),
        32 => Some(LoadKind::V256),
        64 => Some(LoadKind::V512),
        _ => None,
    }
}

pub(crate) fn vec_store_kind(bytes: u8) -> Option<StoreKind> {
    match bytes {
        16 => Some(StoreKind::V128),
        32 => Some(StoreKind::V256),
        64 => Some(StoreKind::V512),
        _ => None,
    }
}

pub(crate) fn slp_widths(target: Target, x86: X86Features, lane: VecLane) -> &'static [u8] {
    if target.is_aarch64() || target.is_wasm() {
        return &[16];
    }
    if target.is_x86_64() {
        let zmm = x86.avx512f() && (lane.bytes() >= 4 || x86.avx512bw());
        return if zmm { &[64, 32, 16] } else { &[32, 16] };
    }
    &[]
}

pub(crate) fn canonical_binop(op: BinOp) -> BinOp {
    match op {
        BinOp::FmulContractible => BinOp::Fmul,
        other => other,
    }
}

pub(crate) fn is_commutative(op: BinOp) -> bool {
    matches!(
        canonical_binop(op),
        BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Fadd | BinOp::Fmul
    )
}

/// If `inst` is a scalar literal broadcastable via `Inst::VecConst`, return
/// its integer `(StoreKind, imm)` encoding (including `+0.0` for floats).
pub(crate) fn const_splat_imm(inst: &Inst, lane: VecLane) -> Option<(StoreKind, i64)> {
    let Inst::Imm(c) = *inst else {
        return None;
    };
    if !lane.is_float() {
        return Some((lane.store_kind(), c));
    }
    if c == 0 {
        let sk = if lane == VecLane::F32 {
            StoreKind::I32
        } else {
            StoreKind::I64
        };
        return Some((sk, 0));
    }
    None
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BinPlan {
    VecBinop(BinOp),
    SimdRow(u32),
}

impl BinPlan {
    pub fn emit(self, lane: VecLane, bytes: u8, lhs: ValueId, rhs: ValueId) -> Inst {
        match self {
            BinPlan::VecBinop(op) => Inst::VecBinop {
                op,
                lane,
                bytes,
                lhs,
                rhs,
            },
            BinPlan::SimdRow(op) => Inst::SimdVal {
                op,
                imm: None,
                args: vec![lhs, rhs],
            },
        }
    }
}

pub(crate) fn lower_binop(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    op: BinOp,
) -> Option<BinPlan> {
    let op = canonical_binop(op);
    // Sub-64-bit integer lanes preserve modular semantics only when high bits
    // cannot propagate downward into lower bits.
    if lane.is_narrow_int()
        && !matches!(
            op,
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Shl
        )
    {
        return None;
    }
    if lane.is_float() != matches!(op, BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::Fdiv) {
        return None;
    }
    let x86_opt = target.is_x86_64().then_some(x86);
    if lane.binop_in_one_instruction(op, x86_opt, bytes) {
        return Some(BinPlan::VecBinop(op));
    }
    let w = lane.bytes();
    let sem = match op {
        BinOp::Add if !lane.is_float() => Sem::Add(w),
        BinOp::Sub if !lane.is_float() => Sem::Sub(w),
        BinOp::Mul if !lane.is_float() => Sem::MulLo(w),
        BinOp::And => Sem::And,
        BinOp::Or => Sem::Or,
        BinOp::Xor => Sem::Xor,
        BinOp::Shl if !lane.is_float() => Sem::ShlVar(w),
        BinOp::Shr if !lane.is_float() => Sem::SarVar(w),
        BinOp::Shru if !lane.is_float() => Sem::ShrVar(w),
        BinOp::Fadd => Sem::Float(FOp::Add, w, false),
        BinOp::Fsub => Sem::Float(FOp::Sub, w, false),
        BinOp::Fmul => Sem::Float(FOp::Mul, w, false),
        BinOp::Fdiv => Sem::Float(FOp::Div, w, false),
        _ => return None,
    };
    simd::find(target, x86, sem, Form::Vv, bytes).map(BinPlan::SimdRow)
}

pub(crate) fn lower_const_shift(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    op: BinOp,
    count: i64,
) -> Option<(u32, u8)> {
    if lane.is_narrow_int() && op != BinOp::Shl {
        return None;
    }
    lower_proven_narrow_shift(target, x86, lane, bytes, op, count)
}

pub(crate) fn lower_proven_narrow_shift(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    op: BinOp,
    count: i64,
) -> Option<(u32, u8)> {
    if lane.is_float() {
        return None;
    }
    let w = lane.bytes();
    if !(1..i64::from(8 * w)).contains(&count) {
        return None;
    }
    let sem = match op {
        BinOp::Shl => Sem::Shl(w),
        BinOp::Shr => Sem::Sar(w),
        BinOp::Shru => Sem::Shr(w),
        _ => return None,
    };
    let row = simd::find(target, x86, sem, Form::Shift, bytes)?;
    Some((row, count as u8))
}

/// Find AArch64's by-element SIMD row (`fmla`/`fmls`/`fmul` by `.d[0]` / `.s[0]`)
/// reading a scalar FP operand in its low lane (`int_width == 8`).
pub(crate) fn find_fp_by_scalar_elem(
    target: Target,
    base_sem: Sem,
    form: Form,
    lane: VecLane,
    bytes: u8,
) -> Option<u32> {
    if !target.is_aarch64() || !lane.is_float() || bytes != 16 {
        return None;
    }
    let w = lane.bytes();
    let idx = crate::badc_codegen::aarch64_simd::rows().position(|o| {
        o.form == form
            && o.bytes == bytes
            && o.int_width == 8
            && matches!(o.sem, Sem::ByElement(b, bw) if *b == base_sem && bw == w)
    })?;
    Some(idx as u32 + simd::A64_BASE)
}

pub(crate) fn lower_fma(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    neg_product: bool,
    neg_addend: bool,
) -> Option<u32> {
    if !lane.is_float() {
        return None;
    }
    let addend = if neg_addend {
        Addend::Minus
    } else {
        Addend::Plus
    };
    let sem = Sem::FloatFma(lane.bytes(), neg_product, addend);
    simd::find(target, x86, sem, Form::Vvv, bytes)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum UnaryPlan {
    SimdRow(u32),
    ZeroSub,
    /// An `xor` of the sign, or an `and` of the other bits.
    Sign(BinOp, i64, StoreKind, VecLane),
}

impl UnaryPlan {
    pub(crate) fn cost(self, target: Target) -> i32 {
        match self {
            UnaryPlan::SimdRow(_) => 1,
            UnaryPlan::ZeroSub => 2,
            UnaryPlan::Sign(..) => {
                if target.is_x86_64() {
                    4
                } else {
                    2
                }
            }
        }
    }

    pub(crate) fn aux_const(self, lane: VecLane) -> Option<(StoreKind, i64)> {
        match self {
            UnaryPlan::SimdRow(_) => None,
            UnaryPlan::ZeroSub => Some((lane.store_kind(), 0)),
            UnaryPlan::Sign(_, imm, sk, _) => Some((sk, imm)),
        }
    }

    pub fn emit(self, lane: VecLane, bytes: u8, src: ValueId, aux: Option<ValueId>) -> Inst {
        match self {
            UnaryPlan::SimdRow(op) => Inst::SimdVal {
                op,
                imm: None,
                args: vec![src],
            },
            UnaryPlan::ZeroSub => Inst::VecBinop {
                op: BinOp::Sub,
                lane,
                bytes,
                lhs: aux.expect("zero vec"),
                rhs: src,
            },
            UnaryPlan::Sign(op, _, _, vl) => Inst::VecBinop {
                op,
                lane: vl,
                bytes,
                lhs: src,
                rhs: aux.expect("sign mask vec"),
            },
        }
    }
}

pub(crate) fn lower_neg(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    is_float: bool,
) -> Option<UnaryPlan> {
    if is_float != lane.is_float() {
        return None;
    }
    let w = lane.bytes();
    if is_float {
        if let Some(row) = simd::find(target, x86, Sem::FNeg(w), Form::V, bytes) {
            return Some(UnaryPlan::SimdRow(row));
        }
        return sign_op(target, x86, lane, bytes, BinOp::Xor);
    }
    if let Some(row) = simd::find(target, x86, Sem::Neg(w), Form::V, bytes) {
        return Some(UnaryPlan::SimdRow(row));
    }
    let x86_opt = target.is_x86_64().then_some(x86);
    if lane.binop_in_one_instruction(BinOp::Sub, x86_opt, bytes) {
        return Some(UnaryPlan::ZeroSub);
    }
    None
}

/// `op` of each number with its sign bit, or for an `and`, with the others.
fn sign_op(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    op: BinOp,
) -> Option<UnaryPlan> {
    let (sign, sk, vl) = match lane {
        VecLane::F64 => (i64::MIN, StoreKind::I64, VecLane::I64),
        VecLane::F32 => (-0x8000_0000i64, StoreKind::I32, VecLane::I32),
        _ => return None,
    };
    let imm = if op == BinOp::And { !sign } else { sign };
    let x86_opt = target.is_x86_64().then_some(x86);
    (vl.binop_in_one_instruction(op, x86_opt, bytes)).then_some(UnaryPlan::Sign(op, imm, sk, vl))
}

pub(crate) fn splat_cost(target: Target, lane: VecLane) -> i32 {
    if target.is_x86_64() && !lane.is_float() {
        2
    } else {
        1
    }
}

/// The instructions that put `lanes` values into a vector of `bytes`. x86-64 inserts
/// a value into the lower half of a register only, so each lane of a 32-byte vector
/// but the first also takes a half out and puts it back.
pub(crate) fn gather_cost(target: Target, lanes: usize, bytes: u8) -> i32 {
    let each = if target.is_x86_64() && bytes > 16 {
        3
    } else {
        1
    };
    1 + each * (lanes as i32 - 1)
}

pub(crate) fn vec_const_cost(target: Target, lane: VecLane, imm: i64) -> i32 {
    let bits = u32::from(lane.bytes()) * 8;
    let mask = u64::MAX >> (64 - bits);
    let masked = (imm as u64) & mask;
    if masked == 0 || masked == mask {
        return 1;
    }
    if target.is_x86_64() { 3 } else { 2 }
}

/// The elements 0, 2, 4, ... of two vectors, the second of which starts an
/// element ahead of where the first one ends.
#[derive(Clone, Copy, Debug)]
pub(crate) enum EvenPlan {
    /// `uzp1` of the first and of the second turned by an element.
    A64 { ext: u32, uzp1: u32 },
    /// A shuffle in each half, and a permutation that puts the pairs in order.
    X86 {
        shuffle: u32,
        imm: u8,
        perm: Option<u32>,
    },
}

impl EvenPlan {
    pub fn cost(self) -> i32 {
        match self {
            EvenPlan::A64 { .. } => 4,
            EvenPlan::X86 { perm, .. } => 3 + i32::from(perm.is_some()),
        }
    }
}

pub(crate) fn lower_even(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
) -> Option<EvenPlan> {
    let find = |sem, form, bytes| simd::find(target, x86, sem, form, bytes);
    let w = lane.bytes();
    if target.is_aarch64() {
        return Some(EvenPlan::A64 {
            ext: find(Sem::Ext(16), Form::VvI, bytes)?,
            uzp1: find(Sem::Perm(PermOp::Uzp, w, false, bytes), Form::Vv, bytes)?,
        });
    }
    let (sem, imm) = match w {
        4 => (Sem::ShufPs, 0xd8),
        8 => (Sem::ShufPd, if bytes == 32 { 0xa } else { 2 }),
        _ => return None,
    };
    if !target.is_x86_64() || bytes > 32 {
        return None;
    }
    Some(EvenPlan::X86 {
        shuffle: find(sem, Form::VvI, bytes)?,
        imm,
        perm: match bytes {
            32 => Some(find(Sem::Perm4x64, Form::VI, bytes)?),
            _ => None,
        },
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ConvertPlan {
    SingleRow(u32),
    A64SshllScvtf { sshll_2s: u32, scvtf_2d: u32 },
}

impl ConvertPlan {
    pub(crate) fn cost(self) -> i32 {
        match self {
            ConvertPlan::SingleRow(_) => 1,
            ConvertPlan::A64SshllScvtf { .. } => 2,
        }
    }
}

pub(crate) fn lower_int32_to_fp(
    target: Target,
    x86: X86Features,
    dst_lane: VecLane,
    dst_bytes: u8,
) -> Option<ConvertPlan> {
    match (dst_lane, dst_bytes) {
        (VecLane::F32, 16) => {
            let row = simd::find(target, x86, Sem::Convert(Cvt::IntToSingle), Form::V, 16)?;
            Some(ConvertPlan::SingleRow(row))
        }
        (VecLane::F32, 32) if target.is_x86_64() => {
            let row = simd::find(target, x86, Sem::Convert(Cvt::IntToSingle), Form::V, 32)?;
            Some(ConvertPlan::SingleRow(row))
        }
        (VecLane::F64, 16 | 32) if target.is_x86_64() || (target.is_wasm() && dst_bytes == 16) => {
            let row = simd::find(
                target,
                x86,
                Sem::Convert(Cvt::IntToDouble),
                Form::V,
                dst_bytes,
            )?;
            Some(ConvertPlan::SingleRow(row))
        }
        (VecLane::F64, 16) if target.is_aarch64() => {
            let sshll_2s = simd::find(target, x86, Sem::Extend(4, 8, true, false), Form::Shift, 8)?;
            let scvtf_2d = simd::find(
                target,
                x86,
                Sem::Convert(Cvt::Int64ToDouble { signed: true }),
                Form::V,
                16,
            )?;
            Some(ConvertPlan::A64SshllScvtf { sshll_2s, scvtf_2d })
        }
        _ => None,
    }
}

/// The conversion of each lane to one of the same width.
pub(crate) fn lower_convert(
    target: Target,
    x86: X86Features,
    cvt: Cvt,
    bytes: u8,
) -> Option<ConvertPlan> {
    lower_unary(target, x86, Sem::Convert(cvt), bytes).map(ConvertPlan::SingleRow)
}

pub(crate) fn lower_unary(target: Target, x86: X86Features, sem: Sem, bytes: u8) -> Option<u32> {
    simd::find(target, x86, sem, Form::V, bytes)
}

pub(crate) fn lower_fabs(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
) -> Option<UnaryPlan> {
    if let Some(row) = lower_unary(target, x86, Sem::FAbs(lane.bytes()), bytes) {
        return Some(UnaryPlan::SimdRow(row));
    }
    sign_op(target, x86, lane, bytes, BinOp::And)
}

/// Lane-mask comparison plan producing all-1s in truthy lanes and all-0s otherwise.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CmpMaskPlan {
    pub row: u32,
    pub imm: Option<u8>,
    pub swap: bool,
    pub invert: bool,
    pub xor_sign_bias: bool,
}

impl CmpMaskPlan {
    /// Whether a signed comparison with zero holds for the numbers below it
    /// and not for those above it, or the other way around.
    pub(crate) fn takes_negative(&self) -> Option<bool> {
        let is_signed = matches!(simd::get(self.row).sem, Sem::CmpGt(_) | Sem::CmpGe(_));
        (is_signed && !self.xor_sign_bias).then_some(self.swap ^ self.invert)
    }

    /// The plan that sets the lanes which this one clears.
    pub(crate) fn complement(self) -> Self {
        match self.imm {
            // Bit 2 of a `cmpps` predicate negates it.
            Some(predicate) => Self {
                imm: Some(predicate ^ 4),
                ..self
            },
            None => Self {
                invert: !self.invert,
                ..self
            },
        }
    }
}

pub(crate) fn lower_cmp_mask(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    op: BinOp,
    unsigned_narrow: bool,
) -> Option<CmpMaskPlan> {
    let w = lane.bytes();
    if lane.is_float() {
        if target.is_x86_64() {
            let row = simd::find(target, x86, Sem::FloatCmp(w, false), Form::VvI, bytes)?;
            let (imm, swap) = match op {
                BinOp::Feq => (0, false),
                BinOp::Flt => (1, false),
                BinOp::Fle => (2, false),
                BinOp::Fgt => (1, true),
                BinOp::Fge => (2, true),
                BinOp::Fne => (4, false),
                BinOp::FltQuiet => (17, false),
                BinOp::FleQuiet => (18, false),
                BinOp::FgtQuiet => (17, true),
                BinOp::FgeQuiet => (18, true),
                _ => return None,
            };
            return Some(CmpMaskPlan {
                row,
                imm: Some(imm),
                swap,
                invert: false,
                xor_sign_bias: false,
            });
        }
        if target.is_aarch64() || target.is_wasm() {
            let (pred, swap, invert) = match op {
                BinOp::Feq => (0, false, false),
                BinOp::Fne => (0, false, true),
                BinOp::Fgt | BinOp::FgtQuiet => (14, false, false),
                BinOp::Fge | BinOp::FgeQuiet => (13, false, false),
                BinOp::Flt | BinOp::FltQuiet => (14, true, false),
                BinOp::Fle | BinOp::FleQuiet => (13, true, false),
                _ => return None,
            };
            let row = simd::find(target, x86, Sem::FloatRel(w, pred), Form::Vv, bytes)?;
            return Some(CmpMaskPlan {
                row,
                imm: None,
                swap,
                invert,
                xor_sign_bias: false,
            });
        }
        return None;
    }

    let eff_op = if unsigned_narrow {
        match op {
            BinOp::Lt => BinOp::Ult,
            BinOp::Gt => BinOp::Ugt,
            BinOp::Le => BinOp::Ule,
            BinOp::Ge => BinOp::Uge,
            other => other,
        }
    } else {
        op
    };

    let int_plan = |row, swap, invert, xor_sign_bias| {
        Some(CmpMaskPlan {
            row,
            imm: None,
            swap,
            invert,
            xor_sign_bias,
        })
    };
    match eff_op {
        BinOp::Eq | BinOp::Ne => {
            let row = simd::find(target, x86, Sem::CmpEq(w), Form::Vv, bytes)?;
            int_plan(row, false, eff_op == BinOp::Ne, false)
        }
        BinOp::Gt | BinOp::Lt => {
            let row = simd::find(target, x86, Sem::CmpGt(w), Form::Vv, bytes)?;
            int_plan(row, eff_op == BinOp::Lt, false, false)
        }
        BinOp::Ge | BinOp::Le => {
            if let Some(row) = simd::find(target, x86, Sem::CmpGe(w), Form::Vv, bytes) {
                return int_plan(row, eff_op == BinOp::Le, false, false);
            }
            let row = simd::find(target, x86, Sem::CmpGt(w), Form::Vv, bytes)?;
            int_plan(row, eff_op == BinOp::Ge, true, false)
        }
        BinOp::Ugt | BinOp::Ult => {
            if let Some(row) = simd::find(target, x86, Sem::CmpHi(w), Form::Vv, bytes) {
                return int_plan(row, eff_op == BinOp::Ult, false, false);
            }
            let row = simd::find(target, x86, Sem::CmpGt(w), Form::Vv, bytes)?;
            int_plan(row, eff_op == BinOp::Ult, false, true)
        }
        BinOp::Uge | BinOp::Ule => {
            if let Some(row) = simd::find(target, x86, Sem::CmpHs(w), Form::Vv, bytes) {
                return int_plan(row, eff_op == BinOp::Ule, false, false);
            }
            let row = simd::find(target, x86, Sem::CmpGt(w), Form::Vv, bytes)?;
            int_plan(row, eff_op == BinOp::Uge, true, true)
        }
        _ => None,
    }
}

/// The instruction that gives the larger or the smaller operand of `cmp` in
/// each lane: the left one where `cmp` holds, or where it does not if
/// `takes_lhs` is unset, and else the right one. Also whether its first
/// operand is the left one of `cmp`.
///
/// `maxps` and `minps` give their second operand for equal numbers, which may
/// be the two zeros, and where one is a NaN. That is a `<` or `>` as it is
/// written, but none of the instructions of NEON.
pub(crate) fn lower_extremum(
    target: Target,
    x86: X86Features,
    cmp: &CmpMaskPlan,
    lane: VecLane,
    bytes: u8,
    takes_lhs: bool,
) -> Option<(u32, bool)> {
    let w = lane.bytes();
    let (sem, lhs_is_first) = if let Some(predicate) = cmp.imm {
        // Quiet or signaling less-than, and its complement with bit 2.
        if predicate & 0xb != 1 {
            return None;
        }
        let is_min = takes_lhs ^ cmp.swap ^ (predicate & 4 != 0);
        let op = if is_min { FOp::Min } else { FOp::Max };
        (Sem::Float(op, w, false), is_min ^ cmp.swap)
    } else {
        let signed = match simd::get(cmp.row).sem {
            Sem::CmpGt(_) | Sem::CmpGe(_) => !cmp.xor_sign_bias,
            Sem::CmpHi(_) | Sem::CmpHs(_) => false,
            _ => return None,
        };
        let is_max = takes_lhs ^ cmp.swap ^ cmp.invert;
        let extremum = if is_max { Sem::Max } else { Sem::Min };
        (extremum(w, signed), true)
    };
    Some((simd::find(target, x86, sem, Form::Vv, bytes)?, lhs_is_first))
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BlendPlan {
    A64BitSelect(u32),
    X86BlendVar(u32),
}

impl BlendPlan {
    pub fn emit(self, mask: ValueId, v_true: ValueId, v_false: ValueId) -> Inst {
        match self {
            BlendPlan::A64BitSelect(op) => Inst::SimdVal {
                op,
                imm: None,
                args: vec![mask, v_true, v_false],
            },
            BlendPlan::X86BlendVar(op) => Inst::SimdVal {
                op,
                imm: None,
                args: vec![v_false, v_true, mask],
            },
        }
    }
}

pub(crate) fn lower_blend(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
) -> Option<BlendPlan> {
    if target.is_aarch64() || target.is_wasm() {
        let row = simd::find(target, x86, Sem::BitSelect, Form::Vvv, bytes)?;
        return Some(BlendPlan::A64BitSelect(row));
    }
    if target.is_x86_64() {
        let bw = if lane.is_float() { lane.bytes() } else { 1 };
        let row = simd::find(target, x86, Sem::BlendVar(bw), Form::Vvv, bytes)?;
        return Some(BlendPlan::X86BlendVar(row));
    }
    None
}

/// How the integers of a reduction combine, in any order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RedOp {
    Binop(BinOp),
    Extremum { is_max: bool, signed: bool },
}

impl RedOp {
    /// The number of `lane` that leaves each other one as it is.
    pub(crate) fn identity(self, lane: VecLane) -> i64 {
        let least = i64::MIN >> (64 - 8 * u32::from(lane.bytes()));
        match self {
            Self::Binop(BinOp::And) => -1,
            Self::Binop(_) => 0,
            Self::Extremum { is_max, signed } => {
                let least = if signed { least } else { 0 };
                if is_max { least } else { !least }
            }
        }
    }
}

/// The instructions that combine two vectors of a reduction.
#[derive(Clone, Copy, Debug)]
pub(crate) enum CombinePlan {
    One(BinPlan),
    /// A `>` of signed or unsigned lanes and a blend by it.
    Greater {
        cmp: u32,
        blend: BlendPlan,
        is_max: bool,
    },
}

impl CombinePlan {
    pub(crate) fn cost(self) -> i32 {
        match self {
            Self::One(_) => 1,
            Self::Greater { .. } => 2,
        }
    }
}

pub(crate) fn lower_combine(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    op: RedOp,
) -> Option<CombinePlan> {
    let (is_max, signed) = match op {
        RedOp::Binop(op) => {
            return lower_binop(target, x86, lane, bytes, op).map(CombinePlan::One);
        }
        RedOp::Extremum { is_max, signed } => (is_max, signed),
    };
    let w = lane.bytes();
    let extremum = if is_max { Sem::Max } else { Sem::Min };
    if let Some(row) = simd::find(target, x86, extremum(w, signed), Form::Vv, bytes) {
        return Some(CombinePlan::One(BinPlan::SimdRow(row)));
    }
    let greater = if signed { Sem::CmpGt } else { Sem::CmpHi };
    Some(CombinePlan::Greater {
        cmp: simd::find(target, x86, greater(w), Form::Vv, bytes)?,
        blend: lower_blend(target, x86, lane, bytes)?,
        is_max,
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct HorizIntRedPlan {
    pub extract128: Option<u32>,
    pub op16: CombinePlan,
    pub across16: Option<u32>,
    pub byte_shift16: Option<(u32, bool)>,
    /// Combines the two halves as scalars, where no row shifts a vector.
    pub scalar: Option<BinOp>,
}

pub(crate) fn lower_horiz_int_reduce(
    target: Target,
    x86: X86Features,
    lane: VecLane,
    bytes: u8,
    op: RedOp,
) -> Option<HorizIntRedPlan> {
    let (scalar, across) = match op {
        RedOp::Binop(op @ (BinOp::Add | BinOp::And | BinOp::Or | BinOp::Xor)) => (
            Some(op),
            (op == BinOp::Add).then_some((AcrossOp::Add, false)),
        ),
        RedOp::Binop(_) => return None,
        RedOp::Extremum { is_max, signed } => {
            let across = if is_max { AcrossOp::Max } else { AcrossOp::Min };
            (None, Some((across, signed)))
        }
    };
    if lane.is_float() {
        return None;
    }
    let extract128 = match bytes {
        16 => None,
        32 => Some(simd::find(target, x86, Sem::Move, Form::Narrow, 32)?),
        _ => return None,
    };
    let op16 = lower_combine(target, x86, lane, 16, op)?;
    if target.is_aarch64()
        && lane.bytes() <= 4
        && let Some((across, signed)) = across
        && let Some(row) = simd::find(
            target,
            x86,
            Sem::Across(across, lane.bytes(), signed, 16),
            Form::V,
            16,
        )
    {
        return Some(HorizIntRedPlan {
            extract128,
            op16,
            across16: Some(row),
            byte_shift16: None,
            scalar,
        });
    }
    let byte_shift16 = if let Some(shr_b) = simd::find(target, x86, Sem::ShrBytes, Form::Shift, 16)
    {
        Some((shr_b, false))
    } else {
        simd::find(target, x86, Sem::Ext(16), Form::VvI, 16).map(|ext| (ext, true))
    };
    if (lane.bytes() < 8 || scalar.is_none()) && byte_shift16.is_none() {
        return None;
    }
    Some(HorizIntRedPlan {
        extract128,
        op16,
        across16: None,
        byte_shift16,
        scalar,
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ByteWidenAccPlan {
    X86Sad {
        psadbw: u32,
        add_i64: BinPlan,
    },
    A64Uadalp {
        uaddlp_8: u32,
        uaddlp_16: u32,
        uadalp_32: u32,
    },
}

impl ByteWidenAccPlan {
    pub(crate) fn cost(self) -> i32 {
        match self {
            ByteWidenAccPlan::X86Sad { .. } => 2,
            ByteWidenAccPlan::A64Uadalp { .. } => 3,
        }
    }
}

pub(crate) fn lower_byte_widen_acc(
    target: Target,
    x86: X86Features,
    bytes: u8,
) -> Option<ByteWidenAccPlan> {
    if target.is_x86_64() {
        let psadbw = simd::find(target, x86, Sem::SadBytes, Form::Vv, bytes)?;
        let add_i64 = lower_binop(target, x86, VecLane::I64, bytes, BinOp::Add)?;
        return Some(ByteWidenAccPlan::X86Sad { psadbw, add_i64 });
    }
    if (target.is_aarch64() || target.is_wasm()) && bytes == 16 {
        let uaddlp_8 = simd::find(target, x86, Sem::PairAddLong(1, false), Form::V, 16)?;
        let uaddlp_16 = simd::find(target, x86, Sem::PairAddLong(2, false), Form::V, 16)?;
        let uadalp_32 = simd::find(target, x86, Sem::PairAddLongAcc(4, false), Form::Vv, 16)?;
        return Some(ByteWidenAccPlan::A64Uadalp {
            uaddlp_8,
            uaddlp_16,
            uadalp_32,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The x86-64 baseline converts signed integers alone, and `vcvtudq2ps` is
    /// an AVX-512 instruction at every length.
    #[test]
    fn a_conversion_of_the_baseline_is_not_an_avx512_one() {
        let has = |target, cvt, bytes| {
            lower_convert(target, X86Features::default(), cvt, bytes).is_some()
        };
        for bytes in [16, 32] {
            assert!(has(Target::LinuxX64, Cvt::IntToSingle, bytes));
            assert!(!has(Target::LinuxX64, Cvt::UIntToSingle, bytes));
        }
        assert!(has(Target::LinuxAarch64, Cvt::UIntToSingle, 16));
    }
}
