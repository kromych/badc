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

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use super::tape::{At, Insertion};
use crate::badc_codegen::passes::layout::{NaturalLoop, find_depths, find_loops};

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
            // A call writes its result with no store in the tape.
            _ => pinned.extend(inst.call_operands().map(|c| c.ret_slot_local)),
        }
    }
    touched.retain(|slot| !pinned.contains(slot));
    touched
}

/// The candidate slots no read `LocalAddr` names: every access is a
/// `LoadLocal` / `StoreLocal`, so no pointer to the slot exists and every
/// write but the prologue's is visible in the SSA. A `LocalAddr` nothing
/// reads, as a spliced call leaves for an argument it passed by address,
/// makes none.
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
        Terminator::Invoke { normal, cleanup } => out.extend([*normal, *cleanup]),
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

/// Where each predecessor of a merge of [`MERGE_INDEX_MIN`] or more stands
/// in the incoming list of the merge's first phi, so no list is searched
/// for each edge. [`income`] checks a position against the list it reads.
#[derive(Clone, Debug, Default)]
pub struct MergeIndex(alloc::collections::BTreeMap<(BlockId, BlockId), u32>);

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
            super::thread_state::count(|w| w.mem2reg_incoming_searches += incoming.len() as u64);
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

/// The state of the arrays a successor graph is built from.
pub type CfgKey = (u64, u64, u64);

fn cfg_key(func: &FunctionSsa) -> CfgKey {
    let (b, j, c) = (&func.blocks, &func.jump_tables, &func.computed_goto_targets);
    (b.stamp(), j.stamp(), c.stamp())
}

/// A table that is there once something asked for it.
type Table<T> = Option<alloc::sync::Arc<T>>;

/// A body's successor graph, dominator tree, loops, and the depth of each of
/// its blocks in them.
#[derive(Clone, Default)]
pub struct CfgTables {
    graph: Table<SuccGraph>,
    idom: Table<Vec<BlockId>>,
    loops: Table<Vec<NaturalLoop>>,
    depths: Table<Vec<u32>>,
}

#[cfg(feature = "codegen_test")]
impl CfgTables {
    pub(crate) fn bytes(&self) -> usize {
        let graph = self.graph.as_ref().map_or(0, |g| {
            let words = g.offsets.capacity() + g.targets.capacity();
            (words + g.preds.capacity() + g.pred_offsets.capacity()) * 4 + 112
        });
        let loops = self.loops.as_ref().map_or(0, |l| {
            l.iter().map(|l| l.body.capacity() * 4 + 32).sum::<usize>() + 40
        });
        let words = |d: &Table<Vec<u32>>| d.as_ref().map_or(0, |d| d.capacity() * 4 + 40);
        graph + loops + words(&self.idom) + words(&self.depths)
    }
}

/// The table of `func` that is held for its blocks as they are, or the one that
/// `derive` gives.
fn held_or<T>(
    func: &FunctionSsa,
    table: fn(&mut CfgTables) -> &mut Table<T>,
    derive: impl FnOnce(&FunctionSsa) -> T,
) -> alloc::sync::Arc<T> {
    let key = cfg_key(func);
    let held = func.cfg.held(key, |t| table(t).clone());
    held.unwrap_or_else(|| {
        let new = alloc::sync::Arc::new(derive(func));
        func.cfg.hold(key, |t| *table(t) = Some(new.clone()));
        new
    })
}

/// The loops of `func`, held or found by `find`.
pub(crate) fn held_loops(
    func: &FunctionSsa,
    find: fn(&FunctionSsa) -> Vec<NaturalLoop>,
) -> alloc::sync::Arc<Vec<NaturalLoop>> {
    held_or(func, |t| &mut t.loops, find)
}

/// The depth in loops of each block of `func`, held or found by `find`.
pub(crate) fn held_depths(
    func: &FunctionSsa,
    find: fn(&FunctionSsa) -> Vec<u32>,
) -> alloc::sync::Arc<Vec<u32>> {
    held_or(func, |t| &mut t.depths, find)
}

