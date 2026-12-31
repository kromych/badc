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
//! * neither the site nor a call in the callee's body is a required tail
//!   call;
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

use crate::badc_codegen::ir::CallOperands;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;
use arg_pack::ArgPack;

use crate::badc_codegen::Abi;
use crate::badc_codegen::abi_classify::{AggClass, classify_aggregate};
use crate::badc_codegen::diag::{Code, Level, Sink};
use crate::badc_codegen::ir::{
    AsmConstraint, BinOp, Block, BlockId, BodyKey, FunctionSsa, Inst, LoadKind, NO_VALUE,
    StoreKind, Terminator, ValueId,
};
use crate::badc_codegen::simd;
use crate::badc_codegen::ssa::emit_common::ExternFnTarget;
use crate::badc_codegen::ssa::mem2reg::{SuccGraph, successors_into};
use crate::badc_codegen::ssa::operands::for_each_operand;
use crate::badc_codegen::ssa::tape::Rebuild;

mod arg_pack;
mod eligibility;
mod likely;
mod splice;

use eligibility::{
    candidacy, forwarded_param_cells, in_block_mask, is_inline_candidate, materialized_param_cells,
    relocated_param_cells,
};
pub(crate) use likely::splits;
use likely::{Likely, has_loop, likely};
pub(super) use splice::*;

/// Whether `func` holds an argument pack, which only an inlined copy resolves.
pub(crate) fn holds_arg_pack(func: &FunctionSsa) -> bool {
    arg_pack::reads(func).is_some()
}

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

/// How far past its budget a caller is folded, to be measured as the later
/// passes leave it: they take a part of what the splices added.
const FOLDED_AWAY: usize = CALLER_INST_BUDGET / 2;

/// Instructions that splices have to add to a caller before it is folded again.
const REFOLD_GROWTH: usize = CALLER_INST_BUDGET / 4;

/// Body-size bound for a function only one call site reaches. Its
/// out-of-line copy is dead once that site is spliced, so the unit shrinks
/// by it; the bound limits how far a caller grows by absorbing such
/// callees.
const CALLED_ONCE_CAP: u32 = 512;

/// Body-size bound for a non-escaping internal function reached by 2..=4 call
/// sites that pass distinct compile-time constants to at least one parameter,
/// unlocking per-site specialization that out-of-line IPSCCP cannot perform.
/// It is held against what each site's constants leave of the body.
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
    /// The registers that aggregates are split into after the pass, if they
    /// are ([`settled_form`]).
    pub(crate) split: Option<super::sroa::Budget>,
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
/// storage (`slot_coalesce::shares_storage`), every splice appends slots of
/// its own, and [`FrameUse`] sizes the frame budget: a slot is one object to
/// `mem2reg` and `sroa`, so splices sharing it would each keep the others'
/// objects in memory whenever one escapes, and the repack shares the storage
/// of splices whose lifetimes are disjoint anyway.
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

/// Cells of a frame whose slots are repacked by lifetime. As gcc estimates
/// a frame for `large-stack-frame` and `large-stack-frame-growth`, a body
/// spliced at one call is on the stack with those spliced around the call
/// and not with those at its sibling calls, which take the same storage.
#[derive(Default, Clone, Copy)]
struct FrameUse {
    /// The cells of the deepest chain of bodies.
    chain: i64,
    /// Cells with storage of their own throughout.
    apart: i64,
}

impl FrameUse {
    fn cells(self) -> i64 {
        self.chain + self.apart
    }
}

/// The slots that one splice takes in its caller's frame.
#[derive(Clone, Copy)]
struct SpliceFrame {
    key: Option<RegionKey>,
    /// Slots that the splice relocates.
    needed: i64,
    /// [`CallOperands::cells_around`] of the call.
    around: i64,
    body: FrameUse,
    /// The repack shares no storage in a frame that has the body
    /// (`slot_coalesce::shares_storage`).
    ends_sharing: bool,
    is_mandatory: bool,
}

