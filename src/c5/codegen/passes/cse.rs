//! Dominator-scoped common-subexpression elimination for pure
//! arithmetic and address values, gated on register pressure.
//!
//! The builder's value cache (`ssa/build.rs`) merges duplicates inside a
//! block and resets at block boundaries, so a computation repeated in a
//! dominated block survives to emit; the inliner's splices add more.
//! This pass numbers pure values over the dominator tree and redirects a
//! duplicate's consumers to the dominating leader. A data, code or TLS
//! address is keyed with the cross-unit symbol it binds to, if any: two
//! such with one layout key and different symbols are different values.
//!
//! A merge trades a recomputation for a live range covering the region
//! between leader and duplicate -- the blocks backward-reachable from
//! the duplicate up to the leader's block, so the whole loop body when
//! the duplicate sits in a loop the leader is outside of. It is taken
//! only when the region's peak live-value count plus the leader and a
//! headroom fits the register bank, the count at any call in the region
//! fits the callee-saved bank (where a range spanning a call must go),
//! and no block of the region nests deeper in a loop than the duplicate.
//! The headroom widens as the duplicate gets cheaper to recompute, and
//! is widest for the operand-free values, which rematerialize anywhere.
//!
//! A region holding a call is taken only from inside a loop. The
//! callee-saved register such a range needs is saved by the prologue and
//! restored by every return, so the merge bills every call of the
//! function -- including the calls whose path never reaches the
//! duplicate -- for a recomputation it removes once. Only a duplicate
//! that runs per iteration repays that.
//!
//! Not numbered: values with no consumers, comparisons a branch consumes
//! alone (a second use costs them the flag-branch fusion), memory reads
//! (no aliasing analysis here), and phis.
//!
//! Determinism: a fixed dominator-tree DFS fills the leader map and a
//! tape-order rewrite consumes it, so no hash order reaches the output.

use crate::c5::codegen::ssa::liveness::BlockLiveness;
use crate::c5::codegen::ssa::operands::{compute_use_counts, for_each_operand, operands_read};
use crate::c5::codegen::ssa::reg_alloc::{
    BankCapacity, produces_fp_result, produces_pred_result, produces_value,
};
use crate::c5::ir::{
    BinOp, BitCountOp, BlockId, FpCastKind, FunctionSsa, Inst, LoadKind, Marks, NO_VALUE,
    Terminator, ValueId, is_comparison_op,
};
use alloc::vec::Vec;
use hashbrown::HashMap;

const NO_BLOCK: BlockId = BlockId::MAX;
const MAX_REGION_BLOCKS: usize = 24;
const MAX_REGION_INSTS: u32 = 256;

const GPR: usize = 0;
const FP: usize = 1;

/// Value-number key over leader-resolved operands: equal keys, equal
/// values. Every variant but the addresses, which carry their bound
/// symbol, carries the value's [`Marks`], which are part of its identity
/// and which the operands do not fix. A division marked 32-bit keys as
/// `NarrowDiv` instead, over the sources its operands renormalize.
#[derive(PartialEq, Eq, Hash, Clone, Copy)]
pub(crate) enum Key {
    Imm(i64, Marks),
    LocalAddr(i64, Marks),
    ImmData(i64, u32),
    ImmCode(usize, u32),
    TlsAddr(i64, u32),
    Binop(BinOp, ValueId, ValueId, Marks),
    BinopI(BinOp, ValueId, i64, Marks),
    NarrowDiv(BinOp, ValueId, ValueId),
    NarrowDivI(BinOp, ValueId, i64),
    Extend(ValueId, LoadKind, Marks),
    Bswap(ValueId, u8, Marks),
    BitCount(BitCountOp, ValueId, u8, Marks),
    Neg(ValueId, Marks),
    Fneg(ValueId, Marks),
    FpCast(FpCastKind, ValueId, Marks),
    Fma(ValueId, ValueId, ValueId, bool, bool, Marks),
    MulAdd(ValueId, ValueId, ValueId, bool, Marks),
    ShiftOp(BinOp, ValueId, ValueId, BinOp, u8, Marks),
    BitField(ValueId, u8, u8, bool, Marks),
    Udiv128(ValueId, ValueId, ValueId, Marks),
    // A splat by its lane width and vector width: of a value, or of a
    // constant's lane bits.
    VecSplat(ValueId, u8, u8),
    VecConst(u64, u8, u8),
    PureAsm(u32, [ValueId; 4], u8, Marks),
}

/// What a function's keys read besides each instruction and its marks.
pub(crate) struct KeyInputs {
    /// The symbol an address-materializing value is bound to.
    bound: HashMap<ValueId, u32>,
    /// Per value, the source a renormalization keeps the low word of and
    /// whether it zero-extends: a 32-bit division keys on either.
    bare: Vec<(ValueId, bool)>,
    /// Interned pure-inline-asm descriptor id for eligible `Inst::InlineAsm`.
    pure_asm: HashMap<ValueId, u32>,
}

