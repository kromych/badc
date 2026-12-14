//! Counted-loop auto-vectorization over the shared SIMD rows.
//!
//! Recognizes innermost canonical counted loops (`for (i = init; i < bound; i++)`)
//! whose body executes unit-stride array loads and stores, `Select` blends,
//! associative integer reductions, ordered IEEE-754 floating-point reductions,
//! and 32-bit signed integer to floating-point index arithmetic.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::super::super::ssa::alias::{Alias, SweepRel};
use super::super::super::ssa::mem2reg::{DomOrder, Preds, SuccGraph, dominators};
use super::super::super::ssa::operands;
use super::super::layout::{natural_loops, rpo_numbers};
use super::super::narrow::is_cmp32;
use super::Options;
use super::target_ops::{
    BinPlan, BlendPlan, ByteWidenAccPlan, CmpMaskPlan, HorizIntRedPlan, Int32ToFpPlan, UnaryPlan,
    canonical_binop, const_splat_imm, find_fp_by_scalar_elem, lower_binop, lower_blend,
    lower_byte_widen_acc, lower_cmp_mask, lower_const_shift, lower_fma, lower_horiz_int_reduce,
    lower_int32_to_fp, lower_neg, lower_proven_narrow_shift, slp_widths, splat_cost,
    vec_const_cost, vec_load_kind, vec_store_kind,
};
use crate::c5::ir::{
    BinOp, Block, BlockId, FpCastKind, FunctionSsa, IndexExt, Inst, InstSrc, LoadKind, NO_VALUE,
    StoreKind, Terminator, ValueId, VecLane, is_divmod_op, is_fp_comparison_op,
    is_int_comparison_op,
};
use crate::c5::simd::{Addend, FOp, Form, Sem};

const MAX_LOOPS_PER_FUNC: usize = 16;
const MAX_BODY_BLOCKS: usize = 3;
const MAX_RUNTIME_CHECKS: usize = 6;
const MAX_REDUCTIONS: usize = 4;
const MAX_ADDR_DEPTH: u32 = 8;
const NO_BLOCK: BlockId = BlockId::MAX;

type BaseKey = Vec<(ValueId, u8, bool)>;
type BaseDispKey = (BaseKey, i64);

