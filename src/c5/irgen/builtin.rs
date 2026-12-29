//! GCC builtins that are not intrinsic instructions: the checked
//! arithmetic, the constant-size memory transfers, and the bit-count
//! forms built on `Inst::BitCount`.

use super::access::{
    load_kind_for, load_kind_for_width, store_kind_for, store_kind_for_width, store_place,
};
use super::types::type_size_bytes;
use super::*;
use crate::badc_codegen::ir::{AsmConstraint, AsmOperand, BitCountOp};
use crate::c5::ast::expr_ty;

/// How deep a check's failure flag is folded over constant operands
/// ([`SsaBuilder::peek_const`]); a signed left shift's nests six operations.
const FLAG_FOLD_DEPTH: u32 = 8;

impl<'a> Walker<'a> {
    /// A string function `-finline-stringops` expands inline (an
    /// `Expr::MemLoop`): a loop over the bytes, one at a time, its index in
    /// a frame slot. `memmove` copies upward unless the destination lies
    /// inside the source above it (C17 7.24.2.2); `memcmp` compares the
    /// bytes as `unsigned char` and yields the first pair's difference
    /// (7.24.4.1). The value is that difference, or the destination.
    pub(super) fn walk_mem_loop(
        &mut self,
        b: &mut SsaBuilder,
        op: crate::c5::ast::StringOp,
        (a, c, len): (ExprId, ExprId, ExprId),
    ) -> Result<ValueId, WalkError> {
        use crate::c5::ast::StringOp;
        let p = self.walk_expr_rvalue(b, a)?;
        let q = self.walk_expr_rvalue(b, c)?;
        let n = self.walk_expr_rvalue(b, len)?;
        let (index, result) = (b.alloc_synthetic_local(), b.alloc_synthetic_local());
        let initial = if op == StringOp::Compare { b.imm(0) } else { p };
        b.store_local(result, initial, StoreKind::I64);
        let (up, after) = (b.new_block(), b.new_block());
        let down = (op == StringOp::Move).then(|| b.new_block());
        match down {
            Some(down) => {
                let gap = b.binop(BinOp::Sub, p, q);
                let clear = b.binop(BinOp::Uge, gap, n);
                b.branch_zero(clear, down, up);
            }
            None => b.jmp(up),
        }
        b.switch_to(up);
        let zero = b.imm(0);
        b.store_local(index, zero, StoreKind::I64);
        let (head, body) = (b.new_block(), b.new_block());
        b.jmp(head);
        b.switch_to(head);
        let i = b.load_local(index, LoadKind::I64);
        let more = b.binop(BinOp::Ult, i, n);
        b.branch_zero(more, after, body);
        b.switch_to(body);
        let at = b.binop(BinOp::Add, p, i);
        match op {
            StringOp::Set => {
                b.store(at, q, StoreKind::I8);
            }
            StringOp::Copy | StringOp::Move => {
                let from = b.binop(BinOp::Add, q, i);
                let byte = b.load(from, LoadKind::U8);
                b.store(at, byte, StoreKind::I8);
            }
            StringOp::Compare => {
                let other = b.binop(BinOp::Add, q, i);
                let (x, y) = (b.load(at, LoadKind::U8), b.load(other, LoadKind::U8));
                let diff = b.binop(BinOp::Sub, x, y);
                let (differs, same) = (b.new_block(), b.new_block());
                b.branch_zero(diff, same, differs);
                b.switch_to(differs);
                b.store_local(result, diff, StoreKind::I64);
                b.jmp(after);
                b.switch_to(same);
            }
        }
        let next = b.binop_imm(BinOp::Add, i, 1);
        b.store_local(index, next, StoreKind::I64);
        b.jmp(head);
        if let Some(down) = down {
            b.switch_to(down);
            b.store_local(index, n, StoreKind::I64);
            let (head, body) = (b.new_block(), b.new_block());
            b.jmp(head);
            b.switch_to(head);
            let i = b.load_local(index, LoadKind::I64);
            b.branch_zero(i, after, body);
            b.switch_to(body);
            let j = b.binop_imm(BinOp::Add, i, -1);
            b.store_local(index, j, StoreKind::I64);
            let (to, from) = (b.binop(BinOp::Add, p, j), b.binop(BinOp::Add, q, j));
            let byte = b.load(from, LoadKind::U8);
            b.store(to, byte, StoreKind::I8);
            b.jmp(head);
        }
        b.switch_to(after);
        Ok(b.load_local(result, LoadKind::I64))
    }

    /// Expand a `__builtin_memcpy` / `__builtin_memmove` /
    /// `__builtin_memset` whose byte count is a constant. The copy rides
    /// `Inst::Mcpy`, which transfers forward in units and so carries the
    /// non-overlap requirement of C99 7.21.2.1. The move loads every unit
    /// before storing any, which is defined for overlapping objects
    /// (7.21.2.2). The fill splats its byte across a register and stores
    /// it. The value is the destination address.
    pub(super) fn walk_mem_transfer(
        &mut self,
        b: &mut SsaBuilder,
        op: MemTransferOp,
        dst_expr: ExprId,
        src_expr: ExprId,
        size: i64,
        align: u32,
    ) -> Result<ValueId, WalkError> {
        let dst = self.walk_expr_rvalue(b, dst_expr)?;
        let src = self.walk_expr_rvalue(b, src_expr)?;
        // The place of an operand may be less aligned than its type.
        let align = match (self.strict_align, op) {
            (false, _) => align,
            (true, MemTransferOp::Fill) => align.min(self.address_align(dst_expr)),
            (true, _) => {
                (align.min(self.address_align(dst_expr))).min(self.address_align(src_expr))
            }
        };
        if op == MemTransferOp::Copy {
            b.mcpy(dst, src, size, align);
            return Ok(dst);
        }
        let chunks: alloc::vec::Vec<(i64, LoadKind, StoreKind)> = mem_transfer_chunks(size, align)
            .into_iter()
            .map(|(off, w)| (off, load_kind_for_width(w), store_kind_for_width(w)))
            .collect();
        if op == MemTransferOp::Fill {
            // C99 7.21.6.1p2 converts the fill value to `unsigned char`;
            // the splat repeats that byte across the store width.
            let byte = b.binop_imm(BinOp::And, src, 0xff);
            let mut splat = [(1u32, byte); 4].map(|(w, v)| (w, v));
            for i in 1..4 {
                let (w, prev) = splat[i - 1];
                let shifted = b.binop_imm(BinOp::Shl, prev, i64::from(w) * 8);
                splat[i] = (w * 2, b.binop(BinOp::Or, prev, shifted));
            }
            for (off, _, sk) in chunks {
                let v = match sk {
                    StoreKind::I64 => splat[3].1,
                    StoreKind::I32 => splat[2].1,
                    StoreKind::I16 => splat[1].1,
                    _ => byte,
                };
                let p = b.binop_imm(BinOp::Add, dst, off);
                b.store(p, v, sk);
            }
            return Ok(dst);
        }
        let loaded: alloc::vec::Vec<(i64, StoreKind, ValueId)> = chunks
            .into_iter()
            .map(|(off, lk, sk)| {
                let p = b.binop_imm(BinOp::Add, src, off);
                (off, sk, b.load(p, lk))
            })
            .collect();
        for (off, sk, v) in loaded {
            let p = b.binop_imm(BinOp::Add, dst, off);
            b.store(p, v, sk);
        }
        Ok(dst)
    }

