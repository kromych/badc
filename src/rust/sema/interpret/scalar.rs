//! The operators on numbers.

use core::cmp::Ordering;

use crate::rust::ast::BinOpKind;
use crate::rust::hir::{BuiltinFloatOp, BuiltinIntOp};
use crate::rust::types::{FloatKind, IntKind, TypeId, TypeKind, TypeTable};

/// What the operators make of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scalar {
    Int(IntKind),
    Float(FloatKind),
    Bool,
    Char,
    /// A thin pointer, a reference, or a function pointer.
    Address,
}

impl Scalar {
    pub fn of(types: &TypeTable, ty: TypeId) -> Option<Self> {
        Some(match types.get(ty) {
            TypeKind::Int(kind) => Self::Int(*kind),
            TypeKind::Float(kind) => Self::Float(*kind),
            TypeKind::Bool => Self::Bool,
            TypeKind::Char => Self::Char,
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } if types.is_fat_ptr(ty) => return None,
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_) => Self::Address,
            _ => return None,
        })
    }

    /// The integer type with the same bits.
    pub fn bits(self) -> IntKind {
        match self {
            Self::Int(kind) => kind,
            Self::Float(FloatKind::F32) | Self::Char => IntKind::U32,
            Self::Float(FloatKind::F64) => IntKind::U64,
            Self::Bool => IntKind::U8,
            Self::Address => IntKind::Usize,
        }
    }
}

/// The low bits of `value` as a number of the type `kind`; one of `u128` as its bit pattern.
pub(super) fn wrap(kind: IntKind, value: i128) -> i128 {
    let unused = 128 - u32::from(kind.bits());
    let high = value << unused;
    if kind.signed() {
        high >> unused
    } else {
        (high as u128 >> unused) as i128
    }
}

/// Whether `value` is a number of the type `kind`.
fn fits(kind: IntKind, value: i128) -> bool {
    kind.bits() == 128 || wrap(kind, value) == value
}

pub(super) fn compare(kind: IntKind, a: i128, b: i128) -> Ordering {
    if kind.signed() {
        a.cmp(&b)
    } else {
        (a as u128).cmp(&(b as u128))
    }
}

/// The result of an operator, cut to the type, and whether it was cut.
pub(super) type Cut = (i128, bool);

/// `a op b` for the operators that keep the type, `None` for others and for a division by zero.
pub(super) fn int(op: BinOpKind, kind: IntKind, a: i128, b: i128) -> Option<Cut> {
    let is_u128 = kind == IntKind::U128;
    let (ua, ub) = (a as u128, b as u128);
    let of = |(value, is_cut): (u128, bool)| (value as i128, is_cut);
    let (value, is_cut) = match op {
        BinOpKind::Add if is_u128 => of(ua.overflowing_add(ub)),
        BinOpKind::Sub if is_u128 => of(ua.overflowing_sub(ub)),
        BinOpKind::Mul if is_u128 => of(ua.overflowing_mul(ub)),
        BinOpKind::Div if is_u128 => of((ua.checked_div(ub)?, false)),
        BinOpKind::Rem if is_u128 => of((ua.checked_rem(ub)?, false)),
        BinOpKind::Add => a.overflowing_add(b),
        BinOpKind::Sub => a.overflowing_sub(b),
        BinOpKind::Mul => a.overflowing_mul(b),
        BinOpKind::Div if b != 0 => a.overflowing_div(b),
        // The remainder of the smallest number and -1 is 0, but the division overflows.
        BinOpKind::Rem if b != 0 => {
            let (_, is_cut) = int(BinOpKind::Div, kind, a, b)?;
            (a.wrapping_rem(b), is_cut)
        }
        BinOpKind::BitAnd => (a & b, false),
        BinOpKind::BitOr => (a | b, false),
        BinOpKind::BitXor => (a ^ b, false),
        _ => return None,
    };
    Some((wrap(kind, value), is_cut || !fits(kind, value)))
}

/// `a << by` or `a >> by`. The amount is cut to the width of the type.
pub(super) fn shift(op: BinOpKind, kind: IntKind, a: i128, by: i128) -> Cut {
    let bits = i128::from(kind.bits());
    let is_cut = !(0..bits).contains(&by);
    let by = (by & (bits - 1)) as u32;
    let value = match (op, kind.signed()) {
        (BinOpKind::Shl, _) => a << by,
        (_, true) => a >> by,
        (_, false) => (a as u128 >> by) as i128,
    };
    (wrap(kind, value), is_cut)
}

