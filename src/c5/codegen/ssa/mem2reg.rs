//! Promotion of local slots to SSA values (mem2reg).
//!
//! Runs under `-O` ahead of the register allocator. A local whose
//! address is never taken is accessed only through `LoadLocal` /
//! `StoreLocal` against a fixed frame slot; its value can live in a
//! register across the whole function instead of being spilled to
//! and reloaded from the frame.
//!
//! A dominator-tree rename finds the definition reaching each load,
//! with a phi at each join the pruned-SSA placement asks for. A load is
//! rewritten to the reaching value (full-width slots), or to a mask /
//! sign-extension of it (narrow slots). The stores of an address-free
//! slot are dropped with it.
//!
//! Taking a slot's address is a point in the program, not a property
//! of the slot: until a `LocalAddr` of the slot can have executed on
//! some path from the entry, no pointer to it exists, so no call, no
//! store through a pointer and no inline asm can write it, and a load
//! there reads exactly the reaching `StoreLocal` definitions. Such
//! loads are rewritten like those of an address-free slot; every store
//! of the slot stays, so memory holds the current value once the
//! address is taken, and every load from that point on reads memory
//! ([`SlotEscape`]).

use crate::c5::ir::CallOperands;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use super::tape::{At, Insertion};

use super::super::ir::{
    BinOp, BlockId, FpCastKind, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, Terminator,
    ValueId,
};

/// Frame slots the promotion may serve: those accessed via `LoadLocal`
/// / `StoreLocal`, less the ones pinned to memory outright. Whether a
/// `LocalAddr` of the slot exists is decided per load by
/// [`SlotEscape`], not here.
fn candidate_slots(func: &FunctionSsa) -> BTreeSet<i64> {
    let mut touched: BTreeSet<i64> = BTreeSet::new();
    let mut pinned: BTreeSet<i64> = BTreeSet::new();
    for inst in &func.insts {
        match inst {
            // A volatile access pins the slot to memory: every read and
            // write must be performed as the abstract machine specifies
            // (C99 6.7.3p6), and the object must retain its last store
            // across control transfers the CFG does not model (7.13.2.1
            // longjmp), so the slot is never lifted into a register.
            Inst::LoadLocal {
                disp: 0,
                off,
                volatile,
                ..
            }
            | Inst::StoreLocal {
                disp: 0,
                off,
                volatile,
                ..
            } if *volatile => {
                pinned.insert(*off);
            }
            // A wide `long double` access spans two cells and converts
            // between the 16-byte storage format and the f64 register
            // value; the slot stays in memory.
            // TODO: extended-precision long double -- forward the f64
            // through matching-kind pairs (the round trip is identity).
            Inst::LoadLocal {
                disp: 0,
                off,
                kind: LoadKind::F80 | LoadKind::F128,
                ..
            }
            | Inst::StoreLocal {
                disp: 0,
                off,
                kind: StoreKind::F80 | StoreKind::F128,
                ..
            } => {
                pinned.insert(*off);
            }
            // A displaced access reads the slot's bytes, not its value.
            Inst::LoadLocal { off, disp, .. } | Inst::StoreLocal { off, disp, .. }
                if *disp != 0 =>
            {
                pinned.insert(*off);
            }
            Inst::LoadLocal { disp: 0, off, .. } | Inst::StoreLocal { disp: 0, off, .. } => {
                touched.insert(*off);
            }
            // A non-zero `AllocaInit` marks a dynamic-sp function; keep
            // its reserved slot unpromoted. `AllocaInit(0)` is the
            // no-alloca marker and aliases nothing.
            Inst::AllocaInit(off) if *off < 0 => {
                pinned.insert(*off);
            }
            _ => {}
        }
    }
    touched.retain(|slot| !pinned.contains(slot));
    touched
}

/// The candidate slots no read `LocalAddr` names: every access is a
/// `LoadLocal` / `StoreLocal`, so no pointer to the slot exists and every
/// write is visible in the SSA. A `LocalAddr` nothing reads, as a
/// spliced call leaves for an argument it passed by address, makes none.
pub(crate) fn address_free_slots(func: &FunctionSsa) -> BTreeSet<i64> {
    let mut slots = candidate_slots(func);
    let uses = super::operands::compute_use_counts(func);
    for (v, inst) in func.insts.iter().enumerate() {
        if let Inst::LocalAddr(off) = inst
            && uses.get(v).is_none_or(|&n| n > 0)
        {
            slots.remove(off);
        }
    }
    slots
}

/// Successor block ids of a terminator, in branch order. For
/// `GotoIndirect` the successors are the function's address-taken
/// label blocks (`cg_targets`, from `FunctionSsa::computed_goto_targets`);
/// for `JumpTable` they are the distinct blocks of the terminator's
/// entry in `jump_tables` (entries repeat; the CFG edge set does
/// not). Pass empty slices for functions without either shape.
/// TODO: fold into the shared BlockId remap utility once it lands.
pub(crate) fn successors(
    term: &Terminator,
    cg_targets: &[BlockId],
    jump_tables: &[Vec<BlockId>],
) -> Vec<BlockId> {
    let mut out = Vec::new();
    successors_into(term, cg_targets, jump_tables, &mut out);
    out
}

/// [`successors`], appended to `out`.
pub(crate) fn successors_into(
    term: &Terminator,
    cg_targets: &[BlockId],
    jump_tables: &[Vec<BlockId>],
    out: &mut Vec<BlockId>,
) {
    let at = out.len();
    match term {
        Terminator::Jmp(b) => out.push(*b),
        Terminator::Bz {
            target,
            fall_through,
            ..
        }
        | Terminator::Bnz {
            target,
            fall_through,
            ..
        } => out.extend_from_slice(&[*target, *fall_through]),
        Terminator::GotoIndirect { .. } => out.extend_from_slice(cg_targets),
        Terminator::JumpTable { table, .. } | Terminator::AsmGoto { table } => {
            // A short table is searched; a long one would take a search
            // an entry for each of its entries.
            let entries = &jump_tables[*table as usize];
            if entries.len() <= 32 {
                for &t in entries {
                    if !out[at..].contains(&t) {
                        out.push(t);
                    }
                }
            } else {
                let mut seen: crate::hash::HashSet<BlockId> = crate::hash::HashSet::default();
                out.extend(entries.iter().copied().filter(|&t| seen.insert(t)));
            }
        }
        Terminator::Return(_) | Terminator::TailExt(_) | Terminator::Unreachable => {}
    }
}

/// Predecessor block ids for every block, indexed by `BlockId`.
/// Built by inverting each block's terminator successors.
pub(crate) fn predecessors(func: &FunctionSsa) -> Preds {
    SuccGraph::current(func).preds()
}

/// Each block's predecessors, read as one slice per block: ascending, with
/// an edge's repeats. Indexed by `BlockId`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Preds {
    offsets: Vec<u32>,
    preds: Vec<BlockId>,
}

impl Preds {
    pub(crate) fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub(crate) fn get(&self, b: usize) -> Option<&[BlockId]> {
        (b < self.len()).then(|| &self[b])
    }

    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &[BlockId]> + '_ {
        (self.offsets.windows(2)).map(|w| &self.preds[w[0] as usize..w[1] as usize])
    }

    /// The lists as vectors of their own, for a caller that edits them.
    pub(crate) fn to_lists(&self) -> Vec<Vec<BlockId>> {
        self.iter().map(<[BlockId]>::to_vec).collect()
    }
}

impl core::ops::Index<usize> for Preds {
    type Output = [BlockId];

    fn index(&self, b: usize) -> &[BlockId] {
        &self.preds[self.offsets[b] as usize..self.offsets[b + 1] as usize]
    }
}

/// The predecessors past which a merge's incoming lists are indexed.
const MERGE_INDEX_MIN: usize = 16;

// Incoming entries [`income`] searched on this thread, for a test.
#[cfg(test)]
std::thread_local! {
    pub(crate) static INCOMING_SEARCHES: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// Where each predecessor of a merge of [`MERGE_INDEX_MIN`] or more stands
/// in the incoming list of the merge's first phi, so no list is searched
/// for each edge. [`income`] checks a position against the list it reads.
#[derive(Clone, Debug, Default)]
pub(crate) struct MergeIndex(alloc::collections::BTreeMap<(BlockId, BlockId), u32>);

impl MergeIndex {
    pub(crate) fn new(func: &FunctionSsa) -> Self {
        let mut index = alloc::collections::BTreeMap::new();
        for (b, blk) in func.blocks.iter().enumerate() {
            let first = (!blk.inst_range.is_empty())
                .then(|| func.insts.get(blk.inst_range.start as usize))
                .flatten();
            let Some(Inst::Phi { incoming, .. }) = first else {
                continue;
            };
            if incoming.len() >= MERGE_INDEX_MIN {
                for (k, &(p, _)) in incoming.iter().enumerate() {
                    index.entry((b as BlockId, p)).or_insert(k as u32);
                }
            }
        }
        MergeIndex(index)
    }

    /// Where `pred` stands in the lists of `succ`'s phis, when indexed.
    pub(crate) fn position(&self, succ: BlockId, pred: BlockId) -> Option<usize> {
        self.0.get(&(succ, pred)).map(|&k| k as usize)
    }
}

/// The value a phi's `incoming` list takes from `pred`: the entry at `at`
/// ([`MergeIndex::position`]) when it names `pred`, else the first to.
pub(crate) fn income(
    incoming: &[(BlockId, ValueId)],
    at: Option<usize>,
    pred: BlockId,
) -> Option<ValueId> {
    match at.and_then(|k| incoming.get(k)) {
        Some(&(p, v)) if p == pred => Some(v),
        _ => {
            #[cfg(test)]
            INCOMING_SEARCHES.with(|c| c.set(c.get() + incoming.len() as u64));
            incoming.iter().find(|e| e.0 == pred).map(|e| e.1)
        }
    }
}

/// Successor adjacency for a function's CFG in flat form: block `b`'s
/// successors, in branch order, are `targets[offsets[b]..offsets[b+1]]`.
/// Built once per walk so a CFG traversal does not re-derive -- and
/// re-allocate -- a successor list at every visit.
#[derive(Debug, PartialEq)]
pub(crate) struct SuccGraph {
    offsets: Vec<u32>,
    targets: Vec<BlockId>,
    preds: Vec<u32>,
    pred_offsets: Vec<u32>,
}

// Edge lists read on this thread, so a test can bound a walk's work by
// count rather than by wall clock.
#[cfg(test)]
std::thread_local! {
    pub(crate) static EDGE_LIST_READS: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// The state of the arrays a successor graph is built from.
type CfgKey = (u64, u64, u64);

fn cfg_key(func: &FunctionSsa) -> CfgKey {
    let (b, j, c) = (&func.blocks, &func.jump_tables, &func.computed_goto_targets);
    (b.stamp(), j.stamp(), c.stamp())
}

/// A body's successor graph and dominator tree, each held with the state
/// of the arrays it was derived from.
#[derive(Clone, Debug, Default)]
pub(crate) struct HeldCfg {
    graph: crate::c5::ir::Derived<CfgKey, alloc::sync::Arc<SuccGraph>>,
    idom: crate::c5::ir::Derived<CfgKey, alloc::sync::Arc<Vec<BlockId>>>,
}

/// Whether the successor graph and the dominator tree `func` holds, if
/// any, are the ones its body gives.
pub(crate) fn check_held_cfg(func: &FunctionSsa) -> Result<(), alloc::string::String> {
    let key = cfg_key(func);
    let fresh = SuccGraph::new(func);
    let graph = func.cfg.graph.held(&key).is_some_and(|g| *g != fresh);
    let idom = (func.cfg.idom.held(&key)).is_some_and(|d| *d != dominators_of(&fresh));
    match (graph, idom) {
        (false, false) => Ok(()),
        (true, _) => Err(alloc::format!(
            "{}: the held successor graph is not the body's",
            func.name
        )),
        (_, true) => Err(alloc::format!(
            "{}: the held dominator tree is not the body's",
            func.name
        )),
    }
}

impl SuccGraph {
    /// The graph of `func` as it stands, built once per state of its block
    /// list and jump tables.
    pub(crate) fn current(func: &FunctionSsa) -> alloc::sync::Arc<Self> {
        let key = cfg_key(func);
        if let Some(held) = func.cfg.graph.held(&key) {
            return held;
        }
        let graph = alloc::sync::Arc::new(Self::new(func));
        func.cfg.graph.hold(key, graph.clone());
        graph
    }

    pub(crate) fn new(func: &FunctionSsa) -> Self {
        let n = func.blocks.len();
        let mut offsets: Vec<u32> = Vec::with_capacity(n + 1);
        let mut targets: Vec<BlockId> = Vec::with_capacity(n * 2);
        for block in &func.blocks {
            offsets.push(targets.len() as u32);
            let (cg, tables) = (&func.computed_goto_targets, &func.jump_tables);
            successors_into(&block.terminator, cg, tables, &mut targets);
        }
        offsets.push(targets.len() as u32);
        Self::from_lists(offsets, targets)
    }

    /// The graph whose node `b` has the `b`-th list's successors; node 0
    /// is the entry.
    #[cfg(test)]
    pub(crate) fn from_edges(succs: impl ExactSizeIterator<Item = Vec<BlockId>>) -> Self {
        let n = succs.len();
        let mut offsets: Vec<u32> = Vec::with_capacity(n + 1);
        let mut targets: Vec<BlockId> = Vec::with_capacity(n * 2);
        for list in succs {
            offsets.push(targets.len() as u32);
            targets.extend(list);
        }
        offsets.push(targets.len() as u32);
        Self::from_lists(offsets, targets)
    }

    /// The graph of the successor lists `targets[offsets[b]..offsets[b + 1]]`.
    fn from_lists(offsets: Vec<u32>, targets: Vec<BlockId>) -> Self {
        let n = offsets.len() - 1;
        let mut pred_counts: Vec<u32> = alloc::vec![0; n + 1];
        for &s in &targets {
            pred_counts[s as usize] += 1;
        }
        // Counting sort of the reversed edge set into CSR form.
        let mut pred_offsets: Vec<u32> = Vec::with_capacity(n + 1);
        let mut acc = 0u32;
        for c in &pred_counts[..n] {
            pred_offsets.push(acc);
            acc += c;
        }
        pred_offsets.push(acc);
        let mut fill = pred_offsets.clone();
        let mut preds: Vec<u32> = alloc::vec![0; targets.len()];
        for b in 0..n {
            for &s in &targets[offsets[b] as usize..offsets[b + 1] as usize] {
                preds[fill[s as usize] as usize] = b as u32;
                fill[s as usize] += 1;
            }
        }
        Self {
            offsets,
            targets,
            preds,
            pred_offsets,
        }
    }

    pub(crate) fn of(&self, b: BlockId) -> &[BlockId] {
        #[cfg(test)]
        EDGE_LIST_READS.with(|n| n.set(n.get() + 1));
        &self.targets[self.offsets[b as usize] as usize..self.offsets[b as usize + 1] as usize]
    }

    /// The graph's predecessors, as [`predecessors`] gives them.
    pub(crate) fn preds(&self) -> Preds {
        Preds {
            offsets: self.pred_offsets.clone(),
            preds: self.preds.clone(),
        }
    }

    pub(crate) fn preds_of(&self, b: BlockId) -> &[u32] {
        #[cfg(test)]
        EDGE_LIST_READS.with(|n| n.set(n.get() + 1));
        &self.preds
            [self.pred_offsets[b as usize] as usize..self.pred_offsets[b as usize + 1] as usize]
    }

    /// Depth-first postorder of the blocks reachable from the entry.
    pub(crate) fn postorder(&self) -> Vec<BlockId> {
        let n = self.offsets.len() - 1;
        let mut order: Vec<BlockId> = Vec::with_capacity(n);
        if n == 0 {
            return order;
        }
        let mut visited = alloc::vec![false; n];
        let mut stack: Vec<(BlockId, usize)> = Vec::new();
        visited[0] = true;
        stack.push((0, 0));
        while let Some(&(b, si)) = stack.last() {
            let succ = self.of(b);
            if si < succ.len() {
                stack.last_mut().unwrap().1 += 1;
                let s = succ[si];
                if !visited[s as usize] {
                    visited[s as usize] = true;
                    stack.push((s, 0));
                }
            } else {
                order.push(b);
                stack.pop();
            }
        }
        order
    }

    /// Visit order for a backward dataflow: every block once, starting
    /// in postorder so a block's successors are settled before it where
    /// the CFG is acyclic, with the blocks unreachable from the entry
    /// appended (they reach no reachable block, so their order is
    /// immaterial). Pop from the back.
    pub(crate) fn backward_worklist(&self) -> Vec<BlockId> {
        let n = self.offsets.len() - 1;
        let mut order = self.postorder();
        let mut seen = alloc::vec![false; n];
        for &b in &order {
            seen[b as usize] = true;
        }
        for (b, &reached) in seen.iter().enumerate() {
            if !reached {
                order.push(b as BlockId);
            }
        }
        order.reverse();
        order
    }

    /// Strongly connected components, one id per block, numbered in the
    /// order Tarjan closes them -- reverse topological order of the
    /// condensation, so an edge `c -> d` between distinct components has
    /// `id(d) < id(c)`. A forward relation therefore settles by walking
    /// the ids downward and a backward one by walking them upward, each
    /// in a single sweep. Blocks unreachable from the entry get their own
    /// components like any other. Iterative, so a deep CFG does not
    /// recurse.
    pub(crate) fn scc(&self) -> (Vec<u32>, usize) {
        let n = self.offsets.len() - 1;
        let mut comp = alloc::vec![u32::MAX; n];
        let mut ncomp = 0usize;
        if n == 0 {
            return (comp, 0);
        }
        // `index[b]` is b's DFS number plus one, 0 while unvisited.
        let mut index = alloc::vec![0u32; n];
        let mut low = alloc::vec![0u32; n];
        let mut on_stack = alloc::vec![false; n];
        let mut stack: Vec<BlockId> = Vec::new();
        let mut call: Vec<(BlockId, usize)> = Vec::new();
        let mut next = 1u32;
        for root in 0..n {
            if index[root] != 0 {
                continue;
            }
            index[root] = next;
            low[root] = next;
            next += 1;
            stack.push(root as BlockId);
            on_stack[root] = true;
            call.push((root as BlockId, 0));
            while let Some(&(b, si)) = call.last() {
                let succ = self.of(b);
                if si < succ.len() {
                    call.last_mut().unwrap().1 += 1;
                    let s = succ[si] as usize;
                    if index[s] == 0 {
                        index[s] = next;
                        low[s] = next;
                        next += 1;
                        stack.push(s as BlockId);
                        on_stack[s] = true;
                        call.push((s as BlockId, 0));
                    } else if on_stack[s] {
                        let bl = low[b as usize].min(index[s]);
                        low[b as usize] = bl;
                    }
                    continue;
                }
                call.pop();
                if low[b as usize] == index[b as usize] {
                    while let Some(m) = stack.pop() {
                        on_stack[m as usize] = false;
                        comp[m as usize] = ncomp as u32;
                        if m == b {
                            break;
                        }
                    }
                    ncomp += 1;
                }
                if let Some(&(parent, _)) = call.last() {
                    let pl = low[parent as usize].min(low[b as usize]);
                    low[parent as usize] = pl;
                }
            }
        }
        (comp, ncomp)
    }

    /// Blocks grouped by component id in CSR form: `(offsets, blocks)`
    /// with component `c` holding `blocks[offsets[c]..offsets[c + 1]]`.
    pub(crate) fn blocks_by_comp(comp: &[u32], ncomp: usize) -> (Vec<u32>, Vec<BlockId>) {
        let mut offsets = alloc::vec![0u32; ncomp + 1];
        for &c in comp {
            offsets[c as usize + 1] += 1;
        }
        for i in 0..ncomp {
            offsets[i + 1] += offsets[i];
        }
        let mut fill = offsets.clone();
        let mut blocks = alloc::vec![0 as BlockId; comp.len()];
        for (b, &c) in comp.iter().enumerate() {
            blocks[fill[c as usize] as usize] = b as BlockId;
            fill[c as usize] += 1;
        }
        (offsets, blocks)
    }
}

/// Sentinel for an undefined / unreachable immediate dominator.
const NO_BLOCK: BlockId = BlockId::MAX;

/// Depth-first postorder of the blocks reachable from the entry
/// (block 0). Blocks unreachable from the entry do not appear.
pub(crate) fn postorder(func: &FunctionSsa) -> Vec<BlockId> {
    SuccGraph::current(func).postorder()
}

/// Immediate dominator of every block, indexed by `BlockId`
/// (Cooper-Harvey-Kennedy iterative dominators, which handle
/// irreducible control flow from `goto`). `idom[entry] == entry`;
/// blocks unreachable from the entry get [`NO_BLOCK`].
/// Held with the successor graph's key, so a body unchanged since the last
/// call shares its tree.
pub(crate) fn dominators(func: &FunctionSsa) -> alloc::sync::Arc<Vec<BlockId>> {
    let key = cfg_key(func);
    if let Some(held) = func.cfg.idom.held(&key) {
        return held;
    }
    let idom = alloc::sync::Arc::new(dominators_of(&SuccGraph::current(func)));
    func.cfg.idom.hold(key, idom.clone());
    idom
}

/// [`post_dominators_of`]' entry for a block post-dominated by the exit alone.
pub(crate) const EXIT: BlockId = BlockId::MAX - 1;

/// [`post_dominators_of`] `func`'s successor graph.
#[cfg(test)]
pub(crate) fn post_dominators(func: &FunctionSsa) -> Vec<BlockId> {
    post_dominators_of(&SuccGraph::current(func))
}

/// Immediate post-dominator of every block of `graph`: the dominators of
/// the reversed graph rooted at an exit every returning block reaches.
/// [`EXIT`] for a block post-dominated by that exit alone, [`NO_BLOCK`]
/// for one that reaches no exit.
pub(crate) fn post_dominators_of(graph: &SuccGraph) -> Vec<BlockId> {
    let n = graph.offsets.len() - 1;
    // The reversed graph: node 0 is the exit, whose successors are the
    // blocks with none; block `b` is node `b + 1`, whose successors are
    // its predecessors.
    let mut offsets: Vec<u32> = Vec::with_capacity(n + 2);
    let mut targets: Vec<BlockId> = Vec::with_capacity(graph.preds.len() + n);
    offsets.push(0);
    targets.extend(
        (0..n as BlockId)
            .filter(|&b| graph.of(b).is_empty())
            .map(|b| b + 1),
    );
    for s in 0..n as BlockId {
        offsets.push(targets.len() as u32);
        targets.extend(graph.preds_of(s).iter().map(|&p| p + 1));
    }
    offsets.push(targets.len() as u32);
    let ipdom = dominators_of(&SuccGraph::from_lists(offsets, targets));
    (1..=n)
        .map(|v| match ipdom[v] {
            NO_BLOCK => NO_BLOCK,
            0 => EXIT,
            p => p - 1,
        })
        .collect()
}

/// [`dominators`] over a successor graph already built: the semi-NCA
/// algorithm (Georgiadis, "Linear-Time Algorithms for Dominators and
/// Related Problems", 2005). Semidominators come from one pass over the
/// depth-first numbering with path compression, and each immediate
/// dominator from a climb of the tree built so far. The iterative scheme
/// this replaces walked up the tree once for every predecessor of a merge,
/// the square of the block count for a chain of blocks that all jump to
/// one.
pub(crate) fn dominators_of(graph: &SuccGraph) -> Vec<BlockId> {
    const UNSEEN: u32 = u32::MAX;
    let n = graph.offsets.len() - 1;
    let mut idom = alloc::vec![NO_BLOCK; n];
    if n == 0 {
        return idom;
    }
    // Depth-first preorder from the entry: each block's number, the block
    // of each number, and each number's parent in the search tree.
    let mut number = alloc::vec![UNSEEN; n];
    let mut block: Vec<BlockId> = alloc::vec![0];
    let mut parent: Vec<u32> = alloc::vec![0];
    let mut stack: Vec<(BlockId, usize)> = alloc::vec![(0, 0)];
    number[0] = 0;
    while let Some(top) = stack.last_mut() {
        let (b, at) = *top;
        let Some(&s) = graph.of(b).get(at) else {
            stack.pop();
            continue;
        };
        top.1 += 1;
        if number[s as usize] == UNSEEN {
            number[s as usize] = block.len() as u32;
            parent.push(number[b as usize]);
            block.push(s);
            stack.push((s, 0));
        }
    }
    let m = block.len();
    // By number. `semi`: the semidominator. `above` and `least` are the
    // link-eval forest: a linked vertex's ancestor in it, and the vertex
    // of least semidominator on the compressed path to that ancestor.
    let mut semi: Vec<u32> = (0..m as u32).collect();
    let mut least: Vec<u32> = (0..m as u32).collect();
    let mut above = alloc::vec![UNSEEN; m];
    let mut path: Vec<u32> = Vec::new();
    for w in (1..m).rev() {
        for &p in graph.preds_of(block[w]) {
            let v = number[p as usize];
            if v == UNSEEN {
                continue;
            }
            let mut u = v;
            if above[v as usize] != UNSEEN {
                // Compress the path from `v`, top down.
                let mut x = v;
                while above[above[x as usize] as usize] != UNSEEN {
                    path.push(x);
                    x = above[x as usize];
                }
                for y in path.drain(..).rev() {
                    let a = above[y as usize];
                    if semi[least[a as usize] as usize] < semi[least[y as usize] as usize] {
                        least[y as usize] = least[a as usize];
                    }
                    above[y as usize] = above[a as usize];
                }
                u = least[v as usize];
            }
            semi[w] = semi[w].min(semi[u as usize]);
        }
        above[w] = parent[w];
    }
    // In preorder, a vertex's immediate dominator is the nearest ancestor
    // of its parent in the dominator tree numbered at or below its
    // semidominator.
    let mut up = alloc::vec![0u32; m];
    for w in 1..m {
        let mut d = parent[w];
        while d > semi[w] {
            d = up[d as usize];
        }
        up[w] = d;
        idom[block[w] as usize] = block[d as usize];
    }
    idom[0] = 0;
    idom
}

/// Entry / exit numbering of the immediate-dominator forest, so an
/// ancestor test is two comparisons instead of a walk up the chain.
/// A per-edge query against the walk costs the tree depth, which on a
/// long chain of sequential regions is the block count.
pub(crate) struct DomOrder {
    /// Preorder entry number per block; `u32::MAX` for a block the
    /// forest walk never reached (no valid immediate dominator).
    tin: Vec<u32>,
    /// Exit number: the largest `tin` in the block's subtree.
    tout: Vec<u32>,
}

impl DomOrder {
    pub(crate) fn build(idom: &[BlockId]) -> Self {
        let n = idom.len();
        // Children per block, plus the roots: a block whose immediate
        // dominator is absent or itself heads its own tree.
        let mut child_head: Vec<u32> = alloc::vec![u32::MAX; n];
        let mut child_next: Vec<u32> = alloc::vec![u32::MAX; n];
        let mut roots: Vec<BlockId> = Vec::new();
        for b in (0..n).rev() {
            let up = idom[b];
            if up == NO_BLOCK || up as usize == b || up as usize >= n {
                roots.push(b as BlockId);
            } else {
                child_next[b] = child_head[up as usize];
                child_head[up as usize] = b as u32;
            }
        }
        let mut tin = alloc::vec![u32::MAX; n];
        let mut tout = alloc::vec![0u32; n];
        let mut clock = 0u32;
        let mut stack: Vec<(BlockId, bool)> = Vec::new();
        for &r in &roots {
            stack.push((r, false));
            while let Some((b, done)) = stack.pop() {
                if done {
                    tout[b as usize] = clock - 1;
                    continue;
                }
                if tin[b as usize] != u32::MAX {
                    continue; // a cycle in `idom` reaches this twice
                }
                tin[b as usize] = clock;
                clock += 1;
                stack.push((b, true));
                let mut c = child_head[b as usize];
                while c != u32::MAX {
                    stack.push((c as BlockId, false));
                    c = child_next[c as usize];
                }
            }
        }
        DomOrder { tin, tout }
    }

    /// Whether block `a` dominates block `b`.
    pub(crate) fn dominates(&self, a: BlockId, b: BlockId, idom: &[BlockId]) -> bool {
        if a == b {
            return true;
        }
        let (ta, tb) = (self.tin[a as usize], self.tin[b as usize]);
        if ta != u32::MAX && tb != u32::MAX && ta < tb && tb <= self.tout[a as usize] {
            return true;
        }
        // A chain that breaks before the entry block leaves the walk
        // short of it; the entry still dominates every reachable block.
        a == 0 && idom[b as usize] != NO_BLOCK
    }
}

/// Walk two finger pointers up the partial dominator tree until they
/// meet, the block with the smaller postorder number climbing first.
#[cfg(test)]
fn intersect(mut b1: BlockId, mut b2: BlockId, idom: &[BlockId], po_num: &[usize]) -> BlockId {
    while b1 != b2 {
        while po_num[b1 as usize] < po_num[b2 as usize] {
            b1 = idom[b1 as usize];
        }
        while po_num[b2 as usize] < po_num[b1 as usize] {
            b2 = idom[b2 as usize];
        }
    }
    b1
}

/// Dominance frontier of every block (Cytron et al.): the set of
/// blocks where a definition in this block stops dominating, i.e.
/// the phi-placement candidates. Indexed by `BlockId`.
pub(crate) fn dominance_frontiers(func: &FunctionSsa, idom: &[BlockId]) -> Vec<BTreeSet<BlockId>> {
    let n = func.blocks.len();
    let preds = predecessors(func);
    let mut df: Vec<BTreeSet<BlockId>> = alloc::vec![BTreeSet::new(); n];
    for b in 0..n {
        if preds[b].len() < 2 || idom[b] == NO_BLOCK {
            continue;
        }
        for &p in &preds[b] {
            if idom[p as usize] == NO_BLOCK {
                continue;
            }
            // A block that holds `b` already was climbed through for another
            // predecessor, to `b`'s dominator: the rest of the way is done.
            let mut runner = p;
            while runner != idom[b] && df[runner as usize].insert(b as BlockId) {
                runner = idom[runner as usize];
            }
        }
    }
    df
}

/// Blocks where each promotable slot needs a phi: the iterated
/// dominance frontier of the slot's definition blocks (every block
/// holding a `StoreLocal` to it). Standard worklist closure -- a
/// freshly placed phi is itself a definition, so its block re-enters
/// the frontier walk.
///
/// `live` is the caller's live-in analysis over a slot set that
/// contains `promotable`; the dataflow decomposes per slot, so a
/// superset analysis answers `promotable`'s queries unchanged.
pub(crate) fn phi_placement(
    func: &FunctionSsa,
    promotable: &BTreeSet<i64>,
    df: &[BTreeSet<BlockId>],
    live: &SlotLiveIn,
) -> alloc::collections::BTreeMap<i64, BTreeSet<BlockId>> {
    use alloc::collections::BTreeMap;
    // Definition blocks per slot.
    let mut def_blocks: BTreeMap<i64, BTreeSet<BlockId>> = BTreeMap::new();
    for (b, block) in func.blocks.iter().enumerate() {
        for inst in &func.insts[block.inst_range.start as usize..block.inst_range.end as usize] {
            if let Inst::StoreLocal { disp: 0, off, .. } = inst
                && promotable.contains(off)
            {
                def_blocks.entry(*off).or_default().insert(b as BlockId);
            }
        }
    }
    // Pruned SSA: a phi is placed at an iterated-dominance-frontier
    // block only where the slot is live on entry. Minimal SSA (the
    // frontier walk alone) also places a phi at a join a body-local
    // value reaches but does not escape; that phi has a predecessor
    // where the slot is undefined, so it carries an incomplete
    // `incoming` and the per-arch lowering reads stack residue on the
    // first traversal of that edge.
    let mut result: BTreeMap<i64, BTreeSet<BlockId>> = BTreeMap::new();
    for (slot, defs) in &def_blocks {
        let mut worklist: Vec<BlockId> = defs.iter().copied().collect();
        let mut phis: BTreeSet<BlockId> = BTreeSet::new();
        while let Some(b) = worklist.pop() {
            for &frontier in &df[b as usize] {
                if live.contains(frontier, *slot) && phis.insert(frontier) {
                    worklist.push(frontier);
                }
            }
        }
        if !phis.is_empty() {
            result.insert(*slot, phis);
        }
    }
    result
}

/// Per-block live-in sets over promotable slots, indexed by each slot's
/// rank in the analyzed slot set.
pub(crate) struct SlotLiveIn {
    rank: alloc::collections::BTreeMap<i64, usize>,
    sets: LiveInSets,
}

enum LiveInSets {
    /// A bit row a block: `bits[b * words .. (b + 1) * words]` is block
    /// `b`'s set.
    Rows { words: usize, bits: Vec<u64> },
    /// The ranks live into each block, ascending.
    Lists(Vec<Vec<u32>>),
}

impl SlotLiveIn {
    pub(crate) fn contains(&self, block: BlockId, slot: i64) -> bool {
        let Some(&r) = self.rank.get(&slot) else {
            return false;
        };
        match &self.sets {
            LiveInSets::Rows { words, bits } => {
                bits[block as usize * words + r / 64] & (1u64 << (r % 64)) != 0
            }
            LiveInSets::Lists(lists) => lists[block as usize].binary_search(&(r as u32)).is_ok(),
        }
    }
}

/// Per-block escape state of the candidate slots whose address is
/// taken. A slot has escaped at a point when a `LocalAddr` of it can
/// have executed on some path from the entry: a pointer to it exists
/// from there on, so a call, a store through a pointer or an inline
/// asm may write it and its loads read memory. Before that point the
/// slot's only writes are its `StoreLocal`s, and a load reads the
/// reaching definition like a load of an address-free slot.
///
/// Forward may-analysis over the CFG: a block's entry state is the
/// union of its predecessors' exit states, back edges included, so a
/// `LocalAddr` in a loop body reaches the loads above it on the next
/// iteration; a `LocalAddr` sets the state for the rest of its block.
/// A slot no read `LocalAddr` names is not tracked and never escapes: a
/// `LocalAddr` nothing reads, as a spliced call leaves for an argument it
/// passed by address, makes no pointer.
struct SlotEscape {
    rank: alloc::collections::BTreeMap<i64, usize>,
    words: usize,
    entry: Vec<u64>,
}

impl SlotEscape {
    fn new(func: &FunctionSsa, candidates: &BTreeSet<i64>) -> Self {
        let nblocks = func.blocks.len();
        let mut rank: alloc::collections::BTreeMap<i64, usize> =
            alloc::collections::BTreeMap::new();
        let uses = super::operands::compute_use_counts(func);
        for (v, inst) in func.insts.iter().enumerate() {
            if let Inst::LocalAddr(off) = inst
                && candidates.contains(off)
                && uses.get(v).is_none_or(|&n| n > 0)
            {
                let next = rank.len();
                rank.entry(*off).or_insert(next);
            }
        }
        let words = rank.len().div_ceil(64).max(1);
        let mut entry: Vec<u64> = alloc::vec![0; nblocks * words];
        if rank.is_empty() {
            return Self { rank, words, entry };
        }
        // gen_set[B]: slots whose address block B takes.
        let mut gen_set: Vec<u64> = alloc::vec![0; nblocks * words];
        for (b, block) in func.blocks.iter().enumerate() {
            for inst in &func.insts[block.inst_range.start as usize..block.inst_range.end as usize]
            {
                if let Inst::LocalAddr(off) = inst
                    && let Some(&r) = rank.get(off)
                {
                    gen_set[b * words + r / 64] |= 1u64 << (r % 64);
                }
            }
        }
        // Reverse postorder off a worklist that re-queues a block's
        // successors when its entry state grows.
        let graph = SuccGraph::current(func);
        let mut worklist: Vec<BlockId> = graph.postorder();
        let mut queued: Vec<bool> = alloc::vec![false; nblocks];
        for &b in &worklist {
            queued[b as usize] = true;
        }
        let mut exit: Vec<u64> = alloc::vec![0; words];
        while let Some(b) = worklist.pop() {
            let bi = b as usize;
            queued[bi] = false;
            for w in 0..words {
                exit[w] = entry[bi * words + w] | gen_set[bi * words + w];
            }
            for &s in graph.of(b) {
                let si = s as usize;
                let mut grew = false;
                for w in 0..words {
                    let merged = entry[si * words + w] | exit[w];
                    if merged != entry[si * words + w] {
                        entry[si * words + w] = merged;
                        grew = true;
                    }
                }
                if grew && !queued[si] {
                    queued[si] = true;
                    worklist.push(s);
                }
            }
        }
        Self { rank, words, entry }
    }

    /// Whether a `LocalAddr` of `slot` exists: its stores stay in
    /// memory.
    fn escapes(&self, slot: i64) -> bool {
        self.rank.contains_key(&slot)
    }

    fn cursor(&self) -> EscapeCursor<'_> {
        EscapeCursor {
            escape: self,
            state: alloc::vec![0; self.words],
        }
    }
}

/// The escape state at a position inside a block, advanced over the
/// block's instructions in tape order.
struct EscapeCursor<'a> {
    escape: &'a SlotEscape,
    state: Vec<u64>,
}

