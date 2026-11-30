//! Target-neutral queries and lowering plans over the shared SIMD rows
//! ([`crate::c5::simd::find`]) and [`crate::c5::ir::Inst::VecBinop`].

use alloc::vec;

use crate::c5::ir::{BinOp, Inst, LoadKind, StoreKind, ValueId, VecLane};
use crate::c5::simd::{self, AcrossOp, Addend, Cvt, FOp, Form, Sem};
use crate::c5::{Target, X86Features};

/// Element lane kind for auto-vectorization.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub(crate) enum Lane {
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
}

impl Lane {
    pub(crate) fn from_store_kind(kind: StoreKind) -> Option<Self> {
        match kind {
            StoreKind::I8 => Some(Self::I8),
            StoreKind::I16 => Some(Self::I16),
            StoreKind::I32 => Some(Self::I32),
            StoreKind::I64 => Some(Self::I64),
            StoreKind::F32 => Some(Self::F32),
            StoreKind::F64 => Some(Self::F64),
            _ => None,
        }
    }

    pub(crate) fn bytes(self) -> u8 {
        match self {
            Self::I8 => 1,
            Self::I16 => 2,
            Self::I32 | Self::F32 => 4,
            Self::I64 | Self::F64 => 8,
        }
    }

    pub(crate) fn is_float(self) -> bool {
        matches!(self, Self::F32 | Self::F64)
    }

    pub(crate) fn is_narrow_int(self) -> bool {
        matches!(self, Self::I8 | Self::I16 | Self::I32)
    }

    pub(crate) fn vec_lane(self) -> VecLane {
        match self {
            Self::I8 => VecLane::I8,
            Self::I16 => VecLane::I16,
            Self::I32 => VecLane::I32,
            Self::I64 => VecLane::I64,
            Self::F32 => VecLane::F32,
            Self::F64 => VecLane::F64,
        }
    }

    pub(crate) fn store_kind(self) -> StoreKind {
        match self {
            Self::I8 => StoreKind::I8,
            Self::I16 => StoreKind::I16,
            Self::I32 => StoreKind::I32,
            Self::I64 => StoreKind::I64,
            Self::F32 => StoreKind::F32,
            Self::F64 => StoreKind::F64,
        }
    }

    pub(crate) fn matches_load_kind(self, kind: LoadKind) -> bool {
        match self {
            Self::I8 => matches!(kind, LoadKind::I8 | LoadKind::U8),
            Self::I16 => matches!(kind, LoadKind::I16 | LoadKind::U16),
            Self::I32 => matches!(kind, LoadKind::I32 | LoadKind::U32),
            Self::I64 => kind == LoadKind::I64,
            Self::F32 => kind == LoadKind::F32,
            Self::F64 => kind == LoadKind::F64,
        }
    }
}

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

/// Candidate whole-register byte widths for SLP on `target`, widest first.
pub(crate) fn slp_widths(target: Target, x86: X86Features, lane: Lane) -> &'static [u8] {
    if target.is_aarch64() {
        return &[16];
    }
    if target.is_x86_64() {
        let zmm = x86.avx512f() && (lane.bytes() >= 4 || x86.avx512bw());
        return if zmm { &[64, 32, 16] } else { &[32, 16] };
    }
    &[]
}

/// Normalize contractible scalar FP multiply to `BinOp::Fmul`.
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

/// How a two-operand vector operation lowers.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BinPlan {
    VecBinop(BinOp),
    SimdRow { op: u32, swap: bool },
}

impl BinPlan {
    pub(crate) fn emit(self, lane: Lane, bytes: u8, lhs: ValueId, rhs: ValueId) -> Inst {
        match self {
            BinPlan::VecBinop(op) => Inst::VecBinop {
                op,
                lane: lane.vec_lane(),
                bytes,
                lhs,
                rhs,
            },
            BinPlan::SimdRow { op, swap } => {
                let args = if swap { vec![rhs, lhs] } else { vec![lhs, rhs] };
                Inst::SimdVal {
                    op,
                    imm: None,
                    args,
                }
            }
        }
    }
}