#[derive(Default, Clone)]
struct CallerRegions {
    /// Shared region for call-free bodies: `(base, size)` slot-magnitude
    /// record occupying offsets `-(base + 1) ..= -(base + size)`.
    pool: Option<(i64, i64)>,
    /// One region per call-bearing off-cycle callee, keyed by ent_pc.
    per_callee: BTreeMap<usize, Option<(i64, i64)>>,
    /// Splices append slots of their own, and `spliced` has the cells that
    /// they hold once the frame is repacked.
    fresh: bool,
    /// Cells the splices hold past that.
    appended: i64,
    /// The spliced bodies in a repacked frame, without the caller's own cells.
    spliced: FrameUse,
    /// A spliced body has ended the sharing: each splice counts in full.
    unshared: bool,
    /// Cells that mandatory splices added. They are the caller's own to the
    /// bounds, as in gcc, which measures a function with these bodies in it.
    requested: i64,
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
    fn growth(&self, splice: &SpliceFrame, locals: i64) -> i64 {
        if self.unshared {
            return splice.needed;
        }
        if self.fresh {
            return match splice.ends_sharing {
                true => splice.needed + self.appended,
                false => self.after(splice).cells() - self.spliced.cells(),
            };
        }
        let needed = splice.needed;
        let rec = match splice.key {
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

    /// The bodies in a repacked frame with that of `splice`.
    fn after(&self, splice: &SpliceFrame) -> FrameUse {
        FrameUse {
            chain: (self.spliced.chain).max(splice.around + splice.body.chain),
            apart: self.spliced.apart + splice.body.apart,
        }
    }

    /// The caller's frame of `locals` cells as the records lay it out.
    fn pooled_locals(&self, locals: i64) -> i64 {
        locals - self.appended
    }

    /// Slot-magnitude base of the splice's `needed` slots in a frame of
    /// `locals`: the record's region, or fresh slots on top of the frame.
    fn place(&mut self, splice: &SpliceFrame, locals: i64) -> i64 {
        if !self.fresh {
            return self.place_pooled(splice.key, splice.needed, locals);
        }
        // A call that is devirtualized leads back to no body with this record.
        if let Some(RegionKey::Callee(pc)) = splice.key {
            self.per_callee.entry(pc).or_default();
        }
        let grows = self.growth(splice, locals);
        if splice.is_mandatory {
            self.requested += grows;
        }
        self.appended += splice.needed - grows;
        self.spliced = self.after(splice);
        self.unshared |= splice.ends_sharing;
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

/// The index in a unit's list of each function, by its entry pc.
struct Indices(Vec<u32>);

impl Indices {
    const NONE: u32 = u32::MAX;

    fn new(funcs: &[FunctionSsa]) -> Self {
        let len = funcs.iter().map(|f| f.ent_pc + 1).max().unwrap_or(0);
        let mut at = vec![Self::NONE; len];
        for (i, f) in funcs.iter().enumerate() {
            at[f.ent_pc] = i as u32;
        }
        Self(at)
    }

    fn get(&self, pc: usize) -> Option<usize> {
        let at = self.0.get(pc).copied();
        at.filter(|&i| i != Self::NONE).map(|i| i as usize)
    }

    /// The functions of the unit that each one calls directly, each once.
    fn callees(&self, funcs: &[FunctionSsa]) -> Vec<Vec<usize>> {
        let mut items: Vec<&FunctionSsa> = funcs.iter().collect();
        crate::badc_codegen::ssa::pool::map_mut(&mut items, |f| {
            let mut out: Vec<usize> = (f.insts.iter())
                .filter_map(|i| match i {
                    Inst::Call { target_pc, .. } => self.get(*target_pc),
                    _ => None,
                })
                .collect();
            out.sort_unstable();
            out.dedup();
            out
        })
    }
}

fn call_graph_sccs(funcs: &[FunctionSsa]) -> CallGraphSccs {
    let n = funcs.len();
    let succ = Indices::new(funcs).callees(funcs);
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
fn devirtualize_indirect_calls<'r>(
    funcs: &mut [FunctionSsa],
    sp_tainted: &BTreeSet<usize>,
    regions: impl Fn(usize) -> Option<&'r CallerRegions>,
    code_syms: &BTreeMap<u32, usize>,
    extern_fns: &BTreeMap<usize, ExternFnTarget>,
) -> Vec<usize> {
    // Few functions have such a pair, and only these need the call graph.
    let paired = crate::badc_codegen::ssa::pool::map_mut(funcs, |f| {
        let is_code = |v: &ValueId| matches!(f.insts.get(*v as usize), Some(Inst::ImmCode(_)));
        let is_pair = |i: &Inst| matches!(i, Inst::CallIndirect { target, .. } if is_code(target));
        f.insts.iter().any(is_pair)
    });
    if !paired.contains(&true) {
        return Vec::new();
    }
    let idx_of = Indices::new(funcs);
    // Direct-call adjacency by function index, extended as rewrites land
    // so every reachability check runs against the current graph.
    let mut succ = idx_of.callees(funcs);
    let mut reach = Reach::new(funcs.len());
    let mut changed: Vec<usize> = Vec::new();
    for fi in (0..funcs.len()).filter(|&fi| paired[fi]) {
        let ref_sym: BTreeMap<u32, u32> = funcs[fi].extern_imm_code_refs.iter().copied().collect();
        // The caller itself, and the callees with a region record.
        let mut enclosing = vec![fi];
        if let Some(r) = regions(fi) {
            enclosing.extend(r.per_callee.keys().filter_map(|&pc| idx_of.get(pc)));
        }
        // `(call inst, target ent_pc, callee index)`; the index is
        // `None` for an imported target, which adds no in-unit edge.
        let mut rewrites: Vec<(usize, usize, Option<usize>)> = Vec::new();
        for (ci, inst) in funcs[fi].insts.iter().enumerate() {
            let Inst::CallIndirect { target, call } = inst else {
                continue;
            };
            let CallOperands {
                callee_conv,
                callee_variadic,
                ..
            } = &**call;
            let Some(Inst::ImmCode(k)) = funcs[fi].insts.get(*target as usize) else {
                continue;
            };
            // A target this unit does not define: the import's own
            // prototype decides the placement, and its body is not here,
            // so no cycle or region record constrains the edge. The
            // direct call takes the placeholder ent_pc, the form the
            // walker emits for a call to a declared function.
            let Some(ki) = idx_of.get(*k) else {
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
            if reach.any(&succ, ki, &enclosing) {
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
            if let Some(ki) = ki {
                succ[fi].push(ki);
            }
            if changed.last() != Some(&fi) {
                changed.push(fi);
            }
        }
    }
    changed
}

/// Searches of the call graph, whose marks one search leaves to the next.
struct Reach {
    /// The last search that came to a function, and the last that looks for it.
    seen: Vec<u32>,
    wanted: Vec<u32>,
    search: u32,
    work: Vec<usize>,
}

impl Reach {
    fn new(functions: usize) -> Self {
        Self {
            seen: vec![0; functions],
            wanted: vec![0; functions],
            search: 0,
            work: Vec::new(),
        }
    }

    /// Whether calls lead from the function `from` to one of `targets`, or it is one.
    fn any(&mut self, succ: &[Vec<usize>], from: usize, targets: &[usize]) -> bool {
        self.search += 1;
        for &t in targets {
            self.wanted[t] = self.search;
        }
        self.work.clear();
        self.work.push(from);
        while let Some(v) = self.work.pop() {
            if self.wanted[v] == self.search {
                return true;
            }
            if core::mem::replace(&mut self.seen[v], self.search) != self.search {
                let next = succ[v].iter().copied();
                self.work
                    .extend(next.filter(|&w| self.seen[w] != self.search));
            }
        }
        false
    }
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
/// would be lost. An access to the object by its slot has no address that
/// could be redirected.
fn out_ptr_return(c: &FunctionSsa) -> Option<OutPtrReturn> {
    use crate::badc_codegen::types::{is_struct_ty, struct_ptr_depth};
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
            Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } if *off == slot => {
                ok = false
            }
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
    use crate::badc_codegen::op::Intrinsic;
    func.insts.iter().any(|i| {
        matches!(i, Inst::Intrinsic { kind, .. }
        if matches!(
            Intrinsic::from_i64(*kind),
            Some(Intrinsic::VaStart | Intrinsic::VaArg | Intrinsic::VaEnd | Intrinsic::VaCopy)
        ))
    })
}

/// Per-callee body facts the frame gates and the splice read. Each is
/// a pure function of the body, so the pass derives them once for it
/// instead of per caller and per call site.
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
    /// What a splice adds to a frame that is repacked: the callee's own
    /// cells, and those with the bodies spliced into it.
    own: FrameUse,
    all: FrameUse,
    /// [`SpliceFrame::ends_sharing`].
    ends_sharing: bool,
    /// Routed to the relocating splice (`needs_reloc_splice`).
    needs_reloc: bool,
    /// Values the splice reproduces ([`live_inst_mask`]); the rest are
    /// superseded arena entries no emit issues.
    live: Vec<bool>,
    /// [`emitted_inst_count`] of the body.
    emitted: usize,
    pack: Option<bool>,
}

/// The bodies that some callers splice, by entry pc.
type Bodies<'a> = BTreeMap<usize, Callee<'a>>;

/// What one caller may take of `bodies`: not the one named by `exclude`, its
/// own, as splicing a self-recursive call would expand without bound, and only
/// those that `takes` admits. A size-driven callee with an explicit section is
/// visible only to callers placed in the same section: its placement is a
/// contract (a linker script places by it, a reference check keys on it) that
/// the splice moves the body out of. A mandatory (`always_inline`) request
/// overrides it -- such a body is spliced into a caller in any section --
/// so a call from `.text` never targets a helper in a section the image
/// discards after startup.
struct CandidateSet<'p, 'a> {
    bodies: &'p Bodies<'a>,
    exclude: usize,
    caller_section: Option<alloc::string::String>,
    takes: &'p dyn Fn(Callee<'_>) -> bool,
}

impl<'a> CandidateSet<'_, 'a> {
    fn get(&self, pc: &usize) -> Option<Callee<'a>> {
        let callee = self.bodies.get(pc).filter(|_| *pc != self.exclude);
        let is_admitted = |c: &&Callee<'_>| {
            let Callee { body, .. } = c;
            (body.is_always_inline || body.section.is_none() || body.section == self.caller_section)
                && (self.takes)(**c)
        };
        callee.filter(is_admitted).copied()
    }
}

/// A splice target: the callee body with the facts derived from it.
#[derive(Clone, Copy)]
struct Callee<'a> {
    body: &'a FunctionSsa,
    facts: &'a CalleeFacts,
}

impl Callee<'_> {
    /// Whether a splice puts its instructions where the call was, without
    /// blocks or frame slots of its own.
    fn is_flat(&self) -> bool {
        self.body.blocks.len() == 1 && !self.facts.needs_reloc
    }
}

/// `likely` tells what the later passes leave of a body that they have yet to
/// split.
fn callee_facts(callee: &FunctionSsa, likely: Option<Likely>) -> CalleeFacts {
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
    let lasting_cost = match likely {
        _ if frame_cost == 0 => 0,
        Some(likely) => likely.cells + relocated.len() as i64,
        None => lasting_cells(callee, &live, needs_param_agg_copy(callee), relocated.len()),
    };
    CalleeFacts {
        relocated,
        materialized,
        forwarded,
        frame_cost,
        lasting_cost,
        own: FrameUse::default(),
        all: FrameUse::default(),
        ends_sharing: !crate::badc_codegen::ssa::slot_coalesce::shares_storage(callee),
        needs_reloc,
        emitted: likely.map_or_else(|| emitted_over(callee, &live), |likely| likely.insts),
        live,
        pack: arg_pack::reads(callee),
    }
}

