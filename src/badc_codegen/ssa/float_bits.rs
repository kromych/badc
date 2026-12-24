//! Conversions between IEEE binary formats computed on their bits, for the
//! 16-bit formats no target converts to or from in one instruction.

use super::build::SsaBuilder;
use crate::badc_codegen::ir::{BinOp, BitCountOp, LoadKind, StoreKind, ValueId};

/// An IEEE binary interchange format by its exponent and fraction widths.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct BinFormat {
    pub(crate) exp: u32,
    pub(crate) frac: u32,
}

impl BinFormat {
    pub(crate) const F16: Self = Self { exp: 5, frac: 10 };
    pub(crate) const BF16: Self = Self { exp: 8, frac: 7 };
    pub(crate) const F32: Self = Self { exp: 8, frac: 23 };
    pub(crate) const F64: Self = Self { exp: 11, frac: 52 };

    fn bias(self) -> i64 {
        (1 << (self.exp - 1)) - 1
    }

    fn exp_all(self) -> i64 {
        (1 << self.exp) - 1
    }
}

impl SsaBuilder {
    /// The bits of the 16-bit format `dst` for the `src` value with bits `x`:
    /// rounded once to nearest even, as IEEE 754 5.4.2 converts, with a NaN
    /// quiet and keeping its sign and leading payload, as FCVT, BFCVT, and
    /// compiler-rt's truncation give.
    pub(crate) fn narrow_float_bits(
        &mut self,
        x: ValueId,
        src: BinFormat,
        dst: BinFormat,
    ) -> ValueId {
        assert!(dst.exp + dst.frac == 15 && src.frac > dst.frac && src.exp >= dst.exp);
        let shift = i64::from(src.frac - dst.frac);
        let sign_s = self.binop_imm(BinOp::Shru, x, i64::from(src.exp + src.frac));
        let sign_b = self.binop_imm(BinOp::And, sign_s, 1);
        let sign = self.binop_imm(BinOp::Shl, sign_b, 15);
        let exp_s = self.binop_imm(BinOp::Shru, x, i64::from(src.frac));
        let exp = self.binop_imm(BinOp::And, exp_s, src.exp_all());
        let mant = self.binop_imm(BinOp::And, x, (1i64 << src.frac) - 1);
        let inf = dst.exp_all() << dst.frac;
        // The source exponent of the least normal and the least half subnormal of `dst`.
        let norm_min = src.bias() - dst.bias() + 1;
        let sub_min = norm_min - i64::from(dst.frac) - 1;

        let res = self.alloc_synthetic_local();
        let [
            bb_nan,
            bb_finite,
            bb_ovf,
            bb_rest,
            bb_norm,
            bb_low,
            bb_sub,
            bb_zero,
            bb_done,
        ] = core::array::from_fn(|_| self.new_block());
        let is_max = self.binop_imm(BinOp::Eq, exp, src.exp_all());
        self.branch_nonzero(is_max, bb_nan, bb_finite);

        self.switch_to(bb_nan);
        let is_nan = self.binop_imm(BinOp::Ne, mant, 0);
        let pay = self.binop_imm(BinOp::Shru, mant, shift);
        let quiet = self.binop_imm(BinOp::Or, pay, 1i64 << (dst.frac - 1));
        let zero = self.imm(0);
        let mask = self.binop(BinOp::Sub, zero, is_nan);
        let nan_pay = self.binop(BinOp::And, quiet, mask);
        let signed_inf = self.binop_imm(BinOp::Or, sign, inf);
        let v = self.binop(BinOp::Or, signed_inf, nan_pay);
        self.store_local(res, v, StoreKind::I16);
        self.jmp(bb_done);

        self.switch_to(bb_finite);
        let is_ovf = self.binop_imm(BinOp::Ugt, exp, src.bias() + dst.bias());
        self.branch_nonzero(is_ovf, bb_ovf, bb_rest);

        self.switch_to(bb_ovf);
        let v = self.binop_imm(BinOp::Or, sign, inf);
        self.store_local(res, v, StoreKind::I16);
        self.jmp(bb_done);

        self.switch_to(bb_rest);
        let is_norm = self.binop_imm(BinOp::Uge, exp, norm_min);
        self.branch_nonzero(is_norm, bb_norm, bb_low);

        // A carry out of the fraction raises the exponent, to infinity at most.
        self.switch_to(bb_norm);
        let e = self.binop_imm(BinOp::Sub, exp, norm_min - 1);
        let e_sh = self.binop_imm(BinOp::Shl, e, i64::from(dst.frac));
        let q = self.binop_imm(BinOp::Shru, mant, shift);
        let sh = self.imm(shift);
        let inc = self.round_even_increment(mant, sh, q);
        let eq = self.binop(BinOp::Add, e_sh, q);
        let mag = self.binop(BinOp::Add, eq, inc);
        let v = self.binop(BinOp::Or, sign, mag);
        self.store_local(res, v, StoreKind::I16);
        self.jmp(bb_done);

        self.switch_to(bb_low);
        if sub_min > 0 {
            let is_sub = self.binop_imm(BinOp::Uge, exp, sub_min);
            self.branch_nonzero(is_sub, bb_sub, bb_zero);
        } else {
            self.jmp(bb_sub);
        }

        // A subnormal source has no hidden bit and the exponent of the least normal.
        self.switch_to(bb_sub);
        let is_e0 = self.binop_imm(BinOp::Eq, exp, 0);
        let not_e0 = self.binop_imm(BinOp::Xor, is_e0, 1);
        let hidden = self.binop_imm(BinOp::Shl, not_e0, i64::from(src.frac));
        let m = self.binop(BinOp::Or, mant, hidden);
        let e_eff = self.binop(BinOp::Add, exp, is_e0);
        let c = self.imm(shift + norm_min);
        let sh = self.binop(BinOp::Sub, c, e_eff);
        let q = self.binop(BinOp::Shru, m, sh);
        let inc = self.round_even_increment(m, sh, q);
        let mag = self.binop(BinOp::Add, q, inc);
        let v = self.binop(BinOp::Or, sign, mag);
        self.store_local(res, v, StoreKind::I16);
        self.jmp(bb_done);

        self.switch_to(bb_zero);
        self.store_local(res, sign, StoreKind::I16);
        self.jmp(bb_done);

        self.switch_to(bb_done);
        self.load_local(res, LoadKind::U16)
    }

