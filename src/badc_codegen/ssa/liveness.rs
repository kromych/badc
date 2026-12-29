//! Phi-aware block liveness and SSA value interference.
//!
//! Liveness is the standard backward dataflow over the control-flow
//! graph, with phi semantics modeled on the edges: a phi operand is
//! a use at the end of the corresponding predecessor (live-out of that
//! predecessor), and every phi result of a block is a definition at
//! that block's head -- one program point shared by all of them, since
//! one parallel copy per edge writes them together. This is the
//! lazy-copy view of out-of-SSA: the predecessor-exit move that
//! materializes a phi operand executes on the edge, so the operand is
//! live up to that edge and the result from the join onward.
//!
//! The interference query answers whether two SSA values are live at
//! the same program point. With one definition per value, two ranges
//! overlap iff one value's definition lies inside the other's live
//! range. The phi-congruence builder uses this to decide which phi
//! operands may share a register with the phi result.

use alloc::vec;
use alloc::vec::Vec;

use super::super::ir::{BlockId, FunctionSsa, Inst, LoadKind, NO_VALUE, ValueId};

/// Sentinel for a value outside the live-set universe.
const NO_RANK: u32 = u32::MAX;

/// Sentinel for a value covered by no block's `inst_range`.
const NO_BLOCK: BlockId = BlockId::MAX;

/// Ceiling on the words a dense live-set row array may occupy, 1 MiB
/// each. Every ordinary function stays far below it; past it the
/// `blocks * values / 64` area is the storage and the sweep cost alike,
/// and the per-value walk takes over.
const DENSE_WORD_BUDGET: usize = 1 << 17;

/// Group `(block, element)` pairs into one row per block. The pairs
/// arrive element-major, so the stable scatter leaves each row
/// ascending.
fn rows_by_block(nblocks: usize, pairs: &[(u32, u32)]) -> (Vec<u32>, Vec<u32>) {
    let mut off = vec![0u32; nblocks + 1];
    for &(b, _) in pairs {
        off[b as usize + 1] += 1;
    }
    for i in 0..nblocks {
        off[i + 1] += off[i];
    }
    let mut cur: Vec<u32> = off[..nblocks].to_vec();
    let mut dat = vec![0u32; pairs.len()];
    for &(b, e) in pairs {
        dat[cur[b as usize] as usize] = e;
        cur[b as usize] += 1;
    }
    (off, dat)
}

/// Counting sort of `(element, payload)` pairs into one row per
/// element, returned as CSR offsets plus the payloads.
fn rows_by_elem<T: Copy + Default>(nelems: usize, pairs: &[(u32, T)]) -> (Vec<u32>, Vec<T>) {
    let mut off = vec![0u32; nelems + 1];
    for &(e, _) in pairs {
        off[e as usize + 1] += 1;
    }
    for i in 0..nelems {
        off[i + 1] += off[i];
    }
    let mut cur: Vec<u32> = off[..nelems].to_vec();
    let mut dat = vec![T::default(); pairs.len()];
    for &(e, p) in pairs {
        dat[cur[e as usize] as usize] = p;
        cur[e as usize] += 1;
    }
    (off, dat)
}

/// A use at its block's end: a terminator, or a phi income on an edge out.
pub(crate) const AT_END: u32 = u32::MAX;

/// Per value, its uses as (block, instruction) or (block, [`AT_END`]).
pub(crate) type ValueUses = alloc::collections::BTreeMap<ValueId, Vec<(BlockId, u32)>>;

/// The uses of each value in `of` ([`ValueUses`]), and the block holding
/// each instruction.
pub(crate) fn uses_of(
    func: &FunctionSsa,
    of: &alloc::collections::BTreeSet<ValueId>,
) -> (ValueUses, Vec<BlockId>) {
    let mut def_block = vec![BlockId::MAX; func.insts.len()];
    let mut uses = ValueUses::new();
    let mut note = |v: ValueId, at: (BlockId, u32)| {
        if of.contains(&v) {
            uses.entry(v).or_default().push(at);
        }
    };
    for (b, block) in func.blocks.iter().enumerate() {
        let b = b as BlockId;
        for i in block.inst_range.clone() {
            def_block[i as usize] = b;
            match &func.insts[i as usize] {
                Inst::Phi { incoming, .. } => {
                    for &(pred, v) in incoming {
                        note(v, (pred, AT_END));
                    }
                }
                inst => inst.for_each_operand(|v| note(v, (b, i))),
            }
        }
        block.terminator.for_each_operand(|v| note(v, (b, AT_END)));
    }
    (uses, def_block)
}

/// Per block, whether a value defined in `def` with `uses` ([`uses_of`]) is
/// live into it.
pub(crate) fn value_live_in(
    preds: &crate::badc_codegen::ssa::mem2reg::Preds,
    def: BlockId,
    uses: &[(BlockId, u32)],
) -> Vec<bool> {
    let mut live = vec![false; preds.len()];
    let mut work: Vec<BlockId> = uses.iter().map(|&(b, _)| b).collect();
    while let Some(b) = work.pop() {
        if b == def || core::mem::replace(&mut live[b as usize], true) {
            continue;
        }
        work.extend_from_slice(&preds[b as usize]);
    }
    live
}

/// Least fixed point of the backward liveness equations
///
///   `live_out[b]` = `exit_seed[b]` + U `live_in[s]` for s in succ(b)
///   `live_in[b]`  = `use_seed[b]` + (`live_out[b]` minus `kill[b]`)
///
/// over an arbitrary element domain. The result is one ascending row of
/// element ids per block, so a membership query is a binary search and
/// an enumeration costs the row length.
///
/// Each element is walked back from its seed blocks until a killing
/// block stops the propagation, so the cost follows the (block, live
/// element) pairs the answer contains rather than the
/// `blocks * elements / 64` area a bit row per block sweeps whatever
/// the answer is. The area term is what grew faster than the function;
/// the walk pays a per-element and a per-solve overhead instead, so
/// [`BlockLiveness`] uses it only once the area outgrows the function.
pub(crate) struct SparseLive {
    in_off: Vec<u32>,
    in_rows: Vec<u32>,
    out_off: Vec<u32>,
    out_rows: Vec<u32>,
}

impl SparseLive {
    /// `use_seed` names blocks with an upward-exposed use, `exit_seed`
    /// blocks where the element is live on exit regardless of its
    /// successors (a phi operand consumed on the edge), and `kill` the
    /// blocks that define the element. All three are `(element, block)`
    /// pairs in any order; duplicates are ignored.
    pub(crate) fn solve(
        nelems: usize,
        nblocks: usize,
        graph: &super::mem2reg::SuccGraph,
        use_seed: &[(u32, BlockId)],
        exit_seed: &[(u32, BlockId)],
        kill: &[(u32, BlockId)],
    ) -> Self {
        let (use_off, use_dat) = rows_by_elem(nelems, use_seed);
        let (exit_off, exit_dat) = rows_by_elem(nelems, exit_seed);
        let (kill_off, kill_dat) = rows_by_elem(nelems, kill);
        // Per-block stamps: a block carries the element id it was last
        // marked for, so each (block, element) pair is recorded once
        // without clearing between elements.
        let mut in_stamp = vec![u32::MAX; nblocks];
        let mut out_stamp = vec![u32::MAX; nblocks];
        let mut kill_stamp = vec![u32::MAX; nblocks];
        let mut in_pairs: Vec<(u32, u32)> = Vec::new();
        let mut out_pairs: Vec<(u32, u32)> = Vec::new();
        let mut stack: Vec<BlockId> = Vec::new();
        for e in 0..nelems as u32 {
            for &b in &kill_dat[kill_off[e as usize] as usize..kill_off[e as usize + 1] as usize] {
                kill_stamp[b as usize] = e;
            }
            let mut mark_in = |b: BlockId, pairs: &mut Vec<(u32, u32)>, st: &mut Vec<BlockId>| {
                if in_stamp[b as usize] != e {
                    in_stamp[b as usize] = e;
                    pairs.push((b, e));
                    st.push(b);
                }
            };
            for &b in &use_dat[use_off[e as usize] as usize..use_off[e as usize + 1] as usize] {
                mark_in(b, &mut in_pairs, &mut stack);
            }
            for &b in &exit_dat[exit_off[e as usize] as usize..exit_off[e as usize + 1] as usize] {
                if out_stamp[b as usize] != e {
                    out_stamp[b as usize] = e;
                    out_pairs.push((b, e));
                    if kill_stamp[b as usize] != e {
                        mark_in(b, &mut in_pairs, &mut stack);
                    }
                }
            }
            while let Some(b) = stack.pop() {
                for &p in graph.preds_of(b) {
                    if out_stamp[p as usize] != e {
                        out_stamp[p as usize] = e;
                        out_pairs.push((p, e));
                        if kill_stamp[p as usize] != e {
                            mark_in(p, &mut in_pairs, &mut stack);
                        }
                    }
                }
            }
        }
        let (in_off, in_rows) = rows_by_block(nblocks, &in_pairs);
        let (out_off, out_rows) = rows_by_block(nblocks, &out_pairs);
        SparseLive {
            in_off,
            in_rows,
            out_off,
            out_rows,
        }
    }

    /// Elements live on entry to `b`, ascending.
    pub(crate) fn in_row(&self, b: BlockId) -> &[u32] {
        &self.in_rows[self.in_off[b as usize] as usize..self.in_off[b as usize + 1] as usize]
    }

    /// Elements live on exit from `b`, ascending.
    pub(crate) fn out_row(&self, b: BlockId) -> &[u32] {
        &self.out_rows[self.out_off[b as usize] as usize..self.out_off[b as usize + 1] as usize]
    }
}

/// Per-block live-in / live-out sets over the CFG.
///
/// The element domain is the set of values that cross a block
/// boundary: those referenced from a block other than the one defining
/// them, plus those a phi names on an incoming edge. Every other value
/// is defined and dies inside one block, so it can never appear in a
/// live-in or live-out set.
///
/// The sets are held one of two ways, chosen per function by
/// [`BlockLiveness::compute_reading`]: a bit row per block, whose area is
/// `blocks * ceil(universe / 64)` words, or one ascending row of live
/// ranks per block. The bit rows are the compact and faster form while
/// that area stays within the function's own size; past it the area is
/// what grows faster than the function, and the rows -- which hold only
/// the pairs that are live -- take over.
pub(crate) struct BlockLiveness {
    /// Value id -> universe rank, `NO_RANK` outside the universe.
    rank: Vec<u32>,
    /// Rank -> value id; ascending, so rank order is value order.
    universe: Vec<ValueId>,
    live: LiveSets,
}

enum LiveSets {
    Dense {
        words: usize,
        live_in: Vec<u64>,
        live_out: Vec<u64>,
    },
    Sparse(SparseLive),
}

/// Whether instruction `idx`'s operands count as read: `reads` from
/// [`super::operands::operands_read`], every instruction past its end.
fn reads_at(reads: &[bool], idx: ValueId) -> bool {
    reads.get(idx as usize).copied().unwrap_or(true)
}

