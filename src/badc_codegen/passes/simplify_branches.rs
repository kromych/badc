//! Fixed point of constant-condition branch folding and unreachable-block
//! pruning.
//!
//! Folding a `Bz`/`Bnz` on a constant orphans its not-taken successor;
//! pruning that block drops the phi incomings naming it, which can
//! leave a merge phi one incoming. A constant then reaches the survivor
//! either directly (the constant resolver reads a merge of equal
//! constants) or through a value chain built on it -- an `Extend`, a
//! `BinopI` -- which `constfold` resolves once its `imm_of` sees
//! through the phi. This is the pattern a constant argument produces
//! after inlining an `if`/`else-if` chain, and any constant that flows
//! through one folded branch into a later one. The passes alternate
//! until the branch fold and the prune both reach a fixed point.
//!
//! At `-O` each round opens with [`super::merge_blocks`]: a one-input
//! phi gives way to its value and a block joins the predecessor that
//! only jumps to it, so the folds of the round read the values
//! themselves and the code that leaves the fixed point has neither.
//!
//! The `-O` pipeline runs the const-data-aware form: loads from const
//! initialized data fold inside the same fixed point, so an address that
//! becomes constant only after a branch fold collapses its phi (an
//! inlined table lookup behind a folded bounds check) still folds and
//! can decide the next branch. The same round folds a load of a location
//! this function stored a constant into, which is what a build-time
//! assertion written on a member the function just assigned reads.

use super::value_range::Range;
use crate::badc_codegen::ir::FunctionSsa;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::settled::Step;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

/// What the fixed point may do beyond folding constant-condition
/// branches and pruning what they orphan. All are off for the
/// post-walk cleanup: a deferred `__builtin_constant_p` must survive
/// there for the inliner's later argument substitution, and the others
/// are `-O` capabilities.
struct Opts<'a> {
    target: crate::badc_codegen::target::Target,
    const_data: Option<&'a super::const_global_fold::ConstData<'a>>,
    addr_facts: Option<&'a super::constfold::AddrFacts>,
    resolve_constant_p: bool,
    fold_selects: bool,
    implied_ranges: bool,
    /// Fold a load of a location this function stored a constant into
    /// ([`super::store_forward::fold_const_loads`]).
    const_stores: bool,
    /// Entry range per declared parameter, from the interprocedural
    /// join in [`super::ipa_const_param`]. Empty when none is known.
    param_ranges: &'a [Range],
    /// Forward one-input phis and merge straight-line blocks
    /// ([`super::merge_blocks`]).
    merge_blocks: bool,
    /// Fold a branch whose arms do no work and meet
    /// ([`super::constfold_branch::fold_converging_arms`]).
    converge_arms: bool,
}

const CLEANUP: Opts<'static> = Opts {
    target: crate::badc_codegen::target::Target::LinuxX64,
    const_data: None,
    addr_facts: None,
    resolve_constant_p: false,
    fold_selects: false,
    implied_ranges: false,
    const_stores: false,
    param_ranges: &[],
    merge_blocks: false,
    converge_arms: false,
};

/// The post-walk correctness cleanup, run at every optimization level.
pub fn run(funcs: &mut [FunctionSsa]) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        run_one(func, &CLEANUP);
    });
}

/// The cleanup with the comparisons a dominating branch answers folded
/// as well ([`super::value_range`]).
pub(crate) fn run_implied(func: &mut FunctionSsa) {
    run_one(
        func,
        &Opts {
            implied_ranges: true,
            ..CLEANUP
        },
    );
}

/// The cleanup that merges the blocks of a straight line as well.
pub(crate) fn run_in_line(func: &mut FunctionSsa) {
    run_one(
        func,
        &Opts {
            merge_blocks: true,
            ..CLEANUP
        },
    );
}

/// [`run_implied`] that merges the blocks of a straight line as well: all
/// that can be done for a body with nothing else in view.
pub(crate) fn run_merging(func: &mut FunctionSsa) {
    run_one(
        func,
        &Opts {
            implied_ranges: true,
            merge_blocks: true,
            ..CLEANUP
        },
    );
}

/// The `-O` form: const-object loads, select consumers, and null
/// comparisons of non-null symbol addresses fold inside the same fixed
/// point. When `resolve_constant_p` is set, surviving deferred
/// `__builtin_constant_p` / `__builtin_object_size` queries resolve to
/// their fallback on the way out, so no such node reaches an emitter.
pub(crate) fn run_with_const_data(
    funcs: &mut [FunctionSsa],
    program: &Program,
    param_ranges: &BTreeMap<usize, Vec<Range>>,
    resolve_constant_p: bool,
) {
    run_with_const_data_on(funcs, program, param_ranges, resolve_constant_p, |_| true);
}

