//! Full unrolling of constant-trip loops.
//!
//! Runs under `-O` after `ssa_mem2reg` (loop-carried values are header
//! phis by then) and before the inliner, so a helper whose body was a
//! short counted loop becomes a single-block inline candidate and the
//! cloned call sites join the inliner's worklist. Each expansion is
//! constant-folded before the next one is looked for, which collapses
//! the per-copy `Extend(Imm)` / `BinopI` index chains the clones leave
//! behind: what a copy passes at a call site is a literal only once
//! that chain does, and the interprocedural parameter facts are read
//! off the argument's own instruction.
//!
//! The transform treats the loop body as a pseudo-callee spliced once
//! per iteration, reusing the inliner's remap primitives: its
//! "parameters" are the header's phis (`phi_i = Phi{(preheader,
//! init_i), (latch, r_i)}`) and its "returns" are the latch back-edge
//! operands `r_i`. Copy 0 binds each phi to `init_i`; copy k binds it
//! to copy k-1's remapped `r_i`. A final header-only clone binds the
//! phis to the exit-iteration values so every header-defined value
//! visible past the loop resolves.
//! All later block-id references rewrite through
//! `remap_blocks::remap_block_ids`.
//!
//! Eligible loops are the walker's canonical counted shape:
//!
//! * a natural loop whose header conditionally exits (`Bz` / `Bnz`
//!   with one successor in the loop, one out) and whose remaining
//!   blocks form a chain back to the header, each with a single
//!   successor inside the loop;
//! * every header phi merges exactly the preheader and latch values;
//! * no volatile access (C99 6.7.3p6 forbids duplicating the access),
//!   `Mcpy`, atomic, `AllocaInit`, `TailExt`, or intrinsic other than a
//!   square root and the like in the loop; calls are cloned per copy;
//! * the trip count evaluates to a constant `<= MAX_TRIP` by abstract
//!   interpretation of the header condition and latch step over the
//!   shared VM evaluator (`crate::badc_codegen::ir::eval`), starting from constant phi
//!   inits, or is that of an address which the loop steps to an end at a
//!   constant distance;
//! * the expansion is at most `MAX_REGION_INSTS` instructions and
//!   `MAX_REGION_BLOCKS` blocks.
//!
//! A chain block may end in a conditional branch whose other successor
//! leaves the loop -- the shape a `break` (C99 6.8.6.3) compiles to.
//! Each copy then keeps its own branch, so the expansion is a sequence
//! of blocks rather than one: a copy's block ends where a mid-body
//! branch ends it, and with no such branch the whole region collapses
//! to the single block the counted shape produced before. The header's
//! own branch never ends a block: the trip count decided which way it
//! goes in every copy.
//!
//! A body block that branches to two blocks of the loop keeps it rolled.
//! Where such a loop counts to a trip that unrolls and no other loop is
//! left to expand, the comparisons a dominating branch answers are folded
//! once (`simplify_branches::run_implied`) and the loops looked at again:
//! a test of the counter against the bound the header holds it to is
//! such a branch (C17 6.8.5p4).
//!
//! A value the loop defines and a block past it reads has to be
//! rebuilt where the copies rejoin. SSA dominance puts every such read
//! in a block the loop is the only way into, so the rebuild runs over
//! exactly those blocks: each records the exit edges reaching it, takes
//! a phi merging the per-copy clones where more than one does, and
//! forwards the clone where one does. Without a mid-body exit every
//! block sees the same single edge and nothing is rebuilt.
//!
//! A loop holding an address-taken label stays rolled, and so does every
//! loop of a function with a returns-twice call (cloned call sites would
//! multiply the setjmp return points).

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::super::ssa::mem2reg::{self, Preds, SuccGraph};
use super::super::ssa::reg_alloc::produces_fp_result;
use super::super::ssa::tape::Rebuild;
use super::inline::{map_v, remap_inst_operands};
use super::layout::{NaturalLoop, natural_loops};
use crate::badc_codegen::ir::eval;
use crate::badc_codegen::ir::{
    BinOp, Block, BlockId, FunctionSsa, Inst, LoadKind, NO_VALUE, Terminator, ValueId,
};

/// Largest constant trip count that unrolls.
const MAX_TRIP: usize = 16;
/// Iteration bound while counting trips; a condition still true past
/// this is treated as unknown.
const COUNT_CAP: usize = 64;
/// Cap on the expanded region: `(trip + 1) * loop_insts`, an upper
/// bound on what the copies emit. Growth is the only size axis; the
/// rolled body size is not a separate gate, since a large body that
/// iterates a few times expands by almost nothing.
const MAX_REGION_INSTS: usize = 600;
/// Cap on the expansion of a loop whose body branches out of it. Half
/// the budget above, because a copy runs only if no exit before it
/// fired: the growth is paid for whether or not the trip count is
/// reached. Measured over `tests/snapshots`: the full budget lets a
/// trip-12 body of soft-float conversions expand, which quadruples
/// that function's frame.
const MAX_EXIT_REGION_INSTS: usize = MAX_REGION_INSTS / 2;
/// Cap on the blocks the expansion emits, bounding the per-block cost
/// of every pass downstream of it.
const MAX_REGION_BLOCKS: usize = 24;
/// Largest block count a loop may have. A body with mid-body exits
/// needs more than the counted shape's header / body / latch.
const MAX_LOOP_BLOCKS: usize = 6;
/// Per-function bounds: loops expanded, and the instruction count
/// past which no further loop is attempted. An operation on a whole array is a
/// loop, so a function can have many.
const MAX_LOOPS_PER_FUNC: usize = 64;
const MAX_FUNC_INSTS: usize = 4096;

mod exits;
mod nest;

pub(crate) fn run(funcs: &mut [FunctionSsa]) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        run_one(func);
    });
}

/// 4x partial unrolling pass for post-inline / post-IPSCCP counted loops whose
/// constant trip count is an exact multiple of 4 (`trip > MAX_TRIP`).
/// The loops `keep` names for a function are left as they are.
pub(crate) fn run_partial(
    funcs: &mut [FunctionSsa],
    keep: &(dyn Fn(&FunctionSsa) -> BTreeSet<BlockId> + Sync),
) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        if func.has_returns_twice_call
            || func
                .blocks
                .iter()
                .any(|b| matches!(b.terminator, Terminator::AsmGoto { .. }))
        {
            return;
        }
        partial_unroll_loops(func, keep);
    });
}

/// Whether a loop was expanded.
fn run_one(func: &mut FunctionSsa) -> bool {
    expand_loops(func, false)
}

/// [`run`] for one function whose branches the ranges have decided already.
/// Whether a loop was expanded.
pub(crate) fn run_folded(func: &mut FunctionSsa) -> bool {
    expand_loops(func, true)
}

fn expand_loops(func: &mut FunctionSsa, is_folded: bool) -> bool {
    // A returns-twice call site must stay unique per source occurrence
    // (C99 7.13.2.1p3).
    if func.has_returns_twice_call
        // An asm-goto label edge may enter a loop body from outside the
        // loop; expanding iterations would bind it to one copy.
        || func
            .blocks
            .iter()
            .any(|b| matches!(b.terminator, Terminator::AsmGoto { .. }))
    {
        return false;
    }
    let mut implied = is_folded;
    let mut expanded = false;
    if Loops::of(func).is_some_and(|loops| drop_later_ends(func, &loops)) {
        super::simplify_branches::run_in_line(func);
    }
    exits::join_ways_back(func);
    for left in (0..MAX_LOOPS_PER_FUNC).rev() {
        let Some(loops) = Loops::of(func) else {
            return expanded;
        };
        let mut found = find_unrollable(func, &loops);
        if matches!(found, Found::None) || implied && matches!(found, Found::Branching) {
            let nest = nest::find(func, &loops, left.min(nest::MAX_LOOPS));
            found = nest.map_or(Found::None, Found::Nest);
        }
        // The function is walked for its size where there is a loop to expand.
        if matches!(found, Found::None)
            || emitted_insts(func) > MAX_FUNC_INSTS && live_insts(func) > MAX_FUNC_INSTS
        {
            return expanded;
        }
        let plan = match found {
            Found::Loop(plan) => plan,
            // A test the loop's own condition answers is a branch inside
            // the body until the ranges fold it.
            Found::Branching => {
                implied = true;
                super::simplify_branches::run_implied(func);
                continue;
            }
            Found::Nest(nest) => {
                nest::expand(func, nest);
                expanded = true;
                super::constfold::run_one(func);
                continue;
            }
            Found::None => return expanded,
        };
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_LOG_UNROLL").is_ok() {
            eprintln!(
                "[unroll] {n}: header=b{h} chain={c:?} exits={e:?} trip={t} loop_insts={i}",
                n = func.name,
                h = plan.shape.header,
                c = plan.shape.chain,
                e = plan.shape.chain_exits,
                t = plan.shape.trip,
                i = shape_inst_count(func, &plan.shape, plan.only.as_ref())
            );
        }
        expand(func, &plan);
        expanded = true;
        fold_chained_adds(func);
        // Fold the copies' index chains before the next round reads a
        // loop bound and before the passes between here and the
        // inliner read a call site's arguments.
        super::constfold::run_one(func);
    }
    expanded
}

/// 4x partial unrolling of small single-block counted loops whose constant
/// trip count is an exact multiple of 4 (`trip > MAX_TRIP`, `trip % 4 == 0`).
/// Duplicates the latch body 4 times inside the loop with no remainder loop
/// and preserves exact evaluation order.
fn partial_unroll_loops(func: &mut FunctionSsa, keep: &dyn Fn(&FunctionSsa) -> BTreeSet<BlockId>) {
    const FACTOR: usize = 4;
    const MAX_LATCH_INSTS: usize = 32;
    const MAX_PARTIAL: usize = 8;

    let mut done_headers = None;
    for _ in 0..MAX_PARTIAL {
        if emitted_insts(func) > MAX_FUNC_INSTS {
            return;
        }
        let done_headers = done_headers.get_or_insert_with(|| keep(func));
        let Some((h, chain, phis)) =
            find_partial_unrollable(func, done_headers, FACTOR, MAX_LATCH_INSTS)
        else {
            return;
        };
        done_headers.insert(h);
        partial_unroll_chain(func, h, &chain, &phis, FACTOR);
        super::constfold::run_one(func);
        fold_chained_adds(func);
    }
}

/// Read `(x + a) + b` as `x + (a + b)`, so that what each copy adds to a
/// counter or an address is one constant away from where the loop started.
fn fold_chained_adds(func: &mut FunctionSsa) {
    let sum = |func: &FunctionSsa, v: ValueId| match func.insts[v as usize] {
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } => Some((lhs, rhs_imm)),
        Inst::BinopI {
            op: BinOp::Sub,
            lhs,
            rhs_imm,
        } => Some((lhs, rhs_imm.checked_neg()?)),
        _ => None,
    };
    for v in 0..func.insts.len() as ValueId {
        let Some((lhs, c2)) = sum(func, v) else {
            continue;
        };
        let inner = match func.insts[lhs as usize] {
            Inst::Copy { value, .. }
            | Inst::Extend {
                value,
                kind: LoadKind::I32,
                nsw: true,
            } => value,
            _ => lhs,
        };
        if let Some((base, c1)) = sum(func, inner)
            && let Some(rhs_imm) = c1.checked_add(c2)
        {
            func.insts[v as usize] = Inst::BinopI {
                op: BinOp::Add,
                lhs: base,
                rhs_imm,
            };
        }
    }
}

