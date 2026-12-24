//! Range reduction and elementary functions. Evaluate on finite arguments
//! and round once to the target's significand and exponent range.

use super::real::{Real, int, ln2, ln10, pi};
use super::special;
use super::{Equal, F128, FpEnv, Greater, Less, LongDoubleKind, signed};

fn atan(x: &Real) -> Real {
    let mut z = x.clone();
    for _ in 0..3 {
        z = z.div(&int(1).add(&int(1).add(&z.square()).sqrt()));
    }
    z.odd_series(true).shift(3)
}

fn atan2(y: F128, x: F128) -> Real {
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

fn power(x: F128, y: F128, kind: LongDoubleKind, fp: &mut FpEnv) -> F128 {
    if y.is_zero() || x.eq_value(F128::ONE) {
        return F128::ONE;
    }
    if x.is_nan() || y.is_nan() {
        return x.add(y, kind.format());
    }
    if y.is_infinite() {
        let cmp = x.abs().compare(F128::ONE);
        return if cmp == Some(Equal) {
            F128::ONE
        } else if (cmp == Some(Greater)) != y.is_sign_negative() {
            F128::INFINITY
        } else {
            F128::ZERO
        };
    }
    let odd = y.is_integral() && !(y % F128::from_f64(2.0)).is_zero();
    let negative = x.is_sign_negative() && odd;
    if x.is_zero() || x.is_infinite() {
        let infinite = x.is_zero() == y.is_sign_negative();
        return signed(if infinite { F128::INFINITY } else { F128::ZERO }, negative);
    }
    if x.is_sign_negative() && !y.is_integral() {
        return F128::NAN;
    }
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
    if negative { r.neg() } else { r }.round(kind, fp)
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

pub(super) fn compute(base: &str, x: F128, y: F128, kind: LongDoubleKind, fp: &mut FpEnv) -> F128 {
    let neg = x.is_sign_negative();
    let zero = F128::ZERO;
    let inf = F128::INFINITY;
    let one = F128::ONE;
    let cmp = x.abs().compare(one);
    if base == "pow" {
        return power(x, y, kind, fp);
    }
    if base == "hypot" && (x.is_infinite() || y.is_infinite()) {
        return inf;
    }
    if x.is_nan() || y.is_nan() {
        return x.add(y, kind.format());
    }
    if base == "atan2" {
        let angle = atan2(x, y);
        let r = if neg { angle.neg() } else { angle }.round(kind, fp);
        return signed(r, neg);
    }
    if x.is_infinite() {
        return match base {
            "atan" => signed(pi().shift(-1).round(kind, fp), neg),
            "exp" | "exp2" | "exp10" if neg => zero,
            "expm1" if neg => -one,
            "sinh" | "asinh" | "cbrt" => x,
            "cosh" | "lgamma" => inf,
            "erf" | "tanh" => signed(one, neg),
            "erfc" => {
                if neg {
                    F128::from_f64(2.0)
                } else {
                    zero
                }
            }
            "sin" | "cos" | "tan" | "asin" | "acos" | "atanh" => F128::NAN,
            _ if neg => F128::NAN,
            _ => inf,
        };
    }
    if x.is_zero() {
        match base {
            "exp" | "exp2" | "exp10" | "cos" | "cosh" | "erfc" => return one,
            "log" | "log2" | "log10" => return -inf,
            "tgamma" => return signed(inf, neg),
            "lgamma" => return inf,
            "acosh" => return F128::NAN,
            "acos" => return pi().shift(-1).round(kind, fp),
            "hypot" => return y.abs(),
            _ => return x,
        }
    }
    match base {
        "asin" | "acos" | "atanh" if cmp == Some(Greater) => return F128::NAN,
        "acosh" if neg || cmp == Some(Less) => return F128::NAN,
        "atanh" if cmp == Some(Equal) => return signed(inf, neg),
        "log" | "log2" | "log10" if neg => return F128::NAN,
        "log1p" if neg && cmp == Some(Equal) => return -inf,
        "log1p" if neg && cmp == Some(Greater) => return F128::NAN,
        "tgamma" | "lgamma" if neg && x.is_integral() => {
            return if base == "tgamma" { F128::NAN } else { inf };
        }
        _ => (),
    }
    if matches!(base, "lgamma" | "tgamma") && (x.eq_value(one) || x.eq_value(F128::from_f64(2.0))) {
        return if base == "lgamma" { zero } else { one };
    }
    let a = Real::from_float(x.abs());
    let v = Real::from_float(x);
    let unit = int(1);
    let odd = |u: Real| if neg { u.neg() } else { u };
    let r = match base {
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
        _ => unreachable!("unhandled wide math function {base}l"),
    };
    r.round(kind, fp)
}
