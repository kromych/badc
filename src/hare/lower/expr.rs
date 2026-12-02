//! Expression lowering from Hare HIR to `badc` SSA.

use alloc::vec;
use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{
    ArgWidths, BinOp as SsaBinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId,
};
use crate::c5::op::Intrinsic;

use super::super::ast::{AllocKind, BinOp, CastKind, PrimType, UnOp, Variadism};
use super::super::error::Loc;
use super::super::hir::{ConstVal, FixedAbort, HirExpr, HirExprKind};
use super::super::types::{ArrayKind, TyKind, TypeId};
use super::abi::{self, ParamAbi, ReturnAbi};
use super::data::GlobalLoc;
use super::{EvalVal, FuncLowerer, LocalStorage};

impl<'a, 'b> FuncLowerer<'a, 'b> {
    pub(crate) fn lower_expr(&mut self, expr: &HirExpr) -> EvalVal {
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        self.set_loc(expr.loc);
        match &expr.kind {
            HirExprKind::Const(cv) => self.lower_const(expr.ty, cv),
            HirExprKind::LocalRef(lid) => match self.locals[lid.0 as usize] {
                LocalStorage::ZeroSized => EvalVal::Void,
                LocalStorage::Scalar { slot, ty } => self.load_val_from_slot(slot, ty),
                LocalStorage::Aggregate { slot, .. } => EvalVal::Addr(self.b.local_addr(slot)),
            },
            HirExprKind::GlobalRef(sym) => {
                if abi::is_zero_sized(self.ts(), expr.ty) {
                    return EvalVal::Void;
                }
                let addr = self.global_addr(*sym);
                self.read_val_from_addr(addr, expr.ty)
            }
            HirExprKind::FuncRef(sym) => {
                let pc = self.db.funcs[sym].ent_pc;
                EvalVal::Scalar(self.b.imm_code(pc))
            }
            HirExprKind::ArrayLit { elems, expand } => {
                self.lower_array_lit(expr.ty, elems, *expand)
            }
            HirExprKind::TupleLit(items) => self.lower_tuple_lit(expr.ty, items),
            HirExprKind::StructLit {
                fields,
                autofill_zero,
            } => self.lower_struct_lit(expr.ty, fields, *autofill_zero),
            HirExprKind::Field {
                obj,
                offset,
                auto_deref,
            }
            | HirExprKind::TupleIndex {
                obj,
                offset,
                auto_deref,
            } => {
                let align = if self.is_packed_access(expr) { 1 } else { 0 };
                self.lower_field_read(obj, *offset, *auto_deref, expr.ty, align)
            }
            HirExprKind::Index {
                obj,
                index,
                bounds_checked,
            } => {
                let align = if self.is_packed_access(expr) { 1 } else { 0 };
                let addr = self.lower_index_addr(expr.loc, obj, index, *bounds_checked, expr.ty);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                self.read_val_from_addr_aligned(addr, expr.ty, align)
            }
            HirExprKind::Slice {
                obj,
                start,
                end,
                bounds_checked,
            } => self.lower_slice(
                expr.loc,
                expr.ty,
                obj,
                start.as_deref(),
                end.as_deref(),
                *bounds_checked,
            ),
            HirExprKind::Unary { op, operand } => self.lower_unary(expr.ty, *op, operand),
            HirExprKind::Binary { op, lhs, rhs } => self.lower_binary(expr.ty, *op, lhs, rhs),
            HirExprKind::Cast {
                kind,
                value,
                target,
            } => self.lower_cast(expr.loc, *kind, value, *target),
            HirExprKind::Call { callee, args } => self.lower_call(expr.ty, callee, args),
            HirExprKind::Alloc {
                kind,
                init,
                cap,
                expand_len,
            } => self.lower_alloc(expr.loc, expr.ty, *kind, init, cap.as_deref(), *expand_len),
            HirExprKind::Free(inner) => {
                self.lower_free(inner);
                EvalVal::Void
            }
            HirExprKind::Append {
                object,
                value,
                length,
                is_static,
                is_multi,
            } => self.lower_append_insert(
                expr.loc,
                expr.ty,
                false,
                object,
                None,
                value,
                length.as_deref(),
                *is_static,
                *is_multi,
            ),
            HirExprKind::Insert {
                object,
                index,
                value,
                length,
                is_static,
                is_multi,
            } => self.lower_append_insert(
                expr.loc,
                expr.ty,
                true,
                object,
                Some(index),
                value,
                length.as_deref(),
                *is_static,
                *is_multi,
            ),
            HirExprKind::Delete {
                expr: inner,
                is_static,
            } => {
                self.lower_delete(expr.loc, inner, *is_static);
                EvalVal::Void
            }
            HirExprKind::Len(inner) => self.lower_len(inner),
            HirExprKind::VaStart => self.lower_vastart(expr.ty),
            HirExprKind::VaArg { ap } => self.lower_vaarg(ap, expr.ty),
            HirExprKind::VaEnd(ap) => {
                let addr = self.lower_lvalue(ap);
                self.b.intrinsic(Intrinsic::VaEnd as i64, vec![addr]);
                EvalVal::Void
            }
            // Control-flow / statement expressions delegated to stmt.rs.
            HirExprKind::Compound { scope, stmts } => self.lower_compound(*scope, stmts, expr.ty),
            HirExprKind::Binding(items) => {
                self.lower_bindings(items);
                EvalVal::Void
            }
            HirExprKind::Assign { op, target, value } => {
                self.lower_assign(*op, target.as_deref(), value);
                EvalVal::Void
            }
            HirExprKind::If {
                cond,
                then_br,
                else_br,
            } => self.lower_if(cond, then_br, else_br.as_deref(), expr.ty),
            HirExprKind::IfLet {
                local,
                expected_ty,
                init,
                then_br,
                else_br,
            } => self.lower_if_let(
                *local,
                *expected_ty,
                init,
                then_br,
                else_br.as_deref(),
                expr.ty,
            ),
            HirExprKind::For {
                scope,
                kind,
                bindings,
                cond,
                afterthought,
                body,
                else_br,
                iter_target,
            } => self.lower_for(
                *scope,
                *kind,
                bindings.as_deref(),
                cond.as_deref(),
                afterthought.as_deref(),
                body,
                else_br.as_deref(),
                iter_target.as_ref(),
                expr.ty,
            ),
            HirExprKind::Switch {
                scope,
                value,
                cases,
            } => self.lower_switch(*scope, value, cases, expr.ty),
            HirExprKind::Match {
                scope,
                value,
                cases,
            } => self.lower_match(*scope, value, cases, expr.ty),
            HirExprKind::Break { target, value } => {
                self.lower_break(*target, value.as_deref());
                EvalVal::Void
            }
            HirExprKind::Continue { target } => {
                self.lower_continue(*target);
                EvalVal::Void
            }
            HirExprKind::Yield { target, value } => {
                self.lower_yield(*target, value.as_deref());
                EvalVal::Void
            }
            HirExprKind::Return { value } => {
                self.lower_return(value.as_deref());
                EvalVal::Void
            }
            HirExprKind::Defer { expr: inner, .. } => {
                if let Some(sc) = self.scopes.last_mut() {
                    sc.defers.push((**inner).clone());
                }
                EvalVal::Void
            }
            HirExprKind::Assert {
                cond,
                message,
                fixed,
            } => {
                self.lower_assert(expr.loc, cond.as_deref(), message.as_deref(), *fixed);
                EvalVal::Void
            }
        }
    }

    pub(crate) fn global_addr(&mut self, sym: super::super::hir::SymId) -> ValueId {
        match self.db.globals[&sym] {
            GlobalLoc::Data { offset, .. } => self.b.imm_data(offset as i64),
            GlobalLoc::Tls { offset, .. } => self.b.tls_addr(offset as i64),
            GlobalLoc::Extern {
                c5_sym,
                threadlocal,
            } => {
                if threadlocal {
                    self.b.tls_addr_extern(c5_sym)
                } else {
                    self.b.imm_data_extern(c5_sym)
                }
            }
        }
    }

    pub(crate) fn lower_lvalue(&mut self, expr: &HirExpr) -> ValueId {
        match &expr.kind {
            HirExprKind::LocalRef(lid) => match self.locals[lid.0 as usize] {
                LocalStorage::ZeroSized => self.b.imm(0),
                LocalStorage::Scalar { slot, .. } | LocalStorage::Aggregate { slot, .. } => {
                    self.b.local_addr(slot)
                }
            },
            HirExprKind::GlobalRef(sym) => self.global_addr(*sym),
            HirExprKind::FuncRef(sym) => {
                let pc = self.db.funcs[sym].ent_pc;
                self.b.imm_code(pc)
            }
            HirExprKind::Unary {
                op: UnOp::Deref,
                operand,
            } => {
                let v = self.lower_expr(operand);
                self.as_scalar(v)
            }
            HirExprKind::Field {
                obj,
                offset,
                auto_deref,
            }
            | HirExprKind::TupleIndex {
                obj,
                offset,
                auto_deref,
            } => {
                let base = if *auto_deref {
                    let v = self.lower_expr(obj);
                    self.as_scalar(v)
                } else {
                    self.lower_lvalue(obj)
                };
                if *offset == 0 {
                    base
                } else {
                    self.b.binop_imm(SsaBinOp::Add, base, *offset as i64)
                }
            }
            HirExprKind::Index {
                obj,
                index,
                bounds_checked,
            } => self.lower_index_addr(expr.loc, obj, index, *bounds_checked, expr.ty),
            _ => {
                let val = self.lower_expr(expr);
                self.materialize_addr(val, expr.ty)
            }
        }
    }

