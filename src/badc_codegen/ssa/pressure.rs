//! Per-bank pressure at instruction boundaries and across calls.
use super::liveness::BlockLiveness;
use super::operands::for_each_operand;
use super::reg_alloc::{produces_fp_result, produces_pred_result, produces_value};
use crate::badc_codegen::ir::{BlockId, FunctionSsa, Inst, NO_VALUE, ValueId};
use crate::badc_codegen::passes::layout::{LoopForest, natural_loops, rpo_numbers};
use alloc::vec::Vec;

pub(crate) const GPR: usize = 0;
pub(crate) const FP: usize = 1;

#[cfg(feature = "codegen_test")]
pub(crate) fn profiling() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("BADC_PRESSURE_STATS").is_some())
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

/// Live-value counts per bank, measured over the pre-merge code.
pub(crate) struct Pressure {
    pub(crate) at: Vec<[u32; 2]>,
    /// Per-block maximum of `at`, and of `at` over the block's calls.
    pub(crate) block_peak: Vec<[u32; 2]>,
    pub(crate) block_call_peak: Vec<[u32; 2]>,
    /// Whether a block holds a call at all. `block_call_peak` reads zero
    /// for a call with nothing of that bank live across it, so it cannot
    /// stand in for this.
    pub(crate) block_has_call: Vec<bool>,
    pub(crate) call_at: Vec<bool>,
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

/// Per block, by bank, the values that live through its innermost loop and that
/// the loop does not read. `loop_saves` frees their registers for the loop, so
/// they take none from its own values.
fn idle_in_loops(
    func: &FunctionSsa,
    reads: &[bool],
    live: &BlockLiveness,
    bank: &[u8],
) -> Vec<[u32; 2]> {
    let idom = super::mem2reg::dominators(func);
    let preds = super::mem2reg::predecessors(func);
    let loops = natural_loops(func, &idom, &preds, &rpo_numbers(func));
    if loops.is_empty() {
        return alloc::vec![[0; 2]; func.blocks.len()];
    }
    let forest = LoopForest::build(func.blocks.len(), &loops);
    // Each value with the innermost loop of each block that reads it.
    let mut read_in: Vec<(ValueId, usize)> = Vec::new();
    for (blk, at) in func.blocks.iter().zip(&forest.innermost) {
        for i in blk.inst_range.clone() {
            match &func.insts[i as usize] {
                Inst::Phi { incoming, .. } => {
                    for &(from, v) in incoming {
                        read_in.extend(forest.innermost[from as usize].map(|l| (v, l)));
                    }
                }
                inst if reads[i as usize] => {
                    for_each_operand(inst, |v| read_in.extend(at.map(|l| (v, l))));
                }
                _ => {}
            }
        }
        blk.terminator
            .for_each_operand(|v| read_in.extend(at.map(|l| (v, l))));
    }
    read_in.sort_unstable();
    read_in.dedup();

    let bank_of = |v: ValueId| bank.get(v as usize).filter(|&&k| k != u8::MAX);
    let mut idle: Vec<[u32; 2]> = alloc::vec![[0; 2]; loops.len()];
    for (l, count) in loops.iter().zip(&mut idle) {
        live.for_each_live_in(l.header, |v| {
            if let Some(&k) = bank_of(v) {
                count[k as usize] += 1;
            }
        });
    }
    let mut last_read: Vec<ValueId> = alloc::vec![NO_VALUE; loops.len()];
    for (v, innermost) in read_in {
        let Some(&k) = bank_of(v) else { continue };
        let mut at = Some(innermost);
        while let Some(l) = at.filter(|&l| last_read[l] != v) {
            last_read[l] = v;
            if live.live_in(loops[l].header, v) {
                idle[l][k as usize] -= 1;
            }
            at = forest.parent[l];
        }
    }
    forest
        .innermost
        .iter()
        .map(|l| l.map_or([0; 2], |l| idle[l]))
        .collect()
}

/// The allocator's liveness view: `reads` from `operands_read`, so an
/// instruction the emitters skip keeps no operand live here either, and a
/// value idle in a loop holds no register there.
pub(crate) fn pressure(func: &FunctionSsa, reads: &[bool]) -> Pressure {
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
    let idle = idle_in_loops(func, reads, &live_sets, &bank);
    for (b, blk) in func.blocks.iter().enumerate() {
        lc.reset();
        live_sets.for_each_live_out(b as BlockId, |v| lc.add(v));
        blk.terminator.for_each_operand(|v| lc.add(v));
        for idx in blk.inst_range.clone().rev() {
            let i = idx as usize;
            if i >= n {
                continue;
            }
            let cnt = core::array::from_fn(|k| lc.cnt[k] - idle[b][k]);
            p.at[i] = cnt;
            for k in 0..2 {
                p.block_peak[b][k] = p.block_peak[b][k].max(cnt[k]);
            }
            if is_call(&func.insts[i]) {
                p.call_at[i] = true;
                p.block_has_call[b] = true;
                for k in 0..2 {
                    p.block_call_peak[b][k] = p.block_call_peak[b][k].max(cnt[k]);
                }
            }
            lc.remove(idx);
            // Phi operands are edge uses, in the predecessors' live-out.
            if !matches!(func.insts[i], Inst::Phi { .. }) && reads[i] {
                for_each_operand(&func.insts[i], |op| lc.add(op));
            }
        }
    }
    #[cfg(feature = "codegen_test")]
    if profiling() {
        let peak = |k: usize| p.block_peak.iter().map(|row| row[k]).max().unwrap_or(0);
        std::eprintln!("pressure peak {} {} {}", func.name, peak(GPR), peak(FP));
    }
    p
}

const MAX_REGION_BLOCKS: usize = 24;
const MAX_REGION_INSTS: u32 = 256;

/// A merge's cost: peak live count over its region, count at its calls,
/// whether the region calls at all, and the deepest loop nesting reached.
pub(crate) struct Cost {
    pub(crate) peak: [u32; 2],
    pub(crate) call_peak: Option<[u32; 2]>,
    /// Maximum additions in interior blocks whose calls had nothing
    /// live. A block-wide estimate can include registers used away
    /// from the call. Keep it separate from the measured call peaks.
    pub(crate) empty_call_peak: Option<[u32; 2]>,
    pub(crate) hottest: u32,
}

/// The analyses the gate reads, plus the scratch its region walk reuses.
pub(crate) struct Regions<'a> {
    preds: &'a crate::badc_codegen::ssa::mem2reg::Preds,
    p: &'a Pressure,
    depth: &'a [u32],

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

impl<'a> Regions<'a> {
    pub(crate) fn new(p: &'a Pressure, preds: &'a super::mem2reg::Preds, depth: &'a [u32]) -> Self {
        let nb = depth.len();
        Self {
            preds,
            p,
            depth,
            seen: alloc::vec![u32::MAX; nb],
            stamp_gen: 0,
            stack: Vec::new(),
            extra_block: alloc::vec![[0; 2]; nb],
            extra_inst: alloc::vec![[0; 2]; p.at.len()],
            extra_inst_peak: alloc::vec![[0; 2]; nb],
            region: Vec::new(),
            spans: Vec::new(),
        }
    }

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
        let call = self.p.block_call_peak[x as usize];
        for k in 0..2 {
            let add = self.extra_block[x as usize][k] + self.extra_inst_peak[x as usize][k];
            c.peak[k] = c.peak[k].max(self.p.block_peak[x as usize][k] + add);
            if self.p.block_has_call[x as usize] {
                let peak = if call == [0, 0] {
                    &mut c.empty_call_peak
                } else {
                    &mut c.call_peak
                };
                let cp = peak.get_or_insert([0; 2]);
                cp[k] = cp[k].max(call[k] + add);
            }
        }
        c.hottest = c.hottest.max(self.depth[x as usize]);
    }

