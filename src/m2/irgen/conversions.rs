//! Scalar conversions and checked arithmetic.

use super::{
    BinOp, FpCastKind, FuncIrGen, IntWidth, LoadKind, M2TypeId, M2TypeKind, RealWidth, SsaBuilder,
    StoreKind, TypedBinaryOp, TypedExpr, ValueId, load_kind_for, store_kind_for,
};

impl<'m, 'a, 'b> FuncIrGen<'m, 'a, 'b> {
    pub(super) fn emit_convert(
        &mut self,
        inner: &TypedExpr,
        from: M2TypeId,
        to: M2TypeId,
    ) -> ValueId {
        let v = self.emit_expr(inner);
        let from_real = self.types().real_width(from);
        let to_real = self.types().real_width(to);
        match (from_real, to_real) {
            (Some(a), Some(b)) => self.real_convert(v, a, b),
            (Some(w), None) if w.wide() => self.wide_to_int(w, v, to),
            (None, Some(w)) if w.wide() => self.wide_from_int(v, from),
            (Some(rw), None) => {
                let wide = if rw == RealWidth::F32 {
                    self.b.fp_widen_to_f64(v)
                } else {
                    v
                };
                if self.module.runtime_checks {
                    self.emit_fp_finite_check(wide, false, 7, "non-finite real conversion");
                    let bounds = if let Some((width, signed)) = self.int_kind(to) {
                        Some(match (width, signed) {
                            (IntWidth::I8, true) => (true, -129.0f64, 128.0f64),
                            (IntWidth::I8, false) => (true, -1.0f64, 256.0f64),
                            (IntWidth::I16, true) => (true, -32769.0f64, 32768.0f64),
                            (IntWidth::I16, false) => (true, -1.0f64, 65536.0f64),
                            (IntWidth::I32, true) => (true, -2147483649.0f64, 2147483648.0f64),
                            (IntWidth::I32, false) => (true, -1.0f64, 4294967296.0f64),
                            (IntWidth::I64, true) => {
                                (false, -9223372036854775808.0f64, 9223372036854775808.0f64)
                            }
                            (IntWidth::I64, false) => (true, -1.0f64, 18446744073709551616.0f64),
                        })
                    } else if let Some((lo, hi)) = self.types().ordinal_bounds(to) {
                        Some((true, (lo - 1) as f64, (hi + 1) as f64))
                    } else {
                        None
                    };
                    if let Some((lo_gt, lo_val, hi_lt)) = bounds {
                        let lo_c = self.b.imm(lo_val.to_bits() as i64);
                        let hi_c = self.b.imm(hi_lt.to_bits() as i64);
                        let c_lo =
                            self.b
                                .binop(if lo_gt { BinOp::Fgt } else { BinOp::Fge }, wide, lo_c);
                        let c_hi = self.b.binop(BinOp::Flt, wide, hi_c);
                        let ok = self.b.binop(BinOp::And, c_lo, c_hi);
                        self.emit_guard(ok, 7, "real-to-integer conversion out of range");
                    }
                }
                let kind = if self.types().is_signed_int(to) {
                    FpCastKind::FpToInt
                } else {
                    FpCastKind::UFpToInt
                };
                let res = match self.types().load_width(to) {
                    Some((IntWidth::I32, true)) => self.b.fp_to_fitting_int(wide),
                    _ => {
                        let i = self.b.fp_cast(kind, wide);
                        self.renormalize(i, to)
                    }
                };
                self.emit_subrange_check(res, to);
                res
            }
            (None, Some(to_rw)) => {
                let kind = if self.types().is_signed_int(from) {
                    FpCastKind::IntToFp
                } else {
                    FpCastKind::UIntToFp
                };
                if to_rw == RealWidth::F32 {
                    self.b.fp_cast_to_f32(kind, v)
                } else {
                    self.b.fp_cast(kind, v)
                }
            }
            (None, None) => {
                if self.types().base_type(to) == self.types().ty_boolean {
                    if self.module.runtime_checks
                        && self.types().base_type(from) != self.types().ty_boolean
                    {
                        self.emit_ordinal_bounds_check(
                            v,
                            from,
                            0,
                            1,
                            1,
                            "ordinal conversion out of BOOLEAN range",
                        );
                    }
                    self.b.binop_imm(BinOp::Ne, v, 0)
                } else {
                    let to_resolved = self.types().resolve_opaque(to);
                    if self.module.runtime_checks {
                        if let M2TypeKind::Subrange { low, high, .. } =
                            self.types().get(to_resolved).kind
                        {
                            self.emit_ordinal_bounds_check(
                                v,
                                from,
                                low,
                                high,
                                1,
                                "value out of subrange bounds",
                            );
                        } else if let (Some((fw, fs)), Some((tw, ts))) =
                            (self.int_kind(from), self.int_kind(to))
                        {
                            self.emit_checked_int_convert(v, fw, fs, tw, ts);
                        } else if let Some((lo, hi)) = self.types().ordinal_bounds(to_resolved)
                            && self.types().is_ordinal(from)
                            && !self.types().same_type(
                                self.types().base_type(from),
                                self.types().base_type(to_resolved),
                            )
                        {
                            self.emit_ordinal_bounds_check(
                                v,
                                from,
                                lo,
                                hi,
                                1,
                                "ordinal conversion out of range",
                            );
                        }
                    }
                    self.renormalize(v, to)
                }
            }
        }
    }

