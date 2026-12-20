//! Per-function prologue, epilogue, structured CFG emission, and dispatch loop.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::FuncEmitter;
use crate::c5::codegen::passes::narrow::is_cmp32;
use crate::c5::codegen::wasm::abi::{ParamLowering, ReturnLowering};
use crate::c5::codegen::wasm::cfg::{
    BranchAction, StructNode, StructTerm, StructuredCfg, phi_edge_moves,
};
use crate::c5::codegen::wasm::encode::{BlockType, MemArg, ValType, op};
use crate::c5::codegen::wasm::locals::ParamHome;
use crate::c5::error::C5Error;
use crate::c5::ir::{BinOp, BlockId, Inst, Terminator, ValueId, is_int_comparison_op};

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    /// Emit the complete Wasm bytecode body for `self.func`.
    pub(crate) fn emit_function(&mut self, cfg: &StructuredCfg) -> Result<(), C5Error> {
        self.emit_prologue();
        self.prologue_end = self.enc.len() as u32;
        match cfg {
            StructuredCfg::Tree(nodes) => self.emit_nodes(nodes)?,
            StructuredCfg::Dispatch {
                blocks,
                block_to_id,
            } => self.emit_dispatch(blocks, block_to_id)?,
        }
        // Every reachable C path returns, traps, or loops; close with
        // `unreachable` so Wasm validation accepts non-void functions whose
        // structured control ends after `block`/`loop`/`if`.
        if !self.abi.sig.results.is_empty() {
            self.enc.unreachable();
        }
        self.take_deferred_err()
    }

    fn emit_prologue(&mut self) {
        if self.layout.needs_stack {
            let fp = self.layout.fp_local.expect("fp local");
            if let Some(saved_sp) = self.layout.saved_sp_local {
                self.emit_sp_get();
                self.enc.local_set(saved_sp);
            }
            if self.layout.frame_bytes > 0 || self.layout.frame_align > 16 {
                self.emit_sp_get();
                if self.layout.frame_bytes > 0 {
                    self.enc.i32_const(self.layout.frame_bytes as i32);
                    self.enc.op(op::I32_SUB);
                }
                if self.layout.frame_align > 16 {
                    let mask = !(self.layout.frame_align - 1) as i32;
                    self.enc.i32_const(mask);
                    self.enc.op(op::I32_AND);
                }
                self.enc.local_tee(fp);
                self.emit_sp_set();
            } else {
                self.emit_sp_get();
                self.enc.local_set(fp);
            }
        }

        // Home incoming Wasm parameters into their promoted locals or frame slots.
        for pos in 0..self.func.n_params {
            let pl = self.abi.params[pos];
            let home = self.layout.param_homes[pos];
            match (pl, home) {
                (ParamLowering::Empty, _) | (_, ParamHome::Empty) => {}
                (
                    ParamLowering::Scalar { wasm_idx, ty },
                    ParamHome::Local { idx, ty: local_ty },
                ) => {
                    if idx != wasm_idx || ty != local_ty {
                        self.enc.local_get(wasm_idx);
                        self.emit_convert(ty, local_ty);
                        self.enc.local_set(idx);
                    }
                }
                (ParamLowering::Scalar { wasm_idx, ty }, ParamHome::Memory { offset }) => {
                    let fp = self.layout.fp_local.expect("fp local");
                    self.enc.local_get(fp);
                    self.enc.local_get(wasm_idx);
                    self.store_wasm_val(ty, offset, 0);
                }
                (ParamLowering::UnboxedAgg { wasm_idx, ty, size }, home) => {
                    let fp = self.layout.fp_local.expect("fp local");
                    let off = match home {
                        ParamHome::AggSlot { slot } => self
                            .layout
                            .slot_fp_offset(self.func, slot)
                            .expect("agg param slot"),
                        ParamHome::Memory { offset } => offset,
                        _ => continue,
                    };
                    self.enc.local_get(fp);
                    self.enc.local_get(wasm_idx);
                    self.store_wasm_val(ty, off, size);
                }
                (ParamLowering::PairI64 { wasm_lo, wasm_hi }, home) => {
                    let fp = self.layout.fp_local.expect("fp local");
                    let off = match home {
                        ParamHome::AggSlot { slot } => self
                            .layout
                            .slot_fp_offset(self.func, slot)
                            .expect("pair param slot"),
                        ParamHome::Memory { offset } => offset,
                        _ => continue,
                    };
                    self.enc.local_get(fp);
                    self.enc.local_get(wasm_lo);
                    self.enc.i64_store(MemArg::new(3, off));
                    self.enc.local_get(fp);
                    self.enc.local_get(wasm_hi);
                    self.enc.i64_store(MemArg::new(3, off + 8));
                }
                _ => {}
            }
        }
    }

    fn store_wasm_val(&mut self, ty: ValType, offset: u32, size_override: u8) {
        match ty {
            ValType::I32 => match size_override {
                1 => self.enc.i32_store8(MemArg::new(0, offset)),
                2 => self.enc.i32_store16(MemArg::new(1, offset)),
                _ => self.enc.i32_store(MemArg::new(2, offset)),
            },
            ValType::I64 => self.enc.i64_store(MemArg::new(3, offset)),
            ValType::F32 => self.enc.f32_store(MemArg::new(2, offset)),
            ValType::F64 => self.enc.f64_store(MemArg::new(3, offset)),
            ValType::V128 => self.enc.v128_store(MemArg::new(4, offset)),
            _ => self.enc.i64_store(MemArg::new(3, offset)),
        }
    }

    pub(crate) fn emit_epilogue(&mut self) {
        if !self.layout.needs_stack {
            return;
        }
        if let Some(saved_sp) = self.layout.saved_sp_local {
            self.enc.local_get(saved_sp);
            self.emit_sp_set();
        } else if self.layout.frame_bytes > 0 {
            let fp = self.layout.fp_local.expect("fp local");
            self.enc.local_get(fp);
            self.enc.i32_const(self.layout.frame_bytes as i32);
            self.enc.op(op::I32_ADD);
            self.emit_sp_set();
        }
    }

    fn emit_nodes(&mut self, nodes: &[StructNode]) -> Result<(), C5Error> {
        for node in nodes {
            match node {
                StructNode::Block { target, body } => {
                    self.enc.block(BlockType::Empty);
                    self.labels.push(*target);
                    self.emit_nodes(body)?;
                    self.labels.pop();
                    self.enc.end();
                }
                StructNode::Loop { header, body } => {
                    self.enc.loop_(BlockType::Empty);
                    self.labels.push(*header);
                    self.emit_nodes(body)?;
                    self.labels.pop();
                    self.enc.end();
                }
                StructNode::BasicBlock { block, term } => {
                    self.emit_block_insts(*block)?;
                    self.emit_struct_term(*block, term)?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn record_src(&mut self, src: crate::c5::ir::InstSrc) {
        if !self.emit_debug || src.line == 0 {
            return;
        }
        let off = self.enc.len() as u32;
        let file = src.file as u16;
        let line = src.line;
        let col = src.col as u16;
        if let Some(prev) = self.line_rows.last_mut() {
            if prev.file == file && prev.line == line {
                return;
            }
            if prev.offset == off {
                prev.file = file;
                prev.line = line;
                prev.col = col;
                return;
            }
        }
        self.enc.clear_peephole();
        self.line_rows.push(super::super::debug::WasmLineRow {
            offset: off,
            file,
            line,
            col,
        });
    }

    fn emit_block_insts(&mut self, block: BlockId) -> Result<(), C5Error> {
        let range = self.func.blocks[block as usize].inst_range.clone();
        for v in range {
            let vi = v as usize;
            if self.emit_debug
                && self.layout.live[vi]
                && !self.layout.tree_inline[vi]
                && !self.layout.direct_param_ref[vi]
                && let Some(&src) = self.func.inst_src.get(vi)
            {
                self.record_src(src);
            }
            self.emit_inst(v)?;
        }
        Ok(())
    }

    fn emit_branch_action(&mut self, pred: BlockId, action: &BranchAction) -> Result<(), C5Error> {
        match action {
            BranchAction::Branch { to } => {
                self.emit_phi_moves(pred, *to);
                let depth = self.label_depth(*to);
                self.enc.br(depth);
            }
            BranchAction::Inline { to, body } => {
                self.emit_phi_moves(pred, *to);
                self.emit_nodes(body)?;
            }
        }
        Ok(())
    }

    fn invert_int_cmp(bop: BinOp) -> Option<BinOp> {
        Some(match bop {
            BinOp::Eq => BinOp::Ne,
            BinOp::Ne => BinOp::Eq,
            BinOp::Lt => BinOp::Ge,
            BinOp::Gt => BinOp::Le,
            BinOp::Le => BinOp::Gt,
            BinOp::Ge => BinOp::Lt,
            BinOp::Ult => BinOp::Uge,
            BinOp::Ugt => BinOp::Ule,
            BinOp::Ule => BinOp::Ugt,
            BinOp::Uge => BinOp::Ult,
            _ => return None,
        })
    }

    fn emit_cond_i32(&mut self, cond: ValueId, invert: bool, low_word: bool) {
        if invert && self.layout.tree_inline[cond as usize] {
            match self.func.insts[cond as usize] {
                Inst::Binop { op: bop, lhs, rhs } if is_int_comparison_op(bop) => {
                    if let Some(inv) = Self::invert_int_cmp(bop) {
                        if is_cmp32(&self.func.cmp32, cond) {
                            self.emit_i32(lhs);
                            self.emit_i32(rhs);
                            self.emit_int_cmp_op_i32(inv);
                        } else {
                            self.emit_i64(lhs);
                            self.emit_i64(rhs);
                            self.emit_int_cmp_op_i64(inv);
                        }
                        return;
                    }
                }
                Inst::BinopI {
                    op: bop,
                    lhs,
                    rhs_imm,
                } if is_int_comparison_op(bop) => {
                    if let Some(inv) = Self::invert_int_cmp(bop) {
                        if is_cmp32(&self.func.cmp32, cond) {
                            self.emit_i32(lhs);
                            if inv == BinOp::Eq && rhs_imm as i32 == 0 {
                                self.enc.op(op::I32_EQZ);
                            } else {
                                self.enc.i32_const(rhs_imm as i32);
                                self.emit_int_cmp_op_i32(inv);
                            }
                        } else {
                            self.emit_i64(lhs);
                            if inv == BinOp::Eq && rhs_imm == 0 {
                                self.enc.op(op::I64_EQZ);
                            } else {
                                self.enc.i64_const(rhs_imm);
                                self.emit_int_cmp_op_i64(inv);
                            }
                        }
                        return;
                    }
                }
                _ => {}
            }
        }
        if low_word || self.val_type(cond) == ValType::I32 {
            self.emit_i32(cond);
            if invert {
                self.enc.op(op::I32_EQZ);
            }
        } else {
            self.emit_i64(cond);
            if invert {
                self.enc.op(op::I64_EQZ);
            } else {
                self.enc.i64_const(0);
                self.enc.op(op::I64_NE);
            }
        }
    }

    fn has_effective_phi_moves(&self, pred: BlockId, succ: BlockId) -> bool {
        phi_edge_moves(self.func, pred, succ)
            .iter()
            .any(|&(dst_v, src_v)| {
                let dst_loc = self.layout.val_locals[dst_v as usize];
                if dst_loc == u32::MAX {
                    return false;
                }
                let src_loc = self.layout.val_locals[src_v as usize];
                src_loc != dst_loc
                    || matches!(self.func.insts[src_v as usize], Inst::Imm(_) | Inst::Undef)
            })
    }

    fn emit_struct_term(&mut self, block: BlockId, term: &StructTerm) -> Result<(), C5Error> {
        self.record_src(self.func.blocks[block as usize].term_src);
        match term {
            StructTerm::Jmp(action) => self.emit_branch_action(block, action)?,
            StructTerm::Cond {
                cond,
                invert,
                low_word,
                then_,
                else_,
            } => {
                if let BranchAction::Branch { to } = then_
                    && !self.has_effective_phi_moves(block, *to)
                {
                    self.emit_cond_i32(*cond, *invert, *low_word);
                    let depth = self.label_depth(*to);
                    self.enc.br_if(depth);
                    self.emit_branch_action(block, else_)?;
                } else if let BranchAction::Branch { to } = else_
                    && !self.has_effective_phi_moves(block, *to)
                {
                    self.emit_cond_i32(*cond, !*invert, *low_word);
                    let depth = self.label_depth(*to);
                    self.enc.br_if(depth);
                    self.emit_branch_action(block, then_)?;
                } else {
                    self.emit_cond_i32(*cond, *invert, *low_word);
                    self.enc.if_(BlockType::Empty);
                    self.labels.push(BlockId::MAX);
                    self.emit_branch_action(block, then_)?;
                    self.enc.else_();
                    self.emit_branch_action(block, else_)?;
                    self.labels.pop();
                    self.enc.end();
                }
            }
            StructTerm::JumpTable { idx, targets } => {
                self.emit_jump_table(block, *idx, targets);
            }
            StructTerm::Return(rv) => self.emit_return(*rv),
            StructTerm::TailExt(binding_idx) => self.emit_tail_ext(*binding_idx)?,
            StructTerm::Unreachable => self.enc.unreachable(),
        }
        self.take_deferred_err()
    }

    fn emit_jump_table(&mut self, block: BlockId, idx: ValueId, targets: &[BlockId]) {
        if targets.is_empty() {
            self.enc.unreachable();
            return;
        }
        let mut unique: Vec<BlockId> = Vec::new();
        for &t in targets {
            if !unique.contains(&t) {
                unique.push(t);
            }
        }
        let any_moves = unique
            .iter()
            .any(|&t| self.has_effective_phi_moves(block, t));

        if !any_moves {
            let depths: Vec<u32> = targets.iter().map(|&t| self.label_depth(t)).collect();
            let default = *depths.last().unwrap();
            self.emit_i32(idx);
            self.enc.br_table(&depths, default);
            return;
        }

        // Wrap each unique target in a local block so phi edge moves execute
        // per target before branching to the enclosing label.
        let k = unique.len();
        for _ in 0..k {
            self.enc.block(BlockType::Empty);
            self.labels.push(BlockId::MAX);
        }
        let case_depths: Vec<u32> = targets
            .iter()
            .map(|t| unique.iter().position(|u| u == t).unwrap() as u32)
            .collect();
        let default = *case_depths.last().unwrap();
        self.emit_i32(idx);
        self.enc.br_table(&case_depths, default);
        for &t in &unique {
            self.labels.pop();
            self.enc.end();
            self.emit_phi_moves(block, t);
            let d = self.label_depth(t);
            self.enc.br(d);
        }
    }

    /// Lower an irreducible CFG or computed-goto function via a `loop` +
    /// `br_table` dispatcher keyed on `$__state` (`1..=K`).
    fn emit_dispatch(
        &mut self,
        blocks: &[BlockId],
        block_to_id: &BTreeMap<BlockId, i32>,
    ) -> Result<(), C5Error> {
        let state = self.layout.state_local.expect("state local");
        let entry_id = block_to_id[&0];
        self.enc.i32_const(entry_id);
        self.enc.local_set(state);

        let k = blocks.len();
        self.enc.loop_(BlockType::Empty);
        // Open `k` blocks for the `k` basic blocks + 1 innermost `$invalid`.
        for _ in 0..k {
            self.enc.block(BlockType::Empty);
        }
        self.enc.block(BlockType::Empty);
        self.enc.local_get(state);
        self.enc.i32_const(1);
        self.enc.op(op::I32_SUB);
        let targets: Vec<u32> = (1..=k as u32).collect();
        self.enc.br_table(&targets, 0);
        self.enc.end(); // end $invalid
        self.enc.unreachable();

        for (i, &b) in blocks.iter().enumerate() {
            self.enc.end(); // end $b_i
            self.emit_block_insts(b)?;
            let loop_depth = (k - 1 - i) as u32;
            self.emit_dispatch_term(b, block_to_id, state, loop_depth)?;
        }
        self.enc.end(); // end $dispatch loop
        Ok(())
    }

    fn emit_dispatch_term(
        &mut self,
        block: BlockId,
        block_to_id: &BTreeMap<BlockId, i32>,
        state: u32,
        loop_depth: u32,
    ) -> Result<(), C5Error> {
        self.record_src(self.func.blocks[block as usize].term_src);
        let low_word = self
            .func
            .low_word_tests
            .get(block as usize)
            .copied()
            .unwrap_or(false);
        let term = self.func.blocks[block as usize].terminator;
        match term {
            Terminator::Jmp(to) => {
                self.emit_phi_moves(block, to);
                self.enc.i32_const(block_to_id[&to]);
                self.enc.local_set(state);
                self.enc.br(loop_depth);
            }
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => {
                self.emit_cond_i32(cond, true, low_word);
                self.enc.if_(BlockType::Empty);
                self.emit_phi_moves(block, target);
                self.enc.i32_const(block_to_id[&target]);
                self.enc.local_set(state);
                self.enc.br(loop_depth + 1);
                self.enc.else_();
                self.emit_phi_moves(block, fall_through);
                self.enc.i32_const(block_to_id[&fall_through]);
                self.enc.local_set(state);
                self.enc.br(loop_depth + 1);
                self.enc.end();
            }
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => {
                self.emit_cond_i32(cond, false, low_word);
                self.enc.if_(BlockType::Empty);
                self.emit_phi_moves(block, target);
                self.enc.i32_const(block_to_id[&target]);
                self.enc.local_set(state);
                self.enc.br(loop_depth + 1);
                self.enc.else_();
                self.emit_phi_moves(block, fall_through);
                self.enc.i32_const(block_to_id[&fall_through]);
                self.enc.local_set(state);
                self.enc.br(loop_depth + 1);
                self.enc.end();
            }
            Terminator::GotoIndirect { target } => {
                // Collect phi edge moves for every computed-goto target block.
                let mut all_moves = Vec::new();
                for &t in self.func.computed_goto_targets.iter() {
                    all_moves.extend(phi_edge_moves(self.func, block, t));
                }
                self.emit_parallel_phi_moves(&all_moves);
                self.emit_i32(target);
                self.enc.local_set(state);
                self.enc.br(loop_depth);
            }
            Terminator::JumpTable { idx, table } => {
                let targets = &self.func.jump_tables[table as usize];
                if targets.is_empty() {
                    self.enc.unreachable();
                    return Ok(());
                }
                let mut unique: Vec<BlockId> = Vec::new();
                for &t in targets {
                    if !unique.contains(&t) {
                        unique.push(t);
                    }
                }
                let m = unique.len();
                for _ in 0..m {
                    self.enc.block(BlockType::Empty);
                }
                let case_depths: Vec<u32> = targets
                    .iter()
                    .map(|t| unique.iter().position(|u| u == t).unwrap() as u32)
                    .collect();
                let default = *case_depths.last().unwrap();
                self.emit_i32(idx);
                self.enc.br_table(&case_depths, default);
                for (ci, &t) in unique.iter().enumerate() {
                    self.enc.end();
                    self.emit_phi_moves(block, t);
                    self.enc.i32_const(block_to_id[&t]);
                    self.enc.local_set(state);
                    let remaining_case_blocks = (m - 1 - ci) as u32;
                    self.enc.br(loop_depth + remaining_case_blocks);
                }
            }
            Terminator::Return(rv) => self.emit_return(rv),
            Terminator::TailExt(binding_idx) => self.emit_tail_ext(binding_idx)?,
            Terminator::Unreachable => self.enc.unreachable(),
            Terminator::AsmGoto { .. } => {
                return Err(self.unsupported("`asm goto`"));
            }
        }
        Ok(())
    }

    pub(crate) fn emit_return(&mut self, rv: Option<ValueId>) {
        match self.abi.ret {
            ReturnLowering::Void => {}
            ReturnLowering::Scalar(ty) => match rv {
                Some(v) => self.emit_val_as(v, ty),
                None => self.emit_zero(ty),
            },
            ReturnLowering::UnboxedAgg { ty, size } => match rv {
                Some(addr_v) => {
                    self.emit_addr(addr_v);
                    match ty {
                        ValType::I32 => match size {
                            1 => self.enc.i32_load8_u(MemArg::new(0, 0)),
                            2 => self.enc.i32_load16_u(MemArg::new(1, 0)),
                            _ => self.enc.i32_load(MemArg::new(2, 0)),
                        },
                        ValType::I64 => self.enc.i64_load(MemArg::new(3, 0)),
                        ValType::F32 => self.enc.f32_load(MemArg::new(2, 0)),
                        ValType::F64 => self.enc.f64_load(MemArg::new(3, 0)),
                        ValType::V128 => self.enc.v128_load(MemArg::new(4, 0)),
                        _ => self.enc.i64_load(MemArg::new(3, 0)),
                    }
                }
                None => self.emit_zero(ty),
            },
        }
        self.emit_epilogue();
        self.enc.return_();
    }
}
