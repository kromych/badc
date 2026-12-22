//! The SSA pass lists of a lowering and the driver that runs them.
//!
//! Each level is a list of [`Pass`] entries: a name, which times the pass
//! and names it in the SSA checks, the condition on the options and the
//! bodies under which it runs, and its body. `-O0` runs [`O0`]; `-O` runs
//! [`O`], the target's own list, then [`O_LAST`]. In debug builds and under
//! `--verify-ssa`, the SSA checks after each pass hold every pass to what
//! the next reads, the 32-bit marks included (`narrow::check_marks`).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::cell::OnceCell;

use super::emit_common::{ExternFnTarget, time_pass_arch};
use super::shadow::{LiveSets, ParamRanges, ReachGraph};
use crate::c5::codegen::passes::{self, inline};
use crate::c5::codegen::{LowerMode, NativeOptions, Target};
use crate::c5::diag::Sink;
use crate::c5::ir::{CallOperands, FunctionSsa};
use crate::c5::program::Program;

type Funcs = Vec<FunctionSsa>;

/// One step of a pass list.
pub(crate) struct Pass {
    /// The timing label, and the step the SSA checks after it name.
    pub name: &'static str,
    /// Whether the step runs, from the options and the bodies.
    pub when: fn(&Cx<'_>, &[FunctionSsa]) -> bool,
    pub run: fn(&mut Cx<'_>, &mut Funcs),
}

/// What the passes of one lowering share: the unit, its options, and the
/// records the passes leave for the emit.
pub(crate) struct Cx<'a> {
    pub program: &'a Program,
    pub target: Target,
    pub native: &'a NativeOptions,
    pub mode: LowerMode,
    /// The bodies are the walk's, not the post-inline ones a compaction
    /// retry supplies, which the passes before the data liveness made.
    pub walked: bool,
    pub sink: &'a mut Sink,
    graph: OnceCell<ReachGraph<'a>>,
    /// The walk's own output: the reachable set the post-inline DCE
    /// starts from, as the passes before it rewrite the call graph.
    pub reachable_owners: &'a BTreeSet<usize>,
    /// The file-scope objects' spans, which the alias queries compare data
    /// offsets within.
    pub objects: &'a [(i64, i64)],
    /// Frame slots taken out of the frame, by entry PC: the debug-info
    /// emitter drops their frame location.
    pub promoted_local_slots: BTreeMap<usize, Vec<i64>>,
    /// Where slot coalescing moved a slot.
    pub coalesced_slot_remap: super::slot_coalesce::CoalesceDwarf,
    /// Interprocedural parameter ranges, by entry PC.
    pub param_ranges: ParamRanges,
    /// The sizes before inlining, which every inline run counts growth from.
    pub inline_baseline: BTreeMap<usize, usize>,
    /// Emitted sizes after the first inline round, so the late round runs
    /// whenever subsequent folds shrank a caller or callee.
    pub post_inline_sizes: BTreeMap<usize, usize>,
    /// The data liveness a probe stops at.
    pub liveness: Option<LiveSets>,
    /// True when the early devirtualization sweep rewrote at least one indirect call.
    pub devirtualized: bool,
    syms: OnceCell<(BTreeMap<u32, usize>, BTreeMap<usize, ExternFnTarget>)>,
}

impl<'a> Cx<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        program: &'a Program,
        target: Target,
        native: &'a NativeOptions,
        mode: LowerMode,
        walked: bool,
        sink: &'a mut Sink,
        graph: OnceCell<ReachGraph<'a>>,
        reachable_owners: &'a BTreeSet<usize>,
        objects: &'a [(i64, i64)],
    ) -> Self {
        Self {
            program,
            target,
            native,
            mode,
            walked,
            sink,
            graph,
            reachable_owners,
            objects,
            promoted_local_slots: BTreeMap::new(),
            coalesced_slot_remap: Default::default(),
            param_ranges: ParamRanges::new(),
            inline_baseline: BTreeMap::new(),
            post_inline_sizes: BTreeMap::new(),
            liveness: None,
            devirtualized: false,
            syms: OnceCell::new(),
        }
    }

    pub(crate) fn graph(&self) -> &ReachGraph<'a> {
        self.graph
            .get_or_init(|| ReachGraph::new(self.program, self.target))
    }

    fn probe(&self) -> bool {
        self.mode == LowerMode::DataLivenessProbe
    }

    /// The unit's defined functions by symbol and its extern call targets,
    /// which the inliner and the devirtualization resolve calls against.
    fn syms(&self) -> &(BTreeMap<u32, usize>, BTreeMap<usize, ExternFnTarget>) {
        self.syms.get_or_init(|| {
            (
                super::emit_common::defined_fn_syms(self.program),
                super::emit_common::extern_fn_targets(self.program),
            )
        })
    }

    fn free_slots(&mut self, ent_pc: usize, slots: Vec<i64>) {
        if !slots.is_empty() && (self.native.debug_info || self.native.dump_ssa) {
            self.promoted_local_slots
                .entry(ent_pc)
                .or_default()
                .extend(slots);
        }
    }

    fn limits(&self, marked_past_budget: bool) -> inline::Limits {
        inline::Limits {
            cap: self.native.inline_cap,
            stack: if self.native.conserve_stack {
                inline::StackGrowth::CONSERVE
            } else {
                inline::StackGrowth::DEFAULT
            },
            repacked: true,
            marked_past_budget,
        }
    }

    fn inline(&mut self, funcs: &mut Funcs, marked_past_budget: bool) {
        let escaping =
            passes::ipa_const_param::escaping_functions(funcs, self.program, self.target);
        let limits = self.limits(marked_past_budget);
        self.syms();
        let (code_syms, extern_fns) = self.syms.get().expect("set above");
        inline::run(
            funcs,
            limits,
            self.target.abi(),
            code_syms,
            extern_fns,
            &escaping,
            &mut self.inline_baseline,
            &mut *self.sink,
        );
    }

    fn vec_opts(&self) -> passes::vectorize::Options {
        let (native, program) = (self.native, self.program);
        let x86_features = if native.x86_features != crate::c5::X86Features::NONE {
            native.x86_features
        } else {
            program.x86_features
        };
        passes::vectorize::Options {
            target: self.target,
            x86_features,
            fixed_regs: native.fixed_regs,
            strict_align: native.strict_align,
            no_fp_regs: native.no_fp_regs || program.no_fp_regs,
            loops: native.vectorize_loops,
            slp: native.vectorize_slp,
        }
    }
}

