//! Function inlining over the SSA tier.
//!
//! Runs under `-O` after `ssa_mem2reg`, so the candidate filter sees
//! the promoted form: dead cell loads / stores are gone and the
//! callee reads its parameters via `ParamRef`. Substitutes eligible
//! `Inst::Call` sites with the callee's body. A callee is eligible when:
//!
//! * caller and callee bodies remain in the same translation unit;
//! * callee's body emits at most `body_cap` instructions -- the
//!   `--inline-cap=N` knob (default 64) for a size-driven candidate, a
//!   multiple of it for one the source marked `inline` -- counted over
//!   the code the emit issues -- live values plus per-block branches,
//!   not the arena (`emitted_inst_count`), and including what the
//!   callee's own calls will splice into it (`inlined_inst_counts`),
//!   which is what a site pays;
//! * callee runs none of the `va_start` family, so a variadic one reads
//!   only its named parameters;
//! * callee returns: one declared `_Noreturn`, or whose body no path
//!   returns from, stays out of line unless the request is mandatory;
//! * callee's body contains no `TailExt` and no aggregate-returning
//!   nested call. A `LocalAddr` naming a frame slot is admitted only where the splice
//!   has somewhere to send it: a register-passed struct parameter's slot
//!   relocates into the caller's frame and the prefix copies the argument
//!   into it, the slot a return delivers through redirects to the
//!   caller's object, and the reloc path relocates a callee's own slots
//!   and frame-kept parameter cells into the caller's frame.
//!
//! A single-block callee whose frame slots need no relocation is
//! substituted in place: each callee `Inst` is rewritten into the caller's
//! value space, `ParamRef(i)` mapping to the i-th call argument, the
//! `Inst::Call` is removed, and the callee's `Return(v)` value replaces
//! every later reference to the call's `ValueId`. Any other callee goes
//! through `splice_sites`, which splits the caller's block at the call,
//! appends the callee's blocks after the caller's, relocates its frame
//! slots into the caller's frame and joins its returns; one rebuild of
//! the caller takes every site a round accepts.

use crate::c5::ir::CallOperands;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;
use hashbrown::{HashMap, HashSet};

use crate::c5::codegen::Abi;
use crate::c5::codegen::abi_classify::{AggClass, classify_aggregate};
use crate::c5::codegen::ssa::emit_common::ExternFnTarget;
use crate::c5::codegen::ssa::operands::for_each_operand;
use crate::c5::codegen::ssa::tape::Rebuild;
use crate::c5::diag::{Code, Level, Sink};
use crate::c5::ir::{
    AsmConstraint, BinOp, Block, BlockId, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind,
    Terminator, ValueId,
};
use crate::c5::simd;

/// Outer candidacy fixpoint cap: re-evaluating candidacy after each
/// substitution pass lets a helper that became a leaf inline on the
/// next round. A 3-level call chain reaches the bottom in 3 rounds, so
/// this bounds the chain depth that fully collapses.
const INLINE_FIXPOINT_ITERS: usize = 8;

/// Per-call-step cap on multi-block splices into one caller, bounding
/// expansion when a caller has many distinct multi-block call sites.
const MAX_MULTI_BLOCK_SPLICE_STEPS: usize = 64;

/// Multiple of the body-size cap a callee the source marked `inline` is
/// measured against. C99 6.7.4 makes the specifier a suggestion, so it
/// raises the bound rather than removing it: an unbounded marked body is
/// re-expanded at every site across the candidacy fixpoint, and a caller
/// absorbing a chain of them reaches several times the size gcc emits
/// from the same source. The two populations take separate bounds: a
/// single-function limit for a marked body and a lower automatic one for
/// a size-driven candidate. A mandatory (`always_inline`) request carries
/// no size bound.
const MARKED_CAP_FACTOR: usize = 2;

/// Body-size bound for `func`: `cap` for a size-driven candidate,
/// `MARKED_CAP_FACTOR` times it for one the source marked `inline`, and
/// none for a mandatory (`always_inline`) request.
fn body_cap(func: &FunctionSsa, cap: u32) -> usize {
    if func.is_always_inline {
        usize::MAX
    } else if func.is_inline {
        (cap as usize).saturating_mul(MARKED_CAP_FACTOR)
    } else {
        cap as usize
    }
}

/// Instructions splices may add to a caller before it stops absorbing
/// size-driven candidates. The per-callee body cap bounds each inlined
/// fragment, but across the candidacy fixpoint many small fragments
/// otherwise compound into a function that is large in both code and
/// stack frame. Once a caller has grown by this much only callees the
/// source explicitly marked `inline` are still inlined into it; a caller
/// that is large on its own still absorbs small helpers up to it.
const CALLER_INST_BUDGET: usize = 2048;

/// Body-size bound for a function only one call site reaches. Its
/// out-of-line copy is dead once that site is spliced, so the unit shrinks
/// by it; the bound limits how far a caller grows by absorbing such
/// callees.
const CALLED_ONCE_CAP: u32 = 512;

/// Body-size bound for a non-escaping internal function reached by 2..=4 call
/// sites that pass distinct compile-time constants to at least one parameter,
/// unlocking per-site specialization that out-of-line IPSCCP cannot perform.
const SPECIALIZED_CAP: u32 = 192;
const SPECIALIZED_MAX_SITES: usize = 4;

/// Local-slot count past which a *self-recursive* caller stops absorbing
/// size-driven candidates. A recursive frame is paid once per recursion
/// level, so inlining that inflates it multiplies stack use by the depth
/// and can overflow a small (firmware / kernel) stack. The threshold is
/// well above the frame a leaf helper contributes -- a recursion that
/// only inlines a swap / partition-sized body stays small and is
/// unaffected -- but far below the runaway growth an inline fixpoint can
/// otherwise reach. Each slot is 8 bytes, so this caps the inlined-frame
/// growth at 256 bytes.
const RECURSIVE_FRAME_SLOTS: i64 = 32;

/// Local-slot count (2 KiB) a caller's frame must exceed -- together with
/// `FRAME_GROWTH_FACTOR` times its pre-inline size -- before the round
/// offers it only candidates whose splice adds no frame slot. A pre-filter
/// on the candidate set; the per-splice bounds below decide each splice.
const CALLER_FRAME_SLOTS: i64 = 256;

/// Relative growth bound for the caller frame gate.
const FRAME_GROWTH_FACTOR: i64 = 4;

/// Local slots (one 4 KiB page, at 8 bytes per slot) splices may add to a
/// caller's frame to absorb size-driven callees. Each splice is charged
/// the slots it adds -- none when it reuses a shared region (see
/// `CallerRegions`) -- so a caller whose own frame is large still absorbs
/// helpers whose slots it already holds or that add little.
/// The `CALLER_FRAME_SLOTS` / `FRAME_GROWTH_FACTOR` pair is relative, so a
/// caller that already declares a large frame may still multiply it, and
/// neither bounds the frame itself; a frame that spans a page costs a
/// noticeable fraction of the smallest stacks a target runs on (16 KiB
/// for a kernel-mode thread), which is worth paying for a mandatory
/// (`always_inline`) request and not for a size-driven candidate.
///
/// Checked per splice rather than per round: a splice exposes the callee's
/// own call sites, so the sites a round will absorb cannot be counted
/// before it runs. The bound is on the slots the splice relocates -- the
/// allocator's spill and save regions sit outside it and are not
/// predictable here -- so a frame can still end slightly past a page.
/// What keeps that safe is the probing prologue, not this bound.
const CALLER_FRAME_ABS_SLOTS: i64 = 512;

/// gcc's `large-stack-frame` and `large-stack-frame-growth`: an optional
/// splice, a plain `inline` hint included, that takes the caller's frame
/// past both is refused.
#[derive(Clone, Copy)]
pub(crate) struct StackGrowth {
    /// Bytes.
    frame: i64,
    /// Percent over the caller's own frame.
    growth: i64,
}

/// The bounds of the optional splices: the body cap (`--inline-cap`) and
/// the stack growth; and whether slot coalescing repacks the caller's frame
/// by lifetime after the pass (`-O`), which decides where splices put their
/// locals ([`CallerRegions`]).
#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub(crate) cap: u32,
    pub(crate) stack: StackGrowth,
    pub(crate) repacked: bool,
    /// A callee marked `inline` stays a candidate past a caller's code
    /// budget. Unset, only an `always_inline` one does: a later run takes
    /// callees another pass shrank, which the source asked nothing of.
    pub(crate) marked_past_budget: bool,
}

impl StackGrowth {
    pub(crate) const DEFAULT: Self = Self {
        frame: 256,
        growth: 1000,
    };
    /// `-fconserve-stack`.
    pub(crate) const CONSERVE: Self = Self {
        frame: 100,
        growth: 400,
    };

    /// Whether a frame of `cells` exceeds both bounds over a caller whose
    /// own frame is `own` cells.
    fn exceeded(self, cells: i64, own: i64) -> bool {
        cells * 8 > self.frame && cells > own + own * self.growth / 100
    }
}

#[derive(Clone, Copy)]
enum RegionKey {
    Pool,
    Callee(usize),
}

/// Frame regions recorded for one caller, persisting across the candidacy
/// fixpoint: a splice places the callee's relocated locals (own slots plus
/// materialized parameter cells) into a recorded region instead of
/// appending a fresh one per call site, so N sites cost one region.
///
/// Where slot coalescing repacks the frame after the pass and may share its
/// storage (`slot_coalesce::shares_storage`), the records size the frame
/// budget alone and every splice appends slots of its own: a slot is one
/// object to `mem2reg` and `sroa`, so splices sharing it would each keep the
/// others' objects in memory whenever one escapes, and the repack shares
/// the storage of splices whose lifetimes are disjoint anyway.
///
/// A region may back at most one live activation: the spliced objects'
/// lifetimes end when the inlined body exits (C99 6.2.4p2), so a non-UB
/// access happens only from inside that splice's own blocks, and a second
/// activation can nest inside the first only when a later fixpoint round
/// splices a body into those blocks -- which requires an `Inst::Call`
/// there (`CallExt` / `CallIndirect` sites are never spliced). A call-free
/// body therefore never contains another splice and every call-free splice
/// shares the one `pool` region; a call-bearing callee can nest an
/// activation of itself only through a call cycle, so one off every cycle
/// (`call_graph_sccs`) reuses a single per-callee region across its
/// sites, and a cycle member appends per site.
/// Where a spliced body's relocated locals may live: the caller's region
/// records plus the two sets that force a fresh region per site -- callees
/// on a call cycle, and functions that can reach stack-pointer asm.
struct SlotPlacement<'a> {
    regions: &'a mut CallerRegions,
    cyclic: &'a BTreeSet<usize>,
    sp_tainted: &'a BTreeSet<usize>,
    /// The caller's frame before this pass spliced into it.
    orig_locals: i64,
    /// The cells of that frame its live instructions name.
    own_cells: i64,
    /// The stack-growth bounds of an optional splice.
    stack: StackGrowth,
    /// The component of each function on a call cycle.
    cycle_of: &'a BTreeMap<usize, usize>,
    /// Per component, the optional splices of its members the caller
    /// may still take.
    cycle_budget: &'a mut BTreeMap<usize, usize>,
    /// The widest vector one load or store moves: 32 bytes on x86-64.
    whole_vector: u32,
    /// Instructions the caller's optional splices may still add, when a
    /// run holds them to [`CALLER_INST_BUDGET`] splice by splice.
    room: Option<usize>,
}

impl SlotPlacement<'_> {
    /// Whether an optional splice of `callee` fits the caller's budget for
    /// its call cycle: as many splices as the caller made calls into the
    /// cycle before the pass, so a spliced member's own call back into
    /// the cycle stays a call and the recursion is never unrolled.
    fn cycle_open(&self, callee: usize) -> bool {
        self.cycle_of
            .get(&callee)
            .is_none_or(|c| self.cycle_budget.get(c).is_some_and(|&n| n > 0))
    }

    fn spend_cycle(&mut self, callee: usize) {
        if let Some(c) = self.cycle_of.get(&callee)
            && let Some(n) = self.cycle_budget.get_mut(c)
        {
            *n = n.saturating_sub(1);
        }
    }
}

#[derive(Default, Clone)]
struct CallerRegions {
    /// Shared region for call-free bodies: `(base, size)` slot-magnitude
    /// record occupying offsets `-(base + 1) ..= -(base + size)`.
    pool: Option<(i64, i64)>,
    /// One region per call-bearing off-cycle callee, keyed by ent_pc.
    per_callee: BTreeMap<usize, Option<(i64, i64)>>,
    /// Splices append slots of their own, the records describing the
    /// frame as shared regions would lay it out.
    fresh: bool,
    /// Cells the splices hold past that layout.
    appended: i64,
}

/// Which region record backs a splice of `callee` into the caller at
/// `caller_pc`, or `None` when the site must append its own. A cycle
/// member appends, and so does any splice whose caller or callee can come
/// to execute stack-pointer asm (`sp_asm_reachers`): a stack switch lets a
/// spliced activation stay live -- suspended mid-body on another stack --
/// while the caller proceeds to further sites, so no two sites may share.
/// An indirect call constrains neither set. The stack-pointer guard
/// covers asm the caller can come to execute on its own frame -- asm
/// acquired by inlining, which moves bodies along `Inst::Call` edges --
/// and an indirect call site is never spliced, so its target's asm can
/// never run on the caller's frame; at run time the target executes in a
/// frame of its own, as a `CallExt` target does. Nesting is not at issue
/// either: a splice site is always an `Inst::Call`, and re-entering the
/// caller through the pointer activates a fresh frame with fresh
/// regions. (A returns-twice target would fork one frame's control, but
/// accessing the setjmp family other than through its macro name is
/// undefined, C99 7.13.1.1p5.) Read by the splice and by the frame
/// budget, which charges an appending callee once per site.
/// `region_key` for the splice of `callee` at a site passing `call_args`
/// in `caller_insts`: a copy that may gain a direct call through the
/// devirt sweep must not share the pool (see `splice_may_gain_direct_call`).
fn splice_region_key(
    caller_pc: usize,
    callee: &FunctionSsa,
    cyclic: &BTreeSet<usize>,
    sp_tainted: &BTreeSet<usize>,
    call_args: &[ValueId],
    caller_insts: &[Inst],
) -> Option<RegionKey> {
    region_key(caller_pc, callee, cyclic, sp_tainted).map(|k| {
        if matches!(k, RegionKey::Pool)
            && splice_may_gain_direct_call(callee, call_args, caller_insts)
        {
            RegionKey::Callee(callee.ent_pc)
        } else {
            k
        }
    })
}

fn region_key(
    caller_pc: usize,
    callee: &FunctionSsa,
    cyclic: &BTreeSet<usize>,
    sp_tainted: &BTreeSet<usize>,
) -> Option<RegionKey> {
    let sp = sp_tainted.contains(&caller_pc) || sp_tainted.contains(&callee.ent_pc);
    if sp || cyclic.contains(&callee.ent_pc) {
        None
    } else if callee.over_aligned.is_empty()
        && !callee.insts.iter().any(|i| matches!(i, Inst::Call { .. }))
    {
        // A callee with over-aligned slots keeps a per-callee record even when
        // call-free: the pool overlays different callees' slots, and a slot
        // that is a region member for one callee and plain (or differently
        // sized) storage for another cannot share bytes.
        Some(RegionKey::Pool)
    } else {
        Some(RegionKey::Callee(callee.ent_pc))
    }
}

/// True when the spliced copy may contain a `CallIndirect` the devirt
/// sweep (`devirtualize_indirect_calls`) later turns into a direct
/// `Call`: its target is an `ImmCode` in the callee's own body, or a
/// parameter whose argument at this site defines one. Pool safety rests
/// on pool copies never holding an `Inst::Call` -- nothing is ever
/// spliced into them, so no activation nests -- so such a copy takes
/// the callee's own record instead (`region_key` callers downgrade).
/// Mirrors the sweep's one-level target match.
fn splice_may_gain_direct_call(
    callee: &FunctionSsa,
    call_args: &[ValueId],
    caller_insts: &[Inst],
) -> bool {
    callee.insts.iter().any(|i| {
        let Inst::CallIndirect { target, .. } = i else {
            return false;
        };
        match callee.insts.get(*target as usize) {
            Some(Inst::ImmCode(_)) => true,
            Some(Inst::ParamRef { idx, .. }) => call_args
                .get(*idx as usize)
                .and_then(|&a| caller_insts.get(a as usize))
                .is_some_and(|ai| matches!(ai, Inst::ImmCode(_))),
            _ => false,
        }
    })
}

impl CallerRegions {
    /// Slot-magnitude base for a splice needing `needed` slots given the
    /// caller's current locals count. Reuses the keyed record when it
    /// fits, grows it in place while it is still the top of the locals
    /// region, and otherwise opens a fresh region at the top (a stale
    /// record's sites keep their baked offsets). The caller then sets
    /// `locals = locals.max(base + needed)`; records never overlap each
    /// other or the caller's own slots because every record is carved at
    /// the top of the locals region current at its creation.
    /// Slots `place` adds to a frame of `locals` for the same request.
    fn growth(&self, key: Option<RegionKey>, needed: i64, locals: i64) -> i64 {
        let rec = match key {
            None => None,
            Some(RegionKey::Pool) => self.pool,
            Some(RegionKey::Callee(pc)) => self.per_callee.get(&pc).copied().flatten(),
        };
        match rec {
            Some((_, size)) if needed <= size => 0,
            Some((base, size)) if base + size == locals => needed - size,
            _ => needed,
        }
    }

    fn new(repacked: bool) -> Self {
        Self {
            fresh: repacked,
            ..Self::default()
        }
    }

    /// The caller's frame of `locals` cells as the records lay it out.
    fn pooled_locals(&self, locals: i64) -> i64 {
        locals - self.appended
    }

    /// Slot-magnitude base of the splice's `needed` slots in a frame of
    /// `locals`: the record's region, or fresh slots on top of the frame.
    fn place(&mut self, key: Option<RegionKey>, needed: i64, locals: i64) -> i64 {
        if !self.fresh || key.is_none() {
            return self.place_pooled(key, needed, locals);
        }
        let pooled = self.pooled_locals(locals);
        let grows = self.growth(key, needed, pooled);
        self.place_pooled(key, needed, pooled);
        self.appended += needed - grows;
        locals
    }

    fn place_pooled(&mut self, key: Option<RegionKey>, needed: i64, locals: i64) -> i64 {
        let rec: &mut Option<(i64, i64)> = match key {
            None => return locals,
            Some(RegionKey::Pool) => &mut self.pool,
            Some(RegionKey::Callee(pc)) => self.per_callee.entry(pc).or_default(),
        };
        match rec {
            Some((base, size)) if needed <= *size => *base,
            Some((base, size)) if *base + *size == locals => {
                *size = needed;
                *base
            }
            _ => {
                *rec = Some((locals, needed));
                locals
            }
        }
    }
}

/// Strongly connected components of the unit's `Inst::Call` graph.
/// Inlining replaces a call with the callee's own calls -- all existing
/// edges of the callee -- so the graph's transitive closure never grows
/// and a decomposition taken on the pre-inline bodies stays sound for
/// the whole fixpoint. Iterative Tarjan.
struct CallGraphSccs {
    /// Component id per `funcs` index, in Tarjan completion order: an
    /// edge leaving a component always reaches a lower id, so ascending
    /// id order visits callees before callers.
    comp: Vec<usize>,
    /// ent_pc of every function on a call cycle (a non-singleton
    /// component or a self edge).
    cyclic: BTreeSet<usize>,
}

