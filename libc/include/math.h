// math.h -- the libm subset c5 programs reach for.
//
// Every function takes and returns `double` -- the c5 dialect has
// no `float` / `double` distinction at the prototype level, but the
// FP-register ABI lowering does narrow on call boundaries when
// needed. Math results land in the FP return register on every
// target we ship to.

#pragma once

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
// macOS routes math through libSystem (which re-exports libm
// symbols). No separate libm needed.
#pragma binding(libc::log,   "_log")
#pragma binding(libc::log10, "_log10")
#pragma binding(libc::log2,  "_log2")
#pragma binding(libc::exp2,  "_exp2")
#pragma binding(libc::exp,   "_exp")
#pragma binding(libc::pow,   "_pow")
#pragma binding(libc::round, "_round")
#pragma binding(libc::fmod,  "_fmod")
#pragma binding(libc::sin,   "_sin")
#pragma binding(libc::cos,   "_cos")
#pragma binding(libc::tan,   "_tan")
#pragma binding(libc::atan,  "_atan")
#pragma binding(libc::atan2, "_atan2")
#pragma binding(libc::asin,  "_asin")
#pragma binding(libc::acos,  "_acos")
#pragma binding(libc::sinh,  "_sinh")
#pragma binding(libc::cosh,  "_cosh")
#pragma binding(libc::tanh,  "_tanh")
#pragma binding(libc::asinh, "_asinh")
#pragma binding(libc::acosh, "_acosh")
#pragma binding(libc::atanh, "_atanh")
#pragma binding(libc::tgamma, "_tgamma")
#pragma binding(libc::erf,    "_erf")
#pragma binding(libc::erfc,   "_erfc")
#pragma binding(libc::ldexp, "_ldexp")
#pragma binding(libc::frexp, "_frexp")
#pragma binding(libc::modf,  "_modf")
#pragma binding(libc::nextafter, "_nextafter")
#pragma binding(libc::ilogb,     "_ilogb")
#pragma binding(libc::hypot, "_hypot")
#pragma binding(libc::fmin,  "_fmin")
#pragma binding(libc::fmax,  "_fmax")
#pragma binding(libc::nearbyint, "_nearbyint")
#pragma binding(libc::rint,      "_rint")
#pragma binding(libc::lround,    "_lround")
#pragma binding(libc::llround,   "_llround")
#pragma binding(libc::lrint,     "_lrint")
#pragma binding(libc::llrint,    "_llrint")
#pragma binding(libc::cbrt,      "_cbrt")
#pragma binding(libc::log1p,     "_log1p")
#pragma binding(libc::expm1,     "_expm1")
#pragma binding(libc::remainder, "_remainder")
// sqrt / fabs / floor / ceil / trunc lower a direct call to a single
// FP instruction through the `#pragma intrinsic` below, so a call
// needs no binding. Taking the function's address still requires a
// real callable, so bind them to the library symbol: the address
// resolves to it while direct calls keep using the instruction.
#pragma binding(libc::sqrt,  "_sqrt")
#pragma binding(libc::fabs,  "_fabs")
#pragma binding(libc::floor, "_floor")
#pragma binding(libc::ceil,  "_ceil")
#pragma binding(libc::trunc, "_trunc")
// C99 7.12 single-precision variants. Each takes and returns `float`;
// the FP-register ABI narrows the argument and the call-return bridge
// recovers the single-precision result.
// sqrtf / fabsf / floorf / ceilf / truncf lower a direct call to a
// single FP instruction below; the binding exists so taking the
// function's address resolves to a real callable symbol.
#pragma binding(libc::sqrtf,  "_sqrtf")
#pragma binding(libc::fabsf,  "_fabsf")
#pragma binding(libc::floorf, "_floorf")
#pragma binding(libc::ceilf,  "_ceilf")
#pragma binding(libc::truncf, "_truncf")
#pragma binding(libc::logf,   "_logf")
#pragma binding(libc::log10f, "_log10f")
#pragma binding(libc::expf,   "_expf")
#pragma binding(libc::powf,   "_powf")
#pragma binding(libc::roundf, "_roundf")
#pragma binding(libc::fmodf,  "_fmodf")
#pragma binding(libc::nextafterf, "_nextafterf")
#pragma binding(libc::ilogbf,     "_ilogbf")
#pragma binding(libc::sinf,   "_sinf")
#pragma binding(libc::cosf,   "_cosf")
#pragma binding(libc::tanf,   "_tanf")
#pragma binding(libc::atanf,  "_atanf")
#pragma binding(libc::atan2f, "_atan2f")
#pragma binding(libc::asinf,  "_asinf")
#pragma binding(libc::acosf,  "_acosf")
#pragma binding(libc::asinhf, "_asinhf")
#pragma binding(libc::acoshf, "_acoshf")
#pragma binding(libc::atanhf, "_atanhf")
#pragma binding(libc::sinhf, "_sinhf")
#pragma binding(libc::coshf, "_coshf")
#pragma binding(libc::tanhf, "_tanhf")
#pragma binding(libc::log2f, "_log2f")
#pragma binding(libc::exp2f, "_exp2f")
#pragma binding(libc::frexpf, "_frexpf")
#pragma binding(libc::ldexpf, "_ldexpf")
#pragma binding(libc::modff, "_modff")
#pragma binding(libc::lrintf, "_lrintf")
#pragma binding(libc::llrintf, "_llrintf")
#pragma binding(libc::lroundf, "_lroundf")
#pragma binding(libc::llroundf, "_llroundf")
#pragma binding(libc::tgammaf, "_tgammaf")
#pragma binding(libc::erff,    "_erff")
#pragma binding(libc::erfcf,   "_erfcf")
#pragma binding(libc::hypotf, "_hypotf")
#pragma binding(libc::fminf,  "_fminf")
#pragma binding(libc::fmaxf,  "_fmaxf")
#pragma binding(libc::nearbyintf, "_nearbyintf")
#pragma binding(libc::rintf,      "_rintf")
#pragma binding(libc::cbrtf,      "_cbrtf")
#pragma binding(libc::log1pf,     "_log1pf")
#pragma binding(libc::expm1f,     "_expm1f")
#pragma binding(libc::remainderf, "_remainderf")
// C99 7.12 `long double` variants: `long double` is `double` here, so
// each binds to the double entry point.
#pragma binding(libc::logl, "_log")
#pragma binding(libc::log10l, "_log10")
#pragma binding(libc::log2l, "_log2")
#pragma binding(libc::exp2l, "_exp2")
#pragma binding(libc::expl, "_exp")
#pragma binding(libc::roundl, "_round")
#pragma binding(libc::sinl, "_sin")
#pragma binding(libc::cosl, "_cos")
#pragma binding(libc::tanl, "_tan")
#pragma binding(libc::atanl, "_atan")
#pragma binding(libc::asinl, "_asin")
#pragma binding(libc::acosl, "_acos")
#pragma binding(libc::sinhl, "_sinh")
#pragma binding(libc::coshl, "_cosh")
#pragma binding(libc::tanhl, "_tanh")
#pragma binding(libc::asinhl, "_asinh")
#pragma binding(libc::acoshl, "_acosh")
#pragma binding(libc::atanhl, "_atanh")
#pragma binding(libc::tgammal, "_tgamma")
#pragma binding(libc::erfl, "_erf")
#pragma binding(libc::erfcl, "_erfc")
#pragma binding(libc::nearbyintl, "_nearbyint")
#pragma binding(libc::rintl, "_rint")
#pragma binding(libc::cbrtl, "_cbrt")
#pragma binding(libc::log1pl, "_log1p")
#pragma binding(libc::expm1l, "_expm1")
#pragma binding(libc::sqrtl, "_sqrt")
#pragma binding(libc::fabsl, "_fabs")
#pragma binding(libc::floorl, "_floor")
#pragma binding(libc::ceill, "_ceil")
#pragma binding(libc::truncl, "_trunc")
#pragma binding(libc::powl, "_pow")
#pragma binding(libc::fmodl, "_fmod")
#pragma binding(libc::atan2l, "_atan2")
#pragma binding(libc::hypotl, "_hypot")
#pragma binding(libc::fminl, "_fmin")
#pragma binding(libc::fmaxl, "_fmax")
#pragma binding(libc::nan, "_nan")
#pragma binding(libc::nanf, "_nanf")
#pragma binding(libc::nanl, "_nan")
#pragma binding(libc::nextafterl, "_nextafter")
#pragma binding(libc::remainderl, "_remainder")
#pragma binding(libc::ldexpl, "_ldexp")
#pragma binding(libc::frexpl, "_frexp")
#pragma binding(libc::modfl, "_modf")
#pragma binding(libc::ilogbl, "_ilogb")
#pragma binding(libc::lroundl, "_lround")
#pragma binding(libc::llroundl, "_llround")
#pragma binding(libc::lrintl, "_lrint")
#pragma binding(libc::llrintl, "_llrint")
#pragma binding(libc::logb, "_logb")
#pragma binding(libc::logbf, "_logbf")
#pragma binding(libc::logbl, "_logb")
#pragma binding(libc::lgamma, "_lgamma")
#pragma binding(libc::lgammaf, "_lgammaf")
#pragma binding(libc::lgammal, "_lgamma")
#pragma binding(libc::remquo, "_remquo")
#pragma binding(libc::remquof, "_remquof")
#pragma binding(libc::remquol, "_remquo")
#pragma binding(libc::nexttoward, "_nexttoward")
#pragma binding(libc::nexttowardf, "_nexttowardf")
#pragma binding(libc::nexttowardl, "_nexttoward")
#pragma binding(libc::__sincos, "___sincos")
#pragma binding(libc::__sincosf, "___sincosf")
#pragma binding(libc::__exp10, "___exp10")
#pragma binding(libc::__exp10f, "___exp10f")
#endif

