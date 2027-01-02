//! Operand register files, implicit clobbers, and instructions needing distinct registers.

use super::*;
use crate::badc_codegen::ssa::{emit_common, liveness, operands};

/// The register file an operand position takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OperandFile {
    /// An integer value: an address or an integer operation's operand.
    Int,
    /// An FP value, or an `Imm` as the constant's bit pattern.
    Fp,
    /// Either, the bits moved as they are; `fp` when the lowering reads the
    /// operand in an FP register.
    Either { fp: bool },
}

impl OperandFile {
    /// Whether the lowering reads the operand in an FP register.
    pub(crate) fn fp_reg(self) -> bool {
        matches!(self, Self::Fp | Self::Either { fp: true })
    }
}

/// `f(v, file)` per operand `v` of `inst`, `file` the one its position
/// takes, an FP register at `v`'s precision. Rebuilt phi incomes are skipped.
pub(crate) fn operand_files(
    func: &FunctionSsa,
    inst: &Inst,
    f: &mut impl FnMut(ValueId, OperandFile),
) {
    use OperandFile::{Either, Fp, Int};
    let single = |v: ValueId| func.is_f32(v);
    // A narrow store writes an integer's low bits; a float store takes
    // either precision, a wider one a double.
    let stored = |kind: StoreKind, v: ValueId| match kind {
        StoreKind::I8 | StoreKind::I16 | StoreKind::I32 => Int,
        StoreKind::F32 => Either { fp: true },
        StoreKind::F64 | StoreKind::F128 => Either { fp: !single(v) },
        _ => Either { fp: false },
    };
    fn fp_args(func: &FunctionSsa, call: &CallOperands, f: &mut impl FnMut(ValueId, OperandFile)) {
        for (i, &a) in call.args.iter().enumerate() {
            let fp = call.fp_arg_mask.has(i) && call.arg_aggs.get(i).copied().flatten().is_none();
            let whole = func
                .insts
                .get(a as usize)
                .is_some_and(|d| !matches!(d, Inst::AggParts { .. }) && d.sve_kind().is_none());
            f(a, if whole { by_fp(fp) } else { Either { fp } });
        }
    }
    fn by_fp(fp: bool) -> OperandFile {
        if fp {
            OperandFile::Fp
        } else {
            OperandFile::Int
        }
    }
    match inst {
        Inst::Binop { op, lhs, rhs } => {
            let file = by_fp(crate::badc_codegen::ir::is_fp_op(*op));
            f(*lhs, file);
            f(*rhs, file);
        }
        Inst::Fneg(v) => f(*v, Fp),
        Inst::Fma { a, b, c, .. } => {
            f(*a, Fp);
            f(*b, Fp);
            f(*c, Fp);
        }
        Inst::FpCast { kind, value } => f(
            *value,
            match kind {
                FpCastKind::FpToInt
                | FpCastKind::UFpToInt
                | FpCastKind::FpToIntSat
                | FpCastKind::UFpToIntSat
                | FpCastKind::FpBits => Fp,
                FpCastKind::F32ToF64 => Either { fp: single(*value) },
                FpCastKind::F64ToF32 => Either {
                    fp: !single(*value),
                },
                FpCastKind::IntToFp | FpCastKind::UIntToFp | FpCastKind::BitsFp => Int,
            },
        ),
        Inst::Store {
            addr,
            value,
            kind,
            pc_rel,
            ..
        }
        | Inst::SegStore {
            addr,
            value,
            kind,
            pc_rel,
            ..
        } => {
            if !pc_rel {
                f(*addr, Int);
            }
            f(*value, stored(*kind, *value));
        }
        Inst::StoreLocal { value, kind, .. } => f(*value, stored(*kind, *value)),
        Inst::StoreIndexed {
            base,
            index,
            value,
            kind,
            ..
        } => {
            f(*base, Int);
            f(*index, Int);
            let narrow = matches!(kind, StoreKind::I8 | StoreKind::I16 | StoreKind::I32);
            f(*value, if narrow { Int } else { Either { fp: false } });
        }
        Inst::Copy { value, is_fp } => f(*value, Either { fp: *is_fp }),
        Inst::Call { call, .. } | Inst::CallExt { call, .. } => fp_args(func, call, f),
        Inst::CallIndirect { target, call, .. } => {
            f(*target, Int);
            fp_args(func, call, f);
        }
        Inst::Intrinsic { kind, args }
            if crate::badc_codegen::op::Intrinsic::from_i64(*kind)
                .is_some_and(|i| i.is_fp_unary()) =>
        {
            args.iter().for_each(|&a| f(a, Fp));
        }
        Inst::Phi { incoming, kind } => {
            for &(_, v) in incoming {
                if !emit_common::phi_income_reads_no_place(func, *kind, v) {
                    f(
                        v,
                        Either {
                            fp: produces_fp_result(inst),
                        },
                    );
                }
            }
        }
        Inst::AggParts { parts, fp_mask, .. } => {
            for (k, &p) in parts.iter().enumerate() {
                f(
                    p,
                    Either {
                        fp: fp_mask >> k & 1 != 0,
                    },
                );
            }
        }
        Inst::Select { cond, a, b, kind } => {
            let file = match kind {
                LoadKind::F32 | LoadKind::F64 => Fp,
                _ => Either { fp: false },
            };
            f(*cond, Int);
            f(*a, file);
            f(*b, file);
        }
        Inst::VecSplat { value, kind, .. } => {
            let fp = match *kind {
                StoreKind::F32 => single(*value),
                StoreKind::F64 => !single(*value),
                _ => false,
            };
            f(*value, Either { fp });
        }
        Inst::SimdVal { op, args, .. } => match crate::badc_codegen::simd::get(*op).sem {
            crate::badc_codegen::simd::Sem::ByElement(
                crate::badc_codegen::simd::Sem::Float(_, w, _)
                | crate::badc_codegen::simd::Sem::FloatFma(w, ..),
                _,
            ) if !args.is_empty() => {
                let last = args.len() - 1;
                for &a in &args[..last] {
                    f(a, Either { fp: false });
                }
                let e = args[last];
                let fp = if *w == 4 { single(e) } else { !single(e) };
                f(e, Either { fp });
            }
            _ => for_each_operand(inst, |v| f(v, Either { fp: false })),
        },
        Inst::Load { .. }
        | Inst::SegLoad { .. }
        | Inst::LoadIndexed { .. }
        | Inst::AtomicLoad { .. }
        | Inst::Mcpy { .. }
        | Inst::Mzero { .. }
        | Inst::BinopI { .. }
        | Inst::ShiftOp { .. }
        | Inst::MulAdd { .. }
        | Inst::Udiv128 { .. }
        | Inst::Neg(_)
        | Inst::Extend { .. }
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::BitField { .. }
        | Inst::ParentLocalAddr { .. } => for_each_operand(inst, |v| f(v, Int)),
        Inst::AtomicRmw { addr, value, .. } | Inst::AtomicStore { addr, value, .. } => {
            f(*addr, Int);
            f(*value, Either { fp: false });
        }
        Inst::MaskedStore {
            addr, mask, value, ..
        } => {
            f(*addr, Int);
            f(*mask, Either { fp: false });
            f(*value, Either { fp: false });
        }
        Inst::AtomicCas {
            addr,
            expected,
            desired,
            ..
        }
        | Inst::AtomicCas16 {
            addr,
            expected,
            desired,
            ..
        } => {
            f(*addr, Int);
            f(*expected, Either { fp: false });
            f(*desired, Either { fp: false });
        }
        _ => for_each_operand(inst, |v| f(v, Either { fp: false })),
    }
}

