//! Which blocks reach the machine code, and where each branch lands.
//!
//! The allocation decides whether a block emits a byte (coalesced edge
//! moves, a join of phis, unread values), so the plan is built after it and
//! read-only: a phi block cannot go without renumbering the value tables.
//! At `-O` a small test is repeated in place of the jump into a rotated
//! loop or back to a loop's test, and a block that is only an indirect
//! branch in place of every jump to it; each runs what the jump would have
//! reached.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::early_exit::EarlyExit;
use super::emit_common::edge_moves;
use super::mem2reg::{DomOrder, dominators, successors};
use super::operands::for_each_operand;
use super::reg_alloc::Allocation;
use crate::badc_codegen::ir::{BlockId, FunctionSsa, Inst, NO_VALUE, Terminator, ValueId};
use crate::badc_codegen::passes::layout::JumpChains;
use crate::badc_codegen::passes::unroll::{bind_phis, eval_value};

pub(crate) const NO_BLOCK: BlockId = BlockId::MAX;

/// Of the 842 rotated loops of the aarch64 fixture corpus 82.8 % test in
/// one instruction, 94.9 % in two, 99.6 % in four.
const MAX_REPEATED_INSTS: usize = 4;

pub(crate) struct BlockPlan {
    target: Vec<BlockId>,
    skipped: Vec<bool>,
    /// The next emitted block.
    next: Vec<BlockId>,
    /// The block repeated in place of the closing jump.
    repeat: Vec<BlockId>,
    /// A conditional that runs into neither arm closes with its taken one.
    flip: Vec<bool>,
    /// The same for the test a block repeats.
    repeat_flip: Vec<bool>,
    /// The arm a repeat takes when its test is decided where it is repeated.
    decided: Vec<BlockId>,
    /// Instructions only a decided repeat's test reads.
    test_only: BTreeSet<ValueId>,
    /// The arm the entry block's own test takes; set when the function ran
    /// that test ahead of the frame and returned on the other arm.
    entry_arm: BlockId,
    /// Blocks no emitted edge reaches: the arm the early return took.
    dead: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CondShape {
    /// Both arms land on one block: no test.
    Jump(BlockId),
    /// Branch to `taken` on the (negated) condition, then reach `other`.
    Branch {
        taken: BlockId,
        other: BlockId,
        negate: bool,
    },
}

impl BlockPlan {
    /// The plan of `func`'s blocks; `early` is the return the function takes
    /// ahead of its frame (`ssa::early_exit`), whose test the entry then skips.
    pub(crate) fn build(
        func: &FunctionSsa,
        alloc: &Allocation,
        repeat_tests: bool,
        early: Option<&EarlyExit>,
    ) -> BlockPlan {
        let n = func.blocks.len();
        let mut plan = BlockPlan {
            target: (0..n as BlockId).collect(),
            skipped: alloc::vec![false; n],
            next: alloc::vec![NO_BLOCK; n],
            repeat: alloc::vec![NO_BLOCK; n],
            flip: alloc::vec![false; n],
            repeat_flip: alloc::vec![false; n],
            decided: alloc::vec![NO_BLOCK; n],
            test_only: BTreeSet::new(),
            entry_arm: NO_BLOCK,
            dead: alloc::vec![false; n],
        };
        // Neither emitter lowers anything but the asm of a naked function.
        let pinned = if func.is_naked {
            alloc::vec![true; n]
        } else {
            let mut hops: Vec<BlockId> = (0..n as BlockId)
                .map(|b| forwards_to(func, alloc, b).unwrap_or(NO_BLOCK))
                .collect();
            let mut chains = JumpChains::default();
            loop {
                chains.build_with(n, |b| Some(hops[b as usize]).filter(|&t| t != NO_BLOCK));
                // One such test can be all that another one leads to.
                let mut is_final = true;
                for b in (0..n).filter(|&b| hops[b] == NO_BLOCK).collect::<Vec<_>>() {
                    if let Some(t) = decides_nothing(func, alloc, b as BlockId, &chains) {
                        (hops[b], is_final) = (t, false);
                    }
                }
                if is_final {
                    break;
                }
            }
            let pinned = pinned_blocks(func);
            for (b, &pinned) in pinned.iter().enumerate() {
                // A chain into a jump cycle has no end and stays.
                if let Some(end) = chains.end(b as BlockId) {
                    plan.target[b] = end;
                    plan.skipped[b] = end != b as BlockId && !pinned;
                }
            }
            pinned
        };
        // The entry takes the frame arm, with what only its test reads gone
        // and the returning / chained test blocks left out.
        if let Some(e) = early.filter(|e| e.test_block == 0) {
            plan.entry_arm = e.frame_block;
            for &b in &e.dead_blocks {
                plan.dead[b as usize] = true;
            }
            plan.test_only.extend(test_only(func, alloc, 0));
        }
        // A GotoIndirect merge block whose every live predecessor folds its
        // jump directly into the indirect branch is unreachable and dropped.
        if !func.is_naked && (0..n).any(|q| alloc.goto_indirect_fold_opt(q).is_some()) {
            let mut reached = alloc::vec![false; n];
            let mut folded_into = alloc::vec![false; n];
            for q in (0..n).filter(|&q| !plan.skipped[q] && !plan.dead[q]) {
                if alloc.goto_indirect_fold_opt(q).is_some()
                    && let Terminator::Jmp(dest) = func.blocks[q].terminator
                {
                    folded_into[dest as usize] = true;
                    continue;
                }
                for s in successors(
                    &func.blocks[q].terminator,
                    &func.computed_goto_targets,
                    &func.jump_tables,
                ) {
                    reached[plan.resolve(s) as usize] = true;
                }
            }
            for h in 0..n {
                if !pinned[h]
                    && folded_into[h]
                    && !reached[h]
                    && matches!(func.blocks[h].terminator, Terminator::GotoIndirect { .. })
                {
                    plan.dead[h] = true;
                }
            }
        }
        let mut next = NO_BLOCK;
        for b in (0..n).rev() {
            plan.next[b] = next;
            if !plan.skipped[b] && !plan.dead[b] {
                next = b as BlockId;
            }
        }
        if repeat_tests && !func.is_naked {
            plan.plan_repeats(func, alloc);
        }
        // A repeat of the loop header's test at the entry takes the frame arm.
        if let Some(e) = early.filter(|e| e.test_block != 0)
            && plan.repeat[0] == plan.resolve(e.test_block)
            && plan.decided[0] == NO_BLOCK
        {
            plan.decided[0] = e.frame_block;
            plan.test_only.extend(test_only(func, alloc, e.test_block));
        }
        plan
    }

    /// The block to repeat where `block_idx` would jump along an edge to `t`.
    pub(crate) fn repeated_at(&self, block_idx: usize, t: BlockId) -> Option<BlockId> {
        let h = self.repeat[block_idx];
        (h != NO_BLOCK && h == self.resolve(t)).then_some(h)
    }

    /// The arm the repeat ending `block_idx` takes; never the repeated block.
    pub(crate) fn decided_at(&self, block_idx: usize) -> Option<BlockId> {
        Some(self.decided[block_idx]).filter(|&arm| arm != NO_BLOCK)
    }

    pub(crate) fn is_test_only(&self, v: ValueId) -> bool {
        self.test_only.contains(&v)
    }

    /// Whether `b` lowers `v`: not a value only the entry's skipped test reads.
    pub(crate) fn lowers(&self, b: usize, v: ValueId) -> bool {
        !(b == 0 && self.entry_arm != NO_BLOCK && self.test_only.contains(&v))
    }

