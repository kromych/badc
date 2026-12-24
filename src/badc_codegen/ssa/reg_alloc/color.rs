//! Greedy coloring of coalesced classes on a value interference graph.
use super::super::{liveness, loop_saves};
use super::{AllocationStats, NodeConstraints, Place, RegBanks, ValueId, VecWidth};
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

/// Result of coloring the interference graph. Which of the colored
/// registers the emitted code actually writes is decided by `allocate`,
/// which reads the final use counts the coloring cannot know.
pub(super) struct Coloring {
    /// Placement per value. Non-root values inherit their root's
    /// placement; nodes with no constraint stay `Place::None`.
    pub places: Vec<Place>,
    pub spill_count: u32,
    /// Per node: in a caller-saved register saved around the calls it
    /// crosses.
    pub saved: Vec<bool>,
    /// `(loop, node)`: a node whose register is saved around a loop
    /// ([`loop_saves`]).
    pub loop_saved: Vec<(u32, ValueId)>,
}

/// Values of each congruence class, keyed by the class root and laid
/// out CSR: row `r` is `values[offsets[r]..offsets[r + 1]]`, ascending.
fn class_members(node_of: &[ValueId]) -> (Vec<u32>, Vec<ValueId>) {
    let n = node_of.len();
    let mut offsets = vec![0u32; n + 1];
    for &r in node_of {
        offsets[r as usize + 1] += 1;
    }
    for i in 0..n {
        offsets[i + 1] += offsets[i];
    }
    let mut cursor = offsets[..n].to_vec();
    let mut values = vec![0 as ValueId; n];
    for (v, &r) in node_of.iter().enumerate() {
        values[cursor[r as usize] as usize] = v as ValueId;
        cursor[r as usize] += 1;
    }
    (offsets, values)
}

/// Only forbidden registers change between attempts. Membership, hints,
/// widths and ordering by spill cost stay fixed for this allocation.
pub(super) struct ColorPlan {
    memb_off: Vec<u32>,
    memb_val: Vec<ValueId>,
    hint_of: Vec<u8>,
    units_of: Vec<u8>,
    pub(super) order: Vec<usize>,
}

impl ColorPlan {
    pub(super) fn new(
        node_of: &[ValueId],
        constraints: &[Option<NodeConstraints>],
        weights: &[u64],
    ) -> Self {
        // `interference` is over individual values, so a node's neighboring
        // nodes are its members' neighbors mapped through `node_of`. Members
        // by root, CSR, so the walk is one pass over the node's own rows
        // rather than a second graph built over the roots.
        let (memb_off, memb_val) = class_members(node_of);
        // What the neighbor scan reads of another node, packed apart from the
        // constraints so the scan stays in cache: an uncolored node's hint with
        // its bank in the top bit, a spilled node's slot count.
        let (hint_of, units_of): (Vec<u8>, Vec<u8>) = (constraints.iter())
            .map(|c| match c {
                Some(c) => (
                    c.hint.map_or(NO_HINT, |h| h | u8::from(c.is_fp) << 7),
                    c.wide.units() as u8,
                ),
                None => (NO_HINT, 1),
            })
            .unzip();
        Self {
            memb_off,
            memb_val,
            hint_of,
            units_of,
            order: color_order(constraints, weights),
        }
    }
}

pub(super) fn color_order(constraints: &[Option<NodeConstraints>], weights: &[u64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..constraints.len())
        .filter(|&i| constraints[i].is_some())
        .collect();
    if !weights.is_empty() {
        order.sort_unstable_by(|&a, &b| weights[b].cmp(&weights[a]).then(a.cmp(&b)));
    }
    order
}

pub(super) enum ColorReason {
    Initial,
    Density,
    Callee,
    Asm,
}

/// Only the roots touched by scratch and assembly reservations need clearing.
#[derive(Default)]
pub(super) struct RetryMasks {
    roots: Vec<u64>,
    touched: Vec<usize>,
    pub(super) withheld: [u64; 2],
}

impl RetryMasks {
    pub(super) fn reset(&mut self) {
        for node in self.touched.drain(..) {
            self.roots[node] = 0;
        }
        self.withheld = [0; 2];
    }