/// How one lowering runs its passes: each under its timing label, and
/// with `verify` set, followed by the SSA checks naming it.
#[derive(Clone, Copy)]
pub(crate) struct Pipeline {
    pub arch: &'static str,
    pub verify: bool,
}

impl Pipeline {
    pub(crate) fn run<R>(
        self,
        label: &str,
        funcs: &mut Funcs,
        pass: impl FnOnce(&mut Funcs) -> R,
    ) -> R {
        let r = time_pass_arch(label, self.arch, || pass(funcs));
        self.check(funcs, label);
        dump_after_pass(funcs, label);
        r
    }

    /// With `verify` set, the SSA checks of what the step named `label` left.
    pub(crate) fn check(self, funcs: &[FunctionSsa], label: &str) {
        if self.verify {
            super::verify::after_pass(funcs, label);
        }
    }

    /// Run the lists in order, each pass whose condition holds; a probe
    /// stops at the data liveness.
    pub(crate) fn run_lists(self, lists: &[&[Pass]], cx: &mut Cx<'_>, funcs: &mut Funcs) {
        #[cfg(feature = "std")]
        let log_rss = funcs.len() >= LARGE_UNIT_CACHE_CLEAR_THRESHOLD
            && std::env::var_os("BADC_RUST_STATS").is_some();
        for pass in lists.iter().flat_map(|l| l.iter()) {
            if (pass.when)(cx, funcs) {
                self.run(pass.name, funcs, |funcs| (pass.run)(cx, funcs));
                clear_large_unit_caches(funcs);
                if funcs.len() >= LARGE_UNIT_CACHE_CLEAR_THRESHOLD {
                    super::shadow::maybe_trim_heap();
                }
                #[cfg(feature = "std")]
                if log_rss {
                    eprintln!(
                        "opt-pass: {} fns={} rss={}MiB",
                        pass.name,
                        funcs.len(),
                        pipeline_rss_mib()
                    );
                }
            }
            if cx.liveness.is_some() {
                return;
            }
        }
    }
}

/// Under the `codegen_test` feature, print the SSA of every function after
/// each pass whose label contains `BADC_DUMP_AFTER` (`all` matches every
/// pass), optionally only the functions named in `BADC_DUMP_FN`.
#[cfg(feature = "codegen_test")]
fn dump_after_pass(funcs: &[FunctionSsa], label: &str) {
    let Ok(want) = std::env::var("BADC_DUMP_AFTER") else {
        return;
    };
    if want != "all" && !label.contains(want.as_str()) {
        return;
    }
    let only = std::env::var("BADC_DUMP_FN").ok();
    for f in funcs {
        if only
            .as_deref()
            .is_none_or(|n| n.split(',').any(|n| n == f.name))
        {
            eprintln!(
                "; after {label}: {}\n{}",
                f.name,
                super::dump::dump_ssa(f, None)
            );
        }
    }
}

#[cfg(not(feature = "codegen_test"))]
fn dump_after_pass(_funcs: &[FunctionSsa], _label: &str) {}

fn walked(cx: &Cx<'_>, _: &[FunctionSsa]) -> bool {
    cx.walked
}

fn always(_: &Cx<'_>, _: &[FunctionSsa]) -> bool {
    true
}

fn unrolls(cx: &Cx<'_>, _: &[FunctionSsa]) -> bool {
    cx.native.unroll_loops
}

/// mem2reg over `f`, after the vector and asm-output slot rewrites it
/// promotes; returns the promoted frame slots.
fn promote_one(f: &mut FunctionSsa) -> Vec<i64> {
    super::vector_slots::run(f);
    super::asm_outputs::run(f);
    super::mem2reg::run(f)
}

/// The data liveness after the -O passes. Inlining a static callee into
/// its last caller, and the branch fold dropping calls in unreachable
/// arms, can leave a static function with no remaining references.
/// Dropping it now keeps its body -- and any undefined symbol it alone
/// referenced (e.g. an unreachable build-time-assert canary the fold
/// removed from the caller) -- out of the object. It also reports the data
/// the pipeline orphaned; the passes after it run on prebuilt bodies too,
/// so a compaction retry re-runs them and re-checks the report is empty.
/// A probe always reports: its caller compacts the program from this set
/// alone, so it needs the all-live one too.
const DROP_UNREACHABLE_STATICS: Pass = Pass {
    name: "ssa::shadow::drop_unreachable_statics",
    when: always,
    run: |cx, funcs| {
        let probe = cx.probe();
        let sets =
            super::shadow::drop_unreachable_statics(funcs, cx.graph(), cx.reachable_owners, probe);
        if probe {
            cx.liveness = sets;
        } else {
            debug_assert!(
                sets.is_none() || cx.walked,
                "data liveness did not converge after compaction"
            );
        }
    },
};