    fn lower_const(&mut self, ty: TypeId, cv: &ConstVal) -> EvalVal {
        if abi::is_zero_sized(self.ts(), ty) {
            return EvalVal::Void;
        }
        if abi::is_aggregate(self.ts(), ty) {
            if matches!(cv, ConstVal::Undefined) {
                let sz = self.ts().size_of(ty) as i64;
                let al = self.ts().align_of(ty).max(1) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                return EvalVal::Addr(self.b.local_addr(slot));
            }
            // Inline slice constants (e.g. default parameters like `x: []int = [1, 2]`)
            // need a fresh mutable backing array on the stack on every evaluation.
            if let ConstVal::Slice {
                base: super::super::hir::SliceBase::Inline(elems),
                start,
                len,
                cap,
            } = cv
                && !elems.is_empty()
                && let TyKind::Slice(elem_ty) = self.ts().get(self.ts().dealias(ty)).kind
            {
                let esz = self.elem_size_of(elem_ty);
                let eal = self.ts().align_of(elem_ty).max(1) as u32;
                let arr_bytes = (elems.len() as u64 * esz) as i64;
                let arr_ptr = if arr_bytes > 0 {
                    let off = self.db.stage_const_object(ty, cv) as i64;
                    let hdr_src = self.b.imm_data(off);
                    let data_src = self.b.load(hdr_src, LoadKind::I64);
                    let arr_slot = self.b.alloc_synthetic_struct(arr_bytes, i64::from(eal));
                    let arr_dst = self.b.local_addr(arr_slot);
                    self.b.mcpy(arr_dst, data_src, arr_bytes, eal);
                    if *start > 0 {
                        self.b
                            .binop_imm(SsaBinOp::Add, arr_dst, (*start * esz) as i64)
                    } else {
                        arr_dst
                    }
                } else {
                    self.b.imm(0)
                };
                let hdr_slot = self.b.alloc_synthetic_struct(24, 8);
                let hdr_dst = self.b.local_addr(hdr_slot);
                self.b.store(hdr_dst, arr_ptr, StoreKind::I64);
                let lv = self.b.imm(*len as i64);
                let cv_v = self.b.imm(*cap as i64);
                let la = self.b.binop_imm(SsaBinOp::Add, hdr_dst, 8);
                let ca = self.b.binop_imm(SsaBinOp::Add, hdr_dst, 16);
                self.b.store(la, lv, StoreKind::I64);
                self.b.store(ca, cv_v, StoreKind::I64);
                return EvalVal::Addr(hdr_dst);
            }
            let off = self.db.stage_const_object(ty, cv) as i64;
            let src = self.b.imm_data(off);
            let sz = self.ts().size_of(ty) as i64;
            let al = self.ts().align_of(ty).max(1) as u32;
            let slot = self.b.alloc_synthetic_struct(sz, i64::from(al));
            let dst = self.b.local_addr(slot);
            if sz > 0 {
                self.b.mcpy(dst, src, sz, al);
            }
            return EvalVal::Addr(dst);
        }
        let v = match cv {
            ConstVal::Bool(b) => self.b.imm(*b as i64),
            ConstVal::Int(n) => self.b.imm(*n as i64),
            ConstVal::Uint(n) => self.b.imm(*n as i64),
            ConstVal::Rune(r) => self.b.imm(*r as i64),
            ConstVal::Float(f) => {
                if abi::is_f32(self.ts(), ty) {
                    self.b.imm_f32((*f as f32).to_bits())
                } else {
                    let bits = self.b.imm(f.to_bits() as i64);
                    self.b.fp_cast(FpCastKind::BitsFp, bits)
                }
            }
            ConstVal::Null => self.b.imm(0),
            ConstVal::Undefined => self.b.undef(),
            ConstVal::Addr { sym, offset } => {
                let base = if self.db.globals.contains_key(sym) {
                    self.global_addr(*sym)
                } else {
                    self.b.imm_code(self.db.funcs[sym].ent_pc)
                };
                if *offset == 0 {
                    base
                } else {
                    self.b.binop_imm(SsaBinOp::Add, base, *offset)
                }
            }
            _ => self.b.imm(0),
        };
        EvalVal::Scalar(v)
    }

    fn lower_array_lit(&mut self, ty: TypeId, elems: &[HirExpr], expand: bool) -> EvalVal {
        if abi::is_zero_sized(self.ts(), ty) {
            for e in elems {
                let _ = self.lower_expr(e);
            }
            return EvalVal::Void;
        }
        let sz = self.ts().size_of(ty) as i64;
        let al = self.ts().align_of(ty).max(1) as u32;
        let slot = self.b.alloc_synthetic_struct(sz, i64::from(al));
        let base = self.b.local_addr(slot);
        let (elem_ty, total_len) = match self.ts().get(self.ts().dealias(ty)).kind {
            TyKind::Array {
                elem,
                kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
            } => (elem, n),
            _ => (TypeId::U8, elems.len() as u64),
        };
        let esz = self.elem_size_of(elem_ty);
        let mut last_val = None;
        for (i, e) in elems.iter().enumerate() {
            let v = self.lower_expr(e);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            if esz > 0 {
                let dst = if i == 0 {
                    base
                } else {
                    self.b
                        .binop_imm(SsaBinOp::Add, base, ((i as u64) * esz) as i64)
                };
                self.write_val_to_addr(dst, v, elem_ty);
            }
            last_val = Some(v);
        }
        if expand
            && (elems.len() as u64) < total_len
            && esz > 0
            && let Some(lv) = last_val
        {
            let start = elems.len() as u64;
            if total_len - start <= 16 {
                for i in start..total_len {
                    let dst = self.b.binop_imm(SsaBinOp::Add, base, (i * esz) as i64);
                    self.write_val_to_addr(dst, lv, elem_ty);
                }
            } else {
                // Loop to fill remaining elements without blowing up IR size.
                let idx_slot = self.b.alloc_synthetic_local();
                let s_imm = self.b.imm(start as i64);
                self.b.store_local(idx_slot, s_imm, StoreKind::I64);
                let hdr = self.b.new_block();
                let body = self.b.new_block();
                let done = self.b.new_block();
                self.b.jmp(hdr);
                self.b.switch_to(hdr);
                let cur = self.b.load_local(idx_slot, LoadKind::I64);
                let lim = self.b.imm(total_len as i64);
                let cond = self.b.binop(SsaBinOp::Ult, cur, lim);
                self.b.branch_zero(cond, done, body);
                self.b.switch_to(body);
                let off = self.b.binop_imm(SsaBinOp::Mul, cur, esz as i64);
                let dst = self.b.binop(SsaBinOp::Add, base, off);
                self.write_val_to_addr(dst, lv, elem_ty);
                let next = self.b.binop_imm(SsaBinOp::Add, cur, 1);
                self.b.store_local(idx_slot, next, StoreKind::I64);
                self.b.jmp(hdr);
                self.b.switch_to(done);
            }
        }
        EvalVal::Addr(base)
    }

    fn lower_tuple_lit(&mut self, ty: TypeId, items: &[(u64, HirExpr)]) -> EvalVal {
        if abi::is_zero_sized(self.ts(), ty) {
            for (_, e) in items {
                let _ = self.lower_expr(e);
            }
            return EvalVal::Void;
        }
        let sz = self.ts().size_of(ty) as i64;
        let al = self.ts().align_of(ty).max(1) as u32;
        let slot = self.b.alloc_synthetic_struct(sz, i64::from(al));
        let base = self.b.local_addr(slot);
        for (off, e) in items {
            let v = self.lower_expr(e);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let dst = if *off == 0 {
                base
            } else {
                self.b.binop_imm(SsaBinOp::Add, base, *off as i64)
            };
            self.write_val_to_addr(dst, v, e.ty);
        }
        EvalVal::Addr(base)
    }

    fn lower_struct_lit(
        &mut self,
        ty: TypeId,
        fields: &[(u64, HirExpr)],
        autofill_zero: bool,
    ) -> EvalVal {
        if abi::is_zero_sized(self.ts(), ty) {
            for (_, e) in fields {
                let _ = self.lower_expr(e);
            }
            return EvalVal::Void;
        }
        let sz = self.ts().size_of(ty) as i64;
        let al = self.ts().align_of(ty).max(1) as u32;
        let slot = self.b.alloc_synthetic_struct(sz, i64::from(al));
        let base = self.b.local_addr(slot);
        if autofill_zero && sz > 0 {
            self.b.mzero(base, sz, al);
        }
        let is_packed = matches!(
            self.ts().get(self.ts().dealias(ty)).kind,
            TyKind::Struct { packed: true, .. }
        );
        let field_align = if is_packed { 1 } else { 0 };
        for (off, e) in fields {
            let v = self.lower_expr(e);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let dst = if *off == 0 {
                base
            } else {
                self.b.binop_imm(SsaBinOp::Add, base, *off as i64)
            };
            self.write_val_to_addr_aligned(dst, v, e.ty, field_align);
        }
        EvalVal::Addr(base)
    }

    fn lower_field_read(
        &mut self,
        obj: &HirExpr,
        offset: u64,
        auto_deref: bool,
        ty: TypeId,
        align: u8,
    ) -> EvalVal {
        let base = if auto_deref {
            let v = self.lower_expr(obj);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            self.as_scalar(v)
        } else {
            let v = self.lower_expr(obj);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            self.materialize_addr(v, obj.ty)
        };
        if abi::is_zero_sized(self.ts(), ty) {
            return EvalVal::Void;
        }
        let addr = if offset == 0 {
            base
        } else {
            self.b.binop_imm(SsaBinOp::Add, base, offset as i64)
        };
        self.read_val_from_addr_aligned(addr, ty, align)
    }

    pub(crate) fn lower_index_addr(
        &mut self,
        loc: Loc,
        obj: &HirExpr,
        index: &HirExpr,
        bounds_checked: bool,
        elem_ty: TypeId,
    ) -> ValueId {
        let obj_d = self.ts().dealias(obj.ty);
        let hdr_align = if self.is_packed_access(obj) { 1 } else { 0 };
        let (data_ptr, len_opt) = match self.ts().get(obj_d).kind {
            TyKind::Slice(_) => {
                let saddr = self.lower_lvalue(obj);
                let ptr = self.b.load_at(saddr, LoadKind::I64, false, hdr_align);
                let len_addr = self.b.binop_imm(SsaBinOp::Add, saddr, 8);
                let len = self.b.load_at(len_addr, LoadKind::I64, false, hdr_align);
                (ptr, Some(len))
            }
            TyKind::Array { kind, .. } => {
                let base = self.lower_lvalue(obj);
                let l = match kind {
                    ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => Some(self.b.imm(n as i64)),
                    ArrayKind::Unbounded => None,
                };
                (base, l)
            }
            _ => (self.lower_lvalue(obj), None),
        };
        let idx_v = self.lower_expr(index);
        if !self.b.is_block_open() {
            return data_ptr;
        }
        let idx = self.as_scalar(idx_v);
        if bounds_checked && let Some(len) = len_opt {
            let ok = self.b.binop(SsaBinOp::Ult, idx, len);
            let ok_bb = self.b.new_block();
            let oob_bb = self.b.new_block();
            self.b.branch_zero(ok, oob_bb, ok_bb);
            self.b.switch_to(oob_bb);
            self.emit_abort_fixed(loc, FixedAbort::Oob);
            self.b.switch_to(ok_bb);
        }
        let esz = self.elem_size_of(elem_ty);
        if esz == 0 {
            data_ptr
        } else {
            let off = self.b.binop_imm(SsaBinOp::Mul, idx, esz as i64);
            self.b.binop(SsaBinOp::Add, data_ptr, off)
        }
    }