fn call_graph_sccs(funcs: &[FunctionSsa]) -> CallGraphSccs {
    let n = funcs.len();
    let idx_of: HashMap<usize, usize> = funcs
        .iter()
        .enumerate()
        .map(|(i, f)| (f.ent_pc, i))
        .collect();
    let succ: Vec<Vec<usize>> = crate::c5::codegen::ssa::parallel::map_slice(funcs, |f| {
        let mut out: Vec<usize> = f
            .insts
            .iter()
            .filter_map(|i| match i {
                Inst::Call { target_pc, .. } => idx_of.get(target_pc).copied(),
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    });
    let mut index = vec![usize::MAX; n];
    let mut low = vec![0usize; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    let mut next_index = 0usize;
    let mut comp = vec![usize::MAX; n];
    let mut next_comp = 0usize;
    let mut members = BTreeSet::new();
    for root in 0..n {
        if index[root] != usize::MAX {
            continue;
        }
        let mut work: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some((v, ci)) = work.pop() {
            if ci == 0 {
                index[v] = next_index;
                low[v] = next_index;
                next_index += 1;
                stack.push(v);
                on_stack[v] = true;
            }
            let mut resumed = false;
            let mut i = ci;
            while let Some(&w) = succ[v].get(i) {
                i += 1;
                if index[w] == usize::MAX {
                    work.push((v, i));
                    work.push((w, 0));
                    resumed = true;
                    break;
                }
                if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
            }
            if resumed {
                continue;
            }
            if low[v] == index[v] {
                let mut scc: Vec<usize> = Vec::new();
                loop {
                    let w = stack.pop().unwrap();
                    on_stack[w] = false;
                    scc.push(w);
                    if w == v {
                        break;
                    }
                }
                let cyclic_scc = scc.len() > 1 || succ[v].contains(&v);
                for m in scc {
                    comp[m] = next_comp;
                    if cyclic_scc {
                        members.insert(funcs[m].ent_pc);
                    }
                }
                next_comp += 1;
            }
            if let Some(&(p, _)) = work.last() {
                low[p] = low[p].min(low[v]);
            }
        }
    }
    CallGraphSccs {
        comp,
        cyclic: members,
    }
}

/// Rewrite each `Inst::CallIndirect` whose target value is an
/// `Inst::ImmCode` of a function defined in this unit into the direct
/// `Inst::Call`, keeping the argument list and return metadata; the
/// emit then issues a direct call and the site becomes an inline
/// candidate on the next candidacy round. Inlining a higher-order
/// wrapper is what produces these pairs: the callee's `ImmCode`
/// argument lands next to the wrapper's `CallIndirect`.
///
/// A site is skipped when the rewrite could change behavior or an
/// invariant this run relies on:
///
/// * the `ImmCode` payload names no function of this unit (an
///   undefined callee's placeholder ent_pc), or it carries an
///   `extern_imm_code_refs` entry whose symbol `code_syms` does not
///   resolve to that same ent_pc -- the walker records the entry for
///   any symbol whose value was 0, which is a defined function at
///   ent_pc 0 as often as an unresolved reference, and only the
///   symbol table tells them apart;
/// * the pointer's declared variadic-ness disagrees with the callee's
///   (`is_variadic` drives the direct call's argument placement);
/// * the target can reach stack-pointer asm (`sp_asm_reachers`
///   propagates over direct edges only, so an admitted edge must not
///   lead there);
/// * the edge would close a direct-call cycle (`call_graph_sccs`
///   likewise assumes the direct graph gains no cycle mid-run);
/// * the target reaches a callee with a shared region record in this
///   caller (`CallerRegions::per_callee`). The record's sharing rests
///   on same-callee copies never nesting, and every copy enclosing
///   this site carries such a record if it holds any slots; inlining
///   the devirtualized call could otherwise re-splice an enclosing
///   copy's callee inside itself, re-activating its record's slots.
///
/// The `ImmCode` keeps its definition; with no use left it is
/// dead-pure and the emit drops it.
fn devirt_succ_row(f: &FunctionSsa, idx_of: &HashMap<usize, usize>) -> Vec<usize> {
    let mut out: Vec<usize> = f
        .insts
        .iter()
        .filter_map(|i| match i {
            Inst::Call { target_pc, .. } => idx_of.get(target_pc).copied(),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[allow(clippy::too_many_arguments)]
fn devirtualize_indirect_calls(
    funcs: &mut [FunctionSsa],
    sp_tainted: &BTreeSet<usize>,
    regions: &[Option<CallerRegions>],
    code_syms: &BTreeMap<u32, usize>,
    extern_fns: &BTreeMap<usize, ExternFnTarget>,
    only_funcs: Option<&[usize]>,
    shared_idx_of: Option<&HashMap<usize, usize>>,
    shared_succ: Option<&mut Option<Vec<Vec<usize>>>>,
) -> Vec<usize> {
    // Fast pre-scan: skip building the global call-graph maps when no candidate
    // function contains a `CallIndirect` targeting an `ImmCode`.
    let has_imm_code_indirect = |f: &FunctionSsa| {
        f.insts.iter().any(|inst| {
            matches!(
                inst,
                Inst::CallIndirect { target, .. }
                    if matches!(f.insts.get(*target as usize), Some(Inst::ImmCode(_)))
            )
        })
    };
    let mut cand_funcs: Vec<usize> = Vec::new();
    match only_funcs {
        Some(list) => {
            for &fi in list {
                if has_imm_code_indirect(&funcs[fi]) {
                    cand_funcs.push(fi);
                }
            }
        }
        None => {
            for (fi, f) in funcs.iter().enumerate() {
                if has_imm_code_indirect(f) {
                    cand_funcs.push(fi);
                }
            }
        }
    }
    if cand_funcs.is_empty() {
        return Vec::new();
    }
    let owned_idx_of;
    let idx_of: &HashMap<usize, usize> = match shared_idx_of {
        Some(m) => m,
        None => {
            owned_idx_of = funcs
                .iter()
                .enumerate()
                .map(|(i, f)| (f.ent_pc, i))
                .collect();
            &owned_idx_of
        }
    };
    // Direct-call adjacency by function index, built lazily on first in-unit
    // target and extended as rewrites land.
    let mut local_succ_opt: Option<Vec<Vec<usize>>> = None;
    let succ_slot: &mut Option<Vec<Vec<usize>>> = match shared_succ {
        Some(slot) => slot,
        None => &mut local_succ_opt,
    };
    let reach_set = |succ: &[Vec<usize>], from: usize| -> Vec<bool> {
        let mut seen = vec![false; succ.len()];
        let mut work = vec![from];
        while let Some(v) = work.pop() {
            if core::mem::replace(&mut seen[v], true) {
                continue;
            }
            work.extend(succ[v].iter().copied().filter(|&w| !seen[w]));
        }
        seen
    };
    let mut changed: Vec<usize> = Vec::new();
    for fi in cand_funcs {
        let ref_sym: BTreeMap<u32, u32> = funcs[fi].extern_imm_code_refs.iter().copied().collect();
        let recorded: Vec<usize> = regions
            .get(fi)
            .and_then(Option::as_ref)
            .map(|r| {
                r.per_callee
                    .keys()
                    .filter_map(|pc| idx_of.get(pc).copied())
                    .collect()
            })
            .unwrap_or_default();
        // `(call inst, target ent_pc, callee index)`; the index is
        // `None` for an imported target, which adds no in-unit edge.
        let mut rewrites: Vec<(usize, usize, Option<usize>)> = Vec::new();
        for (ci, inst) in funcs[fi].insts.iter().enumerate() {
            let Inst::CallIndirect {
                target,
                callee_variadic,
                call,
                ..
            } = inst
            else {
                continue;
            };
            let CallOperands { callee_conv, .. } = &**call;
            let Some(Inst::ImmCode(k)) = funcs[fi].insts.get(*target as usize) else {
                continue;
            };
            // A target this unit does not define: the import's own
            // prototype decides the placement, and its body is not here,
            // so no cycle or region record constrains the edge. The
            // direct call takes the placeholder ent_pc, the form the
            // walker emits for a call to a declared function.
            let Some(&ki) = idx_of.get(k) else {
                let Some(ext) = extern_fns.get(k) else {
                    continue;
                };
                if let Some(sym) = ref_sym.get(target)
                    && ext.sym != Some(*sym)
                {
                    continue;
                }
                if ext.is_variadic != *callee_variadic || ext.conv != *callee_conv {
                    continue;
                }
                rewrites.push((ci, *k, None));
                continue;
            };
            if let Some(sym) = ref_sym.get(target)
                && code_syms.get(sym) != Some(k)
            {
                continue;
            }
            // The pointer's declared prototype has to be the callee's:
            // the direct call the rewrite produces marshals per the
            // definition's variadic-ness and calling convention, so a
            // pointer that disagrees with either would change the call.
            if funcs[ki].is_variadic != *callee_variadic
                || funcs[ki].conv != *callee_conv
                || sp_tainted.contains(k)
            {
                continue;
            }
            let succ = succ_slot.get_or_insert_with(|| {
                crate::c5::codegen::ssa::parallel::map_slice_weighted(
                    funcs,
                    |f| f.insts.len(),
                    |f| devirt_succ_row(f, idx_of),
                )
            });
            let reach = reach_set(succ, ki);
            if reach[fi] || recorded.iter().any(|&r| reach[r]) {
                continue;
            }
            rewrites.push((ci, funcs[ki].ent_pc, Some(ki)));
        }
        for (ci, target_pc, ki) in rewrites {
            let taken = core::mem::replace(&mut funcs[fi].insts[ci], Inst::Imm(0));
            let Inst::CallIndirect { call, .. } = taken else {
                unreachable!("collected above");
            };
            funcs[fi].insts[ci] = Inst::Call { target_pc, call };
            if let Some(ki) = ki
                && let Some(succ) = succ_slot.as_mut()
                && !succ[fi].contains(&ki)
            {
                succ[fi].push(ki);
            }
            if changed.last() != Some(&fi) {
                changed.push(fi);
            }
        }
    }
    changed
}

/// Whether `addr`'s defining instruction is `LocalAddr(slot)`.
fn addr_is_slot(func: &FunctionSsa, addr: ValueId, slot: i64) -> bool {
    slot_base_offset(func, addr, slot).is_some()
}

/// The byte offset from `slot`'s base that `addr` names, when `addr` is
/// `LocalAddr(slot)` plus constants. A second-eightbyte store of a
/// two-register return reaches the candidate filter in that unfolded form,
/// so the result-slot writes must be recognized through it.
fn slot_base_offset(func: &FunctionSsa, addr: ValueId, slot: i64) -> Option<i64> {
    let (base, off) = super::byteload::resolve_base_offset(func, addr, 0);
    matches!(func.insts.get(base as usize), Some(Inst::LocalAddr(s)) if *s == slot).then_some(off)
}

/// The c5 out-pointer return epilogue: the caller passes the address of
/// its result object as the hidden first argument, and `return s;` copies
/// the whole object into it and returns the pointer (`walk_stmt`'s
/// `returns_struct` path). Splicing keeps the copy's source and its
/// destination in the same frame, so the redirect below sends the body's
/// result slot straight to the hidden argument and drops the copy --
/// exactly what the host-ABI aggregate return does with the call site's
/// return slot.
struct OutPtrReturn {
    /// Callee frame slot holding the returned object.
    slot: i64,
    /// Object size in bytes; bounds every write the redirect reproduces.
    size: i64,
    /// The whole-object copy the redirect makes a self-copy.
    copy: ValueId,
}

/// Recognize [`OutPtrReturn`] in a single-block callee. The declared
/// return type must be a by-value structure the host-ABI classification
/// left on this convention, which is what makes the destination the call
/// site's own result temporary: every such site is the walker's, and it
/// reserves a fresh object per call. Declines unless the hidden
/// out-pointer is read exactly once, by the trailing copy that is the
/// block's last instruction -- any other read could observe the object
/// before the redirected writes complete, and a write after the copy
/// would be lost.
fn out_ptr_return(c: &FunctionSsa) -> Option<OutPtrReturn> {
    use crate::c5::compiler::types::{is_struct_ty, struct_ptr_depth};
    if c.ret_agg.is_some() || c.blocks.len() != 1 {
        return None;
    }
    if !c
        .ret_type_tag
        .is_some_and(|t| is_struct_ty(t) && struct_ptr_depth(t) == 0)
    {
        return None;
    }
    let block = &c.blocks[0];
    let Terminator::Return(Some(rv)) = block.terminator else {
        return None;
    };
    if !matches!(
        c.insts.get(rv as usize),
        Some(Inst::LoadLocal {
            off: 2,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false
        })
    ) {
        return None;
    }
    let copy = block
        .inst_range
        .clone()
        .rev()
        .find(|&i| !c.insts[i as usize].is_lifetime_marker())?;
    let Some(Inst::Mcpy { dst, src, size, .. }) = c.insts.get(copy as usize) else {
        return None;
    };
    if *dst != rv || *size <= 0 {
        return None;
    }
    let slot = match c.insts.get(*src as usize) {
        Some(Inst::LocalAddr(s)) if *s < 0 => *s,
        _ => return None,
    };
    // The cell itself must stay the caller's address for the whole body,
    // and the copy must be the only consumer of the value read out of it.
    let mut ok = true;
    for pc in block.inst_range.clone() {
        if pc == copy {
            continue;
        }
        match &c.insts[pc as usize] {
            Inst::StoreLocal { off: 2, .. } | Inst::LocalAddr(2) => ok = false,
            other => for_each_operand(other, |v| {
                if v == rv {
                    ok = false;
                }
            }),
        }
    }
    ok.then_some(OutPtrReturn {
        slot,
        size: *size,
        copy,
    })
}

/// The instruction's kind, without the operand dump its `Debug` carries.
/// A reason is a bucket; value ids and pcs would make every site its own.
fn inst_kind(inst: &Inst) -> alloc::string::String {
    let text = alloc::format!("{inst:?}");
    let end = text
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(text.len());
    text[..end].into()
}

/// Whether a body runs any of the `va_start` family, the only names C99
/// gives a variadic function for the arguments past its named
/// parameters. `va_end` and `va_copy` count as well: both take a
/// `va_list` a `va_start` in the same body produced.
fn reads_variadic_tail(func: &FunctionSsa) -> bool {
    use crate::c5::op::Intrinsic;
    func.insts.iter().any(|i| {
        matches!(i, Inst::Intrinsic { kind, .. }
        if matches!(
            Intrinsic::from_i64(*kind),
            Some(Intrinsic::VaStart | Intrinsic::VaArg | Intrinsic::VaEnd | Intrinsic::VaCopy)
        ))
    })
}

/// `inst.is_inline_candidate(cap)`-style predicate. See module docs.
fn is_inline_candidate(
    func: &FunctionSsa,
    cap: u32,
    abi: Abi,
    reason_out: Option<&mut alloc::string::String>,
) -> bool {
    candidacy(func, cap, abi, reason_out, false)
}

/// The gates [`candidacy`] applies to `func`'s declaration and shape: its
/// attributes, the aggregates and the returns the splice has to reproduce,
/// and its size against `cap`. The first gate that refuses says why and
/// gives `None`; else the host-ABI aggregates the splice reproduces.
fn shape_admits(
    func: &FunctionSsa,
    cap: u32,
    abi: Abi,
    into_itself: bool,
    say: &mut dyn FnMut(core::fmt::Arguments),
) -> Option<BTreeSet<u32>> {
    // `noinline` keeps a body out of line, which the GNU C documentation of
    // `__builtin_return_address` relies on. Checked before every other gate
    // so the request holds whatever the body's shape.
    if func.is_noinline {
        say(format_args!("noinline"));
        return None;
    }
    // A variadic callee names its argument tail only through the
    // `va_start` family (C99 7.15): the intrinsics walk the callee's own
    // incoming-argument area, which the splice does not reproduce. A body
    // that runs none of them reads only its named parameters, which
    // resolve to the call's arguments exactly as a fixed prototype's do.
    // The surplus arguments are evaluated by the caller either way, so
    // dropping the call keeps their side effects.
    if func.is_variadic && reads_variadic_tail(func) {
        say(format_args!("variadic body reads its argument tail"));
        return None;
    }
    // A naked function's body is raw asm implementing its own calling
    // convention -- prologue, stack management, and the return / control
    // transfer (a `ret` or a stack-switching `jmp`). Splicing that asm into
    // a caller discards the contract: the inlined `ret` transfers control
    // away from the caller and the stack manipulation corrupts the caller's
    // frame. A naked function is never an inline candidate.
    if func.is_naked {
        say(format_args!("naked function"));
        return None;
    }
    // TODO: SVE values across the splice: the call's result is a `RetPart`
    // of z0 or p0, and a parameter passed by reference is a copy's address.
    if func.sve_pcs.is_some() {
        say(format_args!("SVE procedure call standard"));
        return None;
    }
    // A weak definition is replaceable: the linker binds every reference to
    // a strong definition of the same name when one exists in another
    // object, so the body visible here need not be the one that runs.
    // Splicing it in would commit the caller to this unit's copy.
    if func.is_weak {
        say(format_args!("weak definition"));
        return None;
    }
    // A self-recursive callee stays out of line: splicing it does not
    // remove the recursion -- the recursive calls come along -- so
    // inlining only unrolls the call tree one level per candidacy-fixpoint
    // round, unbounded code growth for no call elimination.
    if !into_itself
        && func
            .insts
            .iter()
            .any(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == func.ent_pc))
    {
        say(format_args!("self-recursive"));
        return None;
    }
    // A body calling a returns-twice function (setjmp family / vfork)
    // stays out of line: splicing it would silently drop the caller's
    // no-slot-share discipline (`FunctionSsa::has_returns_twice_call`).
    if func.has_returns_twice_call {
        say(format_args!("calls a returns-twice function"));
        return None;
    }
    // Host-ABI aggregates the splice itself has to reproduce: the callee's
    // by-value parameters, whose frame copy the prefix re-emits from the
    // caller's argument, and its return, which the splice delivers into the
    // caller's return slot. `agg_descs` also holds the layouts a nested
    // call's `arg_aggs` names; those are marshalled by the per-arch call
    // plan exactly as they would be out of line, so their class is not
    // this pass's concern.
    let spliced_aggs: BTreeSet<u32> = func
        .param_aggs
        .iter()
        .flatten()
        .copied()
        .chain(func.ret_agg)
        .collect();
    // A by-value parameter arrives as a single argument value whatever its
    // ABI class: the SSA `Inst::Call` carries one arg per struct parameter,
    // the address of the caller's object, and the marshalling into
    // registers or the outgoing-args area happens below this tier. The
    // splice drops the call and copies the descriptor's bytes from that
    // address into the relocated parameter cell the body's
    // `LocalAddr(slot)` reads, which is what the prologue does out of line
    // for every class. So the parameter side gates on nothing but the
    // descriptor being present.
    for &i in func.param_aggs.iter().flatten() {
        if func.agg_descs.get(i as usize).is_none() {
            say(format_args!("aggregate descriptor {i} out of range"));
            return None;
        }
    }
    // A by-value aggregate parameter's cell is filled by the prologue from
    // the incoming argument. The splice reproduces that copy into the
    // relocated cell, which needs the cell to sit inside the callee's own
    // local range the splice relocates.
    for (i, _) in func
        .param_aggs
        .iter()
        .enumerate()
        .filter(|(_, a)| a.is_some())
    {
        let s = func.param_local_slots.get(i).copied().unwrap_or(0);
        if s != 0 && !(s < 0 && -s <= func.locals) {
            say(format_args!(
                "by-value aggregate parameter cell outside the relocatable frame"
            ));
            return None;
        }
    }
    // A return is delivered in the return registers of its class --
    // integer, SSE or vector, loaded by the epilogue from the returned
    // address and stored by the call site into its return slot -- or
    // through the caller-supplied indirect-result pointer. Every class
    // names the caller's return slot, which the splice writes directly:
    // by redirecting the callee's result slot to it (flat path) or by the
    // postfix per-field copy (reloc path). Only a descriptor the ABI
    // classes as neither is out.
    if let Some(i) = func.ret_agg {
        let Some(d) = func.agg_descs.get(i as usize) else {
            say(format_args!("aggregate descriptor {i} out of range"));
            return None;
        };
        let class = classify_aggregate(d, abi, true);
        let reproducible = matches!(class, AggClass::ReturnIndirect)
            || matches!(class, AggClass::Regs(ref regs) if !regs.is_empty());
        if !reproducible {
            say(format_args!(
                "aggregate return neither in registers nor indirect"
            ));
            return None;
        }
    }
    // A static initializer holding one of the callee's label addresses
    // names a single code location, so that label's block has to stay in
    // the out-of-line body the data slot relocates against.
    if !func.label_data_relocs.is_empty() {
        say(format_args!("label address in static data"));
        return None;
    }
    // A single `Return` block rewrites to `Jmp(postfix)`; multiple route
    // through a synthetic join block whose phi merges the per-return
    // values into the call result. Both need the multi-block splice
    // (`splice_sites`); the flat aggregate splice handles one
    // Return only. `JumpTable` and `AsmGoto` ride the same path: each
    // names its successors in a `jump_tables` row, which the splice
    // clones with the callee's block ids shifted into the caller and the
    // row index shifted past the caller's own rows, and a `JumpTable`'s
    // index operand remaps like any other. `GotoIndirect` stays out of
    // line: its successor set is the `BlockAddr` computed-goto list,
    // which is not remapped here.
    let mut return_blocks = 0usize;
    for blk in &func.blocks {
        match blk.terminator {
            Terminator::Return(_) => return_blocks += 1,
            Terminator::TailExt(_) => {
                say(format_args!("TailExt terminator"));
                return None;
            }
            Terminator::GotoIndirect { .. } => {
                say(format_args!("GotoIndirect terminator"));
                return None;
            }
            Terminator::JumpTable { .. } | Terminator::AsmGoto { .. } => {}
            // A block sealed after a `_Noreturn` call is not a return:
            // control never reaches its end, so the splice needs no
            // postfix merge for it. The multi-block splice preserves it
            // as-is (it has no successor and no block-id operands).
            Terminator::Unreachable => {}
            Terminator::Jmp(_) | Terminator::Bz { .. } | Terminator::Bnz { .. } => {}
        }
    }
    // A call to a function that never returns ends the path it is on.
    // That path is predicted cold and the call is kept: the body would
    // grow the caller for nothing on the paths that return, and the
    // annotations that describe it name the out-of-line function. Held out
    // of line for a callee declared `_Noreturn` (C11 6.7.4) and for one no
    // path returns from -- every exit traps or calls a `_Noreturn`
    // function -- unless the request is mandatory.
    if (func.is_noreturn || return_blocks == 0) && !func.is_always_inline {
        say(format_args!("never returns"));
        return None;
    }
    // A mandatory request for a body no path returns from splices it
    // as-is, leaving the site's continuation unreachable. It has no value
    // to merge into the call's result, so a void callee only.
    let void = (func.ret_type_tag).is_some_and(crate::c5::compiler::types::is_void_ty);
    if return_blocks == 0 && !void {
        say(format_args!("no Return block"));
        return None;
    }
    // Multiple returns merge through the postfix join phi. An aggregate
    // return joins its per-return result addresses the same way -- the
    // postfix copy then reads the merged address. A `float` or `double`
    // joins in the FP file, so each returned value must be one it holds:
    // a floating result or a constant; a `long double` stays out. A flat
    // (single-block) callee has one Return by construction.
    if return_blocks > 1 && func.ret_is_fp && fp_join_kind(func).is_none() {
        say(format_args!("{return_blocks} FP Return blocks (need 1)"));
        return None;
    }
    // The body-size bound `body_cap` selects for this function; the
    // other shape constraints apply whichever it is. Arena length plus
    // block count is the cheap upper bound on `emitted_inst_count`, so a
    // body that fits under it needs no count.
    let bound = body_cap(func, cap);
    if func.insts.len() + func.blocks.len() > bound {
        let n = emitted_after_cleanup(func, bound);
        if n > bound {
            say(format_args!("{n} insts > cap {bound}"));
            return None;
        }
    }
    Some(spliced_aggs)
}

/// [`is_inline_candidate`], with the self-recursion gate waived when
/// `into_itself`: the splice of [`inline_self`] bounds the depth itself.
fn candidacy(
    func: &FunctionSsa,
    cap: u32,
    abi: Abi,
    mut reason_out: Option<&mut alloc::string::String>,
    into_itself: bool,
) -> bool {
    #[cfg(feature = "codegen_test")]
    let trace = std::env::var("BADC_LOG_INLINE").is_ok();
    // Record the rejection reason both to the optional caller sink (the
    // always_inline warning) and, under `codegen_test`, to the trace log.
    // `format_args!` leaves the message unbuilt on the hot path where no
    // sink is set and tracing is off.
    let mut say = |args: core::fmt::Arguments| {
        #[cfg(feature = "codegen_test")]
        if trace {
            eprintln!(
                "[inline] reject {n} (ent_pc={pc}): {r}",
                n = func.name,
                pc = func.ent_pc,
                r = args
            );
        }
        if let Some(out) = reason_out.as_mut() {
            use core::fmt::Write;
            out.clear();
            let _ = write!(out, "{args}");
        }
    };

    let Some(spliced_aggs) = shape_admits(func, cap, abi, into_itself, &mut say) else {
        return false;
    };
    // Walker emits dead `LoadLocal { off >= 2 }` cells alongside the
    // matching `ParamRef`; the cells carry no live value into the
    // body. The inliner drops them at splice time. A live LoadLocal
    // (its result feeds a downstream operand) would lose data after
    // the drop, so build a use mask first and reject the function if
    // any allowed-but-dropped inst is actually live. A parameter cell
    // kept in the frame -- spilled or materialized -- instead
    // relocates into a caller slot, so its live accesses are
    // admissible.
    let used = value_use_mask(func);
    let spilled = spilled_param_cells(func);
    // Parameter cells the splice reads straight from the call-site
    // argument (a parameter past the ABI's argument registers).
    let forwarded = forwarded_param_cells(func, &used);
    // Cells the reloc splice gives caller frame slots: spilled ones the
    // body reads back, plus the unspilled ones it materializes with a
    // synthesized initializing store.
    let materialized = materialized_param_cells(func, &used);
    let relocated_cells = relocated_param_cells(func, &used, &materialized);
    // Frame slots holding a register-passed struct parameter's bytes. A
    // body `LocalAddr` of one of these names the relocated cell the splice
    // copies the argument into; any other `LocalAddr` names a caller frame
    // slot that does not exist after inlining.
    let param_agg_slots: BTreeSet<i64> = func
        .param_aggs
        .iter()
        .enumerate()
        .filter(|(_, a)| a.is_some())
        .filter_map(|(i, _)| func.param_local_slots.get(i).copied())
        .filter(|&s| s != 0)
        .collect();
    // A callee's own local slots are relocated into the caller's frame by
    // `splice_sites`, which `inline_caller` runs for every multi-block
    // callee and for the single-block callees `needs_reloc_splice` names.
    // The reloc path is what lets an asm output write through an own local
    // (the output's `LocalAddr(<0)` and the read-back `LoadLocal(<0)`
    // relocate into the caller frame), what gives an address-taken own
    // local a caller slot, and what carries an aggregate across blocks: an
    // aggregate return is copied field by field from the returned address
    // into the caller's return slot, and a struct-parameter slot is filled
    // from the caller's argument. Every other single-block callee takes
    // the flat path and keeps its strict gates.
    let reloc = func.blocks.len() > 1 || needs_reloc_splice(func, &used);
    // On the flat path an aggregate return rides the one slot
    // `flat_result_slot` names, redirected to the caller's return slot; a
    // body returning anything else takes the reloc path
    // (`needs_reloc_splice`). That path has no result slot: it copies from
    // whatever address each `Return` carries, so it only rejects a
    // value-less aggregate Return.
    let result_slot: Option<i64> = if func.ret_agg.is_some() && !reloc {
        flat_result_slot(func)
    } else {
        None
    };
    // The by-address return convention's result slot takes the same
    // redirect, sending the body's writes to the caller's object rather
    // than to a slot of its own.
    let out_ptr = if reloc { None } else { out_ptr_return(func) };
    // The per-field copy reads the returned address, so every aggregate
    // Return must carry one. A prologue-spilled struct-parameter slot
    // would take both the spill's relocation and the prefix copy into the
    // same cell; reject the overlap.
    if reloc {
        if func.ret_agg.is_some()
            && func
                .blocks
                .iter()
                .any(|b| matches!(b.terminator, Terminator::Return(None)))
        {
            say(format_args!("aggregate return without a value"));
            return false;
        }
        if param_agg_slots.iter().any(|s| spilled.contains(s)) {
            say(format_args!("struct-parameter slot with a prologue spill"));
            return false;
        }
    }
    // Every write into the result slot must stay within its bounds: the
    // splice reproduces each result-slot store against the caller's return
    // slot, so a store past the slot would corrupt the caller's frame.
    // Bytes the body leaves unwritten (a union's inactive members, struct
    // padding) take unspecified values (C99 6.2.6.1p6-7); the non-inlined
    // return register leaves them unspecified too, so they need not match
    // and full coverage is not required.
    let redirected = match (result_slot, &out_ptr) {
        (Some(rs), _) => Some((
            rs,
            func.agg_descs[func.ret_agg.unwrap() as usize].size as i64,
        )),
        (None, Some(o)) => Some((o.slot, o.size)),
        (None, None) => None,
    };
    let redirect_slot = redirected.map(|(s, _)| s);
    if let Some((rs, agg_size)) = redirected {
        for inst in &func.insts {
            // Each store as (address, displacement, width); a SIMD
            // instruction performs up to two.
            let mut stores: [Option<(ValueId, i64, i64)>; 2] = [None; 2];
            match inst {
                Inst::Store {
                    addr, disp, kind, ..
                } => stores[0] = Some((*addr, *disp as i64, i64::from(kind.object_bytes()))),
                Inst::Mcpy { dst, size, .. } | Inst::Mzero { dst, size, .. } => {
                    stores[0] = Some((*dst, 0, *size))
                }
                Inst::Simd { op, args, .. } => {
                    for (k, (i, width)) in simd::get(*op).stores().enumerate() {
                        stores[k] = args.get(i).map(|&a| (a, 0, width as i64));
                    }
                }
                _ => {}
            }
            for (addr, disp, width) in stores.into_iter().flatten() {
                if let Some(base) = slot_base_offset(func, addr, rs)
                    && (base + disp < 0 || base + disp + width > agg_size)
                {
                    say(format_args!("aggregate return slot write out of bounds"));
                    return false;
                }
            }
        }
    }
    let in_block = in_block_mask(func);
    for (idx, inst) in func.insts.iter().enumerate() {
        if !in_block[idx] {
            continue;
        }
        match inst {
            Inst::Imm(_)
            | Inst::Undef
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::ParamRef { .. }
            | Inst::AllocaInit(_)
            // A lifetime marker moves with its object or goes with a
            // redirected slot, so it constrains nothing.
            | Inst::LifetimeEnd(_)
            | Inst::Binop { .. }
            | Inst::BinopI { .. }
            | Inst::Extend { .. }
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::Neg(_)
            | Inst::Fneg(_)
            | Inst::Fma { .. }
            | Inst::MulAdd { .. }
            | Inst::ShiftOp { .. }
            | Inst::BitField { .. }
            | Inst::Udiv128 { .. }
            | Inst::FpCast { .. }
            | Inst::Load { .. }
            | Inst::LoadIndexed { .. }
            | Inst::AtomicLoad { .. }
            // Travels with its statement, admitted below on the reloc path.
            | Inst::SimdVal { .. }
            | Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. }
            | Inst::VecExtract { .. }
            | Inst::Select { .. }
            | Inst::AsmOut { .. } => {}
            Inst::LocalAddr(s) => {
                // On the reloc path the splice relocates a callee's own local
                // slot (negative) and a frame-kept parameter cell -- spilled
                // (its prologue spill initializes the relocated slot) or
                // materialized (the splice synthesizes that store from the
                // argument) -- into the caller's frame, and redirects a
                // struct-parameter slot to the caller's argument address; the
                // remaining cells (past the parameters, FP, the reserved
                // cells) have no reproducible initialization. On the flat
                // path only a struct-parameter slot or the return's result
                // slot (redirected to the caller's object) is admissible.
                if reloc {
                    if *s >= 0 && !relocated_cells.contains(s) && !param_agg_slots.contains(s) {
                        say(format_args!(
                            "LocalAddr of non-relocated parameter cell {s}"
                        ));
                        return false;
                    }
                } else if !param_agg_slots.contains(s) && Some(*s) != redirect_slot {
                    say(format_args!("LocalAddr of non-parameter slot {s}"));
                    return false;
                }
            }
            Inst::Store { addr, .. } => {
                // With no aggregate parameter or return, a store either
                // addresses a callee frame slot -- whose `LocalAddr` the arm
                // above already rejects (no caller equivalent) -- or writes
                // through a pointer value the splice reproduces by remapping
                // the address operand (`rewrite_callee_inst`). A store that
                // reaches a by-value parameter's frame copy is what makes
                // `needs_param_agg_copy` true, so the reloc splice relocates
                // that cell and fills it from the argument: the write lands
                // in the callee's own copy. The flat path keeps the strict
                // result-slot gate (the redirect to the caller's return slot
                // is its only reproducible write).
                if !spliced_aggs.is_empty()
                    && !reloc
                    && (redirect_slot.is_none()
                        || !addr_is_slot(func, *addr, redirect_slot.unwrap()))
                {
                    say(format_args!("store outside the aggregate return slot"));
                    return false;
                }
            }
            // An atomic writes through its address operand as a store does,
            // a 16-byte compare-and-exchange through `expected` too, and the
            // splice reproduces either by remapping the operands; on the flat
            // aggregate path a write is admissible only into the result slot.
            Inst::AtomicStore { .. }
            | Inst::AtomicRmw { .. }
            | Inst::AtomicCas { .. }
            | Inst::AtomicCas16 { .. } => {
                if !spliced_aggs.is_empty() && !reloc {
                    say(format_args!("atomic write on the flat aggregate path"));
                    return false;
                }
            }
            Inst::Mcpy { dst, .. } => {
                // For a reloc callee an Mcpy is reproducible: the splice
                // remaps its dst / src operands (`rewrite_callee_inst`), and a
                // dst / src that names a relocated local slot rides the
                // LocalAddr relocation. A dst reaching a struct-parameter
                // slot is what makes `needs_param_agg_copy` true, so that
                // cell is relocated and filled from the argument, as for
                // `Store`. The flat path takes `Store`'s gate too: with
                // no aggregate the operands are remapped pointer values, an
                // own-slot address having been rejected by the `LocalAddr`
                // arm; with one, the destination is the redirected result
                // slot, bounded above, or the by-address return's trailing
                // copy, which the redirect turns into a self-copy the
                // splice drops. The source is any value the splice remaps.
                if !spliced_aggs.is_empty()
                    && !reloc
                    && !out_ptr.as_ref().is_some_and(|o| o.copy == idx as ValueId)
                    && (redirect_slot.is_none()
                        || !addr_is_slot(func, *dst, redirect_slot.unwrap()))
                {
                    say(format_args!("mcpy outside the aggregate return slot"));
                    return false;
                }
            }
            Inst::Mzero { dst, .. } => {
                // The same gate as the copy's: with an aggregate spliced, the
                // destination is the redirected result slot or nothing.
                if !spliced_aggs.is_empty()
                    && !reloc
                    && (redirect_slot.is_none()
                        || !addr_is_slot(func, *dst, redirect_slot.unwrap()))
                {
                    say(format_args!("zero fill outside the aggregate return slot"));
                    return false;
                }
            }
            // A SIMD instruction reads its sources through addresses the
            // splice remaps and stores through the operands the table
            // names (`SimdOp::stores`): its destination, and for `rdrand`
            // its pointer operand. Each store takes `Store`'s gate: on the
            // flat path with an aggregate in play, the redirected result
            // slot is the only reproducible write.
            Inst::Simd { op, args, .. } => {
                let reproducible = match redirect_slot {
                    Some(rs) => simd::get(*op)
                        .stores()
                        .all(|(i, _)| args.get(i).is_some_and(|&a| addr_is_slot(func, a, rs))),
                    None => false,
                };
                if !spliced_aggs.is_empty() && !reloc && !reproducible {
                    say(format_args!("simd store outside the aggregate return slot"));
                    return false;
                }
            }
            Inst::LoadLocal { off, volatile, .. } => {
                // A relocated slot read (own local or frame-kept parameter
                // cell on the reloc path) is kept by the splice, and a
                // forwarded parameter cell's read resolves to the call-site
                // argument on either path. Otherwise the splice drops the
                // read, which is safe only when the result is dead in the
                // callee body and the access is not volatile (C99 5.1.2.3p2:
                // a volatile read is a side effect even when the value is
                // unused).
                let relocated = reloc && (*off < 0 || relocated_cells.contains(off));
                if !relocated && !forwarded.contains(off) && (used[idx] || *volatile) {
                    say(format_args!("live or volatile LoadLocal at v{}", idx));
                    return false;
                }
            }
            Inst::StoreLocal { off, volatile, .. } => {
                // A relocated slot write is kept by the splice. Otherwise the
                // store is dropped; a drop into a struct-parameter slot would
                // leave the redirected read stale, and a dropped volatile
                // store would elide a required access (C99 6.7.3p6).
                let relocated = reloc && (*off < 0 || relocated_cells.contains(off));
                if !relocated && (param_agg_slots.contains(off) || *volatile) {
                    say(format_args!(
                        "StoreLocal into a struct-parameter slot or volatile at v{}",
                        idx
                    ));
                    return false;
                }
            }
            // A non-leaf same-unit call is admitted when it returns no
            // aggregate: the splice reproduces it by copying the Call,
            // remapping its arguments and re-interning the layouts its
            // `arg_aggs` name (`rewrite_callee_inst`). `target_pc` names a
            // same-unit function and stays valid in the caller. A by-value
            // aggregate argument needs no slot: its address is one more
            // value operand, and the per-arch call plan lays the bytes into
            // the outgoing argument area. This lets a dispatcher whose only
            // non-purity is per-case calls inline; a constant-argument
            // switch it wraps then folds after the splice, dropping an
            // otherwise-live unreachable default.
            //
            // An aggregate return delivers into the callee's own frame slot
            // named by `ret_slot_local`, which the reloc path relocates with
            // the rest of the callee's locals -- the same shift its
            // `LocalAddr` readers take -- so the call reproduces there. The
            // flat path allocates no region and keeps the rejection.
            Inst::Call { call: cop, .. }
            | Inst::CallIndirect { call: cop, .. }
                if cop.ret_agg.is_none() || (reloc && cop.ret_slot_local < 0) =>
            {
                // A call through a function pointer differs only in that the
                // target is one more value operand for the splice to remap;
                // the call is opaque -- the target is never spliced and runs
                // in a frame of its own -- so it constrains neither the
                // frame-region choice nor cycle membership (`region_key`).
            }
            // A library call is as opaque as a direct one. One that passes
            // or returns an aggregate names descriptors of the callee's own
            // table, which the splice does not translate.
            Inst::CallExt { call: cop, .. }
                if cop.ret_agg.is_none() && cop.arg_aggs.iter().all(Option::is_none) => {}
            // A phi merging values across the callee's own blocks. The
            // multi-block splice translates its incoming values through
            // `callee_remap` and shifts its predecessor block ids into the
            // caller's post-splice numbering (`shift_callee_bid`).
            Inst::Phi { .. } => {}
            // Inline asm on the reloc path: `rewrite_callee_inst` remaps the
            // operand args -- an output's destination address among them --
            // and an asm-goto's `jump_tables` row clones into the caller. An
            // output address is then a relocated slot (own-local or parameter
            // cell, riding the slot relocation), a remapped pointer, or a
            // carried global, so no output escapes to a slot the splice
            // cannot write.
            //
            // A by-value aggregate parameter is the exception: its slot
            // redirects to the caller's argument address, so an asm operand
            // that writes through it would mutate the caller's object, which
            // by-value passing forbids (C99 6.5.2.2p4 -- the parameter is a
            // copy). Reject rather than splice.
            Inst::InlineAsm { asm, args } => {
                if !reloc {
                    say(format_args!("inline asm in a non-reloc callee"));
                    return false;
                }
                for (op, &a) in asm.operands.iter().zip(args.iter()) {
                    if !(op.is_output || matches!(op.constraint, AsmConstraint::Mem)) {
                        continue;
                    }
                    if let Some(Inst::LocalAddr(s)) = func.insts.get(a as usize)
                        && param_agg_slots.contains(s)
                    {
                        say(format_args!(
                            "asm output writes a by-value aggregate parameter"
                        ));
                        return false;
                    }
                }
            }
            // An intrinsic is a leaf the splice reproduces by an operand
            // remap (`rewrite_callee_inst`), like a Call. Admit all but the
            // frame-bound ones, whose result depends on the enclosing
            // frame / stack and cannot relocate into a caller. This inlines
            // an always_inline accessor holding `__builtin_unreachable` (an
            // `Intrinsic::Trap`), so an asm operand that is an integer-
            // constant-expression (C99 6.6) only after the constant argument
            // substitutes folds at the call site rather than failing an
            // out-of-line emit.
            Inst::Intrinsic { kind, .. } => match crate::c5::op::Intrinsic::from_i64(*kind) {
                Some(i) if i.is_frame_bound() => {
                    say(format_args!("frame-bound intrinsic {i:?}"));
                    return false;
                }
                // An unrecognized opcode is declined for the same reason,
                // but it is a different fact and reads as one.
                None => {
                    say(format_args!("unrecognized intrinsic opcode {kind}"));
                    return false;
                }
                Some(_) => {}
            },
            // A segment base is per-CPU state, not frame state, so a spliced
            // access has nothing frame-bound to relocate; `remap_inst_operands`
            // routes both variants' operands.
            Inst::SegLoad { .. } | Inst::SegStore { .. } => {}
            // What the guard above turns away: a nested call delivering an
            // aggregate into a frame slot on the flat path, which allocates
            // no region to relocate that slot into.
            Inst::Call { .. } | Inst::CallIndirect { .. } => {
                say(format_args!(
                    "nested call returning an aggregate through a frame slot"
                ));
                return false;
            }
            _ => {
                say(format_args!("disallowed inst {}", inst_kind(inst)));
                return false;
            }
        }
    }
    true
}

/// Parameter cells (slots >= 2) whose first program-order access is the
/// walker's prologue spill: a `StoreLocal` of the cell's own `ParamRef`
/// (the i-th declared parameter sits at cell i + 2). Only such a cell
/// relocates into a caller frame slot at the splice with the kept spill
/// initializing the relocated slot from the remapped argument. A
/// stack-passed parameter's cell has no spill (the caller's
/// outgoing-argument slot arrives initialized); the splice materializes
/// it instead, synthesizing the store this spill provides
/// (`materialized_param_cells`).
fn spilled_param_cells(func: &FunctionSsa) -> BTreeSet<i64> {
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    let mut spilled: BTreeSet<i64> = BTreeSet::new();
    for inst in &func.insts {
        let (cell, is_spill) = match inst {
            Inst::LocalAddr(s) if *s >= 2 => (*s, false),
            Inst::LoadLocal { off, .. } if *off >= 2 => (*off, false),
            Inst::StoreLocal { off, value, .. } if *off >= 2 => {
                let spill = matches!(
                    func.insts.get(*value as usize),
                    Some(Inst::ParamRef { idx, .. }) if *idx as i64 + 2 == *off
                );
                (*off, spill)
            }
            _ => continue,
        };
        if seen.insert(cell) && is_spill {
            spilled.insert(cell);
        }
    }
    spilled
}

/// Parameter cells (slots >= 2) whose reads the splice resolves to the
/// call-site argument, the way it resolves a `ParamRef`.
///
/// A parameter past the ABI's argument registers has no prologue spill:
/// the caller stores the argument's full 8-byte value into its outgoing
/// stack slot (System V AMD64 3.2.3 / AAPCS64 6.4.2), which both backends
/// read in place, so the cell holds the argument. Cell `k` holds argument
/// `k - 2` -- the walker lays the cells
/// out in argument order and counts the hidden out-pointer of a
/// by-address struct return in `n_params`, which bounds the index because
/// every splice site passes at least that many arguments.
///
/// Read-only shapes only: a stored or address-taken cell needs frame
/// storage and is materialized instead (`materialized_param_cells`; the
/// spill defining `spilled_param_cells` is such a store, so all three
/// sets are disjoint). A floating-point read is out -- the body reads
/// the walker's entry conversion, not the raw cell. A cell whose reads
/// are all dead keeps the established drop. `used` is
/// `value_use_mask(func)`.
fn forwarded_param_cells(func: &FunctionSsa, used: &[bool]) -> BTreeSet<i64> {
    let mut live: BTreeSet<i64> = BTreeSet::new();
    let mut barred: BTreeSet<i64> = BTreeSet::new();
    for (idx, inst) in func.insts.iter().enumerate() {
        match inst {
            Inst::LocalAddr(s) if *s >= 2 => {
                barred.insert(*s);
            }
            Inst::StoreLocal { off, .. } if *off >= 2 => {
                barred.insert(*off);
            }
            Inst::LoadLocal {
                off,
                disp: 0,
                kind,
                volatile,
            } if *off >= 2 => {
                if *volatile
                    || matches!(kind, LoadKind::F32 | LoadKind::F64)
                    || *off - 2 >= func.n_params as i64
                {
                    barred.insert(*off);
                } else if used[idx] {
                    live.insert(*off);
                }
            }
            _ => {}
        }
    }
    live.difference(&barred).copied().collect()
}

/// Parameter cells (slots >= 2) without a prologue spill that the reloc
/// splice materializes: the cell relocates into a fresh caller slot and
/// the splice prefix synthesizes the initializing store the spill would
/// have provided, from the call-site argument. A stack-passed
/// parameter's cell arrives holding the argument's full eight bytes
/// (the caller's outgoing-argument store, System V AMD64 3.2.3 /
/// AAPCS64 6.4.2), so an I64 store of the
/// argument reproduces the entry state; the body's accesses -- an
/// assignment among them -- then relocate with the cell.
///
/// Materialized are the cells forwarding cannot resolve (a store, a
/// taken address, or a volatile read) that carry an access the splice
/// must keep (a live or volatile access, or the taken address);
/// read-only cells stay forwarded and dead traffic keeps the
/// established drop. An FP-kind access reads the walker's entry
/// conversion rather than the raw cell, and a cell past the declared
/// parameters has no argument; both bar the cell. `used` is
/// `value_use_mask(func)`.
fn materialized_param_cells(func: &FunctionSsa, used: &[bool]) -> BTreeSet<i64> {
    let spilled = spilled_param_cells(func);
    let mut unforwardable: BTreeSet<i64> = BTreeSet::new();
    let mut kept: BTreeSet<i64> = BTreeSet::new();
    let mut barred: BTreeSet<i64> = BTreeSet::new();
    for (idx, inst) in func.insts.iter().enumerate() {
        let (cell, fp) = match inst {
            Inst::LocalAddr(s) if *s >= 2 => {
                unforwardable.insert(*s);
                kept.insert(*s);
                (*s, false)
            }
            Inst::StoreLocal {
                off,
                kind,
                volatile,
                ..
            } if *off >= 2 => {
                unforwardable.insert(*off);
                if *volatile {
                    kept.insert(*off);
                }
                (*off, matches!(kind, StoreKind::F32 | StoreKind::F64))
            }
            Inst::LoadLocal {
                off,
                disp: 0,
                kind,
                volatile,
            } if *off >= 2 => {
                if *volatile {
                    unforwardable.insert(*off);
                }
                if *volatile || used[idx] {
                    kept.insert(*off);
                }
                (*off, matches!(kind, LoadKind::F32 | LoadKind::F64))
            }
            _ => continue,
        };
        if fp || cell - 2 >= func.n_params as i64 {
            barred.insert(cell);
        }
    }
    unforwardable
        .intersection(&kept)
        .copied()
        .filter(|c| !barred.contains(c) && !spilled.contains(c))
        .collect()
}

/// Which instructions a block actually contains. Folding a constant
/// condition leaves the dead arm's instructions in the flat array with
/// no block naming them; a scan over the raw array would read code that
/// cannot execute -- as a body shape the splice must reproduce, or as a
/// use keeping a value alive.
fn in_block_mask(func: &FunctionSsa) -> Vec<bool> {
    let mut mask = vec![false; func.insts.len()];
    for blk in &func.blocks {
        for v in blk.inst_range.clone() {
            if let Some(slot) = mask.get_mut(v as usize) {
                *slot = true;
            }
        }
    }
    mask
}

/// Parameter cells a splice of `callee` has to give frame slots of its
/// own: those the body spills and then reads back through a slot, plus
/// the materialized cells, whose slot the splice initializes instead.
fn relocated_param_cells(
    callee: &FunctionSsa,
    callee_used: &[bool],
    materialized: &BTreeSet<i64>,
) -> BTreeSet<i64> {
    let spilled = spilled_param_cells(callee);
    let mut out: BTreeSet<i64> = callee
        .insts
        .iter()
        .enumerate()
        .filter_map(|(idx, inst)| match inst {
            Inst::LocalAddr(s) if *s >= 2 => Some(*s),
            Inst::LoadLocal { off, volatile, .. } | Inst::StoreLocal { off, volatile, .. }
                if *off >= 2 && (*volatile || callee_used[idx]) =>
            {
                Some(*off)
            }
            _ => None,
        })
        .filter(|s| spilled.contains(s))
        .collect();
    out.extend(materialized.iter().copied());
    out
}

/// Per-callee body facts the frame gates and the splice read. Each is
/// a pure function of the body, so the pass derives them once per
/// candidate per fixpoint iteration (the candidate bodies are the
/// iteration's immutable snapshot) instead of per caller and per call
/// site.
struct CalleeFacts {
    /// Parameter cells a splice gives frame slots of its own.
    relocated: BTreeSet<i64>,
    /// Cells in `relocated` without a prologue spill; the splice prefix
    /// synthesizes their initializing store from the call-site argument.
    materialized: BTreeSet<i64>,
    /// Parameter cells whose reads resolve to the call-site argument.
    forwarded: BTreeSet<i64>,
    /// Frame slots one splice relocates into the caller: the callee's
    /// own locals plus the parameter cells it keeps in the frame, and
    /// zero on the flat path, which allocates no caller slot.
    frame_cost: i64,
    /// `frame_cost` as [`lasting_cells`] counts it.
    lasting_cost: i64,
    /// Routed to the relocating splice (`needs_reloc_splice`).
    needs_reloc: bool,
    /// Values the splice reproduces ([`live_inst_mask`]); the rest are
    /// superseded arena entries no emit issues.
    live: Vec<bool>,
    /// [`emitted_inst_count`] of the body.
    emitted: usize,
}

/// Facts keyed by callee entry pc.
type FactsMap<'a> = HashMap<usize, &'a CalleeFacts>;

#[cfg(test)]
thread_local! {
    /// Candidate entries the pass has materialized on this thread. Every
    /// candidate container goes through [`CandidatePool::build`], so this
    /// is the pass's whole candidate bookkeeping; a per-caller set would
    /// make it grow with callers x candidates. Read by the scaling test.
    static CANDIDATE_ENTRIES: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// One fixpoint iteration's candidate bodies across all four gate
/// combinations, shared by every caller the gates admit. Building one
/// shared map once per iteration keeps the pass off callers x candidates
/// and avoids duplicating the candidate map per gate. `build` is the only
/// constructor, so the entry count it records covers every candidate set
/// the pass holds.
struct CandidatePool<'a> {
    map: HashMap<usize, (&'a FunctionSsa, u8)>,
    /// Up to two entry pcs admitted by each gate combination (0..4), so
    /// `CandidateSet::is_empty` answers in O(1).
    first_two: [[Option<usize>; 2]; 4],
    /// Entry pcs of candidates whose loops were unrolled, at most two per
    /// gate: a caller excludes only its own entry, so two settle the query.
    unrolled: [Vec<usize>; 4],
}

impl<'a> CandidatePool<'a> {
    fn build(
        src: &[&'a FunctionSsa],
        marked: impl Fn(&FunctionSsa) -> bool,
        frame_free: impl Fn(&FunctionSsa) -> bool,
    ) -> Self {
        let mut map: HashMap<usize, (&'a FunctionSsa, u8)> = HashMap::with_capacity(src.len());
        let mut first_two: [[Option<usize>; 2]; 4] = [[None; 2]; 4];
        let mut unrolled: [Vec<usize>; 4] = Default::default();
        for &c in src {
            let flags = u8::from(marked(c)) | (u8::from(frame_free(c)) << 1);
            map.insert(c.ent_pc, (c, flags));
            for gate in 0..4u8 {
                if (flags & gate) == gate {
                    let pair = &mut first_two[gate as usize];
                    if pair[0].is_none() {
                        pair[0] = Some(c.ent_pc);
                    } else if pair[1].is_none() && pair[0] != Some(c.ent_pc) {
                        pair[1] = Some(c.ent_pc);
                    }
                    if c.did_unroll && unrolled[gate as usize].len() < 2 {
                        unrolled[gate as usize].push(c.ent_pc);
                    }
                }
            }
        }
        #[cfg(test)]
        CANDIDATE_ENTRIES.with(|n| n.set(n.get() + map.len()));
        CandidatePool {
            map,
            first_two,
            unrolled,
        }
    }

    fn view<'p>(
        &'p self,
        gate: u8,
        exclude: usize,
        caller_section: Option<&'p str>,
    ) -> CandidateSet<'p, 'a> {
        CandidateSet {
            pool: self,
            gate,
            exclude,
            caller_section,
        }
    }
}

/// One caller's view of a pool. The caller's own entry is excluded:
/// splicing a self-recursive call would expand without bound. A
/// size-driven callee with an explicit section is visible only to
/// callers placed in the same section: its placement is a contract (a
/// linker script places by it, a reference check keys on it) that the
/// splice moves the body out of. A mandatory (`always_inline`) request
/// overrides it -- such a body is spliced into a caller in any section --
/// so a call from `.text` never targets a helper in a section the image
/// discards after startup.
struct CandidateSet<'p, 'a> {
    pool: &'p CandidatePool<'a>,
    gate: u8,
    exclude: usize,
    caller_section: Option<&'p str>,
}

impl<'a> CandidateSet<'_, 'a> {
    fn get(&self, pc: &usize) -> Option<&&'a FunctionSsa> {
        if *pc == self.exclude {
            None
        } else {
            self.pool.map.get(pc).and_then(|(c, flags)| {
                if (*flags & self.gate) == self.gate
                    && (c.is_always_inline
                        || c.section.is_none()
                        || c.section.as_deref() == self.caller_section)
                {
                    Some(c)
                } else {
                    None
                }
            })
        }
    }

    fn is_empty(&self) -> bool {
        !self.pool.first_two[self.gate as usize]
            .iter()
            .flatten()
            .any(|&pc| pc != self.exclude)
    }

    fn any_unrolled(&self) -> bool {
        self.pool.unrolled[self.gate as usize]
            .iter()
            .any(|&pc| pc != self.exclude)
    }
}

/// A splice target: the callee body with the facts derived from it.
#[derive(Clone, Copy)]
struct Callee<'a> {
    body: &'a FunctionSsa,
    facts: &'a CalleeFacts,
}

fn callee_facts(callee: &FunctionSsa) -> CalleeFacts {
    let used = value_use_mask(callee);
    let materialized = materialized_param_cells(callee, &used);
    let relocated = relocated_param_cells(callee, &used, &materialized);
    let forwarded = forwarded_param_cells(callee, &used);
    let needs_reloc = needs_reloc_splice(callee, &used);
    // Only the relocating splice moves slots into the caller's frame. A
    // single-block callee the flat path takes allocates no caller slot:
    // the candidate filter rejects a body whose own slots the splice
    // would have to reproduce, and its parameter cells resolve to the
    // call-site arguments.
    let frame_cost = if callee.blocks.len() == 1 && !needs_reloc {
        0
    } else {
        callee.locals + relocated.len() as i64
    };
    let live = live_inst_mask(callee);
    let lasting_cost = if frame_cost == 0 {
        0
    } else {
        lasting_cells(callee, &live, needs_param_agg_copy(callee), relocated.len())
    };
    CalleeFacts {
        relocated,
        materialized,
        forwarded,
        frame_cost,
        lasting_cost,
        needs_reloc,
        emitted: emitted_over(callee, &live),
        live,
    }
}

/// Per-value mask of the values an in-block instruction or a terminator
/// reads.
fn operand_read_mask(func: &FunctionSsa) -> Vec<bool> {
    let mut read = vec![false; func.insts.len()];
    let mut mark = |v: ValueId| {
        if let Some(r) = read.get_mut(v as usize) {
            *r = true;
        }
    };
    for blk in &func.blocks {
        for pc in blk.inst_range.clone() {
            func.insts[pc as usize].for_each_operand(&mut mark);
        }
        blk.terminator.for_each_operand(&mut mark);
    }
    read
}

/// Whether `reads` marks the result of the call at `call_pc` while
/// `callee` returns no value: the splice would leave that read undefined.
fn result_read_without_value(reads: &[bool], call_pc: u32, callee: &FunctionSsa) -> bool {
    reads.get(call_pc as usize).copied().unwrap_or(false)
        && callee
            .blocks
            .iter()
            .any(|b| matches!(b.terminator, Terminator::Return(None)))
}

/// Cells `callee`'s live instructions name, less its bound aggregate
/// parameters and vector slots, plus its relocated parameter cells.
fn lasting_cells(callee: &FunctionSsa, live: &[bool], param_copy: bool, relocated: usize) -> i64 {
    let vectors = crate::c5::codegen::ssa::vector_slots::spliced_slots(callee);
    let params = param_agg_slots(callee);
    let mut kept: BTreeMap<i64, i64> = BTreeMap::new();
    for (v, inst) in callee.insts.iter().enumerate() {
        let off = match *inst {
            Inst::LocalAddr(off) | Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => {
                off
            }
            Inst::Call { ref call, .. }
            | Inst::CallIndirect { ref call, .. }
            | Inst::CallExt { ref call, .. } => call.ret_slot_local,
            _ => continue,
        };
        if !live[v] || off >= 0 {
            continue;
        }
        let (base, cells) = callee
            .multi_cell_slots
            .iter()
            .copied()
            .find(|&(b, c)| b <= off && off < b + c)
            .unwrap_or((off, 1));
        if !vectors.contains(&base) && (param_copy || !params.contains(&base)) {
            kept.insert(base, cells);
        }
    }
    kept.values().sum::<i64>() + relocated as i64
}

/// Per-value "referenced by an operand" mask: instruction operands,
/// terminator values (Return payload, Bz / Bnz cond), block exit
/// accumulators, and phi-incoming values all mark their value used.
fn value_use_mask(func: &FunctionSsa) -> Vec<bool> {
    let mut used = vec![false; func.insts.len()];
    let mark = |v: ValueId, used: &mut [bool]| {
        if v != NO_VALUE && (v as usize) < used.len() {
            used[v as usize] = true;
        }
    };
    let in_block = in_block_mask(func);
    // Routed through the exhaustive walker so a new variant cannot
    // leave its operands out of the mask.
    for (i, inst) in func.insts.iter().enumerate() {
        if !in_block[i] {
            continue;
        }
        inst.for_each_operand(|v| mark(v, &mut used));
    }
    for blk in &func.blocks {
        blk.terminator.for_each_operand(|v| mark(v, &mut used));
    }
    used
}

/// Per-value mask of the instructions of `func` that produce code:
/// those inside a block, less the dead pure ones. A rewriting pass
/// supersedes a value tree by repointing its consumers and leaves the
/// old nodes in the arena for the per-arch emit to skip
/// (`is_dead_pure`), so the arena length is not the body. The size
/// gates measure this, and the splice reproduces this set rather than
/// copying a superseded tree at every call site. Worklist-iterated so
/// such a tree drops whole; linear in values plus operand edges.
fn live_inst_mask(func: &FunctionSsa) -> Vec<bool> {
    let in_block = in_block_mask(func);
    let mut uses = vec![0u32; func.insts.len()];
    let bump = |uses: &mut [u32], v: ValueId| {
        if let Some(c) = uses.get_mut(v as usize) {
            *c += 1;
        }
    };
    for (i, inst) in func.insts.iter().enumerate() {
        if in_block[i] {
            inst.for_each_operand(|v| bump(&mut uses, v));
        }
    }
    for blk in &func.blocks {
        // `Terminator` is `Copy`; the walk over a copy keeps the
        // exhaustive operand listing rather than a hand-kept match.
        let mut term = blk.terminator;
        term.for_each_operand_mut(|v| bump(&mut uses, *v));
    }
    let mut live = in_block;
    let dead = |live: &[bool], uses: &[u32], i: usize| {
        live[i] && func.is_pure(&func.insts[i]) && uses[i] == 0
    };
    let mut work: Vec<usize> = (0..func.insts.len())
        .filter(|&i| dead(&live, &uses, i))
        .collect();
    while let Some(v) = work.pop() {
        if !dead(&live, &uses, v) {
            continue;
        }
        live[v] = false;
        func.insts[v].for_each_operand(|o| {
            if let Some(c) = uses.get_mut(o as usize)
                && *c > 0
            {
                *c -= 1;
                if *c == 0 {
                    work.push(o as usize);
                }
            }
        });
    }
    live
}

/// Code the emit issues for `func`: the values of [`live_inst_mask`]
/// plus one control transfer per block. The arena holds no branches, so
/// counting values alone under-measures a branchy body by its blocks.
pub(crate) fn emitted_inst_count(func: &FunctionSsa) -> usize {
    emitted_over(func, &live_inst_mask(func))
}

/// Whether folding shrank a direct callee into its [`body_cap`] or brought an
/// over-budget direct caller back inside [`CALLER_INST_BUDGET`].
pub(crate) fn direct_call_participant_shrank(
    funcs: &[FunctionSsa],
    prev_sizes: &BTreeMap<usize, usize>,
    baseline: &BTreeMap<usize, usize>,
    cap: u32,
) -> bool {
    let mut callees: BTreeSet<usize> = BTreeSet::new();
    let mut callers: BTreeSet<usize> = BTreeSet::new();
    for f in funcs {
        let mut calls = false;
        for b in &f.blocks {
            for pc in b.inst_range.clone() {
                if let Inst::Call { target_pc, .. } = f.insts[pc as usize] {
                    callees.insert(target_pc);
                    calls = true;
                }
            }
        }
        if calls {
            callers.insert(f.ent_pc);
        }
    }
    if callees.is_empty() {
        return false;
    }
    funcs.iter().any(|f| {
        let Some(&prev) = prev_sizes.get(&f.ent_pc) else {
            return false;
        };
        let callee_crossed = callees.contains(&f.ent_pc) && {
            let bound = body_cap(f, cap);
            prev > bound && emitted_inst_count(f) <= bound
        };
        let caller_crossed = callers.contains(&f.ent_pc) && {
            let limit = baseline
                .get(&f.ent_pc)
                .copied()
                .unwrap_or(prev)
                .saturating_add(CALLER_INST_BUDGET);
            prev > limit && emitted_inst_count(f) <= limit
        };
        callee_crossed || caller_crossed
    })
}

/// [`emitted_inst_count`] over `func`'s [`live_inst_mask`].
fn emitted_over(func: &FunctionSsa, live: &[bool]) -> usize {
    live.iter()
        .enumerate()
        .filter(|&(i, &live)| live && !func.insts[i].is_lifetime_marker())
        .count()
        + func.blocks.len()
}

/// [`emitted_inst_count`] of a leaf `func` once the cleanup that follows
/// this pass has run on it: constants folded into immediates and
/// displacements, products fused into multiply-adds. The arena still
/// holds each constant index's chain and the separate multiply and add,
/// so a leaf measuring over `bound` is measured again on a cleaned copy;
/// one past four times the bound is not worth the copy. A body that calls
/// is measured as it stands: splicing it adds its calls' work to the
/// caller, where a leaf's splice removes the only call.
fn emitted_after_cleanup(func: &FunctionSsa, bound: usize) -> usize {
    let n = emitted_inst_count(func);
    let calls = (func.insts.iter()).any(|i| {
        matches!(
            i,
            Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. }
        )
    });
    if calls || n <= bound || n > bound.saturating_mul(4) {
        return n;
    }
    let mut copy = [func.clone()];
    super::constfold::run_one(&mut copy[0]);
    super::fma::run(&mut copy, false);
    super::index_fold::run(&mut copy);
    emitted_inst_count(&copy[0]).min(n)
}

/// Code the emit issues for each function once this pass has spliced
/// into it, per `funcs` index.
///
/// `emitted_inst_count` measures a body as it stands, where a call this
/// pass will replace still counts one instruction. A caller pays the
/// callee's *expanded* body at every site, and the candidacy fixpoint
/// then expands the copies it just made, so a body measured before its
/// own calls are spliced under-states what a site costs by the whole
/// transitive closure. Candidacy weighs the expanded count instead.
///
/// The estimate follows the same admission rule the round applies: a
/// call is expanded when its target passes `shape` and is estimated
/// within the target's own [`body_cap`]. A call inside a component
/// counts as one -- a cycle cannot expand away, and the splice declines
/// it. Components come in ascending id order, which visits callees
/// first, so one pass settles every count. A body `shape` rejects is
/// neither admitted nor counted, and its entry stays 0.
fn inlined_inst_counts_cached(
    funcs: &[FunctionSsa],
    shape: &[bool],
    sccs: &CallGraphSccs,
    cap: u32,
    idx_of: &HashMap<usize, usize>,
    order: &[usize],
    cleaned_cache: &mut [Option<(usize, usize)>],
) -> Vec<usize> {
    let need_clean: Vec<(usize, usize)> = order
        .iter()
        .copied()
        .filter(|&i| shape[i])
        .filter_map(|i| {
            let bound = body_cap(&funcs[i], cap);
            match cleaned_cache[i] {
                Some((b, _)) if b == bound => None,
                _ => Some((i, bound)),
            }
        })
        .collect();
    if !need_clean.is_empty() {
        let large_unit = funcs.len() >= 32_768;
        let computed = crate::c5::codegen::ssa::parallel::map_slice(&need_clean, |&(i, bound)| {
            let v = emitted_after_cleanup(&funcs[i], bound);
            if large_unit {
                funcs[i].use_counts.clear_shared();
                funcs[i].cfg.clear_shared();
            }
            (i, bound, v)
        });
        for (i, bound, v) in computed {
            cleaned_cache[i] = Some((bound, v));
        }
    }
    let mut est = vec![0usize; funcs.len()];
    let mut admitted = vec![false; funcs.len()];
    for &i in order {
        if !shape[i] {
            continue;
        }
        let bound = body_cap(&funcs[i], cap);
        let mut n = match cleaned_cache[i] {
            Some((b, cached)) if b == bound => cached,
            _ => {
                let v = emitted_after_cleanup(&funcs[i], bound);
                cleaned_cache[i] = Some((bound, v));
                v
            }
        };
        for inst in &funcs[i].insts {
            let Inst::Call { target_pc, .. } = inst else {
                continue;
            };
            let Some(&j) = idx_of.get(target_pc) else {
                continue;
            };
            if sccs.comp[j] == sccs.comp[i] || !admitted[j] {
                continue;
            }
            // The call itself goes away, so the site costs the callee's
            // body less the one instruction it replaces.
            n = n.saturating_add(est[j].saturating_sub(1));
        }
        est[i] = n;
        admitted[i] = shape[i] && n <= bound;
    }
    est
}

#[cfg(test)]
fn inlined_inst_counts(
    funcs: &[FunctionSsa],
    shape: &[bool],
    sccs: &CallGraphSccs,
    cap: u32,
) -> Vec<usize> {
    let idx_of: HashMap<usize, usize> = funcs
        .iter()
        .enumerate()
        .map(|(i, f)| (f.ent_pc, i))
        .collect();
    let mut order: Vec<usize> = (0..funcs.len()).collect();
    order.sort_by_key(|&i| sccs.comp[i]);
    let mut cache = vec![None; funcs.len()];
    inlined_inst_counts_cached(funcs, shape, sccs, cap, &idx_of, &order, &mut cache)
}

/// Map a single operand `v` through `remap`. `NO_VALUE` stays.
#[inline]
pub(super) fn map_v(v: ValueId, remap: &[ValueId]) -> ValueId {
    if v == NO_VALUE || (v as usize) >= remap.len() {
        v
    } else {
        remap[v as usize]
    }
}

/// [`map_v`] of what a block returns: `NO_VALUE` for a return of none.
fn map_ret(v: Option<ValueId>, remap: &[ValueId]) -> ValueId {
    v.map_or(NO_VALUE, |v| map_v(v, remap))
}

/// Map every value operand in `inst` through `remap`, in place. Routes
/// through the exhaustive walker: a variant missed here would silently
/// carry a foreign `ValueId` into the target function.
pub(super) fn remap_inst_operands(inst: &mut Inst, remap: &[ValueId]) {
    inst.for_each_operand_mut(|v| *v = map_v(*v, remap));
}

/// Relocate a spliced call's aggregate-return frame slot by the region
/// the callee's own locals moved to. A slot that is not a callee own
/// local (`>= 0`) is not relocated and the candidate filter refused the
/// body holding it.
fn shift_ret_slot(inst: &mut Inst, region_base: i64) {
    let slot = match inst {
        Inst::Call { call, .. } | Inst::CallIndirect { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands { ret_slot_local, .. } = &mut **call;
            ret_slot_local
        }
        _ => return,
    };
    if *slot < 0 {
        *slot -= region_base;
    }
}

/// Translate a callee inst into the caller's value space. `ParamRef`
/// resolves to the matching call-site argument; every other operand
/// runs through `callee_remap`. `args` is already in the caller's
/// remapped space.
fn rewrite_callee_inst(
    inst: &Inst,
    args: &[ValueId],
    callee_remap: &[ValueId],
    agg_map: &[u32],
) -> Option<Inst> {
    match inst {
        Inst::ParamRef { idx, .. } => {
            let i = *idx as usize;
            if i < args.len() {
                // Wrap the substituted arg in a benign no-op that the
                // caller's later inst-walk will reference. The args
                // already live in the caller's value space, so we
                // simply mark the slot to be redirected via the
                // callee_remap built by `inline_caller`.
                None
            } else {
                // Out-of-range ParamRef -- leave inst untouched so the
                // candidate filter's invariants surface as a bug
                // rather than silent corruption.
                Some(inst.clone())
            }
        }
        _ => {
            // Every operand of a callee inst names a callee value, so the
            // whole inst routes through `callee_remap`. A `Phi` is handled
            // by the splice before it reaches here (its predecessor block
            // ids also need shifting).
            let mut copy = inst.clone();
            remap_inst_operands(&mut copy, callee_remap);
            remap_inst_agg_descs(&mut copy, agg_map);
            Some(copy)
        }
    }
}

/// Frame slots holding a by-value aggregate parameter's bytes. These are
/// `param_local_slots` entries: storage no instruction writes, filled by
/// the prologue from the incoming argument registers.
fn param_agg_slots(c: &FunctionSsa) -> BTreeSet<i64> {
    c.param_aggs
        .iter()
        .enumerate()
        .filter(|(_, a)| a.is_some())
        .filter_map(|(i, _)| c.param_local_slots.get(i).copied())
        .filter(|&s| s != 0)
        .collect()
}

/// Whether the splice must reproduce the prologue's copy of a by-value
/// aggregate argument into the parameter's cell, rather than binding the
/// cell to the caller's argument address.
///
/// Binding is the cheaper form and observationally equal while nothing
/// writes the caller's object for the body's duration (C99 6.5.2.2p4:
/// the parameter holds the argument's value as of the call). The pass
/// has no alias analysis, so any write the body makes outside its own
/// frame slots is taken to reach that object and forces the copy. The
/// binding reaches the cell's `LocalAddr` reads only, so a `LoadLocal` of
/// the cell -- a `long double` parameter's read -- forces it too.
///
/// The match is exhaustive by design: a new instruction must be
/// classified here rather than defaulting to "cannot write".
fn needs_param_agg_copy(c: &FunctionSsa) -> bool {
    let agg_slots = param_agg_slots(c);
    if agg_slots.is_empty() {
        return false;
    }
    // An address the callee owns: one of its own frame slots. A bound
    // parameter cell names the caller's object, so it is not one.
    let own = |v: ValueId| {
        matches!(c.insts.get(v as usize),
            Some(Inst::LocalAddr(s)) if *s < 0 && !agg_slots.contains(s))
    };
    c.insts.iter().any(|i| match i {
        Inst::Store { addr, .. } | Inst::SegStore { addr, .. } => !own(*addr),
        Inst::Mcpy { dst, .. } | Inst::Mzero { dst, .. } => !own(*dst),
        // A copy re-names an address without writing through it.
        Inst::Copy { .. } => false,
        // A scaled index can leave the base object.
        Inst::StoreIndexed { .. } => true,
        Inst::StoreLocal { off, .. } | Inst::LoadLocal { off, .. } => agg_slots.contains(off),
        Inst::AtomicRmw { .. }
        | Inst::AtomicCas { .. }
        | Inst::AtomicCas16 { .. }
        | Inst::AtomicStore { .. } => true,
        Inst::AtomicLoad { .. }
        | Inst::ParamPart { .. }
        | Inst::RetPart { .. }
        | Inst::AsmOut { .. }
        | Inst::AggParts { .. } => false,
        Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. } => true,
        // Extended asm writes through its output operands' destination
        // addresses; a `"memory"` clobber widens that to anything, and
        // stack-pointer asm is outside the model entirely.
        Inst::InlineAsm { asm, args } => {
            asm.clobber_memory
                || asm.references_sp()
                || asm
                    .operands
                    .iter()
                    .zip(args)
                    .any(|(o, &a)| o.is_output && !own(a))
        }
        Inst::Intrinsic { .. } => true,
        // The stores a SIMD instruction performs are the ones the table
        // names, each through an operand address.
        Inst::Simd { op, args, .. } => simd::get(*op)
            .stores()
            .any(|(i, _)| !args.get(i).is_some_and(|&a| own(a))),
        Inst::Imm(_)
        | Inst::Undef
        | Inst::ExceptionCode
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::BlockAddr(_)
        | Inst::LocalAddr(_)
        | Inst::TlsAddr(_)
        | Inst::ParentLocalAddr { .. }
        | Inst::Load { .. }
        | Inst::LoadIndexed { .. }
        | Inst::SegLoad { .. }
        | Inst::Binop { .. }
        | Inst::BinopI { .. }
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::Fma { .. }
        | Inst::MulAdd { .. }
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. }
        | Inst::Udiv128 { .. }
        | Inst::Extend { .. }
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::FpCast { .. }
        | Inst::SimdVal { .. }
        | Inst::VecBinop { .. }
        | Inst::VecInsert { .. }
        | Inst::VecSplat { .. }
        | Inst::VecConst { .. }
        | Inst::VecExtract { .. }
        | Inst::Select { .. }
        | Inst::AllocaInit(_)
        | Inst::LifetimeEnd(_)
        | Inst::ParamRef { .. }
        | Inst::Phi { .. } => false,
    })
}

