//! C17 7.12 `<math.h>` under the interpreter. The values are the `libm`
//! crate's, so a program computes the same results on every host. Every
//! target's `math_errhandling` is `MATH_ERREXCEPT` (7.12.1): a NaN from
//! arguments that are not NaN raises invalid, and an infinite result from
//! finite arguments raises divide-by-zero at a pole and overflow otherwise.
//! `sqrt` and `fma` round in the current direction, as `rint`, `nearbyint`,
//! `lrint` and `llrint` do in `fenv_call`.

use alloc::format;

use super::super::fenv::{self, BINARY32, BINARY64, DIVBYZERO, INEXACT, INVALID, OVERFLOW};
use super::Memory;
use crate::c5::codegen::LongDoubleKind;
use crate::c5::error::C5Error;

/// The functions [`call`] computes; an `l` variant only where `long double`
/// is `double`.
pub(super) const NAMES: &[&str] = &[
    "acos",
    "asin",
    "atan",
    "cos",
    "sin",
    "tan",
    "acosh",
    "asinh",
    "atanh",
    "cosh",
    "sinh",
    "tanh",
    "exp",
    "exp2",
    "expm1",
    "log",
    "log10",
    "log1p",
    "log2",
    "cbrt",
    "fabs",
    "erf",
    "erfc",
    "lgamma",
    "tgamma",
    "ceil",
    "floor",
    "round",
    "trunc",
    "atan2",
    "pow",
    "fmod",
    "remainder",
    "hypot",
    "fdim",
    "fmax",
    "fmin",
    "copysign",
    "nextafter",
    "sqrt",
    "fma",
    "frexp",
    "ldexp",
    "scalbn",
    "scalbln",
    "modf",
    "remquo",
    "ilogb",
    "lround",
    "llround",
    "nan",
    "acosf",
    "asinf",
    "atanf",
    "cosf",
    "sinf",
    "tanf",
    "acoshf",
    "asinhf",
    "atanhf",
    "coshf",
    "sinhf",
    "tanhf",
    "expf",
    "exp2f",
    "expm1f",
    "logf",
    "log10f",
    "log1pf",
    "log2f",
    "cbrtf",
    "fabsf",
    "erff",
    "erfcf",
    "lgammaf",
    "tgammaf",
    "ceilf",
    "floorf",
    "roundf",
    "truncf",
    "atan2f",
    "powf",
    "fmodf",
    "remainderf",
    "hypotf",
    "fdimf",
    "fmaxf",
    "fminf",
    "copysignf",
    "nextafterf",
    "sqrtf",
    "fmaf",
    "frexpf",
    "ldexpf",
    "scalbnf",
    "scalblnf",
    "modff",
    "remquof",
    "ilogbf",
    "lroundf",
    "llroundf",
    "nanf",
    "acosl",
    "asinl",
    "atanl",
    "cosl",
    "sinl",
    "tanl",
    "acoshl",
    "asinhl",
    "atanhl",
    "coshl",
    "sinhl",
    "tanhl",
    "expl",
    "exp2l",
    "expm1l",
    "logl",
    "log10l",
    "log1pl",
    "log2l",
    "cbrtl",
    "fabsl",
    "erfl",
    "erfcl",
    "lgammal",
    "tgammal",
    "ceill",
    "floorl",
    "roundl",
    "truncl",
    "atan2l",
    "powl",
    "fmodl",
    "remainderl",
    "hypotl",
    "fdiml",
    "fmaxl",
    "fminl",
    "copysignl",
    "nextafterl",
    "sqrtl",
    "fmal",
    "frexpl",
    "ldexpl",
    "scalbnl",
    "scalblnl",
    "modfl",
    "remquol",
    "ilogbl",
    "lroundl",
    "llroundl",
    "nanl",
];

fn unary64(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "acos" => libm::acos,
        "asin" => libm::asin,
        "atan" => libm::atan,
        "cos" => libm::cos,
        "sin" => libm::sin,
        "tan" => libm::tan,
        "acosh" => libm::acosh,
        "asinh" => libm::asinh,
        "atanh" => libm::atanh,
        "cosh" => libm::cosh,
        "sinh" => libm::sinh,
        "tanh" => libm::tanh,
        "exp" => libm::exp,
        "exp2" => libm::exp2,
        "expm1" => libm::expm1,
        "log" => libm::log,
        "log10" => libm::log10,
        "log1p" => libm::log1p,
        "log2" => libm::log2,
        "cbrt" => libm::cbrt,
        "fabs" => libm::fabs,
        "erf" => libm::erf,
        "erfc" => libm::erfc,
        "lgamma" => libm::lgamma,
        "tgamma" => libm::tgamma,
        "ceil" => libm::ceil,
        "floor" => libm::floor,
        "round" => libm::round,
        "trunc" => libm::trunc,
        _ => return None,
    })
}