#ifdef __linux__
// Linux keeps math in a separate libm.so.6.
#pragma dylib(libm, "libm.so.6")
#pragma binding(libm::log,   "log")
#pragma binding(libm::log10, "log10")
#pragma binding(libm::log2,  "log2")
#pragma binding(libm::exp2,  "exp2")
#pragma binding(libm::exp,   "exp")
#pragma binding(libm::pow,   "pow")
#pragma binding(libm::round, "round")
#pragma binding(libm::fmod,  "fmod")
#pragma binding(libm::sin,   "sin")
#pragma binding(libm::cos,   "cos")
#pragma binding(libm::tan,   "tan")
#pragma binding(libm::atan,  "atan")
#pragma binding(libm::atan2, "atan2")
#pragma binding(libm::asin,  "asin")
#pragma binding(libm::acos,  "acos")
#pragma binding(libm::sinh,  "sinh")
#pragma binding(libm::cosh,  "cosh")
#pragma binding(libm::tanh,  "tanh")
#pragma binding(libm::asinh, "asinh")
#pragma binding(libm::acosh, "acosh")
#pragma binding(libm::atanh, "atanh")
#pragma binding(libm::tgamma, "tgamma")
#pragma binding(libm::erf,    "erf")
#pragma binding(libm::erfc,   "erfc")
#pragma binding(libm::ldexp, "ldexp")
#pragma binding(libm::frexp, "frexp")
#pragma binding(libm::modf,  "modf")
#pragma binding(libm::nextafter, "nextafter")
#pragma binding(libm::ilogb,     "ilogb")
#pragma binding(libm::hypot, "hypot")
#pragma binding(libm::fmin,  "fmin")
#pragma binding(libm::fmax,  "fmax")
#pragma binding(libm::nearbyint, "nearbyint")
#pragma binding(libm::rint,      "rint")
#pragma binding(libm::lround,    "lround")
#pragma binding(libm::llround,   "llround")
#pragma binding(libm::lrint,     "lrint")
#pragma binding(libm::llrint,    "llrint")
#pragma binding(libm::cbrt,      "cbrt")
#pragma binding(libm::log1p,     "log1p")
#pragma binding(libm::expm1,     "expm1")
#pragma binding(libm::remainder, "remainder")
#pragma binding(libm::sqrt,  "sqrt")
#pragma binding(libm::fabs,  "fabs")
#pragma binding(libm::floor, "floor")
#pragma binding(libm::ceil,  "ceil")
#pragma binding(libm::trunc, "trunc")
// C99 7.12 single-precision variants.
// sqrtf / fabsf / floorf / ceilf / truncf lower a direct call to a
// single FP instruction below; the binding exists so taking the
// function's address resolves to a real callable symbol.
#pragma binding(libm::sqrtf,  "sqrtf")
#pragma binding(libm::fabsf,  "fabsf")
#pragma binding(libm::floorf, "floorf")
#pragma binding(libm::ceilf,  "ceilf")
#pragma binding(libm::truncf, "truncf")
#pragma binding(libm::logf,   "logf")
#pragma binding(libm::log10f, "log10f")
#pragma binding(libm::expf,   "expf")
#pragma binding(libm::powf,   "powf")
#pragma binding(libm::roundf, "roundf")
#pragma binding(libm::fmodf,  "fmodf")
#pragma binding(libm::nextafterf, "nextafterf")
#pragma binding(libm::ilogbf,     "ilogbf")
#pragma binding(libm::sinf,   "sinf")
#pragma binding(libm::cosf,   "cosf")
#pragma binding(libm::tanf,   "tanf")
#pragma binding(libm::atanf,  "atanf")
#pragma binding(libm::atan2f, "atan2f")
#pragma binding(libm::asinf,  "asinf")
#pragma binding(libm::acosf,  "acosf")
#pragma binding(libm::asinhf, "asinhf")
#pragma binding(libm::acoshf, "acoshf")
#pragma binding(libm::atanhf, "atanhf")
#pragma binding(libm::sinhf, "sinhf")
#pragma binding(libm::coshf, "coshf")
#pragma binding(libm::tanhf, "tanhf")
#pragma binding(libm::log2f, "log2f")
#pragma binding(libm::exp2f, "exp2f")
#pragma binding(libm::frexpf, "frexpf")
#pragma binding(libm::ldexpf, "ldexpf")
#pragma binding(libm::modff, "modff")
#pragma binding(libm::lrintf, "lrintf")
#pragma binding(libm::llrintf, "llrintf")
#pragma binding(libm::lroundf, "lroundf")
#pragma binding(libm::llroundf, "llroundf")
#pragma binding(libm::tgammaf, "tgammaf")
#pragma binding(libm::erff,    "erff")
#pragma binding(libm::erfcf,   "erfcf")
#pragma binding(libm::hypotf, "hypotf")
#pragma binding(libm::fminf,  "fminf")
#pragma binding(libm::fmaxf,  "fmaxf")
#pragma binding(libm::nearbyintf, "nearbyintf")
#pragma binding(libm::rintf,      "rintf")
#pragma binding(libm::cbrtf,      "cbrtf")
#pragma binding(libm::log1pf,     "log1pf")
#pragma binding(libm::expm1f,     "expm1f")
#pragma binding(libm::remainderf, "remainderf")
// C99 7.12 `long double` variants, binary128 on AArch64 and the x87 format
// on x86-64, as libm's `l` entry points take them.
#pragma binding(libm::logl, "logl")
#pragma binding(libm::log10l, "log10l")
#pragma binding(libm::log2l, "log2l")
#pragma binding(libm::exp2l, "exp2l")
#pragma binding(libm::expl, "expl")
#pragma binding(libm::roundl, "roundl")
#pragma binding(libm::sinl, "sinl")
#pragma binding(libm::cosl, "cosl")
#pragma binding(libm::tanl, "tanl")
#pragma binding(libm::atanl, "atanl")
#pragma binding(libm::asinl, "asinl")
#pragma binding(libm::acosl, "acosl")
#pragma binding(libm::sinhl, "sinhl")
#pragma binding(libm::coshl, "coshl")
#pragma binding(libm::tanhl, "tanhl")
#pragma binding(libm::asinhl, "asinhl")
#pragma binding(libm::acoshl, "acoshl")
#pragma binding(libm::atanhl, "atanhl")
#pragma binding(libm::tgammal, "tgammal")
#pragma binding(libm::erfl, "erfl")
#pragma binding(libm::erfcl, "erfcl")
#pragma binding(libm::nearbyintl, "nearbyintl")
#pragma binding(libm::rintl, "rintl")
#pragma binding(libm::cbrtl, "cbrtl")
#pragma binding(libm::log1pl, "log1pl")
#pragma binding(libm::expm1l, "expm1l")
#pragma binding(libm::sqrtl, "sqrtl")
#pragma binding(libm::fabsl, "fabsl")
#pragma binding(libm::floorl, "floorl")
#pragma binding(libm::ceill, "ceill")
#pragma binding(libm::truncl, "truncl")
#pragma binding(libm::powl, "powl")
#pragma binding(libm::fmodl, "fmodl")
#pragma binding(libm::atan2l, "atan2l")
#pragma binding(libm::hypotl, "hypotl")
#pragma binding(libm::fminl, "fminl")
#pragma binding(libm::fmaxl, "fmaxl")
#pragma binding(libm::nan, "nan")
#pragma binding(libm::nanf, "nanf")
#pragma binding(libm::nanl, "nanl")
#pragma binding(libm::nextafterl, "nextafterl")
#pragma binding(libm::remainderl, "remainderl")
#pragma binding(libm::ldexpl, "ldexpl")
#pragma binding(libm::frexpl, "frexpl")
#pragma binding(libm::modfl, "modfl")
#pragma binding(libm::ilogbl, "ilogbl")
#pragma binding(libm::lroundl, "lroundl")
#pragma binding(libm::llroundl, "llroundl")
#pragma binding(libm::lrintl, "lrintl")
#pragma binding(libm::llrintl, "llrintl")
#pragma binding(libm::scalbnl, "scalbnl")
#pragma binding(libm::scalblnl, "scalblnl")
#pragma binding(libm::copysignl, "copysignl")
#pragma binding(libm::fdiml, "fdiml")
#pragma binding(libm::fmal, "fmal")
#pragma binding(libm::logb, "logb")
#pragma binding(libm::logbf, "logbf")
#pragma binding(libm::logbl, "logbl")
#pragma binding(libm::lgamma, "lgamma")
#pragma binding(libm::lgammaf, "lgammaf")
#pragma binding(libm::lgammal, "lgammal")
#pragma binding(libm::remquo, "remquo")
#pragma binding(libm::remquof, "remquof")
#pragma binding(libm::remquol, "remquol")
#pragma binding(libm::nexttoward, "nexttoward")
#pragma binding(libm::nexttowardf, "nexttowardf")
#pragma binding(libm::nexttowardl, "nexttowardl")
#ifdef _GNU_SOURCE
#pragma binding(libm::sincos, "sincos")
#pragma binding(libm::sincosf, "sincosf")
#pragma binding(libm::sincosl, "sincosl")
#pragma binding(libm::exp10, "exp10")
#pragma binding(libm::exp10f, "exp10f")
#pragma binding(libm::exp10l, "exp10l")
#endif
#endif