    /// Lower a `__builtin_{add,sub,mul}_overflow(a, b, dst)`: store
    /// the wrapped `a op b` through `dst` and yield the overflow flag.
    /// Under 8 bytes the operands are already extended in the register,
    /// so `a op b` is exact and overflow is exactly where truncation
    /// changes it; at 8 bytes the carry and sign-overflow formulas
    /// decide, with a guarded division for the multiply.
    pub(super) fn walk_checked_arith(
        &mut self,
        b: &mut SsaBuilder,
        op: i64,
        a_expr: ExprId,
        b_expr: ExprId,
        dst_expr: ExprId,
        elem_ty: i64,
    ) -> Result<ValueId, WalkError> {
        let store_kind = store_kind_for(elem_ty, self.target);
        let w = type_size_bytes(elem_ty, self.target);
        // The 64-bit forms are exact only for operands narrower than the
        // register under a narrower result, and for operands of the
        // result's signedness under a 64-bit one; anything else takes the
        // 128-bit form, which tracks the exact value.
        let unsigned = is_unsigned_ty(elem_ty);
        let operand = |id| expr_ty(self.ast.expr(id)).unwrap_or(Ty::Int as i64);
        let (ta, tb) = (operand(a_expr), operand(b_expr));
        // A non-negative constant reads the same at either signedness.
        let same_sign = |id| {
            matches!(self.ast.expr(id), crate::c5::ast::Expr::IntLit { val, .. } if *val >= 0)
                || self.checked_operand_is_signed(id) != unsigned
        };
        let exact64 = if w < 8 {
            type_size_bytes(ta, self.target) < 8 && type_size_bytes(tb, self.target) < 8
        } else {
            same_sign(a_expr) && same_sign(b_expr)
        };
        if self.is_int128_value_ty(elem_ty)
            || self.expr_is_int128_value(a_expr)
            || self.expr_is_int128_value(b_expr)
            || !exact64
        {
            return self.walk_checked_arith_128(b, op, a_expr, b_expr, dst_expr, elem_ty);
        }
        // The wrapped-value and overflow-flag formulas below operate on a
        // 1/2/4/8-byte scalar in a 64-bit register; a wider or aggregate
        // operand has no such form and would yield a wrong flag / value.
        if !matches!(w, 1 | 2 | 4 | 8) {
            return Err(WalkError::UnsupportedExpr {
                id: dst_expr,
                kind: "__builtin_*_overflow requires a 1/2/4/8-byte scalar type",
            });
        }
        let bin = match op {
            0 => BinOp::Add,
            1 => BinOp::Sub,
            _ => BinOp::Mul,
        };
        let seg = self.access_seg(dst_expr, elem_ty)?;
        let va = self.walk_expr_rvalue(b, a_expr)?;
        let vb = self.walk_expr_rvalue(b, b_expr)?;
        let addr = self.walk_expr_rvalue(b, dst_expr)?;
        let align = self.pointee_align(dst_expr, w as u32);

        if w < 8 {
            let raw = b.binop(bin, va, vb);
            let wrapped = self.extend_atomic_result(b, raw, elem_ty);
            store_place(b, addr, wrapped, store_kind, seg, false, align);
            return Ok(b.binop(BinOp::Ne, raw, wrapped));
        }

        let wrapped = b.binop(bin, va, vb);
        store_place(b, addr, wrapped, store_kind, seg, false, align);
        let flag = match unsigned {
            true => unsigned_overflow64(b, bin, va, vb, wrapped),
            false => signed_overflow64(b, bin, va, vb, wrapped),
        };
        Ok(flag)
    }