/// -O0.
pub(crate) static O0: &[Pass] = &[
    // An `always_inline` function inlines at every optimization level; at
    // -O0 the inliner takes those calls alone.
    Pass {
        name: "passes::inline::run mandatory",
        when: |cx, funcs| cx.walked && funcs.iter().any(|f| f.is_always_inline),
        run: |cx, funcs| {
            cx.syms();
            let (code_syms, extern_fns) = cx.syms.get().expect("set above");
            inline::run(
                funcs,
                inline::Limits {
                    cap: 0,
                    stack: inline::StackGrowth::DEFAULT,
                    repacked: false,
                    marked_past_budget: true,
                },
                cx.target.abi(),
                code_syms,
                extern_fns,
                &BTreeSet::new(),
                &mut BTreeMap::new(),
                &mut *cx.sink,
            );
        },
    },
    // Reuse non-overlapping synthetic stack slots. At -O, mem2reg promotes
    // these address-free slots to SSA values; this is the default-level
    // analog, shrinking frames built from many control-flow merges whose
    // phi-substitute slots never overlap. The pass runs regardless of debug
    // info so the emitted code is identical with and without -g. A probe
    // skips it: the stop discards the records it feeds the emitters, and
    // the retry runs it on the reported bodies.
    Pass {
        name: "ssa::slot_coalesce::run",
        when: |cx, _| !cx.probe(),
        run: |cx, funcs| {
            let moves = super::slot_coalesce::run_for(
                funcs,
                false,
                cx.native.stack_protect,
                cx.native.debug_info,
            );
            cx.coalesced_slot_remap.extend(moves);
        },
    },
    // The compares a 32-bit form decides, by their operands' shapes.
    Pass {
        name: "passes::narrow::mark_compares",
        when: |cx, _| !cx.probe(),
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |func| {
                    passes::narrow::mark_compares(func, false);
                },
            );
        },
    },
    Pass {
        when: |cx, _| cx.probe(),
        ..DROP_UNREACHABLE_STATICS
    },
];

