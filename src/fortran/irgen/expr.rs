//! Expression lowering, Fortran array descriptor helpers, N-D scalarization loops,
//! complex arithmetic, character operations, and procedure call marshaling.

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{ArgWidths, BinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;
use crate::c5::token::Ty;

use crate::fortran::ast::{BinaryOp, SubprogramKind, UnaryOp};
use crate::fortran::hir::*;
use crate::fortran::sema::const_eval::write_const_to_bytes;
use crate::fortran::types::*;

use super::runtime::{
    ensure_cdiv8, ensure_cpowi8, ensure_ipow, ensure_rpowi8, ensure_str_cmp, ensure_str_copy,
};
use super::stmt::{FuncIrGen, LocalRep};
use super::{RetAbi, classify_ret_abi, load_store_for_scalar, ret_uses_descriptor};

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

    fn collect_pure_field_chain(expr: &HirExpr) -> Option<(&HirExpr, Vec<(DerivedId, usize)>)> {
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

    fn eval_addr_inner(&mut self, expr: &HirExpr, deref_array_desc: bool) -> Option<ValueId> {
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

    fn spill_expr_addr(&mut self, expr: &HirExpr) -> (ValueId, Option<(ValueId, DerivedId)>) {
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
    fn eval_array_elem_ptr(&mut self, base: &HirExpr, indices: &[HirExpr]) -> ValueId {
        self.eval_array_elem_ptr_with_len(base, indices).0
    }

    fn eval_array_elem_ptr_with_len(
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

    /// Populate an already-allocated contiguous column-major descriptor at `dptr`.
    /// Returns the total element count.
    pub(crate) fn init_contiguous_desc(
        &mut self,
        dptr: ValueId,
        base_ptr: Option<ValueId>,
        esz: ValueId,
        dims: &[(ValueId, ValueId)],
    ) -> ValueId {
        if let Some(bp) = base_ptr {
            self.b.store(dptr, bp, StoreKind::I64);
        }
        let rank_v = self.b.imm(dims.len() as i64);
        self.desc_store_i64(dptr, DESC_OFF_ELEM_SIZE, esz);
        self.desc_store_i64(dptr, DESC_OFF_RANK, rank_v);
        let mut total = self.b.imm(1);
        let mut stride = esz;
        for (d, &(lo, ext)) in dims.iter().enumerate() {
            self.desc_store_i64(dptr, desc_dim_lower_off(d), lo);
            self.desc_store_i64(dptr, desc_dim_extent_off(d), ext);
            self.desc_store_i64(dptr, desc_dim_stride_off(d), stride);
            total = self.b.binop(BinOp::Mul, total, ext);
            stride = self.b.binop(BinOp::Mul, stride, ext);
        }
        total
    }

    pub(crate) fn alloc_contiguous_desc(
        &mut self,
        base_ptr: ValueId,
        esz: ValueId,
        dims: &[(ValueId, ValueId)],
    ) -> ValueId {
        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(dims.len().max(1)) as i64, 8);
        let dptr = self.b.local_addr(dslot);
        self.init_contiguous_desc(dptr, Some(base_ptr), esz, dims);
        dptr
    }

    pub(crate) fn alloc_static_contiguous_desc(
        &mut self,
        base_ptr: ValueId,
        esz: i64,
        dims: &[StaticDim],
    ) -> ValueId {
        let esz_v = self.b.imm(esz);
        let dim_vals: Vec<(ValueId, ValueId)> = dims
            .iter()
            .map(|sd| match sd {
                StaticDim::Const { lower, .. } => (
                    self.b.imm(*lower),
                    self.b.imm(sd.const_extent().unwrap_or(0)),
                ),
                _ => (self.b.imm(1), self.b.imm(0)),
            })
            .collect();
        self.alloc_contiguous_desc(base_ptr, esz_v, &dim_vals)
    }

    /// Element byte size: preserves `0` for `CHARACTER(LEN=0)`, clamps non-character types to `>= 1`.
    pub(crate) fn elem_size_bytes(&self, base: BaseType) -> i64 {
        let raw = self.m.hir.types.base_size_of(base);
        if base.is_character() {
            raw as i64
        } else {
            raw.max(1) as i64
        }
    }

    /// Build a stack Fortran array descriptor describing any local variable array.
    pub(crate) fn build_local_array_desc(&mut self, lid: LocalId) -> ValueId {
        let loc = &self.proc.locals[lid.0 as usize];
        if loc.ty.uses_descriptor() || loc.is_allocatable || loc.is_pointer {
            return self.eval_local_addr(lid);
        }
        if let LocalRep::HostCaptured { capture_idx } = self.local_reps[lid.0 as usize]
            && self.local_has_captured_desc(lid)
        {
            return self.load_host_captured_second_word(capture_idx);
        }
        let rank = loc.ty.rank();
        let base_ptr = self.eval_local_addr(lid);
        let esz = if loc.ty.base.is_character() {
            self.eval_local_char_len(lid)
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
        let mut dims = Vec::with_capacity(rank);
        for d in 0..rank {
            let latched = self.local_dim_slots[lid.0 as usize].get(d).copied();
            let (lo, ext) = if let Some(sd @ StaticDim::Const { lower, .. }) = sdims.get(d) {
                (
                    self.b.imm(*lower),
                    self.b.imm(sd.const_extent().unwrap_or(0)),
                )
            } else if let Some((lo_s, ext_s)) = latched {
                let lv = self.b.load_local(lo_s, LoadKind::I64);
                let ex = ext_s
                    .map(|es| self.b.load_local(es, LoadKind::I64))
                    .unwrap_or_else(|| self.b.imm(0));
                (lv, ex)
            } else if let Some(de) = dim_exprs.get(d) {
                let lv = self.eval_scalar_i64(&de.lower);
                let ex = if let Some(up) = &de.upper {
                    let uv = self.eval_scalar_i64(up);
                    let df = self.b.binop(BinOp::Sub, uv, lv);
                    let raw_ex = self.b.binop_imm(BinOp::Add, df, 1);
                    self.clamp_min_i64(raw_ex, 0)
                } else {
                    self.b.imm(0)
                };
                (lv, ex)
            } else {
                (self.b.imm(1), self.b.imm(0))
            };
            dims.push((lo, ext));
        }
        self.alloc_contiguous_desc(base_ptr, esz, &dims)
    }

    fn build_global_array_desc(&mut self, gid: GlobalId) -> ValueId {
        let g = &self.m.hir.globals[gid.0 as usize];
        let base_ptr = self.eval_global_addr(gid);
        if g.ty.uses_descriptor() || g.is_allocatable || g.is_pointer {
            return base_ptr;
        }
        let esz = self.elem_size_bytes(g.ty.base);
        let sdims =
            g.ty.array
                .as_ref()
                .map(|a| a.dims.clone())
                .unwrap_or_default();
        self.alloc_static_contiguous_desc(base_ptr, esz, &sdims)
    }

    /// Allocate a contiguous temporary array matching the shape of `like_desc` with explicit runtime
    /// element byte size `esz_v`. Returns `(new_desc_ptr, heap_buf_ptr)`.
    pub(crate) fn alloc_temp_array_like_esz(
        &mut self,
        like_desc: ValueId,
        rank: usize,
        esz_v: ValueId,
        zero: bool,
    ) -> (ValueId, ValueId) {
        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(rank) as i64, 8);
        let dptr = self.b.local_addr(dslot);
        let one = self.b.imm(1);
        let dims: Vec<(ValueId, ValueId)> = (0..rank)
            .map(|d| (one, self.desc_load_i64(like_desc, desc_dim_extent_off(d))))
            .collect();
        let total = self.init_contiguous_desc(dptr, None, esz_v, &dims);
        let nbytes = self.b.binop(BinOp::Mul, total, esz_v);
        let buf = if zero {
            self.emit_calloc(nbytes)
        } else {
            self.emit_malloc(nbytes)
        };
        self.b.store(dptr, buf, StoreKind::I64);
        (dptr, buf)
    }

    /// Allocate a contiguous temporary array matching the shape of `like_desc` with element type `base`.
    /// Returns `(new_desc_ptr, heap_buf_ptr)`.
    pub(crate) fn alloc_temp_array_like(
        &mut self,
        like_desc: ValueId,
        rank: usize,
        base: BaseType,
        zero: bool,
    ) -> (ValueId, ValueId) {
        let esz_v = if matches!(
            base,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
        ) {
            self.load_desc_elem_size(like_desc)
        } else if let BaseType::Character(CharLen::Const(n)) = base {
            self.b.imm(n as i64)
        } else {
            self.b
                .imm(self.m.hir.types.base_size_of(base).max(1) as i64)
        };
        let need_zero = zero
            || matches!(
                base,
                BaseType::Derived(did) if self.m.hir.types.derived_has_allocatable(did)
            );
        self.alloc_temp_array_like_esz(like_desc, rank, esz_v, need_zero)
    }

    pub(crate) fn emit_dealloc_derived_components(
        &mut self,
        ptr: ValueId,
        did: DerivedId,
        depth: usize,
    ) {
        if depth >= 16 || !self.m.hir.types.derived_has_allocatable(did) {
            return;
        }
        let dt = self.m.hir.types.get_derived(did).clone();
        for f in &dt.fields {
            if f.is_pointer {
                continue;
            }
            let fptr = if f.offset == 0 {
                ptr
            } else {
                self.b.binop_imm(BinOp::Add, ptr, f.offset as i64)
            };
            if f.is_allocatable {
                let base = self.b.load(fptr, LoadKind::I64);
                let nonnull = self.b.binop_imm(BinOp::Ne, base, 0);
                let free_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(nonnull, free_bb, done_bb);
                self.b.switch_to(free_bb);
                if let BaseType::Derived(sub_did) = f.ty.base
                    && self.m.hir.types.derived_has_allocatable(sub_did)
                {
                    if f.ty.is_array() {
                        let rank = f.ty.rank();
                        self.emit_array_foreach(fptr, rank, |this, elem_p| {
                            this.emit_dealloc_derived_components(elem_p, sub_did, depth + 1);
                        });
                    } else {
                        self.emit_dealloc_derived_components(base, sub_did, depth + 1);
                    }
                }
                self.emit_free(base);
                if f.ty.is_array() {
                    let dsz = desc_size_bytes(f.ty.rank()) as i64;
                    self.b.mzero(fptr, dsz, 8);
                } else if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                    self.b.mzero(fptr, 16, 8);
                } else {
                    let z = self.b.imm(0);
                    self.b.store(fptr, z, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if let BaseType::Derived(sub_did) = f.ty.base
                && self.m.hir.types.derived_has_allocatable(sub_did)
            {
                if let Some(arr) = &f.ty.array
                    && let Some(cnt) = arr.const_len()
                    && cnt > 0
                {
                    let esz = self.m.hir.types.base_size_of(f.ty.base).max(1) as i64;
                    self.emit_counted_stride_loop(cnt, esz, |this, off| {
                        let ep = this.b.binop(BinOp::Add, fptr, off);
                        this.emit_dealloc_derived_components(ep, sub_did, depth + 1);
                    });
                } else if f.ty.is_scalar() {
                    self.emit_dealloc_derived_components(fptr, sub_did, depth + 1);
                }
            }
        }
    }

    /// Allocate `nbytes` on the heap, zero-initializing when `base` contains `ALLOCATABLE` components.
    pub(crate) fn emit_alloc_buf(&mut self, nbytes: ValueId, base: BaseType) -> ValueId {
        if matches!(
            base,
            BaseType::Derived(did) if self.m.hir.types.derived_has_allocatable(did)
        ) {
            self.emit_calloc(nbytes)
        } else {
            self.emit_malloc(nbytes)
        }
    }

    /// Free a temporary array buffer, first deallocating any `ALLOCATABLE` derived components.
    pub(crate) fn emit_free_array_temp(
        &mut self,
        desc_ptr: ValueId,
        owned_buf: ValueId,
        ty: &FType,
    ) {
        self.emit_free_array_temp_raw(desc_ptr, owned_buf, ty.rank(), ty.base);
    }

    pub(crate) fn emit_free_array_temp_raw(
        &mut self,
        desc_ptr: ValueId,
        owned_buf: ValueId,
        rank: usize,
        base: BaseType,
    ) {
        if let BaseType::Derived(did) = base
            && self.m.hir.types.derived_has_allocatable(did)
        {
            let nz = self.b.binop_imm(BinOp::Ne, owned_buf, 0);
            let cl_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(nz, cl_bb, done_bb);
            self.b.switch_to(cl_bb);
            self.emit_array_foreach(desc_ptr, rank, |this, ep| {
                this.emit_dealloc_derived_components(ep, did, 0);
            });
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }
        self.emit_free(owned_buf);
    }

    /// Free a flat heap buffer holding `count` contiguous elements of `base`, deallocating any
    /// derived `ALLOCATABLE` components first.
    pub(crate) fn emit_free_flat_derived_buf(
        &mut self,
        buf: ValueId,
        count: ValueId,
        base: BaseType,
    ) {
        if let BaseType::Derived(did) = base
            && self.m.hir.types.derived_has_allocatable(did)
        {
            let esz = self.m.hir.types.base_size_of(base).max(1) as i64;
            let nz = self.b.binop_imm(BinOp::Ne, buf, 0);
            let cl_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(nz, cl_bb, done_bb);
            self.b.switch_to(cl_bb);
            let i_s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(i_s, z, StoreKind::I64);
            let head = self.b.new_block();
            let body = self.b.new_block();
            self.b.jmp(head);
            self.b.switch_to(head);
            let iv = self.b.load_local(i_s, LoadKind::I64);
            let lt = self.b.binop(BinOp::Lt, iv, count);
            self.b.branch_nonzero(lt, body, done_bb);
            self.b.switch_to(body);
            let off = self.b.binop_imm(BinOp::Mul, iv, esz);
            let ep = self.b.binop(BinOp::Add, buf, off);
            self.emit_dealloc_derived_components(ep, did, 0);
            let ni = self.b.binop_imm(BinOp::Add, iv, 1);
            self.b.store_local(i_s, ni, StoreKind::I64);
            self.b.jmp(head);
            self.b.switch_to(done_bb);
        }
        self.emit_free(buf);
    }

    fn emit_counted_stride_loop(
        &mut self,
        count: usize,
        stride: i64,
        mut body: impl FnMut(&mut Self, ValueId),
    ) {
        let i_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(i_s, z, StoreKind::I64);
        let head = self.b.new_block();
        let bbb = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let iv = self.b.load_local(i_s, LoadKind::I64);
        let lt = self.b.binop_imm(BinOp::Lt, iv, count as i64);
        self.b.branch_nonzero(lt, bbb, exit);
        self.b.switch_to(bbb);
        let off = self.b.binop_imm(BinOp::Mul, iv, stride);
        body(self, off);
        let ni = self.b.binop_imm(BinOp::Add, iv, 1);
        self.b.store_local(i_s, ni, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
    }

    /// Deep-copy derived value with `ALLOCATABLE` components: clone `src` into a temporary
    /// first so sub-component aliasing (`a = a%next`) never reads freed memory, then free
    /// `dst`'s prior allocatables and move the cloned value into `dst`.
    pub(crate) fn emit_deep_copy_derived(&mut self, dst: ValueId, src: ValueId, did: DerivedId) {
        let ne = self.b.binop(BinOp::Ne, dst, src);
        let work_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(ne, work_bb, done_bb);
        self.b.switch_to(work_bb);
        let dt = self.m.hir.types.get_derived(did);
        let sz = dt.size.max(1) as i64;
        let al = dt.align.max(1) as i64;
        let tmp_slot = self.b.alloc_synthetic_struct(sz, al);
        let tmp = self.b.local_addr(tmp_slot);
        self.b.mcpy(tmp, src, sz, al as u32);
        self.emit_clone_derived_allocatables(tmp, src, did, 0);
        self.emit_dealloc_derived_components(dst, did, 0);
        self.b.mcpy(dst, tmp, sz, al as u32);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    pub(crate) fn emit_clone_derived_allocatables(
        &mut self,
        dst: ValueId,
        src: ValueId,
        did: DerivedId,
        depth: usize,
    ) {
        if depth >= 16 || !self.m.hir.types.derived_has_allocatable(did) {
            return;
        }
        let dt = self.m.hir.types.get_derived(did).clone();
        for f in &dt.fields {
            if f.is_pointer {
                continue;
            }
            let f_dst = if f.offset == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, f.offset as i64)
            };
            let f_src = if f.offset == 0 {
                src
            } else {
                self.b.binop_imm(BinOp::Add, src, f.offset as i64)
            };
            if f.is_allocatable {
                let sptr = self.b.load(f_src, LoadKind::I64);
                let nonnull = self.b.binop_imm(BinOp::Ne, sptr, 0);
                let clone_bb = self.b.new_block();
                let next_bb = self.b.new_block();
                self.b.branch_nonzero(nonnull, clone_bb, next_bb);
                self.b.switch_to(clone_bb);
                if f.ty.is_array() {
                    let rank = f.ty.rank();
                    let esz = self.load_desc_elem_size(f_src);
                    let dims: Vec<(ValueId, ValueId)> = (0..rank)
                        .map(|d| {
                            (
                                self.desc_load_i64(f_src, desc_dim_lower_off(d)),
                                self.desc_load_i64(f_src, desc_dim_extent_off(d)),
                            )
                        })
                        .collect();
                    let total = self.init_contiguous_desc(f_dst, None, esz, &dims);
                    let nbytes = self.b.binop(BinOp::Mul, total, esz);
                    let nbuf = self.emit_calloc(nbytes);
                    self.b.store(f_dst, nbuf, StoreKind::I64);
                    if let BaseType::Derived(sub_did) = f.ty.base
                        && self.m.hir.types.derived_has_allocatable(sub_did)
                    {
                        self.emit_array_zip2(f_dst, f_src, rank, |this, lp, rp| {
                            let s = this.m.hir.types.get_derived(sub_did);
                            let ssz = s.size.max(1) as i64;
                            let sal = s.align.max(1) as u32;
                            this.b.mcpy(lp, rp, ssz, sal);
                            this.emit_clone_derived_allocatables(lp, rp, sub_did, depth + 1);
                        });
                    } else {
                        self.emit_array_zip2(f_dst, f_src, rank, |this, lp, rp| {
                            this.emit_guarded_memcpy(lp, rp, esz);
                        });
                    }
                } else if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                    let slen_p = self.b.binop_imm(BinOp::Add, f_src, 8);
                    let slen = self.b.load(slen_p, LoadKind::I64);
                    let sz = self.b.binop_imm(BinOp::Add, slen, 1);
                    let nbuf = self.emit_calloc(sz);
                    self.emit_guarded_memcpy(nbuf, sptr, slen);
                    self.b.store(f_dst, nbuf, StoreKind::I64);
                    let dlen_p = self.b.binop_imm(BinOp::Add, f_dst, 8);
                    self.b.store(dlen_p, slen, StoreKind::I64);
                } else {
                    let sz = self.m.hir.types.base_size_of(f.ty.base).max(1) as i64;
                    let sz_v = self.b.imm(sz);
                    let nbuf = self.emit_calloc(sz_v);
                    self.emit_guarded_memcpy(nbuf, sptr, sz_v);
                    if let BaseType::Derived(sub_did) = f.ty.base
                        && self.m.hir.types.derived_has_allocatable(sub_did)
                    {
                        self.emit_clone_derived_allocatables(nbuf, sptr, sub_did, depth + 1);
                    }
                    self.b.store(f_dst, nbuf, StoreKind::I64);
                }
                self.b.jmp(next_bb);
                self.b.switch_to(next_bb);
            } else if let BaseType::Derived(sub_did) = f.ty.base
                && self.m.hir.types.derived_has_allocatable(sub_did)
            {
                if let Some(arr) = &f.ty.array
                    && let Some(cnt) = arr.const_len()
                    && cnt > 0
                {
                    let esz = self.m.hir.types.base_size_of(f.ty.base).max(1) as i64;
                    self.emit_counted_stride_loop(cnt, esz, |this, off| {
                        let dp = this.b.binop(BinOp::Add, f_dst, off);
                        let sp = this.b.binop(BinOp::Add, f_src, off);
                        this.emit_clone_derived_allocatables(dp, sp, sub_did, depth + 1);
                    });
                } else if f.ty.is_scalar() {
                    self.emit_clone_derived_allocatables(f_dst, f_src, sub_did, depth + 1);
                }
            }
        }
    }

    pub(crate) fn alloc_zero_temp_array(
        &mut self,
        like_desc: ValueId,
        rank: usize,
        base: BaseType,
    ) -> (ValueId, ValueId) {
        self.alloc_temp_array_like(like_desc, rank, base, true)
    }

    pub(crate) fn clone_array_to_temp(
        &mut self,
        src_desc: ValueId,
        rank: usize,
        base: BaseType,
    ) -> (ValueId, ValueId) {
        let esz = self.load_desc_elem_size(src_desc);
        let (dst_desc, buf) = if base.is_character() {
            self.alloc_temp_array_like_esz(src_desc, rank, esz, false)
        } else {
            self.alloc_temp_array_like(src_desc, rank, base, false)
        };
        self.emit_array_zip2(dst_desc, src_desc, rank, |this, dptr, sptr| {
            let rv = this.load_rval_from_ptr(sptr, base, Some(esz));
            this.store_rval_to_ptr(dptr, &rv, base, Some(esz));
        });
        (dst_desc, buf)
    }

    /// Recursively iterate over `exts` (outermost `exts.len()-1` down to `0`),
    /// advancing each pointer stream in `bases` by its corresponding per-dim `strides`.
    pub(crate) fn emit_nd_strided_loop(
        &mut self,
        exts: &[ValueId],
        bases: &[ValueId],
        strides: &[&[ValueId]],
        mut body: impl FnMut(&mut Self, &[ValueId]),
    ) {
        fn rec<'a, 'm>(
            this: &mut FuncIrGen<'a, 'm>,
            d: usize,
            cur_ptrs: &[ValueId],
            exts: &[ValueId],
            strides: &[&[ValueId]],
            body: &mut impl FnMut(&mut FuncIrGen<'a, 'm>, &[ValueId]),
        ) {
            let i_s = this.b.alloc_synthetic_local();
            let z = this.b.imm(0);
            this.b.store_local(i_s, z, StoreKind::I64);
            let p_slots: Vec<i64> = cur_ptrs
                .iter()
                .map(|&p| {
                    let s = this.b.alloc_synthetic_local();
                    this.b.store_local(s, p, StoreKind::I64);
                    s
                })
                .collect();
            let head = this.b.new_block();
            let body_bb = this.b.new_block();
            let exit = this.b.new_block();
            this.b.jmp(head);

            this.b.switch_to(head);
            let iv = this.b.load_local(i_s, LoadKind::I64);
            let lt = this.b.binop(BinOp::Lt, iv, exts[d]);
            this.b.branch_nonzero(lt, body_bb, exit);

            this.b.switch_to(body_bb);
            let loaded: Vec<ValueId> = p_slots
                .iter()
                .map(|&s| this.b.load_local(s, LoadKind::I64))
                .collect();
            if d == 0 {
                body(this, &loaded);
            } else {
                rec(this, d - 1, &loaded, exts, strides, body);
            }
            for (k, &s) in p_slots.iter().enumerate() {
                let p2 = this.b.load_local(s, LoadKind::I64);
                let np = this.b.binop(BinOp::Add, p2, strides[k][d]);
                this.b.store_local(s, np, StoreKind::I64);
            }
            let cur_i = this.b.load_local(i_s, LoadKind::I64);
            let ni = this.b.binop_imm(BinOp::Add, cur_i, 1);
            this.b.store_local(i_s, ni, StoreKind::I64);
            this.b.jmp(head);

            this.b.switch_to(exit);
        }
        if exts.is_empty() {
            body(self, bases);
        } else {
            rec(self, exts.len() - 1, bases, exts, strides, &mut body);
        }
    }

    /// Column-major N-dimensional lockstep loop over `N` conforming array descriptors
    /// (`d = rank-1` outermost, `d = 0` innermost).
    pub(crate) fn emit_array_zip_n<const N: usize>(
        &mut self,
        descs: [ValueId; N],
        rank: usize,
        mut body: impl FnMut(&mut Self, [ValueId; N]),
    ) {
        if rank == 0 {
            return;
        }
        let bases: Vec<ValueId> = descs
            .iter()
            .map(|&dp| self.b.load(dp, LoadKind::I64))
            .collect();
        let extents: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(descs[0], desc_dim_extent_off(d)))
            .collect();
        let per_desc_strides: Vec<Vec<ValueId>> = descs
            .iter()
            .map(|&dp| {
                (0..rank)
                    .map(|d| self.desc_load_i64(dp, desc_dim_stride_off(d)))
                    .collect()
            })
            .collect();
        let stride_refs: Vec<&[ValueId]> = per_desc_strides.iter().map(Vec::as_slice).collect();
        self.emit_nd_strided_loop(&extents, &bases, &stride_refs, |this, ptrs| {
            let sp = this.save_alloca_stack();
            let arr: [ValueId; N] = core::array::from_fn(|k| ptrs[k]);
            body(this, arr);
            this.restore_alloca_stack(sp);
        });
    }

    pub(crate) fn emit_array_foreach(
        &mut self,
        desc: ValueId,
        rank: usize,
        mut body: impl FnMut(&mut Self, ValueId),
    ) {
        self.emit_array_zip_n([desc], rank, |this, [p]| body(this, p));
    }

    /// Load an i64 field at byte offset `off` from an array descriptor pointer.
    pub(crate) fn desc_load_i64(&mut self, desc: ValueId, off: i64) -> ValueId {
        let p = self.b.binop_imm(BinOp::Add, desc, off);
        self.b.load(p, LoadKind::I64)
    }

    /// Store an i64 field at byte offset `off` into an array descriptor pointer.
    pub(crate) fn desc_store_i64(&mut self, desc: ValueId, off: i64, val: ValueId) {
        let p = self.b.binop_imm(BinOp::Add, desc, off);
        self.b.store(p, val, StoreKind::I64);
    }

    pub(crate) fn emit_array_zip2(
        &mut self,
        desc_a: ValueId,
        desc_b: ValueId,
        rank: usize,
        mut body: impl FnMut(&mut Self, ValueId, ValueId),
    ) {
        self.emit_array_zip_n([desc_a, desc_b], rank, |this, [pa, pb]| body(this, pa, pb));
    }

    pub(crate) fn emit_array_zip3(
        &mut self,
        desc_a: ValueId,
        desc_b: ValueId,
        desc_c: ValueId,
        rank: usize,
        mut body: impl FnMut(&mut Self, ValueId, ValueId, ValueId),
    ) {
        self.emit_array_zip_n([desc_a, desc_b, desc_c], rank, |this, [pa, pb, pc]| {
            body(this, pa, pb, pc)
        });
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

    fn eval_scalar_binary(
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

    fn eval_array_unary(&mut self, op: &UnaryOp, inner: &HirExpr, res_ty: &FType) -> RVal {
        let RVal::Array {
            desc_ptr: sdesc,
            owned_buf: sown,
        } = self.eval_expr(inner)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let rank = res_ty.rank();
        let (ddesc, dbuf) = self.alloc_temp_array_like(sdesc, rank, res_ty.base, false);
        let ibase = inner.ty.base;
        let rbase = res_ty.base;
        self.emit_array_zip2(ddesc, sdesc, rank, |this, dp, sp| {
            let rv = this.load_rval_from_ptr(sp, ibase, None);
            let out = this.eval_scalar_unary(op, rv, ibase);
            this.store_rval_to_ptr(dp, &out, rbase, None);
        });
        if let Some(ob) = sown {
            self.emit_free(ob);
        }
        RVal::Array {
            desc_ptr: ddesc,
            owned_buf: Some(dbuf),
        }
    }

    pub(crate) fn eval_array_binary(
        &mut self,
        op: &BinaryOp,
        lhs: &HirExpr,
        rhs: &HirExpr,
        res_ty: &FType,
        mask: Option<(ValueId, LoadKind)>,
    ) -> RVal {
        let rank = res_ty.rank();
        let lbase = lhs.ty.base;
        let rbase = rhs.ty.base;
        let res_base = res_ty.base;
        let need_zero = mask.is_some();

        match (lhs.ty.is_array(), rhs.ty.is_array()) {
            (true, true) => {
                let RVal::Array {
                    desc_ptr: ldesc,
                    owned_buf: lown,
                } = self.eval_where_expr(lhs, mask)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let RVal::Array {
                    desc_ptr: rdesc,
                    owned_buf: rown,
                } = self.eval_where_expr(rhs, mask)
                else {
                    if let Some(ob) = lown {
                        self.emit_free(ob);
                    }
                    return RVal::Scalar(self.b.imm(0));
                };
                let lesz = self.load_desc_elem_size(ldesc);
                let resz = self.load_desc_elem_size(rdesc);
                let (ddesc, dbuf) = if matches!(op, BinaryOp::Concat) {
                    let out_esz = self.b.binop(BinOp::Add, lesz, resz);
                    self.alloc_temp_array_like_esz(ldesc, rank, out_esz, need_zero)
                } else {
                    self.alloc_temp_array_like(ldesc, rank, res_base, need_zero)
                };
                let out_esz = self.load_desc_elem_size(ddesc);
                if let Some((mdesc, mlk)) = mask {
                    self.emit_array_zip_n(
                        [ddesc, mdesc, ldesc, rdesc],
                        rank,
                        |this, [dp, mp, lp, rp]| {
                            let mv = this.b.load(mp, mlk);
                            this.emit_if_present(Some(mv), |t2| {
                                let lv = t2.load_rval_from_ptr(lp, lbase, Some(lesz));
                                let rv = t2.load_rval_from_ptr(rp, rbase, Some(resz));
                                let out =
                                    t2.apply_scalar_binary(op, lv, lbase, rv, rbase, res_base);
                                t2.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                            });
                        },
                    );
                } else {
                    self.emit_array_zip3(ddesc, ldesc, rdesc, rank, |this, dp, lp, rp| {
                        let lv = this.load_rval_from_ptr(lp, lbase, Some(lesz));
                        let rv = this.load_rval_from_ptr(rp, rbase, Some(resz));
                        let out = this.apply_scalar_binary(op, lv, lbase, rv, rbase, res_base);
                        this.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                    });
                }
                if let Some(ob) = lown {
                    self.emit_free(ob);
                }
                if let Some(ob) = rown {
                    self.emit_free(ob);
                }
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(dbuf),
                }
            }
            (true, false) => {
                let RVal::Array {
                    desc_ptr: ldesc,
                    owned_buf: lown,
                } = self.eval_where_expr(lhs, mask)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let rv_scalar = self.eval_expr(rhs);
                let lesz = self.load_desc_elem_size(ldesc);
                let (ddesc, dbuf) = if matches!(op, BinaryOp::Concat)
                    && let RVal::Char { len: rlen, .. } = rv_scalar
                {
                    let out_esz = self.b.binop(BinOp::Add, lesz, rlen);
                    self.alloc_temp_array_like_esz(ldesc, rank, out_esz, need_zero)
                } else {
                    self.alloc_temp_array_like(ldesc, rank, res_base, need_zero)
                };
                let out_esz = self.load_desc_elem_size(ddesc);
                if let Some((mdesc, mlk)) = mask {
                    self.emit_array_zip_n([ddesc, mdesc, ldesc], rank, |this, [dp, mp, lp]| {
                        let mv = this.b.load(mp, mlk);
                        this.emit_if_present(Some(mv), |t2| {
                            let lv = t2.load_rval_from_ptr(lp, lbase, Some(lesz));
                            let out = t2.apply_scalar_binary(
                                op,
                                lv,
                                lbase,
                                rv_scalar.clone(),
                                rbase,
                                res_base,
                            );
                            t2.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                        });
                    });
                } else {
                    self.emit_array_zip2(ddesc, ldesc, rank, |this, dp, lp| {
                        let lv = this.load_rval_from_ptr(lp, lbase, Some(lesz));
                        let out = this.apply_scalar_binary(
                            op,
                            lv,
                            lbase,
                            rv_scalar.clone(),
                            rbase,
                            res_base,
                        );
                        this.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                    });
                }
                if let Some(ob) = lown {
                    self.emit_free(ob);
                }
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(dbuf),
                }
            }
            (false, true) => {
                let lv_scalar = self.eval_expr(lhs);
                let RVal::Array {
                    desc_ptr: rdesc,
                    owned_buf: rown,
                } = self.eval_where_expr(rhs, mask)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let resz = self.load_desc_elem_size(rdesc);
                let (ddesc, dbuf) = if matches!(op, BinaryOp::Concat)
                    && let RVal::Char { len: llen, .. } = lv_scalar
                {
                    let out_esz = self.b.binop(BinOp::Add, llen, resz);
                    self.alloc_temp_array_like_esz(rdesc, rank, out_esz, need_zero)
                } else {
                    self.alloc_temp_array_like(rdesc, rank, res_base, need_zero)
                };
                let out_esz = self.load_desc_elem_size(ddesc);
                if let Some((mdesc, mlk)) = mask {
                    self.emit_array_zip_n([ddesc, mdesc, rdesc], rank, |this, [dp, mp, rp]| {
                        let mv = this.b.load(mp, mlk);
                        this.emit_if_present(Some(mv), |t2| {
                            let rv = t2.load_rval_from_ptr(rp, rbase, Some(resz));
                            let out = t2.apply_scalar_binary(
                                op,
                                lv_scalar.clone(),
                                lbase,
                                rv,
                                rbase,
                                res_base,
                            );
                            t2.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                        });
                    });
                } else {
                    self.emit_array_zip2(ddesc, rdesc, rank, |this, dp, rp| {
                        let rv = this.load_rval_from_ptr(rp, rbase, Some(resz));
                        let out = this.apply_scalar_binary(
                            op,
                            lv_scalar.clone(),
                            lbase,
                            rv,
                            rbase,
                            res_base,
                        );
                        this.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                    });
                }
                if let Some(ob) = rown {
                    self.emit_free(ob);
                }
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(dbuf),
                }
            }
            (false, false) => self.eval_scalar_binary(op, lhs, rhs, res_base),
        }
    }

    fn eval_triplet_section(
        &mut self,
        start: Option<&HirExpr>,
        end: Option<&HirExpr>,
        stride: Option<&HirExpr>,
        s_lo: ValueId,
        s_ex: ValueId,
        is_assumed_size_last: bool,
    ) -> (ValueId, ValueId, ValueId) {
        let s_sum = self.b.binop(BinOp::Add, s_lo, s_ex);
        let s_hi = self.b.binop_imm(BinOp::Sub, s_sum, 1);
        let step = stride
            .map(|e| self.eval_scalar_i64(e))
            .unwrap_or_else(|| self.b.imm(1));
        let lo = start.map(|e| self.eval_scalar_i64(e)).unwrap_or(s_lo);
        let hi = end.map(|e| self.eval_scalar_i64(e)).unwrap_or(s_hi);
        let raw_ext = self.emit_trip_count_i64(lo, hi, step);
        let ext = if is_assumed_size_last {
            raw_ext
        } else {
            let non_empty = self.b.binop_imm(BinOp::Gt, s_ex, 0);
            self.b.binop(BinOp::Mul, raw_ext, non_empty)
        };
        (lo, step, ext)
    }

    fn emit_array_substring_shift(
        &mut self,
        base_ptr: ValueId,
        old_len: ValueId,
        start: Option<&HirExpr>,
        end: Option<&HirExpr>,
    ) -> (ValueId, ValueId) {
        let lo = start
            .map(|e| self.eval_scalar_i64(e))
            .unwrap_or_else(|| self.b.imm(1));
        let hi = end.map(|e| self.eval_scalar_i64(e)).unwrap_or(old_len);
        let diff = self.b.binop(BinOp::Sub, hi, lo);
        let raw_len = self.b.binop_imm(BinOp::Add, diff, 1);
        let final_len = self.clamp_min_i64(raw_len, 0);
        let nb_s = self.b.alloc_synthetic_local();
        self.b.store_local(nb_s, base_ptr, StoreKind::I64);
        let nz = self.b.binop_imm(BinOp::Gt, final_len, 0);
        let sh_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(nz, sh_bb, done_bb);
        self.b.switch_to(sh_bb);
        let off = self.b.binop_imm(BinOp::Sub, lo, 1);
        let shifted = self.b.binop(BinOp::Add, base_ptr, off);
        self.b.store_local(nb_s, shifted, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        (self.b.load_local(nb_s, LoadKind::I64), final_len)
    }

    pub(crate) fn find_vector_subscript<'e>(&self, expr: &'e HirExpr) -> Option<VecSubMatch<'e>> {
        match &expr.kind {
            HirExprKind::ArraySection { base, subscripts }
                if subscripts
                    .iter()
                    .any(|s| matches!(s, HirSubscript::Vector(_))) =>
            {
                Some(VecSubMatch {
                    base,
                    subscripts,
                    projs: Vec::new(),
                })
            }
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } if base.ty.is_array() => {
                let mut m = self.find_vector_subscript(base)?;
                let f = &self.m.hir.types.get_derived(*derived_id).fields[*field_idx];
                m.projs.push(VecSubProj::Field {
                    offset: f.offset as i64,
                    elem_base: f.ty.base,
                });
                Some(m)
            }
            HirExprKind::Substring { base, start, end } if base.ty.is_array() => {
                let mut m = self.find_vector_subscript(base)?;
                m.projs.push(VecSubProj::Substring {
                    start: start.as_deref(),
                    end: end.as_deref(),
                });
                Some(m)
            }
            _ => None,
        }
    }

    pub(crate) fn prepare_vector_section(
        &mut self,
        vm: &VecSubMatch<'_>,
        snapshot_indices: bool,
    ) -> Option<VecSubSection> {
        let RVal::Array {
            desc_ptr: sdesc,
            owned_buf: sown,
        } = self.eval_expr(vm.base)
        else {
            return None;
        };
        let mut esz = self.load_desc_elem_size(sdesc);
        let mut src_base = self.b.load(sdesc, LoadKind::I64);
        let mut out_dims: Vec<VecSubDim> = Vec::new();
        let mut owns: Vec<ValueId> = Vec::new();
        let mut array_owns: Vec<(ValueId, ValueId, FType)> = Vec::new();
        if let Some(ob) = sown {
            array_owns.push((sdesc, ob, vm.base.ty.clone()));
        }

        let is_assumed_size = vm
            .base
            .ty
            .array
            .as_ref()
            .is_some_and(|a| a.kind == ArrayKind::AssumedSize);
        for (d, sub) in vm.subscripts.iter().enumerate() {
            let s_lo = self.desc_load_i64(sdesc, desc_dim_lower_off(d));
            let s_ex = self.desc_load_i64(sdesc, desc_dim_extent_off(d));
            let s_st = self.desc_load_i64(sdesc, desc_dim_stride_off(d));
            let is_assumed_size_last = is_assumed_size && d + 1 == vm.subscripts.len();

            match sub {
                HirSubscript::Scalar(se) => {
                    let iv = self.eval_scalar_i64(se);
                    let delta = self.b.binop(BinOp::Sub, iv, s_lo);
                    let boff = self.b.binop(BinOp::Mul, delta, s_st);
                    src_base = self.b.binop(BinOp::Add, src_base, boff);
                }
                HirSubscript::Triplet { start, end, stride } => {
                    let (lo, step, ext) = self.eval_triplet_section(
                        start.as_deref(),
                        end.as_deref(),
                        stride.as_deref(),
                        s_lo,
                        s_ex,
                        is_assumed_size_last,
                    );
                    out_dims.push(VecSubDim::Triplet {
                        s_lo,
                        s_st,
                        lo,
                        step,
                        ext,
                    });
                }
                HirSubscript::Vector(idx_e) => {
                    let RVal::Array {
                        desc_ptr: idesc,
                        owned_buf: iown,
                    } = self.eval_expr(idx_e)
                    else {
                        continue;
                    };
                    let (idesc, iown) = if snapshot_indices && iown.is_none() {
                        let (sd, sb) = self.clone_array_to_temp(idesc, 1, idx_e.ty.base);
                        (sd, Some(sb))
                    } else {
                        (idesc, iown)
                    };
                    if let Some(ob) = iown {
                        owns.push(ob);
                    }
                    let ibase = self.b.load(idesc, LoadKind::I64);
                    let raw_ext = self.desc_load_i64(idesc, desc_dim_extent_off(0));
                    let ext = if is_assumed_size_last {
                        raw_ext
                    } else {
                        let non_empty = self.b.binop_imm(BinOp::Gt, s_ex, 0);
                        self.b.binop(BinOp::Mul, raw_ext, non_empty)
                    };
                    let istride = self.desc_load_i64(idesc, desc_dim_stride_off(0));
                    out_dims.push(VecSubDim::Vector {
                        s_lo,
                        s_st,
                        ibase,
                        istride,
                        idx_base: idx_e.ty.base,
                        ext,
                    });
                }
            }
        }
        for proj in &vm.projs {
            match proj {
                VecSubProj::Field { offset, elem_base } => {
                    if *offset != 0 {
                        src_base = self.b.binop_imm(BinOp::Add, src_base, *offset);
                    }
                    esz = self.b.imm(self.elem_size_bytes(*elem_base));
                }
                VecSubProj::Substring { start, end } => {
                    let (nb, nl) = self.emit_array_substring_shift(src_base, esz, *start, *end);
                    src_base = nb;
                    esz = nl;
                }
            }
        }
        Some(VecSubSection {
            base_ptr: src_base,
            esz,
            dims: out_dims,
            owns,
            array_owns,
        })
    }

    fn emit_vector_dim_step(&mut self, dim: &VecSubDim, cur_ptr: ValueId, iv: ValueId) -> ValueId {
        match *dim {
            VecSubDim::Triplet {
                s_lo,
                s_st,
                lo,
                step,
                ..
            } => {
                let off_i = self.b.binop(BinOp::Mul, iv, step);
                let idx = self.b.binop(BinOp::Add, lo, off_i);
                let delta = self.b.binop(BinOp::Sub, idx, s_lo);
                let boff = self.b.binop(BinOp::Mul, delta, s_st);
                self.b.binop(BinOp::Add, cur_ptr, boff)
            }
            VecSubDim::Vector {
                s_lo,
                s_st,
                ibase,
                istride,
                idx_base,
                ..
            } => {
                let ioff = self.b.binop(BinOp::Mul, iv, istride);
                let ip = self.b.binop(BinOp::Add, ibase, ioff);
                let (ilk, _, _, _, _) = load_store_for_scalar(idx_base);
                let raw_i = self.b.load(ip, ilk);
                let idx64 = self.to_i64(raw_i, idx_base);
                let delta = self.b.binop(BinOp::Sub, idx64, s_lo);
                let boff = self.b.binop(BinOp::Mul, delta, s_st);
                self.b.binop(BinOp::Add, cur_ptr, boff)
            }
        }
    }

    pub(crate) fn emit_vector_section_loop(
        &mut self,
        dims: &[VecSubDim],
        cur_src: ValueId,
        mut on_elem: impl FnMut(&mut Self, ValueId),
    ) {
        fn rec<'a, 'm>(
            this: &mut FuncIrGen<'a, 'm>,
            d: usize,
            dims: &[VecSubDim],
            cur_src: ValueId,
            on_elem: &mut impl FnMut(&mut FuncIrGen<'a, 'm>, ValueId),
        ) {
            let i_s = this.b.alloc_synthetic_local();
            let z = this.b.imm(0);
            this.b.store_local(i_s, z, StoreKind::I64);
            let head = this.b.new_block();
            let body = this.b.new_block();
            let exit = this.b.new_block();
            this.b.jmp(head);

            this.b.switch_to(head);
            let iv = this.b.load_local(i_s, LoadKind::I64);
            let lt = this.b.binop(BinOp::Lt, iv, dims[d].ext());
            this.b.branch_nonzero(lt, body, exit);

            this.b.switch_to(body);
            let elem_ptr = this.emit_vector_dim_step(&dims[d], cur_src, iv);
            if d == 0 {
                let sp = this.save_alloca_stack();
                on_elem(this, elem_ptr);
                this.restore_alloca_stack(sp);
            } else {
                rec(this, d - 1, dims, elem_ptr, on_elem);
            }
            let ni = this.b.binop_imm(BinOp::Add, iv, 1);
            this.b.store_local(i_s, ni, StoreKind::I64);
            this.b.jmp(head);

            this.b.switch_to(exit);
        }
        if !dims.is_empty() {
            rec(self, dims.len() - 1, dims, cur_src, &mut on_elem);
        }
    }

    /// Gather elements of a prepared vector-subscript section into a freshly allocated contiguous temp.
    pub(crate) fn gather_vector_section_to_temp(
        &mut self,
        sec: &VecSubSection,
        elem_base: BaseType,
    ) -> (ValueId, ValueId) {
        let out_rank = sec.dims.len().max(1);
        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(out_rank) as i64, 8);
        let ddesc = self.b.local_addr(dslot);
        let one = self.b.imm(1);
        let dim_pairs: Vec<(ValueId, ValueId)> =
            sec.dims.iter().map(|od| (one, od.ext())).collect();
        let esz = sec.esz;
        let total = self.init_contiguous_desc(ddesc, None, esz, &dim_pairs);
        let nbytes = self.b.binop(BinOp::Mul, total, esz);
        let dbuf = self.emit_alloc_buf(nbytes, elem_base);
        self.b.store(ddesc, dbuf, StoreKind::I64);

        let dst_s = self.b.alloc_synthetic_local();
        self.b.store_local(dst_s, dbuf, StoreKind::I64);
        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_src| {
            let dp = this.b.load_local(dst_s, LoadKind::I64);
            let rv = this.load_rval_from_ptr(elem_src, elem_base, Some(esz));
            this.store_rval_to_ptr(dp, &rv, elem_base, Some(esz));
            let ndp = this.b.binop(BinOp::Add, dp, esz);
            this.b.store_local(dst_s, ndp, StoreKind::I64);
        });
        (ddesc, dbuf)
    }

    /// Scatter elements from a (possibly strided) descriptor `src_desc` into a prepared
    /// vector-subscripted destination `sec`, honoring strides on `src_desc` and optional `mask`.
    pub(crate) fn emit_scatter_desc_to_vector_section(
        &mut self,
        sec: VecSubSection,
        src_desc: ValueId,
        src_base_ty: BaseType,
        dst_base_ty: BaseType,
        mask: Option<(ValueId, LoadKind)>,
    ) {
        let rank = sec.dims.len();
        if rank == 0 {
            self.free_vector_section(sec);
            return;
        }
        let src_base = self.b.load(src_desc, LoadKind::I64);
        let src_esz = self.load_desc_elem_size(src_desc);
        let src_strides: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(src_desc, desc_dim_stride_off(d)))
            .collect();
        let mask_info = mask.map(|(mdesc, mlk)| {
            let m_base = self.b.load(mdesc, LoadKind::I64);
            let m_strides: Vec<ValueId> = (0..rank)
                .map(|d| self.desc_load_i64(mdesc, desc_dim_stride_off(d)))
                .collect();
            (m_base, m_strides, mlk)
        });
        #[allow(clippy::too_many_arguments)]
        fn rec<'a, 'm>(
            this: &mut FuncIrGen<'a, 'm>,
            d: usize,
            dims: &[VecSubDim],
            cur_dst: ValueId,
            cur_src: ValueId,
            src_strides: &[ValueId],
            src_esz: ValueId,
            dst_esz: ValueId,
            src_base_ty: BaseType,
            dst_base_ty: BaseType,
            cur_m: Option<(ValueId, &[ValueId], LoadKind)>,
        ) {
            let i_s = this.b.alloc_synthetic_local();
            let z = this.b.imm(0);
            this.b.store_local(i_s, z, StoreKind::I64);
            let head = this.b.new_block();
            let body = this.b.new_block();
            let exit = this.b.new_block();
            this.b.jmp(head);

            this.b.switch_to(head);
            let iv = this.b.load_local(i_s, LoadKind::I64);
            let lt = this.b.binop(BinOp::Lt, iv, dims[d].ext());
            this.b.branch_nonzero(lt, body, exit);

            this.b.switch_to(body);
            let dst_ptr = this.emit_vector_dim_step(&dims[d], cur_dst, iv);
            let s_off = this.b.binop(BinOp::Mul, iv, src_strides[d]);
            let src_ptr = this.b.binop(BinOp::Add, cur_src, s_off);
            let next_m = cur_m.map(|(mp, msts, mlk)| {
                let m_off = this.b.binop(BinOp::Mul, iv, msts[d]);
                (this.b.binop(BinOp::Add, mp, m_off), msts, mlk)
            });

            if d == 0 {
                let sp = this.save_alloca_stack();
                let skip_bb = next_m.map(|(mp, _, mlk)| {
                    let mv = this.b.load(mp, mlk);
                    let do_bb = this.b.new_block();
                    let sk_bb = this.b.new_block();
                    this.b.branch_nonzero(mv, do_bb, sk_bb);
                    this.b.switch_to(do_bb);
                    sk_bb
                });
                let rv = this.load_rval_from_ptr(src_ptr, src_base_ty, Some(src_esz));
                let rv = this.coerce_rval_base(rv, src_base_ty, dst_base_ty);
                this.store_rval_to_ptr(dst_ptr, &rv, dst_base_ty, Some(dst_esz));
                if let Some(sk) = skip_bb {
                    this.b.jmp(sk);
                    this.b.switch_to(sk);
                }
                this.restore_alloca_stack(sp);
            } else {
                rec(
                    this,
                    d - 1,
                    dims,
                    dst_ptr,
                    src_ptr,
                    src_strides,
                    src_esz,
                    dst_esz,
                    src_base_ty,
                    dst_base_ty,
                    next_m,
                );
            }
            let ni = this.b.binop_imm(BinOp::Add, iv, 1);
            this.b.store_local(i_s, ni, StoreKind::I64);
            this.b.jmp(head);

            this.b.switch_to(exit);
        }
        let m_arg = mask_info
            .as_ref()
            .map(|(mb, msts, mlk)| (*mb, msts.as_slice(), *mlk));
        rec(
            self,
            rank - 1,
            &sec.dims,
            sec.base_ptr,
            src_base,
            &src_strides,
            src_esz,
            sec.esz,
            src_base_ty,
            dst_base_ty,
            m_arg,
        );
        self.free_vector_section(sec);
    }

    pub(crate) fn free_vector_section(&mut self, sec: VecSubSection) {
        for (d, ob, ty) in sec.array_owns {
            self.emit_free_array_temp(d, ob, &ty);
        }
        for ob in sec.owns {
            self.emit_free(ob);
        }
    }

    fn eval_array_section(
        &mut self,
        base: &HirExpr,
        subscripts: &[HirSubscript],
        res_ty: &FType,
    ) -> RVal {
        // Any vector subscript requires materialization into a contiguous temporary array
        // (supports arbitrary rank and mixed scalar, triplet, and vector subscripts).
        let has_vector = subscripts
            .iter()
            .any(|s| matches!(s, HirSubscript::Vector(_)));
        if has_vector {
            let vm = VecSubMatch {
                base,
                subscripts,
                projs: Vec::new(),
            };
            let Some(sec) = self.prepare_vector_section(&vm, false) else {
                return RVal::Scalar(self.b.imm(0));
            };
            let (ddesc, dbuf) = self.gather_vector_section_to_temp(&sec, res_ty.base);
            self.free_vector_section(sec);
            return RVal::Array {
                desc_ptr: ddesc,
                owned_buf: Some(dbuf),
            };
        }

        let RVal::Array {
            desc_ptr: sdesc,
            owned_buf: sown,
        } = self.eval_expr(base)
        else {
            return RVal::Scalar(self.b.imm(0));
        };

        // Pure triplet/scalar section -> build a zero-copy strided view descriptor.
        let out_rank = res_ty.rank();
        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(out_rank) as i64, 8);
        let ndesc = self.b.local_addr(dslot);
        let esz = self.load_desc_elem_size(sdesc);
        let mut ptr = self.b.load(sdesc, LoadKind::I64);
        let mut out_d = 0usize;

        let is_assumed_size = base
            .ty
            .array
            .as_ref()
            .is_some_and(|a| a.kind == ArrayKind::AssumedSize);
        for (d, sub) in subscripts.iter().enumerate() {
            let s_lo = self.desc_load_i64(sdesc, desc_dim_lower_off(d));
            let s_ex = self.desc_load_i64(sdesc, desc_dim_extent_off(d));
            let s_st = self.desc_load_i64(sdesc, desc_dim_stride_off(d));
            let is_assumed_size_last = is_assumed_size && d + 1 == subscripts.len();

            match sub {
                HirSubscript::Scalar(se) => {
                    let iv = self.eval_scalar_i64(se);
                    let delta = self.b.binop(BinOp::Sub, iv, s_lo);
                    let boff = self.b.binop(BinOp::Mul, delta, s_st);
                    ptr = self.b.binop(BinOp::Add, ptr, boff);
                }
                HirSubscript::Triplet { start, end, stride } => {
                    let (lo, step, new_ext) = self.eval_triplet_section(
                        start.as_deref(),
                        end.as_deref(),
                        stride.as_deref(),
                        s_lo,
                        s_ex,
                        is_assumed_size_last,
                    );
                    let has_elems = self.b.binop_imm(BinOp::Gt, new_ext, 0);
                    let delta = self.b.binop(BinOp::Sub, lo, s_lo);
                    let boff = self.b.binop(BinOp::Mul, delta, s_st);
                    let masked_off = self.b.binop(BinOp::Mul, boff, has_elems);
                    ptr = self.b.binop(BinOp::Add, ptr, masked_off);

                    let new_stride = self.b.binop(BinOp::Mul, s_st, step);
                    let one = self.b.imm(1);
                    self.desc_store_i64(ndesc, desc_dim_lower_off(out_d), one);
                    self.desc_store_i64(ndesc, desc_dim_extent_off(out_d), new_ext);
                    self.desc_store_i64(ndesc, desc_dim_stride_off(out_d), new_stride);
                    out_d += 1;
                }
                HirSubscript::Vector(_) => {}
            }
        }
        self.b.store(ndesc, ptr, StoreKind::I64);
        self.desc_store_i64(ndesc, DESC_OFF_ELEM_SIZE, esz);
        let rv = self.b.imm(out_rank as i64);
        self.desc_store_i64(ndesc, DESC_OFF_RANK, rv);

        if let Some(ob) = sown
            && self.m.hir.types.type_has_allocatable(&base.ty)
        {
            let (cdesc, cbuf) = self.clone_array_to_temp(ndesc, out_rank, res_ty.base);
            self.emit_free_array_temp(sdesc, ob, &base.ty);
            return RVal::Array {
                desc_ptr: cdesc,
                owned_buf: Some(cbuf),
            };
        }
        RVal::Array {
            desc_ptr: ndesc,
            owned_buf: sown,
        }
    }

    fn eval_array_ctor(
        &mut self,
        items: &[HirArrayCtorItem],
        char_len: Option<&HirExpr>,
        res_ty: &FType,
    ) -> RVal {
        // Single-pass left-to-right array constructor with a dynamically grown buffer.
        // Avoids double evaluation of implied-DO bounds/items and buffer overflows when
        // element counts or dynamic CHARACTER lengths vary at runtime.
        let is_dyn_char = matches!(
            res_ty.base,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
        );
        let buf_s = self.b.alloc_synthetic_local();
        let cap_s = self.b.alloc_synthetic_local();
        let pos_s = self.b.alloc_synthetic_local();
        let esz_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(buf_s, z, StoreKind::I64);
        self.b.store_local(cap_s, z, StoreKind::I64);
        self.b.store_local(pos_s, z, StoreKind::I64);
        let init_esz = if let Some(cl_e) = char_len {
            let v = self.eval_scalar_i64(cl_e);
            self.clamp_min_i64(v, 0)
        } else if is_dyn_char {
            self.b.imm(-1)
        } else if matches!(res_ty.base, BaseType::Character(CharLen::Const(0))) {
            z
        } else {
            self.b
                .imm(self.m.hir.types.base_size_of(res_ty.base).max(1) as i64)
        };
        self.b.store_local(esz_s, init_esz, StoreKind::I64);

        for it in items {
            self.append_ac_item(it, buf_s, cap_s, pos_s, esz_s, is_dyn_char, res_ty.base);
        }

        let cur_buf = self.b.load_local(buf_s, LoadKind::I64);
        let is_null = self.b.binop_imm(BinOp::Eq, cur_buf, 0);
        let alloc_empty_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(is_null, alloc_empty_bb, done_bb);
        self.b.switch_to(alloc_empty_bb);
        let one_b = self.b.imm(1);
        let ebuf = self.emit_malloc(one_b);
        self.b.store_local(buf_s, ebuf, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);

        let buf = self.b.load_local(buf_s, LoadKind::I64);
        let total = self.b.load_local(pos_s, LoadKind::I64);
        let raw_esz = self.b.load_local(esz_s, LoadKind::I64);
        let esz = self.clamp_min_i64(raw_esz, 0);
        let one = self.b.imm(1);
        let dptr = self.alloc_contiguous_desc(buf, esz, &[(one, total)]);

        RVal::Array {
            desc_ptr: dptr,
            owned_buf: Some(buf),
        }
    }

    fn latch_ac_esz(&mut self, esz_s: i64, cand: ValueId) {
        let cur_e = self.b.load_local(esz_s, LoadKind::I64);
        let unset = self.b.binop_imm(BinOp::Lt, cur_e, 0);
        let set_bb = self.b.new_block();
        let cont_bb = self.b.new_block();
        self.b.branch_nonzero(unset, set_bb, cont_bb);
        self.b.switch_to(set_bb);
        let clamped = self.clamp_min_i64(cand, 0);
        self.b.store_local(esz_s, clamped, StoreKind::I64);
        self.b.jmp(cont_bb);
        self.b.switch_to(cont_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn ensure_ac_cap(
        &mut self,
        buf_s: i64,
        cap_s: i64,
        pos_s: i64,
        esz: ValueId,
        add_cnt: ValueId,
        elem_base: BaseType,
    ) {
        let pos = self.b.load_local(pos_s, LoadKind::I64);
        let need = self.b.binop(BinOp::Add, pos, add_cnt);
        let cap = self.b.load_local(cap_s, LoadKind::I64);
        let need_grow = self.b.binop(BinOp::Gt, need, cap);
        let grow_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(need_grow, grow_bb, done_bb);

        self.b.switch_to(grow_bb);
        let nc_s = self.b.alloc_synthetic_local();
        let cap2 = self.b.binop_imm(BinOp::Shl, cap, 1);
        let cap_min = self.clamp_min_i64(cap2, 8);
        self.b.store_local(nc_s, cap_min, StoreKind::I64);
        let lt_need = self.b.binop(BinOp::Lt, cap_min, need);
        let use_need_bb = self.b.new_block();
        let alloc_bb = self.b.new_block();
        self.b.branch_nonzero(lt_need, use_need_bb, alloc_bb);
        self.b.switch_to(use_need_bb);
        self.b.store_local(nc_s, need, StoreKind::I64);
        self.b.jmp(alloc_bb);

        self.b.switch_to(alloc_bb);
        let new_cap = self.b.load_local(nc_s, LoadKind::I64);
        let new_bytes = self.b.binop(BinOp::Mul, new_cap, esz);
        let alloc_bytes = self.clamp_min_i64(new_bytes, 1);
        let new_buf = self.emit_alloc_buf(alloc_bytes, elem_base);
        let old_buf = self.b.load_local(buf_s, LoadKind::I64);
        let old_bytes = self.b.binop(BinOp::Mul, pos, esz);
        self.emit_guarded_memcpy(new_buf, old_buf, old_bytes);
        let has_old = self.b.binop_imm(BinOp::Ne, old_buf, 0);
        let free_old_bb = self.b.new_block();
        let store_new_bb = self.b.new_block();
        self.b.branch_nonzero(has_old, free_old_bb, store_new_bb);
        self.b.switch_to(free_old_bb);
        self.emit_free(old_buf);
        self.b.jmp(store_new_bb);

        self.b.switch_to(store_new_bb);
        self.b.store_local(buf_s, new_buf, StoreKind::I64);
        self.b.store_local(cap_s, new_cap, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn append_ac_rval(
        &mut self,
        rv: RVal,
        src_base: BaseType,
        elem_base: BaseType,
        buf_s: i64,
        esz: ValueId,
        pos_s: i64,
    ) {
        let cv = self.coerce_rval_base(rv, src_base, elem_base);
        let buf = self.b.load_local(buf_s, LoadKind::I64);
        let idx = self.b.load_local(pos_s, LoadKind::I64);
        let off = self.b.binop(BinOp::Mul, idx, esz);
        let dp = self.b.binop(BinOp::Add, buf, off);
        self.store_rval_to_ptr(dp, &cv, elem_base, Some(esz));
        self.emit_cleanup_scalar_rval(&cv);
        let ni = self.b.binop_imm(BinOp::Add, idx, 1);
        self.b.store_local(pos_s, ni, StoreKind::I64);
    }

    #[allow(clippy::too_many_arguments)]
    fn append_ac_item(
        &mut self,
        item: &HirArrayCtorItem,
        buf_s: i64,
        cap_s: i64,
        pos_s: i64,
        esz_s: i64,
        is_dyn_char: bool,
        elem_base: BaseType,
    ) {
        match item {
            HirArrayCtorItem::Expr(e) => {
                if e.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return;
                    };
                    let eb = e.ty.base;
                    let src_esz = self.load_desc_elem_size(desc_ptr);
                    if is_dyn_char {
                        self.latch_ac_esz(esz_s, src_esz);
                    }
                    let mut n = self.b.imm(1);
                    for d in 0..e.ty.rank() {
                        let ex = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
                        n = self.b.binop(BinOp::Mul, n, ex);
                    }
                    let raw_esz = self.b.load_local(esz_s, LoadKind::I64);
                    let esz = self.clamp_min_i64(raw_esz, 0);
                    self.ensure_ac_cap(buf_s, cap_s, pos_s, esz, n, elem_base);
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, sp| {
                        let rv = this.load_rval_from_ptr(sp, eb, Some(src_esz));
                        this.append_ac_rval(rv, eb, elem_base, buf_s, esz, pos_s);
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                    }
                } else {
                    let rv = self.eval_expr(e);
                    if is_dyn_char && let RVal::Char { len, .. } = rv {
                        self.latch_ac_esz(esz_s, len);
                    }
                    let raw_esz = self.b.load_local(esz_s, LoadKind::I64);
                    let esz = self.clamp_min_i64(raw_esz, 0);
                    let one = self.b.imm(1);
                    self.ensure_ac_cap(buf_s, cap_s, pos_s, esz, one, elem_base);
                    self.append_ac_rval(rv, e.ty.base, elem_base, buf_s, esz, pos_s);
                }
            }
            HirArrayCtorItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        this.append_ac_item(
                            sub,
                            buf_s,
                            cap_s,
                            pos_s,
                            esz_s,
                            is_dyn_char,
                            elem_base,
                        );
                    }
                });
            }
        }
    }

    fn resolve_static_link(&mut self, pid: ProcId) -> Option<ValueId> {
        let host_pid = self.m.hir.procs[pid.0 as usize].host_proc?;
        Some(if host_pid == self.proc.id {
            self.build_static_link_for_child(pid)
        } else if let Some(sls) = self.static_link_slot {
            self.b.load_local(sls, LoadKind::I64)
        } else {
            self.b.imm(0)
        })
    }

    fn eval_callee_addr(&mut self, callee: &HirCallee) -> ValueId {
        match callee {
            HirCallee::Proc(pid) => {
                if self.m.proc_abis[pid].static_link_slot.is_some()
                    && let Some(sl) = self.resolve_static_link(*pid)
                {
                    let (thunk_pc, sl_off) = self.m.ensure_static_link_thunk(*pid);
                    let sl_global = self.b.imm_data(sl_off);
                    self.b.store(sl_global, sl, StoreKind::I64);
                    self.b.imm_code(thunk_pc)
                } else {
                    self.b.imm_code(self.m.proc_pcs[pid])
                }
            }
            HirCallee::Extern(eid) => self.b.imm_code(self.m.extern_pcs[eid]),
            HirCallee::DummyProc(lid) => self.eval_local_addr(*lid),
            HirCallee::ProcPtr(e) => match self.eval_expr(e) {
                RVal::ProcPtr(v) | RVal::Scalar(v) => v,
                _ => self.b.imm(0),
            },
        }
    }

    /// Lower an ELEMENTAL procedure call (function or subroutine) with one or more array arguments.
    pub(crate) fn eval_elemental_call(
        &mut self,
        callee: &HirCallee,
        args: &[HirCallArg],
        res_ty: &FType,
        call_ret_is_pointer: bool,
    ) -> RVal {
        self.eval_elemental_call_masked(callee, args, res_ty, call_ret_is_pointer, None)
    }

    pub(crate) fn eval_elemental_call_masked(
        &mut self,
        callee: &HirCallee,
        args: &[HirCallArg],
        res_ty: &FType,
        call_ret_is_pointer: bool,
        mask: Option<(ValueId, LoadKind)>,
    ) -> RVal {
        if !res_ty.is_array()
            && !args
                .iter()
                .any(|a| matches!(a, HirCallArg::Expr { expr, .. } if expr.ty.is_array()))
        {
            return self.emit_call(
                callee,
                args,
                res_ty,
                false,
                call_ret_is_pointer,
                false,
                true,
            );
        }
        enum ElemArgSpec {
            Absent {
                is_char: bool,
                pass_by_value: bool,
                base: BaseType,
            },
            Array {
                base_ptr: ValueId,
                strides: Vec<ValueId>,
                base: BaseType,
                pass_by_value: bool,
                char_len: Option<ValueId>,
            },
            Scalar {
                ptr_or_val: ValueId,
                base: BaseType,
                pass_by_value: bool,
                char_len: Option<ValueId>,
            },
        }
        enum ElemOut {
            Void,
            Fixed {
                out_strides: Vec<ValueId>,
                out_esz: ValueId,
            },
            DynChar {
                total: ValueId,
                out_esz_s: i64,
                dbuf_s: i64,
                elem_idx_s: i64,
            },
        }

        enum RawElemEval {
            Absent,
            Val {
                rv: RVal,
                base: BaseType,
                is_array: bool,
                pass_by_value: bool,
            },
            OptScalar {
                ptr: ValueId,
                base: BaseType,
                char_len: Option<ValueId>,
            },
            OptArray {
                desc_slot: i64,
                base: BaseType,
                pass_by_value: bool,
            },
        }

        let is_void = res_ty.base == BaseType::Void;
        let mut shape_desc = None;
        let mut opt_shape_desc_slot: Option<i64> = None;
        let mut shape_rank = res_ty.rank();
        let mut to_free = Vec::new();
        let mut to_free_arrays: Vec<(ValueId, ValueId, FType)> = Vec::new();
        let mut to_free_scalars: Vec<(ValueId, DerivedId)> = Vec::new();
        let mut vec_writebacks: Vec<(VecSubSection, ValueId, BaseType)> = Vec::new();
        let mut raw_evals: Vec<RawElemEval> = Vec::with_capacity(args.len());
        for a in args {
            match a {
                HirCallArg::Absent { .. } => raw_evals.push(RawElemEval::Absent),
                HirCallArg::Expr {
                    expr,
                    pass_by_value,
                    is_value,
                    formal_is_opt_non_ap,
                    may_write,
                    force_copy,
                    ..
                } => {
                    if let Some((inner, target_base)) = self.opt_value_cast_inner(
                        expr,
                        *formal_is_opt_non_ap,
                        *is_value,
                        *force_copy,
                    ) {
                        if is_null_intrinsic_expr(inner) {
                            raw_evals.push(RawElemEval::Absent);
                            continue;
                        }
                        if expr.ty.is_array() {
                            if shape_rank == 0 {
                                shape_rank = expr.ty.rank();
                            }
                            let (tdesc, tbuf) = self.eval_opt_value_cast_array(inner, target_base);
                            let desc_slot = self.b.alloc_synthetic_local();
                            self.b.store_local(desc_slot, tdesc, StoreKind::I64);
                            to_free_arrays.push((tdesc, tbuf, expr.ty.clone()));
                            if shape_desc.is_none() {
                                let dp = self.b.load_local(desc_slot, LoadKind::I64);
                                self.record_opt_shape_desc(&mut opt_shape_desc_slot, dp);
                            }
                            raw_evals.push(RawElemEval::OptArray {
                                desc_slot,
                                base: expr.ty.base,
                                pass_by_value: *pass_by_value,
                            });
                            continue;
                        }
                        let ptr = self.eval_opt_value_cast_scalar(inner, target_base);
                        raw_evals.push(RawElemEval::OptScalar {
                            ptr,
                            base: expr.ty.base,
                            char_len: None,
                        });
                        continue;
                    }
                    if is_null_intrinsic_expr(expr) {
                        raw_evals.push(RawElemEval::Absent);
                        continue;
                    }
                    let opt_lid = match &expr.kind {
                        HirExprKind::Local(lid) if self.is_optional_param_local(*lid) => Some(*lid),
                        _ => None,
                    };
                    let is_ap = self.is_allocatable_or_pointer_expr(expr);
                    if !*force_copy
                        && (opt_lid.is_some() || is_ap)
                        && (expr.ty.is_array() || !*pass_by_value)
                    {
                        if expr.ty.is_array() {
                            if shape_rank == 0 {
                                shape_rank = expr.ty.rank();
                            }
                            let desc_slot = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(desc_slot, z, StoreKind::I64);
                            if let Some(lid) = opt_lid {
                                let raw_p = self.eval_local_addr(lid);
                                let pres_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(raw_p, pres_bb, done_bb);
                                self.b.switch_to(pres_bb);
                                if let RVal::Array { desc_ptr, .. } = self.eval_expr(expr) {
                                    if is_ap {
                                        let bp = self.b.load(desc_ptr, LoadKind::I64);
                                        let alloc_bb = self.b.new_block();
                                        self.b.branch_nonzero(bp, alloc_bb, done_bb);
                                        self.b.switch_to(alloc_bb);
                                    }
                                    self.b.store_local(desc_slot, desc_ptr, StoreKind::I64);
                                }
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                            } else if let RVal::Array {
                                desc_ptr,
                                owned_buf,
                            } = self.eval_expr(expr)
                            {
                                if let Some(ob) = owned_buf {
                                    to_free_arrays.push((desc_ptr, ob, expr.ty.clone()));
                                }
                                let bp = self.b.load(desc_ptr, LoadKind::I64);
                                let alloc_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(bp, alloc_bb, done_bb);
                                self.b.switch_to(alloc_bb);
                                self.b.store_local(desc_slot, desc_ptr, StoreKind::I64);
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                            }
                            if shape_desc.is_none() {
                                let dp = self.b.load_local(desc_slot, LoadKind::I64);
                                self.record_opt_shape_desc(&mut opt_shape_desc_slot, dp);
                            }
                            raw_evals.push(RawElemEval::OptArray {
                                desc_slot,
                                base: expr.ty.base,
                                pass_by_value: *pass_by_value,
                            });
                            continue;
                        }
                        let (ptr, char_len) = if expr.ty.base.is_character() {
                            if let Some(lid) = opt_lid {
                                (
                                    self.eval_expr_addr_or_spill(expr),
                                    Some(self.eval_local_char_len(lid)),
                                )
                            } else {
                                match self.eval_expr(expr) {
                                    RVal::Char { ptr, len } => (ptr, Some(len)),
                                    _ => (self.b.imm(0), Some(self.b.imm(0))),
                                }
                            }
                        } else {
                            let (p, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
                            if let Some(oa) = owned_agg {
                                to_free_scalars.push(oa);
                            }
                            (p, None)
                        };
                        raw_evals.push(RawElemEval::OptScalar {
                            ptr,
                            base: expr.ty.base,
                            char_len,
                        });
                        continue;
                    }
                    let rv = if is_void
                        && *may_write
                        && expr.ty.is_array()
                        && let Some(vm) = self.find_vector_subscript(expr)
                        && let Some(sec) = self.prepare_vector_section(&vm, true)
                    {
                        let (ddesc, dbuf) = self.gather_vector_section_to_temp(&sec, expr.ty.base);
                        vec_writebacks.push((sec, ddesc, expr.ty.base));
                        RVal::Array {
                            desc_ptr: ddesc,
                            owned_buf: Some(dbuf),
                        }
                    } else if mask.is_some() && expr.ty.is_array() && !*may_write {
                        self.eval_where_expr(expr, mask)
                    } else {
                        self.eval_expr(expr)
                    };
                    let rv = if *force_copy {
                        match rv {
                            RVal::Array {
                                desc_ptr,
                                owned_buf: None,
                            } => {
                                let (tdesc, tbuf) = self.clone_array_to_temp(
                                    desc_ptr,
                                    expr.ty.rank(),
                                    expr.ty.base,
                                );
                                RVal::Array {
                                    desc_ptr: tdesc,
                                    owned_buf: Some(tbuf),
                                }
                            }
                            RVal::Char { ptr, len } => {
                                let cl_c = self.clamp_min_i64(len, 0);
                                let asz = self.clamp_min_i64(cl_c, 1);
                                let cbuf =
                                    self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
                                self.emit_guarded_memcpy(cbuf, ptr, cl_c);
                                RVal::Char {
                                    ptr: cbuf,
                                    len: cl_c,
                                }
                            }
                            RVal::Aggregate {
                                ptr,
                                derived_id,
                                owned: false,
                            } => {
                                let sz = self.m.hir.types.base_size_of(expr.ty.base).max(1) as i64;
                                let al = self.m.hir.types.base_align_of(expr.ty.base).max(1) as i64;
                                let slot = self.b.alloc_synthetic_struct(sz, al);
                                let addr = self.b.local_addr(slot);
                                let has_a = self.m.hir.types.derived_has_allocatable(derived_id);
                                if has_a {
                                    self.b.mzero(addr, sz, al as u32);
                                }
                                let src_rv = RVal::Aggregate {
                                    ptr,
                                    derived_id,
                                    owned: false,
                                };
                                self.store_rval_to_ptr(addr, &src_rv, expr.ty.base, None);
                                RVal::Aggregate {
                                    ptr: addr,
                                    derived_id,
                                    owned: true,
                                }
                            }
                            other => other,
                        }
                    } else {
                        rv
                    };
                    if let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = &rv
                    {
                        if shape_desc.is_none() {
                            shape_desc = Some(*desc_ptr);
                            if shape_rank == 0 {
                                shape_rank = expr.ty.rank();
                            }
                        }
                        if let Some(ob) = *owned_buf {
                            to_free_arrays.push((*desc_ptr, ob, expr.ty.clone()));
                        }
                    }
                    raw_evals.push(RawElemEval::Val {
                        rv,
                        base: expr.ty.base,
                        is_array: expr.ty.is_array(),
                        pass_by_value: *pass_by_value,
                    });
                }
            }
        }
        let rank = shape_rank.max(res_ty.rank()).max(1);
        let sdesc = self.resolve_opt_shape_desc(
            shape_desc,
            opt_shape_desc_slot,
            mask.map(|(md, _)| md),
            rank,
        );
        let rbase = res_ty.base;
        let is_dyn_char = matches!(
            rbase,
            BaseType::Character(CharLen::Dynamic | CharLen::Deferred)
        );
        let ret_is_pointer = call_ret_is_pointer
            || match callee {
                HirCallee::Proc(pid) => self.m.hir.procs[pid.0 as usize].ret_is_pointer,
                HirCallee::Extern(eid) => self.m.hir.extern_procs[eid.0 as usize].ret_is_pointer,
                _ => false,
            };

        let mut extents = Vec::with_capacity(rank);
        let mut fixed_desc_buf = None;
        let (base_out, elem_out) = if is_void {
            for d in 0..rank {
                extents.push(self.desc_load_i64(sdesc, desc_dim_extent_off(d)));
            }
            (self.b.imm(0), ElemOut::Void)
        } else if is_dyn_char {
            let mut total = self.b.imm(1);
            for d in 0..rank {
                let ex = self.desc_load_i64(sdesc, desc_dim_extent_off(d));
                extents.push(ex);
                total = self.b.binop(BinOp::Mul, total, ex);
            }
            let out_esz_s = self.b.alloc_synthetic_local();
            let dbuf_s = self.b.alloc_synthetic_local();
            let elem_idx_s = self.b.alloc_synthetic_local();
            let neg1 = self.b.imm(-1);
            let z = self.b.imm(0);
            self.b.store_local(out_esz_s, neg1, StoreKind::I64);
            self.b.store_local(dbuf_s, z, StoreKind::I64);
            self.b.store_local(elem_idx_s, z, StoreKind::I64);
            (
                z,
                ElemOut::DynChar {
                    total,
                    out_esz_s,
                    dbuf_s,
                    elem_idx_s,
                },
            )
        } else {
            let (ddesc, dbuf) = self.alloc_temp_array_like(sdesc, rank, rbase, false);
            let out_esz = self.load_desc_elem_size(ddesc);
            let bo = self.b.load(ddesc, LoadKind::I64);
            let mut out_strides = Vec::with_capacity(rank);
            for d in 0..rank {
                extents.push(self.desc_load_i64(ddesc, desc_dim_extent_off(d)));
                out_strides.push(self.desc_load_i64(ddesc, desc_dim_stride_off(d)));
            }
            fixed_desc_buf = Some((ddesc, dbuf));
            (
                bo,
                ElemOut::Fixed {
                    out_strides,
                    out_esz,
                },
            )
        };

        let mut arg_specs: Vec<ElemArgSpec> = Vec::with_capacity(args.len());
        let any_array_written = is_void
            && args.iter().any(|a| {
                matches!(
                    a,
                    HirCallArg::Expr {
                        expr,
                        may_write: true,
                        ..
                    } if expr.ty.is_array()
                )
            });
        for (a, eval_item) in args.iter().zip(raw_evals) {
            match (a, eval_item) {
                (
                    HirCallArg::Absent {
                        is_char,
                        pass_by_value,
                        base,
                    },
                    _,
                ) => {
                    arg_specs.push(ElemArgSpec::Absent {
                        is_char: *is_char,
                        pass_by_value: *pass_by_value,
                        base: *base,
                    });
                }
                (
                    HirCallArg::Expr {
                        expr,
                        pass_char_len,
                        pass_by_value,
                        ..
                    },
                    RawElemEval::Absent,
                ) => {
                    arg_specs.push(ElemArgSpec::Absent {
                        is_char: *pass_char_len,
                        pass_by_value: *pass_by_value,
                        base: expr.ty.base,
                    });
                }
                (
                    HirCallArg::Expr { may_write, .. },
                    RawElemEval::OptScalar {
                        ptr,
                        base,
                        char_len,
                    },
                ) => {
                    let eff_ptr = if any_array_written && !*may_write {
                        let out_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(out_s, z, StoreKind::I64);
                        if base.is_character() {
                            let copy_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(ptr, copy_bb, done_bb);
                            self.b.switch_to(copy_bb);
                            let len = char_len.unwrap_or(z);
                            let alloc_sz = self.clamp_min_i64(len, 1);
                            let tmp = self.emit_malloc(alloc_sz);
                            self.emit_guarded_memcpy(tmp, ptr, len);
                            self.b.store_local(out_s, tmp, StoreKind::I64);
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let fin = self.b.load_local(out_s, LoadKind::I64);
                            to_free.push(fin);
                            fin
                        } else {
                            let sz = self.m.hir.types.base_size_of(base).max(8) as i64;
                            let slot = self.b.alloc_synthetic_struct(sz, 8);
                            let tmp = self.b.local_addr(slot);
                            let has_alloc = matches!(
                                base,
                                BaseType::Derived(did) if self.m.hir.types.derived_has_allocatable(did)
                            );
                            if let BaseType::Derived(did) = base
                                && has_alloc
                            {
                                self.b.mzero(tmp, sz, 8);
                                to_free_scalars.push((tmp, did));
                            }
                            let copy_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(ptr, copy_bb, done_bb);
                            self.b.switch_to(copy_bb);
                            if has_alloc {
                                let rv = self.load_rval_from_ptr(ptr, base, None);
                                self.store_rval_to_ptr(tmp, &rv, base, None);
                            } else {
                                let copy_sz = self.m.hir.types.base_size_of(base).max(1) as i64;
                                let copy_al = self.m.hir.types.base_align_of(base).max(1) as u32;
                                self.b.mcpy(tmp, ptr, copy_sz, copy_al);
                            }
                            self.b.store_local(out_s, tmp, StoreKind::I64);
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            self.b.load_local(out_s, LoadKind::I64)
                        }
                    } else {
                        ptr
                    };
                    arg_specs.push(ElemArgSpec::Scalar {
                        ptr_or_val: eff_ptr,
                        base,
                        pass_by_value: false,
                        char_len,
                    });
                }
                (
                    HirCallArg::Expr {
                        expr: arg_expr,
                        may_write,
                        ..
                    },
                    RawElemEval::OptArray {
                        desc_slot,
                        base,
                        pass_by_value,
                    },
                ) => {
                    let dp = self.b.load_local(desc_slot, LoadKind::I64);
                    let z = self.b.imm(0);
                    let bp_s = self.b.alloc_synthetic_local();
                    self.b.store_local(bp_s, z, StoreKind::I64);
                    let mut st_slots = Vec::with_capacity(rank);
                    for _ in 0..rank {
                        let ss = self.b.alloc_synthetic_local();
                        self.b.store_local(ss, z, StoreKind::I64);
                        st_slots.push(ss);
                    }
                    let cl_s = base.is_character().then(|| {
                        let s = self.b.alloc_synthetic_local();
                        self.b.store_local(s, z, StoreKind::I64);
                        s
                    });
                    let snap_slots = (any_array_written && !*may_write).then(|| {
                        let d_s = self.b.alloc_synthetic_local();
                        let b_s = self.b.alloc_synthetic_local();
                        self.b.store_local(d_s, z, StoreKind::I64);
                        self.b.store_local(b_s, z, StoreKind::I64);
                        (d_s, b_s)
                    });
                    let load_bb = self.b.new_block();
                    let skip_bb = self.b.new_block();
                    self.b.branch_nonzero(dp, load_bb, skip_bb);
                    self.b.switch_to(load_bb);
                    let eff_dp = if let Some((d_s, b_s)) = snap_slots {
                        let (snap_desc, snap_buf) = self.clone_array_to_temp(dp, rank, base);
                        self.b.store_local(d_s, snap_desc, StoreKind::I64);
                        self.b.store_local(b_s, snap_buf, StoreKind::I64);
                        snap_desc
                    } else {
                        dp
                    };
                    let bpv = self.b.load(eff_dp, LoadKind::I64);
                    self.b.store_local(bp_s, bpv, StoreKind::I64);
                    for (d, &ss) in st_slots.iter().enumerate() {
                        let stv = self.desc_load_i64(eff_dp, desc_dim_stride_off(d));
                        self.b.store_local(ss, stv, StoreKind::I64);
                    }
                    if let Some(cs) = cl_s {
                        let esz = self.load_desc_elem_size(eff_dp);
                        self.b.store_local(cs, esz, StoreKind::I64);
                    }
                    self.b.jmp(skip_bb);
                    self.b.switch_to(skip_bb);
                    if let Some((d_s, b_s)) = snap_slots {
                        let sd = self.b.load_local(d_s, LoadKind::I64);
                        let sb = self.b.load_local(b_s, LoadKind::I64);
                        to_free_arrays.push((sd, sb, arg_expr.ty.clone()));
                    }
                    let bp = self.b.load_local(bp_s, LoadKind::I64);
                    let sts = st_slots
                        .iter()
                        .map(|&ss| self.b.load_local(ss, LoadKind::I64))
                        .collect();
                    let cl = cl_s.map(|cs| self.b.load_local(cs, LoadKind::I64));
                    arg_specs.push(ElemArgSpec::Array {
                        base_ptr: bp,
                        strides: sts,
                        base,
                        pass_by_value,
                        char_len: cl,
                    });
                }
                (
                    HirCallArg::Expr {
                        expr: arg_expr,
                        may_write,
                        ..
                    },
                    RawElemEval::Val {
                        rv:
                            RVal::Array {
                                desc_ptr,
                                owned_buf,
                            },
                        base: bt,
                        is_array: true,
                        pass_by_value: pbv,
                    },
                ) => {
                    let eff_desc = if is_void && *may_write {
                        desc_ptr
                    } else if any_array_written && !*may_write && owned_buf.is_none() {
                        // Snapshot non-owned read-only array arguments to prevent overlapping-slice aliasing.
                        let (snap_desc, snap_buf) = self.clone_array_to_temp(desc_ptr, rank, bt);
                        to_free_arrays.push((snap_desc, snap_buf, arg_expr.ty.clone()));
                        snap_desc
                    } else {
                        desc_ptr
                    };
                    let bp = self.b.load(eff_desc, LoadKind::I64);
                    let mut sts = Vec::with_capacity(rank);
                    for d in 0..rank {
                        sts.push(self.desc_load_i64(eff_desc, desc_dim_stride_off(d)));
                    }
                    let cl = bt
                        .is_character()
                        .then(|| self.load_desc_elem_size(eff_desc));
                    arg_specs.push(ElemArgSpec::Array {
                        base_ptr: bp,
                        strides: sts,
                        base: bt,
                        pass_by_value: pbv,
                        char_len: cl,
                    });
                }
                (
                    HirCallArg::Expr {
                        may_write,
                        force_copy,
                        ..
                    },
                    RawElemEval::Val {
                        rv,
                        base: bt,
                        pass_by_value: pbv,
                        ..
                    },
                ) => {
                    if let RVal::Char { ptr, len } = rv {
                        let eff_ptr = if any_array_written && !*may_write && !*force_copy {
                            let out_s = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(out_s, z, StoreKind::I64);
                            let cp_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(ptr, cp_bb, done_bb);
                            self.b.switch_to(cp_bb);
                            let cl = self.clamp_min_i64(len, 0);
                            let alloc_sz = self.clamp_min_i64(cl, 1);
                            let tmp = self.emit_malloc(alloc_sz);
                            self.emit_guarded_memcpy(tmp, ptr, cl);
                            self.b.store_local(out_s, tmp, StoreKind::I64);
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let snapped = self.b.load_local(out_s, LoadKind::I64);
                            to_free.push(snapped);
                            snapped
                        } else {
                            ptr
                        };
                        arg_specs.push(ElemArgSpec::Scalar {
                            ptr_or_val: eff_ptr,
                            base: bt,
                            pass_by_value: pbv,
                            char_len: Some(len),
                        });
                    } else if pbv && bt.is_direct_abi_scalar() {
                        let v = match rv {
                            RVal::Scalar(v) => v,
                            _ => self.b.imm(0),
                        };
                        arg_specs.push(ElemArgSpec::Scalar {
                            ptr_or_val: v,
                            base: bt,
                            pass_by_value: true,
                            char_len: None,
                        });
                    } else if let RVal::Aggregate {
                        ptr,
                        derived_id,
                        owned: true,
                    } = rv
                    {
                        if self.m.hir.types.derived_has_allocatable(derived_id) {
                            to_free_scalars.push((ptr, derived_id));
                        }
                        arg_specs.push(ElemArgSpec::Scalar {
                            ptr_or_val: ptr,
                            base: bt,
                            pass_by_value: false,
                            char_len: None,
                        });
                    } else {
                        let sz = self.m.hir.types.base_size_of(bt).max(8) as i64;
                        let slot = self.b.alloc_synthetic_struct(sz, 8);
                        let p = self.b.local_addr(slot);
                        if let BaseType::Derived(did) = bt
                            && self.m.hir.types.derived_has_allocatable(did)
                        {
                            self.b.mzero(p, sz, 8);
                            to_free_scalars.push((p, did));
                        }
                        self.store_rval_to_ptr(p, &rv, bt, None);
                        arg_specs.push(ElemArgSpec::Scalar {
                            ptr_or_val: p,
                            base: bt,
                            pass_by_value: false,
                            char_len: None,
                        });
                    }
                }
            }
        }

        let static_link = match callee {
            HirCallee::Proc(pid) => self.resolve_static_link(*pid),
            _ => None,
        };

        let mut loop_bases: Vec<ValueId> = Vec::new();
        let mut loop_strides: Vec<&[ValueId]> = Vec::new();
        let out_stream = if let ElemOut::Fixed { out_strides, .. } = &elem_out {
            loop_bases.push(base_out);
            loop_strides.push(out_strides.as_slice());
            Some(0usize)
        } else {
            None
        };
        let mask_strides: Vec<ValueId> = if let Some((mdesc, _)) = mask {
            (0..rank)
                .map(|d| self.desc_load_i64(mdesc, desc_dim_stride_off(d)))
                .collect()
        } else {
            Vec::new()
        };
        let mask_stream = mask.map(|(mdesc, mlk)| {
            let idx = loop_bases.len();
            loop_bases.push(self.b.load(mdesc, LoadKind::I64));
            loop_strides.push(mask_strides.as_slice());
            (idx, mlk)
        });
        let mut arg_streams: Vec<Option<usize>> = Vec::with_capacity(arg_specs.len());
        for spec in &arg_specs {
            if let ElemArgSpec::Array {
                base_ptr, strides, ..
            } = spec
            {
                let idx = loop_bases.len();
                loop_bases.push(*base_ptr);
                loop_strides.push(strides.as_slice());
                arg_streams.push(Some(idx));
            } else {
                arg_streams.push(None);
            }
        }

        self.emit_nd_strided_loop(&extents, &loop_bases, &loop_strides, |this, ptrs| {
            let dyn_cur_idx = if let ElemOut::DynChar { elem_idx_s, .. } = elem_out {
                let cur = this.b.load_local(elem_idx_s, LoadKind::I64);
                let nxt = this.b.binop_imm(BinOp::Add, cur, 1);
                this.b.store_local(elem_idx_s, nxt, StoreKind::I64);
                Some(cur)
            } else {
                None
            };
            let mask_skip = mask_stream.map(|(mi, mlk)| {
                let mv = this.b.load(ptrs[mi], mlk);
                let do_bb = this.b.new_block();
                let skip_bb = this.b.new_block();
                this.b.branch_nonzero(mv, do_bb, skip_bb);
                this.b.switch_to(do_bb);
                skip_bb
            });
            let sp = this.save_alloca_stack();
            let cur_out = out_stream.map_or(base_out, |i| ptrs[i]);
            let scalar_ret = FType::scalar(rbase);
            let ret_abi = match callee {
                HirCallee::Proc(pid) => this.m.proc_abis[pid].ret.clone(),
                _ => classify_ret_abi(
                    this.m.target,
                    if rbase == BaseType::Void {
                        SubprogramKind::Subroutine
                    } else {
                        SubprogramKind::Function
                    },
                    &scalar_ret,
                    false,
                    ret_is_pointer,
                    false,
                ),
            };
            let mut buf = CallArgBuf::new();
            let mut ret_slot: Option<i64> = None;
            let char_direct = matches!(
                (&ret_abi, &elem_out),
                (RetAbi::CharHidden, ElemOut::Fixed { .. })
            );
            match (&ret_abi, &elem_out) {
                (RetAbi::CharHidden, ElemOut::Fixed { out_esz, .. }) => {
                    buf.push(cur_out, false, 8);
                    buf.push(*out_esz, false, 8);
                }
                (RetAbi::ComplexOutPtr { kind }, _) => {
                    let rs = this
                        .b
                        .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                    ret_slot = Some(rs);
                    buf.push(this.b.local_addr(rs), false, 8);
                }
                (RetAbi::HiddenPtr, _) => {
                    let sz = this.m.hir.types.base_size_of(rbase).max(16) as i64;
                    let rs = this.b.alloc_synthetic_struct(sz, 8);
                    let rp = this.b.local_addr(rs);
                    if this.m.hir.types.type_has_allocatable(&scalar_ret) {
                        this.b.mzero(rp, sz, 8);
                    }
                    ret_slot = Some(rs);
                    buf.push(rp, false, 8);
                }
                (RetAbi::ComplexRegs { kind, .. }, _) => {
                    let rs = this
                        .b
                        .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                    ret_slot = Some(rs);
                }
                _ => {}
            }

            for (idx, spec) in arg_specs.iter().enumerate() {
                match *spec {
                    ElemArgSpec::Absent {
                        is_char,
                        pass_by_value,
                        base,
                    } => buf.push_absent(this, is_char, pass_by_value, base),
                    ElemArgSpec::Array {
                        base,
                        pass_by_value,
                        char_len,
                        ..
                    } => {
                        let ep = ptrs[arg_streams[idx].expect("array arg stream")];
                        if pass_by_value && base.is_direct_abi_scalar() {
                            let (lk, _, is_fp, is_f32, bytes) = load_store_for_scalar(base);
                            let v = this.b.load(ep, lk);
                            let v = if is_f32 { this.b.mark_f32(v) } else { v };
                            buf.push(v, is_fp, bytes);
                        } else {
                            buf.push(ep, false, 8);
                            if let Some(cl) = char_len {
                                buf.trailing_char_lens.push(cl);
                            }
                        }
                    }
                    ElemArgSpec::Scalar {
                        ptr_or_val,
                        base,
                        pass_by_value,
                        char_len,
                    } => {
                        if pass_by_value && base.is_direct_abi_scalar() {
                            let (_, _, is_fp, _, bytes) = load_store_for_scalar(base);
                            buf.push(ptr_or_val, is_fp, bytes);
                        } else {
                            buf.push(ptr_or_val, false, 8);
                            if let Some(cl) = char_len {
                                buf.trailing_char_lens.push(cl);
                            }
                        }
                    }
                }
            }

            let res = this.dispatch_callee_call(callee, &ret_abi, ret_slot, buf, static_link);
            match &elem_out {
                ElemOut::Void => {}
                ElemOut::Fixed { out_esz, .. } => {
                    if !char_direct {
                        let rv = this.unpack_call_return(
                            res,
                            &ret_abi,
                            &scalar_ret,
                            ret_slot,
                            None,
                            ret_is_pointer,
                            false,
                            true,
                        );
                        this.store_rval_to_ptr(cur_out, &rv, rbase, Some(*out_esz));
                        this.emit_cleanup_scalar_rval(&rv);
                    }
                }
                ElemOut::DynChar {
                    total,
                    out_esz_s,
                    dbuf_s,
                    ..
                } => {
                    let rv = this.unpack_call_return(
                        res,
                        &ret_abi,
                        &scalar_ret,
                        ret_slot,
                        None,
                        ret_is_pointer,
                        false,
                        true,
                    );
                    if let RVal::Char {
                        ptr: sp_c,
                        len: sl_c,
                    } = rv
                    {
                        let cur_e = this.b.load_local(*out_esz_s, LoadKind::I64);
                        let unset = this.b.binop_imm(BinOp::Lt, cur_e, 0);
                        let init_bb = this.b.new_block();
                        let store_bb = this.b.new_block();
                        this.b.branch_nonzero(unset, init_bb, store_bb);
                        this.b.switch_to(init_bb);
                        let cl_len = this.clamp_min_i64(sl_c, 0);
                        this.b.store_local(*out_esz_s, cl_len, StoreKind::I64);
                        let nb = this.b.binop(BinOp::Mul, *total, cl_len);
                        let nbuf = this.emit_calloc(nb);
                        this.b.store_local(*dbuf_s, nbuf, StoreKind::I64);
                        this.b.jmp(store_bb);

                        this.b.switch_to(store_bb);
                        let dbuf = this.b.load_local(*dbuf_s, LoadKind::I64);
                        let esz_v = this.b.load_local(*out_esz_s, LoadKind::I64);
                        let off = this
                            .b
                            .binop(BinOp::Mul, dyn_cur_idx.expect("dyn idx"), esz_v);
                        let dst_p = this.b.binop(BinOp::Add, dbuf, off);
                        this.store_rval_to_ptr(
                            dst_p,
                            &RVal::Char {
                                ptr: sp_c,
                                len: sl_c,
                            },
                            rbase,
                            Some(esz_v),
                        );
                    }
                }
            }
            this.restore_alloca_stack(sp);
            if let Some(skip_bb) = mask_skip {
                this.b.jmp(skip_bb);
                this.b.switch_to(skip_bb);
            }
        });

        for (sec, tmp_desc, elem_base) in vec_writebacks {
            self.emit_scatter_desc_to_vector_section(sec, tmp_desc, elem_base, elem_base, mask);
        }

        for (p, did) in to_free_scalars {
            self.emit_dealloc_derived_if_nonnull(p, did);
        }
        for (d, ob, ty) in to_free_arrays {
            self.emit_free_array_temp(d, ob, &ty);
        }
        for ob in to_free {
            self.emit_free(ob);
        }
        match elem_out {
            ElemOut::Void => RVal::Scalar(self.b.imm(0)),
            ElemOut::Fixed { .. } => {
                let (ddesc, dbuf) = fixed_desc_buf.expect("fixed elemental buf");
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(dbuf),
                }
            }
            ElemOut::DynChar {
                out_esz_s, dbuf_s, ..
            } => {
                let raw_esz = self.b.load_local(out_esz_s, LoadKind::I64);
                let fin_esz = self.clamp_min_i64(raw_esz, 0);
                let cur_buf = self.b.load_local(dbuf_s, LoadKind::I64);
                let need_alloc = self.b.binop_imm(BinOp::Eq, cur_buf, 0);
                let alloc_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(need_alloc, alloc_bb, done_bb);
                self.b.switch_to(alloc_bb);
                let one_b = self.b.imm(1);
                let empty_buf = self.emit_malloc(one_b);
                self.b.store_local(dbuf_s, empty_buf, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let fin_buf = self.b.load_local(dbuf_s, LoadKind::I64);
                let one = self.b.imm(1);
                let dims: Vec<(ValueId, ValueId)> = extents.iter().map(|&ex| (one, ex)).collect();
                let ddesc = self.alloc_contiguous_desc(fin_buf, fin_esz, &dims);
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(fin_buf),
                }
            }
        }
    }

    fn dispatch_callee_call(
        &mut self,
        callee: &HirCallee,
        ret_abi: &RetAbi,
        ret_slot: Option<i64>,
        mut buf: CallArgBuf,
        static_link: Option<ValueId>,
    ) -> ValueId {
        let trailing = core::mem::take(&mut buf.trailing_char_lens);
        for cl in trailing {
            buf.push(cl, false, 8);
        }
        if let Some(sl) = static_link {
            buf.push(sl, false, 8);
        }
        let ret_is_fp = matches!(ret_abi, RetAbi::Scalar(bt) if bt.is_real());
        let n_args = buf.args.len();
        let res = match callee {
            HirCallee::Proc(pid) => {
                let pc = self.m.proc_pcs[pid];
                self.b.call(
                    pc,
                    buf.args,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask,
                    CallConv::Target,
                )
            }
            HirCallee::Extern(eid) => {
                let pc = self.m.extern_pcs[eid];
                self.b.call(
                    pc,
                    buf.args,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask,
                    CallConv::Target,
                )
            }
            HirCallee::DummyProc(lid) => {
                let fp = self.eval_local_addr(*lid);
                self.b.call_indirect(
                    fp,
                    buf.args,
                    false,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask,
                    CallConv::Target,
                )
            }
            HirCallee::ProcPtr(e) => {
                let fp = match self.eval_expr(e) {
                    RVal::ProcPtr(v) | RVal::Scalar(v) => v,
                    _ => self.b.imm(0),
                };
                self.b.call_indirect(
                    fp,
                    buf.args,
                    false,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask,
                    CallConv::Target,
                )
            }
        };
        self.b.set_call_arg_widths(res, buf.widths);
        if buf.low_word_mask != 0 {
            self.b.set_call_low_word_args(res, buf.low_word_mask);
        }
        if let RetAbi::ComplexRegs { desc, .. } = ret_abi
            && let Some(rslot) = ret_slot
        {
            let agg_idx = self.b.intern_agg_desc(desc.clone());
            self.b.set_call_ret_agg(res, agg_idx, rslot);
        } else if let RetAbi::ComplexOutPtr { .. } = ret_abi
            && let Some(rslot) = ret_slot
        {
            self.b.set_call_out_slot(res, rslot);
        }
        res
    }

    /// Marshal and emit a full Fortran procedure call (handling hidden return pointers,
    /// `COMPLEX` HFA/SSE returns, `CHARACTER` hidden result & argument lengths,
    /// copy-in/copy-out for non-contiguous array sections, `OPTIONAL` NULLs, and `CONTAINS` static link).
    /// Invoke a scalar elemental function on pre-evaluated scalar `RVal` arguments
    /// (used for lazy masked evaluation inside `WHERE`).
    pub(crate) fn emit_scalar_rval_call(
        &mut self,
        callee: &HirCallee,
        args: &[(Option<RVal>, &HirCallArg)],
        rbase: BaseType,
        ret_is_pointer: bool,
    ) -> RVal {
        let scalar_ret = FType::scalar(rbase);
        let ret_abi = match callee {
            HirCallee::Proc(pid) => self.m.proc_abis[pid].ret.clone(),
            _ => classify_ret_abi(
                self.m.target,
                SubprogramKind::Function,
                &scalar_ret,
                false,
                ret_is_pointer,
                false,
            ),
        };
        let static_link = match callee {
            HirCallee::Proc(pid) => self.resolve_static_link(*pid),
            _ => None,
        };
        let mut buf = CallArgBuf::new();
        let mut ret_slot: Option<i64> = None;
        let mut char_ret_len: Option<ValueId> = None;
        match &ret_abi {
            RetAbi::CharHidden => {
                let len = match rbase {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => self.b.imm(64),
                };
                let alloc_sz = self.clamp_min_i64(len, 1);
                let rp = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                buf.push(rp, false, 8);
                buf.push(len, false, 8);
                char_ret_len = Some(len);
                let rs = self.b.alloc_synthetic_local();
                self.b.store_local(rs, rp, StoreKind::I64);
                ret_slot = Some(rs);
            }
            RetAbi::ComplexOutPtr { kind } => {
                let rs = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(rs);
                buf.push(self.b.local_addr(rs), false, 8);
            }
            RetAbi::HiddenPtr => {
                let sz = self.m.hir.types.base_size_of(rbase).max(16) as i64;
                let rs = self.b.alloc_synthetic_struct(sz, 8);
                let rp = self.b.local_addr(rs);
                if self.m.hir.types.type_has_allocatable(&scalar_ret) {
                    self.b.mzero(rp, sz, 8);
                }
                ret_slot = Some(rs);
                buf.push(rp, false, 8);
            }
            RetAbi::ComplexRegs { kind, .. } => {
                let rs = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(rs);
            }
            _ => {}
        }
        for (rv_opt, arg) in args {
            match (rv_opt, arg) {
                (
                    _,
                    HirCallArg::Absent {
                        is_char,
                        pass_by_value,
                        base,
                    },
                ) => buf.push_absent(self, *is_char, *pass_by_value, *base),
                (
                    Some(rv),
                    HirCallArg::Expr {
                        expr,
                        pass_by_value,
                        pass_char_len,
                        ..
                    },
                ) => {
                    let bt = expr.ty.base;
                    if *pass_by_value && bt.is_direct_abi_scalar() {
                        if let RVal::Scalar(v) = rv {
                            let (_, _, is_fp, _, bytes) = load_store_for_scalar(bt);
                            buf.push(*v, is_fp, bytes);
                        } else {
                            buf.push(self.b.imm(0), false, 8);
                        }
                    } else if let RVal::Char { ptr, len } = rv {
                        buf.push(*ptr, false, 8);
                        if *pass_char_len {
                            buf.trailing_char_lens.push(*len);
                        }
                    } else if let RVal::Aggregate { ptr, .. } = rv {
                        buf.push(*ptr, false, 8);
                    } else {
                        let sz = self.m.hir.types.base_size_of(bt).max(8) as i64;
                        let s = self.b.alloc_synthetic_struct(sz, 8);
                        let p = self.b.local_addr(s);
                        self.store_rval_to_ptr(p, rv, bt, None);
                        buf.push(p, false, 8);
                    }
                }
                _ => buf.push(self.b.imm(0), false, 8),
            }
        }
        let res = self.dispatch_callee_call(callee, &ret_abi, ret_slot, buf, static_link);
        self.unpack_call_return(
            res,
            &ret_abi,
            &scalar_ret,
            ret_slot,
            char_ret_len,
            ret_is_pointer,
            false,
            true,
        )
    }

    fn save_static_link_if_internal(&mut self, expr: &HirExpr, saved_sl: &mut Vec<(i64, i64)>) {
        if let HirExprKind::ProcRef(HirCallee::Proc(pid)) = &expr.kind
            && self.m.hir.procs[pid.0 as usize].host_proc.is_some()
            && self.m.proc_abis[pid].static_link_slot.is_some()
        {
            let (_, sl_off) = self.m.ensure_static_link_thunk(*pid);
            let sl_g = self.b.imm_data(sl_off);
            let prev = self.b.load(sl_g, LoadKind::I64);
            let save_s = self.b.alloc_synthetic_local();
            self.b.store_local(save_s, prev, StoreKind::I64);
            saved_sl.push((sl_off, save_s));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_call(
        &mut self,
        callee: &HirCallee,
        args: &[HirCallArg],
        ret_ty: &FType,
        has_alt_returns: bool,
        call_ret_is_pointer: bool,
        call_ret_is_allocatable: bool,
        deref_scalar_ptr: bool,
    ) -> RVal {
        let kind = if ret_ty.base == BaseType::Void {
            SubprogramKind::Subroutine
        } else {
            SubprogramKind::Function
        };
        let ret_is_pointer = call_ret_is_pointer
            || match callee {
                HirCallee::Proc(pid) => self.m.hir.procs[pid.0 as usize].ret_is_pointer,
                HirCallee::Extern(eid) => self.m.hir.extern_procs[eid.0 as usize].ret_is_pointer,
                _ => false,
            };
        let ret_is_allocatable = call_ret_is_allocatable
            || match callee {
                HirCallee::Proc(pid) => self.m.hir.procs[pid.0 as usize].ret_is_allocatable,
                HirCallee::Extern(eid) => {
                    self.m.hir.extern_procs[eid.0 as usize].ret_is_allocatable
                }
                _ => false,
            };
        let ret_abi = match callee {
            HirCallee::Proc(pid) => self.m.proc_abis[pid].ret.clone(),
            _ => classify_ret_abi(
                self.m.target,
                kind,
                ret_ty,
                has_alt_returns,
                ret_is_pointer,
                ret_is_allocatable,
            ),
        };

        let mut buf = CallArgBuf::new();
        let mut temps_to_free: Vec<ValueId> = Vec::new();
        let mut array_temps_to_free: Vec<(ValueId, ValueId, usize, BaseType)> = Vec::new();
        let mut scalar_temps_to_free: Vec<(ValueId, DerivedId)> = Vec::new();
        let mut saved_sl: Vec<(i64, i64)> = Vec::new();
        // `(orig_desc, temp_desc, temp_buf, rank, base, guard_nonnull)` for copy-out after call.
        let mut copy_outs: Vec<(ValueId, ValueId, ValueId, usize, BaseType, bool)> = Vec::new();

        // 1. Leading hidden return buffer arguments.
        let mut ret_slot: Option<i64> = None;
        let mut ret_char_len: Option<ValueId> = None;
        match &ret_abi {
            RetAbi::CharHidden => {
                let len_val = match ret_ty.base {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => self.b.imm(256),
                };
                let alloc_sz = self.clamp_min_i64(len_val, 1);
                let cbuf = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                buf.push(cbuf, false, 8);
                buf.push(len_val, false, 8);
                ret_char_len = Some(len_val);
                let ps = self.b.alloc_synthetic_local();
                self.b.store_local(ps, cbuf, StoreKind::I64);
                ret_slot = Some(ps);
            }
            RetAbi::ComplexOutPtr { kind } => {
                let s = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                let addr = self.b.local_addr(s);
                buf.push(addr, false, 8);
                ret_slot = Some(s);
            }
            RetAbi::HiddenPtr => {
                let use_desc = ret_uses_descriptor(ret_ty);
                let sz = self.m.hir.types.storage_size_of(ret_ty, use_desc).max(16) as i64;
                let al = self.m.hir.types.storage_align_of(ret_ty, use_desc).max(8) as i64;
                let s = self.b.alloc_synthetic_struct(sz, al);
                let addr = self.b.local_addr(s);
                if self.m.hir.types.type_has_allocatable(ret_ty) {
                    self.b.mzero(addr, sz, al as u32);
                }
                buf.push(addr, false, 8);
                ret_slot = Some(s);
            }
            RetAbi::ComplexRegs { kind, .. } => {
                let s = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(s);
            }
            _ => {}
        }

        // 2. User arguments.
        for a in args {
            match a {
                HirCallArg::Absent {
                    is_char,
                    pass_by_value,
                    base,
                } => buf.push_absent(self, *is_char, *pass_by_value, *base),
                HirCallArg::Expr {
                    expr,
                    pass_by_value,
                    is_value,
                    pass_as_descriptor,
                    is_proc_arg,
                    pass_char_len,
                    formal_is_opt_non_ap,
                    formal_is_pointer,
                    formal_is_assumed_rank,
                    formal_rank,
                    may_write,
                    force_copy,
                } => {
                    if *is_proc_arg {
                        self.save_static_link_if_internal(expr, &mut saved_sl);
                        let p = match self.eval_expr(expr) {
                            RVal::ProcPtr(fp) => fp,
                            RVal::Scalar(v) => v,
                            _ => self.b.imm(0),
                        };
                        buf.push(p, false, 8);
                        continue;
                    }
                    if let Some((inner, target_base)) = self.opt_value_cast_inner(
                        expr,
                        *formal_is_opt_non_ap,
                        *is_value,
                        *force_copy,
                    ) {
                        if is_null_intrinsic_expr(inner) {
                            buf.push(self.b.imm(0), false, 8);
                            if *pass_char_len {
                                buf.trailing_char_lens.push(self.b.imm(0));
                            }
                            continue;
                        }
                        if expr.ty.is_array() {
                            let (tdesc, tbuf) = self.eval_opt_value_cast_array(inner, target_base);
                            buf.push(if *pass_as_descriptor { tdesc } else { tbuf }, false, 8);
                            temps_to_free.push(tbuf);
                            continue;
                        }
                        let ptr = self.eval_opt_value_cast_scalar(inner, target_base);
                        buf.push(ptr, false, 8);
                        continue;
                    }
                    if is_null_intrinsic_expr(expr) {
                        let mut mold_char_len = None;
                        if *pass_as_descriptor && *formal_is_pointer {
                            let fr = if *formal_rank > 0 {
                                *formal_rank
                            } else {
                                expr.ty.rank()
                            };
                            let nbytes = if fr > 0 {
                                desc_size_bytes(fr) as i64
                            } else {
                                16
                            };
                            let slot = self.b.alloc_synthetic_struct(nbytes, 8);
                            let addr = self.b.local_addr(slot);
                            self.b.mzero(addr, nbytes, 8);
                            if let HirExprKind::IntrinsicCall {
                                args: null_args, ..
                            } = &expr.kind
                                && let Some(Some(mold)) = null_args.first()
                                && mold.ty.base.is_character()
                            {
                                let cl = self.eval_descriptor_actual_char_len(mold, None, None);
                                if fr > 0 {
                                    self.desc_store_i64(addr, DESC_OFF_ELEM_SIZE, cl);
                                }
                                mold_char_len = Some(cl);
                            }
                            buf.push(addr, false, 8);
                        } else {
                            buf.push(self.b.imm(0), false, 8);
                        }
                        if *pass_char_len {
                            buf.trailing_char_lens
                                .push(mold_char_len.unwrap_or_else(|| self.b.imm(0)));
                        }
                        continue;
                    }
                    if *pass_by_value && expr.ty.is_scalar() && expr.ty.base.is_direct_abi_scalar()
                    {
                        let RVal::Scalar(v) = self.eval_expr(expr) else {
                            buf.push(self.b.imm(0), false, 8);
                            continue;
                        };
                        let (_, _, is_fp, _, bytes) = load_store_for_scalar(expr.ty.base);
                        buf.push(v, is_fp, bytes);
                        continue;
                    }
                    if *pass_as_descriptor {
                        if !*force_copy
                            && let HirExprKind::Local(lid) = &expr.kind
                            && self.is_optional_param_local(*lid)
                        {
                            let loc = &self.proc.locals[lid.0 as usize];
                            if loc.ty.is_array()
                                && !loc.ty.uses_descriptor()
                                && !loc.is_allocatable
                                && !loc.is_pointer
                            {
                                let dp_s = self.b.alloc_synthetic_local();
                                let z = self.b.imm(0);
                                self.b.store_local(dp_s, z, StoreKind::I64);
                                let raw = self.eval_local_addr(*lid);
                                let pres_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(raw, pres_bb, done_bb);
                                self.b.switch_to(pres_bb);
                                let d = self.build_local_array_desc(*lid);
                                self.b.store_local(dp_s, d, StoreKind::I64);
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                                let dp = self.b.load_local(dp_s, LoadKind::I64);
                                buf.push(dp, false, 8);
                                if *pass_char_len {
                                    buf.trailing_char_lens.push(self.eval_local_char_len(*lid));
                                }
                                continue;
                            }
                        }
                        if expr.ty.is_array()
                            && let RVal::Array {
                                desc_ptr,
                                owned_buf,
                            } = self.eval_expr(expr)
                        {
                            let (desc_ptr, owned_buf) = if *force_copy && owned_buf.is_none() {
                                let (tdesc, tbuf) = self.clone_array_to_temp(
                                    desc_ptr,
                                    expr.ty.rank(),
                                    expr.ty.base,
                                );
                                (tdesc, Some(tbuf))
                            } else {
                                (desc_ptr, owned_buf)
                            };
                            let dp = if *formal_is_opt_non_ap
                                && self.is_allocatable_or_pointer_expr(expr)
                            {
                                let dp_s = self.b.alloc_synthetic_local();
                                let z = self.b.imm(0);
                                self.b.store_local(dp_s, z, StoreKind::I64);
                                let base_p = self.load_i64_if_nonnull(desc_ptr, 0);
                                let pres_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(base_p, pres_bb, done_bb);
                                self.b.switch_to(pres_bb);
                                self.b.store_local(dp_s, desc_ptr, StoreKind::I64);
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                                self.b.load_local(dp_s, LoadKind::I64)
                            } else {
                                desc_ptr
                            };
                            buf.push(dp, false, 8);
                            if *pass_char_len {
                                let cl = self.eval_descriptor_actual_char_len(expr, Some(dp), None);
                                buf.trailing_char_lens.push(cl);
                            }
                            if let Some(ob) = owned_buf {
                                array_temps_to_free.push((
                                    desc_ptr,
                                    ob,
                                    expr.ty.rank(),
                                    expr.ty.base,
                                ));
                            }
                            continue;
                        }
                        if *formal_is_assumed_rank {
                            // Scalar actual passed to an assumed-rank `A(..)` dummy:
                            // wrap into a 24-byte rank-0 descriptor `{ base_ptr, elem_size, 0 }`.
                            let dslot = self.b.alloc_synthetic_struct(DESC_HEADER_BYTES as i64, 8);
                            let daddr = self.b.local_addr(dslot);
                            let z = self.b.imm(0);
                            if expr.ty.base.is_character() {
                                let (cp, cl) = match self.eval_expr(expr) {
                                    RVal::Char { ptr, len } => (ptr, len),
                                    _ => (z, z),
                                };
                                self.b.store(daddr, cp, StoreKind::I64);
                                self.desc_store_i64(daddr, DESC_OFF_ELEM_SIZE, cl);
                                self.desc_store_i64(daddr, DESC_OFF_RANK, z);
                                buf.push(daddr, false, 8);
                                if *pass_char_len {
                                    buf.trailing_char_lens.push(cl);
                                }
                            } else {
                                let (target_addr, owned_agg) =
                                    self.eval_expr_addr_or_spill_owned(expr);
                                if let Some(oa) = owned_agg {
                                    scalar_temps_to_free.push(oa);
                                }
                                let esz = self.b.imm(self.elem_size_bytes(expr.ty.base));
                                self.b.store(daddr, target_addr, StoreKind::I64);
                                self.desc_store_i64(daddr, DESC_OFF_ELEM_SIZE, esz);
                                self.desc_store_i64(daddr, DESC_OFF_RANK, z);
                                buf.push(daddr, false, 8);
                            }
                            continue;
                        }
                        let slot_layout_matches = !expr.ty.base.is_character()
                            || *pass_char_len
                            || matches!(expr.ty.base, BaseType::Character(CharLen::Deferred));
                        if self.has_allocatable_or_pointer_slot(expr) && slot_layout_matches {
                            let (p, owned_agg) = self.eval_slot_addr_owned(expr);
                            if let Some(oa) = owned_agg {
                                scalar_temps_to_free.push(oa);
                            }
                            buf.push(p, false, 8);
                            if *pass_char_len {
                                let cl = self.eval_descriptor_actual_char_len(expr, None, Some(p));
                                buf.trailing_char_lens.push(cl);
                            }
                            continue;
                        }
                        // Non-pointer scalar target (or non-pointer optional dummy) passed to
                        // `POINTER, INTENT(IN)` dummy: spill its address into a stack pointer slot.
                        let opt_pres = match &expr.kind {
                            HirExprKind::Local(lid)
                            | HirExprKind::ProcRef(HirCallee::DummyProc(lid))
                                if self.is_optional_param_local(*lid) =>
                            {
                                Some(self.opt_local_present_val(*lid))
                            }
                            _ => None,
                        };
                        let out_p_s = self.b.alloc_synthetic_local();
                        let out_l_s = (*pass_char_len).then(|| self.b.alloc_synthetic_local());
                        let z = self.b.imm(0);
                        self.b.store_local(out_p_s, z, StoreKind::I64);
                        if let Some(ls) = out_l_s {
                            self.b.store_local(ls, z, StoreKind::I64);
                        }
                        let done_bb = opt_pres.map(|pv| {
                            let pres_bb = self.b.new_block();
                            let d_bb = self.b.new_block();
                            self.b.branch_nonzero(pv, pres_bb, d_bb);
                            self.b.switch_to(pres_bb);
                            d_bb
                        });
                        if expr.ty.base == BaseType::Procedure {
                            self.save_static_link_if_internal(expr, &mut saved_sl);
                            let fp = match self.eval_expr(expr) {
                                RVal::ProcPtr(v) | RVal::Scalar(v) => v,
                                _ => self.b.imm(0),
                            };
                            let slot = self.b.alloc_synthetic_struct(8, 8);
                            let addr = self.b.local_addr(slot);
                            self.b.store(addr, fp, StoreKind::I64);
                            self.b.store_local(out_p_s, addr, StoreKind::I64);
                        } else if expr.ty.base.is_character() {
                            let (cp, cl) = match self.eval_expr(expr) {
                                RVal::Char { ptr, len } => (ptr, len),
                                _ => (self.b.imm(0), self.b.imm(0)),
                            };
                            let slot = self.b.alloc_synthetic_struct(16, 8);
                            let addr = self.b.local_addr(slot);
                            self.b.store(addr, cp, StoreKind::I64);
                            let lp = self.b.binop_imm(BinOp::Add, addr, 8);
                            self.b.store(lp, cl, StoreKind::I64);
                            self.b.store_local(out_p_s, addr, StoreKind::I64);
                            if let Some(ls) = out_l_s {
                                self.b.store_local(ls, cl, StoreKind::I64);
                            }
                        } else {
                            let (target_addr, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
                            if let Some(oa) = owned_agg {
                                scalar_temps_to_free.push(oa);
                            }
                            let slot = self.b.alloc_synthetic_struct(8, 8);
                            let addr = self.b.local_addr(slot);
                            self.b.store(addr, target_addr, StoreKind::I64);
                            self.b.store_local(out_p_s, addr, StoreKind::I64);
                        }
                        if let Some(d_bb) = done_bb {
                            self.b.jmp(d_bb);
                            self.b.switch_to(d_bb);
                        }
                        buf.push(self.b.load_local(out_p_s, LoadKind::I64), false, 8);
                        if let Some(ls) = out_l_s {
                            buf.trailing_char_lens
                                .push(self.b.load_local(ls, LoadKind::I64));
                        }
                        continue;
                    }
                    // Passing an array section, expression, or descriptor/pointer array to a
                    // non-descriptor F77 routine: copy-in to contiguous temp and copy-out on return!
                    let needs_copy_in_out = expr.ty.is_array()
                        && (*force_copy
                            || match &expr.kind {
                                HirExprKind::Local(lid) => {
                                    let loc = &self.proc.locals[lid.0 as usize];
                                    loc.ty.uses_descriptor() || loc.is_pointer
                                }
                                HirExprKind::Global(gid) => {
                                    let g = &self.m.hir.globals[gid.0 as usize];
                                    g.ty.uses_descriptor() || g.is_pointer
                                }
                                HirExprKind::Field {
                                    base,
                                    derived_id,
                                    field_idx,
                                } => {
                                    let f = &self.m.hir.types.get_derived(*derived_id).fields
                                        [*field_idx];
                                    base.ty.is_array()
                                        || !self.is_writable_array_lvalue(base)
                                        || f.ty.uses_descriptor()
                                        || f.is_pointer
                                }
                                HirExprKind::Const(_) => false,
                                _ => true,
                            });
                    if needs_copy_in_out {
                        if let HirExprKind::Local(lid) = &expr.kind
                            && self.is_optional_param_local(*lid)
                        {
                            let tbuf_s = self.b.alloc_synthetic_local();
                            let tdesc_s = self.b.alloc_synthetic_local();
                            let odesc_s = self.b.alloc_synthetic_local();
                            let clen_s = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(tbuf_s, z, StoreKind::I64);
                            self.b.store_local(tdesc_s, z, StoreKind::I64);
                            self.b.store_local(odesc_s, z, StoreKind::I64);
                            self.b.store_local(clen_s, z, StoreKind::I64);
                            let raw = self.eval_local_addr(*lid);
                            let pres_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(raw, pres_bb, done_bb);
                            self.b.switch_to(pres_bb);
                            let rank = expr.ty.rank();
                            if let RVal::Array { desc_ptr, .. } = self.eval_expr(expr) {
                                if self.is_allocatable_or_pointer_expr(expr) {
                                    let bp = self.b.load(desc_ptr, LoadKind::I64);
                                    let alloc_bb = self.b.new_block();
                                    self.b.branch_nonzero(bp, alloc_bb, done_bb);
                                    self.b.switch_to(alloc_bb);
                                }
                                let (tdesc, tbuf) =
                                    self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
                                self.b.store_local(tbuf_s, tbuf, StoreKind::I64);
                                self.b.store_local(tdesc_s, tdesc, StoreKind::I64);
                                self.b.store_local(odesc_s, desc_ptr, StoreKind::I64);
                                if expr.ty.base.is_character() {
                                    let cl = self.load_desc_elem_size(desc_ptr);
                                    self.b.store_local(clen_s, cl, StoreKind::I64);
                                }
                            }
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let tbuf = self.b.load_local(tbuf_s, LoadKind::I64);
                            let tdesc = self.b.load_local(tdesc_s, LoadKind::I64);
                            let odesc = self.b.load_local(odesc_s, LoadKind::I64);
                            buf.push(tbuf, false, 8);
                            if *is_value || !*may_write {
                                array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                            } else {
                                copy_outs.push((odesc, tdesc, tbuf, rank, expr.ty.base, true));
                            }
                            if expr.ty.base.is_character() {
                                buf.trailing_char_lens
                                    .push(self.b.load_local(clen_s, LoadKind::I64));
                            }
                            continue;
                        }
                        let RVal::Array {
                            desc_ptr,
                            owned_buf,
                        } = self.eval_expr(expr)
                        else {
                            buf.push(self.b.imm(0), false, 8);
                            if *pass_char_len {
                                buf.trailing_char_lens.push(self.b.imm(0));
                            }
                            continue;
                        };
                        let rank = expr.ty.rank();
                        if self.is_allocatable_or_pointer_expr(expr) {
                            let tbuf_s = self.b.alloc_synthetic_local();
                            let tdesc_s = self.b.alloc_synthetic_local();
                            let clen_s = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(tbuf_s, z, StoreKind::I64);
                            self.b.store_local(tdesc_s, z, StoreKind::I64);
                            self.b.store_local(clen_s, z, StoreKind::I64);
                            let bp = self.b.load(desc_ptr, LoadKind::I64);
                            let alloc_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(bp, alloc_bb, done_bb);
                            self.b.switch_to(alloc_bb);
                            let (tdesc, tbuf) =
                                self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
                            self.b.store_local(tbuf_s, tbuf, StoreKind::I64);
                            self.b.store_local(tdesc_s, tdesc, StoreKind::I64);
                            if expr.ty.base.is_character() {
                                let cl = self.load_desc_elem_size(desc_ptr);
                                self.b.store_local(clen_s, cl, StoreKind::I64);
                            }
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let tbuf = self.b.load_local(tbuf_s, LoadKind::I64);
                            let tdesc = self.b.load_local(tdesc_s, LoadKind::I64);
                            buf.push(tbuf, false, 8);
                            if let Some(ob) = owned_buf {
                                array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                                array_temps_to_free.push((desc_ptr, ob, rank, expr.ty.base));
                            } else if !*is_value
                                && *may_write
                                && self.is_writable_array_lvalue(expr)
                            {
                                copy_outs.push((desc_ptr, tdesc, tbuf, rank, expr.ty.base, true));
                            } else {
                                array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                            }
                            if expr.ty.base.is_character() {
                                buf.trailing_char_lens
                                    .push(self.b.load_local(clen_s, LoadKind::I64));
                            }
                            continue;
                        }
                        let (tdesc, tbuf) = self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
                        buf.push(tbuf, false, 8);
                        if let Some(ob) = owned_buf {
                            array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                            array_temps_to_free.push((desc_ptr, ob, rank, expr.ty.base));
                        } else if !*is_value && *may_write && self.is_writable_array_lvalue(expr) {
                            copy_outs.push((desc_ptr, tdesc, tbuf, rank, expr.ty.base, false));
                        } else {
                            array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                        }
                        if expr.ty.base.is_character() {
                            buf.trailing_char_lens
                                .push(self.load_desc_elem_size(desc_ptr));
                        }
                        continue;
                    }
                    // Character argument: push char buffer ptr AND record hidden trailing length!
                    if expr.ty.base.is_character() {
                        if expr.ty.is_array() {
                            let RVal::Array {
                                desc_ptr,
                                owned_buf,
                            } = self.eval_expr(expr)
                            else {
                                buf.push(self.b.imm(0), false, 8);
                                buf.trailing_char_lens.push(self.b.imm(1));
                                continue;
                            };
                            let opt_local = matches!(
                                &expr.kind,
                                HirExprKind::Local(lid) if self.is_optional_param_local(*lid)
                            );
                            let bp = if opt_local {
                                self.load_i64_if_nonnull(desc_ptr, 0)
                            } else {
                                self.b.load(desc_ptr, LoadKind::I64)
                            };
                            buf.push(bp, false, 8);
                            let cl = if opt_local {
                                self.load_i64_if_nonnull(desc_ptr, DESC_OFF_ELEM_SIZE)
                            } else {
                                self.load_desc_elem_size(desc_ptr)
                            };
                            buf.trailing_char_lens.push(cl);
                            if let Some(ob) = owned_buf {
                                temps_to_free.push(ob);
                            }
                        } else {
                            let RVal::Char { ptr, len } = self.eval_expr(expr) else {
                                buf.push(self.b.imm(0), false, 8);
                                buf.trailing_char_lens.push(self.b.imm(0));
                                continue;
                            };
                            if *force_copy {
                                let cl_c = self.clamp_min_i64(len, 0);
                                let asz = self.clamp_min_i64(cl_c, 1);
                                let cbuf =
                                    self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
                                self.emit_guarded_memcpy(cbuf, ptr, cl_c);
                                buf.push(cbuf, false, 8);
                                buf.trailing_char_lens.push(cl_c);
                            } else {
                                buf.push(ptr, false, 8);
                                buf.trailing_char_lens.push(len);
                            }
                        }
                        continue;
                    }
                    // Normal Fortran pass-by-reference pointer argument.
                    if *force_copy && expr.ty.is_scalar() {
                        let rv = self.eval_expr(expr);
                        match rv {
                            RVal::Aggregate {
                                ptr,
                                derived_id,
                                owned: true,
                            } => {
                                if self.m.hir.types.derived_has_allocatable(derived_id) {
                                    scalar_temps_to_free.push((ptr, derived_id));
                                }
                                buf.push(ptr, false, 8);
                            }
                            _ => {
                                let sz = self.m.hir.types.base_size_of(expr.ty.base).max(8) as i64;
                                let al = self.m.hir.types.base_align_of(expr.ty.base).max(8) as i64;
                                let slot = self.b.alloc_synthetic_struct(sz, al);
                                let addr = self.b.local_addr(slot);
                                if let BaseType::Derived(did) = expr.ty.base
                                    && self.m.hir.types.derived_has_allocatable(did)
                                {
                                    self.b.mzero(addr, sz, al as u32);
                                    scalar_temps_to_free.push((addr, did));
                                }
                                self.store_rval_to_ptr(addr, &rv, expr.ty.base, None);
                                buf.push(addr, false, 8);
                            }
                        }
                    } else {
                        let (ptr, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
                        if let Some(oa) = owned_agg {
                            scalar_temps_to_free.push(oa);
                        }
                        buf.push(ptr, false, 8);
                    }
                }
            }
        }

        let static_link = match callee {
            HirCallee::Proc(pid) => self.resolve_static_link(*pid),
            _ => None,
        };
        let res = self.dispatch_callee_call(callee, &ret_abi, ret_slot, buf, static_link);

        // Restore saved static links for re-entrant internal procedure callbacks.
        for (sl_off, save_s) in saved_sl.into_iter().rev() {
            let prev = self.b.load_local(save_s, LoadKind::I64);
            let sl_g = self.b.imm_data(sl_off);
            self.b.store(sl_g, prev, StoreKind::I64);
        }

        // Copy-out modified elements back into non-contiguous array sections.
        for (orig_desc, temp_desc, temp_buf, rank, base, guard_nonnull) in copy_outs {
            let skip_bb = if guard_nonnull {
                let do_bb = self.b.new_block();
                let sk_bb = self.b.new_block();
                self.b.branch_nonzero(temp_buf, do_bb, sk_bb);
                self.b.switch_to(do_bb);
                Some(sk_bb)
            } else {
                None
            };
            let esz = self.load_desc_elem_size(orig_desc);
            self.emit_array_zip2(orig_desc, temp_desc, rank, |this, op, tp| {
                let rv = this.load_rval_from_ptr(tp, base, Some(esz));
                this.store_rval_to_ptr(op, &rv, base, Some(esz));
            });
            self.emit_free_array_temp_raw(temp_desc, temp_buf, rank, base);
            if let Some(sk_bb) = skip_bb {
                self.b.jmp(sk_bb);
                self.b.switch_to(sk_bb);
            }
        }
        for (p, did) in scalar_temps_to_free {
            self.emit_dealloc_derived_if_nonnull(p, did);
        }
        for (d, ob, rank, base) in array_temps_to_free {
            self.emit_free_array_temp_raw(d, ob, rank, base);
        }
        for ob in temps_to_free {
            self.emit_free(ob);
        }

        self.unpack_call_return(
            res,
            &ret_abi,
            ret_ty,
            ret_slot,
            ret_char_len,
            ret_is_pointer,
            ret_is_allocatable,
            deref_scalar_ptr,
        )
    }

    pub(crate) fn eval_descriptor_actual_char_len(
        &mut self,
        expr: &HirExpr,
        desc_ptr: Option<ValueId>,
        slot_ptr: Option<ValueId>,
    ) -> ValueId {
        if let BaseType::Character(CharLen::Const(n)) = expr.ty.base {
            return self.b.imm(n as i64);
        }
        if matches!(expr.ty.base, BaseType::Character(CharLen::Deferred)) {
            if let Some(dp) = desc_ptr {
                return self.load_i64_if_nonnull(dp, DESC_OFF_ELEM_SIZE);
            }
            let sp = slot_ptr.unwrap_or_else(|| self.eval_slot_addr(expr));
            return self.load_i64_if_nonnull(sp, 8);
        }
        if let HirExprKind::Local(lid) = &expr.kind {
            return self.eval_local_char_len(*lid);
        }
        if let Some(dp) = desc_ptr {
            return self.load_i64_if_nonnull(dp, DESC_OFF_ELEM_SIZE);
        }
        self.b.imm(self.elem_size_bytes(expr.ty.base))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_defined_assign_call_raw(
        &mut self,
        callee: &HirCallee,
        lhs_ptr: ValueId,
        lhs_char_len: Option<ValueId>,
        rhs_ptr: ValueId,
        rhs_base: BaseType,
        rhs_pass_by_value: bool,
        rhs_is_value: bool,
        rhs_is_scalar: bool,
        rhs_char_len: Option<ValueId>,
    ) {
        let mut buf = CallArgBuf::new();
        buf.push(lhs_ptr, false, 8);
        if let Some(lcl) = lhs_char_len {
            buf.trailing_char_lens.push(lcl);
        }
        let mut temp_agg_to_free: Option<(ValueId, DerivedId)> = None;
        if rhs_pass_by_value && rhs_is_scalar && rhs_base.is_direct_abi_scalar() {
            let (lk, _, is_fp, is_f32, bytes) = load_store_for_scalar(rhs_base);
            let v = self.b.load(rhs_ptr, lk);
            let v = if is_f32 { self.b.mark_f32(v) } else { v };
            buf.push(v, is_fp, bytes);
        } else if rhs_is_value && rhs_is_scalar {
            if rhs_base.is_character() {
                let rcl =
                    rhs_char_len.unwrap_or_else(|| self.b.imm(self.elem_size_bytes(rhs_base)));
                let cl_c = self.clamp_min_i64(rcl, 0);
                let out_p_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(out_p_s, z, StoreKind::I64);
                let cp_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(rhs_ptr, cp_bb, done_bb);
                self.b.switch_to(cp_bb);
                let asz = self.clamp_min_i64(cl_c, 1);
                let cbuf = self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
                self.emit_guarded_memcpy(cbuf, rhs_ptr, cl_c);
                self.b.store_local(out_p_s, cbuf, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                buf.push(self.b.load_local(out_p_s, LoadKind::I64), false, 8);
                if rhs_char_len.is_some() {
                    buf.trailing_char_lens.push(cl_c);
                }
            } else {
                let sz = self.m.hir.types.base_size_of(rhs_base).max(1) as i64;
                let al = self.m.hir.types.base_align_of(rhs_base).max(1) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                let addr = self.b.local_addr(slot);
                let out_p_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(out_p_s, z, StoreKind::I64);
                let cp_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(rhs_ptr, cp_bb, done_bb);
                self.b.switch_to(cp_bb);
                if matches!(
                    rhs_base,
                    BaseType::Derived(did) if self.m.hir.types.derived_has_allocatable(did)
                ) {
                    self.b.mzero(addr, sz, al as u32);
                }
                let rv = self.load_rval_from_ptr(rhs_ptr, rhs_base, None);
                self.store_rval_to_ptr(addr, &rv, rhs_base, None);
                self.b.store_local(out_p_s, addr, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let out_p = self.b.load_local(out_p_s, LoadKind::I64);
                if let BaseType::Derived(did) = rhs_base
                    && self.m.hir.types.derived_has_allocatable(did)
                {
                    temp_agg_to_free = Some((out_p, did));
                }
                buf.push(out_p, false, 8);
            }
        } else {
            buf.push(rhs_ptr, false, 8);
            if let Some(rcl) = rhs_char_len {
                buf.trailing_char_lens.push(rcl);
            }
        }
        let static_link = match callee {
            HirCallee::Proc(pid) => self.resolve_static_link(*pid),
            _ => None,
        };
        let _ = self.dispatch_callee_call(callee, &RetAbi::Void, None, buf, static_link);
        if let Some((p, did)) = temp_agg_to_free {
            self.emit_dealloc_derived_if_nonnull(p, did);
        }
    }

    pub(crate) fn has_allocatable_or_pointer_slot(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Local(lid) => {
                let loc = &self.proc.locals[lid.0 as usize];
                loc.is_pointer || loc.is_allocatable
            }
            HirExprKind::Global(gid) => {
                let g = &self.m.hir.globals[gid.0 as usize];
                g.is_pointer || g.is_allocatable
            }
            HirExprKind::Field {
                derived_id,
                field_idx,
                ..
            } => {
                let f = &self.m.hir.types.get_derived(*derived_id).fields[*field_idx];
                f.is_pointer || f.is_allocatable
            }
            _ => false,
        }
    }

    pub(crate) fn is_allocatable_or_pointer_expr(&self, expr: &HirExpr) -> bool {
        self.has_allocatable_or_pointer_slot(expr)
            || matches!(
                expr.kind,
                HirExprKind::Call {
                    is_elemental: false,
                    ret_is_pointer: true,
                    ..
                } | HirExprKind::Call {
                    is_elemental: false,
                    ret_is_allocatable: true,
                    ..
                }
            )
    }

    fn is_writable_array_lvalue(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::Call {
                is_elemental: false,
                ret_is_pointer: true,
                ..
            } => true,
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                self.m.hir.types.get_derived(*derived_id).fields[*field_idx].is_pointer
                    || self.is_writable_array_lvalue(base)
            }
            HirExprKind::ArrayIndex { base, .. } | HirExprKind::Substring { base, .. } => {
                self.is_writable_array_lvalue(base)
            }
            HirExprKind::ArraySection { base, subscripts } => {
                subscripts
                    .iter()
                    .all(|s| !matches!(s, HirSubscript::Vector(_)))
                    && self.is_writable_array_lvalue(base)
            }
            _ => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn unpack_call_return(
        &mut self,
        res: ValueId,
        ret_abi: &RetAbi,
        ret_ty: &FType,
        ret_slot: Option<i64>,
        ret_char_len: Option<ValueId>,
        ret_is_pointer: bool,
        ret_is_allocatable: bool,
        deref_scalar_ptr: bool,
    ) -> RVal {
        match ret_abi {
            RetAbi::Void => RVal::Scalar(self.b.imm(0)),
            RetAbi::AltReturnI32 => RVal::Scalar(self.b.extend(res, LoadKind::I32)),
            RetAbi::Scalar(bt) => {
                if ret_is_pointer
                    && ret_ty.is_scalar()
                    && ret_ty.base != BaseType::Procedure
                    && !matches!(
                        ret_ty.base,
                        BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                    )
                {
                    return if deref_scalar_ptr {
                        self.load_rval_from_ptr(res, ret_ty.base, None)
                    } else {
                        RVal::Scalar(res)
                    };
                }
                if ret_is_allocatable
                    && ret_ty.is_scalar()
                    && ret_ty.base != BaseType::Procedure
                    && !matches!(
                        ret_ty.base,
                        BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                    )
                {
                    if let BaseType::Character(cl) = ret_ty.base {
                        let clen = match cl {
                            CharLen::Const(n) => self.b.imm(n as i64),
                            _ => self.b.imm(0),
                        };
                        let out_p_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(out_p_s, z, StoreKind::I64);
                        let cp_bb = self.b.new_block();
                        let done_bb = self.b.new_block();
                        self.b.branch_nonzero(res, cp_bb, done_bb);
                        self.b.switch_to(cp_bb);
                        let cl_c = self.clamp_min_i64(clen, 0);
                        let alloc_sz = self.clamp_min_i64(cl_c, 1);
                        let stack_buf = self
                            .b
                            .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                        self.emit_guarded_memcpy(stack_buf, res, cl_c);
                        self.emit_free(res);
                        self.b.store_local(out_p_s, stack_buf, StoreKind::I64);
                        self.b.jmp(done_bb);
                        self.b.switch_to(done_bb);
                        return RVal::Char {
                            ptr: self.b.load_local(out_p_s, LoadKind::I64),
                            len: clen,
                        };
                    }
                    let sz = self.m.hir.types.base_size_of(ret_ty.base).max(8) as i64;
                    let al = self.m.hir.types.base_align_of(ret_ty.base).max(8) as i64;
                    let slot = self.b.alloc_synthetic_struct(sz, al);
                    let tmp = self.b.local_addr(slot);
                    let out_p_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(out_p_s, z, StoreKind::I64);
                    if deref_scalar_ptr && !matches!(ret_ty.base, BaseType::Derived(_)) {
                        self.b.mzero(tmp, sz, al as u32);
                    }
                    let cp_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(res, cp_bb, done_bb);
                    self.b.switch_to(cp_bb);
                    let copy_sz = self.m.hir.types.base_size_of(ret_ty.base).max(1) as i64;
                    let copy_al = self.m.hir.types.base_align_of(ret_ty.base).max(1) as u32;
                    self.b.mcpy(tmp, res, copy_sz, copy_al);
                    self.emit_free(res);
                    self.b.store_local(out_p_s, tmp, StoreKind::I64);
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                    if let BaseType::Derived(did) = ret_ty.base {
                        return RVal::Aggregate {
                            ptr: self.b.load_local(out_p_s, LoadKind::I64),
                            derived_id: did,
                            owned: true,
                        };
                    }
                    return if deref_scalar_ptr {
                        self.load_rval_from_ptr(tmp, ret_ty.base, None)
                    } else {
                        RVal::Scalar(self.b.load_local(out_p_s, LoadKind::I64))
                    };
                }
                let v = match bt {
                    BaseType::Real(4) => self.b.mark_f32(res),
                    BaseType::Integer(1) | BaseType::Logical(1) => self.b.extend(res, LoadKind::I8),
                    BaseType::Integer(2) | BaseType::Logical(2) => {
                        self.b.extend(res, LoadKind::I16)
                    }
                    BaseType::Integer(4) | BaseType::Logical(4) => {
                        self.b.extend(res, LoadKind::I32)
                    }
                    _ => res,
                };
                RVal::Scalar(v)
            }
            RetAbi::ComplexRegs { kind, .. } | RetAbi::ComplexOutPtr { kind } => {
                let addr = self.b.local_addr(ret_slot.expect("complex ret slot"));
                self.load_rval_from_ptr(addr, BaseType::Complex(*kind), None)
            }
            RetAbi::CharHidden => {
                let buf = self
                    .b
                    .load_local(ret_slot.expect("char ret slot"), LoadKind::I64);
                let len = ret_char_len.unwrap_or_else(|| self.b.imm(1));
                RVal::Char { ptr: buf, len }
            }
            RetAbi::HiddenPtr => {
                let addr = self.b.local_addr(ret_slot.expect("hidden ret slot"));
                if ret_ty.is_array() {
                    if ret_uses_descriptor(ret_ty) {
                        if !ret_is_pointer {
                            let one = self.b.imm(1);
                            for d in 0..ret_ty.rank() {
                                self.desc_store_i64(addr, desc_dim_lower_off(d), one);
                            }
                        }
                        let own = (!ret_is_pointer).then(|| self.b.load(addr, LoadKind::I64));
                        RVal::Array {
                            desc_ptr: addr,
                            owned_buf: own,
                        }
                    } else {
                        let esz = self.b.imm(self.elem_size_bytes(ret_ty.base));
                        let one = self.b.imm(1);
                        let dims: Vec<(ValueId, ValueId)> = ret_ty
                            .array
                            .as_ref()
                            .map(|a| {
                                a.dims
                                    .iter()
                                    .map(|sd| (one, self.b.imm(sd.const_extent().unwrap_or(0))))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let dptr = self.alloc_contiguous_desc(addr, esz, &dims);
                        if !ret_is_pointer
                            && let BaseType::Derived(did) = ret_ty.base
                            && self.m.hir.types.derived_has_allocatable(did)
                        {
                            let rank = ret_ty.rank();
                            let (tdesc, tbuf) = self.clone_array_to_temp(dptr, rank, ret_ty.base);
                            self.emit_array_foreach(dptr, rank, |this, ep| {
                                this.emit_dealloc_derived_components(ep, did, 0);
                            });
                            return RVal::Array {
                                desc_ptr: tdesc,
                                owned_buf: Some(tbuf),
                            };
                        }
                        RVal::Array {
                            desc_ptr: dptr,
                            owned_buf: None,
                        }
                    }
                } else if matches!(
                    ret_ty.base,
                    BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                ) {
                    let p = self.b.load(addr, LoadKind::I64);
                    let lp = self.b.binop_imm(BinOp::Add, addr, 8);
                    let l = self.b.load(lp, LoadKind::I64);
                    if ret_is_pointer {
                        RVal::Char { ptr: p, len: l }
                    } else {
                        let out_p_s = self.b.alloc_synthetic_local();
                        let out_l_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(out_p_s, z, StoreKind::I64);
                        self.b.store_local(out_l_s, z, StoreKind::I64);
                        let cp_bb = self.b.new_block();
                        let done_bb = self.b.new_block();
                        self.b.branch_nonzero(p, cp_bb, done_bb);
                        self.b.switch_to(cp_bb);
                        let cl = self.clamp_min_i64(l, 0);
                        let alloc_sz = self.clamp_min_i64(cl, 1);
                        let stack_buf = self
                            .b
                            .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                        self.emit_guarded_memcpy(stack_buf, p, cl);
                        self.emit_free(p);
                        self.b.store_local(out_p_s, stack_buf, StoreKind::I64);
                        self.b.store_local(out_l_s, cl, StoreKind::I64);
                        self.b.jmp(done_bb);
                        self.b.switch_to(done_bb);
                        RVal::Char {
                            ptr: self.b.load_local(out_p_s, LoadKind::I64),
                            len: self.b.load_local(out_l_s, LoadKind::I64),
                        }
                    }
                } else if let BaseType::Derived(did) = ret_ty.base {
                    RVal::Aggregate {
                        ptr: addr,
                        derived_id: did,
                        owned: !ret_is_pointer,
                    }
                } else {
                    self.load_rval_from_ptr(addr, ret_ty.base, None)
                }
            }
        }
    }

    fn opt_value_cast_inner<'e>(
        &self,
        expr: &'e HirExpr,
        formal_is_opt_non_ap: bool,
        is_value: bool,
        force_copy: bool,
    ) -> Option<(&'e HirExpr, BaseType)> {
        if !formal_is_opt_non_ap || !is_value || force_copy {
            return None;
        }
        let HirExprKind::Cast {
            expr: inner,
            target_base,
        } = &expr.kind
        else {
            return None;
        };
        let is_opt = matches!(
            &inner.kind,
            HirExprKind::Local(lid) if self.is_optional_param_local(*lid)
        );
        if is_opt || is_null_intrinsic_expr(inner) || self.is_allocatable_or_pointer_expr(inner) {
            Some((inner.as_ref(), *target_base))
        } else {
            None
        }
    }

    fn eval_opt_value_cast_scalar(&mut self, inner: &HirExpr, target_base: BaseType) -> ValueId {
        let (raw_p, owned_agg) = self.eval_expr_addr_or_spill_owned(inner);
        let sz = self.m.hir.types.base_size_of(target_base).max(8) as i64;
        let al = self.m.hir.types.base_align_of(target_base).max(8) as i64;
        let spill = self.b.alloc_synthetic_struct(sz, al);
        let spill_addr = self.b.local_addr(spill);
        let out_p_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(out_p_s, z, StoreKind::I64);
        let pres_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(raw_p, pres_bb, done_bb);
        self.b.switch_to(pres_bb);
        let rv = self.load_rval_from_ptr(raw_p, inner.ty.base, None);
        let cv = self.coerce_rval_base(rv, inner.ty.base, target_base);
        self.store_rval_to_ptr(spill_addr, &cv, target_base, None);
        self.b.store_local(out_p_s, spill_addr, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        if let Some((agg_ptr, did)) = owned_agg {
            self.emit_dealloc_derived_components(agg_ptr, did, 0);
        }
        self.b.load_local(out_p_s, LoadKind::I64)
    }

    fn eval_opt_value_cast_array(
        &mut self,
        inner: &HirExpr,
        target_base: BaseType,
    ) -> (ValueId, ValueId) {
        let tdesc_s = self.b.alloc_synthetic_local();
        let tbuf_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(tdesc_s, z, StoreKind::I64);
        self.b.store_local(tbuf_s, z, StoreKind::I64);
        let opt_lid = match &inner.kind {
            HirExprKind::Local(lid) if self.is_optional_param_local(*lid) => Some(*lid),
            _ => None,
        };
        let is_ap = self.is_allocatable_or_pointer_expr(inner);
        let done_bb = self.b.new_block();
        if let Some(lid) = opt_lid {
            let raw = self.eval_local_addr(lid);
            let pres_bb = self.b.new_block();
            self.b.branch_nonzero(raw, pres_bb, done_bb);
            self.b.switch_to(pres_bb);
        }
        if let RVal::Array {
            desc_ptr,
            owned_buf,
        } = self.eval_expr(inner)
        {
            let rank = inner.ty.rank();
            let copy_done_bb = if is_ap {
                let bp = self.b.load(desc_ptr, LoadKind::I64);
                let alloc_bb = self.b.new_block();
                let after_alloc_bb = self.b.new_block();
                self.b.branch_nonzero(bp, alloc_bb, after_alloc_bb);
                self.b.switch_to(alloc_bb);
                Some(after_alloc_bb)
            } else {
                None
            };
            let (tdesc, tbuf) = self.alloc_temp_array_like(desc_ptr, rank, target_base, false);
            let src_base = inner.ty.base;
            self.emit_array_zip2(tdesc, desc_ptr, rank, |this, dp, sp| {
                let rv = this.load_rval_from_ptr(sp, src_base, None);
                let cv = this.coerce_rval_base(rv, src_base, target_base);
                this.store_rval_to_ptr(dp, &cv, target_base, None);
            });
            self.b.store_local(tdesc_s, tdesc, StoreKind::I64);
            self.b.store_local(tbuf_s, tbuf, StoreKind::I64);
            if let Some(after_alloc_bb) = copy_done_bb {
                self.b.jmp(after_alloc_bb);
                self.b.switch_to(after_alloc_bb);
            }
            if let Some(ob) = owned_buf {
                self.emit_free_array_temp(desc_ptr, ob, &inner.ty);
            }
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        (
            self.b.load_local(tdesc_s, LoadKind::I64),
            self.b.load_local(tbuf_s, LoadKind::I64),
        )
    }
}

struct CallArgBuf {
    args: Vec<ValueId>,
    fp_mask: FpMask,
    widths: ArgWidths,
    low_word_mask: u64,
    trailing_char_lens: Vec<ValueId>,
}

impl CallArgBuf {
    fn new() -> Self {
        Self {
            args: Vec::new(),
            fp_mask: FpMask::EMPTY,
            widths: ArgWidths::default(),
            low_word_mask: 0,
            trailing_char_lens: Vec::new(),
        }
    }

    fn push(&mut self, val: ValueId, is_fp: bool, bytes: u32) {
        let idx = self.args.len();
        if is_fp {
            self.fp_mask.set(idx);
        }
        self.widths.set(idx, bytes);
        if !is_fp && bytes <= 4 && idx < 64 {
            self.low_word_mask |= 1u64 << idx;
        }
        self.args.push(val);
    }

    fn push_absent(
        &mut self,
        fg: &mut FuncIrGen<'_, '_>,
        is_char: bool,
        pass_by_value: bool,
        base: BaseType,
    ) {
        if pass_by_value && base.is_real() {
            let zv = if base.kind_value() <= 4 {
                fg.f32_const(0.0)
            } else {
                fg.f64_const(0.0)
            };
            self.push(zv, true, base.kind_value() as u32);
        } else if pass_by_value {
            let (_, _, is_fp, _, bytes) = load_store_for_scalar(base);
            self.push(fg.b.imm(0), is_fp, bytes);
        } else {
            self.push(fg.b.imm(0), false, 8);
            if is_char {
                self.trailing_char_lens.push(fg.b.imm(0));
            }
        }
    }
}

pub(crate) enum VecSubDim {
    Triplet {
        s_lo: ValueId,
        s_st: ValueId,
        lo: ValueId,
        step: ValueId,
        ext: ValueId,
    },
    Vector {
        s_lo: ValueId,
        s_st: ValueId,
        ibase: ValueId,
        istride: ValueId,
        idx_base: BaseType,
        ext: ValueId,
    },
}

impl VecSubDim {
    pub(crate) fn ext(&self) -> ValueId {
        match *self {
            Self::Triplet { ext, .. } | Self::Vector { ext, .. } => ext,
        }
    }
}

pub(crate) enum VecSubProj<'a> {
    Field {
        offset: i64,
        elem_base: BaseType,
    },
    Substring {
        start: Option<&'a HirExpr>,
        end: Option<&'a HirExpr>,
    },
}

pub(crate) struct VecSubMatch<'a> {
    pub base: &'a HirExpr,
    pub subscripts: &'a [HirSubscript],
    pub projs: Vec<VecSubProj<'a>>,
}

pub(crate) struct VecSubSection {
    pub base_ptr: ValueId,
    pub esz: ValueId,
    pub dims: Vec<VecSubDim>,
    pub owns: Vec<ValueId>,
    pub array_owns: Vec<(ValueId, ValueId, FType)>,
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