impl KeyInputs {
    pub(crate) fn new(func: &FunctionSsa) -> Self {
        let bound = (func.extern_imm_data_refs.iter())
            .chain(&func.extern_imm_code_refs)
            .chain(&func.extern_tls_refs)
            .copied()
            .collect();
        let zext = |k: i64| k == u32::MAX as i64;
        let mut pure_asm: HashMap<ValueId, u32> = HashMap::new();
        let mut asm_specs: HashMap<&crate::c5::ir::AsmBlock, u32> = HashMap::new();
        for (i, inst) in func.insts.iter().enumerate() {
            if let Inst::InlineAsm { asm, args } = inst
                && asm.is_pure_value()
                && args.len() <= 4
                && !asm
                    .operands
                    .iter()
                    .any(|o| matches!(o.constraint, crate::c5::ir::AsmConstraint::Flags(_)))
            {
                let next = asm_specs.len() as u32;
                let id = *asm_specs.entry(asm.as_ref()).or_insert(next);
                pure_asm.insert(i as ValueId, id);
            }
        }
        let bare = (func.insts.iter().enumerate())
            .map(|(i, inst)| {
                let strip = match inst {
                    Inst::BinopI {
                        op: BinOp::And,
                        lhs,
                        rhs_imm,
                    } => (*rhs_imm as u32 == u32::MAX).then_some((*lhs, zext(*rhs_imm))),
                    Inst::Binop {
                        op: BinOp::And,
                        lhs,
                        rhs,
                    } => match (&func.insts[*lhs as usize], &func.insts[*rhs as usize]) {
                        (Inst::Imm(k), _) if *k as u32 == u32::MAX => Some((*rhs, zext(*k))),
                        (_, Inst::Imm(k)) if *k as u32 == u32::MAX => Some((*lhs, zext(*k))),
                        _ => None,
                    },
                    Inst::Extend {
                        value,
                        kind: LoadKind::I32,
                        ..
                    } => Some((*value, false)),
                    _ => None,
                };
                strip.unwrap_or((i as ValueId, false))
            })
            .collect();
        KeyInputs {
            bound,
            bare,
            pure_asm,
        }
    }

    /// The key of `v` over `leaders`, which names for each value the one it
    /// is equal to; `None` for an instruction that has no value number.
    pub(crate) fn key(&self, func: &FunctionSsa, v: ValueId, leaders: &[ValueId]) -> Option<Key> {
        let sym = self.bound.get(&v).copied().unwrap_or(u32::MAX);
        let inst = func.insts.get(v as usize)?;
        if let Inst::InlineAsm { args, .. } = inst {
            let spec = *self.pure_asm.get(&v)?;
            let mut resolved = [NO_VALUE; 4];
            for (slot, &a) in resolved.iter_mut().zip(args.iter()) {
                *slot = if a == NO_VALUE {
                    NO_VALUE
                } else {
                    resolve_vn(leaders, a)
                };
            }
            return Some(Key::PureAsm(
                spec,
                resolved,
                args.len() as u8,
                func.marks(v),
            ));
        }
        key_of(inst, leaders, func.marks(v), sym, &self.bare)
    }
}

pub(crate) fn run(funcs: &mut [FunctionSsa], caps: BankCapacity) {
    // A value extended across a `__try` region boundary would be read where
    // an exception left it unset.
    for func in funcs.iter_mut().filter(|f| !f.has_seh()) {
        run_one(func, caps);
    }
}

/// `a op b == b op a` for integer arithmetic and equality (C99 6.5.5,
/// 6.5.9, 6.5.10-12). The FP kinds keep their operand order.
fn commutative_int(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Eq | BinOp::Ne
    )
}

fn is_call(inst: &Inst) -> bool {
    match inst {
        Inst::Call { .. }
        | Inst::CallExt { .. }
        | Inst::CallIndirect { .. }
        | Inst::Intrinsic { .. } => true,
        Inst::InlineAsm { asm, .. } => {
            let reg_free = asm.clobber_regs == 0 && asm.clobber_fp_regs == 0;
            !(reg_free && (asm.template.is_empty() || asm.is_pure_value()))
        }
        _ => false,
    }
}

fn remat_cost(inst: &Inst) -> u32 {
    match inst {
        Inst::Imm(k) => {
            if (-0x8000..0x10000).contains(k) {
                1
            } else {
                2
            }
        }
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => match op {
            BinOp::Mul => 3,
            BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu => 12,
            BinOp::Fdiv => 8,
            BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::FmulContractible => 3,
            _ => 1,
        },
        Inst::Fma { .. } | Inst::MulAdd { .. } | Inst::FpCast { .. } | Inst::BitCount { .. } => 3,
        Inst::Udiv128 { .. } => 12,
        Inst::InlineAsm { .. } => 4,
        _ => 1,
    }
}

/// Free registers a merge must leave, capped so a small bank still merges.
fn headroom(inst: &Inst, capacity: u32) -> u32 {
    let want = match (inst, remat_cost(inst)) {
        (
            Inst::Imm(_)
            | Inst::LocalAddr(_)
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::TlsAddr(_),
            _,
        ) => 4,
        (_, 0..=2) => 2,
        (_, 3..=7) => 1,
        _ => 0,
    };
    want.min(capacity / 3)
}

/// Live-value counts per bank, measured over the pre-merge code.
struct Pressure {
    at: Vec<[u32; 2]>,
    /// Per-block maximum of `at`, and of `at` over the block's calls.
    block_peak: Vec<[u32; 2]>,
    block_call_peak: Vec<[u32; 2]>,
    /// Whether a block holds a call at all. `block_call_peak` reads zero
    /// for a call with nothing of that bank live across it, so it cannot
    /// stand in for this.
    block_has_call: Vec<bool>,
    call_at: Vec<bool>,
}

struct LiveCount<'a> {
    live: Vec<bool>,
    touched: Vec<ValueId>,
    cnt: [u32; 2],
    bank: &'a [u8],
}

impl LiveCount<'_> {
    fn add(&mut self, v: ValueId) {
        let Some(&bank) = self.bank.get(v as usize) else {
            return;
        };
        if bank == u8::MAX || self.live[v as usize] {
            return;
        }
        self.live[v as usize] = true;
        self.touched.push(v);
        self.cnt[bank as usize] += 1;
    }

    fn remove(&mut self, v: ValueId) {
        if !matches!(self.live.get(v as usize), Some(true)) {
            return;
        }
        self.live[v as usize] = false;
        self.cnt[self.bank[v as usize] as usize] -= 1;
    }

    fn reset(&mut self) {
        for &v in &self.touched {
            self.live[v as usize] = false;
        }
        self.touched.clear();
        self.cnt = [0, 0];
    }
}