/// -O up to the target's own passes. The passes before the data liveness
/// run on the walk's bodies; a compaction retry supplies their output.
pub(crate) static O: &[Pass] = &[
    // Every computed goto of a function through one dispatch block.
    Pass {
        name: "passes::factor_gotos::run",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::factor_gotos::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // A parameter the caller already copied for the callee is used in
    // place of its entry copy; its slots lose their frame location.
    Pass {
        name: "passes::owned_params::run",
        when: walked,
        run: |cx, funcs| {
            let results = map_fn(
                funcs,
                |f| f.insts.len(),
                |f| (f.ent_pc, passes::owned_params::run(f)),
            );
            for (ent_pc, freed) in results {
                cx.free_slots(ent_pc, freed);
            }
        },
    },
    // Vector slots become `V128` slot accesses, and inline-asm register
    // outputs into slots the statements' own values, for mem2reg to
    // promote.
    // A function with a `__try` region keeps its locals in their slots,
    // where the handler, entered with no edge from the region, reads
    // the last value the region stored.
    Pass {
        name: "passes::simd_values::run",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::simd_values::run(core::slice::from_mut(f));
                },
            );
        },
    },
    Pass {
        name: "ssa::vector_slots::run",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    if !f.has_seh() {
                        super::vector_slots::run(f);
                        super::asm_outputs::run(f);
                    }
                },
            );
        },
    },
    Pass {
        name: "ssa::sve_objects::run",
        when: walked,
        run: |cx, funcs| {
            let results = map_fn(
                funcs,
                |f| f.insts.len(),
                |f| (f.ent_pc, super::sve_objects::run(f)),
            );
            for (ent_pc, promoted) in results {
                cx.free_slots(ent_pc, promoted);
            }
            clear_large_unit_caches(funcs);
        },
    },
    // Promote address-free local slots to SSA values before register
    // allocation, dropping their frame load / store traffic.
    Pass {
        name: "ssa::mem2reg::run",
        when: walked,
        run: |cx, funcs| {
            let results = map_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    if f.has_seh() {
                        (f.ent_pc, Vec::new())
                    } else {
                        (f.ent_pc, super::mem2reg::run(f))
                    }
                },
            );
            for (ent_pc, promoted) in results {
                cx.free_slots(ent_pc, promoted);
            }
            clear_large_unit_caches(funcs);
        },
    },
    // Simplify each body before the inliner reads it. A helper whose
    // guard is constant -- a configuration predicate compiled to 0 --
    // is a multi-block body with live parameter-cell reads until the
    // dead arm is pruned, a shape the candidate filter rejects; folded
    // first, it inlines and lets the caller's own guard fold in turn.
    // `resolve_constant_p` stays false: a deferred
    // `__builtin_constant_p` must survive for the inliner's argument
    // substitution.
    Pass {
        name: "passes::simplify_branches::pre_inline",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::simplify_branches::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // Unroll constant-trip loops after mem2reg (the loop-carried
    // values are phis by then) and before the inliner, so a helper
    // whose body was a short loop becomes a single-block inline
    // candidate and the cloned call sites join the inliner's
    // worklist. The post-inline constant folder then collapses the
    // per-copy `Extend(Imm)` / `BinopI(Imm, k)` index chains.
    Pass {
        name: "passes::unroll::run",
        when: |cx, _| cx.walked && cx.native.unroll_loops,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::unroll::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // Merge byte-at-a-time memory idioms after the unroll, which
    // straight-lines the per-byte loops they are often written as,
    // and before the inliner: a helper that collapses to one wide
    // access becomes a single-block candidate the inliner takes,
    // and its call sites see the merged body.
    Pass {
        name: "passes::byteload::run",
        when: walked,
        run: |cx, funcs| {
            let le = cx.target.is_little_endian();
            let sa = cx.native.strict_align;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::byteload::run(core::slice::from_mut(f), le, sa);
                },
            );
        },
    },
    // Seed a parameter every call site of an internal function
    // agrees a constant for, and record the range each parameter's
    // argument stays inside for the range analysis below. After
    // unrolling and before inlining: a callee the inliner absorbs
    // gets the same constant by argument substitution, so this is
    // what reaches the bodies that stay out of line.
    Pass {
        name: "passes::ipa_const_param::run",
        when: walked,
        run: |cx, funcs| {
            let escaping =
                passes::ipa_const_param::escaping_functions(funcs, cx.program, cx.target);
            cx.param_ranges = passes::ipa_const_param::run(funcs, &escaping);
        },
    },
    // Inline after mem2reg so the candidate filter sees the
    // promoted form: dead cell loads / stores are gone and the
    // callee's body reads its parameters via `ParamRef`. The symbol
    // map feeds the pass's indirect-call devirtualization.
    Pass {
        name: "passes::inline::run",
        when: walked,
        run: |cx, funcs| {
            cx.inline(funcs, true);
            // In large translation units, drop internal callees left
            // unreachable by the first inline run before the heavier mid-end
            // passes (`sroa`, `simplify_branches`, `ipsccp`) execute.
            if funcs.len() >= 256 {
                super::shadow::drop_unreachable_funcs(funcs, cx.graph(), cx.reachable_owners);
                let live_pcs: BTreeSet<usize> = funcs.iter().map(|f| f.ent_pc).collect();
                cx.inline_baseline.retain(|pc, _| live_pcs.contains(pc));
                cx.param_ranges.retain(|pc, _| live_pcs.contains(pc));
            }
            if cx.native.inline_cap > 0 {
                cx.post_inline_sizes = map_fn(
                    funcs,
                    |f| f.insts.len(),
                    |f| (f.ent_pc, inline::emitted_inst_count(f)),
                )
                .into_iter()
                .collect();
            }
        },
    },
    // Turn self-tail-recursion into a loop back edge on the
    // post-inline bodies, before the phi-sensitive passes below.
    Pass {
        name: "passes::tailrec::run",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::tailrec::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // A small self-recursive body, its tail calls now loops, goes into
    // its own recursive calls a few levels deep.
    Pass {
        name: "passes::inline::inline_self",
        when: walked,
        run: |cx, funcs| {
            let callee_gprs = super::reg_alloc::RegBanks::for_target(cx.target)
                .callee_gprs
                .len();
            inline::inline_self(funcs, cx.limits(true), cx.target.abi(), callee_gprs);
        },
    },
    // A function no path of which returns ends the blocks of the calls
    // to it, once the inliner has taken the small callees whole.
    Pass {
        name: "passes::noreturn::run",
        when: walked,
        run: |cx, funcs| passes::noreturn::run(funcs, cx.program, true),
    },
    // A call whose callee has no effect and whose result nothing reads is
    // not evaluated, once the inliner has taken the callees it absorbs.
    Pass {
        name: "passes::effect_free_calls::run",
        when: walked,
        run: |cx, funcs| passes::effect_free_calls::run(funcs, cx.program),
    },
    // Forward an inlined one-word struct return out of its frame slot:
    // a single full-width store + slot reads collapse to the stored
    // register value. Runs after the inliner produces the slot and
    // before store-forwarding cleans up any second-hop reload.
    Pass {
        name: "passes::struct_return_reg::run",
        when: walked,
        run: |cx, funcs| {
            let sa = cx.native.strict_align;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::struct_return_reg::run(core::slice::from_mut(f), sa);
                },
            );
        },
    },
    // Constant folding over the post-inline tape: `Extend(Imm)` /
    // `Binop(Imm, Imm)` chains left by parameter substitution fold
    // to plain `Imm`, and immediate-operand binops take `BinopI`
    // form, so the rotate matcher and the branch folder see
    // constants.
    Pass {
        name: "passes::constfold::run",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::constfold::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // Re-run mem2reg on callers the inliner spliced into. A relocated
    // callee local can land on an address-free, single-width slot that
    // pre-inline mem2reg never saw (it did not exist then), so its store
    // and load stay in the frame -- and a constant stored there is not
    // folded into the `"i"`-constrained inline-asm operand that reads it.
    // Confined to inlined callers by the did_inline gate.
    Pass {
        name: "ssa::mem2reg::run post-inline",
        when: walked,
        run: |cx, funcs| {
            let results = map_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    if f.did_inline {
                        (f.ent_pc, promote_one(f))
                    } else {
                        (f.ent_pc, Vec::new())
                    }
                },
            );
            for (ent_pc, promoted) in results {
                cx.free_slots(ent_pc, promoted);
            }
            clear_large_unit_caches(funcs);
        },
    },
    // The register transfers of an aggregate parameter or return join
    // the tape, so the object below is one sroa can split.
    Pass {
        name: "passes::agg_parts::run",
        when: walked,
        run: |cx, funcs| {
            let target = cx.target;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::agg_parts::run(core::slice::from_mut(f), target);
                },
            );
        },
    },
    // A vector parameter or result the parts carry leaves its object
    // an ordinary vector local: promote it as the first run would have.
    Pass {
        name: "ssa::mem2reg::run vector parts",
        when: walked,
        run: |cx, funcs| {
            let results = map_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    if !f.has_seh() && carries_vector_parts(f) {
                        (f.ent_pc, promote_one(f))
                    } else {
                        (f.ent_pc, Vec::new())
                    }
                },
            );
            for (ent_pc, promoted) in results {
                cx.free_slots(ent_pc, promoted);
            }
            clear_large_unit_caches(funcs);
        },
    },
    // One value inserted into every lane is a broadcast, formed while a
    // wide vector's inserts still name it whole.
    Pass {
        name: "ssa::vector_slots::form_splats",
        when: walked,
        run: |cx, funcs| {
            let max = if cx.target.is_x86_64() { 32 } else { 16 };
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    super::vector_slots::form_splats(f, max);
                    super::vector_slots::form_parts(f);
                },
            );
        },
    },
    // Lane accesses of ymm / zmm values become part accesses once the
    // inliner has measured the bodies, which the split lengthens.
    Pass {
        name: "ssa::vector_slots::split_wide_lanes",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                super::vector_slots::split_wide_lanes,
            );
        },
    },
    // Split address-taken local aggregates into per-field slots and
    // re-run mem2reg to promote them to SSA values, in every function
    // holding a candidate object.
    Pass {
        name: "passes::sroa::run",
        when: walked,
        run: |cx, funcs| {
            let budget = passes::sroa::Budget {
                usable: super::reg_alloc::usable_gpr_count(cx.target, cx.native.fixed_regs),
                caller: super::reg_alloc::caller_gpr_count(cx.target, cx.native.fixed_regs),
            };
            // What each function does with its pointer parameters, so a
            // call taking an object's address gives up only the fields
            // it can reach. Derived once over the whole unit, and only
            // where some function holds a candidate.
            let footprints = if funcs.iter().any(|f| !f.multi_cell_slots.is_empty()) {
                let fp = passes::sroa::param_footprints(funcs);
                if funcs.len() >= LARGE_UNIT_CACHE_CLEAR_THRESHOLD {
                    super::shadow::maybe_trim_heap();
                }
                fp
            } else {
                Default::default()
            };
            if cx.native.debug_info || cx.native.dump_ssa {
                let results = map_fn(
                    funcs,
                    |f| f.insts.len(),
                    |f| {
                        if f.has_seh() {
                            (f.ent_pc, Vec::new())
                        } else {
                            (f.ent_pc, passes::sroa::run(f, budget, &footprints))
                        }
                    },
                );
                for (ent_pc, promoted) in results {
                    cx.free_slots(ent_pc, promoted);
                }
            } else {
                for_each_fn(
                    funcs,
                    |f| f.insts.len(),
                    |f| {
                        if !f.has_seh() {
                            let _ = passes::sroa::run(f, budget, &footprints);
                        }
                    },
                );
            }
            clear_large_unit_caches(funcs);
        },
    },
    // An aggregate built in a frame temporary and copied once is
    // built in the destination instead. Runs after sroa, whose
    // register budget leaves the wider objects in memory, and
    // before the frame is packed, so the temporary's cells go.
    Pass {
        name: "passes::copy_elide::run",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::copy_elide::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // Fold constants promoted by post-inline mem2reg and sroa before the
    // idiom matchers and const-global fold read them; skipped on functions
    // unchanged since the earlier constfold.
    Pass {
        name: "passes::constfold::post_sroa",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    super::settled::unless_settled(f, "constfold", &[], passes::constfold::run_one);
                },
            );
        },
    },
    // Rotate idiom recognition: collapses `(x >> c) | (x << (W -
    // c))` chains to `BinopI(Ror, x, c)`. Runs after the inliner
    // so post-inline parameter substitutions expose the constant
    // rotate counts.
    Pass {
        name: "passes::rotate::run",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::rotate::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // A byte reversal spelled with shifts and masks, the rotates it
    // holds already folded.
    Pass {
        name: "passes::bswap::run",
        when: walked,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::bswap::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // Fused multiply-add contraction (C99 6.5p8). Runs after the
    // inliner: an inlined body keeps the products its expressions
    // contract, and under `-ffp-contract=fast` a product reaching an
    // add through a parameter contracts too.
    Pass {
        name: "passes::fma::run",
        when: walked,
        run: |cx, funcs| {
            let fast = cx.program.fp_contract_fast;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::fma::run(core::slice::from_mut(f), fast);
                },
            );
        },
    },
    // Prove a null comparison of a const array's relocated pointer
    // member false. Runs after constfold has folded the constant
    // member offset (`ARRAY_SIZE(a) - 1` -> a fixed index), so the
    // branch fold below deletes the unreachable arm (e.g. an inlined
    // build-time-unreachable guard).
    Pass {
        name: "passes::const_global_fold::run",
        when: walked,
        run: |cx, funcs| passes::const_global_fold::run(funcs, cx.program),
    },
    // Fold constant-condition branches and delete the blocks that
    // leaves unreachable (so their calls and extern references are
    // neither lowered nor relocated), to a fixed point: pruning a
    // folded branch's dead predecessor can collapse a merge phi and
    // expose a fresh constant condition one level down. The
    // const-data-aware form also folds loads from const initialized
    // data inside the same fixed point, so an inlined table lookup
    // whose index just became constant decides the next branch (a
    // build-time-assert guard reading a const table).
    Pass {
        name: "passes::simplify_branches::run",
        when: walked,
        run: |cx, funcs| {
            passes::simplify_branches::run_with_const_data(
                funcs,
                cx.program,
                &cx.param_ranges,
                false,
            );
        },
    },
    // Devirtualize indirect calls whose targets post-inline SROA and constant
    // folding resolved to `ImmCode`, before IPSCCP and the second inline run
    // can specialize or inline the direct calls.
    Pass {
        name: "passes::inline::devirtualize early",
        when: walked,
        run: |cx, funcs| {
            let (code_syms, extern_fns) = cx.syms();
            cx.devirtualized = inline::devirtualize(funcs, code_syms, extern_fns);
        },
    },
    // Unified IPSCCP + purity lattice + memoized opportunistic CTFE to a
    // fixed point: subsumes post-fold `ipa_const_param` by propagating
    // parameter/return constants, ranges, `AddrConst`/`ConstData` loads,
    // and pure constant-argument calls across the call graph in one pass.
    Pass {
        name: "passes::ipsccp::run",
        when: walked,
        run: ipsccp,
    },
    DROP_UNREACHABLE_STATICS,
    // Frame compaction after inlining, promotion, and the branch
    // folds: slots with no remaining reference are dropped and the
    // survivors repacked, so a spliced-then-promoted callee region
    // stops occupying the frame. Before `index_fold`, whose derived
    // address forms the compactor does not model.
    Pass {
        name: "ssa::slot_coalesce::run -O",
        when: always,
        run: |cx, funcs| {
            let moves = super::slot_coalesce::run_for(
                funcs,
                true,
                cx.native.stack_protect,
                cx.native.debug_info,
            );
            cx.coalesced_slot_remap.extend(moves);
        },
    },
    Pass {
        name: "passes::split_crit_edges::run",
        when: always,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::split_crit_edges::run(core::slice::from_mut(f));
                },
            );
        },
    },
    Pass {
        name: "passes::drop_redundant_extend::run",
        when: always,
        run: |_, funcs| passes::drop_redundant_extend::run(funcs),
    },
    // Expand the divides by a constant the walker and the constant
    // folder left whole. After the range rule above has read their
    // bounds; before the value numbering, which merges the quotient a
    // division and a remainder over the same operands both compute.
    Pass {
        name: "passes::divmod_const::run",
        when: always,
        run: |cx, funcs| {
            let param_ranges = &cx.param_ranges;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::divmod_const::run(core::slice::from_mut(f), param_ranges);
                },
            );
        },
    },
    // 4x partial unrolling of small exact-multiple counted loops, now that
    // inlining, IPSCCP, and constfold have exposed constant bounds and
    // before index_fold folds the 4 unrolled address offsets. A loop the
    // loop vectorizer takes is left to it: its vector body does the
    // copies' work, and four copies are no loop it takes.
    Pass {
        name: "passes::unroll::run_partial",
        when: unrolls,
        run: |cx, funcs| {
            let vec_opts = cx.vec_opts();
            let objects = cx.objects;
            let keep = |f: &FunctionSsa| {
                if vec_opts.loops {
                    passes::vectorize::loop_vec::planned_headers(f, &vec_opts, objects)
                } else {
                    BTreeSet::new()
                }
            };
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::unroll::run_partial(core::slice::from_mut(f), &keep);
                },
            );
        },
    },
    // Indexed addressing: fold `base + index*scale` into the load /
    // store. Runs after every pass that reads the address arithmetic;
    // of the later ones only the store forwarding models the indexed
    // forms.
    Pass {
        name: "passes::index_fold::run",
        when: always,
        run: |cx, funcs| {
            let target = cx.target;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::index_fold::run_for_target(core::slice::from_mut(f), target);
                },
            );
        },
    },
    // Dominator-scoped CSE of pure arithmetic and address values.
    // After the index fold, so merging cannot weld two `base + K`
    // addresses the fold would have turned into displacements; the
    // canonical bases then feed store forwarding.
    Pass {
        name: "passes::cse::run",
        when: always,
        run: |cx, funcs| {
            let caps = super::reg_alloc::bank_capacity(cx.target, cx.native.fixed_regs);
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::cse::run(core::slice::from_mut(f), caps);
                },
            );
        },
    },
    // Fold a frame address into each access through it at a constant
    // displacement. After the slot-level passes, which do not model a
    // displaced access, and the value numbering, which merges the
    // per-access `LocalAddr` duplicates the builder emits.
    Pass {
        name: "passes::index_fold::fold_slot_addresses",
        when: always,
        run: |cx, funcs| {
            let sa = cx.native.strict_align;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::index_fold::fold_slot_addresses(core::slice::from_mut(f), sa);
                },
            );
        },
    },
    // Rebuild the single modulo where the builder's split quotient
    // found no division to share with. After the value numbering,
    // which is what can still supply that second consumer.
    Pass {
        name: "passes::divmod_pair::run",
        when: always,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::divmod_pair::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // Store-to-load and load-to-load forwarding within a block. Runs
    // after the index fold so a struct field's store and load address
    // are both normalized to the same `(base, disp)`, and an element's
    // to the same `(base, index, scale)`. Bounded by live-range
    // extension so it does not pin scattered re-reads in a
    // register-starved unrolled loop.
    Pass {
        name: "passes::store_forward::run",
        when: always,
        run: |cx, funcs| {
            let summaries = super::alias::CallSummaries::compute(funcs, cx.program, cx.objects);
            let objects = cx.objects;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::store_forward::run_with_summaries(
                        core::slice::from_mut(f),
                        objects,
                        &summaries,
                    );
                    passes::store_forward::drop_overwritten_stores(f, false);
                },
            );
        },
    },
    // Again once the forwarding has made one value of a word the source
    // reread for each shift.
    Pass {
        name: "passes::rotate::run forwarded",
        when: always,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::rotate::run(core::slice::from_mut(f));
                    passes::bswap::run(core::slice::from_mut(f));
                },
            );
        },
    },
    // The stores the forwarding left to slots nothing reads go; the
    // slots lose their frame location.
    Pass {
        name: "passes::dead_slot_stores::run",
        when: always,
        run: |cx, funcs| {
            let results = map_fn(
                funcs,
                |f| f.insts.len(),
                |f| (f.ent_pc, passes::dead_slot_stores::run(f)),
            );
            for (ent_pc, freed) in results {
                cx.free_slots(ent_pc, freed);
            }
        },
    },
    // Narrow stores the forwarding left that tile a word become one.
    Pass {
        name: "passes::merge_stores::run",
        when: always,
        run: |cx, funcs| {
            let le = cx.target.is_little_endian();
            let sa = cx.native.strict_align;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::merge_stores::run(core::slice::from_mut(f), le, sa);
                },
            );
        },
    },
    // A frame slot's store a later one overwrites goes once the merges
    // have formed the wide stores, so a narrow write over part of one
    // does not split it.
    Pass {
        name: "passes::store_forward::drop_overwritten_stores slots",
        when: always,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::store_forward::drop_overwritten_stores(f, true);
                },
            );
        },
    },
    // The merges above can leave an operation reading one value twice,
    // or a constant, and a branch it decides.
    Pass {
        name: "passes::simplify_branches::run_late",
        when: always,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::simplify_branches::run_late(core::slice::from_mut(f));
                },
            );
        },
    },
    // Short branches that only choose values become selects.
    Pass {
        name: "passes::if_convert::run",
        when: always,
        run: |cx, funcs| {
            let target = cx.target;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::if_convert::run(core::slice::from_mut(f), target);
                },
            );
        },
    },
    Pass {
        name: "passes::vectorize::run",
        when: |cx, _| cx.native.vectorize_loops || cx.native.vectorize_slp,
        run: |cx, funcs| {
            let opts = cx.vec_opts();
            let objects = cx.objects;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::vectorize::run(core::slice::from_mut(f), opts, objects);
                },
            );
        },
    },
    // Replace read `Inst::Undef` values with zero before target passes and
    // layout, folding any constant operations or branches that exposes.
    Pass {
        name: "ssa::mem2reg::zero_read_undefs",
        when: always,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    if super::mem2reg::zero_read_undefs(f) {
                        passes::simplify_branches::run_late(core::slice::from_mut(f));
                    }
                },
            );
        },
    },
    Pass {
        name: "passes::drop_redundant_extend::run_late",
        when: always,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    super::settled::unless_settled(
                        f,
                        "drop_redundant_extend_late",
                        &[],
                        passes::drop_redundant_extend::run_late_one,
                    );
                },
            );
        },
    },
];

