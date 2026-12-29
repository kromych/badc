//! Binary, assignment and compound-assignment expressions
//! (C99 6.5.5 - 6.5.16).

use super::super::access::{seg_copy_bytes, store_kind_for, store_place};
use super::super::atomic::{RmwOpen, RmwPlace};
use super::super::types::is_floating_scalar;
use super::super::*;
use super::postfix::MemberRef;
use crate::badc_codegen::ir::is_fp_arith_op;
use crate::badc_codegen::ir::{imm_safe_binop, is_comparison_op, is_fp_comparison_op};
use crate::c5::ast::expr_ty;
impl<'a> Walker<'a> {
    /// Lower `&&` / `||` (C99 6.5.13 / 6.5.14): evaluate lhs, skip rhs
    /// when it decides the result, and merge through a synthetic local
    /// slot standing in for the phi. `normalize` reduces the stored
    /// value to 0/1, which value position requires and a branch
    /// condition does not.
    pub(super) fn walk_short_circuit(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        normalize: bool,
    ) -> Result<ValueId, WalkError> {
        let (op, lhs, rhs) = match self.ast.expr(id) {
            Expr::ShortCircuit { op, lhs, rhs, .. } => (*op, *lhs, *rhs),
            _ => unreachable!("walk_short_circuit on non-ShortCircuit"),
        };
        let slot = b.alloc_synthetic_local();
        let kind_l = LoadKind::I64;
        let kind_s = StoreKind::I64;
        let lhs_val = self.walk_expr_rvalue(b, lhs)?;
        let lhs_t = self.cond_truthy(b, lhs_val, lhs);
        let short_val = if normalize {
            match op {
                ShortCircuitOp::Lor => b.imm(1),
                ShortCircuitOp::Lan => b.imm(0),
            }
        } else {
            lhs_t
        };
        b.store_local(slot, short_val, kind_s);
        let rhs_blk = b.new_block();
        let after_blk = b.new_block();
        b.expect(self.expected_truth(lhs));
        match op {
            // `a && b`: skip rhs when lhs == 0.
            ShortCircuitOp::Lan => b.branch_zero(lhs_t, after_blk, rhs_blk),
            // `a || b`: skip rhs when lhs != 0.
            ShortCircuitOp::Lor => b.branch_nonzero(lhs_t, after_blk, rhs_blk),
        }
        b.switch_to(rhs_blk);
        let rhs_val = self.walk_expr_rvalue(b, rhs)?;
        let rhs_t = self.cond_truthy(b, rhs_val, rhs);
        let stored = if normalize {
            b.binop_imm(BinOp::Ne, rhs_t, 0)
        } else {
            rhs_t
        };
        b.store_local(slot, stored, kind_s);
        b.jmp(after_blk);
        b.switch_to(after_blk);
        Ok(b.load_local(slot, kind_l))
    }

    /// Operand width in bits for the constant-divisor lowering of `op`:
    /// the widest of the common type and the two operand types. `None`
    /// for a non-divide op or a type wider than a register, which keep
    /// the divide.
    pub(in super::super) fn divmod_operand_width(
        &self,
        op: BinOp,
        ty: i64,
        lhs: ExprId,
        rhs: ExprId,
    ) -> Option<u32> {
        super::super::types::divmod_operand_width(self.ast, self.target, op, ty, (lhs, rhs))
    }

    /// Re-derive `op` from the operand types when either is
    /// floating-point: the parser's op tag can name the integer
    /// comparison for an operand that lowers to an FP register, which
    /// the integer paths cannot compare. A comparison operand counts as
    /// integer -- its result is `int` (C99 6.5.8) whatever type its node
    /// carries.
    fn fp_comparison_for_operands(&self, op: BinOp, lhs: ExprId, rhs: ExprId) -> BinOp {
        let operand_is_fp = |id: ExprId| -> bool {
            let e = self.ast.expr(id);
            if let Expr::Binary { op, .. } = e
                && is_comparison_op(*op)
            {
                return false;
            }
            expr_ty(e).is_some_and(is_floating_scalar)
        };
        if !operand_is_fp(lhs) && !operand_is_fp(rhs) {
            return op;
        }
        match op {
            BinOp::Eq => BinOp::Feq,
            BinOp::Ne => BinOp::Fne,
            BinOp::Lt => BinOp::Flt,
            BinOp::Gt => BinOp::Fgt,
            BinOp::Le => BinOp::Fle,
            BinOp::Ge => BinOp::Fge,
            other => other,
        }
    }

