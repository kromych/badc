//! Expression lowering, scalar/complex/character operations, and lvalue resolution.

mod array;
mod call;

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;
use crate::c5::token::Ty;

use crate::fortran::ast::{BinaryOp, UnaryOp};
use crate::fortran::hir::*;
use crate::fortran::sema::const_eval::write_const_to_bytes;
use crate::fortran::types::*;

use super::load_store_for_scalar;
use super::runtime::{
    ensure_cdiv8, ensure_cpowi8, ensure_ipow, ensure_rpowi8, ensure_str_cmp, ensure_str_copy,
};
use super::stmt::{FuncIrGen, LocalRep};

pub(crate) use self::array::VecSubMatch;

/// Lowered runtime value produced by [`FuncIrGen::eval_expr`].
#[derive(Debug, Clone)]
pub(crate) enum RVal {
    Scalar(ValueId),
    Complex {
        re: ValueId,
        im: ValueId,
        kind: u8,
    },
    Char {
        ptr: ValueId,
        len: ValueId,
    },
    Aggregate {
        ptr: ValueId,
        derived_id: DerivedId,
        owned: bool,
    },
    Array {
        desc_ptr: ValueId,
        owned_buf: Option<ValueId>,
    },
    ProcPtr(ValueId),
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(crate) fn f64_const(&mut self, v: f64) -> ValueId {
        let bits = self.b.imm(v.to_bits() as i64);
        self.b.fp_cast(FpCastKind::BitsFp, bits)
    }

    pub(crate) fn f32_const(&mut self, v: f32) -> ValueId {
        self.b.imm_f32(v.to_bits())
    }

    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn to_i64(&mut self, v: ValueId, from: BaseType) -> ValueId {
        match from {
            BaseType::Integer(1) | BaseType::Logical(1) => self.b.extend(v, LoadKind::I8),
            BaseType::Integer(2) | BaseType::Logical(2) => self.b.extend(v, LoadKind::I16),
            BaseType::Integer(4) | BaseType::Logical(4) => self.b.extend(v, LoadKind::I32),
            BaseType::Integer(8) | BaseType::Logical(8) | BaseType::CPtr | BaseType::Procedure => v,
            BaseType::Real(4) => {
                let d = self.b.fp_widen_to_f64(v);
                self.b.fp_cast(FpCastKind::FpToInt, d)
            }
            BaseType::Real(8) => self.b.fp_cast(FpCastKind::FpToInt, v),
            _ => v,
        }
    }

    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn to_f64(&mut self, v: ValueId, from: BaseType) -> ValueId {
        match from {
            BaseType::Real(8) => v,
            BaseType::Real(4) => self.b.fp_widen_to_f64(v),
            BaseType::Integer(_) | BaseType::Logical(_) => {
                let i = self.to_i64(v, from);
                self.b.fp_cast(FpCastKind::IntToFp, i)
            }
            _ => v,
        }
    }

    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn to_f32(&mut self, v: ValueId, from: BaseType) -> ValueId {
        match from {
            BaseType::Real(4) => v,
            BaseType::Real(8) => self.b.fp_narrow_to_f32(v),
            BaseType::Integer(_) | BaseType::Logical(_) => {
                let i = self.to_i64(v, from);
                self.b.fp_cast_to_f32(FpCastKind::IntToFp, i)
            }
            _ => v,
        }
    }

    pub(crate) fn coerce_rval_base(&mut self, rv: RVal, from: BaseType, to: BaseType) -> RVal {
        if from == to {
            return rv;
        }
        match (rv, to) {
            (RVal::Scalar(v), BaseType::Integer(k)) => {
                let i = self.to_i64(v, from);
                let out = match k {
                    1 => self.b.extend(i, LoadKind::I8),
                    2 => self.b.extend(i, LoadKind::I16),
                    4 => self.b.extend(i, LoadKind::I32),
                    _ => i,
                };
                RVal::Scalar(out)
            }
            (RVal::Scalar(v), BaseType::Logical(_)) => {
                let i = self.to_i64(v, from);
                let b = self.b.binop_imm(BinOp::Ne, i, 0);
                RVal::Scalar(b)
            }
            (RVal::Scalar(v), BaseType::Real(4)) => RVal::Scalar(self.to_f32(v, from)),
            (RVal::Scalar(v), BaseType::Real(8)) => RVal::Scalar(self.to_f64(v, from)),
            (RVal::Scalar(v), BaseType::Complex(k)) => {
                if k <= 4 {
                    let re = self.to_f32(v, from);
                    let im = self.f32_const(0.0);
                    RVal::Complex { re, im, kind: 4 }
                } else {
                    let re = self.to_f64(v, from);
                    let im = self.f64_const(0.0);
                    RVal::Complex { re, im, kind: 8 }
                }
            }
            (RVal::Complex { re, im, kind }, BaseType::Complex(tk)) => {
                if kind == tk {
                    RVal::Complex { re, im, kind }
                } else if tk <= 4 {
                    RVal::Complex {
                        re: self.b.fp_narrow_to_f32(re),
                        im: self.b.fp_narrow_to_f32(im),
                        kind: 4,
                    }
                } else {
                    RVal::Complex {
                        re: self.b.fp_widen_to_f64(re),
                        im: self.b.fp_widen_to_f64(im),
                        kind: 8,
                    }
                }
            }
            (RVal::Complex { re, kind, .. }, BaseType::Real(tk)) => {
                let r = if tk <= 4 {
                    self.to_f32(re, BaseType::Real(kind))
                } else {
                    self.to_f64(re, BaseType::Real(kind))
                };
                RVal::Scalar(r)
            }
            (RVal::Complex { re, kind, .. }, BaseType::Integer(tk)) => {
                let i = self.to_i64(re, BaseType::Real(kind));
                let out = match tk {
                    1 => self.b.extend(i, LoadKind::I8),
                    2 => self.b.extend(i, LoadKind::I16),
                    4 => self.b.extend(i, LoadKind::I32),
                    _ => i,
                };
                RVal::Scalar(out)
            }
            (other, _) => other,
        }
    }

    pub(crate) fn eval_scalar_i64(&mut self, expr: &HirExpr) -> ValueId {
        match self.eval_expr(expr) {
            RVal::Scalar(v) => self.to_i64(v, expr.ty.base),
            _ => self.b.imm(0),
        }
    }

    pub(crate) fn eval_scalar_f64(&mut self, expr: &HirExpr) -> ValueId {
        match self.eval_expr(expr) {
            RVal::Scalar(v) => self.to_f64(v, expr.ty.base),
            RVal::Complex { re, kind, .. } => self.to_f64(re, BaseType::Real(kind)),
            _ => self.f64_const(0.0),
        }
    }

    pub(crate) fn eval_cond_bool(&mut self, expr: &HirExpr) -> ValueId {
        match self.eval_expr(expr) {
            RVal::Scalar(v) => self.b.binop_imm(BinOp::Ne, v, 0),
            _ => self.b.imm(0),
        }
    }

    pub(crate) fn load_rval_from_ptr(
        &mut self,
        ptr: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
    ) -> RVal {
        match base {
            BaseType::Complex(k) => {
                if k <= 4 {
                    let re = self.b.load(ptr, LoadKind::F32);
                    let re = self.b.mark_f32(re);
                    let p4 = self.b.binop_imm(BinOp::Add, ptr, 4);
                    let im = self.b.load(p4, LoadKind::F32);
                    let im = self.b.mark_f32(im);
                    RVal::Complex { re, im, kind: 4 }
                } else {
                    let re = self.b.load(ptr, LoadKind::F64);
                    let p8 = self.b.binop_imm(BinOp::Add, ptr, 8);
                    let im = self.b.load(p8, LoadKind::F64);
                    RVal::Complex { re, im, kind: 8 }
                }
            }
            BaseType::Character(cl) => {
                let len = char_len.unwrap_or_else(|| match cl {
                    CharLen::Const(n) => self.b.imm(n as i64),
                    _ => self.b.imm(1),
                });
                RVal::Char { ptr, len }
            }
            BaseType::Derived(did) => RVal::Aggregate {
                ptr,
                derived_id: did,
                owned: false,
            },
            scalar => {
                let (lk, _, _, is_f32, _) = load_store_for_scalar(scalar);
                let v = self.b.load(ptr, lk);
                let v = if is_f32 { self.b.mark_f32(v) } else { v };
                RVal::Scalar(v)
            }
        }
    }