/// -O after the target's own passes.
pub(crate) static O_LAST: &[Pass] = &[
    // Rewrite `CallIndirect`-of-`ImmCode` pairs the passes since the
    // inline run exposed -- the post-inline promotions and the
    // forwarding above turn function-pointer cell reads into
    // `ImmCode` values -- so the emit issues direct calls. Last of
    // the passes that change call targets.
    Pass {
        name: "passes::inline::devirtualize",
        when: always,
        run: |cx, funcs| {
            let (code_syms, extern_fns) = cx.syms();
            inline::devirtualize(funcs, code_syms, extern_fns);
        },
    },
    // A returned call result whose callee has this function's return
    // contract needs no renormalization, which a sibling call needs gone.
    Pass {
        name: "passes::return_call::run",
        when: always,
        run: |cx, funcs| {
            let tags = super::emit_common::callee_return_tags(cx.program, funcs);
            let target = cx.target;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::return_call::run(core::slice::from_mut(f), &tags, target);
                },
            );
        },
    },
    // An access past a pointer's step reads through the stepped value.
    Pass {
        name: "passes::index_fold::rebase_on_steps",
        when: always,
        run: |cx, funcs| {
            let target = cx.target;
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::index_fold::rebase_on_steps_for_target(f, target);
                },
            );
        },
    },
    // Block layout: fallthrough chains, loop rotation to
    // bottom-test. Reorders blocks and remaps block ids only, so it
    // runs last; the emit elides jumps to the next block in the new
    // order.
    Pass {
        name: "passes::layout::run",
        when: always,
        run: |_, funcs| {
            for_each_fn(
                funcs,
                |f| f.insts.len(),
                |f| {
                    passes::layout::run(core::slice::from_mut(f));
                },
            );
        },
    },
];

