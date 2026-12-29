//! Thread a branch on decided values past the merge.
//!
//! `if (!begin(p)) return -EFAULT;` after an inlined `begin` that
//! returns 0 from its check and 1 past its side effect merges the two
//! constants in a phi and branches on it. Each predecessor already
//! decides that branch, so it is sent to the successor its own value
//! selects; the merge and the test leave its path. Besides the compare,
//! this removes the edge from the block past the side effect to the
//! error return, which a checker following edges without values (one
//! requiring each path from a `stac` to pass its `clac`) otherwise
//! reports.
//!
//! The condition is the phi, its zero test, or a computation of the merge
//! block's phis. The merge block and the straight line of jumps from it to
//! the branch hold only phis and pure values. A threaded edge feeds the
//! successors' phis from the predecessor's own values. A merge phi read
//! past the line is renamed at each read to the definition reaching it,
//! the phi or the edge's value, merged where both do (`ssa::repair`): a
//! run-once `for (done = 0; !done; done = 1)` loop whose body assigns a
//! value read after it leaves through its latch that way. Another value of
//! the line that is read behind one successor alone, as an argument of the
//! call for a failed check is, keeps the edges that go to it, and one read
//! elsewhere past the line keeps all, unless the edge was the line's last
//! way in: the line (a loop its entry values skip) then dies with it, and a
//! surviving reader of a merge phi reads the edge's value.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::constfold::imm_through_phis;
use super::constfold_branch::{block_index, edge_truth};
use super::merge_blocks::reads_alike;
use super::narrow::{fold_at_width, is_cmp32};
use super::unroll::{bind_phis_of, eval_value};
use super::value_range::Order;
use crate::badc_codegen::ir::{
    BinOp, BlockId, FunctionSsa, Inst, LoadKind, Terminator, ValueId, is_int_comparison_op,
};
use crate::badc_codegen::ssa::mem2reg::{SuccGraph, predecessors};
use crate::badc_codegen::ssa::repair;
use crate::badc_codegen::ssa::tape::{self, Insertion};

/// The blocks in a row through which a reader is followed back to the branch.
const MOST_STEPS: usize = 8;

/// The frame slots whose lifetimes ended in a line that an edge was moved past,
/// each with the block at whose end it ends now.
type Ends = BTreeSet<(BlockId, i64)>;

/// A branch decided per predecessor of the block whose phis it reads.
struct Site {
    /// The block holding the phis.
    head: BlockId,
    /// The block holding the branch; `head` itself or the end of a
    /// straight line of jumps from it.
    branch: BlockId,
    /// `head` through `branch`.
    chain: Vec<BlockId>,
    /// The phi the branch tests, itself or through a zero test.
    phi: Option<ValueId>,
    cond: ValueId,
    /// The branch tests `phi == 0` rather than `phi`.
    negate: bool,
    zero: BlockId,
    nonzero: BlockId,
}

/// Thread every decidable predecessor edge of every phi branch. Returns
/// whether any edge moved; the caller prunes a merge left without
/// predecessors.
pub(crate) fn run_one(func: &mut FunctionSsa) -> bool {
    #[cfg(test)]
    crate::badc_codegen::ssa::thread_state::count(|w| w.thread_phi_runs += 1);
    let mut pending = repair::Pending::new(func);
    let mut ends = Ends::new();
    let changed = thread_all(func, &mut pending, &mut ends);
    repair::settle(func, pending);
    let ends: Vec<Insertion> = (ends.into_iter())
        .map(|(b, slot)| Insertion {
            at: tape::at_end(func, b),
            inst: Inst::LifetimeEnd(slot),
            is_f32: false,
            copy_of: None,
        })
        .collect();
    if !ends.is_empty() {
        tape::insert(func, &ends);
    }
    changed
}

/// [`run_one`] with the phis its repairs place held in `pending`, past the
/// tape's end, so no rethread renumbers the values.
fn thread_all(func: &mut FunctionSsa, pending: &mut repair::Pending, ends: &mut Ends) -> bool {
    // Without a two-way branch nothing moves, and no site appears.
    if !func.blocks.iter().any(|blk| {
        matches!(
            blk.terminator,
            Terminator::Bz { target, fall_through, .. }
                | Terminator::Bnz { target, fall_through, .. }
                if target != fall_through
        )
    }) {
        return false;
    }
    let mut preds = predecessors(func).to_lists();
    let has_candidate = func.blocks.iter().enumerate().any(|(b, blk)| {
        let cond = match blk.terminator {
            Terminator::Bz {
                cond,
                target,
                fall_through,
            }
            | Terminator::Bnz {
                cond,
                target,
                fall_through,
            } if target != fall_through => cond,
            _ => return false,
        };
        phi_condition(func, cond).is_some()
            || preds[b].len() >= 2
            || takes_constant(func, pending, b as BlockId, None)
    });
    if !has_candidate {
        return false;
    }
    let mut block_of = block_index(func);
    struct State {
        readers: repair::Readers,
        succs: Vec<Vec<BlockId>>,
        reach: Reach,
        // Blocks a retired line left unreachable: their edges are gone from
        // the lists, as the prune that follows the pass removes the blocks.
        dead: Vec<bool>,
        // Blocks no root reaches that are not `dead`: a line retires with them.
        cut: BTreeSet<BlockId>,
    }
    let mut state: Option<State> = None;
    let mut changed = false;
    // The scan resumes at a rethread's block rather than restarting,
    // bounded by the block count.
    let mut rethreads = func.blocks.len();
    // A threaded predecessor that is itself a site is one its own thread
    // may now decide: the scan goes back to it, as many times as there
    // are blocks. A chain of merges that each feed the next threads from
    // its last link to its first this way, in one pass.
    let mut returns = func.blocks.len();
    let mut b = 0;
    'blocks: while b < func.blocks.len() {
        if state.as_ref().is_some_and(|st| st.dead[b]) {
            b += 1;
            continue;
        }
        let Some(site) = site_of(func, pending, &block_of, &preds, b as BlockId) else {
            b += 1;
            continue;
        };
        let decided: Vec<(BlockId, BlockId)> = preds[site.head as usize]
            .iter()
            .filter(|p| !site.chain.contains(p))
            .filter_map(|&p| {
                decide(func, pending, &block_of, &preds, &site, p)
                    .map(|nz| (p, if nz { site.nonzero } else { site.zero }))
            })
            .collect();
        if decided.is_empty() || !chain_is_pure(func, pending, &site) {
            b += 1;
            continue;
        }
        let all_decided = decided.len() == preds[site.head as usize].len();
        let st = state.get_or_insert_with(|| {
            let readers = repair::Readers::of_function(func);
            let succs = successor_lists(&preds);
            let reach = Reach::new(func, &succs);
            let dead = alloc::vec![false; func.blocks.len()];
            let cut: BTreeSet<BlockId> = (0..func.blocks.len() as BlockId)
                .filter(|&b| !reach.live[b as usize])
                .collect();
            State {
                readers,
                succs,
                reach,
                dead,
                cut,
            }
        });
        let places = (&block_of[..], &preds[..], &st.reach.root[..]);
        let escaping = escaping(func, pending, places, &st.readers, &site);
        let mut next = b + 1;
        for (p, succ) in decided {
            let free = escaping.as_ref().filter(|e| !e.held.contains(&succ));
            if free.is_some_and(|e| e.phis.is_empty()) {
                if thread(
                    func,
                    pending,
                    &block_of,
                    &mut st.readers,
                    (&site, p, succ),
                    ends,
                ) {
                    st.cut
                        .extend(st.reach.moved((&preds, &st.succs), (p, site.head, succ)));
                    move_edge(&mut preds, &mut st.succs, p, site.head, succ);
                    changed = true;
                    if (p as usize) < next && returns > 0 {
                        returns -= 1;
                        next = p as usize;
                    }
                }
                continue;
            }
            let died = st.reach.moved((&preds, &st.succs), (p, site.head, succ));
            let dying = || -> Vec<BlockId> {
                let mut all: Vec<BlockId> = st.cut.iter().chain(&died).copied().collect();
                all.sort_unstable();
                all
            };
            // The line dies with the edge: its phis' readers read the values
            // `p` fed them, and the scan goes on past it.
            if !st.reach.live[site.head as usize]
                && let dying = dying()
                && let Some(to) = dying_line(
                    func,
                    pending,
                    (&block_of, &st.readers),
                    &site,
                    (p, succ),
                    (&st.reach.live, &dying),
                )
                && thread(
                    func,
                    pending,
                    &block_of,
                    &mut st.readers,
                    (&site, p, succ),
                    ends,
                )
            {
                forward(func, &mut st.readers, &to);
                move_edge(&mut preds, &mut st.succs, p, site.head, succ);
                for d in dying {
                    st.dead[d as usize] = true;
                    for s in core::mem::take(&mut st.succs[d as usize]) {
                        preds[s as usize].retain(|&q| q != d);
                    }
                }
                st.cut.clear();
                changed = true;
                b += 1;
                continue 'blocks;
            }
            if let Some(Escaping { phis, .. }) = free
                && let Some(homes) = rethread(
                    func,
                    (&block_of, &mut st.readers, &mut *pending),
                    (&mut preds, &mut st.succs),
                    &mut st.reach,
                    &site,
                    (p, succ, all_decided),
                    (phis, ends),
                )
            {
                st.cut.extend(died);
                rethreads -= 1;
                if rethreads == 0 {
                    return true;
                }
                block_of.extend(homes);
                changed = true;
                continue 'blocks;
            }
            st.reach.restore(&died);
        }
        b = next;
    }
    changed
}