    pub(crate) fn region_cost(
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
            empty_call_peak: None,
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

    pub(crate) fn charge(&mut self, bank: usize) {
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
    }
}

/// Functions with a reserved frame base or a naked ABI have smaller banks.
pub(crate) struct Limits {
    target: crate::badc_codegen::target::Target,
    fixed: super::FixedRegs,
    usual: super::reg_alloc::BankCapacity,
}

impl Limits {
    pub(crate) fn new(
        target: crate::badc_codegen::target::Target,
        fixed: super::FixedRegs,
    ) -> Self {
        Self {
            target,
            fixed,
            usual: super::reg_alloc::bank_capacity(target, fixed),
        }
    }

    pub(crate) fn of(&self, func: &FunctionSsa) -> super::reg_alloc::BankCapacity {
        let reserved = super::emit_common::fixed_for_function(func, self.target, self.fixed);
        if reserved == self.fixed {
            self.usual
        } else {
            super::reg_alloc::bank_capacity(self.target, reserved)
        }
    }
}

/// Live counts after each instruction of a single straight-line leaf.
pub(crate) struct Leaf {
    at: Vec<[u32; 2]>,
    last: Vec<usize>,
}

pub(crate) struct Extension {
    value: usize,
    bank: usize,
    end: usize,
    pub(crate) peak: [u32; 2],
    pub(crate) limiting: [usize; 2],
}

impl Leaf {
    pub(crate) fn new(func: &FunctionSsa) -> Option<Self> {
        let [block] = &func.blocks[..] else {
            return None;
        };
        if !matches!(
            block.terminator,
            crate::badc_codegen::ir::Terminator::Return(_)
        ) || func
            .insts
            .iter()
            .any(|inst| is_call(inst) || matches!(inst, Inst::InlineAsm { .. } | Inst::Phi { .. }))
        {
            return None;
        }
        let counts = super::operands::compute_use_counts(func);
        let reads = super::operands::operands_read(func, &counts);
        let mut last: Vec<_> = (0..reads.len()).collect();
        for (i, inst) in func.insts.iter().enumerate() {
            if reads[i] {
                for_each_operand(inst, |v| {
                    if let Some(slot) = last.get_mut(v as usize) {
                        *slot = i
                    }
                });
            }
        }
        block.terminator.for_each_operand(|v| {
            if let Some(slot) = last.get_mut(v as usize) {
                *slot = reads.len()
            }
        });
        Some(Self {
            at: pressure(func, &reads).at,
            last,
        })
    }

