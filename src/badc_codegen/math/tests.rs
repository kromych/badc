//! Known values and edge cases: the results of the libm crate 0.2.16, a
//! NaN where it gives one or the argument is outside the domain; the sign,
//! payload and quietness of a NaN result are those of the host's
//! arithmetic, so only its class is checked.

use super::*;
use core::f32::consts::{E as EF, PI as PIF};
use core::f64::consts::{E, PI};

const INF: f64 = f64::INFINITY;
const NAN: f64 = f64::NAN;
const MAX: f64 = f64::MAX;
const TINY: f64 = 5e-324;
const EPS: f64 = f64::EPSILON;
const INFF: f32 = f32::INFINITY;
const NANF: f32 = f32::NAN;
const TINYF: f32 = 1e-45;

fn same(got: f64, want: u64) -> bool {
    got.to_bits() == want || (got.is_nan() && f64::from_bits(want).is_nan())
}

fn same32(got: f32, want: u32) -> bool {
    got.to_bits() == want || (got.is_nan() && f32::from_bits(want).is_nan())
}

type Unary = (&'static str, fn(f64) -> f64, f64, u64);
type Unary32 = (&'static str, fn(f32) -> f32, f32, u32);
type Binary = (&'static str, fn(f64, f64) -> f64, f64, f64, u64);
type Binary32 = (&'static str, fn(f32, f32) -> f32, f32, f32, u32);

#[test]
fn binary64_functions_of_one_argument() {
    let cases: &[Unary] = &[
        ("acos", acos, 0.5, 0x3ff0c152382d7366),
        ("acos", acos, -1.0, 0x400921fb54442d18),
        ("acos", acos, 1.0, 0x0000000000000000),
        ("acos", acos, 1e-300, 0x3ff921fb54442d18),
        ("acos", acos, 1.0000000000000002, 0x7ff8000000000000),
        ("acos", acos, NAN, 0x7ff8000000000000),
        ("asin", asin, 0.5, 0x3fe0c152382d7366),
        ("asin", asin, -1.0, 0xbff921fb54442d18),
        ("asin", asin, 1.0, 0x3ff921fb54442d18),
        ("asin", asin, 1e-300, 0x01a56e1fc2f8f359),
        ("asin", asin, 1.0000000000000002, 0x7ff8000000000000),
        ("asin", asin, NAN, 0x7ff8000000000000),
        ("atan", atan, 0.5, 0x3fddac670561bb4f),
        ("atan", atan, 1.0, 0x3fe921fb54442d18),
        ("atan", atan, -1e300, 0xbff921fb54442d18),
        ("atan", atan, INF, 0x3ff921fb54442d18),
        ("atan", atan, 1e-310, 0x000012688b70e62b),
        ("atan", atan, -0.0, 0x8000000000000000),
        ("cos", cos, 0.5, 0x3fec1528065b7d50),
        ("cos", cos, -0.0, 0x3ff0000000000000),
        ("cos", cos, 1e-310, 0x3ff0000000000000),
        ("cos", cos, PI, 0xbff0000000000000),
        ("cos", cos, 1e22, 0x3fe0be2cef01c8f4),
        ("cos", cos, 1.5e300, 0xbfefb65356a4d22e),
        ("cos", cos, INF, 0x7ff8000000000000),
        ("sin", sin, 0.5, 0x3fdeaee8744b05f0),
        ("sin", sin, -0.0, 0x8000000000000000),
        ("sin", sin, 1e-310, 0x000012688b70e62b),
        ("sin", sin, PI, 0x3ca1a62633145c07),
        ("sin", sin, 1e22, 0xbfeb453ab76bf397),
        ("sin", sin, 1.5e300, 0x3fc120ccc995a42c),
        ("sin", sin, INF, 0x7ff8000000000000),
        ("tan", tan, 0.5, 0x3fe17b4f5bf3474a),
        ("tan", tan, -0.0, 0x8000000000000000),
        ("tan", tan, 1e-310, 0x000012688b70e62b),
        ("tan", tan, PI, 0xbca1a62633145c07),
        ("tan", tan, 1e22, 0xbffa0f79c1b6b258),
        ("tan", tan, 1.5e300, 0xbfc14897a52e2d6a),
        ("tan", tan, INF, 0x7ff8000000000000),
        ("acosh", acosh, 1.0, 0x0000000000000000),
        ("acosh", acosh, 2.0, 0x3ff5124271980434),
        ("acosh", acosh, 1e300, 0x40859bbfd8b83e43),
        ("acosh", acosh, 0.5, 0x7ff8000000000000),
        ("acosh", acosh, -49002.41693382872, 0x7ff8000000000000),
        ("acosh", acosh, -2.0, 0x7ff8000000000000),
        ("acosh", acosh, INF, 0x7ff0000000000000),
        ("asinh", asinh, 0.5, 0x3fdecc2caec5160a),
        ("asinh", asinh, -2.0, 0xbff719218313d087),
        ("asinh", asinh, 1e300, 0x40859bbfd8b83e43),
        ("asinh", asinh, 1e-310, 0x000012688b70e62b),
        ("asinh", asinh, -0.0, 0x8000000000000000),
        ("asinh", asinh, -INF, 0xfff0000000000000),
        ("atanh", atanh, 0.5, 0x3fe193ea7aad030a),
        ("atanh", atanh, -0.5, 0xbfe193ea7aad030a),
        ("atanh", atanh, 1.0, 0x7ff0000000000000),
        ("atanh", atanh, -1.0, 0xfff0000000000000),
        ("atanh", atanh, 2.0, 0x7ff8000000000000),
        ("atanh", atanh, -0.0, 0x8000000000000000),
        ("atanh", atanh, 1e-310, 0x000012688b70e62b),
        ("cosh", cosh, 0.5, 0x3ff20ac1862ae8d0),
        ("cosh", cosh, -1.0, 0x3ff8b07551d9f551),
        ("cosh", cosh, 25.0, 0x4220c3d3920962c9),
        ("cosh", cosh, 710.0, 0x7fe3e21a464507f9),
        ("cosh", cosh, 711.0, 0x7ff0000000000000),
        ("cosh", cosh, 1e-310, 0x3ff0000000000000),
        ("cosh", cosh, -INF, 0x7ff0000000000000),
        ("sinh", sinh, 0.5, 0x3fe0acd00fe63b97),
        ("sinh", sinh, -1.0, 0xbff2cd9fc44eb982),
        ("sinh", sinh, 25.0, 0x4220c3d3920962c9),
        ("sinh", sinh, 710.0, 0x7fe3e21a464507f9),
        ("sinh", sinh, 711.0, 0x7ff0000000000000),
        ("sinh", sinh, 1e-310, 0x000012688b70e62b),
        ("sinh", sinh, -INF, 0xfff0000000000000),
        ("tanh", tanh, 0.5, 0x3fdd9353d7568af3),
        ("tanh", tanh, -1.0, 0xbfe85efab514f394),
        ("tanh", tanh, 25.0, 0x3ff0000000000000),
        ("tanh", tanh, 710.0, 0x3ff0000000000000),
        ("tanh", tanh, 711.0, 0x3ff0000000000000),
        ("tanh", tanh, 1e-310, 0x000012688b70e62b),
        ("tanh", tanh, -INF, 0xbff0000000000000),
        ("exp", exp, 1.0, 0x4005bf0a8b14576a),
        ("exp", exp, -1.0, 0x3fd78b56362cef38),
        ("exp", exp, 709.7, 0x7fed75ae7a50ee14),
        ("exp", exp, 709.8, 0x7ff0000000000000),
        ("exp", exp, -745.0, 0x0000000000000001),
        ("exp", exp, -746.0, 0x0000000000000000),
        ("exp", exp, 1e-310, 0x3ff0000000000000),
        ("exp", exp, -INF, 0x0000000000000000),
        ("exp2", exp2, 10.0, 0x4090000000000000),
        ("exp2", exp2, 0.5, 0x3ff6a09e667f3bcd),
        ("exp2", exp2, -1022.5, 0x000b504f333f9de6),
        ("exp2", exp2, -1074.0, 0x0000000000000001),
        ("exp2", exp2, -1075.0, 0x0000000000000000),
        ("exp2", exp2, 1024.0, 0x7ff0000000000000),
        ("exp2", exp2, -INF, 0x0000000000000000),
        ("expm1", expm1, 1e-10, 0x3ddb7cdfd9dda4e3),
        ("expm1", expm1, 1.0, 0x3ffb7e151628aed2),
        ("expm1", expm1, -50.0, 0xbff0000000000000),
        ("expm1", expm1, 709.0, 0x7fdd422d2be5dc9b),
        ("expm1", expm1, 710.0, 0x7ff0000000000000),
        ("expm1", expm1, -0.0, 0x8000000000000000),
        ("expm1", expm1, -INF, 0xbff0000000000000),
        ("log", log, E, 0x3ff0000000000000),
        ("log", log, 1.0, 0x0000000000000000),
        ("log", log, 0.0, 0xfff0000000000000),
        ("log", log, -1.0, 0x7ff8000000000000),
        ("log", log, 1e-310, 0xc0864e69394d9508),
        ("log", log, 1e300, 0x4085963447f87fb5),
        ("log", log, INF, 0x7ff0000000000000),
        ("log10", log10, 1000.0, 0x4008000000000000),
        ("log10", log10, 2.0, 0x3fd34413509f79ff),
        ("log10", log10, 0.0, 0xfff0000000000000),
        ("log10", log10, -0.0, 0xfff0000000000000),
        ("log10", log10, -1.0, 0x7ff8000000000000),
        ("log10", log10, 1e-310, 0xc073600000000000),
        ("log10", log10, INF, 0x7ff0000000000000),
        ("log1p", log1p, 1e-10, 0x3ddb7cdfd9d1d693),
        ("log1p", log1p, -1.0, 0xfff0000000000000),
        ("log1p", log1p, -2.0, 0x7ff8000000000000),
        ("log1p", log1p, 1.0, 0x3fe62e42fefa39ef),
        ("log1p", log1p, 1e300, 0x4085963447f87fb5),
        ("log1p", log1p, -0.0, 0x8000000000000000),
        ("log2", log2, 8.0, 0x4008000000000000),
        ("log2", log2, 3.0, 0x3ff95c01a39fbd68),
        ("log2", log2, 0.0, 0xfff0000000000000),
        ("log2", log2, 1e-310, 0xc0901730dabca5f6),
        ("log2", log2, -INF, 0x7ff8000000000000),
        ("log2", log2, INF, 0x7ff0000000000000),
        ("cbrt", cbrt, 27.0, 0x4008000000000000),
        ("cbrt", cbrt, -8.0, 0xc000000000000000),
        ("cbrt", cbrt, 2.0, 0x3ff428a2f98d728b),
        ("cbrt", cbrt, 3.0, 0x3ff7137449123ef6),
        ("cbrt", cbrt, 1e-310, 0x2a7a9d1b0b5d7427),
        ("cbrt", cbrt, -0.0, 0x8000000000000000),
        ("cbrt", cbrt, INF, 0x7ff0000000000000),
        ("fabs", fabs, -1.5, 0x3ff8000000000000),
        ("fabs", fabs, -0.0, 0x0000000000000000),
        ("fabs", fabs, -INF, 0x7ff0000000000000),
        ("erf", erf, 0.5, 0x3fe0a7ef5c18edd2),
        ("erf", erf, -1.0, 0xbfeaf767a741088b),
        ("erf", erf, 6.0, 0x3ff0000000000000),
        ("erf", erf, 1e-20, 0x3bcaa4a230244ae0),
        ("erf", erf, 1e-310, 0x000014c5898977c4),
        ("erf", erf, -INF, 0xbff0000000000000),
        ("erfc", erfc, 0.5, 0x3fdeb02147ce245c),
        ("erfc", erfc, -1.0, 0x3ffd7bb3d3a08445),
        ("erfc", erfc, 0.0, 0x3ff0000000000000),
        ("erfc", erfc, 27.0, 0x0000000000019e0f),
        ("erfc", erfc, 30.0, 0x0000000000000000),
        ("erfc", erfc, -INF, 0x4000000000000000),
        ("lgamma", lgamma, 0.5, 0x3fe250d048e7a1bd),
        ("lgamma", lgamma, 1.0, 0x0000000000000000),
        ("lgamma", lgamma, 2.0, 0x0000000000000000),
        ("lgamma", lgamma, -0.5, 0x3ff43f89a3f0edd6),
        ("lgamma", lgamma, 0.0, 0x7ff0000000000000),
        ("lgamma", lgamma, -1.0, 0x7ff0000000000000),
        ("lgamma", lgamma, 100.0, 0x40767225b4879463),
        ("lgamma", lgamma, 3e305, 0x7ff0000000000000),
        ("tgamma", tgamma, 0.5, 0x3ffc5bf891b4ef6a),
        ("tgamma", tgamma, 5.0, 0x4038000000000000),
        ("tgamma", tgamma, -0.5, 0xc00c5bf891b4ef6b),
        ("tgamma", tgamma, 0.0, 0x7ff0000000000000),
        ("tgamma", tgamma, -0.0, 0xfff0000000000000),
        ("tgamma", tgamma, -1.0, 0x7ff8000000000000),
        ("tgamma", tgamma, 171.0, 0x7fa4ab7864418638),
        ("tgamma", tgamma, 172.0, 0x7ff0000000000000),
        ("tgamma", tgamma, -200.5, 0x8000000000000000),
        ("ceil", ceil, 2.5, 0x4008000000000000),
        ("ceil", ceil, -2.5, 0xc000000000000000),
        ("ceil", ceil, 0.49999999999999994, 0x3ff0000000000000),
        ("ceil", ceil, -0.5, 0x8000000000000000),
        ("ceil", ceil, 4503599627370497.0, 0x4330000000000001),
        ("ceil", ceil, -0.0, 0x8000000000000000),
        ("ceil", ceil, 1e-310, 0x3ff0000000000000),
        ("ceil", ceil, INF, 0x7ff0000000000000),
        ("floor", floor, 2.5, 0x4000000000000000),
        ("floor", floor, -2.5, 0xc008000000000000),
        ("floor", floor, 0.49999999999999994, 0x0000000000000000),
        ("floor", floor, -0.5, 0xbff0000000000000),
        ("floor", floor, 4503599627370497.0, 0x4330000000000001),
        ("floor", floor, -0.0, 0x8000000000000000),
        ("floor", floor, 1e-310, 0x0000000000000000),
        ("floor", floor, INF, 0x7ff0000000000000),
        ("round", round, 2.5, 0x4008000000000000),
        ("round", round, -2.5, 0xc008000000000000),
        ("round", round, 0.49999999999999994, 0x0000000000000000),
        ("round", round, -0.5, 0xbff0000000000000),
        ("round", round, 4503599627370497.0, 0x4330000000000001),
        ("round", round, -0.0, 0x8000000000000000),
        ("round", round, 1e-310, 0x0000000000000000),
        ("round", round, INF, 0x7ff0000000000000),
        ("trunc", trunc, 2.5, 0x4000000000000000),
        ("trunc", trunc, -2.5, 0xc000000000000000),
        ("trunc", trunc, 0.49999999999999994, 0x0000000000000000),
        ("trunc", trunc, -0.5, 0x8000000000000000),
        ("trunc", trunc, 4503599627370497.0, 0x4330000000000001),
        ("trunc", trunc, -0.0, 0x8000000000000000),
        ("trunc", trunc, 1e-310, 0x0000000000000000),
        ("trunc", trunc, INF, 0x7ff0000000000000),
        ("sqrt", sqrt, 2.0, 0x3ff6a09e667f3bcd),
        ("sqrt", sqrt, 4.0, 0x4000000000000000),
        ("sqrt", sqrt, 1e-310, 0x1fc1297872d9cbae),
        ("sqrt", sqrt, TINY, 0x1e60000000000000),
        ("sqrt", sqrt, MAX, 0x5fefffffffffffff),
        ("sqrt", sqrt, -1.0, 0x7ff8000000000000),
        ("sqrt", sqrt, -0.0, 0x8000000000000000),
        ("sqrt", sqrt, INF, 0x7ff0000000000000),
    ];
    for &(name, f, x, want) in cases {
        let got = f(x);
        assert!(
            same(got, want),
            "{name}({x:e}) = {got:e} ({:#x}), want {want:#x}",
            got.to_bits()
        );
    }
}

#[test]
fn binary32_functions_of_one_argument() {
    let cases: &[Unary32] = &[
        ("acosf", acosf, 0.5, 0x3f860a92),
        ("acosf", acosf, -1.0, 0x40490fda),
        ("acosf", acosf, 1.0, 0x00000000),
        ("acosf", acosf, 1.0000001, 0x7fc00000),
        ("acosf", acosf, NANF, 0x7fc00000),
        ("asinf", asinf, 0.5, 0x3f060a92),
        ("asinf", asinf, -1.0, 0xbfc90fdb),
        ("asinf", asinf, 1.0, 0x3fc90fdb),
        ("asinf", asinf, 1.0000001, 0x7fc00000),
        ("asinf", asinf, NANF, 0x7fc00000),
        ("atanf", atanf, 0.5, 0x3eed6338),
        ("atanf", atanf, 1.0, 0x3f490fdb),
        ("atanf", atanf, -1e30, 0xbfc90fda),
        ("atanf", atanf, INFF, 0x3fc90fda),
        ("atanf", atanf, 1e-40, 0x000116c2),
        ("cosf", cosf, 0.5, 0x3f60a940),
        ("cosf", cosf, -0.0, 0x3f800000),
        ("cosf", cosf, 1e-40, 0x3f800000),
        ("cosf", cosf, PIF, 0xbf800000),
        ("cosf", cosf, 1e22, 0x3f2dd6f7),
        ("cosf", cosf, 3e38, 0xbef7f57c),
        ("cosf", cosf, INFF, 0x7fc00000),
        ("sinf", sinf, 0.5, 0x3ef57744),
        ("sinf", sinf, -0.0, 0x80000000),
        ("sinf", sinf, 1e-40, 0x000116c2),
        ("sinf", sinf, PIF, 0xb3bbbd2e),
        ("sinf", sinf, 1e22, 0xbf3becc4),
        ("sinf", sinf, 3e38, 0x3f5ff9c4),
        ("sinf", sinf, INFF, 0x7fc00000),
        ("tanf", tanf, 0.5, 0x3f0bda7b),
        ("tanf", tanf, -0.0, 0x80000000),
        ("tanf", tanf, 1e-40, 0x000116c2),
        ("tanf", tanf, PIF, 0x33bbbd2f),
        ("tanf", tanf, 1e22, 0xbf8a5efe),
        ("tanf", tanf, 3e38, 0xbfe73d2d),
        ("tanf", tanf, INFF, 0x7fc00000),
        ("acoshf", acoshf, 1.0, 0x00000000),
        ("acoshf", acoshf, 2.0, 0x3fa89214),
        ("acoshf", acoshf, 1e30, 0x428b8a99),
        ("acoshf", acoshf, 0.5, 0x7fc00000),
        ("acoshf", acoshf, -268.02417, 0x7fc00000),
        ("acoshf", acoshf, -2.0, 0x7fc00000),
        ("asinhf", asinhf, 0.5, 0x3ef66166),
        ("asinhf", asinhf, -2.0, 0xbfb8c90c),
        ("asinhf", asinhf, 1e30, 0x428b8a99),
        ("asinhf", asinhf, 1e-40, 0x000116c2),
        ("atanhf", atanhf, 0.5, 0x3f0c9f54),
        ("atanhf", atanhf, 1.0, 0x7f800000),
        ("atanhf", atanhf, -1.0, 0xff800000),
        ("atanhf", atanhf, 2.0, 0x7fc00000),
        ("atanhf", atanhf, 1e-40, 0x000116c2),
        ("coshf", coshf, 0.5, 0x3f90560c),
        ("coshf", coshf, -1.0, 0x3fc583aa),
        ("coshf", coshf, 89.0, 0x7f28e166),
        ("coshf", coshf, 90.0, 0x7f800000),
        ("coshf", coshf, 1e-40, 0x3f800000),
        ("coshf", coshf, -INFF, 0x7f800000),
        ("sinhf", sinhf, 0.5, 0x3f056680),
        ("sinhf", sinhf, -1.0, 0xbf966cfe),
        ("sinhf", sinhf, 89.0, 0x7f28e166),
        ("sinhf", sinhf, 90.0, 0x7f800000),
        ("sinhf", sinhf, 1e-40, 0x000116c2),
        ("sinhf", sinhf, -INFF, 0xff800000),
        ("tanhf", tanhf, 0.5, 0x3eec9a9e),
        ("tanhf", tanhf, -1.0, 0xbf42f7d6),
        ("tanhf", tanhf, 89.0, 0x3f800000),
        ("tanhf", tanhf, 90.0, 0x3f800000),
        ("tanhf", tanhf, 1e-40, 0x000116c2),
        ("tanhf", tanhf, -INFF, 0xbf800000),
        ("expf", expf, 1.0, 0x402df854),
        ("expf", expf, 88.7, 0x7f7a37fc),
        ("expf", expf, 88.8, 0x7f800000),
        ("expf", expf, -103.0, 0x00000001),
        ("expf", expf, -104.0, 0x00000000),
        ("expf", expf, -INFF, 0x00000000),
        ("exp2f", exp2f, 10.0, 0x44800000),
        ("exp2f", exp2f, 0.5, 0x3fb504f3),
        ("exp2f", exp2f, -149.0, 0x00000001),
        ("exp2f", exp2f, -150.0, 0x00000000),
        ("exp2f", exp2f, 128.0, 0x7f800000),
        ("expm1f", expm1f, 1e-5, 0x3727c5e3),
        ("expm1f", expm1f, 1.0, 0x3fdbf0a8),
        ("expm1f", expm1f, -20.0, 0xbf800000),
        ("expm1f", expm1f, 89.0, 0x7f800000),
        ("logf", logf, EF, 0x3f800000),
        ("logf", logf, 1.0, 0x00000000),
        ("logf", logf, 0.0, 0xff800000),
        ("logf", logf, -1.0, 0x7fc00000),
        ("logf", logf, 1e-40, 0xc2b834f2),
        ("logf", logf, INFF, 0x7f800000),
        ("log10f", log10f, 1000.0, 0x40400000),
        ("log10f", log10f, 0.0, 0xff800000),
        ("log10f", log10f, -1.0, 0x7fc00000),
        ("log10f", log10f, 1e-40, 0xc2200001),
        ("log1pf", log1pf, 1e-5, 0x3727c575),
        ("log1pf", log1pf, -1.0, 0xff800000),
        ("log1pf", log1pf, -2.0, 0x7fc00000),
        ("log1pf", log1pf, 1.0, 0x3f317218),
        ("log2f", log2f, 8.0, 0x40400000),
        ("log2f", log2f, 3.0, 0x3fcae00d),
        ("log2f", log2f, 0.0, 0xff800000),
        ("log2f", log2f, 1e-40, 0xc304e08c),
        ("cbrtf", cbrtf, 27.0, 0x40400000),
        ("cbrtf", cbrtf, -8.0, 0xc0000000),
        ("cbrtf", cbrtf, 2.0, 0x3fa14518),
        ("cbrtf", cbrtf, 1e-40, 0x295109c8),
        ("cbrtf", cbrtf, INFF, 0x7f800000),
        ("fabsf", fabsf, -1.5, 0x3fc00000),
        ("fabsf", fabsf, -0.0, 0x00000000),
        ("erff", erff, 0.5, 0x3f053f7b),
        ("erff", erff, -1.0, 0xbf57bb3d),
        ("erff", erff, 4.0, 0x3f800000),
        ("erff", erff, 1e-40, 0x00013a8b),
        ("erfcf", erfcf, 0.5, 0x3ef5810a),
        ("erfcf", erfcf, -1.0, 0x3febdd9f),
        ("erfcf", erfcf, 10.0, 0x00000002),
        ("erfcf", erfcf, 11.0, 0x00000000),
        ("lgammaf", lgammaf, 0.5, 0x3f128682),
        ("lgammaf", lgammaf, 1.0, 0x00000000),
        ("lgammaf", lgammaf, -0.5, 0x3fa1fc4d),
        ("lgammaf", lgammaf, 0.0, 0x7f800000),
        ("lgammaf", lgammaf, -1.0, 0x7f800000),
        ("lgammaf", lgammaf, 1e37, 0x7f800000),
        ("tgammaf", tgammaf, 0.5, 0x3fe2dfc5),
        ("tgammaf", tgammaf, 5.0, 0x41c00000),
        ("tgammaf", tgammaf, -0.5, 0xc062dfc5),
        ("tgammaf", tgammaf, 0.0, 0x7f800000),
        ("tgammaf", tgammaf, -1.0, 0x7fc00000),
        ("tgammaf", tgammaf, 35.0, 0x7f5e1bc5),
        ("tgammaf", tgammaf, 36.0, 0x7f800000),
        ("ceilf", ceilf, 2.5, 0x40400000),
        ("ceilf", ceilf, -2.5, 0xc0000000),
        ("ceilf", ceilf, 0.49999997, 0x3f800000),
        ("ceilf", ceilf, -0.5, 0x80000000),
        ("ceilf", ceilf, 8388609.0, 0x4b000001),
        ("ceilf", ceilf, -0.0, 0x80000000),
        ("ceilf", ceilf, 1e-40, 0x3f800000),
        ("ceilf", ceilf, INFF, 0x7f800000),
        ("floorf", floorf, 2.5, 0x40000000),
        ("floorf", floorf, -2.5, 0xc0400000),
        ("floorf", floorf, 0.49999997, 0x00000000),
        ("floorf", floorf, -0.5, 0xbf800000),
        ("floorf", floorf, 8388609.0, 0x4b000001),
        ("floorf", floorf, -0.0, 0x80000000),
        ("floorf", floorf, 1e-40, 0x00000000),
        ("floorf", floorf, INFF, 0x7f800000),
        ("roundf", roundf, 2.5, 0x40400000),
        ("roundf", roundf, -2.5, 0xc0400000),
        ("roundf", roundf, 0.49999997, 0x00000000),
        ("roundf", roundf, -0.5, 0xbf800000),
        ("roundf", roundf, 8388609.0, 0x4b000001),
        ("roundf", roundf, -0.0, 0x80000000),
        ("roundf", roundf, 1e-40, 0x00000000),
        ("roundf", roundf, INFF, 0x7f800000),
        ("truncf", truncf, 2.5, 0x40000000),
        ("truncf", truncf, -2.5, 0xc0000000),
        ("truncf", truncf, 0.49999997, 0x00000000),
        ("truncf", truncf, -0.5, 0x80000000),
        ("truncf", truncf, 8388609.0, 0x4b000001),
        ("truncf", truncf, -0.0, 0x80000000),
        ("truncf", truncf, 1e-40, 0x00000000),
        ("truncf", truncf, INFF, 0x7f800000),
        ("sqrtf", sqrtf, 2.0, 0x3fb504f3),
        ("sqrtf", sqrtf, 4.0, 0x40000000),
        ("sqrtf", sqrtf, 1e-40, 0x1e3ce4e7),
        ("sqrtf", sqrtf, TINYF, 0x1a3504f3),
        ("sqrtf", sqrtf, f32::MAX, 0x5f7fffff),
        ("sqrtf", sqrtf, -1.0, 0x7fc00000),
        ("sqrtf", sqrtf, -0.0, 0x80000000),
        ("sqrtf", sqrtf, INFF, 0x7f800000),
    ];
    for &(name, f, x, want) in cases {
        let got = f(x);
        assert!(
            same32(got, want),
            "{name}({x:e}) = {got:e} ({:#x}), want {want:#x}",
            got.to_bits()
        );
    }
}

#[test]
fn binary64_functions_of_two_arguments() {
    let cases: &[Binary] = &[
        ("atan2", atan2, 1.0, 1.0, 0x3fe921fb54442d18),
        ("atan2", atan2, 1.0, -1.0, 0x4002d97c7f3321d2),
        ("atan2", atan2, -0.0, -1.0, 0xc00921fb54442d18),
        ("atan2", atan2, 0.0, -0.0, 0x400921fb54442d18),
        ("atan2", atan2, INF, INF, 0x3fe921fb54442d18),
        ("atan2", atan2, 1e-300, 1e300, 0x0000000000000000),
        ("atan2", atan2, NAN, 1.0, 0x7ff8000000000000),
        ("pow", pow, 2.0, 10.0, 0x4090000000000000),
        ("pow", pow, 2.0, 0.5, 0x3ff6a09e667f3bcd),
        ("pow", pow, -8.0, 1.0 / 3.0, 0x7ff8000000000000),
        ("pow", pow, -2.0, 3.0, 0xc020000000000000),
        ("pow", pow, 0.0, -1.0, 0x7ff0000000000000),
        ("pow", pow, -0.0, -3.0, 0xfff0000000000000),
        ("pow", pow, 1.0, NAN, 0x3ff0000000000000),
        ("pow", pow, NAN, 0.0, 0x3ff0000000000000),
        ("pow", pow, 10.0, 308.5, 0x7ff0000000000000),
        ("pow", pow, 2.0, -1075.0, 0x0000000000000000),
        ("pow", pow, -1.0, INF, 0x3ff0000000000000),
        ("pow", pow, 0.5, -INF, 0x7ff0000000000000),
        ("fmod", fmod, 5.5, 2.0, 0x3ff8000000000000),
        ("fmod", fmod, -5.5, 2.0, 0xbff8000000000000),
        ("fmod", fmod, 1e300, 3.0, 0x0000000000000000),
        ("fmod", fmod, 1.0, 0.0, 0x7ff8000000000000),
        ("fmod", fmod, INF, 1.0, 0x7ff8000000000000),
        ("fmod", fmod, 1.0, INF, 0x3ff0000000000000),
        ("fmod", fmod, 1.5e-323, 1e-323, 0x0000000000000001),
        ("remainder", remainder, 5.0, 2.0, 0x3ff0000000000000),
        ("remainder", remainder, 7.0, 2.0, 0xbff0000000000000),
        ("remainder", remainder, -7.0, 2.0, 0x3ff0000000000000),
        ("remainder", remainder, 1e300, 3.0, 0x0000000000000000),
        ("remainder", remainder, 1.0, 0.0, 0x7ff8000000000000),
        ("hypot", hypot, 3.0, 4.0, 0x4014000000000000),
        ("hypot", hypot, 1e300, 1e300, 0x7e40e4d50f99b211),
        ("hypot", hypot, INF, NAN, 0x7ff0000000000000),
        ("hypot", hypot, TINY, TINY, 0x0000000000000001),
        ("hypot", hypot, -3.0, 0.0, 0x4008000000000000),
        ("fdim", fdim, 5.0, 3.0, 0x4000000000000000),
        ("fdim", fdim, 3.0, 5.0, 0x0000000000000000),
        ("fdim", fdim, NAN, 1.0, 0x7ff8000000000000),
        ("fmax", fmax, 1.0, NAN, 0x3ff0000000000000),
        ("fmax", fmax, NAN, 1.0, 0x3ff0000000000000),
        ("fmax", fmax, -0.0, 0.0, 0x8000000000000000),
        ("fmax", fmax, 1.0, 2.0, 0x4000000000000000),
        ("fmin", fmin, 1.0, NAN, 0x3ff0000000000000),
        ("fmin", fmin, NAN, 1.0, 0x3ff0000000000000),
        ("fmin", fmin, 0.0, -0.0, 0x8000000000000000),
        ("fmin", fmin, 1.0, 2.0, 0x3ff0000000000000),
        ("copysign", copysign, 1.0, -0.0, 0xbff0000000000000),
        ("copysign", copysign, -INF, 1.0, 0x7ff0000000000000),
        ("copysign", copysign, 2.0, -NAN, 0xc000000000000000),
        ("nextafter", nextafter, 1.0, 2.0, 0x3ff0000000000001),
        ("nextafter", nextafter, 1.0, 0.0, 0x3fefffffffffffff),
        ("nextafter", nextafter, 0.0, -1.0, 0x8000000000000001),
        ("nextafter", nextafter, MAX, INF, 0x7ff0000000000000),
        ("nextafter", nextafter, TINY, 0.0, 0x0000000000000000),
        ("nextafter", nextafter, 1.0, 1.0, 0x3ff0000000000000),
    ];
    for &(name, f, x, y, want) in cases {
        let got = f(x, y);
        assert!(
            same(got, want),
            "{name}({x:e}, {y:e}) = {got:e}, want {want:#x}"
        );
    }
}

#[test]
fn binary32_functions_of_two_arguments() {
    let cases: &[Binary32] = &[
        ("atan2f", atan2f, 1.0, -1.0, 0x4016cbe4),
        ("atan2f", atan2f, -0.0, -1.0, 0xc0490fdb),
        ("atan2f", atan2f, INFF, INFF, 0x3f490fdb),
        ("powf", powf, 2.0, 10.0, 0x44800000),
        ("powf", powf, -2.0, 3.0, 0xc1000000),
        ("powf", powf, -8.0, 0.5, 0x7fc00000),
        ("powf", powf, 10.0, 39.0, 0x7f800000),
        ("powf", powf, -0.0, -3.0, 0xff800000),
        ("fmodf", fmodf, 5.5, 2.0, 0x3fc00000),
        ("fmodf", fmodf, -5.5, 2.0, 0xbfc00000),
        ("fmodf", fmodf, 1e30, 3.0, 0x00000000),
        ("fmodf", fmodf, 1.0, 0.0, 0x7fc00000),
        ("remainderf", remainderf, 5.0, 2.0, 0x3f800000),
        ("remainderf", remainderf, 7.0, 2.0, 0xbf800000),
        ("hypotf", hypotf, 3.0, 4.0, 0x40a00000),
        ("hypotf", hypotf, 1e30, 1e30, 0x718ecc90),
        ("hypotf", hypotf, INFF, NANF, 0x7f800000),
        ("fdimf", fdimf, 5.0, 3.0, 0x40000000),
        ("fdimf", fdimf, 3.0, 5.0, 0x00000000),
        ("fmaxf", fmaxf, 1.0, NANF, 0x3f800000),
        ("fmaxf", fmaxf, -0.0, 0.0, 0x80000000),
        ("fminf", fminf, NANF, 1.0, 0x3f800000),
        ("fminf", fminf, 0.0, -0.0, 0x80000000),
        ("copysignf", copysignf, 1.0, -0.0, 0xbf800000),
        ("copysignf", copysignf, -INFF, 1.0, 0x7f800000),
        ("nextafterf", nextafterf, 1.0, 2.0, 0x3f800001),
        ("nextafterf", nextafterf, 0.0, -1.0, 0x80000001),
        ("nextafterf", nextafterf, f32::MAX, INFF, 0x7f800000),
    ];
    for &(name, f, x, y, want) in cases {
        let got = f(x, y);
        assert!(
            same32(got, want),
            "{name}({x:e}, {y:e}) = {got:e}, want {want:#x}"
        );
    }
}

#[test]
fn fma_rounds_once() {
    let cases: &[(f64, f64, f64, u64)] = &[
        (1.0 + EPS, 1.0 - EPS, -1.0, 0xb970000000000000),
        (0.1, 10.0, -1.0, 0x3c90000000000000),
        (f64::MIN_POSITIVE, 0.5, 0.0, 0x0008000000000000),
        (f64::MIN_POSITIVE, 0.75, -0.0, 0x000c000000000000),
        (1e-200, 1e-200, 0.0, 0x0000000000000000),
        (1e-200, -1e-200, 5e-324, 0x0000000000000001),
        (f64::MAX, 2.0, -f64::MAX, 0x7fefffffffffffff),
        (1e308, 10.0, -f64::INFINITY, 0xfff0000000000000),
        (f64::INFINITY, 0.0, 1.0, 0x7ff8000000000000),
        (1.0, 1.0, f64::INFINITY, 0x7ff0000000000000),
        (2.0, 3.0, -6.0, 0x0000000000000000),
        (-2.0, 3.0, 6.0, 0x0000000000000000),
        (3.0, 1.0 / 3.0, -1.0, 0xbc90000000000000),
    ];
    for &(x, y, z, want) in cases {
        let got = fma(x, y, z);
        assert!(
            same(got, want),
            "fma({x:e}, {y:e}, {z:e}) = {got:e}, want {want:#x}"
        );
    }
}

#[test]
fn scaling_rounds_once_at_the_range_ends() {
    let cases: &[(f64, i32, u64)] = &[
        (1.0, 1024, 0x7ff0000000000000),
        (1.0, -1074, 0x0000000000000001),
        (1.0, -1075, 0x0000000000000000),
        (1.5, -1075, 0x0000000000000001),
        (f64::MAX, -2098, 0x0000000000000001),
        (5e-324, 2098, 0x7ff0000000000000),
        (1.0, 2147483647, 0x7ff0000000000000),
        (1.0, -2147483648, 0x0000000000000000),
        (3.0, 1, 0x4018000000000000),
    ];
    for &(x, n, want) in cases {
        assert!(
            same(scalbn(x, n), want) && same(ldexp(x, n), want),
            "scalbn({x:e}, {n})"
        );
    }
    let cases: &[(f32, i32, u32)] = &[
        (1.0, 128, 0x7f800000),
        (1.0, -149, 0x00000001),
        (1.0, -150, 0x00000000),
        (1.5, -150, 0x00000001),
        (f32::MAX, -277, 0x00000001),
        (3.0, 1, 0x40c00000),
    ];
    for &(x, n, want) in cases {
        assert!(same32(scalbnf(x, n), want), "scalbnf({x:e}, {n})");
    }
}

#[test]
fn decomposition_into_significand_exponent_and_integral_part() {
    let cases: &[(f64, u64, i32, u64, u64, i32)] = &[
        (
            8.0,
            0x3fe0000000000000,
            4,
            0x0000000000000000,
            0x4020000000000000,
            3,
        ),
        (
            TINY,
            0x3fe0000000000000,
            -1073,
            0x0000000000000001,
            0x0000000000000000,
            -1074,
        ),
        (
            -0.0,
            0x8000000000000000,
            0,
            0x8000000000000000,
            0x8000000000000000,
            -2147483648,
        ),
        (
            INF,
            0x7ff0000000000000,
            0,
            0x0000000000000000,
            0x7ff0000000000000,
            2147483647,
        ),
        (
            -3.25,
            0xbfea000000000000,
            2,
            0xbfd0000000000000,
            0xc008000000000000,
            1,
        ),
        (
            1e300,
            0x3fe7e43c8800759c,
            997,
            0x0000000000000000,
            0x7e37e43c8800759c,
            996,
        ),
    ];
    for &(x, m, e, frac, int, log) in cases {
        let ((gm, ge), (gf, gi)) = (frexp(x), modf(x));
        assert!(same(gm, m) && ge == e, "frexp({x:e}) = ({gm:e}, {ge})");
        assert!(
            same(gf, frac) && same(gi, int),
            "modf({x:e}) = ({gf:e}, {gi:e})"
        );
        assert_eq!(ilogb(x), log, "ilogb({x:e})");
    }
    let cases: &[(f32, u32, i32, u32, u32, i32)] = &[
        (8.0, 0x3f000000, 4, 0x00000000, 0x41000000, 3),
        (TINYF, 0x3f000000, -148, 0x00000001, 0x00000000, -149),
        (-0.0, 0x80000000, 0, 0x80000000, 0x80000000, -2147483648),
        (INFF, 0x7f800000, 0, 0x00000000, 0x7f800000, 2147483647),
        (-3.25, 0xbf500000, 2, 0xbe800000, 0xc0400000, 1),
        (1e30, 0x3f49f2ca, 100, 0x00000000, 0x7149f2ca, 99),
    ];
    for &(x, m, e, frac, int, log) in cases {
        let ((gm, ge), (gf, gi)) = (frexpf(x), modff(x));
        assert!(same32(gm, m) && ge == e, "frexpf({x:e}) = ({gm:e}, {ge})");
        assert!(
            same32(gf, frac) && same32(gi, int),
            "modff({x:e}) = ({gf:e}, {gi:e})"
        );
        assert_eq!(ilogbf(x), log, "ilogbf({x:e})");
    }
    assert!(same(frexp(NAN).0, NAN.to_bits()) && same(modf(NAN).1, NAN.to_bits()));
    assert_eq!(
        (ilogb(0.0), ilogb(NAN), ilogbf(0.0)),
        (i32::MIN, i32::MIN, i32::MIN)
    );
}

#[test]
fn remquo_rounds_the_quotient_to_even() {
    let cases: &[(f64, f64, u64, i32, u32, i32)] = &[
        (5.0, 2.0, 0x3ff0000000000000, 2, 0x3f800000, 2),
        (7.0, 2.0, 0xbff0000000000000, 4, 0xbf800000, 4),
        (-7.0, 2.0, 0x3ff0000000000000, -4, 0x3f800000, -4),
        (10.0, 3.0, 0x3ff0000000000000, 3, 0x3f800000, 3),
        (1e300, 3.0, 0x0000000000000000, 0, 0x7fc00000, 0),
        (1.0, 0.0, 0x7ff8000000000000, 0, 0x7fc00000, 0),
    ];
    for &(x, y, r, q, rf, qf) in cases {
        let ((gr, gq), (grf, gqf)) = (remquo(x, y), remquof(x as f32, y as f32));
        assert!(
            same(gr, r) && gq == q,
            "remquo({x:e}, {y:e}) = ({gr:e}, {gq})"
        );
        assert!(
            same32(grf, rf) && gqf == qf,
            "remquof({x:e}, {y:e}) = ({grf:e}, {gqf})"
        );
    }
}

#[test]
fn nan_results_are_the_same_on_every_host() {
    let (a, b) = (
        f64::from_bits(0x7ff0_0000_0000_0001),
        -f64::from_bits(0x7ff8_0000_0000_0042),
    );
    let qa = 0x7ff8_0000_0000_0001;
    let two: [(&str, f64); 11] = [
        ("atan2", atan2(a, b)),
        ("pow", pow(a, b)),
        ("hypot", hypot(a, b)),
        ("fmod", fmod(a, b)),
        ("remainder", remainder(a, b)),
        ("remquo", remquo(a, b).0),
        ("fdim", fdim(a, b)),
        ("fmax", fmax(a, b)),
        ("fmin", fmin(a, b)),
        ("nextafter", nextafter(a, b)),
        ("fma", fma(a, f64::INFINITY, b)),
    ];
    for (name, r) in two {
        assert_eq!(r.to_bits(), qa, "{name}");
    }
    assert_eq!(fma(f64::INFINITY, 0.0, b).to_bits(), b.to_bits());
    for r in [floor(a), ceil(a), trunc(a), round(a)] {
        assert_eq!(r.to_bits(), qa);
    }
    let (af, bf) = (f32::from_bits(0x7f80_0001), -f32::from_bits(0x7fc0_0042));
    for r in [floorf(af), ceilf(af), truncf(af), roundf(af)] {
        assert_eq!(r.to_bits(), 0x7fc0_0001);
    }
    for r in [
        atan2f(af, bf),
        powf(af, bf),
        hypotf(af, bf),
        fmodf(af, bf),
        remainderf(af, bf),
    ] {
        assert_eq!(r.to_bits(), 0x7fc0_0001);
    }
    for r in [
        fdimf(af, bf),
        fmaxf(af, bf),
        fminf(af, bf),
        nextafterf(af, bf),
    ] {
        assert_eq!(r.to_bits(), 0x7fc0_0001);
    }
    for r in [
        acos(2.0),
        log(-1.0),
        sin(f64::INFINITY),
        pow(-8.0, 0.5),
        fmod(1.0, 0.0),
    ] {
        assert_eq!(r.to_bits(), f64::NAN.to_bits());
    }
    let inf = f64::INFINITY;
    for r in [
        fma(inf, 0.0, 1.0),
        fma(inf, 1.0, -inf),
        remquo(inf, 1.0).0,
        tgamma(-1.0),
    ] {
        assert_eq!(r.to_bits(), f64::NAN.to_bits());
    }
    for r in [
        acosf(2.0),
        logf(-1.0),
        sinf(f32::INFINITY),
        powf(-8.0, 0.5),
        tgammaf(-1.0),
    ] {
        assert_eq!(r.to_bits(), f32::NAN.to_bits());
    }
}

/// The bits of the `double` and of the `float` value are those of gcc for
/// constant arguments, which it rounds once.
#[test]
fn a_constant_value_is_the_nearest_one() {
    for (base, x, y, double, float) in [
        (
            "pow",
            3.141592653589793,
            2.5,
            0x40317e50a9dc6553,
            Some(0x418bf286),
        ),
        ("pow", -1.5, 7.0, 0xc031160000000000, Some(0xc188b000)),
        ("pow", 10.0, -22.0, 0x3b5e392010175ee6, Some(0x1af1c901)),
        ("sin", 1e22, 0.0, 0xbfeb453ab76bf397, Some(0xbf3becc4)),
        (
            "cos",
            0.7853981633974483,
            0.0,
            0x3fe6a09e667f3bcd,
            Some(0x3f3504f3),
        ),
        (
            "tan",
            1.5707963267948966,
            0.0,
            0x434d02967c31cdb5,
            Some(0xcbae8a4a),
        ),
        ("asin", -0.5, 0.0, 0xbfe0c152382d7366, Some(0xbf060a92)),
        ("acos", 1.0, 0.0, 0x0000000000000000, Some(0x00000000)),
        ("atan", 1e-300, 0.0, 0x01a56e1fc2f8f359, None),
        ("atan2", -3.0, -4.0, 0xc003fc176b7a8560, Some(0xc01fe0bb)),
        ("atan2", 2.0, 0.0, 0x3ff921fb54442d18, Some(0x3fc90fdb)),
        ("sinh", 1e-9, 0.0, 0x3e112e0be826d695, Some(0x3089705f)),
        ("cosh", 20.0, 0.0, 0x41aceb088b68e804, Some(0x4d675844)),
        ("tanh", -0.3, 0.0, 0xbfd2a4dda7d914fa, Some(0xbe9526ee)),
        ("asinh", 1e10, 0.0, 0x4037b810429a7c2a, Some(0x41bdc082)),
        (
            "acosh",
            1.0000000001,
            0.0,
            0x3eeda880667f3b17,
            Some(0x00000000),
        ),
        ("atanh", 0.999, 0.0, 0x400e66cfde9c7c2d, Some(0x4073369a)),
        ("exp", -700.0, 0.0, 0x00d14f2b0fb9307f, None),
        ("exp2", 0.1, 0.0, 0x3ff125fbee250664, Some(0x3f892fdf)),
        ("expm1", -1e-12, 0.0, 0xbd719799812de065, Some(0xab8cbccc)),
        ("log", 0.1, 0.0, 0xc0026bb1bbb55515, Some(0xc0135d8e)),
        ("log2", 3.0, 0.0, 0x3ff95c01a39fbd68, Some(0x3fcae00d)),
        ("log10", 2.0, 0.0, 0x3fd34413509f79ff, Some(0x3e9a209b)),
        ("log1p", 1e-17, 0.0, 0x3c670ef54646d497, Some(0x233877aa)),
        ("cbrt", -2.0, 0.0, 0xbff428a2f98d728b, Some(0xbfa14518)),
        ("erf", 0.1, 0.0, 0x3fbcca5ea24fb334, Some(0x3de652f5)),
        ("erfc", 5.5, 0.0, 0x3d009182b326b229, Some(0x28048c16)),
        ("tgamma", 0.5, 0.0, 0x3ffc5bf891b4ef6b, Some(0x3fe2dfc5)),
        ("tgamma", -1.5, 0.0, 0x4002e7fb0bcdf4f2, Some(0x40173fd8)),
    ] {
        let value = wide::constant(base, x, y, false).map(f64::to_bits);
        assert_eq!(value, Some(double), "{base}({x}, {y})");
        let (x, y) = (f64::from(x as f32), f64::from(y as f32));
        let value = wide::constant(base, x, y, true).map(|v| (v as f32).to_bits());
        assert_eq!(value, float, "{base}f({x}, {y})");
    }
}

/// Outside of the domain, at a pole, and where the result is infinite, zero
/// for one that is not, or subnormal, a call does more than give a value. The
/// others here are a zero with a sign and a tie.
#[test]
fn some_values_are_left_to_the_library() {
    for (base, x, y) in [
        ("log", -1.0, 0.0),
        ("log", 0.0, 0.0),
        ("log1p", -1.0, 0.0),
        ("acos", 1.5, 0.0),
        ("asin", -1.5, 0.0),
        ("acosh", 0.5, 0.0),
        ("atanh", 1.0, 0.0),
        ("pow", -8.0, 0.5),
        ("pow", 0.0, -1.0),
        ("pow", 10.0, 400.0),
        ("pow", 10.0, -400.0),
        ("pow", 2.0, -1074.0),
        ("exp", 1000.0, 0.0),
        ("exp", -1000.0, 0.0),
        ("cosh", 1000.0, 0.0),
        ("tgamma", 0.0, 0.0),
        ("tgamma", -2.0, 0.0),
        ("tgamma", 200.0, 0.0),
        ("sin", INF, 0.0),
        ("cos", NAN, 0.0),
        ("sin", -0.0, 0.0),
        ("atan2", 0.0, -1.0),
        ("pow", 3.0, 34.0),
        ("lgamma", 3.0, 0.0),
    ] {
        assert_eq!(wide::constant(base, x, y, false), None, "{base}({x}, {y})");
    }
}