/// The allocator's liveness view: `reads` from `operands_read`, so an
/// instruction the emitters skip keeps no operand live here either.
fn pressure(func: &FunctionSsa, reads: &[bool]) -> Pressure {
    let n = func.insts.len();
    let live_sets = BlockLiveness::compute_reading(func, reads);
    // Bank per value, `u8::MAX` for one the allocator never places.
    let bank: Vec<u8> = func
        .insts
        .iter()
        .map(|i| match (produces_value(i), produces_fp_result(i)) {
            (false, _) => u8::MAX,
            _ if produces_pred_result(i) => u8::MAX,
            (true, true) => FP as u8,
            (true, false) => GPR as u8,
        })
        .collect();
    let mut p = Pressure {
        at: alloc::vec![[0; 2]; n],
        block_peak: alloc::vec![[0; 2]; func.blocks.len()],
        block_call_peak: alloc::vec![[0; 2]; func.blocks.len()],
        block_has_call: alloc::vec![false; func.blocks.len()],
        call_at: alloc::vec![false; n],
    };
    let mut lc = LiveCount {
        live: alloc::vec![false; n],
        touched: Vec::new(),
        cnt: [0, 0],
        bank: &bank,
    };
    for (b, blk) in func.blocks.iter().enumerate() {
        lc.reset();
        live_sets.for_each_live_out(b as BlockId, |v| lc.add(v));
        blk.terminator.for_each_operand(|v| lc.add(v));
        for idx in blk.inst_range.clone().rev() {
            let i = idx as usize;
            if i >= n {
                continue;
            }
            p.at[i] = lc.cnt;
            for k in 0..2 {
                p.block_peak[b][k] = p.block_peak[b][k].max(lc.cnt[k]);
            }
            if is_call(&func.insts[i]) {
                p.call_at[i] = true;
                p.block_has_call[b] = true;
                for k in 0..2 {
                    p.block_call_peak[b][k] = p.block_call_peak[b][k].max(lc.cnt[k]);
                }
            }
            lc.remove(idx);
            // Phi operands are edge uses, in the predecessors' live-out.
            if !matches!(func.insts[i], Inst::Phi { .. }) && reads[i] {
                for_each_operand(&func.insts[i], |op| lc.add(op));
            }
        }
    }
    p
}

/// Values a `Bz` / `Bnz` consumes alone, through the zero-test chain
/// `constfold_branch::strip_zero_test_conds` strips: the allocator
/// fuses such a comparison into the branch.
fn branch_pinned(func: &FunctionSsa, use_counts: &[u32]) -> Vec<bool> {
    let n = func.insts.len();
    let mut pinned = alloc::vec![false; n];
    for blk in &func.blocks {
        let (Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. }) = blk.terminator else {
            continue;
        };
        let mut v = cond;
        for _ in 0..n {
            if v == NO_VALUE || v as usize >= n || use_counts[v as usize] != 1 {
                break;
            }
            let (op, lhs) = match &func.insts[v as usize] {
                Inst::Binop { op, lhs, rhs }
                    if matches!(func.insts.get(*rhs as usize), Some(Inst::Imm(0))) =>
                {
                    (*op, Some(*lhs))
                }
                Inst::BinopI {
                    op,
                    lhs,
                    rhs_imm: 0,
                } => (*op, Some(*lhs)),
                Inst::Binop { op, .. } | Inst::BinopI { op, .. } => (*op, None),
                _ => break,
            };
            if !is_comparison_op(op) {
                break;
            }
            if blk.inst_range.contains(&v) {
                pinned[v as usize] = true;
            }
            match (op, lhs) {
                (BinOp::Eq | BinOp::Ne, Some(next)) => v = next,
                _ => break,
            }
        }
    }
    pinned
}

/// Dominator-tree entry / exit stamps, so dominance is a range test.
fn dom_stamps(children: &[Vec<BlockId>]) -> (Vec<u32>, Vec<u32>) {
    let nb = children.len();
    let mut tin = alloc::vec![u32::MAX; nb];
    let mut tout = alloc::vec![0u32; nb];
    let mut clock = 0u32;
    let mut stack: Vec<(BlockId, bool)> = alloc::vec![(0, false)];
    while let Some((b, done)) = stack.pop() {
        if done {
            tout[b as usize] = clock;
            continue;
        }
        if tin[b as usize] != u32::MAX {
            continue;
        }
        tin[b as usize] = clock;
        clock += 1;
        stack.push((b, true));
        for &c in children[b as usize].iter().rev() {
            stack.push((c, false));
        }
    }
    (tin, tout)
}

/// Natural-loop nesting depth per block: a back edge's head dominates
/// its tail, and its body reaches the tail without passing the head.
fn loop_depth(
    preds: &crate::c5::codegen::ssa::mem2reg::Preds,
    tin: &[u32],
    tout: &[u32],
) -> Vec<u32> {
    let nb = preds.len();
    let mut depth = alloc::vec![0u32; nb];
    let mut stamp = alloc::vec![u32::MAX; nb];
    let (mut stamp_gen, mut stack, mut body) = (0u32, Vec::new(), Vec::new());
    for v in 0..nb {
        if tin[v] == u32::MAX {
            continue;
        }
        for &u in &preds[v] {
            let back = tin[u as usize] != u32::MAX
                && tin[v] <= tin[u as usize]
                && tout[u as usize] <= tout[v];
            if !back {
                continue;
            }
            stamp[v] = stamp_gen;
            body.clear();
            body.push(v as BlockId);
            stack.clear();
            stack.push(u);
            while let Some(x) = stack.pop() {
                if stamp[x as usize] == stamp_gen {
                    continue;
                }
                stamp[x as usize] = stamp_gen;
                body.push(x);
                stack.extend_from_slice(&preds[x as usize]);
            }
            for &b in &body {
                depth[b as usize] += 1;
            }
            stamp_gen += 1;
        }
    }
    depth
}

