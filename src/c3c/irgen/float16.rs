//! SSA lowering helpers for IEEE-754 half-precision floats (`float16`, `bfloat`)
//! and exact sticky-bit integer-to-float conversions (`i64`/`u64`/`i128`/`u128` ->
//! `f16`/`bf16`/`f32`/`f64`) with zero double-rounding.

use crate::c3c::float16::FloatKind;
use crate::c3c::types::TypeId;
use crate::c5::ir::{BinOp, BitCountOp, FpCastKind, LoadKind, StoreKind, ValueId};

use super::stmt::FuncIrGen;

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

    /// Losslessly convert a 16-bit `float16` or `bfloat` (stored as low 16 bits in an integer reg)
    /// to an IEEE-754 `f32` SSA value.
    pub(crate) fn emit_half_to_f32(&mut self, v: ValueId, is_bfloat: bool) -> ValueId {
        if is_bfloat {
            let bits32 = self.b.binop_imm(BinOp::Shl, v, 16);
            return self.emit_u32_bits_to_f32(bits32);
        }
        // IEEE-754 binary16 -> binary32.
        let sign = self.b.binop_imm(BinOp::Shru, v, 15);
        let sign = self.b.binop_imm(BinOp::And, sign, 1);
        let sign32 = self.b.binop_imm(BinOp::Shl, sign, 31);
        let exp = self.b.binop_imm(BinOp::Shru, v, 10);
        let exp = self.b.binop_imm(BinOp::And, exp, 0x1f);
        let mant = self.b.binop_imm(BinOp::And, v, 0x3ff);

        let out_slot = self.b.alloc_synthetic_local();
        let zero_exp_bb = self.b.new_block();
        let sub_bb = self.b.new_block();
        let zero_val_bb = self.b.new_block();
        let nz_exp_bb = self.b.new_block();
        let inf_nan_bb = self.b.new_block();
        let norm_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        let is_exp0 = self.b.binop_imm(BinOp::Eq, exp, 0);
        self.b.branch_nonzero(is_exp0, zero_exp_bb, nz_exp_bb);

        self.b.switch_to(zero_exp_bb);
        let is_m0 = self.b.binop_imm(BinOp::Eq, mant, 0);
        self.b.branch_nonzero(is_m0, zero_val_bb, sub_bb);

        self.b.switch_to(zero_val_bb);
        self.b.store_local(out_slot, sign32, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(sub_bb);
        // `mant` is in 1..=1023, so 64-bit CLZ is in 54..=63; `shift = lz - 53` is 1..=10.
        let lz = self.b.bit_count(BitCountOp::Clz, mant, 8);
        let shift = self.b.binop_imm(BinOp::Sub, lz, 53);
        let shifted = self.b.binop(BinOp::Shl, mant, shift);
        let norm_m = self.b.binop_imm(BinOp::And, shifted, 0x3ff);
        let c113 = self.b.imm(113);
        let f32_exp = self.b.binop(BinOp::Sub, c113, shift);
        let exp_p = self.b.binop_imm(BinOp::Shl, f32_exp, 23);
        let mant_p = self.b.binop_imm(BinOp::Shl, norm_m, 13);
        let sub_bits = self.b.binop(BinOp::Or, sign32, exp_p);
        let sub_bits = self.b.binop(BinOp::Or, sub_bits, mant_p);
        self.b.store_local(out_slot, sub_bits, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(nz_exp_bb);
        let is_inf = self.b.binop_imm(BinOp::Eq, exp, 31);
        self.b.branch_nonzero(is_inf, inf_nan_bb, norm_bb);

        self.b.switch_to(inf_nan_bb);
        let is_nan = self.b.binop_imm(BinOp::Ne, mant, 0);
        let qbit = self.b.binop_imm(BinOp::Shl, is_nan, 22);
        let mant_p = self.b.binop_imm(BinOp::Shl, mant, 13);
        let base_inf = self.b.binop_imm(BinOp::Or, sign32, 0x7f80_0000);
        let inf_bits = self.b.binop(BinOp::Or, base_inf, qbit);
        let inf_bits = self.b.binop(BinOp::Or, inf_bits, mant_p);
        self.b.store_local(out_slot, inf_bits, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(norm_bb);
        let f32_exp = self.b.binop_imm(BinOp::Add, exp, 112);
        let exp_p = self.b.binop_imm(BinOp::Shl, f32_exp, 23);
        let mant_p = self.b.binop_imm(BinOp::Shl, mant, 13);
        let norm_bits = self.b.binop(BinOp::Or, sign32, exp_p);
        let norm_bits = self.b.binop(BinOp::Or, norm_bits, mant_p);
        self.b.store_local(out_slot, norm_bits, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        let bits32 = self.b.load_local(out_slot, LoadKind::U32);
        self.emit_u32_bits_to_f32(bits32)
    }

    /// Convert an IEEE-754 `f32` to `float16` or `bfloat` (16-bit integer bits) using
    /// exact round-to-nearest-even.
    pub(crate) fn emit_f32_to_half(&mut self, v: ValueId, is_bfloat: bool) -> ValueId {
        if is_bfloat {
            let bits = self.emit_f32_to_u32_bits(v);
            let abs = self.b.binop_imm(BinOp::And, bits, 0x7fff_ffff);
            let is_nan = self.b.binop_imm(BinOp::Ugt, abs, 0x7f80_0000);
            let hi = self.b.binop_imm(BinOp::Shru, bits, 16);
            let qnan = self.b.binop_imm(BinOp::Or, hi, 0x0040);
            let qnan = self.b.binop_imm(BinOp::And, qnan, 0xffff);
            let lsb = self.b.binop_imm(BinOp::And, hi, 1);
            let bias = self.b.binop_imm(BinOp::Add, lsb, 0x7fff);
            let sum = self.b.binop(BinOp::Add, bits, bias);
            let rounded = self.b.binop_imm(BinOp::Shru, sum, 16);
            let rounded = self.b.binop_imm(BinOp::And, rounded, 0xffff);
            return self.emit_select_val(is_nan, qnan, rounded, TypeId::USHORT);
        }
        // `f32 -> f64` is lossless, so `f64 -> f16` has zero double-rounding.
        let d = self.b.fp_widen_to_f64(v);
        self.emit_f64_to_half(d, false)
    }

    /// Convert an IEEE-754 `f64` directly to `float16` or `bfloat` (16-bit integer bits)
    /// using round-to-nearest-even with zero double-rounding.
    pub(crate) fn emit_f64_to_half(&mut self, d: ValueId, is_bfloat: bool) -> ValueId {
        let bits = self.b.fp_cast(FpCastKind::FpBits, d);
        let sign = self.b.binop_imm(BinOp::Shru, bits, 63);
        let sign16 = self.b.binop_imm(BinOp::Shl, sign, 15);
        let exp = self.b.binop_imm(BinOp::Shru, bits, 52);
        let exp = self.b.binop_imm(BinOp::And, exp, 0x7ff);
        let mant = self.b.binop_imm(BinOp::And, bits, 0x000f_ffff_ffff_ffff);

        let (bias, max_exp, mant_bits, inf_bits, qnan_bits): (i64, i64, i64, i64, i64) =
            if is_bfloat {
                (127, 255, 7, 0x7f80, 0x7fc0)
            } else {
                (15, 31, 10, 0x7c00, 0x7e00)
            };
        let drop = 52 - mant_bits;

        let out_slot = self.b.alloc_synthetic_local();
        let special_bb = self.b.new_block();
        let non_special_bb = self.b.new_block();
        let zero_bb = self.b.new_block();
        let finite_bb = self.b.new_block();
        let ovf_bb = self.b.new_block();
        let not_ovf_bb = self.b.new_block();
        let norm_bb = self.b.new_block();
        let sub_check_bb = self.b.new_block();
        let sub_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        let is_special = self.b.binop_imm(BinOp::Eq, exp, 0x7ff);
        self.b
            .branch_nonzero(is_special, special_bb, non_special_bb);

        self.b.switch_to(special_bb);
        let is_nan = self.b.binop_imm(BinOp::Ne, mant, 0);
        let inf_v = self.b.binop_imm(BinOp::Or, sign16, inf_bits);
        let nan_v = self.b.binop_imm(BinOp::Or, sign16, qnan_bits);
        let sp_res = self.emit_select_val(is_nan, nan_v, inf_v, TypeId::USHORT);
        self.b.store_local(out_slot, sp_res, StoreKind::I16);
        self.b.jmp(done_bb);

        self.b.switch_to(non_special_bb);
        let is_exp0 = self.b.binop_imm(BinOp::Eq, exp, 0);
        self.b.branch_nonzero(is_exp0, zero_bb, finite_bb);

        self.b.switch_to(zero_bb);
        self.b.store_local(out_slot, sign16, StoreKind::I16);
        self.b.jmp(done_bb);

        self.b.switch_to(finite_bb);
        let be = self.b.binop_imm(BinOp::Add, exp, bias - 1023);
        let is_ovf = self.b.binop_imm(BinOp::Ge, be, max_exp);
        self.b.branch_nonzero(is_ovf, ovf_bb, not_ovf_bb);

        self.b.switch_to(ovf_bb);
        let ovf_v = self.b.binop_imm(BinOp::Or, sign16, inf_bits);
        self.b.store_local(out_slot, ovf_v, StoreKind::I16);
        self.b.jmp(done_bb);

        self.b.switch_to(not_ovf_bb);
        let is_norm = self.b.binop_imm(BinOp::Ge, be, 1);
        self.b.branch_nonzero(is_norm, norm_bb, sub_check_bb);

        self.b.switch_to(norm_bb);
        let m = self.b.binop_imm(BinOp::Shru, mant, drop);
        let rem_mask = (1i64 << drop) - 1;
        let half = 1i64 << (drop - 1);
        let rem = self.b.binop_imm(BinOp::And, mant, rem_mask);
        let gt = self.b.binop_imm(BinOp::Ugt, rem, half);
        let eq = self.b.binop_imm(BinOp::Eq, rem, half);
        let odd = self.b.binop_imm(BinOp::And, m, 1);
        let eq_odd = self.b.binop(BinOp::And, eq, odd);
        let rup = self.b.binop(BinOp::Or, gt, eq_odd);
        let be_sh = self.b.binop_imm(BinOp::Shl, be, mant_bits);
        let base_r = self.b.binop(BinOp::Or, be_sh, m);
        let rounded = self.b.binop(BinOp::Add, base_r, rup);
        let norm_v = self.b.binop(BinOp::Or, sign16, rounded);
        self.b.store_local(out_slot, norm_v, StoreKind::I16);
        self.b.jmp(done_bb);

        self.b.switch_to(sub_check_bb);
        // `shift = (1 - be) + drop = (1 + drop) - be`
        let c_base = self.b.imm(1 + drop);
        let shift = self.b.binop(BinOp::Sub, c_base, be);
        let is_under = self.b.binop_imm(BinOp::Ge, shift, 54);
        self.b.branch_nonzero(is_under, zero_bb, sub_bb);

        self.b.switch_to(sub_bb);
        let full_mant = self.b.binop_imm(BinOp::Or, mant, 1i64 << 52);
        let sm = self.b.binop(BinOp::Shru, full_mant, shift);
        let one = self.b.imm(1);
        let sh_pow = self.b.binop(BinOp::Shl, one, shift);
        let smask = self.b.binop_imm(BinOp::Sub, sh_pow, 1);
        let srem = self.b.binop(BinOp::And, full_mant, smask);
        let shift_m1 = self.b.binop_imm(BinOp::Sub, shift, 1);
        let shalf = self.b.binop(BinOp::Shl, one, shift_m1);
        let sgt = self.b.binop(BinOp::Ugt, srem, shalf);
        let seq = self.b.binop(BinOp::Eq, srem, shalf);
        let sodd = self.b.binop_imm(BinOp::And, sm, 1);
        let seq_odd = self.b.binop(BinOp::And, seq, sodd);
        let srup = self.b.binop(BinOp::Or, sgt, seq_odd);
        let sres = self.b.binop(BinOp::Add, sm, srup);
        let sub_v = self.b.binop(BinOp::Or, sign16, sres);
        self.b.store_local(out_slot, sub_v, StoreKind::I16);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        self.b.load_local(out_slot, LoadKind::U16)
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