/// Move `p`'s edge to `succ` when head phis are read past the chain: each
/// read then takes the phi or its incoming from `p`, whichever reaches it.
/// `preds` follows the edge when it moves. With `all_decided`, each other
/// edge into the head decides the branch as well.
fn rethread(
    func: &mut FunctionSsa,
    (block_of, readers, pending): (&[BlockId], &mut repair::Readers, &mut repair::Pending),
    (preds, succs): (&mut [Vec<BlockId>], &mut [Vec<BlockId>]),
    reach: &mut Reach,
    site: &Site,
    (p, succ, all_decided): (BlockId, BlockId, bool),
    (phis, ends): (&BTreeSet<ValueId>, &mut Ends),
) -> Option<Vec<BlockId>> {
    // A second edge from `p` would give `succ`'s phis two values from it.
    if preds[succ as usize].contains(&p) {
        return None;
    }
    let mut items = Vec::new();
    for &phi in phis {
        let Inst::Phi { incoming, kind } = &func.insts[phi as usize] else {
            return None;
        };
        let &(_, v) = incoming.iter().find(|&&(q, _)| q == p)?;
        if phis.contains(&v) {
            return None;
        }
        items.push(repair::Redefined {
            value: phi,
            kind: *kind,
            home: site.chain.clone(),
            edges: alloc::vec![(p, succ, v)],
        });
    }
    // The edge would enter the loop past its header. In any other cycle that
    // the line is a part of, the header stays on every way in. A test that no
    // edge needs leaves the loop: its first iteration goes in through `succ`,
    // and the one block after that becomes the header.
    let gives_way = |reach: &mut Reach| {
        let is_back = |reach: &mut Reach, q| reach.heads_loop_of(preds, succs, site.head, q);
        all_decided
            && succs[succ as usize].len() == 1
            && (preds[site.head as usize].iter()).all(|&q| is_back(reach, q) == (q != p))
    };
    if reach.heads_loop_of(preds, succs, site.head, succ) && !gives_way(reach) {
        return None;
    }
    let head_preds = preds[site.head as usize].clone();
    move_edge(preds, succs, p, site.head, succ);
    let plans = repair::plan(func, (preds, &reach.live), (readers, block_of), &items);
    let Some(plans) =
        plans.filter(|_| thread(func, pending, block_of, readers, (site, p, succ), ends))
    else {
        move_edge(preds, succs, p, succ, site.head);
        preds[site.head as usize] = head_preds;
        return None;
    };
    Some(repair::apply(func, &items, &plans, readers, pending))
}

/// The successor lists the predecessor lists `preds` imply.
fn successor_lists(preds: &[Vec<BlockId>]) -> Vec<Vec<BlockId>> {
    let mut succs: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); preds.len()];
    for (b, ps) in preds.iter().enumerate() {
        for &q in ps {
            succs[q as usize].push(b as BlockId);
        }
    }
    succs
}

/// Point `p`'s edges into `from` at `to`, in both lists.
fn move_edge(
    preds: &mut [Vec<BlockId>],
    succs: &mut [Vec<BlockId>],
    p: BlockId,
    from: BlockId,
    to: BlockId,
) {
    preds[from as usize].retain(|&q| q != p);
    preds[to as usize].push(p);
    for s in succs[p as usize].iter_mut().filter(|s| **s == from) {
        *s = to;
    }
}

/// The blocks the roots reach as the pass moves edges. A move sends edges
/// into a head to a block the head reaches, so reachability only narrows:
/// a move cuts blocks off one strongly connected component of the starting
/// graph at a time, in topological order from the head's.
struct Reach {
    live: Vec<bool>,
    root: Vec<bool>,
    /// The starting graph's components, in reverse topological order.
    comp: Vec<u32>,
    offsets: Vec<u32>,
    members: Vec<BlockId>,
    seen: Vec<bool>,
}

impl Reach {
    fn new(func: &FunctionSsa, succs: &[Vec<BlockId>]) -> Self {
        let n = succs.len();
        let mut root = alloc::vec![false; n];
        let roots = (func.computed_goto_targets.iter().copied())
            .chain(func.seh_scopes.iter().filter_map(|s| s.target));
        for b in core::iter::once(0).chain(roots) {
            if let Some(r) = root.get_mut(b as usize) {
                *r = true;
            }
        }
        let mut live = alloc::vec![false; n];
        let mut stack: Vec<BlockId> = (0..n as BlockId).filter(|&b| root[b as usize]).collect();
        while let Some(b) = stack.pop() {
            if !core::mem::replace(&mut live[b as usize], true) {
                stack.extend(&succs[b as usize]);
            }
        }
        let (comp, count) = SuccGraph::current(func).scc();
        let (offsets, members) = SuccGraph::blocks_by_comp(&comp, count);
        Self {
            live,
            root,
            comp,
            offsets,
            members,
            seen: alloc::vec![false; n],
        }
    }

    /// Cut off what moving `p`'s edges into `head` to `succ` leaves
    /// unreached, over the lists before the move; the blocks, sorted.
    fn moved(
        &mut self,
        (preds, succs): (&[Vec<BlockId>], &[Vec<BlockId>]),
        (p, head, succ): (BlockId, BlockId, BlockId),
    ) -> Vec<BlockId> {
        let mut died = Vec::new();
        if !self.live[head as usize] {
            return died;
        }
        let after = |b: BlockId, s: BlockId| if b == p && s == head { succ } else { s };
        let mut queue = BTreeSet::from([self.comp[head as usize]]);
        while let Some(c) = queue.pop_last() {
            let range = self.offsets[c as usize] as usize..self.offsets[c as usize + 1] as usize;
            let entered = |q: BlockId| self.comp[q as usize] != c && self.live[q as usize];
            let mut stack: Vec<BlockId> = (self.members[range.clone()].iter().copied())
                .filter(|&m| {
                    let mut from = preds[m as usize].iter().filter(|&&q| m != head || q != p);
                    self.live[m as usize]
                        && (self.root[m as usize]
                            || from.any(|&q| entered(q))
                            || (m == succ && entered(p)))
                })
                .collect();
            while let Some(b) = stack.pop() {
                if core::mem::replace(&mut self.seen[b as usize], true) {
                    continue;
                }
                for &s in &succs[b as usize] {
                    let s = after(b, s);
                    if self.comp[s as usize] == c && self.live[s as usize] {
                        stack.push(s);
                    }
                }
            }
            count_visits(range.len());
            for i in range {
                let m = self.members[i];
                if core::mem::take(&mut self.seen[m as usize]) || !self.live[m as usize] {
                    continue;
                }
                self.live[m as usize] = false;
                died.push(m);
                for &s in &succs[m as usize] {
                    let s = after(m, s);
                    if self.comp[s as usize] != c && self.live[s as usize] {
                        queue.insert(self.comp[s as usize]);
                    }
                }
            }
        }
        died.sort_unstable();
        died
    }

    /// Undo a [`Reach::moved`] whose move did not happen.
    fn restore(&mut self, died: &[BlockId]) {
        for &d in died {
            self.live[d as usize] = true;
        }
    }

    /// Whether `head` is the header of a loop that `b` is in: an edge into
    /// `head` starts at a block that `head` dominates, and `b` reaches that
    /// block without `head`. Loops stay in one component.
    fn heads_loop_of(
        &mut self,
        preds: &[Vec<BlockId>],
        succs: &[Vec<BlockId>],
        head: BlockId,
        b: BlockId,
    ) -> bool {
        let c = self.comp[head as usize];
        if self.comp[b as usize] != c {
            return false;
        }
        let within = |q: BlockId| self.comp[q as usize] == c && self.live[q as usize] && q != head;
        // The blocks that a way into the component reaches past `head`.
        let range = self.offsets[c as usize] as usize..self.offsets[c as usize + 1] as usize;
        let mut stack: Vec<BlockId> = (self.members[range.clone()].iter().copied())
            .filter(|&m| {
                let enters = |&q: &BlockId| self.comp[q as usize] != c && self.live[q as usize];
                within(m) && (self.root[m as usize] || preds[m as usize].iter().any(enters))
            })
            .collect();
        while let Some(m) = stack.pop() {
            if !core::mem::replace(&mut self.seen[m as usize], true) {
                stack.extend(succs[m as usize].iter().filter(|&&s| within(s)));
            }
        }
        // The loop: from the edges back into `head`, against the edges.
        let mut stack: Vec<BlockId> = (preds[head as usize].iter().copied())
            .filter(|&q| within(q) && !self.seen[q as usize])
            .collect();
        let mut found = false;
        while let Some(m) = stack.pop() {
            found |= m == b;
            if !core::mem::replace(&mut self.seen[m as usize], true) {
                stack.extend(preds[m as usize].iter().filter(|&&q| within(q)));
            }
        }
        count_visits(range.len());
        for i in range {
            self.seen[self.members[i] as usize] = false;
        }
        found
    }
}

fn count_visits(_n: usize) {
    #[cfg(test)]
    crate::badc_codegen::ssa::thread_state::count(|w| w.thread_phi_reach_visits += _n as u64);
}