#ifdef _WIN32
#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::log,   "log")
#pragma binding(msvcrt::log10, "log10")
#pragma binding(msvcrt::exp,   "exp")
#pragma binding(msvcrt::fmod,  "fmod")
// sqrt / fabs / floor / ceil / trunc lower a direct call to a single
// FP instruction through the `#pragma intrinsic` below; bind them so
// taking the function's address resolves to the library symbol. sqrt /
// fabs / floor / ceil are C89 and live in msvcrt.dll; the C99 `trunc`
// only landed in the Universal CRT and is bound to ucrtbase below.
#pragma binding(msvcrt::sqrt,  "sqrt")
#pragma binding(msvcrt::fabs,  "fabs")
#pragma binding(msvcrt::floor, "floor")
#pragma binding(msvcrt::ceil,  "ceil")
#pragma binding(msvcrt::sin,   "sin")
#pragma binding(msvcrt::cos,   "cos")
#pragma binding(msvcrt::tan,   "tan")
#pragma binding(msvcrt::atan,  "atan")
#pragma binding(msvcrt::atan2, "atan2")
#pragma binding(msvcrt::asin,  "asin")
#pragma binding(msvcrt::acos,  "acos")
#pragma binding(msvcrt::sinh,  "sinh")
#pragma binding(msvcrt::cosh,  "cosh")
#pragma binding(msvcrt::tanh,  "tanh")
#pragma binding(msvcrt::ldexp, "ldexp")
#pragma binding(msvcrt::modf,  "modf")
// msvcrt.dll exports the legacy underscored `_nextafter`; ilogb and the
// single-precision forms only landed in the Universal CRT, bound below.
#pragma binding(msvcrt::nextafter, "_nextafter")
// msvcrt.dll exports the legacy underscored `_hypot`; the C99
// `fmin` / `fmax` (and the single-precision forms) only landed in the
// Universal CRT, bound below.
#pragma binding(msvcrt::hypot, "_hypot")