    pub(crate) fn store_rval_to_ptr(
        &mut self,
        dst: ValueId,
        rv: &RVal,
        base: BaseType,
        char_len: Option<ValueId>,
    ) {
        match (rv, base) {
            (RVal::Scalar(v), BaseType::Complex(k)) => {
                if k <= 4 {
                    let r = self.b.fp_narrow_to_f32(*v);
                    let z = self.f32_const(0.0);
                    self.b.store(dst, r, StoreKind::F32);
                    let p4 = self.b.binop_imm(BinOp::Add, dst, 4);
                    self.b.store(p4, z, StoreKind::F32);
                } else {
                    let z = self.f64_const(0.0);
                    self.b.store(dst, *v, StoreKind::F64);
                    let p8 = self.b.binop_imm(BinOp::Add, dst, 8);
                    self.b.store(p8, z, StoreKind::F64);
                }
            }
            (RVal::Complex { re, im, kind }, BaseType::Complex(k)) => {
                if k <= 4 {
                    let r = if *kind <= 4 {
                        *re
                    } else {
                        self.b.fp_narrow_to_f32(*re)
                    };
                    let i = if *kind <= 4 {
                        *im
                    } else {
                        self.b.fp_narrow_to_f32(*im)
                    };
                    self.b.store(dst, r, StoreKind::F32);
                    let p4 = self.b.binop_imm(BinOp::Add, dst, 4);
                    self.b.store(p4, i, StoreKind::F32);
                } else {
                    let r = if *kind >= 8 {
                        *re
                    } else {
                        self.b.fp_widen_to_f64(*re)
                    };
                    let i = if *kind >= 8 {
                        *im
                    } else {
                        self.b.fp_widen_to_f64(*im)
                    };
                    self.b.store(dst, r, StoreKind::F64);
                    let p8 = self.b.binop_imm(BinOp::Add, dst, 8);
                    self.b.store(p8, i, StoreKind::F64);
                }
            }
            (RVal::Char { ptr: sp, len: sl }, BaseType::Character(cl)) => {
                let dlen = char_len.unwrap_or_else(|| match cl {
                    CharLen::Const(n) => self.b.imm(n as i64),
                    _ => self.b.imm(1),
                });
                let cp_pc = ensure_str_copy(self.m);
                self.b.call(
                    cp_pc,
                    alloc::vec![dst, dlen, *sp, *sl],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            (
                RVal::Aggregate {
                    ptr: sp,
                    derived_id,
                    ..
                },
                BaseType::Derived(_),
            ) => {
                if self.m.hir.types.derived_has_allocatable(*derived_id) {
                    self.emit_deep_copy_derived(dst, *sp, *derived_id);
                } else {
                    let dt = self.m.hir.types.get_derived(*derived_id);
                    let sz = dt.size.max(1) as i64;
                    let al = dt.align.max(1) as u32;
                    self.b.mcpy(dst, *sp, sz, al);
                }
            }
            (RVal::Scalar(v), scalar) => {
                let (_, sk, _, _, _) = load_store_for_scalar(scalar);
                self.b.store(dst, *v, sk);
            }
            _ => {}
        }
    }

    pub(crate) fn load_desc_elem_size(&mut self, desc_ptr: ValueId) -> ValueId {
        let p = self.b.binop_imm(BinOp::Add, desc_ptr, DESC_OFF_ELEM_SIZE);
        self.b.load(p, LoadKind::I64)
    }

    /// Evaluate the address of the variable/field storage slot itself without dereferencing
    /// a top-level scalar `POINTER` or `ALLOCATABLE` (used for `ALLOCATE`, `DEALLOCATE`,
    /// `ALLOCATED`, `ASSOCIATED`, `MOVE_ALLOC`, `NULLIFY`, `=>` LHS, and descriptor passing).
    pub(crate) fn eval_slot_addr(&mut self, expr: &HirExpr) -> ValueId {
        self.eval_slot_addr_owned(expr).0
    }

    /// Like `eval_slot_addr`, also returning `(ptr, derived_id)` if an owned derived temporary
    /// base was materialized and must have its allocatable components freed by the caller.
    pub(crate) fn eval_slot_addr_owned(
        &mut self,
        expr: &HirExpr,
    ) -> (ValueId, Option<(ValueId, DerivedId)>) {
        match &expr.kind {
            HirExprKind::Local(lid) => (self.eval_local_addr(*lid), None),
            HirExprKind::Global(gid) => (self.eval_global_addr(*gid), None),
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                let (bptr, own_agg) = if let Some(p) = self.eval_addr_inner(base, false) {
                    (p, None)
                } else {
                    self.spill_expr_addr(base)
                };
                let off =
                    self.m.hir.types.get_derived(*derived_id).fields[*field_idx].offset as i64;
                let slot = if off == 0 {
                    bptr
                } else {
                    self.b.binop_imm(BinOp::Add, bptr, off)
                };
                (slot, own_agg)
            }
            HirExprKind::ArrayIndex { base, indices } => {
                if !self.is_writable_array_lvalue(base)
                    && self.m.hir.types.type_has_allocatable(&base.ty)
                {
                    self.spill_expr_addr(expr)
                } else {
                    (self.eval_array_elem_ptr(base, indices), None)
                }
            }
            _ => self.eval_expr_addr_or_spill_owned(expr),
        }
    }

    pub(crate) fn is_optional_param_local(&self, lid: LocalId) -> bool {
        let mut proc = self.proc;
        let mut cur_lid = lid;
        for _ in 0..32 {
            let loc = &proc.locals[cur_lid.0 as usize];
            match loc.storage {
                LocalStorage::Param { param_index } => {
                    return proc.params.get(param_index).is_some_and(|p| p.is_optional);
                }
                LocalStorage::HostVar { host_capture_idx } => {
                    let Some(host_pid) = proc.host_proc else {
                        return false;
                    };
                    let Some(&host_lid) = proc.host_captures.get(host_capture_idx) else {
                        return false;
                    };
                    proc = &self.m.hir.procs[host_pid.0 as usize];
                    cur_lid = host_lid;
                }
                _ => return false,
            }
        }
        false
    }

    pub(crate) fn opt_local_present_val(&mut self, lid: LocalId) -> ValueId {
        match self.local_reps[lid.0 as usize] {
            LocalRep::ByRefParam { ptr_slot, .. } => self.b.load_local(ptr_slot, LoadKind::I64),
            LocalRep::ByValParam {
                present_slot: Some(ps),
                ..
            } => self.b.load_local(ps, LoadKind::I64),
            LocalRep::HostCaptured { .. } => self.eval_local_addr(lid),
            _ => self.b.imm(1),
        }
    }

    pub(crate) fn unwrap_opt_cast(mut expr: &HirExpr) -> &HirExpr {
        while let HirExprKind::Cast { expr: inner, .. } = &expr.kind {
            expr = inner;
        }
        expr
    }

    pub(super) fn collect_pure_field_chain(
        expr: &HirExpr,
    ) -> Option<(&HirExpr, Vec<(DerivedId, usize)>)> {
        let mut fields = Vec::new();
        let mut cur = expr;
        while let HirExprKind::Field {
            base,
            derived_id,
            field_idx,
        } = &cur.kind
        {
            if !base.ty.is_scalar() {
                return None;
            }
            fields.push((*derived_id, *field_idx));
            cur = base;
        }
        if matches!(cur.kind, HirExprKind::Local(_) | HirExprKind::Global(_)) {
            fields.reverse();
            Some((cur, fields))
        } else {
            None
        }
    }

    pub(crate) fn expr_may_be_absent(&self, expr: &HirExpr) -> bool {
        let base = Self::unwrap_opt_cast(expr);
        if is_null_intrinsic_expr(base) {
            return true;
        }
        let Some((root, fields)) = Self::collect_pure_field_chain(base) else {
            return false;
        };
        if fields.is_empty() {
            if let HirExprKind::Local(lid) = &root.kind
                && self.is_optional_param_local(*lid)
            {
                return true;
            }
            return self.is_allocatable_or_pointer_expr(root);
        }
        self.has_allocatable_or_pointer_slot(base)
    }

    /// Return a nonzero-iff-present `ValueId` if `expr` can be dynamically absent when
    /// forwarded to an optional non-allocatable/non-pointer intrinsic dummy argument.
    pub(crate) fn optional_arg_present_val(&mut self, expr: &HirExpr) -> Option<ValueId> {
        let base = Self::unwrap_opt_cast(expr);
        if is_null_intrinsic_expr(base) {
            return Some(self.b.imm(0));
        }
        let (root, fields) = Self::collect_pure_field_chain(base)?;
        let opt_lid = match &root.kind {
            HirExprKind::Local(lid) if self.is_optional_param_local(*lid) => Some(*lid),
            _ => None,
        };
        let root_ap = self.is_allocatable_or_pointer_expr(root);
        let leaf_ap = if fields.is_empty() {
            root_ap
        } else {
            self.has_allocatable_or_pointer_slot(base)
        };
        if fields.is_empty() {
            if opt_lid.is_none() && !root_ap {
                return None;
            }
        } else if !leaf_ap {
            return None;
        }
        let pres_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(pres_s, z, StoreKind::I64);
        let done_bb = self.b.new_block();
        if let Some(lid) = opt_lid {
            let p = self.opt_local_present_val(lid);
            let p_bb = self.b.new_block();
            self.b.branch_nonzero(p, p_bb, done_bb);
            self.b.switch_to(p_bb);
        }
        let ok = if fields.is_empty() {
            if root_ap {
                let slot = self.eval_slot_addr(root);
                let data_p = self.b.load(slot, LoadKind::I64);
                self.b.binop_imm(BinOp::Ne, data_p, 0)
            } else {
                self.b.imm(1)
            }
        } else {
            let mut cur_ptr = self.eval_slot_addr(root);
            if root_ap {
                cur_ptr = self.b.load(cur_ptr, LoadKind::I64);
                let next_bb = self.b.new_block();
                self.b.branch_nonzero(cur_ptr, next_bb, done_bb);
                self.b.switch_to(next_bb);
            }
            let last = fields.len() - 1;
            for (idx, &(did, fidx)) in fields.iter().enumerate() {
                let (off, ap) = {
                    let f = &self.m.hir.types.get_derived(did).fields[fidx];
                    (f.offset as i64, f.is_pointer || f.is_allocatable)
                };
                if off != 0 {
                    cur_ptr = self.b.binop_imm(BinOp::Add, cur_ptr, off);
                }
                if idx < last && ap {
                    cur_ptr = self.b.load(cur_ptr, LoadKind::I64);
                    let next_bb = self.b.new_block();
                    self.b.branch_nonzero(cur_ptr, next_bb, done_bb);
                    self.b.switch_to(next_bb);
                }
            }
            let data_p = self.b.load(cur_ptr, LoadKind::I64);
            self.b.binop_imm(BinOp::Ne, data_p, 0)
        };
        self.b.store_local(pres_s, ok, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        Some(self.b.load_local(pres_s, LoadKind::I64))
    }

    pub(crate) fn emit_if_present(&mut self, pres: Option<ValueId>, body: impl FnOnce(&mut Self)) {
        if let Some(p) = pres {
            let do_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(p, do_bb, done_bb);
            self.b.switch_to(do_bb);
            body(self);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        } else {
            body(self);
        }
    }

    pub(crate) fn record_opt_shape_desc(&mut self, slot: &mut Option<i64>, dp: ValueId) {
        let ss = *slot.get_or_insert_with(|| {
            let s = self.b.alloc_synthetic_local();
            let z0 = self.b.imm(0);
            self.b.store_local(s, z0, StoreKind::I64);
            s
        });
        let cur_s = self.b.load_local(ss, LoadKind::I64);
        let set_bb = self.b.new_block();
        let keep_bb = self.b.new_block();
        self.b.branch_zero(cur_s, set_bb, keep_bb);
        self.b.switch_to(set_bb);
        self.b.store_local(ss, dp, StoreKind::I64);
        self.b.jmp(keep_bb);
        self.b.switch_to(keep_bb);
    }

    pub(crate) fn resolve_opt_shape_desc(
        &mut self,
        shape_desc: Option<ValueId>,
        opt_slot: Option<i64>,
        fallback: Option<ValueId>,
        rank: usize,
    ) -> ValueId {
        if let Some(sd) = shape_desc {
            return sd;
        }
        let fb = fallback.unwrap_or_else(|| {
            let dsz = desc_size_bytes(rank) as i64;
            let zslot = self.b.alloc_synthetic_struct(dsz, 8);
            let zdesc = self.b.local_addr(zslot);
            self.b.mzero(zdesc, dsz, 8);
            zdesc
        });
        let Some(ss) = opt_slot else {
            return fb;
        };
        let raw = self.b.load_local(ss, LoadKind::I64);
        let out_s = self.b.alloc_synthetic_local();
        self.b.store_local(out_s, fb, StoreKind::I64);
        let ok_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(raw, ok_bb, done_bb);
        self.b.switch_to(ok_bb);
        self.b.store_local(out_s, raw, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(out_s, LoadKind::I64)
    }

    pub(crate) fn eval_local_addr_opt(&mut self, lid: LocalId) -> ValueId {
        if let LocalRep::ByValParam {
            slot,
            present_slot: Some(ps),
            ..
        } = self.local_reps[lid.0 as usize]
        {
            let pres = self.b.load_local(ps, LoadKind::I64);
            let nz = self.b.binop_imm(BinOp::Ne, pres, 0);
            let la = self.b.local_addr(slot);
            return self.b.binop(BinOp::Mul, la, nz);
        }
        self.eval_local_addr(lid)
    }

    pub(super) fn eval_addr_inner(
        &mut self,
        expr: &HirExpr,
        deref_array_desc: bool,
    ) -> Option<ValueId> {
        match &expr.kind {
            HirExprKind::Local(lid) => {
                if deref_array_desc
                    && matches!(
                        self.local_reps[lid.0 as usize],
                        LocalRep::ByValParam {
                            present_slot: Some(_),
                            ..
                        }
                    )
                {
                    return Some(self.eval_local_addr_opt(*lid));
                }
                let loc = &self.proc.locals[lid.0 as usize];
                let addr = self.eval_local_addr(*lid);
                let deref_arr = deref_array_desc
                    && loc.ty.is_array()
                    && (loc.ty.uses_descriptor() || loc.is_allocatable || loc.is_pointer);
                let deref_scalar = loc.ty.is_scalar()
                    && (loc.is_pointer || loc.is_allocatable)
                    && loc.ty.base != BaseType::Procedure;
                if deref_arr || deref_scalar {
                    return Some(if self.is_optional_param_local(*lid) {
                        self.load_i64_if_nonnull(addr, 0)
                    } else {
                        self.b.load(addr, LoadKind::I64)
                    });
                }
                Some(addr)
            }
            HirExprKind::Global(gid) => {
                let g = &self.m.hir.globals[gid.0 as usize];
                let addr = self.eval_global_addr(*gid);
                let deref_arr = deref_array_desc
                    && g.ty.is_array()
                    && (g.ty.uses_descriptor() || g.is_allocatable || g.is_pointer);
                let deref_scalar = g.ty.is_scalar()
                    && (g.is_pointer || g.is_allocatable)
                    && g.ty.base != BaseType::Procedure;
                Some(if deref_arr || deref_scalar {
                    self.b.load(addr, LoadKind::I64)
                } else {
                    addr
                })
            }
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                let f = &self.m.hir.types.get_derived(*derived_id).fields[*field_idx];
                let off = f.offset as i64;
                let ap = f.is_pointer || f.is_allocatable;
                let deref_arr =
                    deref_array_desc && f.ty.is_array() && (f.ty.uses_descriptor() || ap);
                let deref_scalar = f.ty.is_scalar() && ap && f.ty.base != BaseType::Procedure;
                if let Some(bptr) = self.eval_addr_inner(base, false) {
                    let fptr = if off == 0 {
                        bptr
                    } else {
                        self.b.binop_imm(BinOp::Add, bptr, off)
                    };
                    Some(if deref_arr || deref_scalar {
                        self.b.load(fptr, LoadKind::I64)
                    } else {
                        fptr
                    })
                } else if f.is_pointer && (deref_arr || deref_scalar) {
                    if let RVal::Aggregate {
                        ptr: bptr,
                        derived_id: bdid,
                        owned,
                    } = self.eval_expr(base)
                    {
                        let fptr = if off == 0 {
                            bptr
                        } else {
                            self.b.binop_imm(BinOp::Add, bptr, off)
                        };
                        let target = self.b.load(fptr, LoadKind::I64);
                        if owned && self.m.hir.types.derived_has_allocatable(bdid) {
                            self.emit_dealloc_derived_if_nonnull(bptr, bdid);
                        }
                        Some(target)
                    } else {
                        None
                    }
                } else if f.is_allocatable
                    && deref_scalar
                    && !self.m.hir.types.type_has_allocatable(&f.ty)
                {
                    let fbase = f.ty.base;
                    if let RVal::Aggregate {
                        ptr: bptr,
                        derived_id: bdid,
                        owned,
                    } = self.eval_expr(base)
                    {
                        let out_p_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(out_p_s, z, StoreKind::I64);
                        let fptr = if off == 0 {
                            bptr
                        } else {
                            self.b.binop_imm(BinOp::Add, bptr, off)
                        };
                        let target = self.b.load(fptr, LoadKind::I64);
                        let cp_bb = self.b.new_block();
                        let done_bb = self.b.new_block();
                        self.b.branch_nonzero(target, cp_bb, done_bb);
                        self.b.switch_to(cp_bb);
                        if fbase.is_character() {
                            let cl = if matches!(fbase, BaseType::Character(CharLen::Deferred)) {
                                let lp = self.b.binop_imm(BinOp::Add, fptr, 8);
                                self.b.load(lp, LoadKind::I64)
                            } else {
                                self.b.imm(self.m.hir.types.base_size_of(fbase) as i64)
                            };
                            let cl_c = self.clamp_min_i64(cl, 0);
                            let asz = self.clamp_min_i64(cl_c, 1);
                            let buf = self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
                            self.emit_guarded_memcpy(buf, target, cl_c);
                            self.b.store_local(out_p_s, buf, StoreKind::I64);
                        } else {
                            let sz = self.m.hir.types.base_size_of(fbase).max(8) as i64;
                            let al = self.m.hir.types.base_align_of(fbase).max(8) as i64;
                            let slot = self.b.alloc_synthetic_struct(sz, al);
                            let tmp = self.b.local_addr(slot);
                            let csz = self.m.hir.types.base_size_of(fbase).max(1) as i64;
                            let cal = self.m.hir.types.base_align_of(fbase).max(1) as u32;
                            self.b.mcpy(tmp, target, csz, cal);
                            self.b.store_local(out_p_s, tmp, StoreKind::I64);
                        }
                        self.b.jmp(done_bb);
                        self.b.switch_to(done_bb);
                        if owned && self.m.hir.types.derived_has_allocatable(bdid) {
                            self.emit_dealloc_derived_if_nonnull(bptr, bdid);
                        }
                        Some(self.b.load_local(out_p_s, LoadKind::I64))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            HirExprKind::ArrayIndex { base, indices } => {
                if !self.is_writable_array_lvalue(base)
                    && self.m.hir.types.type_has_allocatable(&base.ty)
                {
                    None
                } else {
                    Some(self.eval_array_elem_ptr(base, indices))
                }
            }
            HirExprKind::Substring { base, start, .. } => {
                let RVal::Char { ptr, .. } = self.eval_expr(base) else {
                    return Some(self.b.imm(0));
                };
                if let Some(se) = start {
                    let s = self.eval_scalar_i64(se);
                    let off = self.b.binop_imm(BinOp::Sub, s, 1);
                    Some(self.b.binop(BinOp::Add, ptr, off))
                } else {
                    Some(ptr)
                }
            }
            HirExprKind::Call {
                callee,
                args,
                is_elemental: false,
                ret_is_pointer,
                ret_is_allocatable,
            } if (*ret_is_pointer
                || (*ret_is_allocatable && !self.m.hir.types.type_has_allocatable(&expr.ty)))
                && expr.ty.is_scalar()
                && !matches!(
                    expr.ty.base,
                    BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                ) =>
            {
                Some(
                    match self.emit_call(
                        callee,
                        args,
                        &expr.ty,
                        false,
                        *ret_is_pointer,
                        *ret_is_allocatable,
                        false,
                    ) {
                        RVal::Scalar(v)
                        | RVal::Aggregate { ptr: v, .. }
                        | RVal::Char { ptr: v, .. } => v,
                        _ => self.b.imm(0),
                    },
                )
            }
            _ => None,
        }
    }

    pub(super) fn spill_expr_addr(
        &mut self,
        expr: &HirExpr,
    ) -> (ValueId, Option<(ValueId, DerivedId)>) {
        let rv = self.eval_expr(expr);
        match rv {
            RVal::Char { ptr, .. } => (ptr, None),
            RVal::Aggregate {
                ptr,
                derived_id,
                owned,
            } => (ptr, owned.then_some((ptr, derived_id))),
            RVal::Array { desc_ptr, .. } => (self.b.load(desc_ptr, LoadKind::I64), None),
            RVal::ProcPtr(p) => (p, None),
            _ => {
                let sz = self.m.hir.types.base_size_of(expr.ty.base).max(8) as i64;
                let al = self.m.hir.types.base_align_of(expr.ty.base).max(8) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                let addr = self.b.local_addr(slot);
                self.store_rval_to_ptr(addr, &rv, expr.ty.base, None);
                (addr, None)
            }
        }
    }

    pub(crate) fn emit_dealloc_derived_if_nonnull(&mut self, ptr: ValueId, derived_id: DerivedId) {
        if self.m.hir.types.derived_has_allocatable(derived_id) {
            let do_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(ptr, do_bb, done_bb);
            self.b.switch_to(do_bb);
            self.emit_dealloc_derived_components(ptr, derived_id, 0);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }
    }

    /// Deallocate `ALLOCATABLE` components of an owned scalar temporary `RVal::Aggregate`.
    pub(crate) fn emit_cleanup_scalar_rval(&mut self, rv: &RVal) {
        if let RVal::Aggregate {
            ptr,
            derived_id,
            owned: true,
        } = *rv
        {
            self.emit_dealloc_derived_if_nonnull(ptr, derived_id);
        }
    }

    /// Evaluate the memory address of an lvalue expression (variable, global, array element,
    /// struct field, pointer/allocatable pointee, or substring start).
    pub(crate) fn eval_lvalue_ptr(&mut self, expr: &HirExpr) -> ValueId {
        self.eval_addr_inner(expr, false)
            .unwrap_or_else(|| self.spill_expr_addr(expr).0)
    }

    /// Return pointer to an expression's storage, spilling rvalue scalars/complex/derived to a temp stack slot.
    pub(crate) fn eval_expr_addr_or_spill(&mut self, expr: &HirExpr) -> ValueId {
        self.eval_addr_inner(expr, true)
            .unwrap_or_else(|| self.spill_expr_addr(expr).0)
    }

    /// Like `eval_expr_addr_or_spill`, also returning `(ptr, derived_id)` if an owned derived
    /// scalar temporary was materialized and must have its allocatable components freed by caller.
    pub(crate) fn eval_expr_addr_or_spill_owned(
        &mut self,
        expr: &HirExpr,
    ) -> (ValueId, Option<(ValueId, DerivedId)>) {
        if let Some(p) = self.eval_addr_inner(expr, true) {
            return (p, None);
        }
        if let HirExprKind::Field {
            derived_id,
            field_idx,
            ..
        } = &expr.kind
        {
            let f = &self.m.hir.types.get_derived(*derived_id).fields[*field_idx];
            if f.ty.is_scalar()
                && f.is_allocatable
                && f.ty.base != BaseType::Procedure
                && !f.ty.base.is_character()
            {
                let (slot, own_base) = self.eval_slot_addr_owned(expr);
                let p = self.b.load(slot, LoadKind::I64);
                return (p, own_base);
            }
        }
        self.spill_expr_addr(expr)
    }

    /// Compute the byte address of `base(i_0, i_1, ...)` using either direct column-major math
    /// (for explicit/assumed-size arrays without descriptor overhead) or descriptor strides.
    pub(super) fn eval_array_elem_ptr(&mut self, base: &HirExpr, indices: &[HirExpr]) -> ValueId {
        self.eval_array_elem_ptr_with_len(base, indices).0
    }

    pub(super) fn eval_array_elem_ptr_with_len(
        &mut self,
        base: &HirExpr,
        indices: &[HirExpr],
    ) -> (ValueId, Option<ValueId>, bool) {
        let idx_vals: Vec<ValueId> = indices.iter().map(|e| self.eval_scalar_i64(e)).collect();

        // Fast path for explicit-shape or assumed-size local arrays.
        if let HirExprKind::Local(lid) = &base.kind {
            let loc = &self.proc.locals[lid.0 as usize];
            if !loc.ty.uses_descriptor()
                && !loc.is_allocatable
                && !loc.is_pointer
                && !(matches!(loc.storage, LocalStorage::HostVar { .. })
                    && self.local_has_captured_desc(*lid))
            {
                let base_ptr = self.eval_local_addr(*lid);
                let is_char = loc.ty.base.is_character();
                let esz = if is_char {
                    self.eval_local_char_len(*lid)
                } else {
                    self.b
                        .imm(self.m.hir.types.base_size_of(loc.ty.base).max(1) as i64)
                };
                let dim_exprs = loc.dim_exprs.clone();
                let sdims = loc
                    .ty
                    .array
                    .as_ref()
                    .map(|a| a.dims.clone())
                    .unwrap_or_default();
                let mut flat: Option<ValueId> = None;
                let mut stride: Option<ValueId> = None;
                for (d, &iv) in idx_vals.iter().enumerate() {
                    let latched = self.local_dim_slots[lid.0 as usize].get(d).copied();
                    let lo = if let Some(StaticDim::Const { lower, .. }) = sdims.get(d) {
                        self.b.imm(*lower)
                    } else if let Some((lo_s, _)) = latched {
                        self.b.load_local(lo_s, LoadKind::I64)
                    } else if let Some(de) = dim_exprs.get(d) {
                        self.eval_scalar_i64(&de.lower)
                    } else {
                        self.b.imm(1)
                    };
                    let delta = self.b.binop(BinOp::Sub, iv, lo);
                    let term = match stride {
                        None => delta,
                        Some(st) => self.b.binop(BinOp::Mul, delta, st),
                    };
                    flat = Some(match flat {
                        None => term,
                        Some(prev) => self.b.binop(BinOp::Add, prev, term),
                    });
                    if d + 1 < idx_vals.len() {
                        let ext = if let Some(StaticDim::Const { lower, upper }) = sdims.get(d) {
                            self.b.imm((*upper - *lower + 1).max(0))
                        } else if let Some((_, Some(ext_s))) = latched {
                            self.b.load_local(ext_s, LoadKind::I64)
                        } else if let Some(de) = dim_exprs.get(d)
                            && let Some(up) = &de.upper
                        {
                            let uv = self.eval_scalar_i64(up);
                            let df = self.b.binop(BinOp::Sub, uv, lo);
                            let raw_ex = self.b.binop_imm(BinOp::Add, df, 1);
                            self.clamp_min_i64(raw_ex, 0)
                        } else {
                            self.b.imm(1)
                        };
                        stride = Some(match stride {
                            None => ext,
                            Some(st) => self.b.binop(BinOp::Mul, st, ext),
                        });
                    }
                }
                let f = flat.unwrap_or_else(|| self.b.imm(0));
                let boff = self.b.binop(BinOp::Mul, f, esz);
                return (
                    self.b.binop(BinOp::Add, base_ptr, boff),
                    is_char.then_some(esz),
                    false,
                );
            }
        }

        // General path: evaluate base as Fortran array descriptor and index via per-dim lower & stride.
        let RVal::Array {
            desc_ptr,
            owned_buf,
        } = self.eval_expr(base)
        else {
            return (
                self.b.imm(0),
                base.ty.base.is_character().then(|| self.b.imm(0)),
                false,
            );
        };
        let clen = base
            .ty
            .base
            .is_character()
            .then(|| self.load_desc_elem_size(desc_ptr));
        let mut ptr = self.b.load(desc_ptr, LoadKind::I64);
        for (d, &iv) in idx_vals.iter().enumerate() {
            let lo = self.desc_load_i64(desc_ptr, desc_dim_lower_off(d));
            let st = self.desc_load_i64(desc_ptr, desc_dim_stride_off(d));
            let delta = self.b.binop(BinOp::Sub, iv, lo);
            let boff = self.b.binop(BinOp::Mul, delta, st);
            ptr = self.b.binop(BinOp::Add, ptr, boff);
        }
        // Note: if base was a temporary array expression (e.g. `(A + B)(i)`), copy out before freeing.
        if let Some(ob) = owned_buf {
            if matches!(
                base.ty.base,
                BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
            ) {
                let esz_v = clen.unwrap_or_else(|| self.load_desc_elem_size(desc_ptr));
                let alloc_sz = self.clamp_min_i64(esz_v, 1);
                let tmp = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                self.emit_guarded_memcpy(tmp, ptr, esz_v);
                self.emit_free(ob);
                return (tmp, clen, false);
            }
            let esz = self.m.hir.types.base_size_of(base.ty.base).max(1) as i64;
            let al = self.m.hir.types.base_align_of(base.ty.base).max(1) as i64;
            let slot = self.b.alloc_synthetic_struct(esz, al);
            let tmp = self.b.local_addr(slot);
            self.b.mcpy(tmp, ptr, esz, al as u32);
            let mut owned_agg = false;
            if let BaseType::Derived(did) = base.ty.base
                && self.m.hir.types.derived_has_allocatable(did)
            {
                self.emit_clone_derived_allocatables(tmp, ptr, did, 0);
                owned_agg = true;
            }
            self.emit_free_array_temp(desc_ptr, ob, &base.ty);
            return (tmp, clen, owned_agg);
        }
        (ptr, clen, false)
    }

    pub(crate) fn eval_const_rval(&mut self, cv: &ConstVal, ty: &FType) -> RVal {
        match cv {
            ConstVal::Int(n, k) => {
                let v = match k {
                    1 => i64::from(*n as i8),
                    2 => i64::from(*n as i16),
                    4 => i64::from(*n as i32),
                    _ => *n,
                };
                RVal::Scalar(self.b.imm(v))
            }
            ConstVal::Real(v, k) => {
                if *k <= 4 {
                    RVal::Scalar(self.f32_const(*v as f32))
                } else {
                    RVal::Scalar(self.f64_const(*v))
                }
            }
            ConstVal::Complex(r, i, k) => {
                if *k <= 4 {
                    RVal::Complex {
                        re: self.f32_const(*r as f32),
                        im: self.f32_const(*i as f32),
                        kind: 4,
                    }
                } else {
                    RVal::Complex {
                        re: self.f64_const(*r),
                        im: self.f64_const(*i),
                        kind: 8,
                    }
                }
            }
            ConstVal::Logical(b, _) => RVal::Scalar(self.b.imm(i64::from(*b))),
            ConstVal::Char(bytes) => {
                let off = self.m.intern_bytes(bytes, false);
                RVal::Char {
                    ptr: self.b.imm_data(off),
                    len: self.b.imm(bytes.len() as i64),
                }
            }
            ConstVal::Null => RVal::Scalar(self.b.imm(0)),
            ConstVal::Struct { id, .. } => {
                let sz = self.m.hir.types.get_derived(*id).size.max(1) as usize;
                let al = self.m.hir.types.get_derived(*id).align.max(1) as usize;
                let mut buf = alloc::vec![0u8; sz];
                write_const_to_bytes(cv, ty, &self.m.hir.types, &mut buf);
                let off = self.m.alloc_data(&buf, al, true);
                RVal::Aggregate {
                    ptr: self.b.imm_data(off),
                    derived_id: *id,
                    owned: false,
                }
            }
            ConstVal::Array {
                elem_base, dims, ..
            } => {
                let sz = self.m.hir.types.storage_size_of(ty, false).max(1) as usize;
                let al = self.m.hir.types.storage_align_of(ty, false).max(1) as usize;
                let mut buf = alloc::vec![0u8; sz];
                write_const_to_bytes(cv, ty, &self.m.hir.types, &mut buf);
                let data_off = self.m.alloc_data(&buf, al, true);
                let base_ptr = self.b.imm_data(data_off);
                let esz = self.b.imm(self.elem_size_bytes(*elem_base));
                let dim_vals: Vec<(ValueId, ValueId)> = dims
                    .iter()
                    .map(|&(lo, hi)| {
                        let ext = (i128::from(hi) - i128::from(lo) + 1)
                            .clamp(0, i128::from(i64::MAX))
                            as i64;
                        (self.b.imm(lo), self.b.imm(ext))
                    })
                    .collect();
                let dptr = self.alloc_contiguous_desc(base_ptr, esz, &dim_vals);
                RVal::Array {
                    desc_ptr: dptr,
                    owned_buf: None,
                }
            }
        }
    }

    /// Evaluate any HIR expression into an [`RVal`].
    pub(crate) fn eval_expr(&mut self, expr: &HirExpr) -> RVal {
        match &expr.kind {
            HirExprKind::Const(cv) => self.eval_const_rval(cv, &expr.ty),
            HirExprKind::Local(lid) => {
                let loc = &self.proc.locals[lid.0 as usize];
                if loc.ty.is_array() {
                    let desc = self.build_local_array_desc(*lid);
                    return RVal::Array {
                        desc_ptr: desc,
                        owned_buf: None,
                    };
                }
                if loc.ty.base == BaseType::Procedure {
                    let p = self.eval_local_addr(*lid);
                    let fp = if loc.is_pointer {
                        if self.is_optional_param_local(*lid) {
                            self.load_i64_if_nonnull(p, 0)
                        } else {
                            self.b.load(p, LoadKind::I64)
                        }
                    } else {
                        p
                    };
                    return RVal::ProcPtr(fp);
                }
                if let LocalRep::DirectScalar { slot, base }
                | LocalRep::ByValParam { slot, base, .. } = self.local_reps[lid.0 as usize]
                {
                    let (lk, _, _, is_f32, _) = load_store_for_scalar(base);
                    let v = self.b.load_local(slot, lk);
                    let v = if is_f32 { self.b.mark_f32(v) } else { v };
                    return RVal::Scalar(v);
                }
                let mut ptr = self.eval_local_addr(*lid);
                let clen = loc
                    .ty
                    .base
                    .is_character()
                    .then(|| self.eval_local_char_len(*lid));
                if loc.ty.is_scalar() && (loc.is_pointer || loc.is_allocatable) {
                    ptr = if self.is_optional_param_local(*lid) {
                        self.load_i64_if_nonnull(ptr, 0)
                    } else {
                        self.b.load(ptr, LoadKind::I64)
                    };
                }
                self.load_rval_from_ptr(ptr, loc.ty.base, clen)
            }
            HirExprKind::Global(gid) => {
                let g = &self.m.hir.globals[gid.0 as usize];
                if g.ty.is_array() {
                    let desc = self.build_global_array_desc(*gid);
                    return RVal::Array {
                        desc_ptr: desc,
                        owned_buf: None,
                    };
                }
                let slot_ptr = self.eval_global_addr(*gid);
                let g_base = g.ty.base;
                let g_ap = g.is_pointer || g.is_allocatable;
                if g_base == BaseType::Procedure {
                    let fp = self.b.load(slot_ptr, LoadKind::I64);
                    return RVal::ProcPtr(fp);
                }
                let clen = if g_ap && matches!(g_base, BaseType::Character(CharLen::Deferred)) {
                    let lp = self.b.binop_imm(BinOp::Add, slot_ptr, 8);
                    Some(self.b.load(lp, LoadKind::I64))
                } else {
                    None
                };
                let ptr = if g_ap {
                    self.b.load(slot_ptr, LoadKind::I64)
                } else {
                    slot_ptr
                };
                self.load_rval_from_ptr(ptr, g_base, clen)
            }
            HirExprKind::ProcRef(callee) => RVal::ProcPtr(self.eval_callee_addr(callee)),
            HirExprKind::ArrayIndex { base, indices } => {
                let (ptr, clen, owned_agg) = self.eval_array_elem_ptr_with_len(base, indices);
                if owned_agg && let BaseType::Derived(did) = expr.ty.base {
                    return RVal::Aggregate {
                        ptr,
                        derived_id: did,
                        owned: true,
                    };
                }
                self.load_rval_from_ptr(ptr, expr.ty.base, clen)
            }
            HirExprKind::ArraySection { base, subscripts } => {
                self.eval_array_section(base, subscripts, &expr.ty)
            }
            HirExprKind::Substring { base, start, end } => {
                if base.ty.is_array() {
                    let RVal::Array {
                        desc_ptr: bdesc,
                        owned_buf,
                    } = self.eval_expr(base)
                    else {
                        return RVal::Scalar(self.b.imm(0));
                    };
                    let old_len = self.load_desc_elem_size(bdesc);
                    let rank = base.ty.rank();
                    let dsz = desc_size_bytes(rank) as i64;
                    let dslot = self.b.alloc_synthetic_struct(dsz, 8);
                    let ndesc = self.b.local_addr(dslot);
                    self.b.mcpy(ndesc, bdesc, dsz, 8);
                    let ob = self.b.load(ndesc, LoadKind::I64);
                    let (nb, final_len) = self.emit_array_substring_shift(
                        ob,
                        old_len,
                        start.as_deref(),
                        end.as_deref(),
                    );
                    self.b.store(ndesc, nb, StoreKind::I64);
                    self.desc_store_i64(ndesc, DESC_OFF_ELEM_SIZE, final_len);
                    return RVal::Array {
                        desc_ptr: ndesc,
                        owned_buf,
                    };
                }
                let RVal::Char { ptr, len } = self.eval_expr(base) else {
                    return RVal::Char {
                        ptr: self.b.imm(0),
                        len: self.b.imm(0),
                    };
                };
                let lo = start
                    .as_ref()
                    .map(|e| self.eval_scalar_i64(e))
                    .unwrap_or_else(|| self.b.imm(1));
                let hi = end.as_ref().map(|e| self.eval_scalar_i64(e)).unwrap_or(len);
                let off = self.b.binop_imm(BinOp::Sub, lo, 1);
                let sub_ptr = self.b.binop(BinOp::Add, ptr, off);
                let diff = self.b.binop(BinOp::Sub, hi, lo);
                let raw_len = self.b.binop_imm(BinOp::Add, diff, 1);
                let final_len = self.clamp_min_i64(raw_len, 0);
                RVal::Char {
                    ptr: sub_ptr,
                    len: final_len,
                }
            }
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                let f = self.m.hir.types.get_derived(*derived_id).fields[*field_idx].clone();
                if base.ty.is_array() {
                    // Component array `pts(:)%x`: view descriptor with shifted base_ptr & elem_size!
                    let RVal::Array {
                        desc_ptr: bdesc,
                        owned_buf,
                    } = self.eval_expr(base)
                    else {
                        return RVal::Scalar(self.b.imm(0));
                    };
                    let rank = base.ty.rank();
                    let dsz = desc_size_bytes(rank) as i64;
                    let dslot = self.b.alloc_synthetic_struct(dsz, 8);
                    let ndesc = self.b.local_addr(dslot);
                    self.b.mcpy(ndesc, bdesc, dsz, 8);
                    let ob = self.b.load(ndesc, LoadKind::I64);
                    let nb = self.b.binop_imm(BinOp::Add, ob, f.offset as i64);
                    self.b.store(ndesc, nb, StoreKind::I64);
                    let ep = self.b.binop_imm(BinOp::Add, ndesc, DESC_OFF_ELEM_SIZE);
                    let esz = self.b.imm(self.elem_size_bytes(f.ty.base));
                    self.b.store(ep, esz, StoreKind::I64);
                    // Array component section `pts%x` has 1-based lower bounds (ISO F90 6.2.2.3).
                    let one = self.b.imm(1);
                    for d in 0..rank {
                        let lp = self.b.binop_imm(BinOp::Add, ndesc, desc_dim_lower_off(d));
                        self.b.store(lp, one, StoreKind::I64);
                    }
                    if let Some(ob) = owned_buf
                        && self.m.hir.types.type_has_allocatable(&base.ty)
                    {
                        let (pdesc, pbuf) = self.clone_array_to_temp(ndesc, rank, f.ty.base);
                        self.emit_free_array_temp(bdesc, ob, &base.ty);
                        return RVal::Array {
                            desc_ptr: pdesc,
                            owned_buf: Some(pbuf),
                        };
                    }
                    return RVal::Array {
                        desc_ptr: ndesc,
                        owned_buf,
                    };
                }
                let (bptr, owned_base_agg) = if let Some(p) = self.eval_addr_inner(base, false) {
                    (p, None)
                } else {
                    match self.eval_expr(base) {
                        RVal::Aggregate {
                            ptr,
                            derived_id: bdid,
                            owned,
                        } => (
                            ptr,
                            (owned && self.m.hir.types.derived_has_allocatable(bdid))
                                .then_some((ptr, bdid)),
                        ),
                        _ => (self.eval_lvalue_ptr(base), None),
                    }
                };
                let fptr = if f.offset == 0 {
                    bptr
                } else {
                    self.b.binop_imm(BinOp::Add, bptr, f.offset as i64)
                };
                if f.ty.is_array() {
                    let fdesc = if f.ty.uses_descriptor() || f.is_allocatable || f.is_pointer {
                        fptr
                    } else {
                        let esz = self.elem_size_bytes(f.ty.base);
                        let sdims =
                            f.ty.array
                                .as_ref()
                                .map(|a| a.dims.as_slice())
                                .unwrap_or(&[]);
                        self.alloc_static_contiguous_desc(fptr, esz, sdims)
                    };
                    if let Some((optr, odid)) = owned_base_agg {
                        if f.is_pointer {
                            let dsz = desc_size_bytes(f.ty.rank()) as i64;
                            let nslot = self.b.alloc_synthetic_struct(dsz, 8);
                            let ndesc = self.b.local_addr(nslot);
                            self.b.mcpy(ndesc, fdesc, dsz, 8);
                            self.emit_dealloc_derived_components(optr, odid, 0);
                            return RVal::Array {
                                desc_ptr: ndesc,
                                owned_buf: None,
                            };
                        }
                        if f.is_allocatable {
                            let dsz = desc_size_bytes(f.ty.rank()) as i64;
                            let nslot = self.b.alloc_synthetic_struct(dsz, 8);
                            let ndesc = self.b.local_addr(nslot);
                            self.b.mcpy(ndesc, fdesc, dsz, 8);
                            let buf = self.b.load(fdesc, LoadKind::I64);
                            self.b.mzero(fdesc, dsz, 8);
                            self.emit_dealloc_derived_components(optr, odid, 0);
                            return RVal::Array {
                                desc_ptr: ndesc,
                                owned_buf: Some(buf),
                            };
                        }
                        let (cdesc, cbuf) = self.clone_array_to_temp(fdesc, f.ty.rank(), f.ty.base);
                        self.emit_dealloc_derived_components(optr, odid, 0);
                        return RVal::Array {
                            desc_ptr: cdesc,
                            owned_buf: Some(cbuf),
                        };
                    }
                    return RVal::Array {
                        desc_ptr: fdesc,
                        owned_buf: None,
                    };
                }
                if f.ty.base == BaseType::Procedure {
                    let fp = if f.is_pointer {
                        self.b.load(fptr, LoadKind::I64)
                    } else {
                        fptr
                    };
                    if let Some((optr, odid)) = owned_base_agg {
                        self.emit_dealloc_derived_components(optr, odid, 0);
                    }
                    return RVal::ProcPtr(fp);
                }
                let f_ap = f.is_pointer || f.is_allocatable;
                let clen = if f_ap && matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                    let lp = self.b.binop_imm(BinOp::Add, fptr, 8);
                    Some(self.b.load(lp, LoadKind::I64))
                } else {
                    None
                };
                let p = if f_ap {
                    self.b.load(fptr, LoadKind::I64)
                } else {
                    fptr
                };
                let res = self.load_rval_from_ptr(p, f.ty.base, clen);
                if let Some((optr, odid)) = owned_base_agg {
                    if f.is_pointer {
                        self.emit_dealloc_derived_components(optr, odid, 0);
                        return res;
                    }
                    let cloned = match res {
                        RVal::Char { ptr: cp, len: cl } => {
                            let cl_c = self.clamp_min_i64(cl, 0);
                            let asz = self.clamp_min_i64(cl_c, 1);
                            let buf = self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
                            let out_p_s = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(out_p_s, z, StoreKind::I64);
                            let do_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(cp, do_bb, done_bb);
                            self.b.switch_to(do_bb);
                            self.emit_guarded_memcpy(buf, cp, cl_c);
                            self.b.store_local(out_p_s, buf, StoreKind::I64);
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let out_p = self.b.load_local(out_p_s, LoadKind::I64);
                            RVal::Char {
                                ptr: out_p,
                                len: cl_c,
                            }
                        }
                        RVal::Aggregate {
                            ptr: ap,
                            derived_id: adid,
                            ..
                        } => {
                            let adt = self.m.hir.types.get_derived(adid);
                            let asz = adt.size.max(1) as i64;
                            let aal = adt.align.max(1) as i64;
                            let aslot = self.b.alloc_synthetic_struct(asz, aal);
                            let atmp = self.b.local_addr(aslot);
                            self.b.mzero(atmp, asz, aal as u32);
                            let out_p_s = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(out_p_s, z, StoreKind::I64);
                            let has_a = self.m.hir.types.derived_has_allocatable(adid);
                            let do_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(ap, do_bb, done_bb);
                            self.b.switch_to(do_bb);
                            self.b.mcpy(atmp, ap, asz, aal as u32);
                            if has_a {
                                self.emit_clone_derived_allocatables(atmp, ap, adid, 0);
                            }
                            self.b.store_local(out_p_s, atmp, StoreKind::I64);
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let out_p = self.b.load_local(out_p_s, LoadKind::I64);
                            RVal::Aggregate {
                                ptr: out_p,
                                derived_id: adid,
                                owned: has_a,
                            }
                        }
                        other => other,
                    };
                    self.emit_dealloc_derived_components(optr, odid, 0);
                    return cloned;
                }
                res
            }
            HirExprKind::Cast {
                expr: inner,
                target_base,
            } => {
                if inner.ty.is_array() {
                    let RVal::Array {
                        desc_ptr: sdesc,
                        owned_buf: sown,
                    } = self.eval_expr(inner)
                    else {
                        return RVal::Scalar(self.b.imm(0));
                    };
                    let rank = inner.ty.rank();
                    let (ddesc, dbuf) =
                        self.alloc_temp_array_like(sdesc, rank, *target_base, false);
                    let ibase = inner.ty.base;
                    let tbase = *target_base;
                    let s_esz = ibase
                        .is_character()
                        .then(|| self.load_desc_elem_size(sdesc));
                    let d_esz = tbase
                        .is_character()
                        .then(|| self.load_desc_elem_size(ddesc));
                    self.emit_array_zip2(ddesc, sdesc, rank, |this, dp, sp| {
                        let rv = this.load_rval_from_ptr(sp, ibase, s_esz);
                        let cv = this.coerce_rval_base(rv, ibase, tbase);
                        this.store_rval_to_ptr(dp, &cv, tbase, d_esz);
                    });
                    if let Some(ob) = sown {
                        self.emit_free(ob);
                    }
                    return RVal::Array {
                        desc_ptr: ddesc,
                        owned_buf: Some(dbuf),
                    };
                }
                let rv = self.eval_expr(inner);
                self.coerce_rval_base(rv, inner.ty.base, *target_base)
            }
            HirExprKind::Unary { op, expr: inner } => {
                if inner.ty.is_array() {
                    return self.eval_array_unary(op, inner, &expr.ty);
                }
                let rv = self.eval_expr(inner);
                self.eval_scalar_unary(op, rv, inner.ty.base)
            }
            HirExprKind::Binary { op, lhs, rhs } => {
                if lhs.ty.is_array() || rhs.ty.is_array() {
                    return self.eval_array_binary(op, lhs, rhs, &expr.ty, None);
                }
                self.eval_scalar_binary(op, lhs, rhs, expr.ty.base)
            }
            HirExprKind::ComplexCtor { re, im } => {
                let k = match expr.ty.base {
                    BaseType::Complex(k) => k,
                    _ => 4,
                };
                if k <= 4 {
                    let r = match self.eval_expr(re) {
                        RVal::Scalar(v) => self.to_f32(v, re.ty.base),
                        _ => self.f32_const(0.0),
                    };
                    let i = match self.eval_expr(im) {
                        RVal::Scalar(v) => self.to_f32(v, im.ty.base),
                        _ => self.f32_const(0.0),
                    };
                    RVal::Complex {
                        re: r,
                        im: i,
                        kind: 4,
                    }
                } else {
                    let r = self.eval_scalar_f64(re);
                    let i = self.eval_scalar_f64(im);
                    RVal::Complex {
                        re: r,
                        im: i,
                        kind: 8,
                    }
                }
            }
            HirExprKind::StructCtor { derived_id, fields } => {
                let dt = self.m.hir.types.get_derived(*derived_id).clone();
                let slot = self
                    .b
                    .alloc_synthetic_struct(dt.size.max(1) as i64, dt.align.max(1) as i64);
                let ptr = self.b.local_addr(slot);
                self.b
                    .mzero(ptr, dt.size.max(1) as i64, dt.align.max(1) as u32);
                for (f, fe) in dt.fields.iter().zip(fields.iter()) {
                    let fptr = self.b.binop_imm(BinOp::Add, ptr, f.offset as i64);
                    let is_null = matches!(fe.kind, HirExprKind::Const(ConstVal::Null))
                        || matches!(
                            fe.kind,
                            HirExprKind::IntrinsicCall {
                                kind: IntrinsicFnKind::Null,
                                ..
                            }
                        );
                    if f.is_pointer {
                        self.store_pointer_target(fptr, &f.ty, fe, false);
                    } else if f.is_allocatable {
                        if is_null {
                            continue;
                        }
                        if f.ty.is_array() {
                            if let RVal::Array {
                                desc_ptr,
                                owned_buf,
                            } = self.eval_expr(fe)
                            {
                                let src_base = self.b.load(desc_ptr, LoadKind::I64);
                                let copy_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(src_base, copy_bb, done_bb);
                                self.b.switch_to(copy_bb);
                                let rank = f.ty.rank();
                                let dsz = desc_size_bytes(rank) as i64;
                                let (tdesc, _tbuf) =
                                    self.alloc_temp_array_like(desc_ptr, rank, f.ty.base, false);
                                if !matches!(fe.kind, HirExprKind::Call { .. }) {
                                    for d in 0..rank {
                                        let lo =
                                            self.desc_load_i64(desc_ptr, desc_dim_lower_off(d));
                                        self.desc_store_i64(tdesc, desc_dim_lower_off(d), lo);
                                    }
                                }
                                let f_esz = self.load_desc_elem_size(tdesc);
                                let r_esz = self.load_desc_elem_size(desc_ptr);
                                let rbase = fe.ty.base;
                                let fbase = f.ty.base;
                                self.emit_array_zip2(tdesc, desc_ptr, rank, |this, dp, sp| {
                                    let rv = this.load_rval_from_ptr(sp, rbase, Some(r_esz));
                                    let cv = this.coerce_rval_base(rv, rbase, fbase);
                                    this.store_rval_to_ptr(dp, &cv, fbase, Some(f_esz));
                                });
                                self.b.mcpy(fptr, tdesc, dsz, 8);
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                                if let Some(ob) = owned_buf {
                                    self.emit_free_array_temp(desc_ptr, ob, &fe.ty);
                                }
                            }
                        } else if self.is_expr_allocatable(fe) {
                            let (src_slot, owned_base_agg) = self.eval_slot_addr_owned(fe);
                            let src_p = self.b.load(src_slot, LoadKind::I64);
                            let cbb = self.b.new_block();
                            let dbb = self.b.new_block();
                            self.b.branch_nonzero(src_p, cbb, dbb);
                            self.b.switch_to(cbb);
                            if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                                let sl =
                                    if matches!(fe.ty.base, BaseType::Character(CharLen::Deferred))
                                    {
                                        let lp = self.b.binop_imm(BinOp::Add, src_slot, 8);
                                        self.b.load(lp, LoadKind::I64)
                                    } else if let BaseType::Character(CharLen::Const(n)) =
                                        fe.ty.base
                                    {
                                        self.b.imm(n as i64)
                                    } else if let HirExprKind::Local(lid) = &fe.kind {
                                        self.eval_local_char_len(*lid)
                                    } else {
                                        self.b.imm(self.m.hir.types.base_size_of(fe.ty.base) as i64)
                                    };
                                let cl = self.clamp_min_i64(sl, 0);
                                let sz = self.b.binop_imm(BinOp::Add, cl, 1);
                                let mem = self.emit_malloc(sz);
                                let cp_pc = ensure_str_copy(self.m);
                                self.b.call(
                                    cp_pc,
                                    alloc::vec![mem, cl, src_p, cl],
                                    4,
                                    false,
                                    FpMask::EMPTY,
                                    CallConv::Target,
                                );
                                self.b.store(fptr, mem, StoreKind::I64);
                                let lp = self.b.binop_imm(BinOp::Add, fptr, 8);
                                self.b.store(lp, cl, StoreKind::I64);
                            } else {
                                let src_clen =
                                    if matches!(fe.ty.base, BaseType::Character(CharLen::Deferred))
                                    {
                                        let lp = self.b.binop_imm(BinOp::Add, src_slot, 8);
                                        Some(self.b.load(lp, LoadKind::I64))
                                    } else if fe.ty.base.is_character() {
                                        match &fe.kind {
                                            HirExprKind::Local(lid) => {
                                                Some(self.eval_local_char_len(*lid))
                                            }
                                            _ => Some(
                                                self.b
                                                    .imm(self.m.hir.types.base_size_of(fe.ty.base)
                                                        as i64),
                                            ),
                                        }
                                    } else {
                                        None
                                    };
                                let rv = self.load_rval_from_ptr(src_p, fe.ty.base, src_clen);
                                let rv = self.coerce_rval_base(rv, fe.ty.base, f.ty.base);
                                let sz = self
                                    .b
                                    .imm(self.m.hir.types.base_size_of(f.ty.base).max(8) as i64);
                                let mem = self.emit_calloc(sz);
                                let flen = f.ty.base.is_character().then(|| {
                                    self.b.imm(self.m.hir.types.base_size_of(f.ty.base) as i64)
                                });
                                self.store_rval_to_ptr(mem, &rv, f.ty.base, flen);
                                self.b.store(fptr, mem, StoreKind::I64);
                            }
                            self.b.jmp(dbb);
                            self.b.switch_to(dbb);
                            if let Some((bp, bdid)) = owned_base_agg
                                && self.m.hir.types.derived_has_allocatable(bdid)
                            {
                                self.emit_dealloc_derived_components(bp, bdid, 0);
                            }
                        } else if matches!(
                            fe.kind,
                            HirExprKind::Call {
                                is_elemental: false,
                                ret_is_allocatable: true,
                                ..
                            }
                        ) {
                            if fe.ty.base.is_character() {
                                if let RVal::Char { ptr: sp, len: sl } = self.eval_expr(fe) {
                                    let cbb = self.b.new_block();
                                    let dbb = self.b.new_block();
                                    self.b.branch_nonzero(sp, cbb, dbb);
                                    self.b.switch_to(cbb);
                                    let cl = self.clamp_min_i64(sl, 0);
                                    if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                                        let sz = self.b.binop_imm(BinOp::Add, cl, 1);
                                        let mem = self.emit_malloc(sz);
                                        let cp_pc = ensure_str_copy(self.m);
                                        self.b.call(
                                            cp_pc,
                                            alloc::vec![mem, cl, sp, cl],
                                            4,
                                            false,
                                            FpMask::EMPTY,
                                            CallConv::Target,
                                        );
                                        self.b.store(fptr, mem, StoreKind::I64);
                                        let lp = self.b.binop_imm(BinOp::Add, fptr, 8);
                                        self.b.store(lp, cl, StoreKind::I64);
                                    } else {
                                        let flen = self
                                            .b
                                            .imm(self.m.hir.types.base_size_of(f.ty.base) as i64);
                                        let sz = self
                                            .b
                                            .imm(self.m.hir.types.base_size_of(f.ty.base).max(8)
                                                as i64);
                                        let mem = self.emit_calloc(sz);
                                        let rv = RVal::Char { ptr: sp, len: cl };
                                        self.store_rval_to_ptr(mem, &rv, f.ty.base, Some(flen));
                                        self.b.store(fptr, mem, StoreKind::I64);
                                    }
                                    self.b.jmp(dbb);
                                    self.b.switch_to(dbb);
                                }
                            } else {
                                let (src_p, own_agg) = self.eval_expr_addr_or_spill_owned(fe);
                                let cbb = self.b.new_block();
                                let dbb = self.b.new_block();
                                self.b.branch_nonzero(src_p, cbb, dbb);
                                self.b.switch_to(cbb);
                                let rv = self.load_rval_from_ptr(src_p, fe.ty.base, None);
                                let rv = self.coerce_rval_base(rv, fe.ty.base, f.ty.base);
                                let sz = self
                                    .b
                                    .imm(self.m.hir.types.base_size_of(f.ty.base).max(8) as i64);
                                let mem = self.emit_calloc(sz);
                                self.store_rval_to_ptr(mem, &rv, f.ty.base, None);
                                self.b.store(fptr, mem, StoreKind::I64);
                                self.b.jmp(dbb);
                                self.b.switch_to(dbb);
                                if let Some((bp, bdid)) = own_agg {
                                    self.emit_dealloc_derived_if_nonnull(bp, bdid);
                                }
                            }
                        } else {
                            if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                                if let RVal::Char { ptr: sp, len: sl } = self.eval_expr(fe) {
                                    let cl = self.clamp_min_i64(sl, 0);
                                    let sz = self.b.binop_imm(BinOp::Add, cl, 1);
                                    let mem = self.emit_malloc(sz);
                                    let cp_pc = ensure_str_copy(self.m);
                                    self.b.call(
                                        cp_pc,
                                        alloc::vec![mem, cl, sp, cl],
                                        4,
                                        false,
                                        FpMask::EMPTY,
                                        CallConv::Target,
                                    );
                                    self.b.store(fptr, mem, StoreKind::I64);
                                    let lp = self.b.binop_imm(BinOp::Add, fptr, 8);
                                    self.b.store(lp, cl, StoreKind::I64);
                                }
                            } else {
                                let rv = self.eval_expr(fe);
                                let rv = self.coerce_rval_base(rv, fe.ty.base, f.ty.base);
                                let sz = self
                                    .b
                                    .imm(self.m.hir.types.base_size_of(f.ty.base).max(8) as i64);
                                let mem = self.emit_calloc(sz);
                                let flen = f.ty.base.is_character().then(|| {
                                    self.b.imm(self.m.hir.types.base_size_of(f.ty.base) as i64)
                                });
                                self.store_rval_to_ptr(mem, &rv, f.ty.base, flen);
                                self.emit_cleanup_scalar_rval(&rv);
                                self.b.store(fptr, mem, StoreKind::I64);
                            }
                        }
                    } else if f.ty.is_array() {
                        let esz = self.elem_size_bytes(f.ty.base);
                        let sdims =
                            f.ty.array
                                .as_ref()
                                .map(|a| a.dims.as_slice())
                                .unwrap_or(&[]);
                        let ddesc = self.alloc_static_contiguous_desc(fptr, esz, sdims);
                        let f_esz = self.b.imm(esz);
                        let rank = f.ty.rank();
                        let fb = f.ty.base;
                        if fe.ty.is_array() {
                            if let RVal::Array {
                                desc_ptr: sdesc,
                                owned_buf,
                            } = self.eval_expr(fe)
                            {
                                let r_esz = self.load_desc_elem_size(sdesc);
                                let rb = fe.ty.base;
                                self.emit_array_zip2(ddesc, sdesc, rank, |this, lp, rp| {
                                    let rv = this.load_rval_from_ptr(rp, rb, Some(r_esz));
                                    let rv = this.coerce_rval_base(rv, rb, fb);
                                    this.store_rval_to_ptr(lp, &rv, fb, Some(f_esz));
                                });
                                if let Some(ob) = owned_buf {
                                    self.emit_free_array_temp(sdesc, ob, &fe.ty);
                                }
                            }
                        } else {
                            let rv = self.eval_expr(fe);
                            let rv = self.coerce_rval_base(rv, fe.ty.base, fb);
                            self.emit_array_foreach(ddesc, rank, |this, lp| {
                                this.store_rval_to_ptr(lp, &rv, fb, Some(f_esz));
                            });
                            self.emit_cleanup_scalar_rval(&rv);
                        }
                    } else {
                        let rv = self.eval_expr(fe);
                        let rv = self.coerce_rval_base(rv, fe.ty.base, f.ty.base);
                        let flen =
                            f.ty.base.is_character().then(|| {
                                self.b.imm(self.m.hir.types.base_size_of(f.ty.base) as i64)
                            });
                        self.store_rval_to_ptr(fptr, &rv, f.ty.base, flen);
                        self.emit_cleanup_scalar_rval(&rv);
                    }
                }
                RVal::Aggregate {
                    ptr,
                    derived_id: *derived_id,
                    owned: true,
                }
            }
            HirExprKind::ArrayCtor { items, char_len } => {
                self.eval_array_ctor(items, char_len.as_deref(), &expr.ty)
            }
            HirExprKind::Call {
                callee,
                args,
                is_elemental,
                ret_is_pointer,
                ret_is_allocatable,
            } => {
                if *is_elemental && expr.ty.is_array() {
                    return self.eval_elemental_call(callee, args, &expr.ty, *ret_is_pointer);
                }
                self.emit_call(
                    callee,
                    args,
                    &expr.ty,
                    false,
                    *ret_is_pointer,
                    *ret_is_allocatable,
                    true,
                )
            }
            HirExprKind::IntrinsicCall { kind, args } => {
                self.eval_intrinsic_fn(*kind, args, &expr.ty)
            }
        }
    }