    /// 1 when `m` shifted right by `sh`, 1 to 63, into `q` rounds up to nearest even.
    fn round_even_increment(&mut self, m: ValueId, sh: ValueId, q: ValueId) -> ValueId {
        let sh1 = self.binop_imm(BinOp::Sub, sh, 1);
        let rbit_s = self.binop(BinOp::Shru, m, sh1);
        let rbit = self.binop_imm(BinOp::And, rbit_s, 1);
        let one = self.imm(1);
        let half = self.binop(BinOp::Shl, one, sh1);
        let below = self.binop_imm(BinOp::Sub, half, 1);
        let rest = self.binop(BinOp::And, m, below);
        let sticky = self.binop_imm(BinOp::Ne, rest, 0);
        let lsb = self.binop_imm(BinOp::And, q, 1);
        let odd_or_above = self.binop(BinOp::Or, sticky, lsb);
        self.binop(BinOp::And, rbit, odd_or_above)
    }

    /// The binary32 bits of the 16-bit format `src` value with bits `h`, which
    /// it holds exactly. A binary16 NaN is quieted, as FCVT does; a bfloat16
    /// value is its bits shifted, as LLVM extends it.
    pub(crate) fn widen_half_bits(&mut self, h: ValueId, src: BinFormat) -> ValueId {
        if src == BinFormat::BF16 {
            let h16 = self.binop_imm(BinOp::And, h, 0xffff);
            return self.binop_imm(BinOp::Shl, h16, 16);
        }
        assert_eq!(src, BinFormat::F16);
        let sign_s = self.binop_imm(BinOp::And, h, 0x8000);
        let sign = self.binop_imm(BinOp::Shl, sign_s, 16);
        let exp_s = self.binop_imm(BinOp::Shru, h, 10);
        let exp = self.binop_imm(BinOp::And, exp_s, 0x1f);
        let mant = self.binop_imm(BinOp::And, h, 0x3ff);

        let res = self.alloc_synthetic_local();
        let [bb_e0, bb_sub, bb_zero, bb_e, bb_nan, bb_norm, bb_done] =
            core::array::from_fn(|_| self.new_block());
        let is_e0 = self.binop_imm(BinOp::Eq, exp, 0);
        self.branch_nonzero(is_e0, bb_e0, bb_e);

        self.switch_to(bb_e0);
        let is_m0 = self.binop_imm(BinOp::Eq, mant, 0);
        self.branch_nonzero(is_m0, bb_zero, bb_sub);

        self.switch_to(bb_zero);
        self.store_local(res, sign, StoreKind::I32);
        self.jmp(bb_done);

        // `mant` is 1 to 1023: its 64-bit CLZ is 54 to 63, a normalizing shift of 1 to 10.
        self.switch_to(bb_sub);
        let lz = self.bit_count(BitCountOp::Clz, mant, 8);
        let sh = self.binop_imm(BinOp::Sub, lz, 53);
        let shifted = self.binop(BinOp::Shl, mant, sh);
        let m = self.binop_imm(BinOp::And, shifted, 0x3ff);
        let c = self.imm(113);
        let e = self.binop(BinOp::Sub, c, sh);
        let v = self.compose_f32(sign, e, m);
        self.store_local(res, v, StoreKind::I32);
        self.jmp(bb_done);

        self.switch_to(bb_e);
        let is_max = self.binop_imm(BinOp::Eq, exp, 0x1f);
        self.branch_nonzero(is_max, bb_nan, bb_norm);

        self.switch_to(bb_nan);
        let is_nan = self.binop_imm(BinOp::Ne, mant, 0);
        let qbit = self.binop_imm(BinOp::Shl, is_nan, 9);
        let m = self.binop(BinOp::Or, mant, qbit);
        let e = self.imm(0xff);
        let v = self.compose_f32(sign, e, m);
        self.store_local(res, v, StoreKind::I32);
        self.jmp(bb_done);

        self.switch_to(bb_norm);
        let e = self.binop_imm(BinOp::Add, exp, 112);
        let v = self.compose_f32(sign, e, mant);
        self.store_local(res, v, StoreKind::I32);
        self.jmp(bb_done);

        self.switch_to(bb_done);
        self.load_local(res, LoadKind::U32)
    }

    /// The binary32 bits of `sign`, already in place, the biased exponent `e`,
    /// and the binary16 fraction `m`.
    fn compose_f32(&mut self, sign: ValueId, e: ValueId, m: ValueId) -> ValueId {
        let e_sh = self.binop_imm(BinOp::Shl, e, 23);
        let m_sh = self.binop_imm(BinOp::Shl, m, 13);
        let em = self.binop(BinOp::Or, e_sh, m_sh);
        self.binop(BinOp::Or, sign, em)
    }
}