// msvcrt.dll's transcendental implementations underflow
// aggressively and diverge from C99 at IEEE-754 edges:
//   - `frexp(+/-inf)` returns NaN. C99 7.12.6.4 paragraph 2
//     specifies that the argument is returned and `*exp` is
//     unspecified.
//   - `pow(2.0, -1023.0)` returns 0 instead of the largest
//     subnormal double (~1.1125e-308). msvcrt flushes to zero
//     well above the subnormal range, breaking any code that
//     walks adjacent floats via `pow(2, i) + pow(2, i - 52)`.
// The Universal CRT (`ucrtbase.dll`, shipped with Windows 10
// and redistributed back to Windows 7 SP1) handles both. Pin
// the affected entries to ucrtbase; the rest of the math
// surface stays on msvcrt for now and migrates as new
// divergences turn up under the TODO marker.
#pragma dylib(ucrtbase, "ucrtbase.dll")
#pragma binding(ucrtbase::trunc, "trunc")
#pragma binding(ucrtbase::frexp, "frexp")
#pragma binding(ucrtbase::ilogb,      "ilogb")
#pragma binding(ucrtbase::nextafterf, "nextafterf")
#pragma binding(ucrtbase::ilogbf,     "ilogbf")
#pragma binding(ucrtbase::exp2,  "exp2")
#pragma binding(ucrtbase::exp2f, "exp2f")
// C99 log2 / round only landed in the Universal CRT.
#pragma binding(ucrtbase::log2,  "log2")
#pragma binding(ucrtbase::round, "round")
#pragma binding(ucrtbase::pow,   "pow")
#pragma binding(ucrtbase::fmin,  "fmin")
#pragma binding(ucrtbase::fmax,  "fmax")
#pragma binding(ucrtbase::nearbyint, "nearbyint")
#pragma binding(ucrtbase::rint,      "rint")
#pragma binding(ucrtbase::lround,    "lround")
#pragma binding(ucrtbase::llround,   "llround")
#pragma binding(ucrtbase::lrint,     "lrint")
#pragma binding(ucrtbase::llrint,    "llrint")
#pragma binding(ucrtbase::cbrt,      "cbrt")
#pragma binding(ucrtbase::log1p,     "log1p")
#pragma binding(ucrtbase::expm1,     "expm1")
#pragma binding(ucrtbase::remainder, "remainder")
#pragma binding(ucrtbase::asinh,  "asinh")
#pragma binding(ucrtbase::acosh,  "acosh")
#pragma binding(ucrtbase::atanh,  "atanh")
#pragma binding(ucrtbase::tgamma, "tgamma")
#pragma binding(ucrtbase::erf,    "erf")
#pragma binding(ucrtbase::erfc,   "erfc")
#pragma binding(ucrtbase::asinhf, "asinhf")
#pragma binding(ucrtbase::acoshf, "acoshf")
#pragma binding(ucrtbase::atanhf, "atanhf")
#pragma binding(ucrtbase::sinhf, "sinhf")
#pragma binding(ucrtbase::coshf, "coshf")
#pragma binding(ucrtbase::tanhf, "tanhf")
#pragma binding(ucrtbase::log2f, "log2f")
#pragma binding(ucrtbase::modff, "modff")
#pragma binding(ucrtbase::lrintf, "lrintf")
#pragma binding(ucrtbase::llrintf, "llrintf")
#pragma binding(ucrtbase::lroundf, "lroundf")
#pragma binding(ucrtbase::llroundf, "llroundf")
#pragma binding(ucrtbase::tgammaf, "tgammaf")
#pragma binding(ucrtbase::erff,    "erff")
#pragma binding(ucrtbase::erfcf,   "erfcf")
// C99 7.12 single-precision variants. The Universal CRT exports these
// `f`-suffixed entry points (the legacy msvcrt.dll does not). The forms
// with a single FP instruction (sqrtf, fabsf, floorf, ceilf, truncf)
// lower a direct call via `#pragma intrinsic` below; the binding exists
// so taking the function's address resolves to a real callable symbol.
// `fabsf` is an MSVC compiler intrinsic that the x64 msvcrt.dll and
// ucrtbase.dll do not export; libc/lib/math_defs.c defines it.
#pragma binding(ucrtbase::sqrtf,  "sqrtf")
#pragma binding(ucrtbase::floorf, "floorf")
#pragma binding(ucrtbase::ceilf,  "ceilf")
#pragma binding(ucrtbase::truncf, "truncf")
#pragma binding(ucrtbase::logf,   "logf")
#pragma binding(ucrtbase::log10f, "log10f")
#pragma binding(ucrtbase::expf,   "expf")
#pragma binding(ucrtbase::powf,   "powf")
#pragma binding(ucrtbase::roundf, "roundf")
#pragma binding(ucrtbase::fmodf,  "fmodf")
#pragma binding(ucrtbase::sinf,   "sinf")
#pragma binding(ucrtbase::cosf,   "cosf")
#pragma binding(ucrtbase::tanf,   "tanf")
#pragma binding(ucrtbase::atanf,  "atanf")
#pragma binding(ucrtbase::atan2f, "atan2f")
#pragma binding(ucrtbase::asinf,  "asinf")
#pragma binding(ucrtbase::acosf,  "acosf")
// ucrtbase.dll exports the float hypot only under the legacy underscored
// `_hypotf`; the C99 `hypotf` spelling is a header inline there, so binding
// to it yields an unresolved import at load.
#pragma binding(ucrtbase::hypotf, "_hypotf")
#pragma binding(ucrtbase::fminf,  "fminf")
#pragma binding(ucrtbase::fmaxf,  "fmaxf")
#pragma binding(ucrtbase::nearbyintf, "nearbyintf")
#pragma binding(ucrtbase::rintf,      "rintf")
#pragma binding(ucrtbase::cbrtf,      "cbrtf")
#pragma binding(ucrtbase::log1pf,     "log1pf")
#pragma binding(ucrtbase::expm1f,     "expm1f")
#pragma binding(ucrtbase::remainderf, "remainderf")
// C99 7.12 `long double` variants: `long double` is `double` here, so
// each binds to the double entry point.
#pragma binding(msvcrt::logl, "log")
#pragma binding(msvcrt::log10l, "log10")
#pragma binding(ucrtbase::log2l, "log2")
#pragma binding(ucrtbase::exp2l, "exp2")
#pragma binding(msvcrt::expl, "exp")
#pragma binding(ucrtbase::roundl, "round")
#pragma binding(msvcrt::sinl, "sin")
#pragma binding(msvcrt::cosl, "cos")
#pragma binding(msvcrt::tanl, "tan")
#pragma binding(msvcrt::atanl, "atan")
#pragma binding(msvcrt::asinl, "asin")
#pragma binding(msvcrt::acosl, "acos")
#pragma binding(msvcrt::sinhl, "sinh")
#pragma binding(msvcrt::coshl, "cosh")
#pragma binding(msvcrt::tanhl, "tanh")
#pragma binding(ucrtbase::asinhl, "asinh")
#pragma binding(ucrtbase::acoshl, "acosh")
#pragma binding(ucrtbase::atanhl, "atanh")
#pragma binding(ucrtbase::tgammal, "tgamma")
#pragma binding(ucrtbase::erfl, "erf")
#pragma binding(ucrtbase::erfcl, "erfc")
#pragma binding(ucrtbase::nearbyintl, "nearbyint")
#pragma binding(ucrtbase::rintl, "rint")
#pragma binding(ucrtbase::cbrtl, "cbrt")
#pragma binding(ucrtbase::log1pl, "log1p")
#pragma binding(ucrtbase::expm1l, "expm1")
#pragma binding(msvcrt::sqrtl, "sqrt")
#pragma binding(msvcrt::fabsl, "fabs")
#pragma binding(msvcrt::floorl, "floor")
#pragma binding(msvcrt::ceill, "ceil")
#pragma binding(ucrtbase::truncl, "trunc")
#pragma binding(ucrtbase::powl, "pow")
#pragma binding(msvcrt::fmodl, "fmod")
#pragma binding(msvcrt::atan2l, "atan2")
#pragma binding(msvcrt::hypotl, "_hypot")
#pragma binding(ucrtbase::fminl, "fmin")
#pragma binding(ucrtbase::fmaxl, "fmax")
#pragma binding(ucrtbase::nan, "nan")
#pragma binding(ucrtbase::nanf, "nanf")
#pragma binding(ucrtbase::nanl, "nan")
#pragma binding(msvcrt::nextafterl, "_nextafter")
#pragma binding(ucrtbase::remainderl, "remainder")
#pragma binding(msvcrt::ldexpl, "ldexp")
#pragma binding(ucrtbase::frexpl, "frexp")
#pragma binding(msvcrt::modfl, "modf")
#pragma binding(ucrtbase::ilogbl, "ilogb")
#pragma binding(ucrtbase::lroundl, "lround")
#pragma binding(ucrtbase::llroundl, "llround")
#pragma binding(ucrtbase::lrintl, "lrint")
#pragma binding(ucrtbase::llrintl, "llrint")
// msvcrt.dll exports none of the C99 logb, lgamma, remquo and nexttoward
// names; ucrtbase.dll exports each.
#pragma binding(ucrtbase::logb, "logb")
#pragma binding(ucrtbase::logbf, "logbf")
#pragma binding(ucrtbase::logbl, "logb")
#pragma binding(ucrtbase::lgamma, "lgamma")
#pragma binding(ucrtbase::lgammaf, "lgammaf")
#pragma binding(ucrtbase::lgammal, "lgamma")
#pragma binding(ucrtbase::remquo, "remquo")
#pragma binding(ucrtbase::remquof, "remquof")
#pragma binding(ucrtbase::remquol, "remquo")
#pragma binding(ucrtbase::nexttoward, "nexttoward")
#pragma binding(ucrtbase::nexttowardf, "nexttowardf")
#pragma binding(ucrtbase::nexttowardl, "nexttoward")
// The UCRT's classification and comparison functions its <math.h> macros
// call, as code built against that header references them.
#pragma binding(ucrtbase::_dclass, "_dclass")
#pragma binding(ucrtbase::_fdclass, "_fdclass")
#pragma binding(ucrtbase::_ldclass, "_ldclass")
#pragma binding(ucrtbase::_dsign, "_dsign")
#pragma binding(ucrtbase::_fdsign, "_fdsign")
#pragma binding(ucrtbase::_ldsign, "_ldsign")
#pragma binding(ucrtbase::_dpcomp, "_dpcomp")
#pragma binding(ucrtbase::_fdpcomp, "_fdpcomp")
#pragma binding(ucrtbase::_ldpcomp, "_ldpcomp")
#pragma binding(ucrtbase::_dtest, "_dtest")
#pragma binding(ucrtbase::_fdtest, "_fdtest")
#pragma binding(ucrtbase::_ldtest, "_ldtest")
short _dclass(double x);
short _fdclass(float x);
short _ldclass(long double x);
int _dsign(double x);
int _fdsign(float x);
int _ldsign(long double x);
int _dpcomp(double x, double y);
int _fdpcomp(float x, float y);
int _ldpcomp(long double x, long double y);
short _dtest(double *px);
short _fdtest(float *px);
short _ldtest(long double *px);
#endif

