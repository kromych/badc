//! Bottom-up straight-line (SLP) vectorizer.
//!
//! Pairs isomorphic scalar operations rooted at adjacent non-volatile stores
//! within a basic block into whole-vector SSA instructions (`V128` / `V256` /
//! `V512`), sharing a memoized forest across store groups in the same block.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use super::Options;
use super::target_ops::{
    BinPlan, UnaryPlan, canonical_binop, const_splat_imm, find_fp_by_scalar_elem, gather_cost,
    is_commutative, lower_binop, lower_const_shift, lower_fma, lower_neg, slp_widths, splat_cost,
    vec_const_cost, vec_load_kind, vec_store_kind,
};
use crate::badc_codegen::ir::{
    BinOp, BlockId, FunctionSsa, Inst, LoadKind, NO_VALUE, ValueId, VecBits, VecLane,
};
use crate::badc_codegen::passes::byteload::resolve_base_offset;
use crate::badc_codegen::simd::{Addend, FOp, Form, Sem};
use crate::badc_codegen::ssa::alias::{Alias, Effect};
use crate::badc_codegen::ssa::operands::compute_use_counts;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};

const MAX_STORE_SPAN: u32 = 160;
const MAX_TREE_DEPTH: usize = 12;

pub(crate) fn run_one(func: &mut FunctionSsa, opts: &Options, objects: &[(i64, i64)]) -> usize {
    let mut vectorized_groups = 0usize;
    let n_blocks = func.blocks.len();
    // The function's facts hold until a block is rewritten.
    let mut facts = None;
    for b_idx in 0..n_blocks {
        vectorized_groups += run_block(func, b_idx as BlockId, opts, objects, &mut facts);
    }
    vectorized_groups
}

struct StoreSeed {
    stores: Vec<ValueId>,
    values: Vec<ValueId>,
    base: ValueId,
    disp: i32,
    lane: VecLane,
    bytes: u8,
    align: u8,
    pos_store: ValueId,
}

type NodeId = usize;

#[derive(Clone, Debug)]
enum NodeKind {
    Load {
        base: ValueId,
        disp: i32,
        align: u8,
        elem_load_kind: LoadKind,
    },
    Splat {
        value: ValueId,
    },
    Gather,
    Binary {
        plan: BinPlan,
        lhs: NodeId,
        rhs: NodeId,
    },
    Unary {
        plan: UnaryPlan,
        src: NodeId,
    },
    Simd {
        op: u32,
        imm: Option<u8>,
        vec_args: Vec<NodeId>,
        scalar_arg: Option<ValueId>,
    },
}

#[derive(Clone, Debug)]
struct SlpNode {
    lanes: Vec<ValueId>,
    lane: VecLane,
    bytes: u8,
    kind: NodeKind,
    pos: ValueId,
}

struct AcceptedSeed {
    stores: Vec<ValueId>,
    base: ValueId,
    disp: i32,
    bytes: u8,
    align: u8,
    pos_store: ValueId,
    root: NodeId,
}

struct ForestPlan {
    live_node: Vec<bool>,
    producer: Vec<Option<(NodeId, usize)>>,
    eliminated: Vec<bool>,
    needs_extract: Vec<bool>,
}

/// Reusable per-block buffers for [`analyze_forest`], reset only across the
/// instruction indices touched by each trial seed.
struct ForestScratch {
    producer: Vec<Option<(NodeId, usize)>>,
    store_replaced: Vec<bool>,
    vec_scalar_reads: Vec<u32>,
    eliminated: Vec<bool>,
    needs_extract: Vec<bool>,
    prod_vals: Vec<ValueId>,
    replaced_stores: Vec<ValueId>,
    scalar_read_vals: Vec<ValueId>,
}

impl ForestScratch {
    fn new(n_insts: usize) -> Self {
        Self {
            producer: vec![None; n_insts],
            store_replaced: vec![false; n_insts],
            vec_scalar_reads: vec![0; n_insts],
            eliminated: vec![false; n_insts],
            needs_extract: vec![false; n_insts],
            prod_vals: Vec::new(),
            replaced_stores: Vec::new(),
            scalar_read_vals: Vec::new(),
        }
    }

    fn reset(&mut self) {
        for v in self.prod_vals.drain(..) {
            let i = v as usize;
            self.producer[i] = None;
            self.eliminated[i] = false;
            self.needs_extract[i] = false;
        }
        for s in self.replaced_stores.drain(..) {
            self.store_replaced[s as usize] = false;
        }
        for v in self.scalar_read_vals.drain(..) {
            self.vec_scalar_reads[v as usize] = 0;
        }
    }

    fn add_scalar_read(&mut self, v: ValueId) {
        let slot = &mut self.vec_scalar_reads[v as usize];
        if *slot == 0 {
            self.scalar_read_vals.push(v);
        }
        *slot += 1;
    }
}

struct BlockCtx<'a, 'o> {
    func: &'a FunctionSsa,
    block: BlockId,
    first_non_phi: ValueId,
    end: ValueId,
    opts: &'a Options,
    facts: &'a mut Facts<'o>,
}

/// What the blocks of one function share: each value's readers and the
/// alias queries.
struct Facts<'o> {
    uses: alloc::sync::Arc<Vec<u32>>,
    block_of: Vec<BlockId>,
    users: Vec<Vec<ValueId>>,
    term_or_exit_used: Vec<bool>,
    alias: Alias<'o>,
}

