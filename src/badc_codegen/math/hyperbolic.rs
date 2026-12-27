//! Hyperbolic functions of a `double` and their inverses.
//! Ported from the libm crate 0.2.16; the notices are in `src/badc_codegen/math/LICENSE`.

use super::{exp, expm1, log, log1p, sqrt};

pub fn sinh(x: f64) -> f64 {
    let mut uf: f64 = x;
    let mut ui: u64 = f64::to_bits(uf);

    let t: f64;
    let mut h: f64;

    h = 0.5;
    if ui >> 63 != 0 {
        h = -h;
    }

    ui &= !1 / 2;
    uf = f64::from_bits(ui);
    let absx: f64 = uf;
    let w: u32 = (ui >> 32) as u32;

    if w < 0x40862e42 {
        t = expm1(absx);
        if w < 0x3ff00000 {
            if w < 0x3ff00000 - (26 << 20) {
                return x;
            }
            return h * (2.0 * t - t * t / (t + 1.0));
        }

        return h * (t + t / (t + 1.0));
    }

    t = 2.0 * h * k_expo2(absx);
    t
}

pub fn cosh(mut x: f64) -> f64 {
    let mut ix = x.to_bits();
    ix &= 0x7fffffffffffffff;
    x = f64::from_bits(ix);
    let w = ix >> 32;

    if w < 0x3fe62e42 {
        if w < 0x3ff00000 - (26 << 20) {
            return 1.;
        }
        let t = expm1(x);
        return 1. + t * t / (2. * (1. + t));
    }

    if w < 0x40862e42 {
        let t = exp(x);

        return 0.5 * (t + 1. / t);
    }

    k_expo2(x)
}

pub fn tanh(mut x: f64) -> f64 {
    let mut uf: f64 = x;
    let mut ui: u64 = f64::to_bits(uf);

    let mut t: f64;

    let sign: bool = ui >> 63 != 0;
    ui &= !1 / 2;
    uf = f64::from_bits(ui);
    x = uf;
    let w: u32 = (ui >> 32) as u32;

    if w > 0x3fe193ea {
        if w > 0x40340000 {
            t = 1.0 - 0.0 / x;
        } else {
            t = expm1(2.0 * x);
            t = 1.0 - 2.0 / (t + 2.0);
        }
    } else if w > 0x3fd058ae {
        t = expm1(2.0 * x);
        t = t / (t + 2.0);
    } else if w >= 0x00100000 {
        t = expm1(-2.0 * x);
        t = -t / (t + 2.0);
    } else {
        t = x;
    }

    if sign { -t } else { t }
}

const LN2: f64 = 0.693147180559945309417232121458176568;

pub fn asinh(mut x: f64) -> f64 {
    let mut u = x.to_bits();
    let e = ((u >> 52) as usize) & 0x7ff;
    let sign = (u >> 63) != 0;

    u &= (!0) >> 1;
    x = f64::from_bits(u);

    if e >= 0x3ff + 26 {
        x = log(x) + LN2;
    } else if e > 0x3ff {
        x = log(2.0 * x + 1.0 / (sqrt(x * x + 1.0) + x));
    } else if e >= 0x3ff - 26 {
        x = log1p(x + x * x / (sqrt(x * x + 1.0) + 1.0));
    }

    if sign { -x } else { x }
}

pub fn acosh(x: f64) -> f64 {
    let u = x.to_bits();
    let e = ((u >> 52) as usize) & 0x7ff;

    if e < 0x3ff + 1 {
        return log1p(x - 1.0 + sqrt((x - 1.0) * (x - 1.0) + 2.0 * (x - 1.0)));
    }
    // The sign bit sends x <= -2 to the last branch, whose log gives NaN.
    if u >> 52 < 0x3ff + 26 {
        return log(2.0 * x - 1.0 / (x + sqrt(x * x - 1.0)));
    }

    log(x) + LN2
}

pub fn atanh(x: f64) -> f64 {
    let u = x.to_bits();
    let e = ((u >> 52) as usize) & 0x7ff;
    let sign = (u >> 63) != 0;

    let mut y = f64::from_bits(u & 0x7fff_ffff_ffff_ffff);

    if e < 0x3ff - 1 {
        if e < 0x3ff - 32 {
        } else {
            y = 0.5 * log1p(2.0 * y + 2.0 * y * y / (1.0 - y));
        }
    } else {
        y = 0.5 * log1p(2.0 * (y / (1.0 - y)));
    }

    if sign { -y } else { y }
}

const K: i32 = 2043;

/// `exp(x) / 2` for an `x` past the range of `exp`.
pub(super) fn k_expo2(x: f64) -> f64 {
    let k_ln2 = f64::from_bits(0x40962066151add8b);

    let scale = f64::from_bits(((((0x3ff + K / 2) as u32) << 20) as u64) << 32);

    exp(x - k_ln2) * scale * scale
}