/// A vector the aggregate parts carry: a whole register's part, or an
/// 8-byte vector's, which moves as the 64 bits of a double.
fn carries_vector_parts(f: &FunctionSsa) -> bool {
    use crate::c5::ir::{Inst, LoadKind};
    let whole = |k: &LoadKind| matches!(k, LoadKind::V128 | LoadKind::V256);
    let vector =
        |d: Option<u32>| d.is_some_and(|d| f.agg_descs.get(d as usize).is_some_and(|d| d.vector));
    f.insts.iter().any(|i| {
        match i {
        Inst::ParamPart { idx, kind, .. } => {
            whole(kind) || vector(f.param_aggs.get(*idx as usize).copied().flatten())
        }
        Inst::RetPart { kind, .. } => whole(kind),
        Inst::Call { call, .. } => {
            let CallOperands { ret_agg, .. } = &**call;
            vector(*ret_agg)
        }
        Inst::AggParts { desc, parts, .. } => {
            vector(Some(*desc))
                || parts.iter().any(|&p| {
                    matches!(f.insts.get(p as usize), Some(Inst::Load { kind, .. }) if whole(kind))
                })
        }
        _ => false,
    }
    })
}

const LARGE_UNIT_CACHE_CLEAR_THRESHOLD: usize = 32_768;

