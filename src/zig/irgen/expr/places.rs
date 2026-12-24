//! Packed bit access and computation of lvalue addresses.

use super::super::wide_int::*;
use super::lanes::BitAt;
use super::{FnIrGen, IrVal, host_load_kind};
use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind, ValueId};
use crate::zig::ast::{ContainerLayout, PtrSize};
use crate::zig::hir::*;
use crate::zig::types::*;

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
    pub(super) fn packed_lane_place(
        &mut self,
        expr: &HirExpr,
    ) -> Option<(ValueId, u64, BitAt, u32)> {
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
        host_addr: ValueId,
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
        let raw = self.b.load(addr, lk);
        let lo = match off {
            0 => raw,
            _ => self.b.binop_imm(BinOp::Shru, raw, i64::from(off)),
        };
        if host <= 8 || off + width <= 64 {
            return lo;
        }
        let next = self.b.binop_imm(BinOp::Add, addr, 8);
        let hi = self.b.load(next, LoadKind::I64);
        let hi = self.b.binop_imm(BinOp::Shl, hi, i64::from(64 - off));
        self.b.binop(BinOp::Or, lo, hi)
    }

    /// Replaces bits `[bit, bit + width)` of the host integer of `host` bytes
    /// at `host_addr` with the low bits of `val`; `width` is at most 64.
    pub(super) fn insert_bits(
        &mut self,
        host_addr: ValueId,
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
            let next = self.b.binop_imm(BinOp::Add, addr, 8);
            let rest = self.b.binop_imm(BinOp::Shru, val, i64::from(low));
            self.insert_word_bits(next, lk, sk, 0, width - low, rest);
        }
    }

    fn insert_word_bits(
        &mut self,
        addr: ValueId,
        lk: LoadKind,
        sk: StoreKind,
        off: u32,
        width: u32,
        val: ValueId,
    ) {
        let cur = self.b.load(addr, lk);
        let mask = u64::MAX >> (64 - width);
        let cleared = self.b.binop_imm(BinOp::And, cur, !(mask << off) as i64);
        let masked = self.b.binop_imm(BinOp::And, val, mask as i64);
        let shifted = match off {
            0 => masked,
            _ => self.b.binop_imm(BinOp::Shl, masked, i64::from(off)),
        };
        let combined = self.b.binop(BinOp::Or, cleared, shifted);
        self.b.store(addr, combined, sk);
    }

    /// The address of the 64-bit word of a host that holds bit `bit`.
    fn word_addr(&mut self, host_addr: ValueId, bit: u32) -> ValueId {
        match bit / 64 {
            0 => host_addr,
            w => self.b.binop_imm(BinOp::Add, host_addr, i64::from(w) * 8),
        }
    }

    /// Stores the field value `val`, from `irval_to_packed_bits`, in bits
    /// `[bit, bit + width)` of the host integer of `host` bytes at `host_addr`.
    pub(super) fn store_packed_field(
        &mut self,
        host_addr: ValueId,
        host: u64,
        bit: u32,
        width: u32,
        val: ValueId,
    ) {
        if width == 0 || host == 0 {
            return;
        }
        if width <= 64 {
            return self.insert_bits(host_addr, host, bit, width, val);
        }
        for k in 0..width.div_ceil(64) {
            let src = self.b.binop_imm(BinOp::Add, val, i64::from(k) * 8);
            let word = self.b.load(src, LoadKind::I64);
            let w = (width - 64 * k).min(64);
            self.insert_bits(host_addr, host, bit + 64 * k, w, word);
        }
    }

    /// The bits of `v` of type `ty`, or its address when `ty` is wider than 64 bits.
    pub(super) fn irval_to_packed_bits(&mut self, v: IrVal, ty: TypeId) -> ValueId {
        if self.types().is_aggregate(ty) {
            let addr = self.as_addr(v, ty);
            let size = self.types().size_of(ty);
            if size > 8 {
                return addr;
            }
            return self.b.load(addr, host_load_kind(size).0);
        }
        match self.types().float_bits(ty) {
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
        }
    }

    /// The field of type `field_ty` in bits `[bit, bit + width)` of the host
    /// integer of `host` bytes at `host_addr`.
    pub(super) fn load_packed_field(
        &mut self,
        host_addr: ValueId,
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
                let at = self.b.binop_imm(BinOp::Add, dst, i64::from(k) * 8);
                self.b.store(at, word, StoreKind::I64);
            }
            return IrVal::Addr(dst);
        }
        let shifted = self.extract_bits(host_addr, host, bit, width);
        let v = normalize_int(&mut self.b, shifted, signed, width as u16);
        if self.types().is_aggregate(field_ty) {
            let dst = self.alloc_temp_addr(field_ty);
            self.b.store(dst, v, host_load_kind(size).1);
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

    pub(super) fn lower_lvalue(&mut self, expr: &HirExpr) -> ValueId {
        let outer = core::mem::replace(&mut self.at, expr.span);
        let v = self.lower_place(expr);
        self.at = outer;
        v
    }

    fn lower_place(&mut self, expr: &HirExpr) -> ValueId {
        match &expr.kind {
            HirExprKind::Local(lid) => {
                let mut slot = self.local_slots[lid.0 as usize];
                if slot == 0 {
                    // A zero-size local's address still takes its alignment.
                    let loc = &self.f.locals[lid.0 as usize];
                    let al = loc.align.unwrap_or_else(|| self.types().align_of(loc.ty));
                    slot = match al > 8 {
                        true => self.b.alloc_synthetic_struct(1, al as i64),
                        false => self.b.alloc_synthetic_local(),
                    };
                    self.local_slots[lid.0 as usize] = slot;
                }
                self.b.local_addr(slot)
            }
            HirExprKind::Global(gid) => {
                let i = gid.0 as usize;
                let g = &self.m.hir.globals[i];
                if g.is_extern {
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
                }
            }
            HirExprKind::Deref(inner) => {
                let v = self.lower_expr(inner);
                self.as_scalar(v, inner.ty)
            }
            HirExprKind::SlicePtr(base) => self.lower_lvalue(base),
            HirExprKind::SliceLen(base) => {
                let base_addr = self.lower_lvalue(base);
                self.b
                    .binop_imm(BinOp::Add, base_addr, self.m.ptr_size() as i64)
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
                    TypeKind::Struct(s) => s.fields[*field_idx].offset as i64,
                    _ => 0,
                };
                if foff == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, foff)
                }
            }
            HirExprKind::Index { base, index } => {
                let iv = self.lower_expr(index);
                let idx = self.as_scalar(iv, index.ty);
                // The length an index is checked against, and whether a
                // sentinel follows it.
                let mut bound = None;
                let (ptr, elem_ty) = match self.types().get(base.ty).clone() {
                    TypeKind::Array(a) => {
                        bound = Some((Err(a.len), a.sentinel.is_some()));
                        (self.lower_lvalue(base), a.child)
                    }
                    TypeKind::Vector(v) => {
                        bound = Some((Err(u64::from(v.len)), false));
                        (self.lower_lvalue(base), v.child)
                    }
                    TypeKind::Pointer(p) => match p.size {
                        PtrSize::Slice => {
                            let ptr_lk = self.m.ptr_load_kind();
                            let saddr = self.lower_lvalue(base);
                            let ptr = self.b.load(saddr, ptr_lk);
                            if self.safety {
                                let at =
                                    self.b
                                        .binop_imm(BinOp::Add, saddr, self.m.ptr_size() as i64);
                                let len = self.b.load(at, ptr_lk);
                                bound = Some((Ok(len), p.sentinel.is_some()));
                            }
                            (ptr, p.child)
                        }
                        PtrSize::One => {
                            let pv = self.lower_expr(base);
                            let ptr = self.as_scalar(pv, base.ty);
                            let child = match self.types().get(p.child).clone() {
                                TypeKind::Array(a) => {
                                    bound = Some((Err(a.len), a.sentinel.is_some()));
                                    a.child
                                }
                                _ => p.child,
                            };
                            (ptr, child)
                        }
                        PtrSize::Many | PtrSize::C => {
                            let pv = self.lower_expr(base);
                            let ptr = self.as_scalar(pv, base.ty);
                            (ptr, p.child)
                        }
                    },
                    _ => (self.lower_lvalue(base), TypeId::U8),
                };
                if let Some((len, sentinel)) = bound.filter(|_| self.safety) {
                    let len = len.unwrap_or_else(|n| self.b.imm(n as i64));
                    self.check_index(idx, len, sentinel);
                }
                let esz = self.types().size_of(elem_ty) as i64;
                if esz == 0 {
                    return ptr;
                }
                let off = if esz == 1 {
                    idx
                } else {
                    self.b.binop_imm(BinOp::Mul, idx, esz)
                };
                self.b.binop(BinOp::Add, ptr, off)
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
                    TypeKind::Union(u) => u.payload_offset as i64,
                    _ => 0,
                };
                if poff == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, poff)
                }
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
                let poff = self.types().error_union_payload_offset(expr.ty) as i64;
                if poff == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, poff)
                }
            }
            _ => {
                let v = self.lower_expr(expr);
                self.as_addr(v, expr.ty)
            }
        }
    }
}
