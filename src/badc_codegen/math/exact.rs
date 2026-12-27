//! The operations whose results are exact or correctly rounded: rounding to
//! an integral value, sign, scaling and decomposition, remainders, square
//! root and fused multiply-add. An infinity or a NaN takes the path of the
//! libm crate 0.2.16, under the NaN rule of `super`, but rounding to an
//! integral value quiets a NaN, as ROUNDSD and FRINT do; the notices are in
//! `src/badc_codegen/math/LICENSE`.

use super::{first_nan, first_nanf};

const SIGN: u64 = 1 << 63;
const EXP: u64 = 0x7ff << 52;
const FRAC: u64 = (1 << 52) - 1;
const SIGN32: u32 = 1 << 31;
const EXP32: u32 = 0xff << 23;
const FRAC32: u32 = (1 << 23) - 1;

pub fn fabs(x: f64) -> f64 {
    x.abs()
}

pub fn fabsf(x: f32) -> f32 {
    x.abs()
}

pub fn copysign(x: f64, y: f64) -> f64 {
    x.copysign(y)
}

pub fn copysignf(x: f32, y: f32) -> f32 {
    x.copysign(y)
}

/// The unbiased exponent field: 1024 for an infinity or a NaN.
fn exponent(x: f64) -> i32 {
    ((x.to_bits() >> 52) & 0x7ff) as i32 - 1023
}

fn exponentf(x: f32) -> i32 {
    ((x.to_bits() >> 23) & 0xff) as i32 - 127
}

/// `x`, with no fraction bits, or a NaN quieted.
fn integral(x: f64) -> f64 {
    if x.is_nan() { first_nan(x, x) } else { x }
}

fn integralf(x: f32) -> f32 {
    if x.is_nan() { first_nanf(x, x) } else { x }
}

pub fn trunc(x: f64) -> f64 {
    let e = exponent(x);
    if e >= 52 {
        return integral(x);
    }
    let mask = if e < 0 { SIGN } else { !(FRAC >> e) };
    f64::from_bits(x.to_bits() & mask)
}

pub fn truncf(x: f32) -> f32 {
    let e = exponentf(x);
    if e >= 23 {
        return integralf(x);
    }
    let mask = if e < 0 { SIGN32 } else { !(FRAC32 >> e) };
    f32::from_bits(x.to_bits() & mask)
}

pub fn floor(x: f64) -> f64 {
    let (i, e) = (x.to_bits(), exponent(x));
    if e >= 52 {
        return integral(x);
    }
    if e >= 0 {
        let m = FRAC >> e;
        if i & m == 0 {
            return x;
        }
        let up = if x.is_sign_negative() { m } else { 0 };
        return f64::from_bits((i + up) & !m);
    }
    match () {
        _ if x.is_sign_positive() => 0.0,
        _ if i << 1 != 0 => -1.0,
        _ => x,
    }
}

pub fn floorf(x: f32) -> f32 {
    let (i, e) = (x.to_bits(), exponentf(x));
    if e >= 23 {
        return integralf(x);
    }
    if e >= 0 {
        let m = FRAC32 >> e;
        if i & m == 0 {
            return x;
        }
        let up = if x.is_sign_negative() { m } else { 0 };
        return f32::from_bits((i + up) & !m);
    }
    match () {
        _ if x.is_sign_positive() => 0.0,
        _ if i << 1 != 0 => -1.0,
        _ => x,
    }
}

pub fn ceil(x: f64) -> f64 {
    let (i, e) = (x.to_bits(), exponent(x));
    if e >= 52 {
        return integral(x);
    }
    if e >= 0 {
        let m = FRAC >> e;
        if i & m == 0 {
            return x;
        }
        let up = if x.is_sign_positive() { m } else { 0 };
        return f64::from_bits((i + up) & !m);
    }
    match () {
        _ if x.is_sign_negative() => -0.0,
        _ if i << 1 != 0 => 1.0,
        _ => x,
    }
}

pub fn ceilf(x: f32) -> f32 {
    let (i, e) = (x.to_bits(), exponentf(x));
    if e >= 23 {
        return integralf(x);
    }
    if e >= 0 {
        let m = FRAC32 >> e;
        if i & m == 0 {
            return x;
        }
        let up = if x.is_sign_positive() { m } else { 0 };
        return f32::from_bits((i + up) & !m);
    }
    match () {
        _ if x.is_sign_negative() => -0.0,
        _ if i << 1 != 0 => 1.0,
        _ => x,
    }
}

/// The nearest integral value, a half rounded away from zero. The addend is
/// the greatest `double` below one half, so a sum rounds up only past a half.
pub fn round(x: f64) -> f64 {
    trunc(x + copysign(0.5 - 0.25 * f64::EPSILON, x))
}