    pub(crate) fn is_dead(&self, b: usize) -> bool {
        self.dead[b]
    }

    /// The arm block `b`'s code jumps along in place of its own terminator:
    /// the entry's, where its test ran ahead of the frame.
    pub(crate) fn entry_jump(&self, b: usize) -> Option<BlockId> {
        (b == 0 && self.entry_arm != NO_BLOCK).then_some(self.entry_arm)
    }

    /// The edge `b`'s code ends with a jump along.
    fn closing_jump(&self, func: &FunctionSsa, b: usize) -> Option<BlockId> {
        if let Some(arm) = self.entry_jump(b) {
            return (!self.falls_into(b, arm)).then_some(arm);
        }
        let t = match func.blocks[b].terminator {
            Terminator::Jmp(t) => t,
            Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            } => match self.cond_shape(b, b, target, fall_through, false) {
                CondShape::Jump(t) | CondShape::Branch { other: t, .. } => t,
            },
            Terminator::AsmGoto { table } => func.jump_tables[table as usize][0],
            Terminator::Invoke { normal, .. } => normal,
            _ => return None,
        };
        (!self.falls_into(b, t)).then_some(t)
    }

    /// Per block, the one ahead of it in the code whose end is the only way
    /// into it: an edge from elsewhere repeats its test. [`NO_BLOCK`] for a
    /// block that code jumps to.
    pub(crate) fn sole_entries(&self, func: &FunctionSsa) -> Vec<BlockId> {
        let n = func.blocks.len();
        let mut jumped = pinned_blocks(func);
        let mut from = alloc::vec![NO_BLOCK; n];
        for q in (0..n).filter(|&q| !self.skipped[q] && !self.dead[q]) {
            let targets = |b: usize| {
                successors(
                    &func.blocks[b].terminator,
                    &func.computed_goto_targets,
                    &func.jump_tables,
                )
            };
            let repeated = self.repeat[q];
            let own = targets(q).into_iter().map(|s| self.resolve(s));
            let mut lands: Vec<BlockId> = own.filter(|&h| h != repeated).collect();
            if repeated != NO_BLOCK {
                lands.extend(
                    targets(repeated as usize)
                        .into_iter()
                        .map(|s| self.resolve(s)),
                );
            }
            for h in lands {
                match self.next[q] == h {
                    true => from[h as usize] = q as BlockId,
                    false => jumped[h as usize] = true,
                }
            }
        }
        for (from, _) in from.iter_mut().zip(jumped).filter(|(_, jumped)| *jumped) {
            *from = NO_BLOCK;
        }
        from
    }

    fn plan_repeats(&mut self, func: &FunctionSsa, alloc: &Allocation) {
        let n = func.blocks.len();
        let indirect: Vec<bool> = (0..n as BlockId)
            .map(|b| repeatable_indirect(func, alloc, b))
            .collect();
        let idom = dominators(func);
        let dom = DomOrder::build(&idom);
        let closes_loop = |p: usize, h: BlockId| dom.dominates(h, p as BlockId, &idom);
        for p in 0..n {
            let Some(t) = self.closing_jump(func, p).filter(|_| !self.skipped[p]) else {
                continue;
            };
            let h = self.resolve(t);
            if indirect[h as usize] && h as usize != p {
                self.repeat[p] = h;
                continue;
            }
            if !self.try_repeat(func, alloc, p, t, &closes_loop)
                && let Some(taken) = self.taken_arm(func, p)
                && self.try_repeat(func, alloc, p, taken, &closes_loop)
            {
                self.flip[p] = true;
            }
        }
        // A block reached by repeated edges only would be dead code.
        let mut reached = alloc::vec![false; n];
        for q in (0..n).filter(|&q| !self.skipped[q]) {
            for s in successors(
                &func.blocks[q].terminator,
                &func.computed_goto_targets,
                &func.jump_tables,
            ) {
                let h = self.resolve(s);
                reached[h as usize] |= self.repeat[q] != h;
            }
        }
        for p in 0..n {
            let h = self.repeat[p];
            if h != NO_BLOCK && !reached[h as usize] {
                self.repeat[p] = NO_BLOCK;
                self.flip[p] = false;
                self.repeat_flip[p] = false;
                self.decided[p] = NO_BLOCK;
                // This jump keeps an indirect branch reached for the others.
                reached[h as usize] = indirect[h as usize];
            }
        }
        // A conditional that runs into neither arm branches to the one behind
        // it and jumps to the other.
        for p in (0..n).filter(|&p| !self.skipped[p] && self.repeat[p] == NO_BLOCK) {
            let (Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            }) = func.blocks[p].terminator
            else {
                continue;
            };
            let (t, f, into) = (
                self.resolve(target),
                self.resolve(fall_through),
                self.runs_into(p),
            );
            if t != f && into != t && into != f && back_arm(p, t, f) == Some(true) {
                self.flip[p] = true;
            }
        }
        let decided: BTreeSet<BlockId> = (0..n)
            .filter(|&p| self.decided[p] != NO_BLOCK)
            .map(|p| self.repeat[p])
            .collect();
        for h in decided {
            self.test_only.extend(test_only(func, alloc, h));
        }
    }

    /// Repeat the block `p`'s edge to `t` lands on, when `p` runs into an arm
    /// of it, or when the edge closes a loop and the repeat can branch back
    /// in turn, to the arm behind `p`, and jump to the other.
    fn try_repeat(
        &mut self,
        func: &FunctionSsa,
        alloc: &Allocation,
        p: usize,
        t: BlockId,
        closes_loop: &impl Fn(usize, BlockId) -> bool,
    ) -> bool {
        let h = self.resolve(t);
        let into = self.runs_into(p);
        let Some((a, b)) = repeatable_arms(func, alloc, h).filter(|_| h as usize != p) else {
            return false;
        };
        let (a, b) = (self.resolve(a), self.resolve(b));
        if into != a && into != b {
            // A jump to `h` itself would take the repeat again.
            let back = a != h && b != h && closes_loop(p, h);
            let Some(flip) = back.then(|| back_arm(p, a, b)).flatten() else {
                return false;
            };
            self.repeat_flip[p] = flip;
        }
        self.repeat[p] = h;
        if let Some(arm) = self.decide(func, alloc, p as BlockId, t, h) {
            self.decided[p] = arm;
        }
        true
    }

    /// The taken arm of `p`'s conditional when its code runs into neither.
    fn taken_arm(&self, func: &FunctionSsa, p: usize) -> Option<BlockId> {
        if self.entry_jump(p).is_some() {
            return None;
        }
        let (Terminator::Bz {
            target,
            fall_through,
            ..
        }
        | Terminator::Bnz {
            target,
            fall_through,
            ..
        }) = func.blocks[p].terminator
        else {
            return None;
        };
        let (t, f, into) = (
            self.resolve(target),
            self.resolve(fall_through),
            self.runs_into(p),
        );
        (t != f && into != t && into != f).then_some(target)
    }

    /// The arm `h`'s test takes when `p` reaches it through `t`: the path binds
    /// its phis to constants, `h` computes over values alone, and the test is
    /// read at the widths the emit issues (`cmp32`, `low_word_tests`).
    fn decide(
        &self,
        func: &FunctionSsa,
        alloc: &Allocation,
        p: BlockId,
        t: BlockId,
        h: BlockId,
    ) -> Option<BlockId> {
        let block = &func.blocks[h as usize];
        let range = block.inst_range.clone();
        let computes = |v: ValueId| {
            let inst = &func.insts[v as usize];
            emits_nothing(func, v, alloc)
                || matches!(
                    inst,
                    Inst::Imm(_)
                        | Inst::Binop { .. }
                        | Inst::BinopI { .. }
                        | Inst::ShiftOp { .. }
                        | Inst::BitField { .. }
                        | Inst::Extend { .. }
                )
        };
        if !range.clone().all(computes) {
            return None;
        }
        let mut state: BTreeMap<ValueId, Option<i64>> = BTreeMap::new();
        let (mut pred, mut cur) = (p, t);
        loop {
            bind_phis(func, pred, cur, &mut state);
            if cur == h {
                break;
            }
            (pred, cur) = (cur, forwards_to(func, alloc, cur)?);
        }
        let (cond, on_zero, other) = match block.terminator {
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
        let c = eval_value(func, cond, &state, &mut BTreeMap::new(), 0, &func.cmp32)?;
        let low_word = func
            .low_word_tests
            .get(h as usize)
            .copied()
            .unwrap_or(false);
        let zero = if low_word { c as i32 == 0 } else { c == 0 };
        let arm = if zero { on_zero } else { other };
        (self.resolve(arm) != h).then_some(arm)
    }

    pub(crate) fn resolve(&self, b: BlockId) -> BlockId {
        self.target[b as usize]
    }

    pub(crate) fn is_skipped(&self, b: usize) -> bool {
        self.skipped[b]
    }

    /// Blocks that open with a landing pad (`BTI J`, `endbr64`): each block
    /// `&&label` addresses, and where each jump-table slot lands.
    pub(crate) fn landing_pads(&self, func: &FunctionSsa) -> BTreeSet<BlockId> {
        let lands = |b: BlockId| {
            if self.skipped[b as usize] {
                self.resolve(b)
            } else {
                b
            }
        };
        let mut out: BTreeSet<BlockId> = func
            .computed_goto_targets
            .iter()
            .map(|&b| lands(b))
            .collect();
        for block in &func.blocks {
            if let Terminator::JumpTable { table, .. } = block.terminator {
                out.extend(func.jump_tables[table as usize].iter().map(|&b| lands(b)));
            }
        }
        out
    }

    /// Where the code of `block_idx` runs off its end; a kept block that
    /// emits nothing passes it on.
    fn runs_into(&self, block_idx: usize) -> BlockId {
        match self.next[block_idx] {
            NO_BLOCK => NO_BLOCK,
            next => self.resolve(next),
        }
    }

    /// Whether the code of `block_idx` runs into where an edge to `t` lands.
    pub(crate) fn falls_into(&self, block_idx: usize, t: BlockId) -> bool {
        self.runs_into(block_idx) == self.resolve(t)
    }

    /// A taken arm the code runs into swaps the arms and inverts the test,
    /// and so does a flipped test that runs into neither. The test is
    /// `owner`'s: `block_idx`'s own, or the one it repeats.
    pub(crate) fn cond_shape(
        &self,
        block_idx: usize,
        owner: usize,
        target: BlockId,
        fall_through: BlockId,
        negate: bool,
    ) -> CondShape {
        let (t, f) = (self.resolve(target), self.resolve(fall_through));
        let into = self.runs_into(block_idx);
        let flip = if owner == block_idx {
            self.flip[block_idx]
        } else {
            self.repeat_flip[block_idx]
        };
        if t == f {
            CondShape::Jump(t)
        } else if into == t || (into != f && flip) {
            CondShape::Branch {
                taken: f,
                other: t,
                negate: !negate,
            }
        } else {
            CondShape::Branch {
                taken: t,
                other: f,
                negate,
            }
        }
    }
}

