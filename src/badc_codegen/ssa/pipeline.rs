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
use super::settled::Step;
use super::shadow::{LiveSets, ParamRanges, ReachGraph};
use crate::badc_codegen::diag::Sink;
use crate::badc_codegen::ir::{CallOperands, FunctionSsa};
use crate::badc_codegen::library_fns::LibraryCalls;
use crate::badc_codegen::passes::{self, inline};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::target::Target;
use crate::badc_codegen::{LowerMode, NativeOptions};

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
    evaluate: passes::ipsccp::CtfeEvaluator,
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
    /// Self-recursive bodies before target-dependent recursive expansion.
    recursive_bodies: BTreeMap<usize, FunctionSsa>,
    /// The data liveness a probe stops at.
    pub liveness: Option<LiveSets>,
    /// True when the early devirtualization sweep rewrote at least one indirect call.
    pub devirtualized: bool,
    syms: OnceCell<(BTreeMap<u32, usize>, BTreeMap<usize, ExternFnTarget>)>,
}

impl<'a> Cx<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        evaluate: passes::ipsccp::CtfeEvaluator,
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
            evaluate,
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
            recursive_bodies: BTreeMap::new(),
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
        if !slots.is_empty() {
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
            split: Some(self.split_budget()),
        }
    }

    /// The registers that aggregates are split into.
    fn split_budget(&self) -> passes::sroa::Budget {
        let usable = super::reg_alloc::usable_gpr_count(self.target, self.native.fixed_regs);
        passes::sroa::Budget {
            usable,
            fields: usable.max(passes::sroa::MAX_FIELDS),
            caller: super::reg_alloc::caller_gpr_count(self.target, self.native.fixed_regs),
            unaligned: !self.native.strict_align,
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
            Some(&escaping),
            &mut self.inline_baseline,
            &mut *self.sink,
        );
    }

    fn wasm_simd128(&self) -> bool {
        self.native.wasm_simd128 || self.program.wasm_simd128
    }

    /// Whether the vector slot rewrite runs, and if so whether it admits
    /// 8-byte vectors, which Wasm SIMD has no registers for.
    fn vector_slots(&self) -> Option<bool> {
        let wasm = self.target.is_wasm();
        (!wasm || self.wasm_simd128()).then_some(!wasm)
    }

    fn vec_opts(&self) -> passes::vectorize::Options {
        let (native, program) = (self.native, self.program);
        let x86_features = if native.x86_features != crate::badc_codegen::X86Features::NONE {
            native.x86_features
        } else {
            program.x86_features
        };
        passes::vectorize::Options {
            target: self.target,
            x86_features,
            wasm_simd128: self.wasm_simd128(),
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
        #[cfg(feature = "codegen_test")]
        super::check_marks::after_pass(funcs, label, self.arch);
        self.after(funcs, label);
        r
    }

    /// [`Pipeline::run`] without the timing, for a pass applied to the
    /// unit's functions a run at a time.
    pub(crate) fn run_untimed<R>(
        self,
        label: &str,
        funcs: &mut Funcs,
        pass: impl FnOnce(&mut Funcs) -> R,
    ) -> R {
        let r = pass(funcs);
        self.after(funcs, label);
        r
    }

    fn after(self, funcs: &[FunctionSsa], label: &str) {
        #[cfg(feature = "codegen_test")]
        report_sizes(funcs, label);
        self.check(funcs, label);
        #[cfg(feature = "codegen_test")]
        super::operands::report(label, funcs);
        dump_after_pass(funcs, label);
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
        for pass in lists.iter().flat_map(|l| l.iter()) {
            if (pass.when)(cx, funcs) {
                self.run(pass.name, funcs, |funcs| (pass.run)(cx, funcs));
            }
            if cx.liveness.is_some() {
                return;
            }
        }
    }
}

/// What [`optimize_unit`] yields: the optimized functions and their side
/// tables, or, for a data-liveness probe, the report it stops at.
pub(crate) struct OptimizedUnit {
    pub funcs: Vec<FunctionSsa>,
    pub promoted_local_slots: BTreeMap<usize, Vec<i64>>,
    pub coalesced_slot_remap: super::slot_coalesce::CoalesceDwarf,
    pub objects: Vec<(i64, i64)>,
    pub data_liveness: Option<super::shadow::DataLiveness>,
}