fn exact_affine_trip(func: &FunctionSsa, c: &Counter) -> Option<usize> {
    if !(c.is_bz && c.target == c.exit) {
        return None;
    }
    let strip_ext = |v: ValueId| match func.insts[v as usize] {
        Inst::Copy { value, .. }
        | Inst::Extend {
            value,
            kind: LoadKind::I32 | LoadKind::U32,
            ..
        } => value,
        _ => v,
    };
    let binop_imm = |v: ValueId| -> Option<(BinOp, ValueId, i64)> {
        match func.insts[v as usize] {
            Inst::BinopI { op, lhs, rhs_imm } => Some((op, lhs, rhs_imm)),
            Inst::Binop { op, lhs, rhs } => {
                if let Inst::Imm(k) = func.insts[strip_ext(rhs) as usize] {
                    Some((op, lhs, k))
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    let (cond_op, cond_lhs, bound) = binop_imm(c.cond)?;
    if !matches!(cond_op, BinOp::Lt | BinOp::Ult | BinOp::Ne) {
        return None;
    }
    let iv_phi = strip_ext(cond_lhs);
    let &(_, init, back) = c.phis.iter().find(|&&(p, _, _)| p == iv_phi)?;
    let Inst::Imm(i0) = func.insts[strip_ext(init) as usize] else {
        return None;
    };
    let (step_op, step_lhs, step) = binop_imm(strip_ext(back))?;
    if step_op != BinOp::Add || strip_ext(step_lhs) != iv_phi || step <= 0 || bound <= i0 {
        return None;
    }
    if i0 < 0 || bound > i32::MAX as i64 {
        return None;
    }
    let span = bound.checked_sub(i0)?;
    if span % step != 0 {
        return None;
    }
    usize::try_from(span / step).ok()
}

/// A header phi: its id, its preheader init operand and its latch
/// back-edge operand.
type HeaderPhi = (ValueId, ValueId, ValueId);

fn find_partial_unrollable(
    func: &FunctionSsa,
    done_headers: &BTreeSet<BlockId>,
    factor: usize,
    max_body_insts: usize,
) -> Option<(BlockId, Vec<BlockId>, Vec<HeaderPhi>)> {
    let Loops { preds, all: loops } = Loops::of(func)?;
    for l in loops.iter() {
        if done_headers.contains(&l.header) || l.body.len() < 2 || l.body.len() > MAX_LOOP_BLOCKS {
            continue;
        }
        let Some(c) = Counter::of(func, l.header, &l.body, &preds) else {
            continue;
        };
        // Walk the straight-line unconditional-jump chain from `c.enter` to `c.latch`.
        let mut chain = Vec::new();
        let mut cur = c.enter;
        let mut ok_chain = true;
        loop {
            if chain.len() >= MAX_LOOP_BLOCKS || chain.contains(&cur) || cur == l.header {
                ok_chain = false;
                break;
            }
            chain.push(cur);
            match func.blocks[cur as usize].terminator {
                Terminator::Jmp(next) if cur == c.latch => {
                    if next != l.header {
                        ok_chain = false;
                    }
                    break;
                }
                Terminator::Jmp(next) => cur = next,
                _ => {
                    ok_chain = false;
                    break;
                }
            }
        }
        if !ok_chain || chain.len() + 1 != l.body.len() {
            continue;
        }
        let total_insts: usize = chain
            .iter()
            .map(|&b| func.blocks[b as usize].inst_range.len())
            .sum();
        if total_insts == 0 || total_insts > max_body_insts {
            continue;
        }
        let ok_insts = chain.iter().all(|&b| {
            func.blocks[b as usize].inst_range.clone().all(|v| {
                !matches!(
                    func.insts[v as usize],
                    Inst::Call { .. }
                        | Inst::CallExt { .. }
                        | Inst::CallIndirect { .. }
                        | Inst::InlineAsm { .. }
                        | Inst::AllocaInit(_)
                        | Inst::Mcpy { .. }
                        | Inst::AtomicRmw { .. }
                        | Inst::AtomicCas { .. }
                        | Inst::AtomicCas16 { .. }
                        | Inst::AtomicLoad { .. }
                        | Inst::AtomicStore { .. }
                        | Inst::MaskedStore { .. }
                        | Inst::Intrinsic { .. }
                        | Inst::Load { volatile: true, .. }
                        | Inst::Store { volatile: true, .. }
                        | Inst::LoadLocal { volatile: true, .. }
                        | Inst::StoreLocal { volatile: true, .. }
                        | Inst::SegLoad { volatile: true, .. }
                        | Inst::SegStore { volatile: true, .. }
                        | Inst::Phi { .. }
                )
            })
        });
        if !ok_insts {
            continue;
        }
        // Ensure no value defined in `chain` is used outside the loop.
        let in_chain = |v: ValueId| {
            chain
                .iter()
                .any(|&b| func.blocks[b as usize].inst_range.contains(&v))
        };
        let mut escapes = false;
        for (bi, blk) in func.blocks.iter().enumerate() {
            let b = bi as BlockId;
            if b == l.header || chain.contains(&b) {
                continue;
            }
            for pc in blk.inst_range.clone() {
                func.insts[pc as usize].for_each_operand(|o| {
                    if in_chain(o) {
                        escapes = true;
                    }
                });
            }
            blk.terminator.for_each_operand(|o| {
                if in_chain(o) {
                    escapes = true;
                }
            });
            if escapes {
                break;
            }
        }
        if escapes {
            continue;
        }
        let Some(trip) = exact_affine_trip(func, &c) else {
            continue;
        };
        if trip <= MAX_TRIP || trip % factor != 0 {
            continue;
        }
        return Some((l.header, chain, c.phis));
    }
    None
}

fn partial_unroll_chain(
    func: &mut FunctionSsa,
    header: BlockId,
    chain: &[BlockId],
    phis: &[HeaderPhi],
    factor: usize,
) {
    let latch = *chain.last().unwrap();
    let enter = chain[0];
    let n_old = func.insts.len();
    let n_blocks = func.blocks.len();
    let body_insts: usize = chain
        .iter()
        .map(|&b| func.blocks[b as usize].inst_range.len())
        .sum();
    let mut cur: Vec<ValueId> = vec![NO_VALUE; n_old];
    let mut final_back: Vec<ValueId> = vec![NO_VALUE; phis.len()];
    let mut tape;
    let mut new_blocks: Vec<Block> = Vec::with_capacity(n_blocks);
    let mut guard = n_old + 4;

    loop {
        tape = Rebuild::with_capacity(n_old + body_insts * factor);
        new_blocks.clear();
        let (was_cur, was_back) = (cur.clone(), final_back.clone());

        for ob in 0..n_blocks as BlockId {
            let blk = &func.blocks[ob as usize];
            let start = tape.next();
            if ob == latch {
                let mut copy_map = cur.clone();
                let mut prev_back = vec![NO_VALUE; phis.len()];
                for k in 0..factor {
                    if k > 0 {
                        for (pi, &(phi_id, _, _)) in phis.iter().enumerate() {
                            copy_map[phi_id as usize] = prev_back[pi];
                        }
                    }
                    for &cb in chain {
                        for v in func.blocks[cb as usize].inst_range.clone() {
                            let mut inst = func.insts[v as usize].clone();
                            remap_inst_operands(&mut inst, &copy_map);
                            let new_id = tape.keep(func, v, inst);
                            copy_map[v as usize] = new_id;
                        }
                    }
                    for (pi, &(_, _, back_id)) in phis.iter().enumerate() {
                        prev_back[pi] = copy_map[back_id as usize];
                    }
                }
                final_back = prev_back;
                for &cb in chain {
                    for v in func.blocks[cb as usize].inst_range.clone() {
                        cur[v as usize] = copy_map[v as usize];
                    }
                }
            } else if chain.contains(&ob) {
                // Intermediate chain blocks are merged into `latch` and become unreachable.
            } else {
                for v in blk.inst_range.clone() {
                    let mut inst = func.insts[v as usize].clone();
                    if ob == header
                        && let Some(pi) = phis.iter().position(|&(p, _, _)| p == v)
                        && let Inst::Phi { incoming, .. } = &mut inst
                    {
                        for (pb, val) in incoming.iter_mut() {
                            if *pb == latch {
                                *val = final_back[pi];
                            } else {
                                *val = map_v(*val, &cur);
                            }
                        }
                    } else {
                        remap_inst_operands(&mut inst, &cur);
                    }
                    let new_id = tape.keep(func, v, inst);
                    cur[v as usize] = new_id;
                }
            }
            let end = tape.next();
            let mut term = if ob != latch && chain.contains(&ob) {
                Terminator::Jmp(latch)
            } else {
                blk.terminator
            };
            if ob == header && enter != latch {
                match &mut term {
                    Terminator::Bz {
                        target,
                        fall_through,
                        ..
                    }
                    | Terminator::Bnz {
                        target,
                        fall_through,
                        ..
                    } => {
                        if *target == enter {
                            *target = latch;
                        }
                        if *fall_through == enter {
                            *fall_through = latch;
                        }
                    }
                    _ => {}
                }
            }
            term.for_each_operand_mut(|v| *v = map_v(*v, &cur));
            new_blocks.push(Block {
                start_pc: blk.start_pc,
                term_src: blk.term_src,
                inst_range: start..end,
                terminator: term,
            });
        }

        if cur == was_cur && final_back == was_back {
            break;
        }
        guard -= 1;
        if guard == 0 {
            break;
        }
    }

    tape.install(func);
    func.blocks = new_blocks.into();
}

/// A loop that passed every gate. `chain` is the loop's non-header
/// blocks in execution order; the last entry is the latch.
struct LoopShape {
    header: BlockId,
    chain: Vec<BlockId>,
    /// Target of the header's own exit edge.
    exit: BlockId,
    /// Per chain block, the block its branch leaves the loop for;
    /// `None` when it ends in an unconditional edge.
    chain_exits: Vec<Option<BlockId>>,
    /// One entry per header phi.
    phis: Vec<HeaderPhi>,
    trip: usize,
}

impl LoopShape {
    fn blocks(&self) -> impl Iterator<Item = BlockId> + '_ {
        core::iter::once(self.header).chain(self.chain.iter().copied())
    }

    /// The block `b`'s terminator leaves the loop for, if any. The
    /// header's exit edge is not one of these: the trip count decides
    /// it, so no copy branches on it.
    fn branch_out(&self, b: BlockId) -> Option<BlockId> {
        self.chain
            .iter()
            .position(|&c| c == b)
            .and_then(|j| self.chain_exits[j])
    }

    /// Blocks the expansion emits: one per copy, plus one more after
    /// every mid-body branch.
    fn region_blocks(&self) -> usize {
        self.trip * self.chain_exits.iter().filter(|e| e.is_some()).count() + 1
    }
}

/// What [`find_unrollable`] or [`nest::find`] found.
enum Found {
    Loop(Box<Expansion>),
    Nest(nest::Nest),
    /// No loop to expand, and one that counts to a trip that unrolls while
    /// a block of its body branches to two blocks of it.
    Branching,
    None,
}

/// The loops of a function that has some.
struct Loops {
    preds: Preds,
    all: alloc::sync::Arc<Vec<NaturalLoop>>,
}

impl Loops {
    fn of(func: &FunctionSsa) -> Option<Loops> {
        let all = natural_loops(func);
        let preds = || SuccGraph::current(func).preds();
        (!all.is_empty()).then(|| Loops {
            preds: preds(),
            all,
        })
    }
}

fn find_unrollable(func: &FunctionSsa, Loops { preds, all: loops }: &Loops) -> Found {
    let mut live: Option<Vec<bool>> = None;
    let plan = loops.iter().find_map(|l| {
        let shape = try_shape(func, l.header, &l.body, preds, |c| c.trips(func))
            .filter(|s| s.trip <= MAX_TRIP && s.region_blocks() <= MAX_REGION_BLOCKS)?;
        let cap = if shape.chain_exits.iter().any(Option::is_some) {
            MAX_EXIT_REGION_INSTS
        } else {
            MAX_REGION_INSTS
        };
        // Inlining leaves many dead values. A loop that is too large with
        // them is measured, and copied, without.
        let fits = |n: usize| (shape.trip + 1) * n <= cap;
        let only = if fits(shape_inst_count(func, &shape, None)) {
            None
        } else {
            let live = live.get_or_insert_with(|| super::inline::live_inst_mask(func));
            if !fits(shape_inst_count(func, &shape, Some(live))) {
                return None;
            }
            Some(taken(func, &l.body, live.clone()))
        };
        Expansion::build(func, shape, preds, only)
    });
    if let Some(plan) = plan {
        return Found::Loop(Box::new(plan));
    }
    let branching = loops.iter().any(|l| {
        nest::is_forked(func, l)
            && Counter::of(func, l.header, &l.body, preds)
                .and_then(|c| c.trips(func))
                .is_some_and(|trip| trip <= MAX_TRIP)
    });
    if branching {
        Found::Branching
    } else {
        Found::None
    }
}

/// The `live` values, and the ones of the loop `body` that an instruction
/// outside of it names: a dead one has operands, too.
fn taken(func: &FunctionSsa, body: &[BlockId], mut live: Vec<bool>) -> Vec<bool> {
    let mut work: Vec<ValueId> = Vec::new();
    for (b, block) in func.blocks.iter().enumerate() {
        if body.binary_search(&(b as BlockId)).is_err() {
            for v in block.inst_range.clone() {
                func.insts[v as usize].for_each_operand(|v| work.push(v));
            }
            block.terminator.for_each_operand(|v| work.push(v));
        }
    }
    let is_inside = |v: ValueId| {
        let holds = |&b: &BlockId| func.blocks[b as usize].inst_range.contains(&v);
        body.iter().any(holds)
    };
    while let Some(v) = work.pop() {
        if live.get(v as usize) == Some(&false) && is_inside(v) {
            live[v as usize] = true;
            func.insts[v as usize].for_each_operand(|v| work.push(v));
        }
    }
    live
}

fn shape_inst_count(func: &FunctionSsa, s: &LoopShape, live: Option<&Vec<bool>>) -> usize {
    s.blocks()
        .flat_map(|b| func.blocks[b as usize].inst_range.clone())
        .filter(|&v| !func.insts[v as usize].is_lifetime_marker())
        .filter(|&v| live.is_none_or(|live| live[v as usize]))
        .count()
}

/// [`emitted_insts`] less the dead values.
fn live_insts(func: &FunctionSsa) -> usize {
    let live = super::inline::live_inst_mask(func);
    (func.insts.iter().zip(live))
        .filter(|(inst, live)| *live && !inst.is_lifetime_marker())
        .count()
}

/// Instructions the emit issues for `func`. The budgets above are in
/// those, so the lifetime markers -- which issue none -- are left out.
fn emitted_insts(func: &FunctionSsa) -> usize {
    func.insts
        .iter()
        .filter(|i| !i.is_lifetime_marker())
        .count()
}

/// A loop's exit test and the values its header steps, read off the header
/// and its two predecessors.
#[derive(Clone)]
struct Counter {
    cond: ValueId,
    /// The successor the header's branch names as its target.
    target: BlockId,
    is_bz: bool,
    enter: BlockId,
    exit: BlockId,
    latch: BlockId,
    /// One entry per header phi.
    phis: Vec<HeaderPhi>,
    /// The phis of the preheader that the loop starts with.
    merges: Vec<Merge>,
}

/// A phi whose input one branch decides, on `cond`.
#[derive(Clone)]
struct Merge {
    phi: ValueId,
    cond: ValueId,
    nonzero: ValueId,
    zero: ValueId,
}

impl Merge {
    /// The value `phi`, if it is a phi of block `b`, and a branch leads to `b`
    /// both ways, each directly or through a block of its own.
    fn of(func: &FunctionSsa, phi: ValueId, b: BlockId, preds: &Preds) -> Option<Merge> {
        if !func.blocks[b as usize].inst_range.contains(&phi) {
            return None;
        }
        let Inst::Phi { incoming, .. } = &func.insts[phi as usize] else {
            return None;
        };
        let [(p, at_p), (q, at_q)] = incoming[..] else {
            return None;
        };
        // The branch, and the successor that it takes to come by `from`.
        let way = |from: BlockId| match func.blocks[from as usize].terminator {
            Terminator::Jmp(_) => match preds[from as usize][..] {
                [fork] if from != 0 => Some((fork, from)),
                _ => None,
            },
            _ => Some((from, b)),
        };
        let ((fork, by_p), (other, by_q)) = (way(p)?, way(q)?);
        let (cond, if_nonzero, if_zero) = match func.blocks[fork as usize].terminator {
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => (cond, target, fall_through),
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => (cond, fall_through, target),
            _ => return None,
        };
        let (nonzero, zero) = match (if_nonzero, if_zero) {
            _ if fork != other || by_p == by_q => return None,
            to if to == (by_p, by_q) => (at_p, at_q),
            to if to == (by_q, by_p) => (at_q, at_p),
            _ => return None,
        };
        Some(Merge {
            phi,
            cond,
            nonzero,
            zero,
        })
    }
}

impl Counter {
    fn of(func: &FunctionSsa, h: BlockId, body: &[BlockId], preds: &Preds) -> Option<Counter> {
        // More than two predecessors mean a side entry, or a way back that the
        // phi rewrite cannot express.
        if preds[h as usize].len() != 2 {
            return None;
        }
        Counter::of_ways(func, h, body, preds)
    }

    /// The counter of a loop that several ways may lead back in, with the header's phis
    /// to which all of them bring one value. `latch` is one of the ways.
    fn of_ways(func: &FunctionSsa, h: BlockId, body: &[BlockId], preds: &Preds) -> Option<Counter> {
        // Entry block 0 has the function's implicit entry edge; a loop
        // block there has an extra predecessor the phi gate cannot see.
        // A label's address names one block; the expansion replaces it.
        if h == 0 || body.iter().any(|b| func.computed_goto_targets.contains(b)) {
            return None;
        }
        // The header conditionally exits: one successor in the loop, one out.
        let (cond, target, fall, is_bz) = match func.blocks[h as usize].terminator {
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
        let in_body = |b: BlockId| body.binary_search(&b).is_ok();
        let (enter, exit) = match (in_body(target), in_body(fall)) {
            (true, false) => (target, fall),
            (false, true) => (fall, target),
            _ => return None,
        };
        let (back, before): (Vec<BlockId>, Vec<BlockId>) =
            preds[h as usize].iter().partition(|&&b| in_body(b));
        let (&[latch, ..], &[pre]) = (&back[..], &before[..]) else {
            return None;
        };
        let mut phis: Vec<HeaderPhi> = Vec::new();
        for pc in func.blocks[h as usize].inst_range.clone() {
            let Inst::Phi { incoming, .. } = &func.insts[pc as usize] else {
                continue;
            };
            let brought = |b: BlockId| Some(incoming.iter().find(|(from, _)| *from == b)?.1);
            let (init, step) = (brought(pre)?, brought(latch)?);
            if back.iter().any(|&b| brought(b) != Some(step)) {
                continue;
            }
            let back = step;
            if init == NO_VALUE || back == NO_VALUE {
                return None;
            }
            phis.push((pc, init, back));
        }
        if phis.is_empty() {
            return None;
        }
        let starts = phis.iter().map(|&(_, init, _)| init);
        let merges = starts.filter_map(|v| Merge::of(func, v, pre, preds));
        Some(Counter {
            cond,
            target,
            is_bz,
            enter,
            exit,
            latch,
            merges: merges.collect(),
            phis,
        })
    }

    fn trips(&self, func: &FunctionSsa) -> Option<usize> {
        Steps::start(func, self, &BTreeMap::new())
            .count()
            .or_else(|| way(func, self)?.trips(|_| None))
    }
}

/// The place that an address is a constant distance from. Two values of the
/// same origin are as far apart as their distances from it, wherever it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Value(ValueId),
    Slot(i64),
    Data(i64),
}

fn origin(func: &FunctionSsa, mut v: ValueId) -> (Origin, i64) {
    let mut distance = 0i64;
    for _ in 0..16 {
        match func.insts[v as usize] {
            Inst::Copy {
                value,
                is_fp: false,
            } => v = value,
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } => (v, distance) = (lhs, distance.wrapping_add(rhs_imm)),
            Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            } => (v, distance) = (lhs, distance.wrapping_sub(rhs_imm)),
            _ => break,
        }
    }
    let is_foreign = || func.extern_imm_data_refs.iter().any(|&(at, _)| at == v);
    let origin = match func.insts[v as usize] {
        Inst::LocalAddr(slot) => Origin::Slot(slot),
        Inst::ImmData(at) if !is_foreign() => Origin::Data(at),
        _ => Origin::Value(v),
    };
    (origin, distance)
}

/// How far a loop steps a value until it is equal to an end: a value of the
/// function, if any, and a number, modulo 2^64.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Way {
    length: (Option<ValueId>, i64),
    step: i64,
}

