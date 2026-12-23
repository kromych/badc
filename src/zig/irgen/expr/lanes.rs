//! Vector lanes: at multiples of the element's size, or packed by bit size
//! where `TypeTable::packed_lanes` says the element's bit size is not its
//! byte size, lane `i` at bit `i * width`.

use super::{FnIrGen, IrVal, host_load_kind};
use crate::badc_codegen::ir::{BinOp, LoadKind, ValueId};
use crate::zig::types::{TypeId, TypeKind};

/// A bit position in a host integer, known at compile time or at run time.
#[derive(Clone, Copy)]
pub(super) enum BitAt {
    Const(u32),
    Dyn(ValueId),
}

impl FnIrGen<'_, '_> {
    pub(super) fn bit_plus(&mut self, at: BitAt, n: u32) -> BitAt {
        match at {
            BitAt::Const(b) => BitAt::Const(b + n),
            BitAt::Dyn(_) if n == 0 => at,
            BitAt::Dyn(v) => BitAt::Dyn(self.b.binop_imm(BinOp::Add, v, i64::from(n))),
        }
    }

    /// The element type of the vector `vec_ty`.
    pub(super) fn lane_ty(&self, vec_ty: TypeId) -> TypeId {
        match self.types().get(vec_ty) {
            TypeKind::Vector(v) => v.child,
            _ => vec_ty,
        }
    }

    /// A temporary of the vector type `ty`, zeroed where its lanes are
    /// packed so that the bits past the last lane are 0.
    pub(super) fn alloc_vector_temp(&mut self, ty: TypeId) -> ValueId {
        let dst = self.alloc_temp_addr(ty);
        if self.types().packed_lanes(ty).is_some() {
            let size = self.types().size_of(ty) as i64;
            self.b
                .mzero(dst, size, self.types().align_of(ty).max(1) as u32);
        }
        dst
    }

    fn lane_addr(&mut self, base: ValueId, elem: TypeId, i: u32) -> ValueId {
        match i64::from(i) * self.types().size_of(elem) as i64 {
            0 => base,
            off => self.b.binop_imm(BinOp::Add, base, off),
        }
    }

    /// Lane `i` of the vector of type `vec_ty` at `base`.
    pub(super) fn load_lane(&mut self, base: ValueId, vec_ty: TypeId, i: u32) -> IrVal {
        let elem = self.lane_ty(vec_ty);
        match self.types().packed_lanes(vec_ty) {
            Some(w) => {
                let host = self.types().size_of(vec_ty);
                self.load_packed_field(base, host, BitAt::Const(i * w), w, elem)
            }
            None => {
                let at = self.lane_addr(base, elem, i);
                self.load_val_from_addr(at, elem)
            }
        }
    }

    /// Stores `v` in lane `i` of the vector of type `vec_ty` at `base`.
    pub(super) fn store_lane(&mut self, base: ValueId, vec_ty: TypeId, i: u32, v: IrVal) {
        let elem = self.lane_ty(vec_ty);
        match self.types().packed_lanes(vec_ty) {
            Some(w) => {
                let host = self.types().size_of(vec_ty);
                let bits = self.lane_bits(v, elem, w);
                self.store_packed_field(base, host, i * w, w, bits);
            }
            None => {
                let at = self.lane_addr(base, elem, i);
                self.copy_val_to_addr(v, at, elem);
            }
        }
    }

    /// The bits of a lane value `v` of type `elem` and `width` bits, or the
    /// address of its image when it is wider than 64 bits.
    fn lane_bits(&mut self, v: IrVal, elem: TypeId, width: u32) -> ValueId {
        match width > 64 {
            true => self.as_addr(v, elem),
            false => self.irval_to_packed_bits(v, elem),
        }
    }

    /// The addresses of the words of a host of `host` bytes, more than 8,
    /// that the bits from the run-time bit `bit` on lie in -- the word
    /// holding `bit`, and the next one or, when it is the last, that one --
    /// and `bit`'s offset in the first.
    fn dyn_words(&mut self, host_addr: ValueId, host: u64, bit: ValueId) -> [ValueId; 3] {
        let k = self.b.binop_imm(BinOp::Shru, bit, 6);
        let at_last = self.b.binop_imm(BinOp::Eq, k, host.div_ceil(8) as i64 - 1);
        let next = self.b.binop_imm(BinOp::Add, k, 1);
        let next = self.b.binop(BinOp::Sub, next, at_last);
        let [lo, hi] = [k, next].map(|w| {
            let off = self.b.binop_imm(BinOp::Shl, w, 3);
            self.b.binop(BinOp::Add, host_addr, off)
        });
        [lo, hi, self.b.binop_imm(BinOp::And, bit, 63)]
    }

    /// `extract_bits` at the run-time bit `bit`.
    pub(super) fn extract_bits_dyn(
        &mut self,
        host_addr: ValueId,
        host: u64,
        bit: ValueId,
    ) -> ValueId {
        if host <= 8 {
            let raw = self.b.load(host_addr, host_load_kind(host).0);
            return self.b.binop(BinOp::Shru, raw, bit);
        }
        let [lo_addr, hi_addr, off] = self.dyn_words(host_addr, host, bit);
        let lo = self.b.load(lo_addr, LoadKind::I64);
        let lo = self.b.binop(BinOp::Shru, lo, off);
        // `hi << (64 - off)`, which is 0 when `off` is 0.
        let hi = self.b.load(hi_addr, LoadKind::I64);
        let hi = self.b.binop_imm(BinOp::Shl, hi, 1);
        let rest = self.b.binop_imm(BinOp::Xor, off, 63);
        let hi = self.b.binop(BinOp::Shl, hi, rest);
        self.b.binop(BinOp::Or, lo, hi)
    }

    /// `v` of the array or vector type `src_ty` as the vector or array type
    /// `dst_ty`, element by element, when the vector's lanes are packed and
    /// so are not the array's bytes.
    pub(super) fn convert_packed_array(
        &mut self,
        v: IrVal,
        src_ty: TypeId,
        dst_ty: TypeId,
    ) -> Option<IrVal> {
        let (vec_ty, arr_ty) = match (self.types().get(src_ty), self.types().get(dst_ty)) {
            (TypeKind::Array(_), TypeKind::Vector(_)) => (dst_ty, src_ty),
            (TypeKind::Vector(_), TypeKind::Array(_)) => (src_ty, dst_ty),
            _ => return None,
        };
        self.types().packed_lanes(vec_ty)?;
        let len = match self.types().get(vec_ty) {
            TypeKind::Vector(v) => v.len,
            _ => 0,
        };
        let arr_elem = match self.types().get(arr_ty) {
            TypeKind::Array(a) => a.child,
            _ => arr_ty,
        };
        let src = self.as_addr(v, src_ty);
        let dst = self.alloc_vector_temp(dst_ty);
        for i in 0..len {
            if vec_ty == dst_ty {
                let at = self.lane_addr(src, arr_elem, i);
                let ev = self.load_val_from_addr(at, arr_elem);
                self.store_lane(dst, vec_ty, i, ev);
            } else {
                let ev = self.load_lane(src, vec_ty, i);
                let at = self.lane_addr(dst, arr_elem, i);
                self.copy_val_to_addr(ev, at, arr_elem);
            }
        }
        Some(IrVal::Addr(dst))
    }
}