/// `inst`'s operands that are emitted values: one whose instruction emits
/// nothing (`reads` clear for it) holds no place, so it keeps nothing live.
fn for_each_read_operand(inst: &Inst, reads: &[bool], mut f: impl FnMut(ValueId)) {
    super::operands::for_each_operand(inst, |op| {
        if reads_at(reads, op) {
            f(op);
        }
    });
}

/// A phi income whose edge move reads no place, which keeps nothing live.
fn reads_no_place(func: &FunctionSsa, kind: LoadKind, v: ValueId) -> bool {
    super::emit_common::phi_income_reads_no_place(func, kind, v)
}

impl BlockLiveness {
    /// [`Self::compute_reading`] over the reads the emitted instructions make.
    #[cfg(test)]
    pub(crate) fn compute(func: &FunctionSsa) -> Self {
        let counts = super::operands::compute_use_counts(func);
        Self::compute_reading(func, &super::operands::operands_read(func, &counts))
    }

    /// The live sets when instruction `i`'s operands are read iff
    /// `reads[i]` ([`super::operands::operands_read`]).
    pub(crate) fn compute_reading(func: &FunctionSsa, reads: &[bool]) -> Self {
        let nblocks = func.blocks.len();
        let n = func.insts.len();
        // Universe: upward-exposed operands and phi-incoming values.
        let mut crossing = vec![false; n];
        for blk in &func.blocks {
            let (start, end) = (blk.inst_range.start, blk.inst_range.end);
            for idx in start..end {
                if let Inst::Phi { incoming, kind } = &func.insts[idx as usize] {
                    if reads_at(reads, idx) {
                        for (_, v) in incoming {
                            if *v != NO_VALUE
                                && (*v as usize) < n
                                && !reads_no_place(func, *kind, *v)
                            {
                                crossing[*v as usize] = true;
                            }
                        }
                    }
                    continue;
                }
                if !reads_at(reads, idx) {
                    continue;
                }
                for_each_read_operand(&func.insts[idx as usize], reads, |v| {
                    if v != NO_VALUE && (v < start || v >= end) && (v as usize) < n {
                        crossing[v as usize] = true;
                    }
                });
            }
            let mut mark = |v: ValueId| {
                if v != NO_VALUE && (v < start || v >= end) && (v as usize) < n {
                    crossing[v as usize] = true;
                }
            };
            blk.terminator.for_each_operand(&mut mark);
        }
        let mut rank: Vec<u32> = vec![NO_RANK; n];
        let mut universe: Vec<ValueId> = Vec::new();
        for (v, &c) in crossing.iter().enumerate() {
            if c {
                rank[v] = universe.len() as u32;
                universe.push(v as ValueId);
            }
        }
        let words = universe.len().div_ceil(64).max(1);
        let graph = super::mem2reg::SuccGraph::current(func);
        // The bit rows cost their whole area whatever is live, so they
        // stay only while that area is within the budget.
        let live = if nblocks.saturating_mul(words) <= DENSE_WORD_BUDGET {
            Self::solve_dense(func, reads, &graph, &rank, words)
        } else {
            LiveSets::Sparse(Self::solve_sparse(
                func,
                reads,
                &graph,
                &rank,
                universe.len(),
            ))
        };
        Self {
            rank,
            universe,
            live,
        }
    }

    /// Backward dataflow over one bit row per block, off a postorder
    /// worklist: a block is revisited only when a successor's live-in
    /// grew, so the iteration count tracks loop depth rather than the
    /// block count.
    ///   `live_out[b] = phi_live_out[b] | U live_in[succ]`;
    ///   `live_in[b]`  = `used_set[b]` | (`live_out[b]` & ~`kill[b]`).
    fn solve_dense(
        func: &FunctionSsa,
        reads: &[bool],
        graph: &super::mem2reg::SuccGraph,
        rank: &[u32],
        words: usize,
    ) -> LiveSets {
        let nblocks = func.blocks.len();
        if nblocks == 0 {
            return LiveSets::Dense {
                words,
                live_in: Vec::new(),
                live_out: Vec::new(),
            };
        }
        let set = |bits: &mut [u64], base: usize, r: u32| {
            bits[base + (r as usize) / 64] |= 1u64 << ((r as usize) % 64);
        };
        // used_set: universe values referenced in a block but defined
        // outside it. kill: universe values defined in the block.
        // phi_live_out: per-predecessor phi-operand values that must be
        // live at that predecessor's exit.
        let mut used_set = vec![0u64; nblocks * words];
        let mut kill = vec![0u64; nblocks * words];
        let mut phi_live_out = vec![0u64; nblocks * words];
        for (b, blk) in func.blocks.iter().enumerate() {
            let base = b * words;
            let (start, end) = (blk.inst_range.start, blk.inst_range.end);
            for v in start..end {
                if let Some(&r) = rank.get(v as usize)
                    && r != NO_RANK
                {
                    set(&mut kill, base, r);
                }
            }
            let mut mark = |v: ValueId| {
                if v != NO_VALUE
                    && (v < start || v >= end)
                    && let Some(&r) = rank.get(v as usize)
                    && r != NO_RANK
                {
                    set(&mut used_set, base, r);
                }
            };
            for idx in start..end {
                if let Inst::Phi { incoming, kind } = &func.insts[idx as usize] {
                    if reads_at(reads, idx) {
                        for (pred, v) in incoming {
                            if *v != NO_VALUE
                                && !reads_no_place(func, *kind, *v)
                                && let Some(&r) = rank.get(*v as usize)
                                && r != NO_RANK
                            {
                                set(&mut phi_live_out, (*pred as usize) * words, r);
                            }
                        }
                    }
                    continue;
                }
                if reads_at(reads, idx) {
                    for_each_read_operand(&func.insts[idx as usize], reads, &mut mark);
                }
            }
            Self::for_each_exit_use(blk, &mut mark);
        }
        let mut live_in = vec![0u64; nblocks * words];
        let mut live_out = vec![0u64; nblocks * words];
        let mut scratch = vec![0u64; words];
        let mut worklist = graph.backward_worklist();
        let mut queued = vec![true; nblocks];
        while let Some(bb) = worklist.pop() {
            let b = bb as usize;
            queued[b] = false;
            let base = b * words;
            scratch.iter_mut().for_each(|w| *w = 0);
            for &s in graph.of(bb) {
                let sb = s as usize * words;
                for w in 0..words {
                    scratch[w] |= live_in[sb + w];
                }
            }
            let mut changed = false;
            for w in 0..words {
                scratch[w] |= phi_live_out[base + w];
                live_out[base + w] = scratch[w];
                let ni = used_set[base + w] | (scratch[w] & !kill[base + w]);
                if ni != live_in[base + w] {
                    live_in[base + w] = ni;
                    changed = true;
                }
            }
            if changed {
                for &p in graph.preds_of(bb) {
                    if !queued[p as usize] {
                        queued[p as usize] = true;
                        worklist.push(p);
                    }
                }
            }
        }
        LiveSets::Dense {
            words,
            live_in,
            live_out,
        }
    }

    /// The same fixed point solved per value over the seed lists the
    /// scan below collects.
    fn solve_sparse(
        func: &FunctionSsa,
        reads: &[bool],
        graph: &super::mem2reg::SuccGraph,
        rank: &[u32],
        nelems: usize,
    ) -> SparseLive {
        // Kill: the block defining each universe value. A value covered
        // by no block's `inst_range` (an instruction orphaned by branch
        // folding) has none, so nothing stops its propagation -- the
        // same answer the dense rows give, whose kill set only ever held
        // values a block covers.
        let mut kill: Vec<(u32, BlockId)> = Vec::new();
        let mut exit_seed: Vec<(u32, BlockId)> = Vec::new();
        for (b, blk) in func.blocks.iter().enumerate() {
            for v in blk.inst_range.clone() {
                if let Some(&r) = rank.get(v as usize)
                    && r != NO_RANK
                {
                    kill.push((r, b as BlockId));
                }
            }
            for idx in blk.inst_range.clone() {
                let Inst::Phi { incoming, kind } = &func.insts[idx as usize] else {
                    continue;
                };
                if !reads_at(reads, idx) {
                    continue;
                }
                for (pred, v) in incoming {
                    if *v != NO_VALUE
                        && !reads_no_place(func, *kind, *v)
                        && let Some(&r) = rank.get(*v as usize)
                        && r != NO_RANK
                    {
                        exit_seed.push((r, *pred));
                    }
                }
            }
        }
        // An upward-exposed use makes the value live-in at its block;
        // `seen` stamps dedup the uses within one block.
        let mut use_seed: Vec<(u32, BlockId)> = Vec::new();
        let mut seen: Vec<u32> = vec![u32::MAX; nelems];
        for (b, blk) in func.blocks.iter().enumerate() {
            let (start, end) = (blk.inst_range.start, blk.inst_range.end);
            let mut mark = |v: ValueId| {
                if v != NO_VALUE
                    && (v < start || v >= end)
                    && let Some(&r) = rank.get(v as usize)
                    && r != NO_RANK
                    && seen[r as usize] != b as u32
                {
                    seen[r as usize] = b as u32;
                    use_seed.push((r, b as BlockId));
                }
            };
            for idx in start..end {
                if matches!(func.insts[idx as usize], Inst::Phi { .. }) || !reads_at(reads, idx) {
                    continue;
                }
                for_each_read_operand(&func.insts[idx as usize], reads, &mut mark);
            }
            Self::for_each_exit_use(blk, &mut mark);
        }
        SparseLive::solve(
            nelems,
            func.blocks.len(),
            graph,
            &use_seed,
            &exit_seed,
            &kill,
        )
    }

    /// The value a block reads at its exit: the terminator's operand.
    fn for_each_exit_use(blk: &super::super::ir::Block, mark: impl FnMut(ValueId)) {
        blk.terminator.for_each_operand(mark);
    }

    pub(crate) fn live_in(&self, b: BlockId, v: ValueId) -> bool {
        match self.rank.get(v as usize) {
            Some(&r) if r != NO_RANK => match &self.live {
                LiveSets::Dense { words, live_in, .. } => is_set(live_in, b as usize * words, r),
                LiveSets::Sparse(s) => s.in_row(b).binary_search(&r).is_ok(),
            },
            _ => false,
        }
    }

    pub(crate) fn live_out(&self, b: BlockId, v: ValueId) -> bool {
        match self.rank.get(v as usize) {
            Some(&r) if r != NO_RANK => match &self.live {
                LiveSets::Dense {
                    words, live_out, ..
                } => is_set(live_out, b as usize * words, r),
                LiveSets::Sparse(s) => s.out_row(b).binary_search(&r).is_ok(),
            },
            _ => false,
        }
    }

    /// The least of `vs`, ascending values, live on entry to `b`: the
    /// shorter of `vs` and `b`'s row is walked and the other searched.
    pub(crate) fn first_live_in(&self, b: BlockId, vs: &[ValueId]) -> Option<ValueId> {
        match &self.live {
            LiveSets::Sparse(s) if s.in_row(b).len() < vs.len() => (s.in_row(b).iter())
                .map(|&r| self.universe[r as usize])
                .find(|v| vs.binary_search(v).is_ok()),
            _ => vs.iter().copied().find(|&v| self.live_in(b, v)),
        }
    }