pub(crate) fn run_one(func: &mut FunctionSsa, opts: &Options, objects: &[(i64, i64)]) -> usize {
    if opts.strict_align || func.blocks.len() < 3 {
        return 0;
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

#[derive(Clone, Debug)]
struct BaseExpr {
    terms: Vec<(ValueId, u8, bool)>,
}

impl BaseExpr {
    fn single(v: ValueId) -> Self {
        Self {
            terms: vec![(v, 0, false)],
        }
    }

    fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    fn canonical_key(&self) -> BaseKey {
        let mut t = self.terms.clone();
        t.sort_unstable();
        t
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
        op: BinOp,
        feed: ValueId,
        ext_kind: LoadKind,
    },
    ByteWiden {
        src: ByteWidenSource,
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

#[derive(Clone, Copy, Debug)]
struct PlannedReduction {
    phi: ValueId,
    init: ValueId,
    phi_kind: LoadKind,
    lane: VecLane,
    bytes: u8,
    kind: ReductionKind,
    int_vec_op: Option<BinPlan>,
    byte_widen_plan: Option<ByteWidenAccPlan>,
    cond_cmp: Option<(CmpMaskPlan, ValueId, ValueId, Option<i64>)>,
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
    Int32ToFp {
        src_bytes: u8,
        plan: Int32ToFpPlan,
        src: ValueId,
    },
    SelectCmp {
        cmp_lane: VecLane,
        cmp_plan: CmpMaskPlan,
        blend_plan: BlendPlan,
        cmp_lhs: ValueId,
        cmp_rhs: ValueId,
        cmp_rhs_imm: Option<i64>,
        v_true: ValueId,
        v_false: ValueId,
    },
    Store {
        mem_idx: usize,
        val: ValueId,
    },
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
    lane: VecLane,
    bytes: u8,
    vf: u8,
    accesses: Vec<MemAccess>,
    runtime_checks: Vec<(usize, usize)>,
    reductions: Vec<PlannedReduction>,
    // Dead recurrences need no vector state. Their scalar phis still
    // need an input on every new edge into the original header.
    dead_phis: Vec<(ValueId, ValueId)>,
    ops: Vec<ScheduledOp>,
}

#[derive(Clone, Copy, Debug)]
enum BoundVal {
    LowU32(ValueId),
    Value(ValueId),
    Const(i64),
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
    const_trip: Option<u64>,
    header_reds: Vec<HeaderReduction>,
}

impl LoopCandidate {
    fn contains_block(&self, b: BlockId) -> bool {
        b == self.header || self.body_blocks.contains(&b)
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
    if opts.strict_align || func.blocks.len() < 3 {
        return BTreeSet::new();
    }
    let plans = planned_loops(func, opts, objects, &BTreeSet::new(), false);
    plans.iter().map(|p| p.header).collect()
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
    let graph = SuccGraph::current(func);
    let idom = dominators(func);
    let preds = graph.preds();
    let dom = DomOrder::build(&idom);
    let rpo = rpo_numbers(func);
    let loops = natural_loops(func, &idom, &preds, &rpo);
    if loops.is_empty() {
        return out;
    }

    let holder = build_inst_holders(func);
    let use_blocks = build_use_blocks(func);
    let mut alias = Alias::new(func, objects);

    let mut header = vec![false; func.blocks.len()];
    for lp in &loops {
        header[lp.header as usize] = true;
    }
    for lp in &loops {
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
        if let Some(plan) = plan_loop(
            func,
            opts,
            &cand,
            &idom,
            &dom,
            &holder,
            &use_blocks,
            &mut alias,
        ) {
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

fn build_use_blocks(func: &FunctionSsa) -> Vec<Vec<BlockId>> {
    let counts = operands::compute_use_counts(func);
    let mut uses: Vec<Vec<BlockId>> = vec![Vec::new(); func.insts.len()];
    for (b, blk) in func.blocks.iter().enumerate() {
        let bid = b as BlockId;
        for pc in blk.inst_range.clone() {
            let inst = &func.insts[pc as usize];
            if !operands::reads_operands(func, &counts, pc as usize) {
                continue;
            }
            inst.for_each_operand(|op| {
                if op != NO_VALUE && (op as usize) < uses.len() {
                    let list = &mut uses[op as usize];
                    if list.last() != Some(&bid) {
                        list.push(bid);
                    }
                }
            });
        }
        blk.terminator.for_each_operand(|op| {
            if op != NO_VALUE && (op as usize) < uses.len() {
                let list = &mut uses[op as usize];
                if list.last() != Some(&bid) {
                    list.push(bid);
                }
            }
        });
    }
    uses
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
    if header == 0
        || body.len() < 2
        || body.len() > MAX_BODY_BLOCKS + 1
        || body.iter().any(|b| func.computed_goto_targets.contains(b))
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

    let mut body_blocks = Vec::with_capacity(body.len() - 1);
    let mut cur = enter;
    let mut prev = header;
    while cur != header {
        if cur == 0 || body_blocks.contains(&cur) || body_blocks.len() >= MAX_BODY_BLOCKS {
            return None;
        }
        if preds[cur as usize] != [prev] {
            return None;
        }
        body_blocks.push(cur);
        let next = match func.blocks[cur as usize].terminator {
            Terminator::Jmp(t) => t,
            _ => return None,
        };
        prev = cur;
        cur = next;
    }
    if prev != latch || body_blocks.len() + 1 != body.len() {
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
            | Inst::LifetimeEnd(_)
            | Inst::Copy { .. }
            | Inst::Extend { .. } => {}
            Inst::Binop { op, .. } | Inst::BinopI { op, .. }
                if !is_divmod_op(*op) && !crate::c5::ir::is_fp_arith_op(*op) => {}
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
    let (iv_idx, iv_phi, init, bound, is_unsigned) = matched_iv?;
    let mut header_reds = Vec::with_capacity(all_phis.len() - 1);
    for (idx, &(phi, r_init, r_back, phi_kind)) in all_phis.iter().enumerate() {
        if idx != iv_idx {
            header_reds.push(HeaderReduction {
                phi,
                init: r_init,
                back: r_back,
                phi_kind,
            });
        }
    }

    let const_trip = const_trip_count(func, init, bound, is_unsigned);
    Some(LoopCandidate {
        pre,
        header,
        exit_block,
        body_blocks,
        iv_phi,
        init,
        bound,
        is_unsigned,
        const_trip,
        header_reds,
    })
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
        BoundVal::Const(c) => i32::try_from(c).is_ok(),
        BoundVal::Value(bv) => fits_i32(func, bv),
        BoundVal::LowU32(_) => false,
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
        BoundVal::Const(c) => (0..=i64::from(u32::MAX)).contains(&c),
        BoundVal::Value(bv) => fits_u32(func, bv),
        BoundVal::LowU32(_) => true,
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
            (c < max_excl).then_some((BoundVal::Const(c + 1), false))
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
            base: BaseExpr { terms: Vec::new() },
            stride: 1,
            disp: 0,
        }
    }

    fn const_disp(c: i64) -> Self {
        Self {
            base: BaseExpr { terms: Vec::new() },
            stride: 0,
            disp: c,
        }
    }

    fn neg(mut self) -> Option<Self> {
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
        for (_, sh, _) in &mut self.base.terms {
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
            kind: LoadKind::U32,
            ..
        } if strip_copy_nsw(func, value) == cand.iv_phi
            && fits_u32(func, cand.init)
            && bound_fits_u32(func, cand.bound) =>
        {
            Some(AffineAddr::iv())
        }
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
fn extract_unit_stride_access(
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

    if !is_f32_consistent(func, checked_val, lane)
        || aff.stride != i64::from(lane.bytes())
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
    })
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
    ) || matches!(
        inst,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } if !is_divmod_op(*op)
    )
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
        if let &[(tv, 0, false)] = acc.base.terms.as_slice()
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
    use_blocks: &[Vec<BlockId>],
    main_lane_hint: Option<VecLane>,
) -> Option<(VecLane, ReductionKind)> {
    let mut live_in_loop_users: Vec<ValueId> = Vec::new();
    for b in core::iter::once(cand.header).chain(cand.body_blocks.iter().copied()) {
        for pc in func.blocks[b as usize].inst_range.clone() {
            if pc == hr.phi {
                continue;
            }
            if use_blocks[pc as usize].is_empty()
                && is_ignorable_dead_inst(func, &func.insts[pc as usize])
            {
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
        match func.insts[core as usize] {
            Inst::Copy { value, .. } => core = value,
            Inst::Extend { value, kind, .. } if hr.phi_kind == LoadKind::I64 => {
                back_ext = Some(kind);
                core = value;
            }
            _ => break,
        }
    }

    if hr.phi_kind == LoadKind::I64
        && main_lane_hint == Some(VecLane::I8)
        && let Inst::Select { cond, a, b, .. } = func.insts[core as usize]
        && ((a == hr.phi) ^ (b == hr.phi))
    {
        let (step_raw, count_when_zero) = if a == hr.phi { (b, true) } else { (a, false) };
        let mut chain = Vec::with_capacity(4);
        let mut cur = step_raw;
        for _ in 0..3 {
            match func.insts[cur as usize] {
                Inst::Copy { value, .. } | Inst::Extend { value, .. } => {
                    chain.push(cur);
                    cur = value;
                }
                _ => break,
            }
        }
        chain.push(cur);
        let is_add_one = match func.insts[cur as usize] {
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm: 1,
            } => lhs == hr.phi,
            Inst::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            } => {
                (lhs == hr.phi && matches!(func.insts[rhs as usize], Inst::Imm(1)))
                    || (rhs == hr.phi && matches!(func.insts[lhs as usize], Inst::Imm(1)))
            }
            _ => false,
        };
        let chain_private = is_add_one
            && live_in_loop_users.iter().all(|&u| u == core || u == cur)
            && live_in_loop_users.contains(&core)
            && live_in_loop_users.contains(&cur)
            && chain.iter().all(|&cv| {
                use_blocks[cv as usize]
                    .iter()
                    .all(|&ub| cand.contains_block(ub))
                    && core::iter::once(cand.header)
                        .chain(cand.body_blocks.iter().copied())
                        .all(|b| {
                            let blk = &func.blocks[b as usize];
                            let mut ok = true;
                            blk.terminator.for_each_operand(|op| {
                                if op == cv {
                                    ok = false;
                                }
                            });
                            for pc in blk.inst_range.clone() {
                                if use_blocks[pc as usize].is_empty()
                                    && is_ignorable_dead_inst(func, &func.insts[pc as usize])
                                {
                                    continue;
                                }
                                func.insts[pc as usize].for_each_operand(|op| {
                                    if op == cv && pc != core && !chain.contains(&pc) {
                                        ok = false;
                                    }
                                });
                            }
                            ok
                        })
            });
        if chain_private {
            return Some((
                VecLane::I8,
                ReductionKind::ByteWiden {
                    src: ByteWidenSource::CondCount {
                        cond,
                        count_when_zero,
                    },
                    ext_kind: back_ext.unwrap_or(LoadKind::I64),
                },
            ));
        }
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
                && !external_readers_truncate_to(func, hr.phi, cand, use_blocks, 1)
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
                } else if external_readers_truncate_to(func, hr.phi, cand, use_blocks, want_w) {
                    target_lane.load_kind()
                } else {
                    return None;
                }
            };
            Some((target_lane, ReductionKind::IntAssoc { op, feed, ext_kind }))
        }
        _ => None,
    }
}

fn external_readers_truncate_to(
    func: &FunctionSsa,
    phi: ValueId,
    cand: &LoopCandidate,
    use_blocks: &[Vec<BlockId>],
    bytes: u8,
) -> bool {
    let max_mask = u64::MAX >> (64 - 8 * u32::from(bytes));
    for (b, blk) in func.blocks.iter().enumerate() {
        if cand.contains_block(b as BlockId) {
            continue;
        }
        for pc in blk.inst_range.clone() {
            let inst = &func.insts[pc as usize];
            if use_blocks[pc as usize].is_empty() && func.is_pure(inst) {
                continue;
            }
            let mut reads = false;
            inst.for_each_operand(|op| {
                if op == phi {
                    reads = true;
                }
            });
            if !reads {
                continue;
            }
            let ok = match *inst {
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
            if !ok {
                return false;
            }
        }
        let mut term_ok = true;
        match blk.terminator {
            Terminator::Return(Some(rv)) if rv == phi => {
                if !(func.ret_low_word && bytes == 4) {
                    term_ok = false;
                }
            }
            ref other => other.for_each_operand(|op| {
                if op == phi {
                    term_ok = false;
                }
            }),
        }
        if !term_ok {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn plan_loop(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
    use_blocks: &[Vec<BlockId>],
    alias: &mut Alias<'_>,
) -> Option<LoopPlan> {
    let mut loop_inv = compute_loop_invariants(func, cand, idom, dom, holder);

    let mut accesses: Vec<MemAccess> = Vec::new();
    let mut mem_by_inst: BTreeMap<ValueId, usize> = BTreeMap::new();
    let mut body_insts: Vec<ValueId> = Vec::new();
    let mut inv_loads: Vec<(BlockId, ValueId, i32)> = Vec::new();
    let mut mem_lane_opt: Option<VecLane> = None;
    let mut n_stores = 0usize;

    for &b in &cand.body_blocks {
        for pc in func.blocks[b as usize].inst_range.clone() {
            if use_blocks[pc as usize]
                .iter()
                .any(|&ub| !cand.contains_block(ub))
            {
                return None;
            }
            let inst = &func.insts[pc as usize];
            if inst.is_lifetime_marker()
                || matches!(inst, Inst::Undef)
                || (use_blocks[pc as usize].is_empty() && is_ignorable_dead_inst(func, inst))
            {
                continue;
            }
            if let Some(acc) =
                extract_unit_stride_access(func, pc, b, cand, idom, dom, holder, &loop_inv)
            {
                if let Some(l) = mem_lane_opt {
                    if l != acc.lane {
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
            if let Inst::Load {
                addr,
                disp,
                kind,
                volatile: false,
                pc_rel: false,
                ..
            } = *inst
                && VecLane::from_load_kind(kind).is_some()
                && (loop_inv.contains(&addr)
                    || is_available_at_pre(addr, cand.pre, idom, dom, holder))
            {
                inv_loads.push((b, addr, disp));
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

    for &(l_blk, l_addr, l_disp) in &inv_loads {
        for st in accesses.iter().filter(|a| a.is_store) {
            let &[(sb, 0, false)] = st.base.terms.as_slice() else {
                return None;
            };
            if alias.sweep_rel(
                func,
                (l_addr, i64::from(l_disp), l_blk, false),
                (sb, st.disp, st.block, true),
            ) != SweepRel::Disjoint
            {
                return None;
            }
        }
    }

    let mut parsed_reds: Vec<(HeaderReduction, VecLane, ReductionKind)> =
        Vec::with_capacity(cand.header_reds.len());
    let mut red_lane_opt = mem_lane_opt;
    let mut dead_phis = Vec::new();
    for hr in &cand.header_reds {
        if use_blocks[hr.phi as usize].is_empty() {
            dead_phis.push((hr.phi, hr.init));
            continue;
        }
        let (rlane, rkind) =
            analyze_reduction(func, hr, cand, &body_insts, use_blocks, red_lane_opt)?;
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
        let Some(runtime_checks) = check_memory_deps(func, &accesses, &base_keys, bytes, alias)
        else {
            continue;
        };

        let mut planned_reds: Vec<PlannedReduction> = Vec::with_capacity(parsed_reds.len());
        let mut reds_ok = true;
        for &(hr, rlane, rkind) in &parsed_reds {
            match rkind {
                ReductionKind::IntAssoc { op, .. } => {
                    let Some(int_vec_op) =
                        lower_binop(opts.target, opts.x86_features, rlane, bytes, op)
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
                        BinOp::Add,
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
                            let Some((_, cplan, clhs, crhs, cimm)) = parse_cmp_mask(
                                func,
                                opts,
                                cand,
                                cond,
                                count_when_zero,
                                VecLane::I8,
                                bytes,
                            ) else {
                                reds_ok = false;
                                break;
                            };
                            Some((cplan, clhs, crhs, cimm))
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
            lane,
            bytes,
            vf,
            &body_insts,
            &accesses,
            &base_keys,
            &mem_by_inst,
            &planned_reds,
            runtime_checks.len(),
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
                const_trip: cand.const_trip,
                lane,
                bytes,
                vf,
                accesses,
                runtime_checks,
                reductions: planned_reds,
                dead_phis,
                ops,
            });
        }
    }
    None
}

fn check_memory_deps(
    func: &FunctionSsa,
    accesses: &[MemAccess],
    base_keys: &[BaseKey],
    bytes: u8,
    alias: &mut Alias<'_>,
) -> Option<Vec<(usize, usize)>> {
    let w_bytes = i128::from(bytes);
    let mut checks: Vec<(usize, usize)> = Vec::new();
    let mut seen_base_pairs: BTreeSet<(BaseKey, i64, BaseKey, i64)> = BTreeSet::new();

    for i in 0..accesses.len() {
        for j in (i + 1)..accesses.len() {
            let a = &accesses[i];
            let b = &accesses[j];
            if !a.is_store && !b.is_store {
                continue;
            }
            if base_keys[i] == base_keys[j] {
                let d = i128::from(b.disp) - i128::from(a.disp);
                if d == 0 {
                    continue;
                }
                if d.abs() < w_bytes {
                    return None;
                }
                continue;
            }
            match sweep_bases_rel(func, a, b, alias) {
                SweepRel::Disjoint => continue,
                SweepRel::SameObjectDiff(d) => {
                    if d != 0 && d.abs() < w_bytes {
                        return None;
                    }
                    continue;
                }
                SweepRel::Unknown => {}
            }

            let (wi, oi) = if a.is_store { (i, j) } else { (j, i) };
            let kw = &base_keys[wi];
            let ko = &base_keys[oi];
            let pair_key = if (kw, accesses[wi].disp) <= (ko, accesses[oi].disp) {
                (kw.clone(), accesses[wi].disp, ko.clone(), accesses[oi].disp)
            } else {
                (ko.clone(), accesses[oi].disp, kw.clone(), accesses[wi].disp)
            };
            if seen_base_pairs.insert(pair_key) {
                if checks.len() >= MAX_RUNTIME_CHECKS {
                    return None;
                }
                checks.push((wi, oi));
            }
        }
    }
    Some(checks)
}

fn sweep_bases_rel(
    func: &FunctionSsa,
    a: &MemAccess,
    b: &MemAccess,
    alias: &Alias<'_>,
) -> SweepRel {
    if let ([(ba, 0, false)], [(bb, 0, false)]) = (a.base.terms.as_slice(), b.base.terms.as_slice())
    {
        return alias.sweep_rel(
            func,
            (*ba, a.disp, a.block, a.is_store),
            (*bb, b.disp, b.block, b.is_store),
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
    cmp_lane: VecLane,
    cmp_plan: CmpMaskPlan,
    blend_plan: BlendPlan,
    lhs: ValueId,
    rhs: ValueId,
    rhs_imm: Option<i64>,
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
) -> Option<(VecLane, CmpMaskPlan, ValueId, ValueId, Option<i64>)> {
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
    if inverted {
        if is_int_comparison_op(cmp_op) {
            cmp_op = invert_int_cmp(cmp_op)?;
        } else {
            return None;
        }
    }

    let cmp_is_32 = is_cmp32(&func.cmp32, cur_c);
    let cmp_lane = if is_fp_comparison_op(cmp_op) {
        let is_f32 = func.is_f32(lhs);
        if rhs != NO_VALUE && func.is_f32(rhs) != is_f32 {
            return None;
        }
        if is_f32 { VecLane::F32 } else { VecLane::F64 }
    } else if !dst_lane.is_float() {
        dst_lane
    } else if dst_lane == VecLane::F32 {
        VecLane::I32
    } else {
        VecLane::I64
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

    let cmp_plan = lower_cmp_mask(
        opts.target,
        opts.x86_features,
        cmp_lane,
        dst_bytes,
        cmp_op,
        unsigned_narrow,
    )?;
    Some((cmp_lane, cmp_plan, lhs, rhs, rhs_imm))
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
    let (cmp_lane, cmp_plan, lhs, rhs, rhs_imm) =
        parse_cmp_mask(func, opts, cand, cur_c, false, dst_lane, dst_bytes)?;
    Some(SelectParsed {
        cmp_lane,
        cmp_plan,
        blend_plan,
        lhs,
        rhs,
        rhs_imm,
        v_true,
        v_false,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_vec_ops(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    main_lane: VecLane,
    main_bytes: u8,
    vf: u8,
    body_insts: &[ValueId],
    accesses: &[MemAccess],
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
        main_lane,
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
                let val = match func.insts[pc as usize] {
                    Inst::Store { value, .. } | Inst::StoreIndexed { value, .. } => value,
                    _ => return None,
                };
                note_splat(
                    val,
                    main_lane,
                    main_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                ops.push(ScheduledOp {
                    pc,
                    lane: main_lane,
                    bytes: main_bytes,
                    op: VecOp::Store { mem_idx: midx, val },
                });
                cost.scalar_cost += 1;
                cost.vec_body_cost += 1;
            } else if demanded_lane.contains_key(&pc) {
                ops.push(ScheduledOp {
                    pc,
                    lane: main_lane,
                    bytes: main_bytes,
                    op: VecOp::Load { mem_idx: midx },
                });
                cost.scalar_cost += 1;
                cost.vec_body_cost += 1;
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

        match func.insts[pc as usize] {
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
            Inst::FpCast {
                kind: FpCastKind::IntToFp,
                value,
            } if l.is_float() => {
                let cplan = lower_int32_to_fp(opts.target, opts.x86_features, l, b_bytes)?;
                let src_bytes = (vf * 4).max(16);
                note_splat(
                    value,
                    VecLane::I32,
                    src_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                cost.scalar_cost += 2;
                cost.vec_body_cost += cplan.cost();
                cost.has_heavy_fp_feed = true;
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::Int32ToFp {
                        src_bytes,
                        plan: cplan,
                        src: value,
                    },
                });
            }
            Inst::Select {
                cond,
                a: vt,
                b: vf_val,
                ..
            } => {
                let sp = parse_select_cmp(func, opts, cand, cond, vt, vf_val, l, vf)?;
                note_splat(
                    sp.lhs,
                    sp.cmp_lane,
                    b_bytes,
                    &mut cost.pre_consts,
                    &mut cost.pre_splats,
                );
                if sp.rhs != NO_VALUE {
                    note_splat(
                        sp.rhs,
                        sp.cmp_lane,
                        b_bytes,
                        &mut cost.pre_consts,
                        &mut cost.pre_splats,
                    );
                } else if let Some(imm) = sp.rhs_imm {
                    cost.pre_consts.insert((sp.cmp_lane, imm));
                }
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
                cost.scalar_cost += 2;
                cost.vec_body_cost += 2;
                cost.fp_vec_arith_ops += 1;
                ops.push(ScheduledOp {
                    pc,
                    lane: l,
                    bytes: b_bytes,
                    op: VecOp::SelectCmp {
                        cmp_lane: sp.cmp_lane,
                        cmp_plan: sp.cmp_plan,
                        blend_plan: sp.blend_plan,
                        cmp_lhs: sp.lhs,
                        cmp_rhs: sp.rhs,
                        cmp_rhs_imm: sp.rhs_imm,
                        v_true: sp.v_true,
                        v_false: sp.v_false,
                    },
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
                        // A logical right shift of a sign-extended i32 draws
                        // its low word from the same bits as a 32-bit arithmetic
                        // shift. Only the low word is demanded here.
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
    main_lane: VecLane,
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
            let val = match func.insts[acc.inst as usize] {
                Inst::Store { value, .. } | Inst::StoreIndexed { value, .. } => value,
                _ => return None,
            };
            if !demand(val, main_lane, &mut work) {
                return None;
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
                    let (_, clhs, crhs, _) = red.cond_cmp.expect("cond_cmp present");
                    if !demand(clhs, VecLane::I8, &mut work)
                        || (crhs != NO_VALUE && !demand(crhs, VecLane::I8, &mut work))
                    {
                        return None;
                    }
                }
            },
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
        match func.insts[v as usize] {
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
            Inst::FpCast {
                kind: FpCastKind::IntToFp,
                value,
            } if l.is_float() => {
                let dst_bytes = (vf * l.bytes()).max(16);
                lower_int32_to_fp(opts.target, opts.x86_features, l, dst_bytes)?;
                if !is_proven_i32(func, value, cand) || !demand(value, VecLane::I32, &mut work) {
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
                if !demand(sp.lhs, sp.cmp_lane, &mut work)
                    || (sp.rhs != NO_VALUE && !demand(sp.rhs, sp.cmp_lane, &mut work))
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
    pre_consts: &mut BTreeSet<(VecLane, i64)>,
    pre_splats: &mut BTreeSet<(ValueId, VecLane, u8)>,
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
    pre_splats: BTreeSet<(ValueId, VecLane, u8)>,
    pre_consts: BTreeSet<(VecLane, i64)>,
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
            ReductionKind::IntAssoc { feed, .. } => {
                note_splat(feed, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += 1;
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
                        let (_, clhs, crhs, cimm) = red.cond_cmp.expect("cond_cmp present");
                        note_splat(
                            clhs,
                            VecLane::I8,
                            red.bytes,
                            &mut pre_consts,
                            &mut pre_splats,
                        );
                        if crhs != NO_VALUE {
                            note_splat(
                                crhs,
                                VecLane::I8,
                                red.bytes,
                                &mut pre_consts,
                                &mut pre_splats,
                            );
                        } else if let Some(imm) = cimm {
                            pre_consts.insert((VecLane::I8, imm));
                        }
                        pre_consts.insert((VecLane::I8, 1));
                        scalar_cost += 2;
                        vec_body_cost += 2 + bwp.cost();
                    }
                }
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

    let fixed = super::super::super::ssa::emit_common::fixed_for_function(
        func,
        opts.target,
        opts.fixed_regs,
    );
    let fp_cap =
        super::super::super::ssa::reg_alloc::bank_capacity(opts.target, fixed).total[1] as usize;
    let fp_loop_live = pre_splats.len()
        + pre_consts.len()
        + pre_fp_scalars.len()
        + seen_iv_steps.len() * 2
        + reductions.len();
    if fp_loop_live + 4 > fp_cap {
        return false;
    }

    let vf_i32 = i32::from(vf);
    let mut pre_cost = (n_runtime_checks as i32) * 5;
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
            ReductionKind::IntAssoc { .. } | ReductionKind::ByteWiden { .. }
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

struct Builder<'a> {
    func: &'a mut FunctionSsa,
    scope_block: BlockId,
}

impl<'a> Builder<'a> {
    fn push_inst(&mut self, inst: Inst, is_f32: bool) -> ValueId {
        let id = self.func.insts.len() as ValueId;
        self.func.insts.push(inst);
        if !self.func.inst_src.is_empty() {
            self.func.inst_src.push(InstSrc::default());
        }
        if !self.func.f32_values.is_empty() || is_f32 {
            if self.func.f32_values.len() < id as usize {
                self.func.f32_values.resize(id as usize, false);
            }
            self.func.f32_values.push(is_f32);
        }
        if !self.func.cmp32.is_empty() {
            self.func.cmp32.push(false);
        }
        if !self.func.div32.is_empty() {
            self.func.div32.push(false);
        }
        id
    }

    fn new_block(&mut self) -> BlockId {
        let pos = self.func.insts.len() as u32;
        let bid = self.func.blocks.len() as BlockId;
        self.func.push_block_in_scope_of(
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: pos..pos,
                terminator: Terminator::Unreachable,
            },
            self.scope_block,
        );
        bid
    }

    fn seal_block(&mut self, bid: BlockId, start: u32, term: Terminator) {
        let end = self.func.insts.len() as u32;
        self.func.blocks[bid as usize].inst_range = start..end;
        self.func.blocks[bid as usize].terminator = term;
    }
}

struct EmitCtx<'a> {
    pre: BlockId,
    idom: alloc::sync::Arc<Vec<BlockId>>,
    dom: DomOrder,
    holder: Vec<BlockId>,
    body_op_set: BTreeSet<ValueId>,
    dom_scalar_cache: BTreeMap<ValueId, ValueId>,
    splat_cache: BTreeMap<(ValueId, VecLane, u8), ValueId>,
    const_cache: BTreeMap<(u8, u8, i64), ValueId>,
    b: Builder<'a>,
}

impl<'a> EmitCtx<'a> {
    fn ensure_scalar(&mut self, v: ValueId) -> ValueId {
        if is_available_at_pre(v, self.pre, &self.idom, &self.dom, &self.holder) {
            return v;
        }
        if let Some(&cached) = self.dom_scalar_cache.get(&v) {
            return cached;
        }
        let mut inst = self.b.func.insts[v as usize].clone();
        assert!(
            !matches!(inst, Inst::Phi { .. }),
            "cannot clone phi into preheader"
        );
        let is_f32 = self.b.func.is_f32(v);
        inst.for_each_operand_mut(|op| {
            if *op != NO_VALUE {
                *op = self.ensure_scalar(*op);
            }
        });
        let new_id = self.b.push_inst(inst, is_f32);
        if let Some(&(_, sym)) = self
            .b
            .func
            .extern_imm_data_refs
            .iter()
            .find(|&&(id, _)| id == v)
        {
            self.b.func.extern_imm_data_refs.push((new_id, sym));
            self.b
                .func
                .extern_imm_data_refs
                .sort_unstable_by_key(|&(id, _)| id);
        }
        self.dom_scalar_cache.insert(v, new_id);
        new_id
    }

    fn const_vec(&mut self, bytes: u8, sk: StoreKind, imm: i64) -> ValueId {
        let key = (sk.bytes(), bytes, imm);
        if let Some(&cv) = self.const_cache.get(&key) {
            return cv;
        }
        let cv = self.b.push_inst(
            Inst::VecConst {
                imm,
                kind: sk,
                bytes,
            },
            false,
        );
        self.const_cache.insert(key, cv);
        cv
    }

    fn prep_invariant(&mut self, u: ValueId, lane: VecLane, bytes: u8) {
        if u == NO_VALUE
            || self.body_op_set.contains(&u)
            || self.splat_cache.contains_key(&(u, lane, bytes))
        {
            return;
        }
        if let Some((sk, imm)) = const_splat_imm(&self.b.func.insts[u as usize], lane) {
            let cv = self.const_vec(bytes, sk, imm);
            self.splat_cache.insert((u, lane, bytes), cv);
            return;
        }
        let dom_u = self.ensure_scalar(u);
        let sv = self.b.push_inst(
            Inst::VecSplat {
                value: dom_u,
                kind: lane.store_kind(),
                bytes,
            },
            false,
        );
        self.splat_cache.insert((u, lane, bytes), sv);
    }

    fn resolve_vec(
        &self,
        u: ValueId,
        lane: VecLane,
        bytes: u8,
        vec_val: &BTreeMap<ValueId, ValueId>,
    ) -> ValueId {
        vec_val
            .get(&u)
            .or_else(|| self.splat_cache.get(&(u, lane, bytes)))
            .copied()
            .expect("vector operand materialized")
    }

    fn prep_cmp_mask(
        &mut self,
        cmp_lane: VecLane,
        bytes: u8,
        cmp_plan: CmpMaskPlan,
        cmp_lhs: ValueId,
        cmp_rhs: ValueId,
        cmp_rhs_imm: Option<i64>,
    ) {
        self.prep_invariant(cmp_lhs, cmp_lane, bytes);
        if cmp_rhs != NO_VALUE {
            self.prep_invariant(cmp_rhs, cmp_lane, bytes);
        } else if let Some(imm) = cmp_rhs_imm {
            self.const_vec(bytes, cmp_lane.store_kind(), imm);
        }
        if cmp_plan.invert {
            self.const_vec(bytes, StoreKind::I32, -1);
        }
        if cmp_plan.xor_sign_bias {
            let sb = 1i64 << (8 * u32::from(cmp_lane.bytes()) - 1);
            self.const_vec(bytes, cmp_lane.store_kind(), sb);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_cmp_mask(
        &mut self,
        cmp_lane: VecLane,
        bytes: u8,
        cmp_plan: CmpMaskPlan,
        cmp_lhs: ValueId,
        cmp_rhs: ValueId,
        cmp_rhs_imm: Option<i64>,
        vec_val: &BTreeMap<ValueId, ValueId>,
    ) -> ValueId {
        let mut cl = self.resolve_vec(cmp_lhs, cmp_lane, bytes, vec_val);
        let mut cr = if cmp_rhs != NO_VALUE {
            self.resolve_vec(cmp_rhs, cmp_lane, bytes, vec_val)
        } else {
            self.const_cache[&(cmp_lane.bytes(), bytes, cmp_rhs_imm.expect("cmp_rhs_imm"))]
        };
        if cmp_plan.xor_sign_bias {
            let sb = 1i64 << (8 * u32::from(cmp_lane.bytes()) - 1);
            let bias_v = self.const_cache[&(cmp_lane.bytes(), bytes, sb)];
            cl = self.b.push_inst(
                Inst::VecBinop {
                    op: BinOp::Xor,
                    lane: cmp_lane,
                    bytes,
                    lhs: cl,
                    rhs: bias_v,
                },
                false,
            );
            cr = self.b.push_inst(
                Inst::VecBinop {
                    op: BinOp::Xor,
                    lane: cmp_lane,
                    bytes,
                    lhs: cr,
                    rhs: bias_v,
                },
                false,
            );
        }
        let args = if cmp_plan.swap {
            vec![cr, cl]
        } else {
            vec![cl, cr]
        };
        let mut mask = self.b.push_inst(
            Inst::SimdVal {
                op: cmp_plan.row,
                imm: cmp_plan.imm,
                args,
            },
            false,
        );
        if cmp_plan.invert {
            let ones = self.const_cache[&(4, bytes, -1)];
            mask = self.b.push_inst(
                Inst::VecBinop {
                    op: BinOp::Xor,
                    lane: VecLane::I32,
                    bytes,
                    lhs: mask,
                    rhs: ones,
                },
                false,
            );
        }
        mask
    }
}

fn emit_step_vec(b: &mut Builder<'_>, lane: VecLane, bytes: u8, vf: u8) -> ValueId {
    if lane == VecLane::I32 && vf.is_multiple_of(2) {
        let mut cur = b.push_inst(
            Inst::VecConst {
                imm: 1i64 << 32,
                kind: StoreKind::I64,
                bytes,
            },
            false,
        );
        for q in 1..(vf / 2) {
            let lo = i64::from(2 * q);
            let hi = lo + 1;
            let pair = b.push_inst(Inst::Imm(lo | (hi << 32)), false);
            cur = b.push_inst(
                Inst::VecInsert {
                    vec: cur,
                    value: pair,
                    off: q * 8,
                    kind: StoreKind::I64,
                    bytes,
                },
                false,
            );
        }
        return cur;
    }
    let sk = lane.store_kind();
    let w = lane.bytes();
    let mut cur = b.push_inst(
        Inst::VecConst {
            imm: 0,
            kind: sk,
            bytes,
        },
        false,
    );
    for idx in 1..vf {
        let iv = b.push_inst(Inst::Imm(i64::from(idx)), false);
        cur = b.push_inst(
            Inst::VecInsert {
                vec: cur,
                value: iv,
                off: idx * w,
                kind: sk,
                bytes,
            },
            false,
        );
    }
    cur
}

fn emit_vec_extract_scalar(
    b: &mut Builder<'_>,
    vec_v: ValueId,
    lane: VecLane,
    bytes: u8,
    lane_idx: u8,
    extract_256: Option<u32>,
    hi128_cache: &mut BTreeMap<ValueId, ValueId>,
) -> ValueId {
    let byte_off = lane_idx * lane.bytes();
    let is_f32 = lane == VecLane::F32;
    let lkind = lane.load_kind();
    if bytes == 32
        && byte_off >= 16
        && let Some(ext_row) = extract_256
    {
        let hi = *hi128_cache.entry(vec_v).or_insert_with(|| {
            b.push_inst(
                Inst::SimdVal {
                    op: ext_row,
                    imm: Some(1),
                    args: vec![vec_v],
                },
                false,
            )
        });
        return b.push_inst(
            Inst::VecExtract {
                vec: hi,
                off: byte_off - 16,
                kind: lkind,
                bytes: 16,
            },
            is_f32,
        );
    }
    b.push_inst(
        Inst::VecExtract {
            vec: vec_v,
            off: byte_off,
            kind: lkind,
            bytes,
        },
        is_f32,
    )
}

fn emit_horiz_int_reduction(
    b: &mut Builder<'_>,
    hplan: HorizIntRedPlan,
    acc_lane: VecLane,
    op: BinOp,
    vec_acc: ValueId,
    ext_kind: LoadKind,
) -> ValueId {
    let mut v16 = if let Some(ext128) = hplan.extract128 {
        let lo = b.push_inst(
            Inst::SimdVal {
                op: ext128,
                imm: Some(0),
                args: vec![vec_acc],
            },
            false,
        );
        let hi = b.push_inst(
            Inst::SimdVal {
                op: ext128,
                imm: Some(1),
                args: vec![vec_acc],
            },
            false,
        );
        b.push_inst(hplan.op16.emit(acc_lane, 16, lo, hi), false)
    } else {
        vec_acc
    };

    if let Some(addv) = hplan.across16 {
        let reduced = b.push_inst(
            Inst::SimdVal {
                op: addv,
                imm: None,
                args: vec![v16],
            },
            false,
        );
        return b.push_inst(
            Inst::VecExtract {
                vec: reduced,
                off: 0,
                kind: ext_kind,
                bytes: 16,
            },
            false,
        );
    }

    if let Some((shift_row, is_a64_ext)) = hplan.byte_shift16 {
        let mut step = 8u8;
        while step >= acc_lane.bytes() {
            let args = if is_a64_ext {
                vec![v16, v16]
            } else {
                vec![v16]
            };
            let shifted = b.push_inst(
                Inst::SimdVal {
                    op: shift_row,
                    imm: Some(step),
                    args,
                },
                false,
            );
            v16 = b.push_inst(hplan.op16.emit(acc_lane, 16, v16, shifted), false);
            step /= 2;
        }
        return b.push_inst(
            Inst::VecExtract {
                vec: v16,
                off: 0,
                kind: ext_kind,
                bytes: 16,
            },
            false,
        );
    }

    let e0 = b.push_inst(
        Inst::VecExtract {
            vec: v16,
            off: 0,
            kind: LoadKind::I64,
            bytes: 16,
        },
        false,
    );
    let e1 = b.push_inst(
        Inst::VecExtract {
            vec: v16,
            off: 8,
            kind: LoadKind::I64,
            bytes: 16,
        },
        false,
    );
    b.push_inst(
        Inst::Binop {
            op,
            lhs: e0,
            rhs: e1,
        },
        false,
    )
}

fn apply_plan(func: &mut FunctionSsa, opts: &Options, plan: &LoopPlan) -> (BlockId, bool) {
    let exact_const_trip = plan.const_trip.filter(|&ct| {
        plan.runtime_checks.is_empty()
            && ct >= u64::from(plan.vf)
            && ct <= 0x4000_0000
            && ct.is_multiple_of(u64::from(plan.vf))
            && matches!(func.insts[plan.init as usize], Inst::Imm(a) if a >= 0)
            && matches!(plan.bound, BoundVal::Const(b) if b > 0 && b <= i64::from(i32::MAX))
            && plan.body_blocks.iter().all(|&bb| {
                func.blocks[bb as usize]
                    .inst_range
                    .clone()
                    .all(|pc| !func.insts[pc as usize].is_lifetime_marker())
            })
    });
    let idom = dominators(func);
    let dom = DomOrder::build(&idom);
    let holder = build_inst_holders(func);
    let extract_256 = (plan.bytes == 32)
        .then(|| crate::c5::simd::find(opts.target, opts.x86_features, Sem::Move, Form::Narrow, 32))
        .flatten();
    let body_op_set: BTreeSet<ValueId> = plan.ops.iter().map(|s| s.pc).collect();

    let mut ec = EmitCtx {
        pre: plan.pre,
        idom,
        dom,
        holder,
        body_op_set,
        dom_scalar_cache: BTreeMap::new(),
        splat_cache: BTreeMap::new(),
        const_cache: BTreeMap::new(),
        b: Builder {
            func,
            scope_block: plan.header,
        },
    };

    let guard_scalar = exact_const_trip
        .is_none()
        .then(|| (ec.b.new_block(), ec.b.new_block()));
    let alias_block = (!plan.runtime_checks.is_empty()).then(|| ec.b.new_block());
    let vec_pre = ec.b.new_block();
    let vec_body = ec.b.new_block();
    let vec_latch = ec.b.new_block();
    let vec_exit_tramp = ec.b.new_block();

    let elem_shift = plan.lane.bytes().trailing_zeros() as i64;
    let vf_i64 = i64::from(plan.vf);
    let min_trip = vf_i64 * 2;
    let init_is_zero = matches!(ec.b.func.insts[plan.init as usize], Inst::Imm(0));
    let has_mem = !plan.accesses.is_empty();

    let shape = VecLoopShape {
        exact_const_trip,
        guard_scalar,
        alias_block,
        vec_pre,
        vec_body,
        vec_latch,
        vec_exit_tramp,
        extract_256,
        elem_shift,
        vf_i64,
        min_trip,
        init_is_zero,
        has_mem,
    };
    let pre = emit_vec_preheader(&mut ec, opts, plan, &shape);
    let body = emit_vec_body_ops(&mut ec, opts, plan, &shape, pre);
    let tail = emit_vec_body_tail(&mut ec, opts, plan, &shape, body);
    finish_vec_loop(ec, opts, plan, &shape, tail)
}

/// The blocks and the trip shape of a vector loop [`apply_plan`] emits.
#[derive(Clone, Copy)]
struct VecLoopShape {
    exact_const_trip: Option<u64>,
    guard_scalar: Option<(BlockId, BlockId)>,
    alias_block: Option<BlockId>,
    vec_pre: BlockId,
    vec_body: BlockId,
    vec_latch: BlockId,
    vec_exit_tramp: BlockId,
    extract_256: Option<u32>,
    elem_shift: i64,
    vf_i64: i64,
    min_trip: i64,
    init_is_zero: bool,
    has_mem: bool,
}

/// What the vector preheader leaves for the body.
struct PreheaderOut {
    acc_start_base: Vec<ValueId>,
    byte_end: ValueId,
    iv_step_inits: BTreeMap<(VecLane, u8), (ValueId, ValueId)>,
    red_vec_inits: Vec<ValueId>,
    vec_end: ValueId,
    zero_iv: Option<ValueId>,
}

/// What the vector body's phis and operations leave for its tail.
struct BodyOut {
    byte_end: ValueId,
    byte_iv_phi: Option<ValueId>,
    elem_iv_phi: Option<ValueId>,
    iv_step_inits: BTreeMap<(VecLane, u8), (ValueId, ValueId)>,
    iv_vec_phis: BTreeMap<(VecLane, u8), ValueId>,
    red_body_phis: Vec<ValueId>,
    red_vec_inits: Vec<ValueId>,
    vb_start: u32,
    vec_end: ValueId,
    vec_val: BTreeMap<ValueId, ValueId>,
}

/// What the vector body leaves for the latch and the exit.
struct TailOut {
    byte_end: ValueId,
    byte_iv_next: Option<ValueId>,
    byte_iv_phi: Option<ValueId>,
    elem_iv_next: Option<ValueId>,
    elem_iv_phi: Option<ValueId>,
    iv_vec_nexts: Vec<(ValueId, ValueId)>,
    red_body_nexts: Vec<ValueId>,
    red_body_phis: Vec<ValueId>,
    vec_end: ValueId,
}

fn emit_vec_preheader(
    ec: &mut EmitCtx<'_>,
    _opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
) -> PreheaderOut {
    let VecLoopShape {
        exact_const_trip,
        guard_scalar,
        alias_block,
        vec_pre,
        vec_body,
        elem_shift,
        vf_i64,
        min_trip,
        init_is_zero,
        has_mem,
        ..
    } = *shape;
    let n_iters = if let Some((guard_trip, scalar_pre_tramp)) = guard_scalar {
        let guard_start = ec.b.func.insts.len() as u32;
        let bound_val = match plan.bound {
            BoundVal::LowU32(value) => ec.b.push_inst(
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: value,
                    rhs_imm: 0xffff_ffff,
                },
                false,
            ),
            BoundVal::Value(bv) => bv,
            BoundVal::Const(c) => ec.b.push_inst(Inst::Imm(c), false),
        };
        let (ok_trip, n_iters) = if init_is_zero {
            let ge_op = if plan.is_unsigned {
                BinOp::Uge
            } else {
                BinOp::Ge
            };
            let ok = ec.b.push_inst(
                Inst::BinopI {
                    op: ge_op,
                    lhs: bound_val,
                    rhs_imm: min_trip,
                },
                false,
            );
            (ok, bound_val)
        } else {
            let lt_op = if plan.is_unsigned {
                BinOp::Ult
            } else {
                BinOp::Lt
            };
            let cmp_pos = ec.b.push_inst(
                Inst::Binop {
                    op: lt_op,
                    lhs: plan.init,
                    rhs: bound_val,
                },
                false,
            );
            let diff = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Sub,
                    lhs: bound_val,
                    rhs: plan.init,
                },
                false,
            );
            let cmp_vf = ec.b.push_inst(
                Inst::BinopI {
                    op: BinOp::Uge,
                    lhs: diff,
                    rhs_imm: min_trip,
                },
                false,
            );
            let ok = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::And,
                    lhs: cmp_pos,
                    rhs: cmp_vf,
                },
                false,
            );
            (ok, diff)
        };
        let after_guard = alias_block.unwrap_or(vec_pre);
        ec.b.seal_block(
            guard_trip,
            guard_start,
            Terminator::Bz {
                cond: ok_trip,
                target: scalar_pre_tramp,
                fall_through: after_guard,
            },
        );
        n_iters
    } else {
        NO_VALUE
    };

    let pre_calc_start = ec.b.func.insts.len() as u32;
    let vec_iters = if let Some(ct) = exact_const_trip {
        ec.b.push_inst(Inst::Imm(ct as i64), false)
    } else {
        ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::And,
                lhs: n_iters,
                rhs_imm: !(vf_i64 - 1),
            },
            false,
        )
    };
    let byte_end = if !has_mem || elem_shift == 0 {
        vec_iters
    } else if let Some(ct) = exact_const_trip {
        ec.b.push_inst(Inst::Imm((ct as i64) << elem_shift), false)
    } else {
        ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: vec_iters,
                rhs_imm: elem_shift,
            },
            false,
        )
    };
    let init_byte_off = if !has_mem || init_is_zero {
        None
    } else if elem_shift == 0 {
        Some(plan.init)
    } else {
        Some(ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: plan.init,
                rhs_imm: elem_shift,
            },
            false,
        ))
    };

    let mut base_map: BTreeMap<BaseDispKey, ValueId> = BTreeMap::new();
    let mut acc_start_base: Vec<ValueId> = Vec::with_capacity(plan.accesses.len());
    for acc in &plan.accesses {
        let key = (acc.base.canonical_key(), acc.disp);
        if let Some(&sb) = base_map.get(&key) {
            acc_start_base.push(sb);
            continue;
        }
        let mut terms = acc.base.terms.clone();
        let mut need_ibo = init_byte_off;
        if !init_is_zero
            && let Some(pos) = terms.iter().position(|&(tv, sh, neg)| {
                neg && sh == elem_shift as u8 && strip_copy_nsw(ec.b.func, tv) == plan.init
            })
        {
            terms.swap_remove(pos);
            need_ibo = None;
        }
        // Emit positive terms before negative ones so `cur` starts from a base pointer.
        terms.sort_by_key(|&(_, _, neg)| neg);
        let mut cur: Option<ValueId> = None;
        for (tv, sh, is_neg) in terms {
            let dv = ec.ensure_scalar(tv);
            let scaled = if sh == 0 {
                dv
            } else {
                ec.b.push_inst(
                    Inst::BinopI {
                        op: BinOp::Shl,
                        lhs: dv,
                        rhs_imm: i64::from(sh),
                    },
                    false,
                )
            };
            cur = Some(match (cur, is_neg) {
                (None, false) => scaled,
                (None, true) => ec.b.push_inst(Inst::Neg(scaled), false),
                (Some(prev), false) => ec.b.push_inst(
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: prev,
                        rhs: scaled,
                    },
                    false,
                ),
                (Some(prev), true) => ec.b.push_inst(
                    Inst::Binop {
                        op: BinOp::Sub,
                        lhs: prev,
                        rhs: scaled,
                    },
                    false,
                ),
            });
        }
        let mut sb = cur.expect("non-empty base");
        if let Some(ibo) = need_ibo {
            sb = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: sb,
                    rhs: ibo,
                },
                false,
            );
        }
        if acc.disp > 0 {
            sb = ec.b.push_inst(
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: sb,
                    rhs_imm: acc.disp,
                },
                false,
            );
        } else if acc.disp < 0 {
            sb = ec.b.push_inst(
                Inst::BinopI {
                    op: BinOp::Sub,
                    lhs: sb,
                    rhs_imm: acc.disp.wrapping_neg(),
                },
                false,
            );
        }
        base_map.insert(key, sb);
        acc_start_base.push(sb);
    }

    let vec_pre_start = if let Some(ab) = alias_block {
        let mut all_ok: Option<ValueId> = None;
        for &(wi, oi) in &plan.runtime_checks {
            let sw = acc_start_base[wi];
            let so = acc_start_base[oi];
            let ew = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: sw,
                    rhs: byte_end,
                },
                false,
            );
            let eo = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: so,
                    rhs: byte_end,
                },
                false,
            );
            let c1 = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Ule,
                    lhs: ew,
                    rhs: so,
                },
                false,
            );
            let c2 = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Ule,
                    lhs: eo,
                    rhs: sw,
                },
                false,
            );
            let pair_ok = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Or,
                    lhs: c1,
                    rhs: c2,
                },
                false,
            );
            all_ok = Some(match all_ok {
                None => pair_ok,
                Some(prev) => ec.b.push_inst(
                    Inst::Binop {
                        op: BinOp::And,
                        lhs: prev,
                        rhs: pair_ok,
                    },
                    false,
                ),
            });
        }
        let (_, scalar_pre_tramp) = guard_scalar.expect("guard_scalar present");
        ec.b.seal_block(
            ab,
            pre_calc_start,
            Terminator::Bz {
                cond: all_ok.expect("non-empty runtime_checks"),
                target: scalar_pre_tramp,
                fall_through: vec_pre,
            },
        );
        ec.b.func.insts.len() as u32
    } else {
        pre_calc_start
    };

    let vec_end = if init_is_zero {
        vec_iters
    } else {
        ec.b.push_inst(
            Inst::Binop {
                op: BinOp::Add,
                lhs: plan.init,
                rhs: vec_iters,
            },
            false,
        )
    };
    let zero_iv = has_mem.then(|| ec.b.push_inst(Inst::Imm(0), false));

    let mut iv_step_inits: BTreeMap<(VecLane, u8), (ValueId, ValueId)> = BTreeMap::new();
    for sop in &plan.ops {
        let (pc, lane, bytes) = (sop.pc, sop.lane, sop.bytes);
        match sop.op {
            VecOp::IvStep => {
                if let alloc::collections::btree_map::Entry::Vacant(e) =
                    iv_step_inits.entry((lane, bytes))
                {
                    let base_step = emit_step_vec(&mut ec.b, lane, bytes, plan.vf);
                    let init_vec = if init_is_zero {
                        base_step
                    } else {
                        let init_splat = ec.b.push_inst(
                            Inst::VecSplat {
                                value: plan.init,
                                kind: lane.store_kind(),
                                bytes,
                            },
                            false,
                        );
                        ec.b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::Add,
                                lane,
                                bytes,
                                lhs: init_splat,
                                rhs: base_step,
                            },
                            false,
                        )
                    };
                    let step_vf = ec.const_vec(bytes, lane.store_kind(), vf_i64);
                    e.insert((init_vec, step_vf));
                }
            }
            VecOp::Load { .. } => {}
            VecOp::Forward { src } => ec.prep_invariant(src, lane, bytes),
            VecOp::SignBiasShr { lhs, .. } => ec.prep_invariant(lhs, lane, bytes),
            VecOp::Int32ToFp { src_bytes, src, .. } => {
                ec.prep_invariant(src, VecLane::I32, src_bytes);
            }
            VecOp::SelectCmp {
                cmp_lane,
                cmp_plan,
                cmp_lhs,
                cmp_rhs,
                cmp_rhs_imm,
                v_true,
                v_false,
                ..
            } => {
                ec.prep_cmp_mask(cmp_lane, bytes, cmp_plan, cmp_lhs, cmp_rhs, cmp_rhs_imm);
                ec.prep_invariant(v_true, lane, bytes);
                ec.prep_invariant(v_false, lane, bytes);
            }
            VecOp::Unary { plan: uplan, src } => {
                ec.prep_invariant(src, lane, bytes);
                if let Some((sk, imm)) = uplan.aux_const(lane) {
                    ec.const_vec(bytes, sk, imm);
                }
            }
            VecOp::Binary { lhs, rhs, .. } => {
                ec.prep_invariant(lhs, lane, bytes);
                if rhs == NO_VALUE {
                    if let Inst::BinopI { rhs_imm, .. } = ec.b.func.insts[pc as usize] {
                        ec.const_vec(bytes, lane.store_kind(), rhs_imm);
                    }
                } else {
                    ec.prep_invariant(rhs, lane, bytes);
                }
            }
            VecOp::Simd {
                vec_args,
                n_vec,
                scalar_arg,
                ..
            } => {
                for &u in &vec_args[..usize::from(n_vec)] {
                    ec.prep_invariant(u, lane, bytes);
                }
                if scalar_arg != NO_VALUE {
                    ec.ensure_scalar(scalar_arg);
                }
            }
            VecOp::Store { val, .. } => ec.prep_invariant(val, lane, bytes),
        }
    }

    let mut red_vec_inits: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for red in &plan.reductions {
        match red.kind {
            ReductionKind::IntAssoc { op, feed, .. } => {
                ec.prep_invariant(feed, red.lane, red.bytes);
                let ident = if op == BinOp::And { -1 } else { 0 };
                let iv = ec.const_vec(red.bytes, red.lane.store_kind(), ident);
                red_vec_inits.push(iv);
            }
            ReductionKind::ByteWiden { src, .. } => {
                match src {
                    ByteWidenSource::UnsignedVal(feed) => {
                        ec.prep_invariant(feed, VecLane::I8, red.bytes);
                    }
                    ByteWidenSource::CondCount { .. } => {
                        let (cplan, clhs, crhs, cimm) = red.cond_cmp.expect("cond_cmp present");
                        ec.prep_cmp_mask(VecLane::I8, red.bytes, cplan, clhs, crhs, cimm);
                        ec.const_vec(red.bytes, StoreKind::I8, 1);
                    }
                }
                let iv = ec.const_vec(red.bytes, StoreKind::I64, 0);
                red_vec_inits.push(iv);
            }
            ReductionKind::OrderedFpFma { a, b: fb, .. } => {
                ec.prep_invariant(a, red.lane, red.bytes);
                ec.prep_invariant(fb, red.lane, red.bytes);
                red_vec_inits.push(red.init);
            }
            ReductionKind::OrderedFpAddSub { term, .. } => {
                ec.prep_invariant(term, red.lane, red.bytes);
                red_vec_inits.push(red.init);
            }
        }
    }

    ec.b.seal_block(vec_pre, vec_pre_start, Terminator::Jmp(vec_body));

    if let Some((_, scalar_pre_tramp)) = guard_scalar {
        let spt_pos = ec.b.func.insts.len() as u32;
        ec.b.seal_block(scalar_pre_tramp, spt_pos, Terminator::Jmp(plan.header));
    }

    PreheaderOut {
        acc_start_base,
        byte_end,
        iv_step_inits,
        red_vec_inits,
        vec_end,
        zero_iv,
    }
}