impl CalleeFacts {
    /// With the body's own cells, from before any splice into it, and those of
    /// the bodies `spliced` into it, if its frame is repacked.
    fn with_frame(mut self, own: FrameUse, spliced: Option<FrameUse>) -> CalleeFacts {
        // The form that the sites get may have lost some of them.
        self.own.apart = own.apart.min(self.lasting_cost);
        self.own.chain =
            (own.chain + self.relocated.len() as i64).min(self.lasting_cost - self.own.apart);
        let bodies = spliced.unwrap_or(FrameUse {
            chain: self.lasting_cost,
            apart: 0,
        });
        let apart = (self.own.apart + bodies.apart).min(self.lasting_cost);
        self.all = FrameUse {
            chain: (self.own.chain + bodies.chain).min(self.lasting_cost - apart),
            apart,
        };
        self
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
    lasting_use(callee, live, param_copy).cells() + relocated as i64
}

/// The cells that `callee`'s live instructions name, less its bound aggregate
/// parameters and vector slots. The repack gives volatile and over-aligned
/// objects storage of their own.
fn lasting_use(callee: &FunctionSsa, live: &[bool], param_copy: bool) -> FrameUse {
    let vectors = crate::badc_codegen::ssa::vector_slots::spliced_slots(callee);
    let params = param_agg_slots(callee);
    let objects = crate::badc_codegen::ir::ObjectCells::new(&callee.multi_cell_slots);
    let mut kept: BTreeMap<i64, (i64, bool)> = BTreeMap::new();
    for (v, inst) in callee.insts.iter().enumerate() {
        let (off, apart) = match *inst {
            Inst::LocalAddr(off) => (off, false),
            Inst::LoadLocal { off, volatile, .. } | Inst::StoreLocal { off, volatile, .. } => {
                (off, volatile)
            }
            Inst::Load {
                addr,
                volatile: true,
                ..
            }
            | Inst::Store {
                addr,
                volatile: true,
                ..
            } => match frame_slot(callee, addr, 8) {
                Some(off) => (off, true),
                None => continue,
            },
            Inst::Call { ref call, .. }
            | Inst::CallIndirect { ref call, .. }
            | Inst::CallExt { ref call, .. } => (call.ret_slot_local, false),
            _ => continue,
        };
        if !live[v] || off >= 0 {
            continue;
        }
        let (base, cells) = objects.of(off);
        if !vectors.contains(&base) && (param_copy || !params.contains(&base)) {
            kept.entry(base).or_insert((cells, false)).1 |= apart;
        }
    }
    for member in &callee.over_aligned {
        if let Some(object) = kept.get_mut(&objects.of(member.slot).0) {
            object.1 = true;
        }
    }
    let cells = |of: bool| kept.values().filter(|o| o.1 == of).map(|o| o.0).sum();
    FrameUse {
        chain: cells(false),
        apart: cells(true),
    }
}

/// The slot of the object that the address `v` is in, a few steps of
/// address arithmetic away.
fn frame_slot(func: &FunctionSsa, v: ValueId, steps: u32) -> Option<i64> {
    let slot = |v| frame_slot(func, v, steps.checked_sub(1)?);
    match *func.insts.get(v as usize)? {
        Inst::LocalAddr(slot) => Some(slot),
        Inst::Copy {
            value,
            is_fp: false,
        } => slot(value),
        Inst::BinopI {
            op: BinOp::Add | BinOp::Sub,
            lhs,
            ..
        } => slot(lhs),
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } => slot(lhs).or_else(|| slot(rhs)),
        _ => None,
    }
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
pub(super) fn live_inst_mask(func: &FunctionSsa) -> Vec<bool> {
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
        uses[i] == 0 && live[i] && func.is_pure(&func.insts[i])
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

/// Whether the instructions of `func` that are emitted in any case, those with
/// an effect, and its blocks are more than `limit`. For a large body that takes
/// a look at its start.
fn is_past(func: &FunctionSsa, limit: usize) -> bool {
    let mut n = func.blocks.len();
    for pc in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
        if n > limit {
            break;
        }
        let inst = &func.insts[pc as usize];
        n += usize::from(!func.is_pure(inst) && !inst.is_lifetime_marker());
    }
    n > limit
}

/// Code the emit issues for `func`: the values of [`live_inst_mask`]
/// plus one control transfer per block. The arena holds no branches, so
/// counting values alone under-measures a branchy body by its blocks.
pub(crate) fn emitted_inst_count(func: &FunctionSsa) -> usize {
    emitted_over(func, &live_inst_mask(func))
}

/// Whether folding shrank a direct callee into its [`body_cap`], as
/// [`emitted_after_cleanup`] counts it, or brought an over-budget direct caller
/// back inside [`CALLER_INST_BUDGET`].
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
            prev > bound && emitted_after_cleanup(f, emitted_inst_count(f), bound) <= bound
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
        .filter(|&(i, &live)| {
            live && !func.insts[i].is_lifetime_marker()
                && !matches!(func.insts[i], Inst::NonZero(_))
        })
        .count()
        + func.blocks.len()
}

/// Whether `func` has a call that may return.
fn calls(func: &FunctionSsa) -> bool {
    (func.blocks.iter())
        .filter(|b| b.terminator != Terminator::Unreachable)
        .flat_map(|b| b.inst_range.clone())
        .any(|i| {
            matches!(
                func.insts[i as usize],
                Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. }
            )
        })
}

/// `n`, the [`emitted_inst_count`] of a leaf `func`, once the cleanup that
/// follows this pass has run on it: constants folded into immediates and
/// displacements, products fused into multiply-adds, and a value read
/// again, such as an argument passed by reference, read once. The arena
/// still holds each constant index's chain, the separate multiply and add,
/// and each read, so a leaf measuring over `bound` is measured again on a
/// cleaned copy; one past four times the bound is not worth the copy. A body that calls
/// is measured as it stands: splicing it adds its calls' work to the
/// caller, where a leaf's splice removes the only call. A call that ends
/// its path is no such work.
fn emitted_after_cleanup(func: &FunctionSsa, n: usize, bound: usize) -> usize {
    if n <= bound || n > bound.saturating_mul(4) || calls(func) {
        return n;
    }
    let mut copy = [func.clone()];
    super::constfold::run_one(&mut copy[0]);
    super::fma::run(&mut copy, false);
    super::index_fold::run(&mut copy);
    super::store_forward::run_one(&mut copy[0], &[]);
    emitted_inst_count(&copy[0]).min(n)
}

/// The form of a callee, of `whole` instructions, that the bounds are held
/// against and that a site takes a copy of, as the passes after this one leave
/// it: constants are folded, blocks in a row are one, aggregates that `split`
/// finds registers for are values, the branches those values decide are gone,
/// and so are the slots nothing names any longer.
///
/// `None` for a body that is read as it stands. Those passes fold each copy of
/// it in any case, so one inside its bound has a form only for its aggregates.
/// One past it that calls keeps the calls, and has none without an aggregate to
/// split. Nor has one that a request splices whatever its size, one past four
/// times its bound, or one with over-aligned objects, which the packing names
/// past the cells that a splice makes room for. `likely` tells whether an
/// aggregate splits.
fn settled_form(
    func: &FunctionSsa,
    whole: usize,
    cap: u32,
    split: super::sroa::Budget,
    likely: Option<Likely>,
) -> Option<FunctionSsa> {
    let bound = body_cap(func, cap);
    let is_plain = func.blocks.len() == 1 && func.multi_cell_slots.is_empty();
    if !func.over_aligned.is_empty()
        || func.is_always_inline
        || func.is_noinline
        || func.has_seh()
        || is_plain && whole <= bound
        || whole > bound.saturating_mul(4)
        || likely.is_none_or(|l| !l.splits) && (whole <= bound || calls(func))
    {
        return None;
    }
    let mut form = func.clone();
    if !func.multi_cell_slots.is_empty() {
        super::constfold::run_one(&mut form);
        let whole_objects = form.body_key();
        super::sroa::run(&mut form, split, &Default::default());
        if form.body_key() == whole_objects && (whole <= bound || calls(func)) {
            return None;
        }
    }
    super::simplify_branches::run_merging(&mut form);
    crate::badc_codegen::ssa::slot_coalesce::drop_unreferenced(&mut form);
    Some(form)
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
fn inlined_inst_counts(
    funcs: &[&FunctionSsa],
    idx_of: &Indices,
    own: &[Option<usize>],
    comp: &dyn Fn(usize) -> usize,
    cap: u32,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..funcs.len()).collect();
    order.sort_by_key(|&i| comp(i));
    let mut est = vec![0usize; funcs.len()];
    let mut admitted = vec![false; funcs.len()];
    for i in order {
        let Some(mut n) = own[i] else {
            continue;
        };
        for pc in funcs[i].blocks.iter().flat_map(|b| b.inst_range.clone()) {
            let Inst::Call { target_pc, .. } = &funcs[i].insts[pc as usize] else {
                continue;
            };
            let Some(j) = idx_of.get(*target_pc) else {
                continue;
            };
            if comp(j) == comp(i) || !admitted[j] {
                continue;
            }
            // The call itself goes away, so the site costs the callee's
            // body less the one instruction it replaces.
            n = n.saturating_add(est[j].saturating_sub(1));
        }
        est[i] = n;
        admitted[i] = n <= body_cap(funcs[i], cap);
    }
    est
}