// C99 7.12p3-5: HUGE_VAL, HUGE_VALF and HUGE_VALL have the type their name
// gives; INFINITY and NAN are constant expressions of type float, NAN a quiet
// NaN with a clear sign bit.
#ifndef INFINITY
#define INFINITY __builtin_inff()
#endif
#ifndef NAN
#define NAN __builtin_nanf("")
#endif
#ifndef HUGE_VAL
#define HUGE_VAL __builtin_huge_val()
#endif
#ifndef HUGE_VALF
#define HUGE_VALF __builtin_huge_valf()
#endif
#ifndef HUGE_VALL
#define HUGE_VALL __builtin_huge_vall()
#endif

// C17 7.12p2: FLT_EVAL_METHOD is 0, so float and double expressions
// evaluate in their own types.
typedef float float_t;
typedef double double_t;

// The XSI constants of POSIX <math.h>.
#ifndef M_E
#define M_E        2.71828182845904523536
#endif
#ifndef M_LOG2E
#define M_LOG2E    1.44269504088896340736
#endif
#ifndef M_LOG10E
#define M_LOG10E   0.43429448190325182765
#endif
#ifndef M_LN2
#define M_LN2      0.69314718055994530942
#endif
#ifndef M_LN10
#define M_LN10     2.30258509299404568402
#endif
#ifndef M_PI
#define M_PI       3.14159265358979323846
#endif
#ifndef M_PI_2
#define M_PI_2     1.57079632679489661923
#endif
#ifndef M_PI_4
#define M_PI_4     0.78539816339744830962
#endif
#ifndef M_1_PI
#define M_1_PI     0.31830988618379067154
#endif
#ifndef M_2_PI
#define M_2_PI     0.63661977236758134308
#endif
#ifndef M_2_SQRTPI
#define M_2_SQRTPI 1.12837916709551257390
#endif
#ifndef M_SQRT2
#define M_SQRT2    1.41421356237309504880
#endif
#ifndef M_SQRT1_2
#define M_SQRT1_2  0.70710678118654752440
#endif