/// Lower scalar `op` over `bytes`-byte vectors of `lane`, if supported in one
/// instruction on `target`.
pub(crate) fn lower_binop(
    target: Target,
    x86: X86Features,
    lane: Lane,
    bytes: u8,
    op: BinOp,
) -> Option<BinPlan> {
    let op = canonical_binop(op);
    // Narrow integer lanes only preserve exact modular semantics across
    // operations where high bits never propagate downward into lower bits.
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
    if lane.vec_lane().binop_in_one_instruction(op, x86_opt, bytes) {
        return Some(BinPlan::VecBinop(op));
    }
    let w = lane.bytes();
    let (sem, swap) = match op {
        BinOp::Add if !lane.is_float() => (Sem::Add(w), false),
        BinOp::Sub if !lane.is_float() => (Sem::Sub(w), false),
        BinOp::Mul if !lane.is_float() => (Sem::MulLo(w), false),
        BinOp::And => (Sem::And, false),
        BinOp::Or => (Sem::Or, false),
        BinOp::Xor => (Sem::Xor, false),
        BinOp::Shl if !lane.is_float() => (Sem::ShlVar(w), false),
        BinOp::Shr if !lane.is_float() => (Sem::SarVar(w), false),
        BinOp::Shru if !lane.is_float() => (Sem::ShrVar(w), false),
        BinOp::Fadd => (Sem::Float(FOp::Add, w, false), false),
        BinOp::Fsub => (Sem::Float(FOp::Sub, w, false), false),
        BinOp::Fmul => (Sem::Float(FOp::Mul, w, false), false),
        BinOp::Fdiv => (Sem::Float(FOp::Div, w, false), false),
        _ => return None,
    };
    let row = simd::find(target, x86, sem, Form::Vv, bytes)?;
    Some(BinPlan::SimdRow { op: row, swap })
}

