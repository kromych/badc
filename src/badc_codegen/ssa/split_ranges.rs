//! Live-range splitting for values the allocator spilled.
//!
//! [`super::reg_alloc::allocate_in`] gives every SSA value one `Place` for
//! its whole live range, so a value that spills reloads at each of its
//! use sites -- including sites in a region where nothing forces it to
//! memory. A range that crosses one cold call is spilled everywhere,
//! and a loop body that only reads it pays a reload per read per
//! iteration.
//!
//! This pass gives such a value a second, shorter range the allocator
//! places on its own. It finds maximal runs of uses separated by no call
//! (and by no other instruction with register machinery of its own),
//! inserts an `Inst::Copy` of the value ahead of the run's first use --
//! of a constant, the constant again -- and points the run's uses at it. The copy's range spans the run
//! only: it crosses no call, so it is not forced into a callee-saved
//! register, and the allocator can hand it a caller-saved one the rest
//! of the value's range could not have taken.
//!
//! A run covers one block, plus any block that follows it on the
//! instruction tape and has it as the only predecessor -- control
//! reaches such a block only through the run, so the copy dominates it.
//!
//! Correctness follows from SSA: the copy is dominated by the value's
//! definition (it sits where the value is already used), the value has a
//! single definition and so cannot change between the copy and the
//! rewritten uses, and every rewritten use is at a later point on the
//! tape. Phi operands are edge uses and terminator operands sit outside
//! every run, so neither is rewritten; a block's leading phi run is
//! never disturbed, since a copy only ever goes ahead of a non-phi use.
//!
//! Placement quality is not assumed: the function is allocated a second
//! time and the split is kept only when the loop-weighted count of
//! spill-slot accesses and copies drops. Otherwise the instruction tape
//! is restored and the first allocation returned, so the pass cannot
//! leave a function worse than the unsplit baseline. That guard is why
//! it runs at `-O` rather than behind a tier of its own.

use alloc::vec;
use alloc::vec::Vec;

use super::super::ir::{BlockId, FunctionSsa, Inst, NO_VALUE, Terminator, ValueId};
#[cfg(test)]
use super::FixedRegs;
use super::reg_alloc::{Allocation, Place};
use super::tape::{At, Insertion, Undo};
#[cfg(test)]
use crate::badc_codegen::target::Target;

/// A run of uses of one value over a contiguous stretch of the
/// instruction tape, with no barrier between the first and the last.
struct Run {
    /// The value whose uses the run covers.
    src: ValueId,
    /// FP-bank marker for the copy, taken from the source's own bank.
    is_fp: bool,
    /// Instruction index of the run's first use; the copy goes here.
    first: ValueId,
    /// Instruction index of the run's last use, inclusive.
    last: ValueId,
}

/// Whether an instruction ends a run: one whose lowering has register
/// machinery of its own -- a call, inline asm, an intrinsic, a
/// whole-struct copy, an atomic, a TLS address -- or one that stages
/// every operand through fixed scratch registers, where an operand in a
/// register costs what a reload costs (`Fma`). Correctness does not rest
/// on this list; the second allocation derives every constraint from the
/// rewritten function. It decides only where a split can pay.
fn is_barrier(inst: &Inst) -> bool {
    matches!(
        inst,
        Inst::Call { .. }
            | Inst::CallIndirect { .. }
            | Inst::CallExt { .. }
            | Inst::InlineAsm { .. }
            | Inst::Intrinsic { .. }
            | Inst::Mcpy { .. }
            | Inst::Mzero { .. }
            | Inst::AtomicRmw { .. }
            | Inst::AtomicCas { .. }
            | Inst::AtomicCas16 { .. }
            | Inst::AtomicLoad { .. }
            | Inst::AtomicStore { .. }
            | Inst::TlsAddr(_)
            | Inst::Fma { .. }
    )
}