    pub(crate) fn extension(
        &self,
        value: ValueId,
        end: usize,
        bank: usize,
        temporaries: [u32; 2],
    ) -> Extension {
        let value = value as usize;
        let mut proposal = Extension {
            value,
            bank,
            end,
            peak: [0; 2],
            limiting: [end; 2],
        };
        for (i, row) in self.at.iter().enumerate().take(end).skip(self.last[value]) {
            for (k, &extra) in temporaries.iter().enumerate() {
                let n = row[k] + u32::from(k == bank) + extra;
                if n > proposal.peak[k] {
                    proposal.peak[k] = n;
                    proposal.limiting[k] = i;
                }
            }
        }
        proposal
    }

    pub(crate) fn accept(&mut self, change: Extension, redirect: bool) {
        let Extension {
            value, bank, end, ..
        } = change;
        for i in self.last[value]..end {
            self.at[i][bank] += 1;
        }
        // A redirected source takes over the reload's existing interval.
        let last = if redirect { self.last[end] } else { end };
        self.last[value] = self.last[value].max(last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::badc_codegen::ir::{Block, FpCastKind, LoadKind, Terminator};
    use alloc::vec;

    fn block(inst_range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        }
    }

    #[test]
    fn naked_functions_reserve_preserved_registers_before_scoring() {
        use crate::badc_codegen::FixedRegs;
        use crate::badc_codegen::target::Target;
        super::super::reg_alloc::with_default_registers(|| {
            let f = FunctionSsa {
                is_naked: true,
                on_frames: Default::default(),
                ..Default::default()
            };
            for target in [Target::LinuxX64, Target::WindowsX64, Target::LinuxAarch64] {
                let l = Limits::new(target, FixedRegs::NONE);
                let naked = l.of(&f);
                assert!(naked.total[GPR] < l.usual.total[GPR]);
                assert_eq!(naked.callee, [0, 0]);
            }
        });
    }

    /// A loop in a loop. The inner one reads `v3` alone, so the parameters
    /// hold no register in it; the outer one reads all of them but `v2`.
    #[test]
    fn a_value_idle_in_a_loop_holds_no_register_there() {
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let add = |lhs, rhs| Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Add,
            lhs,
            rhs,
        };
        let back_to = |target, cond, fall_through| Terminator::Bnz {
            cond,
            target,
            fall_through,
        };
        let f = FunctionSsa {
            insts: vec![
                param(0),
                param(1),
                param(2),
                add(1, 1),
                add(3, 3),
                add(0, 4),
                add(2, 5),
            ]
            .into(),
            blocks: vec![
                block(0..3, Terminator::Jmp(1)),
                block(3..4, Terminator::Jmp(2)),
                block(4..5, back_to(2, 4, 3)),
                block(5..6, back_to(1, 5, 4)),
                block(6..7, Terminator::Return(Some(6))),
            ]
            .into(),
            ..Default::default()
        };
        let p = pressure(&f, &[true; 7]);
        let words: Vec<u32> = p.at.iter().map(|at| at[GPR]).collect();
        assert_eq!(words, [1, 2, 3, 3, 2, 3, 1]);
    }