impl<'o> Facts<'o> {
    fn new(func: &FunctionSsa, objects: &'o [(i64, i64)]) -> Self {
        let n = func.insts.len();
        let uses = compute_use_counts(func);
        let mut block_of = vec![BlockId::MAX; n];
        let mut users: Vec<Vec<ValueId>> = vec![Vec::new(); n];
        let mut term_or_exit_used = vec![false; n];
        for (b_i, blk) in func.blocks.iter().enumerate() {
            for pc in blk.inst_range.clone() {
                let u = pc as usize;
                block_of[u] = b_i as BlockId;
                if uses[u] == 0 && func.is_pure(&func.insts[u]) {
                    continue;
                }
                func.insts[u].for_each_operand(|op| {
                    if op != NO_VALUE
                        && let Some(list) = users.get_mut(op as usize)
                        && list.last() != Some(&pc)
                    {
                        list.push(pc);
                    }
                });
            }
            blk.terminator.for_each_operand(|op| {
                if op != NO_VALUE
                    && let Some(slot) = term_or_exit_used.get_mut(op as usize)
                {
                    *slot = true;
                }
            });
        }
        Facts {
            uses,
            block_of,
            users,
            term_or_exit_used,
            alias: Alias::new(func, objects),
        }
    }
}

impl BlockCtx<'_, '_> {
    fn is_f32(&self, v: ValueId) -> bool {
        self.func.is_f32(v)
    }

    fn is_dead_pure(&self, v: ValueId) -> bool {
        self.facts.uses.get(v as usize).copied().unwrap_or(0) == 0
            && self.func.is_pure(&self.func.insts[v as usize])
    }

    fn avail_pos(&self, v: ValueId) -> ValueId {
        if self.facts.block_of.get(v as usize).copied() == Some(self.block) {
            (v + 1).max(self.first_non_phi)
        } else {
            self.first_non_phi
        }
    }

    fn in_block_def(&self, v: ValueId, lane: VecLane) -> bool {
        if self.facts.block_of.get(v as usize).copied() != Some(self.block)
            || v < self.first_non_phi
        {
            return false;
        }
        if lane == VecLane::F32 && !self.is_f32(v) {
            return false;
        }
        if lane == VecLane::F64 && self.is_f32(v) {
            return false;
        }
        true
    }

    fn peel_for_lane(&self, mut v: ValueId, lane: VecLane) -> ValueId {
        if !lane.is_narrow_int() {
            return v;
        }
        while let Some(&Inst::Extend { value, kind, .. }) = self.func.insts.get(v as usize) {
            if kind.int_bytes().is_some_and(|b| b >= lane.bytes()) {
                v = value;
            } else {
                break;
            }
        }
        v
    }

    fn can_sink_stores(&mut self, stores: &[ValueId], pos_store: ValueId) -> bool {
        for &s_i in stores {
            if s_i >= pos_store {
                continue;
            }
            let Some(acc_s) = self.facts.alias.access(self.func, s_i, self.block) else {
                return false;
            };
            for u in (s_i + 1)..pos_store {
                if stores.contains(&u) || self.is_dead_pure(u) {
                    continue;
                }
                let inst = &self.func.insts[u as usize];
                if matches!(
                    inst,
                    Inst::Load { .. }
                        | Inst::LoadLocal { .. }
                        | Inst::LoadIndexed { .. }
                        | Inst::SegLoad { .. }
                ) {
                    let Some(acc_u) = self.facts.alias.access(self.func, u, self.block) else {
                        return false;
                    };
                    if !self.facts.alias.disjoint(self.func, &acc_s, &acc_u) {
                        return false;
                    }
                    continue;
                }
                if matches!(
                    inst,
                    Inst::Call { .. } | Inst::CallExt { .. } | Inst::CallIndirect { .. }
                ) {
                    return false;
                }
                match self.facts.alias.effect(self.func, u, self.block) {
                    Effect::None => {}
                    Effect::Write(acc_w) => {
                        if !self.facts.alias.disjoint(self.func, &acc_s, &acc_w) {
                            return false;
                        }
                    }
                    Effect::Call(..) | Effect::Unknown => return false,
                }
            }
        }
        true
    }

    fn can_hoist_loads(&mut self, loads: &[ValueId], pos_load: ValueId) -> bool {
        for &l_j in loads {
            if l_j <= pos_load {
                continue;
            }
            let Some(acc_l) = self.facts.alias.access(self.func, l_j, self.block) else {
                return false;
            };
            for u in pos_load..l_j {
                if self.is_dead_pure(u) {
                    continue;
                }
                match self.facts.alias.effect(self.func, u, self.block) {
                    Effect::None => {}
                    eff @ (Effect::Write(_) | Effect::Call(..)) => {
                        if !self.facts.alias.effect_disjoint(self.func, &acc_l, &eff) {
                            return false;
                        }
                    }
                    Effect::Unknown => return false,
                }
            }
        }
        true
    }
}

fn has_two_scalar_stores(func: &FunctionSsa, start: ValueId, end: ValueId) -> bool {
    let mut count = 0usize;
    for pc in start..end {
        if let Inst::Store {
            kind,
            volatile: false,
            pc_rel: false,
            ..
        } = func.insts[pc as usize]
            && VecLane::from_store_kind(kind).is_some()
        {
            count += 1;
            if count >= 2 {
                return true;
            }
        }
    }
    false
}

