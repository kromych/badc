//! `@atomicLoad`, `@atomicStore`, `@atomicRmw` and `@cmpxchgStrong` /
//! `@cmpxchgWeak`: each accesses the object's bytes as one integer of the
//! object's width, and its value is converted to and from that integer.

use super::{FnIrGen, IrVal};
use crate::badc_codegen::ir::{AtomicRmwOp, BinOp, LoadKind, MemOrder, StoreKind, ValueId};
use crate::zig::hir::{HirAtomicRmwOp, HirBinOp, HirBuiltinOp, HirExpr};
use crate::zig::irgen::wide_int::{
    add_limbs, bitwise_limbs, cmp_limbs, load_limbs, normalize_int, normalize_limbs, store_limbs,
    sub_limbs,
};
use crate::zig::irgen::{load_kind_for, store_kind_for};
use crate::zig::types::TypeId;

impl FnIrGen<'_, '_> {
    /// The width of an atomic access to a `ty` object, 1 to 8 bytes.
    fn atomic_width(&self, ty: TypeId) -> u8 {
        self.types().size_of(ty).clamp(1, 8) as u8
    }

    /// A float held in a floating-point register; an `f16` is held as its bits.
    fn in_fp_register(&self, ty: TypeId) -> bool {
        self.types().is_float(ty) && self.types().float_bits(ty) != Some(16)
    }

    /// `v` of type `ty` as the integer its bytes hold.
    fn atomic_bits(&mut self, v: IrVal, ty: TypeId) -> ValueId {
        if !self.in_fp_register(ty) {
            return self.bits_operand(v, ty);
        }
        let f = self.as_scalar(v, ty);
        let slot = self.b.alloc_synthetic_struct(8, 8);
        let at = self.b.local_addr(slot);
        self.b.store(at, f, store_kind_for(self.types(), ty));
        self.b
            .load(at, LoadKind::int_of_width(self.atomic_width(ty)))
    }

    /// The `ty` value whose bytes are the low bytes of `raw`: an atomic
    /// instruction defines only those of the prior contents it yields.
    fn atomic_value(&mut self, raw: ValueId, ty: TypeId) -> IrVal {
        let w = self.atomic_width(ty);
        if self.types().is_aggregate(ty) {
            let a = self.alloc_temp_addr(ty);
            a.store(&mut self.b, raw, StoreKind::int_of_width(w));
            return IrVal::Addr(a);
        }
        if self.in_fp_register(ty) {
            let slot = self.b.alloc_synthetic_struct(8, 8);
            let at = self.b.local_addr(slot);
            self.b.store(at, raw, StoreKind::int_of_width(w));
            let f = self.b.load(at, load_kind_for(self.types(), ty));
            return IrVal::Scalar(if w == 4 { self.b.mark_f32(f) } else { f });
        }
        IrVal::Scalar(match load_kind_for(self.types(), ty) {
            k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => self.b.extend(raw, k),
            LoadKind::U8 | LoadKind::U16 | LoadKind::U32 => {
                self.b.binop_imm(BinOp::And, raw, (1i64 << (8 * w)) - 1)
            }
            _ => raw,
        })
    }

    pub(super) fn lower_atomic_load(&mut self, ptr: &HirExpr, ty: TypeId) -> IrVal {
        let pv = self.lower_expr(ptr);
        let addr = self.as_scalar(pv, ptr.ty);
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.types().size_of(ty) == 16 {
            let prior = self.alloc_temp_addr(ty);
            let desired = self.alloc_temp_addr(ty);
            let zero = self.b.imm(0);
            store_limbs(&mut self.b, prior, &[zero, zero]);
            store_limbs(&mut self.b, desired, &[zero, zero]);
            self.b
                .atomic_cas16(addr, prior.ptr, desired.ptr, MemOrder::SeqCst);
            return IrVal::Addr(prior);
        }
        let raw = self
            .b
            .atomic_load(addr, self.atomic_width(ty), MemOrder::SeqCst);
        self.atomic_value(raw, ty)
    }

    pub(super) fn lower_atomic_store(&mut self, ptr: &HirExpr, val: &HirExpr) -> IrVal {
        let pv = self.lower_expr(ptr);
        let vv = self.lower_expr(val);
        let addr = self.as_scalar(pv, ptr.ty);
        if self.types().is_zero_sized(val.ty) {
            return IrVal::Void;
        }
        if self.types().size_of(val.ty) == 16 {
            self.atomic_retry16(addr, HirAtomicRmwOp::Xchg, vv, val.ty);
            return IrVal::Void;
        }
        let bits = self.atomic_bits(vv, val.ty);
        let w = self.atomic_width(val.ty);
        self.b.atomic_store(addr, bits, w, MemOrder::SeqCst);
        IrVal::Void
    }

