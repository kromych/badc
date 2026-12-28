//! The elementary functions at the ends of their domains, and rounded to the
//! target's significand and exponent range.

use super::{Equal, F128, FpEnv, Greater, Less, LongDoubleKind, rounded, signed};
use crate::math::wide::{pi, value};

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
    rounded(&value("pow", x, y), kind, fp)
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
        return signed(rounded(&value(base, x, y), kind, fp), neg);
    }
    if x.is_infinite() {
        return match base {
            "atan" => signed(rounded(&pi().shift(-1), kind, fp), neg),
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
            "acos" => return rounded(&pi().shift(-1), kind, fp),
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
    rounded(&value(base, x, y), kind, fp)
}