/// The argument list a splice binds the callee's parameters to, with
/// every by-value aggregate argument in address form.
///
/// There are two call-site forms for such an argument. Usually the
/// operand is the address of the caller's copy and `arg_aggs[i]` names
/// the layout the host ABI marshals it by. When the callee's declared
/// parameter list is not in scope at the call site -- a redeclaration
/// that drops it, or a call past the declared parameters -- the walker
/// instead loads the aggregate's single eightbyte into a machine word
/// and leaves `arg_aggs[i]` unset. The splice copies from the operand
/// into the parameter's cell, so it needs the address: recover the one
/// that load reads, which is the address of the caller's copy either
/// way.
///
/// `agg_parts` rewrites an address-form argument of a register-passed
/// aggregate into the value of its pieces (`Inst::AggParts`), which names
/// no object to copy from.
///
/// `None` when a value-form argument is not a recoverable load, or an
/// argument is such pieces, so the caller declines the site rather than
/// copying from a value where the body needs an address; the call passes
/// the pieces.
fn splice_arg_addresses(
    insts: &[Inst],
    args: &[ValueId],
    arg_aggs: &[Option<u32>],
    callee: &FunctionSsa,
) -> Option<Vec<ValueId>> {
    // Parameters whose cell the splice fills from the argument; mirrors
    // the `param_slot_copy` list `splice_sites` builds.
    let copied = |i: usize| {
        callee.param_aggs.get(i).copied().flatten().is_some()
            && callee.param_local_slots.get(i).copied().unwrap_or(0) != 0
    };
    let pieces = |i: usize| matches!(insts.get(args[i] as usize), Some(Inst::AggParts { .. }));
    if (0..args.len()).any(|i| copied(i) && pieces(i)) {
        return None;
    }
    let value_form = |i: usize| copied(i) && arg_aggs.get(i).copied().flatten().is_none();
    if !(0..args.len()).any(value_form) {
        return Some(args.to_vec());
    }
    let mut out = args.to_vec();
    for (i, slot) in out.iter_mut().enumerate() {
        if !value_form(i) {
            continue;
        }
        // The value form is the walker's whole-eightbyte load off the
        // aggregate's address; any other shape leaves nothing to recover.
        match insts.get(*slot as usize) {
            Some(Inst::Load {
                addr,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                ..
            }) => *slot = *addr,
            _ => return None,
        }
        // The operand must not also reach a scalar read of the same
        // parameter, which would want the loaded word rather than the
        // address. The walker emits no such read for an aggregate
        // parameter; decline rather than rely on that.
        let scalar_read = callee.insts.iter().any(|c| match c {
            Inst::ParamRef { idx, .. } => *idx as usize == i,
            Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => *off - 2 == i as i64,
            _ => false,
        });
        if scalar_read {
            return None;
        }
    }
    Some(out)
}

/// Rewrite a spliced call's aggregate-layout indices from the callee's
/// `agg_descs` table into the caller's. `agg_descs` is per-function, so
/// a copied instruction that names a callee layout would otherwise
/// index whatever sits at that position in the caller.
fn remap_inst_agg_descs(inst: &mut Inst, agg_map: &[u32]) {
    let (arg_aggs, ret_agg) = match inst {
        Inst::Call { call, .. } | Inst::CallIndirect { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands {
                arg_aggs, ret_agg, ..
            } = &mut **call;
            (arg_aggs, ret_agg)
        }
        _ => return,
    };
    for a in arg_aggs.iter_mut().flatten() {
        *a = agg_map[*a as usize];
    }
    // The return layout decides the call's return convention, so a
    // spliced call whose callee returns an aggregate re-interns it with
    // the arguments'.
    if let Some(r) = ret_agg.as_mut() {
        *r = agg_map[*r as usize];
    }
}

/// Append the callee aggregate layouts referenced by nested calls in its
/// blocks to the caller's table and return the callee-index -> caller-index
/// map [`remap_inst_agg_descs`] rewrites through.
fn merge_used_agg_descs(
    caller: &mut Vec<crate::c5::ir::AggDesc>,
    callee: &FunctionSsa,
) -> Vec<u32> {
    if callee.agg_descs.is_empty() {
        return Vec::new();
    }
    let mut used = vec![false; callee.agg_descs.len()];
    let mut any = false;
    for blk in &callee.blocks {
        for pc in blk.inst_range.clone() {
            match &callee.insts[pc as usize] {
                Inst::Call { call, .. }
                | Inst::CallIndirect { call, .. }
                | Inst::CallExt { call, .. } => {
                    for &idx in call.arg_aggs.iter().flatten() {
                        if let Some(u) = used.get_mut(idx as usize) {
                            *u = true;
                            any = true;
                        }
                    }
                    if let Some(idx) = call.ret_agg
                        && let Some(u) = used.get_mut(idx as usize)
                    {
                        *u = true;
                        any = true;
                    }
                }
                _ => {}
            }
        }
    }
    if !any {
        return Vec::new();
    }
    let mut map = vec![u32::MAX; callee.agg_descs.len()];
    for (i, &u) in used.iter().enumerate() {
        if u {
            map[i] = caller.len() as u32;
            caller.push(callee.agg_descs[i].clone());
        }
    }
    map
}

/// Rewrite block terminators through the caller's value remap.
pub(super) fn remap_terminator(term: &mut Terminator, remap: &[ValueId]) {
    match term {
        Terminator::Jmp(_)
        | Terminator::TailExt(_)
        | Terminator::AsmGoto { .. }
        | Terminator::Unreachable => {}
        Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } => {
            *cond = map_v(*cond, remap);
        }
        Terminator::GotoIndirect { target } => {
            *target = map_v(*target, remap);
        }
        Terminator::JumpTable { idx, .. } => {
            *idx = map_v(*idx, remap);
        }
        Terminator::Return(v) => {
            *v = v.map(|v| map_v(v, remap));
        }
    }
}

/// The kind a join phi merging `func`'s floating returns takes: `F32` for a
/// `float`, `F64` for a `double`, when each `Return` names a floating
/// result or a constant; `None` otherwise, a `long double` included.
fn fp_join_kind(func: &FunctionSsa) -> Option<LoadKind> {
    use crate::c5::compiler::types::{is_double_ty, is_float_ty, is_long_double_ty};
    let tag = func.ret_type_tag?;
    let kind = match () {
        _ if is_long_double_ty(tag) => return None,
        _ if is_float_ty(tag) => LoadKind::F32,
        _ if is_double_ty(tag) => LoadKind::F64,
        _ => return None,
    };
    let holds = |v: ValueId| match func.insts.get(v as usize) {
        Some(Inst::Imm(_)) => true,
        Some(inst) => crate::c5::codegen::ssa::reg_alloc::produces_fp_result(inst),
        None => false,
    };
    func.blocks
        .iter()
        .all(|b| !matches!(b.terminator, Terminator::Return(v) if !v.is_some_and(holds)))
        .then_some(kind)
}

/// Splice a single multi-block callee into `caller` at the call site
/// named by `(splice_block_idx, call_pc)`. The caller's block layout
/// after the splice:
///
/// * caller blocks `0..splice_block_idx`: unchanged.
/// * caller block `splice_block_idx`: rebuilt as the prefix --
///   carries the original block's leading insts up to but not
///   including the call; terminator becomes `Jmp(callee_entry)`.
/// * a synthetic postfix block at `splice_block_idx + 1`: carries
///   the original block's trailing insts plus the original
///   terminator.
/// * caller blocks `splice_block_idx + 1..` (original indices)
///   shift up by 1.
/// * callee blocks appended at the end, terminator block-ids offset
///   by the new caller block count. A single callee `Return(v)`
///   becomes `Jmp(postfix)`; `v` (in the post-remap caller space)
///   feeds the call's old `ValueId` for every later use. With more than
///   one `Return`, each becomes `Jmp(join)` where a synthetic join block
///   holds a phi merging the per-return values; the phi feeds the call's
///   old `ValueId`, and the join branches to the postfix.
/// * a `JumpTable` or `AsmGoto` callee block keeps its terminator; its
///   `jump_tables` row is cloned into the caller with the successor
///   block ids shifted, and the terminator's row index shifted past the
///   caller's own rows.
/// Scalar (offset, width) pieces covering an aggregate's fields, for the
/// per-field copy an aggregate-returning splice emits. Non-overlapping
/// flat fields are used as-is so a caller's field read matches a piece
/// exactly; overlapping fields (a union) fall back to power-of-two
/// chunks of the merged ranges. A field whose size is not a load width is
/// chunked the same way unless it is a 16-byte vector; a wider vector one
/// load moves (`whole_vector`) is one piece. Padding bytes are not copied;
/// they hold unspecified values either way (C99 6.2.6.1p6).
/// Alignment an aggregate piece at `off` is proven to have, as
/// [`Inst::Load`] records it: zero when the object's own alignment
/// already covers the piece width.
fn piece_align(agg_align: u32, off: u32, size: u32) -> u8 {
    let at = crate::c5::codegen::offset_align(agg_align, off as i64);
    if at >= size { 0 } else { at as u8 }
}

fn agg_pieces(d: &crate::c5::ir::AggDesc, whole_vector: u32) -> Vec<(u32, u32)> {
    if d.vector && d.size > 16 && d.size <= whole_vector {
        return alloc::vec![(0, d.size)];
    }
    let mut fields: Vec<(u32, u32)> = d.fields.iter().map(|f| (f.offset, f.size)).collect();
    fields.sort_unstable();
    fields.dedup();
    let overlap = fields.windows(2).any(|w| w[0].0 + w[0].1 > w[1].0);
    let ranges: Vec<(u32, u32)> = if overlap {
        // Merge into maximal covered ranges.
        let mut merged: Vec<(u32, u32)> = Vec::new();
        for &(off, size) in &fields {
            match merged.last_mut() {
                Some((_, end)) if off <= *end => *end = (*end).max(off + size),
                _ => merged.push((off, off + size)),
            }
        }
        merged.iter().map(|&(lo, hi)| (lo, hi - lo)).collect()
    } else {
        fields
    };
    let vector = |off: u32, size: u32| {
        size == 16
            && d.fields.iter().any(|f| {
                f.offset == off
                    && f.size == 16
                    && matches!(f.kind, crate::c5::codegen::abi_classify::ScalarKind::Vector)
            })
    };
    let mut pieces = Vec::new();
    for (off, size) in ranges {
        if !overlap && (matches!(size, 1 | 2 | 4 | 8) || vector(off, size)) {
            pieces.push((off, size));
            continue;
        }
        let (mut at, end) = (off, off + size);
        while at < end {
            let mut w = 8u32;
            while w > 1 && (at % w != 0 || at + w > end) {
                w /= 2;
            }
            pieces.push((at, w));
            at += w;
        }
    }
    pieces
}

fn piece_kinds(size: u32) -> (LoadKind, StoreKind) {
    match size {
        32 => (LoadKind::V256, StoreKind::V256),
        16 => (LoadKind::V128, StoreKind::V128),
        1 => (LoadKind::U8, StoreKind::I8),
        2 => (LoadKind::U16, StoreKind::I16),
        4 => (LoadKind::U32, StoreKind::I32),
        _ => (LoadKind::I64, StoreKind::I64),
    }
}

/// The callee's own objects (`off < 0`) with a lifetime marker that an
/// aggregate `Return` may hand out, each returned address traced through
/// phis, copies and constant offsets to the `LocalAddr` it derives from.
/// An address of any other origin may name every marked object.
fn returned_marked_slots(callee: &FunctionSsa) -> BTreeSet<i64> {
    let marked: BTreeSet<i64> = callee
        .insts
        .iter()
        .filter_map(|i| match i {
            Inst::LifetimeEnd(off) if *off < 0 => Some(*off),
            _ => None,
        })
        .collect();
    let mut work: Vec<ValueId> = callee
        .blocks
        .iter()
        .filter_map(|b| match b.terminator {
            Terminator::Return(v) => v,
            _ => None,
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut out = BTreeSet::new();
    while let Some(v) = work.pop() {
        if !seen.insert(v) {
            continue;
        }
        match callee.insts.get(v as usize) {
            Some(Inst::LocalAddr(s)) => {
                if marked.contains(s) {
                    out.insert(*s);
                }
            }
            Some(Inst::Phi { incoming, .. }) => work.extend(incoming.iter().map(|&(_, x)| x)),
            Some(Inst::Copy { value, .. }) => work.push(*value),
            Some(Inst::BinopI {
                op: BinOp::Add | BinOp::Sub,
                lhs,
                ..
            }) => work.push(*lhs),
            Some(Inst::ParamRef { .. } | Inst::ImmData(_)) => {}
            _ => return marked,
        }
    }
    out
}

/// A multi-block splice a round takes: the call site, its callee, the
/// argument addresses [`splice_arg_addresses`] bound, the site's return
/// slot, and the frame region the callee's slots take.
struct Site<'a> {
    block: usize,
    call_pc: u32,
    callee: Callee<'a>,
    args: Vec<ValueId>,
    ret_slot: i64,
    region_base: i64,
}

/// What a site's splice derives before the emission, and the ids the
/// counting pass assigns it.
struct SitePlan<'a> {
    callee: &'a FunctionSsa,
    facts: &'a CalleeFacts,
    call_pc: u32,
    args: &'a [ValueId],
    ret_slot: i64,
    region_base: i64,
    needed: i64,
    ret_pieces: Option<Vec<(u32, u32)>>,
    ret_align: u32,
    held_ends: BTreeSet<i64>,
    param_slot_copy: Vec<(i64, usize, u32)>,
    param_slot_arg: BTreeMap<i64, usize>,
    param_cell_reloc: BTreeMap<i64, i64>,
    returned_ends: Vec<i64>,
    use_join: bool,
    agg_map: Vec<u32>,
    /// The caller row the callee's first jump-table row becomes.
    jt_base: u32,
    /// The caller block id of the callee's entry block.
    callee_base: u32,
    /// The block the call's continuation opens, which the returns reach.
    postfix_id: u32,
    join_id: u32,
    pieces_base: u32,
    agg_join_phi: ValueId,
    callee_remap: Vec<ValueId>,
}

impl<'a> SitePlan<'a> {
    fn new(site: &'a Site<'a>, original: &mut FunctionSsa, whole_vector: u32, fresh: bool) -> Self {
        let Callee {
            body: callee,
            facts,
        } = site.callee;
        // For an aggregate-returning callee the postfix block opens with a
        // per-field copy from the returned address into the caller's return
        // slot -- the register transfer a non-inlined call performs. The call
        // result has no scalar value (the caller reads its own slot), so
        // `remap[call_pc]` stays NO_VALUE.
        let ret_pieces = callee
            .ret_agg
            .map(|i| agg_pieces(&callee.agg_descs[i as usize], whole_vector));
        // The pieces are read from the caller's object, so its own
        // alignment bounds each read; the return slot they land in is a
        // frame slot and needs no bound.
        let ret_align = callee
            .ret_agg
            .map_or(0, |i| callee.agg_descs[i as usize].align);
        // The callee ends a returned object's lifetime ahead of its `Return`,
        // which reads it out of line; spliced, the postfix copy reads it, so
        // its markers move to follow the copy.
        let held_ends = if ret_pieces.is_some() {
            returned_marked_slots(callee)
        } else {
            BTreeSet::new()
        };
        // Frame slots holding a register-passed struct parameter's bytes,
        // mapped to (parameter index, layout). The cell relocates into the
        // caller frame with the callee's other own locals; the prefix copies
        // the argument into it, which is what the prologue does out of line.
        // `splice_arg_addresses` normalized each such argument to the address
        // of the caller's copy, so it is the copy's source. A cell the body
        // never names is unobservable and takes no copy.
        let names_slot = |s: i64| {
            callee.insts.iter().any(|i| match i {
                Inst::LocalAddr(o)
                | Inst::LoadLocal { off: o, .. }
                | Inst::StoreLocal { off: o, .. } => *o == s,
                _ => false,
            })
        };
        let param_slot_copy: Vec<(i64, usize, u32)> = if needs_param_agg_copy(callee) {
            callee
                .param_aggs
                .iter()
                .enumerate()
                .filter_map(|(i, a)| a.map(|d| (i, d)))
                .filter_map(|(i, d)| callee.param_local_slots.get(i).map(|&s| (s, i, d)))
                .filter(|&(s, ..)| s != 0 && names_slot(s))
                .collect()
        } else {
            Vec::new()
        };
        // Cells with no copy bind to the caller's argument instead; the body's
        // `LocalAddr(slot)` reads resolve to it and no instruction is emitted.
        let param_slot_arg: BTreeMap<i64, usize> = if param_slot_copy.is_empty() {
            callee
                .param_aggs
                .iter()
                .enumerate()
                .filter(|(_, a)| a.is_some())
                .filter_map(|(i, _)| callee.param_local_slots.get(i).map(|&s| (s, i)))
                .filter(|&(s, _)| s != 0)
                .collect()
        } else {
            BTreeMap::new()
        };
        // Multiple returns route through a synthetic join block appended after
        // the callee blocks; its phi merges the per-return values -- for an
        // aggregate return, the per-return result addresses the postfix copy
        // reads. A void multi-return has no value to merge and needs no join.
        // A single return keeps the direct `Jmp(postfix)`.
        let n_returns = (callee.blocks.iter())
            .filter(|b| matches!(b.terminator, Terminator::Return(_)))
            .count();
        let non_void_return =
            (callee.blocks.iter()).any(|b| matches!(b.terminator, Terminator::Return(Some(_))));
        let region_base = site.region_base;
        // Frame-kept parameter cells -- the cell's address is taken, an access
        // is volatile, or an access whose value the body consumes -- relocate
        // into fresh caller slots below the callee's relocated own locals. A
        // spilled cell's kept prologue spill (`StoreLocal` of the `ParamRef`,
        // first access by construction) initializes the relocated cell with
        // the remapped argument value; a materialized cell has no spill and
        // the prefix synthesizes that store instead. A cell touched only by
        // dead non-volatile accesses keeps the established drop.
        let param_cell_reloc: BTreeMap<i64, i64> = (facts.relocated.iter())
            .enumerate()
            .map(|(i, &s)| (s, -(region_base + callee.locals + i as i64 + 1)))
            .collect();
        // The callee's objects end when it returns (C99 6.2.4p2). In slots of
        // their own, those reached through an address that state no end of
        // their own state it at the head of the continuation, so the repack
        // bounds them as the shared region did.
        let returned_ends: Vec<i64> = if fresh {
            let marked: BTreeSet<i64> = (callee.insts.iter())
                .filter_map(|i| match *i {
                    Inst::LifetimeEnd(s) => Some(s),
                    _ => None,
                })
                .collect();
            (callee.insts.iter())
                .filter_map(|i| match *i {
                    Inst::LocalAddr(s) if marked.contains(&s) || held_ends.contains(&s) => None,
                    Inst::LocalAddr(s) if s < 0 => Some(s - region_base),
                    Inst::LocalAddr(s) => param_cell_reloc.get(&s).copied(),
                    _ => None,
                })
                .collect::<BTreeSet<i64>>()
                .into_iter()
                .collect()
        } else {
            Vec::new()
        };
        SitePlan {
            callee,
            facts,
            call_pc: site.call_pc,
            args: &site.args,
            ret_slot: site.ret_slot,
            region_base,
            needed: callee.locals + facts.relocated.len() as i64,
            ret_pieces,
            ret_align,
            held_ends,
            param_slot_copy,
            param_slot_arg,
            param_cell_reloc,
            returned_ends,
            use_join: n_returns > 1 && non_void_return,
            agg_map: merge_used_agg_descs(&mut original.agg_descs, callee),
            jt_base: 0,
            callee_base: 0,
            postfix_id: 0,
            join_id: 0,
            pieces_base: 0,
            agg_join_phi: NO_VALUE,
            callee_remap: vec![NO_VALUE; callee.insts.len()],
        }
    }

    /// The argument a live callee instruction stands for, taking no
    /// instruction of its own: a parameter read at its full width, through
    /// its `ParamRef` or its forwarded cell, and a bound parameter cell's
    /// address.
    fn stands_for_arg(&self, ce_pc: usize) -> Option<usize> {
        match &self.callee.insts[ce_pc] {
            Inst::ParamRef { idx, kind } if param_read_insts(*kind) == 0 => Some(*idx as usize),
            Inst::LoadLocal {
                disp: 0, off, kind, ..
            } if self.facts.forwarded.contains(off) && param_read_insts(*kind) == 0 => {
                Some((*off - 2) as usize)
            }
            Inst::LocalAddr(s) => self.param_slot_arg.get(s).copied(),
            _ => None,
        }
    }