fn emit_vec_body_ops(
    ec: &mut EmitCtx<'_>,
    _opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
    input: PreheaderOut,
) -> BodyOut {
    let VecLoopShape {
        vec_pre, has_mem, ..
    } = *shape;
    let PreheaderOut {
        acc_start_base,
        byte_end,
        iv_step_inits,
        red_vec_inits,
        vec_end,
        zero_iv,
    } = input;
    // Emit `vec_body`: phis come first.
    let vb_start = ec.b.func.insts.len() as u32;
    let byte_iv_phi = zero_iv.map(|ziv| {
        ec.b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, ziv)],
                kind: LoadKind::I64,
            },
            false,
        )
    });
    let elem_iv_phi = (!has_mem).then(|| {
        ec.b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, plan.init)],
                kind: LoadKind::I64,
            },
            false,
        )
    });
    let mut iv_vec_phis: BTreeMap<(VecLane, u8), ValueId> = BTreeMap::new();
    for (&(lane, bytes), &(init_vec, _)) in &iv_step_inits {
        let pkind = vec_load_kind(bytes).expect("vec phi kind");
        let phi_id = ec.b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, init_vec)],
                kind: pkind,
            },
            false,
        );
        iv_vec_phis.insert((lane, bytes), phi_id);
    }
    let mut red_body_phis: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for (ri, red) in plan.reductions.iter().enumerate() {
        let (pkind, is_f32) = match red.kind {
            ReductionKind::IntAssoc { .. } | ReductionKind::ByteWiden { .. } => {
                (vec_load_kind(red.bytes).expect("vec phi kind"), false)
            }
            ReductionKind::OrderedFpFma { .. } | ReductionKind::OrderedFpAddSub { .. } => {
                (red.phi_kind, red.lane == VecLane::F32)
            }
        };
        let rphi = ec.b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, red_vec_inits[ri])],
                kind: pkind,
            },
            is_f32,
        );
        red_body_phis.push(rphi);
    }

    let mut vec_val: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    let mut body_addr_cache: BTreeMap<ValueId, ValueId> = BTreeMap::new();

    for sop in &plan.ops {
        let (pc, lane, bytes) = (sop.pc, sop.lane, sop.bytes);
        match sop.op {
            VecOp::IvStep => {
                vec_val.insert(pc, iv_vec_phis[&(lane, bytes)]);
            }
            VecOp::Load { mem_idx } => {
                let sb = acc_start_base[mem_idx];
                let biv = byte_iv_phi.expect("byte_iv_phi present");
                let addr = *body_addr_cache.entry(sb).or_insert_with(|| {
                    ec.b.push_inst(
                        Inst::Binop {
                            op: BinOp::Add,
                            lhs: sb,
                            rhs: biv,
                        },
                        false,
                    )
                });
                let lv = ec.b.push_inst(
                    Inst::Load {
                        addr,
                        disp: 0,
                        kind: vec_load_kind(bytes).expect("vec load kind"),
                        volatile: false,
                        align: plan.accesses[mem_idx].align,
                        pc_rel: false,
                    },
                    false,
                );
                vec_val.insert(pc, lv);
            }
            VecOp::Forward { src } => {
                let sv = ec.resolve_vec(src, lane, bytes, &vec_val);
                vec_val.insert(pc, sv);
            }
            VecOp::SignBiasShr {
                sar31_row,
                shr_row,
                shr_imm,
                lhs,
            } => {
                let lv = ec.resolve_vec(lhs, lane, bytes, &vec_val);
                let sign_mask = ec.b.push_inst(
                    Inst::SimdVal {
                        op: sar31_row,
                        imm: Some(31),
                        args: vec![lv],
                    },
                    false,
                );
                let bias = ec.b.push_inst(
                    Inst::SimdVal {
                        op: shr_row,
                        imm: Some(shr_imm),
                        args: vec![sign_mask],
                    },
                    false,
                );
                vec_val.insert(pc, bias);
            }
            VecOp::Int32ToFp {
                src_bytes,
                plan: cplan,
                src,
            } => {
                let sv = ec.resolve_vec(src, VecLane::I32, src_bytes, &vec_val);
                let res = match cplan {
                    Int32ToFpPlan::SingleRow(row) => ec.b.push_inst(
                        Inst::SimdVal {
                            op: row,
                            imm: None,
                            args: vec![sv],
                        },
                        false,
                    ),
                    Int32ToFpPlan::A64SshllScvtf { sshll_2s, scvtf_2d } => {
                        let wide = ec.b.push_inst(
                            Inst::SimdVal {
                                op: sshll_2s,
                                imm: Some(0),
                                args: vec![sv],
                            },
                            false,
                        );
                        ec.b.push_inst(
                            Inst::SimdVal {
                                op: scvtf_2d,
                                imm: None,
                                args: vec![wide],
                            },
                            false,
                        )
                    }
                    Int32ToFpPlan::X86Widen4I32ToF64 {
                        cvtdq2pd,
                        pshufd,
                        zext256,
                        insert128,
                    } => {
                        let lo = ec.b.push_inst(
                            Inst::SimdVal {
                                op: cvtdq2pd,
                                imm: None,
                                args: vec![sv],
                            },
                            false,
                        );
                        let hi_i32 = ec.b.push_inst(
                            Inst::SimdVal {
                                op: pshufd,
                                imm: Some(0x4E),
                                args: vec![sv],
                            },
                            false,
                        );
                        let hi = ec.b.push_inst(
                            Inst::SimdVal {
                                op: cvtdq2pd,
                                imm: None,
                                args: vec![hi_i32],
                            },
                            false,
                        );
                        let lo256 = ec.b.push_inst(
                            Inst::SimdVal {
                                op: zext256,
                                imm: None,
                                args: vec![lo],
                            },
                            false,
                        );
                        ec.b.push_inst(
                            Inst::SimdVal {
                                op: insert128,
                                imm: Some(1),
                                args: vec![lo256, hi],
                            },
                            false,
                        )
                    }
                    Int32ToFpPlan::X86Join8I32ToF32 {
                        cvtdq2ps,
                        extract128,
                        zext256,
                        insert128,
                    } => {
                        let lo_i = ec.b.push_inst(
                            Inst::SimdVal {
                                op: extract128,
                                imm: Some(0),
                                args: vec![sv],
                            },
                            false,
                        );
                        let hi_i = ec.b.push_inst(
                            Inst::SimdVal {
                                op: extract128,
                                imm: Some(1),
                                args: vec![sv],
                            },
                            false,
                        );
                        let lo_f = ec.b.push_inst(
                            Inst::SimdVal {
                                op: cvtdq2ps,
                                imm: None,
                                args: vec![lo_i],
                            },
                            false,
                        );
                        let hi_f = ec.b.push_inst(
                            Inst::SimdVal {
                                op: cvtdq2ps,
                                imm: None,
                                args: vec![hi_i],
                            },
                            false,
                        );
                        let lo256 = ec.b.push_inst(
                            Inst::SimdVal {
                                op: zext256,
                                imm: None,
                                args: vec![lo_f],
                            },
                            false,
                        );
                        ec.b.push_inst(
                            Inst::SimdVal {
                                op: insert128,
                                imm: Some(1),
                                args: vec![lo256, hi_f],
                            },
                            false,
                        )
                    }
                };
                vec_val.insert(pc, res);
            }
            VecOp::SelectCmp {
                cmp_lane,
                cmp_plan,
                blend_plan,
                cmp_lhs,
                cmp_rhs,
                cmp_rhs_imm,
                v_true,
                v_false,
            } => {
                let mask = ec.emit_cmp_mask(
                    cmp_lane,
                    bytes,
                    cmp_plan,
                    cmp_lhs,
                    cmp_rhs,
                    cmp_rhs_imm,
                    &vec_val,
                );
                let vt = ec.resolve_vec(v_true, lane, bytes, &vec_val);
                let vf_v = ec.resolve_vec(v_false, lane, bytes, &vec_val);
                let blended = ec.b.push_inst(blend_plan.emit(mask, vt, vf_v), false);
                vec_val.insert(pc, blended);
            }
            VecOp::Unary { plan: uplan, src } => {
                let sv = ec.resolve_vec(src, lane, bytes, &vec_val);
                let aux = uplan
                    .aux_const(lane)
                    .map(|(sk, imm)| ec.const_cache[&(sk.bytes(), bytes, imm)]);
                let res = ec.b.push_inst(uplan.emit(lane, bytes, sv, aux), false);
                vec_val.insert(pc, res);
            }
            VecOp::Binary {
                plan: bplan,
                lhs,
                rhs,
            } => {
                let lv = ec.resolve_vec(lhs, lane, bytes, &vec_val);
                let rv = if rhs == NO_VALUE {
                    let Inst::BinopI { rhs_imm, .. } = ec.b.func.insts[pc as usize] else {
                        unreachable!("BinopI expected");
                    };
                    ec.const_cache[&(lane.bytes(), bytes, rhs_imm)]
                } else {
                    ec.resolve_vec(rhs, lane, bytes, &vec_val)
                };
                let res = ec.b.push_inst(bplan.emit(lane, bytes, lv, rv), false);
                vec_val.insert(pc, res);
            }
            VecOp::Simd {
                row,
                imm,
                vec_args,
                n_vec,
                scalar_arg,
            } => {
                let mut args: Vec<ValueId> = Vec::with_capacity(usize::from(n_vec) + 1);
                for &u in &vec_args[..usize::from(n_vec)] {
                    args.push(ec.resolve_vec(u, lane, bytes, &vec_val));
                }
                if scalar_arg != NO_VALUE {
                    let sv = ec
                        .dom_scalar_cache
                        .get(&scalar_arg)
                        .copied()
                        .unwrap_or(scalar_arg);
                    args.push(sv);
                }
                let res = ec.b.push_inst(Inst::SimdVal { op: row, imm, args }, false);
                vec_val.insert(pc, res);
            }
            VecOp::Store { mem_idx, val } => {
                let sb = acc_start_base[mem_idx];
                let biv = byte_iv_phi.expect("byte_iv_phi present");
                let addr = *body_addr_cache.entry(sb).or_insert_with(|| {
                    ec.b.push_inst(
                        Inst::Binop {
                            op: BinOp::Add,
                            lhs: sb,
                            rhs: biv,
                        },
                        false,
                    )
                });
                let vv = ec.resolve_vec(val, lane, bytes, &vec_val);
                ec.b.push_inst(
                    Inst::Store {
                        addr,
                        disp: 0,
                        value: vv,
                        kind: vec_store_kind(bytes).expect("vec store kind"),
                        volatile: false,
                        align: plan.accesses[mem_idx].align,
                        pc_rel: false,
                    },
                    false,
                );
            }
        }
    }

    BodyOut {
        byte_end,
        byte_iv_phi,
        elem_iv_phi,
        iv_step_inits,
        iv_vec_phis,
        red_body_phis,
        red_vec_inits,
        vb_start,
        vec_end,
        vec_val,
    }
}