/// Take the phi incomes whose edge move reads no place off the use counts.
pub(crate) fn drop_unread_incomes(func: &FunctionSsa, use_counts: &mut alloc::sync::Arc<Vec<u32>>) {
    for (i, inst) in func.insts.iter().enumerate() {
        // Dead phis contributed no reads, even of a shared literal.
        if use_counts[i] == 0 {
            continue;
        }
        let Inst::Phi { incoming, kind } = inst else {
            continue;
        };
        for &(_, v) in incoming {
            if emit_common::phi_income_reads_no_place(func, *kind, v) {
                let c = &mut operands::edit_counts(use_counts)[v as usize];
                *c = c.saturating_sub(1);
            }
        }
    }
}

/// The x86-64 registers some lowerings use implicitly.
pub(super) const X86_RAX: u8 = 0;
pub(super) const X86_RCX: u8 = 1;
pub(super) const X86_RDX: u8 = 2;

/// A shift or rotate.
fn is_shift_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror | BinOp::Ror32
    )
}

/// A rotate, whose variable count x86-64 reads in cl: the shifts take
/// the BMI2 `shlx` / `shrx` / `sarx` forms instead, which read the
/// count in any register.
pub(super) fn is_cl_shift_op(op: BinOp) -> bool {
    matches!(op, BinOp::Ror | BinOp::Ror32)
}