/// Instructions of `h` read by its test alone, directly or through each other.
fn test_only(func: &FunctionSsa, alloc: &Allocation, h: BlockId) -> Vec<ValueId> {
    let block = &func.blocks[h as usize];
    let (Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. }) = block.terminator else {
        return Vec::new();
    };
    let range = block.inst_range.clone();
    let at = |v: ValueId| range.contains(&v).then(|| (v - range.start) as usize);
    let mut readers: Vec<u32> = range
        .clone()
        .map(|v| alloc.use_counts.get(v as usize).copied().unwrap_or(1))
        .collect();
    if let Some(i) = at(cond) {
        readers[i] = readers[i].saturating_sub(1);
    }
    let mut only = Vec::new();
    for v in range.clone().rev() {
        let inst = &func.insts[v as usize];
        if emits_nothing(func, v, alloc) || readers[(v - range.start) as usize] != 0 {
            continue;
        }
        only.push(v);
        let mut drop_read = |o: ValueId| {
            if let Some(i) = at(o) {
                readers[i] = readers[i].saturating_sub(1);
            }
        };
        // A folded shift pair reads its source alone; the counts omit the rest.
        match alloc.selection.sxtw_source.get(v as usize) {
            Some(&src) if src != NO_VALUE => drop_read(src),
            _ => for_each_operand(inst, drop_read),
        }
    }
    only
}

/// Whether a conditional ending `p` that runs into neither arm branches to
/// `f` rather than `t`: to the arm behind it, a loop's back edge -- the
/// nearer of two, its innermost loop's. None when neither arm is behind.
fn back_arm(p: usize, t: BlockId, f: BlockId) -> Option<bool> {
    let behind = |x: BlockId| (x as usize) <= p;
    match (behind(t), behind(f)) {
        (false, false) => None,
        (true, true) => Some(f > t),
        (_, f_behind) => Some(f_behind),
    }
}

/// Whether value `v`'s instruction lowers to no code:
/// `emit_common::inst_emits_nothing`, or a lifetime marker, which only bounds
/// a slot's sharing.
fn emits_nothing(func: &FunctionSsa, v: ValueId, alloc: &Allocation) -> bool {
    matches!(func.insts[v as usize], Inst::LifetimeEnd(_))
        || super::emit_common::inst_emits_nothing(func, v, alloc)
}

/// Whether `b` has no code of its own, and none on its edges to `targets`.
fn is_silent(func: &FunctionSsa, alloc: &Allocation, b: BlockId, targets: &[BlockId]) -> bool {
    let mut insts = func.blocks[b as usize].inst_range.clone();
    insts.all(|v| emits_nothing(func, v, alloc))
        && (targets.iter()).all(|&t| t != b && edge_moves(func, alloc, b, t).is_empty())
        && !alloc.loop_saves.touches(b)
}

/// Where `b` goes if it is only a jump.
fn forwards_to(func: &FunctionSsa, alloc: &Allocation, b: BlockId) -> Option<BlockId> {
    match func.blocks[b as usize].terminator {
        Terminator::Jmp(t) => is_silent(func, alloc, b, &[t]).then_some(t),
        _ => None,
    }
}

/// An arm of `b` if it is only a test with both arms at one end of `chains`.
fn decides_nothing(
    func: &FunctionSsa,
    alloc: &Allocation,
    b: BlockId,
    chains: &JumpChains,
) -> Option<BlockId> {
    let (Terminator::Bz {
        target,
        fall_through,
        ..
    }
    | Terminator::Bnz {
        target,
        fall_through,
        ..
    }) = func.blocks[b as usize].terminator
    else {
        return None;
    };
    let (end, other) = (chains.end(target)?, chains.end(fall_through)?);
    (end == other && end != b && is_silent(func, alloc, b, &[target, fall_through]))
        .then_some(target)
}

