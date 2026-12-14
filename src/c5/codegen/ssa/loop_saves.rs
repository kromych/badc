//! Registers a loop or a branch arm takes from the values that live
//! through it.
//!
//! The allocator gives a value one place for its whole range, so a value
//! live through a region that never reads it holds its register there, and
//! the region's own values spill once the file is full. A save stores such
//! a value's register to a slot where control enters the region and loads
//! it back at the region's exits; inside the region the register belongs
//! to values whose ranges lie in it. The colorer takes a save when a node
//! inside a region finds no free register and the saves cost less than the
//! node's spill, as it takes a save around a call.
//!
//! A loop qualifies when its header has one predecessor outside it and
//! each exit edge has a place for the load past the edge's phi moves: the
//! start of an exit target whose predecessors all lie in the loop and
//! which heads no loop, or the end of an exiting block with one successor.
//! The store goes ahead of the preheader's phi moves, which may write the
//! register for a header phi, so no preheader is a block loading past its
//! phi moves.
//!
//! A branch arm is a block whose one predecessor has other successors,
//! with the blocks it dominates that lie in the innermost loop holding it:
//! a case of a switch, or a side of an if. Its store goes at the start of
//! that block, which has no phis. Its loads go where a loop's do, except
//! that an exiting block storing at its end takes none, and a value live
//! out along an exit with no place for a load is not saved around it. On
//! a reducible graph the loops and the arms nest, so a node lies in a
//! chain of regions, and the colorer weighs the saves around each of them
//! up to the innermost loop.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::cell::OnceCell;

use super::liveness::{BlockLiveness, Liveness};
use crate::c5::codegen::passes::layout::{
    LoopForest, NaturalLoop, is_irreducible, natural_loops, rpo_numbers,
};
use crate::c5::codegen::ssa::mem2reg::{Preds, SuccGraph, dominators};
use crate::c5::ir::{BlockId, FunctionSsa, Inst, NO_VALUE, Terminator, ValueId};

const NO_REGION: u32 = u32::MAX;

/// Where a saved value is loaded back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reload {
    /// At the start of this exit target.
    Start(BlockId),
    /// At the end of this exiting block, past its phi moves.
    End(BlockId),
}

/// Where a region stores the values saved around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Store {
    /// At the end of a loop's preheader, ahead of its phi moves.
    End(BlockId),
    /// At the start of a branch arm's first block.
    Start(BlockId),
}

pub(crate) struct Region {
    pub store: Store,
    /// The innermost region around this one.
    pub parent: Option<u32>,
    pub is_loop: bool,
    /// The block a value living through the region is live into.
    head: BlockId,
    /// The edges leaving the region, from and to, with the place of the load
    /// of a value the target reads, `None` where none can go, and whether no
    /// earlier edge loads there.
    exits: Vec<(BlockId, BlockId, Option<Reload>, bool)>,
    /// The region and those inside it, as a range of the tree's preorder.
    span: (u32, u32),
}

/// One row per key, ascending.
struct Rows {
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Rows {
    /// Placed by key, then each row sorted and deduplicated in place.
    fn build(n: usize, pairs: Vec<(u32, u32)>) -> Self {
        let mut start = alloc::vec![0u32; n + 1];
        for &(k, _) in &pairs {
            start[k as usize + 1] += 1;
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut fill = start.clone();
        let mut items = alloc::vec![0u32; pairs.len()];
        for (k, x) in pairs {
            items[fill[k as usize] as usize] = x;
            fill[k as usize] += 1;
        }
        let mut kept = 0;
        for k in 0..n {
            let (a, b) = (start[k] as usize, start[k + 1] as usize);
            items[a..b].sort_unstable();
            start[k] = kept as u32;
            for i in a..b {
                if i == a || items[i] != items[i - 1] {
                    items[kept] = items[i];
                    kept += 1;
                }
            }
        }
        start[n] = kept as u32;
        items.truncate(kept);
        Rows { start, items }
    }

    fn row(&self, k: ValueId) -> &[u32] {
        let k = k as usize;
        match (self.start.get(k), self.start.get(k + 1)) {
            (Some(&a), Some(&b)) => &self.items[a as usize..b as usize],
            _ => &[],
        }
    }
}

struct Regions<'a> {
    loops: Vec<Region>,
    live: &'a BlockLiveness,
    weights: &'a [u64],
    /// Per block: the innermost region holding it.
    home: Vec<u32>,
    block_of: Vec<BlockId>,
    /// Per node: its members; the preorder numbers of the homes of the
    /// blocks reading it, and of those defining it.
    members: Rows,
    reads: Rows,
    defs: Rows,
    /// Per block: the nodes a phi takes from it as its own class's value,
    /// which no move reads.
    kept: Rows,
}

impl Regions<'_> {
    /// Whether region `outer` is `l` or encloses it.
    pub(crate) fn encloses(&self, outer: u32, l: u32) -> bool {
        let (a, b) = self.loops[outer as usize].span;
        (a..b).contains(&self.loops[l as usize].span.0)
    }