/// The accumulator operand of an accumulating SIMD instruction, if any.
pub(super) fn simd_accum_operand(inst: &Inst, target: Target) -> Option<ValueId> {
    match inst {
        Inst::SimdVal { op, args, .. } => {
            let row = crate::badc_codegen::simd::get(*op);
            let is_acc = match row.sem {
                crate::badc_codegen::simd::Sem::Eor3 | crate::badc_codegen::simd::Sem::Bcax => {
                    false
                }
                crate::badc_codegen::simd::Sem::BlendVar(_) if target.is_x86_64() => false,
                crate::badc_codegen::simd::Sem::PairAddLongAcc(..) => true,
                _ => matches!(
                    row.form,
                    crate::badc_codegen::simd::Form::Vvv | crate::badc_codegen::simd::Form::VvvI
                ),
            };
            is_acc.then(|| args.first().copied()).flatten()
        }
        _ => None,
    }
}

/// The vector operand of a lane-0 floating-point extract, which shares its
/// register number when the vector dies at the extract.
pub(super) fn low_fp_extract_operand(inst: &Inst) -> Option<ValueId> {
    match *inst {
        Inst::VecExtract {
            vec,
            off: 0,
            kind: LoadKind::F32 | LoadKind::F64,
            ..
        } => Some(vec),
        _ => None,
    }
}

/// The operands x86-64 may write the result of `inst` over, in its two-address
/// forms; an `add` takes `lea`, a shift by a register BMI2's `shlx` family.
pub(super) fn x86_two_address(inst: &Inst) -> [Option<ValueId>; 3] {
    let (op, lhs, rhs) = match *inst {
        Inst::Binop { op, lhs, rhs } => (op, lhs, Ok(rhs)),
        Inst::BinopI { op, lhs, rhs_imm } => (op, lhs, Err(rhs_imm)),
        // `cmov` overwrites its destination, which may hold either arm:
        // the lowering inverts the condition for the other.
        Inst::Select { a, b, kind, .. } if !matches!(kind, LoadKind::F32 | LoadKind::F64) => {
            return [Some(a), Some(b), None];
        }
        Inst::SimdVal { .. } => return [simd_accum_operand(inst, Target::LinuxX64), None, None],
        // The 132, 213 and 231 forms write any of the three operands.
        Inst::Fma { a, b, c, .. } => return [Some(c), Some(a), Some(b)],
        _ => return [None; 3],
    };
    let fits = |k: i64| i32::try_from(k).is_ok();
    match (op, rhs) {
        (BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Mul, Ok(r)) => [Some(lhs), Some(r), None],
        (BinOp::Sub, Ok(_)) => [Some(lhs), None, None],
        (BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror, Err(k)) if (0..64).contains(&k) => {
            [Some(lhs), None, None]
        }
        (BinOp::Ror32, Err(k)) if (0..32).contains(&k) => [Some(lhs), None, None],
        (BinOp::Or | BinOp::Xor, Err(k)) if fits(k) => [Some(lhs), None, None],
        (BinOp::And, Err(k)) if fits(k) && k != 0xffff_ffff => [Some(lhs), None, None],
        (BinOp::Mul, Err(k)) if k > 0 && (k as u64).is_power_of_two() => [Some(lhs), None, None],
        _ => [None; 3],
    }
}