/// What a round found of a function as a callee.
struct Verdict {
    /// The bound of the phase that it was judged in.
    cap: u32,
    /// The bound that it was judged at: `cap`, or its size if the constants
    /// of its sites leave no more than `cap` of it.
    bound: u32,
    /// Its size ([`emitted_after_cleanup`]), if it is a candidate.
    size: Option<usize>,
    /// The [`settled_form`] that it is on, if that is not the body.
    form: Option<FunctionSsa>,
    /// What is left of the body, where a site takes it before it is split.
    likely: Option<Likely>,
}

/// The bound for the estimate of a body whose copy is folded for the exact one,
/// in percent of the bound that this is held against.
const ESTIMATE_PERCENT: usize = 150;

/// What `func` is as a callee under `cap`. `passed`
/// has the constants of each of its sites, if the phase may take a body for
/// what they leave of it. `once` is for one that a single site takes.
fn judge_callee(
    func: &FunctionSsa,
    cap: u32,
    abi: Abi,
    split: Option<super::sroa::Budget>,
    passed: Option<&Vec<Vec<Option<Inst>>>>,
    once: bool,
) -> Verdict {
    let verdict = |bound, size, form| Verdict {
        cap,
        bound,
        size,
        form,
        likely: None,
    };
    let size = |body: &FunctionSsa, n: usize, bound: u32| {
        let limit = body_cap(body, bound);
        let n = emitted_after_cleanup(body, n, limit);
        (n <= limit && is_inline_candidate(body, u32::MAX, abi, None)).then_some(n)
    };
    // A body past four times its bound is not folded into it.
    let limit = body_cap(func, cap);
    let most = limit.saturating_mul(4);
    if is_past(func, most) {
        return verdict(cap, None, None);
    }
    let live = live_inst_mask(func);
    let whole = emitted_over(func, &live);
    if whole > most {
        return verdict(cap, None, None);
    }
    // The passes after this one fold a copy as they would the form. The form
    // is for a body that is no candidate without the folds, and for one with
    // aggregates, whose cells a caller would get.
    let has_aggregates = !func.multi_cell_slots.is_empty();
    if !has_aggregates && let Some(n) = size(func, whole, cap) {
        return verdict(cap, Some(n), None);
    }
    let likely = (split.is_some() && has_aggregates).then(|| likely(func, &live));
    if let Some(left) = likely
        && !func.is_always_inline
    {
        // The passes run on the only copy in any case. A loop is folded ahead of
        // that, so that they find it as one block with its bounds.
        if once && left.splits && !has_loop(func) {
            let is_taken = left.insts <= limit && is_inline_candidate(func, u32::MAX, abi, None);
            return Verdict {
                likely,
                ..verdict(cap, is_taken.then_some(left.insts), None)
            };
        }
        if whole > limit && passed.is_none() && left.insts > limit * ESTIMATE_PERCENT / 100 {
            return verdict(cap, None, None);
        }
    }
    let form = split.and_then(|split| settled_form(func, whole, cap, split, likely));
    let read = form.as_ref().unwrap_or(func);
    let n = form.as_ref().map_or(whole, emitted_inst_count);
    let is_near = n > cap as usize && n <= 4 * cap as usize;
    let fits = |sites: &Vec<Vec<Option<Inst>>>| fits_each_site(read, sites, cap as usize);
    let bound = match is_near && passed.is_some_and(fits) {
        true => n as u32,
        false => cap,
    };
    if let Some(form) = form
        && let Some(n) = size(&form, n, bound)
    {
        return verdict(bound, Some(n), Some(form));
    }
    // A form that the splice does not take leaves the body, which it may: the
    // split can read the cell of an aggregate parameter other than through its
    // address.
    let is_new = has_aggregates || bound > cap;
    let size = is_new.then(|| size(func, whole, bound)).flatten();
    verdict(bound, size, None)
}

/// What the rounds keep of a function until they change its body.
#[derive(Default)]
struct Known {
    /// The entry PCs that it calls, one for each site.
    targets: Option<Vec<usize>>,
    verdict: Option<Verdict>,
    /// The last round, if it spliced nothing into it.
    declined: Option<usize>,
}

impl Known {
    fn targets(&self) -> &[usize] {
        self.targets.as_deref().expect("found ahead of the round")
    }

    /// What a site takes a copy of, if that is not the body.
    fn form(&self) -> Option<&FunctionSsa> {
        self.verdict.as_ref()?.form.as_ref()
    }
}

/// What a function was ahead of the rounds.
#[derive(Clone, Copy)]
struct Origin {
    /// Whether nothing reaches it but its sites in the unit.
    has_all_sites: bool,
    locals: i64,
    /// Its own cells ([`lasting_use`]).
    own: FrameUse,
    /// Its size ahead of the lowering's first inline run.
    insts: usize,
    /// Its component in the call graph ([`CallGraphSccs`]).
    comp: usize,
}

/// What the splices into a function leave for the next ones.
#[derive(Default)]
struct CallerState {
    regions: Option<CallerRegions>,
    /// Per component, the splices of its members that are left.
    cycle_budget: BTreeMap<usize, usize>,
    /// Its size when it was folded last, by this pass or ahead of it.
    folded: usize,
}

impl CallerState {
    /// What the bodies spliced into it take, if its frame is repacked.
    fn spliced(&self) -> Option<FrameUse> {
        let Some(regions) = &self.regions else {
            return Some(FrameUse::default());
        };
        (regions.fresh && !regions.unshared).then_some(regions.spliced)
    }
}

/// The body that the sites of a candidate get.
struct Offer {
    body: BodyKey,
    facts: CalleeFacts,
    /// The first of the rounds in which it is this one.
    since: usize,
}

/// What the pass keeps for a function of the unit.
struct Record {
    origin: Origin,
    state: CallerState,
    known: Known,
    offer: Option<Offer>,
}

impl Record {
    /// The body that the sites of `func` get.
    fn offered<'a>(&'a self, func: &'a FunctionSsa) -> &'a FunctionSsa {
        self.known.form().unwrap_or(func)
    }
}

/// A function that a round splices into, which has its place in the unit back
/// once that is done.
struct Caller {
    fi: usize,
    func: FunctionSsa,
    origin: Origin,
    state: CallerState,
}

/// Takes out of `funcs` those that nothing reaches: each site of theirs has
/// their body. Returns the index of each that stays.
fn drop_unreached(funcs: &mut Vec<FunctionSsa>, records: &mut Vec<Record>) -> Indices {
    for (f, record) in funcs.iter().zip(&mut *records) {
        (record.known.targets).get_or_insert_with(|| direct_targets(f));
    }
    let indices = Indices::new(funcs);
    let mut reached: Vec<bool> = records.iter().map(|r| !r.origin.has_all_sites).collect();
    let mut work: Vec<usize> = (0..funcs.len()).filter(|&i| reached[i]).collect();
    while let Some(i) = work.pop() {
        for callee in (records[i].known.targets().iter()).filter_map(|&t| indices.get(t)) {
            if !core::mem::replace(&mut reached[callee], true) {
                work.push(callee);
            }
        }
    }
    if !reached.contains(&false) {
        return indices;
    }
    let mut stays = reached.iter().copied();
    funcs.retain(|_| stays.next() == Some(true));
    funcs.shrink_to_fit();
    let mut stays = reached.iter().copied();
    records.retain(|_| stays.next() == Some(true));
    Indices::new(funcs)
}

