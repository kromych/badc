//! An `f80` or `f128` read as a binary64 scalar, as `@floatCast` to `f64`
//! reads it, narrows as `crate::badc_codegen::softfp` does, and a binary64 stored
//! into one, as a narrower float converted to it is, widens exactly. The
//! backend converts the target's `long double` format; the other converts
//! through the branch-free integer sequences here.

use crate::badc_codegen::ir::{BinOp, BitCountOp, FpCastKind, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::target::{LongDoubleKind, Target};

const SIGN: i64 = i64::MIN;
const MANT52: i64 = (1 << 52) - 1;
const EXP64_MAX: i64 = 0x7ff << 52;

fn native(target: Target, bits: u16) -> Option<(LoadKind, StoreKind)> {
    if target.is_wasm() {
        return None;
    }
    match (bits, target.long_double()) {
        (80, LongDoubleKind::X87) => Some((LoadKind::F80, StoreKind::F80)),
        (128, LongDoubleKind::Binary128) => Some((LoadKind::F128, StoreKind::F128)),
        _ => None,
    }
}

/// The binary64 value of the `bits`-bit float stored at `addr`.
pub(crate) fn load(b: &mut SsaBuilder, target: Target, addr: ValueId, bits: u16) -> ValueId {
    if let Some((kind, _)) = native(target, bits) {
        return b.load(addr, kind);
    }
    let lo = b.load(addr, LoadKind::I64);
    let hi_addr = b.binop_imm(BinOp::Add, addr, 8);
    let r = if bits == 80 {
        let sign_exp = b.load(hi_addr, LoadKind::U16);
        narrow_f80(b, lo, sign_exp)
    } else {
        let hi = b.load(hi_addr, LoadKind::I64);
        narrow_f128(b, lo, hi)
    };
    b.fp_cast(FpCastKind::BitsFp, r)
}

/// Store the binary64 `val` at `addr` as a `bits`-bit float.
pub(crate) fn store(b: &mut SsaBuilder, target: Target, addr: ValueId, val: ValueId, bits: u16) {
    if let Some((_, kind)) = native(target, bits) {
        b.store(addr, val, kind);
        return;
    }
    let x = b.fp_cast(FpCastKind::FpBits, val);
    let (lo, hi, hi_kind) = if bits == 80 {
        let (frac, sign_exp) = widen_f80(b, x);
        (frac, sign_exp, StoreKind::I16)
    } else {
        let (lo, hi) = widen_f128(b, x);
        (lo, hi, StoreKind::I64)
    };
    b.store(addr, lo, StoreKind::I64);
    let hi_addr = b.binop_imm(BinOp::Add, addr, 8);
    b.store(hi_addr, hi, hi_kind);
}

fn op(b: &mut SsaBuilder, o: BinOp, x: ValueId, y: ValueId) -> ValueId {
    b.binop(o, x, y)
}

fn opi(b: &mut SsaBuilder, o: BinOp, x: ValueId, imm: i64) -> ValueId {
    b.binop_imm(o, x, imm)
}

/// `x` where the 0-or-1 `c` is 1, else `y`.
fn pick(b: &mut SsaBuilder, c: ValueId, x: ValueId, y: ValueId) -> ValueId {
    let zero = b.imm(0);
    let mask = op(b, BinOp::Sub, zero, c);
    let diff = op(b, BinOp::Xor, x, y);
    let diff = op(b, BinOp::And, diff, mask);
    op(b, BinOp::Xor, y, diff)
}

fn pick_imm(b: &mut SsaBuilder, c: ValueId, x: i64, y: ValueId) -> ValueId {
    let x = b.imm(x);
    pick(b, c, x, y)
}

fn imm_sub(b: &mut SsaBuilder, x: i64, y: ValueId) -> ValueId {
    let x = b.imm(x);
    op(b, BinOp::Sub, x, y)
}

/// Leading zeros of `x`; 63 for 0, where every use is overridden.
fn clz(b: &mut SsaBuilder, x: ValueId) -> ValueId {
    let x = opi(b, BinOp::Or, x, 1);
    b.bit_count(BitCountOp::Clz, x, 8)
}

/// The binary64 fields of `x`: sign bit in place, biased exponent, fraction,
/// and whether the exponent is 0, 0x7ff, and the magnitude zero.
struct F64Parts {
    sign: ValueId,
    exp: ValueId,
    mant: ValueId,
    is_sub: ValueId,
    is_max: ValueId,
    is_zero: ValueId,
}

fn f64_parts(b: &mut SsaBuilder, x: ValueId) -> F64Parts {
    let sign = opi(b, BinOp::And, x, SIGN);
    let exp = opi(b, BinOp::Shru, x, 52);
    let exp = opi(b, BinOp::And, exp, 0x7ff);
    let mant = opi(b, BinOp::And, x, MANT52);
    let is_sub = opi(b, BinOp::Eq, exp, 0);
    let is_max = opi(b, BinOp::Eq, exp, 0x7ff);
    let mag = opi(b, BinOp::Shl, x, 1);
    let is_zero = opi(b, BinOp::Eq, mag, 0);
    F64Parts {
        sign,
        exp,
        mant,
        is_sub,
        is_max,
        is_zero,
    }
}

/// The widened exponent field: `sub_base - sh` for a subnormal normalized
/// by `sh`, all ones for infinity and NaN, zero for zero.
fn widened_exp(b: &mut SsaBuilder, p: &F64Parts, sh: ValueId, sub_base: i64) -> ValueId {
    let e_sub = imm_sub(b, sub_base, sh);
    let e_norm = opi(b, BinOp::Add, p.exp, 16383 - 1023);
    let e = pick(b, p.is_sub, e_sub, e_norm);
    let e = pick_imm(b, p.is_max, 0x7fff, e);
    let zero = b.imm(0);
    pick(b, p.is_zero, zero, e)
}

/// `(m != 0 && exp == 0x7ff) << at`: a NaN's quiet bit.
fn quiet_bit(b: &mut SsaBuilder, p: &F64Parts, at: i64) -> ValueId {
    let m_nz = opi(b, BinOp::Ne, p.mant, 0);
    let nan = op(b, BinOp::And, p.is_max, m_nz);
    opi(b, BinOp::Shl, nan, at)
}

/// `softfp::f64_to_f128`: the `(low, high)` halves of the binary128 image.
fn widen_f128(b: &mut SsaBuilder, x: ValueId) -> (ValueId, ValueId) {
    let p = f64_parts(b, x);
    let lz = clz(b, p.mant);
    let sh = opi(b, BinOp::Sub, lz, 11);
    let m_sub = op(b, BinOp::Shl, p.mant, sh);
    let m_sub = opi(b, BinOp::And, m_sub, MANT52);
    let m = pick(b, p.is_sub, m_sub, p.mant);
    let e = widened_exp(b, &p, sh, 16383 - 1022);
    let quiet = quiet_bit(b, &p, 47);
    let e = opi(b, BinOp::Shl, e, 48);
    let hi = op(b, BinOp::Or, p.sign, e);
    let hi = op(b, BinOp::Or, hi, quiet);
    let m_hi = opi(b, BinOp::Shru, m, 4);
    let hi = op(b, BinOp::Or, hi, m_hi);
    let lo = opi(b, BinOp::Shl, m, 60);
    (lo, hi)
}

/// `softfp::f64_to_f80`: the fraction and the sign and exponent.
fn widen_f80(b: &mut SsaBuilder, x: ValueId) -> (ValueId, ValueId) {
    let p = f64_parts(b, x);
    let sh = clz(b, p.mant);
    let f_sub = op(b, BinOp::Shl, p.mant, sh);
    let f_norm = opi(b, BinOp::Shl, p.mant, 11);
    let f_norm = opi(b, BinOp::Or, f_norm, SIGN);
    let frac = pick(b, p.is_sub, f_sub, f_norm);
    let quiet = quiet_bit(b, &p, 62);
    let frac = op(b, BinOp::Or, frac, quiet);
    let e = widened_exp(b, &p, sh, 16383 - 1023 + 12);
    let sign = opi(b, BinOp::Shru, p.sign, 48);
    let sign_exp = op(b, BinOp::Or, sign, e);
    (frac, sign_exp)
}

/// `softfp::round_to_f64` over `frac` with its integer bit at bit 63 and
/// the binary64 biased exponent `e64`.
fn round_to_f64(
    b: &mut SsaBuilder,
    sign: ValueId,
    e64: ValueId,
    frac: ValueId,
    sticky: ValueId,
) -> ValueId {
    let zero = b.imm(0);
    // Bits dropped below the 53-bit significand: 11, one more per binade
    // under the normal range; past 53 more the value rounds to zero.
    let under = imm_sub(b, 1, e64);
    let is_under = opi(b, BinOp::Gt, under, 0);
    let under = pick(b, is_under, under, zero);
    let tiny = opi(b, BinOp::Gt, under, 53);
    let under = pick_imm(b, tiny, 53, under);
    let guard_at = opi(b, BinOp::Add, under, 10);
    let t = op(b, BinOp::Shru, frac, guard_at);
    let sig = opi(b, BinOp::Shru, t, 1);
    let guard = opi(b, BinOp::And, t, 1);
    let below_sh = imm_sub(b, 64, guard_at);
    let below = op(b, BinOp::Shl, frac, below_sh);
    let below = opi(b, BinOp::Ne, below, 0);
    let odd = opi(b, BinOp::And, sig, 1);
    let tie = op(b, BinOp::Or, below, sticky);
    let tie = op(b, BinOp::Or, tie, odd);
    let round_up = op(b, BinOp::And, guard, tie);
    let normal = opi(b, BinOp::Gt, e64, 0);
    let e_field = opi(b, BinOp::Sub, e64, 1);
    let e_field = pick(b, normal, e_field, zero);
    // The significand keeps its integer bit at bit 52, so the sums carry
    // into the exponent, up to infinity.
    let r = opi(b, BinOp::Shl, e_field, 52);
    let r = op(b, BinOp::Add, r, sig);
    let r = op(b, BinOp::Add, r, round_up);
    let r = op(b, BinOp::Or, sign, r);
    let r = pick(b, tiny, sign, r);
    let ovf = opi(b, BinOp::Ge, e64, 0x7ff);
    let inf = opi(b, BinOp::Or, sign, EXP64_MAX);
    pick(b, ovf, inf, r)
}

/// `softfp::f128_to_f64` over the image's `(lo, hi)` halves.
fn narrow_f128(b: &mut SsaBuilder, lo: ValueId, hi: ValueId) -> ValueId {
    let sign = opi(b, BinOp::And, hi, SIGN);
    let e = opi(b, BinOp::Shru, hi, 48);
    let e = opi(b, BinOp::And, e, 0x7fff);
    let mh = opi(b, BinOp::And, hi, (1 << 48) - 1);
    let inf = opi(b, BinOp::Or, sign, EXP64_MAX);
    let m_top = opi(b, BinOp::Shl, mh, 4);
    let m_low = opi(b, BinOp::Shru, lo, 60);
    let m = op(b, BinOp::Or, m_top, m_low);
    let m = opi(b, BinOp::And, m, MANT52);
    let nan = opi(b, BinOp::Or, inf, 1 << 51);
    let nan = op(b, BinOp::Or, nan, m);
    let any = op(b, BinOp::Or, mh, lo);
    let is_nan = opi(b, BinOp::Ne, any, 0);
    let special = pick(b, is_nan, nan, inf);
    // A normal value's top 64 significand bits; the rest is sticky. A
    // subnormal binary128 value is below binary64's range.
    let f_top = opi(b, BinOp::Shl, mh, 15);
    let f_low = opi(b, BinOp::Shru, lo, 49);
    let frac = op(b, BinOp::Or, f_top, f_low);
    let frac = opi(b, BinOp::Or, frac, SIGN);
    let rest = opi(b, BinOp::And, lo, (1 << 49) - 1);
    let sticky = opi(b, BinOp::Ne, rest, 0);
    let e64 = opi(b, BinOp::Sub, e, 16383 - 1023);
    let r = round_to_f64(b, sign, e64, frac, sticky);
    let e_zero = opi(b, BinOp::Eq, e, 0);
    let r = pick(b, e_zero, sign, r);
    let e_max = opi(b, BinOp::Eq, e, 0x7fff);
    pick(b, e_max, special, r)
}

/// `softfp::f80_to_f64` over the fraction and the sign and exponent.
fn narrow_f80(b: &mut SsaBuilder, frac: ValueId, sign_exp: ValueId) -> ValueId {
    let sign = opi(b, BinOp::Shru, sign_exp, 15);
    let sign = opi(b, BinOp::Shl, sign, 63);
    let e = opi(b, BinOp::And, sign_exp, 0x7fff);
    let inf = opi(b, BinOp::Or, sign, EXP64_MAX);
    let m = opi(b, BinOp::Shru, frac, 11);
    let m = opi(b, BinOp::And, m, MANT52);
    let nan = opi(b, BinOp::Or, inf, 1 << 51);
    let nan = op(b, BinOp::Or, nan, m);
    let payload = opi(b, BinOp::Shl, frac, 1);
    let is_nan = opi(b, BinOp::Ne, payload, 0);
    let special = pick(b, is_nan, nan, inf);
    // A denormal reads as if its exponent field were 1.
    let e_zero = opi(b, BinOp::Eq, e, 0);
    let eff = pick_imm(b, e_zero, 1, e);
    let sh = clz(b, frac);
    let norm = op(b, BinOp::Shl, frac, sh);
    let e64 = op(b, BinOp::Sub, eff, sh);
    let e64 = opi(b, BinOp::Sub, e64, 16383 - 1023);
    let zero = b.imm(0);
    let r = round_to_f64(b, sign, e64, norm, zero);
    let f_zero = opi(b, BinOp::Eq, frac, 0);
    let r = pick(b, f_zero, sign, r);
    let e_max = opi(b, BinOp::Eq, e, 0x7fff);
    let r = pick(b, e_max, special, r);
    // An unnormal, a pseudo-infinity or a pseudo-NaN is the indefinite
    // QNaN, as `fstp m64` gives.
    let int_bit = opi(b, BinOp::Shru, frac, 63);
    let int_clear = opi(b, BinOp::Eq, int_bit, 0);
    let e_nz = opi(b, BinOp::Ne, e, 0);
    let invalid = op(b, BinOp::And, int_clear, e_nz);
    pick_imm(b, invalid, 0xfff8_0000_0000_0000_u64 as i64, r)
}