impl Way {
    /// From `start` to `end`.
    fn length(func: &FunctionSsa, start: ValueId, end: ValueId) -> Option<(Option<ValueId>, i64)> {
        let ((from, a), (to, b)) = (origin(func, start), origin(func, end));
        if from == to {
            return Some((None, b.wrapping_sub(a)));
        }
        let Origin::Value(sum) = to else {
            return None;
        };
        let Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } = func.insts[sum as usize]
        else {
            return None;
        };
        [(lhs, rhs), (rhs, lhs)].into_iter().find_map(|(at, by)| {
            let (of, ahead) = origin(func, at);
            (of == from).then(|| (Some(by), b.wrapping_add(ahead).wrapping_sub(a)))
        })
    }

    /// The trips, if the length is a whole number of steps, where `value` has
    /// the number of the function's value.
    fn trips(&self, value: impl FnOnce(ValueId) -> Option<i64>) -> Option<usize> {
        let (by, distance) = self.length;
        let distance = by.map_or(Some(0), value)?.wrapping_add(distance);
        // The lowest distance by -1 has no result.
        let is_whole = distance.checked_rem(self.step) == Some(0);
        let trips = is_whole.then(|| distance / self.step)?;
        usize::try_from(trips).ok().filter(|&n| n <= COUNT_CAP)
    }
}

/// The way of a loop that adds a constant to a value until it is equal to an
/// end. All of it is modulo 2^64, as the addition is.
fn way(func: &FunctionSsa, c: &Counter) -> Option<Way> {
    let (mut test, mut exits_on_zero) = (c.cond, c.is_bz == (c.target == c.exit));
    while let Inst::BinopI {
        op: op @ (BinOp::Eq | BinOp::Ne),
        lhs,
        rhs_imm: 0,
    } = func.insts[test as usize]
    {
        exits_on_zero ^= op == BinOp::Eq;
        test = lhs;
    }
    let Inst::Binop { op, lhs, rhs } = func.insts[test as usize] else {
        return None;
    };
    let exits_when_equal = match op {
        BinOp::Eq => !exits_on_zero,
        BinOp::Ne => exits_on_zero,
        _ => return None,
    };
    if !exits_when_equal || super::narrow::is_cmp32(&func.cmp32, test) {
        return None;
    }
    [(lhs, rhs), (rhs, lhs)]
        .into_iter()
        .find_map(|(stepped, end)| {
            let (Origin::Value(phi), lead) = origin(func, stepped) else {
                return None;
            };
            let &(_, init, back) = c.phis.iter().find(|&&(p, _, _)| p == phi)?;
            let (Origin::Value(from), step) = origin(func, back) else {
                return None;
            };
            if from != phi || step == 0 {
                return None;
            }
            let (by, distance) = Way::length(func, init, end)?;
            let length = (by, distance.wrapping_sub(lead));
            Some(Way { length, step })
        })
}

