//! Contract an integer multiply feeding an add or a subtract into a
//! single multiply-accumulate (`Inst::MulAdd`).
//!
//! Recognized shapes, where `m = Binop(Mul, a, b)` is read by exactly
//! the add / sub being rewritten:
//!
//! ```text
//!   r = Binop(Add, m, c)   ->  MulAdd { a, b, c, neg_product: false }
//!   r = Binop(Add, c, m)   ->  MulAdd { a, b, c, neg_product: false }
//!   r = Binop(Sub, c, m)   ->  MulAdd { a, b, c, neg_product: true }
//! ```
//!
//! `Binop(Sub, m, c)` -- `a*b - c` -- has no fused form: AArch64's
//! `msub` subtracts the product from the addend, not the reverse.
//!
//! Two's-complement multiply and add agree modulo 2^64 whether or not
//! the product passes through a register of its own, so unlike the
//! floating-point contraction in `fma` this one changes no value.
//!
//! A product with a second reader stays where it is; the rewrite is in
//! place at the add / sub's value id and leaves the `Mul` for the
//! per-arch emit's `use_counts` zero-skip path.
//!
//! Only a target with a three-operand multiply-accumulate runs this.
//! x86-64 lowers the node back to the `imul` pair it replaced (see the
//! emit), and holding both multiplicands live to the accumulate rather
//! than the product costs it: +17 instructions over `tests/snapshots`,
//! against -45 on aarch64.

use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, ValueId};
use crate::badc_codegen::ssa::operands::compute_use_counts;

type ImmRewrite = (usize, i64);

/// `(a, b, imm_rewrite)` when `idx` names a `Mul` whose only reader is the
/// instruction being rewritten. A `BinopI(Mul)` whose multiplier would
/// materialize into a register turns into `Inst::Imm(k)` in place so `msub` /
/// `madd` consumes it directly and LICM can hoist the constant.
fn single_use_mul(
    func: &FunctionSsa,
    counts: &[u32],
    idx: ValueId,
) -> Option<(ValueId, ValueId, Option<ImmRewrite>)> {
    if counts.get(idx as usize).copied().unwrap_or(0) != 1 {
        return None;
    }
    match func.insts.get(idx as usize)? {
        Inst::Binop {
            op: BinOp::Mul,
            lhs,
            rhs,
        } => Some((*lhs, *rhs, None)),
        Inst::BinopI {
            op: BinOp::Mul,
            lhs,
            rhs_imm,
        } if *rhs_imm != 0
            && *rhs_imm != 1
            && *rhs_imm != -1
            && !(*rhs_imm > 0 && (*rhs_imm as u64).is_power_of_two())
            && !(*rhs_imm > 2 && ((*rhs_imm as u64) - 1).is_power_of_two()) =>
        {
            Some((*lhs, idx, Some((idx as usize, *rhs_imm))))
        }
        _ => None,
    }
}