/// The site whose branch block `b` is: a phi, its zero test, or another
/// condition read from `b`'s own phis, and the line of jumps from the
/// phis' block to `b`.
fn site_of(
    func: &FunctionSsa,
    pending: &repair::Pending,
    block_of: &[BlockId],
    preds: &[Vec<BlockId>],
    b: BlockId,
) -> Option<Site> {
    let Branch {
        cond,
        zero,
        nonzero,
        tested,
    } = branch_test(func, pending, block_of, preds, b)?;
    let (phi, negate, head) = match tested {
        Some((phi, negate)) => (Some(phi), negate, *block_of.get(phi as usize)?),
        None => (None, false, b),
    };
    if head == BlockId::MAX {
        return None;
    }
    let mut chain = alloc::vec![head];
    let mut cur = head;
    while cur != b {
        let next = match func.blocks[cur as usize].terminator {
            Terminator::Jmp(t) => t,
            _ => return None,
        };
        if preds[next as usize].len() != 1 || chain.contains(&next) {
            return None;
        }
        chain.push(next);
        cur = next;
    }
    if chain.contains(&zero) || chain.contains(&nonzero) {
        return None;
    }
    Some(Site {
        head,
        branch: b,
        chain,
        phi,
        cond,
        negate,
        zero,
        nonzero,
    })
}

/// A two-way branch a site may decide.
struct Branch {
    cond: ValueId,
    zero: BlockId,
    nonzero: BlockId,
    /// The phi the condition tests, and whether through a zero test; none
    /// when one of the block's phis takes a constant.
    tested: Option<(ValueId, bool)>,
}

/// The two-way branch ending `b` a site may decide.
fn branch_test(
    func: &FunctionSsa,
    pending: &repair::Pending,
    block_of: &[BlockId],
    preds: &[Vec<BlockId>],
    b: BlockId,
) -> Option<Branch> {
    let (cond, zero, nonzero) = match func.blocks[b as usize].terminator {
        Terminator::Bz {
            cond,
            target,
            fall_through,
        } => (cond, target, fall_through),
        Terminator::Bnz {
            cond,
            target,
            fall_through,
        } => (cond, fall_through, target),
        _ => return None,
    };
    if zero == nonzero {
        return None;
    }
    let tested = phi_condition(func, cond);
    let decides = |&p: &BlockId| {
        p != b
            && (edge_decides(func, block_of, preds, (p, b), cond).is_some()
                || distance_decides(func, block_of, (p, &[b]), cond).is_some())
    };
    let edge_decided =
        tested.is_none() && preds[b as usize].len() >= 2 && preds[b as usize].iter().any(decides);
    (tested.is_some() || edge_decided || takes_constant(func, pending, b, None)).then_some(Branch {
        cond,
        zero,
        nonzero,
        tested,
    })
}

/// Unwrap `v == 0` / `v != 0` around a branch condition, returning `(base, invert)`.
fn unwrap_zero_test(func: &FunctionSsa, cond: ValueId) -> (ValueId, bool) {
    match func.insts.get(cond as usize) {
        Some(Inst::BinopI {
            op: BinOp::Eq,
            lhs,
            rhs_imm: 0,
        }) => (*lhs, true),
        Some(Inst::BinopI {
            op: BinOp::Ne,
            lhs,
            rhs_imm: 0,
        }) => (*lhs, false),
        Some(Inst::Binop { op, lhs, rhs })
            if matches!(op, BinOp::Eq | BinOp::Ne)
                && matches!(func.insts.get(*rhs as usize), Some(Inst::Imm(0))) =>
        {
            (*lhs, *op == BinOp::Eq)
        }
        _ => (cond, false),
    }
}

/// Whether traversing `p -> head` (stepping back through up to 4 unique
/// non-entry predecessors without re-entering `base`'s defining block)
/// determines the truth of `cond`.
fn edge_decides_cond(
    func: &FunctionSsa,
    block_of: &[BlockId],
    preds: &[Vec<BlockId>],
    p: BlockId,
    head: BlockId,
    cond: ValueId,
) -> Option<bool> {
    let (base, invert) = unwrap_zero_test(func, cond);
    let def_block = block_of.get(base as usize).copied().unwrap_or(BlockId::MAX);
    if def_block == head {
        return None;
    }
    let mut cur_pred = p;
    let mut cur_succ = head;
    let mut seen = [BlockId::MAX; 4];
    for i in 0..seen.len() {
        if let Some(nz) = edge_truth(func, cur_pred, cur_succ, base) {
            return Some(nz != invert);
        }
        let term_cond = match func.blocks.get(cur_pred as usize)?.terminator {
            Terminator::Bz { cond: c, .. } | Terminator::Bnz { cond: c, .. } => Some(c),
            _ => None,
        };
        if let Some(tc) = term_cond {
            let (tbase, tinvert) = unwrap_zero_test(func, tc);
            if tbase == base
                && let Some(nz) = edge_truth(func, cur_pred, cur_succ, tc)
            {
                return Some((nz != tinvert) != invert);
            }
        }
        if cur_pred == 0 || cur_pred == def_block || preds[cur_pred as usize].len() != 1 {
            return None;
        }
        let gp = preds[cur_pred as usize][0];
        if gp == cur_pred || gp == head || seen[..i].contains(&gp) {
            return None;
        }
        seen[i] = cur_pred;
        cur_succ = cur_pred;
        cur_pred = gp;
    }
    None
}

/// Whether the branches on the way to the edge `p -> head` decide `cond`,
/// itself or as a comparison.
fn edge_decides(
    func: &FunctionSsa,
    block_of: &[BlockId],
    preds: &[Vec<BlockId>],
    (p, head): (BlockId, BlockId),
    cond: ValueId,
) -> Option<bool> {
    edge_decides_cond(func, block_of, preds, p, head, cond)
        .or_else(|| edge_compares(func, block_of, preds, (p, head), cond))
}

/// Whether the comparison `cond` holds on the edge `p -> head`: with what `p`
/// feeds the phis of `head`, its operands are one value, or a branch among the
/// last four on the only way to `p` compared the two. The smaller of two
/// values is at most either that way.
fn edge_compares(
    func: &FunctionSsa,
    block_of: &[BlockId],
    preds: &[Vec<BlockId>],
    (p, head): (BlockId, BlockId),
    cond: ValueId,
) -> Option<bool> {
    let &Inst::Binop { op, lhs, rhs } = func.insts.get(cond as usize)? else {
        return None;
    };
    // What `head` computes anew is another value than the one tested before.
    let fed = |v: ValueId| match func.insts.get(v as usize)? {
        _ if block_of.get(v as usize) != Some(&head) => Some(v),
        Inst::Phi { incoming, .. } => Some(incoming.iter().find(|i| i.0 == p)?.1),
        _ => None,
    };
    let (a, b) = (fed(lhs)?, fed(rhs)?);
    if a == b {
        return Order::EQUAL.decide(op);
    }
    let mut order = Order::ANY;
    let (mut from, mut to) = (p, head);
    for _ in 0..4 {
        let block = func.blocks.get(from as usize)?;
        if let Terminator::Bz { cond: test, .. } | Terminator::Bnz { cond: test, .. } =
            block.terminator
            && let Some(&Inst::Binop {
                op: tested,
                lhs,
                rhs,
            }) = func.insts.get(test as usize)
            && ((lhs, rhs) == (a, b) || (lhs, rhs) == (b, a))
            && is_cmp32(&func.cmp32, test) == is_cmp32(&func.cmp32, cond)
            && let Some(holds) = edge_truth(func, from, to, test)
            && let Some(left) = Order::of(tested, holds)
        {
            order = order.meet(if (lhs, rhs) == (a, b) {
                left
            } else {
                left.swapped()
            });
            if let Some(holds) = order.decide(op) {
                return Some(holds);
            }
        }
        let [only] = preds[from as usize][..] else {
            return None;
        };
        (from, to) = (only, from);
    }
    None
}

/// What a value is on an edge: another value, if any, plus a number.
type Distance = (Option<ValueId>, i64);

/// Whether the edge from `p` to the blocks of `line` decides `cond` by how far
/// apart the values are that it compares. What the line takes from a value can
/// be all of it: the smaller of a length and a count is the length on one edge.
fn distance_decides(
    func: &FunctionSsa,
    block_of: &[BlockId],
    (p, line): (BlockId, &[BlockId]),
    cond: ValueId,
) -> Option<bool> {
    let on_edge = |v| on_edge(func, block_of, (p, line), v, 0);
    let (op, lhs, rhs) = match *func.insts.get(cond as usize)? {
        Inst::BinopI { op, lhs, rhs_imm } => (op, on_edge(lhs)?, (None, rhs_imm)),
        Inst::Binop { op, lhs, rhs } => (op, on_edge(lhs)?, on_edge(rhs)?),
        _ => return None,
    };
    if !is_int_comparison_op(op) || lhs.0 != rhs.0 {
        return None;
    }
    let is_equality = matches!(op, BinOp::Eq | BinOp::Ne);
    let (l, r) = match lhs.0 {
        None => (lhs.1, rhs.1),
        // A sum can wrap, so that the order of two is open.
        Some(_) if is_equality || lhs.1 == rhs.1 => (lhs.1.wrapping_sub(rhs.1), 0),
        Some(_) => return None,
    };
    fold_at_width(op, l, r, is_cmp32(&func.cmp32, cond)).map(|holds| holds != 0)
}