    pub(super) fn forbid(&mut self, node: usize, bits: u64) {
        if bits == 0 {
            return;
        }
        if node >= self.roots.len() {
            self.roots.resize(node + 1, 0);
        }
        if self.roots[node] == 0 {
            self.touched.push(node);
        }
        self.roots[node] |= bits;
    }

    fn mask(&self, node: usize, fp: bool) -> u64 {
        self.withheld[usize::from(fp)] | self.roots.get(node).copied().unwrap_or(0)
    }
}

/// Scratch never escapes into a coloring. Each attempt starts uncolored,
/// and the marking arrays use a fresh stamp per node across attempts.
pub(super) struct ColorWork {
    pub(super) stats: AllocationStats,
    color: Vec<Place>,
    slot_used: Vec<u32>,
    holder_seen: Vec<u32>,
    holders: Vec<(u8, ValueId)>,
    spare: Option<Coloring>,
    stamp: u32,
}

impl ColorWork {
    pub(super) fn new(n: usize) -> Self {
        Self {
            stats: AllocationStats::default(),
            color: vec![Place::None; n],
            slot_used: vec![0; 2 * n + 2],
            holder_seen: vec![0; n],
            holders: Vec::new(),
            spare: None,
            stamp: 0,
        }
    }

    /// Only a candidate that cannot win can give up its buffers.
    pub(super) fn recycle(&mut self, candidate: Coloring) {
        self.spare = Some(candidate);
    }

