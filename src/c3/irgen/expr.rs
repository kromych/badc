//! Expression lowering (scalars, aggregates, 128-bit ints, optionals, calls) for C3 SSA IRgen.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::Target;
use crate::badc_codegen::ir::{ArgWidths, BinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::target::CallConv;

use super::abi::{C3ReturnAbi, c3_param_agg_desc, c3_passes_by_reference, c3_return_abi};
use super::stmt::FuncIrGen;
use super::{load_kind_for, store_kind_for};
use crate::c3::ast::BinaryOp;
use crate::c3::hir::{C3Builtin, Callee, FnId, TypedExpr, TypedExprKind, TypedUnaryOp};
use crate::c3::types::{BitFieldInfo, ConstVal, TypeId, TypeKind};

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn emit_zero_scalar(&mut self, ty: TypeId) -> ValueId {
        if let Some(fb) = self.m.typed.types.float_bits(ty) {
            if fb == 16 {
                self.b.imm(0)
            } else if fb == 32 {
                self.b.imm_f32(0)
            } else {
                let z = self.b.imm(0);
                self.b.fp_cast(FpCastKind::BitsFp, z)
            }
        } else {
            self.b.imm(0)
        }
    }

    pub(crate) fn emit_scalar_expr(&mut self, expr: &TypedExpr) -> ValueId {
        if self.terminated {
            return 0;
        }
        let ty = expr.ty;
        match &expr.kind {
            TypedExprKind::Const(cv) => self.emit_const(cv, ty, expr.span),
            TypedExprKind::CStringLit(bytes) => {
                let off = self.m.intern_bytes(bytes, true);
                self.b.imm_data(off)
            }
            TypedExprKind::StringLit(bytes) => {
                let off = self.m.intern_bytes(bytes, true);
                self.b.imm_data(off)
            }
            TypedExprKind::BytesLit(bytes) => {
                let off = self.m.intern_bytes(bytes, false);
                self.b.imm_data(off)
            }
            TypedExprKind::Local(lid) => {
                let slot = self.local_slots[lid.0 as usize];
                let lk = load_kind_for(&self.m.typed.types, ty);
                let v = self.b.load_local(slot, lk);
                if self.m.typed.types.float_bits(ty) == Some(32) {
                    self.b.mark_f32(v)
                } else {
                    v
                }
            }
            TypedExprKind::Global(gid) => {
                let addr = self.emit_global_addr(*gid);
                self.emit_load_scalar(addr, ty)
            }
            TypedExprKind::FnRef(fid) => self.emit_any_fn_ref(*fid),
            TypedExprKind::Deref(ptr) => {
                let p = self.emit_scalar_expr(ptr);
                if self.terminated {
                    return 0;
                }
                self.emit_load_scalar(p, ty)
            }
            TypedExprKind::AddrOf(sub) => self.emit_lvalue_addr(sub),
            TypedExprKind::Field {
                base,
                offset,
                bitfield,
                member: _,
            } => {
                let base_addr = self.emit_lvalue_addr(base);
                if self.terminated {
                    return 0;
                }
                let addr = if *offset == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, *offset as i64)
                };
                if let Some(bf) = bitfield {
                    self.emit_bitfield_load(addr, *bf, ty)
                } else {
                    self.emit_load_scalar(addr, ty)
                }
            }
            TypedExprKind::Index {
                base,
                index,
                elem_size,
                bound,
            } => {
                let addr = self.emit_index_addr(base, index, *elem_size, *bound);
                if self.terminated {
                    return 0;
                }
                self.emit_load_scalar(addr, ty)
            }
            TypedExprKind::SlicePtr(s) => {
                let addr = self.emit_aggregate_addr(s);
                if self.terminated {
                    return 0;
                }
                self.b.load(addr, self.m.ptr_load_kind())
            }
            TypedExprKind::SliceLen(s) => {
                let addr = self.emit_aggregate_addr(s);
                if self.terminated {
                    return 0;
                }
                let len_addr = self.b.binop_imm(BinOp::Add, addr, self.m.ptr_size() as i64);
                self.b.load(len_addr, self.m.ptr_load_kind())
            }
            TypedExprKind::AnyPtr(a) => {
                let addr = self.emit_aggregate_addr(a);
                if self.terminated {
                    return 0;
                }
                self.b.load(addr, self.m.ptr_load_kind())
            }
            TypedExprKind::AnyTypeid(a) => {
                let addr = self.emit_aggregate_addr(a);
                if self.terminated {
                    return 0;
                }
                let tid_addr = self.b.binop_imm(BinOp::Add, addr, self.m.ptr_size() as i64);
                self.b.load(tid_addr, self.m.ptr_load_kind())
            }
            TypedExprKind::Unary { op, expr: sub } => self.emit_unary(*op, sub, ty),
            TypedExprKind::Binary { op, lhs, rhs } => self.emit_binary(*op, lhs, rhs, ty),
            TypedExprKind::Cast {
                expr: sub,
                from,
                to,
            } => self.emit_cast(sub, *from, *to),
            TypedExprKind::Bitcast(sub) => self.emit_bitcast_scalar(sub, ty),
            TypedExprKind::Assign { lhs, rhs } => {
                if let TypedExprKind::Field {
                    base,
                    offset,
                    bitfield: Some(bf),
                    member: _,
                } = &lhs.kind
                {
                    // C3 plain assignment evaluates RHS before LHS.
                    let val = self.emit_scalar_expr(rhs);
                    if self.terminated {
                        return 0;
                    }
                    let base_addr = self.emit_lvalue_addr(base);
                    if self.terminated {
                        return 0;
                    }
                    let addr = if *offset == 0 {
                        base_addr
                    } else {
                        self.b.binop_imm(BinOp::Add, base_addr, *offset as i64)
                    };
                    self.emit_bitfield_store(addr, *bf, val);
                    return val;
                }
                if let TypedExprKind::Local(lid) = lhs.kind {
                    let slot = self.local_slots[lid.0 as usize];
                    let v = self.emit_scalar_expr(rhs);
                    if self.terminated {
                        return 0;
                    }
                    let sk = store_kind_for(&self.m.typed.types, lhs.ty);
                    self.b.store_local(slot, v, sk);
                    return v;
                }
                // C3 plain assignment evaluates RHS before LHS.
                let v = self.emit_scalar_expr(rhs);
                if self.terminated {
                    return 0;
                }
                let addr = self.emit_lvalue_addr(lhs);
                if self.terminated {
                    return 0;
                }
                let sk = store_kind_for(&self.m.typed.types, lhs.ty);
                self.b.store(addr, v, sk);
                v
            }
            TypedExprKind::IncDec {
                target,
                delta,
                is_post,
            } => self.emit_inc_dec(target, *delta, *is_post),
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => self.emit_ternary_scalar(cond, then_expr, else_expr, ty),
            TypedExprKind::Call { callee, args } => self.emit_call(callee, args, ty, None),
            TypedExprKind::InterfaceCall {
                receiver,
                args,
                param_tys,
                method_hash,
                targets,
                is_optional,
                on_miss,
            } => self.emit_interface_call(
                receiver,
                args,
                param_tys,
                *method_hash,
                targets,
                *is_optional,
                on_miss.as_deref(),
                ty,
                None,
            ),
            TypedExprKind::OptionalOk(inner) => {
                let _ = self.emit_scalar_expr(inner);
                if self.terminated {
                    return 0;
                }
                self.b.imm(0)
            }
            TypedExprKind::OptionalErr(ferr) => self.emit_scalar_expr(ferr),
            TypedExprKind::OptionalVal(opt) => {
                let addr = self.emit_aggregate_addr(opt);
                if self.terminated {
                    return 0;
                }
                self.emit_load_scalar(addr, ty)
            }
            TypedExprKind::OptionalFault(opt) => {
                if self.m.typed.types.is_aggregate(opt.ty) {
                    let addr = self.emit_aggregate_addr(opt);
                    if self.terminated {
                        return 0;
                    }
                    let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
                    let faddr = self.b.binop_imm(BinOp::Add, addr, foff);
                    self.b.load(faddr, self.m.ptr_load_kind())
                } else {
                    self.emit_scalar_expr(opt)
                }
            }
            TypedExprKind::Rethrow(opt) => self.emit_rethrow_scalar(opt, ty),
            TypedExprKind::ForceUnwrap(opt) => self.emit_force_unwrap_scalar(opt, ty),
            TypedExprKind::OptionalOr { lhs, rhs } => self.emit_optional_or_scalar(lhs, rhs, ty),
            TypedExprKind::TryBind { local, expr: opt } => self.emit_try_bind(*local, opt),
            TypedExprKind::CatchBind { local, expr: opt } => self.emit_catch_bind(*local, opt),
            TypedExprKind::EnumAssoc {
                enum_ty,
                expr: ev,
                assoc_idx,
            } => self.emit_enum_assoc(*enum_ty, ev, *assoc_idx, ty),
            TypedExprKind::Builtin { kind, args } => self.emit_builtin(*kind, args, ty),
            TypedExprKind::BlockExpr { stmts, value } => {
                self.defer_scopes.push(Vec::new());
                self.emit_stmt_list(stmts);
                let res = if self.terminated {
                    0
                } else if let Some(v) = value {
                    self.emit_scalar_expr(v)
                } else {
                    self.emit_zero_scalar(ty)
                };
                let defers = self.defer_scopes.pop().unwrap_or_default();
                if !defers.is_empty() && !self.terminated {
                    if ty == TypeId::VOID {
                        self.run_defer_list(&defers, super::stmt::DeferMode::Normal);
                        if self.terminated {
                            return 0;
                        }
                        self.b.imm(0)
                    } else {
                        let rslot = self.b.alloc_synthetic_local();
                        let sk = store_kind_for(&self.m.typed.types, ty);
                        self.b.store_local(rslot, res, sk);
                        self.run_defer_list(&defers, super::stmt::DeferMode::Normal);
                        if self.terminated {
                            return 0;
                        }
                        let lk = load_kind_for(&self.m.typed.types, ty);
                        let loaded = self.b.load_local(rslot, lk);
                        if self.m.typed.types.float_bits(ty) == Some(32) {
                            self.b.mark_f32(loaded)
                        } else {
                            loaded
                        }
                    }
                } else {
                    res
                }
            }
            TypedExprKind::StructLit { fields } => {
                let sz = self.m.typed.types.size_of(ty).max(1) as i64;
                let al = self.m.typed.types.align_of(ty).max(1) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                let dst = self.b.local_addr(slot);
                self.emit_struct_lit_to_addr(fields, dst, sz, al as u32);
                if self.terminated {
                    return 0;
                }
                self.emit_load_scalar(dst, ty)
            }
            TypedExprKind::SliceMake { .. }
            | TypedExprKind::AnyMake { .. }
            | TypedExprKind::ArrayLit(_)
            | TypedExprKind::VectorSplat(_)
            | TypedExprKind::VectorSwizzle { .. }
            | TypedExprKind::VectorSwizzleAssign { .. } => panic!(
                "internal compiler error: cannot lower {} as scalar `{}` at {}",
                expr.kind.description(),
                self.m.typed.types.type_name(ty),
                self.source_position(expr.span),
            ),
        }
    }

    pub(crate) fn emit_aggregate_to_temp(&mut self, expr: &TypedExpr) -> ValueId {
        if self.terminated {
            return 0;
        }
        let ty = expr.ty;
        let sz = self.m.typed.types.size_of(ty).max(1) as i64;
        let al = self.m.typed.types.align_of(ty).max(1) as i64;
        let slot = self.b.alloc_synthetic_struct(sz, al);
        let dst = self.b.local_addr(slot);
        self.emit_store_expr_to_addr(expr, dst, ty);
        dst
    }

    /// The address of the value aggregate operand `expr` has when it is
    /// evaluated, ahead of the operand `later`: a place is copied unless
    /// `later` cannot write memory.
    pub(crate) fn emit_operand_addr(&mut self, expr: &TypedExpr, later: &TypedExpr) -> ValueId {
        if may_write(later) {
            self.emit_aggregate_to_temp(expr)
        } else {
            self.emit_aggregate_addr(expr)
        }
    }

    /// The address of byte `offset` of the object of global `gid`.
    fn emit_const_place_addr(&mut self, gid: u32, offset: u64) -> ValueId {
        let base = self.emit_global_addr(crate::c3::hir::GlobalId(gid));
        match offset {
            0 => base,
            o => self.b.binop_imm(BinOp::Add, base, o as i64),
        }
    }

    pub(crate) fn emit_aggregate_addr(&mut self, expr: &TypedExpr) -> ValueId {
        if self.terminated {
            return 0;
        }
        match &expr.kind {
            TypedExprKind::Local(_)
            | TypedExprKind::Global(_)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Field { bitfield: None, .. }
            | TypedExprKind::Index { .. } => self.emit_lvalue_addr(expr),
            _ => self.emit_aggregate_to_temp(expr),
        }
    }

    fn emit_any_fn_ref(&mut self, fid: FnId) -> ValueId {
        if let Some(&pc) = self.m.fn_ent_pcs.get(&fid) {
            self.b.imm_code(pc)
        } else if let Some(&placeholder_pc) = self.m.extern_fn_pcs.get(&fid) {
            self.b.imm_code(placeholder_pc)
        } else if let Some(ef) = self.m.typed.extern_fns.iter().find(|e| e.id == fid)
            && let Some(&bidx) = self.m.binding_map.get(&ef.link_name)
        {
            self.b.imm_ext_code(bidx)
        } else {
            self.b.imm(0)
        }
    }

    fn emit_struct_lit_to_addr(
        &mut self,
        fields: &[crate::c3::hir::FieldInit],
        dst: ValueId,
        sz: i64,
        al: u32,
    ) {
        if sz > 0 {
            self.b.mzero(dst, sz, al);
        }
        for crate::c3::hir::FieldInit {
            offset: off,
            bitfield: bf,
            value: fexpr,
            ..
        } in fields
        {
            if self.terminated {
                return;
            }
            let faddr = if *off == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, *off as i64)
            };
            if let Some(bfi) = bf {
                if self.m.typed.types.is_int128(fexpr.ty) {
                    let vaddr = self.emit_aggregate_addr(fexpr);
                    if self.terminated {
                        return;
                    }
                    self.emit_i128_bitfield_store(faddr, *bfi, vaddr);
                } else {
                    let v = self.emit_scalar_expr(fexpr);
                    if self.terminated {
                        return;
                    }
                    self.emit_bitfield_store(faddr, *bfi, v);
                }
            } else {
                self.emit_store_expr_to_addr(fexpr, faddr, fexpr.ty);
            }
        }
    }

    fn emit_store_bytes_to_addr(
        &mut self,
        bytes: &[u8],
        dst: ValueId,
        ty: TypeId,
        sz: i64,
        al: u32,
    ) {
        if let Some(elem_ty) = self.m.typed.types.slice_elem(ty) {
            let esz = self.m.typed.types.size_of(elem_ty).max(1) as usize;
            let elem_al = self.m.typed.types.align_of(elem_ty).max(1) as usize;
            let off = self.m.alloc_data(bytes, elem_al, true);
            let ptr = self.b.imm_data(off);
            let len = self.b.imm((bytes.len() / esz) as i64);
            let ptr_sk = self.m.ptr_store_kind();
            self.b.store(dst, ptr, ptr_sk);
            let laddr = self.b.binop_imm(BinOp::Add, dst, self.m.ptr_size() as i64);
            self.b.store(laddr, len, ptr_sk);
            return;
        }
        let off = self.m.intern_bytes(bytes, false);
        let src = self.b.imm_data(off);
        let copy_len = (bytes.len() as i64).min(sz);
        if copy_len < sz && sz > 0 {
            self.b.mzero(dst, sz, al);
        }
        if copy_len > 0 {
            self.b.mcpy(dst, src, copy_len, 1);
        }
    }

    /// Stores the constant `cv` of the aggregate type `ty` at `dst`; `span`
    /// names the expression in an internal error.
    fn emit_store_const_to_addr(
        &mut self,
        cv: &ConstVal,
        dst: ValueId,
        ty: TypeId,
        (sz, al): (i64, u32),
        span: crate::c3::span::Span,
    ) {
        match cv {
            ConstVal::Int(n) if self.m.typed.types.is_int128(ty) => {
                let lo = self.b.imm(*n as u64 as i64);
                let hi = self.b.imm((*n >> 64) as u64 as i64);
                self.store_i128(dst, lo, hi);
            }
            ConstVal::Uint(n) if self.m.typed.types.is_int128(ty) => {
                let lo = self.b.imm(*n as u64 as i64);
                let hi = self.b.imm((*n >> 64) as u64 as i64);
                self.store_i128(dst, lo, hi);
            }
            ConstVal::String(bytes) if self.m.typed.types.is_slice(ty) => {
                let off = self.m.intern_bytes(bytes, true);
                let ptr = self.b.imm_data(off);
                let len = self.b.imm(bytes.len() as i64);
                let ptr_sk = self.m.ptr_store_kind();
                self.b.store(dst, ptr, ptr_sk);
                let laddr = self.b.binop_imm(BinOp::Add, dst, self.m.ptr_size() as i64);
                self.b.store(laddr, len, ptr_sk);
            }
            ConstVal::Bytes(bytes) | ConstVal::String(bytes) => {
                self.emit_store_bytes_to_addr(bytes, dst, ty, sz, al);
            }
            ConstVal::GlobalSlice { gid, len } => {
                let ptr = if *gid == u32::MAX {
                    self.b.imm(0)
                } else {
                    self.emit_global_addr(crate::c3::hir::GlobalId(*gid))
                };
                let lv = self.b.imm(*len as i64);
                let ptr_sk = self.m.ptr_store_kind();
                self.b.store(dst, ptr, ptr_sk);
                let laddr = self.b.binop_imm(BinOp::Add, dst, self.m.ptr_size() as i64);
                self.b.store(laddr, lv, ptr_sk);
            }
            ConstVal::GlobalValue { gid, offset, .. } => {
                let src = self.emit_const_place_addr(*gid, *offset);
                if sz > 0 {
                    self.b.mcpy(dst, src, sz, al);
                }
            }
            ConstVal::Null => {
                if sz > 0 {
                    self.b.mzero(dst, sz, al);
                }
            }
            ConstVal::Int(_)
            | ConstVal::Uint(_)
            | ConstVal::Float(_)
            | ConstVal::Bool(_)
            | ConstVal::Fault(_)
            | ConstVal::Typeid(_)
            | ConstVal::List(_)
            | ConstVal::ListItem { .. }
            | ConstVal::GlobalAddr { .. }
            | ConstVal::Fn(_)
            | ConstVal::Member { .. } => panic!(
                "internal compiler error: a constant {} does not store as `{}` at {}",
                cv.form_name(),
                self.m.typed.types.type_name(ty),
                self.source_position(span)
            ),
        }
    }

    /// Where `span` is: `file:line:col` and the function when it lies in
    /// the function's body; spans carry no file, so one from a declaration
    /// elsewhere is named by its offset.
    fn source_position(&self, span: crate::c3::span::Span) -> String {
        let f = self.f;
        let Some((name, map)) = self.m.debug_sources.get(f.source_file as usize) else {
            return format!("offset {} in `{}`", span.start, f.name);
        };
        let at = map.line_col(f.span.start);
        if span.start < f.span.start || span.end > f.span.end {
            return format!(
                "offset {} of another declaration, used in `{}` at {name}:{}",
                span.start, f.name, at.line
            );
        }
        let lc = map.line_col(span.start);
        format!("{name}:{}:{} in `{}`", lc.line, lc.col, f.name)
    }

    pub(crate) fn emit_store_expr_to_addr(&mut self, expr: &TypedExpr, dst: ValueId, ty: TypeId) {
        if self.terminated {
            return;
        }
        if !self.m.typed.types.is_aggregate(ty) {
            let v = self.emit_scalar_expr(expr);
            if self.terminated {
                return;
            }
            let sk = store_kind_for(&self.m.typed.types, ty);
            self.b.store(dst, v, sk);
            return;
        }
        let sz = self.m.typed.types.size_of(ty) as i64;
        let al = self.m.typed.types.align_of(ty).max(1) as u32;
        match &expr.kind {
            TypedExprKind::StringLit(bytes) if self.m.typed.types.is_slice(ty) => {
                let off = self.m.intern_bytes(bytes, true);
                let ptr = self.b.imm_data(off);
                let len = self.b.imm(bytes.len() as i64);
                let ptr_sk = self.m.ptr_store_kind();
                self.b.store(dst, ptr, ptr_sk);
                let laddr = self.b.binop_imm(BinOp::Add, dst, self.m.ptr_size() as i64);
                self.b.store(laddr, len, ptr_sk);
            }
            TypedExprKind::BytesLit(bytes) | TypedExprKind::StringLit(bytes) => {
                self.emit_store_bytes_to_addr(bytes, dst, ty, sz, al);
            }
            TypedExprKind::Const(cv) => {
                self.emit_store_const_to_addr(cv, dst, ty, (sz, al), expr.span);
            }
            TypedExprKind::SliceMake { ptr, len } => {
                let pv = self.emit_scalar_expr(ptr);
                let lv = self.emit_scalar_expr(len);
                if self.terminated {
                    return;
                }
                let ptr_sk = self.m.ptr_store_kind();
                self.b.store(dst, pv, ptr_sk);
                let laddr = self.b.binop_imm(BinOp::Add, dst, self.m.ptr_size() as i64);
                self.b.store(laddr, lv, ptr_sk);
            }
            TypedExprKind::AnyMake { ptr, typeid } => {
                let pv = self.emit_scalar_expr(ptr);
                let tv = self.emit_scalar_expr(typeid);
                if self.terminated {
                    return;
                }
                let ptr_sk = self.m.ptr_store_kind();
                self.b.store(dst, pv, ptr_sk);
                let taddr = self.b.binop_imm(BinOp::Add, dst, self.m.ptr_size() as i64);
                self.b.store(taddr, tv, ptr_sk);
            }
            TypedExprKind::StructLit { fields } => {
                self.emit_struct_lit_to_addr(fields, dst, sz, al);
            }
            TypedExprKind::ArrayLit(elems) => {
                self.b.mzero(dst, sz, al);
                let elem_ty = self
                    .m
                    .typed
                    .types
                    .array_info(ty)
                    .or_else(|| self.m.typed.types.vector_info(ty))
                    .map(|(e, _)| e)
                    .unwrap_or_else(|| {
                        panic!(
                            "internal compiler error: cannot store an array literal as `{}` at {}",
                            self.m.typed.types.type_name(ty),
                            self.source_position(expr.span),
                        )
                    });
                let esz = self.m.typed.types.size_of(elem_ty) as i64;
                for (i, el) in elems.iter().enumerate() {
                    if self.terminated {
                        return;
                    }
                    let eaddr = if i == 0 {
                        dst
                    } else {
                        self.b.binop_imm(BinOp::Add, dst, (i as i64) * esz)
                    };
                    self.emit_store_expr_to_addr(el, eaddr, elem_ty);
                }
            }
            TypedExprKind::Call { callee, args } => {
                let _ = self.emit_call(callee, args, ty, Some(dst));
            }
            TypedExprKind::InterfaceCall {
                receiver,
                args,
                param_tys,
                method_hash,
                targets,
                is_optional,
                on_miss,
            } => {
                let _ = self.emit_interface_call(
                    receiver,
                    args,
                    param_tys,
                    *method_hash,
                    targets,
                    *is_optional,
                    on_miss.as_deref(),
                    ty,
                    Some(dst),
                );
            }
            TypedExprKind::Assign { lhs, rhs } => {
                // C3 plain assignment evaluates RHS before LHS.
                let tmp = self.b.alloc_synthetic_struct(sz.max(1), i64::from(al));
                let tmp_addr = self.b.local_addr(tmp);
                self.emit_store_expr_to_addr(rhs, tmp_addr, ty);
                if self.terminated {
                    return;
                }
                if let TypedExprKind::Field {
                    base,
                    offset,
                    bitfield: Some(bf),
                    member: _,
                } = &lhs.kind
                    && self.m.typed.types.is_int128(ty)
                {
                    let base_addr = self.emit_lvalue_addr(base);
                    if self.terminated {
                        return;
                    }
                    let faddr = if *offset == 0 {
                        base_addr
                    } else {
                        self.b.binop_imm(BinOp::Add, base_addr, *offset as i64)
                    };
                    self.emit_i128_bitfield_store(faddr, *bf, tmp_addr);
                    if sz > 0 && dst != tmp_addr {
                        self.b.mcpy(dst, tmp_addr, sz, al);
                    }
                    return;
                }
                let laddr = self.emit_lvalue_addr(lhs);
                if self.terminated {
                    return;
                }
                if sz > 0 {
                    self.b.mcpy(laddr, tmp_addr, sz, al);
                    if dst != laddr {
                        self.b.mcpy(dst, tmp_addr, sz, al);
                    }
                }
            }
            TypedExprKind::IncDec {
                target,
                delta,
                is_post,
            } if self.m.typed.types.is_vector(ty) => {
                self.emit_vector_inc_dec(target, *delta, *is_post, dst);
            }
            TypedExprKind::IncDec {
                target,
                delta,
                is_post,
            } if self.m.typed.types.is_int128(ty) => {
                self.emit_i128_inc_dec(target, *delta, *is_post, dst);
            }
            TypedExprKind::OptionalOk(inner) => {
                let inner_ty = self.m.typed.types.unwrap_optional(ty);
                if inner_ty != TypeId::VOID {
                    self.emit_store_expr_to_addr(inner, dst, inner_ty);
                } else {
                    let _ = self.emit_scalar_expr(inner);
                }
                if self.terminated {
                    return;
                }
                let foff = self.m.typed.types.optional_fault_offset(ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, dst, foff);
                let zero = self.b.imm(0);
                self.b.store(faddr, zero, self.m.ptr_store_kind());
            }
            TypedExprKind::OptionalErr(ferr) => {
                let fv = self.emit_scalar_expr(ferr);
                if self.terminated {
                    return;
                }
                let foff = self.m.typed.types.optional_fault_offset(ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, dst, foff);
                self.b.store(faddr, fv, self.m.ptr_store_kind());
            }
            TypedExprKind::Rethrow(opt) => {
                let oaddr = self.emit_aggregate_addr(opt);
                if self.terminated {
                    return;
                }
                let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
                let fv = self.b.load(faddr, self.m.ptr_load_kind());
                let err_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                self.b.branch_nonzero(fv, err_bb, ok_bb);
                self.b.switch_to(err_bb);
                self.terminated = false;
                self.emit_fault_return(fv);
                self.b.switch_to(ok_bb);
                self.terminated = false;
                self.b.mcpy(dst, oaddr, sz, al);
            }
            TypedExprKind::ForceUnwrap(opt) => {
                let oaddr = self.emit_aggregate_addr(opt);
                if self.terminated {
                    return;
                }
                let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
                let fv = self.b.load(faddr, self.m.ptr_load_kind());
                let err_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                self.b.branch_nonzero(fv, err_bb, ok_bb);
                self.b.switch_to(err_bb);
                self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.b.switch_to(ok_bb);
                self.b.mcpy(dst, oaddr, sz, al);
            }
            TypedExprKind::OptionalOr { lhs, rhs } => {
                let oaddr = self.emit_aggregate_addr(lhs);
                if self.terminated {
                    return;
                }
                let foff = self.m.typed.types.optional_fault_offset(lhs.ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
                let fv = self.b.load(faddr, self.m.ptr_load_kind());
                let err_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(fv, err_bb, ok_bb);
                self.b.switch_to(ok_bb);
                self.b.mcpy(dst, oaddr, sz, al);
                self.b.jmp(done_bb);
                self.b.switch_to(err_bb);
                self.terminated = false;
                self.emit_store_expr_to_addr(rhs, dst, ty);
                if !self.terminated {
                    self.b.jmp(done_bb);
                }
                self.b.switch_to(done_bb);
                self.terminated = false;
            }
            TypedExprKind::Binary { op, lhs, rhs } if self.m.typed.types.is_int128(ty) => {
                self.emit_i128_binop(*op, lhs, rhs, ty, dst);
            }
            TypedExprKind::Unary { op, expr: sub } if self.m.typed.types.is_int128(ty) => {
                self.emit_i128_unary(*op, sub, dst);
            }
            TypedExprKind::Builtin { kind, args } if self.m.typed.types.is_int128(ty) => {
                self.emit_i128_builtin(*kind, args, ty, dst);
            }
            TypedExprKind::Builtin {
                kind: C3Builtin::TypeidNames,
                args,
            } => {
                self.emit_typeid_names(args, dst);
            }
            TypedExprKind::Builtin {
                kind: C3Builtin::FaultDescription,
                args,
            } => {
                self.emit_fault_description(args, dst);
            }
            TypedExprKind::Binary { op, lhs, rhs } if self.m.typed.types.is_vector(ty) => {
                self.emit_vector_binary(*op, lhs, rhs, ty, dst);
            }
            TypedExprKind::Unary { op, expr: sub } if self.m.typed.types.is_vector(ty) => {
                self.emit_vector_unary(*op, sub, ty, dst);
            }
            TypedExprKind::VectorSplat(scalar) => {
                self.emit_vector_splat(scalar, ty, dst);
            }
            TypedExprKind::VectorSwizzle { base, lanes } => {
                self.emit_vector_swizzle(base, lanes, ty, dst);
            }
            TypedExprKind::VectorSwizzleAssign { base, lanes, rhs } => {
                self.emit_vector_swizzle_assign(base, lanes, rhs, ty, dst);
            }
            TypedExprKind::Cast {
                expr: sub,
                from,
                to,
            } if self.m.typed.types.is_int128(*to) => {
                self.emit_cast_to_i128(sub, *from, *to, dst);
            }
            TypedExprKind::Cast {
                expr: sub,
                from,
                to,
            } if self.m.typed.types.is_vector(*to)
                && (self.m.typed.types.is_vector(*from)
                    || self.m.typed.types.array_info(*from).is_some()
                    || self.m.typed.types.is_slice(*from)) =>
            {
                self.emit_seq_to_vector_cast(sub, *from, *to, dst);
            }
            TypedExprKind::Cast {
                expr: sub,
                from,
                to,
            } if self.m.typed.types.is_aggregate(*from) && self.m.typed.types.is_aggregate(*to) => {
                let src = self.emit_aggregate_addr(sub);
                if self.terminated {
                    return;
                }
                let src_sz = self.m.typed.types.size_of(*from) as i64;
                let copy_sz = sz.min(src_sz);
                if copy_sz < sz && sz > 0 {
                    self.b.mzero(dst, sz, al);
                }
                if copy_sz > 0 {
                    self.b.mcpy(dst, src, copy_sz, al);
                }
            }
            TypedExprKind::Bitcast(sub) => {
                self.emit_bitcast_agg(sub, dst, sz, al);
            }
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.emit_ternary_agg(cond, then_expr, else_expr, dst, ty);
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                self.defer_scopes.push(Vec::new());
                self.emit_stmt_list(stmts);
                if !self.terminated {
                    if let Some(v) = value {
                        self.emit_store_expr_to_addr(v, dst, ty);
                    } else if sz > 0 {
                        self.b.mzero(dst, sz, al);
                    }
                }
                let defers = self.defer_scopes.pop().unwrap_or_default();
                if !defers.is_empty() && !self.terminated {
                    self.run_defer_list(&defers, super::stmt::DeferMode::Normal);
                }
            }
            TypedExprKind::EnumAssoc {
                enum_ty,
                expr: ev,
                assoc_idx,
            } => {
                self.emit_enum_assoc_agg(*enum_ty, ev, *assoc_idx, ty, dst);
            }
            TypedExprKind::Binary { op, lhs, rhs }
                if matches!(op, BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor) =>
            {
                self.emit_agg_bitwise_bin(*op, lhs, rhs, dst, sz);
            }
            TypedExprKind::Unary {
                op: TypedUnaryOp::BitNot,
                expr: sub,
            } => {
                self.emit_agg_bitnot(sub, dst, sz);
            }
            TypedExprKind::Field {
                base,
                offset,
                bitfield: Some(bf),
                member: _,
            } if self.m.typed.types.is_int128(ty) => {
                let base_addr = self.emit_lvalue_addr(base);
                if self.terminated {
                    return;
                }
                let faddr = if *offset == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, *offset as i64)
                };
                self.emit_i128_bitfield_load(faddr, *bf, ty, dst);
            }
            TypedExprKind::Local(_)
            | TypedExprKind::Global(_)
            | TypedExprKind::OptionalVal(_)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Field { .. }
            | TypedExprKind::Index { .. } => {
                let src = self.emit_lvalue_addr(expr);
                if self.terminated {
                    return;
                }
                if sz > 0 {
                    self.b.mcpy(dst, src, sz, al);
                }
            }
            _ => panic!(
                "internal compiler error: cannot store {} as aggregate `{}` at {}",
                expr.kind.description(),
                self.m.typed.types.type_name(ty),
                self.source_position(expr.span),
            ),
        }
    }

    fn emit_agg_bitwise_bin(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        dst: ValueId,
        sz: i64,
    ) {
        let la = self.emit_operand_addr(lhs, rhs);
        if self.terminated {
            return;
        }
        let ra = self.emit_aggregate_addr(rhs);
        if self.terminated {
            return;
        }
        let bop = match op {
            BinaryOp::BitAnd => BinOp::And,
            BinaryOp::BitOr => BinOp::Or,
            _ => BinOp::Xor,
        };
        for i in 0..sz {
            let lp = if i == 0 {
                la
            } else {
                self.b.binop_imm(BinOp::Add, la, i)
            };
            let rp = if i == 0 {
                ra
            } else {
                self.b.binop_imm(BinOp::Add, ra, i)
            };
            let dp = if i == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, i)
            };
            let lb = self.b.load(lp, LoadKind::U8);
            let rb = self.b.load(rp, LoadKind::U8);
            let v = self.b.binop(bop, lb, rb);
            self.b.store(dp, v, StoreKind::I8);
        }
    }

    fn emit_agg_bitnot(&mut self, sub: &TypedExpr, dst: ValueId, sz: i64) {
        let sa = self.emit_aggregate_addr(sub);
        if self.terminated {
            return;
        }
        for i in 0..sz {
            let sp = if i == 0 {
                sa
            } else {
                self.b.binop_imm(BinOp::Add, sa, i)
            };
            let dp = if i == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, i)
            };
            let sb = self.b.load(sp, LoadKind::U8);
            let v = self.b.binop_imm(BinOp::Xor, sb, 0xFF);
            self.b.store(dp, v, StoreKind::I8);
        }
    }

    fn emit_bitcast_agg(&mut self, sub: &TypedExpr, dst: ValueId, sz: i64, al: u32) {
        if self.m.typed.types.is_aggregate(sub.ty) {
            let src = self.emit_aggregate_addr(sub);
            if self.terminated {
                return;
            }
            let copy_sz = sz.min(self.m.typed.types.size_of(sub.ty) as i64);
            if copy_sz < sz && sz > 0 {
                self.b.mzero(dst, sz, al);
            }
            if copy_sz > 0 {
                self.b.mcpy(dst, src, copy_sz, al);
            }
        } else {
            let v = self.emit_scalar_expr(sub);
            if self.terminated {
                return;
            }
            let src_sz = self.m.typed.types.size_of(sub.ty) as i64;
            if src_sz == sz {
                let sk = store_kind_for(&self.m.typed.types, sub.ty);
                self.b.store(dst, v, sk);
            } else {
                let tmp = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(tmp, z, StoreKind::I64);
                let sk = store_kind_for(&self.m.typed.types, sub.ty);
                self.b.store_local(tmp, v, sk);
                let taddr = self.b.local_addr(tmp);
                if sz > 0 {
                    self.b.mzero(dst, sz, al);
                    let copy_sz = sz.min(src_sz).min(8);
                    if copy_sz > 0 {
                        self.b.mcpy(dst, taddr, copy_sz, 1);
                    }
                }
            }
        }
    }

    fn emit_ternary_agg(
        &mut self,
        cond: &TypedExpr,
        then_expr: &TypedExpr,
        else_expr: &TypedExpr,
        dst: ValueId,
        ty: TypeId,
    ) {
        let c = self.emit_scalar_expr(cond);
        if self.terminated {
            return;
        }
        let tbb = self.b.new_block();
        let ebb = self.b.new_block();
        let mbb = self.b.new_block();
        self.b.branch_nonzero(c, tbb, ebb);
        self.b.switch_to(tbb);
        self.terminated = false;
        self.emit_store_expr_to_addr(then_expr, dst, ty);
        let then_term = self.terminated;
        if !then_term {
            self.b.jmp(mbb);
        }
        self.b.switch_to(ebb);
        self.terminated = false;
        self.emit_store_expr_to_addr(else_expr, dst, ty);
        let else_term = self.terminated;
        if !else_term {
            self.b.jmp(mbb);
        }
        if then_term && else_term {
            self.b.switch_to(mbb);
            self.b.unreachable();
            self.terminated = true;
        } else {
            self.b.switch_to(mbb);
            self.terminated = false;
        }
    }

    pub(crate) fn emit_lvalue_addr(&mut self, expr: &TypedExpr) -> ValueId {
        if self.terminated {
            return 0;
        }
        match &expr.kind {
            TypedExprKind::Local(lid) => self.b.local_addr(self.local_slots[lid.0 as usize]),
            TypedExprKind::Global(gid) => self.emit_global_addr(*gid),
            TypedExprKind::Const(ConstVal::GlobalValue { gid, offset, .. }) => {
                self.emit_const_place_addr(*gid, *offset)
            }
            TypedExprKind::OptionalVal(opt) => self.emit_aggregate_addr(opt),
            TypedExprKind::Deref(ptr) => self.emit_scalar_expr(ptr),
            TypedExprKind::Field { base, offset, .. } => {
                let ba = self.emit_lvalue_addr(base);
                if self.terminated {
                    return 0;
                }
                if *offset == 0 {
                    ba
                } else {
                    self.b.binop_imm(BinOp::Add, ba, *offset as i64)
                }
            }
            TypedExprKind::Index {
                base,
                index,
                elem_size,
                bound,
            } => self.emit_index_addr(base, index, *elem_size, *bound),
            TypedExprKind::BlockExpr {
                stmts,
                value: Some(v),
            } => {
                self.defer_scopes.push(Vec::new());
                self.emit_stmt_list(stmts);
                let addr = if self.terminated {
                    0
                } else {
                    self.emit_lvalue_addr(v)
                };
                let defers = self.defer_scopes.pop().unwrap_or_default();
                if !defers.is_empty() && !self.terminated {
                    self.run_defer_list(&defers, super::stmt::DeferMode::Normal);
                }
                addr
            }
            _ => self.emit_aggregate_to_temp(expr),
        }
    }

    fn emit_global_addr(&mut self, gid: crate::c3::hir::GlobalId) -> ValueId {
        let i = gid.0 as usize;
        if let Some(off) = self.m.global_offsets[i] {
            if self.m.global_is_tls[i] {
                self.b.tls_addr(off)
            } else {
                self.b.imm_data(off)
            }
        } else {
            let sym_idx = self.m.global_sym_indices[i].unwrap();
            if self.m.global_is_tls[i] {
                self.b.tls_addr_extern(sym_idx)
            } else {
                self.b.imm_data_extern(sym_idx)
            }
        }
    }

    fn emit_index_addr(
        &mut self,
        base: &TypedExpr,
        index: &TypedExpr,
        elem_size: u64,
        bound: Option<u64>,
    ) -> ValueId {
        let ptr = if self.m.typed.types.is_aggregate(base.ty) {
            self.emit_aggregate_addr(base)
        } else {
            self.emit_scalar_expr(base)
        };
        if self.terminated {
            return 0;
        }
        let idx = self.emit_scalar_expr(index);
        if self.terminated {
            return 0;
        }
        if self.m.runtime_checks
            && let Some(limit) = bound
            && limit > 0
        {
            let lim = self.b.imm(limit as i64);
            let ok = self.b.binop(BinOp::Ult, idx, lim);
            let ok_bb = self.b.new_block();
            let trap_bb = self.b.new_block();
            self.b.branch_nonzero(ok, ok_bb, trap_bb);
            self.b.switch_to(trap_bb);
            self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
            self.b.unreachable();
            self.b.switch_to(ok_bb);
        }
        let off = if elem_size <= 1 {
            idx
        } else {
            self.b.binop_imm(BinOp::Mul, idx, elem_size as i64)
        };
        self.b.binop(BinOp::Add, ptr, off)
    }

    pub(crate) fn emit_load_scalar(&mut self, addr: ValueId, ty: TypeId) -> ValueId {
        if self.terminated {
            return 0;
        }
        let lk = load_kind_for(&self.m.typed.types, ty);
        let v = self.b.load(addr, lk);
        if self.m.typed.types.float_bits(ty) == Some(32) {
            self.b.mark_f32(v)
        } else {
            v
        }
    }

    fn emit_const(&mut self, cv: &ConstVal, ty: TypeId, span: crate::c3::span::Span) -> ValueId {
        match cv {
            ConstVal::Int(n) => self.b.imm(*n as i64),
            ConstVal::Uint(n) => self.b.imm(*n as u64 as i64),
            ConstVal::Bool(b) => self.b.imm(i64::from(*b)),
            ConstVal::Null => self.b.imm(0),
            ConstVal::Typeid(id) => self.b.imm(*id as i64),
            ConstVal::GlobalAddr { gid, offset } => {
                let base = self.emit_global_addr(crate::c3::hir::GlobalId(*gid));
                if *offset == 0 {
                    base
                } else {
                    self.b.binop_imm(BinOp::Add, base, *offset)
                }
            }
            ConstVal::GlobalValue { gid, offset, .. } => {
                let addr = self.emit_const_place_addr(*gid, *offset);
                self.emit_load_scalar(addr, ty)
            }
            ConstVal::Fault(fid) => {
                if *fid == 0 {
                    self.b.imm(0)
                } else {
                    let tag = self.m.fault_ids[(*fid - 1) as usize];
                    self.b.imm(tag as i64)
                }
            }
            ConstVal::Float(f) => {
                use crate::c3::float16::{FloatKind, f64_to_bf16_bits, f64_to_f16_bits};
                match self.m.typed.types.float_kind(ty) {
                    Some(FloatKind::F16) => self.b.imm(i64::from(f64_to_f16_bits(*f))),
                    Some(FloatKind::Bf16) => self.b.imm(i64::from(f64_to_bf16_bits(*f))),
                    Some(FloatKind::F32) => self.b.imm_f32((*f as f32).to_bits()),
                    _ => {
                        let bits = self.b.imm(f.to_bits() as i64);
                        self.b.fp_cast(FpCastKind::BitsFp, bits)
                    }
                }
            }
            ConstVal::String(b) => {
                let off = self.m.intern_bytes(b, true);
                self.b.imm_data(off)
            }
            ConstVal::Bytes(b) => {
                if !self.m.typed.types.is_ptr(ty) && !self.m.typed.types.is_aggregate(ty) {
                    let mut val = 0u64;
                    for (i, &byte) in b.iter().take(8).enumerate() {
                        val |= u64::from(byte) << (i * 8);
                    }
                    self.b.imm(val as i64)
                } else {
                    let off = self.m.alloc_data(b, 8, true);
                    self.b.imm_data(off)
                }
            }
            ConstVal::Fn(fid) => self.emit_any_fn_ref(FnId(*fid)),
            ConstVal::List(_)
            | ConstVal::ListItem { .. }
            | ConstVal::GlobalSlice { .. }
            | ConstVal::Member { .. } => panic!(
                "internal compiler error: a constant {} does not lower as `{}` at {}",
                cv.form_name(),
                self.m.typed.types.type_name(ty),
                self.source_position(span)
            ),
        }
    }

    fn emit_bitfield_load(&mut self, addr: ValueId, bf: BitFieldInfo, field_ty: TypeId) -> ValueId {
        if bf.bit_width == 0 {
            return self.b.imm(0);
        }
        let total_bytes = self.m.typed.types.size_of(bf.backing) as usize;
        if self.m.typed.types.int_info(bf.backing).is_none()
            || total_bytes > 8
            || bf.is_bigendian
            || bf.bit_lo.saturating_add(bf.bit_width) > 64
        {
            return self.emit_wide_bitfield_load(addr, bf, field_ty, total_bytes);
        }
        let lk = load_kind_for(&self.m.typed.types, bf.backing);
        let raw = self.b.load(addr, lk);
        let shifted = if bf.bit_lo == 0 {
            raw
        } else {
            self.b.binop_imm(BinOp::Shru, raw, i64::from(bf.bit_lo))
        };
        let mask = if bf.bit_width >= 64 {
            u64::MAX
        } else {
            (1u64 << bf.bit_width) - 1
        };
        let masked = self.b.binop_imm(BinOp::And, shifted, mask as i64);
        if self
            .m
            .typed
            .types
            .int_info(field_ty)
            .is_some_and(|(_, signed)| signed)
            && bf.bit_width < 64
        {
            let sh = (64 - bf.bit_width) as i64;
            let up = self.b.binop_imm(BinOp::Shl, masked, sh);
            self.b.binop_imm(BinOp::Shr, up, sh)
        } else {
            masked
        }
    }

    fn emit_wide_bitfield_load(
        &mut self,
        addr: ValueId,
        bf: BitFieldInfo,
        field_ty: TypeId,
        total_bytes: usize,
    ) -> ValueId {
        let is_arr = self.m.typed.types.array_info(bf.backing).is_some();
        let segs = wide_bitfield_segments(bf, total_bytes, is_arr);
        if segs.is_empty() {
            return self.b.imm(0);
        }
        let width = bf.bit_width.min(64);
        let mut acc: Option<ValueId> = None;
        for seg in segs {
            if seg.in_val_sh >= 64 {
                continue;
            }
            let baddr = if seg.mem_byte == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, seg.mem_byte as i64)
            };
            let bval = self.b.load(baddr, LoadKind::U8);
            let part = if seg.in_byte_sh == 0 {
                bval
            } else {
                self.b
                    .binop_imm(BinOp::Shru, bval, i64::from(seg.in_byte_sh))
            };
            let part = if seg.seg_w == 8 {
                part
            } else {
                self.b.binop_imm(BinOp::And, part, seg.seg_mask as i64)
            };
            let placed = if seg.in_val_sh == 0 {
                part
            } else {
                self.b.binop_imm(BinOp::Shl, part, i64::from(seg.in_val_sh))
            };
            acc = Some(match acc {
                None => placed,
                Some(prev) => self.b.binop(BinOp::Or, prev, placed),
            });
        }
        let val = acc.unwrap_or_else(|| self.b.imm(0));
        if self
            .m
            .typed
            .types
            .int_info(field_ty)
            .is_some_and(|(_, signed)| signed)
            && width < 64
        {
            let sh = (64 - width) as i64;
            let up = self.b.binop_imm(BinOp::Shl, val, sh);
            self.b.binop_imm(BinOp::Shr, up, sh)
        } else {
            val
        }
    }

    fn emit_i128_bitfield_load(
        &mut self,
        addr: ValueId,
        bf: BitFieldInfo,
        field_ty: TypeId,
        dst: ValueId,
    ) {
        let total_bytes = self.m.typed.types.size_of(bf.backing) as usize;
        let is_arr = self.m.typed.types.array_info(bf.backing).is_some();
        let segs = wide_bitfield_segments(bf, total_bytes, is_arr);
        let width = bf.bit_width.min(128);
        let mut lo = self.b.imm(0);
        let mut hi = self.b.imm(0);
        for seg in segs {
            let baddr = if seg.mem_byte == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, seg.mem_byte as i64)
            };
            let bval = self.b.load(baddr, LoadKind::U8);
            let part = if seg.in_byte_sh == 0 {
                bval
            } else {
                self.b
                    .binop_imm(BinOp::Shru, bval, i64::from(seg.in_byte_sh))
            };
            let part = if seg.seg_w == 8 {
                part
            } else {
                self.b.binop_imm(BinOp::And, part, seg.seg_mask as i64)
            };
            if seg.in_val_sh + seg.seg_w <= 64 {
                let placed = if seg.in_val_sh == 0 {
                    part
                } else {
                    self.b.binop_imm(BinOp::Shl, part, i64::from(seg.in_val_sh))
                };
                lo = self.b.binop(BinOp::Or, lo, placed);
            } else if seg.in_val_sh >= 64 {
                let hi_sh = seg.in_val_sh - 64;
                let placed = if hi_sh == 0 {
                    part
                } else {
                    self.b.binop_imm(BinOp::Shl, part, i64::from(hi_sh))
                };
                hi = self.b.binop(BinOp::Or, hi, placed);
            } else {
                // Segment straddles bit 64.
                let w_lo = 64 - seg.in_val_sh;
                let lo_mask = (1u64 << w_lo) - 1;
                let lo_part = self.b.binop_imm(BinOp::And, part, lo_mask as i64);
                let lo_placed = self
                    .b
                    .binop_imm(BinOp::Shl, lo_part, i64::from(seg.in_val_sh));
                lo = self.b.binop(BinOp::Or, lo, lo_placed);
                let hi_part = self.b.binop_imm(BinOp::Shru, part, i64::from(w_lo));
                hi = self.b.binop(BinOp::Or, hi, hi_part);
            }
        }
        let signed = self
            .m
            .typed
            .types
            .int_info(field_ty)
            .is_some_and(|(_, s)| s);
        if signed && width > 0 && width < 128 {
            if width < 64 {
                let sh = (64 - width) as i64;
                let up = self.b.binop_imm(BinOp::Shl, lo, sh);
                lo = self.b.binop_imm(BinOp::Shr, up, sh);
                hi = self.b.binop_imm(BinOp::Shr, lo, 63);
            } else if width == 64 {
                hi = self.b.binop_imm(BinOp::Shr, lo, 63);
            } else {
                let hi_bits = width - 64;
                let sh = (64 - hi_bits) as i64;
                let up = self.b.binop_imm(BinOp::Shl, hi, sh);
                hi = self.b.binop_imm(BinOp::Shr, up, sh);
            }
        }
        self.store_i128(dst, lo, hi);
    }

    fn emit_i128_bitfield_store(&mut self, addr: ValueId, bf: BitFieldInfo, val_addr: ValueId) {
        if bf.bit_width == 0 {
            return;
        }
        let total_bytes = self.m.typed.types.size_of(bf.backing) as usize;
        let is_arr = self.m.typed.types.array_info(bf.backing).is_some();
        let (lo, hi) = self.load_i128_addr(val_addr);
        for seg in wide_bitfield_segments(bf, total_bytes, is_arr) {
            let baddr = if seg.mem_byte == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, seg.mem_byte as i64)
            };
            let part = if seg.in_val_sh + seg.seg_w <= 64 {
                let sh = if seg.in_val_sh == 0 {
                    lo
                } else {
                    self.b.binop_imm(BinOp::Shru, lo, i64::from(seg.in_val_sh))
                };
                self.b.binop_imm(BinOp::And, sh, seg.seg_mask as i64)
            } else if seg.in_val_sh >= 64 {
                let hi_sh = seg.in_val_sh - 64;
                let sh = if hi_sh == 0 {
                    hi
                } else {
                    self.b.binop_imm(BinOp::Shru, hi, i64::from(hi_sh))
                };
                self.b.binop_imm(BinOp::And, sh, seg.seg_mask as i64)
            } else {
                let w_lo = 64 - seg.in_val_sh;
                let lo_bits = self.b.binop_imm(BinOp::Shru, lo, i64::from(seg.in_val_sh));
                let hi_bits = self.b.binop_imm(BinOp::Shl, hi, i64::from(w_lo));
                let comb = self.b.binop(BinOp::Or, lo_bits, hi_bits);
                self.b.binop_imm(BinOp::And, comb, seg.seg_mask as i64)
            };
            if seg.seg_w == 8 {
                self.b.store(baddr, part, StoreKind::I8);
            } else {
                let cur = self.b.load(baddr, LoadKind::U8);
                let clear = (!(seg.seg_mask << seg.in_byte_sh)) & 0xff;
                let cleared = self.b.binop_imm(BinOp::And, cur, clear as i64);
                let placed = if seg.in_byte_sh == 0 {
                    part
                } else {
                    self.b
                        .binop_imm(BinOp::Shl, part, i64::from(seg.in_byte_sh))
                };
                let merged = self.b.binop(BinOp::Or, cleared, placed);
                self.b.store(baddr, merged, StoreKind::I8);
            }
        }
    }

    fn emit_bitfield_store(&mut self, addr: ValueId, bf: BitFieldInfo, val: ValueId) {
        if bf.bit_width == 0 {
            return;
        }
        let total_bytes = self.m.typed.types.size_of(bf.backing) as usize;
        if self.m.typed.types.int_info(bf.backing).is_none()
            || total_bytes > 8
            || bf.is_bigendian
            || bf.bit_lo.saturating_add(bf.bit_width) > 64
        {
            self.emit_wide_bitfield_store(addr, bf, val, total_bytes);
            return;
        }
        let lk = load_kind_for(&self.m.typed.types, bf.backing);
        let sk = store_kind_for(&self.m.typed.types, bf.backing);
        let cur = self.b.load(addr, lk);
        let mask = if bf.bit_width >= 64 {
            u64::MAX
        } else {
            (1u64 << bf.bit_width) - 1
        };
        let clear = !(mask << bf.bit_lo);
        let cleared = self.b.binop_imm(BinOp::And, cur, clear as i64);
        let trimmed = self.b.binop_imm(BinOp::And, val, mask as i64);
        let positioned = if bf.bit_lo == 0 {
            trimmed
        } else {
            self.b.binop_imm(BinOp::Shl, trimmed, i64::from(bf.bit_lo))
        };
        let merged = self.b.binop(BinOp::Or, cleared, positioned);
        self.b.store(addr, merged, sk);
    }

    fn emit_wide_bitfield_store(
        &mut self,
        addr: ValueId,
        bf: BitFieldInfo,
        val: ValueId,
        total_bytes: usize,
    ) {
        let is_arr = self.m.typed.types.array_info(bf.backing).is_some();
        for seg in wide_bitfield_segments(bf, total_bytes, is_arr) {
            if seg.in_val_sh >= 64 {
                continue;
            }
            let baddr = if seg.mem_byte == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, seg.mem_byte as i64)
            };
            let shifted = if seg.in_val_sh == 0 {
                val
            } else {
                self.b.binop_imm(BinOp::Shru, val, i64::from(seg.in_val_sh))
            };
            let part = self.b.binop_imm(BinOp::And, shifted, seg.seg_mask as i64);
            if seg.seg_w == 8 {
                self.b.store(baddr, part, StoreKind::I8);
            } else {
                let cur = self.b.load(baddr, LoadKind::U8);
                let clear = (!(seg.seg_mask << seg.in_byte_sh)) & 0xff;
                let cleared = self.b.binop_imm(BinOp::And, cur, clear as i64);
                let positioned = if seg.in_byte_sh == 0 {
                    part
                } else {
                    self.b
                        .binop_imm(BinOp::Shl, part, i64::from(seg.in_byte_sh))
                };
                let merged = self.b.binop(BinOp::Or, cleared, positioned);
                self.b.store(baddr, merged, StoreKind::I8);
            }
        }
    }

    fn emit_unary(&mut self, op: TypedUnaryOp, sub: &TypedExpr, ty: TypeId) -> ValueId {
        let v = self.emit_scalar_expr(sub);
        if self.terminated {
            return 0;
        }
        match op {
            TypedUnaryOp::Neg => {
                if let Some(fb) = self.m.typed.types.float_bits(ty) {
                    if fb == 16 {
                        self.b.binop_imm(BinOp::Xor, v, 0x8000)
                    } else {
                        let r = self.b.fneg(v);
                        if fb == 32 { self.b.mark_f32(r) } else { r }
                    }
                } else {
                    let r = self.b.neg(v);
                    self.truncate_to_type(r, ty)
                }
            }
            TypedUnaryOp::BitNot => {
                let r = self.b.binop_imm(BinOp::Xor, v, -1);
                self.truncate_to_type(r, ty)
            }
            TypedUnaryOp::LogNot => {
                if self.m.typed.types.is_half_float(sub.ty) {
                    let mag = self.b.binop_imm(BinOp::And, v, 0x7fff);
                    self.b.binop_imm(BinOp::Eq, mag, 0)
                } else {
                    self.b.binop_imm(BinOp::Eq, v, 0)
                }
            }
        }
    }

    fn emit_binary(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        res_ty: TypeId,
    ) -> ValueId {
        if matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr) {
            return self.emit_short_circuit(op == BinaryOp::LogAnd, lhs, rhs);
        }
        if self.m.typed.types.is_int128(lhs.ty) {
            return self.emit_i128_cmp(op, lhs, rhs);
        }
        if self.m.typed.types.is_vector(lhs.ty) {
            return self.emit_vector_cmp(op, lhs, rhs);
        }
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            let lhs_is_seq_or_any = self.m.typed.types.is_slice(lhs.ty)
                || self.m.typed.types.array_info(lhs.ty).is_some()
                || lhs.ty == TypeId::ANY
                || self.m.typed.types.is_interface(lhs.ty);
            if lhs_is_seq_or_any && self.m.typed.types.is_aggregate(rhs.ty) {
                let a_addr = self.emit_operand_addr(lhs, rhs);
                if self.terminated {
                    return 0;
                }
                let b_addr = self.emit_aggregate_addr(rhs);
                if self.terminated {
                    return 0;
                }
                return self.emit_eq_addrs(a_addr, b_addr, lhs.ty, op == BinaryOp::Ne);
            }
        }
        let lv = self.emit_scalar_expr(lhs);
        if self.terminated {
            return 0;
        }
        let rv = self.emit_scalar_expr(rhs);
        if self.terminated {
            return 0;
        }
        self.emit_scalar_binop_vals(op, lv, rv, lhs.ty, res_ty)
    }

    pub(crate) fn emit_eq_addrs(
        &mut self,
        a_addr: ValueId,
        b_addr: ValueId,
        ty: TypeId,
        negate: bool,
    ) -> ValueId {
        self.emit_eq_addrs_rec(a_addr, b_addr, ty, negate, 0)
    }

    fn emit_eq_addrs_rec(
        &mut self,
        a_addr: ValueId,
        b_addr: ValueId,
        ty: TypeId,
        negate: bool,
        depth: u32,
    ) -> ValueId {
        if depth >= 32 {
            return self.b.imm(i64::from(!negate));
        }
        let eq = if let Some(&eq_fid) = self.m.typed.eq_overloads.get(&ty) {
            self.emit_eq_overload_call(eq_fid, a_addr, b_addr, ty)
        } else if self
            .m
            .typed
            .types
            .can_memcmp_eq(ty, &|t| self.m.typed.eq_overloads.contains_key(&t))
        {
            if self.m.typed.types.is_aggregate(ty) {
                let sz = self.m.typed.types.size_of(ty);
                self.emit_bytes_eq_addrs(a_addr, b_addr, sz, false)
            } else {
                let av = self.emit_load_scalar(a_addr, ty);
                let bv = self.emit_load_scalar(b_addr, ty);
                self.b.binop(BinOp::Eq, av, bv)
            }
        } else {
            let kind = self.m.typed.types.get(ty).kind.clone();
            match kind {
                TypeKind::Distinct { inner, .. } => {
                    return self.emit_eq_addrs_rec(a_addr, b_addr, inner, negate, depth + 1);
                }
                TypeKind::Enum(el) => {
                    return self.emit_eq_addrs_rec(a_addr, b_addr, el.backing, negate, depth + 1);
                }
                TypeKind::Bitstruct(bl) => {
                    return self.emit_eq_addrs_rec(a_addr, b_addr, bl.backing, negate, depth + 1);
                }
                TypeKind::Float { .. } => {
                    let av = self.emit_load_scalar(a_addr, ty);
                    let bv = self.emit_load_scalar(b_addr, ty);
                    self.emit_scalar_binop_vals(BinaryOp::Eq, av, bv, ty, TypeId::BOOL)
                }
                TypeKind::Int { bits: 128, .. } => {
                    self.emit_i128_cmp_addrs(BinaryOp::Eq, a_addr, b_addr, ty)
                }
                TypeKind::Slice(elem_ty) => {
                    self.emit_slice_eq_addrs(a_addr, b_addr, elem_ty, false)
                }
                TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } => {
                    self.emit_counted_elem_eq(a_addr, b_addr, elem, len)
                }
                TypeKind::Any | TypeKind::Interface(_) => {
                    let psz = self.m.ptr_size() as i64;
                    let ptr_lk = self.m.ptr_load_kind();
                    let a_ptr = self.b.load(a_addr, ptr_lk);
                    let a_tid_addr = self.b.binop_imm(BinOp::Add, a_addr, psz);
                    let a_tid = self.b.load(a_tid_addr, ptr_lk);
                    let b_ptr = self.b.load(b_addr, ptr_lk);
                    let b_tid_addr = self.b.binop_imm(BinOp::Add, b_addr, psz);
                    let b_tid = self.b.load(b_tid_addr, ptr_lk);
                    let peq = self.b.binop(BinOp::Eq, a_ptr, b_ptr);
                    let teq = self.b.binop(BinOp::Eq, a_tid, b_tid);
                    self.b.binop(BinOp::And, peq, teq)
                }
                TypeKind::Struct(sl) if !sl.is_union => {
                    let mut all_eq = self.b.imm(1);
                    for f in &sl.fields {
                        let fa = if f.offset == 0 {
                            a_addr
                        } else {
                            self.b.binop_imm(BinOp::Add, a_addr, f.offset as i64)
                        };
                        let fb = if f.offset == 0 {
                            b_addr
                        } else {
                            self.b.binop_imm(BinOp::Add, b_addr, f.offset as i64)
                        };
                        let feq = self.emit_eq_addrs_rec(fa, fb, f.ty, false, depth + 1);
                        all_eq = self.b.binop(BinOp::And, all_eq, feq);
                    }
                    all_eq
                }
                _ => {
                    let sz = self.m.typed.types.size_of(ty);
                    self.emit_bytes_eq_addrs(a_addr, b_addr, sz, false)
                }
            }
        };
        if negate {
            self.b.binop_imm(BinOp::Eq, eq, 0)
        } else {
            eq
        }
    }

    fn emit_counted_elem_eq(
        &mut self,
        a_base: ValueId,
        b_base: ValueId,
        elem_ty: TypeId,
        len: u64,
    ) -> ValueId {
        if len == 0 {
            return self.b.imm(1);
        }
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        if len <= 4 {
            let mut all_eq = self.b.imm(1);
            for i in 0..len {
                let off = (i as i64) * esz;
                let ea = if off == 0 {
                    a_base
                } else {
                    self.b.binop_imm(BinOp::Add, a_base, off)
                };
                let eb = if off == 0 {
                    b_base
                } else {
                    self.b.binop_imm(BinOp::Add, b_base, off)
                };
                let eq = self.emit_eq_addrs(ea, eb, elem_ty, false);
                all_eq = self.b.binop(BinOp::And, all_eq, eq);
            }
            return all_eq;
        }
        let len_v = self.b.imm(len as i64);
        self.emit_elem_loop_eq(a_base, b_base, len_v, elem_ty)
    }

    fn emit_elem_loop_eq(
        &mut self,
        a_base: ValueId,
        b_base: ValueId,
        len_v: ValueId,
        elem_ty: TypeId,
    ) -> ValueId {
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        let res_slot = self.b.alloc_synthetic_local();
        let idx_slot = self.b.alloc_synthetic_local();
        let one = self.b.imm(1);
        let zero = self.b.imm(0);
        self.b.store_local(res_slot, one, StoreKind::I8);
        self.b.store_local(idx_slot, zero, StoreKind::I64);

        let hdr_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let step_bb = self.b.new_block();
        let fail_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.jmp(hdr_bb);

        self.b.switch_to(hdr_bb);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let cond = self.b.binop(BinOp::Ult, i, len_v);
        self.b.branch_nonzero(cond, body_bb, done_bb);

        self.b.switch_to(body_bb);
        let i_cur = self.b.load_local(idx_slot, LoadKind::I64);
        let off = if esz == 1 {
            i_cur
        } else {
            self.b.binop_imm(BinOp::Mul, i_cur, esz)
        };
        let ea = self.b.binop(BinOp::Add, a_base, off);
        let eb = self.b.binop(BinOp::Add, b_base, off);
        let eq = self.emit_eq_addrs(ea, eb, elem_ty, false);
        self.b.branch_nonzero(eq, step_bb, fail_bb);

        self.b.switch_to(step_bb);
        let i_next_in = self.b.load_local(idx_slot, LoadKind::I64);
        let i_next = self.b.binop_imm(BinOp::Add, i_next_in, 1);
        self.b.store_local(idx_slot, i_next, StoreKind::I64);
        self.b.jmp(hdr_bb);

        self.b.switch_to(fail_bb);
        let fz = self.b.imm(0);
        self.b.store_local(res_slot, fz, StoreKind::I8);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        self.b.load_local(res_slot, LoadKind::U8)
    }

    /// A private ABI copy lives until this call returns. Its source
    /// address can escape and must keep its own lifetime.
    fn copy_by_value_arg(
        &mut self,
        addr: ValueId,
        ty: TypeId,
        by_ref_copies: &mut Vec<i64>,
    ) -> ValueId {
        let sz = self.m.typed.types.size_of(ty) as i64;
        let al = self.m.typed.types.align_of(ty).max(1) as i64;
        let copy_al = if matches!(self.m.target, Target::PeX64(_)) {
            al.max(16)
        } else {
            al
        };
        let slot = self.b.alloc_synthetic_struct(sz.max(1), copy_al);
        let dst = self.b.local_addr(slot);
        if sz > 0 {
            self.b.mcpy(dst, addr, sz, al as u32);
        }
        by_ref_copies.push(slot);
        dst
    }

    pub(crate) fn emit_eq_overload_call(
        &mut self,
        eq_fid: FnId,
        a_addr: ValueId,
        b_addr: ValueId,
        elem_ty: TypeId,
    ) -> ValueId {
        let pc = self.m.fn_ent_pcs[&eq_fid];
        let ptys: Vec<TypeId> = self
            .m
            .typed
            .fns
            .iter()
            .find(|f| f.id == eq_fid)
            .map(|f| {
                f.params
                    .iter()
                    .map(|lid| f.locals[lid.0 as usize].ty)
                    .collect()
            })
            .unwrap_or_default();
        let mut call_args = Vec::with_capacity(2);
        let mut fp_mask = FpMask::EMPTY;
        let mut widths = ArgWidths::default();
        let mut low_word_mask = 0u64;
        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        let mut by_ref_copies = Vec::new();
        let ptr_w = self.m.ptr_size() as u32;
        for (i, &addr) in [a_addr, b_addr].iter().enumerate() {
            let pty = ptys.get(i).copied().unwrap_or(TypeId::VOID_PTR);
            if self.m.typed.types.is_aggregate(pty) {
                let mut arg_addr = addr;
                widths.set(i, ptr_w);
                if c3_passes_by_reference(&self.m.typed.types, self.m.target, pty, false) {
                    arg_addr = self.copy_by_value_arg(addr, pty, &mut by_ref_copies);
                } else if let Some(desc) =
                    c3_param_agg_desc(&self.m.typed.types, self.m.target, pty)
                {
                    let d_idx = self.b.intern_agg_desc(desc);
                    if arg_aggs.len() <= i {
                        arg_aggs.resize(i + 1, None);
                    }
                    arg_aggs[i] = Some(d_idx);
                }
                call_args.push(arg_addr);
            } else if self.m.typed.types.ptr_elem(pty) == Some(elem_ty)
                || (self.m.typed.types.is_ptr(pty) && !self.m.typed.types.is_ptr(elem_ty))
            {
                widths.set(i, ptr_w);
                call_args.push(addr);
            } else {
                let sv = self.emit_load_scalar(addr, pty);
                if let Some(fb) = self.m.typed.types.float_bits(pty)
                    && fb >= 32
                {
                    fp_mask.set(i);
                    widths.set(i, u32::from(fb / 8));
                } else {
                    let bytes = self.m.typed.types.size_of(pty).clamp(1, 8) as u32;
                    widths.set(i, bytes);
                    if bytes <= 4 {
                        low_word_mask |= 1u64 << i;
                    }
                }
                call_args.push(sv);
            }
        }
        let call = self
            .b
            .call(pc, call_args, 2, false, fp_mask, CallConv::Target);
        self.b.set_call_arg_widths(call, widths);
        self.b.set_call_ret_type_tag(
            call,
            Some(
                (crate::badc_codegen::types::Ty::Char as i64)
                    | crate::badc_codegen::types::UNSIGNED_BIT,
            ),
        );
        if low_word_mask != 0 {
            self.b.set_call_low_word_args(call, low_word_mask);
        }
        if arg_aggs.iter().any(Option::is_some) {
            arg_aggs.resize(2, None);
            self.b.set_call_arg_aggs(call, arg_aggs);
        }
        for slot in by_ref_copies {
            self.b.lifetime_end(slot);
        }
        self.b.binop_imm(BinOp::Ne, call, 0)
    }

    pub(crate) fn emit_slice_eq_addrs(
        &mut self,
        a_addr: ValueId,
        b_addr: ValueId,
        elem_ty: TypeId,
        negate: bool,
    ) -> ValueId {
        let psz = self.m.ptr_size() as i64;
        let ptr_w = self.m.ptr_size() as u32;
        let ptr_lk = self.m.ptr_load_kind();
        let res_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(res_slot, zero, StoreKind::I8);

        let a_ptr = self.b.load(a_addr, ptr_lk);
        let a_len_addr = self.b.binop_imm(BinOp::Add, a_addr, psz);
        let a_len = self.b.load(a_len_addr, ptr_lk);
        let b_ptr = self.b.load(b_addr, ptr_lk);
        let b_len_addr = self.b.binop_imm(BinOp::Add, b_addr, psz);
        let b_len = self.b.load(b_len_addr, ptr_lk);

        let len_eq = self.b.binop(BinOp::Eq, a_len, b_len);
        let check_empty_bb = self.b.new_block();
        let cmp_bytes_bb = self.b.new_block();
        let set_true_bb = self.b.new_block();
        let done_bb = self.b.new_block();

        self.b.branch_nonzero(len_eq, check_empty_bb, done_bb);

        self.b.switch_to(check_empty_bb);
        self.b.branch_nonzero(a_len, cmp_bytes_bb, set_true_bb);

        self.b.switch_to(set_true_bb);
        let one = self.b.imm(1);
        self.b.store_local(res_slot, one, StoreKind::I8);
        self.b.jmp(done_bb);

        self.b.switch_to(cmp_bytes_bb);
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        if esz == 0 {
            let one = self.b.imm(1);
            self.b.store_local(res_slot, one, StoreKind::I8);
            self.b.jmp(done_bb);
        } else if self
            .m
            .typed
            .types
            .can_memcmp_eq(elem_ty, &|t| self.m.typed.eq_overloads.contains_key(&t))
        {
            let bytes = if esz == 1 {
                a_len
            } else {
                self.b.binop_imm(BinOp::Mul, a_len, esz)
            };
            let mut w = ArgWidths::default();
            w.set(0, ptr_w);
            w.set(1, ptr_w);
            w.set(2, ptr_w);
            let call = self.m.emit_named_c_call(
                &mut self.b,
                "memcmp",
                &[TypeId::VOID_PTR, TypeId::VOID_PTR, TypeId::USZ],
                TypeId::INT,
                false,
                alloc::vec![a_ptr, b_ptr, bytes],
                FpMask::EMPTY,
                Some(w),
            );
            let eq = self.b.binop_imm(BinOp::Eq, call, 0);
            self.b.store_local(res_slot, eq, StoreKind::I8);
            self.b.jmp(done_bb);
        } else {
            let eq = self.emit_elem_loop_eq(a_ptr, b_ptr, a_len, elem_ty);
            self.b.store_local(res_slot, eq, StoreKind::I8);
            self.b.jmp(done_bb);
        }

        self.b.switch_to(done_bb);
        let v = self.b.load_local(res_slot, LoadKind::U8);
        if negate {
            self.b.binop_imm(BinOp::Eq, v, 0)
        } else {
            v
        }
    }

    fn emit_bytes_eq_addrs(
        &mut self,
        a_addr: ValueId,
        b_addr: ValueId,
        size: u64,
        negate: bool,
    ) -> ValueId {
        if size == 0 {
            return self.b.imm(i64::from(!negate));
        }
        let ptr_w = self.m.ptr_size() as u32;
        let len = self.b.imm(size as i64);
        let mut w = ArgWidths::default();
        w.set(0, ptr_w);
        w.set(1, ptr_w);
        w.set(2, ptr_w);
        let call = self.m.emit_named_c_call(
            &mut self.b,
            "memcmp",
            &[TypeId::VOID_PTR, TypeId::VOID_PTR, TypeId::USZ],
            TypeId::INT,
            false,
            alloc::vec![a_addr, b_addr, len],
            FpMask::EMPTY,
            Some(w),
        );
        let op = if negate { BinOp::Ne } else { BinOp::Eq };
        self.b.binop_imm(op, call, 0)
    }

    pub(crate) fn emit_scalar_binop_vals(
        &mut self,
        op: BinaryOp,
        lv: ValueId,
        rv: ValueId,
        op_ty: TypeId,
        res_ty: TypeId,
    ) -> ValueId {
        if let Some(fk) = self.m.typed.types.float_kind(op_ty) {
            if fk.is_half() {
                let lf = self.emit_half_to_f32(lv, fk.is_bfloat());
                let rf = self.emit_half_to_f32(rv, fk.is_bfloat());
                let res_fk = self.m.typed.types.float_kind(res_ty);
                let out_ty = if res_fk.is_some() {
                    TypeId::FLOAT
                } else {
                    res_ty
                };
                let r = self.emit_scalar_binop_vals(op, lf, rf, TypeId::FLOAT, out_ty);
                return if let Some(rfk) = res_fk
                    && rfk.is_half()
                {
                    self.emit_f32_to_half(r, rfk.is_bfloat())
                } else {
                    r
                };
            }
            let fb = fk.bits();
            if op == BinaryOp::Mod {
                let is_f32 = fb == 32;
                let q = self.b.binop(BinOp::Fdiv, lv, rv);
                let q = if is_f32 { self.b.mark_f32(q) } else { q };
                let intr = if is_f32 {
                    Intrinsic::Truncf
                } else {
                    Intrinsic::Trunc
                };
                let t = self.b.intrinsic(intr as i64, alloc::vec![q]);
                let t = if is_f32 { self.b.mark_f32(t) } else { t };
                let prod = self.b.binop(BinOp::Fmul, t, rv);
                let prod = if is_f32 { self.b.mark_f32(prod) } else { prod };
                let r = self.b.binop(BinOp::Fsub, lv, prod);
                return if is_f32 { self.b.mark_f32(r) } else { r };
            }
            let bop = match op {
                BinaryOp::Add => BinOp::Fadd,
                BinaryOp::Sub => BinOp::Fsub,
                BinaryOp::Mul => BinOp::Fmul,
                BinaryOp::Div => BinOp::Fdiv,
                BinaryOp::Eq => BinOp::Feq,
                BinaryOp::Ne => BinOp::Fne,
                BinaryOp::Lt => BinOp::Flt,
                BinaryOp::Le => BinOp::Fle,
                BinaryOp::Gt => BinOp::Fgt,
                BinaryOp::Ge => BinOp::Fge,
                _ => BinOp::Fadd,
            };
            let r = self.b.binop(bop, lv, rv);
            if fb == 32 && self.m.typed.types.float_bits(res_ty) == Some(32) {
                return self.b.mark_f32(r);
            }
            return r;
        }
        let unsigned = self
            .m
            .typed
            .types
            .int_info(op_ty)
            .is_some_and(|(_, signed)| !signed)
            || self.m.typed.types.is_ptr(op_ty)
            || op_ty == TypeId::FAULT
            || op_ty == TypeId::TYPEID;
        let bop = match op {
            BinaryOp::Add => BinOp::Add,
            BinaryOp::Sub => BinOp::Sub,
            BinaryOp::Mul => BinOp::Mul,
            BinaryOp::Div => {
                if unsigned {
                    BinOp::Divu
                } else {
                    BinOp::Div
                }
            }
            BinaryOp::Mod => {
                if unsigned {
                    BinOp::Modu
                } else {
                    BinOp::Mod
                }
            }
            BinaryOp::Shl => BinOp::Shl,
            BinaryOp::Shr => {
                if unsigned {
                    BinOp::Shru
                } else {
                    BinOp::Shr
                }
            }
            BinaryOp::BitAnd => BinOp::And,
            BinaryOp::BitOr => BinOp::Or,
            BinaryOp::BitXor => BinOp::Xor,
            BinaryOp::Eq => BinOp::Eq,
            BinaryOp::Ne => BinOp::Ne,
            BinaryOp::Lt => {
                if unsigned {
                    BinOp::Ult
                } else {
                    BinOp::Lt
                }
            }
            BinaryOp::Le => {
                if unsigned {
                    BinOp::Ule
                } else {
                    BinOp::Le
                }
            }
            BinaryOp::Gt => {
                if unsigned {
                    BinOp::Ugt
                } else {
                    BinOp::Gt
                }
            }
            BinaryOp::Ge => {
                if unsigned {
                    BinOp::Uge
                } else {
                    BinOp::Ge
                }
            }
            BinaryOp::LogAnd
            | BinaryOp::LogOr
            | BinaryOp::CtConcat
            | BinaryOp::CtAnd
            | BinaryOp::CtOr => unreachable!(),
        };
        let raw = self.b.binop(bop, lv, rv);
        if matches!(
            op,
            BinaryOp::Add
                | BinaryOp::Sub
                | BinaryOp::Mul
                | BinaryOp::Div
                | BinaryOp::Mod
                | BinaryOp::Shl
                | BinaryOp::BitAnd
                | BinaryOp::BitOr
                | BinaryOp::BitXor
        ) {
            self.truncate_to_type(raw, res_ty)
        } else {
            raw
        }
    }

    fn emit_short_circuit(&mut self, is_and: bool, lhs: &TypedExpr, rhs: &TypedExpr) -> ValueId {
        let slot = self.b.alloc_synthetic_local();
        let lv = self.emit_scalar_expr(lhs);
        if self.terminated {
            return 0;
        }
        let rhs_bb = self.b.new_block();
        let short_bb = self.b.new_block();
        let merge_bb = self.b.new_block();
        if is_and {
            self.b.branch_nonzero(lv, rhs_bb, short_bb);
        } else {
            self.b.branch_nonzero(lv, short_bb, rhs_bb);
        }
        self.b.switch_to(short_bb);
        let sval = self.b.imm(i64::from(!is_and));
        self.b.store_local(slot, sval, StoreKind::I8);
        self.b.jmp(merge_bb);
        self.b.switch_to(rhs_bb);
        self.terminated = false;
        let rv = self.emit_scalar_expr(rhs);
        if !self.terminated {
            let rb = self.b.binop_imm(BinOp::Ne, rv, 0);
            self.b.store_local(slot, rb, StoreKind::I8);
            self.b.jmp(merge_bb);
        }
        self.b.switch_to(merge_bb);
        self.terminated = false;
        self.b.load_local(slot, LoadKind::U8)
    }

    fn emit_cast(&mut self, sub: &TypedExpr, from: TypeId, to: TypeId) -> ValueId {
        if to == TypeId::VOID {
            if self.m.typed.types.is_aggregate(sub.ty) {
                let _ = self.emit_aggregate_to_temp(sub);
            } else {
                let _ = self.emit_scalar_expr(sub);
            }
            if self.terminated {
                return 0;
            }
            return self.b.imm(0);
        }
        let uf_raw = self.m.typed.types.underlying_repr(from);
        let ut_raw = self.m.typed.types.underlying_repr(to);
        if self.m.typed.types.is_ptr(ut_raw)
            && (self.m.typed.types.is_slice(uf_raw)
                || uf_raw == TypeId::ANY
                || self.m.typed.types.is_interface(uf_raw))
        {
            let addr = self.emit_aggregate_addr(sub);
            if self.terminated {
                return 0;
            }
            return self.b.load(addr, self.m.ptr_load_kind());
        }
        if self.m.typed.types.is_bool(ut_raw) {
            if self.m.typed.types.is_slice(uf_raw) {
                let addr = self.emit_aggregate_addr(sub);
                if self.terminated {
                    return 0;
                }
                let len_addr = self.b.binop_imm(BinOp::Add, addr, self.m.ptr_size() as i64);
                let len = self.b.load(len_addr, self.m.ptr_load_kind());
                return self.b.binop_imm(BinOp::Ne, len, 0);
            }
            if uf_raw == TypeId::ANY || self.m.typed.types.is_interface(uf_raw) {
                let addr = self.emit_aggregate_addr(sub);
                if self.terminated {
                    return 0;
                }
                let ptr = self.b.load(addr, self.m.ptr_load_kind());
                return self.b.binop_imm(BinOp::Ne, ptr, 0);
            }
            if self.m.typed.types.is_aggregate(uf_raw) {
                let addr = self.emit_aggregate_addr(sub);
                if self.terminated {
                    return 0;
                }
                let sz = self.m.typed.types.size_of(uf_raw) as i64;
                if sz == 0 {
                    return self.b.imm(0);
                }
                let mut acc = self.b.load(addr, LoadKind::U8);
                for off in 1..sz {
                    let p = self.b.binop_imm(BinOp::Add, addr, off);
                    let b = self.b.load(p, LoadKind::U8);
                    acc = self.b.binop(BinOp::Or, acc, b);
                }
                return self.b.binop_imm(BinOp::Ne, acc, 0);
            }
        }
        if self.m.typed.types.is_int128(from) {
            if self.m.typed.types.is_float(to) {
                return self.emit_cast_from_i128_to_fp(sub, from, to);
            }
            let addr = self.emit_aggregate_addr(sub);
            if self.terminated {
                return 0;
            }
            let lo = self.b.load(addr, LoadKind::I64);
            if self
                .m
                .typed
                .types
                .is_bool(self.m.typed.types.underlying_repr(to))
            {
                let hi_addr = self.b.binop_imm(BinOp::Add, addr, 8);
                let hi = self.b.load(hi_addr, LoadKind::I64);
                let both = self.b.binop(BinOp::Or, lo, hi);
                return self.b.binop_imm(BinOp::Ne, both, 0);
            }
            return self.truncate_to_type(lo, to);
        }
        let v = self.emit_scalar_expr(sub);
        if self.terminated {
            return 0;
        }
        self.emit_scalar_cast_val(v, from, to)
    }

    pub(crate) fn emit_scalar_cast_val(&mut self, v: ValueId, from: TypeId, to: TypeId) -> ValueId {
        let uf = self.m.typed.types.underlying_repr(from);
        let ut = self.m.typed.types.underlying_repr(to);
        if uf == ut {
            return v;
        }
        if self.m.typed.types.is_bool(ut) {
            if let Some(fk) = self.m.typed.types.float_kind(uf) {
                if fk.is_half() {
                    let mag = self.b.binop_imm(BinOp::And, v, 0x7fff);
                    return self.b.binop_imm(BinOp::Ne, mag, 0);
                }
                let z = self.emit_zero_scalar(uf);
                return self.b.binop(BinOp::Fne, v, z);
            }
            return self.b.binop_imm(BinOp::Ne, v, 0);
        }
        use crate::c3::float16::FloatKind;
        match (
            self.m.typed.types.float_kind(uf),
            self.m.typed.types.float_kind(ut),
        ) {
            (Some(sf), Some(tf)) if sf == tf => return v,
            (Some(FloatKind::F32), Some(FloatKind::F64)) => return self.b.fp_widen_to_f64(v),
            (Some(FloatKind::F64), Some(FloatKind::F32)) => return self.b.fp_narrow_to_f32(v),
            (Some(sf), Some(FloatKind::F32)) if sf.is_half() => {
                return self.emit_half_to_f32(v, sf.is_bfloat());
            }
            (Some(sf), Some(FloatKind::F64)) if sf.is_half() => {
                let f32_v = self.emit_half_to_f32(v, sf.is_bfloat());
                return self.b.fp_widen_to_f64(f32_v);
            }
            (Some(FloatKind::F32), Some(tf)) if tf.is_half() => {
                return self.emit_f32_to_half(v, tf.is_bfloat());
            }
            (Some(FloatKind::F64), Some(tf)) if tf.is_half() => {
                return self.emit_f64_to_half(v, tf.is_bfloat());
            }
            (Some(sf), Some(tf)) if sf.is_half() && tf.is_half() => {
                let f32_v = self.emit_half_to_f32(v, sf.is_bfloat());
                return self.emit_f32_to_half(f32_v, tf.is_bfloat());
            }
            (Some(sf), None) => {
                let v64 = if sf.is_half() {
                    let f32_v = self.emit_half_to_f32(v, sf.is_bfloat());
                    self.b.fp_widen_to_f64(f32_v)
                } else if sf == FloatKind::F32 {
                    self.b.fp_widen_to_f64(v)
                } else {
                    v
                };
                let target = self.m.typed.types.int_info(ut);
                if target == Some((32, true)) {
                    return self.b.fp_to_fitting_int(v64);
                }
                let unsigned = target.is_some_and(|(_, s)| !s);
                let kind = if unsigned {
                    FpCastKind::UFpToInt
                } else {
                    FpCastKind::FpToInt
                };
                let iv = self.b.fp_cast(kind, v64);
                return self.truncate_to_type(iv, ut);
            }
            (None, Some(tf)) => {
                let unsigned = self.m.typed.types.int_info(uf).is_some_and(|(_, s)| !s)
                    || self.m.typed.types.is_bool(uf);
                let v_ext = self.truncate_to_type(v, uf);
                if tf != FloatKind::F64 {
                    return self.emit_int64_to_fp_exact(v_ext, !unsigned, tf);
                }
                let kind = if unsigned {
                    FpCastKind::UIntToFp
                } else {
                    FpCastKind::IntToFp
                };
                return self.b.fp_cast(kind, v_ext);
            }
            _ => {}
        }
        self.truncate_to_type(v, ut)
    }

    fn emit_bitcast_scalar(&mut self, sub: &TypedExpr, to: TypeId) -> ValueId {
        let dst_sz = self.m.typed.types.size_of(to) as i64;
        let src_sz = self.m.typed.types.size_of(sub.ty) as i64;
        if self.m.typed.types.is_aggregate(sub.ty) {
            let src = self.emit_aggregate_addr(sub);
            if self.terminated {
                return 0;
            }
            if src_sz >= dst_sz {
                return self.emit_load_scalar(src, to);
            }
            let slot = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(slot, z, StoreKind::I64);
            let addr = self.b.local_addr(slot);
            if src_sz > 0 {
                self.b.mcpy(addr, src, src_sz.min(8), 1);
            }
            return self.emit_load_scalar(addr, to);
        }
        let v = self.emit_scalar_expr(sub);
        if self.terminated {
            return 0;
        }
        let slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(slot, z, StoreKind::I64);
        let sk = store_kind_for(&self.m.typed.types, sub.ty);
        self.b.store_local(slot, v, sk);
        let addr = self.b.local_addr(slot);
        self.emit_load_scalar(addr, to)
    }

    /// The value of a call returning `ty` in a register. The register's
    /// bits past the result's width are unspecified (the System V x86-64
    /// psABI, AAPCS64 "Result Return", and the Microsoft x64 convention), so
    /// an integer narrower than 64 bits is extended and a `bool` keeps the
    /// low byte its truth value is defined in.
    fn call_result(&mut self, res: ValueId, ty: TypeId) -> ValueId {
        if self.m.typed.types.is_bool(ty) {
            return self.b.binop_imm(BinOp::And, res, 0xff);
        }
        self.truncate_to_type(res, ty)
    }

    pub(crate) fn truncate_to_type(&mut self, v: ValueId, ty: TypeId) -> ValueId {
        match self.m.typed.types.int_info(ty) {
            Some((8, true)) => self.b.extend(v, LoadKind::I8),
            Some((8, false)) => self.b.binop_imm(BinOp::And, v, 0xff),
            Some((16, true)) => self.b.extend(v, LoadKind::I16),
            Some((16, false)) => self.b.binop_imm(BinOp::And, v, 0xffff),
            Some((32, true)) => self.b.extend(v, LoadKind::I32),
            Some((32, false)) => self.b.binop_imm(BinOp::And, v, 0xffff_ffff),
            _ => v,
        }
    }

    pub(crate) fn emit_float_imm(&mut self, val: f64, bits: u8) -> ValueId {
        if bits == 32 {
            self.b.imm_f32((val as f32).to_bits())
        } else {
            let raw = self.b.imm(val.to_bits() as i64);
            self.b.fp_cast(FpCastKind::BitsFp, raw)
        }
    }

    fn emit_inc_dec(&mut self, target: &TypedExpr, delta: i64, is_post: bool) -> ValueId {
        let ty = target.ty;
        if let TypedExprKind::Field {
            base,
            offset,
            bitfield: Some(bf),
            member: _,
        } = &target.kind
        {
            let base_addr = self.emit_lvalue_addr(base);
            if self.terminated {
                return 0;
            }
            let addr = if *offset == 0 {
                base_addr
            } else {
                self.b.binop_imm(BinOp::Add, base_addr, *offset as i64)
            };
            let old = self.emit_bitfield_load(addr, *bf, ty);
            let added = self.b.binop_imm(BinOp::Add, old, delta);
            let new = self.truncate_to_type(added, ty);
            self.emit_bitfield_store(addr, *bf, new);
            let new_masked = if is_post {
                old
            } else {
                self.emit_bitfield_load(addr, *bf, ty)
            };
            return new_masked;
        }
        let fkind = self.m.typed.types.float_kind(ty);
        let step = if let Some(elem) = self.m.typed.types.ptr_elem(ty) {
            delta * (self.m.typed.types.size_of(elem).max(1) as i64)
        } else {
            delta
        };
        let sk = store_kind_for(&self.m.typed.types, ty);
        if let TypedExprKind::Local(lid) = target.kind {
            let slot = self.local_slots[lid.0 as usize];
            let lk = load_kind_for(&self.m.typed.types, ty);
            let mut old = self.b.load_local(slot, lk);
            let new = if let Some(fk) = fkind {
                if fk.is_half() {
                    let of = self.emit_half_to_f32(old, fk.is_bfloat());
                    let fd = self.emit_float_imm(delta as f64, 32);
                    let s = self.b.binop(BinOp::Fadd, of, fd);
                    let s = self.b.mark_f32(s);
                    self.emit_f32_to_half(s, fk.is_bfloat())
                } else {
                    let fb = fk.bits();
                    if fb == 32 {
                        old = self.b.mark_f32(old);
                    }
                    let fd = self.emit_float_imm(delta as f64, fb);
                    let s = self.b.binop(BinOp::Fadd, old, fd);
                    if fb == 32 { self.b.mark_f32(s) } else { s }
                }
            } else {
                let added = self.b.binop_imm(BinOp::Add, old, step);
                self.truncate_to_type(added, ty)
            };
            self.b.store_local(slot, new, sk);
            return if is_post { old } else { new };
        }
        let addr = self.emit_lvalue_addr(target);
        if self.terminated {
            return 0;
        }
        let old = self.emit_load_scalar(addr, ty);
        let new = if let Some(fk) = fkind {
            if fk.is_half() {
                let of = self.emit_half_to_f32(old, fk.is_bfloat());
                let fd = self.emit_float_imm(delta as f64, 32);
                let s = self.b.binop(BinOp::Fadd, of, fd);
                let s = self.b.mark_f32(s);
                self.emit_f32_to_half(s, fk.is_bfloat())
            } else {
                let fb = fk.bits();
                let fd = self.emit_float_imm(delta as f64, fb);
                let s = self.b.binop(BinOp::Fadd, old, fd);
                if fb == 32 { self.b.mark_f32(s) } else { s }
            }
        } else {
            let added = self.b.binop_imm(BinOp::Add, old, step);
            self.truncate_to_type(added, ty)
        };
        self.b.store(addr, new, sk);
        if is_post { old } else { new }
    }

    fn emit_ternary_scalar(
        &mut self,
        cond: &TypedExpr,
        then_expr: &TypedExpr,
        else_expr: &TypedExpr,
        ty: TypeId,
    ) -> ValueId {
        let slot = self.b.alloc_synthetic_local();
        let sk = store_kind_for(&self.m.typed.types, ty);
        let lk = load_kind_for(&self.m.typed.types, ty);
        let c = self.emit_scalar_expr(cond);
        if self.terminated {
            return 0;
        }
        let tbb = self.b.new_block();
        let ebb = self.b.new_block();
        let mbb = self.b.new_block();
        self.b.branch_nonzero(c, tbb, ebb);
        self.b.switch_to(tbb);
        self.terminated = false;
        let tv = self.emit_scalar_expr(then_expr);
        let then_term = self.terminated;
        if !then_term {
            self.b.store_local(slot, tv, sk);
            self.b.jmp(mbb);
        }
        self.b.switch_to(ebb);
        self.terminated = false;
        let ev = self.emit_scalar_expr(else_expr);
        let else_term = self.terminated;
        if !else_term {
            self.b.store_local(slot, ev, sk);
            self.b.jmp(mbb);
        }
        if then_term && else_term {
            self.b.switch_to(mbb);
            self.b.unreachable();
            self.terminated = true;
            return 0;
        }
        self.b.switch_to(mbb);
        self.terminated = false;
        let v = self.b.load_local(slot, lk);
        if self.m.typed.types.float_bits(ty) == Some(32) {
            self.b.mark_f32(v)
        } else {
            v
        }
    }

    fn emit_call(
        &mut self,
        callee: &Callee,
        args: &[TypedExpr],
        ret_ty: TypeId,
        out_dst: Option<ValueId>,
    ) -> ValueId {
        enum CallDispatch {
            Direct(usize),
            ExternLibc(i64),
            Indirect(ValueId),
        }

        let (dispatch, param_tys, is_variadic): (CallDispatch, Vec<TypeId>, bool) = match callee {
            Callee::Direct(fid) => {
                let pc = self.m.fn_ent_pcs[fid];
                let f = self
                    .m
                    .typed
                    .fns
                    .iter()
                    .find(|f| f.id == *fid)
                    .expect("direct fn");
                let ptys = f
                    .params
                    .iter()
                    .map(|lid| f.locals[lid.0 as usize].ty)
                    .collect();
                (CallDispatch::Direct(pc), ptys, false)
            }
            Callee::Extern(fid) => {
                let ef = self
                    .m
                    .typed
                    .extern_fns
                    .iter()
                    .find(|e| e.id == *fid)
                    .expect("extern fn")
                    .clone();
                let d = if let Some(&placeholder_pc) = self.m.extern_fn_pcs.get(fid) {
                    CallDispatch::Direct(placeholder_pc)
                } else {
                    CallDispatch::ExternLibc(self.m.binding_map[&ef.link_name])
                };
                (d, ef.params, ef.is_variadic)
            }
            Callee::Indirect(fptr) => {
                let target = self.emit_scalar_expr(fptr);
                if self.terminated {
                    return 0;
                }
                let base_ty = self.m.typed.types.unwrap_distinct(fptr.ty);
                let (ptys, variadic) = match &self.m.typed.types.get(base_ty).kind {
                    TypeKind::FnPtr {
                        params, variadic, ..
                    } => (params.clone(), *variadic),
                    _ => (args.iter().map(|a| a.ty).collect(), false),
                };
                (CallDispatch::Indirect(target), ptys, variadic)
            }
        };

        let ret_abi = c3_return_abi(&self.m.typed.types, self.m.target, ret_ty);
        let ret_is_fp = matches!(ret_abi, C3ReturnAbi::Scalar)
            && self
                .m
                .typed
                .types
                .float_bits(ret_ty)
                .is_some_and(|b| b >= 32);
        let ret_is_f32 = matches!(ret_abi, C3ReturnAbi::Scalar)
            && self.m.typed.types.float_bits(ret_ty) == Some(32);

        let ptr_w = self.m.ptr_size() as u32;
        let mut call_args = Vec::new();
        let mut fp_mask = FpMask::EMPTY;
        let mut widths = ArgWidths::default();
        let mut extra_widths: Vec<u8> = Vec::new();
        let mut low_word_mask = 0u64;
        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        let mut by_ref_copies = Vec::new();
        let mut ret_slot: Option<i64> = None;
        let mut ret_agg_idx: Option<u32> = None;

        if ret_abi.is_out_ptr() {
            let sz = self.m.typed.types.size_of(ret_ty).max(1) as i64;
            let al = self.m.typed.types.align_of(ret_ty).max(1) as i64;
            let slot = self.b.alloc_synthetic_struct(sz, al);
            ret_slot = Some(slot);
            widths.set(0, ptr_w);
            call_args.push(self.b.local_addr(slot));
        } else if let Some(desc) = ret_abi.agg_desc() {
            let ridx = self.b.intern_agg_desc(desc.clone());
            let slot = self
                .b
                .alloc_synthetic_struct(desc.size.max(1) as i64, desc.align.max(1) as i64);
            ret_agg_idx = Some(ridx);
            ret_slot = Some(slot);
        }

        let shift = usize::from(ret_abi.is_out_ptr());
        let fixed_declared = param_tys.len();
        for (i, a) in args.iter().enumerate() {
            let arg_pos = shift + i;
            let is_vararg = is_variadic && i >= fixed_declared;
            let expected_ty = param_tys.get(i).copied().unwrap_or(a.ty);
            if self.m.typed.types.is_aggregate(expected_ty) {
                let mut addr = self.emit_aggregate_addr(a);
                if self.terminated {
                    return 0;
                }
                if arg_pos < 64 {
                    widths.set(arg_pos, ptr_w);
                } else {
                    extra_widths.push(ptr_w as u8);
                }
                if c3_passes_by_reference(
                    &self.m.typed.types,
                    self.m.target,
                    expected_ty,
                    is_vararg,
                ) {
                    addr = self.copy_by_value_arg(addr, expected_ty, &mut by_ref_copies);
                } else if let Some(desc) = if self.m.target.is_wasm() && is_vararg {
                    Some(super::abi::build_agg_desc(
                        &self.m.typed.types,
                        self.m.target,
                        expected_ty,
                    ))
                } else {
                    c3_param_agg_desc(&self.m.typed.types, self.m.target, expected_ty)
                } {
                    // Snapshot lvalue aggregates before later arguments can mutate them.
                    if i + 1 < args.len()
                        && matches!(
                            a.kind,
                            TypedExprKind::Local(_)
                                | TypedExprKind::Global(_)
                                | TypedExprKind::Deref(_)
                                | TypedExprKind::Field { .. }
                                | TypedExprKind::Index { .. }
                        )
                    {
                        let sz = self.m.typed.types.size_of(expected_ty) as i64;
                        let al = self.m.typed.types.align_of(expected_ty).max(1) as i64;
                        let cslot = self.b.alloc_synthetic_struct(sz.max(1), al);
                        let cdst = self.b.local_addr(cslot);
                        if sz > 0 {
                            self.b.mcpy(cdst, addr, sz, al as u32);
                        }
                        addr = cdst;
                    }
                    let d_idx = self.b.intern_agg_desc(desc);
                    if arg_aggs.len() <= arg_pos {
                        arg_aggs.resize(arg_pos + 1, None);
                    }
                    arg_aggs[arg_pos] = Some(d_idx);
                }
                call_args.push(addr);
            } else {
                let mut sv = self.emit_scalar_expr(a);
                if self.terminated {
                    return 0;
                }
                if is_vararg && let Some(fk) = self.m.typed.types.float_kind(a.ty) {
                    if fk.is_half() {
                        let f32_v = self.emit_half_to_f32(sv, fk.is_bfloat());
                        sv = self.b.fp_widen_to_f64(f32_v);
                    } else if fk == crate::c3::float16::FloatKind::F32 {
                        sv = self.b.fp_widen_to_f64(sv);
                    }
                    fp_mask.set(arg_pos);
                    if arg_pos < 64 {
                        widths.set(arg_pos, 8);
                    } else {
                        extra_widths.push(8);
                    }
                } else if let Some(fb) = self.m.typed.types.float_bits(expected_ty)
                    && fb >= 32
                {
                    fp_mask.set(arg_pos);
                    let bytes = u32::from(fb / 8);
                    if arg_pos < 64 {
                        widths.set(arg_pos, bytes);
                    } else {
                        extra_widths.push(bytes as u8);
                    }
                } else {
                    let mut bytes = self.m.typed.types.size_of(expected_ty).clamp(1, 8) as u32;
                    if is_vararg && bytes < 4 {
                        bytes = 4;
                    }
                    if arg_pos < 64 {
                        widths.set(arg_pos, bytes);
                    } else {
                        extra_widths.push(bytes as u8);
                    }
                    if !is_vararg && bytes <= 4 && arg_pos < 64 {
                        low_word_mask |= 1u64 << arg_pos;
                    }
                }
                call_args.push(sv);
            }
        }

        let total_args = call_args.len();
        let fixed = shift
            + if is_variadic {
                fixed_declared.min(args.len())
            } else {
                args.len()
            };

        let res = match dispatch {
            CallDispatch::Direct(pc) => {
                self.b
                    .call(pc, call_args, fixed, ret_is_fp, fp_mask, CallConv::Target)
            }
            CallDispatch::ExternLibc(bidx) => self.b.call_ext(bidx, call_args, fp_mask, ret_is_fp),
            CallDispatch::Indirect(target) => self.b.call_indirect(
                target,
                call_args,
                is_variadic,
                fixed,
                ret_is_fp,
                fp_mask,
                CallConv::Target,
            ),
        };
        self.b.set_call_arg_widths(res, widths);
        if !extra_widths.is_empty() {
            self.b.set_call_extra_arg_widths(res, extra_widths);
        }
        if is_variadic {
            self.b.set_call_variadic(res, fixed);
        }
        if ret_ty == TypeId::VOID || ret_abi.is_out_ptr() {
            self.b
                .set_call_ret_type_tag(res, Some(crate::badc_codegen::types::void_ty()));
        } else if matches!(ret_abi, C3ReturnAbi::Scalar)
            && let Some(tag) = super::c5_type_tag(&self.m.typed.types, ret_ty)
        {
            self.b.set_call_ret_type_tag(res, Some(tag));
        }
        if low_word_mask != 0 {
            self.b.set_call_low_word_args(res, low_word_mask);
        }
        if !arg_aggs.is_empty() {
            if arg_aggs.len() < total_args {
                arg_aggs.resize(total_args, None);
            }
            self.b.set_call_arg_aggs(res, arg_aggs);
        }
        if let (Some(ridx), Some(rslot)) = (ret_agg_idx, ret_slot) {
            self.b.set_call_ret_agg(res, ridx, rslot);
        } else if let Some(oslot) = ret_slot {
            self.b.set_call_out_slot(res, oslot);
        }
        for slot in by_ref_copies {
            self.b.lifetime_end(slot);
        }

        if let Some(rslot) = ret_slot {
            let raddr = self.b.local_addr(rslot);
            if let Some(dst) = out_dst {
                let sz = self.m.typed.types.size_of(ret_ty) as i64;
                let al = self.m.typed.types.align_of(ret_ty).max(1) as u32;
                if sz > 0 {
                    self.b.mcpy(dst, raddr, sz, al);
                }
                dst
            } else {
                raddr
            }
        } else if ret_is_f32 {
            self.b.mark_f32(res)
        } else {
            self.call_result(res, ret_ty)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_interface_call(
        &mut self,
        receiver: &TypedExpr,
        args: &[TypedExpr],
        iface_param_tys: &[TypeId],
        method_hash: u64,
        targets: &[(u64, crate::c3::hir::FnId, u64)],
        is_optional: bool,
        on_miss: Option<&crate::c3::hir::TypedStmt>,
        ret_ty: TypeId,
        out_dst: Option<ValueId>,
    ) -> ValueId {
        let recv_addr = self.emit_aggregate_addr(receiver);
        if self.terminated {
            return 0;
        }
        let psz = self.m.ptr_size() as i64;
        let ptr_lk = self.m.ptr_load_kind();
        let self_ptr = self.b.load(recv_addr, ptr_lk);
        let tid_addr = self.b.binop_imm(BinOp::Add, recv_addr, psz);
        let tid = self.b.load(tid_addr, ptr_lk);
        let ptr_slot = self.b.alloc_synthetic_local();
        let tid_slot = self.b.alloc_synthetic_local();
        self.b.store_local(ptr_slot, self_ptr, StoreKind::I64);
        self.b.store_local(tid_slot, tid, StoreKind::I64);

        // Evaluate arguments once into temp slots so dispatch branches never re-evaluate them.
        let mut arg_slots: Vec<(i64, TypeId, bool)> = Vec::with_capacity(args.len());
        for a in args {
            if self.m.typed.types.is_aggregate(a.ty) {
                let sz = self.m.typed.types.size_of(a.ty).max(1) as i64;
                let al = self.m.typed.types.align_of(a.ty).max(1) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                let dst = self.b.local_addr(slot);
                self.emit_store_expr_to_addr(a, dst, a.ty);
                if self.terminated {
                    return 0;
                }
                arg_slots.push((slot, a.ty, true));
            } else {
                let v = self.emit_scalar_expr(a);
                if self.terminated {
                    return 0;
                }
                let slot = self.b.alloc_synthetic_local();
                let sk = store_kind_for(&self.m.typed.types, a.ty);
                self.b.store_local(slot, v, sk);
                arg_slots.push((slot, a.ty, false));
            }
        }

        let ret_is_agg = ret_ty != TypeId::VOID && self.m.typed.types.is_aggregate(ret_ty);
        let agg_out_dst = if ret_is_agg {
            if let Some(d) = out_dst {
                Some(d)
            } else {
                let sz = self.m.typed.types.size_of(ret_ty).max(1) as i64;
                let al = self.m.typed.types.align_of(ret_ty).max(1) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                Some(self.b.local_addr(slot))
            }
        } else {
            None
        };
        let scalar_ret_slot = if ret_ty != TypeId::VOID && !ret_is_agg {
            let slot = self.b.alloc_synthetic_local();
            let z = self.emit_zero_scalar(ret_ty);
            let sk = store_kind_for(&self.m.typed.types, ret_ty);
            self.b.store_local(slot, z, sk);
            Some(slot)
        } else {
            None
        };

        let done_bb = self.b.new_block();
        for &(concrete_tid, fid, offset) in targets {
            let tv = self.b.load_local(tid_slot, LoadKind::I64);
            let cmp = self.b.binop_imm(BinOp::Eq, tv, concrete_tid as i64);
            let hit_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_nonzero(cmp, hit_bb, next_bb);
            self.b.switch_to(hit_bb);
            let raw_sp = self.b.load_local(ptr_slot, LoadKind::I64);
            let sp = if offset == 0 {
                raw_sp
            } else {
                self.b.binop_imm(BinOp::Add, raw_sp, offset as i64)
            };
            let r = self.emit_direct_interface_target(fid, sp, &arg_slots, ret_ty, agg_out_dst);
            if let Some(rslot) = scalar_ret_slot {
                let sk = store_kind_for(&self.m.typed.types, ret_ty);
                self.b.store_local(rslot, r, sk);
            }
            self.b.jmp(done_bb);
            self.b.switch_to(next_bb);
        }

        // Open-world cross-TU fallback: walk the linker-merged weak `__c3_iface_head` registry.
        let head_ptr_slot = self.m.ensure_iface_head_ptr_slot();
        let want_tid = self.b.load_local(tid_slot, LoadKind::I64);
        let xored = self.b.binop_imm(BinOp::Xor, want_tid, method_hash as i64);
        let want_key = self
            .b
            .binop_imm(BinOp::Mul, xored, 0x9e3779b97f4a7c15u64 as i64);
        let key_slot = self.b.alloc_synthetic_local();
        self.b.store_local(key_slot, want_key, StoreKind::I64);

        let ptr_cell = self.b.imm_data(head_ptr_slot);
        let head_addr = self.b.load(ptr_cell, ptr_lk);
        let first_node = self.b.load(head_addr, ptr_lk);
        let cur_slot = self.b.alloc_synthetic_local();
        self.b.store_local(cur_slot, first_node, StoreKind::I64);

        let loop_bb = self.b.new_block();
        let check_bb = self.b.new_block();
        let hit_dyn_bb = self.b.new_block();
        let step_bb = self.b.new_block();
        let miss_bb = self.b.new_block();
        self.b.jmp(loop_bb);

        self.b.switch_to(loop_bb);
        let cur = self.b.load_local(cur_slot, LoadKind::I64);
        self.b.branch_nonzero(cur, check_bb, miss_bb);

        self.b.switch_to(check_bb);
        let cur_k = self.b.load(cur, LoadKind::I64);
        let wk = self.b.load_local(key_slot, LoadKind::I64);
        let k_eq = self.b.binop(BinOp::Eq, cur_k, wk);
        self.b.branch_nonzero(k_eq, hit_dyn_bb, step_bb);

        self.b.switch_to(hit_dyn_bb);
        let fn_addr = self.b.binop_imm(BinOp::Add, cur, 8);
        let fn_ptr = self.b.load(fn_addr, LoadKind::I64);
        let off_addr = self.b.binop_imm(BinOp::Add, cur, 16);
        let off_val = self.b.load(off_addr, LoadKind::I64);
        let raw_sp = self.b.load_local(ptr_slot, LoadKind::I64);
        let adj_sp = self.b.binop(BinOp::Add, raw_sp, off_val);
        let mut dyn_param_tys = alloc::vec![TypeId::VOID_PTR];
        dyn_param_tys.extend_from_slice(iface_param_tys);
        let dyn_r = self.emit_interface_target(
            None,
            Some(fn_ptr),
            &dyn_param_tys,
            adj_sp,
            &arg_slots,
            ret_ty,
            agg_out_dst,
        );
        if let Some(rslot) = scalar_ret_slot {
            let sk = store_kind_for(&self.m.typed.types, ret_ty);
            self.b.store_local(rslot, dyn_r, sk);
        }
        self.b.jmp(done_bb);

        self.b.switch_to(step_bb);
        let next_addr = self.b.binop_imm(BinOp::Add, cur, 24);
        let next_node = self.b.load(next_addr, LoadKind::I64);
        self.b.store_local(cur_slot, next_node, StoreKind::I64);
        self.b.jmp(loop_bb);

        self.b.switch_to(miss_bb);
        if is_optional {
            if let Some(d) = agg_out_dst {
                let sz = self.m.typed.types.size_of(ret_ty) as i64;
                let al = self.m.typed.types.align_of(ret_ty).max(1) as u32;
                if sz > 0 {
                    self.b.mzero(d, sz, al);
                }
            }
            self.b.jmp(done_bb);
        } else {
            if let Some(miss_stmt) = on_miss {
                self.terminated = false;
                self.emit_stmt(miss_stmt);
            }
            if !self.terminated {
                self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
            }
            self.terminated = false;
        }
        self.b.switch_to(done_bb);

        if let Some(d) = agg_out_dst {
            d
        } else if let Some(rslot) = scalar_ret_slot {
            let lk = load_kind_for(&self.m.typed.types, ret_ty);
            let v = self.b.load_local(rslot, lk);
            if self.m.typed.types.float_bits(ret_ty) == Some(32) {
                self.b.mark_f32(v)
            } else {
                v
            }
        } else {
            self.b.imm(0)
        }
    }

    pub(crate) fn emit_direct_interface_target(
        &mut self,
        fid: crate::c3::hir::FnId,
        self_ptr: ValueId,
        arg_slots: &[(i64, TypeId, bool)],
        ret_ty: TypeId,
        out_dst: Option<ValueId>,
    ) -> ValueId {
        let pc = self.m.fn_ent_pcs[&fid];
        let param_tys: Vec<TypeId> = self
            .m
            .typed
            .fns
            .iter()
            .find(|f| f.id == fid)
            .map(|f| {
                f.params
                    .iter()
                    .map(|lid| f.locals[lid.0 as usize].ty)
                    .collect()
            })
            .unwrap_or_default();
        self.emit_interface_target(
            Some(pc),
            None,
            &param_tys,
            self_ptr,
            arg_slots,
            ret_ty,
            out_dst,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_interface_target(
        &mut self,
        direct_pc: Option<usize>,
        indirect_fn_ptr: Option<ValueId>,
        param_tys: &[TypeId],
        self_ptr: ValueId,
        arg_slots: &[(i64, TypeId, bool)],
        ret_ty: TypeId,
        out_dst: Option<ValueId>,
    ) -> ValueId {
        let ret_abi = c3_return_abi(&self.m.typed.types, self.m.target, ret_ty);
        let ret_is_fp = matches!(ret_abi, C3ReturnAbi::Scalar)
            && self
                .m
                .typed
                .types
                .float_bits(ret_ty)
                .is_some_and(|b| b >= 32);
        let ret_is_f32 = matches!(ret_abi, C3ReturnAbi::Scalar)
            && self.m.typed.types.float_bits(ret_ty) == Some(32);

        let ptr_w = self.m.ptr_size() as u32;
        let mut call_args = Vec::new();
        let mut fp_mask = FpMask::EMPTY;
        let mut widths = ArgWidths::default();
        let mut extra_widths: Vec<u8> = Vec::new();
        let mut low_word_mask = 0u64;
        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        let mut by_ref_copies = Vec::new();
        let mut ret_slot: Option<i64> = None;
        let mut ret_agg_idx: Option<u32> = None;

        if ret_abi.is_out_ptr() {
            let sz = self.m.typed.types.size_of(ret_ty).max(1) as i64;
            let al = self.m.typed.types.align_of(ret_ty).max(1) as i64;
            let slot = self.b.alloc_synthetic_struct(sz, al);
            ret_slot = Some(slot);
            widths.set(0, ptr_w);
            call_args.push(self.b.local_addr(slot));
        } else if let Some(desc) = ret_abi.agg_desc() {
            let ridx = self.b.intern_agg_desc(desc.clone());
            let slot = self
                .b
                .alloc_synthetic_struct(desc.size.max(1) as i64, desc.align.max(1) as i64);
            ret_agg_idx = Some(ridx);
            ret_slot = Some(slot);
        }

        let shift = usize::from(ret_abi.is_out_ptr());

        // Param 0: `self` (either `&self` pointer or `self` by value).
        if let Some(&p0_ty) = param_tys.first() {
            let arg_pos = shift;
            if self.m.typed.types.is_aggregate(p0_ty) {
                let mut addr = self_ptr;
                widths.set(arg_pos, ptr_w);
                if c3_passes_by_reference(&self.m.typed.types, self.m.target, p0_ty, false) {
                    addr = self.copy_by_value_arg(addr, p0_ty, &mut by_ref_copies);
                } else if let Some(desc) =
                    c3_param_agg_desc(&self.m.typed.types, self.m.target, p0_ty)
                {
                    let d_idx = self.b.intern_agg_desc(desc);
                    arg_aggs.resize(arg_pos + 1, None);
                    arg_aggs[arg_pos] = Some(d_idx);
                }
                call_args.push(addr);
            } else if self.m.typed.types.is_ptr(p0_ty) {
                widths.set(arg_pos, ptr_w);
                call_args.push(self_ptr);
            } else {
                let sv = self.emit_load_scalar(self_ptr, p0_ty);
                if let Some(fb) = self.m.typed.types.float_bits(p0_ty)
                    && fb >= 32
                {
                    fp_mask.set(arg_pos);
                    widths.set(arg_pos, u32::from(fb / 8));
                } else {
                    let bytes = self.m.typed.types.size_of(p0_ty).clamp(1, 8) as u32;
                    widths.set(arg_pos, bytes);
                    if bytes <= 4 && arg_pos < 64 {
                        low_word_mask |= 1u64 << arg_pos;
                    }
                }
                call_args.push(sv);
            }
        }

        // Remaining method arguments.
        for (i, &(slot, aty, is_agg)) in arg_slots.iter().enumerate() {
            let arg_pos = shift + 1 + i;
            let expected_ty = param_tys.get(i + 1).copied().unwrap_or(aty);
            if is_agg || self.m.typed.types.is_aggregate(expected_ty) {
                let mut addr = self.b.local_addr(slot);
                if arg_pos < 64 {
                    widths.set(arg_pos, ptr_w);
                } else {
                    extra_widths.push(ptr_w as u8);
                }
                if c3_passes_by_reference(&self.m.typed.types, self.m.target, expected_ty, false) {
                    addr = self.copy_by_value_arg(addr, expected_ty, &mut by_ref_copies);
                } else if let Some(desc) =
                    c3_param_agg_desc(&self.m.typed.types, self.m.target, expected_ty)
                {
                    let d_idx = self.b.intern_agg_desc(desc);
                    if arg_aggs.len() <= arg_pos {
                        arg_aggs.resize(arg_pos + 1, None);
                    }
                    arg_aggs[arg_pos] = Some(d_idx);
                }
                call_args.push(addr);
            } else {
                let lk = load_kind_for(&self.m.typed.types, expected_ty);
                let mut sv = self.b.load_local(slot, lk);
                if let Some(fb) = self.m.typed.types.float_bits(expected_ty)
                    && fb >= 32
                {
                    if fb == 32 {
                        sv = self.b.mark_f32(sv);
                    }
                    fp_mask.set(arg_pos);
                    let bytes = u32::from(fb / 8);
                    if arg_pos < 64 {
                        widths.set(arg_pos, bytes);
                    } else {
                        extra_widths.push(bytes as u8);
                    }
                } else {
                    let bytes = self.m.typed.types.size_of(expected_ty).clamp(1, 8) as u32;
                    if arg_pos < 64 {
                        widths.set(arg_pos, bytes);
                    } else {
                        extra_widths.push(bytes as u8);
                    }
                    if bytes <= 4 && arg_pos < 64 {
                        low_word_mask |= 1u64 << arg_pos;
                    }
                }
                call_args.push(sv);
            }
        }

        let total_args = call_args.len();
        let res = if let Some(pc) = direct_pc {
            self.b.call(
                pc,
                call_args,
                total_args,
                ret_is_fp,
                fp_mask,
                CallConv::Target,
            )
        } else {
            self.b.call_indirect(
                indirect_fn_ptr.expect("interface indirect fn ptr"),
                call_args,
                false,
                total_args,
                ret_is_fp,
                fp_mask,
                CallConv::Target,
            )
        };
        self.b.set_call_arg_widths(res, widths);
        if !extra_widths.is_empty() {
            self.b.set_call_extra_arg_widths(res, extra_widths);
        }
        if ret_ty == TypeId::VOID || ret_abi.is_out_ptr() {
            self.b
                .set_call_ret_type_tag(res, Some(crate::badc_codegen::types::void_ty()));
        } else if matches!(ret_abi, C3ReturnAbi::Scalar)
            && let Some(tag) = super::c5_type_tag(&self.m.typed.types, ret_ty)
        {
            self.b.set_call_ret_type_tag(res, Some(tag));
        }
        if low_word_mask != 0 {
            self.b.set_call_low_word_args(res, low_word_mask);
        }
        if !arg_aggs.is_empty() {
            if arg_aggs.len() < total_args {
                arg_aggs.resize(total_args, None);
            }
            self.b.set_call_arg_aggs(res, arg_aggs);
        }
        if let (Some(ridx), Some(rslot)) = (ret_agg_idx, ret_slot) {
            self.b.set_call_ret_agg(res, ridx, rslot);
        } else if let Some(oslot) = ret_slot {
            self.b.set_call_out_slot(res, oslot);
        }
        for slot in by_ref_copies {
            self.b.lifetime_end(slot);
        }

        if let Some(rslot) = ret_slot {
            let raddr = self.b.local_addr(rslot);
            if let Some(dst) = out_dst {
                let sz = self.m.typed.types.size_of(ret_ty) as i64;
                let al = self.m.typed.types.align_of(ret_ty).max(1) as u32;
                if sz > 0 {
                    self.b.mcpy(dst, raddr, sz, al);
                }
                dst
            } else {
                raddr
            }
        } else if ret_is_f32 {
            self.b.mark_f32(res)
        } else {
            self.call_result(res, ret_ty)
        }
    }

    fn emit_rethrow_scalar(&mut self, opt: &TypedExpr, inner_ty: TypeId) -> ValueId {
        if !self.m.typed.types.is_optional(opt.ty) {
            return self.emit_scalar_expr(opt);
        }
        if self.m.typed.types.is_aggregate(opt.ty) {
            let oaddr = self.emit_aggregate_addr(opt);
            if self.terminated {
                return 0;
            }
            let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
            let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
            let fv = self.b.load(faddr, self.m.ptr_load_kind());
            let err_bb = self.b.new_block();
            let ok_bb = self.b.new_block();
            self.b.branch_nonzero(fv, err_bb, ok_bb);
            self.b.switch_to(err_bb);
            self.terminated = false;
            self.emit_fault_return(fv);
            self.b.switch_to(ok_bb);
            self.terminated = false;
            if inner_ty == TypeId::VOID {
                self.b.imm(0)
            } else {
                self.emit_load_scalar(oaddr, inner_ty)
            }
        } else {
            let fv = self.emit_scalar_expr(opt);
            if self.terminated {
                return 0;
            }
            let err_bb = self.b.new_block();
            let ok_bb = self.b.new_block();
            self.b.branch_nonzero(fv, err_bb, ok_bb);
            self.b.switch_to(err_bb);
            self.terminated = false;
            self.emit_fault_return(fv);
            self.b.switch_to(ok_bb);
            self.terminated = false;
            self.b.imm(0)
        }
    }

    fn emit_force_unwrap_scalar(&mut self, opt: &TypedExpr, inner_ty: TypeId) -> ValueId {
        let (fv, val_addr) = if self.m.typed.types.is_aggregate(opt.ty) {
            let oaddr = self.emit_aggregate_addr(opt);
            if self.terminated {
                return 0;
            }
            let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
            let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
            (self.b.load(faddr, self.m.ptr_load_kind()), Some(oaddr))
        } else {
            let fv = self.emit_scalar_expr(opt);
            if self.terminated {
                return 0;
            }
            (fv, None)
        };
        let err_bb = self.b.new_block();
        let ok_bb = self.b.new_block();
        self.b.branch_nonzero(fv, err_bb, ok_bb);
        self.b.switch_to(err_bb);
        self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.b.unreachable();
        self.b.switch_to(ok_bb);
        if let Some(a) = val_addr
            && inner_ty != TypeId::VOID
        {
            self.emit_load_scalar(a, inner_ty)
        } else {
            self.b.imm(0)
        }
    }

    fn emit_optional_or_scalar(
        &mut self,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        inner_ty: TypeId,
    ) -> ValueId {
        let oaddr = self.emit_aggregate_addr(lhs);
        if self.terminated {
            return 0;
        }
        let foff = self.m.typed.types.optional_fault_offset(lhs.ty) as i64;
        let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
        let fv = self.b.load(faddr, self.m.ptr_load_kind());
        if inner_ty == TypeId::VOID {
            let err_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(fv, err_bb, done_bb);
            self.b.switch_to(err_bb);
            self.terminated = false;
            if self.m.typed.types.is_aggregate(rhs.ty) {
                let _ = self.emit_aggregate_to_temp(rhs);
            } else {
                let _ = self.emit_scalar_expr(rhs);
            }
            if !self.terminated {
                self.b.jmp(done_bb);
            }
            self.b.switch_to(done_bb);
            self.terminated = false;
            return self.b.imm(0);
        }
        let slot = self.b.alloc_synthetic_local();
        let sk = store_kind_for(&self.m.typed.types, inner_ty);
        let lk = load_kind_for(&self.m.typed.types, inner_ty);
        let err_bb = self.b.new_block();
        let ok_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(fv, err_bb, ok_bb);
        self.b.switch_to(ok_bb);
        let ok_val = self.emit_load_scalar(oaddr, inner_ty);
        self.b.store_local(slot, ok_val, sk);
        self.b.jmp(done_bb);
        self.b.switch_to(err_bb);
        self.terminated = false;
        let rv = self.emit_scalar_expr(rhs);
        if !self.terminated {
            self.b.store_local(slot, rv, sk);
            self.b.jmp(done_bb);
        }
        self.b.switch_to(done_bb);
        self.terminated = false;
        let res = self.b.load_local(slot, lk);
        if self.m.typed.types.float_bits(inner_ty) == Some(32) {
            self.b.mark_f32(res)
        } else {
            res
        }
    }

    fn emit_try_bind(&mut self, local: crate::c3::hir::LocalId, opt: &TypedExpr) -> ValueId {
        let inner_ty = self.f.locals[local.0 as usize].ty;
        let slot = self.local_slots[local.0 as usize];
        let oaddr = self.emit_aggregate_addr(opt);
        if self.terminated {
            return 0;
        }
        let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
        let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
        let fv = self.b.load(faddr, self.m.ptr_load_kind());
        let ok = self.b.binop_imm(BinOp::Eq, fv, 0);
        let ok_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(ok, ok_bb, done_bb);
        self.b.switch_to(ok_bb);
        if self.m.typed.types.is_aggregate(inner_ty) {
            let dst = self.b.local_addr(slot);
            let sz = self.m.typed.types.size_of(inner_ty) as i64;
            let al = self.m.typed.types.align_of(inner_ty).max(1) as u32;
            self.b.mcpy(dst, oaddr, sz, al);
        } else {
            let v = self.emit_load_scalar(oaddr, inner_ty);
            let sk = store_kind_for(&self.m.typed.types, inner_ty);
            self.b.store_local(slot, v, sk);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        ok
    }

    fn emit_catch_bind(
        &mut self,
        local: Option<crate::c3::hir::LocalId>,
        opt: &TypedExpr,
    ) -> ValueId {
        let fv = if self.m.typed.types.is_aggregate(opt.ty) {
            let oaddr = self.emit_aggregate_addr(opt);
            if self.terminated {
                return 0;
            }
            let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
            let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
            self.b.load(faddr, self.m.ptr_load_kind())
        } else {
            let v = self.emit_scalar_expr(opt);
            if self.terminated {
                return 0;
            }
            v
        };
        if let Some(lid) = local {
            let slot = self.local_slots[lid.0 as usize];
            self.b.store_local(slot, fv, self.m.ptr_store_kind());
        }
        self.b.binop_imm(BinOp::Ne, fv, 0)
    }

    /// The checker supplies a complete column of associated values.
    /// A missing column or owner here means the checked tree is invalid.
    fn enum_assoc_values(
        &self,
        enum_ty: TypeId,
        assoc_idx: usize,
        ev: &TypedExpr,
    ) -> Vec<(i64, ConstVal)> {
        let types = &self.m.typed.types;
        let TypeKind::Enum(layout) = &types.get(types.unwrap_distinct(enum_ty)).kind else {
            panic!(
                "internal compiler error: associated value on non-enum `{}` at {}",
                types.type_name(enum_ty),
                self.source_position(ev.span)
            );
        };
        let missing = || -> ! {
            panic!(
                "internal compiler error: missing associated value {assoc_idx} of `{}` at {}",
                types.type_name(enum_ty),
                self.source_position(ev.span)
            )
        };
        if assoc_idx >= layout.assoc_fields.len() {
            missing();
        }
        layout
            .variants
            .iter()
            .map(|v| {
                let Some(value) = v.assoc_values.get(assoc_idx) else {
                    missing()
                };
                (v.value as i64, value.clone())
            })
            .collect()
    }

    fn emit_enum_assoc(
        &mut self,
        enum_ty: TypeId,
        ev: &TypedExpr,
        assoc_idx: usize,
        res_ty: TypeId,
    ) -> ValueId {
        let val = self.emit_scalar_expr(ev);
        if self.terminated {
            return 0;
        }
        let variants = self.enum_assoc_values(enum_ty, assoc_idx, ev);
        let slot = self.b.alloc_synthetic_local();
        let sk = store_kind_for(&self.m.typed.types, res_ty);
        let lk = load_kind_for(&self.m.typed.types, res_ty);
        let zero = self.emit_zero_scalar(res_ty);
        self.b.store_local(slot, zero, sk);
        let done_bb = self.b.new_block();
        for (ordinal, av) in variants {
            let cmp = self.b.binop_imm(BinOp::Eq, val, ordinal);
            let hit = self.b.new_block();
            let next = self.b.new_block();
            self.b.branch_nonzero(cmp, hit, next);
            self.b.switch_to(hit);
            let c = self.emit_const(&av, res_ty, ev.span);
            self.b.store_local(slot, c, sk);
            self.b.jmp(done_bb);
            self.b.switch_to(next);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        let res = self.b.load_local(slot, lk);
        if self.m.typed.types.float_bits(res_ty) == Some(32) {
            self.b.mark_f32(res)
        } else {
            res
        }
    }

    fn emit_enum_assoc_agg(
        &mut self,
        enum_ty: TypeId,
        ev: &TypedExpr,
        assoc_idx: usize,
        res_ty: TypeId,
        dst: ValueId,
    ) {
        let val = self.emit_scalar_expr(ev);
        if self.terminated {
            return;
        }
        let variants = self.enum_assoc_values(enum_ty, assoc_idx, ev);
        let sz = self.m.typed.types.size_of(res_ty) as i64;
        let al = self.m.typed.types.align_of(res_ty).max(1) as u32;
        if sz > 0 {
            self.b.mzero(dst, sz, al);
        }
        let done_bb = self.b.new_block();
        for (ordinal, cv) in variants {
            let cmp = self.b.binop_imm(BinOp::Eq, val, ordinal);
            let hit = self.b.new_block();
            let next = self.b.new_block();
            self.b.branch_nonzero(cmp, hit, next);
            self.b.switch_to(hit);
            self.emit_store_const_to_addr(&cv, dst, res_ty, (sz, al), ev.span);
            self.b.jmp(done_bb);
            self.b.switch_to(next);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }
}

struct WideBitSeg {
    mem_byte: usize,
    seg_w: u32,
    in_byte_sh: u32,
    in_val_sh: u32,
    seg_mask: u64,
}

fn wide_bitfield_segments(
    bf: BitFieldInfo,
    total_bytes: usize,
    is_array_backing: bool,
) -> Vec<WideBitSeg> {
    if total_bytes == 0 || bf.bit_width == 0 {
        return Vec::new();
    }
    let lo = bf.bit_lo;
    let width = bf.bit_width.min(128);
    let Some(hi) = lo.checked_add(width) else {
        return Vec::new();
    };
    let start_byte = (lo / 8) as usize;
    if start_byte >= total_bytes {
        return Vec::new();
    }
    let end_byte = ((hi - 1) / 8) as usize;
    let mut segs = Vec::with_capacity(end_byte - start_byte + 1);
    for logical_byte in start_byte..=end_byte {
        if logical_byte >= total_bytes {
            break;
        }
        let byte_lo = (logical_byte as u32) * 8;
        let seg_lo = lo.max(byte_lo);
        let seg_hi = hi.min(byte_lo + 8);
        let seg_w = seg_hi - seg_lo;
        let bits_done = seg_lo - lo;
        let (mem_byte, in_val_sh) = if bf.is_bigendian && is_array_backing {
            (logical_byte, width - bits_done - seg_w)
        } else if bf.is_bigendian {
            (total_bytes - 1 - logical_byte, bits_done)
        } else {
            (logical_byte, bits_done)
        };
        segs.push(WideBitSeg {
            mem_byte,
            seg_w,
            in_byte_sh: seg_lo - byte_lo,
            in_val_sh,
            seg_mask: (1u64 << seg_w) - 1,
        });
    }
    segs
}

/// Whether evaluating `e` may write memory: false for reads, literals, and
/// operators over operands that write none.
fn may_write(e: &TypedExpr) -> bool {
    use TypedExprKind as K;
    match &e.kind {
        K::Const(_)
        | K::StringLit(_)
        | K::CStringLit(_)
        | K::BytesLit(_)
        | K::Local(_)
        | K::Global(_)
        | K::FnRef(_) => false,
        K::Deref(x)
        | K::AddrOf(x)
        | K::Field { base: x, .. }
        | K::SlicePtr(x)
        | K::SliceLen(x)
        | K::AnyPtr(x)
        | K::AnyTypeid(x)
        | K::Unary { expr: x, .. }
        | K::Cast { expr: x, .. }
        | K::Bitcast(x)
        | K::VectorSplat(x)
        | K::VectorSwizzle { base: x, .. }
        | K::OptionalOk(x)
        | K::OptionalErr(x)
        | K::OptionalVal(x)
        | K::OptionalFault(x)
        | K::EnumAssoc { expr: x, .. } => may_write(x),
        K::Index {
            base: a, index: b, ..
        }
        | K::SliceMake { ptr: a, len: b }
        | K::AnyMake { ptr: a, typeid: b }
        | K::Binary { lhs: a, rhs: b, .. }
        | K::OptionalOr { lhs: a, rhs: b } => may_write(a) || may_write(b),
        K::Ternary {
            cond,
            then_expr,
            else_expr,
        } => may_write(cond) || may_write(then_expr) || may_write(else_expr),
        K::StructLit { fields } => fields.iter().any(|f| may_write(&f.value)),
        K::ArrayLit(xs) => xs.iter().any(may_write),
        K::BlockExpr { stmts, value } => {
            !stmts.is_empty() || value.as_deref().is_some_and(may_write)
        }
        K::Assign { .. }
        | K::IncDec { .. }
        | K::Call { .. }
        | K::InterfaceCall { .. }
        | K::VectorSwizzleAssign { .. }
        | K::Rethrow(_)
        | K::ForceUnwrap(_)
        | K::TryBind { .. }
        | K::CatchBind { .. }
        | K::Builtin { .. } => true,
    }
}
