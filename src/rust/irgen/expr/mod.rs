//! Per-function Rust HIR -> SSA lowering onto `badc`'s `SsaBuilder`.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::hash::HashSet;

use crate::badc_codegen::ir::{
    ArgWidths, AsmBlock, AsmConstraint, AsmOperand, AsmSeg, AtomicRmwOp, BinOp, BlockId,
    FpCastKind, FpMask, FunctionSsa, InstSrc, LoadKind, MemOrder, OwnedParam, StoreKind, ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::{ArgAgg, ArgPlacement, plan_param_regs_aggs};

use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::abi::RustReturnAbi;
use super::call::CallTarget;
use super::int128::*;
use super::{ModuleIrGen, compute_abi_sig, load_kind_for, store_kind_for};

mod ops;
mod variant;
pub(super) use ops::collect_pat_local_ids;
use ops::*;
use variant::FieldValue;
pub(super) use variant::{Test, switch_key};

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
    /// That of `result_memory`.
    result_slot: Option<i64>,
    pub(super) ret_abi: RustReturnAbi,
    pub(super) ret_ty: TypeId,
    pub(super) targets: BTreeMap<u32, ControlTarget>,
    pub(super) terminated: bool,
    pub(super) overflow_checks: bool,
    pub(super) scopes: Vec<Vec<i64>>,
    /// The slots in the open scopes.
    open: HashSet<i64>,
    /// Those whose storage ends nowhere yet.
    endless: Vec<i64>,
    /// The place of the current expression.
    pub(super) span: Span,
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
        HirExprKind::NakedAsm(na) => Some(na.template.as_str()),
        HirExprKind::Block { block, .. } => extract_naked_asm_block(block),
        _ => None,
    }
}