    pub(in super::super) fn operand_mask(
        &self,
        op: BinOp,
        ty: i64,
        lhs: ExprId,
        rhs: ExprId,
    ) -> i64 {
        super::super::types::const_operand_mask(self.ast, self.target, op, ty, (lhs, rhs))
    }

    pub(super) fn fold_const_binop(
        &self,
        op: BinOp,
        ty: i64,
        lhs: (ExprId, i64),
        rhs: (ExprId, i64),
    ) -> Option<i64> {
        super::super::types::fold_const_int_binop(self.ast, self.target, op, ty, lhs, rhs)
    }

    /// Lower a floating-point binop over walked operands. C99 6.3.1.8
    /// keeps the op single precision only when both operands are f32;
    /// any f64 operand promotes the op and widens the other (6.3.1.5).
    /// The builder's f32 markers decide, not the operands' C types,
    /// which an intervening widening can leave behind.
    pub(in super::super) fn walk_fp_binop(
        &self,
        b: &mut SsaBuilder,
        op: BinOp,
        lv: ValueId,
        rv: ValueId,
    ) -> ValueId {
        if b.is_f32(lv) && b.is_f32(rv) {
            let res = b.binop(op, lv, rv);
            // A comparison produces an `int`, so only arithmetic is
            // tagged single precision.
            if is_fp_arith_op(op) {
                return b.mark_f32(res);
            }
            return res;
        }
        let lv = b.fp_widen_to_f64(lv);
        let rv = b.fp_widen_to_f64(rv);
        b.binop(op, lv, rv)
    }

    /// `lv op rhs` in the floating type `op_ty`, `lv` already converted
    /// to it: the right operand of a compound assignment.
    pub(in super::super) fn walk_fp_operation(
        &mut self,
        b: &mut SsaBuilder,
        op: BinOp,
        lv: ValueId,
        rhs: ExprId,
        op_ty: i64,
    ) -> Result<ValueId, WalkError> {
        let rv = self.walk_copy_operand(b, rhs)?;
        let rhs_ty = expr_ty(self.ast.expr(rhs)).unwrap_or(op_ty);
        let rv = match self.wide_ld(op_ty) && self.is_int128_value_ty(rhs_ty) {
            true => self.ld_from_int128(b, rv, rhs_ty),
            false => self.convert_scalar_value(b, rv, rhs_ty, op_ty),
        };
        if self.wide_ld(op_ty) {
            return Ok(self.ld_binop(b, op, lv, rv));
        }
        Ok(self.walk_fp_binop(b, op, lv, rv))
    }

    /// Route a binop through the per-arch `BinopI` form when a walked
    /// operand turned out to be an immediate, so the literal never
    /// spills to a register. An lhs immediate needs the operands
    /// swapped, which holds for a commutative operator and for an
    /// ordered comparison once the direction is flipped (`K < x` becomes
    /// `x > K`).
    fn binop_imm_form(b: &mut SsaBuilder, op: BinOp, lv: ValueId, rv: ValueId) -> Option<ValueId> {
        if let Some(rk) = b.peek_imm(rv) {
            return Some(b.binop_imm(op, lv, rk));
        }
        let swapped = match op {
            BinOp::Add
            | BinOp::Mul
            | BinOp::And
            | BinOp::Or
            | BinOp::Xor
            | BinOp::Eq
            | BinOp::Ne => op,
            BinOp::Lt => BinOp::Gt,
            BinOp::Gt => BinOp::Lt,
            BinOp::Le => BinOp::Ge,
            BinOp::Ge => BinOp::Le,
            BinOp::Ult => BinOp::Ugt,
            BinOp::Ugt => BinOp::Ult,
            BinOp::Ule => BinOp::Uge,
            BinOp::Uge => BinOp::Ule,
            _ => return None,
        };
        let lk = b.peek_imm(lv)?;
        Some(b.binop_imm(swapped, rv, lk))
    }