/// A division, a remainder or a high multiply, which x86-64 computes in
/// rdx:rax.
fn is_rdx_rax_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu | BinOp::Mulh | BinOp::Mulhu
    )
}

/// The registers x86-64's lowering of `inst` writes besides its result, as
/// a mask: rcx for a rotate or an out-of-range immediate shift, rdx:rax
/// for a division, a remainder, a high multiply, `Udiv128` and the `rdtsc`
/// of the counter read, rax for the `CMPXCHG` of a compare-exchange and of
/// a bitwise read-modify-write.
pub(crate) fn x86_implicit_writes(inst: &Inst) -> u16 {
    match *inst {
        Inst::Intrinsic { kind, .. }
            if kind == crate::badc_codegen::op::Intrinsic::CycleCounter as i64 =>
        {
            (1 << X86_RAX) | (1 << X86_RDX)
        }
        Inst::Binop { op, .. } if is_cl_shift_op(op) => 1 << X86_RCX,
        Inst::BinopI { op, rhs_imm, .. } if is_shift_op(op) && !(0..64).contains(&rhs_imm) => {
            1 << X86_RCX
        }
        Inst::Binop { op, .. } if is_rdx_rax_op(op) => (1 << X86_RAX) | (1 << X86_RDX),
        Inst::Udiv128 { .. } => (1 << X86_RAX) | (1 << X86_RDX),
        Inst::AtomicCas { .. } => 1 << X86_RAX,
        Inst::AtomicRmw { op, .. } if cmpxchg_rmw(op) => 1 << X86_RAX,
        _ => 0,
    }
}

/// Keep an atomic's result off the registers of the operands its lowering
/// reads after writing the result's register: a compare-exchange puts its
/// comparand there ahead of reading the address and the desired value,
/// and on x86-64 a read-modify-write stages its operand there ahead of
/// reading the address, and a `CMPXCHG` retry rereads the operand.
pub(super) fn atomic_apart(
    func: &FunctionSsa,
    target: Target,
    node_of: &[ValueId],
    apart: &mut Vec<Vec<ValueId>>,
) {
    for (v, inst) in func.insts.iter().enumerate() {
        let (first, second) = match *inst {
            Inst::AtomicCas { addr, desired, .. } => (addr, desired),
            Inst::AtomicRmw {
                op, addr, value, ..
            } if target.is_x86_64() => (addr, if cmpxchg_rmw(op) { value } else { addr }),
            _ => continue,
        };
        if apart.is_empty() {
            apart.resize(func.insts.len(), Vec::new());
        }
        let a = node_of[v];
        for o in [first, second] {
            let b = node_of[o as usize];
            if a != b && !apart[a as usize].contains(&b) {
                apart[a as usize].push(b);
                apart[b as usize].push(a);
            }
        }
    }
}

/// Keep an accumulating SIMD instruction's result off its non-accumulator
/// operands so neither backend bounces through a scratch vector register.
pub(super) fn simd_accum_apart(
    func: &FunctionSsa,
    target: Target,
    node_of: &[ValueId],
    apart: &mut Vec<Vec<ValueId>>,
) {
    let n = func.insts.len();
    for (v, inst) in func.insts.iter().enumerate() {
        let Inst::SimdVal { args, .. } = inst else {
            continue;
        };
        let Some(acc) = simd_accum_operand(inst, target) else {
            continue;
        };
        if (acc as usize) >= n || args.len() < 2 {
            continue;
        }
        if apart.is_empty() {
            apart.resize(n, Vec::new());
        }
        let (a, tied) = (node_of[v], node_of[acc as usize]);
        for &arg in &args[1..] {
            if (arg as usize) >= n {
                continue;
            }
            let b = node_of[arg as usize];
            if a != b && b != tied && !apart[a as usize].contains(&b) {
                apart[a as usize].push(b);
                apart[b as usize].push(a);
            }
        }
    }
}

