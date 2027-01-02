//! Forward a complete vector from one iteration to the next.

use super::*;

#[derive(Clone, Copy)]
pub(super) struct Carry {
    pub(super) earlier: ValueId,
    later: ValueId,
    pub(super) value: ValueId,
}

// For loads at offsets D and D + vector width, the second load of
// iteration i is the first of iteration i+1. A same-object dependence
// one vector apart is legal to vectorize but can invalidate that value.
// Require the alias guard to exclude the destination from this range.
pub(super) fn seed(
    b: &mut Builder<'_>,
    opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
    bases: &[ValueId],
) -> Option<Carry> {
    if !opts.target.is_aarch64()
        || shape.unroll != 1
        || !plan.reductions.is_empty()
        || plan.runtime_checks.is_empty()
        || plan.bytes != 16
        || !plan.ops.iter().all(|op| op.bytes == plan.bytes)
    {
        return None;
    }
    let (store, body) = plan.ops.split_last()?;
    let VecOp::Store { mem_idx: dst, .. } = store.op else {
        return None;
    };
    let is_store = |op: &VecOp| matches!(op, VecOp::Store { .. } | VecOp::CondStore { .. });
    if body.iter().any(|op| is_store(&op.op)) {
        return None;
    }
    let loads = body.iter().filter_map(|op| match op.op {
        VecOp::Load { mem_idx } => Some((op.pc, mem_idx)),
        _ => None,
    });
    // A carried vector can need a register move on the backedge. Reserve
    // it for loops with enough loads to make the trade worthwhile.
    if loads.clone().count() < 4 {
        return None;
    }
    for (earlier, i) in loads.clone() {
        if !plan.runtime_checks.contains(&(dst, i)) {
            continue;
        }
        let a = &plan.accesses[i];
        for (later, j) in loads.clone() {
            let next = &plan.accesses[j];
            if a.lane != next.lane
                || a.disp.checked_add(i64::from(plan.bytes)) != Some(next.disp)
                || a.base.canonical_key() != next.base.canonical_key()
            {
                continue;
            }
            // The vector preheader follows both the trip and alias checks.
            let initial = b.push_inst(
                Inst::Load {
                    addr: bases[i],
                    disp: 0,
                    kind: LoadKind::V128,
                    volatile: false,
                    align: a.align,
                    pc_rel: false,
                },
                false,
            );
            return Some(Carry {
                earlier,
                later,
                value: initial,
            });
        }
    }
    None
}

impl Carry {
    pub(super) fn phi(mut self, b: &mut Builder<'_>, pre: BlockId) -> Self {
        self.value = b.push_inst(
            Inst::Phi {
                incoming: vec![(pre, self.value)],
                kind: LoadKind::V128,
            },
            false,
        );
        self
    }

    pub(super) fn finish(
        self,
        b: &mut Builder<'_>,
        latch: BlockId,
        values: &BTreeMap<ValueId, ValueId>,
    ) {
        if let Inst::Phi { incoming, .. } = &mut b.func.insts[self.value as usize] {
            incoming.push((latch, values[&self.later]));
        }
    }
}
