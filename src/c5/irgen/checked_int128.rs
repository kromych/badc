//! Integer sanitizer checks on the low and high words of a C __int128.
//! UBSan reads wide integer operands by address. Make copies only on
//! the reporting path, before any compound assignment updates its object.

use super::*;
use crate::c5::ast::SanitizeCheck;
use crate::c5::compiler::sanitize::Check;

impl Walker<'_> {
    pub(super) fn checked_int128_binary(
        &mut self,
        b: &mut SsaBuilder,
        check: SanitizeCheck,
        op: BinOp,
        a: Halves,
        rhs: ExprId,
        ty: i64,
    ) -> Result<Halves, WalkError> {
        let c = self.int128_operand(b, rhs)?;
        match op {
            BinOp::Shl | BinOp::Shr | BinOp::Shru => {
                let flag = Self::int128_shift_flag(b, check, op, a, c);
                self.report_failed_check_with(b, check, flag, |b| {
                    // Each shift operand keeps its own promoted type.
                    let amount = if self.expr_is_int128_value(rhs) {
                        self.int128_materialize(b, c)
                    } else {
                        c.0
                    };
                    alloc::vec![self.int128_materialize(b, a), amount]
                });
                Ok(match b.peek_imm(c.0) {
                    Some(k) => Self::int128_shift_const(b, op, a, k),
                    None => Self::int128_shift(b, op, a, c.0),
                })
            }
            BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu => {
                let flag = Self::int128_divide_flag(b, check, a, c);
                self.report_int128_pair(b, check, flag, a, c);
                Ok(self.int128_div_or_rem(b, op, a, c))
            }
            _ => Ok(self.checked_int128_arith(b, check, op, a, c, ty)),
        }
    }

    pub(super) fn checked_int128_arith(
        &self,
        b: &mut SsaBuilder,
        check: SanitizeCheck,
        op: BinOp,
        a: Halves,
        c: Halves,
        ty: i64,
    ) -> Halves {
        // The usual arithmetic conversions give both operands the
        // signedness of the common type, including a widened negative int.
        let signed = !is_unsigned_ty(ty);
        let (result, flag) = Self::checked_arith_128(b, op, (a, signed), (c, signed), !signed);
        self.report_int128_pair(b, check, flag, a, c);
        result
    }

    fn report_int128_pair(
        &self,
        b: &mut SsaBuilder,
        check: SanitizeCheck,
        flag: ValueId,
        a: Halves,
        c: Halves,
    ) {
        self.report_failed_check_with(b, check, flag, |b| {
            alloc::vec![self.int128_materialize(b, a), self.int128_materialize(b, c)]
        });
    }

    fn int128_shift_flag(
        b: &mut SsaBuilder,
        check: SanitizeCheck,
        op: BinOp,
        a: Halves,
        c: Halves,
    ) -> ValueId {
        // An exponent with any high bits set (including a negative
        // exponent) is out of range even if the low word is small.
        let high = b.binop_imm(BinOp::Ne, c.1, 0);
        let large = b.binop_imm(BinOp::Uge, c.0, 128);
        let too_far = b.binop(BinOp::Or, high, large);
        let mut flag = if check.checks & Check::ShiftExponent.bit() != 0 {
            too_far
        } else {
            b.imm(0)
        };
        if op == BinOp::Shl && check.checks & Check::ShiftBase.bit() != 0 {
            // For a valid count, no bit may reach or cross the sign bit.
            let keep = b.binop_imm(BinOp::Xor, c.0, 127);
            let lost = match b.peek_imm(keep) {
                Some(k) => Self::int128_shift_const(b, BinOp::Shru, a, k),
                None => Self::int128_shift(b, BinOp::Shru, a, keep),
            };
            let lost = Self::int128_to_bool(b, lost);
            let valid = b.binop_imm(BinOp::Xor, too_far, 1);
            let base = b.binop(BinOp::And, valid, lost);
            flag = b.binop(BinOp::Or, flag, base);
        }
        flag
    }

    fn int128_divide_flag(
        b: &mut SsaBuilder,
        check: SanitizeCheck,
        a: Halves,
        c: Halves,
    ) -> ValueId {
        let zero = b.imm(0);
        let mut flag = if check.checks & Check::IntegerDivideByZero.bit() != 0 {
            Self::int128_cmp(b, BinOp::Eq, c, (zero, zero))
        } else {
            zero
        };
        if check.checks & Check::SignedIntegerOverflow.bit() != 0 {
            let min = (zero, b.imm(i64::MIN));
            let neg1 = b.imm(-1);
            let is_min = Self::int128_cmp(b, BinOp::Eq, a, min);
            let by_neg1 = Self::int128_cmp(b, BinOp::Eq, c, (neg1, neg1));
            let overflow = b.binop(BinOp::And, is_min, by_neg1);
            flag = b.binop(BinOp::Or, flag, overflow);
        }
        flag
    }
}
