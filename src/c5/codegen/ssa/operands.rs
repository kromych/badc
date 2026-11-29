//! What the lowering reads: the operand walk the allocator and the passes
//! share, and the use counts taken over it.

use alloc::vec;
use alloc::vec::Vec;

use crate::c5::ir::{FunctionSsa, Inst, NO_VALUE, ValueId};

/// Count consumers for every SSA value, then iterate to fixed point
/// so transitively-dead pure insts and phis also drop to
/// use_count == 0. A phi nothing reads keeps its incoming values
/// alive no more: its predecessor-exit moves are dropped, so its
/// reads stop counting. Phis reading only one another form cycles,
/// so the live phis grow backward from those some instruction or
/// terminator reads, and the rest die. Drives the emit pass's
/// dead-code skip, and the static DCE's address edges: both must
/// agree on which materializations lower.
pub(crate) fn compute_use_counts(func: &FunctionSsa) -> Vec<u32> {
    let n = func.insts.len();
    let mut counts = operand_reads(func);
    let decrement = |counts: &mut Vec<u32>, v: ValueId| {
        if v != NO_VALUE && (v as usize) < n && counts[v as usize] > 0 {
            counts[v as usize] -= 1;
        }
    };
    // A pure inst with zero uses is dead, and so is a phi nothing reads.
    // The pure ones die through a worklist: a death decrements its
    // operands once, and an operand reaching zero joins the list. Phi
    // deaths feed the list too, so a round follows only a round in which
    // a phi died, and a function with no phis takes none.
    let mut killed: Vec<bool> = vec![false; n];
    let phis: Vec<usize> = (0..n)
        .filter(|&i| matches!(func.insts[i], Inst::Phi { .. }))
        .collect();
    let mut dying: Vec<usize> = (0..n).filter(|&i| counts[i] == 0).collect();
    loop {
        while let Some(i) = dying.pop() {
            let inst = &func.insts[i];
            if killed[i] || counts[i] != 0 || !func.is_pure(inst) {
                continue;
            }
            killed[i] = true;
            for_each_operand(inst, |op| {
                decrement(&mut counts, op);
                if op != NO_VALUE && (op as usize) < n && counts[op as usize] == 0 {
                    dying.push(op as usize);
                }
            });
        }
        if phis.is_empty() {
            break;
        }
        // Phi liveness: a phi read by a non-phi instruction or a
        // terminator that still emits is live, and liveness flows
        // backward along the phi edges, so a phi read only by dead
        // phis dies -- a cycle of phis reading only one another dies
        // as a whole.
        let mut live: Vec<bool> = vec![false; n];
        let mut work: Vec<usize> = Vec::new();
        let seed = |live: &mut Vec<bool>, work: &mut Vec<usize>, v: ValueId| {
            if v != NO_VALUE
                && (v as usize) < n
                && !killed[v as usize]
                && matches!(func.insts[v as usize], Inst::Phi { .. })
                && !live[v as usize]
            {
                live[v as usize] = true;
                work.push(v as usize);
            }
        };
        for (i, inst) in func.insts.iter().enumerate() {
            if killed[i] || matches!(inst, Inst::Phi { .. }) {
                continue;
            }
            for_each_operand(inst, |op| seed(&mut live, &mut work, op));
        }
        for block in &func.blocks {
            block
                .terminator
                .for_each_operand(|v| seed(&mut live, &mut work, v));
        }
        while let Some(p) = work.pop() {
            let Inst::Phi { incoming, .. } = &func.insts[p] else {
                continue;
            };
            for &(_, s) in incoming {
                seed(&mut live, &mut work, s);
            }
        }
        let mut phi_died = false;
        for &i in &phis {
            let Inst::Phi { incoming, kind } = &func.insts[i] else {
                continue;
            };
            if killed[i] || live[i] {
                continue;
            }
            killed[i] = true;
            phi_died = true;
            // Decrement the incomes whose edge move read a place;
            // `drop_unread_incomes` removes the no-place ones.
            for &(_, s) in incoming {
                if !super::emit_common::phi_income_reads_no_place(func, *kind, s) {
                    decrement(&mut counts, s);
                    if s != NO_VALUE && (s as usize) < n && counts[s as usize] == 0 {
                        dying.push(s as usize);
                    }
                }
            }
        }
        if !phi_died {
            break;
        }
    }
    counts
}

/// Per instruction: whether its lowering reads its operands. A dead pure
/// value ([`super::emit_common::is_dead_pure_counts`]) lowers to nothing,
/// and so does a phi nothing reads, whose predecessor-exit moves are
/// dropped, so the liveness and pressure walks skip its reads; the
/// instruction itself stays as it is, since a site that folds it reads
/// its contents.
pub(crate) fn operands_read(func: &FunctionSsa, use_counts: &[u32]) -> Vec<bool> {
    func.insts
        .iter()
        .enumerate()
        .map(|(v, inst)| {
            let dead_phi =
                matches!(inst, Inst::Phi { .. }) && use_counts.get(v).copied().unwrap_or(0) == 0;
            !dead_phi
                && !super::emit_common::is_dead_pure_counts(func, inst, v as ValueId, use_counts)
        })
        .collect()
}

/// How many times each value is read by an instruction's operands and
/// the blocks' terminators, over the walk [`for_each_operand`] defines.
pub(crate) fn operand_reads(func: &FunctionSsa) -> Vec<u32> {
    let mut counts: Vec<u32> = vec![0; func.insts.len()];
    let mut bump = |v: ValueId| {
        if let Some(c) = counts.get_mut(v as usize) {
            *c += 1;
        }
    };
    for inst in &func.insts {
        for_each_operand(inst, &mut bump);
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(&mut bump);
    }
    counts
}

/// Invoke `f` for each operand `ValueId` referenced by `inst`, for the
/// allocator's use counting.
///
/// The traversal itself is `Inst::for_each_operand`, with these deviations:
/// the `VaArg` intrinsic's second operand, a compile-time packed type
/// descriptor (`VaArgDesc`) the per-target emit reads straight off the
/// constant `Inst::Imm`, the base of an indexed access carrying it as its
/// displacement (`abs_base`), and the address an access forms PC-relative
/// (`pc_rel`). None is a runtime value, so counting one would force it
/// into a register instead of letting it stay dead.
pub(crate) fn for_each_operand(inst: &Inst, mut f: impl FnMut(ValueId)) {
    match inst {
        Inst::Intrinsic { kind, args } if *kind == crate::c5::op::Intrinsic::VaArg as i64 => {
            for (i, &a) in args.iter().enumerate() {
                if i != 1 {
                    f(a);
                }
            }
        }
        Inst::LoadIndexed {
            index,
            abs_base: true,
            ..
        } => f(*index),
        Inst::StoreIndexed {
            index,
            value,
            abs_base: true,
            ..
        } => {
            f(*index);
            f(*value);
        }
        Inst::Load { pc_rel: true, .. } => {}
        Inst::Store {
            value,
            pc_rel: true,
            ..
        } => f(*value),
        _ => inst.for_each_operand(f),
    }
}