    /// Point each instruction that stands for an argument, and a result
    /// that is one, at the id `remap` holds for it; whether any moved. An
    /// argument that is another site's result has its id once that site is
    /// counted, which block order places on either side of this one.
    fn settle_arguments(&mut self, remap: &mut [ValueId]) -> bool {
        let callee = self.callee;
        let mut moved = false;
        for ce_pc in callee.blocks.iter().flat_map(|b| b.inst_range.clone()) {
            let ce_pc = ce_pc as usize;
            if !self.facts.live[ce_pc] {
                continue;
            }
            if let Some(i) = self.stands_for_arg(ce_pc) {
                let arg = self.args.get(i).map_or(NO_VALUE, |&a| map_v(a, remap));
                moved |= core::mem::replace(&mut self.callee_remap[ce_pc], arg) != arg;
            }
        }
        if self.ret_pieces.is_none() && !self.use_join {
            for cblock in &callee.blocks {
                if let Terminator::Return(v) = cblock.terminator {
                    let result = map_ret(v, &self.callee_remap);
                    moved |=
                        core::mem::replace(&mut remap[self.call_pc as usize], result) != result;
                }
            }
        }
        moved
    }

    /// Assign ids to the callee body's instructions from `at`, as the
    /// emission will issue them, and the call's result; `remap` holds the
    /// caller's ids, which the arguments read.
    fn count_body(&mut self, remap: &mut [ValueId], at: &mut u32) {
        let callee = self.callee;
        let counted_args: Vec<ValueId> = self.args.iter().map(|&a| map_v(a, remap)).collect();
        for cblock in &callee.blocks {
            for ce_pc in cblock.inst_range.clone() {
                let slot = &mut self.callee_remap[ce_pc as usize];
                // Dropped by the emission; reserve no id.
                if !self.facts.live[ce_pc as usize] {
                    *slot = NO_VALUE;
                    continue;
                }
                let mut take = || {
                    *at += 1;
                    *at - 1
                };
                *slot = match &callee.insts[ce_pc as usize] {
                    Inst::ParamRef { idx, kind } => {
                        let arg = counted_args.get(*idx as usize).copied().unwrap_or(NO_VALUE);
                        if param_read_insts(*kind) == 0 {
                            arg
                        } else {
                            take()
                        }
                    }
                    // A forwarded parameter cell's read takes the same
                    // width conversion against the call-site argument.
                    Inst::LoadLocal {
                        disp: 0, off, kind, ..
                    } if self.facts.forwarded.contains(off) => {
                        let arg =
                            (counted_args.get((*off - 2) as usize).copied()).unwrap_or(NO_VALUE);
                        if param_read_insts(*kind) == 0 {
                            arg
                        } else {
                            take()
                        }
                    }
                    // A bound parameter cell resolves to the caller's
                    // argument; no instruction is emitted for it.
                    Inst::LocalAddr(s) if self.param_slot_arg.contains_key(s) => counted_args
                        .get(self.param_slot_arg[s])
                        .copied()
                        .unwrap_or(NO_VALUE),
                    Inst::LocalAddr(s) if *s < 0 || *s >= 2 => take(),
                    Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. }
                        if *off < 0 || self.param_cell_reloc.contains_key(off) =>
                    {
                        take()
                    }
                    // A callee object's marker moves with the object. The
                    // region's other occupants are the objects of splices
                    // that ran before this one or run after it, never
                    // during it, so the end it states holds for them too.
                    // A returned object's marker follows the postfix copy.
                    Inst::LifetimeEnd(off) if *off < 0 && !self.held_ends.contains(off) => take(),
                    Inst::LoadLocal { .. }
                    | Inst::StoreLocal { .. }
                    | Inst::AllocaInit(_)
                    | Inst::LifetimeEnd(_) => NO_VALUE,
                    _ => take(),
                };
            }
        }
        // The call result. One return maps directly; multiple feed the join
        // phi one past the spliced callee body. A void multi-return has no
        // value. An aggregate return has no scalar result either -- the
        // postfix copy writes the caller's return slot -- but its
        // multi-return join phi (over the result addresses) sits at the
        // same reserved id.
        if self.ret_pieces.is_some() {
            if self.use_join {
                self.agg_join_phi = *at;
            }
        } else if self.use_join {
            remap[self.call_pc as usize] = *at;
        } else {
            for cblock in &callee.blocks {
                if let Terminator::Return(v) = cblock.terminator {
                    remap[self.call_pc as usize] = map_ret(v, &self.callee_remap);
                }
            }
        }
        if self.use_join {
            *at += 1;
        }
    }

    /// The address the aggregate-return copy reads: the single Return's
    /// mapped result address, or the join phi merging the per-return ones.
    fn agg_ret_src(&self) -> ValueId {
        if self.ret_pieces.is_none() {
            return NO_VALUE;
        }
        if self.use_join {
            return self.agg_join_phi;
        }
        let mut src = NO_VALUE;
        for cblock in &self.callee.blocks {
            if let Terminator::Return(v) = cblock.terminator {
                src = map_ret(v, &self.callee_remap);
            }
        }
        src
    }
}

/// The instruction stream a splice builds, with its parallel tables.
#[derive(Default)]
struct Emitted {
    insts: Vec<Inst>,
    src: Vec<crate::c5::ir::InstSrc>,
    f32: Vec<bool>,
}

impl Emitted {
    fn push(&mut self, inst: Inst, f32: bool) -> ValueId {
        self.insts.push(inst);
        self.src.push(crate::c5::ir::InstSrc::default());
        self.f32.push(f32);
        self.len() - 1
    }

    fn len(&self) -> u32 {
        self.insts.len() as u32
    }
}

/// Append one site's callee body to `out` and its blocks to `new_blocks`,
/// each instruction translated into the caller's values, frame and block
/// numbering; a multi-return callee ends in the join phi and the jump to
/// the postfix.
fn emit_callee_body(
    p: &mut SitePlan<'_>,
    out: &mut Emitted,
    remap: &[ValueId],
    new_blocks: &mut Vec<Block>,
) {
    let callee = p.callee;
    let remapped_args: Vec<ValueId> = p.args.iter().map(|&a| map_v(a, remap)).collect();
    let shift = |b: BlockId| b + p.callee_base;
    let mut phi_incoming: Vec<(BlockId, ValueId)> = Vec::new();
    for (ci, cblock) in callee.blocks.iter().enumerate() {
        let block_start = out.len();
        for ce_pc in cblock.inst_range.clone() {
            // A superseded arena entry the emit issues nothing for.
            if !p.facts.live[ce_pc as usize] {
                p.callee_remap[ce_pc as usize] = NO_VALUE;
                continue;
            }
            let cinst = &callee.insts[ce_pc as usize];
            let f32 = (callee.f32_values.get(ce_pc as usize).copied()).unwrap_or(false);
            let relocated = |off: i64| {
                if off < 0 {
                    off - p.region_base
                } else {
                    p.param_cell_reloc[&off]
                }
            };
            let id = match cinst {
                // Reproduce the phi in the caller: incoming values route
                // through `callee_remap`; predecessor block ids shift into
                // the caller's numbering.
                Inst::Phi { incoming, kind } => {
                    let incoming = (incoming.iter())
                        .map(|&(pred, v)| (shift(pred), map_v(v, &p.callee_remap)))
                        .collect();
                    out.push(
                        Inst::Phi {
                            incoming,
                            kind: *kind,
                        },
                        f32,
                    )
                }
                Inst::ParamRef { idx, kind } => {
                    let arg = remapped_args
                        .get(*idx as usize)
                        .copied()
                        .unwrap_or(NO_VALUE);
                    splice_param_ref(
                        *kind,
                        arg,
                        crate::c5::ir::InstSrc::default(),
                        &mut out.insts,
                        &mut out.src,
                        &mut out.f32,
                    )
                }
                // A forwarded parameter cell: the argument value the
                // caller would have placed in its outgoing stack slot,
                // taking the read's width conversion.
                Inst::LoadLocal {
                    disp: 0, off, kind, ..
                } if p.facts.forwarded.contains(off) => {
                    let arg = (remapped_args.get((*off - 2) as usize).copied()).unwrap_or(NO_VALUE);
                    splice_param_ref(
                        *kind,
                        arg,
                        crate::c5::ir::InstSrc::default(),
                        &mut out.insts,
                        &mut out.src,
                        &mut out.f32,
                    )
                }
                // A bound parameter cell resolves to the caller's
                // argument, mirroring the counting pass.
                Inst::LocalAddr(s) if p.param_slot_arg.contains_key(s) => {
                    (remapped_args.get(p.param_slot_arg[s]).copied()).unwrap_or(NO_VALUE)
                }
                // A relocated slot access: a callee own local (negative)
                // shifts below the caller's own locals; a materialized
                // parameter cell takes its fresh slot from
                // `param_cell_reloc`. The remaining cells (0, 1, dead
                // parameter spills) and the alloca init carry no live
                // value into the body and are dropped.
                Inst::LocalAddr(s) if *s < 0 || *s >= 2 => {
                    out.push(Inst::LocalAddr(relocated(*s)), false)
                }
                Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile,
                } if *off < 0 || p.param_cell_reloc.contains_key(off) => out.push(
                    Inst::LoadLocal {
                        off: relocated(*off),
                        disp: *disp,
                        kind: *kind,
                        volatile: *volatile,
                    },
                    f32,
                ),
                Inst::StoreLocal {
                    off,
                    disp,
                    value,
                    kind,
                    volatile,
                    ..
                } if *off < 0 || p.param_cell_reloc.contains_key(off) => out.push(
                    Inst::StoreLocal {
                        off: relocated(*off),
                        disp: *disp,
                        value: map_v(*value, &p.callee_remap),
                        kind: *kind,
                        volatile: *volatile,
                        nsw: false,
                    },
                    false,
                ),
                Inst::LifetimeEnd(off) if *off < 0 && !p.held_ends.contains(off) => {
                    out.push(Inst::LifetimeEnd(off - p.region_base), false)
                }
                Inst::LoadLocal { .. }
                | Inst::StoreLocal { .. }
                | Inst::AllocaInit(_)
                | Inst::LifetimeEnd(_) => NO_VALUE,
                _ => {
                    match rewrite_callee_inst(cinst, &remapped_args, &p.callee_remap, &p.agg_map) {
                        // A nested call's aggregate-return slot is a callee
                        // own local; it takes the region shift its `LocalAddr`
                        // readers take just above.
                        Some(mut translated) => {
                            shift_ret_slot(&mut translated, p.region_base);
                            out.push(translated, f32)
                        }
                        None => continue,
                    }
                }
            };
            p.callee_remap[ce_pc as usize] = id;
        }
        let terminator = match cblock.terminator {
            Terminator::Jmp(b) => Terminator::Jmp(shift(b)),
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => Terminator::Bz {
                cond: map_v(cond, &p.callee_remap),
                target: shift(target),
                fall_through: shift(fall_through),
            },
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => Terminator::Bnz {
                cond: map_v(cond, &p.callee_remap),
                target: shift(target),
                fall_through: shift(fall_through),
            },
            Terminator::Return(v) => {
                let rv = map_ret(v, &p.callee_remap);
                if p.use_join {
                    phi_incoming.push((shift(ci as u32), rv));
                    Terminator::Jmp(p.join_id)
                } else {
                    // An aggregate return leaves the call's remap at
                    // NO_VALUE: the postfix copy reads `rv` and the
                    // caller consumes its own return slot.
                    debug_assert!(
                        p.ret_pieces.is_some() || remap[p.call_pc as usize] == rv,
                        "the counting pass mapped the call to its return"
                    );
                    Terminator::Jmp(p.postfix_id)
                }
            }
            // A block sealed after a noreturn call: no successor, no
            // value; carry it through unchanged (no block id to shift).
            Terminator::Unreachable => Terminator::Unreachable,
            Terminator::TailExt(_) => unreachable!("filter rejects TailExt"),
            Terminator::GotoIndirect { .. } => {
                unreachable!("filter rejects GotoIndirect")
            }
            // The callee row is appended after the caller's own rows in
            // `merged_jump_tables`; the successors it names shift into
            // caller space there. A switch's index operand remaps like
            // any other; an asm template's label refs resolve through
            // the row at emit.
            Terminator::JumpTable { idx, table } => Terminator::JumpTable {
                idx: map_v(idx, &p.callee_remap),
                table: p.jt_base + table,
            },
            Terminator::AsmGoto { table } => Terminator::AsmGoto {
                table: p.jt_base + table,
            },
        };
        new_blocks.push(Block {
            start_pc: 0,
            term_src: cblock.term_src,
            inst_range: block_start..out.len(),
            terminator,
        });
    }
    // Multi-return join: a phi merges each return's value into the call
    // result, then branches to the postfix. The phi lands one id past
    // the spliced callee body, matching the counting pass; a floating
    // result joins in the FP file (`fp_join_kind`).
    if p.use_join {
        let kind = match callee.ret_is_fp && callee.ret_agg.is_none() {
            true => fp_join_kind(callee).unwrap_or(LoadKind::I64),
            false => LoadKind::I64,
        };
        let phi_id = out.push(
            Inst::Phi {
                incoming: phi_incoming,
                kind,
            },
            kind == LoadKind::F32,
        );
        debug_assert_eq!(
            phi_id,
            if p.ret_pieces.is_some() {
                p.agg_join_phi
            } else {
                remap[p.call_pc as usize]
            }
        );
        new_blocks.push(Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: phi_id..out.len(),
            terminator: Terminator::Jmp(p.postfix_id),
        });
    }
}

/// Splice every site of a round into `caller` in one rebuild of its body.
/// A site splits its block at the call: the instructions ahead of it end in
/// a jump into the callee's body, appended after the caller's blocks, and
/// the instructions after it open a block the callee's returns reach; the
/// block's last such part carries its terminator. Blocks keep their order
/// and tile the tape in it. `sites` are in block and instruction order, and
/// each has its frame region placed.
fn splice_sites(caller: &mut FunctionSsa, sites: &[Site<'_>], whole_vector: u32, fresh: bool) {
    let n_caller = caller.blocks.len();
    let mut original = core::mem::take(caller);
    // A block's entry keeps its own place; each site in it adds the block
    // its continuation opens, and the block's out-edges leave from its last.
    let mut sites_in = vec![0u32; n_caller];
    for s in sites {
        sites_in[s.block] += 1;
    }
    let mut entry = vec![0u32; n_caller];
    let mut next = 0u32;
    for (b, id) in entry.iter_mut().enumerate() {
        *id = next;
        next += 1 + sites_in[b];
    }
    let entry_of = |b: u32| entry[b as usize];
    let out_of = |b: u32| entry[b as usize] + sites_in[b as usize];
    let mut plans: Vec<SitePlan<'_>> = Vec::with_capacity(sites.len());
    let mut by_block: Vec<Vec<usize>> = vec![Vec::new(); n_caller];
    let (mut callee_base, mut jt_base) = (next, original.jump_tables.len() as u32);
    for s in sites {
        let mut p = SitePlan::new(s, &mut original, whole_vector, fresh);
        p.postfix_id = entry[s.block] + 1 + by_block[s.block].len() as u32;
        p.callee_base = callee_base;
        p.join_id = callee_base + p.callee.blocks.len() as u32;
        p.jt_base = jt_base;
        callee_base = p.join_id + u32::from(p.use_join);
        jt_base += p.callee.jump_tables.len() as u32;
        by_block[s.block].push(plans.len());
        plans.push(p);
    }
    let map_term = |term: Terminator, remap: &[ValueId]| -> Terminator {
        match term {
            Terminator::Jmp(b) => Terminator::Jmp(entry_of(b)),
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => Terminator::Bz {
                cond: map_v(cond, remap),
                target: entry_of(target),
                fall_through: entry_of(fall_through),
            },
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => Terminator::Bnz {
                cond: map_v(cond, remap),
                target: entry_of(target),
                fall_through: entry_of(fall_through),
            },
            Terminator::Return(v) => Terminator::Return(v.map(|v| map_v(v, remap))),
            Terminator::TailExt(x) => Terminator::TailExt(x),
            Terminator::Unreachable => Terminator::Unreachable,
            Terminator::GotoIndirect { target } => Terminator::GotoIndirect {
                target: map_v(target, remap),
            },
            // The caller's own asm-goto and switch rows are shifted in
            // `merged_jump_tables` with the table index kept, so both
            // terminators carry their index through unchanged.
            Terminator::AsmGoto { table } => Terminator::AsmGoto { table },
            Terminator::JumpTable { idx, table } => Terminator::JumpTable {
                idx: map_v(idx, remap),
                table,
            },
        }
    };

    // Neither block array is ordered definitions-before-uses, and a call
    // result's mapping only materializes when its callee's Return is
    // spliced, after the caller blocks reading it are emitted. The emission
    // order and the per-site emit counts never depend on mapped values, so
    // every new id is position arithmetic: assign the complete value maps up
    // front, then emit once. The emission re-derives each id and
    // debug-asserts it matches the assignment.
    let mut remap: Vec<ValueId> = vec![NO_VALUE; original.insts.len()];
    let mut at: u32 = 0;
    for (b, block) in original.blocks.iter().enumerate() {
        let mut pc = block.inst_range.start;
        for &i in &by_block[b] {
            let p = &mut plans[i];
            for q in pc..p.call_pc {
                remap[q as usize] = at;
                at += 1;
            }
            // The by-value aggregate parameter copies close the prefix block
            // (a `LocalAddr` of the relocated cell plus the `Mcpy` per
            // parameter), then one synthesized initializing store per
            // materialized cell.
            at += 2 * p.param_slot_copy.len() as u32 + p.facts.materialized.len() as u32;
            // The aggregate-return copy opens the continuation: one
            // `LocalAddr(ret_slot)` plus a load and a store per piece.
            if let Some(pieces) = &p.ret_pieces {
                p.pieces_base = at;
                at += 1 + 2 * pieces.len() as u32 + p.held_ends.len() as u32;
            }
            at += p.returned_ends.len() as u32;
            pc = p.call_pc + 1;
        }
        for q in pc..block.inst_range.end {
            remap[q as usize] = at;
            at += 1;
        }
    }
    for p in plans.iter_mut() {
        p.count_body(&mut remap, &mut at);
    }
    // A site counted ahead of the one whose result it takes as an argument
    // read no id for it, and a result that is such an argument follows it:
    // settle until none moves. A result is no argument of its own call, so
    // each round fixes at least one site.
    for _ in 0..plans.len() {
        if !plans
            .iter_mut()
            .fold(false, |moved, p| p.settle_arguments(&mut remap) | moved)
        {
            break;
        }
    }

    let mut out = Emitted {
        insts: Vec::with_capacity(at as usize),
        src: Vec::with_capacity(at as usize),
        f32: Vec::with_capacity(at as usize),
    };
    let mut new_blocks: Vec<Block> = Vec::with_capacity(callee_base as usize);
    let emit_caller_inst = |pc: u32, out: &mut Emitted, original: &mut FunctionSsa| {
        let src = (original.inst_src.get(pc as usize).copied()).unwrap_or_default();
        let f32 = (original.f32_values.get(pc as usize).copied()).unwrap_or(false);
        // The emission runs once and `original` is dropped afterward: move
        // the instruction out rather than deep-cloning its operand vectors.
        let mut mapped = core::mem::replace(&mut original.insts[pc as usize], Inst::Imm(0));
        remap_inst_operands(&mut mapped, &remap);
        // `&&label` names a block, not a value, so the value remap leaves it
        // alone; it moves with the block-id shift.
        if let Inst::BlockAddr(b) = &mut mapped {
            *b = entry_of(*b);
        }
        debug_assert_eq!(remap[pc as usize], out.len());
        out.insts.push(mapped);
        out.src.push(src);
        out.f32.push(f32);
    };
    for b in 0..n_caller {
        let block = original.blocks[b].clone();
        let mut pc = block.inst_range.start;
        let mut part_start = out.len();
        let mut start_pc = block.start_pc;
        for &i in &by_block[b] {
            let p = &plans[i];
            for q in pc..p.call_pc {
                emit_caller_inst(q, &mut out, &mut original);
            }
            // The prologue's copy of each by-value aggregate argument into
            // the parameter's cell, reproduced here because the splice
            // removes the prologue. C99 6.5.2.2p4: the parameter holds the
            // argument's value as of the call, so the body must not read the
            // caller's object -- which a write through another pointer into
            // it would change.
            for &(slot, i, desc) in &p.param_slot_copy {
                let src = (p.args.get(i).map(|&a| map_v(a, &remap))).unwrap_or(NO_VALUE);
                let d = &p.callee.agg_descs[desc as usize];
                let dst = out.push(Inst::LocalAddr(slot - p.region_base), false);
                // The type's alignment is the bound both endpoints are known
                // to meet: the destination is a frame slot and the source is
                // the caller's object of this type.
                out.push(
                    Inst::Mcpy {
                        dst,
                        src,
                        size: d.size as i64,
                        align: d.align,
                    },
                    false,
                );
            }
            // The initializing store a materialized cell's missing prologue
            // spill would have provided: the argument occupies its outgoing
            // stack slot as a full eight-byte value, so an I64 store of the
            // call-site argument reproduces the cell's entry state.
            for &cell in p.facts.materialized.iter() {
                let value = (p.args.get((cell - 2) as usize))
                    .map(|&a| map_v(a, &remap))
                    .unwrap_or(NO_VALUE);
                out.push(
                    Inst::StoreLocal {
                        off: p.param_cell_reloc[&cell],
                        disp: 0,
                        value,
                        kind: StoreKind::I64,
                        volatile: false,
                        nsw: false,
                    },
                    false,
                );
            }
            new_blocks.push(Block {
                start_pc,
                term_src: Default::default(),
                inst_range: part_start..out.len(),
                terminator: Terminator::Jmp(p.callee_base),
            });
            part_start = out.len();
            start_pc = 0;
            // Aggregate-return copy: read each piece from the returned
            // address and store it into the caller's return slot. All loads
            // precede all stores so an overlapping source (the callee
            // returning through a pointer into the caller's own slot) copies
            // correctly, matching the register transfer of a non-inlined call.
            if let Some(pieces) = &p.ret_pieces {
                debug_assert_eq!(out.len(), p.pieces_base);
                let src = p.agg_ret_src();
                let la = out.push(Inst::LocalAddr(p.ret_slot), false);
                let loaded: Vec<ValueId> = (pieces.iter())
                    .map(|&(off, size)| {
                        out.push(
                            Inst::Load {
                                addr: src,
                                disp: off as i32,
                                kind: piece_kinds(size).0,
                                volatile: false,
                                align: piece_align(p.ret_align, off, size),
                                pc_rel: false,
                            },
                            false,
                        )
                    })
                    .collect();
                for (&(off, size), &lv) in pieces.iter().zip(&loaded) {
                    out.push(
                        Inst::Store {
                            addr: la,
                            disp: off as i32,
                            value: lv,
                            kind: piece_kinds(size).1,
                            volatile: false,
                            align: 0,
                            pc_rel: false,
                        },
                        false,
                    );
                }
                for &s in &p.held_ends {
                    out.push(Inst::LifetimeEnd(s - p.region_base), false);
                }
            }
            for &s in &p.returned_ends {
                out.push(Inst::LifetimeEnd(s), false);
            }
            pc = p.call_pc + 1;
        }
        for q in pc..block.inst_range.end {
            emit_caller_inst(q, &mut out, &mut original);
        }
        let terminator = map_term(block.terminator, &remap);
        new_blocks.push(Block {
            start_pc,
            term_src: block.term_src,
            inst_range: part_start..out.len(),
            terminator,
        });
    }

    // Splice every callee body, in site order. A multi-return callee
    // collects each return's (predecessor block, value) for the join phi
    // emitted after its body.
    let callee_insts_start = out.len();
    for p in plans.iter_mut() {
        emit_callee_body(p, &mut out, &remap, &mut new_blocks);
    }
    debug_assert_eq!(out.len(), at);

    // A caller phi's predecessor is the block an edge leaves: a spliced
    // block's out-edges now leave from its last continuation. Spliced
    // callee phis had their predecessors mapped at emission.
    for inst in out.insts[..callee_insts_start as usize].iter_mut() {
        if let Inst::Phi { incoming, .. } = inst {
            for (pred, _) in incoming.iter_mut() {
                *pred = out_of(*pred);
            }
        }
    }

    // Carry both the caller's own and the spliced callees' cross-TU symbol
    // references onto their new value-ids. The symbol indices are
    // translation-unit parser symbols, valid in the merged function because
    // each callee is in the same unit. A spliced call maps to its callee's
    // return value, which is not a call: its own entry goes with it.
    let carry = |refs: &[(u32, u32)], m: &[ValueId], out: &mut Vec<(u32, u32)>| {
        for &(vid, sym) in refs {
            let nv = map_v(vid, m);
            if nv != NO_VALUE {
                out.push((nv, sym));
            }
        }
    };
    let spliced_calls: BTreeSet<u32> = plans.iter().map(|p| p.call_pc).collect();
    original
        .extern_call_refs
        .retain(|(vid, _)| !spliced_calls.contains(vid));
    let mut call_refs = Vec::new();
    let mut code_refs = Vec::new();
    let mut data_refs = Vec::new();
    let mut tls_refs = Vec::new();
    carry(&original.extern_call_refs, &remap, &mut call_refs);
    carry(&original.extern_imm_code_refs, &remap, &mut code_refs);
    carry(&original.extern_imm_data_refs, &remap, &mut data_refs);
    carry(&original.extern_tls_refs, &remap, &mut tls_refs);
    for p in &plans {
        carry(&p.callee.extern_call_refs, &p.callee_remap, &mut call_refs);
        carry(
            &p.callee.extern_imm_code_refs,
            &p.callee_remap,
            &mut code_refs,
        );
        carry(
            &p.callee.extern_imm_data_refs,
            &p.callee_remap,
            &mut data_refs,
        );
        carry(&p.callee.extern_tls_refs, &p.callee_remap, &mut tls_refs);
    }

    let frame = merge_frames(&mut original, &plans);

    // The caller's own rows -- switch tables and asm-goto edge lists alike
    // -- name block entries; each callee's rows follow, shifted into its
    // block space, at the row its terminators index.
    let mut merged_jump_tables: Vec<Vec<BlockId>> = (original.jump_tables.iter())
        .map(|row| row.iter().map(|&b| entry_of(b)).collect())
        .collect();
    for p in &plans {
        for row in &p.callee.jump_tables {
            merged_jump_tables.push(row.iter().map(|&b| b + p.callee_base).collect());
        }
    }

    // A block's predicted branch is its terminator's, which its last part
    // carries.
    let mut predicted = vec![None; new_blocks.len()];
    for b in 0..n_caller {
        predicted[out_of(b as u32) as usize] = original.predicted.get(b).copied().flatten();
    }
    for p in &plans {
        for ci in 0..p.callee.blocks.len() {
            predicted[(p.callee_base + ci as u32) as usize] =
                p.callee.predicted.get(ci).copied().flatten();
        }
    }
    let mut out_insts = out.insts;
    if out_insts.capacity() > out_insts.len() + (out_insts.len() >> 3) {
        out_insts.shrink_to_fit();
    }
    let out_src = if original.inst_src.is_empty() && out.src.iter().all(|s| s.line == 0) {
        Vec::new()
    } else {
        let mut s = out.src;
        if s.capacity() > s.len() + (s.len() >> 3) {
            s.shrink_to_fit();
        }
        s
    };
    let out_f32 = if original.f32_values.is_empty() && out.f32.iter().all(|&b| !b) {
        Vec::new()
    } else {
        let mut f = out.f32;
        if f.capacity() > f.len() + (f.len() >> 3) {
            f.shrink_to_fit();
        }
        f
    };
    if new_blocks.capacity() > new_blocks.len() + (new_blocks.len() >> 3) {
        new_blocks.shrink_to_fit();
    }
    *caller = FunctionSsa {
        name: original.name,
        ent_pc: original.ent_pc,
        end_pc: original.end_pc,
        locals: frame.locals,
        // Neither side of an inline holds a `__try` region.
        seh_scopes: Vec::new(),
        block_seh: Vec::new(),
        predicted,
        funclet_slots: Vec::new(),
        // The caller's frame now holds the callees' automatic objects, so it
        // inherits their stack-protector classification.
        ssp: frame.ssp,
        n_params: original.n_params,
        is_variadic: original.is_variadic,
        is_inline: original.is_inline,
        is_always_inline: original.is_always_inline,
        is_noinline: original.is_noinline,
        section: original.section,
        patchable_entry: original.patchable_entry,
        type_hash: original.type_hash,
        no_instrument: original.no_instrument,
        no_stack_protector: original.no_stack_protector,
        is_naked: original.is_naked,
        is_noreturn: original.is_noreturn,
        conv: original.conv,
        general_regs_only: original.general_regs_only,
        tls_dynamic: original.tls_dynamic,
        is_weak: original.is_weak,
        is_internal: original.is_internal,
        const_params: original.const_params,
        restrict_params: original.restrict_params,
        insts: out_insts.into(),
        inst_src: out_src,
        blocks: new_blocks.into(),
        use_counts: Default::default(),
        settled: Default::default(),
        cfg: Default::default(),
        extern_call_refs: call_refs,
        extern_imm_code_refs: code_refs,
        extern_imm_data_refs: data_refs,
        extern_tls_refs: tls_refs,
        f32_values: out_f32.into(),
        // Rebuilt by `passes::narrow` after the pipeline settles.
        cmp32: Default::default(),
        div32: Default::default(),
        low_word_tests: Vec::new(),
        param_fp_mask: original.param_fp_mask,
        param_widths: original.param_widths,
        // The caller's own layouts, plus the callees' (merged above so a
        // spliced call's `arg_aggs` can name them).
        agg_descs: original.agg_descs,
        param_aggs: original.param_aggs,

        param_local_slots: original.param_local_slots,
        ret_agg: original.ret_agg,
        sve_pcs: original.sve_pcs,
        ret_is_fp: original.ret_is_fp,
        ret_type_tag: original.ret_type_tag,
        ret_low_word: original.ret_low_word,
        indirect_result_slot: original.indirect_result_slot,
        computed_goto_targets: (original.computed_goto_targets.iter())
            .map(|&b| entry_of(b))
            .collect(),
        label_data_relocs: (original.label_data_relocs.iter())
            .map(|r| crate::c5::ir::LabelDataReloc {
                block: entry_of(r.block),
                ..*r
            })
            .collect(),
        jump_tables: merged_jump_tables.into(),
        synthetic_base: original.synthetic_base,
        multi_cell_slots: frame.multi_cell_slots,
        array_slots: frame.array_slots,
        vector_objects: frame.vector_objects,
        // The callee's parameters are the call's arguments here.
        owned_params: original.owned_params,
        over_aligned: frame.over_aligned,
        frame_align: frame.frame_align,
        realign_region_bytes: frame.realign_region_bytes,
        // The candidate filter rejects returns-twice callees, so only the
        // caller's own flag can be set here.
        has_returns_twice_call: original.has_returns_twice_call,
        did_unroll: original.did_unroll,
        did_inline: original.did_inline,
        frees_rbp: original.frees_rbp,
        fenv_access: frame.fenv_access,
    };
}

/// The caller's frame records with the spliced callees' merged in.
struct MergedFrame {
    locals: i64,
    multi_cell_slots: Vec<(i64, i64)>,
    array_slots: Vec<i64>,
    vector_objects: Vec<i64>,
    over_aligned: Vec<crate::c5::ir::RegionMember>,
    frame_align: i64,
    realign_region_bytes: i64,
    ssp: crate::c5::ir::SspFacts,
    fenv_access: bool,
}

/// Relocate each callee's own local slots into the caller frame region
/// at its `region_base` (the emission shifts each slot by it; relocated
/// parameter cells follow below the shifted locals); grow the frame and
/// carry the callee's multi-cell (struct/union) slot records at their
/// shifted ids, skipping the duplicates a shared region re-records per
/// site. The array-holding and vector objects follow the same
/// relocation. A callee's over-aligned region merges behind the
/// caller's, at the caller's region size rounded up to the callee's
/// alignment, so every member keeps its alignment; the merged region
/// takes the larger alignment, which the caller's prologue realigns sp
/// to. A shared per-callee record replays the same relocated slots at a
/// later site; those entries already exist and grow nothing.
fn merge_frames(original: &mut FunctionSsa, plans: &[SitePlan<'_>]) -> MergedFrame {
    let mut m = MergedFrame {
        locals: original.locals,
        multi_cell_slots: core::mem::take(&mut original.multi_cell_slots),
        array_slots: core::mem::take(&mut original.array_slots),
        vector_objects: core::mem::take(&mut original.vector_objects),
        over_aligned: core::mem::take(&mut original.over_aligned),
        frame_align: original.frame_align,
        realign_region_bytes: original.realign_region_bytes,
        ssp: original.ssp,
        fenv_access: original.fenv_access,
    };
    for p in plans {
        let (callee, base) = (p.callee, p.region_base);
        m.locals = m.locals.max(base + p.needed);
        for &(slot, size) in &callee.multi_cell_slots {
            let rec = (slot - base, size);
            if !m.multi_cell_slots.contains(&rec) {
                m.multi_cell_slots.push(rec);
            }
        }
        for (from, to) in [
            (&callee.array_slots, &mut m.array_slots),
            (&callee.vector_objects, &mut m.vector_objects),
        ] {
            for &slot in from {
                if !to.contains(&(slot - base)) {
                    to.push(slot - base);
                }
            }
        }
        if !callee.over_aligned.is_empty() {
            let align = callee.frame_align.max(16);
            let base_off = (m.realign_region_bytes + align - 1) & !(align - 1);
            let mut appended = false;
            for member in &callee.over_aligned {
                let rec = crate::c5::ir::RegionMember {
                    slot: member.slot - base,
                    off: base_off + member.off,
                    ..*member
                };
                if !m.over_aligned.iter().any(|o| o.slot == rec.slot) {
                    m.over_aligned.push(rec);
                    appended = true;
                }
            }
            if appended {
                m.frame_align = m.frame_align.max(callee.frame_align);
                m.realign_region_bytes = base_off + callee.realign_region_bytes;
            }
        }
        m.ssp.merge(callee.ssp);
        // A body translated with `FENV_ACCESS` on keeps its operations as
        // they are wherever it is spliced.
        m.fenv_access |= callee.fenv_access;
    }
    m
}

/// Resolve a callee parameter read of `kind` -- a `ParamRef(idx, kind)`
/// or a forwarded parameter cell's `LoadLocal { kind }` -- to a caller
/// value, reproducing the width conversion the non-inlined read performs
/// on the caller's full-width argument value. A signed narrow read
/// sign-extends (`movsx` / `sxtw`), an unsigned narrow read zero-extends
/// (`movzx` / `ldrb`), and the 64-bit and FP kinds take the value
/// unchanged (an FP argument is converted at the call site). `arg` may be
/// `NO_VALUE` on an early flat-splice fixpoint pass and resolves on a
/// later one, so the conversion is emitted unconditionally to keep
/// emission structurally identical across passes -- `param_read_insts`
/// reports how many instructions that is.
fn splice_param_ref(
    kind: LoadKind,
    arg: ValueId,
    src_pos: crate::c5::ir::InstSrc,
    new_insts: &mut Vec<Inst>,
    new_inst_src: &mut Vec<crate::c5::ir::InstSrc>,
    new_f32: &mut Vec<bool>,
) -> ValueId {
    match param_read(kind, arg) {
        Ok(inst) => {
            let id = new_insts.len() as u32;
            new_insts.push(inst);
            new_inst_src.push(src_pos);
            new_f32.push(false);
            id
        }
        Err(v) => v,
    }
}

/// The instruction [`splice_param_ref`] reads parameter `arg` of `kind`
/// with, or the argument itself where it takes it unchanged.
fn param_read(kind: LoadKind, arg: ValueId) -> Result<Inst, ValueId> {
    let inst = match kind {
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => Inst::Extend {
            value: arg,
            kind,
            nsw: false,
        },
        LoadKind::U8 | LoadKind::U16 | LoadKind::U32 => Inst::BinopI {
            op: BinOp::And,
            lhs: arg,
            rhs_imm: match kind {
                LoadKind::U8 => 0xff,
                LoadKind::U16 => 0xffff,
                _ => 0xffff_ffff,
            },
        },
        LoadKind::I64
        | LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            return Err(arg);
        }
    };
    Ok(inst)
}

/// Instructions `splice_param_ref` emits for `kind`; the multi-block
/// splice's value-id counting pass reserves exactly this many.
fn param_read_insts(kind: LoadKind) -> u32 {
    match kind {
        LoadKind::I64 | LoadKind::F32 | LoadKind::F64 => 0,
        _ => 1,
    }
}

/// The frame slot holding a single-block callee's returned aggregate,
/// under either return convention. The flat splice redirects that one
/// slot -- to the call site's return slot for a host-ABI return, to the
/// hidden out-pointer argument for a c5 by-address return -- so it is the
/// only own local the flat path can reproduce.
///
/// A by-value aggregate parameter's slot is not one: it already redirects
/// to the caller's argument, and one slot cannot take both redirects. A
/// body returning such a parameter (`struct s f(struct s p) { return p; }`),
/// an object at a global's or a pointer's address has no flat result slot,
/// so `needs_reloc_splice` sends it to the reloc path, which copies from
/// the returned address -- the argument's, for a parameter -- into the
/// caller's return slot.
fn flat_result_slot(c: &FunctionSsa) -> Option<i64> {
    if c.blocks.len() != 1 {
        return None;
    }
    if c.ret_agg.is_none() {
        return out_ptr_return(c).map(|o| o.slot);
    }
    let Terminator::Return(Some(rv)) = c.blocks[0].terminator else {
        return None;
    };
    match c.insts.get(rv as usize) {
        Some(Inst::LocalAddr(s)) if !param_agg_slots(c).contains(s) => Some(*s),
        _ => None,
    }
}

/// Whether a single-block callee must go through `splice_sites`
/// rather than the flat single-block path. The flat path never allocates
/// a caller slot, so a body that takes the address of an own local -- an
/// asm output written through it, an aggregate the body builds in the
/// frame before copying it out -- needs the relocation the multi-block
/// splice performs, and so does a parameter cell kept in the frame
/// (spilled and read back, or materialized from the argument). The
/// exceptions are the slot a flat aggregate return redirects to the
/// caller's return slot and a by-value aggregate parameter's slot, which
/// the flat path binds to the caller's argument address. Multi-block
/// callees always take that path regardless; this only reclassifies
/// single-block ones, and `is_inline_candidate` derives its `reloc` gate
/// from the same predicate. `used` is `value_use_mask(c)`.
fn needs_reloc_splice(c: &FunctionSsa, used: &[bool]) -> bool {
    if c.blocks.len() != 1 {
        return false;
    }
    // A body that never returns keeps its `Unreachable` terminator, which
    // only the block-level splice preserves; flattened into the caller's
    // block it would leave the site's continuation reachable.
    if !c
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Terminator::Return(_)))
    {
        return true;
    }
    if c.insts.iter().any(|i| matches!(i, Inst::InlineAsm { .. })) {
        return true;
    }
    // An aggregate returned from anywhere but the one slot the flat path
    // redirects is copied from its address, which the relocating path does.
    if c.ret_agg.is_some() && flat_result_slot(c).is_none() {
        return true;
    }
    // A by-value aggregate parameter's cell that needs the argument copy
    // is relocated into the caller frame and filled there, which only the
    // relocating path emits. A cell that binds to the argument instead
    // needs nothing this path does not already provide.
    if needs_param_agg_copy(c) {
        return true;
    }
    let materialized = materialized_param_cells(c, used);
    if !relocated_param_cells(c, used, &materialized).is_empty() {
        return true;
    }
    let result = flat_result_slot(c);
    let params = param_agg_slots(c);
    c.insts.iter().any(|i| {
        matches!(i, Inst::LocalAddr(s)
            if *s < 0 && Some(*s) != result && !params.contains(s))
    })
}