/// Makes each branch out of a loop stay in it that never leaves, as the header
/// leaves in an earlier iteration or in the same one: two slices of one length
/// that are read together have two such ends. Whether there is one.
fn drop_later_ends(func: &mut FunctionSsa, Loops { preds, all }: &Loops) -> bool {
    let mut stay: Vec<(ValueId, i64)> = Vec::new();
    for l in all.iter() {
        let mut first = None;
        for &b in l.body.iter().filter(|&&b| b != l.header) {
            let (cond, target, fall_through, is_bz) = match func.blocks[b as usize].terminator {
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
                _ => continue,
            };
            let (enter, exit) = match (l.contains(target), l.contains(fall_through)) {
                (true, false) => (target, fall_through),
                (false, true) => (fall_through, target),
                _ => continue,
            };
            let header = || Counter::of(func, l.header, &l.body, preds);
            let Some(counter) = first.get_or_insert_with(header) else {
                break;
            };
            let end = Counter {
                cond,
                target,
                is_bz,
                enter,
                exit,
                ..counter.clone()
            };
            let is_within = |trips: usize| counter.trips(func).is_some_and(|n| n <= trips);
            let is_later = match way(func, &end) {
                Some(b) if way(func, counter) == Some(b) => true,
                _ => end.trips(func).is_some_and(is_within),
            };
            if is_later {
                stay.push((cond, i64::from(is_bz != (enter == target))));
            }
        }
    }
    if stay.is_empty() {
        return false;
    }
    let uses = crate::badc_codegen::ssa::operands::compute_use_counts(func);
    stay.retain(|&(cond, _)| uses[cond as usize] == 1);
    for &(cond, holds) in &stay {
        func.insts[cond as usize] = Inst::Imm(holds);
    }
    !stay.is_empty()
}

/// Whether a copy of a loop may hold another copy of `inst`. A volatile
/// access is performed strictly per the abstract machine (C99 5.1.2.3p2 /
/// 6.7.3p6).
fn is_cloneable(inst: &Inst) -> bool {
    let is_kept_single = matches!(
        inst,
        Inst::Load { volatile: true, .. }
            | Inst::Store { volatile: true, .. }
            | Inst::LoadLocal { volatile: true, .. }
            | Inst::StoreLocal { volatile: true, .. }
            | Inst::Mcpy { .. }
            | Inst::AtomicRmw { .. }
            | Inst::AtomicCas { .. }
            | Inst::AtomicCas16 { .. }
            | Inst::AtomicLoad { .. }
            | Inst::AtomicStore { .. }
            | Inst::MaskedStore { .. }
            | Inst::Intrinsic { .. }
            | Inst::AllocaInit(_)
            | Inst::BlockAddr(_)
    );
    !is_kept_single || inst.is_fp_unary()
}

/// The shape of a loop that counts, with the trip count that `trips` gives.
fn try_shape(
    func: &FunctionSsa,
    header: BlockId,
    body: &[BlockId],
    preds: &Preds,
    trips: impl FnOnce(&Counter) -> Option<usize>,
) -> Option<LoopShape> {
    let h = header;
    if body.len() < 2 || body.len() > MAX_LOOP_BLOCKS {
        return None;
    }
    let counter = Counter::of(func, h, body, preds)?;
    let (enter, exit) = (counter.enter, counter.exit);
    let in_body = |b: BlockId| body.binary_search(&b).is_ok();
    // The non-header blocks form a chain back to the header, each with
    // exactly one successor inside the loop; a second in-loop successor
    // is a multi-block body and stays rolled.
    let mut chain: Vec<BlockId> = Vec::new();
    let mut chain_exits: Vec<Option<BlockId>> = Vec::new();
    let mut cur = enter;
    while cur != h {
        if cur == 0 || chain.contains(&cur) || chain.len() >= body.len() {
            return None;
        }
        chain.push(cur);
        let (next, out) = match func.blocks[cur as usize].terminator {
            Terminator::Jmp(t) => (t, None),
            Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            } => match (in_body(target), in_body(fall_through)) {
                (true, false) => (target, Some(fall_through)),
                (false, true) => (fall_through, Some(target)),
                _ => return None,
            },
            _ => return None,
        };
        // The entry block's implicit entry edge is in no predecessor
        // list, so the rebuild cannot see what reaches it.
        if out == Some(0) {
            return None;
        }
        chain_exits.push(out);
        cur = next;
    }
    if chain.len() + 1 != body.len() || chain.iter().any(|b| !in_body(*b)) {
        return None;
    }
    if chain.last() != Some(&counter.latch) {
        return None;
    }
    for b in core::iter::once(h).chain(chain.iter().copied()) {
        for pc in func.blocks[b as usize].inst_range.clone() {
            let inst = &func.insts[pc as usize];
            if !is_cloneable(inst) || b != h && matches!(inst, Inst::Phi { .. }) {
                return None;
            }
        }
    }
    // Each init must be defined outside the loop so copy 0 can
    // reference it directly.
    let in_loop = |v: ValueId| {
        core::iter::once(h)
            .chain(chain.iter().copied())
            .any(|b| func.blocks[b as usize].inst_range.contains(&v))
    };
    if counter.phis.iter().any(|&(_, init, _)| in_loop(init)) {
        return None;
    }
    let trip = trips(&counter)?;
    Some(LoopShape {
        header: h,
        chain,
        exit,
        chain_exits,
        phis: counter.phis,
        trip,
    })
}

/// Constant evaluation of `v` under phi bindings `state`, over the
/// shared VM operator semantics. Values outside the binding set that
/// are not constant-computable (loads, calls, phis of values that are not
/// all the same constant, address immediates, f32 patterns) are unknown. A
/// comparison `cmp32` marks reads the low words of its operands, as the
/// emit issues it.
pub(crate) fn eval_value(
    func: &FunctionSsa,
    v: ValueId,
    state: &BTreeMap<ValueId, Option<i64>>,
    cache: &mut BTreeMap<ValueId, Option<i64>>,
    depth: usize,
    cmp32: &[bool],
) -> Option<i64> {
    if v == NO_VALUE || depth > 64 {
        return None;
    }
    if let Some(&s) = state.get(&v) {
        return s;
    }
    if let Some(&c) = cache.get(&v) {
        return c;
    }
    if func.is_f32(v) {
        return None;
    }
    let narrow = super::narrow::is_cmp32(cmp32, v);
    let r = match func.insts.get(v as usize)? {
        Inst::Imm(k) => Some(*k),
        Inst::Extend { value, kind, .. } => {
            eval_value(func, *value, state, cache, depth + 1, cmp32)
                .map(|x| eval::eval_extend(x, *kind))
        }
        Inst::BinopI { op, lhs, rhs_imm } => eval_value(func, *lhs, state, cache, depth + 1, cmp32)
            .and_then(|l| super::narrow::fold_at_width(*op, l, *rhs_imm, narrow)),
        Inst::Binop { op, lhs, rhs } => eval_value(func, *lhs, state, cache, depth + 1, cmp32)
            .zip(eval_value(func, *rhs, state, cache, depth + 1, cmp32))
            .and_then(|(l, r)| super::narrow::fold_at_width(*op, l, r, narrow)),
        Inst::ShiftOp {
            op,
            lhs,
            rhs,
            shift,
            amount,
        } => eval_value(func, *lhs, state, cache, depth + 1, cmp32)
            .zip(eval_value(func, *rhs, state, cache, depth + 1, cmp32))
            .and_then(|(l, r)| {
                let shifted = super::narrow::fold_at_width(*shift, r, i64::from(*amount), false)?;
                super::narrow::fold_at_width(*op, l, shifted, false)
            }),
        Inst::BitField {
            value,
            lsb,
            width,
            signed,
        } => eval_value(func, *value, state, cache, depth + 1, cmp32)
            .map(|x| crate::badc_codegen::ir::eval_bit_field(x, *lsb, *width, *signed)),
        Inst::Phi { .. } => super::constfold::imm_through_phis(&func.insts, &func.f32_values, v),
        _ => None,
    };
    cache.insert(v, r);
    r
}

/// Bind the integer phis of `b`, at once, to the `Imm` or earlier-bound phi
/// `pred` feeds each; any other input leaves a phi unknown.
pub(crate) fn bind_phis(
    func: &FunctionSsa,
    pred: BlockId,
    b: BlockId,
    state: &mut BTreeMap<ValueId, Option<i64>>,
) {
    bind_phis_of(
        func,
        pred,
        func.blocks[b as usize].inst_range.clone(),
        state,
    );
}

/// [`bind_phis`] over a block's leading values `values`.
pub(crate) fn bind_phis_of(
    func: &FunctionSsa,
    pred: BlockId,
    values: impl Iterator<Item = ValueId>,
    state: &mut BTreeMap<ValueId, Option<i64>>,
) {
    let mut bound: Vec<(ValueId, Option<i64>)> = Vec::new();
    for v in values {
        let Inst::Phi { incoming, kind } = &func.insts[v as usize] else {
            break;
        };
        let fp = matches!(
            kind,
            LoadKind::F32
                | LoadKind::F64
                | LoadKind::F80
                | LoadKind::F128
                | LoadKind::V128
                | LoadKind::V256
                | LoadKind::V512
        );
        let input = incoming.iter().find(|(from, _)| *from == pred).map(|i| i.1);
        let value = input.filter(|_| !fp).and_then(|src| {
            let f32 = func.is_f32(src);
            match func.insts[src as usize] {
                Inst::Imm(k) if !f32 => Some(k),
                Inst::Phi { .. } => state.get(&src).copied().flatten(),
                _ => None,
            }
        });
        bound.push((v, value));
    }
    state.extend(bound);
}

/// The iterations of a loop by abstract interpretation: each header phi is
/// bound to its constant init and stepped through its latch operand. A phi
/// whose value stops being constant carries `None` and poisons only what reads
/// it.
struct Steps<'a> {
    func: &'a FunctionSsa,
    counter: &'a Counter,
    state: BTreeMap<ValueId, Option<i64>>,
    cache: BTreeMap<ValueId, Option<i64>>,
}

impl<'a> Steps<'a> {
    /// The first iteration, where `outside` has the values of the phis of
    /// loops around this one.
    fn start(
        func: &'a FunctionSsa,
        counter: &'a Counter,
        outside: &BTreeMap<ValueId, Option<i64>>,
    ) -> Self {
        let mut cache = BTreeMap::new();
        let mut value = |v| eval_value(func, v, outside, &mut cache, 0, &func.cmp32);
        let mut state = outside.clone();
        for &(phi, init, _) in &counter.phis {
            let mut start = value(init);
            if let (None, Some(m)) = (start, counter.merges.iter().find(|m| m.phi == init)) {
                start = value(m.cond).and_then(|c| value(if c != 0 { m.nonzero } else { m.zero }));
            }
            state.insert(phi, start);
        }
        let cache = BTreeMap::new();
        Steps {
            func,
            counter,
            state,
            cache,
        }
    }

    fn value(&mut self, v: ValueId) -> Option<i64> {
        let cmp32 = &self.func.cmp32;
        eval_value(self.func, v, &self.state, &mut self.cache, 0, cmp32)
    }

