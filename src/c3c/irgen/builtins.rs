//! Lowering C3 `$$builtin` intrinsics onto badc SSA instructions.

use alloc::vec::Vec;

use crate::c5::ir::{AtomicRmwOp, BinOp, BitCountOp, FpMask, MemOrder, ValueId};
use crate::c5::op::Intrinsic;

use super::stmt::FuncIrGen;
use crate::c3c::hir::{C3Builtin, TypedExpr};
use crate::c3c::types::TypeId;

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn emit_builtin(
        &mut self,
        kind: C3Builtin,
        args: &[TypedExpr],
        res_ty: TypeId,
    ) -> ValueId {
        match kind {
            C3Builtin::Trap => {
                self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
                self.b.imm(0)
            }
            C3Builtin::Memcpy | C3Builtin::Memmove => {
                let dst = self.emit_scalar_expr(&args[0]);
                let src = self.emit_scalar_expr(&args[1]);
                let len = self.emit_scalar_expr(&args[2]);
                let cname = if kind == C3Builtin::Memcpy {
                    "memcpy"
                } else {
                    "memmove"
                };
                let bidx = self.m.ensure_named_libc_binding(
                    cname,
                    &[TypeId::VOID_PTR, TypeId::VOID_PTR, TypeId::USZ],
                    TypeId::VOID_PTR,
                    false,
                );
                self.b
                    .call_ext(bidx, alloc::vec![dst, src, len], FpMask::EMPTY, false)
            }
            C3Builtin::Memset => {
                let dst = self.emit_scalar_expr(&args[0]);
                let val = self.emit_scalar_expr(&args[1]);
                let len = self.emit_scalar_expr(&args[2]);
                let bidx = self.m.ensure_named_libc_binding(
                    "memset",
                    &[TypeId::VOID_PTR, TypeId::INT, TypeId::USZ],
                    TypeId::VOID_PTR,
                    false,
                );
                self.b
                    .call_ext(bidx, alloc::vec![dst, val, len], FpMask::EMPTY, false)
            }
            C3Builtin::Abs => {
                let v = self.emit_scalar_expr(&args[0]);
                if let Some(fb) = self.m.typed.types.float_bits(res_ty) {
                    let intr = if fb == 32 {
                        Intrinsic::Fabsf
                    } else {
                        Intrinsic::Fabs
                    };
                    let r = self.b.intrinsic(intr as i64, alloc::vec![v]);
                    if fb == 32 { self.b.mark_f32(r) } else { r }
                } else {
                    let zero = self.b.imm(0);
                    let neg = self.b.neg(v);
                    let lt = self.b.binop(BinOp::Lt, v, zero);
                    let slot = self.b.alloc_synthetic_local();
                    let sk = super::store_kind_for(&self.m.typed.types, res_ty);
                    let lk = super::load_kind_for(&self.m.typed.types, res_ty);
                    let tbb = self.b.new_block();
                    let ebb = self.b.new_block();
                    let mbb = self.b.new_block();
                    self.b.branch_nonzero(lt, tbb, ebb);
                    self.b.switch_to(tbb);
                    self.b.store_local(slot, neg, sk);
                    self.b.jmp(mbb);
                    self.b.switch_to(ebb);
                    self.b.store_local(slot, v, sk);
                    self.b.jmp(mbb);
                    self.b.switch_to(mbb);
                    self.b.load_local(slot, lk)
                }
            }
            C3Builtin::Min | C3Builtin::Max => {
                let a = self.emit_scalar_expr(&args[0]);
                let b = self.emit_scalar_expr(&args[1]);
                let cmp_op = if self.m.typed.types.is_float(res_ty) {
                    if kind == C3Builtin::Min {
                        BinOp::Flt
                    } else {
                        BinOp::Fgt
                    }
                } else if self.m.typed.types.int_info(res_ty).is_some_and(|(_, s)| !s) {
                    if kind == C3Builtin::Min {
                        BinOp::Ult
                    } else {
                        BinOp::Ugt
                    }
                } else if kind == C3Builtin::Min {
                    BinOp::Lt
                } else {
                    BinOp::Gt
                };
                let cond = self.b.binop(cmp_op, a, b);
                let slot = self.b.alloc_synthetic_local();
                let sk = super::store_kind_for(&self.m.typed.types, res_ty);
                let lk = super::load_kind_for(&self.m.typed.types, res_ty);
                let tbb = self.b.new_block();
                let ebb = self.b.new_block();
                let mbb = self.b.new_block();
                self.b.branch_nonzero(cond, tbb, ebb);
                self.b.switch_to(tbb);
                self.b.store_local(slot, a, sk);
                self.b.jmp(mbb);
                self.b.switch_to(ebb);
                self.b.store_local(slot, b, sk);
                self.b.jmp(mbb);
                self.b.switch_to(mbb);
                let v = self.b.load_local(slot, lk);
                if self.m.typed.types.float_bits(res_ty) == Some(32) {
                    self.b.mark_f32(v)
                } else {
                    v
                }
            }
            C3Builtin::Sqrt | C3Builtin::Floor | C3Builtin::Ceil | C3Builtin::Trunc => {
                let v = self.emit_scalar_expr(&args[0]);
                let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
                let intr = match (kind, is_f32) {
                    (C3Builtin::Sqrt, false) => Intrinsic::Sqrt,
                    (C3Builtin::Sqrt, true) => Intrinsic::Sqrtf,
                    (C3Builtin::Floor, false) => Intrinsic::Floor,
                    (C3Builtin::Floor, true) => Intrinsic::Floorf,
                    (C3Builtin::Ceil, false) => Intrinsic::Ceil,
                    (C3Builtin::Ceil, true) => Intrinsic::Ceilf,
                    (C3Builtin::Trunc, false) => Intrinsic::Trunc,
                    (C3Builtin::Trunc, true) => Intrinsic::Truncf,
                    _ => unreachable!(),
                };
                let r = self.b.intrinsic(intr as i64, alloc::vec![v]);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            C3Builtin::Round => {
                let v = self.emit_scalar_expr(&args[0]);
                let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
                let cname = if is_f32 { "roundf" } else { "round" };
                let bidx = self
                    .m
                    .ensure_named_libc_binding(cname, &[res_ty], res_ty, false);
                let mut mask = FpMask::EMPTY;
                mask.set(0);
                let r = self.b.call_ext(bidx, alloc::vec![v], mask, true);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            C3Builtin::Fma => {
                let x = self.emit_scalar_expr(&args[0]);
                let y = self.emit_scalar_expr(&args[1]);
                let z = self.emit_scalar_expr(&args[2]);
                let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
                let r = self.b.fma(x, y, z, is_f32, false);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            C3Builtin::Clz | C3Builtin::Ctz | C3Builtin::Popcount => {
                let v = self.emit_scalar_expr(&args[0]);
                let width = self.m.typed.types.size_of(args[0].ty).clamp(4, 8) as u8;
                let op = match kind {
                    C3Builtin::Clz => BitCountOp::Clz,
                    C3Builtin::Ctz => BitCountOp::Ctz,
                    C3Builtin::Popcount => BitCountOp::Popcount,
                    _ => unreachable!(),
                };
                self.b.bit_count(op, v, width)
            }
            C3Builtin::Bswap => {
                let v = self.emit_scalar_expr(&args[0]);
                let width = self.m.typed.types.size_of(res_ty).clamp(2, 8) as u8;
                self.b.bswap(v, width)
            }
            C3Builtin::Bitreverse => {
                let v = self.emit_scalar_expr(&args[0]);
                let bits = (self.m.typed.types.size_of(res_ty) * 8) as i64;
                let res_slot = self.b.alloc_synthetic_local();
                let cur_slot = self.b.alloc_synthetic_local();
                let i_slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b
                    .store_local(res_slot, zero, crate::c5::ir::StoreKind::I64);
                self.b
                    .store_local(cur_slot, v, crate::c5::ir::StoreKind::I64);
                self.b
                    .store_local(i_slot, zero, crate::c5::ir::StoreKind::I64);
                let cond_bb = self.b.new_block();
                let body_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.jmp(cond_bb);
                self.b.switch_to(cond_bb);
                let iv = self.b.load_local(i_slot, crate::c5::ir::LoadKind::I64);
                let lim = self.b.imm(bits);
                let lt = self.b.binop(BinOp::Lt, iv, lim);
                self.b.branch_nonzero(lt, body_bb, done_bb);
                self.b.switch_to(body_bb);
                let rv = self.b.load_local(res_slot, crate::c5::ir::LoadKind::I64);
                let cv = self.b.load_local(cur_slot, crate::c5::ir::LoadKind::I64);
                let sh = self.b.binop_imm(BinOp::Shl, rv, 1);
                let bit = self.b.binop_imm(BinOp::And, cv, 1);
                let nr = self.b.binop(BinOp::Or, sh, bit);
                let nc = self.b.binop_imm(BinOp::Shru, cv, 1);
                self.b
                    .store_local(res_slot, nr, crate::c5::ir::StoreKind::I64);
                self.b
                    .store_local(cur_slot, nc, crate::c5::ir::StoreKind::I64);
                let ni = self.b.binop_imm(BinOp::Add, iv, 1);
                self.b
                    .store_local(i_slot, ni, crate::c5::ir::StoreKind::I64);
                self.b.jmp(cond_bb);
                self.b.switch_to(done_bb);
                self.b
                    .load_local(res_slot, super::load_kind_for(&self.m.typed.types, res_ty))
            }
            C3Builtin::AtomicLoad => {
                let ptr = self.emit_scalar_expr(&args[0]);
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                self.b.atomic_load(ptr, width, MemOrder::SeqCst)
            }
            C3Builtin::AtomicStore => {
                let ptr = self.emit_scalar_expr(&args[0]);
                let val = self.emit_scalar_expr(&args[1]);
                let width = self.m.typed.types.size_of(args[1].ty).clamp(1, 8) as u8;
                self.b.atomic_store(ptr, val, width, MemOrder::SeqCst)
            }
            C3Builtin::AtomicFetchAdd | C3Builtin::AtomicFetchSub => {
                let ptr = self.emit_scalar_expr(&args[0]);
                let val = self.emit_scalar_expr(&args[1]);
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                let op = if kind == C3Builtin::AtomicFetchAdd {
                    AtomicRmwOp::Add
                } else {
                    AtomicRmwOp::Sub
                };
                self.b.atomic_rmw(op, ptr, val, width, MemOrder::SeqCst)
            }
            C3Builtin::AtomicCas => {
                let ptr = self.emit_scalar_expr(&args[0]);
                let expected = self.emit_scalar_expr(&args[1]);
                let desired = self.emit_scalar_expr(&args[2]);
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                self.b
                    .atomic_cas(ptr, expected, desired, width, MemOrder::SeqCst)
            }
        }
    }
}
