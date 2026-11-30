//! Counted-loop auto-vectorization over the shared SIMD rows (#2037).
//!
//! Recognizes innermost canonical counted loops (`for (i = init; i < bound; i++)`)
//! whose body executes unit-stride array loads/stores, `Select` blends,
//! associative integer reductions, ordered IEEE-754 floating-point reductions,
//! and `int -> float/double` index arithmetic (`spectral_norm`).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::Options;
use super::super::layout::{natural_loops, rpo_numbers};
use super::super::super::ssa::alias::Alias;
use super::super::super::ssa::mem2reg::{DomOrder, dominators, predecessors};
use super::target_ops::{
    BinPlan, BlendPlan, CmpMaskPlan, HorizIntRedPlan, Int32ToFpPlan, Lane, UnaryPlan,
    canonical_binop, find_fp_by_scalar_elem, lower_binop, lower_blend, lower_cmp_mask,
    lower_const_shift, lower_fma, lower_horiz_int_reduce, lower_int32_to_fp, lower_neg,
    lower_proven_narrow_shift, slp_widths, splat_cost, vec_const_cost, vec_load_kind,
    vec_store_kind,
};
use crate::c5::ir::{
    BinOp, Block, BlockId, FpCastKind, FunctionSsa, IndexExt, Inst, InstSrc, LoadKind, NO_VALUE,
    StoreKind, Terminator, ValueId, VecLane,
};
use crate::c5::simd::{Addend, FOp, Form, Sem};

const MAX_LOOPS_PER_FUNC: usize = 16;
const MAX_BODY_BLOCKS: usize = 3;
const MAX_RUNTIME_CHECKS: usize = 6;
const MAX_REDUCTIONS: usize = 4;
const MAX_ADDR_DEPTH: u32 = 8;
const NO_BLOCK: BlockId = BlockId::MAX;

type BaseKey = (Vec<ValueId>, Vec<(ValueId, u8)>);
type BaseDispKey = (BaseKey, i64);

pub(crate) fn run_one(func: &mut FunctionSsa, opts: &Options, objects: &[(i64, i64)]) -> usize {
    if opts.strict_align || func.blocks.len() < 3 {
        return 0;
    }
    let mut vectorized_headers: BTreeSet<BlockId> = BTreeSet::new();
    let mut count = 0usize;
    for _ in 0..MAX_LOOPS_PER_FUNC {
        let Some(plan) = find_best_loop(func, opts, objects, &vectorized_headers) else {
            break;
        };
        let orig_header = plan.header;
        let vec_header = apply_plan(func, &plan);
        vectorized_headers.insert(orig_header);
        vectorized_headers.insert(vec_header);
        count += 1;
    }
    if count > 0 {
        super::super::split_crit_edges::run(core::slice::from_mut(func));
    }
    count
}

#[derive(Clone, Debug)]
struct BaseExpr {
    terms: Vec<ValueId>,
    scaled_terms: Vec<(ValueId, u8)>,
}

impl BaseExpr {
    fn single(v: ValueId) -> Self {
        Self {
            terms: vec![v],
            scaled_terms: Vec::new(),
        }
    }