    /// Whether the header leaves the loop in this iteration.
    fn is_end(&mut self) -> Option<bool> {
        let c = self.value(self.counter.cond)?;
        // The branch takes `target` when the condition fires (`Bz`:
        // cond == 0; `Bnz`: cond != 0) and the fall-through arm
        // otherwise; the loop exits when that successor is `exit`.
        let fired = if self.counter.is_bz { c == 0 } else { c != 0 };
        Some(fired == (self.counter.target == self.counter.exit))
    }

    fn step(&mut self) {
        let phis = self.counter.phis.iter();
        let next: Vec<_> = (phis.map(|&(phi, _, back)| (phi, self.value(back)))).collect();
        self.state.extend(next);
        self.cache.clear();
    }

    /// The iterations up to the one that leaves the loop, if that is known and
    /// within `COUNT_CAP`. A mid-body exit only shortens the run, so this stays
    /// an upper bound on the copies that can execute.
    fn count(mut self) -> Option<usize> {
        for k in 0..=COUNT_CAP {
            if self.is_end()? {
                return Some(k);
            }
            self.step();
        }
        None
    }
}

/// Exit edges reaching a block. Only whether more than one does, and
/// which one when just one does, decides how a value is rebuilt.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Sources {
    /// `(region block, copy)` of the first edge seen.
    one: Option<(usize, usize)>,
    many: bool,
}

impl Sources {
    fn add(&mut self, e: (usize, usize)) -> bool {
        match self.one {
            None => {
                self.one = Some(e);
                true
            }
            Some(f) if f != e && !self.many => {
                self.many = true;
                true
            }
            _ => false,
        }
    }

    fn merge(&mut self, other: &Sources) -> bool {
        let mut changed = other.one.is_some_and(|e| self.add(e));
        if other.many && !self.many {
            self.many = true;
            changed = true;
        }
        changed
    }
}

/// The expansion's plan: the loop's blocks in copy order, the emitted
/// block each entry lands in, and the rebuild of the values the copies
/// carry past the loop.
struct Expansion {
    shape: LoopShape,
    /// Block count of the function the plan was built against; emitted
    /// region block `r` is named by the block id `n_blocks + r`.
    n_blocks: usize,
    /// Schedule entries per copy: the header plus the chain.
    stride: usize,
    /// `(copy, loop block)` in execution order; the last entry is the
    /// header-only final copy.
    sched: Vec<(usize, BlockId)>,
    /// Emitted region block per schedule entry.
    region_of: Vec<u32>,
    n_region: usize,
    /// Predecessors of the function the plan was built against.
    preds: Preds,
    /// Exit edges reaching each block the loop is the only way into.
    sources: Vec<Sources>,
    /// Per such block, the loop values a read past the loop needs
    /// rebuilt there.
    need: BTreeMap<BlockId, BTreeMap<ValueId, LoadKind>>,
    /// Dense position of every loop instruction, header phis included.
    loop_pos: Vec<u32>,
    chain_set: BTreeSet<BlockId>,
    /// The values that the copies take, if not all.
    only: Option<Vec<bool>>,
}