    /// One instruction where the target has it for the type, else a
    /// compare-exchange retry.
    pub(super) fn lower_atomic_rmw(
        &mut self,
        op: HirAtomicRmwOp,
        ptr: &HirExpr,
        val: &HirExpr,
        ty: TypeId,
    ) -> IrVal {
        let pv = self.lower_expr(ptr);
        let vv = self.lower_expr(val);
        let addr = self.as_scalar(pv, ptr.ty);
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.types().size_of(ty) == 16 {
            return self.atomic_retry16(addr, op, vv, ty);
        }
        let w = self.atomic_width(ty);
        // An integer narrower than its bytes wraps at its own width.
        let fills = (self.types().int_info(ty)).is_none_or(|(_, bits)| bits == 8 * u16::from(w));
        let one = match op {
            HirAtomicRmwOp::Xchg => Some(AtomicRmwOp::Xchg),
            _ if self.types().is_float(ty) => None,
            HirAtomicRmwOp::And => Some(AtomicRmwOp::And),
            HirAtomicRmwOp::Or => Some(AtomicRmwOp::Or),
            HirAtomicRmwOp::Xor => Some(AtomicRmwOp::Xor),
            HirAtomicRmwOp::Add if fills => Some(AtomicRmwOp::Add),
            HirAtomicRmwOp::Sub if fills => Some(AtomicRmwOp::Sub),
            _ => None,
        };
        let raw = match one {
            Some(aop) => {
                let bits = self.atomic_bits(vv, val.ty);
                self.b.atomic_rmw(aop, addr, bits, w, MemOrder::SeqCst)
            }
            None => {
                let operand = self.as_scalar(vv, val.ty);
                self.atomic_retry(addr, op, operand, ty)
            }
        };
        self.atomic_value(raw, ty)
    }

    /// A failed 16-byte compare-exchange replaces the comparand with the
    /// actual contents. The operand is evaluated once, outside the loop.
    fn atomic_retry16(&mut self, addr: ValueId, op: HirAtomicRmwOp, v: IrVal, ty: TypeId) -> IrVal {
        use HirAtomicRmwOp::*;
        let operand = self.as_aligned_addr(v, ty);
        let prior = self.alloc_temp_addr(ty);
        let object = self.natural_addr(addr, ty);
        let first = load_limbs(&mut self.b, object, 2);
        store_limbs(&mut self.b, prior, &first);
        let (retry, done) = (self.b.new_block(), self.b.new_block());
        self.b.jmp(retry);
        self.b.switch_to(retry);
        let desired = if op == Xchg {
            operand
        } else if self.types().is_float(ty) {
            let (a, b) = (IrVal::Addr(prior), IrVal::Addr(operand));
            let next = match op {
                Min => self.soft_builtin(HirBuiltinOp::Min, &[a, b], ty),
                Max => self.soft_builtin(HirBuiltinOp::Max, &[a, b], ty),
                _ => {
                    let op = if op == Add {
                        HirBinOp::Add
                    } else {
                        HirBinOp::Sub
                    };
                    self.binary_val(op, a, ty, b, ty, ty)
                }
            };
            self.as_aligned_addr(next, ty)
        } else {
            let a = self.load_int_limbs(prior, ty);
            let b = self.load_int_limbs(operand, ty);
            let (signed, bits) = self
                .int_bits(ty)
                .unwrap_or((false, self.types().bit_size_of(ty) as u16));
            let next = match op {
                Add => add_limbs(&mut self.b, &a, &b),
                Sub => sub_limbs(&mut self.b, &a, &b),
                And | Nand => {
                    let mut v = bitwise_limbs(&mut self.b, BinOp::And, &a, &b);
                    if op == Nand {
                        for x in &mut v {
                            *x = self.b.binop_imm(BinOp::Xor, *x, -1);
                        }
                    }
                    v
                }
                Or => bitwise_limbs(&mut self.b, BinOp::Or, &a, &b),
                Xor => bitwise_limbs(&mut self.b, BinOp::Xor, &a, &b),
                Min | Max => {
                    let lt = cmp_limbs(&mut self.b, BinOp::Lt, &a, &b, signed);
                    if op == Min {
                        self.select_limbs(lt, &a, &b)
                    } else {
                        self.select_limbs(lt, &b, &a)
                    }
                }
                Xchg => b,
            };
            let next = normalize_limbs(&mut self.b, &next, signed, bits);
            let desired = self.alloc_temp_addr(ty);
            store_limbs(&mut self.b, desired, &next);
            desired
        };
        let ok = self
            .b
            .atomic_cas16(addr, prior.ptr, desired.ptr, MemOrder::SeqCst);
        self.b.branch_zero(ok, retry, done);
        self.b.switch_to(done);
        IrVal::Addr(prior)
    }

