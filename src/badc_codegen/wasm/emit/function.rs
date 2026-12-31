//! Per-function prologue, epilogue, structured CFG emission, and dispatch loop.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::FuncEmitter;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{
    BinOp, BlockId, Inst, LoadKind, Terminator, ValueId, is_int_comparison_op,
};
use crate::badc_codegen::ssa::{emit_common, tail_call};
use crate::badc_codegen::wasm::abi::{ParamLowering, ReturnLowering, WasmFuncType};
use crate::badc_codegen::wasm::cfg::{
    BranchAction, StructNode, StructTerm, StructuredCfg, phi_edge_moves,
};
use crate::badc_codegen::wasm::encode::{BlockType, MemArg, ValType, op};
use crate::badc_codegen::wasm::locals::ParamHome;

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    /// Emit the complete Wasm bytecode body for `self.func`.
    pub(crate) fn emit_function(&mut self, cfg: &StructuredCfg) -> Result<(), C5Error> {
        if let Some(v) = tail_call::misplaced_required_call(self.func) {
            return Err(self.required_error(v, tail_call::Decline::NotReturned.text()));
        }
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
                    self.emit_ptr_const(u64::from(self.layout.frame_bytes));
                    self.emit_ptr_sub();
                }
                if self.layout.frame_align > 16 {
                    let mask = !u64::from(self.layout.frame_align - 1);
                    self.emit_ptr_const(mask);
                    self.emit_ptr_and();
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
            self.emit_ptr_const(u64::from(self.layout.frame_bytes));
            self.emit_ptr_add();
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
                    let tail_rv = match term {
                        StructTerm::Return(rv) => Some(*rv),
                        StructTerm::Jmp(BranchAction::Branch { to }) => {
                            self.resolve_tail_return_target(*block, *to)
                        }
                        _ => None,
                    };
                    if let Some(rv) = tail_rv
                        && let Some(call_v) = self.detect_tail_call(*block, rv)?
                    {
                        self.emit_block_insts_until(*block, Some(call_v))?;
                        self.emit_tail_call_inst(call_v)?;
                    } else {
                        self.emit_block_insts(*block)?;
                        self.emit_struct_term(*block, term)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn record_src(&mut self, src: crate::badc_codegen::ir::InstSrc) {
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
        self.emit_block_insts_until(block, None)
    }

    fn emit_block_insts_until(
        &mut self,
        block: BlockId,
        stop_before: Option<ValueId>,
    ) -> Result<(), C5Error> {
        let range = self.func.blocks[block as usize].inst_range.clone();
        for v in range {
            if stop_before == Some(v) {
                break;
            }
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

    fn unwrap_tail_noop(&self, v: ValueId, ret_i32: bool) -> Option<ValueId> {
        match self.func.insts[v as usize] {
            Inst::Copy { value, .. } if self.val_type(v) == self.val_type(value) => Some(value),
            Inst::Extend { value, kind, .. }
                if matches!(kind, LoadKind::I32 | LoadKind::U32)
                    && (ret_i32
                        || (self.val_type(v) == ValType::I32
                            && self.val_type(value) == ValType::I32)) =>
            {
                Some(value)
            }
            Inst::BinopI {
                op: BinOp::And,
                lhs,
                rhs_imm,
            } if (rhs_imm as u32) == u32::MAX
                && (ret_i32
                    || (self.val_type(v) == ValType::I32
                        && self.val_type(lhs) == ValType::I32)) =>
            {
                Some(lhs)
            }
            _ => None,
        }
    }

    fn resolve_tail_return_target(&self, pred: BlockId, to: BlockId) -> Option<Option<ValueId>> {
        if !self.ctx.wasm_tail_call || pred == to {
            return None;
        }
        // Walk forward across up to 32 pure pass-through merge blocks (`Phi` + `Jmp`)
        // to find a `Terminator::Return(rv)`, then trace `rv` back to `pred`.
        let mut chain: Vec<(BlockId, BlockId)> = Vec::new();
        let mut cur_pred = pred;
        let mut cur = to;
        let mut rv = loop {
            if chain.len() >= 32 || chain.iter().any(|&(_, b)| b == cur) {
                return None;
            }
            let blk = &self.func.blocks[cur as usize];
            for v in blk.inst_range.clone() {
                if !self.layout.live[v as usize] {
                    continue;
                }
                match self.func.insts[v as usize] {
                    Inst::Phi { .. }
                    | Inst::Copy { .. }
                    | Inst::Extend { .. }
                    | Inst::BinopI { op: BinOp::And, .. }
                    | Inst::Imm(_)
                    | Inst::Undef
                    | Inst::AllocaInit(_)
                    | Inst::LifetimeEnd(_) => {}
                    _ => return None,
                }
            }
            chain.push((cur_pred, cur));
            match blk.terminator {
                Terminator::Return(r) => break r,
                Terminator::Jmp(next) if next != cur => {
                    cur_pred = cur;
                    cur = next;
                }
                _ => return None,
            }
        };
        if self.abi.sig.results.is_empty() {
            return Some(None);
        }
        let ret_i32 = self.abi.sig.results.as_slice() == [ValType::I32];
        for &(p, c) in chain.iter().rev() {
            let range = self.func.blocks[c as usize].inst_range.clone();
            while let Some(v) = rv {
                if !range.contains(&v) {
                    break;
                }
                if let Inst::Phi { incoming, .. } = &self.func.insts[v as usize] {
                    let &(_, src) = incoming.iter().find(|&&(inc_p, _)| inc_p == p)?;
                    rv = Some(src);
                    break;
                }
                rv = Some(self.unwrap_tail_noop(v, ret_i32)?);
            }
        }
        Some(rv)
    }

    /// The call `block` returns that is made as `return_call`: one the
    /// language requires, which fails the function at the call when it
    /// cannot be made, or one the frame allows.
    fn detect_tail_call(
        &self,
        block: BlockId,
        rv: Option<ValueId>,
    ) -> Result<Option<ValueId>, C5Error> {
        let required = tail_call::required_call(self.func, &self.func.blocks[block as usize]);
        let found = self.find_tail_call(block, rv, required.is_some());
        let Some(v) = required.filter(|&v| found != Some(v)) else {
            return Ok(found);
        };
        let why = match self.ctx.wasm_tail_call {
            true => "the callee's signature or result differs",
            false => "the tail-call feature is off (-mtail-call)",
        };
        Err(self.required_error(v, why))
    }

    /// The report on the required tail call `v`, which is not made for `why`.
    fn required_error(&self, v: ValueId, why: &str) -> C5Error {
        let e = emit_common::Unsupported::at(tail_call::required_text(why), v);
        let arch = if self.ctx.target.is_wasm64() {
            "wasm64"
        } else {
            "wasm32"
        };
        let loc = (self.ctx.unit_idx == 0)
            .then(|| emit_common::inst_loc(self.ctx.program, self.func, v as usize))
            .flatten();
        emit_common::unsupported_error(&e, arch, &self.func.name, loc)
    }

    /// [`Self::detect_tail_call`]'s call: under `required`, whatever the
    /// frame holds, its addresses and a `setjmp` buffer being the program's
    /// to keep from use once the function has ended.
    fn find_tail_call(
        &self,
        block: BlockId,
        rv: Option<ValueId>,
        required: bool,
    ) -> Option<ValueId> {
        if !self.ctx.wasm_tail_call {
            return None;
        }
        if !required
            && (matches!(self.abi.ret, ReturnLowering::UnboxedAgg { .. })
                || !self.setjmp_sites.is_empty()
                || self.layout.saved_sp_local.is_some()
                || (self.func.insts.iter()).any(|i| matches!(i, Inst::LocalAddr(_))))
        {
            return None;
        }
        let range = self.func.blocks[block as usize].inst_range.clone();
        let mut target_rv = rv;
        let mut skipped_noops: Vec<ValueId> = Vec::new();
        let ret_i32 = self.abi.sig.results.as_slice() == [ValType::I32];
        while let Some(v) = target_rv {
            if !range.contains(&v) {
                break;
            }
            let Some(inner) = self.unwrap_tail_noop(v, ret_i32) else {
                break;
            };
            skipped_noops.push(v);
            target_rv = Some(inner);
        }
        let mut last_call = None;
        for v in range.rev() {
            let vi = v as usize;
            if !self.layout.live[vi] || skipped_noops.contains(&v) {
                continue;
            }
            match &self.func.insts[vi] {
                Inst::Imm(_) | Inst::Undef | Inst::AllocaInit(_) | Inst::LifetimeEnd(_) => continue,
                Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. } => {
                    last_call = Some(v);
                    break;
                }
                _ => return None,
            }
        }
        let call_v = last_call?;
        if !self.abi.sig.results.is_empty() && target_rv != Some(call_v) {
            return None;
        }
        self.can_emit_tail_call(call_v).then_some(call_v)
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
        if self.layout.tree_inline[cond as usize] {
            match self.func.insts[cond as usize] {
                Inst::Binop { op: bop, lhs, rhs } if is_int_comparison_op(bop) => {
                    let eff = if invert {
                        Self::invert_int_cmp(bop)
                    } else {
                        Some(bop)
                    };
                    if let Some(eff) = eff {
                        if self.layout.is_cmp32(self.func, cond) {
                            self.emit_i32(lhs);
                            self.emit_i32(rhs);
                            self.emit_int_cmp_op_i32(eff);
                        } else {
                            self.emit_i64(lhs);
                            self.emit_i64(rhs);
                            self.emit_int_cmp_op_i64(eff);
                        }
                        return;
                    }
                }
                Inst::BinopI {
                    op: bop,
                    lhs,
                    rhs_imm,
                } if is_int_comparison_op(bop) => {
                    let eff = if invert {
                        Self::invert_int_cmp(bop)
                    } else {
                        Some(bop)
                    };
                    if let Some(eff) = eff {
                        if self.layout.is_cmp32(self.func, cond) {
                            self.emit_i32(lhs);
                            if rhs_imm == 0 && matches!(eff, BinOp::Ne | BinOp::Ugt) {
                                // `if` / `br_if` already test `!= 0` on i32.
                            } else if rhs_imm == 0 && matches!(eff, BinOp::Eq | BinOp::Ule) {
                                self.enc.op(op::I32_EQZ);
                            } else {
                                self.enc.i32_const(rhs_imm as i32);
                                self.emit_int_cmp_op_i32(eff);
                            }
                        } else {
                            self.emit_i64(lhs);
                            if rhs_imm == 0 && matches!(eff, BinOp::Eq | BinOp::Ule) {
                                self.enc.op(op::I64_EQZ);
                            } else {
                                self.enc.i64_const(rhs_imm);
                                self.emit_int_cmp_op_i64(eff);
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
        let range = self.func.blocks[succ as usize].inst_range.clone();
        for dst_v in range {
            let Inst::Phi { incoming, .. } = &self.func.insts[dst_v as usize] else {
                break;
            };
            let dst_loc = self.layout.val_locals[dst_v as usize];
            if dst_loc == u32::MAX {
                continue;
            }
            if let Some(&(_, src_v)) = incoming.iter().find(|&&(p, _)| p == pred)
                && !matches!(self.func.insts.get(src_v as usize), Some(Inst::Undef))
                && src_v != dst_v
            {
                let src_loc = self.layout.val_locals[src_v as usize];
                if src_loc != dst_loc
                    || matches!(self.func.insts[src_v as usize], Inst::Imm(_) | Inst::Undef)
                {
                    return true;
                }
            }
        }
        false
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

    fn unique_jump_targets(targets: &[BlockId]) -> (Vec<BlockId>, Vec<u32>) {
        let mut unique: Vec<BlockId> = Vec::new();
        let mut unique_pos: BTreeMap<BlockId, u32> = BTreeMap::new();
        let mut case_depths: Vec<u32> = Vec::with_capacity(targets.len());
        for &t in targets {
            let pos = *unique_pos.entry(t).or_insert_with(|| {
                let p = unique.len() as u32;
                unique.push(t);
                p
            });
            case_depths.push(pos);
        }
        (unique, case_depths)
    }

    fn emit_jump_table(&mut self, block: BlockId, idx: ValueId, targets: &[BlockId]) {
        if targets.is_empty() {
            self.enc.unreachable();
            return;
        }
        let (unique, case_depths) = Self::unique_jump_targets(targets);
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
    /// `br_table` dispatcher keyed on `$__state` (`1..=K`), wrapped in a
    /// `try_table` catch loop when the function contains `setjmp` sites.
    fn emit_dispatch(
        &mut self,
        blocks: &[BlockId],
        block_to_id: &BTreeMap<BlockId, i32>,
    ) -> Result<(), C5Error> {
        let state = self.layout.state_local.expect("state local");
        let entry_id = block_to_id[&0];
        self.enc.i32_const(entry_id);
        self.enc.local_set(state);

        let active_setjmp = !self.setjmp_sites.is_empty()
            && self
                .setjmp_sites
                .iter()
                .any(|s| block_to_id.contains_key(&s.resume_block));
        let extra_depth: u32 = if active_setjmp { 2 } else { 0 };

        let k = blocks.len();
        self.enc.loop_(BlockType::Empty);
        if active_setjmp {
            let catch_ty = self.ctx.intern_type(WasmFuncType {
                params: Vec::new(),
                results: alloc::vec![self.ptr_ty(), ValType::I32],
            });
            self.emit_block_type_idx(catch_ty);
            self.emit_try_table_longjmp(0);
        }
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
            let tail_rv = match self.func.blocks[b as usize].terminator {
                Terminator::Return(rv) => Some(rv),
                Terminator::Jmp(to) => self.resolve_tail_return_target(b, to),
                _ => None,
            };
            if let Some(rv) = tail_rv
                && let Some(call_v) = self.detect_tail_call(b, rv)?
            {
                self.emit_block_insts_until(b, Some(call_v))?;
                self.emit_tail_call_inst(call_v)?;
                continue;
            }
            self.emit_block_insts(b)?;
            let loop_depth = (k - 1 - i) as u32 + extra_depth;
            self.emit_dispatch_term(b, block_to_id, state, loop_depth)?;
        }

        if active_setjmp {
            self.enc.unreachable();
            self.enc.end(); // end try_table
            self.enc.unreachable();
            self.enc.end(); // end $caught -> stack: [env (ptr_ty), val (i32)]

            let lj_env = self.layout.lj_env_local.expect("lj_env local");
            let lj_val = self.layout.lj_val_local.expect("lj_val local");
            let fp = self.layout.fp_local.expect("setjmp fp local");
            self.enc.local_set(lj_val);
            self.enc.local_set(lj_env);

            // Re-throw if this `longjmp` targets an outer activation frame.
            self.enc.local_get(lj_env);
            self.emit_ptr_load(0);
            self.enc.local_get(fp);
            self.emit_ptr_ne();
            self.enc.if_(BlockType::Empty);
            self.emit_epilogue();
            self.enc.local_get(lj_env);
            self.enc.local_get(lj_val);
            self.emit_throw_longjmp();
            self.enc.end();

            // Restore `$__stack_pointer` saved at the matching `setjmp` site.
            self.enc.local_get(lj_env);
            self.emit_ptr_load(16);
            self.emit_sp_set();

            // Dispatch on `site_id` (1..=S) to resume at the matching continuation block.
            let site_local = self.scratch_i32(0);
            self.enc.local_get(lj_env);
            self.enc.i32_load(MemArg::new(2, 8));
            self.enc.local_set(site_local);

            for site in self.setjmp_sites {
                let Some(&resume_id) = block_to_id.get(&site.resume_block) else {
                    continue;
                };
                self.enc.local_get(site_local);
                self.enc.i32_const(site.site_id as i32);
                self.enc.op(op::I32_EQ);
                self.enc.if_(BlockType::Empty);
                let dst = self.layout.val_locals[site.call_val as usize];
                if dst != u32::MAX {
                    self.enc.local_get(lj_val);
                    let dst_ty = self.val_type(site.call_val);
                    if dst_ty == ValType::I64 {
                        self.enc.op(op::I64_EXTEND_I32_S);
                    } else {
                        self.emit_convert(ValType::I32, dst_ty);
                    }
                    self.enc.local_set(dst);
                }
                self.enc.i32_const(resume_id);
                self.enc.local_set(state);
                self.enc.br(1); // continue $dispatch loop
                self.enc.end();
            }
            self.enc.unreachable();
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
                let (unique, case_depths) = Self::unique_jump_targets(targets);
                let m = unique.len();
                for _ in 0..m {
                    self.enc.block(BlockType::Empty);
                }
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
            Terminator::Invoke { normal, .. } => {
                self.emit_phi_moves(block, normal);
                self.enc.i32_const(block_to_id[&normal]);
                self.enc.local_set(state);
                self.enc.br(loop_depth);
            }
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
