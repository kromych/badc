//! Recognize `(x >> c) | (x << (W - c))` shapes and fold them to a
//! single `Ror`. Runs after `inline` so post-inline rotates
//! exposed by parameter substitution become recognizable, and again after
//! store forwarding, which makes one value of a word read twice. The 64-bit
//! form rotates the full register; the 32-bit one, over a zero-extended
//! word, is `Ror32` ([`match_rotate32`]).
//!
//! Three patterns are matched:
//!
//! 1. **Constant immediates on both shifts**:
//!    ```text
//!    a = BinopI(Shru, x, C1)
//!    b = BinopI(Shl, x, C2)        with C1 + C2 == 64
//!    or = Binop(Or, a, b)          -> BinopI(Ror, x, C1)
//!    ```
//!
//! 2. **Constant rotate amount, value-form shift counts** (the shape
//!    SHA-512's `R(x,c)` lowers to after inlining):
//!    ```text
//!    vc  = Imm(C)
//!    a   = Binop(Shru, x, vc)
//!    sub = Binop(Sub, Imm(64), vc)  # possibly i32 sign-narrowed
//!    b   = Binop(Shl, x, sub)
//!    or  = Binop(Or, a, b)          -> BinopI(Ror, x, C)
//!    ```
//!
//! 3. **Runtime rotate amount**: the shru count is a value `c` and the
//!    shl count is `64 - c` (the same value, direct or i32
//!    sign-narrowed):
//!    ```text
//!    a   = Binop(Shru, x, c)
//!    b   = Binop(Shl, x, Sub(Imm(64), c))
//!    or  = Binop(Or, a, b)          -> Binop(Ror, x, c)
//!    ```
//!    The hardware rotate masks the count to the operand width, so the
//!    fold holds for every `c`.
//!
//! The OR's variant is rewritten in place; its operands' use-counts
//! drop to zero and the per-arch emit DCEs them via the existing
//! `use_counts` zero-skip path.

use alloc::vec::Vec;

use crate::c5::ir::{BinOp, FunctionSsa, Inst, LoadKind, ValueId};

/// Look at `idx`'s def in `func`; return `Some(C)` when it is
/// `Inst::Imm(C)`. Conservatively returns `None` otherwise.
fn const_imm(func: &FunctionSsa, idx: ValueId) -> Option<i64> {
    if let Some(Inst::Imm(c)) = func.insts.get(idx as usize) {
        Some(*c)
    } else {
        None
    }
}

/// Trace the i32 sign-narrow of a shift count and return the inner
/// `v`. The builder canonicalizes the `Shl 32; Shr 32` pair into
/// `Inst::Extend { kind: I32 }`; both shapes promote an int (i32)
/// value to an i64 shift count. Returns `None` on no match.
fn strip_sign_narrow_32(func: &FunctionSsa, idx: ValueId) -> Option<ValueId> {
    match func.insts.get(idx as usize)? {
        Inst::Extend {
            value,
            kind: LoadKind::I32,
            ..
        } => Some(*value),
        Inst::BinopI {
            op: BinOp::Shr,
            lhs: lo_id,
            rhs_imm: 32,
        } => {
            let Inst::BinopI {
                op: BinOp::Shl,
                lhs: v,
                rhs_imm: 32,
            } = func.insts.get(*lo_id as usize)?
            else {
                return None;
            };
            Some(*v)
        }
        _ => None,
    }
}

enum ShiftAmount {
    Imm(i64),
    Value(ValueId),
}

/// Rotate-right count: a compile-time constant or a runtime value.
enum RotateBy {
    Imm(i64),
    Val(ValueId),
}

/// The shl leg's count resolved against the `64 - c` rotate form: a
/// literal count, or the value `c` in `64 - c` (direct or i32
/// sign-narrowed).
enum ShlCount {
    Const(i64),
    Complement(ValueId),
}

/// If `v` -- directly or through the i32 sign-narrow pair -- is
/// `Sub(Imm(64), w)`, return `w`.
fn sub64_rhs(func: &FunctionSsa, v: ValueId) -> Option<ValueId> {
    let sub_id = match func.insts.get(v as usize)? {
        Inst::Binop { op: BinOp::Sub, .. } => v,
        _ => strip_sign_narrow_32(func, v)?,
    };
    let Inst::Binop {
        op: BinOp::Sub,
        lhs,
        rhs,
    } = func.insts.get(sub_id as usize)?
    else {
        return None;
    };
    (const_imm(func, *lhs) == Some(64)).then_some(*rhs)
}

