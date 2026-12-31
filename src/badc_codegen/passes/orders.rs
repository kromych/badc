//! Tests of the order of two values.
//!
//! `(a > b) - (a < b)` is -1, 0, or 1: how frontends and programs write a comparison with three
//! results (`Ord::cmp`, `<=>`, the functions for `qsort`) without a branch. A comparison of that
//! number with a constant asks one question about `a` and `b`, which one comparison answers.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::badc_codegen::ir::eval::fold_binop;
use crate::badc_codegen::ir::{
    BinOp, FunctionSsa, Inst, LoadKind, Terminator, ValueId, fp_relation, is_int_comparison_op,
};

pub(crate) fn run(funcs: &mut [FunctionSsa]) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, run_one);
}

/// The second operand of a comparison.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rhs {
    Value(ValueId),
    Imm(i64),
}

/// How the numbers of a comparison are read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Numbers {
    Signed,
    Unsigned,
    /// Of which some have no order.
    Float,
}

/// The two values whose order a number is.
#[derive(Clone, Copy)]
struct Order {
    lhs: ValueId,
    rhs: Rhs,
    numbers: Numbers,
    /// The comparison that holds if `lhs` is less.
    less: ValueId,
}

/// What a comparison says: whether it holds for a lesser and for a greater first operand.
fn relation(op: BinOp) -> Option<(bool, bool, Numbers)> {
    Some(match fp_relation(op) {
        BinOp::Lt | BinOp::Le => (true, false, Numbers::Signed),
        BinOp::Gt | BinOp::Ge => (false, true, Numbers::Signed),
        BinOp::Ult | BinOp::Ule => (true, false, Numbers::Unsigned),
        BinOp::Ugt | BinOp::Uge => (false, true, Numbers::Unsigned),
        BinOp::Flt | BinOp::Fle => (true, false, Numbers::Float),
        BinOp::Fgt | BinOp::Fge => (false, true, Numbers::Float),
        _ => return None,
    })
}

fn is_strict(op: BinOp) -> bool {
    matches!(
        fp_relation(op),
        BinOp::Lt | BinOp::Gt | BinOp::Ult | BinOp::Ugt | BinOp::Flt | BinOp::Fgt
    )
}

/// The most conversions in a row that are looked through. Values of code that is never reached can
/// lead to themselves.
const MOST_CONVERSIONS: usize = 8;

/// The comparison that `v` is. No extension and no mask with bit 0 changes its 0 or 1.
fn comparison(func: &FunctionSsa, mut v: ValueId) -> Option<(ValueId, BinOp, ValueId, Rhs)> {
    for _ in 0..MOST_CONVERSIONS {
        match func.insts[v as usize] {
            Inst::Extend { value, .. } => v = value,
            Inst::BinopI {
                op: BinOp::And,
                lhs,
                rhs_imm,
            } if rhs_imm & 1 == 1 => v = lhs,
            Inst::Binop { op, lhs, rhs } => return Some((v, op, lhs, Rhs::Value(rhs))),
            Inst::BinopI { op, lhs, rhs_imm } if is_int_comparison_op(op) => {
                return Some((v, op, lhs, Rhs::Imm(rhs_imm)));
            }
            _ => return None,
        }
    }
    None
}

/// The values whose order the difference `greater - less` is.
fn order(func: &FunctionSsa, greater: ValueId, less: ValueId) -> Option<Order> {
    let (greater, greater_op, lhs, rhs) = comparison(func, greater)?;
    let (less, less_op, less_lhs, less_rhs) = comparison(func, less)?;
    let numbers = match (relation(greater_op)?, relation(less_op)?) {
        ((false, true, a), (true, false, b)) if a == b => a,
        _ => return None,
    };
    let same = (lhs, rhs) == (less_lhs, less_rhs)
        && is_strict(greater_op) == is_strict(less_op)
        && func.is_f32(greater) == func.is_f32(less);
    same.then_some(Order {
        lhs,
        rhs,
        numbers,
        less,
    })
}

/// The answer to a test of an order.
enum Answer {
    Constant(bool),
    Comparison(BinOp),
}