    /// Every value live on entry to `b`, in ascending value order.
    pub(crate) fn for_each_live_in(&self, b: BlockId, mut f: impl FnMut(ValueId)) {
        match &self.live {
            LiveSets::Dense { words, live_in, .. } => {
                let base = b as usize * words;
                for w in 0..*words {
                    let mut bits = live_in[base + w];
                    while bits != 0 {
                        let r = w * 64 + bits.trailing_zeros() as usize;
                        f(self.universe[r]);
                        bits &= bits - 1;
                    }
                }
            }
            LiveSets::Sparse(s) => {
                for &r in s.in_row(b) {
                    f(self.universe[r as usize]);
                }
            }
        }
    }

    /// Every value live on exit from `b`, in ascending value order.
    pub(crate) fn for_each_live_out(&self, b: BlockId, mut f: impl FnMut(ValueId)) {
        match &self.live {
            LiveSets::Dense {
                words, live_out, ..
            } => {
                let base = b as usize * words;
                for w in 0..*words {
                    let mut bits = live_out[base + w];
                    while bits != 0 {
                        let r = w * 64 + bits.trailing_zeros() as usize;
                        f(self.universe[r]);
                        bits &= bits - 1;
                    }
                }
            }
            LiveSets::Sparse(s) => {
                for &r in s.out_row(b) {
                    f(self.universe[r as usize]);
                }
            }
        }
    }
}

fn is_set(bits: &[u64], base: usize, r: u32) -> bool {
    bits[base + (r as usize) / 64] & (1u64 << ((r as usize) % 64)) != 0
}

pub(crate) struct Liveness {
    /// Per-block live-in / live-out sets over the values that cross a
    /// block boundary.
    blocks: BlockLiveness,
    /// Defining block per value, `NO_BLOCK` for a value covered by no
    /// block's `inst_range`.
    block_of: Vec<BlockId>,
    /// Last program position at which each value is used, excluding phi
    /// operands (which are edge uses): the instruction index of its
    /// latest non-phi operand use, or the defining block's
    /// `inst_range.end` for a terminator use. `0` when never used.
    /// Drives the O(1) `block_has_use_after` query.
    last_use_pos: Vec<u32>,
    /// Per instruction: whether its operands are read
    /// ([`super::operands::operands_read`]).
    reads: Vec<bool>,
}

impl Liveness {
    /// [`Self::compute_reading`] over the reads the emitted instructions make.
    #[cfg(test)]
    pub(crate) fn compute(func: &FunctionSsa) -> Self {
        let counts = super::operands::compute_use_counts(func);
        Self::compute_reading(func, super::operands::operands_read(func, &counts))
    }

    /// The liveness when instruction `i`'s operands are read iff `reads[i]`.
    pub(crate) fn compute_reading(func: &FunctionSsa, reads: Vec<bool>) -> Self {
        let n = func.insts.len();

        let mut block_of: Vec<BlockId> = vec![NO_BLOCK; n];
        for (b, blk) in func.blocks.iter().enumerate() {
            for v in blk.inst_range.clone() {
                block_of[v as usize] = b as BlockId;
            }
        }

        // Latest non-phi use position per value (see `last_use_pos`).
        let mut last_use_pos: Vec<u32> = vec![0; n];
        for blk in &func.blocks {
            for idx in blk.inst_range.clone() {
                if matches!(func.insts[idx as usize], Inst::Phi { .. }) || !reads_at(&reads, idx) {
                    continue;
                }
                for_each_read_operand(&func.insts[idx as usize], &reads, |op| {
                    if (op as usize) < n && last_use_pos[op as usize] < idx {
                        last_use_pos[op as usize] = idx;
                    }
                });
            }
            let term_pos = blk.inst_range.end;
            let mut term_use = |v: ValueId| {
                if v != NO_VALUE && (v as usize) < n && last_use_pos[v as usize] < term_pos {
                    last_use_pos[v as usize] = term_pos;
                }
            };
            blk.terminator.for_each_operand(&mut term_use);
        }

        let blocks = BlockLiveness::compute_reading(func, &reads);

        Self {
            blocks,
            block_of,
            last_use_pos,
            reads,
        }
    }

    /// Whether instruction `v`'s operands are read.
    pub(crate) fn reads(&self, v: ValueId) -> bool {
        reads_at(&self.reads, v)
    }

    /// The block-level live-in / live-out sets this analysis solved, for
    /// a caller that needs them directly rather than through a query.
    pub(crate) fn block_liveness(&self) -> &BlockLiveness {
        &self.blocks
    }

    /// Whether `v` is covered by some block's `inst_range`, i.e. whether
    /// it is part of the tape the emit walks. `prune_unreachable` deletes
    /// a block orphaned by a folded branch and leaves its instructions in
    /// `insts`, rewritten to inert immediates; those are covered by no
    /// block and carry no live range.
    pub(crate) fn in_cfg(&self, v: ValueId) -> bool {
        matches!(self.block_of.get(v as usize), Some(&b) if b != NO_BLOCK)
    }

    fn live_in(&self, b: BlockId, v: ValueId) -> bool {
        self.blocks.live_in(b, v)
    }

    fn live_out(&self, b: BlockId, v: ValueId) -> bool {
        self.blocks.live_out(b, v)
    }

    /// Whether `x` is live at the program point immediately after `y`
    /// is defined. `y` names a value definition (an instruction
    /// index); `x` is any other value.
    fn live_just_after_def(&self, func: &FunctionSsa, x: ValueId, y: ValueId) -> bool {
        if x == y {
            return false;
        }
        // A value covered by no block is never reached, so it is live at
        // no program point and defines none.
        if !self.in_cfg(x) || !self.in_cfg(y) {
            return false;
        }
        let b = self.block_of[y as usize];
        // Two phis of one block are defined at the same point, so they
        // always overlap. Tested before the index comparison below, which
        // would read the later-indexed phi as defined afterwards.
        if self.block_of[x as usize] == b
            && matches!(func.insts[x as usize], Inst::Phi { .. })
            && matches!(func.insts[y as usize], Inst::Phi { .. })
        {
            return true;
        }
        // A value defined later in the same block is not yet live at
        // `y`'s definition.
        if self.block_of[x as usize] == b && x > y {
            return false;
        }
        if self.live_out(b, x) {
            // `x` reaches `b`'s exit and is defined no later than `y`,
            // so it is live across `y`'s definition.
            return true;
        }
        // `x` dies inside `b` (or is not live in `b` at all). It is
        // live just after `y` only if it is already defined and has a
        // use in `b` past `y`.
        let defined_by_y = (self.block_of[x as usize] == b && x <= y)
            || (self.block_of[x as usize] != b && self.live_in(b, x));
        if !defined_by_y {
            return false;
        }
        self.block_has_use_after(func, b, x, y)
    }

    /// Whether `x` is used as a non-phi operand or terminator operand in
    /// block `b` at a program point after `y`. `b` is `y`'s block.
    ///
    /// Fast path: when `x`'s last use across the whole function lies at
    /// or before `b`'s end, the precomputed position answers in O(1).
    /// This holds for every value in a single-block function, which is
    /// where the former per-call block scan made the interference checks
    /// super-linear. The scan survives only for the rare case where `x`
    /// is also used past `b` on a sibling path (so `last_use_pos` points
    /// outside `b` and cannot speak for the in-block window); the
    /// caller's `!live_out(b, x)` guard rules out a successor use.
    fn block_has_use_after(&self, func: &FunctionSsa, b: BlockId, x: ValueId, y: ValueId) -> bool {
        let blk = &func.blocks[b as usize];
        let lup = self.last_use_pos.get(x as usize).copied().unwrap_or(0);
        // A use strictly before `b`'s end lies in `b` or an earlier
        // block, so the precomputed position decides directly. The bound
        // is strict: position `inst_range.end` is both `b`'s terminator
        // slot and the next block's first instruction index, so a value
        // last used there is resolved by the scan to avoid the ambiguity.
        if lup < blk.inst_range.end {
            return lup > y;
        }
        for idx in (y + 1)..blk.inst_range.end {
            if matches!(func.insts[idx as usize], Inst::Phi { .. }) || !self.reads(idx) {
                continue;
            }
            let mut found = false;
            for_each_read_operand(&func.insts[idx as usize], &self.reads, |op| {
                if op == x {
                    found = true;
                }
            });
            if found {
                return true;
            }
        }
        blk.terminator.operand() == Some(x)
    }

    /// Whether `v` is live at the program point immediately after the
    /// instruction at index `point`. With `point` a call instruction
    /// this is exactly "v's live range spans the call": v is defined no
    /// later than the call and is still live once it returns, so a
    /// caller-saved register holding v would be clobbered.
    #[allow(dead_code)]
    pub(crate) fn live_after(&self, func: &FunctionSsa, v: ValueId, point: ValueId) -> bool {
        self.live_just_after_def(func, v, point)
    }

    /// Whether `a` and `b` are ever simultaneously live. Two
    /// single-definition values interfere iff one definition lies in
    /// the other's live range.
    /// The per-pair form of the relation [`Liveness::interference`] builds
    /// a graph of. The passes read the graph and the allocation check the
    /// sweep of [`Liveness::for_each_point`]; this is the reference the
    /// tests hold both to.
    #[cfg(test)]
    pub(crate) fn interfere(&self, func: &FunctionSsa, a: ValueId, b: ValueId) -> bool {
        if a == b {
            return false;
        }
        self.live_just_after_def(func, a, b) || self.live_just_after_def(func, b, a)
    }

    /// Build the interference graph over the nodes named by
    /// `node_of[v]` (the register-allocation unit a value belongs to,
    /// typically its phi-congruence-class root). Two nodes interfere
    /// when any value in one is live at a point a value in the other is
    /// also live; the allocator must give interfering nodes distinct
    /// registers or spill one of them.
    ///
    /// Construction is the standard liveness sweep: for each block seed
    /// the live set from the block's exit (the dataflow live-out plus
    /// the terminator and accumulator operands), then walk the block
    /// backward. At each value definition, the defined node interferes
    /// with every node currently live; the definition is then removed
    /// and its non-phi operands become live. Phi operands are edge uses
    /// counted in the predecessors' live-out, so they are not added
    /// here. The cost is linear in code size times the live-set width,
    /// not quadratic in the value count.
    /// The live values ride a sparse set and the nodes currently live
    /// a counted sparse set, so a definition point emits each
    /// (def-node, live-node) edge exactly once with no per-edge
    /// allocation; the pair list is laid out as a CSR row per node at
    /// the end.
    #[allow(dead_code)]
    pub(crate) fn interference(&self, func: &FunctionSsa, node_of: &[ValueId]) -> Interference {
        let n = func.insts.len();
        // Edges packed (low << 32) | high: one-word sort + dedup.
        let mut pairs: Vec<u64> = Vec::new();
        let mut live = LiveNodeSet::new(n, track_occupancy(func, func.blocks.len()));
        for (b, blk) in func.blocks.iter().enumerate() {
            live.clear();
            self.blocks
                .for_each_live_out(b as BlockId, |v| live.insert(v, node_of));
            blk.terminator.for_each_operand(|v| {
                if (v as usize) < n {
                    live.insert(v, node_of);
                }
            });
            // The block's phi results occupy the leading run of its
            // range and are handled after the sweep, together.
            let mut phi_end = blk.inst_range.start;
            while phi_end < blk.inst_range.end
                && matches!(func.insts[phi_end as usize], Inst::Phi { .. })
            {
                phi_end += 1;
            }
            for idx in (phi_end..blk.inst_range.end).rev() {
                let inst = &func.insts[idx as usize];
                if super::reg_alloc::produces_value(inst) {
                    let di = node_of[idx as usize];
                    if di != NO_VALUE {
                        for &nd in &live.nodes {
                            if nd != di {
                                pairs.push(((di.min(nd) as u64) << 32) | di.max(nd) as u64);
                            }
                        }
                    }
                    live.remove(idx, node_of);
                }
                if !matches!(inst, Inst::Phi { .. }) && self.reads(idx) {
                    for_each_read_operand(inst, &self.reads, |op| {
                        if op != NO_VALUE && (op as usize) < n {
                            live.insert(op, node_of);
                        }
                    });
                }
            }
            // One parallel copy per incoming edge writes every phi of the
            // block, so each interferes with every value live at entry and
            // with every other phi -- a dead phi included, since the copy
            // writes it too.
            for idx in blk.inst_range.start..phi_end {
                live.insert(idx, node_of);
            }
            for idx in blk.inst_range.start..phi_end {
                let di = node_of[idx as usize];
                if di == NO_VALUE {
                    continue;
                }
                for &nd in &live.nodes {
                    if nd != di {
                        pairs.push(((di.min(nd) as u64) << 32) | di.max(nd) as u64);
                    }
                }
            }
        }
        #[cfg(test)]
        super::thread_state::count(|w| w.interference_pairs += pairs.len() as u64);
        Interference::from_pairs(n, pairs)
    }

