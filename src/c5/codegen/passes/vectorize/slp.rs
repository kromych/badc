//! Bottom-up Straight-Line (SLP) Vectorizer.
//!
//! Pairs isomorphic scalar operations rooted at adjacent non-volatile stores
//! within a basic block into target-native whole-vector SSA instructions
//! (`V128` / `V256` / `V512`). Multiple store groups in the same block share
//! a memoized SLP forest so common sub-trees (such as `[dx, dy]` feeding both
//! `bi->vxy` and `bj->vxy` in `nbody`) are computed once.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use super::Options;
use super::target_ops::{
    BinPlan, Lane, UnaryPlan, canonical_binop, find_fp_by_scalar_elem, is_commutative, lower_binop,
    lower_const_shift, lower_fma, lower_neg, slp_widths, splat_cost, vec_const_cost, vec_load_kind,
    vec_store_kind,
};
use crate::c5::codegen::passes::byteload::resolve_base_offset;
use crate::c5::codegen::ssa::alias::{Alias, Effect};
use crate::c5::codegen::ssa::operands::compute_use_counts;
use crate::c5::codegen::ssa::tape::{self, At, Insertion};
use crate::c5::ir::{BinOp, BlockId, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, ValueId};
use crate::c5::simd::{Addend, FOp, Form, Sem};

/// Maximum tape distance between the earliest and latest scalar stores of a
/// seed bundle.
const MAX_STORE_SPAN: u32 = 64;
/// Maximum recursion depth when building an SLP operand tree.
const MAX_TREE_DEPTH: usize = 12;

pub(crate) fn run_one(func: &mut FunctionSsa, opts: &Options, objects: &[(i64, i64)]) -> usize {
    let mut vectorized_groups = 0usize;
    let n_blocks = func.blocks.len();
    for b_idx in 0..n_blocks {
        vectorized_groups += run_block(func, b_idx as BlockId, opts, objects);
    }
    vectorized_groups
}

/// One candidate store-bundle seed `[s_0, ..., s_{k-1}]` writing `bytes`
/// contiguous bytes at `base + disp`.
struct StoreSeed {
    stores: Vec<ValueId>,
    values: Vec<ValueId>,
    base: ValueId,
    disp: i32,
    lane: Lane,
    bytes: u8,
    align: u8,
    pos_store: ValueId,
}

type NodeId = usize;

#[derive(Clone, Debug)]
enum NodeKind {
    /// Contiguous vector load `[l_0, ..., l_{k-1}]` from `base + disp`.
    Load {
        base: ValueId,
        disp: i32,
        align: u8,
        elem_load_kind: LoadKind,
    },
    /// Broadcast of a single scalar `value`, or `VecConst` for an integer `Imm`.
    Splat { value: ValueId },
    /// Lane-by-lane `VecInsert` pack of arbitrary scalars.
    Gather,
    /// Binary vector op (`VecBinop` or `SimdVal`).
    Binary {
        plan: BinPlan,
        lhs: NodeId,
        rhs: NodeId,
    },
    /// AArch64 `fmul` by scalar element `.d[0]` / `.s[0]` (`Form::VvI`).
    MulByScalar {
        op: u32,
        vec_arg: NodeId,
        scalar: ValueId,
    },
    /// Shift by uniform immediate count (`Form::Shift`).
    ShiftImm { op: u32, src: NodeId, count: u8 },
    /// Unary `Neg` / `Fneg`.
    Unary { plan: UnaryPlan, src: NodeId },
    /// Ternary floating-point FMA (`Form::Vvv`), `args = [acc, a, b]`.
    Fma {
        op: u32,
        acc: NodeId,
        a: NodeId,
        b: NodeId,
    },
    /// AArch64 `fmla` / `fmls` by scalar element `.d[0]` / `.s[0]` (`Form::VvvI`).
    FmaByScalar {
        op: u32,
        acc: NodeId,
        vec_arg: NodeId,
        scalar: ValueId,
    },
}

#[derive(Clone, Debug)]
struct SlpNode {
    /// Original scalar `ValueId`s (after any narrow `Extend` peel on integer lanes).
    lanes: Vec<ValueId>,
    lane: Lane,
    bytes: u8,
    kind: NodeKind,
    /// Old tape index `pc` inside block `b` ahead of which (`At::Before(pos)`)
    /// this node is scheduled.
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

struct BlockCtx<'a> {
    func: &'a FunctionSsa,
    block: BlockId,
    first_non_phi: ValueId,
    end: ValueId,
    opts: &'a Options,
    uses: Vec<u32>,
    block_of: Vec<BlockId>,
    alias: Alias<'a>,
}

impl<'a> BlockCtx<'a> {
    fn is_f32(&self, v: ValueId) -> bool {
        self.func
            .f32_values
            .get(v as usize)
            .copied()
            .unwrap_or(false)
    }

    fn is_dead_pure(&self, v: ValueId) -> bool {
        self.uses.get(v as usize).copied().unwrap_or(0) == 0
            && self.func.is_pure(&self.func.insts[v as usize])
    }