/// What holds if and only if `op` does for the order and `imm`.
fn answer(numbers: Numbers, op: BinOp, imm: i64) -> Option<Answer> {
    if !is_int_comparison_op(op) {
        return None;
    }
    let holds = |order: i64| fold_binop(op, order, imm).map(|r| r != 0);
    let holds = (holds(-1)?, holds(0)?, holds(1)?);
    let [signed, unsigned, float] = match holds {
        (true, true, true) | (false, false, false) => return Some(Answer::Constant(holds.0)),
        (true, false, false) => [BinOp::Lt, BinOp::Ult, BinOp::Flt],
        (false, false, true) => [BinOp::Gt, BinOp::Ugt, BinOp::Fgt],
        // The number is 0 for values without an order, too, which are not equal.
        _ if numbers == Numbers::Float => return None,
        (false, true, false) => [BinOp::Eq; 3],
        (true, false, true) => [BinOp::Ne; 3],
        (true, true, false) => [BinOp::Le, BinOp::Ule, BinOp::Fle],
        (false, true, true) => [BinOp::Ge, BinOp::Uge, BinOp::Fge],
    };
    Some(Answer::Comparison(match numbers {
        Numbers::Signed => signed,
        Numbers::Unsigned => unsigned,
        Numbers::Float => float,
    }))
}

/// The differences that are an order.
type Orders = BTreeMap<ValueId, Order>;

/// The one of `orders` that `v` is, with its sign extended or not.
fn difference(func: &FunctionSsa, orders: &Orders, mut v: ValueId) -> Option<ValueId> {
    for _ in 0..MOST_CONVERSIONS {
        if orders.contains_key(&v) {
            return Some(v);
        }
        match func.insts[v as usize] {
            Inst::Extend {
                value,
                kind: LoadKind::I8 | LoadKind::I16 | LoadKind::I32,
                ..
            } => v = value,
            _ => return None,
        }
    }
    None
}

fn run_one(func: &mut FunctionSsa) {
    let mut orders = Orders::new();
    let ids: Vec<ValueId> = (func.blocks.iter())
        .flat_map(|b| b.inst_range.clone())
        .collect();
    for &v in &ids {
        if let Inst::Binop {
            op: BinOp::Sub,
            lhs,
            rhs,
        } = func.insts[v as usize]
            && let Some(order) = order(func, lhs, rhs)
        {
            orders.insert(v, order);
        }
    }
    if orders.is_empty() {
        return;
    }
    for &v in &ids {
        if let Inst::BinopI { op, lhs, rhs_imm } = func.insts[v as usize]
            && let Some(of) = difference(func, &orders, lhs)
            && let Some(answer) = answer(orders[&of].numbers, op, rhs_imm)
        {
            put(func, v, orders[&of], answer);
        }
    }
    // A difference that only branches read any more is a comparison itself.
    for v in only_tested(func, &orders, &ids) {
        let order = orders[&v];
        if order.numbers != Numbers::Float {
            put(func, v, order, Answer::Comparison(BinOp::Ne));
        }
    }
}

/// Those of `orders` that branches test for zero, and nothing else reads.
fn only_tested(func: &FunctionSsa, orders: &Orders, ids: &[ValueId]) -> BTreeSet<ValueId> {
    let (mut tested, mut read) = (BTreeSet::new(), BTreeSet::new());
    for &v in ids {
        // An extension has the same readers as the difference.
        if difference(func, orders, v).is_none() || orders.contains_key(&v) {
            let inst = &func.insts[v as usize];
            inst.for_each_operand(|o| read.extend(difference(func, orders, o)));
        }
    }
    for block in &func.blocks {
        let readers = match block.terminator {
            Terminator::Bz { .. } | Terminator::Bnz { .. } => &mut tested,
            _ => &mut read,
        };
        (block.terminator).for_each_operand(|o| readers.extend(difference(func, orders, o)));
    }
    &tested - &read
}