/// Lifts `program` into SSA, or takes `prebuilt`, and runs the optimization
/// lists with `target_passes` between the shared ones: the steps the native
/// backends and the WebAssembly backend take before they lower the functions.
#[allow(clippy::too_many_arguments)]
pub(crate) fn optimize_unit(
    evaluate: passes::ipsccp::CtfeEvaluator,
    program: &Program,
    target: Target,
    native: &NativeOptions,
    imports: &crate::badc_codegen::ResolvedImports,
    prebuilt: Option<super::shadow::PrebuiltSsa>,
    mode: LowerMode,
    arch: &'static str,
    target_passes: &'static [Pass],
    sink: &mut Sink,
) -> Result<OptimizedUnit, crate::badc_codegen::error::C5Error> {
    let walked = prebuilt.as_ref().is_none_or(|p| p.is_raw);
    let graph_cell = OnceCell::new();
    let graph = || graph_cell.get_or_init(|| ReachGraph::new(program, target));
    let pipeline = Pipeline {
        arch,
        verify: cfg!(debug_assertions) || native.verify_ssa,
    };
    let (mut ssa_funcs, prebuilt_promoted, prebuilt_owners, param_ranges) = match prebuilt {
        Some(p) if p.is_raw => (
            time_pass_arch("ssa::prune_ssa_funcs", arch, || {
                super::shadow::prune_ssa_funcs(p.funcs, graph(), target)
            }),
            BTreeMap::new(),
            None,
            ParamRanges::new(),
        ),
        Some(p) => (
            p.funcs,
            p.promoted_local_slots,
            Some(p.reachable_owners),
            p.param_ranges,
        ),
        None => (
            time_pass_arch("ssa::produce_ssa_funcs", arch, || {
                let options = super::bodies::BodyOptions {
                    target,
                    optimize: native.optimizes(),
                    jump_tables: native.jump_tables,
                    strict_align: native.strict_align,
                };
                super::shadow::produce_ssa_funcs_on(graph(), options)
            })?,
            BTreeMap::new(),
            None,
            ParamRanges::new(),
        ),
    };
    // The walk's own output is the reachable set the -O passes below
    // start from; they rewrite the call graph, so the post-inline DCE
    // cannot re-derive it.
    pipeline.check(&ssa_funcs, "ssa::produce_ssa_funcs");
    let reachable_owners =
        prebuilt_owners.unwrap_or_else(|| ssa_funcs.iter().map(|f| f.ent_pc).collect());
    // A final image is its own link step: bind import placeholders a
    // function alias of this unit resolves. A relocatable object keeps
    // them symbolic for the linker.
    if native.output_kind != crate::badc_codegen::OutputKind::Relocatable {
        super::shadow::bind_alias_imports(program, &mut ssa_funcs);
    }
    if native.in_process {
        super::emit_common::unwind_free_jumps(&mut ssa_funcs, imports, target);
    }
    super::emit_common::check_frame_limits(&ssa_funcs)?;
    // The folds that ran on a body so far did not know that its addresses are short.
    for f in ssa_funcs.iter_mut().filter(|_| target.is_ilp32()) {
        f.short_addresses = true;
        f.settled = Default::default();
    }
    let objects = super::alias::data_objects(program);
    let mut cx = Cx::new(
        evaluate,
        program,
        target,
        native,
        mode,
        walked,
        sink,
        graph_cell,
        &reachable_owners,
        &objects,
    );
    cx.promoted_local_slots = prebuilt_promoted;
    cx.param_ranges = param_ranges;
    let lists: [&[Pass]; 3] = if native.optimizes() {
        [O, target_passes, O_LAST]
    } else {
        [O0, &[], &[]]
    };
    pipeline.run_lists(&lists, &mut cx, &mut ssa_funcs);
    let Cx {
        promoted_local_slots,
        coalesced_slot_remap,
        param_ranges,
        liveness,
        ..
    } = cx;
    if let Some(sets) = liveness {
        let funcs = core::mem::take(&mut ssa_funcs)
            .into_iter()
            .filter(|f| sets.func_pcs.contains(&f.ent_pc))
            .collect();
        return Ok(OptimizedUnit {
            funcs: Vec::new(),
            promoted_local_slots: BTreeMap::new(),
            coalesced_slot_remap: Default::default(),
            objects,
            data_liveness: Some(super::shadow::DataLiveness {
                sets,
                ssa: super::shadow::PrebuiltSsa {
                    funcs,
                    promoted_local_slots,
                    reachable_owners,
                    param_ranges,
                    is_raw: false,
                },
            }),
        });
    }
    mark_variadic_calls(program, imports, &mut ssa_funcs);
    Ok(OptimizedUnit {
        funcs: ssa_funcs,
        promoted_local_slots,
        coalesced_slot_remap,
        objects,
        data_liveness: None,
    })
}

/// Under the `codegen_test` feature, print what the bodies take in memory,
/// used and reserved, after the passes that `BADC_BODY_SIZES` names.
#[cfg(feature = "codegen_test")]
fn report_sizes(funcs: &[FunctionSsa], label: &str) {
    use crate::badc_codegen::ir::{Block, Inst, InstSrc};
    let Ok(want) = std::env::var("BADC_BODY_SIZES") else {
        return;
    };
    if want != "all" && !want.split(',').any(|w| label.contains(w)) {
        return;
    }
    let mut sums: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut add = |name: &'static str, used: usize, held: usize| {
        let s = sums.entry(name).or_default();
        (s.0, s.1) = (s.0 + used, s.1 + held);
    };
    let mut live = 0usize;
    for f in funcs {
        add(
            "function",
            core::mem::size_of::<FunctionSsa>(),
            core::mem::size_of::<FunctionSsa>(),
        );
        add("insts", f.insts.len() * 40, f.insts.capacity() * 40);
        let src = core::mem::size_of::<InstSrc>();
        add(
            "inst_src",
            f.inst_src.len() * src,
            f.inst_src.capacity() * src,
        );
        let block = core::mem::size_of::<Block>();
        add(
            "blocks",
            f.blocks.len() * block,
            f.blocks.capacity() * block,
        );
        live += f.blocks.iter().map(|b| b.inst_range.len()).sum::<usize>();
        for i in f.insts.iter() {
            match i {
                Inst::Call { call, .. }
                | Inst::CallExt { call, .. }
                | Inst::CallIndirect { call, .. } => {
                    let own = core::mem::size_of::<crate::badc_codegen::ir::CallOperands>();
                    let lists = call.args.capacity() * 4 + call.arg_aggs.capacity() * 8;
                    add("calls", own + call.args.len() * 4, own + lists);
                }
                Inst::Phi { incoming, .. } => {
                    add("phis", incoming.len() * 8, incoming.capacity() * 8)
                }
                _ => {}
            }
        }
        let marks = f.f32_values.len() + f.cmp32.len() + f.div32.len() + f.low_word_tests.len();
        let held = f.f32_values.capacity() + f.cmp32.capacity() + f.div32.capacity();
        add("marks", marks, held + f.low_word_tests.capacity());
        let counts = f.use_counts.size(|c| c.bytes());
        add("held counts", counts, counts);
        let graphs = f.cfg.size(|t| t.bytes());
        add("held graphs", graphs, graphs);
        add("settled", f.settled.bytes(), f.settled.bytes());
        let descs = core::mem::size_of::<crate::badc_codegen::ir::AggDesc>();
        add(
            "agg_descs",
            f.agg_descs.len() * descs,
            f.agg_descs.capacity() * descs,
        );
        let field = core::mem::size_of::<crate::badc_codegen::abi_classify::FlatField>();
        let fields = f
            .agg_descs
            .iter()
            .map(|d| d.fields.capacity() * field)
            .sum();
        add("agg fields", fields, fields);
        let refs = [
            &f.extern_call_refs,
            &f.extern_imm_code_refs,
            &f.extern_imm_data_refs,
            &f.extern_tls_refs,
        ];
        for r in refs {
            add("extern refs", r.len() * 8, r.capacity() * 8);
        }
        let slots = &f.multi_cell_slots;
        add("cell slots", slots.len() * 16, slots.capacity() * 16);
        let tables = f.jump_tables.iter().map(|t| t.capacity() * 4 + 24).sum();
        add("jump tables", tables, tables);
        let params = f.param_local_slots.capacity() * 8 + f.param_aggs.capacity() * 8;
        add("params", params, params + f.extra_param_widths.capacity());
    }
    let mib = |n: usize| n >> 20;
    let total = sums.values().fold((0, 0), |a, s| (a.0 + s.0, a.1 + s.1));
    let insts: usize = funcs.iter().map(|f| f.insts.len()).sum();
    std::eprintln!(
        "sizes: after {label}: {} functions, {insts} insts ({live} in blocks), {} MiB used, {} MiB reserved",
        funcs.len(),
        mib(total.0),
        mib(total.1),
    );
    for (name, (used, held)) in sums {
        std::eprintln!("sizes:   {name}: {} / {} MiB", mib(used), mib(held));
    }
}