pub(super) fn float(op: BinOpKind, kind: FloatKind, a: f64, b: f64) -> Option<f64> {
    fn calculate<F>(op: BinOpKind, a: F, b: F) -> Option<F>
    where
        F: core::ops::Add<Output = F>
            + core::ops::Sub<Output = F>
            + core::ops::Mul<Output = F>
            + core::ops::Div<Output = F>
            + core::ops::Rem<Output = F>,
    {
        Some(match op {
            BinOpKind::Add => a + b,
            BinOpKind::Sub => a - b,
            BinOpKind::Mul => a * b,
            BinOpKind::Div => a / b,
            BinOpKind::Rem => a % b,
            _ => return None,
        })
    }
    let value = match kind {
        FloatKind::F32 => calculate(op, a as f32, b as f32).map(f64::from),
        FloatKind::F64 => calculate(op, a, b),
    };
    value.map(one_nan)
}

/// `value`, or the one NaN that calculations have as their result, whatever the host makes.
pub(super) fn one_nan(value: f64) -> f64 {
    match value.is_nan() {
        true => f64::NAN,
        false => value,
    }
}

/// What a comparison operator says of an order, `None` if one operand is not a number.
pub(super) fn holds(op: BinOpKind, order: Option<Ordering>) -> Option<bool> {
    Some(match op {
        BinOpKind::Eq => order == Some(Ordering::Equal),
        BinOpKind::Ne => order != Some(Ordering::Equal),
        BinOpKind::Lt => order == Some(Ordering::Less),
        BinOpKind::Le => matches!(order, Some(Ordering::Less | Ordering::Equal)),
        BinOpKind::Gt => order == Some(Ordering::Greater),
        BinOpKind::Ge => matches!(order, Some(Ordering::Greater | Ordering::Equal)),
        _ => return None,
    })
}

pub(super) fn builtin_int(op: BuiltinIntOp, kind: IntKind, a: i128, b: i128) -> i128 {
    let bits = u32::from(kind.bits());
    // The bits of the number alone.
    let low = a as u128 & (u128::MAX >> (128 - bits));
    let value = match op {
        BuiltinIntOp::WrappingAdd => a.wrapping_add(b),
        BuiltinIntOp::WrappingSub => a.wrapping_sub(b),
        BuiltinIntOp::WrappingMul => a.wrapping_mul(b),
        BuiltinIntOp::WrappingNeg => a.wrapping_neg(),
        BuiltinIntOp::SaturatingAdd | BuiltinIntOp::SaturatingSub => {
            return saturate(op == BuiltinIntOp::SaturatingAdd, kind, a, b);
        }
        BuiltinIntOp::Min if compare(kind, a, b) == Ordering::Less => a,
        BuiltinIntOp::Max if compare(kind, a, b) == Ordering::Greater => a,
        BuiltinIntOp::Min | BuiltinIntOp::Max => b,
        BuiltinIntOp::CountOnes => i128::from(low.count_ones()),
        BuiltinIntOp::LeadingZeros => i128::from(low.leading_zeros() - (128 - bits)),
        BuiltinIntOp::TrailingZeros => i128::from(low.trailing_zeros().min(bits)),
        BuiltinIntOp::SwapBytes => (low.swap_bytes() >> (128 - bits)) as i128,
        BuiltinIntOp::RotateLeft | BuiltinIntOp::RotateRight => {
            let by = (b as u128 % u128::from(bits)) as u32;
            let left = match op {
                BuiltinIntOp::RotateLeft => by,
                _ => (bits - by) % bits,
            };
            let right = (bits - left) % bits;
            (low << left | low >> right) as i128
        }
    };
    wrap(kind, value)
}

/// The sum or the difference, or the nearest number of the type.
fn saturate(is_sum: bool, kind: IntKind, a: i128, b: i128) -> i128 {
    let op = if is_sum {
        BinOpKind::Add
    } else {
        BinOpKind::Sub
    };
    match int(op, kind, a, b) {
        Some((value, false)) => value,
        // Too large if the second operand moves the first one up.
        _ => {
            let is_up = if kind.signed() {
                (b >= 0) == is_sum
            } else {
                is_sum
            };
            if is_up {
                kind.max_val_u128() as i128
            } else {
                kind.min_val()
            }
        }
    }
}