    /// Earliest old-tape `At::Before(pc)` position in `self.block` at which
    /// scalar `v` is already defined.
    fn avail_pos(&self, v: ValueId) -> ValueId {
        if self.block_of.get(v as usize).copied() == Some(self.block) {
            (v + 1).max(self.first_non_phi)
        } else {
            self.first_non_phi
        }
    }

    /// Whether scalar `v` is an instruction defined inside `self.block` (past phis)
    /// that matches `lane`'s FP precision.
    fn in_block_def(&self, v: ValueId, lane: Lane) -> bool {
        if self.block_of.get(v as usize).copied() != Some(self.block) || v < self.first_non_phi {
            return false;
        }
        if lane == Lane::F32 && !self.is_f32(v) {
            return false;
        }
        if lane == Lane::F64 && self.is_f32(v) {
            return false;
        }
        true
    }

    /// Peel no-op `Extend`s whose width is at least `lane.bytes()` on narrow
    /// integer lanes.
    fn peel_for_lane(&self, mut v: ValueId, lane: Lane) -> ValueId {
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

    /// Verify that sinking each `s_i < pos_store` in `stores` forward to
    /// `pos_store` crosses no aliasing read or write.
    fn can_sink_stores(&mut self, stores: &[ValueId], pos_store: ValueId) -> bool {
        for &s_i in stores {
            if s_i >= pos_store {
                continue;
            }
            let Some(acc_s) = self.alias.access(self.func, s_i, self.block) else {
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
                    let Some(acc_u) = self.alias.access(self.func, u, self.block) else {
                        return false;
                    };
                    if !self.alias.disjoint(self.func, &acc_s, &acc_u) {
                        return false;
                    }
                    continue;
                }
                match self.alias.effect(self.func, u, self.block) {
                    Effect::None => {}
                    Effect::Write(acc_w) => {
                        if !self.alias.disjoint(self.func, &acc_s, &acc_w) {
                            return false;
                        }
                    }
                    Effect::Unknown => return false,
                }
            }
        }
        true
    }

