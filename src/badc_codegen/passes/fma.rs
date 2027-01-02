//! Contract a floating-point multiply feeding an add or subtract into
//! a single fused multiply-add (`Inst::Fma`), which rounds once instead
//! of twice. C99 6.5p8 permits this within one expression while
//! `FP_CONTRACT` is on, which the parser marks as `FmulContractible`;
//! `-ffp-contract=fast` takes any `Fmul` as well. The pass only runs at
//! `-O`.
//!
//! Recognized shapes, where `m = Binop(FmulContractible, a, b)` is used
//! by exactly the add/sub being rewritten (so the separately-rounded
//! product is not observable elsewhere):
//!
//! ```text
//!   r = Binop(Fadd, m, c)   ->  Fma { a, b, c, -product=false, -addend=false }   (a*b + c)
//!   r = Binop(Fadd, c, m)   ->  Fma { a, b, c, false, false }                    (a*b + c)
//!   r = Binop(Fsub, m, c)   ->  Fma { a, b, c, false, true  }                    (a*b - c)
//!   r = Binop(Fsub, c, m)   ->  Fma { a, b, c, true,  false }                    (c - a*b)
//! ```
//!
//! The product, addend, and result must share precision (all f64 or
//! all f32) so the fused form keeps the same operand width. The rewrite
//! is in place at the add/sub's value id, preserving its f32 marker, and
//! the product, which the fused operation replaces, becomes `Undef`: left
//! unread, under `FENV_ACCESS` on it would still be performed and raise
//! the flags of a rounding the expression no longer has.
//!
//! A sum that a loop carries, as `s += a[i] * b[i]` does, stays apart from
//! its product. The product is ready early, so an iteration takes the latency
//! of an addition, where it would take that of the fused operation.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use super::layout::{NaturalLoop, natural_loops};
use crate::badc_codegen::ir::{BinOp, BlockId, FunctionSsa, Inst, LoadKind, ValueId};
use crate::badc_codegen::ssa::licm::block_of;

/// The most additions between two values of a carried sum, and the most
/// instructions that its products are formed from, that are looked at.
const MAX_ADDENDS: usize = 8;
const MAX_FACTORS: usize = 64;

/// Adds to `path` the additions that lead from `v` back to `phi`, if they do.
fn adds_up_to(func: &FunctionSsa, v: ValueId, phi: ValueId, path: &mut Vec<ValueId>) -> bool {
    match func.insts[v as usize] {
        _ if v == phi => true,
        Inst::Copy { value, .. } => adds_up_to(func, value, phi, path),
        Inst::Binop {
            op: BinOp::Fadd | BinOp::Fsub,
            lhs,
            rhs,
        } if path.len() < MAX_ADDENDS => {
            path.push(v);
            let is_sum = adds_up_to(func, lhs, phi, path) || adds_up_to(func, rhs, phi, path);
            if !is_sum {
                path.pop();
            }
            is_sum
        }
        _ => false,
    }
}

/// Whether `v` may depend on `phi`, of this iteration of `l` or an earlier one.
fn may_depend_on(
    func: &FunctionSsa,
    l: &NaturalLoop,
    block_of: &[BlockId],
    v: ValueId,
    phi: ValueId,
) -> bool {
    let mut seen = BTreeSet::from([v]);
    let mut work = alloc::vec![v];
    while let Some(v) = work.pop() {
        if v == phi || seen.len() > MAX_FACTORS {
            return true;
        }
        if l.contains(block_of[v as usize]) {
            func.insts[v as usize].for_each_operand(|o| {
                if (o as usize) < func.insts.len() && seen.insert(o) {
                    work.push(o);
                }
            });
        }
    }
    false
}

