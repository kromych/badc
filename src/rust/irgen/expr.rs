//! Per-function Rust HIR -> SSA lowering onto `badc`'s `SsaBuilder`.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{ArgAgg, ArgPlacement, CallConv, plan_param_regs_aggs};
use crate::c5::ir::{
    ArgWidths, AsmBlock, AsmConstraint, AsmOperand, AsmSeg, AtomicRmwOp, BinOp, BlockId,
    FpCastKind, FpMask, FunctionSsa, InstSrc, LoadKind, MemOrder, StoreKind, ValueId,
};
use crate::c5::op::Intrinsic;

use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::abi::RustReturnAbi;
use super::call::CallTarget;
use super::int128::*;
use super::{ModuleIrGen, compute_abi_sig, load_kind_for, store_kind_for};

#[derive(Debug, Clone, Copy)]
pub(super) enum IrVal {
    Void,
    Scalar(ValueId),
    Addr(ValueId),
}

#[derive(Debug, Clone, Copy)]
pub(super) enum AggDst {
    FreshSlot(i64),
    FreshAddr(ValueId),
    AsyncStateOffset(i64),
}

pub(super) struct ControlTarget {
    break_bb: BlockId,
    continue_bb: Option<BlockId>,
    result_slot: Option<(i64, TypeId)>,
    scope_depth: usize,
}

pub(super) struct FnIrGen<'a, 'b> {
    pub(super) m: &'a mut ModuleIrGen<'b>,
    pub(super) f: &'a HirFn,
    pub(super) b: SsaBuilder,
    pub(super) local_slots: Vec<i64>,
    pub(super) async_self_ptr: Option<ValueId>,
    pub(super) async_poll_bbs: Vec<BlockId>,
    pub(super) ret_out_slot: Option<i64>,
    pub(super) ret_abi: RustReturnAbi,
    pub(super) ret_ty: TypeId,
    pub(super) targets: BTreeMap<u32, ControlTarget>,
    pub(super) terminated: bool,
    pub(super) eq_stack: Vec<TypeId>,
    pub(super) scopes: Vec<Vec<i64>>,
    pub(super) let_extend_scope: Option<usize>,
    pub(super) addr_slot_origin: hashbrown::HashMap<ValueId, i64>,
}

fn extract_naked_asm_block(block: &HirBlock) -> Option<&str> {
    if block.stmts.is_empty()
        && let Some(t) = &block.tail
    {
        return extract_naked_asm(t);
    }
    if block.tail.is_none()
        && block.stmts.len() == 1
        && let HirStmt::Expr { expr, .. } = &block.stmts[0]
    {
        return extract_naked_asm(expr);
    }
    None
}

fn extract_naked_asm(expr: &HirExpr) -> Option<&str> {
    match &expr.kind {
        HirExprKind::NakedAsm { template, .. } => Some(template.as_str()),
        HirExprKind::Block { block, .. } => extract_naked_asm_block(block),
        _ => None,
    }
}

