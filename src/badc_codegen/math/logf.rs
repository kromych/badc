//! Logarithms of a `float`.
//! Ported from the libm crate 0.2.16; the notices are in `src/badc_codegen/math/LICENSE`.

const LN2_HI: f32 = 6.9313812256e-01;
const LN2_LO: f32 = 9.0580006145e-06;

const LG1: f32 = 0.66666662693;
const LG2: f32 = 0.40000972152;
const LG3: f32 = 0.28498786688;
const LG4: f32 = 0.24279078841;

pub fn logf(mut x: f32) -> f32 {
    let x1p25 = f32::from_bits(0x4c000000);

    let mut ix = x.to_bits();
    let mut k = 0i32;

    if (ix < 0x00800000) || ((ix >> 31) != 0) {
        if ix << 1 == 0 {
            return -1. / (x * x);
        }
        if (ix >> 31) != 0 {
            return (x - x) / 0.;
        }

        k -= 25;
        x *= x1p25;
        ix = x.to_bits();
    } else if ix >= 0x7f800000 {
        return x;
    } else if ix == 0x3f800000 {
        return 0.;
    }

    ix += 0x3f800000 - 0x3f3504f3;
    k += ((ix >> 23) as i32) - 0x7f;
    ix = (ix & 0x007fffff) + 0x3f3504f3;
    x = f32::from_bits(ix);

    let f = x - 1.;
    let s = f / (2. + f);
    let z = s * s;
    let w = z * z;
    let t1 = w * (LG2 + w * LG4);
    let t2 = z * (LG1 + w * LG3);
    let r = t2 + t1;
    let hfsq = 0.5 * f * f;
    let dk = k as f32;
    s * (hfsq + r) + dk * LN2_LO - hfsq + f + dk * LN2_HI
}

const IVLN10HI: f32 = 4.3432617188e-01;
const IVLN10LO: f32 = -3.1689971365e-05;
const LOG10_2HI: f32 = 3.0102920532e-01;
const LOG10_2LO: f32 = 7.9034151668e-07;

pub fn log10f(mut x: f32) -> f32 {
    let x1p25f = f32::from_bits(0x4c000000);

    let mut ui: u32 = x.to_bits();

    let mut hi: f32;

    let mut ix: u32;
    let mut k: i32;

    ix = ui;
    k = 0;
    if ix < 0x00800000 || (ix >> 31) > 0 {
        if ix << 1 == 0 {
            return -1. / (x * x);
        }
        if (ix >> 31) > 0 {
            return (x - x) / 0.0;
        }

        k -= 25;
        x *= x1p25f;
        ui = x.to_bits();
        ix = ui;
    } else if ix >= 0x7f800000 {
        return x;
    } else if ix == 0x3f800000 {
        return 0.;
    }

    ix += 0x3f800000 - 0x3f3504f3;
    k += (ix >> 23) as i32 - 0x7f;
    ix = (ix & 0x007fffff) + 0x3f3504f3;
    ui = ix;
    x = f32::from_bits(ui);

    let f: f32 = x - 1.0;
    let s: f32 = f / (2.0 + f);
    let z: f32 = s * s;
    let w: f32 = z * z;
    let t1: f32 = w * (LG2 + w * LG4);
    let t2: f32 = z * (LG1 + w * LG3);
    let r: f32 = t2 + t1;
    let hfsq: f32 = 0.5 * f * f;

    hi = f - hfsq;
    ui = hi.to_bits();
    ui &= 0xfffff000;
    hi = f32::from_bits(ui);
    let lo: f32 = f - hi - hfsq + s * (hfsq + r);
    let dk: f32 = k as f32;
    dk * LOG10_2LO + (lo + hi) * IVLN10LO + lo * IVLN10HI + hi * IVLN10HI + dk * LOG10_2HI
}

pub fn log1pf(x: f32) -> f32 {
    let mut ui: u32 = x.to_bits();

    let mut f: f32 = 0.;
    let mut c: f32 = 0.;

    let mut iu: u32;
    let mut k: i32;

    let ix: u32 = ui;
    k = 1;
    if ix < 0x3ed413d0 || (ix >> 31) > 0 {
        if ix >= 0xbf800000 {
            if x == -1. {
                return x / 0.0;
            }
            return (x - x) / 0.0;
        }
        if ix << 1 < 0x33800000 << 1 {
            return x;
        }
        if ix <= 0xbe95f619 {
            k = 0;
            c = 0.;
            f = x;
        }
    } else if ix >= 0x7f800000 {
        return x;
    }
    if k > 0 {
        ui = (1. + x).to_bits();
        iu = ui;
        iu += 0x3f800000 - 0x3f3504f3;
        k = (iu >> 23) as i32 - 0x7f;

        if k < 25 {
            c = if k >= 2 {
                1. - (f32::from_bits(ui) - x)
            } else {
                x - (f32::from_bits(ui) - 1.)
            };
            c /= f32::from_bits(ui);
        } else {
            c = 0.;
        }

        iu = (iu & 0x007fffff) + 0x3f3504f3;
        ui = iu;
        f = f32::from_bits(ui) - 1.;
    }
    let s: f32 = f / (2.0 + f);
    let z: f32 = s * s;
    let w: f32 = z * z;
    let t1: f32 = w * (LG2 + w * LG4);
    let t2: f32 = z * (LG1 + w * LG3);
    let r: f32 = t2 + t1;
    let hfsq: f32 = 0.5 * f * f;
    let dk: f32 = k as f32;
    s * (hfsq + r) + (dk * LN2_LO + c) - hfsq + f + dk * LN2_HI
}

const IVLN2HI: f32 = 1.4428710938e+00;
const IVLN2LO: f32 = -1.7605285393e-04;

pub fn log2f(mut x: f32) -> f32 {
    let x1p25f = f32::from_bits(0x4c000000);

    let mut ui: u32 = x.to_bits();

    let mut hi: f32;

    let mut ix: u32;
    let mut k: i32;

    ix = ui;
    k = 0;
    if ix < 0x00800000 || (ix >> 31) > 0 {
        if ix << 1 == 0 {
            return -1. / (x * x);
        }
        if (ix >> 31) > 0 {
            return (x - x) / 0.0;
        }

        k -= 25;
        x *= x1p25f;
        ui = x.to_bits();
        ix = ui;
    } else if ix >= 0x7f800000 {
        return x;
    } else if ix == 0x3f800000 {
        return 0.;
    }

    ix += 0x3f800000 - 0x3f3504f3;
    k += (ix >> 23) as i32 - 0x7f;
    ix = (ix & 0x007fffff) + 0x3f3504f3;
    ui = ix;
    x = f32::from_bits(ui);

    let f: f32 = x - 1.0;
    let s: f32 = f / (2.0 + f);
    let z: f32 = s * s;
    let w: f32 = z * z;
    let t1: f32 = w * (LG2 + w * LG4);
    let t2: f32 = z * (LG1 + w * LG3);
    let r: f32 = t2 + t1;
    let hfsq: f32 = 0.5 * f * f;

    hi = f - hfsq;
    ui = hi.to_bits();
    ui &= 0xfffff000;
    hi = f32::from_bits(ui);
    let lo: f32 = f - hi - hfsq + s * (hfsq + r);
    (lo + hi) * IVLN2LO + lo * IVLN2HI + hi * IVLN2HI + k as f32
}