fn run_block<'o>(
    func: &mut FunctionSsa,
    block: BlockId,
    opts: &Options,
    objects: &'o [(i64, i64)],
    cache: &mut Option<Facts<'o>>,
) -> usize {
    let range = func.blocks[block as usize].inst_range.clone();
    if range.len() < 4 {
        return 0;
    }
    let mut first_non_phi = range.start;
    while first_non_phi < range.end
        && matches!(func.insts[first_non_phi as usize], Inst::Phi { .. })
    {
        first_non_phi += 1;
    }
    if range.end - first_non_phi < 4 || !has_two_scalar_stores(func, first_non_phi, range.end) {
        return 0;
    }

    let facts = cache.get_or_insert_with(|| Facts::new(func, objects));
    let mut ctx = BlockCtx {
        func,
        block,
        first_non_phi,
        end: range.end,
        opts,
        facts,
    };
    let seeds = collect_store_seeds(&mut ctx);
    if seeds.is_empty() {
        return 0;
    }

    let mut nodes: Vec<SlpNode> = Vec::new();
    let mut memo: BTreeMap<(VecLane, u8, Vec<ValueId>), NodeId> = BTreeMap::new();
    let mut accepted: Vec<AcceptedSeed> = Vec::new();
    let mut claimed_stores = vec![false; func.insts.len()];
    let mut scratch = ForestScratch::new(func.insts.len());
    let mut best_gain: i32 = 0;

    for seed in seeds {
        if seed.stores.iter().any(|&s| claimed_stores[s as usize]) {
            continue;
        }
        let mark_nodes = nodes.len();
        let root = build_tree(
            &mut ctx,
            &seed.values,
            seed.lane,
            seed.bytes,
            0,
            &mut nodes,
            &mut memo,
        );
        if nodes[root].pos > seed.pos_store {
            for n in nodes.drain(mark_nodes..) {
                memo.remove(&(n.lane, n.bytes, n.lanes));
            }
            continue;
        }
        accepted.push(AcceptedSeed {
            stores: seed.stores.clone(),
            base: seed.base,
            disp: seed.disp,
            bytes: seed.bytes,
            align: seed.align,
            pos_store: seed.pos_store,
            root,
        });
        let (live_node, next_gain) = analyze_forest(&ctx, &nodes, &accepted, &mut scratch);
        if next_gain > best_gain
            && cross_seed_motion_ok(&mut ctx, &nodes, &accepted, &live_node, mark_nodes)
        {
            for &s in &seed.stores {
                claimed_stores[s as usize] = true;
            }
            best_gain = next_gain;
        } else {
            accepted.pop();
            for n in nodes.drain(mark_nodes..) {
                memo.remove(&(n.lane, n.bytes, n.lanes));
            }
        }
    }

    if accepted.is_empty() {
        return 0;
    }
    let (live_node, _) = analyze_forest(&ctx, &nodes, &accepted, &mut scratch);
    let plan = ForestPlan {
        live_node,
        producer: scratch.producer,
        eliminated: scratch.eliminated,
        needs_extract: scratch.needs_extract,
    };
    let count = accepted.len();
    emit_forest(func, &nodes, &accepted, &plan);
    *cache = None;
    count
}

/// Check that moving the newly appended store group (`accepted.last()`) and
/// any newly added vector loads (`nid >= mark_nodes`) preserves relative order
/// with every potentially aliasing scalar in the accepted forest.
fn cross_seed_motion_ok(
    ctx: &mut BlockCtx<'_, '_>,
    nodes: &[SlpNode],
    accepted: &[AcceptedSeed],
    live_node: &[bool],
    mark_nodes: usize,
) -> bool {
    let Some((new_seed, prior)) = accepted.split_last() else {
        return true;
    };
    for sa in prior {
        let sa_before_sb = sa.pos_store < new_seed.pos_store;
        for &a in &sa.stores {
            for &b in &new_seed.stores {
                let reversed = if sa.pos_store == new_seed.pos_store {
                    true
                } else if sa_before_sb {
                    a > b
                } else {
                    a < b
                };
                if reversed {
                    let Some(acc_a) = ctx.facts.alias.access(ctx.func, a, ctx.block) else {
                        return false;
                    };
                    let Some(acc_b) = ctx.facts.alias.access(ctx.func, b, ctx.block) else {
                        return false;
                    };
                    if !ctx.facts.alias.disjoint(ctx.func, &acc_a, &acc_b) {
                        return false;
                    }
                }
            }
        }
    }

    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] || !matches!(node.kind, NodeKind::Load { .. }) {
            continue;
        }
        let seeds_to_check: &[AcceptedSeed] = if nid >= mark_nodes {
            accepted
        } else {
            core::slice::from_ref(new_seed)
        };
        for seed in seeds_to_check {
            let load_before_store = node.pos <= seed.pos_store;
            for &l in &node.lanes {
                for &s in &seed.stores {
                    let reversed = if load_before_store { l >= s } else { l <= s };
                    if reversed {
                        let Some(acc_l) = ctx.facts.alias.access(ctx.func, l, ctx.block) else {
                            return false;
                        };
                        let Some(acc_s) = ctx.facts.alias.access(ctx.func, s, ctx.block) else {
                            return false;
                        };
                        if !ctx.facts.alias.disjoint(ctx.func, &acc_l, &acc_s) {
                            return false;
                        }
                    }
                }
            }
        }
    }
    true
}