/// The functions whose bodies a round may splice.
#[derive(Clone, Copy)]
struct Candidates<'r> {
    indices: &'r Indices,
    admitted: &'r [bool],
}

impl Candidates<'_> {
    /// Those among `targets`, the functions that `i` calls.
    fn called(self, i: usize, targets: &[usize]) -> impl Iterator<Item = usize> {
        let called = targets.iter().filter_map(move |&t| self.indices.get(t));
        called.filter(move |&c| c != i && self.admitted[c])
    }

    /// Those whose bodies the callers `batch` read: a splice goes on in the
    /// calls that it brings.
    fn read_by(self, batch: &[usize], records: &[Record]) -> BTreeSet<usize> {
        let mut read = BTreeSet::new();
        let mut work = batch.to_vec();
        while let Some(i) = work.pop() {
            let called = self.called(i, records[i].known.targets());
            work.extend(called.filter(|&c| read.insert(c)));
        }
        read
    }

    /// Of each candidate, the last round that had another body for it, or for
    /// one that it calls. `round` stands for what the order of the components
    /// leaves open.
    fn last_changes(self, round: usize, records: &[Record]) -> Vec<usize> {
        let comp = |i: &usize| records[*i].origin.comp;
        let mut order: Vec<usize> = (0..records.len()).filter(|&i| self.admitted[i]).collect();
        order.sort_by_key(comp);
        let mut last = vec![round; records.len()];
        for component in order.chunk_by(|a, b| comp(a) == comp(b)) {
            let of = |&i: &usize| {
                let called = self.called(i, records[i].known.targets());
                let others = called.filter(|c| comp(c) != comp(&i)).map(|c| last[c]);
                others
                    .chain(records[i].offer.as_ref().map(|o| o.since))
                    .max()
            };
            let newest = component.iter().filter_map(of).max().unwrap_or(round);
            component.iter().for_each(|&i| last[i] = newest);
        }
        last
    }
}

/// The callers that a round rewrites ahead of a look for functions to drop.
const BATCH: usize = 1024;

/// The order in which a round rewrites its callers. A candidate that is one of
/// them comes behind those that read its body, which also those do that splice
/// a body with a call of it. When these leave no site of it, it is dropped
/// instead, and so is what only it calls.
struct Schedule<'r> {
    candidates: Candidates<'r>,
    /// Of each function: whether it is a caller that is not done, its sites in
    /// such callers, and its sites in the unit.
    waits: Vec<bool>,
    reads: Vec<usize>,
    sites: Vec<usize>,
    /// The callers whose body none of the others reads.
    ready: Vec<usize>,
}

impl<'r> Schedule<'r> {
    fn new(
        records: &[Record],
        waits: Vec<bool>,
        sites: Vec<usize>,
        candidates: Candidates<'r>,
    ) -> Self {
        let mut schedule = Self {
            candidates,
            reads: vec![0; waits.len()],
            waits,
            sites,
            ready: Vec::new(),
        };
        for i in (0..records.len()).filter(|&i| schedule.waits[i]) {
            for c in candidates.called(i, records[i].known.targets()) {
                schedule.reads[c] += 1;
            }
        }
        let is_ready = |&i: &usize| schedule.waits[i] && schedule.reads[i] == 0;
        schedule.ready = (0..records.len()).rev().filter(is_ready).collect();
        schedule
    }

    /// The callers to rewrite next. They read none of each other's bodies, but
    /// for those on a cycle and behind one, which are the last.
    fn next(&mut self) -> Vec<usize> {
        let mut batch = Vec::new();
        while batch.len() < BATCH
            && let Some(i) = self.ready.pop()
        {
            if core::mem::take(&mut self.waits[i]) {
                batch.push(i);
            }
        }
        if batch.is_empty() {
            let all = self.waits.iter_mut().enumerate();
            batch.extend(all.filter_map(|(i, waits)| core::mem::take(waits).then_some(i)));
        }
        batch
    }

    /// Notes that the caller `i`, which called `targets`, reads them no more.
    fn done(&mut self, i: usize, targets: &[usize]) {
        let candidates = self.candidates;
        for c in candidates.called(i, targets) {
            self.reads[c] -= 1;
            if self.reads[c] == 0 && self.waits[c] {
                self.ready.push(c);
            }
        }
    }

    /// Notes that a function calls `new` and no longer `old`, whose indices it
    /// returns.
    fn replace(&mut self, old: &[usize], new: &[usize]) -> Vec<usize> {
        let indices = self.candidates.indices;
        for i in new.iter().filter_map(|&t| indices.get(t)) {
            self.sites[i] += 1;
        }
        let old: Vec<usize> = old.iter().filter_map(|&t| indices.get(t)).collect();
        for &i in &old {
            self.sites[i] -= 1;
        }
        old
    }

    /// Drops the bodies of those of `work` that have no site left.
    fn drop_unused(
        &mut self,
        mut work: Vec<usize>,
        funcs: &mut [FunctionSsa],
        records: &mut [Record],
    ) {
        while let Some(i) = work.pop() {
            let Record {
                origin,
                state,
                known,
                offer,
            } = &mut records[i];
            if self.sites[i] > 0 || !origin.has_all_sites {
                continue;
            }
            *state = CallerState::default();
            let targets = known.targets.replace(Vec::new()).unwrap_or_default();
            (known.verdict, *offer) = (None, None);
            let ent_pc = funcs[i].ent_pc;
            funcs[i] = FunctionSsa {
                ent_pc,
                ..Default::default()
            };
            if core::mem::take(&mut self.waits[i]) {
                self.done(i, &targets);
            }
            for callee in (targets.iter()).filter_map(|&t| self.candidates.indices.get(t)) {
                self.sites[callee] -= 1;
                work.push(callee);
            }
        }
    }
}

/// What a round did to a caller.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rewritten {
    No,
    /// No site was spliced, but the tables may have changed.
    Maybe,
    Spliced,
}

