//! Block frequencies, live extents, and costs of spilling and saving.

use super::*;
use crate::badc_codegen::ssa::{emit_common, liveness, loop_saves, mem2reg};

/// Per-loop-level use-weight multiplier. A use in a block nested `d`
/// loops deep counts `LOOP_WEIGHT^d` times so a value live in a hot
/// loop outranks one used the same number of times at function scope.
pub(super) const LOOP_WEIGHT: u64 = 10;
/// Cap on the loop depth fed to the weight exponent. Depth beyond this
/// is bounded so a pathologically nested CFG cannot overflow the u64
/// weight; the relative order of hot vs cold values is unaffected.
const LOOP_DEPTH_CAP: u32 = 6;

/// Per-block execution-frequency estimate: `LOOP_WEIGHT` raised to the
/// block's loop nesting depth, one level less for a block only an arm
/// predicted against reaches, capped at `LOOP_DEPTH_CAP`.
/// Shared by the spill-cost ordering and the split's traffic metric so
/// both rank blocks the same way.
pub(crate) fn block_weights(func: &FunctionSsa) -> Vec<u64> {
    block_weights_at(
        func,
        &crate::badc_codegen::passes::layout::loop_depths(func),
    )
}

/// [`block_weights`] over the blocks' loop depths.
pub(super) fn block_weights_at(func: &FunctionSsa, depths: &[u32]) -> Vec<u64> {
    let cold = crate::badc_codegen::passes::layout::cold_blocks(func);
    depths
        .iter()
        .zip(cold)
        .map(|(&d, cold)| {
            LOOP_WEIGHT.saturating_pow(d.saturating_sub(u32::from(cold)).min(LOOP_DEPTH_CAP))
        })
        .collect()
}

/// The scale of [`block_frequencies`]: the entry block's frequency.
pub(crate) const FREQ_ONE: u64 = 1 << 8;

/// What an instruction's size costs in [`block_frequencies`] units, beside
/// its executions: a spill, save or restore added at a site no path runs
/// often still lengthens the function.
pub(super) const STATIC_COST: u64 = FREQ_ONE / 4;

/// [`block_frequencies`] of `func` as it stands.
#[cfg(test)]
pub(crate) fn frequencies_of(func: &FunctionSsa) -> Vec<u64> {
    let depths = crate::badc_codegen::passes::layout::loop_depths(func);
    block_frequencies(func, &depths, &block_weights_at(func, &depths))
}

/// Per block, what an instruction placed there costs: its frequency and
/// its size ([`STATIC_COST`]).
pub(crate) fn cost_weights(func: &FunctionSsa, depths: &[u32], weights: &[u64]) -> Vec<u64> {
    block_frequencies(func, depths, weights)
        .into_iter()
        .map(|f| f + STATIC_COST)
        .collect()
}

/// Per-block execution-frequency estimate relative to the entry, at
/// [`FREQ_ONE`]: [`block_weights`] (a factor of `LOOP_WEIGHT` per loop level)
/// halved for each step up the dominator tree from the block to the entry
/// at which the block does not post-dominate its immediate dominator -- one
/// arm of a branch runs on part of the paths through the branch. A block
/// that reaches no exit is not halved, nor one in the loop of a dominator
/// that leaves it: the loop's iterations take that arm.
pub(crate) fn block_frequencies(func: &FunctionSsa, depths: &[u32], weights: &[u64]) -> Vec<u64> {
    use crate::badc_codegen::ir::BlockId;
    use mem2reg::{SuccGraph, dominators, post_dominators_of};
    let graph = SuccGraph::current(func);
    let leaves_loop: Vec<bool> = (0..func.blocks.len())
        .map(|b| (graph.of(b as BlockId).iter()).any(|&s| depths[s as usize] < depths[b]))
        .collect();
    let idom = dominators(func);
    let ipdom = post_dominators_of(&graph);
    let n = func.blocks.len();
    // The post-dominator forest by DFS intervals: `a` post-dominates `b`
    // when it is a proper ancestor of `b`, or when `b`'s root reaches no
    // exit (no block post-dominates it, every one is taken to).
    let parent = |b: usize| ipdom.get(b).copied().filter(|&p| (p as usize) < n);
    let mut children: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); n];
    for b in 0..n {
        if let Some(p) = parent(b) {
            children[p as usize].push(b as BlockId);
        }
    }
    let (mut enter, mut leave) = (alloc::vec![0u32; n], alloc::vec![0u32; n]);
    let mut endless = alloc::vec![false; n];
    let mut clock = 0u32;
    for root in (0..n).filter(|&b| parent(b).is_none()) {
        let open = ipdom.get(root) == Some(&BlockId::MAX);
        let mut stack: Vec<(usize, usize)> = alloc::vec![(root, 0)];
        enter[root] = clock;
        clock += 1;
        while let Some(&mut (b, ref mut next)) = stack.last_mut() {
            endless[b] = open;
            if let Some(&c) = children[b].get(*next) {
                *next += 1;
                enter[c as usize] = clock;
                clock += 1;
                stack.push((c as usize, 0));
            } else {
                leave[b] = clock;
                stack.pop();
            }
        }
    }
    let post_dominates = |a: BlockId, b: BlockId| {
        let (a, b) = (a as usize, b as usize);
        endless[b] || a != b && enter[a] < enter[b] && leave[b] <= leave[a]
    };
    // A block's halvings are its dominator's plus one for its own step to
    // it, unless that dominator is post-dominated by the block or leaves a
    // loop the block continues; filled down each dominator chain once.
    let step = |x: usize, d: usize| {
        let continues = leaves_loop[d] && depths[x] >= depths[d];
        u32::from(!post_dominates(x as BlockId, d as BlockId) && !continues)
    };
    let mut halvings: Vec<Option<u32>> = alloc::vec![None; n];
    let mut path: Vec<usize> = Vec::new();
    for b in 0..n {
        let mut x = b;
        let base = loop {
            if let Some(h) = halvings[x] {
                break h;
            }
            match idom.get(x).copied() {
                Some(d) if d as usize != x && d != BlockId::MAX && (d as usize) < n => {
                    path.push(x);
                    x = d as usize;
                }
                _ => {
                    halvings[x] = Some(0);
                    break 0;
                }
            }
        };
        let mut h = base;
        while let Some(x) = path.pop() {
            h = h.saturating_add(step(x, idom[x] as usize));
            halvings[x] = Some(h);
        }
    }
    (0..n)
        .map(|b| weights[b].saturating_mul(FREQ_ONE) >> halvings[b].unwrap_or(0).min(8))
        .collect()
}