    fn holds(&self, l: u32, b: BlockId) -> bool {
        let h = self.home.get(b as usize).copied().unwrap_or(NO_REGION);
        h != NO_REGION && self.encloses(l, h)
    }

    /// Whether a preorder number of `row` falls in region `l`.
    fn meets(&self, l: u32, row: &[u32]) -> bool {
        let (a, b) = self.loops[l as usize].span;
        row.get(row.partition_point(|&p| p < a))
            .is_some_and(|&p| p < b)
    }

    fn weight(&self, b: BlockId) -> u64 {
        self.weights.get(b as usize).copied().unwrap_or(1)
    }

    /// What saving `node` around region `l` costs, when the node lives
    /// through it: live into it, and neither read nor defined in it. Each
    /// reload's place goes to `place`; edges sharing a place share their
    /// target, so the first of them reloads for all.
    fn save(&self, l: u32, node: ValueId, mut place: impl FnMut(Reload)) -> Option<u64> {
        let r = &self.loops[l as usize];
        let v = self.live.first_live_in(r.head, self.members.row(node))?;
        if self.meets(l, self.reads.row(node)) || self.meets(l, self.defs.row(node)) {
            return None;
        }
        let (Store::End(at) | Store::Start(at)) = r.store;
        let mut cost = self.weight(at);
        let mut reloads = false;
        for &(b, s, at, first) in &r.exits {
            // A phi of the node's own class at the target takes the value
            // in place on this edge alone.
            let kept = self.kept.row(b).binary_search(&node).is_ok();
            if !kept && !self.live.live_in(s, v) {
                continue;
            }
            let at = at?;
            if kept && matches!(at, Reload::Start(_)) {
                return None;
            }
            reloads = true;
            if first {
                let (Reload::Start(x) | Reload::End(x)) = at;
                cost = cost.saturating_add(self.weight(x));
                place(at);
            }
        }
        reloads.then_some(cost)
    }

    /// The innermost region `node`'s range lies inside: every member
    /// defined in it, none live into it or out of it.
    pub(crate) fn inside(&self, node: ValueId) -> Option<u32> {
        let ms = self.members.row(node);
        let mut l = self.home[self.block_of[*ms.first()? as usize] as usize];
        if l == NO_REGION {
            return None;
        }
        while !ms.iter().all(|&m| self.holds(l, self.block_of[m as usize])) {
            l = self.loops[l as usize].parent?;
        }
        loop {
            let r = &self.loops[l as usize];
            let live = |b: BlockId| self.live.first_live_in(b, ms).is_some();
            if !live(r.head) && !r.exits.iter().any(|&(_, s, _, _)| live(s)) {
                return Some(l);
            }
            l = r.parent?;
        }
    }

    /// The regions a node inside `l` may save around: `l` and those around
    /// it up to the innermost loop.
    pub(crate) fn chain(&self, l: u32) -> impl Iterator<Item = u32> + '_ {
        core::iter::successors(Some(l), |&r| {
            let r = &self.loops[r as usize];
            if r.is_loop { None } else { r.parent }
        })
    }
}

/// The regions of a function, found when the colorer first asks: most
/// allocations spill nothing and ask nothing.
pub(crate) struct LoopSaves<'a> {
    func: &'a FunctionSsa,
    liveness: &'a Liveness,
    node_of: &'a [ValueId],
    weights: &'a [u64],
    found: OnceCell<Option<Regions<'a>>>,
}