fn collect_store_seeds(ctx: &mut BlockCtx<'_, '_>) -> Vec<StoreSeed> {
    #[derive(Clone, Copy)]
    struct ScalarStore {
        id: ValueId,
        off: i64,
        value: ValueId,
        align: u8,
    }

    let mut groups: BTreeMap<(ValueId, VecLane), Vec<ScalarStore>> = BTreeMap::new();
    for pc in ctx.first_non_phi..ctx.end {
        if ctx.facts.uses[pc as usize] != 0 {
            continue;
        }
        let Inst::Store {
            addr,
            disp,
            value,
            kind,
            volatile: false,
            align,
            pc_rel: false,
        } = ctx.func.insts[pc as usize]
        else {
            continue;
        };
        let Some(lane) = VecLane::from_store_kind(kind) else {
            continue;
        };
        if lane == VecLane::F32 && !ctx.is_f32(value) {
            continue;
        }
        if lane == VecLane::F64 && ctx.is_f32(value) {
            continue;
        }
        let (base, off) = resolve_base_offset(ctx.func, addr, disp);
        groups.entry((base, lane)).or_default().push(ScalarStore {
            id: pc,
            off,
            value,
            align,
        });
    }

    // The free store at `off` that is nearest to the store `to`: a block can write
    // one location more than once.
    let nearest = |list: &[ScalarStore], used: &[bool], off: i64, to: ValueId| {
        let at = list.partition_point(|s| (s.off, s.id) < (off, to));
        let is_near = |&i: &usize| list[i].off == off && list[i].id.abs_diff(to) <= MAX_STORE_SPAN;
        let ahead = (0..at).rev().take_while(is_near).find(|&i| !used[i]);
        let behind = (at..list.len()).take_while(is_near).find(|&i| !used[i]);
        (ahead.into_iter().chain(behind)).min_by_key(|&i| list[i].id.abs_diff(to))
    };
    let mut seeds = Vec::new();
    for ((base, lane), mut list) in groups {
        let elem_w = i64::from(lane.bytes());
        if list.len() < 2 {
            continue;
        }
        list.sort_by_key(|s| (s.off, s.id));
        let widths = slp_widths(ctx.opts.target, ctx.opts.x86_features, lane);
        let mut used = vec![false; list.len()];
        for &vec_bytes in widths {
            let vf = usize::from(vec_bytes / lane.bytes());
            if vf < 2 || list.len() < vf {
                continue;
            }
            for i in 0..list.len() {
                let first = list[i];
                let Ok(disp32) = i32::try_from(first.off) else {
                    continue;
                };
                let lanes = (0..vf as i64).map(|k| match k {
                    0 => Some(i).filter(|&i| !used[i]),
                    _ => nearest(&list, &used, first.off.checked_add(k * elem_w)?, first.id),
                });
                let Some(lanes) = lanes.collect::<Option<Vec<usize>>>() else {
                    continue;
                };
                let stores: Vec<ValueId> = lanes.iter().map(|&k| list[k].id).collect();
                let values: Vec<ValueId> = lanes.iter().map(|&k| list[k].value).collect();
                let min_id = stores.iter().copied().min().unwrap_or(first.id);
                let max_id = stores.iter().copied().max().unwrap_or(first.id);
                if max_id - min_id > MAX_STORE_SPAN {
                    continue;
                }
                let a0 = match first.align {
                    0 => lane.bytes(),
                    align => align,
                };
                if ctx.opts.strict_align && a0 < vec_bytes {
                    continue;
                }
                if vf == 2 && has_unaligned_elem_stride(ctx.func, base, vec_bytes) {
                    continue;
                }
                let align = if a0 >= vec_bytes { 0 } else { a0 };
                if ctx.avail_pos(base) > max_id || !ctx.can_sink_stores(&stores, max_id) {
                    continue;
                }
                for k in lanes {
                    used[k] = true;
                }
                seeds.push(StoreSeed {
                    stores,
                    values,
                    base,
                    disp: disp32,
                    lane,
                    bytes: vec_bytes,
                    align,
                    pos_store: max_id,
                });
            }
        }
    }
    seeds.sort_by_key(|s| s.pos_store);
    seeds
}

fn has_unaligned_elem_stride(func: &FunctionSsa, addr: ValueId, vec_bytes: u8) -> bool {
    let vb = i64::from(vec_bytes);
    let check_mul = |term: ValueId| -> bool {
        match func.insts.get(term as usize) {
            Some(&Inst::Binop {
                op: BinOp::Mul,
                lhs,
                rhs,
            }) => match (func.insts.get(lhs as usize), func.insts.get(rhs as usize)) {
                (Some(&Inst::Imm(s)), _) | (_, Some(&Inst::Imm(s))) => s != 0 && s % vb != 0,
                _ => false,
            },
            Some(&Inst::BinopI {
                op: BinOp::Mul,
                rhs_imm: s,
                ..
            }) => s != 0 && s % vb != 0,
            _ => false,
        }
    };
    match func.insts.get(addr as usize) {
        Some(&Inst::Binop {
            op: BinOp::Add | BinOp::Sub,
            lhs,
            rhs,
        }) => check_mul(lhs) || check_mul(rhs),
        _ => false,
    }
}

fn all_distinct(lanes: &[ValueId]) -> bool {
    (0..lanes.len()).all(|i| !lanes[i + 1..].contains(&lanes[i]))
}

fn build_tree(
    ctx: &mut BlockCtx<'_, '_>,
    raw_lanes: &[ValueId],
    lane: VecLane,
    bytes: u8,
    depth: usize,
    nodes: &mut Vec<SlpNode>,
    memo: &mut BTreeMap<(VecLane, u8, Vec<ValueId>), NodeId>,
) -> NodeId {
    let lanes: Vec<ValueId> = raw_lanes
        .iter()
        .map(|&v| ctx.peel_for_lane(v, lane))
        .collect();
    let key = (lane, bytes, lanes.clone());
    if let Some(&existing) = memo.get(&key) {
        return existing;
    }

    let (kind, pos) = if lanes.iter().all(|&v| v == lanes[0]) {
        let v = lanes[0];
        (NodeKind::Splat { value: v }, ctx.avail_pos(v))
    } else if depth < MAX_TREE_DEPTH
        && all_distinct(&lanes)
        && lanes.iter().all(|&v| ctx.in_block_def(v, lane))
        && let Some(matched) = try_match_loads(ctx, &lanes, lane, bytes)
            .or_else(|| try_match_fma(ctx, &lanes, lane, bytes, depth, nodes, memo))
            .or_else(|| try_match_unary(ctx, &lanes, lane, bytes, depth, nodes, memo))
            .or_else(|| try_match_binary(ctx, &lanes, lane, bytes, depth, nodes, memo))
    {
        matched
    } else {
        let pos = lanes
            .iter()
            .map(|&v| ctx.avail_pos(v))
            .max()
            .unwrap_or(ctx.first_non_phi);
        (NodeKind::Gather, pos)
    };

    let id = nodes.len();
    nodes.push(SlpNode {
        lanes,
        lane,
        bytes,
        kind,
        pos,
    });
    memo.insert(key, id);
    id
}