impl Expansion {
    /// `None` when a value the loop defines is read where the rebuild
    /// cannot reach or in a register file it cannot name.
    fn build(
        func: &FunctionSsa,
        shape: LoopShape,
        preds: &Preds,
        only: Option<Vec<bool>>,
    ) -> Option<Expansion> {
        let h = shape.header;
        let n_blocks = func.blocks.len();
        let stride = 1 + shape.chain.len();
        let mut loop_pos: Vec<u32> = vec![u32::MAX; func.insts.len()];
        let mut loop_len = 0u32;
        for b in shape.blocks() {
            for pc in func.blocks[b as usize].inst_range.clone() {
                loop_pos[pc as usize] = loop_len;
                loop_len += 1;
            }
        }
        let mut sched: Vec<(usize, BlockId)> = Vec::with_capacity(shape.trip * stride + 1);
        for k in 0..shape.trip {
            sched.push((k, h));
            sched.extend(shape.chain.iter().map(|&c| (k, c)));
        }
        sched.push((shape.trip, h));
        // A copy stays one block until a mid-body branch ends it; with
        // no such branch the region is the single block the counted
        // shape produced.
        let mut region_of: Vec<u32> = Vec::with_capacity(sched.len());
        let mut r = 0u32;
        for i in 0..sched.len() {
            if i > 0 && shape.branch_out(sched[i - 1].1).is_some() {
                r += 1;
            }
            region_of.push(r);
        }
        let n_region = r as usize + 1;
        let chain_set: BTreeSet<BlockId> = shape.chain.iter().copied().collect();
        let in_loop = |b: BlockId| b == h || chain_set.contains(&b);
        // Without a mid-body exit every read past the loop reaches the
        // final copy over the header's one edge, so nothing is rebuilt.
        let multi_exit = shape.chain_exits.iter().any(Option::is_some);

        let mut sources: Vec<Sources> = vec![Sources::default(); n_blocks];
        let mut need: BTreeMap<BlockId, BTreeMap<ValueId, LoadKind>> = BTreeMap::new();
        if multi_exit {
            // Blocks the loop is the only way into: every predecessor
            // is a loop block or another such block. SSA dominance puts
            // every read of a loop value in one of them, so this is
            // where the rebuild runs.
            let mut fed: Vec<bool> = (0..n_blocks)
                .map(|b| b != 0 && !in_loop(b as BlockId) && !preds[b].is_empty())
                .collect();
            loop {
                let mut changed = false;
                for b in 0..n_blocks {
                    if fed[b] && !preds[b].iter().all(|&p| in_loop(p) || fed[p as usize]) {
                        fed[b] = false;
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }

            // Exit edges, then their forward closure over those blocks.
            let mut seed = |t: BlockId, e: (usize, usize)| {
                if fed[t as usize] {
                    sources[t as usize].add(e);
                }
            };
            for (i, &(k, b)) in sched.iter().enumerate() {
                if let Some(t) = shape.branch_out(b) {
                    seed(t, (region_of[i] as usize, k));
                }
            }
            seed(shape.exit, (n_region - 1, shape.trip));
            loop {
                let mut changed = false;
                for b in 0..n_blocks {
                    if !fed[b] || sources[b] == Sources::default() {
                        continue;
                    }
                    let from = sources[b];
                    for s in mem2reg::successors(
                        &func.blocks[b].terminator,
                        &func.computed_goto_targets,
                        &func.jump_tables,
                    ) {
                        if fed[s as usize] {
                            changed |= sources[s as usize].merge(&from);
                        }
                    }
                }
                if !changed {
                    break;
                }
            }

            // Values read past the loop, propagated back to every block
            // on the way from an exit edge to the read.
            let mut work: Vec<(BlockId, ValueId, LoadKind)> = Vec::new();
            let mut demand =
                |b: BlockId, v: ValueId, kind: Option<LoadKind>, w: &mut Vec<_>| -> bool {
                    if loop_pos.get(v as usize).copied().unwrap_or(u32::MAX) == u32::MAX {
                        return true;
                    }
                    let (Some(kind), true) = (kind.or_else(|| phi_kind(func, v)), fed[b as usize])
                    else {
                        return false;
                    };
                    if need.entry(b).or_default().insert(v, kind).is_none() {
                        w.push((b, v, kind));
                    }
                    true
                };
            for (bi, block) in func.blocks.iter().enumerate() {
                let bi = bi as BlockId;
                if in_loop(bi) {
                    continue;
                }
                let mut ok = true;
                for pc in block.inst_range.clone() {
                    match &func.insts[pc as usize] {
                        Inst::Phi { incoming, kind } => {
                            for &(p, v) in incoming {
                                if !in_loop(p) {
                                    ok &= demand(p, v, Some(*kind), &mut work);
                                }
                            }
                        }
                        inst => inst.for_each_operand(|v| ok &= demand(bi, v, None, &mut work)),
                    }
                }
                block
                    .terminator
                    .for_each_operand(|v| ok &= demand(bi, v, None, &mut work));
                if !ok {
                    return None;
                }
            }
            while let Some((b, v, kind)) = work.pop() {
                for &p in &preds[b as usize] {
                    if !in_loop(p) && !demand(p, v, Some(kind), &mut work) {
                        return None;
                    }
                }
            }
            // A rebuild with no exit edge reaching it names a block the
            // expansion leaves unreachable -- a zero trip count drops
            // every mid-body exit -- and no id answers its reads.
            if need
                .keys()
                .any(|&b| sources[b as usize] == Sources::default())
            {
                return None;
            }
            // No edge can carry a merge at a label two indirect branches reach.
            if func.indirect_branches().nth(1).is_some()
                && need.keys().any(|b| func.computed_goto_targets.contains(b))
            {
                return None;
            }
        }
        Some(Expansion {
            shape,
            n_blocks,
            stride,
            sched,
            region_of,
            n_region,
            // Read only by the rebuild, which a single-exit shape skips.
            preds: if multi_exit {
                preds.clone()
            } else {
                Preds::default()
            },
            sources,
            need,
            loop_pos,
            chain_set,
            only,
        })
    }

    /// Block id naming emitted region block `r`; `remap_block_ids`
    /// resolves it with every other block reference.
    fn virt(&self, r: usize) -> BlockId {
        (self.n_blocks + r) as BlockId
    }

    fn in_loop(&self, v: ValueId) -> bool {
        self.loop_pos.get(v as usize).copied().unwrap_or(u32::MAX) != u32::MAX
    }

    /// Copy `k`'s view of `v`: its clone when the loop defines it, the
    /// running remap otherwise.
    fn clone_at(&self, v: ValueId, k: usize, clones: &[Vec<ValueId>], cur: &[ValueId]) -> ValueId {
        match self.loop_pos.get(v as usize).copied().unwrap_or(u32::MAX) {
            u32::MAX => map_v(v, cur),
            pos => clones[k][pos as usize],
        }
    }

    /// The values `v` arrives with on the edges into `b`: one per copy
    /// of a loop predecessor, and the rebuilt value of any other.
    fn edge_values(
        &self,
        b: BlockId,
        v: ValueId,
        clones: &[Vec<ValueId>],
        cur: &[ValueId],
        rebuilt: &BTreeMap<(BlockId, ValueId), ValueId>,
    ) -> Vec<(BlockId, ValueId)> {
        let mut out = Vec::new();
        for &p in &self.preds[b as usize] {
            self.pred_values(p, v, clones, cur, rebuilt, &mut out);
        }
        out
    }

    fn pred_values(
        &self,
        p: BlockId,
        v: ValueId,
        clones: &[Vec<ValueId>],
        cur: &[ValueId],
        rebuilt: &BTreeMap<(BlockId, ValueId), ValueId>,
        out: &mut Vec<(BlockId, ValueId)>,
    ) {
        if p == self.shape.header {
            let x = self.clone_at(v, self.shape.trip, clones, cur);
            if x != NO_VALUE {
                out.push((self.virt(self.n_region - 1), x));
            }
        } else if let Some(j) = self.shape.chain.iter().position(|&c| c == p) {
            for k in 0..self.shape.trip {
                let x = self.clone_at(v, k, clones, cur);
                if x != NO_VALUE {
                    out.push((
                        self.virt(self.region_of[k * self.stride + 1 + j] as usize),
                        x,
                    ));
                }
            }
        } else {
            let x = rebuilt.get(&(p, v)).copied().unwrap_or(map_v(v, cur));
            // A loop value with no rebuilt id at `p` reaches it over no
            // edge the trip count kept, so the predecessor is gone too.
            if x != NO_VALUE || !self.in_loop(v) {
                out.push((p, x));
            }
        }
    }

    /// Rebuild an outside phi's incoming list against the expansion.
    fn rebuild_incoming(
        &self,
        incoming: &[(BlockId, ValueId)],
        clones: &[Vec<ValueId>],
        cur: &[ValueId],
        rebuilt: &BTreeMap<(BlockId, ValueId), ValueId>,
    ) -> Vec<(BlockId, ValueId)> {
        let mut out = Vec::with_capacity(incoming.len());
        for &(p, v) in incoming {
            self.pred_values(p, v, clones, cur, rebuilt, &mut out);
        }
        out
    }
}

/// The register-file class a rebuilt value's phi carries. Integer
/// values move as `I64`, the whole integer class; a floating value
/// needs the width its definition names, and one that names none keeps
/// the loop rolled.
fn phi_kind(func: &FunctionSsa, v: ValueId) -> Option<LoadKind> {
    let inst = func.insts.get(v as usize)?;
    if !produces_fp_result(inst) {
        return Some(LoadKind::I64);
    }
    match inst {
        Inst::Load { kind, .. }
        | Inst::LoadLocal { kind, .. }
        | Inst::LoadIndexed { kind, .. }
        | Inst::SegLoad { kind, .. }
        | Inst::ParamRef { kind, .. }
        | Inst::Phi { kind, .. } => Some(*kind),
        _ if func.is_f32(v) => Some(LoadKind::F32),
        _ => None,
    }
}

/// Rebuild `func` with the loop's blocks replaced by the copies the
/// trip count proved, and the values crossing each exit edge merged
/// where the copies rejoin.
fn expand(func: &mut FunctionSsa, plan: &Expansion) {
    let shape = &plan.shape;
    let h = shape.header;
    let n_old = func.insts.len();
    let n_blocks = func.blocks.len();
    let loop_len = plan.loop_pos.iter().filter(|&&p| p != u32::MAX).count();
    let mut clone_ids: Vec<Vec<ValueId>> = vec![vec![NO_VALUE; loop_len]; shape.trip + 1];

    // Old -> new block ids. The chain blocks disappear and the header's
    // id opens the emitted region; ids past it shift by the region's
    // block count. The removed ids alias the region's first block so
    // the map is total; nothing references them after the rebuild.
    let mut new_bid: Vec<BlockId> = vec![BlockId::MAX; n_blocks + plan.n_region];
    let mut next = 0u32;
    let mut base = 0u32;
    for b in 0..n_blocks as BlockId {
        if plan.chain_set.contains(&b) {
            continue;
        }
        new_bid[b as usize] = next;
        if b == h {
            base = next;
            next += plan.n_region as u32;
        } else {
            next += 1;
        }
    }
    for &c in &plan.chain_set {
        new_bid[c as usize] = base;
    }
    for r in 0..plan.n_region {
        new_bid[n_blocks + r] = base + r as u32;
    }

    let mut tape;
    let mut new_blocks: Vec<Block> = Vec::new();
    // Running value remap. Loop instructions are overwritten per copy,
    // so between copies the entry holds the previous copy's clone --
    // exactly the back-edge view the next copy's phi bindings read.
    // After the region the header entries hold the final clone. The
    // block array is not ordered definitions-before-uses, so emission
    // runs to a fixed point as the inliner's splice does: ids are
    // structurally stable across passes and each pass resolves one
    // forward-reference level.
    let mut cur: Vec<ValueId> = vec![NO_VALUE; n_old];
    // Rebuilt view of a loop value at a block past the loop.
    let mut rebuilt: BTreeMap<(BlockId, ValueId), ValueId> = BTreeMap::new();
    let mut guard = n_old + 4;
    loop {
        tape = Rebuild::with_capacity(n_old);
        new_blocks.clear();
        let (was_cur, was_clones, was_rebuilt) = (cur.clone(), clone_ids.clone(), rebuilt.clone());
        for ob in 0..n_blocks as BlockId {
            if plan.chain_set.contains(&ob) {
                continue;
            }
            if ob == h {
                emit_region(
                    func,
                    plan,
                    &mut clone_ids,
                    &mut cur,
                    &mut tape,
                    &mut new_blocks,
                );
            } else {
                emit_outside(
                    func,
                    plan,
                    ob,
                    &clone_ids,
                    &mut cur,
                    &mut rebuilt,
                    &mut tape,
                    &mut new_blocks,
                );
            }
        }
        if cur == was_cur && clone_ids == was_clones && rebuilt == was_rebuilt {
            break;
        }
        guard -= 1;
        if guard == 0 {
            break;
        }
    }

    // A reference on a loop instruction lands on every clone: each still
    // names the cross-TU symbol.
    tape.install(func);
    func.blocks = new_blocks.into();
    super::remap_blocks::remap_block_ids(func, &new_bid);
}

/// Emit the copies in place of the loop's blocks.
#[allow(clippy::too_many_arguments)]
fn emit_region(
    func: &FunctionSsa,
    plan: &Expansion,
    clone_ids: &mut [Vec<ValueId>],
    cur: &mut [ValueId],
    tape: &mut Rebuild,
    new_blocks: &mut Vec<Block>,
) {
    let shape = &plan.shape;
    let mut start = tape.next();
    let mut start_pc = func.blocks[shape.header as usize].start_pc;
    for (i, &(k, b)) in plan.sched.iter().enumerate() {
        if b == shape.header {
            // Parallel phi binding: read every source before writing,
            // so one phi's new binding cannot feed another's within the
            // same copy. The binding is the copy's clone of the phi.
            let binds: Vec<(ValueId, ValueId)> = shape
                .phis
                .iter()
                .map(|&(phi, init, back)| (phi, map_v(if k == 0 { init } else { back }, cur)))
                .collect();
            for (phi, val) in binds {
                cur[phi as usize] = val;
                clone_ids[k][plan.loop_pos[phi as usize] as usize] = val;
            }
        }
        for pc in func.blocks[b as usize].inst_range.clone() {
            if matches!(func.insts[pc as usize], Inst::Phi { .. })
                || plan.only.as_ref().is_some_and(|only| !only[pc as usize])
            {
                continue;
            }
            let mut inst = func.insts[pc as usize].clone();
            remap_inst_operands(&mut inst, cur);
            let id = tape.keep(func, pc, inst);
            cur[pc as usize] = id;
            clone_ids[k][plan.loop_pos[pc as usize] as usize] = id;
        }
        let last = i + 1 == plan.sched.len();
        if !last && plan.region_of[i + 1] == plan.region_of[i] {
            continue;
        }
        // The final copy jumps straight to the exit: the trip count
        // proved its header condition takes that edge. Any other block
        // ends here because the copy branches out of the loop, so it
        // keeps that branch with the in-loop arm retargeted at the next
        // region block.
        let terminator = if last {
            Terminator::Jmp(shape.exit)
        } else {
            let mut t = func.blocks[b as usize].terminator;
            let inside = plan.virt(plan.region_of[i + 1] as usize);
            let out = shape.branch_out(b).expect("region block ends on a branch");
            match &mut t {
                Terminator::Bz {
                    cond,
                    target,
                    fall_through,
                }
                | Terminator::Bnz {
                    cond,
                    target,
                    fall_through,
                } => {
                    *cond = plan.clone_at(*cond, k, clone_ids, cur);
                    if *target == out {
                        *fall_through = inside;
                    } else {
                        *target = inside;
                    }
                }
                _ => unreachable!("only a conditional branch ends a region block"),
            }
            t
        };
        new_blocks.push(Block {
            start_pc,
            term_src: func.blocks[b as usize].term_src,
            inst_range: start..tape.next(),
            terminator,
        });
        start = tape.next();
        if !last {
            start_pc = func.blocks[plan.sched[i + 1].1 as usize].start_pc;
        }
    }
}

/// Emit a block outside the loop, led by the phis rebuilding the loop
/// values a read past the loop needs there.
#[allow(clippy::too_many_arguments)]
fn emit_outside(
    func: &FunctionSsa,
    plan: &Expansion,
    ob: BlockId,
    clone_ids: &[Vec<ValueId>],
    cur: &mut [ValueId],
    rebuilt: &mut BTreeMap<(BlockId, ValueId), ValueId>,
    tape: &mut Rebuild,
    new_blocks: &mut Vec<Block>,
) {
    let old = &func.blocks[ob as usize];
    let start = tape.next();
    let src = old
        .inst_range
        .clone()
        .next()
        .and_then(|pc| func.inst_src.get(pc as usize).copied())
        .unwrap_or_default();
    // More than one exit edge reaching here means the copies rejoin,
    // and the value each carries is merged by a phi; a single edge
    // already delivers a clone that dominates the block.
    if let Some(need) = plan.need.get(&ob) {
        for (&v, &kind) in need {
            if let (false, Some((_, k))) = (
                plan.sources[ob as usize].many,
                plan.sources[ob as usize].one,
            ) {
                rebuilt.insert((ob, v), plan.clone_at(v, k, clone_ids, cur));
                continue;
            }
            let incoming = plan.edge_values(ob, v, clone_ids, cur, rebuilt);
            let f32 = func.is_f32(v);
            rebuilt.insert((ob, v), tape.add(Inst::Phi { incoming, kind }, src, f32));
        }
    }
    for pc in old.inst_range.clone() {
        let mut inst = func.insts[pc as usize].clone();
        if let Inst::Phi { incoming, .. } = &mut inst {
            *incoming = plan.rebuild_incoming(incoming, clone_ids, cur, rebuilt);
        } else {
            inst.for_each_operand_mut(|v| *v = resolve(*v, ob, rebuilt, cur));
        }
        cur[pc as usize] = tape.keep(func, pc, inst);
    }
    let mut terminator = old.terminator;
    terminator.for_each_operand_mut(|v| *v = resolve(*v, ob, rebuilt, cur));
    new_blocks.push(Block {
        start_pc: old.start_pc,
        term_src: old.term_src,
        inst_range: start..tape.next(),
        terminator,
    });
}

/// A block's view of `v`: the value rebuilt there when the loop defines
/// it, the running remap otherwise.
fn resolve(
    v: ValueId,
    b: BlockId,
    rebuilt: &BTreeMap<(BlockId, ValueId), ValueId>,
    cur: &[ValueId],
) -> ValueId {
    match rebuilt.get(&(b, v)) {
        Some(&id) => id,
        None => map_v(v, cur),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::CallOperands;
    use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind};
    use crate::badc_codegen::ssa::operands::for_each_operand;

    fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: vec![false; insts.len()].into(),
            insts: insts.into(),
            blocks: blocks.into(),
            ..FunctionSsa::default()
        }
    }