/// Runs worth splitting: two or more uses of a spilled value with no
/// barrier between them. Uses inside phis (edge uses) and in the
/// terminator (outside every run) are not counted.
///
/// A run reaches past its block's end into the next block on the tape
/// when that block has this one as its only predecessor: control then
/// enters it only from here, so the copy dominates its instructions and
/// the run stays one contiguous stretch of the tape.
fn plan(func: &FunctionSsa, alloc: &Allocation) -> Vec<Run> {
    let n = func.insts.len();
    let mut out: Vec<Run> = Vec::new();
    if alloc.spill_count == 0 || n == 0 {
        return out;
    }
    let preds = super::mem2reg::predecessors(func);
    // Blocks in tape order, so a chain link is a neighboring pair.
    let mut order: Vec<usize> = (0..func.blocks.len()).collect();
    // Empty blocks share their start with another one.
    order.sort_unstable_by_key(|&b| {
        let range = &func.blocks[b].inst_range;
        (range.start, range.end, b)
    });
    // Per value, the run it was last seen in plus that run's first and
    // last use, so a run is closed without re-scanning the block.
    let mut seen: Vec<u32> = vec![u32::MAX; n];
    let mut first: Vec<ValueId> = vec![0; n];
    let mut last: Vec<ValueId> = vec![0; n];
    let mut count: Vec<u32> = vec![0; n];
    // Values touched by the run being built, so closing it costs the
    // values it holds rather than the function's value count.
    let mut touched: Vec<ValueId> = Vec::new();
    let mut run_id: u32 = 0;
    let spilled =
        |v: ValueId| -> bool { matches!(alloc.places.get(v as usize), Some(Place::Spill(_))) };
    let mut prev: Option<usize> = None;
    for &b in &order {
        let block = &func.blocks[b];
        let chains = prev.is_some_and(|p| {
            func.blocks[p].inst_range.end == block.inst_range.start
                && preds[b].len() == 1
                && preds[b][0] as usize == p
                && !matches!(
                    func.blocks[p].terminator,
                    Terminator::AsmGoto { .. } | Terminator::Invoke { .. }
                )
        });
        prev = Some(b);
        if !chains {
            close_run(&mut out, &mut touched, &count, &first, &last, func, alloc);
            run_id = run_id.wrapping_add(1);
        }
        for idx in block.inst_range.clone() {
            let inst = &func.insts[idx as usize];
            if is_barrier(inst) {
                close_run(&mut out, &mut touched, &count, &first, &last, func, alloc);
                run_id = run_id.wrapping_add(1);
                continue;
            }
            // A skipped instruction reads nothing (`spill_traffic` alike).
            // An argument's parts are read at its call, a barrier
            // (`operands::bundle_callers`).
            if matches!(inst, Inst::Phi { .. } | Inst::AggParts { .. })
                || super::emit_common::is_dead_pure_counts(func, inst, idx, &alloc.use_counts)
            {
                continue;
            }
            super::operands::for_each_operand(inst, |op| {
                if op == NO_VALUE || op as usize >= n || !spilled(op) {
                    return;
                }
                let o = op as usize;
                if seen[o] != run_id {
                    seen[o] = run_id;
                    first[o] = idx;
                    count[o] = 0;
                    touched.push(op);
                }
                count[o] += 1;
                last[o] = idx;
            });
        }
    }
    close_run(&mut out, &mut touched, &count, &first, &last, func, alloc);
    out
}

/// Emit a `Run` for every value of the run being closed that carries at
/// least two uses, and clear the run's bookkeeping.
fn close_run(
    out: &mut Vec<Run>,
    touched: &mut Vec<ValueId>,
    count: &[u32],
    first: &[ValueId],
    last: &[ValueId],
    func: &FunctionSsa,
    alloc: &Allocation,
) {
    for &v in touched.iter() {
        let o = v as usize;
        if count[o] < 2 {
            continue;
        }
        out.push(Run {
            src: v,
            is_fp: alloc.is_fp_value(&func.insts[o], v),
            first: first[o],
            last: last[o],
        });
    }
    touched.clear();
}

/// What takes `src`'s range past a split: the constant again, whose
/// register file follows its own readers, or a copy in `src`'s file.
fn split_inst(func: &FunctionSsa, src: ValueId, is_fp: bool) -> Inst {
    match func.insts[src as usize] {
        Inst::Imm(k) => Inst::Imm(k),
        _ => Inst::Copy { value: src, is_fp },
    }
}

/// Insert one `Inst::Copy` per run ahead of the run's first use and
/// point the run's uses at it. [`super::tape::insert`] carries the
/// renumbering the copies force.
fn apply(func: &mut FunctionSsa, runs: &[Run]) -> Undo {
    // Runs by insertion point, so the copies of one point go in in a
    // fixed order and the output does not depend on plan order.
    let mut order: Vec<u32> = (0..runs.len() as u32).collect();
    order.sort_by_key(|&k| (runs[k as usize].first, k));
    let ins: Vec<Insertion> = order
        .iter()
        .map(|&k| {
            let r = &runs[k as usize];
            Insertion {
                at: At::Before(r.first),
                inst: split_inst(func, r.src, r.is_fp),
                is_f32: func.is_f32(r.src),
                copy_of: None,
            }
        })
        .collect();
    let (rewrite, undo) = super::tape::insert_undoable(func, &ins);
    let mut copy_id: Vec<ValueId> = vec![NO_VALUE; runs.len()];
    for (pos, &k) in order.iter().enumerate() {
        copy_id[k as usize] = rewrite.ids[pos];
    }
    // Point each run's uses at its copy. The window opens after the
    // copy, so the copy keeps reading the original value even when a
    // later run of the same value shares the block. A run visits its
    // value's readers in the window, not every instruction there.
    let sources: alloc::collections::BTreeSet<ValueId> =
        runs.iter().map(|r| rewrite.remap[r.src as usize]).collect();
    let mut readers: alloc::collections::BTreeMap<ValueId, Vec<ValueId>> = Default::default();
    for (i, inst) in func.insts.iter().enumerate() {
        // An argument's parts are read at its call, which no run holds
        // (`operands::bundle_callers`).
        if matches!(inst, Inst::Phi { .. } | Inst::AggParts { .. }) {
            continue;
        }
        inst.for_each_operand(|op| {
            if sources.contains(&op) {
                readers.entry(op).or_default().push(i as ValueId);
            }
        });
    }
    for (k, r) in runs.iter().enumerate() {
        let new_src = rewrite.remap[r.src as usize];
        let (from, to) = (copy_id[k] + 1, rewrite.remap[r.last as usize]);
        let at = readers.get(&new_src).map_or(&[][..], |v| &v[..]);
        let start = at.partition_point(|&i| i < from);
        for &i in at[start..].iter().take_while(|&&i| i <= to) {
            func.insts[i as usize].for_each_operand_mut(|op| {
                if *op == new_src {
                    *op = copy_id[k];
                }
            });
        }
    }
    undo
}