/// Keep intervening pure defs off the stored register of a pairable AArch64
/// store so the emitter can sink the first store into `stp`.
pub(super) fn a64_store_pair_apart(
    func: &FunctionSsa,
    use_counts: &[u32],
    imm_store: &[bool],
    node_of: &[ValueId],
    apart: &mut Vec<Vec<ValueId>>,
) {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Base {
        Addr(ValueId),
        Local,
    }
    let pair_store = |v: ValueId| -> Option<(Base, i64, StoreKind, i64, ValueId)> {
        if use_counts[v as usize] != 0 {
            return None;
        }
        let width = |kind: StoreKind, value: ValueId| -> Option<i64> {
            match kind {
                StoreKind::I64 | StoreKind::F64 => Some(8),
                StoreKind::I32 => Some(4),
                StoreKind::F32 if func.is_f32(value) => Some(4),
                _ => None,
            }
        };
        match func.insts[v as usize] {
            Inst::Store {
                addr,
                disp,
                value,
                kind,
                volatile: false,
                align: 0,
                pc_rel: false,
            } => Some((
                Base::Addr(addr),
                i64::from(disp),
                kind,
                width(kind, value)?,
                value,
            )),
            Inst::StoreLocal {
                off,
                disp,
                value,
                kind,
                volatile: false,
                ..
            } => Some((
                Base::Local,
                off + i64::from(disp),
                kind,
                width(kind, value)?,
                value,
            )),
            _ => None,
        }
    };
    let is_pure = |inst: &Inst| match inst {
        Inst::Imm(_)
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::LocalAddr(_)
        | Inst::Copy { .. }
        | Inst::Extend { .. }
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::BitField { .. }
        | Inst::ShiftOp { .. }
        | Inst::MulAdd { .. }
        | Inst::Fma { .. }
        | Inst::Select { .. } => true,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            !matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
        }
        _ => false,
    };
    let n = func.insts.len();
    for block in &func.blocks {
        let end = block.inst_range.end;
        for v1 in block.inst_range.clone() {
            if imm_store[v1 as usize] {
                continue;
            }
            let Some((base1, off1, kind1, w1, val1)) = pair_store(v1) else {
                continue;
            };
            let limit = end.min(v1 + 7);
            for v2 in (v1 + 1)..limit {
                if let Some((base2, off2, kind2, w2, _)) = pair_store(v2) {
                    if base1 == base2 && kind1 == kind2 && w1 == w2 && (off2 - off1).abs() == w1 {
                        let min_off = off1.min(off2);
                        let in_range = match base1 {
                            Base::Addr(_) => {
                                min_off % w1 == 0 && (-64..64).contains(&(min_off / w1))
                            }
                            Base::Local => min_off % w1 == 0,
                        };
                        if in_range {
                            if apart.is_empty() {
                                apart.resize(n, Vec::new());
                            }
                            let a = node_of[val1 as usize];
                            for u in (v1 + 1)..v2 {
                                if produces_value(&func.insts[u as usize]) {
                                    let b = node_of[u as usize];
                                    if a != b && !apart[a as usize].contains(&b) {
                                        apart[a as usize].push(b);
                                        apart[b as usize].push(a);
                                    }
                                }
                            }
                        }
                    }
                    break;
                }
                if !is_pure(&func.insts[v2 as usize]) {
                    break;
                }
            }
        }
    }
}