    fn block(range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        }
    }

    #[test]
    fn partial_unrolling_skips_vector_planning_over_the_instruction_limit() {
        let n = MAX_FUNC_INSTS + 1;
        let mut f = func_with(
            vec![Inst::Imm(0); n],
            vec![block(0..n as u32, Terminator::Return(None))],
        );
        run_partial(core::slice::from_mut(&mut f), &|_| {
            panic!("planned an oversized body")
        });
    }

    /// The walker's counted-loop shape with two loop-carried phis:
    ///
    ///   b0 entry: v0 = Imm(init_i), v1 = Imm(42); Jmp b1
    ///   b1 header: v2 = phi_i{(b0, v0), (b3, v6)},
    ///              v3 = phi_s{(b0, v1), (b3, v5)},
    ///              v4 = Lt(v2, bound); Bz -> b4 (exit) / b2 (body)
    ///   b2 body:  v5 = Add(v3, v2); Jmp b3
    ///   b3 latch: v6 = Add(v2, 1); Jmp b1
    ///   b4 exit:  v7 = Add(v2, 100); Return(v3)
    ///
    /// The exit uses both the phi (v3) and a header-computed value
    /// through the phi (v7's operand v2), covering exit-value
    /// resolution through the final header clone.
    fn two_phi_loop(init_i: i64, bound: i64) -> FunctionSsa {
        func_with(
            vec![
                Inst::Imm(init_i),
                Inst::Imm(42),
                Inst::Phi {
                    incoming: vec![(0, 0), (3, 6)],
                    kind: LoadKind::I64,
                },
                Inst::Phi {
                    incoming: vec![(0, 1), (3, 5)],
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 2,
                    rhs_imm: bound,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs: 2,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 2,
                    rhs_imm: 1,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 2,
                    rhs_imm: 100,
                },
            ],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(
                    2..5,
                    Terminator::Bz {
                        cond: 4,
                        target: 4,
                        fall_through: 2,
                    },
                ),
                block(5..6, Terminator::Jmp(3)),
                block(6..7, Terminator::Jmp(1)),
                block(7..8, Terminator::Return(Some(3))),
            ],
        )
    }

    /// Structural integrity: block ranges partition the tape in order
    /// and every operand of every instruction resolves to a defined id.
    fn assert_well_formed(f: &FunctionSsa) {
        let mut expect = 0u32;
        for b in &f.blocks {
            assert_eq!(b.inst_range.start, expect, "ranges must be contiguous");
            assert!(b.inst_range.end >= b.inst_range.start);
            expect = b.inst_range.end;
            match b.terminator {
                Terminator::Jmp(t) => {
                    assert!((t as usize) < f.blocks.len())
                }
                Terminator::Bz {
                    target,
                    fall_through,
                    ..
                }
                | Terminator::Bnz {
                    target,
                    fall_through,
                    ..
                } => {
                    assert!((target as usize) < f.blocks.len());
                    assert!((fall_through as usize) < f.blocks.len());
                }
                _ => {}
            }
        }
        assert_eq!(expect as usize, f.insts.len(), "ranges must cover the tape");
        assert_eq!(f.inst_src.len(), f.insts.len());
        assert_eq!(f.f32_values.len(), f.insts.len());
        for inst in &f.insts {
            for_each_operand(inst, |v| {
                assert!(
                    v != NO_VALUE && (v as usize) < f.insts.len(),
                    "operand {v} out of range in {inst:?}"
                );
            });
        }
    }

    fn returned_imm(f: &FunctionSsa) -> Option<i64> {
        for b in &f.blocks {
            if let Terminator::Return(Some(v)) = b.terminator
                && let Some(Inst::Imm(k)) = f.insts.get(v as usize)
            {
                return Some(*k);
            }
        }
        None
    }

    #[test]
    fn two_phi_loop_unrolls_to_constant() {
        let mut f = two_phi_loop(0, 3);
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 3, "header + chain collapse to one block");
        assert!(!f.insts.iter().any(|i| matches!(i, Inst::Phi { .. })));
        assert!(
            !f.blocks
                .iter()
                .any(|b| matches!(b.terminator, Terminator::Bz { .. } | Terminator::Bnz { .. }))
        );
        assert_well_formed(&f);
        // 42 + (0 + 1 + 2) folds through the copies' Binop chain.
        super::super::constfold::run(core::slice::from_mut(&mut f));
        assert_eq!(returned_imm(&f), Some(45));
    }

    /// A trip count that a phi merges from equal constants, as is left of a
    /// folded test for an empty loop, is that constant; one of two is not.
    #[test]
    fn a_merged_constant_bounds_the_trips() {
        for (other, unrolls) in [(3, true), (4, false)] {
            // The loop of `two_phi_loop` counts down from a value merged at
            // the end of a diamond.
            let phi = |incoming| Inst::Phi {
                incoming,
                kind: LoadKind::I64,
            };
            let param = Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            };
            let mut f = func_with(
                vec![
                    param,
                    Inst::Imm(3),
                    Inst::Imm(other),
                    phi(vec![(1, 1), (2, 2)]),
                    phi(vec![(3, 3), (5, 5)]),
                    Inst::BinopI {
                        op: BinOp::Sub,
                        lhs: 4,
                        rhs_imm: 1,
                    },
                ],
                vec![
                    block(
                        0..1,
                        Terminator::Bnz {
                            cond: 0,
                            target: 1,
                            fall_through: 2,
                        },
                    ),
                    block(1..2, Terminator::Jmp(3)),
                    block(2..3, Terminator::Jmp(3)),
                    block(3..4, Terminator::Jmp(4)),
                    block(
                        4..5,
                        Terminator::Bnz {
                            cond: 4,
                            target: 5,
                            fall_through: 6,
                        },
                    ),
                    block(5..6, Terminator::Jmp(4)),
                    block(6..6, Terminator::Return(Some(4))),
                ],
            );
            run_one(&mut f);
            assert_well_formed(&f);
            let loops = (f.blocks.iter().enumerate()).any(
                |(b, block)| matches!(block.terminator, Terminator::Jmp(t) if t <= b as BlockId),
            );
            assert_eq!(loops, !unrolls, "{other}: {f:?}");
        }
    }

    /// The trips of a loop that steps an address to an end are the distance
    /// between its start and the end by the step, in either direction. An
    /// end that the steps do not meet, or that has another origin, bounds
    /// nothing.
    #[test]
    fn a_stepped_address_counts_its_distance() {
        let binop_i = |op, lhs, rhs_imm| Inst::BinopI { op, lhs, rhs_imm };
        let trips = |start: i64, end: Inst, step: i64, op| {
            let param = |idx| Inst::ParamRef {
                idx,
                kind: LoadKind::I64,
            };
            let phi = Inst::Phi {
                incoming: vec![(0, 2), (2, 6)],
                kind: LoadKind::I64,
            };
            let test = Inst::Binop { op, lhs: 4, rhs: 3 };
            let f = func_with(
                vec![
                    param(0),
                    param(1),
                    binop_i(BinOp::Add, 0, start),
                    end,
                    phi,
                    test,
                    binop_i(BinOp::Add, 4, step),
                ],
                vec![
                    block(0..4, Terminator::Jmp(1)),
                    block(
                        4..6,
                        Terminator::Bnz {
                            cond: 5,
                            target: 3,
                            fall_through: 2,
                        },
                    ),
                    block(6..7, Terminator::Jmp(1)),
                    block(7..7, Terminator::Return(None)),
                ],
            );
            let preds = SuccGraph::current(&f).preds();
            Counter::of(&f, 1, &[1, 2], &preds).unwrap().trips(&f)
        };
        let from = |of, distance| binop_i(BinOp::Add, of, distance);
        assert_eq!(trips(8, from(0, 40), 8, BinOp::Eq), Some(4));
        assert_eq!(trips(40, from(0, 8), -8, BinOp::Eq), Some(4));
        assert_eq!(trips(8, from(2, 24), 12, BinOp::Eq), Some(2));
        assert_eq!(
            trips(16, binop_i(BinOp::Sub, 0, 16), -16, BinOp::Eq),
            Some(2)
        );
        assert_eq!(trips(8, from(0, 8), 8, BinOp::Eq), Some(0));
        for (end, step, op) in [
            (from(0, 44), 8, BinOp::Eq),
            (from(0, 0), 8, BinOp::Eq),
            (from(1, 40), 8, BinOp::Eq),
            (from(0, 40), 8, BinOp::Ne),
            (from(0, 40), 8, BinOp::Uge),
            (from(0, 8 + 8 * 65), 8, BinOp::Eq),
            (from(0, i64::MIN + 8), -1, BinOp::Eq),
            (from(0, 40), 0, BinOp::Eq),
        ] {
            assert_eq!(trips(8, end.clone(), step, op), None, "{end:?} {op:?}");
        }
    }

    /// A zero fill in the body is cloned into every copy, as a store is.
    #[test]
    fn a_zero_fill_in_the_body_unrolls() {
        let mut f = func_with(
            vec![
                Inst::Imm(0),
                Inst::Imm(42),
                Inst::Phi {
                    incoming: vec![(0, 0), (3, 8)],
                    kind: LoadKind::I64,
                },
                Inst::Phi {
                    incoming: vec![(0, 1), (3, 7)],
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 2,
                    rhs_imm: 3,
                },
                Inst::LocalAddr(-1),
                Inst::Mzero {
                    dst: 5,
                    size: 8,
                    align: 8,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs: 2,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 2,
                    rhs_imm: 1,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 2,
                    rhs_imm: 100,
                },
            ],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(
                    2..5,
                    Terminator::Bz {
                        cond: 4,
                        target: 4,
                        fall_through: 2,
                    },
                ),
                block(5..8, Terminator::Jmp(3)),
                block(8..9, Terminator::Jmp(1)),
                block(9..10, Terminator::Return(Some(3))),
            ],
        );
        run_one(&mut f);
        assert_well_formed(&f);
        let fills = f
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Mzero { .. }))
            .count();
        assert_eq!(fills, 3, "{:?}", f.insts);
        super::super::constfold::run(core::slice::from_mut(&mut f));
        assert_eq!(returned_imm(&f), Some(45));
    }

    #[test]
    fn exit_values_resolve_through_final_header_clone() {
        let mut f = two_phi_loop(0, 3);
        // Return the header-computed v7 = phi_i + 100 instead of phi_s.
        f.blocks[4].terminator = Terminator::Return(Some(7));
        run_one(&mut f);
        assert_well_formed(&f);
        super::super::constfold::run(core::slice::from_mut(&mut f));
        // At the exit the induction phi holds the bound.
        assert_eq!(returned_imm(&f), Some(103));
    }

    #[test]
    fn trip_zero_passes_preheader_values_through() {
        let mut f = two_phi_loop(5, 3);
        run_one(&mut f);
        assert_well_formed(&f);
        // Merged block holds only the final header clone: the cond
        // BinopI and the exit-visible v7 clone; no body/latch copies.
        assert!(!f.insts.iter().any(|i| matches!(i, Inst::Phi { .. })));
        let Terminator::Return(Some(v)) = f.blocks.last().unwrap().terminator else {
            panic!("expected Return");
        };
        assert!(
            matches!(f.insts[v as usize], Inst::Imm(42)),
            "zero-trip exit reads the preheader init, got {:?}",
            f.insts[v as usize]
        );
    }

    #[test]
    fn trip_one_unrolls_single_copy() {
        let mut f = two_phi_loop(0, 1);
        run_one(&mut f);
        assert_well_formed(&f);
        // One body copy: three outside insts, the header's non-phi
        // inst twice, the body and latch once each.
        assert_eq!(f.insts.len(), 3 + 2 + 2);
        // The accumulator advanced once, by copy 0's induction value.
        assert_eq!(returned_imm(&f), Some(42));
    }

    #[test]
    fn trip_above_cap_bails() {
        for bound in [17, 100] {
            let mut f = two_phi_loop(0, bound);
            let before = alloc::format!("{:?}", f.insts);
            run_one(&mut f);
            assert_eq!(
                before,
                alloc::format!("{:?}", f.insts),
                "trip {bound} must stay rolled"
            );
            assert_eq!(f.blocks.len(), 5);
        }
    }

    /// `two_phi_loop` with `pad` extra stores in its body, so the body
    /// size can be set independently of the loop's shape.
    fn padded_loop(bound: i64, pad: usize) -> FunctionSsa {
        let mut f = two_phi_loop(0, bound);
        let body = f.blocks[2].inst_range.clone();
        for k in 0..pad {
            f.insts.insert(
                body.end as usize + k,
                Inst::StoreLocal {
                    off: -1,
                    disp: 0,
                    value: 2,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
            );
        }
        // Ids at or past the insertion point shift by `pad`.
        let bump = |v: &mut ValueId| {
            if *v >= body.end {
                *v += pad as u32;
            }
        };
        for inst in &mut f.insts {
            if let Inst::Phi { incoming, .. } = inst {
                for (_, v) in incoming.iter_mut() {
                    bump(v);
                }
            }
        }
        for b in &mut f.blocks {
            if b.inst_range.start >= body.end {
                b.inst_range.start += pad as u32;
            }
            if b.inst_range.end >= body.end {
                b.inst_range.end += pad as u32;
            }
            if let Terminator::Return(Some(v)) = &mut b.terminator {
                bump(v);
            }
        }
        f.inst_src = vec![crate::badc_codegen::ir::InstSrc::default(); f.insts.len()];
        f.f32_values = vec![false; f.insts.len()].into();
        f
    }

    #[test]
    fn body_size_gates_on_the_expansion_not_the_rolled_loop() {
        // A 75-instruction body at trip 3 expands to 4 * 75, under the
        // region cap, so it unrolls however large the rolled loop is.
        let mut f = padded_loop(3, 70);
        let rolled = f.blocks.len();
        run_one(&mut f);
        assert_well_formed(&f);
        assert!(f.blocks.len() < rolled, "large body, trip 3 must unroll");
        assert!(!f.insts.iter().any(|i| matches!(i, Inst::Phi { .. })));
        // The same body at trip 8 expands to 9 * 75, past the cap, and
        // stays rolled: growth, not body size, is what the cap bounds.
        let mut f = padded_loop(8, 70);
        run_one(&mut f);
        assert_eq!(
            f.blocks.len(),
            rolled,
            "expansion past the cap stays rolled"
        );
        // Unless nothing reads most of it.
        for inst in &mut f.insts {
            if let Inst::StoreLocal { value, .. } = *inst {
                *inst = Inst::Neg(value);
            }
        }
        run_one(&mut f);
        assert!(f.blocks.len() < rolled, "dead instructions have no size");
    }

    #[test]
    fn unknown_trip_bails() {
        // The condition reads a load, not a constant chain.
        let mut f = two_phi_loop(0, 3);
        f.insts[4] = Inst::Load {
            addr: 2,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 5);
    }

    #[test]
    fn volatile_access_bails() {
        let mut f = two_phi_loop(0, 3);
        // Body add becomes a volatile store of the phi.
        f.insts[5] = Inst::Store {
            addr: 2,
            disp: 0,
            value: 3,
            kind: StoreKind::I64,
            volatile: true,
            align: 0,
            pc_rel: false,
        };
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 5);
    }

    #[test]
    fn a_loop_holding_a_label_stays_rolled() {
        for label in [1, 2, 3] {
            let mut f = two_phi_loop(0, 3);
            f.computed_goto_targets = vec![label].into();
            run_one(&mut f);
            assert_eq!(f.blocks.len(), 5, "label b{label}");
        }
    }

    /// A label past the loop keeps naming its block as the expansion
    /// renumbers it: the `BlockAddr`, the target list and a static-data
    /// slot all follow.
    #[test]
    fn a_label_past_the_loop_follows_the_expansion() {
        let mut f = two_phi_loop(0, 3);
        f.insts[7] = Inst::BlockAddr(4);
        f.computed_goto_targets = vec![4].into();
        f.label_data_relocs = vec![crate::badc_codegen::ir::LabelDataReloc {
            data_offset: 0,
            block: 4,
        }]
        .into();
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 3, "header + chain collapse to one block");
        assert_well_formed(&f);
        assert!(matches!(f.blocks[2].terminator, Terminator::Return(_)));
        assert_eq!(*f.computed_goto_targets, vec![2]);
        assert_eq!(f.label_data_relocs[0].block, 2);
        let mut exit = f.blocks[2].inst_range.clone();
        assert!(exit.any(|v| matches!(f.insts[v as usize], Inst::BlockAddr(2))));
    }

    #[test]
    fn clone_counts_match_copy_structure() {
        let mut f = two_phi_loop(0, 3);
        let trip = 3usize;
        run_one(&mut f);
        assert_well_formed(&f);
        // Outside insts appear once; header non-phi insts trip + 1
        // times; body / latch insts trip times. Phis vanish.
        let outside = 3; // v0, v1, v7
        let header_nonphi = 1; // v4
        let chain = 2; // v5, v6
        assert_eq!(
            f.insts.len(),
            outside + header_nonphi * (trip + 1) + chain * trip
        );
    }

    /// `two_phi_loop` with a mid-body exit: the body branches out of
    /// the loop to its own landing block, which joins the header's
    /// exit block at a phi.
    ///
    ///   b0 entry: v0 = Imm(init_i), v1 = Imm(42); Jmp b1
    ///   b1 header: v2 = phi_i{(b0, v0), (b3, v7)},
    ///              v3 = phi_s{(b0, v1), (b3, v6)},
    ///              v4 = Lt(v2, bound); Bz -> b4 (exit) / b2 (body)
    ///   b2 body:  v5 = Load(v2), v6 = Add(v3, v2);
    ///             Bz v5 -> b5 (mid-body exit) / b3
    ///   b3 latch: v7 = Add(v2, 1); Jmp b1
    ///   b4, b5:   empty; Jmp b6
    ///   b6 join:  v8 = phi{(b4, v3), (b5, v6)}; Return(v8)
    fn multi_exit_loop(init_i: i64, bound: i64) -> FunctionSsa {
        func_with(
            vec![
                Inst::Imm(init_i),
                Inst::Imm(42),
                Inst::Phi {
                    incoming: vec![(0, 0), (3, 7)],
                    kind: LoadKind::I64,
                },
                Inst::Phi {
                    incoming: vec![(0, 1), (3, 6)],
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 2,
                    rhs_imm: bound,
                },
                Inst::Load {
                    addr: 2,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs: 2,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 2,
                    rhs_imm: 1,
                },
                Inst::Phi {
                    incoming: vec![(4, 3), (5, 6)],
                    kind: LoadKind::I64,
                },
            ],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(
                    2..5,
                    Terminator::Bz {
                        cond: 4,
                        target: 4,
                        fall_through: 2,
                    },
                ),
                block(
                    5..7,
                    Terminator::Bz {
                        cond: 5,
                        target: 5,
                        fall_through: 3,
                    },
                ),
                block(7..8, Terminator::Jmp(1)),
                block(8..8, Terminator::Jmp(6)),
                block(8..8, Terminator::Jmp(6)),
                block(8..9, Terminator::Return(Some(8))),
            ],
        )
    }

    /// Every phi in `f`, as its incoming list.
    fn phis(f: &FunctionSsa) -> Vec<Vec<(BlockId, ValueId)>> {
        f.insts
            .iter()
            .filter_map(|i| match i {
                Inst::Phi { incoming, .. } => Some(incoming.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn mid_body_exit_peels_into_per_copy_blocks() {
        let trip = 3usize;
        let mut f = multi_exit_loop(0, trip as i64);
        run_one(&mut f);
        assert_well_formed(&f);
        // One block per copy, each ending in its own copy of the
        // mid-body branch, plus the final header-only copy; the
        // entry, the two landing blocks and the join are unchanged.
        assert_eq!(f.blocks.len(), 4 + trip + 1);
        let branches = f
            .blocks
            .iter()
            .filter(|b| matches!(b.terminator, Terminator::Bz { .. } | Terminator::Bnz { .. }))
            .count();
        assert_eq!(branches, trip, "one mid-body branch per copy");
        // The header's phis are gone; the mid-body exit's landing block
        // took one merging every copy, and the join reads it.
        let merges = phis(&f);
        assert_eq!(merges.len(), 2);
        assert_eq!(merges[0].len(), trip, "one edge per copy at the landing");
        assert_eq!(merges[1].len(), 2, "the join keeps its two edges");
    }

    #[test]
    fn mid_body_exit_values_match_the_rolled_loop() {
        // Exit-block value: the induction phi never leaves early here
        // (the load is not constant, so both edges stay live), and the
        // join's header-side operand is the final accumulator clone.
        let mut f = multi_exit_loop(0, 3);
        run_one(&mut f);
        assert_well_formed(&f);
        let join = phis(&f).pop().expect("join phi");
        let (_, header_side) = join[0];
        super::super::constfold::run(core::slice::from_mut(&mut f));
        // 42 + (0 + 1 + 2) reaches the join over the header's edge.
        assert!(
            matches!(f.insts[header_side as usize], Inst::Imm(45)),
            "the header-edge operand folds, got {:?}",
            f.insts[header_side as usize]
        );
    }

    /// The body is too large with the values that nothing reads, so that the
    /// copies leave them out, but for one that a dead value past the loop names.
    #[test]
    fn a_dead_reader_past_the_loop_keeps_the_value_that_it_names() {
        use crate::badc_codegen::ssa::tape::{At, Insertion, insert};
        let add = |at, lhs, rhs_imm| Insertion {
            at,
            inst: Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            },
            is_f32: false,
            copy_of: None,
        };
        let mut f = multi_exit_loop(0, 3);
        let dead: Vec<Insertion> = (0..120).map(|k| add(At::After(6), 2, k + 9)).collect();
        let first = insert(&mut f, &dead).ids[0];
        insert(&mut f, &[add(At::Empty(5), first, 1)]);
        assert!(run_one(&mut f));
        assert_well_formed(&f);
        crate::badc_codegen::ssa::verify::after_pass(core::slice::from_ref(&f), "unroll");
        assert!(f.insts.len() < 40, "{}", f.insts.len());
    }

    #[test]
    fn mid_body_exit_read_with_no_surviving_edge_stays_rolled() {
        // The header exits at once, so no copy of the body runs and the
        // mid-body exit's landing block is left with no predecessor;
        // the join reads a value over that edge, which no id answers.
        let mut f = multi_exit_loop(5, 3);
        let before = alloc::format!("{:?}", f.insts);
        run_one(&mut f);
        assert_eq!(before, alloc::format!("{:?}", f.insts));
        assert_eq!(f.blocks.len(), 7);
    }

    #[test]
    fn extern_refs_carry_onto_every_clone() {
        // Body carries a cross-TU call and a data-address immediate.
        let mut f = func_with(
            vec![
                Inst::Imm(0),
                Inst::Phi {
                    incoming: vec![(0, 0), (2, 5)],
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 1,
                    rhs_imm: 2,
                },
                Inst::ImmData(64),
                Inst::Call {
                    target_pc: 900,
                    call: CallOperands {
                        args: vec![3],
                        fixed_args: 1,
                        callee_variadic: false,
                        fp_return: false,
                        fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                        low_word_args: 0,
                        arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                        callee_conv: crate::badc_codegen::target::CallConv::Target,
                        arg_aggs: Default::default(),
                        ret_agg: None,
                        ret_slot_local: 0,
                        parts: Vec::new(),
                        pack: false,
                        extra_arg_widths: Default::default(),
                        ret_type_tag: None,
                        must_tail: false,
                        on_panic: Default::default(),
                        cells_around: 0,
                    }
                    .into(),
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs_imm: 1,
                },
            ],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(
                    1..3,
                    Terminator::Bz {
                        cond: 2,
                        target: 3,
                        fall_through: 2,
                    },
                ),
                block(3..6, Terminator::Jmp(1)),
                block(6..6, Terminator::Return(None)),
            ],
        );
        f.extern_call_refs = vec![(4, 11)].into();
        f.extern_imm_data_refs = vec![(3, 12)].into();
        run_one(&mut f);
        assert_well_formed(&f);
        assert_eq!(f.extern_call_refs.len(), 2, "one call ref per copy");
        assert_eq!(f.extern_imm_data_refs.len(), 2);
        for &(idx, sym) in &f.extern_call_refs {
            assert_eq!(sym, 11);
            assert!(matches!(
                f.insts[idx as usize],
                Inst::Call { target_pc: 900, .. }
            ));
        }
        for &(idx, sym) in &f.extern_imm_data_refs {
            assert_eq!(sym, 12);
            assert!(matches!(f.insts[idx as usize], Inst::ImmData(64)));
        }
    }
}