impl<'a> LoopSaves<'a> {
    fn get(&self) -> Option<&Regions<'a>> {
        self.found
            .get_or_init(|| regions(self.func, self.liveness, self.node_of, self.weights))
            .as_ref()
    }

    /// Whether region `outer` is `l` or encloses it.
    #[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
    pub(crate) fn encloses(&self, outer: u32, l: u32) -> bool {
        self.get().is_some_and(|r| r.encloses(outer, l))
    }

    /// Region `l`'s preorder span: the regions it encloses start in it.
    pub(crate) fn span(&self, l: u32) -> (u32, u32) {
        self.get().map_or((0, 0), |r| r.loops[l as usize].span)
    }

    pub(crate) fn is_loop(&self, l: u32) -> bool {
        self.get().is_some_and(|r| r.loops[l as usize].is_loop)
    }

    /// Where region `l` stores the values saved around it.
    pub(crate) fn store(&self, l: u32) -> Option<Store> {
        Some(self.get()?.loops.get(l as usize)?.store)
    }

    /// What saving `node` around region `l` costs, when the node lives
    /// through it: live into it, and neither read nor defined in it.
    pub(crate) fn save_cost(&self, l: u32, node: ValueId) -> Option<u64> {
        self.get()?.save(l, node, |_| {})
    }

    /// Where [`Self::save_cost`]'s save reloads `node`.
    pub(crate) fn reloads(&self, l: u32, node: ValueId) -> Option<Vec<Reload>> {
        let mut reloads = Vec::new();
        self.get()?.save(l, node, |at| reloads.push(at))?;
        Some(reloads)
    }

    /// The innermost region `node`'s range lies inside.
    pub(crate) fn inside(&self, node: ValueId) -> Option<u32> {
        self.get()?.inside(node)
    }

    /// The regions a node inside `l` may save around: `l` and those around
    /// it up to the innermost loop.
    pub(crate) fn chain(&self, l: u32) -> impl Iterator<Item = u32> + '_ {
        self.get().into_iter().flat_map(move |r| r.chain(l))
    }
}

/// The saves of `func`'s loops and arms; none for fewer than three blocks.
pub(crate) fn analyze<'a>(
    func: &'a FunctionSsa,
    liveness: &'a Liveness,
    node_of: &'a [ValueId],
    weights: &'a [u64],
) -> LoopSaves<'a> {
    LoopSaves {
        func,
        liveness,
        node_of,
        weights,
        found: OnceCell::new(),
    }
}

/// A qualifying loop and its exit edges with their reloads.
struct Shape {
    natural: usize,
    header: BlockId,
    preheader: BlockId,
    exits: Vec<(BlockId, BlockId, Reload)>,
}

/// The qualifying loops and arms of `func` and what their saves need;
/// `None` when none qualifies.
fn regions<'a>(
    func: &FunctionSsa,
    liveness: &'a Liveness,
    node_of: &[ValueId],
    weights: &'a [u64],
) -> Option<Regions<'a>> {
    let nb = func.blocks.len();
    if nb < 3 {
        return None;
    }
    let rpo = rpo_numbers(func);
    let graph = SuccGraph::current(func);
    let idom = dominators(func);
    let preds = graph.preds();
    let loops = natural_loops(func, &idom, &preds, &rpo);
    let shapes = loop_shapes(&loops, &preds, &graph);
    let forest = LoopForest::build(nb, &loops);
    let nest = Nesting::build(&idom, &rpo, &forest);
    let arms = if func.has_seh() || is_irreducible(func, &idom, &rpo) {
        Vec::new()
    } else {
        arm_heads(func, &nest.order, &preds, &graph)
    };
    if shapes.is_empty() && arms.is_empty() {
        return None;
    }
    let mut regions: Vec<Region> = Vec::with_capacity(shapes.len() + arms.len());
    let mut of_loop = alloc::vec![NO_REGION; loops.len()];
    for sh in &shapes {
        of_loop[sh.natural] = regions.len() as u32;
        regions.push(Region {
            store: Store::End(sh.preheader),
            parent: None,
            is_loop: true,
            head: sh.header,
            exits: sh
                .exits
                .iter()
                .map(|&(b, s, at)| (b, s, Some(at), false))
                .collect(),
            span: (0, 0),
        });
    }
    let mut of_arm = alloc::vec![NO_REGION; nb];
    for &h in &arms {
        of_arm[h as usize] = regions.len() as u32;
        regions.push(Region {
            store: Store::Start(h),
            parent: None,
            is_loop: false,
            head: h,
            exits: Vec::new(),
            span: (0, 0),
        });
    }
    // Per natural loop, the innermost qualifying one holding it.
    let mut loop_up = alloc::vec![NO_REGION; loops.len()];
    for &l in &nest.loops {
        loop_up[l] = match (of_loop[l], forest.parent[l]) {
            (NO_REGION, Some(p)) => loop_up[p],
            (r, _) => r,
        };
    }
    let loop_of = |b: BlockId| forest.innermost[b as usize].map_or(NO_REGION, |l| loop_up[l]);
    let (arm_of, arm_above) = nest.arms(&of_arm);
    // Of an arm and a loop both holding a block, the inner one.
    let inner = |arm: u32, l: u32| match (arm, l) {
        (NO_REGION, x) | (x, NO_REGION) => x,
        _ if nest.arm_holds(regions[arm as usize].head, regions[l as usize].head) => l,
        _ => arm,
    };
    let home: Vec<u32> = (0..nb as BlockId)
        .map(|b| inner(arm_of[b as usize], loop_of(b)))
        .collect();
    let parents: Vec<u32> = (regions.iter().enumerate())
        .map(|(r, region)| {
            let h = region.head;
            let arm = arm_above[h as usize];
            let l = if region.is_loop {
                forest.parent[shapes[r].natural].map_or(NO_REGION, |p| loop_up[p])
            } else {
                loop_of(h)
            };
            inner(arm, l)
        })
        .collect();
    for (region, p) in regions.iter_mut().zip(parents) {
        region.parent = (p != NO_REGION).then_some(p);
    }
    number(&mut regions);
    let mut out = Regions {
        loops: regions,
        live: liveness.block_liveness(),
        weights,
        home,
        block_of: block_index(func),
        members: Rows::build(0, Vec::new()),
        reads: Rows::build(0, Vec::new()),
        defs: Rows::build(0, Vec::new()),
        kept: Rows::build(0, Vec::new()),
    };
    arm_exits(&mut out, func, (&preds, &graph), (&loops, &shapes));
    node_rows(&mut out, func, node_of);
    Some(out)
}