/// A merge's cost: peak live count over its region, count at its calls,
/// whether the region calls at all, and the deepest loop nesting reached.
struct Cost {
    peak: [u32; 2],
    call_peak: Option<[u32; 2]>,
    has_call: bool,
    hottest: u32,
}

/// The analyses the gate reads, plus the scratch its region walk reuses.
struct Gate<'a> {
    preds: &'a crate::c5::codegen::ssa::mem2reg::Preds,
    p: &'a Pressure,
    depth: &'a [u32],
    caps: BankCapacity,
    seen: Vec<u32>,
    stamp_gen: u32,
    stack: Vec<BlockId>,
    /// What the merges already taken added, whole-block over a region's
    /// interior and per instruction over its endpoint stretches (with
    /// the per-block maximum of those alongside). `Pressure` measures
    /// the code as it arrived, so without this a run of merges over one
    /// region would each see the same headroom and jointly overrun it.
    extra_block: Vec<[u32; 2]>,
    extra_inst: Vec<[u32; 2]>,
    extra_inst_peak: Vec<[u32; 2]>,
    /// What the last `region_cost` covered, replayed when it commits.
    region: Vec<BlockId>,
    spans: Vec<(BlockId, ValueId, ValueId)>,
}

impl Gate<'_> {
    /// Fold one stretch of a block into the cost, recording it.
    fn span(&mut self, c: &mut Cost, blk: BlockId, lo: ValueId, hi: ValueId) -> bool {
        if hi.saturating_sub(lo) > MAX_REGION_INSTS {
            return false;
        }
        let base = self.extra_block[blk as usize];
        for i in lo..hi {
            let at = self.p.at[i as usize];
            let add = self.extra_inst[i as usize];
            for (k, &v) in at.iter().enumerate() {
                c.peak[k] = c.peak[k].max(v + add[k] + base[k]);
            }
            if self.p.call_at[i as usize] {
                c.has_call = true;
                let cp = c.call_peak.get_or_insert([0; 2]);
                for (k, &v) in at.iter().enumerate() {
                    cp[k] = cp[k].max(v + add[k] + base[k]);
                }
            }
        }
        self.spans.push((blk, lo, hi));
        true
    }

    /// Fold a whole interior block into the cost.
    fn whole(&mut self, c: &mut Cost, x: BlockId) {
        self.region.push(x);
        c.has_call |= self.p.block_has_call[x as usize];
        for k in 0..2 {
            let add = self.extra_block[x as usize][k] + self.extra_inst_peak[x as usize][k];
            c.peak[k] = c.peak[k].max(self.p.block_peak[x as usize][k] + add);
            if self.p.block_call_peak[x as usize][k] != 0 {
                let cp = c.call_peak.get_or_insert([0; 2]);
                cp[k] = cp[k].max(self.p.block_call_peak[x as usize][k] + add);
            }
        }
        c.hottest = c.hottest.max(self.depth[x as usize]);
    }

    fn region_cost(
        &mut self,
        func: &FunctionSsa,
        lb: BlockId,
        b: BlockId,
        leader: ValueId,
        dup: ValueId,
    ) -> Option<Cost> {
        let mut c = Cost {
            peak: [0; 2],
            call_peak: None,
            has_call: false,
            hottest: self.depth[b as usize].max(self.depth[lb as usize]),
        };
        self.region.clear();
        self.spans.clear();
        if lb == b {
            return self.span(&mut c, lb, leader, dup + 1).then_some(c);
        }
        // Blocks from the leader's to the duplicate's, walked backward.
        self.stamp_gen += 1;
        self.seen[lb as usize] = self.stamp_gen;
        self.stack.clear();
        self.stack.extend_from_slice(&self.preds[b as usize]);
        let mut count = 0usize;
        while let Some(x) = self.stack.pop() {
            if self.seen[x as usize] == self.stamp_gen {
                continue;
            }
            self.seen[x as usize] = self.stamp_gen;
            count += 1;
            if count > MAX_REGION_BLOCKS {
                return None;
            }
            self.whole(&mut c, x);
            self.stack.extend_from_slice(&self.preds[x as usize]);
        }
        // An endpoint contributes its covered stretch; a loop that
        // re-entered the duplicate's block already folded all of it in.
        if self.seen[b as usize] != self.stamp_gen
            && !self.span(&mut c, b, func.blocks[b as usize].inst_range.start, dup + 1)
        {
            return None;
        }
        if !self.span(&mut c, lb, leader, func.blocks[lb as usize].inst_range.end) {
            return None;
        }
        Some(c)
    }

    /// Whether the leader reaches the duplicate without overrunning a
    /// bank, pinning a register through hotter code, or billing the
    /// function's entry and exit for a recomputation that runs once.
    /// Charges the region on success, so the next merge sees this one.
    fn pays(
        &mut self,
        func: &FunctionSsa,
        lb: BlockId,
        b: BlockId,
        leader: ValueId,
        dup: ValueId,
    ) -> bool {
        if lb == NO_BLOCK {
            return false;
        }
        let bank = if produces_fp_result(&func.insts[leader as usize]) {
            FP
        } else {
            GPR
        };
        let need = 1 + headroom(&func.insts[dup as usize], self.caps.total[bank]);
        let Some(c) = self.region_cost(func, lb, b, leader, dup) else {
            return false;
        };
        if c.hottest > self.depth[b as usize] || c.peak[bank] + need > self.caps.total[bank] {
            return false;
        }
        // A range spanning a call takes a callee-saved register, whose
        // save and restore every call of the function pays. A duplicate
        // outside a loop removes one recomputation against that, so it
        // never repays.
        if c.has_call && self.depth[b as usize] == 0 {
            return false;
        }
        if let Some(cp) = c.call_peak
            && cp[bank] + need > self.caps.callee[bank]
        {
            return false;
        }
        for &x in &self.region {
            self.extra_block[x as usize][bank] += 1;
        }
        for &(blk, lo, hi) in &self.spans {
            for i in lo..hi {
                let v = self.extra_inst[i as usize][bank] + 1;
                self.extra_inst[i as usize][bank] = v;
                let peak = &mut self.extra_inst_peak[blk as usize][bank];
                *peak = (*peak).max(v);
            }
        }
        true
    }
}

