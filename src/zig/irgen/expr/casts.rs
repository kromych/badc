//! Numeric, pointer, and representation conversions.

use super::super::wide_int::*;
use super::{FnIrGen, IrVal};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::ir::{BinOp, FpCastKind, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::ssa::float_bits::BinFormat;
use crate::zig::ast::PtrSize;
use crate::zig::hir::*;
use crate::zig::sema::comptime_val::{ComptimeVal, int_value};
use crate::zig::types::*;

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn lower_cast(
        &mut self,
        kind: HirCastKind,
        operand: &HirExpr,
        dst_ty: TypeId,
    ) -> IrVal {
        let ov = self.lower_expr(operand);
        if self.terminated {
            return IrVal::Void;
        }
        let src_ty = operand.ty;
        if src_ty == dst_ty {
            return ov;
        }
        let constant = match operand.kind {
            HirExprKind::Int(v) => Some(v),
            _ => None,
        };
        if kind == HirCastKind::BitCast
            && let Some(v) = self.convert_packed_array(ov, src_ty, dst_ty)
        {
            return v;
        }
        let lanes = match (self.types().get(src_ty), self.types().get(dst_ty)) {
            (TypeKind::Vector(s), TypeKind::Vector(d)) if kind != HirCastKind::BitCast => {
                Some((s.len, s.child, d.child))
            }
            _ => None,
        };
        let Some((len, src_elem, dst_elem)) = lanes else {
            return self.cast_val(kind, ov, constant, src_ty, dst_ty);
        };
        // A value cast between vectors converts each element.
        let src = self.as_addr(ov, src_ty);
        let dst = self.alloc_vector_temp(dst_ty);
        for i in 0..len {
            let ev = self.load_lane(src, src_ty, i);
            let cv = self.cast_val(kind, ev, None, src_elem, dst_elem);
            self.store_lane(dst, dst_ty, i, cv);
        }
        IrVal::Addr(dst)
    }

    /// `ov` of type `src_ty` converted to `dst_ty`; `constant` is its value when
    /// it is an integer constant.
    pub(super) fn cast_val(
        &mut self,
        kind: HirCastKind,
        ov: IrVal,
        constant: Option<i128>,
        src_ty: TypeId,
        dst_ty: TypeId,
    ) -> IrVal {
        // `c_longdouble` shares its representation with the float type of its width.
        let floats = self
            .types()
            .float_bits(src_ty)
            .zip(self.types().float_bits(dst_ty));
        if src_ty == dst_ty || floats.is_some_and(|(s, d)| s == d) {
            return ov;
        }
        match kind {
            HirCastKind::BitCast => {
                // Store source bits into memory and load as destination type
                let sz = self
                    .types()
                    .size_of(src_ty)
                    .max(self.types().size_of(dst_ty))
                    .max(8) as i64;
                let al = self
                    .types()
                    .align_of(src_ty)
                    .max(self.types().align_of(dst_ty))
                    .max(8) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                let addr = self.b.local_addr(slot);
                self.b.mzero(addr, sz, al as u32);
                self.copy_val_to_addr(ov, addr, src_ty);
                self.load_val_from_addr(addr, dst_ty)
            }
            HirCastKind::IntToInt
            | HirCastKind::Truncate
            | HirCastKind::IntCast
            | HirCastKind::EnumFromInt => {
                match kind {
                    _ if !self.safety || constant.is_some() => {}
                    // Sema checks a cast to a zero-bit type, AIR's `int_cast_safe` the rest.
                    HirCastKind::IntCast if self.types().size_of(dst_ty) == 0 => {
                        let msg = PanicFn::IntegerOutOfBounds;
                        self.check_int_fits(ov, src_ty, dst_ty, msg);
                    }
                    HirCastKind::IntCast => self.op_check(|this| {
                        let msg = PanicFn::IntegerOutOfBounds;
                        this.check_int_fits(ov, src_ty, dst_ty, msg);
                    }),
                    HirCastKind::EnumFromInt => self.check_enum_value(ov, src_ty, dst_ty),
                    _ => {}
                }
                // A constant operand `HirExprKind::Int(v)` keeps every bit.
                if let Some(raw_v) = constant
                    && self.types().wide_int_signed(dst_ty).is_some()
                {
                    let v = int_value(self.types(), &ComptimeVal::Int(raw_v), src_ty);
                    let v = v.unwrap_or_else(|| BigInt::from_i128(raw_v));
                    return self.store_big_int(&v, dst_ty);
                }
                let src_128 = self.types().wide_int_signed(src_ty);
                let dst_128 = self.types().wide_int_signed(dst_ty);
                match (src_128, dst_128) {
                    (Some(ss), Some(_)) => {
                        let saddr = self.as_addr(ov, src_ty);
                        let a = self.load_int_limbs(saddr, src_ty);
                        let v = self.extend_limbs(&a, ss, self.limb_count(dst_ty));
                        self.store_int_limbs(&v, dst_ty)
                    }
                    (Some(_), None) => {
                        let saddr = self.as_addr(ov, src_ty);
                        let a = self.load_int_limbs(saddr, src_ty);
                        let (ds, db) = self.types().int_info(dst_ty).unwrap_or((false, 64));
                        IrVal::Scalar(normalize_int(&mut self.b, a[0], ds, db))
                    }
                    (None, Some(_)) => {
                        let sv = self.as_scalar(ov, src_ty);
                        let src_signed = src_ty == TypeId::COMPTIME_INT
                            || self.types().int_info(src_ty).is_some_and(|(s, _)| s);
                        let v = self.extend_limbs(&[sv], src_signed, self.limb_count(dst_ty));
                        self.store_int_limbs(&v, dst_ty)
                    }
                    (None, None) => {
                        let sv = self.as_scalar(ov, src_ty);
                        if let Some((ds, db)) = self.types().int_info(dst_ty) {
                            IrVal::Scalar(normalize_int(&mut self.b, sv, ds, db))
                        } else {
                            IrVal::Scalar(sv)
                        }
                    }
                }
            }
            HirCastKind::IntToFloat
                if self.is_soft_float(dst_ty) && self.soft_int(src_ty).is_some() =>
            {
                self.soft_from_int(ov, src_ty, dst_ty)
            }
            HirCastKind::FloatToInt
                if self.is_soft_float(src_ty) && self.soft_int(dst_ty).is_some() =>
            {
                self.soft_to_int(ov, src_ty, dst_ty)
            }
            HirCastKind::FloatToFloat if self.rt_converts(src_ty, dst_ty) => {
                self.rt_conversion(ov, src_ty, dst_ty).unwrap_or(ov)
            }
            HirCastKind::FloatToFloat
                if self.is_soft_float(src_ty)
                    && matches!(self.types().float_bits(dst_ty), Some(16 | 32)) =>
            {
                let bits = self.types().float_bits(dst_ty).unwrap_or(32);
                IrVal::Scalar(self.soft_narrow(ov, src_ty, bits))
            }
            HirCastKind::FloatToFloat
                if self.is_soft_float(src_ty)
                    && self.is_soft_float(dst_ty)
                    && self.types().float_bits(src_ty) != self.types().float_bits(dst_ty) =>
            {
                self.soft_convert(ov, src_ty, dst_ty)
            }
            HirCastKind::IntToFloat if self.types().wide_int_signed(src_ty).is_some() => {
                let signed = self.int_bits(src_ty).is_some_and(|(s, _)| s);
                let addr = self.as_addr(ov, src_ty);
                let a = self.load_int_limbs(addr, src_ty);
                let to_f32 = matches!(self.types().float_bits(dst_ty), Some(16 | 32));
                let fv = limbs_to_float(&mut self.b, &a, signed, to_f32);
                match self.types().float_bits(dst_ty) {
                    Some(16) => {
                        let f32v = self.b.fp_narrow_to_f32(fv);
                        IrVal::Scalar(self.emit_f32_to_f16(f32v))
                    }
                    Some(32) => IrVal::Scalar(self.b.fp_narrow_to_f32(fv)),
                    _ => IrVal::Scalar(fv),
                }
            }
            HirCastKind::IntToFloat => {
                let sv = self.as_scalar(ov, src_ty);
                let signed = src_ty == TypeId::COMPTIME_INT
                    || self.types().int_info(src_ty).is_some_and(|(s, _)| s);
                let fk = if signed {
                    FpCastKind::IntToFp
                } else {
                    FpCastKind::UIntToFp
                };
                match self.types().float_bits(dst_ty) {
                    Some(16) => {
                        let f32v = self.b.fp_cast_to_f32(fk, sv);
                        IrVal::Scalar(self.emit_f32_to_f16(f32v))
                    }
                    Some(32) => IrVal::Scalar(self.b.fp_cast_to_f32(fk, sv)),
                    _ => IrVal::Scalar(self.b.fp_cast(fk, sv)),
                }
            }
            HirCastKind::FloatToInt => {
                let mut fv = self.as_scalar(ov, src_ty);
                match self.types().float_bits(src_ty) {
                    Some(16) => {
                        let f32v = self.emit_f16_to_f32(fv);
                        fv = self.b.fp_widen_to_f64(f32v);
                    }
                    Some(32) => {
                        fv = self.b.fp_widen_to_f64(fv);
                    }
                    _ => {}
                }
                let (signed, bits) = self.int_bits(dst_ty).unwrap_or((true, 64));
                if self.safety {
                    self.op_check(|this| this.check_int_part(fv, signed, bits));
                }
                if self.types().wide_int_signed(dst_ty).is_some() {
                    let n = self.limb_count(dst_ty);
                    let v = float_to_limbs(&mut self.b, fv, n);
                    return self.store_int_limbs(&v, dst_ty);
                }
                if signed && bits == 32 {
                    return IrVal::Scalar(self.b.fp_to_fitting_int(fv));
                }
                let fk = if signed {
                    FpCastKind::FpToInt
                } else {
                    FpCastKind::UFpToInt
                };
                let iv = self.b.fp_cast(fk, fv);
                IrVal::Scalar(normalize_int(&mut self.b, iv, signed, bits))
            }
            HirCastKind::FloatToFloat => {
                let fv = self.as_scalar(ov, src_ty);
                // An `f80` or `f128` narrows to binary64 when read as a
                // scalar and widens exactly when stored.
                let sb = self.types().float_bits(src_ty).unwrap_or(64).min(64);
                let db = self.types().float_bits(dst_ty).unwrap_or(64).min(64);
                let out = match (sb, db) {
                    (16, 32) => self.emit_f16_to_f32(fv),
                    (16, 64) => {
                        let f32v = self.emit_f16_to_f32(fv);
                        self.b.fp_widen_to_f64(f32v)
                    }
                    (32, 16) => self.emit_f32_to_f16(fv),
                    (64, 16) => self.emit_f64_to_f16(fv),
                    (32, 64) => self.b.fp_widen_to_f64(fv),
                    (64, 32) => self.b.fp_narrow_to_f32(fv),
                    _ => fv,
                };
                IrVal::Scalar(out)
            }
            HirCastKind::PtrCast | HirCastKind::PtrFromInt => {
                let from_int = kind == HirCastKind::PtrFromInt;
                let checked = self.safety && constant.is_none();
                if checked {
                    self.check_ptr_cast(ov, src_ty, dst_ty, from_int);
                }
                if !from_int && self.types().is_aggregate(src_ty) {
                    return self.cast_slice(ov, src_ty, dst_ty, checked);
                }
                let plain = match from_int {
                    true => HirCastKind::IntToPtr,
                    false => HirCastKind::PtrToPtr,
                };
                self.cast_val(plain, ov, constant, src_ty, dst_ty)
            }
            HirCastKind::PtrToPtr if self.types().is_aggregate(src_ty) => {
                self.cast_slice(ov, src_ty, dst_ty, false)
            }
            HirCastKind::PtrToPtr | HirCastKind::PtrToInt | HirCastKind::IntToPtr => {
                IrVal::Scalar(self.as_scalar(ov, src_ty))
            }
            HirCastKind::BoolToInt => {
                let sv = self.as_scalar(ov, src_ty);
                IrVal::Scalar(self.b.binop_imm(BinOp::Ne, sv, 0))
            }
            HirCastKind::IntToBool => {
                let sv = self.as_scalar(ov, src_ty);
                IrVal::Scalar(self.b.binop_imm(BinOp::Ne, sv, 0))
            }
        }
    }

    /// A pointer cast of the slice, or the optional slice, `ov`: the same
    /// pointer, and between slices of different element sizes the length
    /// that covers the same bytes, as Zig's `@ptrCast` gives; with `checked`,
    /// a panic when the bytes do not divide into whole elements.
    fn cast_slice(&mut self, ov: IrVal, src_ty: TypeId, dst_ty: TypeId, checked: bool) -> IrVal {
        let elem_size = |s: &Self, t: TypeId| match s.types().get(t) {
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => Some(s.types().size_of(p.child)),
            _ => None,
        };
        let (Some(se), Some(de)) = (elem_size(self, src_ty), elem_size(self, dst_ty)) else {
            return ov;
        };
        if se == de || de == 0 {
            return ov;
        }
        let psz = self.m.ptr_size() as i64;
        let ptr_lk = self.m.ptr_load_kind();
        let ptr_sk = self.m.ptr_store_kind();
        let saddr = self.as_addr(ov, src_ty);
        let dst = self.alloc_temp_addr(dst_ty);
        let ptr = self.b.load(saddr, ptr_lk);
        self.b.store(dst, ptr, ptr_sk);
        let laddr = self.b.binop_imm(BinOp::Add, saddr, psz);
        let len = self.b.load(laddr, ptr_lk);
        let bytes = self.b.binop_imm(BinOp::Mul, len, se as i64);
        if checked {
            let rest = self.b.binop_imm(BinOp::Modu, bytes, de as i64);
            self.check_or_panic_with(rest, |this| {
                if !this.call_panic_handler(
                    PanicFn::SliceCastLenRemainder,
                    &[(IrVal::Scalar(len), TypeId::USIZE)],
                    None,
                ) {
                    let text = "' does not divide exactly into destination elements";
                    this.panic_fmt("slice length '", len, text, None);
                }
            });
        }
        let new_len = self.b.binop_imm(BinOp::Divu, bytes, de as i64);
        let dlen = self.b.binop_imm(BinOp::Add, dst, psz);
        self.b.store(dlen, new_len, ptr_sk);
        IrVal::Addr(dst)
    }

    pub(super) fn emit_u32_bits_to_f32(&mut self, bits: ValueId) -> ValueId {
        let slot = self.b.alloc_synthetic_struct(4, 4);
        let addr = self.b.local_addr(slot);
        self.b.store(addr, bits, StoreKind::I32);
        let fv = self.b.load(addr, LoadKind::F32);
        self.b.mark_f32(fv)
    }

    pub(super) fn emit_f32_to_u32_bits(&mut self, val: ValueId) -> ValueId {
        let slot = self.b.alloc_synthetic_struct(4, 4);
        let addr = self.b.local_addr(slot);
        self.b.store(addr, val, StoreKind::F32);
        self.b.load(addr, LoadKind::U32)
    }

    pub(super) fn emit_f16_to_f32(&mut self, h_bits: ValueId) -> ValueId {
        let bits = self.b.widen_half_bits(h_bits, BinFormat::F16);
        self.emit_u32_bits_to_f32(bits)
    }

    pub(super) fn emit_f32_to_f16(&mut self, val: ValueId) -> ValueId {
        let bits = self.emit_f32_to_u32_bits(val);
        self.b
            .narrow_float_bits(bits, BinFormat::F32, BinFormat::F16)
    }

    pub(super) fn emit_f64_to_f16(&mut self, val: ValueId) -> ValueId {
        let bits = self.b.fp_cast(FpCastKind::FpBits, val);
        self.b
            .narrow_float_bits(bits, BinFormat::F64, BinFormat::F16)
    }

    pub(super) fn select_i64(
        &mut self,
        cond: ValueId,
        then_v: ValueId,
        else_v: ValueId,
    ) -> ValueId {
        let zero = self.b.imm(0);
        let mask = self.b.binop(BinOp::Sub, zero, cond);
        let diff = self.b.binop(BinOp::Xor, then_v, else_v);
        let masked = self.b.binop(BinOp::And, diff, mask);
        self.b.binop(BinOp::Xor, else_v, masked)
    }
}