/// The loops whose saves have a place: one predecessor outside, a reload
/// on every exit, and a preheader no exit loads at the end of.
fn loop_shapes(loops: &[NaturalLoop], preds: &Preds, succs: &SuccGraph) -> Vec<Shape> {
    let headers: BTreeSet<BlockId> = loops.iter().map(|l| l.header).collect();
    let mut shapes: Vec<Shape> = Vec::new();
    for (natural, l) in loops.iter().enumerate() {
        let outside: Vec<BlockId> = (preds[l.header as usize].iter().copied())
            .filter(|&p| !l.contains(p))
            .collect();
        // The entry block runs ahead of the frame in the early-exit form.
        let [preheader] = outside[..] else {
            continue;
        };
        if preheader == 0 {
            continue;
        }
        let mut exits = Vec::new();
        let mut ok = true;
        for &b in &l.body {
            for &s in succs.of(b) {
                if l.contains(s) {
                    continue;
                }
                let dedicated = preds[s as usize].iter().all(|&p| l.contains(p));
                exits.push(if dedicated && !headers.contains(&s) {
                    (b, s, Reload::Start(s))
                } else if succs.of(b).len() == 1 {
                    (b, s, Reload::End(b))
                } else {
                    ok = false;
                    break;
                });
            }
        }
        if ok {
            shapes.push(Shape {
                natural,
                header: l.header,
                preheader,
                exits,
            });
        }
    }
    let ends: BTreeSet<BlockId> = (shapes.iter().flat_map(|s| &s.exits))
        .filter_map(|&(_, _, at)| match at {
            Reload::End(b) => Some(b),
            Reload::Start(_) => None,
        })
        .collect();
    shapes.retain(|s| !ends.contains(&s.preheader));
    shapes
}

/// The dominator tree and the loop forest as preorder intervals.
struct Nesting<'f> {
    forest: &'f LoopForest,
    /// The reachable blocks in a preorder of the dominator tree.
    order: Vec<BlockId>,
    /// Per block: its preorder number, and the last of its subtree.
    tin: Vec<u32>,
    tout: Vec<u32>,
    /// The natural loops, outermost first; per loop, its preorder number in
    /// the forest, and the last of its subtree.
    loops: Vec<usize>,
    lin: Vec<u32>,
    lout: Vec<u32>,
}

