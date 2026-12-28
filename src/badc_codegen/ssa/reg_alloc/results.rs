//! Instruction result classes, register widths, and call barriers.

use super::*;
use crate::badc_codegen::ssa::{emit_common, sve_alloc};

/// Whether `inst` is the inline setjmp intrinsic. A longjmp back to
/// the setjmp site restores only the jmp_buf register set (x19-x28,
/// x29, sp, d8-d15), so for allocation the site clobbers the
/// caller-saved banks exactly like a call (C99 7.13.2.1p3 requires
/// values unmodified since setjmp to survive the second return).
pub(crate) fn is_setjmp_barrier(inst: &Inst) -> bool {
    matches!(
        inst,
        Inst::Intrinsic { kind, .. }
            if *kind == crate::badc_codegen::op::Intrinsic::SetjmpAArch64 as i64
                || *kind == crate::badc_codegen::op::Intrinsic::CoroSwitch as i64
    )
}

/// Whether the lowering of `inst` leaves the caller-saved registers
/// undefined, so a value live across it needs a callee-saved one: a
/// call, the inline setjmp, and a TLS address where the target's
/// lowering calls ([`tls_addr_is_call`]).
pub(crate) fn is_call_site(inst: &Inst, tls_addr_is_call: bool) -> bool {
    matches!(
        inst,
        Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. }
    ) || (tls_addr_is_call && matches!(inst, Inst::TlsAddr(_)))
        || is_setjmp_barrier(inst)
}

/// Whether an instruction defines an int / FP value or none at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResultKind {
    Int,
    Fp,
    /// An SVE predicate, which [`sve_alloc`] places.
    Pred,
    None,
}

/// Whether an instruction's result lives in the FP register file.
/// Used by `ssa_mem2reg` to keep a register-file-consistent rewrite:
/// an `I64` slot load is integer-classed, so a slot may be promoted
/// only when its stored values are integer-classed too.
pub(crate) fn produces_fp_result(inst: &Inst) -> bool {
    matches!(result_kind(inst), ResultKind::Fp)
}

/// Whether an instruction defines a value that needs a register or
/// spill slot. `Store` / `AllocaInit` and other side-effect-only insts
/// produce no placed value.
pub(crate) fn produces_value(inst: &Inst) -> bool {
    !matches!(result_kind(inst), ResultKind::None)
}

/// Whether an instruction's result is an SVE predicate, which the
/// coloring of the integer and FP files leaves to [`sve_alloc`].
pub(crate) fn produces_pred_result(inst: &Inst) -> bool {
    matches!(result_kind(inst), ResultKind::Pred)
}

/// The width of an FP-file value: a scalar, or a vector that spills to
/// two (128-bit) or four (256-bit) units. A `Scalable` value, an SVE
/// vector, takes one unit of the coloring; its slot then lies in the
/// VL-scaled region ([`sve_alloc`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum VecWidth {
    #[default]
    Scalar,
    V128,
    V256,
    V512,
    Scalable,
}

impl VecWidth {
    pub(crate) fn of_bytes(bytes: u8) -> Self {
        match bytes {
            16 => VecWidth::V128,
            32 => VecWidth::V256,
            64 => VecWidth::V512,
            _ => VecWidth::Scalar,
        }
    }

    pub(crate) fn of_load(kind: LoadKind) -> Self {
        match kind {
            LoadKind::V128 => VecWidth::V128,
            LoadKind::V256 => VecWidth::V256,
            LoadKind::V512 => VecWidth::V512,
            LoadKind::SveVector => VecWidth::Scalable,
            _ => VecWidth::Scalar,
        }
    }

    /// Spill units (8 bytes each) a value of this width takes.
    pub(crate) fn units(self) -> u32 {
        match self {
            VecWidth::Scalar | VecWidth::Scalable => 1,
            VecWidth::V128 => 2,
            VecWidth::V256 => 4,
            VecWidth::V512 => 8,
        }
    }
}