    fn begin(&mut self, nodes: usize) {
        if self.stats.colorings != 0 {
            self.color.fill(Place::None);
        }
        self.stats.colorings += 1;
        if u32::MAX - self.stamp < nodes as u32 {
            self.holder_seen.fill(0);
            self.slot_used.fill(0);
            self.stamp = 0;
        }
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn color_once(
    interference: &liveness::Interference,
    node_of: &[ValueId],
    constraints: &[Option<NodeConstraints>],
    banks: &RegBanks,
    max_gpr: usize,
    max_fpr: usize,
    no_slot_share: bool,
    weights: &[u64],
    apart: &[Vec<ValueId>],
    loops: Option<&loop_saves::LoopSaves<'_>>,
) -> Coloring {
    let plan = ColorPlan::new(node_of, constraints, weights);
    color_graph(
        interference,
        node_of,
        constraints,
        banks,
        max_gpr,
        max_fpr,
        no_slot_share,
        &plan,
        &mut ColorWork::new(node_of.len()),
        &RetryMasks::default(),
        &plan.order,
        apart,
        loops,
    )
}

/// Assign a register or spill slot to every constrained node so that
/// no two interfering nodes share a register, then propagate each
/// node's placement to its class members. Greedy coloring: nodes are
/// processed in the selected use-weight or density order, with ties
/// broken by ascending node id for host-independent output. A node takes its hint when bank-legal, free and
/// outside its `avoid` set, otherwise the first in bank order of the free
/// registers its `follow` nodes hold or are hinted to, otherwise a
/// caller-saved register (to avoid a prologue save) unless it must be
/// callee-saved -- one outside its `avoid` set and apart from its `apart`
/// neighbors (their registers, or the hints of those not yet colored) when
/// one is free, else its hint -- otherwise a callee-saved register, and
/// spills when its bank offers no free register. Because the coldest
/// remaining node is colored last, it is the one left to spill when a
/// bank fills. `interference` (built from CFG liveness) is the sole
/// source of conflicts, so a value live across a back-edge passthrough
/// block is never given a register that block reuses; it holds the
/// relation over individual values, and a node's conflicts are its
/// members' rows mapped through `node_of`.
#[allow(clippy::too_many_arguments)]
pub(super) fn color_graph(
    interference: &liveness::Interference,
    node_of: &[ValueId],
    constraints: &[Option<NodeConstraints>],
    banks: &RegBanks,
    max_gpr: usize,
    max_fpr: usize,
    no_slot_share: bool,
    plan: &ColorPlan,
    work: &mut ColorWork,
    masks: &RetryMasks,
    order: &[usize],
    apart: &[Vec<ValueId>],
    loops: Option<&loop_saves::LoopSaves<'_>>,
) -> Coloring {
    let n = node_of.len();
    work.begin(order.len());
    let ColorPlan {
        memb_off,
        memb_val,
        hint_of,
        units_of,
        ..
    } = plan;
    let ColorWork {
        color,
        slot_used,
        holder_seen,
        holders,
        ..
    } = work;
    let (mut places, mut saved) = match work.spare.take() {
        Some(old) => (old.places, old.saved),
        None => (Vec::new(), Vec::new()),
    };
    saved.clear();
    saved.resize(n, false);
    // Callee-saved registers some node holds, by bank: the prologue saves
    // each once, so another node takes it at no further cost.
    let mut opened = [0u64; 2];
    let mut loop_saved = RegionSaves::default();
    let mut spill_count: u32 = 0;
    for &node in order {
        let Some(mut c) = constraints[node] else {
            continue;
        };
        c.forbid |= masks.mask(node, c.is_fp);
        work.stamp += 1;
        let stamp = work.stamp;
        let members = &memb_val[memb_off[node] as usize..memb_off[node + 1] as usize];
        let marks = NeighborMarks {
            interference,
            node_of,
            color,
            hint_of,
            units_of,
        };
        let (mut forbidden, hinted) = marks.scan(members, node, c.is_fp, slot_used, stamp);
        // Registers excluded beyond interference: the incoming argument
        // registers of later same-bank `ParamRef`s whose values are still
        // live at this node's definition. The forbid mask is in this
        // node's bank (set only for matching `is_fp`).
        forbidden |= c.forbid;
        // What only the calls the node crosses rule out, which a save
        // around each of them gives back.
        let unsaved = forbidden;
        forbidden |= c.call_forbid;
        // Bank size cap: BADC_MAX_GPR / BADC_MAX_FPR truncate each bank
        // to raise register pressure across the suite. Off (usize::MAX)
        // by default. The first `max` entries of each bank are kept so a
        // single value still has a non-empty palette to spill out of.
        let cap = if c.is_fp { max_fpr } else { max_gpr };
        let (callee_full, caller_full) = if c.is_fp {
            (&banks.callee_fprs[..], &banks.caller_fprs[..])
        } else {
            (&banks.callee_gprs[..], &banks.caller_gprs[..])
        };
        // A callee-saved register of a low64-only convention keeps just
        // its low 64 bits across a call, so a 128-bit value live across
        // one spills; Win64 saves the whole xmm register and takes it, but
        // no convention keeps a ymm register's upper half.
        let low64 = banks.callee_fpr_low64_only;
        let callee = if c.is_fp
            && c.must_callee
            && (c.wide >= VecWidth::V256 || (c.wide == VecWidth::V128 && low64))
        {
            &callee_full[..0]
        } else {
            &callee_full[..callee_full.len().min(cap)]
        };
        let caller = &caller_full[..caller_full.len().min(cap)];
        let free = |r: u8| (forbidden >> r) & 1 == 0;
        // A callee-saved register another node holds: the prologue saves it
        // once, so this node takes it at no further cost.
        let open = |r: &u8| free(*r) && (opened[usize::from(c.is_fp)] >> *r) & 1 != 0;
        let mut avoid = c.avoid | hinted;
        for &o in apart.get(node).map_or(&[][..], Vec::as_slice) {
            match (color[o as usize], constraints[o as usize]) {
                (Place::IntReg(r), _) if !c.is_fp => avoid |= 1 << r,
                (Place::FpReg(r), _) if c.is_fp => avoid |= 1 << r,
                (Place::None, Some(oc)) if oc.is_fp == c.is_fp => {
                    avoid |= oc.hint.map_or(0, |h| 1 << h);
                }
                _ => {}
            }
        }
        let legal =
            |r: u8| free(r) && (callee.contains(&r) || (!c.must_callee && caller.contains(&r)));
        let hint = c.hint.filter(|&h| legal(h));
        let followed = c.follow.iter().flatten().fold(0u64, |m, &o| {
            let r = match (color[o as usize], constraints[o as usize]) {
                (Place::IntReg(r), _) if !c.is_fp => Some(r),
                (Place::FpReg(r), _) if c.is_fp => Some(r),
                (Place::None, Some(oc)) if oc.is_fp == c.is_fp => oc.hint,
                _ => None,
            };
            r.filter(|&r| legal(r) && (avoid >> r) & 1 == 0)
                .map_or(m, |r| m | 1 << r)
        });
        let follow = caller
            .iter()
            .chain(callee)
            .copied()
            .find(|&r| (followed >> r) & 1 != 0);
        let pick = hint
            .filter(|&h| (c.avoid >> h) & 1 == 0)
            .or(follow)
            .or_else(|| {
                let kept = |r: &u8| free(*r) && (avoid >> *r) & 1 == 0;
                (!c.must_callee)
                    .then(|| caller.iter().copied().find(kept))
                    .flatten()
            })
            .or_else(|| {
                let kept = |r: &u8| free(*r) && (avoid >> *r) & 1 == 0;
                (c.loop_avoid != 0)
                    .then(|| callee.iter().copied().find(kept))
                    .flatten()
            })
            .or(hint)
            .or_else(|| {
                if c.must_callee {
                    // An open callee-saved register, else a new one unless
                    // saving a caller-saved register around the calls costs
                    // less than the save and restore it takes per call of
                    // the function, which the spill fallback weighs.
                    let saves = c.save_cost > 0
                        && c.save_cost < banks.open_cost
                        && c.save_cost < c.spill_cost
                        && caller.iter().any(|&r| (unsaved >> r) & 1 == 0);
                    callee.iter().copied().find(open).or_else(|| {
                        (!saves && (c.spill_cost == 0 || c.spill_cost >= banks.open_cost))
                            .then(|| callee.iter().copied().find(|&r| free(r)))
                            .flatten()
                    })
                } else {
                    caller.iter().copied().find(|&r| free(r)).or_else(|| {
                        callee.iter().copied().find(open).or_else(|| {
                            (c.spill_cost == 0 || c.spill_cost >= banks.open_cost)
                                .then(|| callee.iter().copied().find(|&r| free(r)))
                                .flatten()
                        })
                    })
                }
            });
        // Left to spill, a node crossing calls whose saves cost less than
        // its spill takes a caller-saved register saved around them.
        let pick = pick.or_else(|| {
            if c.save_cost == 0 || c.save_cost >= c.spill_cost {
                return None;
            }
            // Its own hint first -- a parameter stays in its argument
            // register -- unless an instruction it lives across writes it,
            // then one no neighbor is hinted to, then any.
            let savable = |r: &u8| caller.contains(r) && (unsaved >> *r) & 1 == 0;
            let r = (c.hint.filter(|h| savable(h) && (c.avoid >> h) & 1 == 0))
                .or_else(|| {
                    caller
                        .iter()
                        .copied()
                        .find(|&r| savable(&r) && (avoid >> r) & 1 == 0)
                })
                .or_else(|| caller.iter().copied().find(savable))?;
            saved[node] = true;
            Some(r)
        });
        // Left to spill, a node lying in a loop or a branch arm takes a
        // register only values living through the region hold, saved around
        // it or a region around it, when the saves cost less than its spill.
        let pick = pick.or_else(|| {
            let info = loops?;
            let inner = info.inside(node as ValueId)?;
            // A callee-saved register no value holds yet costs its opening,
            // unless the coloring is repeated without it when its holders
            // cost less.
            let mut base = [0u64; 64];
            for &r in callee.iter().filter(|_| !banks.withholds) {
                if (opened[usize::from(c.is_fp)] >> r) & 1 == 0 {
                    base[r as usize] = banks.open_cost;
                }
            }
            // The registers that may yet take the node at a cost under
            // `limit`: holders only add to a cost or block a register.
            let unsaved = c.forbid | c.call_forbid;
            let open = |limit: u64| {
                (caller.iter().filter(|_| !c.must_callee))
                    .chain(callee)
                    .filter(|&&r| (unsaved >> r) & 1 == 0 && base[r as usize] < limit)
                    .fold(0u64, |m, &r| m | 1 << r)
            };
            if open(c.spill_cost.max(c.level_cost)) == 0 {
                return None;
            }
            holders.clear();
            for &m in &memb_val[memb_off[node] as usize..memb_off[node + 1] as usize] {
                for &nb in interference.neighbors(m) {
                    let root = node_of[nb as usize];
                    let r = match color[root as usize] {
                        Place::IntReg(r) if !c.is_fp => r,
                        Place::FpReg(r) if c.is_fp => r,
                        _ => continue,
                    };
                    if root as usize != node && holder_seen[root as usize] != stamp {
                        holder_seen[root as usize] = stamp;
                        holders.push((r, root));
                    }
                }
            }
            let mut best: Option<(u64, u32, u8)> = None;
            for l in info.chain(inner) {
                let span = info.span(l);
                let limit = if info.is_loop(l) {
                    c.spill_cost
                } else {
                    c.level_cost
                };
                let mut cost = base;
                let mut blocked = [false; 64];
                for (r, b) in blocked.iter_mut().enumerate() {
                    *b = (unsaved >> r) & 1 != 0;
                }
                // A region whose registers all cost at least the best found
                // so far changes nothing, so its holders stop counting once
                // none is left under that.
                let bound = best.map_or(limit, |(b, _, _)| b.min(limit));
                let mut left = open(bound);
                for &(r, root) in holders.iter() {
                    if left == 0 {
                        break;
                    }
                    // A value saved around calls stores and reloads its
                    // register at each, also inside the region.
                    if saved[root as usize] {
                        blocked[r as usize] = true;
                        left &= !(1 << r);
                        continue;
                    }
                    if loop_saved.around(root, span) {
                        continue;
                    }
                    match info.save_cost(l, root) {
                        Some(t) => cost[r as usize] = cost[r as usize].saturating_add(t),
                        None => blocked[r as usize] = true,
                    }
                    if blocked[r as usize] || cost[r as usize] >= bound {
                        left &= !(1 << r);
                    }
                }
                let found = (caller.iter().filter(|_| !c.must_callee))
                    .chain(callee)
                    .copied()
                    .filter(|&r| !blocked[r as usize])
                    .min_by_key(|&r| cost[r as usize])
                    .filter(|&r| cost[r as usize] < limit);
                if let Some(r) = found
                    && best.is_none_or(|(b, _, _)| cost[r as usize] < b)
                {
                    best = Some((cost[r as usize], l, r));
                }
            }
            let (_, l, r) = best?;
            for &(_, root) in holders.iter().filter(|&&(hr, _)| hr == r) {
                if !loop_saved.around(root, info.span(l)) {
                    loop_saved.save(root, l, info.span(l));
                }
            }
            Some(r)
        });
        if let Some(r) = pick.filter(|r| callee.contains(r)) {
            opened[usize::from(c.is_fp)] |= 1 << r;
        }
        color[node] = match pick {
            Some(r) if c.is_fp => Place::FpReg(r),
            Some(r) => Place::IntReg(r),
            None => {
                // Reuse the lowest existing slot held by no interfering
                // neighbor; allocate a fresh slot only when every one
                // collides. Two values share a slot only when no
                // interference edge joins them -- i.e. they are never
                // simultaneously live -- so the slot holds at most one
                // live value at any point. Edges are bidirectional, so a
                // later-colored value that interferes excludes this
                // slot, preserving distinct storage for live ranges that
                // overlap.
                //
                // `no_slot_share` (the caller invokes a returns-twice
                // function): liveness no longer bounds slot lifetime. A
                // value dead on the first-return path is still read
                // after the second return -- C99 7.13.2.1p3 for setjmp,
                // and under vfork the child's writes land on the
                // parent's shared stack -- so every value gets a
                // dedicated slot.
                let units = c.wide.units();
                let slot_free = |s: u32| {
                    (s..s + units).all(|u| u >= spill_count || slot_used[u as usize] != stamp)
                };
                let slot = if no_slot_share {
                    None
                } else {
                    (0..spill_count).find(|&s| slot_free(s))
                }
                .unwrap_or(spill_count);
                spill_count = spill_count.max(slot + units);
                Place::Spill(slot)
            }
        };
    }

    places.clear();
    places.extend(node_of.iter().map(|&root| {
        let i = root as usize;
        if constraints[i].is_some() {
            color[i]
        } else {
            Place::None
        }
    }));
    Coloring {
        places,
        spill_count,
        saved,
        loop_saved: loop_saved.into_list(),
    }
}

/// What the neighbor scan reads, apart from the coloring's other state so
/// that the scan's loop keeps them in registers.
struct NeighborMarks<'a> {
    interference: &'a liveness::Interference,
    node_of: &'a [ValueId],
    color: &'a [Place],
    hint_of: &'a [u8],
    units_of: &'a [u8],
}

impl NeighborMarks<'_> {
    /// The registers of `node`'s bank its colored neighbors hold, one bit
    /// each, and the hints of those still to be colored: a node that cannot
    /// take its own hint leaves those registers to them. A spill slot is 8
    /// bytes shared by both banks (a 128-bit value holds two), so a slot a
    /// neighbor holds is marked with `stamp` in `slot_used`.
    #[inline(never)]
    fn scan(
        &self,
        members: &[ValueId],
        node: usize,
        is_fp: bool,
        slot_used: &mut [u32],
        stamp: u32,
    ) -> (u64, u64) {
        let (mut forbidden, mut hinted) = (0u64, 0u64);
        for &m in members {
            for &nb in self.interference.neighbors(m) {
                let root = self.node_of[nb as usize] as usize;
                if root == node {
                    continue;
                }
                match self.color[root] {
                    Place::IntReg(r) if !is_fp => forbidden |= 1 << r,
                    Place::FpReg(r) if is_fp => forbidden |= 1 << r,
                    Place::Spill(s) => {
                        for u in s..s + u32::from(self.units_of[root]) {
                            slot_used[u as usize] = stamp;
                        }
                    }
                    Place::None => {
                        let h = self.hint_of[root];
                        if h != NO_HINT && (h >> 7 != 0) == is_fp {
                            hinted |= 1 << (h & 0x3f);
                        }
                    }
                    _ => {}
                }
            }
        }
        (forbidden, hinted)
    }
}