impl<'f> Nesting<'f> {
    fn build(idom: &[BlockId], rpo: &[usize], forest: &'f LoopForest) -> Self {
        let n = idom.len();
        let mut kids: Vec<Vec<usize>> = alloc::vec![Vec::new(); n];
        for b in 1..n {
            let d = idom[b] as usize;
            if rpo[b] != usize::MAX && d < n && d != b {
                kids[d].push(b);
            }
        }
        let (order, tin, tout) = preorder(n, &[0], &kids);
        let mut lkids: Vec<Vec<usize>> = alloc::vec![Vec::new(); forest.parent.len()];
        let mut roots: Vec<usize> = Vec::new();
        for (l, p) in forest.parent.iter().enumerate() {
            match *p {
                Some(p) => lkids[p].push(l),
                None => roots.push(l),
            }
        }
        let (loops, lin, lout) = preorder(lkids.len(), &roots, &lkids);
        Nesting {
            forest,
            order: order.into_iter().map(|b| b as BlockId).collect(),
            tin,
            tout,
            loops,
            lin,
            lout,
        }
    }

    fn reached(&self, b: BlockId) -> bool {
        self.tin[b as usize] != u32::MAX
    }

    /// Per block, the innermost arm holding it (`arm_holds`), and the one
    /// holding its immediate dominator; `of_arm` names the arm each head
    /// starts. One preorder walk of the dominator tree keeps the heads on
    /// the current path by the innermost loop holding each: the arms that
    /// hold a block are those of its loops and of no loop, the deepest of
    /// which is its own, so a block costs its loop nesting depth.
    fn arms(&self, of_arm: &[u32]) -> (Vec<u32>, Vec<u32>) {
        let nb = self.tin.len();
        let free = self.forest.parent.len();
        let slot = |b: usize| self.forest.innermost[b].unwrap_or(free);
        let mut heads: Vec<Vec<usize>> = alloc::vec![Vec::new(); free + 1];
        let deepest = |heads: &[Vec<usize>], b: usize| {
            let mut best = heads[free].last().copied();
            let mut l = self.forest.innermost[b];
            while let Some(k) = l {
                if let Some(&h) = heads[k].last()
                    && best.is_none_or(|x| self.tin[h] > self.tin[x])
                {
                    best = Some(h);
                }
                l = self.forest.parent[k];
            }
            best.map_or(NO_REGION, |h| of_arm[h])
        };
        let (mut own, mut above) = (alloc::vec![NO_REGION; nb], alloc::vec![NO_REGION; nb]);
        let mut path: Vec<usize> = Vec::new();
        for &b in &self.order {
            let b = b as usize;
            while let Some(&h) = path.last()
                && self.tout[h] < self.tin[b]
            {
                path.pop();
                heads[slot(h)].pop();
            }
            above[b] = deepest(&heads, b);
            if of_arm[b] != NO_REGION {
                heads[slot(b)].push(b);
                path.push(b);
            }
            own[b] = deepest(&heads, b);
        }
        (own, above)
    }

    /// Whether the arm headed by `h` holds block `b`: `h` dominates it, and
    /// it lies in the innermost loop holding `h`.
    fn arm_holds(&self, h: BlockId, b: BlockId) -> bool {
        let (h, b) = (h as usize, b as usize);
        let dominated =
            self.reached(b as BlockId) && (self.tin[h]..=self.tout[h]).contains(&self.tin[b]);
        let within = |l: usize| {
            self.forest.innermost[b]
                .is_some_and(|k| (self.lin[l]..=self.lout[l]).contains(&self.lin[k]))
        };
        dominated && self.forest.innermost[h].is_none_or(within)
    }
}

/// A preorder of the forest under `roots`: the nodes in order, and per node
/// its number (`u32::MAX` unreached) and the last number in its subtree.
fn preorder(n: usize, roots: &[usize], kids: &[Vec<usize>]) -> (Vec<usize>, Vec<u32>, Vec<u32>) {
    let mut order = Vec::with_capacity(n);
    let mut tin = alloc::vec![u32::MAX; n];
    let mut tout = alloc::vec![0u32; n];
    let mut stack: Vec<(usize, bool)> = roots.iter().rev().map(|&r| (r, false)).collect();
    while let Some((x, done)) = stack.pop() {
        if done {
            tout[x] = order.len() as u32 - 1;
            continue;
        }
        if tin[x] != u32::MAX {
            continue;
        }
        tin[x] = order.len() as u32;
        order.push(x);
        stack.push((x, true));
        stack.extend(kids[x].iter().rev().map(|&k| (k, false)));
    }
    (order, tin, tout)
}