fn put(func: &mut FunctionSsa, v: ValueId, order: Order, answer: Answer) {
    let op = match answer {
        Answer::Constant(holds) => {
            func.insts[v as usize] = Inst::Imm(holds.into());
            return;
        }
        Answer::Comparison(op) => op,
    };
    let lhs = order.lhs;
    func.insts[v as usize] = match order.rhs {
        Rhs::Value(rhs) => Inst::Binop { op, lhs, rhs },
        Rhs::Imm(rhs_imm) => Inst::BinopI { op, lhs, rhs_imm },
    };
    if func.is_f32(order.less) {
        let marks = func.f32_values.len().max(func.insts.len());
        func.f32_values.resize(marks, false);
        func.f32_values[v as usize] = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::is_fp_comparison_op;
    use crate::badc_codegen::ssa::build::SsaBuilder;
    use crate::badc_codegen::ssa::verify;

    /// The test `op imm` of the order of two parameters by the comparisons `greater` and `less`.
    fn tested(greater: BinOp, less: BinOp, op: BinOp, imm: i64) -> Inst {
        let mut b = SsaBuilder::hand_built(1, 2, false);
        let kind = match is_fp_comparison_op(greater) {
            true => LoadKind::F64,
            false => LoadKind::I64,
        };
        let [lhs, rhs] = [0, 1].map(|i| b.param_ref(i, kind));
        let is_greater = b.binop(greater, lhs, rhs);
        let is_greater = b.binop_imm(BinOp::And, is_greater, 0xff);
        let is_less = b.binop(less, lhs, rhs);
        let order = b.binop(BinOp::Sub, is_greater, is_less);
        let order = b.extend(order, LoadKind::I8);
        let result = b.binop_imm(op, order, imm);
        b.return_(result);
        let mut f = b.finish();
        run_one(&mut f);
        verify::check(&f).unwrap();
        f.insts[result as usize].clone()
    }

    #[test]
    fn each_test_of_an_order_is_one_comparison() {
        let of = |op, imm| match tested(BinOp::Gt, BinOp::Lt, op, imm) {
            Inst::Binop { op, .. } => op,
            other => panic!("{other:?}"),
        };
        for (op, imm, expected) in [
            (BinOp::Eq, -1, BinOp::Lt),
            (BinOp::Eq, 0, BinOp::Eq),
            (BinOp::Eq, 1, BinOp::Gt),
            (BinOp::Ne, -1, BinOp::Ge),
            (BinOp::Ne, 0, BinOp::Ne),
            (BinOp::Ne, 1, BinOp::Le),
            (BinOp::Lt, 0, BinOp::Lt),
            (BinOp::Le, 0, BinOp::Le),
            (BinOp::Gt, 0, BinOp::Gt),
            (BinOp::Ge, 0, BinOp::Ge),
            (BinOp::Lt, 1, BinOp::Le),
            // The numbers 0 and 1 are less than -1 as unsigned ones, and -1 is not.
            (BinOp::Ult, 1, BinOp::Eq),
        ] {
            assert_eq!(of(op, imm), expected, "{op:?} {imm}");
        }
        let is_true = |i: Inst| matches!(i, Inst::Imm(1));
        assert!(is_true(tested(BinOp::Ugt, BinOp::Ult, BinOp::Ne, 2)));
    }

    /// Floating-point numbers without an order are neither equal nor in order.
    #[test]
    fn numbers_without_an_order_are_kept_apart() {
        let of = |op, imm| match tested(BinOp::Fge, BinOp::Fle, op, imm) {
            Inst::Binop { op, .. } => Some(op),
            _ => None,
        };
        assert_eq!(of(BinOp::Eq, -1), Some(BinOp::Flt));
        assert_eq!(of(BinOp::Gt, 0), Some(BinOp::Fgt));
        assert_eq!(of(BinOp::Eq, 0), None);
        assert_eq!(of(BinOp::Le, 0), None);
    }

    /// Two comparisons of other operands, or both in one direction, are no order.
    #[test]
    fn other_differences_stay() {
        let stays = |i: Inst| matches!(i, Inst::BinopI { op: BinOp::Eq, .. });
        assert!(stays(tested(BinOp::Gt, BinOp::Gt, BinOp::Eq, 0)));
        assert!(stays(tested(BinOp::Gt, BinOp::Ult, BinOp::Eq, 0)));
        assert!(stays(tested(BinOp::Ge, BinOp::Lt, BinOp::Eq, 0)));
    }
}