    fn emit_ordinal_bounds_check(
        &mut self,
        v: ValueId,
        from: M2TypeId,
        lo: i128,
        hi: i128,
        trap_code: u32,
        msg: &'static str,
    ) {
        let from_signed = self.types().is_signed_int(from);
        if !from_signed {
            if hi < 0 {
                let fail = self.b.imm(0);
                self.emit_guard(fail, trap_code, msg);
                return;
            }
            let lo_u = lo.max(0) as u64;
            let hi_u = hi.min(u64::MAX as i128) as u64;
            if lo_u == 0 && hi_u == u64::MAX {
                return;
            }
            let ok = if lo_u == 0 {
                self.b.binop_imm(BinOp::Ule, v, hi_u as i64)
            } else if hi_u == u64::MAX {
                self.b.binop_imm(BinOp::Uge, v, lo_u as i64)
            } else {
                let c1 = self.b.binop_imm(BinOp::Uge, v, lo_u as i64);
                let c2 = self.b.binop_imm(BinOp::Ule, v, hi_u as i64);
                self.b.binop(BinOp::And, c1, c2)
            };
            self.emit_guard(ok, trap_code, msg);
        } else {
            if hi < i64::MIN as i128 || lo > i64::MAX as i128 {
                let fail = self.b.imm(0);
                self.emit_guard(fail, trap_code, msg);
                return;
            }
            let lo_i = lo.max(i64::MIN as i128) as i64;
            let hi_i = hi.min(i64::MAX as i128) as i64;
            if lo_i == i64::MIN && hi_i == i64::MAX {
                return;
            }
            let ok = if lo_i == i64::MIN {
                self.b.binop_imm(BinOp::Le, v, hi_i)
            } else if hi_i == i64::MAX {
                self.b.binop_imm(BinOp::Ge, v, lo_i)
            } else {
                let c1 = self.b.binop_imm(BinOp::Ge, v, lo_i);
                let c2 = self.b.binop_imm(BinOp::Le, v, hi_i);
                self.b.binop(BinOp::And, c1, c2)
            };
            self.emit_guard(ok, trap_code, msg);
        }
    }

    pub(super) fn emit_fp_finite_check(
        &mut self,
        val: ValueId,
        is_f32: bool,
        trap_code: u32,
        msg: &'static str,
    ) {
        let diff = self.b.binop(BinOp::Fsub, val, val);
        let diff = if is_f32 { self.b.mark_f32(diff) } else { diff };
        let ok = self.b.binop(BinOp::Feq, diff, diff);
        self.emit_guard(ok, trap_code, msg);
    }

    pub(super) fn int_kind(&self, ty: M2TypeId) -> Option<(IntWidth, bool)> {
        let base = self.types().base_type(ty);
        match self.types().get(base).kind {
            M2TypeKind::Int { width, signed } => Some((width, signed)),
            _ => None,
        }
    }