    /// C99 6.5.5 - 6.5.14: a binary operator over two operands.
    pub(super) fn walk_binary(
        &mut self,
        b: &mut SsaBuilder,
        op: BinOp,
        lhs: ExprId,
        rhs: ExprId,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        // A vector-typed node is element-wise (GNU C vector extension),
        // and a 128-bit operand makes the node 128-bit whatever type it
        // carries: a comparison's result is `int`, and the parser spells
        // the unary operators as a binop against a literal.
        if is_vector_ty(self.structs, ty) {
            return self.walk_vector_binop(b, op, lhs, rhs, ty);
        }
        if self.is_int128_binary(lhs, rhs) {
            return self.walk_int128_binary(b, op, lhs, rhs);
        }
        let op = self.fp_comparison_for_operands(op, lhs, rhs);
        if (is_fp_arith_op(op) || is_fp_comparison_op(op))
            && (self.expr_is_wide_ld(lhs) || self.expr_is_wide_ld(rhs))
        {
            return self.walk_ld_binary(b, op, lhs, rhs);
        }
        if is_fp_arith_op(op) || is_fp_comparison_op(op) {
            let lv = self.walk_expr_rvalue(b, lhs)?;
            let rv = self.walk_expr_rvalue(b, rhs)?;
            return Ok(self.walk_fp_binop(b, op, lv, rv));
        }
        // The signed narrowing a cast spells as `Shl K; Shr K` is one
        // `Inst::Extend`, which the builder would otherwise reach
        // only after materializing the shift, leaving it behind as a
        // dead instruction the later passes still walk.
        if let Some(v) = self.walk_sign_narrow_pair(b, op, lhs, rhs)? {
            return Ok(v);
        }
        // C99 6.6: a constant expression evaluates at translation time.
        // The parser leaves the synthesized pointer-arithmetic scaling
        // unfolded (`arr[K]` lowers to `arr + (K * sizeof(*arr))`).
        if imm_safe_binop(op)
            && let Expr::IntLit { val: lv_imm, .. } = *self.ast.expr(lhs)
            && let Expr::IntLit { val: rv_imm, .. } = *self.ast.expr(rhs)
            && let Some(v) = self.fold_const_binop(op, ty, (lhs, lv_imm), (rhs, rv_imm))
        {
            return Ok(b.imm(v));
        }
        let lv = self.walk_expr_rvalue(b, lhs)?;
        // The parser already pushes the narrowing (a mask, or a signed
        // `Renormalize` node) as further nodes, so repeating it here
        // would apply it twice.
        self.walk_int_binop(b, op, lv, lhs, rhs, ty)
    }

    /// `(x << K) >> K` with `K` one of 32 / 48 / 56 -- the signed
    /// narrowing the cast lowering emits -- read straight off the AST as
    /// `Inst::Extend` over `x`.
    fn walk_sign_narrow_pair(
        &mut self,
        b: &mut SsaBuilder,
        op: BinOp,
        lhs: ExprId,
        rhs: ExprId,
    ) -> Result<Option<ValueId>, WalkError> {
        if op != BinOp::Shr {
            return Ok(None);
        }
        let Expr::IntLit { val: k, .. } = *self.ast.expr(rhs) else {
            return Ok(None);
        };
        let Some(kind) = crate::badc_codegen::ssa::build::sign_narrow_kind(k) else {
            return Ok(None);
        };
        let Expr::Binary {
            op: BinOp::Shl,
            lhs: inner,
            rhs: inner_k,
            ..
        } = *self.ast.expr(lhs)
        else {
            return Ok(None);
        };
        if !matches!(*self.ast.expr(inner_k), Expr::IntLit { val, .. } if val == k) {
            return Ok(None);
        }
        let v = self.walk_expr_rvalue(b, inner)?;
        Ok(Some(b.extend(v, kind)))
    }