impl EscapeCursor<'_> {
    /// Position the cursor at the head of `block`.
    fn enter(&mut self, block: BlockId) {
        let words = self.escape.words;
        let b = block as usize;
        self.state
            .copy_from_slice(&self.escape.entry[b * words..(b + 1) * words]);
    }

    /// Advance past `inst`.
    fn step(&mut self, inst: &Inst) {
        if let Inst::LocalAddr(off) = inst
            && let Some(&r) = self.escape.rank.get(off)
        {
            self.state[r / 64] |= 1u64 << (r % 64);
        }
    }

    /// Whether `slot` may have escaped at the current position.
    fn escaped(&self, slot: i64) -> bool {
        match self.escape.rank.get(&slot) {
            Some(&r) => self.state[r / 64] & (1u64 << (r % 64)) != 0,
            None => false,
        }
    }
}

/// Per-block live-in sets over promotable slots. A slot is live on
/// entry to a block when some path from there reaches a `LoadLocal` of
/// the slot before a `StoreLocal` overwrites it. Standard backward
/// live-variable dataflow with each store treated as a full
/// definition. A load at a point where the slot may have escaped reads
/// memory rather than the promoted value and is not a use here.
///
/// A slot outside `whole` may be left out of a block no store of it
/// reaches: phi placement asks only at the frontiers of its stores, and
/// such a block carries an indeterminate value back to the entry. The
/// lists leave it out: a read ahead of every store in each of many
/// disjoint regions would otherwise be live across all the regions before
/// it.
///
/// Blocks are visited in postorder (every successor before its
/// predecessors where the CFG is acyclic) off a worklist that re-queues
/// a block's predecessors when its live-in grows, so the iteration
/// count tracks loop depth rather than the block count.
fn slot_live_in_sets(
    func: &FunctionSsa,
    promotable: &BTreeSet<i64>,
    escape: &SlotEscape,
    whole: &BTreeSet<i64>,
) -> SlotLiveIn {
    slot_live_in_sets_within(func, promotable, escape, whole, ROWS_MAX)
}

/// The words of bit rows a function's liveness takes without asking
/// whether the sets are sparse: 8 MiB a table.
pub(crate) const ROWS_MAX: usize = 1 << 20;

/// [`slot_live_in_sets`], with the rows taken unasked up to `rows_max`
/// words. Past it the sets are sought slot by slot first, which costs what
/// they hold: a function of thousands of block-scoped locals, each live in
/// a few of its thousands of blocks, has sets a thousandth the size of its
/// rows. Where the sets hold more than the rows would, the rows stand.
fn slot_live_in_sets_within(
    func: &FunctionSsa,
    promotable: &BTreeSet<i64>,
    escape: &SlotEscape,
    whole: &BTreeSet<i64>,
    rows_max: usize,
) -> SlotLiveIn {
    let nblocks = func.blocks.len();
    let rank: alloc::collections::BTreeMap<i64, usize> = promotable
        .iter()
        .enumerate()
        .map(|(i, &s)| (s, i))
        .collect();
    let n = promotable.len();
    let words = n.div_ceil(64).max(1);
    // Per slot, the blocks with an upward-exposed load of it (one before
    // any store of the slot in the block) and the blocks that store it.
    let mut exposed: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); n];
    let mut stores: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); n];
    let mut cursor = escape.cursor();
    for (b, block) in func.blocks.iter().enumerate() {
        let b = b as BlockId;
        cursor.enter(b);
        for inst in &func.insts[block.inst_range.start as usize..block.inst_range.end as usize] {
            cursor.step(inst);
            match inst {
                Inst::LoadLocal { disp: 0, off, .. } => {
                    if let Some(&r) = rank.get(off)
                        && stores[r].last() != Some(&b)
                        && exposed[r].last() != Some(&b)
                        && !cursor.escaped(*off)
                    {
                        exposed[r].push(b);
                    }
                }
                Inst::StoreLocal { disp: 0, off, .. } => {
                    if let Some(&r) = rank.get(off)
                        && stores[r].last() != Some(&b)
                    {
                        stores[r].push(b);
                    }
                }
                _ => {}
            }
        }
    }
    let graph = SuccGraph::current(func);
    let rows = nblocks.saturating_mul(words);
    if rows > rows_max {
        let (comp, _) = graph.scc();
        // Per slot, one past the latest component a store of it is in; a
        // block of a component from there on is past every store.
        let reach: Vec<u32> = (promotable.iter().zip(&stores))
            .map(|(s, at)| match whole.contains(s) {
                true => u32::MAX,
                false => at.iter().map(|&b| comp[b as usize] + 1).max().unwrap_or(0),
            })
            .collect();
        let cut = Reach {
            comp: &comp,
            reach: &reach,
        };
        if let Some((lists, _)) =
            slot_live_lists(&graph, nblocks, &exposed, &stores, rows, false, Some(cut))
        {
            let sets = LiveInSets::Lists(lists);
            return SlotLiveIn { rank, sets };
        }
    }
    // gen_set[B]: the slots exposed in B. kill[B]: the slots stored in B.
    let mut gen_set: Vec<u64> = alloc::vec![0; nblocks * words];
    let mut kill: Vec<u64> = alloc::vec![0; nblocks * words];
    for r in 0..n {
        for &b in &exposed[r] {
            gen_set[b as usize * words + r / 64] |= 1u64 << (r % 64);
        }
        for &b in &stores[r] {
            kill[b as usize * words + r / 64] |= 1u64 << (r % 64);
        }
    }
    let mut live_in: Vec<u64> = alloc::vec![0; nblocks * words];
    let mut queued: Vec<bool> = alloc::vec![true; nblocks];
    let mut worklist: Vec<BlockId> = graph.backward_worklist();
    let mut acc: Vec<u64> = alloc::vec![0; words];
    while let Some(b) = worklist.pop() {
        let bi = b as usize;
        queued[bi] = false;
        acc.copy_from_slice(&gen_set[bi * words..(bi + 1) * words]);
        for &s in graph.of(b) {
            let si = s as usize;
            for w in 0..words {
                acc[w] |= live_in[si * words + w] & !kill[bi * words + w];
            }
        }
        let cur = &mut live_in[bi * words..(bi + 1) * words];
        if cur != acc.as_slice() {
            cur.copy_from_slice(&acc);
            for &p in graph.preds_of(b) {
                if !queued[p as usize] {
                    queued[p as usize] = true;
                    worklist.push(p);
                }
            }
        }
    }
    let sets = LiveInSets::Rows {
        words,
        bits: live_in,
    };
    SlotLiveIn { rank, sets }
}

/// Per block its component of the condensation, numbered so an edge
/// never leads to a larger one, and per slot the first component no
/// store of it reaches.
#[derive(Clone, Copy)]
pub(crate) struct Reach<'a> {
    comp: &'a [u32],
    reach: &'a [u32],
}

impl Reach<'_> {
    fn past(&self, r: usize, b: usize) -> bool {
        self.comp[b] >= self.reach[r]
    }
}

/// The ranks of the slots in a set, ascending, for each block.
pub(crate) type SlotLists = Vec<Vec<u32>>;

/// The live-in sets as a list of ranks a block and, with `outs`, the
/// live-out sets as well, or `None` once they hold more than `most`
/// members. `exposed[r]` are the blocks that load slot `r` ahead of any
/// store of it and `stores[r]` the blocks that store it. A slot is live
/// into the blocks its exposed loads are in and, back from each of those,
/// out of every predecessor and into each that does not store it: the
/// least fixed point the rows' dataflow reaches, one slot at a time.
/// With `cut`, the walk stops at a block past every store of the slot.
pub(crate) fn slot_live_lists(
    graph: &SuccGraph,
    nblocks: usize,
    exposed: &[Vec<BlockId>],
    stores: &[Vec<BlockId>],
    most: usize,
    outs: bool,
    cut: Option<Reach<'_>>,
) -> Option<(SlotLists, SlotLists)> {
    let past = |r: usize, b: usize| cut.is_some_and(|c| c.past(r, b));
    let mut ins: Vec<Vec<u32>> = alloc::vec![Vec::new(); nblocks];
    let mut out: Vec<Vec<u32>> = alloc::vec![Vec::new(); if outs { nblocks } else { 0 }];
    // The slot, by rank plus one, each block was last marked for.
    let mut stored: Vec<u32> = alloc::vec![0; nblocks];
    let mut live: Vec<u32> = alloc::vec![0; nblocks];
    let mut left: Vec<u32> = alloc::vec![0; if outs { nblocks } else { 0 }];
    let mut work: Vec<BlockId> = Vec::new();
    let mut members = 0usize;
    for r in 0..exposed.len() {
        let mark = r as u32 + 1;
        for &b in &stores[r] {
            stored[b as usize] = mark;
        }
        for &b in exposed[r].iter().filter(|&&b| !past(r, b as usize)) {
            live[b as usize] = mark;
            ins[b as usize].push(r as u32);
            work.push(b);
        }
        members += work.len();
        while let Some(b) = work.pop() {
            for &p in graph.preds_of(b) {
                let p = p as usize;
                if outs && left[p] != mark {
                    left[p] = mark;
                    out[p].push(r as u32);
                    members += 1;
                }
                if stored[p] != mark && live[p] != mark && !past(r, p) {
                    live[p] = mark;
                    ins[p].push(r as u32);
                    work.push(p as BlockId);
                    members += 1;
                }
            }
        }
        if members > most {
            return None;
        }
    }
    Some((ins, out))
}

// TODO: per-arch lowering of `Inst::Phi`: IR position is a no-op;
// each block's terminator emits the predecessor-exit moves for the
// phis at every CFG successor's head, using the parallel-copy /
// cycle-breaking helper that handles call-arg materialization.
/// Inject one `Inst::Phi` per phi-needing slot at the head of each
/// phi block, returning a `(block, slot) -> phi value id` map the
/// renamer fills with reaching values from each predecessor.
///
/// `phi_slot_kind` is the merged value's `LoadKind` per slot: a
/// full-width slot uses `LoadKind::I64`; a narrow-load slot uses
/// that load's kind (the rename's narrow-load extension then sits
/// on top of the phi value).
///
/// The rewrite rebuilds `func.insts`, `func.inst_src`, every
/// `Block::inst_range`, every operand, and every terminator via a
/// single `value_remap[old_id] = new_id`
/// pass so existing `ValueId` references remain consistent. The
/// phis added at a block's head occupy the first slots of its new
/// `inst_range`; their order is the iteration order of the per-slot
/// `BTreeSet` for stable output.
pub(crate) fn insert_phis(
    func: &mut FunctionSsa,
    phi_blocks: &alloc::collections::BTreeMap<i64, BTreeSet<BlockId>>,
    phi_slot_kind: &alloc::collections::BTreeMap<i64, LoadKind>,
) -> alloc::collections::BTreeMap<(BlockId, i64), ValueId> {
    use alloc::collections::BTreeMap;

    let n_blocks = func.blocks.len();
    let mut per_block: Vec<Vec<(i64, LoadKind)>> = alloc::vec![Vec::new(); n_blocks];
    for (slot, blocks) in phi_blocks {
        let kind = phi_slot_kind.get(slot).copied().unwrap_or(LoadKind::I64);
        for &b in blocks {
            per_block[b as usize].push((*slot, kind));
        }
    }

    if per_block.iter().all(Vec::is_empty) {
        return BTreeMap::new();
    }
    // A phi merging a `float` slot carries the F32 LoadKind; its result is
    // single-precision (C99 6.3.1.8).
    let heads = per_block
        .iter()
        .map(|phis| {
            phis.iter()
                .map(|&(_, kind)| {
                    let phi = Inst::Phi {
                        incoming: Vec::new(),
                        kind,
                    };
                    (phi, matches!(kind, LoadKind::F32))
                })
                .collect()
        })
        .collect();
    let ids = rebuild_tape(func, heads, None);
    let mut phi_id_at: BTreeMap<(BlockId, i64), ValueId> = BTreeMap::new();
    for (b, phis) in per_block.iter().enumerate() {
        for (&(slot, _), &id) in phis.iter().zip(&ids[b]) {
            phi_id_at.insert((b as BlockId, slot), id);
        }
    }
    phi_id_at
}

