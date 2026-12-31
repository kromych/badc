//! C17 7.12 `<math.h>` under the interpreter. Binary32 and binary64 use the
//! `libm` port in `crate::math`. Wider formats use software arithmetic on
//! every host. Every target's `math_errhandling` is
//! `MATH_ERREXCEPT` (7.12.1): a NaN from arguments that are not NaN raises
//! invalid, and an infinite result from finite arguments raises
//! divide-by-zero at a pole and overflow otherwise. `sqrt` and `fma` round
//! in the current direction, as `rint`, `nearbyint`, `lrint` and `llrint`
//! do in `fenv_call`.

use alloc::format;

use super::super::fenv::{self, BINARY32, BINARY64, DIVBYZERO, INEXACT, INVALID, OVERFLOW};
use super::Memory;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::target::{LongDoubleKind, Target};

mod wide;

/// The functions [`call`] computes.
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
    "exp10",
    "expm1",
    "log",
    "log10",
    "log1p",
    "log2",
    "logb",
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
    "nexttoward",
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
    "isnan",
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
    "exp10f",
    "expm1f",
    "logf",
    "log10f",
    "log1pf",
    "log2f",
    "logbf",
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
    "nexttowardf",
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
    "exp10l",
    "expm1l",
    "logl",
    "log10l",
    "log1pl",
    "log2l",
    "logbl",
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
    "nexttowardl",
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
    "nearbyintl",
    "rintl",
    "lrintl",
    "llrintl",
];

/// GNU `exp10` as libc/lib/exp10.c computes it.
fn exp10(x: f64) -> f64 {
    if (0.0..=22.0).contains(&x) && crate::math::trunc(x) == x {
        return (0..x as i32).fold(1.0, |r, _| r * 10.0);
    }
    crate::math::pow(10.0, x)
}

fn unary64(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "acos" => crate::math::acos,
        "asin" => crate::math::asin,
        "atan" => crate::math::atan,
        "cos" => crate::math::cos,
        "sin" => crate::math::sin,
        "tan" => crate::math::tan,
        "acosh" => crate::math::acosh,
        "asinh" => crate::math::asinh,
        "atanh" => crate::math::atanh,
        "cosh" => crate::math::cosh,
        "sinh" => crate::math::sinh,
        "tanh" => crate::math::tanh,
        "exp" => crate::math::exp,
        "exp2" => crate::math::exp2,
        "exp10" => exp10,
        "expm1" => crate::math::expm1,
        "log" => crate::math::log,
        "log10" => crate::math::log10,
        "log1p" => crate::math::log1p,
        "log2" => crate::math::log2,
        "cbrt" => crate::math::cbrt,
        "fabs" => crate::math::fabs,
        "erf" => crate::math::erf,
        "erfc" => crate::math::erfc,
        "lgamma" => crate::math::lgamma,
        "tgamma" => crate::math::tgamma,
        "ceil" => crate::math::ceil,
        "floor" => crate::math::floor,
        "round" => crate::math::round,
        "trunc" => crate::math::trunc,
        _ => return None,
    })
}

fn unary32(name: &str) -> Option<fn(f32) -> f32> {
    Some(match name {
        "acos" => crate::math::acosf,
        "asin" => crate::math::asinf,
        "atan" => crate::math::atanf,
        "cos" => crate::math::cosf,
        "sin" => crate::math::sinf,
        "tan" => crate::math::tanf,
        "acosh" => crate::math::acoshf,
        "asinh" => crate::math::asinhf,
        "atanh" => crate::math::atanhf,
        "cosh" => crate::math::coshf,
        "sinh" => crate::math::sinhf,
        "tanh" => crate::math::tanhf,
        "exp" => crate::math::expf,
        "exp2" => crate::math::exp2f,
        "exp10" => |x| exp10(f64::from(x)) as f32,
        "expm1" => crate::math::expm1f,
        "log" => crate::math::logf,
        "log10" => crate::math::log10f,
        "log1p" => crate::math::log1pf,
        "log2" => crate::math::log2f,
        "cbrt" => crate::math::cbrtf,
        "fabs" => crate::math::fabsf,
        "erf" => crate::math::erff,
        "erfc" => crate::math::erfcf,
        "lgamma" => crate::math::lgammaf,
        "tgamma" => crate::math::tgammaf,
        "ceil" => crate::math::ceilf,
        "floor" => crate::math::floorf,
        "round" => crate::math::roundf,
        "trunc" => crate::math::truncf,
        _ => return None,
    })
}

fn binary64(name: &str) -> Option<fn(f64, f64) -> f64> {
    Some(match name {
        "atan2" => crate::math::atan2,
        "pow" => crate::math::pow,
        "fmod" => crate::math::fmod,
        "remainder" => crate::math::remainder,
        "hypot" => crate::math::hypot,
        "fdim" => crate::math::fdim,
        "fmax" => crate::math::fmax,
        "fmin" => crate::math::fmin,
        "copysign" => crate::math::copysign,
        "nextafter" => crate::math::nextafter,
        _ => return None,
    })
}

