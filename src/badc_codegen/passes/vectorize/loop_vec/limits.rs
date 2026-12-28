//! What ends a counted loop ahead of its trip count, or its vector form: a
//! test in the body that leaves the loop once the index reaches an end of its
//! own, such as the check of a subscript, a test of a pointer whose distance
//! to the end is no known multiple of its step, and a 32-bit subscript that
//! wraps. The vector loop runs the iterations ahead of the first one with any
//! of them, and the scalar loop the others.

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

#[derive(Clone, Copy, Debug)]
pub(super) enum First {
    /// The index, plus this offset.
    Index(i64),
    /// What the first iteration computes for this value of the loop.
    Value(ValueId),
}

/// An iteration passes while `first`, plus `1 << shift` times the number of
/// iterations ahead of it, compares with `end` as `order` says.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limit {
    pub(super) order: Order,
    pub(super) first: First,
    pub(super) shift: u8,
    pub(super) end: End,
}

impl Limit {
    /// The iterations in which the word `v`, extended, has not wrapped.
    pub(super) fn of_word(func: &FunctionSsa, v: ValueId) -> Self {
        let end = match func.insts[v as usize] {
            Inst::Extend {
                kind: LoadKind::I32,
                ..
            } => 1 << 31,
            _ => 1 << 32,
        };
        Self {
            order: Order::Unequal,
            first: First::Value(v),
            shift: 0,
            end: End::Const(end),
        }
    }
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
    let (order, or_equal) = match op {
        BinOp::Lt => (Order::Below, 0),
        BinOp::Ult => (Order::BelowUnsigned, 0),
        BinOp::Ne => (Order::Unequal, 0),
        BinOp::Le => (Order::Below, 1),
        BinOp::Ule => (Order::BelowUnsigned, 1),
        _ => return None,
    };
    // `i <= end` is `i - 1 < end`, except for the least `i`, and the last
    // iteration of a pointer may run at `end`: the scalar loop then runs an
    // iteration that the vector loop could have.
    let (first, shift) = match rise(func, index, iv, is_available, 4)? {
        Rise::Index(offset) => (First::Index(offset.checked_sub(or_equal)?), 0),
        Rise::Pointer(shift) => (First::Value(index), shift),
    };
    let limit = Limit {
        order,
        first,
        shift,
        end,
    };
    Some((stay, limit))
}

/// How a value goes from one iteration to the next.
enum Rise {
    /// It is the index, plus this offset.
    Index(i64),
    /// It rises by `1 << n`.
    Pointer(u8),
}

/// How `v` rises with the index `iv`, if it is a sum of the index, shifted or
/// not, and values from ahead of the loop.
fn rise(
    func: &FunctionSsa,
    v: ValueId,
    iv: ValueId,
    is_available: &dyn Fn(ValueId) -> bool,
    depth: u32,
) -> Option<Rise> {
    let v = strip_copy_nsw(func, v);
    if v == iv {
        return Some(Rise::Index(0));
    }
    let of = |v: ValueId| rise(func, v, iv, is_available, depth.checked_sub(1)?);
    let shifted = |v: ValueId, by: i64| {
        let n = match of(v)? {
            Rise::Index(_) => 0,
            Rise::Pointer(n) => n,
        };
        let by = u8::try_from(by).ok()?;
        n.checked_add(by).filter(|&n| n < 64).map(Rise::Pointer)
    };
    match func.insts[v as usize] {
        Inst::BinopI { op, lhs, rhs_imm } => match op {
            BinOp::Add | BinOp::Sub => Some(match of(lhs)? {
                Rise::Index(offset) if op == BinOp::Add => {
                    Rise::Index(offset.checked_add(rhs_imm)?)
                }
                Rise::Index(offset) => Rise::Index(offset.checked_sub(rhs_imm)?),
                pointer => pointer,
            }),
            BinOp::Shl => shifted(lhs, rhs_imm),
            _ => None,
        },
        Inst::ShiftOp {
            op: BinOp::Add,
            lhs,
            rhs,
            shift: BinOp::Shl,
            amount,
        } if is_available(lhs) => shifted(rhs, i64::from(amount)),
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } if is_available(lhs) => shifted(rhs, 0),
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } if is_available(rhs) => shifted(lhs, 0),
        _ => None,
    }
}