/// Inline eligible callees across every function in `funcs`. A
/// callee is eligible per `is_inline_candidate`; `cap == 0` disables
/// the splicing but not the devirtualization sweep. `code_syms` maps
/// each parser-symbol index defined here as a function to its ent_pc
/// (see `devirtualize_indirect_calls`). `escaping` names the functions
/// reachable other than through the `Inst::Call` sites in `funcs`, if the
/// caller knows them. A function that a round leaves without a site is then
/// dropped ahead of the next one.
///
/// `baseline` holds each function's emitted size before the lowering's
/// first inline run, by entry pc; a function it lacks is entered at its
/// size now. [`CALLER_INST_BUDGET`] counts from it, so a lowering that
/// inlines again spends the same budget, not a fresh one.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
    funcs: &mut Vec<FunctionSsa>,
    Limits {
        cap,
        stack,
        repacked,
        marked_past_budget,
        split,
    }: Limits,
    abi: Abi,
    code_syms: &BTreeMap<u32, usize>,
    extern_fns: &BTreeMap<usize, ExternFnTarget>,
    escaping: Option<&BTreeSet<usize>>,
    baseline: &mut BTreeMap<usize, usize>,
    sink: &mut Sink,
) {
    #[cfg(feature = "codegen_test")]
    let trace = std::env::var("BADC_LOG_INLINE").is_ok();
    // Pair up `CallIndirect` sites with the `ImmCode` targets already on
    // the tape before candidacy is evaluated; the sweep is independent of
    // the splicing below, so it runs even with inlining disabled.
    let sp_tainted = crate::badc_codegen::ir::sp_asm_reachers(funcs);
    devirtualize_indirect_calls(funcs, &sp_tainted, |_| None, code_syms, extern_fns);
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
    let sccs = call_graph_sccs(funcs);
    let cyclic = &sccs.cyclic;
    let cycle_of: BTreeMap<usize, usize> = (funcs.iter().zip(&sccs.comp))
        .filter(|(f, _)| cyclic.contains(&f.ent_pc))
        .map(|(f, &comp)| (f.ent_pc, comp))
        .collect();
    // Each body's lasting cells and emitted size, and its calls into cycles,
    // on the backend threads.
    let found = crate::badc_codegen::ssa::pool::map_mut(funcs, |f| {
        let live = live_inst_mask(f);
        let mut cycle_budget: BTreeMap<usize, usize> = BTreeMap::new();
        for comp in (direct_targets(f).iter()).filter_map(|t| cycle_of.get(t)) {
            *cycle_budget.entry(*comp).or_default() += 1;
        }
        let own = lasting_use(f, &live, true);
        let size = emitted_over(f, &live);
        // The rounds rewrite most bodies or drop them.
        f.shrink();
        (own, size, cycle_budget)
    });
    let mut records: Vec<Record> = (funcs.iter().zip(found).zip(&sccs.comp))
        .map(|((f, (own, size, cycle_budget)), &comp)| Record {
            origin: Origin {
                has_all_sites: f.is_internal && escaping.is_some_and(|e| !e.contains(&f.ent_pc)),
                locals: f.locals,
                own,
                insts: *baseline.entry(f.ent_pc).or_insert(size),
                comp,
            },
            state: CallerState {
                regions: None,
                cycle_budget,
                folded: size,
            },
            known: Known::default(),
            offer: None,
        })
        .collect();
    // The size-driven rounds, then internal functions with 2..=4 call sites
    // passing distinct constant arguments (`SPECIALIZED_CAP`), then the rounds
    // for functions reached by a single call site (`CALLED_ONCE_CAP`). A
    // function that takes in what it alone calls ahead of its own calls has
    // that copied with it, and may be too large for them.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Phase {
        Size,
        Specialized,
        CalledOnce,
    }
    let size_cap = cap;
    let mut round = 0;
    for phase in [Phase::Size, Phase::Specialized, Phase::CalledOnce] {
        let cap = match phase {
            Phase::Size => size_cap,
            Phase::Specialized => size_cap.max(SPECIALIZED_CAP),
            Phase::CalledOnce => size_cap.max(CALLED_ONCE_CAP),
        };
        if phase != Phase::Size && size_cap == 0 {
            break;
        }
        // Iterate to a fixed point: each pass re-evaluates candidacy on
        // the now-substituted function bodies, so a helper that became a
        // leaf after its own sub-calls were inlined becomes eligible on
        // the next round. `INLINE_FIXPOINT_ITERS` bounds the depth.
        for iter in 0..INLINE_FIXPOINT_ITERS {
            round += 1;
            // Pair up `CallIndirect` sites the previous round's splices put
            // next to an `ImmCode` argument, so the devirtualized call is an
            // inline candidate this round.
            if iter > 0 || phase != Phase::Size {
                let regions = |i: usize| records[i].state.regions.as_ref();
                for fi in
                    devirtualize_indirect_calls(funcs, &sp_tainted, regions, code_syms, extern_fns)
                {
                    records[fi].known = Known::default();
                }
            }
            let indices = drop_unreached(funcs, &mut records);
            let mut sites = vec![0usize; funcs.len()];
            for &target in records.iter().flat_map(|r| r.known.targets()) {
                if let Some(i) = indices.get(target) {
                    sites[i] += 1;
                }
            }
            let specialized = if phase == Phase::Specialized {
                distinct_const_arg_callees(funcs)
            } else {
                BTreeSet::new()
            };
            // Shape and own-size verdict first; the expanded-size estimate
            // then declines a body whose own calls this pass will splice
            // into it, which the caller would pay once per site.
            let is_specialized = |i: usize| specialized.contains(&funcs[i].ent_pc);
            let phase_ok: Vec<bool> = (0..funcs.len())
                .map(|i| {
                    let goes =
                        || records[i].origin.has_all_sites && !cyclic.contains(&funcs[i].ent_pc);
                    match (phase, sites[i]) {
                        (Phase::Size, n) => n > 0,
                        (Phase::CalledOnce, n) => n == 1 && goes(),
                        (Phase::Specialized, 2..=SPECIALIZED_MAX_SITES) => {
                            is_specialized(i) && goes()
                        }
                        (Phase::Specialized, _) => false,
                    }
                })
                .collect();
            let passed = if phase == Phase::Specialized {
                let callees = funcs.iter().zip(&phase_ok).filter(|f| *f.1);
                passed_constants(funcs, &callees.map(|f| f.0.ent_pc).collect())
            } else {
                BTreeMap::new()
            };
            // The verdicts this round lacks, found on the backend threads.
            let mut judged: Vec<(&FunctionSsa, &mut Known)> = (funcs.iter().zip(&mut records))
                .zip(&phase_ok)
                .map(|((f, record), &ok)| (f, &mut record.known, ok))
                .filter(|(_, known, ok)| *ok && known.verdict.as_ref().is_none_or(|v| v.cap != cap))
                .map(|(f, known, _)| (f, known))
                .collect();
            crate::badc_codegen::ssa::pool::for_each_mut(&mut judged, |(f, known)| {
                let passed = passed.get(&f.ent_pc);
                let once = phase == Phase::CalledOnce;
                known.verdict = Some(judge_callee(f, cap, abi, split, passed, once));
            });
            let own: Vec<Option<usize>> = (phase_ok.iter().zip(&records))
                .map(|(&ok, r)| r.known.verdict.as_ref().filter(|_| ok)?.size)
                .collect();
            let read: Vec<&FunctionSsa> = (funcs.iter().zip(&records))
                .map(|(f, r)| r.offered(f))
                .collect();
            let comp = |i: usize| records[i].origin.comp;
            let est = inlined_inst_counts(&read, &indices, &own, &comp, cap);
            let bound = |i: usize| (records[i].known.verdict.as_ref()).map_or(cap, |v| v.bound);
            let admitted: Vec<bool> = (0..funcs.len())
                .map(|i| own[i].is_some() && est[i] <= body_cap(&funcs[i], bound(i)))
                .collect();
            if !admitted.contains(&true) {
                break;
            }
            // What a splice asks about a body is found once for it, on the
            // backend threads.
            let mut new: Vec<(&FunctionSsa, &mut Record)> = Vec::new();
            for ((f, record), &admitted) in funcs.iter().zip(&mut records).zip(&admitted) {
                let body = record.offered(f).body_key();
                record.offer = (record.offer.take()).filter(|old| admitted && old.body == body);
                if admitted && record.offer.is_none() {
                    new.push((f, record));
                }
            }
            crate::badc_codegen::ssa::pool::for_each_mut(&mut new, |(f, record)| {
                let body = record.offered(f);
                let likely = record.known.verdict.as_ref().and_then(|v| v.likely);
                let (own, spliced) = (record.origin.own, record.state.spliced());
                record.offer = Some(Offer {
                    body: body.body_key(),
                    facts: callee_facts(body, likely).with_frame(own, spliced),
                    since: round,
                });
            });
            let candidates = Candidates {
                indices: &indices,
                admitted: &admitted,
            };
            let last_changes = candidates.last_changes(round, &records);
            // The functions that this round may rewrite: where it has the same to
            // read for one as the round that spliced nothing into it, it would do
            // that again.
            let is_caller: Vec<bool> = (0..funcs.len())
                .map(|i| {
                    let known = &records[i].known;
                    let is_new = |c: usize| known.declined.is_none_or(|d| last_changes[c] > d);
                    // A spliced body would take no part of the caller's `__try`
                    // regions; such a caller keeps its calls.
                    !funcs[i].has_seh() && candidates.called(i, known.targets()).any(is_new)
                })
                .collect();
            #[cfg(feature = "codegen_test")]
            if trace {
                eprintln!(
                    "[inline] iter={iter} cap={cap} funcs={n} candidates={c}",
                    n = is_caller.len(),
                    c = admitted.iter().filter(|&&a| a).count(),
                );
                let offered = funcs
                    .iter()
                    .zip(&records)
                    .filter(|(_, r)| r.offer.is_some());
                for f in offered.map(|(f, record)| record.offered(f)) {
                    let pc = f.ent_pc;
                    eprintln!(
                        "[inline] candidate ent_pc={pc} name={n} insts={i} emitted={e} est={t}",
                        n = f.name,
                        i = f.insts.len(),
                        e = emitted_inst_count(f),
                        t = indices.get(pc).map_or(0, |i| est[i]),
                    );
                }
            }
            // Each caller reads the bodies as they were before the round and
            // writes its own state alone, so that the order of the callers does
            // not matter to what they become.
            let rewrite = |c: &mut Caller, bodies: &Bodies<'_>| {
                let (origin, state, caller) = (c.origin, &mut c.state, &mut c.func);
                // A self-recursive caller's frame is paid once per recursion
                // level, so inlining that inflates it costs stack in proportion
                // to the depth -- a per-callee body cap is not enough. Once such
                // a caller's frame has grown past RECURSIVE_FRAME_SLOTS, keep
                // only callees the source explicitly marked `inline`; a shallow
                // recursion that only absorbs a leaf-sized helper stays under
                // the threshold and is unaffected. A non-recursive caller is
                // bounded by the cumulative code-growth budget instead, so small
                // fragments cannot compound across the fixpoint into a function
                // whose frame overflows a small stack. Both budgets are runtime
                // stack / code-size heuristics, not a codegen bound: a marked
                // callee is admitted at any caller size, and the frame it grows
                // is representable up to the backends' addressable maximum,
                // which the per-function emit checks and reports.
                let recursive = caller.insts.iter().any(
                    |i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == caller.ent_pc),
                );
                // The frame as shared regions lay it out ([`CallerRegions`]).
                let locals = (state.regions.as_ref())
                    .map_or(caller.locals, |r| r.pooled_locals(caller.locals));
                let budget = origin.insts + CALLER_INST_BUDGET;
                let past_budget = |caller: &FunctionSsa| {
                    let most = caller.insts.len() + caller.blocks.len();
                    let size = (most > budget).then(|| emitted_inst_count(caller));
                    size.filter(|&size| size > budget)
                };
                // The budget is for what the passes after this one leave of
                // the bodies spliced so far.
                let mut excess = past_budget(caller);
                let most = budget + FOLDED_AWAY;
                let folds = split.is_some()
                    && !caller.has_seh()
                    && excess.is_some_and(|n| n <= most && n >= state.folded + REFOLD_GROWTH);
                if folds {
                    super::simplify_branches::run_merging(caller);
                    state.folded = emitted_inst_count(caller);
                    excess = past_budget(caller);
                }
                // The cells that nothing names any longer go when the frame is
                // packed.
                let is_deep = recursive
                    && locals > RECURSIVE_FRAME_SLOTS
                    && lasting_cells(caller, &live_inst_mask(caller), true, 0)
                        > RECURSIVE_FRAME_SLOTS;
                let only_marked = is_deep || excess.is_some();
                // Once a caller's frame has grown past CALLER_FRAME_SLOTS and
                // multiplied its pre-inline size, keep a mandatory request and
                // any candidate whose splice relocates no frame slots -- the
                // gate bounds frame growth, and such a candidate causes none.
                // The absolute bound is enforced per splice (see
                // `inline_caller_multi_block`), where the growth is known
                // exactly.
                let before = origin.locals + state.regions.as_ref().map_or(0, |r| r.requested);
                let only_frame_free = locals > CALLER_FRAME_SLOTS
                    && locals > before.saturating_mul(FRAME_GROWTH_FACTOR);
                let takes = |Callee { body, facts }: Callee<'_>| {
                    let is_marked = marked_past_budget && body.is_inline;
                    body.is_always_inline
                        || (is_marked || !only_marked)
                            && (!only_frame_free || facts.frame_cost == 0)
                };
                let local = CandidateSet {
                    bodies,
                    exclude: caller.ent_pc,
                    caller_section: caller.section.clone(),
                    takes: &takes,
                };
                // The room below measures the whole caller.
                let calls = candidate_calls(caller, &local);
                if calls.is_empty() {
                    return if folds {
                        Rewritten::Maybe
                    } else {
                        Rewritten::No
                    };
                }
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
                    &calls,
                    &mut SlotPlacement {
                        regions: state.regions.get_or_insert_with(|| {
                            CallerRegions::new(
                                repacked
                                    && crate::badc_codegen::ssa::slot_coalesce::shares_storage(
                                        caller,
                                    ),
                            )
                        }),
                        cyclic,
                        sp_tainted: &sp_tainted,
                        orig_locals: origin.locals,
                        own_cells: origin.own.cells(),
                        stack,
                        cycle_of: &cycle_of,
                        cycle_budget: &mut state.cycle_budget,
                        whole_vector: if abi.arch == crate::badc_codegen::target::Arch::X86_64 {
                            32
                        } else {
                            16
                        },
                        room: (!marked_past_budget)
                            .then(|| budget.saturating_sub(emitted_inst_count(caller))),
                    },
                );
                if spliced {
                    // The splice relocated the callee's own local slots into
                    // this caller's frame; mark it so the post-inline mem2reg
                    // re-run promotes any now-address-free single-width slot.
                    caller.did_inline = true;
                    return Rewritten::Spliced;
                }
                Rewritten::Maybe
            };
            let mut schedule = Schedule::new(&records, is_caller, sites, candidates);
            let mut changed = false;
            loop {
                let batch = schedule.next();
                if batch.is_empty() {
                    break;
                }
                let read = candidates.read_by(&batch, &records);
                // Only callers on a cycle are rewritten beside one that reads
                // them.
                let copies: BTreeMap<usize, FunctionSsa> = (batch.iter())
                    .filter(|i| read.contains(i) && records[**i].known.form().is_none())
                    .map(|&i| (i, funcs[i].clone()))
                    .collect();
                let mut callers: Vec<Caller> = (batch.iter())
                    .map(|&fi| Caller {
                        fi,
                        func: core::mem::take(&mut funcs[fi]),
                        origin: records[fi].origin,
                        state: core::mem::take(&mut records[fi].state),
                    })
                    .collect();
                let bodies: Bodies<'_> = (read.iter())
                    .filter_map(|i| {
                        let body = records[*i].offered(copies.get(i).unwrap_or(&funcs[*i]));
                        let facts = &records[*i].offer.as_ref()?.facts;
                        Some((body.ent_pc, Callee { body, facts }))
                    })
                    .collect();
                #[cfg(test)]
                crate::badc_codegen::ssa::thread_state::count(|w| {
                    w.inline_candidate_entries += bodies.len() as u64
                });
                let rewritten = crate::badc_codegen::ssa::pool::map_mut(&mut callers, |c| {
                    let how = rewrite(c, &bodies);
                    let targets = (how != Rewritten::No).then(|| direct_targets(&c.func));
                    (how, targets)
                });
                let mut left: Vec<usize> = Vec::new();
                for (caller, (how, targets)) in callers.into_iter().zip(rewritten) {
                    let (fi, record) = (caller.fi, &mut records[caller.fi]);
                    (funcs[fi], record.state) = (caller.func, caller.state);
                    changed |= how == Rewritten::Spliced;
                    schedule.done(fi, record.known.targets());
                    if let Some(targets) = targets {
                        // Its candidacy may have changed with it.
                        let new = Known {
                            targets: Some(targets),
                            ..Known::default()
                        };
                        let old = core::mem::replace(&mut record.known, new);
                        left.extend(schedule.replace(old.targets(), record.known.targets()));
                    }
                    record.known.declined = (how != Rewritten::Spliced).then_some(round);
                }
                schedule.drop_unused(left, funcs, &mut records);
            }
            if !changed {
                break;
            }
            let _ = iter;
        }
    }
    #[cfg(feature = "codegen_test")]
    if trace {
        for (f, Record { origin, state, .. }) in funcs.iter().zip(&records) {
            if let Some(regions) = &state.regions {
                let bodies = regions.pooled_locals(f.locals) - origin.locals;
                let (own, name) = (origin.own.cells(), &f.name);
                eprintln!("[inline] frame of {name}: {own} cells of its own, {bodies} of bodies");
            }
        }
    }
    // To the next run, the bodies of this one are the function's own.
    let spliced = funcs.iter_mut().zip(&records);
    for (f, _) in spliced.filter(|(_, r)| r.state.regions.is_some()) {
        for call in f.insts.iter_mut().filter_map(Inst::call_operands_mut) {
            call.cells_around = 0;
        }
    }
    // Pairs the final round's splices created have had no sweep yet.
    let regions = |i: usize| records[i].state.regions.as_ref();
    for fi in devirtualize_indirect_calls(funcs, &sp_tainted, regions, code_syms, extern_fns) {
        records[fi].known = Known::default();
    }
    drop_unreached(funcs, &mut records);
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
    use crate::badc_codegen::ssa::{liveness::Liveness, operands};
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

