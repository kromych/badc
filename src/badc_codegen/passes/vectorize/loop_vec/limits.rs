//! Tests in the body of a counted loop that leave it once the index reaches
//! an end of its own, such as the checks of subscripts. The vector loop runs
//! the iterations ahead of the first that fails one of them, and the scalar
//! loop, which keeps the tests, the others.

use super::*;

/// The comparison that holds in an iteration that passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Order {
    Below,
    BelowUnsigned,
    Unequal,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum End {
    Const(i64),
    /// A value from ahead of the loop.
    Value(ValueId),
}

/// An iteration passes while `iv + offset` compares with `end` as `order` says.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limit {
    pub(super) order: Order,
    pub(super) offset: i64,
    pub(super) end: End,
}

/// The successor for an iteration that passes the test `term`, and the limit,
/// if the test compares the index with a value from ahead of the loop.
pub(super) fn recognize(
    func: &FunctionSsa,
    term: &Terminator,
    iv: ValueId,
    in_loop: &dyn Fn(BlockId) -> bool,
    is_available: &dyn Fn(ValueId) -> bool,
) -> Option<(BlockId, Limit)> {
    let (cond, yes, no) = match *term {
        Terminator::Bnz {
            cond,
            target,
            fall_through,
        } => (cond, target, fall_through),
        Terminator::Bz {
            cond,
            target,
            fall_through,
        } => (cond, fall_through, target),
        _ => return None,
    };
    let (stay, on_true) = match (in_loop(yes), in_loop(no)) {
        (true, false) => (yes, true),
        (false, true) => (no, false),
        _ => return None,
    };
    let (test, inverted) = peel_bool_cond(func, cond)?;
    if is_cmp32(&func.cmp32, test) {
        return None;
    }
    let end_of = |v: ValueId| match func.insts[v as usize] {
        Inst::Imm(c) => Some(End::Const(c)),
        _ => is_available(v).then_some(End::Value(v)),
    };
    let (op, index, end) = match *func.insts.get(test as usize)? {
        Inst::BinopI { op, lhs, rhs_imm } => (op, lhs, End::Const(rhs_imm)),
        Inst::Binop { op, lhs, rhs } => match end_of(rhs) {
            Some(end) => (op, lhs, end),
            None => (swap_int_cmp(op)?, rhs, end_of(lhs)?),
        },
        _ => return None,
    };
    let op = if on_true != inverted {
        op
    } else {
        invert_int_cmp(op)?
    };
    let index = strip_copy_nsw(func, index);
    let (base, offset) = match func.insts[index as usize] {
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } => (lhs, rhs_imm),
        Inst::BinopI {
            op: BinOp::Sub,
            lhs,
            rhs_imm,
        } => (lhs, rhs_imm.checked_neg()?),
        _ => (index, 0),
    };
    if strip_copy_nsw(func, base) != iv {
        return None;
    }
    // `i <= end` is `i - 1 < end`, except for the least `i`: the scalar loop
    // then runs an iteration that the vector loop could have.
    let (order, offset) = match op {
        BinOp::Lt => (Order::Below, offset),
        BinOp::Ult => (Order::BelowUnsigned, offset),
        BinOp::Ne => (Order::Unequal, offset),
        BinOp::Le => (Order::Below, offset.checked_sub(1)?),
        BinOp::Ule => (Order::BelowUnsigned, offset.checked_sub(1)?),
        _ => return None,
    };
    Some((stay, Limit { order, offset, end }))
}