/// Lower a shift by a uniform constant `count` in `1..8*w`.
pub(crate) fn lower_const_shift(
    target: Target,
    x86: X86Features,
    lane: Lane,
    bytes: u8,
    op: BinOp,
    count: i64,
) -> Option<(u32, u8)> {
    if lane.is_float() {
        return None;
    }
    // Narrow integer right shifts observe promoted bits above the lane width.
    if lane.is_narrow_int() && op != BinOp::Shl {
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
/// whose last operand is a scalar FP value in a D/S register (`int_width == 8`).
pub(crate) fn find_fp_by_scalar_elem(
    target: Target,
    base_sem: Sem,
    form: Form,
    lane: Lane,
    bytes: u8,
) -> Option<u32> {
    if !target.is_aarch64() || !lane.is_float() || bytes != 16 {
        return None;
    }
    let w = lane.bytes();
    let idx = crate::c5::aarch64_simd::rows().position(|o| {
        o.form == form
            && o.bytes == bytes
            && o.int_width == 8
            && matches!(o.sem, Sem::ByElement(b, bw) if *b == base_sem && bw == w)
    })?;
    Some(idx as u32 + simd::A64_BASE)
}

/// Lower vector `Fma`: `(neg_product ? -(a*b) : a*b) + (neg_addend ? -c : c)`.
pub(crate) fn lower_fma(
    target: Target,
    x86: X86Features,
    lane: Lane,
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

/// Lower unary `Neg` or `Fneg`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum UnaryPlan {
    SimdRow(u32),
    ZeroSub,
    SignXor(i64, StoreKind, VecLane),
}

impl UnaryPlan {
    pub(crate) fn cost(self, target: Target) -> i32 {
        match self {
            UnaryPlan::SimdRow(_) => 1,
            UnaryPlan::ZeroSub => 2,
            UnaryPlan::SignXor(..) => {
                if target.is_x86_64() {
                    4
                } else {
                    2
                }
            }
        }
    }
}

pub(crate) fn lower_neg(
    target: Target,
    x86: X86Features,
    lane: Lane,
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
        let x86_opt = target.is_x86_64().then_some(x86);
        let (imm, sk, vl) = match lane {
            Lane::F64 => (i64::MIN, StoreKind::I64, VecLane::I64),
            Lane::F32 => (-0x8000_0000i64, StoreKind::I32, VecLane::I32),
            _ => return None,
        };
        if vl.binop_in_one_instruction(BinOp::Xor, x86_opt, bytes) {
            return Some(UnaryPlan::SignXor(imm, sk, vl));
        }
        return None;
    }
    if let Some(row) = simd::find(target, x86, Sem::Neg(w), Form::V, bytes) {
        return Some(UnaryPlan::SimdRow(row));
    }
    let x86_opt = target.is_x86_64().then_some(x86);
    if lane
        .vec_lane()
        .binop_in_one_instruction(BinOp::Sub, x86_opt, bytes)
    {
        return Some(UnaryPlan::ZeroSub);
    }
    None
}

/// Instruction cost of `Inst::VecSplat` of `lane` on `target`.
pub(crate) fn splat_cost(target: Target, lane: Lane) -> i32 {
    if target.is_x86_64() && !lane.is_float() {
        // `vmovd`/`vmovq` from GPR + `vpbroadcast*`.
        2
    } else {
        1
    }
}

/// Instruction cost of `Inst::VecConst` of `imm` in `lane` on `target`.
pub(crate) fn vec_const_cost(target: Target, lane: Lane, imm: i64) -> i32 {
    let bits = u32::from(lane.bytes()) * 8;
    let mask = u64::MAX >> (64 - bits);
    let masked = (imm as u64) & mask;
    if masked == 0 || masked == mask {
        // `vpxor` / `vpcmpeqd` on x86-64, `movi #0` / `movi #0xff` on AArch64.
        return 1;
    }
    if target.is_x86_64() {
        // `mov $imm, r11` + `vmovd/q r11, xmm` + `vpbroadcast*`.
        3
    } else {
        // Modified immediate or `mov x, #imm` + `dup`.
        2
    }
}

/// Lower a constant shift over `lane` when the caller has already proven that
/// upper promoted bits match the narrow lane's sign/zero extension.
pub(crate) fn lower_proven_narrow_shift(
    target: Target,
    x86: X86Features,
    lane: Lane,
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

/// Lowering plan for converting `vf = dst_bytes / dst_lane.bytes()` signed
/// 32-bit integer lanes (`src_bytes = (vf * 4).max(16)`) into `dst_lane` (`F32` / `F64`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Int32ToFpPlan {
    /// 16-byte in-lane or 2-lane convert (`cvtdq2ps`, `scvtf.4s`, `cvtdq2pd`).
    SingleRow(u32),
    /// x86-64 4 x `i32` (`xmm`) -> 4 x `f64` (`ymm`).
    X86Widen4I32ToF64 {
        cvtdq2pd: u32,
        pshufd: u32,
        zext256: u32,
        insert128: u32,
    },
    /// x86-64 8 x `i32` (`ymm`) -> 8 x `f32` (`ymm`).
    X86Join8I32ToF32 {
        cvtdq2ps: u32,
        extract128: u32,
        zext256: u32,
        insert128: u32,
    },
    /// AArch64 2 x `i32` (low 64b of `v`) -> `sshll.2d` -> `scvtf.2d`.
    A64SshllScvtf { sshll_2s: u32, scvtf_2d: u32 },
}

impl Int32ToFpPlan {
    pub(crate) fn cost(self) -> i32 {
        match self {
            Int32ToFpPlan::SingleRow(_) => 1,
            Int32ToFpPlan::A64SshllScvtf { .. } => 2,
            Int32ToFpPlan::X86Widen4I32ToF64 { .. } | Int32ToFpPlan::X86Join8I32ToF32 { .. } => 4,
        }
    }
}

pub(crate) fn lower_int32_to_fp(
    target: Target,
    x86: X86Features,
    dst_lane: Lane,
    dst_bytes: u8,
) -> Option<Int32ToFpPlan> {
    match (dst_lane, dst_bytes) {
        (Lane::F32, 16) => {
            let row = simd::find(target, x86, Sem::Convert(Cvt::IntToSingle), Form::V, 16)?;
            Some(Int32ToFpPlan::SingleRow(row))
        }
        (Lane::F32, 32) if target.is_x86_64() => {
            let cvtdq2ps = simd::find(target, x86, Sem::Convert(Cvt::IntToSingle), Form::V, 16)?;
            let extract128 = simd::find(target, x86, Sem::Move, Form::Narrow, 32)?;
            let zext256 = simd::find(target, x86, Sem::Move, Form::Zext, 32)?;
            let insert128 = simd::find(target, x86, Sem::Move, Form::Widen, 32)?;
            Some(Int32ToFpPlan::X86Join8I32ToF32 {
                cvtdq2ps,
                extract128,
                zext256,
                insert128,
            })
        }
        (Lane::F64, 16) if target.is_x86_64() => {
            let row = simd::find(target, x86, Sem::Convert(Cvt::IntToDouble), Form::V, 16)?;
            Some(Int32ToFpPlan::SingleRow(row))
        }
        (Lane::F64, 32) if target.is_x86_64() => {
            let cvtdq2pd = simd::find(target, x86, Sem::Convert(Cvt::IntToDouble), Form::V, 16)?;
            let pshufd = simd::find(target, x86, Sem::ShufD, Form::VI, 16)?;
            let zext256 = simd::find(target, x86, Sem::Move, Form::Zext, 32)?;
            let insert128 = simd::find(target, x86, Sem::Move, Form::Widen, 32)?;
            Some(Int32ToFpPlan::X86Widen4I32ToF64 {
                cvtdq2pd,
                pshufd,
                zext256,
                insert128,
            })
        }
        (Lane::F64, 16) if target.is_aarch64() => {
            let sshll_2s =
                simd::find(target, x86, Sem::Extend(4, 8, true, false), Form::Shift, 8)?;
            let scvtf_2d = simd::find(
                target,
                x86,
                Sem::Convert(Cvt::Int64ToDouble { signed: true }),
                Form::V,
                16,
            )?;
            Some(Int32ToFpPlan::A64SshllScvtf { sshll_2s, scvtf_2d })
        }
        _ => None,
    }
}

/// Lane-mask comparison plan producing all-1s in truthy lanes and all-0s otherwise.
#[derive(Clone, Copy, Debug)]
pub(crate) enum CmpMaskPlan {
    IntRow {
        row: u32,
        swap: bool,
        invert: bool,
        xor_sign_bias: bool,
    },
    FloatVvI {
        row: u32,
        imm: u8,
        swap: bool,
    },
    FloatVv {
        row: u32,
        swap: bool,
        invert: bool,
    },
}

pub(crate) fn lower_cmp_mask(
    target: Target,
    x86: X86Features,
    lane: Lane,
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
            return Some(CmpMaskPlan::FloatVvI { row, imm, swap });
        }
        if target.is_aarch64() {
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
            return Some(CmpMaskPlan::FloatVv { row, swap, invert });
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

    match eff_op {
        BinOp::Eq | BinOp::Ne => {
            let row = simd::find(target, x86, Sem::CmpEq(w), Form::Vv, bytes)?;
            Some(CmpMaskPlan::IntRow {
                row,
                swap: false,
                invert: eff_op == BinOp::Ne,
                xor_sign_bias: false,
            })
        }
        BinOp::Gt | BinOp::Lt => {
            let row = simd::find(target, x86, Sem::CmpGt(w), Form::Vv, bytes)?;
            Some(CmpMaskPlan::IntRow {
                row,
                swap: eff_op == BinOp::Lt,
                invert: false,
                xor_sign_bias: false,
            })
        }
        BinOp::Ge | BinOp::Le => {
            if let Some(row) = simd::find(target, x86, Sem::CmpGe(w), Form::Vv, bytes) {
                return Some(CmpMaskPlan::IntRow {
                    row,
                    swap: eff_op == BinOp::Le,
                    invert: false,
                    xor_sign_bias: false,
                });
            }
            // `a >= b` <=> `!(b > a)`.
            let row = simd::find(target, x86, Sem::CmpGt(w), Form::Vv, bytes)?;
            Some(CmpMaskPlan::IntRow {
                row,
                swap: eff_op == BinOp::Ge,
                invert: true,
                xor_sign_bias: false,
            })
        }
        BinOp::Ugt | BinOp::Ult => {
            if let Some(row) = simd::find(target, x86, Sem::CmpHi(w), Form::Vv, bytes) {
                return Some(CmpMaskPlan::IntRow {
                    row,
                    swap: eff_op == BinOp::Ult,
                    invert: false,
                    xor_sign_bias: false,
                });
            }
            let row = simd::find(target, x86, Sem::CmpGt(w), Form::Vv, bytes)?;
            Some(CmpMaskPlan::IntRow {
                row,
                swap: eff_op == BinOp::Ult,
                invert: false,
                xor_sign_bias: true,
            })
        }
        BinOp::Uge | BinOp::Ule => {
            if let Some(row) = simd::find(target, x86, Sem::CmpHs(w), Form::Vv, bytes) {
                return Some(CmpMaskPlan::IntRow {
                    row,
                    swap: eff_op == BinOp::Ule,
                    invert: false,
                    xor_sign_bias: false,
                });
            }
            let row = simd::find(target, x86, Sem::CmpGt(w), Form::Vv, bytes)?;
            Some(CmpMaskPlan::IntRow {
                row,
                swap: eff_op == BinOp::Uge,
                invert: true,
                xor_sign_bias: true,
            })
        }
        _ => None,
    }
}

/// Lane-wise blend `mask ? a_true : b_false` over all-1s / all-0s masks.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BlendPlan {
    /// AArch64 `bsl`: `args = [mask, a_true, b_false]`.
    A64BitSelect(u32),
    /// x86-64 `vpblendvb` / `vblendvps` / `vblendvpd`: `args = [b_false, a_true, mask]`.
    X86BlendVar(u32),
}