pub(super) fn builtin_float(op: BuiltinFloatOp, kind: FloatKind, a: f64, b: f64) -> f64 {
    let value = match op {
        BuiltinFloatOp::Abs => a.abs(),
        BuiltinFloatOp::Sqrt if kind == FloatKind::F32 => one_nan((a as f32).sqrt().into()),
        BuiltinFloatOp::Sqrt => one_nan(a.sqrt()),
        BuiltinFloatOp::Floor => one_nan(a.floor()),
        BuiltinFloatOp::Ceil => one_nan(a.ceil()),
        BuiltinFloatOp::Trunc => one_nan(a.trunc()),
        BuiltinFloatOp::Min if a < b => a,
        BuiltinFloatOp::Max if a > b => a,
        BuiltinFloatOp::Min | BuiltinFloatOp::Max => b,
        BuiltinFloatOp::ToBits | BuiltinFloatOp::FromBits => a,
    };
    match kind {
        FloatKind::F32 => f64::from(value as f32),
        FloatKind::F64 => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_cut_to_their_type() {
        let (add, sub, mul) = (BinOpKind::Add, BinOpKind::Sub, BinOpKind::Mul);
        assert_eq!(int(add, IntKind::U8, 200, 100), Some((44, true)));
        assert_eq!(int(sub, IntKind::I8, -128, 1), Some((127, true)));
        assert_eq!(
            int(sub, IntKind::Usize, 0, 1),
            Some((u64::MAX.into(), true))
        );
        assert_eq!(
            int(mul, IntKind::U64, u64::MAX.into(), 2),
            Some(((u64::MAX - 1).into(), true))
        );
        assert_eq!(
            int(mul, IntKind::I64, i64::MIN.into(), 1),
            Some((i64::MIN.into(), false))
        );
        assert_eq!(int(add, IntKind::U128, -1, 1), Some((0, true)));
        assert_eq!(
            int(add, IntKind::I128, i128::MAX, 1),
            Some((i128::MIN, true))
        );
        assert_eq!(
            int(BinOpKind::Div, IntKind::I32, i32::MIN.into(), -1),
            Some((i32::MIN.into(), true))
        );
        assert_eq!(
            int(BinOpKind::Rem, IntKind::I32, i32::MIN.into(), -1),
            Some((0, true))
        );
        assert_eq!(int(BinOpKind::Rem, IntKind::I8, -7, 3), Some((-1, false)));
        assert_eq!(int(BinOpKind::Div, IntKind::U8, 1, 0), None);
        assert_eq!(shift(BinOpKind::Shl, IntKind::U32, 1, 40), (256, true));
        assert_eq!(shift(BinOpKind::Shr, IntKind::I8, -128, 7), (-1, false));
        assert_eq!(shift(BinOpKind::Shr, IntKind::U128, -1, 127), (1, false));
    }

    #[test]
    fn builtin_operators_match_the_library() {
        let ints = [i32::MIN, -1, 0, 1, 7, 0x1234_5678, i32::MAX];
        for a in ints {
            for b in ints {
                let of = |op| builtin_int(op, IntKind::I32, a.into(), b.into()) as i32;
                assert_eq!(of(BuiltinIntOp::SaturatingAdd), a.saturating_add(b));
                assert_eq!(of(BuiltinIntOp::SaturatingSub), a.saturating_sub(b));
                assert_eq!(of(BuiltinIntOp::WrappingMul), a.wrapping_mul(b));
                assert_eq!(of(BuiltinIntOp::Min), a.min(b));
                assert_eq!(of(BuiltinIntOp::RotateLeft), a.rotate_left(b as u32 % 32));
                assert_eq!(of(BuiltinIntOp::RotateRight), a.rotate_right(b as u32 % 32));
                let (ua, ub) = (a as u32, b as u32);
                let of = |op| builtin_int(op, IntKind::U32, ua.into(), ub.into()) as u32;
                assert_eq!(of(BuiltinIntOp::SaturatingAdd), ua.saturating_add(ub));
                assert_eq!(of(BuiltinIntOp::SaturatingSub), ua.saturating_sub(ub));
                assert_eq!(of(BuiltinIntOp::Max), ua.max(ub));
            }
            let of = |op| builtin_int(op, IntKind::I32, a.into(), 0) as i32;
            assert_eq!(of(BuiltinIntOp::CountOnes), a.count_ones() as i32);
            assert_eq!(of(BuiltinIntOp::LeadingZeros), a.leading_zeros() as i32);
            assert_eq!(of(BuiltinIntOp::TrailingZeros), a.trailing_zeros() as i32);
            assert_eq!(of(BuiltinIntOp::SwapBytes), a.swap_bytes());
        }
    }

    #[test]
    fn floats_are_rounded_once() {
        let third = float(BinOpKind::Div, FloatKind::F32, 1.0, 3.0).unwrap();
        assert_eq!(third as f32, 1.0f32 / 3.0);
        assert_eq!(float(BinOpKind::Rem, FloatKind::F64, 5.5, -2.0), Some(1.5));
        assert_eq!(holds(BinOpKind::Ne, f64::NAN.partial_cmp(&1.0)), Some(true));
        assert_eq!(
            holds(BinOpKind::Ge, f64::NAN.partial_cmp(&1.0)),
            Some(false)
        );
    }
}