fn for_each_fn(
    funcs: &mut [FunctionSsa],
    weight: impl Fn(&FunctionSsa) -> usize + Sync,
    f: impl Fn(&mut FunctionSsa) + Sync,
) {
    let clear = funcs.len() >= LARGE_UNIT_CACHE_CLEAR_THRESHOLD;
    super::parallel::for_each_mut_weighted(funcs, weight, |func| {
        f(func);
        if clear {
            func.use_counts.clear();
            func.cfg.clear();
        }
    });
}

fn map_fn<R: Send>(
    funcs: &mut [FunctionSsa],
    weight: impl Fn(&FunctionSsa) -> usize + Sync,
    f: impl Fn(&mut FunctionSsa) -> R + Sync,
) -> Vec<R> {
    let clear = funcs.len() >= LARGE_UNIT_CACHE_CLEAR_THRESHOLD;
    super::parallel::map_mut_weighted(funcs, weight, |func| {
        let out = f(func);
        if clear {
            func.use_counts.clear();
            func.cfg.clear();
        }
        out
    })
}

/// Reclaim per-function `use_counts` and `cfg` buffers on giant translation
/// units (e.g. compiling `rustc` with 100k+ functions) while keeping warm
/// caches on normal and medium units.
fn clear_large_unit_caches(funcs: &mut Funcs) {
    if funcs.len() >= LARGE_UNIT_CACHE_CLEAR_THRESHOLD {
        for f in funcs.iter_mut() {
            f.use_counts.clear();
            f.cfg.clear();
        }
    }
}