/// [`run_with_const_data`] over the functions `pick` selects.
pub(crate) fn run_with_const_data_on(
    funcs: &mut [FunctionSsa],
    program: &Program,
    param_ranges: &BTreeMap<usize, Vec<Range>>,
    resolve_constant_p: bool,
    pick: impl Fn(&FunctionSsa) -> bool + Sync,
) {
    let cd = super::const_global_fold::ConstData::build(program);
    let facts = super::constfold::addr_facts(program);
    let target = program.target;
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        if !pick(func) {
            return;
        }
        let ranges = param_ranges
            .get(&func.ent_pc)
            .map_or(&[][..], |r| r.as_slice());
        run_one(
            func,
            &Opts {
                target,
                const_data: Some(&cd),
                addr_facts: Some(&facts),
                resolve_constant_p,
                fold_selects: true,
                implied_ranges: true,
                const_stores: true,
                param_ranges: ranges,
                merge_blocks: true,
                converge_arms: true,
            },
        );
    });
}

/// The fold of what the value numbering and the forwarding leave: an
/// operation reading one value twice or a constant, and a branch it
/// decides. Blocks are only pruned, never merged or threaded, so the
/// critical edges split before stay split.
pub(crate) fn run_late(funcs: &mut [FunctionSsa]) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        for _ in 0..=func.blocks.len() {
            super::constfold::run_one(func);
            if !super::constfold_branch::run_one(func) {
                break;
            }
            super::prune_unreachable::run_one(func);
        }
    });
}

/// Thread phi-decided branches and prune what they orphan until neither
/// changes the function. A thread whose line dies hands the function to the
/// prune and returns, so this runs once per thread; the analyses of the
/// enclosing round run once over the result rather than once per thread.
fn thread_and_prune(func: &mut FunctionSsa) -> (bool, bool) {
    let (mut threaded, mut pruned) = (false, false);
    for _ in 0..=func.blocks.len() {
        let t = super::thread_phi_branches::run_one(func);
        pruned |= super::prune_unreachable::run_one(func);
        threaded |= t;
        if !t {
            break;
        }
    }
    (threaded, pruned)
}

/// A step of the rounds that reads only the body and its marks, skipped on
/// a state it already left unchanged.
fn settled<R: Default + PartialEq + core::fmt::Debug>(
    func: &mut FunctionSsa,
    step: Step<'_>,
    run: impl Fn(&mut FunctionSsa) -> R,
) -> R {
    crate::badc_codegen::ssa::settled::unless_settled(func, step, run)
}

fn run_one(func: &mut FunctionSsa, opts: &Opts<'_>) {
    // Each productive round folds at least one conditional terminator,
    // prunes at least one block, or rewrites at least one instruction to
    // an `Imm` (a const-object load, a select consumer); each count
    // decreases monotonically, so the block and instruction counts bound
    // the iteration. The value fold runs first each round to collapse
    // the chains a freshly degenerate phi exposes into the immediates
    // the branch fold reads.
    let mut bound = func.blocks.len() + func.insts.len() + 1;
    let mut resolved = !opts.resolve_constant_p;
    loop {
        // First: the folds below then read through what the last round's
        // prune and thread left. It enables folds and is not a reason
        // for another round by itself.
        if opts.merge_blocks {
            settled(func, Step::MergeBlocks, super::merge_blocks::run_one);
        }
        settled(func, Step::Constfold, super::constfold::run_one);
        let selected =
            opts.fold_selects && settled(func, Step::FoldSelects, super::constfold::fold_selects);
        let nulled = opts.addr_facts.is_some_and(|facts| {
            settled(func, Step::FoldAddrCompares, |f| {
                super::constfold::fold_addr_compares(f, facts)
            })
        });
        let loaded = opts.const_data.is_some_and(|cd| {
            settled(func, Step::FoldLoads, |f| {
                super::const_global_fold::fold_loads(f, cd)
            })
        });
        let forwarded = opts.const_data.is_some_and(|cd| {
            settled(func, Step::FoldTemplateLoads, |f| {
                super::const_global_fold::fold_template_loads(f, cd)
            })
        });
        let sized = opts.const_data.is_some_and(|cd| {
            settled(func, Step::FoldDataQueries, |f| {
                super::const_global_fold::fold_data_queries(f, cd)
            })
        });
        let ranged = opts.implied_ranges && super::value_range::run_one(func, opts.param_ranges);
        let stored = opts.const_stores
            && settled(
                func,
                Step::FoldConstLoads,
                super::store_forward::fold_const_loads,
            );
        let folded = settled(
            func,
            Step::ConstfoldBranch,
            super::constfold_branch::run_one,
        ) | (opts.converge_arms
            && settled(
                func,
                Step::FoldConvergingArms,
                super::constfold_branch::fold_converging_arms,
            ));
        let (threaded, pruned) = settled(func, Step::ThreadAndPrune, thread_and_prune);
        bound -= 1;
        if (!folded
            && !threaded
            && !pruned
            && !loaded
            && !forwarded
            && !sized
            && !selected
            && !nulled
            && !ranged
            && !stored)
            || bound == 0
        {
            // The fixed point is the last chance to discover a constant,
            // so survivors resolve here; a resolution that changes the
            // function re-enters the loop to fold what it exposed.
            if !resolved {
                resolved = true;
                if super::constfold::resolve_constant_p(func, opts.target) {
                    bound = func.blocks.len() + func.insts.len() + 1;
                    continue;
                }
            }
            break;
        }
    }
}
