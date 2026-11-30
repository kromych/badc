//! Target-neutral queries and lowering plans over the shared SIMD rows
//! ([`crate::c5::simd::find`]) and [`crate::c5::ir::Inst::VecBinop`].

use alloc::vec;

use crate::c5::ir::{BinOp, Inst, LoadKind, StoreKind, ValueId, VecLane};
use crate::c5::simd::{self, Addend, FOp, Form, Sem};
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