/// `Inst::Imm(0)` stands for the zero of every width, a vector's included.
/// A zero read as a vector operand -- a SIMD row's, a vector operation's, a
/// vector store's or phi's, an assembly statement's, or a vector passed or
/// returned in a register -- takes the widest such width, so a spill keeps
/// the whole vector: its slot is that wide, and the lowering zeroes every
/// cell of it. Readers of the scalar find zero in the slot's first cell as
/// before; in a register the vector forms extend it (`vmovq`, `fmov`).
pub(super) fn widen_vector_zeros(func: &FunctionSsa, wide: &mut [VecWidth]) {
    let zero = |v: ValueId| matches!(func.insts.get(v as usize), Some(Inst::Imm(0)));
    let demand = |v: ValueId, w: VecWidth, wide: &mut [VecWidth]| {
        if w > VecWidth::Scalar && zero(v) && w > wide[v as usize] {
            wide[v as usize] = w;
        }
    };
    let store_width = |kind: StoreKind| match kind {
        StoreKind::V128 => VecWidth::V128,
        StoreKind::V256 => VecWidth::V256,
        StoreKind::V512 => VecWidth::V512,
        _ => VecWidth::Scalar,
    };
    for inst in &func.insts {
        match inst {
            Inst::SimdVal { op, args, .. } => {
                let w = VecWidth::of_bytes(crate::badc_codegen::simd::get(*op).bytes);
                for &a in args {
                    demand(a, w, wide);
                }
            }
            Inst::VecBinop {
                bytes, lhs, rhs, ..
            } => {
                demand(*lhs, VecWidth::of_bytes(*bytes), wide);
                demand(*rhs, VecWidth::of_bytes(*bytes), wide);
            }
            Inst::VecInsert { vec, bytes, .. } | Inst::VecExtract { vec, bytes, .. } => {
                demand(*vec, VecWidth::of_bytes(*bytes), wide);
            }
            Inst::Store { value, kind, .. } | Inst::StoreLocal { value, kind, .. } => {
                demand(*value, store_width(*kind), wide);
            }
            Inst::Phi { incoming, kind } => {
                for &(_, v) in incoming {
                    demand(v, VecWidth::of_load(*kind), wide);
                }
            }
            Inst::InlineAsm { asm, args } => {
                for (op, &a) in asm.operands.iter().zip(args).filter(|(op, _)| op.value) {
                    demand(a, VecWidth::of_bytes(op.width), wide);
                }
            }
            // A part of 16 bytes or more is a vector: the others are eightbytes.
            Inst::AggParts { desc, parts, .. } => {
                let bytes = func.agg_descs[*desc as usize].size / parts.len().max(1) as u32;
                for &p in parts {
                    demand(p, VecWidth::of_bytes(bytes.min(64) as u8), wide);
                }
            }
            _ => {}
        }
    }
    // A copy of a widened zero is as wide.
    let mut changed = true;
    while changed {
        changed = false;
        for (v, inst) in func.insts.iter().enumerate() {
            if let Inst::Copy { value, .. } = inst
                && let Some(&w) = wide.get(*value as usize)
                && w > wide[v]
            {
                wide[v] = w;
                changed = true;
            }
        }
    }
}

/// Per value: its vector width.
pub(crate) fn wide_values(func: &FunctionSsa) -> Vec<VecWidth> {
    let mut wide: Vec<VecWidth> = func
        .insts
        .iter()
        .map(|inst| match inst {
            Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::Phi { kind, .. }
            | Inst::AsmOut { kind, .. }
            | Inst::ParamRef { kind, .. }
            | Inst::ParamPart { kind, .. }
            | Inst::RetPart { kind, .. } => VecWidth::of_load(*kind),
            Inst::Store { kind, .. } | Inst::StoreLocal { kind, .. } => match kind {
                StoreKind::V128 => VecWidth::V128,
                StoreKind::V256 => VecWidth::V256,
                StoreKind::V512 => VecWidth::V512,
                _ => VecWidth::Scalar,
            },
            Inst::InlineAsm { asm, .. } => asm
                .operands
                .iter()
                .find(|o| o.value && o.is_output)
                .map_or(VecWidth::Scalar, |o| VecWidth::of_bytes(o.width)),
            Inst::SimdVal { op, .. } => {
                let row = crate::badc_codegen::simd::get(*op);
                if crate::badc_codegen::simd::sve_result(*op).is_some() {
                    VecWidth::of_load(
                        crate::badc_codegen::simd::sve_result(*op).unwrap_or(LoadKind::I64),
                    )
                } else if row.form.returns_vector() {
                    VecWidth::of_bytes(row.ret_bytes())
                } else {
                    VecWidth::Scalar
                }
            }
            Inst::VecBinop { bytes, .. }
            | Inst::VecInsert { bytes, .. }
            | Inst::VecSplat { bytes, .. }
            | Inst::VecConst { bytes, .. } => VecWidth::of_bytes(*bytes),
            Inst::VecExtract { kind, .. } => VecWidth::of_load(*kind),
            Inst::Intrinsic { kind, .. } => sve_alloc::intrinsic_width(*kind),
            _ => VecWidth::Scalar,
        })
        .collect();
    // A copy may precede its source on the tape.
    let mut changed = true;
    while changed {
        changed = false;
        for (v, inst) in func.insts.iter().enumerate() {
            if let Inst::Copy { value, .. } = inst
                && let Some(&w) = wide.get(*value as usize)
                && w > wide[v]
            {
                wide[v] = w;
                changed = true;
            }
        }
    }
    wide
}

