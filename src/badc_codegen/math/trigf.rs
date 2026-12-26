//! Sine, cosine and tangent of a `float`, and their kernels.
//! Ported from the libm crate 0.2.16; the notices are in `src/badc_codegen/math/LICENSE`.

use super::rem_pio2_large;
use core::f64::consts::FRAC_PI_2;

const S1: f64 = -0.166666666416265235595;
const S2: f64 = 0.0083333293858894631756;
const S3: f64 = -0.000198393348360966317347;
const S4: f64 = 0.0000027183114939898219064;

/// `sin(x)` for `|x| <= pi/4`, rounded to `float`.
pub(super) fn k_sinf(x: f64) -> f32 {
    let z = x * x;
    let w = z * z;
    let r = S3 + z * S4;
    let s = z * x;
    ((x + s * (S1 + z * S2)) + s * w * r) as f32
}

const C0: f64 = -0.499999997251031003120;
const C1: f64 = 0.0416666233237390631894;
const C2: f64 = -0.00138867637746099294692;
const C3: f64 = 0.0000243904487962774090654;

/// `cos(x)` for `|x| <= pi/4`, rounded to `float`.
pub(super) fn k_cosf(x: f64) -> f32 {
    let z = x * x;
    let w = z * z;
    let r = C2 + z * C3;
    (((1.0 + z * C0) + w * C1) + (w * z) * r) as f32
}

const T: [f64; 6] = [
    0.333331395030791399758,
    0.133392002712976742718,
    0.0533812378445670393523,
    0.0245283181166547278873,
    0.00297435743359967304927,
    0.00946564784943673166728,
];

/// `tan(x)`, or `-1 / tan(x)` when `odd`, for `|x| <= pi/4`, rounded to `float`.
pub(super) fn k_tanf(x: f64, odd: bool) -> f32 {
    let z = x * x;

    let mut r = T[4] + z * T[5];
    let t = T[2] + z * T[3];
    let w = z * z;
    let s = z * x;
    let u = T[0] + z * T[1];
    r = (x + s * u) + (s * w) * (t + w * r);
    (if odd { -1. / r } else { r }) as f32
}

const TOINT: f64 = 1.5 / f64::EPSILON;

const INV_PIO2: f64 = 6.36619772367581382433e-01;

const PIO2_1: f64 = 1.57079631090164184570e+00;

const PIO2_1T: f64 = 1.58932547735281966916e-08;

/// The quadrant `n` and `x - n * pi/2`.
pub(super) fn rem_pio2f(x: f32) -> (i32, f64) {
    let x64 = x as f64;

    let mut tx: [f64; 1] = [0.];
    let mut ty: [f64; 1] = [0.];

    let ix = x.to_bits() & 0x7fffffff;

    if ix < 0x4dc90fdb {
        let tmp = x64 * INV_PIO2 + TOINT;
        let f_n = tmp - TOINT;
        return (f_n as i32, x64 - f_n * PIO2_1 - f_n * PIO2_1T);
    }
    if ix >= 0x7f800000 {
        return (0, x64 - x64);
    }

    let sign = (x.to_bits() >> 31) != 0;
    let e0 = ((ix >> 23) - (0x7f + 23)) as i32;
    tx[0] = f32::from_bits(ix - (e0 << 23) as u32) as f64;
    let n = rem_pio2_large(&tx, &mut ty, e0, 0);
    if sign {
        return (-n, -ty[0]);
    }
    (n, ty[0])
}

const S1_PIO2: f64 = 1. * FRAC_PI_2;
const S2_PIO2: f64 = 2. * FRAC_PI_2;
const S3_PIO2: f64 = 3. * FRAC_PI_2;
const S4_PIO2: f64 = 4. * FRAC_PI_2;