    pub(super) fn int_min_max(width: IntWidth, signed: bool) -> (i64, i64, u64) {
        match (width, signed) {
            (IntWidth::I8, true) => (i8::MIN as i64, i8::MAX as i64, u8::MAX as u64),
            (IntWidth::I8, false) => (0, u8::MAX as i64, u8::MAX as u64),
            (IntWidth::I16, true) => (i16::MIN as i64, i16::MAX as i64, u16::MAX as u64),
            (IntWidth::I16, false) => (0, u16::MAX as i64, u16::MAX as u64),
            (IntWidth::I32, true) => (i32::MIN as i64, i32::MAX as i64, u32::MAX as u64),
            (IntWidth::I32, false) => (0, u32::MAX as i64, u32::MAX as u64),
            (IntWidth::I64, true) => (i64::MIN, i64::MAX, u64::MAX),
            (IntWidth::I64, false) => (0, -1i64, u64::MAX),
        }
    }

    fn emit_checked_narrow_bounds(&mut self, v: ValueId, width: IntWidth, signed: bool, msg: &str) {
        let (min, _, span) = Self::int_min_max(width, signed);
        let ok = if signed {
            let diff = self.b.binop_imm(BinOp::Sub, v, min);
            self.b.binop_imm(BinOp::Ule, diff, span as i64)
        } else {
            self.b.binop_imm(BinOp::Ule, v, span as i64)
        };
        self.emit_guard(ok, 5, msg);
    }

    pub(super) fn emit_checked_int_binop(
        &mut self,
        op: TypedBinaryOp,
        lv: ValueId,
        rv: ValueId,
        res_ty: M2TypeId,
    ) -> ValueId {
        let binop = match op {
            TypedBinaryOp::IntAdd => BinOp::Add,
            TypedBinaryOp::IntSub => BinOp::Sub,
            TypedBinaryOp::IntMul => BinOp::Mul,
            _ => unreachable!(),
        };
        let r = self.b.binop(binop, lv, rv);
        if !self.module.runtime_checks {
            return self.renormalize(r, res_ty);
        }
        let Some((width, signed)) = self.int_kind(res_ty) else {
            return self.renormalize(r, res_ty);
        };
        if width != IntWidth::I64 {
            let msg = match op {
                TypedBinaryOp::IntAdd => "integer addition overflow",
                TypedBinaryOp::IntSub => "integer subtraction overflow",
                TypedBinaryOp::IntMul => "integer multiplication overflow",
                _ => "integer overflow",
            };
            self.emit_checked_narrow_bounds(r, width, signed, msg);
            return self.renormalize(r, res_ty);
        }
        match (op, signed) {
            (TypedBinaryOp::IntAdd, true) => {
                let t1 = self.b.binop(BinOp::Xor, r, lv);
                let t2 = self.b.binop(BinOp::Xor, r, rv);
                let ovf = self.b.binop(BinOp::And, t1, t2);
                let ok = self.b.binop_imm(BinOp::Ge, ovf, 0);
                self.emit_guard(ok, 5, "integer addition overflow");
            }
            (TypedBinaryOp::IntAdd, false) => {
                let ok = self.b.binop(BinOp::Uge, r, lv);
                self.emit_guard(ok, 5, "unsigned addition overflow");
            }
            (TypedBinaryOp::IntSub, true) => {
                let t1 = self.b.binop(BinOp::Xor, lv, rv);
                let t2 = self.b.binop(BinOp::Xor, lv, r);
                let ovf = self.b.binop(BinOp::And, t1, t2);
                let ok = self.b.binop_imm(BinOp::Ge, ovf, 0);
                self.emit_guard(ok, 5, "integer subtraction overflow");
            }
            (TypedBinaryOp::IntSub, false) => {
                let ok = self.b.binop(BinOp::Uge, lv, rv);
                self.emit_guard(ok, 5, "unsigned subtraction underflow");
            }
            (TypedBinaryOp::IntMul, true) => {
                let lv_nz = self.b.binop_imm(BinOp::Ne, lv, 0);
                let chk_blk = self.b.new_block();
                let neg1_blk = self.b.new_block();
                let div_blk = self.b.new_block();
                let ok_blk = self.b.new_block();
                self.b.branch_zero(lv_nz, ok_blk, chk_blk);
                self.b.switch_to(chk_blk);
                let is_neg1 = self.b.binop_imm(BinOp::Eq, lv, -1);
                self.b.branch_zero(is_neg1, div_blk, neg1_blk);
                self.b.switch_to(neg1_blk);
                let not_min = self.b.binop_imm(BinOp::Ne, rv, i64::MIN);
                self.emit_guard(not_min, 5, "integer multiplication overflow");
                self.b.jmp(ok_blk);
                self.b.switch_to(div_blk);
                let q = self.b.binop(BinOp::Div, r, lv);
                let eq = self.b.binop(BinOp::Eq, q, rv);
                self.emit_guard(eq, 5, "integer multiplication overflow");
                self.b.jmp(ok_blk);
                self.b.switch_to(ok_blk);
            }
            (TypedBinaryOp::IntMul, false) => {
                let lv_nz = self.b.binop_imm(BinOp::Ne, lv, 0);
                let chk_blk = self.b.new_block();
                let ok_blk = self.b.new_block();
                self.b.branch_zero(lv_nz, ok_blk, chk_blk);
                self.b.switch_to(chk_blk);
                let umax = self.b.imm(-1i64);
                let lim = self.b.binop(BinOp::Divu, umax, lv);
                let ok = self.b.binop(BinOp::Ule, rv, lim);
                self.emit_guard(ok, 5, "unsigned multiplication overflow");
                self.b.jmp(ok_blk);
                self.b.switch_to(ok_blk);
            }
            _ => unreachable!(),
        }
        r
    }

