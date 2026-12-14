//! Per-bank pressure at instruction boundaries and across calls.
use super::liveness::BlockLiveness;
use super::operands::for_each_operand;
use super::reg_alloc::{produces_fp_result, produces_pred_result, produces_value};
use crate::c5::ir::{BlockId, FunctionSsa, Inst, ValueId};
use alloc::vec::Vec;

pub(crate) const GPR: usize = 0;
pub(crate) const FP: usize = 1;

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

/// The allocator's liveness view: `reads` from `operands_read`, so an
/// instruction the emitters skip keeps no operand live here either.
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