/// The heads of the arms: a reachable block whose one predecessor has
/// another successor and does not end in `asm goto`.
fn arm_heads(
    func: &FunctionSsa,
    order: &[BlockId],
    preds: &Preds,
    succs: &SuccGraph,
) -> Vec<BlockId> {
    let mut out = Vec::new();
    for &h in order.iter().filter(|&&h| h != 0) {
        let mut from = preds[h as usize].to_vec();
        from.sort_unstable();
        from.dedup();
        let [p] = from[..] else {
            continue;
        };
        let p = p as usize;
        let branches = succs.of(p as BlockId).iter().any(|&s| s != h);
        if branches && !matches!(func.blocks[p].terminator, Terminator::AsmGoto { .. }) {
            out.push(h);
        }
    }
    out.sort_unstable();
    out
}

/// Number the regions in a preorder of their tree.
fn number(regions: &mut [Region]) {
    let mut kids: Vec<Vec<u32>> = alloc::vec![Vec::new(); regions.len()];
    let mut stack: Vec<(u32, bool)> = Vec::new();
    for (r, region) in regions.iter().enumerate().rev() {
        match region.parent {
            Some(p) => kids[p as usize].push(r as u32),
            None => stack.push((r as u32, false)),
        }
    }
    let mut clock = 0u32;
    while let Some((r, done)) = stack.pop() {
        if done {
            regions[r as usize].span.1 = clock;
            continue;
        }
        regions[r as usize].span.0 = clock;
        clock += 1;
        stack.push((r, true));
        stack.extend(kids[r as usize].iter().map(|&k| (k, false)));
    }
}