/// A spilled value read between its definition and the first barrier
/// after it in its block, or the block's end. The definition's register
/// keeps the value through those reads, and a copy ahead of the barrier,
/// or of the block's last instruction, takes the rest of its range, so the
/// slot's store moves there: a parameter is read from its argument
/// register until the first call.
struct Head {
    src: ValueId,
    is_fp: bool,
    /// The instruction the copy goes ahead of, whose reads stay with
    /// `src`.
    at: ValueId,
}

/// The heads worth splitting: a spilled value with a read in its head and
/// one past it. A phi is placed by the moves on its incoming edges, so it
/// has no head of its own.
fn plan_heads(func: &FunctionSsa, alloc: &Allocation) -> Vec<Head> {
    let n = func.insts.len();
    let mut out: Vec<Head> = Vec::new();
    if alloc.spill_count == 0 {
        return out;
    }
    let spilled =
        |v: ValueId| -> bool { matches!(alloc.places.get(v as usize), Some(Place::Spill(_))) };
    let mut reads: Vec<u32> = vec![0; n];
    let mut is_open: Vec<bool> = vec![false; n];
    let mut open: Vec<ValueId> = Vec::new();
    for (b, block) in func.blocks.iter().enumerate() {
        let end = super::licm::insert_point(func, b as BlockId);
        for idx in block.inst_range.clone() {
            let inst = &func.insts[idx as usize];
            if matches!(inst, Inst::Phi { .. })
                || super::emit_common::is_dead_pure_counts(func, inst, idx, &alloc.use_counts)
            {
                continue;
            }
            // A read past the block's copy point is the copy's.
            let counted = end.is_none_or(|e| idx <= e);
            super::operands::for_each_operand(inst, |op| {
                if counted && (op as usize) < n && is_open[op as usize] {
                    reads[op as usize] += 1;
                }
            });
            if is_barrier(inst) {
                close_heads(
                    func,
                    alloc,
                    &mut open,
                    &mut is_open,
                    &mut reads,
                    Some(idx),
                    &mut out,
                );
            }
            if spilled(idx) {
                is_open[idx as usize] = true;
                open.push(idx);
            }
        }
        close_heads(
            func,
            alloc,
            &mut open,
            &mut is_open,
            &mut reads,
            end,
            &mut out,
        );
    }
    out
}

/// Close the open heads at `at`: a head with a read up to `at` and one
/// past it is split there.
fn close_heads(
    func: &FunctionSsa,
    alloc: &Allocation,
    open: &mut Vec<ValueId>,
    is_open: &mut [bool],
    reads: &mut [u32],
    at: Option<ValueId>,
    out: &mut Vec<Head>,
) {
    for &v in open.iter() {
        let r = reads[v as usize];
        if let Some(at) = at.filter(|&at| v < at)
            && r > 0
            && alloc.use_counts.get(v as usize).is_some_and(|&u| u > r)
        {
            out.push(Head {
                src: v,
                is_fp: alloc.is_fp_value(&func.insts[v as usize], v),
                at,
            });
        }
        reads[v as usize] = 0;
        is_open[v as usize] = false;
    }
    open.clear();
}

/// Insert each head's copy ahead of its barrier and point every read of
/// the value past the head at it.
fn apply_heads(func: &mut FunctionSsa, heads: &[Head]) -> Undo {
    let ins: Vec<Insertion> = heads
        .iter()
        .map(|h| Insertion {
            at: At::Before(h.at),
            inst: split_inst(func, h.src, h.is_fp),
            is_f32: func.is_f32(h.src),
            copy_of: None,
        })
        .collect();
    let (rewrite, undo) = super::tape::insert_undoable(func, &ins);
    let n = func.insts.len();
    // Per value: its copy, and the last instruction of its head.
    let mut copy: Vec<ValueId> = vec![NO_VALUE; n];
    let mut head_end: Vec<ValueId> = vec![0; n];
    for (k, h) in heads.iter().enumerate() {
        let src = rewrite.remap[h.src as usize] as usize;
        copy[src] = rewrite.ids[k];
        head_end[src] = rewrite.remap[h.at as usize];
    }
    let outside = |i: usize, op: ValueId| -> bool {
        let o = op as usize;
        o < n && copy[o] != NO_VALUE && !(o < i && i as ValueId <= head_end[o])
    };
    for (i, inst) in func.insts.iter_mut().enumerate() {
        inst.for_each_operand_mut(|op| {
            if outside(i, *op) {
                *op = copy[*op as usize];
            }
        });
    }
    for block in func.blocks.iter_mut() {
        let redirect = |op: &mut ValueId| {
            if (*op as usize) < n && copy[*op as usize] != NO_VALUE {
                *op = copy[*op as usize];
            }
        };
        block.terminator.for_each_operand_mut(redirect);
    }
    undo
}

/// Loop-weighted count of the memory traffic and copies placement forces
/// the emit to issue, in the units of LICM's hoist profits and saves
/// (`placement_cost` in [`super::licm`]): one per spilled definition, one
/// per operand reference naming a spilled value, one per inserted copy,
/// and one per store and load of a register saved around a call or a
/// loop. Charging the copies is what keeps a split that only renames a
/// value the second allocation would have given a register anyway from
/// looking free.
pub(super) fn spill_traffic(func: &FunctionSsa, alloc: &Allocation) -> u64 {
    (spill_traffic_by_block(func, alloc).into_iter()).fold(0, u64::saturating_add)
}