/// `sym` is the cross-unit symbol an address value binds to, `u32::MAX`
/// for none.
/// Bytes a lane of a splat of `kind` holds.
fn lane_bytes(kind: crate::c5::ir::StoreKind) -> u8 {
    use crate::c5::ir::StoreKind;
    match kind {
        StoreKind::I8 => 1,
        StoreKind::I16 => 2,
        StoreKind::I32 | StoreKind::F32 => 4,
        _ => 8,
    }
}

fn key_of(
    inst: &Inst,
    vn: &[ValueId],
    marks: Marks,
    sym: u32,
    bare: &[(ValueId, bool)],
) -> Option<Key> {
    let narrow_div = marks.div32;
    let r = |v: ValueId| resolve_vn(vn, v);
    let low = |v: ValueId| {
        let l = r(v);
        bare.get(l as usize).copied().unwrap_or((l, false))
    };
    match inst {
        Inst::Imm(k) => Some(Key::Imm(*k, marks)),
        Inst::LocalAddr(off) => Some(Key::LocalAddr(*off, marks)),
        Inst::ImmData(k) => Some(Key::ImmData(*k, sym)),
        Inst::ImmCode(t) => Some(Key::ImmCode(*t, sym)),
        Inst::TlsAddr(off) => Some(Key::TlsAddr(*off, sym)),
        Inst::Binop { op, lhs, rhs } => {
            if matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu) {
                let ((a, za), (b, zb)) = (low(*lhs), low(*rhs));
                if narrow_div || (matches!(op, BinOp::Divu | BinOp::Modu) && za && zb) {
                    return Some(Key::NarrowDiv(*op, a, b));
                }
            }
            let (mut a, mut b) = (r(*lhs), r(*rhs));
            if commutative_int(*op) && a > b {
                core::mem::swap(&mut a, &mut b);
            }
            Some(Key::Binop(*op, a, b, marks))
        }
        Inst::BinopI { op, lhs, rhs_imm } => {
            if matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu) {
                let (a, za) = low(*lhs);
                if narrow_div || (matches!(op, BinOp::Divu | BinOp::Modu) && za) {
                    return Some(Key::NarrowDivI(*op, a, *rhs_imm));
                }
            }
            Some(Key::BinopI(*op, r(*lhs), *rhs_imm, marks))
        }
        Inst::Extend { value, kind, .. } => Some(Key::Extend(r(*value), *kind, marks)),
        Inst::Bswap { value, width } => Some(Key::Bswap(r(*value), *width, marks)),
        Inst::BitCount { op, value, width } => Some(Key::BitCount(*op, r(*value), *width, marks)),
        Inst::Neg(v) => Some(Key::Neg(r(*v), marks)),
        Inst::VecSplat { value, kind, bytes } => {
            Some(Key::VecSplat(r(*value), lane_bytes(*kind), *bytes))
        }
        Inst::VecConst { imm, kind, bytes } => {
            let width = lane_bytes(*kind);
            let lane = *imm as u64 & (u64::MAX >> (64 - 8 * u32::from(width)));
            Some(Key::VecConst(lane, width, *bytes))
        }
        Inst::Fneg(v) => Some(Key::Fneg(r(*v), marks)),
        Inst::FpCast { kind, value } => Some(Key::FpCast(*kind, r(*value), marks)),
        Inst::Fma {
            a,
            b,
            c,
            neg_product,
            neg_addend,
        } => Some(Key::Fma(
            r(*a),
            r(*b),
            r(*c),
            *neg_product,
            *neg_addend,
            marks,
        )),
        Inst::MulAdd {
            a,
            b,
            c,
            neg_product,
        } => Some(Key::MulAdd(r(*a), r(*b), r(*c), *neg_product, marks)),
        Inst::ShiftOp {
            op,
            lhs,
            rhs,
            shift,
            amount,
        } => Some(Key::ShiftOp(*op, r(*lhs), r(*rhs), *shift, *amount, marks)),
        Inst::BitField {
            value,
            lsb,
            width,
            signed,
        } => Some(Key::BitField(r(*value), *lsb, *width, *signed, marks)),
        Inst::Udiv128 { hi, lo, divisor } => Some(Key::Udiv128(r(*hi), r(*lo), r(*divisor), marks)),
        _ => None,
    }
}

/// Resolve through the leader map. Guarded against a cycle.
fn resolve_vn(vn: &[ValueId], mut v: ValueId) -> ValueId {
    let mut guard = 0u32;
    while (v as usize) < vn.len() && vn[v as usize] != v {
        v = vn[v as usize];
        guard += 1;
        if guard > vn.len() as u32 {
            break;
        }
    }
    v
}

fn resolve(redirect: &[Option<ValueId>], mut v: ValueId) -> ValueId {
    let mut guard = 0u32;
    while v != NO_VALUE && (v as usize) < redirect.len() {
        match redirect[v as usize] {
            Some(t) if t != v => {
                v = t;
                guard += 1;
                if guard > redirect.len() as u32 {
                    break;
                }
            }
            _ => break,
        }
    }
    v
}

