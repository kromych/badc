//! 128-bit integer (`int128` / `uint128`) SSA lowering for C3.
//!
//! Represented in memory as little-endian `{ lo: u64, hi: u64 }` (16 bytes,
//! 16-byte aligned). All arithmetic, bitwise, shift, division, remainder,
//! comparison, and float-conversion operations lower directly to portable SSA
//! instructions so they execute identically under the VM, JIT, and all five
//! native backends without external helper dependencies.

use crate::badc_codegen::ir::{BinOp, FpCastKind, LoadKind, StoreKind, ValueId};
use crate::c3::ast::BinaryOp;
use crate::c3::hir::{TypedExpr, TypedUnaryOp};
use crate::c3::types::TypeId;

use super::stmt::FuncIrGen;

const TWO64_BITS: i64 = (18446744073709551616.0_f64).to_bits() as i64;
const INV_TWO64_BITS: i64 = (1.0_f64 / 18446744073709551616.0_f64).to_bits() as i64;

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn load_i128(&mut self, expr: &TypedExpr) -> (ValueId, ValueId) {
        let addr = self.emit_aggregate_addr(expr);
        if self.terminated {
            return (0, 0);
        }
        self.load_i128_addr(addr)
    }

    pub(crate) fn load_i128_addr(&mut self, addr: ValueId) -> (ValueId, ValueId) {
        let lo = self.b.load(addr, LoadKind::I64);
        let hi_addr = self.b.binop_imm(BinOp::Add, addr, 8);
        let hi = self.b.load(hi_addr, LoadKind::I64);
        (lo, hi)
    }

    pub(crate) fn store_i128(&mut self, dst: ValueId, lo: ValueId, hi: ValueId) {
        self.b.store(dst, lo, StoreKind::I64);
        let hi_addr = self.b.binop_imm(BinOp::Add, dst, 8);
        self.b.store(hi_addr, hi, StoreKind::I64);
    }

    fn emit_i128_neg_pair(&mut self, lo: ValueId, hi: ValueId) -> (ValueId, ValueId) {
        let zero = self.b.imm(0);
        let nlo = self.b.binop(BinOp::Sub, zero, lo);
        let borrow = self.b.binop_imm(BinOp::Ne, lo, 0);
        let t = self.b.binop(BinOp::Sub, zero, hi);
        let nhi = self.b.binop(BinOp::Sub, t, borrow);
        (nlo, nhi)
    }

    fn emit_f64_const(&mut self, bits: i64) -> ValueId {
        let raw = self.b.imm(bits);
        self.b.fp_cast(FpCastKind::BitsFp, raw)
    }

    pub(crate) fn emit_cast_from_i128_to_fp(
        &mut self,
        sub: &TypedExpr,
        from: TypeId,
        to: TypeId,
    ) -> ValueId {
        let (lo, hi) = self.load_i128(sub);
        if self.terminated {
            return 0;
        }
        self.emit_i128_pair_to_fp(lo, hi, from, to)
    }

    pub(crate) fn emit_i128_pair_to_fp(
        &mut self,
        lo: ValueId,
        hi: ValueId,
        from: TypeId,
        to: TypeId,
    ) -> ValueId {
        let unsigned = self.m.typed.types.int_info(from).is_some_and(|(_, s)| !s);
        let dst_fk = self
            .m
            .typed
            .types
            .float_kind(to)
            .unwrap_or(crate::c3::float16::FloatKind::F64);
        if unsigned {
            let z = self.b.imm(0);
            return self.emit_u128_mag_to_fp_exact(lo, hi, z, dst_fk);
        }
        let lo_slot = self.b.alloc_synthetic_local();
        let hi_slot = self.b.alloc_synthetic_local();
        let is_neg = self.b.binop_imm(BinOp::Lt, hi, 0);
        let neg_bb = self.b.new_block();
        let pos_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(is_neg, neg_bb, pos_bb);

        self.b.switch_to(neg_bb);
        let (nlo, nhi) = self.emit_i128_neg_pair(lo, hi);
        self.b.store_local(lo_slot, nlo, StoreKind::I64);
        self.b.store_local(hi_slot, nhi, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(pos_bb);
        self.b.store_local(lo_slot, lo, StoreKind::I64);
        self.b.store_local(hi_slot, hi, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        let mlo = self.b.load_local(lo_slot, LoadKind::I64);
        let mhi = self.b.load_local(hi_slot, LoadKind::I64);
        self.emit_u128_mag_to_fp_exact(mlo, mhi, is_neg, dst_fk)
    }

    pub(crate) fn emit_fp_scalar_to_i128_pair(
        &mut self,
        mut v: ValueId,
        fk: crate::c3::float16::FloatKind,
        to: TypeId,
    ) -> (ValueId, ValueId) {
        if fk.is_half() {
            let f32_v = self.emit_half_to_f32(v, fk.is_bfloat());
            v = self.b.fp_widen_to_f64(f32_v);
        } else if fk == crate::c3::float16::FloatKind::F32 {
            v = self.b.fp_widen_to_f64(v);
        }
        let target_signed = self.m.typed.types.int_info(to).is_some_and(|(_, s)| s);
        if target_signed {
            let lo_slot = self.b.alloc_synthetic_local();
            let hi_slot = self.b.alloc_synthetic_local();
            let zero_f = self.emit_f64_const(0);
            let is_neg = self.b.binop(BinOp::Flt, v, zero_f);
            let neg_bb = self.b.new_block();
            let pos_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(is_neg, neg_bb, pos_bb);

            self.b.switch_to(neg_bb);
            let abs_v = self.b.fneg(v);
            let (ulo, uhi) = self.emit_f64_to_u128_pair(abs_v);
            let (nlo, nhi) = self.emit_i128_neg_pair(ulo, uhi);
            self.b.store_local(lo_slot, nlo, StoreKind::I64);
            self.b.store_local(hi_slot, nhi, StoreKind::I64);
            self.b.jmp(done_bb);

            self.b.switch_to(pos_bb);
            let (plo, phi) = self.emit_f64_to_u128_pair(v);
            self.b.store_local(lo_slot, plo, StoreKind::I64);
            self.b.store_local(hi_slot, phi, StoreKind::I64);
            self.b.jmp(done_bb);

            self.b.switch_to(done_bb);
            (
                self.b.load_local(lo_slot, LoadKind::I64),
                self.b.load_local(hi_slot, LoadKind::I64),
            )
        } else {
            self.emit_f64_to_u128_pair(v)
        }
    }

    pub(crate) fn emit_cast_to_i128(
        &mut self,
        sub: &TypedExpr,
        from: TypeId,
        to: TypeId,
        dst: ValueId,
    ) {
        if self.m.typed.types.is_int128(from) {
            let (lo, hi) = self.load_i128(sub);
            if self.terminated {
                return;
            }
            self.store_i128(dst, lo, hi);
            return;
        }
        if let Some(fk) = self.m.typed.types.float_kind(from) {
            let v = self.emit_scalar_expr(sub);
            if self.terminated {
                return;
            }
            let (lo, hi) = self.emit_fp_scalar_to_i128_pair(v, fk, to);
            self.store_i128(dst, lo, hi);
            return;
        }
        let v = self.emit_scalar_expr(sub);
        if self.terminated {
            return;
        }
        let signed = self.m.typed.types.int_info(from).is_some_and(|(_, s)| s);
        let hi = if signed {
            self.b.binop_imm(BinOp::Shr, v, 63)
        } else {
            self.b.imm(0)
        };
        self.store_i128(dst, v, hi);
    }

    fn emit_f64_to_u128_pair(&mut self, v: ValueId) -> (ValueId, ValueId) {
        let inv_two64 = self.emit_f64_const(INV_TWO64_BITS);
        let two64 = self.emit_f64_const(TWO64_BITS);
        let qf = self.b.binop(BinOp::Fmul, v, inv_two64);
        let hi = self.b.fp_cast(FpCastKind::UFpToInt, qf);
        let hi_f = self.b.fp_cast(FpCastKind::UIntToFp, hi);
        let hi_scaled = self.b.binop(BinOp::Fmul, hi_f, two64);
        let rem = self.b.binop(BinOp::Fsub, v, hi_scaled);
        let lo = self.b.fp_cast(FpCastKind::UFpToInt, rem);
        (lo, hi)
    }

    pub(crate) fn emit_i128_unary_pair(
        &mut self,
        op: TypedUnaryOp,
        lo: ValueId,
        hi: ValueId,
    ) -> (ValueId, ValueId) {
        match op {
            TypedUnaryOp::BitNot => (
                self.b.binop_imm(BinOp::Xor, lo, -1),
                self.b.binop_imm(BinOp::Xor, hi, -1),
            ),
            TypedUnaryOp::Neg => self.emit_i128_neg_pair(lo, hi),
            TypedUnaryOp::LogNot => (lo, hi),
        }
    }

    pub(crate) fn emit_i128_unary(&mut self, op: TypedUnaryOp, sub: &TypedExpr, dst: ValueId) {
        let (lo, hi) = self.load_i128(sub);
        if self.terminated {
            return;
        }
        let (rlo, rhi) = self.emit_i128_unary_pair(op, lo, hi);
        self.store_i128(dst, rlo, rhi);
    }

    pub(crate) fn emit_i128_binop_pair(
        &mut self,
        op: BinaryOp,
        alo: ValueId,
        ahi: ValueId,
        blo: ValueId,
        bhi: ValueId,
        ty: TypeId,
    ) -> (ValueId, ValueId) {
        let unsigned = self.m.typed.types.int_info(ty).is_some_and(|(_, s)| !s);
        match op {
            BinaryOp::Add => {
                let lo = self.b.binop(BinOp::Add, alo, blo);
                let carry = self.b.binop(BinOp::Ult, lo, alo);
                let s = self.b.binop(BinOp::Add, ahi, bhi);
                let hi = self.b.binop(BinOp::Add, s, carry);
                (lo, hi)
            }
            BinaryOp::Sub => {
                let lo = self.b.binop(BinOp::Sub, alo, blo);
                let borrow = self.b.binop(BinOp::Ult, alo, blo);
                let s = self.b.binop(BinOp::Sub, ahi, bhi);
                let hi = self.b.binop(BinOp::Sub, s, borrow);
                (lo, hi)
            }
            BinaryOp::Mul => {
                let lo = self.b.binop(BinOp::Mul, alo, blo);
                let mh = self.b.binop(BinOp::Mulhu, alo, blo);
                let c1 = self.b.binop(BinOp::Mul, alo, bhi);
                let c2 = self.b.binop(BinOp::Mul, ahi, blo);
                let t = self.b.binop(BinOp::Add, mh, c1);
                let hi = self.b.binop(BinOp::Add, t, c2);
                (lo, hi)
            }
            BinaryOp::BitAnd => (
                self.b.binop(BinOp::And, alo, blo),
                self.b.binop(BinOp::And, ahi, bhi),
            ),
            BinaryOp::BitOr => (
                self.b.binop(BinOp::Or, alo, blo),
                self.b.binop(BinOp::Or, ahi, bhi),
            ),
            BinaryOp::BitXor => (
                self.b.binop(BinOp::Xor, alo, blo),
                self.b.binop(BinOp::Xor, ahi, bhi),
            ),
            BinaryOp::Shl => self.emit_i128_shl(alo, ahi, blo),
            BinaryOp::Shr => self.emit_i128_shr(alo, ahi, blo, unsigned),
            BinaryOp::Div => self.emit_i128_divmod(alo, ahi, blo, bhi, unsigned, false),
            BinaryOp::Mod => self.emit_i128_divmod(alo, ahi, blo, bhi, unsigned, true),
            _ => (alo, ahi),
        }
    }

    pub(crate) fn emit_i128_binop(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        ty: TypeId,
        dst: ValueId,
    ) {
        let (alo, ahi) = self.load_i128(lhs);
        if self.terminated {
            return;
        }
        let (blo, bhi) = if self.m.typed.types.is_int128(rhs.ty) {
            let p = self.load_i128(rhs);
            if self.terminated {
                return;
            }
            p
        } else {
            let rv = self.emit_scalar_expr(rhs);
            if self.terminated {
                return;
            }
            let zero = self.b.imm(0);
            (rv, zero)
        };
        let (rlo, rhi) = self.emit_i128_binop_pair(op, alo, ahi, blo, bhi, ty);
        self.store_i128(dst, rlo, rhi);
    }

    fn emit_i128_shl(&mut self, alo: ValueId, ahi: ValueId, shift: ValueId) -> (ValueId, ValueId) {
        let sh = self.b.binop_imm(BinOp::And, shift, 127);
        let lo_slot = self.b.alloc_synthetic_local();
        let hi_slot = self.b.alloc_synthetic_local();

        let is_zero = self.b.binop_imm(BinOp::Eq, sh, 0);
        let z_bb = self.b.new_block();
        let nz_bb = self.b.new_block();
        let lt64_bb = self.b.new_block();
        let ge64_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        self.b.branch_nonzero(is_zero, z_bb, nz_bb);

        self.b.switch_to(z_bb);
        self.b.store_local(lo_slot, alo, StoreKind::I64);
        self.b.store_local(hi_slot, ahi, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(nz_bb);
        let lt64 = self.b.binop_imm(BinOp::Ult, sh, 64);
        self.b.branch_nonzero(lt64, lt64_bb, ge64_bb);

        self.b.switch_to(lt64_bb);
        let nlo = self.b.binop(BinOp::Shl, alo, sh);
        let c64 = self.b.imm(64);
        let inv = self.b.binop(BinOp::Sub, c64, sh);
        let carry = self.b.binop(BinOp::Shru, alo, inv);
        let hi_sh = self.b.binop(BinOp::Shl, ahi, sh);
        let nhi = self.b.binop(BinOp::Or, hi_sh, carry);
        self.b.store_local(lo_slot, nlo, StoreKind::I64);
        self.b.store_local(hi_slot, nhi, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(ge64_bb);
        let zero = self.b.imm(0);
        let sub64 = self.b.binop_imm(BinOp::Sub, sh, 64);
        let hi2 = self.b.binop(BinOp::Shl, alo, sub64);
        self.b.store_local(lo_slot, zero, StoreKind::I64);
        self.b.store_local(hi_slot, hi2, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        (
            self.b.load_local(lo_slot, LoadKind::I64),
            self.b.load_local(hi_slot, LoadKind::I64),
        )
    }

    fn emit_i128_shr(
        &mut self,
        alo: ValueId,
        ahi: ValueId,
        shift: ValueId,
        unsigned: bool,
    ) -> (ValueId, ValueId) {
        let sh = self.b.binop_imm(BinOp::And, shift, 127);
        let lo_slot = self.b.alloc_synthetic_local();
        let hi_slot = self.b.alloc_synthetic_local();
        let hi_op = if unsigned { BinOp::Shru } else { BinOp::Shr };

        let is_zero = self.b.binop_imm(BinOp::Eq, sh, 0);
        let z_bb = self.b.new_block();
        let nz_bb = self.b.new_block();
        let lt64_bb = self.b.new_block();
        let ge64_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        self.b.branch_nonzero(is_zero, z_bb, nz_bb);

        self.b.switch_to(z_bb);
        self.b.store_local(lo_slot, alo, StoreKind::I64);
        self.b.store_local(hi_slot, ahi, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(nz_bb);
        let lt64 = self.b.binop_imm(BinOp::Ult, sh, 64);
        self.b.branch_nonzero(lt64, lt64_bb, ge64_bb);

        self.b.switch_to(lt64_bb);
        let lo_sh = self.b.binop(BinOp::Shru, alo, sh);
        let c64 = self.b.imm(64);
        let inv = self.b.binop(BinOp::Sub, c64, sh);
        let carry = self.b.binop(BinOp::Shl, ahi, inv);
        let nlo = self.b.binop(BinOp::Or, lo_sh, carry);
        let nhi = self.b.binop(hi_op, ahi, sh);
        self.b.store_local(lo_slot, nlo, StoreKind::I64);
        self.b.store_local(hi_slot, nhi, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(ge64_bb);
        let sub64 = self.b.binop_imm(BinOp::Sub, sh, 64);
        let lo2 = self.b.binop(hi_op, ahi, sub64);
        let hi2 = if unsigned {
            self.b.imm(0)
        } else {
            self.b.binop_imm(BinOp::Shr, ahi, 63)
        };
        self.b.store_local(lo_slot, lo2, StoreKind::I64);
        self.b.store_local(hi_slot, hi2, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        (
            self.b.load_local(lo_slot, LoadKind::I64),
            self.b.load_local(hi_slot, LoadKind::I64),
        )
    }

    fn emit_i128_divmod(
        &mut self,
        alo: ValueId,
        ahi: ValueId,
        blo: ValueId,
        bhi: ValueId,
        unsigned: bool,
        want_rem: bool,
    ) -> (ValueId, ValueId) {
        let a_lo_slot = self.b.alloc_synthetic_local();
        let a_hi_slot = self.b.alloc_synthetic_local();
        let b_lo_slot = self.b.alloc_synthetic_local();
        let b_hi_slot = self.b.alloc_synthetic_local();
        self.b.store_local(a_lo_slot, alo, StoreKind::I64);
        self.b.store_local(a_hi_slot, ahi, StoreKind::I64);
        self.b.store_local(b_lo_slot, blo, StoreKind::I64);
        self.b.store_local(b_hi_slot, bhi, StoreKind::I64);

        let neg_result_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(neg_result_slot, zero, StoreKind::I64);

        if !unsigned {
            let a_neg = self.b.binop_imm(BinOp::Lt, ahi, 0);
            let b_neg = self.b.binop_imm(BinOp::Lt, bhi, 0);
            let want_neg = if want_rem {
                a_neg
            } else {
                self.b.binop(BinOp::Xor, a_neg, b_neg)
            };
            self.b
                .store_local(neg_result_slot, want_neg, StoreKind::I64);

            // |a|
            let aneg_bb = self.b.new_block();
            let aok_bb = self.b.new_block();
            self.b.branch_nonzero(a_neg, aneg_bb, aok_bb);
            self.b.switch_to(aneg_bb);
            let (nalo, nahi) = self.emit_i128_neg_pair(alo, ahi);
            self.b.store_local(a_lo_slot, nalo, StoreKind::I64);
            self.b.store_local(a_hi_slot, nahi, StoreKind::I64);
            self.b.jmp(aok_bb);
            self.b.switch_to(aok_bb);

            // |b|
            let bneg_bb = self.b.new_block();
            let bok_bb = self.b.new_block();
            self.b.branch_nonzero(b_neg, bneg_bb, bok_bb);
            self.b.switch_to(bneg_bb);
            let (nblo, nbhi) = self.emit_i128_neg_pair(blo, bhi);
            self.b.store_local(b_lo_slot, nblo, StoreKind::I64);
            self.b.store_local(b_hi_slot, nbhi, StoreKind::I64);
            self.b.jmp(bok_bb);
            self.b.switch_to(bok_bb);
        }

        // Binary restoring long division over 128 bits.
        let q_lo_slot = self.b.alloc_synthetic_local();
        let q_hi_slot = self.b.alloc_synthetic_local();
        let r_lo_slot = self.b.alloc_synthetic_local();
        let r_hi_slot = self.b.alloc_synthetic_local();
        let i_slot = self.b.alloc_synthetic_local();
        let z0 = self.b.imm(0);
        let c128 = self.b.imm(128);
        self.b.store_local(q_lo_slot, z0, StoreKind::I64);
        self.b.store_local(q_hi_slot, z0, StoreKind::I64);
        self.b.store_local(r_lo_slot, z0, StoreKind::I64);
        self.b.store_local(r_hi_slot, z0, StoreKind::I64);
        self.b.store_local(i_slot, c128, StoreKind::I64);

        let cond_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let sub_bb = self.b.new_block();
        let next_bb = self.b.new_block();
        let after_bb = self.b.new_block();

        self.b.jmp(cond_bb);
        self.b.switch_to(cond_bb);
        let iv = self.b.load_local(i_slot, LoadKind::I64);
        let keep = self.b.binop_imm(BinOp::Gt, iv, 0);
        self.b.branch_nonzero(keep, body_bb, after_bb);

        self.b.switch_to(body_bb);
        // Shift `(r, a)` left by 1: top bit of `a` enters low bit of `r`.
        let cur_alo = self.b.load_local(a_lo_slot, LoadKind::I64);
        let cur_ahi = self.b.load_local(a_hi_slot, LoadKind::I64);
        let top_a = self.b.binop_imm(BinOp::Shru, cur_ahi, 63);
        let mid_a = self.b.binop_imm(BinOp::Shru, cur_alo, 63);
        let next_alo = self.b.binop_imm(BinOp::Shl, cur_alo, 1);
        let ahi_sh = self.b.binop_imm(BinOp::Shl, cur_ahi, 1);
        let next_ahi = self.b.binop(BinOp::Or, ahi_sh, mid_a);
        self.b.store_local(a_lo_slot, next_alo, StoreKind::I64);
        self.b.store_local(a_hi_slot, next_ahi, StoreKind::I64);

        let cur_rlo = self.b.load_local(r_lo_slot, LoadKind::I64);
        let cur_rhi = self.b.load_local(r_hi_slot, LoadKind::I64);
        let mid_r = self.b.binop_imm(BinOp::Shru, cur_rlo, 63);
        let rlo_sh = self.b.binop_imm(BinOp::Shl, cur_rlo, 1);
        let next_rlo = self.b.binop(BinOp::Or, rlo_sh, top_a);
        let rhi_sh = self.b.binop_imm(BinOp::Shl, cur_rhi, 1);
        let next_rhi = self.b.binop(BinOp::Or, rhi_sh, mid_r);
        self.b.store_local(r_lo_slot, next_rlo, StoreKind::I64);
        self.b.store_local(r_hi_slot, next_rhi, StoreKind::I64);

        // Shift `q` left by 1.
        let cur_qlo = self.b.load_local(q_lo_slot, LoadKind::I64);
        let cur_qhi = self.b.load_local(q_hi_slot, LoadKind::I64);
        let mid_q = self.b.binop_imm(BinOp::Shru, cur_qlo, 63);
        let next_qlo = self.b.binop_imm(BinOp::Shl, cur_qlo, 1);
        let qhi_sh = self.b.binop_imm(BinOp::Shl, cur_qhi, 1);
        let next_qhi = self.b.binop(BinOp::Or, qhi_sh, mid_q);
        self.b.store_local(q_lo_slot, next_qlo, StoreKind::I64);
        self.b.store_local(q_hi_slot, next_qhi, StoreKind::I64);

        // Check `r >= b` (unsigned 128-bit compare).
        let div_lo = self.b.load_local(b_lo_slot, LoadKind::I64);
        let div_hi = self.b.load_local(b_hi_slot, LoadKind::I64);
        let hi_gt = self.b.binop(BinOp::Ugt, next_rhi, div_hi);
        let hi_eq = self.b.binop(BinOp::Eq, next_rhi, div_hi);
        let lo_ge = self.b.binop(BinOp::Uge, next_rlo, div_lo);
        let eq_ge = self.b.binop(BinOp::And, hi_eq, lo_ge);
        let ge = self.b.binop(BinOp::Or, hi_gt, eq_ge);
        self.b.branch_nonzero(ge, sub_bb, next_bb);

        self.b.switch_to(sub_bb);
        let srlo = self.b.load_local(r_lo_slot, LoadKind::I64);
        let srhi = self.b.load_local(r_hi_slot, LoadKind::I64);
        let sblo = self.b.load_local(b_lo_slot, LoadKind::I64);
        let sbhi = self.b.load_local(b_hi_slot, LoadKind::I64);
        let sub_lo = self.b.binop(BinOp::Sub, srlo, sblo);
        let borrow = self.b.binop(BinOp::Ult, srlo, sblo);
        let sub_hi1 = self.b.binop(BinOp::Sub, srhi, sbhi);
        let sub_hi = self.b.binop(BinOp::Sub, sub_hi1, borrow);
        self.b.store_local(r_lo_slot, sub_lo, StoreKind::I64);
        self.b.store_local(r_hi_slot, sub_hi, StoreKind::I64);
        let sqlo = self.b.load_local(q_lo_slot, LoadKind::I64);
        let sqlo1 = self.b.binop_imm(BinOp::Or, sqlo, 1);
        self.b.store_local(q_lo_slot, sqlo1, StoreKind::I64);
        self.b.jmp(next_bb);

        self.b.switch_to(next_bb);
        let iv2 = self.b.load_local(i_slot, LoadKind::I64);
        let iv_dec = self.b.binop_imm(BinOp::Sub, iv2, 1);
        self.b.store_local(i_slot, iv_dec, StoreKind::I64);
        self.b.jmp(cond_bb);

        self.b.switch_to(after_bb);
        let (res_lo_slot, res_hi_slot) = if want_rem {
            (r_lo_slot, r_hi_slot)
        } else {
            (q_lo_slot, q_hi_slot)
        };
        if !unsigned {
            let want_neg = self.b.load_local(neg_result_slot, LoadKind::I64);
            let rneg_bb = self.b.new_block();
            let rok_bb = self.b.new_block();
            self.b.branch_nonzero(want_neg, rneg_bb, rok_bb);
            self.b.switch_to(rneg_bb);
            let rlo = self.b.load_local(res_lo_slot, LoadKind::I64);
            let rhi = self.b.load_local(res_hi_slot, LoadKind::I64);
            let (nlo, nhi) = self.emit_i128_neg_pair(rlo, rhi);
            self.b.store_local(res_lo_slot, nlo, StoreKind::I64);
            self.b.store_local(res_hi_slot, nhi, StoreKind::I64);
            self.b.jmp(rok_bb);
            self.b.switch_to(rok_bb);
        }
        (
            self.b.load_local(res_lo_slot, LoadKind::I64),
            self.b.load_local(res_hi_slot, LoadKind::I64),
        )
    }

    pub(crate) fn emit_i128_cmp(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
    ) -> ValueId {
        let (alo, ahi) = self.load_i128(lhs);
        if self.terminated {
            return 0;
        }
        let (blo, bhi) = self.load_i128(rhs);
        if self.terminated {
            return 0;
        }
        let unsigned = self.m.typed.types.int_info(lhs.ty).is_some_and(|(_, s)| !s);
        self.emit_i128_cmp_pairs(op, alo, ahi, blo, bhi, unsigned)
    }

    pub(crate) fn emit_i128_cmp_addrs(
        &mut self,
        op: BinaryOp,
        a_addr: ValueId,
        b_addr: ValueId,
        ty: TypeId,
    ) -> ValueId {
        let alo = self.b.load(a_addr, LoadKind::I64);
        let ahi_a = self.b.binop_imm(BinOp::Add, a_addr, 8);
        let ahi = self.b.load(ahi_a, LoadKind::I64);
        let blo = self.b.load(b_addr, LoadKind::I64);
        let bhi_a = self.b.binop_imm(BinOp::Add, b_addr, 8);
        let bhi = self.b.load(bhi_a, LoadKind::I64);
        let unsigned = self.m.typed.types.int_info(ty).is_some_and(|(_, s)| !s);
        self.emit_i128_cmp_pairs(op, alo, ahi, blo, bhi, unsigned)
    }

    fn emit_i128_cmp_pairs(
        &mut self,
        op: BinaryOp,
        alo: ValueId,
        ahi: ValueId,
        blo: ValueId,
        bhi: ValueId,
        unsigned: bool,
    ) -> ValueId {
        let hi_eq = self.b.binop(BinOp::Eq, ahi, bhi);
        match op {
            BinaryOp::Eq => {
                let lo_eq = self.b.binop(BinOp::Eq, alo, blo);
                self.b.binop(BinOp::And, hi_eq, lo_eq)
            }
            BinaryOp::Ne => {
                let hi_ne = self.b.binop(BinOp::Ne, ahi, bhi);
                let lo_ne = self.b.binop(BinOp::Ne, alo, blo);
                self.b.binop(BinOp::Or, hi_ne, lo_ne)
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                let (hi_strict, lo_op) = match (op, unsigned) {
                    (BinaryOp::Lt, true) => (BinOp::Ult, BinOp::Ult),
                    (BinaryOp::Lt, false) => (BinOp::Lt, BinOp::Ult),
                    (BinaryOp::Le, true) => (BinOp::Ult, BinOp::Ule),
                    (BinaryOp::Le, false) => (BinOp::Lt, BinOp::Ule),
                    (BinaryOp::Gt, true) => (BinOp::Ugt, BinOp::Ugt),
                    (BinaryOp::Gt, false) => (BinOp::Gt, BinOp::Ugt),
                    (BinaryOp::Ge, true) => (BinOp::Ugt, BinOp::Uge),
                    (BinaryOp::Ge, false) => (BinOp::Gt, BinOp::Uge),
                    _ => unreachable!(),
                };
                let c_hi = self.b.binop(hi_strict, ahi, bhi);
                let c_lo = self.b.binop(lo_op, alo, blo);
                let eq_lo = self.b.binop(BinOp::And, hi_eq, c_lo);
                self.b.binop(BinOp::Or, c_hi, eq_lo)
            }
            _ => self.b.imm(0),
        }
    }

    pub(crate) fn emit_i128_inc_dec(
        &mut self,
        target: &TypedExpr,
        delta: i64,
        is_post: bool,
        dst: ValueId,
    ) {
        let addr = self.emit_lvalue_addr(target);
        if self.terminated {
            return;
        }
        let olo = self.b.load(addr, LoadKind::I64);
        let hi_addr = self.b.binop_imm(BinOp::Add, addr, 8);
        let ohi = self.b.load(hi_addr, LoadKind::I64);
        let (nlo, nhi) = if delta >= 0 {
            let one = self.b.imm(delta);
            let s = self.b.binop(BinOp::Add, olo, one);
            let carry = self.b.binop(BinOp::Ult, s, olo);
            (s, self.b.binop(BinOp::Add, ohi, carry))
        } else {
            let one = self.b.imm(-delta);
            let borrow = self.b.binop(BinOp::Ult, olo, one);
            let s = self.b.binop(BinOp::Sub, olo, one);
            (s, self.b.binop(BinOp::Sub, ohi, borrow))
        };
        self.b.store(addr, nlo, StoreKind::I64);
        self.b.store(hi_addr, nhi, StoreKind::I64);
        let (rlo, rhi) = if is_post { (olo, ohi) } else { (nlo, nhi) };
        self.b.store(dst, rlo, StoreKind::I64);
        let dhi = self.b.binop_imm(BinOp::Add, dst, 8);
        self.b.store(dhi, rhi, StoreKind::I64);
    }
}