/// Whether the calls that `func` makes of itself may become copies of its body.
pub(crate) fn takes_itself(func: &FunctionSsa, limits: &Limits, abi: Abi) -> bool {
    limits.cap != 0
        && !func.is_always_inline
        && emitted_inst_count(func) <= SELF_INLINE_BODY
        && candidacy(func, limits.cap, abi, None, true)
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
/// outnumber the `callee_saved` registers and spill. Keep the unexpanded
/// body of a self-contained recursion for memoized compile-time calls.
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
) -> BTreeMap<usize, FunctionSsa> {
    let mut originals = BTreeMap::new();
    if cap == 0 {
        return originals;
    }
    let sp_tainted = crate::badc_codegen::ir::sp_asm_reachers(funcs);
    let sccs = call_graph_sccs(funcs);
    let cycle_of: BTreeMap<usize, usize> = funcs
        .iter()
        .enumerate()
        .filter(|(_, f)| sccs.cyclic.contains(&f.ent_pc))
        .map(|(i, f)| (f.ent_pc, sccs.comp[i]))
        .collect();
    let whole_vector = if abi.arch == crate::badc_codegen::target::Arch::X86_64 {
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
                    && !matches!(b.terminator, crate::badc_codegen::ir::Terminator::Return(Some(r)) if r == v)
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
    for f in funcs.iter_mut() {
        let body_size = emitted_inst_count(f);
        // A mandatory request is spliced wherever its call appears, its
        // own recursive call included, with no level bound.
        if self_calls(f) == 0
            || f.is_always_inline
            || extended(f)
            || f.has_seh()
            || f.locals > RECURSIVE_FRAME_SLOTS
            || body_size > SELF_INLINE_BODY
            || !candidacy(f, cap, abi, None, true)
        {
            continue;
        }
        let across = live_across_self_calls(f).max(1);
        let depth = (callee_saved / across)
            .saturating_sub(1)
            .min(SELF_INLINE_DEPTH);
        if depth == 0 {
            continue;
        }
        let body = f.clone();
        let own = lasting_use(&body, &live_inst_mask(&body), true);
        let callee = Callee {
            body: &body,
            facts: &callee_facts(&body, None).with_frame(own, Some(FrameUse::default())),
        };
        let bodies: Bodies<'_> = BTreeMap::from([(body.ent_pc, callee)]);
        let orig_locals = f.locals;
        let own_cells = own.cells();
        let mut regions = CallerRegions::new(
            repacked && crate::badc_codegen::ssa::slot_coalesce::shares_storage(f),
        );
        let mut expanded = false;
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
            let local = CandidateSet {
                bodies: &bodies,
                exclude: usize::MAX,
                caller_section: caller.section.clone(),
                takes: &|_| true,
            };
            let spliced = inline_caller(
                caller,
                &local,
                &candidate_calls(caller, &local),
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
            expanded = true;
            caller.did_inline = true;
        }
        // The evaluator can run a body by itself only when it needs no
        // other definition. Other calls use the full optimized program.
        if expanded
            && body.insts.iter().all(|inst| match inst {
                Inst::Call { target_pc, .. } => *target_pc == f.ent_pc,
                Inst::CallIndirect { .. } | Inst::CallExt { .. } => false,
                _ => true,
            })
        {
            originals.insert(f.ent_pc, body);
        }
    }
    originals
}

/// The entry PCs that `func` calls, one for each site.
fn direct_targets(func: &FunctionSsa) -> Vec<usize> {
    let sites = func.blocks.iter().flat_map(|b| b.inst_range.clone());
    let target = |v| match func.insts[v as usize] {
        Inst::Call { target_pc, .. } => Some(target_pc),
        _ => None,
    };
    sites.filter_map(target).collect()
}

/// Callees where every direct call site passes a compile-time constant
/// (`Imm` or local `ImmData`) at some parameter position, with at least two
/// distinct constant values across sites.
fn distinct_const_arg_callees(funcs: &[FunctionSsa]) -> BTreeSet<usize> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum ParamConst {
        Unseen,
        One(i64),
        Distinct,
        NonConst,
    }
    let mut info: BTreeMap<usize, Vec<ParamConst>> = BTreeMap::new();
    for f in funcs {
        let foreign_data: BTreeSet<ValueId> =
            f.extern_imm_data_refs.iter().map(|&(v, _)| v).collect();
        for v in f.blocks.iter().flat_map(|b| b.inst_range.clone()) {
            let Inst::Call { target_pc, call } = &f.insts[v as usize] else {
                continue;
            };
            let args = &call.args;
            let entry = info
                .entry(*target_pc)
                .or_insert_with(|| vec![ParamConst::Unseen; args.len()]);
            if entry.len() > args.len() {
                entry.truncate(args.len());
            }
            for (pi, slot) in entry.iter_mut().enumerate() {
                let a = args[pi];
                let cval = if a == NO_VALUE {
                    None
                } else {
                    match f.insts[a as usize] {
                        Inst::Imm(k) => Some(k),
                        Inst::ImmData(off) if !foreign_data.contains(&a) => Some(off),
                        _ => None,
                    }
                };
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

/// The constants that each call of one of `callees` passes, by position.
fn passed_constants(
    funcs: &[FunctionSsa],
    callees: &BTreeSet<usize>,
) -> BTreeMap<usize, Vec<Vec<Option<Inst>>>> {
    let mut sites: BTreeMap<usize, Vec<Vec<Option<Inst>>>> = BTreeMap::new();
    for f in funcs.iter().filter(|_| !callees.is_empty()) {
        let is_foreign = |v| f.extern_imm_data_refs.iter().any(|&(of, _)| of == v);
        let constant = |&v: &ValueId| match f.insts.get(v as usize) {
            Some(k @ Inst::Imm(_)) => Some(k.clone()),
            Some(k @ Inst::ImmData(_)) if !is_foreign(v) => Some(k.clone()),
            _ => None,
        };
        for v in f.blocks.iter().flat_map(|b| b.inst_range.clone()) {
            if let Inst::Call { target_pc, call } = &f.insts[v as usize]
                && callees.contains(target_pc)
            {
                let passed = call.args.iter().map(constant).collect();
                sites.entry(*target_pc).or_default().push(passed);
            }
        }
    }
    sites
}

/// Whether the constants of each of `sites` leave at most `cap` instructions of
/// `callee`.
fn fits_each_site(callee: &FunctionSsa, sites: &[Vec<Option<Inst>>], cap: usize) -> bool {
    let fits = |passed: &Vec<Option<Inst>>| {
        let mut body = callee.clone();
        for v in 0..body.insts.len() {
            if let Inst::ParamRef { idx, .. } = body.insts[v]
                && let Some(Some(constant)) = passed.get(idx as usize)
            {
                body.insts[v] = constant.clone();
            }
        }
        super::simplify_branches::run_merging(&mut body);
        emitted_inst_count(&body) <= cap
    };
    !sites.is_empty() && sites.iter().all(fits)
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
    let sp_tainted = crate::badc_codegen::ir::sp_asm_reachers(funcs);
    !devirtualize_indirect_calls(funcs, &sp_tainted, |_| None, code_syms, extern_fns).is_empty()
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
mod tests;
