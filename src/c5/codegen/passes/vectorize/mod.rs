//! Auto-vectorization over the shared SIMD operation vocabulary:
//!
//! * [`loop_vec`]: counted-loop vectorization across iterations (#2037),
//!   with `Alias`-based disambiguation, preheader pointer-range overlap
//!   checks, and scalar remainder epilogues.
//! * [`slp`]: bottom-up straight-line (SLP) pairing of isomorphic scalar trees
//!   rooted at adjacent stores within a basic block (`nbody` struct lanes,
//!   unrolled pairs/quads).
//! * [`target_ops`]: target-neutral lowering queries and costs over
//!   [`crate::c5::simd::find`] and [`crate::c5::ir::Inst::VecBinop`].

pub(crate) mod loop_vec;
pub(crate) mod slp;
pub(crate) mod target_ops;

use crate::c5::ir::{FunctionSsa, Terminator};
use crate::c5::{Target, X86Features};

#[derive(Clone, Copy)]
pub(crate) struct Options {
    pub target: Target,
    pub x86_features: X86Features,
    pub strict_align: bool,
    pub no_fp_regs: bool,
    pub loops: bool,
    pub slp: bool,
}

pub(crate) fn run(funcs: &mut [FunctionSsa], opts: Options, objects: &[(i64, i64)]) {
    if opts.no_fp_regs || (!opts.loops && !opts.slp) {
        return;
    }
    if !opts.target.is_aarch64() && !opts.target.is_x86_64() {
        return;
    }
    for func in funcs.iter_mut() {
        if !eligible(func) {
            continue;
        }
        if opts.loops {
            let n = loop_vec::run_one(func, &opts, objects);
            #[cfg(feature = "codegen_test")]
            if n > 0 && std::env::var("BADC_LOG_VEC").is_ok() {
                eprintln!("[vec:loop] {}: {} loop(s) vectorized", func.name, n);
            }
            let _ = n;
        }
        if opts.slp {
            let n = slp::run_one(func, &opts, objects);
            #[cfg(feature = "codegen_test")]
            if n > 0 && std::env::var("BADC_LOG_VEC").is_ok() {
                eprintln!("[vec:slp] {}: {} store group(s) vectorized", func.name, n);
            }
            let _ = n;
        }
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