pub fn roundf(x: f32) -> f32 {
    truncf(x + copysignf(0.5 - 0.25 * f32::EPSILON, x))
}

pub fn fdim(x: f64, y: f64) -> f64 {
    match () {
        _ if x.is_nan() || y.is_nan() => first_nan(x, y),
        _ if x <= y => 0.0,
        _ => x - y,
    }
}

pub fn fdimf(x: f32, y: f32) -> f32 {
    match () {
        _ if x.is_nan() || y.is_nan() => first_nanf(x, y),
        _ if x <= y => 0.0,
        _ => x - y,
    }
}

/// The lesser argument, a NaN missing; of two NaNs, the first, quieted.
pub fn fmin(x: f64, y: f64) -> f64 {
    match () {
        _ if x.is_nan() && y.is_nan() => first_nan(x, y),
        _ if y.is_nan() || x < y => x,
        _ => y,
    }
}

pub fn fminf(x: f32, y: f32) -> f32 {
    match () {
        _ if x.is_nan() && y.is_nan() => first_nanf(x, y),
        _ if y.is_nan() || x < y => x,
        _ => y,
    }
}

pub fn fmax(x: f64, y: f64) -> f64 {
    match () {
        _ if x.is_nan() && y.is_nan() => first_nan(x, y),
        _ if x.is_nan() || x < y => y,
        _ => x,
    }
}

pub fn fmaxf(x: f32, y: f32) -> f32 {
    match () {
        _ if x.is_nan() && y.is_nan() => first_nanf(x, y),
        _ if x.is_nan() || x < y => y,
        _ => x,
    }
}

/// `x * 2^n`, rounded once: a scale out of range is applied in up to three
/// steps that keep each factor finite and normal.
pub fn scalbn(mut x: f64, mut n: i32) -> f64 {
    let x1p1023 = f64::from_bits(0x7fe0000000000000);
    let x1p_969 = f64::from_bits(0x0360000000000000);
    if n > 1023 {
        x *= x1p1023;
        n -= 1023;
        if n > 1023 {
            x *= x1p1023;
            n = (n - 1023).min(1023);
        }
    } else if n < -1022 {
        x *= x1p_969;
        n += 969;
        if n < -1022 {
            x *= x1p_969;
            n = (n + 969).max(-1022);
        }
    }
    x * f64::from_bits(((0x3ff + n) as u64) << 52)
}

pub fn scalbnf(mut x: f32, mut n: i32) -> f32 {
    let x1p127 = f32::from_bits(0x7f000000);
    let x1p_102 = f32::from_bits(0x0c800000);
    if n > 127 {
        x *= x1p127;
        n -= 127;
        if n > 127 {
            x *= x1p127;
            n = (n - 127).min(127);
        }
    } else if n < -126 {
        x *= x1p_102;
        n += 102;
        if n < -126 {
            x *= x1p_102;
            n = (n + 102).max(-126);
        }
    }
    x * f32::from_bits(((0x7f + n) as u32) << 23)
}

pub fn ldexp(x: f64, n: i32) -> f64 {
    scalbn(x, n)
}

/// The significand of a positive finite non-zero `double` as an integer
/// with its leading bit at bit 52, and the exponent of its last place.
fn significand(i: u64) -> (u64, i32) {
    match (i >> 52) as i32 {
        0 => {
            let shift = i.leading_zeros() - 11;
            (i << shift, -1074 - shift as i32)
        }
        e => (i & FRAC | 1 << 52, e - 1075),
    }
}

fn significandf(i: u32) -> (u32, i32) {
    match (i >> 23) as i32 {
        0 => {
            let shift = i.leading_zeros() - 8;
            (i << shift, -149 - shift as i32)
        }
        e => (i & FRAC32 | 1 << 23, e - 150),
    }
}

/// The square root, correctly rounded: the integer root of the significand
/// scaled to 118 bits has 59, the 53 kept, the rest and the remainder of
/// the root rounding them.
pub fn sqrt(x: f64) -> f64 {
    let i = x.to_bits();
    if i << 1 == 0 || i == EXP {
        return x;
    }
    if i > EXP {
        return f64::NAN;
    }
    let (mut m, mut e) = significand(i);
    if e & 1 != 0 {
        m <<= 1;
        e -= 1;
    }
    let n = u128::from(m) << 64;
    let r = n.isqrt();
    let (q, rest) = ((r >> 6) as u64, r & 63);
    let up = rest > 32 || (rest == 32 && (r * r != n || q & 1 != 0));
    let biased = (e - 64) / 2 + 6 + 52 + 1023;
    f64::from_bits((((biased - 1) as u64) << 52) + q + u64::from(up))
}