    /// A `+`, `-` or `*` under `-fsanitize=signed-integer-overflow` or
    /// `unsigned-integer-overflow`:
    /// the 64-bit value [`Self::walk_binary`] gives, which the parser's
    /// renormalization narrows, and where the type cannot represent the
    /// exact value, the check's handler called with the site and the
    /// operands, or a trap.
    pub(super) fn walk_checked_binary(
        &mut self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        op: BinOp,
        (lhs, rhs): (ExprId, ExprId),
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        if self.is_int128_value_ty(ty) {
            let a = self.int128_operand(b, lhs)?;
            let result = self.checked_int128_binary(b, check, op, a, rhs, ty)?;
            return Ok(self.int128_materialize(b, result));
        }
        if Self::is_pointer_step(check) {
            let lhs_is_pointer = expr_ty(self.ast.expr(lhs)).is_some_and(is_pointer_ty);
            let (base, offset) = if lhs_is_pointer {
                let base = self.walk_expr_rvalue(b, lhs)?;
                (base, self.pointer_offset(b, rhs)?)
            } else {
                let offset = self.pointer_offset(b, lhs)?;
                (self.walk_expr_rvalue(b, rhs)?, offset)
            };
            return Ok(self.checked_pointer_step(b, check, base, offset, op == BinOp::Sub));
        }
        let va = self.walk_expr_rvalue(b, lhs)?;
        if matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru) {
            return self.checked_scalar_shift(b, check, op, va, rhs, ty);
        }
        let vb = self.walk_expr_rvalue(b, rhs)?;
        if !matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul) {
            let flag = self.divide_flag(b, check, (va, vb), ty);
            self.report_failed_check(b, check, flag, &[va, vb]);
            let width = self.divmod_operand_width(op, ty, lhs, rhs);
            let mask = self.operand_mask(op, ty, lhs, rhs);
            return Ok(Self::int_binop_values(b, op, va, vb, width, mask));
        }
        let raw = b.binop(op, va, vb);
        let flag = self.overflow_flag(b, op, (va, vb), raw, ty);
        self.report_failed_check(b, check, flag, &[va, vb]);
        Ok(raw)
    }

    /// Whether `check` is the check of a pointer step.
    pub(super) fn is_pointer_step(check: crate::c5::ast::SanitizeCheck) -> bool {
        check.checks == crate::c5::compiler::sanitize::Check::PointerOverflow.bit()
    }

    /// The byte offset node `off` of a pointer step, evaluated: its value,
    /// whether it is signed, and where the parser scaled an index by a
    /// constant element size, the flag of the product overflowing.
    pub(super) fn pointer_offset(
        &mut self,
        b: &mut SsaBuilder,
        off: ExprId,
    ) -> Result<PointerOffset, WalkError> {
        if let Expr::Binary {
            op: BinOp::Mul,
            lhs,
            rhs,
            ty,
        } = *self.ast.expr(off)
            && let Some(k) = self.const_fold_int(rhs).filter(|&k| k > 1)
        {
            let index = self.walk_expr_rvalue(b, lhs)?;
            let value = b.binop_imm(BinOp::Mul, index, k);
            let signed = !is_unsigned_ty(ty);
            let overflow = if signed {
                let (hi, lo) = (b.imm(i64::MAX / k), b.imm(i64::MIN / k));
                let above = b.binop(BinOp::Gt, index, hi);
                let below = b.binop(BinOp::Lt, index, lo);
                b.binop(BinOp::Or, above, below)
            } else {
                let hi = b.imm((u64::MAX / k as u64) as i64);
                b.binop(BinOp::Ugt, index, hi)
            };
            return Ok(PointerOffset {
                value,
                signed,
                overflow: Some(overflow),
            });
        }
        let signed = !expr_ty(self.ast.expr(off)).is_some_and(is_unsigned_ty);
        Ok(PointerOffset {
            value: self.walk_expr_rvalue(b, off)?,
            signed,
            overflow: None,
        })
    }

    /// `base` stepped by `offset`, back where `sub`, with `check` reporting
    /// the step `-fsanitize=pointer-overflow` finds undefined in C: a null
    /// base or result, a result on the wrong side of the base
    /// for the direction -- a signed offset's sign, an unsigned offset's
    /// operator -- or the offset's scaling overflowing. The handler takes
    /// the base and the result.
    pub(super) fn checked_pointer_step(
        &mut self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        base: ValueId,
        offset: PointerOffset,
        sub: bool,
    ) -> ValueId {
        let op = if sub { BinOp::Sub } else { BinOp::Add };
        let result = b.binop(op, base, offset.value);
        let zero = b.imm(0);
        let null_base = b.binop(BinOp::Eq, base, zero);
        let null_result = b.binop(BinOp::Eq, result, zero);
        let null = b.binop(BinOp::Or, null_base, null_result);
        let wrong_side = if offset.signed {
            let forward_op = if sub { BinOp::Le } else { BinOp::Ge };
            let forward = b.binop(forward_op, offset.value, zero);
            let ahead = b.binop(BinOp::Uge, result, base);
            b.binop(BinOp::Ne, forward, ahead)
        } else if sub {
            b.binop(BinOp::Ugt, result, base)
        } else {
            b.binop(BinOp::Ult, result, base)
        };
        let mut flag = b.binop(BinOp::Or, null, wrong_side);
        if let Some(overflow) = offset.overflow {
            flag = b.binop(BinOp::Or, flag, overflow);
        }
        self.report_failed_check(b, check, flag, &[base, result]);
        result
    }

    /// A scalar shift can still have a 128-bit exponent. Only the
    /// low word takes part in the shift, but the check needs both.
    pub(super) fn checked_scalar_shift(
        &mut self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        op: BinOp,
        va: ValueId,
        rhs: ExprId,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        let (vb, high) = if self.expr_is_int128_value(rhs) {
            let (lo, hi) = self.int128_operand(b, rhs)?;
            (lo, Some(hi))
        } else {
            (self.walk_expr_rvalue(b, rhs)?, None)
        };
        let flag = self.shift_flag(b, check, op, (va, vb), ty, high);
        self.report_failed_check_with(b, check, flag, |b| {
            let count = high.map_or(vb, |hi| self.int128_materialize(b, (vb, hi)));
            alloc::vec![va, count]
        });
        Ok(Self::int_binop_values(b, op, va, vb, None, 0))
    }

    /// Whether `va op vb`, a shift of a left operand promoted to `ty`,
    /// fails `check`: an amount below 0 or at the width or above
    /// (`shift-exponent`), or for a signed left shift, a negative value or
    /// one whose bits at or above the result's sign bit, after the shift,
    /// are not all zero (`shift-base`, C11 6.5.7p4).
    fn shift_flag(
        &mut self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        op: BinOp,
        (va, vb): (ValueId, ValueId),
        ty: i64,
        high: Option<ValueId>,
    ) -> ValueId {
        use crate::c5::compiler::sanitize::Check;
        let bits = 8 * type_size_bytes(ty, self.target) as i64;
        let width = b.imm(bits);
        let mut too_far = b.binop(BinOp::Uge, vb, width);
        if let Some(hi) = high {
            let nonzero = b.binop_imm(BinOp::Ne, hi, 0);
            too_far = b.binop(BinOp::Or, too_far, nonzero);
        }
        let mut flag = if check.checks & Check::ShiftExponent.bit() != 0 {
            too_far
        } else {
            b.imm(0)
        };
        if op == BinOp::Shl && check.checks & Check::ShiftBase.bit() != 0 {
            // The value is sign-extended in the register, so shifting it
            // right by `bits - 1 - amount` leaves the bits that land at or
            // above the sign bit, the sign included.
            let amount = b.binop_imm(BinOp::And, vb, bits - 1);
            let top = b.imm(bits - 1);
            let keep = b.binop(BinOp::Sub, top, amount);
            let lost = b.binop(BinOp::Shr, va, keep);
            let zero = b.imm(0);
            let lost = b.binop(BinOp::Ne, lost, zero);
            let one = b.imm(1);
            let in_range = b.binop(BinOp::Xor, too_far, one);
            let base = b.binop(BinOp::And, lost, in_range);
            flag = b.binop(BinOp::Or, flag, base);
        }
        flag
    }

    /// Whether the `/` or `%` of `va` by `vb` in `ty` fails `check`: a zero
    /// divisor (`integer-divide-by-zero`), or for a signed type the
    /// type's minimum by -1 (`signed-integer-overflow`).
    pub(super) fn divide_flag(
        &mut self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        (va, vb): (ValueId, ValueId),
        ty: i64,
    ) -> ValueId {
        use crate::c5::compiler::sanitize::Check;
        let zero = b.imm(0);
        let mut flag = if check.checks & Check::IntegerDivideByZero.bit() != 0 {
            b.binop(BinOp::Eq, vb, zero)
        } else {
            b.imm(0)
        };
        if check.checks & Check::SignedIntegerOverflow.bit() != 0 {
            let bits = 8 * type_size_bytes(ty, self.target) as u32;
            let min = b.imm(i64::MIN >> (64 - bits));
            let neg1 = b.imm(-1);
            let is_min = b.binop(BinOp::Eq, va, min);
            let by_neg1 = b.binop(BinOp::Eq, vb, neg1);
            let overflow = b.binop(BinOp::And, is_min, by_neg1);
            flag = b.binop(BinOp::Or, flag, overflow);
        }
        flag
    }

    /// `-x` under `-fsanitize=signed-integer-overflow`, `0 - x`, which
    /// overflows for the type's minimum alone, or `unsigned-integer-overflow`,
    /// for every `x` but 0; reported with `x`.
    pub(super) fn walk_checked_neg(
        &mut self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        child: ExprId,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        if self.is_int128_value_ty(ty) {
            let a = self.int128_operand(b, child)?;
            let zero = b.imm(0);
            let signed = !is_unsigned_ty(ty);
            let (result, flag) = Self::checked_arith_128(
                b,
                BinOp::Sub,
                ((zero, zero), signed),
                (a, signed),
                !signed,
            );
            self.report_failed_check_with(b, check, flag, |b| {
                alloc::vec![self.int128_materialize(b, a)]
            });
            return Ok(self.int128_materialize(b, result));
        }
        let v = self.walk_expr_rvalue(b, child)?;
        let zero = b.imm(0);
        let raw = b.binop(BinOp::Sub, zero, v);
        let flag = self.overflow_flag(b, BinOp::Sub, (zero, v), raw, ty);
        self.report_failed_check(b, check, flag, &[v]);
        Ok(raw)
    }

    /// Whether the `a op b` of type `ty`, whose 64-bit value is `raw`,
    /// overflows `ty`. Under 8 bytes the operands are extended in the
    /// register, so `raw` is exact and overflows where narrowing changes it.
    pub(super) fn overflow_flag(
        &mut self,
        b: &mut SsaBuilder,
        op: BinOp,
        (va, vb): (ValueId, ValueId),
        raw: ValueId,
        ty: i64,
    ) -> ValueId {
        if type_size_bytes(ty, self.target) < 8 {
            let narrowed = self.extend_atomic_result(b, raw, ty);
            b.binop(BinOp::Ne, raw, narrowed)
        } else if crate::badc_codegen::types::is_unsigned_ty(ty) {
            unsigned_overflow64(b, op, va, vb, raw)
        } else {
            signed_overflow64(b, op, va, vb, raw)
        }
    }

    /// Where `flag` is set, call `check`'s handler with its site data and
    /// `values`, or trap; the failing path is the unlikely one.
    /// Hold `value` to what `check` tests it against, reporting it where it
    /// fails.
    pub(super) fn check_value(
        &mut self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::ValueCheck,
        value: ValueId,
    ) {
        use crate::c5::ast::ValueTest;
        let flag = match check.test {
            // A negative index, read unsigned, lies past every bound.
            ValueTest::Index { len, one_past } => {
                let limit = b.imm((len + u64::from(one_past)) as i64);
                b.binop(BinOp::Uge, value, limit)
            }
            ValueTest::Bool => {
                let one = b.imm(1);
                b.binop(BinOp::Ugt, value, one)
            }
            ValueTest::FloatRange {
                lo,
                hi,
                lo_inclusive,
                single,
                wide,
            } => {
                let above_op = if lo_inclusive {
                    BinOp::FgeQuiet
                } else {
                    BinOp::FgtQuiet
                };
                let (above, below) = if wide {
                    use crate::badc_codegen::softfloat::F128;
                    let lo = self.ld_const(b, F128::from_f64(f64::from_bits(lo)));
                    let hi = self.ld_const(b, F128::from_f64(f64::from_bits(hi)));
                    let above = self.ld_binop(b, above_op, value, lo);
                    (above, self.ld_binop(b, BinOp::FltQuiet, value, hi))
                } else {
                    let v = if single {
                        b.fp_widen_to_f64(value)
                    } else {
                        value
                    };
                    let (lo, hi) = (b.imm(lo as i64), b.imm(hi as i64));
                    let above = b.binop(above_op, v, lo);
                    (above, b.binop(BinOp::FltQuiet, v, hi))
                };
                let fits = b.binop(BinOp::And, above, below);
                let zero = b.imm(0);
                let flag = b.binop(BinOp::Eq, fits, zero);
                // The handler takes a scalar's bits as an integer, a wider
                // value's address as it is.
                self.report_failed_check_with(b, check.check, flag, |b| {
                    alloc::vec![match b.is_fp(value) {
                        true => b.fp_cast(crate::badc_codegen::ir::FpCastKind::FpBits, value),
                        false => value,
                    }]
                });
                return;
            }
            ValueTest::Pointer { short: true, .. } => b.imm(1),
            ValueTest::Pointer {
                null, align_mask, ..
            } => {
                let zero = b.imm(0);
                let misaligned = if align_mask != 0 {
                    let low = b.binop_imm(BinOp::And, value, align_mask as i64);
                    Some(b.binop(BinOp::Ne, low, zero))
                } else {
                    None
                };
                let is_null = null.then(|| b.binop(BinOp::Eq, value, zero));
                match (is_null, misaligned) {
                    (Some(n), Some(m)) => b.binop(BinOp::Or, n, m),
                    (Some(f), None) | (None, Some(f)) => f,
                    (None, None) => zero,
                }
            }
            ValueTest::Positive { signed } => {
                let zero = b.imm(0);
                b.binop(if signed { BinOp::Le } else { BinOp::Eq }, value, zero)
            }
            ValueTest::NonZero { site } => {
                let zero = b.imm(0);
                let flag = b.binop(BinOp::Eq, value, zero);
                let at: alloc::vec::Vec<ValueId> =
                    site.map(|s| b.imm_data(s)).into_iter().collect();
                self.report_failed_check(b, check.check, flag, &at);
                return;
            }
            ValueTest::FunctionType { hash } => {
                use crate::badc_codegen::op::{FUNCTION_PREFIX_SIGNATURE, Intrinsic};
                let (read, join) = (b.new_block(), b.new_block());
                b.branch_zero(value, join, read);
                b.switch_to(read);
                let prefix = b.intrinsic(Intrinsic::FunctionPrefix as i64, alloc::vec![value]);
                // The low bit of the signature signals an extra word. Its
                // bounds can be checked only when both types are complete.
                let base = b.binop_imm(BinOp::And, prefix, !1);
                let signature = b.binop_imm(BinOp::And, base, i64::from(u32::MAX));
                let prefixed =
                    b.binop_imm(BinOp::Eq, signature, i64::from(FUNCTION_PREFIX_SIGNATURE));
                let differs = b.binop_imm(BinOp::Ne, base, hash.prefix() & !1);
                let flag = b.binop(BinOp::And, prefixed, differs);
                self.report_failed_check(b, check.check, flag, &[value]);
                if let Some(bounds) = hash.bounds {
                    // Read past the standard prefix only after an exact
                    // match of both the extended signature and base class.
                    let extra = b.new_block();
                    let matched = b.binop_imm(BinOp::Eq, prefix, hash.prefix());
                    b.branch_zero(matched, join, extra);
                    b.switch_to(extra);
                    let got = b.intrinsic(Intrinsic::FunctionBounds as i64, alloc::vec![value]);
                    let differs = b.binop_imm(BinOp::Ne, got, i64::from(bounds));
                    self.report_failed_check(b, check.check, differs, &[value]);
                }
                b.jmp(join);
                b.switch_to(join);
                return;
            }
            // The value as its own type reads it against the value the
            // narrower type keeps; the handler takes both.
            ValueTest::Truncation { from, to } => {
                let had = extend_from(b, value, from);
                let kept = extend_from(b, value, to);
                let flag = b.binop(BinOp::Ne, had, kept);
                self.report_failed_check(b, check.check, flag, &[had, kept]);
                return;
            }
        };
        self.report_failed_check(b, check.check, flag, &[value]);
    }

    /// Branch to `check`'s report with `values` where `flag` is non-zero,
    /// and go on.
    pub(super) fn report_failed_check(
        &self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        flag: ValueId,
        values: &[ValueId],
    ) {
        self.report_failed_check_with(b, check, flag, |_| values.to_vec());
    }

    /// [`Self::report_failed_check`] with the values `values` builds on the
    /// failing path.
    pub(super) fn report_failed_check_with(
        &self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        flag: ValueId,
        values: impl FnOnce(&mut SsaBuilder) -> alloc::vec::Vec<ValueId>,
    ) {
        // A check its constant operands pass at translation time (C17 6.6)
        // has no failing path to emit.
        if b.peek_const(flag, FLAG_FOLD_DEPTH) == Some(0) {
            return;
        }
        let (failed, join) = (b.new_block(), b.new_block());
        b.expect(Some(false));
        b.branch_zero(flag, join, failed);
        b.expect(None);
        b.switch_to(failed);
        let values = values(b);
        if self.fail_check(b, check, &values) {
            b.jmp(join);
        }
        b.switch_to(join);
    }

    /// Call `check`'s handler with its site data and `values`, or trap;
    /// whether the handler returns, the block then left open.
    pub(super) fn fail_check(
        &self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        values: &[ValueId],
    ) -> bool {
        let Some(sym) = check.handler else {
            b.unreachable();
            return false;
        };
        let site = b.imm_data(check.data);
        let mut args = alloc::vec![site];
        args.extend_from_slice(values);
        let n = args.len();
        let conv = crate::badc_codegen::target::CallConv::Target;
        let mask = crate::badc_codegen::ir::FpMask::EMPTY;
        // The handler's import placeholder, as a library call's.
        match crate::c5::irgen::live_fun_val(self.symbols, sym, 0) {
            0 => b.call_extern(sym, args, n, false, mask, conv),
            pc => b.call(pc as usize, args, n, false, mask, conv),
        };
        let returns = !(self.symbols.get(sym as usize)).is_some_and(|s| s.is_noreturn);
        if !returns {
            b.unreachable();
        }
        returns
    }

    /// 128-bit multiply, returning the product mod 2^128 and whether the
    /// exact product needs more than 128 bits. The exact product is
    /// `a0*c0 + (a1*c0 + a0*c1) << 64 + a1*c1 << 128`, so it exceeds 128
    /// bits iff both high halves are non-zero, a cross product exceeds 64
    /// bits, or its sum with the low product's high half carries out.
    fn int128_mul_ovf_u(b: &mut SsaBuilder, a: Halves, c: Halves) -> (Halves, ValueId) {
        let lo = b.binop(BinOp::Mul, a.0, c.0);
        let base = Self::int128_mulhi_u(b, a.0, c.0);
        let cross0 = b.binop(BinOp::Mul, a.0, c.1);
        let cross1 = b.binop(BinOp::Mul, a.1, c.0);
        let mid = b.binop(BinOp::Add, base, cross0);
        let carry0 = b.binop(BinOp::Ult, mid, base);
        let hi = b.binop(BinOp::Add, mid, cross1);
        let carry1 = b.binop(BinOp::Ult, hi, mid);
        let zero = b.imm(0);
        let a_hi_nz = b.binop(BinOp::Ne, a.1, zero);
        let c_hi_nz = b.binop(BinOp::Ne, c.1, zero);
        let both_hi = b.binop(BinOp::And, a_hi_nz, c_hi_nz);
        let cross0_hi = Self::int128_mulhi_u(b, a.0, c.1);
        let cross1_hi = Self::int128_mulhi_u(b, a.1, c.0);
        let cross0_wide = b.binop(BinOp::Ne, cross0_hi, zero);
        let cross1_wide = b.binop(BinOp::Ne, cross1_hi, zero);
        let ovf = b.binop(BinOp::Or, both_hi, cross0_wide);
        let ovf = b.binop(BinOp::Or, ovf, cross1_wide);
        let ovf = b.binop(BinOp::Or, ovf, carry0);
        let ovf = b.binop(BinOp::Or, ovf, carry1);
        ((lo, hi), ovf)
    }

    /// The 64-bit word above bit 127 of an operand's exact value: the
    /// high half's sign extension for a signed type, zero otherwise. It
    /// makes the 128-bit halves an exact 192-bit two's-complement value,
    /// so operands of different signedness combine without a conversion.
    fn int128_ext_word(b: &mut SsaBuilder, hi: ValueId, signed: bool) -> ValueId {
        if signed {
            b.binop_imm(BinOp::Shr, hi, 63)
        } else {
            b.imm(0)
        }
    }

    /// Whether an operand of `__builtin_*_overflow` can hold a negative
    /// value, i.e. its type is a signed integer.
    fn checked_operand_is_signed(&self, id: ExprId) -> bool {
        let ty = expr_ty(self.ast.expr(id)).unwrap_or(Ty::Int as i64);
        !is_unsigned_ty(ty) && !is_pointer_ty(ty)
    }

    /// 128-bit `__builtin_{add,sub,mul}_overflow`. The builtin evaluates
    /// in infinite precision and reports whether the result is
    /// representable in the destination type. The operation runs mod
    /// 2^128 with the discarded magnitude tracked exactly: as the
    /// extension word above bit 127 for add and sub, and in
    /// sign-and-magnitude form for multiply, whose exact product needs
    /// 256 bits. A destination narrower than 128 bits stores the
    /// truncation and reports a result that does not survive the round
    /// trip through it.
    fn walk_checked_arith_128(
        &mut self,
        b: &mut SsaBuilder,
        op: i64,
        a_expr: ExprId,
        b_expr: ExprId,
        dst_expr: ExprId,
        elem_ty: i64,
    ) -> Result<ValueId, WalkError> {
        let dst128 = self.is_int128_value_ty(elem_ty);
        let w = type_size_bytes(elem_ty, self.target);
        if !dst128 && !matches!(w, 1 | 2 | 4 | 8) {
            return Err(WalkError::UnsupportedExpr {
                id: dst_expr,
                kind: "__builtin_*_overflow requires a 1/2/4/8-byte scalar type",
            });
        }
        // The 128-bit result store runs through generic-space half
        // stores, which carry no segment.
        if segment_of_object_ty(elem_ty).is_some() {
            return Err(WalkError::UnsupportedExpr {
                id: dst_expr,
                kind: "128-bit access in a named address space",
            });
        }
        let unsigned = is_unsigned_ty(elem_ty);
        let a_signed = self.checked_operand_is_signed(a_expr);
        let c_signed = self.checked_operand_is_signed(b_expr);
        let a = self.int128_operand(b, a_expr)?;
        let c = self.int128_operand(b, b_expr)?;
        let addr = self.walk_expr_rvalue(b, dst_expr)?;
        let op = match op {
            0 => BinOp::Add,
            1 => BinOp::Sub,
            _ => BinOp::Mul,
        };
        let (sum, ovf) = Self::checked_arith_128(b, op, (a, a_signed), (c, c_signed), unsigned);
        if dst128 {
            Self::int128_store_at(b, addr, sum, false, self.pointee_align(dst_expr, 8));
            return Ok(ovf);
        }
        let wrapped = self.extend_atomic_result(b, sum.0, elem_ty);
        let align = self.pointee_align(dst_expr, w as u32);
        let kind = store_kind_for(elem_ty, self.target);
        b.store_at(addr, wrapped, kind, false, align);
        let hi = if unsigned || is_pointer_ty(elem_ty) {
            b.imm(0)
        } else {
            b.binop_imm(BinOp::Shr, wrapped, 63)
        };
        let lo_eq = b.binop(BinOp::Eq, wrapped, sum.0);
        let hi_eq = b.binop(BinOp::Eq, hi, sum.1);
        let fits = b.binop(BinOp::And, lo_eq, hi_eq);
        let lost = b.binop_imm(BinOp::Xor, fits, 1);
        Ok(b.binop(BinOp::Or, ovf, lost))
    }

    /// The wrapped result and the overflow flag, shared by the mixed-type
    /// overflow builtins and C arithmetic under the integer sanitizers.
    pub(super) fn checked_arith_128(
        b: &mut SsaBuilder,
        op: BinOp,
        (a, a_signed): (Halves, bool),
        (c, c_signed): (Halves, bool),
        unsigned: bool,
    ) -> (Halves, ValueId) {
        let ea = Self::int128_ext_word(b, a.1, a_signed);
        let ec = Self::int128_ext_word(b, c.1, c_signed);
        match op {
            // The exact sum is `s + ext * 2^128` with `ext` the operand
            // extension words plus the carry out of bit 127; subtraction
            // takes the borrow out. The result is representable iff that
            // word is what the destination type would sign-extend to.
            BinOp::Add | BinOp::Sub => {
                let (s, adj) = if op == BinOp::Add {
                    let s = Self::int128_add(b, a, c);
                    let carry = Self::int128_cmp(b, BinOp::Ult, s, a);
                    let e = b.binop(BinOp::Add, ea, ec);
                    (s, b.binop(BinOp::Add, e, carry))
                } else {
                    let s = Self::int128_sub(b, a, c);
                    let borrow = Self::int128_cmp(b, BinOp::Ult, a, c);
                    let e = b.binop(BinOp::Sub, ea, ec);
                    (s, b.binop(BinOp::Sub, e, borrow))
                };
                let f = if unsigned {
                    b.binop_imm(BinOp::Ne, adj, 0)
                } else {
                    let want = b.binop_imm(BinOp::Shr, s.1, 63);
                    b.binop(BinOp::Ne, adj, want)
                };
                (s, f)
            }
            // Multiply by magnitude: the exact product is the unsigned
            // product of the magnitudes with the operand signs combined.
            // It is representable unsigned iff it is non-negative and
            // under 2^128, and signed iff its magnitude is under 2^127,
            // or exactly 2^127 with a negative result.
            _ => {
                let ua = Self::int128_xor_sub(b, a, ea);
                let uc = Self::int128_xor_sub(b, c, ec);
                let (mag, wide) = Self::int128_mul_ovf_u(b, ua, uc);
                let sign = b.binop(BinOp::Xor, ea, ec);
                let s = Self::int128_xor_sub(b, mag, sign);
                let zero = b.imm(0);
                let f = if unsigned {
                    let neg = b.binop_imm(BinOp::And, sign, 1);
                    let nz = Self::int128_cmp(b, BinOp::Ne, mag, (zero, zero));
                    b.binop(BinOp::And, neg, nz)
                } else {
                    let limit = (zero, b.imm(i64::MIN));
                    let over = Self::int128_cmp(b, BinOp::Ugt, mag, limit);
                    let at = Self::int128_cmp(b, BinOp::Eq, mag, limit);
                    let pos = b.binop_imm(BinOp::Add, sign, 1);
                    let at_pos = b.binop(BinOp::And, at, pos);
                    b.binop(BinOp::Or, over, at_pos)
                };
                (s, b.binop(BinOp::Or, wide, f))
            }
        }
    }

    /// A compiler builtin call in value position.
    pub(super) fn walk_intrinsic(
        &mut self,
        b: &mut SsaBuilder,
        kind: i64,
        args: &'a [ExprId],
    ) -> Result<ValueId, WalkError> {
        if kind == Intrinsic::Fabs as i64 && self.expr_is_wide_ld(args[0]) {
            let v = self.walk_expr_rvalue(b, args[0])?;
            return Ok(self.ld_sign(b, v, true));
        }
        // Deferred `__builtin_constant_p`: under `-O` lower the
        // side-effect-free operand for the SSA folds; otherwise
        // the answer is 0 and the operand stays unevaluated.
        if kind == Intrinsic::ConstantP as i64 {
            if !self.optimize {
                return Ok(b.imm(0));
            }
            // A load lowers to its address and width, without the read.
            if let Expr::Unary {
                op: UnOp::Deref,
                ty,
                ..
            }
            | Expr::Index { ty, .. } = *self.ast.expr(args[0])
            {
                let width = match load_kind_for(ty, self.target) {
                    LoadKind::I8 | LoadKind::U8 => 1,
                    LoadKind::I16 | LoadKind::U16 => 2,
                    LoadKind::I32 | LoadKind::U32 | LoadKind::F32 => 4,
                    LoadKind::I64 | LoadKind::F64 => 8,
                    _ => return Ok(b.imm(0)),
                };
                let addr = self.walk_expr_lvalue(b, args[0])?;
                let w = b.imm(width);
                return Ok(b.intrinsic(kind, alloc::vec![addr, w]));
            }
            let v = self.walk_expr_rvalue(b, args[0])?;
            return Ok(b.intrinsic(kind, alloc::vec![v]));
        }
        // Deferred `__builtin_object_size`, alike: the type is a literal.
        if kind == Intrinsic::ObjectSize as i64 {
            let ty = match self.ast.expr(args[1]) {
                crate::c5::ast::Expr::IntLit { val, .. } => *val,
                _ => 0,
            };
            if !self.optimize {
                return Ok(b.imm(crate::badc_codegen::ir::object_size_fallback(
                    ty,
                    self.target,
                )));
            }
            let v = self.walk_expr_rvalue(b, args[0])?;
            let t = b.imm(ty);
            return Ok(b.intrinsic(kind, alloc::vec![v, t]));
        }
        // The value of a copy or a fill is its destination (C17 7.24.2.1p3).
        if [Intrinsic::WasmMemoryCopy, Intrinsic::WasmMemoryFill]
            .map(|k| k as i64)
            .contains(&kind)
        {
            let args = args.iter().map(|&a| self.walk_expr_rvalue(b, a));
            let args = args.collect::<Result<alloc::vec::Vec<_>, _>>()?;
            let to = args[0];
            b.intrinsic(kind, args);
            return Ok(to);
        }
        if kind == Intrinsic::BuiltinArg as i64 {
            let v = self.walk_expr_rvalue(b, args[0])?;
            return Ok(match self.optimize {
                true => b.builtin_arg(v),
                false => v,
            });
        }
        if kind == Intrinsic::SubobjectBound as i64 {
            let v = self.walk_expr_rvalue(b, args[0])?;
            let bytes = match self.ast.expr(args[1]) {
                crate::c5::ast::Expr::IntLit { val, .. } if self.optimize => *val,
                _ => return Ok(v),
            };
            let n = b.imm(bytes);
            return Ok(b.intrinsic(kind, alloc::vec![v, n]));
        }
        // The va_* intrinsics receive the address of the va_list
        // storage. Where `ap` is a va_list reached through a pointer,
        // the System V spelling of `__va_list_self(ap)` is a bare deref
        // whose rvalue would load the list's first eightbyte, so the
        // deref's lvalue -- the pointer itself -- is what is wanted.
        use crate::badc_codegen::op::Intrinsic as VaI;
        let va_addr_operand = |i: usize| match VaI::from_i64(kind) {
            Some(VaI::VaStart) | Some(VaI::VaArg) | Some(VaI::VaEnd) => i == 0,
            Some(VaI::VaCopy) => i == 0 || i == 1,
            _ => false,
        };
        let mut arg_vals: alloc::vec::Vec<ValueId> = alloc::vec::Vec::with_capacity(args.len());
        for (i, &a) in args.iter().enumerate() {
            let v = if va_addr_operand(i)
                && matches!(
                    self.ast.expr(a),
                    Expr::Unary {
                        op: UnOp::Deref,
                        ..
                    }
                ) {
                self.walk_expr_lvalue(b, a)?
            } else {
                self.walk_expr_rvalue(b, a)?
            };
            arg_vals.push(v);
        }
        // `va_copy` of a list of the other convention than the function's
        // comes with the size of the list.
        if let (Some(VaI::VaCopy), &[dst, src, _]) = (VaI::from_i64(kind), &arg_vals[..])
            && let Expr::IntLit { val: size, .. } = *self.ast.expr(args[2])
        {
            return Ok(b.mcpy(dst, src, size, 8));
        }
        // fma / fmaf (C99 7.12.13.1) lower to the fused node so
        // the three operands round once. The parser has already
        // coerced the arguments to the matching FP width.
        let fma_kind = Intrinsic::Fma as i64;
        let fmaf_kind = Intrinsic::Fmaf as i64;
        if kind == fma_kind || kind == fmaf_kind {
            let v = b.fma(arg_vals[0], arg_vals[1], arg_vals[2], false, false);
            if kind == fmaf_kind {
                return Ok(b.mark_f32(v));
            }
            return Ok(v);
        }
        // The clz / ctz builtins are undefined at zero; `Inst::BitCount`
        // gives the bit width there.
        if let Some(i) = Intrinsic::from_i64(kind)
            && i.is_int_bit_unary()
        {
            use crate::badc_codegen::op::Intrinsic as I;
            let x = arg_vals[0];
            let width = if i.is_bit_unary_64() { 8 } else { 4 };
            return Ok(match i {
                I::Clz | I::Clzll => b.bit_count(BitCountOp::Clz, x, width),
                I::Ctz | I::Ctzll => b.bit_count(BitCountOp::Ctz, x, width),
                I::Clrsb | I::Clrsbll => b.bit_count(BitCountOp::Clrsb, x, width),
                I::Ffs | I::Ffsll => lower_ffs(b, x, width),
                I::Parity | I::Parityll => {
                    let pc = b.bit_count(BitCountOp::Popcount, x, width);
                    b.binop_imm(BinOp::And, pc, 1)
                }
                _ => b.bit_count(BitCountOp::Popcount, x, width),
            });
        }
        // Byte reversal is a single instruction on every
        // supported target, so it lowers to a dedicated inst.
        if let Some(i) = Intrinsic::from_i64(kind)
            && i.is_bswap()
        {
            use crate::badc_codegen::op::Intrinsic as I;
            let width = match i {
                I::Bswap16 => 2,
                I::Bswap64 => 8,
                _ => 4,
            };
            return Ok(b.bswap(arg_vals[0], width));
        }
        // The unary FP math intrinsics produce an FP value; tag the
        // single-precision forms so the codegen picks the f32
        // instruction and width.
        let single = Intrinsic::from_i64(kind).is_some_and(|i| i.is_single_precision());
        let v = b.intrinsic(kind, arg_vals);
        if single {
            return Ok(b.mark_f32(v));
        }
        Ok(v)
    }

    /// GNU C extended inline asm in value position.
    /// Whether the object at the address `e`, from which a register is filled or to which it
    /// is written in one access, is not aligned for that.
    pub(super) fn needs_aligned_copy(&self, e: ExprId, op: &AsmOperand) -> bool {
        let in_register = !matches!(
            op.constraint,
            AsmConstraint::Mem | AsmConstraint::MemBase | AsmConstraint::Bound(_)
        );
        let is_address = !op.value && (op.is_output || self.is_aggregate(e));
        in_register && is_address && self.pointee_align(e, u32::from(op.width)) != 0
    }

    pub(super) fn walk_inline_asm(
        &mut self,
        b: &mut SsaBuilder,
        idx: u32,
    ) -> Result<ValueId, WalkError> {
        // Each operand is an output destination address, the parser
        // having applied `&`, or an input value.
        let asm = self.ast.asm_blocks[idx as usize].clone();
        let mut args: alloc::vec::Vec<ValueId> =
            alloc::vec::Vec::with_capacity(asm.operand_exprs.len());
        let mut held = alloc::vec::Vec::new();
        for (&e, op) in asm.operand_exprs.iter().zip(&asm.block.operands) {
            // A bound operand is its register; reading it keeps the frame record.
            let arg = match op.constraint {
                AsmConstraint::Bound(_) if self.naked => NO_VALUE,
                _ => self.walk_expr_rvalue(b, e)?,
            };
            if !self.needs_aligned_copy(e, op) {
                args.push(arg);
                continue;
            }
            let (size, align) = (i64::from(op.width), self.address_align(e));
            let slot = b.alloc_synthetic_struct(size, size.clamp(8, 16));
            let own = b.local_addr(slot);
            if !op.is_output || op.is_rw {
                b.mcpy(own, arg, size, align);
            }
            if op.is_output {
                held.push((arg, own, size, align));
            }
            args.push(own);
        }
        let v = b.inline_asm(alloc::boxed::Box::new(asm.block), args);
        for (object, own, size, align) in held {
            b.mcpy(object, own, size, align);
        }
        Ok(v)
    }
}