fn emit_vec_body_tail(
    ec: &mut EmitCtx<'_>,
    _opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
    input: BodyOut,
) -> TailOut {
    let VecLoopShape {
        vec_body,
        vec_latch,
        extract_256,
        vf_i64,
        ..
    } = *shape;
    let BodyOut {
        byte_end,
        byte_iv_phi,
        elem_iv_phi,
        iv_step_inits,
        iv_vec_phis,
        red_body_phis,
        red_vec_inits,
        vb_start,
        vec_end,
        vec_val,
    } = input;
    let mut hi128_cache: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    let mut red_body_nexts: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for (ri, red) in plan.reductions.iter().enumerate() {
        let cur_acc = red_body_phis[ri];
        let next_acc = match red.kind {
            ReductionKind::IntAssoc { feed, .. } => {
                let fv = ec.resolve_vec(feed, red.lane, red.bytes, &vec_val);
                let bplan = red.int_vec_op.expect("int_vec_op present");
                ec.b.push_inst(bplan.emit(red.lane, red.bytes, cur_acc, fv), false)
            }
            ReductionKind::ByteWiden { src, .. } => {
                let byte_v = match src {
                    ByteWidenSource::UnsignedVal(feed) => {
                        ec.resolve_vec(feed, VecLane::I8, red.bytes, &vec_val)
                    }
                    ByteWidenSource::CondCount { .. } => {
                        let (cplan, clhs, crhs, cimm) = red.cond_cmp.expect("cond_cmp present");
                        let mask = ec.emit_cmp_mask(
                            VecLane::I8,
                            red.bytes,
                            cplan,
                            clhs,
                            crhs,
                            cimm,
                            &vec_val,
                        );
                        let ones_b = ec.const_cache[&(1, red.bytes, 1)];
                        ec.b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::And,
                                lane: VecLane::I8,
                                bytes: red.bytes,
                                lhs: mask,
                                rhs: ones_b,
                            },
                            false,
                        )
                    }
                };
                match red.byte_widen_plan.expect("byte_widen_plan present") {
                    ByteWidenAccPlan::X86Sad { psadbw, add_i64 } => {
                        let zero_v = red_vec_inits[ri];
                        let sad = ec.b.push_inst(
                            Inst::SimdVal {
                                op: psadbw,
                                imm: None,
                                args: vec![byte_v, zero_v],
                            },
                            false,
                        );
                        ec.b.push_inst(add_i64.emit(VecLane::I64, red.bytes, cur_acc, sad), false)
                    }
                    ByteWidenAccPlan::A64Uadalp {
                        uaddlp_8,
                        uaddlp_16,
                        uadalp_32,
                    } => {
                        let h = ec.b.push_inst(
                            Inst::SimdVal {
                                op: uaddlp_8,
                                imm: None,
                                args: vec![byte_v],
                            },
                            false,
                        );
                        let s = ec.b.push_inst(
                            Inst::SimdVal {
                                op: uaddlp_16,
                                imm: None,
                                args: vec![h],
                            },
                            false,
                        );
                        ec.b.push_inst(
                            Inst::SimdVal {
                                op: uadalp_32,
                                imm: None,
                                args: vec![cur_acc, s],
                            },
                            false,
                        )
                    }
                }
            }
            ReductionKind::OrderedFpFma {
                a,
                b: fb,
                neg_product,
            } => {
                let va = ec.resolve_vec(a, red.lane, red.bytes, &vec_val);
                let vb = ec.resolve_vec(fb, red.lane, red.bytes, &vec_val);
                let is_f32 = red.lane == VecLane::F32;
                // Extract higher lanes before lane 0 so `va` and `vb` die at lane 0's
                // `VecExtract` and coalesce without extra `fmov` / `vmovap*` copies.
                let mut pairs = Vec::with_capacity(usize::from(plan.vf));
                for lidx in (0..plan.vf).rev() {
                    let sa = emit_vec_extract_scalar(
                        &mut ec.b,
                        va,
                        red.lane,
                        red.bytes,
                        lidx,
                        extract_256,
                        &mut hi128_cache,
                    );
                    let sb = emit_vec_extract_scalar(
                        &mut ec.b,
                        vb,
                        red.lane,
                        red.bytes,
                        lidx,
                        extract_256,
                        &mut hi128_cache,
                    );
                    pairs.push((sa, sb));
                }
                pairs.reverse();
                let mut acc_s = cur_acc;
                for (sa, sb) in pairs {
                    acc_s = ec.b.push_inst(
                        Inst::Fma {
                            a: sa,
                            b: sb,
                            c: acc_s,
                            neg_product,
                            neg_addend: false,
                        },
                        is_f32,
                    );
                }
                acc_s
            }
            ReductionKind::OrderedFpAddSub { term, is_sub } => {
                let vt = ec.resolve_vec(term, red.lane, red.bytes, &vec_val);
                let is_f32 = red.lane == VecLane::F32;
                let sop = if is_sub { BinOp::Fsub } else { BinOp::Fadd };
                let mut lanes = Vec::with_capacity(usize::from(plan.vf));
                for lidx in (0..plan.vf).rev() {
                    lanes.push(emit_vec_extract_scalar(
                        &mut ec.b,
                        vt,
                        red.lane,
                        red.bytes,
                        lidx,
                        extract_256,
                        &mut hi128_cache,
                    ));
                }
                lanes.reverse();
                let mut acc_s = cur_acc;
                for st in lanes {
                    acc_s = ec.b.push_inst(
                        Inst::Binop {
                            op: sop,
                            lhs: acc_s,
                            rhs: st,
                        },
                        is_f32,
                    );
                }
                acc_s
            }
        };
        red_body_nexts.push(next_acc);
    }

    let mut iv_vec_nexts: Vec<(ValueId, ValueId)> = Vec::with_capacity(iv_vec_phis.len());
    for (&(lane, bytes), &iv_phi) in &iv_vec_phis {
        let (_, step_vf) = iv_step_inits[&(lane, bytes)];
        let next_iv = ec.b.push_inst(
            Inst::VecBinop {
                op: BinOp::Add,
                lane,
                bytes,
                lhs: iv_phi,
                rhs: step_vf,
            },
            false,
        );
        iv_vec_nexts.push((iv_phi, next_iv));
    }
    let byte_iv_next = byte_iv_phi.map(|biv| {
        ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::Add,
                lhs: biv,
                rhs_imm: i64::from(plan.bytes),
            },
            false,
        )
    });
    let elem_iv_next = elem_iv_phi.map(|eiv| {
        ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::Add,
                lhs: eiv,
                rhs_imm: vf_i64,
            },
            false,
        )
    });
    ec.b.seal_block(vec_body, vb_start, Terminator::Jmp(vec_latch));

    TailOut {
        byte_end,
        byte_iv_next,
        byte_iv_phi,
        elem_iv_next,
        elem_iv_phi,
        iv_vec_nexts,
        red_body_nexts,
        red_body_phis,
        vec_end,
    }
}

