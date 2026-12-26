//! Reductions, selections, and unary and binary operations.

use super::super::wide_int::*;
use super::super::{load_kind_for, store_kind_for};
use super::{FnIrGen, IrVal};
use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind, ValueId};
use crate::zig::hir::*;
use crate::zig::types::*;
use alloc::format;

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn lower_shuffle(
        &mut self,
        a: &HirExpr,
        vb: &HirExpr,
        mask: &[i32],
        ty: TypeId,
    ) -> IrVal {
        let va = self.lower_operand(a, &[vb]);
        let a_addr = self.as_addr(va, a.ty);
        let vv = self.lower_expr(vb);
        let b_addr = self.as_addr(vv, vb.ty);
        let dst = self.alloc_vector_temp(ty);
        // A nonnegative index into an empty first operand can only
        // represent an undefined mask lane. It has no source to load.
        let empty = self.types().is_zero_sized(a.ty);
        if empty && self.safety && mask.iter().any(|&m| m >= 0) {
            self.fill_undefined(dst, self.types().size_of(ty));
        }
        for (i, &m) in mask.iter().enumerate() {
            let ev = match m >= 0 {
                true if empty => continue,
                true => self.load_lane(a_addr, a.ty, m as u32),
                false => self.load_lane(b_addr, vb.ty, !m as u32),
            };
            self.store_lane(dst, ty, i as u32, ev);
        }
        IrVal::Addr(dst)
    }

    pub(super) fn lower_select(
        &mut self,
        pred: &HirExpr,
        a: &HirExpr,
        vb: &HirExpr,
        ty: TypeId,
    ) -> IrVal {
        let v = self.lower_operands(&[pred, a, vb]);
        let (vp, va, vb_v) = (v[0], v[1], v[2]);
        let p_addr = self.as_addr(vp, pred.ty);
        let a_addr = self.as_addr(va, a.ty);
        let b_addr = self.as_addr(vb_v, vb.ty);
        let dst = self.alloc_vector_temp(ty);
        let vlen = match self.types().get(ty) {
            TypeKind::Vector(v) => v.len,
            _ => return IrVal::Addr(dst),
        };
        for i in 0..vlen {
            let cv = self.load_lane(p_addr, pred.ty, i);
            let cond = self.as_scalar(cv, TypeId::BOOL);
            let bb_t = self.b.new_block();
            let bb_f = self.b.new_block();
            let bb_m = self.b.new_block();
            self.b.branch_nonzero(cond, bb_t, bb_f);
            for (bb, src, src_ty) in [(bb_t, a_addr, a.ty), (bb_f, b_addr, vb.ty)] {
                self.b.switch_to(bb);
                let ev = self.load_lane(src, src_ty, i);
                self.store_lane(dst, ty, i, ev);
                self.b.jmp(bb_m);
            }
            self.b.switch_to(bb_m);
        }
        IrVal::Addr(dst)
    }

    pub(super) fn lower_reduce(&mut self, op: HirReduceOp, val: &HirExpr) -> IrVal {
        let (vlen, elem_ty) = match self.types().get(val.ty) {
            TypeKind::Vector(v) if v.len > 0 => (v.len, v.child),
            _ => unreachable!("Sema requires a nonempty vector for @reduce"),
        };
        let vv = self.lower_expr(val);
        let vaddr = self.as_addr(vv, val.ty);
        if self.is_soft_float(elem_ty) {
            return self.soft_reduce(op, vaddr, val.ty, vlen);
        }
        let mut acc = self.load_lane(vaddr, val.ty, 0);
        for i in 1..vlen {
            let cur = self.load_lane(vaddr, val.ty, i);
            acc = self.reduce_val(op, elem_ty, acc, cur);
        }
        match acc {
            IrVal::Scalar(v) if vlen > 1 => IrVal::Scalar(self.wrap_reduced(op, elem_ty, v)),
            _ => acc,
        }
    }

    /// One step `acc op cur` of a reduction of lanes of type `elem`. Lanes
    /// wider than 64 bits wrap at each step.
    fn reduce_val(&mut self, op: HirReduceOp, elem: TypeId, acc: IrVal, cur: IrVal) -> IrVal {
        if self.types().wide_int_signed(elem).is_some() {
            let args = [(acc, elem), (cur, elem)];
            let bop = match op {
                HirReduceOp::Min => return self.builtin_val(HirBuiltinOp::Min, &args, elem),
                HirReduceOp::Max => return self.builtin_val(HirBuiltinOp::Max, &args, elem),
                HirReduceOp::Add => HirBinOp::AddWrap,
                HirReduceOp::Mul => HirBinOp::MulWrap,
                HirReduceOp::And => HirBinOp::BitAnd,
                HirReduceOp::Or => HirBinOp::BitOr,
                HirReduceOp::Xor => HirBinOp::BitXor,
            };
            return self.binary_val(bop, acc, elem, cur, elem, elem);
        }
        let (a, c) = (self.as_scalar(acc, elem), self.as_scalar(cur, elem));
        IrVal::Scalar(self.emit_scalar_reduce(op, elem, a, c))
    }

    /// A sum or product of integer lanes wraps at the lane width. The low bits
    /// of the fold do not depend on the bits above the lane, so it wraps once.
    fn wrap_reduced(&mut self, op: HirReduceOp, elem: TypeId, acc: ValueId) -> ValueId {
        match self.types().int_info(elem) {
            Some((signed, bits)) if matches!(op, HirReduceOp::Add | HirReduceOp::Mul) => {
                normalize_int(&mut self.b, acc, signed, bits)
            }
            _ => acc,
        }
    }

    fn emit_scalar_reduce(
        &mut self,
        op: HirReduceOp,
        elem_ty: TypeId,
        acc: ValueId,
        cur: ValueId,
    ) -> ValueId {
        if self.types().is_float(elem_ty) {
            let fbits = self.types().float_bits(elem_ty).unwrap_or(64);
            let is_f16 = fbits == 16;
            let is_f32 = fbits == 32 || is_f16;
            let a = if is_f16 {
                self.emit_f16_to_f32(acc)
            } else {
                acc
            };
            let c = if is_f16 {
                self.emit_f16_to_f32(cur)
            } else {
                cur
            };
            let op_ty = if is_f16 { TypeId::F32 } else { elem_ty };
            let res = match op {
                HirReduceOp::Add => self.b.binop(BinOp::Fadd, a, c),
                HirReduceOp::Mul => self.b.binop(BinOp::Fmul, a, c),
                HirReduceOp::Min | HirReduceOp::Max => {
                    let cmp = self.float_min_max_takes(op == HirReduceOp::Min, c, a);
                    self.emit_select_scalar(cmp, c, a, op_ty)
                }
                _ => unreachable!("Sema rejects bitwise reductions on floats"),
            };
            let r = if is_f32 { self.b.mark_f32(res) } else { res };
            if is_f16 { self.emit_f32_to_f16(r) } else { r }
        } else {
            let signed = self.types().int_info(elem_ty).is_some_and(|(s, _)| s);
            match op {
                HirReduceOp::Add => self.b.binop(BinOp::Add, acc, cur),
                HirReduceOp::Mul => self.b.binop(BinOp::Mul, acc, cur),
                HirReduceOp::And => self.b.binop(BinOp::And, acc, cur),
                HirReduceOp::Or => self.b.binop(BinOp::Or, acc, cur),
                HirReduceOp::Xor => self.b.binop(BinOp::Xor, acc, cur),
                HirReduceOp::Min => {
                    let cmp = self
                        .b
                        .binop(if signed { BinOp::Lt } else { BinOp::Ult }, cur, acc);
                    self.emit_select_scalar(cmp, cur, acc, elem_ty)
                }
                HirReduceOp::Max => {
                    let cmp = self
                        .b
                        .binop(if signed { BinOp::Gt } else { BinOp::Ugt }, cur, acc);
                    self.emit_select_scalar(cmp, cur, acc, elem_ty)
                }
            }
        }
    }

    /// Whether float `@min`/`@max` replace `acc` by `cur`: when `cur` orders
    /// before (after) it, or when `acc` is NaN, which IEEE 754 `minNum` and
    /// `maxNum` ignore.
    pub(super) fn float_min_max_takes(
        &mut self,
        want_min: bool,
        cur: ValueId,
        acc: ValueId,
    ) -> ValueId {
        let ord = (self.b).binop(if want_min { BinOp::Flt } else { BinOp::Fgt }, cur, acc);
        let nan = self.b.binop(BinOp::Fne, acc, acc);
        self.b.binop(BinOp::Or, ord, nan)
    }

    pub(super) fn emit_select_scalar(
        &mut self,
        cond: ValueId,
        a: ValueId,
        b_val: ValueId,
        ty: TypeId,
    ) -> ValueId {
        let slot = self.b.alloc_synthetic_local();
        // An `f80` or `f128` scalar is held as an `f64`.
        let (sk, lk) = match self.types().wide_float_bits(ty) {
            Some(_) => (StoreKind::F64, LoadKind::F64),
            None => (
                store_kind_for(self.types(), ty),
                load_kind_for(self.types(), ty),
            ),
        };
        let bb_t = self.b.new_block();
        let bb_f = self.b.new_block();
        let bb_m = self.b.new_block();
        self.b.branch_nonzero(cond, bb_t, bb_f);
        self.b.switch_to(bb_t);
        self.b.store_local(slot, a, sk);
        self.b.jmp(bb_m);
        self.b.switch_to(bb_f);
        self.b.store_local(slot, b_val, sk);
        self.b.jmp(bb_m);
        self.b.switch_to(bb_m);
        let r = self.b.load_local(slot, lk);
        if self.types().float_bits(ty) == Some(32) {
            self.b.mark_f32(r)
        } else {
            r
        }
    }

    pub(super) fn lower_unary(&mut self, op: HirUnaryOp, operand: &HirExpr, ty: TypeId) -> IrVal {
        let ov = self.lower_expr(operand);
        if self.terminated {
            return IrVal::Void;
        }
        self.unary_val(op, ov, operand.ty, ty)
    }

    /// `op ov` for the operand's value `ov` of type `oty`, giving a value of
    /// type `ty`.
    fn unary_val(&mut self, op: HirUnaryOp, ov: IrVal, oty: TypeId, ty: TypeId) -> IrVal {
        // Vector unary op
        if let TypeKind::Vector(vi) = self.types().get(ty).clone() {
            let src = self.as_addr(ov, oty);
            let dst = self.alloc_vector_temp(ty);
            let o_child = self.lane_ty(oty);
            for i in 0..vi.len {
                let ev = self.load_lane(src, oty, i);
                let rv = self.unary_val(op, ev, o_child, vi.child);
                self.store_lane(dst, ty, i, rv);
            }
            return IrVal::Addr(dst);
        }
        // 128-bit integer unary op
        if self.types().wide_int_signed(ty).is_some() {
            let src = self.as_addr(ov, oty);
            let a = self.load_int_limbs(src, oty);
            let res = match op {
                HirUnaryOp::Neg if self.safety => {
                    let zero = const_limbs(&mut self.b, 0, a.len());
                    self.wide_overflow_arith(HirOverflowOp::Sub, &zero, &a, ty, false)
                }
                HirUnaryOp::Neg | HirUnaryOp::NegWrap => neg_limbs(&mut self.b, &a),
                HirUnaryOp::BitNot => {
                    let ones = const_limbs(&mut self.b, -1, a.len());
                    bitwise_limbs(&mut self.b, BinOp::Xor, &a, &ones)
                }
                _ => a,
            };
            return self.store_int_limbs(&res, ty);
        }
        if self.is_soft_float(ty) && matches!(op, HirUnaryOp::Neg | HirUnaryOp::NegWrap) {
            return self.soft_sign(ov, ty, false);
        }
        let sv = self.as_scalar(ov, oty);
        IrVal::Scalar(self.emit_scalar_unary(op, sv, ty))
    }

    fn emit_scalar_unary(&mut self, op: HirUnaryOp, sv: ValueId, ty: TypeId) -> ValueId {
        match op {
            HirUnaryOp::Not => self.b.binop_imm(BinOp::Eq, sv, 0),
            HirUnaryOp::Neg | HirUnaryOp::NegWrap => {
                if self.types().is_float(ty) {
                    if self.types().float_bits(ty) == Some(16) {
                        return self.b.binop_imm(BinOp::Xor, sv, 0x8000);
                    }
                    let r = self.b.fneg(sv);
                    if self.types().float_bits(ty) == Some(32) {
                        self.b.mark_f32(r)
                    } else {
                        r
                    }
                } else if let Some((signed, bits)) = self.types().int_info(ty) {
                    if op == HirUnaryOp::Neg && self.safety {
                        let zero = self.b.imm(0);
                        let ov_op = HirOverflowOp::Sub;
                        let (res, ov) =
                            self.lower_int_overflow_scalar(ov_op, zero, sv, signed, bits);
                        self.op_check(|this| this.check_or_panic(ov, PanicFn::IntegerOverflow));
                        return res;
                    }
                    let r = self.b.neg(sv);
                    normalize_int(&mut self.b, r, signed, bits)
                } else {
                    self.b.neg(sv)
                }
            }
            HirUnaryOp::BitNot if ty == TypeId::BOOL => self.b.binop_imm(BinOp::Xor, sv, 1),
            HirUnaryOp::BitNot => {
                let r = self.b.binop_imm(BinOp::Xor, sv, -1);
                if let Some((signed, bits)) = self.types().int_info(ty) {
                    normalize_int(&mut self.b, r, signed, bits)
                } else {
                    r
                }
            }
        }
    }

    pub(super) fn lower_binary(
        &mut self,
        op: HirBinOp,
        lhs: &HirExpr,
        rhs: &HirExpr,
        ty: TypeId,
    ) -> IrVal {
        // Short-circuit boolean `and` / `or`.
        if matches!(op, HirBinOp::LogAnd | HirBinOp::LogOr) {
            let slot = self.b.alloc_synthetic_local();
            let lv = self.lower_expr(lhs);
            if self.terminated {
                return IrVal::Void;
            }
            let lc = self.as_scalar(lv, lhs.ty);
            let bb_rhs = self.b.new_block();
            let bb_short = self.b.new_block();
            let bb_done = self.b.new_block();
            if op == HirBinOp::LogAnd {
                self.b.branch_nonzero(lc, bb_rhs, bb_short);
            } else {
                self.b.branch_nonzero(lc, bb_short, bb_rhs);
            }
            self.b.switch_to(bb_short);
            let short_v = self.b.imm(if op == HirBinOp::LogOr { 1 } else { 0 });
            self.b.store_local(slot, short_v, StoreKind::I8);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_rhs);
            let rv = self.lower_expr(rhs);
            if !self.terminated {
                let rc = self.as_scalar(rv, rhs.ty);
                let rb = self.b.binop_imm(BinOp::Ne, rc, 0);
                self.b.store_local(slot, rb, StoreKind::I8);
                self.b.jmp(bb_done);
            }
            self.b.switch_to(bb_done);
            self.terminated = false;
            return IrVal::Scalar(self.b.load_local(slot, LoadKind::U8));
        }

        let lv = self.lower_operand(lhs, &[rhs]);
        if self.terminated {
            return IrVal::Void;
        }
        let rv = self.lower_expr(rhs);
        if self.terminated {
            return IrVal::Void;
        }
        self.binary_val(op, lv, lhs.ty, rv, rhs.ty, ty)
    }

    /// `lv op rv` for the operands' values `lv` of type `lty` and `rv` of
    /// type `rty`, giving a value of type `ty`.
    pub(super) fn binary_val(
        &mut self,
        op: HirBinOp,
        lv: IrVal,
        lty: TypeId,
        rv: IrVal,
        rty: TypeId,
        ty: TypeId,
    ) -> IrVal {
        if matches!(op, HirBinOp::Eq | HirBinOp::Ne) && self.types().is_packed(lty) {
            let a = self.as_addr(lv, lty);
            let b = self.as_addr(rv, rty);
            return IrVal::Scalar(self.packed_eq(a, b, lty, op == HirBinOp::Eq));
        }

        // Aggregate optional equality (`==` / `!=` on `?T` where `!optional_null_is_zero(T)`).
        if matches!(op, HirBinOp::Eq | HirBinOp::Ne)
            && let TypeKind::Optional(child) = self.types().get(lty).clone()
            && !self.types().optional_null_is_zero(child)
        {
            let a_addr = self.as_addr(lv, lty);
            let b_addr = self.as_addr(rv, rty);
            let foff = self.types().optional_flag_offset(child) as i64;
            let af_addr = self.b.binop_imm(BinOp::Add, a_addr, foff);
            let bf_addr = self.b.binop_imm(BinOp::Add, b_addr, foff);
            let af = self.b.load(af_addr, LoadKind::U8);
            let bf = self.b.load(bf_addr, LoadKind::U8);
            let af_b = self.b.binop_imm(BinOp::Ne, af, 0);
            let bf_b = self.b.binop_imm(BinOp::Ne, bf, 0);
            let flags_eq = self.b.binop(BinOp::Eq, af_b, bf_b);
            let both_some = self.b.binop(BinOp::And, af_b, bf_b);

            let res_slot = self.b.alloc_synthetic_local();
            let bb_check_val = self.b.new_block();
            let bb_no_val = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(both_some, bb_check_val, bb_no_val);

            self.b.switch_to(bb_no_val);
            self.b.store_local(res_slot, flags_eq, StoreKind::I8);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_check_val);
            let eq_val = if self.types().is_zero_sized(child) {
                self.b.imm(1)
            } else if self.types().is_packed(child) {
                self.packed_eq(a_addr, b_addr, child, true)
            } else if let Some(signed) = self.types().wide_int_signed(child) {
                let av = self.load_int_limbs(a_addr, child);
                let bv = self.load_int_limbs(b_addr, child);
                cmp_limbs(&mut self.b, BinOp::Eq, &av, &bv, signed)
            } else if self.is_soft_float(child) {
                let (av, bv) = (IrVal::Addr(a_addr), IrVal::Addr(b_addr));
                self.soft_compare(HirBinOp::Eq, av, bv, child)
            } else {
                let av = self.load_val_from_addr(a_addr, child);
                let bv = self.load_val_from_addr(b_addr, child);
                let sa = self.as_scalar(av, child);
                let sb = self.as_scalar(bv, child);
                self.emit_scalar_binary(HirBinOp::Eq, sa, sb, child, TypeId::BOOL)
            };
            self.b.store_local(res_slot, eq_val, StoreKind::I8);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_done);
            let eq_res = self.b.load_local(res_slot, LoadKind::U8);
            let final_res = if op == HirBinOp::Ne {
                self.b.binop_imm(BinOp::Eq, eq_res, 0)
            } else {
                eq_res
            };
            return IrVal::Scalar(final_res);
        }

        // Vector elementwise binary op
        if let TypeKind::Vector(lvi) = self.types().get(lty).clone() {
            let a_addr = self.as_addr(lv, lty);
            let b_addr = self.as_addr(rv, rty);
            let out_ty = match self.types().get(ty) {
                TypeKind::Vector(_) => ty,
                _ => lty,
            };
            let dst = self.alloc_vector_temp(out_ty);
            let out_elem = self.lane_ty(out_ty);
            // A shift's amount is a vector of `Log2Int(T)`, whose lanes are
            // narrower than the shifted operand's.
            let b_vector = matches!(self.types().get(rty), TypeKind::Vector(_));
            let b_child = self.lane_ty(rty);
            for i in 0..lvi.len {
                let ea = self.load_lane(a_addr, lty, i);
                let eb = match b_vector {
                    true => self.load_lane(b_addr, rty, i),
                    false => self.load_val_from_addr(b_addr, b_child),
                };
                let r = self.binary_val(op, ea, lvi.child, eb, b_child, out_elem);
                self.store_lane(dst, out_ty, i, r);
            }
            return IrVal::Addr(dst);
        }

        // An integer wider than 64 bits, as its limbs.
        if let Some(signed) = self.types().wide_int_signed(lty) {
            let a_addr = self.as_addr(lv, lty);
            let a = self.load_int_limbs(a_addr, lty);
            if matches!(op, HirBinOp::Shl | HirBinOp::ShlSat | HirBinOp::Shr) {
                let amt = self.shift_amount(rv, rty);
                if op != HirBinOp::ShlSat {
                    let bits = self.int_bits(lty).map_or(128, |(_, b)| b);
                    self.check_shift_amount(amt, bits);
                }
                let res = match op {
                    HirBinOp::Shr => shr_limbs(&mut self.b, &a, amt, signed),
                    HirBinOp::ShlSat => {
                        let mut c = const_limbs(&mut self.b, 0, a.len());
                        c[0] = amt;
                        self.wide_overflow_arith(HirOverflowOp::Shl, &a, &c, ty, true)
                    }
                    _ => shl_limbs(&mut self.b, &a, amt),
                };
                return self.store_int_limbs(&res, ty);
            }
            let b_addr = self.as_addr(rv, rty);
            let c = self.load_int_limbs(b_addr, rty);
            if matches!(
                op,
                HirBinOp::Eq
                    | HirBinOp::Ne
                    | HirBinOp::Lt
                    | HirBinOp::Le
                    | HirBinOp::Gt
                    | HirBinOp::Ge
            ) {
                let bop = match op {
                    HirBinOp::Eq => BinOp::Eq,
                    HirBinOp::Ne => BinOp::Ne,
                    HirBinOp::Lt => BinOp::Lt,
                    HirBinOp::Le => BinOp::Le,
                    HirBinOp::Gt => BinOp::Gt,
                    HirBinOp::Ge => BinOp::Ge,
                    _ => BinOp::Eq,
                };
                return IrVal::Scalar(cmp_limbs(&mut self.b, bop, &a, &c, signed));
            }
            if matches!(op, HirBinOp::Div | HirBinOp::Rem) {
                self.check_wide_division(&a, &c, lty, op == HirBinOp::Div);
            }
            let checked = match op {
                HirBinOp::Add | HirBinOp::AddSat => Some(HirOverflowOp::Add),
                HirBinOp::Sub | HirBinOp::SubSat => Some(HirOverflowOp::Sub),
                HirBinOp::Mul | HirBinOp::MulSat => Some(HirOverflowOp::Mul),
                _ => None,
            };
            let sat = matches!(op, HirBinOp::AddSat | HirBinOp::SubSat | HirBinOp::MulSat);
            let res = match checked {
                Some(ov_op) if sat || self.safety => {
                    self.wide_overflow_arith(ov_op, &a, &c, ty, sat)
                }
                _ => match (op, &mut self.b) {
                    (HirBinOp::Add | HirBinOp::AddWrap | HirBinOp::AddSat, b) => {
                        add_limbs(b, &a, &c)
                    }
                    (HirBinOp::Sub | HirBinOp::SubWrap | HirBinOp::SubSat, b) => {
                        sub_limbs(b, &a, &c)
                    }
                    (HirBinOp::Mul | HirBinOp::MulWrap | HirBinOp::MulSat, b) => {
                        mul_limbs(b, &a, &c)
                    }
                    (HirBinOp::Div, b) if signed => sdivmod_limbs(b, &a, &c, false),
                    (HirBinOp::Div, b) => udivmod_limbs(b, &a, &c, false),
                    (HirBinOp::Rem, b) if signed => sdivmod_limbs(b, &a, &c, true),
                    (HirBinOp::Rem, b) => udivmod_limbs(b, &a, &c, true),
                    (HirBinOp::BitAnd, b) => bitwise_limbs(b, BinOp::And, &a, &c),
                    (HirBinOp::BitOr, b) => bitwise_limbs(b, BinOp::Or, &a, &c),
                    (HirBinOp::BitXor, b) => bitwise_limbs(b, BinOp::Xor, &a, &c),
                    _ => a,
                },
            };
            return self.store_int_limbs(&res, ty);
        }

        if self.is_soft_float(lty)
            && let Some(v) = self.soft_binary(op, lv, rv, lty)
        {
            return v;
        }
        let sa = self.as_scalar(lv, lty);
        let sb = match op {
            HirBinOp::ShlSat => self.shift_amount(rv, rty),
            _ => self.as_scalar(rv, rty),
        };
        IrVal::Scalar(self.emit_scalar_binary(op, sa, sb, lty, ty))
    }

    /// The right operand `rv` of type `ty` as a scalar. A saturating shift
    /// amount wider than 64 bits saturates to `u64::MAX`, past every width.
    fn shift_amount(&mut self, rv: IrVal, ty: TypeId) -> ValueId {
        if self.types().wide_int_signed(ty).is_none() {
            return self.as_scalar(rv, ty);
        }
        let addr = self.as_addr(rv, ty);
        let limbs = self.load_int_limbs(addr, ty);
        let mut high = limbs[1];
        for &l in &limbs[2..] {
            high = self.b.binop(BinOp::Or, high, l);
        }
        let past = self.b.binop_imm(BinOp::Ne, high, 0);
        let zero = self.b.imm(0);
        let mask = self.b.binop(BinOp::Sub, zero, past);
        self.b.binop(BinOp::Or, limbs[0], mask)
    }

    pub(super) fn emit_scalar_binary(
        &mut self,
        op: HirBinOp,
        sa: ValueId,
        sb: ValueId,
        op_ty: TypeId,
        res_ty: TypeId,
    ) -> ValueId {
        if self.types().is_float(op_ty) {
            let fbits = self.types().float_bits(op_ty).unwrap_or(64);
            let is_f16 = fbits == 16;
            let is_f32 = fbits == 32 || is_f16;
            let fa = if is_f16 { self.emit_f16_to_f32(sa) } else { sa };
            let fb = if is_f16 { self.emit_f16_to_f32(sb) } else { sb };
            let bop = match op {
                HirBinOp::Add => BinOp::Fadd,
                HirBinOp::Sub => BinOp::Fsub,
                HirBinOp::Mul => BinOp::Fmul,
                HirBinOp::Div => BinOp::Fdiv,
                HirBinOp::Eq => BinOp::Feq,
                HirBinOp::Ne => BinOp::Fne,
                HirBinOp::Lt => BinOp::Flt,
                HirBinOp::Le => BinOp::Fle,
                HirBinOp::Gt => BinOp::Fgt,
                HirBinOp::Ge => BinOp::Fge,
                HirBinOp::Rem => {
                    let (call_ty, bits) = if is_f32 {
                        (TypeId::F32, 32)
                    } else {
                        (TypeId::F64, 64)
                    };
                    let args = [(IrVal::Scalar(fa), call_ty), (IrVal::Scalar(fb), call_ty)];
                    let r = self.call_routine(&format!("fmod_f{bits}"), &args, call_ty);
                    let r = self.as_scalar(r, call_ty);
                    let r = if is_f32 { self.b.mark_f32(r) } else { r };
                    return if is_f16 { self.emit_f32_to_f16(r) } else { r };
                }
                _ => BinOp::Fadd,
            };
            let is_cmp = matches!(
                op,
                HirBinOp::Eq
                    | HirBinOp::Ne
                    | HirBinOp::Lt
                    | HirBinOp::Le
                    | HirBinOp::Gt
                    | HirBinOp::Ge
            );
            let r = self.b.binop(bop, fa, fb);
            if is_cmp {
                r
            } else if is_f16 {
                let r32 = self.b.mark_f32(r);
                self.emit_f32_to_f16(r32)
            } else if is_f32 {
                self.b.mark_f32(r)
            } else {
                r
            }
        } else {
            if let TypeKind::Pointer(p) = self.types().get(op_ty).clone()
                && matches!(op, HirBinOp::Add | HirBinOp::Sub)
            {
                let esz = self.types().size_of(p.child) as i64;
                let byte_off = if esz == 1 {
                    sb
                } else {
                    self.b.binop_imm(BinOp::Mul, sb, esz)
                };
                let bop = if op == HirBinOp::Add {
                    BinOp::Add
                } else {
                    BinOp::Sub
                };
                return self.b.binop(bop, sa, byte_off);
            }
            let (signed, bits) = if op_ty == TypeId::COMPTIME_INT {
                (true, 64)
            } else {
                self.types().int_info(op_ty).unwrap_or((false, 64))
            };
            if matches!(
                op,
                HirBinOp::AddSat | HirBinOp::SubSat | HirBinOp::MulSat | HirBinOp::ShlSat
            ) {
                let ov_op = match op {
                    HirBinOp::AddSat => HirOverflowOp::Add,
                    HirBinOp::SubSat => HirOverflowOp::Sub,
                    HirBinOp::MulSat => HirOverflowOp::Mul,
                    _ => HirOverflowOp::Shl,
                };
                let (res, ov) = self.lower_int_overflow_scalar(ov_op, sa, sb, signed, bits);
                let sat = if !signed {
                    if op == HirBinOp::SubSat {
                        self.b.imm(0)
                    } else {
                        let max_u = if bits >= 64 {
                            u64::MAX
                        } else {
                            (1u64 << bits) - 1
                        };
                        self.b.imm(max_u as i64)
                    }
                } else {
                    let max_s = if bits >= 64 {
                        i64::MAX
                    } else {
                        ((1u64 << (bits - 1)) - 1) as i64
                    };
                    let min_s = if bits >= 64 {
                        i64::MIN
                    } else {
                        -(1i64 << (bits - 1))
                    };
                    let neg_cond = if op == HirBinOp::MulSat {
                        let x = self.b.binop(BinOp::Xor, sa, sb);
                        self.b.binop_imm(BinOp::Lt, x, 0)
                    } else {
                        self.b.binop_imm(BinOp::Lt, sa, 0)
                    };
                    let max_v = self.b.imm(max_s);
                    let min_v = self.b.imm(min_s);
                    self.select_i64(neg_cond, min_v, max_v)
                };
                return self.select_i64(ov, sat, res);
            }
            let checked = match op {
                HirBinOp::Add => Some(HirOverflowOp::Add),
                HirBinOp::Sub => Some(HirOverflowOp::Sub),
                HirBinOp::Mul => Some(HirOverflowOp::Mul),
                _ => None,
            };
            if let Some(ov_op) =
                checked.filter(|_| self.safety && self.types().int_info(op_ty).is_some())
            {
                let (res, ov) = self.lower_int_overflow_scalar(ov_op, sa, sb, signed, bits);
                self.op_check(|this| this.check_or_panic(ov, PanicFn::IntegerOverflow));
                return res;
            }
            let sb = match op {
                HirBinOp::Div | HirBinOp::Rem if self.types().int_info(op_ty).is_some() => {
                    self.int_divisor(sa, sb, (signed, bits), op == HirBinOp::Div)
                }
                HirBinOp::Shl | HirBinOp::Shr if self.types().int_info(op_ty).is_some() => {
                    self.check_shift_amount(sb, bits);
                    sb
                }
                _ => sb,
            };
            let bop = match op {
                HirBinOp::Add | HirBinOp::AddWrap => BinOp::Add,
                HirBinOp::Sub | HirBinOp::SubWrap => BinOp::Sub,
                HirBinOp::Mul | HirBinOp::MulWrap => BinOp::Mul,
                HirBinOp::Div => {
                    if signed {
                        BinOp::Div
                    } else {
                        BinOp::Divu
                    }
                }
                HirBinOp::Rem => {
                    if signed {
                        BinOp::Mod
                    } else {
                        BinOp::Modu
                    }
                }
                HirBinOp::BitAnd => BinOp::And,
                HirBinOp::BitOr => BinOp::Or,
                HirBinOp::BitXor => BinOp::Xor,
                HirBinOp::Shl => BinOp::Shl,
                HirBinOp::Shr => {
                    if signed {
                        BinOp::Shr
                    } else {
                        BinOp::Shru
                    }
                }
                HirBinOp::Eq => BinOp::Eq,
                HirBinOp::Ne => BinOp::Ne,
                HirBinOp::Lt => {
                    if signed {
                        BinOp::Lt
                    } else {
                        BinOp::Ult
                    }
                }
                HirBinOp::Le => {
                    if signed {
                        BinOp::Le
                    } else {
                        BinOp::Ule
                    }
                }
                HirBinOp::Gt => {
                    if signed {
                        BinOp::Gt
                    } else {
                        BinOp::Ugt
                    }
                }
                HirBinOp::Ge => {
                    if signed {
                        BinOp::Ge
                    } else {
                        BinOp::Uge
                    }
                }
                _ => BinOp::Add,
            };
            let r = self.b.binop(bop, sa, sb);
            if matches!(
                op,
                HirBinOp::Eq
                    | HirBinOp::Ne
                    | HirBinOp::Lt
                    | HirBinOp::Le
                    | HirBinOp::Gt
                    | HirBinOp::Ge
            ) {
                r
            } else if let Some((rs, rb)) = self.types().int_info(res_ty) {
                normalize_int(&mut self.b, r, rs, rb)
            } else {
                normalize_int(&mut self.b, r, signed, bits)
            }
        }
    }
}
