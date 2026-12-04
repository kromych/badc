//! Element-wise SIMD vector (`T[<N>]`) lowering for C3 SSA IRgen.
//!
//! Lowers vector arithmetic, scalar broadcasts, element-wise casts, equality
//! comparisons, and read/write swizzles onto target-independent SSA operations
//! so every `badc` execution tier (VM, JIT `-O0`/`-O`, and all 5 native
//! backends) executes identically.

use alloc::vec::Vec;

use crate::c5::ir::{BinOp, LoadKind, ValueId};

use super::stmt::FuncIrGen;
use super::store_kind_for;
use crate::c3c::ast::BinaryOp;
use crate::c3c::hir::{TypedExpr, TypedUnaryOp};
use crate::c3c::types::{TypeId, TypeKind};

impl<'a, 'b> FuncIrGen<'a, 'b> {
    fn lane_addr(&mut self, base: ValueId, idx: i64, esz: i64) -> ValueId {
        let off = idx * esz;
        if off == 0 {
            base
        } else {
            self.b.binop_imm(BinOp::Add, base, off)
        }
    }

    pub(crate) fn emit_vector_splat(&mut self, scalar: &TypedExpr, vec_ty: TypeId, dst: ValueId) {
        let Some((elem_ty, len)) = self.m.typed.types.vector_info(vec_ty) else {
            return;
        };
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        if self.m.typed.types.is_int128(elem_ty) {
            let (lo, hi) = self.load_i128(scalar);
            if self.terminated {
                return;
            }
            for i in 0..len {
                let ea = self.lane_addr(dst, i as i64, esz);
                self.store_i128(ea, lo, hi);
            }
            return;
        }
        let sv = self.emit_scalar_expr(scalar);
        if self.terminated {
            return;
        }
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        for i in 0..len {
            let ea = self.lane_addr(dst, i as i64, esz);
            self.b.store(ea, sv, sk);
        }
    }

    pub(crate) fn emit_vector_swizzle(
        &mut self,
        base: &TypedExpr,
        lanes: &[u8],
        vec_ty: TypeId,
        dst: ValueId,
    ) {
        let Some((elem_ty, _)) = self.m.typed.types.vector_info(vec_ty) else {
            return;
        };
        let baddr = self.emit_aggregate_addr(base);
        if self.terminated {
            return;
        }
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        if self.m.typed.types.is_int128(elem_ty) {
            let mut pairs = Vec::with_capacity(lanes.len());
            for &lane in lanes {
                let sa = self.lane_addr(baddr, i64::from(lane), esz);
                pairs.push(self.load_i128_addr(sa));
            }
            for (i, (lo, hi)) in pairs.into_iter().enumerate() {
                let da = self.lane_addr(dst, i as i64, esz);
                self.store_i128(da, lo, hi);
            }
            return;
        }
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        // Load all source lanes first so self-aliasing (`v = v.yxzw`) is safe.
        let mut vals = Vec::with_capacity(lanes.len());
        for &lane in lanes {
            let sa = self.lane_addr(baddr, i64::from(lane), esz);
            vals.push(self.emit_load_scalar(sa, elem_ty));
        }
        for (i, v) in vals.into_iter().enumerate() {
            let da = self.lane_addr(dst, i as i64, esz);
            self.b.store(da, v, sk);
        }
    }