/// Each value output of an asm statement, and each input carrying a value
/// into a register, with its register in `op_reg`.
pub(crate) fn asm_operand_hints(
    func: &FunctionSsa,
    asm: &crate::badc_codegen::ir::AsmBlock,
    args: &[ValueId],
    site: ValueId,
    op_reg: &[Option<u8>],
) -> Vec<(ValueId, u8)> {
    use crate::badc_codegen::ir::AsmConstraint as C;
    let inputs = asm
        .operands
        .iter()
        .zip(args)
        .enumerate()
        .filter(|(_, (op, _))| {
            !op.is_output
                && !op.static_arg
                && matches!(
                    op.constraint,
                    C::Reg | C::Fixed(_) | C::Match(_) | C::RegOrImm { .. } | C::Fp
                )
        })
        .map(|(i, (_, &a))| (i, a));
    func.asm_output_values(site)
        .into_iter()
        .chain(inputs)
        .filter(|&(_, v)| v != NO_VALUE)
        .filter_map(|(i, v)| op_reg.get(i).copied().flatten().map(|r| (v, r)))
        .collect()
}

/// Hint asm operands to the registers of their statement ([`asm_operand_hints`]).
pub(super) fn populate_asm_operand_hints(
    func: &FunctionSsa,
    target: Target,
    fixed: FixedRegs,
    hints: &mut [Option<u8>],
) {
    for (site, inst) in func.insts.iter().enumerate() {
        let Inst::InlineAsm { asm, args } = inst else {
            continue;
        };
        let site = site as ValueId;
        let outs = if target.is_aarch64() {
            crate::badc_codegen::aarch64::emit::asm_staged_hints(func, asm, args, site, fixed)
        } else {
            crate::badc_codegen::x86_64::emit::asm_hints(func, asm, args, site, fixed, target)
        };
        for (v, r) in outs {
            hints[v as usize].get_or_insert(r);
        }
    }
}

/// Keep a bound x86-64 inline asm statement's read-write output off its
/// other inputs' registers, which its input's move would copy aside first.
pub(super) fn asm_rw_apart(
    func: &FunctionSsa,
    target: Target,
    fixed: FixedRegs,
    node_of: &[ValueId],
    apart: &mut Vec<Vec<ValueId>>,
) {
    use crate::badc_codegen::ir::AsmConstraint;
    for (site, inst) in func.insts.iter().enumerate() {
        let Inst::InlineAsm { asm, args } = inst else {
            continue;
        };
        let Some((k, v)) = func
            .asm_output_values(site as ValueId)
            .into_iter()
            .find(|&(k, v)| asm.operands[k].is_rw && v != NO_VALUE)
        else {
            continue;
        };
        if !crate::badc_codegen::x86_64::emit::asm_binds_directly(func, asm, args, fixed, target) {
            continue;
        }
        if apart.is_empty() {
            apart.resize(func.insts.len(), Vec::new());
        }
        let (a, tied) = (node_of[v as usize], node_of[args[k] as usize]);
        for (op, &arg) in asm.operands.iter().zip(args) {
            if op.is_output || op.static_arg || matches!(op.constraint, AsmConstraint::Imm) {
                continue;
            }
            let b = node_of[arg as usize];
            if a != b && b != tied && !apart[a as usize].contains(&b) {
                apart[a as usize].push(b);
                apart[b as usize].push(a);
            }
        }
    }
}

