//! The x87 and binary128 variants of C17 7.12. A binary128 value represents
//! every x87 input exactly, including subnormals.
use super::super::{host_index, strtox};
use super::{
    C5Error, Memory,
    fenv::{DIVBYZERO, FpEnv, INEXACT, INVALID, OVERFLOW, Round, UNDERFLOW},
};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::{F128, Format};
use crate::badc_codegen::target::LongDoubleKind;
use alloc::format;
use core::cmp::Ordering::{Equal, Greater, Less};

mod elementary;
use crate::math::wide::{Real, parts};

fn signed(x: F128, negative: bool) -> F128 {
    if negative { -x.abs() } else { x.abs() }
}

/// `r` in the format of `kind`, rounded as the environment says.
fn rounded(r: &Real, kind: LongDoubleKind, fp: &mut FpEnv) -> F128 {
    let Some((negative, high, e, sticky)) = r.leading() else {
        return F128::ZERO;
    };
    let fmt = strtox::long_double_format(kind);
    let r = fp.round_to(negative, high, e, sticky, fmt);
    F128::from_image(fmt.encode(negative, r), kind.format())
}

fn ilogb(x: F128) -> i32 {
    let (m, e) = parts(x);
    e + 127 - m.leading_zeros() as i32
}

fn scale(x: F128, n: i64, kind: LongDoubleKind, fp: &mut FpEnv) -> F128 {
    if !x.is_finite() || x.is_zero() {
        return x.quieted();
    }
    let (m, e) = parts(x);
    let fmt = strtox::long_double_format(kind);
    let neg = x.is_sign_negative();
    let rounded = fp.round_to(neg, m, e + n.clamp(-40000, 40000) as i32, false, fmt);
    F128::from_image(fmt.encode(neg, rounded), kind.format())
}

pub(super) fn next(x: F128, y: F128, fmt: Format, fp: &mut FpEnv) -> F128 {
    let Some(order) = x.compare(y) else {
        return x.add(y, fmt);
    };
    if order == Equal {
        return y;
    }
    let neg = if x.is_zero() {
        y.is_sign_negative()
    } else {
        x.is_sign_negative()
    };
    // The x87 format has an explicit integer bit. Its values are every
    // 2^49th binary128 encoding, including across a change of exponent.
    let image = if fmt.same_layout(Format::F80) {
        Format::F128
    } else {
        fmt
    };
    let step = 1u128 << (image.precision() - fmt.precision());
    let mag = x.abs().image(image);
    let bits = if (order == Less) != neg {
        mag + step
    } else {
        mag - step
    };
    let r = signed(F128::from_image(bits, image), neg);
    if r.is_infinite() {
        fp.flags |= OVERFLOW | INEXACT;
    } else if r.is_zero() || r.is_subnormal_in(fmt) {
        fp.flags |= UNDERFLOW | INEXACT;
    }
    r
}

fn rint(x: F128, fp: &mut FpEnv, raise: bool) -> F128 {
    if !x.is_finite() || x.is_integral() {
        return x.quieted();
    }
    if raise {
        fp.flags |= INEXACT;
    }
    match fp.round {
        Round::Zero => x.trunc(),
        Round::Up => x.ceil(),
        Round::Down => x.floor(),
        Round::Nearest => {
            let i = x.trunc();
            let frac = x.sub(i, Format::F128).abs();
            if frac.eq_value(F128::from_f64(0.5)) && (i % F128::from_f64(2.0)).is_zero() {
                i
            } else {
                x.round()
            }
        }
    }
}

// The quotient can be more than 32000 bits long. Only its low bits
// determine a tie and the signed quotient returned by remquo.
fn remquo(x: F128, y: F128, fmt: Format) -> (F128, i32) {
    let mut r = x.abs() % y.abs();
    if !r.is_finite() || y.is_infinite() || x.is_zero() {
        return (x.rem_in(y, fmt), 0);
    }
    let (a, e) = parts(x);
    let (b, f) = parts(y);
    let lhs = BigInt::from_u128(a).shl((e - f).max(0) as u64);
    let rhs = BigInt::from_u128(b).shl((f - e).max(0) as u64);
    let mut q = (lhs.div_rem(&rhs).unwrap().0.low_u128() & 7) as i32;
    let diff = y.abs().sub(r, fmt);
    if r.compare(diff) == Some(Greater) || (r.eq_value(diff) && q % 2 != 0) {
        q = (q + 1) & 7;
        r = -diff;
    }
    if x.is_sign_negative() {
        r = -r;
    }
    if x.is_sign_negative() != y.is_sign_negative() {
        q = -q;
    }
    (r, q)
}

fn sqrt(x: F128, fmt: Format, fp: &mut FpEnv) -> F128 {
    let root = x.sqrt(fmt);
    if !root.is_finite() || root.is_zero() {
        return root;
    }
    let delta = Real::from_float(root).square().sub(&Real::from_float(x));
    if delta.is_zero() {
        return root;
    }
    fp.flags |= INEXACT;
    match fp.round {
        Round::Up if delta.negative() => next(root, F128::INFINITY, fmt, fp),
        Round::Down | Round::Zero if !delta.negative() => next(root, F128::ZERO, fmt, fp),
        _ => root,
    }
}

fn fma(x: F128, y: F128, z: F128, kind: LongDoubleKind, fp: &mut FpEnv) -> F128 {
    if ![x, y, z].iter().all(|v| v.is_finite()) {
        return x.mul_add(y, z, kind.format());
    }
    let product = Real::from_float(x).mul(&Real::from_float(y));
    let sum = product.add_exact(&Real::from_float(z));
    if sum.is_zero() {
        let negative = x.is_sign_negative() != y.is_sign_negative();
        return signed(
            F128::ZERO,
            if negative == z.is_sign_negative() {
                negative
            } else {
                fp.round == Round::Down
            },
        );
    }
    rounded(&sum, kind, fp)
}