pub(crate) fn lower_fn(m: &mut ModuleIrGen<'_>, f: &HirFn) -> FunctionSsa {
    let ent_pc = m.fn_ent_pcs[&f.id];
    let abi = m.fn_abis[&f.id].clone();

    if let Some(asm_text) = extract_naked_asm_block(&f.body) {
        let mut b = SsaBuilder::new(ent_pc, abi.params.len(), false);
        b.set_name(f.link_name.clone());
        if !m.debug_info {
            b.disable_src();
        }
        let _ = b.inline_asm(
            alloc::boxed::Box::new(AsmBlock {
                template: asm_text.as_bytes().to_vec(),
                operands: Vec::new(),
                clobber_regs: 0,
                clobber_fp_regs: 0,
                clobber_memory: true,
                basic: true,
                volatile: true,
            }),
            Vec::new(),
        );
        b.return_none();
        b.set_end_pc(ent_pc + 1);
        let mut ssa = b.finish();
        ssa.is_naked = true;
        return ssa;
    }

    let mut b = SsaBuilder::new(ent_pc, abi.params.len(), false);
    b.set_name(f.link_name.clone());
    if !m.debug_info {
        b.disable_src();
    }
    b.set_param_widths(abi.widths);
    for (i, ap) in abi.params.iter().enumerate() {
        if ap.is_fp {
            b.mark_param_fp(i);
        }
    }
    if let Some(desc) = abi.ret_abi.agg_desc() {
        let idx = b.intern_agg_desc(desc.clone());
        b.set_ret_agg(idx);
    }
    if abi.ret_abi.is_indirect() {
        let slot = b.alloc_synthetic_local();
        b.set_indirect_result_slot(slot);
    }
    b.set_ret_is_fp(abi.ret_is_fp);
    if let Some(tag) = abi.ret_c5_tag {
        b.set_ret_type_tag(tag, m.target);
    }
    let _ = b.alloca_init(0);

    let mut local_slots = Vec::with_capacity(f.locals.len());
    for (idx, loc) in f.locals.iter().enumerate() {
        let in_async_state = f
            .async_meta
            .as_ref()
            .is_some_and(|meta| meta.local_offsets.get(idx).copied().flatten().is_some());
        if in_async_state || m.hir.types.is_zero_sized(loc.ty) {
            local_slots.push(0);
        } else if m.hir.types.is_aggregate(loc.ty) {
            let sz = m.hir.types.size_of(loc.ty).max(1) as i64;
            let al = m.hir.types.align_of(loc.ty).max(1) as i64;
            local_slots.push(b.alloc_synthetic_struct(sz, al));
        } else {
            local_slots.push(b.alloc_synthetic_local());
        }
    }

    let shift = usize::from(abi.ret_abi.is_out_ptr());
    let ret_out_slot = if abi.ret_abi.is_out_ptr() {
        Some(b.alloc_synthetic_local())
    } else {
        None
    };

    let mut param_agg_indices: Vec<Option<u32>> = vec![None; abi.params.len()];
    let mut param_local_slots: Vec<i64> = vec![0; abi.params.len()];
    let mut arg_aggs_for_plan: Vec<Option<ArgAgg>> = vec![None; abi.params.len()];
    let mut non_zst_params: Vec<(LocalId, TypeId, usize)> = Vec::new();
    let mut abi_idx = shift;
    for &(lid, pty) in &f.params {
        if m.hir.types.is_zero_sized(pty) {
            continue;
        }
        let pslot = local_slots[lid.0 as usize];
        if let Some(desc) = &abi.param_agg_descs[abi_idx] {
            arg_aggs_for_plan[abi_idx] = Some(ArgAgg::new(desc, m.target.abi()));
            param_agg_indices[abi_idx] = Some(b.intern_agg_desc(desc.clone()));
            param_local_slots[abi_idx] = pslot;
        }
        non_zst_params.push((lid, pty, abi_idx));
        abi_idx += 1;
    }
    if param_agg_indices.iter().any(Option::is_some) {
        b.set_param_aggs(param_agg_indices.clone(), param_local_slots);
    }

    let plan = plan_param_regs_aggs(
        abi.params.len(),
        &abi.fp_mask,
        m.target.abi(),
        &arg_aggs_for_plan,
        abi.widths,
    );
    let mut incoming: Vec<Option<ValueId>> = Vec::with_capacity(abi.params.len());
    for (i, ap) in abi.params.iter().enumerate() {
        if param_agg_indices[i].is_some() {
            incoming.push(None);
            continue;
        }
        let val = match plan.placements.get(i) {
            Some(ArgPlacement::IntReg(_)) => {
                let rk = match ap.load {
                    k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => k,
                    _ => LoadKind::I64,
                };
                b.param_ref(i as u32, rk)
            }
            Some(ArgPlacement::FpReg(_)) => {
                let v = b.param_ref(i as u32, ap.load);
                if ap.is_f32 { b.mark_f32(v) } else { v }
            }
            _ => {
                let v = b.load_local(2 + i as i64, ap.load);
                if ap.is_f32 { b.mark_f32(v) } else { v }
            }
        };
        incoming.push(Some(val));
    }

    if let Some(ro_slot) = ret_out_slot
        && let Some(val) = incoming[0]
    {
        b.store_local(ro_slot, val, StoreKind::I64);
    }
    for (lid, pty, aidx) in non_zst_params {
        if param_agg_indices[aidx].is_some() {
            continue;
        }
        let val = incoming[aidx].expect("incoming param");
        let slot = local_slots[lid.0 as usize];
        let abi_pty = m.hir.types.unwrap_transparent_abi(pty);
        if m.hir.types.is_aggregate(pty) {
            let dst = b.local_addr(slot);
            if !m.hir.types.is_aggregate(abi_pty) {
                b.store(dst, val, abi.params[aidx].store);
            } else {
                let sz = m.hir.types.size_of(pty) as i64;
                let al = m.hir.types.align_of(pty).max(1) as u32;
                if sz > 0 {
                    b.mcpy(dst, val, sz, al);
                }
            }
        } else {
            b.store_local(slot, val, abi.params[aidx].store);
        }
    }

    if m.debug_info {
        let file_idx = f.file.0;
        let line_map = m.line_maps.get(f.file.0 as usize);
        m.dwarf.record_fn_variables(
            &m.hir.types,
            f,
            ent_pc,
            &local_slots,
            file_idx,
            line_map,
            &mut m.variables,
        );
    }

    let mut async_self_ptr = None;
    let mut async_poll_bbs = Vec::new();
    let mut async_start_and_poison = None;
    if let Some(meta) = &f.async_meta {
        let self_slot = local_slots[meta.self_local.0 as usize];
        let self_pty = f.locals[meta.self_local.0 as usize].ty;
        let sp = if m.hir.types.is_aggregate(self_pty) {
            let a = b.local_addr(self_slot);
            b.load(a, LoadKind::I64)
        } else {
            b.load_local(self_slot, LoadKind::I64)
        };
        async_self_ptr = Some(sp);

        let bb_start = b.new_block();
        let bb_poison = b.new_block();
        for _ in 0..meta.await_points.len() {
            async_poll_bbs.push(b.new_block());
        }
        let state = b.load(sp, LoadKind::U32);
        if async_poll_bbs.is_empty() {
            b.branch_zero(state, bb_start, bb_poison);
        } else {
            let n_states = (1 + async_poll_bbs.len()) as i64;
            let inb = b.binop_imm(BinOp::Ult, state, n_states);
            let bb_disp = b.new_block();
            b.branch_zero(inb, bb_poison, bb_disp);
            b.switch_to(bb_disp);
            let mut targets = Vec::with_capacity(1 + async_poll_bbs.len());
            targets.push(bb_start);
            targets.extend_from_slice(&async_poll_bbs);
            b.jump_table(state, targets);
        }
        async_start_and_poison = Some((bb_start, bb_poison));
    }

    let mut ir = FnIrGen {
        m,
        f,
        b,
        local_slots,
        async_self_ptr,
        async_poll_bbs,
        ret_out_slot,
        ret_abi: abi.ret_abi,
        ret_ty: f.ret,
        targets: BTreeMap::new(),
        terminated: false,
        eq_stack: Vec::new(),
        scopes: vec![Vec::new()],
        let_extend_scope: None,
        addr_slot_origin: hashbrown::HashMap::new(),
    };

    ir.set_src(f.span);
    if let Some((bb_start, bb_poison)) = async_start_and_poison {
        ir.b.switch_to(bb_poison);
        ir.emit_trap_with_msg("async fn resumed after completion");
        ir.terminated = false;
        ir.b.switch_to(bb_start);
    }
    let body_val = ir.eval_block(&f.body);
    if !ir.terminated {
        if f.async_meta.is_some() {
            ir.emit_async_ready_return(body_val);
        } else {
            ir.emit_return(body_val, f.ret);
        }
    }
    ir.b.close_dead_blocks();
    ir.b.place_region_members();
    ir.b.set_end_pc(ent_pc + 1);
    ir.b.finish()
}

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn types(&self) -> &TypeTable {
        &self.m.hir.types
    }

    pub(super) fn set_src(&mut self, span: Span) {
        if !self.m.debug_info || (span.start == 0 && span.end == 0) {
            return;
        }
        let file = self.f.file.0;
        if let Some(lm) = self.m.line_maps.get(file as usize) {
            let line = lm.line_col(span.start).line;
            if line > 0 {
                self.b.set_src(InstSrc {
                    line,
                    file,
                    offset: span.start,
                });
            }
        }
    }

    pub(super) fn push_scope(&mut self) -> usize {
        let idx = self.scopes.len();
        self.scopes.push(Vec::new());
        idx
    }

    pub(super) fn record_scope_slot(&mut self, slot: i64) {
        if slot >= 0 || self.f.async_meta.is_some() {
            return;
        }
        let idx = self
            .let_extend_scope
            .unwrap_or_else(|| self.scopes.len().saturating_sub(1));
        if let Some(scope) = self.scopes.get_mut(idx)
            && scope.last() != Some(&slot)
        {
            scope.push(slot);
        }
    }

    pub(super) fn async_local_offset(&self, lid: LocalId) -> Option<u64> {
        self.f
            .async_meta
            .as_ref()
            .and_then(|meta| meta.local_offsets.get(lid.0 as usize).copied().flatten())
    }

    pub(super) fn local_has_storage(&self, lid: LocalId) -> bool {
        self.async_local_offset(lid).is_some() || self.local_slots[lid.0 as usize] != 0
    }

    pub(super) fn local_addr_of(&mut self, lid: LocalId) -> ValueId {
        if let Some(off) = self.async_local_offset(lid)
            && let Some(sp) = self.async_self_ptr
        {
            return if off == 0 {
                sp
            } else {
                self.b.binop_imm(BinOp::Add, sp, off as i64)
            };
        }
        let slot = self.local_slots[lid.0 as usize];
        if slot == 0 {
            let al = self
                .types()
                .align_of(self.f.locals[lid.0 as usize].ty)
                .max(1) as i64;
            self.b.imm(al)
        } else {
            self.local_addr_tracked(slot)
        }
    }

    pub(super) fn load_local_val(&mut self, lid: LocalId, ty: TypeId) -> IrVal {
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.async_local_offset(lid).is_some() {
            let addr = self.local_addr_of(lid);
            self.load_irval_from_addr(addr, ty, false)
        } else {
            let slot = self.local_slots[lid.0 as usize];
            self.load_irval_from_slot(slot, ty)
        }
    }

    pub(super) fn store_local_val(&mut self, lid: LocalId, val: IrVal, ty: TypeId) {
        if self.types().is_zero_sized(ty) {
            return;
        }
        if self.async_local_offset(lid).is_some() {
            let addr = self.local_addr_of(lid);
            self.store_irval_to_addr(addr, val, ty, false);
        } else {
            let slot = self.local_slots[lid.0 as usize];
            self.store_irval_to_slot(slot, val, ty);
        }
    }

    pub(super) fn emit_niche_is_none(
        &mut self,
        val: IrVal,
        src_addr: Option<ValueId>,
        ty: TypeId,
        niche: EnumNiche,
    ) -> ValueId {
        if !self.types().is_aggregate(ty) {
            let raw = self.as_scalar(val, ty);
            let nv = self.b.imm(niche.niche_val as i64);
            let nv = self.normalize_int(nv, niche.niche_ty);
            return self.b.binop(BinOp::Eq, raw, nv);
        }
        let addr = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
        let naddr = if niche.niche_offset == 0 {
            addr
        } else {
            self.b
                .binop_imm(BinOp::Add, addr, niche.niche_offset as i64)
        };
        if matches!(
            self.types().int_kind(niche.niche_ty),
            Some(IntKind::I128 | IntKind::U128)
        ) {
            let (lo, hi) = load_i128(&mut self.b, naddr);
            let both = self.b.binop(BinOp::Or, lo, hi);
            self.b.binop_imm(BinOp::Eq, both, 0)
        } else {
            let raw = self
                .b
                .load(naddr, load_kind_for(self.types(), niche.niche_ty));
            let nv = self.b.imm(niche.niche_val as i64);
            let nv = self.normalize_int(nv, niche.niche_ty);
            self.b.binop(BinOp::Eq, raw, nv)
        }
    }

    pub(super) fn emit_niche_none_val(
        &mut self,
        ty: TypeId,
        niche: EnumNiche,
        dst: Option<AggDst>,
    ) -> IrVal {
        if !self.types().is_aggregate(ty) {
            let nv = self.b.imm(niche.niche_val as i64);
            return IrVal::Scalar(self.normalize_int(nv, niche.niche_ty));
        }
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        let sz = self.types().size_of(ty) as i64;
        let al = self.types().align_of(ty).max(1) as u32;
        self.b.mzero(addr, sz, al);
        if niche.niche_val != 0 {
            let naddr = if niche.niche_offset == 0 {
                addr
            } else {
                self.b
                    .binop_imm(BinOp::Add, addr, niche.niche_offset as i64)
            };
            let nv = self.b.imm(niche.niche_val as i64);
            self.b
                .store(naddr, nv, store_kind_for(self.types(), niche.niche_ty));
        }
        IrVal::Addr(addr)
    }

    fn build_poll_value(
        &mut self,
        poll_ty: TypeId,
        variant_idx: u32,
        payload: Option<(IrVal, TypeId)>,
    ) -> IrVal {
        let (has_payload, tag_ty, payload_off, disc, size, align, niche) =
            match self.types().get(poll_ty).clone() {
                TypeKind::Enum(e) => {
                    let var = &e.variants[variant_idx as usize];
                    let foff = var.fields.first().map_or(0, |f| f.offset);
                    (
                        e.has_payload,
                        e.tag_ty,
                        e.payload_offset + foff,
                        var.discriminant,
                        e.size as i64,
                        e.align.max(1) as u32,
                        e.niche,
                    )
                }
                _ => return IrVal::Void,
            };
        if !has_payload {
            return IrVal::Scalar(self.b.imm(disc as i64));
        }
        if let Some(niche) = niche {
            if variant_idx as usize == niche.none_idx {
                return self.emit_niche_none_val(poll_ty, niche, None);
            }
            if !self.types().is_aggregate(poll_ty) {
                if let Some((pv, _pty)) = payload {
                    return IrVal::Scalar(self.as_scalar(pv, niche.niche_ty));
                }
                return IrVal::Scalar(self.b.imm(0));
            }
            let addr = self.alloc_temp_addr(poll_ty);
            if size as u64 > self.types().size_of(niche.payload_ty) {
                self.b.mzero(addr, size, align);
            }
            if let Some((pv, pty)) = payload
                && !self.types().is_zero_sized(pty)
            {
                self.store_irval_to_addr(addr, pv, pty, false);
            }
            return IrVal::Addr(addr);
        }
        let addr = self.alloc_temp_addr(poll_ty);
        self.b.mzero(addr, size, align);
        if tag_ty != TY_UNIT {
            let tag_v = self.b.imm(disc as i64);
            let tag_sk = store_kind_for(self.types(), tag_ty);
            self.b.store(addr, tag_v, tag_sk);
        }
        if let Some((pv, pty)) = payload
            && !self.types().is_zero_sized(pty)
        {
            let paddr = if payload_off == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, payload_off as i64)
            };
            self.store_irval_to_addr(paddr, pv, pty, false);
        }
        IrVal::Addr(addr)
    }

    pub(super) fn emit_async_ready_return(&mut self, val: IrVal) {
        if self.terminated {
            return;
        }
        let Some(meta) = self.f.async_meta.as_ref() else {
            return;
        };
        let poll_ty = meta.poll_enum_ty;
        let ready_idx = meta.ready_variant_idx;
        let out_ty = meta.output_ty;
        if let Some(sp) = self.async_self_ptr {
            let done_st = self.b.imm(u32::MAX as i64);
            self.b.store(sp, done_st, StoreKind::I32);
        }
        let poll_val = self.build_poll_value(poll_ty, ready_idx, Some((val, out_ty)));
        self.emit_return(poll_val, poll_ty);
    }

    pub(super) fn emit_async_pending_return(&mut self) {
        if self.terminated {
            return;
        }
        let Some(meta) = self.f.async_meta.as_ref() else {
            return;
        };
        let poll_ty = meta.poll_enum_ty;
        let pending_idx = meta.pending_variant_idx;
        let poll_val = self.build_poll_value(poll_ty, pending_idx, None);
        self.emit_return(poll_val, poll_ty);
    }

    pub(super) fn record_local_binding(&mut self, local: LocalId) {
        let i = local.0 as usize;
        if i < self.f.locals.len() && !self.f.locals[i].is_param {
            let slot = self.local_slots[i];
            if slot < 0
                && let Some(scope) = self.scopes.last_mut()
                && !scope.contains(&slot)
            {
                scope.push(slot);
            }
        }
    }

    pub(super) fn end_scope(&mut self, scope_idx: usize, keep_val: Option<IrVal>) {
        debug_assert_eq!(self.scopes.len(), scope_idx + 1);
        let slots = self.scopes.pop().unwrap_or_default();
        if self.terminated || slots.is_empty() {
            return;
        }
        let keep_slot = keep_val.and_then(|v| match v {
            IrVal::Addr(a) | IrVal::Scalar(a) => self.addr_slot_origin.get(&a).copied(),
            IrVal::Void => None,
        });
        for slot in slots {
            if Some(slot) == keep_slot {
                if let Some(parent) = self.scopes.last_mut()
                    && !parent.contains(&slot)
                {
                    parent.push(slot);
                }
            } else {
                let _ = self.b.lifetime_end(slot);
            }
        }
    }

    pub(super) fn end_scopes_down_to_except(
        &mut self,
        target_depth: usize,
        except_slot: Option<i64>,
    ) {
        if self.terminated {
            return;
        }
        for idx in (target_depth..self.scopes.len()).rev() {
            let len = self.scopes[idx].len();
            for j in (0..len).rev() {
                let slot = self.scopes[idx][j];
                if Some(slot) != except_slot {
                    let _ = self.b.lifetime_end(slot);
                }
            }
        }
    }

    pub(super) fn end_scopes_down_to(&mut self, target_depth: usize) {
        self.end_scopes_down_to_except(target_depth, None);
    }

    pub(super) fn local_addr_tracked(&mut self, slot: i64) -> ValueId {
        let addr = self.b.local_addr(slot);
        if slot < 0 {
            self.addr_slot_origin.insert(addr, slot);
        }
        addr
    }

    pub(super) fn propagate_slot_origin(&mut self, derived: ValueId, base: ValueId) {
        if let Some(&slot) = self.addr_slot_origin.get(&base) {
            self.addr_slot_origin.insert(derived, slot);
        }
    }

    pub(super) fn agg_dst_addr(&mut self, dst: AggDst) -> ValueId {
        match dst {
            AggDst::FreshSlot(s) => self.local_addr_tracked(s),
            AggDst::FreshAddr(a) => a,
            AggDst::AsyncStateOffset(off) => {
                let sp = self.async_self_ptr.expect("async self ptr");
                if off == 0 {
                    sp
                } else {
                    self.b.binop_imm(BinOp::Add, sp, off)
                }
            }
        }
    }

    pub(super) fn alloc_temp_slot(&mut self, ty: TypeId) -> i64 {
        if self.types().is_zero_sized(ty) {
            return 0;
        }
        let sz = self.types().size_of(ty).max(1) as i64;
        let al = self.types().align_of(ty).max(1) as i64;
        let slot = if self.types().is_aggregate(ty) {
            self.b.alloc_synthetic_struct(sz, al)
        } else {
            self.b.alloc_synthetic_local()
        };
        self.record_scope_slot(slot);
        slot
    }

    pub(super) fn alloc_temp_addr(&mut self, ty: TypeId) -> ValueId {
        let slot = self.alloc_temp_slot(ty);
        if slot == 0 {
            self.b.imm(self.types().align_of(ty).max(1) as i64)
        } else {
            self.local_addr_tracked(slot)
        }
    }

    pub(super) fn materialize_addr(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        match val {
            IrVal::Addr(a) => a,
            IrVal::Scalar(v) => {
                let slot = self.alloc_temp_slot(ty);
                let sk = store_kind_for(self.types(), ty);
                self.b.store_local(slot, v, sk);
                self.local_addr_tracked(slot)
            }
            IrVal::Void => self.b.imm(self.types().align_of(ty).max(1) as i64),
        }
    }

    pub(super) fn materialize_fresh_temp_addr(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        if self.types().is_zero_sized(ty) {
            return self.b.imm(self.types().align_of(ty).max(1) as i64);
        }
        let slot = self.alloc_temp_slot(ty);
        self.store_irval_to_slot(slot, val, ty);
        self.local_addr_tracked(slot)
    }

    pub(super) fn as_scalar(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        match val {
            IrVal::Scalar(v) => v,
            IrVal::Addr(a) => {
                let lk = load_kind_for(self.types(), ty);
                let v = self.b.load(a, lk);
                if ty == TY_F32 { self.b.mark_f32(v) } else { v }
            }
            IrVal::Void => self.b.imm(0),
        }
    }

    pub(super) fn store_irval_to_slot(&mut self, slot: i64, val: IrVal, ty: TypeId) {
        if slot == 0 || self.types().is_zero_sized(ty) {
            return;
        }
        if self.types().is_aggregate(ty) {
            let src = self.materialize_addr(val, ty);
            let dst = self.b.local_addr(slot);
            let sz = self.types().size_of(ty) as i64;
            let al = self.types().align_of(ty).max(1) as u32;
            self.b.mcpy(dst, src, sz, al);
        } else {
            let v = self.as_scalar(val, ty);
            let sk = store_kind_for(self.types(), ty);
            self.b.store_local(slot, v, sk);
        }
    }

    pub(super) fn store_irval_to_addr(
        &mut self,
        dst: ValueId,
        val: IrVal,
        ty: TypeId,
        packed: bool,
    ) {
        if self.types().is_zero_sized(ty) {
            return;
        }
        if self.types().is_aggregate(ty) {
            let src = self.materialize_addr(val, ty);
            let sz = self.types().size_of(ty) as i64;
            let al = if packed {
                1
            } else {
                self.types().align_of(ty).max(1) as u32
            };
            self.b.mcpy(dst, src, sz, al);
        } else {
            let v = self.as_scalar(val, ty);
            let sk = store_kind_for(self.types(), ty);
            if packed {
                self.b.store_at(dst, v, sk, false, 1);
            } else {
                self.b.store(dst, v, sk);
            }
        }
    }

    pub(super) fn load_irval_from_slot(&mut self, slot: i64, ty: TypeId) -> IrVal {
        if slot == 0 || self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.types().is_aggregate(ty) {
            IrVal::Addr(self.local_addr_tracked(slot))
        } else {
            let lk = load_kind_for(self.types(), ty);
            let v = self.b.load_local(slot, lk);
            IrVal::Scalar(if ty == TY_F32 { self.b.mark_f32(v) } else { v })
        }
    }

    pub(super) fn load_irval_from_addr(
        &mut self,
        addr: ValueId,
        ty: TypeId,
        packed: bool,
    ) -> IrVal {
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.types().is_aggregate(ty) {
            IrVal::Addr(addr)
        } else {
            let lk = load_kind_for(self.types(), ty);
            let v = if packed {
                self.b.load_at(addr, lk, false, 1)
            } else {
                self.b.load(addr, lk)
            };
            IrVal::Scalar(if ty == TY_F32 { self.b.mark_f32(v) } else { v })
        }
    }

    pub(super) fn normalize_int(&mut self, v: ValueId, ty: TypeId) -> ValueId {
        match self.types().int_kind(ty) {
            Some(IntKind::I8) => self.b.extend(v, LoadKind::I8),
            Some(IntKind::I16) => self.b.extend(v, LoadKind::I16),
            Some(IntKind::I32) => self.b.extend(v, LoadKind::I32),
            Some(IntKind::U8) => self.b.binop_imm(BinOp::And, v, 0xff),
            Some(IntKind::U16) => self.b.binop_imm(BinOp::And, v, 0xffff),
            Some(IntKind::U32) => self.b.binop_imm(BinOp::And, v, 0xffff_ffff),
            _ => v,
        }
    }

    pub(super) fn emit_return(&mut self, val: IrVal, ty: TypeId) {
        if self.terminated {
            return;
        }
        if self.types().is_zero_sized(self.ret_ty) {
            self.end_scopes_down_to(0);
            self.b.return_none();
            self.terminated = true;
            return;
        }
        match &self.ret_abi {
            RustReturnAbi::Scalar => {
                let abi_ret = self.types().unwrap_transparent_abi(self.ret_ty);
                let _ = ty;
                let s = self.as_scalar(val, abi_ret);
                let keep = self.addr_slot_origin.get(&s).copied();
                self.end_scopes_down_to_except(0, keep);
                self.b.return_(s);
            }
            RustReturnAbi::OutPtr => {
                let out_slot = self.ret_out_slot.expect("out ptr slot");
                let dst = self.b.load_local(out_slot, LoadKind::I64);
                let src = self.materialize_addr(val, self.ret_ty);
                let sz = self.types().size_of(self.ret_ty) as i64;
                let al = self.types().align_of(self.ret_ty).max(1) as u32;
                self.b.mcpy(dst, src, sz, al);
                self.end_scopes_down_to(0);
                self.b.return_(dst);
            }
            RustReturnAbi::Regs(_) | RustReturnAbi::Indirect(_) => {
                let addr = self.materialize_addr(val, self.ret_ty);
                let keep = self.addr_slot_origin.get(&addr).copied();
                self.end_scopes_down_to_except(0, keep);
                self.b.return_(addr);
            }
        }
        self.terminated = true;
    }

    pub(super) fn emit_freestanding_panic(&mut self, msg: &str) {
        if let Some(ph_fid) = self.m.hir.panic_handler
            && let Some(&ph_pc) = self.m.fn_ent_pcs.get(&ph_fid)
        {
            let info_slot = self.b.alloc_synthetic_struct(16, 8);
            let info_addr = self.local_addr_tracked(info_slot);
            let msg_off = self.m.intern_bytes(msg.as_bytes(), false);
            let msg_ptr = self.b.imm_data(msg_off);
            let msg_len = self.b.imm(msg.len() as i64);
            self.b.store(info_addr, msg_ptr, StoreKind::I64);
            let len_addr = self.b.binop_imm(BinOp::Add, info_addr, 8);
            self.b.store(len_addr, msg_len, StoreKind::I64);
            let _ = self.b.call(
                ph_pc,
                vec![info_addr],
                1,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
        }
        let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.b.unreachable();
        self.terminated = true;
    }

    pub(super) fn emit_trap_with_msg(&mut self, msg: &str) {
        if self.terminated {
            return;
        }
        if self.m.freestanding || self.m.hir.panic_handler.is_some() {
            self.emit_freestanding_panic(msg);
            return;
        }
        let mut text = String::from("panicked: ");
        text.push_str(msg);
        text.push('\n');
        self.emit_write_stderr_bytes(text.as_bytes());
        if let Some(pc) = self.m.try_unwind_ent_pc {
            let _ = self
                .b
                .call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
        }
        let abort_bind = self.m.ensure_c_binding("abort");
        let _ = self
            .b
            .call_ext(abort_bind, Vec::new(), FpMask::EMPTY, false);
        let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.b.unreachable();
        self.terminated = true;
    }

    pub(super) fn emit_write_stderr_bytes(&mut self, bytes: &[u8]) {
        let off = self.m.intern_bytes(bytes, true);
        let ptr = self.b.imm_data(off);
        let len = self.b.imm(bytes.len() as i64);
        let write_name = if self.m.target.is_windows() {
            "_write"
        } else {
            "write"
        };
        let write_bind = self.m.ensure_c_binding(write_name);
        let fd = self.b.imm(2);
        let mut w = ArgWidths::default();
        w.set(0, 4);
        w.set(1, 8);
        w.set(2, if self.m.target.is_windows() { 4 } else { 8 });
        let c = self
            .b
            .call_ext(write_bind, vec![fd, ptr, len], FpMask::EMPTY, false);
        self.b.set_call_arg_widths(c, w);
    }

    pub(super) fn eval_stmt(&mut self, st: &HirStmt) {
        if self.terminated {
            return;
        }
        match st {
            HirStmt::Let { pat, init, span } => {
                self.set_src(*span);
                if let Some(ie) = init {
                    let prev_ext = self.let_extend_scope;
                    self.let_extend_scope = self.scopes.len().checked_sub(1);
                    if let HirPatKind::Binding {
                        local,
                        by_ref: false,
                        subpat: None,
                    } = &pat.kind
                        && self.types().is_aggregate(ie.ty)
                        && !is_place_expr(ie)
                    {
                        if let Some(off) = self.async_local_offset(*local) {
                            let _ =
                                self.eval_expr_into(ie, Some(AggDst::AsyncStateOffset(off as i64)));
                            self.let_extend_scope = prev_ext;
                            if !self.terminated {
                                self.record_local_binding(*local);
                            }
                            return;
                        }
                        if self.local_slots[local.0 as usize] < 0 {
                            let slot = self.local_slots[local.0 as usize];
                            let _ = self.eval_expr_into(ie, Some(AggDst::FreshSlot(slot)));
                            self.let_extend_scope = prev_ext;
                            if !self.terminated {
                                self.record_local_binding(*local);
                            }
                            return;
                        }
                    }
                    if self.types().is_unsized(ie.ty)
                        && let HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: ptr_inner,
                        } = &ie.kind
                        && self.types().is_fat_ptr(ptr_inner.ty)
                    {
                        let fv = self.eval_expr(ptr_inner);
                        self.let_extend_scope = prev_ext;
                        if self.terminated {
                            return;
                        }
                        let faddr = self.materialize_addr(fv, ptr_inner.ty);
                        self.emit_pat_with_addr(IrVal::Addr(faddr), Some(faddr), ie.ty, pat, None);
                    } else if is_place_expr(ie) {
                        let (paddr, packed) = self.eval_lvalue_addr(ie);
                        self.let_extend_scope = prev_ext;
                        if self.terminated {
                            return;
                        }
                        let v = self.load_irval_from_addr(paddr, ie.ty, packed);
                        self.emit_pat_with_addr(v, Some(paddr), ie.ty, pat, None);
                    } else {
                        let v = self.eval_expr(ie);
                        self.let_extend_scope = prev_ext;
                        if self.terminated {
                            return;
                        }
                        self.emit_pat(v, ie.ty, pat, None);
                    }
                }
                if !self.terminated {
                    let mut locals = Vec::new();
                    collect_pat_local_ids(pat, &mut locals);
                    for lid in locals {
                        self.record_local_binding(lid);
                    }
                }
            }
            HirStmt::Expr { expr, span } => {
                self.set_src(*span);
                let prev_ext = self.let_extend_scope.take();
                let use_stmt_scope = !expr_assigns_addr_of(expr);
                let stmt_scope = if use_stmt_scope {
                    Some(self.push_scope())
                } else {
                    None
                };
                let _ = self.eval_expr(expr);
                if let Some(sc) = stmt_scope {
                    self.end_scope(sc, None);
                }
                self.let_extend_scope = prev_ext;
            }
            HirStmt::StorageDead { local, span } => {
                self.set_src(*span);
                let slot = self.local_slots[local.0 as usize];
                if slot < 0 {
                    let _ = self.b.lifetime_end(slot);
                }
            }
        }
    }

    pub(super) fn eval_block(&mut self, blk: &HirBlock) -> IrVal {
        self.eval_block_into(blk, None)
    }

    pub(super) fn eval_block_into(&mut self, blk: &HirBlock, dst: Option<AggDst>) -> IrVal {
        let scope_idx = self.push_scope();
        for st in &blk.stmts {
            if self.terminated {
                self.scopes.pop();
                return IrVal::Void;
            }
            self.eval_stmt(st);
        }
        if self.terminated {
            self.scopes.pop();
            return IrVal::Void;
        }
        let res = if let Some(tail) = &blk.tail {
            self.eval_expr_into(tail, dst)
        } else {
            IrVal::Void
        };
        self.end_scope(scope_idx, if dst.is_some() { None } else { Some(res) });
        res
    }

    pub(super) fn eval_lvalue_addr(&mut self, expr: &HirExpr) -> (ValueId, bool /*packed*/) {
        self.eval_lvalue_addr_impl(expr, true)
    }

    pub(super) fn eval_lvalue_addr_ro(&mut self, expr: &HirExpr) -> (ValueId, bool /*packed*/) {
        self.eval_lvalue_addr_impl(expr, false)
    }

    fn eval_lvalue_addr_impl(
        &mut self,
        expr: &HirExpr,
        mutable: bool,
    ) -> (ValueId, bool /*packed*/) {
        match &expr.kind {
            HirExprKind::ConstBytes {
                bytes,
                align,
                relocs,
            } if !mutable => {
                let ty_sz = self.types().size_of(expr.ty) as usize;
                let ty_al = self.types().align_of(expr.ty).max(1) as usize;
                let off =
                    if relocs.is_empty() && bytes.len() < ty_sz && bytes.iter().all(|&b| b == 0) {
                        let padded = vec![0u8; ty_sz];
                        self.m
                            .alloc_const_blob(&padded, (*align).max(ty_al), relocs)
                    } else {
                        self.m.alloc_const_blob(bytes, *align, relocs)
                    };
                (self.b.imm_data(off), false)
            }
            HirExprKind::Local(lid) => (self.local_addr_of(*lid), false),
            HirExprKind::Global(gid) => {
                let i = gid.0 as usize;
                let g = &self.m.hir.globals[i];
                if g.is_extern {
                    let sym = self.m.global_sym_indices[i].expect("extern global sym");
                    if g.is_thread_local {
                        (self.b.tls_addr_extern(sym), false)
                    } else {
                        (self.b.imm_data_extern(sym), false)
                    }
                } else {
                    let off = self.m.global_offsets[i].unwrap_or(0);
                    if self.m.global_is_tls[i] {
                        (self.b.tls_addr(off), false)
                    } else {
                        (self.b.imm_data(off), false)
                    }
                }
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let ptr = self.eval_expr(inner);
                if self.types().is_fat_ptr(inner.ty) {
                    let a = self.materialize_addr(ptr, inner.ty);
                    return (self.b.load(a, LoadKind::I64), false);
                }
                (self.as_scalar(ptr, inner.ty), false)
            }
            HirExprKind::Field {
                base,
                offset,
                is_packed,
                ..
            } => {
                let base_pack = match self.types().get(base.ty) {
                    TypeKind::Struct(st) => st.repr.packed.map(|p| u64::from(p.max(1))),
                    _ => None,
                };
                if base_pack != Some(1)
                    && *offset != 0
                    && self.types().unsized_tail_is_dyn(expr.ty)
                    && let Some((data, _meta)) = self.eval_fat_place_ptr(expr)
                {
                    return (data, *is_packed);
                }
                let (baddr, bpacked) = self.eval_lvalue_addr_impl(base, mutable);
                let addr = if *offset == 0 {
                    baddr
                } else {
                    let a = self.b.binop_imm(BinOp::Add, baddr, *offset as i64);
                    self.propagate_slot_origin(a, baddr);
                    a
                };
                (addr, *is_packed || bpacked)
            }
            HirExprKind::UnionField { base, .. } => self.eval_lvalue_addr_impl(base, mutable),
            HirExprKind::Index { base, index } => {
                let (data_ptr, len_val) = self.eval_seq_ptr_and_len(base);
                let idx_v = self.eval_expr(index);
                let idx = self.as_scalar(idx_v, TY_USIZE);
                if self.m.runtime_checks
                    && let Some(lv) = len_val
                {
                    let oob = self.b.binop(BinOp::Uge, idx, lv);
                    let bb_fail = self.b.new_block();
                    let bb_ok = self.b.new_block();
                    self.b.expect(Some(false));
                    self.b.branch_nonzero(oob, bb_fail, bb_ok);
                    self.b.switch_to(bb_fail);
                    self.emit_trap_with_msg("index out of bounds");
                    self.terminated = false;
                    self.b.switch_to(bb_ok);
                }
                let esz = self.types().size_of(expr.ty) as i64;
                let off = if esz == 1 {
                    idx
                } else {
                    self.b.binop_imm(BinOp::Mul, idx, esz)
                };
                (self.b.binop(BinOp::Add, data_ptr, off), false)
            }
            _ => {
                let val = self.eval_expr(expr);
                (self.materialize_fresh_temp_addr(val, expr.ty), false)
            }
        }
    }

    pub(super) fn eval_seq_ptr_and_len(&mut self, base: &HirExpr) -> (ValueId, Option<ValueId>) {
        match self.types().get(base.ty).clone() {
            TypeKind::Array { len, .. } => {
                let (addr, _) = self.eval_lvalue_addr(base);
                (addr, Some(self.b.imm(len as i64)))
            }
            TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => {
                match self.types().get(inner).clone() {
                    TypeKind::Array { len, .. } => {
                        let ptr = self.eval_expr(base);
                        (self.as_scalar(ptr, base.ty), Some(self.b.imm(len as i64)))
                    }
                    TypeKind::Slice(_) | TypeKind::Str => {
                        let fat = self.eval_expr(base);
                        let faddr = self.materialize_addr(fat, base.ty);
                        let ptr = self.b.load(faddr, LoadKind::I64);
                        let len_addr = self.b.binop_imm(BinOp::Add, faddr, 8);
                        let len = self.b.load(len_addr, LoadKind::I64);
                        (ptr, Some(len))
                    }
                    _ => {
                        let ptr = self.eval_expr(base);
                        (self.as_scalar(ptr, base.ty), None)
                    }
                }
            }
            _ => {
                let (addr, _) = self.eval_lvalue_addr(base);
                (addr, None)
            }
        }
    }

    pub(super) fn eval_expr(&mut self, expr: &HirExpr) -> IrVal {
        self.eval_expr_into(expr, None)
    }

    pub(super) fn eval_expr_into(&mut self, expr: &HirExpr, dst: Option<AggDst>) -> IrVal {
        if self.terminated {
            return IrVal::Void;
        }
        let eff_dst = dst
            .filter(|_| !self.types().is_zero_sized(expr.ty) && self.types().is_aggregate(expr.ty));
        if let Some(d) = eff_dst {
            self.set_src(expr.span);
            let ty = expr.ty;
            match &expr.kind {
                HirExprKind::Block {
                    label_id: None,
                    block,
                } => return self.eval_block_into(block, Some(d)),
                HirExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => return self.eval_if(cond, then_blk, else_expr.as_deref(), ty, Some(d)),
                HirExprKind::Match {
                    scrutinee, arms, ..
                } => {
                    return self.eval_match_into(scrutinee, arms, ty, Some(d));
                }
                HirExprKind::StructInit { fields } => {
                    return self.eval_struct_init(fields, ty, Some(d));
                }
                HirExprKind::TupleInit(elems) => {
                    return self.eval_tuple_init(elems, ty, Some(d));
                }
                HirExprKind::EnumInit {
                    variant_idx,
                    discriminant,
                    fields,
                } => {
                    return self.eval_enum_init(*variant_idx, *discriminant, fields, ty, Some(d));
                }
                HirExprKind::ArrayInit(elems) => {
                    return self.eval_array_init(elems, ty, Some(d));
                }
                HirExprKind::ArrayRepeat { value, len } => {
                    return self.eval_array_repeat(value, *len, ty, Some(d));
                }
                HirExprKind::CallDirect { callee, args } => {
                    if let AggDst::FreshSlot(slot) = d {
                        let pc = self.m.fn_ent_pcs[callee];
                        let abi = self.m.fn_abis[callee].clone();
                        let param_tys: Vec<TypeId> = self.m.hir.fns[callee.0 as usize]
                            .params
                            .iter()
                            .map(|&(_, t)| t)
                            .collect();
                        return self.emit_call_common(
                            CallTarget::Direct(pc),
                            &abi,
                            &param_tys,
                            args,
                            ty,
                            false,
                            CallConv::Target,
                            Some(slot),
                        );
                    }
                }
                HirExprKind::CallExtern { callee, args } => {
                    if let AggDst::FreshSlot(slot) = d {
                        let ef = self.m.hir.extern_fns[callee.0 as usize].clone();
                        if crate::c5::ir::returns_twice_fn_name(&ef.link_name) {
                            self.b.mark_returns_twice();
                        }
                        let abi = self.m.extern_fn_abis[callee].clone();
                        let target = if let Some(&bidx) = self.m.extern_fn_bindings.get(callee) {
                            CallTarget::ExtBinding(bidx)
                        } else {
                            let pc = self.m.extern_fn_pcs[callee];
                            CallTarget::Direct(pc)
                        };
                        return self.emit_call_common(
                            target,
                            &abi,
                            &ef.params,
                            args,
                            ty,
                            ef.is_variadic,
                            CallConv::Target,
                            Some(slot),
                        );
                    }
                }
                HirExprKind::CallIndirect { callee, args } => {
                    if let AggDst::FreshSlot(slot) = d {
                        let cv = self.eval_expr(callee);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let fptr = self.as_scalar(cv, callee.ty);
                        let TypeKind::FnPtr(fp) = self.types().get(callee.ty).clone() else {
                            return IrVal::Void;
                        };
                        let abi = compute_abi_sig(self.types(), self.m.target, &fp.params, fp.ret);
                        return self.emit_call_common(
                            CallTarget::Indirect(fptr),
                            &abi,
                            &fp.params,
                            args,
                            ty,
                            fp.is_variadic,
                            CallConv::Target,
                            Some(slot),
                        );
                    }
                }
                HirExprKind::DynMethodCall {
                    receiver,
                    slot: vslot,
                    args,
                    self_param_ty,
                    param_tys,
                    ret_ty,
                } => {
                    if let AggDst::FreshSlot(slot) = d {
                        let rv = self.eval_expr(receiver);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let fat_addr = self.materialize_addr(rv, receiver.ty);
                        let data_ptr = self.b.load(fat_addr, LoadKind::I64);
                        let vt_addr = self.b.binop_imm(BinOp::Add, fat_addr, 8);
                        let vt_ptr = self.b.load(vt_addr, LoadKind::I64);
                        let slot_off = ((3 + *vslot) * 8) as i64;
                        let slot_addr = self.b.binop_imm(BinOp::Add, vt_ptr, slot_off);
                        let fn_ptr = self.b.load(slot_addr, LoadKind::I64);
                        let mut full_params = Vec::with_capacity(1 + param_tys.len());
                        full_params.push(*self_param_ty);
                        full_params.extend_from_slice(param_tys);
                        let abi =
                            compute_abi_sig(self.types(), self.m.target, &full_params, *ret_ty);
                        return self.emit_call_with_first_ptr(
                            CallTarget::Indirect(fn_ptr),
                            &abi,
                            &full_params,
                            Some(data_ptr),
                            args,
                            *ret_ty,
                            false,
                            CallConv::Target,
                            Some(slot),
                        );
                    }
                }
                _ => {}
            }
            let val = self.eval_expr_default(expr);
            if self.terminated {
                return IrVal::Void;
            }
            let dst_addr = self.agg_dst_addr(d);
            self.store_irval_to_addr(dst_addr, val, expr.ty, false);
            return IrVal::Addr(dst_addr);
        }
        self.eval_expr_default(expr)
    }

    fn eval_expr_default(&mut self, expr: &HirExpr) -> IrVal {
        self.set_src(expr.span);
        let ty = expr.ty;

        match &expr.kind {
            HirExprKind::Unit => IrVal::Void,
            HirExprKind::IntLit(v) => {
                if matches!(
                    self.types().int_kind(ty),
                    Some(IntKind::I128 | IntKind::U128)
                ) {
                    let addr = self.alloc_temp_addr(ty);
                    let (lo, hi) = imm_i128(&mut self.b, *v);
                    store_i128(&mut self.b, addr, lo, hi);
                    IrVal::Addr(addr)
                } else {
                    let norm = match self.types().int_kind(ty) {
                        Some(IntKind::I8) => (*v as i8) as i64,
                        Some(IntKind::U8) => (*v as u8) as i64,
                        Some(IntKind::I16) => (*v as i16) as i64,
                        Some(IntKind::U16) => (*v as u16) as i64,
                        Some(IntKind::I32) => (*v as i32) as i64,
                        Some(IntKind::U32) => (*v as u32) as i64,
                        _ => *v as i64,
                    };
                    IrVal::Scalar(self.b.imm(norm))
                }
            }
            HirExprKind::FloatLit(f) => {
                if ty == TY_F32 {
                    let bits = (*f as f32).to_bits();
                    IrVal::Scalar(self.b.imm_f32(bits))
                } else {
                    let bits = f.to_bits() as i64;
                    let iv = self.b.imm(bits);
                    IrVal::Scalar(self.b.fp_cast(FpCastKind::BitsFp, iv))
                }
            }
            HirExprKind::BoolLit(b) => IrVal::Scalar(self.b.imm(i64::from(*b))),
            HirExprKind::CharLit(c) => IrVal::Scalar(self.b.imm(i64::from(*c))),
            HirExprKind::SizeOf(t) => IrVal::Scalar(self.b.imm(self.types().size_of(*t) as i64)),
            HirExprKind::AlignOf(t) => {
                IrVal::Scalar(self.b.imm(self.types().align_of(*t).max(1) as i64))
            }
            HirExprKind::StrLit(s) => {
                let off = self.m.intern_bytes(s.as_bytes(), true);
                let ptr = self.b.imm_data(off);
                let len = self.b.imm(s.len() as i64);
                let addr = self.alloc_temp_addr(ty);
                self.b.store(addr, ptr, StoreKind::I64);
                let laddr = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.store(laddr, len, StoreKind::I64);
                IrVal::Addr(addr)
            }
            HirExprKind::ByteStrLit(bytes) => {
                let off = self.m.intern_bytes(bytes, true);
                let ptr = self.b.imm_data(off);
                if self.types().is_fat_ptr(ty) {
                    let len = self.b.imm(bytes.len() as i64);
                    let addr = self.alloc_temp_addr(ty);
                    self.b.store(addr, ptr, StoreKind::I64);
                    let laddr = self.b.binop_imm(BinOp::Add, addr, 8);
                    self.b.store(laddr, len, StoreKind::I64);
                    IrVal::Addr(addr)
                } else {
                    IrVal::Scalar(ptr)
                }
            }
            HirExprKind::CStrLit(bytes) => {
                let off = self.m.intern_bytes(bytes, true);
                IrVal::Scalar(self.b.imm_data(off))
            }
            HirExprKind::Local(lid) => self.load_local_val(*lid, ty),
            HirExprKind::Global(_) => {
                let (addr, _) = self.eval_lvalue_addr(expr);
                self.load_irval_from_addr(addr, ty, false)
            }
            HirExprKind::FnRef(fid) => {
                let pc = self.m.fn_ent_pcs[fid];
                IrVal::Scalar(self.b.imm_code(pc))
            }
            HirExprKind::ExternFnRef(eid) => {
                if let Some(&bidx) = self.m.extern_fn_bindings.get(eid) {
                    IrVal::Scalar(self.b.imm_ext_code(bidx))
                } else {
                    let pc = self.m.extern_fn_pcs[eid];
                    IrVal::Scalar(self.b.imm_code(pc))
                }
            }
            HirExprKind::ConstBytes {
                bytes,
                align,
                relocs,
            } => {
                let ty_sz = self.types().size_of(ty) as usize;
                if relocs.is_empty() && bytes.len() < ty_sz && bytes.iter().all(|&b| b == 0) {
                    let addr = self.alloc_temp_addr(ty);
                    let ty_al = self.types().align_of(ty).max(1) as u32;
                    self.b.mzero(addr, ty_sz as i64, ty_al);
                    return IrVal::Addr(addr);
                }
                let off = self.m.alloc_const_blob(bytes, *align, relocs);
                let addr = self.b.imm_data(off);
                self.load_irval_from_addr(addr, ty, false)
            }
            HirExprKind::Block { label_id, block } => {
                if let Some(lid) = *label_id {
                    let merge_bb = self.b.new_block();
                    let rslot = if !self.types().is_zero_sized(ty) {
                        Some((self.alloc_temp_slot(ty), ty))
                    } else {
                        None
                    };
                    let scope_depth = self.scopes.len();
                    self.targets.insert(
                        lid,
                        ControlTarget {
                            break_bb: merge_bb,
                            continue_bb: None,
                            result_slot: rslot,
                            scope_depth,
                        },
                    );
                    let blk_dst = rslot
                        .filter(|&(_, rt)| self.types().is_aggregate(rt))
                        .map(|(rs, _)| AggDst::FreshSlot(rs));
                    let v = self.eval_block_into(block, blk_dst);
                    if !self.terminated {
                        if let Some((rs, rt)) = rslot
                            && blk_dst.is_none()
                        {
                            self.store_irval_to_slot(rs, v, rt);
                        }
                        self.b.jmp(merge_bb);
                    }
                    self.targets.remove(&lid);
                    self.terminated = false;
                    self.b.switch_to(merge_bb);
                    if let Some((rs, rt)) = rslot {
                        self.load_irval_from_slot(rs, rt)
                    } else {
                        IrVal::Void
                    }
                } else {
                    self.eval_block(block)
                }
            }
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self.eval_if(cond, then_blk, else_expr.as_deref(), ty, None),
            HirExprKind::Match {
                scrutinee, arms, ..
            } => self.eval_match_into(scrutinee, arms, ty, None),
            HirExprKind::Loop { label_id, body } => {
                let bb_head = self.b.new_block();
                let bb_exit = self.b.new_block();
                let rslot = if !self.types().is_zero_sized(ty) {
                    Some((self.alloc_temp_slot(ty), ty))
                } else {
                    None
                };
                let scope_depth = self.scopes.len();
                self.targets.insert(
                    *label_id,
                    ControlTarget {
                        break_bb: bb_exit,
                        continue_bb: Some(bb_head),
                        result_slot: rslot,
                        scope_depth,
                    },
                );
                self.b.jmp(bb_head);
                self.b.switch_to(bb_head);
                self.terminated = false;
                let _ = self.eval_block(body);
                if !self.terminated {
                    self.b.jmp(bb_head);
                }
                self.targets.remove(label_id);
                if ty == TY_NEVER {
                    self.terminated = true;
                    IrVal::Void
                } else {
                    self.terminated = false;
                    self.b.switch_to(bb_exit);
                    if let Some((rs, rt)) = rslot {
                        self.load_irval_from_slot(rs, rt)
                    } else {
                        IrVal::Void
                    }
                }
            }
            HirExprKind::Break { label_id, value } => {
                let target_info = self
                    .targets
                    .get(label_id)
                    .map(|t| (t.break_bb, t.result_slot, t.scope_depth));
                if let Some((break_bb, rslot, scope_depth)) = target_info {
                    if let Some(ve) = value {
                        if let Some((rs, rt)) = rslot {
                            if self.types().is_aggregate(rt) {
                                let _ = self.eval_expr_into(ve, Some(AggDst::FreshSlot(rs)));
                            } else {
                                let v = self.eval_expr(ve);
                                if !self.terminated {
                                    self.store_irval_to_slot(rs, v, rt);
                                }
                            }
                        } else {
                            let _ = self.eval_expr(ve);
                        }
                    }
                    if !self.terminated {
                        self.end_scopes_down_to(scope_depth);
                        self.b.jmp(break_bb);
                        self.terminated = true;
                    }
                }
                IrVal::Void
            }
            HirExprKind::Continue { label_id } => {
                let cont_info = self
                    .targets
                    .get(label_id)
                    .and_then(|t| t.continue_bb.map(|bb| (bb, t.scope_depth)));
                if let Some((cont_bb, scope_depth)) = cont_info {
                    self.end_scopes_down_to(scope_depth);
                    self.b.jmp(cont_bb);
                    self.terminated = true;
                }
                IrVal::Void
            }
            HirExprKind::Return { value } => {
                let v = match value {
                    Some(ve) => self.eval_expr(ve),
                    None => IrVal::Void,
                };
                if !self.terminated {
                    if self.f.async_meta.is_some() {
                        self.emit_async_ready_return(v);
                    } else {
                        let rty = self.ret_ty;
                        self.emit_return(v, rty);
                    }
                }
                IrVal::Void
            }
            HirExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Neg => {
                    let v = self.eval_expr(inner);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    if matches!(
                        self.types().int_kind(ty),
                        Some(IntKind::I128 | IntKind::U128)
                    ) {
                        let a = self.materialize_addr(v, ty);
                        let (lo, hi) = load_i128(&mut self.b, a);
                        let (nlo, nhi) = neg128(&mut self.b, lo, hi);
                        let dst = self.alloc_temp_addr(ty);
                        store_i128(&mut self.b, dst, nlo, nhi);
                        IrVal::Addr(dst)
                    } else if self.types().is_float(ty) {
                        let s = self.as_scalar(v, ty);
                        let r = self.b.fneg(s);
                        IrVal::Scalar(if ty == TY_F32 { self.b.mark_f32(r) } else { r })
                    } else {
                        let s = self.as_scalar(v, ty);
                        let r = self.b.neg(s);
                        IrVal::Scalar(self.normalize_int(r, ty))
                    }
                }
                UnaryOp::Not => {
                    if ty == TY_BOOL
                        && let HirExprKind::Binary { op: bop, lhs, rhs } = &inner.kind
                        && self.is_invertible_scalar_cmp(lhs.ty)
                        && let Some(inv_op) = invert_cmp_op(*bop)
                    {
                        return self.eval_binary(inv_op, lhs, rhs, TY_BOOL);
                    }
                    let v = self.eval_expr(inner);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    if ty == TY_BOOL {
                        let s = self.as_scalar(v, TY_BOOL);
                        IrVal::Scalar(self.b.binop_imm(BinOp::Eq, s, 0))
                    } else if matches!(
                        self.types().int_kind(ty),
                        Some(IntKind::I128 | IntKind::U128)
                    ) {
                        let a = self.materialize_addr(v, ty);
                        let (lo, hi) = load_i128(&mut self.b, a);
                        let nlo = self.b.binop_imm(BinOp::Xor, lo, -1);
                        let nhi = self.b.binop_imm(BinOp::Xor, hi, -1);
                        let dst = self.alloc_temp_addr(ty);
                        store_i128(&mut self.b, dst, nlo, nhi);
                        IrVal::Addr(dst)
                    } else {
                        let s = self.as_scalar(v, ty);
                        let r = self.b.binop_imm(BinOp::Xor, s, -1);
                        IrVal::Scalar(self.normalize_int(r, ty))
                    }
                }
                UnaryOp::Deref => {
                    let ptr = self.eval_expr(inner);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    let addr = self.as_scalar(ptr, inner.ty);
                    self.load_irval_from_addr(addr, ty, false)
                }
                UnaryOp::AddrOf
                | UnaryOp::AddrOfMut
                | UnaryOp::RawAddrOfConst
                | UnaryOp::RawAddrOfMut => {
                    if self.types().is_fat_ptr(ty)
                        && let Some((data_ptr, meta)) = self.eval_fat_place_ptr(inner)
                    {
                        let dst = self.alloc_temp_addr(ty);
                        self.b.store(dst, data_ptr, StoreKind::I64);
                        let maddr = self.b.binop_imm(BinOp::Add, dst, 8);
                        self.b.store(maddr, meta, StoreKind::I64);
                        return IrVal::Addr(dst);
                    }
                    let (addr, _) = if matches!(op, UnaryOp::AddrOf | UnaryOp::RawAddrOfConst) {
                        self.eval_lvalue_addr_ro(inner)
                    } else {
                        self.eval_lvalue_addr(inner)
                    };
                    IrVal::Scalar(addr)
                }
            },
            HirExprKind::Binary { op, lhs, rhs } => self.eval_binary(*op, lhs, rhs, ty),
            HirExprKind::Assign { lhs, rhs } => {
                let rv = self.eval_expr(rhs);
                if self.terminated {
                    return IrVal::Void;
                }
                let (laddr, packed) = self.eval_lvalue_addr(lhs);
                self.store_irval_to_addr(laddr, rv, lhs.ty, packed);
                IrVal::Void
            }
            HirExprKind::CompoundAssign { op, lhs, rhs } => {
                let (laddr, packed) = self.eval_lvalue_addr(lhs);
                if self.terminated {
                    return IrVal::Void;
                }
                let cur = self.load_irval_from_addr(laddr, lhs.ty, packed);
                let rv = self.eval_expr(rhs);
                if self.terminated {
                    return IrVal::Void;
                }
                let res = self.eval_binary_values(*op, cur, lhs.ty, rv, rhs.ty, lhs.ty);
                self.store_irval_to_addr(laddr, res, lhs.ty, packed);
                IrVal::Void
            }
            HirExprKind::Cast { expr: inner } => self.eval_cast(inner, ty),
            HirExprKind::CallDirect { callee, args } => {
                let pc = self.m.fn_ent_pcs[callee];
                let abi = self.m.fn_abis[callee].clone();
                let param_tys: Vec<TypeId> = self.m.hir.fns[callee.0 as usize]
                    .params
                    .iter()
                    .map(|&(_, t)| t)
                    .collect();
                self.emit_call_common(
                    CallTarget::Direct(pc),
                    &abi,
                    &param_tys,
                    args,
                    ty,
                    false,
                    CallConv::Target,
                    None,
                )
            }
            HirExprKind::CallExtern { callee, args } => {
                let ef = self.m.hir.extern_fns[callee.0 as usize].clone();
                if self.m.target == crate::c5::Target::WindowsAarch64 {
                    if ef.link_name == "__c5_aarch64_setjmp" && args.len() == 1 {
                        let av = self.eval_expr(&args[0]);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let env = self.as_scalar(av, args[0].ty);
                        let res = self.b.intrinsic(Intrinsic::SetjmpAArch64 as i64, vec![env]);
                        return IrVal::Scalar(res);
                    }
                    if ef.link_name == "__c5_aarch64_longjmp" && args.len() == 2 {
                        let ev = self.eval_expr(&args[0]);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let env = self.as_scalar(ev, args[0].ty);
                        let vv = self.eval_expr(&args[1]);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let val = self.as_scalar(vv, args[1].ty);
                        let _ = self
                            .b
                            .intrinsic(Intrinsic::LongjmpAArch64 as i64, vec![env, val]);
                        self.b.unreachable();
                        self.terminated = true;
                        return IrVal::Void;
                    }
                }
                if crate::c5::ir::returns_twice_fn_name(&ef.link_name) {
                    self.b.mark_returns_twice();
                }
                let abi = self.m.extern_fn_abis[callee].clone();
                let target = if let Some(&bidx) = self.m.extern_fn_bindings.get(callee) {
                    CallTarget::ExtBinding(bidx)
                } else {
                    let pc = self.m.extern_fn_pcs[callee];
                    CallTarget::Direct(pc)
                };
                self.emit_call_common(
                    target,
                    &abi,
                    &ef.params,
                    args,
                    ty,
                    ef.is_variadic,
                    CallConv::Target,
                    None,
                )
            }
            HirExprKind::CallIndirect { callee, args } => {
                let cv = self.eval_expr(callee);
                if self.terminated {
                    return IrVal::Void;
                }
                let fptr = self.as_scalar(cv, callee.ty);
                let TypeKind::FnPtr(fp) = self.types().get(callee.ty).clone() else {
                    return IrVal::Void;
                };
                let abi = compute_abi_sig(self.types(), self.m.target, &fp.params, fp.ret);
                self.emit_call_common(
                    CallTarget::Indirect(fptr),
                    &abi,
                    &fp.params,
                    args,
                    ty,
                    fp.is_variadic,
                    CallConv::Target,
                    None,
                )
            }
            HirExprKind::UnsizeToDyn { expr, vtable } => {
                let v = self.eval_expr(expr);
                if self.terminated {
                    return IrVal::Void;
                }
                let data_ptr = self.as_scalar(v, expr.ty);
                let vt_off = self.m.vtable_offsets[vtable.0 as usize];
                let vt_ptr = self.b.imm_data(vt_off);
                let addr = self.alloc_temp_addr(ty);
                self.b.store(addr, data_ptr, StoreKind::I64);
                let a8 = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.store(a8, vt_ptr, StoreKind::I64);
                IrVal::Addr(addr)
            }
            HirExprKind::DynUpcast { expr, vtable_slot } => {
                let v = self.eval_expr(expr);
                if self.terminated {
                    return IrVal::Void;
                }
                let src_addr = self.materialize_addr(v, expr.ty);
                let data_ptr = self.b.load(src_addr, LoadKind::I64);
                let src_vt_addr = self.b.binop_imm(BinOp::Add, src_addr, 8);
                let old_vt = self.b.load(src_vt_addr, LoadKind::I64);
                let slot_addr = self
                    .b
                    .binop_imm(BinOp::Add, old_vt, (vtable_slot * 8) as i64);
                let new_vt = self.b.load(slot_addr, LoadKind::I64);
                let addr = self.alloc_temp_addr(ty);
                self.b.store(addr, data_ptr, StoreKind::I64);
                let a8 = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.store(a8, new_vt, StoreKind::I64);
                IrVal::Addr(addr)
            }
            HirExprKind::Transmute(inner) => {
                let v = self.eval_expr(inner);
                if self.terminated || self.types().is_zero_sized(ty) {
                    return IrVal::Void;
                }
                let src_sz = self.types().size_of(inner.ty);
                let dst_sz = self.types().size_of(ty);
                let dst_al = self.types().align_of(ty).max(1) as u32;
                let src_addr = self.materialize_fresh_temp_addr(v, inner.ty);
                let slot = self.alloc_temp_slot(ty);
                let dst_addr = self.b.local_addr(slot);
                let copy_sz = src_sz.min(dst_sz) as i64;
                if copy_sz > 0 {
                    let al = dst_al.min(self.types().align_of(inner.ty).max(1) as u32);
                    self.b.mcpy(dst_addr, src_addr, copy_sz, al.max(1));
                }
                if self.types().is_aggregate(ty) {
                    IrVal::Addr(dst_addr)
                } else {
                    let lk = load_kind_for(self.types(), ty);
                    let val = self.b.load(dst_addr, lk);
                    IrVal::Scalar(if ty == TY_F32 {
                        self.b.mark_f32(val)
                    } else {
                        val
                    })
                }
            }
            HirExprKind::DynMethodCall {
                receiver,
                slot,
                args,
                self_param_ty,
                param_tys,
                ret_ty,
            } => {
                let rv = self.eval_expr(receiver);
                if self.terminated {
                    return IrVal::Void;
                }
                let fat_addr = self.materialize_addr(rv, receiver.ty);
                let data_ptr = self.b.load(fat_addr, LoadKind::I64);
                let vt_addr = self.b.binop_imm(BinOp::Add, fat_addr, 8);
                let vt_ptr = self.b.load(vt_addr, LoadKind::I64);
                let slot_off = ((3 + *slot) * 8) as i64;
                let slot_addr = self.b.binop_imm(BinOp::Add, vt_ptr, slot_off);
                let fn_ptr = self.b.load(slot_addr, LoadKind::I64);
                let mut full_params = Vec::with_capacity(1 + param_tys.len());
                full_params.push(*self_param_ty);
                full_params.extend_from_slice(param_tys);
                let abi = compute_abi_sig(self.types(), self.m.target, &full_params, *ret_ty);
                self.emit_call_with_first_ptr(
                    CallTarget::Indirect(fn_ptr),
                    &abi,
                    &full_params,
                    Some(data_ptr),
                    args,
                    *ret_ty,
                    false,
                    CallConv::Target,
                    None,
                )
            }
            HirExprKind::StructInit { fields } => self.eval_struct_init(fields, ty, None),
            HirExprKind::UnionInit { field_idx, value } => {
                let (ft, size, align) = match self.types().get(ty).clone() {
                    TypeKind::Union(u) => (
                        u.fields[*field_idx].ty,
                        u.size as i64,
                        u.align.max(1) as u32,
                    ),
                    _ => return IrVal::Void,
                };
                let addr = self.alloc_temp_addr(ty);
                self.b.mzero(addr, size, align);
                let vv = self.eval_expr(value);
                if !self.terminated {
                    self.store_irval_to_addr(addr, vv, ft, false);
                }
                IrVal::Addr(addr)
            }
            HirExprKind::EnumInit {
                variant_idx,
                discriminant,
                fields,
            } => self.eval_enum_init(*variant_idx, *discriminant, fields, ty, None),
            HirExprKind::TupleInit(elems) => self.eval_tuple_init(elems, ty, None),
            HirExprKind::ArrayInit(elems) => self.eval_array_init(elems, ty, None),
            HirExprKind::ArrayRepeat { value, len } => {
                self.eval_array_repeat(value, *len, ty, None)
            }
            HirExprKind::Field {
                base,
                offset,
                is_packed,
                ..
            } => {
                let (baddr, bpacked) = self.eval_lvalue_addr(base);
                let addr = if *offset == 0 {
                    baddr
                } else {
                    let a = self.b.binop_imm(BinOp::Add, baddr, *offset as i64);
                    self.propagate_slot_origin(a, baddr);
                    a
                };
                self.load_irval_from_addr(addr, ty, *is_packed || bpacked)
            }
            HirExprKind::UnionField { base, .. } => {
                let (baddr, bpacked) = self.eval_lvalue_addr(base);
                self.load_irval_from_addr(baddr, ty, bpacked)
            }
            HirExprKind::Index { .. } => {
                let (addr, packed) = self.eval_lvalue_addr(expr);
                self.load_irval_from_addr(addr, ty, packed)
            }
            HirExprKind::Slice {
                base,
                start,
                end,
                inclusive,
            } => {
                let (data_ptr, len_opt) = self.eval_seq_ptr_and_len(base);
                let total_len = len_opt.unwrap_or_else(|| self.b.imm(0));
                let s_val = match start {
                    Some(se) => {
                        let v = self.eval_expr(se);
                        self.as_scalar(v, TY_USIZE)
                    }
                    None => self.b.imm(0),
                };
                let e_val = match end {
                    Some(ee) => {
                        let v = self.eval_expr(ee);
                        let raw = self.as_scalar(v, TY_USIZE);
                        if *inclusive {
                            self.b.binop_imm(BinOp::Add, raw, 1)
                        } else {
                            raw
                        }
                    }
                    None => total_len,
                };
                if self.m.runtime_checks {
                    let bad1 = self.b.binop(BinOp::Ugt, s_val, e_val);
                    let bad2 = self.b.binop(BinOp::Ugt, e_val, total_len);
                    let bad = self.b.binop(BinOp::Or, bad1, bad2);
                    let bb_f = self.b.new_block();
                    let bb_ok = self.b.new_block();
                    self.b.expect(Some(false));
                    self.b.branch_nonzero(bad, bb_f, bb_ok);
                    self.b.switch_to(bb_f);
                    self.emit_trap_with_msg("slice index out of bounds");
                    self.terminated = false;
                    self.b.switch_to(bb_ok);
                }
                let elem_ty = self.types().fat_ptr_elem(ty).unwrap_or(TY_U8);
                let esz = self.types().size_of(elem_ty) as i64;
                let byte_off = if esz == 1 {
                    s_val
                } else {
                    self.b.binop_imm(BinOp::Mul, s_val, esz)
                };
                let new_ptr = self.b.binop(BinOp::Add, data_ptr, byte_off);
                let new_len = self.b.binop(BinOp::Sub, e_val, s_val);
                let addr = self.alloc_temp_addr(ty);
                self.b.store(addr, new_ptr, StoreKind::I64);
                let laddr = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.store(laddr, new_len, StoreKind::I64);
                IrVal::Addr(addr)
            }
            HirExprKind::ArrayToSlice { array_ptr, len } => {
                let pv = self.eval_expr(array_ptr);
                let ptr = self.as_scalar(pv, array_ptr.ty);
                let len_v = self.b.imm(*len as i64);
                let addr = self.alloc_temp_addr(ty);
                self.b.store(addr, ptr, StoreKind::I64);
                let laddr = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.store(laddr, len_v, StoreKind::I64);
                IrVal::Addr(addr)
            }
            HirExprKind::MakeSlice { ptr, len } => {
                let pv = self.eval_expr(ptr);
                if self.terminated {
                    return IrVal::Void;
                }
                let p_s = self.as_scalar(pv, ptr.ty);
                let lv = self.eval_expr(len);
                if self.terminated {
                    return IrVal::Void;
                }
                let l_s = self.as_scalar(lv, TY_USIZE);
                let addr = self.alloc_temp_addr(ty);
                self.b.store(addr, p_s, StoreKind::I64);
                let laddr = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.store(laddr, l_s, StoreKind::I64);
                IrVal::Addr(addr)
            }
            HirExprKind::PtrWrite {
                dst,
                val,
                unaligned,
            } => {
                let dv = self.eval_expr(dst);
                if self.terminated {
                    return IrVal::Void;
                }
                let dst_addr = self.as_scalar(dv, dst.ty);
                let val_ty = val.ty;
                let rv = self.eval_expr(val);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(dst_addr, rv, val_ty, *unaligned);
                IrVal::Void
            }
            HirExprKind::AtomicOp {
                op,
                order,
                ptr,
                val,
                val2,
                elem_ty,
            } => {
                let ord = match order {
                    HirMemOrder::Relaxed => MemOrder::Relaxed,
                    HirMemOrder::Acquire => MemOrder::Acquire,
                    HirMemOrder::Release => MemOrder::Release,
                    HirMemOrder::AcqRel => MemOrder::AcqRel,
                    HirMemOrder::SeqCst => MemOrder::SeqCst,
                };
                match op {
                    HirAtomicOp::CpuRelax => {
                        let _ = self.b.intrinsic(Intrinsic::CpuRelax as i64, Vec::new());
                        IrVal::Void
                    }
                    HirAtomicOp::CompilerFence => {
                        let _ = self
                            .b
                            .intrinsic(Intrinsic::AtomicSignalFence as i64, Vec::new());
                        IrVal::Void
                    }
                    HirAtomicOp::Fence => {
                        let intr = match ord {
                            MemOrder::Acquire => Some(Intrinsic::AtomicAcquireFence),
                            MemOrder::Release => Some(Intrinsic::AtomicReleaseFence),
                            MemOrder::AcqRel | MemOrder::SeqCst => {
                                Some(Intrinsic::AtomicThreadFence)
                            }
                            MemOrder::Relaxed => None,
                        };
                        if let Some(i) = intr {
                            let _ = self.b.intrinsic(i as i64, Vec::new());
                        }
                        IrVal::Void
                    }
                    HirAtomicOp::Load => {
                        let pe = ptr.as_deref().expect("atomic load ptr");
                        let pv = self.eval_expr(pe);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let addr = self.as_scalar(pv, pe.ty);
                        let width = self.types().size_of(*elem_ty).clamp(1, 8) as u8;
                        let raw = self.b.atomic_load(addr, width, ord);
                        IrVal::Scalar(self.normalize_int(raw, *elem_ty))
                    }
                    HirAtomicOp::Store => {
                        let pe = ptr.as_deref().expect("atomic store ptr");
                        let pv = self.eval_expr(pe);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let addr = self.as_scalar(pv, pe.ty);
                        let ve = val.as_deref().expect("atomic store val");
                        let vv = self.eval_expr(ve);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let sval = self.as_scalar(vv, *elem_ty);
                        let width = self.types().size_of(*elem_ty).clamp(1, 8) as u8;
                        self.b.atomic_store(addr, sval, width, ord);
                        IrVal::Void
                    }
                    HirAtomicOp::Xchg
                    | HirAtomicOp::Add
                    | HirAtomicOp::Sub
                    | HirAtomicOp::And
                    | HirAtomicOp::Or
                    | HirAtomicOp::Xor => {
                        let pe = ptr.as_deref().expect("atomic rmw ptr");
                        let pv = self.eval_expr(pe);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let addr = self.as_scalar(pv, pe.ty);
                        let ve = val.as_deref().expect("atomic rmw val");
                        let vv = self.eval_expr(ve);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let sval = self.as_scalar(vv, *elem_ty);
                        let width = self.types().size_of(*elem_ty).clamp(1, 8) as u8;
                        let rmw = match op {
                            HirAtomicOp::Xchg => AtomicRmwOp::Xchg,
                            HirAtomicOp::Add => AtomicRmwOp::Add,
                            HirAtomicOp::Sub => AtomicRmwOp::Sub,
                            HirAtomicOp::And => AtomicRmwOp::And,
                            HirAtomicOp::Or => AtomicRmwOp::Or,
                            HirAtomicOp::Xor => AtomicRmwOp::Xor,
                            _ => unreachable!(),
                        };
                        let raw = self.b.atomic_rmw(rmw, addr, sval, width, ord);
                        IrVal::Scalar(self.normalize_int(raw, *elem_ty))
                    }
                    HirAtomicOp::Cas => {
                        let pe = ptr.as_deref().expect("atomic cas ptr");
                        let pv = self.eval_expr(pe);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let addr = self.as_scalar(pv, pe.ty);
                        let ve1 = val.as_deref().expect("atomic cas expected");
                        let vv1 = self.eval_expr(ve1);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let exp_v = self.as_scalar(vv1, *elem_ty);
                        let ve2 = val2.as_deref().expect("atomic cas desired");
                        let vv2 = self.eval_expr(ve2);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        let des_v = self.as_scalar(vv2, *elem_ty);
                        let width = self.types().size_of(*elem_ty).clamp(1, 8) as u8;
                        let raw = self.b.atomic_cas(addr, exp_v, des_v, width, ord);
                        IrVal::Scalar(self.normalize_int(raw, *elem_ty))
                    }
                }
            }
            HirExprKind::DropBoxDyn { ptr: fat, free_mem } => {
                let fv = self.eval_expr(fat);
                if self.terminated {
                    return IrVal::Void;
                }
                let faddr = self.materialize_addr(fv, fat.ty);
                let data_ptr = self.b.load(faddr, LoadKind::I64);
                let vt_slot = self.b.binop_imm(BinOp::Add, faddr, 8);
                let vtable_ptr = self.b.load(vt_slot, LoadKind::I64);

                // Call vtable word 0 (`drop_in_place`) if non-null.
                let drop_fn = self.b.load(vtable_ptr, LoadKind::I64);
                let bb_call = self.b.new_block();
                let bb_after_drop = self.b.new_block();
                self.b.branch_nonzero(drop_fn, bb_call, bb_after_drop);
                self.b.switch_to(bb_call);
                let mut w = ArgWidths::default();
                w.set(0, 8);
                let dc = self.b.call_indirect(
                    drop_fn,
                    vec![data_ptr],
                    false,
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.b.set_call_arg_widths(dc, w);
                self.b.jmp(bb_after_drop);
                self.b.switch_to(bb_after_drop);

                if *free_mem {
                    // Free heap memory if vtable word 1 (`size`) > 0.
                    let sz_slot = self.b.binop_imm(BinOp::Add, vtable_ptr, 8);
                    let sz = self.b.load(sz_slot, LoadKind::I64);
                    let bb_free = self.b.new_block();
                    let bb_done = self.b.new_block();
                    self.b.branch_nonzero(sz, bb_free, bb_done);
                    self.b.switch_to(bb_free);
                    let free_ptr = if self.m.target.is_windows() {
                        let align_slot = self.b.binop_imm(BinOp::Add, vtable_ptr, 16);
                        let align = self.b.load(align_slot, LoadKind::I64);
                        let sixteen = self.b.imm(16);
                        let is_over = self.b.binop(BinOp::Ugt, align, sixteen);
                        let slot = self.b.alloc_synthetic_local();
                        self.b.store_local(slot, data_ptr, StoreKind::I64);
                        let bb_over = self.b.new_block();
                        let bb_call = self.b.new_block();
                        self.b.branch_nonzero(is_over, bb_over, bb_call);
                        self.b.switch_to(bb_over);
                        let hdr_addr = self.b.binop_imm(BinOp::Sub, data_ptr, 8);
                        let raw_ptr = self.b.load(hdr_addr, LoadKind::I64);
                        self.b.store_local(slot, raw_ptr, StoreKind::I64);
                        self.b.jmp(bb_call);
                        self.b.switch_to(bb_call);
                        self.b.load_local(slot, LoadKind::I64)
                    } else {
                        data_ptr
                    };
                    let mut fw = ArgWidths::default();
                    fw.set(0, 8);
                    let fc = if let Some(fs_free_pc) = self.m.freestanding_alloc_pc_for("free") {
                        self.b.call(
                            fs_free_pc,
                            vec![free_ptr],
                            1,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        )
                    } else {
                        let free_b = self.m.ensure_c_binding("free");
                        self.b
                            .call_ext(free_b, vec![free_ptr], FpMask::EMPTY, false)
                    };
                    self.b.set_call_arg_widths(fc, fw);
                    self.b.jmp(bb_done);
                    self.b.switch_to(bb_done);
                }
                IrVal::Void
            }
            HirExprKind::SliceLen(sl) => {
                let sv = self.eval_expr(sl);
                let saddr = self.materialize_addr(sv, sl.ty);
                let laddr = self.b.binop_imm(BinOp::Add, saddr, 8);
                IrVal::Scalar(self.b.load(laddr, LoadKind::I64))
            }
            HirExprKind::SlicePtr(sl) => {
                let sv = self.eval_expr(sl);
                let saddr = self.materialize_addr(sv, sl.ty);
                IrVal::Scalar(self.b.load(saddr, LoadKind::I64))
            }
            HirExprKind::BuiltinInt { op, lhs, rhs } => {
                self.eval_builtin_int(*op, lhs, rhs.as_deref(), ty)
            }
            HirExprKind::BuiltinFloat { op, lhs, rhs } => {
                self.eval_builtin_float(*op, lhs, rhs.as_deref(), ty)
            }
            HirExprKind::NakedAsm { template, .. } => {
                let _ = self.b.inline_asm(
                    alloc::boxed::Box::new(AsmBlock {
                        template: template.as_bytes().to_vec(),
                        operands: Vec::new(),
                        clobber_regs: 0,
                        clobber_fp_regs: 0,
                        clobber_memory: true,
                        basic: true,
                        volatile: true,
                    }),
                    Vec::new(),
                );
                IrVal::Void
            }
            HirExprKind::InlineAsm {
                template,
                operands,
                labels,
                clobber_regs,
                clobber_fp_regs,
                clobber_memory,
                volatile,
                noreturn,
                ..
            } => self.eval_inline_asm(
                template,
                operands,
                labels,
                *clobber_regs,
                *clobber_fp_regs,
                *clobber_memory,
                *volatile,
                *noreturn,
            ),
            HirExprKind::FormatPrint {
                stderr,
                newline,
                fmt,
                args,
            } => {
                self.emit_format_print(*stderr, *newline, fmt, args);
                IrVal::Void
            }
            HirExprKind::Panic { fmt, args } => {
                if self.m.freestanding || self.m.hir.panic_handler.is_some() {
                    self.emit_freestanding_panic(fmt.as_deref().unwrap_or("panicked"));
                    return IrVal::Void;
                }
                if let Some(fstr) = fmt {
                    self.emit_write_stderr_bytes(b"panicked: ");
                    self.emit_format_print(true, true, fstr, args);
                    if self.terminated {
                        return IrVal::Void;
                    }
                } else {
                    self.emit_write_stderr_bytes(b"panicked\n");
                }
                if let Some(pc) = self.m.try_unwind_ent_pc {
                    let _ = self
                        .b
                        .call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
                }
                let abort_bind = self.m.ensure_c_binding("abort");
                let _ = self
                    .b
                    .call_ext(abort_bind, Vec::new(), FpMask::EMPTY, false);
                let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
                IrVal::Void
            }
            HirExprKind::AssertEq {
                is_ne,
                lhs,
                rhs,
                msg,
            } => {
                let lv = self.eval_expr(lhs);
                if self.terminated {
                    return IrVal::Void;
                }
                let rv = self.eval_expr(rhs);
                if self.terminated {
                    return IrVal::Void;
                }
                let eq = self.emit_structural_eq(lv, rv, lhs.ty);
                let bb_ok = self.b.new_block();
                let bb_fail = self.b.new_block();
                self.b.expect(Some(true));
                if *is_ne {
                    self.b.branch_zero(eq, bb_ok, bb_fail);
                } else {
                    self.b.branch_nonzero(eq, bb_ok, bb_fail);
                }
                self.b.switch_to(bb_fail);
                let text = msg.as_deref().unwrap_or(if *is_ne {
                    "assertion `left != right` failed"
                } else {
                    "assertion `left == right` failed"
                });
                self.emit_trap_with_msg(text);
                self.terminated = false;
                self.b.switch_to(bb_ok);
                IrVal::Void
            }
            HirExprKind::Await {
                into_fut,
                fut_ty,
                poll_fn,
                poll_dyn_slot,
                poll_ret_ty,
                await_idx,
            } => {
                let Some(meta) = self.f.async_meta.as_ref() else {
                    return IrVal::Void;
                };
                let sp = self.async_self_ptr.expect("async self ptr");
                let await_off = meta.await_storage_offset as i64;
                let cx_local = meta.cx_local;
                let cx_ty = self.f.locals[cx_local.0 as usize].ty;
                let n_awaits = meta.await_points.len();
                let ap_drop_fn = meta.await_points[*await_idx as usize].drop_fn;

                // 1. Evaluate the sub-future directly into State's unioned await storage.
                if !self.types().is_zero_sized(*fut_ty) {
                    if self.types().is_aggregate(*fut_ty) {
                        let _ = self
                            .eval_expr_into(into_fut, Some(AggDst::AsyncStateOffset(await_off)));
                    } else {
                        let fv = self.eval_expr(into_fut);
                        if !self.terminated {
                            let init_await_ptr =
                                self.agg_dst_addr(AggDst::AsyncStateOffset(await_off));
                            self.store_irval_to_addr(init_await_ptr, fv, *fut_ty, false);
                        }
                    }
                } else {
                    let _ = self.eval_expr(into_fut);
                }
                if self.terminated {
                    return IrVal::Void;
                }

                // 2. Persist state = await_idx + 1 and transfer to the resume/poll block.
                let st_val = self.b.imm((*await_idx + 1) as i64);
                self.b.store(sp, st_val, StoreKind::I32);
                let bb_poll = self.async_poll_bbs[*await_idx as usize];
                self.b.jmp(bb_poll);
                self.b.switch_to(bb_poll);
                self.terminated = false;

                // 3. Recompute await_ptr from `sp` (defined in bb_entry -> dominates bb_poll).
                let await_ptr = if await_off == 0 {
                    sp
                } else {
                    self.b.binop_imm(BinOp::Add, sp, await_off)
                };
                let cx_arg = HirExpr {
                    kind: HirExprKind::Local(cx_local),
                    ty: cx_ty,
                    span: expr.span,
                };
                let poll_res = if let Some(pfid) = poll_fn {
                    let pc = self.m.fn_ent_pcs[pfid];
                    let abi = self.m.fn_abis[pfid].clone();
                    let p_tys: Vec<TypeId> = self.m.hir.fns[pfid.0 as usize]
                        .params
                        .iter()
                        .map(|&(_, t)| t)
                        .collect();
                    self.emit_call_with_first_ptr(
                        CallTarget::Direct(pc),
                        &abi,
                        &p_tys,
                        Some(await_ptr),
                        &[cx_arg],
                        *poll_ret_ty,
                        false,
                        CallConv::Target,
                        None,
                    )
                } else if let Some(slot) = poll_dyn_slot {
                    let data_ptr = self.b.load(await_ptr, LoadKind::I64);
                    let vt_addr = self.b.binop_imm(BinOp::Add, await_ptr, 8);
                    let vt_ptr = self.b.load(vt_addr, LoadKind::I64);
                    let slot_off = ((3 + *slot) * 8) as i64;
                    let slot_addr = self.b.binop_imm(BinOp::Add, vt_ptr, slot_off);
                    let fn_ptr = self.b.load(slot_addr, LoadKind::I64);
                    let pin_pty = self.f.locals[meta.self_local.0 as usize].ty;
                    let full_params = vec![pin_pty, cx_ty];
                    let abi =
                        compute_abi_sig(self.types(), self.m.target, &full_params, *poll_ret_ty);
                    self.emit_call_with_first_ptr(
                        CallTarget::Indirect(fn_ptr),
                        &abi,
                        &full_params,
                        Some(data_ptr),
                        &[cx_arg],
                        *poll_ret_ty,
                        false,
                        CallConv::Target,
                        None,
                    )
                } else {
                    return IrVal::Void;
                };

                // 4. Inspect `Poll<T>` (handling fieldless, null-pointer niche, and tagged layouts).
                let (has_payload, tag_ty, payload_off, pending_idx, pending_disc, niche) =
                    match self.types().get(*poll_ret_ty).clone() {
                        TypeKind::Enum(e) => {
                            let ri = e
                                .variants
                                .iter()
                                .position(|v| v.name == "Ready")
                                .unwrap_or(0);
                            let pi = e
                                .variants
                                .iter()
                                .position(|v| v.name == "Pending")
                                .unwrap_or(1);
                            let rfoff = e.variants[ri].fields.first().map_or(0, |f| f.offset);
                            (
                                e.has_payload,
                                e.tag_ty,
                                e.payload_offset + rfoff,
                                pi,
                                e.variants[pi].discriminant,
                                e.niche,
                            )
                        }
                        _ => return IrVal::Void,
                    };
                let (is_pending, poll_addr_opt) = if !has_payload {
                    let s = self.as_scalar(poll_res, *poll_ret_ty);
                    (self.b.binop_imm(BinOp::Eq, s, pending_disc as i64), None)
                } else if let Some(niche) = niche {
                    let is_none = self.emit_niche_is_none(poll_res, None, *poll_ret_ty, niche);
                    let cmp = if pending_idx == niche.none_idx {
                        is_none
                    } else {
                        self.b.binop_imm(BinOp::Eq, is_none, 0)
                    };
                    (cmp, None)
                } else {
                    let paddr = self.materialize_addr(poll_res, *poll_ret_ty);
                    let tag = self.b.load(paddr, load_kind_for(self.types(), tag_ty));
                    (
                        self.b.binop_imm(BinOp::Eq, tag, pending_disc as i64),
                        Some(paddr),
                    )
                };

                let bb_pending = self.b.new_block();
                let bb_ready = self.b.new_block();
                self.b.branch_nonzero(is_pending, bb_pending, bb_ready);

                // 5a. Pending -> yield Poll::Pending to the executor (leaving state = await_idx + 1).
                self.b.switch_to(bb_pending);
                self.emit_async_pending_return();
                self.terminated = false;

                // 5b. Ready -> extract payload, mark running, drop completed sub-future, continue!
                self.b.switch_to(bb_ready);
                let ready_val = if self.types().is_zero_sized(ty) {
                    IrVal::Void
                } else if niche.is_some() {
                    if self.types().is_aggregate(ty) {
                        IrVal::Addr(self.materialize_addr(poll_res, *poll_ret_ty))
                    } else {
                        IrVal::Scalar(self.as_scalar(poll_res, ty))
                    }
                } else {
                    let paddr = poll_addr_opt
                        .unwrap_or_else(|| self.materialize_addr(poll_res, *poll_ret_ty));
                    let pay_addr = if payload_off == 0 {
                        paddr
                    } else {
                        self.b.binop_imm(BinOp::Add, paddr, payload_off as i64)
                    };
                    self.load_irval_from_addr(pay_addr, ty, false)
                };

                let running_st = self.b.imm((n_awaits + 1) as i64);
                self.b.store(sp, running_st, StoreKind::I32);
                if let Some(df) = ap_drop_fn {
                    let dpc = self.m.fn_ent_pcs[&df];
                    let dabi = self.m.fn_abis[&df].clone();
                    let dp_tys: Vec<TypeId> = self.m.hir.fns[df.0 as usize]
                        .params
                        .iter()
                        .map(|&(_, t)| t)
                        .collect();
                    let _ = self.emit_call_with_first_ptr(
                        CallTarget::Direct(dpc),
                        &dabi,
                        &dp_tys,
                        Some(await_ptr),
                        &[],
                        TY_UNIT,
                        false,
                        CallConv::Target,
                        None,
                    );
                }
                ready_val
            }
        }
    }

    fn eval_if(
        &mut self,
        cond: &HirExpr,
        then_blk: &HirBlock,
        else_expr: Option<&HirExpr>,
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        if let Some(cval) = const_bool_expr(cond) {
            return if cval {
                self.eval_block_into(then_blk, dst)
            } else if let Some(ee) = else_expr {
                self.eval_expr_into(ee, dst)
            } else {
                IrVal::Void
            };
        }
        if cond.ty == TY_NEVER {
            let _ = self.eval_expr(cond);
            return IrVal::Void;
        }
        let bb_then = self.b.new_block();
        let has_val = !self.types().is_zero_sized(ty);
        if else_expr.is_none() && !has_val {
            let bb_merge = self.b.new_block();
            self.emit_branch_cond(cond, bb_then, bb_merge);
            self.b.switch_to(bb_then);
            self.terminated = false;
            let _ = self.eval_block(then_blk);
            if !self.terminated {
                self.b.jmp(bb_merge);
            }
            self.terminated = false;
            self.b.switch_to(bb_merge);
            return IrVal::Void;
        }
        let bb_else = self.b.new_block();
        let bb_merge = self.b.new_block();
        let (rslot, branch_dst) = if let Some(d) = dst {
            (0, Some(d))
        } else if has_val {
            let rs = self.alloc_temp_slot(ty);
            let bd = self
                .types()
                .is_aggregate(ty)
                .then_some(AggDst::FreshSlot(rs));
            (rs, bd)
        } else {
            (0, None)
        };

        self.emit_branch_cond(cond, bb_then, bb_else);

        self.b.switch_to(bb_then);
        self.terminated = false;
        let tv = self.eval_block_into(then_blk, branch_dst);
        let then_term = self.terminated;
        if !then_term {
            if has_val && branch_dst.is_none() {
                self.store_irval_to_slot(rslot, tv, ty);
            }
            self.b.jmp(bb_merge);
        }

        self.b.switch_to(bb_else);
        self.terminated = false;
        if let Some(ee) = else_expr {
            let else_scope = self.push_scope();
            let ev = self.eval_expr_into(ee, branch_dst);
            if !self.terminated {
                if has_val && branch_dst.is_none() {
                    self.store_irval_to_slot(rslot, ev, ty);
                }
                self.end_scope(else_scope, None);
                self.b.jmp(bb_merge);
            } else {
                self.scopes.pop();
            }
        } else {
            self.b.jmp(bb_merge);
        }
        let else_term = self.terminated;

        if then_term && else_term {
            self.terminated = true;
            IrVal::Void
        } else {
            self.terminated = false;
            self.b.switch_to(bb_merge);
            if let Some(d) = dst {
                IrVal::Addr(self.agg_dst_addr(d))
            } else if has_val {
                self.load_irval_from_slot(rslot, ty)
            } else {
                IrVal::Void
            }
        }
    }

    fn eval_struct_init(
        &mut self,
        fields: &[(usize, HirExpr)],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        if self.types().is_zero_sized(ty) {
            for (_, fe) in fields {
                let _ = self.eval_expr(fe);
            }
            return IrVal::Void;
        }
        let (st_fields, size, align, packed) = match self.types().get(ty).clone() {
            TypeKind::Struct(s) => (
                s.fields.clone(),
                s.size as i64,
                s.align.max(1) as u32,
                s.repr.packed.is_some(),
            ),
            _ => return IrVal::Void,
        };
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        let need_zero = fields.len() != st_fields.len()
            || !struct_has_no_padding(self.types(), &st_fields, size as u64);
        if need_zero {
            self.b.mzero(addr, size, align);
        }
        for (fidx, fe) in fields {
            let fi = &st_fields[*fidx];
            let faddr = if fi.offset == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, fi.offset as i64)
            };
            if !packed && self.types().is_aggregate(fi.ty) && !self.types().is_zero_sized(fi.ty) {
                let _ = self.eval_expr_into(fe, Some(AggDst::FreshAddr(faddr)));
                if self.terminated {
                    return IrVal::Void;
                }
            } else {
                let fv = self.eval_expr(fe);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(faddr, fv, fi.ty, packed);
            }
        }
        IrVal::Addr(addr)
    }

    fn eval_enum_init(
        &mut self,
        variant_idx: usize,
        discriminant: i128,
        fields: &[(usize, HirExpr)],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let (has_payload, tag_ty, payload_off, vfields, size, align, niche, tagless_zst) =
            match self.types().get(ty).clone() {
                TypeKind::Enum(e) => (
                    e.has_payload,
                    e.tag_ty,
                    e.payload_offset,
                    e.variants[variant_idx].fields.clone(),
                    e.size as i64,
                    e.align.max(1) as u32,
                    e.niche,
                    e.tagless_zst,
                ),
                _ => return IrVal::Void,
            };
        if !has_payload {
            if matches!(
                self.types().int_kind(tag_ty),
                Some(IntKind::I128 | IntKind::U128)
            ) {
                let addr = match dst {
                    Some(d) => self.agg_dst_addr(d),
                    None => self.alloc_temp_addr(ty),
                };
                let (lo, hi) = imm_i128(&mut self.b, discriminant);
                store_i128(&mut self.b, addr, lo, hi);
                return IrVal::Addr(addr);
            }
            return IrVal::Scalar(self.b.imm(discriminant as i64));
        }
        if tagless_zst {
            for (_, fe) in fields {
                let _ = self.eval_expr(fe);
                if self.terminated {
                    return IrVal::Void;
                }
            }
            return IrVal::Void;
        }
        if let Some(niche) = niche {
            if variant_idx == niche.none_idx {
                if !self.types().is_aggregate(ty) {
                    for (_, fe) in fields {
                        let _ = self.eval_expr(fe);
                        if self.terminated {
                            return IrVal::Void;
                        }
                    }
                    return self.emit_niche_none_val(ty, niche, dst);
                }
                let res = self.emit_niche_none_val(ty, niche, dst);
                if let IrVal::Addr(addr) = res {
                    for (fidx, fe) in fields {
                        let fi = &vfields[*fidx];
                        if self.types().is_zero_sized(fi.ty) {
                            let _ = self.eval_expr(fe);
                            if self.terminated {
                                return IrVal::Void;
                            }
                        } else {
                            let faddr = if fi.offset == 0 {
                                addr
                            } else {
                                self.b.binop_imm(BinOp::Add, addr, fi.offset as i64)
                            };
                            if self.types().is_aggregate(fi.ty) {
                                let _ = self.eval_expr_into(fe, Some(AggDst::FreshAddr(faddr)));
                                if self.terminated {
                                    return IrVal::Void;
                                }
                            } else {
                                let fv = self.eval_expr(fe);
                                if self.terminated {
                                    return IrVal::Void;
                                }
                                self.store_irval_to_addr(faddr, fv, fi.ty, false);
                            }
                        }
                    }
                }
                return res;
            }
            debug_assert_eq!(variant_idx, niche.some_idx);
            if !self.types().is_aggregate(ty) {
                let mut payload_val: Option<ValueId> = None;
                for (fidx, fe) in fields {
                    let fi = &vfields[*fidx];
                    let fv = self.eval_expr(fe);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    if !self.types().is_zero_sized(fi.ty) {
                        payload_val = Some(self.as_scalar(fv, niche.niche_ty));
                    }
                }
                return IrVal::Scalar(payload_val.unwrap_or_else(|| self.b.imm(0)));
            }
            let addr = match dst {
                Some(d) => self.agg_dst_addr(d),
                None => self.alloc_temp_addr(ty),
            };
            let need_zero =
                niche.payload_ty == TY_UNIT || size as u64 > self.types().size_of(niche.payload_ty);
            if need_zero {
                self.b.mzero(addr, size, align);
            }
            for (fidx, fe) in fields {
                let fi = &vfields[*fidx];
                if self.types().is_zero_sized(fi.ty) {
                    let _ = self.eval_expr(fe);
                    if self.terminated {
                        return IrVal::Void;
                    }
                } else {
                    let faddr = if fi.offset == 0 {
                        addr
                    } else {
                        self.b.binop_imm(BinOp::Add, addr, fi.offset as i64)
                    };
                    if self.types().is_aggregate(fi.ty) {
                        let _ = self.eval_expr_into(fe, Some(AggDst::FreshAddr(faddr)));
                        if self.terminated {
                            return IrVal::Void;
                        }
                    } else {
                        let fv = self.eval_expr(fe);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        self.store_irval_to_addr(faddr, fv, fi.ty, false);
                    }
                }
            }
            return IrVal::Addr(addr);
        }
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        let tag_sz = self.types().size_of(tag_ty);
        let fields_sz: u64 = vfields.iter().map(|f| self.types().size_of(f.ty)).sum();
        let need_zero = fields.len() != vfields.len()
            || tag_sz != payload_off
            || payload_off + fields_sz != size as u64;
        if need_zero {
            self.b.mzero(addr, size, align);
        }
        if tag_ty != TY_UNIT {
            if matches!(
                self.types().int_kind(tag_ty),
                Some(IntKind::I128 | IntKind::U128)
            ) {
                let (lo, hi) = imm_i128(&mut self.b, discriminant);
                store_i128(&mut self.b, addr, lo, hi);
            } else {
                let tag_v = self.b.imm(discriminant as i64);
                let tag_sk = store_kind_for(self.types(), tag_ty);
                self.b.store(addr, tag_v, tag_sk);
            }
        }
        for (fidx, fe) in fields {
            let fi = &vfields[*fidx];
            let off = (payload_off + fi.offset) as i64;
            let faddr = if off == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, off)
            };
            if self.types().is_aggregate(fi.ty) && !self.types().is_zero_sized(fi.ty) {
                let _ = self.eval_expr_into(fe, Some(AggDst::FreshAddr(faddr)));
                if self.terminated {
                    return IrVal::Void;
                }
            } else {
                let fv = self.eval_expr(fe);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(faddr, fv, fi.ty, false);
            }
        }
        IrVal::Addr(addr)
    }

    fn eval_tuple_init(&mut self, elems: &[HirExpr], ty: TypeId, dst: Option<AggDst>) -> IrVal {
        if self.types().is_zero_sized(ty) {
            for e in elems {
                let _ = self.eval_expr(e);
            }
            return IrVal::Void;
        }
        let (offsets, etys, size, align) = match self.types().get(ty).clone() {
            TypeKind::Tuple(t) => (t.offsets, t.elems, t.size as i64, t.align.max(1) as u32),
            _ => return IrVal::Void,
        };
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        let sum_sz: u64 = etys.iter().map(|&t| self.types().size_of(t)).sum();
        if elems.len() != etys.len() || sum_sz != size as u64 {
            self.b.mzero(addr, size, align);
        }
        for (i, e) in elems.iter().enumerate() {
            let off = offsets[i] as i64;
            let eaddr = if off == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, off)
            };
            if self.types().is_aggregate(etys[i]) && !self.types().is_zero_sized(etys[i]) {
                let _ = self.eval_expr_into(e, Some(AggDst::FreshAddr(eaddr)));
                if self.terminated {
                    return IrVal::Void;
                }
            } else {
                let ev = self.eval_expr(e);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(eaddr, ev, etys[i], false);
            }
        }
        IrVal::Addr(addr)
    }

    fn eval_array_init(&mut self, elems: &[HirExpr], ty: TypeId, dst: Option<AggDst>) -> IrVal {
        if self.types().is_zero_sized(ty) {
            for e in elems {
                let _ = self.eval_expr(e);
            }
            return IrVal::Void;
        }
        let elem_ty = match self.types().get(ty) {
            TypeKind::Array { elem, .. } => *elem,
            _ => return IrVal::Void,
        };
        let esz = self.types().size_of(elem_ty) as i64;
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        for (i, e) in elems.iter().enumerate() {
            let off = (i as i64) * esz;
            let eaddr = if off == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, off)
            };
            if self.types().is_aggregate(elem_ty) && !self.types().is_zero_sized(elem_ty) {
                let _ = self.eval_expr_into(e, Some(AggDst::FreshAddr(eaddr)));
                if self.terminated {
                    return IrVal::Void;
                }
            } else {
                let ev = self.eval_expr(e);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(eaddr, ev, elem_ty, false);
            }
        }
        IrVal::Addr(addr)
    }

    fn eval_array_repeat(
        &mut self,
        value: &HirExpr,
        len: u64,
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let elem_ty = value.ty;
        if self.types().is_zero_sized(ty) {
            let _ = self.eval_expr(value);
            return IrVal::Void;
        }
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        if is_all_zero_expr(value, self.types()) {
            let total_sz = self.types().size_of(ty) as i64;
            let al = self.types().align_of(ty).max(1) as u32;
            self.b.mzero(addr, total_sz, al);
            return IrVal::Addr(addr);
        }
        let vv = self.eval_expr(value);
        if self.terminated {
            return IrVal::Void;
        }
        let esz = self.types().size_of(elem_ty) as i64;
        if len <= 8 {
            for i in 0..(len as i64) {
                let off = i * esz;
                let eaddr = if off == 0 {
                    addr
                } else {
                    self.b.binop_imm(BinOp::Add, addr, off)
                };
                self.store_irval_to_addr(eaddr, vv, elem_ty, false);
            }
        } else {
            let val_slot = self.alloc_temp_slot(elem_ty);
            self.store_irval_to_slot(val_slot, vv, elem_ty);
            let idx_slot = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(idx_slot, z, StoreKind::I64);
            let bb_h = self.b.new_block();
            let bb_b = self.b.new_block();
            let bb_d = self.b.new_block();
            self.b.jmp(bb_h);
            self.b.switch_to(bb_h);
            let i = self.b.load_local(idx_slot, LoadKind::I64);
            let c = self.b.binop_imm(BinOp::Ult, i, len as i64);
            self.b.branch_nonzero(c, bb_b, bb_d);
            self.b.switch_to(bb_b);
            let off = self.b.binop_imm(BinOp::Mul, i, esz);
            let edst = self.b.binop(BinOp::Add, addr, off);
            let elem_v = self.load_irval_from_slot(val_slot, elem_ty);
            self.store_irval_to_addr(edst, elem_v, elem_ty, false);
            let next = self.b.binop_imm(BinOp::Add, i, 1);
            self.b.store_local(idx_slot, next, StoreKind::I64);
            self.b.jmp(bb_h);
            self.b.switch_to(bb_d);
            if val_slot < 0 {
                let _ = self.b.lifetime_end(val_slot);
            }
        }
        IrVal::Addr(addr)
    }

    pub(super) fn emit_branch_cond(&mut self, cond: &HirExpr, bb_true: BlockId, bb_false: BlockId) {
        if self.terminated {
            return;
        }
        if let Some(cval) = const_bool_expr(cond) {
            self.b.jmp(if cval { bb_true } else { bb_false });
            return;
        }
        match &cond.kind {
            HirExprKind::Unary {
                op: UnaryOp::Not,
                expr: inner,
            } if cond.ty == TY_BOOL => {
                self.emit_branch_cond(inner, bb_false, bb_true);
            }
            HirExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                let bb_rhs = self.b.new_block();
                self.emit_branch_cond(lhs, bb_rhs, bb_false);
                self.b.switch_to(bb_rhs);
                self.terminated = false;
                self.emit_branch_cond(rhs, bb_true, bb_false);
            }
            HirExprKind::Binary {
                op: BinOpKind::LogOr,
                lhs,
                rhs,
            } => {
                let bb_rhs = self.b.new_block();
                self.emit_branch_cond(lhs, bb_true, bb_rhs);
                self.b.switch_to(bb_rhs);
                self.terminated = false;
                self.emit_branch_cond(rhs, bb_true, bb_false);
            }
            HirExprKind::Block {
                label_id: None,
                block: blk,
            } => {
                for stmt in &blk.stmts {
                    self.eval_stmt(stmt);
                    if self.terminated {
                        return;
                    }
                }
                if let Some(tail) = &blk.tail {
                    self.emit_branch_cond(tail, bb_true, bb_false);
                }
            }
            _ => {
                let cv = self.eval_expr(cond);
                if !self.terminated {
                    let s = self.as_scalar(cv, TY_BOOL);
                    self.b.branch_nonzero(s, bb_true, bb_false);
                }
            }
        }
    }

    fn is_invertible_scalar_cmp(&self, ty: TypeId) -> bool {
        match self.types().get(ty) {
            TypeKind::Bool | TypeKind::Char | TypeKind::FnPtr { .. } => true,
            TypeKind::Int(k) => !matches!(k, IntKind::I128 | IntKind::U128),
            TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => {
                !self.types().is_unsized(*inner)
            }
            TypeKind::Enum(e) => !e.has_payload,
            _ => false,
        }
    }

    pub(super) fn eval_binary(
        &mut self,
        op: BinOpKind,
        lhs: &HirExpr,
        rhs: &HirExpr,
        ty: TypeId,
    ) -> IrVal {
        // Short-circuit `&&` and `||`.
        if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
            let lv = self.eval_expr(lhs);
            if self.terminated {
                return IrVal::Void;
            }
            let ls = self.as_scalar(lv, TY_BOOL);
            let rslot = self.b.alloc_synthetic_local();
            self.b.store_local(rslot, ls, StoreKind::I8);
            let bb_rhs = self.b.new_block();
            let bb_done = self.b.new_block();
            if op == BinOpKind::LogAnd {
                self.b.branch_nonzero(ls, bb_rhs, bb_done);
            } else {
                self.b.branch_nonzero(ls, bb_done, bb_rhs);
            }
            self.b.switch_to(bb_rhs);
            let rv = self.eval_expr(rhs);
            if !self.terminated {
                let rs = self.as_scalar(rv, TY_BOOL);
                self.b.store_local(rslot, rs, StoreKind::I8);
                self.b.jmp(bb_done);
            }
            self.terminated = false;
            self.b.switch_to(bb_done);
            return IrVal::Scalar(self.b.load_local(rslot, LoadKind::U8));
        }

        let lv = self.eval_expr(lhs);
        if self.terminated {
            return IrVal::Void;
        }
        let rv = self.eval_expr(rhs);
        if self.terminated {
            return IrVal::Void;
        }
        self.eval_binary_values(op, lv, lhs.ty, rv, rhs.ty, ty)
    }

    pub(super) fn eval_binary_values(
        &mut self,
        op: BinOpKind,
        lv: IrVal,
        lty: TypeId,
        rv: IrVal,
        rty: TypeId,
        out_ty: TypeId,
    ) -> IrVal {
        // Structural equality `==` / `!=` for references (`&str`, `&[T]`, `&T`),
        // aggregates (`Struct`, `Enum`, `Tuple`, `Array`), and zero-sized types.
        if matches!(op, BinOpKind::Eq | BinOpKind::Ne)
            && (self.types().is_zero_sized(lty)
                || matches!(
                    self.types().get(lty),
                    TypeKind::Ref { .. }
                        | TypeKind::Struct(_)
                        | TypeKind::Tuple(_)
                        | TypeKind::Array { .. }
                )
                || matches!(self.types().get(lty), TypeKind::Enum(e) if e.has_payload))
        {
            let eq = self.emit_structural_eq(lv, rv, lty);
            return IrVal::Scalar(if op == BinOpKind::Ne {
                self.b.binop_imm(BinOp::Eq, eq, 0)
            } else {
                eq
            });
        }

        // Structural ordering `<` / `<=` / `>` / `>=` for aggregates, payload/fieldless enums,
        // references, and zero-sized types.
        if matches!(
            op,
            BinOpKind::Lt | BinOpKind::Le | BinOpKind::Gt | BinOpKind::Ge
        ) && (self.types().is_zero_sized(lty)
            || matches!(
                self.types().get(lty),
                TypeKind::Ref { .. }
                    | TypeKind::Struct(_)
                    | TypeKind::Tuple(_)
                    | TypeKind::Array { .. }
                    | TypeKind::Enum(_)
            ))
        {
            return IrVal::Scalar(self.emit_structural_ord(op, lv, rv, lty));
        }

        // 128-bit integers.
        if matches!(
            self.types().int_kind(lty),
            Some(IntKind::I128 | IntKind::U128)
        ) {
            let signed = self.types().is_signed_int(lty);
            let la = self.materialize_addr(lv, lty);
            let (alo, ahi) = load_i128(&mut self.b, la);
            if matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
                let amt = self.as_scalar(rv, rty);
                let (rlo, rhi) = if op == BinOpKind::Shl {
                    shl128(&mut self.b, alo, ahi, amt)
                } else {
                    shr128(&mut self.b, alo, ahi, amt, signed)
                };
                let dst = self.alloc_temp_addr(out_ty);
                store_i128(&mut self.b, dst, rlo, rhi);
                return IrVal::Addr(dst);
            }
            let ra = self.materialize_addr(rv, rty);
            let (blo, bhi) = load_i128(&mut self.b, ra);
            if matches!(
                op,
                BinOpKind::Eq
                    | BinOpKind::Ne
                    | BinOpKind::Lt
                    | BinOpKind::Le
                    | BinOpKind::Gt
                    | BinOpKind::Ge
            ) {
                return IrVal::Scalar(cmp128(&mut self.b, op, alo, ahi, blo, bhi, signed));
            }
            let (rlo, rhi) = match op {
                BinOpKind::Add => add128(&mut self.b, alo, ahi, blo, bhi),
                BinOpKind::Sub => sub128(&mut self.b, alo, ahi, blo, bhi),
                BinOpKind::Mul => mul128(&mut self.b, alo, ahi, blo, bhi),
                BinOpKind::BitAnd => (
                    self.b.binop(BinOp::And, alo, blo),
                    self.b.binop(BinOp::And, ahi, bhi),
                ),
                BinOpKind::BitOr => (
                    self.b.binop(BinOp::Or, alo, blo),
                    self.b.binop(BinOp::Or, ahi, bhi),
                ),
                BinOpKind::BitXor => (
                    self.b.binop(BinOp::Xor, alo, blo),
                    self.b.binop(BinOp::Xor, ahi, bhi),
                ),
                BinOpKind::Div | BinOpKind::Rem => {
                    if self.m.runtime_checks {
                        let dz = self.b.binop(BinOp::Or, blo, bhi);
                        let is_z = self.b.binop_imm(BinOp::Eq, dz, 0);
                        let bb_f = self.b.new_block();
                        let bb_ok = self.b.new_block();
                        self.b.expect(Some(false));
                        self.b.branch_nonzero(is_z, bb_f, bb_ok);
                        self.b.switch_to(bb_f);
                        self.emit_trap_with_msg("attempt to divide by zero");
                        self.terminated = false;
                        self.b.switch_to(bb_ok);
                    }
                    let (qlo, qhi, remlo, remhi) = if signed {
                        sdivmod128(&mut self.b, alo, ahi, blo, bhi)
                    } else {
                        udivmod128(&mut self.b, alo, ahi, blo, bhi)
                    };
                    if op == BinOpKind::Div {
                        (qlo, qhi)
                    } else {
                        (remlo, remhi)
                    }
                }
                _ => (alo, ahi),
            };
            let dst = self.alloc_temp_addr(out_ty);
            store_i128(&mut self.b, dst, rlo, rhi);
            return IrVal::Addr(dst);
        }

        // Floating-point operations.
        if self.types().is_float(lty) {
            let l = self.as_scalar(lv, lty);
            let r = self.as_scalar(rv, rty);
            let is_f32 = lty == TY_F32;
            if op == BinOpKind::Rem {
                let fmod_name = if is_f32 { "fmodf" } else { "fmod" };
                let bind = self
                    .m
                    .ensure_c_binding_typed(fmod_name, &[lty, rty], lty, false);
                let mut fp = FpMask::EMPTY;
                fp.set(0);
                fp.set(1);
                let mut w = ArgWidths::default();
                let bsz = if is_f32 { 4 } else { 8 };
                w.set(0, bsz);
                w.set(1, bsz);
                let c = self.b.call_ext(bind, vec![l, r], fp, true);
                self.b.set_call_arg_widths(c, w);
                return IrVal::Scalar(if is_f32 { self.b.mark_f32(c) } else { c });
            }
            let bop = match op {
                BinOpKind::Add => BinOp::Fadd,
                BinOpKind::Sub => BinOp::Fsub,
                BinOpKind::Mul => BinOp::Fmul,
                BinOpKind::Div => BinOp::Fdiv,
                BinOpKind::Eq => BinOp::Feq,
                BinOpKind::Ne => BinOp::Fne,
                BinOpKind::Lt => BinOp::Flt,
                BinOpKind::Le => BinOp::Fle,
                BinOpKind::Gt => BinOp::Fgt,
                BinOpKind::Ge => BinOp::Fge,
                _ => BinOp::Fadd,
            };
            let res = self.b.binop(bop, l, r);
            let is_cmp = matches!(
                op,
                BinOpKind::Eq
                    | BinOpKind::Ne
                    | BinOpKind::Lt
                    | BinOpKind::Le
                    | BinOpKind::Gt
                    | BinOpKind::Ge
            );
            return IrVal::Scalar(if !is_cmp && is_f32 {
                self.b.mark_f32(res)
            } else {
                res
            });
        }

        // Scalar integer / bool / char / pointer / fieldless-enum operations.
        let l = self.as_scalar(lv, lty);
        let r = self.as_scalar(rv, rty);
        let signed = self.types().is_signed_int(lty);
        let bits = self.types().int_kind(lty).map_or(64u16, IntKind::bits);

        if matches!(op, BinOpKind::Div | BinOpKind::Rem) && self.m.runtime_checks {
            let is_z = self.b.binop_imm(BinOp::Eq, r, 0);
            let bb_f = self.b.new_block();
            let bb_ok = self.b.new_block();
            self.b.expect(Some(false));
            self.b.branch_nonzero(is_z, bb_f, bb_ok);
            self.b.switch_to(bb_f);
            self.emit_trap_with_msg("attempt to divide by zero");
            self.terminated = false;
            self.b.switch_to(bb_ok);
        }

        let res = match op {
            BinOpKind::Add => {
                let v = self.b.binop(BinOp::Add, l, r);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Sub => {
                let v = self.b.binop(BinOp::Sub, l, r);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Mul => {
                let v = self.b.binop(BinOp::Mul, l, r);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Div => {
                let bop = if signed { BinOp::Div } else { BinOp::Divu };
                let v = self.b.binop(bop, l, r);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Rem => {
                let bop = if signed { BinOp::Mod } else { BinOp::Modu };
                let v = self.b.binop(bop, l, r);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::BitAnd => self.b.binop(BinOp::And, l, r),
            BinOpKind::BitOr => self.b.binop(BinOp::Or, l, r),
            BinOpKind::BitXor => self.b.binop(BinOp::Xor, l, r),
            BinOpKind::Shl => {
                let mask = i64::from(bits - 1);
                let amt = self.b.binop_imm(BinOp::And, r, mask);
                let v = self.b.binop(BinOp::Shl, l, amt);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Shr => {
                let mask = i64::from(bits - 1);
                let amt = self.b.binop_imm(BinOp::And, r, mask);
                let bop = if signed { BinOp::Shr } else { BinOp::Shru };
                let v = self.b.binop(bop, l, amt);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Eq => self.b.binop(BinOp::Eq, l, r),
            BinOpKind::Ne => self.b.binop(BinOp::Ne, l, r),
            BinOpKind::Lt => self
                .b
                .binop(if signed { BinOp::Lt } else { BinOp::Ult }, l, r),
            BinOpKind::Le => self
                .b
                .binop(if signed { BinOp::Le } else { BinOp::Ule }, l, r),
            BinOpKind::Gt => self
                .b
                .binop(if signed { BinOp::Gt } else { BinOp::Ugt }, l, r),
            BinOpKind::Ge => self
                .b
                .binop(if signed { BinOp::Ge } else { BinOp::Uge }, l, r),
            _ => l,
        };
        IrVal::Scalar(res)
    }

    pub(super) fn eval_cast(&mut self, inner: &HirExpr, target: TypeId) -> IrVal {
        let src_ty = inner.ty;
        let v = self.eval_expr(inner);
        if self.terminated || src_ty == target {
            return v;
        }
        // Single-variant fieldless enum is zero-sized (no stored tag), so casting it to an
        // integer always yields its sole variant's discriminant.
        if let TypeKind::Enum(e) = self.types().get(src_ty).clone()
            && !e.has_payload
            && e.variants.len() == 1
            && self.types().is_int(target)
        {
            let disc = e.variants[0].discriminant;
            if matches!(
                self.types().int_kind(target),
                Some(IntKind::I128 | IntKind::U128)
            ) {
                let addr = self.alloc_temp_addr(target);
                let (lo, hi) = imm_i128(&mut self.b, disc);
                store_i128(&mut self.b, addr, lo, hi);
                return IrVal::Addr(addr);
            }
            let raw = self.b.imm(disc as i64);
            return IrVal::Scalar(self.normalize_int(raw, target));
        }
        // Fat pointer -> fat pointer (`&str` -> `&[u8]`, `&mut [T]` -> `&[T]`).
        if self.types().is_fat_ptr(src_ty) && self.types().is_fat_ptr(target) {
            return v;
        }
        // Thin array ref/ptr -> fat slice ref/ptr (`&[T; N]` as `&[T]`).
        if !self.types().is_fat_ptr(src_ty)
            && self.types().is_fat_ptr(target)
            && let Some(inner_arr) = self.types().deref_inner(src_ty)
            && let TypeKind::Array { len, .. } = self.types().get(inner_arr).clone()
        {
            let ptr = self.as_scalar(v, src_ty);
            let len_v = self.b.imm(len as i64);
            let addr = self.alloc_temp_addr(target);
            self.b.store(addr, ptr, StoreKind::I64);
            let laddr = self.b.binop_imm(BinOp::Add, addr, 8);
            self.b.store(laddr, len_v, StoreKind::I64);
            return IrVal::Addr(addr);
        }
        // Fat pointer -> thin pointer (`&[T]` as `*const T`).
        if self.types().is_fat_ptr(src_ty) && !self.types().is_fat_ptr(target) {
            let a = self.materialize_addr(v, src_ty);
            return IrVal::Scalar(self.b.load(a, LoadKind::I64));
        }

        let src_128 = matches!(
            self.types().int_kind(src_ty),
            Some(IntKind::I128 | IntKind::U128)
        );
        let dst_128 = matches!(
            self.types().int_kind(target),
            Some(IntKind::I128 | IntKind::U128)
        );
        let src_fp = self.types().is_float(src_ty);
        let dst_fp = self.types().is_float(target);
        if src_128 && dst_128 {
            return v;
        }
        if src_128 && dst_fp {
            let a = self.materialize_addr(v, src_ty);
            let (lo, hi) = load_i128(&mut self.b, a);
            let two64 = self.f64_const(18446744073709551616.0_f64);
            let f64_res = if self.types().is_signed_int(src_ty) {
                let is_neg = self.b.binop_imm(BinOp::Lt, hi, 0);
                let (nlo, nhi) = neg128(&mut self.b, lo, hi);
                let alo = choose_i64(&mut self.b, is_neg, nlo, lo);
                let ahi = choose_i64(&mut self.b, is_neg, nhi, hi);
                let f_hi = self.b.fp_cast(FpCastKind::UIntToFp, ahi);
                let f_lo = self.b.fp_cast(FpCastKind::UIntToFp, alo);
                let hi_scaled = self.b.binop(BinOp::Fmul, f_hi, two64);
                let mag = self.b.binop(BinOp::Fadd, hi_scaled, f_lo);
                let neg_mag = self.b.fneg(mag);
                self.choose_f64(is_neg, neg_mag, mag)
            } else {
                let f_hi = self.b.fp_cast(FpCastKind::UIntToFp, hi);
                let f_lo = self.b.fp_cast(FpCastKind::UIntToFp, lo);
                let hi_scaled = self.b.binop(BinOp::Fmul, f_hi, two64);
                self.b.binop(BinOp::Fadd, hi_scaled, f_lo)
            };
            let out = if target == TY_F32 {
                self.b.fp_narrow_to_f32(f64_res)
            } else {
                f64_res
            };
            return IrVal::Scalar(out);
        }
        if src_fp && dst_128 {
            let s = self.as_scalar(v, src_ty);
            let f = if src_ty == TY_F32 {
                self.b.fp_widen_to_f64(s)
            } else {
                s
            };
            let signed = self.types().is_signed_int(target);
            let zero_f = self.f64_const(0.0);
            let is_neg = self.b.binop(BinOp::Flt, f, zero_f);
            let neg_f = self.b.fneg(f);
            let abs_f = if signed {
                self.choose_f64(is_neg, neg_f, f)
            } else {
                self.choose_f64(is_neg, zero_f, f)
            };
            let two64 = self.f64_const(18446744073709551616.0_f64);
            let inv_two64 = self.f64_const(1.0_f64 / 18446744073709551616.0_f64);
            let sat_lim = if signed {
                170141183460469231731687303715884105728.0_f64
            } else {
                340282366920938463463374607431768211456.0_f64
            };
            let sat_f = self.f64_const(sat_lim);
            let is_sat = self.b.binop(BinOp::Fge, abs_f, sat_f);
            let ge_2_64 = self.b.binop(BinOp::Fge, abs_f, two64);
            let lo_slot = self.b.alloc_synthetic_local();
            let hi_slot = self.b.alloc_synthetic_local();
            let bb_sat = self.b.new_block();
            let bb_inrange = self.b.new_block();
            let bb_big = self.b.new_block();
            let bb_small = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(is_sat, bb_sat, bb_inrange);

            self.b.switch_to(bb_sat);
            if signed {
                let min_lo = self.b.imm(0);
                let min_hi = self.b.imm(i64::MIN);
                let max_lo = self.b.imm(-1);
                let max_hi = self.b.imm(i64::MAX);
                let slo = choose_i64(&mut self.b, is_neg, min_lo, max_lo);
                let shi = choose_i64(&mut self.b, is_neg, min_hi, max_hi);
                self.b.store_local(lo_slot, slo, StoreKind::I64);
                self.b.store_local(hi_slot, shi, StoreKind::I64);
            } else {
                let max_all = self.b.imm(-1);
                self.b.store_local(lo_slot, max_all, StoreKind::I64);
                self.b.store_local(hi_slot, max_all, StoreKind::I64);
            }
            self.b.jmp(bb_done);

            self.b.switch_to(bb_inrange);
            self.b.branch_nonzero(ge_2_64, bb_big, bb_small);

            self.b.switch_to(bb_small);
            let slo = self.b.fp_cast(FpCastKind::UFpToInt, abs_f);
            let sz = self.b.imm(0);
            self.store_signed_mag_i128(lo_slot, hi_slot, slo, sz, signed, is_neg);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_big);
            let q = self.b.binop(BinOp::Fmul, abs_f, inv_two64);
            let bhi = self.b.fp_cast(FpCastKind::UFpToInt, q);
            let bhi_f = self.b.fp_cast(FpCastKind::UIntToFp, bhi);
            let bhi_scaled = self.b.binop(BinOp::Fmul, bhi_f, two64);
            let rem = self.b.binop(BinOp::Fsub, abs_f, bhi_scaled);
            let blo = self.b.fp_cast(FpCastKind::UFpToInt, rem);
            self.store_signed_mag_i128(lo_slot, hi_slot, blo, bhi, signed, is_neg);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_done);
            let rlo = self.b.load_local(lo_slot, LoadKind::I64);
            let rhi = self.b.load_local(hi_slot, LoadKind::I64);
            let dst = self.alloc_temp_addr(target);
            store_i128(&mut self.b, dst, rlo, rhi);
            return IrVal::Addr(dst);
        }
        if src_128 {
            let a = self.materialize_addr(v, src_ty);
            let (lo, _) = load_i128(&mut self.b, a);
            return IrVal::Scalar(self.normalize_int(lo, target));
        }
        if dst_128 {
            let s = self.as_scalar(v, src_ty);
            let hi = if self.types().is_signed_int(src_ty) {
                self.b.binop_imm(BinOp::Shr, s, 63)
            } else {
                self.b.imm(0)
            };
            let dst = self.alloc_temp_addr(target);
            store_i128(&mut self.b, dst, s, hi);
            return IrVal::Addr(dst);
        }

        let s = self.as_scalar(v, src_ty);

        if src_fp && dst_fp {
            if src_ty == TY_F32 && target == TY_F64 {
                return IrVal::Scalar(self.b.fp_widen_to_f64(s));
            }
            if src_ty == TY_F64 && target == TY_F32 {
                return IrVal::Scalar(self.b.fp_narrow_to_f32(s));
            }
            return IrVal::Scalar(s);
        }
        if src_fp && !dst_fp {
            let f64_v = if src_ty == TY_F32 {
                self.b.fp_widen_to_f64(s)
            } else {
                s
            };
            let kind = if self.types().is_signed_int(target) {
                FpCastKind::FpToInt
            } else {
                FpCastKind::UFpToInt
            };
            let iv = self.b.fp_cast(kind, f64_v);
            return IrVal::Scalar(self.normalize_int(iv, target));
        }
        if !src_fp && dst_fp {
            let kind = if self.types().is_signed_int(src_ty) {
                FpCastKind::IntToFp
            } else {
                FpCastKind::UIntToFp
            };
            let fv = if target == TY_F32 {
                self.b.fp_cast_to_f32(kind, s)
            } else {
                self.b.fp_cast(kind, s)
            };
            return IrVal::Scalar(fv);
        }

        // Integer / bool / char / enum / pointer -> integer / char / pointer.
        IrVal::Scalar(self.normalize_int(s, target))
    }

    pub(super) fn align_up_dyn_offset(
        &mut self,
        offset: u64,
        vtable_ptr: ValueId,
        packed_cap: Option<u64>,
    ) -> ValueId {
        let align_addr = self.b.binop_imm(BinOp::Add, vtable_ptr, 16);
        let raw_align = self.b.load(align_addr, LoadKind::I64);
        let dyn_align = if let Some(cap) = packed_cap {
            let cap_v = self.b.imm(cap as i64);
            let gt = self.b.binop(BinOp::Ugt, raw_align, cap_v);
            let slot = self.b.alloc_synthetic_local();
            self.b.store_local(slot, raw_align, StoreKind::I64);
            let bb_cap = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(gt, bb_cap, bb_done);
            self.b.switch_to(bb_cap);
            self.b.store_local(slot, cap_v, StoreKind::I64);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_done);
            self.b.load_local(slot, LoadKind::I64)
        } else {
            raw_align
        };
        let mask = self.b.binop_imm(BinOp::Sub, dyn_align, 1);
        let bumped = self.b.binop_imm(BinOp::Add, mask, offset as i64);
        let not_mask = self.b.binop_imm(BinOp::Xor, mask, -1);
        self.b.binop(BinOp::And, bumped, not_mask)
    }

    pub(super) fn eval_fat_place_ptr(&mut self, expr: &HirExpr) -> Option<(ValueId, ValueId)> {
        match &expr.kind {
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: ptr_inner,
            } if self.types().is_fat_ptr(ptr_inner.ty) => {
                let fv = self.eval_expr(ptr_inner);
                let a = self.materialize_addr(fv, ptr_inner.ty);
                let data = self.b.load(a, LoadKind::I64);
                let maddr = self.b.binop_imm(BinOp::Add, a, 8);
                let meta = self.b.load(maddr, LoadKind::I64);
                Some((data, meta))
            }
            HirExprKind::Field { base, offset, .. } => {
                let (data, meta) = self.eval_fat_place_ptr(base)?;
                let base_pack = match self.types().get(base.ty) {
                    TypeKind::Struct(st) => st.repr.packed.map(|p| u64::from(p.max(1))),
                    _ => None,
                };
                let new_data = if *offset == 0 {
                    data
                } else if base_pack != Some(1) && self.types().unsized_tail_is_dyn(expr.ty) {
                    let aligned_off = self.align_up_dyn_offset(*offset, meta, base_pack);
                    self.b.binop(BinOp::Add, data, aligned_off)
                } else {
                    self.b.binop_imm(BinOp::Add, data, *offset as i64)
                };
                Some((new_data, meta))
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_inline_asm(
        &mut self,
        template: &str,
        operands: &[HirAsmOperand],
        labels: &[HirBlock],
        mut clobber_regs: u32,
        mut clobber_fp_regs: u32,
        clobber_memory: bool,
        volatile: bool,
        noreturn: bool,
    ) -> IrVal {
        let mut c5_ops: Vec<AsmOperand> = Vec::with_capacity(operands.len());
        let mut args: Vec<ValueId> = Vec::with_capacity(operands.len());
        let mut post_writes: Vec<(ValueId, &HirExpr, TypeId)> = Vec::new();
        let is_a64 = self.m.target.is_aarch64();
        let mut pre_template = String::new();
        let mut post_template = String::new();

        let map_reg = |reg: HirAsmReg| -> (AsmConstraint, u8, bool, u32, u32, Option<u8>) {
            match reg {
                HirAsmReg::Reg => (AsmConstraint::Reg, 0, false, 0, 0, None),
                HirAsmReg::Fp => (AsmConstraint::Fp, 0, true, 0, 0, None),
                HirAsmReg::FpLimit(lim) => (AsmConstraint::Fp, lim, true, 0, 0, None),
                HirAsmReg::FixedGp(r) if is_a64 && matches!(r, 16 | 17) => {
                    (AsmConstraint::Reg, 0, false, 1u32 << r, 0, Some(r))
                }
                HirAsmReg::FixedGp(r) => (AsmConstraint::Fixed(r), 0, false, 1u32 << r, 0, None),
                HirAsmReg::FixedFp(r) => (AsmConstraint::Fp, 0, true, 0, 1u32 << r, None),
            }
        };

        for op in operands {
            let op_idx = c5_ops.len();
            match op {
                HirAsmOperand::In { reg, expr } => {
                    let (constraint, fp_limit, is_fp, gpr_c, fpr_c, a64_scratch) = map_reg(*reg);
                    if let Some(sr) = a64_scratch {
                        use core::fmt::Write as _;
                        let _ = writeln!(pre_template, "mov x{sr}, %x{op_idx}");
                    }
                    clobber_regs |= gpr_c;
                    clobber_fp_regs |= fpr_c;
                    let val = self.eval_expr(expr);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    if is_fp {
                        let slot = self.b.alloc_synthetic_struct(16, 16);
                        self.record_scope_slot(slot);
                        let slot_addr = self.local_addr_tracked(slot);
                        let z = self.b.imm(0);
                        self.b.store(slot_addr, z, StoreKind::I64);
                        let hi = self.b.binop_imm(BinOp::Add, slot_addr, 8);
                        self.b.store(hi, z, StoreKind::I64);
                        self.store_irval_to_addr(slot_addr, val, expr.ty, false);
                        args.push(slot_addr);
                        c5_ops.push(AsmOperand {
                            constraint,
                            is_output: false,
                            is_rw: false,
                            width: 16,
                            seg: AsmSeg::None,
                            static_arg: false,
                            value: false,
                            volatile_object: false,
                            early_clobber: false,
                            fp_limit,
                        });
                    } else {
                        let sz = self.types().size_of(expr.ty);
                        let width = match sz {
                            1 => 1,
                            2 => 2,
                            4 => 4,
                            _ => 8,
                        };
                        let arg_val = if matches!(self.types().get(expr.ty), TypeKind::Float(_))
                            || self.types().is_aggregate(expr.ty)
                        {
                            let slot = self.b.alloc_synthetic_local();
                            self.record_scope_slot(slot);
                            let slot_addr = self.local_addr_tracked(slot);
                            let z = self.b.imm(0);
                            self.b.store(slot_addr, z, StoreKind::I64);
                            self.store_irval_to_addr(slot_addr, val, expr.ty, false);
                            self.b.load(slot_addr, LoadKind::I64)
                        } else {
                            self.as_scalar(val, expr.ty)
                        };
                        args.push(arg_val);
                        c5_ops.push(AsmOperand {
                            constraint,
                            is_output: false,
                            is_rw: false,
                            width,
                            seg: AsmSeg::None,
                            static_arg: false,
                            value: false,
                            volatile_object: false,
                            early_clobber: false,
                            fp_limit,
                        });
                    }
                }
                HirAsmOperand::Out {
                    reg,
                    late,
                    place,
                    ty: oty,
                } => {
                    let (constraint, fp_limit, is_fp, gpr_c, fpr_c, a64_scratch) = map_reg(*reg);
                    if let Some(sr) = a64_scratch {
                        use core::fmt::Write as _;
                        let _ = writeln!(post_template, "mov %x{op_idx}, x{sr}");
                    }
                    clobber_regs |= gpr_c;
                    clobber_fp_regs |= fpr_c;
                    let (slot_addr, width) = if is_fp {
                        let slot = self.b.alloc_synthetic_struct(16, 16);
                        self.record_scope_slot(slot);
                        (self.local_addr_tracked(slot), 16u8)
                    } else {
                        let slot = self.b.alloc_synthetic_local();
                        self.record_scope_slot(slot);
                        let sz = self.types().size_of(*oty);
                        let w = match sz {
                            1 => 1,
                            2 => 2,
                            4 => 4,
                            _ => 8,
                        };
                        (self.local_addr_tracked(slot), w)
                    };
                    args.push(slot_addr);
                    c5_ops.push(AsmOperand {
                        constraint,
                        is_output: true,
                        is_rw: false,
                        width,
                        seg: AsmSeg::None,
                        static_arg: false,
                        value: false,
                        volatile_object: false,
                        early_clobber: !*late,
                        fp_limit,
                    });
                    if let Some(p) = place {
                        post_writes.push((slot_addr, p, *oty));
                    }
                }
                HirAsmOperand::InOut {
                    reg,
                    late,
                    in_expr,
                    out_place,
                    ty: oty,
                } => {
                    let (constraint, fp_limit, is_fp, gpr_c, fpr_c, a64_scratch) = map_reg(*reg);
                    if let Some(sr) = a64_scratch {
                        use core::fmt::Write as _;
                        let _ = writeln!(pre_template, "mov x{sr}, %x{op_idx}");
                        let _ = writeln!(post_template, "mov %x{op_idx}, x{sr}");
                    }
                    clobber_regs |= gpr_c;
                    clobber_fp_regs |= fpr_c;
                    let in_val = self.eval_expr(in_expr);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    let (slot_addr, width) = if is_fp {
                        let slot = self.b.alloc_synthetic_struct(16, 16);
                        self.record_scope_slot(slot);
                        let a = self.local_addr_tracked(slot);
                        let z = self.b.imm(0);
                        self.b.store(a, z, StoreKind::I64);
                        let hi = self.b.binop_imm(BinOp::Add, a, 8);
                        self.b.store(hi, z, StoreKind::I64);
                        self.store_irval_to_addr(a, in_val, in_expr.ty, false);
                        (a, 16u8)
                    } else {
                        let slot = self.b.alloc_synthetic_local();
                        self.record_scope_slot(slot);
                        let a = self.local_addr_tracked(slot);
                        let z = self.b.imm(0);
                        self.b.store(a, z, StoreKind::I64);
                        self.store_irval_to_addr(a, in_val, in_expr.ty, false);
                        let sz = self.types().size_of(*oty);
                        let w = match sz {
                            1 => 1,
                            2 => 2,
                            4 => 4,
                            _ => 8,
                        };
                        (a, w)
                    };
                    args.push(slot_addr);
                    c5_ops.push(AsmOperand {
                        constraint,
                        is_output: true,
                        is_rw: true,
                        width,
                        seg: AsmSeg::None,
                        static_arg: false,
                        value: false,
                        volatile_object: false,
                        early_clobber: !*late,
                        fp_limit,
                    });
                    if let Some(p) = out_place {
                        post_writes.push((slot_addr, p, *oty));
                    }
                }
            }
        }

        let full_template = if pre_template.is_empty() && post_template.is_empty() {
            template.as_bytes().to_vec()
        } else {
            let mut s = pre_template;
            s.push_str(template);
            if !post_template.is_empty() {
                if !s.is_empty() && !s.ends_with('\n') {
                    s.push('\n');
                }
                s.push_str(&post_template);
            }
            s.into_bytes()
        };
        let is_basic = c5_ops.is_empty() && labels.is_empty();
        let block = AsmBlock {
            template: full_template,
            operands: c5_ops,
            clobber_regs,
            clobber_fp_regs,
            clobber_memory,
            basic: is_basic,
            volatile: volatile || !labels.is_empty() || is_basic,
        };

        if labels.is_empty() {
            let _ = self.b.inline_asm(alloc::boxed::Box::new(block), args);
            if noreturn {
                let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
                return IrVal::Void;
            }
            for (slot_addr, place, oty) in post_writes {
                let (dst, packed) = self.eval_lvalue_addr_impl(place, true);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(dst, IrVal::Addr(slot_addr), oty, packed);
            }
            IrVal::Void
        } else {
            let fall_bb = self.b.new_block();
            let merge_bb = self.b.new_block();
            let mut label_bbs: Vec<BlockId> = Vec::with_capacity(labels.len());
            let mut targets: Vec<BlockId> = Vec::with_capacity(1 + labels.len());
            targets.push(fall_bb);
            for _ in labels {
                let bb = self.b.new_block();
                label_bbs.push(bb);
                targets.push(bb);
            }
            self.b
                .asm_goto(alloc::boxed::Box::new(block), args, targets);

            let mut any_reaches_merge = false;
            self.b.switch_to(fall_bb);
            self.terminated = false;
            if noreturn {
                let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
            } else {
                for (slot_addr, place, oty) in post_writes {
                    let (dst, packed) = self.eval_lvalue_addr_impl(place, true);
                    if self.terminated {
                        break;
                    }
                    self.store_irval_to_addr(dst, IrVal::Addr(slot_addr), oty, packed);
                }
                if !self.terminated {
                    self.b.jmp(merge_bb);
                    any_reaches_merge = true;
                }
            }

            for (lbl_blk, bb) in labels.iter().zip(label_bbs) {
                self.b.switch_to(bb);
                self.terminated = false;
                let _ = self.eval_block(lbl_blk);
                if !self.terminated {
                    self.b.jmp(merge_bb);
                    any_reaches_merge = true;
                }
            }

            self.b.switch_to(merge_bb);
            if any_reaches_merge {
                self.terminated = false;
            } else {
                self.b.unreachable();
                self.terminated = true;
            }
            IrVal::Void
        }
    }
}

pub(super) fn is_place_expr(expr: &HirExpr) -> bool {
    matches!(
        expr.kind,
        HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::Unary {
                op: UnaryOp::Deref,
                ..
            }
            | HirExprKind::Field { .. }
            | HirExprKind::UnionField { .. }
            | HirExprKind::Index { .. }
    )
}

fn const_bool_expr(expr: &HirExpr) -> Option<bool> {
    match &expr.kind {
        HirExprKind::BoolLit(b) => Some(*b),
        HirExprKind::Unary {
            op: UnaryOp::Not,
            expr: inner,
        } if expr.ty == TY_BOOL => const_bool_expr(inner).map(|b| !b),
        HirExprKind::Block {
            label_id: None,
            block: blk,
        } if blk.stmts.is_empty() => blk.tail.as_deref().and_then(const_bool_expr),
        HirExprKind::Binary {
            op: BinOpKind::LogAnd,
            lhs,
            rhs,
        } => match const_bool_expr(lhs) {
            Some(false) => Some(false),
            Some(true) => const_bool_expr(rhs),
            None => None,
        },
        HirExprKind::Binary {
            op: BinOpKind::LogOr,
            lhs,
            rhs,
        } => match const_bool_expr(lhs) {
            Some(true) => Some(true),
            Some(false) => const_bool_expr(rhs),
            None => None,
        },
        _ => None,
    }
}

fn invert_cmp_op(op: BinOpKind) -> Option<BinOpKind> {
    match op {
        BinOpKind::Eq => Some(BinOpKind::Ne),
        BinOpKind::Ne => Some(BinOpKind::Eq),
        BinOpKind::Lt => Some(BinOpKind::Ge),
        BinOpKind::Le => Some(BinOpKind::Gt),
        BinOpKind::Gt => Some(BinOpKind::Le),
        BinOpKind::Ge => Some(BinOpKind::Lt),
        _ => None,
    }
}

pub(super) fn collect_pat_local_ids(pat: &HirPat, out: &mut Vec<LocalId>) {
    match &pat.kind {
        HirPatKind::Binding { local, subpat, .. } => {
            out.push(*local);
            if let Some(sub) = subpat {
                collect_pat_local_ids(sub, out);
            }
        }
        HirPatKind::Deref(inner) => collect_pat_local_ids(inner, out),
        HirPatKind::EnumVariant { fields, .. } | HirPatKind::Struct { fields } => {
            for (_, p) in fields {
                collect_pat_local_ids(p, out);
            }
        }
        HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
            for (_, p) in elems {
                collect_pat_local_ids(p, out);
            }
        }
        HirPatKind::Slice {
            prefix,
            rest_binding,
            suffix,
            ..
        } => {
            for p in prefix {
                collect_pat_local_ids(p, out);
            }
            if let Some(rl) = *rest_binding {
                out.push(rl);
            }
            for p in suffix {
                collect_pat_local_ids(p, out);
            }
        }
        HirPatKind::Or(alts) => {
            if let Some(first) = alts.first() {
                collect_pat_local_ids(first, out);
            }
        }
        _ => {}
    }
}

fn expr_assigns_addr_of(expr: &HirExpr) -> bool {
    match &expr.kind {
        HirExprKind::Assign { rhs, .. } | HirExprKind::CompoundAssign { rhs, .. } => {
            expr_contains_addr_of(rhs)
        }
        HirExprKind::PtrWrite { val, .. } => expr_contains_addr_of(val),
        _ => false,
    }
}

fn expr_contains_addr_of(expr: &HirExpr) -> bool {
    match &expr.kind {
        HirExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            ..
        } => true,
        HirExprKind::Cast { expr: inner } | HirExprKind::Transmute(inner) => {
            expr_contains_addr_of(inner)
        }
        HirExprKind::StructInit { fields } | HirExprKind::EnumInit { fields, .. } => {
            fields.iter().any(|(_, e)| expr_contains_addr_of(e))
        }
        HirExprKind::TupleInit(es) | HirExprKind::ArrayInit(es) => {
            es.iter().any(expr_contains_addr_of)
        }
        HirExprKind::If {
            then_blk,
            else_expr,
            ..
        } => {
            then_blk.tail.as_deref().is_some_and(expr_contains_addr_of)
                || else_expr.as_deref().is_some_and(expr_contains_addr_of)
        }
        HirExprKind::Block { block, .. } => {
            block.tail.as_deref().is_some_and(expr_contains_addr_of)
        }
        _ => false,
    }
}

fn struct_has_no_padding(types: &TypeTable, fields: &[StructFieldInfo], size: u64) -> bool {
    fields.iter().map(|f| types.size_of(f.ty)).sum::<u64>() == size
}

fn is_all_zero_expr(expr: &HirExpr, types: &TypeTable) -> bool {
    match &expr.kind {
        HirExprKind::Unit => true,
        HirExprKind::IntLit(0) | HirExprKind::BoolLit(false) | HirExprKind::CharLit(0) => true,
        HirExprKind::Cast { expr: inner } => {
            matches!(
                types.get(expr.ty),
                TypeKind::Int(_) | TypeKind::Ptr { .. } | TypeKind::Bool | TypeKind::Char
            ) && is_all_zero_expr(inner, types)
        }
        HirExprKind::StructInit { fields } => {
            fields.iter().all(|(_, e)| is_all_zero_expr(e, types))
        }
        HirExprKind::TupleInit(es) | HirExprKind::ArrayInit(es) => {
            es.iter().all(|e| is_all_zero_expr(e, types))
        }
        HirExprKind::ArrayRepeat { value, .. } => is_all_zero_expr(value, types),
        _ => false,
    }
}