    /// The values to take out of a graph of `bound` values live at once:
    /// wherever more than `bound` values are live, those `eligible` admits
    /// that were defined first, until no point has more. One backward sweep
    /// per block, the live values eligible in an ordered set.
    /// Where more than `wide` are live and none is left, those `last` gives
    /// a key go too, by key, so values of one key leave together.
    pub(crate) fn crowded(
        &self,
        func: &FunctionSsa,
        bound: usize,
        eligible: &dyn Fn(ValueId) -> bool,
        (wide, last): (usize, &dyn Fn(ValueId) -> Option<ValueId>),
    ) -> Vec<bool> {
        let n = func.insts.len();
        let mut sweep = Crowding {
            out: alloc::vec![false; n],
            live: alloc::vec![false; n],
            members: Vec::new(),
            candidates: OrderedIds::new(n),
            reserve: Default::default(),
            count: 0,
            eligible,
            last,
        };
        for (b, blk) in func.blocks.iter().enumerate() {
            sweep.clear();
            self.blocks
                .for_each_live_out(b as BlockId, |v| sweep.enter(v));
            blk.terminator.for_each_operand(|v| sweep.enter(v));
            for idx in blk.inst_range.clone().rev() {
                let inst = &func.insts[idx as usize];
                sweep.leave(idx);
                if !matches!(inst, Inst::Phi { .. }) && self.reads(idx) {
                    for_each_read_operand(inst, &self.reads, |op| sweep.enter(op));
                }
                sweep.relieve(bound, wide);
            }
        }
        sweep.out
    }

    /// Per-value flag: true when the value's live range spans a call,
    /// i.e. the value is live at the program point immediately after
    /// some `Call` / `CallIndirect` / `CallExt` instruction (and, on
    /// targets where `Inst::TlsAddr` lowers to a call, that as well).
    /// A caller-saved register holding such a value would be clobbered
    /// by the call, so the allocator must place it in a callee-saved
    /// register or spill it.
    ///
    /// This is the same CFG-liveness view the interference graph uses
    /// (the per-block backward sweep over the dataflow live-out),
    /// rather than a linear `def < call_pc < last_use` pc interval.
    /// The pc interval disagrees with the true live range whenever a
    /// value is live across a call only on a branch or back-edge path
    /// -- the call then falls outside `[def, last_use]` and the value
    /// is wrongly judged not to cross it. A computed-dispatch loop is
    /// exactly that shape: a value defined in the loop body and used
    /// again after the back-edge crosses the body's calls without the
    /// linear interval covering them.
    pub(crate) fn values_live_across_calls(
        &self,
        func: &FunctionSsa,
        tls_addr_is_call: bool,
    ) -> Vec<bool> {
        // Monomorphised on the occupancy mode so the ordinary function
        // pays no test for bookkeeping it does not do.
        let calls = (func.insts.iter())
            .filter(|inst| super::reg_alloc::is_call_site(inst, tls_addr_is_call))
            .count();
        if track_occupancy(func, func.blocks.len() + calls) {
            self.sweep_calls::<true>(func, tls_addr_is_call)
        } else {
            self.sweep_calls::<false>(func, tls_addr_is_call)
        }
    }

    fn sweep_calls<const TRACK: bool>(
        &self,
        func: &FunctionSsa,
        tls_addr_is_call: bool,
    ) -> Vec<bool> {
        let n = func.insts.len();
        let mut out = vec![false; n];
        let mut live = SparseValueSet::new(n, TRACK);
        for (b, blk) in func.blocks.iter().enumerate() {
            live.clear();
            self.blocks.for_each_live_out(b as BlockId, |v| {
                live.set::<TRACK>(v);
            });
            blk.terminator.for_each_operand(|v| {
                if (v as usize) < n {
                    live.set::<TRACK>(v);
                }
            });
            for idx in (blk.inst_range.start..blk.inst_range.end).rev() {
                let inst = &func.insts[idx as usize];
                let is_call = super::reg_alloc::is_call_site(inst, tls_addr_is_call);
                if super::reg_alloc::produces_value(inst) {
                    live.unset::<TRACK>(idx);
                }
                // After removing the call's own result (its definition
                // point), `live` holds exactly the values live at the
                // point just after the call returns. Each such value's
                // range spans the call.
                if is_call {
                    live.for_each(|v| out[v as usize] = true);
                }
                if !matches!(inst, Inst::Phi { .. }) && self.reads(idx) {
                    for_each_read_operand(inst, &self.reads, |op| {
                        if op != NO_VALUE && (op as usize) < n {
                            live.set::<TRACK>(op);
                        }
                    });
                }
            }
        }
        out
    }

    /// The registers `reg` gives the values at each point of `func`
    /// ([`RegisterMasks`]), by the backward sweep of
    /// [`Self::values_live_after`].
    pub(crate) fn register_masks(
        &self,
        func: &FunctionSsa,
        reg: &dyn Fn(ValueId) -> Option<u8>,
    ) -> RegisterMasks {
        let n = func.insts.len();
        let mut masks = RegisterMasks {
            through: vec![0; n],
            touched: vec![0; n],
            block_end: vec![0; func.blocks.len()],
        };
        let bit = |v: ValueId| reg(v).map_or(0u16, |r| 1 << r);
        let mut live = SparseValueSet::new(n, track_occupancy(func, func.blocks.len()));
        let mut held: [u32; 16];
        let add = |live: &mut SparseValueSet, held: &mut [u32; 16], v: ValueId| {
            if live.insert(v)
                && let Some(r) = reg(v)
            {
                held[usize::from(r)] += 1;
            }
        };
        let mask = |held: &[u32; 16]| (0..16).filter(|&r| held[r] != 0).fold(0, |m, r| m | 1 << r);
        for (b, blk) in func.blocks.iter().enumerate() {
            live.clear();
            held = [0; 16];
            self.blocks
                .for_each_live_out(b as BlockId, |v| add(&mut live, &mut held, v));
            blk.terminator.for_each_operand(|v| {
                if v != NO_VALUE && (v as usize) < n {
                    add(&mut live, &mut held, v);
                }
            });
            masks.block_end[b] = mask(&held);
            for idx in (blk.inst_range.start..blk.inst_range.end).rev() {
                let inst = &func.insts[idx as usize];
                let mut touched = 0u16;
                if super::reg_alloc::produces_value(inst) {
                    if live.remove(idx)
                        && let Some(r) = reg(idx)
                    {
                        held[usize::from(r)] -= 1;
                    }
                    touched |= bit(idx);
                }
                masks.through[idx as usize] = mask(&held);
                if !matches!(inst, Inst::Phi { .. }) && self.reads(idx) {
                    for_each_read_operand(inst, &self.reads, |op| {
                        if op != NO_VALUE && (op as usize) < n {
                            add(&mut live, &mut held, op);
                            touched |= bit(op);
                        }
                    });
                }
                masks.touched[idx as usize] = touched;
            }
        }
        masks
    }

    /// Values live at the program point immediately after each
    /// instruction `is_site` selects, as `(site, values)` pairs ordered
    /// by site. Same per-block backward sweep as
    /// [`Liveness::values_live_across_calls`], so the two agree on which
    /// values span a point. An `asm goto` is its block's last
    /// instruction, where the live set is the block's live-out over
    /// every successor edge, the indirect ones included.
    pub(crate) fn values_live_after(
        &self,
        func: &FunctionSsa,
        is_site: &dyn Fn(&Inst) -> bool,
    ) -> Vec<(ValueId, Vec<ValueId>)> {
        let n = func.insts.len();
        let mut out: Vec<(ValueId, Vec<ValueId>)> = Vec::new();
        let sites = func.insts.iter().filter(|inst| is_site(inst)).count();
        let track = track_occupancy(func, func.blocks.len() + sites);
        let mut live = SparseValueSet::new(n, track);
        for (b, blk) in func.blocks.iter().enumerate() {
            if !blk
                .inst_range
                .clone()
                .any(|i| is_site(&func.insts[i as usize]))
            {
                continue;
            }
            live.clear();
            self.blocks.for_each_live_out(b as BlockId, |v| {
                live.insert(v);
            });
            blk.terminator.for_each_operand(|v| {
                if v != NO_VALUE && (v as usize) < n {
                    live.insert(v);
                }
            });
            for idx in (blk.inst_range.start..blk.inst_range.end).rev() {
                let inst = &func.insts[idx as usize];
                if super::reg_alloc::produces_value(inst) {
                    if track {
                        live.unset::<true>(idx);
                    } else {
                        live.unset::<false>(idx);
                    }
                }
                if is_site(inst) {
                    let mut vals: Vec<ValueId> = Vec::new();
                    live.for_each(|v| vals.push(v));
                    vals.sort_unstable();
                    out.push((idx, vals));
                }
                if !matches!(inst, Inst::Phi { .. }) && self.reads(idx) {
                    for_each_read_operand(inst, &self.reads, |op| {
                        if op != NO_VALUE && (op as usize) < n {
                            live.insert(op);
                        }
                    });
                }
            }
        }
        out.sort_unstable_by_key(|(site, _)| *site);
        out
    }