fn resolve_shl_count(func: &FunctionSsa, count: &ShiftAmount) -> Option<ShlCount> {
    match count {
        ShiftAmount::Imm(c) => Some(ShlCount::Const(*c)),
        ShiftAmount::Value(v) => {
            if let Some(c) = const_imm(func, *v) {
                return Some(ShlCount::Const(c));
            }
            let w = sub64_rhs(func, *v)?;
            match const_imm(func, w) {
                Some(c) => Some(ShlCount::Const(64 - c)),
                None => Some(ShlCount::Complement(w)),
            }
        }
    }
}

/// Attempt to recognize the rotate pattern at the OR named by
/// `or_idx`. Returns `Some((x, by))` on a match. A constant count
/// lands in `1..=63`.
fn match_rotate(func: &FunctionSsa, or_idx: usize) -> Option<(ValueId, RotateBy)> {
    let Inst::Binop {
        op: BinOp::Or,
        lhs,
        rhs,
    } = &func.insts[or_idx]
    else {
        return None;
    };
    let try_one = |a: ValueId, b: ValueId| -> Option<(ValueId, RotateBy)> {
        // a should be the shru leg; b should be the shl leg.
        let shru = func.insts.get(a as usize)?;
        let (x_a, count_a) = match shru {
            Inst::BinopI {
                op: BinOp::Shru,
                lhs,
                rhs_imm,
            } => (*lhs, ShiftAmount::Imm(*rhs_imm)),
            Inst::Binop {
                op: BinOp::Shru,
                lhs,
                rhs,
            } => (*lhs, ShiftAmount::Value(*rhs)),
            _ => return None,
        };
        let shl = func.insts.get(b as usize)?;
        let (x_b, count_b) = match shl {
            Inst::BinopI {
                op: BinOp::Shl,
                lhs,
                rhs_imm,
            } => (*lhs, ShiftAmount::Imm(*rhs_imm)),
            Inst::Binop {
                op: BinOp::Shl,
                lhs,
                rhs,
            } => (*lhs, ShiftAmount::Value(*rhs)),
            _ => return None,
        };
        if x_a != x_b {
            return None;
        }
        match resolve_shl_count(func, &count_b)? {
            // Both counts constant and complementary -> rotate by C.
            ShlCount::Const(cb) => {
                let ca = match count_a {
                    ShiftAmount::Imm(c) => c,
                    ShiftAmount::Value(v) => const_imm(func, v)?,
                };
                if (1..=63).contains(&ca) && (1..=63).contains(&cb) && ca + cb == 64 {
                    Some((x_a, RotateBy::Imm(ca)))
                } else {
                    None
                }
            }
            // The shl count is `64 - vc`; the shru count must be that
            // same `vc`. The hardware rotate masks the count to the
            // operand width, so the 64-bit rotate is correct for every
            // vc.
            ShlCount::Complement(w) => match count_a {
                ShiftAmount::Value(vc) if vc == w => Some((x_a, RotateBy::Val(vc))),
                _ => None,
            },
        }
    };
    try_one(*lhs, *rhs).or_else(|| try_one(*rhs, *lhs))
}

/// The value under a 32-bit truncation or zero-extension of `v` -- an
/// `And` with `0xffffffff` or an unsigned 32-bit `Extend` -- or `v`.
fn low_word(func: &FunctionSsa, v: ValueId) -> ValueId {
    match func.insts.get(v as usize) {
        Some(&Inst::BinopI {
            op: BinOp::And,
            lhs,
            rhs_imm: 0xffff_ffff,
        })
        | Some(&Inst::Extend {
            value: lhs,
            kind: LoadKind::U32,
            ..
        }) => lhs,
        _ => v,
    }
}

/// A shift of `op` with its count, through a 32-bit truncation of it.
fn shift32(func: &FunctionSsa, v: ValueId, want: BinOp) -> Option<(ValueId, ShiftAmount)> {
    match *func.insts.get(low_word(func, v) as usize)? {
        Inst::BinopI { op, lhs, rhs_imm } if op == want => Some((lhs, ShiftAmount::Imm(rhs_imm))),
        Inst::Binop { op, lhs, rhs } if op == want => Some((lhs, ShiftAmount::Value(rhs))),
        _ => None,
    }
}