    /// `op` as a loop: read the object, compute the new value from it, and
    /// exchange it in unless another writer changed the object meanwhile.
    /// The prior contents.
    fn atomic_retry(
        &mut self,
        addr: ValueId,
        op: HirAtomicRmwOp,
        operand: ValueId,
        ty: TypeId,
    ) -> ValueId {
        let w = self.atomic_width(ty);
        let slot = self.b.alloc_synthetic_local();
        let first = self.b.load(addr, LoadKind::int_of_width(w));
        let at = self.b.local_addr(slot);
        self.b.store(at, first, StoreKind::I64);
        let (retry, done) = (self.b.new_block(), self.b.new_block());
        self.b.jmp(retry);
        self.b.switch_to(retry);
        let at = self.b.local_addr(slot);
        let raw = self.b.load(at, LoadKind::I64);
        let old = self.atomic_value(raw, ty);
        let old = self.as_scalar(old, ty);
        let float = self.types().is_float(ty);
        let new = match op {
            HirAtomicRmwOp::Max => {
                self.emit_scalar_builtin(HirBuiltinOp::Max, &[old, operand], ty, ty)
            }
            HirAtomicRmwOp::Min => {
                self.emit_scalar_builtin(HirBuiltinOp::Min, &[old, operand], ty, ty)
            }
            HirAtomicRmwOp::Nand => {
                let both = self.b.binop(BinOp::And, old, operand);
                let not = self.b.binop_imm(BinOp::Xor, both, -1);
                match self.types().int_info(ty) {
                    Some((signed, bits)) => normalize_int(&mut self.b, not, signed, bits),
                    None => not,
                }
            }
            HirAtomicRmwOp::Sub if float => {
                self.emit_scalar_binary(HirBinOp::Sub, old, operand, ty, ty)
            }
            HirAtomicRmwOp::Sub => self.emit_scalar_binary(HirBinOp::SubWrap, old, operand, ty, ty),
            _ if float => self.emit_scalar_binary(HirBinOp::Add, old, operand, ty, ty),
            _ => self.emit_scalar_binary(HirBinOp::AddWrap, old, operand, ty, ty),
        };
        let bits = self.atomic_bits(IrVal::Scalar(new), ty);
        let prior = self.b.atomic_cas(addr, raw, bits, w, MemOrder::SeqCst);
        let at = self.b.local_addr(slot);
        self.b.store(at, prior, StoreKind::I64);
        let same = self.b.binop(BinOp::Eq, prior, raw);
        self.b.branch_zero(same, retry, done);
        self.b.switch_to(done);
        raw
    }

    /// `null` when the exchange happened, else the prior contents.
    pub(super) fn lower_cmpxchg(
        &mut self,
        ptr: &HirExpr,
        expected: &HirExpr,
        desired: &HirExpr,
        ty: TypeId,
    ) -> IrVal {
        let v = self.lower_operands(&[ptr, expected, desired]);
        let (pv, ev, dv) = (v[0], v[1], v[2]);
        let addr = self.as_scalar(pv, ptr.ty);
        let child = expected.ty;
        if self.types().is_zero_sized(child) {
            let dst = self.alloc_temp_addr(ty);
            let zero = self.b.imm(0);
            dst.store(&mut self.b, zero, StoreKind::I8);
            return IrVal::Addr(dst);
        }
        if self.types().size_of(child) == 16 {
            let dst = self.alloc_temp_addr(ty);
            let exp = self.as_addr(ev, child);
            let words = load_limbs(&mut self.b, exp, 2);
            store_limbs(&mut self.b, dst, &words);
            let des = self.as_aligned_addr(dv, child);
            let ok = (self.b).atomic_cas16(addr, dst.ptr, des.ptr, MemOrder::SeqCst);
            let failed = self.b.binop_imm(BinOp::Xor, ok, 1);
            let flag = self.types().optional_flag_offset(child);
            let flag = dst.at(&mut self.b, flag);
            flag.store(&mut self.b, failed, StoreKind::I8);
            return IrVal::Addr(dst);
        }
        let w = self.atomic_width(child);
        let exp = self.atomic_bits(ev, child);
        let exp = match w {
            8 => exp,
            _ => self.b.binop_imm(BinOp::And, exp, (1i64 << (8 * w)) - 1),
        };
        let des = self.atomic_bits(dv, child);
        let prev = self.b.atomic_cas(addr, exp, des, w, MemOrder::SeqCst);
        let failed = self.b.binop(BinOp::Ne, prev, exp);
        if self.types().optional_null_is_zero(child) {
            let zero = self.b.imm(0);
            let keep = self.b.binop(BinOp::Sub, zero, failed);
            return IrVal::Scalar(self.b.binop(BinOp::And, prev, keep));
        }
        let dst = self.alloc_temp_addr(ty);
        dst.store(&mut self.b, prev, StoreKind::int_of_width(w));
        let flag = self.types().optional_flag_offset(child);
        let flag = dst.at(&mut self.b, flag);
        flag.store(&mut self.b, failed, StoreKind::I8);
        IrVal::Addr(dst)
    }
}