    pub(crate) fn emit_vector_swizzle_assign(
        &mut self,
        base: &TypedExpr,
        lanes: &[u8],
        rhs: &TypedExpr,
        swiz_ty: TypeId,
        dst: ValueId,
    ) {
        let Some((elem_ty, _)) = self.m.typed.types.vector_info(swiz_ty) else {
            return;
        };
        // Canonical C3 plain assignment evaluates RHS before LHS base.
        let raddr = self.emit_aggregate_addr(rhs);
        if self.terminated {
            return;
        }
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        if self.m.typed.types.is_int128(elem_ty) {
            let mut pairs = Vec::with_capacity(lanes.len());
            for i in 0..lanes.len() {
                let ra = self.lane_addr(raddr, i as i64, esz);
                pairs.push(self.load_i128_addr(ra));
            }
            let baddr = self.emit_lvalue_addr(base);
            if self.terminated {
                return;
            }
            for (i, (&lane, (lo, hi))) in lanes.iter().zip(pairs).enumerate() {
                let ba = self.lane_addr(baddr, i64::from(lane), esz);
                self.store_i128(ba, lo, hi);
                if dst != raddr {
                    let da = self.lane_addr(dst, i as i64, esz);
                    self.store_i128(da, lo, hi);
                }
            }
            return;
        }
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        let mut vals = Vec::with_capacity(lanes.len());
        for i in 0..lanes.len() {
            let ra = self.lane_addr(raddr, i as i64, esz);
            vals.push(self.emit_load_scalar(ra, elem_ty));
        }
        let baddr = self.emit_lvalue_addr(base);
        if self.terminated {
            return;
        }
        for (i, (&lane, v)) in lanes.iter().zip(vals).enumerate() {
            let ba = self.lane_addr(baddr, i64::from(lane), esz);
            self.b.store(ba, v, sk);
            if dst != raddr {
                let da = self.lane_addr(dst, i as i64, esz);
                self.b.store(da, v, sk);
            }
        }
    }