/// Per value: an `Imm` placed in the register an earlier `Imm` of the same
/// constant in its block was placed in, with only instructions between
/// whose lowering writes no register but its result's, and on x86-64 its
/// scratch, none of them that one: the register still holds the constant.
/// After the earlier `Imm`'s last read no value holds the register, so an
/// x86-64 site may take it as scratch. Also a zero only the inserts of a
/// lane of 4 bytes or more at byte 0 read, as their vector: their lowering
/// clears the bytes above the lane and reads no zero.
pub(super) fn imm_already_held(
    func: &FunctionSsa,
    places: &[Place],
    use_counts: &[u32],
    sites: Option<&ScratchSites>,
    target: Target,
) -> Vec<bool> {
    let mut held = vec![false; func.insts.len()];
    let mut base_reads = vec![0u32; func.insts.len()];
    for (i, inst) in func.insts.iter().enumerate() {
        if let Inst::VecInsert {
            vec, off: 0, kind, ..
        } = *inst
            && use_counts.get(i).copied().unwrap_or(0) > 0
            && matches!(
                kind,
                StoreKind::I32 | StoreKind::F32 | StoreKind::I64 | StoreKind::F64 | StoreKind::V128
            )
            && let Some(n) = base_reads.get_mut(vec as usize)
        {
            *n += 1;
        }
    }
    let place = |v: usize| places.get(v).copied().unwrap_or(Place::None);
    for block in &func.blocks {
        // The registers known to hold a constant, with it.
        let mut known: Vec<(u8, i64)> = Vec::new();
        for v in block.inst_range.clone().map(|v| v as usize) {
            let inst = &func.insts[v];
            if use_counts.get(v).copied().unwrap_or(0) == 0 && inst.is_pure() {
                continue;
            }
            if matches!(inst, Inst::Imm(0)) && base_reads[v] > 0 && base_reads[v] == use_counts[v] {
                held[v] = true;
                continue;
            }
            if let (&Inst::Imm(k), Place::IntReg(r)) = (inst, place(v)) {
                held[v] = known.contains(&(r, k));
                known.retain(|e| e.0 != r);
                known.push((r, k));
                continue;
            }
            let quiet = matches!(
                inst,
                Inst::ImmData(_)
                    | Inst::ImmCode(_)
                    | Inst::LocalAddr(_)
                    | Inst::Load { .. }
                    | Inst::LoadLocal { .. }
                    | Inst::LoadIndexed { .. }
                    | Inst::Store { .. }
                    | Inst::StoreLocal { .. }
                    | Inst::StoreIndexed { .. }
                    | Inst::Binop { .. }
                    | Inst::BinopI { .. }
                    | Inst::Extend { .. }
                    | Inst::Copy { .. }
                    | Inst::Neg(_)
                    | Inst::Select { .. }
            ) || inst.is_lifetime_marker();
            if !quiet {
                known.clear();
                continue;
            }
            let mut implicit = if target.is_x86_64() {
                x86_implicit_writes(inst)
            } else {
                0
            };
            implicit |= sites.map_or(0, |s| s.unheld_scratch(v));
            let written = match place(v) {
                Place::IntReg(r) => Some(r),
                _ => None,
            };
            known.retain(|&(r, _)| Some(r) != written && u64::from(implicit) >> r & 1 == 0);
        }
    }
    held
}

/// The immediate an x86-64 locked operation on `width` bytes encodes for
/// the `Imm` `value`: its low bytes, sign-extended from 32 bits at 8.
pub(crate) fn atomic_immediate(func: &FunctionSsa, value: ValueId, width: u8) -> Option<i32> {
    let Some(&Inst::Imm(k)) = func.insts.get(value as usize) else {
        return None;
    };
    match width {
        1 => Some(k as i8 as i32),
        2 => Some(k as i16 as i32),
        4 => Some(k as i32),
        _ => i32::try_from(k).ok(),
    }
}

/// Whether x86-64 lowers a read-modify-write of `op` whose prior contents
/// are read as a `CMPXCHG` retry: the bitwise operators, which have no
/// fetching locked form.
pub(crate) fn cmpxchg_rmw(op: AtomicRmwOp) -> bool {
    matches!(op, AtomicRmwOp::And | AtomicRmwOp::Or | AtomicRmwOp::Xor)
}