fn try_match_loads(
    ctx: &mut BlockCtx<'_, '_>,
    lanes: &[ValueId],
    lane: VecLane,
    bytes: u8,
) -> Option<(NodeKind, ValueId)> {
    let Inst::Load {
        addr: a0,
        disp: d0,
        kind: lk0,
        volatile: false,
        align: al0,
        pc_rel: false,
    } = ctx.func.insts[lanes[0] as usize]
    else {
        return None;
    };
    if !lane.matches_load_kind(lk0) {
        return None;
    }
    let (base, off0) = resolve_base_offset(ctx.func, a0, d0);
    let disp = i32::try_from(off0).ok()?;
    let elem_w = i64::from(lane.bytes());
    for (k, &v) in lanes.iter().enumerate().skip(1) {
        let Inst::Load {
            addr,
            disp: d,
            kind: lk,
            volatile: false,
            pc_rel: false,
            ..
        } = ctx.func.insts[v as usize]
        else {
            return None;
        };
        if lk != lk0 {
            return None;
        }
        let (b_k, off_k) = resolve_base_offset(ctx.func, addr, d);
        if b_k != base || off_k != off0 + (k as i64) * elem_w {
            return None;
        }
    }
    let a_proven = if al0 == 0 { lane.bytes() } else { al0 };
    if ctx.opts.strict_align && a_proven < bytes {
        return None;
    }
    let align = if a_proven >= bytes { 0 } else { a_proven };
    let pos_load = *lanes.iter().min()?;
    if ctx.avail_pos(base) > pos_load || !ctx.can_hoist_loads(lanes, pos_load) {
        return None;
    }
    Some((
        NodeKind::Load {
            base,
            disp,
            align,
            elem_load_kind: lk0,
        },
        pos_load,
    ))
}

fn try_match_fma(
    ctx: &mut BlockCtx<'_, '_>,
    lanes: &[ValueId],
    lane: VecLane,
    bytes: u8,
    depth: usize,
    nodes: &mut Vec<SlpNode>,
    memo: &mut BTreeMap<(VecLane, u8, Vec<ValueId>), NodeId>,
) -> Option<(NodeKind, ValueId)> {
    let Inst::Fma {
        a: a0,
        b: b0,
        c: c0,
        neg_product,
        neg_addend,
    } = ctx.func.insts[lanes[0] as usize]
    else {
        return None;
    };
    let mut a_lanes = Vec::with_capacity(lanes.len());
    let mut b_lanes = Vec::with_capacity(lanes.len());
    let mut c_lanes = Vec::with_capacity(lanes.len());
    a_lanes.push(a0);
    b_lanes.push(b0);
    c_lanes.push(c0);

    for &v in &lanes[1..] {
        let Inst::Fma {
            a,
            b,
            c,
            neg_product: np,
            neg_addend: na,
        } = ctx.func.insts[v as usize]
        else {
            return None;
        };
        if np != neg_product || na != neg_addend {
            return None;
        }
        if a0 != b0 && ((b == a0 && a != a0) || (a == b0 && b != b0)) {
            a_lanes.push(b);
            b_lanes.push(a);
        } else {
            a_lanes.push(a);
            b_lanes.push(b);
        }
        c_lanes.push(c);
    }

    if !neg_addend {
        let base_sem = Sem::FloatFma(lane.bytes(), neg_product, Addend::Plus);
        if let Some(elem_op) =
            find_fp_by_scalar_elem(ctx.opts.target, base_sem, Form::VvvI, lane, bytes)
        {
            let a_same = a_lanes.iter().all(|&x| x == a_lanes[0]);
            let b_same = b_lanes.iter().all(|&x| x == b_lanes[0]);
            if b_same || a_same {
                let (vec_slice, scalar) = if b_same {
                    (&a_lanes[..], b_lanes[0])
                } else {
                    (&b_lanes[..], a_lanes[0])
                };
                let acc = build_tree(ctx, &c_lanes, lane, bytes, depth + 1, nodes, memo);
                let vec_arg = build_tree(ctx, vec_slice, lane, bytes, depth + 1, nodes, memo);
                let pos = nodes[acc]
                    .pos
                    .max(nodes[vec_arg].pos)
                    .max(ctx.avail_pos(scalar));
                return Some((
                    NodeKind::Simd {
                        op: elem_op,
                        imm: Some(0),
                        vec_args: vec![acc, vec_arg],
                        scalar_arg: Some(scalar),
                    },
                    pos,
                ));
            }
        }
    }

    let op = lower_fma(
        ctx.opts.target,
        ctx.opts.x86_features,
        lane,
        bytes,
        neg_product,
        neg_addend,
    )?;
    let acc = build_tree(ctx, &c_lanes, lane, bytes, depth + 1, nodes, memo);
    let a = build_tree(ctx, &a_lanes, lane, bytes, depth + 1, nodes, memo);
    let b = build_tree(ctx, &b_lanes, lane, bytes, depth + 1, nodes, memo);
    let pos = nodes[acc].pos.max(nodes[a].pos).max(nodes[b].pos);
    Some((
        NodeKind::Simd {
            op,
            imm: None,
            vec_args: vec![acc, a, b],
            scalar_arg: None,
        },
        pos,
    ))
}

