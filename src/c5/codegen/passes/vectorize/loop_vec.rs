//! Counted-loop auto-vectorization over the shared SIMD rows (#2037).
//!
//! Recognizes innermost canonical counted loops (`for (i = init; i < bound; i++)`)
//! whose body executes unit-stride array loads/stores and vectorizable pure
//! operations over one element lane width. For each profitable loop:
//!
//! 1. Guards the vector path on `n_iters >= min_trip` (falling back to the
//!    original scalar loop on zero/negative/short trip counts).
//! 2. Uses [`Alias::disjoint`] to disambiguate accesses across `restrict`
//!    parameters, stack slots, and distinct globals; when unproven (up to
//!    [`MAX_RUNTIME_CHECKS`] pairs), emits a preheader pointer-range overlap
//!    check that branches to the scalar loop on overlap.
//! 3. Executes `vec_iters = n_iters & !(VF - 1)` iterations in a rotated-ready
//!    vector loop (`byte_iv` stepping by `W = VF * elem_bytes`), then hands
//!    `vec_end = init + vec_iters` to the original scalar loop header to
//!    finish the `0 .. VF - 1` tail elements and preserve header dominance.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::super::super::ssa::alias::Alias;
use super::super::super::ssa::mem2reg::{DomOrder, dominators, predecessors};
use super::super::layout::{natural_loops, rpo_numbers};
use super::Options;
use super::target_ops::{
    BinPlan, Lane, UnaryPlan, find_fp_by_scalar_elem, lower_binop, lower_const_shift, lower_fma,
    lower_neg, slp_widths, splat_cost, vec_const_cost, vec_load_kind, vec_store_kind,
};
use crate::c5::ir::{
    BinOp, Block, BlockId, FunctionSsa, IndexExt, Inst, InstSrc, LoadKind, NO_VALUE, StoreKind,
    Terminator, ValueId,
};
use crate::c5::simd::{Addend, FOp, Form, Sem};

const MAX_LOOPS_PER_FUNC: usize = 16;
const MAX_BODY_BLOCKS: usize = 3;
const MAX_RUNTIME_CHECKS: usize = 6;
const MAX_ADDR_DEPTH: u32 = 8;
const NO_BLOCK: BlockId = BlockId::MAX;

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

type BaseKey = (Vec<ValueId>, Vec<(ValueId, u8)>);
type BaseDispKey = (BaseKey, i64);

