//! Per-function Rust HIR -> SSA lowering onto `badc`'s `SsaBuilder`.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{ArgAgg, ArgPlacement, CallConv, plan_param_regs_aggs};
use crate::c5::ir::{
    ArgWidths, AsmBlock, BinOp, BlockId, FpCastKind, FpMask, FunctionSsa, InstSrc, LoadKind,
    StoreKind, ValueId,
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

pub(super) struct ControlTarget {
    break_bb: BlockId,
    continue_bb: Option<BlockId>,
    result_slot: Option<(i64, TypeId)>,
}

pub(super) struct FnIrGen<'a, 'b> {
    pub(super) m: &'a mut ModuleIrGen<'b>,
    pub(super) f: &'a HirFn,
    pub(super) b: SsaBuilder,
    pub(super) local_slots: Vec<i64>,
    pub(super) ret_out_slot: Option<i64>,
    pub(super) ret_abi: RustReturnAbi,
    pub(super) ret_ty: TypeId,
    pub(super) targets: BTreeMap<u32, ControlTarget>,
    pub(super) terminated: bool,
    pub(super) eq_stack: Vec<TypeId>,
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
        HirExprKind::NakedAsm(s) => Some(s.as_str()),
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
        let mut template = String::new();
        if m.target.is_x86_64() {
            template.push_str(".intel_syntax noprefix\n");
        }
        template.push_str(asm_text);
        let _ = b.inline_asm(
            alloc::boxed::Box::new(AsmBlock {
                template: template.into_bytes(),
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
    for loc in &f.locals {
        if m.hir.types.is_zero_sized(loc.ty) {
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
        if m.hir.types.is_aggregate(pty) {
            let dst = b.local_addr(slot);
            let sz = m.hir.types.size_of(pty) as i64;
            let al = m.hir.types.align_of(pty).max(1) as u32;
            if sz > 0 {
                b.mcpy(dst, val, sz, al);
            }
        } else {
            b.store_local(slot, val, abi.params[aidx].store);
        }
    }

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

    let mut ir = FnIrGen {
        m,
        f,
        b,
        local_slots,
        ret_out_slot,
        ret_abi: abi.ret_abi,
        ret_ty: f.ret,
        targets: BTreeMap::new(),
        terminated: false,
        eq_stack: Vec::new(),
    };

    ir.set_src(f.span);
    let body_val = ir.eval_block(&f.body);
    if !ir.terminated {
        ir.emit_return(body_val, f.ret);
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
        if span.start == 0 && span.end == 0 {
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

    pub(super) fn alloc_temp_slot(&mut self, ty: TypeId) -> i64 {
        if self.types().is_zero_sized(ty) {
            return 0;
        }
        let sz = self.types().size_of(ty).max(1) as i64;
        let al = self.types().align_of(ty).max(1) as i64;
        if self.types().is_aggregate(ty) {
            self.b.alloc_synthetic_struct(sz, al)
        } else {
            self.b.alloc_synthetic_local()
        }
    }

    pub(super) fn alloc_temp_addr(&mut self, ty: TypeId) -> ValueId {
        let slot = self.alloc_temp_slot(ty);
        if slot == 0 {
            self.b.imm(0)
        } else {
            self.b.local_addr(slot)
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
            IrVal::Void => self.b.imm(0),
        }
    }

    pub(super) fn materialize_fresh_temp_addr(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        if self.types().is_zero_sized(ty) {
            return self.b.imm(0);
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

    pub(super) fn emit_return(&mut self, val: IrVal, ty: TypeId) {
        if self.terminated {
            return;
        }
        if self.types().is_zero_sized(self.ret_ty) {
            self.b.return_none();
            self.terminated = true;
            return;
        }
        match &self.ret_abi {
            RustReturnAbi::Scalar => {
                let s = self.as_scalar(val, ty);
                self.b.return_(s);
            }
            RustReturnAbi::OutPtr => {
                let out_slot = self.ret_out_slot.expect("out ptr slot");
                let dst = self.b.load_local(out_slot, LoadKind::I64);
                let src = self.materialize_addr(val, self.ret_ty);
                let sz = self.types().size_of(self.ret_ty) as i64;
                let al = self.types().align_of(self.ret_ty).max(1) as u32;
                self.b.mcpy(dst, src, sz, al);
                self.b.return_(dst);
            }
            RustReturnAbi::Regs(_) | RustReturnAbi::Indirect(_) => {
                let addr = self.materialize_addr(val, self.ret_ty);
                self.b.return_(addr);
            }
        }
        self.terminated = true;
    }

    pub(super) fn emit_trap_with_msg(&mut self, msg: &str) {
        if self.terminated {
            return;
        }
        let mut text = String::from("panicked: ");
        text.push_str(msg);
        text.push('\n');
        self.emit_write_stderr_bytes(text.as_bytes());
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

    pub(super) fn eval_block(&mut self, blk: &HirBlock) -> IrVal {
        for st in &blk.stmts {
            if self.terminated {
                return IrVal::Void;
            }
            match st {
                HirStmt::Let { pat, init, span } => {
                    self.set_src(*span);
                    if let Some(ie) = init {
                        if self.types().is_unsized(ie.ty)
                            && let HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: ptr_inner,
                            } = &ie.kind
                            && self.types().is_fat_ptr(ptr_inner.ty)
                        {
                            let fv = self.eval_expr(ptr_inner);
                            if self.terminated {
                                return IrVal::Void;
                            }
                            let faddr = self.materialize_addr(fv, ptr_inner.ty);
                            self.emit_pat_with_addr(
                                IrVal::Addr(faddr),
                                Some(faddr),
                                ie.ty,
                                pat,
                                None,
                            );
                        } else if is_place_expr(ie) {
                            let (paddr, packed) = self.eval_lvalue_addr(ie);
                            if self.terminated {
                                return IrVal::Void;
                            }
                            let v = self.load_irval_from_addr(paddr, ie.ty, packed);
                            self.emit_pat_with_addr(v, Some(paddr), ie.ty, pat, None);
                        } else {
                            let v = self.eval_expr(ie);
                            if self.terminated {
                                return IrVal::Void;
                            }
                            self.emit_pat(v, ie.ty, pat, None);
                        }
                    }
                }
                HirStmt::Expr { expr, span } => {
                    self.set_src(*span);
                    let _ = self.eval_expr(expr);
                }
            }
        }
        if self.terminated {
            return IrVal::Void;
        }
        if let Some(tail) = &blk.tail {
            self.eval_expr(tail)
        } else {
            IrVal::Void
        }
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
                let off = self.m.alloc_const_blob(bytes, *align, relocs);
                (self.b.imm_data(off), false)
            }
            HirExprKind::Local(lid) => {
                let slot = self.local_slots[lid.0 as usize];
                if slot == 0 {
                    (self.b.imm(0), false)
                } else {
                    (self.b.local_addr(slot), false)
                }
            }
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
                let (baddr, bpacked) = self.eval_lvalue_addr_impl(base, mutable);
                let addr = if *offset == 0 {
                    baddr
                } else {
                    self.b.binop_imm(BinOp::Add, baddr, *offset as i64)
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
        if self.terminated {
            return IrVal::Void;
        }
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
            HirExprKind::Local(lid) => {
                let slot = self.local_slots[lid.0 as usize];
                self.load_irval_from_slot(slot, ty)
            }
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
                    self.targets.insert(
                        lid,
                        ControlTarget {
                            break_bb: merge_bb,
                            continue_bb: None,
                            result_slot: rslot,
                        },
                    );
                    let v = self.eval_block(block);
                    if !self.terminated {
                        if let Some((rs, rt)) = rslot {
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
            } => {
                let cv = self.eval_expr(cond);
                if self.terminated {
                    return IrVal::Void;
                }
                let cond_s = self.as_scalar(cv, TY_BOOL);
                let bb_then = self.b.new_block();
                let bb_else = self.b.new_block();
                let bb_merge = self.b.new_block();
                let has_val = !self.types().is_zero_sized(ty);
                let rslot = if has_val { self.alloc_temp_slot(ty) } else { 0 };

                self.b.branch_nonzero(cond_s, bb_then, bb_else);

                self.b.switch_to(bb_then);
                self.terminated = false;
                let tv = self.eval_block(then_blk);
                let then_term = self.terminated;
                if !then_term {
                    if has_val {
                        self.store_irval_to_slot(rslot, tv, ty);
                    }
                    self.b.jmp(bb_merge);
                }

                self.b.switch_to(bb_else);
                self.terminated = false;
                if let Some(ee) = else_expr {
                    let ev = self.eval_expr(ee);
                    if !self.terminated {
                        if has_val {
                            self.store_irval_to_slot(rslot, ev, ty);
                        }
                        self.b.jmp(bb_merge);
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
                    if has_val {
                        self.load_irval_from_slot(rslot, ty)
                    } else {
                        IrVal::Void
                    }
                }
            }
            HirExprKind::Match { scrutinee, arms } => self.eval_match(scrutinee, arms, ty),
            HirExprKind::Loop { label_id, body } => {
                let bb_head = self.b.new_block();
                let bb_exit = self.b.new_block();
                let rslot = if !self.types().is_zero_sized(ty) {
                    Some((self.alloc_temp_slot(ty), ty))
                } else {
                    None
                };
                self.targets.insert(
                    *label_id,
                    ControlTarget {
                        break_bb: bb_exit,
                        continue_bb: Some(bb_head),
                        result_slot: rslot,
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
                    .map(|t| (t.break_bb, t.result_slot));
                if let Some((break_bb, rslot)) = target_info {
                    if let Some(ve) = value {
                        let v = self.eval_expr(ve);
                        if !self.terminated
                            && let Some((rs, rt)) = rslot
                        {
                            self.store_irval_to_slot(rs, v, rt);
                        }
                    }
                    if !self.terminated {
                        self.b.jmp(break_bb);
                        self.terminated = true;
                    }
                }
                IrVal::Void
            }
            HirExprKind::Continue { label_id } => {
                if let Some(cont_bb) = self.targets.get(label_id).and_then(|t| t.continue_bb) {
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
                    let rty = self.ret_ty;
                    self.emit_return(v, rty);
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
                    let v = self.eval_expr(inner);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    if ty == TY_BOOL {
                        let s = self.as_scalar(v, TY_BOOL);
                        IrVal::Scalar(self.b.binop_imm(BinOp::Xor, s, 1))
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
                UnaryOp::AddrOf | UnaryOp::AddrOfMut => {
                    if self.types().is_fat_ptr(ty)
                        && let Some((data_ptr, meta)) = self.eval_fat_place_ptr(inner)
                    {
                        let dst = self.alloc_temp_addr(ty);
                        self.b.store(dst, data_ptr, StoreKind::I64);
                        let maddr = self.b.binop_imm(BinOp::Add, dst, 8);
                        self.b.store(maddr, meta, StoreKind::I64);
                        return IrVal::Addr(dst);
                    }
                    let (addr, _) = if *op == UnaryOp::AddrOf {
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
                )
            }
            HirExprKind::CallExtern { callee, args } => {
                let ef = self.m.hir.extern_fns[callee.0 as usize].clone();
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
                // Use `TY_USIZE` for the 8-byte `data_ptr` receiver ABI slot.
                full_params.push(TY_USIZE);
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
                )
            }
            HirExprKind::StructInit { fields } => {
                if self.types().is_zero_sized(ty) {
                    for (_, fe) in fields {
                        let _ = self.eval_expr(fe);
                    }
                    return IrVal::Void;
                }
                let (st_fields, size, align, packed) = match self.types().get(ty).clone() {
                    TypeKind::Struct(s) => (
                        s.fields,
                        s.size as i64,
                        s.align.max(1) as u32,
                        s.repr.packed.is_some(),
                    ),
                    _ => return IrVal::Void,
                };
                let addr = self.alloc_temp_addr(ty);
                self.b.mzero(addr, size, align);
                for (fidx, fe) in fields {
                    let fv = self.eval_expr(fe);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    let fi = &st_fields[*fidx];
                    let faddr = if fi.offset == 0 {
                        addr
                    } else {
                        self.b.binop_imm(BinOp::Add, addr, fi.offset as i64)
                    };
                    self.store_irval_to_addr(faddr, fv, fi.ty, packed);
                }
                IrVal::Addr(addr)
            }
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
            } => {
                let (has_payload, tag_ty, payload_off, vfields, size, align) =
                    match self.types().get(ty).clone() {
                        TypeKind::Enum(e) => (
                            e.has_payload,
                            e.tag_ty,
                            e.payload_offset,
                            e.variants[*variant_idx].fields.clone(),
                            e.size as i64,
                            e.align.max(1) as u32,
                        ),
                        _ => return IrVal::Void,
                    };
                if !has_payload {
                    return IrVal::Scalar(self.b.imm(*discriminant as i64));
                }
                let addr = self.alloc_temp_addr(ty);
                self.b.mzero(addr, size, align);
                let tag_v = self.b.imm(*discriminant as i64);
                let tag_sk = store_kind_for(self.types(), tag_ty);
                self.b.store(addr, tag_v, tag_sk);
                for (fidx, fe) in fields {
                    let fv = self.eval_expr(fe);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    let fi = &vfields[*fidx];
                    let off = (payload_off + fi.offset) as i64;
                    let faddr = if off == 0 {
                        addr
                    } else {
                        self.b.binop_imm(BinOp::Add, addr, off)
                    };
                    self.store_irval_to_addr(faddr, fv, fi.ty, false);
                }
                IrVal::Addr(addr)
            }
            HirExprKind::TupleInit(elems) => {
                if self.types().is_zero_sized(ty) {
                    for e in elems {
                        let _ = self.eval_expr(e);
                    }
                    return IrVal::Void;
                }
                let (offsets, etys, size, align) = match self.types().get(ty).clone() {
                    TypeKind::Tuple(t) => {
                        (t.offsets, t.elems, t.size as i64, t.align.max(1) as u32)
                    }
                    _ => return IrVal::Void,
                };
                let addr = self.alloc_temp_addr(ty);
                self.b.mzero(addr, size, align);
                for (i, e) in elems.iter().enumerate() {
                    let ev = self.eval_expr(e);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    let off = offsets[i] as i64;
                    let eaddr = if off == 0 {
                        addr
                    } else {
                        self.b.binop_imm(BinOp::Add, addr, off)
                    };
                    self.store_irval_to_addr(eaddr, ev, etys[i], false);
                }
                IrVal::Addr(addr)
            }
            HirExprKind::ArrayInit(elems) => {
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
                let addr = self.alloc_temp_addr(ty);
                for (i, e) in elems.iter().enumerate() {
                    let ev = self.eval_expr(e);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    let off = (i as i64) * esz;
                    let eaddr = if off == 0 {
                        addr
                    } else {
                        self.b.binop_imm(BinOp::Add, addr, off)
                    };
                    self.store_irval_to_addr(eaddr, ev, elem_ty, false);
                }
                IrVal::Addr(addr)
            }
            HirExprKind::ArrayRepeat { value, len } => {
                let elem_ty = value.ty;
                let vv = self.eval_expr(value);
                if self.terminated || self.types().is_zero_sized(ty) {
                    return IrVal::Void;
                }
                let addr = self.alloc_temp_addr(ty);
                let esz = self.types().size_of(elem_ty) as i64;
                if *len <= 8 {
                    for i in 0..(*len as i64) {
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
                    let c = self.b.binop_imm(BinOp::Ult, i, *len as i64);
                    self.b.branch_nonzero(c, bb_b, bb_d);
                    self.b.switch_to(bb_b);
                    let off = self.b.binop_imm(BinOp::Mul, i, esz);
                    let dst = self.b.binop(BinOp::Add, addr, off);
                    let elem_v = self.load_irval_from_slot(val_slot, elem_ty);
                    self.store_irval_to_addr(dst, elem_v, elem_ty, false);
                    let next = self.b.binop_imm(BinOp::Add, i, 1);
                    self.b.store_local(idx_slot, next, StoreKind::I64);
                    self.b.jmp(bb_h);
                    self.b.switch_to(bb_d);
                }
                IrVal::Addr(addr)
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
                    self.b.binop_imm(BinOp::Add, baddr, *offset as i64)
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
            HirExprKind::DropBoxDyn(fat) => {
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

                // Free heap memory if vtable word 1 (`size`) > 0.
                let sz_slot = self.b.binop_imm(BinOp::Add, vtable_ptr, 8);
                let sz = self.b.load(sz_slot, LoadKind::I64);
                let bb_free = self.b.new_block();
                let bb_done = self.b.new_block();
                self.b.branch_nonzero(sz, bb_free, bb_done);
                self.b.switch_to(bb_free);
                let free_b = self.m.ensure_c_binding("free");
                let fc = self
                    .b
                    .call_ext(free_b, vec![data_ptr], FpMask::EMPTY, false);
                let mut fw = ArgWidths::default();
                fw.set(0, 8);
                self.b.set_call_arg_widths(fc, fw);
                self.b.jmp(bb_done);
                self.b.switch_to(bb_done);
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
            HirExprKind::NakedAsm(asm_text) => {
                let _ = self.b.inline_asm(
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
                IrVal::Void
            }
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
                if let Some(fstr) = fmt {
                    self.emit_write_stderr_bytes(b"panicked: ");
                    self.emit_format_print(true, true, fstr, args);
                    if self.terminated {
                        return IrVal::Void;
                    }
                } else {
                    self.emit_write_stderr_bytes(b"panicked\n");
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
                let ok = if *is_ne {
                    self.b.binop_imm(BinOp::Xor, eq, 1)
                } else {
                    eq
                };
                let bb_ok = self.b.new_block();
                let bb_fail = self.b.new_block();
                self.b.expect(Some(true));
                self.b.branch_nonzero(ok, bb_ok, bb_fail);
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
                self.b.binop_imm(BinOp::Xor, eq, 1)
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
                let new_data = if *offset == 0 {
                    data
                } else {
                    self.b.binop_imm(BinOp::Add, data, *offset as i64)
                };
                Some((new_data, meta))
            }
            _ => None,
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