    fn lower_slice(
        &mut self,
        loc: Loc,
        slice_ty: TypeId,
        obj: &HirExpr,
        start: Option<&HirExpr>,
        end: Option<&HirExpr>,
        bounds_checked: bool,
    ) -> EvalVal {
        let obj_d = self.ts().dealias(obj.ty);
        let elem_ty = match self.ts().get(self.ts().dealias(slice_ty)).kind {
            TyKind::Slice(e) => e,
            _ => TypeId::U8,
        };
        let esz = self.elem_size_of(elem_ty);
        let (base_ptr, cur_len, cur_cap) = match self.ts().get(obj_d).kind {
            TyKind::Slice(_) => {
                let saddr = self.lower_lvalue(obj);
                let p = self.b.load(saddr, LoadKind::I64);
                let la = self.b.binop_imm(SsaBinOp::Add, saddr, 8);
                let ca = self.b.binop_imm(SsaBinOp::Add, saddr, 16);
                (
                    p,
                    Some(self.b.load(la, LoadKind::I64)),
                    Some(self.b.load(ca, LoadKind::I64)),
                )
            }
            TyKind::Array { kind, .. } => {
                let p = self.lower_lvalue(obj);
                match kind {
                    ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => {
                        let nv = self.b.imm(n as i64);
                        (p, Some(nv), Some(nv))
                    }
                    ArrayKind::Unbounded => (p, None, None),
                }
            }
            _ => (self.lower_lvalue(obj), None, None),
        };

        let s_val = match start {
            Some(se) => {
                let v = self.lower_expr(se);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                self.as_scalar(v)
            }
            None => self.b.imm(0),
        };
        let e_val = match end {
            Some(ee) => {
                let v = self.lower_expr(ee);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                self.as_scalar(v)
            }
            None => cur_len.unwrap_or_else(|| self.b.imm(0)),
        };

        // Check start <= end && (if bounded: end <= cur_len).
        let ok1 = self.b.binop(SsaBinOp::Ule, s_val, e_val);
        let cond = if bounds_checked {
            if let Some(cl) = cur_len {
                let ok2 = self.b.binop(SsaBinOp::Ule, e_val, cl);
                self.b.binop(SsaBinOp::And, ok1, ok2)
            } else {
                ok1
            }
        } else {
            ok1
        };
        let ok_bb = self.b.new_block();
        let oob_bb = self.b.new_block();
        self.b.branch_zero(cond, oob_bb, ok_bb);
        self.b.switch_to(oob_bb);
        self.emit_abort_fixed(loc, FixedAbort::Oob);
        self.b.switch_to(ok_bb);

        let new_len = self.b.binop(SsaBinOp::Sub, e_val, s_val);
        let new_cap = match cur_cap {
            Some(cc) => self.b.binop(SsaBinOp::Sub, cc, s_val),
            None => new_len,
        };
        let new_ptr = if esz == 0 {
            base_ptr
        } else {
            let byte_off = self.b.binop_imm(SsaBinOp::Mul, s_val, esz as i64);
            self.b.binop(SsaBinOp::Add, base_ptr, byte_off)
        };

        let slot = self.b.alloc_synthetic_struct(24, 8);
        let dst = self.b.local_addr(slot);
        self.b.store(dst, new_ptr, StoreKind::I64);
        let d_len = self.b.binop_imm(SsaBinOp::Add, dst, 8);
        self.b.store(d_len, new_len, StoreKind::I64);
        let d_cap = self.b.binop_imm(SsaBinOp::Add, dst, 16);
        self.b.store(d_cap, new_cap, StoreKind::I64);
        EvalVal::Addr(dst)
    }

    fn lower_unary(&mut self, ty: TypeId, op: UnOp, operand: &HirExpr) -> EvalVal {
        match op {
            UnOp::Addr => {
                let addr = self.lower_lvalue(operand);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                EvalVal::Scalar(addr)
            }
            UnOp::Deref => {
                let ptr_v = self.lower_expr(operand);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let ptr = self.as_scalar(ptr_v);
                self.read_val_from_addr(ptr, ty)
            }
            UnOp::Lnot => {
                let v = self.lower_expr(operand);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let s = self.as_scalar(v);
                let z = self.b.imm(0);
                EvalVal::Scalar(self.b.binop(SsaBinOp::Eq, s, z))
            }
            UnOp::Neg => {
                let v = self.lower_expr(operand);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let s = self.as_scalar(v);
                if abi::is_float(self.ts(), ty) {
                    let r = self.b.fneg(s);
                    let r = if abi::is_f32(self.ts(), ty) {
                        self.b.mark_f32(r)
                    } else {
                        r
                    };
                    EvalVal::Scalar(r)
                } else {
                    let r = self.b.neg(s);
                    EvalVal::Scalar(self.normalize_scalar(r, ty))
                }
            }
            UnOp::Bnot => {
                let v = self.lower_expr(operand);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let s = self.as_scalar(v);
                let r = self.b.binop_imm(SsaBinOp::Xor, s, -1);
                EvalVal::Scalar(self.normalize_scalar(r, ty))
            }
        }
    }

    fn lower_binary(&mut self, ty: TypeId, op: BinOp, lhs: &HirExpr, rhs: &HirExpr) -> EvalVal {
        // Short-circuit `&&` and `||`.
        if matches!(op, BinOp::Land | BinOp::Lor) {
            let slot = self.b.alloc_synthetic_local();
            let lv = self.lower_expr(lhs);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let ls = self.as_scalar(lv);
            self.b.store_local(slot, ls, StoreKind::I8);
            let rhs_bb = self.b.new_block();
            let merge_bb = self.b.new_block();
            if op == BinOp::Land {
                self.b.branch_zero(ls, merge_bb, rhs_bb);
            } else {
                self.b.branch_nonzero(ls, merge_bb, rhs_bb);
            }
            self.b.switch_to(rhs_bb);
            let rv = self.lower_expr(rhs);
            if self.b.is_block_open() {
                let rs = self.as_scalar(rv);
                self.b.store_local(slot, rs, StoreKind::I8);
                self.b.jmp(merge_bb);
            }
            self.b.switch_to(merge_bb);
            return EvalVal::Scalar(self.b.load_local(slot, LoadKind::U8));
        }

        // String equality via rt.strcmp.
        let op_ty = lhs.ty;
        if self.ts().dealias(op_ty) == TypeId::STR && matches!(op, BinOp::Eq | BinOp::Ne) {
            let lv = self.lower_expr(lhs);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let la = self.materialize_addr(lv, lhs.ty);
            let rv = self.lower_expr(rhs);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let ra = self.materialize_addr(rv, rhs.ty);
            let eq = self.emit_rt_strcmp(la, ra);
            let res = if op == BinOp::Ne {
                let z = self.b.imm(0);
                self.b.binop(SsaBinOp::Eq, eq, z)
            } else {
                eq
            };
            return EvalVal::Scalar(res);
        }

        let lv = self.lower_expr(lhs);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let rv = self.lower_expr(rhs);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let ls = self.as_scalar(lv);
        let rs = self.as_scalar(rv);

        if op == BinOp::Lxor {
            let r = self.b.binop(SsaBinOp::Ne, ls, rs);
            return EvalVal::Scalar(r);
        }

        if abi::is_float(self.ts(), op_ty) {
            let fop = match op {
                BinOp::Add => SsaBinOp::Fadd,
                BinOp::Sub => SsaBinOp::Fsub,
                BinOp::Mul => SsaBinOp::Fmul,
                BinOp::Div => SsaBinOp::Fdiv,
                BinOp::Eq => SsaBinOp::Feq,
                BinOp::Ne => SsaBinOp::Fne,
                BinOp::Lt => SsaBinOp::Flt,
                BinOp::Le => SsaBinOp::Fle,
                BinOp::Gt => SsaBinOp::Fgt,
                BinOp::Ge => SsaBinOp::Fge,
                _ => SsaBinOp::Fadd,
            };
            let mut r = self.b.binop(fop, ls, rs);
            if abi::is_f32(self.ts(), ty) {
                r = self.b.mark_f32(r);
            }
            return EvalVal::Scalar(r);
        }

        let signed = self.ts().is_signed(op_ty);
        let sz = self.ts().size_of(self.ts().enum_storage(op_ty));
        let is_cmp = matches!(
            op,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        );
        let r = match op {
            BinOp::Shl => {
                let mask = if sz <= 4 { 31 } else { 63 };
                let sh = self.b.binop_imm(SsaBinOp::And, rs, mask);
                self.b.binop(SsaBinOp::Shl, ls, sh)
            }
            BinOp::Shr => {
                let mask = if sz <= 4 { 31 } else { 63 };
                let sh = self.b.binop_imm(SsaBinOp::And, rs, mask);
                let sop = if signed {
                    SsaBinOp::Shr
                } else {
                    SsaBinOp::Shru
                };
                self.b.binop(sop, ls, sh)
            }
            _ => {
                let sop = match op {
                    BinOp::Add => SsaBinOp::Add,
                    BinOp::Sub => SsaBinOp::Sub,
                    BinOp::Mul => SsaBinOp::Mul,
                    BinOp::Div => {
                        if signed {
                            SsaBinOp::Div
                        } else {
                            SsaBinOp::Divu
                        }
                    }
                    BinOp::Mod => {
                        if signed {
                            SsaBinOp::Mod
                        } else {
                            SsaBinOp::Modu
                        }
                    }
                    BinOp::Band => SsaBinOp::And,
                    BinOp::Bor => SsaBinOp::Or,
                    BinOp::Bxor => SsaBinOp::Xor,
                    BinOp::Eq => SsaBinOp::Eq,
                    BinOp::Ne => SsaBinOp::Ne,
                    BinOp::Lt => {
                        if signed {
                            SsaBinOp::Lt
                        } else {
                            SsaBinOp::Ult
                        }
                    }
                    BinOp::Le => {
                        if signed {
                            SsaBinOp::Le
                        } else {
                            SsaBinOp::Ule
                        }
                    }
                    BinOp::Gt => {
                        if signed {
                            SsaBinOp::Gt
                        } else {
                            SsaBinOp::Ugt
                        }
                    }
                    BinOp::Ge => {
                        if signed {
                            SsaBinOp::Ge
                        } else {
                            SsaBinOp::Uge
                        }
                    }
                    _ => SsaBinOp::Add,
                };
                self.b.binop(sop, ls, rs)
            }
        };
        EvalVal::Scalar(if is_cmp {
            r
        } else {
            self.normalize_scalar(r, ty)
        })
    }

    fn lower_cast(&mut self, loc: Loc, kind: CastKind, value: &HirExpr, target: TypeId) -> EvalVal {
        match kind {
            CastKind::Test => EvalVal::Scalar(self.lower_type_test(value, target)),
            CastKind::Assert => self.lower_type_assert(loc, value, target),
            CastKind::Cast => self.lower_value_cast(value, target),
        }
    }

