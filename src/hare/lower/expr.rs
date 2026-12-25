//! Expression lowering from Hare HIR to `badc` SSA.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{
    ArgWidths, BinOp as SsaBinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::target::CallConv;

use super::super::ast::{AllocKind, BinOp, CastKind, PrimType, UnOp, Variadism};
use super::super::error::Loc;
use super::super::hir::{ConstVal, FixedAbort, HirExpr, HirExprKind};
use super::super::types::{
    ArrayKind, CaseMember, SIZE_UNDEFINED, TagConv, TagPath, TyKind, TypeId,
};
use super::abi::{self, ParamAbi, ReturnAbi};
use super::data::GlobalLoc;
use super::{EvalVal, FuncLowerer, LocalStorage};

impl<'a, 'b> FuncLowerer<'a, 'b> {
    pub(crate) fn lower_expr(&mut self, expr: &HirExpr) -> EvalVal {
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        self.set_loc(expr.loc);
        // The checker gives every expression a concrete type (6.6.10.5).
        if self.ts().is_flexible(expr.ty) {
            self.internal_error("an expression of a flexible type reached lowering");
            return EvalVal::Void;
        }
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
                ..
            }
            | HirExprKind::TupleIndex {
                obj,
                offset,
                auto_deref,
                ..
            } => {
                let align = if expr.is_packed() { 1 } else { 0 };
                self.lower_field_read(obj, *offset, *auto_deref, expr.ty, align)
            }
            HirExprKind::Index {
                obj,
                index,
                bounds_checked,
                ..
            } => {
                let align = if expr.is_packed() { 1 } else { 0 };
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
                tag,
                conv,
            } => self.lower_cast(expr.loc, *kind, value, *target, tag.as_ref(), conv.as_ref()),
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
            } => self.lower_append_insert(AppendArgs {
                loc: expr.loc,
                object,
                index: None,
                value,
                length: length.as_deref(),
                is_static: *is_static,
                is_multi: *is_multi,
            }),
            HirExprKind::Insert {
                object,
                index,
                value,
                length,
                is_static,
                is_multi,
            } => self.lower_append_insert(AppendArgs {
                loc: expr.loc,
                object,
                index: Some(index),
                value,
                length: length.as_deref(),
                is_static: *is_static,
                is_multi: *is_multi,
            }),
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
                if self.b.is_block_open() {
                    self.b.intrinsic(Intrinsic::VaEnd as i64, vec![addr]);
                }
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
            HirExprKind::IfLet { .. } => self.lower_if_let(expr),
            HirExprKind::For {
                scope,
                kind,
                bindings,
                cond,
                afterthought,
                body,
                else_br,
                iter_target,
            } => self.lower_for(super::stmt::ForArgs {
                scope: *scope,
                kind: *kind,
                bindings: bindings.as_deref(),
                cond: cond.as_deref(),
                afterthought: afterthought.as_deref(),
                body,
                else_br: else_br.as_deref(),
                iter_target: iter_target.as_ref(),
                res_ty: expr.ty,
            }),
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
                self.lower_scope_exit(*target, value.as_deref(), false);
                EvalVal::Void
            }
            HirExprKind::Continue { target } => {
                self.lower_continue(*target);
                EvalVal::Void
            }
            HirExprKind::Yield { target, value } => {
                self.lower_scope_exit(*target, value.as_deref(), true);
                EvalVal::Void
            }
            HirExprKind::Return { value } => {
                self.lower_return(value.as_deref());
                EvalVal::Void
            }
            HirExprKind::Defer(inner) => {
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

    pub(crate) fn offset_ptr(&mut self, base: ValueId, off: i64) -> ValueId {
        if off == 0 {
            base
        } else {
            self.b.binop_imm(SsaBinOp::Add, base, off)
        }
    }

    pub(crate) fn load_slice_ptr_len(&mut self, saddr: ValueId, align: u8) -> (ValueId, ValueId) {
        let psz = self.ptr_size();
        let lk = self.ptr_load_kind();
        let ptr = self.b.load_at(saddr, lk, false, align);
        let len_addr = self.b.binop_imm(SsaBinOp::Add, saddr, psz);
        let len = self.b.load_at(len_addr, lk, false, align);
        (ptr, len)
    }

    pub(crate) fn write_slice_header(
        &mut self,
        dst: ValueId,
        ptr: ValueId,
        len: ValueId,
        cap: ValueId,
    ) {
        let psz = self.ptr_size();
        let sk = self.ptr_store_kind();
        self.b.store(dst, ptr, sk);
        let la = self.b.binop_imm(SsaBinOp::Add, dst, psz);
        let ca = self.b.binop_imm(SsaBinOp::Add, dst, 2 * psz);
        self.b.store(la, len, sk);
        self.b.store(ca, cap, sk);
    }

    pub(crate) fn emit_nonzero_memop(
        &mut self,
        dst: ValueId,
        src: ValueId,
        bytes: ValueId,
        is_move: bool,
    ) {
        let z = self.b.imm(0);
        let nz = self.b.binop(SsaBinOp::Ne, bytes, z);
        let op_bb = self.b.new_block();
        let after_bb = self.b.new_block();
        self.b.branch_zero(nz, after_bb, op_bb);
        self.b.switch_to(op_bb);
        if is_move {
            self.emit_rt_memmove(dst, src, bytes);
        } else {
            self.emit_rt_memcpy(dst, src, bytes);
        }
        self.b.jmp(after_bb);
        self.b.switch_to(after_bb);
    }

    pub(crate) fn emit_clamped_expand_copy(
        &mut self,
        dst_base: ValueId,
        src_base: ValueId,
        init_n: u64,
        count: ValueId,
        esz: u64,
    ) {
        if esz == 0 {
            return;
        }
        let i_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(i_slot, z, StoreKind::I64);
        let hdr = self.b.new_block();
        let body = self.b.new_block();
        let done = self.b.new_block();
        self.b.jmp(hdr);
        self.b.switch_to(hdr);
        let cur = self.b.load_local(i_slot, LoadKind::I64);
        let lt = self.b.binop(SsaBinOp::Ult, cur, count);
        self.b.branch_zero(lt, done, body);
        self.b.switch_to(body);
        let last_i = self.b.imm(init_n.saturating_sub(1) as i64);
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
        let sp = self.b.binop(SsaBinOp::Add, src_base, soff);
        let dp = self.b.binop(SsaBinOp::Add, dst_base, doff);
        let eb = self.b.imm(esz as i64);
        self.emit_rt_memcpy(dp, sp, eb);
        let nxt = self.b.binop_imm(SsaBinOp::Add, cur, 1);
        self.b.store_local(i_slot, nxt, StoreKind::I64);
        self.b.jmp(hdr);
        self.b.switch_to(done);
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
        if !self.b.is_block_open() {
            return self.b.imm(0);
        }
        match &expr.kind {
            HirExprKind::LocalRef(lid) => match self.locals.get(lid.0 as usize).copied() {
                Some(LocalStorage::Scalar { slot, .. } | LocalStorage::Aggregate { slot, .. }) => {
                    self.b.local_addr(slot)
                }
                Some(LocalStorage::ZeroSized) => self.b.imm(0),
                None => {
                    self.internal_error(format!("local {} has no storage", lid.0));
                    self.b.imm(0)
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
                if !self.b.is_block_open() {
                    return self.b.imm(0);
                }
                self.as_scalar(v)
            }
            HirExprKind::Field {
                obj,
                offset,
                auto_deref,
                ..
            }
            | HirExprKind::TupleIndex {
                obj,
                offset,
                auto_deref,
                ..
            } => {
                let base = if *auto_deref {
                    let v = self.lower_expr(obj);
                    if !self.b.is_block_open() {
                        return self.b.imm(0);
                    }
                    self.as_scalar(v)
                } else {
                    let b = self.lower_lvalue(obj);
                    if !self.b.is_block_open() {
                        return self.b.imm(0);
                    }
                    b
                };
                self.offset_ptr(base, *offset as i64)
            }
            HirExprKind::Index {
                obj,
                index,
                bounds_checked,
                ..
            } => self.lower_index_addr(expr.loc, obj, index, *bounds_checked, expr.ty),
            _ => {
                let val = self.lower_expr(expr);
                if !self.b.is_block_open() {
                    return self.b.imm(0);
                }
                self.materialize_addr(val, expr.ty)
            }
        }
    }

    pub(crate) fn lower_const(&mut self, ty: TypeId, cv: &ConstVal) -> EvalVal {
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
                let start_idx = (*start as usize).min(elems.len());
                let tail_elems = elems.len() - start_idx;
                let arr_bytes = (tail_elems as u64 * esz) as i64;
                let arr_ptr = if arr_bytes > 0 {
                    let off = self.db.stage_const_object(ty, cv) as i64;
                    let hdr_src = self.b.imm_data(off);
                    let data_src = self.b.load(hdr_src, self.ptr_load_kind());
                    let arr_slot = self.b.alloc_synthetic_struct(arr_bytes, i64::from(eal));
                    let arr_dst = self.b.local_addr(arr_slot);
                    self.b.mcpy(arr_dst, data_src, arr_bytes, eal);
                    arr_dst
                } else {
                    self.b.imm(0)
                };
                let psz = self.ptr_size();
                let hdr_slot = self.b.alloc_synthetic_struct(3 * psz, psz);
                let hdr_dst = self.b.local_addr(hdr_slot);
                let lv = self.b.imm(*len as i64);
                let cv_v = self.b.imm(*cap as i64);
                self.write_slice_header(hdr_dst, arr_ptr, lv, cv_v);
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
                self.offset_ptr(base, *offset)
            }
            _ => {
                let t = self.ts().format_type(ty);
                self.internal_error(format!("constant {cv:?} of type '{t}'"));
                self.b.imm(0)
            }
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
        self.lower_array_into(base, ty, elems, expand);
        if !self.b.is_block_open() {
            return EvalVal::Void;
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
            let dst = self.offset_ptr(base, *off as i64);
            self.write_val_to_addr(dst, v, e.ty);
        }
        EvalVal::Addr(base)
    }

    fn lower_struct_into(
        &mut self,
        base: ValueId,
        ty: TypeId,
        fields: &[(u64, HirExpr)],
        autofill_zero: bool,
    ) {
        let sz = self.elem_size_of(ty) as i64;
        let al = self.ts().align_of(ty).max(1) as u32;
        if autofill_zero && sz > 0 {
            self.b.mzero(base, sz, al);
        }
        let is_packed = matches!(
            self.ts().get(self.ts().dealias(ty)).kind,
            TyKind::Struct { packed: true, .. }
        );
        let field_align = u8::from(is_packed);
        for (off, e) in fields {
            let v = self.lower_expr(e);
            if !self.b.is_block_open() {
                return;
            }
            let dst = self.offset_ptr(base, *off as i64);
            self.write_val_to_addr_aligned(dst, v, e.ty, field_align);
        }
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
        self.lower_struct_into(base, ty, fields, autofill_zero);
        if !self.b.is_block_open() {
            return EvalVal::Void;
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
        let v = self.lower_expr(obj);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let base = if auto_deref {
            self.as_scalar(v)
        } else {
            self.materialize_addr(v, obj.ty)
        };
        if abi::is_zero_sized(self.ts(), ty) {
            return EvalVal::Void;
        }
        let addr = self.offset_ptr(base, offset as i64);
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
        let hdr_align = u8::from(obj.is_packed());
        let (data_ptr, len_opt) = match self.ts().get(obj_d).kind {
            TyKind::Slice(_) => {
                let saddr = self.lower_lvalue(obj);
                if !self.b.is_block_open() {
                    return self.b.imm(0);
                }
                let (ptr, len) = self.load_slice_ptr_len(saddr, hdr_align);
                (ptr, Some(len))
            }
            TyKind::Array { kind, .. } => {
                let base = self.lower_lvalue(obj);
                if !self.b.is_block_open() {
                    return self.b.imm(0);
                }
                let l = match kind {
                    ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => Some(self.b.imm(n as i64)),
                    ArrayKind::Unbounded => None,
                };
                (base, l)
            }
            _ => {
                let base = self.lower_lvalue(obj);
                if !self.b.is_block_open() {
                    return self.b.imm(0);
                }
                (base, None)
            }
        };
        let idx_v = self.lower_expr(index);
        if !self.b.is_block_open() {
            return data_ptr;
        }
        let idx = self.as_scalar(idx_v);
        if bounds_checked && let Some(len) = len_opt {
            let ok = self.b.binop(SsaBinOp::Ult, idx, len);
            self.emit_assert_cond_fixed(loc, ok, FixedAbort::Oob);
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
        let hdr_align = u8::from(obj.is_packed());
        let elem_ty = self.slice_elem_of(slice_ty);
        let esz = self.elem_size_of(elem_ty);
        let (base_ptr, cur_len, cur_cap) = match self.ts().get(obj_d).kind {
            TyKind::Slice(_) => {
                let saddr = self.lower_lvalue(obj);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let (p, l) = self.load_slice_ptr_len(saddr, hdr_align);
                let psz = self.ptr_size();
                let ca = self.b.binop_imm(SsaBinOp::Add, saddr, 2 * psz);
                let c = self.b.load_at(ca, self.ptr_load_kind(), false, hdr_align);
                (p, Some(l), Some(c))
            }
            TyKind::Array { kind, .. } => {
                let p = self.lower_lvalue(obj);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                match kind {
                    ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => {
                        let nv = self.b.imm(n as i64);
                        (p, Some(nv), Some(nv))
                    }
                    ArrayKind::Unbounded => (p, None, None),
                }
            }
            _ => {
                let p = self.lower_lvalue(obj);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                (p, None, None)
            }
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

        let ok1 = self.b.binop(SsaBinOp::Ule, s_val, e_val);
        let cond = if bounds_checked && let Some(cl) = cur_len {
            let ok2 = self.b.binop(SsaBinOp::Ule, e_val, cl);
            self.b.binop(SsaBinOp::And, ok1, ok2)
        } else {
            ok1
        };
        self.emit_assert_cond_fixed(loc, cond, FixedAbort::Oob);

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

        let psz = self.ptr_size();
        let slot = self.b.alloc_synthetic_struct(3 * psz, psz);
        let dst = self.b.local_addr(slot);
        self.write_slice_header(dst, new_ptr, new_len, new_cap);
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
            let copy = !lhs.is_new_object() && !rhs.cannot_modify();
            let (lv, _) = self.copy_if(copy, lv, lhs.ty);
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
        EvalVal::Scalar(self.emit_scalar_binop(op_ty, ty, op, ls, rs))
    }

    pub(crate) fn emit_scalar_binop(
        &mut self,
        op_ty: TypeId,
        res_ty: TypeId,
        op: BinOp,
        ls: ValueId,
        rs: ValueId,
    ) -> ValueId {
        if op == BinOp::Lxor {
            return self.b.binop(SsaBinOp::Ne, ls, rs);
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
                _ => {
                    self.binop_error(op, op_ty);
                    SsaBinOp::Fadd
                }
            };
            let r = self.b.binop(fop, ls, rs);
            return if abi::is_f32(self.ts(), res_ty) {
                self.b.mark_f32(r)
            } else {
                r
            };
        }
        let signed = self.ts().is_signed(op_ty);
        let is_cmp = matches!(
            op,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        );
        let r = match op {
            BinOp::Shl | BinOp::Shr => return self.emit_shift(op_ty, op_ty, op, ls, rs),
            _ => {
                let sop = match op {
                    BinOp::Add => SsaBinOp::Add,
                    BinOp::Sub => SsaBinOp::Sub,
                    BinOp::Mul => SsaBinOp::Mul,
                    BinOp::Div if signed => SsaBinOp::Div,
                    BinOp::Div => SsaBinOp::Divu,
                    BinOp::Mod if signed => SsaBinOp::Mod,
                    BinOp::Mod => SsaBinOp::Modu,
                    BinOp::Band => SsaBinOp::And,
                    BinOp::Bor => SsaBinOp::Or,
                    BinOp::Bxor => SsaBinOp::Xor,
                    BinOp::Eq => SsaBinOp::Eq,
                    BinOp::Ne => SsaBinOp::Ne,
                    BinOp::Lt if signed => SsaBinOp::Lt,
                    BinOp::Lt => SsaBinOp::Ult,
                    BinOp::Le if signed => SsaBinOp::Le,
                    BinOp::Le => SsaBinOp::Ule,
                    BinOp::Gt if signed => SsaBinOp::Gt,
                    BinOp::Gt => SsaBinOp::Ugt,
                    BinOp::Ge if signed => SsaBinOp::Ge,
                    BinOp::Ge => SsaBinOp::Uge,
                    _ => {
                        self.binop_error(op, op_ty);
                        SsaBinOp::Add
                    }
                };
                self.b.binop(sop, ls, rs)
            }
        };
        if is_cmp {
            r
        } else {
            self.normalize_scalar(r, res_ty)
        }
    }

    /// With `copy`, a copy of the aggregate `v` designates, taken now: a later
    /// operand may modify the object, and the operand's value is the one it held
    /// when evaluated (6.7.23.6, 6.7.41.11). A caller passing the snapshot by
    /// address owns its slot until the call returns.
    fn copy_if(&mut self, copy: bool, v: EvalVal, ty: TypeId) -> (EvalVal, Option<i64>) {
        let EvalVal::Addr(src) = v else {
            return (v, None);
        };
        let size = self.ts().size_of(ty);
        if !copy || size == 0 || size == SIZE_UNDEFINED {
            return (v, None);
        }
        let align = self.ts().align_of(ty).max(1) as u32;
        let slot = self.b.alloc_synthetic_struct(size as i64, i64::from(align));
        let dst = self.b.local_addr(slot);
        self.b.mcpy(dst, src, size as i64, align);
        (EvalVal::Addr(dst), Some(slot))
    }

    /// `ls << rs` or `ls >> rs` for `ls` of type `ty` and `rs` of type `amt_ty`,
    /// by the rule constant evaluation applies: the amount is masked by
    /// `shift_mask`, and a negative signed amount shifts the other way.
    pub(crate) fn emit_shift(
        &mut self,
        ty: TypeId,
        amt_ty: TypeId,
        op: BinOp,
        ls: ValueId,
        rs: ValueId,
    ) -> ValueId {
        let mask = i64::from(self.ts().shift_mask(ty));
        let right = if self.ts().is_signed(ty) {
            SsaBinOp::Shr
        } else {
            SsaBinOp::Shru
        };
        let (fwd, rev) = if op == BinOp::Shl {
            (SsaBinOp::Shl, right)
        } else {
            (right, SsaBinOp::Shl)
        };
        let r = if !self.ts().is_signed(amt_ty) || self.b.peek_imm(rs).is_some_and(|k| k >= 0) {
            let sh = self.b.binop_imm(SsaBinOp::And, rs, mask);
            self.b.binop(fwd, ls, sh)
        } else {
            // `neg` is all ones for a negative amount; `rs ^ neg - neg` is |rs|.
            let neg = self.b.binop_imm(SsaBinOp::Shr, rs, 63);
            let flip = self.b.binop(SsaBinOp::Xor, rs, neg);
            let abs = self.b.binop(SsaBinOp::Sub, flip, neg);
            let sh = self.b.binop_imm(SsaBinOp::And, abs, mask);
            let f = self.b.binop(fwd, ls, sh);
            let r = self.b.binop(rev, ls, sh);
            let keep = self.b.binop_imm(SsaBinOp::Xor, neg, -1);
            let f = self.b.binop(SsaBinOp::And, f, keep);
            let r = self.b.binop(SsaBinOp::And, r, neg);
            self.b.binop(SsaBinOp::Or, f, r)
        };
        self.normalize_scalar(r, ty)
    }

    fn lower_cast(
        &mut self,
        loc: Loc,
        kind: CastKind,
        value: &HirExpr,
        target: TypeId,
        tag: Option<&TagPath>,
        conv: Option<&TagConv>,
    ) -> EvalVal {
        match kind {
            CastKind::Test => {
                let res = self.lower_type_test(value, target, tag);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                EvalVal::Scalar(res)
            }
            CastKind::Assert => self.lower_type_assert(loc, value, target, tag),
            CastKind::Cast => self.lower_value_cast(value, target, conv),
        }
    }

    pub(crate) fn emit_ptr_tagged_test(
        &mut self,
        ptr: ValueId,
        nullable: bool,
        referent: TypeId,
        target: TypeId,
        tag: Option<&TagPath>,
    ) -> ValueId {
        let z = self.b.imm(0);
        if self.ts().dealias(target) == TypeId::NULL {
            return self.b.binop(SsaBinOp::Eq, ptr, z);
        }
        let want = self.ts().pointer_case_referent(target);
        let same_ref = self.ts().dealias(want) == self.ts().dealias(referent);
        if !nullable {
            return if same_ref {
                self.b.imm(1)
            } else {
                self.emit_recorded_test(ptr, tag)
            };
        }
        let nn = self.b.binop(SsaBinOp::Ne, ptr, z);
        if same_ref {
            return nn;
        }
        let ok_slot = self.b.alloc_synthetic_local();
        self.b.store_local(ok_slot, z, StoreKind::I64);
        let nn_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(nn, done_bb, nn_bb);
        self.b.switch_to(nn_bb);
        let m = self.emit_recorded_test(ptr, tag);
        self.b.store_local(ok_slot, m, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(ok_slot, LoadKind::I64)
    }

    pub(crate) fn emit_ptr_tagged_extract(
        &mut self,
        ptr: ValueId,
        referent: TypeId,
        target: TypeId,
        tag: Option<&TagPath>,
    ) -> EvalVal {
        if abi::is_zero_sized(self.ts(), target) {
            return EvalVal::Void;
        }
        if self.ts().dealias(target) == TypeId::NULL {
            return EvalVal::Scalar(self.b.imm(0));
        }
        let want = self.ts().pointer_case_referent(target);
        if self.ts().dealias(want) == self.ts().dealias(referent) {
            return EvalVal::Scalar(ptr);
        }
        let Some(tag) = tag else {
            self.internal_error("pointer case without its recorded member");
            return EvalVal::Void;
        };
        EvalVal::Scalar(self.tagged_member_ptr(ptr, tag))
    }

    pub(crate) fn lower_type_test(
        &mut self,
        value: &HirExpr,
        target: TypeId,
        tag: Option<&TagPath>,
    ) -> ValueId {
        let from_d = self.ts().dealias(value.ty);
        match self.ts().get(from_d).kind.clone() {
            TyKind::Pointer { nullable, referent }
                if matches!(
                    self.ts().get(self.ts().dealias(referent)).kind,
                    TyKind::Tagged(_)
                ) =>
            {
                let v = self.lower_expr(value);
                if !self.b.is_block_open() {
                    return self.b.imm(0);
                }
                let ptr = self.as_scalar(v);
                self.emit_ptr_tagged_test(ptr, nullable, referent, target, tag)
            }
            TyKind::Pointer { nullable: true, .. } => {
                let v = self.lower_expr(value);
                if !self.b.is_block_open() {
                    return self.b.imm(0);
                }
                let p = self.as_scalar(v);
                let z = self.b.imm(0);
                if self.ts().dealias(target) == TypeId::NULL {
                    self.b.binop(SsaBinOp::Eq, p, z)
                } else {
                    self.b.binop(SsaBinOp::Ne, p, z)
                }
            }
            TyKind::Tagged(_) => {
                let v = self.lower_expr(value);
                if !self.b.is_block_open() {
                    return self.b.imm(0);
                }
                let addr = self.materialize_addr(v, value.ty);
                self.emit_recorded_test(addr, tag)
            }
            _ => {
                let (f, t) = (
                    self.ts().format_type(value.ty),
                    self.ts().format_type(target),
                );
                self.internal_error(format!("type test of '{f}' for '{t}'"));
                self.b.imm(0)
            }
        }
    }

    /// Whether the tagged value at `addr` holds what `path` reaches.
    pub(crate) fn emit_tag_matches(&mut self, addr: ValueId, path: &TagPath) -> ValueId {
        let matched = match path {
            TagPath::Any(paths) => return self.emit_tag_in(addr, paths),
            TagPath::Member(m) => {
                let tag_val = self.b.load(addr, LoadKind::U32);
                let hv = self.b.imm(self.ts().hash_of(*m) as i64);
                return self.b.binop(SsaBinOp::Eq, tag_val, hv);
            }
            TagPath::Within(m, inner) => (*m, inner),
        };
        let tag_val = self.b.load(addr, LoadKind::U32);
        let hv = self.b.imm(self.ts().hash_of(matched.0) as i64);
        let outer_ok = self.b.binop(SsaBinOp::Eq, tag_val, hv);
        let ok_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(ok_slot, z, StoreKind::I64);
        let inner_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(outer_ok, done_bb, inner_bb);
        self.b.switch_to(inner_bb);
        let poff = self.ts().tagged_payload_offset(matched.0) as i64;
        let inner_addr = self.b.binop_imm(SsaBinOp::Add, addr, poff);
        let inner_ok = self.emit_tag_matches(inner_addr, matched.1);
        self.b.store_local(ok_slot, inner_ok, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(ok_slot, LoadKind::I64)
    }

    /// `emit_tag_matches` along the path the checker recorded.
    pub(crate) fn emit_recorded_test(&mut self, addr: ValueId, path: Option<&TagPath>) -> ValueId {
        match path {
            Some(p) => self.emit_tag_matches(addr, p),
            None => {
                self.internal_error("type test without its recorded member");
                self.b.imm(0)
            }
        }
    }

    /// Whether the value at `addr` holds a member `paths` reach.
    fn emit_tag_in(&mut self, addr: ValueId, paths: &[CaseMember]) -> ValueId {
        let ok_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(ok_slot, z, StoreKind::I64);
        let done_bb = self.b.new_block();
        self.for_each_case_member(addr, paths, done_bb, &mut |this, _, _| {
            let one = this.b.imm(1);
            this.b.store_local(ok_slot, one, StoreKind::I64);
        });
        self.b.switch_to(done_bb);
        self.b.load_local(ok_slot, LoadKind::I64)
    }

    /// Branches on the tags down to a member `paths` reach, runs `hit` with the
    /// address of the tagged value holding it and the member, and ends at `done_bb`.
    fn for_each_case_member(
        &mut self,
        addr: ValueId,
        paths: &[CaseMember],
        done_bb: u32,
        hit: &mut dyn FnMut(&mut Self, ValueId, TypeId),
    ) {
        let tag = self.b.load(addr, LoadKind::U32);
        for p in paths {
            let (m, inner) = match p {
                CaseMember::Is(m) => (*m, None),
                CaseMember::Holds(m, ps) => (*m, Some(ps)),
            };
            let hv = self.b.imm(self.ts().hash_of(m) as i64);
            let eq = self.b.binop(SsaBinOp::Eq, tag, hv);
            let (hit_bb, next_bb) = (self.b.new_block(), self.b.new_block());
            self.b.branch_nonzero(eq, hit_bb, next_bb);
            self.b.switch_to(hit_bb);
            match inner {
                None => {
                    hit(self, addr, m);
                    self.b.jmp(done_bb);
                }
                Some(ps) => {
                    let poff = self.ts().tagged_payload_offset(m) as i64;
                    let inner = self.b.binop_imm(SsaBinOp::Add, addr, poff);
                    self.for_each_case_member(inner, ps, done_bb, hit);
                }
            }
            self.b.switch_to(next_bb);
        }
        self.b.jmp(done_bb);
    }

    fn lower_type_assert(
        &mut self,
        loc: Loc,
        value: &HirExpr,
        target: TypeId,
        tag: Option<&TagPath>,
    ) -> EvalVal {
        let from_d = self.ts().dealias(value.ty);
        match self.ts().get(from_d).kind.clone() {
            TyKind::Pointer { nullable, referent }
                if matches!(
                    self.ts().get(self.ts().dealias(referent)).kind,
                    TyKind::Tagged(_)
                ) =>
            {
                let v = self.lower_expr(value);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let ptr = self.as_scalar(v);
                let ok = self.emit_ptr_tagged_test(ptr, nullable, referent, target, tag);
                self.emit_assert_cond_fixed(loc, ok, FixedAbort::TypeAssertion);
                self.emit_ptr_tagged_extract(ptr, referent, target, tag)
            }
            TyKind::Pointer { nullable: true, .. } => {
                let v = self.lower_expr(value);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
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
            TyKind::Tagged(_) => {
                let v = self.lower_expr(value);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let addr = self.materialize_addr(v, value.ty);
                let ok = self.emit_recorded_test(addr, tag);
                self.emit_assert_cond_fixed(loc, ok, FixedAbort::TypeAssertion);
                self.extract_recorded(addr, target, tag)
            }
            _ => self.lower_expr(value),
        }
    }

    /// The address of what `path` reaches in the tagged value at `addr`.
    pub(crate) fn tagged_member_ptr(&mut self, addr: ValueId, path: &TagPath) -> ValueId {
        let (m, inner) = match path {
            TagPath::Member(m) => (*m, None),
            TagPath::Within(m, inner) => (*m, Some(inner)),
            TagPath::Any(_) => return addr,
        };
        let poff = self.ts().tagged_payload_offset(m) as i64;
        let paddr = self.b.binop_imm(SsaBinOp::Add, addr, poff);
        match inner {
            Some(inner) => self.tagged_member_ptr(paddr, inner),
            None => paddr,
        }
    }

    /// The value of type `target` that `path` reaches in the tagged value at `addr`.
    pub(crate) fn extract_tagged_value(
        &mut self,
        addr: ValueId,
        target: TypeId,
        path: &TagPath,
    ) -> EvalVal {
        if abi::is_zero_sized(self.ts(), target) {
            return EvalVal::Void;
        }
        let (matched, inner) = match path {
            TagPath::Any(paths) => {
                // A member's payload offset is the same in every tagged union.
                let (dsz, dal) = (self.ts().size_of(target), self.ts().align_of(target).max(1));
                let slot = self.b.alloc_synthetic_struct(dsz as i64, dal as i64);
                let dst = self.b.local_addr(slot);
                let done_bb = self.b.new_block();
                self.for_each_case_member(addr, paths, done_bb, &mut |this, at, m| {
                    let tag = this.b.load(at, LoadKind::U32);
                    this.b.store(dst, tag, StoreKind::I32);
                    let msz = this.ts().size_of(m) as i64;
                    if msz > 0 {
                        let poff = this.ts().tagged_payload_offset(m) as i64;
                        let sp = this.b.binop_imm(SsaBinOp::Add, at, poff);
                        let dp = this.b.binop_imm(SsaBinOp::Add, dst, poff);
                        let mal = this.ts().align_of(m).max(1) as u32;
                        this.b.mcpy(dp, sp, msz, mal);
                    }
                });
                self.b.switch_to(done_bb);
                return EvalVal::Addr(dst);
            }
            TagPath::Member(m) => (*m, None),
            TagPath::Within(m, inner) => (*m, Some(inner)),
        };
        let poff = self.ts().tagged_payload_offset(matched);
        let paddr = self.b.binop_imm(SsaBinOp::Add, addr, poff as i64);
        if let Some(inner) = inner {
            return self.extract_tagged_value(paddr, target, inner);
        }
        let v = self.read_val_from_addr(paddr, matched);
        self.convert_eval_val(v, matched, target)
    }

    /// `extract_tagged_value` along the path the checker recorded for a sized target.
    pub(crate) fn extract_recorded(
        &mut self,
        addr: ValueId,
        target: TypeId,
        path: Option<&TagPath>,
    ) -> EvalVal {
        match path {
            Some(p) => self.extract_tagged_value(addr, target, p),
            None if abi::is_zero_sized(self.ts(), target) => EvalVal::Void,
            None => {
                self.internal_error("extraction without its recorded member");
                EvalVal::Void
            }
        }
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

    /// Convert an already-evaluated value `val` of type `from_ty` to `target`
    /// (covering array/slice, float/int, pointer/null, and tagged coercions).
    pub(crate) fn convert_eval_val(
        &mut self,
        val: EvalVal,
        from_ty: TypeId,
        target: TypeId,
    ) -> EvalVal {
        let from_d = self.ts().dealias(from_ty);
        let to_d = self.ts().dealias(target);
        if from_d == to_d {
            return val;
        }
        if abi::is_zero_sized(self.ts(), target) {
            return EvalVal::Void;
        }
        if matches!(self.ts().get(from_d).kind, TyKind::Tagged(_)) {
            self.internal_error("conversion out of a tagged union without its recorded member");
            return EvalVal::Void;
        }
        if matches!(self.ts().get(to_d).kind, TyKind::Slice(_)) {
            match self.ts().get(from_d).kind {
                TyKind::Array {
                    kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                    ..
                } => {
                    let base = self.materialize_addr(val, from_ty);
                    let psz = self.ptr_size();
                    let slot = self.b.alloc_synthetic_struct(3 * psz, psz);
                    let dst = self.b.local_addr(slot);
                    let nv = self.b.imm(n as i64);
                    self.write_slice_header(dst, base, nv, nv);
                    return EvalVal::Addr(dst);
                }
                TyKind::Pointer { referent, .. } => {
                    let arr_d = self.ts().dealias(referent);
                    let ptr = self.as_scalar(val);
                    let n = match self.ts().get(arr_d).kind {
                        TyKind::Array {
                            kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                            ..
                        } => n,
                        _ => 0,
                    };
                    let psz = self.ptr_size();
                    let slot = self.b.alloc_synthetic_struct(3 * psz, psz);
                    let dst = self.b.local_addr(slot);
                    let nv = self.b.imm(n as i64);
                    self.write_slice_header(dst, ptr, nv, nv);
                    return EvalVal::Addr(dst);
                }
                TyKind::Slice(_) => return val,
                _ => {}
            }
        }
        if matches!(self.ts().get(from_d).kind, TyKind::Slice(_))
            && matches!(self.ts().get(to_d).kind, TyKind::Pointer { .. })
        {
            let saddr = self.materialize_addr(val, from_ty);
            return EvalVal::Scalar(self.b.load(saddr, self.ptr_load_kind()));
        }
        if let TyKind::Array {
            elem: to_elem,
            kind: ArrayKind::Bounded(tn),
        } = self.ts().get(to_d).kind
            && let TyKind::Array {
                kind: from_kind @ (ArrayKind::Bounded(_) | ArrayKind::Expandable(_)),
                ..
            } = self.ts().get(from_d).kind
        {
            let src = self.materialize_addr(val, from_ty);
            let sz = self.ts().size_of(to_d) as i64;
            let al = self.ts().align_of(to_d).max(1) as u32;
            let slot = self.b.alloc_synthetic_struct(sz, i64::from(al));
            let dst = self.b.local_addr(slot);
            let esz = self.elem_size_of(to_elem);
            let (fn_, is_expand) = match from_kind {
                ArrayKind::Expandable(n) => (n, true),
                ArrayKind::Bounded(n) => (n, false),
                ArrayKind::Unbounded => (0, false),
            };
            let copy_bytes = (fn_.min(tn) * esz) as i64;
            if copy_bytes > 0 {
                self.b.mcpy(dst, src, copy_bytes, al);
            }
            if is_expand && tn > fn_ && fn_ > 0 && esz > 0 {
                let last_src = self.offset_ptr(src, ((fn_ - 1) * esz) as i64);
                self.emit_array_fill_loop(dst, last_src, fn_, tn, esz, al);
            }
            return EvalVal::Addr(dst);
        }
        if from_d == TypeId::NULL && matches!(self.ts().get(to_d).kind, TyKind::Pointer { .. }) {
            return EvalVal::Scalar(self.b.imm(0));
        }
        if abi::is_aggregate(self.ts(), to_d) {
            // A slice converts to a slice of another element type as is.
            if !matches!(
                (&self.ts().get(from_d).kind, &self.ts().get(to_d).kind),
                (TyKind::Slice(_), TyKind::Slice(_))
            ) {
                let (f, t) = (
                    self.ts().format_type(from_ty),
                    self.ts().format_type(target),
                );
                self.internal_error(format!("conversion of '{f}' to '{t}'"));
            }
            return val;
        }
        let s = self.as_scalar(val);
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
            // Defined for every operand (6.7.36.11), then wrapped to the type.
            let fk = if self.ts().is_signed(target) {
                FpCastKind::FpToIntSat
            } else {
                FpCastKind::UFpToIntSat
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
            return EvalVal::Scalar(self.normalize_scalar(s, target));
        }
        EvalVal::Scalar(self.normalize_scalar(s, target))
    }

    fn lower_value_cast(
        &mut self,
        value: &HirExpr,
        target: TypeId,
        conv: Option<&TagConv>,
    ) -> EvalVal {
        let from_ty = value.ty;
        let from_d = self.ts().dealias(from_ty);
        let to_d = self.ts().dealias(target);

        if from_d == to_d {
            return self.lower_expr(value);
        }

        if let Some(conv) = conv {
            return self.lower_tagged_cast(value, target, conv);
        }
        if self.ts().is_tagged(from_ty) || self.ts().is_tagged(target) {
            self.internal_error("tagged cast without its recorded conversion");
            return EvalVal::Void;
        }

        // Array lvalue -> Slice `[]T` preserves the lvalue's backing address.
        if matches!(self.ts().get(to_d).kind, TyKind::Slice(_))
            && let TyKind::Array {
                kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                ..
            } = self.ts().get(from_d).kind
        {
            let base = self.lower_lvalue(value);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let psz = self.ptr_size();
            let slot = self.b.alloc_synthetic_struct(3 * psz, psz);
            let dst = self.b.local_addr(slot);
            let nv = self.b.imm(n as i64);
            self.write_slice_header(dst, base, nv, nv);
            return EvalVal::Addr(dst);
        }

        let v = self.lower_expr(value);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        self.convert_eval_val(v, from_ty, target)
    }

    /// A cast into, out of, or between tagged unions, by the checker's conversion.
    fn lower_tagged_cast(&mut self, value: &HirExpr, target: TypeId, conv: &TagConv) -> EvalVal {
        let from_ty = value.ty;
        if let TagConv::Into(m) = conv
            && *m != from_ty
        {
            let (t, f) = (
                self.ts().format_type(target),
                self.ts().format_type(from_ty),
            );
            self.internal_error(format!("cast to '{t}' of '{f}', not one of its members"));
            return EvalVal::Void;
        }
        let v = self.lower_expr(value);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let m = match conv {
            TagConv::Into(m) => *m,
            TagConv::OutOf(_) if abi::is_zero_sized(self.ts(), target) => return EvalVal::Void,
            TagConv::OutOf(m) => {
                let addr = self.materialize_addr(v, from_ty);
                return self.extract_tagged_value(addr, target, &TagPath::Member(*m));
            }
            TagConv::Widen | TagConv::Narrow => {
                let addr = self.materialize_addr(v, from_ty);
                return self.copy_tagged_to_tagged(addr, from_ty, target);
            }
            TagConv::Remap(pairs) => {
                let addr = self.materialize_addr(v, from_ty);
                return self.remap_tagged(addr, target, pairs);
            }
        };
        let tsz = self.ts().size_of(target) as i64;
        let tal = self.ts().align_of(target).max(1) as u32;
        let slot = self.b.alloc_synthetic_struct(tsz, i64::from(tal));
        let dst = self.b.local_addr(slot);
        let tag_v = self.b.imm(self.ts().hash_of(m) as i64);
        self.b.store(dst, tag_v, StoreKind::I32);
        if !abi::is_zero_sized(self.ts(), m) {
            let poff = self.ts().tagged_payload_offset(m) as i64;
            let paddr = self.b.binop_imm(SsaBinOp::Add, dst, poff);
            self.write_val_to_addr(paddr, v, m);
        }
        EvalVal::Addr(dst)
    }

    /// Converts the tagged value at `addr` to `target` member by member through
    /// `pairs`; the last pair takes the tag no other pair tests.
    fn remap_tagged(
        &mut self,
        addr: ValueId,
        target: TypeId,
        pairs: &[(TypeId, TypeId)],
    ) -> EvalVal {
        let to_tagged = self.ts().is_tagged(target);
        let tsz = self.ts().size_of(target) as i64;
        let tal = self.ts().align_of(target).max(1) as i64;
        let slot = self.b.alloc_synthetic_struct(tsz, tal);
        let dst = self.b.local_addr(slot);
        let tag = self.b.load(addr, LoadKind::U32);
        let done_bb = self.b.new_block();
        for (i, &(s, t)) in pairs.iter().enumerate() {
            let mut next_bb = None;
            if i + 1 < pairs.len() {
                let sh = self.b.imm(self.ts().hash_of(s) as i64);
                let eq = self.b.binop(SsaBinOp::Eq, tag, sh);
                let (hit_bb, nb) = (self.b.new_block(), self.b.new_block());
                self.b.branch_zero(eq, nb, hit_bb);
                self.b.switch_to(hit_bb);
                next_bb = Some(nb);
            }
            let v = self.extract_tagged_value(addr, s, &TagPath::Member(s));
            let v = self.convert_eval_val(v, s, t);
            let at = if to_tagged {
                let th = self.b.imm(self.ts().hash_of(t) as i64);
                self.b.store(dst, th, StoreKind::I32);
                let poff = self.ts().tagged_payload_offset(t) as i64;
                self.b.binop_imm(SsaBinOp::Add, dst, poff)
            } else {
                dst
            };
            if !abi::is_zero_sized(self.ts(), t) {
                self.write_val_to_addr(at, v, t);
            }
            self.b.jmp(done_bb);
            if let Some(nb) = next_bb {
                self.b.switch_to(nb);
            }
        }
        self.b.switch_to(done_bb);
        if to_tagged {
            EvalVal::Addr(dst)
        } else {
            self.read_val_from_addr(dst, target)
        }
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

        enum Callee {
            Direct(usize),
            Indirect(ValueId),
        }
        let target = match callee.kind {
            HirExprKind::FuncRef(sym) => Callee::Direct(self.db.funcs[&sym].ent_pc),
            _ => {
                let cv = self.lower_expr(callee);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                Callee::Indirect(self.as_scalar(cv))
            }
        };

        // Evaluate all arguments left-to-right (even zero-sized ones for side effects).
        let mut eval_args = Vec::with_capacity(args.len());
        let n_fixed_hir = sig.params.len();
        for (i, a) in args.iter().enumerate() {
            let v = self.lower_expr(a);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let later_may_modify = args[i + 1..].iter().any(|l| !l.cannot_modify());
            let (v, copied) = self.copy_if(later_may_modify && !a.is_new_object(), v, a.ty);
            let is_var_tail = is_c_var && i >= n_fixed_hir;
            eval_args.push((v, a.ty, is_var_tail, copied));
        }

        let mut call_vals: Vec<ValueId> = Vec::new();
        let mut by_ref_copies = Vec::new();
        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        let mut fp_mask = FpMask::EMPTY;
        let mut widths = ArgWidths::default();
        let mut extra_widths: Vec<u8> = Vec::new();
        let mut record_width = |pos: usize, w: u32| {
            if pos < 64 {
                widths.set(pos, w);
            } else {
                let idx = pos - 64;
                if extra_widths.len() <= idx {
                    extra_widths.resize(idx + 1, 8);
                }
                extra_widths[idx] = w as u8;
            }
        };
        let ptr_w = self.target.ptr_width_bytes() as u32;
        let mut fixed_abi_count: usize = 0;

        // Reserve out-pointer slot if ReturnAbi::AggOutPtr.
        let out_slot = if let ReturnAbi::AggOutPtr { size, align } = &ret_abi {
            let slot = self.b.alloc_synthetic_struct(*size, i64::from(*align));
            call_vals.push(self.b.local_addr(slot));
            arg_aggs.push(None);
            record_width(0, ptr_w);
            fixed_abi_count += 1;
            Some(slot)
        } else {
            None
        };

        let abi_row = self.target.abi_row(CallConv::Target);
        // Under the Windows ARM64 variadic convention every argument is
        // classified as a variadic one: a composite over 16 bytes passes by
        // reference. `fp_mask` states the argument types; the call's
        // placement puts them in the integer bank.
        let win_arm64_var = is_c_var && abi_row.abi().win_arm64_variadic();

        for (ev, aty, is_var_tail, copied) in eval_args {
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
                        fp_mask.set(pos);
                        record_width(pos, 8);
                    } else {
                        if is_fp {
                            fp_mask.set(pos);
                        }
                        record_width(pos, u32::from(width));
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
                    let (slot, addr) = if let Some(slot) = copied {
                        (slot, src)
                    } else {
                        let tmp = self.b.alloc_synthetic_struct(size, i64::from(align));
                        let dst = self.b.local_addr(tmp);
                        if size > 0 {
                            self.b.mcpy(dst, src, size, align);
                        }
                        (tmp, dst)
                    };
                    by_ref_copies.push(slot);
                    record_width(pos, ptr_w);
                    call_vals.push(addr);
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

        let call = match target {
            Callee::Direct(pc) => {
                let c = self.b.call(
                    pc,
                    call_vals,
                    fixed_args,
                    fp_return,
                    fp_mask,
                    CallConv::Target,
                );
                if is_c_var {
                    self.b.set_call_variadic(c, fixed_args);
                }
                c
            }
            Callee::Indirect(target) => self.b.call_indirect(
                target,
                call_vals,
                is_c_var,
                fixed_args,
                fp_return,
                fp_mask,
                CallConv::Target,
            ),
        };

        self.b.set_call_arg_widths(call, widths);
        if !extra_widths.is_empty() {
            self.b.set_call_extra_arg_widths(call, extra_widths);
        }
        if arg_aggs.iter().any(Option::is_some) {
            self.b.set_call_arg_aggs(call, arg_aggs);
        }
        // These addresses escape only for this call. End just the caller's
        // by-value copies, never the source objects or the result slot.
        for slot in by_ref_copies {
            self.b.lifetime_end(slot);
        }
        if let Some(slot) = out_slot {
            // set_call_out_slot defaults the call to void. Record the
            // target's actual return register type after setting the slot.
            self.b.set_call_out_slot(call, slot);
            self.b
                .set_call_ret_type_tag(call, Some(abi::out_ptr_return_tag(self.target)));
            return EvalVal::Addr(self.b.local_addr(slot));
        }
        if ret_temp.is_none() {
            let ret_tag = match &ret_abi {
                ReturnAbi::Scalar { .. } => abi::hare_c_type_tag(self.ts(), ret_ty),
                _ => crate::badc_codegen::types::void_ty(),
            };
            self.b.set_call_ret_type_tag(call, Some(ret_tag));
        }
        if self.ts().dealias(ret_ty) == TypeId::NEVER {
            self.b.unreachable();
            return EvalVal::Void;
        }
        if let Some((ridx, slot)) = ret_temp {
            self.b.set_call_ret_agg(call, ridx, slot);
            return EvalVal::Addr(self.b.local_addr(slot));
        }
        match ret_abi {
            ReturnAbi::Void => EvalVal::Void,
            ReturnAbi::Scalar { is_f32: true, .. } => EvalVal::Scalar(self.b.mark_f32(call)),
            ReturnAbi::Scalar { .. } => EvalVal::Scalar(self.normalize_scalar(call, ret_ty)),
            _ => {
                let t = self.ts().format_type(ret_ty);
                self.internal_error(format!("call result of '{t}' without its slot"));
                EvalVal::Void
            }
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
                let ptr_ty = self.ok_member_of_tagged(res_ty);
                if obj_sz == 0 {
                    let _ = self.lower_expr(init);
                    if !self.b.is_block_open() {
                        return EvalVal::Void;
                    }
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
                let elem_ty = self.slice_elem_of(slice_ty);
                let esz = self.elem_size_of(elem_ty);
                let sv = self.lower_expr(init);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let saddr = self.materialize_addr(sv, init.ty);
                let (src_ptr, slen) = self.load_slice_ptr_len(saddr, 0);
                let max_size = if self.ts().ptr_size() == 4 {
                    u64::from(u32::MAX)
                } else {
                    u64::MAX
                };
                let overflow = (esz > 1).then(|| {
                    let max_cnt = self.b.imm((max_size / esz) as i64);
                    self.b.binop(SsaBinOp::Ugt, slen, max_cnt)
                });
                let bytes = self.b.binop_imm(SsaBinOp::Mul, slen, esz as i64);
                self.alloc_slice_finish(
                    res_addr,
                    slice_ty,
                    SliceAllocSpec {
                        alloc_bytes: bytes,
                        len: slen,
                        cap: slen,
                        overflow,
                        copy: Some((src_ptr, bytes)),
                    },
                )
            }
            AllocKind::Cap => {
                let slice_ty = self.ok_member_of_tagged(res_ty);
                let elem_ty = self.slice_elem_of(slice_ty);
                let esz = self.elem_size_of(elem_ty);
                let iv = self.lower_expr(init);
                if !self.b.is_block_open() {
                    return EvalVal::Void;
                }
                let Some(cap_expr) = cap else {
                    self.internal_error("alloc with a capacity has none");
                    return EvalVal::Void;
                };
                let cap_v = self.lower_expr(cap_expr);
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
                        self.load_slice_ptr_len(a, 0)
                    }
                    _ => {
                        let t = self.ts().format_type(init.ty);
                        self.internal_error(format!("alloc with a capacity from '{t}'"));
                        (self.b.imm(0), self.b.imm(0))
                    }
                };
                let ok_cap = self.b.binop(SsaBinOp::Uge, cap_s, init_len);
                self.emit_assert_cond_fixed(loc, ok_cap, FixedAbort::CapTooSmall);

                let max_size = if self.ts().ptr_size() == 4 {
                    u64::from(u32::MAX)
                } else {
                    u64::MAX
                };
                let overflow = (esz > 1).then(|| {
                    let max_cnt = self.b.imm((max_size / esz) as i64);
                    self.b.binop(SsaBinOp::Ugt, cap_s, max_cnt)
                });
                let alloc_bytes = self.b.binop_imm(SsaBinOp::Mul, cap_s, esz as i64);
                let copy_bytes = self.b.binop_imm(SsaBinOp::Mul, init_len, esz as i64);
                let final_len = if expand_len { cap_s } else { init_len };
                let out = self.alloc_slice_finish(
                    res_addr,
                    slice_ty,
                    SliceAllocSpec {
                        alloc_bytes,
                        len: final_len,
                        cap: cap_s,
                        overflow,
                        copy: Some((init_ptr, copy_bytes)),
                    },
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
                    let dst_base = self.b.load(sl_addr, self.ptr_load_kind());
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
        spec: SliceAllocSpec,
    ) -> EvalVal {
        let zero_bb = self.b.new_block();
        let alloc_bb = self.b.new_block();
        let ok_bb = self.b.new_block();
        let fail_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        let ptr_slot = self.b.alloc_synthetic_local();
        if let Some(ovf) = spec.overflow {
            let check_zero_bb = self.b.new_block();
            self.b.branch_nonzero(ovf, fail_bb, check_zero_bb);
            self.b.switch_to(check_zero_bb);
        }
        let z = self.b.imm(0);
        let is_zero = self.b.binop(SsaBinOp::Eq, spec.alloc_bytes, z);
        self.b.branch_nonzero(is_zero, zero_bb, alloc_bb);

        self.b.switch_to(zero_bb);
        let null_v = self.b.imm(0);
        self.b.store_local(ptr_slot, null_v, StoreKind::I64);
        self.b.jmp(ok_bb);

        self.b.switch_to(alloc_bb);
        let ptr = self.emit_rt_malloc(spec.alloc_bytes);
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
        if let Some((src, cbytes)) = spec.copy {
            self.emit_nonzero_memop(final_ptr, src, cbytes, false);
        }
        let ok_tag = self.b.imm(self.ts().hash_of(slice_ty) as i64);
        self.b.store(res_addr, ok_tag, StoreKind::I32);
        let poff = self.ts().tagged_payload_offset(slice_ty) as i64;
        let sl = self.b.binop_imm(SsaBinOp::Add, res_addr, poff);
        self.write_slice_header(sl, final_ptr, spec.len, spec.cap);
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
                self.b.load(a, self.ptr_load_kind())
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

    fn emit_free_alias_tmp(&mut self, alias_tmp_slot: Option<i64>) {
        let Some(slot) = alias_tmp_slot else {
            return;
        };
        let tmp = self.b.load_local(slot, LoadKind::I64);
        let z = self.b.imm(0);
        let nz = self.b.binop(SsaBinOp::Ne, tmp, z);
        let free_bb = self.b.new_block();
        let after_bb = self.b.new_block();
        self.b.branch_zero(nz, after_bb, free_bb);
        self.b.switch_to(free_bb);
        self.emit_rt_free(tmp);
        self.b.jmp(after_bb);
        self.b.switch_to(after_bb);
    }

    fn lower_append_insert(&mut self, args: AppendArgs<'_>) -> EvalVal {
        let is_insert = args.index.is_some();
        let hdr_packed = args.object.is_packed();
        let hdr_align = u8::from(hdr_packed);
        let raw_slice_addr = self.lower_lvalue(args.object);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let elem_ty = self.slice_elem_of(args.object.ty);
        let esz = self.elem_size_of(elem_ty);
        let psz = self.ptr_size();
        let ptr_lk = self.ptr_load_kind();
        let ptr_sk = self.ptr_store_kind();
        let ins_idx_opt = if let Some(ix) = args.index {
            let cur_len_addr = self.b.binop_imm(SsaBinOp::Add, raw_slice_addr, psz);
            let cur_len = self.b.load_at(cur_len_addr, ptr_lk, false, hdr_align);
            let iv = self.lower_expr(ix);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let idx = self.as_scalar(iv);
            let ok = self.b.binop(SsaBinOp::Ule, idx, cur_len);
            self.emit_assert_cond_fixed(args.loc, ok, FixedAbort::Oob);
            Some(idx)
        } else {
            None
        };

        let val_ev = self.lower_expr(args.value);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let (add_count, src_info) = if args.is_multi {
            let sa = self.materialize_addr(val_ev, args.value.ty);
            let (sp, sl) = self.load_slice_ptr_len(sa, 0);
            (sl, AppendSrc::Slice(sp))
        } else if let Some(len_e) = args.length {
            let lv = self.lower_expr(len_e);
            if !self.b.is_block_open() {
                return EvalVal::Void;
            }
            let count = self.as_scalar(lv);
            let sa = self.materialize_addr(val_ev, args.value.ty);
            let init_n = match self.ts().get(self.ts().dealias(args.value.ty)).kind {
                TyKind::Array {
                    kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                    ..
                } => n,
                _ => 1,
            };
            (count, AppendSrc::Expand { base: sa, init_n })
        } else {
            // Stage aggregate single-element sources so realloc or tail memmove cannot alias them.
            let staged = if let EvalVal::Addr(a) = val_ev
                && esz > 0
            {
                let eal = self.ts().align_of(elem_ty).max(1) as u32;
                let tmp = self.b.alloc_synthetic_struct(esz as i64, i64::from(eal));
                let dst = self.b.local_addr(tmp);
                self.b.mcpy(dst, a, esz as i64, eal);
                EvalVal::Addr(dst)
            } else {
                val_ev
            };
            (self.b.imm(1), AppendSrc::Single(staged))
        };

        // Stage a packed slice header through an aligned stack temporary, so
        // rt.ensure sees aligned storage.
        let hdr_bytes = 3 * psz;
        let slice_addr = if hdr_packed {
            let hdr_tmp = self.b.alloc_synthetic_struct(hdr_bytes, psz);
            let aligned = self.b.local_addr(hdr_tmp);
            self.b.mcpy(aligned, raw_slice_addr, hdr_bytes, 1);
            aligned
        } else {
            raw_slice_addr
        };
        let len_addr = self.b.binop_imm(SsaBinOp::Add, slice_addr, psz);
        let cap_addr = self.b.binop_imm(SsaBinOp::Add, slice_addr, 2 * psz);
        let (old_data, old_len) = self.load_slice_ptr_len(slice_addr, 0);
        let old_cap = self.b.load(cap_addr, ptr_lk);
        let ins_idx = match ins_idx_opt {
            Some(idx) => {
                let ok = self.b.binop(SsaBinOp::Ule, idx, old_len);
                self.emit_assert_cond_fixed(args.loc, ok, FixedAbort::Oob);
                idx
            }
            None => old_len,
        };

        let raw_new_len = self.b.binop(SsaBinOp::Add, old_len, add_count);
        let new_len = self.normalize_scalar(raw_new_len, TypeId::SIZE);
        let wrap = self.b.binop(SsaBinOp::Ult, new_len, old_len);
        let max_size = if psz == 4 {
            u64::from(u32::MAX)
        } else {
            u64::MAX
        };
        let overflow = if esz > 1 {
            let max_len = self.b.imm((max_size / esz) as i64);
            let too_big = self.b.binop(SsaBinOp::Ugt, new_len, max_len);
            self.b.binop(SsaBinOp::Or, wrap, too_big)
        } else {
            wrap
        };

        let res_slot = self.b.alloc_synthetic_struct(4, 4);
        let res_addr = self.b.local_addr(res_slot);
        let try_bb = self.b.new_block();
        let ok_bb = self.b.new_block();
        let fail_bb = self.b.new_block();
        let nomem_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        self.b.branch_nonzero(overflow, nomem_bb, try_bb);

        self.b.switch_to(try_bb);
        // Copy multi-slice source to a temporary buffer when it overlaps destination storage
        // (e.g. `append(s, s...)` or `insert(s[i], s...)`) so realloc/memmove cannot corrupt it.
        let mut slice_src_slot = None;
        let mut alias_tmp_slot = None;
        if let AppendSrc::Slice(src_ptr) = src_info
            && esz > 0
        {
            let sslot = self.b.alloc_synthetic_local();
            let tslot = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(sslot, src_ptr, StoreKind::I64);
            self.b.store_local(tslot, z, StoreKind::I64);
            slice_src_slot = Some(sslot);
            alias_tmp_slot = Some(tslot);

            let has_old = self.b.binop(SsaBinOp::Ne, old_data, z);
            let has_cap = self.b.binop(SsaBinOp::Ne, old_cap, z);
            let has_add = self.b.binop(SsaBinOp::Ne, add_count, z);
            let non_empty = self.b.binop(SsaBinOp::And, has_old, has_cap);
            let non_empty = self.b.binop(SsaBinOp::And, non_empty, has_add);
            let add_bytes = self.b.binop_imm(SsaBinOp::Mul, add_count, esz as i64);
            let old_cap_bytes = self.b.binop_imm(SsaBinOp::Mul, old_cap, esz as i64);
            let d1 = self.b.binop(SsaBinOp::Sub, src_ptr, old_data);
            let c1 = self.b.binop(SsaBinOp::Ult, d1, old_cap_bytes);
            let d2 = self.b.binop(SsaBinOp::Sub, old_data, src_ptr);
            let c2 = self.b.binop(SsaBinOp::Ult, d2, add_bytes);
            let ov = self.b.binop(SsaBinOp::Or, c1, c2);
            let overlaps = self.b.binop(SsaBinOp::And, non_empty, ov);

            let copy_tmp_bb = self.b.new_block();
            let after_alias_bb = self.b.new_block();
            self.b.branch_zero(overlaps, after_alias_bb, copy_tmp_bb);

            self.b.switch_to(copy_tmp_bb);
            let tmp_buf = self.emit_rt_malloc(add_bytes);
            let tmp_null = self.b.binop(SsaBinOp::Eq, tmp_buf, z);
            let fill_tmp_bb = self.b.new_block();
            self.b.branch_nonzero(tmp_null, nomem_bb, fill_tmp_bb);
            self.b.switch_to(fill_tmp_bb);
            self.emit_rt_memcpy(tmp_buf, src_ptr, add_bytes);
            self.b.store_local(tslot, tmp_buf, StoreKind::I64);
            self.b.store_local(sslot, tmp_buf, StoreKind::I64);
            self.b.jmp(after_alias_bb);

            self.b.switch_to(after_alias_bb);
        }

        if args.is_static {
            let fits = self.b.binop(SsaBinOp::Ule, new_len, old_cap);
            self.b.branch_zero(fits, fail_bb, ok_bb);
        } else {
            self.b.store(len_addr, new_len, ptr_sk);
            let ok = self.emit_rt_ensure(slice_addr, esz);
            self.b.branch_zero(ok, fail_bb, ok_bb);
        }

        self.b.switch_to(fail_bb);
        if !args.is_static {
            self.b.store(len_addr, old_len, ptr_sk);
        }
        self.emit_free_alias_tmp(alias_tmp_slot);
        self.b.jmp(nomem_bb);

        self.b.switch_to(nomem_bb);
        let nomem_tag = self.b.imm(self.ts().hash_of(TypeId::NOMEM) as i64);
        self.b.store(res_addr, nomem_tag, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(ok_bb);
        if args.is_static {
            self.b.store(len_addr, new_len, ptr_sk);
        }
        let data_ptr = self.b.load(slice_addr, ptr_lk);
        if esz > 0 {
            if is_insert {
                let tail_cnt = self.b.binop(SsaBinOp::Sub, old_len, ins_idx);
                let tail_bytes = self.b.binop_imm(SsaBinOp::Mul, tail_cnt, esz as i64);
                let src_off = self.b.binop_imm(SsaBinOp::Mul, ins_idx, esz as i64);
                let dst_idx = self.b.binop(SsaBinOp::Add, ins_idx, add_count);
                let dst_off = self.b.binop_imm(SsaBinOp::Mul, dst_idx, esz as i64);
                let src_p = self.b.binop(SsaBinOp::Add, data_ptr, src_off);
                let dst_p = self.b.binop(SsaBinOp::Add, data_ptr, dst_off);
                self.emit_nonzero_memop(dst_p, src_p, tail_bytes, true);
            }
            let base_off = self.b.binop_imm(SsaBinOp::Mul, ins_idx, esz as i64);
            let dst_base = self.b.binop(SsaBinOp::Add, data_ptr, base_off);
            match src_info {
                AppendSrc::Single(ev) => self.write_val_to_addr(dst_base, ev, elem_ty),
                AppendSrc::Slice(src_ptr) => {
                    let sp = match slice_src_slot {
                        Some(slot) => self.b.load_local(slot, LoadKind::I64),
                        None => src_ptr,
                    };
                    let bytes = self.b.binop_imm(SsaBinOp::Mul, add_count, esz as i64);
                    self.emit_nonzero_memop(dst_base, sp, bytes, false);
                }
                AppendSrc::Expand { base, init_n } => {
                    self.emit_clamped_expand_copy(dst_base, base, init_n, add_count, esz);
                }
            }
        }
        self.emit_free_alias_tmp(alias_tmp_slot);
        let void_tag = self.b.imm(self.ts().hash_of(TypeId::VOID) as i64);
        self.b.store(res_addr, void_tag, StoreKind::I32);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        if hdr_packed {
            self.b.mcpy(raw_slice_addr, slice_addr, hdr_bytes, 1);
        }
        EvalVal::Addr(res_addr)
    }

    fn lower_delete(&mut self, loc: Loc, inner: &HirExpr, is_static: bool) {
        let obj = match &inner.kind {
            HirExprKind::Index { obj, .. } | HirExprKind::Slice { obj, .. } => obj.as_ref(),
            _ => return,
        };
        let hdr_packed = obj.is_packed();
        let hdr_align = u8::from(hdr_packed);
        // Evaluate target slice lvalue once before start/end expressions.
        let raw_slice_addr = self.lower_lvalue(obj);
        if !self.b.is_block_open() {
            return;
        }
        let psz = self.ptr_size();
        let hdr_bytes = 3 * psz;
        let ptr_lk = self.ptr_load_kind();
        let ptr_sk = self.ptr_store_kind();
        let (start, end) = match &inner.kind {
            HirExprKind::Index { index, .. } => {
                let iv = self.lower_expr(index);
                if !self.b.is_block_open() {
                    return;
                }
                let s = self.as_scalar(iv);
                let e = self.b.binop_imm(SsaBinOp::Add, s, 1);
                (s, e)
            }
            HirExprKind::Slice { start, end, .. } => {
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
                        let la = self.b.binop_imm(SsaBinOp::Add, raw_slice_addr, psz);
                        self.b.load_at(la, ptr_lk, false, hdr_align)
                    }
                };
                (s, e)
            }
            _ => return,
        };
        let slice_addr = if hdr_packed {
            let hdr_tmp = self.b.alloc_synthetic_struct(hdr_bytes, psz);
            let aligned = self.b.local_addr(hdr_tmp);
            self.b.mcpy(aligned, raw_slice_addr, hdr_bytes, 1);
            aligned
        } else {
            raw_slice_addr
        };
        let elem_ty = self.slice_elem_of(obj.ty);
        let esz = self.elem_size_of(elem_ty);
        let (data_ptr, old_len) = self.load_slice_ptr_len(slice_addr, 0);
        let len_addr = self.b.binop_imm(SsaBinOp::Add, slice_addr, psz);

        let ok1 = self.b.binop(SsaBinOp::Ule, start, end);
        let ok2 = self.b.binop(SsaBinOp::Ule, end, old_len);
        let ok = self.b.binop(SsaBinOp::And, ok1, ok2);
        self.emit_assert_cond_fixed(loc, ok, FixedAbort::Oob);

        let del_cnt = self.b.binop(SsaBinOp::Sub, end, start);
        let tail_cnt = self.b.binop(SsaBinOp::Sub, old_len, end);
        if esz > 0 {
            let tail_bytes = self.b.binop_imm(SsaBinOp::Mul, tail_cnt, esz as i64);
            let soff = self.b.binop_imm(SsaBinOp::Mul, end, esz as i64);
            let doff = self.b.binop_imm(SsaBinOp::Mul, start, esz as i64);
            let sp = self.b.binop(SsaBinOp::Add, data_ptr, soff);
            let dp = self.b.binop(SsaBinOp::Add, data_ptr, doff);
            self.emit_nonzero_memop(dp, sp, tail_bytes, true);
        }
        let new_len = self.b.binop(SsaBinOp::Sub, old_len, del_cnt);
        self.b.store(len_addr, new_len, ptr_sk);
        if !is_static {
            self.emit_rt_unensure(slice_addr, esz);
        }
        if hdr_packed {
            self.b.mcpy(raw_slice_addr, slice_addr, hdr_bytes, 1);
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
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let addr = self.materialize_addr(v, inner.ty);
        let psz = self.ptr_size();
        let len_addr = self.b.binop_imm(SsaBinOp::Add, addr, psz);
        EvalVal::Scalar(self.b.load(len_addr, self.ptr_load_kind()))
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
        if !self.b.is_block_open() || abi::is_zero_sized(self.ts(), ty) {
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
        // Variadic callers promote `f32` to `f64` per C default argument promotions.
        if abi::is_f32(self.ts(), ty) {
            let wide = self.b.load(res, LoadKind::F64);
            return EvalVal::Scalar(self.b.fp_narrow_to_f32(wide));
        }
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
                ..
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
                self.lower_struct_into(dst, obj_ty, fields, *autofill_zero);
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
            _ => {
                let t = self.ts().format_type(arr_ty);
                self.internal_error(format!("array literal of type '{t}'"));
                return;
            }
        };
        let esz = self.elem_size_of(elem_ty);
        let eal = self.ts().align_of(elem_ty).max(1) as u32;
        for (i, e) in elems.iter().enumerate() {
            let v = self.lower_expr(e);
            if !self.b.is_block_open() {
                return;
            }
            if esz > 0 && (i as u64) < total_len {
                let d = self.offset_ptr(dst, ((i as u64) * esz) as i64);
                self.write_val_to_addr(d, v, elem_ty);
            }
        }
        if expand && !elems.is_empty() && (elems.len() as u64) < total_len && esz > 0 {
            let last_off = ((elems.len() as u64) - 1) * esz;
            let last_ptr = self.offset_ptr(dst, last_off as i64);
            self.emit_array_fill_loop(dst, last_ptr, elems.len() as u64, total_len, esz, eal);
        }
    }
}

struct SliceAllocSpec {
    alloc_bytes: ValueId,
    len: ValueId,
    cap: ValueId,
    overflow: Option<ValueId>,
    copy: Option<(ValueId, ValueId)>,
}

struct AppendArgs<'a> {
    loc: Loc,
    object: &'a HirExpr,
    index: Option<&'a HirExpr>,
    value: &'a HirExpr,
    length: Option<&'a HirExpr>,
    is_static: bool,
    is_multi: bool,
}

enum AppendSrc {
    Single(EvalVal),
    Slice(ValueId),
    Expand { base: ValueId, init_n: u64 },
}
