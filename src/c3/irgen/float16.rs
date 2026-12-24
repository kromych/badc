//! SSA lowering helpers for IEEE-754 half-precision floats (`float16`, `bfloat`)
//! and exact sticky-bit integer-to-float conversions (`i64`/`u64`/`i128`/`u128` ->
//! `f16`/`bf16`/`f32`/`f64`) with zero double-rounding.

use crate::badc_codegen::ir::{BinOp, BitCountOp, FpCastKind, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::ssa::float_bits::BinFormat;
use crate::c3::float16::FloatKind;
use crate::c3::types::TypeId;

use super::stmt::FuncIrGen;

fn half_format(is_bfloat: bool) -> BinFormat {
    if is_bfloat {
        BinFormat::BF16
    } else {
        BinFormat::F16
    }
}

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn emit_u32_bits_to_f32(&mut self, bits32: ValueId) -> ValueId {
        let slot = self.b.alloc_synthetic_local();
        self.b.store_local(slot, bits32, StoreKind::I32);
        let out = self.b.load_local(slot, LoadKind::F32);
        self.b.mark_f32(out)
    }

    pub(crate) fn emit_f32_to_u32_bits(&mut self, f: ValueId) -> ValueId {
        let slot = self.b.alloc_synthetic_local();
        self.b.store_local(slot, f, StoreKind::F32);
        self.b.load_local(slot, LoadKind::U32)
    }

    pub(crate) fn emit_half_to_f32(&mut self, v: ValueId, is_bfloat: bool) -> ValueId {
        let bits = self.b.widen_half_bits(v, half_format(is_bfloat));
        self.emit_u32_bits_to_f32(bits)
    }

    pub(crate) fn emit_f32_to_half(&mut self, v: ValueId, is_bfloat: bool) -> ValueId {
        let bits = self.emit_f32_to_u32_bits(v);
        self.b
            .narrow_float_bits(bits, BinFormat::F32, half_format(is_bfloat))
    }

    pub(crate) fn emit_f64_to_half(&mut self, d: ValueId, is_bfloat: bool) -> ValueId {
        let bits = self.b.fp_cast(FpCastKind::FpBits, d);
        self.b
            .narrow_float_bits(bits, BinFormat::F64, half_format(is_bfloat))
    }

    /// Pack a normalized non-zero 64-bit integer `top` (MSB at bit 63, with any shifted-out
    /// lower bits OR'd into bit 0 as sticky) with unbiased exponent `msb` and `sign_bit` (0/1)
    /// into exact IEEE-754 `f16`/`bf16`/`f32`/`f64` with round-to-nearest-even.
    fn emit_u64_norm_to_fp(
        &mut self,
        top: ValueId,
        msb: ValueId,
        sign_bit: ValueId,
        dst_fk: FloatKind,
    ) -> ValueId {
        let (exp_bits, mant_bits, bias): (i64, i64, i64) = match dst_fk {
            FloatKind::F16 => (5, 10, 15),
            FloatKind::Bf16 => (8, 7, 127),
            FloatKind::F32 => (8, 23, 127),
            FloatKind::F64 => (11, 52, 1023),
        };
        let drop = 63 - mant_bits;
        let max_exp = (1i64 << exp_bits) - 1;
        let mant_mask = (1i64 << mant_bits) - 1;
        let rem_mask = (1i64 << drop) - 1;
        let half = 1i64 << (drop - 1);

        let q = self.b.binop_imm(BinOp::Shru, top, drop);
        let rem = self.b.binop_imm(BinOp::And, top, rem_mask);
        let gt = self.b.binop_imm(BinOp::Ugt, rem, half);
        let eq = self.b.binop_imm(BinOp::Eq, rem, half);
        let odd = self.b.binop_imm(BinOp::And, q, 1);
        let eq_odd = self.b.binop(BinOp::And, eq, odd);
        let rup = self.b.binop(BinOp::Or, gt, eq_odd);

        let exp = self.b.binop_imm(BinOp::Add, msb, bias);
        let exp_sh = self.b.binop_imm(BinOp::Shl, exp, mant_bits);
        let frac = self.b.binop_imm(BinOp::And, q, mant_mask);
        let packed = self.b.binop(BinOp::Or, exp_sh, frac);
        let rounded = self.b.binop(BinOp::Add, packed, rup);

        let inf_mag = max_exp << mant_bits;
        let is_ovf = self.b.binop_imm(BinOp::Uge, rounded, inf_mag);
        let inf_val = self.b.imm(inf_mag);
        let mag_bits = self.emit_select_val(is_ovf, inf_val, rounded, TypeId::ULONG);

        let sign_sh = self.b.binop_imm(BinOp::Shl, sign_bit, exp_bits + mant_bits);
        let raw_bits = self.b.binop(BinOp::Or, sign_sh, mag_bits);

        match dst_fk {
            FloatKind::F64 => self.b.fp_cast(FpCastKind::BitsFp, raw_bits),
            FloatKind::F32 => self.emit_u32_bits_to_f32(raw_bits),
            FloatKind::F16 | FloatKind::Bf16 => self.b.binop_imm(BinOp::And, raw_bits, 0xffff),
        }
    }

    /// Exact conversion of a 64-bit (or narrower, already extended) integer to any IEEE-754
    /// float format (`f16`, `bf16`, `f32`, `f64`) with zero double-rounding.
    pub(crate) fn emit_int64_to_fp_exact(
        &mut self,
        v: ValueId,
        is_signed: bool,
        dst_fk: FloatKind,
    ) -> ValueId {
        let out_ty = match dst_fk {
            FloatKind::F64 => TypeId::DOUBLE,
            FloatKind::F32 => TypeId::FLOAT,
            FloatKind::F16 => TypeId::FLOAT16,
            FloatKind::Bf16 => TypeId::BFLOAT,
        };
        let out_slot = self.b.alloc_synthetic_local();
        let sk = super::store_kind_for(&self.m.typed.types, out_ty);
        let lk = super::load_kind_for(&self.m.typed.types, out_ty);

        let zero_bb = self.b.new_block();
        let nz_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        let is_zero = self.b.binop_imm(BinOp::Eq, v, 0);
        self.b.branch_nonzero(is_zero, zero_bb, nz_bb);

        self.b.switch_to(zero_bb);
        let zv = self.emit_zero_scalar(out_ty);
        self.b.store_local(out_slot, zv, sk);
        self.b.jmp(done_bb);

        self.b.switch_to(nz_bb);
        let (mag, sign_bit) = if is_signed {
            let is_neg = self.b.binop_imm(BinOp::Lt, v, 0);
            let zero = self.b.imm(0);
            let neg_v = self.b.binop(BinOp::Sub, zero, v);
            let mag = self.emit_select_val(is_neg, neg_v, v, TypeId::ULONG);
            (mag, is_neg)
        } else {
            (v, self.b.imm(0))
        };
        let lz = self.b.bit_count(BitCountOp::Clz, mag, 8);
        let top = self.b.binop(BinOp::Shl, mag, lz);
        let c63 = self.b.imm(63);
        let msb = self.b.binop(BinOp::Sub, c63, lz);
        let fp = self.emit_u64_norm_to_fp(top, msb, sign_bit, dst_fk);
        self.b.store_local(out_slot, fp, sk);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        let res = self.b.load_local(out_slot, lk);
        if dst_fk == FloatKind::F32 {
            self.b.mark_f32(res)
        } else {
            res
        }
    }

    /// Exact conversion of a 128-bit unsigned magnitude `(lo, hi)` with `sign_bit` (0 or 1)
    /// to any IEEE-754 float format (`f16`, `bf16`, `f32`, `f64`) with zero double-rounding.
    pub(crate) fn emit_u128_mag_to_fp_exact(
        &mut self,
        lo: ValueId,
        hi: ValueId,
        sign_bit: ValueId,
        dst_fk: FloatKind,
    ) -> ValueId {
        let out_ty = match dst_fk {
            FloatKind::F64 => TypeId::DOUBLE,
            FloatKind::F32 => TypeId::FLOAT,
            FloatKind::F16 => TypeId::FLOAT16,
            FloatKind::Bf16 => TypeId::BFLOAT,
        };
        let out_slot = self.b.alloc_synthetic_local();
        let top_slot = self.b.alloc_synthetic_local();
        let msb_slot = self.b.alloc_synthetic_local();
        let sk = super::store_kind_for(&self.m.typed.types, out_ty);
        let lk = super::load_kind_for(&self.m.typed.types, out_ty);

        let hi_zero_bb = self.b.new_block();
        let lo_zero_bb = self.b.new_block();
        let lo_nz_bb = self.b.new_block();
        let hi_nz_bb = self.b.new_block();
        let lz0_bb = self.b.new_block();
        let lz_pos_bb = self.b.new_block();
        let pack_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        let hi_is_z = self.b.binop_imm(BinOp::Eq, hi, 0);
        self.b.branch_nonzero(hi_is_z, hi_zero_bb, hi_nz_bb);

        self.b.switch_to(hi_zero_bb);
        let lo_is_z = self.b.binop_imm(BinOp::Eq, lo, 0);
        self.b.branch_nonzero(lo_is_z, lo_zero_bb, lo_nz_bb);

        self.b.switch_to(lo_zero_bb);
        let zv = self.emit_zero_scalar(out_ty);
        self.b.store_local(out_slot, zv, sk);
        self.b.jmp(done_bb);

        self.b.switch_to(lo_nz_bb);
        let lz_lo = self.b.bit_count(BitCountOp::Clz, lo, 8);
        let top_lo = self.b.binop(BinOp::Shl, lo, lz_lo);
        let c63 = self.b.imm(63);
        let msb_lo = self.b.binop(BinOp::Sub, c63, lz_lo);
        self.b.store_local(top_slot, top_lo, StoreKind::I64);
        self.b.store_local(msb_slot, msb_lo, StoreKind::I64);
        self.b.jmp(pack_bb);

        self.b.switch_to(hi_nz_bb);
        let lz_hi = self.b.bit_count(BitCountOp::Clz, hi, 8);
        let c127 = self.b.imm(127);
        let msb_hi = self.b.binop(BinOp::Sub, c127, lz_hi);
        self.b.store_local(msb_slot, msb_hi, StoreKind::I64);
        let lz_is_z = self.b.binop_imm(BinOp::Eq, lz_hi, 0);
        self.b.branch_nonzero(lz_is_z, lz0_bb, lz_pos_bb);

        self.b.switch_to(lz0_bb);
        let sticky0 = self.b.binop_imm(BinOp::Ne, lo, 0);
        let top0 = self.b.binop(BinOp::Or, hi, sticky0);
        self.b.store_local(top_slot, top0, StoreKind::I64);
        self.b.jmp(pack_bb);

        self.b.switch_to(lz_pos_bb);
        let hi_sh = self.b.binop(BinOp::Shl, hi, lz_hi);
        let c64 = self.b.imm(64);
        let rsh = self.b.binop(BinOp::Sub, c64, lz_hi);
        let lo_hi = self.b.binop(BinOp::Shru, lo, rsh);
        let lo_rem = self.b.binop(BinOp::Shl, lo, lz_hi);
        let sticky_p = self.b.binop_imm(BinOp::Ne, lo_rem, 0);
        let top_p = self.b.binop(BinOp::Or, hi_sh, lo_hi);
        let top_p = self.b.binop(BinOp::Or, top_p, sticky_p);
        self.b.store_local(top_slot, top_p, StoreKind::I64);
        self.b.jmp(pack_bb);

        self.b.switch_to(pack_bb);
        let top_v = self.b.load_local(top_slot, LoadKind::I64);
        let msb_v = self.b.load_local(msb_slot, LoadKind::I64);
        let fp = self.emit_u64_norm_to_fp(top_v, msb_v, sign_bit, dst_fk);
        self.b.store_local(out_slot, fp, sk);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        let res = self.b.load_local(out_slot, lk);
        if dst_fk == FloatKind::F32 {
            self.b.mark_f32(res)
        } else {
            res
        }
    }
}