/// [`spill_traffic`] per block.
pub(super) fn spill_traffic_by_block(func: &FunctionSsa, alloc: &Allocation) -> Vec<u64> {
    let weights = &alloc.block_weights;
    debug_assert_eq!(
        weights.len(),
        func.blocks.len(),
        "an allocation of other blocks"
    );
    let spilled = |v: ValueId| -> bool {
        v != NO_VALUE && matches!(alloc.places.get(v as usize), Some(Place::Spill(_)))
    };
    let mut out = vec![0u64; func.blocks.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        let wb = weights[b];
        let total = &mut out[b];
        for idx in block.inst_range.clone() {
            let inst = &func.insts[idx as usize];
            if super::emit_common::is_dead_pure_counts(func, inst, idx, &alloc.use_counts) {
                continue;
            }
            // A copy is one instruction -- a reload, a register move, or a
            // store of the register it reads -- and two from a slot to a
            // slot; its operand is not charged again.
            if let Inst::Copy { value, .. } = *inst {
                let both = spilled(idx) && spilled(value);
                *total = total.saturating_add(wb * (1 + u64::from(both)));
                continue;
            }
            if spilled(idx) {
                *total = total.saturating_add(wb);
            }
            if let Ok(i) = alloc
                .call_saves
                .binary_search_by_key(&idx, |&(site, _)| site)
            {
                let saves = &alloc.call_saves[i].1;
                let moved = saves.len() + saves.iter().filter(|s| !s.stored).count();
                *total = total.saturating_add(wb.saturating_mul(moved as u64));
            }
            super::operands::for_each_operand(inst, |op| {
                if spilled(op) {
                    *total = total.saturating_add(wb);
                }
            });
        }
        block.terminator.for_each_operand(|op| {
            if spilled(op) {
                *total = total.saturating_add(wb);
            }
        });
        // The stores and loads of the registers saved around regions.
        let saves = &alloc.loop_saves;
        let b = b as BlockId;
        let moved = saves.stores_at(b).len()
            + saves.stores_at_start_of(b).len()
            + saves.loads_at_start_of(b).len()
            + saves.loads_at_end_of(b).len();
        *total = total.saturating_add(wb.saturating_mul(moved as u64));
    }
    out
}

/// Allocate `func`, then retry with the spilled values' call-free runs
/// split out. Returns whichever allocation carries less loop-weighted
/// spill traffic, leaving `func` matching the returned allocation.
pub(crate) fn allocate_split(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
) -> Allocation {
    let base = super::reg_alloc::allocate_in(func, cx);
    allocate_split_with(func, cx, base)
}

/// [`allocate_split`] over an allocation of `func` the caller already
/// has, so a pass that allocated to measure its own decision does not
/// pay for a repeat.
pub(super) fn allocate_split_with(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
    base: Allocation,
) -> Allocation {
    let base = split_heads(func, cx, base);
    let runs = plan(func, &base);
    if runs.is_empty() {
        return base;
    }
    let base_traffic = spill_traffic(func, &base);
    let undo = apply(func, &runs);
    let alt = super::reg_alloc::allocate_in(func, cx);
    if spill_traffic(func, &alt) < base_traffic {
        return alt;
    }
    undo.restore(func);
    base
}

/// Split the heads of [`plan_heads`] when the spill traffic drops.
fn split_heads(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
    base: Allocation,
) -> Allocation {
    let heads = plan_heads(func, &base);
    if heads.is_empty() {
        return base;
    }
    let base_traffic = spill_traffic(func, &base);
    let undo = apply_heads(func, &heads);
    let alt = super::reg_alloc::allocate_in(func, cx);
    if spill_traffic(func, &alt) < base_traffic {
        return alt;
    }
    undo.restore(func);
    base
}

#[cfg(test)]
mod tests {
    use super::super::reg_alloc::{RegBanks, with_pool_size_override};
    use super::*;
    use crate::badc_codegen::ir::CallOperands;
    use crate::badc_codegen::ir::{Block, LoadKind, StoreKind, Terminator};

    fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        let n = insts.len();
        FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: vec![false; n].into(),
            insts: insts.into(),
            blocks: blocks.into(),
            ..Default::default()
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

    fn load() -> Inst {
        Inst::LoadLocal {
            disp: 0,
            off: 2,
            kind: LoadKind::I64,
            volatile: false,
        }
    }

