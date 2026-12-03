//! Exact IEEE-754 half-precision (`float16`, `bfloat`) and arbitrary-precision
//! integer-to-float rounding routines shared by compile-time evaluation and IRgen.
//!
//! Pure `no_std` bit-level implementations matching IEEE-754 round-to-nearest-even
//! with zero double-rounding.

/// IEEE-754 floating-point format classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FloatKind {
    F16,
    Bf16,
    F32,
    F64,
}

impl FloatKind {
    pub fn bits(self) -> u8 {
        match self {
            FloatKind::F16 | FloatKind::Bf16 => 16,
            FloatKind::F32 => 32,
            FloatKind::F64 => 64,
        }
    }

    pub fn is_half(self) -> bool {
        matches!(self, FloatKind::F16 | FloatKind::Bf16)
    }

    pub fn is_bfloat(self) -> bool {
        self == FloatKind::Bf16
    }
}

/// Convert an IEEE-754 `f64` directly to binary16 (`float16`) bits using
/// round-to-nearest-even with zero double-rounding.
pub fn f64_to_f16_bits(v: f64) -> u16 {
    f64_to_half_bits(v, false)
}

/// Convert an IEEE-754 `f64` directly to `bfloat` (bf16) bits using
/// round-to-nearest-even with zero double-rounding.
pub fn f64_to_bf16_bits(v: f64) -> u16 {
    f64_to_half_bits(v, true)
}

fn f64_to_half_bits(v: f64, is_bfloat: bool) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 63) as u16) << 15;
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let mant = bits & 0x000f_ffff_ffff_ffff;

    let (bias, max_exp, mant_bits, inf_bits, qnan_bits): (i32, i32, u32, u16, u16) = if is_bfloat {
        (127, 255, 7, 0x7f80, 0x7fc0)
    } else {
        (15, 31, 10, 0x7c00, 0x7e00)
    };
    let drop = 52 - mant_bits;

    if exp == 0x7ff {
        return if mant != 0 {
            sign | qnan_bits
        } else {
            sign | inf_bits
        };
    }
    if exp == 0 {
        return sign;
    }

    let be = exp - 1023 + bias;
    if be >= max_exp {
        return sign | inf_bits;
    }
    if be >= 1 {
        let m = mant >> drop;
        let rem = mant & ((1u64 << drop) - 1);
        let half = 1u64 << (drop - 1);
        let round_up = rem > half || (rem == half && (m & 1) != 0);
        let res = (((be as u64) << mant_bits) | m) + u64::from(round_up);
        return sign | (res as u16);
    }

    // Subnormal or underflow.
    let shift = (1 - be) as u32 + drop;
    if shift >= 54 {
        return sign;
    }
    let full_mant = (1u64 << 52) | mant;
    let m = full_mant >> shift;
    let rem = full_mant & ((1u64 << shift) - 1);
    let half = 1u64 << (shift - 1);
    let round_up = rem > half || (rem == half && (m & 1) != 0);
    let res = m + u64::from(round_up);
    sign | (res as u16)
}

/// Convert IEEE-754 binary16 (`float16`) bits losslessly to `f64`.
pub fn f16_bits_to_f64(bits: u16) -> f64 {
    let sign = u64::from(bits >> 15) << 63;
    let exp = u32::from((bits >> 10) & 0x1f);
    let mant = u32::from(bits & 0x3ff);
    if exp == 0 {
        if mant == 0 {
            return f64::from_bits(sign);
        }
        // Subnormal: mant * 2^-24, normalize into exact f64.
        let lz = mant.leading_zeros() - 22; // 0..=9 (mant is 10-bit nonzero)
        let norm_mant = (mant << (lz + 1)) & 0x3ff;
        let f64_exp = u64::from(1023 - 14 - (lz + 1));
        return f64::from_bits(sign | (f64_exp << 52) | (u64::from(norm_mant) << 42));
    }
    if exp == 31 {
        if mant != 0 {
            return f64::from_bits(sign | 0x7ff8_0000_0000_0000 | (u64::from(mant) << 42));
        }
        return f64::from_bits(sign | 0x7ff0_0000_0000_0000);
    }
    let f64_exp = u64::from(exp + (1023 - 15));
    f64::from_bits(sign | (f64_exp << 52) | (u64::from(mant) << 42))
}

/// Convert `bfloat` (bf16) bits losslessly to `f64`.
pub fn bf16_bits_to_f64(bits: u16) -> f64 {
    let f32_bits = u32::from(bits) << 16;
    f64::from(f32::from_bits(f32_bits))
}

/// Convert an unsigned 128-bit magnitude with sign bit to exact IEEE-754 bits
/// (round-to-nearest-even, zero double-rounding) for any of `f16`/`bf16`/`f32`/`f64`.
fn u128_to_ieee_bits(mag: u128, neg: bool, exp_bits: u32, mant_bits: u32, bias: u32) -> u64 {
    let sign = if neg {
        1u64 << (exp_bits + mant_bits)
    } else {
        0
    };
    if mag == 0 {
        return sign;
    }
    let msb = 127 - mag.leading_zeros();
    let p = mant_bits + 1;
    let mut exp = msb + bias;
    let mant: u64 = if msb < p {
        (mag as u64) << (p - 1 - msb)
    } else {
        let shift = msb - (p - 1);
        let mut q = (mag >> shift) as u64;
        let rem = mag & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);
        let round_up = rem > half || (rem == half && (q & 1) != 0);
        q += u64::from(round_up);
        if q == (1u64 << p) {
            q >>= 1;
            exp += 1;
        }
        q
    };
    let max_exp = (1u32 << exp_bits) - 1;
    if exp >= max_exp {
        return sign | (u64::from(max_exp) << mant_bits);
    }
    sign | (u64::from(exp) << mant_bits) | (mant & ((1u64 << mant_bits) - 1))
}

pub fn u128_to_f64_exact(mag: u128, neg: bool) -> f64 {
    f64::from_bits(u128_to_ieee_bits(mag, neg, 11, 52, 1023))
}

pub fn u128_to_f32_exact(mag: u128, neg: bool) -> f32 {
    f32::from_bits(u128_to_ieee_bits(mag, neg, 8, 23, 127) as u32)
}

pub fn u128_to_f16_bits_exact(mag: u128, neg: bool) -> u16 {
    u128_to_ieee_bits(mag, neg, 5, 10, 15) as u16
}

pub fn u128_to_bf16_bits_exact(mag: u128, neg: bool) -> u16 {
    u128_to_ieee_bits(mag, neg, 8, 7, 127) as u16
}