    #[test]
    fn empty_call_bank_still_counts_the_first_extension() {
        let f = FunctionSsa {
            insts: vec![
                Inst::Imm(1),
                Inst::CallIndirect {
                    target: 0,
                    call: Default::default(),
                },
                Inst::Imm(2),
            ]
            .into(),
            blocks: vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..2, Terminator::Jmp(2)),
                block(2..3, Terminator::Return(Some(2))),
            ]
            .into(),
            ..Default::default()
        };
        let p = pressure(&f, &[true; 3]);
        let preds = super::super::mem2reg::predecessors(&f);
        let mut regions = Regions::new(&p, &preds, &[0, 0, 0]);
        let query = |r: &mut Regions<'_>| {
            let cost = r.region_cost(&f, 0, 2, 0, 2).unwrap();
            assert_eq!(cost.call_peak, None);
            cost.empty_call_peak
        };
        assert_eq!(query(&mut regions), Some([0, 0]));
        regions.charge(FP);
        assert_eq!(query(&mut regions), Some([0, 1]));
        regions.charge(GPR);
        assert_eq!(query(&mut regions), Some([1, 1]));
    }

    #[test]
    fn leaf_peaks_follow_last_uses_in_both_banks_and_exclude_calls() {
        let mut f = FunctionSsa {
            insts: vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::F64,
                },
                Inst::Neg(0),
                Inst::FpCast {
                    kind: FpCastKind::FpBits,
                    value: 1,
                },
                Inst::Binop {
                    op: crate::badc_codegen::ir::BinOp::Add,
                    lhs: 0,
                    rhs: 3,
                },
            ]
            .into(),
            blocks: vec![block(0..5, Terminator::Return(Some(4)))].into(),
            ..Default::default()
        };
        let leaf = Leaf::new(&f).unwrap();
        assert_eq!(leaf.at, [[1, 0], [1, 1], [1, 1], [2, 0], [1, 0]]);
        assert_eq!(leaf.last, [4, 3, 2, 4, 5]);
        for call in [
            Inst::Call {
                target_pc: 0,
                call: Default::default(),
            },
            Inst::CallIndirect {
                target: 0,
                call: Default::default(),
            },
        ] {
            f.insts[2] = call;
            assert!(Leaf::new(&f).is_none());
        }
    }

    #[test]
    fn accepted_ranges_charge_only_new_overlap_in_their_bank() {
        let mut p = Leaf {
            at: alloc::vec![[1,5];10],
            last: (0..10).collect(),
        };
        let a = p.extension(0, 4, GPR, [0, 0]);
        assert_eq!(a.peak, [2, 5]);
        p.accept(a, false);
        assert_eq!(p.extension(0, 3, GPR, [0, 0]).peak, [0, 0]);
        let overlap = p.extension(2, 6, GPR, [0, 0]);
        assert_eq!(overlap.peak, [3, 5]);
        assert_eq!(overlap.limiting[GPR], 2);
        assert_eq!(p.extension(4, 7, GPR, [0, 0]).peak, [2, 5]);
        assert_eq!(p.extension(2, 6, FP, [1, 0]).peak, [3, 6]);
        p.last[7] = 9;
        let b = p.extension(4, 7, GPR, [0, 0]);
        p.accept(b, true);
        assert_eq!(p.last[4], 9);
        assert_eq!(p.at[8], [1, 5]);
    }
}