/// What spilling each interference node costs its uses, keyed by node id
/// (the phi-congruence-class root): each use site of any class member
/// contributes its block's [`cost_weights`], the reload's executions and
/// its size. `color_graph` colors highest-weight nodes first, so the
/// coldest values are the ones that spill when a bank fills. The
/// allocator reads [`use_weights`] with the weights it shares out.
#[cfg(test)]
pub(super) fn compute_spill_weights(
    func: &FunctionSsa,
    node_of: &[ValueId],
    liveness: &liveness::Liveness,
) -> Vec<u64> {
    let depths = crate::badc_codegen::passes::layout::loop_depths(func);
    let weights = block_weights_at(func, &depths);
    use_weights(
        func,
        node_of,
        liveness,
        &cost_weights(func, &depths, &weights),
    )
}

/// Total weighted spill, call-save, loop-save, and callee-saved opening cost
/// of a coloring, used to select among competing coloring orders when spilling.
pub(super) fn coloring_cost(
    coloring: &Coloring,
    constraints: &[Option<NodeConstraints>],
    banks: &RegBanks,
    loops: Option<&loop_saves::LoopSaves<'_>>,
) -> u64 {
    let mut total: u64 = 0;
    let mut used_callee_gpr: u64 = 0;
    let mut used_callee_fpr: u64 = 0;
    for (root, c) in constraints.iter().enumerate() {
        let Some(c) = c else {
            continue;
        };
        match coloring.places[root] {
            Place::Spill(_) => {
                total = total.saturating_add(c.spill_cost);
            }
            Place::IntReg(r) => {
                if coloring.saved[root] {
                    total = total.saturating_add(c.save_cost);
                } else if banks.callee_gprs.contains(&r) {
                    used_callee_gpr |= 1u64 << r;
                }
            }
            Place::FpReg(r) => {
                if coloring.saved[root] {
                    total = total.saturating_add(c.save_cost);
                } else if banks.callee_fprs.contains(&r) {
                    used_callee_fpr |= 1u64 << r;
                }
            }
            Place::None => {}
        }
    }
    if let Some(info) = loops {
        for &(l, holder) in &coloring.loop_saved {
            if let Some(t) = info.save_cost(l, holder) {
                total = total.saturating_add(t);
            }
        }
    }
    let opened = u64::from(used_callee_gpr.count_ones() + used_callee_fpr.count_ones());
    total.saturating_add(opened.saturating_mul(banks.open_cost))
}