/// POSIX `ffs`: one plus the index of the least-significant set bit, 0
/// for 0. ctz is the bit width `w` only for 0, the one count with bit
/// `log2(w)` set, so `(ctz >> log2(w)) - 1` clears `ctz + 1` there alone.
fn lower_ffs(b: &mut SsaBuilder, x: ValueId, width: u8) -> ValueId {
    let ctz = b.bit_count(BitCountOp::Ctz, x, width);
    let cp1 = b.binop_imm(BinOp::Add, ctz, 1);
    let at_zero = b.binop_imm(BinOp::Shru, ctz, if width == 8 { 6 } else { 5 });
    let keep = b.binop_imm(BinOp::Sub, at_zero, 1);
    b.binop(BinOp::And, cp1, keep)
}

/// Whether the unsigned 64-bit `a op b` (`+`, `-` or `*`) overflows, given its
/// wrapped value: an add carries out where the sum is below an addend, a
/// subtract borrows where the minuend is the smaller, and a multiply
/// overflows where `a != 0 && product / a != b`, the divisor forced non-zero
/// so the unused `a == 0` lane does not divide by zero.
fn unsigned_overflow64(
    b: &mut SsaBuilder,
    op: BinOp,
    va: ValueId,
    vb: ValueId,
    wrapped: ValueId,
) -> ValueId {
    match op {
        BinOp::Add => b.binop(BinOp::Ult, wrapped, va),
        BinOp::Sub => b.binop(BinOp::Ult, va, vb),
        _ => {
            let zero = b.imm(0);
            let iszero = b.binop(BinOp::Eq, va, zero);
            let safe = b.binop(BinOp::Or, va, iszero);
            let q = b.binop(BinOp::Divu, wrapped, safe);
            let a_nz = b.binop(BinOp::Ne, va, zero);
            let mism = b.binop(BinOp::Ne, q, vb);
            b.binop(BinOp::And, a_nz, mism)
        }
    }
}