fn try_match_unary(
    ctx: &mut BlockCtx<'_, '_>,
    lanes: &[ValueId],
    lane: VecLane,
    bytes: u8,
    depth: usize,
    nodes: &mut Vec<SlpNode>,
    memo: &mut BTreeMap<(VecLane, u8, Vec<ValueId>), NodeId>,
) -> Option<(NodeKind, ValueId)> {
    let (is_float, s0) = match ctx.func.insts[lanes[0] as usize] {
        Inst::Fneg(x) => (true, x),
        Inst::Neg(x) => (false, x),
        _ => return None,
    };
    let plan = lower_neg(
        ctx.opts.target,
        ctx.opts.x86_features,
        lane,
        bytes,
        is_float,
    )?;
    let mut src_lanes = Vec::with_capacity(lanes.len());
    src_lanes.push(s0);
    for &v in &lanes[1..] {
        match (is_float, &ctx.func.insts[v as usize]) {
            (true, &Inst::Fneg(x)) | (false, &Inst::Neg(x)) => src_lanes.push(x),
            _ => return None,
        }
    }
    let src = build_tree(ctx, &src_lanes, lane, bytes, depth + 1, nodes, memo);
    let pos = nodes[src].pos;
    Some((NodeKind::Unary { plan, src }, pos))
}

fn try_match_binary(
    ctx: &mut BlockCtx<'_, '_>,
    lanes: &[ValueId],
    lane: VecLane,
    bytes: u8,
    depth: usize,
    nodes: &mut Vec<SlpNode>,
    memo: &mut BTreeMap<(VecLane, u8, Vec<ValueId>), NodeId>,
) -> Option<(NodeKind, ValueId)> {
    if let Inst::BinopI {
        op,
        lhs: l0,
        rhs_imm: c0,
    } = ctx.func.insts[lanes[0] as usize]
        && matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru)
        && lanes[1..].iter().all(|&v| {
            matches!(
                ctx.func.insts[v as usize],
                Inst::BinopI { op: op_k, rhs_imm: c_k, .. } if op_k == op && c_k == c0
            )
        })
        && let Some((row, count)) =
            lower_const_shift(ctx.opts.target, ctx.opts.x86_features, lane, bytes, op, c0)
    {
        let mut src_lanes = Vec::with_capacity(lanes.len());
        src_lanes.push(l0);
        for &v in &lanes[1..] {
            if let Inst::BinopI { lhs, .. } = ctx.func.insts[v as usize] {
                src_lanes.push(lhs);
            }
        }
        let src = build_tree(ctx, &src_lanes, lane, bytes, depth + 1, nodes, memo);
        let pos = nodes[src].pos;
        return Some((
            NodeKind::Simd {
                op: row,
                imm: Some(count),
                vec_args: vec![src],
                scalar_arg: None,
            },
            pos,
        ));
    }

    let Inst::Binop {
        op: op0,
        lhs: l0,
        rhs: r0,
    } = ctx.func.insts[lanes[0] as usize]
    else {
        return None;
    };
    let op = canonical_binop(op0);
    let comm = is_commutative(op);
    let mut l_lanes = Vec::with_capacity(lanes.len());
    let mut r_lanes = Vec::with_capacity(lanes.len());
    l_lanes.push(l0);
    r_lanes.push(r0);
    for &v in &lanes[1..] {
        let Inst::Binop {
            op: op_k,
            lhs: l,
            rhs: r,
        } = ctx.func.insts[v as usize]
        else {
            return None;
        };
        if canonical_binop(op_k) != op {
            return None;
        }
        if comm && l0 != r0 && ((l == r0 && r != r0) || (r == l0 && l != l0)) {
            l_lanes.push(r);
            r_lanes.push(l);
        } else {
            l_lanes.push(l);
            r_lanes.push(r);
        }
    }

    if op == BinOp::Fmul {
        let base_sem = Sem::Float(FOp::Mul, lane.bytes(), false);
        if let Some(elem_op) =
            find_fp_by_scalar_elem(ctx.opts.target, base_sem, Form::VvI, lane, bytes)
        {
            let l_same = l_lanes.iter().all(|&x| x == l_lanes[0]);
            let r_same = r_lanes.iter().all(|&x| x == r_lanes[0]);
            if r_same || l_same {
                let (vec_slice, scalar) = if r_same {
                    (&l_lanes[..], r_lanes[0])
                } else {
                    (&r_lanes[..], l_lanes[0])
                };
                let vec_arg = build_tree(ctx, vec_slice, lane, bytes, depth + 1, nodes, memo);
                let pos = nodes[vec_arg].pos.max(ctx.avail_pos(scalar));
                return Some((
                    NodeKind::Simd {
                        op: elem_op,
                        imm: Some(0),
                        vec_args: vec![vec_arg],
                        scalar_arg: Some(scalar),
                    },
                    pos,
                ));
            }
        }
    }

    let plan = lower_binop(ctx.opts.target, ctx.opts.x86_features, lane, bytes, op)?;
    let lhs = build_tree(ctx, &l_lanes, lane, bytes, depth + 1, nodes, memo);
    let rhs = build_tree(ctx, &r_lanes, lane, bytes, depth + 1, nodes, memo);
    let pos = nodes[lhs].pos.max(nodes[rhs].pos);
    Some((NodeKind::Binary { plan, lhs, rhs }, pos))
}

