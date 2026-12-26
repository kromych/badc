//! The operations that Zig's code computes with its compiler-rt routines,
//! bundled in `compiler_rt.zig`: every one of them for `f128`, and for
//! `f80` but on x86-64, where the x87 instructions compute arithmetic,
//! square roots, and conversions from `f32` and `f64`. For `f32` and `f64`
//! the remainder, plus rounding to an integer on baseline x86-64 and
//! fused multiply-add on both baseline x86-64 and WebAssembly.

use alloc::format;
use alloc::string::String;

use crate::badc_codegen::target::Target;

/// An operation compiler-rt has a routine for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtOp {
    Add,
    Sub,
    Mul,
    Div,
    Fmod,
    Sqrt,
    Floor,
    Ceil,
    Trunc,
    Round,
    Fma,
}

impl RtOp {
    fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Div => "div",
            Self::Fmod => "fmod",
            Self::Sqrt => "sqrt",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
            Self::Trunc => "trunc",
            Self::Round => "round",
            Self::Fma => "fma",
        }
    }
}

/// The routine computing `op` over floats of `bits` (`add_f128`), when
/// Zig's code calls one.
pub fn routine(op: RtOp, bits: u16, target: Target) -> Option<String> {
    let arithmetic = matches!(
        op,
        RtOp::Add | RtOp::Sub | RtOp::Mul | RtOp::Div | RtOp::Sqrt
    );
    let called = match bits {
        80 => !(target.is_x86_64() && arithmetic),
        128 => true,
        32 | 64 => {
            op == RtOp::Fmod
                || (target.is_x86_64() && !arithmetic)
                || (target.is_wasm() && op == RtOp::Fma)
        }
        _ => false,
    };
    called.then(|| format!("{}_f{bits}", op.name()))
}

/// The routine converting a float of `from` bits to `to` bits
/// (`f128_floatCast_f64`), when Zig's code calls one that keeps a NaN
/// signaling. On x86-64 this includes widening `f16` to `f32` or `f64`
/// through `__extendhfsf2` or `__extendhfdf2`. On AArch64 FCVT quiets a
/// signaling NaN. Narrowings quiet a NaN on both targets.
pub fn conversion(from: u16, to: u16, target: Target) -> Option<String> {
    let keeps = match (from, to) {
        (16, 32 | 64) => target.is_x86_64(),
        (80, 128) | (128, 80) => true,
        (_, 128) => from < 128,
        (_, 80) => from < 80 && (from == 16 || !target.is_x86_64()),
        _ => false,
    };
    keeps.then(|| format!("f{to}_floatCast_f{from}"))
}