/// Whether the signed 64-bit `a op b` (`+`, `-` or `*`) overflows, given its
/// wrapped value. An add overflows where both addends share a sign the sum
/// does not, a subtract where the operands differ in sign and the result's
/// differs from the minuend's. A multiply divides the product by `a`, the
/// divisor forced to 1 for `a == 0` and `a == -1` so `INT_MIN / -1` cannot
/// trap; the `a == -1` overflow is `product == INT_MIN`.
fn signed_overflow64(
    b: &mut SsaBuilder,
    op: BinOp,
    va: ValueId,
    vb: ValueId,
    wrapped: ValueId,
) -> ValueId {
    match op {
        BinOp::Add => {
            let ax = b.binop(BinOp::Xor, va, wrapped);
            let bx = b.binop(BinOp::Xor, vb, wrapped);
            let m = b.binop(BinOp::And, ax, bx);
            let zero = b.imm(0);
            b.binop(BinOp::Lt, m, zero)
        }
        BinOp::Sub => {
            let ab = b.binop(BinOp::Xor, va, vb);
            let aw = b.binop(BinOp::Xor, va, wrapped);
            let m = b.binop(BinOp::And, ab, aw);
            let zero = b.imm(0);
            b.binop(BinOp::Lt, m, zero)
        }
        _ => {
            let zero = b.imm(0);
            let neg1 = b.imm(-1);
            let one = b.imm(1);
            let iszero = b.binop(BinOp::Eq, va, zero);
            let isneg1 = b.binop(BinOp::Eq, va, neg1);
            let special = b.binop(BinOp::Or, iszero, isneg1);
            let not_special = b.binop(BinOp::Xor, special, one);
            let scaled = b.binop(BinOp::Mul, va, not_special);
            let safe = b.binop(BinOp::Add, scaled, special);
            let q = b.binop(BinOp::Div, wrapped, safe);
            let mism = b.binop(BinOp::Ne, q, vb);
            let normal = b.binop(BinOp::And, not_special, mism);
            let intmin = b.imm(i64::MIN);
            let is_intmin = b.binop(BinOp::Eq, wrapped, intmin);
            let neg1_ovf = b.binop(BinOp::And, isneg1, is_intmin);
            b.binop(BinOp::Or, normal, neg1_ovf)
        }
    }
}

/// `value`'s low `bits` bits, sign-extended when `signed`, as a 64-bit value.
fn extend_from(b: &mut SsaBuilder, value: ValueId, (bits, signed): (u8, bool)) -> ValueId {
    if bits >= 64 {
        return value;
    }
    let shift = b.imm(i64::from(64 - bits));
    let high = b.binop(BinOp::Shl, value, shift);
    b.binop(if signed { BinOp::Shr } else { BinOp::Shru }, high, shift)
}

/// A pointer step's byte offset, evaluated.
pub(super) struct PointerOffset {
    pub(super) value: ValueId,
    pub(super) signed: bool,
    /// The flag of the index's scaling to the offset overflowing.
    pub(super) overflow: Option<ValueId>,
}