    pub(crate) fn lower_type_test(&mut self, value: &HirExpr, target: TypeId) -> ValueId {
        let from_d = self.ts().dealias(value.ty);
        match self.ts().get(from_d).kind.clone() {
            TyKind::Pointer { nullable: true, .. } => {
                let v = self.lower_expr(value);
                let p = self.as_scalar(v);
                let z = self.b.imm(0);
                if self.ts().dealias(target) == TypeId::NULL {
                    self.b.binop(SsaBinOp::Eq, p, z)
                } else {
                    self.b.binop(SsaBinOp::Ne, p, z)
                }
            }
            TyKind::Pointer {
                nullable: false,
                referent,
            } if matches!(
                self.ts().get(self.ts().dealias(referent)).kind,
                TyKind::Tagged(_)
            ) =>
            {
                let v = self.lower_expr(value);
                let ptr = self.as_scalar(v);
                let want = match self.ts().get(self.ts().dealias(target)).kind {
                    TyKind::Pointer { referent: r2, .. } => r2,
                    _ => target,
                };
                self.emit_tag_matches(ptr, referent, want)
            }
            TyKind::Tagged(_) => {
                let v = self.lower_expr(value);
                let addr = self.materialize_addr(v, value.ty);
                self.emit_tag_matches(addr, value.ty, target)
            }
            _ => self.b.imm(1),
        }
    }

    pub(crate) fn emit_tag_matches(
        &mut self,
        addr: ValueId,
        tagged_ty: TypeId,
        target: TypeId,
    ) -> ValueId {
        let tag_val = self.b.load(addr, LoadKind::U32);
        // 1. Direct member of `tagged_ty` (exact match first, then unambiguous error-stripped).
        if let Some(m) = self.ts().tagged_direct_member(tagged_ty, target) {
            let hv = self.b.imm(self.ts().hash_of(m) as i64);
            return self.b.binop(SsaBinOp::Eq, tag_val, hv);
        }
        // 2. Subset tagged union whose members are all direct members of `tagged_ty`.
        let td = self.ts().dealias(target);
        if self.ts().tagged_subset_compat(tagged_ty, target)
            && let TyKind::Tagged(sub_members) = self.ts().get(td).kind.clone()
        {
            let mut acc: Option<ValueId> = None;
            for m in sub_members {
                let eq = self.emit_tag_matches(addr, tagged_ty, m);
                acc = Some(match acc {
                    Some(prev) => self.b.binop(SsaBinOp::Or, prev, eq),
                    None => eq,
                });
            }
            return acc.unwrap_or_else(|| self.b.imm(0));
        }
        // 3. Subtype member (may itself be a nested tagged-union alias requiring recursion).
        let matched = self
            .ts()
            .tagged_select_subtype(tagged_ty, target, false)
            .or_else(|| self.ts().tagged_select_subtype(tagged_ty, target, true))
            .unwrap_or(target);
        let hv = self.b.imm(self.ts().hash_of(matched) as i64);
        let outer_ok = self.b.binop(SsaBinOp::Eq, tag_val, hv);
        let md = self.ts().dealias(matched);
        if md != td && matches!(self.ts().get(md).kind, TyKind::Tagged(_)) {
            let ok_slot = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(ok_slot, z, StoreKind::I64);
            let inner_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_zero(outer_ok, done_bb, inner_bb);
            self.b.switch_to(inner_bb);
            let poff = self.ts().tagged_payload_offset(matched) as i64;
            let inner_addr = self.b.binop_imm(SsaBinOp::Add, addr, poff);
            let inner_ok = self.emit_tag_matches(inner_addr, matched, target);
            self.b.store_local(ok_slot, inner_ok, StoreKind::I64);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
            return self.b.load_local(ok_slot, LoadKind::I64);
        }
        outer_ok
    }

    fn lower_type_assert(&mut self, loc: Loc, value: &HirExpr, target: TypeId) -> EvalVal {
        let from_d = self.ts().dealias(value.ty);
        match self.ts().get(from_d).kind.clone() {
            TyKind::Pointer { nullable: true, .. } => {
                let v = self.lower_expr(value);
                let p = self.as_scalar(v);
                let z = self.b.imm(0);
                let ok = if self.ts().dealias(target) == TypeId::NULL {
                    self.b.binop(SsaBinOp::Eq, p, z)
                } else {
                    self.b.binop(SsaBinOp::Ne, p, z)
                };
                self.emit_assert_cond_fixed(loc, ok, FixedAbort::TypeAssertion);
                if abi::is_zero_sized(self.ts(), target) {
                    EvalVal::Void
                } else {
                    EvalVal::Scalar(p)
                }
            }
            TyKind::Pointer {
                nullable: false,
                referent,
            } if matches!(
                self.ts().get(self.ts().dealias(referent)).kind,
                TyKind::Tagged(_)
            ) =>
            {
                let v = self.lower_expr(value);
                let ptr = self.as_scalar(v);
                let want = match self.ts().get(self.ts().dealias(target)).kind {
                    TyKind::Pointer { referent: r2, .. } => r2,
                    _ => target,
                };
                let ok = self.emit_tag_matches(ptr, referent, want);
                self.emit_assert_cond_fixed(loc, ok, FixedAbort::TypeAssertion);
                if abi::is_zero_sized(self.ts(), target) {
                    EvalVal::Void
                } else {
                    EvalVal::Scalar(self.tagged_member_ptr(ptr, referent, want))
                }
            }
            TyKind::Tagged(_) => {
                let v = self.lower_expr(value);
                let addr = self.materialize_addr(v, value.ty);
                let ok = self.emit_tag_matches(addr, value.ty, target);
                self.emit_assert_cond_fixed(loc, ok, FixedAbort::TypeAssertion);
                self.extract_tagged_value(addr, value.ty, target)
            }
            _ => self.lower_expr(value),
        }
    }

    pub(crate) fn tagged_member_ptr(
        &mut self,
        addr: ValueId,
        from_tagged: TypeId,
        want: TypeId,
    ) -> ValueId {
        if let Some(m) = self.ts().tagged_direct_member(from_tagged, want) {
            let poff = self.ts().tagged_payload_offset(m) as i64;
            return self.b.binop_imm(SsaBinOp::Add, addr, poff);
        }
        let wd = self.ts().dealias(want);
        if self.ts().tagged_subset_compat(from_tagged, want)
            && matches!(self.ts().get(wd).kind, TyKind::Tagged(_))
        {
            return addr;
        }
        let matched = self
            .ts()
            .tagged_select_subtype(from_tagged, want, false)
            .or_else(|| self.ts().tagged_select_subtype(from_tagged, want, true))
            .unwrap_or(want);
        let poff = self.ts().tagged_payload_offset(matched) as i64;
        let paddr = self.b.binop_imm(SsaBinOp::Add, addr, poff);
        let md = self.ts().dealias(matched);
        if md != wd && matches!(self.ts().get(md).kind, TyKind::Tagged(_)) {
            return self.tagged_member_ptr(paddr, matched, want);
        }
        paddr
    }

    pub(crate) fn extract_tagged_value(
        &mut self,
        addr: ValueId,
        from_tagged: TypeId,
        target: TypeId,
    ) -> EvalVal {
        if abi::is_zero_sized(self.ts(), target) {
            return EvalVal::Void;
        }
        if let Some(matched) = self.ts().tagged_direct_member(from_tagged, target) {
            let poff = self.ts().tagged_payload_offset(matched);
            let paddr = self.b.binop_imm(SsaBinOp::Add, addr, poff as i64);
            return self.read_val_from_addr(paddr, target);
        }
        let td = self.ts().dealias(target);
        if self.ts().tagged_subset_compat(from_tagged, target)
            && matches!(self.ts().get(td).kind, TyKind::Tagged(_))
        {
            return self.copy_tagged_to_tagged(addr, from_tagged, target);
        }
        let matched = self
            .ts()
            .tagged_select_subtype(from_tagged, target, false)
            .or_else(|| self.ts().tagged_select_subtype(from_tagged, target, true))
            .unwrap_or(target);
        let poff = self.ts().tagged_payload_offset(matched);
        let paddr = self.b.binop_imm(SsaBinOp::Add, addr, poff as i64);
        let md = self.ts().dealias(matched);
        if md != td && matches!(self.ts().get(md).kind, TyKind::Tagged(_)) {
            return self.extract_tagged_value(paddr, matched, target);
        }
        self.read_val_from_addr(paddr, target)
    }