#[cfg(all(feature = "std", target_os = "macos"))]
fn pipeline_rss_mib() -> u64 {
    #[repr(C)]
    struct RUsageInfoV4 {
        uuid: [u8; 16],
        user_time: u64,
        system_time: u64,
        pkg_idle_wkups: u64,
        interrupt_wkups: u64,
        pageins: u64,
        wired_size: u64,
        resident_size: u64,
        phys_footprint: u64,
        _rest: [u64; 27],
    }
    unsafe extern "C" {
        fn getpid() -> i32;
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut RUsageInfoV4) -> i32;
    }
    let mut info = core::mem::MaybeUninit::<RUsageInfoV4>::zeroed();
    let rc = unsafe { proc_pid_rusage(getpid(), 4, info.as_mut_ptr()) };
    if rc == 0 {
        let info = unsafe { info.assume_init() };
        info.phys_footprint / (1024 * 1024)
    } else {
        0
    }
}

#[cfg(all(feature = "std", target_os = "linux"))]
fn pipeline_rss_mib() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/statm")
        && let Some(pages_str) = s.split_whitespace().nth(1)
        && let Ok(pages) = pages_str.parse::<u64>()
    {
        return (pages * 4096) / (1024 * 1024);
    }
    0
}

#[cfg(all(feature = "std", not(any(target_os = "macos", target_os = "linux"))))]
fn pipeline_rss_mib() -> u64 {
    0
}

/// IPSCCP to a fixed point, then, when it rewrote a value or tightened a
/// parameter's range, the branch fold again, and with inlining on, one
/// more inline run over the callees it shrank (dead guards and CTFE calls
/// folded away), unlocking per-site specialization of newly small helpers.
fn ipsccp(cx: &mut Cx<'_>, funcs: &mut Funcs) {
    clear_large_unit_caches(funcs);
    let hooked: BTreeSet<usize> = (funcs.iter())
        .filter(|f| {
            let entry = crate::c5::codegen::FunctionEntry::of(f, cx.native);
            entry.profile.is_some() || entry.nops_before + entry.nops_after > 0
        })
        .map(|f| f.ent_pc)
        .collect();
    let res = passes::ipsccp::run(funcs, cx.program, cx.target, &hooked);
    let mut touched = res.touched;
    for (pc, ranges) in res.param_ranges {
        match cx.param_ranges.get_mut(&pc) {
            Some(existing) if existing.len() == ranges.len() => {
                for (e, r) in existing.iter_mut().zip(ranges) {
                    let m = e.meet(r);
                    if m != *e {
                        *e = m;
                        touched.insert(pc);
                    }
                }
            }
            _ => {
                cx.param_ranges.insert(pc, ranges);
                touched.insert(pc);
            }
        }
    }
    if !touched.is_empty() || funcs.iter().any(passes::constfold::has_deferred_queries) {
        passes::simplify_branches::run_with_const_data_on(
            funcs,
            cx.program,
            &cx.param_ranges,
            true,
            |f| touched.contains(&f.ent_pc) || passes::constfold::has_deferred_queries(f),
        );
    }
    if cx.native.inline_cap > 0 {
        let shrank = inline::direct_call_participant_shrank(
            funcs,
            &cx.post_inline_sizes,
            &cx.inline_baseline,
            cx.native.inline_cap,
        );
        if !touched.is_empty() || cx.devirtualized || shrank {
            let before: BTreeMap<usize, crate::c5::ir::BodyKey> =
                funcs.iter().map(|f| (f.ent_pc, f.body_key())).collect();
            cx.inline(funcs, false);
            let inlined: BTreeSet<usize> = funcs
                .iter()
                .filter(|f| before.get(&f.ent_pc) != Some(&f.body_key()))
                .map(|f| f.ent_pc)
                .collect();
            if !inlined.is_empty() {
                let results = map_fn(
                    funcs,
                    |f| f.insts.len(),
                    |f| {
                        if inlined.contains(&f.ent_pc) && !f.has_seh() {
                            let promoted = promote_one(f);
                            passes::constfold::run_one(f);
                            (f.ent_pc, promoted)
                        } else {
                            (f.ent_pc, Vec::new())
                        }
                    },
                );
                for (ent_pc, promoted) in results {
                    cx.free_slots(ent_pc, promoted);
                }
                passes::simplify_branches::run_with_const_data_on(
                    funcs,
                    cx.program,
                    &cx.param_ranges,
                    true,
                    |f| inlined.contains(&f.ent_pc),
                );
            }
        }
    }
    cx.post_inline_sizes.clear();
    cx.inline_baseline.clear();
}