/// Whether the tables that `func` holds ([`CfgTables`]), if any, are the ones
/// its body gives.
pub(crate) fn check_held_cfg(func: &FunctionSsa) -> Result<(), alloc::string::String> {
    let held = func.cfg.held(cfg_key(func), |t| Some(t.clone()));
    let held = held.unwrap_or_default();
    let fresh = SuccGraph::new(func);
    let graph = held.graph.is_some_and(|g| *g != fresh);
    let idom = (held.idom).is_some_and(|d| *d != dominators_of(&fresh));
    // These are found from the two above.
    let loops = || (held.loops).is_some_and(|l| *l != find_loops(func));
    let depths = || (held.depths).is_some_and(|d| *d != find_depths(func));
    let stale = if graph {
        "successor graph is"
    } else if idom {
        "dominator tree is"
    } else if loops() {
        "loops are"
    } else if depths() {
        "loop depths are"
    } else {
        return Ok(());
    };
    Err(alloc::format!(
        "{}: the held {stale} not the body's",
        func.name
    ))
}

impl SuccGraph {
    /// The graph of `func` as it stands, built once per state of its block
    /// list and jump tables.
    pub(crate) fn current(func: &FunctionSsa) -> alloc::sync::Arc<Self> {
        held_or(func, |t| &mut t.graph, Self::new)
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
        super::thread_state::count(|w| w.edge_list_reads += 1);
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
        super::thread_state::count(|w| w.edge_list_reads += 1);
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
    let derive = |func: &_| dominators_of(&SuccGraph::current(func));
    held_or(func, |t| &mut t.idom, derive)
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
        if let Some(lists) = slot_live_lists(&graph, nblocks, (&exposed, &stores), rows, cut) {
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
struct Reach<'a> {
    comp: &'a [u32],
    reach: &'a [u32],
}

impl Reach<'_> {
    fn past(&self, r: usize, b: usize) -> bool {
        self.comp[b] >= self.reach[r]
    }
}

/// The ranks of the slots in a set, ascending, for each block.
type SlotLists = Vec<Vec<u32>>;

/// The live-in sets as a list of ranks a block, or `None` once they hold
/// more than `most` members. `exposed[r]` are the blocks that load slot `r`
/// ahead of any store of it and `stores[r]` the blocks that store it. A slot
/// is live into the blocks its exposed loads are in and, back from each of
/// those, into every predecessor that does not store it: the least fixed
/// point the rows' dataflow reaches, one slot at a time. The walk stops at a
/// block past every store of the slot.
fn slot_live_lists(
    graph: &SuccGraph,
    nblocks: usize,
    (exposed, stores): (&[Vec<BlockId>], &[Vec<BlockId>]),
    most: usize,
    cut: Reach<'_>,
) -> Option<SlotLists> {
    let mut ins: SlotLists = alloc::vec![Vec::new(); nblocks];
    // The slot, by rank plus one, each block was last marked for.
    let mut stored: Vec<u32> = alloc::vec![0; nblocks];
    let mut live: Vec<u32> = alloc::vec![0; nblocks];
    let mut work: Vec<BlockId> = Vec::new();
    let mut members = 0usize;
    for r in 0..exposed.len() {
        let mark = r as u32 + 1;
        for &b in &stores[r] {
            stored[b as usize] = mark;
        }
        for &b in exposed[r].iter().filter(|&&b| !cut.past(r, b as usize)) {
            live[b as usize] = mark;
            ins[b as usize].push(r as u32);
            work.push(b);
        }
        members += work.len();
        while let Some(b) = work.pop() {
            for &p in graph.preds_of(b) {
                let p = p as usize;
                if stored[p] != mark && live[p] != mark && !cut.past(r, p) {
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
    Some(ins)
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

/// The local slots holding a value that the prologue stores: the
/// indirect-result address and a by-value aggregate parameter's copy.
fn filled_locals(func: &FunctionSsa) -> BTreeSet<i64> {
    let params = func.param_local_slots.iter().copied();
    (params.chain([func.indirect_result_slot]))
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
    // The counts leave out what an unread insert reads.
    let lows: BTreeSet<ValueId> = (func.insts.iter().zip(counts.iter()))
        .filter(|&(_, &n)| n > 0)
        .filter_map(|(inst, _)| {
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
    if changed {
        // Unlike a constant, an undefined value can be behind a call with a cleanup.
        super::super::passes::invokes::run_one(func);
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
            func.blank(v);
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
                tape.add(inst, crate::badc_codegen::ir::InstSrc::default(), f32);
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

/// Run `f` with phi promotion on this thread forced to `value`, restoring
/// the prior setting on return or unwind.
#[cfg(any(feature = "std", test))]
#[allow(dead_code)]
pub(crate) fn with_phi_promote_override<R>(value: bool, f: impl FnOnce() -> R) -> R {
    super::thread_state::with_settings(|s| s.phi_promote = Some(value), f)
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
        func.blank(i - 1);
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
/// not take it for a write of the object. An object whose address was held in
/// a promoted slot is then accessed at that address itself, or at a phi of
/// addresses, which is split as one already in the tape is; the objects that
/// this frees are promoted in turn.
pub(crate) fn run(func: &mut FunctionSsa) -> Vec<i64> {
    let mut promoted = promote(func);
    let mut any = !promoted.is_empty();
    while any && (split_address_phi_loads(func) | fold_direct_slot_accesses(func)) {
        let more = promote(func);
        any = !more.is_empty();
        promoted.extend(more);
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
/// ([`crate::badc_codegen::passes::index_fold::local_form`]). Gives whether
/// there is one.
fn fold_direct_slot_accesses(func: &mut FunctionSsa) -> bool {
    use crate::badc_codegen::passes::index_fold::local_form;
    let objects = crate::badc_codegen::ir::ObjectCells::new(&func.multi_cell_slots);
    let arrays: BTreeSet<i64> = (func.array_slots.iter().chain(&func.vector_objects))
        .copied()
        .collect();
    let is_scalar = |i: &Inst| match *i {
        Inst::LocalAddr(off) => objects.holder(off).is_none() && !arrays.contains(&off),
        _ => false,
    };
    let mut direct: Vec<bool> = func.insts.iter().map(is_scalar).collect();
    if !direct.contains(&true) {
        return false;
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
        return false;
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
    let keep: BTreeSet<i64> = (folded.iter())
        .map(|&(_, _, off)| off)
        .filter(|&off| free.contains(&off) && width.get(&off) != Some(&0))
        .collect();
    for (v, original, off) in folded {
        if !keep.contains(&off) {
            func.insts[v] = original;
        }
    }
    !keep.is_empty()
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
    let _ = fold_direct_slot_accesses(func);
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
    // parameter cell, or storage the prologue fills, holds a value no
    // instruction stores and stays in memory.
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
        for v in 0..func.insts.len() {
            if let Inst::StoreLocal { disp: 0, off, .. } = func.insts[v]
                && dead_slots.contains(&off)
            {
                func.blank(v);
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
    let phi_promote = super::thread_state::settings().phi_promote.unwrap_or(true);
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
    // edge no store reaches: `undef`, the id past the tape's end, placed
    // at the end of the entry block once the rename shows it is read.
    let undef = func.insts.len() as ValueId;
    let mut undef_read = false;
    let mut undef_loads: Vec<(u32, i64)> = Vec::new();
    // Reaching-definition rename over the dom tree. `redirect[id]`
    // maps a promoted load / store id to the value that replaces it.
    let mut redirect: Vec<Option<ValueId>> = alloc::vec![None; func.insts.len() + 1];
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
        return Vec::new();
    }
    for &id in &marked_stores {
        if let Inst::StoreLocal {
            disp: 0,
            off,
            value,
            kind: stored,
            ..
        } = func.insts[id as usize]
            && let Some(&kind) = narrow_load.get(&off)
        {
            // The mark states that the value fits the type of the store.
            func.insts[id as usize] = Inst::Extend {
                value,
                kind,
                nsw: load_byte_width(kind) == store_byte_width(stored),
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
        func.blank(id as usize);
    }
    for (&id, slot) in &load_slot {
        if redirect[id as usize].is_some() && !failed.contains(slot) {
            func.blank(id as usize);
        }
    }
    for &(id, _) in &undef_loads {
        func.insts[id as usize] = Inst::Undef;
    }
    if undef_read {
        debug_assert_eq!(func.insts.len(), undef as usize);
        func.insts.push(Inst::Undef);
        move_into_entry(func, undef);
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
mod tests;