/// Per phi-class root, the execution-frequency-weighted instruction extent
/// across every block where a member of the class is live.
pub(super) fn live_extents(
    func: &FunctionSsa,
    node_of: &[ValueId],
    liveness: &liveness::Liveness,
    freqs: &[u64],
) -> Vec<u64> {
    let n = func.insts.len();
    let bl = liveness.block_liveness();
    let mut extent = vec![0u64; n];
    let mut stamp: Vec<u32> = vec![0; n];
    let mut lo: Vec<u32> = vec![0; n];
    let mut hi: Vec<u32> = vec![0; n];
    let mut touched: Vec<ValueId> = Vec::new();

    for (b, block) in func.blocks.iter().enumerate() {
        let start = block.inst_range.start;
        let end = block.inst_range.end;
        let wb = freqs[b];
        let cur_stamp = b as u32 + 1;
        touched.clear();
        let mut mark = |v: ValueId, at: u32| {
            let vi = v as usize;
            if vi >= n {
                return;
            }
            if stamp[vi] != cur_stamp {
                stamp[vi] = cur_stamp;
                lo[vi] = at;
                hi[vi] = at;
                touched.push(v);
            } else {
                if at < lo[vi] {
                    lo[vi] = at;
                }
                if at > hi[vi] {
                    hi[vi] = at;
                }
            }
        };
        let bid = b as crate::badc_codegen::ir::BlockId;
        bl.for_each_live_in(bid, |v| mark(v, start));
        bl.for_each_live_out(bid, |v| mark(v, end));
        for i in start..end {
            mark(i, i);
            if liveness.reads(i) {
                for_each_operand(&func.insts[i as usize], |op| {
                    if op != NO_VALUE {
                        mark(op, i);
                    }
                });
            }
        }
        block.terminator.for_each_operand(|op| {
            if op != NO_VALUE {
                mark(op, end);
            }
        });
        for &v in &touched {
            let vi = v as usize;
            let span = u64::from((hi[vi] - lo[vi]).max(1));
            let root = node_of[vi] as usize;
            extent[root] = extent[root].saturating_add(wb.saturating_mul(span));
        }
    }
    extent
}

/// What spilling each interference node costs its uses, by the per-block
/// weights `block_weight`.
pub(super) fn use_weights(
    func: &FunctionSsa,
    node_of: &[ValueId],
    liveness: &liveness::Liveness,
    block_weight: &[u64],
) -> Vec<u64> {
    let n = func.insts.len();
    let mut w: Vec<u64> = vec![0u64; n];
    for (b, block) in func.blocks.iter().enumerate() {
        let wb = block_weight[b];
        for i in block.inst_range.clone() {
            if !liveness.reads(i) {
                continue;
            }
            let inst = &func.insts[i as usize];
            for_each_operand(inst, |op| {
                if op != NO_VALUE && (op as usize) < n {
                    let root = node_of[op as usize] as usize;
                    w[root] = w[root].saturating_add(wb);
                }
            });
        }
        let mut bump_term = |v: ValueId| {
            if v != NO_VALUE && (v as usize) < n {
                let root = node_of[v as usize] as usize;
                w[root] = w[root].saturating_add(wb);
            }
        };
        block.terminator.for_each_operand(&mut bump_term);
    }
    w
}

/// [`use_weights`] over the uses in no loop the used value's definition
/// lies outside of. A save around a branch arm runs once per entry of the
/// arm, and a loop inside the arm runs per entry a number of times the
/// static estimate does not know, so the arm weighs its own uses alone.
pub(super) fn level_use_weights(
    func: &FunctionSsa,
    node_of: &[ValueId],
    liveness: &liveness::Liveness,
    block_weight: &[u64],
    depths: &[u32],
) -> Vec<u64> {
    let n = func.insts.len();
    let mut depth_of = vec![u32::MAX; n];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            depth_of[v as usize] = depths[b];
        }
    }
    let mut w: Vec<u64> = vec![0u64; n];
    for (b, block) in func.blocks.iter().enumerate() {
        let (wb, db) = (block_weight[b], depths[b]);
        let mut bump = |v: ValueId| {
            if v != NO_VALUE && (v as usize) < n && db <= depth_of[v as usize] {
                let root = node_of[v as usize] as usize;
                w[root] = w[root].saturating_add(wb);
            }
        };
        for i in block.inst_range.clone() {
            if liveness.reads(i) {
                for_each_operand(&func.insts[i as usize], &mut bump);
            }
        }
        block.terminator.for_each_operand(&mut bump);
    }
    w
}

/// What storing each interference node's emitted definitions to a spill
/// slot costs, by the per-block weights `block_weight`.
pub(super) fn def_weights(
    func: &FunctionSsa,
    node_of: &[ValueId],
    use_counts: &[u32],
    block_weight: &[u64],
) -> Vec<u64> {
    let mut w: Vec<u64> = vec![0u64; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if emit_common::is_dead_pure_counts(func, inst, v, use_counts) {
                continue;
            }
            if let Some(&root) = node_of.get(v as usize) {
                w[root as usize] = w[root as usize].saturating_add(block_weight[b]);
            }
        }
    }
    w
}