    /// Verify that hoisting each `l_j > pos_load` in `loads` backward to
    /// `pos_load` crosses no aliasing write.
    fn can_hoist_loads(&mut self, loads: &[ValueId], pos_load: ValueId) -> bool {
        for &l_j in loads {
            if l_j <= pos_load {
                continue;
            }
            let Some(acc_l) = self.alias.access(self.func, l_j, self.block) else {
                return false;
            };
            for u in pos_load..l_j {
                if self.is_dead_pure(u) {
                    continue;
                }
                match self.alias.effect(self.func, u, self.block) {
                    Effect::None => {}
                    Effect::Write(acc_w) => {
                        if !self.alias.disjoint(self.func, &acc_w, &acc_l) {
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

fn run_block(
    func: &mut FunctionSsa,
    block: BlockId,
    opts: &Options,
    objects: &[(i64, i64)],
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
    if range.end - first_non_phi < 4 {
        return 0;
    }

    let uses = compute_use_counts(func);
    let mut block_of = vec![BlockId::MAX; func.insts.len()];
    for (b_i, blk) in func.blocks.iter().enumerate() {
        for pc in blk.inst_range.clone() {
            block_of[pc as usize] = b_i as BlockId;
        }
    }
    let alias = Alias::new(func, objects);
    let mut ctx = BlockCtx {
        func,
        block,
        first_non_phi,
        end: range.end,
        opts,
        uses,
        block_of,
        alias,
    };

    let seeds = collect_store_seeds(&mut ctx);
    if seeds.is_empty() {
        return 0;
    }

    let mut nodes: Vec<SlpNode> = Vec::new();
    let mut memo: BTreeMap<(Lane, u8, Vec<ValueId>), NodeId> = BTreeMap::new();
    let mut accepted: Vec<AcceptedSeed> = Vec::new();
    let mut claimed_stores = vec![false; func.insts.len()];

    for seed in seeds {
        if seed.stores.iter().any(|&s| claimed_stores[s as usize]) {
            continue;
        }
        let mark_nodes = nodes.len();
        let mark_memo = memo.clone();
        let root = build_tree(
            &mut ctx,
            &seed.values,
            seed.lane,
            seed.bytes,
            0,
            &mut nodes,
            &mut memo,
        );
        // Every node feeding this store must schedule at or before `pos_store`.
        if nodes[root].pos > seed.pos_store {
            nodes.truncate(mark_nodes);
            memo = mark_memo;
            continue;
        }
        let candidate = AcceptedSeed {
            stores: seed.stores.clone(),
            base: seed.base,
            disp: seed.disp,
            bytes: seed.bytes,
            align: seed.align,
            pos_store: seed.pos_store,
            root,
        };
        let gain_before = evaluate_forest(&ctx, &nodes[..mark_nodes], &accepted);
        accepted.push(candidate);
        let gain_after = evaluate_forest(&ctx, &nodes, &accepted);
        if gain_after > gain_before {
            for &s in &seed.stores {
                claimed_stores[s as usize] = true;
            }
        } else {
            accepted.pop();
            nodes.truncate(mark_nodes);
            memo = mark_memo;
        }
    }

    if accepted.is_empty() {
        return 0;
    }

    let count = accepted.len();
    emit_forest(func, block, opts, &nodes, &accepted);
    count
}

fn collect_store_seeds(ctx: &mut BlockCtx<'_>) -> Vec<StoreSeed> {
    #[derive(Clone, Copy)]
    struct ScalarStore {
        id: ValueId,
        off: i64,
        value: ValueId,
        align: u8,
    }

    let mut groups: BTreeMap<(ValueId, u8), (StoreKind, Vec<ScalarStore>)> = BTreeMap::new();
    let disc = |k: StoreKind| match k {
        StoreKind::I8 => 1,
        StoreKind::I16 => 2,
        StoreKind::I32 => 3,
        StoreKind::I64 => 4,
        StoreKind::F32 => 5,
        StoreKind::F64 => 6,
        _ => 0,
    };

    for pc in ctx.first_non_phi..ctx.end {
        if ctx.uses[pc as usize] != 0 {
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
        let d = disc(kind);
        if d == 0 {
            continue;
        }
        // Check FP width consistency on stored value.
        if kind == StoreKind::F32 && !ctx.is_f32(value) {
            continue;
        }
        if kind == StoreKind::F64 && ctx.is_f32(value) {
            continue;
        }
        let (base, off) = resolve_base_offset(ctx.func, addr, disp);
        let entry = groups
            .entry((base, d))
            .or_insert_with(|| (kind, Vec::new()));
        // If multiple stores in the block write the exact same offset, split
        // groups cleanly by keeping only the latest or skipping duplicates:
        // only pair distinct offsets within one run.
        entry.1.push(ScalarStore {
            id: pc,
            off,
            value,
            align,
        });
    }

    let mut seeds = Vec::new();
    for ((base, _), (sk, mut list)) in groups {
        let Some(lane) = Lane::from_store_kind(sk) else {
            continue;
        };
        let elem_w = i64::from(lane.bytes());
        if list.len() < 2 {
            continue;
        }
        // Sort by offset, breaking ties by program order; reject duplicate offsets
        // within a candidate window below.
        list.sort_by_key(|s| (s.off, s.id));
        let widths = slp_widths(ctx.opts.target, ctx.opts.x86_features, lane);
        let mut used = vec![false; list.len()];
        for &vec_bytes in widths {
            let vf = usize::from(vec_bytes / lane.bytes());
            if vf < 2 || list.len() < vf {
                continue;
            }
            let mut i = 0;
            while i + vf <= list.len() {
                if (i..i + vf).any(|k| used[k]) {
                    i += 1;
                    continue;
                }
                let base_off = list[i].off;
                let Ok(disp32) = i32::try_from(base_off) else {
                    i += 1;
                    continue;
                };
                let contiguous = (0..vf).all(|k| list[i + k].off == base_off + (k as i64) * elem_w);
                if !contiguous {
                    i += 1;
                    continue;
                }
                // Check no duplicate store to any of these offsets lies nearby.
                let min_id = (0..vf).map(|k| list[i + k].id).min().unwrap();
                let max_id = (0..vf).map(|k| list[i + k].id).max().unwrap();
                if max_id - min_id > MAX_STORE_SPAN {
                    i += 1;
                    continue;
                }
                let a0 = if list[i].align == 0 {
                    lane.bytes()
                } else {
                    list[i].align
                };
                if ctx.opts.strict_align && a0 < vec_bytes {
                    i += 1;
                    continue;
                }
                let align = if a0 >= vec_bytes { 0 } else { a0 };
                let stores: Vec<ValueId> = (0..vf).map(|k| list[i + k].id).collect();
                let values: Vec<ValueId> = (0..vf).map(|k| list[i + k].value).collect();
                // Base address must already be defined before `max_id`.
                if ctx.avail_pos(base) > max_id {
                    i += 1;
                    continue;
                }
                if !ctx.can_sink_stores(&stores, max_id) {
                    i += 1;
                    continue;
                }
                for k in 0..vf {
                    used[i + k] = true;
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
                i += vf;
            }
        }
    }
    // Order seeds by store position in the block so shared subtrees are built naturally.
    seeds.sort_by_key(|s| s.pos_store);
    seeds
}

fn build_tree(
    ctx: &mut BlockCtx<'_>,
    raw_lanes: &[ValueId],
    lane: Lane,
    bytes: u8,
    depth: usize,
    nodes: &mut Vec<SlpNode>,
    memo: &mut BTreeMap<(Lane, u8, Vec<ValueId>), NodeId>,
) -> NodeId {
    let lanes: Vec<ValueId> = raw_lanes
        .iter()
        .map(|&v| ctx.peel_for_lane(v, lane))
        .collect();
    let key = (lane, bytes, lanes.clone());
    if let Some(&existing) = memo.get(&key) {
        return existing;
    }

    // 1. All-equal splat (`[v, v, ...]`).
    if lanes.iter().all(|&v| v == lanes[0]) {
        let v = lanes[0];
        let pos = ctx.avail_pos(v);
        let id = nodes.len();
        nodes.push(SlpNode {
            lanes,
            lane,
            bytes,
            kind: NodeKind::Splat { value: v },
            pos,
        });
        memo.insert(key, id);
        return id;
    }

    if depth < MAX_TREE_DEPTH && lanes.iter().all(|&v| ctx.in_block_def(v, lane)) {
        // 2. Contiguous non-volatile Loads.
        if let Some((base, disp, align, lk, pos_load)) = try_match_loads(ctx, &lanes, lane, bytes) {
            let id = nodes.len();
            nodes.push(SlpNode {
                lanes,
                lane,
                bytes,
                kind: NodeKind::Load {
                    base,
                    disp,
                    align,
                    elem_load_kind: lk,
                },
                pos: pos_load,
            });
            memo.insert(key, id);
            return id;
        }

        // 3. Ternary FMA (`Inst::Fma`).
        if let Some(node) = try_match_fma(ctx, &lanes, lane, bytes, depth, nodes, memo) {
            let id = nodes.len();
            nodes.push(node);
            memo.insert(key, id);
            return id;
        }

        // 4. Unary `Neg` / `Fneg`.
        if let Some(node) = try_match_unary(ctx, &lanes, lane, bytes, depth, nodes, memo) {
            let id = nodes.len();
            nodes.push(node);
            memo.insert(key, id);
            return id;
        }

        // 5. Binary `Binop` / `BinopI`.
        if let Some(node) = try_match_binary(ctx, &lanes, lane, bytes, depth, nodes, memo) {
            let id = nodes.len();
            nodes.push(node);
            memo.insert(key, id);
            return id;
        }
    }

    // Fallback: lane-wise Gather (`VecInsert`).
    let pos = lanes
        .iter()
        .map(|&v| ctx.avail_pos(v))
        .max()
        .unwrap_or(ctx.first_non_phi);
    let id = nodes.len();
    nodes.push(SlpNode {
        lanes,
        lane,
        bytes,
        kind: NodeKind::Gather,
        pos,
    });
    memo.insert(key, id);
    id
}

fn try_match_loads(
    ctx: &mut BlockCtx<'_>,
    lanes: &[ValueId],
    lane: Lane,
    bytes: u8,
) -> Option<(ValueId, i32, u8, LoadKind, ValueId)> {
    // Distinct load instructions only (equal ValueIds were already caught by Splat).
    for i in 0..lanes.len() {
        if lanes[i + 1..].contains(&lanes[i]) {
            return None;
        }
    }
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
    if ctx.avail_pos(base) > pos_load {
        return None;
    }
    if !ctx.can_hoist_loads(lanes, pos_load) {
        return None;
    }
    Some((base, disp, align, lk0, pos_load))
}

fn try_match_fma(
    ctx: &mut BlockCtx<'_>,
    lanes: &[ValueId],
    lane: Lane,
    bytes: u8,
    depth: usize,
    nodes: &mut Vec<SlpNode>,
    memo: &mut BTreeMap<(Lane, u8, Vec<ValueId>), NodeId>,
) -> Option<SlpNode> {
    for i in 0..lanes.len() {
        if lanes[i + 1..].contains(&lanes[i]) {
            return None;
        }
    }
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
        // Align a shared scalar factor into the same operand slot (`b` or `a`).
        if a0 != b0 && ((b == a0 && a != a0) || (a == b0 && b != b0)) {
            a_lanes.push(b);
            b_lanes.push(a);
        } else {
            a_lanes.push(a);
            b_lanes.push(b);
        }
        c_lanes.push(c);
    }

    // On AArch64 (`neg_addend == false`), check for `fmla` / `fmls` by scalar
    // element `.d[0]` / `.s[0]` first when either `a` or `b` is a uniform scalar!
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
                return Some(SlpNode {
                    lanes: lanes.to_vec(),
                    lane,
                    bytes,
                    kind: NodeKind::FmaByScalar {
                        op: elem_op,
                        acc,
                        vec_arg,
                        scalar,
                    },
                    pos,
                });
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
    Some(SlpNode {
        lanes: lanes.to_vec(),
        lane,
        bytes,
        kind: NodeKind::Fma { op, acc, a, b },
        pos,
    })
}

fn try_match_unary(
    ctx: &mut BlockCtx<'_>,
    lanes: &[ValueId],
    lane: Lane,
    bytes: u8,
    depth: usize,
    nodes: &mut Vec<SlpNode>,
    memo: &mut BTreeMap<(Lane, u8, Vec<ValueId>), NodeId>,
) -> Option<SlpNode> {
    for i in 0..lanes.len() {
        if lanes[i + 1..].contains(&lanes[i]) {
            return None;
        }
    }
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
    Some(SlpNode {
        lanes: lanes.to_vec(),
        lane,
        bytes,
        kind: NodeKind::Unary { plan, src },
        pos,
    })
}

fn try_match_binary(
    ctx: &mut BlockCtx<'_>,
    lanes: &[ValueId],
    lane: Lane,
    bytes: u8,
    depth: usize,
    nodes: &mut Vec<SlpNode>,
    memo: &mut BTreeMap<(Lane, u8, Vec<ValueId>), NodeId>,
) -> Option<SlpNode> {
    for i in 0..lanes.len() {
        if lanes[i + 1..].contains(&lanes[i]) {
            return None;
        }
    }
    // Check uniform constant shift `BinopI` first.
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
        return Some(SlpNode {
            lanes: lanes.to_vec(),
            lane,
            bytes,
            kind: NodeKind::ShiftImm {
                op: row,
                src,
                count,
            },
            pos,
        });
    }

    // General `Binop` (and uniform-immediate integer `BinopI`).
    match ctx.func.insts[lanes[0] as usize] {
        Inst::Binop {
            op: op0,
            lhs: l0,
            rhs: r0,
        } => {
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

            // AArch64 `fmul` by scalar element `.d[0]` / `.s[0]`!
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
                        let vec_arg =
                            build_tree(ctx, vec_slice, lane, bytes, depth + 1, nodes, memo);
                        let pos = nodes[vec_arg].pos.max(ctx.avail_pos(scalar));
                        return Some(SlpNode {
                            lanes: lanes.to_vec(),
                            lane,
                            bytes,
                            kind: NodeKind::MulByScalar {
                                op: elem_op,
                                vec_arg,
                                scalar,
                            },
                            pos,
                        });
                    }
                }
            }

            let plan = lower_binop(ctx.opts.target, ctx.opts.x86_features, lane, bytes, op)?;
            let lhs = build_tree(ctx, &l_lanes, lane, bytes, depth + 1, nodes, memo);
            let rhs = build_tree(ctx, &r_lanes, lane, bytes, depth + 1, nodes, memo);
            let pos = nodes[lhs].pos.max(nodes[rhs].pos);
            Some(SlpNode {
                lanes: lanes.to_vec(),
                lane,
                bytes,
                kind: NodeKind::Binary { plan, lhs, rhs },
                pos,
            })
        }
        Inst::BinopI {
            op,
            lhs: l0,
            rhs_imm: c0,
        } if !lane.is_float() => {
            let plan = lower_binop(ctx.opts.target, ctx.opts.x86_features, lane, bytes, op)?;
            let mut l_lanes = Vec::with_capacity(lanes.len());
            l_lanes.push(l0);
            for &v in &lanes[1..] {
                let Inst::BinopI {
                    op: op_k,
                    lhs,
                    rhs_imm,
                } = ctx.func.insts[v as usize]
                else {
                    return None;
                };
                if op_k != op || rhs_imm != c0 {
                    return None;
                }
                l_lanes.push(lhs);
            }
            let lhs = build_tree(ctx, &l_lanes, lane, bytes, depth + 1, nodes, memo);
            let rhs_id = nodes.len();
            // Represent the uniform immediate as a `VecConst` splat using a synthetic
            // Splat marker? Simpler: only match `Imm` if one exists, or skip `BinopI`
            // until Loop Vectorizer except shifts above.
            let _ = (plan, lhs, rhs_id);
            None
        }
        _ => None,
    }
}

/// Compute Which nodes are reachable from `accepted` and the net instruction
/// savings (`saved - added`) of the entire forest.
fn evaluate_forest(ctx: &BlockCtx<'_>, nodes: &[SlpNode], accepted: &[AcceptedSeed]) -> i32 {
    if accepted.is_empty() {
        return 0;
    }
    let mut live_node = vec![false; nodes.len()];
    let mut stack: Vec<NodeId> = accepted.iter().map(|s| s.root).collect();
    while let Some(id) = stack.pop() {
        if live_node[id] {
            continue;
        }
        live_node[id] = true;
        for_each_child(&nodes[id].kind, |c| stack.push(c));
    }

    // Count how many scalar operand reads inside the replaced scalar instructions
    // + replaced stores are eliminated, vs still live as scalar reads!
    // Wait: we must compute exact external uses of every scalar `v`!
    // Which scalar instructions are candidates to be eliminated?
    // Every lane `v` of a non-Splat, non-Gather `live_node`!
    // Start by assuming every candidate scalar instruction `v` IS eliminated
    // unless:
    //   - `v` is read as a scalar by a live Splat / Gather / ByScalar node, OR
    //   - `v` has an external reader outside the eliminated set AND either
    //     cannot be `VecExtract`ed (narrow un-extended int, or `pos[node] > earliest_ext_user(v)`).
    // Iterate to a fixed point (at most depth <= 12 rounds) because keeping `v`
    // alive keeps `v`'s scalar operands alive too!
    let n_insts = ctx.func.insts.len();
    // Map each scalar `v` to the best `(node_id, lane_idx)` that computes `v`.
    let mut producer: Vec<Option<(NodeId, usize)>> = vec![None; n_insts];
    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] || matches!(node.kind, NodeKind::Splat { .. } | NodeKind::Gather) {
            continue;
        }
        for (idx, &v) in node.lanes.iter().enumerate() {
            if producer[v as usize].is_none() {
                producer[v as usize] = Some((nid, idx));
            }
        }
    }

    let mut store_replaced = vec![false; n_insts];
    for seed in accepted {
        for &s in &seed.stores {
            store_replaced[s as usize] = true;
        }
    }

    // Scalars directly read by vector leaf/by-element nodes: these MUST remain as scalars
    // (or `VecExtract` if produced by another vector node, though keeping scalar or extracting is handled below).
    let mut vec_scalar_reads = vec![0u32; n_insts];
    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] {
            continue;
        }
        match node.kind {
            NodeKind::Splat { value } => {
                // Integer `Imm` turns into `VecConst` and does not read `value`!
                let is_int_imm =
                    !node.lane.is_float() && matches!(ctx.func.insts[value as usize], Inst::Imm(_));
                if !is_int_imm {
                    vec_scalar_reads[value as usize] += 1;
                }
            }
            NodeKind::Gather => {
                for &v in &node.lanes {
                    vec_scalar_reads[v as usize] += 1;
                }
            }
            NodeKind::MulByScalar { scalar, .. } | NodeKind::FmaByScalar { scalar, .. } => {
                vec_scalar_reads[scalar as usize] += 1;
            }
            _ => {}
        }
    }