pub fn sqrtf(x: f32) -> f32 {
    let i = x.to_bits();
    if i << 1 == 0 || i == EXP32 {
        return x;
    }
    if i > EXP32 {
        return f32::NAN;
    }
    let (mut m, mut e) = significandf(i);
    if e & 1 == 0 {
        m <<= 1;
        e -= 1;
    }
    let n = u64::from(m) << 33;
    let r = n.isqrt();
    let (q, rest) = ((r >> 5) as u32, r & 31);
    let up = rest > 16 || (rest == 16 && (r * r != n || q & 1 != 0));
    let biased = (e - 33) / 2 + 5 + 23 + 127;
    f32::from_bits((((biased - 1) as u32) << 23) + q + u32::from(up))
}

/// A finite non-zero `double` as `m * 2^e`, `m` with its leading bit at
/// bit 53 and a guard bit below its last place.
#[derive(Clone, Copy)]
struct Norm {
    m: u64,
    e: i32,
    neg: bool,
}

impl Norm {
    /// The exponent past which a value was zero, an infinity or a NaN.
    const ZERO_INF_NAN: i32 = 2047 - 1076;

    fn new(x: f64) -> Self {
        let mut ix = x.to_bits();
        let mut e = ((ix >> 52) & 0x7ff) as i32;
        if e == 0 {
            let scaled = x * f64::from_bits((63 + 1023) << 52);
            ix = scaled.to_bits();
            e = ((ix >> 52) & 0x7ff) as i32;
            e = if e == 0 { 1 << 11 } else { e - 63 };
        }
        let m = (ix & FRAC | 1 << 52) << 1;
        Self {
            m,
            e: e - 1076,
            neg: x.is_sign_negative(),
        }
    }

    fn is_zero_nan_inf(self) -> bool {
        self.e >= Self::ZERO_INF_NAN
    }
}

/// `x * y + z` rounded once: the product and the aligned addend are summed
/// exactly in 128 bits, and the conversion of the leading 63 bits, a sticky
/// bit among them, rounds it.
pub fn fma(x: f64, y: f64, z: f64) -> f64 {
    let (nx, ny, nz) = (Norm::new(x), Norm::new(y), Norm::new(z));
    if nx.is_zero_nan_inf() || ny.is_zero_nan_inf() {
        return match x.is_nan() || y.is_nan() || z.is_nan() {
            true => first_nan(x, first_nan(y, z)),
            false => x * y + z,
        };
    }
    if nz.is_zero_nan_inf() {
        return if nz.e > Norm::ZERO_INF_NAN { x * y } else { z };
    }
    let product = u128::from(nx.m) * u128::from(ny.m);
    let (mut rlo, mut rhi) = (product as u64, (product >> 64) as u64);
    let mut e = nx.e + ny.e;
    let mut d = nz.e - e;
    let (zhi, zlo);
    if d > 0 {
        if d < 64 {
            zlo = nz.m << d;
            zhi = nz.m >> (64 - d);
        } else {
            zlo = 0;
            zhi = nz.m;
            d -= 64;
            e = nz.e - 64;
            if (1..64).contains(&d) {
                rlo = (rhi << (64 - d)) | (rlo >> d);
                rlo |= u64::from((rlo << (64 - d)) != 0);
                rhi >>= d;
            } else if d >= 64 {
                rlo = 1;
                rhi = 0;
            }
        }
    } else {
        zhi = 0;
        d = -d;
        zlo = match d {
            0 => nz.m,
            1..64 => (nz.m >> d) | u64::from((nz.m << (64 - d)) != 0),
            _ => 1,
        };
    }
    let mut neg = nx.neg ^ ny.neg;
    let mut rhi_nonzero = true;
    if neg == nz.neg {
        rlo = rlo.wrapping_add(zlo);
        rhi += zhi + u64::from(rlo < zlo);
    } else {
        let (res, borrow) = rlo.overflowing_sub(zlo);
        rlo = res;
        rhi = rhi.wrapping_sub(zhi.wrapping_add(u64::from(borrow)));
        if rhi >> 63 != 0 {
            rlo = rlo.wrapping_neg();
            rhi = rhi.wrapping_neg() - u64::from(rlo != 0);
            neg = !neg;
        }
        rhi_nonzero = rhi != 0;
    }
    if rhi_nonzero {
        e += 64;
        d = rhi.leading_zeros() as i32 - 1;
        rhi = (rhi << d) | (rlo >> (64 - d));
        rhi |= u64::from((rlo << d) != 0);
    } else if rlo != 0 {
        d = rlo.leading_zeros() as i32 - 1;
        rhi = if d < 0 {
            (rlo >> 1) | (rlo & 1)
        } else {
            rlo << d
        };
    } else {
        return x * y + z;
    }
    e -= d;
    let signed = |v: u64| if neg { -(v as i64) } else { v as i64 };
    let mut r = signed(rhi) as f64;
    if e < -1084 {
        if e == -1085 {
            let c = f64::from_bits(0x43e0000000000000).copysign(if neg { -1.0 } else { 1.0 });
            if r == c {
                return f64::MIN_POSITIVE.copysign(r);
            }
            if rhi << 53 != 0 {
                r = signed((rhi >> 1) | (rhi & 1) | (1 << 62)) as f64;
                r = 2.0 * r - c;
            }
        } else {
            let sticky = u64::from(rhi << 54 != 0);
            r = signed(((rhi >> 10) | sticky) << 10) as f64;
        }
    }
    scalbn(r, e)
}

