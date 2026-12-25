//! Integer, 128-bit integer, and floating-point built-in intrinsic lowering.

use crate::badc_codegen::ir::{BinOp, BitCountOp, FpCastKind, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::rust::ast::BinOpKind;
use crate::rust::hir::*;
use crate::rust::types::*;

use super::expr::{FnIrGen, IrVal};
use super::int128::*;
use super::{load_kind_for, store_kind_for};

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn choose_f64(&mut self, cond: ValueId, a: ValueId, c: ValueId) -> ValueId {
        let slot = self.b.alloc_synthetic_local();
        let bb_t = self.b.new_block();
        let bb_f = self.b.new_block();
        let bb_d = self.b.new_block();
        self.b.branch_nonzero(cond, bb_t, bb_f);
        self.b.switch_to(bb_t);
        self.b.store_local(slot, a, StoreKind::F64);
        self.b.jmp(bb_d);
        self.b.switch_to(bb_f);
        self.b.store_local(slot, c, StoreKind::F64);
        self.b.jmp(bb_d);
        self.b.switch_to(bb_d);
        self.b.load_local(slot, LoadKind::F64)
    }

    pub(super) fn f64_const(&mut self, val: f64) -> ValueId {
        let bits = self.b.imm(val.to_bits() as i64);
        self.b.fp_cast(FpCastKind::BitsFp, bits)
    }

    /// The `f64` value rounded toward zero as an integer of `kind`, which has at most 64 bits.
    /// A value outside of its range gives the nearest end, NaN gives 0.
    pub(super) fn float_to_int(&mut self, f: ValueId, kind: IntKind) -> ValueId {
        let cast = match kind.signed() {
            true => FpCastKind::FpToInt,
            false => FpCastKind::UFpToInt,
        };
        let v = self.b.fp_cast(cast, f);
        // `fcvtzs` and `fcvtzu` do the rest for 64 bits.
        if self.m.target.is_aarch64() && kind.bits() == 64 {
            return v;
        }
        let (min, max) = kind.limits();
        let end = self.f64_const((max as u128 + 1) as f64);
        let is_above = self.b.binop(BinOp::FgeQuiet, f, end);
        let max = self.b.imm(max as i64);
        let v = choose_i64(&mut self.b, is_above, max, v);
        let end = self.f64_const(min as f64 - 1.0);
        let is_not_below = self.b.binop(BinOp::FgtQuiet, f, end);
        let min = self.b.imm(min as i64);
        let v = choose_i64(&mut self.b, is_not_below, v, min);
        if !kind.signed() {
            return v;
        }
        let is_number = self.b.binop(BinOp::Feq, f, f);
        let zero = self.b.imm(0);
        choose_i64(&mut self.b, is_number, v, zero)
    }

    /// The unsigned integer `hi:lo` rounded once to the precision of `f32` or `f64`, as `f64`.
    pub(super) fn u128_to_float(&mut self, lo: ValueId, hi: ValueId, to_f32: bool) -> ValueId {
        let convert = |s: &mut Self, v: ValueId| match to_f32 {
            true => {
                let f = s.b.fp_cast_to_f32(FpCastKind::UIntToFp, v);
                s.b.fp_widen_to_f64(f)
            }
            false => s.b.fp_cast(FpCastKind::UIntToFp, v),
        };
        let slot = self.b.alloc_synthetic_local();
        let bb_wide = self.b.new_block();
        let bb_narrow = self.b.new_block();
        let bb_done = self.b.new_block();
        self.b.branch_nonzero(hi, bb_wide, bb_narrow);

        self.b.switch_to(bb_narrow);
        let f = convert(self, lo);
        self.b.store_local(slot, f, StoreKind::F64);
        self.b.jmp(bb_done);

        // The upper 64 significant bits, the last of which is set if a lower one is, round as
        // the whole number does.
        self.b.switch_to(bb_wide);
        let shift = self.b.bit_count(BitCountOp::Clz, hi, 8);
        let (rest, top) = shl128(&mut self.b, lo, hi, shift);
        let sticky = self.b.binop_imm(BinOp::Ne, rest, 0);
        let top = self.b.binop(BinOp::Or, top, sticky);
        let f = convert(self, top);
        let exponent = self.b.imm(1023 + 64);
        let exponent = self.b.binop(BinOp::Sub, exponent, shift);
        let scale = self.b.binop_imm(BinOp::Shl, exponent, 52);
        let scale = self.b.fp_cast(FpCastKind::BitsFp, scale);
        let f = self.b.binop(BinOp::Fmul, f, scale);
        self.b.store_local(slot, f, StoreKind::F64);
        self.b.jmp(bb_done);

        self.b.switch_to(bb_done);
        self.b.load_local(slot, LoadKind::F64)
    }

    pub(super) fn store_signed_mag_i128(
        &mut self,
        lo_slot: i64,
        hi_slot: i64,
        lo: ValueId,
        hi: ValueId,
        signed: bool,
        is_neg: ValueId,
    ) {
        let (rlo, rhi) = if signed {
            let (nlo, nhi) = neg128(&mut self.b, lo, hi);
            (
                choose_i64(&mut self.b, is_neg, nlo, lo),
                choose_i64(&mut self.b, is_neg, nhi, hi),
            )
        } else {
            (lo, hi)
        };
        self.b.store_local(lo_slot, rlo, StoreKind::I64);
        self.b.store_local(hi_slot, rhi, StoreKind::I64);
    }

    pub(super) fn eval_builtin_int(
        &mut self,
        op: BuiltinIntOp,
        lhs: &HirExpr,
        rhs: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let lv = self.eval_operand(lhs, rhs.is_some_and(HirExpr::may_write));
        let rv = rhs.map(|r| self.eval_expr(r));
        if self.terminated {
            return IrVal::Void;
        }
        let lty = lhs.ty;
        let bits = self.types().int_kind(lty).map_or(64, IntKind::bits);
        let signed = self.types().is_signed_int(lty);
        if bits == 128 {
            return self.eval_builtin_int128(op, lv, rv, rhs.map(|r| r.ty), signed, ty);
        }
        let l = self.as_scalar(lv, lty);
        let r = rv.map(|v| self.as_scalar(v, rhs.unwrap().ty));

        let res = match op {
            BuiltinIntOp::WrappingAdd => {
                let v = self.b.binop(BinOp::Add, l, r.unwrap());
                self.normalize_int(v, ty)
            }
            BuiltinIntOp::WrappingSub => {
                let v = self.b.binop(BinOp::Sub, l, r.unwrap());
                self.normalize_int(v, ty)
            }
            BuiltinIntOp::WrappingMul => {
                let v = self.b.binop(BinOp::Mul, l, r.unwrap());
                self.normalize_int(v, ty)
            }
            BuiltinIntOp::WrappingNeg => {
                let v = self.b.neg(l);
                self.normalize_int(v, ty)
            }
            BuiltinIntOp::SaturatingAdd | BuiltinIntOp::SaturatingSub => {
                let r = r.unwrap();
                let is_add = op == BuiltinIntOp::SaturatingAdd;
                let bop = if is_add { BinOp::Add } else { BinOp::Sub };
                let raw = self.b.binop(bop, l, r);
                let wrapped = self.normalize_int(raw, ty);
                let out_slot = self.b.alloc_synthetic_local();
                self.b
                    .store_local(out_slot, wrapped, store_kind_for(self.types(), ty));
                if !signed {
                    let overflow = if is_add {
                        self.b.binop(BinOp::Ult, wrapped, l)
                    } else {
                        self.b.binop(BinOp::Ugt, wrapped, l)
                    };
                    let bb_sat = self.b.new_block();
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(overflow, bb_sat, bb_ok);
                    self.b.switch_to(bb_sat);
                    let sat = if is_add {
                        self.types().int_kind(ty).unwrap().max_val_u128() as i64
                    } else {
                        0
                    };
                    let sv = self.b.imm(sat);
                    self.b
                        .store_local(out_slot, sv, store_kind_for(self.types(), ty));
                    self.b.jmp(bb_ok);
                    self.b.switch_to(bb_ok);
                } else {
                    let k = self.types().int_kind(ty).unwrap();
                    let (min_v, max_v) = (k.min_val() as i64, k.max_val_u128() as i64);
                    let bb_sat = self.b.new_block();
                    let bb_ok = self.b.new_block();
                    let ov = if bits < 64 {
                        let lo_bad = self.b.binop_imm(BinOp::Lt, raw, min_v);
                        let hi_bad = self.b.binop_imm(BinOp::Gt, raw, max_v);
                        self.b.binop(BinOp::Or, lo_bad, hi_bad)
                    } else {
                        let l_neg = self.b.binop_imm(BinOp::Lt, l, 0);
                        let r_neg = self.b.binop_imm(BinOp::Lt, r, 0);
                        let w_neg = self.b.binop_imm(BinOp::Lt, wrapped, 0);
                        let same_in = if is_add {
                            self.b.binop(BinOp::Eq, l_neg, r_neg)
                        } else {
                            self.b.binop(BinOp::Ne, l_neg, r_neg)
                        };
                        let flipped = self.b.binop(BinOp::Ne, l_neg, w_neg);
                        self.b.binop(BinOp::And, same_in, flipped)
                    };
                    self.b.branch_nonzero(ov, bb_sat, bb_ok);
                    self.b.switch_to(bb_sat);
                    let l_neg = self.b.binop_imm(BinOp::Lt, l, 0);
                    let bb_min = self.b.new_block();
                    let bb_max = self.b.new_block();
                    self.b.branch_nonzero(l_neg, bb_min, bb_max);
                    self.b.switch_to(bb_min);
                    let min_imm = self.b.imm(min_v);
                    self.b
                        .store_local(out_slot, min_imm, store_kind_for(self.types(), ty));
                    self.b.jmp(bb_ok);
                    self.b.switch_to(bb_max);
                    let max_imm = self.b.imm(max_v);
                    self.b
                        .store_local(out_slot, max_imm, store_kind_for(self.types(), ty));
                    self.b.jmp(bb_ok);
                    self.b.switch_to(bb_ok);
                }
                self.b.load_local(out_slot, load_kind_for(self.types(), ty))
            }
            BuiltinIntOp::Min | BuiltinIntOp::Max => {
                let r = r.unwrap();
                let cmp_op = match (op, signed) {
                    (BuiltinIntOp::Min, true) => BinOp::Lt,
                    (BuiltinIntOp::Min, false) => BinOp::Ult,
                    (BuiltinIntOp::Max, true) => BinOp::Gt,
                    (BuiltinIntOp::Max, false) => BinOp::Ugt,
                    _ => unreachable!(),
                };
                let pick_l = self.b.binop(cmp_op, l, r);
                let out_slot = self.b.alloc_synthetic_local();
                let sk = store_kind_for(self.types(), ty);
                self.b.store_local(out_slot, r, sk);
                let bb_l = self.b.new_block();
                let bb_d = self.b.new_block();
                self.b.branch_nonzero(pick_l, bb_l, bb_d);
                self.b.switch_to(bb_l);
                self.b.store_local(out_slot, l, sk);
                self.b.jmp(bb_d);
                self.b.switch_to(bb_d);
                self.b.load_local(out_slot, load_kind_for(self.types(), ty))
            }
            BuiltinIntOp::CountOnes => {
                let masked = match bits {
                    8 => self.b.binop_imm(BinOp::And, l, 0xff),
                    16 => self.b.binop_imm(BinOp::And, l, 0xffff),
                    32 => self.b.binop_imm(BinOp::And, l, 0xffff_ffff),
                    _ => l,
                };
                let w = if bits <= 32 { 4 } else { 8 };
                self.b.bit_count(BitCountOp::Popcount, masked, w)
            }
            BuiltinIntOp::LeadingZeros => {
                let masked = match bits {
                    8 => self.b.binop_imm(BinOp::And, l, 0xff),
                    16 => self.b.binop_imm(BinOp::And, l, 0xffff),
                    32 => self.b.binop_imm(BinOp::And, l, 0xffff_ffff),
                    _ => l,
                };
                let w = if bits <= 32 { 4 } else { 8 };
                let c = self.b.bit_count(BitCountOp::Clz, masked, w);
                if bits < 32 {
                    self.b.binop_imm(BinOp::Sub, c, i64::from(32 - bits))
                } else {
                    c
                }
            }
            BuiltinIntOp::TrailingZeros => {
                let or_top = match bits {
                    8 => self.b.binop_imm(BinOp::Or, l, 1 << 8),
                    16 => self.b.binop_imm(BinOp::Or, l, 1 << 16),
                    _ => l,
                };
                let w = if bits <= 32 { 4 } else { 8 };
                self.b.bit_count(BitCountOp::Ctz, or_top, w)
            }
            BuiltinIntOp::SwapBytes => match bits {
                8 => l,
                16 => {
                    let sw = self.b.bswap(l, 2);
                    self.normalize_int(sw, ty)
                }
                32 => {
                    let sw = self.b.bswap(l, 4);
                    self.normalize_int(sw, ty)
                }
                _ => self.b.bswap(l, 8),
            },
            BuiltinIntOp::RotateLeft | BuiltinIntOp::RotateRight => {
                let r = r.unwrap();
                let mask = i64::from(bits - 1);
                let amt = self.b.binop_imm(BinOp::And, r, mask);
                let bits_imm = self.b.imm(i64::from(bits));
                let diff = self.b.binop(BinOp::Sub, bits_imm, amt);
                let inv = self.b.binop_imm(BinOp::And, diff, mask);
                let unsigned_l = match bits {
                    8 => self.b.binop_imm(BinOp::And, l, 0xff),
                    16 => self.b.binop_imm(BinOp::And, l, 0xffff),
                    32 => self.b.binop_imm(BinOp::And, l, 0xffff_ffff),
                    _ => l,
                };
                let (a, c) = if op == BuiltinIntOp::RotateLeft {
                    (
                        self.b.binop(BinOp::Shl, unsigned_l, amt),
                        self.b.binop(BinOp::Shru, unsigned_l, inv),
                    )
                } else {
                    (
                        self.b.binop(BinOp::Shru, unsigned_l, amt),
                        self.b.binop(BinOp::Shl, unsigned_l, inv),
                    )
                };
                let res = self.b.binop(BinOp::Or, a, c);
                self.normalize_int(res, ty)
            }
        };
        IrVal::Scalar(res)
    }

    pub(super) fn eval_builtin_int128(
        &mut self,
        op: BuiltinIntOp,
        lv: IrVal,
        rv: Option<IrVal>,
        rty: Option<TypeId>,
        signed: bool,
        ty: TypeId,
    ) -> IrVal {
        let lty = if signed { TY_I128 } else { TY_U128 };
        let la = self.materialize_addr(lv, lty);
        let (alo, ahi) = load_i128(&mut self.b, la);
        let load_rhs128 = |this: &mut Self| -> (ValueId, ValueId) {
            let ra = this.materialize_addr(rv.unwrap(), rty.unwrap());
            load_i128(&mut this.b, ra)
        };
        let (rlo, rhi) = match op {
            BuiltinIntOp::WrappingAdd => {
                let (blo, bhi) = load_rhs128(self);
                add128(&mut self.b, alo, ahi, blo, bhi)
            }
            BuiltinIntOp::WrappingSub => {
                let (blo, bhi) = load_rhs128(self);
                sub128(&mut self.b, alo, ahi, blo, bhi)
            }
            BuiltinIntOp::WrappingMul => {
                let (blo, bhi) = load_rhs128(self);
                mul128(&mut self.b, alo, ahi, blo, bhi)
            }
            BuiltinIntOp::WrappingNeg => neg128(&mut self.b, alo, ahi),
            BuiltinIntOp::SaturatingAdd | BuiltinIntOp::SaturatingSub => {
                let (blo, bhi) = load_rhs128(self);
                let is_add = op == BuiltinIntOp::SaturatingAdd;
                let (wlo, whi) = if is_add {
                    add128(&mut self.b, alo, ahi, blo, bhi)
                } else {
                    sub128(&mut self.b, alo, ahi, blo, bhi)
                };
                if !signed {
                    let cmp_op = if is_add { BinOpKind::Lt } else { BinOpKind::Gt };
                    let ov = cmp128(&mut self.b, cmp_op, wlo, whi, alo, ahi, false);
                    let sat_v = if is_add { -1i64 } else { 0i64 };
                    let sat = self.b.imm(sat_v);
                    (
                        choose_i64(&mut self.b, ov, sat, wlo),
                        choose_i64(&mut self.b, ov, sat, whi),
                    )
                } else {
                    let l_neg = self.b.binop_imm(BinOp::Lt, ahi, 0);
                    let r_neg = self.b.binop_imm(BinOp::Lt, bhi, 0);
                    let w_neg = self.b.binop_imm(BinOp::Lt, whi, 0);
                    let same_in = if is_add {
                        self.b.binop(BinOp::Eq, l_neg, r_neg)
                    } else {
                        self.b.binop(BinOp::Ne, l_neg, r_neg)
                    };
                    let flipped = self.b.binop(BinOp::Ne, l_neg, w_neg);
                    let ov = self.b.binop(BinOp::And, same_in, flipped);
                    let min_lo = self.b.imm(0);
                    let min_hi = self.b.imm(i64::MIN);
                    let max_lo = self.b.imm(-1);
                    let max_hi = self.b.imm(i64::MAX);
                    let sat_lo = choose_i64(&mut self.b, l_neg, min_lo, max_lo);
                    let sat_hi = choose_i64(&mut self.b, l_neg, min_hi, max_hi);
                    (
                        choose_i64(&mut self.b, ov, sat_lo, wlo),
                        choose_i64(&mut self.b, ov, sat_hi, whi),
                    )
                }
            }
            BuiltinIntOp::Min | BuiltinIntOp::Max => {
                let (blo, bhi) = load_rhs128(self);
                let cmp_op = if op == BuiltinIntOp::Min {
                    BinOpKind::Lt
                } else {
                    BinOpKind::Gt
                };
                let pick_l = cmp128(&mut self.b, cmp_op, alo, ahi, blo, bhi, signed);
                (
                    choose_i64(&mut self.b, pick_l, alo, blo),
                    choose_i64(&mut self.b, pick_l, ahi, bhi),
                )
            }
            BuiltinIntOp::CountOnes => {
                let plo = self.b.bit_count(BitCountOp::Popcount, alo, 8);
                let phi = self.b.bit_count(BitCountOp::Popcount, ahi, 8);
                return IrVal::Scalar(self.b.binop(BinOp::Add, plo, phi));
            }
            BuiltinIntOp::LeadingZeros => {
                let hi_zero = self.b.binop_imm(BinOp::Eq, ahi, 0);
                let clz_hi = self.b.bit_count(BitCountOp::Clz, ahi, 8);
                let clz_lo = self.b.bit_count(BitCountOp::Clz, alo, 8);
                let clz_lo_64 = self.b.binop_imm(BinOp::Add, clz_lo, 64);
                return IrVal::Scalar(choose_i64(&mut self.b, hi_zero, clz_lo_64, clz_hi));
            }
            BuiltinIntOp::TrailingZeros => {
                let lo_zero = self.b.binop_imm(BinOp::Eq, alo, 0);
                let ctz_lo = self.b.bit_count(BitCountOp::Ctz, alo, 8);
                let ctz_hi = self.b.bit_count(BitCountOp::Ctz, ahi, 8);
                let ctz_hi_64 = self.b.binop_imm(BinOp::Add, ctz_hi, 64);
                return IrVal::Scalar(choose_i64(&mut self.b, lo_zero, ctz_hi_64, ctz_lo));
            }
            BuiltinIntOp::SwapBytes => (self.b.bswap(ahi, 8), self.b.bswap(alo, 8)),
            BuiltinIntOp::RotateLeft | BuiltinIntOp::RotateRight => {
                let r = self.as_scalar(rv.unwrap(), rty.unwrap());
                let amt = self.b.binop_imm(BinOp::And, r, 127);
                let c128 = self.b.imm(128);
                let diff = self.b.binop(BinOp::Sub, c128, amt);
                let inv = self.b.binop_imm(BinOp::And, diff, 127);
                let ((l1, h1), (l2, h2)) = if op == BuiltinIntOp::RotateLeft {
                    (
                        shl128(&mut self.b, alo, ahi, amt),
                        shr128(&mut self.b, alo, ahi, inv, false),
                    )
                } else {
                    (
                        shr128(&mut self.b, alo, ahi, amt, false),
                        shl128(&mut self.b, alo, ahi, inv),
                    )
                };
                (
                    self.b.binop(BinOp::Or, l1, l2),
                    self.b.binop(BinOp::Or, h1, h2),
                )
            }
        };
        let dst = self.alloc_temp_addr(ty);
        store_i128(&mut self.b, dst, rlo, rhi);
        IrVal::Addr(dst)
    }

    pub(super) fn eval_builtin_float(
        &mut self,
        op: BuiltinFloatOp,
        lhs: &HirExpr,
        rhs: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let lv = self.eval_expr(lhs);
        let rv = rhs.map(|r| self.eval_expr(r));
        if self.terminated {
            return IrVal::Void;
        }
        let is_f32 = lhs.ty == TY_F32 || (op == BuiltinFloatOp::FromBits && ty == TY_F32);
        let l = self.as_scalar(lv, lhs.ty);
        let intr = |ir: &mut Self, k: Intrinsic| -> ValueId {
            let v = ir.b.intrinsic(k as i64, vec![l]);
            if is_f32 { ir.b.mark_f32(v) } else { v }
        };
        let res = match op {
            BuiltinFloatOp::Abs => intr(
                self,
                if is_f32 {
                    Intrinsic::Fabsf
                } else {
                    Intrinsic::Fabs
                },
            ),
            BuiltinFloatOp::Sqrt => intr(
                self,
                if is_f32 {
                    Intrinsic::Sqrtf
                } else {
                    Intrinsic::Sqrt
                },
            ),
            BuiltinFloatOp::Floor => intr(
                self,
                if is_f32 {
                    Intrinsic::Floorf
                } else {
                    Intrinsic::Floor
                },
            ),
            BuiltinFloatOp::Ceil => intr(
                self,
                if is_f32 {
                    Intrinsic::Ceilf
                } else {
                    Intrinsic::Ceil
                },
            ),
            BuiltinFloatOp::Trunc => intr(
                self,
                if is_f32 {
                    Intrinsic::Truncf
                } else {
                    Intrinsic::Trunc
                },
            ),
            BuiltinFloatOp::ToBits => {
                if is_f32 {
                    let slot = self.b.alloc_synthetic_local();
                    self.b.store_local(slot, l, StoreKind::F32);
                    self.b.load_local(slot, LoadKind::U32)
                } else {
                    self.b.fp_cast(FpCastKind::FpBits, l)
                }
            }
            BuiltinFloatOp::FromBits => {
                let slot = self.b.alloc_synthetic_local();
                if is_f32 {
                    self.b.store_local(slot, l, StoreKind::I32);
                    let v = self.b.load_local(slot, LoadKind::F32);
                    self.b.mark_f32(v)
                } else {
                    self.b.store_local(slot, l, StoreKind::I64);
                    self.b.load_local(slot, LoadKind::F64)
                }
            }
            BuiltinFloatOp::Min | BuiltinFloatOp::Max => {
                let r = self.as_scalar(rv.unwrap(), lhs.ty);
                let bop = if op == BuiltinFloatOp::Min {
                    BinOp::Flt
                } else {
                    BinOp::Fgt
                };
                let pick_l = self.b.binop(bop, l, r);
                let slot = self.b.alloc_synthetic_local();
                let sk = if is_f32 {
                    StoreKind::F32
                } else {
                    StoreKind::F64
                };
                let lk = if is_f32 { LoadKind::F32 } else { LoadKind::F64 };
                self.b.store_local(slot, r, sk);
                let bb_l = self.b.new_block();
                let bb_d = self.b.new_block();
                self.b.branch_nonzero(pick_l, bb_l, bb_d);
                self.b.switch_to(bb_l);
                self.b.store_local(slot, l, sk);
                self.b.jmp(bb_d);
                self.b.switch_to(bb_d);
                let v = self.b.load_local(slot, lk);
                if is_f32 { self.b.mark_f32(v) } else { v }
            }
        };
        let _ = ty;
        IrVal::Scalar(res)
    }
}