pub(crate) fn result_kind(inst: &Inst) -> ResultKind {
    use Inst::*;
    match inst {
        Imm(_)
        | Undef
        | ImmData(_)
        | ImmCode(_)
        | ImmExtCode(_)
        | BlockAddr(_)
        | LocalAddr(_)
        | TlsAddr(_)
        | ExceptionCode
        | ParentLocalAddr { .. } => ResultKind::Int,
        // A parameter seeded with an FP load kind arrives in an FP
        // argument register; classify it accordingly so the seed and
        // its consumers share the FP register file.
        ParamRef { kind, .. }
        | ParamPart { kind, .. }
        | RetPart { kind, .. }
        | AsmOut { kind, .. } => match kind {
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector => ResultKind::Fp,
            LoadKind::SvePredicate => ResultKind::Pred,
            _ => ResultKind::Int,
        },
        AggParts { .. } => ResultKind::None,
        Phi { kind, .. } => match kind {
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector => ResultKind::Fp,
            LoadKind::SvePredicate => ResultKind::Pred,
            _ => ResultKind::Int,
        },
        Copy { is_fp, .. } => {
            if *is_fp {
                ResultKind::Fp
            } else {
                ResultKind::Int
            }
        }
        Load { kind, .. } | LoadLocal { kind, .. } | SegLoad { kind, .. } => match kind {
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector => ResultKind::Fp,
            LoadKind::SvePredicate => ResultKind::Pred,
            _ => ResultKind::Int,
        },
        Store {
            kind:
                StoreKind::F32
                | StoreKind::F64
                | StoreKind::F80
                | StoreKind::F128
                | StoreKind::V128
                | StoreKind::V256
                | StoreKind::V512,
            ..
        }
        | StoreLocal {
            kind:
                StoreKind::F32
                | StoreKind::F64
                | StoreKind::F80
                | StoreKind::F128
                | StoreKind::V128
                | StoreKind::V256
                | StoreKind::V512,
            ..
        }
        | SegStore {
            kind:
                StoreKind::F32
                | StoreKind::F64
                | StoreKind::F80
                | StoreKind::F128
                | StoreKind::V128
                | StoreKind::V256
                | StoreKind::V512,
            ..
        } => ResultKind::Fp,
        Simd { .. } => ResultKind::None,
        VecBinop { .. } | VecInsert { .. } | VecSplat { .. } | VecConst { .. } => ResultKind::Fp,
        VecExtract { kind, .. } => match kind {
            LoadKind::F32 | LoadKind::F64 | LoadKind::V128 => ResultKind::Fp,
            _ => ResultKind::Int,
        },
        Select { kind, .. } => match kind {
            LoadKind::F32 | LoadKind::F64 => ResultKind::Fp,
            _ => ResultKind::Int,
        },
        SimdVal { op, .. } => match crate::badc_codegen::simd::sve_result(*op) {
            Some(LoadKind::SvePredicate) => ResultKind::Pred,
            _ if crate::badc_codegen::simd::get(*op).form.returns_vector() => ResultKind::Fp,
            _ if crate::badc_codegen::simd::sve_float_result(*op) => ResultKind::Fp,
            _ => ResultKind::Int,
        },
        Store { .. } | StoreLocal { .. } | StoreIndexed { .. } | SegStore { .. } => ResultKind::Int,
        LoadIndexed { kind, .. } => match kind {
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector => ResultKind::Fp,
            LoadKind::SvePredicate => ResultKind::Pred,
            _ => ResultKind::Int,
        },
        Binop { op, .. } | BinopI { op, .. } => match op {
            BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::FmulContractible | BinOp::Fdiv => {
                ResultKind::Fp
            }
            // FP comparisons return an integer 0/1.
            _ => ResultKind::Int,
        },
        Neg(_) => ResultKind::Int,
        Fneg(_) => ResultKind::Fp,
        Fma { .. } => ResultKind::Fp,
        MulAdd { .. } | ShiftOp { .. } | BitField { .. } | Udiv128 { .. } => ResultKind::Int,
        Extend { .. } => ResultKind::Int,
        Bswap { .. } | BitCount { .. } => ResultKind::Int,
        FpCast { kind, .. } => match kind {
            FpCastKind::FpToInt
            | FpCastKind::UFpToInt
            | FpCastKind::FpToIntSat
            | FpCastKind::UFpToIntSat
            | FpCastKind::FpBits => ResultKind::Int,
            FpCastKind::IntToFp
            | FpCastKind::UIntToFp
            | FpCastKind::F32ToF64
            | FpCastKind::F64ToF32
            | FpCastKind::BitsFp => ResultKind::Fp,
        },
        // C99 6.2.5p10: a call returning a floating-point scalar
        // delivers its value in the FP return register (xmm0 / d0),
        // so the call's result is FP-classed. `fp_return` is set by
        // the walker from the callee's return type.
        Call { call, .. } | CallIndirect { call, .. } => {
            let CallOperands { fp_return, .. } = &**call;
            if *fp_return {
                ResultKind::Fp
            } else {
                ResultKind::Int
            }
        }
        CallExt { call, .. } => {
            let CallOperands { fp_return, .. } = &**call;
            if *fp_return {
                ResultKind::Fp
            } else {
                ResultKind::Int
            }
        }
        Mcpy { .. } => ResultKind::Int,
        Mzero { .. } => ResultKind::None,
        // C11 7.17.7: the prior value (RMW) / boolean success (CAS) is
        // an integer scalar.
        AtomicRmw { .. } | AtomicCas { .. } | AtomicCas16 { .. } | AtomicLoad { .. } => {
            ResultKind::Int
        }
        AtomicStore { .. } => ResultKind::None,
        Intrinsic { kind, .. } => {
            use crate::badc_codegen::op::Intrinsic as I;
            // The unary FP math intrinsics (sqrt / fabs / floor / ceil /
            // trunc, C99 7.12.7 / 7.12.9) produce an FP value; the rest
            // yield an integer / pointer, but for the SVE accesses.
            match I::from_i64(*kind) {
                Some(i) if i.is_fp_unary() || i == I::BuiltinArgFp => ResultKind::Fp,
                Some(i) => match i.sve_result() {
                    Some(LoadKind::SveVector) => ResultKind::Fp,
                    Some(_) => ResultKind::Pred,
                    None if matches!(
                        i,
                        I::SveStoreZ | I::SveStoreP | I::CoroInit | I::CoroSwitch
                    ) =>
                    {
                        ResultKind::None
                    }
                    None if i.sve_lanes().is_some() => ResultKind::None,
                    None => ResultKind::Int,
                },
                None => ResultKind::Int,
            }
        }
        AllocaInit(_) | LifetimeEnd(_) => ResultKind::None,
        // A value output is the one register value an asm statement defines.
        InlineAsm { asm, .. } => match asm.operands.iter().find(|o| o.value && o.is_output) {
            Some(o) if matches!(o.constraint, crate::badc_codegen::ir::AsmConstraint::Fp) => {
                ResultKind::Fp
            }
            Some(_) => ResultKind::Int,
            None => ResultKind::None,
        },
    }
}

