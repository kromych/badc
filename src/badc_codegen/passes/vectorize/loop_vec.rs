//! Counted-loop auto-vectorization over the shared SIMD rows.
//!
//! Recognizes loops controlled by a rising index or a separate countdown.
//! Supports unit-stride array loads and stores, `Select` blends,
//! associative integer reductions, ordered IEEE-754 floating-point reductions,
//! and 32-bit signed integer to floating-point index arithmetic.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::OnceCell;
use core::ops::RangeInclusive;

use super::super::super::ssa::alias::{Alias, Base, SweepRel};
use super::super::super::ssa::mem2reg::{DomOrder, Preds, SuccGraph, dominators};
use super::super::super::ssa::operands;
use super::super::layout::{NaturalLoop, natural_loops};
use super::super::narrow::is_cmp32;
use super::super::unread_bytes::BytesRead;
use super::Options;
use super::target_ops::{
    BinPlan, BlendPlan, ByteWidenAccPlan, CmpMaskPlan, CombinePlan, ConvertPlan, EvenPlan,
    HorizIntRedPlan, RedOp, UnaryPlan, canonical_binop, const_splat_imm, find_fp_by_scalar_elem,
    lower_binop, lower_blend, lower_byte_widen_acc, lower_cmp_mask, lower_combine,
    lower_const_shift, lower_convert, lower_even, lower_extremum, lower_fabs, lower_fma,
    lower_horiz_int_reduce, lower_int32_to_fp, lower_neg, lower_proven_narrow_shift, lower_unary,
    slp_widths, splat_cost, vec_const_cost, vec_load_kind, vec_store_kind,
};
use crate::badc_codegen::ir::{
    BinOp, Block, BlockId, FpCastKind, FunctionSsa, IndexExt, Inst, InstSrc, LoadKind, NO_VALUE,
    StoreKind, Terminator, ValueId, VecBits, VecLane, is_divmod_op, is_fp_comparison_op,
    is_int_comparison_op,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::simd::{Addend, Cvt, FOp, Form, RoundTo, Sem};

mod choice;
mod count;
mod countdown;
mod emit;
mod forks;
mod limits;
mod pointers;
#[cfg(test)]
mod tests;

use choice::Choice;
use emit::apply_plan;
use forks::{Forks, Guard};
use limits::{End, First, Limit, Order};

const MAX_LOOPS_PER_FUNC: usize = 16;
const MAX_BODY_BLOCKS: usize = 4;
const MAX_RUNTIME_CHECKS: usize = 6;
const MAX_REDUCTIONS: usize = 4;
const MAX_ADDR_DEPTH: u32 = 8;
const NO_BLOCK: BlockId = BlockId::MAX;

type BaseKey = BaseExpr;
type BaseDispKey = (BaseKey, i64, bool);

pub(crate) fn run_one(func: &mut FunctionSsa, opts: &Options, objects: &[(i64, i64)]) -> usize {
    if opts.strict_align || func.blocks.len() < 3 {
        return 0;
    }
    if let Some(changed) = with_counts(func, opts, objects) {
        *func = changed;
    }
    let mut vectorized_headers: BTreeSet<BlockId> = BTreeSet::new();
    let mut pruned_any = false;
    let mut count = 0usize;
    for _ in 0..MAX_LOOPS_PER_FUNC {
        let Some(plan) = find_best_loop(func, opts, objects, &vectorized_headers) else {
            break;
        };
        let orig_header = plan.header;
        let (vec_header, pruned) = apply_plan(func, opts, &plan);
        vectorized_headers.insert(orig_header);
        vectorized_headers.insert(vec_header);
        pruned_any |= pruned;
        count += 1;
    }
    if count > 0 {
        if pruned_any {
            super::super::prune_unreachable::run_one(func);
        }
        super::super::split_crit_edges::run(core::slice::from_mut(func));
    }
    count
}

/// `func` with the loops over pointers that have a plan once they count
/// ([`pointers::counted`]).
fn with_counts(func: &FunctionSsa, opts: &Options, objects: &[(i64, i64)]) -> Option<FunctionSsa> {
    let (trial, changed) = pointers::counted(func, None)?;
    let plans = planned_loops(&trial, opts, objects, &BTreeSet::new(), false);
    let planned: BTreeSet<BlockId> = (plans.iter().map(|p| p.header))
        .filter(|h| changed.contains(h))
        .collect();
    if planned.len() == changed.len() {
        return Some(trial);
    }
    pointers::counted(func, (!planned.is_empty()).then_some(&planned)?.into()).map(|c| c.0)
}

/// Values, each shifted by an amount and maybe negated.
type Terms = Vec<(ValueId, u8, bool)>;

/// The part of an address that no iteration changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct BaseExpr {
    terms: Terms,
    /// With it, the address steps from the first iteration on, not from the
    /// start of the index.
    word: Option<Word>,
}

/// A word that rises with the index, extended and then shifted, as the first
/// iteration computes it: `sum + disp` and the start of the index, modulo 2^32.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Word {
    value: ValueId,
    shift: u8,
    sum: Terms,
    disp: i64,
}

impl BaseExpr {
    fn single(v: ValueId) -> Self {
        Self {
            terms: vec![(v, 0, false)],
            word: None,
        }
    }

    fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    fn canonical_key(&self) -> BaseKey {
        let mut key = self.clone();
        key.terms.sort_unstable();
        key
    }