/// The additions of the sums that the loops of `func` carry. One whose product
/// depends on the sum is no such one: the product is in the chain as well.
fn carried_sums(func: &FunctionSsa) -> BTreeSet<ValueId> {
    let mut sums = BTreeSet::new();
    let block_of = block_of(func);
    for l in natural_loops(func).iter() {
        for phi in func.blocks[l.header as usize].inst_range.clone() {
            let Inst::Phi {
                incoming,
                kind: LoadKind::F32 | LoadKind::F64,
            } = &func.insts[phi as usize]
            else {
                continue;
            };
            for &(_, back) in incoming.iter().filter(|(b, _)| l.contains(*b)) {
                let mut path = Vec::new();
                if adds_up_to(func, back, phi, &mut path) {
                    let is_apart = |&sum: &ValueId| {
                        let mut products = Vec::new();
                        func.insts[sum as usize].for_each_operand(|o| {
                            let op = &func.insts[o as usize];
                            if let Inst::Binop { lhs, rhs, .. } = *op
                                && !path.contains(&o)
                            {
                                products.extend([lhs, rhs]);
                            }
                        });
                        !(products.iter()).any(|&v| may_depend_on(func, l, &block_of, v, phi))
                    };
                    sums.extend(path.iter().copied().filter(is_apart));
                }
            }
        }
    }
    sums
}

/// Return `(a, b)` when `idx` is a product of the requested precision the
/// add or subtract may contract: `Binop(FmulContractible, a, b)`, or any
/// `Binop(Fmul, a, b)` when `fast`; `None` otherwise.
fn as_fmul(
    func: &FunctionSsa,
    idx: ValueId,
    want_f32: bool,
    fast: bool,
) -> Option<(ValueId, ValueId)> {
    match func.insts.get(idx as usize)? {
        Inst::Binop { op, lhs, rhs }
            if (*op == BinOp::FmulContractible || fast && *op == BinOp::Fmul)
                && func.is_f32(idx) == want_f32 =>
        {
            Some((*lhs, *rhs))
        }
        _ => None,
    }
}

/// Recognize a contractible add/sub at `idx`. Returns the replacement
/// `Inst::Fma` and the product it absorbs on a match.
fn match_fma(
    func: &FunctionSsa,
    counts: &[u32],
    idx: usize,
    fast: bool,
) -> Option<(Inst, ValueId)> {
    let want_f32 = func.is_f32(idx as ValueId);
    let (op, lhs, rhs) = match &func.insts[idx] {
        Inst::Binop {
            op: op @ (BinOp::Fadd | BinOp::Fsub),
            lhs,
            rhs,
        } => (*op, *lhs, *rhs),
        _ => return None,
    };
    // A product is contractible only when its sole consumer is this
    // add/sub and it shares the result's precision.
    let single_use_fmul = |m: ValueId| -> Option<(ValueId, ValueId, ValueId)> {
        if counts.get(m as usize).copied().unwrap_or(0) != 1 {
            return None;
        }
        as_fmul(func, m, want_f32, fast).map(|(a, b)| (a, b, m))
    };
    // The addend must match precision too.
    let addend_ok = |c: ValueId| func.is_f32(c) == want_f32;
    match op {
        BinOp::Fadd => {
            if let Some((a, b, m)) = single_use_fmul(lhs)
                && addend_ok(rhs)
            {
                return Some((
                    Inst::Fma {
                        a,
                        b,
                        c: rhs,
                        neg_product: false,
                        neg_addend: false,
                    },
                    m,
                ));
            }
            if let Some((a, b, m)) = single_use_fmul(rhs)
                && addend_ok(lhs)
            {
                return Some((
                    Inst::Fma {
                        a,
                        b,
                        c: lhs,
                        neg_product: false,
                        neg_addend: false,
                    },
                    m,
                ));
            }
            None
        }
        BinOp::Fsub => {
            // m - c  ->  a*b - c
            if let Some((a, b, m)) = single_use_fmul(lhs)
                && addend_ok(rhs)
            {
                return Some((
                    Inst::Fma {
                        a,
                        b,
                        c: rhs,
                        neg_product: false,
                        neg_addend: true,
                    },
                    m,
                ));
            }
            // c - m  ->  c - a*b
            if let Some((a, b, m)) = single_use_fmul(rhs)
                && addend_ok(lhs)
            {
                return Some((
                    Inst::Fma {
                        a,
                        b,
                        c: lhs,
                        neg_product: true,
                        neg_addend: false,
                    },
                    m,
                ));
            }
            None
        }
        _ => None,
    }
}