pub fn sinf(x: f32) -> f32 {
    let x64 = x as f64;

    let mut ix = x.to_bits();
    let sign = (ix >> 31) != 0;
    ix &= 0x7fffffff;

    if ix <= 0x3f490fda {
        if ix < 0x39800000 {
            return x;
        }
        return k_sinf(x64);
    }
    if ix <= 0x407b53d1 {
        if ix <= 0x4016cbe3 {
            if sign {
                return -k_cosf(x64 + S1_PIO2);
            } else {
                return k_cosf(x64 - S1_PIO2);
            }
        }
        return k_sinf(if sign {
            -(x64 + S2_PIO2)
        } else {
            -(x64 - S2_PIO2)
        });
    }
    if ix <= 0x40e231d5 {
        if ix <= 0x40afeddf {
            if sign {
                return k_cosf(x64 + S3_PIO2);
            } else {
                return -k_cosf(x64 - S3_PIO2);
            }
        }
        return k_sinf(if sign { x64 + S4_PIO2 } else { x64 - S4_PIO2 });
    }

    if ix >= 0x7f800000 {
        return x - x;
    }

    let (n, y) = rem_pio2f(x);
    match n & 3 {
        0 => k_sinf(y),
        1 => k_cosf(y),
        2 => k_sinf(-y),
        _ => -k_cosf(y),
    }
}

const C1_PIO2: f64 = 1. * FRAC_PI_2;
const C2_PIO2: f64 = 2. * FRAC_PI_2;
const C3_PIO2: f64 = 3. * FRAC_PI_2;
const C4_PIO2: f64 = 4. * FRAC_PI_2;

pub fn cosf(x: f32) -> f32 {
    let x64 = x as f64;

    let mut ix = x.to_bits();
    let sign = (ix >> 31) != 0;
    ix &= 0x7fffffff;

    if ix <= 0x3f490fda {
        if ix < 0x39800000 {
            return 1.;
        }
        return k_cosf(x64);
    }
    if ix <= 0x407b53d1 {
        if ix > 0x4016cbe3 {
            return -k_cosf(if sign { x64 + C2_PIO2 } else { x64 - C2_PIO2 });
        } else if sign {
            return k_sinf(x64 + C1_PIO2);
        } else {
            return k_sinf(C1_PIO2 - x64);
        }
    }
    if ix <= 0x40e231d5 {
        if ix > 0x40afeddf {
            return k_cosf(if sign { x64 + C4_PIO2 } else { x64 - C4_PIO2 });
        } else if sign {
            return k_sinf(-x64 - C3_PIO2);
        } else {
            return k_sinf(x64 - C3_PIO2);
        }
    }

    if ix >= 0x7f800000 {
        return x - x;
    }

    let (n, y) = rem_pio2f(x);
    match n & 3 {
        0 => k_cosf(y),
        1 => k_sinf(-y),
        2 => -k_cosf(y),
        _ => k_sinf(y),
    }
}

const T1_PIO2: f64 = 1. * FRAC_PI_2;
const T2_PIO2: f64 = 2. * FRAC_PI_2;
const T3_PIO2: f64 = 3. * FRAC_PI_2;
const T4_PIO2: f64 = 4. * FRAC_PI_2;

pub fn tanf(x: f32) -> f32 {
    let x64 = x as f64;

    let mut ix = x.to_bits();
    let sign = (ix >> 31) != 0;
    ix &= 0x7fffffff;

    if ix <= 0x3f490fda {
        if ix < 0x39800000 {
            return x;
        }
        return k_tanf(x64, false);
    }
    if ix <= 0x407b53d1 {
        if ix <= 0x4016cbe3 {
            return k_tanf(if sign { x64 + T1_PIO2 } else { x64 - T1_PIO2 }, true);
        } else {
            return k_tanf(if sign { x64 + T2_PIO2 } else { x64 - T2_PIO2 }, false);
        }
    }
    if ix <= 0x40e231d5 {
        if ix <= 0x40afeddf {
            return k_tanf(if sign { x64 + T3_PIO2 } else { x64 - T3_PIO2 }, true);
        } else {
            return k_tanf(if sign { x64 + T4_PIO2 } else { x64 - T4_PIO2 }, false);
        }
    }

    if ix >= 0x7f800000 {
        return x - x;
    }

    let (n, y) = rem_pio2f(x);
    k_tanf(y, n & 1 != 0)
}