/// Effective loop depth of each value: 0 for operand-free materializations,
/// the maximum operand effective depth for pure non-trapping integer
/// arithmetic, and the defining block's loop depth for everything else.
/// Returns `None` when the function has no loops.
fn effective_loop_depths(func: &FunctionSsa) -> Option<Vec<u32>> {
    if func.blocks.len() < 2 {
        return None;
    }
    let bdepth = super::layout::loop_depths(func);
    if bdepth.iter().all(|&d| d == 0) {
        return None;
    }
    let n = func.insts.len();
    let mut blk_d = alloc::vec![0u32; n];
    let mut eff = alloc::vec![0u32; n];
    for (b, block) in func.blocks.iter().enumerate() {
        let d = bdepth[b];
        for v in block.inst_range.clone() {
            let vi = v as usize;
            blk_d[vi] = d;
            eff[vi] = if matches!(
                func.insts[vi],
                Inst::Imm(_) | Inst::LocalAddr(_) | Inst::ImmData(_) | Inst::ImmCode(_)
            ) {
                0
            } else {
                d
            };
        }
    }
    let hoistable = |inst: &Inst| match *inst {
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => matches!(
            op,
            BinOp::Or
                | BinOp::Xor
                | BinOp::And
                | BinOp::Shl
                | BinOp::Shr
                | BinOp::Shru
                | BinOp::Ror
                | BinOp::Ror32
                | BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Mulh
                | BinOp::Mulhu
        ),
        Inst::Extend { .. }
        | Inst::Neg(_)
        | Inst::MulAdd { .. }
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. }
        | Inst::Bswap { .. }
        | Inst::BitCount { .. } => true,
        _ => false,
    };
    for _ in 0..8 {
        let mut changed = false;
        for (vi, inst) in func.insts.iter().enumerate() {
            if eff[vi] == 0 || !hoistable(inst) {
                continue;
            }
            let mut max_op = 0u32;
            inst.for_each_operand(|o| {
                if let Some(&d) = eff.get(o as usize) {
                    max_op = max_op.max(d);
                }
            });
            let next = max_op.min(blk_d[vi]);
            if next < eff[vi] {
                eff[vi] = next;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    Some(eff)
}

/// Whether contracting `a * b` with `c` keeps `a * b` at the same loop depth
/// (preventing contraction from sinking a loop-invariant multiply into a
/// deeper loop where `c` varies).
fn preserves_hoistability(
    eff: Option<&[u32]>,
    a: ValueId,
    b: ValueId,
    c: ValueId,
    has_imm: bool,
) -> bool {
    let Some(eff) = eff else {
        return true;
    };
    let mul_d = if has_imm {
        eff[a as usize]
    } else {
        eff[a as usize].max(eff[b as usize])
    };
    mul_d >= eff[c as usize]
}

/// The replacement node for a contractible add / sub at `idx`, plus any
/// `BinopI(Mul)` rewritten in place to `Inst::Imm`.
fn match_mul_add(
    func: &FunctionSsa,
    counts: &[u32],
    eff: Option<&[u32]>,
    idx: usize,
) -> Option<(Inst, Option<(usize, i64)>)> {
    let (op, lhs, rhs) = match &func.insts[idx] {
        Inst::Binop {
            op: op @ (BinOp::Add | BinOp::Sub),
            lhs,
            rhs,
        } => (*op, *lhs, *rhs),
        _ => return None,
    };
    if op == BinOp::Add
        && let Some((a, b, imm)) = single_use_mul(func, counts, lhs)
        && preserves_hoistability(eff, a, b, rhs, imm.is_some())
    {
        return Some((
            Inst::MulAdd {
                a,
                b,
                c: rhs,
                neg_product: false,
            },
            imm,
        ));
    }
    let (a, b, imm) = single_use_mul(func, counts, rhs)?;
    if !preserves_hoistability(eff, a, b, lhs, imm.is_some()) {
        return None;
    }
    Some((
        Inst::MulAdd {
            a,
            b,
            c: lhs,
            neg_product: op == BinOp::Sub,
        },
        imm,
    ))
}

/// Walk every function, contracting recognized multiply-accumulates.
pub(crate) fn run(funcs: &mut [FunctionSsa]) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        let counts = compute_use_counts(func);
        let eff = effective_loop_depths(func);
        let mut rewrites: Vec<(usize, Inst, Option<ImmRewrite>)> = Vec::new();
        for idx in 0..func.insts.len() {
            // A dead consumer must not match: `counts` excludes dead readers,
            // so a dead add reading a singly-used multiply could rewrite a
            // live reader's `BinopI(Mul)` into `Inst::Imm`.
            if counts.get(idx).copied().unwrap_or(0) == 0 {
                continue;
            }
            if let Some((fused, imm)) = match_mul_add(func, &counts, eff.as_deref(), idx) {
                rewrites.push((idx, fused, imm));
            }
        }
        for (idx, fused, imm) in rewrites {
            if let Some((mul_idx, k)) = imm {
                func.insts[mul_idx] = Inst::Imm(k);
            }
            func.insts[idx] = fused;
        }
    });
}

#[cfg(test)]
mod tests;