// Predecessors asked on this thread whether an arm holds them, for a test.
#[cfg(test)]
std::thread_local! {
    pub(crate) static PREDS_ASKED: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// Each arm's exit edges, with the load of a value live into the target at
/// the start of a target whose predecessors all lie in the arm and which
/// heads no loop, or at the end of an exiting block that jumps and stores
/// nothing at its end.
fn arm_exits(
    out: &mut Regions<'_>,
    func: &FunctionSsa,
    (preds, succs): (&Preds, &SuccGraph),
    (loops, shapes): (&[NaturalLoop], &[Shape]),
) {
    let headers: BTreeSet<BlockId> = loops.iter().map(|l| l.header).collect();
    let preheaders: BTreeSet<BlockId> = shapes.iter().map(|s| s.preheader).collect();
    let mut exits: Vec<(u32, BlockId, BlockId, Option<Reload>)> = Vec::new();
    // Whether an arm holds every predecessor of a target, asked once.
    let mut all_inside: BTreeMap<(u32, BlockId), bool> = BTreeMap::new();
    for (b, block) in func.blocks.iter().enumerate() {
        let jumps = matches!(block.terminator, Terminator::Jmp(_));
        let end =
            (jumps && succs.of(b as BlockId).len() == 1 && !preheaders.contains(&(b as BlockId)))
                .then_some(Reload::End(b as BlockId));
        for &s in succs.of(b as BlockId) {
            let mut r = out.home[b];
            while r != NO_REGION && !out.holds(r, s) {
                if !out.loops[r as usize].is_loop {
                    let dedicated = *(all_inside.entry((r, s))).or_insert_with(|| {
                        preds[s as usize].iter().all(|&p| {
                            #[cfg(test)]
                            PREDS_ASKED.with(|c| c.set(c.get() + 1));
                            out.holds(r, p)
                        })
                    });
                    let at = if dedicated && !headers.contains(&s) {
                        Some(Reload::Start(s))
                    } else {
                        end
                    };
                    exits.push((r, b as BlockId, s, at));
                }
                r = out.loops[r as usize].parent.unwrap_or(NO_REGION);
            }
        }
    }
    for (r, b, s, at) in exits {
        out.loops[r as usize].exits.push((b, s, at, false));
    }
    // Per block, the last region loading at its start and at its end. A
    // load at a start serves the edges into that block, and one at an end
    // the lone edge out of it, so edges sharing a load share its target.
    let mut seen = alloc::vec![[NO_REGION; 2]; func.blocks.len()];
    for (r, region) in out.loops.iter_mut().enumerate() {
        for (b, s, at, first) in &mut region.exits {
            let (side, x) = match *at {
                Some(Reload::Start(x)) => (0, x),
                Some(Reload::End(x)) => (1, x),
                None => continue,
            };
            debug_assert_eq!(x, if side == 0 { *s } else { *b });
            *first = seen[x as usize][side] != r as u32;
            seen[x as usize][side] = r as u32;
        }
    }
}

/// The members of each node, and the regions reading and defining it.
fn node_rows(out: &mut Regions<'_>, func: &FunctionSsa, node_of: &[ValueId]) {
    let n = func.insts.len();
    let at = |b: BlockId| match out.home.get(b as usize) {
        Some(&h) if h != NO_REGION => Some(out.loops[h as usize].span.0),
        _ => None,
    };
    let mut members = Vec::new();
    let mut defs = Vec::new();
    let mut reads = Vec::new();
    let mut kept = Vec::new();
    let mut read = |v: ValueId, b: BlockId| {
        if v != NO_VALUE
            && (v as usize) < n
            && let Some(p) = at(b)
        {
            reads.push((node_of[v as usize], p));
        }
    };
    for (b, block) in func.blocks.iter().enumerate() {
        let b = b as BlockId;
        for i in block.inst_range.clone() {
            match &func.insts[i as usize] {
                Inst::Phi { incoming, .. } => {
                    for &(p, v) in incoming {
                        if node_of.get(v as usize) == Some(&node_of[i as usize]) {
                            kept.push((p, node_of[i as usize]));
                        } else {
                            read(v, p);
                        }
                    }
                }
                inst => inst.for_each_operand(|v| read(v, b)),
            }
        }
        block.terminator.for_each_operand(|v| read(v, b));
    }
    for (v, &b) in out.block_of.iter().enumerate() {
        if b == BlockId::MAX {
            continue;
        }
        members.push((node_of[v], v as u32));
        if let Some(p) = at(b) {
            defs.push((node_of[v], p));
        }
    }
    out.members = Rows::build(n, members);
    out.reads = Rows::build(n, reads);
    out.defs = Rows::build(n, defs);
    out.kept = Rows::build(func.blocks.len(), kept);
}

fn block_index(func: &FunctionSsa) -> Vec<BlockId> {
    let mut of = alloc::vec![BlockId::MAX; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for i in block.inst_range.clone() {
            if let Some(slot) = of.get_mut(i as usize) {
                *slot = b as BlockId;
            }
        }
    }
    of
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c5::ir::{Block, InstSrc, LoadKind, StoreKind};

    fn load(off: i64) -> Inst {
        Inst::LoadLocal {
            disp: 0,
            off,
            kind: LoadKind::I64,
            volatile: false,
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

    fn block(range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        }
    }

    #[test]
    fn rows_hold_each_keys_items_ascending_once() {
        let pairs = alloc::vec![(2, 7), (0, 3), (2, 1), (2, 7), (0, 3), (3, 0), (2, 4)];
        let rows = Rows::build(4, pairs);
        assert_eq!(rows.row(0), &[3]);
        assert_eq!(rows.row(1), &[] as &[u32]);
        assert_eq!(rows.row(2), &[1, 4, 7]);
        assert_eq!(rows.row(3), &[0]);
        assert_eq!(rows.row(4), &[] as &[u32]);
        assert_eq!(rows.items.len(), 5);
    }

    /// `v0` is read past an if whose arms are b1 and b2; b1 reads it not,
    /// b2 does, and `v3` is defined and read in b1 alone.
    fn diamond() -> FunctionSsa {
        let insts = alloc::vec![
            load(2),
            load(3),
            load(4),
            load(5),
            store(3),
            store(0),
            store(0)
        ];
        let n = insts.len();
        FunctionSsa {
            inst_src: alloc::vec![InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            insts: insts.into(),
            blocks: alloc::vec![
                block(
                    0..2,
                    Terminator::Bz {
                        cond: 1,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(2..5, Terminator::Jmp(3)),
                block(5..6, Terminator::Jmp(3)),
                block(6..7, Terminator::Return(None)),
            ]
            .into(),
            ..Default::default()
        }
    }

    /// A value an arm does not read is saved around it, loaded back at the
    /// end of the arm's jump to the join; the arm reading it does not take
    /// it, and a value defined and read in an arm lies inside it.
    #[test]
    fn an_arm_saves_a_value_it_does_not_read() {
        let f = diamond();
        let live = Liveness::compute(&f);
        let node_of: Vec<ValueId> = (0..f.insts.len() as ValueId).collect();
        let weights = alloc::vec![1u64; f.blocks.len()];
        let info = analyze(&f, &live, &node_of, &weights);
        let arm = |h: BlockId| {
            (0..)
                .find(|&r| info.store(r).is_none_or(|s| s == Store::Start(h)))
                .filter(|&r| info.store(r).is_some())
                .expect("arm")
        };
        let (b1, b2) = (arm(1), arm(2));
        assert_eq!(info.reloads(b1, 0), Some(alloc::vec![Reload::End(1)]));
        assert_eq!(
            info.save_cost(b1, 0),
            Some(2),
            "a store at the head and a load at the exit"
        );
        assert!(info.save_cost(b2, 0).is_none(), "b2 reads v0");
        assert_eq!(info.inside(3), Some(b1));
        assert_eq!(info.inside(0), None);
    }

    /// Two exits of a loop into one block it alone enters share the load at
    /// that block's start: the save reloads there once and pays for it once.
    #[test]
    fn exits_into_one_block_share_its_reload() {
        let insts = alloc::vec![load(2), load(3), store(0)];
        let n = insts.len();
        let exit = |fall_through| Terminator::Bz {
            cond: 1,
            target: 4,
            fall_through,
        };
        let f = FunctionSsa {
            inst_src: alloc::vec![InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            insts: insts.into(),
            blocks: alloc::vec![
                block(0..2, Terminator::Jmp(1)),
                block(2..2, Terminator::Jmp(2)),
                block(2..2, exit(3)),
                block(2..2, exit(5)),
                block(2..3, Terminator::Return(None)),
                block(3..3, Terminator::Jmp(2)),
            ]
            .into(),
            ..Default::default()
        };
        let live = Liveness::compute(&f);
        let node_of: Vec<ValueId> = (0..n as ValueId).collect();
        let weights = alloc::vec![1u64; f.blocks.len()];
        let info = analyze(&f, &live, &node_of, &weights);
        let l = (0..)
            .find(|&r| info.store(r).is_none_or(|s| s == Store::End(1)))
            .filter(|&r| info.store(r).is_some())
            .expect("loop");
        assert_eq!(info.reloads(l, 0), Some(alloc::vec![Reload::Start(4)]));
        assert_eq!(
            info.save_cost(l, 0),
            Some(2),
            "a store in the preheader and one load"
        );
    }

    /// The arm holding each block, and the one holding its immediate
    /// dominator, are the first heads up the dominator tree that hold it,
    /// over reducible graphs of nested loops, arms and exits.
    #[test]
    fn a_blocks_arm_is_the_nearest_dominating_head_holding_it() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % u64::from(n)) as u32
        };
        let mut checked = 0;
        for _ in 0..400 {
            let nb = 3 + next(40);
            let blocks: Vec<Block> = (0..nb)
                .map(|b| match (b + 1 == nb, next(3)) {
                    (true, _) => block(1..1, Terminator::Return(None)),
                    (false, 0) => block(1..1, Terminator::Jmp(next(nb))),
                    _ => block(
                        1..1,
                        Terminator::Bz {
                            cond: 0,
                            target: next(nb),
                            fall_through: b + 1,
                        },
                    ),
                })
                .collect();
            let f = FunctionSsa {
                inst_src: alloc::vec![InstSrc::default(); 1],
                f32_values: alloc::vec![false; 1].into(),
                insts: alloc::vec![load(2)].into(),
                blocks: blocks.into(),
                ..Default::default()
            };
            let (rpo, graph, idom) = (rpo_numbers(&f), SuccGraph::current(&f), dominators(&f));
            let preds = graph.preds();
            if is_irreducible(&f, &idom, &rpo) {
                continue;
            }
            let loops = natural_loops(&f, &idom, &preds, &rpo);
            let forest = LoopForest::build(nb as usize, &loops);
            let nest = Nesting::build(&idom, &rpo, &forest);
            let mut of_arm = alloc::vec![NO_REGION; nb as usize];
            for (i, h) in arm_heads(&f, &nest.order, &preds, &graph)
                .into_iter()
                .enumerate()
            {
                of_arm[h as usize] = i as u32;
            }
            let walk = |b: BlockId, mut from: BlockId| loop {
                if of_arm[from as usize] != NO_REGION && nest.arm_holds(from, b) {
                    return of_arm[from as usize];
                }
                match idom[from as usize] {
                    d if from != 0 && d != from => from = d,
                    _ => return NO_REGION,
                }
            };
            let (own, above) = nest.arms(&of_arm);
            for b in (0..nb).filter(|&b| nest.reached(b)) {
                assert_eq!(own[b as usize], walk(b, b), "block {b} of {f:?}");
                let up = if b == 0 {
                    NO_REGION
                } else {
                    walk(b, idom[b as usize])
                };
                assert_eq!(above[b as usize], up, "above block {b} of {f:?}");
            }
            checked += 1;
        }
        assert!(checked > 100, "{checked} reducible graphs");
    }
}
