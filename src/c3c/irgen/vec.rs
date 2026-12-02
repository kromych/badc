//! Element-wise SIMD vector (`T[<N>]`) lowering for C3 SSA IRgen.
//!
//! Lowers vector arithmetic, scalar broadcasts, element-wise casts, equality
//! comparisons, and read/write swizzles onto target-independent SSA operations
//! so every `badc` execution tier (VM, JIT `-O0`/`-O`, and all 5 native
//! backends) executes identically.

use alloc::vec::Vec;

use crate::c5::ir::{BinOp, ValueId};

use super::stmt::FuncIrGen;
use super::store_kind_for;
use crate::c3c::ast::BinaryOp;
use crate::c3c::hir::{TypedExpr, TypedUnaryOp};
use crate::c3c::types::TypeId;

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn emit_vector_splat(&mut self, scalar: &TypedExpr, vec_ty: TypeId, dst: ValueId) {
        let Some((elem_ty, len)) = self.m.typed.types.vector_info(vec_ty) else {
            return;
        };
        let sv = self.emit_scalar_expr(scalar);
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        for i in 0..len {
            let ea = if i == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, (i as i64) * esz)
            };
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
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        // Load all source lanes first so self-aliasing (`v = v.yxzw`) is safe.
        let mut vals = Vec::with_capacity(lanes.len());
        for &lane in lanes {
            let sa = if lane == 0 {
                baddr
            } else {
                self.b.binop_imm(BinOp::Add, baddr, i64::from(lane) * esz)
            };
            vals.push(self.emit_load_scalar(sa, elem_ty));
        }
        for (i, v) in vals.into_iter().enumerate() {
            let da = if i == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, (i as i64) * esz)
            };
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
        let baddr = self.emit_lvalue_addr(base);
        let raddr = self.emit_aggregate_addr(rhs);
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        let mut vals = Vec::with_capacity(lanes.len());
        for i in 0..lanes.len() {
            let ra = if i == 0 {
                raddr
            } else {
                self.b.binop_imm(BinOp::Add, raddr, (i as i64) * esz)
            };
            vals.push(self.emit_load_scalar(ra, elem_ty));
        }
        for (i, (&lane, v)) in lanes.iter().zip(vals).enumerate() {
            let ba = if lane == 0 {
                baddr
            } else {
                self.b.binop_imm(BinOp::Add, baddr, i64::from(lane) * esz)
            };
            self.b.store(ba, v, sk);
            if dst != raddr {
                let da = if i == 0 {
                    dst
                } else {
                    self.b.binop_imm(BinOp::Add, dst, (i as i64) * esz)
                };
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
        let Some((elem_ty, len)) = self.m.typed.types.vector_info(vec_ty) else {
            return;
        };
        let saddr = self.emit_aggregate_addr(sub);
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        let mut results = Vec::with_capacity(len as usize);
        for i in 0..len {
            let sa = if i == 0 {
                saddr
            } else {
                self.b.binop_imm(BinOp::Add, saddr, (i as i64) * esz)
            };
            let v = self.emit_load_scalar(sa, elem_ty);
            let r = match op {
                TypedUnaryOp::Neg => {
                    if let Some(fb) = self.m.typed.types.float_bits(elem_ty) {
                        let neg = self.b.fneg(v);
                        if fb == 32 { self.b.mark_f32(neg) } else { neg }
                    } else {
                        let z = self.b.imm(0);
                        let sub_v = self.b.binop(BinOp::Sub, z, v);
                        self.truncate_to_type(sub_v, elem_ty)
                    }
                }
                TypedUnaryOp::BitNot => {
                    let all_ones = self.b.imm(-1);
                    let inv = self.b.binop(BinOp::Xor, v, all_ones);
                    self.truncate_to_type(inv, elem_ty)
                }
                TypedUnaryOp::LogNot => self.b.binop_imm(BinOp::Eq, v, 0),
            };
            results.push(r);
        }
        for (i, r) in results.into_iter().enumerate() {
            let da = if i == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, (i as i64) * esz)
            };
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
        let raddr = self.emit_aggregate_addr(rhs);
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        let sk = store_kind_for(&self.m.typed.types, elem_ty);
        let mut results = Vec::with_capacity(len as usize);
        for i in 0..len {
            let off = (i as i64) * esz;
            let la = if off == 0 {
                laddr
            } else {
                self.b.binop_imm(BinOp::Add, laddr, off)
            };
            let ra = if off == 0 {
                raddr
            } else {
                self.b.binop_imm(BinOp::Add, raddr, off)
            };
            let lv = self.emit_load_scalar(la, elem_ty);
            let rv = self.emit_load_scalar(ra, elem_ty);
            results.push(self.emit_scalar_binop_vals(op, lv, rv, elem_ty, elem_ty));
        }
        for (i, r) in results.into_iter().enumerate() {
            let da = if i == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, (i as i64) * esz)
            };
            self.b.store(da, r, sk);
        }
    }

    pub(crate) fn emit_vector_cmp(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
    ) -> ValueId {
        let Some((elem_ty, len)) = self.m.typed.types.vector_info(lhs.ty) else {
            return self.b.imm(0);
        };
        let laddr = self.emit_aggregate_addr(lhs);
        let raddr = self.emit_aggregate_addr(rhs);
        let esz = self.m.typed.types.size_of(elem_ty) as i64;
        let mut all_eq = self.b.imm(1);
        for i in 0..len {
            let off = (i as i64) * esz;
            let la = if off == 0 {
                laddr
            } else {
                self.b.binop_imm(BinOp::Add, laddr, off)
            };
            let ra = if off == 0 {
                raddr
            } else {
                self.b.binop_imm(BinOp::Add, raddr, off)
            };
            let lv = self.emit_load_scalar(la, elem_ty);
            let rv = self.emit_load_scalar(ra, elem_ty);
            let eq = self.emit_scalar_binop_vals(BinaryOp::Eq, lv, rv, elem_ty, TypeId::BOOL);
            all_eq = self.b.binop(BinOp::And, all_eq, eq);
        }
        if op == BinaryOp::Ne {
            self.b.binop_imm(BinOp::Eq, all_eq, 0)
        } else {
            all_eq
        }
    }

    pub(crate) fn emit_vector_cast(
        &mut self,
        sub: &TypedExpr,
        from: TypeId,
        to: TypeId,
        dst: ValueId,
    ) {
        let (Some((from_elem, len)), Some((to_elem, _))) = (
            self.m.typed.types.vector_info(from),
            self.m.typed.types.vector_info(to),
        ) else {
            return;
        };
        let saddr = self.emit_aggregate_addr(sub);
        let fesz = self.m.typed.types.size_of(from_elem) as i64;
        let tesz = self.m.typed.types.size_of(to_elem) as i64;
        let sk = store_kind_for(&self.m.typed.types, to_elem);
        let mut results = Vec::with_capacity(len as usize);
        for i in 0..len {
            let sa = if i == 0 {
                saddr
            } else {
                self.b.binop_imm(BinOp::Add, saddr, (i as i64) * fesz)
            };
            let lv = self.emit_load_scalar(sa, from_elem);
            results.push(self.emit_scalar_cast_val(lv, from_elem, to_elem));
        }
        for (i, r) in results.into_iter().enumerate() {
            let da = if i == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, (i as i64) * tesz)
            };
            self.b.store(da, r, sk);
        }
    }
}