    pub(super) fn emit_checked_inc_dec(
        &mut self,
        cur: ValueId,
        delta: ValueId,
        target_ty: M2TypeId,
        is_inc: bool,
    ) -> ValueId {
        let op = if is_inc { BinOp::Add } else { BinOp::Sub };
        let updated = self.b.binop(op, cur, delta);
        if self.module.runtime_checks {
            let signed_ok64 = |b: &mut SsaBuilder| {
                let (t1, t2) = if is_inc {
                    (
                        b.binop(BinOp::Xor, updated, cur),
                        b.binop(BinOp::Xor, updated, delta),
                    )
                } else {
                    (
                        b.binop(BinOp::Xor, cur, delta),
                        b.binop(BinOp::Xor, cur, updated),
                    )
                };
                let ovf = b.binop(BinOp::And, t1, t2);
                b.binop_imm(BinOp::Ge, ovf, 0)
            };
            match self.int_kind(target_ty) {
                Some((IntWidth::I64, true)) => {
                    let ok = signed_ok64(self.b);
                    self.emit_guard(ok, 5, "integer INC/DEC overflow");
                }
                Some((IntWidth::I64, false)) => {
                    let d_neg = self.b.binop_imm(BinOp::Lt, delta, 0);
                    let cmp = if is_inc {
                        self.b.binop(BinOp::Ult, updated, cur)
                    } else {
                        self.b.binop(BinOp::Ugt, updated, cur)
                    };
                    let ok = self.b.binop(BinOp::Eq, d_neg, cmp);
                    self.emit_guard(ok, 5, "unsigned INC/DEC overflow");
                }
                Some((w, signed)) => {
                    let ok64 = signed_ok64(self.b);
                    self.emit_guard(ok64, 5, "integer INC/DEC overflow");
                    self.emit_checked_narrow_bounds(updated, w, signed, "integer INC/DEC overflow");
                }
                None => {
                    if let Some((lo, hi)) = self.types().ordinal_bounds(target_ty) {
                        let ok64 = signed_ok64(self.b);
                        self.emit_guard(ok64, 1, "ordinal INC/DEC out of range");
                        let diff = self.b.binop_imm(BinOp::Sub, updated, lo as i64);
                        let ok = self.b.binop_imm(BinOp::Ule, diff, (hi - lo) as i64);
                        self.emit_guard(ok, 1, "ordinal INC/DEC out of range");
                    }
                }
            }
            let dst_ty = self.types().resolve_opaque(target_ty);
            if let M2TypeKind::Subrange {
                base, low, high, ..
            } = self.types().get(dst_ty).kind
            {
                let signed = self.types().is_signed_int(base);
                let (ge_op, le_op) = if signed {
                    (BinOp::Ge, BinOp::Le)
                } else {
                    (BinOp::Uge, BinOp::Ule)
                };
                let c1 = self.b.binop_imm(ge_op, updated, low as i64);
                let c2 = self.b.binop_imm(le_op, updated, high as i64);
                let ok = self.b.binop(BinOp::And, c1, c2);
                self.emit_guard(ok, 1, "value out of subrange bounds");
            }
        }
        self.renormalize(updated, target_ty)
    }

