//! Packed bit access and computation of lvalue addresses.

use super::super::addr::Addr;
use super::super::wide_int::*;
use super::lanes::BitAt;
use super::{FnIrGen, IrVal, host_load_kind};
use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind, ValueId};
use crate::zig::ast::{ContainerLayout, PtrSize};
use crate::zig::hir::*;
use crate::zig::types::*;

/// The bits of a packed field, which are in memory when there are more than 64.
#[derive(Clone, Copy)]
pub(super) enum FieldBits {
    Word(ValueId),
    Image(Addr),
}

impl<'a, 'b> FnIrGen<'a, 'b> {
    /// The size in bytes of the host integer of the place `expr` and the bit
    /// offset of `expr` in it, when `expr` is a field of a packed struct, a
    /// projection of one, the pointee of a bit pointer, or a lane of packed
    /// lanes at a comptime-known index.
    pub(super) fn packed_bits(&self, expr: &HirExpr) -> Option<(u64, u32)> {
        let t = self.types();
        match &expr.kind {
            HirExprKind::Index { base, index } => {
                let (w, HirExprKind::Int(k)) = (t.packed_lanes(base.ty)?, &index.kind) else {
                    return None;
                };
                let (host, bit) = (self.packed_bits(base)).unwrap_or((t.size_of(base.ty), 0));
                Some((host, bit + u32::try_from(*k).ok()? * w))
            }
            HirExprKind::Field { base, field_idx } => match t.get(base.ty) {
                TypeKind::Struct(s) if s.layout == ContainerLayout::Packed => {
                    let f = s.fields.get(*field_idx).filter(|f| !f.is_comptime)?;
                    let (host, bit) =
                        (self.packed_bits(base)).unwrap_or((t.bit_size_of(base.ty).div_ceil(8), 0));
                    Some((host, bit + f.bit_offset))
                }
                _ => None,
            },
            HirExprKind::UnionPayload { base, .. } | HirExprKind::OptionalUnwrap { base, .. } => {
                self.packed_bits(base)
            }
            HirExprKind::Deref(inner) => match t.get(inner.ty) {
                TypeKind::Pointer(p) => {
                    (p.packed).map(|b| (u64::from(b.host_size), u32::from(b.bit_offset)))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The host address and size, the run-time bit and the width of a lane
    /// of packed lanes read at an index known only at run time, which it
    /// checks.
    pub(super) fn packed_lane_place(&mut self, expr: &HirExpr) -> Option<(Addr, u64, BitAt, u32)> {
        let HirExprKind::Index { base, index } = &expr.kind else {
            return None;
        };
        let w = self.types().packed_lanes(base.ty)?;
        let (host, bit) = (self.packed_bits(base)).unwrap_or((self.types().size_of(base.ty), 0));
        let len = match self.types().get(base.ty) {
            TypeKind::Vector(v) => v.len,
            _ => 0,
        };
        let host_addr = self.lower_lvalue(base);
        let iv = self.lower_expr(index);
        let idx = self.as_scalar(iv, index.ty);
        if self.safety {
            let len = self.b.imm(i64::from(len));
            self.check_index(idx, len, false);
        }
        let at = self.b.binop_imm(BinOp::Mul, idx, i64::from(w));
        let at = self.bit_plus(BitAt::Dyn(at), bit);
        Some((host_addr, host, at, w))
    }

    /// Bits `[bit, bit + width)` of the host integer of `host` bytes at
    /// `host_addr`, in the low bits of a 64-bit value; `width` is at most 64.
    /// A host wider than 8 bytes is read by its 64-bit words.
    pub(super) fn extract_bits(
        &mut self,
        host_addr: Addr,
        host: u64,
        bit: BitAt,
        width: u32,
    ) -> ValueId {
        let bit = match bit {
            BitAt::Const(b) => b,
            BitAt::Dyn(v) => return self.extract_bits_dyn(host_addr, host, v),
        };
        let (addr, lk, off) = match host {
            0..=8 => (host_addr, host_load_kind(host).0, bit),
            _ => (self.word_addr(host_addr, bit), LoadKind::I64, bit % 64),
        };
        let raw = addr.load(&mut self.b, lk);
        let lo = match off {
            0 => raw,
            _ => self.b.binop_imm(BinOp::Shru, raw, i64::from(off)),
        };
        if host <= 8 || off + width <= 64 {
            return lo;
        }
        let next = addr.at(&mut self.b, 8);
        let hi = next.load(&mut self.b, LoadKind::I64);
        let hi = self.b.binop_imm(BinOp::Shl, hi, i64::from(64 - off));
        self.b.binop(BinOp::Or, lo, hi)
    }

    /// Replaces bits `[bit, bit + width)` of the host integer of `host` bytes
    /// at `host_addr` with the low bits of `val`; `width` is at most 64.
    pub(super) fn insert_bits(
        &mut self,
        host_addr: Addr,
        host: u64,
        bit: u32,
        width: u32,
        val: ValueId,
    ) {
        let (lk, sk) = host_load_kind(host);
        if host <= 8 {
            return self.insert_word_bits(host_addr, lk, sk, bit, width, val);
        }
        let (addr, off) = (self.word_addr(host_addr, bit), bit % 64);
        let low = width.min(64 - off);
        self.insert_word_bits(addr, lk, sk, off, low, val);
        if low < width {
            let next = addr.at(&mut self.b, 8);
            let rest = self.b.binop_imm(BinOp::Shru, val, i64::from(low));
            self.insert_word_bits(next, lk, sk, 0, width - low, rest);
        }
    }

    fn insert_word_bits(
        &mut self,
        addr: Addr,
        lk: LoadKind,
        sk: StoreKind,
        off: u32,
        width: u32,
        val: ValueId,
    ) {
        let cur = addr.load(&mut self.b, lk);
        let mask = u64::MAX >> (64 - width);
        let cleared = self.b.binop_imm(BinOp::And, cur, !(mask << off) as i64);
        let masked = self.b.binop_imm(BinOp::And, val, mask as i64);
        let shifted = match off {
            0 => masked,
            _ => self.b.binop_imm(BinOp::Shl, masked, i64::from(off)),
        };
        let combined = self.b.binop(BinOp::Or, cleared, shifted);
        addr.store(&mut self.b, combined, sk);
    }

    /// The address of the 64-bit word of a host that holds bit `bit`.
    fn word_addr(&mut self, host_addr: Addr, bit: u32) -> Addr {
        host_addr.at(&mut self.b, u64::from(bit / 64) * 8)
    }

    /// Stores the field value `val` in bits `[bit, bit + width)` of the host
    /// integer of `host` bytes at `host_addr`.
    pub(super) fn store_packed_field(
        &mut self,
        host_addr: Addr,
        host: u64,
        bit: u32,
        width: u32,
        val: FieldBits,
    ) {
        if width == 0 || host == 0 {
            return;
        }
        let image = match val {
            FieldBits::Word(v) => return self.insert_bits(host_addr, host, bit, width, v),
            FieldBits::Image(addr) => addr,
        };
        for k in 0..width.div_ceil(64) {
            let word = image.at(&mut self.b, u64::from(k) * 8);
            let word = word.load(&mut self.b, LoadKind::I64);
            let w = (width - 64 * k).min(64);
            self.insert_bits(host_addr, host, bit + 64 * k, w, word);
        }
    }

    /// The bits of the value `v` of type `ty` of a packed field.
    pub(super) fn field_bits(&mut self, v: IrVal, ty: TypeId) -> FieldBits {
        if self.types().is_aggregate(ty) {
            let addr = self.as_addr(v, ty);
            let size = self.types().size_of(ty);
            if size > 8 {
                return FieldBits::Image(addr);
            }
            return FieldBits::Word(addr.load(&mut self.b, host_load_kind(size).0));
        }
        FieldBits::Word(match self.types().float_bits(ty) {
            Some(32) => {
                let sv = self.as_scalar(v, ty);
                self.emit_f32_to_u32_bits(sv)
            }
            Some(64) => {
                let sv = self.as_scalar(v, ty);
                let slot = self.b.alloc_synthetic_struct(8, 8);
                let addr = self.b.local_addr(slot);
                self.b.store(addr, sv, StoreKind::F64);
                self.b.load(addr, LoadKind::I64)
            }
            _ => self.as_scalar(v, ty),
        })
    }

    /// The field of type `field_ty` in bits `[bit, bit + width)` of the host
    /// integer of `host` bytes at `host_addr`.
    pub(super) fn load_packed_field(
        &mut self,
        host_addr: Addr,
        host: u64,
        bit: BitAt,
        width: u32,
        field_ty: TypeId,
    ) -> IrVal {
        if width == 0 || host == 0 {
            return if self.types().is_aggregate(field_ty) {
                IrVal::Addr(self.alloc_temp_addr(field_ty))
            } else {
                IrVal::Scalar(self.b.imm(0))
            };
        }
        let signed = (self.types().int_info(field_ty)).is_some_and(|(s, _)| s);
        let size = self.types().size_of(field_ty);
        if size > 8 {
            let dst = self.alloc_temp_addr(field_ty);
            for k in 0..size.div_ceil(8) as u32 {
                let w = width.saturating_sub(64 * k).min(64);
                let word = match w {
                    0 => self.b.imm(0),
                    _ => {
                        let at = self.bit_plus(bit, 64 * k);
                        self.extract_bits(host_addr, host, at, w)
                    }
                };
                let word = normalize_int(&mut self.b, word, signed, w as u16);
                let at = dst.at(&mut self.b, u64::from(k) * 8);
                at.store(&mut self.b, word, StoreKind::I64);
            }
            return IrVal::Addr(dst);
        }
        let shifted = self.extract_bits(host_addr, host, bit, width);
        let v = normalize_int(&mut self.b, shifted, signed, width as u16);
        if self.types().is_aggregate(field_ty) {
            let dst = self.alloc_temp_addr(field_ty);
            dst.store(&mut self.b, v, host_load_kind(size).1);
            return IrVal::Addr(dst);
        }
        match self.types().float_bits(field_ty) {
            Some(32) => IrVal::Scalar(self.emit_u32_bits_to_f32(v)),
            Some(64) => {
                let slot = self.b.alloc_synthetic_struct(8, 8);
                let addr = self.b.local_addr(slot);
                self.b.store(addr, v, StoreKind::I64);
                IrVal::Scalar(self.b.load(addr, LoadKind::F64))
            }
            _ => IrVal::Scalar(v),
        }
    }

    /// Stores the slice of the `len` elements at `ptr` at `dst`.
    pub(super) fn store_slice(&mut self, dst: Addr, ptr: ValueId, len: ValueId) {
        let sk = self.m.ptr_store_kind();
        dst.store(&mut self.b, ptr, sk);
        let at = dst.at(&mut self.b, self.m.ptr_size() as u64);
        at.store(&mut self.b, len, sk);
    }

    /// The pointer of the slice at `addr`, or the pointer there.
    pub(super) fn load_slice_ptr(&mut self, addr: Addr) -> ValueId {
        addr.load(&mut self.b, self.m.ptr_load_kind())
    }

    /// The length of the slice at `addr`.
    pub(super) fn load_slice_len(&mut self, addr: Addr) -> ValueId {
        let at = addr.at(&mut self.b, self.m.ptr_size() as u64);
        at.load(&mut self.b, self.m.ptr_load_kind())
    }

    pub(super) fn lower_lvalue(&mut self, expr: &HirExpr) -> Addr {
        let outer = core::mem::replace(&mut self.at, expr.span);
        let v = self.lower_place(expr);
        self.at = outer;
        v
    }

    fn lower_place(&mut self, expr: &HirExpr) -> Addr {
        match &expr.kind {
            HirExprKind::Local(lid) => self.local_addr(*lid),
            HirExprKind::Global(gid) => {
                let i = gid.0 as usize;
                let g = &self.m.hir.globals[i];
                let align = g.align.unwrap_or_else(|| self.types().align_of(g.ty));
                let ptr = if g.is_extern {
                    let sym = self.m.global_sym_indices[i].unwrap_or(0);
                    if g.is_threadlocal {
                        self.b.tls_addr_extern(sym)
                    } else {
                        self.b.imm_data_extern(sym)
                    }
                } else {
                    let off = self.m.global_offsets[i].unwrap_or(0);
                    if self.m.global_is_tls[i] {
                        self.b.tls_addr(off)
                    } else {
                        self.b.imm_data(off)
                    }
                };
                Addr::new(ptr, align)
            }
            HirExprKind::Deref(inner) => {
                let v = self.lower_expr(inner);
                let ptr = self.as_scalar(v, inner.ty);
                self.pointee_addr(ptr, inner.ty)
            }
            HirExprKind::SlicePtr(base) => self.lower_lvalue(base),
            HirExprKind::SliceLen(base) => {
                let base_addr = self.lower_lvalue(base);
                base_addr.at(&mut self.b, self.m.ptr_size() as u64)
            }
            // A packed place is addressed by its host integer.
            HirExprKind::Field { base, .. }
            | HirExprKind::UnionPayload { base, .. }
            | HirExprKind::OptionalUnwrap { base, .. }
            | HirExprKind::Index { base, .. }
                if self.packed_bits(expr).is_some() =>
            {
                self.lower_lvalue(base)
            }
            HirExprKind::Field { base, field_idx } => {
                let base_addr = self.lower_lvalue(base);
                let foff = match self.types().get(base.ty) {
                    TypeKind::Struct(s) => s.fields[*field_idx].offset,
                    _ => 0,
                };
                base_addr.at(&mut self.b, foff)
            }
            HirExprKind::Index { base, index } => {
                // The base is a place. Its pointer is loaded after the index
                // is evaluated, which can store to it.
                let base_addr = self.lower_lvalue(base);
                let iv = self.lower_expr(index);
                let idx = self.as_scalar(iv, index.ty);
                // The length an index is checked against, and whether a
                // sentinel follows it.
                let mut bound = None;
                let (first, elem_ty) = match self.types().get(base.ty).clone() {
                    TypeKind::Array(a) => {
                        bound = Some((Err(a.len), a.sentinel.is_some()));
                        (base_addr, a.child)
                    }
                    TypeKind::Vector(v) => {
                        bound = Some((Err(u64::from(v.len)), false));
                        (base_addr, v.child)
                    }
                    TypeKind::Pointer(p) => {
                        let ptr = self.load_slice_ptr(base_addr);
                        let child = match self.types().get(p.child) {
                            TypeKind::Array(a) if p.size == PtrSize::One => {
                                bound = Some((Err(a.len), a.sentinel.is_some()));
                                a.child
                            }
                            _ => p.child,
                        };
                        if p.size == PtrSize::Slice && self.safety {
                            let len = self.load_slice_len(base_addr);
                            bound = Some((Ok(len), p.sentinel.is_some()));
                        }
                        (self.pointee_addr(ptr, base.ty), child)
                    }
                    _ => (base_addr, TypeId::U8),
                };
                if let Some((len, sentinel)) = bound.filter(|_| self.safety) {
                    let len = len.unwrap_or_else(|n| self.b.imm(n as i64));
                    self.check_index(idx, len, sentinel);
                }
                let esz = self.types().size_of(elem_ty);
                if esz == 0 {
                    return first;
                }
                let off = if esz == 1 {
                    idx
                } else {
                    self.b.binop_imm(BinOp::Mul, idx, esz as i64)
                };
                first.at_multiple(&mut self.b, off, esz)
            }
            HirExprKind::UnionPayload {
                base,
                field_idx,
                checked,
            } => {
                let base_addr = self.lower_lvalue(base);
                if *checked && self.safety {
                    self.check_union_field(base_addr, base.ty, *field_idx);
                }
                let poff = match self.types().get(base.ty) {
                    TypeKind::Union(u) => u.payload_offset,
                    _ => 0,
                };
                base_addr.at(&mut self.b, poff)
            }
            HirExprKind::OptionalUnwrap { base, checked } => {
                let addr = self.lower_lvalue(base);
                if *checked && self.safety {
                    self.check_non_null(IrVal::Addr(addr), base.ty);
                }
                addr
            }
            HirExprKind::ErrorUnionPayload(inner) => {
                let base_addr = self.lower_lvalue(inner);
                let poff = self.types().error_union_payload_offset(expr.ty);
                base_addr.at(&mut self.b, poff)
            }
            _ => {
                let v = self.lower_expr(expr);
                self.as_addr(v, expr.ty)
            }
        }
    }
}