/// The local slots holding a value no `StoreLocal` writes: the
/// indirect-result address and a by-value aggregate parameter's copy,
/// which the prologue stores, and a call's aggregate result temporary.
fn filled_locals(func: &FunctionSsa) -> BTreeSet<i64> {
    let calls = func.insts.iter().filter_map(|inst| match inst {
        Inst::Call { call, .. } | Inst::CallIndirect { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands { ret_slot_local, .. } = &**call;
            Some(*ret_slot_local)
        }
        _ => None,
    });
    calls
        .chain(func.param_local_slots.iter().copied())
        .chain([func.indirect_result_slot])
        .filter(|&s| s < 0)
        .collect()
}

/// Make each `Inst::Undef` an instruction or a terminator reads the
/// constant zero, which suits every kind and register file, ahead of
/// allocation; a store of one to a frame slot goes. One only phis read stays: its edges move nothing and keep
/// it unplaced. So does the vector under the low half of a pair
/// ([`super::vector_slots::pair_low`]) or under any run of inserts writing
/// every byte ([`super::vector_slots::covered_bottom`]).
pub(crate) fn zero_read_undefs(func: &mut FunctionSsa) -> bool {
    undefine_covered_zeros(func);
    if !func.insts.iter().any(|i| matches!(i, Inst::Undef)) {
        return false;
    }
    drop_undefined_stores(func);
    let counts = super::operands::compute_use_counts(func);
    let reads = super::operands::operands_read(func, &counts);
    let lows: BTreeSet<ValueId> = func
        .insts
        .iter()
        .filter_map(|inst| {
            super::vector_slots::pair_low(func, &counts, inst)
                .or_else(|| super::vector_slots::covered_bottom(func, &counts, inst))
        })
        .collect();
    let mut read = alloc::vec![false; func.insts.len()];
    let mut mark = |v: ValueId| {
        if let Some(r) = read.get_mut(v as usize) {
            *r = true;
        }
    };
    for (v, (inst, &live)) in func.insts.iter().zip(&reads).enumerate() {
        match inst {
            _ if !live => {}
            Inst::Phi { .. } => {}
            Inst::VecInsert { value, .. } if lows.contains(&(v as ValueId)) => mark(*value),
            _ => inst.for_each_operand(&mut mark),
        }
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(&mut mark);
    }
    let mut changed = false;
    for (v, read) in read.into_iter().enumerate() {
        if read && matches!(func.insts[v], Inst::Undef) {
            func.insts[v] = Inst::Imm(0);
            changed = true;
        }
    }
    changed
}

/// Drop each store of an undefined value to a frame slot: it leaves the
/// object indeterminate, which whatever the object held already is.
fn drop_undefined_stores(func: &mut FunctionSsa) {
    if !func.insts.iter().any(|i| matches!(i, Inst::Undef)) {
        return;
    }
    let counts = super::operands::compute_use_counts(func);
    for v in 0..func.insts.len() {
        if let Inst::StoreLocal {
            value,
            volatile: false,
            ..
        } = func.insts[v]
            && matches!(func.insts.get(value as usize), Some(Inst::Undef))
            && counts.get(v) == Some(&0)
        {
            func.insts[v] = Inst::Imm(0);
        }
    }
}

/// A zero the bottom of a run of inserts writing every byte reads, and
/// nothing else, as `Inst::Undef`: the run overwrites it everywhere.
fn undefine_covered_zeros(func: &mut FunctionSsa) {
    if !func
        .insts
        .iter()
        .any(|i| matches!(i, Inst::VecInsert { .. }))
    {
        return;
    }
    let counts = super::operands::compute_use_counts(func);
    let zeros: Vec<ValueId> = func
        .insts
        .iter()
        .enumerate()
        .filter(|&(v, _)| counts[v] > 0)
        .filter_map(|(_, inst)| {
            super::vector_slots::pair_low(func, &counts, inst)
                .or_else(|| super::vector_slots::covered_bottom(func, &counts, inst))
        })
        .filter_map(|low| match func.insts[low as usize] {
            Inst::VecInsert { vec, .. }
                if matches!(func.insts[vec as usize], Inst::Imm(0))
                    && counts[vec as usize] == 1 =>
            {
                Some(vec)
            }
            _ => None,
        })
        .collect();
    for z in zeros {
        func.insts[z as usize] = Inst::Undef;
    }
}

/// Place the blockless instruction `v` at the end of the entry block, past
/// the parameter reads that open it.
fn move_into_entry(func: &mut FunctionSsa, v: ValueId) {
    let heads = alloc::vec![Vec::new(); func.blocks.len()];
    rebuild_tape(func, heads, Some(v));
}

/// Rebuild the tape in block order with `heads[b]`, each instruction with
/// its f32 flag, at the head of block `b`, and the blockless `entry` at the
/// end of block 0. Every operand, terminator, accumulator and relocation
/// key follows its instruction; an instruction no block holds is dropped.
/// Returns the ids of the head instructions by block.
fn rebuild_tape(
    func: &mut FunctionSsa,
    heads: Vec<Vec<(Inst, bool)>>,
    entry: Option<ValueId>,
) -> Vec<Vec<ValueId>> {
    enum Item {
        Old(ValueId),
        Head(Inst, bool),
    }
    let mut order: Vec<Item> = Vec::with_capacity(func.insts.len());
    let mut head_ids: Vec<Vec<ValueId>> = alloc::vec![Vec::new(); heads.len()];
    for (b_idx, block_heads) in heads.into_iter().enumerate() {
        let range = func.blocks[b_idx].inst_range.clone();
        let new_start = order.len() as u32;
        for (inst, f32) in block_heads {
            head_ids[b_idx].push(order.len() as ValueId);
            order.push(Item::Head(inst, f32));
        }
        order.extend(range.map(Item::Old));
        order.extend(entry.filter(|_| b_idx == 0).map(Item::Old));
        func.blocks[b_idx].inst_range = new_start..order.len() as u32;
    }
    let mut value_remap: Vec<ValueId> = alloc::vec![NO_VALUE; func.insts.len()];
    let mut tape = super::tape::Rebuild::with_capacity(order.len());
    for item in order {
        match item {
            Item::Old(old) => {
                let inst = func.insts[old as usize].clone();
                value_remap[old as usize] = tape.keep(func, old, inst);
            }
            Item::Head(inst, f32) => {
                tape.add(inst, crate::c5::ir::InstSrc::default(), f32);
            }
        }
    }

    let remap = |op: &mut ValueId| {
        if *op != NO_VALUE && (*op as usize) < value_remap.len() {
            *op = value_remap[*op as usize];
        }
    };
    for inst in tape.insts_mut() {
        inst.for_each_operand_mut(remap);
    }
    for block in func.blocks.iter_mut() {
        block.terminator.for_each_operand_mut(remap);
    }
    tape.install(func);
    head_ids
}

/// True when every `LoadLocal` / `StoreLocal` against `slot` uses the
/// full 8-byte width. Sub-width slots carry truncation / extension
/// semantics that promoting to a plain value reference would drop, so
/// they stay in memory until the rename models the width.
/// Only full-width slots are promoted. A narrowing store leaves the
/// frame slot holding the truncated value while the source register
/// keeps its full width; the matching load re-extends from the slot
/// (C99 6.5.16.1p2 conversion is realized by the StoreLocal /
/// LoadLocal width pair, not by the stored register). Redirecting the
/// load to the stored value would skip that truncate-then-extend, so
/// sub-width slots stay in memory until the rewrite can materialize
/// the extension at each use.
/// Per-slot access summary: everything the promotion filters need
/// about one slot's `LoadLocal` / `StoreLocal` traffic. Collected for
/// every promotable slot in one pass over the instruction tape
/// ([`slot_accesses`]) so the filters cost O(insts) in total rather
/// than one tape scan per slot.
#[derive(Default)]
struct SlotAccess {
    has_load: bool,
    has_store: bool,
    /// First load / store kind seen and whether every later one matched.
    load_kind: Option<LoadKind>,
    load_kind_uniform: bool,
    store_kind: Option<StoreKind>,
    store_kind_uniform: bool,
    /// Set when any access uses an FP kind.
    fp_kind_access: bool,
    /// A store whose value operand is not an FP-producing instruction.
    int_store: bool,
    /// Width-tagged FP store kind (`F32` stays `F32`, anything else is
    /// `F64`), and whether every FP store agreed on it.
    fp_store_kind: Option<LoadKind>,
    fp_store_kind_uniform: bool,
    fp_load: bool,
    non_fp_load: bool,
    fp_load_kind: Option<LoadKind>,
    fp_load_kind_uniform: bool,
    /// An access at a kind other than `I64` / `F64`.
    not_8_byte: bool,
    /// A single-precision value stored.
    single_store: bool,
}

impl SlotAccess {
    fn new() -> Self {
        Self {
            load_kind_uniform: true,
            store_kind_uniform: true,
            fp_store_kind_uniform: true,
            fp_load_kind_uniform: true,
            ..Default::default()
        }
    }
}

