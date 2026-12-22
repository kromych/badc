//! Folded arithmetic as the run-time code each function names; `tests::run::fold` checks both.

use crate::math::fabs;

/// `v` rounded to REAL(`k`), carried as an `f64`.
pub fn round_real_kind(v: f64, k: u8) -> f64 {
    if k == 4 { f64::from(v as f32) } else { v }
}

/// INTEGER to REAL(`k`) rounded once, as `FuncIrGen::to_f32` and `FuncIrGen::to_f64`.
pub fn real_of_int(i: i64, k: u8) -> f64 {
    if k == 4 {
        f64::from(i as f32)
    } else {
        i as f64
    }
}

/// A REAL(`k`) literal rounded once, as `decimal_bits` in `libc/lib/fortran_fmt.c`.
pub fn real_literal(text: &str, k: u8) -> Option<f64> {
    if k == 4 {
        text.parse::<f32>().ok().map(f64::from)
    } else {
        text.parse::<f64>().ok()
    }
}

/// REAL MODULO(a, p) by `fmod` and a sign fix, as `FuncIrGen::scalar_arith`.
pub fn modulo(a: f64, p: f64) -> f64 {
    let r = crate::math::fmod(a, p);
    if r == 0.0 {
        0.0
    } else if (r < 0.0) != (p < 0.0) {
        r + p
    } else {
        r
    }
}

/// One REAL MAX or MIN step, keeping the first of equal values, as `FuncIrGen::scalar_max_min`.
pub fn max_min(acc: f64, v: f64, is_max: bool) -> f64 {
    let ord = if is_max { v > acc } else { v < acc };
    if ord || (acc.is_nan() && !v.is_nan()) {
        v
    } else {
        acc
    }
}

/// COMPLEX(`k`) product rounded per operation, as `FuncIrGen::apply_scalar_binary`.
pub fn cmul(a: (f64, f64), b: (f64, f64), k: u8) -> (f64, f64) {
    if k == 4 {
        let (ar, ai, br, bi) = (a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32);
        (f64::from(ar * br - ai * bi), f64::from(ar * bi + ai * br))
    } else {
        (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
    }
}

/// COMPLEX division by Smith's method with scaling, as `__f90_cdiv8` (`ensure_cdiv8`).
pub fn cdiv(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    const HI: f64 = 1.0e300;
    const LO: f64 = 1.0e-300;
    let up = f64::from_bits((1023 + 108) << 52);
    let (ar, ai, br, bi) = (a.0, a.1, b.0, b.1);
    let a_fin = f64::is_finite(ar) && f64::is_finite(ai);
    let b_fin = f64::is_finite(br) && f64::is_finite(bi);
    if a_fin && (fabs(br) == f64::INFINITY || fabs(bi) == f64::INFINITY) {
        return (0.0, 0.0);
    }
    let (mut ear, mut eai, mut ebr, mut ebi, mut sc) = (ar, ai, br, bi, 1.0);
    if a_fin && (fabs(ar) > HI || fabs(ai) > HI) {
        (ear, eai, sc) = (ar * 0.25, ai * 0.25, 4.0);
    }
    if b_fin && (fabs(br) > HI || fabs(bi) > HI) {
        (ebr, ebi, sc) = (br * 0.25, bi * 0.25, sc * 0.25);
    } else if br == 0.0 && bi == 0.0 {
        // C99 G.5.1: (ar, ai) / (+/-0, +/-0) is copysign(Inf, br) * (ar, ai).
        let s = crate::math::copysign(f64::INFINITY, br);
        return (s * ar, s * ai);
    } else if b_fin && fabs(br) < LO && fabs(bi) < LO {
        (ebr, ebi, sc) = (br * up, bi * up, sc * up);
    }
    let (re, im) = if fabs(ebr) >= fabs(ebi) {
        let r = ebi / ebr;
        let d = ebr + ebi * r;
        ((ear + eai * r) / d, (eai - ear * r) / d)
    } else {
        let r = ebr / ebi;
        let d = ebi + ebr * r;
        ((ear * r + eai) / d, (eai * r - ear) / d)
    };
    (re * sc, im * sc)
}

/// REAL ** INTEGER with the `(1/x) ** -n` retry, as `__f90_rpowi8` (`ensure_rpowi8`).
pub fn rpowi(x: f64, n: i64) -> f64 {
    let powu = |mut base: f64, mut e: u64| {
        let mut acc = 1.0;
        while e > 0 {
            if e & 1 == 1 {
                acc *= base;
            }
            base *= base;
            e >>= 1;
        }
        acc
    };
    let e = n.wrapping_abs() as u64;
    let acc = powu(x, e);
    if n >= 0 {
        acc
    } else if !f64::is_finite(acc) && f64::is_finite(x) && x != 0.0 {
        powu(1.0 / x, e)
    } else {
        1.0 / acc
    }
}

/// COMPLEX ** INTEGER with the `(1/z) ** -n` retry, as `__f90_cpowi8` (`ensure_cpowi8`).
pub fn cpowi(z: (f64, f64), n: i64) -> (f64, f64) {
    let powu = |(mut br, mut bi): (f64, f64), mut e: u64| {
        let mut acc: Option<(f64, f64)> = None;
        while e > 0 {
            if e & 1 == 1 {
                acc = Some(match acc {
                    Some((ar, ai)) => (ar * br - ai * bi, ar * bi + ai * br),
                    None => (br, bi),
                });
            }
            e >>= 1;
            if e > 0 {
                let t = br * bi;
                (br, bi) = (br * br - bi * bi, t + t);
            }
        }
        acc.unwrap_or((1.0, 0.0))
    };
    let e = n.wrapping_abs() as u64;
    let acc = powu(z, e);
    if n >= 0 {
        return acc;
    }
    let bad = !f64::is_finite(acc.0) || !f64::is_finite(acc.1) || (acc.0 == 0.0 && acc.1 == 0.0);
    if bad && f64::is_finite(z.0) && f64::is_finite(z.1) && (z.0 != 0.0 || z.1 != 0.0) {
        powu(cdiv((1.0, 0.0), z), e)
    } else {
        cdiv((1.0, 0.0), acc)
    }
}