#[derive(Clone, Debug)]
struct BaseExpr {
    /// Loop-invariant terms summed to form the base pointer.
    terms: Vec<ValueId>,
    /// Scaled loop-invariant terms `(val, shift_amount)` summed into the base.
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

#[derive(Clone, Debug)]
enum VecOp {
    Load {
        mem_idx: usize,
    },
    Binary {
        plan: BinPlan,
        lhs: ValueId,
        rhs: ValueId,
    },
    ConstShift {
        row: u32,
        imm: u8,
        lhs: ValueId,
    },
    Unary {
        plan: UnaryPlan,
        src: ValueId,
    },
    Fma {
        row: u32,
        acc: ValueId,
        a: ValueId,
        b: ValueId,
    },
    FmaByElem {
        row: u32,
        acc: ValueId,
        vec_op: ValueId,
        scalar_op: ValueId,
    },
    MulByElem {
        row: u32,
        vec_op: ValueId,
        scalar_op: ValueId,
    },
    Forward {
        src: ValueId,
    },
    Store {
        mem_idx: usize,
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
    /// Pairs of indices `(w_idx, o_idx)` into `accesses` requiring a runtime
    /// range non-overlap check.
    runtime_checks: Vec<(usize, usize)>,
    /// Ordered instructions to emit in `vec_body`, as `(orig_scalar_val, VecOp)`.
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
        // Restrict to innermost loops: no other natural loop has its header inside `lp.body`.
        let is_innermost = loops
            .iter()
            .enumerate()
            .all(|(oj, other)| oj == li || lp.body.binary_search(&other.header).is_err());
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

/// For each value, record whether all of its uses lie inside a given set of blocks.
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

    // Walk body chain `enter -> ... -> latch -> header`: single predecessor,
    // unconditional edges only (no mid-body exits).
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

    // Single integer induction-variable phi in `header` for MVP.
    let mut iv_phi_entry: Option<(ValueId, ValueId, ValueId)> = None;
    for pc in func.blocks[header as usize].inst_range.clone() {
        match &func.insts[pc as usize] {
            Inst::Phi {
                incoming,
                kind: LoadKind::I64,
            } => {
                if iv_phi_entry.is_some() || incoming.len() != 2 {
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
                iv_phi_entry = Some((pc, init, back));
            }
            Inst::Phi { .. } => return None,
            // Header must contain only side-effect-free comparison/extension ops
            // because `vec_exit_tramp -> header` evaluates `header` once at `vec_end`.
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
    let (iv_phi, init, back) = iv_phi_entry?;
    if !is_available_at_pre(init, pre, idom, dom, holder) {
        return None;
    }

    // Verify unit-step `+1` back-edge value on `iv_phi`.
    let step_kind = match_iv_plus_one(func, back, iv_phi)?;

    // Match header exit condition `iv < bound` (signed or unsigned).
    let (bound, is_unsigned) = match_header_bound(
        func,
        cond,
        continues_on_nonzero,
        iv_phi,
        init,
        step_kind,
        pre,
        idom,
        dom,
        holder,
    )?;

    Some(LoopCandidate {
        pre,
        header,
        body_blocks,
        latch,
        iv_phi,
        init,
        bound,
        is_unsigned,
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
                step_width != StepWidth::U32
                    && fits_i32(func, init)
                    && match bound {
                        BoundVal::Const(c) => i32::try_from(c).is_ok(),
                        BoundVal::Value(bv) => fits_i32(func, bv),
                    }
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
    // `cmp32` is populated later, but guard against 32-bit comparison mismatches on U32 steps.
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

/// Decompose an address expression inside the loop into `base_expr + stride * iv + disp`.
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
        } if amount <= 3 => sub(lhs).and_then(|l| {
            sub(rhs)
                .and_then(|r| r.scale_by_shift(amount))
                .and_then(|r| l.add(r))
        }),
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
    let dec = |x: ValueId| {
        decompose_addr(
            func,
            x,
            iv_phi,
            pre,
            idom,
            dom,
            holder,
            loop_inv,
            MAX_ADDR_DEPTH,
        )
    };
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
            scale,
            disp,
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
            scale,
            disp,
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

    // Collect all memory accesses in `body_blocks`; reject any unsupported or
    // live-out instruction in `body_blocks`.
    let mut accesses: Vec<MemAccess> = Vec::new();
    let mut mem_by_inst: BTreeMap<ValueId, usize> = BTreeMap::new();
    let mut body_insts: Vec<ValueId> = Vec::new();
    let mut lane_opt: Option<Lane> = None;
    let mut n_stores = 0usize;

    for &b in &cand.body_blocks {
        for pc in func.blocks[b as usize].inst_range.clone() {
            // No value defined in `body_blocks` may have a reader outside `loop_set`.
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
                if let Some(l) = lane_opt {
                    if l != acc.lane {
                        return None;
                    }
                } else {
                    lane_opt = Some(acc.lane);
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

    let lane = lane_opt?;
    if n_stores == 0 {
        return None;
    }

    // Try candidate vector byte widths widest first (`32, 16` under AVX2, `16` on AArch64/SSE2).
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
        if let Some(ops) = build_vec_ops(
            func,
            opts,
            cand,
            lane,
            bytes,
            &body_insts,
            &accesses,
            &mem_by_inst,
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
                ops,
            });
        }
    }
    None
}

/// Verify intra-loop memory dependencies at vector width `bytes` (`W = VF * elem_bytes`),
/// returning any `(write_idx, other_idx)` pairs needing runtime range checks.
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
                // Same base pointer: `addr_b(iv) - addr_a(iv) == b.disp - a.disp`.
                let d = b.disp - a.disp;
                if d == 0 {
                    // Exact same element in program order (`a[k] = a[k] + c`):
                    // vector load/store in program order preserves all VF lanes.
                    continue;
                }
                // Non-zero constant byte distance on the same base: safe iff
                // no two lanes within one `W`-byte chunk touch the same byte.
                if d.abs() < w_bytes {
                    return None;
                }
                continue;
            }

            // Distinct base expressions: ask `Alias` if single-term bases with
            // identical `+ iv * scale` stride are statically disjoint over `W` bytes.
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
        // Both accesses advance by the same `+ iv * elem_bytes` per iteration,
        // so `addr_a(iv) - addr_b(iv) == (ba + disp_a) - (bb + disp_b)` is
        // invariant across iterations: `W`-byte disjointness at `iv = 0` proves
        // no overlap within any `[m * VF .. (m + 1) * VF)` vector chunk.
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

#[allow(clippy::too_many_arguments)]
fn build_vec_ops(
    func: &FunctionSsa,
    opts: &Options,
    cand: &LoopCandidate,
    lane: Lane,
    bytes: u8,
    body_insts: &[ValueId],
    accesses: &[MemAccess],
    mem_by_inst: &BTreeMap<ValueId, usize>,
    loop_inv: &BTreeSet<ValueId>,
    idom: &[BlockId],
    dom: &DomOrder,
    holder: &[BlockId],
) -> Option<Vec<(ValueId, VecOp)>> {
    // Backward demand mark starting from the loop's unit-stride stores.
    // Loop-invariant scalar subtrees (`loop_inv`) stop the vector walk so they
    // materialize once as scalars in `vec_pre` and broadcast once via `VecSplat`!
    let varying_body_set: BTreeSet<ValueId> = body_insts
        .iter()
        .copied()
        .filter(|pc| !loop_inv.contains(pc))
        .collect();
    let is_inv = |u: ValueId| -> bool {
        loop_inv.contains(&u) || is_invariant_scalar(func, u, cand.pre, idom, dom, holder)
    };
    let mut needed: BTreeSet<ValueId> = BTreeSet::new();
    let mut work: Vec<ValueId> = Vec::new();

    for acc in accesses {
        if acc.is_store {
            let val = match func.insts[acc.inst as usize] {
                Inst::Store { value, .. } | Inst::StoreIndexed { value, .. } => value,
                _ => return None,
            };
            if varying_body_set.contains(&val) && !mem_by_inst.contains_key(&val) {
                if needed.insert(val) {
                    work.push(val);
                }
            } else if mem_by_inst.contains_key(&val) {
                needed.insert(val);
            } else if !is_inv(val) {
                return None;
            }
        }
    }

    let can_vec_operand = |v: ValueId| -> bool { varying_body_set.contains(&v) || is_inv(v) };

    while let Some(v) = work.pop() {
        if mem_by_inst.contains_key(&v) {
            continue;
        }
        let mut push_dep = |u: ValueId| -> bool {
            if !can_vec_operand(u) {
                return false;
            }
            if varying_body_set.contains(&u) && !mem_by_inst.contains_key(&u) && needed.insert(u) {
                work.push(u);
            } else if mem_by_inst.contains_key(&u) {
                needed.insert(u);
            }
            true
        };
        match func.insts[v as usize] {
            Inst::Imm(_) => {}
            Inst::Copy { value, .. } => {
                if !push_dep(value) {
                    return None;
                }
            }
            Inst::Extend { value, kind, .. }
                if !lane.is_float() && lane.is_narrow_int() && kind.bytes() >= lane.bytes() =>
            {
                if !push_dep(value) {
                    return None;
                }
            }
            Inst::Neg(x) | Inst::Fneg(x) => {
                if !push_dep(x) {
                    return None;
                }
            }
            Inst::Binop { lhs, rhs, .. } => {
                if !push_dep(lhs) || !push_dep(rhs) {
                    return None;
                }
            }
            Inst::BinopI { lhs, .. } => {
                if !push_dep(lhs) {
                    return None;
                }
            }
            Inst::Fma { a, b, c, .. } => {
                if !push_dep(a) || !push_dep(b) || !push_dep(c) {
                    return None;
                }
            }
            _ => return None,
        }
    }

    // Build forward vector op sequence in original execution order, preserving
    // load/store relative ordering and evaluating profitability.
    let mut ops: Vec<(ValueId, VecOp)> = Vec::new();
    let mut scalar_cost = 0i32;
    let mut vec_body_cost = 0i32;
    let mut pre_splats: BTreeSet<ValueId> = BTreeSet::new();
    let mut pre_consts: BTreeSet<i64> = BTreeSet::new();

    let note_operand_splat =
        |u: ValueId, pre_consts: &mut BTreeSet<i64>, pre_splats: &mut BTreeSet<ValueId>| {
            if !varying_body_set.contains(&u) {
                if !lane.is_float()
                    && let Inst::Imm(c) = func.insts[u as usize]
                {
                    pre_consts.insert(c);
                } else {
                    pre_splats.insert(u);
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
                note_operand_splat(val, &mut pre_consts, &mut pre_splats);
                ops.push((pc, VecOp::Store { mem_idx: midx, val }));
                scalar_cost += 1;
                vec_body_cost += 1;
            } else if needed.contains(&pc) {
                ops.push((pc, VecOp::Load { mem_idx: midx }));
                scalar_cost += 1;
                vec_body_cost += 1;
            }
            continue;
        }
        if !needed.contains(&pc) {
            continue;
        }
        match func.insts[pc as usize] {
            Inst::Imm(_) => {
                // Handled as invariant splat/const when referenced by a consumer.
            }
            Inst::Copy { value, .. } => {
                note_operand_splat(value, &mut pre_consts, &mut pre_splats);
                ops.push((pc, VecOp::Forward { src: value }));
            }
            Inst::Extend { value, kind, .. }
                if !lane.is_float() && lane.is_narrow_int() && kind.bytes() >= lane.bytes() =>
            {
                note_operand_splat(value, &mut pre_consts, &mut pre_splats);
                ops.push((pc, VecOp::Forward { src: value }));
            }
            Inst::Neg(src) => {
                let plan = lower_neg(opts.target, opts.x86_features, lane, bytes, false)?;
                note_operand_splat(src, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += plan.cost(opts.target);
                ops.push((pc, VecOp::Unary { plan, src }));
            }
            Inst::Fneg(src) => {
                let plan = lower_neg(opts.target, opts.x86_features, lane, bytes, true)?;
                note_operand_splat(src, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += plan.cost(opts.target);
                ops.push((pc, VecOp::Unary { plan, src }));
            }
            Inst::Binop { op, lhs, rhs } => {
                let cop = super::target_ops::canonical_binop(op);
                if matches!(cop, BinOp::Shl | BinOp::Shr | BinOp::Shru)
                    && let Inst::Imm(c) = func.insts[rhs as usize]
                    && let Some((row, imm)) =
                        lower_const_shift(opts.target, opts.x86_features, lane, bytes, cop, c)
                {
                    note_operand_splat(lhs, &mut pre_consts, &mut pre_splats);
                    scalar_cost += 1;
                    vec_body_cost += 1;
                    ops.push((pc, VecOp::ConstShift { row, imm, lhs }));
                    continue;
                }
                if cop == BinOp::Fmul && bytes == 16 {
                    let lhs_inv = !varying_body_set.contains(&lhs);
                    let rhs_inv = !varying_body_set.contains(&rhs);
                    if (rhs_inv && !lhs_inv || lhs_inv && !rhs_inv)
                        && let Some(row) = find_fp_by_scalar_elem(
                            opts.target,
                            Sem::Float(FOp::Mul, lane.bytes(), false),
                            Form::VvI,
                            lane,
                            bytes,
                        )
                    {
                        let (vec_op, scalar_op) = if rhs_inv { (lhs, rhs) } else { (rhs, lhs) };
                        scalar_cost += 1;
                        vec_body_cost += 1;
                        ops.push((
                            pc,
                            VecOp::MulByElem {
                                row,
                                vec_op,
                                scalar_op,
                            },
                        ));
                        continue;
                    }
                }
                let plan = lower_binop(opts.target, opts.x86_features, lane, bytes, cop)?;
                note_operand_splat(lhs, &mut pre_consts, &mut pre_splats);
                note_operand_splat(rhs, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += 1;
                ops.push((pc, VecOp::Binary { plan, lhs, rhs }));
            }
            Inst::BinopI { op, lhs, rhs_imm } => {
                if matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru) {
                    let (row, imm) = lower_const_shift(
                        opts.target,
                        opts.x86_features,
                        lane,
                        bytes,
                        op,
                        rhs_imm,
                    )?;
                    note_operand_splat(lhs, &mut pre_consts, &mut pre_splats);
                    scalar_cost += 1;
                    vec_body_cost += 1;
                    ops.push((pc, VecOp::ConstShift { row, imm, lhs }));
                } else {
                    let plan = lower_binop(opts.target, opts.x86_features, lane, bytes, op)?;
                    note_operand_splat(lhs, &mut pre_consts, &mut pre_splats);
                    pre_consts.insert(rhs_imm);
                    scalar_cost += 1;
                    vec_body_cost += 1;
                    ops.push((
                        pc,
                        VecOp::Binary {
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
                if !neg_addend && bytes == 16 {
                    let a_inv = !varying_body_set.contains(&a);
                    let b_inv = !varying_body_set.contains(&b);
                    if (b_inv && !a_inv || a_inv && !b_inv)
                        && let Some(row) = find_fp_by_scalar_elem(
                            opts.target,
                            Sem::FloatFma(lane.bytes(), neg_product, Addend::Plus),
                            Form::VvvI,
                            lane,
                            bytes,
                        )
                    {
                        let (vec_op, scalar_op) = if b_inv { (a, b) } else { (b, a) };
                        note_operand_splat(c, &mut pre_consts, &mut pre_splats);
                        scalar_cost += 1;
                        vec_body_cost += 1;
                        ops.push((
                            pc,
                            VecOp::FmaByElem {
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
                    lane,
                    bytes,
                    neg_product,
                    neg_addend,
                )?;
                note_operand_splat(c, &mut pre_consts, &mut pre_splats);
                note_operand_splat(a, &mut pre_consts, &mut pre_splats);
                note_operand_splat(b, &mut pre_consts, &mut pre_splats);
                scalar_cost += 1;
                vec_body_cost += 1;
                ops.push((pc, VecOp::Fma { row, acc: c, a, b }));
            }
            _ => return None,
        }
    }

    let vf = i32::from(bytes / lane.bytes());
    let mut pre_cost = 0i32;
    for _ in &pre_splats {
        pre_cost += splat_cost(opts.target, lane);
    }
    for &c in &pre_consts {
        pre_cost += vec_const_cost(opts.target, lane, c);
    }
    // Per `VF` scalar iterations, scalar body executes `VF * scalar_cost` ops
    // while vector body executes `vec_body_cost` ops (+ 1 address add per distinct base).
    let n_bases = accesses
        .iter()
        .map(|a| (a.base.canonical_key(), a.disp))
        .collect::<BTreeSet<_>>()
        .len() as i32;
    if vec_body_cost + n_bases >= vf * scalar_cost + vf - 1 && pre_cost > 0 {
        return None;
    }
    let _ = pre_cost;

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

fn apply_plan(func: &mut FunctionSsa, plan: &LoopPlan) -> BlockId {
    // Collect all values defined outside the loop (`holder != header && holder not in body`)
    // that dominate `pre`; any loop-invariant scalar tree inside the loop is cloned
    // in topological order into the vector preheader via `ensure_dominating_scalar`.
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

    let mut b = Builder {
        func,
        scope_block: plan.header,
    };

    // Allocate the new CFG blocks up front. Because `guard_trip` guarantees
    // `n_iters >= VF`, the vector loop executes at least one chunk and is
    // emitted directly in bottom-tested (`do ... while`) form:
    //   `pre` -> `guard_trip` -> (`alias_check` ->) `vec_pre` -> `vec_body` <-> `vec_latch`
    //                 |                  |                                          |
    //                 +------------------+--> `scalar_pre_tramp`    `vec_exit_tramp` <-+
    //                                                |                     |
    //                                                +----> `header` <-----+
    let guard_trip = b.new_block();
    let alias_block = (!plan.runtime_checks.is_empty()).then(|| b.new_block());
    let scalar_pre_tramp = b.new_block();
    let vec_pre = b.new_block();
    let vec_body = b.new_block();
    let vec_latch = b.new_block();
    let vec_exit_tramp = b.new_block();

    let elem_bytes = i64::from(plan.lane.bytes());
    let elem_shift = plan.lane.bytes().trailing_zeros() as i64;
    let vf_i64 = i64::from(plan.vf);
    let min_trip = if plan.runtime_checks.is_empty() {
        vf_i64
    } else {
        vf_i64.max(8)
    };
    let init_is_zero = matches!(b.func.insts[plan.init as usize], Inst::Imm(0));

    // 1. Emit `guard_trip`: verify `init < bound && (bound - init) >= min_trip`,
    //    and compute `n_iters`, `vec_iters`, `vec_end`, `byte_end`, plus
    //    `start_base` per distinct `(base, disp)` so both `alias_block` and
    //    `vec_pre`/`vec_body` share them!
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

    // Helper closure to build `start_base = base + init * elem_bytes + disp` once
    // in the dominating preheader block (`alias_block` if present, else `vec_pre`).
    let pre_calc_block = alias_block.unwrap_or(vec_pre);
    let pre_calc_start = b.func.insts.len() as u32;

    let vec_iters = b.push_inst(
        Inst::BinopI {
            op: BinOp::And,
            lhs: n_iters,
            rhs_imm: !(vf_i64 - 1),
        },
        false,
    );
    let byte_end = if elem_shift == 0 {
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
    let init_byte_off = if init_is_zero {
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

    // Materialize `start_base` for each distinct `(base_key, disp)` in `plan.accesses`.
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
        let _ = elem_bytes;
        base_map.insert(key, sb);
        acc_start_base.push(sb);
    }

    // 2. If runtime overlap checks exist, emit them in `alias_block` and seal it.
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
        let _ = pre_calc_block;
        pre_calc_start
    };

    // 3. Emit `scalar_pre_tramp` (empty trampoline to `header`).
    let spt_pos = b.func.insts.len() as u32;
    // Wait: seal `vec_pre` first so `vec_pre_start .. end` stays contiguous!
    let _ = spt_pos;

    // 4. Finish `vec_pre`: `vec_end`, `zero_iv`, and loop-invariant vector splats/consts.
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
    let zero_iv = b.push_inst(Inst::Imm(0), false);

    // Pre-materialize invariant splats / vector constants in `vec_pre` so they
    // execute once outside the vector loop.
    let body_op_set: BTreeSet<ValueId> = plan.ops.iter().map(|&(pc, _)| pc).collect();
    let mut splat_cache: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    let mut const_cache: BTreeMap<(u8, i64), ValueId> = BTreeMap::new();

    fn get_const_vec(
        b: &mut Builder<'_>,
        const_cache: &mut BTreeMap<(u8, i64), ValueId>,
        bytes: u8,
        sk: StoreKind,
        imm: i64,
    ) -> ValueId {
        let key = (sk.bytes(), imm);
        if let Some(&cv) = const_cache.get(&key) {
            return cv;
        }
        let cv = b.push_inst(
            Inst::VecConst {
                imm,
                kind: sk,
                bytes,
            },
            false,
        );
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
        splat_cache: &mut BTreeMap<ValueId, ValueId>,
        const_cache: &mut BTreeMap<(u8, i64), ValueId>,
        dom_scalar_cache: &mut BTreeMap<ValueId, ValueId>,
    ) {
        if u == NO_VALUE || body_op_set.contains(&u) || splat_cache.contains_key(&u) {
            return;
        }
        if !lane.is_float()
            && let Inst::Imm(c) = b.func.insts[u as usize]
        {
            let cv = get_const_vec(b, const_cache, bytes, lane.store_kind(), c);
            splat_cache.insert(u, cv);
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
            splat_cache.insert(u, cv);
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
        splat_cache.insert(u, sv);
    }

    for &(pc, ref vop) in &plan.ops {
        match *vop {
            VecOp::Load { .. } => {}
            VecOp::Forward { src } => prep_invariant(
                &mut b,
                src,
                plan.lane,
                plan.bytes,
                &body_op_set,
                &dom_pre,
                &mut splat_cache,
                &mut const_cache,
                &mut dom_scalar_cache,
            ),
            VecOp::Unary { plan: uplan, src } => {
                prep_invariant(
                    &mut b,
                    src,
                    plan.lane,
                    plan.bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                match uplan {
                    UnaryPlan::SimdRow(_) => {}
                    UnaryPlan::ZeroSub => {
                        get_const_vec(
                            &mut b,
                            &mut const_cache,
                            plan.bytes,
                            plan.lane.store_kind(),
                            0,
                        );
                    }
                    UnaryPlan::SignXor(imm, sk, _) => {
                        get_const_vec(&mut b, &mut const_cache, plan.bytes, sk, imm);
                    }
                }
            }
            VecOp::ConstShift { lhs, .. } => prep_invariant(
                &mut b,
                lhs,
                plan.lane,
                plan.bytes,
                &body_op_set,
                &dom_pre,
                &mut splat_cache,
                &mut const_cache,
                &mut dom_scalar_cache,
            ),
            VecOp::Binary { lhs, rhs, .. } => {
                prep_invariant(
                    &mut b,
                    lhs,
                    plan.lane,
                    plan.bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                if rhs == NO_VALUE {
                    if let Inst::BinopI { rhs_imm, .. } = b.func.insts[pc as usize] {
                        get_const_vec(
                            &mut b,
                            &mut const_cache,
                            plan.bytes,
                            plan.lane.store_kind(),
                            rhs_imm,
                        );
                    }
                } else {
                    prep_invariant(
                        &mut b,
                        rhs,
                        plan.lane,
                        plan.bytes,
                        &body_op_set,
                        &dom_pre,
                        &mut splat_cache,
                        &mut const_cache,
                        &mut dom_scalar_cache,
                    );
                }
            }
            VecOp::Fma { acc, a, b: fb, .. } => {
                for u in [acc, a, fb] {
                    prep_invariant(
                        &mut b,
                        u,
                        plan.lane,
                        plan.bytes,
                        &body_op_set,
                        &dom_pre,
                        &mut splat_cache,
                        &mut const_cache,
                        &mut dom_scalar_cache,
                    );
                }
            }
            VecOp::FmaByElem {
                acc,
                vec_op,
                scalar_op,
                ..
            } => {
                for u in [acc, vec_op] {
                    prep_invariant(
                        &mut b,
                        u,
                        plan.lane,
                        plan.bytes,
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
                vec_op, scalar_op, ..
            } => {
                prep_invariant(
                    &mut b,
                    vec_op,
                    plan.lane,
                    plan.bytes,
                    &body_op_set,
                    &dom_pre,
                    &mut splat_cache,
                    &mut const_cache,
                    &mut dom_scalar_cache,
                );
                ensure_dominating_scalar(&mut b, scalar_op, &dom_pre, &mut dom_scalar_cache);
            }
            VecOp::Store { val, .. } => prep_invariant(
                &mut b,
                val,
                plan.lane,
                plan.bytes,
                &body_op_set,
                &dom_pre,
                &mut splat_cache,
                &mut const_cache,
                &mut dom_scalar_cache,
            ),
        }
    }

    b.seal_block(vec_pre, vec_pre_start, Terminator::Jmp(vec_body));

    // Seal empty trampolines at clean block boundary.
    let tramp_pos = b.func.insts.len() as u32;
    b.seal_block(scalar_pre_tramp, tramp_pos, Terminator::Jmp(plan.header));
    b.seal_block(vec_exit_tramp, tramp_pos, Terminator::Jmp(plan.header));

    // 5. Emit `vec_body` (bottom-tested loop header): `byte_iv` phi + vector ops + `byte_iv + W`.
    let vb_start = b.func.insts.len() as u32;
    let byte_iv_phi = b.push_inst(
        Inst::Phi {
            incoming: vec![(vec_pre, zero_iv)],
            kind: LoadKind::I64,
        },
        false,
    );
    let mut vec_val: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    let mut body_addr_cache: BTreeMap<ValueId, ValueId> = BTreeMap::new();

    let resolve_vec = |u: ValueId,
                       vec_val: &BTreeMap<ValueId, ValueId>,
                       splat_cache: &BTreeMap<ValueId, ValueId>|
     -> ValueId {
        vec_val
            .get(&u)
            .or_else(|| splat_cache.get(&u))
            .copied()
            .expect("vector operand materialized")
    };

    for &(pc, ref vop) in &plan.ops {
        match *vop {
            VecOp::Load { mem_idx } => {
                let sb = acc_start_base[mem_idx];
                let addr = *body_addr_cache.entry(sb).or_insert_with(|| {
                    b.push_inst(
                        Inst::Binop {
                            op: BinOp::Add,
                            lhs: sb,
                            rhs: byte_iv_phi,
                        },
                        false,
                    )
                });
                let lv = b.push_inst(
                    Inst::Load {
                        addr,
                        disp: 0,
                        kind: vec_load_kind(plan.bytes).expect("vec load kind"),
                        volatile: false,
                        align: plan.accesses[mem_idx].align,
                        pc_rel: false,
                    },
                    false,
                );
                vec_val.insert(pc, lv);
            }
            VecOp::Forward { src } => {
                let sv = resolve_vec(src, &vec_val, &splat_cache);
                vec_val.insert(pc, sv);
            }
            VecOp::Unary { plan: uplan, src } => {
                let sv = resolve_vec(src, &vec_val, &splat_cache);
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
                        let zv = const_cache[&(plan.lane.bytes(), 0)];
                        b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::Sub,
                                lane: plan.lane.vec_lane(),
                                bytes: plan.bytes,
                                lhs: zv,
                                rhs: sv,
                            },
                            false,
                        )
                    }
                    UnaryPlan::SignXor(imm, sk, vl) => {
                        let mv = const_cache[&(sk.bytes(), imm)];
                        b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::Xor,
                                lane: vl,
                                bytes: plan.bytes,
                                lhs: sv,
                                rhs: mv,
                            },
                            false,
                        )
                    }
                };
                vec_val.insert(pc, res);
            }
            VecOp::ConstShift { row, imm, lhs } => {
                let lv = resolve_vec(lhs, &vec_val, &splat_cache);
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
                plan: bplan,
                lhs,
                rhs,
            } => {
                let lv = resolve_vec(lhs, &vec_val, &splat_cache);
                let rv = if rhs == NO_VALUE {
                    let Inst::BinopI { rhs_imm, .. } = b.func.insts[pc as usize] else {
                        unreachable!("BinopI expected");
                    };
                    const_cache[&(plan.lane.bytes(), rhs_imm)]
                } else {
                    resolve_vec(rhs, &vec_val, &splat_cache)
                };
                let res = b.push_inst(bplan.emit(plan.lane, plan.bytes, lv, rv), false);
                vec_val.insert(pc, res);
            }
            VecOp::Fma { row, acc, a, b: fb } => {
                let cv = resolve_vec(acc, &vec_val, &splat_cache);
                let av = resolve_vec(a, &vec_val, &splat_cache);
                let bv = resolve_vec(fb, &vec_val, &splat_cache);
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
                row,
                acc,
                vec_op,
                scalar_op,
            } => {
                let cv = resolve_vec(acc, &vec_val, &splat_cache);
                let vv = resolve_vec(vec_op, &vec_val, &splat_cache);
                let sv = dom_scalar_cache
                    .get(&scalar_op)
                    .copied()
                    .unwrap_or(scalar_op);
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
                row,
                vec_op,
                scalar_op,
            } => {
                let vv = resolve_vec(vec_op, &vec_val, &splat_cache);
                let sv = dom_scalar_cache
                    .get(&scalar_op)
                    .copied()
                    .unwrap_or(scalar_op);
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
            VecOp::Store { mem_idx, val } => {
                let sb = acc_start_base[mem_idx];
                let addr = *body_addr_cache.entry(sb).or_insert_with(|| {
                    b.push_inst(
                        Inst::Binop {
                            op: BinOp::Add,
                            lhs: sb,
                            rhs: byte_iv_phi,
                        },
                        false,
                    )
                });
                let vv = resolve_vec(val, &vec_val, &splat_cache);
                b.push_inst(
                    Inst::Store {
                        addr,
                        disp: 0,
                        value: vv,
                        kind: vec_store_kind(plan.bytes).expect("vec store kind"),
                        volatile: false,
                        align: plan.accesses[mem_idx].align,
                        pc_rel: false,
                    },
                    false,
                );
            }
        }
    }

    let byte_iv_next = b.push_inst(
        Inst::BinopI {
            op: BinOp::Add,
            lhs: byte_iv_phi,
            rhs_imm: i64::from(plan.bytes),
        },
        false,
    );
    b.seal_block(vec_body, vb_start, Terminator::Jmp(vec_latch));

    // 6. Emit `vec_latch`: test `byte_iv_next != byte_end` and branch back to `vec_body`.
    let vl_start = b.func.insts.len() as u32;
    let vec_cond = b.push_inst(
        Inst::Binop {
            op: BinOp::Ne,
            lhs: byte_iv_next,
            rhs: byte_end,
        },
        false,
    );
    b.seal_block(
        vec_latch,
        vl_start,
        Terminator::Bnz {
            cond: vec_cond,
            target: vec_body,
            fall_through: vec_exit_tramp,
        },
    );

    // Patch back-edge incoming on `byte_iv_phi` (`split_crit_edges` splits `vec_latch -> vec_body`).
    if let Inst::Phi { incoming, .. } = &mut func.insts[byte_iv_phi as usize] {
        incoming.push((vec_latch, byte_iv_next));
    }

    // Redirect `pre` -> `guard_trip` and update `header`'s `iv_phi` incoming edges:
    // `(pre, init)` becomes `(scalar_pre_tramp, init)` + `(vec_exit_tramp, vec_end)`.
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

    vec_body
}