/// x86-64 register preferences the colorer honors among free caller-saved
/// registers. `apart[root]` keeps the result of a non-commutative `op dst,
/// rhs` (`sub`, `subsd`, `divsd`, a rotate) off the register of `rhs`, which
/// the emitter would copy aside first. A rotate reads a register count in
/// cl: the count is hinted to rcx, and `avoid[v]` holds rcx for the
/// rotate's result and operand. A division takes its dividend in rax and
/// leaves the quotient there and the remainder in rdx, which the hints
/// follow; its divisor avoids rdx:rax. The values live across an
/// instruction avoid the registers it writes
/// ([`x86_implicit_writes`]), a count excepted for rcx.
pub(super) fn x86_preferences(
    func: &FunctionSsa,
    liveness: &liveness::Liveness,
    node_of: &[ValueId],
    depth: &[u32],
    hints: &mut [Option<u8>],
) -> (Vec<Vec<ValueId>>, Vec<u64>, Vec<u64>) {
    let n = func.insts.len();
    let binop = |inst: &Inst| match *inst {
        Inst::Binop { op, lhs, rhs } if (lhs as usize) < n && (rhs as usize) < n => {
            Some((op, lhs, rhs))
        }
        _ => None,
    };
    let mut is_count = vec![false; n];
    let mut udiv_divisors: Vec<ValueId> = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        // A `CMPXCHG` leaves the prior contents in rax; `div` reads rdx:rax.
        // A result's fixed register outranks a reader's hint: either saves
        // one move, and only the result's can always be taken.
        match *inst {
            Inst::AtomicCas { .. } => {
                hints[v] = Some(X86_RAX);
            }
            Inst::Udiv128 { hi, lo, divisor }
                if [hi, lo, divisor].iter().all(|&o| (o as usize) < n) =>
            {
                hints[v] = Some(X86_RAX);
                hints[lo as usize].get_or_insert(X86_RAX);
                hints[hi as usize].get_or_insert(X86_RDX);
                udiv_divisors.push(divisor);
            }
            Inst::AtomicRmw { op, .. } if cmpxchg_rmw(op) => {
                hints[v] = Some(X86_RAX);
            }
            _ => {}
        }
        let Some((op, lhs, rhs)) = binop(inst) else {
            continue;
        };
        if is_cl_shift_op(op) {
            is_count[rhs as usize] = true;
            hints[rhs as usize].get_or_insert(X86_RCX);
        } else if is_rdx_rax_op(op) {
            hints[lhs as usize].get_or_insert(X86_RAX);
            let high = matches!(op, BinOp::Mod | BinOp::Modu | BinOp::Mulh | BinOp::Mulhu);
            hints[v] = Some(if high { X86_RDX } else { X86_RAX });
        }
    }
    let mut apart: Vec<Vec<ValueId>> = vec![Vec::new(); n];
    let mut avoid: Vec<u64> = vec![0; n];
    let rcx = 1u64 << X86_RCX;
    let rdx_rax = (1u64 << X86_RAX) | (1u64 << X86_RDX);
    let mut keep_out = |u: ValueId, regs: u64| {
        let regs = if is_count[u as usize] {
            regs & !rcx
        } else {
            regs
        };
        if !produces_fp_result(&func.insts[u as usize]) {
            avoid[u as usize] |= regs;
        }
    };
    for &d in &udiv_divisors {
        keep_out(d, rdx_rax);
    }
    for (v, inst) in func.insts.iter().enumerate() {
        let Some((op, lhs, rhs)) = binop(inst) else {
            continue;
        };
        if is_rdx_rax_op(op) {
            keep_out(rhs, rdx_rax);
        }
        if !is_cl_shift_op(op) && !matches!(op, BinOp::Sub | BinOp::Fsub | BinOp::Fdiv) {
            continue;
        }
        let (a, b) = (node_of[v], node_of[rhs as usize]);
        if a != b && !apart[a as usize].contains(&b) {
            apart[a as usize].push(b);
            apart[b as usize].push(a);
        }
        if is_cl_shift_op(op) {
            keep_out(v as ValueId, rcx);
            keep_out(lhs, rcx);
        }
    }
    let writes = |inst: &Inst| x86_implicit_writes(inst) != 0;
    let block_of = crate::badc_codegen::passes::constfold_branch::block_index(func);
    let mut in_loop: Vec<u64> = vec![0; n];
    for (site, live) in liveness.values_live_after(func, &writes) {
        let regs = u64::from(x86_implicit_writes(&func.insts[site as usize]));
        let looped = (block_of.get(site as usize))
            .and_then(|&b| depth.get(b as usize))
            .is_some_and(|&d| d > 0);
        for u in live {
            keep_out(u, regs);
            if looped && !produces_fp_result(&func.insts[u as usize]) {
                in_loop[u as usize] |= regs;
            }
        }
    }
    (apart, avoid, in_loop)
}
