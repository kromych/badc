//! Count-controlled loops with a separate, increasing address index.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct Countdown {
    pub(super) phi: ValueId,
    pub(super) start: ValueId,
    pub(super) max_trip: i64,
}

// The guard bounds both recurrences, including their final values, to
// 0..=INT32_MAX. Within that range either kind of 32-bit extension is exact.
fn strip(func: &FunctionSsa, mut v: ValueId) -> ValueId {
    for _ in 0..4 {
        match func.insts[v as usize] {
            Inst::BinopI {
                op: BinOp::And,
                lhs: value,
                rhs_imm: 0xffff_ffff,
            }
            | Inst::Copy {
                value,
                is_fp: false,
            }
            | Inst::Extend {
                value,
                kind: LoadKind::I32 | LoadKind::U32,
                ..
            } => v = value,
            _ => break,
        }
    }
    v
}

fn step(func: &FunctionSsa, phi: ValueId, back: ValueId) -> Option<i64> {
    let Inst::BinopI { op, lhs, rhs_imm } = func.insts[strip(func, back) as usize] else {
        return None;
    };
    if strip(func, lhs) != phi {
        return None;
    }
    match op {
        BinOp::Add => Some(rhs_imm),
        BinOp::Sub => rhs_imm.checked_neg(),
        _ => None,
    }
}

pub(super) fn recognize(
    func: &FunctionSsa,
    cond: ValueId,
    continues_on_nonzero: bool,
    phis: &[(ValueId, ValueId, ValueId, LoadKind)],
) -> Option<(usize, ValueId, ValueId, BoundVal, bool)> {
    let (cond, inverted) = peel_bool_cond(func, cond)?;
    let truthy = continues_on_nonzero ^ inverted;
    let cond = strip(func, cond);
    let counter = match func.insts[cond as usize] {
        Inst::BinopI {
            op,
            lhs,
            rhs_imm: 0,
        } => {
            let cmp = if truthy { op } else { invert_int_cmp(op)? };
            if !matches!(cmp, BinOp::Gt | BinOp::Ugt) {
                return None;
            }
            lhs
        }
        _ if truthy => cond,
        _ => return None,
    };
    let &(phi, start, back, _) = phis
        .iter()
        .find(|&&(p, _, _, kind)| p == strip(func, counter) && kind == LoadKind::I64)?;
    if step(func, phi, back) != Some(-1) {
        return None;
    }
    let (idx, &(iv, init, _, _)) = phis
        .iter()
        .enumerate()
        .find(|&(_, &(p, _, b, k))| k == LoadKind::I64 && step(func, p, b) == Some(1))?;
    let Inst::Imm(first @ 0..=0x7fff_ffff) = func.insts[init as usize] else {
        return None;
    };
    let max_trip = i64::from(i32::MAX) - first;
    if matches!(func.insts[start as usize], Inst::Imm(n) if !(1..=max_trip).contains(&n)) {
        return None;
    }
    let count = Countdown {
        phi,
        start,
        max_trip,
    };
    Some((idx, iv, init, BoundVal::Countdown(count), false))
}

// Checked array accesses can split an otherwise straight-line body.
// Only follow the successful edge if every scalar iteration passes the
// same unsigned comparison, including the neighbors of a stencil.
pub(super) fn checked_successor(
    func: &FunctionSsa,
    term: &Terminator,
    iv: ValueId,
    init: ValueId,
    trip: u64,
) -> Option<BlockId> {
    let (test, yes, no) = match *term {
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
    let Inst::BinopI {
        op,
        lhs,
        rhs_imm: limit,
    } = func.insts[test as usize]
    else {
        return None;
    };
    let success = match op {
        BinOp::Ult => yes,
        BinOp::Uge => no,
        _ => return None,
    };
    let Inst::Imm(first) = func.insts[init as usize] else {
        return None;
    };
    let offset = if lhs == iv {
        0
    } else {
        match func.insts[lhs as usize] {
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } if lhs == iv => rhs_imm,
            Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            } if lhs == iv => rhs_imm.checked_neg()?,
            _ => return None,
        }
    };
    let lo = first.checked_add(offset)?;
    let hi = lo.checked_add(i64::try_from(trip).ok()?.checked_sub(1)?)?;
    // Limit both operands to values with identical 32- and 64-bit comparisons.
    (lo >= 0 && hi < limit && limit <= i64::from(i32::MAX)).then_some(success)
}