    /// Walk each block backward and give `at` every instruction with the
    /// values live at the point just after it, its own result among them
    /// when a later instruction reads it. The leading phis of a block are
    /// one point and each is given with all of them live: one parallel
    /// copy per incoming edge writes every phi, a dead one included. This
    /// is the relation [`Liveness::interference`] builds its graph from and
    /// `Liveness::interfere` answers a pair at a time.
    #[cfg(any(test, feature = "codegen_test", all(debug_assertions, feature = "std")))]
    pub(crate) fn for_each_point(
        &self,
        func: &FunctionSsa,
        mut at: impl FnMut(ValueId, &mut SparseValueSet),
    ) {
        let n = func.insts.len();
        let mut live = SparseValueSet::new(n, track_occupancy(func, n));
        for (b, blk) in func.blocks.iter().enumerate() {
            live.clear();
            self.blocks.for_each_live_out(b as BlockId, |v| {
                live.insert(v);
            });
            blk.terminator.for_each_operand(|v| {
                if v != NO_VALUE && (v as usize) < n {
                    live.insert(v);
                }
            });
            let phis = (blk.inst_range.clone())
                .take_while(|&i| matches!(func.insts[i as usize], Inst::Phi { .. }))
                .count() as u32;
            let phi_end = blk.inst_range.start + phis;
            for idx in (phi_end..blk.inst_range.end).rev() {
                let inst = &func.insts[idx as usize];
                at(idx, &mut live);
                if super::reg_alloc::produces_value(inst) {
                    live.remove(idx);
                }
                if self.reads(idx) {
                    for_each_read_operand(inst, &self.reads, |op| {
                        if op != NO_VALUE && (op as usize) < n {
                            live.insert(op);
                        }
                    });
                }
            }
            for idx in blk.inst_range.start..phi_end {
                live.insert(idx);
            }
            for idx in blk.inst_range.start..phi_end {
                at(idx, &mut live);
            }
        }
    }
}

/// Registers of the values at each point of a function, one bit per
/// general register.
#[derive(Debug, Clone)]
pub struct RegisterMasks {
    /// Per instruction, the values live across it: live after it, itself
    /// excepted.
    pub(crate) through: Vec<u16>,
    /// Per instruction, the values it reads and the value it defines.
    pub(crate) touched: Vec<u16>,
    /// Per block, the values live out of it and those its terminator reads.
    pub(crate) block_end: Vec<u16>,
}

/// Whether a live-set sweep over `func` that clears or enumerates its
/// set `scans` times -- once per block, and once per site it reports --
/// should track which words of the bit vector hold members. The
/// full-width form costs `scans * values / 64`, the area term that grows
/// faster than the function; tracking removes it, at a per-update cost
/// that only pays once the area is large.
fn track_occupancy(func: &FunctionSsa, scans: usize) -> bool {
    scans.saturating_mul(func.insts.len().div_ceil(64)) > DENSE_WORD_BUDGET
}

/// Set of value ids as a bit vector that also tracks which of its words
/// hold a member, so enumerating and clearing cost the occupied words
/// rather than the vector's width -- the term that made a per-call scan
/// of the whole set grow with the function. Insertion stays a load, a
/// test and a store; only a word's first member appends to the
/// occupancy list, and its last one leaving takes the word out.
pub(crate) struct SparseValueSet {
    bits: Vec<u64>,
    /// The words holding a member, each once. Empty when `track` is
    /// false.
    touched: Vec<u32>,
    /// Per word, its position in `touched`, `u32::MAX` when empty.
    listed: Vec<u32>,
    track: bool,
}

impl SparseValueSet {
    /// `track` records which words hold members, so a clear or an
    /// enumeration costs the occupied words instead of the set's whole
    /// width. It earns its per-insertion bookkeeping only once that
    /// width is large: over a narrow set the full-width memset and scan
    /// are contiguous and vectorized, and cost less.
    fn new(n: usize, track: bool) -> Self {
        let words = n.div_ceil(64).max(1);
        SparseValueSet {
            bits: alloc::vec![0; words],
            touched: Vec::new(),
            listed: alloc::vec![u32::MAX; if track { words } else { 0 }],
            track,
        }
    }

    /// Add `v`, without reporting whether it was already a member.
    /// `TRACK` must match the mode the set was built with.
    fn set<const TRACK: bool>(&mut self, v: ValueId) {
        let w = v as usize / 64;
        if TRACK && self.bits[w] == 0 {
            self.listed[w] = self.touched.len() as u32;
            self.touched.push(w as u32);
        }
        self.bits[w] |= 1u64 << (v % 64);
    }

    /// Drop `v` if present. `TRACK` must match the mode the set was
    /// built with.
    fn unset<const TRACK: bool>(&mut self, v: ValueId) {
        let w = v as usize / 64;
        self.bits[w] &= !(1u64 << (v % 64));
        if TRACK && self.bits[w] == 0 {
            self.unlist(w);
        }
    }

    /// Take the emptied word `w` out of the occupancy list, if listed.
    fn unlist(&mut self, w: usize) {
        let at = core::mem::replace(&mut self.listed[w], u32::MAX);
        if at == u32::MAX {
            return;
        }
        let last = self.touched.pop().unwrap();
        if (at as usize) < self.touched.len() {
            self.touched[at as usize] = last;
            self.listed[last as usize] = at;
        }
    }

    /// Whether `v` was absent and is now a member.
    fn insert(&mut self, v: ValueId) -> bool {
        let (w, m) = (v as usize / 64, 1u64 << (v % 64));
        if self.bits[w] & m != 0 {
            return false;
        }
        if self.track {
            self.set::<true>(v);
        } else {
            self.set::<false>(v);
        }
        true
    }

    /// Whether `v` was a member and is now removed.
    fn remove(&mut self, v: ValueId) -> bool {
        let (w, m) = (v as usize / 64, 1u64 << (v % 64));
        if self.bits[w] & m == 0 {
            return false;
        }
        self.bits[w] &= !m;
        if self.track && self.bits[w] == 0 {
            self.unlist(w);
        }
        true
    }

    /// Call `f` with every member, in no particular order.
    pub(crate) fn for_each(&mut self, mut f: impl FnMut(ValueId)) {
        let mut emit = |w: u32, mut word: u64| {
            while word != 0 {
                f(w * 64 + word.trailing_zeros());
                word &= word - 1;
            }
        };
        if self.track {
            for &w in &self.touched {
                emit(w, self.bits[w as usize]);
            }
        } else {
            for (w, &word) in self.bits.iter().enumerate() {
                emit(w as u32, word);
            }
        }
    }

    fn clear(&mut self) {
        if !self.track {
            self.bits.iter_mut().for_each(|w| *w = 0);
            return;
        }
        for &w in &self.touched {
            self.bits[w as usize] = 0;
            self.listed[w as usize] = u32::MAX;
        }
        self.touched.clear();
    }
}

/// The state of [`Liveness::crowded`]'s sweep through a block: the values
/// live, those taken out so far, and the live ones that may be.
struct Crowding<'a> {
    out: Vec<bool>,
    live: Vec<bool>,
    members: Vec<ValueId>,
    candidates: OrderedIds,
    /// The live values taken only past the wide bound, by key.
    reserve: alloc::collections::BTreeSet<(ValueId, ValueId)>,
    count: usize,
    eligible: &'a dyn Fn(ValueId) -> bool,
    last: &'a dyn Fn(ValueId) -> Option<ValueId>,
}

impl Crowding<'_> {
    fn clear(&mut self) {
        for &v in &self.members {
            self.live[v as usize] = false;
            self.candidates.remove(v);
        }
        self.members.clear();
        self.reserve.clear();
        self.count = 0;
    }

    fn enter(&mut self, v: ValueId) {
        let i = v as usize;
        if i < self.live.len() && !self.out[i] && !self.live[i] {
            self.live[i] = true;
            self.members.push(v);
            self.count += 1;
            if (self.eligible)(v) {
                self.candidates.insert(v);
            } else if let Some(key) = (self.last)(v) {
                self.reserve.insert((key, v));
            }
        }
    }

    fn leave(&mut self, v: ValueId) {
        if self.live[v as usize] {
            self.live[v as usize] = false;
            self.count -= 1;
            if !self.candidates.remove(v)
                && let Some(key) = (self.last)(v)
            {
                self.reserve.remove(&(key, v));
            }
        }
    }

    /// Take out candidates while more than `bound` live, then the reserve
    /// while more than `wide` do.
    fn relieve(&mut self, bound: usize, wide: usize) {
        while self.count > bound {
            let reserve = || {
                let first = (self.count > wide).then(|| self.reserve.pop_first());
                first.flatten().map(|(_, v)| v)
            };
            let Some(v) = self.candidates.pop_first().or_else(reserve) else {
                break;
            };
            self.out[v as usize] = true;
            self.live[v as usize] = false;
            self.count -= 1;
        }
    }
}

/// Value ids in a bit per id, with a bit per nonzero word above them up to
/// one word, so a member's insertion and removal and the least member each
/// cost a word per level.
struct OrderedIds {
    levels: Vec<Vec<u64>>,
}

impl OrderedIds {
    fn new(n: usize) -> Self {
        let mut levels = Vec::new();
        let mut words = n.div_ceil(64).max(1);
        loop {
            levels.push(alloc::vec![0u64; words]);
            if words == 1 {
                return OrderedIds { levels };
            }
            words = words.div_ceil(64);
        }
    }

    fn insert(&mut self, v: ValueId) {
        let mut i = v as usize;
        for level in &mut self.levels {
            let was = level[i / 64];
            level[i / 64] = was | 1 << (i % 64);
            if was != 0 {
                return;
            }
            i /= 64;
        }
    }

    /// Drop `v`; whether it was a member.
    fn remove(&mut self, v: ValueId) -> bool {
        let mut i = v as usize;
        for (k, level) in self.levels.iter_mut().enumerate() {
            let bit = 1u64 << (i % 64);
            if k == 0 && level[i / 64] & bit == 0 {
                return false;
            }
            level[i / 64] &= !bit;
            if level[i / 64] != 0 {
                break;
            }
            i /= 64;
        }
        true
    }

    fn pop_first(&mut self) -> Option<ValueId> {
        let mut i = 0usize;
        for level in self.levels.iter().rev() {
            let w = level[i];
            if w == 0 {
                return None;
            }
            i = i * 64 + w.trailing_zeros() as usize;
        }
        self.remove(i as ValueId);
        Some(i as ValueId)
    }
}

/// The values live at a sweep point, tracked at two granularities:
/// membership as a sparse value set and the distinct register-
/// allocation nodes those values belong to as a counted sparse set,
/// so a definition can enumerate live nodes without touching
/// per-value state.
struct LiveNodeSet {
    vals: SparseValueSet,
    /// Live-value count per node; a node leaves `nodes` at zero.
    count: Vec<u32>,
    /// Compact list of nodes with a nonzero count.
    nodes: Vec<ValueId>,
    /// Position of a live node in `nodes` (swap-removed on exit).
    pos: Vec<u32>,
}

impl LiveNodeSet {
    fn new(n: usize, track: bool) -> Self {
        LiveNodeSet {
            vals: SparseValueSet::new(n, track),
            count: alloc::vec![0; n],
            nodes: Vec::new(),
            pos: alloc::vec![u32::MAX; n],
        }
    }

    /// Drop every member, ready to be re-seeded.
    fn clear(&mut self) {
        for &nd in &self.nodes {
            self.count[nd as usize] = 0;
            self.pos[nd as usize] = u32::MAX;
        }
        self.nodes.clear();
        self.vals.clear();
    }