fn binary32(name: &str) -> Option<fn(f32, f32) -> f32> {
    Some(match name {
        "atan2" => crate::math::atan2f,
        "pow" => crate::math::powf,
        "fmod" => crate::math::fmodf,
        "remainder" => crate::math::remainderf,
        "hypot" => crate::math::hypotf,
        "fdim" => crate::math::fdimf,
        "fmax" => crate::math::fmaxf,
        "fmin" => crate::math::fminf,
        "copysign" => crate::math::copysignf,
        "nextafter" => crate::math::nextafterf,
        _ => return None,
    })
}

/// Whether an infinite result from finite arguments is a pole (7.12.1p4)
/// rather than an overflow.
fn pole(base: &str, x: f64) -> bool {
    match base {
        "log" | "log10" | "log1p" | "log2" | "atanh" => true,
        "pow" | "tgamma" => x == 0.0,
        "lgamma" => x <= 0.0 && crate::math::trunc(x) == x,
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
    let long = name
        .strip_suffix('l')
        .filter(|b| NAMES.contains(b) || matches!(*b, "rint" | "nearbyint" | "lrint" | "llrint"));
    if let Some(base) = long
        && mem.target.long_double() != LongDoubleKind::F64
    {
        return Some(wide::compute(base, args, mem));
    }
    let (base, single) = match name.strip_suffix('f').filter(|b| NAMES.contains(b)) {
        Some(b) => (b, true),
        None => (long.unwrap_or(name), false),
    };
    Some(compute(name, base, single, args, mem))
}

/// C17 7.12p8's FP_ILOGB0 and FP_ILOGBNAN: the target C library's values,
/// which <math.h> defines.
fn fp_ilogb(target: Target) -> (i32, i32) {
    match target {
        Target::ElfAarch64(_) => (-i32::MAX, i32::MAX),
        t if t.is_windows() => (i32::MIN, i32::MAX),
        _ => (i32::MIN, i32::MIN),
    }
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
        "nexttoward" => {
            use crate::badc_codegen::softfloat::{F128, Format};
            let x = F128::from_f64(get(0)?);
            let y = if mem.target.long_double() == LongDoubleKind::F64 {
                F128::from_f64(f64::from_bits(arg(1)? as u64))
            } else {
                super::strtox::long_double_arg(mem, arg(1)?)?
            };
            let fmt = if single { Format::F32 } else { Format::F64 };
            put(wide::next(x, y, fmt, &mut mem.fp).to_f64())
        }
        "sqrt" => mem.fp.sqrt(arg(0)? as u64, format) as i64,
        "fma" => mem
            .fp
            .fma(arg(0)? as u64, arg(1)? as u64, arg(2)? as u64, format) as i64,
        "ldexp" | "scalbn" | "scalbln" => {
            let (x, n) = (get(0)?, arg(1)?);
            let n = n.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            let r = match single {
                true => f64::from(crate::math::scalbnf(x as f32, n)),
                false => crate::math::scalbn(x, n),
            };
            report(mem, base, &[x], r);
            put(r)
        }
        "frexp" => {
            let x = get(0)?;
            let (m, e) = match single {
                true => {
                    let (m, e) = crate::math::frexpf(x as f32);
                    (f64::from(m), e)
                }
                false => crate::math::frexp(x),
            };
            mem.write_checked(super::host_index(arg(1)?), &e.to_le_bytes())?;
            put(m)
        }
        "modf" => {
            let (x, at) = (get(0)?, super::host_index(arg(1)?));
            let frac = match single {
                true => {
                    let (f, i) = crate::math::modff(x as f32);
                    mem.write_checked(at, &i.to_le_bytes())?;
                    f64::from(f)
                }
                false => {
                    let (f, i) = crate::math::modf(x);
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
                    let (r, q) = crate::math::remquof(x as f32, y as f32);
                    (f64::from(r), q)
                }
                false => crate::math::remquo(x, y),
            };
            mem.write_checked(super::host_index(arg(2)?), &q.to_le_bytes())?;
            report(mem, base, &[x, y], r);
            put(r)
        }
        "logb" => {
            let x = get(0)?;
            put(if x == 0.0 {
                mem.fp.flags |= DIVBYZERO;
                f64::NEG_INFINITY
            } else if !x.is_finite() {
                x.abs()
            } else {
                f64::from(crate::math::ilogb(x))
            })
        }
        "ilogb" => {
            let x = get(0)?;
            if x == 0.0 || !x.is_finite() {
                mem.fp.flags |= INVALID;
            }
            let (zero, nan) = fp_ilogb(mem.target);
            i64::from(match single {
                _ if x == 0.0 => zero,
                _ if x.is_nan() => nan,
                true => crate::math::ilogbf(x as f32),
                false => crate::math::ilogb(x),
            })
        }
        "lround" | "llround" => {
            let bits = if base == "lround" { long_bits } else { 64 };
            let r = crate::math::round(get(0)?);
            let limit = crate::math::ldexp(1.0, bits as i32 - 1);
            if r.is_nan() || r >= limit || r < -limit {
                mem.fp.flags |= INVALID;
                i64::MIN >> (64 - bits)
            } else {
                r as i64
            }
        }
        "nan" => put(f64::NAN),
        "isnan" => i64::from(get(0)?.is_nan()),
        _ => unreachable!("{name} is a <math.h> name with no computation"),
    })
}