fn unary32(name: &str) -> Option<fn(f32) -> f32> {
    Some(match name {
        "acos" => libm::acosf,
        "asin" => libm::asinf,
        "atan" => libm::atanf,
        "cos" => libm::cosf,
        "sin" => libm::sinf,
        "tan" => libm::tanf,
        "acosh" => libm::acoshf,
        "asinh" => libm::asinhf,
        "atanh" => libm::atanhf,
        "cosh" => libm::coshf,
        "sinh" => libm::sinhf,
        "tanh" => libm::tanhf,
        "exp" => libm::expf,
        "exp2" => libm::exp2f,
        "expm1" => libm::expm1f,
        "log" => libm::logf,
        "log10" => libm::log10f,
        "log1p" => libm::log1pf,
        "log2" => libm::log2f,
        "cbrt" => libm::cbrtf,
        "fabs" => libm::fabsf,
        "erf" => libm::erff,
        "erfc" => libm::erfcf,
        "lgamma" => libm::lgammaf,
        "tgamma" => libm::tgammaf,
        "ceil" => libm::ceilf,
        "floor" => libm::floorf,
        "round" => libm::roundf,
        "trunc" => libm::truncf,
        _ => return None,
    })
}

fn binary64(name: &str) -> Option<fn(f64, f64) -> f64> {
    Some(match name {
        "atan2" => libm::atan2,
        "pow" => libm::pow,
        "fmod" => libm::fmod,
        "remainder" => libm::remainder,
        "hypot" => libm::hypot,
        "fdim" => libm::fdim,
        "fmax" => libm::fmax,
        "fmin" => libm::fmin,
        "copysign" => libm::copysign,
        "nextafter" => libm::nextafter,
        _ => return None,
    })
}

fn binary32(name: &str) -> Option<fn(f32, f32) -> f32> {
    Some(match name {
        "atan2" => libm::atan2f,
        "pow" => libm::powf,
        "fmod" => libm::fmodf,
        "remainder" => libm::remainderf,
        "hypot" => libm::hypotf,
        "fdim" => libm::fdimf,
        "fmax" => libm::fmaxf,
        "fmin" => libm::fminf,
        "copysign" => libm::copysignf,
        "nextafter" => libm::nextafterf,
        _ => return None,
    })
}

/// Whether an infinite result from finite arguments is a pole (7.12.1p4)
/// rather than an overflow.
fn pole(base: &str, x: f64) -> bool {
    match base {
        "log" | "log10" | "log1p" | "log2" | "atanh" => true,
        "pow" | "tgamma" => x == 0.0,
        "lgamma" => x <= 0.0 && libm::trunc(x) == x,
        _ => false,
    }
}

/// Raise the exceptions 7.12.1 gives a result `r` of arguments `xs`.
fn report(mem: &mut Memory, base: &str, xs: &[f64], r: f64) {
    if r.is_nan() && !xs.iter().any(|x| x.is_nan()) {
        mem.fp.flags |= INVALID;
    } else if r.is_infinite() && xs.iter().all(|x| x.is_finite()) {
        mem.fp.flags |= if pole(base, xs[0]) {
            DIVBYZERO
        } else {
            OVERFLOW | INEXACT
        };
    }
}