pub(crate) fn lower_blend(
    target: Target,
    x86: X86Features,
    lane: Lane,
    bytes: u8,
) -> Option<BlendPlan> {
    if target.is_aarch64() {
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

/// Horizontal reduction plan for associative integer accumulators (`Add`, `And`, `Or`, `Xor`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct HorizIntRedPlan {
    pub extract128: Option<u32>,
    pub op16: BinPlan,
    pub across16: Option<u32>,
    pub byte_shift16: Option<(u32, bool)>,
}

pub(crate) fn lower_horiz_int_reduce(
    target: Target,
    x86: X86Features,
    lane: Lane,
    bytes: u8,
    op: BinOp,
) -> Option<HorizIntRedPlan> {
    if lane.is_float() || !matches!(op, BinOp::Add | BinOp::And | BinOp::Or | BinOp::Xor) {
        return None;
    }
    let extract128 = match bytes {
        16 => None,
        32 => Some(simd::find(target, x86, Sem::Move, Form::Narrow, 32)?),
        _ => return None,
    };
    let op16 = lower_binop(target, x86, lane, 16, op)?;
    if target.is_aarch64()
        && op == BinOp::Add
        && lane.bytes() <= 4
        && let Some(addv) = simd::find(
            target,
            x86,
            Sem::Across(AcrossOp::Add, lane.bytes(), false, 16),
            Form::V,
            16,
        )
    {
        return Some(HorizIntRedPlan {
            extract128,
            op16,
            across16: Some(addv),
            byte_shift16: None,
        });
    }
    // For `I64` (`VF_128 == 2`) we can also extract lanes `0` and `8` directly,
    // or shift right by `8, 4, 2, 1` bytes via `psrldq` (x86-64) / `ext` (AArch64).
    let byte_shift16 = if let Some(shr_b) = simd::find(target, x86, Sem::ShrBytes, Form::Shift, 16)
    {
        Some((shr_b, false))
    } else {
        simd::find(target, x86, Sem::Ext(16), Form::VvI, 16).map(|ext| (ext, true))
    };
    if lane.bytes() < 8 && byte_shift16.is_none() {
        return None;
    }
    Some(HorizIntRedPlan {
        extract128,
        op16,
        across16: None,
        byte_shift16,
    })
}