/// The arms of `h` when a second copy of it may run: a bounded run of
/// computations over values and non-volatile memory (C99 6.7.3p6), a
/// conditional branch, no moves on either edge out.
fn repeatable_arms(
    func: &FunctionSsa,
    alloc: &Allocation,
    h: BlockId,
) -> Option<(BlockId, BlockId)> {
    let block = &func.blocks[h as usize];
    let (Terminator::Bz {
        target,
        fall_through,
        ..
    }
    | Terminator::Bnz {
        target,
        fall_through,
        ..
    }) = block.terminator
    else {
        return None;
    };
    let mut live = 0;
    for v in block.inst_range.clone() {
        let inst = &func.insts[v as usize];
        if emits_nothing(func, v, alloc) {
            continue;
        }
        let recomputable = matches!(
            inst,
            Inst::Imm(_)
                | Inst::Binop { .. }
                | Inst::BinopI { .. }
                | Inst::ShiftOp { .. }
                | Inst::BitField { .. }
                | Inst::Extend { .. }
                | Inst::Copy { .. }
                | Inst::Load {
                    volatile: false,
                    ..
                }
                | Inst::LoadLocal {
                    volatile: false,
                    ..
                }
                | Inst::LoadIndexed { .. }
        );
        live += 1;
        if !recomputable || live > MAX_REPEATED_INSTS {
            return None;
        }
    }
    let quiet = |s: BlockId| edge_moves(func, alloc, h, s).is_empty();
    (quiet(target) && quiet(fall_through) && !alloc.loop_saves.touches(h))
        .then_some((target, fall_through))
}

/// `h` is only an indirect branch whose edges move nothing.
fn repeatable_indirect(func: &FunctionSsa, alloc: &Allocation, h: BlockId) -> bool {
    let block = &func.blocks[h as usize];
    matches!(block.terminator, Terminator::GotoIndirect { .. })
        && !alloc.loop_saves.touches(h)
        && block
            .inst_range
            .clone()
            .all(|v| emits_nothing(func, v, alloc))
        && func
            .computed_goto_targets
            .iter()
            .all(|&s| edge_moves(func, alloc, h, s).is_empty())
}

/// Blocks that stay: the entry, and every block addressed by other than a
/// direct edge or a table slot (filled from the final offsets) -- a label
/// address, an `asm goto` label (its template branch has its own reach).
fn pinned_blocks(func: &FunctionSsa) -> Vec<bool> {
    let mut pinned = alloc::vec![false; func.blocks.len()];
    let mut pin = |b: BlockId| {
        if let Some(p) = pinned.get_mut(b as usize) {
            *p = true;
        }
    };
    pin(0);
    func.computed_goto_targets.iter().for_each(|&b| pin(b));
    func.label_data_relocs.iter().for_each(|r| pin(r.block));
    func.seh_scopes
        .iter()
        .filter_map(|s| s.target)
        .for_each(&mut pin);
    for block in &func.blocks {
        // Row entry 0 is the fall-through, a direct edge.
        if let Terminator::AsmGoto { table } = block.terminator {
            func.jump_tables[table as usize][1..]
                .iter()
                .for_each(|&b| pin(b));
        }
    }
    pinned
}

#[cfg(test)]
mod tests {
    use super::super::reg_alloc::{Place, RegBanks};
    use super::*;
    use crate::badc_codegen::ir::{
        BinOp, Block, Inst, LabelDataReloc, LoadKind, StoreKind, ValueId,
    };
    use crate::badc_codegen::target::Target;

    fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        let n = insts.len();
        FunctionSsa {
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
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

    /// Every value read once and placed as `places` says.
    fn alloc_with(places: Vec<Place>) -> Allocation {
        let n = places.len();
        Allocation {
            places,
            spill_count: 0,
            gpr_used: Vec::new(),
            fp_used: Vec::new(),
            fp_scratch: RegBanks::for_target(Target::host()).fp_scratch,
            use_counts: alloc::vec![1; n],
            block_weights: Vec::new(),
            last_use: alloc::vec![0; n],
            selection: crate::badc_codegen::ssa::selection::SelectionPlan::unfolded(n),
            folded: crate::badc_codegen::ssa::reg_alloc::FoldedOperands {
                imm_store: alloc::vec![false; n],
                ..Default::default()
            },
            fp_const: alloc::vec![false; n],
            implicit_live: alloc::vec::Vec::new(),
            #[cfg(test)]
            hints: alloc::vec![None; n],
            emit_only: core::cell::OnceCell::new(),
            high_clear: Vec::new().into(),
            merge_at: Default::default(),
            wide: alloc::vec![crate::badc_codegen::ssa::reg_alloc::VecWidth::Scalar; n],
            asm_preserve: (u32::MAX, u32::MAX),
            call_saves: Vec::new(),
            loop_saves: Default::default(),
            sve: Default::default(),
            scratch_sites: None,
        }
    }

    fn phi(incoming: &[(BlockId, ValueId)], kind: LoadKind) -> Inst {
        Inst::Phi {
            incoming: incoming.to_vec(),
            kind,
        }
    }

    fn skipped(plan: &BlockPlan) -> Vec<usize> {
        (0..plan.skipped.len())
            .filter(|&b| plan.is_skipped(b))
            .collect()
    }

    /// `b0: v0; Jmp b1 / b1: Jmp b2 / b2: v1 = Phi[b1: v0]; Jmp b3 /
    /// b3: Return v1`, with `v1` placed in `phi_place`.
    fn chain(phi_place: Place) -> (FunctionSsa, Allocation) {
        let f = func_with(
            alloc::vec![Inst::Imm(5), phi(&[(1, 0)], LoadKind::I64)],
            alloc::vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..1, Terminator::Jmp(2)),
                block(1..2, Terminator::Jmp(3)),
                block(2..2, Terminator::Return(Some(1))),
            ],
        );
        (f, alloc_with(alloc::vec![Place::IntReg(3), phi_place]))
    }

    #[test]
    fn a_chain_of_blocks_without_code_lands_on_its_end() {
        let (f, a) = chain(Place::IntReg(3));
        let plan = BlockPlan::build(&f, &a, false, None);
        assert_eq!(skipped(&plan), [1, 2]);
        assert_eq!(
            (plan.resolve(1), plan.resolve(2), plan.resolve(3)),
            (3, 3, 3)
        );
        assert!(plan.falls_into(0, 1), "block 0 runs into block 3");
    }

    /// `b1: Bz v0 -> b2 / b3`, `b4: Bz v0 -> b1 / b5`, where every way ends in `b6`.
    #[test]
    fn a_test_with_one_outcome_is_no_code() {
        let test = |target, fall_through| Terminator::Bz {
            cond: 0,
            target,
            fall_through,
        };
        let f = func_with(
            alloc::vec![Inst::Imm(5)],
            alloc::vec![
                block(0..1, test(4, 7)),
                block(1..1, test(2, 3)),
                block(1..1, Terminator::Jmp(6)),
                block(1..1, Terminator::Jmp(6)),
                block(1..1, test(1, 5)),
                block(1..1, Terminator::Jmp(6)),
                block(1..1, Terminator::Return(Some(0))),
                block(1..1, Terminator::Return(None)),
            ],
        );
        let a = alloc_with(alloc::vec![Place::IntReg(3)]);
        let plan = BlockPlan::build(&f, &a, false, None);
        assert_eq!(skipped(&plan), [1, 2, 3, 4, 5]);
        assert_eq!((plan.resolve(4), plan.resolve(1)), (6, 6));
        assert!(plan.falls_into(0, 4));
    }

    #[test]
    fn an_edge_that_moves_a_value_keeps_its_block() {
        let (f, a) = chain(Place::IntReg(4));
        let plan = BlockPlan::build(&f, &a, false, None);
        // The move sits at the end of b1; the phi block behind it is silent.
        assert_eq!(skipped(&plan), [2]);
        assert_eq!((plan.resolve(1), plan.resolve(2)), (1, 3));
        let (f, a) = chain(Place::Spill(0));
        assert_eq!(skipped(&BlockPlan::build(&f, &a, false, None)), [2]);
    }

    #[test]
    fn an_undefined_income_moves_nothing() {
        // The phi's place differs from the income's, but an indeterminate
        // value needs no copy: the edge is silent in either register file.
        for (kind, place) in [
            (LoadKind::I64, Place::IntReg(4)),
            (LoadKind::F64, Place::FpReg(0)),
        ] {
            let (mut f, mut a) = chain(place);
            f.insts[0] = Inst::Undef;
            f.insts[1] = phi(&[(1, 0)], kind);
            a.places[0] = Place::IntReg(3);
            assert!(edge_moves(&f, &a, 1, 2).is_empty());
            assert_eq!(skipped(&BlockPlan::build(&f, &a, false, None)), [1, 2]);
        }
    }

    #[test]
    fn a_constant_into_an_fp_phi_keeps_its_block() {
        let f = func_with(
            alloc::vec![Inst::Imm(0), phi(&[(1, 0)], LoadKind::F64)],
            alloc::vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..1, Terminator::Jmp(2)),
                block(1..2, Terminator::Return(Some(1))),
            ],
        );
        let a = alloc_with(alloc::vec![Place::IntReg(0), Place::FpReg(0)]);
        assert!(skipped(&BlockPlan::build(&f, &a, false, None)).is_empty());
    }

    #[test]
    fn only_dead_pure_values_and_phis_are_no_code() {
        let store = Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        };
        for (inst, uses, silent) in [
            (Inst::Imm(9), 0, true),
            (Inst::Imm(9), 1, false),
            (store, 0, false),
        ] {
            let f = func_with(
                alloc::vec![Inst::Imm(1), inst],
                alloc::vec![
                    block(0..1, Terminator::Jmp(1)),
                    block(1..2, Terminator::Jmp(2)),
                    block(2..2, Terminator::Return(Some(0))),
                ],
            );
            let mut a = alloc_with(alloc::vec![Place::IntReg(0), Place::IntReg(1)]);
            a.use_counts[1] = uses;
            let plan = BlockPlan::build(&f, &a, false, None);
            assert_eq!(
                plan.is_skipped(1),
                silent,
                "{:?} read {uses} times",
                f.insts[1]
            );
        }
    }

    #[test]
    fn a_jump_cycle_keeps_its_blocks() {
        // b1 <-> b2, b3 -> b3, and b4 leading into the first cycle.
        let f = func_with(
            alloc::vec![Inst::Imm(1)],
            alloc::vec![
                block(
                    0..1,
                    Terminator::Bnz {
                        cond: 0,
                        target: 4,
                        fall_through: 3,
                    }
                ),
                block(1..1, Terminator::Jmp(2)),
                block(1..1, Terminator::Jmp(1)),
                block(1..1, Terminator::Jmp(3)),
                block(1..1, Terminator::Jmp(1)),
            ],
        );
        let plan = BlockPlan::build(&f, &alloc_with(alloc::vec![Place::IntReg(0)]), false, None);
        assert!(skipped(&plan).is_empty());
        assert_eq!(
            (1..5).map(|b| plan.resolve(b)).collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
    }

    /// Five blocks without code behind the entry, all jumping to `b6`.
    fn addressed() -> FunctionSsa {
        let mut blocks = alloc::vec![block(0..1, Terminator::Jmp(1))];
        blocks.extend((1..6).map(|_| block(1..1, Terminator::Jmp(6))));
        blocks.push(block(1..1, Terminator::Return(Some(0))));
        func_with(alloc::vec![Inst::Imm(1)], blocks)
    }

    #[test]
    fn addressed_blocks_are_kept_and_direct_edges_pass_them() {
        let a = alloc_with(alloc::vec![Place::IntReg(0)]);
        let plan = BlockPlan::build(&addressed(), &a, false, None);
        assert_eq!(skipped(&plan), [1, 2, 3, 4, 5]);

        let mut f = addressed();
        f.computed_goto_targets = alloc::vec![1].into();
        f.label_data_relocs = alloc::vec![LabelDataReloc {
            data_offset: 0,
            block: 2,
        }]
        .into();
        f.jump_tables = alloc::vec![alloc::vec![3, 6], alloc::vec![5, 4]].into();
        f.blocks[0].terminator = Terminator::JumpTable { idx: 0, table: 0 };
        f.blocks[6].terminator = Terminator::AsmGoto { table: 1 };
        let plan = BlockPlan::build(&f, &a, false, None);
        // A table slot names where its row lands; row entry 0 of the
        // `asm goto` is its fall-through, a direct edge.
        assert_eq!(skipped(&plan), [3, 5]);
        // A direct edge still passes a kept block, and code that runs into
        // one runs into the block behind it.
        assert_eq!(plan.resolve(1), 6);
        assert!(plan.falls_into(2, 6) && plan.falls_into(4, 6));
        // The pads: the label's own block, and where both slots land.
        assert_eq!(
            plan.landing_pads(&f).into_iter().collect::<Vec<_>>(),
            [1, 6]
        );
        f.computed_goto_targets.clear();
        f.jump_tables[0] = alloc::vec![4, 2];
        assert_eq!(
            BlockPlan::build(&f, &a, false, None)
                .landing_pads(&f)
                .into_iter()
                .collect::<Vec<_>>(),
            [2, 4],
            "a slot naming a kept block lands on it"
        );
    }

    #[test]
    fn a_naked_function_keeps_every_block() {
        let (mut f, a) = chain(Place::IntReg(3));
        f.is_naked = true;
        let plan = BlockPlan::build(&f, &a, false, None);
        assert!(skipped(&plan).is_empty());
        assert_eq!(plan.resolve(1), 1);
    }

    #[test]
    fn conditional_shape_follows_where_the_arms_land() {
        // b0: Bnz v0 -> b1 | b2; b1, b2 without code; b3, b4 with code.
        let build = |t1: BlockId, t2: BlockId| {
            let f = func_with(
                alloc::vec![Inst::Imm(1), Inst::Imm(2), Inst::Imm(3)],
                alloc::vec![
                    block(
                        0..1,
                        Terminator::Bnz {
                            cond: 0,
                            target: 1,
                            fall_through: 2,
                        }
                    ),
                    block(1..1, Terminator::Jmp(t1)),
                    block(1..1, Terminator::Jmp(t2)),
                    block(1..2, Terminator::Return(Some(1))),
                    block(2..3, Terminator::Return(Some(2))),
                ],
            );
            let a = alloc_with(alloc::vec![Place::IntReg(0); 3]);
            BlockPlan::build(&f, &a, false, None)
        };
        assert_eq!(
            build(4, 4).cond_shape(0, 0, 1, 2, false),
            CondShape::Jump(4)
        );
        // The taken arm lands on the next emitted block: the test inverts.
        assert_eq!(
            build(3, 4).cond_shape(0, 0, 1, 2, false),
            CondShape::Branch {
                taken: 4,
                other: 3,
                negate: true
            }
        );
        assert_eq!(
            build(4, 3).cond_shape(0, 0, 1, 2, true),
            CondShape::Branch {
                taken: 4,
                other: 3,
                negate: true
            }
        );
    }
    /// A rotated loop: `b0: v0; Jmp b2 / b1: v1; Jmp b2 / b2: test; Bnz v.. ->
    /// b1 | b3 / b3: Return`. `test` is block 2's instructions; the values
    /// 0 and 1 are defined ahead of it.
    fn rotated(test: Vec<Inst>) -> (FunctionSsa, Allocation) {
        let mut insts = alloc::vec![Inst::Imm(1), Inst::Imm(2)];
        let head = insts.len() as u32;
        insts.extend(test);
        let end = insts.len() as u32;
        let f = func_with(
            insts,
            alloc::vec![
                block(0..1, Terminator::Jmp(2)),
                block(1..2, Terminator::Jmp(2)),
                block(
                    head..end,
                    Terminator::Bnz {
                        cond: end - 1,
                        target: 1,
                        fall_through: 3,
                    }
                ),
                block(end..end, Terminator::Return(Some(0))),
            ],
        );
        let a = alloc_with((0..end).map(|v| Place::IntReg(v as u8)).collect());
        (f, a)
    }

    fn compare() -> Inst {
        Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Lt,
            lhs: 0,
            rhs: 1,
        }
    }

    fn repeats(plan: &BlockPlan) -> Vec<(usize, BlockId)> {
        (0..plan.repeat.len())
            .filter(|&p| plan.repeat[p] != NO_BLOCK)
            .map(|p| (p, plan.repeat[p]))
            .collect()
    }

    /// b0 sets `v0` and jumps to the dispatch block `d`, `v2 = Phi[b0: v0,
    /// label: v1]; GotoIndirect(v2)`; the label sets `v1` and jumps back,
    /// the other label returns. With `d_last` the dispatch block is the
    /// last one and nothing runs into it; otherwise it follows b0. The
    /// three values share one register, so no edge moves anything.
    fn dispatch(d_last: bool) -> (FunctionSsa, Allocation) {
        let (d, label, ret) = if d_last { (3, 1, 2) } else { (1, 2, 3) };
        let mut blocks = alloc::vec![block(0..0, Terminator::Return(None)); 4];
        blocks[0] = block(0..1, Terminator::Jmp(d));
        blocks[label as usize] = block(1..2, Terminator::Jmp(d));
        blocks[d as usize] = block(2..3, Terminator::GotoIndirect { target: 2 });
        blocks[ret as usize] = block(3..3, Terminator::Return(None));
        let mut f = func_with(
            alloc::vec![
                Inst::Imm(10),
                Inst::Imm(20),
                phi(&[(0, 0), (label, 1)], LoadKind::I64)
            ],
            blocks,
        );
        f.computed_goto_targets = alloc::vec![label, ret].into();
        (f, alloc_with(alloc::vec![Place::IntReg(0); 3]))
    }

    #[test]
    fn a_jump_to_an_indirect_branch_repeats_it() {
        let (f, a) = dispatch(false);
        let plan = BlockPlan::build(&f, &a, true, None);
        // b0 runs into the dispatch block; the label repeats its branch.
        assert_eq!(repeats(&plan), [(2, 1)]);
        assert_eq!(plan.repeated_at(2, 1), Some(1));
        assert_eq!(plan.repeated_at(0, 1), None);
        assert!(repeats(&BlockPlan::build(&f, &a, false, None)).is_empty());
    }

    #[test]
    fn an_indirect_branch_reached_by_repeats_alone_keeps_one_jump() {
        let (f, a) = dispatch(true);
        let plan = BlockPlan::build(&f, &a, true, None);
        assert_eq!(repeats(&plan), [(1, 3)]);
    }

    #[test]
    fn an_indirect_branch_with_a_move_on_an_edge_out_is_not_repeated() {
        let (mut f, a) = dispatch(false);
        // The returning label takes a phi of the target from another place.
        let at = f.insts.len() as u32;
        f.insts.push(phi(&[(1, 2)], LoadKind::I64));
        f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
        f.f32_values.push(false);
        f.blocks[3] = block(at..at + 1, Terminator::Return(Some(at)));
        let a = alloc_with(a.places.iter().copied().chain([Place::IntReg(9)]).collect());
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
    }

    #[test]
    fn the_jump_into_a_rotated_loop_repeats_its_test() {
        let (f, a) = rotated(alloc::vec![compare()]);
        let plan = BlockPlan::build(&f, &a, true, None);
        assert_eq!(repeats(&plan), [(0, 2)]);
        assert_eq!(plan.repeated_at(0, 2), Some(2));
        // The latch runs into the test and repeats nothing.
        assert_eq!(plan.repeated_at(1, 2), None);
        assert!(repeats(&BlockPlan::build(&f, &a, false, None)).is_empty());
    }

    #[test]
    fn a_test_that_may_not_run_twice_is_not_repeated() {
        let load = |volatile| Inst::Load {
            addr: 0,
            disp: 0,
            kind: LoadKind::I32,
            volatile,
            align: 0,
            pc_rel: false,
        };
        let (f, a) = rotated(alloc::vec![load(false), compare()]);
        assert_eq!(repeats(&BlockPlan::build(&f, &a, true, None)), [(0, 2)]);
        let (f, a) = rotated(alloc::vec![load(true), compare()]);
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
        let store = Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        };
        let (f, a) = rotated(alloc::vec![store, compare()]);
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
        let (f, a) = rotated(alloc::vec![Inst::BlockAddr(3), compare()]);
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
    }

    #[test]
    fn the_repeat_is_bounded_by_its_live_instructions() {
        let body = |n: usize| (0..n).map(|_| compare()).collect::<Vec<_>>();
        let (f, a) = rotated(body(MAX_REPEATED_INSTS));
        assert_eq!(repeats(&BlockPlan::build(&f, &a, true, None)), [(0, 2)]);
        let (f, a) = rotated(body(MAX_REPEATED_INSTS + 1));
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
        // A value nobody reads emits nothing and does not count.
        let (f, mut a) = rotated(body(MAX_REPEATED_INSTS + 1));
        a.use_counts[2] = 0;
        assert_eq!(repeats(&BlockPlan::build(&f, &a, true, None)), [(0, 2)]);
    }

    #[test]
    fn a_test_with_a_move_on_an_edge_out_is_not_repeated() {
        let (mut f, mut a) = rotated(alloc::vec![compare()]);
        // The exit block takes a phi fed by the test block from another place.
        let at = f.insts.len() as u32;
        f.insts.push(phi(&[(2, 0)], LoadKind::I64));
        f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
        f.f32_values.push(false);
        f.blocks[3] = block(at..at + 1, Terminator::Return(Some(at)));
        a = alloc_with(a.places.iter().copied().chain([Place::IntReg(9)]).collect());
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
    }

    #[test]
    fn a_test_no_other_edge_reaches_keeps_the_jump() {
        // The same blocks without the back edge: block 1 returns.
        let (mut f, a) = rotated(alloc::vec![compare()]);
        f.blocks[1].terminator = Terminator::Return(Some(0));
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
    }

    /// A counted loop: `b0: v0 = init; Jmp b2 / b1: v1 = v2 + 1; Jmp b2 /
    /// b2: v2 = Phi[b0: v0, b1: v1]; test; Bnz (last value) -> b1 | b3 /
    /// b3: Return v2`, every value in one register, so no edge moves.
    fn counted(init: Inst, test: Vec<Inst>) -> (FunctionSsa, Allocation) {
        let mut insts = alloc::vec![
            init,
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 2,
                rhs_imm: 1
            },
            phi(&[(0, 0), (1, 1)], LoadKind::I64),
        ];
        insts.extend(test);
        let end = insts.len() as u32;
        let f = func_with(
            insts,
            alloc::vec![
                block(0..1, Terminator::Jmp(2)),
                block(1..2, Terminator::Jmp(2)),
                block(
                    2..end,
                    Terminator::Bnz {
                        cond: end - 1,
                        target: 1,
                        fall_through: 3,
                    }
                ),
                block(end..end, Terminator::Return(Some(2))),
            ],
        );
        (f, alloc_with(alloc::vec![Place::IntReg(0); end as usize]))
    }

    fn op_imm(op: BinOp, lhs: ValueId, rhs_imm: i64) -> Inst {
        Inst::BinopI { op, lhs, rhs_imm }
    }

    /// The arm the repeat at the end of `b0` takes.
    fn decided(f: &FunctionSsa, a: &Allocation) -> Option<BlockId> {
        let plan = BlockPlan::build(f, a, true, None);
        assert_eq!(repeats(&plan), [(0, 2)], "the test is repeated");
        plan.decided_at(0)
    }

    #[test]
    fn a_test_over_constants_is_decided_where_it_is_repeated() {
        let (f, a) = counted(Inst::Imm(0), alloc::vec![op_imm(BinOp::Lt, 2, 16)]);
        let plan = BlockPlan::build(&f, &a, true, None);
        assert_eq!(plan.decided_at(0), Some(1), "0 < 16 enters the loop");
        assert!(plan.is_test_only(3) && !plan.is_test_only(2));
        assert_eq!(plan.decided_at(1), None, "the latch repeats nothing");
        let (f, a) = counted(Inst::Imm(20), alloc::vec![op_imm(BinOp::Lt, 2, 16)]);
        assert_eq!(decided(&f, &a), Some(3), "20 < 16 leaves it");
        // Without `-O` nothing is repeated, so nothing is decided.
        assert_eq!(BlockPlan::build(&f, &a, false, None).decided_at(0), None);
    }

    #[test]
    fn a_test_over_unknown_values_is_left_to_run() {
        let lt = || op_imm(BinOp::Lt, 2, 16);
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let (f, a) = counted(param, alloc::vec![lt()]);
        assert_eq!(decided(&f, &a), None, "a parameter feeds the phi");
        let mut fp = counted(Inst::Imm(0), alloc::vec![lt()]);
        fp.0.f32_values[0] = true;
        assert_eq!(decided(&fp.0, &fp.1), None, "an f32 pattern feeds the phi");
        // A load in the test block, even one the test does not read.
        let load = Inst::Load {
            addr: 2,
            disp: 0,
            kind: LoadKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let (f, a) = counted(Inst::Imm(0), alloc::vec![load, lt()]);
        assert_eq!(decided(&f, &a), None);
        // A divisor of zero is left to trap at run time.
        let div = Inst::Binop {
            op: BinOp::Div,
            lhs: 2,
            rhs: 2,
        };
        let (f, a) = counted(Inst::Imm(0), alloc::vec![div, op_imm(BinOp::Lt, 3, 16)]);
        assert_eq!(decided(&f, &a), None);
    }

    /// Marks comparison `v` as read at 32 bits, as `passes::narrow` does.
    fn mark_cmp32(f: &mut FunctionSsa, v: usize) {
        f.cmp32.resize(f.insts.len(), false);
        f.cmp32[v] = true;
    }

    #[test]
    fn a_decided_test_reads_the_widths_the_emit_issues() {
        let wide = 1i64 << 32;
        let lt = |op| alloc::vec![op_imm(op, 2, 16)];
        // `cmp x` sees 2^32; `cmp w` sees its low word, 0.
        let (mut f, a) = counted(Inst::Imm(wide), lt(BinOp::Lt));
        assert_eq!(decided(&f, &a), Some(3));
        mark_cmp32(&mut f, 3);
        assert_eq!(decided(&f, &a), Some(1));
        // The low word of 2^31 is below 16 signed, not unsigned.
        let (mut f, a) = counted(Inst::Imm(1 << 31), lt(BinOp::Lt));
        mark_cmp32(&mut f, 3);
        assert_eq!(decided(&f, &a), Some(1));
        let (mut f, a) = counted(Inst::Imm(1 << 31), lt(BinOp::Ult));
        mark_cmp32(&mut f, 3);
        assert_eq!(decided(&f, &a), Some(3));
        // `cbnz x` / `test r64` see 2^32; `cbnz w` / `test r32` see 0.
        let (mut f, a) = counted(Inst::Imm(wide), Vec::new());
        assert_eq!(decided(&f, &a), Some(1));
        f.low_word_tests = alloc::vec![false, false, true, false].into();
        assert_eq!(decided(&f, &a), Some(3));
    }

    #[test]
    fn a_decided_test_wraps_signed_arithmetic() {
        // `i + 1 < i` holds where `i + 1` wraps, at either width.
        let wraps = || {
            alloc::vec![
                op_imm(BinOp::Add, 2, 1),
                Inst::Binop {
                    op: BinOp::Lt,
                    lhs: 3,
                    rhs: 2,
                },
            ]
        };
        let (f, a) = counted(Inst::Imm(i64::MAX), wraps());
        assert_eq!(decided(&f, &a), Some(1));
        let (mut f, a) = counted(Inst::Imm(i64::from(i32::MAX)), wraps());
        assert_eq!(decided(&f, &a), Some(3));
        mark_cmp32(&mut f, 4);
        assert_eq!(decided(&f, &a), Some(1));
    }

    #[test]
    fn a_decided_arm_on_the_test_itself_is_left_to_the_test() {
        // b0: v0 = init; Jmp b2 / b1: Return / b2: v2 = Phi[b0: v0, b2: v3];
        // v3 = v2 + 1; v4 = v3 < 16; Bnz v4 -> b2 | b1.
        let build = |init: i64| {
            let f = func_with(
                alloc::vec![
                    Inst::Imm(init),
                    Inst::Imm(0),
                    phi(&[(0, 0), (2, 3)], LoadKind::I64),
                    op_imm(BinOp::Add, 2, 1),
                    op_imm(BinOp::Lt, 3, 16),
                ],
                alloc::vec![
                    block(0..1, Terminator::Jmp(2)),
                    block(1..2, Terminator::Return(Some(1))),
                    block(
                        2..5,
                        Terminator::Bnz {
                            cond: 4,
                            target: 2,
                            fall_through: 1,
                        }
                    ),
                ],
            );
            let a = alloc_with(alloc::vec![Place::IntReg(0); 5]);
            decided(&f, &a)
        };
        assert_eq!(build(0), None);
        assert_eq!(build(20), Some(1));
    }

    #[test]
    fn what_else_reads_a_repeated_value_stays_in_the_repeat() {
        // v3 = v2 * 4 is read by the return, v4 = v3 < 64 by the test alone.
        let (mut f, mut a) = counted(
            Inst::Imm(0),
            alloc::vec![op_imm(BinOp::Mul, 2, 4), op_imm(BinOp::Lt, 3, 64)],
        );
        f.blocks[3].terminator = Terminator::Return(Some(3));
        a.use_counts[3] = 2;
        let plan = BlockPlan::build(&f, &a, true, None);
        assert_eq!(plan.decided_at(0), Some(1));
        assert!(plan.is_test_only(4) && !plan.is_test_only(3));
        // The same value read by the test alone goes with it.
        a.use_counts[3] = 1;
        f.blocks[3].terminator = Terminator::Return(Some(2));
        assert!(BlockPlan::build(&f, &a, true, None).is_test_only(3));
    }

    #[test]
    fn a_folded_shift_pair_reads_only_its_source() {
        // v3 = 32; v4 = v2 << v3; v5 = v4 >> v3, emitted as `sxtw` of v2;
        // v6 = v2 << v3, returned; v7 = v5 < 16, the test. The allocation
        // counted neither shift's read of v3, nor v4 at all.
        let shift = |op, lhs| Inst::Binop { op, lhs, rhs: 3 };
        let (mut f, mut a) = counted(
            Inst::Imm(0),
            alloc::vec![
                Inst::Imm(32),
                shift(BinOp::Shl, 2),
                shift(BinOp::Shr, 4),
                shift(BinOp::Shl, 2),
                op_imm(BinOp::Lt, 5, 16),
            ],
        );
        f.blocks[3].terminator = Terminator::Return(Some(6));
        a.use_counts[4] = 0;
        a.selection.sxtw_source[5] = 2;
        a.selection.sxtw_k[5] = 32;
        let plan = BlockPlan::build(&f, &a, true, None);
        assert_eq!(plan.decided_at(0), Some(1));
        let only: Vec<ValueId> = (3..8).filter(|&v| plan.is_test_only(v)).collect();
        assert_eq!(only, [5, 7], "v3 is still read by v6");
    }

    #[test]
    fn a_conditional_that_runs_into_neither_arm_closes_with_the_one_it_can_repeat() {
        // b0: Bnz v0 -> target | fall / b1: v1; Jmp b2 / b2: v2 = v0 < 16;
        // Bnz v2 -> b1 | b3 / b3, b4: Return. b0 runs into b1, an arm of b2.
        let build = |target: BlockId, fall_through: BlockId| {
            let f = func_with(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64
                    },
                    Inst::Imm(5),
                    op_imm(BinOp::Lt, 0, 16),
                ],
                alloc::vec![
                    block(
                        0..1,
                        Terminator::Bnz {
                            cond: 0,
                            target,
                            fall_through,
                        }
                    ),
                    block(1..2, Terminator::Jmp(2)),
                    block(
                        2..3,
                        Terminator::Bnz {
                            cond: 2,
                            target: 1,
                            fall_through: 3,
                        }
                    ),
                    block(3..3, Terminator::Return(Some(0))),
                    block(3..3, Terminator::Return(Some(1))),
                ],
            );
            (f, alloc_with(alloc::vec![Place::IntReg(0); 3]))
        };
        let branch = |taken, other, negate| CondShape::Branch {
            taken,
            other,
            negate,
        };
        // The taken arm is the test: the arms swap and the jump to it repeats it.
        let (f, a) = build(2, 4);
        let plan = BlockPlan::build(&f, &a, true, None);
        assert_eq!(repeats(&plan), [(0, 2)]);
        assert_eq!(plan.cond_shape(0, 0, 2, 4, false), branch(4, 2, true));
        // The repeat's own branch, which runs into b1, keeps its sense.
        assert_eq!(plan.cond_shape(0, 2, 3, 1, false), branch(3, 1, false));
        let plain = BlockPlan::build(&f, &a, false, None);
        assert_eq!(plain.cond_shape(0, 0, 2, 4, false), branch(2, 4, false));
        // The closing arm is the test already: nothing swaps.
        let (f, a) = build(4, 2);
        let plan = BlockPlan::build(&f, &a, true, None);
        assert_eq!(repeats(&plan), [(0, 2)]);
        assert_eq!(plan.cond_shape(0, 0, 4, 2, false), branch(4, 2, false));
    }

    #[test]
    fn a_jump_not_followed_by_an_arm_of_the_test_stays() {
        // Layout b0, b3', b1, b2: the block after the jump is neither arm.
        let (mut f, a) = rotated(alloc::vec![compare()]);
        let end = f.insts.len() as u32;
        f.blocks
            .insert(1, block(end..end, Terminator::Return(Some(1))));
        for b in f.blocks.iter_mut() {
            b.terminator = match b.terminator {
                Terminator::Jmp(t) => Terminator::Jmp(t + 1),
                Terminator::Bnz {
                    cond,
                    target,
                    fall_through,
                } => Terminator::Bnz {
                    cond,
                    target: target + 1,
                    fall_through: fall_through + 1,
                },
                t => t,
            };
        }
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
    }

    #[test]
    fn a_latch_followed_by_neither_arm_repeats_the_test_as_a_back_edge() {
        // b0: Bnz v0 -> b1 | b2 / b1: Return / b2: v1 = v0 < 16; Bnz v1 ->
        // b3 | b1 / b3: v2; Jmp b2 / b4: Return. The latch b3 runs into b4,
        // and the exit b1 lies before the loop.
        let f = func_with(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                op_imm(BinOp::Lt, 0, 16),
                Inst::Imm(5),
            ],
            alloc::vec![
                block(
                    0..1,
                    Terminator::Bnz {
                        cond: 0,
                        target: 1,
                        fall_through: 2,
                    }
                ),
                block(1..1, Terminator::Return(Some(0))),
                block(
                    1..2,
                    Terminator::Bnz {
                        cond: 1,
                        target: 3,
                        fall_through: 1,
                    }
                ),
                block(2..3, Terminator::Jmp(2)),
                block(3..3, Terminator::Return(Some(2))),
            ],
        );
        let a = alloc_with(alloc::vec![Place::IntReg(0); 3]);
        let plan = BlockPlan::build(&f, &a, true, None);
        assert_eq!(repeats(&plan), [(3, 2)]);
        // Both arms lie behind the latch: the branch takes the nearer, the
        // loop's own body, and the jump the exit.
        let back = CondShape::Branch {
            taken: 3,
            other: 1,
            negate: false,
        };
        assert_eq!(plan.cond_shape(3, 2, 3, 1, false), back);
        assert!(repeats(&BlockPlan::build(&f, &a, false, None)).is_empty());
    }

    #[test]
    fn a_jump_back_to_a_test_that_does_not_dominate_it_stays() {
        // b0: Bnz v0 -> b3 | b1 / b1: v1 = v0 < 16; Bnz v1 -> b2 | b5 /
        // b2: Return / b3: v2; Jmp b1 / b4, b5: Return. b3 jumps back to b1,
        // runs into neither arm, and closes no loop.
        let f = func_with(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                op_imm(BinOp::Lt, 0, 16),
                Inst::Imm(5),
            ],
            alloc::vec![
                block(
                    0..1,
                    Terminator::Bnz {
                        cond: 0,
                        target: 3,
                        fall_through: 1,
                    }
                ),
                block(
                    1..2,
                    Terminator::Bnz {
                        cond: 1,
                        target: 2,
                        fall_through: 5,
                    }
                ),
                block(2..2, Terminator::Return(Some(0))),
                block(2..3, Terminator::Jmp(1)),
                block(3..3, Terminator::Return(Some(2))),
                block(3..3, Terminator::Return(Some(1))),
            ],
        );
        let a = alloc_with(alloc::vec![Place::IntReg(0); 3]);
        assert!(repeats(&BlockPlan::build(&f, &a, true, None)).is_empty());
    }
}