/// Compute reachable forest nodes, scalar elimination / lane-extract sets in
/// `scratch`, and net instruction savings (`saved - added`).
fn analyze_forest(
    ctx: &BlockCtx<'_, '_>,
    nodes: &[SlpNode],
    accepted: &[AcceptedSeed],
    scratch: &mut ForestScratch,
) -> (Vec<bool>, i32) {
    scratch.reset();
    let mut live_node = vec![false; nodes.len()];
    let mut stack: Vec<NodeId> = accepted.iter().map(|s| s.root).collect();
    while let Some(id) = stack.pop() {
        if live_node[id] {
            continue;
        }
        live_node[id] = true;
        for_each_child(&nodes[id].kind, |c| stack.push(c));
    }

    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] || matches!(node.kind, NodeKind::Splat { .. } | NodeKind::Gather) {
            continue;
        }
        for (idx, &v) in node.lanes.iter().enumerate() {
            let vi = v as usize;
            if scratch.producer[vi].is_none() {
                scratch.producer[vi] = Some((nid, idx));
                scratch.eliminated[vi] = true;
                scratch.prod_vals.push(v);
            }
        }
    }

    for seed in accepted {
        scratch.add_scalar_read(seed.base);
        for &s in &seed.stores {
            if !scratch.store_replaced[s as usize] {
                scratch.store_replaced[s as usize] = true;
                scratch.replaced_stores.push(s);
            }
        }
    }

    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] {
            continue;
        }
        match node.kind {
            NodeKind::Load { base, .. } => {
                scratch.add_scalar_read(base);
            }
            NodeKind::Splat { value } => {
                if const_splat_imm(&ctx.func.insts[value as usize], node.lane).is_none() {
                    scratch.add_scalar_read(value);
                }
            }
            NodeKind::Gather => {
                for &v in &node.lanes {
                    scratch.add_scalar_read(v);
                }
            }
            NodeKind::Simd {
                scalar_arg: Some(scalar),
                ..
            } => {
                scratch.add_scalar_read(scalar);
            }
            _ => {}
        }
    }

    loop {
        let mut changed = false;
        for i in 0..scratch.prod_vals.len() {
            let v = scratch.prod_vals[i] as usize;
            if !scratch.eliminated[v] {
                continue;
            }
            let (nid, _) = scratch.producer[v].unwrap();
            let node = &nodes[nid];
            if scratch.vec_scalar_reads[v] > 0 {
                scratch.eliminated[v] = false;
                scratch.needs_extract[v] = false;
                changed = true;
                continue;
            }
            let (has_ext_use, earliest_ext) = external_use_info(
                ctx,
                v as ValueId,
                &scratch.eliminated,
                &scratch.store_replaced,
            );
            if !has_ext_use {
                scratch.needs_extract[v] = false;
                continue;
            }
            let can_extract_type =
                !node.lane.is_narrow_int() || matches!(node.kind, NodeKind::Load { .. });
            if can_extract_type && node.pos <= earliest_ext {
                scratch.needs_extract[v] = true;
            } else {
                scratch.eliminated[v] = false;
                scratch.needs_extract[v] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let saved_stores: i32 = accepted.iter().map(|s| s.stores.len() as i32).sum();
    let saved_insts: i32 = scratch
        .prod_vals
        .iter()
        .filter(|&&v| scratch.eliminated[v as usize])
        .count() as i32;
    let saved = saved_stores + saved_insts;

    let mut added: i32 = accepted.len() as i32;
    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] {
            continue;
        }
        added += match node.kind {
            NodeKind::Load { .. } | NodeKind::Binary { .. } | NodeKind::Simd { .. } => 1,
            NodeKind::Unary { plan, .. } => plan.cost(ctx.opts.target),
            NodeKind::Splat { value } => {
                if let Some((_, imm)) = const_splat_imm(&ctx.func.insts[value as usize], node.lane)
                {
                    vec_const_cost(ctx.opts.target, node.lane, imm)
                } else {
                    splat_cost(ctx.opts.target, node.lane)
                }
            }
            NodeKind::Gather => gather_cost(ctx.opts.target, node.lanes.len(), node.bytes),
        };
    }
    added += scratch
        .prod_vals
        .iter()
        .filter(|&&v| scratch.needs_extract[v as usize])
        .count() as i32;

    (live_node, saved - added)
}

fn external_use_info(
    ctx: &BlockCtx<'_, '_>,
    target_v: ValueId,
    eliminated: &[bool],
    store_replaced: &[bool],
) -> (bool, ValueId) {
    let idx = target_v as usize;
    let mut found = ctx
        .facts
        .term_or_exit_used
        .get(idx)
        .copied()
        .unwrap_or(false);
    let mut earliest = ctx.end;
    if let Some(list) = ctx.facts.users.get(idx) {
        for &pc in list {
            let u = pc as usize;
            if eliminated[u] || store_replaced[u] {
                continue;
            }
            found = true;
            if ctx.facts.block_of[u] == ctx.block && pc < earliest {
                earliest = pc;
            }
        }
    }
    (found, earliest)
}

fn for_each_child(kind: &NodeKind, mut f: impl FnMut(NodeId)) {
    match kind {
        NodeKind::Load { .. } | NodeKind::Splat { .. } | NodeKind::Gather => {}
        NodeKind::Binary { lhs, rhs, .. } => {
            f(*lhs);
            f(*rhs);
        }
        NodeKind::Unary { src, .. } => f(*src),
        NodeKind::Simd { vec_args, .. } => {
            for &c in vec_args {
                f(c);
            }
        }
    }
}