    fn enter(&mut self, nd: ValueId) {
        let c = &mut self.count[nd as usize];
        if *c == 0 {
            self.pos[nd as usize] = self.nodes.len() as u32;
            self.nodes.push(nd);
        }
        *c += 1;
    }

    /// Add `v`; a value without a node (`NO_VALUE`) takes part in nothing.
    fn insert(&mut self, v: ValueId, node_of: &[ValueId]) {
        if node_of[v as usize] == NO_VALUE || !self.vals.insert(v) {
            return;
        }
        self.enter(node_of[v as usize]);
    }

    fn remove(&mut self, v: ValueId, node_of: &[ValueId]) {
        if !self.vals.remove(v) {
            return;
        }
        let nd = node_of[v as usize] as usize;
        self.count[nd] -= 1;
        if self.count[nd] == 0 {
            let at = self.pos[nd] as usize;
            let last = self.nodes.pop().unwrap();
            if at < self.nodes.len() {
                self.nodes[at] = last;
                self.pos[last as usize] = at as u32;
            }
            self.pos[nd] = u32::MAX;
        }
    }
}

/// Interference graph over register-allocation nodes (phi-congruence
/// roots), stored as one CSR row of neighbors per node. Non-node
/// value ids have empty rows.
pub(crate) struct Interference {
    offsets: Vec<u32>,
    edges: Vec<ValueId>,
}

#[allow(dead_code)]
impl Interference {
    /// Nodes that interfere with `node`, each listed once. The row order
    /// is the order the sweep emitted the edges; both consumers (the
    /// coalescer's membership test and the colourer's neighbor-color
    /// scan) read a row as a set.
    pub(crate) fn neighbors(&self, node: ValueId) -> &[ValueId] {
        let (a, b) = (
            self.offsets[node as usize] as usize,
            self.offsets[node as usize + 1] as usize,
        );
        &self.edges[a..b]
    }

    /// Number of nodes that interfere with `node`.
    pub(crate) fn degree(&self, node: ValueId) -> usize {
        self.neighbors(node).len()
    }

    /// Build the CSR rows from canonicalized `(low << 32) | high`
    /// pairs, duplicates welcome.
    ///
    /// Counting the two endpoints of every pair sizes each row directly,
    /// so the pairs need no global order: the scatter places each edge in
    /// both rows, and a per-row pass with a stamp array drops the repeats
    /// a pair list can carry (an edge whose two definition points each see
    /// the other value live). Compaction runs in place -- the write cursor
    /// never passes the row being read -- so no second edge buffer exists.
    fn from_pairs(n: usize, pairs: Vec<u64>) -> Self {
        let unpack = |p: u64| ((p >> 32) as usize, (p & 0xffff_ffff) as usize);
        let mut cap = alloc::vec![0u32; n + 1];
        for &p in &pairs {
            let (a, b) = unpack(p);
            cap[a + 1] += 1;
            cap[b + 1] += 1;
        }
        for i in 0..n {
            cap[i + 1] += cap[i];
        }
        let mut cursor: Vec<u32> = cap[..n].to_vec();
        let mut edges = alloc::vec![0 as ValueId; cap[n] as usize];
        for &p in &pairs {
            let (a, b) = unpack(p);
            edges[cursor[a] as usize] = b as ValueId;
            cursor[a] += 1;
            edges[cursor[b] as usize] = a as ValueId;
            cursor[b] += 1;
        }
        let mut offsets = alloc::vec![0u32; n + 1];
        let mut seen = alloc::vec![u32::MAX; n];
        let mut w = 0u32;
        for a in 0..n {
            offsets[a] = w;
            for i in cap[a]..cap[a + 1] {
                let nb = edges[i as usize];
                if seen[nb as usize] != a as u32 {
                    seen[nb as usize] = a as u32;
                    edges[w as usize] = nb;
                    w += 1;
                }
            }
        }
        offsets[n] = w;
        edges.truncate(w as usize);
        Self { offsets, edges }
    }

    /// Build a graph directly from an edge list, for unit tests that
    /// exercise coloring without constructing a whole function.
    #[cfg(test)]
    pub(crate) fn from_edges(n: usize, edges: &[(ValueId, ValueId)]) -> Self {
        Self::from_pairs(
            n,
            edges
                .iter()
                .map(|&(a, b)| ((a.min(b) as u64) << 32) | a.max(b) as u64)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::CallOperands;
    use crate::badc_codegen::ir::Inst;
    use crate::badc_codegen::ir::{BinOp, Block, FunctionSsa, LoadKind, Terminator};
    use alloc::string::String;

    fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        FunctionSsa {
            use_counts: Default::default(),
            settled: Default::default(),
            cfg: Default::default(),
            seh_scopes: Default::default(),
            block_seh: Default::default(),
            predicted: Default::default(),
            funclet_slots: Default::default(),
            name: String::new(),
            ent_pc: 0,
            end_pc: 0,
            locals: 0,
            ssp: crate::badc_codegen::ir::SspFacts::default(),
            n_params: 0,
            is_variadic: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_naked: false,
            on_frames: Default::default(),
            is_noreturn: false,
            conv: crate::badc_codegen::target::CallConv::Target,
            general_regs_only: false,
            tls_dynamic: false,
            section: None,
            patchable_entry: None,
            type_hash: None,
            no_instrument: false,
            no_stack_protector: false,
            is_weak: false,
            is_internal: false,
            const_params: 0,
            restrict_params: 0,
            param_objects: Default::default(),
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            cmp32: Vec::new().into(),
            div32: Vec::new().into(),
            low_word_tests: Default::default(),
            param_fp_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            param_widths: crate::badc_codegen::ir::ArgWidths::default(),
            agg_descs: alloc::vec::Vec::new(),
            param_aggs: alloc::vec::Vec::new(),
            param_local_slots: alloc::vec::Vec::new(),
            ret_agg: None,
            sve_pcs: None,
            ret_is_fp: false,
            ret_type_tag: None,
            indirect_result_slot: 0,
            computed_goto_targets: Default::default(),
            label_data_relocs: Default::default(),
            jump_tables: Default::default(),
            multi_cell_slots: Vec::new(),
            array_slots: Default::default(),
            vector_objects: Default::default(),
            owned_params: Default::default(),
            synthetic_base: 0,
            unshared: Default::default(),
            result_param: false,
            over_aligned: Default::default(),
            frame_align: 0,
            realign_region_bytes: 0,
            has_returns_twice_call: false,
            did_inline: false,
            frees_rbp: false,
            edges_split: false,
            fenv_access: false,
            ret_low_word: false,
            short_addresses: false,
            insts: insts.into(),
            blocks: blocks.into(),
            extern_call_refs: Default::default(),
            extern_imm_code_refs: Default::default(),
            extern_imm_data_refs: Default::default(),
            extern_tls_refs: Default::default(),
            extra_param_widths: Default::default(),
        }
    }

    fn identity(n: usize) -> Vec<ValueId> {
        (0..n as ValueId).collect()
    }

    fn blk(inst_range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        }
    }