// TODO(#3043): XSI signgam, the sign of the last lgamma result.

// C17 7.12p9: errors are reported through the floating-point exceptions on
// every target. sqrt, fabs, floor, ceil and trunc are one instruction each,
// which raises the exceptions and sets no errno.
#define MATH_ERRNO 1
#define MATH_ERREXCEPT 2
#define math_errhandling MATH_ERREXCEPT

// C17 7.12p8: the values ilogb returns for a zero and a NaN, the C library's.
#if defined(__linux__) && defined(__aarch64__)
#define FP_ILOGB0 (-2147483647)
#define FP_ILOGBNAN 2147483647
#elif defined(_WIN32)
#define FP_ILOGB0 (-2147483647 - 1)
#define FP_ILOGBNAN 2147483647
#else
#define FP_ILOGB0 (-2147483647 - 1)
#define FP_ILOGBNAN (-2147483647 - 1)
#endif

// C99 7.12.3.1: floating-point category codes returned by fpclassify, the C
// library's values, which code built against its headers exchanges.
#ifndef FP_NAN
#ifdef __APPLE__
#define FP_NAN 1
#define FP_INFINITE 2
#define FP_ZERO 3
#define FP_NORMAL 4
#define FP_SUBNORMAL 5
#elif defined(_WIN32)
#define FP_NAN 0x0100
#define FP_NORMAL 0x0400
#define FP_INFINITE (FP_NAN | FP_NORMAL)
#define FP_ZERO 0x4000
#define FP_SUBNORMAL (FP_NORMAL | FP_ZERO)
#else
#define FP_NAN 0
#define FP_INFINITE 1
#define FP_ZERO 2
#define FP_SUBNORMAL 3
#define FP_NORMAL 4
#endif
#endif

// C99 7.12.3: the classification macros take any real floating type and
// classify the value in its own type, from its encoding, as the builtins
// do. The functions keep the macros' names so `(isnan)(x)` and `&isnan`
// still name a callable, as the double form.
#define __BADC_FP_CLASSES FP_NAN, FP_INFINITE, FP_NORMAL, FP_SUBNORMAL, FP_ZERO
static inline int fpclassify(double x) {
    return __builtin_fpclassify(__BADC_FP_CLASSES, x);
}
static inline int signbit(double x) {
    return __builtin_signbit(x);
}
static inline int isnan(double x) {
    return __builtin_isnan(x);
}
static inline int isinf(double x) {
    return __builtin_isinf(x);
}
static inline int isfinite(double x) {
    return __builtin_isfinite(x);
}
static inline int isnormal(double x) {
    return __builtin_isnormal(x);
}
#define fpclassify(x) __builtin_fpclassify(__BADC_FP_CLASSES, x)
#define isnan(x) __builtin_isnan(x)
#define isinf(x) __builtin_isinf(x)
#define isfinite(x) __builtin_isfinite(x)
#define isnormal(x) __builtin_isnormal(x)
#define signbit(x) __builtin_signbit(x)
// C99 7.12.14 relational macros over the builtins, as glibc's, the macOS
// SDK's and mingw-w64's headers have them: each argument is evaluated
// once, and a quiet NaN raises no invalid exception.
#define isgreater(x, y) __builtin_isgreater(x, y)
#define isgreaterequal(x, y) __builtin_isgreaterequal(x, y)
#define isless(x, y) __builtin_isless(x, y)
#define islessequal(x, y) __builtin_islessequal(x, y)
#define islessgreater(x, y) __builtin_islessgreater(x, y)
#define isunordered(x, y) __builtin_isunordered(x, y)
// C99 7.12.11.1: copysign copies the sign bit; copysignf reuses the double
// form, a float magnitude widening to double exactly. libc/lib/math_defs.c,
// libc/lib/scalbn.c and libc/lib/frexpf.c define __BADC_MATH_FN,
// __BADC_SCALBN_FN and __BADC_FREXPF_FN empty to take the bodies so marked
// as external definitions (C17 7.1.4p2); each group imports the same names.
#ifndef __BADC_MATH_FN
#define __BADC_MATH_FN static inline
#endif
#ifndef __BADC_SCALBN_FN
#define __BADC_SCALBN_FN static inline
#endif
#ifndef __BADC_FREXPF_FN
#define __BADC_FREXPF_FN static inline
#endif
__BADC_MATH_FN double copysign(double x, double y) {
    union {
        double d;
        unsigned long long u;
    } ax, ay;
    ax.d = x;
    ay.d = y;
    ax.u = (ax.u & 0x7fffffffffffffffULL) | (ay.u & 0x8000000000000000ULL);
    return ax.d;
}
__BADC_MATH_FN float copysignf(float x, float y) {
    return (float) copysign((double) x, (double) y);
}

