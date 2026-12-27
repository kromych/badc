//! Exponentials of a `float`.
//! Ported from the libm crate 0.2.16; the notices are in `src/badc_codegen/math/LICENSE`.

use super::scalbnf;

const HALF: [f32; 2] = [0.5, -0.5];
const LN2_HI: f32 = 6.9314575195e-01;
const LN2_LO: f32 = 1.4286067653e-06;
const INV_LN2: f32 = 1.4426950216e+00;

const P1: f32 = 1.6666625440e-1;
const P2: f32 = -2.7667332906e-3;

pub fn expf(mut x: f32) -> f32 {
    let x1p127 = f32::from_bits(0x7f000000);
    let mut hx = x.to_bits();
    let sign = (hx >> 31) as i32;
    let signb: bool = sign != 0;
    hx &= 0x7fffffff;

    if hx >= 0x42aeac50 {
        if hx > 0x7f800000 {
            return x;
        }
        if (hx >= 0x42b17218) && (!signb) {
            x *= x1p127;
            return x;
        }
        if signb && hx >= 0x42cff1b5 {
            return 0.;
        }
    }

    let k: i32;
    let hi: f32;
    let lo: f32;
    if hx > 0x3eb17218 {
        if hx > 0x3f851592 {
            k = (INV_LN2 * x + HALF[sign as usize]) as i32;
        } else {
            k = 1 - sign - sign;
        }
        let kf = k as f32;
        hi = x - kf * LN2_HI;
        lo = kf * LN2_LO;
        x = hi - lo;
    } else if hx > 0x39000000 {
        k = 0;
        hi = x;
        lo = 0.;
    } else {
        return 1. + x;
    }

    let xx = x * x;
    let c = x - xx * (P1 + xx * P2);
    let y = 1. + (x * c / (2. - c) - lo + hi);
    if k == 0 { y } else { scalbnf(y, k) }
}

const TBLSIZE: usize = 16;

static EXP2FT: [u64; TBLSIZE] = [
    0x3fe6a09e667f3bcd,
    0x3fe7a11473eb0187,
    0x3fe8ace5422aa0db,
    0x3fe9c49182a3f090,
    0x3feae89f995ad3ad,
    0x3fec199bdd85529c,
    0x3fed5818dcfba487,
    0x3feea4afa2a490da,
    0x3ff0000000000000,
    0x3ff0b5586cf9890f,
    0x3ff172b83c7d517b,
    0x3ff2387a6e756238,
    0x3ff306fe0a31b715,
    0x3ff3dea64c123422,
    0x3ff4bfdad5362a27,
    0x3ff5ab07dd485429,
];

pub fn exp2f(mut x: f32) -> f32 {
    let redux = f32::from_bits(0x4b400000) / TBLSIZE as f32;
    let p1 = f32::from_bits(0x3f317218);
    let p2 = f32::from_bits(0x3e75fdf0);
    let p3 = f32::from_bits(0x3d6359a4);
    let p4 = f32::from_bits(0x3c1d964e);

    let x1p127 = f32::from_bits(0x7f000000);

    let ui = f32::to_bits(x);
    let ix = ui & 0x7fffffff;
    if ix > 0x42fc0000 {
        if ix > 0x7f800000 {
            return x;
        }
        if (0x43000000..0x80000000).contains(&ui) {
            x *= x1p127;
            return x;
        }
        if ui >= 0xc3160000 {
            return 0.0;
        }
    } else if ix <= 0x33000000 {
        return 1.0 + x;
    }

    let ui = f32::to_bits(x + redux);
    let mut i0 = ui;
    i0 += TBLSIZE as u32 / 2;
    let k = i0 / TBLSIZE as u32;
    let ukf = f64::from_bits(((0x3ff + k) as u64) << 52);
    i0 &= TBLSIZE as u32 - 1;
    let mut uf = f32::from_bits(ui);
    uf -= redux;
    let z: f64 = (x - uf) as f64;

    let r: f64 = f64::from_bits(EXP2FT[i0 as usize]);
    let t: f64 = r * z;
    let r: f64 = r + t * (p1 as f64 + z * p2 as f64) + t * (z * z) * (p3 as f64 + z * p4 as f64);

    (r * ukf) as f32
}

const EM1_LN2_HI: f32 = 6.9313812256e-01;
const EM1_LN2_LO: f32 = 9.0580006145e-06;

const Q1: f32 = -3.3333212137e-2;
const Q2: f32 = 1.5807170421e-3;

pub fn expm1f(mut x: f32) -> f32 {
    let x1p127 = f32::from_bits(0x7f000000);

    let mut hx = x.to_bits();
    let sign = (hx >> 31) != 0;
    hx &= 0x7fffffff;

    if hx >= 0x4195b844 {
        if hx > 0x7f800000 {
            return x;
        }
        if sign {
            return -1.;
        }
        if hx > 0x42b17217 {
            x *= x1p127;
            return x;
        }
    }

    let k: i32;
    let hi: f32;
    let lo: f32;
    let mut c = 0f32;

    if hx > 0x3eb17218 {
        if hx < 0x3F851592 {
            if !sign {
                hi = x - EM1_LN2_HI;
                lo = EM1_LN2_LO;
                k = 1;
            } else {
                hi = x + EM1_LN2_HI;
                lo = -EM1_LN2_LO;
                k = -1;
            }
        } else {
            k = (INV_LN2 * x + (if sign { -0.5 } else { 0.5 })) as i32;
            let t = k as f32;
            hi = x - t * EM1_LN2_HI;
            lo = t * EM1_LN2_LO;
        }
        x = hi - lo;
        c = (hi - x) - lo;
    } else if hx < 0x33000000 {
        return x;
    } else {
        k = 0;
    }

    let hfx = 0.5 * x;
    let hxs = x * hfx;
    let r1 = 1. + hxs * (Q1 + hxs * Q2);
    let t = 3. - r1 * hfx;
    let mut e = hxs * ((r1 - t) / (6. - x * t));
    if k == 0 {
        return x - (x * e - hxs);
    }
    e = x * (e - c) - c;
    e -= hxs;

    if k == -1 {
        return 0.5 * (x - e) - 0.5;
    }
    if k == 1 {
        if x < -0.25 {
            return -2. * (e - (x + 0.5));
        }
        return 1. + 2. * (x - e);
    }
    let twopk = f32::from_bits(((0x7f + k) << 23) as u32);
    if !(0..=56).contains(&k) {
        let mut y = x - e + 1.;
        if k == 128 {
            y = y * 2. * x1p127;
        } else {
            y *= twopk;
        }
        return y - 1.;
    }
    let uf = f32::from_bits(((0x7f - k) << 23) as u32);
    if k < 23 {
        (x - e + (1. - uf)) * twopk
    } else {
        (x - (e + uf) + 1.) * twopk
    }
}