    fn canonical_key(&self) -> BaseKey {
        let mut t = self.terms.clone();
        t.sort_unstable();
        let mut s = self.scaled_terms.clone();
        s.sort_unstable();
        (t, s)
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
    lane: Lane,
}

#[derive(Clone, Copy, Debug)]
enum ReductionKind {
    IntAssoc {
        op: BinOp,
        feed: ValueId,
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
    lane: Lane,
    bytes: u8,
    kind: ReductionKind,
    int_vec_op: Option<BinPlan>,
    horiz_plan: Option<HorizIntRedPlan>,
}

#[derive(Clone, Debug)]
enum VecOp {
    IvStep {
        lane: Lane,
        bytes: u8,
    },
    Load {
        mem_idx: usize,
        bytes: u8,
    },
    Binary {
        lane: Lane,
        bytes: u8,
        plan: BinPlan,
        lhs: ValueId,
        rhs: ValueId,
    },
    ConstShift {
        lane: Lane,
        bytes: u8,
        row: u32,
        imm: u8,
        lhs: ValueId,
    },
    Unary {
        lane: Lane,
        bytes: u8,
        plan: UnaryPlan,
        src: ValueId,
    },
    Int32ToFp {
        src_bytes: u8,
        plan: Int32ToFpPlan,
        src: ValueId,
    },
    SelectCmp {
        lane: Lane,
        bytes: u8,
        cmp_lane: Lane,
        cmp_plan: CmpMaskPlan,
        blend_plan: BlendPlan,
        cmp_lhs: ValueId,
        cmp_rhs: ValueId,
        cmp_rhs_imm: Option<i64>,
        v_true: ValueId,
        v_false: ValueId,
    },
    Fma {
        lane: Lane,
        bytes: u8,
        row: u32,
        acc: ValueId,
        a: ValueId,
        b: ValueId,
    },
    FmaByElem {
        lane: Lane,
        bytes: u8,
        row: u32,
        acc: ValueId,
        vec_op: ValueId,
        scalar_op: ValueId,
    },
    MulByElem {
        lane: Lane,
        bytes: u8,
        row: u32,
        vec_op: ValueId,
        scalar_op: ValueId,
    },
    Forward {
        lane: Lane,
        bytes: u8,
        src: ValueId,
    },
    Store {
        mem_idx: usize,
        lane: Lane,
        bytes: u8,
        val: ValueId,
    },
}

struct LoopPlan {
    pre: BlockId,
    header: BlockId,
    latch: BlockId,
    iv_phi: ValueId,
    init: ValueId,
    bound: BoundVal,
    is_unsigned: bool,
    lane: Lane,
    bytes: u8,
    vf: u8,
    accesses: Vec<MemAccess>,
    runtime_checks: Vec<(usize, usize)>,
    reductions: Vec<PlannedReduction>,
    ops: Vec<(ValueId, VecOp)>,
}

#[derive(Clone, Copy, Debug)]
enum BoundVal {
    Value(ValueId),
    Const(i64),
}

struct LoopCandidate {
    pre: BlockId,
    header: BlockId,
    body_blocks: Vec<BlockId>,
    latch: BlockId,
    iv_phi: ValueId,
    init: ValueId,
    bound: BoundVal,
    is_unsigned: bool,
    header_reds: Vec<HeaderReduction>,
}

fn find_best_loop(
    func: &FunctionSsa,
    opts: &Options,
    objects: &[(i64, i64)],
    skip_headers: &BTreeSet<BlockId>,
) -> Option<LoopPlan> {
    let preds = predecessors(func);
    let idom = dominators(func);
    let dom = DomOrder::build(&idom);
    let rpo = rpo_numbers(func);
    let loops = natural_loops(func, &idom, &preds, &rpo);
    if loops.is_empty() {
        return None;
    }

    let holder = build_inst_holders(func);
    let use_blocks = build_use_blocks(func);
    let mut alias = Alias::new(func, objects);

    for (li, lp) in loops.iter().enumerate() {
        if skip_headers.contains(&lp.header) {
            continue;
        }
        let is_innermost = loops
            .iter()
            .enumerate()
            .all(|(oj, other)| oj == li || lp.body.binary_search(&other.header).is_err());
        if !is_innermost {
            continue;
        }
        let Some(cand) = analyze_loop_shape(func, lp.header, &lp.body, &preds, &idom, &dom, &holder)
        else {
            continue;
        };
        if let Some(plan) =
            plan_loop(func, opts, &cand, &idom, &dom, &holder, &use_blocks, &mut alias)
        {
            return Some(plan);
        }
    }
    None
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
    let mut uses: Vec<Vec<BlockId>> = vec![Vec::new(); func.insts.len()];
    for (b, blk) in func.blocks.iter().enumerate() {
        let bid = b as BlockId;
        for pc in blk.inst_range.clone() {
            func.insts[pc as usize].for_each_operand(|op| {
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
    preds: &[Vec<BlockId>],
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
    let (enter, _exit) = match (in_loop(target), in_loop(fall)) {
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
        if preds[cur as usize].as_slice() != [prev] {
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

    // Collect all 2-input phis in `header`: find the primary unit-step IV phi
    // that drives `cond`, and record up to `MAX_REDUCTIONS` candidate reduction phis.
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
                if !crate::c5::ir::is_divmod_op(*op) && !crate::c5::ir::is_fp_arith_op(*op) => {}
            _ => return None,
        }
    }
    if all_phis.is_empty() || all_phis.len() > MAX_REDUCTIONS + 1 {
        return None;
    }

    let mut chosen_iv: Option<(usize, BoundVal, bool)> = None;
    for (idx, &(pc, init, back, kind)) in all_phis.iter().enumerate() {
        if kind != LoadKind::I64 {
            continue;
        }
        let Some(step_kind) = match_iv_plus_one(func, back, pc) else {
            continue;
        };
        if let Some((bound, is_unsigned)) = match_header_bound(
            func,
            cond,
            continues_on_nonzero,
            pc,
            init,
            step_kind,
            pre,
            idom,
            dom,
            holder,
        ) {
            chosen_iv = Some((idx, bound, is_unsigned));
            break;
        }
    }
    let (iv_idx, bound, is_unsigned) = chosen_iv?;
    let (iv_phi, init, _, _) = all_phis[iv_idx];

    let mut header_reds = Vec::with_capacity(all_phis.len() - 1);
    for (idx, &(pc, r_init, r_back, r_kind)) in all_phis.iter().enumerate() {
        if idx == iv_idx {
            continue;
        }
        header_reds.push(HeaderReduction {
            phi: pc,
            init: r_init,
            back: r_back,
            phi_kind: r_kind,
        });
    }

    Some(LoopCandidate {
        pre,
        header,
        body_blocks,
        latch,
        iv_phi,
        init,
        bound,
        is_unsigned,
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

fn fits_i32(func: &FunctionSsa, v: ValueId) -> bool {
    match func.insts.get(v as usize) {
        Some(&Inst::Imm(c)) => i32::try_from(c).is_ok(),
        Some(
            Inst::ParamRef {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::Extend {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::Load {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::LoadLocal {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            },
        ) => true,
        _ => false,
    }
}

fn bound_fits_i32(func: &FunctionSsa, bound: BoundVal) -> bool {
    match bound {
        BoundVal::Const(c) => i32::try_from(c).is_ok(),
        BoundVal::Value(bv) => fits_i32(func, bv),
    }
}

fn fits_u32(func: &FunctionSsa, v: ValueId) -> bool {
    match func.insts.get(v as usize) {
        Some(&Inst::Imm(c)) => (0..=i64::from(u32::MAX)).contains(&c),
        Some(
            Inst::ParamRef {
                kind: LoadKind::U32 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::Extend {
                kind: LoadKind::U32 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::Load {
                kind: LoadKind::U32 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::LoadLocal {
                kind: LoadKind::U32 | LoadKind::U16 | LoadKind::U8,
                ..
            },
        ) => true,
        _ => false,
    }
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
    mut cond: ValueId,
    mut truthy_continues: bool,
    iv_phi: ValueId,
    init: ValueId,
    step_width: StepWidth,
    pre: BlockId,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> Option<(BoundVal, bool)> {
    for _ in 0..4 {
        match *func.insts.get(cond as usize)? {
            Inst::BinopI {
                op: BinOp::Eq,
                lhs,
                rhs_imm: 0,
            } => {
                truthy_continues = !truthy_continues;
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

    let check_iv_side = |v: ValueId, bound: BoundVal| -> bool {
        if strip_copy_nsw(func, v) == iv_phi {
            return match step_width {
                StepWidth::I64 | StepWidth::I32Nsw => true,
                StepWidth::U32 => {
                    fits_u32(func, init)
                        && match bound {
                            BoundVal::Const(c) => (0..=i64::from(u32::MAX)).contains(&c),
                            BoundVal::Value(bv) => fits_u32(func, bv),
                        }
                }
            };
        }
        match func.insts.get(v as usize) {
            Some(&Inst::Extend {
                value,
                kind: LoadKind::I32,
                ..
            }) if strip_copy_nsw(func, value) == iv_phi => {
                step_width != StepWidth::U32 && fits_i32(func, init) && bound_fits_i32(func, bound)
            }
            Some(&Inst::Extend {
                value,
                kind: LoadKind::U32,
                ..
            }) if strip_copy_nsw(func, value) == iv_phi => {
                fits_u32(func, init)
                    && match bound {
                        BoundVal::Const(c) => (0..=i64::from(u32::MAX)).contains(&c),
                        BoundVal::Value(bv) => fits_u32(func, bv),
                    }
            }
            _ => false,
        }
    };

    let (raw_op, iv_side, bound) = match *func.insts.get(cond as usize)? {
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

    if !check_iv_side(iv_side, bound) {
        return None;
    }
    let eff_op = if truthy_continues {
        raw_op
    } else {
        invert_int_cmp(raw_op)?
    };
    match (eff_op, bound) {
        (BinOp::Lt, b) => Some((b, false)),
        (BinOp::Ult | BinOp::Ne, b) => Some((b, true)),
        (BinOp::Le, BoundVal::Const(c)) if c < i64::MAX => Some((BoundVal::Const(c + 1), false)),
        (BinOp::Ule, BoundVal::Const(c)) if (c as u64) < u64::MAX => {
            Some((BoundVal::Const(c.wrapping_add(1)), true))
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
            base: BaseExpr {
                terms: Vec::new(),
                scaled_terms: Vec::new(),
            },
            stride: 1,
            disp: 0,
        }
    }

    fn const_disp(c: i64) -> Self {
        Self {
            base: BaseExpr {
                terms: Vec::new(),
                scaled_terms: Vec::new(),
            },
            stride: 0,
            disp: c,
        }
    }

    fn add(mut self, rhs: Self) -> Option<Self> {
        self.base.terms.extend(rhs.base.terms);
        self.base.scaled_terms.extend(rhs.base.scaled_terms);
        if self.base.terms.len() + self.base.scaled_terms.len() > 4 {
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
        let mut new_scaled =
            Vec::with_capacity(self.base.terms.len() + self.base.scaled_terms.len());
        for v in self.base.terms {
            new_scaled.push((v, shift));
        }
        for (v, s) in self.base.scaled_terms {
            let ns = s.checked_add(shift)?;
            if ns > 3 {
                return None;
            }
            new_scaled.push((v, ns));
        }
        self.base.terms = Vec::new();
        self.base.scaled_terms = new_scaled;
        self.stride = self.stride.checked_mul(factor)?;
        self.disp = self.disp.checked_mul(factor)?;
        Some(self)
    }
}

#[allow(clippy::too_many_arguments)]
fn decompose_addr(
    func: &FunctionSsa,
    v: ValueId,
    iv_phi: ValueId,
    pre: BlockId,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
    loop_inv: &BTreeSet<ValueId>,
    depth: u32,
) -> Option<AffineAddr> {
    if v == iv_phi {
        return Some(AffineAddr::iv());
    }
    if is_available_at_pre(v, pre, idom, dom, holder) {
        if let Inst::Imm(c) = func.insts[v as usize] {
            return Some(AffineAddr::const_disp(c));
        }
        return Some(AffineAddr::invariant(v));
    }
    if depth == 0 {
        return loop_inv.contains(&v).then(|| AffineAddr::invariant(v));
    }
    let sub =
        |x: ValueId| decompose_addr(func, x, iv_phi, pre, idom, dom, holder, loop_inv, depth - 1);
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
        } if strip_copy_nsw(func, value) == iv_phi => Some(AffineAddr::iv()),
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
        Inst::ShiftOp {
            op: BinOp::Add,
            lhs,
            rhs,
            shift: BinOp::Shl,
            amount,
        } if amount <= 3 => {
            sub(lhs).and_then(|l| sub(rhs).and_then(|r| r.scale_by_shift(amount)).and_then(|r| l.add(r)))
        }
        _ => None,
    };
    parsed.or_else(|| loop_inv.contains(&v).then(|| AffineAddr::invariant(v)))
}

fn lane_from_load_kind(kind: LoadKind) -> Option<Lane> {
    match kind {
        LoadKind::I8 | LoadKind::U8 => Some(Lane::I8),
        LoadKind::I16 | LoadKind::U16 => Some(Lane::I16),
        LoadKind::I32 | LoadKind::U32 => Some(Lane::I32),
        LoadKind::I64 => Some(Lane::I64),
        LoadKind::F32 => Some(Lane::F32),
        LoadKind::F64 => Some(Lane::F64),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn extract_unit_stride_access(
    func: &FunctionSsa,
    pc: ValueId,
    block: BlockId,
    iv_phi: ValueId,
    pre: BlockId,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
    loop_inv: &BTreeSet<ValueId>,
) -> Option<MemAccess> {
    let dec =
        |x: ValueId| decompose_addr(func, x, iv_phi, pre, idom, dom, holder, loop_inv, MAX_ADDR_DEPTH);
    match *func.insts.get(pc as usize)? {
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            align,
            pc_rel: false,
        } => {
            let lane = lane_from_load_kind(kind)?;
            let mut aff = dec(addr)?;
            aff.disp = aff.disp.checked_add(i64::from(disp))?;
            if aff.stride != i64::from(lane.bytes())
                || (aff.base.terms.is_empty() && aff.base.scaled_terms.is_empty())
            {
                return None;
            }
            let elem_align = if align == 0 {
                lane.bytes()
            } else {
                align.min(lane.bytes())
            };
            Some(MemAccess {
                inst: pc,
                block,
                is_store: false,
                base: aff.base,
                disp: aff.disp,
                align: elem_align,
                lane,
            })
        }
        Inst::Store {
            addr,
            disp,
            kind,
            volatile: false,
            align,
            pc_rel: false,
            ..
        } => {
            let lane = Lane::from_store_kind(kind)?;
            let mut aff = dec(addr)?;
            aff.disp = aff.disp.checked_add(i64::from(disp))?;
            if aff.stride != i64::from(lane.bytes())
                || (aff.base.terms.is_empty() && aff.base.scaled_terms.is_empty())
            {
                return None;
            }
            let elem_align = if align == 0 {
                lane.bytes()
            } else {
                align.min(lane.bytes())
            };
            Some(MemAccess {
                inst: pc,
                block,
                is_store: true,
                base: aff.base,
                disp: aff.disp,
                align: elem_align,
                lane,
            })
        }
        Inst::LoadIndexed {
            base,
            index,
            index_ext,
            scale, disp,
            kind,
            abs_base: false,
        } => {
            let lane = lane_from_load_kind(kind)?;
            if scale != lane.bytes() || matches!(index_ext, IndexExt::Uxtw) {
                return None;
            }
            let shift = scale.trailing_zeros() as u8;
            let base_aff = dec(base)?;
            let idx_aff = dec(index)?.scale_by_shift(shift)?;
            let mut aff = base_aff.add(idx_aff)?;
            aff.disp = aff.disp.checked_add(i64::from(disp))?;
            if aff.stride != i64::from(lane.bytes())
                || (aff.base.terms.is_empty() && aff.base.scaled_terms.is_empty())
            {
                return None;
            }
            Some(MemAccess {
                inst: pc,
                block,
                is_store: false,
                base: aff.base,
                disp: aff.disp,
                align: lane.bytes(),
                lane,
            })
        }
        Inst::StoreIndexed {
            base,
            index,
            index_ext,
            scale, disp,
            kind,
            abs_base: false,
            ..
        } => {
            let lane = Lane::from_store_kind(kind)?;
            if scale != lane.bytes() || matches!(index_ext, IndexExt::Uxtw) {
                return None;
            }
            let shift = scale.trailing_zeros() as u8;
            let base_aff = dec(base)?;
            let idx_aff = dec(index)?.scale_by_shift(shift)?;
            let mut aff = base_aff.add(idx_aff)?;
            aff.disp = aff.disp.checked_add(i64::from(disp))?;
            if aff.stride != i64::from(lane.bytes())
                || (aff.base.terms.is_empty() && aff.base.scaled_terms.is_empty())
            {
                return None;
            }
            Some(MemAccess {
                inst: pc,
                block,
                is_store: true,
                base: aff.base,
                disp: aff.disp,
                align: lane.bytes(),
                lane,
            })
        }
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
    ) || matches!(
        inst,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } if !crate::c5::ir::is_divmod_op(*op)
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
        if (a as u64) >= (b as u64) {
            Some(0)
        } else {
            Some((b as u64).wrapping_sub(a as u64))
        }
    } else if a >= b {
        Some(0)
    } else {
        Some((b as u64).wrapping_sub(a as u64))
    }
}

/// Analyze a header reduction phi `hr`, returning `(lane_hint, ReductionKind)`.
fn analyze_reduction(
    func: &FunctionSsa,
    hr: &HeaderReduction,
    loop_set: &BTreeSet<BlockId>,
    body_insts: &[ValueId],
    use_blocks: &[Vec<BlockId>],
    main_lane_hint: Option<Lane>,
) -> Option<(Lane, ReductionKind)> {
    // Count live readers of `hr.phi` inside `loop_set` (ignoring dead instructions
    // with empty `use_blocks`, such as `Extend`s left behind by `drop_redundant_extend`).
    let mut live_in_loop_users: Vec<ValueId> = Vec::new();
    for &b in loop_set {
        for pc in func.blocks[b as usize].inst_range.clone() {
            if pc == hr.phi {
                continue;
            }
            if use_blocks[pc as usize].is_empty()
                && matches!(func.insts[pc as usize], Inst::Extend { .. } | Inst::Copy { .. })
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

    // `hr.phi` must be read inside the loop ONLY by `core` itself!
    if live_in_loop_users.as_slice() != [core] {
        return None;
    }

    match hr.phi_kind {
        LoadKind::F64 | LoadKind::F32 => {
            let flane = if hr.phi_kind == LoadKind::F32 {
                Lane::F32
            } else {
                Lane::F64
            };
            match func.insts[core as usize] {
                Inst::Fma {
                    a,
                    b,
                    c,
                    neg_product,
                    neg_addend: false,
                } if c == hr.phi && a != hr.phi && b != hr.phi => {
                    Some((flane, ReductionKind::OrderedFpFma { a, b, neg_product }))
                }
                Inst::Binop {
                    op: op @ (BinOp::Fadd | BinOp::Fsub),
                    lhs,
                    rhs,
                } => {
                    if lhs == hr.phi && rhs != hr.phi {
                        Some((
                            flane,
                            ReductionKind::OrderedFpAddSub {
                                term: rhs,
                                is_sub: op == BinOp::Fsub,
                            },
                        ))
                    } else if op == BinOp::Fadd && rhs == hr.phi && lhs != hr.phi {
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

            let target_lane = main_lane_hint.unwrap_or(Lane::I64);
            if target_lane.is_float() {
                return None;
            }
            let ext_kind = if target_lane == Lane::I64 {
                LoadKind::I64
            } else {
                let want_w = target_lane.bytes();
                if let Some(k) = back_ext.filter(|k| k.bytes() == want_w) {
                    k
                } else if let Some(k) = body_insts.iter().find_map(|&pc| match func.insts[pc as usize] {
                    Inst::Extend {
                        value,
                        kind,
                        nsw: true,
                    } if value == core && kind.bytes() == want_w => Some(kind),
                    _ => None,
                }) {
                    k
                } else if external_readers_truncate_to(func, hr.phi, loop_set, want_w) {
                    match want_w {
                        1 => LoadKind::I8,
                        2 => LoadKind::I16,
                        4 => LoadKind::I32,
                        _ => LoadKind::I64,
                    }
                } else {
                    return None;
                }
            };
            Some((
                target_lane,
                ReductionKind::IntAssoc { op, feed, ext_kind },
            ))
        }
        _ => None,
    }
}

fn external_readers_truncate_to(
    func: &FunctionSsa,
    phi: ValueId,
    loop_set: &BTreeSet<BlockId>,
    bytes: u8,
) -> bool {
    for (b, blk) in func.blocks.iter().enumerate() {
        if loop_set.contains(&(b as BlockId)) {
            continue;
        }
        for pc in blk.inst_range.clone() {
            let inst = &func.insts[pc as usize];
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
                Inst::Store { value, kind, addr, .. } => {
                    value == phi && addr != phi && kind.bytes() <= bytes
                }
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
    let mut loop_set: BTreeSet<BlockId> = BTreeSet::new();
    loop_set.insert(cand.header);
    for &b in &cand.body_blocks {
        loop_set.insert(b);
    }

    let loop_inv = compute_loop_invariants(func, cand, idom, dom, holder);

    let mut accesses: Vec<MemAccess> = Vec::new();
    let mut mem_by_inst: BTreeMap<ValueId, usize> = BTreeMap::new();
    let mut body_insts: Vec<ValueId> = Vec::new();
    let mut mem_lane_opt: Option<Lane> = None;
    let mut n_stores = 0usize;

    for &b in &cand.body_blocks {
        for pc in func.blocks[b as usize].inst_range.clone() {
            if use_blocks[pc as usize]
                .iter()
                .any(|ub| !loop_set.contains(ub))
            {
                return None;
            }
            let inst = &func.insts[pc as usize];
            if inst.is_lifetime_marker() || matches!(inst, Inst::Undef) {
                continue;
            }
            if let Some(acc) = extract_unit_stride_access(
                func,
                pc,
                b,
                cand.iv_phi,
                cand.pre,
                idom,
                dom,
                holder,
                &loop_inv,
            ) {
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
            if !is_pure_body_helper(inst) {
                return None;
            }
            body_insts.push(pc);
        }
    }

    let mut parsed_reds: Vec<(HeaderReduction, Lane, ReductionKind)> =
        Vec::with_capacity(cand.header_reds.len());
    let mut red_lane_opt = mem_lane_opt;
    for hr in &cand.header_reds {
        let (rlane, rkind) =
            analyze_reduction(func, hr, &loop_set, &body_insts, use_blocks, red_lane_opt)?;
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
    if n_stores == 0 && parsed_reds.is_empty() {
        return None;
    }

    for &bytes in slp_widths(opts.target, opts.x86_features, lane) {
        let vf = bytes / lane.bytes();
        if vf < 2 || vec_load_kind(bytes).is_none() || vec_store_kind(bytes).is_none() {
            continue;
        }
        if let Some(ct) = const_trip_count(func, cand.init, cand.bound, cand.is_unsigned)
            && ct < u64::from(vf)
        {
            continue;
        }
        let Some(runtime_checks) = check_memory_deps(func, &accesses, bytes, alias) else {
            continue;
        };
        if !runtime_checks.is_empty()
            && let Some(ct) = const_trip_count(func, cand.init, cand.bound, cand.is_unsigned)
            && ct < u64::from(vf) * 2
        {
            continue;
        }

        // Build per-width reduction lowering plans.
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
            &mem_by_inst,
            &planned_reds,
            &loop_inv,
            idom,
            dom,
            holder,
        ) {
            return Some(LoopPlan {
                pre: cand.pre,
                header: cand.header,
                latch: cand.latch,
                iv_phi: cand.iv_phi,
                init: cand.init,
                bound: cand.bound,
                is_unsigned: cand.is_unsigned,
                lane,
                bytes,
                vf,
                accesses,
                runtime_checks,
                reductions: planned_reds,
                ops,
            });
        }
    }
    None
}

fn check_memory_deps(
    func: &FunctionSsa,
    accesses: &[MemAccess],
    bytes: u8,
    alias: &mut Alias<'_>,
) -> Option<Vec<(usize, usize)>> {
    let w_bytes = i64::from(bytes);
    let mut checks: Vec<(usize, usize)> = Vec::new();
    let mut seen_base_pairs: BTreeSet<(BaseKey, i64, BaseKey, i64)> = BTreeSet::new();

    for i in 0..accesses.len() {
        for j in (i + 1)..accesses.len() {
            let a = &accesses[i];
            let b = &accesses[j];
            if !a.is_store && !b.is_store {
                continue;
            }
            let ka = a.base.canonical_key();
            let kb = b.base.canonical_key();
            if ka == kb {
                let d = b.disp - a.disp;
                if d == 0 {
                    continue;
                }
                if d.abs() < w_bytes {
                    return None;
                }
                continue;
            }

            if statically_disjoint(func, a, b, bytes, alias) {
                continue;
            }

            let (wi, oi) = if a.is_store { (i, j) } else { (j, i) };
            let kw = accesses[wi].base.canonical_key();
            let ko = accesses[oi].base.canonical_key();
            let pair_key = if (kw.clone(), accesses[wi].disp) <= (ko.clone(), accesses[oi].disp) {
                (kw, accesses[wi].disp, ko, accesses[oi].disp)
            } else {
                (ko, accesses[oi].disp, kw, accesses[wi].disp)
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

fn statically_disjoint(
    func: &FunctionSsa,
    a: &MemAccess,
    b: &MemAccess,
    bytes: u8,
    alias: &mut Alias<'_>,
) -> bool {
    if a.base.scaled_terms.is_empty()
        && b.base.scaled_terms.is_empty()
        && let ([ba], [bb]) = (a.base.terms.as_slice(), b.base.terms.as_slice())
    {
        let sa = alias.slice(func, *ba, a.disp, u64::from(bytes), a.block);
        let sb = alias.slice(func, *bb, b.disp, u64::from(bytes), b.block);
        if alias.disjoint(func, &sa, &sb) {
            return true;
        }
    }
    false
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

fn is_sign_extended_i32(func: &FunctionSsa, v: ValueId) -> bool {
    matches!(
        func.insts.get(v as usize),
        Some(
            Inst::Extend {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::Load {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::LoadIndexed {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::LoadLocal {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            }
            | Inst::ParamRef {
                kind: LoadKind::I32 | LoadKind::I16 | LoadKind::I8 | LoadKind::U16 | LoadKind::U8,
                ..
            }
        )
    )
}

fn is_proven_i32(func: &FunctionSsa, v: ValueId, cand: &LoopCandidate) -> bool {
    if is_sign_extended_i32(func, v) {
        return true;
    }
    if let Some(&Inst::Imm(c)) = func.insts.get(v as usize) {
        return i32::try_from(c).is_ok();
    }
    if v == cand.iv_phi {
        return fits_i32(func, cand.init) && bound_fits_i32(func, cand.bound);
    }
    if let Some(&Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    }) = func.insts.get(v as usize)
    {
        // `divmod_const` signed division by `2^k`: `x + ((u64)x >> (64 - k))`
        // for `x: i32` never overflows signed `i32` across all `2^32` inputs.
        let check_bias = |x: ValueId, bias: ValueId| -> bool {
            is_sign_extended_i32(func, x)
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

fn is_signed_at_lane(func: &FunctionSsa, v: ValueId, lane: Lane, cand: &LoopCandidate) -> bool {
    if lane == Lane::I64 {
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
    let ok_kind = |k: LoadKind| match k {
        LoadKind::I8 => w >= 1,
        LoadKind::I16 => w >= 2,
        LoadKind::I32 => w >= 4,
        LoadKind::U8 => w >= 2,
        LoadKind::U16 => w >= 4,
        _ => false,
    };
    match func.insts.get(v as usize) {
        Some(&Inst::Extend { kind, .. })
        | Some(&Inst::Load { kind, .. })
        | Some(&Inst::LoadIndexed { kind, .. })
        | Some(&Inst::LoadLocal { kind, .. })
        | Some(&Inst::ParamRef { kind, .. }) => ok_kind(kind),
        _ => false,
    }
}

fn is_unsigned_at_lane(func: &FunctionSsa, v: ValueId, lane: Lane) -> bool {
    if lane == Lane::I64 {
        return true;
    }
    let w = lane.bytes();
    if let Some(&Inst::Imm(c)) = func.insts.get(v as usize) {
        let mask = u64::MAX >> (64 - 8 * u32::from(w));
        return c >= 0 && (c as u64) <= mask;
    }
    let ok_kind = |k: LoadKind| match k {
        LoadKind::U8 => w >= 1,
        LoadKind::U16 => w >= 2,
        LoadKind::U32 => w >= 4,
        _ => false,
    };
    match func.insts.get(v as usize) {
        Some(&Inst::Extend { kind, .. })
        | Some(&Inst::Load { kind, .. })
        | Some(&Inst::LoadIndexed { kind, .. })
        | Some(&Inst::LoadLocal { kind, .. })
        | Some(&Inst::ParamRef { kind, .. }) => ok_kind(kind),
        _ => false,
    }
}

fn matches_iv_step(func: &FunctionSsa, v: ValueId, lane: Lane, cand: &LoopCandidate) -> bool {
    if lane.is_float() {
        return false;
    }
    if v == cand.iv_phi {
        return matches!(lane, Lane::I64 | Lane::I32 | Lane::I16 | Lane::I8);
    }
    matches!(
        func.insts.get(v as usize),
        Some(&Inst::Extend { value, kind, .. }) if value == cand.iv_phi && kind.bytes() >= lane.bytes()
    )
}

fn is_fp_cmp_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Feq
            | BinOp::Fne
            | BinOp::Flt
            | BinOp::Fle
            | BinOp::Fgt
            | BinOp::Fge
            | BinOp::FltQuiet
            | BinOp::FleQuiet
            | BinOp::FgtQuiet
            | BinOp::FgeQuiet
    )
}

fn is_int_cmp_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq
            | BinOp::Ne
            | BinOp::Lt
            | BinOp::Le
            | BinOp::Gt
            | BinOp::Ge
            | BinOp::Ult
            | BinOp::Ule
            | BinOp::Ugt
            | BinOp::Uge
    )
}

struct SelectParsed {
    cmp_lane: Lane,
    cmp_plan: CmpMaskPlan,
    blend_plan: BlendPlan,
    lhs: ValueId,
    rhs: ValueId,
    rhs_imm: Option<i64>,
    v_true: ValueId,
    v_false: ValueId,
}

#[allow(clippy::too_many_arguments)]
fn parse_select_cmp(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    cond: ValueId,
    mut v_true: ValueId,
    mut v_false: ValueId,
    dst_lane: Lane,
    vf: u8,
) -> Option<SelectParsed> {
    let dst_bytes = (vf * dst_lane.bytes()).max(16);
    let blend_plan = lower_blend(opts.target, opts.x86_features, dst_lane, dst_bytes)?;

    let mut cur_c = cond;
    for _ in 0..3 {
        match *func.insts.get(cur_c as usize)? {
            Inst::BinopI {
                op: BinOp::Eq,
                lhs,
                rhs_imm: 0,
            } => {
                core::mem::swap(&mut v_true, &mut v_false);
                cur_c = lhs;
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
                cur_c = lhs;
            }
            _ => break,
        }
    }

    let (cmp_op, lhs, rhs, rhs_imm) = match *func.insts.get(cur_c as usize)? {
        Inst::Binop { op, lhs, rhs } if is_fp_cmp_op(op) || is_int_cmp_op(op) => {
            (op, lhs, rhs, None)
        }
        Inst::BinopI { op, lhs, rhs_imm } if is_int_cmp_op(op) => {
            (op, lhs, NO_VALUE, Some(rhs_imm))
        }
        _ => {
            // Bare integer mask `cond != 0`.
            (BinOp::Ne, cur_c, NO_VALUE, Some(0))
        }
    };

    let cmp_lane = if is_fp_cmp_op(cmp_op) {
        let is_f32 = func.f32_values.get(lhs as usize).copied().unwrap_or(false);
        if is_f32 { Lane::F32 } else { Lane::F64 }
    } else if !dst_lane.is_float() {
        dst_lane
    } else if dst_lane == Lane::F32 {
        Lane::I32
    } else {
        Lane::I64
    };

    // Mask element width must match destination element width so lane masks align!
    if cmp_lane.bytes() != dst_lane.bytes() {
        return None;
    }
    let cmp_bytes = dst_bytes;

    let mut unsigned_narrow = false;
    if !cmp_lane.is_float() && cmp_lane.is_narrow_int() {
        let rhs_signed = match rhs_imm {
            Some(c) => {
                let shift = 64 - 8 * u32::from(cmp_lane.bytes());
                ((c << shift) >> shift) == c
            }
            None => is_signed_at_lane(func, rhs, cmp_lane, cand),
        };
        let rhs_unsigned = match rhs_imm {
            Some(c) => {
                let mask = u64::MAX >> (64 - 8 * u32::from(cmp_lane.bytes()));
                c >= 0 && (c as u64) <= mask
            }
            None => is_unsigned_at_lane(func, rhs, cmp_lane),
        };
        if is_signed_at_lane(func, lhs, cmp_lane, cand) && rhs_signed {
            unsigned_narrow = false;
        } else if is_unsigned_at_lane(func, lhs, cmp_lane) && rhs_unsigned {
            unsigned_narrow = true;
        } else {
            return None;
        }
    }

    let cmp_plan = lower_cmp_mask(
        opts.target,
        opts.x86_features,
        cmp_lane,
        cmp_bytes,
        cmp_op,
        unsigned_narrow,
    )?;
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
    main_lane: Lane,
    main_bytes: u8,
    vf: u8,
    body_insts: &[ValueId],
    accesses: &[MemAccess],
    mem_by_inst: &BTreeMap<ValueId, usize>,
    reductions: &[PlannedReduction],
    loop_inv: &BTreeSet<ValueId>,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> Option<Vec<(ValueId, VecOp)>> {
    let varying_body_set: BTreeSet<ValueId> = body_insts
        .iter()
        .copied()
        .filter(|pc| !loop_inv.contains(pc))
        .collect();
    let is_inv = |u: ValueId| -> bool {
        loop_inv.contains(&u) || is_invariant_scalar(func, u, cand.pre, idom, dom, holder)
    };

    let mut demanded_lane: BTreeMap<ValueId, Lane> = BTreeMap::new();
    let mut work: Vec<(ValueId, Lane)> = Vec::new();

    let mut demand = |u: ValueId, l: Lane, work: &mut Vec<(ValueId, Lane)>| -> bool {
        if u == NO_VALUE {
            return true;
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

    // Seed demand from all unit-stride stores and all reductions.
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
                if !is_proven_i32(func, value, cand) || !demand(value, Lane::I32, &mut work) {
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
                if !demand(a, l, &mut work)
                    || !demand(b, l, &mut work)
                    || !demand(c, l, &mut work)
                {
                    return None;
                }
            }
            _ => return None,
        }
    }

    let mut ops: Vec<(ValueId, VecOp)> = Vec::new();
    let mut scalar_cost = 0i32;
    let mut vec_body_cost = 0i32;
    let mut has_heavy_fp_feed = false;
    let mut fp_vec_arith_ops = 0usize;
    let mut pre_splats: BTreeSet<(ValueId, Lane, u8)> = BTreeSet::new();
    let mut pre_consts: BTreeSet<(Lane, i64)> = BTreeSet::new();
    let mut seen_iv_steps: BTreeSet<(Lane, u8)> = BTreeSet::new();

    if let Some(&iv_l) = demanded_lane.get(&cand.iv_phi) {
        let iv_b = (vf * iv_l.bytes()).max(16);
        ops.push((
            cand.iv_phi,
            VecOp::IvStep {
                lane: iv_l,
                bytes: iv_b,
            },
        ));
        if seen_iv_steps.insert((iv_l, iv_b)) {
            vec_body_cost += 1;
        }
    }

    let note_operand_splat = |u: ValueId,
                              l: Lane,
                              b_bytes: u8,
                              pre_consts: &mut BTreeSet<(Lane, i64)>,
                              pre_splats: &mut BTreeSet<(ValueId, Lane, u8)>| {
        if u != NO_VALUE && !demanded_lane.contains_key(&u) {
            if !l.is_float()
                && let Inst::Imm(c) = func.insts[u as usize]
            {
                pre_consts.insert((l, c));
            } else {
                pre_splats.insert((u, l, b_bytes));
            }
        }
    };

    for &pc in body_insts {
        if let Some(&midx) = mem_by_inst.get(&pc) {
            let acc = &accesses[midx];
            if acc.is_store {
                let val = match func.insts[pc as usize] {
                    Inst::Store { value, .. } | Inst::StoreIndexed { value, .. } => value,
                    _ => return None,
                };
                note_operand_splat(val, main_lane, main_bytes, &mut pre_consts, &mut pre_splats);
                ops.push((
                    pc,
                    VecOp::Store {
                        mem_idx: midx,
                        lane: main_lane,
                        bytes: main_bytes,
                        val,
                    },
                ));
                scalar_cost += 1;
                vec_body_cost += 1;
            } else if demanded_lane.contains_key(&pc) {
                ops.push((
                    pc,
                    VecOp::Load {
                        mem_idx: midx,
                        bytes: main_bytes,
                    },
                ));
                scalar_cost += 1;
                vec_body_cost += 1;
            }
            continue;
        }

        let Some(&l) = demanded_lane.get(&pc) else {
            continue;
        };
        let b_bytes = (vf * l.bytes()).max(16);

        if matches_iv_step(func, pc, l, cand) {
            ops.push((pc, VecOp::IvStep { lane: l, bytes: b_bytes }));
            if seen_iv_steps.insert((l, b_bytes)) {
                vec_body_cost += 1;
            }
            continue;
        }

        match func.insts[pc as usize] {
            Inst::Imm(_) => {}
            Inst::Copy { value, .. } => {
                note_operand_splat(value, l, b_bytes, &mut pre_consts, &mut pre_splats);
                ops.push((
                    pc,
                    VecOp::Forward {
                        lane: l,
                        bytes: b_bytes,
                        src: value,
                    },
                ));
            }
            Inst::Extend { value, kind, .. }
                if !l.is_float() && l.is_narrow_int() && kind.bytes() >= l.bytes() =>
            {
                note_operand_splat(value, l, b_bytes, &mut pre_consts, &mut pre_splats);
                ops.push((
                    pc,
                    VecOp::Forward {
                        lane: l,
                        bytes: b_bytes,
                        src: value,
                    },
                ));
            }
            Inst::FpCast {
                kind: FpCastKind::IntToFp,
                value,
            } if l.is_float() => {
                let cplan = lower_int32_to_fp(opts.target, opts.x86_features, l, b_bytes)?;
                let src_bytes = (vf * 4).max(16);
                note_operand_splat(value, Lane::I32, src_bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 2;
                vec_body_cost += cplan.cost();
                has_heavy_fp_feed = true;
                ops.push((
                    pc,
                    VecOp::Int32ToFp {
                        src_bytes,
                        plan: cplan,
                        src: value,
                    },
                ));
            }
            Inst::Select {
                cond,
                a: vt,
                b: vf_val,
                ..
            } => {
                let sp = parse_select_cmp(func, opts, cand, cond, vt, vf_val, l, vf)?;
                note_operand_splat(sp.lhs, sp.cmp_lane, b_bytes, &mut pre_consts, &mut pre_splats);
                if sp.rhs != NO_VALUE {
                    note_operand_splat(
                        sp.rhs,
                        sp.cmp_lane,
                        b_bytes,
                        &mut pre_consts,
                        &mut pre_splats,
                    );
                } else if let Some(imm) = sp.rhs_imm {
                    pre_consts.insert((sp.cmp_lane, imm));
                }
                note_operand_splat(sp.v_true, l, b_bytes, &mut pre_consts, &mut pre_splats);
                note_operand_splat(sp.v_false, l, b_bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 2;
                vec_body_cost += 2;
                fp_vec_arith_ops += 1;
                ops.push((
                    pc,
                    VecOp::SelectCmp {
                        lane: l,
                        bytes: b_bytes,
                        cmp_lane: sp.cmp_lane,
                        cmp_plan: sp.cmp_plan,
                        blend_plan: sp.blend_plan,
                        cmp_lhs: sp.lhs,
                        cmp_rhs: sp.rhs,
                        cmp_rhs_imm: sp.rhs_imm,
                        v_true: sp.v_true,
                        v_false: sp.v_false,
                    },
                ));
            }
            Inst::Neg(src) => {
                let plan = lower_neg(opts.target, opts.x86_features, l, b_bytes, false)?;
                note_operand_splat(src, l, b_bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += plan.cost(opts.target);
                ops.push((
                    pc,
                    VecOp::Unary {
                        lane: l,
                        bytes: b_bytes,
                        plan,
                        src,
                    },
                ));
            }
            Inst::Fneg(src) => {
                let plan = lower_neg(opts.target, opts.x86_features, l, b_bytes, true)?;
                note_operand_splat(src, l, b_bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += plan.cost(opts.target);
                fp_vec_arith_ops += 1;
                ops.push((
                    pc,
                    VecOp::Unary {
                        lane: l,
                        bytes: b_bytes,
                        plan,
                        src,
                    },
                ));
            }
            Inst::Binop { op, lhs, rhs } => {
                let cop = canonical_binop(op);
                if cop == BinOp::Fdiv {
                    has_heavy_fp_feed = true;
                }
                if l.is_float() {
                    fp_vec_arith_ops += 1;
                }
                if matches!(cop, BinOp::Shl | BinOp::Shr | BinOp::Shru)
                    && let Inst::Imm(c) = func.insts[rhs as usize]
                    && let Some((row, imm)) =
                        lower_const_shift(opts.target, opts.x86_features, l, b_bytes, cop, c)
                {
                    note_operand_splat(lhs, l, b_bytes, &mut pre_consts, &mut pre_splats);
                    scalar_cost += 1;
                    vec_body_cost += 1;
                    ops.push((
                        pc,
                        VecOp::ConstShift {
                            lane: l,
                            bytes: b_bytes,
                            row,
                            imm,
                            lhs,
                        },
                    ));
                    continue;
                }
                if cop == BinOp::Fmul && b_bytes == 16 {
                    let lhs_inv = !demanded_lane.contains_key(&lhs);
                    let rhs_inv = !demanded_lane.contains_key(&rhs);
                    if (rhs_inv && !lhs_inv || lhs_inv && !rhs_inv)
                        && let Some(row) = find_fp_by_scalar_elem(
                            opts.target,
                            Sem::Float(FOp::Mul, l.bytes(), false),
                            Form::VvI,
                            l,
                            b_bytes,
                        )
                    {
                        let (vec_op, scalar_op) = if rhs_inv { (lhs, rhs) } else { (rhs, lhs) };
                        scalar_cost += 1;
                        vec_body_cost += 1;
                        ops.push((
                            pc,
                            VecOp::MulByElem {
                                lane: l,
                                bytes: b_bytes,
                                row,
                                vec_op,
                                scalar_op,
                            },
                        ));
                        continue;
                    }
                }
                let plan = lower_binop(opts.target, opts.x86_features, l, b_bytes, cop)?;
                note_operand_splat(lhs, l, b_bytes, &mut pre_consts, &mut pre_splats);
                note_operand_splat(rhs, l, b_bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += 1;
                ops.push((
                    pc,
                    VecOp::Binary {
                        lane: l,
                        bytes: b_bytes,
                        plan,
                        lhs,
                        rhs,
                    },
                ));
            }
            Inst::BinopI { op, lhs, rhs_imm } => {
                if matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru) {
                    let shift_opt = if l == Lane::I32
                        && op == BinOp::Shru
                        && (33..=63).contains(&rhs_imm)
                        && is_sign_extended_i32(func, lhs)
                    {
                        lower_proven_narrow_shift(
                            opts.target,
                            opts.x86_features,
                            Lane::I32,
                            b_bytes,
                            BinOp::Shru,
                            rhs_imm - 32,
                        )
                    } else if l == Lane::I32
                        && op == BinOp::Shr
                        && (1..=31).contains(&rhs_imm)
                        && is_proven_i32(func, lhs, cand)
                    {
                        lower_proven_narrow_shift(
                            opts.target,
                            opts.x86_features,
                            Lane::I32,
                            b_bytes,
                            BinOp::Shr,
                            rhs_imm,
                        )
                    } else {
                        lower_const_shift(opts.target, opts.x86_features, l, b_bytes, op, rhs_imm)
                    };
                    let (row, imm) = shift_opt?;
                    note_operand_splat(lhs, l, b_bytes, &mut pre_consts, &mut pre_splats);
                    scalar_cost += 1;
                    vec_body_cost += 1;
                    ops.push((
                        pc,
                        VecOp::ConstShift {
                            lane: l,
                            bytes: b_bytes,
                            row,
                            imm,
                            lhs,
                        },
                    ));
                } else {
                    let plan = lower_binop(opts.target, opts.x86_features, l, b_bytes, op)?;
                    note_operand_splat(lhs, l, b_bytes, &mut pre_consts, &mut pre_splats);
                    pre_consts.insert((l, rhs_imm));
                    scalar_cost += 1;
                    vec_body_cost += 1;
                    ops.push((
                        pc,
                        VecOp::Binary {
                            lane: l,
                            bytes: b_bytes,
                            plan,
                            lhs,
                            rhs: NO_VALUE,
                        },
                    ));
                }
            }
            Inst::Fma {
                a,
                b,
                c,
                neg_product,
                neg_addend,
            } => {
                fp_vec_arith_ops += 1;
                if !neg_addend && b_bytes == 16 {
                    let a_inv = !demanded_lane.contains_key(&a);
                    let b_inv = !demanded_lane.contains_key(&b);
                    if (b_inv && !a_inv || a_inv && !b_inv)
                        && let Some(row) = find_fp_by_scalar_elem(
                            opts.target,
                            Sem::FloatFma(l.bytes(), neg_product, Addend::Plus),
                            Form::VvvI,
                            l,
                            b_bytes,
                        )
                    {
                        let (vec_op, scalar_op) = if b_inv { (a, b) } else { (b, a) };
                        note_operand_splat(c, l, b_bytes, &mut pre_consts, &mut pre_splats);
                        scalar_cost += 1;
                        vec_body_cost += 1;
                        ops.push((
                            pc,
                            VecOp::FmaByElem {
                                lane: l,
                                bytes: b_bytes,
                                row,
                                acc: c,
                                vec_op,
                                scalar_op,
                            },
                        ));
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
                note_operand_splat(c, l, b_bytes, &mut pre_consts, &mut pre_splats);
                note_operand_splat(a, l, b_bytes, &mut pre_consts, &mut pre_splats);
                note_operand_splat(b, l, b_bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += 1;
                ops.push((
                    pc,
                    VecOp::Fma {
                        lane: l,
                        bytes: b_bytes,
                        row,
                        acc: c,
                        a,
                        b,
                    },
                ));
            }
            _ => return None,
        }
    }

    // Account for reduction update costs & ensure ordered FP reductions only
    // fire when parallel SIMD feed work outweighs serial lane extraction.
    let mut has_ordered_fp = false;
    for red in reductions {
        match red.kind {
            ReductionKind::IntAssoc { feed, .. } => {
                note_operand_splat(feed, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += 1;
            }
            ReductionKind::OrderedFpFma { a, b, .. } => {
                has_ordered_fp = true;
                note_operand_splat(a, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                note_operand_splat(b, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += i32::from(vf) * 2;
            }
            ReductionKind::OrderedFpAddSub { term, .. } => {
                has_ordered_fp = true;
                note_operand_splat(term, red.lane, red.bytes, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += i32::from(vf) * 2;
            }
        }
    }
    if has_ordered_fp && !has_heavy_fp_feed && fp_vec_arith_ops < 3 {
        return None;
    }

    let vf_i32 = i32::from(vf);
    let mut pre_cost = 0i32;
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
        if matches!(red.kind, ReductionKind::IntAssoc { .. }) {
            pre_cost += 4;
        }
    }
    let n_bases = accesses
        .iter()
        .map(|a| (a.base.canonical_key(), a.disp))
        .collect::<BTreeSet<_>>()
        .len() as i32;
    if !has_heavy_fp_feed
        && accesses.is_empty()
        && vf <= 2
        && vec_body_cost >= vf_i32 * scalar_cost
    {
        return None;
    }
    if !has_heavy_fp_feed
        && vec_body_cost + n_bases >= vf_i32 * scalar_cost + vf_i32 - 1
        && pre_cost > 0
    {
        return None;
    }
    if let (BoundVal::Const(end_c), &Inst::Imm(init_c)) =
        (cand.bound, &func.insts[cand.init as usize])
    {
        let trip = if cand.is_unsigned {
            (end_c as u64).saturating_sub(init_c as u64)
        } else if end_c > init_c {
            (end_c as i128 - init_c as i128) as u64
        } else {
            0
        };
        let vf_u64 = u64::from(vf);
        if trip < vf_u64 * 2 {
            return None;
        }
        if !has_heavy_fp_feed && trip <= 256 {
            let vec_trips = (trip / vf_u64) as i32;
            let rem_trips = (trip % vf_u64) as i32;
            let rem_cost = if rem_trips > 0 {
                2 + rem_trips * (scalar_cost + 2)
            } else {
                0
            };
            let vec_total =
                4 + pre_cost + vec_trips * (vec_body_cost + n_bases + 2) + rem_cost;
            let scalar_total = (trip as i32) * (scalar_cost + 2);
            if vec_total >= scalar_total {
                return None;
            }
        }
    }

    Some(ops)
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

fn ensure_dominating_scalar(
    b: &mut Builder<'_>,
    v: ValueId,
    pre_holder_set: &BTreeSet<ValueId>,
    cache: &mut BTreeMap<ValueId, ValueId>,
) -> ValueId {
    if pre_holder_set.contains(&v) {
        return v;
    }
    if let Some(&cached) = cache.get(&v) {
        return cached;
    }
    let mut inst = b.func.insts[v as usize].clone();
    let is_f32 = b.func.f32_values.get(v as usize).copied().unwrap_or(false);
    inst.for_each_operand_mut(|op| {
        if *op != NO_VALUE {
            *op = ensure_dominating_scalar(b, *op, pre_holder_set, cache);
        }
    });
    let new_id = b.push_inst(inst, is_f32);
    cache.insert(v, new_id);
    new_id
}

fn emit_step_vec(b: &mut Builder<'_>, lane: Lane, bytes: u8, vf: u8) -> ValueId {
    if lane == Lane::I32 && vf == 2 && bytes == 16 {
        return b.push_inst(
            Inst::VecConst {
                imm: 1i64 << 32,
                kind: StoreKind::I64,
                bytes: 16,
            },
            false,
        );
    }
    if lane == Lane::I32 && vf == 4 && bytes == 16 {
        let lo = b.push_inst(
            Inst::VecConst {
                imm: 1i64 << 32,
                kind: StoreKind::I64,
                bytes: 16,
            },
            false,
        );
        let hi_imm = b.push_inst(Inst::Imm(2i64 | (3i64 << 32)), false);
        return b.push_inst(
            Inst::VecInsert {
                vec: lo,
                value: hi_imm,
                off: 8,
                kind: StoreKind::I64,
                bytes: 16,
            },
            false,
        );
    }
    if lane == Lane::I32 && vf == 8 && bytes == 32 {
        let mut cur = b.push_inst(
            Inst::VecConst {
                imm: 1i64 << 32,
                kind: StoreKind::I64,
                bytes: 32,
            },
            false,
        );
        for (qidx, (lo_lane, hi_lane)) in [(1u8, (2i64, 3i64)), (2, (4, 5)), (3, (6, 7))] {
            let pair = b.push_inst(Inst::Imm(lo_lane | (hi_lane << 32)), false);
            cur = b.push_inst(
                Inst::VecInsert {
                    vec: cur,
                    value: pair,
                    off: qidx * 8,
                    kind: StoreKind::I64,
                    bytes: 32,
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
    lane: Lane,
    bytes: u8,
    lane_idx: u8,
    extract_256: Option<u32>,
    hi128_cache: &mut BTreeMap<ValueId, ValueId>,
) -> ValueId {
    let w = lane.bytes();
    let byte_off = lane_idx * w;
    let is_f32 = lane == Lane::F32;
    let lkind = match lane {
        Lane::F32 => LoadKind::F32,
        Lane::F64 => LoadKind::F64,
        Lane::I8 => LoadKind::I8,
        Lane::I16 => LoadKind::I16,
        Lane::I32 => LoadKind::I32,
        Lane::I64 => LoadKind::I64,
    };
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
    red: &PlannedReduction,
    vec_acc: ValueId,
    ext_kind: LoadKind,
) -> ValueId {
    let hplan = red.horiz_plan.expect("horiz_plan present");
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
        b.push_inst(hplan.op16.emit(red.lane, 16, lo, hi), false)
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
        while step >= red.lane.bytes() {
            let shifted = if is_a64_ext {
                b.push_inst(
                    Inst::SimdVal {
                        op: shift_row,
                        imm: Some(step),
                        args: vec![v16, v16],
                    },
                    false,
                )
            } else {
                b.push_inst(
                    Inst::SimdVal {
                        op: shift_row,
                        imm: Some(step),
                        args: vec![v16],
                    },
                    false,
                )
            };
            v16 = b.push_inst(hplan.op16.emit(red.lane, 16, v16, shifted), false);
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

    // Fallback for 2-lane `I64`: extract lanes 0 and 8 and combine directly.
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
    let ReductionKind::IntAssoc { op, .. } = red.kind else {
        unreachable!();
    };
    b.push_inst(Inst::Binop { op, lhs: e0, rhs: e1 }, false)
}

fn apply_plan(func: &mut FunctionSsa, plan: &LoopPlan) -> BlockId {
    let idom = dominators(func);
    let dom = DomOrder::build(&idom);
    let holder = build_inst_holders(func);
    let mut dom_pre: BTreeSet<ValueId> = BTreeSet::new();
    for v in 0..func.insts.len() as ValueId {
        if is_available_at_pre(v, plan.pre, &idom, &dom, &holder) {
            dom_pre.insert(v);
        }
    }
    let mut dom_scalar_cache: BTreeMap<ValueId, ValueId> = BTreeMap::new();

    let extract_256 = if plan.bytes == 32 {
        crate::c5::simd::find(
            crate::c5::Target::LinuxX64,
            crate::c5::X86Features::NONE,
            Sem::Move,
            Form::Narrow,
            32,
        )
    } else {
        None
    };

    let mut b = Builder {
        func,
        scope_block: plan.header,
    };

    let guard_trip = b.new_block();
    let alias_block = (!plan.runtime_checks.is_empty()).then(|| b.new_block());
    let scalar_pre_tramp = b.new_block();
    let vec_pre = b.new_block();
    let vec_body = b.new_block();
    let vec_latch = b.new_block();
    let vec_exit_tramp = b.new_block();

    let elem_shift = plan.lane.bytes().trailing_zeros() as i64;
    let vf_i64 = i64::from(plan.vf);
    let min_trip = if plan.runtime_checks.is_empty() {
        vf_i64
    } else {
        vf_i64.max(8)
    };
    let init_is_zero = matches!(b.func.insts[plan.init as usize], Inst::Imm(0));
    let has_mem = !plan.accesses.is_empty();

    let guard_start = b.func.insts.len() as u32;
    let bound_val = match plan.bound {
        BoundVal::Value(bv) => bv,
        BoundVal::Const(c) => b.push_inst(Inst::Imm(c), false),
    };
    let (ok_trip, n_iters) = if init_is_zero {
        let ge_op = if plan.is_unsigned {
            BinOp::Uge
        } else {
            BinOp::Ge
        };
        let ok = b.push_inst(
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
        let cmp_pos = b.push_inst(
            Inst::Binop {
                op: lt_op,
                lhs: plan.init,
                rhs: bound_val,
            },
            false,
        );
        let diff = b.push_inst(
            Inst::Binop {
                op: BinOp::Sub,
                lhs: bound_val,
                rhs: plan.init,
            },
            false,
        );
        let cmp_vf = b.push_inst(
            Inst::BinopI {
                op: BinOp::Uge,
                lhs: diff,
                rhs_imm: min_trip,
            },
            false,
        );
        let ok = b.push_inst(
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
    b.seal_block(
        guard_trip,
        guard_start,
        Terminator::Bz {
            cond: ok_trip,
            target: scalar_pre_tramp,
            fall_through: after_guard,
        },
    );

    let pre_calc_start = b.func.insts.len() as u32;
    let vec_iters = b.push_inst(
        Inst::BinopI {
            op: BinOp::And,
            lhs: n_iters,
            rhs_imm: !(vf_i64 - 1),
        },
        false,
    );
    let byte_end = if !has_mem || elem_shift == 0 {
        vec_iters
    } else {
        b.push_inst(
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
        Some(b.push_inst(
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
        let mut cur: Option<ValueId> = None;
        for &tv in &acc.base.terms {
            let dv = ensure_dominating_scalar(&mut b, tv, &dom_pre, &mut dom_scalar_cache);
            cur = Some(match cur {
                None => dv,
                Some(prev) => b.push_inst(
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: prev,
                        rhs: dv,
                    },
                    false,
                ),
            });
        }
        for &(sv, sh) in &acc.base.scaled_terms {
            let dv = ensure_dominating_scalar(&mut b, sv, &dom_pre, &mut dom_scalar_cache);
            let scaled = if sh == 0 {
                dv
            } else {
                b.push_inst(
                    Inst::BinopI {
                        op: BinOp::Shl,
                        lhs: dv,
                        rhs_imm: i64::from(sh),
                    },
                    false,
                )
            };
            cur = Some(match cur {
                None => scaled,
                Some(prev) => b.push_inst(
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: prev,
                        rhs: scaled,
                    },
                    false,
                ),
            });
        }
        let mut sb = cur.expect("non-empty base");
        if let Some(ibo) = init_byte_off {
            sb = b.push_inst(
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: sb,
                    rhs: ibo,
                },
                false,
            );
        }
        if acc.disp > 0 {
            sb = b.push_inst(
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: sb,
                    rhs_imm: acc.disp,
                },
                false,
            );
        } else if acc.disp < 0 {
            sb = b.push_inst(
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
            let ew = b.push_inst(
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: sw,
                    rhs: byte_end,
                },
                false,
            );
            let eo = b.push_inst(
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: so,
                    rhs: byte_end,
                },
                false,
            );
            let c1 = b.push_inst(
                Inst::Binop {
                    op: BinOp::Ule,
                    lhs: ew,
                    rhs: so,
                },
                false,
            );
            let c2 = b.push_inst(
                Inst::Binop {
                    op: BinOp::Ule,
                    lhs: eo,
                    rhs: sw,
                },
                false,
            );
            let pair_ok = b.push_inst(
                Inst::Binop {
                    op: BinOp::Or,
                    lhs: c1,
                    rhs: c2,
                },
                false,
            );
            all_ok = Some(match all_ok {
                None => pair_ok,
                Some(prev) => b.push_inst(
                    Inst::Binop {
                        op: BinOp::And,
                        lhs: prev,
                        rhs: pair_ok,
                    },
                    false,
                ),
            });
        }
        b.seal_block(
            ab,
            pre_calc_start,
            Terminator::Bz {
                cond: all_ok.expect("non-empty runtime_checks"),
                target: scalar_pre_tramp,
                fall_through: vec_pre,
            },
        );
        b.func.insts.len() as u32
    } else {
        pre_calc_start
    };

    let vec_end = if init_is_zero {
        vec_iters
    } else {
        b.push_inst(
            Inst::Binop {
                op: BinOp::Add,
                lhs: plan.init,
                rhs: vec_iters,
            },
            false,
        )
    };
    let zero_iv = has_mem.then(|| b.push_inst(Inst::Imm(0), false));

    let body_op_set: BTreeSet<ValueId> = plan.ops.iter().map(|&(pc, _)| pc).collect();
    let mut splat_cache: BTreeMap<(ValueId, Lane, u8), ValueId> = BTreeMap::new();
    let mut const_cache: BTreeMap<(u8, u8, i64), ValueId> = BTreeMap::new();
    let mut iv_step_inits: BTreeMap<(Lane, u8), (ValueId, ValueId)> = BTreeMap::new();

    fn get_const_vec(
        b: &mut Builder<'_>,
        const_cache: &mut BTreeMap<(u8, u8, i64), ValueId>,
        bytes: u8,
        sk: StoreKind,
        imm: i64,
    ) -> ValueId {
        let key = (sk.bytes(), bytes, imm);
        if let Some(&cv) = const_cache.get(&key) {
            return cv;
        }
        let cv = b.push_inst(Inst::VecConst { imm, kind: sk, bytes }, false);
        const_cache.insert(key, cv);
        cv
    }

    #[allow(clippy::too_many_arguments)]
    fn prep_invariant(
        b: &mut Builder<'_>,
        u: ValueId,
        lane: Lane,
        bytes: u8,
        body_op_set: &BTreeSet<ValueId>,
        dom_pre: &BTreeSet<ValueId>,
        splat_cache: &mut BTreeMap<(ValueId, Lane, u8), ValueId>,
        const_cache: &mut BTreeMap<(u8, u8, i64), ValueId>,
        dom_scalar_cache: &mut BTreeMap<ValueId, ValueId>,
    ) {
        if u == NO_VALUE || body_op_set.contains(&u) || splat_cache.contains_key(&(u, lane, bytes)) {
            return;
        }
        if !lane.is_float()
            && let Inst::Imm(c) = b.func.insts[u as usize]
        {
            let cv = get_const_vec(b, const_cache, bytes, lane.store_kind(), c);
            splat_cache.insert((u, lane, bytes), cv);
            return;
        }
        if lane.is_float()
            && let Inst::Imm(0) = b.func.insts[u as usize]
        {
            let int_sk = if lane == Lane::F32 {
                StoreKind::I32
            } else {
                StoreKind::I64
            };
            let cv = get_const_vec(b, const_cache, bytes, int_sk, 0);
            splat_cache.insert((u, lane, bytes), cv);
            return;
        }
        let dom_u = ensure_dominating_scalar(b, u, dom_pre, dom_scalar_cache);
        let sv = b.push_inst(
            Inst::VecSplat {
                value: dom_u,
                kind: lane.store_kind(),
                bytes,
            },
            false,
        );
        splat_cache.insert((u, lane, bytes), sv);
    }

    for &(pc, ref vop) in &plan.ops {
        match *vop {
            VecOp::IvStep { lane, bytes } => {
                iv_step_inits.entry((lane, bytes)).or_insert_with(|| {
                    let base_step = emit_step_vec(&mut b, lane, bytes, plan.vf);
                    let init_vec = if init_is_zero {
                        base_step
                    } else {
                        let init_splat = b.push_inst(
                            Inst::VecSplat {
                                value: plan.init,
                                kind: lane.store_kind(),
                                bytes,
                            },
                            false,
                        );
                        b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::Add,
                                lane: lane.vec_lane(),
                                bytes,
                                lhs: init_splat,
                                rhs: base_step,
                            },
                            false,
                        )
                    };
                    let step_vf = get_const_vec(
                        &mut b,
                        &mut const_cache,
                        bytes,
                        lane.store_kind(),
                        vf_i64,
                    );
                    (init_vec, step_vf)
                });
            }
            VecOp::Load { .. } => {}
            VecOp::Forward { lane, bytes, src } => prep_invariant(
                &mut b,
                src,
                lane,
                bytes,
                &body_op_set,
                &dom_pre,
                &mut splat_cache,
                &mut const_cache,
                &mut dom_scalar_cache,
            ),
            VecOp::Int32ToFp {
                src_bytes, src, ..
            } => prep_invariant(
                &mut b,
                src,
                Lane::I32,
                src_bytes,
                &body_op_set,
                &dom_pre,
                &mut splat_cache,
                &mut const_cache,
                &mut dom_scalar_cache,
            ),
            VecOp::SelectCmp {
                lane,
                bytes,
                cmp_lane,
                cmp_plan,
                cmp_lhs,
                cmp_rhs,
                cmp_rhs_imm,
                v_true,
                v_false,
                ..
            } => {
                prep_invariant(
                    &mut b,
                    cmp_lhs,
                    cmp_lane,
                    bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                if cmp_rhs != NO_VALUE {
                    prep_invariant(
                        &mut b,
                        cmp_rhs,
                        cmp_lane,
                        bytes,
                        &body_op_set,
                        &dom_pre,
                        &mut splat_cache,
                        &mut const_cache,
                        &mut dom_scalar_cache,
                    );
                } else if let Some(imm) = cmp_rhs_imm {
                    get_const_vec(&mut b, &mut const_cache, bytes, cmp_lane.store_kind(), imm);
                }
                match cmp_plan {
                    CmpMaskPlan::IntRow {
                        invert,
                        xor_sign_bias,
                        ..
                    } => {
                        if invert {
                            get_const_vec(&mut b, &mut const_cache, bytes, StoreKind::I32, -1);
                        }
                        if xor_sign_bias {
                            let sb = 1i64 << (8 * u32::from(cmp_lane.bytes()) - 1);
                            get_const_vec(
                                &mut b,
                                &mut const_cache,
                                bytes,
                                cmp_lane.store_kind(),
                                sb,
                            );
                        }
                    }
                    CmpMaskPlan::FloatVv { invert: true, .. } => {
                        get_const_vec(&mut b, &mut const_cache, bytes, StoreKind::I32, -1);
                    }
                    _ => {}
                }
                for u in [v_true, v_false] {
                    prep_invariant(
                        &mut b,
                        u,
                        lane,
                        bytes,
                        &body_op_set,
                        &dom_pre,
                        &mut splat_cache,
                        &mut const_cache,
                        &mut dom_scalar_cache,
                    );
                }
            }
            VecOp::Unary {
                lane,
                bytes,
                plan: uplan,
                src,
            } => {
                prep_invariant(
                    &mut b,
                    src,
                    lane,
                    bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                match uplan {
                    UnaryPlan::SimdRow(_) => {}
                    UnaryPlan::ZeroSub => {
                        get_const_vec(&mut b, &mut const_cache, bytes, lane.store_kind(), 0);
                    }
                    UnaryPlan::SignXor(imm, sk, _) => {
                        get_const_vec(&mut b, &mut const_cache, bytes, sk, imm);
                    }
                }
            }
            VecOp::ConstShift {
                lane, bytes, lhs, ..
            } => prep_invariant(
                &mut b,
                lhs,
                lane,
                bytes,
                &body_op_set,
                &dom_pre,
                &mut splat_cache,
                &mut const_cache,
                &mut dom_scalar_cache,
            ),
            VecOp::Binary {
                lane,
                bytes,
                lhs,
                rhs,
                ..
            } => {
                prep_invariant(
                    &mut b,
                    lhs,
                    lane,
                    bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                if rhs == NO_VALUE {
                    if let Inst::BinopI { rhs_imm, .. } = b.func.insts[pc as usize] {
                        get_const_vec(&mut b, &mut const_cache, bytes, lane.store_kind(), rhs_imm);
                    }
                } else {
                    prep_invariant(
                        &mut b,
                        rhs,
                        lane,
                        bytes,
                        &body_op_set,
                        &dom_pre,
                        &mut splat_cache,
                        &mut const_cache,
                        &mut dom_scalar_cache,
                    );
                }
            }
            VecOp::Fma {
                lane,
                bytes,
                acc,
                a,
                b: fb,
                ..
            } => {
                for u in [acc, a, fb] {
                    prep_invariant(
                        &mut b,
                        u,
                        lane,
                        bytes,
                        &body_op_set,
                        &dom_pre,
                        &mut splat_cache,
                        &mut const_cache,
                        &mut dom_scalar_cache,
                    );
                }
            }
            VecOp::FmaByElem {
                lane,
                bytes,
                acc,
                vec_op,
                scalar_op,
                ..
            } => {
                for u in [acc, vec_op] {
                    prep_invariant(
                        &mut b,
                        u,
                        lane,
                        bytes,
                        &body_op_set,
                        &dom_pre,
                        &mut splat_cache,
                        &mut const_cache,
                        &mut dom_scalar_cache,
                    );
                }
                ensure_dominating_scalar(&mut b, scalar_op, &dom_pre, &mut dom_scalar_cache);
            }
            VecOp::MulByElem {
                lane,
                bytes,
                vec_op,
                scalar_op,
                ..
            } => {
                prep_invariant(
                    &mut b,
                    vec_op,
                    lane,
                    bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                ensure_dominating_scalar(&mut b, scalar_op, &dom_pre, &mut dom_scalar_cache);
            }
            VecOp::Store {
                lane, bytes, val, ..
            } => prep_invariant(
                &mut b,
                val,
                lane,
                bytes,
                &body_op_set,
                &dom_pre,
                &mut splat_cache,
                &mut const_cache,
                &mut dom_scalar_cache,
            ),
        }
    }

    // Prepare reduction preheader inits & feed splats in `vec_pre`.
    let mut red_vec_inits: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for red in &plan.reductions {
        match red.kind {
            ReductionKind::IntAssoc { op, feed, .. } => {
                prep_invariant(
                    &mut b,
                    feed,
                    red.lane,
                    red.bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                let ident = if op == BinOp::And { -1 } else { 0 };
                let iv = get_const_vec(
                    &mut b,
                    &mut const_cache,
                    red.bytes,
                    red.lane.store_kind(),
                    ident,
                );
                red_vec_inits.push(iv);
            }
            ReductionKind::OrderedFpFma { a, b: fb, .. } => {
                for u in [a, fb] {
                    prep_invariant(
                        &mut b,
                        u,
                        red.lane,
                        red.bytes,
                        &body_op_set,
                        &dom_pre,
                        &mut splat_cache,
                        &mut const_cache,
                        &mut dom_scalar_cache,
                    );
                }
                red_vec_inits.push(red.init);
            }
            ReductionKind::OrderedFpAddSub { term, .. } => {
                prep_invariant(
                    &mut b,
                    term,
                    red.lane,
                    red.bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                red_vec_inits.push(red.init);
            }
        }
    }

    b.seal_block(vec_pre, vec_pre_start, Terminator::Jmp(vec_body));

    let spt_pos = b.func.insts.len() as u32;
    b.seal_block(scalar_pre_tramp, spt_pos, Terminator::Jmp(plan.header));

    // Emit `vec_body`: ALL phis must come first!
    let vb_start = b.func.insts.len() as u32;
    let byte_iv_phi = zero_iv.map(|ziv| {
        b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, ziv)],
                kind: LoadKind::I64,
            },
            false,
        )
    });
    let elem_iv_phi = (!has_mem).then(|| {
        b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, plan.init)],
                kind: LoadKind::I64,
            },
            false,
        )
    });
    let mut iv_vec_phis: BTreeMap<(Lane, u8), ValueId> = BTreeMap::new();
    for (&(lane, bytes), &(init_vec, _)) in &iv_step_inits {
        let pkind = vec_load_kind(bytes).expect("vec phi kind");
        let phi_id = b.push_inst(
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
            ReductionKind::IntAssoc { .. } => {
                (vec_load_kind(red.bytes).expect("vec phi kind"), false)
            }
            ReductionKind::OrderedFpFma { .. } | ReductionKind::OrderedFpAddSub { .. } => {
                (red.phi_kind, red.lane == Lane::F32)
            }
        };
        let rphi = b.push_inst(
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

    let resolve_vec = |u: ValueId,
                       lane: Lane,
                       bytes: u8,
                       vec_val: &BTreeMap<ValueId, ValueId>,
                       splat_cache: &BTreeMap<(ValueId, Lane, u8), ValueId>|
     -> ValueId {
        vec_val
            .get(&u)
            .or_else(|| splat_cache.get(&(u, lane, bytes)))
            .copied()
            .expect("vector operand materialized")
    };

    for &(pc, ref vop) in &plan.ops {
        match *vop {
            VecOp::IvStep { lane, bytes } => {
                vec_val.insert(pc, iv_vec_phis[&(lane, bytes)]);
            }
            VecOp::Load { mem_idx, bytes } => {
                let sb = acc_start_base[mem_idx];
                let biv = byte_iv_phi.expect("byte_iv_phi present");
                let addr = *body_addr_cache.entry(sb).or_insert_with(|| {
                    b.push_inst(
                        Inst::Binop {
                            op: BinOp::Add,
                            lhs: sb,
                            rhs: biv,
                        },
                        false,
                    )
                });
                let lv = b.push_inst(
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
            VecOp::Forward { lane, bytes, src } => {
                let sv = resolve_vec(src, lane, bytes, &vec_val, &splat_cache);
                vec_val.insert(pc, sv);
            }
            VecOp::Int32ToFp {
                src_bytes,
                plan: cplan,
                src,
            } => {
                let sv = resolve_vec(src, Lane::I32, src_bytes, &vec_val, &splat_cache);
                let res = match cplan {
                    Int32ToFpPlan::SingleRow(row) => b.push_inst(
                        Inst::SimdVal {
                            op: row,
                            imm: None,
                            args: vec![sv],
                        },
                        false,
                    ),
                    Int32ToFpPlan::A64SshllScvtf { sshll_2s, scvtf_2d } => {
                        let wide = b.push_inst(
                            Inst::SimdVal {
                                op: sshll_2s,
                                imm: Some(0),
                                args: vec![sv],
                            },
                            false,
                        );
                        b.push_inst(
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
                        let lo = b.push_inst(
                            Inst::SimdVal {
                                op: cvtdq2pd,
                                imm: None,
                                args: vec![sv],
                            },
                            false,
                        );
                        let hi_i32 = b.push_inst(
                            Inst::SimdVal {
                                op: pshufd,
                                imm: Some(0x4E),
                                args: vec![sv],
                            },
                            false,
                        );
                        let hi = b.push_inst(
                            Inst::SimdVal {
                                op: cvtdq2pd,
                                imm: None,
                                args: vec![hi_i32],
                            },
                            false,
                        );
                        let lo256 = b.push_inst(
                            Inst::SimdVal {
                                op: zext256,
                                imm: None,
                                args: vec![lo],
                            },
                            false,
                        );
                        b.push_inst(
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
                        let lo_i = b.push_inst(
                            Inst::SimdVal {
                                op: extract128,
                                imm: Some(0),
                                args: vec![sv],
                            },
                            false,
                        );
                        let hi_i = b.push_inst(
                            Inst::SimdVal {
                                op: extract128,
                                imm: Some(1),
                                args: vec![sv],
                            },
                            false,
                        );
                        let lo_f = b.push_inst(
                            Inst::SimdVal {
                                op: cvtdq2ps,
                                imm: None,
                                args: vec![lo_i],
                            },
                            false,
                        );
                        let hi_f = b.push_inst(
                            Inst::SimdVal {
                                op: cvtdq2ps,
                                imm: None,
                                args: vec![hi_i],
                            },
                            false,
                        );
                        let lo256 = b.push_inst(
                            Inst::SimdVal {
                                op: zext256,
                                imm: None,
                                args: vec![lo_f],
                            },
                            false,
                        );
                        b.push_inst(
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
                lane,
                bytes,
                cmp_lane,
                cmp_plan,
                blend_plan,
                cmp_lhs,
                cmp_rhs,
                cmp_rhs_imm,
                v_true,
                v_false,
            } => {
                let mut cl = resolve_vec(cmp_lhs, cmp_lane, bytes, &vec_val, &splat_cache);
                let mut cr = if cmp_rhs != NO_VALUE {
                    resolve_vec(cmp_rhs, cmp_lane, bytes, &vec_val, &splat_cache)
                } else {
                    const_cache[&(cmp_lane.bytes(), bytes, cmp_rhs_imm.expect("cmp_rhs_imm"))]
                };
                let mask = match cmp_plan {
                    CmpMaskPlan::IntRow {
                        row,
                        swap,
                        invert,
                        xor_sign_bias,
                    } => {
                        if xor_sign_bias {
                            let sb = 1i64 << (8 * u32::from(cmp_lane.bytes()) - 1);
                            let bias_v = const_cache[&(cmp_lane.bytes(), bytes, sb)];
                            cl = b.push_inst(
                                Inst::VecBinop {
                                    op: BinOp::Xor,
                                    lane: cmp_lane.vec_lane(),
                                    bytes,
                                    lhs: cl,
                                    rhs: bias_v,
                                },
                                false,
                            );
                            cr = b.push_inst(
                                Inst::VecBinop {
                                    op: BinOp::Xor,
                                    lane: cmp_lane.vec_lane(),
                                    bytes,
                                    lhs: cr,
                                    rhs: bias_v,
                                },
                                false,
                            );
                        }
                        let args = if swap { vec![cr, cl] } else { vec![cl, cr] };
                        let mut m = b.push_inst(
                            Inst::SimdVal {
                                op: row,
                                imm: None,
                                args,
                            },
                            false,
                        );
                        if invert {
                            let ones = const_cache[&(4, bytes, -1)];
                            m = b.push_inst(
                                Inst::VecBinop {
                                    op: BinOp::Xor,
                                    lane: VecLane::I32,
                                    bytes,
                                    lhs: m,
                                    rhs: ones,
                                },
                                false,
                            );
                        }
                        m
                    }
                    CmpMaskPlan::FloatVvI { row, imm, swap } => {
                        let args = if swap { vec![cr, cl] } else { vec![cl, cr] };
                        b.push_inst(
                            Inst::SimdVal {
                                op: row,
                                imm: Some(imm),
                                args,
                            },
                            false,
                        )
                    }
                    CmpMaskPlan::FloatVv { row, swap, invert } => {
                        let args = if swap { vec![cr, cl] } else { vec![cl, cr] };
                        let mut m = b.push_inst(
                            Inst::SimdVal {
                                op: row,
                                imm: None,
                                args,
                            },
                            false,
                        );
                        if invert {
                            let ones = const_cache[&(4, bytes, -1)];
                            m = b.push_inst(
                                Inst::VecBinop {
                                    op: BinOp::Xor,
                                    lane: VecLane::I32,
                                    bytes,
                                    lhs: m,
                                    rhs: ones,
                                },
                                false,
                            );
                        }
                        m
                    }
                };
                let vt = resolve_vec(v_true, lane, bytes, &vec_val, &splat_cache);
                let vf_v = resolve_vec(v_false, lane, bytes, &vec_val, &splat_cache);
                let blended = match blend_plan {
                    BlendPlan::A64BitSelect(row) => b.push_inst(
                        Inst::SimdVal {
                            op: row,
                            imm: None,
                            args: vec![mask, vt, vf_v],
                        },
                        false,
                    ),
                    BlendPlan::X86BlendVar(row) => b.push_inst(
                        Inst::SimdVal {
                            op: row,
                            imm: None,
                            args: vec![vf_v, vt, mask],
                        },
                        false,
                    ),
                };
                vec_val.insert(pc, blended);
            }
            VecOp::Unary {
                lane,
                bytes,
                plan: uplan,
                src,
            } => {
                let sv = resolve_vec(src, lane, bytes, &vec_val, &splat_cache);
                let res = match uplan {
                    UnaryPlan::SimdRow(row) => b.push_inst(
                        Inst::SimdVal {
                            op: row,
                            imm: None,
                            args: vec![sv],
                        },
                        false,
                    ),
                    UnaryPlan::ZeroSub => {
                        let zv = const_cache[&(lane.bytes(), bytes, 0)];
                        b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::Sub,
                                lane: lane.vec_lane(),
                                bytes,
                                lhs: zv,
                                rhs: sv,
                            },
                            false,
                        )
                    }
                    UnaryPlan::SignXor(imm, sk, vl) => {
                        let mv = const_cache[&(sk.bytes(), bytes, imm)];
                        b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::Xor,
                                lane: vl,
                                bytes,
                                lhs: sv,
                                rhs: mv,
                            },
                            false,
                        )
                    }
                };
                vec_val.insert(pc, res);
            }
            VecOp::ConstShift {
                lane,
                bytes,
                row,
                imm,
                lhs,
            } => {
                let lv = resolve_vec(lhs, lane, bytes, &vec_val, &splat_cache);
                let res = b.push_inst(
                    Inst::SimdVal {
                        op: row,
                        imm: Some(imm),
                        args: vec![lv],
                    },
                    false,
                );
                vec_val.insert(pc, res);
            }
            VecOp::Binary {
                lane,
                bytes,
                plan: bplan,
                lhs,
                rhs,
            } => {
                let lv = resolve_vec(lhs, lane, bytes, &vec_val, &splat_cache);
                let rv = if rhs == NO_VALUE {
                    let Inst::BinopI { rhs_imm, .. } = b.func.insts[pc as usize] else {
                        unreachable!("BinopI expected");
                    };
                    const_cache[&(lane.bytes(), bytes, rhs_imm)]
                } else {
                    resolve_vec(rhs, lane, bytes, &vec_val, &splat_cache)
                };
                let res = b.push_inst(bplan.emit(lane, bytes, lv, rv), false);
                vec_val.insert(pc, res);
            }
            VecOp::Fma {
                lane,
                bytes,
                row,
                acc,
                a,
                b: fb,
            } => {
                let cv = resolve_vec(acc, lane, bytes, &vec_val, &splat_cache);
                let av = resolve_vec(a, lane, bytes, &vec_val, &splat_cache);
                let bv = resolve_vec(fb, lane, bytes, &vec_val, &splat_cache);
                let res = b.push_inst(
                    Inst::SimdVal {
                        op: row,
                        imm: None,
                        args: vec![cv, av, bv],
                    },
                    false,
                );
                vec_val.insert(pc, res);
            }
            VecOp::FmaByElem {
                lane,
                bytes,
                row,
                acc,
                vec_op,
                scalar_op,
            } => {
                let cv = resolve_vec(acc, lane, bytes, &vec_val, &splat_cache);
                let vv = resolve_vec(vec_op, lane, bytes, &vec_val, &splat_cache);
                let sv = dom_scalar_cache.get(&scalar_op).copied().unwrap_or(scalar_op);
                let res = b.push_inst(
                    Inst::SimdVal {
                        op: row,
                        imm: Some(0),
                        args: vec![cv, vv, sv],
                    },
                    false,
                );
                vec_val.insert(pc, res);
            }
            VecOp::MulByElem {
                lane,
                bytes,
                row,
                vec_op,
                scalar_op,
            } => {
                let vv = resolve_vec(vec_op, lane, bytes, &vec_val, &splat_cache);
                let sv = dom_scalar_cache.get(&scalar_op).copied().unwrap_or(scalar_op);
                let res = b.push_inst(
                    Inst::SimdVal {
                        op: row,
                        imm: Some(0),
                        args: vec![vv, sv],
                    },
                    false,
                );
                vec_val.insert(pc, res);
            }
            VecOp::Store {
                mem_idx,
                lane,
                bytes,
                val,
            } => {
                let sb = acc_start_base[mem_idx];
                let biv = byte_iv_phi.expect("byte_iv_phi present");
                let addr = *body_addr_cache.entry(sb).or_insert_with(|| {
                    b.push_inst(
                        Inst::Binop {
                            op: BinOp::Add,
                            lhs: sb,
                            rhs: biv,
                        },
                        false,
                    )
                });
                let vv = resolve_vec(val, lane, bytes, &vec_val, &splat_cache);
                b.push_inst(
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

    // Emit reduction updates in `vec_body`.
    let mut hi128_cache: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    let mut red_body_nexts: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for (ri, red) in plan.reductions.iter().enumerate() {
        let cur_acc = red_body_phis[ri];
        let next_acc = match red.kind {
            ReductionKind::IntAssoc { feed, .. } => {
                let fv = resolve_vec(feed, red.lane, red.bytes, &vec_val, &splat_cache);
                let bplan = red.int_vec_op.expect("int_vec_op present");
                b.push_inst(bplan.emit(red.lane, red.bytes, cur_acc, fv), false)
            }
            ReductionKind::OrderedFpFma {
                a,
                b: fb,
                neg_product,
            } => {
                let va = resolve_vec(a, red.lane, red.bytes, &vec_val, &splat_cache);
                let vb = resolve_vec(fb, red.lane, red.bytes, &vec_val, &splat_cache);
                let is_f32 = red.lane == Lane::F32;
                let mut acc_s = cur_acc;
                for k in 0..plan.vf {
                    let ak = emit_vec_extract_scalar(
                        &mut b,
                        va,
                        red.lane,
                        red.bytes,
                        k,
                        extract_256,
                        &mut hi128_cache,
                    );
                    let bk = emit_vec_extract_scalar(
                        &mut b,
                        vb,
                        red.lane,
                        red.bytes,
                        k,
                        extract_256,
                        &mut hi128_cache,
                    );
                    acc_s = b.push_inst(
                        Inst::Fma {
                            a: ak,
                            b: bk,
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
                let vt = resolve_vec(term, red.lane, red.bytes, &vec_val, &splat_cache);
                let is_f32 = red.lane == Lane::F32;
                let op = if is_sub { BinOp::Fsub } else { BinOp::Fadd };
                let mut acc_s = cur_acc;
                for k in 0..plan.vf {
                    let tk = emit_vec_extract_scalar(
                        &mut b,
                        vt,
                        red.lane,
                        red.bytes,
                        k,
                        extract_256,
                        &mut hi128_cache,
                    );
                    acc_s = b.push_inst(
                        Inst::Binop {
                            op,
                            lhs: acc_s,
                            rhs: tk,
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
        let next_iv = b.push_inst(
            Inst::VecBinop {
                op: BinOp::Add,
                lane: lane.vec_lane(),
                bytes,
                lhs: iv_phi,
                rhs: step_vf,
            },
            false,
        );
        iv_vec_nexts.push((iv_phi, next_iv));
    }
    let byte_iv_next = byte_iv_phi.map(|biv| {
        b.push_inst(
            Inst::BinopI {
                op: BinOp::Add,
                lhs: biv,
                rhs_imm: i64::from(plan.bytes),
            },
            false,
        )
    });
    let elem_iv_next = elem_iv_phi.map(|eiv| {
        b.push_inst(
            Inst::BinopI {
                op: BinOp::Add,
                lhs: eiv,
                rhs_imm: vf_i64,
            },
            false,
        )
    });
    b.seal_block(vec_body, vb_start, Terminator::Jmp(vec_latch));

    // Emit `vec_latch`.
    let vl_start = b.func.insts.len() as u32;
    let vec_cond = if let Some(bnext) = byte_iv_next {
        b.push_inst(
            Inst::Binop {
                op: BinOp::Ne,
                lhs: bnext,
                rhs: byte_end,
            },
            false,
        )
    } else {
        b.push_inst(
            Inst::Binop {
                op: BinOp::Ne,
                lhs: elem_iv_next.expect("elem_iv_next present"),
                rhs: vec_end,
            },
            false,
        )
    };
    b.seal_block(
        vec_latch,
        vl_start,
        Terminator::Bnz {
            cond: vec_cond,
            target: vec_body,
            fall_through: vec_exit_tramp,
        },
    );

    // Emit `vec_exit_tramp`: finalize horizontal reductions for associative int accumulators.
    let vet_start = b.func.insts.len() as u32;
    let mut red_exit_scalars: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for (ri, red) in plan.reductions.iter().enumerate() {
        let next_v = red_body_nexts[ri];
        match red.kind {
            ReductionKind::IntAssoc { op, ext_kind, .. } => {
                let h = emit_horiz_int_reduction(&mut b, red, next_v, ext_kind);
                let ident = if op == BinOp::And { -1 } else { 0 };
                let init_is_ident = matches!(b.func.insts[red.init as usize], Inst::Imm(c) if c == ident);
                let merged = if init_is_ident {
                    h
                } else {
                    let sum = b.push_inst(
                        Inst::Binop {
                            op,
                            lhs: red.init,
                            rhs: h,
                        },
                        false,
                    );
                    if ext_kind != LoadKind::I64 {
                        b.push_inst(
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
            ReductionKind::OrderedFpFma { .. } | ReductionKind::OrderedFpAddSub { .. } => {
                red_exit_scalars.push(next_v);
            }
        }
    }
    b.seal_block(vec_exit_tramp, vet_start, Terminator::Jmp(plan.header));

    // Patch back-edges on `vec_body` phis.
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

    // Redirect `pre` -> `guard_trip` and update `header`'s IV and reduction phis.
    func.blocks[plan.pre as usize].terminator = Terminator::Jmp(guard_trip);
    if let Some(p) = func.predicted.get_mut(plan.pre as usize) {
        *p = None;
    }
    if let Inst::Phi { incoming, .. } = &mut func.insts[plan.iv_phi as usize] {
        for (pb, _) in incoming.iter_mut() {
            if *pb == plan.pre {
                *pb = scalar_pre_tramp;
            }
        }
        let _ = plan.latch;
        incoming.push((vec_exit_tramp, vec_end));
    }
    for (ri, red) in plan.reductions.iter().enumerate() {
        if let Inst::Phi { incoming, .. } = &mut func.insts[red.phi as usize] {
            for (pb, _) in incoming.iter_mut() {
                if *pb == plan.pre {
                    *pb = scalar_pre_tramp;
                }
            }
            incoming.push((vec_exit_tramp, red_exit_scalars[ri]));
        }
    }

    vec_body
}