/// The values the colorer saved around regions, in the order it saved
/// them. The regions one value is saved around are disjoint -- a save
/// around a region replaces those inside it, and none is made inside
/// another -- so they are kept by the start of their preorder spans: the
/// one holding a region is the last to start at or before it.
#[derive(Default)]
struct RegionSaves {
    list: Vec<(u32, ValueId)>,
    dropped: Vec<bool>,
    /// Only saved nodes need entries. Order by node, then by span start.
    spans: BTreeMap<(ValueId, u32), (u32, usize)>,
}

impl RegionSaves {
    /// Whether `node` is saved around the region of preorder span
    /// `(at, _)` or one holding it.
    fn around(&self, node: ValueId, (at, _): (u32, u32)) -> bool {
        self.spans
            .range((node, 0)..=(node, at))
            .next_back()
            .is_some_and(|(_, &(end, _))| at < end)
    }

    /// Saves `node` around region `l`, of span `(a, b)`, in place of its
    /// saves inside it.
    fn save(&mut self, node: ValueId, l: u32, (a, b): (u32, u32)) {
        while let Some((&k, &(_, i))) = self.spans.range((node, a)..(node, b)).next() {
            self.spans.remove(&k);
            self.dropped[i] = true;
        }
        self.spans.insert((node, a), (b, self.list.len()));
        self.list.push((l, node));
        self.dropped.push(false);
    }