    pub(crate) fn eval_scalar_unary(&mut self, op: &UnaryOp, rv: RVal, base: BaseType) -> RVal {
        match op {
            UnaryOp::Plus => rv,
            UnaryOp::Minus => match rv {
                RVal::Scalar(v) => {
                    if base.is_real() {
                        let neg = self.b.fneg(v);
                        let neg = if matches!(base, BaseType::Real(4)) {
                            self.b.mark_f32(neg)
                        } else {
                            neg
                        };
                        RVal::Scalar(neg)
                    } else {
                        let neg = self.b.neg(v);
                        RVal::Scalar(self.to_i64(neg, base))
                    }
                }
                RVal::Complex { re, im, kind } => {
                    let nr = self.b.fneg(re);
                    let ni = self.b.fneg(im);
                    let (nr, ni) = if kind <= 4 {
                        (self.b.mark_f32(nr), self.b.mark_f32(ni))
                    } else {
                        (nr, ni)
                    };
                    RVal::Complex {
                        re: nr,
                        im: ni,
                        kind,
                    }
                }
                other => other,
            },
            UnaryOp::Not => match rv {
                RVal::Scalar(v) => RVal::Scalar(self.b.binop_imm(BinOp::Eq, v, 0)),
                other => other,
            },
            UnaryOp::Defined(_) => rv,
        }
    }