/// A call's arguments and their placements. An import's variadic count
/// is unknown here, so its arguments plan as fixed; the emitter, which
/// knows it, may place a variadic one differently.
pub(super) fn call_plan<'f>(
    func: &FunctionSsa,
    inst: &'f Inst,
    target: Target,
) -> Option<(
    &'f [ValueId],
    &'f crate::badc_codegen::ir::FpMask,
    crate::badc_codegen::CallPlan,
)> {
    let (args, callee_variadic, fixed_args, fp_arg_mask, arg_aggs, widths) = match inst {
        Inst::Call { call, .. } | Inst::CallExt { call, .. } | Inst::CallIndirect { call, .. } => {
            let CallOperands {
                arg_aggs,
                arg_widths,
                args,
                callee_variadic,
                fixed_args,
                fp_arg_mask,
                ..
            } = &**call;
            (
                args,
                *callee_variadic,
                *fixed_args,
                fp_arg_mask,
                arg_aggs,
                *arg_widths,
            )
        }
        _ => return None,
    };
    let abi = target.abi_for(inst.call_conv()?);
    let fixed = crate::badc_codegen::named_args(abi, callee_variadic, fixed_args, args.len());
    let aggs = emit_common::build_call_aggs(func, args, arg_aggs, abi);
    let plan = crate::badc_codegen::plan_call_args_aggs(
        args.len(),
        fixed,
        fp_arg_mask,
        abi,
        &aggs,
        false,
        widths,
    );
    Some((args, fp_arg_mask, plan))
}