    /// The checked `lv op rv` of a compound assignment in `op_ty`, `rv`
    /// walked in `rhs_ty`: the failed check reported, then the operation
    /// as its unchecked form computes it.
    fn checked_compound_operation(
        &mut self,
        b: &mut SsaBuilder,
        check: crate::c5::ast::SanitizeCheck,
        op: BinOp,
        (lv, rv): (ValueId, ValueId),
        (rhs_ty, op_ty): (i64, i64),
    ) -> ValueId {
        let rv = self.convert_scalar_value(b, rv, rhs_ty, op_ty);
        if matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu) {
            let flag = self.divide_flag(b, check, (lv, rv), op_ty);
            self.report_failed_check(b, check, flag, &[lv, rv]);
            let narrow = super::super::types::type_size_bytes(op_ty, self.target) <= 4;
            let width = Some(if narrow { 32 } else { 64 });
            let unsigned = matches!(op, BinOp::Divu | BinOp::Modu);
            let mask = if unsigned && narrow { 0xffff_ffff } else { 0 };
            return Self::int_binop_values(b, op, lv, rv, width, mask);
        }
        let raw = b.binop(op, lv, rv);
        let flag = self.overflow_flag(b, op, (lv, rv), raw, op_ty);
        self.report_failed_check(b, check, flag, &[lv, rv]);
        raw
    }

    /// Integer `lv op rhs` over a walked left operand; `walk_binary` and
    /// `walk_compound_assign` both end here. `lhs` is read for its type
    /// and `ty` is the node's: the common type of a binary operator, the
    /// left operand's type of a compound assignment.
    fn walk_int_binop(
        &mut self,
        b: &mut SsaBuilder,
        op: BinOp,
        lv: ValueId,
        lhs: ExprId,
        rhs: ExprId,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        let width = self.divmod_operand_width(op, ty, lhs, rhs);
        let mask = self.operand_mask(op, ty, lhs, rhs);
        // An operand needing a mask takes the register path, since the
        // immediate fast paths skip the masking below.
        if imm_safe_binop(op)
            && mask == 0
            && let Expr::IntLit { val, .. } = self.ast.expr(rhs)
        {
            return Ok(b.binop_imm(op, lv, *val));
        }
        let rv = self.walk_expr_rvalue(b, rhs)?;
        Ok(Self::int_binop_values(b, op, lv, rv, width, mask))
    }

    /// Integer `lv op rv` over walked operands, under the divisor width
    /// and the operand mask [`Self::divmod_operand_width`] and
    /// [`Self::operand_mask`] give.
    pub(in super::super) fn int_binop_values(
        b: &mut SsaBuilder,
        op: BinOp,
        mut lv: ValueId,
        mut rv: ValueId,
        width: Option<u32>,
        mask: i64,
    ) -> ValueId {
        if imm_safe_binop(op)
            && mask == 0
            && let Some(v) = Self::binop_imm_form(b, op, lv, rv)
        {
            return v;
        }
        if mask != 0 {
            lv = b.binop_imm(BinOp::And, lv, mask);
            rv = b.binop_imm(BinOp::And, rv, mask);
        }
        // `imm_safe_binop` excludes Div / Mod: the per-arch `BinopI` emit
        // does not lower them.
        if let Some(w) = width
            && let Some(reduced) = b.divmod_const(op, lv, rv, w)
        {
            return reduced;
        }
        b.binop(op, lv, rv)
    }

    /// C99 6.5.16.1 assignment to a bitfield member.
    pub(super) fn walk_bitfield_assign(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        m: MemberRef,
        bitfield: BitfieldDesc,
        rhs: ExprId,
    ) -> Result<ValueId, WalkError> {
        let MemberRef { obj, field_off, ty } = m;
        let vol = is_volatile_ty(ty) || self.expr_is_volatile(obj);
        let bf = bitfield;
        let seg = self.bitfield_access_seg(id, ty, bf)?;
        let base = self.walk_expr_rvalue(b, obj)?;
        let addr = if field_off != 0 {
            b.binop_imm(BinOp::Add, base, field_off)
        } else {
            base
        };
        // The RHS is evaluated before the storage unit is loaded: a
        // chained assignment writing the same unit (`a.x = a.y = v`)
        // must be observed by this read-modify-write, not clobbered.
        let rhs_v = self.bitfield_store_value(b, bf, rhs)?;
        let align = self.member_align(obj, field_off, bf.unit_size as u32);
        Ok(self.store_into_bitfield(b, addr, bf, rhs_v, seg, vol, align))
    }

    /// An SVE assignment: the destination's address and the value stored.
    fn walk_sve_assign(
        &mut self,
        b: &mut SsaBuilder,
        lhs: ExprId,
        rhs: ExprId,
        ty: i64,
    ) -> Result<(ValueId, ValueId), WalkError> {
        use crate::badc_codegen::op::Intrinsic as I;
        let store = if self.sve_kind(ty) == Some(LoadKind::SveVector) {
            I::SveStoreZ
        } else {
            I::SveStoreP
        };
        let dst = self.walk_expr_rvalue(b, lhs)?;
        let value = self.walk_sve_value(b, rhs)?;
        b.intrinsic(store as i64, alloc::vec![dst, value]);
        Ok((dst, value))
    }

    /// The value of `id`, an expression of an SVE type: an object's whole
    /// register, a call's result, an assignment's stored value.
    pub(in crate::c5::irgen) fn walk_sve_value(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
    ) -> Result<ValueId, WalkError> {
        use crate::badc_codegen::op::Intrinsic as I;
        let ty = expr_ty(self.ast.expr(id)).unwrap_or(0);
        let Some(kind) = self.sve_kind(ty) else {
            return Err(WalkError::InvalidExpr {
                id,
                kind: "an SVE value of no SVE type",
            });
        };
        match *self.ast.expr(id) {
            Expr::Assign { lhs, rhs, ty } => Ok(self.walk_sve_assign(b, lhs, rhs, ty)?.1),
            Expr::Comma { lhs, rhs, .. } => {
                self.walk_expr_rvalue(b, lhs)?;
                self.walk_sve_value(b, rhs)
            }
            Expr::Call { .. } | Expr::Simd { .. } | Expr::Ternary { .. } => {
                self.walk_expr_rvalue(b, id)
            }
            _ => {
                let load = if kind == LoadKind::SveVector {
                    I::SveLoadZ
                } else {
                    I::SveLoadP
                };
                let addr = self.walk_expr_rvalue(b, id)?;
                Ok(b.intrinsic(load as i64, alloc::vec![addr]))
            }
        }
    }

    /// C99 6.5.16.1 simple assignment.
    pub(super) fn walk_assign(
        &mut self,
        b: &mut SsaBuilder,
        lhs: ExprId,
        rhs: ExprId,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        let lhs_ty = expr_ty(self.ast.expr(lhs)).unwrap_or(ty);
        if self.quals.is_atomic_object_ty(lhs_ty) {
            return self.walk_atomic_assign(b, lhs, rhs, lhs_ty);
        }
        // An SVE value moves through a register of its kind into the
        // destination, whose address is the expression's value.
        if self.sve_kind(ty).is_some() {
            return Ok(self.walk_sve_assign(b, lhs, rhs, ty)?.0);
        }
        if self.wide_ld(ty) {
            let dst = self.walk_expr_lvalue(b, lhs)?;
            let src = self.walk_copy_operand(b, rhs)?;
            self.ld_copy(b, dst, src, self.lvalue_align(lhs, 8));
            return Ok(dst);
        }
        // C99 6.5.16.1p1: a struct-typed assignment copies the bytes.
        // Both sides are address producers, and the expression's value
        // is the destination address.
        if is_struct_ty(ty) && struct_ptr_depth(ty) == 0 {
            let dst_seg = self.access_seg(lhs, ty)?;
            let src_seg = match self.seg_aggregate_ty(rhs) {
                Some(t) => self.access_seg(rhs, t)?,
                None => AsmSeg::None,
            };
            let size = self.struct_size(ty);
            let mut align = self.struct_align(ty);
            if self.strict_align {
                align = (align.min(self.place_align(lhs))).min(self.address_align(rhs));
            }
            let dst = self.walk_expr_lvalue(b, lhs)?;
            // A copy to or from a volatile object reads and writes it through
            // volatile accesses (C99 6.7.3p6), never a block copy or fill.
            let dst_vol = is_volatile_ty(ty) || self.expr_is_volatile(lhs);
            let src_vol = self.expr_is_volatile(rhs);
            let vol = dst_vol || src_vol;
            // A zero literal is written into the destination itself: its
            // object is never built, so no frame holds it.
            if dst_seg == AsmSeg::None
                && !vol
                && zero_literal_bytes(self.ast.expr(rhs)) == Some(size)
            {
                b.mzero(dst, size, align);
                return Ok(dst);
            }
            let src = self.walk_expr_rvalue(b, rhs)?;
            if dst_seg == AsmSeg::None && src_seg == AsmSeg::None && !vol {
                b.mcpy(dst, src, size, align);
            } else {
                seg_copy_bytes(b, dst, dst_seg, src, src_seg, size, align, src_vol, dst_vol);
            }
            return Ok(dst);
        }
        // A `Token::Loc` Ident target stores through a single
        // `StoreLocal` rather than `LocalAddr` + `Store`, which keeps
        // the slot mem2reg-promotable.
        let kind = store_kind_for(ty, self.target);
        let vol = is_volatile_ty(ty) || self.expr_is_volatile(lhs);
        if let Expr::Ident {
            class,
            val,
            is_thread_local: false,
            ..
        } = self.ast.expr(lhs)
            && *class == Token::Loc as i64
        {
            // A frame slot has no named address space; the parser
            // rejects such a declaration, so a tag here is an error.
            if segment_of_object_ty(ty).is_some() {
                return Err(WalkError::InvalidExpr {
                    id: lhs,
                    kind: "named address space on automatic storage",
                });
            }
            let slot = *val;
            // The destination is the object's own storage, so its
            // top-level qualifier governs, not a pointee's.
            let vol = self.quals.is_volatile_object_ty(ty);
            let mut value = self.walk_expr_rvalue(b, rhs)?;
            // C99 6.3.1.5: a `double` assigned to a `float` object is
            // narrowed, and the expression's value is the narrowed one.
            if matches!(kind, StoreKind::F32) {
                value = b.fp_narrow_to_f32(value);
            }
            b.store_local_vol(slot, value, kind, vol);
            // C99 6.5.16p3: the expression's value has the left
            // operand's converted type, so it narrows as the store did.
            let rhs_ty = expr_ty(self.ast.expr(rhs)).unwrap_or(ty);
            return Ok(self.narrow_int_to_ty(b, value, rhs_ty, ty));
        }
        let seg = self.access_seg(lhs, ty)?;
        let addr = self.walk_expr_lvalue(b, lhs)?;
        let mut value = self.walk_expr_rvalue(b, rhs)?;
        // C99 6.3.1.5: a `double` assigned to a `float` object is
        // narrowed here -- the parser inserts no cast between the two,
        // being the same type class.
        if matches!(kind, StoreKind::F32) {
            value = b.fp_narrow_to_f32(value);
        }
        let align = self.lvalue_align(lhs, u32::from(kind.object_bytes()));
        store_place(b, addr, value, kind, seg, vol, align);
        // C99 6.5.16p3: the expression's value has the left operand's
        // converted type, so it narrows as the store did.
        let rhs_ty = expr_ty(self.ast.expr(rhs)).unwrap_or(ty);
        Ok(self.narrow_int_to_ty(b, value, rhs_ty, ty))
    }

    /// C99 6.5.16.2 compound assignment: `E1 op= E2` is `E1 = E1 op E2`
    /// with `E1` evaluated once. The operation is performed in `op_ty`,
    /// the type of `E1 op E2`, and the result converts to `ty`, the type
    /// of `E1`. `nsw`: the operation's overflow is undefined (C99 6.5p5).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn walk_compound_assign(
        &mut self,
        b: &mut SsaBuilder,
        op: BinOp,
        (lhs, rhs): (ExprId, ExprId),
        (ty, op_ty): (i64, i64),
        nsw: bool,
        (check, stored): (
            Option<crate::c5::ast::SanitizeCheck>,
            Option<crate::c5::ast::ValueCheck>,
        ),
    ) -> Result<ValueId, WalkError> {
        let lhs_ty = expr_ty(self.ast.expr(lhs)).unwrap_or(ty);
        if self.quals.is_atomic_object_ty(lhs_ty) {
            return self.walk_atomic_compound_assign(b, op, lhs, rhs, lhs_ty, op_ty);
        }
        if self.is_int128_value_ty(ty) {
            return self.walk_int128_compound_assign(b, op, lhs, rhs, (ty, op_ty), check);
        }
        if self.wide_ld(ty) {
            let dst = self.walk_expr_lvalue(b, lhs)?;
            let held = self.read_wide_ld(b, lhs, dst, ty)?;
            let res = self.walk_fp_operation(b, op, held, rhs, op_ty)?;
            self.ld_copy(b, dst, res, self.lvalue_align(lhs, 8));
            return Ok(dst);
        }
        let RmwOpen {
            place,
            load_kind,
            store_kind,
            vol,
            old,
        } = self.rmw_open(b, lhs, ty)?;
        // A bit-field's value converts to its declared type, which for a
        // `_Bool` field is a test of the whole value (C99 6.3.1.2).
        let store_ty = match place {
            RmwPlace::Bitfield { bf, .. } => bf.ty,
            _ => ty,
        };
        let new_val = if self.is_int128_value_ty(op_ty) {
            let a = self.int128_widen(b, old, ty);
            let pair = if let Some(check) = check {
                self.checked_int128_binary(b, check, op, a, rhs, op_ty)?
            } else {
                self.int128_binary_pair(b, op, a, lhs, rhs)?
            };
            self.int128_narrow(b, pair, store_ty)
        } else if is_floating_scalar(op_ty) {
            let lv = self.convert_scalar_value(b, old, ty, op_ty);
            let res = self.walk_fp_operation(b, op, lv, rhs, op_ty)?;
            // The result is held to the integer type it converts to.
            if let Some(stored) = stored {
                self.check_value(b, stored, res);
            }
            self.convert_scalar_value(b, res, op_ty, store_ty)
        } else if let Some(check) = check.filter(|&c| Self::is_pointer_step(c)) {
            let offset = self.pointer_offset(b, rhs)?;
            self.checked_pointer_step(b, check, old, offset, op == BinOp::Sub)
        } else if let Some(check) = check {
            // The checked operation runs in `op_ty`, the left operand and,
            // but for a shift's amount, the right converted to it; the store
            // narrows the result to `ty`.
            let lv = self.convert_scalar_value(b, old, ty, op_ty);
            if matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru) {
                self.checked_scalar_shift(b, check, op, lv, rhs, op_ty)?
            } else {
                let rhs_ty = expr_ty(self.ast.expr(rhs)).unwrap_or(op_ty);
                let rv = self.walk_expr_rvalue(b, rhs)?;
                self.checked_compound_operation(b, check, op, (lv, rv), (rhs_ty, op_ty))
            }
        } else {
            self.walk_int_binop(b, op, old, lhs, rhs, ty)?
        };
        // The value computed in `op_ty`, before the store converts it.
        if let Some(stored) = stored.filter(|_| !is_floating_scalar(op_ty)) {
            self.check_value(b, stored, new_val);
        }
        // C99 6.5.16p3: a bit-field's value is the one it now holds.
        if let RmwPlace::Bitfield {
            addr,
            bf,
            seg,
            align,
        } = place
        {
            return Ok(self.store_into_bitfield(b, addr, bf, new_val, seg, vol, align));
        }
        place.store_marked(b, new_val, store_kind, vol, nsw);
        // C99 6.5.16.2p3: the value is the post-update value in E1's
        // type, so a sub-64-bit lvalue reloads through `load_kind`
        // rather than returning the unnarrowed 64-bit binop result. A
        // volatile lvalue is read once and written once (C99 6.7.3p6),
        // so it narrows in a register instead of re-reading.
        Ok(if matches!(load_kind, LoadKind::I64) {
            new_val
        } else if vol {
            if is_floating_scalar(ty) {
                new_val
            } else {
                self.narrow_int_to_ty(b, new_val, Ty::LongLong as i64, ty)
            }
        } else {
            place.load(b, load_kind, false)
        })
    }
}

/// The byte count a compound literal zero-fills, when its initializer is
/// the zero image and nothing else.
fn zero_literal_bytes(e: &crate::c5::ast::Expr) -> Option<i64> {
    use crate::c5::ast::{Expr, LocalInit, LocalInitPrelude};
    let Expr::CompoundLiteral { init, .. } = e else {
        return None;
    };
    match init {
        LocalInit::Fill {
            byte: 0,
            size_bytes,
        } => Some(*size_bytes),
        LocalInit::Runtime {
            zero_init:
                Some(LocalInitPrelude::Fill {
                    byte: 0,
                    size_bytes,
                }),
            elements,
            ..
        } if elements.is_empty() => Some(*size_bytes),
        _ => None,
    }
}