fn finish_vec_loop(
    mut ec: EmitCtx<'_>,
    _opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
    input: TailOut,
) -> (BlockId, bool) {
    let VecLoopShape {
        guard_scalar,
        vec_pre,
        vec_body,
        vec_latch,
        vec_exit_tramp,
        ..
    } = *shape;
    let TailOut {
        byte_end,
        byte_iv_next,
        byte_iv_phi,
        elem_iv_next,
        elem_iv_phi,
        iv_vec_nexts,
        red_body_nexts,
        red_body_phis,
        vec_end,
    } = input;
    let vl_start = ec.b.func.insts.len() as u32;
    let vec_cond = if let Some(bnext) = byte_iv_next {
        ec.b.push_inst(
            Inst::Binop {
                op: BinOp::Ne,
                lhs: bnext,
                rhs: byte_end,
            },
            false,
        )
    } else {
        ec.b.push_inst(
            Inst::Binop {
                op: BinOp::Ne,
                lhs: elem_iv_next.expect("elem_iv_next present"),
                rhs: vec_end,
            },
            false,
        )
    };
    ec.b.seal_block(
        vec_latch,
        vl_start,
        Terminator::Bnz {
            cond: vec_cond,
            target: vec_body,
            fall_through: vec_exit_tramp,
        },
    );

    let vet_start = ec.b.func.insts.len() as u32;
    let mut red_exit_scalars: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for (ri, red) in plan.reductions.iter().enumerate() {
        let next_v = red_body_nexts[ri];
        match red.kind {
            ReductionKind::IntAssoc { op, ext_kind, .. } => {
                let hplan = red.horiz_plan.expect("horiz_plan present");
                let h = emit_horiz_int_reduction(&mut ec.b, hplan, red.lane, op, next_v, ext_kind);
                let ident = if op == BinOp::And { -1 } else { 0 };
                let init_is_ident =
                    matches!(ec.b.func.insts[red.init as usize], Inst::Imm(c) if c == ident);
                let merged = if init_is_ident {
                    h
                } else {
                    let sum = ec.b.push_inst(
                        Inst::Binop {
                            op,
                            lhs: red.init,
                            rhs: h,
                        },
                        false,
                    );
                    if ext_kind != LoadKind::I64 {
                        ec.b.push_inst(
                            Inst::Extend {
                                value: sum,
                                kind: ext_kind,
                                nsw: false,
                            },
                            false,
                        )
                    } else {
                        sum
                    }
                };
                red_exit_scalars.push(merged);
            }
            ReductionKind::ByteWiden { ext_kind, .. } => {
                let hplan = red.horiz_plan.expect("horiz_plan present");
                let h = emit_horiz_int_reduction(
                    &mut ec.b,
                    hplan,
                    VecLane::I64,
                    BinOp::Add,
                    next_v,
                    LoadKind::I64,
                );
                let init_is_zero_r = matches!(ec.b.func.insts[red.init as usize], Inst::Imm(0));
                let sum = if init_is_zero_r {
                    h
                } else {
                    ec.b.push_inst(
                        Inst::Binop {
                            op: BinOp::Add,
                            lhs: red.init,
                            rhs: h,
                        },
                        false,
                    )
                };
                let merged = if ext_kind != LoadKind::I64 {
                    ec.b.push_inst(
                        Inst::Extend {
                            value: sum,
                            kind: ext_kind,
                            nsw: false,
                        },
                        false,
                    )
                } else {
                    sum
                };
                red_exit_scalars.push(merged);
            }
            ReductionKind::OrderedFpFma { .. } | ReductionKind::OrderedFpAddSub { .. } => {
                red_exit_scalars.push(next_v);
            }
        }
    }
    ec.b.seal_block(vec_exit_tramp, vet_start, Terminator::Jmp(plan.header));

    let func = ec.b.func;
    if let (Some(biv), Some(bnext)) = (byte_iv_phi, byte_iv_next)
        && let Inst::Phi { incoming, .. } = &mut func.insts[biv as usize]
    {
        incoming.push((vec_latch, bnext));
    }
    if let (Some(eiv), Some(enext)) = (elem_iv_phi, elem_iv_next)
        && let Inst::Phi { incoming, .. } = &mut func.insts[eiv as usize]
    {
        incoming.push((vec_latch, enext));
    }
    for (iv_phi, next_iv) in iv_vec_nexts {
        if let Inst::Phi { incoming, .. } = &mut func.insts[iv_phi as usize] {
            incoming.push((vec_latch, next_iv));
        }
    }
    for (ri, &rphi) in red_body_phis.iter().enumerate() {
        if let Inst::Phi { incoming, .. } = &mut func.insts[rphi as usize] {
            incoming.push((vec_latch, red_body_nexts[ri]));
        }
    }

    // The initial value dominates both new entries. Reuse it on the
    // vector edge for a phi with no live users.
    let results = core::iter::once((plan.iv_phi, vec_end))
        .chain(
            plan.reductions
                .iter()
                .zip(&red_exit_scalars)
                .map(|(red, &v)| (red.phi, v)),
        )
        .chain(plan.dead_phis.iter().copied());
    if let Some((guard_trip, scalar_pre_tramp)) = guard_scalar {
        func.blocks[plan.pre as usize].terminator = Terminator::Jmp(guard_trip);
        if let Some(p) = func.predicted.get_mut(plan.pre as usize) {
            *p = None;
        }
        for (phi, value) in results {
            if let Inst::Phi { incoming, .. } = &mut func.insts[phi as usize] {
                for (pb, _) in incoming.iter_mut() {
                    if *pb == plan.pre {
                        *pb = scalar_pre_tramp;
                    }
                }
                incoming.push((vec_exit_tramp, value));
            }
        }
        (vec_body, false)
    } else {
        func.blocks[plan.pre as usize].terminator = Terminator::Jmp(vec_pre);
        if let Some(p) = func.predicted.get_mut(plan.pre as usize) {
            *p = None;
        }
        let hdr_blk = &mut func.blocks[plan.header as usize];
        hdr_blk.terminator = Terminator::Jmp(plan.exit_block);
        if let Some(p) = func.predicted.get_mut(plan.header as usize) {
            *p = None;
        }
        for (phi, value) in results {
            if let Inst::Phi { incoming, .. } = &mut func.insts[phi as usize] {
                *incoming = vec![(vec_exit_tramp, value)];
            }
        }
        for &bb in &plan.body_blocks {
            func.blocks[bb as usize].terminator = Terminator::Unreachable;
        }
        (vec_body, true)
    }
}
