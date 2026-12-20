//! Lower a type-checked Hare [`HirUnit`] directly to a `badc` SSA [`Program`].

pub(crate) mod abi;
pub(crate) mod data;
mod dwarf;
mod expr;
mod stmt;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::Target;
use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{ArgAgg, ArgPlacement, CallConv, plan_param_regs_aggs};
use crate::c5::ir::{
    ArgWidths, BinOp as SsaBinOp, FpMask, FunctionSsa, LoadKind, StoreKind, ValueId,
};
use crate::c5::program::Program;

use super::ast::{BinOp, Variadism};
use super::error::{HareResult, Loc};
use super::hir::{FixedAbort, HirExpr, HirFunc, HirUnit, LocalId, ScopeId, SymKind};
use super::types::{SIZE_UNDEFINED, TyKind, TypeId, TypeStore};
use abi::{ParamAbi, ReturnAbi};
use data::DataBuilder;

/// Lower a checked Hare HIR unit into a `badc` [`Program`] populated with
/// `FunctionSsa` entries ready for the middle-end optimizer, native codegen,
/// JIT, or VM.
pub fn lower_unit(unit: &HirUnit, target: Target) -> HareResult<Program> {
    let mut db = DataBuilder::new(unit, target);
    let mut ssa_funcs = Vec::with_capacity(unit.funcs.len());
    for hf in &unit.funcs {
        let f = lower_function(&mut db, hf, target);
        ssa_funcs.push(f);
    }
    let mut errors = core::mem::take(&mut db.errors).into_iter();
    if let Some(mut first) = errors.next() {
        first.extra = errors.collect();
        return Err(first);
    }
    db.program.structs = core::mem::take(&mut db.dwarf.structs);
    db.program.enums = core::mem::take(&mut db.dwarf.enums);
    db.program.user_ssa_funcs = ssa_funcs;
    Ok(db.program)
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum LocalStorage {
    ZeroSized,
    /// Single-cell scalar local slot (negative frame slot offset).
    Scalar {
        slot: i64,
        ty: TypeId,
    },
    /// Multi-cell aggregate stack slot (most-negative frame slot offset).
    Aggregate {
        slot: i64,
        ty: TypeId,
    },
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum EvalVal {
    Void,
    Scalar(ValueId),
    /// Address of an aggregate value in memory (stack slot or global).
    Addr(ValueId),
}

pub(crate) struct ScopeLower {
    pub id: ScopeId,
    pub break_bb: Option<u32>,
    pub continue_bb: Option<u32>,
    pub yield_bb: Option<u32>,
    pub result_slot: Option<(i64, TypeId)>,
    pub defers: Vec<HirExpr>,
}

pub(crate) struct FuncLowerer<'a, 'b> {
    pub db: &'a mut DataBuilder<'b>,
    pub b: SsaBuilder,
    pub target: Target,
    pub ret_ty: TypeId,
    pub ret_abi: ReturnAbi,
    pub is_main: bool,
    pub locals: Vec<LocalStorage>,
    pub scopes: Vec<ScopeLower>,
    pub last_param_slot: Option<i64>,
    /// The location of the expression being lowered.
    pub loc: Loc,
}

fn configure_return_abi(
    b: &mut SsaBuilder,
    ts: &TypeStore,
    ret_ty: TypeId,
    ret_abi: &ReturnAbi,
    target: Target,
) {
    match ret_abi {
        ReturnAbi::Void | ReturnAbi::AggOutPtr { .. } => {
            b.set_ret_is_fp(false);
            b.set_ret_type_tag(crate::c5::compiler::types::void_ty(), target);
        }
        ReturnAbi::Scalar { is_fp, .. } => {
            b.set_ret_is_fp(*is_fp);
            b.set_ret_type_tag(abi::hare_c_type_tag(ts, ret_ty), target);
        }
        ReturnAbi::AggRegs(desc) => {
            let idx = b.intern_agg_desc(desc.clone());
            b.set_ret_agg(idx);
            b.set_ret_is_fp(false);
        }
        ReturnAbi::AggIndirect(desc) => {
            let idx = b.intern_agg_desc(desc.clone());
            b.set_ret_agg(idx);
            b.set_ret_is_fp(false);
            let slot = b.alloc_synthetic_local();
            b.set_indirect_result_slot(slot);
        }
    }
}

fn lower_incoming_params(
    b: &mut SsaBuilder,
    abi_params: &[(LocalId, TypeId, ParamAbi)],
    locals: &[LocalStorage],
    abi_row: Target,
    is_c_variadic: bool,
    hidden_outptr: bool,
) -> Option<i64> {
    let shift = usize::from(hidden_outptr);
    let total_abi_params = shift + abi_params.len();
    let ptr_width = abi_row.ptr_width_bytes() as u32;
    let ptr_load = if ptr_width == 4 {
        LoadKind::U32
    } else {
        LoadKind::I64
    };
    let mut param_aggs: Vec<Option<u32>> = vec![None; total_abi_params];
    let mut param_local_slots: Vec<i64> = vec![0; total_abi_params];
    let mut plan_aggs: Vec<Option<ArgAgg>> = vec![None; total_abi_params];
    let mut widths = ArgWidths::default();
    let mut extra_widths: Vec<u8> = Vec::new();
    let mut record_width = |idx: usize, w: u32| {
        if idx < 64 {
            widths.set(idx, w);
        } else {
            let pos = idx - 64;
            if extra_widths.len() <= pos {
                extra_widths.resize(pos + 1, 8);
            }
            extra_widths[pos] = w as u8;
        }
    };
    if hidden_outptr {
        record_width(0, ptr_width);
    }
    let int_only = is_c_variadic && abi_row.abi().variadic_int_only;

    for (i, &(lid, _pty, ref pabi)) in abi_params.iter().enumerate() {
        let abi_idx = shift + i;
        match pabi {
            ParamAbi::AggInRegs(desc) => {
                plan_aggs[abi_idx] = Some(ArgAgg::new(desc, abi_row.abi()));
                let idx = b.intern_agg_desc(desc.clone());
                param_aggs[abi_idx] = Some(idx);
                if let Some(LocalStorage::Aggregate { slot, .. }) = locals.get(lid.0 as usize) {
                    param_local_slots[abi_idx] = *slot;
                }
            }
            ParamAbi::Scalar { is_fp, width, .. } => {
                if *is_fp && !int_only {
                    b.mark_param_fp(abi_idx);
                }
                record_width(abi_idx, u32::from(*width));
            }
            ParamAbi::AggByRef { .. } => {
                record_width(abi_idx, ptr_width);
            }
            ParamAbi::ZeroSized => {}
        }
    }
    if param_aggs.iter().any(Option::is_some) {
        b.set_param_aggs(param_aggs, param_local_slots);
    }
    b.set_param_widths(widths);
    if !extra_widths.is_empty() {
        b.set_extra_param_widths(extra_widths);
    }

    let plan = plan_param_regs_aggs(
        total_abi_params,
        b.param_fp_mask(),
        abi_row.abi(),
        &plan_aggs,
        widths,
    );

    let mut incoming_refs: Vec<Option<ValueId>> = vec![None; abi_params.len()];
    if !is_c_variadic {
        let is_wasm = abi_row.is_wasm();
        for (i, &(_lid, _pty, ref pabi)) in abi_params.iter().enumerate() {
            let abi_idx = shift + i;
            match pabi {
                ParamAbi::Scalar {
                    load_kind,
                    is_fp,
                    is_f32,
                    ..
                } => {
                    if *is_fp {
                        if is_wasm
                            || matches!(plan.placements.get(abi_idx), Some(ArgPlacement::FpReg(_)))
                        {
                            let pr = b.param_ref(abi_idx as u32, *load_kind);
                            let pr = if *is_f32 { b.mark_f32(pr) } else { pr };
                            incoming_refs[i] = Some(pr);
                        }
                    } else if is_wasm
                        || matches!(plan.placements.get(abi_idx), Some(ArgPlacement::IntReg(_)))
                    {
                        let ref_kind = match *load_kind {
                            LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => *load_kind,
                            LoadKind::U32 if is_wasm => LoadKind::U32,
                            _ => LoadKind::I64,
                        };
                        incoming_refs[i] = Some(b.param_ref(abi_idx as u32, ref_kind));
                    }
                }
                ParamAbi::AggByRef { .. } => {
                    if is_wasm
                        || matches!(plan.placements.get(abi_idx), Some(ArgPlacement::IntReg(_)))
                    {
                        incoming_refs[i] = Some(b.param_ref(abi_idx as u32, ptr_load));
                    }
                }
                ParamAbi::AggInRegs(_) | ParamAbi::ZeroSized => {}
            }
        }
    }

    let mut last_param_slot = hidden_outptr.then_some(2);
    for (i, &(lid, _pty, ref pabi)) in abi_params.iter().enumerate() {
        let abi_idx = shift + i;
        let arg_slot = 2 + abi_idx as i64;
        last_param_slot = Some(arg_slot);
        let Some(&storage) = locals.get(lid.0 as usize) else {
            continue;
        };
        match (pabi, storage) {
            (
                ParamAbi::Scalar {
                    load_kind,
                    store_kind,
                    is_f32,
                    ..
                },
                LocalStorage::Scalar { slot, .. },
            ) => {
                let v = match incoming_refs[i] {
                    Some(pr) => pr,
                    None => {
                        let loaded = b.load_local(arg_slot, *load_kind);
                        if *is_f32 { b.mark_f32(loaded) } else { loaded }
                    }
                };
                b.store_local(slot, v, *store_kind);
            }
            (ParamAbi::AggByRef { size, align }, LocalStorage::Aggregate { slot, .. }) => {
                let src_ptr = match incoming_refs[i] {
                    Some(pr) => pr,
                    None => b.load_local(arg_slot, ptr_load),
                };
                let dst = b.local_addr(slot);
                b.mcpy(dst, src_ptr, *size, *align);
            }
            _ => {}
        }
    }
    last_param_slot
}

fn lower_function(db: &mut DataBuilder<'_>, hf: &HirFunc, target: Target) -> FunctionSsa {
    let sym = &db.unit.symbols[hf.sym.0 as usize];
    let finfo = db.funcs[&hf.sym];
    let fn_ty = match sym.kind {
        SymKind::Func { ty, .. } => ty,
        _ => unreachable!(),
    };
    let sig = match &db.unit.types.get(db.unit.types.dealias(fn_ty)).kind {
        TyKind::Func(s) => s.clone(),
        _ => unreachable!(),
    };
    let is_c_variadic = sig.variadism == Variadism::C;
    let abi_row = target.abi_row(CallConv::Target);
    let win_arm64_var = is_c_variadic && abi_row.abi().win_arm64_variadic();
    let ret_ty = sig.result;
    let ret_abi = abi::classify_return_abi(&db.unit.types, target, ret_ty);

    let mut abi_params: Vec<(LocalId, TypeId, ParamAbi)> = Vec::new();
    for (&lid, pinfo) in hf.params.iter().zip(&sig.params) {
        let pabi =
            abi::classify_param_abi_variadic(&db.unit.types, target, pinfo.ty, win_arm64_var);
        if !matches!(pabi, ParamAbi::ZeroSized) {
            abi_params.push((lid, pinfo.ty, pabi));
        }
    }

    let hidden_outptr = matches!(ret_abi, ReturnAbi::AggOutPtr { .. });
    let total_abi_params = usize::from(hidden_outptr) + abi_params.len();

    let mut b = SsaBuilder::new(finfo.ent_pc, total_abi_params, is_c_variadic);
    b.set_name(sym.link_name.clone());
    b.set_end_pc(finfo.ent_pc + 1);
    b.set_conv(CallConv::Target);
    if hf.body.loc.line > 0 {
        b.set_src(crate::c5::ir::InstSrc {
            line: hf.body.loc.line,
            col: 0,
            file: hf.body.loc.file as u32,
            offset: 0,
        });
    }
    configure_return_abi(&mut b, &db.unit.types, ret_ty, &ret_abi, target);

    let mut locals = Vec::with_capacity(hf.locals.len());
    for lv in &hf.locals {
        if abi::is_zero_sized(&db.unit.types, lv.ty) {
            locals.push(LocalStorage::ZeroSized);
        } else if abi::is_aggregate(&db.unit.types, lv.ty) {
            let sz = db.unit.types.size_of(lv.ty) as i64;
            let al = db.unit.types.align_of(lv.ty).max(1) as u32;
            let slot = b.alloc_synthetic_struct(sz, i64::from(al));
            locals.push(LocalStorage::Aggregate { slot, ty: lv.ty });
        } else {
            let slot = b.alloc_synthetic_local();
            locals.push(LocalStorage::Scalar { slot, ty: lv.ty });
        }
    }

    let last_param_slot = lower_incoming_params(
        &mut b,
        &abi_params,
        &locals,
        abi_row,
        is_c_variadic,
        hidden_outptr,
    );
    db.dwarf.record_fn_variables(
        &db.unit.types,
        hf,
        finfo.ent_pc,
        &locals,
        &mut db.program.variables,
    );

    let is_main = db.unit.main_sym == Some(hf.sym);
    let mut fl = FuncLowerer {
        db,
        b,
        target,
        ret_ty,
        ret_abi,
        is_main,
        locals,
        scopes: Vec::new(),
        last_param_slot,
        loc: hf.body.loc,
    };

    fl.scopes.push(ScopeLower {
        id: ScopeId(u32::MAX),
        break_bb: None,
        continue_bb: None,
        yield_bb: None,
        result_slot: None,
        defers: Vec::new(),
    });

    let body_val = fl.lower_expr(&hf.body);
    if fl.b.is_block_open() {
        fl.emit_return_val(body_val);
    }
    fl.scopes.pop();
    fl.b.close_dead_blocks();
    fl.b.place_region_members();
    fl.b.finish()
}

impl<'a, 'b> FuncLowerer<'a, 'b> {
    pub(crate) fn set_loc(&mut self, loc: Loc) {
        self.loc = loc;
        if loc.line > 0 {
            self.b.set_src(crate::c5::ir::InstSrc {
                line: loc.line,
                col: 0,
                file: loc.file as u32,
                offset: 0,
            });
        }
    }

    pub(crate) fn ts(&self) -> &TypeStore {
        self.db.types()
    }

    /// Reports a decision the checker should have made or rejected.
    pub(crate) fn internal_error(&mut self, message: impl Into<String>) {
        self.db.internal_error(self.loc, message);
    }

    pub(crate) fn alloc_temp_for(&mut self, ty: TypeId) -> Option<i64> {
        if abi::is_zero_sized(self.ts(), ty) {
            return None;
        }
        if abi::is_aggregate(self.ts(), ty) {
            let sz = self.ts().size_of(ty) as i64;
            let al = self.ts().align_of(ty).max(1) as i64;
            Some(self.b.alloc_synthetic_struct(sz, al))
        } else {
            Some(self.b.alloc_synthetic_local())
        }
    }

    /// True if `expr` accesses a field or element inside a `@packed` struct,
    /// where the address may have alignment 1 rather than the field's natural alignment.
    pub(crate) fn is_packed_access(&self, expr: &HirExpr) -> bool {
        use super::hir::HirExprKind;
        match &expr.kind {
            HirExprKind::Field {
                obj,
                offset,
                auto_deref,
            } => {
                let mut container_ty = self.ts().dealias(obj.ty);
                if *auto_deref
                    && let TyKind::Pointer { referent, .. } = self.ts().get(container_ty).kind
                {
                    container_ty = self.ts().dealias(referent);
                }
                if matches!(
                    self.ts().get(container_ty).kind,
                    TyKind::Struct { packed: true, .. }
                ) {
                    return true;
                }
                let fal = self.ts().align_of(expr.ty).max(1);
                if *offset % fal != 0 || self.ts().align_of(container_ty).max(1) < fal {
                    return true;
                }
                !*auto_deref && self.is_packed_access(obj)
            }
            HirExprKind::TupleIndex {
                obj,
                offset,
                auto_deref,
            } => {
                let mut container_ty = self.ts().dealias(obj.ty);
                if *auto_deref
                    && let TyKind::Pointer { referent, .. } = self.ts().get(container_ty).kind
                {
                    container_ty = self.ts().dealias(referent);
                }
                let fal = self.ts().align_of(expr.ty).max(1);
                if *offset % fal != 0 || self.ts().align_of(container_ty).max(1) < fal {
                    return true;
                }
                !*auto_deref && self.is_packed_access(obj)
            }
            HirExprKind::Index { obj, .. } => {
                let obj_d = self.ts().dealias(obj.ty);
                matches!(self.ts().get(obj_d).kind, TyKind::Array { .. })
                    && self.is_packed_access(obj)
            }
            _ => false,
        }
    }

    pub(crate) fn write_val_to_addr(&mut self, dst: ValueId, val: EvalVal, ty: TypeId) {
        self.write_val_to_addr_aligned(dst, val, ty, 0);
    }

    pub(crate) fn write_val_to_addr_aligned(
        &mut self,
        dst: ValueId,
        val: EvalVal,
        ty: TypeId,
        align: u8,
    ) {
        if abi::is_zero_sized(self.ts(), ty) {
            return;
        }
        if abi::is_aggregate(self.ts(), ty) {
            let sz = self.ts().size_of(ty) as i64;
            let al = if align == 1 {
                1
            } else {
                self.ts().align_of(ty).max(1) as u32
            };
            match val {
                EvalVal::Addr(src) => {
                    if sz > 0 {
                        self.b.mcpy(dst, src, sz, al);
                    }
                }
                EvalVal::Void => {
                    if sz > 0 {
                        self.b.mzero(dst, sz, al);
                    }
                }
                EvalVal::Scalar(v) => {
                    let sk = abi::store_kind(self.ts(), ty);
                    self.b.store_at(dst, v, sk, false, align);
                }
            }
        } else if let EvalVal::Scalar(v) = val {
            let sk = abi::store_kind(self.ts(), ty);
            self.b.store_at(dst, v, sk, false, align);
        }
    }

    pub(crate) fn read_val_from_addr(&mut self, addr: ValueId, ty: TypeId) -> EvalVal {
        self.read_val_from_addr_aligned(addr, ty, 0)
    }

    pub(crate) fn read_val_from_addr_aligned(
        &mut self,
        addr: ValueId,
        ty: TypeId,
        align: u8,
    ) -> EvalVal {
        if abi::is_zero_sized(self.ts(), ty) {
            return EvalVal::Void;
        }
        if abi::is_aggregate(self.ts(), ty) {
            // An unaligned aggregate field inside a `@packed` struct is copied
            // with `align = 1` into a naturally aligned temporary so downstream
            // aggregate consumers never issue naturally aligned loads against it.
            let nat_al = self.ts().align_of(ty).max(1);
            if align == 1 && nat_al > 1 {
                let sz = self.ts().size_of(ty) as i64;
                let tmp = self.b.alloc_synthetic_struct(sz, nat_al as i64);
                let dst = self.b.local_addr(tmp);
                if sz > 0 {
                    self.b.mcpy(dst, addr, sz, 1);
                }
                return EvalVal::Addr(dst);
            }
            EvalVal::Addr(addr)
        } else {
            let lk = abi::load_kind(self.ts(), ty);
            let v = self.b.load_at(addr, lk, false, align);
            let v = if abi::is_f32(self.ts(), ty) {
                self.b.mark_f32(v)
            } else {
                v
            };
            EvalVal::Scalar(v)
        }
    }

    pub(crate) fn store_val_to_slot(&mut self, slot: i64, val: EvalVal, ty: TypeId) {
        if abi::is_zero_sized(self.ts(), ty) {
            return;
        }
        if abi::is_aggregate(self.ts(), ty) {
            let dst = self.b.local_addr(slot);
            self.write_val_to_addr(dst, val, ty);
        } else if let EvalVal::Scalar(v) = val {
            let sk = abi::store_kind(self.ts(), ty);
            self.b.store_local(slot, v, sk);
        }
    }

    pub(crate) fn load_val_from_slot(&mut self, slot: i64, ty: TypeId) -> EvalVal {
        if abi::is_zero_sized(self.ts(), ty) {
            return EvalVal::Void;
        }
        if abi::is_aggregate(self.ts(), ty) {
            EvalVal::Addr(self.b.local_addr(slot))
        } else {
            let lk = abi::load_kind(self.ts(), ty);
            let v = self.b.load_local(slot, lk);
            let v = if abi::is_f32(self.ts(), ty) {
                self.b.mark_f32(v)
            } else {
                v
            };
            EvalVal::Scalar(v)
        }
    }

    pub(crate) fn materialize_addr(&mut self, val: EvalVal, ty: TypeId) -> ValueId {
        match val {
            EvalVal::Addr(a) => a,
            EvalVal::Scalar(v) => {
                let slot = self.b.alloc_synthetic_local();
                let sk = abi::store_kind(self.ts(), ty);
                self.b.store_local(slot, v, sk);
                self.b.local_addr(slot)
            }
            EvalVal::Void => self.b.imm(0),
        }
    }

    pub(crate) fn as_scalar(&mut self, val: EvalVal) -> ValueId {
        match val {
            EvalVal::Scalar(v) => v,
            EvalVal::Addr(a) => a,
            EvalVal::Void => self.b.imm(0),
        }
    }

    pub(crate) fn ptr_size(&self) -> i64 {
        self.ts().ptr_size() as i64
    }

    pub(crate) fn ptr_load_kind(&self) -> LoadKind {
        abi::ptr_load_kind(self.ts())
    }

    pub(crate) fn ptr_store_kind(&self) -> StoreKind {
        abi::ptr_store_kind(self.ts())
    }

    /// Normalize a scalar value to the exact bit width / signedness of `ty` (wrapping).
    pub(crate) fn normalize_scalar(&mut self, v: ValueId, ty: TypeId) -> ValueId {
        let d = self.ts().enum_storage(ty);
        match self.ts().get(d).kind {
            super::types::TyKind::Prim(super::ast::PrimType::Bool) => {
                let lo = self.b.binop_imm(SsaBinOp::And, v, 0xFF);
                let z = self.b.imm(0);
                self.b.binop(SsaBinOp::Ne, lo, z)
            }
            super::types::TyKind::Prim(super::ast::PrimType::I8) => self.b.extend(v, LoadKind::I8),
            super::types::TyKind::Prim(super::ast::PrimType::I16) => {
                self.b.extend(v, LoadKind::I16)
            }
            super::types::TyKind::Prim(super::ast::PrimType::I32 | super::ast::PrimType::Int) => {
                self.b.extend(v, LoadKind::I32)
            }
            super::types::TyKind::Prim(super::ast::PrimType::U8) => {
                self.b.binop_imm(SsaBinOp::And, v, 0xFF)
            }
            super::types::TyKind::Prim(super::ast::PrimType::U16) => {
                self.b.binop_imm(SsaBinOp::And, v, 0xFFFF)
            }
            super::types::TyKind::Prim(
                super::ast::PrimType::U32 | super::ast::PrimType::Uint | super::ast::PrimType::Rune,
            ) => self.b.binop_imm(SsaBinOp::And, v, 0xFFFF_FFFF),
            super::types::TyKind::Prim(
                super::ast::PrimType::Size
                | super::ast::PrimType::Uintptr
                | super::ast::PrimType::Null,
            )
            | super::types::TyKind::Pointer { .. }
            | super::types::TyKind::Func(_)
                if self.ts().ptr_size() == 4 =>
            {
                self.b.binop_imm(SsaBinOp::And, v, 0xFFFF_FFFF)
            }
            _ => v,
        }
    }

    /// Run defers from innermost scope down to (and including) `stop_idx`.
    pub(crate) fn run_defers_down_to(&mut self, stop_idx: usize) {
        let top = self.scopes.len();
        for i in (stop_idx..top).rev() {
            let defers = self.scopes[i].defers.clone();
            for d in defers.into_iter().rev() {
                if !self.b.is_block_open() {
                    break;
                }
                let _ = self.lower_expr(&d);
            }
        }
    }

    pub(crate) fn emit_return_val(&mut self, val: EvalVal) {
        let saved = match (&self.ret_abi, val) {
            (ReturnAbi::Void, _) => None,
            (ReturnAbi::Scalar { .. }, EvalVal::Scalar(v)) => {
                let slot = self.b.alloc_synthetic_local();
                let sk = abi::store_kind(self.ts(), self.ret_ty);
                self.b.store_local(slot, v, sk);
                Some((slot, false))
            }
            (
                ReturnAbi::AggRegs(_) | ReturnAbi::AggIndirect(_) | ReturnAbi::AggOutPtr { .. },
                EvalVal::Addr(addr),
            ) => {
                let sz = self.ts().size_of(self.ret_ty) as i64;
                let al = self.ts().align_of(self.ret_ty).max(1) as u32;
                let slot = self.b.alloc_synthetic_struct(sz, i64::from(al));
                let dst = self.b.local_addr(slot);
                if sz > 0 {
                    self.b.mcpy(dst, addr, sz, al);
                }
                Some((slot, true))
            }
            _ => None,
        };

        self.run_defers_down_to(0);
        if !self.b.is_block_open() {
            return;
        }

        enum RetKind {
            Void,
            Scalar { load_kind: LoadKind, is_f32: bool },
            AggSlot,
            AggOutPtr { size: i64, align: u32 },
        }
        let kind = match &self.ret_abi {
            ReturnAbi::Void => RetKind::Void,
            ReturnAbi::Scalar {
                load_kind, is_f32, ..
            } => RetKind::Scalar {
                load_kind: *load_kind,
                is_f32: *is_f32,
            },
            ReturnAbi::AggRegs(_) | ReturnAbi::AggIndirect(_) => RetKind::AggSlot,
            ReturnAbi::AggOutPtr { size, align } => RetKind::AggOutPtr {
                size: *size,
                align: *align,
            },
        };
        match kind {
            RetKind::Void => {
                if self.is_main && !self.target.is_wasm() {
                    let z = self.b.imm(0);
                    self.b.return_(z);
                } else {
                    self.b.return_none();
                }
            }
            RetKind::Scalar { load_kind, is_f32 } => {
                let v = match saved {
                    Some((slot, false)) => {
                        let loaded = self.b.load_local(slot, load_kind);
                        if is_f32 {
                            self.b.mark_f32(loaded)
                        } else {
                            loaded
                        }
                    }
                    _ => self.b.imm(0),
                };
                self.b.return_(v);
            }
            RetKind::AggSlot => {
                let addr = match saved {
                    Some((slot, true)) => self.b.local_addr(slot),
                    _ => {
                        let sz = self.ts().size_of(self.ret_ty) as i64;
                        let al = self.ts().align_of(self.ret_ty).max(1) as i64;
                        let slot = self.b.alloc_synthetic_struct(sz, al);
                        let a = self.b.local_addr(slot);
                        if sz > 0 {
                            self.b.mzero(a, sz, al as u32);
                        }
                        a
                    }
                };
                self.b.return_(addr);
            }
            RetKind::AggOutPtr { size, align } => {
                let out_ptr = self.b.load_local(2, self.ptr_load_kind());
                if let Some((slot, true)) = saved {
                    let src = self.b.local_addr(slot);
                    if size > 0 {
                        self.b.mcpy(out_ptr, src, size, align);
                    }
                }
                if self.target.is_wasm() {
                    self.b.return_none();
                } else {
                    self.b.return_(out_ptr);
                }
            }
        }
    }

    // ---- Runtime helper call emitters ----

    fn call_rt(
        &mut self,
        name: &str,
        args: Vec<ValueId>,
        arg_widths: &[u32],
        ret_tag: i64,
    ) -> ValueId {
        let finfo = self.db.runtime_fn(name);
        let n = args.len();
        let call = self.b.call(
            finfo.ent_pc,
            args,
            n,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        let mut widths = ArgWidths::default();
        for (i, &w) in arg_widths.iter().enumerate() {
            widths.set(i, w);
        }
        self.b.set_call_arg_widths(call, widths);
        self.b.set_call_ret_type_tag(call, Some(ret_tag));
        call
    }

    fn prepare_str_arg(&mut self, addr: ValueId) -> (ValueId, Option<u32>) {
        match abi::classify_param_abi(self.ts(), self.target, TypeId::STR) {
            ParamAbi::AggInRegs(desc) => (addr, Some(self.b.intern_agg_desc(desc))),
            ParamAbi::AggByRef { size, align } => {
                let tmp = self.b.alloc_synthetic_struct(size, i64::from(align));
                let dst = self.b.local_addr(tmp);
                self.b.mcpy(dst, addr, size, align);
                (dst, None)
            }
            _ => (addr, None),
        }
    }

    pub(crate) fn emit_abort_fixed(&mut self, loc: Loc, code: FixedAbort) {
        let pw = self.target.ptr_width_bytes() as u32;
        let path_off = self.db.intern_source_path_str(loc.file) as i64;
        let path_ptr = self.b.imm_data(path_off);
        let line = self.b.imm(loc.line as i64);
        let col = self.b.imm(loc.col as i64);
        let reason = self.b.imm(code as i64);
        self.call_rt(
            "rt.abort_fixed",
            vec![path_ptr, line, col, reason],
            &[pw, 8, 8, 8],
            crate::c5::compiler::types::void_ty(),
        );
        self.b.unreachable();
    }

    pub(crate) fn emit_abort_msg(&mut self, loc: Loc, msg_addr: ValueId) {
        let pw = self.target.ptr_width_bytes() as u32;
        let path_off = self.db.intern_source_path_str(loc.file) as i64;
        let path_ptr = self.b.imm_data(path_off);
        let line = self.b.imm(loc.line as i64);
        let col = self.b.imm(loc.col as i64);
        let (msg_arg, msg_agg) = self.prepare_str_arg(msg_addr);
        let call = self.call_rt(
            "rt.abort",
            vec![path_ptr, line, col, msg_arg],
            &[pw, 8, 8, pw],
            crate::c5::compiler::types::void_ty(),
        );
        if let Some(idx) = msg_agg {
            self.b
                .set_call_arg_aggs(call, vec![None, None, None, Some(idx)]);
        }
        self.b.unreachable();
    }

    pub(crate) fn emit_rt_malloc(&mut self, bytes: ValueId) -> ValueId {
        let pw = self.target.ptr_width_bytes() as u32;
        let ptr_tag = (crate::c5::token::Ty::Int as i64) + (crate::c5::token::Ty::Ptr as i64);
        self.call_rt("rt.malloc", vec![bytes], &[pw], ptr_tag)
    }

    pub(crate) fn emit_rt_free(&mut self, ptr: ValueId) {
        let pw = self.target.ptr_width_bytes() as u32;
        self.call_rt(
            "rt.free",
            vec![ptr],
            &[pw],
            crate::c5::compiler::types::void_ty(),
        );
    }

    pub(crate) fn emit_rt_ensure(&mut self, slice_ptr: ValueId, elem_sz: u64) -> ValueId {
        let pw = self.target.ptr_width_bytes() as u32;
        let sz = self.b.imm(elem_sz as i64);
        let v = self.call_rt(
            "rt.ensure",
            vec![slice_ptr, sz],
            &[pw, pw],
            crate::c5::token::Ty::Bool as i64,
        );
        self.b.binop_imm(SsaBinOp::And, v, 0xFF)
    }

    pub(crate) fn emit_rt_unensure(&mut self, slice_ptr: ValueId, elem_sz: u64) {
        let pw = self.target.ptr_width_bytes() as u32;
        let sz = self.b.imm(elem_sz as i64);
        self.call_rt(
            "rt.unensure",
            vec![slice_ptr, sz],
            &[pw, pw],
            crate::c5::compiler::types::void_ty(),
        );
    }

    pub(crate) fn emit_rt_memcpy(&mut self, dst: ValueId, src: ValueId, amt: ValueId) {
        let pw = self.target.ptr_width_bytes() as u32;
        self.call_rt(
            "rt.memcpy",
            vec![dst, src, amt],
            &[pw, pw, pw],
            crate::c5::compiler::types::void_ty(),
        );
    }

    pub(crate) fn emit_rt_memmove(&mut self, dst: ValueId, src: ValueId, amt: ValueId) {
        let pw = self.target.ptr_width_bytes() as u32;
        self.call_rt(
            "rt.memmove",
            vec![dst, src, amt],
            &[pw, pw, pw],
            crate::c5::compiler::types::void_ty(),
        );
    }

    pub(crate) fn emit_rt_strcmp(&mut self, a_addr: ValueId, b_addr: ValueId) -> ValueId {
        let pw = self.target.ptr_width_bytes() as u32;
        let (a_arg, a_agg) = self.prepare_str_arg(a_addr);
        let (b_arg, b_agg) = self.prepare_str_arg(b_addr);
        let call = self.call_rt(
            "rt.strcmp",
            vec![a_arg, b_arg],
            &[pw, pw],
            crate::c5::token::Ty::Bool as i64,
        );
        if a_agg.is_some() || b_agg.is_some() {
            self.b.set_call_arg_aggs(call, vec![a_agg, b_agg]);
        }
        self.b.binop_imm(SsaBinOp::And, call, 0xFF)
    }

    /// The element type of `ty`, a slice type.
    pub(crate) fn slice_elem_of(&mut self, ty: TypeId) -> TypeId {
        match self.ts().get(self.ts().dealias(ty)).kind {
            TyKind::Slice(e) => e,
            _ => {
                let t = self.ts().format_type(ty);
                self.internal_error(format!("'{t}' is not a slice type"));
                TypeId::U8
            }
        }
    }

    /// Reports an operator the checker accepted for operands of `ty` and
    /// lowering has no instruction for.
    pub(crate) fn binop_error(&mut self, op: BinOp, ty: TypeId) {
        let t = self.ts().format_type(ty);
        self.internal_error(format!("operator {op:?} on '{t}'"));
    }

    pub(crate) fn elem_size_of(&self, ty: TypeId) -> u64 {
        let s = self.ts().size_of(ty);
        if s == SIZE_UNDEFINED { 0 } else { s }
    }
}
