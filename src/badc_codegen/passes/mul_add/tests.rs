//! Contraction of an integer multiply into the add / sub that reads
//! it. The SSA comes from [`SsaBuilder`], so the shapes are the ones
//! the front end actually produces.

use super::*;
use crate::badc_codegen::ir::LoadKind;
use crate::badc_codegen::ssa::build::SsaBuilder;

/// Three parameters, then `f(a, b, c)` over one block.
fn build<F>(body: F) -> FunctionSsa
where
    F: FnOnce(&mut SsaBuilder, ValueId, ValueId, ValueId) -> ValueId,
{
    let mut b = SsaBuilder::hand_built(0, 3, false);
    let x = b.load_local(2, LoadKind::I64);
    let y = b.load_local(3, LoadKind::I64);
    let z = b.load_local(4, LoadKind::I64);
    let out = body(&mut b, x, y, z);
    b.return_(out);
    let mut func = b.finish();
    run(core::slice::from_mut(&mut func));
    func
}

/// The contracted node at `v`, if it is one.
fn fused(func: &FunctionSsa, v: ValueId) -> Option<(ValueId, ValueId, ValueId, bool)> {
    match func.insts[v as usize] {
        Inst::MulAdd {
            a,
            b,
            c,
            neg_product,
        } => Some((a, b, c, neg_product)),
        _ => None,
    }
}

/// Multiplies still reaching the emit: a contracted one is left
/// unreferenced and skipped there.
fn live_muls(func: &FunctionSsa) -> usize {
    let counts = compute_use_counts(func);
    func.insts
        .iter()
        .enumerate()
        .filter(|(v, inst)| counts[*v] > 0 && matches!(inst, Inst::Binop { op: BinOp::Mul, .. }))
        .count()
}

/// `c - a*b`: the subtract's left operand is the addend.
#[test]
fn subtract_of_a_product_contracts() {
    let func = build(|b, x, y, z| {
        let m = b.binop(BinOp::Mul, x, y);
        b.binop(BinOp::Sub, z, m)
    });
    let out = func.insts.len() as ValueId - 1;
    assert_eq!(fused(&func, out), Some((0, 1, 2, true)));
    assert_eq!(live_muls(&func), 0);
}

/// `a*b - c` is not `c - a*b`: no fused form subtracts the addend
/// from the product, so the pair stays.
#[test]
fn product_minus_addend_does_not_contract() {
    let func = build(|b, x, y, z| {
        let m = b.binop(BinOp::Mul, x, y);
        b.binop(BinOp::Sub, m, z)
    });
    let out = func.insts.len() as ValueId - 1;
    assert_eq!(fused(&func, out), None);
    assert_eq!(live_muls(&func), 1);
}

/// `a*b + c` and `c + a*b` both contract, and both name `c` as the
/// addend.
#[test]
fn add_contracts_in_either_operand_order() {
    for product_first in [true, false] {
        let func = build(|b, x, y, z| {
            let m = b.binop(BinOp::Mul, x, y);
            if product_first {
                b.binop(BinOp::Add, m, z)
            } else {
                b.binop(BinOp::Add, z, m)
            }
        });
        let out = func.insts.len() as ValueId - 1;
        assert_eq!(fused(&func, out), Some((0, 1, 2, false)));
        assert_eq!(live_muls(&func), 0);
    }
}

/// A product with a second reader must still be materialized, so it
/// does not contract.
#[test]
fn multi_use_product_stays() {
    let func = build(|b, x, y, z| {
        let m = b.binop(BinOp::Mul, x, y);
        let s = b.binop(BinOp::Sub, z, m);
        b.binop(BinOp::Xor, s, m)
    });
    assert!(func.insts.iter().all(|i| !matches!(i, Inst::MulAdd { .. })));
    assert_eq!(live_muls(&func), 1);
}

/// Each of two products feeding one add contracts once: the first
/// takes the fused node, the second stays as the addend it computes.
#[test]
fn two_products_under_one_add_contract_once() {
    let func = build(|b, x, y, z| {
        let m = b.binop(BinOp::Mul, x, y);
        let n = b.binop(BinOp::Mul, y, z);
        b.binop(BinOp::Add, m, n)
    });
    let out = func.insts.len() as ValueId - 1;
    let (a, bb, c, neg) = fused(&func, out).expect("the add contracts");
    assert_eq!((a, bb, neg), (0, 1, false));
    assert!(matches!(
        func.insts[c as usize],
        Inst::Binop {
            op: BinOp::Mul,
            lhs: 1,
            rhs: 2
        }
    ));
    assert_eq!(live_muls(&func), 1);
}