/// The binary32 `fma`: the binary64 sum of the exact product, moved off a
/// binary32 tie it reached by rounding. The softfloat tests take it as their
/// oracle.
#[cfg(test)]
pub fn fmaf(x: f32, y: f32, z: f32) -> f32 {
    if x.is_nan() || y.is_nan() || z.is_nan() {
        return first_nanf(x, first_nanf(y, z));
    }
    let (xy, zb) = (f64::from(x) * f64::from(y), f64::from(z));
    let result = xy + zb;
    if result.is_nan() {
        return f32::NAN;
    }
    let ui = result.to_bits();
    if ui & 0x1fff_ffff != 0x1000_0000
        || ui & EXP == EXP
        || (result - xy == zb && result - zb == xy)
    {
        return result as f32;
    }
    let neg = ui & SIGN != 0;
    let err = if neg == (zb > xy) {
        xy - result + zb
    } else {
        zb - result + xy
    };
    f64::from_bits(if neg == (err < 0.0) { ui + 1 } else { ui - 1 }) as f32
}

/// A positive finite `double` as its significand, the implicit bit set
/// for a normal one, and its biased exponent less one, 0 for a subnormal.
fn split(bits: u64) -> (u64, u32) {
    let sat = bits.saturating_sub(1 << 52);
    (bits - (sat & EXP), (sat >> 52) as u32)
}

fn splitf(bits: u32) -> (u32, u32) {
    let sat = bits.saturating_sub(1 << 23);
    (bits - (sat & EXP32), sat >> 23)
}

/// The remainder of `x / y` truncated toward zero, which is exact.
pub fn fmod(x: f64, y: f64) -> f64 {
    let sx = x.to_bits() & SIGN;
    let (ux, uy) = (x.to_bits() & !SIGN, y.to_bits() & !SIGN);
    if x.is_nan() || y.is_nan() {
        return first_nan(x, y);
    }
    if ux & EXP == EXP || uy.wrapping_sub(1) & EXP == EXP {
        return (x * y) / (x * y);
    }
    if ux < uy {
        return x;
    }
    let ((num, ex), (div, ey)) = (split(ux), split(uy));
    let mut rem = num % div;
    let mut k = ex - ey;
    while k > 0 {
        let step = k.min(64);
        rem = ((u128::from(rem) << step) % u128::from(div)) as u64;
        k -= step;
    }
    if rem == 0 {
        return f64::from_bits(sx);
    }
    let shift = ey.min(52 - rem.ilog2());
    f64::from_bits(sx + (rem << shift) + (u64::from(ey - shift) << 52))
}

pub fn fmodf(x: f32, y: f32) -> f32 {
    let sx = x.to_bits() & SIGN32;
    let (ux, uy) = (x.to_bits() & !SIGN32, y.to_bits() & !SIGN32);
    if x.is_nan() || y.is_nan() {
        return first_nanf(x, y);
    }
    if ux & EXP32 == EXP32 || uy.wrapping_sub(1) & EXP32 == EXP32 {
        return (x * y) / (x * y);
    }
    if ux < uy {
        return x;
    }
    let ((num, ex), (div, ey)) = (splitf(ux), splitf(uy));
    let mut rem = num % div;
    let mut k = ex - ey;
    while k > 0 {
        let step = k.min(32);
        rem = ((u64::from(rem) << step) % u64::from(div)) as u32;
        k -= step;
    }
    if rem == 0 {
        return f32::from_bits(sx);
    }
    let shift = ey.min(23 - rem.ilog2());
    f32::from_bits(sx + (rem << shift) + ((ey - shift) << 23))
}