    /// The one value that this is, if it is one.
    fn as_value(&self) -> Option<ValueId> {
        match (self.terms.as_slice(), &self.word) {
            (&[(v, 0, false)], None) => Some(v),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
struct MemAccess {
    inst: ValueId,
    block: BlockId,
    is_store: bool,
    base: BaseExpr,
    disp: i64,
    align: u8,
    lane: VecLane,
    /// Whether the iterations load every other element.
    is_strided: bool,
    /// The condition of the arm that the access is in.
    guard: Option<Guard>,
}

fn shifted(terms: &Terms, by: u8) -> impl Iterator<Item = (ValueId, u8, bool)> + '_ {
    terms.iter().map(move |&(v, sh, neg)| (v, sh + by, neg))
}

impl MemAccess {
    /// The address less the index and the constants, with the sum that a word
    /// is of in its place.
    fn spelled_out(&self) -> Terms {
        let mut terms = self.base.terms.clone();
        if let Some(word) = &self.base.word {
            terms.extend(shifted(&word.sum, word.shift));
        }
        terms.sort_unstable();
        terms
    }

    /// How far `other` is ahead of this access in an iteration, if the two
    /// spell out alike. Where only one of two words has wrapped, they are
    /// 2^32 elements farther apart.
    fn distance_to(&self, other: &Self) -> i64 {
        let word = |a: &Self| a.base.word.as_ref().map_or(0, |w| w.disp);
        let elements = word(other).wrapping_sub(word(self)) as i32;
        let bytes = i64::from(elements) * i64::from(self.lane.bytes());
        bytes.wrapping_add(other.disp.wrapping_sub(self.disp))
    }
}

#[derive(Clone, Copy, Debug)]
enum ByteWidenSource {
    UnsignedVal(ValueId),
    CondCount {
        cond: ValueId,
        count_when_zero: bool,
    },
}

#[derive(Clone, Copy, Debug)]
enum ReductionKind {
    IntAssoc {
        op: RedOp,
        feed: ValueId,
        ext_kind: LoadKind,
        choice: Option<Choice>,
    },
    ByteWiden {
        src: ByteWidenSource,
        ext_kind: LoadKind,
    },
    /// The number of iterations where `cond` holds, in lanes as wide as those
    /// of its operands.
    Count {
        cond: ValueId,
        count_when_zero: bool,
        ext_kind: LoadKind,
    },
    OrderedFpFma {
        a: ValueId,
        b: ValueId,
        neg_product: bool,
    },
    OrderedFpAddSub {
        term: ValueId,
        is_sub: bool,
    },
}

#[derive(Clone, Copy, Debug)]
struct HeaderReduction {
    phi: ValueId,
    init: ValueId,
    back: ValueId,
    phi_kind: LoadKind,
}

/// A comparison of the lanes of two vectors, or of one with a constant.
#[derive(Clone, Copy, Debug)]
struct LaneCmp {
    lane: VecLane,
    plan: CmpMaskPlan,
    lhs: ValueId,
    rhs: ValueId,
    rhs_imm: Option<i64>,
}

type SplatConsts = BTreeSet<(VecLane, i64)>;
type Splats = BTreeSet<(ValueId, VecLane, u8)>;

impl LaneCmp {
    /// Hand the operands that are the same in each iteration to `note`.
    fn note_splats(
        &self,
        note: &impl Fn(ValueId, VecLane, u8, &mut SplatConsts, &mut Splats),
        bytes: u8,
        consts: &mut SplatConsts,
        splats: &mut Splats,
    ) {
        for u in [self.lhs, self.rhs] {
            note(u, self.lane, bytes, consts, splats);
        }
        consts.extend(self.rhs_imm.map(|imm| (self.lane, imm)));
    }
}

#[derive(Clone, Copy, Debug)]
struct PlannedReduction {
    phi: ValueId,
    init: ValueId,
    phi_kind: LoadKind,
    lane: VecLane,
    bytes: u8,
    kind: ReductionKind,
    int_vec_op: Option<CombinePlan>,
    byte_widen_plan: Option<ByteWidenAccPlan>,
    cond_cmp: Option<LaneCmp>,
    horiz_plan: Option<HorizIntRedPlan>,
}

#[derive(Clone, Debug)]
struct ScheduledOp {
    pc: ValueId,
    lane: VecLane,
    bytes: u8,
    op: VecOp,
}

#[derive(Clone, Debug)]
enum VecOp {
    IvStep,
    Load {
        mem_idx: usize,
    },
    /// Every other element, from two vectors of which the second ends at the
    /// last element that the scalar loop loads.
    LoadEven {
        mem_idx: usize,
        plan: EvenPlan,
    },
    Forward {
        src: ValueId,
    },
    Binary {
        plan: BinPlan,
        lhs: ValueId,
        rhs: ValueId,
    },
    Unary {
        plan: UnaryPlan,
        src: ValueId,
    },
    SignBiasShr {
        sar31_row: u32,
        shr_row: u32,
        shr_imm: u8,
        lhs: ValueId,
    },
    Simd {
        row: u32,
        imm: Option<u8>,
        vec_args: [ValueId; 3],
        n_vec: u8,
        scalar_arg: ValueId,
    },
    Convert {
        src_lane: VecLane,
        src_bytes: u8,
        plan: ConvertPlan,
        src: ValueId,
    },
    SelectCmp {
        cmp: LaneCmp,
        blend_plan: BlendPlan,
        v_true: ValueId,
        v_false: ValueId,
    },
    Store {
        mem_idx: usize,
        val: ValueId,
    },
    CondStore {
        mem_idx: usize,
        val: ValueId,
        cmp: LaneCmp,
        form: CondStoreForm,
    },
}

/// What a store on a condition does with the lanes that do not have it.
#[derive(Clone, Copy, Debug)]
enum CondStoreForm {
    /// They are stored as they were, which is `old`, or else loaded.
    Blend {
        plan: BlendPlan,
        old: Option<ValueId>,
    },
    /// They are not stored.
    Masked,
}

struct LoopPlan {
    pre: BlockId,
    header: BlockId,
    exit_block: BlockId,
    body_blocks: Vec<BlockId>,
    iv_phi: ValueId,
    init: ValueId,
    bound: BoundVal,
    is_unsigned: bool,
    const_trip: Option<u64>,
    limits: Vec<Limit>,
    lane: VecLane,
    bytes: u8,
    vf: u8,
    accesses: Vec<MemAccess>,
    /// The bytes between a store and the nearest other access of its object in
    /// one iteration.
    apart: i128,
    runtime_checks: Vec<(usize, usize)>,
    /// Stores that a check ahead of the loop has to find clear of a load.
    load_checks: Vec<(usize, FixedLoad)>,
    reductions: Vec<PlannedReduction>,
    // Dead recurrences need no vector state. Their scalar phis still
    // need an input on every new edge into the original header.
    dead_phis: Vec<(ValueId, ValueId)>,
    ops: Vec<ScheduledOp>,
}

/// A load in the body that reads the same bytes in each iteration.
#[derive(Clone, Copy, Debug)]
struct FixedLoad {
    block: BlockId,
    base: Base,
    disp: i64,
    bytes: u8,
}

#[derive(Clone, Copy, Debug)]
enum BoundVal {
    Countdown(countdown::Countdown),
    LowU32(ValueId),
    Value(ValueId),
    Const(i64),
    /// The first of the limits: the test in the header has one, not a count.
    Limit,
}

struct LoopCandidate {
    pre: BlockId,
    header: BlockId,
    exit_block: BlockId,
    body_blocks: Vec<BlockId>,
    iv_phi: ValueId,
    init: ValueId,
    bound: BoundVal,
    is_unsigned: bool,
    /// The number of iterations, unless a limit can end the loop earlier.
    const_trip: Option<u64>,
    limits: Vec<Limit>,
    header_reds: Vec<HeaderReduction>,
    forks: Forks,
}

impl LoopCandidate {
    fn contains_block(&self, b: BlockId) -> bool {
        b == self.header || self.body_blocks.contains(&b)
    }

    /// The instruction `v`, as a select if it is a phi where two arms meet.
    fn inst<'f>(&'f self, func: &'f FunctionSsa, v: ValueId) -> &'f Inst {
        self.forks.pick(v).unwrap_or(&func.insts[v as usize])
    }
}

fn is_f32_consistent(func: &FunctionSsa, v: ValueId, lane: VecLane) -> bool {
    let f32_tag = func.is_f32(v);
    match lane {
        VecLane::F32 => f32_tag,
        VecLane::F64 => !f32_tag,
        _ => true,
    }
}

fn find_best_loop(
    func: &FunctionSsa,
    opts: &Options,
    objects: &[(i64, i64)],
    skip_headers: &BTreeSet<BlockId>,
) -> Option<LoopPlan> {
    planned_loops(func, opts, objects, skip_headers, true).pop()
}

/// The headers of the loops this pass would vectorize in `func` as it is.
pub(crate) fn planned_headers(
    func: &FunctionSsa,
    opts: &Options,
    objects: &[(i64, i64)],
) -> BTreeSet<BlockId> {
    if opts.strict_align || func.blocks.len() < 3 || (opts.target.is_wasm() && !opts.wasm_simd128) {
        return BTreeSet::new();
    }
    let plans = planned_loops(func, opts, objects, &BTreeSet::new(), false);
    plans.iter().map(|p| p.header).collect()
}

/// The bodies, ascending, of the loops that this pass can take as far as
/// their blocks tell: innermost, of a few blocks, and without a call.
pub(crate) fn candidate_bodies(func: &FunctionSsa) -> Vec<Vec<BlockId>> {
    let loops = natural_loops(func);
    let headers: BTreeSet<BlockId> = loops.iter().map(|lp| lp.header).collect();
    let calls = |b: BlockId| {
        let mut insts = func.blocks[b as usize].inst_range.clone();
        insts.any(|v| func.insts[v as usize].call_operands().is_some())
    };
    let fits = |b: BlockId, header: BlockId| (b == header || !headers.contains(&b)) && !calls(b);
    (loops.iter())
        .filter(|lp| lp.body.len() <= MAX_BODY_BLOCKS + 1)
        .filter(|lp| lp.body.iter().all(|&b| fits(b, lp.header)))
        .map(|lp| lp.body.clone())
        .collect()
}

/// The plans of the innermost loops outside `skip_headers`, the first only
/// when `first`.
fn planned_loops(
    func: &FunctionSsa,
    opts: &Options,
    objects: &[(i64, i64)],
    skip_headers: &BTreeSet<BlockId>,
    first: bool,
) -> Vec<LoopPlan> {
    let mut out = Vec::new();
    let loops = natural_loops(func);
    if loops.is_empty() {
        return out;
    }
    let idom = dominators(func);
    let preds = SuccGraph::current(func).preds();
    let dom = DomOrder::build(&idom);
    let holder = build_inst_holders(func);
    let mut read = None;

    let mut header = vec![false; func.blocks.len()];
    for lp in loops.iter() {
        header[lp.header as usize] = true;
    }
    for lp in loops.iter() {
        if skip_headers.contains(&lp.header) {
            continue;
        }
        let is_innermost = lp
            .body
            .iter()
            .all(|&b| b == lp.header || !header[b as usize]);
        if !is_innermost {
            continue;
        }
        let Some(cand) =
            analyze_loop_shape(func, lp.header, &lp.body, &preds, &idom, &dom, &holder)
        else {
            continue;
        };
        let (readers, alias) =
            read.get_or_insert_with(|| (Readers::of_function(func), Alias::new(func, objects)));
        if let Some(plan) = plan_loop(func, opts, &cand, &idom, &dom, &holder, readers, alias) {
            out.push(plan);
            if first {
                break;
            }
        }
    }
    out
}

fn build_inst_holders(func: &FunctionSsa) -> Vec<BlockId> {
    let mut holder = vec![NO_BLOCK; func.insts.len()];
    for (b, blk) in func.blocks.iter().enumerate() {
        for pc in blk.inst_range.clone() {
            holder[pc as usize] = b as BlockId;
        }
    }
    holder
}

/// What reads each value, in the order of the code: the instructions with an
/// effect or a reader of their own, and terminators, which are `NO_VALUE` here.
struct Readers {
    start: Vec<u32>,
    by: Vec<(BlockId, ValueId)>,
    /// How much of each value is read, once a loop needs to know.
    bytes: OnceCell<BytesRead>,
}

impl Readers {
    fn of_function(func: &FunctionSsa) -> Self {
        let n = func.insts.len();
        let counts = operands::compute_use_counts(func);
        let mut reads: Vec<(ValueId, (BlockId, ValueId))> = Vec::new();
        for (b, block) in func.blocks.iter().enumerate() {
            let b = b as BlockId;
            for pc in block.inst_range.clone() {
                if operands::reads_operands(func, &counts, pc as usize) {
                    func.insts[pc as usize].for_each_operand(|v| reads.push((v, (b, pc))));
                }
            }
            (block.terminator).for_each_operand(|v| reads.push((v, (b, NO_VALUE))));
        }
        reads.retain(|&(v, _)| (v as usize) < n);
        let mut start = vec![0u32; n + 1];
        for &(v, _) in &reads {
            start[v as usize + 1] += 1;
        }
        for v in 0..n {
            start[v + 1] += start[v];
        }
        let mut next = start.clone();
        let mut by = vec![(0, NO_VALUE); reads.len()];
        for (v, reader) in reads {
            by[next[v as usize] as usize] = reader;
            next[v as usize] += 1;
        }
        let bytes = OnceCell::new();
        Readers { start, by, bytes }
    }

    fn of(&self, v: ValueId) -> &[(BlockId, ValueId)] {
        let v = v as usize;
        &self.by[self.start[v] as usize..self.start[v + 1] as usize]
    }
}

fn is_available_at_pre(
    v: ValueId,
    pre: BlockId,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> bool {
    let b = holder.get(v as usize).copied().unwrap_or(NO_BLOCK);
    b != NO_BLOCK && idom[b as usize] != NO_BLOCK && dom.dominates(b, pre, idom)
}

fn analyze_loop_shape(
    func: &FunctionSsa,
    header: BlockId,
    body: &[BlockId],
    preds: &Preds,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> Option<LoopCandidate> {
    if body.len() > MAX_BODY_BLOCKS + 1 {
        return None;
    }
    let (mut cand, enter, latch) =
        analyze_loop_header(func, header, body, preds, idom, dom, holder)?;
    let in_loop = |b: BlockId| body.binary_search(&b).is_ok();
    let is_inside = |b: BlockId| b != header && in_loop(b);
    let body_blocks = &mut cand.body_blocks;
    let mut cur = enter;
    let mut prev = vec![header];
    while cur != header {
        if !in_loop(cur)
            || cur == 0
            || body_blocks.contains(&cur)
            || body_blocks.len() >= MAX_BODY_BLOCKS
        {
            return None;
        }
        let entries = &preds[cur as usize];
        if entries.len() != prev.len() || prev.iter().any(|b| !entries.contains(b)) {
            return None;
        }
        body_blocks.push(cur);
        if let Some((arms, join, ends)) = cand.forks.add(func, preds, cur, &is_inside) {
            body_blocks.extend(arms);
            prev = ends.to_vec();
            cur = join;
            continue;
        }
        let next = match func.blocks[cur as usize].terminator {
            Terminator::Jmp(t) => t,
            ref term if matches!(cand.bound, BoundVal::Countdown(_)) => {
                countdown::checked_successor(func, term, cand.iv_phi, cand.init, cand.const_trip?)?
            }
            ref term => {
                let is_ahead = |v| is_available_at_pre(v, cand.pre, idom, dom, holder);
                let is_available = |v| is_pure_down_to(func, v, &is_ahead);
                let (next, limit) =
                    limits::recognize(func, term, cand.iv_phi, &in_loop, &is_available)?;
                cand.limits.push(limit);
                cand.const_trip = None;
                next
            }
        };
        prev = vec![cur];
        cur = next;
    }
    if prev != [latch] || body_blocks.len() + 1 != body.len() {
        return None;
    }

    Some(cand)
}

// Match the loop controls independently of the path from entry to latch.
// The caller checks that path and, for an inner loop, records its blocks.
fn analyze_loop_header(
    func: &FunctionSsa,
    header: BlockId,
    body: &[BlockId],
    preds: &Preds,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> Option<(LoopCandidate, BlockId, BlockId)> {
    if header == 0 || body.len() < 2 || body.iter().any(|b| func.computed_goto_targets.contains(b))
    {
        return None;
    }
    let in_loop = |b: BlockId| body.binary_search(&b).is_ok();

    let (cond, target, fall, is_bz) = match func.blocks[header as usize].terminator {
        Terminator::Bz {
            cond,
            target,
            fall_through,
        } => (cond, target, fall_through, true),
        Terminator::Bnz {
            cond,
            target,
            fall_through,
        } => (cond, target, fall_through, false),
        _ => return None,
    };
    let (enter, exit_block) = match (in_loop(target), in_loop(fall)) {
        (true, false) => (target, fall),
        (false, true) => (fall, target),
        _ => return None,
    };
    let continues_on_nonzero = if is_bz {
        enter == fall
    } else {
        enter == target
    };

    let (latch, pre) = match preds[header as usize][..] {
        [a, b] if in_loop(a) && !in_loop(b) => (a, b),
        [a, b] if in_loop(b) && !in_loop(a) => (b, a),
        _ => return None,
    };
    if idom[pre as usize] == NO_BLOCK {
        return None;
    }
    if !matches!(
        func.blocks[pre as usize].terminator,
        Terminator::Jmp(h) if h == header
    ) {
        return None;
    }

    let mut all_phis: Vec<(ValueId, ValueId, ValueId, LoadKind)> = Vec::new();
    for pc in func.blocks[header as usize].inst_range.clone() {
        match &func.insts[pc as usize] {
            Inst::Phi { incoming, kind } => {
                if incoming.len() != 2 || kind.is_sve() {
                    return None;
                }
                let (mut init, mut back) = (None, None);
                for &(pb, v) in incoming {
                    if pb == pre {
                        init = Some(v);
                    } else if pb == latch {
                        back = Some(v);
                    } else {
                        return None;
                    }
                }
                let (init, back) = (init?, back?);
                if init == NO_VALUE || back == NO_VALUE {
                    return None;
                }
                if !is_available_at_pre(init, pre, idom, dom, holder) {
                    return None;
                }
                all_phis.push((pc, init, back, *kind));
            }
            Inst::Imm(_)
            | Inst::Undef
            | Inst::LocalAddr(_)
            | Inst::ImmData(_)
            | Inst::LifetimeEnd(_)
            | Inst::Copy { .. }
            | Inst::Extend { .. } => {}
            Inst::Binop { op, .. } | Inst::BinopI { op, .. }
                if !is_divmod_op(*op) && !crate::badc_codegen::ir::is_fp_arith_op(*op) => {}
            _ => return None,
        }
    }
    if all_phis.is_empty() || all_phis.len() > MAX_REDUCTIONS + 1 {
        return None;
    }

    let mut matched_iv = None;
    for (idx, &(phi, init, back, kind)) in all_phis.iter().enumerate() {
        if kind != LoadKind::I64 {
            continue;
        }
        let Some(step_width) = match_iv_plus_one(func, back, phi) else {
            continue;
        };
        if let Some((bound, is_unsigned)) = match_header_bound(
            func,
            cond,
            continues_on_nonzero,
            phi,
            init,
            step_width,
            pre,
            idom,
            dom,
            holder,
        ) {
            matched_iv = Some((idx, phi, init, bound, is_unsigned));
            break;
        }
    }
    let counted =
        matched_iv.or_else(|| countdown::recognize(func, cond, continues_on_nonzero, &all_phis));
    // Without a count, the test in the header still ends the iterations that
    // pass it.
    let by_limit = |(idx, &(phi, init, back, kind)): (usize, &(ValueId, ValueId, ValueId, _))| {
        let is_ahead = |v| is_available_at_pre(v, pre, idom, dom, holder);
        let is_available = |v| is_pure_down_to(func, v, &is_ahead);
        if kind != LoadKind::I64 || match_iv_plus_one(func, back, phi) != Some(StepWidth::I64) {
            return None;
        }
        let term = &func.blocks[header as usize].terminator;
        let (_, limit) = limits::recognize(func, term, phi, &in_loop, &is_available)?;
        Some(((idx, phi, init, BoundVal::Limit, true), Some(limit)))
    };
    let ((iv_idx, iv_phi, init, bound, is_unsigned), limit) = match counted {
        Some(iv) => (iv, None),
        None => all_phis.iter().enumerate().find_map(by_limit)?,
    };
    let mut header_reds = Vec::with_capacity(all_phis.len() - 1);
    for (idx, &(phi, r_init, r_back, phi_kind)) in all_phis.iter().enumerate() {
        if idx != iv_idx && !matches!(bound, BoundVal::Countdown(c) if phi == c.phi) {
            header_reds.push(HeaderReduction {
                phi,
                init: r_init,
                back: r_back,
                phi_kind,
            });
        }
    }

    let const_trip = const_trip_count(func, init, bound, is_unsigned);
    Some((
        LoopCandidate {
            pre,
            header,
            exit_block,
            body_blocks: Vec::new(),
            iv_phi,
            init,
            bound,
            is_unsigned,
            const_trip,
            limits: limit.into_iter().collect(),
            header_reds,
            forks: Forks::default(),
        },
        enter,
        latch,
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepWidth {
    I64,
    I32Nsw,
    U32,
}

fn strip_copy_nsw(func: &FunctionSsa, mut v: ValueId) -> ValueId {
    for _ in 0..4 {
        match func.insts.get(v as usize) {
            Some(&Inst::Copy {
                value,
                is_fp: false,
            })
            | Some(&Inst::Extend {
                value,
                kind: LoadKind::I32,
                nsw: true,
            }) => v = value,
            _ => break,
        }
    }
    v
}

fn match_iv_plus_one(func: &FunctionSsa, back: ValueId, iv_phi: ValueId) -> Option<StepWidth> {
    match *func.insts.get(back as usize)? {
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm: 1,
        } if strip_copy_nsw(func, lhs) == iv_phi => Some(StepWidth::I64),
        Inst::Extend {
            value,
            kind: LoadKind::I32,
            nsw: true,
        } => match *func.insts.get(value as usize)? {
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm: 1,
            } if strip_copy_nsw(func, lhs) == iv_phi => Some(StepWidth::I32Nsw),
            _ => None,
        },
        Inst::Extend {
            value,
            kind: LoadKind::U32,
            ..
        } => match *func.insts.get(value as usize)? {
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm: 1,
            } => {
                let base = match func.insts.get(lhs as usize) {
                    Some(&Inst::Extend {
                        value: inner,
                        kind: LoadKind::U32,
                        ..
                    }) => inner,
                    _ => lhs,
                };
                (strip_copy_nsw(func, base) == iv_phi).then_some(StepWidth::U32)
            }
            _ => None,
        },
        _ => None,
    }
}

fn value_load_kind(inst: &Inst) -> Option<LoadKind> {
    match *inst {
        Inst::Extend { kind, .. }
        | Inst::Load { kind, .. }
        | Inst::LoadIndexed { kind, .. }
        | Inst::LoadLocal { kind, .. }
        | Inst::ParamRef { kind, .. } => Some(kind),
        _ => None,
    }
}

fn fits_i32(func: &FunctionSsa, v: ValueId) -> bool {
    match func.insts.get(v as usize) {
        Some(&Inst::Imm(c)) => i32::try_from(c).is_ok(),
        Some(inst) => matches!(
            value_load_kind(inst),
            Some(LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8)
        ),
        None => false,
    }
}

fn bound_fits_i32(func: &FunctionSsa, bound: BoundVal) -> bool {
    match bound {
        BoundVal::Countdown(_) => true,
        BoundVal::Const(c) => i32::try_from(c).is_ok(),
        BoundVal::Value(bv) => fits_i32(func, bv),
        BoundVal::LowU32(_) | BoundVal::Limit => false,
    }
}

fn fits_u32(func: &FunctionSsa, v: ValueId) -> bool {
    match func.insts.get(v as usize) {
        Some(&Inst::Imm(c)) => (0..=i64::from(u32::MAX)).contains(&c),
        Some(inst) => matches!(
            value_load_kind(inst),
            Some(LoadKind::U32 | LoadKind::U16 | LoadKind::U8)
        ),
        None => false,
    }
}

fn bound_fits_u32(func: &FunctionSsa, bound: BoundVal) -> bool {
    match bound {
        BoundVal::Countdown(_) => true,
        BoundVal::Const(c) => (0..=i64::from(u32::MAX)).contains(&c),
        BoundVal::Value(bv) => fits_u32(func, bv),
        BoundVal::LowU32(_) => true,
        BoundVal::Limit => false,
    }
}

fn peel_bool_cond(func: &FunctionSsa, mut cond: ValueId) -> Option<(ValueId, bool)> {
    let mut inverted = false;
    for _ in 0..4 {
        match *func.insts.get(cond as usize)? {
            Inst::BinopI {
                op: BinOp::Eq,
                lhs,
                rhs_imm: 0,
            } => {
                inverted = !inverted;
                cond = lhs;
            }
            Inst::BinopI {
                op: BinOp::Ne,
                lhs,
                rhs_imm: 0,
            }
            | Inst::Copy {
                value: lhs,
                is_fp: false,
            } => {
                cond = lhs;
            }
            _ => break,
        }
    }
    Some((cond, inverted))
}

fn invert_int_cmp(op: BinOp) -> Option<BinOp> {
    Some(match op {
        BinOp::Eq => BinOp::Ne,
        BinOp::Ne => BinOp::Eq,
        BinOp::Lt => BinOp::Ge,
        BinOp::Ge => BinOp::Lt,
        BinOp::Le => BinOp::Gt,
        BinOp::Gt => BinOp::Le,
        BinOp::Ult => BinOp::Uge,
        BinOp::Uge => BinOp::Ult,
        BinOp::Ule => BinOp::Ugt,
        BinOp::Ugt => BinOp::Ule,
        _ => return None,
    })
}

fn swap_int_cmp(op: BinOp) -> Option<BinOp> {
    Some(match op {
        BinOp::Eq => BinOp::Eq,
        BinOp::Ne => BinOp::Ne,
        BinOp::Lt => BinOp::Gt,
        BinOp::Gt => BinOp::Lt,
        BinOp::Le => BinOp::Ge,
        BinOp::Ge => BinOp::Le,
        BinOp::Ult => BinOp::Ugt,
        BinOp::Ugt => BinOp::Ult,
        BinOp::Ule => BinOp::Uge,
        BinOp::Uge => BinOp::Ule,
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn match_header_bound(
    func: &FunctionSsa,
    raw_cond: ValueId,
    truthy_continues: bool,
    iv_phi: ValueId,
    init: ValueId,
    step_width: StepWidth,
    pre: BlockId,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> Option<(BoundVal, bool)> {
    let (cond, inverted) = peel_bool_cond(func, raw_cond)?;
    let truthy_continues = truthy_continues ^ inverted;
    let cmp_is_32 = is_cmp32(&func.cmp32, cond);

    let (raw_op, iv_side, mut bound) = match *func.insts.get(cond as usize)? {
        Inst::BinopI { op, lhs, rhs_imm } => (op, lhs, BoundVal::Const(rhs_imm)),
        Inst::Binop { op, lhs, rhs } => {
            if is_available_at_pre(rhs, pre, idom, dom, holder) {
                let b = match func.insts[rhs as usize] {
                    Inst::Imm(c) => BoundVal::Const(c),
                    _ => BoundVal::Value(rhs),
                };
                (op, lhs, b)
            } else if is_available_at_pre(lhs, pre, idom, dom, holder) {
                let b = match func.insts[lhs as usize] {
                    Inst::Imm(c) => BoundVal::Const(c),
                    _ => BoundVal::Value(lhs),
                };
                (swap_int_cmp(op)?, rhs, b)
            } else {
                return None;
            }
        }
        _ => return None,
    };

    let eff_op = if truthy_continues {
        raw_op
    } else {
        invert_int_cmp(raw_op)?
    };
    let is_unsigned = match eff_op {
        BinOp::Lt | BinOp::Le => false,
        BinOp::Ult | BinOp::Ule => true,
        BinOp::Ne => step_width != StepWidth::I32Nsw,
        _ => return None,
    };

    if cmp_is_32 {
        // The guard and byte count must read the same low word as the
        // scalar comparison. A strict upper bound excludes a wrapping step.
        bound = match bound {
            BoundVal::Const(c) if is_unsigned => BoundVal::Const(i64::from(c as u32)),
            BoundVal::Const(c) => BoundVal::Const(i64::from(c as i32)),
            BoundVal::Value(v) if eff_op == BinOp::Ult && !fits_u32(func, v) => BoundVal::LowU32(v),
            other => other,
        };
        let ok_32 = if is_unsigned {
            (step_width != StepWidth::I64 || eff_op != BinOp::Ne)
                && fits_u32(func, init)
                && bound_fits_u32(func, bound)
        } else {
            let step_ok = step_width == StepWidth::I32Nsw
                || (step_width == StepWidth::I64
                    && eff_op != BinOp::Ne
                    && strip_copy_nsw(func, iv_side) == iv_phi);
            step_ok && fits_i32(func, init) && bound_fits_i32(func, bound)
        };
        if !ok_32 {
            return None;
        }
    }

    let iv_side_ok = if strip_copy_nsw(func, iv_side) == iv_phi {
        match step_width {
            StepWidth::I64 | StepWidth::I32Nsw => true,
            StepWidth::U32 => fits_u32(func, init) && bound_fits_u32(func, bound),
        }
    } else {
        match func.insts.get(iv_side as usize) {
            Some(&Inst::Extend {
                value,
                kind: LoadKind::I32,
                ..
            }) if strip_copy_nsw(func, value) == iv_phi => {
                step_width == StepWidth::I32Nsw
                    && fits_i32(func, init)
                    && bound_fits_i32(func, bound)
            }
            Some(&Inst::Extend {
                value,
                kind: LoadKind::U32,
                ..
            }) if strip_copy_nsw(func, value) == iv_phi => {
                step_width != StepWidth::I64 && fits_u32(func, init) && bound_fits_u32(func, bound)
            }
            _ => false,
        }
    };
    if !iv_side_ok {
        return None;
    }

    match (eff_op, bound) {
        (BinOp::Lt | BinOp::Ult | BinOp::Ne, b) => Some((b, is_unsigned)),
        (BinOp::Le, BoundVal::Const(c)) => {
            let max_excl = if step_width == StepWidth::I32Nsw || cmp_is_32 {
                i64::from(i32::MAX)
            } else {
                i64::MAX
            };
            (c < max_excl).then(|| (BoundVal::Const(c + 1), false))
        }
        (BinOp::Ule, BoundVal::Const(c)) => {
            let max_excl = if step_width == StepWidth::U32 || cmp_is_32 {
                u64::from(u32::MAX)
            } else {
                u64::MAX
            };
            ((c as u64) < max_excl).then_some((BoundVal::Const(c.wrapping_add(1)), true))
        }
        _ => None,
    }
}

struct AffineAddr {
    base: BaseExpr,
    stride: i64,
    disp: i64,
}

impl AffineAddr {
    fn invariant(v: ValueId) -> Self {
        Self {
            base: BaseExpr::single(v),
            stride: 0,
            disp: 0,
        }
    }

    fn iv() -> Self {
        Self {
            base: BaseExpr::default(),
            stride: 1,
            disp: 0,
        }
    }

    /// `value`, the low word of `self`, extended.
    fn extended(mut self, value: ValueId) -> Self {
        let mut disp = self.disp;
        let mut sum = self.base.terms;
        if let Some(inner) = self.base.word.take() {
            disp = disp.wrapping_add(inner.disp << inner.shift);
            sum.extend(shifted(&inner.sum, inner.shift));
        }
        sum.sort_unstable();
        Self {
            base: BaseExpr {
                terms: Vec::new(),
                word: Some(Word {
                    value,
                    shift: 0,
                    sum,
                    disp,
                }),
            },
            stride: 1,
            disp: 0,
        }
    }

    fn const_disp(c: i64) -> Self {
        Self {
            base: BaseExpr::default(),
            stride: 0,
            disp: c,
        }
    }

    fn neg(mut self) -> Option<Self> {
        if self.base.word.is_some() {
            return None;
        }
        for (_, _, is_neg) in &mut self.base.terms {
            *is_neg = !*is_neg;
        }
        self.stride = self.stride.checked_neg()?;
        self.disp = self.disp.checked_neg()?;
        Some(self)
    }

    fn add(mut self, rhs: Self) -> Option<Self> {
        for (rv, rsh, rneg) in rhs.base.terms {
            if let Some(pos) = self
                .base
                .terms
                .iter()
                .position(|&(lv, lsh, lneg)| lv == rv && lsh == rsh && lneg != rneg)
            {
                self.base.terms.swap_remove(pos);
            } else {
                self.base.terms.push((rv, rsh, rneg));
            }
        }
        self.base.word = match (self.base.word, rhs.base.word) {
            (Some(_), Some(_)) => return None,
            (word, None) | (None, word) => word,
        };
        if self.base.terms.len() > 4 {
            return None;
        }
        self.stride = self.stride.checked_add(rhs.stride)?;
        self.disp = self.disp.checked_add(rhs.disp)?;
        Some(self)
    }

    fn scale_by_shift(mut self, shift: u8) -> Option<Self> {
        if shift > 3 {
            return None;
        }
        if shift == 0 {
            return Some(self);
        }
        let factor = 1i64 << shift;
        let terms = self.base.terms.iter_mut().map(|(_, sh, _)| sh);
        for sh in terms.chain(self.base.word.iter_mut().map(|w| &mut w.shift)) {
            *sh = sh.checked_add(shift)?;
            if *sh > 3 {
                return None;
            }
        }
        self.stride = self.stride.checked_mul(factor)?;
        self.disp = self.disp.checked_mul(factor)?;
        Some(self)
    }
}

impl LoopCandidate {
    // An extension can be ignored only if both endpoints fit `range`.
    fn index_fits(&self, func: &FunctionSsa, offset: i64, range: RangeInclusive<i64>) -> bool {
        let Inst::Imm(first) = func.insts[self.init as usize] else {
            return false;
        };
        let count = match (self.const_trip, self.bound) {
            (Some(n), _) => i64::try_from(n).ok(),
            (_, BoundVal::Countdown(c)) => Some(c.max_trip),
            _ => None,
        };
        let Some(n) = count.filter(|&n| n > 0) else {
            return false;
        };
        let Some(lo) = first.checked_add(offset) else {
            return false;
        };
        let hi = lo.checked_add(n - 1);
        range.contains(&lo) && hi.is_some_and(|hi| range.contains(&hi))
    }
}

#[allow(clippy::too_many_arguments)]
fn decompose_addr(
    func: &FunctionSsa,
    v: ValueId,
    cand: &LoopCandidate,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
    loop_inv: &BTreeSet<ValueId>,
    depth: u32,
) -> Option<AffineAddr> {
    if v == cand.iv_phi {
        return Some(AffineAddr::iv());
    }
    if is_available_at_pre(v, cand.pre, idom, dom, holder) {
        if let Inst::Imm(c) = func.insts[v as usize] {
            return Some(AffineAddr::const_disp(c));
        }
        return Some(AffineAddr::invariant(v));
    }
    if depth == 0 {
        return loop_inv.contains(&v).then(|| AffineAddr::invariant(v));
    }
    let sub = |x: ValueId| decompose_addr(func, x, cand, idom, dom, holder, loop_inv, depth - 1);
    let word_of = |x: ValueId| sub(x).filter(|a| a.stride == 1);
    const SIGNED: RangeInclusive<i64> = i32::MIN as i64..=i32::MAX as i64;
    const UNSIGNED: RangeInclusive<i64> = 0..=u32::MAX as i64;
    let is_index = |a: &AffineAddr, range| {
        a.base == BaseExpr::default() && cand.index_fits(func, a.disp, range)
    };
    // The test of the trip count needs the word of the first iteration.
    let extended = |a: AffineAddr| {
        let is_ahead = |x| x == cand.iv_phi || is_available_at_pre(x, cand.pre, idom, dom, holder);
        let counts_up = !matches!(cand.bound, BoundVal::Countdown(_));
        (counts_up && is_pure_down_to(func, v, &is_ahead)).then(|| a.extended(v))
    };
    let parsed = match *func.insts.get(v as usize)? {
        Inst::Imm(c) => Some(AffineAddr::const_disp(c)),
        Inst::ImmData(_) | Inst::LocalAddr(_) | Inst::ParamRef { .. } => {
            Some(AffineAddr::invariant(v))
        }
        Inst::Copy {
            value,
            is_fp: false,
        } => sub(value),
        Inst::Extend {
            value,
            kind: LoadKind::I32,
            nsw: true,
        } => sub(value),
        Inst::Extend {
            value,
            kind: LoadKind::I32,
            ..
        } => word_of(value).and_then(|a| match is_index(&a, SIGNED) {
            true => Some(a),
            false => extended(a),
        }),
        Inst::Extend {
            value,
            kind: LoadKind::U32,
            ..
        } if strip_copy_nsw(func, value) == cand.iv_phi
            && fits_u32(func, cand.init)
            && bound_fits_u32(func, cand.bound) =>
        {
            Some(AffineAddr::iv())
        }
        Inst::Extend {
            value,
            kind: LoadKind::U32,
            ..
        }
        | Inst::BinopI {
            op: BinOp::And,
            lhs: value,
            rhs_imm: 0xffff_ffff,
        } => word_of(value).and_then(|a| match is_index(&a, UNSIGNED) {
            true => Some(a),
            false => extended(a),
        }),
        Inst::BinopI { op, lhs, rhs_imm } => match op {
            BinOp::Add => {
                let mut a = sub(lhs)?;
                a.disp = a.disp.checked_add(rhs_imm)?;
                Some(a)
            }
            BinOp::Sub => {
                let mut a = sub(lhs)?;
                a.disp = a.disp.checked_sub(rhs_imm)?;
                Some(a)
            }
            BinOp::Shl if (0..=3).contains(&rhs_imm) => sub(lhs)?.scale_by_shift(rhs_imm as u8),
            BinOp::Mul => {
                let shift = match rhs_imm {
                    1 => 0,
                    2 => 1,
                    4 => 2,
                    8 => 3,
                    _ => return loop_inv.contains(&v).then(|| AffineAddr::invariant(v)),
                };
                sub(lhs)?.scale_by_shift(shift)
            }
            _ => None,
        },
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } => sub(lhs).and_then(|l| sub(rhs).and_then(|r| l.add(r))),
        Inst::Binop {
            op: BinOp::Sub,
            lhs,
            rhs,
        } => sub(lhs).and_then(|l| sub(rhs).and_then(|r| r.neg()).and_then(|nr| l.add(nr))),
        Inst::ShiftOp {
            op: op @ (BinOp::Add | BinOp::Sub),
            lhs,
            rhs,
            shift: BinOp::Shl,
            amount,
        } if amount <= 3 => sub(lhs).and_then(|l| {
            let mut r = sub(rhs)?.scale_by_shift(amount)?;
            if op == BinOp::Sub {
                r = r.neg()?;
            }
            l.add(r)
        }),
        _ => None,
    };
    parsed.or_else(|| loop_inv.contains(&v).then(|| AffineAddr::invariant(v)))
}

#[allow(clippy::too_many_arguments)]
fn extract_access(
    func: &FunctionSsa,
    pc: ValueId,
    block: BlockId,
    cand: &LoopCandidate,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
    loop_inv: &BTreeSet<ValueId>,
) -> Option<MemAccess> {
    let dec =
        |x: ValueId| decompose_addr(func, x, cand, idom, dom, holder, loop_inv, MAX_ADDR_DEPTH);
    let (is_store, lane, aff, raw_align, checked_val) = match *func.insts.get(pc as usize)? {
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            align,
            pc_rel: false,
        } => {
            let lane = VecLane::from_load_kind(kind)?;
            let mut aff = dec(addr)?;
            aff.disp = aff.disp.checked_add(i64::from(disp))?;
            (false, lane, aff, align, pc)
        }
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            volatile: false,
            align,
            pc_rel: false,
        } => {
            let lane = VecLane::from_store_kind(kind)?;
            let mut aff = dec(addr)?;
            aff.disp = aff.disp.checked_add(i64::from(disp))?;
            (true, lane, aff, align, value)
        }
        Inst::LoadIndexed {
            base,
            index,
            index_ext,
            scale,
            disp,
            kind,
            abs_base: false,
        } => {
            let lane = VecLane::from_load_kind(kind)?;
            if scale != lane.bytes() || matches!(index_ext, IndexExt::Uxtw) {
                return None;
            }
            let shift = scale.trailing_zeros() as u8;
            let mut aff = dec(base)?.add(dec(index)?.scale_by_shift(shift)?)?;
            aff.disp = aff.disp.checked_add(i64::from(disp))?;
            (false, lane, aff, 0, pc)
        }
        Inst::StoreIndexed {
            base,
            index,
            index_ext,
            scale,
            disp,
            value,
            kind,
            abs_base: false,
        } => {
            let lane = VecLane::from_store_kind(kind)?;
            if scale != lane.bytes() || matches!(index_ext, IndexExt::Uxtw) {
                return None;
            }
            let shift = scale.trailing_zeros() as u8;
            let mut aff = dec(base)?.add(dec(index)?.scale_by_shift(shift)?)?;
            aff.disp = aff.disp.checked_add(i64::from(disp))?;
            (true, lane, aff, 0, value)
        }
        _ => return None,
    };

    let guard = cand.forks.guard_of(block);
    let is_strided = aff.stride == 2 * i64::from(lane.bytes());
    if !is_f32_consistent(func, checked_val, lane)
        || (!is_strided && aff.stride != i64::from(lane.bytes()))
        || (is_strided && (is_store || guard.is_some() || aff.base.word.is_some()))
        || aff.base.is_empty()
    {
        return None;
    }
    let align = if raw_align == 0 {
        lane.bytes()
    } else {
        raw_align.min(lane.bytes())
    };
    Some(MemAccess {
        inst: pc,
        block,
        is_store,
        base: aff.base,
        disp: aff.disp,
        align,
        lane,
        is_strided,
        guard,
    })
}

fn stored_value(func: &FunctionSsa, store: ValueId) -> Option<ValueId> {
    match func.insts[store as usize] {
        Inst::Store { value, .. } | Inst::StoreIndexed { value, .. } => Some(value),
        _ => None,
    }
}

fn is_pure_body_helper(inst: &Inst) -> bool {
    matches!(
        inst,
        Inst::Imm(_)
            | Inst::Undef
            | Inst::ImmData(_)
            | Inst::LocalAddr(_)
            | Inst::ParamRef { .. }
            | Inst::Copy { .. }
            | Inst::Extend { .. }
            | Inst::FpCast { .. }
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::Select { .. }
            | Inst::Neg(_)
            | Inst::Fneg(_)
            | Inst::Fma { .. }
            | Inst::MulAdd { .. }
            | Inst::ShiftOp { .. }
            | Inst::LifetimeEnd(_)
    ) || match inst {
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => !is_divmod_op(*op),
        Inst::Intrinsic { kind, .. } => matches!(
            Intrinsic::from_i64(*kind),
            Some(Intrinsic::Sqrt | Intrinsic::Sqrtf | Intrinsic::Fabs | Intrinsic::Fabsf)
        ),
        _ => false,
    }
}

/// Whether `v` is computed without a read of memory from values that
/// `is_ahead` holds for.
fn is_pure_down_to(func: &FunctionSsa, v: ValueId, is_ahead: &dyn Fn(ValueId) -> bool) -> bool {
    let mut seen = BTreeSet::from([v]);
    let mut open = vec![v];
    while let Some(v) = open.pop() {
        if is_ahead(v) {
            continue;
        }
        let inst = &func.insts[v as usize];
        if matches!(inst, Inst::Undef) || !is_pure_body_helper(inst) {
            return false;
        }
        inst.for_each_operand(|op| {
            if op != NO_VALUE && seen.insert(op) {
                open.push(op);
            }
        });
    }
    true
}

fn compute_loop_invariants(
    func: &FunctionSsa,
    cand: &LoopCandidate,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> BTreeSet<ValueId> {
    let mut inv: BTreeSet<ValueId> = BTreeSet::new();
    for &b in &cand.body_blocks {
        for pc in func.blocks[b as usize].inst_range.clone() {
            let inst = &func.insts[pc as usize];
            if inst.is_lifetime_marker()
                || matches!(inst, Inst::Undef | Inst::Phi { .. })
                || !is_pure_body_helper(inst)
            {
                continue;
            }
            let mut all_inv = true;
            inst.for_each_operand(|op| {
                if op != NO_VALUE
                    && !is_available_at_pre(op, cand.pre, idom, dom, holder)
                    && !inv.contains(&op)
                {
                    all_inv = false;
                }
            });
            if all_inv {
                inv.insert(pc);
            }
        }
    }
    inv
}

fn const_trip_count(
    func: &FunctionSsa,
    init: ValueId,
    bound: BoundVal,
    is_unsigned: bool,
) -> Option<u64> {
    let Inst::Imm(a) = func.insts[init as usize] else {
        return None;
    };
    if let BoundVal::Countdown(c) = bound {
        return match func.insts[c.start as usize] {
            Inst::Imm(n) => u64::try_from(n).ok(),
            _ => None,
        };
    }
    let BoundVal::Const(b) = bound else {
        return None;
    };
    if is_unsigned {
        Some(if (a as u64) >= (b as u64) {
            0
        } else {
            (b as u64).wrapping_sub(a as u64)
        })
    } else {
        Some(if a >= b {
            0
        } else {
            (b as u64).wrapping_sub(a as u64)
        })
    }
}

fn peel_local_slot(func: &FunctionSsa, mut v: ValueId) -> Option<i64> {
    for _ in 0..6 {
        match *func.insts.get(v as usize)? {
            Inst::LocalAddr(off) => return Some(off),
            Inst::Copy {
                value,
                is_fp: false,
            }
            | Inst::BinopI {
                op: BinOp::Add | BinOp::Sub,
                lhs: value,
                ..
            } => v = value,
            Inst::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            } => {
                if let Some(off) = peel_local_slot(func, lhs) {
                    return Some(off);
                }
                v = rhs;
            }
            _ => return None,
        }
    }
    None
}

fn has_local_forwarding_hazard(
    func: &FunctionSsa,
    cand: &LoopCandidate,
    accesses: &[MemAccess],
) -> bool {
    if cand.const_trip.is_some() {
        return false;
    }
    let mut read_slots: BTreeSet<i64> = BTreeSet::new();
    let mut write_slots: BTreeSet<i64> = BTreeSet::new();
    for acc in accesses {
        if let Some(tv) = acc.base.as_value()
            && let Some(slot) = peel_local_slot(func, tv)
        {
            if acc.is_store {
                write_slots.insert(slot);
            } else {
                read_slots.insert(slot);
            }
        }
    }
    if read_slots.is_empty() && write_slots.is_empty() {
        return false;
    }
    for (b, blk) in func.blocks.iter().enumerate() {
        if cand.contains_block(b as BlockId) {
            continue;
        }
        for pc in blk.inst_range.clone() {
            match func.insts[pc as usize] {
                Inst::Load { addr, kind, .. }
                | Inst::LoadIndexed {
                    base: addr, kind, ..
                } if VecLane::from_load_kind(kind).is_some() => {
                    if let Some(s) = peel_local_slot(func, addr)
                        && write_slots.contains(&s)
                    {
                        return true;
                    }
                }
                Inst::Store { addr, kind, .. }
                | Inst::StoreIndexed {
                    base: addr, kind, ..
                } if VecLane::from_store_kind(kind).is_some() => {
                    if let Some(s) = peel_local_slot(func, addr)
                        && read_slots.contains(&s)
                    {
                        return true;
                    }
                }
                Inst::LoadLocal { off, kind, .. }
                    if VecLane::from_load_kind(kind).is_some() && write_slots.contains(&off) =>
                {
                    return true;
                }
                Inst::StoreLocal { off, kind, .. }
                    if VecLane::from_store_kind(kind).is_some() && read_slots.contains(&off) =>
                {
                    return true;
                }
                _ => {}
            }
        }
    }
    false
}
fn is_ignorable_dead_inst(func: &FunctionSsa, inst: &Inst) -> bool {
    func.is_pure(inst)
        || matches!(
            inst,
            Inst::Load {
                volatile: false,
                ..
            } | Inst::LoadIndexed { .. }
        )
}

fn analyze_reduction(
    func: &FunctionSsa,
    hr: &HeaderReduction,
    cand: &LoopCandidate,
    body_insts: &[ValueId],
    readers: &Readers,
    main_lane_hint: Option<VecLane>,
) -> Option<(VecLane, ReductionKind)> {
    let mut live_in_loop_users: Vec<ValueId> = Vec::new();
    for b in core::iter::once(cand.header).chain(cand.body_blocks.iter().copied()) {
        for pc in func.blocks[b as usize].inst_range.clone() {
            if pc == hr.phi {
                continue;
            }
            if readers.of(pc).is_empty() && is_ignorable_dead_inst(func, &func.insts[pc as usize]) {
                continue;
            }
            let mut reads = false;
            func.insts[pc as usize].for_each_operand(|op| {
                if op == hr.phi {
                    reads = true;
                }
            });
            if reads {
                live_in_loop_users.push(pc);
            }
        }
        let mut term_reads = false;
        func.blocks[b as usize].terminator.for_each_operand(|op| {
            if op == hr.phi {
                term_reads = true;
            }
        });
        if term_reads {
            return None;
        }
    }

    let mut core = hr.back;
    let mut back_ext: Option<LoadKind> = None;
    for _ in 0..3 {
        match *cand.inst(func, core) {
            Inst::Copy { value, .. } => core = value,
            Inst::Extend { value, kind, .. } if hr.phi_kind == LoadKind::I64 => {
                back_ext = Some(kind);
                core = value;
            }
            _ => break,
        }
    }

    if hr.phi_kind == LoadKind::I64
        && let Some(lane) = main_lane_hint
        && let back = (core, back_ext)
        && let Some(kind) = count::analyze(func, hr, cand, readers, back, &live_in_loop_users, lane)
    {
        return Some((lane, kind));
    }

    if hr.phi_kind == LoadKind::I64
        && let Some(lane) = main_lane_hint
        && matches!(cand.inst(func, core), Inst::Select { .. })
    {
        let back = (core, back_ext);
        return choice::analyze(func, hr, cand, readers, back, &live_in_loop_users, lane)
            .map(|kind| (lane, kind));
    }

    if live_in_loop_users.as_slice() != [core] {
        return None;
    }

    match hr.phi_kind {
        LoadKind::F64 | LoadKind::F32 => {
            let flane = if hr.phi_kind == LoadKind::F32 {
                VecLane::F32
            } else {
                VecLane::F64
            };
            if !is_f32_consistent(func, hr.init, flane) || !is_f32_consistent(func, core, flane) {
                return None;
            }
            match func.insts[core as usize] {
                Inst::Fma {
                    a,
                    b,
                    c,
                    neg_product,
                    neg_addend: false,
                } if c == hr.phi
                    && a != hr.phi
                    && b != hr.phi
                    && is_f32_consistent(func, a, flane)
                    && is_f32_consistent(func, b, flane) =>
                {
                    Some((flane, ReductionKind::OrderedFpFma { a, b, neg_product }))
                }
                Inst::Binop {
                    op: op @ (BinOp::Fadd | BinOp::Fsub),
                    lhs,
                    rhs,
                } => {
                    if lhs == hr.phi && rhs != hr.phi && is_f32_consistent(func, rhs, flane) {
                        Some((
                            flane,
                            ReductionKind::OrderedFpAddSub {
                                term: rhs,
                                is_sub: op == BinOp::Fsub,
                            },
                        ))
                    } else if op == BinOp::Fadd
                        && rhs == hr.phi
                        && lhs != hr.phi
                        && is_f32_consistent(func, lhs, flane)
                    {
                        Some((
                            flane,
                            ReductionKind::OrderedFpAddSub {
                                term: lhs,
                                is_sub: false,
                            },
                        ))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        LoadKind::I64 => {
            let Inst::Binop { op, lhs, rhs } = func.insts[core as usize] else {
                return None;
            };
            if !matches!(op, BinOp::Add | BinOp::And | BinOp::Or | BinOp::Xor) {
                return None;
            }
            let feed = if lhs == hr.phi && rhs != hr.phi {
                rhs
            } else if rhs == hr.phi && lhs != hr.phi {
                lhs
            } else {
                return None;
            };

            let target_lane = main_lane_hint.unwrap_or(VecLane::I64);
            if target_lane.is_float() {
                return None;
            }
            if target_lane == VecLane::I8
                && op == BinOp::Add
                && is_unsigned_at_lane(func, feed, VecLane::I8, cand)
                && !external_readers_truncate_to(func, hr.phi, cand, readers, 1)
            {
                return Some((
                    VecLane::I8,
                    ReductionKind::ByteWiden {
                        src: ByteWidenSource::UnsignedVal(feed),
                        ext_kind: back_ext.unwrap_or(LoadKind::I64),
                    },
                ));
            }
            let ext_kind = if target_lane == VecLane::I64 {
                LoadKind::I64
            } else {
                let want_w = target_lane.bytes();
                if let Some(k) = back_ext.filter(|k| k.bytes() == want_w) {
                    k
                } else if let Some(k) =
                    body_insts
                        .iter()
                        .find_map(|&pc| match func.insts[pc as usize] {
                            Inst::Extend {
                                value,
                                kind,
                                nsw: true,
                            } if value == core && kind.bytes() == want_w => Some(kind),
                            _ => None,
                        })
                {
                    k
                } else if external_readers_truncate_to(func, hr.phi, cand, readers, want_w) {
                    target_lane.load_kind()
                } else {
                    return None;
                }
            };
            let kind = ReductionKind::IntAssoc {
                op: RedOp::Binop(op),
                feed,
                ext_kind,
                choice: None,
            };
            Some((target_lane, kind))
        }
        _ => None,
    }
}

/// Whether what reads `phi` outside of the loop reads its low `bytes` alone.
fn external_readers_truncate_to(
    func: &FunctionSsa,
    phi: ValueId,
    cand: &LoopCandidate,
    readers: &Readers,
    bytes: u8,
) -> bool {
    let max_mask = u64::MAX >> (64 - 8 * u32::from(bytes));
    let truncates = |reader: ValueId| match func.insts[reader as usize] {
        Inst::Extend { value, kind, .. } => value == phi && kind.bytes() <= bytes,
        Inst::BinopI {
            op: BinOp::And,
            lhs,
            rhs_imm,
        } => lhs == phi && rhs_imm >= 0 && (rhs_imm as u64) <= max_mask,
        Inst::Store {
            value, kind, addr, ..
        } => value == phi && addr != phi && kind.bytes() <= bytes,
        Inst::StoreLocal { value, kind, .. } => value == phi && kind.bytes() <= bytes,
        Inst::StoreIndexed {
            value,
            kind,
            base,
            index,
            ..
        } => value == phi && base != phi && index != phi && kind.bytes() <= bytes,
        _ => false,
    };
    let mut outside = (readers.of(phi).iter()).filter(|(b, _)| !cand.contains_block(*b));
    // One that goes on with the value, such as the sum of another loop, needs no
    // more of it than is read of its own.
    let takes_low = |reader| {
        let read = readers.bytes.get_or_init(|| BytesRead::of_function(func));
        read.takes_low(func, reader, bytes)
    };
    outside.all(|&(b, reader)| match func.blocks[b as usize].terminator {
        _ if reader != NO_VALUE => truncates(reader) || takes_low(reader),
        Terminator::Return(_) => func.ret_low_word && bytes == 4,
        _ => false,
    })
}

#[allow(clippy::too_many_arguments)]
fn plan_loop(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
    readers: &Readers,
    alias: &mut Alias<'_>,
) -> Option<LoopPlan> {
    let mut loop_inv = compute_loop_invariants(func, cand, idom, dom, holder);

    let mut accesses: Vec<MemAccess> = Vec::new();
    let mut mem_by_inst: BTreeMap<ValueId, usize> = BTreeMap::new();
    let mut body_insts: Vec<ValueId> = Vec::new();
    let mut fixed_loads: Vec<FixedLoad> = Vec::new();
    let mut mem_lane_opt: Option<VecLane> = None;
    let mut n_stores = 0usize;

    // The scalar loop that limits keep computes what they leave the loop with.
    let is_left = |v| (readers.of(v).iter()).any(|&(b, _)| !cand.contains_block(b));
    for &b in &cand.body_blocks {
        for pc in func.blocks[b as usize].inst_range.clone() {
            if cand.limits.is_empty() && is_left(pc) {
                return None;
            }
            let inst = &func.insts[pc as usize];
            if inst.is_lifetime_marker()
                || matches!(inst, Inst::Undef)
                || (readers.of(pc).is_empty() && is_ignorable_dead_inst(func, inst))
            {
                continue;
            }
            if cand.forks.pick(pc).is_some() {
                body_insts.push(pc);
                continue;
            }
            if let Some(acc) = extract_access(func, pc, b, cand, idom, dom, holder, &loop_inv) {
                if let Some(l) = mem_lane_opt {
                    if l.bytes() != acc.lane.bytes() {
                        return None;
                    }
                } else {
                    mem_lane_opt = Some(acc.lane);
                }
                if acc.is_store {
                    n_stores += 1;
                }
                let idx = accesses.len();
                accesses.push(acc);
                mem_by_inst.insert(pc, idx);
                body_insts.push(pc);
                continue;
            }
            let fixed = match *inst {
                Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    pc_rel: false,
                    ..
                } if cand.forks.guard_of(b).is_none()
                    && (loop_inv.contains(&addr)
                        || is_available_at_pre(addr, cand.pre, idom, dom, holder)) =>
                {
                    Some((Base::Address(addr), disp, kind))
                }
                Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                } => Some((Base::Slot(off), disp, kind)),
                _ => None,
            };
            if let Some((base, disp, kind)) = fixed
                && VecLane::from_load_kind(kind).is_some()
            {
                fixed_loads.push(FixedLoad {
                    block: b,
                    base,
                    disp: i64::from(disp),
                    bytes: kind.bytes(),
                });
                loop_inv.insert(pc);
                continue;
            }
            if !is_pure_body_helper(inst) {
                return None;
            }
            let mut all_inv = true;
            inst.for_each_operand(|op| {
                if op != NO_VALUE
                    && !loop_inv.contains(&op)
                    && !is_available_at_pre(op, cand.pre, idom, dom, holder)
                {
                    all_inv = false;
                }
            });
            if all_inv {
                loop_inv.insert(pc);
            }
            body_insts.push(pc);
        }
    }

    if !forks::loads_are_safe(&accesses) {
        return None;
    }

    // The loads read once, ahead of the vector loop, if no store of the loop
    // writes what they read.
    let mut load_checks: Vec<(usize, FixedLoad)> = Vec::new();
    for &load in &fixed_loads {
        for (i, st) in accesses.iter().enumerate().filter(|(_, a)| a.is_store) {
            let rel = match st.base.as_value() {
                Some(sb) => alias.sweep_rel(
                    func,
                    (load.base, load.disp, load.block, false),
                    (Base::Address(sb), st.disp, st.block, true),
                ),
                None => SweepRel::Unknown,
            };
            match rel {
                SweepRel::Disjoint => {}
                SweepRel::Unknown => load_checks.push((i, load)),
                SweepRel::SameObjectDiff(_) => return None,
            }
        }
    }
    if load_checks.len() > MAX_RUNTIME_CHECKS {
        return None;
    }

    let mut parsed_reds: Vec<(HeaderReduction, VecLane, ReductionKind)> =
        Vec::with_capacity(cand.header_reds.len());
    let mut red_lane_opt = mem_lane_opt;
    let mut dead_phis = Vec::new();
    for hr in &cand.header_reds {
        if readers.of(hr.phi).is_empty() {
            dead_phis.push((hr.phi, hr.init));
            continue;
        }
        let (rlane, rkind) = analyze_reduction(func, hr, cand, &body_insts, readers, red_lane_opt)?;
        if let Some(existing) = red_lane_opt {
            if existing != rlane {
                return None;
            }
        } else {
            red_lane_opt = Some(rlane);
        }
        parsed_reds.push((*hr, rlane, rkind));
    }

    let lane = red_lane_opt?;
    if (n_stores == 0 && parsed_reds.is_empty())
        || has_local_forwarding_hazard(func, cand, &accesses)
    {
        return None;
    }

    let base_keys: Vec<BaseKey> = accesses.iter().map(|a| a.base.canonical_key()).collect();
    let words: BTreeSet<ValueId> = (accesses.iter())
        .filter_map(|a| a.base.word.as_ref().map(|w| w.value))
        .collect();
    let mut limits = cand.limits.clone();
    limits.extend(words.iter().map(|&v| Limit::of_word(func, v)));
    for &bytes in slp_widths(opts.target, opts.x86_features, lane) {
        let vf = bytes / lane.bytes();
        if vf < 2 || vec_load_kind(bytes).is_none() || vec_store_kind(bytes).is_none() {
            continue;
        }
        if let Some(ct) = cand.const_trip
            && ct < u64::from(vf) * 2
        {
            continue;
        }
        let Some((runtime_checks, apart)) =
            check_memory_deps(func, &accesses, &base_keys, bytes, alias)
        else {
            continue;
        };

        let mut planned_reds: Vec<PlannedReduction> = Vec::with_capacity(parsed_reds.len());
        let mut reds_ok = true;
        for &(hr, rlane, rkind) in &parsed_reds {
            match rkind {
                ReductionKind::IntAssoc { op, .. } => {
                    let Some(int_vec_op) =
                        lower_combine(opts.target, opts.x86_features, rlane, bytes, op)
                    else {
                        reds_ok = false;
                        break;
                    };
                    let Some(horiz_plan) =
                        lower_horiz_int_reduce(opts.target, opts.x86_features, rlane, bytes, op)
                    else {
                        reds_ok = false;
                        break;
                    };
                    planned_reds.push(PlannedReduction {
                        phi: hr.phi,
                        init: hr.init,
                        phi_kind: hr.phi_kind,
                        lane: rlane,
                        bytes,
                        kind: rkind,
                        int_vec_op: Some(int_vec_op),
                        byte_widen_plan: None,
                        cond_cmp: None,
                        horiz_plan: Some(horiz_plan),
                    });
                }
                ReductionKind::ByteWiden { src, .. } => {
                    let Some(bw_plan) = lower_byte_widen_acc(opts.target, opts.x86_features, bytes)
                    else {
                        reds_ok = false;
                        break;
                    };
                    let Some(horiz_plan) = lower_horiz_int_reduce(
                        opts.target,
                        opts.x86_features,
                        VecLane::I64,
                        bytes,
                        RedOp::Binop(BinOp::Add),
                    ) else {
                        reds_ok = false;
                        break;
                    };
                    let cond_cmp = match src {
                        ByteWidenSource::UnsignedVal(_) => None,
                        ByteWidenSource::CondCount {
                            cond,
                            count_when_zero,
                        } => {
                            let cmp = parse_cmp_mask(
                                func,
                                opts,
                                cand,
                                cond,
                                count_when_zero,
                                VecLane::I8,
                                bytes,
                            );
                            if cmp.is_none() {
                                reds_ok = false;
                                break;
                            }
                            cmp
                        }
                    };
                    planned_reds.push(PlannedReduction {
                        phi: hr.phi,
                        init: hr.init,
                        phi_kind: hr.phi_kind,
                        lane: rlane,
                        bytes,
                        kind: rkind,
                        int_vec_op: None,
                        byte_widen_plan: Some(bw_plan),
                        cond_cmp,
                        horiz_plan: Some(horiz_plan),
                    });
                }
                ReductionKind::Count {
                    cond,
                    count_when_zero: inverts,
                    ..
                } => {
                    let (target, x86) = (opts.target, opts.x86_features);
                    let lane = rlane.int_of_same_width();
                    let cmp = parse_cmp_mask(func, opts, cand, cond, inverts, rlane, bytes);
                    let sub = lower_combine(target, x86, lane, bytes, RedOp::Binop(BinOp::Sub));
                    let add = RedOp::Binop(BinOp::Add);
                    let horiz_plan = lower_horiz_int_reduce(target, x86, lane, bytes, add);
                    if cmp.is_none() || sub.is_none() || horiz_plan.is_none() {
                        reds_ok = false;
                        break;
                    }
                    planned_reds.push(PlannedReduction {
                        phi: hr.phi,
                        init: hr.init,
                        phi_kind: hr.phi_kind,
                        lane,
                        bytes,
                        kind: rkind,
                        int_vec_op: sub,
                        byte_widen_plan: None,
                        cond_cmp: cmp,
                        horiz_plan,
                    });
                }
                ReductionKind::OrderedFpFma { .. } | ReductionKind::OrderedFpAddSub { .. } => {
                    planned_reds.push(PlannedReduction {
                        phi: hr.phi,
                        init: hr.init,
                        phi_kind: hr.phi_kind,
                        lane: rlane,
                        bytes,
                        kind: rkind,
                        int_vec_op: None,
                        byte_widen_plan: None,
                        cond_cmp: None,
                        horiz_plan: None,
                    });
                }
            }
        }
        if !reds_ok {
            continue;
        }

        if let Some(ops) = build_vec_ops(
            func,
            opts,
            cand,
            bytes,
            vf,
            &body_insts,
            &accesses,
            alias,
            &base_keys,
            &mem_by_inst,
            &planned_reds,
            runtime_checks.len() + load_checks.len() + words.len(),
            &loop_inv,
            idom,
            dom,
            holder,
        ) {
            return Some(LoopPlan {
                pre: cand.pre,
                header: cand.header,
                exit_block: cand.exit_block,
                body_blocks: cand.body_blocks.clone(),
                iv_phi: cand.iv_phi,
                init: cand.init,
                bound: cand.bound,
                is_unsigned: cand.is_unsigned,
                const_trip: cand.const_trip.filter(|_| limits.is_empty()),
                limits,
                lane,
                bytes,
                vf,
                accesses,
                apart,
                runtime_checks,
                load_checks,
                reductions: planned_reds,
                dead_phis,
                ops,
            });
        }
    }
    None
}

/// The pairs of accesses that a check ahead of the loop has to find apart, and
/// [`LoopPlan::apart`]; `None` where vectors of `bytes` would meet.
fn check_memory_deps(
    func: &FunctionSsa,
    accesses: &[MemAccess],
    base_keys: &[BaseKey],
    bytes: u8,
    alias: &mut Alias<'_>,
) -> Option<(Vec<(usize, usize)>, i128)> {
    let w_bytes = i128::from(bytes);
    let mut apart = i128::MAX;
    let spelled_out: Vec<Terms> = accesses.iter().map(MemAccess::spelled_out).collect();
    let mut checks: Vec<(usize, usize)> = Vec::new();
    let mut seen_base_pairs = BTreeSet::new();

    for i in 0..accesses.len() {
        for j in (i + 1)..accesses.len() {
            let a = &accesses[i];
            let b = &accesses[j];
            if !a.is_store && !b.is_store {
                continue;
            }
            let is_strided = a.is_strided || b.is_strided;
            if is_strided && spelled_out[i] == spelled_out[j] {
                return None;
            }
            if spelled_out[i] == spelled_out[j] {
                let d = i128::from(a.distance_to(b));
                if d == 0 {
                    continue;
                }
                if d.abs() < w_bytes {
                    return None;
                }
                apart = apart.min(d.abs());
                continue;
            }
            match sweep_bases_rel(func, a, b, alias) {
                SweepRel::Disjoint => continue,
                SweepRel::SameObjectDiff(_) if is_strided => return None,
                SweepRel::SameObjectDiff(d) => {
                    if d != 0 && d.abs() < w_bytes {
                        return None;
                    }
                    if d != 0 {
                        apart = apart.min(d.abs());
                    }
                    continue;
                }
                SweepRel::Unknown => {}
            }

            let (wi, oi) = if a.is_store { (i, j) } else { (j, i) };
            let span = |i: usize| {
                (
                    base_keys[i].clone(),
                    accesses[i].disp,
                    accesses[i].is_strided,
                )
            };
            let pair_key = (span(wi).min(span(oi)), span(wi).max(span(oi)));
            if seen_base_pairs.insert(pair_key) {
                if checks.len() >= MAX_RUNTIME_CHECKS {
                    return None;
                }
                checks.push((wi, oi));
            }
        }
    }
    Some((checks, apart))
}

fn sweep_bases_rel(
    func: &FunctionSsa,
    a: &MemAccess,
    b: &MemAccess,
    alias: &Alias<'_>,
) -> SweepRel {
    if let (Some(ba), Some(bb)) = (a.base.as_value(), b.base.as_value()) {
        return alias.sweep_rel(
            func,
            (Base::Address(ba), a.disp, a.block, a.is_store),
            (Base::Address(bb), b.disp, b.block, b.is_store),
        );
    }
    SweepRel::Unknown
}

fn is_invariant_scalar(
    func: &FunctionSsa,
    v: ValueId,
    pre: BlockId,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> bool {
    is_available_at_pre(v, pre, idom, dom, holder)
        || matches!(
            func.insts.get(v as usize),
            Some(Inst::Imm(_) | Inst::ImmData(_) | Inst::LocalAddr(_) | Inst::ParamRef { .. })
        )
}

fn is_signed_at_lane(func: &FunctionSsa, v: ValueId, lane: VecLane, cand: &LoopCandidate) -> bool {
    if lane == VecLane::I64 {
        return true;
    }
    let w = lane.bytes();
    if let Some(&Inst::Imm(c)) = func.insts.get(v as usize) {
        let shift = 64 - 8 * u32::from(w);
        return ((c << shift) >> shift) == c;
    }
    if v == cand.iv_phi && w == 4 {
        return fits_i32(func, cand.init) && bound_fits_i32(func, cand.bound);
    }
    match func.insts.get(v as usize).and_then(value_load_kind) {
        Some(LoadKind::I8) => w >= 1,
        Some(LoadKind::I16) => w >= 2,
        Some(LoadKind::I32) => w >= 4,
        Some(LoadKind::U8) => w >= 2,
        Some(LoadKind::U16) => w >= 4,
        _ => false,
    }
}

fn is_unsigned_at_lane(
    func: &FunctionSsa,
    v: ValueId,
    lane: VecLane,
    cand: &LoopCandidate,
) -> bool {
    if lane == VecLane::I64 {
        return true;
    }
    let w = lane.bytes();
    if let Some(&Inst::Imm(c)) = func.insts.get(v as usize) {
        let mask = u64::MAX >> (64 - 8 * u32::from(w));
        return c >= 0 && (c as u64) <= mask;
    }
    if v == cand.iv_phi && w == 4 {
        return fits_u32(func, cand.init) && bound_fits_u32(func, cand.bound);
    }
    match func.insts.get(v as usize).and_then(value_load_kind) {
        Some(LoadKind::U8) => w >= 1,
        Some(LoadKind::U16) => w >= 2,
        Some(LoadKind::U32) => w >= 4,
        _ => false,
    }
}

fn is_proven_i32(func: &FunctionSsa, v: ValueId, cand: &LoopCandidate) -> bool {
    if is_signed_at_lane(func, v, VecLane::I32, cand) {
        return true;
    }
    if let Some(&Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    }) = func.insts.get(v as usize)
    {
        // `divmod_const` signed division by `2^k`: `x + ((u64)x >> (64 - k))`
        // for `x: i32` (`k <= 30`, `64 - k >= 34`) never overflows signed `i32`.
        let check_bias = |x: ValueId, bias: ValueId| -> bool {
            is_signed_at_lane(func, x, VecLane::I32, cand)
                && matches!(
                    func.insts.get(bias as usize),
                    Some(&Inst::BinopI {
                        op: BinOp::Shru,
                        lhs: bx,
                        rhs_imm,
                    }) if bx == x && (34..=63).contains(&rhs_imm)
                )
        };
        if check_bias(lhs, rhs) || check_bias(rhs, lhs) {
            return true;
        }
    }
    false
}

fn matches_iv_step(func: &FunctionSsa, v: ValueId, lane: VecLane, cand: &LoopCandidate) -> bool {
    if lane.is_float() {
        return false;
    }
    if v == cand.iv_phi {
        return true;
    }
    matches!(
        func.insts.get(v as usize),
        Some(&Inst::Extend { value, kind, .. }) if value == cand.iv_phi && kind.bytes() >= lane.bytes()
    )
}

struct SelectParsed {
    cmp: LaneCmp,
    blend_plan: BlendPlan,
    v_true: ValueId,
    v_false: ValueId,
}

#[allow(clippy::too_many_arguments)]
fn parse_cmp_mask(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    cond: ValueId,
    invert_cond: bool,
    dst_lane: VecLane,
    dst_bytes: u8,
) -> Option<LaneCmp> {
    let (cur_c, peeled_inv) = peel_bool_cond(func, cond)?;
    let inverted = peeled_inv ^ invert_cond;

    let (mut cmp_op, lhs, rhs, rhs_imm) = match *func.insts.get(cur_c as usize)? {
        Inst::Binop { op, lhs, rhs } if is_fp_comparison_op(op) || is_int_comparison_op(op) => {
            (op, lhs, rhs, None)
        }
        Inst::BinopI { op, lhs, rhs_imm } if is_int_comparison_op(op) => {
            (op, lhs, NO_VALUE, Some(rhs_imm))
        }
        _ => (BinOp::Ne, cur_c, NO_VALUE, Some(0)),
    };
    let is_fp = is_fp_comparison_op(cmp_op);
    if inverted && !is_fp {
        cmp_op = invert_int_cmp(cmp_op)?;
    }

    let cmp_is_32 = is_cmp32(&func.cmp32, cur_c);
    let cmp_lane = if is_fp {
        let is_f32 = func.is_f32(lhs);
        if rhs != NO_VALUE && func.is_f32(rhs) != is_f32 {
            return None;
        }
        if is_f32 { VecLane::F32 } else { VecLane::F64 }
    } else {
        dst_lane.int_of_same_width()
    };

    if cmp_lane.bytes() != dst_lane.bytes() || (cmp_is_32 && cmp_lane.bytes() > 4) {
        return None;
    }

    let mut unsigned_narrow = false;
    if !cmp_lane.is_float() && cmp_lane.is_narrow_int() && !(cmp_is_32 && cmp_lane == VecLane::I32)
    {
        let shift = 64 - 8 * u32::from(cmp_lane.bytes());
        let mask = u64::MAX >> shift;
        let rhs_signed = match rhs_imm {
            Some(c) => ((c << shift) >> shift) == c,
            None => is_signed_at_lane(func, rhs, cmp_lane, cand),
        };
        let rhs_unsigned = match rhs_imm {
            Some(c) => c >= 0 && (c as u64) <= mask,
            None => is_unsigned_at_lane(func, rhs, cmp_lane, cand),
        };
        if is_signed_at_lane(func, lhs, cmp_lane, cand) && rhs_signed {
            unsigned_narrow = false;
        } else if is_unsigned_at_lane(func, lhs, cmp_lane, cand) && rhs_unsigned {
            unsigned_narrow = true;
        } else {
            return None;
        }
    }

    let mut plan = lower_cmp_mask(
        opts.target,
        opts.x86_features,
        cmp_lane,
        dst_bytes,
        cmp_op,
        unsigned_narrow,
    )?;
    if inverted && is_fp {
        plan = plan.complement();
    }
    Some(LaneCmp {
        lane: cmp_lane,
        plan,
        lhs,
        rhs,
        rhs_imm,
    })
}

#[allow(clippy::too_many_arguments)]
fn parse_select_cmp(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    cond: ValueId,
    mut v_true: ValueId,
    mut v_false: ValueId,
    dst_lane: VecLane,
    vf: u8,
) -> Option<SelectParsed> {
    if !is_f32_consistent(func, v_true, dst_lane) || !is_f32_consistent(func, v_false, dst_lane) {
        return None;
    }
    let dst_bytes = (vf * dst_lane.bytes()).max(16);
    let blend_plan = lower_blend(opts.target, opts.x86_features, dst_lane, dst_bytes)?;
    let (cur_c, inverted) = peel_bool_cond(func, cond)?;
    if inverted {
        core::mem::swap(&mut v_true, &mut v_false);
    }
    let cmp = parse_cmp_mask(func, opts, cand, cur_c, false, dst_lane, dst_bytes)?;
    Some(SelectParsed {
        cmp,
        blend_plan,
        v_true,
        v_false,
    })
}

/// The row for the absolute value of an integer if the select `sp` gives that,
/// and the integer.
fn absolute_value(
    func: &FunctionSsa,
    opts: &Options,
    sp: &SelectParsed,
    lane: VecLane,
    bytes: u8,
) -> Option<(u32, ValueId)> {
    let x = sp.cmp.lhs;
    let negates = |v: ValueId| matches!(func.insts[v as usize], Inst::Neg(of) if of == x);
    let below_zero = if sp.v_false == x && negates(sp.v_true) {
        true
    } else if sp.v_true == x && negates(sp.v_false) {
        false
    } else {
        return None;
    };
    if sp.cmp.rhs_imm != Some(0) || sp.cmp.plan.takes_negative()? != below_zero {
        return None;
    }
    let row = lower_unary(
        opts.target,
        opts.x86_features,
        Sem::Abs(lane.bytes()),
        bytes,
    )?;
    Some((row, x))
}

/// The lane of `value` and the instructions that convert it to lanes of `to`,
/// with the result that `kind` has for every number.
///
/// The vector instructions that truncate to 32 bits do not: they have no result
/// for the upper half of the unsigned numbers, or saturate, and a conversion
/// whose low 32 bits are stored does not tell the signedness.
fn convert(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    (kind, value): (FpCastKind, ValueId),
    to: VecLane,
    bytes: u8,
) -> Option<(VecLane, ConvertPlan)> {
    let find = |cvt| lower_convert(opts.target, opts.x86_features, cvt, bytes);
    let signed = matches!(kind, FpCastKind::IntToFp | FpCastKind::FpToInt);
    match (kind, to) {
        (FpCastKind::IntToFp, VecLane::F32 | VecLane::F64) if is_proven_i32(func, value, cand) => {
            let plan = lower_int32_to_fp(opts.target, opts.x86_features, to, bytes)?;
            Some((VecLane::I32, plan))
        }
        (FpCastKind::IntToFp | FpCastKind::UIntToFp, VecLane::F32)
            if is_unsigned_at_lane(func, value, VecLane::I32, cand) =>
        {
            Some((VecLane::I32, find(Cvt::UIntToSingle)?))
        }
        (FpCastKind::IntToFp | FpCastKind::UIntToFp, VecLane::F64) => {
            Some((VecLane::I64, find(Cvt::Int64ToDouble { signed })?))
        }
        (FpCastKind::FpToInt | FpCastKind::UFpToInt, VecLane::I64) if !func.is_f32(value) => {
            let to = RoundTo::Zero;
            Some((VecLane::F64, find(Cvt::ToIntSat { w: 8, signed, to })?))
        }
        _ => None,
    }
}

/// The square root or the absolute value of lanes of `lane`.
fn float_unary(
    opts: &Options,
    kind: i64,
    args: &[ValueId],
    lane: VecLane,
    bytes: u8,
) -> Option<(UnaryPlan, ValueId)> {
    let &[arg] = args else { return None };
    let w = lane.bytes();
    let plan = match (Intrinsic::from_i64(kind)?, lane) {
        (Intrinsic::Sqrt, VecLane::F64) | (Intrinsic::Sqrtf, VecLane::F32) => {
            let sem = Sem::Float(FOp::Sqrt, w, false);
            UnaryPlan::SimdRow(lower_unary(opts.target, opts.x86_features, sem, bytes)?)
        }
        (Intrinsic::Fabs, VecLane::F64) | (Intrinsic::Fabsf, VecLane::F32) => {
            lower_fabs(opts.target, opts.x86_features, lane, bytes)?
        }
        _ => return None,
    };
    Some((plan, arg))
}

/// Whether a select of `v_true` where `cmp` holds and else of `v_false` has
/// the two operands of `cmp`, and if so, whether the left one is `v_true`.
fn extremum_args(
    func: &FunctionSsa,
    cmp: &LaneCmp,
    v_true: ValueId,
    v_false: ValueId,
) -> Option<bool> {
    let is_rhs = |v: ValueId| match cmp.rhs_imm {
        Some(c) => matches!(func.insts[v as usize], Inst::Imm(other) if other == c),
        None => v == cmp.rhs,
    };
    if v_true == cmp.lhs && is_rhs(v_false) {
        Some(true)
    } else {
        (v_false == cmp.lhs && is_rhs(v_true)).then_some(false)
    }
}

#[allow(clippy::too_many_arguments)]
fn build_vec_ops(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    main_bytes: u8,
    vf: u8,
    body_insts: &[ValueId],
    accesses: &[MemAccess],
    alias: &Alias<'_>,
    base_keys: &[BaseKey],
    mem_by_inst: &BTreeMap<ValueId, usize>,
    reductions: &[PlannedReduction],
    n_runtime_checks: usize,
    loop_inv: &BTreeSet<ValueId>,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> Option<Vec<ScheduledOp>> {
    let demanded_lane = demand_lanes(
        func,
        opts,
        cand,
        vf,
        body_insts,
        accesses,
        mem_by_inst,
        reductions,
        loop_inv,
        idom,
        dom,
        holder,
    )?;

    let mut ops: Vec<ScheduledOp> = Vec::new();
    let mut cost = LoopCost::default();

    // Emit `IvStep` for any demanded instruction in `cand.header` (both `iv_phi`
    // and any CSE-shared `Extend(iv_phi)` sitting in the header).
    for (&u, &iv_l) in &demanded_lane {
        if holder.get(u as usize).copied() == Some(cand.header)
            && matches_iv_step(func, u, iv_l, cand)
        {
            let iv_b = (vf * iv_l.bytes()).max(16);
            ops.push(ScheduledOp {
                pc: u,
                lane: iv_l,
                bytes: iv_b,
                op: VecOp::IvStep,
            });
            if cost.seen_iv_steps.insert((iv_l, iv_b)) {
                cost.vec_body_cost += 1;
            }
        }
    }

    let note_splat =
        |u, l, b, pc: &mut _, ps: &mut _| splat_or_const(func, &demanded_lane, u, l, b, pc, ps);

    for &pc in body_insts {
        if let Some(&midx) = mem_by_inst.get(&pc) {
            let acc = &accesses[midx];
            if acc.is_store {
                let val = stored_value(func, pc)?;
                if forks::is_replaced(accesses, midx) {
                    cost.scalar_cost += 1;
                    continue;
                }
                note_splat(
                    val,
                    acc.lane,
                    main_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                let op = match acc.guard {
                    None => VecOp::Store { mem_idx: midx, val },
                    Some(Guard { cond, when }) => {
                        let (lane, bytes) = (acc.lane, main_bytes);
                        let cmp = parse_cmp_mask(func, opts, cand, cond, !when, lane, bytes)?;
                        cmp.note_splats(
                            &note_splat,
                            bytes,
                            &mut cost.pre_consts,
                            &mut cost.pre_splats,
                        );
                        let is_read = |v| demanded_lane.contains_key(&v);
                        let form =
                            forks::cond_store(func, opts, alias, accesses, midx, bytes, &is_read)?;
                        if let CondStoreForm::Blend { old: Some(old), .. } = form {
                            note_splat(
                                old,
                                lane,
                                bytes,
                                &mut cost.pre_consts,
                                &mut cost.pre_splats,
                            );
                        }
                        cost.scalar_cost += 2;
                        cost.vec_body_cost += 1 + form.cost();
                        VecOp::CondStore {
                            mem_idx: midx,
                            val,
                            cmp,
                            form,
                        }
                    }
                };
                ops.push(ScheduledOp {
                    pc,
                    lane: acc.lane,
                    bytes: main_bytes,
                    op,
                });
                cost.scalar_cost += 1;
                cost.vec_body_cost += 1;
            } else if demanded_lane.contains_key(&pc) {
                let (op, op_cost) = if acc.is_strided {
                    let plan = lower_even(opts.target, opts.x86_features, acc.lane, main_bytes)?;
                    (
                        VecOp::LoadEven {
                            mem_idx: midx,
                            plan,
                        },
                        plan.cost(),
                    )
                } else {
                    (VecOp::Load { mem_idx: midx }, 1)
                };
                ops.push(ScheduledOp {
                    pc,
                    lane: acc.lane,
                    bytes: main_bytes,
                    op,
                });
                cost.scalar_cost += 1;
                cost.vec_body_cost += op_cost;
            }
            continue;
        }

        let Some(&l) = demanded_lane.get(&pc) else {
            continue;
        };
        let b_bytes = (vf * l.bytes()).max(16);

        if matches_iv_step(func, pc, l, cand) {
            ops.push(ScheduledOp {
                pc,
                lane: l,
                bytes: b_bytes,
                op: VecOp::IvStep,
            });
            if cost.seen_iv_steps.insert((l, b_bytes)) {
                cost.vec_body_cost += 1;
            }
            continue;
        }

        match *cand.inst(func, pc) {
            Inst::Imm(_) => {}
            Inst::Copy { value, .. } => {
                note_splat(
                    value,
                    l,
                    b_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::Forward { src: value },
                });
            }
            Inst::Extend { value, kind, .. }
                if !l.is_float() && l.is_narrow_int() && kind.bytes() >= l.bytes() =>
            {
                note_splat(
                    value,
                    l,
                    b_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::Forward { src: value },
                });
            }
            Inst::FpCast { kind, value } => {
                let (src_lane, cplan) = convert(func, opts, cand, (kind, value), l, b_bytes)?;
                let src_bytes = (vf * src_lane.bytes()).max(16);
                note_splat(
                    value,
                    src_lane,
                    src_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                cost.scalar_cost += 2;
                cost.vec_body_cost += cplan.cost();
                cost.has_heavy_fp_feed |= src_lane == VecLane::I32;
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::Convert {
                        src_lane,
                        src_bytes,
                        plan: cplan,
                        src: value,
                    },
                });
            }
            Inst::Intrinsic { kind, ref args } => {
                let (plan, src) = float_unary(opts, kind, args, l, b_bytes)?;
                note_splat(src, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                let is_root = matches!(
                    Intrinsic::from_i64(kind),
                    Some(Intrinsic::Sqrt | Intrinsic::Sqrtf)
                );
                cost.has_heavy_fp_feed |= is_root;
                cost.scalar_cost += 1;
                cost.vec_body_cost += plan.cost(opts.target);
                cost.fp_vec_arith_ops += 1;
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::Unary { plan, src },
                });
            }
            Inst::Select {
                cond,
                a: vt,
                b: vf_val,
                ..
            } => {
                let sp = parse_select_cmp(func, opts, cand, cond, vt, vf_val, l, vf)?;
                if let Some((row, src)) = absolute_value(func, opts, &sp, l, b_bytes) {
                    note_splat(src, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                    cost.scalar_cost += 2;
                    cost.vec_body_cost += 1;
                    let plan = UnaryPlan::SimdRow(row);
                    ops.push(ScheduledOp {
                        pc,
                        lane: l,
                        bytes: b_bytes,
                        op: VecOp::Unary { plan, src },
                    });
                    continue;
                }
                sp.cmp.note_splats(
                    &note_splat,
                    b_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                note_splat(
                    sp.v_true,
                    l,
                    b_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                note_splat(
                    sp.v_false,
                    l,
                    b_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                let extremum =
                    extremum_args(func, &sp.cmp, sp.v_true, sp.v_false).and_then(|takes_lhs| {
                        let (target, x86) = (opts.target, opts.x86_features);
                        lower_extremum(target, x86, &sp.cmp.plan, l, b_bytes, takes_lhs)
                            .map(|(row, lhs_is_first)| (row, takes_lhs == lhs_is_first))
                    });
                cost.scalar_cost += 2;
                cost.vec_body_cost += if extremum.is_some() { 1 } else { 2 };
                cost.fp_vec_arith_ops += 1;
                let op = match extremum {
                    Some((row, v_true_is_first)) => {
                        let (mut first, mut second) = (sp.v_true, sp.v_false);
                        if !v_true_is_first {
                            core::mem::swap(&mut first, &mut second);
                        }
                        VecOp::Simd {
                            row,
                            imm: None,
                            vec_args: [first, second, NO_VALUE],
                            n_vec: 2,
                            scalar_arg: NO_VALUE,
                        }
                    }
                    None => VecOp::SelectCmp {
                        cmp: sp.cmp,
                        blend_plan: sp.blend_plan,
                        v_true: sp.v_true,
                        v_false: sp.v_false,
                    },
                };
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op,
                });
            }
            Inst::Neg(src) => {
                let plan = lower_neg(opts.target, opts.x86_features, l, b_bytes, false)?;
                note_splat(src, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                cost.scalar_cost += 1;
                cost.vec_body_cost += plan.cost(opts.target);
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::Unary { plan, src },
                });
            }
            Inst::Fneg(src) => {
                let plan = lower_neg(opts.target, opts.x86_features, l, b_bytes, true)?;
                note_splat(src, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                cost.scalar_cost += 1;
                cost.vec_body_cost += plan.cost(opts.target);
                cost.fp_vec_arith_ops += 1;
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::Unary { plan, src },
                });
            }
            Inst::Binop { op, lhs, rhs } => binop_op(
                func,
                opts,
                &demanded_lane,
                (pc, l, b_bytes),
                (op, lhs, rhs),
                &mut cost,
                &mut ops,
            )?,
            Inst::BinopI { op, lhs, rhs_imm } => {
                if matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru) {
                    if l == VecLane::I32
                        && op == BinOp::Shru
                        && (33..=62).contains(&rhs_imm)
                        && is_signed_at_lane(func, lhs, VecLane::I32, cand)
                    {
                        let (sar31_row, _) = lower_proven_narrow_shift(
                            opts.target,
                            opts.x86_features,
                            VecLane::I32,
                            b_bytes,
                            BinOp::Shr,
                            31,
                        )?;
                        let (shr_row, shr_imm) = lower_proven_narrow_shift(
                            opts.target,
                            opts.x86_features,
                            VecLane::I32,
                            b_bytes,
                            BinOp::Shru,
                            rhs_imm - 32,
                        )?;
                        note_splat(lhs, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                        cost.scalar_cost += 1;
                        cost.vec_body_cost += 2;
                        ops.push(ScheduledOp {
                            pc,
                            lane: l,
                            bytes: b_bytes,
                            op: VecOp::SignBiasShr {
                                sar31_row,
                                shr_row,
                                shr_imm,
                                lhs,
                            },
                        });
                        continue;
                    }
                    let shift_opt = if l == VecLane::I32
                        && op == BinOp::Shru
                        && rhs_imm == 63
                        && is_signed_at_lane(func, lhs, VecLane::I32, cand)
                    {
                        lower_proven_narrow_shift(
                            opts.target,
                            opts.x86_features,
                            VecLane::I32,
                            b_bytes,
                            BinOp::Shru,
                            31,
                        )
                    } else if l == VecLane::I32
                        && matches!(op, BinOp::Shr | BinOp::Shru)
                        && (1..=31).contains(&rhs_imm)
                        && is_proven_i32(func, lhs, cand)
                    {
                        // Either shift of a sign-extended i32 has the low word
                        // of a 32-bit arithmetic shift.
                        lower_proven_narrow_shift(
                            opts.target,
                            opts.x86_features,
                            VecLane::I32,
                            b_bytes,
                            BinOp::Shr,
                            rhs_imm,
                        )
                    } else {
                        lower_const_shift(opts.target, opts.x86_features, l, b_bytes, op, rhs_imm)
                    };
                    let (row, imm) = shift_opt?;
                    note_splat(lhs, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                    cost.scalar_cost += 1;
                    cost.vec_body_cost += 1;
                    ops.push(ScheduledOp {
                        pc,
                        lane: l,
                        bytes: b_bytes,
                        op: VecOp::Simd {
                            row,
                            imm: Some(imm),
                            vec_args: [lhs, NO_VALUE, NO_VALUE],
                            n_vec: 1,
                            scalar_arg: NO_VALUE,
                        },
                    });
                } else {
                    let plan = lower_binop(opts.target, opts.x86_features, l, b_bytes, op)?;
                    note_splat(lhs, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                    cost.pre_consts.insert((l, rhs_imm));
                    cost.scalar_cost += 1;
                    cost.vec_body_cost += 1;
                    ops.push(ScheduledOp {
                        pc,
                        lane: l,
                        bytes: b_bytes,
                        op: VecOp::Binary {
                            plan,
                            lhs,
                            rhs: NO_VALUE,
                        },
                    });
                }
            }
            Inst::Fma {
                a,
                b,
                c,
                neg_product,
                neg_addend,
            } => {
                cost.fp_vec_arith_ops += 1;
                if !neg_addend && b_bytes == 16 {
                    let a_inv = !demanded_lane.contains_key(&a);
                    let b_inv = !demanded_lane.contains_key(&b);
                    if (b_inv ^ a_inv)
                        && let Some(row) = find_fp_by_scalar_elem(
                            opts.target,
                            Sem::FloatFma(l.bytes(), neg_product, Addend::Plus),
                            Form::VvvI,
                            l,
                            b_bytes,
                        )
                    {
                        let (vec_op, scalar_op) = if b_inv { (a, b) } else { (b, a) };
                        cost.pre_fp_scalars.insert(scalar_op);
                        note_splat(c, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                        cost.scalar_cost += 1;
                        cost.vec_body_cost += 1;
                        ops.push(ScheduledOp {
                            pc,
                            lane: l,
                            bytes: b_bytes,
                            op: VecOp::Simd {
                                row,
                                imm: Some(0),
                                vec_args: [c, vec_op, NO_VALUE],
                                n_vec: 2,
                                scalar_arg: scalar_op,
                            },
                        });
                        continue;
                    }
                }
                let row = lower_fma(
                    opts.target,
                    opts.x86_features,
                    l,
                    b_bytes,
                    neg_product,
                    neg_addend,
                )?;
                note_splat(c, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                note_splat(a, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                note_splat(b, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
                cost.scalar_cost += 1;
                cost.vec_body_cost += 1;
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::Simd {
                        row,
                        imm: None,
                        vec_args: [c, a, b],
                        n_vec: 3,
                        scalar_arg: NO_VALUE,
                    },
                });
            }
            _ => return None,
        }
    }

    vector_loop_pays(
        func,
        opts,
        cand,
        vf,
        accesses,
        base_keys,
        reductions,
        n_runtime_checks,
        &demanded_lane,
        cost,
    )
    .then_some(ops)
}

/// The vector form of the body's `Binop` at `pc`, at lane `l` in `b_bytes`.
fn binop_op(
    func: &FunctionSsa,
    opts: &Options,
    demanded_lane: &BTreeMap<ValueId, VecLane>,
    (pc, l, b_bytes): (ValueId, VecLane, u8),
    (op, lhs, rhs): (BinOp, ValueId, ValueId),
    cost: &mut LoopCost,
    ops: &mut Vec<ScheduledOp>,
) -> Option<()> {
    let note_splat =
        |u, l, b, pc: &mut _, ps: &mut _| splat_or_const(func, demanded_lane, u, l, b, pc, ps);
    let cop = canonical_binop(op);
    if cop == BinOp::Fdiv {
        cost.has_heavy_fp_feed = true;
    }
    if l.is_float() {
        cost.fp_vec_arith_ops += 1;
    }
    if matches!(cop, BinOp::Shl | BinOp::Shr | BinOp::Shru)
        && let Inst::Imm(c) = func.insts[rhs as usize]
        && let Some((row, imm)) =
            lower_const_shift(opts.target, opts.x86_features, l, b_bytes, cop, c)
    {
        note_splat(lhs, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
        cost.scalar_cost += 1;
        cost.vec_body_cost += 1;
        ops.push(ScheduledOp {
            pc,
            lane: l,
            bytes: b_bytes,
            op: VecOp::Simd {
                row,
                imm: Some(imm),
                vec_args: [lhs, NO_VALUE, NO_VALUE],
                n_vec: 1,
                scalar_arg: NO_VALUE,
            },
        });
        return Some(());
    }
    if cop == BinOp::Fmul && b_bytes == 16 {
        let lhs_inv = !demanded_lane.contains_key(&lhs);
        let rhs_inv = !demanded_lane.contains_key(&rhs);
        if (rhs_inv ^ lhs_inv)
            && let Some(row) = find_fp_by_scalar_elem(
                opts.target,
                Sem::Float(FOp::Mul, l.bytes(), false),
                Form::VvI,
                l,
                b_bytes,
            )
        {
            let (vec_op, scalar_op) = if rhs_inv { (lhs, rhs) } else { (rhs, lhs) };
            cost.pre_fp_scalars.insert(scalar_op);
            cost.scalar_cost += 1;
            cost.vec_body_cost += 1;
            ops.push(ScheduledOp {
                pc,
                lane: l,
                bytes: b_bytes,
                op: VecOp::Simd {
                    row,
                    imm: Some(0),
                    vec_args: [vec_op, NO_VALUE, NO_VALUE],
                    n_vec: 1,
                    scalar_arg: scalar_op,
                },
            });
            return Some(());
        }
    }
    let plan = lower_binop(opts.target, opts.x86_features, l, b_bytes, cop)?;
    note_splat(lhs, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
    note_splat(rhs, l, b_bytes, &mut cost.pre_consts, &mut cost.pre_splats);
    cost.scalar_cost += 1;
    cost.vec_body_cost += 1;
    ops.push(ScheduledOp {
        pc,
        lane: l,
        bytes: b_bytes,
        op: VecOp::Binary { plan, lhs, rhs },
    });
    Some(())
}

/// The lane each vector-bound value of the body takes, from the stores
/// and reductions back: `None` when one is demanded at two lanes or is
/// neither a body value, a load, an induction step nor invariant.
#[allow(clippy::too_many_arguments)]
fn demand_lanes(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    vf: u8,
    body_insts: &[ValueId],
    accesses: &[MemAccess],
    mem_by_inst: &BTreeMap<ValueId, usize>,
    reductions: &[PlannedReduction],
    loop_inv: &BTreeSet<ValueId>,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> Option<BTreeMap<ValueId, VecLane>> {
    let varying_body_set: BTreeSet<ValueId> = body_insts
        .iter()
        .copied()
        .filter(|pc| !loop_inv.contains(pc))
        .collect();
    let is_inv = |u: ValueId| -> bool {
        loop_inv.contains(&u) || is_invariant_scalar(func, u, cand.pre, idom, dom, holder)
    };

    let mut demanded_lane: BTreeMap<ValueId, VecLane> = BTreeMap::new();
    let mut work: Vec<(ValueId, VecLane)> = Vec::new();

    let mut demand = |u: ValueId, l: VecLane, work: &mut Vec<(ValueId, VecLane)>| -> bool {
        if u == NO_VALUE {
            return true;
        }
        if !is_f32_consistent(func, u, l) {
            return false;
        }
        if matches_iv_step(func, u, l, cand) {
            if let Some(&prev) = demanded_lane.get(&u) {
                return prev == l;
            }
            demanded_lane.insert(u, l);
            return true;
        }
        if let Some(&midx) = mem_by_inst.get(&u) {
            if accesses[midx].is_store || accesses[midx].lane != l {
                return false;
            }
            demanded_lane.insert(u, l);
            return true;
        }
        if varying_body_set.contains(&u) {
            if let Some(&prev) = demanded_lane.get(&u) {
                return prev == l;
            }
            demanded_lane.insert(u, l);
            work.push((u, l));
            return true;
        }
        is_inv(u)
    };

    for acc in accesses {
        if acc.is_store {
            let val = stored_value(func, acc.inst)?;
            if !demand(val, acc.lane, &mut work) {
                return None;
            }
            if let Some(Guard { cond, when }) = acc.guard {
                let bytes = vf * acc.lane.bytes();
                let cmp = parse_cmp_mask(func, opts, cand, cond, !when, acc.lane, bytes)?;
                if !demand(cmp.lhs, cmp.lane, &mut work) || !demand(cmp.rhs, cmp.lane, &mut work) {
                    return None;
                }
            }
        }
    }
    for red in reductions {
        match red.kind {
            ReductionKind::IntAssoc { feed, .. } => {
                if !demand(feed, red.lane, &mut work) {
                    return None;
                }
            }
            ReductionKind::ByteWiden { src, .. } => match src {
                ByteWidenSource::UnsignedVal(feed) => {
                    if !demand(feed, VecLane::I8, &mut work) {
                        return None;
                    }
                }
                ByteWidenSource::CondCount { .. } => {
                    let cmp = red.cond_cmp.expect("cond_cmp present");
                    if !demand(cmp.lhs, cmp.lane, &mut work)
                        || !demand(cmp.rhs, cmp.lane, &mut work)
                    {
                        return None;
                    }
                }
            },
            ReductionKind::Count { .. } => {
                let cmp = red.cond_cmp.expect("cond_cmp present");
                if !demand(cmp.lhs, cmp.lane, &mut work) || !demand(cmp.rhs, cmp.lane, &mut work) {
                    return None;
                }
            }
            ReductionKind::OrderedFpFma { a, b, .. } => {
                if !demand(a, red.lane, &mut work) || !demand(b, red.lane, &mut work) {
                    return None;
                }
            }
            ReductionKind::OrderedFpAddSub { term, .. } => {
                if !demand(term, red.lane, &mut work) {
                    return None;
                }
            }
        }
    }

    while let Some((v, l)) = work.pop() {
        if mem_by_inst.contains_key(&v) || matches_iv_step(func, v, l, cand) {
            continue;
        }
        match *cand.inst(func, v) {
            Inst::Imm(_) => {}
            Inst::Copy { value, .. } => {
                if !demand(value, l, &mut work) {
                    return None;
                }
            }
            Inst::Extend { value, kind, .. }
                if !l.is_float() && l.is_narrow_int() && kind.bytes() >= l.bytes() =>
            {
                if !demand(value, l, &mut work) {
                    return None;
                }
            }
            Inst::FpCast { kind, value } => {
                let dst_bytes = (vf * l.bytes()).max(16);
                let (src_lane, _) = convert(func, opts, cand, (kind, value), l, dst_bytes)?;
                if !demand(value, src_lane, &mut work) {
                    return None;
                }
            }
            Inst::Intrinsic { kind, ref args } => {
                let dst_bytes = (vf * l.bytes()).max(16);
                let (_, src) = float_unary(opts, kind, args, l, dst_bytes)?;
                if !demand(src, l, &mut work) {
                    return None;
                }
            }
            Inst::Select {
                cond,
                a: vt,
                b: vf_val,
                ..
            } => {
                let sp = parse_select_cmp(func, opts, cand, cond, vt, vf_val, l, vf)?;
                let bytes = (vf * l.bytes()).max(16);
                if let Some((_, src)) = absolute_value(func, opts, &sp, l, bytes) {
                    if !demand(src, l, &mut work) {
                        return None;
                    }
                    continue;
                }
                if !demand(sp.cmp.lhs, sp.cmp.lane, &mut work)
                    || !demand(sp.cmp.rhs, sp.cmp.lane, &mut work)
                    || !demand(sp.v_true, l, &mut work)
                    || !demand(sp.v_false, l, &mut work)
                {
                    return None;
                }
            }
            Inst::Neg(x) | Inst::Fneg(x) => {
                if !demand(x, l, &mut work) {
                    return None;
                }
            }
            Inst::Binop { lhs, rhs, .. } => {
                if !demand(lhs, l, &mut work) || !demand(rhs, l, &mut work) {
                    return None;
                }
            }
            Inst::BinopI { lhs, .. } => {
                if !demand(lhs, l, &mut work) {
                    return None;
                }
            }
            Inst::Fma { a, b, c, .. } => {
                if !demand(a, l, &mut work) || !demand(b, l, &mut work) || !demand(c, l, &mut work)
                {
                    return None;
                }
            }
            _ => return None,
        }
    }
    if accesses.is_empty() && demanded_lane.is_empty() {
        return None;
    }
    Some(demanded_lane)
}

/// Note `u`, read at lane `l` from outside the vector body, as a splat
/// of a constant or of the value.
fn splat_or_const(
    func: &FunctionSsa,
    demanded_lane: &BTreeMap<ValueId, VecLane>,
    u: ValueId,
    l: VecLane,
    b_bytes: u8,
    pre_consts: &mut SplatConsts,
    pre_splats: &mut Splats,
) {
    if u != NO_VALUE && !demanded_lane.contains_key(&u) {
        if let Some((_, c)) = const_splat_imm(&func.insts[u as usize], l) {
            pre_consts.insert((l, c));
        } else {
            pre_splats.insert((u, l, b_bytes));
        }
    }
}

/// The costs a vector body accrued; [`vector_loop_pays`] adds the
/// reductions' and weighs them.
#[derive(Default)]
struct LoopCost {
    scalar_cost: i32,
    vec_body_cost: i32,
    has_heavy_fp_feed: bool,
    fp_vec_arith_ops: usize,
    pre_splats: Splats,
    pre_consts: SplatConsts,
    pre_fp_scalars: BTreeSet<ValueId>,
    seen_iv_steps: BTreeSet<(VecLane, u8)>,
}

/// Whether the vector loop pays for itself: the reductions' costs, the
/// FP registers the loop keeps live, and the trip count weighed.
#[allow(clippy::too_many_arguments)]
fn vector_loop_pays(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    vf: u8,
    accesses: &[MemAccess],
    base_keys: &[BaseKey],
    reductions: &[PlannedReduction],
    n_runtime_checks: usize,
    demanded_lane: &BTreeMap<ValueId, VecLane>,
    cost: LoopCost,
) -> bool {
    let LoopCost {
        mut scalar_cost,
        mut vec_body_cost,
        has_heavy_fp_feed,
        fp_vec_arith_ops,
        mut pre_splats,
        mut pre_consts,
        pre_fp_scalars,
        seen_iv_steps,
    } = cost;
    let note_splat =
        |u, l, b, pc: &mut _, ps: &mut _| splat_or_const(func, demanded_lane, u, l, b, pc, ps);
    let mut has_ordered_fp = false;
    for red in reductions {
        match red.kind {
            ReductionKind::IntAssoc { feed, choice, .. } => {
                note_splat(feed, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1 + i32::from(choice.is_some());
                vec_body_cost += red.int_vec_op.expect("int_vec_op present").cost();
            }
            ReductionKind::ByteWiden { src, .. } => {
                let bwp = red.byte_widen_plan.expect("byte_widen_plan present");
                match src {
                    ByteWidenSource::UnsignedVal(feed) => {
                        note_splat(
                            feed,
                            VecLane::I8,
                            red.bytes,
                            &mut pre_consts,
                            &mut pre_splats,
                        );
                        scalar_cost += 1;
                        vec_body_cost += bwp.cost();
                    }
                    ByteWidenSource::CondCount { .. } => {
                        let cmp = red.cond_cmp.expect("cond_cmp present");
                        cmp.note_splats(&note_splat, red.bytes, &mut pre_consts, &mut pre_splats);
                        pre_consts.insert((VecLane::I8, 1));
                        scalar_cost += 2;
                        vec_body_cost += 2 + bwp.cost();
                    }
                }
            }
            ReductionKind::Count { .. } => {
                let cmp = red.cond_cmp.expect("cond_cmp present");
                cmp.note_splats(&note_splat, red.bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 2;
                vec_body_cost += 1 + red.int_vec_op.expect("int_vec_op present").cost();
            }
            ReductionKind::OrderedFpFma { a, b, .. } => {
                has_ordered_fp = true;
                note_splat(a, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                note_splat(b, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += i32::from(vf) * 2;
            }
            ReductionKind::OrderedFpAddSub { term, .. } => {
                has_ordered_fp = true;
                note_splat(term, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += i32::from(vf) * 2;
            }
        }
    }
    if has_ordered_fp && !has_heavy_fp_feed && fp_vec_arith_ops < 3 {
        return false;
    }

    let fp_cap = if opts.target.is_wasm() {
        16
    } else {
        let fixed = super::super::super::ssa::emit_common::fixed_for_function(
            func,
            opts.target,
            opts.fixed_regs,
        );
        super::super::super::ssa::reg_alloc::bank_capacity(opts.target, fixed).total[1] as usize
    };
    let fp_loop_live = pre_splats.len()
        + pre_consts.len()
        + pre_fp_scalars.len()
        + seen_iv_steps.len() * 2
        + reductions.len();
    // An invariant past the registers is stored ahead of the loop and read
    // back in each iteration.
    let spilled = (fp_loop_live + 4).saturating_sub(fp_cap) as i32;
    vec_body_cost += spilled;

    let vf_i32 = i32::from(vf);
    let mut pre_cost = (n_runtime_checks as i32) * 5 + spilled;
    for &(_, l, _) in &pre_splats {
        pre_cost += splat_cost(opts.target, l);
    }
    for &(l, c) in &pre_consts {
        pre_cost += vec_const_cost(opts.target, l, c);
    }
    for &(iv_l, iv_b) in &seen_iv_steps {
        pre_cost += 2 * i32::from(iv_b / iv_l.bytes());
    }
    for red in reductions {
        if matches!(
            red.kind,
            ReductionKind::IntAssoc { .. }
                | ReductionKind::ByteWiden { .. }
                | ReductionKind::Count { .. }
        ) {
            pre_cost += 4;
        }
    }
    let n_bases = accesses
        .iter()
        .enumerate()
        .map(|(i, a)| (&base_keys[i], a.disp))
        .collect::<BTreeSet<_>>()
        .len() as i32;
    if !has_heavy_fp_feed && accesses.is_empty() && vf <= 2 && vec_body_cost >= vf_i32 * scalar_cost
    {
        return false;
    }
    if !has_heavy_fp_feed
        && vec_body_cost + n_bases >= vf_i32 * scalar_cost + vf_i32 - 1
        && pre_cost > 0
    {
        return false;
    }
    if let Some(trip) = cand.const_trip
        && !has_heavy_fp_feed
        && trip <= 256
    {
        let vf_u64 = u64::from(vf);
        let vec_trips = (trip / vf_u64) as i32;
        let rem_trips = (trip % vf_u64) as i32;
        let rem_cost = if rem_trips > 0 {
            2 + rem_trips * (scalar_cost + 2)
        } else {
            0
        };
        let vec_total = 4 + pre_cost + vec_trips * (vec_body_cost + n_bases + 2) + rem_cost;
        let scalar_total = (trip as i32) * (scalar_cost + 2);
        if vec_total >= scalar_total {
            return false;
        }
    }

    true
}