fn integer(x: F128, bits: u32, fp: &mut FpEnv) -> i64 {
    if let Some(i) = x.to_big().filter(|i| i.fits(true, bits as u16)) {
        return i.low_u128() as i64;
    }
    fp.flags |= INVALID;
    i64::MIN >> (64 - bits)
}

pub(super) fn compute(base: &str, args: &[i64], mem: &mut Memory) -> Result<i64, C5Error> {
    let kind = mem.target.long_double();
    let fmt = kind.format();
    let integer_result = matches!(base, "ilogb" | "lrint" | "llrint" | "lround" | "llround");
    let (dest, args) = if integer_result {
        (None, args)
    } else {
        strtox::long_double_args(mem, args)?
    };
    let arg = |n: usize| {
        args.get(n)
            .copied()
            .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {base}l: missing argument")))
    };
    let read = |n| strtox::long_double_arg(mem, arg(n)?);
    let x = if base == "nan" { F128::NAN } else { read(0)? };
    let y = match base {
        "atan2" | "pow" | "fmod" | "remainder" | "remquo" | "hypot" | "fdim" | "fmax" | "fmin"
        | "copysign" | "nextafter" | "nexttoward" | "fma" => read(1)?,
        _ => F128::ZERO,
    };
    let z = if base == "fma" { read(2)? } else { F128::ZERO };
    let neg = x.is_sign_negative();
    let r = match base {
        "nan" => x,
        "fabs" => x.abs(),
        "copysign" => signed(x, y.is_sign_negative()),
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        "trunc" => x.trunc(),
        "round" => x.round(),
        "rint" | "nearbyint" => rint(x, &mut mem.fp, base == "rint"),
        "lrint" | "llrint" | "lround" | "llround" => {
            let bits = if base.starts_with("ll") {
                64
            } else {
                mem.target.long_width_bytes() as u32 * 8
            };
            let v = if base.ends_with("rint") {
                rint(x, &mut mem.fp, true)
            } else {
                x.round()
            };
            return Ok(integer(v, bits, &mut mem.fp));
        }
        "ilogb" => {
            let (zero, nan) = super::fp_ilogb(mem.target);
            if x.is_zero() || !x.is_finite() {
                mem.fp.flags |= INVALID;
            }
            return Ok(i64::from(if x.is_zero() {
                zero
            } else if x.is_nan() {
                nan
            } else if x.is_infinite() {
                i32::MAX
            } else {
                ilogb(x)
            }));
        }
        "logb" if x.is_zero() => -F128::INFINITY,
        "logb" if !x.is_finite() => x.abs().quieted(),
        "logb" => F128::from_i128(ilogb(x).into(), fmt),
        "ldexp" | "scalbn" | "scalbln" => {
            let n = arg(1)?;
            let n = if base == "scalbln" && mem.target.long_width_bytes() == 8 {
                n
            } else {
                i64::from(n as i32)
            };
            scale(x, n, kind, &mut mem.fp)
        }
        "frexp" => {
            let e = if x.is_finite() && !x.is_zero() {
                ilogb(x) + 1
            } else {
                0
            };
            mem.write_checked(host_index(arg(1)?), &e.to_le_bytes())?;
            scale(x, -i64::from(e), kind, &mut mem.fp)
        }
        "modf" => {
            let i = x.trunc();
            mem.write_checked(
                host_index(arg(1)?),
                &strtox::long_double_bytes(kind, i.image(fmt)),
            )?;
            if x.is_infinite() {
                signed(F128::ZERO, neg)
            } else {
                signed(x.sub(i, fmt), neg)
            }
        }
        "nextafter" | "nexttoward" => next(x, y, fmt, &mut mem.fp),
        "fmin" if x.is_zero() && y.is_zero() => signed(x, neg || y.is_sign_negative()),
        "fmax" if x.is_zero() && y.is_zero() => signed(x, neg && y.is_sign_negative()),
        "fmin" => x.min(y),
        "fmax" => x.max(y),
        "fdim" if matches!(x.compare(y), Some(Less | Equal)) => F128::ZERO,
        "fdim" => fma(x, F128::ONE, -y, kind, &mut mem.fp),
        "sqrt" => sqrt(x, fmt, &mut mem.fp),
        "fma" => fma(x, y, z, kind, &mut mem.fp),
        "fmod" => x.rem_in(y, fmt),
        "remainder" | "remquo" => {
            let (r, q) = remquo(x, y, fmt);
            if base == "remquo" {
                mem.write_checked(host_index(arg(2)?), &q.to_le_bytes())?;
            }
            r
        }
        _ => elementary::compute(base, x, y, kind, &mut mem.fp),
    };
    if r.is_nan() && ![x, y, z].iter().any(|a| a.is_nan()) {
        mem.fp.flags |= INVALID;
    } else if r.is_infinite() && [x, y, z].iter().all(|a| a.is_finite()) {
        let pole = match base {
            "log" | "logb" | "log2" | "log10" | "log1p" | "atanh" => true,
            "pow" | "tgamma" => x.is_zero(),
            "lgamma" => x.is_integral() && (neg || x.is_zero()),
            _ => false,
        };
        mem.fp.flags |= if pole { DIVBYZERO } else { OVERFLOW | INEXACT };
    }
    strtox::long_double_return(mem, dest, r.image(fmt))
}
