//! The elementary and special functions of C17 7.12 to 288 bits. The result
//! is rounded once: by the interpreter as its floating environment says, and
//! to nearest where a call has constant arguments.

use crate::badc_codegen::softfloat::F128;
use core::cmp::Ordering::{Equal, Less};

mod real;
mod special;
pub use self::real::{Real, int, ln2, ln10, pi};

/// `m` and `e` of the magnitude `m * 2^e` of a finite value.
pub fn parts(x: F128) -> (u128, i32) {
    let bits = x.abs().to_bits();
    let exp = (bits >> 112) as i32;
    let m = (bits & ((1 << 112) - 1)) | (u128::from(exp != 0) << 112);
    (m, exp.max(1) - 16383 - 112)
}

fn atan(x: &Real) -> Real {
    let mut z = x.clone();
    for _ in 0..3 {
        z = z.div(&int(1).add(&int(1).add(&z.square()).sqrt()));
    }
    z.odd_series(true).shift(3)
}

/// The angle of the point (`x`, `y`) without the sign of `y`.
pub fn atan2(y: F128, x: F128) -> Real {
    let half_pi = pi().shift(-1);
    let acute = if y.is_zero() {
        int(0)
    } else if x.is_zero() {
        half_pi
    } else if x.is_infinite() && y.is_infinite() {
        half_pi.shift(-1)
    } else if x.is_infinite() {
        int(0)
    } else if y.is_infinite() {
        half_pi
    } else {
        atan(&Real::from_float(y.abs()).div(&Real::from_float(x.abs())))
    };
    if x.is_sign_negative() {
        pi().sub(&acute)
    } else {
        acute
    }
}

/// `x` to the power `y`, for finite values other than zero, `y` an integer if
/// `x` is negative.
fn power(x: F128, y: F128) -> Real {
    let odd = y.is_integral() && !(y % F128::from_f64(2.0)).is_zero();
    let a = Real::from_float(x.abs());
    let r = if y.is_integral() && y.abs().compare(F128::from_f64(128.0)) == Some(Less) {
        let mut n = y.abs().to_big().unwrap().low_u128();
        let mut factor = a;
        let mut product = int(1);
        while n != 0 {
            if n & 1 != 0 {
                product = product.mul(&factor);
            }
            n >>= 1;
            if n != 0 {
                factor = factor.square();
            }
        }
        if y.is_sign_negative() {
            int(1).div(&product)
        } else {
            product
        }
    } else {
        a.ln().mul(&Real::from_float(y)).exp()
    };
    if x.is_sign_negative() && odd {
        r.neg()
    } else {
        r
    }
}

fn trig(base: &str, x: &Real) -> Real {
    let (q, r) = x.quadrant();
    let (s, c) = r.sin_cos();
    let (s, c) = match q {
        0 => (s, c),
        1 => (c, s.neg()),
        2 => (s.neg(), c.neg()),
        _ => (c.neg(), s),
    };
    match base {
        "sin" => s,
        "cos" => c,
        _ => s.div(&c),
    }
}

/// The function `base` at finite arguments inside of its domain, where a zero
/// is one only if the value there is not.
pub fn value(base: &str, x: F128, y: F128) -> Real {
    let neg = x.is_sign_negative();
    let cmp = x.abs().compare(F128::ONE);
    let a = Real::from_float(x.abs());
    let v = Real::from_float(x);
    let unit = int(1);
    let odd = |u: Real| if neg { u.neg() } else { u };
    match base {
        "pow" => power(x, y),
        "atan2" => {
            let angle = atan2(x, y);
            if neg { angle.neg() } else { angle }
        }
        "sin" | "cos" | "tan" => trig(base, &v),
        "atan" => atan(&v),
        "asin" | "acos" => {
            let half_pi = pi().shift(-1);
            let asin = if cmp == Some(Equal) {
                odd(half_pi.clone())
            } else {
                atan(&v.div(&unit.sub(&v.square()).sqrt()))
            };
            if base == "acos" {
                half_pi.sub(&asin)
            } else {
                asin
            }
        }
        "sinh" | "cosh" | "tanh" => {
            let t = a.expm1();
            let e = t.add(&unit);
            let s = t.add(&t.div(&e)).shift(-1);
            let c = e.add(&unit.div(&e)).shift(-1);
            match base {
                "sinh" => odd(s),
                "cosh" => c,
                _ => odd(s.div(&c)),
            }
        }
        "asinh" => odd(a
            .add(&a.square().div(&unit.add(&unit.add(&a.square()).sqrt())))
            .log1p()),
        "acosh" => a.add(&a.square().sub(&unit).sqrt()).ln(),
        "atanh" => odd(a.clone().shift(1).div(&unit.sub(&a)).log1p().shift(-1)),
        "exp" => v.exp(),
        "exp2" if x.is_integral() && v.exponent() < 15 => {
            unit.shift(x.to_big().unwrap().low_u128() as i32)
        }
        "exp2" => v.mul(&ln2()).exp(),
        "exp10" => v.mul(&ln10()).exp(),
        "expm1" => v.expm1(),
        "log" => v.ln(),
        "log2" => v.ln().div(&ln2()),
        "log10" => v.ln().div(&ln10()),
        "log1p" => v.log1p(),
        "cbrt" => odd(a.cbrt()),
        "hypot" => a.square().add(&Real::from_float(y).square()).sqrt(),
        "erf" | "erfc" => special::erf(&v, base == "erfc"),
        "lgamma" | "tgamma" => special::gamma(&v, base == "lgamma"),
        _ => unreachable!("unhandled math function {base}"),
    }
}

/// The value of the function `base` at finite arguments, rounded once to the
/// nearest `double`, or `float`. `None` where a call does more than give it
/// (C17 7.12.1): outside of the domain, at a pole, and where the result is
/// subnormal or infinite; also for a zero whose sign `Real` does not hold.
pub fn constant(base: &str, x: f64, y: f64, is_f32: bool) -> Option<f64> {
    let is_integer = |v: f64| super::trunc(v) == v;
    let is_defined = match base {
        _ if !x.is_finite() || !y.is_finite() => false,
        "asin" => x != 0.0 && x.abs() <= 1.0,
        "acos" => x.abs() <= 1.0,
        "atanh" => x != 0.0 && x.abs() < 1.0,
        "acosh" => x >= 1.0,
        "log" | "log2" | "log10" => x > 0.0,
        "log1p" => x != 0.0 && x > -1.0,
        "tgamma" => x > 0.0 || !is_integer(x),
        "pow" => x > 0.0 || x < 0.0 && is_integer(y),
        "atan2" | "atan" | "sin" | "tan" | "sinh" | "tanh" | "asinh" | "cbrt" | "expm1" | "erf" => {
            x != 0.0
        }
        "cos" | "cosh" | "exp" | "exp2" | "erfc" => true,
        _ => false,
    };
    if !is_defined {
        return None;
    }
    value(base, F128::from_f64(x), F128::from_f64(y)).to_nearest(is_f32)
}