/// Splice eligible call sites in `caller` with the bodies named by
/// `callees`. Modifies `caller` in place. Reports whether any site was
/// spliced: a body the same size as the call it replaces leaves the
/// instruction count alone, so the count does not answer it.
/// Whether a call in a block of `caller` names one of `callees`.
fn calls_a_candidate(caller: &FunctionSsa, callees: &CandidateSet<'_, '_>) -> bool {
    caller.blocks.iter().any(|b| {
        (b.inst_range.start..b.inst_range.end).any(|pc| {
            matches!(&caller.insts[pc as usize],
                Inst::Call { target_pc, .. } if callees.get(target_pc).is_some())
        })
    })
}

fn inline_caller(
    caller: &mut FunctionSsa,
    callees: &CandidateSet<'_, '_>,
    facts: &FactsMap<'_>,
    placement: &mut SlotPlacement<'_>,
) -> bool {
    // Without a call naming a candidate neither splice path can fire.
    if !calls_a_candidate(caller, callees) {
        return false;
    }
    let reads = operand_read_mask(caller);
    // The flat sites of a cycle member past the caller's budget, fixed
    // before the walk so that every pass of it splices the same sites.
    let mut budget = placement.cycle_budget.clone();
    let mut over_budget: BTreeSet<u32> = BTreeSet::new();
    for block in &caller.blocks {
        for pc in block.inst_range.clone() {
            if let Inst::Call { target_pc, .. } = &caller.insts[pc as usize]
                && let Some(c) = callees.get(target_pc)
                && !c.is_always_inline
                && c.blocks.len() == 1
                && !facts[target_pc].needs_reloc
                && let Some(&k) = placement.cycle_of.get(target_pc)
            {
                let n = budget.entry(k).or_default();
                if *n == 0 {
                    over_budget.insert(pc);
                } else {
                    *n -= 1;
                }
            }
        }
    }
    // A site whose callee no longer fits the caller's room stays a call.
    if let Some(room) = placement.room.as_mut() {
        for block in &caller.blocks {
            for pc in block.inst_range.clone() {
                if let Inst::Call { target_pc, .. } = &caller.insts[pc as usize]
                    && let Some(c) = callees.get(target_pc)
                    && !c.is_always_inline
                    && c.blocks.len() == 1
                    && !facts[target_pc].needs_reloc
                    && !over_budget.contains(&pc)
                {
                    let size = facts[target_pc].emitted;
                    match room.checked_sub(size) {
                        Some(left) => *room = left,
                        None => {
                            over_budget.insert(pc);
                        }
                    }
                }
            }
        }
    }
    let mut spliced_optional: Vec<usize> = Vec::new();
    let mut tape = Rebuild::with_capacity(0);
    // `remap[old_id]` is the new ValueId in the spliced caller. An
    // inlined Call's slot maps to the callee's translated Return value.
    let mut remap: Vec<ValueId> = vec![NO_VALUE; caller.insts.len()];
    let mut new_block_starts: Vec<u32> = Vec::with_capacity(caller.blocks.len());
    let mut any_change = false;

    // The block array is not ordered definitions-before-uses: a value
    // can be defined in a block positioned after one that uses it, so
    // resolving an operand needs `remap` populated for that definition.
    // The walk runs to a fixed point -- each pass reads the prior pass's
    // `remap` and recomputes it. Emission is structurally identical
    // across passes, so every old inst keeps the same new id and the map
    // converges (one forward-reference level per pass).
    let mut guard = caller.insts.len() + 2;
    // Cross-TU symbol references carried from spliced callee insts onto
    // their new caller value-ids. The symbol index is a translation-unit
    // parser symbol, valid in the caller because the callee is in the
    // same unit. Rebuilt every pass; the final pass's entries are kept.
    let mut spliced_data_refs: Vec<(u32, u32)> = Vec::new();
    let mut spliced_code_refs: Vec<(u32, u32)> = Vec::new();
    let mut spliced_tls_refs: Vec<(u32, u32)> = Vec::new();
    // The call at `pc` the walk splices, with its bound arguments, its
    // return slot and its callee's entry.
    let flat_site = |pc: u32| {
        let Inst::Call {
            target_pc, call, ..
        } = &caller.insts[pc as usize]
        else {
            return None;
        };
        let CallOperands {
            arg_aggs,
            args,
            ret_slot_local,
            ..
        } = &**call;
        callees
            .get(target_pc)
            // A call passing fewer arguments than the callee has
            // parameters (an argument-count mismatch, e.g. via a
            // macro) would leave a callee `ParamRef` with no
            // matching argument; inlining it resolves that ref to
            // NO_VALUE. Leave such a call un-inlined so the IR
            // stays well-formed.
            .filter(|c| args.len() >= c.n_params)
            // A read of the call's result needs a value to map to.
            .filter(|c| !result_read_without_value(&reads, pc, c))
            // An aggregate-returning callee's result slot
            // redirects to the site's return slot; without one
            // the redirect has no destination.
            .filter(|c| c.ret_agg.is_none() || *ret_slot_local != 0)
            // Multi-block callees, and single-block callees whose asm /
            // own-local accesses need relocation, are spliced by
            // `splice_sites` once the walk is done; the call survives
            // the walk.
            .filter(|c| c.blocks.len() == 1 && !facts[&c.ent_pc].needs_reloc)
            .filter(|_| !over_budget.contains(&pc))
            .and_then(|c| {
                splice_arg_addresses(&caller.insts, args, arg_aggs, c)
                    .map(|a| (*c, a, *ret_slot_local, *target_pc))
            })
    };
    // Collect only the callees actually spliced on the flat path before
    // merging their used aggregate descriptors into the caller's table.
    let flat_callees: BTreeSet<usize> = {
        let mut set = BTreeSet::new();
        for b in &caller.blocks {
            for pc in b.inst_range.clone() {
                if let Some((_, _, _, callee_pc)) = flat_site(pc) {
                    set.insert(callee_pc);
                }
            }
        }
        set
    };
    if !flat_callees.is_empty() {
        let agg_maps: BTreeMap<usize, Vec<u32>> = flat_callees
            .into_iter()
            .filter_map(|pc| {
                callees
                    .get(&pc)
                    .map(|c| (pc, merge_used_agg_descs(&mut caller.agg_descs, c)))
            })
            .collect();
        let flat_site = |pc: u32| {
            let Inst::Call {
                target_pc, call, ..
            } = &caller.insts[pc as usize]
            else {
                return None;
            };
            let CallOperands {
                arg_aggs,
                args,
                ret_slot_local,
                ..
            } = &**call;
            callees
                .get(target_pc)
                .filter(|c| args.len() >= c.n_params)
                .filter(|c| !result_read_without_value(&reads, pc, c))
                .filter(|c| c.ret_agg.is_none() || *ret_slot_local != 0)
                .filter(|c| c.blocks.len() == 1 && !facts[&c.ent_pc].needs_reloc)
                .filter(|_| !over_budget.contains(&pc))
                .and_then(|c| {
                    splice_arg_addresses(&caller.insts, args, arg_aggs, c)
                        .map(|a| (*c, a, *ret_slot_local, *target_pc))
                })
        };
        loop {
            tape = Rebuild::with_capacity(caller.insts.len());
            new_block_starts.clear();
            spliced_data_refs.clear();
            spliced_code_refs.clear();
            spliced_tls_refs.clear();
            spliced_optional.clear();
            let before = remap.clone();
            for block in &caller.blocks {
                new_block_starts.push(tape.next());
                for old_pc in block.inst_range.start..block.inst_range.end {
                    let src_pos = caller
                        .inst_src
                        .get(old_pc as usize)
                        .copied()
                        .unwrap_or_default();
                    let inst = &caller.insts[old_pc as usize];
                    if let Some((callee, call_args, ret_slot, callee_pc)) = flat_site(old_pc) {
                        if !callee.is_always_inline {
                            spliced_optional.push(callee_pc);
                        }
                        let agg_map: &[u32] = agg_maps
                            .get(&callee_pc)
                            .map(|m| m.as_slice())
                            .unwrap_or(&[]);
                        any_change = true;
                        let remapped_args: Vec<ValueId> =
                            call_args.iter().map(|&a| map_v(a, &remap)).collect();
                        let callee_block = &callee.blocks[0];
                        let mut callee_remap: Vec<ValueId> = vec![NO_VALUE; callee.insts.len()];
                        // The result slot of an aggregate-return callee (the
                        // slot named by its `Return(LocalAddr(..))`) redirects
                        // to the caller's return slot `ret_slot`.
                        let callee_result_slot: Option<i64> = if callee.ret_agg.is_some() {
                            match callee_block.terminator {
                                Terminator::Return(Some(rv)) => match callee.insts.get(rv as usize)
                                {
                                    Some(Inst::LocalAddr(s)) => Some(*s),
                                    _ => None,
                                },
                                _ => None,
                            }
                        } else {
                            None
                        };
                        // A by-address return instead redirects its result slot
                        // to the hidden out-pointer argument (the caller's own
                        // object), which makes the body's trailing copy into
                        // that pointer a self-copy the splice drops.
                        let out_ptr = out_ptr_return(callee);
                        // A register-passed struct parameter is read in the
                        // body through `LocalAddr(slot)`; map each such slot to
                        // its parameter index so the splice binds it to the
                        // caller's argument address (`splice_arg_addresses`
                        // established that the argument is one). A cell needing
                        // the argument copy instead takes the relocating path,
                        // which `needs_reloc_splice` routes it to.
                        debug_assert!(
                            !needs_param_agg_copy(callee),
                            "flat splice reached a callee whose parameter cell needs the argument copy"
                        );
                        let param_slot_arg: BTreeMap<i64, usize> = callee
                            .param_aggs
                            .iter()
                            .enumerate()
                            .filter(|(_, a)| a.is_some())
                            .filter_map(|(i, _)| callee.param_local_slots.get(i).map(|&s| (s, i)))
                            .filter(|&(s, _)| s != 0)
                            .collect();
                        // Parameter cells whose reads resolve to the call-site
                        // argument rather than being dropped with the rest of
                        // the cell traffic.
                        let forwarded = &facts[&callee.ent_pc].forwarded;
                        let live = &facts[&callee.ent_pc].live;
                        for ce_pc in callee_block.inst_range.start..callee_block.inst_range.end {
                            // Superseded arena entry; see the multi-block splice.
                            if !live[ce_pc as usize] {
                                callee_remap[ce_pc as usize] = NO_VALUE;
                                continue;
                            }
                            let cinst = &callee.insts[ce_pc as usize];
                            match cinst {
                                Inst::LocalAddr(s) => {
                                    if let Some(&i) = param_slot_arg.get(s) {
                                        callee_remap[ce_pc as usize] =
                                            remapped_args.get(i).copied().unwrap_or(NO_VALUE);
                                        continue;
                                    }
                                    if Some(*s) == callee_result_slot {
                                        // Emit a fresh caller LocalAddr of the
                                        // return slot; the callee's result
                                        // writes land where the caller reads
                                        // the aggregate return.
                                        callee_remap[ce_pc as usize] =
                                            tape.add(Inst::LocalAddr(ret_slot), src_pos, false);
                                        continue;
                                    }
                                    if out_ptr.as_ref().is_some_and(|o| o.slot == *s) {
                                        callee_remap[ce_pc as usize] =
                                            remapped_args.first().copied().unwrap_or(NO_VALUE);
                                        continue;
                                    }
                                }
                                // The trailing by-address return copy: source and
                                // destination are now the caller's one object.
                                Inst::Mcpy { .. }
                                    if out_ptr.as_ref().is_some_and(|o| o.copy == ce_pc) =>
                                {
                                    callee_remap[ce_pc as usize] = NO_VALUE;
                                    continue;
                                }
                                Inst::ParamRef { idx, kind } => {
                                    let i = *idx as usize;
                                    let arg = if i < remapped_args.len() {
                                        remapped_args[i]
                                    } else {
                                        NO_VALUE
                                    };
                                    callee_remap[ce_pc as usize] = match param_read(*kind, arg) {
                                        Ok(read) => tape.add(read, src_pos, false),
                                        Err(arg) => arg,
                                    };
                                    continue;
                                }
                                // A forwarded parameter cell: the argument value
                                // the caller would have placed in its outgoing
                                // stack slot, taking the read's width conversion.
                                Inst::LoadLocal {
                                    disp: 0, off, kind, ..
                                } if forwarded.contains(off) => {
                                    let arg = remapped_args
                                        .get((*off - 2) as usize)
                                        .copied()
                                        .unwrap_or(NO_VALUE);
                                    callee_remap[ce_pc as usize] = match param_read(*kind, arg) {
                                        Ok(read) => tape.add(read, src_pos, false),
                                        Err(arg) => arg,
                                    };
                                    continue;
                                }
                                // Walker-emitted cdecl-cell loads + stores
                                // and the alloca-init no-op marker carry no
                                // value into the caller's frame (the candidate
                                // filter verified loads are dead and stores
                                // address cells off >= 2); the splice drops
                                // them entirely.
                                Inst::LoadLocal { .. }
                                | Inst::StoreLocal { .. }
                                | Inst::AllocaInit(_)
                                | Inst::LifetimeEnd(_) => {
                                    callee_remap[ce_pc as usize] = NO_VALUE;
                                    continue;
                                }
                                _ => {}
                            }
                            if let Some(translated) =
                                rewrite_callee_inst(cinst, &remapped_args, &callee_remap, agg_map)
                            {
                                let f32 = callee.f32_values.get(ce_pc as usize).copied();
                                callee_remap[ce_pc as usize] =
                                    tape.add(translated, src_pos, f32.unwrap_or(false));
                            }
                        }
                        for &(ce_vid, sym) in &callee.extern_imm_data_refs {
                            let nv = map_v(ce_vid, &callee_remap);
                            if nv != NO_VALUE {
                                spliced_data_refs.push((nv, sym));
                            }
                        }
                        for &(ce_vid, sym) in &callee.extern_imm_code_refs {
                            let nv = map_v(ce_vid, &callee_remap);
                            if nv != NO_VALUE {
                                spliced_code_refs.push((nv, sym));
                            }
                        }
                        for &(ce_vid, sym) in &callee.extern_tls_refs {
                            let nv = map_v(ce_vid, &callee_remap);
                            if nv != NO_VALUE {
                                spliced_tls_refs.push((nv, sym));
                            }
                        }
                        let Terminator::Return(ret_v) = callee_block.terminator else {
                            unreachable!("inline candidate guaranteed Return terminator")
                        };
                        // An aggregate return delivers its value in the
                        // caller's return slot (written by the redirected
                        // result-slot stores), not as the call's ValueId; the
                        // caller consumes it through its own return-slot copy.
                        // A scalar return maps the call's ValueId to the
                        // translated Return value.
                        remap[old_pc as usize] = if callee_result_slot.is_some() {
                            NO_VALUE
                        } else {
                            map_ret(ret_v, &callee_remap)
                        };
                    } else {
                        let mut mapped = inst.clone();
                        remap_inst_operands(&mut mapped, &remap);
                        remap[old_pc as usize] = tape.keep(caller, old_pc, mapped);
                    }
                }
            }
            // No candidate matched: `remap` is the identity and the caller
            // is left unchanged below.
            if !any_change {
                break;
            }
            // Converged once a full pass leaves `remap` unchanged; the
            // emission just produced is resolved against a stable map.
            if remap == before {
                break;
            }
            guard -= 1;
            if guard == 0 {
                break;
            }
        }
    }

    let has_multiblock_call = caller.blocks.iter().any(|b| {
        (b.inst_range.start..b.inst_range.end).any(|pc| {
            matches!(&caller.insts[pc as usize],
                Inst::Call { target_pc, call: cop, .. }
                if callees.get(target_pc).is_some_and(|c| (c.blocks.len() > 1
                    || facts[target_pc].needs_reloc)
                    && cop.args.len() >= c.n_params
                    && !result_read_without_value(&reads, pc, c)
                    && (c.ret_agg.is_none() || cop.ret_slot_local != 0)))
        })
    });
    if !any_change && !has_multiblock_call {
        return false;
    }

    // Commit the flat single-block splice only when it inlined something.
    // With no flat inline the fixpoint above ran a single pass and broke,
    // so `new_insts` carries unresolved forward references (a loop
    // back-edge phi's incoming value stays NO_VALUE); committing it would
    // corrupt the caller. Leave the caller body untouched in that case and
    // let the multi-block splice loop below operate on the original body.
    if any_change {
        for &pc in &spliced_optional {
            placement.spend_cycle(pc);
        }
        let mut new_blocks: Vec<Block> = Vec::with_capacity(caller.blocks.len());
        for (block_idx, block) in caller.blocks.iter().enumerate() {
            let start = new_block_starts[block_idx];
            let end = if block_idx + 1 < new_block_starts.len() {
                new_block_starts[block_idx + 1]
            } else {
                tape.next()
            };
            let mut term = block.terminator;
            remap_terminator(&mut term, &remap);
            new_blocks.push(Block {
                start_pc: block.start_pc,
                term_src: block.term_src,
                inst_range: start..end,
                terminator: term,
            });
        }

        // A kept caller instruction takes its marks and table entries along;
        // an inlined call's go with it.
        tape.install(caller);
        caller.blocks = new_blocks.into();

        // Append the symbol references carried from spliced callee insts.
        caller
            .extern_imm_data_refs
            .extend(spliced_data_refs.iter().copied());
        caller
            .extern_imm_code_refs
            .extend(spliced_code_refs.iter().copied());
        caller
            .extern_tls_refs
            .extend(spliced_tls_refs.iter().copied());
    }

    let spliced = splice_multi_block(caller, callees, facts, placement);
    any_change || spliced
}

/// Splice `caller`'s multi-block call sites, round by round, and report
/// whether any was spliced.
fn splice_multi_block(
    caller: &mut FunctionSsa,
    callees: &CandidateSet<'_, '_>,
    facts: &FactsMap<'_>,
    placement: &mut SlotPlacement<'_>,
) -> bool {
    // The multi-block inlinable Call sites, bounded by a generous step cap to
    // keep runaway expansion in check. `splice_sites` shifts caller block
    // ids past each split block; every block-id reference the caller can
    // hold moves with it: phi incoming predecessors and `Inst::BlockAddr`,
    // `computed_goto_targets` and the `jump_tables` rows behind a
    // `JumpTable` (switch) or `AsmGoto` terminator. So any caller shape is
    // spliceable. Optional splices count toward the per-step cap; a
    // mandatory (`always_inline`) request is spliced past it at any caller
    // size.
    let mut steps = 0usize;
    let mut spliced = false;
    // Callees this caller can no longer afford: every splice through this
    // loop relocates the callee's slots into the caller's frame, and the
    // absolute frame bound is enforced here rather than on the round's
    // candidate set, because a splice exposes the callee's own call sites
    // and a pre-round count cannot see them. A mandatory request is
    // exempt; the probed prologue keeps the result safe.
    let mut unaffordable: BTreeSet<usize> = BTreeSet::new();
    // Each round takes every site its scan accepts, in block order, and
    // splices them in one rebuild; the call sites the spliced bodies bring
    // are the next round's. A site is judged on the frame the sites ahead
    // of it leave, so the rounds take the sites one rescan per splice would.
    loop {
        let reads = operand_read_mask(caller);
        // Only a caller the vector promotion runs in sheds a splice's vector
        // slots; a body bringing stack-pointer asm ends the promotion.
        let mut promotes = crate::c5::codegen::ssa::vector_slots::applies(caller)
            && !placement.sp_tainted.contains(&caller.ent_pc);
        let mut locals = caller.locals;
        let mut round: Vec<Site<'_>> = Vec::new();
        for (b_idx, block) in caller.blocks.iter().enumerate() {
            for pc in block.inst_range.start..block.inst_range.end {
                let optional_open = steps < MAX_MULTI_BLOCK_SPLICE_STEPS;
                if let Inst::Call { target_pc, call, .. } = &caller.insts[pc as usize]
                    && let Some(c) = callees.get(target_pc)
                    && (optional_open || c.is_always_inline)
                    && (c.is_always_inline || placement.cycle_open(*target_pc))
                    && !unaffordable.contains(target_pc)
                    && (c.blocks.len() > 1 || facts[target_pc].needs_reloc)
                    // The guards of the single-block path; an
                    // aggregate-returning callee also needs the site's
                    // return slot for the postfix copy.
                    && call.args.len() >= c.n_params
                    && !result_read_without_value(&reads, pc, c)
                    && (c.ret_agg.is_none() || call.ret_slot_local != 0)
                {
                    let CallOperands {
                        arg_aggs,
                        args,
                        ret_slot_local,
                        ..
                    } = &**call;
                    let f = &facts[target_pc];
                    let cost = if promotes {
                        f.lasting_cost
                    } else {
                        f.frame_cost
                    };
                    // What the splice adds to the frame: nothing when its
                    // region is already large enough.
                    let needed = c.locals + f.relocated.len() as i64;
                    let key = splice_region_key(
                        caller.ent_pc,
                        c,
                        placement.cyclic,
                        placement.sp_tainted,
                        args,
                        &caller.insts,
                    );
                    let pooled = placement.regions.pooled_locals(locals);
                    let charge = cost.min(placement.regions.growth(key, needed, pooled));
                    let grown = pooled - placement.orig_locals + charge;
                    let frame = placement.own_cells + grown;
                    if !c.is_always_inline
                        && charge > 0
                        && (grown > CALLER_FRAME_ABS_SLOTS
                            || placement.stack.exceeded(frame, placement.own_cells))
                    {
                        unaffordable.insert(*target_pc);
                        continue;
                    }
                    // A value-form aggregate argument the splice cannot
                    // resolve to an address leaves the site out of line.
                    let Some(bound) = splice_arg_addresses(&caller.insts, args, arg_aggs, c) else {
                        continue;
                    };
                    // The region backing the callee's relocated slots,
                    // shared across call sites when sound (see
                    // `CallerRegions`).
                    if !c.is_always_inline
                        && let Some(room) = placement.room.as_mut()
                    {
                        match room.checked_sub(f.emitted) {
                            Some(left) => *room = left,
                            None => continue,
                        }
                    }
                    let region_base = if needed > 0 {
                        let key = splice_region_key(
                            caller.ent_pc,
                            c,
                            placement.cyclic,
                            placement.sp_tainted,
                            &bound,
                            &caller.insts,
                        );
                        placement.regions.place(key, needed, locals)
                    } else {
                        locals
                    };
                    locals = locals.max(region_base + needed);
                    if !c.is_always_inline {
                        steps += 1;
                        placement.spend_cycle(c.ent_pc);
                    }
                    promotes &= !(c.insts.iter().enumerate()).any(|(v, i)| {
                        f.live[v] && matches!(i, Inst::InlineAsm { asm, .. } if asm.references_sp())
                    });
                    #[cfg(feature = "codegen_test")]
                    if std::env::var("BADC_LOG_INLINE").is_ok() {
                        eprintln!(
                            "[inline] MULTIBLOCK splice callee={cn} ({cb} blks) into caller={n}",
                            cn = c.name,
                            cb = c.blocks.len(),
                            n = caller.name
                        );
                    }
                    round.push(Site {
                        block: b_idx,
                        call_pc: pc,
                        callee: Callee { body: c, facts: f },
                        args: bound,
                        ret_slot: *ret_slot_local,
                        region_base,
                    });
                }
            }
        }
        if round.is_empty() {
            break;
        }
        splice_sites(
            caller,
            &round,
            placement.whole_vector,
            placement.regions.fresh,
        );
        spliced = true;
    }
    spliced
}

/// Inline eligible callees across every function in `funcs`. A
/// callee is eligible per `is_inline_candidate`; `cap == 0` disables
/// the splicing but not the devirtualization sweep. `code_syms` maps
/// each parser-symbol index defined here as a function to its ent_pc
/// (see `devirtualize_indirect_calls`). `escaping` names the functions
/// reachable other than through the `Inst::Call` sites in `funcs`.
///
/// `baseline` holds each function's emitted size before the lowering's
/// first inline run, by entry pc; a function it lacks is entered at its
/// size now. [`CALLER_INST_BUDGET`] counts from it, so a lowering that
/// inlines again spends the same budget, not a fresh one.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
    funcs: &mut [FunctionSsa],
    Limits {
        cap,
        stack,
        repacked,
        marked_past_budget,
    }: Limits,
    abi: Abi,
    code_syms: &BTreeMap<u32, usize>,
    extern_fns: &BTreeMap<usize, ExternFnTarget>,
    escaping: &BTreeSet<usize>,
    baseline: &mut BTreeMap<usize, usize>,
    sink: &mut Sink,
) {
    #[cfg(feature = "codegen_test")]
    let trace = std::env::var("BADC_LOG_INLINE").is_ok();
    // Pair up `CallIndirect` sites with the `ImmCode` targets already on
    // the tape before candidacy is evaluated; the sweep is independent of
    // the splicing below, so it runs even with inlining disabled.
    let sp_tainted = crate::c5::ir::sp_asm_reachers(funcs);
    devirtualize_indirect_calls(
        funcs,
        &sp_tainted,
        &[],
        code_syms,
        extern_fns,
        None,
        None,
        None,
    );
    let any_mandatory = funcs.iter().any(|f| f.is_always_inline);
    if funcs.is_empty() || (cap == 0 && !any_mandatory) {
        #[cfg(feature = "codegen_test")]
        if trace {
            eprintln!(
                "[inline] short-circuit cap={cap} funcs={n} any_mandatory={m}",
                n = funcs.len(),
                m = any_mandatory
            );
        }
        return;
    }
    // Pre-inline state driving the frame gates and region reuse: the
    // per-caller locals snapshot, call-cycle membership, stack-pointer-asm
    // taint, and the per-caller region records. Both sets stay exact
    // across the run: splicing only moves bodies along existing edges,
    // and the devirt sweep admits no edge that reaches stack-pointer asm
    // or closes a cycle.
    let extract_call_targets = |f: &FunctionSsa| -> (Vec<(usize, usize)>, usize, bool) {
        let mut targets: Vec<(usize, usize)> = Vec::new();
        let mut self_sites = 0usize;
        let mut recursive = false;
        for blk in &f.blocks {
            for pc in blk.inst_range.clone() {
                if let Inst::Call { target_pc, .. } = f.insts[pc as usize] {
                    if target_pc == f.ent_pc {
                        recursive = true;
                        self_sites += 1;
                    } else if let Some((_, cnt)) =
                        targets.iter_mut().find(|(pc, _)| *pc == target_pc)
                    {
                        *cnt += 1;
                    } else {
                        targets.push((target_pc, 1));
                    }
                }
            }
        }
        if !recursive {
            recursive = f
                .insts
                .iter()
                .any(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == f.ent_pc));
        }
        (targets, self_sites, recursive)
    };
    let large_unit = funcs.len() >= 32_768;
    let orig_locals: Vec<i64> = funcs.iter().map(|f| f.locals).collect();
    let initial = crate::c5::codegen::ssa::parallel::map_mut_weighted(
        funcs,
        |f| f.insts.len(),
        |f| {
            let live = live_inst_mask(f);
            let cells = lasting_cells(f, &live, true, 0);
            let emitted = emitted_over(f, &live);
            let (targets, self_sites, rec) = extract_call_targets(f);
            if large_unit {
                f.use_counts.clear();
                f.cfg.clear();
            }
            (cells, emitted, targets, self_sites, rec)
        },
    );
    let mut own_cells: Vec<i64> = Vec::with_capacity(funcs.len());
    let mut orig_insts: Vec<usize> = Vec::with_capacity(funcs.len());
    let mut cur_emitted: Vec<Option<usize>> = Vec::with_capacity(funcs.len());
    let mut call_targets: Vec<Vec<(usize, usize)>> = Vec::with_capacity(funcs.len());
    let mut self_site_counts: Vec<usize> = Vec::with_capacity(funcs.len());
    let mut is_recursive: Vec<bool> = Vec::with_capacity(funcs.len());
    for (f, (cells, emitted, targets, self_sites, rec)) in funcs.iter().zip(initial) {
        own_cells.push(cells);
        orig_insts.push(*baseline.entry(f.ent_pc).or_insert(emitted));
        cur_emitted.push(Some(emitted));
        call_targets.push(targets);
        self_site_counts.push(self_sites);
        is_recursive.push(rec);
    }
    let sccs = call_graph_sccs(funcs);
    let idx_of: HashMap<usize, usize> = funcs
        .iter()
        .enumerate()
        .map(|(i, f)| (f.ent_pc, i))
        .collect();
    let mut scc_order: Vec<usize> = (0..funcs.len()).collect();
    scc_order.sort_by_key(|&i| sccs.comp[i]);
    let cyclic = &sccs.cyclic;
    let mut regions: Vec<Option<CallerRegions>> = alloc::vec![None; funcs.len()];
    let cycle_of: BTreeMap<usize, usize> = funcs
        .iter()
        .enumerate()
        .filter(|(_, f)| cyclic.contains(&f.ent_pc))
        .map(|(i, f)| (f.ent_pc, sccs.comp[i]))
        .collect();
    let mut cycle_budgets: Vec<BTreeMap<usize, usize>> = funcs
        .iter()
        .map(|f| {
            let mut budget: BTreeMap<usize, usize> = BTreeMap::new();
            for blk in &f.blocks {
                for pc in blk.inst_range.clone() {
                    if let Inst::Call { target_pc, .. } = &f.insts[pc as usize]
                        && let Some(&c) = cycle_of.get(target_pc)
                    {
                        *budget.entry(c).or_default() += 1;
                    }
                }
            }
            budget
        })
        .collect();
    // The size-driven rounds, then the rounds for functions reached by a
    // single call site (`CALLED_ONCE_CAP`), then internal functions with
    // 2..=4 call sites passing distinct constant arguments (`SPECIALIZED_CAP`).
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Phase {
        Size,
        CalledOnce,
        Specialized,
    }
    let size_cap = cap;
    // Per function, cached candidacy, cleaned size estimate, and splice facts;
    // a round's splices and devirtualizations clear the entries of the
    // functions they rewrite. Pre-round body clones are taken sparsely only
    // for active callees that are also mutated in the same round.
    let mut verdicts: Vec<Option<(u32, bool)>> = alloc::vec![None; funcs.len()];
    let mut cleaned_est: Vec<Option<(usize, usize)>> = alloc::vec![None; funcs.len()];
    let mut cached_facts: Vec<Option<CalleeFacts>> = (0..funcs.len()).map(|_| None).collect();
    let mut pending_devirt: Vec<usize> = Vec::new();
    let mut devirt_succ: Option<Vec<Vec<usize>>> = None;
    for phase in [Phase::Size, Phase::CalledOnce, Phase::Specialized] {
        let cap = match phase {
            Phase::Size => size_cap,
            Phase::CalledOnce => size_cap.max(CALLED_ONCE_CAP),
            Phase::Specialized => size_cap.max(SPECIALIZED_CAP),
        };
        if phase != Phase::Size && size_cap == 0 {
            break;
        }
        let mut prev_pool_pcs: HashSet<usize> = HashSet::new();
        let mut prev_modified: HashSet<usize> = HashSet::new();
        // Iterate to a fixed point: each pass re-evaluates candidacy on
        // the now-substituted function bodies, so a helper that became a
        // leaf after its own sub-calls were inlined becomes eligible on
        // the next round. `INLINE_FIXPOINT_ITERS` bounds the depth.
        for iter in 0..INLINE_FIXPOINT_ITERS {
            // Pair up `CallIndirect` sites the previous round's splices put
            // next to an `ImmCode` argument, so the devirtualized call is an
            // inline candidate this round.
            if !pending_devirt.is_empty() {
                let to_scan = core::mem::take(&mut pending_devirt);
                for fi in devirtualize_indirect_calls(
                    funcs,
                    &sp_tainted,
                    &regions,
                    code_syms,
                    extern_fns,
                    Some(&to_scan),
                    Some(&idx_of),
                    Some(&mut devirt_succ),
                ) {
                    verdicts[fi] = None;
                    cleaned_est[fi] = None;
                    cached_facts[fi] = None;
                    cur_emitted[fi] = None;
                    let (targets, self_sites, rec) = extract_call_targets(&funcs[fi]);
                    call_targets[fi] = targets;
                    self_site_counts[fi] = self_sites;
                    is_recursive[fi] = rec;
                    prev_modified.insert(fi);
                }
            }
            let sites: HashMap<usize, usize> = if phase != Phase::Size {
                let mut m: HashMap<usize, usize> = HashMap::new();
                for (fi, targets) in call_targets.iter().enumerate() {
                    if self_site_counts[fi] > 0 {
                        *m.entry(funcs[fi].ent_pc).or_default() += self_site_counts[fi];
                    }
                    for &(pc, cnt) in targets {
                        *m.entry(pc).or_default() += cnt;
                    }
                }
                m
            } else {
                HashMap::new()
            };
            let specialized: HashSet<usize> = if phase == Phase::Specialized {
                let eligible: HashSet<usize> = funcs
                    .iter()
                    .filter(|f| {
                        f.is_internal
                            && sites
                                .get(&f.ent_pc)
                                .is_some_and(|&n| (2..=SPECIALIZED_MAX_SITES).contains(&n))
                            && !escaping.contains(&f.ent_pc)
                            && !cyclic.contains(&f.ent_pc)
                    })
                    .map(|f| f.ent_pc)
                    .collect();
                if eligible.is_empty() {
                    HashSet::new()
                } else {
                    distinct_const_arg_callees(funcs, &call_targets, &eligible)
                }
            } else {
                HashSet::new()
            };
            // Collect entry pcs actually targeted by a non-self non-SEH call
            // so bodies with zero reachable call sites are never cloned or
            // analyzed for splice facts.
            let mut called: HashSet<usize> = HashSet::new();
            for (fi, caller) in funcs.iter().enumerate() {
                if caller.has_seh() || call_targets[fi].is_empty() {
                    continue;
                }
                called.extend(call_targets[fi].iter().map(|&(pc, _)| pc));
            }
            if called.is_empty() {
                break;
            }
            // Shape and own-size verdict first; the expanded-size estimate
            // then declines a body whose own calls this pass will splice
            // into it, which the caller would pay once per site.
            let phase_ok_vec: Vec<bool> = funcs
                .iter()
                .map(|f| match phase {
                    Phase::Size => true,
                    Phase::CalledOnce => {
                        f.is_internal
                            && sites.get(&f.ent_pc) == Some(&1)
                            && !escaping.contains(&f.ent_pc)
                            && !cyclic.contains(&f.ent_pc)
                    }
                    Phase::Specialized => {
                        f.is_internal
                            && sites
                                .get(&f.ent_pc)
                                .is_some_and(|&n| (2..=SPECIALIZED_MAX_SITES).contains(&n))
                            && specialized.contains(&f.ent_pc)
                            && !escaping.contains(&f.ent_pc)
                            && !cyclic.contains(&f.ent_pc)
                    }
                })
                .collect();
            let need_verdict: Vec<usize> = (0..funcs.len())
                .filter(|&fi| {
                    phase_ok_vec[fi] && !matches!(verdicts[fi], Some((at, _)) if at == cap)
                })
                .collect();
            if !need_verdict.is_empty() {
                let computed = crate::c5::codegen::ssa::parallel::map_slice(&need_verdict, |&fi| {
                    let admitted = is_inline_candidate(&funcs[fi], cap, abi, None);
                    if large_unit {
                        funcs[fi].use_counts.clear_shared();
                        funcs[fi].cfg.clear_shared();
                    }
                    (fi, admitted)
                });
                for (fi, admitted) in computed {
                    verdicts[fi] = Some((cap, admitted));
                }
            }
            let shape: Vec<bool> = (0..funcs.len())
                .map(|fi| phase_ok_vec[fi] && matches!(verdicts[fi], Some((_, true))))
                .collect();
            let est = inlined_inst_counts_cached(
                funcs,
                &shape,
                &sccs,
                cap,
                &idx_of,
                &scc_order,
                &mut cleaned_est,
            );
            let mut active_indices: Vec<usize> = Vec::new();
            let mut extra_unrolled: Vec<usize> = Vec::new();
            let mut need_facts: Vec<usize> = Vec::new();
            for (i, f) in funcs.iter().enumerate() {
                if shape[i] && est[i] <= body_cap(f, cap) {
                    if called.contains(&f.ent_pc) {
                        if cached_facts[i].is_none() {
                            need_facts.push(i);
                        }
                        active_indices.push(i);
                    } else if f.did_unroll {
                        if cached_facts[i].is_none() {
                            need_facts.push(i);
                        }
                        extra_unrolled.push(i);
                    }
                }
            }
            if active_indices.is_empty() {
                break;
            }
            if !need_facts.is_empty() {
                let computed = crate::c5::codegen::ssa::parallel::map_slice(&need_facts, |&i| {
                    let cf = callee_facts(&funcs[i]);
                    if large_unit {
                        funcs[i].use_counts.clear_shared();
                        funcs[i].cfg.clear_shared();
                    }
                    (i, cf)
                });
                for (i, cf) in computed {
                    cached_facts[i] = Some(cf);
                }
            }
            let dirty_callees: HashSet<usize> = if iter > 0 {
                active_indices
                    .iter()
                    .filter(|&&i| {
                        prev_modified.contains(&i) || !prev_pool_pcs.contains(&funcs[i].ent_pc)
                    })
                    .map(|&i| funcs[i].ent_pc)
                    .collect()
            } else {
                HashSet::new()
            };
            prev_pool_pcs.clear();
            prev_pool_pcs.extend(active_indices.iter().map(|&i| funcs[i].ent_pc));
            // Select only callers that can possibly splice an active callee
            // this round. Non-work active callees (all leaf functions and any
            // non-leaf callee whose own callees are not active) stay in
            // `funcs` untouched and are borrowed zero-copy; only active
            // callees that are also callers in `work_indices` are cloned.
            let work_indices: Vec<usize> = (0..funcs.len())
                .filter(|&fi| {
                    // A spliced body would take no part of the caller's `__try`
                    // regions; such a caller keeps its calls.
                    if funcs[fi].has_seh() || call_targets[fi].is_empty() {
                        return false;
                    }
                    // On subsequent iterations of the same phase, an unmodified
                    // caller that calls no newly-admitted or modified callee
                    // cannot splice any new site.
                    if iter > 0
                        && !prev_modified.contains(&fi)
                        && !call_targets[fi]
                            .iter()
                            .any(|(pc, _)| dirty_callees.contains(pc))
                    {
                        return false;
                    }
                    call_targets[fi]
                        .iter()
                        .any(|(pc, _)| prev_pool_pcs.contains(pc))
                })
                .collect();
            if work_indices.is_empty() {
                break;
            }
            let mut in_work = alloc::vec![false; funcs.len()];
            for &fi in &work_indices {
                in_work[fi] = true;
            }
            let need_clones: Vec<usize> = active_indices
                .iter()
                .copied()
                .filter(|&i| in_work[i])
                .collect();
            let round_clones: HashMap<usize, FunctionSsa> = if need_clones.is_empty() {
                HashMap::new()
            } else {
                crate::c5::codegen::ssa::parallel::map_slice(&need_clones, |&i| {
                    (i, funcs[i].clone())
                })
                .into_iter()
                .collect()
            };
            let extra_unrolled_info: Vec<(usize, bool, bool)> = extra_unrolled
                .iter()
                .map(|&i| {
                    let f = &funcs[i];
                    let m = f.is_always_inline || (marked_past_budget && f.is_inline);
                    let ff =
                        f.is_always_inline || cached_facts[i].as_ref().unwrap().frame_cost == 0;
                    (f.ent_pc, m, ff)
                })
                .collect();
            let mut work_funcs: Vec<(usize, FunctionSsa)> = work_indices
                .iter()
                .map(|&fi| (fi, core::mem::take(&mut funcs[fi])))
                .collect();
            let mut modified_in_round: Vec<usize> = Vec::new();
            {
                let bodies: Vec<&FunctionSsa> = active_indices
                    .iter()
                    .map(|&i| {
                        if in_work[i] {
                            round_clones.get(&i).unwrap()
                        } else {
                            &funcs[i]
                        }
                    })
                    .collect();
                let facts: FactsMap<'_> = active_indices
                    .iter()
                    .zip(bodies.iter())
                    .map(|(&i, body)| (body.ent_pc, cached_facts[i].as_ref().unwrap()))
                    .collect();
                // The two caller gates below are predicates over the candidate
                // body alone, so one shared pool records both gate bits rather
                // than duplicating the candidate map per gate or per caller.
                let marked =
                    |c: &FunctionSsa| c.is_always_inline || (marked_past_budget && c.is_inline);
                let frame_free =
                    |c: &FunctionSsa| c.is_always_inline || facts[&c.ent_pc].frame_cost == 0;
                let mut pool = CandidatePool::build(&bodies, marked, frame_free);
                for &(ent_pc, m, ff) in &extra_unrolled_info {
                    let flags = u8::from(m) | (u8::from(ff) << 1);
                    for gate in 0..4u8 {
                        if (flags & gate) == gate && pool.unrolled[gate as usize].len() < 2 {
                            pool.unrolled[gate as usize].push(ent_pc);
                        }
                    }
                }
                #[cfg(feature = "codegen_test")]
                if trace {
                    eprintln!(
                        "[inline] iter={iter} cap={cap} funcs={n} candidates={c}",
                        n = funcs.len(),
                        c = pool.map.len(),
                    );
                    for (pc, (f, _)) in &pool.map {
                        eprintln!(
                            "[inline] candidate ent_pc={pc} name={n} insts={i}",
                            n = f.name,
                            i = f.insts.len()
                        );
                    }
                }
                let mut work_iter = work_funcs.iter_mut().peekable();
                let mut work: Vec<_> = regions
                    .iter_mut()
                    .zip(cycle_budgets.iter_mut())
                    .zip(cur_emitted.iter_mut())
                    .enumerate()
                    .filter_map(|(fi, ((reg, cbudget), em))| {
                        if work_iter.peek().is_some_and(|(wfi, _)| *wfi == fi) {
                            let (_, caller) = work_iter.next().unwrap();
                            Some((fi, caller, reg, cbudget, em))
                        } else {
                            None
                        }
                    })
                    .collect();
                let spliced_flags = crate::c5::codegen::ssa::parallel::map_mut(
                    &mut work,
                    |&mut (fi, ref mut caller, ref mut reg, ref mut cbudget, ref mut em)| {
                        let recursive = is_recursive[fi];
                        // The frame as shared regions lay it out ([`CallerRegions`]).
                        let locals = reg
                            .as_ref()
                            .map_or(caller.locals, |r| r.pooled_locals(caller.locals));
                        let only_marked = (recursive && locals > RECURSIVE_FRAME_SLOTS)
                            || (caller.insts.len() + caller.blocks.len()
                                > orig_insts[fi] + CALLER_INST_BUDGET
                                && *em.get_or_insert_with(|| emitted_inst_count(caller))
                                    > orig_insts[fi] + CALLER_INST_BUDGET);
                        // Once a caller's frame has grown past CALLER_FRAME_SLOTS and
                        // multiplied its pre-inline size, keep a mandatory request and
                        // any candidate whose splice relocates no frame slots -- the
                        // gate bounds frame growth, and such a candidate causes none.
                        // The absolute bound is enforced per splice (see
                        // `inline_caller_multi_block`), where the growth is known
                        // exactly.
                        let only_frame_free = locals > CALLER_FRAME_SLOTS
                            && locals > orig_locals[fi].saturating_mul(FRAME_GROWTH_FACTOR);
                        // Splicing a self-recursive call would expand indefinitely,
                        // so the caller's own entry is excluded from its view.
                        let gate = u8::from(only_marked) | (u8::from(only_frame_free) << 1);
                        let caller_sec = caller.section.as_deref();
                        let local = pool.view(gate, caller.ent_pc, caller_sec);
                        // Fast O(callees) candidate check using `call_targets[fi]`.
                        if local.is_empty()
                            || !call_targets[fi]
                                .iter()
                                .any(|(pc, _)| local.get(pc).is_some())
                        {
                            return false;
                        }
                        let local_any_unrolled = local.any_unrolled();
                        // Drop `local` borrow of `caller.section` before mutable splice.
                        let _ = local;
                        let caller_sec_owned = caller.section.clone();
                        let local = pool.view(gate, caller.ent_pc, caller_sec_owned.as_deref());
                        let room = (!marked_past_budget).then(|| {
                            let cur_em = *em.get_or_insert_with(|| emitted_inst_count(caller));
                            (orig_insts[fi] + CALLER_INST_BUDGET).saturating_sub(cur_em)
                        });
                        // A caller with phis can inline single-block callees. The
                        // flat splice keeps block ids fixed, so a phi's incoming.0
                        // (a block id) stays valid, and the value-remap fixpoint
                        // converges every phi's incoming value -- including a loop
                        // back-edge whose definition follows the phi in array order.
                        // A computed-goto caller is handled the same way: the flat
                        // splice rebuilds the block array one-to-one, leaving every
                        // block id, `Inst::BlockAddr`, and `computed_goto_targets`
                        // entry valid. Multi-block splicing shifts block ids and
                        // carries each of those reference sets across the shift.
                        let spliced = inline_caller(
                            caller,
                            &local,
                            &facts,
                            &mut SlotPlacement {
                                regions: reg.get_or_insert_with(|| {
                                    CallerRegions::new(
                                        repacked
                                            && crate::c5::codegen::ssa::slot_coalesce::shares_storage(
                                                caller,
                                            ),
                                    )
                                }),
                                cyclic,
                                sp_tainted: &sp_tainted,
                                orig_locals: orig_locals[fi],
                                own_cells: own_cells[fi],
                                stack,
                                cycle_of: &cycle_of,
                                cycle_budget: cbudget,
                                whole_vector: if abi.arch == crate::c5::codegen::Arch::X86_64 {
                                    32
                                } else {
                                    16
                                },
                                room,
                            },
                        );
                        if spliced {
                            // The splice relocated the callee's own local slots into
                            // this caller's frame; mark it so the post-inline mem2reg
                            // re-run promotes any now-address-free single-width slot.
                            caller.did_inline = true;
                            // A spliced callee whose loops were unrolled carries
                            // constant-offset array accesses into the caller; mark
                            // the caller so the post-inline scalar promotion scans it.
                            if local_any_unrolled {
                                caller.did_unroll = true;
                            }
                        }
                        if large_unit {
                            caller.use_counts.clear();
                            caller.cfg.clear();
                        }
                        spliced
                    },
                );
                for ((fi, _, _, _, _), spliced) in work.into_iter().zip(spliced_flags) {
                    if spliced {
                        modified_in_round.push(fi);
                    }
                }
            }
            drop(round_clones);
            for (fi, f) in work_funcs {
                funcs[fi] = f;
            }
            if modified_in_round.is_empty() {
                break;
            }
            prev_modified.clear();
            let updated_targets =
                crate::c5::codegen::ssa::parallel::map_slice(&modified_in_round, |&fi| {
                    extract_call_targets(&funcs[fi])
                });
            for (&fi, (targets, self_sites, rec)) in modified_in_round.iter().zip(updated_targets) {
                verdicts[fi] = None;
                cleaned_est[fi] = None;
                cached_facts[fi] = None;
                cur_emitted[fi] = None;
                call_targets[fi] = targets;
                self_site_counts[fi] = self_sites;
                is_recursive[fi] = rec;
                prev_modified.insert(fi);
            }
            if let Some(succ) = devirt_succ.as_mut() {
                for &fi in &modified_in_round {
                    succ[fi] = devirt_succ_row(&funcs[fi], &idx_of);
                }
            }
            pending_devirt = modified_in_round;
            let _ = iter;
        }
        if large_unit {
            cached_facts.fill_with(|| None);
            crate::c5::codegen::ssa::shadow::maybe_trim_heap();
        }
    }
    // Pairs the final round's splices created have had no sweep yet.
    if !pending_devirt.is_empty() {
        devirtualize_indirect_calls(
            funcs,
            &sp_tainted,
            &regions,
            code_syms,
            extern_fns,
            Some(&pending_devirt),
            Some(&idx_of),
            Some(&mut devirt_succ),
        );
    }
    // Report each inline request the pass could not honor. The scan
    // runs only for a row the level resolution leaves reportable; the
    // detection is factored into `unhonoured_inline` so it is
    // unit-testable apart from the sink.
    for request in [Request::Mandatory, Request::Hint] {
        if sink.level(request.code(), None) == Level::Ignore {
            continue;
        }
        for (i, reason) in unhonoured_inline(funcs, cap, abi, request) {
            sink.emit(
                request.code(),
                None,
                alloc::format!(
                    "`{name}` is {request} but was not inlined: {reason}",
                    name = funcs[i].name,
                ),
            );
        }
    }
}