    pub(crate) fn copy_tagged_to_tagged(
        &mut self,
        src_addr: ValueId,
        src_ty: TypeId,
        dst_ty: TypeId,
    ) -> EvalVal {
        let dsz = self.ts().size_of(dst_ty) as i64;
        let dal = self.ts().align_of(dst_ty).max(1) as u32;
        let slot = self.b.alloc_synthetic_struct(dsz, i64::from(dal));
        let dst = self.b.local_addr(slot);
        let ssz = self.ts().size_of(src_ty) as i64;
        let sal = self.ts().align_of(src_ty).max(1) as u32;
        // Fast path: same layout alignment & size -> direct copy; else copy tag + payload per alignment.
        let src_tag = self.b.load(src_addr, LoadKind::U32);
        self.b.store(dst, src_tag, StoreKind::I32);
        if sal == dal {
            let copy_sz = ssz.min(dsz);
            if copy_sz > 0 {
                self.b.mcpy(dst, src_addr, copy_sz, dal.min(sal));
            }
            return EvalVal::Addr(dst);
        }
        // Payload offsets can differ if one tagged union has 4-byte align and the other 8-byte align.
        let src_members = match &self.ts().get(self.ts().dealias(src_ty)).kind {
            TyKind::Tagged(ms) => ms.clone(),
            _ => Vec::new(),
        };
        let dst_members = match &self.ts().get(self.ts().dealias(dst_ty)).kind {
            TyKind::Tagged(ms) => ms.clone(),
            _ => Vec::new(),
        };
        let done_bb = self.b.new_block();
        for m in src_members {
            if !dst_members.contains(&m) || abi::is_zero_sized(self.ts(), m) {
                continue;
            }
            let mh = self.b.imm(self.ts().hash_of(m) as i64);
            let eq = self.b.binop(SsaBinOp::Eq, src_tag, mh);
            let copy_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_zero(eq, next_bb, copy_bb);
            self.b.switch_to(copy_bb);
            let poff = self.ts().tagged_payload_offset(m) as i64;
            let sp = self.b.binop_imm(SsaBinOp::Add, src_addr, poff);
            let dp = self.b.binop_imm(SsaBinOp::Add, dst, poff);
            let msz = self.ts().size_of(m) as i64;
            let mal = self.ts().align_of(m).max(1) as u32;
            if msz > 0 {
                self.b.mcpy(dp, sp, msz, mal);
            }
            self.b.jmp(done_bb);
            self.b.switch_to(next_bb);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        EvalVal::Addr(dst)
    }

    fn lower_value_cast(&mut self, value: &HirExpr, target: TypeId) -> EvalVal {
        let from_ty = value.ty;
        let from_d = self.ts().dealias(from_ty);
        let to_d = self.ts().dealias(target);

        if from_d == to_d {
            return self.lower_expr(value);
        }

        // Cast into tagged union.
        if matches!(self.ts().get(to_d).kind, TyKind::Tagged(_)) {
            let direct_member = self.ts().tagged_direct_member(target, from_ty);
            if direct_member.is_none()
                && matches!(self.ts().get(from_d).kind, TyKind::Tagged(_))
                && (self.ts().tagged_subset_compat(target, from_ty)
                    || self.ts().tagged_subset_compat(from_ty, target))
            {
                let v = self.lower_expr(value);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let addr = self.materialize_addr(v, from_ty);
                return self.copy_tagged_to_tagged(addr, from_ty, target);
            }
            let matched = direct_member
                .or_else(|| self.ts().tagged_select_subtype(target, from_ty, true))
                .unwrap_or(from_ty);
            let v = if self.ts().dealias(matched) != from_d {
                self.lower_value_cast(value, matched)
            } else {
                self.lower_expr(value)
            };
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let tsz = self.ts().size_of(target) as i64;
            let tal = self.ts().align_of(target).max(1) as u32;
            let slot = self.b.alloc_synthetic_struct(tsz, i64::from(tal));
            let dst = self.b.local_addr(slot);
            let tag_v = self.b.imm(self.ts().hash_of(matched) as i64);
            self.b.store(dst, tag_v, StoreKind::I32);
            if !abi::is_zero_sized(self.ts(), matched) {
                let poff = self.ts().tagged_payload_offset(matched) as i64;
                let paddr = self.b.binop_imm(SsaBinOp::Add, dst, poff);
                self.write_val_to_addr(paddr, v, matched);
            }
            return EvalVal::Addr(dst);
        }

        // Cast from tagged union to member / subset.
        if matches!(self.ts().get(from_d).kind, TyKind::Tagged(_)) {
            let v = self.lower_expr(value);
            let addr = self.materialize_addr(v, from_ty);
            return self.extract_tagged_value(addr, from_ty, target);
        }

        if abi::is_zero_sized(self.ts(), target) {
            let _ = self.lower_expr(value);
            return EvalVal::Void;
        }

        // Array or *[N]T -> Slice `[]T`.
        if let TyKind::Slice(to_elem) = self.ts().get(to_d).kind {
            match self.ts().get(from_d).kind {
                TyKind::Array {
                    kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                    ..
                } => {
                    let base = self.lower_lvalue(value);
                    let slot = self.b.alloc_synthetic_struct(24, 8);
                    let dst = self.b.local_addr(slot);
                    self.b.store(dst, base, StoreKind::I64);
                    let nv = self.b.imm(n as i64);
                    let la = self.b.binop_imm(SsaBinOp::Add, dst, 8);
                    let ca = self.b.binop_imm(SsaBinOp::Add, dst, 16);
                    self.b.store(la, nv, StoreKind::I64);
                    self.b.store(ca, nv, StoreKind::I64);
                    return EvalVal::Addr(dst);
                }
                TyKind::Pointer { referent, .. } => {
                    let arr_d = self.ts().dealias(referent);
                    let ptr_v = self.lower_expr(value);
                    let ptr = self.as_scalar(ptr_v);
                    let n = match self.ts().get(arr_d).kind {
                        TyKind::Array {
                            kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                            ..
                        } => n,
                        _ => 0,
                    };
                    let slot = self.b.alloc_synthetic_struct(24, 8);
                    let dst = self.b.local_addr(slot);
                    self.b.store(dst, ptr, StoreKind::I64);
                    let nv = self.b.imm(n as i64);
                    let la = self.b.binop_imm(SsaBinOp::Add, dst, 8);
                    let ca = self.b.binop_imm(SsaBinOp::Add, dst, 16);
                    self.b.store(la, nv, StoreKind::I64);
                    self.b.store(ca, nv, StoreKind::I64);
                    return EvalVal::Addr(dst);
                }
                TyKind::Slice(_) => {
                    let _ = to_elem;
                    return self.lower_expr(value);
                }
                _ => {}
            }
        }

        // Slice -> *[*]T / *[N]T (extract data pointer).
        if matches!(self.ts().get(from_d).kind, TyKind::Slice(_))
            && matches!(self.ts().get(to_d).kind, TyKind::Pointer { .. })
        {
            let v = self.lower_expr(value);
            let saddr = self.materialize_addr(v, from_ty);
            return EvalVal::Scalar(self.b.load(saddr, LoadKind::I64));
        }

        // Expandable array -> larger bounded array.
        if let TyKind::Array {
            elem: to_elem,
            kind: ArrayKind::Bounded(tn),
        } = self.ts().get(to_d).kind
            && let TyKind::Array {
                kind: ArrayKind::Expandable(fn_),
                ..
            } = self.ts().get(from_d).kind
        {
            let v = self.lower_expr(value);
            let src = self.materialize_addr(v, from_ty);
            let sz = self.ts().size_of(to_d) as i64;
            let al = self.ts().align_of(to_d).max(1) as u32;
            let slot = self.b.alloc_synthetic_struct(sz, i64::from(al));
            let dst = self.b.local_addr(slot);
            let esz = self.elem_size_of(to_elem);
            let copy_bytes = (fn_ * esz) as i64;
            if copy_bytes > 0 {
                self.b.mcpy(dst, src, copy_bytes, al);
            }
            if tn > fn_ && fn_ > 0 && esz > 0 {
                let last_src = self
                    .b
                    .binop_imm(SsaBinOp::Add, src, ((fn_ - 1) * esz) as i64);
                self.emit_array_fill_loop(dst, last_src, fn_, tn, esz, al);
            }
            return EvalVal::Addr(dst);
        }

        // Scalar numeric / float / pointer casts.
        let v = self.lower_expr(value);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let s = self.as_scalar(v);
        let from_fp = abi::is_float(self.ts(), from_ty);
        let to_fp = abi::is_float(self.ts(), target);
        if from_fp && to_fp {
            let r = match (
                abi::is_f32(self.ts(), from_ty),
                abi::is_f32(self.ts(), target),
            ) {
                (true, false) => self.b.fp_widen_to_f64(s),
                (false, true) => self.b.fp_narrow_to_f32(s),
                _ => s,
            };
            return EvalVal::Scalar(r);
        }
        if from_fp && !to_fp {
            let w = if abi::is_f32(self.ts(), from_ty) {
                self.b.fp_widen_to_f64(s)
            } else {
                s
            };
            let fk = if self.ts().is_signed(target) {
                FpCastKind::FpToInt
            } else {
                FpCastKind::UFpToInt
            };
            let iv = self.b.fp_cast(fk, w);
            return EvalVal::Scalar(self.normalize_scalar(iv, target));
        }
        if !from_fp && to_fp {
            let fk = if self.ts().is_signed(from_ty) {
                FpCastKind::IntToFp
            } else {
                FpCastKind::UIntToFp
            };
            let fv = if abi::is_f32(self.ts(), target) {
                self.b.fp_cast_to_f32(fk, s)
            } else {
                self.b.fp_cast(fk, s)
            };
            return EvalVal::Scalar(fv);
        }
        if matches!(self.ts().get(to_d).kind, TyKind::Pointer { .. })
            || to_d == TypeId::NULL
            || to_d == TypeId::UINTPTR
        {
            return EvalVal::Scalar(s);
        }
        EvalVal::Scalar(self.normalize_scalar(s, target))
    }

    fn lower_call(&mut self, ret_ty: TypeId, callee: &HirExpr, args: &[HirExpr]) -> EvalVal {
        let fn_ty = match self.ts().get(self.ts().dealias(callee.ty)).kind {
            TyKind::Pointer { referent, .. } => self.ts().dealias(referent),
            _ => self.ts().dealias(callee.ty),
        };
        let sig = match &self.ts().get(fn_ty).kind {
            TyKind::Func(s) => s.clone(),
            _ => return EvalVal::Void,
        };
        let is_c_var = sig.variadism == Variadism::C;
        let ret_abi = abi::classify_return_abi(self.ts(), self.target, ret_ty);

        // Evaluate callee target if indirect.
        let direct_pc = match callee.kind {
            HirExprKind::FuncRef(sym) => Some(self.db.funcs[&sym].ent_pc),
            _ => None,
        };
        let indirect_target = if direct_pc.is_none() {
            let cv = self.lower_expr(callee);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            Some(self.as_scalar(cv))
        } else {
            None
        };

        // Evaluate all arguments left-to-right (even zero-sized ones for side effects).
        let mut eval_args: Vec<(EvalVal, TypeId, bool)> = Vec::with_capacity(args.len());
        let n_fixed_hir = sig.params.len();
        for (i, a) in args.iter().enumerate() {
            let v = self.lower_expr(a);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let is_var_tail = is_c_var && i >= n_fixed_hir;
            eval_args.push((v, a.ty, is_var_tail));
        }

        let mut call_vals: Vec<ValueId> = Vec::new();
        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        let mut fp_mask = FpMask::EMPTY;
        let mut widths = ArgWidths::default();
        let mut fixed_abi_count: usize = 0;

        // Reserve out-pointer slot if ReturnAbi::AggOutPtr.
        let out_slot = if let ReturnAbi::AggOutPtr { size, align } = &ret_abi {
            let slot = self.b.alloc_synthetic_struct(*size, i64::from(*align));
            call_vals.push(self.b.local_addr(slot));
            arg_aggs.push(None);
            fixed_abi_count += 1;
            Some(slot)
        } else {
            None
        };

        let abi_row = self.target.abi_row(CallConv::Target);
        // Under Windows ARM64 variadic ABI, EVERY argument (fixed and variadic)
        // rides the integer bank (`fp_mask` empty) and composites > 16 bytes
        // (including HFAs) pass by reference. Under Microsoft x64, `fp_mask`
        // MUST stay set for fixed and variadic FP args so `plan_mirrored_call`
        // mirrors them in both XMM and GPR registers.
        let win_arm64_var = is_c_var && abi_row.abi().win_arm64_variadic();

        for (ev, aty, is_var_tail) in eval_args {
            let pabi = abi::classify_param_abi_variadic(
                self.ts(),
                self.target,
                aty,
                is_var_tail || win_arm64_var,
            );
            if matches!(pabi, ParamAbi::ZeroSized) {
                continue;
            }
            let pos = call_vals.len();
            if !is_var_tail {
                fixed_abi_count += 1;
            }
            match pabi {
                ParamAbi::ZeroSized => unreachable!(),
                ParamAbi::Scalar {
                    is_fp,
                    is_f32,
                    width,
                    ..
                } => {
                    let mut s = self.as_scalar(ev);
                    if is_var_tail && is_f32 {
                        // C default argument promotion: f32 -> f64 in variadic tail.
                        s = self.b.fp_widen_to_f64(s);
                        if !win_arm64_var {
                            fp_mask.set(pos);
                        }
                        widths.set(pos, 8);
                    } else {
                        if is_fp && !win_arm64_var {
                            fp_mask.set(pos);
                        }
                        widths.set(pos, u32::from(width));
                    }
                    call_vals.push(s);
                    arg_aggs.push(None);
                }
                ParamAbi::AggInRegs(desc) => {
                    let addr = self.materialize_addr(ev, aty);
                    let idx = self.b.intern_agg_desc(desc);
                    call_vals.push(addr);
                    arg_aggs.push(Some(idx));
                }
                ParamAbi::AggByRef { size, align } => {
                    // Caller owns copy passed by address.
                    let src = self.materialize_addr(ev, aty);
                    let tmp = self.b.alloc_synthetic_struct(size, i64::from(align));
                    let dst = self.b.local_addr(tmp);
                    if size > 0 {
                        self.b.mcpy(dst, src, size, align);
                    }
                    call_vals.push(dst);
                    arg_aggs.push(None);
                }
            }
        }

        let fp_return = matches!(ret_abi, ReturnAbi::Scalar { is_fp: true, .. });
        let fixed_args = if is_c_var {
            fixed_abi_count
        } else {
            call_vals.len()
        };

        let ret_temp = match &ret_abi {
            ReturnAbi::AggRegs(desc) | ReturnAbi::AggIndirect(desc) => {
                let ridx = self.b.intern_agg_desc(desc.clone());
                let slot = self
                    .b
                    .alloc_synthetic_struct(desc.size as i64, i64::from(desc.align));
                Some((ridx, slot))
            }
            _ => None,
        };

        let call = if let Some(pc) = direct_pc {
            self.b.call(
                pc,
                call_vals,
                fixed_args,
                fp_return,
                fp_mask,
                CallConv::Target,
            )
        } else {
            self.b.call_indirect(
                indirect_target.unwrap(),
                call_vals,
                is_c_var,
                fixed_args,
                fp_return,
                fp_mask,
                CallConv::Target,
            )
        };

        self.b.set_call_arg_widths(call, widths);
        if arg_aggs.iter().any(Option::is_some) {
            self.b.set_call_arg_aggs(call, arg_aggs);
        }
        if let Some(slot) = out_slot {
            self.b.set_call_out_slot(call, slot);
            return EvalVal::Addr(self.b.local_addr(slot));
        }
        if let Some((ridx, slot)) = ret_temp {
            self.b.set_call_ret_agg(call, ridx, slot);
            return EvalVal::Addr(self.b.local_addr(slot));
        }
        match ret_abi {
            ReturnAbi::Void => EvalVal::Void,
            ReturnAbi::Scalar { is_f32: true, .. } => EvalVal::Scalar(self.b.mark_f32(call)),
            ReturnAbi::Scalar { .. } => EvalVal::Scalar(self.normalize_scalar(call, ret_ty)),
            _ => EvalVal::Void,
        }
    }

    fn lower_alloc(
        &mut self,
        loc: Loc,
        res_ty: TypeId,
        kind: AllocKind,
        init: &HirExpr,
        cap: Option<&HirExpr>,
        expand_len: bool,
    ) -> EvalVal {
        let tsz = self.ts().size_of(res_ty) as i64;
        let tal = self.ts().align_of(res_ty).max(1) as u32;
        let res_slot = self.b.alloc_synthetic_struct(tsz, i64::from(tal));
        let res_addr = self.b.local_addr(res_slot);

        match kind {
            AllocKind::Object => {
                let obj_ty = init.ty;
                let obj_sz = self.elem_size_of(obj_ty);
                let ptr_ty = match self.ts().get(self.ts().dealias(res_ty)).kind {
                    TyKind::Tagged(ref ms) => ms
                        .iter()
                        .copied()
                        .find(|&m| m != TypeId::NOMEM)
                        .unwrap_or(TypeId::VOID),
                    _ => res_ty,
                };
                if obj_sz == 0 {
                    let _ = self.lower_expr(init);
                    let z = self.b.imm(0);
                    self.write_tagged_ok(res_addr, ptr_ty, EvalVal::Scalar(z));
                    return EvalVal::Addr(res_addr);
                }
                let bytes = self.b.imm(obj_sz as i64);
                let ptr = self.emit_rt_malloc(bytes);
                let ok_bb = self.b.new_block();
                let fail_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                let z = self.b.imm(0);
                let is_null = self.b.binop(SsaBinOp::Eq, ptr, z);
                self.b.branch_nonzero(is_null, fail_bb, ok_bb);

                self.b.switch_to(fail_bb);
                let nomem_tag = self.b.imm(self.ts().hash_of(TypeId::NOMEM) as i64);
                self.b.store(res_addr, nomem_tag, StoreKind::I32);
                self.b.jmp(done_bb);

                self.b.switch_to(ok_bb);
                self.lower_init_into(ptr, init, obj_ty);
                if self.b.is_block_open() {
                    self.write_tagged_ok(res_addr, ptr_ty, EvalVal::Scalar(ptr));
                    self.b.jmp(done_bb);
                }

                self.b.switch_to(done_bb);
                EvalVal::Addr(res_addr)
            }
            AllocKind::Copy => {
                let slice_ty = self.ok_member_of_tagged(res_ty);
                let elem_ty = match self.ts().get(self.ts().dealias(slice_ty)).kind {
                    TyKind::Slice(e) => e,
                    _ => TypeId::U8,
                };
                let esz = self.elem_size_of(elem_ty);
                let sv = self.lower_expr(init);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let saddr = self.materialize_addr(sv, init.ty);
                let src_ptr = self.b.load(saddr, LoadKind::I64);
                let la = self.b.binop_imm(SsaBinOp::Add, saddr, 8);
                let slen = self.b.load(la, LoadKind::I64);
                let bytes = self.b.binop_imm(SsaBinOp::Mul, slen, esz as i64);
                self.alloc_slice_finish(
                    res_addr,
                    slice_ty,
                    bytes,
                    slen,
                    slen,
                    Some((src_ptr, bytes)),
                )
            }
            AllocKind::Cap => {
                let slice_ty = self.ok_member_of_tagged(res_ty);
                let elem_ty = match self.ts().get(self.ts().dealias(slice_ty)).kind {
                    TyKind::Slice(e) => e,
                    _ => TypeId::U8,
                };
                let esz = self.elem_size_of(elem_ty);
                let iv = self.lower_expr(init);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let cap_v = self.lower_expr(cap.unwrap());
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let cap_s = self.as_scalar(cap_v);
                let (init_ptr, init_len) = match self.ts().get(self.ts().dealias(init.ty)).kind {
                    TyKind::Array {
                        kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                        ..
                    } => {
                        let a = self.materialize_addr(iv, init.ty);
                        (a, self.b.imm(n as i64))
                    }
                    TyKind::Slice(_) => {
                        let a = self.materialize_addr(iv, init.ty);
                        let p = self.b.load(a, LoadKind::I64);
                        let la = self.b.binop_imm(SsaBinOp::Add, a, 8);
                        (p, self.b.load(la, LoadKind::I64))
                    }
                    _ => (self.b.imm(0), self.b.imm(0)),
                };
                // Runtime check: cap >= init_len.
                let ok_cap = self.b.binop(SsaBinOp::Uge, cap_s, init_len);
                self.emit_assert_cond_fixed(loc, ok_cap, FixedAbort::CapTooSmall);

                let alloc_bytes = self.b.binop_imm(SsaBinOp::Mul, cap_s, esz as i64);
                let copy_bytes = self.b.binop_imm(SsaBinOp::Mul, init_len, esz as i64);
                let final_len = if expand_len { cap_s } else { init_len };
                let out = self.alloc_slice_finish(
                    res_addr,
                    slice_ty,
                    alloc_bytes,
                    final_len,
                    cap_s,
                    Some((init_ptr, copy_bytes)),
                );
                if expand_len && esz > 0 {
                    // Fill remaining elements [init_len..cap_s) with last element of init.
                    let tag = self.b.load(res_addr, LoadKind::U32);
                    let ok_h = self.b.imm(self.ts().hash_of(slice_ty) as i64);
                    let is_ok = self.b.binop(SsaBinOp::Eq, tag, ok_h);
                    let fill_bb = self.b.new_block();
                    let after_bb = self.b.new_block();
                    self.b.branch_zero(is_ok, after_bb, fill_bb);
                    self.b.switch_to(fill_bb);
                    let poff = self.ts().tagged_payload_offset(slice_ty) as i64;
                    let sl_addr = self.b.binop_imm(SsaBinOp::Add, res_addr, poff);
                    let dst_base = self.b.load(sl_addr, LoadKind::I64);
                    let one = self.b.imm(1);
                    let last_idx = self.b.binop(SsaBinOp::Sub, init_len, one);
                    let last_off = self.b.binop_imm(SsaBinOp::Mul, last_idx, esz as i64);
                    let last_ptr = self.b.binop(SsaBinOp::Add, init_ptr, last_off);
                    let idx_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(idx_slot, init_len, StoreKind::I64);
                    let hdr = self.b.new_block();
                    let body = self.b.new_block();
                    self.b.jmp(hdr);
                    self.b.switch_to(hdr);
                    let cur = self.b.load_local(idx_slot, LoadKind::I64);
                    let lt = self.b.binop(SsaBinOp::Ult, cur, cap_s);
                    self.b.branch_zero(lt, after_bb, body);
                    self.b.switch_to(body);
                    let doff = self.b.binop_imm(SsaBinOp::Mul, cur, esz as i64);
                    let dp = self.b.binop(SsaBinOp::Add, dst_base, doff);
                    let ebytes = self.b.imm(esz as i64);
                    self.emit_rt_memcpy(dp, last_ptr, ebytes);
                    let nxt = self.b.binop_imm(SsaBinOp::Add, cur, 1);
                    self.b.store_local(idx_slot, nxt, StoreKind::I64);
                    self.b.jmp(hdr);
                    self.b.switch_to(after_bb);
                }
                out
            }
        }
    }

    fn alloc_slice_finish(
        &mut self,
        res_addr: ValueId,
        slice_ty: TypeId,
        alloc_bytes: ValueId,
        len: ValueId,
        cap: ValueId,
        copy: Option<(ValueId, ValueId)>,
    ) -> EvalVal {
        let z = self.b.imm(0);
        let is_zero = self.b.binop(SsaBinOp::Eq, alloc_bytes, z);
        let zero_bb = self.b.new_block();
        let alloc_bb = self.b.new_block();
        let ok_bb = self.b.new_block();
        let fail_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        let ptr_slot = self.b.alloc_synthetic_local();
        self.b.branch_nonzero(is_zero, zero_bb, alloc_bb);

        self.b.switch_to(zero_bb);
        let null_v = self.b.imm(0);
        self.b.store_local(ptr_slot, null_v, StoreKind::I64);
        self.b.jmp(ok_bb);

        self.b.switch_to(alloc_bb);
        let ptr = self.emit_rt_malloc(alloc_bytes);
        let z2 = self.b.imm(0);
        let failed = self.b.binop(SsaBinOp::Eq, ptr, z2);
        self.b.store_local(ptr_slot, ptr, StoreKind::I64);
        self.b.branch_nonzero(failed, fail_bb, ok_bb);

        self.b.switch_to(fail_bb);
        let nomem_tag = self.b.imm(self.ts().hash_of(TypeId::NOMEM) as i64);
        self.b.store(res_addr, nomem_tag, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(ok_bb);
        let final_ptr = self.b.load_local(ptr_slot, LoadKind::I64);
        if let Some((src, cbytes)) = copy {
            let z3 = self.b.imm(0);
            let nz = self.b.binop(SsaBinOp::Ne, cbytes, z3);
            let do_cp = self.b.new_block();
            let after_cp = self.b.new_block();
            self.b.branch_zero(nz, after_cp, do_cp);
            self.b.switch_to(do_cp);
            self.emit_rt_memcpy(final_ptr, src, cbytes);
            self.b.jmp(after_cp);
            self.b.switch_to(after_cp);
        }
        let ok_tag = self.b.imm(self.ts().hash_of(slice_ty) as i64);
        self.b.store(res_addr, ok_tag, StoreKind::I32);
        let poff = self.ts().tagged_payload_offset(slice_ty) as i64;
        let sl = self.b.binop_imm(SsaBinOp::Add, res_addr, poff);
        self.b.store(sl, final_ptr, StoreKind::I64);
        let la = self.b.binop_imm(SsaBinOp::Add, sl, 8);
        let ca = self.b.binop_imm(SsaBinOp::Add, sl, 16);
        self.b.store(la, len, StoreKind::I64);
        self.b.store(ca, cap, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        EvalVal::Addr(res_addr)
    }

    fn ok_member_of_tagged(&self, tagged: TypeId) -> TypeId {
        match &self.ts().get(self.ts().dealias(tagged)).kind {
            TyKind::Tagged(ms) => ms
                .iter()
                .copied()
                .find(|&m| m != TypeId::NOMEM)
                .unwrap_or(TypeId::VOID),
            _ => tagged,
        }
    }

    fn write_tagged_ok(&mut self, res_addr: ValueId, ok_ty: TypeId, val: EvalVal) {
        let tag = self.b.imm(self.ts().hash_of(ok_ty) as i64);
        self.b.store(res_addr, tag, StoreKind::I32);
        if !abi::is_zero_sized(self.ts(), ok_ty) {
            let poff = self.ts().tagged_payload_offset(ok_ty) as i64;
            let paddr = self.b.binop_imm(SsaBinOp::Add, res_addr, poff);
            self.write_val_to_addr(paddr, val, ok_ty);
        }
    }

    fn lower_free(&mut self, inner: &HirExpr) {
        let d = self.ts().dealias(inner.ty);
        let ptr = match self.ts().get(d).kind {
            TyKind::Slice(_) | TyKind::Prim(PrimType::Str) => {
                let v = self.lower_expr(inner);
                if !self.b.is_block_open() {
                    return;
                }
                let a = self.materialize_addr(v, inner.ty);
                self.b.load(a, LoadKind::I64)
            }
            _ => {
                let v = self.lower_expr(inner);
                if !self.b.is_block_open() {
                    return;
                }
                self.as_scalar(v)
            }
        };
        self.emit_rt_free(ptr);
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_append_insert(
        &mut self,
        loc: Loc,
        res_ty: TypeId,
        is_insert: bool,
        object: &HirExpr,
        index: Option<&HirExpr>,
        value: &HirExpr,
        length: Option<&HirExpr>,
        is_static: bool,
        is_multi: bool,
    ) -> EvalVal {
        let slice_addr = self.lower_lvalue(object);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let elem_ty = match self.ts().get(self.ts().dealias(object.ty)).kind {
            TyKind::Slice(e) => e,
            _ => TypeId::U8,
        };
        let esz = self.elem_size_of(elem_ty);
        let len_addr = self.b.binop_imm(SsaBinOp::Add, slice_addr, 8);
        let cap_addr = self.b.binop_imm(SsaBinOp::Add, slice_addr, 16);
        let old_len = self.b.load(len_addr, LoadKind::I64);
        let ins_idx = if let Some(ix) = index {
            let iv = self.lower_expr(ix);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let idx = self.as_scalar(iv);
            let ok = self.b.binop(SsaBinOp::Ule, idx, old_len);
            self.emit_assert_cond_fixed(loc, ok, FixedAbort::Oob);
            idx
        } else {
            old_len
        };

        let val_ev = self.lower_expr(value);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let (add_count, src_info) = if is_multi {
            let sa = self.materialize_addr(val_ev, value.ty);
            let sp = self.b.load(sa, LoadKind::I64);
            let sla = self.b.binop_imm(SsaBinOp::Add, sa, 8);
            let sl = self.b.load(sla, LoadKind::I64);
            (sl, AppendSrc::Slice(sp))
        } else if let Some(len_e) = length {
            let lv = self.lower_expr(len_e);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let count = self.as_scalar(lv);
            let sa = self.materialize_addr(val_ev, value.ty);
            let init_n = match self.ts().get(self.ts().dealias(value.ty)).kind {
                TyKind::Array {
                    kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                    ..
                } => n,
                _ => 1,
            };
            (count, AppendSrc::Expand { base: sa, init_n })
        } else {
            (self.b.imm(1), AppendSrc::Single(val_ev))
        };

        let new_len = self.b.binop(SsaBinOp::Add, old_len, add_count);
        let res_slot = self.b.alloc_synthetic_struct(4, 4);
        let res_addr = self.b.local_addr(res_slot);
        let ok_bb = self.b.new_block();
        let fail_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        if is_static {
            let cur_cap = self.b.load(cap_addr, LoadKind::I64);
            let fits = self.b.binop(SsaBinOp::Ule, new_len, cur_cap);
            self.b.branch_zero(fits, fail_bb, ok_bb);
        } else {
            self.b.store(len_addr, new_len, StoreKind::I64);
            let ok = self.emit_rt_ensure(slice_addr, esz);
            self.b.branch_zero(ok, fail_bb, ok_bb);
        }

        self.b.switch_to(fail_bb);
        if !is_static {
            self.b.store(len_addr, old_len, StoreKind::I64);
        }
        let nomem_tag = self.b.imm(self.ts().hash_of(TypeId::NOMEM) as i64);
        self.b.store(res_addr, nomem_tag, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(ok_bb);
        if is_static {
            self.b.store(len_addr, new_len, StoreKind::I64);
        }
        let data_ptr = self.b.load(slice_addr, LoadKind::I64);
        if esz > 0 {
            if is_insert {
                let tail_cnt = self.b.binop(SsaBinOp::Sub, old_len, ins_idx);
                let tail_bytes = self.b.binop_imm(SsaBinOp::Mul, tail_cnt, esz as i64);
                let z = self.b.imm(0);
                let has_tail = self.b.binop(SsaBinOp::Ne, tail_bytes, z);
                let mv_bb = self.b.new_block();
                let after_mv = self.b.new_block();
                self.b.branch_zero(has_tail, after_mv, mv_bb);
                self.b.switch_to(mv_bb);
                let src_off = self.b.binop_imm(SsaBinOp::Mul, ins_idx, esz as i64);
                let dst_idx = self.b.binop(SsaBinOp::Add, ins_idx, add_count);
                let dst_off = self.b.binop_imm(SsaBinOp::Mul, dst_idx, esz as i64);
                let src_p = self.b.binop(SsaBinOp::Add, data_ptr, src_off);
                let dst_p = self.b.binop(SsaBinOp::Add, data_ptr, dst_off);
                self.emit_rt_memmove(dst_p, src_p, tail_bytes);
                self.b.jmp(after_mv);
                self.b.switch_to(after_mv);
            }
            let base_off = self.b.binop_imm(SsaBinOp::Mul, ins_idx, esz as i64);
            let dst_base = self.b.binop(SsaBinOp::Add, data_ptr, base_off);
            match src_info {
                AppendSrc::Single(ev) => self.write_val_to_addr(dst_base, ev, elem_ty),
                AppendSrc::Slice(src_ptr) => {
                    let bytes = self.b.binop_imm(SsaBinOp::Mul, add_count, esz as i64);
                    let z = self.b.imm(0);
                    let nz = self.b.binop(SsaBinOp::Ne, bytes, z);
                    let cp_bb = self.b.new_block();
                    let after_cp = self.b.new_block();
                    self.b.branch_zero(nz, after_cp, cp_bb);
                    self.b.switch_to(cp_bb);
                    self.emit_rt_memcpy(dst_base, src_ptr, bytes);
                    self.b.jmp(after_cp);
                    self.b.switch_to(after_cp);
                }
                AppendSrc::Expand { base, init_n } => {
                    let i_slot = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(i_slot, z, StoreKind::I64);
                    let hdr = self.b.new_block();
                    let body = self.b.new_block();
                    let after_f = self.b.new_block();
                    self.b.jmp(hdr);
                    self.b.switch_to(hdr);
                    let cur = self.b.load_local(i_slot, LoadKind::I64);
                    let lt = self.b.binop(SsaBinOp::Ult, cur, add_count);
                    self.b.branch_zero(lt, after_f, body);
                    self.b.switch_to(body);
                    // Clamp source index to init_n - 1.
                    let last_i = self.b.imm((init_n.saturating_sub(1)) as i64);
                    let in_init = self.b.binop(SsaBinOp::Ult, cur, last_i);
                    let sidx_slot = self.b.alloc_synthetic_local();
                    let use_cur = self.b.new_block();
                    let use_last = self.b.new_block();
                    let do_elem = self.b.new_block();
                    self.b.branch_zero(in_init, use_last, use_cur);
                    self.b.switch_to(use_cur);
                    self.b.store_local(sidx_slot, cur, StoreKind::I64);
                    self.b.jmp(do_elem);
                    self.b.switch_to(use_last);
                    self.b.store_local(sidx_slot, last_i, StoreKind::I64);
                    self.b.jmp(do_elem);
                    self.b.switch_to(do_elem);
                    let sidx = self.b.load_local(sidx_slot, LoadKind::I64);
                    let soff = self.b.binop_imm(SsaBinOp::Mul, sidx, esz as i64);
                    let doff = self.b.binop_imm(SsaBinOp::Mul, cur, esz as i64);
                    let sp = self.b.binop(SsaBinOp::Add, base, soff);
                    let dp = self.b.binop(SsaBinOp::Add, dst_base, doff);
                    let eb = self.b.imm(esz as i64);
                    self.emit_rt_memcpy(dp, sp, eb);
                    let nxt = self.b.binop_imm(SsaBinOp::Add, cur, 1);
                    self.b.store_local(i_slot, nxt, StoreKind::I64);
                    self.b.jmp(hdr);
                    self.b.switch_to(after_f);
                }
            }
        }
        let void_tag = self.b.imm(self.ts().hash_of(TypeId::VOID) as i64);
        self.b.store(res_addr, void_tag, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        let _ = res_ty;
        EvalVal::Addr(res_addr)
    }

    fn lower_delete(&mut self, loc: Loc, inner: &HirExpr, is_static: bool) {
        let (obj, start, end) = match &inner.kind {
            HirExprKind::Index { obj, index, .. } => {
                let iv = self.lower_expr(index);
                if !self.b.is_block_open() {
                    return;
                }
                let s = self.as_scalar(iv);
                let e = self.b.binop_imm(SsaBinOp::Add, s, 1);
                (obj.as_ref(), s, e)
            }
            HirExprKind::Slice {
                obj, start, end, ..
            } => {
                let s = match start {
                    Some(se) => {
                        let v = self.lower_expr(se);
                        if !self.b.is_block_open() {
                            return;
                        }
                        self.as_scalar(v)
                    }
                    None => self.b.imm(0),
                };
                let e = match end {
                    Some(ee) => {
                        let v = self.lower_expr(ee);
                        if !self.b.is_block_open() {
                            return;
                        }
                        self.as_scalar(v)
                    }
                    None => {
                        let sa = self.lower_lvalue(obj);
                        if !self.b.is_block_open() {
                            return;
                        }
                        let la = self.b.binop_imm(SsaBinOp::Add, sa, 8);
                        self.b.load(la, LoadKind::I64)
                    }
                };
                (obj.as_ref(), s, e)
            }
            _ => return,
        };
        let slice_addr = self.lower_lvalue(obj);
        if !self.b.is_block_open() {
            return;
        }
        let elem_ty = match self.ts().get(self.ts().dealias(obj.ty)).kind {
            TyKind::Slice(e) => e,
            _ => TypeId::U8,
        };
        let esz = self.elem_size_of(elem_ty);
        let data_ptr = self.b.load(slice_addr, LoadKind::I64);
        let len_addr = self.b.binop_imm(SsaBinOp::Add, slice_addr, 8);
        let old_len = self.b.load(len_addr, LoadKind::I64);

        let ok1 = self.b.binop(SsaBinOp::Ule, start, end);
        let ok2 = self.b.binop(SsaBinOp::Ule, end, old_len);
        let ok = self.b.binop(SsaBinOp::And, ok1, ok2);
        self.emit_assert_cond_fixed(loc, ok, FixedAbort::Oob);

        let del_cnt = self.b.binop(SsaBinOp::Sub, end, start);
        let tail_cnt = self.b.binop(SsaBinOp::Sub, old_len, end);
        if esz > 0 {
            let tail_bytes = self.b.binop_imm(SsaBinOp::Mul, tail_cnt, esz as i64);
            let z = self.b.imm(0);
            let nz = self.b.binop(SsaBinOp::Ne, tail_bytes, z);
            let mv_bb = self.b.new_block();
            let after_bb = self.b.new_block();
            self.b.branch_zero(nz, after_bb, mv_bb);
            self.b.switch_to(mv_bb);
            let soff = self.b.binop_imm(SsaBinOp::Mul, end, esz as i64);
            let doff = self.b.binop_imm(SsaBinOp::Mul, start, esz as i64);
            let sp = self.b.binop(SsaBinOp::Add, data_ptr, soff);
            let dp = self.b.binop(SsaBinOp::Add, data_ptr, doff);
            self.emit_rt_memmove(dp, sp, tail_bytes);
            self.b.jmp(after_bb);
            self.b.switch_to(after_bb);
        }
        let new_len = self.b.binop(SsaBinOp::Sub, old_len, del_cnt);
        self.b.store(len_addr, new_len, StoreKind::I64);
        if !is_static {
            self.emit_rt_unensure(slice_addr, esz);
        }
    }

    fn lower_len(&mut self, inner: &HirExpr) -> EvalVal {
        let d = self.ts().dealias(inner.ty);
        if let TyKind::Array {
            kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
            ..
        } = self.ts().get(d).kind
        {
            return EvalVal::Scalar(self.b.imm(n as i64));
        }
        let v = self.lower_expr(inner);
        let addr = self.materialize_addr(v, inner.ty);
        let len_addr = self.b.binop_imm(SsaBinOp::Add, addr, 8);
        EvalVal::Scalar(self.b.load(len_addr, LoadKind::I64))
    }

    fn lower_vastart(&mut self, ty: TypeId) -> EvalVal {
        let sz = self.ts().size_of(ty) as i64;
        let al = self.ts().align_of(ty).max(1) as i64;
        let slot = self.b.alloc_synthetic_struct(sz, al);
        let ap_addr = self.b.local_addr(slot);
        let last_addr = match self.last_param_slot {
            Some(s) => self.b.local_addr(s),
            None => self.b.imm(0),
        };
        self.b
            .intrinsic(Intrinsic::VaStart as i64, vec![ap_addr, last_addr]);
        EvalVal::Addr(ap_addr)
    }

    fn lower_vaarg(&mut self, ap: &HirExpr, ty: TypeId) -> EvalVal {
        let ap_addr = self.lower_lvalue(ap);
        if abi::is_zero_sized(self.ts(), ty) {
            return EvalVal::Void;
        }
        let (desc, needs_temp) = abi::build_va_arg_desc(self.ts(), self.target, ty);
        let packed = self.b.imm(desc.pack());
        let mut args = vec![ap_addr, packed];
        if needs_temp {
            let sz = self.ts().size_of(ty).max(1) as i64;
            let al = self.ts().align_of(ty).max(1) as i64;
            let tmp = self.b.alloc_synthetic_struct(sz, al);
            args.push(self.b.local_addr(tmp));
        }
        let res = self.b.intrinsic(Intrinsic::VaArg as i64, args);
        // `Intrinsic::VaArg` returns a pointer to the argument slot (or the
        // composed temporary for `HOMOGENEOUS`/`EIGHTBYTES`, or the dereferenced
        // copy for `by_ref`); load scalar or return address for aggregates.
        self.read_val_from_addr(res, ty)
    }

    pub(crate) fn emit_assert_cond_fixed(&mut self, loc: Loc, cond: ValueId, code: FixedAbort) {
        let ok_bb = self.b.new_block();
        let fail_bb = self.b.new_block();
        self.b.branch_zero(cond, fail_bb, ok_bb);
        self.b.switch_to(fail_bb);
        self.emit_abort_fixed(loc, code);
        self.b.switch_to(ok_bb);
    }

    fn emit_array_fill_loop(
        &mut self,
        dst_base: ValueId,
        elem_src: ValueId,
        start: u64,
        total_len: u64,
        esz: u64,
        al: u32,
    ) {
        if start >= total_len || esz == 0 {
            return;
        }
        if total_len - start <= 16 {
            for i in start..total_len {
                let d = self.b.binop_imm(SsaBinOp::Add, dst_base, (i * esz) as i64);
                self.b.mcpy(d, elem_src, esz as i64, al);
            }
            return;
        }
        let idx_slot = self.b.alloc_synthetic_local();
        let s_imm = self.b.imm(start as i64);
        self.b.store_local(idx_slot, s_imm, StoreKind::I64);
        let hdr = self.b.new_block();
        let body = self.b.new_block();
        let done = self.b.new_block();
        self.b.jmp(hdr);
        self.b.switch_to(hdr);
        let cur = self.b.load_local(idx_slot, LoadKind::I64);
        let lim = self.b.imm(total_len as i64);
        let lt = self.b.binop(SsaBinOp::Ult, cur, lim);
        self.b.branch_zero(lt, done, body);
        self.b.switch_to(body);
        let off = self.b.binop_imm(SsaBinOp::Mul, cur, esz as i64);
        let d = self.b.binop(SsaBinOp::Add, dst_base, off);
        let eb = self.b.imm(esz as i64);
        self.emit_rt_memcpy(d, elem_src, eb);
        let nxt = self.b.binop_imm(SsaBinOp::Add, cur, 1);
        self.b.store_local(idx_slot, nxt, StoreKind::I64);
        self.b.jmp(hdr);
        self.b.switch_to(done);
    }

    /// Initialize an allocated object directly in-place at `dst` without creating a stack copy
    /// (essential for large heap arrays such as `alloc([1...])` of 500 TB expecting `nomem`).
    fn lower_init_into(&mut self, dst: ValueId, init: &HirExpr, obj_ty: TypeId) {
        match &init.kind {
            HirExprKind::Const(ConstVal::Undefined) => {}
            HirExprKind::ArrayLit { elems, expand } => {
                self.lower_array_into(dst, obj_ty, elems, *expand);
            }
            HirExprKind::Cast {
                kind: CastKind::Cast,
                value,
                target,
            } if matches!(
                self.ts().get(self.ts().dealias(*target)).kind,
                TyKind::Array {
                    kind: ArrayKind::Bounded(_),
                    ..
                }
            ) && matches!(value.kind, HirExprKind::ArrayLit { .. }) =>
            {
                if let HirExprKind::ArrayLit { elems, expand } = &value.kind {
                    self.lower_array_into(dst, *target, elems, *expand);
                }
            }
            HirExprKind::StructLit {
                fields,
                autofill_zero,
            } => {
                let sz = self.elem_size_of(obj_ty) as i64;
                let al = self.ts().align_of(obj_ty).max(1) as u32;
                if *autofill_zero && sz > 0 {
                    self.b.mzero(dst, sz, al);
                }
                for (off, e) in fields {
                    let v = self.lower_expr(e);
                    if !self.b.is_block_open() {
                        return;
                    }
                    let d = if *off == 0 {
                        dst
                    } else {
                        self.b.binop_imm(SsaBinOp::Add, dst, *off as i64)
                    };
                    self.write_val_to_addr(d, v, e.ty);
                }
            }
            _ => {
                let v = self.lower_expr(init);
                if self.b.is_block_open() {
                    self.write_val_to_addr(dst, v, obj_ty);
                }
            }
        }
    }

    fn lower_array_into(&mut self, dst: ValueId, arr_ty: TypeId, elems: &[HirExpr], expand: bool) {
        let (elem_ty, total_len) = match self.ts().get(self.ts().dealias(arr_ty)).kind {
            TyKind::Array {
                elem,
                kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
            } => (elem, n),
            _ => (TypeId::U8, elems.len() as u64),
        };
        let esz = self.elem_size_of(elem_ty);
        let eal = self.ts().align_of(elem_ty).max(1) as u32;
        for (i, e) in elems.iter().enumerate() {
            let v = self.lower_expr(e);
            if !self.b.is_block_open() {
                return;
            }
            if esz > 0 {
                let d = if i == 0 {
                    dst
                } else {
                    self.b
                        .binop_imm(SsaBinOp::Add, dst, ((i as u64) * esz) as i64)
                };
                self.write_val_to_addr(d, v, elem_ty);
            }
        }
        if expand && !elems.is_empty() && (elems.len() as u64) < total_len && esz > 0 {
            let last_off = ((elems.len() as u64) - 1) * esz;
            let last_ptr = if last_off == 0 {
                dst
            } else {
                self.b.binop_imm(SsaBinOp::Add, dst, last_off as i64)
            };
            self.emit_array_fill_loop(dst, last_ptr, elems.len() as u64, total_len, esz, eal);
        }
    }
}

enum AppendSrc {
    Single(EvalVal),
    Slice(ValueId),
    Expand { base: ValueId, init_n: u64 },
}