pub(crate) fn lower_fn(m: &mut ModuleIrGen<'_>, f: &HirFn) -> FunctionSsa {
    let ent_pc = m.fn_ent_pcs[&f.id];
    let abi = m.fn_abis[&f.id].clone();

    if let Some(asm_text) = extract_naked_asm_block(&f.body) {
        let mut b = SsaBuilder::new(ent_pc, abi.params.len(), false);
        b.set_name(f.symbol());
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
    b.set_locals(0);
    b.set_name(f.symbol());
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
        b.set_result_param();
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
                // The caller gives its memory away, which `owned_params` uses in place.
                b.add_owned_param(OwnedParam {
                    base: slot,
                    cells: (sz + 7) / 8,
                    cell: 2 + aidx as i64,
                    align: if al < 8 { al as u8 } else { 0 },
                });
                b.mcpy(dst, val, sz, al);
            }
        } else {
            b.store_local(slot, val, abi.params[aidx].store);
        }
    }

    if m.debug_info {
        let mut variables = Vec::new();
        for (loc, &slot) in f.locals.iter().zip(&local_slots) {
            let LocalName::Source(name) = &loc.name else {
                continue;
            };
            if slot == 0 || m.hir.types.is_zero_sized(loc.ty) {
                continue;
            }
            let ot = m.dwarf.object_type(&m.hir.types, loc.ty);
            let name = names::written(name);
            let mut v = ot.variable(ent_pc, name, slot, loc.is_param);
            if let Some((file, at)) = m.place(loc.span) {
                (v.decl_file, v.decl_line) = (file, at.line);
            }
            variables.push(v);
        }
        m.variables.append(&mut variables);
    }

    let mut async_self_ptr = None;
    let mut async_poll_bbs: Vec<BlockId> = Vec::new();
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

    let overflow_checks = m.hir.overflow_checked.contains(&f.id);
    let mut ir = FnIrGen {
        m,
        f,
        b,
        local_slots,
        async_self_ptr,
        async_poll_bbs,
        ret_out_slot,
        result_slot: None,
        ret_abi: abi.ret_abi,
        ret_ty: f.ret,
        targets: BTreeMap::new(),
        terminated: false,
        overflow_checks,
        scopes: vec![Vec::new()],
        open: HashSet::default(),
        endless: Vec::new(),
        span: f.span,
    };

    ir.set_src(f.span);
    if let Some((bb_start, bb_poison)) = async_start_and_poison {
        ir.b.switch_to(bb_poison);
        ir.fail(Check::AsyncResumed, &[]);
        ir.terminated = false;
        ir.b.switch_to(bb_start);
        if let Some(meta) = &f.async_meta {
            ir.emit_cancel(None, &meta.unresumed);
        }
    }
    ir.return_block(&f.body);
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
        if span.start == 0 && span.end == 0 {
            return;
        }
        self.span = span;
        if !self.m.debug_info {
            return;
        }
        if let Some((file, at)) = self.m.place(span) {
            self.b.set_src(InstSrc {
                line: at.line,
                col: at.col,
                file,
                offset: span.start,
            });
        }
    }

    /// Opens a scope: a block for its variables, or a statement for the values that its
    /// expressions pass on.
    pub(super) fn open_scope(&mut self) {
        self.scopes.push(Vec::new());
    }

    /// Closes the innermost scope, which ends the storage of its slots.
    pub(super) fn close_scope(&mut self) {
        let slots = self.take_scope();
        self.end_slots(&slots);
    }

    /// Closes the innermost scope, whose slots end at several places.
    pub(super) fn take_scope(&mut self) -> Vec<i64> {
        let slots = self.scopes.pop().unwrap_or_default();
        slots.iter().for_each(|slot| {
            self.open.remove(slot);
        });
        slots
    }

    pub(super) fn end_slots(&mut self, slots: &[i64]) {
        slots.iter().for_each(|&slot| self.end_storage(slot));
    }

    /// Notes that what is in `slot` is not used any more. Slots share memory where this is
    /// known.
    pub(super) fn end_storage(&mut self, slot: i64) {
        if !self.terminated {
            let _ = self.b.lifetime_end(slot);
        }
    }

    /// Ends the storage of the scopes that a jump to one with `depth` open scopes leaves.
    fn leave_scopes(&mut self, depth: usize) {
        for at in (depth..self.scopes.len()).rev() {
            for i in 0..self.scopes[at].len() {
                self.end_storage(self.scopes[at][i]);
            }
        }
    }

    /// Ends the storage where the function returns or does not go on. Nothing follows, so this
    /// only matters for slots that would end nowhere else.
    fn leave_function(&mut self) {
        for slot in core::mem::take(&mut self.endless) {
            self.end_storage(slot);
        }
    }

    /// Ends code behind which nothing runs.
    pub(super) fn end_code(&mut self) {
        self.leave_function();
        self.b.unreachable();
        self.terminated = true;
    }

    /// Ends code that is not reached.
    pub(super) fn trap(&mut self) {
        let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.end_code();
    }

    /// Makes the innermost scope that of `slot`, unless an open one is already.
    pub(super) fn record_scope_slot(&mut self, slot: i64) {
        if slot < 0
            && self.open.insert(slot)
            && let Some(scope) = self.scopes.last_mut()
        {
            scope.push(slot);
            self.endless.push(slot);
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

    /// The slot of a variable, or 0 without storage.
    fn slot_of(&self, id: LocalId) -> i64 {
        let slot = self.local_slots[id.0 as usize];
        let lives = || self.f.locals[id.0 as usize].is_param || self.open.contains(&slot);
        debug_assert!(slot == 0 || lives(), "a variable is used after its scope");
        slot
    }

    /// The slot of the variable whose value `e` moves out of it.
    pub(super) fn moved_slot(&self, e: &HirExpr) -> Option<i64> {
        let HirExprKind::Move(place) = &e.kind else {
            return None;
        };
        let HirExprKind::Local(id) = place.kind else {
            return None;
        };
        let is_in_frame = self.async_local_offset(id).is_none();
        is_in_frame.then(|| self.slot_of(id)).filter(|&s| s < 0)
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
        let slot = self.slot_of(lid);
        if slot == 0 {
            let al = self
                .types()
                .align_of(self.f.locals[lid.0 as usize].ty)
                .max(1) as i64;
            self.b.imm(al)
        } else {
            self.b.local_addr(slot)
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
            self.load_irval_from_slot(self.slot_of(lid), ty)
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
            self.store_irval_to_slot(self.local_slots[lid.0 as usize], val, ty);
        }
    }

    pub(super) fn emit_async_pending_return(&mut self) {
        if self.terminated {
            return;
        }
        let Some(meta) = self.f.async_meta.as_ref() else {
            return;
        };
        let pending = meta.pending_variant_idx as usize;
        let dst = self.result_memory();
        let value = self.make_variant(meta.poll_enum_ty, pending, &[], dst);
        self.emit_return(value);
    }

    /// Without a context, the coroutine is being dropped: that drops the future that it waits
    /// for, runs `drops`, and is the end of the coroutine.
    fn emit_cancel(&mut self, awaited: Option<(ValueId, FnId)>, drops: &HirBlock) {
        let (Some(meta), Some(state)) = (self.f.async_meta.as_ref(), self.async_self_ptr) else {
            return;
        };
        let context = meta.cx_local;
        let ty = self.f.locals[context.0 as usize].ty;
        let context = self.load_local_val(context, ty);
        let context = self.as_scalar(context, ty);
        let (bb_drop, bb_resume) = (self.b.new_block(), self.b.new_block());
        self.b.branch_zero(context, bb_drop, bb_resume);
        self.b.switch_to(bb_drop);
        if let Some((future, drop_fn)) = awaited {
            self.emit_drop_at(future, drop_fn);
        }
        let _ = self.eval_block(drops);
        if !self.terminated {
            let done = self.b.imm(u32::MAX as i64);
            self.b.store(state, done, StoreKind::I32);
            self.emit_async_pending_return();
        }
        self.terminated = false;
        self.b.switch_to(bb_resume);
    }

    /// Calls the function `drop_fn` for the value at `address`.
    fn emit_drop_at(&mut self, address: ValueId, drop_fn: FnId) {
        let pc = self.m.fn_ent_pcs[&drop_fn];
        let abi = self.m.fn_abis[&drop_fn].clone();
        let params = &self.m.hir.fns[drop_fn.0 as usize].params;
        let params: Vec<TypeId> = params.iter().map(|&(_, t)| t).collect();
        let _ = self.emit_call_with_first_ptr(
            CallTarget::Direct(pc),
            &abi,
            &params,
            Some(address),
            &[],
            TY_UNIT,
            false,
            CallConv::Target,
            None,
        );
    }

    /// Makes the innermost scope that of the variables of `pat`, unless they are declared.
    pub(super) fn record_names(&mut self, pat: &HirPat) {
        let mut locals = Vec::new();
        collect_pat_local_ids(pat, &mut locals);
        for id in locals {
            self.record_scope_slot(self.local_slots[id.0 as usize]);
        }
    }

    pub(super) fn agg_dst_addr(&mut self, dst: AggDst) -> ValueId {
        match dst {
            AggDst::FreshSlot(s) => self.b.local_addr(s),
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

    /// A slot for a value of the type, or 0 if that has no size.
    pub(super) fn alloc_slot(&mut self, ty: TypeId) -> i64 {
        if self.types().is_zero_sized(ty) {
            return 0;
        }
        if !self.types().is_aggregate(ty) {
            return self.b.alloc_synthetic_local();
        }
        let size = self.types().size_of(ty) as i64;
        let align = self.types().align_of(ty).max(1) as i64;
        self.b.alloc_synthetic_struct(size, align)
    }

    /// A slot for a value that the statement or the block of the innermost scope passes on.
    pub(super) fn alloc_temp_slot(&mut self, ty: TypeId) -> i64 {
        let slot = self.alloc_slot(ty);
        if self.types().is_aggregate(ty) {
            self.record_scope_slot(slot);
        }
        slot
    }

    /// Memory for a value of the type, if such values are in memory.
    fn memory_for(&mut self, ty: TypeId) -> Option<AggDst> {
        let in_memory = self.types().is_aggregate(ty) && !self.types().is_zero_sized(ty);
        in_memory.then(|| AggDst::FreshSlot(self.alloc_temp_slot(ty)))
    }

    pub(super) fn alloc_temp_addr(&mut self, ty: TypeId) -> ValueId {
        let slot = self.alloc_temp_slot(ty);
        if slot == 0 {
            self.b.imm(self.types().align_of(ty).max(1) as i64)
        } else {
            self.b.local_addr(slot)
        }
    }

    /// Evaluates an operand. With `keep` its value is in memory of its own: an operand that is
    /// evaluated later may change a place, and a function what it gets by address.
    pub(super) fn eval_operand(&mut self, e: &HirExpr, keep: bool) -> IrVal {
        let val = self.eval_expr(e);
        let is_shared = matches!(val, IrVal::Addr(_)) && e.source(self.types()) != Source::Own;
        if keep && !self.terminated && is_shared {
            IrVal::Addr(self.materialize_fresh_temp_addr(val, e.ty))
        } else {
            val
        }
    }

    pub(super) fn materialize_addr(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        match val {
            IrVal::Addr(a) => a,
            IrVal::Scalar(v) => {
                let slot = self.alloc_temp_slot(ty);
                let sk = store_kind_for(self.types(), ty);
                self.b.store_local(slot, v, sk);
                self.b.local_addr(slot)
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
        self.b.local_addr(slot)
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
            IrVal::Addr(self.b.local_addr(slot))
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

    fn emit_return(&mut self, val: IrVal) {
        if self.terminated {
            return;
        }
        if self.types().is_zero_sized(self.ret_ty) {
            self.leave_function();
            self.b.return_none();
            self.terminated = true;
            return;
        }
        match &self.ret_abi {
            RustReturnAbi::Scalar => {
                let abi_ret = self.types().unwrap_transparent_abi(self.ret_ty);
                let s = self.as_scalar(val, abi_ret);
                self.leave_function();
                self.b.return_(s);
            }
            RustReturnAbi::OutPtr => {
                let out_slot = self.ret_out_slot.expect("out ptr slot");
                let dst = self.b.load_local(out_slot, LoadKind::I64);
                let src = self.materialize_addr(val, self.ret_ty);
                let sz = self.types().size_of(self.ret_ty) as i64;
                let al = self.types().align_of(self.ret_ty).max(1) as u32;
                self.b.mcpy(dst, src, sz, al);
                self.leave_function();
                self.b.return_(dst);
            }
            RustReturnAbi::Regs(_) | RustReturnAbi::Indirect(_) => {
                let addr = self.materialize_addr(val, self.ret_ty);
                self.leave_function();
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
            let info_addr = self.b.local_addr(info_slot);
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
        self.trap();
    }

    /// Reports the failure `check`, which `args` describe, if `bad` is nonzero.
    pub(super) fn trap_if(&mut self, bad: ValueId, check: Check, args: &[ValueId]) {
        self.trap_if_with(bad, |ir| ir.fail(check, args));
    }

    fn trap_if_with(&mut self, bad: ValueId, trap: impl FnOnce(&mut Self)) {
        let (bb_fail, bb_ok) = (self.b.new_block(), self.b.new_block());
        self.b.expect(Some(false));
        self.b.branch_nonzero(bad, bb_fail, bb_ok);
        self.b.switch_to(bb_fail);
        trap(self);
        self.terminated = false;
        self.b.switch_to(bb_ok);
    }

    /// Calls the function of `core::panicking` for the failure.
    pub(super) fn fail(&mut self, check: Check, args: &[ValueId]) {
        let Some(pc) = self.m.hir.checks.get(&check).map(|f| self.m.fn_ent_pcs[f]) else {
            self.emit_trap_with_msg(check.function().1);
            return;
        };
        let mut args = args.to_vec();
        args.push(self.caller_location());
        let n = args.len();
        let conv = CallConv::Target;
        self.b.call(pc, args, n, false, FpMask::EMPTY, conv);
        self.end_code();
    }

    /// The value of `HirExprKind::CallerLocation` at the current expression.
    fn caller_location(&mut self) -> ValueId {
        if self.m.hir.tracked.contains(&self.f.id)
            && let Some(&(local, _)) = self.f.params.last()
        {
            let addr = self.local_addr_of(local);
            return self.b.load(addr, LoadKind::I64);
        }
        let off = self.m.location(self.span);
        self.b.imm_data(off)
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
        self.trap();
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
                self.record_names(pat);
                let Some(init) = init else {
                    return;
                };
                self.open_scope();
                match self.memory_of(pat).filter(|_| !init.is_place()) {
                    Some(dst) => {
                        self.eval_expr_into(init, Some(dst));
                    }
                    None => self.match_pat(init, pat, None),
                }
                self.close_scope();
            }
            HirStmt::LetElse(l) => {
                self.set_src(l.span);
                let (bb_else, bb_next) = (self.b.new_block(), self.b.new_block());
                self.record_names(&l.pat);
                self.open_scope();
                self.match_pat(&l.init, &l.pat, Some(bb_else));
                if self.terminated {
                    return self.close_scope();
                }
                self.leave_scopes(self.scopes.len() - 1);
                self.b.jmp(bb_next);
                self.b.switch_to(bb_else);
                self.close_scope();
                let _ = self.eval_block(&l.otherwise);
                if !self.terminated {
                    self.trap();
                }
                self.terminated = false;
                self.b.switch_to(bb_next);
            }
            HirStmt::Expr { expr, span } => {
                self.set_src(*span);
                self.open_scope();
                let _ = self.eval_expr(expr);
                self.close_scope();
            }
        }
    }

    /// The memory of the variable that takes a whole value as `pat`.
    fn memory_of(&self, pat: &HirPat) -> Option<AggDst> {
        let HirPatKind::Binding {
            local,
            by_ref: false,
            subpat: None,
        } = &pat.kind
        else {
            return None;
        };
        if !self.types().is_aggregate(pat.ty) || self.types().is_zero_sized(pat.ty) {
            return None;
        }
        Some(match self.async_local_offset(*local) {
            Some(offset) => AggDst::AsyncStateOffset(offset as i64),
            None => AggDst::FreshSlot(self.slot_of(*local)),
        })
    }

    /// Evaluates `init` and matches it with `pat`; `fail` is for values that do not match.
    pub(super) fn match_pat(&mut self, init: &HirExpr, pat: &HirPat, fail: Option<BlockId>) {
        if self.types().is_unsized(init.ty)
            && let HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: ptr,
            } = &init.kind
            && self.types().is_fat_ptr(ptr.ty)
        {
            let fv = self.eval_expr(ptr);
            if self.terminated {
                return;
            }
            let faddr = self.materialize_addr(fv, ptr.ty);
            self.emit_pat_with_addr(IrVal::Addr(faddr), Some(faddr), init.ty, pat, fail);
        } else if init.is_place() {
            let (paddr, packed) = self.eval_lvalue_addr(init);
            if self.terminated {
                return;
            }
            let v = self.load_irval_from_addr(paddr, init.ty, packed);
            self.emit_pat_with_addr(v, Some(paddr), init.ty, pat, fail);
        } else {
            let v = self.eval_expr(init);
            if self.terminated {
                return;
            }
            self.emit_pat(v, init.ty, pat, fail);
        }
    }

    /// The value of the condition `e`, which contains a pattern.
    fn eval_condition(&mut self, e: &HirExpr) -> IrVal {
        let slot = self.b.alloc_synthetic_local();
        let (bb_true, bb_false) = (self.b.new_block(), self.b.new_block());
        let bb_done = self.b.new_block();
        self.emit_branch_cond(e, bb_true, bb_false);
        for (bb, value) in [(bb_true, 1), (bb_false, 0)] {
            self.b.switch_to(bb);
            let value = self.b.imm(value);
            self.b.store_local(slot, value, StoreKind::I8);
            self.b.jmp(bb_done);
        }
        self.terminated = false;
        self.b.switch_to(bb_done);
        IrVal::Scalar(self.b.load_local(slot, LoadKind::U8))
    }

    pub(super) fn eval_block(&mut self, blk: &HirBlock) -> IrVal {
        self.eval_block_into(blk, None)
    }

    pub(super) fn eval_block_into(&mut self, blk: &HirBlock, dst: Option<AggDst>) -> IrVal {
        // The value leaves the storage of the block.
        let dst = dst.or_else(|| {
            let is_own = blk.source(self.types()) == Source::Own;
            let tail = blk.tail.as_ref().filter(|_| is_own)?;
            self.memory_for(tail.ty)
        });
        self.open_scope();
        blk.stmts.iter().for_each(|s| self.eval_stmt(s));
        let value = match &blk.tail {
            Some(e) => self.eval_expr_into(e, dst),
            None => IrVal::Void,
        };
        self.close_scope();
        value
    }

    /// Evaluates a value, into `dst` if it needs memory, and then the statements after it.
    fn eval_then(&mut self, t: &HirThen, dst: Option<AggDst>) -> IrVal {
        let value = self.eval_expr_into(&t.value, dst);
        let _ = self.eval_block(&t.last);
        match self.terminated {
            true => IrVal::Void,
            false => value,
        }
    }

    /// Evaluates the block and returns its value from the function.
    fn return_block(&mut self, blk: &HirBlock) {
        self.open_scope();
        blk.stmts.iter().for_each(|s| self.eval_stmt(s));
        self.return_value(blk.tail.as_deref());
        self.close_scope();
    }

    /// Evaluates `e` and returns its value from the function.
    fn return_value(&mut self, e: Option<&HirExpr>) {
        if let Some(HirExpr {
            kind:
                HirExprKind::Block {
                    label_id: None,
                    block,
                },
            ..
        }) = e
        {
            return self.return_block(block);
        }
        let value = match (&self.f.async_meta, e) {
            (Some(meta), _) => self.eval_ready(meta, e),
            (None, Some(e)) => {
                let dst = self.result_memory();
                self.eval_expr_into(e, dst)
            }
            (None, None) => IrVal::Void,
        };
        self.emit_return(value);
    }

    /// The memory in which the function builds its result, if it returns that in memory. All
    /// returns use the same, which `result_in_place` puts where the caller wants it.
    fn result_memory(&mut self) -> Option<AggDst> {
        if !matches!(
            self.ret_abi,
            RustReturnAbi::OutPtr | RustReturnAbi::Indirect(_)
        ) {
            return None;
        }
        let slot = self.result_slot.unwrap_or_else(|| {
            let slot = self.alloc_slot(self.ret_ty);
            self.endless.push(slot);
            slot
        });
        self.result_slot = Some(slot);
        Some(AggDst::FreshSlot(slot))
    }

    /// The value `Poll::Ready(e)`, which ends the coroutine.
    fn eval_ready(&mut self, meta: &HirAsyncMeta, e: Option<&HirExpr>) -> IrVal {
        let ready = meta.ready_variant_idx as usize;
        // An address is of no use after waiting.
        let waits = |e: &HirExpr| e.any(&mut |e| matches!(e.kind, HirExprKind::Await(_)));
        let output = match e {
            Some(e) if !waits(e) => FieldValue::Of(e),
            Some(e) => FieldValue::Is(self.eval_expr(e)),
            None => FieldValue::Is(IrVal::Void),
        };
        if self.terminated {
            return IrVal::Void;
        }
        let dst = self.result_memory();
        let value = self.make_variant(meta.poll_enum_ty, ready, &[(0, output)], dst);
        if !self.terminated
            && let Some(state) = self.async_self_ptr
        {
            let done = self.b.imm(u32::MAX as i64);
            self.b.store(state, done, StoreKind::I32);
        }
        value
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
            HirExprKind::ConstBytes(cb)
                if !mutable && !self.types().has_interior_mutability(expr.ty) =>
            {
                let HirConstBytes {
                    bytes,
                    align,
                    relocs,
                } = cb.as_ref();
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
                if g.is_extern() {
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
            HirExprKind::Field { base, field_idx } => {
                let base_pack = self.types().packed_align(base.ty);
                let offset = self.types().field_offset(base.ty, *field_idx);
                if base_pack != Some(1)
                    && offset != 0
                    && self.types().unsized_tail_is_dyn(expr.ty)
                    && let Some((data, _meta)) = self.eval_fat_place_ptr(expr)
                {
                    return (data, base_pack.is_some());
                }
                let (baddr, bpacked) = self.eval_lvalue_addr_impl(base, mutable);
                let addr = self.after(baddr, offset);
                (addr, base_pack.is_some() || bpacked)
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
                    self.trap_if(oob, Check::Bounds, &[idx, lv]);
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
        // What the expression does with the values of its operands belongs to its own place.
        let outer = self.span;
        self.set_src(expr.span);
        let value = self.eval_expr_kind(expr, dst);
        if self.span != outer {
            self.set_src(outer);
        }
        value
    }

    fn eval_expr_kind(&mut self, expr: &HirExpr, dst: Option<AggDst>) -> IrVal {
        let eff_dst = dst
            .filter(|_| !self.types().is_zero_sized(expr.ty) && self.types().is_aggregate(expr.ty));
        if let Some(d) = eff_dst {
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
                HirExprKind::Match(m) => {
                    return self.eval_match_into(&m.scrutinee, &m.arms, ty, Some(d));
                }
                HirExprKind::StructInit { fields } => {
                    return self.eval_struct_init(fields, ty, Some(d));
                }
                HirExprKind::TupleInit(elems) => {
                    return self.eval_tuple_init(elems, ty, Some(d));
                }
                HirExprKind::UnionInit(value) => {
                    return self.eval_union_init(value, ty, Some(d));
                }
                HirExprKind::Then(t) => return self.eval_then(t, Some(d)),
                HirExprKind::EnumInit(ei) => {
                    return self.eval_enum_init(ei, ty, Some(d));
                }
                HirExprKind::ArrayInit(elems) => {
                    return self.eval_array_init(elems, ty, Some(d));
                }
                HirExprKind::ArrayRepeat { value, len } => {
                    return self.eval_array_repeat(value, *len, ty, Some(d));
                }
                HirExprKind::CallDirect { callee, args } => {
                    if let AggDst::FreshSlot(slot) = d {
                        let pc = self.m.entry_of(*callee);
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
                        if crate::badc_codegen::ir::returns_twice_fn_name(&ef.link_name) {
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
                HirExprKind::CallIndirect(ci) => {
                    let HirCallIndirect { callee, args } = ci.as_ref();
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
                            fp.call.is_variadic,
                            CallConv::Target,
                            Some(slot),
                        );
                    }
                }
                HirExprKind::DynMethodCall(dmc) => {
                    let HirDynMethodCall {
                        receiver,
                        slot: vslot,
                        args,
                        self_param_ty,
                        param_tys,
                        ret_ty,
                    } = dmc.as_ref();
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
            if let Some(slot) = self.moved_slot(expr) {
                self.end_storage(slot);
            }
            return IrVal::Addr(dst_addr);
        }
        self.eval_expr_default(expr)
    }

    fn eval_expr_default(&mut self, expr: &HirExpr) -> IrVal {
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
            HirExprKind::ConstBytes(cb) => {
                let HirConstBytes {
                    bytes,
                    align,
                    relocs,
                } = cb.as_ref();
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
            HirExprKind::CallerLocation => IrVal::Scalar(self.caller_location()),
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
            HirExprKind::Match(m) => self.eval_match_into(&m.scrutinee, &m.arms, ty, None),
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
                        self.leave_scopes(scope_depth);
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
                    self.leave_scopes(scope_depth);
                    self.b.jmp(cont_bb);
                    self.terminated = true;
                }
                IrVal::Void
            }
            HirExprKind::Return { value } => {
                self.return_value(value.as_deref());
                IrVal::Void
            }
            HirExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Neg => {
                    // A negated literal is a single value.
                    let checked =
                        self.overflow_checks && !matches!(inner.kind, HirExprKind::IntLit(_));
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
                        if checked {
                            let lo_zero = self.b.binop_imm(BinOp::Eq, lo, 0);
                            let hi_min = self.b.binop_imm(BinOp::Eq, hi, i64::MIN);
                            let min = self.b.binop(BinOp::And, lo_zero, hi_min);
                            self.trap_if(min, Check::NegOverflow, &[]);
                        }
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
                        if checked && let Some(kind) = self.types().int_kind(ty) {
                            let min = self.b.binop_imm(BinOp::Eq, s, kind.min_val() as i64);
                            self.trap_if(min, Check::NegOverflow, &[]);
                        }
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
                let rv = self.eval_operand(rhs, lhs.may_write());
                if self.terminated {
                    return IrVal::Void;
                }
                let (laddr, packed) = self.eval_lvalue_addr(lhs);
                self.store_irval_to_addr(laddr, rv, lhs.ty, packed);
                IrVal::Void
            }
            HirExprKind::CompoundAssign { op, lhs, rhs } => {
                // Both operands have primitive types: the value comes before the place.
                let rv = self.eval_operand(rhs, lhs.may_write());
                if self.terminated {
                    return IrVal::Void;
                }
                let (laddr, packed) = self.eval_lvalue_addr(lhs);
                if self.terminated {
                    return IrVal::Void;
                }
                let cur = self.load_irval_from_addr(laddr, lhs.ty, packed);
                let res = self.eval_binary_values(*op, cur, lhs.ty, rv, rhs.ty, lhs.ty);
                self.store_irval_to_addr(laddr, res, lhs.ty, packed);
                IrVal::Void
            }
            HirExprKind::Cast { expr: inner } => self.eval_cast(inner, ty),
            HirExprKind::CallDirect { callee, args } => {
                let pc = self.m.entry_of(*callee);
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
                if self.m.target == crate::badc_codegen::target::Target::WindowsAarch64 {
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
                        self.end_code();
                        return IrVal::Void;
                    }
                }
                if crate::badc_codegen::ir::returns_twice_fn_name(&ef.link_name) {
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
            HirExprKind::CallIndirect(ci) => {
                let HirCallIndirect { callee, args } = ci.as_ref();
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
                    fp.call.is_variadic,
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
            HirExprKind::DynMethodCall(dmc) => {
                let HirDynMethodCall {
                    receiver,
                    slot,
                    args,
                    self_param_ty,
                    param_tys,
                    ret_ty,
                } = dmc.as_ref();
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
            HirExprKind::UnionInit(value) => self.eval_union_init(value, ty, None),
            HirExprKind::EnumInit(ei) => self.eval_enum_init(ei, ty, None),
            HirExprKind::TupleInit(elems) => self.eval_tuple_init(elems, ty, None),
            HirExprKind::ArrayInit(elems) => self.eval_array_init(elems, ty, None),
            HirExprKind::ArrayRepeat { value, len } => {
                self.eval_array_repeat(value, *len, ty, None)
            }
            HirExprKind::Field { base, field_idx } => {
                let (baddr, bpacked) = self.eval_lvalue_addr(base);
                let addr = self.after(baddr, self.types().field_offset(base.ty, *field_idx));
                let is_packed = self.types().packed_align(base.ty).is_some();
                self.load_irval_from_addr(addr, ty, is_packed || bpacked)
            }
            HirExprKind::UnionField { base, .. } => {
                let (baddr, bpacked) = self.eval_lvalue_addr(base);
                let is_packed = self.types().packed_align(base.ty).is_some();
                self.load_irval_from_addr(baddr, ty, is_packed || bpacked)
            }
            HirExprKind::Index { .. } => {
                let (addr, packed) = self.eval_lvalue_addr(expr);
                self.load_irval_from_addr(addr, ty, packed)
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
            HirExprKind::AtomicOp(ao) => {
                let HirAtomicOpExpr {
                    op,
                    order,
                    ptr,
                    val,
                    val2,
                    elem_ty,
                } = ao.as_ref();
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
            HirExprKind::Discriminant(ptr) => {
                let v = self.eval_expr(ptr);
                if self.terminated {
                    return IrVal::Void;
                }
                let enum_ty = self.types().deref_inner(ptr.ty).unwrap_or(ptr.ty);
                let addr = self.as_scalar(v, ptr.ty);
                self.discriminant(IrVal::Addr(addr), Some(addr), enum_ty, ty)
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
            HirExprKind::BuiltinFloat { op, value } => self.eval_builtin_float(*op, value, ty),
            HirExprKind::NakedAsm(na) => {
                let _ = self.b.inline_asm(
                    alloc::boxed::Box::new(AsmBlock {
                        template: na.template.as_bytes().to_vec(),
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
            HirExprKind::InlineAsm(asm) => self.eval_inline_asm(
                &asm.template,
                &asm.operands,
                &asm.labels,
                asm.clobber_regs,
                asm.clobber_fp_regs,
                asm.clobber_memory,
                asm.volatile,
                asm.noreturn,
            ),
            HirExprKind::Panic(message) => {
                self.emit_trap_with_msg(message);
                IrVal::Void
            }
            HirExprKind::Let(_) => self.eval_condition(expr),
            HirExprKind::Scope(e) | HirExprKind::Extended(e) | HirExprKind::Move(e) => {
                self.eval_expr(e)
            }
            HirExprKind::Then(t) => {
                let dst = self.memory_for(ty);
                self.eval_then(t, dst)
            }
            HirExprKind::Await(aw) => {
                let HirAwait {
                    into_fut,
                    fut_ty,
                    poll_fn,
                    poll_dyn_slot,
                    poll_ret_ty,
                    await_idx,
                    cancel,
                } = aw.as_ref();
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
                self.emit_cancel(ap_drop_fn.map(|f| (await_ptr, f)), cancel);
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

                // The `Poll` of the future has the same variants as that of this coroutine.
                let ready = meta.ready_variant_idx as usize;
                let pending = meta.pending_variant_idx as usize;
                match self.test_variant(poll_res, None, *poll_ret_ty, pending) {
                    // A future that never ends.
                    Test::Always => {
                        self.emit_async_pending_return();
                        return IrVal::Void;
                    }
                    Test::Never => {}
                    Test::If(is_pending) => {
                        let (bb_pending, bb_ready) = (self.b.new_block(), self.b.new_block());
                        self.b.branch_nonzero(is_pending, bb_pending, bb_ready);
                        self.b.switch_to(bb_pending);
                        self.emit_async_pending_return();
                        self.terminated = false;
                        self.b.switch_to(bb_ready);
                    }
                }
                let (ready_val, ..) = self.variant_field(poll_res, None, *poll_ret_ty, ready, 0);

                let running_st = self.b.imm((n_awaits + 1) as i64);
                self.b.store(sp, running_st, StoreKind::I32);
                if let Some(drop_fn) = ap_drop_fn {
                    self.emit_drop_at(await_ptr, drop_fn);
                }
                ready_val
            }
        }
    }
}