// C99 7.12.12.1: fdim(x, y) is the positive difference x - y when
// x > y, otherwise +0; a NaN argument propagates.
__BADC_MATH_FN double fdim(double x, double y) {
    return (x > y || x != x || y != y) ? x - y : 0.0;
}
__BADC_MATH_FN float fdimf(float x, float y) {
    return (float) fdim((double) x, (double) y);
}

double sqrt(double x);
double log(double x);
double log10(double x);
double log2(double x);
double exp2(double x);
double exp(double x);
double pow(double base, double exp);
double floor(double x);
double ceil(double x);
double round(double x);
// C99 7.12.9.3 / 7.12.9.4: nearbyint / rint round to an integer value
// in floating-point format using the current rounding mode (rint may
// raise the inexact exception, nearbyint does not). 7.12.9.7: lround /
// llround round to the nearest integer, halfway cases away from zero,
// and return a long / long long.
double nearbyint(double x);
double rint(double x);
long lround(double x);
long long llround(double x);
// C99 7.12.9.5: lrint / llrint round to the nearest integer using the
// current rounding mode. 7.12.7.1 cbrt: cube root. 7.12.6.9 / 7.12.6.3
// log1p(x) = log(1+x), expm1(x) = exp(x)-1, accurate near zero.
// 7.12.10.2 remainder: IEEE remainder of x/y.
long lrint(double x);
long long llrint(double x);
double cbrt(double x);
double log1p(double x);
double expm1(double x);
double remainder(double x, double y);
double fabs(double x);
double fmod(double x, double y);
// C99 7.12.7.3: hypot(x, y) = sqrt(x*x + y*y) without overflow for
// representable results. C99 7.12.12.2 / 7.12.12.1: fmin / fmax return
// the lesser / greater operand, treating a single NaN as missing data.
double hypot(double x, double y);
double fmin(double x, double y);
double fmax(double x, double y);
double sin(double x);
double cos(double x);
double tan(double x);
double atan(double x);
double atan2(double y, double x);
double asin(double x);
double acos(double x);
double sinh(double x);
double cosh(double x);
double tanh(double x);
// C99 7.12.5.1-3: inverse hyperbolic functions.
double asinh(double x);
double acosh(double x);
double atanh(double x);
// C99 7.12.8.3 / 7.12.8.1 / 7.12.8.2: gamma and error functions.
double tgamma(double x);
double erf(double x);
double erfc(double x);
// C99 7.12.6.6: ldexp(x, exp) = x * 2^exp.
double ldexp(double x, int exp);
// C99 7.12.6.13: scalbn / scalbln compute x * FLT_RADIX^n; with the
// binary radix here that is ldexp, so they forward to it.
__BADC_SCALBN_FN double scalbn(double x, int n) {
    return ldexp(x, n);
}
__BADC_SCALBN_FN double scalbln(double x, long n) {
    return ldexp(x, (int) n);
}
__BADC_SCALBN_FN float scalbnf(float x, int n) {
    return (float) ldexp((double) x, n);
}
__BADC_SCALBN_FN float scalblnf(float x, long n) {
    return (float) ldexp((double) x, (int) n);
}
// C99 7.12.6.4: frexp(x, *exp) splits x into a normalized
// significand in [0.5, 1.0) and an integer exponent.
double frexp(double x, int *exp);
// C99 7.12.6.12: modf(x, *iptr) splits x into integer + fractional
// parts.
double modf(double x, double *iptr);
// C99 7.12.11.3: nextafter(x, y) is the next representable value after
// x toward y. 7.12.6.5: ilogb(x) is the integer exponent of x.
double nextafter(double x, double y);
int ilogb(double x);
// C99 7.12.9.8: trunc rounds toward zero.
double trunc(double x);

// C99 7.12 single-precision variants. A `float`-returning host function
// hands the result back in the low bits of the FP return register; the
// call-return bridge widens it before reading so the value survives.
float sqrtf(float x);
float logf(float x);
float log10f(float x);
float expf(float x);
float powf(float base, float exp);
float floorf(float x);
float ceilf(float x);
float roundf(float x);
float truncf(float x);
float fabsf(float x);
float fmodf(float x, float y);
float nextafterf(float x, float y);
int ilogbf(float x);
float sinf(float x);
float cosf(float x);
float tanf(float x);
float atanf(float x);
float atan2f(float y, float x);
float asinf(float x);
float acosf(float x);
float asinhf(float x);
float acoshf(float x);
float atanhf(float x);
float sinhf(float x);
float coshf(float x);
float tanhf(float x);
float log2f(float x);
float exp2f(float x);
float modff(float x, float *iptr);
long lrintf(float x);
long long llrintf(float x);
long lroundf(float x);
long long llroundf(float x);
#ifdef _WIN32
// The Universal CRT defines these in its header over the double forms
// and exports neither.
__BADC_FREXPF_FN float frexpf(float x, int *exp) { return (float)frexp(x, exp); }
__BADC_SCALBN_FN float ldexpf(float x, int exp) { return (float)ldexp(x, exp); }
#else
float frexpf(float x, int *exp);
float ldexpf(float x, int exp);
#endif
float tgammaf(float x);
float erff(float x);
float erfcf(float x);
float hypotf(float x, float y);
float fminf(float x, float y);
float fmaxf(float x, float y);
float nearbyintf(float x);
float rintf(float x);
float cbrtf(float x);
float log1pf(float x);
float expm1f(float x);
float remainderf(float x, float y);