    fn store_of(value: ValueId) -> Inst {
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        }
    }

    fn call_of(args: Vec<ValueId>) -> Inst {
        Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args,
                fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                ..Default::default()
            }
            .into(),
        }
    }

    /// An allocation that places `v0` in a spill slot and everything
    /// else in one register, which is all `plan` reads.
    fn alloc_spilling_v0(n: usize) -> Allocation {
        let mut places = vec![Place::IntReg(0); n];
        places[0] = Place::Spill(0);
        Allocation {
            places,
            spill_count: 1,
            gpr_used: Vec::new(),
            fp_used: Vec::new(),
            fp_scratch: RegBanks::for_target(Target::host()).fp_scratch,
            use_counts: vec![1; n],
            block_weights: Vec::new(),
            last_use: vec![0; n],
            selection: crate::badc_codegen::ssa::selection::SelectionPlan::unfolded(n),
            folded: crate::badc_codegen::ssa::reg_alloc::FoldedOperands {
                imm_store: vec![false; n],
                ..Default::default()
            },
            fp_const: vec![false; n],
            implicit_live: Vec::new(),
            hints: vec![None; n],
            emit_only: core::cell::OnceCell::new(),
            high_clear: Vec::new().into(),
            merge_at: Default::default(),
            wide: vec![crate::badc_codegen::ssa::reg_alloc::VecWidth::Scalar; n],
            asm_preserve: (u32::MAX, u32::MAX),
            call_saves: Vec::new(),
            loop_saves: Default::default(),
            sve: Default::default(),
            scratch_sites: None,
        }
    }

    fn copies(func: &FunctionSsa) -> Vec<ValueId> {
        func.insts
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i, Inst::Copy { .. }))
            .map(|(i, _)| i as ValueId)
            .collect()
    }

    #[test]
    fn two_uses_of_a_spilled_value_plan_one_run() {
        let f = func_with(
            vec![load(), store_of(0), store_of(0)],
            vec![block(0..3, Terminator::Return(None))],
        );
        let runs = plan(&f, &alloc_spilling_v0(3));
        assert_eq!(runs.len(), 1);
        assert_eq!((runs[0].src, runs[0].first, runs[0].last), (0, 1, 2));
        assert!(!runs[0].is_fp);
    }

    /// A read by an instruction no emitter lowers is no use: with the sum
    /// unread, one read remains and no run is planned.
    #[test]
    fn a_skipped_instruction_reads_nothing() {
        let sum = Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Add,
            lhs: 0,
            rhs: 0,
        };
        let f = func_with(
            vec![load(), store_of(0), sum],
            vec![block(0..3, Terminator::Return(None))],
        );
        let mut alloc = alloc_spilling_v0(3);
        assert_eq!(plan(&f, &alloc).len(), 1);
        alloc.use_counts[2] = 0;
        assert!(plan(&f, &alloc).is_empty());
    }

    #[test]
    fn a_single_use_plans_no_run() {
        let f = func_with(
            vec![load(), store_of(0)],
            vec![block(0..2, Terminator::Return(None))],
        );
        assert!(plan(&f, &alloc_spilling_v0(2)).is_empty());
    }

    #[test]
    fn a_value_in_a_register_plans_no_run() {
        let f = func_with(
            vec![load(), store_of(0), store_of(0)],
            vec![block(0..3, Terminator::Return(None))],
        );
        let mut alloc = alloc_spilling_v0(3);
        alloc.places[0] = Place::IntReg(1);
        assert!(plan(&f, &alloc).is_empty());
    }

    #[test]
    fn a_call_between_two_uses_ends_the_run() {
        let f = func_with(
            vec![load(), store_of(0), call_of(Vec::new()), store_of(0)],
            vec![block(0..4, Terminator::Return(None))],
        );
        assert!(plan(&f, &alloc_spilling_v0(4)).is_empty());
    }

    /// Inline asm assigns its own registers to its operands, so it ends
    /// a run and its operands never join one.
    #[test]
    fn inline_asm_ends_the_run_and_keeps_its_operands() {
        let asm = Inst::InlineAsm {
            asm: alloc::boxed::Box::new(crate::badc_codegen::ir::AsmBlock {
                template: Vec::new(),
                operands: Vec::new(),
                clobber_regs: 0,
                clobber_fp_regs: 0,
                late_clobbers: (0, 0),
                clobber_memory: false,
                basic: false,
                volatile: true,
            }),
            args: alloc::vec![0],
        };
        let f = func_with(
            vec![load(), store_of(0), asm, store_of(0), store_of(0)],
            vec![block(0..5, Terminator::Return(None))],
        );
        let runs = plan(&f, &alloc_spilling_v0(5));
        assert_eq!(runs.len(), 1);
        assert_eq!((runs[0].first, runs[0].last), (3, 4));
        let mut f2 = f.clone();
        apply(&mut f2, &runs);
        let asm_args = f2
            .insts
            .iter()
            .find_map(|i| match i {
                Inst::InlineAsm { args, .. } => Some(args.clone()),
                _ => None,
            })
            .expect("asm survives");
        assert_eq!(asm_args, alloc::vec![0], "asm operand keeps naming v0");
    }

    /// The next block on the tape joins the run when this block is its
    /// only predecessor, and does not when it is reachable elsewhere.
    #[test]
    fn a_run_reaches_into_a_single_predecessor_block() {
        let insts = vec![load(), store_of(0), store_of(0)];
        let chained = func_with(
            insts.clone(),
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(2..3, Terminator::Return(None)),
            ],
        );
        let runs = plan(&chained, &alloc_spilling_v0(3));
        assert_eq!(runs.len(), 1);
        assert_eq!((runs[0].first, runs[0].last), (1, 2));

        let joined = func_with(
            insts,
            vec![
                block(
                    0..2,
                    Terminator::Bz {
                        cond: 0,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(2..3, Terminator::Return(None)),
                block(3..3, Terminator::Jmp(1)),
            ],
        );
        assert!(
            plan(&joined, &alloc_spilling_v0(3)).is_empty(),
            "a block with two predecessors does not join the run"
        );
    }

    /// A spilled constant's run reads the constant again rather than a copy,
    /// so an FP reader of the run reads an `Imm`, a bit pattern.
    #[test]
    fn a_constant_run_reads_the_constant_again() {
        let div = Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Fdiv,
            lhs: 0,
            rhs: 0,
        };
        let mut f = func_with(
            vec![Inst::Imm(0), div, store_of(0), store_of(1)],
            vec![block(0..4, Terminator::Return(None))],
        );
        let runs = plan(&f, &alloc_spilling_v0(4));
        assert_eq!(runs.len(), 1);
        apply(&mut f, &runs);
        assert!(copies(&f).is_empty());
        assert!(matches!(f.insts[1], Inst::Imm(0)));
        assert!(matches!(f.insts[2], Inst::Binop { lhs: 1, rhs: 1, .. }));
    }

    /// A phi operand is a use on the edge, not at the phi, so a run that
    /// reaches over a phi must leave its incoming list alone.
    #[test]
    fn phi_operands_inside_the_window_are_not_rewritten() {
        let phi = Inst::Phi {
            incoming: alloc::vec![(0, 0)],
            kind: LoadKind::I64,
        };
        let mut f = func_with(
            vec![load(), store_of(0), phi, store_of(0)],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(2..4, Terminator::Return(None)),
            ],
        );
        let runs = plan(&f, &alloc_spilling_v0(4));
        assert_eq!(runs.len(), 1);
        apply(&mut f, &runs);
        let cp = copies(&f);
        assert_eq!(cp.len(), 1);
        let (phi_in, last_store) = f.insts.iter().fold((None, None), |(p, s), i| match i {
            Inst::Phi { incoming, .. } => (Some(incoming.clone()), s),
            Inst::StoreLocal { value, .. } => (p, Some(*value)),
            _ => (p, s),
        });
        assert_eq!(phi_in.expect("phi survives")[0].1, 0, "edge use keeps v0");
        assert_eq!(last_store, Some(cp[0]), "the in-block use takes the copy");
    }

    fn parts_of(parts: Vec<ValueId>) -> Inst {
        Inst::AggParts {
            desc: 0,
            parts,
            fp_mask: 0,
        }
    }

    /// An `AggParts` part is read at its call, which the call's `parts`
    /// names, so two reads of a spilled value by one `AggParts` plan no run:
    /// a copy there would end its range before the call moves the part.
    #[test]
    fn an_aggregate_part_is_no_use_ahead_of_its_call() {
        let f = func_with(
            vec![load(), parts_of(vec![0, 0]), store_of(0), store_of(0)],
            vec![block(0..4, Terminator::Return(None))],
        );
        let runs = plan(&f, &alloc_spilling_v0(4));
        assert_eq!(runs.len(), 1);
        assert_eq!((runs[0].first, runs[0].last), (2, 3));
    }

    /// An `AggParts` inside a run's window keeps reading the value its
    /// call names; the run's other uses take the copy.
    #[test]
    fn an_aggregate_part_inside_the_window_is_not_rewritten() {
        let mut f = func_with(
            vec![load(), store_of(0), parts_of(vec![0]), store_of(0)],
            vec![block(0..4, Terminator::Return(None))],
        );
        let runs = plan(&f, &alloc_spilling_v0(4));
        assert_eq!(runs.len(), 1);
        apply(&mut f, &runs);
        let cp = copies(&f);
        assert_eq!(cp.len(), 1);
        for inst in &f.insts {
            match inst {
                Inst::AggParts { parts, .. } => assert_eq!(parts, &[0], "the part keeps v0"),
                Inst::StoreLocal { value, .. } => assert_eq!(*value, cp[0]),
                _ => {}
            }
        }
    }

    /// The rewrite keeps the tape's order and every block's extent, so
    /// the leading phi run of a block stays leading.
    #[test]
    fn the_rewrite_keeps_block_extents_and_phi_position() {
        let phi = Inst::Phi {
            incoming: alloc::vec![(0, 1)],
            kind: LoadKind::I64,
        };
        let mut f = func_with(
            vec![load(), store_of(0), store_of(0), phi, store_of(3)],
            vec![
                block(0..3, Terminator::Jmp(1)),
                block(3..5, Terminator::Return(None)),
            ],
        );
        let runs = plan(&f, &alloc_spilling_v0(5));
        assert_eq!(runs.len(), 1);
        apply(&mut f, &runs);
        assert_eq!(f.insts.len(), 6);
        assert_eq!(f.blocks[0].inst_range, 0..4);
        assert_eq!(f.blocks[1].inst_range, 4..6);
        assert!(matches!(f.insts[4], Inst::Phi { .. }));
    }

    /// A run that does not pay leaves the function exactly as it was.
    #[test]
    fn a_rejected_split_restores_the_function() {
        let f = func_with(
            vec![load(), store_of(0), store_of(0)],
            vec![block(0..3, Terminator::Return(None))],
        );
        let mut split = f.clone();
        let runs = plan(&f, &alloc_spilling_v0(3));
        let undo = apply(&mut split, &runs);
        assert_eq!(split.insts.len(), 4);
        undo.restore(&mut split);
        assert_eq!(split.insts.len(), f.insts.len());
        assert_eq!(split.blocks[0].inst_range, f.blocks[0].inst_range);
        assert_eq!(
            alloc::format!("{:?}", split.insts),
            alloc::format!("{:?}", f.insts)
        );
    }

    /// The traffic metric charges a copy once whichever bank its operand
    /// sits in, so a split that only renames a register value cannot look
    /// free.
    #[test]
    fn the_traffic_metric_charges_every_copy() {
        let mut f = func_with(
            vec![load(), store_of(0), store_of(0)],
            vec![block(0..3, Terminator::Return(None))],
        );
        let mut base = alloc_spilling_v0(3);
        base.block_weights = super::super::reg_alloc::block_weights(&f);
        assert_eq!(spill_traffic(&f, &base), 3, "def plus two reloads");
        let runs = plan(&f, &base);
        apply(&mut f, &runs);
        let mut alt = alloc_spilling_v0(4);
        alt.places[0] = Place::Spill(0);
        alt.places[1] = Place::IntReg(1);
        alt.block_weights = super::super::reg_alloc::block_weights(&f);
        assert_eq!(spill_traffic(&f, &alt), 2, "def plus the copy");
    }
    /// A copy between a comparison and the branch it feeds writes no
    /// host flags, so the fusion the allocator recognized survives one
    /// landing in that window.
    #[test]
    fn a_copy_in_the_branch_window_keeps_the_fusion() {
        let cmp = Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Eq,
            lhs: 1,
            rhs: 1,
        };
        let f = func_with(
            vec![
                load(),
                load(),
                cmp,
                Inst::Copy {
                    value: 0,
                    is_fp: false,
                },
                store_of(3),
            ],
            vec![
                block(
                    0..5,
                    Terminator::Bz {
                        cond: 2,
                        target: 1,
                        fall_through: 2,
                    },
                ),
                block(5..5, Terminator::Return(None)),
                block(5..5, Terminator::Return(None)),
            ],
        );
        let alloc = super::super::reg_alloc::allocate(&f, Target::host(), FixedRegs::NONE);
        assert!(alloc.selection.branch_fused[2], "the compare still fuses");
    }

    /// Six values live across one call, so none may hold a caller-saved
    /// register for its whole range. The call-free stretch that follows
    /// reads the first four three times each and drops them, then holds
    /// the caller-saved bank with four values that cross no call, then
    /// reads the last two three times each. Under a bank smaller than
    /// six the last two spill, and their reuse -- the run the split
    /// targets -- falls where only the callee-saved bank is free.
    fn crossing_call_then_reuse() -> FunctionSsa {
        let mut insts: Vec<Inst> = Vec::new();
        for k in 0..6 {
            insts.push(Inst::LoadLocal {
                disp: 0,
                off: 2 + k,
                kind: LoadKind::I64,
                volatile: false,
            });
        }
        insts.push(call_of(Vec::new()));
        for v in 0..4 {
            for _ in 0..3 {
                insts.push(store_of(v));
            }
        }
        let w0 = insts.len() as ValueId;
        for k in 0..4 {
            insts.push(Inst::LoadLocal {
                disp: 0,
                off: 20 + k,
                kind: LoadKind::I64,
                volatile: false,
            });
        }
        for v in 4..6 {
            for _ in 0..3 {
                insts.push(store_of(v));
            }
        }
        // Read more often than the runs above, so the colorer places
        // them first and the copies meet a full caller-saved bank.
        for k in 0..4 {
            for _ in 0..4 {
                insts.push(store_of(w0 + k as ValueId));
            }
        }
        let n = insts.len() as u32;
        func_with(insts, vec![block(0..n, Terminator::Return(None))])
    }

    fn split_once(cap: usize) -> (FunctionSsa, Allocation) {
        with_pool_size_override(cap, cap, || {
            let mut f = crossing_call_then_reuse();
            let a = allocate_split(
                &mut f,
                super::super::selection::Context::conservative(Target::host(), FixedRegs::NONE),
            );
            (f, a)
        })
    }

    #[test]
    fn a_value_spilled_by_a_call_crossing_gets_its_reuse_split() {
        assert!(
            (1..=6).any(|cap| !copies(&split_once(cap).0).is_empty()),
            "the reuse stretch is split out"
        );
    }

    /// No split range spans a call, so a copy never needs a
    /// callee-saved home for a reason the allocator cannot see.
    #[test]
    fn no_split_range_spans_a_call() {
        for cap in 1..=6 {
            let (f, _) = split_once(cap);
            let live = super::super::liveness::Liveness::compute(&f);
            for c in copies(&f) {
                for (i, inst) in f.insts.iter().enumerate() {
                    assert!(
                        !is_barrier(inst) || !live.live_after(&f, c, i as ValueId),
                        "copy v{c} is live across the barrier at v{i}"
                    );
                }
            }
        }
    }

    /// A copy the emit lowers writes its register, so a callee-saved
    /// color must reach the prologue's save list.
    #[test]
    fn a_callee_saved_split_copy_reaches_the_prologue_save_list() {
        let banks = RegBanks::for_target(Target::host());
        let mut checked = 0usize;
        for cap in 1..=6 {
            let (f, alloc) = split_once(cap);
            for c in copies(&f) {
                match alloc.places[c as usize] {
                    Place::IntReg(r) if banks.callee_gprs.contains(&r) => {
                        assert!(
                            alloc.gpr_used.contains(&r),
                            "callee-saved copy reg {r} saved"
                        );
                        checked += 1;
                    }
                    Place::FpReg(r) if banks.callee_fprs.contains(&r) => {
                        assert!(
                            alloc.fp_used.contains(&r),
                            "callee-saved copy reg {r} saved"
                        );
                        checked += 1;
                    }
                    _ => {}
                }
            }
        }
        assert!(checked > 0, "a copy landed in a callee-saved register");
    }

    /// Spill slots are shared by lifetime, so two values that are ever
    /// simultaneously live must never land on one slot -- the split's
    /// new values included.
    #[test]
    fn split_values_never_share_a_slot_with_an_interfering_value() {
        for cap in 1..=6 {
            let (f, alloc) = split_once(cap);
            let live = super::super::liveness::Liveness::compute(&f);
            let by_slot: Vec<(u32, ValueId)> = alloc
                .places
                .iter()
                .enumerate()
                .filter_map(|(v, p)| p.spill_slot().map(|s| (s, v as ValueId)))
                .collect();
            for (i, &(sa, a)) in by_slot.iter().enumerate() {
                for &(sb, b) in &by_slot[i + 1..] {
                    if sa != sb {
                        continue;
                    }
                    assert!(
                        !live.interfere(&f, a, b),
                        "v{a} and v{b} share slot {sa} while both live"
                    );
                }
            }
        }
    }

    /// A run that reaches into a chained block still ends at a call, so
    /// no split range spans one.
    #[test]
    fn a_call_in_a_chained_block_ends_the_run() {
        let f = func_with(
            vec![load(), store_of(0), call_of(Vec::new()), store_of(0)],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(2..4, Terminator::Return(None)),
            ],
        );
        assert!(plan(&f, &alloc_spilling_v0(4)).is_empty());
    }

    /// A spilled value read ahead of a call and past it keeps its
    /// definition's register through the call's own reads; a copy ahead of
    /// the call takes the later read.
    #[test]
    fn a_spilled_value_read_before_a_call_splits_its_head() {
        let mut f = func_with(
            vec![load(), store_of(0), call_of(alloc::vec![0]), store_of(0)],
            vec![block(0..4, Terminator::Return(None))],
        );
        let mut a = alloc_spilling_v0(4);
        a.use_counts[0] = 3;
        let heads = plan_heads(&f, &a);
        assert_eq!(heads.len(), 1);
        assert_eq!((heads[0].src, heads[0].at), (0, 2));
        apply_heads(&mut f, &heads);
        let c = copies(&f);
        assert_eq!(c, alloc::vec![2], "the copy goes ahead of the call");
        let reads = |i: usize| {
            let mut ops = Vec::new();
            f.insts[i].for_each_operand(|o| ops.push(o));
            ops
        };
        assert_eq!(reads(1), alloc::vec![0], "the head read keeps the value");
        assert_eq!(reads(3), alloc::vec![0], "the call reads the value");
        assert_eq!(reads(4), alloc::vec![2], "the later read takes the copy");
    }

    /// With no barrier in its block, the head ends ahead of the block's last
    /// instruction, and the block's successor reads the copy.
    #[test]
    fn a_head_with_no_barrier_ends_at_its_block() {
        let mut f = func_with(
            vec![load(), store_of(0), store_of(0), store_of(0)],
            vec![
                block(0..3, Terminator::Jmp(1)),
                block(3..4, Terminator::Return(None)),
            ],
        );
        let mut a = alloc_spilling_v0(4);
        a.use_counts[0] = 3;
        let heads = plan_heads(&f, &a);
        assert_eq!(heads.len(), 1);
        assert_eq!((heads[0].src, heads[0].at), (0, 2));
        apply_heads(&mut f, &heads);
        assert_eq!(copies(&f), alloc::vec![2]);
        let mut last = Vec::new();
        f.insts[4].for_each_operand(|o| last.push(o));
        assert_eq!(last, alloc::vec![2]);
    }

    /// A value read only past its head, or only in it, has nothing to split.
    #[test]
    fn a_head_needs_a_read_on_both_sides() {
        let f = func_with(
            vec![load(), call_of(Vec::new()), store_of(0)],
            vec![block(0..3, Terminator::Return(None))],
        );
        assert!(plan_heads(&f, &alloc_spilling_v0(3)).is_empty());
        let f = func_with(
            vec![load(), store_of(0), call_of(Vec::new())],
            vec![block(0..3, Terminator::Return(None))],
        );
        assert!(plan_heads(&f, &alloc_spilling_v0(3)).is_empty());
    }

    /// The order of an empty block and the block that starts where it does is not left to the sort.
    #[test]
    fn empty_block_tie_order_is_deterministic() {
        let f_after = func_with(
            vec![load(), store_of(0), store_of(0)],
            vec![
                block(
                    0..2,
                    Terminator::Bz {
                        cond: 0,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(2..3, Terminator::Return(None)),
                block(2..2, Terminator::Return(None)),
            ],
        );
        let f_before = func_with(
            vec![load(), store_of(0), store_of(0)],
            vec![
                block(
                    0..2,
                    Terminator::Bz {
                        cond: 0,
                        target: 1,
                        fall_through: 2,
                    },
                ),
                block(2..2, Terminator::Return(None)),
                block(2..3, Terminator::Return(None)),
            ],
        );
        assert_eq!(
            plan(&f_after, &alloc_spilling_v0(3)).len(),
            plan(&f_before, &alloc_spilling_v0(3)).len(),
        );
    }
}
