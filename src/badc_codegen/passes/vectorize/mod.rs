//! Loop and straight-line (SLP) auto-vectorization over the shared SIMD rows.

pub(crate) mod loop_vec;
pub(crate) mod rows;
pub(crate) mod slp;
pub(crate) mod target_ops;

use crate::badc_codegen::FixedRegs;
use crate::badc_codegen::ir::{FunctionSsa, Terminator};
use crate::badc_codegen::{Target, X86Features};

#[derive(Clone, Copy)]
pub(crate) struct Options {
    pub target: Target,
    pub x86_features: X86Features,
    pub wasm_simd128: bool,
    pub fixed_regs: FixedRegs,
    pub strict_align: bool,
    pub no_fp_regs: bool,
    pub loops: bool,
    pub slp: bool,
}

pub(crate) fn run(funcs: &mut [FunctionSsa], opts: Options, objects: &[(i64, i64)]) {
    if opts.no_fp_regs || (!opts.loops && !opts.slp) {
        return;
    }
    if !opts.target.is_aarch64()
        && !opts.target.is_x86_64()
        && !(opts.target.is_wasm() && opts.wasm_simd128)
    {
        return;
    }
    let counts = crate::badc_codegen::ssa::pool::map_mut(funcs, |func| {
        if !eligible(func) {
            return (0, 0);
        }
        let looped = if opts.loops {
            loop_vec::run_one(func, &opts, objects)
        } else {
            0
        };
        // The checks of a constant trip count are constant as well.
        if looped > 0 {
            super::simplify_branches::run_late(core::slice::from_mut(func));
        }
        let packed = if opts.slp {
            slp::run_one(func, &opts, objects)
        } else {
            0
        };
        (looped, packed)
    });
    for (func, (looped, packed)) in funcs.iter().zip(counts) {
        log_vec("loop", &func.name, looped);
        log_vec("slp", &func.name, packed);
    }
}

#[inline]
fn log_vec(_pass: &str, _name: &str, _count: usize) {
    #[cfg(feature = "codegen_test")]
    if _count > 0 && std::env::var("BADC_LOG_VEC").is_ok() {
        eprintln!("[vec:{_pass}] {_name}: {_count}");
    }
}

fn eligible(func: &FunctionSsa) -> bool {
    !func.general_regs_only
        && !func.fenv_access
        && !func.has_seh()
        && !func.has_returns_twice_call
        && !func
            .blocks
            .iter()
            .any(|b| matches!(b.terminator, Terminator::AsmGoto { .. }))
}