// C99 7.12.13.1: fma(x, y, z) = x*y + z computed with a single
// rounding of the infinitely precise result. Tagged as an intrinsic so
// the call lowers to the target's fused multiply-add instruction
// (AArch64 FMADD, x86-64 FMA3 vfmadd231) rather than a libm call;
// `fmaf` is the single-precision form. The prototypes give the
// call-site type-checker the operand precision so non-matching
// arguments take the usual conversion path.
#ifndef __wasm__
#pragma intrinsic("fma")
#pragma intrinsic("fmaf")
#endif
double fma(double x, double y, double z);
float fmaf(float x, float y, float z);

// C99 7.12 `long double` variants.
long double logl(long double x);
long double log10l(long double x);
long double log2l(long double x);
long double exp2l(long double x);
long double expl(long double x);
long double roundl(long double x);
long double sinl(long double x);
long double cosl(long double x);
long double tanl(long double x);
long double atanl(long double x);
long double asinl(long double x);
long double acosl(long double x);
long double sinhl(long double x);
long double coshl(long double x);
long double tanhl(long double x);
long double asinhl(long double x);
long double acoshl(long double x);
long double atanhl(long double x);
long double tgammal(long double x);
long double erfl(long double x);
long double erfcl(long double x);
long double nearbyintl(long double x);
long double rintl(long double x);
long double cbrtl(long double x);
long double log1pl(long double x);
long double expm1l(long double x);
long double sqrtl(long double x);
long double fabsl(long double x);
long double floorl(long double x);
long double ceill(long double x);
long double truncl(long double x);
long double powl(long double x, long double y);
long double fmodl(long double x, long double y);
long double atan2l(long double x, long double y);
long double hypotl(long double x, long double y);
long double fminl(long double x, long double y);
long double fmaxl(long double x, long double y);
// C99 7.12.11.2: the quiet NaN whose payload `tagp` spells.
double nan(const char *tagp);
float nanf(const char *tagp);
long double nanl(const char *tagp);
long double nextafterl(long double x, long double y);
long double remainderl(long double x, long double y);
long double ldexpl(long double x, int exp);
long double frexpl(long double x, int *exp);
long double modfl(long double x, long double *iptr);
int ilogbl(long double x);
long lroundl(long double x);
long long llroundl(long double x);
long lrintl(long double x);
long long llrintl(long double x);
// C99 7.12.6.11 logb, 7.12.8.3 lgamma, 7.12.10.3 remquo, 7.12.11.4 nexttoward.
double logb(double x);
float logbf(float x);
long double logbl(long double x);
double lgamma(double x);
float lgammaf(float x);
long double lgammal(long double x);
double remquo(double x, double y, int *quo);
float remquof(float x, float y, int *quo);
long double remquol(long double x, long double y, int *quo);
double nexttoward(double x, long double y);
float nexttowardf(float x, long double y);
long double nexttowardl(long double x, long double y);
#if __LDBL_MANT_DIG__ != __DBL_MANT_DIG__
long double scalbnl(long double x, int n);
long double scalblnl(long double x, long n);
long double copysignl(long double x, long double y);
long double fdiml(long double x, long double y);
long double fmal(long double x, long double y, long double z);
#else
// The double forms below are header definitions; `long double` is
// `double` here.
__BADC_SCALBN_FN long double scalbnl(long double x, int n) {
    return scalbn(x, n);
}
__BADC_SCALBN_FN long double scalblnl(long double x, long n) {
    return scalbln(x, n);
}
__BADC_MATH_FN long double copysignl(long double x, long double y) {
    return copysign(x, y);
}
__BADC_MATH_FN long double fdiml(long double x, long double y) {
    return fdim(x, y);
}
__BADC_MATH_FN long double fmal(long double x, long double y, long double z) {
    return fma(x, y, z);
}
#endif

// Math functions that map to a single FP instruction lower to it
// rather than a library call (C99 7.12.7.5 / 7.12.7.2 / 7.12.9.2 /
// 7.12.9.1 / 7.12.9.8): square root (FSQRT; SQRTSD/SQRTSS), absolute
// value (FABS; sign-mask AND), and floor / ceil / trunc (FRINTM /
// FRINTP / FRINTZ; ROUNDSD/ROUNDSS with the rounding-mode immediate,
// SSE4.1). The x86-64 backend already requires FMA (Haswell), which
// implies SSE4.1. This removes the libm / ucrtbase dependency for these
// and, on Windows, supplies the `f`-forms the CRT does not export.
// `round` is not here: x86-64 ROUNDSS has no round-half-away-from-zero
// mode, so C99 `round` keeps a library binding.
#pragma intrinsic("sqrt")
#pragma intrinsic("sqrtf")
#pragma intrinsic("fabs")
#pragma intrinsic("fabsf")
#pragma intrinsic("floor")
#pragma intrinsic("floorf")
#pragma intrinsic("ceil")
#pragma intrinsic("ceilf")
#pragma intrinsic("trunc")
#pragma intrinsic("truncf")

#if defined(__APPLE__) || defined(__linux__)
#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::j0, "_j0")
#pragma binding(libc::j1, "_j1")
#pragma binding(libc::jn, "_jn")
#pragma binding(libc::y0, "_y0")
#pragma binding(libc::y1, "_y1")
#pragma binding(libc::yn, "_yn")
#endif
#ifdef __linux__
#pragma dylib(libm, "libm.so.6")
#pragma binding(libm::j0, "j0")
#pragma binding(libm::j1, "j1")
#pragma binding(libm::jn, "jn")
#pragma binding(libm::y0, "y0")
#pragma binding(libm::y1, "y1")
#pragma binding(libm::yn, "yn")
#endif
// XSI Bessel functions of the first (j) and second (y) kind.
double j0(double x);
double j1(double x);
double jn(int n, double x);
double y0(double x);
double y1(double x);
double yn(int n, double x);
#endif

// The sine and cosine of x in one call, stored through sinp and cosp: the
// C libraries' extensions under their own names.
#ifdef __APPLE__
void __sincos(double x, double *sinp, double *cosp);
void __sincosf(float x, float *sinp, float *cosp);
#endif
#if defined(__linux__) && defined(_GNU_SOURCE)
void sincos(double x, double *sinp, double *cosp);
void sincosf(float x, float *sinp, float *cosp);
void sincosl(long double x, long double *sinp, long double *cosp);
#endif
// 10^x: libSystem's names, and GNU's, which libc/lib/exp10.c defines elsewhere.
#ifdef __APPLE__
double __exp10(double x);
float __exp10f(float x);
#endif
#ifdef _GNU_SOURCE
double exp10(double x);
float exp10f(float x);
long double exp10l(long double x);
#endif