/// A remainder derived from a shared quotient (`n - q*d`) is the
/// shape the divide pairing leaves behind; it contracts.
#[test]
fn derived_remainder_contracts() {
    let func = build(|b, n, d, _z| {
        let q = b.binop(BinOp::Div, n, d);
        let t = b.binop(BinOp::Mul, q, d);
        let r = b.binop(BinOp::Sub, n, t);
        b.binop(BinOp::Add, q, r)
    });
    let rem = func
        .insts
        .iter()
        .position(|i| matches!(i, Inst::MulAdd { .. }))
        .expect("the remainder contracts");
    let (a, bb, c, neg) = fused(&func, rem as ValueId).unwrap();
    assert!(matches!(
        func.insts[a as usize],
        Inst::Binop { op: BinOp::Div, .. }
    ));
    assert_eq!((bb, c, neg), (1, 0, true));
    assert_eq!(live_muls(&func), 0);
}

#[test]
fn immediate_multiply_contracts_and_rewrites_to_imm() {
    let func = build(|b, x, y, _z| {
        let m = b.binop_imm(BinOp::Mul, x, 10);
        b.binop(BinOp::Sub, y, m)
    });
    let out = func.insts.len() as ValueId - 1;
    let (a, bb, c, neg) = fused(&func, out).expect("sub of immediate mul contracts");
    assert_eq!((a, c, neg), (0, 1, true));
    assert!(matches!(func.insts[bb as usize], Inst::Imm(10)));
    assert_eq!(live_muls(&func), 0);
}

#[test]
fn dead_add_does_not_rewrite_live_immediate_multiply() {
    let func = build(|b, x, y, _z| {
        let m = b.binop_imm(BinOp::Mul, x, 24);
        let _dead = b.binop(BinOp::Add, m, y);
        b.binop(BinOp::Xor, m, y)
    });
    assert!(func.insts.iter().all(|i| !matches!(i, Inst::MulAdd { .. })));
    assert!(func.insts.iter().any(|i| matches!(
        i,
        Inst::BinopI {
            op: BinOp::Mul,
            rhs_imm: 24,
            ..
        }
    )));
}

#[test]
fn loop_invariant_mul_plus_varying_addend_stays_separate() {
    use crate::badc_codegen::ir::{Block, InstSrc, Terminator};
    let mut b = SsaBuilder::hand_built(0, 1, false);
    let _ = b.load_local(2, LoadKind::I64);
    b.return_(0);
    let mut func = b.finish();
    func.blocks.clear();
    *func.insts = alloc::vec![
        Inst::LoadLocal {
            off: 2,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
        }, // v0: outer invariant k
        Inst::Imm(0), // v1: init iv
        Inst::Phi {
            incoming: alloc::vec![(0, 1), (1, 5)],
            kind: LoadKind::I64,
        }, // v2: loop-varying iv
        Inst::BinopI {
            op: BinOp::Mul,
            lhs: 0,
            rhs_imm: 13,
        }, // v3: invariant k * 13
        Inst::Binop {
            op: BinOp::Add,
            lhs: 3,
            rhs: 2,
        }, // v4: k * 13 + iv (must not contract)
        Inst::BinopI {
            op: BinOp::Add,
            lhs: 2,
            rhs_imm: 1,
        }, // v5: iv + 1
        Inst::BinopI {
            op: BinOp::Lt,
            lhs: 5,
            rhs_imm: 13,
        }, // v6: cmp
    ];
    func.blocks.push(Block {
        start_pc: 0,
        inst_range: 0..2,
        terminator: Terminator::Jmp(1),
        term_src: InstSrc::default(),
    });
    func.blocks.push(Block {
        start_pc: 1,
        inst_range: 2..7,
        terminator: Terminator::Bnz {
            cond: 6,
            target: 1,
            fall_through: 2,
        },
        term_src: InstSrc::default(),
    });
    func.blocks.push(Block {
        start_pc: 2,
        inst_range: 7..7,
        terminator: Terminator::Return(Some(4)),
        term_src: InstSrc::default(),
    });
    run(core::slice::from_mut(&mut func));
    assert!(
        func.insts.iter().all(|i| !matches!(i, Inst::MulAdd { .. })),
        "invariant multiply must stay separate from loop-varying addend"
    );
}