    // Determine which candidate scalars are eliminated (either dead or redirected to `VecExtract`).
    let mut eliminated: Vec<bool> = (0..n_insts).map(|v| producer[v].is_some()).collect();
    let mut needs_extract = vec![false; n_insts];

    loop {
        let mut changed = false;
        for v in 0..n_insts {
            if !eliminated[v] {
                continue;
            }
            let (nid, _lane_idx) = producer[v].unwrap();
            let node = &nodes[nid];
            let (has_ext_use, earliest_ext) =
                external_use_info(ctx, v as ValueId, &eliminated, &store_replaced);
            let read_by_vec_scalar = vec_scalar_reads[v] > 0;

            if read_by_vec_scalar {
                eliminated[v] = false;
                needs_extract[v] = false;
                changed = true;
                continue;
            }
            if !has_ext_use {
                needs_extract[v] = false;
                continue;
            }

            // Can we satisfy external scalar uses via `VecExtract`?
            let can_extract_type =
                !node.lane.is_narrow_int() || matches!(node.kind, NodeKind::Load { .. });
            if can_extract_type && node.pos <= earliest_ext {
                needs_extract[v] = true;
            } else {
                eliminated[v] = false;
                needs_extract[v] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let saved_stores: i32 = accepted.iter().map(|s| s.stores.len() as i32).sum();
    let saved_insts: i32 = eliminated.iter().filter(|&&e| e).count() as i32;
    let saved = saved_stores + saved_insts;

    let mut added: i32 = accepted.len() as i32; // 1 vector Store per accepted seed
    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] {
            continue;
        }
        added += match node.kind {
            NodeKind::Load { .. }
            | NodeKind::Binary { .. }
            | NodeKind::MulByScalar { .. }
            | NodeKind::ShiftImm { .. }
            | NodeKind::Fma { .. }
            | NodeKind::FmaByScalar { .. } => 1,
            NodeKind::Unary { plan, .. } => plan.cost(ctx.opts.target),
            NodeKind::Splat { value } => {
                if !node.lane.is_float()
                    && let Inst::Imm(imm) = ctx.func.insts[value as usize]
                {
                    vec_const_cost(ctx.opts.target, node.lane, imm)
                } else {
                    splat_cost(ctx.opts.target, node.lane)
                }
            }
            NodeKind::Gather => node.lanes.len() as i32,
        };
    }
    let extract_cost: i32 = needs_extract.iter().filter(|&&e| e).count() as i32;
    added += extract_cost;

    saved - added
}

/// Find whether `v` has any active scalar reader outside `eliminated` and
/// `store_replaced`, and return the earliest old-tape `pc` in `ctx.block` of
/// such a reader (`ctx.end` if read only in terminator / `exit_acc` / other blocks).
fn external_use_info(
    ctx: &BlockCtx<'_>,
    target_v: ValueId,
    eliminated: &[bool],
    store_replaced: &[bool],
) -> (bool, ValueId) {
    let mut found = false;
    let mut earliest = ctx.end;

    // Fast path: scan `ctx.block` first for exact earliest pc, and other blocks if needed.
    for (b_i, blk) in ctx.func.blocks.iter().enumerate() {
        let in_this_block = b_i as BlockId == ctx.block;
        for pc in blk.inst_range.clone() {
            let u = pc as usize;
            if eliminated[u] || store_replaced[u] || ctx.is_dead_pure(pc) {
                continue;
            }
            let mut reads_target = false;
            ctx.func.insts[u].for_each_operand(|op| {
                if op == target_v {
                    reads_target = true;
                }
            });
            if reads_target {
                found = true;
                if in_this_block && pc < earliest {
                    earliest = pc;
                }
            }
        }
        blk.terminator.for_each_operand(|op| {
            if op == target_v {
                found = true;
            }
        });
    }
    (found, earliest)
}

fn for_each_child(kind: &NodeKind, mut f: impl FnMut(NodeId)) {
    match *kind {
        NodeKind::Load { .. } | NodeKind::Splat { .. } | NodeKind::Gather => {}
        NodeKind::Binary { lhs, rhs, .. } => {
            f(lhs);
            f(rhs);
        }
        NodeKind::MulByScalar { vec_arg, .. }
        | NodeKind::ShiftImm { src: vec_arg, .. }
        | NodeKind::Unary { src: vec_arg, .. } => f(vec_arg),
        NodeKind::Fma { acc, a, b, .. } => {
            f(acc);
            f(a);
            f(b);
        }
        NodeKind::FmaByScalar { acc, vec_arg, .. } => {
            f(acc);
            f(vec_arg);
        }
    }
}

fn emit_forest(
    func: &mut FunctionSsa,
    block: BlockId,
    opts: &Options,
    nodes: &[SlpNode],
    accepted: &[AcceptedSeed],
) {
    let range = func.blocks[block as usize].inst_range.clone();
    let mut first_non_phi = range.start;
    while first_non_phi < range.end
        && matches!(func.insts[first_non_phi as usize], Inst::Phi { .. })
    {
        first_non_phi += 1;
    }
    let uses = compute_use_counts(func);
    let mut block_of = vec![BlockId::MAX; func.insts.len()];
    for (b_i, blk) in func.blocks.iter().enumerate() {
        for pc in blk.inst_range.clone() {
            block_of[pc as usize] = b_i as BlockId;
        }
    }
    let ctx = BlockCtx {
        func,
        block,
        first_non_phi,
        end: range.end,
        opts,
        uses,
        block_of,
        alias: Alias::new(func, &[]),
    };

    let mut live_node = vec![false; nodes.len()];
    let mut stack: Vec<NodeId> = accepted.iter().map(|s| s.root).collect();
    while let Some(id) = stack.pop() {
        if live_node[id] {
            continue;
        }
        live_node[id] = true;
        for_each_child(&nodes[id].kind, |c| stack.push(c));
    }

    let n_old = func.insts.len();
    let mut producer: Vec<Option<(NodeId, usize)>> = vec![None; n_old];
    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] || matches!(node.kind, NodeKind::Splat { .. } | NodeKind::Gather) {
            continue;
        }
        for (idx, &v) in node.lanes.iter().enumerate() {
            if producer[v as usize].is_none() {
                producer[v as usize] = Some((nid, idx));
            }
        }
    }

    let mut store_replaced = vec![false; n_old];
    for seed in accepted {
        for &s in &seed.stores {
            store_replaced[s as usize] = true;
        }
    }

    let mut vec_scalar_reads = vec![0u32; n_old];
    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] {
            continue;
        }
        match node.kind {
            NodeKind::Splat { value } => {
                let is_int_imm =
                    !node.lane.is_float() && matches!(func.insts[value as usize], Inst::Imm(_));
                if !is_int_imm {
                    vec_scalar_reads[value as usize] += 1;
                }
            }
            NodeKind::Gather => {
                for &v in &node.lanes {
                    vec_scalar_reads[v as usize] += 1;
                }
            }
            NodeKind::MulByScalar { scalar, .. } | NodeKind::FmaByScalar { scalar, .. } => {
                vec_scalar_reads[scalar as usize] += 1;
            }
            _ => {}
        }
    }

    let mut eliminated: Vec<bool> = (0..n_old).map(|v| producer[v].is_some()).collect();
    let mut needs_extract = vec![false; n_old];
    loop {
        let mut changed = false;
        for v in 0..n_old {
            if !eliminated[v] {
                continue;
            }
            let (nid, _) = producer[v].unwrap();
            let node = &nodes[nid];
            let (has_ext_use, earliest_ext) =
                external_use_info(&ctx, v as ValueId, &eliminated, &store_replaced);
            let read_by_vec_scalar = vec_scalar_reads[v] > 0;
            if read_by_vec_scalar {
                eliminated[v] = false;
                needs_extract[v] = false;
                changed = true;
                continue;
            }
            if !has_ext_use {
                needs_extract[v] = false;
                continue;
            }
            let can_extract_type =
                !node.lane.is_narrow_int() || matches!(node.kind, NodeKind::Load { .. });
            if can_extract_type && node.pos <= earliest_ext {
                needs_extract[v] = true;
            } else {
                eliminated[v] = false;
                needs_extract[v] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Build `ins: Vec<Insertion>` in postorder (`0..nodes.len()`), where every
    // child `c < nid` is pushed BEFORE `nid` and `nodes[c].pos <= nodes[nid].pos`.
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
    // Shared `Undef` per insertion point for Gather chains if needed.
    for (nid, node) in nodes.iter().enumerate() {
        if !live_node[nid] {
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
                if !node.lane.is_float()
                    && let Inst::Imm(imm) = func.insts[value as usize]
                {
                    push_ins(
                        at,
                        Inst::VecConst {
                            imm,
                            kind: node.lane.store_kind(),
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
            NodeKind::Binary { plan, lhs, rhs } => {
                let lv = node_val[lhs];
                let rv = node_val[rhs];
                push_ins(at, plan.emit(node.lane, node.bytes, lv, rv), false)
            }
            NodeKind::MulByScalar {
                op,
                vec_arg,
                scalar,
            } => {
                let vv = node_val[vec_arg];
                push_ins(
                    at,
                    Inst::SimdVal {
                        op,
                        imm: Some(0),
                        args: vec![vv, scalar],
                    },
                    false,
                )
            }
            NodeKind::ShiftImm { op, src, count } => {
                let sv = node_val[src];
                push_ins(
                    at,
                    Inst::SimdVal {
                        op,
                        imm: Some(count),
                        args: vec![sv],
                    },
                    false,
                )
            }
            NodeKind::Unary { plan, src } => {
                let sv = node_val[src];
                match plan {
                    UnaryPlan::SimdRow(op) => push_ins(
                        at,
                        Inst::SimdVal {
                            op,
                            imm: None,
                            args: vec![sv],
                        },
                        false,
                    ),
                    UnaryPlan::ZeroSub => {
                        let zero = push_ins(
                            at,
                            Inst::VecConst {
                                imm: 0,
                                kind: node.lane.store_kind(),
                                bytes: node.bytes,
                            },
                            false,
                        );
                        push_ins(
                            at,
                            Inst::VecBinop {
                                op: BinOp::Sub,
                                lane: node.lane.vec_lane(),
                                bytes: node.bytes,
                                lhs: zero,
                                rhs: sv,
                            },
                            false,
                        )
                    }
                    UnaryPlan::SignXor(imm, sk, vl) => {
                        let mask = push_ins(
                            at,
                            Inst::VecConst {
                                imm,
                                kind: sk,
                                bytes: node.bytes,
                            },
                            false,
                        );
                        push_ins(
                            at,
                            Inst::VecBinop {
                                op: BinOp::Xor,
                                lane: vl,
                                bytes: node.bytes,
                                lhs: sv,
                                rhs: mask,
                            },
                            false,
                        )
                    }
                }
            }
            NodeKind::Fma { op, acc, a, b } => {
                let cv = node_val[acc];
                let av = node_val[a];
                let bv = node_val[b];
                push_ins(
                    at,
                    Inst::SimdVal {
                        op,
                        imm: None,
                        args: vec![cv, av, bv],
                    },
                    false,
                )
            }
            NodeKind::FmaByScalar {
                op,
                acc,
                vec_arg,
                scalar,
            } => {
                let cv = node_val[acc];
                let vv = node_val[vec_arg];
                push_ins(
                    at,
                    Inst::SimdVal {
                        op,
                        imm: Some(0),
                        args: vec![cv, vv, scalar],
                    },
                    false,
                )
            }
        };
        node_val[nid] = val;
    }

    // Emit `VecExtract` right after the producing vector node (`At::Before(node.pos)`)
    // for any eliminated scalar with external readers.
    let mut extract_ins_idx: Vec<Option<usize>> = vec![None; n_old];
    for v in 0..n_old {
        if !needs_extract[v] {
            continue;
        }
        let (nid, lane_idx) = producer[v].unwrap();
        let node = &nodes[nid];
        let extract_kind = match node.kind {
            NodeKind::Load { elem_load_kind, .. } => elem_load_kind,
            _ => match node.lane {
                Lane::F64 => LoadKind::F64,
                Lane::F32 => LoadKind::F32,
                Lane::I64 => LoadKind::I64,
                Lane::I32 => LoadKind::I32,
                Lane::I16 => LoadKind::I16,
                Lane::I8 => LoadKind::I8,
            },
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

    // Rewrite each accepted store seed: earlier stores become `Undef`, and the
    // store at `pos_store` becomes the merged vector `Store`!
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

    // Redirect external readers of extracted scalars to their `VecExtract` value,
    // and clear eliminated scalar instructions to `Undef` so their operands' use
    // counts drop cleanly for downstream passes (`licm`, `reg_alloc`).
    let mut redirect = vec![NO_VALUE; func.insts.len()];
    for v in 0..n_old {
        if let Some(ins_i) = extract_ins_idx[v] {
            let new_v = rewrite.remap[v];
            redirect[new_v as usize] = rewrite.ids[ins_i];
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

    // Turn eliminated scalar instructions into `Undef` (all their readers were
    // either other eliminated instructions, replaced stores, or redirected above).
    for v in 0..n_old {
        if eliminated[v] {
            let new_v = rewrite.remap[v] as usize;
            func.insts[new_v] = Inst::Undef;
            if let Some(f32_slot) = func.f32_values.get_mut(new_v) {
                *f32_slot = false;
            }
        }
    }
    // Clean any relocation entries that pointed at eliminated instructions.
    let mut erased = vec![false; func.insts.len()];
    for v in 0..n_old {
        if eliminated[v] {
            erased[rewrite.remap[v] as usize] = true;
        }
    }
    tape::drop_refs(func, &erased);
}