    fn emit_checked_int_convert(
        &mut self,
        v: ValueId,
        fw: IntWidth,
        fs: bool,
        tw: IntWidth,
        ts: bool,
    ) {
        match (fs, ts) {
            (true, true) if tw.bytes() < fw.bytes() => {
                self.emit_checked_narrow_bounds(v, tw, true, "integer conversion overflow");
            }
            (false, false) if tw.bytes() < fw.bytes() => {
                self.emit_checked_narrow_bounds(v, tw, false, "unsigned conversion overflow");
            }
            (true, false) => {
                if tw.bytes() >= fw.bytes() {
                    let ok = self.b.binop_imm(BinOp::Ge, v, 0);
                    self.emit_guard(ok, 5, "negative value converted to unsigned integer");
                } else {
                    let (_, _, max) = Self::int_min_max(tw, false);
                    let ok = self.b.binop_imm(BinOp::Ule, v, max as i64);
                    self.emit_guard(ok, 5, "integer conversion overflow");
                }
            }
            (false, true) if tw.bytes() <= fw.bytes() => {
                let (_, max, _) = Self::int_min_max(tw, true);
                let ok = self.b.binop_imm(BinOp::Ule, v, max);
                self.emit_guard(ok, 5, "unsigned value overflows signed integer");
            }
            _ => {}
        }
    }

    pub(super) fn emit_bitcast(
        &mut self,
        inner: &TypedExpr,
        from: M2TypeId,
        to: M2TypeId,
    ) -> ValueId {
        let from_res = self.types().resolve_opaque(from);
        let to_res = self.types().resolve_opaque(to);
        let from_t = self.types().get(from_res);
        let to_t = self.types().get(to_res);
        let slot_sz = from_t.size.max(to_t.size).max(8);
        let slot_al = from_t.align.max(to_t.align).max(8);
        let slot = self
            .b
            .alloc_synthetic_struct(slot_sz as i64, slot_al as i64);
        let addr = self.b.local_addr(slot);
        self.b.mzero(addr, slot_sz as i64, slot_al as u32);
        if self.types().is_aggregate(from_res) || self.types().is_string_lit(from_res) {
            self.emit_store_aggregate(addr, inner);
        } else {
            let v = self.emit_expr(inner);
            let sk = store_kind_for(self.types(), from_res);
            let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                self.b.fp_narrow_to_f32(v)
            } else {
                v
            };
            self.b.store(addr, v, sk);
        }
        let lk = load_kind_for(self.types(), to_res);
        self.b.load(addr, lk)
    }

    pub(super) fn renormalize(&mut self, v: ValueId, ty: M2TypeId) -> ValueId {
        match self.types().load_width(ty) {
            Some((IntWidth::I8, true)) => self.b.extend(v, LoadKind::I8),
            Some((IntWidth::I8, false)) => self.b.binop_imm(BinOp::And, v, 0xFF),
            Some((IntWidth::I16, true)) => self.b.extend(v, LoadKind::I16),
            Some((IntWidth::I16, false)) => self.b.binop_imm(BinOp::And, v, 0xFFFF),
            Some((IntWidth::I32, true)) => self.b.extend(v, LoadKind::I32),
            Some((IntWidth::I32, false)) => self.b.binop_imm(BinOp::And, v, 0xFFFF_FFFF),
            _ => v,
        }
    }
}
