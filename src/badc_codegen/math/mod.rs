//! The `<math.h>` functions the interpreter and the frontends' constant
//! evaluation compute: a port of the libm crate 0.2.16, whose results it
//! reproduces bit for bit where they do not depend on the host. The notices
//! are in `LICENSE`. A NaN result is the same on every host: `copysign` aside,
//! two NaN arguments give the first, quieted, and no NaN argument gives `NAN`.

// The constants and the expressions keep the spelling of the ported sources.
#![allow(
    clippy::approx_constant,
    clippy::eq_op,
    clippy::excessive_precision,
    clippy::explicit_counter_loop,
    clippy::if_same_then_else,
    clippy::needless_range_loop,
    clippy::zero_divided_by_zero
)]

mod erf;
mod erff;
mod exact;
mod exp;
mod expf;
mod gamma;
mod gammaf;
mod hyperbolic;
mod hyperbolicf;
mod invtrig;
mod invtrigf;
mod log;
mod logf;
mod parts;
mod pow;
mod powf;
mod rem_pio2_large;
#[cfg(test)]
mod tests;
mod trig;
mod trigf;
pub mod wide;

#[cfg(test)]
pub use self::exact::fmaf;
pub use self::exact::{
    ceil, ceilf, copysign, copysignf, fabs, fabsf, fdim, fdimf, floor, floorf, fmax, fmaxf, fmin,
    fminf, ldexp, round, roundf, scalbn, scalbnf, sqrt, sqrtf, trunc, truncf,
};
pub use self::parts::{frexp, frexpf, ilogb, ilogbf, modf, modff, nextafter, nextafterf};

/// The ported functions whose arithmetic makes a NaN of arguments that are
/// not NaNs, a NaN whose sign and payload are the host's.
macro_rules! numbers_give_nan {
    ($t:ty; $($m:ident::$f:ident($($a:ident),+);)+) => {$(
        pub fn $f($($a: $t),+) -> $t {
            let r = $m::$f($($a),+);
            if r.is_nan() $(&& !$a.is_nan())+ { <$t>::NAN } else { r }
        }
    )+};
}

numbers_give_nan! { f64;
    invtrig::acos(x); invtrig::asin(x); invtrig::atan(x); invtrig::atan2(y, x);
    trig::cos(x); trig::sin(x); trig::tan(x);
    hyperbolic::acosh(x); hyperbolic::asinh(x); hyperbolic::atanh(x);
    hyperbolic::cosh(x); hyperbolic::sinh(x); hyperbolic::tanh(x);
    exp::exp(x); exp::exp2(x); exp::expm1(x);
    log::log(x); log::log10(x); log::log1p(x); log::log2(x);
    pow::cbrt(x); pow::hypot(x, y); pow::pow(x, y);
    erf::erf(x); erf::erfc(x); gamma::lgamma(x); gamma::tgamma(x);
    exact::fma(x, y, z); exact::fmod(x, y); parts::remainder(x, y);
}

numbers_give_nan! { f32;
    invtrigf::acosf(x); invtrigf::asinf(x); invtrigf::atanf(x); invtrigf::atan2f(y, x);
    trigf::cosf(x); trigf::sinf(x); trigf::tanf(x);
    hyperbolicf::acoshf(x); hyperbolicf::asinhf(x); hyperbolicf::atanhf(x);
    hyperbolicf::coshf(x); hyperbolicf::sinhf(x); hyperbolicf::tanhf(x);
    expf::expf(x); expf::exp2f(x); expf::expm1f(x);
    logf::logf(x); logf::log10f(x); logf::log1pf(x); logf::log2f(x);
    powf::cbrtf(x); powf::hypotf(x, y); powf::powf(x, y);
    erff::erff(x); erff::erfcf(x); gammaf::lgammaf(x); gammaf::tgammaf(x);
    exact::fmodf(x, y); parts::remainderf(x, y);
}

pub fn remquo(x: f64, y: f64) -> (f64, i32) {
    let (r, q) = parts::remquo(x, y);
    (
        if r.is_nan() && !x.is_nan() && !y.is_nan() {
            f64::NAN
        } else {
            r
        },
        q,
    )
}

pub fn remquof(x: f32, y: f32) -> (f32, i32) {
    let (r, q) = parts::remquof(x, y);
    (
        if r.is_nan() && !x.is_nan() && !y.is_nan() {
            f32::NAN
        } else {
            r
        },
        q,
    )
}

/// `x`, or `y` when `x` is not a NaN, quieted: the result where two NaN
/// arguments meet in an operation, which returns either by host and compiler.
fn first_nan(x: f64, y: f64) -> f64 {
    f64::from_bits(if x.is_nan() { x } else { y }.to_bits() | 1 << 51)
}

fn first_nanf(x: f32, y: f32) -> f32 {
    f32::from_bits(if x.is_nan() { x } else { y }.to_bits() | 1 << 22)
}

use self::rem_pio2_large::rem_pio2_large;
use self::trig::{k_cos, k_sin};
use self::trigf::{k_cosf, k_sinf};

fn get_high_word(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32
}

fn get_low_word(x: f64) -> u32 {
    x.to_bits() as u32
}

fn with_set_high_word(f: f64, hi: u32) -> f64 {
    f64::from_bits(f.to_bits() & 0xffff_ffff | u64::from(hi) << 32)
}

fn with_set_low_word(f: f64, lo: u32) -> f64 {
    f64::from_bits(f.to_bits() & 0xffff_ffff_0000_0000 | u64::from(lo))
}