/// The C library function `name` of `<math.h>`, or `None` when it is not
/// one [`NAMES`] lists for the target.
pub(super) fn call(name: &str, args: &[i64], mem: &mut Memory) -> Option<Result<i64, C5Error>> {
    if !NAMES.contains(&name) {
        return None;
    }
    let (base, kind) = match name.strip_suffix('f').filter(|b| NAMES.contains(b)) {
        Some(b) => (b, Width::Single),
        None => match name.strip_suffix('l').filter(|b| NAMES.contains(b)) {
            Some(b) => (b, Width::Long),
            None => (name, Width::Double),
        },
    };
    if kind == Width::Long && mem.target.long_double() != LongDoubleKind::F64 {
        return None;
    }
    Some(compute(name, base, kind == Width::Single, args, mem))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Width {
    Single,
    Double,
    Long,
}

fn compute(
    name: &str,
    base: &str,
    single: bool,
    args: &[i64],
    mem: &mut Memory,
) -> Result<i64, C5Error> {
    let arg = |i: usize| {
        (args.get(i).copied())
            .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing argument")))
    };
    // A float argument or result is held as the binary64 pattern of its value.
    let get = |i: usize| -> Result<f64, C5Error> {
        let reg = arg(i)? as u64;
        Ok(match single {
            true => f64::from(f32::from_bits(fenv::reg_to_f32(reg))),
            false => f64::from_bits(reg),
        })
    };
    let put = |v: f64| -> i64 {
        match single {
            true => fenv::f32_to_reg((v as f32).to_bits()) as i64,
            false => v.to_bits() as i64,
        }
    };
    let format = if single { BINARY32 } else { BINARY64 };
    if let (Some(double), Some(float)) = (unary64(base), unary32(base)) {
        let x = get(0)?;
        let r = if single {
            f64::from(float(x as f32))
        } else {
            double(x)
        };
        report(mem, base, &[x], r);
        return Ok(put(r));
    }
    if let (Some(double), Some(float)) = (binary64(base), binary32(base)) {
        let (x, y) = (get(0)?, get(1)?);
        let r = if single {
            f64::from(float(x as f32, y as f32))
        } else {
            double(x, y)
        };
        report(mem, base, &[x, y], r);
        return Ok(put(r));
    }
    let long_bits = mem.target.long_width_bytes() as u32 * 8;
    Ok(match base {
        "sqrt" => mem.fp.sqrt(arg(0)? as u64, format) as i64,
        "fma" => mem
            .fp
            .fma(arg(0)? as u64, arg(1)? as u64, arg(2)? as u64, format) as i64,
        "ldexp" | "scalbn" | "scalbln" => {
            let (x, n) = (get(0)?, arg(1)?);
            let n = n.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            let r = match single {
                true => f64::from(libm::scalbnf(x as f32, n)),
                false => libm::scalbn(x, n),
            };
            report(mem, base, &[x], r);
            put(r)
        }
        "frexp" => {
            let x = get(0)?;
            let (m, e) = match single {
                true => {
                    let (m, e) = libm::frexpf(x as f32);
                    (f64::from(m), e)
                }
                false => libm::frexp(x),
            };
            mem.write_checked(super::host_index(arg(1)?), &e.to_le_bytes())?;
            put(m)
        }
        "modf" => {
            let (x, at) = (get(0)?, super::host_index(arg(1)?));
            let frac = match single {
                true => {
                    let (f, i) = libm::modff(x as f32);
                    mem.write_checked(at, &i.to_le_bytes())?;
                    f64::from(f)
                }
                false => {
                    let (f, i) = libm::modf(x);
                    mem.write_checked(at, &i.to_le_bytes())?;
                    f
                }
            };
            put(frac)
        }
        "remquo" => {
            let (x, y) = (get(0)?, get(1)?);
            let (r, q) = match single {
                true => {
                    let (r, q) = libm::remquof(x as f32, y as f32);
                    (f64::from(r), q)
                }
                false => libm::remquo(x, y),
            };
            mem.write_checked(super::host_index(arg(2)?), &q.to_le_bytes())?;
            report(mem, base, &[x, y], r);
            put(r)
        }
        "ilogb" => {
            let x = get(0)?;
            if x == 0.0 || !x.is_finite() {
                mem.fp.flags |= INVALID;
            }
            i64::from(match single {
                true => libm::ilogbf(x as f32),
                false => libm::ilogb(x),
            })
        }
        "lround" | "llround" => {
            let bits = if base == "lround" { long_bits } else { 64 };
            let r = libm::round(get(0)?);
            let limit = libm::ldexp(1.0, bits as i32 - 1);
            if r.is_nan() || r >= limit || r < -limit {
                mem.fp.flags |= INVALID;
                i64::MIN >> (64 - bits)
            } else {
                r as i64
            }
        }
        "nan" => put(f64::NAN),
        _ => unreachable!("{name} is a <math.h> name with no computation"),
    })
}