/// Resolve the calling convention once, after the last pass that can add a
/// call. In particular, a call can pass exactly the named arguments and
/// still need the target's variadic ABI. Indirect calls already carry the
/// function pointer's signature.
fn mark_variadic_calls(
    program: &Program,
    imports: &crate::badc_codegen::ResolvedImports,
    funcs: &mut [FunctionSsa],
) {
    use crate::badc_codegen::ir::Inst;
    use crate::badc_codegen::symbol::{Linkage, SymbolClass};

    // Declarations count source parameters. The SSA definition already
    // counts an explicit result address among its parameters.
    let from_declaration = |call: &CallOperands, named: usize| {
        named + usize::from(call.ret_agg.is_none() && call.ret_slot_local != 0)
    };
    let mut direct: BTreeMap<usize, usize> = funcs
        .iter()
        .filter(|f| f.is_variadic)
        .map(|f| (f.ent_pc, f.n_params))
        .collect();
    let extern_pcs: BTreeSet<_> = program
        .extern_function_imports
        .iter()
        .map(|(pc, _)| *pc)
        .collect();
    // WebAssembly does not build a native import table. Start from the
    // program's declarations and let resolved imports override them.
    let mut bindings = BTreeMap::new();
    for sym in program.symbols.iter().filter(|s| s.is_variadic()) {
        if sym.class == SymbolClass::Sys as i64 {
            bindings.insert(sym.val, Some(sym.params().len()));
        } else if sym.is_fun_entity()
            && !sym.defined_here
            && sym.linkage == Linkage::External
            && extern_pcs.contains(&(sym.val as usize))
        {
            direct.insert(sym.val as usize, sym.params().len());
        }
    }
    for (idx, binding) in program
        .dylibs
        .iter()
        .flat_map(|lib| &lib.bindings)
        .enumerate()
    {
        if binding.is_variadic {
            bindings.insert(idx as i64, Some(binding.fixed_args));
        }
    }
    for imp in &imports.imports {
        bindings.insert(imp.binding_idx, imp.is_variadic.then_some(imp.fixed_args));
    }
    for f in funcs {
        // An unresolved call uses a symbol reference and a placeholder PC.
        for &(v, sym) in &f.extern_call_refs {
            let sym = &program.symbols[sym as usize];
            if sym.is_variadic()
                && let Inst::Call { call, .. } = &mut f.insts[v as usize]
                && !call.callee_variadic
            {
                call.callee_variadic = true;
                call.fixed_args = from_declaration(call, sym.params().len());
            }
        }
        for inst in f.insts.iter_mut() {
            match inst {
                Inst::Call { target_pc, call } if !call.callee_variadic => {
                    if let Some(&fixed) = direct.get(target_pc) {
                        call.callee_variadic = true;
                        call.fixed_args = if extern_pcs.contains(target_pc) {
                            from_declaration(call, fixed)
                        } else {
                            fixed
                        };
                    }
                }
                Inst::CallExt { binding_idx, call } => {
                    if let Some(&fixed) = bindings.get(binding_idx) {
                        call.callee_variadic = fixed.is_some();
                        call.fixed_args =
                            fixed.map_or(call.args.len(), |n| from_declaration(call, n));
                    }
                }
                _ => {}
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

/// mem2reg over `f`, after the asm-output slot rewrite and, where the
/// target has vector registers, the vector one it promotes;
/// [`Cx::vector_slots`] gives `vectors`.
fn promote(f: &mut FunctionSsa, vectors: Option<bool>) -> Vec<i64> {
    if let Some(allow_8byte) = vectors {
        super::vector_slots::run_for_target(f, allow_8byte);
    }
    super::asm_outputs::run(f);
    super::mem2reg::run(f)
}

/// Run `pass` over `funcs` on the pool and free the slots it returns for
/// each, in the order of `funcs`.
fn free_from_each(
    cx: &mut Cx<'_>,
    funcs: &mut [FunctionSsa],
    pass: impl Fn(&mut FunctionSsa) -> Vec<i64> + Sync,
) {
    for (ent_pc, slots) in super::pool::map_mut(funcs, |f| (f.ent_pc, pass(f))) {
        cx.free_slots(ent_pc, slots);
    }
}

/// The reads of objects that only have constant data go to the data.
fn read_constant_objects(cx: &mut Cx<'_>, funcs: &mut Funcs) {
    let constant = passes::const_global_fold::constant_ranges(cx.program);
    free_from_each(cx, funcs, |f| passes::constant_objects::run(f, &constant));
}

/// Full unrolling of the functions that `is` names once their tests are
/// folded, and the split of the objects that the copies subscript.
fn expand_loops(
    cx: &mut Cx<'_>,
    funcs: &mut [FunctionSsa],
    is: impl Fn(&FunctionSsa) -> bool + Sync,
) {
    let budget = cx.split_budget();
    free_from_each(cx, funcs, |f| {
        if !is(f) || !passes::unroll::run_folded(f) || f.has_seh() {
            return Vec::new();
        }
        let copied = f.body_key();
        let slots = passes::sroa::run(f, budget, &Default::default());
        // Without new values, the ranges have nothing to add.
        if f.body_key() != copied {
            passes::simplify_branches::run_merging(f);
        } else {
            passes::simplify_branches::run_in_line(f);
        }
        slots
    });
}

/// The split of the objects that only fixed offsets reach since the subscripts
/// are folded.
fn split_folded(cx: &mut Cx<'_>, funcs: &mut [FunctionSsa]) {
    let budget = cx.split_budget();
    free_from_each(cx, funcs, |f| {
        if f.has_seh() || !inline::splits(f) {
            return Vec::new();
        }
        let whole = f.body_key();
        let slots = passes::sroa::run(f, budget, &Default::default());
        if f.body_key() != whole {
            passes::simplify_branches::run_merging(f);
        }
        slots
    });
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

/// The copies and fills of the C library are instructions of WebAssembly.
const TO_BULK_MEMORY: Pass = Pass {
    name: "passes::mem_calls::to_bulk_memory",
    when: |cx, _| cx.walked && cx.target.is_wasm(),
    run: |cx, funcs| passes::mem_calls::to_bulk_memory(funcs, cx.program),
};

const DROP_NONZERO: Pass = Pass {
    name: "passes::nonzero::drop_facts",
    when: walked,
    run: |_, funcs| super::pool::for_each_mut(funcs, passes::nonzero::drop_facts),
};

/// Without `strict_align`, only WebAssembly's code states the alignment of an access. The
/// folds of addresses are for accesses that state none.
const DROP_ACCESS_ALIGNMENTS: Pass = Pass {
    name: "ssa::drop_access_alignments",
    when: |cx, _| cx.walked && !cx.native.strict_align && !cx.target.is_wasm(),
    run: |_, funcs| {
        use crate::badc_codegen::ir::Inst;
        super::pool::for_each_mut(funcs, |func| {
            for inst in &mut func.insts {
                if let Inst::Load { align, .. } | Inst::Store { align, .. } = inst {
                    *align = 0;
                }
            }
        });
    },
};

/// -O0.
pub(crate) static O0: &[Pass] = &[
    DROP_NONZERO,
    DROP_ACCESS_ALIGNMENTS,
    TO_BULK_MEMORY,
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
                    split: None,
                },
                cx.target.abi(),
                code_syms,
                extern_fns,
                None,
                &mut BTreeMap::new(),
                &mut *cx.sink,
            );
        },
    },
    // A naked function has no frame: its address-free objects are values.
    Pass {
        name: "ssa::mem2reg::run naked",
        when: |cx, funcs| cx.walked && funcs.iter().any(|f| f.is_naked),
        run: |cx, funcs| {
            free_from_each(cx, funcs, |f| {
                if f.is_naked && !f.has_seh() {
                    super::mem2reg::run(f)
                } else {
                    Vec::new()
                }
            });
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
            let moves = super::slot_coalesce::run_with_parameters(
                funcs,
                false,
                cx.native.stack_protect,
                &cx.program.variables,
            );
            cx.coalesced_slot_remap.extend(moves);
        },
    },
    // The compares a 32-bit form decides, by their operands' shapes.
    Pass {
        name: "passes::narrow::mark_compares",
        when: |cx, _| !cx.probe(),
        run: |_, funcs| {
            super::pool::for_each_mut(funcs, |func| passes::narrow::mark_compares(func, false));
        },
    },
    // Wasm's structured control flow places a block's phi copies on its
    // incoming edges.
    Pass {
        name: "passes::split_crit_edges::run -O0",
        when: |cx, _| !cx.probe() && cx.target.is_wasm(),
        run: |_, funcs| passes::split_crit_edges::run(funcs),
    },
    // A body holding an argument pack, out of line, is an error.
    Pass {
        when: |cx, funcs| cx.probe() || funcs.iter().any(inline::holds_arg_pack),
        ..DROP_UNREACHABLE_STATICS
    },
];

/// -O up to the target's own passes. The passes before the data liveness
/// run on the walk's bodies; a compaction retry supplies their output.
pub(crate) static O: &[Pass] = &[
    DROP_ACCESS_ALIGNMENTS,
    // Every computed goto of a function through one dispatch block.
    Pass {
        name: "passes::factor_gotos::run",
        when: walked,
        run: |_, funcs| passes::factor_gotos::run(funcs),
    },
    // A parameter the caller already copied for the callee is used in
    // place of its entry copy; its slots lose their frame location.
    Pass {
        name: "passes::owned_params::run",
        when: walked,
        run: |cx, funcs| {
            let usable = super::reg_alloc::usable_gpr_count(cx.target, cx.native.fixed_regs);
            free_from_each(cx, funcs, |f| passes::owned_params::run(f, usable));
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
        run: |_, funcs| passes::simd_values::run(funcs),
    },
    Pass {
        name: "ssa::vector_slots::run",
        when: walked,
        run: |cx, funcs| {
            let vectors = cx.vector_slots();
            super::pool::for_each_mut(funcs, |f| {
                if !f.has_seh() {
                    if let Some(allow_8byte) = vectors {
                        super::vector_slots::run_for_target(f, allow_8byte);
                    }
                    super::asm_outputs::run(f);
                }
            });
        },
    },
    Pass {
        name: "ssa::sve_objects::run",
        when: walked,
        run: |cx, funcs| {
            free_from_each(cx, funcs, super::sve_objects::run);
        },
    },
    // Promote address-free local slots to SSA values before register
    // allocation, dropping their frame load / store traffic.
    Pass {
        name: "ssa::mem2reg::run",
        when: walked,
        run: |cx, funcs| {
            free_from_each(cx, funcs, |f| {
                if f.has_seh() {
                    Vec::new()
                } else {
                    super::mem2reg::run(f)
                }
            });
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
        run: |_, funcs| passes::simplify_branches::run(funcs),
    },
    // A call that is an instruction neither keeps a loop as it is nor adds to the size of a callee.
    Pass {
        name: "passes::const_math::run early",
        when: walked,
        run: |cx, funcs| passes::const_math::run(funcs, cx.program),
    },
    // Local tables of constants are their initializers, ahead of the
    // unroller, whose subscripts then select constants.
    Pass {
        name: "passes::constant_objects::run",
        when: walked,
        run: read_constant_objects,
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
        run: |_, funcs| passes::unroll::run(funcs),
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
            passes::byteload::run(funcs, cx.target.is_little_endian(), cx.native.strict_align);
        },
    },
    // Ahead of the constants, which reach a parameter only by value.
    Pass {
        name: "passes::by_value::run",
        when: walked,
        run: |cx, funcs| {
            let escaping =
                passes::ipa_const_param::escaping_functions(funcs, cx.program, cx.target);
            let (program, objects, budget) = (cx.program, cx.objects, cx.split_budget());
            for (ent_pc, slots) in
                passes::by_value::run(funcs, &escaping, program, objects, cx.target, budget)
            {
                cx.free_slots(ent_pc, slots);
            }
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
            if cx.native.inline_cap > 0 {
                let sizes =
                    super::pool::map_mut(funcs, |f| (f.ent_pc, inline::emitted_inst_count(f)));
                cx.post_inline_sizes = sizes.into_iter().collect();
            }
        },
    },
    // Two calls that a function makes of itself, where the body of one makes an
    // equal call to the other, and the arms of both return by themselves. Ahead of
    // the loops that the last calls become.
    Pass {
        name: "passes::unfold::run",
        when: walked,
        run: |cx, funcs| {
            let (limits, abi) = (cx.limits(true), cx.target.abi());
            let is_candidate = |f: &_| inline::takes_itself(f, &limits, abi);
            passes::unfold::run(funcs, cx.program, is_candidate);
        },
    },
    // Turn self-tail-recursion into a loop back edge on the
    // post-inline bodies, before the phi-sensitive passes below.
    Pass {
        name: "passes::tailrec::run",
        when: walked,
        run: |cx, funcs| passes::tailrec::run(funcs, cx.target),
    },
    // A small self-recursive body, its tail calls now loops, goes into
    // its own recursive calls a few levels deep.
    Pass {
        name: "passes::inline::inline_self",
        when: walked,
        run: |cx, funcs| {
            let callee_gprs = match cx.target.is_wasm() {
                true => super::reg_alloc::WASM_BANKS.callee[0] as usize,
                false => (super::reg_alloc::RegBanks::for_target(cx.target).callee_gprs).len(),
            };
            cx.recursive_bodies =
                inline::inline_self(funcs, cx.limits(true), cx.target.abi(), callee_gprs);
        },
    },
    // Most bodies that the inliner has taken whole have no caller left. The
    // passes below neither work on them nor count their calls.
    Pass {
        name: "ssa::shadow::drop_unreachable_functions",
        when: walked,
        run: |cx, funcs| {
            let (graph, owners) = (cx.graph(), cx.reachable_owners);
            super::shadow::drop_unreachable_functions(
                funcs,
                graph,
                owners,
                &mut Default::default(),
            );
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
        run: |cx, funcs| passes::struct_return_reg::run(funcs, cx.native.strict_align),
    },
    // Constant folding over the post-inline tape: `Extend(Imm)` /
    // `Binop(Imm, Imm)` chains left by parameter substitution fold
    // to plain `Imm`, and immediate-operand binops take `BinopI`
    // form, so the rotate matcher and the branch folder see
    // constants.
    Pass {
        name: "passes::constfold::run",
        when: walked,
        run: |_, funcs| passes::constfold::run(funcs),
    },
    // The sizes that inlining has made constants are folded now, and what
    // the copies wrote to memory is about to be promoted.
    Pass {
        name: "passes::mem_calls::run",
        when: walked,
        run: |cx, funcs| passes::mem_calls::run(funcs, cx.program),
    },
    TO_BULK_MEMORY,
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
            let vectors = cx.vector_slots();
            free_from_each(cx, funcs, |f| {
                if f.did_inline {
                    promote(f, vectors)
                } else {
                    Vec::new()
                }
            });
        },
    },
    // The register transfers of an aggregate parameter or return join
    // the tape, so the object below is one sroa can split.
    Pass {
        name: "passes::agg_parts::run",
        when: |cx, _| cx.walked && !cx.target.is_wasm(),
        run: |cx, funcs| passes::agg_parts::run(funcs, cx.target),
    },
    // A vector parameter or result the parts carry leaves its object
    // an ordinary vector local: promote it as the first run would have.
    Pass {
        name: "ssa::mem2reg::run vector parts",
        when: walked,
        run: |cx, funcs| {
            let vectors = cx.vector_slots();
            free_from_each(cx, funcs, |f| {
                if !f.has_seh() && carries_vector_parts(f) {
                    promote(f, vectors)
                } else {
                    Vec::new()
                }
            });
        },
    },
    // One value inserted into every lane is a broadcast, formed while a
    // wide vector's inserts still name it whole.
    Pass {
        name: "ssa::vector_slots::form_splats",
        when: |cx, _| cx.walked && (!cx.target.is_wasm() || cx.wasm_simd128()),
        run: |cx, funcs| {
            let max = cx.target.vector_register_bytes() as u8;
            super::pool::for_each_mut(funcs, |f| {
                super::vector_slots::drop_covered_vectors(f);
                super::vector_slots::form_splats(f, max);
                super::vector_slots::clear_zero_lanes(f);
                super::vector_slots::form_parts(f);
                super::vector_slots::load_lanes(f);
            });
        },
    },
    // Lane accesses of ymm / zmm values become part accesses once the
    // inliner has measured the bodies, which the split lengthens.
    Pass {
        name: "ssa::vector_slots::split_wide_lanes",
        when: |cx, _| cx.walked && !cx.target.is_wasm(),
        run: |_, funcs| super::pool::for_each_mut(funcs, super::vector_slots::split_wide_lanes),
    },
    // The copy of a result into the caller's memory becomes an
    // instruction, for the passes over memory below.
    Pass {
        name: "passes::result_in_place::make_copies",
        when: walked,
        run: |_, funcs| {
            super::pool::for_each_mut(funcs, passes::result_in_place::make_copies);
        },
    },
    // A table that a helper took the address of, once that is inlined.
    Pass {
        name: "passes::constant_objects::run inlined",
        when: walked,
        run: read_constant_objects,
    },
    // Split address-taken local aggregates into per-field slots and
    // re-run mem2reg to promote them to SSA values, in every function
    // holding a candidate object.
    Pass {
        name: "passes::sroa::run",
        when: walked,
        run: |cx, funcs| {
            let budget = cx.split_budget();
            // What each function does with its pointer parameters, so a
            // call taking an object's address gives up only the fields
            // it can reach. Derived once over the whole unit, and only
            // where some function holds a candidate.
            let footprints = if funcs.iter().any(|f| !f.multi_cell_slots.is_empty()) {
                passes::sroa::param_footprints(funcs)
            } else {
                Default::default()
            };
            free_from_each(cx, funcs, |f| {
                if f.has_seh() {
                    Vec::new()
                } else {
                    passes::sroa::run(f, budget, &footprints)
                }
            });
        },
    },
    // An aggregate built in a frame temporary and copied once is
    // built in the destination instead. Runs after sroa, whose
    // register budget leaves the wider objects in memory, and
    // before the frame is packed, so the temporary's cells go.
    Pass {
        name: "passes::copy_elide::run",
        when: walked,
        run: |cx, funcs| passes::copy_elide::run(funcs, cx.native.strict_align),
    },
    // A result that returns copy from one object is built in the
    // caller's memory. Runs after sroa, which prefers registers for the
    // object, and after the copies from temporaries into it are elided.
    Pass {
        name: "passes::result_in_place::run",
        when: walked,
        run: |cx, funcs| {
            free_from_each(cx, funcs, passes::result_in_place::run);
        },
    },
    // Fold constants promoted by post-inline mem2reg and sroa before the
    // idiom matchers and const-global fold read them; skipped on functions
    // unchanged since the earlier constfold.
    Pass {
        name: "passes::constfold::post_sroa",
        when: walked,
        run: |_, funcs| {
            super::pool::for_each_mut(funcs, |f| {
                super::settled::unless_settled(f, Step::Constfold, passes::constfold::run_one);
            });
        },
    },
    // Rotate idiom recognition: collapses `(x >> c) | (x << (W -
    // c))` chains to `BinopI(Ror, x, c)`. Runs after the inliner
    // so post-inline parameter substitutions expose the constant
    // rotate counts.
    Pass {
        name: "passes::rotate::run",
        when: walked,
        run: |_, funcs| passes::rotate::run(funcs),
    },
    // A byte reversal spelled with shifts and masks, the rotates it
    // holds already folded.
    Pass {
        name: "passes::bswap::run",
        when: walked,
        run: |_, funcs| passes::bswap::run(funcs),
    },
    // The tests of a comparison with three results, whose parts inlining and the
    // splitting of objects have brought together.
    Pass {
        name: "passes::orders::run",
        when: walked,
        run: |_, funcs| passes::orders::run(funcs),
    },
    // Fused multiply-add contraction (C99 6.5p8). Runs after the
    // inliner: an inlined body keeps the products its expressions
    // contract, and under `-ffp-contract=fast` a product reaching an
    // add through a parameter contracts too.
    Pass {
        name: "passes::fma::run",
        when: |cx, _| cx.walked && !cx.target.is_wasm(),
        run: |cx, funcs| passes::fma::run(funcs, cx.program.fp_contract_fast),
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
    Pass {
        name: "passes::sroa::run folded",
        when: walked,
        run: |cx, funcs| split_folded(cx, funcs),
    },
    // Small heap blocks that stay in their function move to its frame, and
    // split there. Inlining has made their sizes constants by now.
    Pass {
        name: "passes::heap_objects::run",
        when: walked,
        run: |cx, funcs| {
            let budget = cx.split_budget();
            let library = LibraryCalls::of(cx.program);
            free_from_each(cx, funcs, |f| {
                if !passes::heap_objects::run(f, &library) {
                    return Vec::new();
                }
                passes::sroa::run(f, budget, &Default::default())
            });
        },
    },
    // Full unrolling of the loops that inlining made: an iterator's `next`
    // spliced into the loop that calls it, or a helper called with a constant
    // count. Their tests are folded to one by now. The subscripts are
    // constants then, so an array of a few elements splits like any object.
    Pass {
        name: "passes::unroll::run inlined",
        when: |cx, _| cx.walked && cx.native.unroll_loops,
        run: |cx, funcs| expand_loops(cx, funcs, |_| true),
    },
    // Inlining and the copies of loops have made arguments constant.
    Pass {
        name: "passes::const_math::run",
        when: walked,
        run: |cx, funcs| passes::const_math::run(funcs, cx.program),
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
    // No branch is left for them to decide.
    DROP_NONZERO,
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
            let moves = super::slot_coalesce::run(funcs, true, cx.native.stack_protect);
            cx.coalesced_slot_remap.extend(moves);
            #[cfg(feature = "codegen_test")]
            if std::env::var("BADC_LOG_INLINE").is_ok() {
                for f in funcs.iter() {
                    eprintln!("[inline] packed frame of {}: {} cells", f.name, f.locals);
                }
            }
        },
    },
    // The objects have their slots now. To the passes below, the end of a
    // lifetime would be an effect between two stores or in the arm of a branch.
    Pass {
        name: "ssa::slot_coalesce::drop_markers",
        when: always,
        run: |_, funcs| super::pool::for_each_mut(funcs, super::slot_coalesce::drop_markers),
    },
    Pass {
        name: "passes::split_crit_edges::run",
        when: always,
        run: |_, funcs| passes::split_crit_edges::run(funcs),
    },
    // Phis that hold the bits of doubles hold the doubles. After the edges are
    // split, so that a conversion runs on the one it is for; before the passes
    // over loops, which match reductions of doubles.
    Pass {
        name: "passes::double_words::run",
        when: always,
        run: |_, funcs| passes::double_words::run(funcs),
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
            passes::divmod_const::run_for_target(funcs, &cx.param_ranges, cx.target.is_wasm())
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
            let (vec_opts, objects) = (cx.vec_opts(), cx.objects);
            let keep = |f: &FunctionSsa| {
                if vec_opts.loops {
                    passes::vectorize::loop_vec::planned_headers(f, &vec_opts, objects)
                } else {
                    BTreeSet::new()
                }
            };
            passes::unroll::run_partial(funcs, &keep);
        },
    },
    // Indexed addressing: fold `base + index*scale` into the load /
    // store. Runs after every pass that reads the address arithmetic;
    // of the later ones only the store forwarding models the indexed
    // forms.
    Pass {
        name: "passes::index_fold::run",
        when: always,
        run: |cx, funcs| passes::index_fold::run_for_target(funcs, cx.target),
    },
    // Dominator-scoped CSE of pure arithmetic and address values.
    // After the index fold, so merging cannot weld two `base + K`
    // addresses the fold would have turned into displacements; the
    // canonical bases then feed store forwarding.
    Pass {
        name: "passes::cse::run",
        when: always,
        run: |cx, funcs| {
            let caps = super::pressure::Limits::new(cx.target, cx.native.fixed_regs);
            let determined = passes::determined::Determined::of(funcs, cx.program);
            passes::cse::run(funcs, caps, &determined);
        },
    },
    // Fold a frame address into each access through it at a constant
    // displacement. After the slot-level passes, which do not model a
    // displaced access, and the value numbering, which merges the
    // per-access `LocalAddr` duplicates the builder emits.
    Pass {
        name: "passes::index_fold::fold_slot_addresses",
        when: always,
        run: |cx, funcs| passes::index_fold::fold_slot_addresses(funcs, cx.native.strict_align),
    },
    // Rebuild the single modulo where the builder's split quotient
    // found no division to share with. After the value numbering,
    // which is what can still supply that second consumer.
    Pass {
        name: "passes::divmod_pair::run",
        when: always,
        run: |_, funcs| passes::divmod_pair::run(funcs),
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
            let caps = super::pressure::Limits::new(cx.target, cx.native.fixed_regs);
            passes::store_forward::run_with_summaries(funcs, cx.objects, &summaries, caps);
            super::pool::for_each_mut(funcs, |f| {
                passes::store_forward::drop_overwritten_stores(f, false);
            });
        },
    },
    // Again once the forwarding has made one value of a word the source
    // reread for each shift.
    Pass {
        name: "passes::rotate::run forwarded",
        when: always,
        run: |_, funcs| {
            passes::rotate::run(funcs);
            passes::bswap::run(funcs);
        },
    },
    // The stores the forwarding left to slots nothing reads go; the
    // slots lose their frame location.
    Pass {
        name: "passes::dead_slot_stores::run",
        when: always,
        run: |cx, funcs| {
            free_from_each(cx, funcs, passes::dead_slot_stores::run);
        },
    },
    // Narrow stores the forwarding left that tile a word become one.
    Pass {
        name: "passes::merge_stores::run",
        when: always,
        run: |cx, funcs| {
            passes::merge_stores::run(funcs, cx.target.is_little_endian(), cx.native.strict_align);
        },
    },
    // A frame slot's store a later one overwrites goes once the merges
    // have formed the wide stores, so a narrow write over part of one
    // does not split it.
    Pass {
        name: "passes::store_forward::drop_overwritten_stores slots",
        when: always,
        run: |_, funcs| {
            super::pool::for_each_mut(funcs, |f| {
                passes::store_forward::drop_overwritten_stores(f, true);
            });
        },
    },
    // The merges above can leave an operation reading one value twice,
    // or a constant, and a branch it decides.
    Pass {
        name: "passes::simplify_branches::run_late",
        when: always,
        run: |_, funcs| passes::simplify_branches::run_late(funcs),
    },
    // Short branches that only choose values become selects.
    Pass {
        name: "passes::if_convert::run",
        when: always,
        run: |cx, funcs| {
            let caps = super::pressure::Limits::new(cx.target, cx.native.fixed_regs);
            passes::if_convert::run(funcs, cx.target, cx.objects, caps);
        },
    },
    Pass {
        name: "passes::vectorize::run",
        when: |cx, _| cx.native.vectorize_loops || cx.native.vectorize_slp,
        run: |cx, funcs| passes::vectorize::run(funcs, cx.vec_opts(), cx.objects),
    },
    // Replace read `Inst::Undef` values with zero before target passes and
    // layout, folding any constant operations or branches that exposes.
    Pass {
        name: "ssa::mem2reg::zero_read_undefs",
        when: always,
        run: |_, funcs| {
            super::pool::for_each_mut(funcs, |f| {
                if super::mem2reg::zero_read_undefs(f) {
                    passes::simplify_branches::run_late(core::slice::from_mut(f));
                }
            });
        },
    },
    Pass {
        name: "passes::drop_redundant_extend::run_late",
        when: always,
        run: |_, funcs| {
            super::pool::for_each_mut(funcs, |f| {
                passes::drop_redundant_extend::run_late_one(f);
                passes::drop_redundant_extend::bypass_in_narrow_writes(f);
            });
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
            passes::return_call::run(funcs, &tags, cx.target, cx.native.makes_sibling_calls());
        },
    },
    // An access past a pointer's step reads through the stepped value.
    Pass {
        name: "passes::index_fold::rebase_on_steps",
        when: always,
        run: |cx, funcs| {
            let target = cx.target;
            super::pool::for_each_mut(funcs, |f| {
                passes::index_fold::rebase_on_steps_for_target(f, target);
            });
        },
    },
    // Sums that read the flags of a comparison, once no pass adds or
    // moves an instruction between the two.
    Pass {
        name: "passes::compare_sums::run",
        when: always,
        run: |cx, funcs| passes::compare_sums::run(funcs, cx.target),
    },
    // Block layout: fallthrough chains, loop rotation to
    // bottom-test. Reorders blocks and remaps block ids only, so it
    // runs last; the emit elides jumps to the next block in the new
    // order.
    Pass {
        name: "passes::layout::run",
        when: always,
        run: |cx, funcs| passes::layout::run_for_target(funcs, cx.target),
    },
];