/// Emitted instructions past which a self-recursive body is not spliced
/// into itself ([`inline_self`]).
const SELF_INLINE_BODY: usize = 48;

/// Splice rounds [`inline_self`] runs: recursion levels one call covers
/// beyond its own.
const SELF_INLINE_DEPTH: usize = 3;

/// Emitted instructions past which [`inline_self`] runs no further round.
const SELF_INLINE_TOTAL: usize = 240;

/// Multiple of its own size past which [`inline_self`] grows a function no
/// further: a body with one recursive call left takes its levels, one with
/// two, whose copies double each round, about one.
const SELF_INLINE_GROWTH: usize = 4;

/// The most values live across one of the function's own recursive calls.
fn live_across_self_calls(f: &FunctionSsa) -> usize {
    use crate::c5::codegen::ssa::{liveness::Liveness, operands};
    let reads = operands::operands_read(f, &operands::compute_use_counts(f));
    let ent = f.ent_pc;
    let own = |i: &Inst| matches!(i, Inst::Call { target_pc, .. } if *target_pc == ent);
    (Liveness::compute_reading(f, reads)
        .values_live_after(f, &own)
        .iter())
    .map(|(site, live)| live.iter().filter(|&&v| v != *site).count())
    .max()
    .unwrap_or(0)
}

/// Splice a small self-recursive function into its own recursive call
/// sites, a bounded number of levels deep, so each call does the work of
/// several recursion levels and pays the call, the return and the frame
/// once for them. Every round splices the body as it stood before the
/// first, after tail calls became loops, so a body with one recursive call
/// left grows by one copy a round; a round whose copies would take the
/// function past [`SELF_INLINE_TOTAL`] instructions, or past
/// [`SELF_INLINE_GROWTH`] times its own size, does not run. Each
/// level adds the values live across a recursive call to those the
/// innermost call crosses, so the levels stop where those values would
/// outnumber the `callee_saved` registers and spill.
pub(crate) fn inline_self(
    funcs: &mut [FunctionSsa],
    Limits {
        cap,
        stack,
        repacked,
        ..
    }: Limits,
    abi: Abi,
    callee_saved: usize,
) {
    if cap == 0 {
        return;
    }
    let has_raw_self_call = |f: &FunctionSsa| {
        f.insts
            .iter()
            .any(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == f.ent_pc))
    };
    if !funcs.iter().any(has_raw_self_call) {
        return;
    }
    let sp_tainted = crate::c5::ir::sp_asm_reachers(funcs);
    let sccs = call_graph_sccs(funcs);
    let cycle_of: BTreeMap<usize, usize> = funcs
        .iter()
        .enumerate()
        .filter(|(_, f)| sccs.cyclic.contains(&f.ent_pc))
        .map(|(i, f)| (f.ent_pc, sccs.comp[i]))
        .collect();
    let whole_vector = if abi.arch == crate::c5::codegen::Arch::X86_64 {
        32
    } else {
        16
    };
    // A call whose block returns its result is a tail call, already a
    // jump, which a splice would only copy.
    let self_calls = |f: &FunctionSsa| {
        let live = live_inst_mask(f);
        (f.blocks.iter())
            .flat_map(|b| b.inst_range.clone().map(move |v| (b, v)))
            .filter(|&(b, v)| {
                live[v as usize]
                    && matches!(f.insts[v as usize], Inst::Call { target_pc, .. } if target_pc == f.ent_pc)
                    && !matches!(b.terminator, crate::c5::ir::Terminator::Return(Some(r)) if r == v)
            })
            .count()
    };
    // A binary128 or x87 access lowers to a conversion sequence many times
    // the one instruction the size counts.
    let extended = |f: &FunctionSsa| {
        f.insts.iter().any(|i| match i {
            Inst::Load { kind, .. } | Inst::LoadLocal { kind, .. } => {
                matches!(kind, LoadKind::F80 | LoadKind::F128)
            }
            Inst::Store { kind, .. } | Inst::StoreLocal { kind, .. } => {
                matches!(kind, StoreKind::F80 | StoreKind::F128)
            }
            _ => false,
        })
    };
    crate::c5::codegen::ssa::parallel::for_each_mut(funcs, |f| {
        if !has_raw_self_call(f)
            || f.is_always_inline
            || f.has_seh()
            || f.locals > RECURSIVE_FRAME_SLOTS
            || extended(f)
        {
            return;
        }
        let body_size = emitted_inst_count(f);
        // A mandatory request is spliced wherever its call appears, its
        // own recursive call included, with no level bound.
        if self_calls(f) == 0 || body_size > SELF_INLINE_BODY || !candidacy(f, cap, abi, None, true)
        {
            return;
        }
        let across = live_across_self_calls(f).max(1);
        let depth = (callee_saved / across)
            .saturating_sub(1)
            .min(SELF_INLINE_DEPTH);
        if depth == 0 {
            return;
        }
        let body = f.clone();
        let body_facts = callee_facts(&body);
        let bodies = [&body];
        let mut facts: FactsMap<'_> = HashMap::new();
        facts.insert(body.ent_pc, &body_facts);
        let pool = CandidatePool::build(&bodies, |_| true, |_| true);
        let orig_locals = f.locals;
        let own_cells = lasting_cells(f, &live_inst_mask(f), true, 0);
        let mut regions = CallerRegions::new(
            repacked && crate::c5::codegen::ssa::slot_coalesce::shares_storage(f),
        );
        for _ in 0..depth {
            let caller = &mut *f;
            let sites = self_calls(caller);
            let grown = emitted_inst_count(caller) + sites * body_size;
            if sites == 0
                || regions.pooled_locals(caller.locals) > RECURSIVE_FRAME_SLOTS
                || grown > SELF_INLINE_TOTAL.min(SELF_INLINE_GROWTH * body_size)
            {
                break;
            }
            // Each site of the function's own cycle is spliced once a round.
            let mut cycle_budget: BTreeMap<usize, usize> = BTreeMap::new();
            if let Some(&k) = cycle_of.get(&caller.ent_pc) {
                cycle_budget.insert(k, sites);
            }
            // No entry pc names nothing, so the view keeps the function's own.
            let caller_sec = caller.section.clone();
            let local = pool.view(0, usize::MAX, caller_sec.as_deref());
            let spliced = inline_caller(
                caller,
                &local,
                &facts,
                &mut SlotPlacement {
                    regions: &mut regions,
                    cyclic: &sccs.cyclic,
                    sp_tainted: &sp_tainted,
                    orig_locals,
                    own_cells,
                    stack,
                    cycle_of: &cycle_of,
                    cycle_budget: &mut cycle_budget,
                    whole_vector,
                    room: None,
                },
            );
            if !spliced {
                break;
            }
            caller.did_inline = true;
        }
    });
}

/// Callees in `eligible` where every direct call site passes a compile-time
/// constant (`Imm` or local `ImmData`) at some parameter position, with at
/// least two distinct constant values across sites.
fn distinct_const_arg_callees(
    funcs: &[FunctionSsa],
    call_targets: &[Vec<(usize, usize)>],
    eligible: &HashSet<usize>,
) -> HashSet<usize> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum ParamConst {
        Unseen,
        One(i64),
        Distinct,
        NonConst,
    }
    let relevant: Vec<usize> = (0..funcs.len())
        .filter(|&fi| {
            eligible.contains(&funcs[fi].ent_pc)
                || call_targets[fi].iter().any(|(pc, _)| eligible.contains(pc))
        })
        .collect();
    let per_caller: Vec<Vec<(usize, Vec<Option<i64>>)>> =
        crate::c5::codegen::ssa::parallel::map_slice(&relevant, |&fi| {
            let f = &funcs[fi];
            let foreign_data: HashSet<ValueId> =
                f.extern_imm_data_refs.iter().map(|&(v, _)| v).collect();
            let mut rows = Vec::new();
            for blk in &f.blocks {
                for v in blk.inst_range.clone() {
                    let Inst::Call { target_pc, call } = &f.insts[v as usize] else {
                        continue;
                    };
                    if !eligible.contains(target_pc) {
                        continue;
                    }
                    let cvals: Vec<Option<i64>> = call
                        .args
                        .iter()
                        .map(|&a| {
                            if a == NO_VALUE {
                                None
                            } else {
                                match f.insts[a as usize] {
                                    Inst::Imm(k) => Some(k),
                                    Inst::ImmData(off) if !foreign_data.contains(&a) => Some(off),
                                    _ => None,
                                }
                            }
                        })
                        .collect();
                    rows.push((*target_pc, cvals));
                }
            }
            rows
        });
    let mut info: HashMap<usize, Vec<ParamConst>> = HashMap::with_capacity(eligible.len());
    for rows in per_caller {
        for (target_pc, cvals) in rows {
            let entry = info
                .entry(target_pc)
                .or_insert_with(|| vec![ParamConst::Unseen; cvals.len()]);
            if entry.len() > cvals.len() {
                entry.truncate(cvals.len());
            }
            for (slot, cval) in entry.iter_mut().zip(cvals) {
                *slot = match (*slot, cval) {
                    (ParamConst::NonConst, _) | (_, None) => ParamConst::NonConst,
                    (ParamConst::Unseen, Some(k)) => ParamConst::One(k),
                    (ParamConst::One(first), Some(k)) if first != k => ParamConst::Distinct,
                    (s, Some(_)) => s,
                };
            }
        }
    }
    info.into_iter()
        .filter_map(|(pc, slots)| {
            slots
                .into_iter()
                .any(|s| s == ParamConst::Distinct)
                .then_some(pc)
        })
        .collect()
}

/// Standalone devirtualization sweep for after the inline run: the
/// post-inline promotions (mem2reg on spliced callers, sroa) turn
/// function-pointer cells into `ImmCode` values and expose pairs the
/// in-run sweeps could not see. No splicing follows, so no region
/// record constrains the rewrite; the remaining guards are those of
/// `devirtualize_indirect_calls`.
pub(crate) fn devirtualize(
    funcs: &mut [FunctionSsa],
    code_syms: &BTreeMap<u32, usize>,
    extern_fns: &BTreeMap<usize, ExternFnTarget>,
) -> bool {
    let sp_tainted = crate::c5::ir::sp_asm_reachers(funcs);
    !devirtualize_indirect_calls(
        funcs,
        &sp_tainted,
        &[],
        code_syms,
        extern_fns,
        None,
        None,
        None,
    )
    .is_empty()
}

/// Which inline request a report covers: `always_inline` /
/// `__forceinline`, or the plain `inline` specifier.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Request {
    Mandatory,
    Hint,
}

impl Request {
    const fn code(self) -> Code {
        match self {
            Request::Mandatory => Code::ALWAYS_INLINE,
            Request::Hint => Code::INLINE,
        }
    }
}

impl core::fmt::Display for Request {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Request::Mandatory => "marked always_inline",
            Request::Hint => "declared inline",
        })
    }
}