/// Walk every function, contracting recognized multiply-add chains;
/// `fast` is `-ffp-contract=fast`.
pub(crate) fn run(funcs: &mut [FunctionSsa], fast: bool) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        let counts = crate::badc_codegen::ssa::operands::operand_reads(func);
        let n = func.insts.len();
        let mut rewrites: Vec<(usize, Inst, ValueId)> = Vec::new();
        for idx in 0..n {
            if let Some((fma, product)) = match_fma(func, &counts, idx, fast) {
                rewrites.push((idx, fma, product));
            }
        }
        if !rewrites.is_empty() {
            let carried = carried_sums(func);
            rewrites.retain(|(idx, ..)| !carried.contains(&(*idx as ValueId)));
        }
        for (idx, fma, product) in rewrites {
            func.insts[idx] = fma;
            func.insts[product as usize] = Inst::Undef;
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::badc_codegen::ir::Inst;
    use crate::{CompileOptions, Compiler, FpContract, Target};

    /// The count of contractions in each named function, for `mode`.
    fn fused(src: &str, mode: FpContract, names: &[&str]) -> alloc::vec::Vec<usize> {
        let opts = CompileOptions::default().with_fp_contract(mode);
        let program = Compiler::with_options(src.into(), Target::LinuxX64, opts)
            .compile()
            .expect("compile");
        let mut funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::LinuxX64,
            true,
            true,
        )
        .expect("ssa");
        super::run(&mut funcs, program.fp_contract_fast);
        (names.iter())
            .map(|n| {
                let f = funcs.iter().find(|f| f.name == *n).expect(n);
                (f.insts.iter())
                    .filter(|i| matches!(i, Inst::Fma { .. }))
                    .count()
            })
            .collect()
    }

    // C99 6.5p8, 7.12.2: a product contracts with the add or subtract of
    // its own expression while `FP_CONTRACT` is on, not across an
    // assignment; the pragma's state ends with its compound statement.
    #[test]
    fn a_product_contracts_within_its_expression() {
        let src = "double within(double a, double b, double c) { return a * b + c; }\n\
                   double compound(double a, double b, double c) { c -= a * b; return c; }\n\
                   double across(double a, double b, double c) { double p; return (p = a * b) + c; }\n\
                   float narrow(float a, float b, double c) { return a * b + c; }\n\
                   double off(double a, double b, double c) {\n\
                   #pragma STDC FP_CONTRACT OFF\n\
                     return a * b + c;\n\
                   }\n\
                   double after(double a, double b, double c) { return c - a * b; }\n\
                   double qual(const double *a, double c) { return a[0] * a[1] + c; }\n\
                   double mixed(double a, float b) { return a * 10.0 + b; }\n\
                   #pragma STDC FP_CONTRACT OFF\n\
                   double file_off(double a, double b, double c) { return a * b + c; }\n\
                   #pragma STDC FP_CONTRACT DEFAULT\n\
                   double restored(double a, double b, double c) { return a * b + c; }\n\
                   int main(void) { return 0; }\n";
        let names = [
            "within", "compound", "across", "narrow", "off", "after", "qual", "mixed", "file_off",
            "restored",
        ];
        assert_eq!(
            fused(src, FpContract::On, &names),
            [1, 1, 0, 0, 0, 1, 1, 1, 0, 1]
        );
        assert_eq!(fused(src, FpContract::Off, &names), [0; 10]);
        // The product also feeds the store to `p`, so no mode contracts it.
        assert_eq!(
            fused(src, FpContract::Fast, &names),
            [1, 1, 0, 0, 1, 1, 1, 1, 1, 1]
        );
    }
}