/// A vector the aggregate parts carry: a whole register's part, or an
/// 8-byte vector's, which moves as the 64 bits of a double.
fn carries_vector_parts(f: &FunctionSsa) -> bool {
    use crate::badc_codegen::ir::{Inst, LoadKind};
    let whole = |k: &LoadKind| matches!(k, LoadKind::V128 | LoadKind::V256);
    let vector = |d: Option<u32>| {
        d.is_some_and(|d| f.agg_descs.get(d as usize).is_some_and(|d| d.is_vector()))
    };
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

/// IPSCCP to a fixed point, then, when it rewrote a value or tightened a
/// parameter's range, the branch fold again, and with inlining on, one
/// more inline run over the callees it shrank (dead guards and CTFE calls
/// folded away), unlocking per-site specialization of newly small helpers.
fn ipsccp(cx: &mut Cx<'_>, funcs: &mut Funcs) {
    let hooked: BTreeSet<usize> = (funcs.iter())
        .filter(|f| {
            let entry = crate::badc_codegen::FunctionEntry::of(f, cx.native);
            entry.profile.is_some() || entry.nops_before + entry.nops_after > 0
        })
        .map(|f| f.ent_pc)
        .collect();
    let res = passes::ipsccp::run(
        cx.evaluate,
        funcs,
        cx.program,
        cx.target,
        &hooked,
        core::mem::take(&mut cx.recursive_bodies),
    );
    let mut touched = res.touched;
    let mut has_constants = res.given_constants;
    // The calls whose results it found are gone.
    super::pool::for_each_mut(funcs, |f| {
        if touched.contains(&f.ent_pc) {
            passes::invokes::run_one(f);
        }
    });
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
        let shrank = || {
            inline::direct_call_participant_shrank(
                funcs,
                &cx.post_inline_sizes,
                &cx.inline_baseline,
                cx.native.inline_cap,
            )
        };
        if !touched.is_empty() || cx.devirtualized || shrank() {
            let before: BTreeMap<usize, crate::badc_codegen::ir::BodyKey> =
                funcs.iter().map(|f| (f.ent_pc, f.body_key())).collect();
            cx.inline(funcs, false);
            let inlined: BTreeSet<usize> = funcs
                .iter()
                .filter(|f| before.get(&f.ent_pc) != Some(&f.body_key()))
                .map(|f| f.ent_pc)
                .collect();
            if !inlined.is_empty() {
                let vectors = cx.vector_slots();
                free_from_each(cx, funcs, |f| {
                    if !inlined.contains(&f.ent_pc) || f.has_seh() {
                        return Vec::new();
                    }
                    let promoted = promote(f, vectors);
                    passes::constfold::run_one(f);
                    promoted
                });
                passes::simplify_branches::run_with_const_data_on(
                    funcs,
                    cx.program,
                    &cx.param_ranges,
                    true,
                    |f| inlined.contains(&f.ent_pc),
                );
                has_constants.extend(inlined);
            }
        }
    }
    // What bounds a loop may be one of the constants.
    if cx.native.unroll_loops && !has_constants.is_empty() {
        expand_loops(cx, funcs, |f| has_constants.contains(&f.ent_pc));
    }
}