fn emit_forest(
    func: &mut FunctionSsa,
    nodes: &[SlpNode],
    accepted: &[AcceptedSeed],
    plan: &ForestPlan,
) {
    let n_old = func.insts.len();
    let mut ins: Vec<Insertion> = Vec::new();
    let mut push_ins = |at: At, inst: Inst, is_f32: bool| -> ValueId {
        let idx = ins.len();
        ins.push(Insertion {
            at,
            inst,
            is_f32,
            copy_of: None,
        });
        (n_old + idx) as ValueId
    };

    let mut node_val: Vec<ValueId> = vec![NO_VALUE; nodes.len()];
    for (nid, node) in nodes.iter().enumerate() {
        if !plan.live_node[nid] {
            continue;
        }
        let at = At::Before(node.pos);
        let val = match node.kind {
            NodeKind::Load {
                base, disp, align, ..
            } => {
                let kind = vec_load_kind(node.bytes).expect("valid vector load width");
                push_ins(
                    at,
                    Inst::Load {
                        addr: base,
                        disp,
                        kind,
                        volatile: false,
                        align,
                        pc_rel: false,
                    },
                    false,
                )
            }
            NodeKind::Splat { value } => {
                if let Some((kind, imm)) = const_splat_imm(&func.insts[value as usize], node.lane) {
                    push_ins(
                        at,
                        Inst::VecConst {
                            bits: VecBits::splat(imm, kind.bytes()),
                            bytes: node.bytes,
                        },
                        false,
                    )
                } else {
                    push_ins(
                        at,
                        Inst::VecSplat {
                            value,
                            kind: node.lane.store_kind(),
                            bytes: node.bytes,
                        },
                        false,
                    )
                }
            }
            NodeKind::Gather => {
                let mut cur = push_ins(at, Inst::Undef, false);
                let elem_w = node.lane.bytes();
                let sk = node.lane.store_kind();
                for (i, &scalar) in node.lanes.iter().enumerate() {
                    cur = push_ins(
                        at,
                        Inst::VecInsert {
                            vec: cur,
                            value: scalar,
                            off: (i as u8) * elem_w,
                            kind: sk,
                            bytes: node.bytes,
                        },
                        false,
                    );
                }
                cur
            }
            NodeKind::Binary {
                plan: bplan,
                lhs,
                rhs,
            } => push_ins(
                at,
                bplan.emit(node.lane, node.bytes, node_val[lhs], node_val[rhs]),
                false,
            ),
            NodeKind::Unary { plan: uplan, src } => {
                let aux = uplan.aux_const(node.lane).map(|(kind, imm)| {
                    push_ins(
                        at,
                        Inst::VecConst {
                            bits: VecBits::splat(imm, kind.bytes()),
                            bytes: node.bytes,
                        },
                        false,
                    )
                });
                push_ins(
                    at,
                    uplan.emit(node.lane, node.bytes, node_val[src], aux),
                    false,
                )
            }
            NodeKind::Simd {
                op,
                imm,
                ref vec_args,
                scalar_arg,
            } => {
                let mut args: Vec<ValueId> = vec_args.iter().map(|&c| node_val[c]).collect();
                if let Some(s) = scalar_arg {
                    args.push(s);
                }
                push_ins(at, Inst::SimdVal { op, imm, args }, false)
            }
        };
        node_val[nid] = val;
    }

    let mut extract_ins_idx: Vec<Option<usize>> = vec![None; n_old];
    for v in 0..n_old {
        if !plan.needs_extract[v] {
            continue;
        }
        let (nid, lane_idx) = plan.producer[v].unwrap();
        let node = &nodes[nid];
        let extract_kind = match node.kind {
            NodeKind::Load { elem_load_kind, .. } => elem_load_kind,
            _ => node.lane.load_kind(),
        };
        let off = (lane_idx as u8) * node.lane.bytes();
        let idx = ins.len();
        ins.push(Insertion {
            at: At::Before(node.pos),
            inst: Inst::VecExtract {
                vec: node_val[nid],
                off,
                kind: extract_kind,
                bytes: node.bytes,
            },
            is_f32: extract_kind == LoadKind::F32,
            copy_of: Some(v as ValueId),
        });
        extract_ins_idx[v] = Some(idx);
    }

    let rewrite = tape::insert(func, &ins);

    for seed in accepted {
        let vec_sk = vec_store_kind(seed.bytes).expect("valid vector store width");
        let vec_v = rewrite.ids[(node_val[seed.root] as usize) - n_old];
        let new_base = rewrite.remap[seed.base as usize];
        let new_pos_store = rewrite.remap[seed.pos_store as usize];
        for &s in &seed.stores {
            let new_s = rewrite.remap[s as usize];
            if new_s != new_pos_store {
                func.insts[new_s as usize] = Inst::Undef;
            }
        }
        func.insts[new_pos_store as usize] = Inst::Store {
            addr: new_base,
            disp: seed.disp,
            value: vec_v,
            kind: vec_sk,
            volatile: false,
            align: seed.align,
            pc_rel: false,
        };
    }

    let mut redirect = vec![NO_VALUE; func.insts.len()];
    for v in 0..n_old {
        if let Some(ins_i) = extract_ins_idx[v] {
            redirect[rewrite.remap[v] as usize] = rewrite.ids[ins_i];
        }
    }
    if redirect.iter().any(|&r| r != NO_VALUE) {
        for inst in func.insts.iter_mut() {
            inst.for_each_operand_mut(|op| {
                if *op != NO_VALUE
                    && let Some(&to) = redirect.get(*op as usize)
                    && to != NO_VALUE
                {
                    *op = to;
                }
            });
        }
        for blk in func.blocks.iter_mut() {
            blk.terminator.for_each_operand_mut(|op| {
                if *op != NO_VALUE
                    && let Some(&to) = redirect.get(*op as usize)
                    && to != NO_VALUE
                {
                    *op = to;
                }
            });
        }
    }

    for v in 0..n_old {
        if plan.eliminated[v] {
            let new_v = rewrite.remap[v] as usize;
            func.insts[new_v] = Inst::Undef;
            if let Some(f32_slot) = func.f32_values.get_mut(new_v) {
                *f32_slot = false;
            }
        }
    }
    let mut erased = vec![false; func.insts.len()];
    for v in 0..n_old {
        if plan.eliminated[v] {
            erased[rewrite.remap[v] as usize] = true;
        }
    }
    tape::drop_refs(func, &erased);
}