/// What `v` is on the edge from `p` to the blocks of `line`, followed through at
/// most four sums that they compute.
fn on_edge(
    func: &FunctionSsa,
    block_of: &[BlockId],
    (p, line): (BlockId, &[BlockId]),
    v: ValueId,
    depth: usize,
) -> Option<Distance> {
    let inst = func.insts.get(v as usize)?;
    if let Inst::Imm(k) = *inst {
        return Some((None, k));
    }
    let block = block_of.get(v as usize)?;
    if !line.contains(block) {
        return Some((Some(v), 0));
    }
    let next = |v| (depth < 4).then(|| on_edge(func, block_of, (p, line), v, depth + 1))?;
    match *inst {
        Inst::Phi {
            ref incoming,
            kind: LoadKind::I64,
        } => {
            let v = incoming.iter().find(|i| i.0 == p)?.1;
            match func.insts.get(v as usize)? {
                Inst::Imm(k) => Some((None, *k)),
                _ => Some((Some(v), 0)),
            }
        }
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } => next(lhs).map(|(of, by)| (of, by.wrapping_add(rhs_imm))),
        Inst::BinopI {
            op: BinOp::Sub,
            lhs,
            rhs_imm,
        } => next(lhs).map(|(of, by)| (of, by.wrapping_sub(rhs_imm))),
        Inst::Binop {
            op: BinOp::Sub,
            lhs,
            rhs,
        } => match (next(lhs)?, next(rhs)?) {
            ((a, by), (b, from)) if a == b => Some((None, by.wrapping_sub(from))),
            ((a, by), (None, from)) => Some((a, by.wrapping_sub(from))),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a phi of `b` takes an `Imm` from `pred`, or from any predecessor.
fn takes_constant(
    func: &FunctionSsa,
    pending: &repair::Pending,
    b: BlockId,
    pred: Option<BlockId>,
) -> bool {
    let phis = pending
        .values(func, b)
        .map_while(|v| match &func.insts[v as usize] {
            Inst::Phi { incoming, .. } => Some(incoming),
            _ => None,
        });
    let imm = |x: ValueId| matches!(func.insts.get(x as usize), Some(Inst::Imm(_)));
    phis.flat_map(|i| i.iter())
        .any(|&(q, x)| pred.is_none_or(|p| p == q) && imm(x))
}

/// Whether the chain holds only phis (in `head`), pure values and lifetime
/// markers, which a threaded edge takes along ([`Ends`]).
fn chain_is_pure(func: &FunctionSsa, pending: &repair::Pending, site: &Site) -> bool {
    site.chain.iter().all(|&c| {
        pending
            .values(func, c)
            .all(|i| match &func.insts[i as usize] {
                Inst::Phi { .. } => c == site.head,
                inst => func.is_pure(inst) || inst.is_lifetime_marker(),
            })
    })
}

/// `(phi, negate)` for a condition that is an integer phi or its zero
/// test.
fn phi_condition(func: &FunctionSsa, cond: ValueId) -> Option<(ValueId, bool)> {
    let (v, negate) = match func.insts.get(cond as usize)? {
        Inst::Phi { .. } => (cond, false),
        Inst::BinopI {
            op: BinOp::Eq,
            lhs,
            rhs_imm: 0,
        } => (*lhs, true),
        Inst::BinopI {
            op: BinOp::Ne,
            lhs,
            rhs_imm: 0,
        } => (*lhs, false),
        Inst::Binop { op, lhs, rhs }
            if matches!(op, BinOp::Eq | BinOp::Ne)
                && matches!(func.insts.get(*rhs as usize), Some(Inst::Imm(0))) =>
        {
            (*lhs, *op == BinOp::Eq)
        }
        _ => return None,
    };
    match func.insts.get(v as usize)? {
        Inst::Phi { kind, .. }
            if !matches!(
                kind,
                LoadKind::F32 | LoadKind::F64 | LoadKind::F80 | LoadKind::F128
            ) =>
        {
            Some((v, negate))
        }
        _ => None,
    }
}

/// What of a chain is read outside of it, other than its head phis by a
/// successor phi on the branch block's edge.
struct Escaping {
    /// The head phis.
    phis: BTreeSet<ValueId>,
    /// The successors of the branch that are the only way to a reader of
    /// another value of the chain, which has no value on a way around it.
    held: BTreeSet<BlockId>,
}

/// The [`Escaping`] values of `site`, or `None` when a reader of another
/// value than the head phis is not behind one successor of the branch alone.
/// `root` marks the blocks that other ways than the edges enter.
fn escaping(
    func: &FunctionSsa,
    pending: &repair::Pending,
    (block_of, preds, root): (&[BlockId], &[Vec<BlockId>], &[bool]),
    readers: &repair::Readers,
    site: &Site,
) -> Option<Escaping> {
    // The successor of the branch through which every way to `b` leads.
    let side_of = |b: BlockId| {
        let entered_from = |&b: &BlockId| match preds[b as usize][..] {
            [p] if !root[b as usize] && p != site.branch => Some(p),
            _ => None,
        };
        let first = core::iter::successors(Some(b), entered_from)
            .take(MOST_STEPS)
            .last()?;
        let is_side = preds[first as usize][..] == [site.branch] && !root[first as usize];
        is_side.then_some(first)
    };
    let values: Vec<ValueId> = (site.chain.iter())
        .flat_map(|&c| pending.values(func, c))
        .collect();
    let in_chain = |b: BlockId| site.chain.contains(&b);
    let head_phi = |v: ValueId| {
        block_of.get(v as usize) == Some(&site.head)
            && matches!(func.insts.get(v as usize), Some(Inst::Phi { .. }))
    };
    let (mut phis, mut held) = (BTreeSet::new(), BTreeSet::new());
    // Each reader of a chain value outside the chain.
    for v in values {
        let is_head_phi = head_phi(v);
        // Read in `b`, or by a phi of `b` on the branch block's edge.
        let mut read = |b: BlockId, on_edge: bool| -> Option<()> {
            if !is_head_phi {
                held.insert(if on_edge { b } else { side_of(b)? });
            } else if !on_edge {
                phis.insert(v);
            }
            Some(())
        };
        for &reader in readers.of(v) {
            let (b, reads) = match reader {
                repair::Reader::End(b) => {
                    let mut reads = false;
                    let block = &func.blocks[b as usize];
                    block.terminator.for_each_operand(|w| reads |= w == v);
                    (b, reads)
                }
                repair::Reader::Inst(i) => {
                    let b = block_of[i as usize];
                    let mut reads = false;
                    match &func.insts[i as usize] {
                        _ if b == BlockId::MAX => {}
                        // Read at the end of the predecessor, the chain's own
                        // phis from a latch included.
                        Inst::Phi { incoming, .. } => {
                            let patched = b == site.zero || b == site.nonzero;
                            for &(pred, _) in incoming.iter().filter(|&&(_, w)| w == v) {
                                if pred == site.branch && patched {
                                    read(b, true)?;
                                } else if !in_chain(pred) {
                                    read(pred, false)?;
                                }
                            }
                        }
                        inst => inst.for_each_operand(|w| reads |= w == v),
                    }
                    (b, reads)
                }
            };
            if reads && !in_chain(b) {
                read(b, false)?;
            }
        }
    }
    Some(Escaping { phis, held })
}

/// Whether the branch condition is non-zero on the edge `p -> head`,
/// when the values `p` feeds the head's phis decide it, at the IR's width
/// (the compares are narrowed later).
fn decide(
    func: &FunctionSsa,
    pending: &repair::Pending,
    block_of: &[BlockId],
    preds: &[Vec<BlockId>],
    site: &Site,
    p: BlockId,
) -> Option<bool> {
    let Some(phi) = site.phi else {
        if let Some(nz) = edge_decides(func, block_of, preds, (p, site.head), site.cond) {
            return Some(nz);
        }
        if let Some(nz) = distance_decides(func, block_of, (p, &site.chain), site.cond) {
            return Some(nz);
        }
        if !takes_constant(func, pending, site.head, Some(p)) {
            return None;
        }
        let mut bound = BTreeMap::new();
        bind_phis_of(func, p, pending.values(func, site.head), &mut bound);
        if bound.values().all(Option::is_none) {
            return None;
        }
        let c = eval_value(
            func,
            site.cond,
            &bound,
            &mut BTreeMap::new(),
            0,
            &func.cmp32,
        )?;
        return Some(c != 0);
    };
    let Inst::Phi { incoming, .. } = &func.insts[phi as usize] else {
        return None;
    };
    let &(_, val) = incoming.iter().find(|&&(pred, _)| pred == p)?;
    let truth = match func.insts.get(val as usize)? {
        Inst::Imm(k) => *k != 0,
        Inst::NonZero(_) | Inst::LocalAddr(_) => true,
        _ => imm_through_phis(&func.insts, &[], val)
            .map(|k| k != 0)
            .or_else(|| edge_truth(func, p, site.head, val))?,
    };
    Some(truth != site.negate)
}

/// When moving `p`'s edge to `succ` leaves the chain unreachable, each
/// head phi with the value `p` feeds it: every surviving read of a value
/// the dead blocks define is of a head phi, and that value reads alike.
fn dying_line(
    func: &FunctionSsa,
    pending: &repair::Pending,
    (block_of, readers): (&[BlockId], &repair::Readers),
    site: &Site,
    (p, succ): (BlockId, BlockId),
    (live, dying): (&[bool], &[BlockId]),
) -> Option<Vec<(ValueId, ValueId)>> {
    let mut to = Vec::new();
    for v in pending.values(func, site.head) {
        let Inst::Phi { incoming, .. } = &func.insts[v as usize] else {
            break;
        };
        to.push((v, incoming.iter().find(|&&(q, _)| q == p)?.1));
    }
    let lives = |b: BlockId| b != BlockId::MAX && live[b as usize];
    let mut wide = None;
    // The reads, from the blocks that live, of each value the blocks dying
    // with the edge define; a block dead before reads and is read by none.
    for &d in dying {
        for v in pending.values(func, d) {
            for &reader in readers.of(v) {
                let reads = match reader {
                    repair::Reader::End(b) => {
                        let block = &func.blocks[b as usize];
                        let mut reads = false;
                        block.terminator.for_each_operand(|w| reads |= w == v);
                        lives(b) && reads
                    }
                    repair::Reader::Inst(i) => {
                        let b = block_of[i as usize];
                        match &func.insts[i as usize] {
                            _ if !lives(b) => false,
                            // `succ` takes over the branch block's edge from `p`.
                            Inst::Phi { incoming, .. } => incoming.iter().any(|&(q, w)| {
                                let q = if b == succ && q == site.branch { p } else { q };
                                w == v && live[q as usize]
                            }),
                            inst => {
                                let mut reads = false;
                                inst.for_each_operand(|w| reads |= w == v);
                                reads
                            }
                        }
                    }
                };
                if !reads {
                    continue;
                }
                let &(phi, w) = to.iter().find(|&&(phi, _)| phi == v)?;
                if !reads_alike(func, &mut wide, phi, w) {
                    return None;
                }
            }
        }
    }
    Some(to)
}

/// Point every reader of each phi in `to` at its value.
fn forward(func: &mut FunctionSsa, readers: &mut repair::Readers, to: &[(ValueId, ValueId)]) {
    let map = |v: &mut ValueId| {
        if let Some(&(_, w)) = to.iter().find(|&&(phi, _)| phi == *v) {
            *v = w;
        }
    };
    let mut at: BTreeSet<repair::Reader> = BTreeSet::new();
    for &(phi, _) in to {
        at.extend(readers.of(phi).iter().copied());
    }
    for reader in at {
        match reader {
            repair::Reader::Inst(i) => func.insts[i as usize].for_each_operand_mut(map),
            repair::Reader::End(b) => {
                let block = &mut func.blocks[b as usize];
                block.terminator.for_each_operand_mut(map);
            }
        }
        for &(_, w) in to {
            readers.add(w, reader);
        }
    }
}

/// Move `p`'s edge into `head` to `succ`, feeding `succ`'s phis on the
/// branch block's edge from `p`'s own incoming values. Returns `false`,
/// with nothing changed, when `p`'s terminator is not a plain branch
/// or a phi of `succ` already takes a different value from `p`.
fn thread(
    func: &mut FunctionSsa,
    pending: &repair::Pending,
    block_of: &[BlockId],
    readers: &mut repair::Readers,
    (site, p, succ): (&Site, BlockId, BlockId),
    ends: &mut Ends,
) -> bool {
    let incoming_from = |func: &FunctionSsa, phi: ValueId, pred: BlockId| -> Option<ValueId> {
        let Inst::Phi { incoming, .. } = &func.insts[phi as usize] else {
            return None;
        };
        incoming.iter().find(|&&(q, _)| q == pred).map(|&(_, v)| v)
    };
    let mut pushes: Vec<(ValueId, ValueId)> = Vec::new();
    for i in pending.values(func, succ) {
        let Inst::Phi { incoming, .. } = &func.insts[i as usize] else {
            break;
        };
        let Some(&(_, v)) = incoming.iter().find(|&&(q, _)| q == site.branch) else {
            continue;
        };
        let v = if block_of.get(v as usize) == Some(&site.head)
            && matches!(func.insts[v as usize], Inst::Phi { .. })
        {
            match incoming_from(func, v, p) {
                Some(w) => w,
                None => return false,
            }
        } else {
            v
        };
        match incoming.iter().find(|&&(q, _)| q == p) {
            Some(&(_, w)) if w != v => return false,
            Some(_) => {}
            None => pushes.push((i, v)),
        }
    }
    let retarget = |t: &mut BlockId| {
        if *t == site.head {
            *t = succ;
        }
    };
    match &mut func.blocks[p as usize].terminator {
        Terminator::Jmp(t) => retarget(t),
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
            retarget(target);
            retarget(fall_through);
        }
        _ => return false,
    }
    for (phi, v) in pushes {
        if let Inst::Phi { incoming, .. } = &mut func.insts[phi as usize] {
            incoming.push((p, v));
            readers.add(v, repair::Reader::Inst(phi));
        }
    }
    for i in pending.values(func, site.head).collect::<Vec<_>>() {
        if let Inst::Phi { incoming, .. } = &mut func.insts[i as usize] {
            incoming.retain(|&(q, _)| q != p);
        }
    }
    // Where `p` has another way out, the objects stay reserved.
    if let Terminator::Jmp(_) = func.blocks[p as usize].terminator {
        let insts = |&c: &BlockId| func.blocks[c as usize].inst_range.clone();
        let of_line = (site.chain.iter().flat_map(insts)).filter_map(|i| {
            let Inst::LifetimeEnd(slot) = func.insts[i as usize] else {
                return None;
            };
            Some((p, slot))
        });
        let moved = ends.iter().filter(|(b, _)| site.chain.contains(b));
        let of_line: Vec<_> = of_line.chain(moved.map(|&(_, slot)| (p, slot))).collect();
        ends.extend(of_line);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::Block;
    use alloc::vec;

    fn fresh(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: vec![false; insts.len()].into(),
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

    fn phi(incoming: Vec<(BlockId, ValueId)>) -> Inst {
        Inst::Phi {
            incoming,
            kind: LoadKind::I64,
        }
    }

    /// `if (!f())` after inlining `f`: b0 tests the parameter, b1 merges
    /// 0 and b3 merges 1 into b2's phi, b4 branches on it. Both
    /// predecessors are sent past the merge to the arm their constant
    /// selects, leaving the phi with no incoming edge.
    fn inlined_check(cond: Inst) -> FunctionSsa {
        fresh(
            vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::Imm(0),
                phi(vec![(1, 1), (3, 3)]),
                Inst::Imm(1),
                cond,
                Inst::Imm(-14),
                Inst::Imm(0),
            ],
            vec![
                block(
                    0..1,
                    Terminator::Bnz {
                        cond: 0,
                        target: 3,
                        fall_through: 1,
                    },
                ),
                block(1..2, Terminator::Jmp(2)),
                block(2..3, Terminator::Jmp(4)),
                block(3..4, Terminator::Jmp(2)),
                block(
                    4..5,
                    Terminator::Bnz {
                        cond: 4,
                        target: 6,
                        fall_through: 5,
                    },
                ),
                block(5..6, Terminator::Return(Some(5))),
                block(6..7, Terminator::Return(Some(6))),
            ],
        )
    }

    #[test]
    fn constant_incomings_thread_past_the_merge() {
        let mut f = inlined_check(Inst::Copy {
            value: 2,
            is_fp: false,
        });
        // The branch reads the phi through a copy the chain defines; the
        // copy is pure and read only by the branch.
        f.blocks[4].terminator = Terminator::Bnz {
            cond: 2,
            target: 6,
            fall_through: 5,
        };
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[1].terminator, Terminator::Jmp(5));
        assert_eq!(f.blocks[3].terminator, Terminator::Jmp(6));
        assert!(matches!(&f.insts[2], Inst::Phi { incoming, .. } if incoming.is_empty()));
        assert!(!run_one(&mut f));
    }

    /// The merge of nothing and of a value that is never zero decides the
    /// branch on both edges; without that statement of the value only the
    /// edge with the constant.
    #[test]
    fn a_value_that_is_never_zero_decides_its_edge() {
        for (value, decided) in [(Inst::NonZero(0), true), (Inst::Neg(0), false)] {
            let mut f = inlined_check(Inst::LifetimeEnd(-1));
            f.insts[3] = value;
            f.blocks[0].terminator = Terminator::Bnz {
                cond: 0,
                target: 1,
                fall_through: 3,
            };
            f.blocks[4].terminator = Terminator::Bnz {
                cond: 2,
                target: 6,
                fall_through: 5,
            };
            assert!(run_one(&mut f));
            assert_eq!(f.blocks[1].terminator, Terminator::Jmp(5));
            let to = if decided { 6 } else { 2 };
            assert_eq!(f.blocks[3].terminator, Terminator::Jmp(to));
        }
    }

    /// The smaller of a length and a count is taken from the length. What is
    /// left is nothing on the edge where that is the length itself, and any
    /// number on the other one.
    #[test]
    fn what_is_left_of_a_length_is_nothing_where_all_of_it_goes() {
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let sub = |lhs, rhs| Inst::Binop {
            op: BinOp::Sub,
            lhs,
            rhs,
        };
        let sum = Inst::Binop {
            op: BinOp::Add,
            lhs: 0,
            rhs: 3,
        };
        // Whether the edges from b0 and from b1 go past the test.
        for (left, first, second) in [
            (sub(0, 3), true, false),
            (sub(3, 0), true, false),
            (sub(1, 3), false, true),
            (sum, false, false),
        ] {
            let mut f = fresh(
                vec![
                    param(0),
                    param(1),
                    Inst::Binop {
                        op: BinOp::Ult,
                        lhs: 1,
                        rhs: 0,
                    },
                    phi(vec![(0, 0), (1, 1)]),
                    left,
                    Inst::BinopI {
                        op: BinOp::Ult,
                        lhs: 4,
                        rhs_imm: 4,
                    },
                    Inst::Imm(7),
                ],
                vec![
                    block(
                        0..3,
                        Terminator::Bnz {
                            cond: 2,
                            target: 1,
                            fall_through: 2,
                        },
                    ),
                    block(3..3, Terminator::Jmp(2)),
                    block(
                        3..6,
                        Terminator::Bnz {
                            cond: 5,
                            target: 4,
                            fall_through: 3,
                        },
                    ),
                    block(6..6, Terminator::Return(Some(4))),
                    block(6..7, Terminator::Return(Some(6))),
                ],
            );
            assert_eq!(run_one(&mut f), first || second);
            let to = |goes| if goes { 4 } else { 2 };
            let Terminator::Bnz { fall_through, .. } = f.blocks[0].terminator else {
                panic!("{:?}", f.blocks[0].terminator);
            };
            assert_eq!(fall_through, to(first));
            assert_eq!(f.blocks[1].terminator, Terminator::Jmp(to(second)));
        }
    }

    /// An inlined callee's lifetime marker in the chain does not stop it. The
    /// lifetime ends with a block that goes nowhere else; the edge of a branch
    /// has no place for the marker.
    #[test]
    fn a_lifetime_marker_in_the_chain_goes_along() {
        let ends = |f: &FunctionSsa, b: usize| {
            let mut insts = f.blocks[b].inst_range.clone();
            insts.any(|v| matches!(f.insts[v as usize], Inst::LifetimeEnd(-1)))
        };
        for from_branch in [false, true] {
            let mut f = inlined_check(Inst::LifetimeEnd(-1));
            f.blocks[4].terminator = Terminator::Bnz {
                cond: 2,
                target: 6,
                fall_through: 5,
            };
            if from_branch {
                // b0 goes to the merge itself, with the constant of b1.
                f.insts[2] = phi(vec![(0, 1), (3, 3)]);
                f.blocks[0].inst_range = 0..2;
                f.blocks[0].terminator = Terminator::Bnz {
                    cond: 0,
                    target: 3,
                    fall_through: 2,
                };
                f.blocks[1].inst_range = 2..2;
                f.blocks[1].terminator = Terminator::Unreachable;
            }
            assert!(run_one(&mut f));
            let (first, end) = match from_branch {
                false => (1, Terminator::Jmp(5)),
                true => (
                    0,
                    Terminator::Bnz {
                        cond: 0,
                        target: 3,
                        fall_through: 5,
                    },
                ),
            };
            assert_eq!(f.blocks[first].terminator, end);
            assert_eq!(ends(&f, first), !from_branch);
            assert_eq!(f.blocks[3].terminator, Terminator::Jmp(6));
            assert!(ends(&f, 3));
        }
    }

    #[test]
    fn a_zero_test_of_the_phi_inverts_the_arms() {
        let mut f = inlined_check(Inst::BinopI {
            op: BinOp::Eq,
            lhs: 2,
            rhs_imm: 0,
        });
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[1].terminator, Terminator::Jmp(6));
        assert_eq!(f.blocks[3].terminator, Terminator::Jmp(5));
    }

    #[test]
    fn a_successor_phi_takes_the_predecessors_own_value() {
        let mut f = inlined_check(Inst::BinopI {
            op: BinOp::Ne,
            lhs: 2,
            rhs_imm: 0,
        });
        // b6 merges the phi itself from b4; after threading b3 -> b6 it
        // merges b3's incoming.
        f.insts[6] = phi(vec![(4, 2)]);
        assert!(run_one(&mut f));
        assert!(
            matches!(&f.insts[6], Inst::Phi { incoming, .. } if incoming == &vec![(4, 2), (3, 3)])
        );
    }

    #[test]
    fn a_merge_value_read_past_the_chain_moves_with_the_edge() {
        let mut f = inlined_check(Inst::BinopI {
            op: BinOp::Ne,
            lhs: 2,
            rhs_imm: 0,
        });
        f.insts[6] = Inst::BinopI {
            op: BinOp::Add,
            lhs: 2,
            rhs_imm: 1,
        };
        // b1's 0 selects b5, which reads nothing of the chain; b6, the
        // reader, is still reached through it. The same scan then sends b3
        // to b6, the line dies, and the reader takes b3's 1.
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[1].terminator, Terminator::Jmp(5));
        assert_eq!(f.blocks[3].terminator, Terminator::Jmp(6));
        assert!(matches!(f.insts[6], Inst::BinopI { lhs: 3, .. }));
    }

    /// A rethread whose repair only renames reads places no phi, so every
    /// instruction keeps its id and every block its range.
    #[test]
    fn a_rename_only_repair_moves_no_instruction() {
        let mut f = inlined_check(Inst::BinopI {
            op: BinOp::Ne,
            lhs: 2,
            rhs_imm: 0,
        });
        f.insts[6] = Inst::BinopI {
            op: BinOp::Add,
            lhs: 2,
            rhs_imm: 1,
        };
        let ranges: Vec<_> = f.blocks.iter().map(|b| b.inst_range.clone()).collect();
        let len = f.insts.len();
        assert!(run_one(&mut f));
        assert_eq!(f.insts.len(), len);
        assert!(
            f.blocks
                .iter()
                .zip(&ranges)
                .all(|(b, r)| b.inst_range == *r)
        );
        assert!(matches!(f.insts[6], Inst::BinopI { lhs: 3, .. }));
    }

    /// `for (done = 0; !done; done = 1) len = f(len);` then `return len`:
    /// b1 merges `done` (v2) and `len` (v3) from the entry and the latch
    /// b2, which sets `done` to 1; b3 returns `len`.
    fn run_once() -> FunctionSsa {
        fresh(
            vec![
                Inst::Imm(0),
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                phi(vec![(0, 0), (2, 5)]),
                phi(vec![(0, 1), (2, 6)]),
                Inst::Imm(0),
                Inst::Imm(1),
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs_imm: 7,
                },
            ],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(
                    2..5,
                    Terminator::Bnz {
                        cond: 2,
                        target: 3,
                        fall_through: 2,
                    },
                ),
                block(5..7, Terminator::Jmp(1)),
                block(7..7, Terminator::Return(Some(3))),
            ],
        )
    }

    /// The reader index lists each instruction and block end reading a
    /// value, phis' incomings included.
    #[test]
    fn the_reader_index_lists_every_read() {
        use repair::Reader::{End, Inst as Reads};
        let f = run_once();
        let readers = repair::Readers::of_function(&f);
        assert_eq!(readers.of(3), &[Reads(6), End(3)]);
        assert_eq!(readers.of(2), &[End(1)]);
        assert_eq!(readers.of(5), &[Reads(2)]);
        assert!(readers.of(4).is_empty());
    }

    /// The value behind phis that take one.
    fn behind(f: &FunctionSsa, mut v: ValueId) -> &Inst {
        while let Inst::Phi { incoming, .. } = &f.insts[v as usize]
            && let [(_, only)] = incoming[..]
        {
            v = only;
        }
        &f.insts[v as usize]
    }

    #[test]
    fn a_latch_that_decides_the_exit_leaves_the_loop() {
        let mut f = run_once();
        assert!(run_one(&mut f));
        // The entry goes on to the body and the latch to b3, and the header
        // is left without a way in.
        assert_eq!(f.blocks[0].terminator, Terminator::Jmp(2));
        assert_eq!(f.blocks[2].terminator, Terminator::Jmp(3));
        assert!(super::super::prune_unreachable::run_one(&mut f));
        let Terminator::Return(Some(r)) = f.blocks[2].terminator else {
            panic!("b3 returns");
        };
        let Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm: 7,
        } = *behind(&f, r)
        else {
            panic!("b3 returns the next length");
        };
        assert!(matches!(behind(&f, lhs), Inst::ParamRef { .. }));
    }

    /// Two loops in sequence whose latches set `done` and whose entries
    /// take it from a parameter, the second taking the first's `len`: one
    /// scan moves both latches, resuming after each rethread.
    #[test]
    fn one_scan_rethreads_each_site_in_turn() {
        let add = |lhs| Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm: 7,
        };
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let mut f = fresh(
            vec![
                param(1),
                param(0),
                phi(vec![(0, 0), (2, 4)]),
                phi(vec![(0, 1), (2, 5)]),
                Inst::Imm(1),
                add(3),
                param(2),
                phi(vec![(3, 6), (5, 9)]),
                phi(vec![(3, 3), (5, 10)]),
                Inst::Imm(1),
                add(8),
            ],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(
                    2..4,
                    Terminator::Bnz {
                        cond: 2,
                        target: 3,
                        fall_through: 2,
                    },
                ),
                block(4..6, Terminator::Jmp(1)),
                block(6..7, Terminator::Jmp(4)),
                block(
                    7..9,
                    Terminator::Bnz {
                        cond: 7,
                        target: 6,
                        fall_through: 5,
                    },
                ),
                block(9..11, Terminator::Jmp(4)),
                block(11..11, Terminator::Return(Some(8))),
            ],
        );
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[2].terminator, Terminator::Jmp(3));
        assert_eq!(f.blocks[5].terminator, Terminator::Jmp(6));
    }

    #[test]
    fn a_side_effect_between_merge_and_branch_is_kept() {
        let mut f = inlined_check(Inst::Intrinsic {
            kind: 0,
            args: Vec::new(),
        });
        f.blocks[4].terminator = Terminator::Bnz {
            cond: 2,
            target: 6,
            fall_through: 5,
        };
        assert!(!run_one(&mut f));
    }

    #[test]
    fn a_short_circuit_edge_decides_without_a_constant() {
        // `a && b`: b1 branches on v1 and merges it into the phi on its
        // false edge, where it is known zero.
        let mut f = fresh(
            vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64,
                },
                phi(vec![(1, 1), (0, 0)]),
                Inst::Imm(-1),
                Inst::Imm(0),
            ],
            vec![
                block(
                    0..1,
                    Terminator::Bz {
                        cond: 0,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(
                    1..2,
                    Terminator::Bnz {
                        cond: 1,
                        target: 4,
                        fall_through: 2,
                    },
                ),
                block(
                    2..3,
                    Terminator::Bnz {
                        cond: 2,
                        target: 4,
                        fall_through: 3,
                    },
                ),
                block(3..4, Terminator::Return(Some(3))),
                block(4..5, Terminator::Return(Some(4))),
            ],
        );
        assert!(run_one(&mut f));
        assert_eq!(
            f.blocks[1].terminator,
            Terminator::Bnz {
                cond: 1,
                target: 4,
                fall_through: 3
            }
        );
        // b0's edge carries `a` itself, zero on the `Bz` target edge.
        assert_eq!(
            f.blocks[0].terminator,
            Terminator::Bz {
                cond: 0,
                target: 3,
                fall_through: 1
            }
        );
        assert!(matches!(&f.insts[2], Inst::Phi { incoming, .. } if incoming.is_empty()));
    }

    /// `b0` branches on a parameter into `b1` (0) or `b2` (`k`); `b3`
    /// merges them and branches on `cond`, a value it computes as `v4`.
    fn merge_tested(k: i64, cond: Inst) -> FunctionSsa {
        fresh(
            vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::Imm(0),
                Inst::Imm(k),
                phi(vec![(1, 1), (2, 2)]),
                cond,
            ],
            vec![
                block(
                    0..1,
                    Terminator::Bnz {
                        cond: 0,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(1..2, Terminator::Jmp(3)),
                block(2..3, Terminator::Jmp(3)),
                block(
                    3..5,
                    Terminator::Bnz {
                        cond: 4,
                        target: 5,
                        fall_through: 4,
                    },
                ),
                block(5..5, Terminator::Return(Some(0))),
                block(5..5, Terminator::Return(Some(0))),
            ],
        )
    }

    #[test]
    fn a_computation_of_the_merge_decides_each_edge() {
        let lt = Inst::BinopI {
            op: BinOp::Lt,
            lhs: 3,
            rhs_imm: 1,
        };
        let mut f = merge_tested(5, lt);
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[1].terminator, Terminator::Jmp(5), "0 < 1");
        assert_eq!(f.blocks[2].terminator, Terminator::Jmp(4), "5 < 1 fails");
        // An extension reads the low word of 2^32 at the IR's width.
        let ext = Inst::Extend {
            value: 3,
            kind: LoadKind::I32,
            nsw: false,
        };
        let mut f = merge_tested(1 << 32, ext);
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[2].terminator, Terminator::Jmp(4));
    }

    /// A loop entered from `b0` with `init`: `b1` tests `v2 < 16` for the
    /// body `b2`, which steps by the parameter; `b3` returns `ret`.
    fn counted(init: i64, ret: ValueId) -> FunctionSsa {
        fresh(
            vec![
                Inst::Imm(init),
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                phi(vec![(0, 0), (2, 4)]),
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 2,
                    rhs_imm: 16,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 2,
                    rhs: 1,
                },
            ],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(
                    2..4,
                    Terminator::Bnz {
                        cond: 3,
                        target: 2,
                        fall_through: 3,
                    },
                ),
                block(4..5, Terminator::Jmp(1)),
                block(5..5, Terminator::Return(Some(ret))),
            ],
        )
    }

    #[test]
    fn a_loop_its_first_test_skips_dies_with_the_entry() {
        let mut f = counted(20, 2);
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[0].terminator, Terminator::Jmp(3));
        // The phi read past the loop reads the entry's value.
        assert_eq!(f.blocks[3].terminator, Terminator::Return(Some(0)));
        assert!(super::super::prune_unreachable::run_one(&mut f));
        assert_eq!(f.blocks.len(), 2);
        // Entering the loop leaves the header reached: nothing moves.
        assert!(!run_one(&mut counted(0, 2)));
    }

    #[test]
    fn a_loop_that_outlives_its_entry_is_left_from_it() {
        // A second entry, from the parameter's arm.
        let mut f = counted(20, 2);
        f.blocks[0].terminator = Terminator::Bnz {
            cond: 1,
            target: 4,
            fall_through: 1,
        };
        f.insts.push(Inst::Imm(0));
        f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
        f.f32_values.push(false);
        f.blocks.push(block(5..6, Terminator::Jmp(1)));
        f.insts[2] = phi(vec![(0, 0), (2, 4), (4, 1)]);
        // b0's 20 leaves for the exit, which then merges the counter from
        // the loop and b0's entry value; b4's 0 would enter the body past
        // the header and stays.
        assert!(run_one(&mut f));
        assert_eq!(
            f.blocks[0].terminator,
            Terminator::Bnz {
                cond: 1,
                target: 4,
                fall_through: 3,
            }
        );
        let Terminator::Return(Some(r)) = f.blocks[3].terminator else {
            panic!("b3 returns");
        };
        assert!(
            matches!(&f.insts[r as usize], Inst::Phi { incoming, .. } if incoming.contains(&(0, 0)))
        );
        assert_eq!(f.blocks[4].terminator, Terminator::Jmp(1));
        // The compare, not a phi, is read past the loop.
        assert!(!run_one(&mut counted(20, 3)));
    }

    fn less(lhs: ValueId, rhs_imm: i64) -> Inst {
        Inst::BinopI {
            op: BinOp::Lt,
            lhs,
            rhs_imm,
        }
    }

    fn plus_one(lhs: ValueId) -> Inst {
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm: 1,
        }
    }

    fn store(value: ValueId) -> Inst {
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value,
            kind: crate::badc_codegen::ir::StoreKind::I64,
            volatile: false,
            nsw: false,
        }
    }

    /// `while (next(&i, 16))` in a loop: b3 merges 0 and b4 merges 1 into
    /// b5's flag, beside the counter that the inner header b2 reads next. The
    /// exit b7 comes back to b5 through both headers, past neither.
    #[test]
    fn an_exit_into_an_outer_loop_threads() {
        let mut f = fresh(
            vec![
                Inst::Imm(0),
                phi(vec![(0, 0), (7, 11)]),
                less(1, 8),
                phi(vec![(1, 0), (6, 8)]),
                less(3, 16),
                Inst::Imm(1),
                plus_one(3),
                phi(vec![(3, 0), (4, 5)]),
                phi(vec![(3, 3), (4, 6)]),
                Inst::BinopI {
                    op: BinOp::Eq,
                    lhs: 7,
                    rhs_imm: 1,
                },
                store(8),
                plus_one(1),
            ],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(
                    1..3,
                    Terminator::Bnz {
                        cond: 2,
                        target: 2,
                        fall_through: 8,
                    },
                ),
                block(
                    3..5,
                    Terminator::Bnz {
                        cond: 4,
                        target: 4,
                        fall_through: 3,
                    },
                ),
                block(5..5, Terminator::Jmp(5)),
                block(5..7, Terminator::Jmp(5)),
                block(
                    7..10,
                    Terminator::Bnz {
                        cond: 9,
                        target: 6,
                        fall_through: 7,
                    },
                ),
                block(10..11, Terminator::Jmp(2)),
                block(11..12, Terminator::Jmp(1)),
                block(12..12, Terminator::Return(Some(1))),
            ],
        );
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[3].terminator, Terminator::Jmp(7));
        assert_eq!(f.blocks[4].terminator, Terminator::Jmp(6));
        // The body and the inner header read the stepped counter itself.
        assert!(matches!(f.insts[10], Inst::StoreLocal { value: 6, .. }));
        assert!(matches!(&f.insts[3], Inst::Phi { incoming, .. } if incoming.contains(&(6, 6))));
    }

    /// The merge b4 is the header of a loop in a loop. b2's 0 decides its
    /// test, but would enter the body b5 past it, and b3's value does not:
    /// two ways into one loop.
    #[test]
    fn an_entry_of_an_inner_loop_keeps_its_header() {
        let mut f = fresh(
            vec![
                Inst::Imm(0),
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                phi(vec![(0, 0), (6, 8)]),
                less(2, 8),
                phi(vec![(2, 0), (3, 1), (5, 6)]),
                less(4, 16),
                plus_one(4),
                store(4),
                plus_one(2),
            ],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(
                    2..4,
                    Terminator::Bnz {
                        cond: 3,
                        target: 2,
                        fall_through: 7,
                    },
                ),
                block(
                    4..4,
                    Terminator::Bnz {
                        cond: 1,
                        target: 3,
                        fall_through: 4,
                    },
                ),
                block(4..4, Terminator::Jmp(4)),
                block(
                    4..6,
                    Terminator::Bnz {
                        cond: 5,
                        target: 5,
                        fall_through: 6,
                    },
                ),
                block(6..7, Terminator::Jmp(4)),
                block(7..9, Terminator::Jmp(1)),
                block(9..9, Terminator::Return(Some(2))),
            ],
        );
        assert!(!run_one(&mut f));
        assert_eq!(
            f.blocks[2].terminator,
            Terminator::Bnz {
                cond: 1,
                target: 3,
                fall_through: 4,
            }
        );
    }

    /// b0 branches on `v0 test v1`; b3 merges v0 of b1 and v1 of b2, compares
    /// the result with v1 and returns it on either way.
    fn merged_then_compared(test: BinOp, then: BinOp) -> FunctionSsa {
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let compare = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        fresh(
            vec![
                param(0),
                param(1),
                compare(test, 0, 1),
                phi(vec![(1, 0), (2, 1)]),
                compare(then, 3, 1),
                store(3),
            ],
            vec![
                block(
                    0..3,
                    Terminator::Bnz {
                        cond: 2,
                        target: 1,
                        fall_through: 2,
                    },
                ),
                block(3..3, Terminator::Jmp(3)),
                block(3..3, Terminator::Jmp(3)),
                block(
                    3..5,
                    Terminator::Bnz {
                        cond: 4,
                        target: 4,
                        fall_through: 5,
                    },
                ),
                block(5..6, Terminator::Return(Some(3))),
                block(6..6, Terminator::Return(Some(1))),
            ],
        )
    }

    /// The smaller of two values is at most each of them; what the edges say
    /// of a test decides others in the same order, and those for equality. Of
    /// two edges that are decided the last one stays: the test it leads to has
    /// one outcome then.
    #[test]
    fn a_test_of_a_minimum_against_its_operands_is_decided() {
        let ends = |test, then| {
            let mut f = merged_then_compared(test, then);
            run_one(&mut f).then(|| [1, 2].map(|b| f.blocks[b].terminator))
        };
        let to = |a, b| Some([a, b].map(Terminator::Jmp));
        assert_eq!(ends(BinOp::Ult, BinOp::Ule), to(4, 3));
        assert_eq!(ends(BinOp::Ult, BinOp::Ugt), to(5, 3));
        assert_eq!(ends(BinOp::Lt, BinOp::Lt), to(4, 3));
        assert_eq!(ends(BinOp::Ult, BinOp::Ne), to(4, 3));
        // On the way through b1 v0 may be equal to v1, or less.
        assert_eq!(ends(BinOp::Ule, BinOp::Ult), to(3, 5));
        // A signed order says nothing about an unsigned one.
        assert_eq!(ends(BinOp::Lt, BinOp::Ult), to(3, 5));
        // Nor does a comparison of the low words about the whole.
        let mut f = merged_then_compared(BinOp::Ult, BinOp::Ule);
        f.cmp32 = vec![false, false, true, false, false, false].into();
        run_one(&mut f);
        assert_eq!(f.blocks[1].terminator, Terminator::Jmp(3));
    }

    /// A constant of the merge block that only the code for a failed test reads
    /// keeps no edge to the other successor.
    #[test]
    fn a_value_read_behind_one_successor_keeps_the_edges_to_it() {
        let moves = |read_in: usize| {
            let mut f = merged_then_compared(BinOp::Ult, BinOp::Ule);
            let stored = core::mem::replace(&mut f.insts[5], Inst::Imm(7));
            f.insts.push(stored);
            f.inst_src.push(Default::default());
            f.f32_values.push(false);
            for (b, insts) in [(3, 3..6), (4, 6..7), (5, 7..7)] {
                f.blocks[b].inst_range = insts;
            }
            f.blocks[read_in].terminator = Terminator::Return(Some(5));
            run_one(&mut f);
            f.blocks[1].terminator == Terminator::Jmp(4)
        };
        assert!(moves(5));
        assert!(!moves(4));
    }

    /// The body of a loop runs because the test held, which decides the next
    /// test only of an operand that stays the same: not of the counter, nor of
    /// a value that the header computes from it.
    #[test]
    fn a_test_of_the_iteration_before_is_not_the_next_one() {
        let decided = |tested: ValueId, next: ValueId| {
            let mut f = counted(0, 2);
            f.insts[3] = Inst::Extend {
                value: 2,
                kind: LoadKind::I32,
                nsw: false,
            };
            f.insts[4] = Inst::Binop {
                op: BinOp::Lt,
                lhs: tested,
                rhs: 1,
            };
            f.insts.push(plus_one(3));
            f.insts[2] = phi(vec![(0, 0), (2, next)]);
            f.blocks[1] = block(
                2..5,
                Terminator::Bnz {
                    cond: 4,
                    target: 2,
                    fall_through: 3,
                },
            );
            f.blocks[2] = block(5..6, Terminator::Jmp(1));
            let preds = predecessors(&f).to_lists();
            edge_compares(&f, &block_index(&f), &preds, (2, 1), 4)
        };
        assert_eq!(decided(3, 5), None);
        assert_eq!(decided(2, 5), None);
        assert_eq!(decided(3, 2), None);
        assert_eq!(decided(2, 2), Some(true));
    }

    /// The flag v3 is 1 on the way into the loop and 0 on the way back. b2
    /// takes the counter as it is, b3 steps it, and b4 tests what they merge.
    fn first_differs(first_ends: Terminator) -> FunctionSsa {
        fresh(
            vec![
                Inst::Imm(1),
                Inst::Imm(0),
                Inst::Imm(5),
                phi(vec![(0, 0), (5, 1)]),
                phi(vec![(0, 2), (5, 8)]),
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 4,
                    rhs_imm: 3,
                },
                phi(vec![(2, 4), (3, 5)]),
                less(6, 16),
                plus_one(6),
                store(8),
            ],
            vec![
                block(0..3, Terminator::Jmp(1)),
                block(
                    3..5,
                    Terminator::Bnz {
                        cond: 3,
                        target: 2,
                        fall_through: 3,
                    },
                ),
                block(5..5, first_ends),
                block(5..6, Terminator::Jmp(4)),
                block(
                    6..8,
                    Terminator::Bnz {
                        cond: 7,
                        target: 5,
                        fall_through: 6,
                    },
                ),
                block(8..10, Terminator::Jmp(1)),
                block(10..10, Terminator::Return(Some(6))),
            ],
        )
    }

    #[test]
    fn a_loop_that_tests_for_its_first_iteration_loses_the_test() {
        let mut f = first_differs(Terminator::Jmp(4));
        assert!(run_one(&mut f));
        assert_eq!(f.blocks[0].terminator, Terminator::Jmp(2));
        assert_eq!(f.blocks[5].terminator, Terminator::Jmp(3));
        assert!(super::super::prune_unreachable::run_one(&mut f));
        assert_eq!(f.blocks.len(), 6);
        // The first iteration takes the 5, each later one steps its counter.
        let is_first = |v| matches!(behind(&f, v), Inst::Imm(5));
        let is_step = |v| matches!(behind(&f, v), Inst::BinopI { rhs_imm: 3, .. });
        assert!(f.insts.iter().any(|i| match i {
            Inst::Phi { incoming, .. } if incoming.len() == 2 =>
                incoming.iter().any(|i| is_first(i.1)) && incoming.iter().any(|i| is_step(i.1)),
            _ => false,
        }));
    }

    #[test]
    fn a_test_that_some_iteration_needs_stays_in_the_loop() {
        // The way back brings the parameter instead of a constant.
        let mut f = first_differs(Terminator::Jmp(4));
        f.insts[1] = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        assert!(!run_one(&mut f));
        // Without the test the first iteration would go on at one of two blocks
        // of the loop.
        let two_ways = Terminator::Bnz {
            cond: 2,
            target: 4,
            fall_through: 3,
        };
        assert!(!run_one(&mut first_differs(two_ways)));
    }

    #[test]
    fn a_float_read_past_the_loop_keeps_the_entry() {
        // b1 carries the counter v2 and a double v3 whose entry value is the
        // bit pattern of 1.0, an integer-file constant.
        let f = |ret: ValueId| {
            fresh(
                vec![
                    Inst::Imm(20),
                    Inst::Imm(0x3FF0_0000_0000_0000),
                    phi(vec![(0, 0), (2, 5)]),
                    Inst::Phi {
                        incoming: vec![(0, 1), (2, 3)],
                        kind: LoadKind::F64,
                    },
                    Inst::BinopI {
                        op: BinOp::Lt,
                        lhs: 2,
                        rhs_imm: 16,
                    },
                    Inst::BinopI {
                        op: BinOp::Add,
                        lhs: 2,
                        rhs_imm: 1,
                    },
                ],
                vec![
                    block(0..2, Terminator::Jmp(1)),
                    block(
                        2..5,
                        Terminator::Bnz {
                            cond: 4,
                            target: 2,
                            fall_through: 3,
                        },
                    ),
                    block(5..6, Terminator::Jmp(1)),
                    block(6..6, Terminator::Return(Some(ret))),
                ],
            )
        };
        assert!(!run_one(&mut f(3)));
        assert!(run_one(&mut f(2)), "the counter reads alike");
    }

    #[test]
    fn a_loop_whose_test_writes_memory_keeps_its_entry() {
        let mut f = counted(20, 2);
        f.insts[4] = Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 2,
            kind: crate::badc_codegen::ir::StoreKind::I64,
            volatile: false,
            nsw: false,
        };
        f.blocks[1].inst_range = 2..5;
        f.blocks[2] = block(5..5, Terminator::Jmp(1));
        f.insts[2] = phi(vec![(0, 0), (2, 2)]);
        assert!(!run_one(&mut f));
    }

    #[test]
    fn repeated_branch_across_side_effect_diamond_threads() {
        let mut f = fresh(
            vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 0,
                    rhs_imm: 0,
                },
                Inst::Imm(0),
                Inst::Imm(1),
            ],
            vec![
                block(
                    0..2,
                    Terminator::Bnz {
                        cond: 1,
                        target: 1,
                        fall_through: 2,
                    },
                ),
                block(2..2, Terminator::Jmp(2)),
                block(
                    2..2,
                    Terminator::Bnz {
                        cond: 1,
                        target: 3,
                        fall_through: 4,
                    },
                ),
                block(2..3, Terminator::Return(Some(2))),
                block(3..4, Terminator::Return(Some(3))),
            ],
        );
        assert!(run_one(&mut f));
        assert_eq!(
            f.blocks[0].terminator,
            Terminator::Bnz {
                cond: 1,
                target: 1,
                fall_through: 4,
            }
        );
        assert_eq!(f.blocks[1].terminator, Terminator::Jmp(3));
        assert!(super::super::prune_unreachable::run_one(&mut f));
        assert_eq!(f.blocks.len(), 4);
    }
}