    fn into_list(self) -> Vec<(u32, ValueId)> {
        (self.list.into_iter().zip(self.dropped))
            .filter_map(|(save, dropped)| (!dropped).then_some(save))
            .collect()
    }
}

/// [`color_graph`]'s packed hint of a node with none.
const NO_HINT: u8 = u8::MAX;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retries_match_fresh_coloring_across_stamp_rollover() {
        use super::super::tests::{fp_node, int_node, tiny_banks};
        let n = 30;
        let nodes = (0..n as ValueId).collect::<Vec<_>>();
        let costs = vec![1; n];
        let apart = vec![Vec::new(); n];
        let banks = tiny_banks();
        let base: Vec<_> = (0..n)
            .map(|i| match i % 5 {
                0 => fp_node(false, true),
                _ => int_node(false, Some(i as u8 % 2)),
            })
            .collect();
        let plan = ColorPlan::new(&nodes, &base, &costs);
        let mut work = ColorWork::new(n);
        let mut masks = RetryMasks::default();
        for step in 0..12 {
            let edges = (0..n)
                .flat_map(|a| {
                    (a + 1..n).filter_map(move |b| {
                        ((a * 13 + b * 11 + step) % 7 < 4).then_some((a as u32, b as u32))
                    })
                })
                .collect::<Vec<_>>();
            let graph = liveness::Interference::from_edges(n, &edges);
            masks.reset();
            let mut copy = base.clone();
            if step % 3 != 0 {
                masks.forbid(step, 1);
                masks.forbid(step, 2);
                masks.withheld[0] = 1 << 20;
                for (i, c) in copy.iter_mut().enumerate() {
                    let c = c.as_mut().unwrap();
                    if !c.is_fp {
                        c.forbid |= 1 << 20;
                    }
                    if i == step {
                        c.forbid |= 3;
                    }
                }
            }
            if step == 5 {
                work.stamp = u32::MAX - 1;
            }
            let separate = step % 2 == 0;
            let wanted = color_once(
                &graph, &nodes, &copy, &banks, 4, 2, separate, &costs, &apart, None,
            );
            let got = color_graph(
                &graph,
                &nodes,
                &base,
                &banks,
                4,
                2,
                separate,
                &plan,
                &mut work,
                &masks,
                &plan.order,
                &apart,
                None,
            );
            assert_eq!(got.places, wanted.places);
            assert_eq!(got.spill_count, wanted.spill_count);
            assert_eq!(got.saved, wanted.saved);
            assert_eq!(got.loop_saved, wanted.loop_saved);
            work.recycle(got);
        }
    }

    /// The saves kept by span answer as the list of every save does, over
    /// random region trees and save orders.
    #[test]
    fn region_saves_answer_as_the_list_of_saves() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % u64::from(n)) as u32
        };
        for _ in 0..200 {
            let regions = 1 + next(30) as usize;
            let parent: Vec<Option<usize>> = (0..regions)
                .map(|r| (r > 0 && next(4) != 0).then(|| next(r as u32) as usize))
                .collect();
            // Preorder spans, as the regions are numbered.
            let mut span = vec![(0u32, 0u32); regions];
            let mut clock = 0;
            fn visit(r: usize, parent: &[Option<usize>], span: &mut [(u32, u32)], clock: &mut u32) {
                span[r].0 = *clock;
                *clock += 1;
                for k in (0..parent.len()).filter(|&k| parent[k] == Some(r)) {
                    visit(k, parent, span, clock);
                }
                span[r].1 = *clock;
            }
            for r in (0..regions).filter(|&r| parent[r].is_none()) {
                visit(r, &parent, &mut span, &mut clock);
            }
            let encloses = |o: usize, l: usize| (span[o].0..span[o].1).contains(&span[l].0);
            let (mut saves, mut list) = (RegionSaves::default(), Vec::<(u32, ValueId)>::new());
            for _ in 0..60 {
                let (node, l) = (next(4), next(regions as u32));
                let want = list
                    .iter()
                    .any(|&(o, n)| n == node && encloses(o as usize, l as usize));
                assert_eq!(saves.around(node, span[l as usize]), want);
                if !want {
                    list.retain(|&(o, n)| !(n == node && encloses(l as usize, o as usize)));
                    list.push((l, node));
                    saves.save(node, l, span[l as usize]);
                }
            }
            assert_eq!(saves.into_list(), list);
        }
    }
}