    pub(super) fn eval_scalar_binary(
        &mut self,
        op: &BinaryOp,
        lhs: &HirExpr,
        rhs: &HirExpr,
        res_base: BaseType,
    ) -> RVal {
        // Short-circuit `.AND.` / `.OR.` for logical scalar ops.
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            let lv = self.eval_cond_bool(lhs);
            let res_s = self.b.alloc_synthetic_local();
            self.b.store_local(res_s, lv, StoreKind::I64);
            let rhs_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            if matches!(op, BinaryOp::And) {
                self.b.branch_nonzero(lv, rhs_bb, done_bb);
            } else {
                self.b.branch_zero(lv, rhs_bb, done_bb);
            }
            self.b.switch_to(rhs_bb);
            let rv = self.eval_cond_bool(rhs);
            self.b.store_local(res_s, rv, StoreKind::I64);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
            return RVal::Scalar(self.b.load_local(res_s, LoadKind::I64));
        }

        let lv = self.eval_expr(lhs);
        let rv = self.eval_expr(rhs);
        self.apply_scalar_binary(op, lv, lhs.ty.base, rv, rhs.ty.base, res_base)
    }

    pub(crate) fn apply_scalar_binary(
        &mut self,
        op: &BinaryOp,
        lv: RVal,
        lbase: BaseType,
        rv: RVal,
        rbase: BaseType,
        res_base: BaseType,
    ) -> RVal {
        match op {
            BinaryOp::Concat => {
                let (RVal::Char { ptr: lp, len: ll }, RVal::Char { ptr: rp, len: rl }) = (lv, rv)
                else {
                    return RVal::Char {
                        ptr: self.b.imm(0),
                        len: self.b.imm(0),
                    };
                };
                let ll = self.clamp_min_i64(ll, 0);
                let rl = self.clamp_min_i64(rl, 0);
                let tot = self.b.binop(BinOp::Add, ll, rl);
                let alloc_sz = self.clamp_min_i64(tot, 1);
                let buf = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                self.emit_guarded_memcpy(buf, lp, ll);
                let p2 = self.b.binop(BinOp::Add, buf, ll);
                self.emit_guarded_memcpy(p2, rp, rl);
                return RVal::Char { ptr: buf, len: tot };
            }
            BinaryOp::Eqv | BinaryOp::Neqv => {
                let (RVal::Scalar(a), RVal::Scalar(b)) = (lv, rv) else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let ba = self.b.binop_imm(BinOp::Ne, a, 0);
                let bb = self.b.binop_imm(BinOp::Ne, b, 0);
                let cmp = if matches!(op, BinaryOp::Eqv) {
                    BinOp::Eq
                } else {
                    BinOp::Ne
                };
                return RVal::Scalar(self.b.binop(cmp, ba, bb));
            }
            BinaryOp::And => {
                let (RVal::Scalar(a), RVal::Scalar(b)) = (lv, rv) else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let ba = self.b.binop_imm(BinOp::Ne, a, 0);
                let bb = self.b.binop_imm(BinOp::Ne, b, 0);
                return RVal::Scalar(self.b.binop(BinOp::And, ba, bb));
            }
            BinaryOp::Or => {
                let (RVal::Scalar(a), RVal::Scalar(b)) = (lv, rv) else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let ba = self.b.binop_imm(BinOp::Ne, a, 0);
                let bb = self.b.binop_imm(BinOp::Ne, b, 0);
                return RVal::Scalar(self.b.binop(BinOp::Or, ba, bb));
            }
            BinaryOp::Eq
            | BinaryOp::Ne
            | BinaryOp::Lt
            | BinaryOp::Le
            | BinaryOp::Gt
            | BinaryOp::Ge => {
                // Character comparison (space-padded).
                if lbase.is_character() && rbase.is_character() {
                    let (RVal::Char { ptr: lp, len: ll }, RVal::Char { ptr: rp, len: rl }) =
                        (lv, rv)
                    else {
                        return RVal::Scalar(self.b.imm(0));
                    };
                    let cmp_pc = ensure_str_cmp(self.m);
                    let c = self.b.call(
                        cmp_pc,
                        alloc::vec![lp, ll, rp, rl],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    let bop = match op {
                        BinaryOp::Eq => BinOp::Eq,
                        BinaryOp::Ne => BinOp::Ne,
                        BinaryOp::Lt => BinOp::Lt,
                        BinaryOp::Le => BinOp::Le,
                        BinaryOp::Gt => BinOp::Gt,
                        BinaryOp::Ge => BinOp::Ge,
                        _ => unreachable!(),
                    };
                    return RVal::Scalar(self.b.binop_imm(bop, c, 0));
                }
                // Complex equality / inequality.
                if lbase.is_complex() || rbase.is_complex() {
                    let k = match BaseType::promote_numeric(lbase, rbase) {
                        BaseType::Complex(k) => k,
                        _ => 8,
                    };
                    let RVal::Complex { re: ar, im: ai, .. } =
                        self.coerce_rval_base(lv, lbase, BaseType::Complex(k))
                    else {
                        return RVal::Scalar(self.b.imm(0));
                    };
                    let RVal::Complex { re: br, im: bi, .. } =
                        self.coerce_rval_base(rv, rbase, BaseType::Complex(k))
                    else {
                        return RVal::Scalar(self.b.imm(0));
                    };
                    let er = self.b.binop(BinOp::Feq, ar, br);
                    let ei = self.b.binop(BinOp::Feq, ai, bi);
                    let eq = self.b.binop(BinOp::And, er, ei);
                    return if matches!(op, BinaryOp::Eq) {
                        RVal::Scalar(eq)
                    } else {
                        RVal::Scalar(self.b.binop_imm(BinOp::Eq, eq, 0))
                    };
                }
                let common = BaseType::promote_numeric(lbase, rbase);
                let RVal::Scalar(a) = self.coerce_rval_base(lv, lbase, common) else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let RVal::Scalar(b) = self.coerce_rval_base(rv, rbase, common) else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let bop = if common.is_real() {
                    match op {
                        BinaryOp::Eq => BinOp::Feq,
                        BinaryOp::Ne => BinOp::Fne,
                        BinaryOp::Lt => BinOp::Flt,
                        BinaryOp::Le => BinOp::Fle,
                        BinaryOp::Gt => BinOp::Fgt,
                        BinaryOp::Ge => BinOp::Fge,
                        _ => unreachable!(),
                    }
                } else {
                    match op {
                        BinaryOp::Eq => BinOp::Eq,
                        BinaryOp::Ne => BinOp::Ne,
                        BinaryOp::Lt => BinOp::Lt,
                        BinaryOp::Le => BinOp::Le,
                        BinaryOp::Gt => BinOp::Gt,
                        BinaryOp::Ge => BinOp::Ge,
                        _ => unreachable!(),
                    }
                };
                return RVal::Scalar(self.b.binop(bop, a, b));
            }
            _ => {}
        }

        // Arithmetic `+`, `-`, `*`, `/`, `**`.
        match res_base {
            BaseType::Integer(k) => {
                let RVal::Scalar(a) = lv else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let RVal::Scalar(b) = rv else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let a64 = self.to_i64(a, lbase);
                let b64 = self.to_i64(b, rbase);
                let r = match op {
                    BinaryOp::Add => self.b.binop(BinOp::Add, a64, b64),
                    BinaryOp::Sub => self.b.binop(BinOp::Sub, a64, b64),
                    BinaryOp::Mul => self.b.binop(BinOp::Mul, a64, b64),
                    BinaryOp::Div => self.b.binop(BinOp::Div, a64, b64),
                    BinaryOp::Power => {
                        let ipow = ensure_ipow(self.m);
                        self.b.call(
                            ipow,
                            alloc::vec![a64, b64],
                            2,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        )
                    }
                    _ => a64,
                };
                let narrowed = match k {
                    1 => self.b.extend(r, LoadKind::I8),
                    2 => self.b.extend(r, LoadKind::I16),
                    4 => self.b.extend(r, LoadKind::I32),
                    _ => r,
                };
                RVal::Scalar(narrowed)
            }
            BaseType::Real(k) => {
                if matches!(op, BinaryOp::Power) && rbase.is_integer() {
                    let RVal::Scalar(a) = lv else {
                        return RVal::Scalar(self.f64_const(0.0));
                    };
                    let RVal::Scalar(e) = rv else {
                        return RVal::Scalar(self.f64_const(1.0));
                    };
                    let af = self.to_f64(a, lbase);
                    let ei = self.to_i64(e, rbase);
                    let rpowi = ensure_rpowi8(self.m);
                    let mut fpm = FpMask::EMPTY;
                    fpm.set(0);
                    let res =
                        self.b
                            .call(rpowi, alloc::vec![af, ei], 2, true, fpm, CallConv::Target);
                    return if k <= 4 {
                        RVal::Scalar(self.b.fp_narrow_to_f32(res))
                    } else {
                        RVal::Scalar(res)
                    };
                }
                if matches!(op, BinaryOp::Power) {
                    let RVal::Scalar(a) = lv else {
                        return RVal::Scalar(self.f64_const(0.0));
                    };
                    let RVal::Scalar(b) = rv else {
                        return RVal::Scalar(self.f64_const(0.0));
                    };
                    let af = self.to_f64(a, lbase);
                    let bf = self.to_f64(b, rbase);
                    let pow_b = self.m.ensure_libc_fn(
                        "pow",
                        &[Ty::Double as i64, Ty::Double as i64],
                        Ty::Double as i64,
                        false,
                    );
                    let mut fpm = FpMask::EMPTY;
                    fpm.set(0);
                    fpm.set(1);
                    let res = self.b.call_ext(pow_b, alloc::vec![af, bf], fpm, true);
                    return if k <= 4 {
                        RVal::Scalar(self.b.fp_narrow_to_f32(res))
                    } else {
                        RVal::Scalar(res)
                    };
                }
                let RVal::Scalar(a) = self.coerce_rval_base(lv, lbase, BaseType::Real(k)) else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let RVal::Scalar(b) = self.coerce_rval_base(rv, rbase, BaseType::Real(k)) else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let bop = match op {
                    BinaryOp::Add => BinOp::Fadd,
                    BinaryOp::Sub => BinOp::Fsub,
                    BinaryOp::Mul => BinOp::Fmul,
                    BinaryOp::Div => BinOp::Fdiv,
                    _ => BinOp::Fadd,
                };
                let r = self.b.binop(bop, a, b);
                let r = if k <= 4 { self.b.mark_f32(r) } else { r };
                RVal::Scalar(r)
            }
            BaseType::Complex(k) => {
                if matches!(op, BinaryOp::Power) && rbase.is_integer() {
                    let RVal::Complex { re, im, .. } =
                        self.coerce_rval_base(lv, lbase, BaseType::CMPLX8)
                    else {
                        return RVal::Complex {
                            re: self.f64_const(0.0),
                            im: self.f64_const(0.0),
                            kind: k,
                        };
                    };
                    let RVal::Scalar(e) = rv else {
                        return RVal::Complex { re, im, kind: k };
                    };
                    let ei = self.to_i64(e, rbase);
                    let out_s = self.b.alloc_synthetic_struct(16, 8);
                    let out_p = self.b.local_addr(out_s);
                    let cpow = ensure_cpowi8(self.m);
                    let mut fpm = FpMask::EMPTY;
                    fpm.set(0);
                    fpm.set(1);
                    self.b.call(
                        cpow,
                        alloc::vec![re, im, ei, out_p],
                        4,
                        false,
                        fpm,
                        CallConv::Target,
                    );
                    let res8 = self.load_rval_from_ptr(out_p, BaseType::CMPLX8, None);
                    return self.coerce_rval_base(res8, BaseType::CMPLX8, BaseType::Complex(k));
                }

                let RVal::Complex { re: ar, im: ai, .. } =
                    self.coerce_rval_base(lv, lbase, BaseType::Complex(k))
                else {
                    return RVal::Complex {
                        re: self.f64_const(0.0),
                        im: self.f64_const(0.0),
                        kind: k,
                    };
                };
                let RVal::Complex { re: br, im: bi, .. } =
                    self.coerce_rval_base(rv, rbase, BaseType::Complex(k))
                else {
                    return RVal::Complex {
                        re: self.f64_const(0.0),
                        im: self.f64_const(0.0),
                        kind: k,
                    };
                };
                let mark = |b: &mut crate::c5::codegen::ssa::build::SsaBuilder, v: ValueId| {
                    if k <= 4 { b.mark_f32(v) } else { v }
                };
                match op {
                    BinaryOp::Add => {
                        let r = self.b.binop(BinOp::Fadd, ar, br);
                        let i = self.b.binop(BinOp::Fadd, ai, bi);
                        RVal::Complex {
                            re: mark(&mut self.b, r),
                            im: mark(&mut self.b, i),
                            kind: k,
                        }
                    }
                    BinaryOp::Sub => {
                        let r = self.b.binop(BinOp::Fsub, ar, br);
                        let i = self.b.binop(BinOp::Fsub, ai, bi);
                        RVal::Complex {
                            re: mark(&mut self.b, r),
                            im: mark(&mut self.b, i),
                            kind: k,
                        }
                    }
                    BinaryOp::Mul => {
                        let t1_raw = self.b.binop(BinOp::Fmul, ar, br);
                        let t1 = mark(&mut self.b, t1_raw);
                        let t2_raw = self.b.binop(BinOp::Fmul, ai, bi);
                        let t2 = mark(&mut self.b, t2_raw);
                        let re_raw = self.b.binop(BinOp::Fsub, t1, t2);
                        let re = mark(&mut self.b, re_raw);
                        let t3_raw = self.b.binop(BinOp::Fmul, ar, bi);
                        let t3 = mark(&mut self.b, t3_raw);
                        let t4_raw = self.b.binop(BinOp::Fmul, ai, br);
                        let t4 = mark(&mut self.b, t4_raw);
                        let im_raw = self.b.binop(BinOp::Fadd, t3, t4);
                        let im = mark(&mut self.b, im_raw);
                        RVal::Complex { re, im, kind: k }
                    }
                    BinaryOp::Div => {
                        let ar8 = if k <= 4 {
                            self.b.fp_widen_to_f64(ar)
                        } else {
                            ar
                        };
                        let ai8 = if k <= 4 {
                            self.b.fp_widen_to_f64(ai)
                        } else {
                            ai
                        };
                        let br8 = if k <= 4 {
                            self.b.fp_widen_to_f64(br)
                        } else {
                            br
                        };
                        let bi8 = if k <= 4 {
                            self.b.fp_widen_to_f64(bi)
                        } else {
                            bi
                        };
                        let out_s = self.b.alloc_synthetic_struct(16, 8);
                        let out_p = self.b.local_addr(out_s);
                        let cdiv = ensure_cdiv8(self.m);
                        let mut fpm = FpMask::EMPTY;
                        for idx in 0..4 {
                            fpm.set(idx);
                        }
                        self.b.call(
                            cdiv,
                            alloc::vec![ar8, ai8, br8, bi8, out_p],
                            5,
                            false,
                            fpm,
                            CallConv::Target,
                        );
                        let res8 = self.load_rval_from_ptr(out_p, BaseType::CMPLX8, None);
                        self.coerce_rval_base(res8, BaseType::CMPLX8, BaseType::Complex(k))
                    }
                    BinaryOp::Power => {
                        let ar8 = if k <= 4 {
                            self.b.fp_widen_to_f64(ar)
                        } else {
                            ar
                        };
                        let ai8 = if k <= 4 {
                            self.b.fp_widen_to_f64(ai)
                        } else {
                            ai
                        };
                        let br8 = if k <= 4 {
                            self.b.fp_widen_to_f64(br)
                        } else {
                            br
                        };
                        let bi8 = if k <= 4 {
                            self.b.fp_widen_to_f64(bi)
                        } else {
                            bi
                        };
                        let tmp_s = self.b.alloc_synthetic_struct(16, 8);
                        let tmp_p = self.b.local_addr(tmp_s);
                        let cpow = super::runtime::ensure_cpow8(self.m);
                        let mut fp4 = FpMask::EMPTY;
                        for bit in 0..4 {
                            fp4.set(bit);
                        }
                        self.b.call(
                            cpow,
                            alloc::vec![ar8, ai8, br8, bi8, tmp_p],
                            5,
                            false,
                            fp4,
                            CallConv::Target,
                        );
                        let res8 = self.load_rval_from_ptr(tmp_p, BaseType::CMPLX8, None);
                        self.coerce_rval_base(res8, BaseType::CMPLX8, BaseType::Complex(k))
                    }
                    _ => RVal::Complex {
                        re: ar,
                        im: ai,
                        kind: k,
                    },
                }
            }
            _ => lv,
        }
    }
}

pub(crate) fn is_null_intrinsic_expr(expr: &HirExpr) -> bool {
    matches!(
        expr.kind,
        HirExprKind::IntrinsicCall {
            kind: IntrinsicFnKind::Null,
            ..
        }
    )
}