    /// The backward equations iterated over dense rows to a fixed
    /// point, the form [`SparseLive`] replaces. Rows are returned as
    /// ascending element lists so they compare directly.
    fn reference_live(
        nelems: usize,
        nblocks: usize,
        graph: &super::super::mem2reg::SuccGraph,
        use_seed: &[(u32, BlockId)],
        exit_seed: &[(u32, BlockId)],
        kill: &[(u32, BlockId)],
    ) -> (Vec<Vec<u32>>, Vec<Vec<u32>>) {
        let mut used = alloc::vec![alloc::vec![false; nelems]; nblocks];
        let mut exits = alloc::vec![alloc::vec![false; nelems]; nblocks];
        let mut kills = alloc::vec![alloc::vec![false; nelems]; nblocks];
        for (tbl, src) in [
            (&mut used, use_seed),
            (&mut exits, exit_seed),
            (&mut kills, kill),
        ] {
            for &(e, b) in src {
                tbl[b as usize][e as usize] = true;
            }
        }
        let mut live_in = alloc::vec![alloc::vec![false; nelems]; nblocks];
        let mut live_out = alloc::vec![alloc::vec![false; nelems]; nblocks];
        loop {
            let mut changed = false;
            for b in 0..nblocks {
                for e in 0..nelems {
                    let mut o = exits[b][e];
                    for &s in graph.of(b as BlockId) {
                        o |= live_in[s as usize][e];
                    }
                    live_out[b][e] = o;
                    let i = used[b][e] || (o && !kills[b][e]);
                    if i != live_in[b][e] {
                        live_in[b][e] = i;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let rows = |t: &[Vec<bool>]| -> Vec<Vec<u32>> {
            t.iter()
                .map(|r| {
                    r.iter()
                        .enumerate()
                        .filter(|&(_, &v)| v)
                        .map(|(e, _)| e as u32)
                        .collect()
                })
                .collect()
        };
        (rows(&live_in), rows(&live_out))
    }

    /// The ordered id set the crowding sweep keeps its candidates in yields
    /// the least member first, as an ordered set does, across all its
    /// levels.
    #[test]
    fn ordered_ids_yield_the_least_member_first() {
        let n = 300_000;
        let mut ids = OrderedIds::new(n);
        let mut model = alloc::collections::BTreeSet::new();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for step in 0..20_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let v = (seed % n as u64) as ValueId;
            match step % 4 {
                0 | 1 => {
                    ids.insert(v);
                    model.insert(v);
                }
                2 => assert_eq!(ids.remove(v), model.remove(&v)),
                _ => assert_eq!(ids.pop_first(), model.pop_first()),
            }
        }
        while let Some(v) = model.pop_first() {
            assert_eq!(ids.pop_first(), Some(v));
        }
        assert_eq!(ids.pop_first(), None);
    }

    /// The per-element walk must reproduce the fixed point exactly on
    /// arbitrary graphs: loops, unreachable blocks, empty blocks,
    /// multiple killing blocks per element, and elements live across
    /// most of the graph.
    #[test]
    fn sparse_live_matches_the_reference_dataflow() {
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move |m: u32| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 33) as u32 % m
        };
        let mut covered = 0usize;
        for case in 0..64 {
            let nblocks = 2 + (case % 11);
            let nelems = 1 + (case % 7);
            let blocks: Vec<Block> = (0..nblocks)
                .map(|b| {
                    let term = match next(3) {
                        0 => Terminator::Return(None),
                        1 => Terminator::Jmp(next(nblocks as u32)),
                        _ => Terminator::Bz {
                            cond: 0,
                            target: next(nblocks as u32),
                            fall_through: next(nblocks as u32),
                        },
                    };
                    // Half the blocks are empty; `b` keeps the ranges
                    // distinct so no two blocks claim one instruction.
                    let start = b as u32;
                    blk(start..start + next(2), term)
                })
                .collect();
            let func = func_with(alloc::vec![Inst::Imm(0); nblocks + 1], blocks);
            let graph = super::super::mem2reg::SuccGraph::new(&func);
            let mut pick = |n: usize| -> Vec<(u32, BlockId)> {
                (0..n)
                    .map(|_| (next(nelems as u32), next(nblocks as u32)))
                    .collect()
            };
            let (uses, exits, kills) = (pick(nblocks), pick(nblocks / 2), pick(nblocks));
            let (ref_in, ref_out) = reference_live(nelems, nblocks, &graph, &uses, &exits, &kills);
            let live = SparseLive::solve(nelems, nblocks, &graph, &uses, &exits, &kills);
            for b in 0..nblocks {
                assert_eq!(live.in_row(b as BlockId), &ref_in[b][..], "live-in b{b}");
                assert_eq!(live.out_row(b as BlockId), &ref_out[b][..], "live-out b{b}");
            }
            for b in 0..nblocks {
                covered += ref_in[b].len() + ref_out[b].len();
            }
        }
        // The generated cases must carry real live sets; an all-empty
        // fixed point would compare equal without testing anything.
        assert!(covered > 1000, "thin coverage: {covered} live pairs");
    }

    /// The two representations must answer every query alike, so which
    /// one a function's shape selects cannot move a single allocation
    /// decision. Driven over a chain of blocks whose values cross it.
    #[test]
    fn dense_and_sparse_sets_answer_alike() {
        const W: u32 = 70;
        let mut insts: Vec<Inst> = (0..W).map(|i| Inst::Imm(i as i64)).collect();
        let mut blocks = alloc::vec![blk(0..W, Terminator::Jmp(1))];
        // Each block consumes one of the wide block's values, so the
        // rest stay live past it.
        for b in 1..W {
            let at = insts.len() as u32;
            insts.push(Inst::Binop {
                op: BinOp::Add,
                lhs: b - 1,
                rhs: b,
            });
            blocks.push(blk(at..at + 1, Terminator::Jmp(b + 1)));
        }
        let end = insts.len() as u32;
        blocks.push(blk(end..end, Terminator::Return(Some(end - 1))));
        let func = func_with(insts, blocks);
        let dense = BlockLiveness::compute(&func);
        assert!(
            matches!(dense.live, LiveSets::Dense { .. }),
            "a function of this size must keep the dense rows",
        );
        let graph = super::super::mem2reg::SuccGraph::new(&func);
        let sparse = BlockLiveness {
            rank: dense.rank.clone(),
            universe: dense.universe.clone(),
            live: LiveSets::Sparse(BlockLiveness::solve_sparse(
                &func,
                &super::super::operands::operands_read(
                    &func,
                    &super::super::operands::compute_use_counts(&func),
                ),
                &graph,
                &dense.rank,
                dense.universe.len(),
            )),
        };
        for b in 0..func.blocks.len() as BlockId {
            for v in 0..func.insts.len() as ValueId {
                assert_eq!(
                    dense.live_in(b, v),
                    sparse.live_in(b, v),
                    "live_in b{b} v{v}"
                );
                assert_eq!(
                    dense.live_out(b, v),
                    sparse.live_out(b, v),
                    "live_out b{b} v{v}"
                );
            }
            let (mut d, mut s) = (Vec::new(), Vec::new());
            dense.for_each_live_out(b, |v| d.push(v));
            sparse.for_each_live_out(b, |v| s.push(v));
            assert_eq!(d, s, "live-out enumeration of b{b}");
            assert!(!d.is_empty() || b + 1 == func.blocks.len() as BlockId);
        }
    }

    /// A block holding no instruction still carries a live value
    /// across: the old bit rows stored one per block whatever its
    /// contents, and the sparse rows must keep the pass-through pairs.
    #[test]
    fn empty_blocks_pass_a_live_value_through() {
        // b0: v0 = Imm; b1, b2 empty; b3: Return v0.
        let insts = alloc::vec![Inst::Imm(0)];
        let blocks = alloc::vec![
            blk(0..1, Terminator::Jmp(1)),
            blk(1..1, Terminator::Jmp(2)),
            blk(1..1, Terminator::Jmp(3)),
            blk(1..1, Terminator::Return(Some(0))),
        ];
        let func = func_with(insts, blocks);
        let live = Liveness::compute(&func);
        let b = live.block_liveness();
        for mid in 1..4 {
            assert!(b.live_in(mid, 0), "v0 must be live-in at b{mid}");
        }
        for pass in 0..3 {
            assert!(b.live_out(pass, 0), "v0 must be live-out of b{pass}");
        }
        assert!(!b.live_out(3, 0), "v0 dies at the return");
        assert!(!b.live_in(0, 0), "v0's own block does not carry it in");
    }

    /// Every value of a wide definition block read again at the far end
    /// of a chain stays live at each intermediate block, and the rows
    /// enumerate in value order.
    #[test]
    fn dense_cross_block_ranges_are_carried_at_every_block() {
        const W: u32 = 40;
        let mut insts: Vec<Inst> = (0..W).map(|i| Inst::Imm(i as i64)).collect();
        let mut acc = W - 1;
        // The tail block sums them, so all W values cross every block.
        let chain = 6;
        for i in 0..W - 1 {
            insts.push(Inst::Binop {
                op: BinOp::Add,
                lhs: i,
                rhs: acc,
            });
            acc = W + i;
        }
        let mut blocks = alloc::vec![blk(0..W, Terminator::Jmp(1))];
        for b in 1..chain {
            blocks.push(blk(W..W, Terminator::Jmp(b + 1)));
        }
        blocks.push(blk(
            W..insts.len() as u32,
            Terminator::Return(Some(insts.len() as u32 - 1)),
        ));
        let func = func_with(insts, blocks);
        let live = Liveness::compute(&func);
        let bl = live.block_liveness();
        for b in 1..=chain {
            let mut seen: Vec<ValueId> = Vec::new();
            bl.for_each_live_out(b - 1, |v| seen.push(v));
            assert_eq!(seen, identity(W as usize), "b{} live-out", b - 1);
            for v in 0..W {
                assert!(bl.live_in(b, v), "v{v} must be live-in at b{b}");
            }
        }
    }

    /// A phi operand is a use on its own incoming edge only: it is
    /// live-out of the predecessor the phi names and of no other, and
    /// the phi's block does not carry it in.
    #[test]
    fn phi_operand_is_live_out_of_its_named_predecessor_only() {
        // b0: v0 = Imm; Bz -> b1 / b2
        // b1: v1 = Imm;  b2: v2 = Imm
        // b3: v3 = Phi[b1:v1, b2:v2]; Return v3
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Imm(1),
            Inst::Imm(2),
            Inst::Phi {
                incoming: alloc::vec![(1, 1), (2, 2)],
                kind: LoadKind::I64,
            },
        ];
        let blocks = alloc::vec![
            blk(
                0..1,
                Terminator::Bz {
                    cond: 0,
                    target: 2,
                    fall_through: 1,
                },
            ),
            blk(1..2, Terminator::Jmp(3)),
            blk(2..3, Terminator::Jmp(3)),
            blk(3..4, Terminator::Return(Some(3))),
        ];
        let func = func_with(insts, blocks);
        let bl = Liveness::compute(&func);
        let b = bl.block_liveness();
        assert!(
            b.live_out(1, 1) && !b.live_out(2, 1),
            "v1 crosses b1's edge"
        );
        assert!(
            b.live_out(2, 2) && !b.live_out(1, 2),
            "v2 crosses b2's edge"
        );
        assert!(
            !b.live_in(3, 1) && !b.live_in(3, 2),
            "a phi operand is consumed on the edge, not live into the join",
        );
        assert!(
            !b.live_out(0, 1) && !b.live_out(0, 2),
            "neither operand is live before its own definition",
        );
    }

    fn local(off: i64) -> Inst {
        Inst::LoadLocal {
            disp: 0,
            off,
            kind: LoadKind::I64,
            volatile: false,
        }
    }

    fn call() -> Inst {
        Inst::Call {
            target_pc: 0,
            call: CallOperands {
                args: Vec::new(),
                fixed_args: 0,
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
        }
    }

    /// v0 = load, v1 = call, v2 = load, v3 = v0 + v2, return v2: v3 is
    /// unread, so no emitter lowers it, and its reads keep nothing live --
    /// v0 dies at the call and interferes with neither v1 nor v2. With
    /// `split`, v3 opens a second block, which v0 then does not reach.
    fn read_only_by_a_skipped_instruction(split: bool) -> FunctionSsa {
        let blocks = if split {
            alloc::vec![
                blk(0..3, Terminator::Jmp(1)),
                blk(3..4, Terminator::Return(Some(2))),
            ]
        } else {
            alloc::vec![blk(0..4, Terminator::Return(Some(2)))]
        };
        let sum = Inst::Binop {
            op: BinOp::Add,
            lhs: 0,
            rhs: 2,
        };
        func_with(alloc::vec![local(2), call(), local(3), sum], blocks)
    }

    /// Every walk skips the reads of the skipped instruction; counting
    /// them, as every read counted before, gives the opposite answers.
    #[test]
    fn a_skipped_instruction_keeps_no_operand_live() {
        for split in [false, true] {
            let func = read_only_by_a_skipped_instruction(split);
            let at_call =
                |l: &Liveness| l.values_live_after(&func, &|i| matches!(i, Inst::Call { .. }));
            let neighbors = |l: &Liveness| {
                let mut nb = l.interference(&func, &identity(4)).neighbors(0).to_vec();
                nb.sort_unstable();
                nb
            };
            let live = Liveness::compute(&func);
            assert!(!live.reads(3) && live.reads(2));
            assert!(!live.values_live_across_calls(&func, false)[0], "{split}");
            assert!(!live.block_liveness().live_out(0, 0), "{split}");
            assert!(!live.interfere(&func, 0, 1) && !live.interfere(&func, 0, 2));
            assert!(neighbors(&live).is_empty(), "{split}");
            assert_eq!(at_call(&live), [(1, alloc::vec![])], "{split}");
            let all = Liveness::compute_reading(&func, alloc::vec![true; 4]);
            assert!(all.values_live_across_calls(&func, false)[0], "{split}");
            assert_eq!(all.block_liveness().live_out(0, 0), split);
            assert!(all.interfere(&func, 0, 1) && all.interfere(&func, 0, 2));
            assert_eq!(neighbors(&all), [1, 2], "{split}");
            assert_eq!(at_call(&all), [(1, alloc::vec![0])], "{split}");
        }
    }

    /// b0 branches to b1, where only an unread sum reads v0, and to b2,
    /// which returns v0 + v1: v0 crosses into b2 alone, in both forms of
    /// the solution.
    #[test]
    fn a_crossing_value_is_not_live_where_only_a_skipped_instruction_reads_it() {
        let sum = |lhs, rhs| Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        };
        let branch = Terminator::Bz {
            cond: 1,
            target: 2,
            fall_through: 1,
        };
        let func = func_with(
            alloc::vec![local(2), local(3), sum(0, 0), sum(0, 1)],
            alloc::vec![
                blk(0..2, branch),
                blk(2..3, Terminator::Return(None)),
                blk(3..4, Terminator::Return(Some(3))),
            ],
        );
        let counts = super::super::operands::compute_use_counts(&func);
        let reads = super::super::operands::operands_read(&func, &counts);
        let graph = super::super::mem2reg::SuccGraph::new(&func);
        let dense = BlockLiveness::compute_reading(&func, &reads);
        assert!(!dense.live_in(1, 0) && dense.live_in(2, 0));
        let n = dense.universe.len();
        let sparse = BlockLiveness::solve_sparse(&func, &reads, &graph, &dense.rank, n);
        let r0 = dense.rank[0];
        assert!(!sparse.in_row(1).contains(&r0) && sparse.in_row(2).contains(&r0));
        let all = BlockLiveness::compute_reading(&func, &[true; 4]);
        assert!(all.live_in(1, 0));
    }