fn run_one(func: &mut FunctionSsa, caps: BankCapacity) {
    let n = func.insts.len();
    let nb = func.blocks.len();
    if n == 0 || nb == 0 {
        return;
    }
    let graph = crate::c5::codegen::ssa::mem2reg::SuccGraph::current(func);
    let idom = crate::c5::codegen::ssa::mem2reg::dominators(func);
    let preds = graph.preds();
    let mut children: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); nb];
    for (b, &id) in idom.iter().enumerate().skip(1) {
        if id != NO_BLOCK {
            children[id as usize].push(b as BlockId);
        }
    }
    let (tin, tout) = dom_stamps(&children);
    let depth = loop_depth(&preds, &tin, &tout);
    let use_counts = compute_use_counts(func);
    let pinned = branch_pinned(func, &use_counts);
    let inputs = KeyInputs::new(func);
    let p = pressure(func, &operands_read(func, &use_counts));
    let mut gate = Gate {
        preds: &preds,
        p: &p,
        depth: &depth,
        caps,
        seen: alloc::vec![u32::MAX; nb],
        stamp_gen: 0,
        stack: Vec::new(),
        extra_block: alloc::vec![[0; 2]; nb],
        extra_inst: alloc::vec![[0; 2]; n],
        extra_inst_peak: alloc::vec![[0; 2]; nb],
        region: Vec::new(),
        spans: Vec::new(),
    };

    let mut inst_block = alloc::vec![NO_BLOCK; n];
    for (bid, block) in func.blocks.iter().enumerate() {
        for idx in block.inst_range.clone() {
            if let Some(slot) = inst_block.get_mut(idx as usize) {
                *slot = bid as BlockId;
            }
        }
    }

    let mut redirect: Vec<Option<ValueId>> = alloc::vec![None; n];
    let mut vn: Vec<ValueId> = (0..n as ValueId).collect();
    let mut map: HashMap<Key, ValueId> = HashMap::new();
    // Per-subtree shadow stack: `(key, previous)` to restore on exit.
    let mut undo: Vec<(Key, Option<ValueId>)> = Vec::new();
    let mut any = false;

    enum Action {
        Enter(BlockId),
        Exit(usize),
    }
    let mut work: Vec<Action> = alloc::vec![Action::Enter(0)];
    while let Some(act) = work.pop() {
        match act {
            Action::Enter(b) => {
                let marker = undo.len();
                for idx in func.blocks[b as usize].inst_range.clone() {
                    let i = idx as usize;
                    if i >= n {
                        break;
                    }
                    // Nothing reads it, or its branch consumes it alone; or,
                    // under `FENV_ACCESS` on, it reads a control mode a call in
                    // between may set.
                    if use_counts[i] == 0 || pinned[i] || !func.is_pure(&func.insts[i]) {
                        continue;
                    }
                    let Some(key) = inputs.key(func, idx, &vn) else {
                        continue;
                    };
                    if let Some(&leader) = map.get(&key)
                        && leader < idx
                        && gate.pays(func, inst_block[leader as usize], b, leader, idx)
                    {
                        if let Inst::Extend { nsw: false, .. } = func.insts[i]
                            && let Inst::Extend { nsw, .. } = &mut func.insts[leader as usize]
                        {
                            *nsw = false;
                        }
                        redirect[i] = Some(leader);
                        vn[i] = leader;
                        any = true;
                        continue;
                    }
                    // No affordable leader: lead the subtree from here.
                    undo.push((key, map.insert(key, idx)));
                }
                work.push(Action::Exit(marker));
                for &c in children[b as usize].iter().rev() {
                    work.push(Action::Enter(c));
                }
            }
            Action::Exit(marker) => {
                while undo.len() > marker {
                    let (key, prev) = undo.pop().unwrap();
                    match prev {
                        Some(v) => {
                            map.insert(key, v);
                        }
                        None => {
                            map.remove(&key);
                        }
                    }
                }
            }
        }
    }

    if !any {
        return;
    }
    func.map_operands(|v| resolve(&redirect, v));
    for (i, r) in redirect.iter().enumerate() {
        if r.is_some() && matches!(func.insts[i], Inst::InlineAsm { .. }) {
            func.insts[i] = Inst::Undef;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BankCapacity, run_one};
    use crate::c5::ir::CallOperands;
    use crate::c5::ir::{BinOp, Block, FpCastKind, FunctionSsa, Inst, Terminator, ValueId};
    use alloc::vec::Vec;

    fn fresh(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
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
            cmp32: alloc::vec![false; insts.len()].into(),
            div32: alloc::vec![false; insts.len()].into(),
            low_word_tests: Vec::new(),
            param_fp_mask: crate::c5::ir::FpMask::EMPTY,
            param_widths: crate::c5::ir::ArgWidths::default(),
            agg_descs: Vec::new(),
            param_aggs: Vec::new(),
            param_local_slots: Vec::new(),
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
            extra_param_widths: alloc::vec::Vec::new(),
        }
    }

    /// Registers the gate may hand out, the same count in both banks.
    fn caps(total: u32, callee: u32) -> BankCapacity {
        BankCapacity {
            total: [total, total],
            callee: [callee, callee],
        }
    }

    fn add(l: ValueId, r: ValueId) -> Inst {
        Inst::Binop {
            op: BinOp::Add,
            lhs: l,
            rhs: r,
        }
    }

    fn muli(l: ValueId, k: i64) -> Inst {
        Inst::BinopI {
            op: BinOp::Mul,
            lhs: l,
            rhs_imm: k,
        }
    }

    fn blk(range: core::ops::Range<u32>, term: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: term,
        }
    }

    fn bz(cond: ValueId, target: u32, fall_through: u32) -> Terminator {
        Terminator::Bz {
            cond,
            target,
            fall_through,
        }
    }

    fn return_val(f: &FunctionSsa, block: usize) -> ValueId {
        match f.blocks[block].terminator {
            Terminator::Return(Some(v)) => v,
            other => panic!("expected Return, got {other:?}"),
        }
    }

    /// b0: v2 = v0 + v1, branch;  b1: v3 = v0 + v1, return v3.
    /// b0 dominates b1, so v3 is a duplicate of a computation already
    /// available on every path reaching it.
    fn dominated_dup() -> FunctionSsa {
        fresh(
            alloc::vec![Inst::Imm(3), Inst::Imm(5), add(0, 1), add(0, 1)],
            alloc::vec![
                blk(0..3, bz(2, 2, 1)),
                blk(3..4, Terminator::Return(Some(3))),
                blk(4..4, Terminator::Return(Some(0))),
            ],
        )
    }

    #[test]
    fn dominated_duplicate_redirects_to_the_leader() {
        let mut f = dominated_dup();
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 1), 2, "b1 dup must reuse the b0 leader");
    }

    /// The same function with a bank too small to hold the region's live
    /// values plus the leader: the merge would spill, so it is declined.
    #[test]
    fn pressure_gate_declines_a_merge_that_would_spill() {
        let mut f = dominated_dup();
        run_one(&mut f, caps(3, 3));
        assert_eq!(
            return_val(&f, 1),
            3,
            "a merge that overruns the bank must not happen"
        );
    }

    /// `dominated_dup` with a constant that only an unread sum in b1 reads:
    /// no emitter lowers the sum, so the constant holds no register across
    /// the region, and the merge is taken at the bank size that takes the
    /// plain one.
    #[test]
    fn a_read_by_a_skipped_instruction_raises_no_pressure() {
        let plain_merges = |total| {
            let mut f = dominated_dup();
            run_one(&mut f, caps(total, total));
            return_val(&f, 1) == 2
        };
        assert!(!plain_merges(4) && plain_merges(5));
        let mut f = fresh(
            alloc::vec![
                Inst::Imm(3),
                Inst::Imm(5),
                add(0, 1),
                Inst::Imm(9),
                add(0, 1),
                add(3, 3),
            ],
            alloc::vec![
                blk(0..4, bz(2, 2, 1)),
                blk(4..6, Terminator::Return(Some(4))),
                blk(6..6, Terminator::Return(Some(0))),
            ],
        );
        run_one(&mut f, caps(5, 5));
        assert_eq!(return_val(&f, 1), 2);
    }

    /// b1 and b2 are siblings, so b1's computation is not available on
    /// the path through b2 and the scoped map must not leak it.
    #[test]
    fn sibling_block_duplicate_is_not_merged() {
        let mut f = fresh(
            alloc::vec![Inst::Imm(3), Inst::Imm(5), muli(0, 7), add(0, 1), add(0, 1)],
            alloc::vec![
                blk(0..3, bz(2, 2, 1)),
                blk(3..4, Terminator::Return(Some(3))),
                blk(4..5, Terminator::Return(Some(4))),
            ],
        );
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 2), 4, "no dominance, no merge");
    }

    /// The leader sits before a loop and the duplicate after it, so the
    /// merge would pin a register through every iteration to save one
    /// instruction outside. The loop-depth rule declines it.
    #[test]
    fn merge_through_a_hotter_loop_is_declined() {
        let mut f = fresh(
            alloc::vec![
                Inst::Imm(3),
                Inst::Imm(5),
                add(0, 1),
                muli(2, 3),
                Inst::Imm(1),
                muli(4, 2),
                add(0, 1)
            ],
            alloc::vec![
                blk(0..4, bz(3, 2, 1)),
                blk(4..6, bz(5, 2, 1)),
                blk(6..7, Terminator::Return(Some(6))),
            ],
        );
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 2), 6, "the loop in the region blocks it");
    }

    /// A comparison whose only consumer is its block's branch fuses into
    /// that branch; a second use would force it to materialize, so it is
    /// neither leader nor duplicate.
    #[test]
    fn branch_fused_comparison_is_not_numbered() {
        let cmp = |l: ValueId, r: ValueId| Inst::Binop {
            op: BinOp::Lt,
            lhs: l,
            rhs: r,
        };
        let mut f = fresh(
            alloc::vec![Inst::Imm(3), Inst::Imm(5), cmp(0, 1), cmp(0, 1)],
            alloc::vec![
                blk(0..3, bz(2, 2, 1)),
                blk(3..4, Terminator::Return(Some(3))),
                blk(4..4, Terminator::Return(Some(0))),
            ],
        );
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 1), 3, "a fused comparison must stay alone");
    }

    fn dup_across_call() -> FunctionSsa {
        let call = Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args: Vec::new(),
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: 0,
                ..Default::default()
            }
            .into(),
        };
        fresh(
            alloc::vec![Inst::Imm(3), Inst::Imm(5), add(0, 1), call, add(0, 1)],
            alloc::vec![
                blk(0..4, bz(2, 2, 1)),
                blk(4..5, Terminator::Return(Some(4))),
                blk(5..5, Terminator::Return(Some(0))),
            ],
        )
    }

    /// A leader whose extended range spans a call must live in a
    /// callee-saved register, which the prologue saves and every return
    /// restores. Outside a loop the merge removes one recomputation
    /// against that, so it is declined however wide the bank is.
    #[test]
    fn merge_across_a_call_outside_a_loop_is_declined() {
        for bank in [caps(16, 0), caps(16, 8), caps(32, 24)] {
            let mut f = dup_across_call();
            run_one(&mut f, bank);
            assert_eq!(return_val(&f, 1), 4, "a straight-line call is not repaid");
        }
    }

    /// b0 sets up; b1 computes v2, calls, recomputes it as v4 and
    /// branches back to itself on v5; b2 returns the duplicate. The back
    /// edge puts the duplicate at loop depth 1, where the recomputation
    /// runs per iteration and the save/restore runs per call.
    fn dup_across_call_in_loop() -> FunctionSsa {
        let call = Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args: Vec::new(),
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: 0,
                ..Default::default()
            }
            .into(),
        };
        fresh(
            alloc::vec![
                Inst::Imm(3),
                Inst::Imm(5),
                add(0, 1),
                call,
                add(0, 1),
                muli(2, 2)
            ],
            alloc::vec![
                blk(0..2, Terminator::Jmp(1)),
                blk(2..6, bz(5, 2, 1)),
                blk(6..6, Terminator::Return(Some(4))),
            ],
        )
    }

    /// In a loop the merge is taken, and only then does the callee-saved
    /// bank decide it: with that bank empty there is nowhere to put the
    /// range and the merge is declined again.
    #[test]
    fn merge_across_a_call_in_a_loop_needs_the_callee_saved_bank() {
        let mut f = dup_across_call_in_loop();
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 2), 2, "a repeated recomputation repays it");
        let mut f = dup_across_call_in_loop();
        run_one(&mut f, caps(16, 0));
        assert_eq!(return_val(&f, 2), 4, "no callee-saved register, no merge");
    }

    /// One conversion shape over one operand at two result widths is two
    /// values: `f32_values` is part of the key.
    #[test]
    fn result_width_separates_two_conversions() {
        let cast = |v: ValueId| Inst::FpCast {
            kind: FpCastKind::IntToFp,
            value: v,
        };
        let mut f = fresh(
            alloc::vec![Inst::Imm(3), cast(0), cast(0)],
            alloc::vec![
                blk(0..2, bz(1, 2, 1)),
                blk(2..3, Terminator::Return(Some(2))),
                blk(3..3, Terminator::Return(Some(0))),
            ],
        );
        f.f32_values[2] = true;
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 1), 2, "a float result is not a double one");
    }

    /// A comparison of two operands' low words and one of the operands are
    /// two values: `cmp32` is part of the key.
    #[test]
    fn operand_width_separates_two_comparisons() {
        let lt = || Inst::Binop {
            op: BinOp::Lt,
            lhs: 0,
            rhs: 1,
        };
        let build = || {
            fresh(
                alloc::vec![Inst::Imm(3), Inst::Imm(5), lt(), lt()],
                alloc::vec![
                    blk(0..3, bz(0, 2, 1)),
                    blk(3..4, Terminator::Return(Some(3))),
                    blk(4..4, Terminator::Return(Some(2))),
                ],
            )
        };
        let mut f = build();
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 1), 2, "two comparisons at one width merge");
        let mut f = build();
        f.cmp32[3] = true;
        run_one(&mut f, caps(16, 8));
        assert_eq!(
            return_val(&f, 1),
            3,
            "a 32-bit comparison is not a 64-bit one"
        );
    }

    /// Two duplicates over one region cost two registers, not one: the
    /// gate charges each merge it takes, so a bank with room for one
    /// admits the first and declines the second.
    #[test]
    fn a_taken_merge_narrows_the_next_one() {
        let build = || {
            fresh(
                alloc::vec![
                    Inst::Imm(3),
                    Inst::Imm(5),
                    Inst::Imm(7),
                    add(0, 1),
                    add(0, 2),
                    add(3, 4),
                    add(0, 1),
                    add(0, 2),
                    add(6, 7)
                ],
                alloc::vec![
                    blk(0..6, bz(5, 2, 1)),
                    blk(6..9, Terminator::Return(Some(8))),
                    blk(9..9, Terminator::Return(Some(0))),
                ],
            )
        };
        let mut f = build();
        run_one(&mut f, caps(8, 4));
        let Inst::Binop { lhs, rhs, .. } = f.insts[8] else {
            panic!("expected a Binop at v8");
        };
        assert_eq!((lhs, rhs), (3, 7), "the first merge takes the last slot");
        let mut wide = build();
        run_one(&mut wide, caps(16, 8));
        let Inst::Binop { lhs, rhs, .. } = wide.insts[8] else {
            panic!("expected a Binop at v8");
        };
        assert_eq!((lhs, rhs), (3, 4), "a wider bank admits both");
    }

    /// b0: v0 = &data+0, branch;  b1: v1 = &data+0, return v1. The key
    /// holds the cross-unit symbol each address binds to.
    #[test]
    fn address_values_merge_only_under_one_symbol() {
        let build = |refs: Vec<(u32, u32)>| {
            let mut f = fresh(
                alloc::vec![Inst::ImmData(0), Inst::ImmData(0)],
                alloc::vec![
                    blk(0..1, bz(0, 2, 1)),
                    blk(1..2, Terminator::Return(Some(1))),
                    blk(2..2, Terminator::Return(Some(0))),
                ],
            );
            f.extern_imm_data_refs = refs;
            run_one(&mut f, caps(16, 8));
            return_val(&f, 1)
        };
        assert_eq!(
            build(alloc::vec![(0, 1), (1, 1)]),
            0,
            "one symbol, one value"
        );
        assert_eq!(
            build(alloc::vec![(0, 1), (1, 2)]),
            1,
            "two symbols, two values"
        );
    }

    /// An address rematerializes in one or two instructions, so a merge
    /// that holds it across a straight-line call is declined like any
    /// other.
    #[test]
    fn address_across_a_call_outside_a_loop_is_rematerialized() {
        let mut f = dup_across_call();
        f.insts[2] = Inst::ImmData(8);
        f.insts[4] = Inst::ImmData(8);
        run_one(&mut f, caps(32, 24));
        assert_eq!(return_val(&f, 1), 4, "a straight-line call is not repaid");
    }

    /// Same input, same output: the dominator-tree DFS and the tape-order
    /// rewrite carry no hash iteration order into the result.
    #[test]
    fn output_is_deterministic() {
        let (mut a, mut b) = (dominated_dup(), dominated_dup());
        run_one(&mut a, caps(16, 8));
        run_one(&mut b, caps(16, 8));
        assert_eq!(
            alloc::format!("{:?}{:?}", a.insts, a.blocks),
            alloc::format!("{:?}{:?}", b.insts, b.blocks),
        );
    }
}
