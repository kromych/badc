//! Hyperbolic functions of a `float` and their inverses.
//! Ported from the libm crate 0.2.16; the notices are in `src/badc_codegen/math/LICENSE`.

use super::{expf, expm1f, log1pf, logf, sqrtf};

pub fn sinhf(x: f32) -> f32 {
    let mut h = 0.5f32;
    let mut ix = x.to_bits();
    if (ix >> 31) != 0 {
        h = -h;
    }

    ix &= 0x7fffffff;
    let absx = f32::from_bits(ix);
    let w = ix;

    if w < 0x42b17217 {
        let t = expm1f(absx);
        if w < 0x3f800000 {
            if w < (0x3f800000 - (12 << 23)) {
                return x;
            }
            return h * (2. * t - t * t / (t + 1.));
        }
        return h * (t + t / (t + 1.));
    }

    2. * h * k_expo2f(absx)
}

pub fn coshf(mut x: f32) -> f32 {
    let mut ix = x.to_bits();
    ix &= 0x7fffffff;
    x = f32::from_bits(ix);
    let w = ix;

    if w < 0x3f317217 {
        if w < (0x3f800000 - (12 << 23)) {
            return 1.;
        }
        let t = expm1f(x);
        return 1. + t * t / (2. * (1. + t));
    }

    if w < 0x42b17217 {
        let t = expf(x);
        return 0.5 * (t + 1. / t);
    }

    k_expo2f(x)
}

pub fn tanhf(mut x: f32) -> f32 {
    let mut ix = x.to_bits();
    let sign = (ix >> 31) != 0;
    ix &= 0x7fffffff;
    x = f32::from_bits(ix);
    let w = ix;

    let tt = if w > 0x3f0c9f54 {
        if w > 0x41200000 {
            1. + 0. / x
        } else {
            let t = expm1f(2. * x);
            1. - 2. / (t + 2.)
        }
    } else if w > 0x3e82c578 {
        let t = expm1f(2. * x);
        t / (t + 2.)
    } else if w >= 0x00800000 {
        let t = expm1f(-2. * x);
        -t / (t + 2.)
    } else {
        x
    };
    if sign { -tt } else { tt }
}

const LN2: f32 = 0.693147180559945309417232121458176568;

pub fn asinhf(mut x: f32) -> f32 {
    let u = x.to_bits();
    let i = u & 0x7fffffff;
    let sign = (u >> 31) != 0;

    x = f32::from_bits(i);

    if i >= 0x3f800000 + (12 << 23) {
        x = logf(x) + LN2;
    } else if i >= 0x3f800000 + (1 << 23) {
        x = logf(2.0 * x + 1.0 / (sqrtf(x * x + 1.0) + x));
    } else if i >= 0x3f800000 - (12 << 23) {
        x = log1pf(x + x * x / (sqrtf(x * x + 1.0) + 1.0));
    }

    if sign { -x } else { x }
}

pub fn acoshf(x: f32) -> f32 {
    let u = x.to_bits();
    let a = u & 0x7fffffff;

    if a < 0x3f800000 + (1 << 23) {
        return log1pf(x - 1.0 + sqrtf((x - 1.0) * (x - 1.0) + 2.0 * (x - 1.0)));
    }
    // The sign bit sends x <= -2 to the last branch, whose log gives NaN.
    if u < 0x3f800000 + (12 << 23) {
        return logf(2.0 * x - 1.0 / (x + sqrtf(x * x - 1.0)));
    }

    logf(x) + LN2
}

pub fn atanhf(mut x: f32) -> f32 {
    let mut u = x.to_bits();
    let sign = (u >> 31) != 0;

    u &= 0x7fffffff;
    x = f32::from_bits(u);

    if u < 0x3f800000 - (1 << 23) {
        if u < 0x3f800000 - (32 << 23) {
        } else {
            x = 0.5 * log1pf(2.0 * x + 2.0 * x * x / (1.0 - x));
        }
    } else {
        x = 0.5 * log1pf(2.0 * (x / (1.0 - x)));
    }

    if sign { -x } else { x }
}

const K: i32 = 235;

/// `exp(x) / 2` for an `x` past the range of `expf`.
pub(super) fn k_expo2f(x: f32) -> f32 {
    let k_ln2 = f32::from_bits(0x4322e3bc);

    let scale = f32::from_bits(((0x7f + K / 2) as u32) << 23);

    expf(x - k_ln2) * scale * scale
}
