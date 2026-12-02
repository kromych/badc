//! Expression lowering (scalars, aggregates, 128-bit ints, optionals, calls) for C3 SSA IRgen.

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;

use super::stmt::FuncIrGen;
use super::{compute_abi_sig, load_kind_for, store_kind_for};
use crate::c3c::ast::BinaryOp;
use crate::c3c::hir::{Callee, TypedExpr, TypedExprKind, TypedUnaryOp};
use crate::c3c::types::{BitFieldInfo, ConstVal, TypeId, TypeKind};

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn emit_zero_scalar(&mut self, ty: TypeId) -> ValueId {
        if let Some(fb) = self.m.typed.types.float_bits(ty) {
            if fb == 32 {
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
        let ty = expr.ty;
        match &expr.kind {
            TypedExprKind::Const(cv) => self.emit_const(cv, ty),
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
            TypedExprKind::FnRef(fid) => {
                let pc = self.m.fn_ent_pcs[fid];
                self.b.imm_code(pc)
            }
            TypedExprKind::ExternFnRef(fid) => {
                if let Some(&placeholder_pc) = self.m.extern_fn_pcs.get(fid) {
                    self.b.imm_code(placeholder_pc)
                } else {
                    let ef = self
                        .m
                        .typed
                        .extern_fns
                        .iter()
                        .find(|e| e.id == *fid)
                        .expect("extern fn");
                    let bidx = self.m.binding_map[&ef.link_name];
                    self.b.imm_ext_code(bidx)
                }
            }
            TypedExprKind::Deref(ptr) => {
                let p = self.emit_scalar_expr(ptr);
                self.emit_load_scalar(p, ty)
            }
            TypedExprKind::AddrOf(sub) => self.emit_lvalue_addr(sub),
            TypedExprKind::Field {
                base,
                offset,
                bitfield,
            } => {
                let base_addr = self.emit_lvalue_addr(base);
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
                self.emit_load_scalar(addr, ty)
            }
            TypedExprKind::SlicePtr(s) => {
                let addr = self.emit_aggregate_addr(s);
                self.b.load(addr, LoadKind::I64)
            }
            TypedExprKind::SliceLen(s) => {
                let addr = self.emit_aggregate_addr(s);
                let len_addr = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.load(len_addr, LoadKind::I64)
            }
            TypedExprKind::AnyPtr(a) => {
                let addr = self.emit_aggregate_addr(a);
                self.b.load(addr, LoadKind::I64)
            }
            TypedExprKind::AnyTypeid(a) => {
                let addr = self.emit_aggregate_addr(a);
                let tid_addr = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.load(tid_addr, LoadKind::I64)
            }
            TypedExprKind::Unary { op, expr: sub } => self.emit_unary(*op, sub, ty),
            TypedExprKind::Binary { op, lhs, rhs } => self.emit_binary(*op, lhs, rhs, ty),
            TypedExprKind::Cast {
                expr: sub,
                from,
                to,
            } => self.emit_cast(sub, *from, *to),
            TypedExprKind::Assign { lhs, rhs } => {
                if let TypedExprKind::Field {
                    base,
                    offset,
                    bitfield: Some(bf),
                } = &lhs.kind
                {
                    let base_addr = self.emit_lvalue_addr(base);
                    let addr = if *offset == 0 {
                        base_addr
                    } else {
                        self.b.binop_imm(BinOp::Add, base_addr, *offset as i64)
                    };
                    let val = self.emit_scalar_expr(rhs);
                    self.emit_bitfield_store(addr, *bf, val);
                    return val;
                }
                if let TypedExprKind::Local(lid) = lhs.kind {
                    let slot = self.local_slots[lid.0 as usize];
                    let v = self.emit_scalar_expr(rhs);
                    let sk = store_kind_for(&self.m.typed.types, lhs.ty);
                    self.b.store_local(slot, v, sk);
                    return v;
                }
                let addr = self.emit_lvalue_addr(lhs);
                let v = self.emit_scalar_expr(rhs);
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
            TypedExprKind::OptionalOk(inner) => {
                if inner.ty != TypeId::VOID {
                    let _ = self.emit_scalar_expr(inner);
                }
                self.b.imm(0)
            }
            TypedExprKind::OptionalErr(ferr) => self.emit_scalar_expr(ferr),
            TypedExprKind::OptionalVal(opt) => {
                let addr = self.emit_aggregate_addr(opt);
                self.emit_load_scalar(addr, ty)
            }
            TypedExprKind::OptionalFault(opt) => {
                if self.m.typed.types.is_aggregate(opt.ty) {
                    let addr = self.emit_aggregate_addr(opt);
                    let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
                    let faddr = self.b.binop_imm(BinOp::Add, addr, foff);
                    self.b.load(faddr, LoadKind::I64)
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
                let res = if let Some(v) = value {
                    self.emit_scalar_expr(v)
                } else {
                    self.b.imm(0)
                };
                let _ = self.defer_scopes.pop();
                res
            }
            _ => self.b.imm(0),
        }
    }

    pub(crate) fn emit_aggregate_to_temp(&mut self, expr: &TypedExpr) -> ValueId {
        let ty = expr.ty;
        let sz = self.m.typed.types.size_of(ty).max(1) as i64;
        let al = self.m.typed.types.align_of(ty).max(1) as i64;
        let slot = self.b.alloc_synthetic_struct(sz, al);
        let dst = self.b.local_addr(slot);
        self.emit_store_expr_to_addr(expr, dst, ty);
        dst
    }

    pub(crate) fn emit_aggregate_addr(&mut self, expr: &TypedExpr) -> ValueId {
        match &expr.kind {
            TypedExprKind::Local(_)
            | TypedExprKind::Global(_)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Field { .. }
            | TypedExprKind::Index { .. } => self.emit_lvalue_addr(expr),
            _ => self.emit_aggregate_to_temp(expr),
        }
    }

    pub(crate) fn emit_store_expr_to_addr(&mut self, expr: &TypedExpr, dst: ValueId, ty: TypeId) {
        if !self.m.typed.types.is_aggregate(ty) {
            let v = self.emit_scalar_expr(expr);
            let sk = store_kind_for(&self.m.typed.types, ty);
            self.b.store(dst, v, sk);
            return;
        }
        let sz = self.m.typed.types.size_of(ty) as i64;
        let al = self.m.typed.types.align_of(ty).max(1) as u32;
        match &expr.kind {
            TypedExprKind::Const(ConstVal::Int(n)) if self.m.typed.types.is_int128(ty) => {
                let lo = self.b.imm(*n as u64 as i64);
                let hi = self.b.imm((*n >> 64) as u64 as i64);
                self.b.store(dst, lo, StoreKind::I64);
                let hi_addr = self.b.binop_imm(BinOp::Add, dst, 8);
                self.b.store(hi_addr, hi, StoreKind::I64);
            }
            TypedExprKind::Const(ConstVal::Uint(n)) if self.m.typed.types.is_int128(ty) => {
                let lo = self.b.imm(*n as u64 as i64);
                let hi = self.b.imm((*n >> 64) as u64 as i64);
                self.b.store(dst, lo, StoreKind::I64);
                let hi_addr = self.b.binop_imm(BinOp::Add, dst, 8);
                self.b.store(hi_addr, hi, StoreKind::I64);
            }
            TypedExprKind::StringLit(bytes) => {
                let off = self.m.intern_bytes(bytes, true);
                let ptr = self.b.imm_data(off);
                let len = self.b.imm(bytes.len() as i64);
                self.b.store(dst, ptr, StoreKind::I64);
                let laddr = self.b.binop_imm(BinOp::Add, dst, 8);
                self.b.store(laddr, len, StoreKind::I64);
            }
            TypedExprKind::BytesLit(bytes) => {
                let off = self.m.intern_bytes(bytes, false);
                let src = self.b.imm_data(off);
                self.b.mcpy(dst, src, bytes.len() as i64, 1);
            }
            TypedExprKind::SliceMake { ptr, len } => {
                let pv = self.emit_scalar_expr(ptr);
                let lv = self.emit_scalar_expr(len);
                self.b.store(dst, pv, StoreKind::I64);
                let laddr = self.b.binop_imm(BinOp::Add, dst, 8);
                self.b.store(laddr, lv, StoreKind::I64);
            }
            TypedExprKind::AnyMake { ptr, typeid } => {
                let pv = self.emit_scalar_expr(ptr);
                let tv = self.emit_scalar_expr(typeid);
                self.b.store(dst, pv, StoreKind::I64);
                let taddr = self.b.binop_imm(BinOp::Add, dst, 8);
                self.b.store(taddr, tv, StoreKind::I64);
            }
            TypedExprKind::StructLit { fields } => {
                self.b.mzero(dst, sz, al);
                for (off, bf, fexpr) in fields {
                    let faddr = if *off == 0 {
                        dst
                    } else {
                        self.b.binop_imm(BinOp::Add, dst, *off as i64)
                    };
                    if let Some(bfi) = bf {
                        let v = self.emit_scalar_expr(fexpr);
                        self.emit_bitfield_store(faddr, *bfi, v);
                    } else {
                        self.emit_store_expr_to_addr(fexpr, faddr, fexpr.ty);
                    }
                }
            }
            TypedExprKind::ArrayLit(elems) => {
                self.b.mzero(dst, sz, al);
                let elem_ty = self
                    .m
                    .typed
                    .types
                    .array_info(ty)
                    .map(|(e, _)| e)
                    .unwrap_or(TypeId::INT);
                let esz = self.m.typed.types.size_of(elem_ty) as i64;
                for (i, el) in elems.iter().enumerate() {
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
            TypedExprKind::Assign { lhs, rhs } => {
                let laddr = self.emit_lvalue_addr(lhs);
                self.emit_store_expr_to_addr(rhs, laddr, ty);
                if dst != laddr {
                    self.b.mcpy(dst, laddr, sz, al);
                }
            }
            TypedExprKind::OptionalOk(inner) => {
                let inner_ty = self.m.typed.types.unwrap_optional(ty);
                if inner_ty != TypeId::VOID {
                    self.emit_store_expr_to_addr(inner, dst, inner_ty);
                }
                let foff = self.m.typed.types.optional_fault_offset(ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, dst, foff);
                let zero = self.b.imm(0);
                self.b.store(faddr, zero, StoreKind::I64);
            }
            TypedExprKind::OptionalErr(ferr) => {
                let fv = self.emit_scalar_expr(ferr);
                let foff = self.m.typed.types.optional_fault_offset(ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, dst, foff);
                self.b.store(faddr, fv, StoreKind::I64);
            }
            TypedExprKind::Rethrow(opt) => {
                let oaddr = self.emit_aggregate_addr(opt);
                let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
                let fv = self.b.load(faddr, LoadKind::I64);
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
                let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
                let fv = self.b.load(faddr, LoadKind::I64);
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
                let foff = self.m.typed.types.optional_fault_offset(lhs.ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
                let fv = self.b.load(faddr, LoadKind::I64);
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
            TypedExprKind::Cast {
                expr: sub,
                from,
                to,
            } if self.m.typed.types.is_int128(*to) => {
                self.emit_cast_to_i128(sub, *from, dst);
            }
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let c = self.emit_scalar_expr(cond);
                let tbb = self.b.new_block();
                let ebb = self.b.new_block();
                let mbb = self.b.new_block();
                self.b.branch_nonzero(c, tbb, ebb);
                self.b.switch_to(tbb);
                self.terminated = false;
                self.emit_store_expr_to_addr(then_expr, dst, ty);
                if !self.terminated {
                    self.b.jmp(mbb);
                }
                self.b.switch_to(ebb);
                self.terminated = false;
                self.emit_store_expr_to_addr(else_expr, dst, ty);
                if !self.terminated {
                    self.b.jmp(mbb);
                }
                self.b.switch_to(mbb);
                self.terminated = false;
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                self.defer_scopes.push(Vec::new());
                self.emit_stmt_list(stmts);
                if let Some(v) = value {
                    self.emit_store_expr_to_addr(v, dst, ty);
                }
                let _ = self.defer_scopes.pop();
            }
            TypedExprKind::EnumAssoc {
                enum_ty,
                expr: ev,
                assoc_idx,
            } => {
                self.emit_enum_assoc_agg(*enum_ty, ev, *assoc_idx, ty, dst);
            }
            _ => {
                let src = self.emit_lvalue_addr(expr);
                self.b.mcpy(dst, src, sz, al);
            }
        }
    }

    pub(crate) fn emit_lvalue_addr(&mut self, expr: &TypedExpr) -> ValueId {
        match &expr.kind {
            TypedExprKind::Local(lid) => self.b.local_addr(self.local_slots[lid.0 as usize]),
            TypedExprKind::Global(gid) => self.emit_global_addr(*gid),
            TypedExprKind::Deref(ptr) => self.emit_scalar_expr(ptr),
            TypedExprKind::Field { base, offset, .. } => {
                let ba = self.emit_lvalue_addr(base);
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
            _ => self.emit_aggregate_to_temp(expr),
        }
    }

    fn emit_global_addr(&mut self, gid: crate::c3c::hir::GlobalId) -> ValueId {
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
        let ptr = self.emit_scalar_expr(base);
        let idx = self.emit_scalar_expr(index);
        if self.m.runtime_checks
            && let Some(limit) = bound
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

    fn emit_load_scalar(&mut self, addr: ValueId, ty: TypeId) -> ValueId {
        let lk = load_kind_for(&self.m.typed.types, ty);
        let v = self.b.load(addr, lk);
        if self.m.typed.types.float_bits(ty) == Some(32) {
            self.b.mark_f32(v)
        } else {
            v
        }
    }

    fn emit_const(&mut self, cv: &ConstVal, ty: TypeId) -> ValueId {
        match cv {
            ConstVal::Int(n) => self.b.imm(*n as i64),
            ConstVal::Uint(n) => self.b.imm(*n as u64 as i64),
            ConstVal::Bool(b) => self.b.imm(i64::from(*b)),
            ConstVal::Null => self.b.imm(0),
            ConstVal::Typeid(id) => self.b.imm(*id as i64),
            ConstVal::Fault(fid) => {
                if *fid == 0 {
                    self.b.imm(0)
                } else {
                    let off = self.m.fault_offsets[(*fid - 1) as usize];
                    self.b.imm_data(off)
                }
            }
            ConstVal::Float(f) => {
                if self.m.typed.types.float_bits(ty) == Some(32) {
                    self.b.imm_f32((*f as f32).to_bits())
                } else {
                    let bits = self.b.imm(f.to_bits() as i64);
                    self.b.fp_cast(FpCastKind::BitsFp, bits)
                }
            }
            ConstVal::String(b) => {
                let off = self.m.intern_bytes(b, true);
                self.b.imm_data(off)
            }
        }
    }

    fn emit_bitfield_load(&mut self, addr: ValueId, bf: BitFieldInfo, field_ty: TypeId) -> ValueId {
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

    fn emit_bitfield_store(&mut self, addr: ValueId, bf: BitFieldInfo, val: ValueId) {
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

    fn emit_unary(&mut self, op: TypedUnaryOp, sub: &TypedExpr, ty: TypeId) -> ValueId {
        let v = self.emit_scalar_expr(sub);
        match op {
            TypedUnaryOp::Neg => {
                if let Some(fb) = self.m.typed.types.float_bits(ty) {
                    let r = self.b.fneg(v);
                    if fb == 32 { self.b.mark_f32(r) } else { r }
                } else {
                    self.b.neg(v)
                }
            }
            TypedUnaryOp::BitNot => self.b.binop_imm(BinOp::Xor, v, -1),
            TypedUnaryOp::LogNot => self.b.binop_imm(BinOp::Eq, v, 0),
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
        let lv = self.emit_scalar_expr(lhs);
        let rv = self.emit_scalar_expr(rhs);
        let op_ty = lhs.ty;
        if let Some(fb) = self.m.typed.types.float_bits(op_ty) {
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
            BinaryOp::LogAnd | BinaryOp::LogOr => unreachable!(),
        };
        let raw = self.b.binop(bop, lv, rv);
        if matches!(
            op,
            BinaryOp::Add
                | BinaryOp::Sub
                | BinaryOp::Mul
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
        let rb = self.b.binop_imm(BinOp::Ne, rv, 0);
        self.b.store_local(slot, rb, StoreKind::I8);
        self.b.jmp(merge_bb);
        self.b.switch_to(merge_bb);
        self.terminated = false;
        self.b.load_local(slot, LoadKind::U8)
    }

    fn emit_cast(&mut self, sub: &TypedExpr, from: TypeId, to: TypeId) -> ValueId {
        if self.m.typed.types.is_int128(from) {
            let addr = self.emit_aggregate_addr(sub);
            let lo = self.b.load(addr, LoadKind::I64);
            if self.m.typed.types.is_float(to) {
                let d = self.b.fp_cast(FpCastKind::IntToFp, lo);
                return if self.m.typed.types.float_bits(to) == Some(32) {
                    self.b.fp_narrow_to_f32(d)
                } else {
                    d
                };
            }
            return self.truncate_to_type(lo, to);
        }
        let v = self.emit_scalar_expr(sub);
        let uf = self.m.typed.types.underlying_repr(from);
        let ut = self.m.typed.types.underlying_repr(to);
        if uf == ut {
            return v;
        }
        if self.m.typed.types.is_bool(ut) {
            if self.m.typed.types.is_float(uf) {
                let z = self.emit_zero_scalar(uf);
                return self.b.binop(BinOp::Fne, v, z);
            }
            return self.b.binop_imm(BinOp::Ne, v, 0);
        }
        match (
            self.m.typed.types.float_bits(uf),
            self.m.typed.types.float_bits(ut),
        ) {
            (Some(32), Some(64)) => return self.b.fp_widen_to_f64(v),
            (Some(64), Some(32)) => return self.b.fp_narrow_to_f32(v),
            (Some(fb), None) => {
                let v64 = if fb == 32 {
                    self.b.fp_widen_to_f64(v)
                } else {
                    v
                };
                let unsigned = self.m.typed.types.int_info(ut).is_some_and(|(_, s)| !s);
                let kind = if unsigned {
                    FpCastKind::UFpToInt
                } else {
                    FpCastKind::FpToInt
                };
                let iv = self.b.fp_cast(kind, v64);
                return self.truncate_to_type(iv, ut);
            }
            (None, Some(tb)) => {
                let unsigned = self.m.typed.types.int_info(uf).is_some_and(|(_, s)| !s)
                    || self.m.typed.types.is_bool(uf);
                let kind = if unsigned {
                    FpCastKind::UIntToFp
                } else {
                    FpCastKind::IntToFp
                };
                if tb == 32 {
                    return self.b.fp_cast_to_f32(kind, v);
                }
                return self.b.fp_cast(kind, v);
            }
            _ => {}
        }
        self.truncate_to_type(v, ut)
    }

    fn truncate_to_type(&mut self, v: ValueId, ty: TypeId) -> ValueId {
        match self.m.typed.types.int_info(ty) {
            Some((8, true)) => self.b.extend(v, LoadKind::I8),
            Some((8, false)) => self.b.extend(v, LoadKind::U8),
            Some((16, true)) => self.b.extend(v, LoadKind::I16),
            Some((16, false)) => self.b.extend(v, LoadKind::U16),
            Some((32, true)) => self.b.extend(v, LoadKind::I32),
            Some((32, false)) => self.b.extend(v, LoadKind::U32),
            _ => v,
        }
    }

    fn emit_inc_dec(&mut self, target: &TypedExpr, delta: i64, is_post: bool) -> ValueId {
        let ty = target.ty;
        let step = if let Some(elem) = self.m.typed.types.ptr_elem(ty) {
            delta * (self.m.typed.types.size_of(elem).max(1) as i64)
        } else {
            delta
        };
        let sk = store_kind_for(&self.m.typed.types, ty);
        if let TypedExprKind::Local(lid) = target.kind {
            let slot = self.local_slots[lid.0 as usize];
            let lk = load_kind_for(&self.m.typed.types, ty);
            let old = self.b.load_local(slot, lk);
            let added = self.b.binop_imm(BinOp::Add, old, step);
            let new = self.truncate_to_type(added, ty);
            self.b.store_local(slot, new, sk);
            return if is_post { old } else { new };
        }
        let addr = self.emit_lvalue_addr(target);
        let old = self.emit_load_scalar(addr, ty);
        let added = self.b.binop_imm(BinOp::Add, old, step);
        let new = self.truncate_to_type(added, ty);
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
        let tbb = self.b.new_block();
        let ebb = self.b.new_block();
        let mbb = self.b.new_block();
        self.b.branch_nonzero(c, tbb, ebb);
        self.b.switch_to(tbb);
        self.terminated = false;
        let tv = self.emit_scalar_expr(then_expr);
        if !self.terminated {
            self.b.store_local(slot, tv, sk);
            self.b.jmp(mbb);
        }
        self.b.switch_to(ebb);
        self.terminated = false;
        let ev = self.emit_scalar_expr(else_expr);
        if !self.terminated {
            self.b.store_local(slot, ev, sk);
            self.b.jmp(mbb);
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
        match callee {
            Callee::Direct(fid) => {
                let pc = self.m.fn_ent_pcs[fid];
                let abi = self.m.fn_abis[fid].clone();
                let (mut call_args, out_slot) = self.prepare_call_args(&abi, args, ret_ty, out_dst);
                let fixed = call_args.len();
                let res = self.b.call(
                    pc,
                    core::mem::take(&mut call_args),
                    fixed,
                    abi.ret_is_fp,
                    abi.fp_mask.clone(),
                    CallConv::Target,
                );
                self.b.set_call_arg_widths(res, abi.widths);
                self.b.set_call_low_word_args(res, abi.low_word_mask);
                if let Some(os) = out_slot {
                    self.b.set_call_out_slot(res, os);
                }
                if abi.ret_is_f32 {
                    self.b.mark_f32(res)
                } else {
                    res
                }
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
                let mut call_args = Vec::new();
                let mut fp_mask = FpMask::EMPTY;
                let mut widths = crate::c5::ir::ArgWidths::default();
                for (i, a) in args.iter().enumerate() {
                    let v = if self.m.typed.types.is_aggregate(a.ty) {
                        self.emit_aggregate_addr(a)
                    } else {
                        let mut sv = self.emit_scalar_expr(a);
                        // C variadic default argument promotion: float -> double.
                        if ef.is_variadic
                            && i >= ef.params.len()
                            && self.m.typed.types.float_bits(a.ty) == Some(32)
                        {
                            sv = self.b.fp_widen_to_f64(sv);
                            fp_mask.set(i);
                            widths.set(i, 8);
                        } else if let Some(fb) = self.m.typed.types.float_bits(a.ty) {
                            fp_mask.set(i);
                            widths.set(i, u32::from(fb / 8));
                        } else {
                            widths.set(i, self.m.typed.types.size_of(a.ty).clamp(1, 8) as u32);
                        }
                        sv
                    };
                    call_args.push(v);
                }
                let ret_is_fp = self.m.typed.types.is_float(ret_ty);
                let ret_is_f32 = self.m.typed.types.float_bits(ret_ty) == Some(32);
                let res = if let Some(&placeholder_pc) = self.m.extern_fn_pcs.get(fid) {
                    let fixed = if ef.is_variadic {
                        ef.params.len()
                    } else {
                        call_args.len()
                    };
                    let r = self.b.call(
                        placeholder_pc,
                        call_args,
                        fixed,
                        ret_is_fp,
                        fp_mask,
                        CallConv::Target,
                    );
                    self.b.set_call_arg_widths(r, widths);
                    r
                } else {
                    let bidx = self.m.binding_map[&ef.link_name];
                    let r = self.b.call_ext(bidx, call_args, fp_mask, ret_is_fp);
                    self.b.set_call_arg_widths(r, widths);
                    r
                };
                if ret_is_f32 {
                    self.b.mark_f32(res)
                } else {
                    res
                }
            }
            Callee::Indirect(fptr) => {
                let target = self.emit_scalar_expr(fptr);
                let param_tys = match &self.m.typed.types.get(fptr.ty).kind {
                    TypeKind::FnPtr { params, .. } => params.clone(),
                    _ => args.iter().map(|a| a.ty).collect(),
                };
                let abi = compute_abi_sig(&self.m.typed.types, &param_tys, ret_ty);
                let (call_args, out_slot) = self.prepare_call_args(&abi, args, ret_ty, out_dst);
                let fixed = call_args.len();
                let res = self.b.call_indirect(
                    target,
                    call_args,
                    false,
                    fixed,
                    abi.ret_is_fp,
                    abi.fp_mask.clone(),
                    CallConv::Target,
                );
                self.b.set_call_arg_widths(res, abi.widths);
                self.b.set_call_low_word_args(res, abi.low_word_mask);
                if let Some(os) = out_slot {
                    self.b.set_call_out_slot(res, os);
                }
                if abi.ret_is_f32 {
                    self.b.mark_f32(res)
                } else {
                    res
                }
            }
        }
    }

    fn prepare_call_args(
        &mut self,
        abi: &super::AbiSig,
        args: &[TypedExpr],
        ret_ty: TypeId,
        out_dst: Option<ValueId>,
    ) -> (Vec<ValueId>, Option<i64>) {
        let mut vals = Vec::new();
        let mut out_slot = None;
        if abi.ret_out_ptr {
            if let Some(d) = out_dst {
                vals.push(d);
            } else {
                let sz = self.m.typed.types.size_of(ret_ty).max(1) as i64;
                let al = self.m.typed.types.align_of(ret_ty).max(1) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                out_slot = Some(slot);
                vals.push(self.b.local_addr(slot));
            }
        }
        for a in args {
            if self.m.typed.types.is_aggregate(a.ty) {
                vals.push(self.emit_aggregate_addr(a));
            } else {
                vals.push(self.emit_scalar_expr(a));
            }
        }
        (vals, out_slot)
    }

    fn emit_rethrow_scalar(&mut self, opt: &TypedExpr, inner_ty: TypeId) -> ValueId {
        if self.m.typed.types.is_aggregate(opt.ty) {
            let oaddr = self.emit_aggregate_addr(opt);
            let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
            let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
            let fv = self.b.load(faddr, LoadKind::I64);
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
            let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
            let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
            (self.b.load(faddr, LoadKind::I64), Some(oaddr))
        } else {
            (self.emit_scalar_expr(opt), None)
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
        let slot = self.b.alloc_synthetic_local();
        let sk = store_kind_for(&self.m.typed.types, inner_ty);
        let lk = load_kind_for(&self.m.typed.types, inner_ty);
        let oaddr = self.emit_aggregate_addr(lhs);
        let foff = self.m.typed.types.optional_fault_offset(lhs.ty) as i64;
        let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
        let fv = self.b.load(faddr, LoadKind::I64);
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

    fn emit_try_bind(&mut self, local: crate::c3c::hir::LocalId, opt: &TypedExpr) -> ValueId {
        let inner_ty = self.f.locals[local.0 as usize].ty;
        let slot = self.local_slots[local.0 as usize];
        let oaddr = self.emit_aggregate_addr(opt);
        let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
        let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
        let fv = self.b.load(faddr, LoadKind::I64);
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
        local: Option<crate::c3c::hir::LocalId>,
        opt: &TypedExpr,
    ) -> ValueId {
        let fv = if self.m.typed.types.is_aggregate(opt.ty) {
            let oaddr = self.emit_aggregate_addr(opt);
            let foff = self.m.typed.types.optional_fault_offset(opt.ty) as i64;
            let faddr = self.b.binop_imm(BinOp::Add, oaddr, foff);
            self.b.load(faddr, LoadKind::I64)
        } else {
            self.emit_scalar_expr(opt)
        };
        if let Some(lid) = local {
            let slot = self.local_slots[lid.0 as usize];
            self.b.store_local(slot, fv, StoreKind::I64);
        }
        self.b.binop_imm(BinOp::Ne, fv, 0)
    }

    fn emit_enum_assoc(
        &mut self,
        enum_ty: TypeId,
        ev: &TypedExpr,
        assoc_idx: usize,
        res_ty: TypeId,
    ) -> ValueId {
        let val = self.emit_scalar_expr(ev);
        let variants = match &self.m.typed.types.get(enum_ty).kind {
            TypeKind::Enum(e) => e.variants.clone(),
            _ => return self.emit_zero_scalar(res_ty),
        };
        let slot = self.b.alloc_synthetic_local();
        let sk = store_kind_for(&self.m.typed.types, res_ty);
        let lk = load_kind_for(&self.m.typed.types, res_ty);
        let zero = self.emit_zero_scalar(res_ty);
        self.b.store_local(slot, zero, sk);
        let done_bb = self.b.new_block();
        for v in &variants {
            if let Some(av) = v.assoc_values.get(assoc_idx) {
                let cmp = self.b.binop_imm(BinOp::Eq, val, v.value as i64);
                let hit = self.b.new_block();
                let next = self.b.new_block();
                self.b.branch_nonzero(cmp, hit, next);
                self.b.switch_to(hit);
                let c = self.emit_const(av, res_ty);
                self.b.store_local(slot, c, sk);
                self.b.jmp(done_bb);
                self.b.switch_to(next);
            }
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(slot, lk)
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
        let variants = match &self.m.typed.types.get(enum_ty).kind {
            TypeKind::Enum(e) => e.variants.clone(),
            _ => return,
        };
        let done_bb = self.b.new_block();
        for v in &variants {
            if let Some(ConstVal::String(bytes)) = v.assoc_values.get(assoc_idx) {
                let cmp = self.b.binop_imm(BinOp::Eq, val, v.value as i64);
                let hit = self.b.new_block();
                let next = self.b.new_block();
                self.b.branch_nonzero(cmp, hit, next);
                self.b.switch_to(hit);
                let off = self.m.intern_bytes(bytes, true);
                let ptr = self.b.imm_data(off);
                let len = self.b.imm(bytes.len() as i64);
                self.b.store(dst, ptr, StoreKind::I64);
                let laddr = self.b.binop_imm(BinOp::Add, dst, 8);
                self.b.store(laddr, len, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(next);
            }
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        let _ = res_ty;
    }

    // ---- 128-bit integer lowering (`{ lo: u64, hi: u64 }`) ----

    fn load_i128(&mut self, expr: &TypedExpr) -> (ValueId, ValueId) {
        let addr = self.emit_aggregate_addr(expr);
        let lo = self.b.load(addr, LoadKind::I64);
        let hi_addr = self.b.binop_imm(BinOp::Add, addr, 8);
        let hi = self.b.load(hi_addr, LoadKind::I64);
        (lo, hi)
    }

    fn store_i128(&mut self, dst: ValueId, lo: ValueId, hi: ValueId) {
        self.b.store(dst, lo, StoreKind::I64);
        let hi_addr = self.b.binop_imm(BinOp::Add, dst, 8);
        self.b.store(hi_addr, hi, StoreKind::I64);
    }

    fn emit_cast_to_i128(&mut self, sub: &TypedExpr, from: TypeId, dst: ValueId) {
        if self.m.typed.types.is_int128(from) {
            let (lo, hi) = self.load_i128(sub);
            self.store_i128(dst, lo, hi);
            return;
        }
        let v = self.emit_scalar_expr(sub);
        let signed = self.m.typed.types.int_info(from).is_some_and(|(_, s)| s);
        let hi = if signed {
            self.b.binop_imm(BinOp::Shr, v, 63)
        } else {
            self.b.imm(0)
        };
        self.store_i128(dst, v, hi);
    }

    fn emit_i128_unary(&mut self, op: TypedUnaryOp, sub: &TypedExpr, dst: ValueId) {
        let (lo, hi) = self.load_i128(sub);
        match op {
            TypedUnaryOp::BitNot => {
                let nlo = self.b.binop_imm(BinOp::Xor, lo, -1);
                let nhi = self.b.binop_imm(BinOp::Xor, hi, -1);
                self.store_i128(dst, nlo, nhi);
            }
            TypedUnaryOp::Neg => {
                let zero = self.b.imm(0);
                let nlo = self.b.binop(BinOp::Sub, zero, lo);
                let borrow = self.b.binop_imm(BinOp::Ne, lo, 0);
                let t = self.b.binop(BinOp::Sub, zero, hi);
                let nhi = self.b.binop(BinOp::Sub, t, borrow);
                self.store_i128(dst, nlo, nhi);
            }
            TypedUnaryOp::LogNot => self.store_i128(dst, lo, hi),
        }
    }

    fn emit_i128_binop(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        _ty: TypeId,
        dst: ValueId,
    ) {
        let (alo, ahi) = self.load_i128(lhs);
        let (blo, bhi) = self.load_i128(rhs);
        let (rlo, rhi) = match op {
            BinaryOp::Add => {
                let lo = self.b.binop(BinOp::Add, alo, blo);
                let carry = self.b.binop(BinOp::Ult, lo, alo);
                let s = self.b.binop(BinOp::Add, ahi, bhi);
                let hi = self.b.binop(BinOp::Add, s, carry);
                (lo, hi)
            }
            BinaryOp::Sub => {
                let lo = self.b.binop(BinOp::Sub, alo, blo);
                let borrow = self.b.binop(BinOp::Ult, alo, blo);
                let s = self.b.binop(BinOp::Sub, ahi, bhi);
                let hi = self.b.binop(BinOp::Sub, s, borrow);
                (lo, hi)
            }
            BinaryOp::Mul => {
                let lo = self.b.binop(BinOp::Mul, alo, blo);
                let mh = self.b.binop(BinOp::Mulhu, alo, blo);
                let c1 = self.b.binop(BinOp::Mul, alo, bhi);
                let c2 = self.b.binop(BinOp::Mul, ahi, blo);
                let t = self.b.binop(BinOp::Add, mh, c1);
                let hi = self.b.binop(BinOp::Add, t, c2);
                (lo, hi)
            }
            BinaryOp::BitAnd => (
                self.b.binop(BinOp::And, alo, blo),
                self.b.binop(BinOp::And, ahi, bhi),
            ),
            BinaryOp::BitOr => (
                self.b.binop(BinOp::Or, alo, blo),
                self.b.binop(BinOp::Or, ahi, bhi),
            ),
            BinaryOp::BitXor => (
                self.b.binop(BinOp::Xor, alo, blo),
                self.b.binop(BinOp::Xor, ahi, bhi),
            ),
            _ => (alo, ahi),
        };
        self.store_i128(dst, rlo, rhi);
    }

    fn emit_i128_cmp(&mut self, op: BinaryOp, lhs: &TypedExpr, rhs: &TypedExpr) -> ValueId {
        let (alo, ahi) = self.load_i128(lhs);
        let (blo, bhi) = self.load_i128(rhs);
        let unsigned = self.m.typed.types.int_info(lhs.ty).is_some_and(|(_, s)| !s);
        let hi_eq = self.b.binop(BinOp::Eq, ahi, bhi);
        match op {
            BinaryOp::Eq => {
                let lo_eq = self.b.binop(BinOp::Eq, alo, blo);
                self.b.binop(BinOp::And, hi_eq, lo_eq)
            }
            BinaryOp::Ne => {
                let hi_ne = self.b.binop(BinOp::Ne, ahi, bhi);
                let lo_ne = self.b.binop(BinOp::Ne, alo, blo);
                self.b.binop(BinOp::Or, hi_ne, lo_ne)
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                let (hi_strict, lo_op) = match (op, unsigned) {
                    (BinaryOp::Lt, true) => (BinOp::Ult, BinOp::Ult),
                    (BinaryOp::Lt, false) => (BinOp::Lt, BinOp::Ult),
                    (BinaryOp::Le, true) => (BinOp::Ult, BinOp::Ule),
                    (BinaryOp::Le, false) => (BinOp::Lt, BinOp::Ule),
                    (BinaryOp::Gt, true) => (BinOp::Ugt, BinOp::Ugt),
                    (BinaryOp::Gt, false) => (BinOp::Gt, BinOp::Ugt),
                    (BinaryOp::Ge, true) => (BinOp::Ugt, BinOp::Uge),
                    (BinaryOp::Ge, false) => (BinOp::Gt, BinOp::Uge),
                    _ => unreachable!(),
                };
                let c_hi = self.b.binop(hi_strict, ahi, bhi);
                let c_lo = self.b.binop(lo_op, alo, blo);
                let eq_lo = self.b.binop(BinOp::And, hi_eq, c_lo);
                self.b.binop(BinOp::Or, c_hi, eq_lo)
            }
            _ => self.b.imm(0),
        }
    }
}