/// The 32-bit rotate the OR at `or_idx` computes: `(x >> c) | (x << (32 -
/// c))`, the right shift over a zero-extended `x` (or one its range says
/// is) and the left over `x` or an extension of it, its bits above 31
/// unread or cut, which `Ror32` computes from `x`'s low word. Returns that word
/// and the right shift's count, by which the rotate turns.
fn match_rotate32(
    func: &FunctionSsa,
    or_idx: usize,
    high_clear: &core::cell::OnceCell<Vec<bool>>,
) -> Option<(ValueId, RotateBy)> {
    let Inst::Binop {
        op: BinOp::Or,
        lhs,
        rhs,
    } = func.insts[or_idx]
    else {
        return None;
    };
    let try_one = |a: ValueId, b: ValueId| -> Option<(ValueId, RotateBy)> {
        let (xa, right) = shift32(func, a, BinOp::Shru)?;
        let (xb, left) = shift32(func, b, BinOp::Shl)?;
        // The right shift brings zeros down only from a word whose high
        // half is clear: zero-extended, or so by range.
        let x = match func.insts.get(xa as usize)? {
            Inst::BinopI {
                op: BinOp::And,
                rhs_imm: 0xffff_ffff,
                ..
            }
            | Inst::Extend {
                kind: LoadKind::U32,
                ..
            } if xa == xb || low_word(func, xa) == low_word(func, xb) => low_word(func, xa),
            _ if xa == xb
                && high_clear
                    .get_or_init(|| {
                        super::value_range::def_ranges(func, &[])
                            .into_iter()
                            .map(|r| r.high_word_clear())
                            .collect()
                    })
                    .get(xa as usize)
                    == Some(&true) =>
            {
                xa
            }
            _ => return None,
        };
        let value = |c: &ShiftAmount| match *c {
            ShiftAmount::Imm(k) => Some(k),
            ShiftAmount::Value(v) => const_imm(func, v),
        };
        if let (Some(r), Some(l)) = (value(&right), value(&left)) {
            return ((1..32).contains(&r) && r + l == 32).then_some((x, RotateBy::Imm(r)));
        }
        // `32 - n` against `n`, either way round, each through a 32-bit
        // truncation: the right shift's count turns the rotate.
        let ShiftAmount::Value(rc) = right else {
            return None;
        };
        let ShiftAmount::Value(lc) = left else {
            return None;
        };
        let minus = |v: ValueId| match func.insts.get(low_word(func, v) as usize)? {
            &Inst::Binop {
                op: BinOp::Sub,
                lhs,
                rhs,
            } if const_imm(func, lhs) == Some(32) => Some(low_word(func, rhs)),
            _ => None,
        };
        let complementary =
            minus(lc) == Some(low_word(func, rc)) || minus(rc) == Some(low_word(func, lc));
        complementary.then_some((x, RotateBy::Val(rc)))
    };
    try_one(lhs, rhs).or_else(|| try_one(rhs, lhs))
}

/// A 32-bit rotate's runtime count `32 - n`, the right shift's, as `-n`:
/// the rotate reads the count's low five bits, where the two agree. The
/// subtraction is rewritten in place when the shift and its truncation
/// were its only readers; returns the count the rotate takes.
fn negate_count(func: &mut FunctionSsa, uses: &[u32], count: ValueId) -> ValueId {
    let sub = low_word(func, count);
    let Some(&Inst::Binop {
        op: BinOp::Sub,
        lhs,
        rhs,
    }) = func.insts.get(sub as usize)
    else {
        return count;
    };
    let only = |v: ValueId| uses.get(v as usize) == Some(&1);
    if const_imm(func, lhs) != Some(32) || !only(sub) || !(sub == count || only(count)) {
        return count;
    }
    func.insts[sub as usize] = Inst::Neg(low_word(func, rhs));
    sub
}

/// Walk every function, rewrite recognized rotates to `Ror` and the
/// 32-bit ones to `Ror32`.
pub(crate) fn run(funcs: &mut [FunctionSsa]) {
    for func in funcs.iter_mut() {
        let n = func.insts.len();
        let mut rewrites: Vec<(usize, ValueId, RotateBy, BinOp)> = Vec::new();
        let high_clear = core::cell::OnceCell::new();
        for idx in 0..n {
            if let Some((x, by)) = match_rotate(func, idx) {
                rewrites.push((idx, x, by, BinOp::Ror));
            } else if let Some((x, by)) = match_rotate32(func, idx, &high_clear) {
                rewrites.push((idx, x, by, BinOp::Ror32));
            }
        }
        if rewrites.is_empty() {
            continue;
        }
        let needs_uses = rewrites
            .iter()
            .any(|(_, _, by, op)| matches!((*op, by), (BinOp::Ror32, RotateBy::Val(_))));
        let uses = if needs_uses {
            let mut u = alloc::vec![0u32; n];
            func.insts.iter().for_each(|inst| {
                inst.for_each_operand(|v| {
                    if let Some(c) = u.get_mut(v as usize) {
                        *c += 1;
                    }
                })
            });
            u
        } else {
            Vec::new()
        };
        for (idx, x, by, op) in rewrites {
            let by = match (op, by) {
                (BinOp::Ror32, RotateBy::Val(c)) => RotateBy::Val(negate_count(func, &uses, c)),
                (_, by) => by,
            };
            func.insts[idx] = match by {
                RotateBy::Imm(c) => Inst::BinopI {
                    op,
                    lhs: x,
                    rhs_imm: c,
                },
                RotateBy::Val(vc) => Inst::Binop {
                    op,
                    lhs: x,
                    rhs: vc,
                },
            };
        }
    }
}