    pub(crate) fn emit_vector_unary(
        &mut self,
        op: TypedUnaryOp,
        sub: &TypedExpr,
        vec_ty: TypeId,
        dst: ValueId,
    ) {
        let Some((res_elem_ty, len)) = self.m.typed.types.vector_info(vec_ty) else {
            return;
        };
        let sub_elem_ty = self
            .m
            .typed
            .types
            .vector_info(sub.ty)
            .map(|(e, _)| e)
            .unwrap_or(res_elem_ty);
        let saddr = self.emit_aggregate_addr(sub);
        if self.terminated {
            return;
        }
        let sub_esz = self.m.typed.types.size_of(sub_elem_ty) as i64;
        let res_esz = self.m.typed.types.size_of(res_elem_ty) as i64;
        if self.m.typed.types.is_int128(sub_elem_ty) {
            if matches!(op, TypedUnaryOp::LogNot) {
                let mut bools = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let sa = self.lane_addr(saddr, i as i64, sub_esz);
                    let (lo, hi) = self.load_i128_addr(sa);
                    let any = self.b.binop(BinOp::Or, lo, hi);
                    bools.push(self.b.binop_imm(BinOp::Eq, any, 0));
                }
                let sk = store_kind_for(&self.m.typed.types, res_elem_ty);
                for (i, bv) in bools.into_iter().enumerate() {
                    let da = self.lane_addr(dst, i as i64, res_esz);
                    self.b.store(da, bv, sk);
                }
            } else {
                let mut pairs = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let sa = self.lane_addr(saddr, i as i64, sub_esz);
                    let (lo, hi) = self.load_i128_addr(sa);
                    pairs.push(self.emit_i128_unary_pair(op, lo, hi));
                }
                for (i, (lo, hi)) in pairs.into_iter().enumerate() {
                    let da = self.lane_addr(dst, i as i64, res_esz);
                    self.store_i128(da, lo, hi);
                }
            }
            return;
        }
        let sk = store_kind_for(&self.m.typed.types, res_elem_ty);
        let mut results = Vec::with_capacity(len as usize);
        for i in 0..len {
            let sa = self.lane_addr(saddr, i as i64, sub_esz);
            let v = self.emit_load_scalar(sa, sub_elem_ty);
            let r = match op {
                TypedUnaryOp::Neg => {
                    if let Some(fb) = self.m.typed.types.float_bits(res_elem_ty) {
                        if fb == 16 {
                            self.b.binop_imm(BinOp::Xor, v, 0x8000)
                        } else {
                            let neg = self.b.fneg(v);
                            if fb == 32 { self.b.mark_f32(neg) } else { neg }
                        }
                    } else {
                        let z = self.b.imm(0);
                        let sub_v = self.b.binop(BinOp::Sub, z, v);
                        self.truncate_to_type(sub_v, res_elem_ty)
                    }
                }
                TypedUnaryOp::BitNot => {
                    let all_ones = self.b.imm(-1);
                    let inv = self.b.binop(BinOp::Xor, v, all_ones);
                    self.truncate_to_type(inv, res_elem_ty)
                }
                TypedUnaryOp::LogNot => {
                    if let Some(fb) = self.m.typed.types.float_bits(sub_elem_ty) {
                        if fb == 16 {
                            let mag = self.b.binop_imm(BinOp::And, v, 0x7fff);
                            self.b.binop_imm(BinOp::Eq, mag, 0)
                        } else {
                            let z = self.emit_float_imm(0.0, fb);
                            self.b.binop(BinOp::Feq, v, z)
                        }
                    } else {
                        self.b.binop_imm(BinOp::Eq, v, 0)
                    }
                }
            };
            results.push(r);
        }
        for (i, r) in results.into_iter().enumerate() {
            let da = self.lane_addr(dst, i as i64, res_esz);
            self.b.store(da, r, sk);
        }
    }

    pub(crate) fn emit_vector_binary(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        vec_ty: TypeId,
        dst: ValueId,
    ) {
        let Some((elem_ty, len)) = self.m.typed.types.vector_info(vec_ty) else {
            return;
        };
        let laddr = self.emit_aggregate_addr(lhs);
        if self.terminated {
            return;
        }
        let raddr = self.emit_aggregate_addr(rhs);
        if self.terminated {
            return;
        }
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        if self.m.typed.types.is_int128(elem_ty) {
            let mut pairs = Vec::with_capacity(len as usize);
            for i in 0..len {
                let la = self.lane_addr(laddr, i as i64, esz);
                let ra = self.lane_addr(raddr, i as i64, esz);
                let (alo, ahi) = self.load_i128_addr(la);
                let (blo, bhi) = self.load_i128_addr(ra);
                pairs.push(self.emit_i128_binop_pair(op, alo, ahi, blo, bhi, elem_ty));
            }
            for (i, (lo, hi)) in pairs.into_iter().enumerate() {
                let da = self.lane_addr(dst, i as i64, esz);
                self.store_i128(da, lo, hi);
            }
            return;
        }
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        let mut results = Vec::with_capacity(len as usize);
        for i in 0..len {
            let la = self.lane_addr(laddr, i as i64, esz);
            let ra = self.lane_addr(raddr, i as i64, esz);
            let lv = self.emit_load_scalar(la, elem_ty);
            let rv = self.emit_load_scalar(ra, elem_ty);
            results.push(self.emit_scalar_binop_vals(op, lv, rv, elem_ty, elem_ty));
        }
        for (i, r) in results.into_iter().enumerate() {
            let da = self.lane_addr(dst, i as i64, esz);
            self.b.store(da, r, sk);
        }
    }

    pub(crate) fn emit_vector_inc_dec(
        &mut self,
        target: &TypedExpr,
        delta: i64,
        is_post: bool,
        dst: ValueId,
    ) {
        let Some((elem_ty, len)) = self.m.typed.types.vector_info(target.ty) else {
            return;
        };
        let addr = self.emit_lvalue_addr(target);
        if self.terminated {
            return;
        }
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        if self.m.typed.types.is_int128(elem_ty) {
            let dlo = self.b.imm(delta);
            let dhi = self.b.imm(if delta < 0 { -1 } else { 0 });
            let mut olds = Vec::with_capacity(len as usize);
            let mut news = Vec::with_capacity(len as usize);
            for i in 0..len {
                let la = self.lane_addr(addr, i as i64, esz);
                let (olo, ohi) = self.load_i128_addr(la);
                let (nlo, nhi) =
                    self.emit_i128_binop_pair(BinaryOp::Add, olo, ohi, dlo, dhi, elem_ty);
                olds.push((olo, ohi));
                news.push((nlo, nhi));
            }
            for (i, &(nlo, nhi)) in news.iter().enumerate() {
                let la = self.lane_addr(addr, i as i64, esz);
                self.store_i128(la, nlo, nhi);
            }
            let ret_pairs = if is_post { olds } else { news };
            for (i, (rlo, rhi)) in ret_pairs.into_iter().enumerate() {
                let da = self.lane_addr(dst, i as i64, esz);
                self.store_i128(da, rlo, rhi);
            }
            return;
        }
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        let fkind = self.m.typed.types.float_kind(elem_ty);
        let fdelta = fkind.map(|fk| {
            if fk.is_half() {
                self.emit_float_imm(delta as f64, 32)
            } else {
                self.emit_float_imm(delta as f64, fk.bits())
            }
        });
        let int_step = if let Some(pointee) = self.m.typed.types.ptr_elem(elem_ty) {
            delta * (self.m.typed.types.size_of(pointee).max(1) as i64)
        } else {
            delta
        };
        let mut olds = Vec::with_capacity(len as usize);
        let mut news = Vec::with_capacity(len as usize);
        for i in 0..len {
            let la = self.lane_addr(addr, i as i64, esz);
            let old = self.emit_load_scalar(la, elem_ty);
            let new = if let (Some(fk), Some(fd)) = (fkind, fdelta) {
                if fk.is_half() {
                    let of = self.emit_half_to_f32(old, fk.is_bfloat());
                    let s = self.b.binop(BinOp::Fadd, of, fd);
                    let s = self.b.mark_f32(s);
                    self.emit_f32_to_half(s, fk.is_bfloat())
                } else {
                    let s = self.b.binop(BinOp::Fadd, old, fd);
                    if fk.bits() == 32 {
                        self.b.mark_f32(s)
                    } else {
                        s
                    }
                }
            } else {
                let s = self.b.binop_imm(BinOp::Add, old, int_step);
                self.truncate_to_type(s, elem_ty)
            };
            olds.push(old);
            news.push(new);
        }
        for (i, &nv) in news.iter().enumerate() {
            let la = self.lane_addr(addr, i as i64, esz);
            self.b.store(la, nv, sk);
        }
        let ret_vals = if is_post { olds } else { news };
        for (i, rv) in ret_vals.into_iter().enumerate() {
            let da = self.lane_addr(dst, i as i64, esz);
            self.b.store(da, rv, sk);
        }
    }

    pub(crate) fn emit_vector_cmp(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
    ) -> ValueId {
        // Snapshot LHS before evaluating RHS in case RHS mutates LHS.
        let lsz = self.m.typed.types.size_of(lhs.ty).max(1) as i64;
        let lal = self.m.typed.types.align_of(lhs.ty).max(1) as i64;
        let lslot = self.b.alloc_synthetic_struct(lsz, lal);
        let laddr = self.b.local_addr(lslot);
        self.emit_store_expr_to_addr(lhs, laddr, lhs.ty);
        if self.terminated {
            return 0;
        }
        let raddr = self.emit_aggregate_addr(rhs);
        if self.terminated {
            return 0;
        }
        self.emit_eq_addrs(laddr, raddr, lhs.ty, op == BinaryOp::Ne)
    }

    pub(crate) fn emit_seq_to_vector_cast(
        &mut self,
        sub: &TypedExpr,
        from: TypeId,
        to: TypeId,
        dst: ValueId,
    ) {
        let Some((to_elem, to_len)) = self.m.typed.types.vector_info(to) else {
            return;
        };
        let (from_elem, is_slice) = if let Some((fe, _)) = self.m.typed.types.vector_info(from) {
            (fe, false)
        } else if let Some((fe, _)) = self.m.typed.types.array_info(from) {
            (fe, false)
        } else if let Some(fe) = self.m.typed.types.slice_elem(from) {
            (fe, true)
        } else {
            return;
        };
        let saddr = self.emit_aggregate_addr(sub);
        if self.terminated {
            return;
        }
        let base_ptr = if is_slice {
            self.b.load(saddr, LoadKind::I64)
        } else {
            saddr
        };
        let fesz = self.m.typed.types.size_of(from_elem) as i64;
        let tesz = self.m.typed.types.size_of(to_elem) as i64;
        let from_is_bool = matches!(
            self.m
                .typed
                .types
                .get(self.m.typed.types.underlying_repr(from_elem))
                .kind,
            TypeKind::Bool
        );
        let to_is_i128 = self.m.typed.types.is_int128(to_elem);
        let from_is_i128 = self.m.typed.types.is_int128(from_elem);

        if to_is_i128 {
            let mut pairs = Vec::with_capacity(to_len as usize);
            let from_signed = self
                .m
                .typed
                .types
                .int_info(from_elem)
                .is_some_and(|(_, s)| s);
            for i in 0..to_len {
                let sa = self.lane_addr(base_ptr, i as i64, fesz);
                let (lo, hi) = if from_is_i128 {
                    self.load_i128_addr(sa)
                } else if let Some(fk) = self.m.typed.types.float_kind(from_elem) {
                    let lv = self.emit_load_scalar(sa, from_elem);
                    self.emit_fp_scalar_to_i128_pair(lv, fk, to_elem)
                } else if from_is_bool {
                    let bv = self.emit_load_scalar(sa, from_elem);
                    let zero = self.b.imm(0);
                    let mask = self.b.binop(BinOp::Sub, zero, bv);
                    (mask, mask)
                } else {
                    let lv = self.emit_load_scalar(sa, from_elem);
                    let hi = if from_signed {
                        self.b.binop_imm(BinOp::Shr, lv, 63)
                    } else {
                        self.b.imm(0)
                    };
                    (lv, hi)
                };
                pairs.push((lo, hi));
            }
            for (i, (lo, hi)) in pairs.into_iter().enumerate() {
                let da = self.lane_addr(dst, i as i64, tesz);
                self.store_i128(da, lo, hi);
            }
            return;
        }

        let sk = store_kind_for(&self.m.typed.types, to_elem);
        let to_is_int = self.m.typed.types.int_info(to_elem).is_some();
        let mut results = Vec::with_capacity(to_len as usize);
        for i in 0..to_len {
            let sa = self.lane_addr(base_ptr, i as i64, fesz);
            let converted = if from_is_i128 {
                let (lo, hi) = self.load_i128_addr(sa);
                if self.m.typed.types.is_float(to_elem) {
                    self.emit_i128_pair_to_fp(lo, hi, from_elem, to_elem)
                } else if matches!(
                    self.m
                        .typed
                        .types
                        .get(self.m.typed.types.underlying_repr(to_elem))
                        .kind,
                    TypeKind::Bool
                ) {
                    let any = self.b.binop(BinOp::Or, lo, hi);
                    self.b.binop_imm(BinOp::Ne, any, 0)
                } else {
                    self.truncate_to_type(lo, to_elem)
                }
            } else {
                let lv = self.emit_load_scalar(sa, from_elem);
                if from_is_bool && to_is_int {
                    // Canonical C3: `bool[<N>]` -> integer vector sign-extends `true` to all-1s (`-1`).
                    let zero = self.b.imm(0);
                    let mask = self.b.binop(BinOp::Sub, zero, lv);
                    self.truncate_to_type(mask, to_elem)
                } else {
                    self.emit_scalar_cast_val(lv, from_elem, to_elem)
                }
            };
            results.push(converted);
        }
        for (i, r) in results.into_iter().enumerate() {
            let da = self.lane_addr(dst, i as i64, tesz);
            self.b.store(da, r, sk);
        }
    }
}