/// One tape pass collecting [`SlotAccess`] for every slot in `slots`.
/// A load at a point where the slot may have escaped keeps reading
/// memory and is left out of the summary.
fn slot_accesses(
    func: &FunctionSsa,
    slots: &BTreeSet<i64>,
    escape: &SlotEscape,
) -> alloc::collections::BTreeMap<i64, SlotAccess> {
    let mut out: alloc::collections::BTreeMap<i64, SlotAccess> =
        slots.iter().map(|&s| (s, SlotAccess::new())).collect();
    let mut cursor = escape.cursor();
    for (b, block) in func.blocks.iter().enumerate() {
        cursor.enter(b as BlockId);
        for inst in &func.insts[block.inst_range.start as usize..block.inst_range.end as usize] {
            cursor.step(inst);
            match inst {
                Inst::LoadLocal {
                    disp: 0, off, kind, ..
                } if !cursor.escaped(*off) => {
                    let Some(a) = out.get_mut(off) else { continue };
                    a.has_load = true;
                    a.not_8_byte |= !matches!(kind, LoadKind::I64 | LoadKind::F64);
                    match a.load_kind {
                        None => a.load_kind = Some(*kind),
                        Some(k) if k == *kind => {}
                        Some(_) => a.load_kind_uniform = false,
                    }
                    if matches!(
                        kind,
                        LoadKind::F32
                            | LoadKind::F64
                            | LoadKind::V128
                            | LoadKind::V256
                            | LoadKind::V512
                    ) {
                        a.fp_kind_access = true;
                        a.fp_load = true;
                        match a.fp_load_kind {
                            None => a.fp_load_kind = Some(*kind),
                            Some(k) if k == *kind => {}
                            Some(_) => a.fp_load_kind_uniform = false,
                        }
                    } else {
                        a.non_fp_load = true;
                    }
                }
                Inst::StoreLocal {
                    disp: 0,
                    off,
                    value,
                    kind,
                    ..
                } => {
                    // A vector store is FP-classed whatever produced its value, and
                    // so is a constant stored at an FP kind (a float's flagged f32).
                    let stored = &func.insts[*value as usize];
                    let fp_constant = matches!(stored, Inst::Imm(_))
                        && match kind {
                            StoreKind::F64 => true,
                            StoreKind::F32 => func.f32_values.get(*value as usize) == Some(&true),
                            _ => false,
                        };
                    let is_fp = matches!(kind, StoreKind::V128 | StoreKind::V256 | StoreKind::V512)
                        || fp_constant
                        || super::reg_alloc::produces_fp_result(stored);
                    let Some(a) = out.get_mut(off) else { continue };
                    a.has_store = true;
                    a.not_8_byte |= !matches!(kind, StoreKind::I64 | StoreKind::F64);
                    a.single_store |= is_fp && func.f32_values.get(*value as usize) == Some(&true);
                    match a.store_kind {
                        None => a.store_kind = Some(*kind),
                        Some(k) if k == *kind => {}
                        Some(_) => a.store_kind_uniform = false,
                    }
                    if matches!(
                        kind,
                        StoreKind::F32
                            | StoreKind::F64
                            | StoreKind::V128
                            | StoreKind::V256
                            | StoreKind::V512
                    ) {
                        a.fp_kind_access = true;
                    }
                    if is_fp {
                        // A full-width FP store kind selects the slot's
                        // width. A narrowing FP store cannot occur (there is
                        // no sub-width FP store kind), so the store kind is
                        // F32 or F64 directly.
                        let k = match kind {
                            StoreKind::F32 => LoadKind::F32,
                            StoreKind::V128 => LoadKind::V128,
                            StoreKind::V256 => LoadKind::V256,
                            StoreKind::V512 => LoadKind::V512,
                            _ => LoadKind::F64,
                        };
                        match a.fp_store_kind {
                            None => a.fp_store_kind = Some(k),
                            Some(prev) if prev == k => {}
                            Some(_) => a.fp_store_kind_uniform = false,
                        }
                    } else {
                        a.int_store = true;
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Whether every load and store of the slot uses an integer kind (no
/// `F32` / `F64`). A mixed-width promotion redirects each load to the
/// reaching store value; an FP-kind access carries the value through
/// the FP register file, so such a slot is left to the FP class path.
fn slot_has_only_int_kinds(a: &SlotAccess) -> bool {
    !a.fp_kind_access
}

fn slot_is_full_width(a: &SlotAccess) -> bool {
    a.load_kind.map(|k| k == LoadKind::I64).unwrap_or(true)
        && a.load_kind_uniform
        && a.store_kind.map(|k| k == StoreKind::I64).unwrap_or(true)
        && a.store_kind_uniform
}

/// For a slot read only through one narrow `LoadKind` and written
/// only at the matching width, that load kind. A narrowing store
/// keeps the low `w` bytes; the load re-extends them per signedness
/// (C99 6.3.1.3). Each load is then replaced by an extension of the
/// reaching value -- a mask for an unsigned kind, an `Inst::Extend`
/// for a signed one -- which reproduces the frame round-trip
/// regardless of the stored register's high bits. A mixed-width,
/// `F32`, or full-width access returns `None`.
///
/// The store width may be wider than the narrow load: `narrow_load_replacement`
/// emits the matching mask or sign-extension from the stored value's low bytes
/// per C99 6.3.1.3 (signed types) and 6.3.1.1p2 (integer promotion / masking).
/// A `LoadLocal { kind: U8 }` paired with `StoreLocal { kind: I64 }` reads the
/// low byte of the 64-bit store via `BinopI(And, value, 0xff)` and is therefore
/// promotable.
fn slot_narrow_load_kind(a: &SlotAccess) -> Option<LoadKind> {
    if !a.load_kind_uniform || !a.store_kind_uniform {
        return None;
    }
    let lk = a.load_kind?;
    let lw = load_byte_width(lk)?;
    let sw = store_byte_width(a.store_kind?)?;
    if lw < 8 && sw >= lw { Some(lk) } else { None }
}

fn load_byte_width(kind: LoadKind) -> Option<u8> {
    match kind {
        LoadKind::I8 | LoadKind::U8 => Some(1),
        LoadKind::I16 | LoadKind::U16 => Some(2),
        LoadKind::I32 | LoadKind::U32 => Some(4),
        LoadKind::I64 | LoadKind::F64 => Some(8),
        LoadKind::F32
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => None,
    }
}

fn store_byte_width(kind: StoreKind) -> Option<u8> {
    match kind {
        StoreKind::I8 => Some(1),
        StoreKind::I16 => Some(2),
        StoreKind::I32 => Some(4),
        StoreKind::I64 | StoreKind::F64 => Some(8),
        StoreKind::F32
        | StoreKind::F80
        | StoreKind::F128
        | StoreKind::V128
        | StoreKind::V256
        | StoreKind::V512 => None,
    }
}

/// The replacement instruction for a promoted narrow load: a mask of
/// the reaching value for an unsigned kind, a sign-extension for a
/// signed one.
/// Whether an `Inst::Imm(k)` carries the same value through a
/// narrow-load round-trip of `kind`. A signed narrow kind admits
/// `k` in its two's-complement representable range; an unsigned
/// narrow kind admits `k` in its zero-extended range. When the
/// predicate holds, the post-promotion masking / sign-extension
/// the load would have performed produces the original `k`, so
/// the load's id can be redirected straight at the `Imm`.
fn imm_fits_load_kind(k: i64, kind: LoadKind) -> bool {
    match kind {
        LoadKind::I8 => (-128..=127).contains(&k),
        LoadKind::I16 => (-32768..=32767).contains(&k),
        LoadKind::I32 => (i32::MIN as i64..=i32::MAX as i64).contains(&k),
        LoadKind::U8 => (0..=0xff).contains(&k),
        LoadKind::U16 => (0..=0xffff).contains(&k),
        LoadKind::U32 => (0..=0xffff_ffff).contains(&k),
        LoadKind::I64
        | LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => false,
    }
}

/// Bits of a signed narrow integer kind.
fn signed_narrow_bits(kind: LoadKind) -> Option<u32> {
    match kind {
        LoadKind::I8 => Some(8),
        LoadKind::I16 => Some(16),
        LoadKind::I32 => Some(32),
        _ => None,
    }
}

fn narrow_load_replacement(kind: LoadKind, value: ValueId) -> Inst {
    match kind {
        LoadKind::U8 => Inst::BinopI {
            op: BinOp::And,
            lhs: value,
            rhs_imm: 0xff,
        },
        LoadKind::U16 => Inst::BinopI {
            op: BinOp::And,
            lhs: value,
            rhs_imm: 0xffff,
        },
        LoadKind::U32 => Inst::BinopI {
            op: BinOp::And,
            lhs: value,
            rhs_imm: 0xffff_ffff,
        },
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => Inst::Extend {
            value,
            kind,
            nsw: false,
        },
        LoadKind::I64
        | LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            unreachable!("not a narrow load kind")
        }
    }
}

/// Register class of a promotable slot, decided by the register
/// class of every value stored into it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotClass {
    /// Every stored value is integer-classed. The slot promotes to an
    /// integer phi / direct redirect: its loads read an integer
    /// register.
    Int,
    /// Every stored value is FP-classed (a `double` / `float` produced
    /// by an FP op or an FP-classed load). The slot promotes to an FP
    /// phi; its loads read an FP register. `kind` is the full-width FP
    /// `LoadKind` (`F64` or `F32`) the inserted phi carries.
    Fp(LoadKind),
}

/// Classify a slot by the register class of its stored values and the
/// kind of its loads. A slot whose stores are all integer-classed
/// promotes through the integer path. A slot promotes through the FP
/// path only when every store value is FP-classed AND every load reads
/// it at a matching full-width FP kind: such a slot's loads and stores
/// all live in the FP register file, so the redirect / phi keeps every
/// reference FP-classed.
///
/// The load-kind check is load-bearing. c5 reinterprets an `f64` as an
/// `i64` bit pattern for the integer-register argument window of a
/// c5-internal call: an FP value is stored via `StoreLocal { kind: I64 }`
/// and reloaded via `LoadLocal { kind: I64 }` into an integer register.
/// That load's consumer (the call's argument marshal) expects an
/// integer register, so the slot must stay frame-resident -- promoting
/// it as FP would redirect the integer-classed consumer to an FP
/// register and cross the register files. A slot whose stores are FP
/// but whose loads are integer (or mixed) returns `None`.
///
/// A slot that mixes integer and FP stores is a union / type-pun
/// (C99 6.5.2.3) and also returns `None`.
///
/// A slot with no stores (write-free) is treated as integer-classed; each
/// of its loads reads no store and becomes `Inst::Undef`. A constant
/// stored at an FP kind is an FP store, so `double d = 0.0;` promotes.
fn slot_class(a: &SlotAccess) -> Option<SlotClass> {
    // A slot written at two FP widths would need a width-changing phi,
    // and one read at two FP widths is a type-pun; keep both in memory.
    if !a.fp_store_kind_uniform || !a.fp_load_kind_uniform {
        return None;
    }
    let (saw_int_store, fp_store_kind) = (a.int_store, a.fp_store_kind);
    let (saw_fp_load, saw_non_fp_load, fp_load_kind) = (a.fp_load, a.non_fp_load, a.fp_load_kind);
    match (saw_int_store, fp_store_kind) {
        // FP-classed stores only: promote as FP only when every load is
        // also FP and at the same width as the store. Any integer load
        // (the bit-pattern reinterpret path) or a width mismatch keeps
        // the slot frame-resident.
        (false, Some(store_k)) => {
            if saw_non_fp_load {
                return None;
            }
            if saw_fp_load && fp_load_kind != Some(store_k) {
                return None;
            }
            Some(SlotClass::Fp(store_k))
        }
        // Mixed int + fp stores: union / type-pun, keep in memory.
        (_, Some(_)) => None,
        // No FP store: an integer slot. (Any FP load of an integer slot
        // is itself a type-pun handled by the existing narrow / full
        // width gates, which an FP load fails, so the slot stays in
        // memory there.)
        (_, None) => Some(SlotClass::Int),
    }
}

// Promote address-free, full-width local slots that need no phi to
// direct value references, dropping their frame loads and stores.
// Slots that merge two definitions (non-empty phi placement) stay in
// memory until phi insertion lands.
//
// The rewrite keeps every `ValueId` stable: a promoted `LoadLocal`
// has its uses redirected to the reaching definition, and a promoted
// `StoreLocal` its id -- which the c5 semantics treat as the stored
// value -- redirected to that value; both are then replaced with `Imm(0)`.
/// The register file of an 8-byte slot read or written both as a double and
/// as a 64-bit integer: the FP file when every stored value is a double,
/// else the integer file. An access in the other file moves the bits
/// (`FpCastKind::FpBits` / `BitsFp`).
fn slot_bits_class(a: &SlotAccess) -> Option<SlotClass> {
    if a.not_8_byte || a.single_store {
        return None;
    }
    Some(if a.int_store {
        SlotClass::Int
    } else {
        SlotClass::Fp(LoadKind::F64)
    })
}

/// A double held in an FP register, which an integer-file slot takes as
/// its bits.
fn fp_double(func: &FunctionSsa, value: ValueId) -> bool {
    let inst = &func.insts[value as usize];
    !matches!(inst, Inst::Imm(_)) && super::reg_alloc::produces_fp_result(inst)
}

// Promote eligible slots and return the offsets actually promoted
// (their frame loads and stores removed), so the debug-info emitter
// can drop the now-stale frame location for those locals.

#[cfg(feature = "std")]
thread_local! {
    /// Per-thread override for phi promotion. `Some(true)` and
    /// `Some(false)` force promotion on / off respectively; `None`
    /// (the default) leaves promotion on. Tests that need the
    /// pre-promotion lowering set this via [`with_phi_promote_override`]
    /// so a parallel test on a different thread does not see the change.
    static PHI_PROMOTE_OVERRIDE: core::cell::Cell<Option<bool>> = const { core::cell::Cell::new(None) };
}

#[cfg(feature = "std")]
fn phi_promote_override() -> Option<bool> {
    PHI_PROMOTE_OVERRIDE.with(|cell| cell.get())
}

/// Run `f` with the per-thread phi-promote override set to `value`,
/// restoring whatever was there before on return (or unwind). Tests
/// use this to drive the gate without touching the process-global
/// env table.
#[cfg(feature = "std")]
#[allow(dead_code)]
pub(crate) fn with_phi_promote_override<R>(value: bool, f: impl FnOnce() -> R) -> R {
    let prior = PHI_PROMOTE_OVERRIDE.with(|cell| cell.replace(Some(value)));
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PHI_PROMOTE_OVERRIDE.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(prior);
    f()
}

/// A copy of 1, 2, 4 or 8 bytes between two one-cell frame objects, each
/// named by an address only the copy reads and computed just ahead of it,
/// becomes a load and a store of that width: the objects keep no address.
/// So does a copy between such an object and memory elsewhere, whose
/// access keeps the alignment the copy states. The copy takes the form of
/// the object's other accesses: an aggregate only its address reaches keeps
/// it, as does an object with a volatile access.
fn copy_words(func: &mut FunctionSsa) {
    let words = |size: i64| matches!(size, 1 | 2 | 4 | 8);
    if !func
        .insts
        .iter()
        .any(|i| matches!(i, Inst::Mcpy { size, .. } if words(*size)))
    {
        return;
    }
    let mut uses = alloc::vec![0u32; func.insts.len()];
    for inst in &func.insts {
        inst.for_each_operand(|v| uses[v as usize] += 1);
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(|v| uses[v as usize] += 1);
    }
    let volatile: BTreeSet<i64> = func
        .insts
        .iter()
        .filter_map(|i| match *i {
            Inst::LoadLocal {
                off,
                volatile: true,
                ..
            }
            | Inst::StoreLocal {
                off,
                volatile: true,
                ..
            } => Some(off),
            _ => None,
        })
        .collect();
    // Slots some instruction reads or writes by name.
    let direct: BTreeSet<i64> = func
        .insts
        .iter()
        .filter_map(|i| match *i {
            Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => Some(off),
            _ => None,
        })
        .collect();
    let kept = |off: i64| {
        volatile.contains(&off)
            || (!direct.contains(&off)
                && func.multi_cell_slots.iter().any(|&(base, _)| base == off))
    };
    let mut rewrites = Vec::new();
    let mut outside = Vec::new();
    for block in &func.blocks {
        let range = block.inst_range.start as usize..block.inst_range.end as usize;
        for i in range.start + 1..range.end {
            let Inst::Mcpy {
                dst,
                src,
                size,
                align,
            } = func.insts[i]
            else {
                continue;
            };
            let (dst, src) = (dst as usize, src as usize);
            let (load, store) = match size {
                8 => (LoadKind::I64, StoreKind::I64),
                4 => (LoadKind::U32, StoreKind::I32),
                2 => (LoadKind::U16, StoreKind::I16),
                1 => (LoadKind::U8, StoreKind::I8),
                _ => continue,
            };
            let slot = |v: usize| match func.insts[v] {
                Inst::LocalAddr(off) => Some(off),
                _ => None,
            };
            // One end is an object whose address is computed right ahead
            // of the copy and read by it alone; the other is not a frame
            // object's address.
            let near = i - 1;
            let align = if (align as i64) < size {
                align as u8
            } else {
                0
            };
            match (slot(dst), slot(src)) {
                (Some(to), None) if dst == near && uses[dst] == 1 && src != near && !kept(to) => {
                    outside.push((i, Some(to), load, store, align));
                    continue;
                }
                (None, Some(from))
                    if src == near && uses[src] == 1 && dst != near && !kept(from) =>
                {
                    outside.push((i, None, load, store, align));
                    continue;
                }
                _ => {}
            }
            if i < range.start + 2 {
                continue;
            }
            let (Some(to), Some(from)) = (slot(dst), slot(src)) else {
                continue;
            };
            if dst.min(src) != i - 2
                || dst.max(src) != i - 1
                || uses[dst] != 1
                || uses[src] != 1
                || to == from
                || kept(to)
                || kept(from)
            {
                continue;
            }
            rewrites.push((i, to, from, load, store));
        }
    }
    for (i, to, load, store, align) in outside {
        let Inst::Mcpy { dst, src, .. } = func.insts[i] else {
            unreachable!()
        };
        match to {
            // The object's address becomes the load from the source; the
            // copy, the store into the object.
            Some(to) => {
                func.insts[i - 1] = Inst::Load {
                    addr: src,
                    disp: 0,
                    kind: load,
                    volatile: false,
                    align,
                    pc_rel: false,
                };
                func.insts[i] = Inst::StoreLocal {
                    off: to,
                    disp: 0,
                    value: (i - 1) as ValueId,
                    kind: store,
                    volatile: false,
                    nsw: false,
                };
            }
            // The object's address becomes the load of the object; the
            // copy, the store to the destination.
            None => {
                let Inst::LocalAddr(from) = func.insts[i - 1] else {
                    unreachable!()
                };
                func.insts[i - 1] = Inst::LoadLocal {
                    off: from,
                    disp: 0,
                    kind: load,
                    volatile: false,
                };
                func.insts[i] = Inst::Store {
                    addr: dst,
                    disp: 0,
                    value: (i - 1) as ValueId,
                    kind: store,
                    volatile: false,
                    align,
                    pc_rel: false,
                };
            }
        }
    }
    for (i, to, from, load, store) in rewrites {
        func.insts[i - 2] = Inst::LoadLocal {
            off: from,
            disp: 0,
            kind: load,
            volatile: false,
        };
        func.insts[i - 1] = Inst::Imm(0);
        func.insts[i] = Inst::StoreLocal {
            off: to,
            disp: 0,
            value: (i - 2) as ValueId,
            kind: store,
            volatile: false,
            nsw: false,
        };
    }
}

/// What one predecessor of an address phi reads: a frame object or memory
/// through a pointer.
#[derive(Clone, Copy)]
enum Arm {
    Object(i64),
    Pointer(ValueId),
}

/// A load through a phi of addresses, a frame object's among them, becomes
/// a load in each predecessor of what it names there, merged by a phi of
/// its own: a conditional choosing between two objects, each written in
/// its arm, reads the value its arm stored, and the objects' addresses,
/// read by nothing but such loads, no longer pin them to the frame. An arm
/// choosing memory elsewhere loads through its pointer, from a predecessor
/// that jumps to the phi alone, so no path the load was not on takes it.
/// Each arm is read
/// at the end of its predecessor, or ahead of the compare a conditional
/// terminator reads when that compare writes no memory, and nothing
/// between that point and the load may write memory. The load is in the
/// phi's block or in one that block reaches by unconditional jumps into
/// blocks with no other predecessor, as an inlined aggregate return's
/// merge reaches the caller's copy.
fn split_address_phi_loads(func: &mut FunctionSsa) -> bool {
    // Every plan loads through a phi taking a frame object's address.
    let object = |v: ValueId| matches!(func.insts.get(v as usize), Some(Inst::LocalAddr(_)));
    let through_objects = |i: &Inst| match *i {
        Inst::Load {
            addr,
            volatile: false,
            pc_rel: false,
            ..
        } => matches!(func.insts.get(addr as usize),
            Some(Inst::Phi { incoming, .. }) if incoming.iter().any(|&(_, v)| object(v))),
        _ => false,
    };
    if !func.insts.iter().any(through_objects) {
        return false;
    }
    let uses = super::operands::compute_use_counts(func);
    let preds = predecessors(func);
    let quiet = |inst: &Inst| {
        inst.is_pure()
            || matches!(
                inst,
                Inst::Phi { .. }
                    | Inst::LoadLocal {
                        volatile: false,
                        ..
                    }
                    | Inst::Load {
                        volatile: false,
                        ..
                    }
                    | Inst::LifetimeEnd(_)
            )
    };
    // Per load: the phi, and per predecessor the object or the pointer it
    // reads and where the read goes.
    type Plan = (ValueId, ValueId, Vec<(Arm, At)>);
    let mut plans: Vec<Plan> = Vec::new();
    // Whether the phi `addr` is in block `b` or in a block reaching it
    // along such a chain, every block of which writes no memory. A chain
    // visits a block once, unless it is a cycle no entry reaches.
    let reaches = |b: usize, addr: ValueId| {
        let mut cur = b;
        for _ in 0..func.blocks.len() {
            if func.blocks[cur].inst_range.contains(&addr) {
                return true;
            }
            let [q] = preds[cur][..] else {
                return false;
            };
            let pred = &func.blocks[q as usize];
            if pred.terminator != Terminator::Jmp(cur as BlockId)
                || !pred
                    .inst_range
                    .clone()
                    .all(|i| quiet(&func.insts[i as usize]))
            {
                return false;
            }
            cur = q as usize;
        }
        false
    };
    for (b, block) in func.blocks.iter().enumerate() {
        for l in block.inst_range.clone() {
            let Inst::Load {
                addr,
                disp: _,
                kind,
                volatile: false,
                pc_rel: false,
                ..
            } = func.insts[l as usize]
            else {
                if !quiet(&func.insts[l as usize]) {
                    break;
                }
                continue;
            };
            let integer = matches!(
                kind,
                LoadKind::I64
                    | LoadKind::I32
                    | LoadKind::U32
                    | LoadKind::I16
                    | LoadKind::U16
                    | LoadKind::I8
                    | LoadKind::U8
            );
            let Some(Inst::Phi { incoming, .. }) = func.insts.get(addr as usize) else {
                continue;
            };
            if !integer || !reaches(b, addr) {
                continue;
            }
            let mut reads = Vec::with_capacity(incoming.len());
            for &(pred, v) in incoming {
                let p = &func.blocks[pred as usize];
                // A pointer read here must be live already: reading a dead one
                // revives what it reads, the address phi this split rewrites
                // into the loaded values among them (a pointer local's phi
                // around a loop reads its own back-edge value).
                let arm = match func.insts.get(v as usize) {
                    Some(&Inst::LocalAddr(off)) => Arm::Object(off),
                    Some(_)
                        if matches!(p.terminator, Terminator::Jmp(_)) && uses[v as usize] > 0 =>
                    {
                        Arm::Pointer(v)
                    }
                    _ => break,
                };
                let at = match p.inst_range.clone().last() {
                    None => At::Empty(pred),
                    Some(last) => {
                        let mut cond = NO_VALUE;
                        p.terminator.for_each_operand(|c| cond = c);
                        // Ahead of the condition its branch reads, unless it
                        // is a phi, which heads its block.
                        if cond == last
                            && last != v
                            && quiet(&func.insts[last as usize])
                            && !matches!(func.insts[last as usize], Inst::Phi { .. })
                            && !matches!(p.terminator, Terminator::Return(_))
                        {
                            At::Before(last)
                        } else {
                            At::After(last)
                        }
                    }
                };
                reads.push((arm, at));
            }
            if reads.len() == incoming.len()
                && reads.iter().any(|(arm, _)| matches!(arm, Arm::Object(_)))
            {
                plans.push((l, addr, reads));
            }
        }
    }
    // The objects' reads replace every live use of the phi, or none. Each
    // load, a dead one too, gets a phi of its own: one shared by two loads
    // would merge the words of only one of them. The first takes the
    // address phi itself, so no use of the objects' addresses is left.
    let mut through: alloc::collections::BTreeMap<ValueId, u32> = Default::default();
    for &(l, phi, _) in &plans {
        *through.entry(phi).or_default() += u32::from(uses[l as usize] != 0);
    }
    plans.retain(|&(_, phi, _)| through[&phi] == uses[phi as usize]);
    if plans.is_empty() {
        return false;
    }
    // An aggregate is read through its address, as its other accesses
    // are, so the pass splitting aggregates still sees all of them.
    let aggregate: BTreeSet<i64> = func.multi_cell_slots.iter().map(|&(b, _)| b).collect();
    let n_old = func.insts.len();
    let mut ins: Vec<Insertion> = Vec::new();
    // Per read, the insertion holding the value read.
    let mut values: Vec<usize> = Vec::new();
    // Per load, the insertion of the phi merging its reads; `None` for the
    // address phi.
    let mut merges: Vec<Option<usize>> = Vec::new();
    let mut taken: BTreeSet<ValueId> = BTreeSet::new();
    for &(l, phi, ref reads) in &plans {
        let Inst::Load {
            disp, kind, align, ..
        } = func.insts[l as usize]
        else {
            unreachable!()
        };
        let Inst::Phi { ref incoming, .. } = func.insts[phi as usize] else {
            unreachable!()
        };
        if taken.insert(phi) {
            merges.push(None);
        } else {
            merges.push(Some(ins.len()));
            ins.push(Insertion {
                at: At::Before(phi),
                inst: Inst::Phi {
                    incoming: incoming.iter().map(|&(p, _)| (p, NO_VALUE)).collect(),
                    kind: LoadKind::I64,
                },
                is_f32: false,
                copy_of: None,
            });
        }
        for &(arm, at) in reads {
            let inst = match arm {
                Arm::Pointer(addr) => Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    align,
                    pc_rel: false,
                },
                Arm::Object(off) if aggregate.contains(&off) => {
                    ins.push(Insertion {
                        at,
                        inst: Inst::LocalAddr(off),
                        is_f32: false,
                        copy_of: None,
                    });
                    Inst::Load {
                        addr: (n_old + ins.len() - 1) as ValueId,
                        disp,
                        kind,
                        volatile: false,
                        align: 0,
                        pc_rel: false,
                    }
                }
                Arm::Object(off) => Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                },
            };
            values.push(ins.len());
            ins.push(Insertion {
                at,
                inst,
                is_f32: false,
                copy_of: None,
            });
        }
    }
    let rewrite = super::tape::insert(func, &ins);
    let mut values = values.into_iter().map(|j| rewrite.ids[j]);
    for ((l, phi, reads), merge) in plans.into_iter().zip(merges) {
        let l = rewrite.remap[l as usize];
        let merge = merge.map_or(rewrite.remap[phi as usize], |j| rewrite.ids[j]);
        if let Inst::Phi { incoming, kind } = &mut func.insts[merge as usize] {
            for (inc, _) in incoming.iter_mut().zip(&reads) {
                inc.1 = values.next().expect("one value per read");
            }
            *kind = LoadKind::I64;
        }
        func.insts[l as usize] = Inst::Copy {
            value: merge,
            is_fp: false,
        };
    }
    true
}

/// Promote the function's promotable slots; returns them. A store of an
/// undefined value to a slot left in memory goes, so the passes after do
/// not take it for a write of the object. A phi of addresses the promotion
/// forms -- a pointer local choosing an object -- is split as one already
/// in the tape is, and the objects it frees are promoted.
pub(crate) fn run(func: &mut FunctionSsa) -> Vec<i64> {
    let mut promoted = promote(func);
    if !promoted.is_empty() && split_address_phi_loads(func) {
        promoted.extend(promote(func));
    }
    drop_undefined_stores(func);
    promoted
}

/// A `LocalAddr` read only as the address of `Load`s and `Store`s at its
/// slot -- `*(T *)&local` -- makes no pointer that outlives them: each
/// becomes the `LoadLocal` / `StoreLocal` it is, so the slot is a candidate
/// like one no address names. The forms are kept for a scalar slot whose
/// every access is then whole and of one width; an aggregate's accesses,
/// and one bounded below its width, keep the address
/// ([`crate::c5::codegen::passes::index_fold::local_form`]).
fn fold_direct_slot_accesses(func: &mut FunctionSsa) {
    use crate::c5::codegen::passes::index_fold::local_form;
    let mut direct: Vec<bool> = (func.insts.iter())
        .map(|i| matches!(i, Inst::LocalAddr(_)))
        .collect();
    if !direct.contains(&true) {
        return;
    }
    let mut escape = |op: ValueId| {
        if let Some(d) = direct.get_mut(op as usize) {
            *d = false;
        }
    };
    for inst in &func.insts {
        let mut through = match inst {
            Inst::Load { addr, .. } | Inst::Store { addr, .. } => {
                local_form(inst, 0, true).map(|_| *addr)
            }
            _ => None,
        };
        super::operands::for_each_operand(inst, |op| {
            // The address operand once; a stored address escapes.
            if through == Some(op) {
                through = None;
            } else {
                escape(op);
            }
        });
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(&mut escape);
    }
    let mut folded: Vec<(usize, Inst, i64)> = Vec::new();
    for v in 0..func.insts.len() {
        let (Inst::Load { addr, .. } | Inst::Store { addr, .. }) = func.insts[v] else {
            continue;
        };
        if let (true, Some(&Inst::LocalAddr(off))) =
            (direct[addr as usize], func.insts.get(addr as usize))
            && let Some(local) = local_form(&func.insts[v], off, true)
        {
            folded.push((v, core::mem::replace(&mut func.insts[v], local), off));
        }
    }
    if folded.is_empty() {
        return;
    }
    // Per slot: the one width its accesses take, whole; 0 for another shape.
    let mut width: alloc::collections::BTreeMap<i64, u8> = alloc::collections::BTreeMap::new();
    for inst in &func.insts {
        let (off, disp, w) = match *inst {
            Inst::LoadLocal {
                off, disp, kind, ..
            } => (off, disp, kind.bytes()),
            Inst::StoreLocal {
                off, disp, kind, ..
            } => (off, disp, kind.object_bytes()),
            _ => continue,
        };
        let seen = width.entry(off).or_insert(w);
        if disp != 0 || *seen != w {
            *seen = 0;
        }
    }
    let free = address_free_slots(func);
    let objects = crate::c5::ir::ObjectCells::new(&func.multi_cell_slots);
    let arrays: BTreeSet<i64> = (func.array_slots.iter().chain(&func.vector_objects))
        .copied()
        .collect();
    let aggregate = |off: i64| objects.holder(off).is_some() || arrays.contains(&off);
    let keep: BTreeSet<i64> = (folded.iter())
        .map(|&(_, _, off)| off)
        .filter(|&off| free.contains(&off) && width.get(&off) != Some(&0) && !aggregate(off))
        .collect();
    for (v, original, off) in folded {
        if !keep.contains(&off) {
            func.insts[v] = original;
        }
    }
}

/// Insert a phi at each iterated-dominance-frontier block of a promoted
/// slot that needs one. Gives, by block, the slots and their phis.
fn promoted_phis(
    func: &mut FunctionSsa,
    (phi_blocks, fp_slot_kind): (
        &alloc::collections::BTreeMap<i64, BTreeSet<BlockId>>,
        &alloc::collections::BTreeMap<i64, LoadKind>,
    ),
    slots: &BTreeSet<i64>,
    phi_promote: bool,
) -> Vec<Vec<(i64, ValueId)>> {
    let phi_id_at: alloc::collections::BTreeMap<(BlockId, i64), ValueId> = if phi_promote {
        let promoted_phi_blocks: alloc::collections::BTreeMap<i64, BTreeSet<BlockId>> = phi_blocks
            .iter()
            .filter(|(s, _)| slots.contains(s))
            .map(|(s, b)| (*s, b.clone()))
            .collect();
        // An FP-classed slot's phi carries its FP `LoadKind` so
        // `result_kind` classes the phi in the FP register file; every
        // other slot uses the full-width integer kind (a narrow-load
        // slot extends the reaching value at each load, on top of an
        // `I64` phi).
        let phi_slot_kind: alloc::collections::BTreeMap<i64, LoadKind> = promoted_phi_blocks
            .keys()
            .map(|s| (*s, fp_slot_kind.get(s).copied().unwrap_or(LoadKind::I64)))
            .collect();
        insert_phis(func, &promoted_phi_blocks, &phi_slot_kind)
    } else {
        alloc::collections::BTreeMap::new()
    };
    let mut phis_at: Vec<Vec<(i64, ValueId)>> = alloc::vec![Vec::new(); func.blocks.len()];
    for ((b, slot), id) in &phi_id_at {
        phis_at[*b as usize].push((*slot, *id));
    }
    phis_at
}

/// The children of each block in the dominator tree `idom` describes.
fn dom_children(idom: &[BlockId]) -> Vec<Vec<BlockId>> {
    let mut children: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); idom.len()];
    for (b, &id) in idom.iter().enumerate() {
        if id != NO_BLOCK && id as usize != b {
            children[id as usize].push(b as BlockId);
        }
    }
    children
}

/// Under `codegen_test`, the counts `BADC_MEM2REG_STATS` asks for and the
/// slots `BADC_DUMP_MEM2REG` asks for.
#[allow(unused_variables)]
fn report_promotion(
    func: &FunctionSsa,
    promotable: &BTreeSet<i64>,
    phi_blocks: &alloc::collections::BTreeMap<i64, BTreeSet<BlockId>>,
    slots: &BTreeSet<i64>,
) {
    #[cfg(feature = "codegen_test")]
    if std::env::var("BADC_MEM2REG_STATS").is_ok() {
        let phi_gated = promotable
            .iter()
            .filter(|s| phi_blocks.contains_key(s))
            .count();
        eprintln!(
            "mem2reg-stats: promotable={} phi_gated={phi_gated} promoted={}",
            promotable.len(),
            slots.len()
        );
    }
    #[cfg(feature = "codegen_test")]
    if std::env::var("BADC_DUMP_MEM2REG").is_ok() {
        eprintln!(
            "mem2reg: fn {} ent_pc={} promoting slots {:?}",
            func.name, func.ent_pc, slots
        );
    }
}

/// The promoted slots and the form the rename takes each one's values
/// in: a narrow integer extended at each load, a floating-point slot's
/// kind, a slot reused at several widths, and a slot read in both register
/// files.
struct SlotForms {
    slots: BTreeSet<i64>,
    narrow_load: alloc::collections::BTreeMap<i64, LoadKind>,
    fp_slot_kind: alloc::collections::BTreeMap<i64, LoadKind>,
    mixed_slots: BTreeSet<i64>,
    bits: alloc::collections::BTreeMap<i64, SlotClass>,
}

/// Decide [`SlotForms`] for the `promotable` slots. A double stored into an
/// integer-file slot is rewritten to the cast in place.
fn slot_forms(
    func: &mut FunctionSsa,
    (promotable, escape, access): (
        &BTreeSet<i64>,
        &SlotEscape,
        &alloc::collections::BTreeMap<i64, SlotAccess>,
    ),
    (phi_blocks, label_merges): (
        &alloc::collections::BTreeMap<i64, BTreeSet<BlockId>>,
        &BTreeSet<i64>,
    ),
    phi_promote: bool,
) -> SlotForms {
    // Slots read at one narrow width promote by extending the reaching
    // value at each load; full-width I64 slots redirect the load to
    // the value directly. An FP-classed slot (all stores produce a
    // floating-point value) promotes to an FP phi -- recorded in
    // `fp_slot_kind` so the inserted phi carries the FP `LoadKind` and
    // the allocator classes its root in the FP register file.
    let mut narrow_load: alloc::collections::BTreeMap<i64, LoadKind> =
        alloc::collections::BTreeMap::new();
    let mut fp_slot_kind: alloc::collections::BTreeMap<i64, LoadKind> =
        alloc::collections::BTreeMap::new();
    // Reused frame slots that hold disjoint-lifetime integer values of
    // different widths (frame packing at -O reuses one slot for a temp
    // and a later, differently-typed local). The uniform-width narrow
    // path cannot serve them, but each load still has a single reaching
    // store when the slot needs no join phi, so promote per load: the
    // rename extends the reaching value to the load's own width and
    // bails the slot if a load is wider than its reaching store (a
    // type-pun reading bytes the narrower store never wrote).
    let mut mixed_slots: BTreeSet<i64> = BTreeSet::new();
    // Slots accessed in both register files ([`slot_bits_class`]).
    let mut bits: alloc::collections::BTreeMap<i64, SlotClass> =
        alloc::collections::BTreeMap::new();
    let mut slots: BTreeSet<i64> = promotable
        .iter()
        .copied()
        .filter(|s| !label_merges.contains(s))
        .filter(|s| phi_promote || !phi_blocks.contains_key(s))
        .filter(|s| {
            let a = &access[s];
            let class = slot_class(a);
            let fallback = !escape.escapes(*s)
                && class.is_none_or(|c| c == SlotClass::Int && !slot_has_only_int_kinds(a));
            if fallback && let Some(c) = slot_bits_class(a) {
                if let SlotClass::Fp(kind) = c {
                    fp_slot_kind.insert(*s, kind);
                }
                bits.insert(*s, c);
                return true;
            }
            match class {
                // Mixed int + fp stores (a union / type-pun): keep
                // frame-resident.
                None => false,
                Some(SlotClass::Fp(kind)) => {
                    // An FP slot is full width (no sub-width FP store
                    // kind), so it never takes the narrow-load path.
                    fp_slot_kind.insert(*s, kind);
                    true
                }
                Some(SlotClass::Int) => {
                    if slot_is_full_width(a) {
                        return true;
                    }
                    if let Some(kind) = slot_narrow_load_kind(a) {
                        narrow_load.insert(*s, kind);
                        return true;
                    }
                    // Mixed-width, no join phi: promote per load, but
                    // only when every access is an integer kind. An
                    // `F32` / `F64` load or store on an integer-classed
                    // slot is the bit-pattern reinterpret path (an `Imm`
                    // holding a double's bits stored at `F64`); leave it
                    // frame-resident so the FP consumer keeps reading an
                    // FP register, as the uniform-width gates already do.
                    if !phi_blocks.contains_key(s) && slot_has_only_int_kinds(a) {
                        mixed_slots.insert(*s);
                        return true;
                    }
                    false
                }
            }
        })
        .collect();
    // A double stored into an integer-file slot becomes the cast in place,
    // so nothing may read that store's id as the stored value.
    if bits.values().any(|&c| c == SlotClass::Int) {
        let mut read = BTreeSet::new();
        for inst in &func.insts {
            inst.for_each_operand(|v| {
                read.insert(v);
            });
        }
        for block in &func.blocks {
            block.terminator.for_each_operand(|v| {
                read.insert(v);
            });
        }
        for (id, inst) in func.insts.iter().enumerate() {
            if let Inst::StoreLocal {
                disp: 0,
                off,
                value,
                ..
            } = inst
                && bits.get(off) == Some(&SlotClass::Int)
                && fp_double(func, *value)
                && read.contains(&(id as ValueId))
            {
                slots.remove(off);
            }
        }
        bits.retain(|s, _| slots.contains(s));
    }
    mixed_slots.retain(|s| slots.contains(s));
    // Drop FP-kind entries for slots that did not survive the filter
    // (a mixed slot returns `None` before reaching the insert, so this
    // only prunes FP slots excluded by an earlier filter such as the
    // phi-promote gate).
    fp_slot_kind.retain(|s, _| slots.contains(s));
    SlotForms {
        slots,
        narrow_load,
        fp_slot_kind,
        mixed_slots,
        bits,
    }
}

fn promote(func: &mut FunctionSsa) -> Vec<i64> {
    // Opt out of promotion for A/B measurement against the unpromoted
    // frame-slot codegen. Diagnostic only: read under the `codegen_test`
    // feature so a production build never consults the environment.
    #[cfg(feature = "codegen_test")]
    if std::env::var("BADC_NO_MEM2REG").is_ok() {
        return Vec::new();
    }
    let _ = split_address_phi_loads(func);
    fold_direct_slot_accesses(func);
    // A non-zero `AllocaInit` moves sp at runtime, but both the fixed
    // locals and the allocator spills are then frame-pointer-relative
    // (`Frame::dynamic_sp`); only the alloca storage rides sp, reached
    // through `Alloca` / `AllocaSave` / `AllocaRestore` SSA values, not
    // a promotable slot. Address-free slots are therefore disjoint from
    // the dynamic region and promote safely (`candidate_slots` already
    // excludes the reserved slot), so such a local's constant reaches
    // an `"i"` asm operand.
    copy_words(func);
    let candidates = candidate_slots(func);
    if candidates.is_empty() {
        return Vec::new();
    }
    let escape = SlotEscape::new(func, &candidates);
    let access = slot_accesses(func, &candidates, &escape);
    // A slot whose every load sits past its escape has nothing to
    // promote. A write-only address-free slot stays for the dead-store
    // neutralization below.
    let promotable: BTreeSet<i64> = candidates
        .into_iter()
        .filter(|s| access[s].has_load || !escape.escapes(*s))
        .collect();
    if promotable.is_empty() {
        return Vec::new();
    }
    // A slot live into the entry block is read on some path no store
    // reaches. An automatic object's read there yields an indeterminate
    // value (C99 6.2.4p5, 6.7.8p10), which the rename supplies; a
    // parameter cell, or storage the prologue or a call fills, holds a
    // value no instruction stores and stays in memory.
    let filled = filled_locals(func);
    let whole: BTreeSet<i64> = (promotable.iter().copied())
        .filter(|&s| s >= 0 || filled.contains(&s))
        .collect();
    let live = slot_live_in_sets(func, &promotable, &escape, &whole);
    let promotable: BTreeSet<i64> = promotable
        .into_iter()
        .filter(|&s| !(live.contains(0, s) && (s >= 0 || filled.contains(&s))))
        .collect();
    if promotable.is_empty() {
        return Vec::new();
    }
    // Write-only address-free slots: every store is dead per C99
    // 6.2.4p2 (the slot's value is never observed). Neutralize each
    // such store to `Inst::Imm(0)`; the dead-pure check in the emit
    // drops it, the frame slot remains allocated by the prologue but
    // costs no per-call memory traffic.
    let dead_slots: BTreeSet<i64> = promotable
        .iter()
        .filter(|s| access[s].has_store && !access[s].has_load)
        .copied()
        .collect();
    if !dead_slots.is_empty() {
        for inst in func.insts.iter_mut() {
            if let Inst::StoreLocal { disp: 0, off, .. } = inst
                && dead_slots.contains(off)
            {
                *inst = Inst::Imm(0);
            }
        }
    }
    let idom = dominators(func);
    let df = dominance_frontiers(func, &idom);
    let phi_blocks = phi_placement(func, &promotable, &df, &live);
    // A label's phi moves run at the end of each indirect branch, on its
    // other edges too; `split_crit_edges` isolates them for one branch only,
    // so a slot merging at a label two branches reach stays in memory.
    let label_merges: BTreeSet<i64> = if func.indirect_branches().nth(1).is_some() {
        phi_blocks
            .iter()
            .filter(|(_, bs)| bs.iter().any(|b| func.computed_goto_targets.contains(b)))
            .map(|(&s, _)| s)
            .collect()
    } else {
        BTreeSet::new()
    };
    // Multi-block merges promote through an SSA phi at each join: the
    // per-arch emit reads `Inst::Phi` and emits the predecessor-exit
    // moves the parallel-copy lowering expects, and the allocator
    // coalesces each phi class through the interference-checked
    // congruence. The per-thread override lets a test force the
    // pre-promotion frame-slot lowering for an A/B comparison without
    // touching a sibling test on another thread.
    #[cfg(feature = "std")]
    let phi_promote = phi_promote_override().unwrap_or(true);
    #[cfg(not(feature = "std"))]
    let phi_promote = true;
    let SlotForms {
        slots,
        narrow_load,
        fp_slot_kind,
        mixed_slots,
        bits,
    } = slot_forms(
        func,
        (&promotable, &escape, &access),
        (&phi_blocks, &label_merges),
        phi_promote,
    );
    // A slot that needs a join phi (its definition reaches a merge
    // from more than one block) is not promoted by the redirect; count
    // these to size the remaining opportunity.
    report_promotion(func, &promotable, &phi_blocks, &slots);
    if slots.is_empty() {
        return Vec::new();
    }

    // Phi insertion at iterated-dominance-frontier blocks, for the
    // promoted slots that need it: `phis_at[b]` holds the slots and their
    // phis at block `b`'s head, read at block entry and at the
    // predecessor-exit `incoming` push below.
    let phis_at = promoted_phis(func, (&phi_blocks, &fp_slot_kind), &slots, phi_promote);

    // Dominator-tree children, from idom.
    let children = dom_children(&idom);

    // A load no store reaches reads an indeterminate value (C99 6.2.4p5,
    // 6.7.8p10) and becomes `Inst::Undef` in place. A phi takes one over an
    // edge no store reaches: `undef`, which stays past the tape's end until
    // the rename shows it is read, and then ends the entry block.
    let undef = func.insts.len() as ValueId;
    func.insts.push(Inst::Undef);
    let mut undef_read = false;
    let mut undef_loads: Vec<(u32, i64)> = Vec::new();
    // Reaching-definition rename over the dom tree. `redirect[id]`
    // maps a promoted load / store id to the value that replaces it.
    let mut redirect: Vec<Option<ValueId>> = alloc::vec![None; func.insts.len()];
    let mut store_ids: Vec<u32> = Vec::new();
    let mut marked_stores: Vec<u32> = Vec::new();
    let mut marked_value: alloc::collections::BTreeMap<ValueId, ValueId> =
        alloc::collections::BTreeMap::new();
    let mut failed: BTreeSet<i64> = BTreeSet::new();
    let mut load_slot: alloc::collections::BTreeMap<u32, i64> = alloc::collections::BTreeMap::new();
    let mut store_slot: alloc::collections::BTreeMap<u32, i64> =
        alloc::collections::BTreeMap::new();

    // `current[slot]` is the reaching definition and, for a mixed-width
    // slot, the byte width of the store that produced it (8 as an unused
    // sentinel for every other slot); the width serves the mixed-slot
    // load's wider-than-store safety bail below.
    enum Frame {
        Visit(BlockId),
        Restore(Vec<(i64, Option<(ValueId, u8)>)>),
    }
    let mut current: alloc::collections::BTreeMap<i64, (ValueId, u8)> =
        alloc::collections::BTreeMap::new();
    let mut cursor = escape.cursor();
    let mut stack: Vec<Frame> = alloc::vec![Frame::Visit(0)];
    while let Some(frame) = stack.pop() {
        match frame {
            Frame::Restore(saved) => {
                // Saved entries record (slot, current_before_update)
                // at each StoreLocal / phi insertion point in the
                // order the updates fired. Walking forward leaves
                // `current[slot]` at the value that preceded the
                // *last* update for that slot, not the value that
                // preceded the *first* update -- so a sibling block
                // in the dom tree inherits an intra-block
                // intermediate instead of the pre-block reaching
                // def. Reverse-walk undoes the updates in LIFO
                // order: each slot ends at the value it had before
                // this block's first update.
                for (slot, old) in saved.into_iter().rev() {
                    match old {
                        Some(v) => {
                            current.insert(slot, v);
                        }
                        None => {
                            current.remove(&slot);
                        }
                    }
                }
            }
            Frame::Visit(b) => {
                let range = func.blocks[b as usize].inst_range.clone();
                let mut saved: Vec<(i64, Option<(ValueId, u8)>)> = Vec::new();
                // Phis at this block's head become the reaching
                // definition for their slot: every later LoadLocal in
                // the block redirects to the phi value, and every
                // CFG successor's phi reads the phi value at this
                // block's exit unless a subsequent StoreLocal
                // overwrites it.
                for (slot, phi_id) in &phis_at[b as usize] {
                    saved.push((*slot, current.get(slot).copied()));
                    // A mixed-width slot never carries a phi, so the phi
                    // width is the unused sentinel.
                    current.insert(*slot, (*phi_id, 8));
                }
                cursor.enter(b);
                for id in range.start..range.end {
                    let inst = &func.insts[id as usize];
                    cursor.step(inst);
                    match inst {
                        Inst::StoreLocal {
                            disp: 0,
                            off,
                            value,
                            kind,
                            nsw,
                            ..
                        } if slots.contains(off) => {
                            let w = if mixed_slots.contains(off) {
                                store_byte_width(*kind).unwrap_or(8)
                            } else {
                                8
                            };
                            // It becomes the renormalization the slot holds.
                            let marked = *nsw
                                && !escape.escapes(*off)
                                && narrow_load
                                    .get(off)
                                    .is_some_and(|&k| signed_narrow_bits(k).is_some());
                            let marked = marked
                                || (bits.get(off) == Some(&SlotClass::Int)
                                    && fp_double(func, *value));
                            saved.push((*off, current.get(off).copied()));
                            current.insert(*off, (if marked { id } else { *value }, w));
                            // The stores of a slot whose address is
                            // taken stay: memory holds the current
                            // value once a pointer to it exists.
                            if !escape.escapes(*off) {
                                if marked {
                                    marked_stores.push(id);
                                    marked_value.insert(id, *value);
                                } else {
                                    redirect[id as usize] = Some(*value);
                                }
                                store_ids.push(id);
                                store_slot.insert(id, *off);
                            }
                        }
                        Inst::LoadLocal {
                            disp: 0, off, kind, ..
                        } if slots.contains(off) && !cursor.escaped(*off) => {
                            match current.get(off).copied() {
                                Some((r, sw)) => {
                                    // A mixed-width slot's load is served
                                    // from a single reaching store; if it
                                    // reads wider than that store wrote,
                                    // the high bytes are indeterminate, so
                                    // keep the whole slot in memory.
                                    if mixed_slots.contains(off)
                                        && load_byte_width(*kind).unwrap_or(8) > sw
                                    {
                                        failed.insert(*off);
                                    }
                                    redirect[id as usize] = Some(r);
                                    load_slot.insert(id, *off);
                                }
                                None => undef_loads.push((id, *off)),
                            }
                        }
                        _ => {}
                    }
                }
                // CFG successors: push the reaching value at this
                // block's exit onto each successor phi's `incoming`
                // so the per-arch emit can emit the predecessor-exit
                // move that materializes the merged value in the
                // phi's place. Order matches the dom-tree walk; the
                // BlockId tag makes lookup positional-independent.
                let term = func.blocks[b as usize].terminator;
                for succ in successors(&term, &func.computed_goto_targets, &func.jump_tables) {
                    for (slot, phi_id) in &phis_at[succ as usize].clone() {
                        let val = current.get(slot).map_or(undef, |&(v, _)| v);
                        undef_read |= val == undef;
                        if let Inst::Phi { incoming, .. } = &mut func.insts[*phi_id as usize] {
                            incoming.push((b as BlockId, val));
                        }
                    }
                }
                stack.push(Frame::Restore(saved));
                for &c in children[b as usize].iter().rev() {
                    stack.push(Frame::Visit(c));
                }
            }
        }
    }

    // Drop every record for a slot that could not be fully promoted
    // (a mixed-width load wider than its store): leave its loads and
    // stores in memory untouched.
    if !failed.is_empty() {
        for (id, slot) in load_slot.iter().chain(store_slot.iter()) {
            if failed.contains(slot) {
                redirect[*id as usize] = None;
            }
        }
        store_ids.retain(|id| !failed.contains(&store_slot[id]));
        undef_loads.retain(|(_, slot)| !failed.contains(slot));
    }
    marked_stores.retain(|id| !failed.contains(&store_slot[id]));
    if redirect.iter().all(|r| r.is_none()) && marked_stores.is_empty() && undef_loads.is_empty() {
        func.insts.truncate(undef as usize);
        return Vec::new();
    }
    for &id in &marked_stores {
        if let Inst::StoreLocal {
            disp: 0,
            off,
            value,
            ..
        } = func.insts[id as usize]
            && let Some(&kind) = narrow_load.get(&off)
        {
            func.insts[id as usize] = Inst::Extend {
                value,
                kind,
                nsw: true,
            };
        } else if let Inst::StoreLocal {
            disp: 0,
            off,
            value,
            ..
        } = func.insts[id as usize]
            && bits.contains_key(&off)
        {
            func.insts[id as usize] = Inst::FpCast {
                kind: FpCastKind::FpBits,
                value,
            };
        }
    }
    // A load of the other register file's kind casts the slot's bits.
    for (&load_id, slot) in &load_slot {
        let (Some(&class), Some(v)) = (bits.get(slot), redirect[load_id as usize]) else {
            continue;
        };
        let Inst::LoadLocal { kind, .. } = func.insts[load_id as usize] else {
            continue;
        };
        let cast = match (class, kind) {
            (SlotClass::Int, LoadKind::F64) => FpCastKind::BitsFp,
            (SlotClass::Fp(_), LoadKind::I64) => FpCastKind::FpBits,
            _ => continue,
        };
        func.insts[load_id as usize] = Inst::FpCast {
            kind: cast,
            value: v,
        };
        redirect[load_id as usize] = None;
    }
    // Bits moved back to the file they came from are the value they were;
    // the reaching values are final once every load above is a cast.
    for (&load_id, slot) in &load_slot {
        let Inst::FpCast { kind, value } = func.insts[load_id as usize] else {
            continue;
        };
        if bits.contains_key(slot)
            && let Inst::FpCast {
                kind: inner,
                value: x,
            } = func.insts[resolve(&redirect, value) as usize]
            && matches!(
                (kind, inner),
                (FpCastKind::BitsFp, FpCastKind::FpBits) | (FpCastKind::FpBits, FpCastKind::BitsFp)
            )
        {
            redirect[load_id as usize] = Some(x);
        }
    }
    let marked: crate::hash::HashSet<u32> = marked_stores.iter().copied().collect();
    store_ids.retain(|id| !marked.contains(id));

    // Narrow loads keep their own id but become an extension of the
    // reaching value, so their consumers read the same low bytes the
    // frame round-trip produced (masked for an unsigned kind,
    // sign-extended for a signed one). The store value keeps its full
    // width for the assignment expression. The value operand is left
    // unresolved here; the operand rewrite below threads it through
    // the redirect chain.
    if !narrow_load.is_empty() || !mixed_slots.is_empty() {
        for (&load_id, &slot) in &load_slot {
            // The extension kind is the slot's single narrow kind, or --
            // for a mixed-width slot -- this load's own kind when narrow
            // (a full-width load of such a slot needs none).
            let kind = if let Some(&k) = narrow_load.get(&slot) {
                Some(k)
            } else if mixed_slots.contains(&slot) {
                match func.insts[load_id as usize] {
                    Inst::LoadLocal { disp: 0, kind, .. }
                        if load_byte_width(kind).map(|w| w < 8).unwrap_or(false) =>
                    {
                        Some(kind)
                    }
                    _ => None,
                }
            } else {
                None
            };
            if let Some(kind) = kind
                && let Some(v) = redirect[load_id as usize]
            {
                // Past a marked store a load reads the stored value, as past
                // an unmarked one; the slot's phis merge the renormalization.
                let v = marked_value.get(&v).copied().unwrap_or(v);
                redirect[load_id as usize] = Some(v);
                // The reaching value is already canonically
                // sign-extended for its own kind when it is an
                // `Inst::ParamRef { kind: pkind, .. }` whose
                // `pkind` matches this narrow load's kind. Skip
                // the redundant `Inst::Extend` wrapper and leave
                // the redirect in place so consumers point
                // directly at the ParamRef value. The same applies
                // when the reaching value is itself an
                // `Inst::Extend` of the matching kind, or an
                // `Inst::Imm` whose value already fits in the
                // narrow kind's representable range (no
                // re-extension or masking changes the value).
                let already_extended = matches!(
                    func.insts.get(v as usize),
                    Some(Inst::ParamRef { kind: pkind, .. }) if *pkind == kind
                ) || matches!(
                    func.insts.get(v as usize),
                    Some(Inst::Extend { kind: pkind, .. }) if *pkind == kind
                ) || matches!(
                    func.insts.get(v as usize),
                    Some(Inst::Imm(k)) if imm_fits_load_kind(*k, kind)
                );
                if already_extended {
                    continue;
                }
                func.insts[load_id as usize] = narrow_load_replacement(kind, v);
                redirect[load_id as usize] = None;
            }
        }
    }

    // Resolve a value through the redirect chain to a stable id.
    fn resolve(redirect: &[Option<ValueId>], mut v: ValueId) -> ValueId {
        let mut guard = 0;
        while v != NO_VALUE {
            match redirect[v as usize] {
                Some(t) if t != v => {
                    v = t;
                    guard += 1;
                    if guard > redirect.len() {
                        break;
                    }
                }
                _ => break,
            }
        }
        v
    }

    // Rewrite every operand, terminator value, and block accumulator.
    for inst in func.insts.iter_mut() {
        inst.for_each_operand_mut(|op| *op = resolve(&redirect, *op));
    }
    for block in func.blocks.iter_mut() {
        block
            .terminator
            .for_each_operand_mut(|v| *v = resolve(&redirect, *v));
    }
    // Neutralize the promoted stores and loads, so the frame compaction sees
    // the slot unreferenced; every id stays stable.
    for &id in &store_ids {
        func.insts[id as usize] = Inst::Imm(0);
    }
    for (&id, slot) in &load_slot {
        if redirect[id as usize].is_some() && !failed.contains(slot) {
            func.insts[id as usize] = Inst::Imm(0);
        }
    }
    for &(id, _) in &undef_loads {
        func.insts[id as usize] = Inst::Undef;
    }
    if undef_read {
        move_into_entry(func, undef);
    } else {
        func.insts.truncate(undef as usize);
    }
    // The promoted slots no longer hold a live value; report them so
    // the debug-info emitter drops their frame location.
    store_ids
        .iter()
        .chain(&marked_stores)
        .filter_map(|id| store_slot.get(id).copied())
        .chain(undef_loads.iter().map(|&(_, slot)| slot))
        .collect::<BTreeSet<i64>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::super::ir::{
        Block, FpCastKind, Inst, LoadKind, NO_VALUE, StoreKind, Terminator,
    };
    use super::*;

    fn empty_block(term: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..0,
            terminator: term,
        }
    }

    /// The successor graph is held for the block list and jump tables it
    /// was built from: a read keeps it, and a write to a jump table or to a
    /// terminator builds it afresh.
    #[test]
    fn the_held_successor_graph_follows_the_blocks_and_tables() {
        let mut f = FunctionSsa {
            blocks: alloc::vec![
                empty_block(Terminator::AsmGoto { table: 0 }),
                empty_block(Terminator::Jmp(2)),
                empty_block(Terminator::Return(None)),
            ]
            .into(),
            jump_tables: alloc::vec![alloc::vec![1]].into(),
            ..Default::default()
        };
        let first = SuccGraph::current(&f);
        assert!(alloc::sync::Arc::ptr_eq(&first, &SuccGraph::current(&f)));
        assert_eq!(first.of(0), [1]);
        f.jump_tables[0].push(2);
        assert_eq!(SuccGraph::current(&f).of(0), [1, 2]);
        f.blocks[1].terminator = Terminator::Return(None);
        assert!(SuccGraph::current(&f).of(1).is_empty());
        assert_eq!(check_held_cfg(&f), Ok(()));
    }

    /// The dominator tree is held under the successor graph's key: a read
    /// shares it, and a write to a terminator derives it afresh.
    #[test]
    fn the_held_dominator_tree_follows_the_blocks() {
        let mut f = FunctionSsa {
            blocks: alloc::vec![
                empty_block(Terminator::Jmp(1)),
                empty_block(Terminator::Jmp(2)),
                empty_block(Terminator::Return(None)),
            ]
            .into(),
            ..Default::default()
        };
        let first = dominators(&f);
        assert!(alloc::sync::Arc::ptr_eq(&first, &dominators(&f)));
        assert_eq!(*first, [0, 0, 1]);
        f.blocks[0].terminator = Terminator::Jmp(2);
        assert_eq!(*dominators(&f), [0, NO_BLOCK, 0]);
        assert_eq!(check_held_cfg(&f), Ok(()));
    }

    /// Give every `LocalAddr` a reader, a store through it at the end of
    /// the last block, so its slot escapes.
    fn with_read_addresses(
        mut insts: Vec<Inst>,
        mut blocks: Vec<Block>,
    ) -> (Vec<Inst>, Vec<Block>) {
        let n = insts.len() as ValueId;
        let addrs: Vec<ValueId> = (0..n)
            .filter(|&v| matches!(insts[v as usize], Inst::LocalAddr(_)))
            .collect();
        for a in addrs {
            insts.push(Inst::Store {
                addr: a,
                disp: 0,
                value: a,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            });
        }
        if let Some(b) = blocks.last_mut()
            && b.inst_range.end == n
        {
            b.inst_range.end = insts.len() as ValueId;
        }
        (insts, blocks)
    }

    fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        FunctionSsa {
            use_counts: Default::default(),
            settled: Default::default(),
            cfg: Default::default(),
            seh_scopes: Vec::new(),
            block_seh: Vec::new(),
            predicted: Vec::new(),
            funclet_slots: Vec::new(),
            name: alloc::string::String::new(),
            ent_pc: 0,
            end_pc: 0,
            locals: 0,
            ssp: crate::c5::ir::SspFacts::default(),
            n_params: 0,
            is_variadic: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_naked: false,
            is_noreturn: false,
            conv: crate::c5::codegen::CallConv::Target,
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
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            cmp32: Vec::new().into(),
            div32: Vec::new().into(),
            low_word_tests: Vec::new(),
            param_fp_mask: crate::c5::ir::FpMask::EMPTY,
            param_widths: crate::c5::ir::ArgWidths::default(),
            agg_descs: alloc::vec::Vec::new(),
            param_aggs: alloc::vec::Vec::new(),
            param_local_slots: alloc::vec::Vec::new(),
            ret_agg: None,
            sve_pcs: None,
            ret_is_fp: false,
            ret_type_tag: None,
            indirect_result_slot: 0,
            computed_goto_targets: Default::default(),
            label_data_relocs: Vec::new(),
            jump_tables: Default::default(),
            synthetic_base: 0,
            multi_cell_slots: Vec::new(),
            array_slots: Vec::new(),
            vector_objects: Vec::new(),
            owned_params: Vec::new(),
            over_aligned: Default::default(),
            frame_align: 0,
            realign_region_bytes: 0,
            has_returns_twice_call: false,
            did_unroll: false,
            did_inline: false,
            frees_rbp: false,
            fenv_access: false,
            ret_low_word: false,
            insts: insts.into(),
            blocks: blocks.into(),
            extern_call_refs: Vec::new(),
            extern_imm_code_refs: Vec::new(),
            extern_imm_data_refs: Vec::new(),
            extern_tls_refs: Vec::new(),
        }
    }

    /// A predecessor whose branch reads the phi heading it takes the read a
    /// load through an address phi splits into after that phi: `e && (*i =
    /// h)` ends in a block of one phi its branch tests, and `*h` below reads
    /// the objects the phi merges. The SSA check holds after every pass.
    #[test]
    fn a_split_read_follows_the_phi_its_predecessor_branches_on() {
        let src = "int a(int *e) {\n\
                       int **g = 0; int ***h = &g; int ****i = &h;\n\
                       if (e && (*i = h)) ;\n\
                       return 0 == *h;\n\
                   }\n\
                   int b(void) { int c; return a(&c); }\n";
        for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
            let opts = crate::CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true);
            let program =
                crate::Compiler::with_options(alloc::string::String::from(src), target, opts)
                    .compile()
                    .expect("compile");
            let native = crate::NativeOptions {
                output_kind: crate::OutputKind::Relocatable,
                ..crate::NativeOptions::new()
                    .with_optimize()
                    .with_verify_ssa()
            };
            crate::c5::codegen::lower_for(&program, target, native).expect("lower");
        }
    }

    /// `scc` groups a cycle into one component and numbers the
    /// components so that every condensation edge points at a lower id.
    /// Both group-lifetime sweeps in `slot_coalesce` read the relation
    /// off that order in a single pass, so a violation would silently
    /// truncate a lifetime.
    #[test]
    fn scc_numbers_components_in_reverse_topological_order() {
        // 0 -> 1 -> 2 -> 1 (cycle), 2 -> 3 (exit); 4 is unreachable and
        // branches into the cycle.
        let blocks = alloc::vec![
            empty_block(Terminator::Jmp(1)),
            empty_block(Terminator::Jmp(2)),
            empty_block(Terminator::Bz {
                cond: NO_VALUE,
                target: 1,
                fall_through: 3,
            }),
            empty_block(Terminator::Return(None)),
            empty_block(Terminator::Jmp(1)),
        ];
        let f = func_with(Vec::new(), blocks);
        let g = SuccGraph::new(&f);
        let (comp, ncomp) = g.scc();
        assert_eq!(ncomp, 4, "the 1-2 cycle is one component, the rest single");
        assert_eq!(comp[1], comp[2], "a cycle is one component");
        for b in [0usize, 3, 4] {
            assert_ne!(comp[b], comp[1]);
        }
        for b in 0..f.blocks.len() {
            for &s in g.of(b as BlockId) {
                let (c, d) = (comp[b], comp[s as usize]);
                assert!(
                    d <= c,
                    "edge {b}->{s} crosses components {c}->{d} the wrong way"
                );
            }
        }
        let (off, by_comp) = SuccGraph::blocks_by_comp(&comp, ncomp);
        assert_eq!(by_comp.len(), f.blocks.len());
        for c in 0..ncomp {
            for &b in &by_comp[off[c] as usize..off[c + 1] as usize] {
                assert_eq!(comp[b as usize] as usize, c);
            }
        }
    }

    #[test]
    fn address_taken_slot_is_not_address_free() {
        // Slot -1 is loaded and stored; slot -2 has its address
        // taken. Only -1 is address-free.
        let insts = alloc::vec![
            Inst::Imm(1),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::LocalAddr(-2),
            Inst::StoreLocal {
                disp: 0,
                off: -2,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        ];
        let blocks = alloc::vec![empty_block(Terminator::Return(None))];
        let (insts, blocks) = with_read_addresses(insts, blocks);
        let f = func_with(insts, blocks);
        let p = address_free_slots(&f);
        assert!(p.contains(&-1), "address-free slot -1 should be promotable");
        assert!(
            !p.contains(&-2),
            "address-taken slot -2 must not be promotable"
        );
    }

    #[test]
    fn volatile_slot_is_not_promotable() {
        // Slot -1 is accessed only through volatile LoadLocal /
        // StoreLocal (C99 6.7.3p6): every access must reach memory,
        // so the slot is excluded from promotion.
        let insts = alloc::vec![
            Inst::Imm(1),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: true,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: true,
            },
        ];
        let blocks = alloc::vec![empty_block(Terminator::Return(Some(2)))];
        let f = func_with(insts, blocks);
        assert!(
            !address_free_slots(&f).contains(&-1),
            "volatile-accessed slot -1 must stay memory-resident"
        );
    }

    #[test]
    fn run_neutralizes_writes_to_write_only_slot() {
        // Address-free slot -1 is stored twice (two distinct int
        // values) and never loaded; both stores are dead per C99
        // 6.2.4p2 and must be neutralized to `Inst::Imm(0)` so the
        // dead-pure emit drops them.
        let insts = alloc::vec![
            Inst::Imm(1),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I32,
                volatile: false,
                nsw: false,
            },
            Inst::Imm(2),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 2,
                kind: StoreKind::I32,
                volatile: false,
                nsw: false,
            },
            Inst::Imm(99),
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..5,
            terminator: Terminator::Return(Some(4)),
        }];
        let mut f = func_with(insts, blocks);
        let _ = run(&mut f);
        // Both StoreLocal positions now hold Imm(0).
        match &f.insts[1] {
            Inst::Imm(0) => {}
            other => panic!("expected first StoreLocal to be neutralized, got {other:?}"),
        }
        match &f.insts[3] {
            Inst::Imm(0) => {}
            other => panic!("expected second StoreLocal to be neutralized, got {other:?}"),
        }
        // The Return's value still points at Imm(99).
        match f.blocks[0].terminator {
            Terminator::Return(Some(v)) => assert_eq!(v, 4),
            ref other => panic!("terminator should still return v4, got {other:?}"),
        }
        // The Imm RHS of the first StoreLocal is still in the IR
        // (the emit's is_dead_pure check drops it because the
        // neutralized store no longer references it); confirm the
        // Imm(99) used by Return is also still in place and
        // unmodified.
        match &f.insts[0] {
            Inst::Imm(1) => {}
            other => panic!("first store's RHS Imm(1) must remain, got {other:?}"),
        }
        match &f.insts[4] {
            Inst::Imm(99) => {}
            other => panic!("returned Imm(99) must remain, got {other:?}"),
        }
        // No StoreLocal targeting slot -1 survives.
        for (i, inst) in f.insts.iter().enumerate() {
            if let Inst::StoreLocal {
                disp: 0, off: -1, ..
            } = inst
            {
                panic!("StoreLocal to slot -1 at id {i} should have been neutralized");
            }
        }
    }

    #[test]
    fn dominance_of_a_diamond() {
        // 0 -> {1, 2} -> 3. Both arms join at 3.
        let blocks = alloc::vec![
            empty_block(Terminator::Bz {
                cond: NO_VALUE,
                target: 1,
                fall_through: 2,
            }),
            empty_block(Terminator::Jmp(3)),
            empty_block(Terminator::Jmp(3)),
            empty_block(Terminator::Return(None)),
        ];
        let f = func_with(Vec::new(), blocks);
        let idom = dominators(&f);
        // Every block is dominated directly by the entry.
        assert_eq!(*idom, alloc::vec![0, 0, 0, 0]);
        let df = dominance_frontiers(&f, &idom);
        assert_eq!(df[0], BTreeSet::new());
        assert_eq!(df[1], BTreeSet::from([3]));
        assert_eq!(df[2], BTreeSet::from([3]));
        assert_eq!(df[3], BTreeSet::new());
    }

    #[test]
    fn dominance_of_a_loop() {
        // 0 -> 1(header); 1 -> {3(exit), 2(body)}; 2 -> 1(back edge).
        let blocks = alloc::vec![
            empty_block(Terminator::Jmp(1)),
            empty_block(Terminator::Bz {
                cond: NO_VALUE,
                target: 3,
                fall_through: 2,
            }),
            empty_block(Terminator::Jmp(1)),
            empty_block(Terminator::Return(None)),
        ];
        let f = func_with(Vec::new(), blocks);
        let idom = dominators(&f);
        assert_eq!(idom[0], 0);
        assert_eq!(idom[1], 0, "loop header dominated by entry, not body");
        assert_eq!(idom[2], 1);
        assert_eq!(idom[3], 1);
        let df = dominance_frontiers(&f, &idom);
        // The back edge puts the header in the body's (and its own)
        // dominance frontier.
        assert!(df[2].contains(&1), "back edge -> header in body DF");
        assert!(df[1].contains(&1), "loop header is in its own DF");
    }

    #[test]
    fn a_phi_naming_its_later_predecessor_first_reads_each_object() {
        // Block 0 branches to blocks 1 and 2, each storing its own object
        // and passing its address to block 3's phi, which names block 2
        // first; block 3 loads through the phi.
        let store = |off, value| Inst::StoreLocal {
            disp: 0,
            off,
            value,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        };
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::Imm(7),
            store(-1, 1),
            Inst::LocalAddr(-1),
            Inst::Imm(9),
            store(-2, 4),
            Inst::LocalAddr(-2),
            Inst::Phi {
                incoming: alloc::vec![(2, 6), (1, 3)],
                kind: LoadKind::I64,
            },
            Inst::Load {
                addr: 7,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ];
        let block = |range: core::ops::Range<ValueId>, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        };
        let blocks = alloc::vec![
            block(
                0..1,
                Terminator::Bz {
                    cond: 0,
                    target: 2,
                    fall_through: 1,
                },
            ),
            block(1..4, Terminator::Jmp(3)),
            block(4..7, Terminator::Jmp(3)),
            block(7..9, Terminator::Return(Some(8))),
        ];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        let value = |mut v: ValueId| {
            while let Some(Inst::Copy { value, .. }) = f.insts.get(v as usize) {
                v = *value;
            }
            f.insts.get(v as usize).cloned()
        };
        let Terminator::Return(Some(r)) = f.blocks[3].terminator else {
            panic!("{:?}", f.blocks[3].terminator)
        };
        let Some(Inst::Phi { incoming, .. }) = value(r) else {
            panic!("{:?}", f.insts)
        };
        let arms: Vec<(BlockId, Option<i64>)> = incoming
            .iter()
            .map(|&(b, v)| match value(v) {
                Some(Inst::Imm(k)) => (b, Some(k)),
                _ => (b, None),
            })
            .collect();
        assert_eq!(
            arms,
            alloc::vec![(2, Some(9)), (1, Some(7))],
            "{:?}",
            f.insts
        );
    }

    /// Block 0 branches to blocks 1 and 2; block 1 stores 7 in object -1
    /// and passes its address to block 3's phi, block 2 passes the pointer
    /// parameter, and block 3 loads through the phi. `jump` is block 2's
    /// terminator.
    fn object_or_pointer(jump: Terminator) -> FunctionSsa {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            }, // v0
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            }, // v1
            Inst::Imm(7),        // v2
            store(2),            // v3
            Inst::LocalAddr(-1), // v4
            Inst::Phi {
                incoming: alloc::vec![(1, 4), (2, 1)],
                kind: LoadKind::I64,
            }, // v5
            Inst::Load {
                addr: 5,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            }, // v6
        ];
        let blocks = alloc::vec![
            block(
                0..2,
                Terminator::Bz {
                    cond: 0,
                    target: 2,
                    fall_through: 1,
                },
            ),
            block(2..5, Terminator::Jmp(3)),
            block(5..5, jump),
            block(5..7, Terminator::Return(Some(6))),
        ];
        func_with(insts, blocks)
    }

    /// A phi choosing an object or memory elsewhere: the object's arm reads
    /// the value stored and the other loads through its pointer at the end
    /// of its predecessor, so the object keeps no address.
    #[test]
    fn a_phi_of_an_object_and_a_pointer_reads_each_arm() {
        let mut f = object_or_pointer(Terminator::Jmp(3));
        run(&mut f);
        let value = |mut v: ValueId| {
            while let Some(Inst::Copy { value, .. }) = f.insts.get(v as usize) {
                v = *value;
            }
            f.insts.get(v as usize).cloned()
        };
        let Terminator::Return(Some(r)) = f.blocks[3].terminator else {
            panic!("{:?}", f.blocks[3].terminator)
        };
        let Some(Inst::Phi { incoming, .. }) = value(r) else {
            panic!("{:?}", f.insts)
        };
        let arms: Vec<_> = incoming.iter().map(|&(b, v)| (b, value(v))).collect();
        assert!(
            matches!(
                arms.as_slice(),
                [
                    (1, Some(Inst::Imm(7))),
                    (
                        2,
                        Some(Inst::Load {
                            addr: 1,
                            disp: 0,
                            ..
                        })
                    )
                ]
            ),
            "{:?}",
            f.insts
        );
        let reads_through_pointer = (f.blocks[2].inst_range.clone())
            .any(|v| matches!(f.insts[v as usize], Inst::Load { addr: 1, .. }));
        assert!(reads_through_pointer, "{:?} {:?}", f.insts, f.blocks);
        assert!(!reads_an_address(&f), "{:?}", f.insts);
    }

    /// Whether an operand names a frame object's address.
    fn reads_an_address(f: &FunctionSsa) -> bool {
        let mut any = false;
        for inst in &f.insts {
            inst.for_each_operand(|v| any |= matches!(f.insts[v as usize], Inst::LocalAddr(_)));
        }
        any
    }

    /// The pointer's predecessor branching elsewhere too keeps the load
    /// through the phi: hoisted there, it would read memory on a path that
    /// never read it.
    #[test]
    fn a_pointer_arm_from_a_conditional_predecessor_keeps_the_phi() {
        let mut f = object_or_pointer(Terminator::Bnz {
            cond: 0,
            target: 3,
            fall_through: 1,
        });
        run(&mut f);
        let through_phi = |i: &Inst| match i {
            Inst::Load { addr, .. } => matches!(f.insts[*addr as usize], Inst::Phi { .. }),
            _ => false,
        };
        assert!(f.insts.iter().any(through_phi), "{:?}", f.insts);
    }

    /// A phi the promotion forms -- a pointer local set to an object's
    /// address or to the pointer parameter -- is split as one already in
    /// the tape is, and the object promotes.
    #[test]
    fn a_phi_the_promotion_forms_is_split() {
        let ptr = |value| Inst::StoreLocal {
            disp: 0,
            off: -2,
            value,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        };
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            }, // v0
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            }, // v1
            Inst::Imm(7),        // v2
            store(2),            // v3
            Inst::LocalAddr(-1), // v4
            ptr(4),              // v5
            ptr(1),              // v6
            Inst::LoadLocal {
                disp: 0,
                off: -2,
                kind: LoadKind::I64,
                volatile: false,
            }, // v7
            Inst::Load {
                addr: 7,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            }, // v8
        ];
        let blocks = alloc::vec![
            block(
                0..2,
                Terminator::Bz {
                    cond: 0,
                    target: 2,
                    fall_through: 1,
                },
            ),
            block(2..6, Terminator::Jmp(3)),
            block(6..7, Terminator::Jmp(3)),
            block(7..9, Terminator::Return(Some(8))),
        ];
        let mut f = func_with(insts, blocks);
        f.locals = 2;
        let promoted = run(&mut f);
        assert!(
            promoted.contains(&-1) && promoted.contains(&-2),
            "{promoted:?}"
        );
        let in_frame = |i: &Inst| matches!(i, Inst::LoadLocal { .. } | Inst::StoreLocal { .. });
        assert!(!f.insts.iter().any(in_frame), "{:?}", f.insts);
        assert!(!reads_an_address(&f), "{:?}", f.insts);
    }

    #[test]
    fn run_promotes_dominating_store_to_cross_block_load() {
        // Block 0: x = 5 (slot -1), jmp 1. Block 1: return x.
        // The store dominates the load with no merge, so x promotes:
        // the store becomes Imm(0) (neutralized) and the return reads
        // the stored value directly.
        let insts = alloc::vec![
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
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
                inst_range: 2..3,
                terminator: Terminator::Return(Some(2)),
            },
        ];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        // The store and the load are neutralized.
        assert!(matches!(f.insts[1], Inst::Imm(0)));
        assert!(matches!(f.insts[2], Inst::Imm(0)));
        // The return now reads the stored value (id 0), not the load.
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Return(Some(0))
        ));
    }

    /// A slot written as a double in block 0 and read in block 1, where
    /// `tail` follows the load of `load`.
    fn bits_slot(load: LoadKind, tail: Vec<Inst>, ret: ValueId) -> FunctionSsa {
        let mut insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::F64,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::F64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: load,
                volatile: false,
            },
        ];
        insts.extend(tail);
        let end = insts.len() as u32;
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
                inst_range: 2..end,
                terminator: Terminator::Return(Some(ret)),
            },
        ];
        func_with(insts, blocks)
    }

    /// A slot written as a double and as an integer lives in the integer
    /// file: the double's store moves its bits there, and a read as a
    /// double moves them back.
    #[test]
    fn a_slot_written_in_both_register_files_moves_the_bits() {
        let tail = alloc::vec![
            Inst::BinopI {
                op: BinOp::Xor,
                lhs: 2,
                rhs_imm: 1,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::F64,
                volatile: false,
            },
        ];
        let mut f = bits_slot(LoadKind::I64, tail, 5);
        run(&mut f);
        assert!(
            matches!(
                f.insts[1],
                Inst::FpCast {
                    kind: FpCastKind::FpBits,
                    value: 0
                }
            ),
            "{:?}",
            f.insts
        );
        assert!(
            matches!(f.insts[3], Inst::BinopI { lhs: 1, .. }),
            "{:?}",
            f.insts
        );
        assert!(
            matches!(
                f.insts[5],
                Inst::FpCast {
                    kind: FpCastKind::BitsFp,
                    value: 3
                }
            ),
            "{:?}",
            f.insts
        );
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Return(Some(5))
        ));
    }

    /// A slot written only as a double and read as an integer stays in the
    /// FP file; the read moves the bits.
    #[test]
    fn a_double_read_as_an_integer_moves_the_bits() {
        let mut f = bits_slot(LoadKind::I64, Vec::new(), 2);
        run(&mut f);
        assert!(
            matches!(
                f.insts[2],
                Inst::FpCast {
                    kind: FpCastKind::FpBits,
                    value: 0
                }
            ),
            "{:?}",
            f.insts
        );
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Return(Some(2))
        ));
    }

    /// A double's store read as the stored value cannot become the bits, so
    /// a slot that also holds an integer keeps it in memory.
    #[test]
    fn a_read_store_keeps_a_two_file_slot_in_memory() {
        let tail = alloc::vec![
            Inst::Fneg(1),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 2,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        ];
        let mut f = bits_slot(LoadKind::I64, tail, 3);
        run(&mut f);
        assert!(
            matches!(f.insts[1], Inst::StoreLocal { .. }),
            "{:?}",
            f.insts
        );
        assert!(
            matches!(f.insts[2], Inst::LoadLocal { .. }),
            "{:?}",
            f.insts
        );
    }

    /// An 8-byte copy between two one-cell objects, its addresses computed
    /// just ahead of it, is a load and a store, and both objects promote:
    /// the copy of a double's bits returns their cast.
    #[test]
    fn a_word_copy_between_objects_promotes_both() {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::F64,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -2,
                value: 0,
                kind: StoreKind::F64,
                volatile: false,
                nsw: false,
            },
            Inst::LocalAddr(-1),
            Inst::LocalAddr(-2),
            Inst::Mcpy {
                dst: 2,
                src: 3,
                size: 8,
                align: 8,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..6,
            terminator: Terminator::Return(Some(5)),
        }];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        assert!(
            matches!(
                f.insts[2],
                Inst::FpCast {
                    kind: FpCastKind::FpBits,
                    value: 0
                }
            ),
            "{:?}",
            f.insts
        );
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
            "{:?}",
            f.insts
        );
        assert!(
            !f.insts
                .iter()
                .any(|i| matches!(i, Inst::Mcpy { .. } | Inst::LocalAddr(_)))
        );
    }

    /// A double's bits moved through an integer slot and read back as a
    /// double are the double.
    #[test]
    fn bits_moved_back_to_their_file_are_the_value() {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::F64,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::F64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -2,
                value: 2,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -2,
                kind: LoadKind::F64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..5,
            terminator: Terminator::Return(Some(4)),
        }];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(0))),
            "{:?}",
            f.insts
        );
    }

    /// A constant stored at an FP kind and read back at that kind, in the
    /// shape of `run_promotes_dominating_store_to_cross_block_load`.
    fn constant_slot(store: StoreKind, load: LoadKind, f32_flag: bool) -> FunctionSsa {
        let insts = alloc::vec![
            Inst::Imm(0x3ff8_0000_0000_0000),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: store,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: load,
                volatile: false,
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
                inst_range: 2..3,
                terminator: Terminator::Return(Some(2)),
            },
        ];
        let mut f = func_with(insts, blocks);
        f.f32_values[0] = f32_flag;
        f
    }

    /// A constant stored at `F64`, or at `F32` with the single-precision flag,
    /// is an FP store: the slot promotes and the return reads the constant.
    #[test]
    fn run_promotes_a_constant_stored_at_an_fp_kind() {
        for (store, load) in [
            (StoreKind::F64, LoadKind::F64),
            (StoreKind::F32, LoadKind::F32),
        ] {
            let mut f = constant_slot(store, load, true);
            run(&mut f);
            assert!(
                matches!(f.blocks[1].terminator, Terminator::Return(Some(0))),
                "{store:?}: {:?}",
                f.insts
            );
        }
        let mut f = constant_slot(StoreKind::F32, LoadKind::F32, false);
        run(&mut f);
        assert!(
            matches!(f.insts[1], Inst::StoreLocal { disp: 0, .. }),
            "an unflagged constant at F32 stays in memory: {:?}",
            f.insts
        );
    }

    /// A double slot written with a constant on one path and a converted
    /// integer on the other promotes through a phi.
    #[test]
    fn run_promotes_a_double_slot_merging_a_constant_and_a_conversion() {
        let insts = alloc::vec![
            Inst::Imm(0), // v0: 0.0
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::F64,
                volatile: false,
                nsw: false,
            }, // v1
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            }, // v2
            Inst::FpCast {
                kind: FpCastKind::IntToFp,
                value: 2,
            }, // v3
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::F64,
                volatile: false,
                nsw: false,
            }, // v4
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::F64,
                volatile: false,
            }, // v5
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..3,
                terminator: Terminator::Bz {
                    cond: 2,
                    target: 2,
                    fall_through: 1,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..5,
                terminator: Terminator::Jmp(2),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..6,
                terminator: Terminator::Return(Some(5)),
            },
        ];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        assert!(
            !f.insts.iter().any(|i| matches!(
                i,
                Inst::StoreLocal { disp: 0, .. } | Inst::LoadLocal { disp: 0, .. }
            )),
            "the slot promotes: {:?}",
            f.insts
        );
    }

    #[test]
    fn run_leaves_address_taken_slot_in_memory() {
        // Slot -1's load sits past the `LocalAddr`; run must not touch it.
        let insts = alloc::vec![
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LocalAddr(-1),
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..4,
            terminator: Terminator::Return(Some(3)),
        }];
        let (insts, blocks) = with_read_addresses(insts, blocks);
        let mut f = func_with(insts, blocks);
        run(&mut f);
        assert!(
            matches!(f.insts[1], Inst::StoreLocal { disp: 0, .. }),
            "address-taken slot's store must remain"
        );
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Return(Some(3))
        ));
    }

    #[test]
    fn run_promotes_address_free_slot_with_alloca_present() {
        // A non-zero `AllocaInit` marks a dynamic-sp function. Its
        // reserved slot rides sp, but the fixed locals and the
        // allocator spills stay frame-pointer-relative, so an
        // address-free slot still promotes. Slot -1 is stored then
        // loaded with `AllocaInit(-8)` present: the store neutralizes
        // and the load redirects to the stored value.
        let insts = alloc::vec![
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::AllocaInit(-8),
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..4,
            terminator: Terminator::Return(Some(3)),
        }];
        let mut f = func_with(insts, blocks);
        let promoted = run(&mut f);
        assert!(
            promoted.contains(&-1),
            "address-free slot -1 must promote despite AllocaInit"
        );
        assert!(matches!(f.insts[1], Inst::Imm(0)), "store must neutralize");
        assert!(
            matches!(f.insts[2], Inst::AllocaInit(-8)),
            "AllocaInit marker must survive the rewrite"
        );
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Return(Some(0))
        ));
    }

    /// `AllocaInit(off)` reserves slot `off` for the alloca bookkeeping, so
    /// an access to it never promotes.
    #[test]
    fn run_keeps_the_reserved_alloca_slot_in_memory() {
        let insts = alloc::vec![
            Inst::AllocaInit(-8),
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -8,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -8,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..4,
            terminator: Terminator::Return(Some(3)),
        }];
        let mut f = func_with(insts, blocks);
        assert!(run(&mut f).is_empty());
        assert!(matches!(f.insts[3], Inst::LoadLocal { off: -8, .. }));
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Return(Some(3))
        ));
    }

    #[test]
    fn run_sign_extends_signed_narrow_load() {
        // A signed char (I8) slot promotes: the load becomes an
        // `Extend` of the reaching value, reproducing the sign
        // extension a frame load performs. The store is neutralized.
        let insts = alloc::vec![
            Inst::Imm(300),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I8,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I8,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        assert!(
            matches!(
                f.insts[2],
                Inst::Extend {
                    value: 0,
                    kind: LoadKind::I8,
                    ..
                }
            ),
            "load should become Extend, got {:?}",
            f.insts[2]
        );
        assert!(matches!(f.insts[1], Inst::Imm(0)), "store neutralized");
    }

    #[test]
    fn run_masks_unsigned_narrow_load() {
        // An unsigned char (U8) slot promotes: the load becomes a mask
        // of the reaching store value, reproducing the zero-extension
        // a frame load would perform. The store is neutralized.
        let insts = alloc::vec![
            Inst::Imm(300),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I8,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::U8,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        assert!(
            matches!(
                f.insts[2],
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: 0,
                    rhs_imm: 0xff,
                }
            ),
            "load should become `value & 0xff`, got {:?}",
            f.insts[2]
        );
        assert!(matches!(f.insts[1], Inst::Imm(0)), "store neutralized");
    }

    #[test]
    fn run_promotes_disjoint_mixed_width_reused_slot() {
        // Slot -1 is reused for two disjoint-lifetime variables of
        // different widths: an I64 in block 0, then an I32 constant in
        // block 1. The uniform-width narrow path rejects the slot, but
        // each load has a single reaching store of matching width, so
        // both lifetimes promote. This is the frame-packing shape that
        // left an `"i"` inline-asm constant operand a `LoadLocal`.
        let insts = alloc::vec![
            Inst::Imm(7),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::Imm(2307),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::I32,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I32,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..3,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..6,
                terminator: Terminator::Return(Some(5)),
            },
        ];
        let mut f = func_with(insts, blocks);
        let promoted = run(&mut f);
        assert!(
            promoted.contains(&-1),
            "mixed-width reused slot must promote"
        );
        // The I32 constant load folds straight to its Imm (fits I32),
        // so the return reads the constant, not a frame load.
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Return(Some(3))
        ));
        assert!(matches!(f.insts[4], Inst::Imm(0)), "I32 store neutralized");
        assert!(matches!(f.insts[1], Inst::Imm(0)), "I64 store neutralized");
    }

    #[test]
    fn run_keeps_wide_load_of_narrow_store_in_memory() {
        // Slot -1 is stored as I32 then read as I64 -- a type-pun
        // reading bytes the narrow store never wrote. Promoting it
        // would fabricate the high bytes, so the slot stays
        // frame-resident.
        let insts = alloc::vec![
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I32,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        assert!(
            matches!(f.insts[1], Inst::StoreLocal { disp: 0, .. }),
            "narrow store must remain"
        );
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
            "wide load must remain in memory"
        );
    }

    #[test]
    fn phi_placement_at_diamond_join() {
        // Slot -1 assigned in both arms of a diamond; the join (3)
        // needs a phi.
        let insts = alloc::vec![
            Inst::Imm(0), // block 0 cond
            Inst::Imm(1), // block 1
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::Imm(2), // block 2
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            }, // block 3
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Bz {
                    cond: 0,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..3,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..5,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..6,
                terminator: Terminator::Return(Some(5)),
            },
        ];
        let f = func_with(insts, blocks);
        let promotable = address_free_slots(&f);
        assert!(promotable.contains(&-1));
        let idom = dominators(&f);
        let df = dominance_frontiers(&f, &idom);
        let live = slot_live_in_sets(
            &f,
            &promotable,
            &SlotEscape::new(&f, &promotable),
            &BTreeSet::new(),
        );
        let phis = phi_placement(&f, &promotable, &df, &live);
        assert_eq!(phis.get(&-1), Some(&BTreeSet::from([3])));
    }

    #[test]
    fn insert_phis_prepends_phi_per_slot_at_join_and_remaps_ids() {
        // Diamond: 0 -> {1, 2} -> 3. Slot -1 is stored in both
        // arms; insert_phis must prepend an Inst::Phi at block 3
        // and remap every existing ValueId in 3 to its post-phi
        // index. The phi starts with an empty `incoming` list (the
        // renamer fills it).
        let insts = alloc::vec![
            // block 0
            Inst::Imm(0),
            // block 1
            Inst::Imm(1),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            // block 2
            Inst::Imm(2),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            // block 3
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Bz {
                    cond: 0,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..3,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..5,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..6,
                terminator: Terminator::Return(Some(5)),
            },
        ];
        let mut f = func_with(insts, blocks);
        let promotable = BTreeSet::from([-1i64]);
        let idom = dominators(&f);
        let df = dominance_frontiers(&f, &idom);
        let live = slot_live_in_sets(
            &f,
            &promotable,
            &SlotEscape::new(&f, &promotable),
            &BTreeSet::new(),
        );
        let phi_blocks = phi_placement(&f, &promotable, &df, &live);
        let mut slot_kind = alloc::collections::BTreeMap::new();
        slot_kind.insert(-1i64, LoadKind::I64);
        let phi_id_at = insert_phis(&mut f, &phi_blocks, &slot_kind);

        // Block 3 grew by one phi at the head; the LoadLocal that
        // used to sit at id 5 now sits at id 6 inside the expanded
        // 5..7 range. The phi for slot -1 in block 3 is at id 5.
        assert_eq!(f.blocks[3].inst_range, 5..7);
        let phi_id = *phi_id_at
            .get(&(3 as BlockId, -1i64))
            .expect("phi for (block 3, slot -1) must be recorded");
        assert_eq!(phi_id, 5);
        match &f.insts[5] {
            Inst::Phi { incoming, kind } => {
                assert!(incoming.is_empty(), "phi starts with empty incoming");
                assert_eq!(*kind, LoadKind::I64);
            }
            other => panic!("expected Inst::Phi at id 5, got {other:?}"),
        }
        // The LoadLocal slid forward by one phi.
        match &f.insts[6] {
            Inst::LoadLocal {
                disp: 0, off, kind, ..
            } => {
                assert_eq!(*off, -1);
                assert_eq!(*kind, LoadKind::I64);
            }
            other => panic!("expected LoadLocal at id 6, got {other:?}"),
        }
        // Predecessor blocks gained no phis; their ranges held.
        assert_eq!(f.blocks[0].inst_range, 0..1);
        assert_eq!(f.blocks[1].inst_range, 1..3);
        assert_eq!(f.blocks[2].inst_range, 3..5);
        // The StoreLocal value operands in blocks 1 and 2 still
        // point at their Imm definitions, remapped through
        // value_remap (which is identity here since no phi sits at
        // their block heads).
        match &f.insts[2] {
            Inst::StoreLocal { disp: 0, value, .. } => assert_eq!(*value, 1),
            other => panic!("expected StoreLocal at id 2, got {other:?}"),
        }
        match &f.insts[4] {
            Inst::StoreLocal { disp: 0, value, .. } => assert_eq!(*value, 3),
            other => panic!("expected StoreLocal at id 4, got {other:?}"),
        }
        // The Return terminator's value operand was at old id 5;
        // value_remap shifts it to 6 (the same shift the LoadLocal
        // took).
        match f.blocks[3].terminator {
            Terminator::Return(Some(v)) => assert_eq!(v, 6),
            ref other => panic!("expected Return at block 3, got {other:?}"),
        }
    }

    /// `insert_phis` renumbers every value when it prepends phis. The
    /// cross-TU relocation tables key on value-ids, so they must be
    /// remapped too -- otherwise the linker patches the wrong
    /// instruction and an extern symbol resolves to unrelated data.
    #[test]
    fn insert_phis_remaps_extern_reloc_value_ids() {
        // Same diamond as above, with an `ImmData` in block 3 that
        // carries an extern data relocation. The phi prepended at
        // block 3's head shifts the LoadLocal from id 5 to 6 and the
        // ImmData from id 6 to 7; the extern ref must follow to 7.
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Imm(1),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::Imm(2),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::ImmData(0),
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Bz {
                    cond: 0,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..3,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..5,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..7,
                terminator: Terminator::Return(Some(6)),
            },
        ];
        let mut f = func_with(insts, blocks);
        // Extern data reloc on the ImmData at id 6 (parser symbol 42).
        f.extern_imm_data_refs = alloc::vec![(6, 42)];
        // The other three tables move the same way. An entry past the
        // tape names nothing and is dropped.
        f.extern_call_refs = alloc::vec![(6, 43), (9, 40)];
        f.extern_imm_code_refs = alloc::vec![(6, 44)];
        f.extern_tls_refs = alloc::vec![(6, 45)];
        let promotable = BTreeSet::from([-1i64]);
        let idom = dominators(&f);
        let df = dominance_frontiers(&f, &idom);
        let live = slot_live_in_sets(
            &f,
            &promotable,
            &SlotEscape::new(&f, &promotable),
            &BTreeSet::new(),
        );
        let phi_blocks = phi_placement(&f, &promotable, &df, &live);
        let mut slot_kind = alloc::collections::BTreeMap::new();
        slot_kind.insert(-1i64, LoadKind::I64);
        insert_phis(&mut f, &phi_blocks, &slot_kind);
        // The ImmData slid from id 6 to id 7 behind the prepended phi.
        assert!(
            matches!(f.insts[7], Inst::ImmData(0)),
            "ImmData should sit at id 7 after the phi prepend, got {:?}",
            f.insts[7]
        );
        assert_eq!(
            f.extern_imm_data_refs,
            alloc::vec![(7, 42)],
            "extern data reloc value-id must remap with the renumbering",
        );
        assert_eq!(f.extern_call_refs, alloc::vec![(7, 43)]);
        assert_eq!(f.extern_imm_code_refs, alloc::vec![(7, 44)]);
        assert_eq!(f.extern_tls_refs, alloc::vec![(7, 45)]);
    }

    #[test]
    #[cfg(feature = "std")]
    fn run_under_phi_promote_fills_phi_incoming_at_join() {
        // Diamond: 0 -> {1, 2} -> 3.
        // Slot -1: stored in both arms with distinct values.
        // The join load reads the merged value through the phi.
        // The rename fills the phi's `incoming` with one
        // (pred, value) entry per CFG edge.
        let insts = alloc::vec![
            // block 0: id 0
            Inst::Imm(0),
            // block 1: ids 1..3
            Inst::Imm(11),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            // block 2: ids 3..5
            Inst::Imm(22),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            // block 3: id 5
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Bz {
                    cond: 0,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..3,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..5,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..6,
                terminator: Terminator::Return(Some(5)),
            },
        ];
        let mut f = func_with(insts, blocks);
        let promoted = with_phi_promote_override(true, || run(&mut f));
        assert!(
            promoted.contains(&-1),
            "phi-promoted slot must appear in the returned list"
        );
        // The phi sits at the head of block 3. Find it and verify
        // its incoming records both predecessors with the right
        // reaching values.
        let phi_id = f.blocks[3].inst_range.start as usize;
        match &f.insts[phi_id] {
            Inst::Phi { incoming, kind } => {
                assert_eq!(*kind, LoadKind::I64);
                assert_eq!(
                    incoming.len(),
                    2,
                    "diamond join phi must have two incoming entries"
                );
                let from_1 = incoming.iter().find(|(b, _)| *b == 1);
                let from_2 = incoming.iter().find(|(b, _)| *b == 2);
                let (_, v1) = from_1.expect("phi.incoming missing block 1 edge");
                let (_, v2) = from_2.expect("phi.incoming missing block 2 edge");
                // Block 1 stored Imm(11) (originally at id 1).
                // Block 2 stored Imm(22) (originally at id 3).
                // After insert_phis shifts by one phi at block 3,
                // those Imm definitions sit at the same ids since
                // no phi was prepended at blocks 1 / 2.
                match &f.insts[*v1 as usize] {
                    Inst::Imm(11) => {}
                    other => panic!("incoming from block 1 should be Imm(11), got {other:?}"),
                }
                match &f.insts[*v2 as usize] {
                    Inst::Imm(22) => {}
                    other => panic!("incoming from block 2 should be Imm(22), got {other:?}"),
                }
            }
            other => panic!("expected Inst::Phi at block 3 head, got {other:?}"),
        }
        // The block-1 / block-2 StoreLocals were redirected to the
        // stored value and then neutralized to Imm(0); without this
        // neutralization each predecessor would still emit a store
        // to the c5 frame slot. After insert_phis the StoreLocals
        // sit at the same positions (no phi was prepended at blocks
        // 1 / 2) so the original ids 2 and 4 are still where to look.
        match &f.insts[2] {
            Inst::Imm(0) => {}
            other => panic!("block 1 StoreLocal should be neutralized to Imm(0), got {other:?}"),
        }
        match &f.insts[4] {
            Inst::Imm(0) => {}
            other => panic!("block 2 StoreLocal should be neutralized to Imm(0), got {other:?}"),
        }
        // The block-3 LoadLocal got its operand redirected to the
        // phi value. The instruction itself stays in place as a
        // dead-pure pure load that the emit's is_dead_pure check
        // drops; what matters here is that the Return's value
        // operand now points at the phi (id 5) rather than at the
        // LoadLocal (id 6).
        let phi_id_u32 = phi_id as u32;
        match f.blocks[3].terminator {
            Terminator::Return(Some(v)) => assert_eq!(
                v, phi_id_u32,
                "Return's operand should be redirected from the LoadLocal to the phi"
            ),
            ref other => panic!("expected Return at block 3, got {other:?}"),
        }
    }

    /// `int f(int c){ int x; if(c) x=7; return x; }` with `x` at `slot`,
    /// stored on the taken arm only.
    fn stored_on_one_arm(slot: i64) -> FunctionSsa {
        let insts = alloc::vec![
            Inst::Imm(0), // block 0: cond
            Inst::Imm(7), // block 1
            Inst::StoreLocal {
                disp: 0,
                off: slot,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: slot,
                kind: LoadKind::I64,
                volatile: false,
            }, // block 2
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Bz {
                    cond: 0,
                    target: 2,
                    fall_through: 1,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..3,
                terminator: Terminator::Jmp(2),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..4,
                terminator: Terminator::Return(Some(3)),
            },
        ];
        func_with(insts, blocks)
    }

    #[test]
    #[cfg(feature = "std")]
    fn a_local_stored_on_one_arm_merges_an_undefined_value() {
        // The edge from block 0 carries no store: the phi takes an
        // `Inst::Undef` the entry block defines, and the slot leaves memory.
        let mut f = stored_on_one_arm(-1);
        let promoted = with_phi_promote_override(true, || run(&mut f));
        assert_eq!(promoted, alloc::vec![-1]);
        let Terminator::Return(Some(r)) = f.blocks[2].terminator else {
            panic!("block 2 returns");
        };
        let Inst::Phi { incoming, .. } = &f.insts[r as usize] else {
            panic!("the return reads the phi: {:?}", f.insts[r as usize]);
        };
        let from = |b: BlockId| incoming.iter().find(|(p, _)| *p == b).unwrap().1;
        assert!(matches!(f.insts[from(1) as usize], Inst::Imm(7)));
        assert!(matches!(f.insts[from(0) as usize], Inst::Undef));
        assert!(f.blocks[0].inst_range.contains(&from(0)));
        assert!(
            !f.insts.iter().any(|i| matches!(
                i,
                Inst::LoadLocal { disp: 0, .. } | Inst::StoreLocal { disp: 0, .. }
            )),
            "{:?}",
            f.insts
        );
        assert!(super::super::verify::check(&f).is_ok());
    }

    #[test]
    fn a_parameter_cell_or_a_filled_local_read_on_an_unstored_path_stays_in_memory() {
        // A parameter cell holds its argument at the entry, and a call's
        // result temporary the call's result: neither is undefined there.
        let mut param = stored_on_one_arm(2);
        assert!(run(&mut param).is_empty());
        let mut result = stored_on_one_arm(-1);
        result.insts.push(Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args: Vec::new(),
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: -1,
                ..Default::default()
            }
            .into(),
        });
        result.inst_src.push(crate::c5::ir::InstSrc::default());
        result.f32_values.push(false);
        result.blocks[2].inst_range = 3..5;
        assert!(run(&mut result).is_empty());
        for f in [&param, &result] {
            assert!(
                f.insts
                    .iter()
                    .any(|i| matches!(i, Inst::LoadLocal { disp: 0, .. }))
            );
            assert!(
                !f.insts
                    .iter()
                    .any(|i| matches!(i, Inst::Undef | Inst::Phi { .. }))
            );
        }
    }

    #[test]
    fn a_load_no_store_reaches_becomes_undefined_and_zero_where_read() {
        // `int x = x;`: the load reads nothing stored, so it becomes the
        // indeterminate value in place; the store forwards it to the
        // return, which reads it as the zero the allocation places.
        let insts = alloc::vec![
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }];
        let mut f = func_with(insts, blocks);
        assert_eq!(run(&mut f), alloc::vec![-1]);
        assert!(matches!(f.insts[0], Inst::Undef));
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Return(Some(0))
        ));
        zero_read_undefs(&mut f);
        assert!(matches!(f.insts[0], Inst::Imm(0)));
    }

    #[test]
    #[cfg(feature = "std")]
    fn an_undefined_phi_income_stays_undefined() {
        // Only the phi reads the entry's `Undef`: no instruction needs a
        // value for it.
        let mut f = stored_on_one_arm(-1);
        with_phi_promote_override(true, || run(&mut f));
        let undefs = |f: &FunctionSsa| f.insts.iter().filter(|i| matches!(i, Inst::Undef)).count();
        assert_eq!(undefs(&f), 1);
        zero_read_undefs(&mut f);
        assert_eq!(undefs(&f), 1);
    }

    #[test]
    fn predecessors_invert_terminator_successors() {
        // Block 0 conditionally branches to 1 (target) / 2
        // (fall-through); both jump to 3.
        let blocks = alloc::vec![
            empty_block(Terminator::Bz {
                cond: NO_VALUE,
                target: 1,
                fall_through: 2,
            }),
            empty_block(Terminator::Jmp(3)),
            empty_block(Terminator::Jmp(3)),
            empty_block(Terminator::Return(None)),
        ];
        let f = func_with(Vec::new(), blocks);
        let preds = predecessors(&f);
        assert_eq!(preds[0], Vec::<BlockId>::new());
        assert_eq!(preds[1], alloc::vec![0]);
        assert_eq!(preds[2], alloc::vec![0]);
        assert_eq!(preds[3], alloc::vec![1, 2]);
    }

    #[test]
    fn predecessor_lists_ascend_and_keep_an_edges_repeats() {
        // Block 2 branches to 1 both ways; blocks 0 and 3 jump to 1.
        let blocks = alloc::vec![
            empty_block(Terminator::Jmp(1)),
            empty_block(Terminator::Return(None)),
            empty_block(Terminator::Bnz {
                cond: NO_VALUE,
                target: 1,
                fall_through: 1,
            }),
            empty_block(Terminator::Jmp(1)),
        ];
        let f = func_with(Vec::new(), blocks);
        let graph = SuccGraph::new(&f);
        assert_eq!(graph.preds()[1], alloc::vec![0, 2, 2, 3]);
    }

    /// Loop-head dom-tree children where the body has multiple
    /// StoreLocals to the same slot must each see the loop-head phi
    /// as the reaching def, not an intra-body intermediate. The
    /// previous forward-walk of `Frame::Restore` left the slot's
    /// `current` at the body's second-to-last store value, so the
    /// loop-exit sibling inherited that intermediate.
    ///
    /// CFG:
    ///   b0 (entry): store slot=-1 = imm(0); Jmp b1
    ///   b1 (loop head): phi(slot=-1); Bz cond -> b3 (exit) / b2 (body)
    ///   b2 (body): store slot=-1 = imm(7); store slot=-1 = imm(9); Jmp b1
    ///   b3 (exit): load slot=-1; Return(load)
    ///
    /// b2 and b3 are both dom-tree children of b1. After mem2reg
    /// the load in b3 must redirect to the phi at b1's head; the
    /// forward-walk bug routed it to the imm(7) intermediate.
    #[test]
    fn loop_exit_sees_loop_head_phi_not_body_intermediate() {
        let insts = alloc::vec![
            // b0
            Inst::Imm(0), // v0
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            }, // v1
            // b1: condition operand (placeholder; the body emits a
            // constant so the branch is deterministic; not subject
            // to constfold here since this test runs mem2reg only).
            Inst::Imm(1), // v2
            // b2: store -1 = imm(7); store -1 = imm(9)
            Inst::Imm(7), // v3
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            }, // v4
            Inst::Imm(9), // v5
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 5,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            }, // v6
            // b3: load -1
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            }, // v7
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
                inst_range: 2..3,
                terminator: Terminator::Bz {
                    cond: 2,
                    target: 3,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..7,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 7..8,
                terminator: Terminator::Return(Some(7)),
            },
        ];
        let mut f = func_with(insts, blocks);
        with_phi_promote_override(true, || {
            let _ = run(&mut f);
        });
        // mem2reg renumbers insts when it inserts phis at block
        // heads, so the loop-head phi can land at any id. The
        // post-condition: the Return operand must resolve to an
        // `Inst::Phi` (the loop-head merge for slot -1). Under the
        // pre-fix forward-walk of Frame::Restore, the operand
        // landed at one of the body's `Inst::Imm` intermediates
        // (imm(7) or imm(9)), never an `Inst::Phi`.
        let Terminator::Return(Some(ret_v)) = f.blocks.last().unwrap().terminator else {
            panic!("expected Return terminator on the last block");
        };
        assert!(
            matches!(f.insts[ret_v as usize], Inst::Phi { .. }),
            "loop-exit Return must reach the loop-head phi for \
             slot -1; instead got v{ret_v} = {:?}",
            f.insts[ret_v as usize],
        );
    }

    /// A chain of diamonds, each storing a slot of its own in both arms
    /// and loading it at the join, and one slot stored at the entry and
    /// loaded at every join. The sets hold a member or two a block, so past
    /// the row limit they are lists, which answer as the rows do. Where the
    /// last join loads every slot and nothing stores them, each is live
    /// through every block: the lists would hold more than the rows, and
    /// the rows stand.
    #[test]
    fn sparse_slot_liveness_is_lists_that_answer_as_the_rows_do() {
        const K: usize = 64;
        let (load, store) = (
            |off: i64| Inst::LoadLocal {
                disp: 0,
                off,
                kind: LoadKind::I64,
                volatile: false,
            },
            |off: i64| Inst::StoreLocal {
                off,
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        );
        for scoped in [true, false] {
            let mut insts = alloc::vec![Inst::Imm(1), store(-1)];
            let mut blocks: Vec<Block> = Vec::new();
            for d in 0..K {
                let (head, own) = ((4 * d) as BlockId, -(d as i64) - 2);
                let at = insts.len() as u32;
                let lead = if d == 0 { 0 } else { at };
                blocks.push(Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: lead..at,
                    terminator: Terminator::Bz {
                        cond: 0,
                        target: head + 1,
                        fall_through: head + 2,
                    },
                });
                for _ in 0..2 {
                    insts.push(store(if scoped { own } else { -1 }));
                    let at = insts.len() as u32;
                    blocks.push(Block {
                        start_pc: 0,
                        term_src: Default::default(),
                        inst_range: at - 1..at,
                        terminator: Terminator::Jmp(head + 3),
                    });
                }
                let at = insts.len() as u32;
                let last = d + 1 == K;
                if scoped {
                    insts.push(load(own));
                } else if last {
                    insts.extend((2..=K as i64 + 1).map(|s| load(-s)));
                }
                insts.push(load(-1));
                blocks.push(Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: at..insts.len() as u32,
                    terminator: match last {
                        true => Terminator::Return(Some(at)),
                        false => Terminator::Jmp(head + 4),
                    },
                });
            }
            let f = func_with(insts, blocks);
            let promotable: BTreeSet<i64> = (1..=K as i64 + 1).map(|s| -s).collect();
            let escape = SlotEscape::new(&f, &promotable);
            let rows = slot_live_in_sets_within(&f, &promotable, &escape, &promotable, usize::MAX);
            let sought = slot_live_in_sets_within(&f, &promotable, &escape, &promotable, 0);
            assert!(matches!(rows.sets, LiveInSets::Rows { .. }));
            assert_eq!(matches!(sought.sets, LiveInSets::Lists(_)), scoped);
            for b in 0..f.blocks.len() as BlockId {
                for &slot in &promotable {
                    assert_eq!(
                        rows.contains(b, slot),
                        sought.contains(b, slot),
                        "block {b}, slot {slot}"
                    );
                }
            }
            if let LiveInSets::Lists(lists) = &sought.sets {
                let members: usize = lists.iter().map(Vec::len).sum();
                assert!(members <= 2 * f.blocks.len(), "{members} members");
            }
        }
    }

    /// A chain of diamonds, each storing a slot of its own in one arm and
    /// loading it at the join: the slot is read on a path no store reaches,
    /// as a structure returned with a member set on one path only is. Each
    /// slot's lists stop at its own diamond, where its stores may reach, so
    /// they hold a few members a diamond rather than one a block before it.
    /// They are a part of the rows, and phis go where the rows place them.
    #[test]
    fn slot_liveness_stops_where_no_store_reaches() {
        const K: usize = 64;
        let mut insts = alloc::vec![Inst::Imm(1)];
        let mut blocks: Vec<Block> = Vec::new();
        for d in 0..K {
            let (head, own) = ((3 * d) as BlockId, -(d as i64) - 1);
            let at = insts.len() as u32;
            let block = |range, terminator| Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: range,
                terminator,
            };
            let (cond, fall_through) = (0, head + 2);
            blocks.push(block(
                at..at,
                Terminator::Bz {
                    cond,
                    target: head + 1,
                    fall_through,
                },
            ));
            insts.push(Inst::StoreLocal {
                off: own,
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            });
            blocks.push(block(at..at + 1, Terminator::Jmp(head + 2)));
            insts.push(Inst::LoadLocal {
                disp: 0,
                off: own,
                kind: LoadKind::I64,
                volatile: false,
            });
            let last = d + 1 == K;
            blocks.push(block(
                at + 1..at + 2,
                match last {
                    true => Terminator::Return(Some(at + 1)),
                    false => Terminator::Jmp(head + 3),
                },
            ));
        }
        let f = func_with(insts, blocks);
        let promotable: BTreeSet<i64> = (1..=K as i64).map(|s| -s).collect();
        let escape = SlotEscape::new(&f, &promotable);
        let none = BTreeSet::new();
        let rows = slot_live_in_sets_within(&f, &promotable, &escape, &none, usize::MAX);
        let sought = slot_live_in_sets_within(&f, &promotable, &escape, &none, 0);
        let LiveInSets::Lists(lists) = &sought.sets else {
            panic!("the sets are rows");
        };
        let members: usize = lists.iter().map(Vec::len).sum();
        assert!(members <= 2 * K, "{members} members over {K} diamonds");
        for b in 0..f.blocks.len() as BlockId {
            for &slot in &promotable {
                assert!(rows.contains(b, slot) || !sought.contains(b, slot));
            }
        }
        let df = dominance_frontiers(&f, &dominators(&f));
        assert_eq!(
            phi_placement(&f, &promotable, &df, &rows),
            phi_placement(&f, &promotable, &df, &sought)
        );
    }

    /// The iterative scheme of Cooper, Harvey and Kennedy, the reference
    /// [`dominators_of`] is checked against.
    fn dominators_by_iteration(graph: &SuccGraph) -> Vec<BlockId> {
        let n = graph.offsets.len() - 1;
        let mut idom = alloc::vec![NO_BLOCK; n];
        if n == 0 {
            return idom;
        }
        let po = graph.postorder();
        // Postorder number per block; entry has the highest number.
        let mut po_num = alloc::vec![usize::MAX; n];
        for (i, &b) in po.iter().enumerate() {
            po_num[b as usize] = i;
        }
        idom[0] = 0;
        // Reverse postorder, entry first.
        let rpo: Vec<BlockId> = po.iter().rev().copied().collect();
        let mut changed = true;
        while changed {
            changed = false;
            for &b in &rpo {
                if b == 0 || po_num[b as usize] == usize::MAX {
                    continue;
                }
                let mut new_idom = NO_BLOCK;
                for &p in graph.preds_of(b) {
                    if idom[p as usize] == NO_BLOCK {
                        continue;
                    }
                    new_idom = if new_idom == NO_BLOCK {
                        p
                    } else {
                        intersect(p, new_idom, &idom, &po_num)
                    };
                }
                if new_idom != NO_BLOCK && idom[b as usize] != new_idom {
                    idom[b as usize] = new_idom;
                    changed = true;
                }
            }
        }
        idom
    }

    /// The tests that time a pass against a larger input; the test runner
    /// runs them apart from the rest, one at a time.
    mod scaling {
        use super::*;

        /// A chain of blocks, every other one jumping to the last: a switch of
        /// ranges tested in turn, each body leaving for the block after it. The
        /// merge's dominator is the first block, and each body's is a block of
        /// the chain; eight times the blocks take under 24 times the thread CPU
        /// time, where the walk up the tree for each of the merge's
        /// predecessors took 64.
        #[test]
        #[cfg_attr(debug_assertions, ignore = "release builds run it")]
        fn dominators_of_a_chain_into_one_merge_take_linear_time() {
            use crate::c5::tests::thread_cpu_time;
            let chain = |n: usize| {
                let edges = (0..n).map(|b| match b {
                    b if b + 1 == n => Vec::new(),
                    b if b % 2 == 0 => {
                        alloc::vec![(b + 1) as BlockId, ((b + 2).min(n - 1)) as BlockId]
                    }
                    _ => alloc::vec![(n - 1) as BlockId],
                });
                SuccGraph::from_edges(edges.collect::<Vec<_>>().into_iter())
            };
            let (small, large) = (chain(20_000), chain(160_000));
            let cost = |g: &SuccGraph, reps: u32| {
                let start = thread_cpu_time();
                for _ in 0..reps {
                    assert_eq!(dominators_of(g)[g.offsets.len() - 2], 0);
                }
                thread_cpu_time() - start
            };
            let growth =
                crate::c5::tests::cpu_growth((8, 8), || cost(&small, 8), || cost(&large, 1));
            assert!(
                growth < 24.0,
                "8x the blocks took {growth:.1}x the CPU time"
            );
        }
    }

    /// Random flow graphs of up to 24 blocks, some with blocks the entry
    /// does not reach, and a chain of blocks that all jump to one: the
    /// dominators agree with the iterative scheme's on each.
    #[test]
    fn dominators_agree_with_the_iterative_scheme() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        for round in 0..4000 {
            let n = 1 + next(24);
            let edges = (0..n).map(|_| {
                let fan = next(4);
                (0..fan).map(|_| next(n) as BlockId).collect::<Vec<_>>()
            });
            let graph = SuccGraph::from_edges(edges.collect::<Vec<_>>().into_iter());
            assert_eq!(
                dominators_of(&graph),
                dominators_by_iteration(&graph),
                "round {round}"
            );
        }
        const N: usize = 3000;
        let chain = (0..N).map(|b| match b {
            b if b + 1 == N => Vec::new(),
            b if b % 2 == 0 => alloc::vec![(b + 1) as BlockId, ((b + 2).min(N - 1)) as BlockId],
            _ => alloc::vec![(N - 1) as BlockId],
        });
        let graph = SuccGraph::from_edges(chain.collect::<Vec<_>>().into_iter());
        assert_eq!(dominators_of(&graph), dominators_by_iteration(&graph));
    }

    /// Live-in dataflow over a CFG whose block indices run opposite to
    /// the control flow: block 0 jumps to the highest index, which
    /// falls through down to block 1, where the slot is loaded. Every
    /// edge therefore runs from a higher index to a lower one, so a
    /// descending-index sweep advances the analysis by one block per
    /// pass and needs as many passes as there are blocks. The slot is
    /// live in at every block on the chain and the entry.
    #[test]
    fn slot_live_in_converges_on_reverse_block_layout() {
        const N: usize = 512;
        let insts = alloc::vec![Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        }];
        // b0 -> b(N-1) -> b(N-2) -> ... -> b1, with the load in b1.
        let mut blocks = alloc::vec![empty_block(Terminator::Jmp((N - 1) as BlockId))];
        blocks.push(Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..1,
            terminator: Terminator::Return(Some(0)),
        });
        for b in 2..N {
            blocks.push(empty_block(Terminator::Jmp((b - 1) as BlockId)));
        }
        let f = func_with(insts, blocks);
        let promotable = BTreeSet::from([-1i64]);
        let live = slot_live_in_sets(
            &f,
            &promotable,
            &SlotEscape::new(&f, &promotable),
            &BTreeSet::new(),
        );
        for b in 0..N {
            assert!(
                live.contains(b as BlockId, -1),
                "slot -1 must be live in at block {b}"
            );
        }
        // A slot live in at the entry is read before any definition: the
        // load becomes the indeterminate value.
        let mut f = f;
        assert_eq!(run(&mut f), alloc::vec![-1]);
        assert!(matches!(f.insts[0], Inst::Undef));
    }
    #[test]
    fn run_promotes_the_loads_before_the_address_is_taken() {
        // Slot -1 is stored, loaded, then has its address taken and is
        // loaded again. The first load reads the reaching store; the
        // store and the second load stay in memory, and the slot keeps
        // its frame location.
        let insts = alloc::vec![
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::LocalAddr(-1),
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 2,
                rhs: 4,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..6,
            terminator: Terminator::Return(Some(5)),
        }];
        let (insts, blocks) = with_read_addresses(insts, blocks);
        let mut f = func_with(insts, blocks);
        let promoted = run(&mut f);
        assert!(
            promoted.is_empty(),
            "the stores stay, so no frame location is dropped"
        );
        assert!(matches!(
            f.insts[1],
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        assert!(matches!(
            f.insts[4],
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        assert!(
            matches!(f.insts[5], Inst::Binop { lhs: 0, rhs: 4, .. }),
            "the load before the LocalAddr reads the stored value, the one after reads memory: {:?}",
            f.insts[5]
        );
    }

    #[test]
    fn address_taken_in_a_loop_body_reaches_the_load_above_it() {
        // 0 -> 1, 1 -> {1, 2}. Slot -1 is stored in block 0 and loaded
        // at the head of block 1, which takes its address further down
        // and loops. The back edge carries the escaped state to the
        // block's entry, so the load reads memory on every iteration.
        let insts = alloc::vec![
            Inst::Imm(5),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::LocalAddr(-1),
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
                inst_range: 2..4,
                terminator: Terminator::Bnz {
                    cond: 2,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 4..4,
                terminator: Terminator::Return(Some(2)),
            },
        ];
        let (insts, blocks) = with_read_addresses(insts, blocks);
        let mut f = func_with(insts, blocks);
        assert!(run(&mut f).is_empty());
        assert!(matches!(
            f.insts[1],
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        assert!(matches!(
            f.insts[2],
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Bnz { cond: 2, .. }
        ));
        assert!(matches!(
            f.blocks[2].terminator,
            Terminator::Return(Some(2))
        ));
    }

    #[test]
    fn escaped_slot_join_load_reads_the_phi_and_keeps_the_stores() {
        // Diamond 0 -> {1, 2} -> 3. Slot -1 is stored in both arms and
        // loaded at the join before its address is taken there. The
        // join load reads a phi of the two stores; both stores and the
        // load past the LocalAddr stay.
        let insts = alloc::vec![
            // block 0: id 0
            Inst::Imm(0),
            // block 1: ids 1..3
            Inst::Imm(11),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            // block 2: ids 3..5
            Inst::Imm(22),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 3,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            // block 3: ids 5..9
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::LocalAddr(-1),
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 5,
                rhs: 7,
            },
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Bz {
                    cond: 0,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..3,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..5,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..9,
                terminator: Terminator::Return(Some(8)),
            },
        ];
        let (insts, blocks) = with_read_addresses(insts, blocks);
        let mut f = func_with(insts, blocks);
        let promoted = with_phi_promote_override(true, || run(&mut f));
        assert!(
            promoted.is_empty(),
            "the stores stay, so no frame location is dropped"
        );
        assert!(matches!(
            f.insts[2],
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        assert!(matches!(
            f.insts[4],
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        // One phi is prepended at block 3; the ids there shift by one.
        let phi_id = f.blocks[3].inst_range.start;
        match &f.insts[phi_id as usize] {
            Inst::Phi { incoming, .. } => {
                let from = |b: BlockId| incoming.iter().find(|(p, _)| *p == b).map(|(_, v)| *v);
                assert!(matches!(
                    from(1).map(|v| &f.insts[v as usize]),
                    Some(Inst::Imm(11))
                ));
                assert!(matches!(
                    from(2).map(|v| &f.insts[v as usize]),
                    Some(Inst::Imm(22))
                ));
            }
            other => panic!("expected a phi at the head of block 3, got {other:?}"),
        }
        assert!(matches!(f.insts[7], Inst::LocalAddr(-1)));
        assert!(matches!(
            f.insts[8],
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        assert!(
            matches!(&f.insts[9], Inst::Binop { lhs, rhs: 8, .. } if *lhs == phi_id),
            "the join load reads the phi, the load past the LocalAddr reads memory: {:?}",
            f.insts[9]
        );
        assert!(matches!(
            f.blocks[3].terminator,
            Terminator::Return(Some(9))
        ));
    }

    /// A diamond and a block looping on itself: each arm and the entry are
    /// post-dominated by the join, the join by the exit alone, and the
    /// loop, which reaches no exit, by nothing. The arms run on half the
    /// paths through the entry, the join on all of them.
    #[test]
    fn post_dominators_and_frequencies_of_a_diamond() {
        let insts = alloc::vec![Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64
        }];
        let mut entry = empty_block(Terminator::Bz {
            cond: 0,
            target: 2,
            fall_through: 1,
        });
        entry.inst_range = 0..1;
        let f = func_with(
            insts,
            alloc::vec![
                entry,
                empty_block(Terminator::Jmp(3)),
                empty_block(Terminator::Jmp(3)),
                empty_block(Terminator::Return(None)),
                empty_block(Terminator::Jmp(4)),
            ],
        );
        assert_eq!(post_dominators(&f), [3, 3, 3, EXIT, NO_BLOCK]);
        let one = super::super::reg_alloc::FREQ_ONE;
        assert_eq!(
            super::super::reg_alloc::frequencies_of(&f)[..4],
            [one, one / 2, one / 2, one]
        );
    }

    /// A loop whose header tests for its exit: the body, which the header
    /// does not post-dominate, runs as often as the header, and the exit
    /// as often as the entry.
    #[test]
    fn a_loop_body_runs_as_often_as_its_exit_test() {
        let insts = alloc::vec![Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64
        }];
        let mut entry = empty_block(Terminator::Jmp(1));
        entry.inst_range = 0..1;
        let f = func_with(
            insts,
            alloc::vec![
                entry,
                empty_block(Terminator::Bz {
                    cond: 0,
                    target: 3,
                    fall_through: 2,
                }),
                empty_block(Terminator::Jmp(1)),
                empty_block(Terminator::Return(None)),
            ],
        );
        let freqs = super::super::reg_alloc::frequencies_of(&f);
        let one = super::super::reg_alloc::FREQ_ONE;
        assert!(freqs[1] > one, "{freqs:?}");
        assert_eq!(freqs[2], freqs[1], "{freqs:?}");
        assert_eq!(freqs[3], one, "{freqs:?}");
    }

    fn block(range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        }
    }

    fn store(value: ValueId) -> Inst {
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        }
    }

    fn load() -> Inst {
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        }
    }

    /// A counter in slot -1 driven by computed gotos: b0 stores 0 and
    /// dispatches, the label b1 adds 1 and dispatches, the label b2
    /// returns the counter. `factored` sends both dispatches through b3,
    /// which only branches on a phi of the targets (`passes::factor_gotos`);
    /// otherwise each site branches itself.
    fn counter(factored: bool) -> FunctionSsa {
        let mut insts = alloc::vec![
            Inst::Imm(0),
            store(0),
            Inst::BlockAddr(1),
            load(),
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 3,
                rhs_imm: 1,
            },
            store(4),
            Inst::BlockAddr(2),
            load(),
        ];
        let site = |target, dispatch| {
            if factored {
                Terminator::Jmp(dispatch)
            } else {
                Terminator::GotoIndirect { target }
            }
        };
        let mut blocks = alloc::vec![
            block(0..3, site(2, 3)),
            block(3..7, site(6, 3)),
            block(7..8, Terminator::Return(Some(7))),
        ];
        if factored {
            insts.push(Inst::Phi {
                incoming: alloc::vec![(0, 2), (1, 6)],
                kind: LoadKind::I64,
            });
            blocks.push(block(8..9, Terminator::GotoIndirect { target: 8 }));
        }
        let mut f = func_with(insts, blocks);
        f.computed_goto_targets = alloc::vec![1, 2].into();
        f
    }

    fn phis_in(f: &FunctionSsa, b: usize) -> Vec<&Vec<(BlockId, ValueId)>> {
        f.blocks[b]
            .inst_range
            .clone()
            .filter_map(|v| match &f.insts[v as usize] {
                Inst::Phi { incoming, .. } => Some(incoming),
                _ => None,
            })
            .collect()
    }

    fn slot_traffic(f: &FunctionSsa) -> usize {
        f.insts
            .iter()
            .filter(|i| {
                matches!(
                    i,
                    Inst::LoadLocal { disp: 0, .. } | Inst::StoreLocal { disp: 0, .. }
                )
            })
            .count()
    }

    /// Behind one dispatch block the counter merges there, over the jumps
    /// into it; the labels, reached from it alone, take no phi.
    #[test]
    fn a_slot_live_across_a_factored_dispatch_merges_in_the_dispatch_block() {
        let mut f = counter(true);
        let promoted = run(&mut f);
        assert_eq!(promoted, alloc::vec![-1]);
        assert_eq!(slot_traffic(&f), 0);
        assert!(phis_in(&f, 1).is_empty() && phis_in(&f, 2).is_empty());
        let phis = phis_in(&f, 3);
        assert_eq!(phis.len(), 2, "the targets' phi and the counter's");
        let preds = |p: &Vec<(BlockId, ValueId)>| p.iter().map(|&(b, _)| b).collect::<Vec<_>>();
        assert!(phis.iter().all(|p| preds(p) == alloc::vec![0, 1]));
    }

    /// With a branch per site the counter would merge at both labels, over
    /// edges whose moves the two branches cannot keep apart: it stays in
    /// memory.
    #[test]
    fn a_slot_merging_at_a_label_two_indirect_branches_reach_stays_in_memory() {
        let mut f = counter(false);
        let promoted = run(&mut f);
        assert!(promoted.is_empty());
        assert_eq!(slot_traffic(&f), 4);
        assert!((0..3).all(|b| phis_in(&f, b).is_empty()));
    }

    /// One indirect branch and a direct edge into its label: the phi at the
    /// label names the branch, and `split_crit_edges` gives the label an
    /// address block for its moves.
    #[test]
    fn a_label_one_indirect_branch_reaches_takes_its_phi() {
        let mut f = counter(false);
        // b1 now jumps to b2 instead of dispatching.
        f.blocks[1].terminator = Terminator::Jmp(2);
        let promoted = run(&mut f);
        assert_eq!(promoted, alloc::vec![-1]);
        assert_eq!(slot_traffic(&f), 0);
        let phis = phis_in(&f, 2);
        assert_eq!(phis.len(), 1);
        let mut preds: Vec<BlockId> = phis[0].iter().map(|&(b, _)| b).collect();
        preds.sort_unstable();
        assert_eq!(preds, alloc::vec![0, 1]);
    }

    /// A marked store becomes the marked extension the header's phi merges;
    /// a load past it extends the stored value itself.
    #[test]
    fn marked_store_becomes_the_extension_the_phi_merges() {
        let store = |value, nsw| Inst::StoreLocal {
            disp: 0,
            off: -1,
            value,
            kind: StoreKind::I32,
            volatile: false,
            nsw,
        };
        let load = || Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I32,
            volatile: false,
        };
        let insts = alloc::vec![
            Inst::Imm(0),
            store(0, false),
            load(),
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 2,
                rhs_imm: 1,
            },
            store(3, true),
            load(),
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
                inst_range: 2..6,
                terminator: Terminator::Bnz {
                    cond: 5,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 6..6,
                terminator: Terminator::Return(Some(5)),
            },
        ];
        let mut f = func_with(insts, blocks);
        with_phi_promote_override(true, || run(&mut f));
        // The phi goes in at the header's head, so the ids after it move.
        let add = f
            .insts
            .iter()
            .position(|i| matches!(i, Inst::BinopI { op: BinOp::Add, .. }))
            .expect("the step") as ValueId;
        let extend_of = |nsw: bool| {
            f.insts.iter().position(|i| {
                matches!(i, Inst::Extend { value, kind: LoadKind::I32, nsw: mark }
                    if *value == add && *mark == nsw)
            })
        };
        let marked = extend_of(true).expect("the marked store's extension") as ValueId;
        assert!(extend_of(false).is_some(), "the reload: {:?}", f.insts);
        assert!(
            f.insts
                .iter()
                .any(|i| matches!(i, Inst::Phi { incoming, .. }
                if incoming.iter().any(|&(b, v)| b == 1 && v == marked))),
            "the phi merges the marked extension: {:?}",
            f.insts
        );
    }
}