    /// The least of a set of values live into a block is the same whether
    /// the set or the block's row is the one walked, in both forms.
    #[test]
    fn first_live_in_walks_either_side_alike() {
        let sum = |lhs, rhs| Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        };
        let branch = Terminator::Bz {
            cond: 5,
            target: 2,
            fall_through: 1,
        };
        // v0..v4 cross out of b0: b1 reads v0, v2 and v4, b2 v1 and v3.
        let func = func_with(
            alloc::vec![
                local(2),
                local(3),
                local(4),
                local(5),
                local(6),
                local(7),
                sum(0, 2),
                sum(6, 4),
                sum(1, 3),
            ],
            alloc::vec![
                blk(0..6, branch),
                blk(6..8, Terminator::Return(Some(7))),
                blk(8..9, Terminator::Return(Some(8))),
            ],
        );
        let counts = super::super::operands::compute_use_counts(&func);
        let reads = super::super::operands::operands_read(&func, &counts);
        let graph = super::super::mem2reg::SuccGraph::new(&func);
        let dense = BlockLiveness::compute_reading(&func, &reads);
        let n = dense.universe.len();
        let sparse = BlockLiveness {
            rank: dense.rank.clone(),
            universe: dense.universe.clone(),
            live: LiveSets::Sparse(BlockLiveness::solve_sparse(
                &func,
                &reads,
                &graph,
                &dense.rank,
                n,
            )),
        };
        assert!(matches!(dense.live, LiveSets::Dense { .. }));
        for set in 0u32..1 << 9 {
            let vs: Vec<ValueId> = (0..9).filter(|v| set >> v & 1 != 0).collect();
            for b in 0..3 {
                let want = vs.iter().copied().find(|&v| dense.live_in(b, v));
                assert_eq!(dense.first_live_in(b, &vs), want, "{vs:?} into b{b}");
                assert_eq!(sparse.first_live_in(b, &vs), want, "{vs:?} into b{b}");
            }
        }
        assert_eq!(sparse.first_live_in(1, &[1, 2, 3, 4, 5, 6, 7]), Some(2));
    }

    /// The dense and the sparse solutions read through the same mask: v0
    /// leaves the universe of block-crossing values, and v2, returned from
    /// b1, is the one value crossing into it.
    #[test]
    fn both_solutions_skip_the_reads_of_a_skipped_instruction() {
        let func = read_only_by_a_skipped_instruction(true);
        let counts = super::super::operands::compute_use_counts(&func);
        let reads = super::super::operands::operands_read(&func, &counts);
        let graph = super::super::mem2reg::SuccGraph::new(&func);
        let dense = BlockLiveness::compute_reading(&func, &reads);
        assert_eq!(dense.universe, [2]);
        let sparse = BlockLiveness::solve_sparse(&func, &reads, &graph, &dense.rank, 1);
        assert!(sparse.in_row(1) == [0] && sparse.out_row(0) == [0]);
        let all = BlockLiveness::compute_reading(&func, &[true; 4]);
        assert_eq!(all.universe, [0, 2]);
    }

    /// `block_has_use_after` (now table-driven) must still distinguish a
    /// value used past another's definition from one that dies before
    /// it. b0: v0,v1 = Imm; v2 = v0+v1; v3 = v2+v0; Return v3. v0's last
    /// use is v3, so v0 is live across v2's def (interfere). v1 dies at
    /// v2, before v3's def (no interfere with v3).
    #[test]
    fn use_after_def_drives_interference() {
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Imm(1),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 2,
                rhs: 0,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..4,
            terminator: Terminator::Return(Some(3)),
        }];
        let func = func_with(insts, blocks);
        let live = Liveness::compute(&func);
        assert!(
            live.interfere(&func, 0, 2),
            "v0 used at v3 is live across v2's def"
        );
        assert!(
            !live.interfere(&func, 1, 3),
            "v1 dies at v2, before v3 is defined"
        );
    }

    /// `prune_unreachable` leaves a deleted block's instructions in
    /// `insts` covered by no `inst_range`. Those values are reached by
    /// nothing, so they are in no block and interfere with nothing --
    /// before, `block_of` defaulted to 0 and attributed them to the
    /// entry block, which made the query report an overlap with every
    /// entry-block value still live at their index.
    #[test]
    fn value_outside_every_block_is_not_in_the_cfg() {
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Imm(1),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
            Inst::Imm(0),
            Inst::Imm(0),
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }];
        let func = func_with(insts, blocks);
        let live = Liveness::compute(&func);
        assert!(live.in_cfg(0) && live.in_cfg(2));
        assert!(!live.in_cfg(3) && !live.in_cfg(4));
        for covered in 0..3 {
            for orphan in 3..5 {
                assert!(
                    !live.interfere(&func, covered, orphan),
                    "v{covered} cannot interfere with uncovered v{orphan}"
                );
            }
        }
        assert!(!live.interfere(&func, 3, 4));
        let g = live.interference(&func, &identity(func.insts.len()));
        assert!(g.neighbors(3).is_empty() && g.neighbors(4).is_empty());
    }

    #[test]
    fn overlapping_values_interfere_disjoint_do_not() {
        // b0: v0=Imm(0); v1=Imm(1); v2=Binop add v0,v1; Return v2
        // v0 and v1 are both live at v2's definition -> interfere.
        // v2 is defined after both die -> no other edges.
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Imm(1),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }];
        let func = func_with(insts, blocks);
        let live = Liveness::compute(&func);
        let g = live.interference(&func, &identity(func.insts.len()));
        assert!(g.neighbors(0).contains(&1), "v0 and v1 overlap at v2's def");
        assert!(g.neighbors(1).contains(&0));
        assert!(
            !g.neighbors(2).contains(&0) && !g.neighbors(2).contains(&1),
            "v2 is born after v0 / v1 die",
        );
    }

    #[test]
    fn back_edge_source_interferes_with_passthrough_value() {
        // Loop laid out b0,b1,b2,b3,b4 but executed b1->b3->b2->b1:
        //   b1 (header): A=phi[b0:v0,b2:v5], B=phi[b0:v0,b2:v4], cond
        //   b3 (body):   v5 = A+1   (A's next value)
        //   b2 (step):   v4 = B+1   (B's next value)
        // v5 is defined in b3 (high index) yet flows b3->b2->b1, so it
        // is live across b2 where v4 is defined. A PC-interval model
        // (v5 interval starts at index 5, past b2's range 4..5) misses
        // the overlap; the liveness sweep records the edge.
        let insts = alloc::vec![
            Inst::Imm(0), // 0  b0
            Inst::Phi {
                incoming: alloc::vec![(0, 0), (2, 5)],
                kind: LoadKind::I64,
            }, // 1  b1 A
            Inst::Phi {
                incoming: alloc::vec![(0, 0), (2, 4)],
                kind: LoadKind::I64,
            }, // 2  b1 B
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 1,
                rhs_imm: 10,
            }, // 3  b1 cond
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 2,
                rhs_imm: 1,
            }, // 4  b2 v4 = B+1
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                rhs_imm: 1,
            }, // 5  b3 v5 = A+1
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..4,
                terminator: Terminator::Bz {
                    cond: 3,
                    target: 4,
                    fall_through: 3,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 4..5,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..6,
                terminator: Terminator::Jmp(2),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 6..6,
                terminator: Terminator::Return(Some(1)),
            },
        ];
        let func = func_with(insts, blocks);
        let live = Liveness::compute(&func);
        // Sanity: the interference query agrees.
        assert!(
            live.interfere(&func, 5, 4),
            "back-edge source v5 must interfere with passthrough value v4",
        );
        let g = live.interference(&func, &identity(func.insts.len()));
        assert!(
            g.neighbors(5).contains(&4),
            "interference graph must record the back-edge wrap-around edge v5--v4",
        );
        assert!(g.neighbors(4).contains(&5));
    }

    /// Every row is the neighbor set, each entry once and both
    /// directions present, whatever order and multiplicity the sweep
    /// emitted the pairs in. The CSR build sizes the rows off the raw
    /// pair count, so a repeated edge would otherwise show up twice.
    #[test]
    fn rows_are_deduplicated_and_symmetric() {
        let g = Interference::from_edges(4, &[(0, 1), (1, 0), (0, 1), (2, 0), (3, 2), (3, 2)]);
        let row = |v: ValueId| {
            let mut r: Vec<ValueId> = g.neighbors(v).to_vec();
            r.sort_unstable();
            r
        };
        assert_eq!(row(0), alloc::vec![1, 2]);
        assert_eq!(row(1), alloc::vec![0]);
        assert_eq!(row(2), alloc::vec![0, 3]);
        assert_eq!(row(3), alloc::vec![2]);
        for v in 0..4 as ValueId {
            assert_eq!(g.degree(v), row(v).len(), "degree counts a row once");
        }
    }

    /// One parallel copy per incoming edge writes every phi of a block,
    /// so the phis interfere pairwise however the block orders them and
    /// whether or not each is itself read. Without the edge the colourer
    /// can place a dead phi on a live one and the copy destroys it.
    #[test]
    fn phis_of_one_block_always_interfere() {
        // b0: v0=Imm(0); v1=Imm(7); Jmp b1
        // b1: v2=Phi[b0:v0, b1:v4]   (live: the counter)
        //     v3=Phi[b0:v1, b1:v1]   (dead: nothing reads it)
        //     v4=BinopI add v2,1; Bnz v4 -> b1 else b2
        // b2: Return v2
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Imm(7),
            Inst::Phi {
                incoming: alloc::vec![(0, 0), (1, 4)],
                kind: LoadKind::I64,
            },
            Inst::Phi {
                incoming: alloc::vec![(0, 1), (1, 1)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 2,
                rhs_imm: 1,
            },
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..2,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 2..5,
                terminator: Terminator::Bnz {
                    cond: 4,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..5,
                terminator: Terminator::Return(Some(2)),
            },
        ];
        let func = func_with(insts, blocks);
        let live = Liveness::compute(&func);
        let g = live.interference(&func, &identity(func.insts.len()));
        assert!(
            g.neighbors(3).contains(&2) && g.neighbors(2).contains(&3),
            "the dead phi v3 must interfere with the live phi v2 of the same block",
        );
        assert!(
            live.interfere(&func, 2, 3) && live.interfere(&func, 3, 2),
            "the per-pair query must agree with the graph",
        );
    }

    #[test]
    fn coalesced_nodes_collapse_edges() {
        // Same overlap as the first test, but map v0 and v1 to one
        // node (as a phi-congruence coalesce would). A self-edge is
        // never recorded, so the collapsed node has no neighbor here.
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Imm(1),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }];
        let func = func_with(insts, blocks);
        let live = Liveness::compute(&func);
        // node_of maps v1 -> v0's node.
        let node_of: Vec<ValueId> = alloc::vec![0, 0, 2];
        let g = live.interference(&func, &node_of);
        assert!(
            g.neighbors(0).is_empty(),
            "coalescing two overlapping values into one node drops their edge",
        );
    }
}