/// Return `(index, reason)` for each function carrying `request` that the
/// pass left with at least one call out of line. An uncalled callee is
/// omitted -- nothing needed inlining -- as is one whose only remaining
/// references are address-taken, since no call site paid for it.
///
/// The reason is the candidate filter's rejection where the callee's own
/// shape is what stopped it. A shape the filter admits means a caller-side
/// gate held the remaining call, and only the callee's explicit section
/// is recoverable after the fact: the frame and growth gates read the
/// caller's pre-inline size, which the run has already overwritten.
fn unhonoured_inline(
    funcs: &[FunctionSsa],
    cap: u32,
    abi: Abi,
    request: Request,
) -> Vec<(usize, alloc::string::String)> {
    // One pass over the tape rather than a scan per reported function:
    // this runs on every `-O` compile for the mandatory report.
    let mut first_caller: BTreeMap<usize, usize> = BTreeMap::new();
    for (gi, g) in funcs.iter().enumerate() {
        for inst in &g.insts {
            if let Inst::Call { target_pc, .. } = inst {
                first_caller.entry(*target_pc).or_insert(gi);
            }
        }
    }
    let mut out = Vec::new();
    for i in 0..funcs.len() {
        let want = match request {
            Request::Mandatory => funcs[i].is_always_inline,
            Request::Hint => funcs[i].is_inline && !funcs[i].is_always_inline,
        };
        if !want {
            continue;
        }
        let Some(caller) = first_caller.get(&funcs[i].ent_pc).map(|&gi| &funcs[gi]) else {
            continue;
        };
        let mut reason = alloc::string::String::new();
        if is_inline_candidate(&funcs[i], cap, abi, Some(&mut reason)) {
            use core::fmt::Write;
            reason.clear();
            let _ = match &funcs[i].section {
                Some(s) if funcs[i].section != caller.section => {
                    write!(reason, "section `{s}` differs from the caller's")
                }
                _ => write!(reason, "the call in `{}` was not spliced", caller.name),
            };
        }
        out.push((i, reason));
    }
    out
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use crate::c5::codegen::Target;

    fn call_to(target_pc: usize) -> Inst {
        Inst::Call {
            target_pc,
            call: CallOperands {
                args: Vec::new(),
                fixed_args: 0,
                callee_variadic: false,
                fp_return: false,
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                callee_conv: crate::c5::codegen::CallConv::Target,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
            }
            .into(),
        }
    }

    /// Single-block asm callee writing an output through an own local
    /// (reloc-splice shape) with `locals` frame slots.
    fn asm_callee(ent_pc: usize, locals: i64) -> FunctionSsa {
        asm_callee_with_template(ent_pc, locals, b"mov %0, 1")
    }

    fn asm_callee_with_template(ent_pc: usize, locals: i64, template: &[u8]) -> FunctionSsa {
        use crate::c5::ir::{AsmBlock, AsmConstraint, AsmOperand, AsmSeg};
        let insts = alloc::vec![
            Inst::LocalAddr(-1),
            Inst::InlineAsm {
                asm: alloc::boxed::Box::new(AsmBlock {
                    template: template.to_vec(),
                    operands: alloc::vec![AsmOperand {
                        constraint: AsmConstraint::Reg,
                        is_output: true,
                        is_rw: false,
                        width: 8,
                        seg: AsmSeg::None,
                        static_arg: false,
                        value: false,
                        volatile_object: false,
                        early_clobber: false,
                        fp_regs: crate::c5::ir::FpRegs::Any,
                    }],
                    clobber_regs: 0,
                    clobber_fp_regs: 0,
                    clobber_memory: false,
                    basic: false,
                    volatile: true,
                }),
                args: alloc::boxed::Box::new([0]),
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        FunctionSsa {
            ent_pc,
            locals,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..insts.len() as u32,
                terminator: Terminator::Return(Some(2)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// Two-block callee with `locals` slots whose body keeps a call to
    /// `inner_pc` (splices through the multi-block path; the inner call
    /// survives when `inner_pc` is not a candidate).
    fn calling_callee(ent_pc: usize, locals: i64, inner_pc: usize) -> FunctionSsa {
        let insts = alloc::vec![
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            call_to(inner_pc),
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        FunctionSsa {
            ent_pc,
            locals,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            blocks: alloc::vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..3,
                    terminator: Terminator::Jmp(1),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 3..4,
                    terminator: Terminator::Return(Some(3)),
                },
            ]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// Caller with `n_calls` sequential calls to `target_pc` and `locals`
    /// own slots.
    fn multi_call_caller(
        ent_pc: usize,
        locals: i64,
        target_pc: usize,
        n_calls: usize,
    ) -> FunctionSsa {
        let mut insts: Vec<Inst> = (0..n_calls).map(|_| call_to(target_pc)).collect();
        insts.push(Inst::Imm(0));
        let n = insts.len() as u32;
        FunctionSsa {
            ent_pc,
            locals,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); n as usize],
            f32_values: alloc::vec![false; n as usize].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(n - 1)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// Caller returning the sum of `n_calls` calls to `target_pc`, so each
    /// spliced body stays live.
    fn summing_caller(ent_pc: usize, target_pc: usize, n_calls: usize) -> FunctionSsa {
        let mut insts: Vec<Inst> = alloc::vec![call_to(target_pc)];
        for _ in 1..n_calls {
            let sum = insts.len() as u32 - 1;
            insts.push(call_to(target_pc));
            insts.push(Inst::Binop {
                op: crate::c5::ir::BinOp::Add,
                lhs: sum,
                rhs: sum + 1,
            });
        }
        let n = insts.len() as u32;
        FunctionSsa {
            ent_pc,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); n as usize],
            f32_values: alloc::vec![false; n as usize].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(n - 1)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// `f` with an own object of `cells` cells its code stores to, so the
    /// large-stack-frame bound measures growth against that frame.
    fn with_own_object(mut f: FunctionSsa, cells: i64) -> FunctionSsa {
        let n = f.insts.len() as u32;
        f.insts.push(Inst::StoreLocal {
            disp: 0,
            off: -cells,
            value: n - 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        });
        f.inst_src.push(crate::c5::ir::InstSrc::default());
        f.f32_values.push(false);
        f.blocks[0].inst_range.end = n + 1;
        f.locals = f.locals.max(cells);
        f.multi_cell_slots.push((-cells, cells));
        f
    }

    /// A callee returning no value stays out of line where the caller reads
    /// the call's result, which the splice would leave undefined, and is
    /// spliced where the result is unread.
    #[test]
    fn valueless_callee_is_not_spliced_under_a_read_result() {
        let abi = Target::LinuxX64.abi();
        let callee = FunctionSsa {
            ent_pc: 100,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default()],
            f32_values: alloc::vec![false].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(None),
            }]
            .into(),
            insts: alloc::vec![Inst::Imm(7)].into(),
            ..Default::default()
        };
        let caller = |next: Inst| FunctionSsa {
            ent_pc: 1,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 2],
            f32_values: alloc::vec![false; 2].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            insts: alloc::vec![call_to(100), next].into(),
            ..Default::default()
        };
        let calls = |f: &FunctionSsa| {
            f.insts
                .iter()
                .filter(|i| matches!(i, Inst::Call { .. }))
                .count()
        };
        let read = Inst::BinopI {
            op: crate::c5::ir::BinOp::Add,
            lhs: 0,
            rhs_imm: 1,
        };
        let mut funcs = alloc::vec![caller(read), callee.clone()];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(calls(&funcs[0]), 1, "a read result keeps the call");
        let mut funcs = alloc::vec![caller(Inst::Imm(1)), callee];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(calls(&funcs[0]), 0, "an unread result is spliced");
    }

    /// A call-free (pooled) callee spliced at 8 sites grows the caller's
    /// frame by one region, not one per site.
    #[test]
    fn callfree_region_pools_across_sites() {
        let abi = Target::LinuxX64.abi();
        let mut funcs = alloc::vec![multi_call_caller(1, 2, 100, 8), asm_callee(100, 4),];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert!(
            funcs[0]
                .insts
                .iter()
                .all(|i| !matches!(i, Inst::Call { .. })),
            "all 8 sites must inline"
        );
        assert_eq!(
            funcs[0].locals, 6,
            "8 splices of a 4-slot call-free callee must add one 4-slot region"
        );
    }

    /// In a frame repacked after the pass, each of the 8 splices takes slots
    /// of its own, and the frame budget still charges the one region.
    #[test]
    fn repacked_splices_take_slots_of_their_own() {
        let abi = Target::LinuxX64.abi();
        let mut funcs = alloc::vec![multi_call_caller(1, 2, 100, 8), asm_callee(100, 4),];
        run_repacked(&mut funcs, 32, abi, &BTreeMap::new(), true);
        assert!(
            funcs[0]
                .insts
                .iter()
                .all(|i| !matches!(i, Inst::Call { .. })),
            "all 8 sites must inline"
        );
        assert_eq!(funcs[0].locals, 2 + 8 * 4, "one 4-slot region per splice");
    }

    /// A call-bearing callee off every call cycle reuses one per-callee
    /// region across its sites.
    #[test]
    fn offcycle_callee_region_reused_across_sites() {
        let abi = Target::LinuxX64.abi();
        let mut funcs = alloc::vec![multi_call_caller(1, 2, 200, 2), calling_callee(200, 3, 999),];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        let inner_calls = funcs[0]
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 999))
            .count();
        assert_eq!(inner_calls, 2, "both spliced bodies keep the inner call");
        assert_eq!(
            funcs[0].locals, 5,
            "2 splices of a 3-slot off-cycle callee must share one region"
        );
    }

    /// A callee whose only call is indirect shares a region across its
    /// sites: the target is never spliced and runs in a frame of its
    /// own, so the call is opaque like an external one -- neither a
    /// cycle member nor a stack-pointer taint source.
    #[test]
    fn indirect_call_callee_shares_region_across_sites() {
        let abi = Target::LinuxX64.abi();
        let insts = alloc::vec![
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::Imm(0x4000),
            Inst::CallIndirect {
                target: 2,
                callee_variadic: false,
                call: CallOperands {
                    args: alloc::vec![],
                    callee_conv: crate::c5::codegen::CallConv::Target,
                    fixed_args: 0,
                    callee_variadic: false,
                    fp_return: false,
                    fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                    low_word_args: 0,
                    arg_widths: crate::c5::ir::ArgWidths::default(),
                    arg_aggs: alloc::vec![],
                    ret_agg: None,
                    ret_slot_local: 0,
                    parts: Vec::new()
                }
                .into()
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let callee = FunctionSsa {
            ent_pc: 200,
            locals: 3,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 5],
            f32_values: alloc::vec![false; 5].into(),
            blocks: alloc::vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..4,
                    terminator: Terminator::Jmp(1),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 4..5,
                    terminator: Terminator::Return(Some(4)),
                },
            ]
            .into(),
            insts: insts.into(),
            ..Default::default()
        };
        let mut funcs = alloc::vec![multi_call_caller(1, 2, 200, 2), callee];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        let indirect = funcs[0]
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::CallIndirect { .. }))
            .count();
        assert_eq!(indirect, 2, "both spliced bodies keep the indirect call");
        assert_eq!(
            funcs[0].locals, 5,
            "2 splices of a 3-slot indirect-calling callee must share one region"
        );
    }

    /// A callee on a call cycle appends a region per site: a later round
    /// can splice its mutual-recursion partner -- and with it another
    /// activation of the callee -- inside a prior body, so its regions
    /// never share.
    #[test]
    fn cycle_member_regions_append_per_site() {
        let abi = Target::LinuxX64.abi();
        let partner = FunctionSsa {
            ent_pc: 400,
            is_variadic: true,
            insts: alloc::vec![call_to(300), Inst::Imm(0)].into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 2],
            f32_values: alloc::vec![false; 2].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            ..Default::default()
        };
        let mut funcs = alloc::vec![
            multi_call_caller(1, 2, 300, 2),
            calling_callee(300, 2, 400),
            partner,
        ];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(
            funcs[0].locals, 6,
            "2 splices of a 2-slot cycle member must append 2 regions"
        );
    }

    /// Single-block leaf returning a constant, with `locals` frame slots
    /// its body never names. The flat splice reproduces none of them, so
    /// it relocates nothing into the caller.
    fn flat_leaf(ent_pc: usize, locals: i64) -> FunctionSsa {
        FunctionSsa {
            ent_pc,
            locals,
            insts: alloc::vec![Inst::Imm(7)].into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default()],
            f32_values: alloc::vec![false].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(Some(0)),
            }]
            .into(),
            ..Default::default()
        }
    }

    /// The caller frame gate bounds frame growth, so a callee that causes
    /// none passes it. A leaf's own declared slots are not that growth:
    /// the flat path allocates no caller slot for them. The shape is the
    /// one a fixpoint produces -- iteration 1 splices the 400-slot callee
    /// (gate not yet hit) and materializes its call to the leaf,
    /// iteration 2 re-checks the gate at 402 slots and splices the leaf.
    #[test]
    fn flat_leaf_inlines_past_the_caller_frame_gate() {
        let abi = Target::LinuxX64.abi();
        for marked in [false, true] {
            let mut leaf = flat_leaf(600, 4);
            leaf.is_inline = marked;
            let mut funcs = alloc::vec![
                multi_call_caller(1, 2, 500, 1),
                calling_callee(500, 400, 600),
                leaf,
            ];
            run(&mut funcs, 32, abi, &BTreeMap::new());
            assert!(
                funcs[0].locals > CALLER_FRAME_SLOTS,
                "the caller must be past the gate for this to mean anything"
            );
            assert!(
                !funcs[0]
                    .insts
                    .iter()
                    .any(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 600)),
                "marked={marked}: a leaf relocating no slot must still splice"
            );
        }
    }

    /// The caller frame gate: once a caller's locals exceed both bounds,
    /// an optional callee that relocates frame slots is no longer
    /// spliced; a mandatory request still is. The per-site regions of an
    /// sp-asm callee carry the caller past the bounds inside one round,
    /// and the round's splice cap leaves the remaining sites for the next
    /// one, where the gate is read.
    #[test]
    fn caller_frame_gate_blocks_optional_inlining() {
        let abi = Target::LinuxX64.abi();
        let over = 8;
        for always in [false, true] {
            let mut callee = asm_callee_with_template(100, 4, b"mov %%rsp, (%0)");
            callee.is_inline = always;
            callee.is_always_inline = always;
            // 64 splices of 4 slots stay within 11 times the caller's own
            // 30 cells and carry it past both pre-filter bounds.
            let mut funcs = alloc::vec![
                with_own_object(
                    multi_call_caller(1, 2, 100, MAX_MULTI_BLOCK_SPLICE_STEPS + over),
                    30
                ),
                callee,
            ];
            run(&mut funcs, 32, abi, &BTreeMap::new());
            let calls = funcs[0]
                .insts
                .iter()
                .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 100))
                .count();
            assert_eq!(
                calls,
                if always { 0 } else { over },
                "always={always}: gate must block exactly the optional frame-growing case"
            );
        }
    }

    /// The per-step splice cap bounds optional inlining only: a caller
    /// whose optional sites exhaust every round's cap still has its
    /// mandatory (`always_inline`) site spliced, wherever it sits.
    #[test]
    fn mandatory_site_is_spliced_past_the_cap() {
        let abi = Target::LinuxX64.abi();
        let optional_sites = MAX_MULTI_BLOCK_SPLICE_STEPS * INLINE_FIXPOINT_ITERS + 1;
        let mut caller = multi_call_caller(1, 2, 100, optional_sites);
        caller.insts.insert(optional_sites, call_to(200));
        caller.inst_src.push(crate::c5::ir::InstSrc::default());
        caller.f32_values.push(false);
        let n = caller.insts.len() as u32;
        caller.blocks[0].inst_range = 0..n;
        caller.blocks[0].terminator = Terminator::Return(Some(n - 1));
        let mut mandatory = asm_callee(200, 4);
        mandatory.is_inline = true;
        mandatory.is_always_inline = true;
        let mut funcs = alloc::vec![caller, asm_callee(100, 4), mandatory];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        let calls = |pc: usize| {
            funcs[0]
                .insts
                .iter()
                .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == pc))
                .count()
        };
        assert_eq!(calls(200), 0, "the mandatory site must be spliced");
        assert!(
            calls(100) > 0,
            "the optional sites must have exhausted the cap"
        );
    }

    /// A body the size of the call it replaces leaves the caller's
    /// instruction count alone. The caller is still marked as spliced,
    /// which is what routes it to the post-inline promotions.
    #[test]
    fn a_size_neutral_splice_marks_the_caller() {
        let abi = Target::LinuxX64.abi();
        let mut funcs = alloc::vec![multi_call_caller(1, 2, 600, 1), flat_leaf(600, 0)];
        let before = funcs[0].insts.len();
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(funcs[0].insts.len(), before, "one call for one value");
        assert!(
            !funcs[0]
                .insts
                .iter()
                .any(|i| matches!(i, Inst::Call { .. })),
            "the call is gone"
        );
        assert!(funcs[0].did_inline, "and the caller is marked spliced");
    }

    /// The frame cost is the slots a splice relocates, so it follows the
    /// path the splice takes: zero for a flat single-block callee whatever
    /// it declares, the relocated slot count for one the reloc path takes.
    #[test]
    fn frame_cost_follows_the_splice_path() {
        assert_eq!(callee_facts(&flat_leaf(600, 4)).frame_cost, 0);
        assert_eq!(callee_facts(&asm_callee(600, 4)).frame_cost, 4);
        assert_eq!(callee_facts(&calling_callee(500, 6, 600)).frame_cost, 6);
    }

    fn calls_to(f: &FunctionSsa, pc: usize) -> usize {
        f.insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == pc))
            .count()
    }

    /// The frame budget caps what splices add: a caller whose own frame is
    /// already past one page still takes a callee that adds a few slots.
    #[test]
    fn a_large_caller_absorbs_a_small_callee() {
        let abi = Target::LinuxX64.abi();
        let mut funcs = alloc::vec![
            multi_call_caller(1, CALLER_FRAME_ABS_SLOTS + 88, 500, 1),
            calling_callee(500, 4, 600),
            leaf(600),
        ];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(calls_to(&funcs[0], 500), 0, "the small callee is spliced");
    }

    /// The instruction budget caps what splices add: a caller past it on
    /// its own still takes a small callee the source did not mark `inline`.
    #[test]
    fn a_long_caller_absorbs_a_small_unmarked_callee() {
        let abi = Target::LinuxX64.abi();
        let mut caller = multi_call_caller(1, 1, 500, 1);
        let body: Vec<Inst> = (0..CALLER_INST_BUDGET + 64)
            .flat_map(|_| {
                [
                    Inst::Imm(3),
                    Inst::StoreLocal {
                        disp: 0,
                        off: -1,
                        value: 0,
                        kind: StoreKind::I64,
                        volatile: true,
                        nsw: false,
                    },
                ]
            })
            .collect();
        let n = body.len() as u32;
        for inst in caller.insts.iter_mut() {
            inst.for_each_operand_mut(|v| *v += n);
        }
        let mut insts = body;
        for (i, inst) in insts.iter_mut().enumerate() {
            if let Inst::StoreLocal { value, .. } = inst {
                *value = i as u32 - 1;
            }
        }
        insts.append(&mut caller.insts);
        caller.insts = insts.into();
        let total = caller.insts.len() as u32;
        caller.inst_src = alloc::vec![crate::c5::ir::InstSrc::default(); total as usize];
        caller.f32_values = alloc::vec![false; total as usize].into();
        caller.blocks[0].inst_range = 0..total;
        caller.blocks[0].terminator = Terminator::Return(Some(total - 1));
        assert!(emitted_inst_count(&caller) > CALLER_INST_BUDGET);
        let mut funcs = alloc::vec![caller, calling_callee(500, 4, 600), leaf(600)];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(calls_to(&funcs[0], 500), 0, "the small callee is spliced");
    }

    /// Splices are charged against one budget per caller: two callees whose
    /// slots together pass it take the first and leave the second.
    #[test]
    fn splices_past_the_frame_budget_stay_out_of_line() {
        let abi = Target::LinuxX64.abi();
        let half = CALLER_FRAME_ABS_SLOTS / 2 + 44;
        let mut caller = multi_call_caller(1, 0, 500, 1);
        caller.insts.insert(1, call_to(501));
        caller.inst_src.push(crate::c5::ir::InstSrc::default());
        caller.f32_values.push(false);
        caller.blocks[0].inst_range = 0..3;
        caller.blocks[0].terminator = Terminator::Return(Some(2));
        // An own frame 11 times which holds both splices, so the absolute
        // bound alone decides.
        let factor = 1 + StackGrowth::DEFAULT.growth / 100;
        let caller = with_own_object(caller, 2 * half / factor + 1);
        let wide = |pc: usize| {
            let mut c = calling_callee(pc, half, 600);
            // One object spans the whole frame, so the splice keeps every cell.
            c.multi_cell_slots = alloc::vec![(-half, half)];
            c
        };
        let mut funcs = alloc::vec![caller, wide(500), wide(501), leaf(600)];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(
            calls_to(&funcs[0], 500) + calls_to(&funcs[0], 501),
            1,
            "exactly one of the two fits the budget"
        );
    }

    /// The `StackGrowth` bounds: an optional splice whose growth
    /// carries the caller's frame past 256 bytes and past 11 times the
    /// caller's own frame stays a call; a mandatory one is spliced, and so
    /// is one that stays under either bound.
    #[test]
    fn a_large_frame_callee_stays_out_of_a_small_caller() {
        let abi = Target::LinuxX64.abi();
        let wide = |cells: i64, always: bool| {
            let mut c = calling_callee(500, cells, 600);
            c.multi_cell_slots = alloc::vec![(-cells, cells)];
            c.is_inline = always;
            c.is_always_inline = always;
            c
        };
        for (own, cells, always, spliced) in [
            (2, 40, false, false),
            (2, 40, true, true),
            (4, 30, false, true),
            (0, StackGrowth::DEFAULT.frame / 8, false, true),
        ] {
            let caller = multi_call_caller(1, 0, 500, 1);
            let caller = if own > 0 {
                with_own_object(caller, own)
            } else {
                caller
            };
            let mut funcs = alloc::vec![caller, wide(cells, always), leaf(600)];
            run(&mut funcs, 32, abi, &BTreeMap::new());
            assert_eq!(
                calls_to(&funcs[0], 500) == 0,
                spliced,
                "own={own} callee={cells} always={always}"
            );
        }
        // `-fconserve-stack`: 192 bytes is within 256 but past 100, and
        // 24 cells past 400% over 4.
        for (stack, spliced) in [(StackGrowth::DEFAULT, true), (StackGrowth::CONSERVE, false)] {
            let caller = with_own_object(multi_call_caller(1, 0, 500, 1), 4);
            let mut funcs = alloc::vec![caller, wide(20, false), leaf(600)];
            super::run(
                &mut funcs,
                Limits {
                    cap: 32,
                    stack,
                    repacked: false,
                    marked_past_budget: true,
                },
                abi,
                &BTreeMap::new(),
                &BTreeMap::new(),
                &BTreeSet::new(),
                &mut BTreeMap::new(),
                &mut Sink::default(),
            );
            assert_eq!(calls_to(&funcs[0], 500) == 0, spliced, "{}%", stack.growth);
        }
    }

    /// `growth` is what `place` adds to the frame for the same request:
    /// nothing for a region that holds the request, the difference for
    /// the region on top of the frame, the whole request otherwise.
    #[test]
    fn region_growth_matches_placement() {
        for (pool, needed, locals) in [
            (Some((10, 4)), 3, 20),
            (Some((10, 4)), 6, 14),
            (Some((10, 4)), 6, 20),
            (None, 5, 20),
        ] {
            let mut r = CallerRegions {
                pool,
                ..Default::default()
            };
            let grows = r.growth(Some(RegionKey::Pool), needed, locals);
            let base = r.place(Some(RegionKey::Pool), needed, locals);
            assert_eq!(
                grows,
                (base + needed).max(locals) - locals,
                "{pool:?} {needed} {locals}"
            );
        }
        assert_eq!(CallerRegions::default().growth(None, 5, 20), 5);
    }

    /// The absolute frame bound: a callee whose relocated slots would
    /// carry the caller's region past one page is not spliced, even though
    /// the caller's frame has not grown relative to its pre-inline size,
    /// so the relative gate never fires. A mandatory request is still
    /// honored.
    #[test]
    fn caller_frame_absolute_bound_blocks_optional_inlining() {
        let abi = Target::LinuxX64.abi();
        for always in [false, true] {
            // The same shape the relative-gate test uses, whose 400-slot
            // callee is spliced in the first round; here the callee's own
            // slots alone cross the absolute bound, so the caller's
            // starting frame is irrelevant and the relative gate cannot be
            // what blocks it.
            let mut callee = calling_callee(500, CALLER_FRAME_ABS_SLOTS + 1, 600);
            // One object spans the whole frame, so the splice keeps every cell.
            callee.multi_cell_slots =
                alloc::vec![(-(CALLER_FRAME_ABS_SLOTS + 1), CALLER_FRAME_ABS_SLOTS + 1)];
            callee.is_inline = always;
            callee.is_always_inline = always;
            let leaf = FunctionSsa {
                ent_pc: 600,
                insts: alloc::vec![Inst::Imm(7)].into(),
                inst_src: alloc::vec![crate::c5::ir::InstSrc::default()],
                f32_values: alloc::vec![false].into(),
                blocks: alloc::vec![Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Return(Some(0)),
                }]
                .into(),
                ..Default::default()
            };
            let mut funcs = alloc::vec![multi_call_caller(1, 2, 500, 1), callee, leaf];
            run(&mut funcs, 32, abi, &BTreeMap::new());
            let calls = funcs[0]
                .insts
                .iter()
                .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 500))
                .count();
            assert_eq!(
                calls,
                usize::from(!always),
                "always={always}: absolute bound must block exactly the optional case"
            );
        }
    }

    /// A callee whose asm names the stack pointer appends a region per
    /// site: a stack switch can park one activation -- suspended mid-body
    /// on another stack -- while a later site runs, so sites never share.
    #[test]
    fn sp_asm_callee_regions_append_per_site() {
        let abi = Target::LinuxX64.abi();
        let mut funcs = alloc::vec![
            multi_call_caller(1, 2, 100, 2),
            asm_callee_with_template(100, 4, b"mov %%rsp, (%0)"),
        ];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(
            funcs[0].locals, 10,
            "2 sites of a 4-slot sp-asm callee append"
        );
    }

    /// A caller that can come to execute stack-pointer asm -- here through
    /// a call to a non-candidate holding one -- gets no region sharing for
    /// any callee.
    #[test]
    fn sp_tainted_caller_disables_region_reuse() {
        let abi = Target::LinuxX64.abi();
        let mut caller = multi_call_caller(1, 2, 100, 2);
        caller.insts.insert(0, call_to(999));
        caller.inst_src.push(crate::c5::ir::InstSrc::default());
        caller.f32_values.push(false);
        let end = caller.insts.len() as u32;
        caller.blocks[0].inst_range = 0..end;
        caller.blocks[0].terminator = Terminator::Return(Some(end - 1));
        let mut sw = asm_callee_with_template(999, 1, b"mov %%rsp, (%0)");
        sw.is_noinline = true; // keep it out of the candidate set
        let mut funcs = alloc::vec![caller, asm_callee(100, 4), sw];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(funcs[0].locals, 10, "sp-tainted caller: sites append");
    }

    /// Stack-pointer template detection: x86 and arm64 spellings match;
    /// mnemonics merely containing the letters do not.
    #[test]
    fn sp_template_detection() {
        use crate::c5::ir::AsmBlock;
        let blk = |t: &[u8]| AsmBlock {
            template: t.to_vec(),
            operands: alloc::vec![],
            clobber_regs: 0,
            clobber_fp_regs: 0,
            clobber_memory: false,
            basic: false,
            volatile: true,
        };
        for t in [
            b"mov %%rsp, 24(%%rdx)".as_slice(),
            b"mov %0, %%rsp",
            b"mov x9, sp",
            b"add sp, sp, #16",
            b"mov w9, wsp",
            b"mov %esp, %eax",
        ] {
            assert!(blk(t).references_sp());
        }
        for t in [
            b"casp x0, x1, x2, x3, [x5]".as_slice(),
            b"stp x29, x30, [x8]",
            b"mov %0, 1",
            b"cpuid",
        ] {
            assert!(!blk(t).references_sp());
        }
    }

    /// Direct-call cycle membership: mutual recursion and self edges are
    /// members; acyclic callers and leaves are not.
    #[test]
    fn call_cycle_membership() {
        let f = |ent_pc: usize, targets: &[usize]| FunctionSsa {
            ent_pc,
            insts: targets.iter().map(|&t| call_to(t)).collect(),
            ..Default::default()
        };
        let funcs = alloc::vec![f(1, &[2]), f(2, &[1]), f(3, &[1]), f(4, &[4]), f(5, &[]),];
        let sccs = call_graph_sccs(&funcs);
        assert_eq!(sccs.cyclic, BTreeSet::from([1, 2, 4]));
        // Mutual recursion is one component; a caller of it is another,
        // numbered above the component it reaches.
        assert_eq!(sccs.comp[0], sccs.comp[1]);
        assert!(sccs.comp[2] > sccs.comp[0]);
    }

    /// A self-recursive callee is not a candidate: inlining it does not
    /// remove the recursion, so it would only unroll the call tree.
    #[test]
    fn self_recursive_callee_is_rejected() {
        let abi = Target::LinuxX64.abi();
        let call_self = Inst::Call {
            target_pc: 5,
            call: CallOperands {
                args: Vec::new(),
                fixed_args: 0,
                callee_variadic: false,
                fp_return: false,
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                callee_conv: crate::c5::codegen::CallConv::Target,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
            }
            .into(),
        };
        let f = FunctionSsa {
            ent_pc: 5,
            insts: alloc::vec![call_self, Inst::Imm(0)].into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 2],
            f32_values: alloc::vec![false; 2].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            ..Default::default()
        };
        let mut reason = alloc::string::String::new();
        assert!(!is_inline_candidate(&f, 32, abi, Some(&mut reason)));
        assert_eq!(reason, "self-recursive");
    }

    /// A byte-access helper the way the byte-merge pass leaves it: one
    /// wide load plus a byte-order reversal carrying the result, with
    /// the superseded per-byte tree still in the arena unread.
    fn superseded_byte_helper(ent_pc: usize, groups: usize, merged: bool) -> FunctionSsa {
        let mut insts = alloc::vec![Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        }];
        if merged {
            insts.push(Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            });
            insts.push(Inst::Bswap { value: 1, width: 8 });
        }
        let mut acc = NO_VALUE;
        for g in 0..groups {
            insts.push(Inst::Load {
                addr: 0,
                disp: g as i32,
                kind: LoadKind::U8,
                volatile: false,
                align: 0,
                pc_rel: false,
            });
            let byte = insts.len() as ValueId - 1;
            // In range and nonzero, so the cleanup the size is measured
            // after keeps every shift.
            insts.push(Inst::BinopI {
                op: BinOp::Shl,
                lhs: byte,
                rhs_imm: (8 * (g % 7 + 1)) as i64,
            });
            let shifted = insts.len() as ValueId - 1;
            acc = if acc == NO_VALUE {
                shifted
            } else {
                insts.push(Inst::Binop {
                    op: BinOp::Or,
                    lhs: acc,
                    rhs: shifted,
                });
                insts.len() as ValueId - 1
            };
        }
        // The merge repoints the Return at the wide load and leaves the
        // tree unread; without it the tree is the body.
        let result = if merged { 2 } else { acc };
        let n = insts.len() as u32;
        FunctionSsa {
            ent_pc,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(result)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// The cap is a code-growth bound, so it measures what the emit
    /// issues: a helper whose arena is four times the cap still inlines
    /// when what survives is three instructions.
    #[test]
    fn superseded_values_do_not_count_against_the_body_cap() {
        let abi = Target::LinuxX64.abi();
        let f = superseded_byte_helper(5, 40, true);
        assert!(f.insts.len() > 3 * 32, "the arena must exceed the cap");
        assert_eq!(
            emitted_inst_count(&f),
            4,
            "ParamRef + Load + Bswap + Return"
        );
        assert!(is_inline_candidate(&f, 32, abi, None));
    }

    /// The same arena with the tree still feeding the Return: nothing is
    /// superseded, the emit issues all of it, and the cap holds.
    #[test]
    fn live_body_over_the_cap_stays_out_of_line() {
        let abi = Target::LinuxX64.abi();
        let f = superseded_byte_helper(5, 40, false);
        assert_eq!(emitted_inst_count(&f), f.insts.len() + 1);
        let mut reason = alloc::string::String::new();
        assert!(!is_inline_candidate(&f, 32, abi, Some(&mut reason)));
        assert_eq!(reason, "121 insts > cap 32");
    }

    /// `superseded_byte_helper(_, n, false)` emits `3n + 1`
    /// instructions: the `n` whose body lands just under `bound`, and the
    /// `n` whose body lands well past it.
    fn helper_ns(bound: usize) -> (usize, usize) {
        ((bound - 1) / 3, (2 * bound) / 3)
    }

    /// The `inline` specifier raises the body-size bound; it does not
    /// remove it. A marked body between `cap` and `MARKED_CAP_FACTOR`
    /// times it is a candidate, one past the product is not, and the
    /// report names the bound that was applied. A mandatory request is
    /// admitted at either size.
    #[test]
    fn the_inline_specifier_raises_the_body_cap_without_removing_it() {
        let abi = Target::LinuxX64.abi();
        let cap = 32u32;
        let marked = cap as usize * MARKED_CAP_FACTOR;
        let (n_under, n_over) = helper_ns(marked);
        let mut under = superseded_byte_helper(5, n_under, false);
        under.is_inline = true;
        assert!(emitted_inst_count(&under) > cap as usize);
        assert!(emitted_inst_count(&under) <= marked);
        assert!(is_inline_candidate(&under, cap, abi, None));

        let mut over = superseded_byte_helper(5, n_over, false);
        over.is_inline = true;
        let n = emitted_inst_count(&over);
        assert!(n > marked);
        let mut reason = alloc::string::String::new();
        assert!(!is_inline_candidate(&over, cap, abi, Some(&mut reason)));
        assert_eq!(reason, alloc::format!("{n} insts > cap {marked}"));

        over.is_always_inline = true;
        assert!(
            is_inline_candidate(&over, cap, abi, None),
            "a mandatory request carries no size bound"
        );
    }

    /// The same bound over the expanded count the round admits on: a
    /// marked callee under `MARKED_CAP_FACTOR` times the cap is spliced
    /// into its caller, one past it keeps its call.
    #[test]
    fn a_marked_body_past_the_raised_cap_keeps_its_call() {
        let abi = Target::LinuxX64.abi();
        let cap = 32u32;
        let (n_under, n_over) = helper_ns(cap as usize * MARKED_CAP_FACTOR);
        for (n, spliced) in [(n_under, true), (n_over, false)] {
            let mut callee = superseded_byte_helper(100, n, false);
            callee.is_inline = true;
            let mut funcs = alloc::vec![
                FunctionSsa {
                    ent_pc: 1,
                    insts: alloc::vec![call_to(100)].into(),
                    inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 1],
                    f32_values: alloc::vec![false; 1].into(),
                    blocks: alloc::vec![Block {
                        start_pc: 0,
                        term_src: Default::default(),
                        inst_range: 0..1,
                        terminator: Terminator::Return(Some(0)),
                    }]
                    .into(),
                    ..Default::default()
                },
                callee,
            ];
            run(&mut funcs, cap, abi, &BTreeMap::new());
            let calls = funcs[0]
                .insts
                .iter()
                .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 100))
                .count();
            assert_eq!(
                calls,
                usize::from(!spliced),
                "n={n}: a marked body is bounded at {b} emitted instructions",
                b = cap as usize * MARKED_CAP_FACTOR
            );
        }
    }

    /// A body measures small while its own calls are still calls; the
    /// caller pays the callee's expanded body once per site. The
    /// candidacy count weighs that expansion, so a mid-level helper
    /// under the cap on its own but over it once its leaves fold in
    /// stays out of line, and the leaves it calls do not.
    #[test]
    fn expanded_body_over_the_cap_stays_out_of_line() {
        // A leaf of 22 emitted instructions, and a mid-level body whose
        // own values are 2 and which calls the leaf twice.
        let leaf = superseded_byte_helper(1, 7, false);
        assert_eq!(emitted_inst_count(&leaf), 22);
        let mid = FunctionSsa {
            ent_pc: 2,
            insts: alloc::vec![call_to(1), call_to(1)].into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 2],
            f32_values: alloc::vec![false; 2].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            ..Default::default()
        };
        assert_eq!(emitted_inst_count(&mid), 3);
        let funcs = alloc::vec![leaf, mid];
        let sccs = call_graph_sccs(&funcs);
        // 3 + 2 * (22 - 1): each site trades its one call for the body.
        assert_eq!(
            inlined_inst_counts(&funcs, &[true, true], &sccs, 32),
            alloc::vec![22, 45]
        );
        let admitted = |cap: u32| {
            let e = inlined_inst_counts(&funcs, &[true, true], &sccs, cap);
            (0..2).filter(|&i| e[i] <= cap as usize).count()
        };
        // The leaf fits a cap of 32; the mid-level body does not, though
        // the values it holds do.
        assert_eq!(admitted(32), 1);
        assert_eq!(admitted(64), 2);
    }

    /// A call inside a cycle counts as one: the splice declines it, so it
    /// cannot expand away and must not run the estimate up.
    #[test]
    fn a_call_inside_a_cycle_does_not_expand_the_estimate() {
        let mutual = |ent_pc: usize, target: usize| FunctionSsa {
            ent_pc,
            insts: alloc::vec![Inst::Imm(0), call_to(target)].into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 2],
            f32_values: alloc::vec![false; 2].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            ..Default::default()
        };
        let funcs = alloc::vec![mutual(1, 2), mutual(2, 1)];
        let sccs = call_graph_sccs(&funcs);
        assert_eq!(sccs.cyclic, BTreeSet::from([1, 2]));
        assert_eq!(
            inlined_inst_counts(&funcs, &[true, true], &sccs, 32),
            alloc::vec![2, 2]
        );
    }

    /// The arena holds no branches, so a body whose live values fit the
    /// cap can still emit past it. Counting values alone admitted
    /// 30-block bodies at a cap of 64.
    #[test]
    fn block_branches_count_against_the_body_cap() {
        let abi = Target::LinuxX64.abi();
        // `n` blocks of one live value each, chained to a single Return:
        // a power of the parameter, read by the next block's.
        let chain = |n: usize| {
            let step = |i: usize| match i {
                0 => Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                _ => Inst::Binop {
                    op: crate::c5::ir::BinOp::Mul,
                    lhs: i as u32 - 1,
                    rhs: 0,
                },
            };
            let insts: Vec<Inst> = (0..n).map(step).collect();
            FunctionSsa {
                ent_pc: 5,
                n_params: 1,
                inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); n],
                f32_values: alloc::vec![false; n].into(),
                blocks: (0..n as u32)
                    .map(|i| Block {
                        start_pc: 0,
                        term_src: Default::default(),
                        inst_range: i..i + 1,
                        terminator: if i as usize + 1 == n {
                            Terminator::Return(Some(i))
                        } else {
                            Terminator::Jmp(i + 1)
                        },
                    })
                    .collect(),
                insts: insts.into(),
                ..Default::default()
            }
        };
        let f = chain(20);
        assert_eq!(emitted_inst_count(&f), 40, "20 values and 20 branches");
        let mut reason = alloc::string::String::new();
        assert!(!is_inline_candidate(&f, 32, abi, Some(&mut reason)));
        assert_eq!(reason, "40 insts > cap 32");
        assert!(is_inline_candidate(&chain(15), 32, abi, None));
    }

    /// The splice reproduces the emitted body, not the arena: a
    /// superseded tree copied at every call site would cost the caller's
    /// arena, and every pass behind this one, for code no emit issues.
    #[test]
    fn splice_drops_the_superseded_tree() {
        let callee = superseded_byte_helper(5, 40, true);
        let arg = Inst::Imm(0);
        let mut call = call_to(5);
        if let Inst::Call { call, .. } = &mut call {
            let CallOperands { args, .. } = &mut **call;
            args.push(0);
        }
        let caller = FunctionSsa {
            ent_pc: 1,
            insts: alloc::vec![arg, call].into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 2],
            f32_values: alloc::vec![false; 2].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            ..Default::default()
        };
        let mut funcs = alloc::vec![callee, caller];
        run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
        let out = &funcs[1];
        assert!(
            !out.insts.iter().any(|i| matches!(i, Inst::Call { .. })),
            "the call must have been spliced"
        );
        assert!(
            out.insts.len() < 8,
            "the splice carried {} insts into the caller; only the wide \
             load and its reversal are emitted",
            out.insts.len()
        );
    }

    /// The multi-block splice counts new value ids in one pass and
    /// re-derives them while emitting, so both must drop the same
    /// values or the caller names ids past its arena.
    #[test]
    fn multi_block_splice_ids_stay_within_the_arena() {
        // Two blocks joining through a phi that reads the wide load; the
        // superseded tree sits in the second block with nothing reading it.
        let mut callee = superseded_byte_helper(5, 20, true);
        let split = 3;
        let n = callee.insts.len() as u32;
        callee.insts.push(Inst::Phi {
            incoming: alloc::vec![(0, 2)],
            kind: LoadKind::I64,
        });
        callee.inst_src.push(crate::c5::ir::InstSrc::default());
        callee.f32_values.push(false);
        callee.blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..split,
                terminator: Terminator::Bz {
                    cond: 2,
                    target: 1,
                    fall_through: 1,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: split..n + 1,
                terminator: Terminator::Return(Some(n)),
            },
        ]
        .into();
        let mut call = call_to(5);
        if let Inst::Call { call, .. } = &mut call {
            let CallOperands { args, .. } = &mut **call;
            args.push(0);
        }
        let caller = FunctionSsa {
            ent_pc: 1,
            insts: alloc::vec![Inst::Imm(0), call].into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 2],
            f32_values: alloc::vec![false; 2].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            extern_call_refs: alloc::vec![(1, 9)],
            ..Default::default()
        };
        let mut funcs = alloc::vec![callee, caller];
        run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
        let out = &funcs[1];
        assert!(
            !out.insts.iter().any(|i| matches!(i, Inst::Call { .. })),
            "the call must have been spliced"
        );
        assert!(
            out.extern_call_refs.is_empty(),
            "the spliced call's symbol reference names no call: {:?}",
            out.extern_call_refs
        );
        let arena = out.insts.len() as ValueId;
        for (i, inst) in out.insts.iter().enumerate() {
            inst.for_each_operand(|v| {
                assert!(v < arena, "v{i} operands value {v} past {arena}");
            });
        }
        for blk in &out.blocks {
            let mut term = blk.terminator;
            term.for_each_operand_mut(|v| {
                assert!(*v < arena, "terminator names value {v} past {arena}");
            });
            assert!(blk.inst_range.end <= arena);
        }
    }

    /// A two-Return callee is a candidate whose returns route into a
    /// postfix join phi: an integer one, a `double` one returning constants,
    /// which join in the FP file, and not a floating one of a type the join
    /// does not take (here none recorded).
    #[test]
    fn multi_return_candidacy_needs_a_joinable_result() {
        let abi = Target::LinuxX64.abi();
        // block 0: Bz(cond) -> b1 / b2; b1: Return(imm); b2: Return(imm).
        let two_return = |ret_is_fp: bool, ret_type_tag: Option<i64>| FunctionSsa {
            n_params: 1,
            ret_is_fp,
            ret_type_tag,
            insts: alloc::vec![Inst::Imm(0), Inst::Imm(1), Inst::Imm(2)].into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 3],
            f32_values: alloc::vec![false; 3].into(),
            blocks: alloc::vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Bz {
                        cond: 0,
                        target: 1,
                        fall_through: 2,
                    },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 1..2,
                    terminator: Terminator::Return(Some(1)),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 2..3,
                    terminator: Terminator::Return(Some(2)),
                },
            ]
            .into(),
            ..Default::default()
        };
        assert!(is_inline_candidate(&two_return(false, None), 32, abi, None));
        let double = Some(crate::c5::token::Ty::Double as i64);
        assert!(is_inline_candidate(
            &two_return(true, double),
            32,
            abi,
            None
        ));
        let mut reason = alloc::string::String::new();
        assert!(!is_inline_candidate(
            &two_return(true, None),
            32,
            abi,
            Some(&mut reason)
        ));
        assert_eq!(reason, "2 FP Return blocks (need 1)");
    }

    /// A variadic always_inline callee cannot be inlined; the candidate
    /// filter reports the reason through the optional sink.
    #[test]
    fn variadic_reject_reason_is_reported() {
        let f = FunctionSsa {
            is_variadic: true,
            is_always_inline: true,
            insts: vec![Inst::Intrinsic {
                kind: crate::c5::op::Intrinsic::VaStart as i64,
                args: alloc::boxed::Box::new([]),
            }]
            .into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(None),
            }]
            .into(),
            ..Default::default()
        };
        let mut reason = alloc::string::String::new();
        let ok = is_inline_candidate(&f, 32, Target::LinuxX64.abi(), Some(&mut reason));
        assert!(!ok);
        assert_eq!(reason, "variadic body reads its argument tail");
    }

    /// A volatile access the splice would drop keeps the callee out of
    /// line (C99 5.1.2.3p2 / 6.7.3p6): a dead volatile read of a cell
    /// past the declared parameters (no argument to materialize the cell
    /// from) and a volatile local store both reject; the same shapes
    /// without `volatile` stay candidates. A callee without inline asm
    /// keeps the strict flat-path gates, so the negative-slot store
    /// still rejects when volatile. A volatile read of a declared
    /// parameter's cell is materialized instead and stays a candidate.
    /// An atomic access through a pointer -- a load, a store, a
    /// read-modify-write, a compare-and-exchange -- names no frame state, so
    /// a body holding one, the accessor shape of `atomic_load_explicit`, is a
    /// candidate as a plain load or store through the pointer is.
    #[test]
    fn an_atomic_accessor_is_a_candidate() {
        use crate::c5::ir::{AtomicRmwOp, MemOrder};
        let abi = Target::LinuxX64.abi();
        let order = MemOrder::Relaxed;
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let bodies = [
            alloc::vec![
                param.clone(),
                Inst::AtomicLoad {
                    addr: 0,
                    width: 8,
                    order
                }
            ],
            alloc::vec![
                param.clone(),
                Inst::Imm(1),
                Inst::AtomicRmw {
                    op: AtomicRmwOp::Add,
                    addr: 0,
                    value: 1,
                    width: 8,
                    order,
                },
            ],
            alloc::vec![
                param.clone(),
                Inst::Imm(1),
                Inst::AtomicCas {
                    addr: 0,
                    expected: 1,
                    desired: 1,
                    width: 8,
                    order,
                },
            ],
        ];
        for insts in bodies {
            let ret = insts.len() as ValueId - 1;
            let f = FunctionSsa {
                n_params: 1,
                inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
                f32_values: alloc::vec![false; insts.len()].into(),
                blocks: alloc::vec![Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..insts.len() as u32,
                    terminator: Terminator::Return(Some(ret)),
                }]
                .into(),
                insts: insts.into(),
                ..Default::default()
            };
            assert!(is_inline_candidate(&f, 32, abi, None), "{:?}", f.insts);
        }
    }

    #[test]
    fn volatile_access_rejects_inlining() {
        let abi = Target::LinuxX64.abi();
        let single = |insts: Vec<Inst>, ret: ValueId| FunctionSsa {
            n_params: 1,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..insts.len() as u32,
                terminator: Terminator::Return(Some(ret)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        };
        let in_range = single(
            alloc::vec![
                Inst::LoadLocal {
                    disp: 0,
                    off: 2,
                    kind: LoadKind::I32,
                    volatile: true,
                },
                Inst::Imm(1),
            ],
            1,
        );
        assert_eq!(
            materialized_param_cells(&in_range, &value_use_mask(&in_range)),
            BTreeSet::from([2])
        );
        assert!(is_inline_candidate(&in_range, 32, abi, None));
        for volatile in [false, true] {
            let read = single(
                alloc::vec![
                    Inst::LoadLocal {
                        disp: 0,
                        off: 3,
                        kind: LoadKind::I32,
                        volatile,
                    },
                    Inst::Imm(1),
                ],
                1,
            );
            let write = single(
                alloc::vec![
                    Inst::Imm(3),
                    Inst::StoreLocal {
                        disp: 0,
                        off: -1,
                        value: 0,
                        kind: StoreKind::I32,
                        volatile,
                        nsw: false,
                    },
                    Inst::Imm(4),
                ],
                2,
            );
            for f in [&read, &write] {
                assert_eq!(
                    is_inline_candidate(f, 32, abi, None),
                    !volatile,
                    "volatile={volatile} candidacy must be {}",
                    !volatile
                );
            }
        }
    }

    /// A single-block helper whose inline asm writes an output through an
    /// own local (`get_current` / `__rdmsr` shape) is a candidate on the
    /// reloc path -- the output address is a negative-slot `LocalAddr` the
    /// multi-block splice relocates -- and `needs_reloc_splice` routes it
    /// off the flat path. An input-only single-block asm (`__wrmsr` shape)
    /// is likewise admitted. The same output addressing a parameter cell
    /// relocates when the walker's prologue spill precedes it (the spill
    /// initializes the fresh caller slot); without the spill and without
    /// a declared parameter to materialize from, the candidate is
    /// rejected.
    #[test]
    fn output_asm_to_own_local_inlines() {
        use crate::c5::ir::{AsmBlock, AsmConstraint, AsmOperand, AsmSeg};
        let abi = Target::LinuxX64.abi();
        let reg_output = || AsmBlock {
            template: b"mov %0, 1".to_vec(),
            operands: alloc::vec![AsmOperand {
                constraint: AsmConstraint::Reg,
                is_output: true,
                is_rw: false,
                width: 8,
                seg: AsmSeg::None,
                static_arg: false,
                value: false,
                volatile_object: false,
                early_clobber: false,
                fp_regs: crate::c5::ir::FpRegs::Any,
            }],
            clobber_regs: 0,
            clobber_fp_regs: 0,
            clobber_memory: false,
            basic: false,
            volatile: true,
        };
        // Spill (params only): v0 ParamRef, v1 StoreLocal; then v2
        // LocalAddr(slot); v3 asm writes the output through v2; v4 reads
        // the slot; Return(v4).
        let out_via_local = |slot: i64, spill: bool| {
            let mut insts = alloc::vec::Vec::new();
            if spill {
                insts.push(Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                });
                insts.push(Inst::StoreLocal {
                    disp: 0,
                    off: slot,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                });
            }
            let addr = insts.len() as u32;
            insts.push(Inst::LocalAddr(slot));
            insts.push(Inst::InlineAsm {
                asm: alloc::boxed::Box::new(reg_output()),
                args: alloc::boxed::Box::new([addr]),
            });
            insts.push(Inst::LoadLocal {
                disp: 0,
                off: slot,
                kind: LoadKind::I64,
                volatile: false,
            });
            let n = insts.len() as u32;
            FunctionSsa {
                locals: if slot < 0 { -slot } else { 0 },
                n_params: usize::from(spill),
                inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); n as usize],
                f32_values: alloc::vec![false; n as usize].into(),
                blocks: alloc::vec![Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..n,
                    terminator: Terminator::Return(Some(n - 1)),
                }]
                .into(),
                insts: insts.into(),
                ..Default::default()
            }
        };
        let own = out_via_local(-1, false);
        assert!(is_inline_candidate(&own, 32, abi, None));
        assert!(needs_reloc_splice(&own, &value_use_mask(&own)));
        let param = out_via_local(2, true);
        assert!(is_inline_candidate(&param, 32, abi, None));
        assert!(needs_reloc_splice(&param, &value_use_mask(&param)));
        // Without the spill and without a matching argument (n_params is
        // 0 here), the cell can be neither relocated nor materialized.
        let unspilled = out_via_local(2, false);
        let mut reason = alloc::string::String::new();
        assert!(!is_inline_candidate(&unspilled, 32, abi, Some(&mut reason)));
        assert_eq!(reason, "LocalAddr of non-relocated parameter cell 2");

        // Input-only single-block asm: admitted, routed to the reloc splice.
        let input_only = FunctionSsa {
            n_params: 1,
            insts: alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::InlineAsm {
                    asm: alloc::boxed::Box::new(AsmBlock {
                        template: b"nop".to_vec(),
                        operands: alloc::vec![AsmOperand {
                            constraint: AsmConstraint::Reg,
                            is_output: false,
                            is_rw: false,
                            width: 8,
                            seg: AsmSeg::None,
                            static_arg: false,
                            value: false,
                            volatile_object: false,
                            early_clobber: false,
                            fp_regs: crate::c5::ir::FpRegs::Any,
                        }],
                        clobber_regs: 0,
                        clobber_fp_regs: 0,
                        clobber_memory: true,
                        basic: false,
                        volatile: true,
                    }),
                    args: alloc::boxed::Box::new([0]),
                },
                Inst::Imm(0),
            ]
            .into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 3],
            f32_values: alloc::vec![false; 3].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..3,
                terminator: Terminator::Return(Some(2)),
            }]
            .into(),
            ..Default::default()
        };
        assert!(is_inline_candidate(&input_only, 32, abi, None));
        assert!(needs_reloc_splice(
            &input_only,
            &value_use_mask(&input_only)
        ));
    }

    /// Both segment-access variants are inline candidates, and the operand
    /// walk routes them: an unrouted address operand would keep the callee's
    /// `ValueId` and land the access at an unrelated offset from the segment
    /// base. A segment base is per-CPU state rather than frame state, so the
    /// splice has nothing frame-bound to relocate.
    #[test]
    fn segment_access_operands_are_routed() {
        use crate::c5::ir::AsmSeg;
        let abi = Target::LinuxX64.abi();
        // v0/v1 params, v2 = v0 + v1, v3 = load through %gs:v2.
        let read = FunctionSsa {
            n_params: 2,
            insts: alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs: 1,
                },
                Inst::SegLoad {
                    addr: 2,
                    kind: LoadKind::I64,
                    volatile: false,
                    seg: AsmSeg::Gs,
                    pc_rel: false,
                },
            ]
            .into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 4],
            f32_values: alloc::vec![false; 4].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..4,
                terminator: Terminator::Return(Some(3)),
            }]
            .into(),
            ..Default::default()
        };
        let mut reason = alloc::string::String::new();
        assert!(
            is_inline_candidate(&read, 32, abi, Some(&mut reason)),
            "{reason}"
        );
        // The same with a store: v3 = v0 + v1, %fs:v3 = v2.
        let write = FunctionSsa {
            n_params: 3,
            insts: alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64,
                },
                Inst::ParamRef {
                    idx: 2,
                    kind: LoadKind::I64,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs: 1,
                },
                Inst::SegStore {
                    addr: 3,
                    value: 2,
                    kind: StoreKind::I64,
                    volatile: false,
                    seg: AsmSeg::Fs,
                    pc_rel: false,
                },
            ]
            .into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 5],
            f32_values: alloc::vec![false; 5].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..5,
                terminator: Terminator::Return(Some(4)),
            }]
            .into(),
            ..Default::default()
        };
        reason.clear();
        assert!(
            is_inline_candidate(&write, 32, abi, Some(&mut reason)),
            "{reason}"
        );
        // Operand routing, the half an allow-list entry cannot supply.
        let remap = alloc::vec![7, 8, 9, 10, 11];
        let mut load = read.insts[3].clone();
        remap_inst_operands(&mut load, &remap);
        assert!(matches!(load, Inst::SegLoad { addr: 9, .. }));
        let mut store = write.insts[4].clone();
        remap_inst_operands(&mut store, &remap);
        assert!(matches!(
            store,
            Inst::SegStore {
                addr: 10,
                value: 9,
                ..
            }
        ));
    }

    /// A naked function is never inlined: its body is raw asm carrying its
    /// own calling convention, so splicing it into a caller would transfer
    /// control through the inlined return and corrupt the frame -- the
    /// coroutine context-switch hang.
    #[test]
    fn naked_function_is_never_inlined() {
        use crate::c5::ir::AsmBlock;
        let asm = AsmBlock {
            template: b"ret".to_vec(),
            operands: alloc::vec![],
            clobber_regs: 0,
            clobber_fp_regs: 0,
            clobber_memory: false,
            basic: false,
            volatile: true,
        };
        let f = FunctionSsa {
            is_naked: true,
            insts: alloc::vec![
                Inst::InlineAsm {
                    asm: alloc::boxed::Box::new(asm),
                    args: alloc::boxed::Box::new([]),
                },
                Inst::Imm(0),
            ]
            .into(),
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 2],
            f32_values: alloc::vec![false; 2].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            ..Default::default()
        };
        let mut reason = alloc::string::String::new();
        assert!(!is_inline_candidate(
            &f,
            32,
            Target::LinuxX64.abi(),
            Some(&mut reason)
        ));
        assert_eq!(reason, "naked function");
    }

    /// A callee that never returns stays out of line: one declared
    /// `_Noreturn`, whatever its body's shape, and one whose body has no
    /// `Return` block. A mandatory request overrides both.
    #[test]
    fn a_callee_that_never_returns_is_not_inlined_unless_mandatory() {
        let abi = Target::LinuxX64.abi();
        let leaf =
            |terminator: Terminator, is_noreturn: bool, is_always_inline: bool| FunctionSsa {
                is_noreturn,
                is_always_inline,
                ret_type_tag: Some(crate::c5::compiler::types::void_ty()),
                insts: alloc::vec![Inst::Imm(0)].into(),
                inst_src: alloc::vec![crate::c5::ir::InstSrc::default()],
                f32_values: alloc::vec![false].into(),
                blocks: alloc::vec![Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator,
                }]
                .into(),
                ..Default::default()
            };
        let mut reason = alloc::string::String::new();
        let candidate = |f: &FunctionSsa, reason: &mut alloc::string::String| {
            is_inline_candidate(f, 32, abi, Some(reason))
        };
        let returns = Terminator::Return(None);
        assert!(
            candidate(&leaf(returns, false, false), &mut reason),
            "{reason}"
        );
        assert!(!candidate(&leaf(returns, true, false), &mut reason));
        assert_eq!(reason, "never returns");
        assert!(
            candidate(&leaf(returns, true, true), &mut reason),
            "{reason}"
        );
        let sealed = Terminator::Unreachable;
        assert!(!candidate(&leaf(sealed, false, false), &mut reason));
        assert_eq!(reason, "never returns");
        assert!(
            candidate(&leaf(sealed, false, true), &mut reason),
            "{reason}"
        );
    }

    /// `unhonoured_inline` flags a called-but-uninlinable always_inline
    /// callee with its reason and omits an uncalled one.
    #[test]
    fn unhonoured_flags_only_called_callees() {
        let abi = Target::LinuxX64.abi();
        let caller = FunctionSsa {
            ent_pc: 1,
            name: "use".into(),
            insts: vec![Inst::Call {
                target_pc: 5,
                call: CallOperands {
                    args: Vec::new(),
                    fixed_args: 0,
                    callee_variadic: false,
                    fp_return: false,
                    fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                    low_word_args: 0,
                    arg_widths: crate::c5::ir::ArgWidths::default(),
                    callee_conv: crate::c5::codegen::CallConv::Target,
                    arg_aggs: Vec::new(),
                    ret_agg: None,
                    ret_slot_local: 0,
                    parts: Vec::new(),
                }
                .into(),
            }]
            .into(),
            ..Default::default()
        };
        let va_body = || {
            (
                vec![Inst::Intrinsic {
                    kind: crate::c5::op::Intrinsic::VaStart as i64,
                    args: alloc::boxed::Box::new([]),
                }],
                vec![Block {
                    start_pc: 5,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Return(None),
                }],
            )
        };
        let (insts, blocks) = va_body();
        let callee = FunctionSsa {
            ent_pc: 5,
            name: "va".into(),
            is_variadic: true,
            is_always_inline: true,
            insts: insts.into(),
            blocks: blocks.into(),
            ..Default::default()
        };
        let (insts, blocks) = va_body();
        let uncalled = FunctionSsa {
            ent_pc: 9,
            name: "va_unused".into(),
            is_variadic: true,
            is_always_inline: true,
            insts: insts.into(),
            blocks: blocks.into(),
            ..Default::default()
        };
        let funcs = [caller, callee, uncalled];
        let hits = unhonoured_inline(&funcs, 32, abi, Request::Mandatory);
        assert_eq!(hits.len(), 1);
        let (idx, reason) = &hits[0];
        assert_eq!(funcs[*idx].name, "va");
        assert_eq!(reason, "variadic body reads its argument tail");
    }

    /// A variadic callee that runs none of the `va_start` family reads
    /// only its named parameters, so it is a candidate and the mandatory
    /// report has nothing to say about it.
    #[test]
    fn a_variadic_body_without_va_start_is_a_candidate() {
        let abi = Target::LinuxX64.abi();
        let empty = FunctionSsa {
            ent_pc: 5,
            name: "validate".into(),
            is_variadic: true,
            is_always_inline: true,
            n_params: 1,
            blocks: vec![Block {
                start_pc: 5,
                term_src: Default::default(),
                inst_range: 0..0,
                terminator: Terminator::Return(None),
            }]
            .into(),
            ..Default::default()
        };
        let mut reason = alloc::string::String::new();
        assert!(
            is_inline_candidate(&empty, 32, abi, Some(&mut reason)),
            "{reason}"
        );
    }

    /// The decline names the intrinsic rather than its opcode, and an
    /// unrecognized opcode reads as that rather than as frame-bound.
    #[test]
    fn unhonoured_names_the_intrinsic() {
        let abi = Target::LinuxX64.abi();
        let call = |target_pc| Inst::Call {
            target_pc,
            call: CallOperands {
                args: Vec::new(),
                fixed_args: 0,
                callee_variadic: false,
                fp_return: false,
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                callee_conv: crate::c5::codegen::CallConv::Target,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
            }
            .into(),
        };
        let reason_for_opt = |kind: i64| {
            let caller = FunctionSsa {
                ent_pc: 1,
                name: "use".into(),
                insts: vec![call(5)].into(),
                ..Default::default()
            };
            let callee = FunctionSsa {
                ent_pc: 5,
                name: "sp".into(),
                is_always_inline: true,
                insts: vec![Inst::Intrinsic {
                    kind,
                    args: alloc::boxed::Box::new([]),
                }]
                .into(),
                blocks: vec![crate::c5::ir::Block {
                    start_pc: 5,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: crate::c5::ir::Terminator::Return(Some(0)),
                }]
                .into(),
                ..Default::default()
            };
            let funcs = [caller, callee];
            let (_, reason) = unhonoured_inline(&funcs, 32, abi, Request::Mandatory)
                .into_iter()
                .next()
                .expect("a called always_inline callee is always reported");
            // A shape the filter admits leaves the caller-side text; the
            // rejections this checks are the filter's own.
            (reason != "the call in `use` was not spliced").then_some(reason)
        };
        let reason_for = |kind: i64| reason_for_opt(kind).expect("declined");
        assert_eq!(
            reason_for(crate::c5::op::Intrinsic::Alloca as i64),
            "frame-bound intrinsic Alloca"
        );
        // A stack-pointer read is the caller's after the splice, which is
        // its inlined meaning, so it keeps nothing out of line.
        assert!(reason_for_opt(crate::c5::op::Intrinsic::StackPointer as i64).is_none());
        assert_eq!(
            reason_for(1_000_000),
            "unrecognized intrinsic opcode 1000000"
        );
    }
    /// A parameter past the ABI's argument registers has no prologue
    /// spill, so its cell read is resolved to the call-site argument
    /// rather than relocated. The read's own width conversion carries
    /// over: signed narrow sign-extends, unsigned narrow masks. A write
    /// to the cell, or its address being taken, materializes the cell
    /// instead; a cell past the declared parameters or with an FP-kind
    /// access keeps the rejection.
    #[test]
    fn stack_passed_parameter_cell_is_read_from_the_argument() {
        let abi = Target::LinuxX64.abi();
        // Two declared parameters; the second reads its cell (slot 3).
        let cell_read = |kind: LoadKind, extra: Option<Inst>| {
            let mut insts = alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: 2,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: 3,
                    kind,
                    volatile: false,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs: 2,
                },
            ];
            if let Some(e) = extra {
                insts.push(e);
            }
            let n = insts.len() as u32;
            FunctionSsa {
                n_params: 2,
                inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); n as usize],
                f32_values: alloc::vec![false; n as usize].into(),
                blocks: alloc::vec![Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..n,
                    terminator: Terminator::Return(Some(3)),
                }]
                .into(),
                insts: insts.into(),
                ..Default::default()
            }
        };
        for kind in [
            LoadKind::I64,
            LoadKind::I32,
            LoadKind::I16,
            LoadKind::I8,
            LoadKind::U32,
            LoadKind::U16,
            LoadKind::U8,
        ] {
            let f = cell_read(kind, None);
            let mut reason = alloc::string::String::new();
            assert!(
                is_inline_candidate(&f, 32, abi, Some(&mut reason)),
                "{kind:?}: {reason}"
            );
            assert_eq!(
                forwarded_param_cells(&f, &value_use_mask(&f)),
                BTreeSet::from([3])
            );
        }
        // The conversion the splice emits for each kind.
        let emit = |kind: LoadKind| {
            let (mut i, mut s, mut f) = (
                alloc::vec::Vec::new(),
                alloc::vec::Vec::new(),
                alloc::vec::Vec::new(),
            );
            let v = splice_param_ref(
                kind,
                5,
                crate::c5::ir::InstSrc::default(),
                &mut i,
                &mut s,
                &mut f,
            );
            assert_eq!(i.len(), param_read_insts(kind) as usize);
            (v, i)
        };
        let (v, insts) = emit(LoadKind::I64);
        assert_eq!((v, insts.len()), (5, 0));
        let (v, insts) = emit(LoadKind::I32);
        assert_eq!(v, 0);
        assert!(matches!(
            insts[0],
            Inst::Extend {
                value: 5,
                kind: LoadKind::I32,
                ..
            }
        ));
        let (v, insts) = emit(LoadKind::U16);
        assert_eq!(v, 0);
        assert!(matches!(
            insts[0],
            Inst::BinopI {
                op: BinOp::And,
                lhs: 5,
                rhs_imm: 0xffff
            }
        ));
        // A cell the body writes, or whose address it takes, cannot
        // forward; it is materialized -- relocated into a fresh caller
        // slot the splice initializes from the argument -- and the callee
        // routes to the relocating splice.
        let written = cell_read(
            LoadKind::I64,
            Some(Inst::StoreLocal {
                disp: 0,
                off: 3,
                value: 3,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            }),
        );
        let used = value_use_mask(&written);
        assert!(forwarded_param_cells(&written, &used).is_empty());
        assert_eq!(
            materialized_param_cells(&written, &used),
            BTreeSet::from([3])
        );
        assert!(needs_reloc_splice(&written, &used));
        let mut reason = alloc::string::String::new();
        assert!(
            is_inline_candidate(&written, 32, abi, Some(&mut reason)),
            "{reason}"
        );
        let addressed = cell_read(LoadKind::I64, Some(Inst::LocalAddr(3)));
        let used = value_use_mask(&addressed);
        assert!(forwarded_param_cells(&addressed, &used).is_empty());
        assert_eq!(
            materialized_param_cells(&addressed, &used),
            BTreeSet::from([3])
        );
        assert!(is_inline_candidate(&addressed, 32, abi, None));
        // A cell index past the declared parameters has no argument.
        let mut past = cell_read(LoadKind::I64, None);
        past.n_params = 1;
        assert!(forwarded_param_cells(&past, &value_use_mask(&past)).is_empty());
        assert!(!is_inline_candidate(&past, 32, abi, None));
        // An FP-kind access reads the walker's entry conversion, not the
        // raw cell: neither forwarded nor materialized.
        let fp = cell_read(
            LoadKind::F64,
            Some(Inst::StoreLocal {
                disp: 0,
                off: 3,
                value: 3,
                kind: StoreKind::F64,
                volatile: false,
                nsw: false,
            }),
        );
        let used = value_use_mask(&fp);
        assert!(forwarded_param_cells(&fp, &used).is_empty());
        assert!(materialized_param_cells(&fp, &used).is_empty());
        assert!(!is_inline_candidate(&fp, 32, abi, None));
    }

    /// A stack-passed parameter's cell the body assigns is materialized:
    /// the splice relocates it into a fresh caller slot, synthesizes the
    /// initializing store from the call-site argument in the prefix, and
    /// the call-free callee's sites share one pooled region.
    #[test]
    fn assigned_stack_passed_parameter_cell_is_materialized() {
        let abi = Target::LinuxX64.abi();
        // v0 read cell 2, v1 = v0 + 1, v2 write it back, v3 re-read;
        // Return(v3).
        let insts = alloc::vec![
            Inst::LoadLocal {
                disp: 0,
                off: 2,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 0,
                rhs_imm: 1,
            },
            Inst::StoreLocal {
                disp: 0,
                off: 2,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: 2,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let callee = FunctionSsa {
            ent_pc: 100,
            n_params: 1,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 4],
            f32_values: alloc::vec![false; 4].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..4,
                terminator: Terminator::Return(Some(3)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        };
        let used = value_use_mask(&callee);
        assert_eq!(
            materialized_param_cells(&callee, &used),
            BTreeSet::from([2])
        );
        assert!(needs_reloc_splice(&callee, &used));
        assert!(is_inline_candidate(&callee, 32, abi, None));
        let call = |arg: ValueId| Inst::Call {
            target_pc: 100,
            call: CallOperands {
                args: alloc::vec![arg],
                fixed_args: 1,
                callee_variadic: false,
                fp_return: false,
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                callee_conv: crate::c5::codegen::CallConv::Target,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
            }
            .into(),
        };
        let caller_insts = alloc::vec![
            Inst::Imm(41),
            call(0),
            Inst::Imm(7),
            call(2),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 1,
                rhs: 3,
            },
        ];
        let caller = FunctionSsa {
            ent_pc: 1,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 5],
            f32_values: alloc::vec![false; 5].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..5,
                terminator: Terminator::Return(Some(4)),
            }]
            .into(),
            insts: caller_insts.into(),
            ..Default::default()
        };
        let mut funcs = alloc::vec![caller, callee];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        let caller = &funcs[0];
        assert!(
            caller.insts.iter().all(|i| !matches!(i, Inst::Call { .. })),
            "both sites must inline"
        );
        assert_eq!(caller.locals, 1, "two sites share one 1-slot region");
        // Each site carries the synthesized init (an I64 store of the
        // argument Imm into the relocated slot) plus the body's store.
        let stores: Vec<i64> = caller
            .insts
            .iter()
            .filter_map(|i| match i {
                Inst::StoreLocal {
                    off,
                    value,
                    kind: StoreKind::I64,
                    volatile: false, ..
                } => {
                    if matches!(caller.insts.get(*value as usize), Some(Inst::Imm(k)) if *k == 41 || *k == 7)
                    {
                        Some(*off)
                    } else {
                        None
                    }
                }
                _ => None,
            })
            .collect();
        assert_eq!(stores, alloc::vec![-1, -1], "one init store per site");
        assert!(
            caller
                .insts
                .iter()
                .all(|i| !matches!(i, Inst::LoadLocal { off, .. } if *off >= 0)),
            "every cell read must address the relocated slot"
        );
    }

    /// One-instruction leaf returning a constant: the smallest shape the
    /// candidate filter admits.
    fn leaf_callee(ent_pc: usize) -> FunctionSsa {
        let insts = alloc::vec![Inst::Imm(ent_pc as i64)];
        FunctionSsa {
            ent_pc,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 1],
            f32_values: alloc::vec![false; 1].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(Some(0)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// Driver calling every entry pc in `targets` once.
    fn driver(ent_pc: usize, targets: &[usize]) -> FunctionSsa {
        let insts: Vec<Inst> = targets.iter().map(|&t| call_to(t)).collect();
        let n = insts.len() as u32;
        FunctionSsa {
            ent_pc,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(None),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// The pass copied the candidate map once per caller, so a module of
    /// N helpers materialized N^2 candidate entries. The count is taken
    /// from `CANDIDATE_ENTRIES`, which every candidate set the pass
    /// builds feeds, so the bound holds whatever the machine is doing.
    /// Quadrupling the helper count must not quadruple the entries --
    /// 16x is what a per-caller copy would spend.
    #[test]
    fn candidate_bookkeeping_is_not_quadratic_in_the_module() {
        let entries = |n: usize| -> usize {
            let mut funcs: Vec<FunctionSsa> = (0..n).map(|i| leaf_callee(i + 1)).collect();
            funcs.push(driver(0, &(1..=n).collect::<Vec<_>>()));
            CANDIDATE_ENTRIES.with(|c| c.set(0));
            run(&mut funcs, 64, Target::LinuxX64.abi(), &BTreeMap::new());
            assert!(
                !funcs
                    .last()
                    .unwrap()
                    .insts
                    .iter()
                    .any(|i| matches!(i, Inst::Call { .. })),
                "the driver's calls must all have been spliced",
            );
            CANDIDATE_ENTRIES.with(|c| c.get())
        };
        let (small, large) = (entries(500), entries(2000));
        assert!(small > 0, "no candidate bookkeeping to compare");
        assert!(
            large < small * 6,
            "4x the module materialized {large} candidate entries against \
             {small}, past the 6x headroom over linear",
        );
    }

    /// A callee whose over-aligned region needs exactly 16 splices; its
    /// entries relocate into the caller's region behind the caller's own,
    /// and repeated sites of the shared per-callee record add nothing.
    #[test]
    fn region_16_callee_merges_into_caller() {
        let abi = Target::LinuxX64.abi();
        let member = |slot, off| crate::c5::ir::RegionMember {
            slot,
            off,
            align: 16,
            size: 16,
        };
        let mut callee = asm_callee(100, 2);
        callee.over_aligned = alloc::vec![member(-1, 0)];
        callee.frame_align = 16;
        callee.realign_region_bytes = 16;
        let mut caller = multi_call_caller(1, 2, 100, 2);
        caller.over_aligned = alloc::vec![member(-2, 0)];
        caller.frame_align = 16;
        caller.realign_region_bytes = 16;
        let mut funcs = alloc::vec![caller, callee];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert!(
            funcs[0]
                .insts
                .iter()
                .all(|i| !matches!(i, Inst::Call { .. })),
            "a 16-aligned-region callee must inline"
        );
        assert_eq!(
            funcs[0].over_aligned,
            alloc::vec![member(-2, 0), member(-3, 16)],
            "callee entry must relocate behind the caller's region"
        );
        assert_eq!(funcs[0].frame_align, 16);
        assert_eq!(
            funcs[0].realign_region_bytes, 32,
            "two sites of one shared record must add the region once"
        );
    }

    /// A callee whose region alignment is above 16 splices; its entry lands
    /// behind the caller's 16-byte region at the next 32-byte offset, and
    /// the caller's region takes the 32-byte alignment its prologue
    /// realigns sp to.
    #[test]
    fn region_above_16_callee_merges_at_its_alignment() {
        let abi = Target::LinuxX64.abi();
        let member = |slot, off, align| crate::c5::ir::RegionMember {
            slot,
            off,
            align,
            size: align,
        };
        let mut callee = asm_callee(100, 2);
        callee.over_aligned = alloc::vec![member(-1, 0, 32)];
        callee.frame_align = 32;
        callee.realign_region_bytes = 32;
        let mut caller = multi_call_caller(1, 2, 100, 1);
        caller.over_aligned = alloc::vec![member(-2, 0, 16)];
        caller.frame_align = 16;
        caller.realign_region_bytes = 16;
        let mut funcs = alloc::vec![caller, callee];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert!(
            funcs[0]
                .insts
                .iter()
                .all(|i| !matches!(i, Inst::Call { .. })),
            "an above-16 region callee must inline"
        );
        assert_eq!(
            funcs[0].over_aligned,
            alloc::vec![member(-2, 0, 16), member(-3, 32, 32)]
        );
        assert_eq!(funcs[0].frame_align, 32);
        assert_eq!(funcs[0].realign_region_bytes, 64);
    }

    /// Caller whose only call is indirect through an `ImmCode(k)`.
    fn indirect_pair_caller(ent_pc: usize, k: usize, callee_variadic: bool) -> FunctionSsa {
        let insts = alloc::vec![
            Inst::ImmCode(k),
            Inst::CallIndirect {
                target: 0,
                callee_variadic,
                call: CallOperands {
                    args: alloc::vec![],
                    fixed_args: 0,
                    callee_variadic: false,
                    fp_return: false,
                    fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                    low_word_args: 0,
                    arg_widths: crate::c5::ir::ArgWidths::default(),
                    callee_conv: crate::c5::codegen::CallConv::Target,
                    arg_aggs: alloc::vec![],
                    ret_agg: None,
                    ret_slot_local: 0,
                    parts: Vec::new()
                }
                .into()
            },
            Inst::Imm(0),
        ];
        FunctionSsa {
            ent_pc,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); 3],
            f32_values: alloc::vec![false; 3].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..3,
                terminator: Terminator::Return(Some(2)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// A result-slot write is recognized through any chain of constant
    /// additions to the slot's address, as the shared decomposition follows.
    #[test]
    fn a_slot_address_is_recognized_through_constant_additions() {
        let add = |lhs, rhs_imm| Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        };
        let func = FunctionSsa {
            insts: alloc::vec![
                Inst::LocalAddr(-3),
                add(0, 8),
                add(1, 4),
                Inst::Imm(16),
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs: 0,
                },
                Inst::LocalAddr(-4),
            ]
            .into(),
            ..Default::default()
        };
        let at = |addr| slot_base_offset(&func, addr, -3);
        assert_eq!([0, 1, 2, 4].map(at), [Some(0), Some(8), Some(12), Some(16)]);
        assert_eq!(at(5), None, "another slot");
        assert_eq!(slot_base_offset(&func, 2, -4), None);
    }

    /// The flat splice builds the caller's tape through `tape::Rebuild`: an
    /// instruction it keeps takes its 32-bit marks to its new id, here two
    /// ids on, past the two instructions the callee adds.
    #[test]
    fn a_kept_instruction_keeps_its_marks_across_a_splice() {
        let one = |insts: Vec<Inst>, ret: ValueId| {
            let n = insts.len();
            FunctionSsa {
                inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); n],
                f32_values: alloc::vec![false; n].into(),
                blocks: alloc::vec![Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..n as u32,
                    terminator: Terminator::Return(Some(ret)),
                }]
                .into(),
                insts: insts.into(),
                ..Default::default()
            }
        };
        let lt = Inst::Binop {
            op: BinOp::Lt,
            lhs: 0,
            rhs: 1,
        };
        let mut caller = one(alloc::vec![call_to(600), Inst::Imm(5), lt], 2);
        caller.ent_pc = 1;
        caller.cmp32 = alloc::vec![false, false, true].into();
        caller.div32 = alloc::vec![false, true].into();
        let add = Inst::BinopI {
            op: BinOp::Add,
            lhs: 0,
            rhs_imm: 4,
        };
        let mut callee = one(alloc::vec![Inst::Imm(3), add], 1);
        callee.ent_pc = 600;
        let mut funcs = alloc::vec![caller, callee];
        run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
        let f = &funcs[0];
        assert_eq!(calls_to(f, 600), 0, "the callee is spliced");
        let at = |want: fn(&Inst) -> bool| f.insts.iter().position(want).expect("kept") as ValueId;
        let marked = |marks: &[bool]| -> Vec<ValueId> {
            (0..marks.len() as ValueId)
                .filter(|&v| marks[v as usize])
                .collect()
        };
        let is_lt = |i: &Inst| matches!(i, Inst::Binop { op: BinOp::Lt, .. });
        assert_eq!(marked(&f.cmp32), [at(is_lt)]);
        assert_eq!(marked(&f.div32), [at(|i| matches!(i, Inst::Imm(5)))]);
    }

    /// A one-block callee of `n` instructions: a `volatile` load and the
    /// sums chained on it, the last returned, which no splice folds.
    fn chain(ent_pc: usize, n: usize) -> FunctionSsa {
        let mut insts = alloc::vec![
            Inst::ImmData(0),
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: crate::c5::ir::LoadKind::I64,
                volatile: true,
                align: 0,
                pc_rel: false,
            },
        ];
        for v in 2..n as u32 {
            insts.push(Inst::Binop {
                op: crate::c5::ir::BinOp::Add,
                lhs: v - 1,
                rhs: 1,
            });
        }
        FunctionSsa {
            ent_pc,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(Some(n as u32 - 1)),
            }]
            .into(),
            insts: insts.into(),
            is_inline: true,
            ..Default::default()
        }
    }

    /// Without the exemption an `inline` callee's splices stop where the
    /// caller's budget runs out, site by site; with it, every site splices.
    #[test]
    fn a_run_without_the_inline_exemption_stops_at_the_budget() {
        let abi = Target::LinuxX64.abi();
        for exempt in [true, false] {
            let mut funcs = alloc::vec![summing_caller(1, 600, 200), chain(600, 40)];
            let before = emitted_inst_count(&funcs[0]);
            super::run(
                &mut funcs,
                Limits {
                    cap: 64,
                    stack: StackGrowth::DEFAULT,
                    repacked: false,
                    marked_past_budget: exempt,
                },
                abi,
                &BTreeMap::new(),
                &BTreeMap::new(),
                &BTreeSet::new(),
                &mut BTreeMap::new(),
                &mut Sink::default(),
            );
            let left = calls_to(&funcs[0], 600);
            if exempt {
                assert_eq!(left, 0);
            } else {
                assert!(left > 0, "some sites stay calls");
                let grown = emitted_inst_count(&funcs[0]) - before;
                assert!(grown <= CALLER_INST_BUDGET, "grew {grown}");
            }
        }
    }

    fn leaf(ent_pc: usize) -> FunctionSsa {
        FunctionSsa {
            ent_pc,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default()],
            f32_values: alloc::vec![false].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(Some(0)),
            }]
            .into(),
            insts: alloc::vec![Inst::Imm(7)].into(),
            ..Default::default()
        }
    }

    fn devirt(
        funcs: &mut [FunctionSsa],
        sp: &[usize],
        regions: &BTreeMap<usize, CallerRegions>,
        syms: &BTreeMap<u32, usize>,
    ) -> bool {
        devirt_with(funcs, sp, regions, syms, &BTreeMap::new())
    }

    /// The pass entry points with no imported targets, the shape the
    /// tests below build; the imported path has its own tests.
    fn run(funcs: &mut [FunctionSsa], cap: u32, abi: Abi, code_syms: &BTreeMap<u32, usize>) {
        run_repacked(funcs, cap, abi, code_syms, false);
    }

    fn run_repacked(
        funcs: &mut [FunctionSsa],
        cap: u32,
        abi: Abi,
        code_syms: &BTreeMap<u32, usize>,
        repacked: bool,
    ) {
        super::run(
            funcs,
            Limits {
                cap,
                stack: StackGrowth::DEFAULT,
                repacked,
                marked_past_budget: true,
            },
            abi,
            code_syms,
            &BTreeMap::new(),
            &BTreeSet::new(),
            &mut BTreeMap::new(),
            &mut Sink::default(),
        );
    }

    fn devirtualize(funcs: &mut [FunctionSsa], code_syms: &BTreeMap<u32, usize>) {
        super::devirtualize(funcs, code_syms, &BTreeMap::new());
    }

    fn import(sym: Option<u32>, is_variadic: bool) -> ExternFnTarget {
        ExternFnTarget {
            sym,
            is_variadic,
            conv: crate::c5::codegen::CallConv::Target,
        }
    }

    /// A call through the address of a function this unit imports
    /// becomes the direct call on the import's placeholder ent_pc, so
    /// the address is never materialized. A prototype that disagrees
    /// with the import's, a reference naming another symbol, and an
    /// address that names no import each hold it back.
    #[test]
    fn indirect_call_of_an_imported_address_becomes_direct() {
        let imports: BTreeMap<usize, ExternFnTarget> =
            [(200usize, import(Some(7), false))].into_iter().collect();
        let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false)];
        assert!(devirt_with(
            &mut funcs,
            &[],
            &BTreeMap::new(),
            &BTreeMap::new(),
            &imports
        ));
        assert!(matches!(
            funcs[0].insts[1],
            Inst::Call { target_pc: 200, .. }
        ));

        // The pointer says variadic, the import is not.
        let mut funcs = alloc::vec![indirect_pair_caller(1, 200, true)];
        assert!(!devirt_with(
            &mut funcs,
            &[],
            &BTreeMap::new(),
            &BTreeMap::new(),
            &imports
        ));

        // The reference names symbol 9, the import is symbol 7.
        let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false)];
        funcs[0].extern_imm_code_refs = alloc::vec![(0, 9)];
        assert!(!devirt_with(
            &mut funcs,
            &[],
            &BTreeMap::new(),
            &BTreeMap::new(),
            &imports
        ));

        // No import at that ent_pc.
        let mut funcs = alloc::vec![indirect_pair_caller(1, 300, false)];
        assert!(!devirt_with(
            &mut funcs,
            &[],
            &BTreeMap::new(),
            &BTreeMap::new(),
            &imports
        ));
    }

    fn devirt_with(
        funcs: &mut [FunctionSsa],
        sp: &[usize],
        regions: &BTreeMap<usize, CallerRegions>,
        syms: &BTreeMap<u32, usize>,
        extern_fns: &BTreeMap<usize, ExternFnTarget>,
    ) -> bool {
        let sp: BTreeSet<usize> = sp.iter().copied().collect();
        let region_vec: Vec<Option<CallerRegions>> = funcs
            .iter()
            .map(|f| regions.get(&f.ent_pc).cloned())
            .collect();
        !devirtualize_indirect_calls(funcs, &sp, &region_vec, syms, extern_fns, None, None, None)
            .is_empty()
    }

    /// The pair rewrites into the direct call; the guards each hold it
    /// back: a variadic-ness mismatch, a stack-pointer-asm target, and a
    /// cycle-closing edge.
    #[test]
    fn indirect_call_of_imm_code_becomes_direct() {
        let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), leaf(200)];
        assert!(devirt(&mut funcs, &[], &BTreeMap::new(), &BTreeMap::new()));
        assert!(matches!(
            funcs[0].insts[1],
            Inst::Call { target_pc: 200, .. }
        ));

        let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), {
            let mut f = leaf(200);
            f.is_variadic = true;
            f
        }];
        assert!(!devirt(&mut funcs, &[], &BTreeMap::new(), &BTreeMap::new()));

        let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), leaf(200)];
        assert!(!devirt(
            &mut funcs,
            &[200],
            &BTreeMap::new(),
            &BTreeMap::new()
        ));

        // 200 calls 1 directly: the edge 1 -> 200 would close a cycle.
        let mut funcs = alloc::vec![
            indirect_pair_caller(1, 200, false),
            calling_callee(200, 0, 1),
        ];
        assert!(!devirt(&mut funcs, &[], &BTreeMap::new(), &BTreeMap::new()));
    }

    /// An `extern_imm_code_refs` entry admits the rewrite only when the
    /// symbol resolves to the payload ent_pc: a defined function at
    /// ent_pc 0 and an unresolved reference carry the same entry shape.
    #[test]
    fn devirt_consults_the_symbol_for_a_ref_carrying_target() {
        let mut pair = indirect_pair_caller(1, 0, false);
        pair.extern_imm_code_refs = alloc::vec![(0, 7)];
        let mut funcs = alloc::vec![pair.clone(), leaf(0)];
        assert!(!devirt(&mut funcs, &[], &BTreeMap::new(), &BTreeMap::new()));

        let syms: BTreeMap<u32, usize> = [(7u32, 0usize)].into_iter().collect();
        let mut funcs = alloc::vec![pair, leaf(0)];
        assert!(devirt(&mut funcs, &[], &BTreeMap::new(), &syms));
        assert!(matches!(funcs[0].insts[1], Inst::Call { target_pc: 0, .. }));
    }

    /// A target reaching a callee with a shared region record in this
    /// caller stays indirect: inlining it could re-splice that callee
    /// inside its own recorded copy.
    #[test]
    fn devirt_skips_target_reaching_a_recorded_region() {
        let mut funcs = alloc::vec![
            indirect_pair_caller(1, 200, false),
            calling_callee(200, 0, 300),
            leaf(300),
        ];
        let mut regions: BTreeMap<usize, CallerRegions> = BTreeMap::new();
        regions
            .entry(1)
            .or_default()
            .per_callee
            .insert(300, Some((0, 4)));
        assert!(!devirt(&mut funcs, &[], &regions, &BTreeMap::new()));
        // The same record in another caller does not constrain this one.
        let mut other: BTreeMap<usize, CallerRegions> = BTreeMap::new();
        other
            .entry(9)
            .or_default()
            .per_callee
            .insert(300, Some((0, 4)));
        assert!(devirt(&mut funcs, &[], &other, &BTreeMap::new()));
    }

    /// `run` pairs, devirtualizes and then inlines the target: no call
    /// of either form is left.
    #[test]
    fn run_inlines_the_devirtualized_call() {
        let abi = Target::LinuxX64.abi();
        let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), leaf(200)];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert!(
            funcs[0]
                .insts
                .iter()
                .all(|i| !matches!(i, Inst::Call { .. } | Inst::CallIndirect { .. })),
            "the devirtualized call must inline"
        );
    }

    /// The standalone sweep derives the stack-pointer set itself: a
    /// target holding stack-pointer asm stays indirect, a plain one
    /// rewrites.
    #[test]
    fn standalone_devirtualize_guards_sp_targets() {
        let mut funcs = alloc::vec![
            indirect_pair_caller(1, 200, false),
            asm_callee_with_template(200, 0, b"mov sp, x0"),
        ];
        devirtualize(&mut funcs, &BTreeMap::new());
        assert!(matches!(funcs[0].insts[1], Inst::CallIndirect { .. }));

        let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), leaf(200)];
        devirtualize(&mut funcs, &BTreeMap::new());
        assert!(matches!(funcs[0].insts[1], Inst::Call { .. }));
    }

    /// The splice-time predicate behind the pool downgrade: an in-body
    /// `ImmCode` target or an `ImmCode` argument feeding a `ParamRef`
    /// target counts; anything else does not.
    #[test]
    fn splice_devirt_predicate_matches_the_sweep() {
        let body = indirect_pair_caller(5, 200, false);
        assert!(splice_may_gain_direct_call(&body, &[], &[]));

        let mut param_target = indirect_pair_caller(5, 200, false);
        param_target.insts[0] = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let caller_imm = [Inst::ImmCode(200)];
        let caller_plain = [Inst::Imm(3)];
        assert!(splice_may_gain_direct_call(
            &param_target,
            &[0],
            &caller_imm
        ));
        assert!(!splice_may_gain_direct_call(
            &param_target,
            &[0],
            &caller_plain
        ));
    }

    /// `agg_parts` rewrites a by-value aggregate argument into the value of
    /// its register-passed pieces. A splice fills the parameter's cell from
    /// the argument's address, so it declines such a site rather than
    /// copying from the value; an address-form argument binds as it is.
    #[test]
    fn a_splice_declines_an_aggregate_argument_in_pieces() {
        let callee = FunctionSsa {
            param_aggs: alloc::vec![Some(0)],
            param_local_slots: alloc::vec![-2],
            ..Default::default()
        };
        let pieces = alloc::vec![
            Inst::Imm(1),
            Inst::Imm(2),
            Inst::AggParts {
                desc: 0,
                parts: alloc::boxed::Box::new([0, 1]),
                fp_mask: 0,
            },
        ];
        assert_eq!(
            splice_arg_addresses(&pieces, &[2], &[Some(0)], &callee),
            None
        );
        let address = alloc::vec![Inst::LocalAddr(-4)];
        let bound = splice_arg_addresses(&address, &[0], &[Some(0)], &callee);
        assert_eq!(bound, Some(alloc::vec![0]));
    }
}
