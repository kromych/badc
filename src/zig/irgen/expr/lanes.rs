//! Vector lanes: at multiples of the element's size, or packed by bit size
//! where `TypeTable::packed_lanes` says the element's bit size is not its
//! byte size, lane `i` at bit `i * width`.

use super::super::addr::Addr;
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
    pub(super) fn alloc_vector_temp(&mut self, ty: TypeId) -> Addr {
        let dst = self.alloc_temp_addr(ty);
        if self.types().packed_lanes(ty).is_some() {
            self.clear(dst, ty);
        }
        dst
    }

    fn lane_addr(&mut self, base: Addr, elem: TypeId, i: u32) -> Addr {
        let off = u64::from(i) * self.types().size_of(elem);
        base.at(&mut self.b, off)
    }

    /// Lane `i` of the vector of type `vec_ty` at `base`.
    pub(super) fn load_lane(&mut self, base: Addr, vec_ty: TypeId, i: u32) -> IrVal {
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
    pub(super) fn store_lane(&mut self, base: Addr, vec_ty: TypeId, i: u32, v: IrVal) {
        let elem = self.lane_ty(vec_ty);
        match self.types().packed_lanes(vec_ty) {
            Some(w) => {
                let host = self.types().size_of(vec_ty);
                let bits = self.field_bits(v, elem);
                self.store_packed_field(base, host, i * w, w, bits);
            }
            None => {
                let at = self.lane_addr(base, elem, i);
                self.copy_val_to_addr(v, at, elem);
            }
        }
    }

    /// The addresses of the words of a host of `host` bytes, more than 8,
    /// that the bits from the run-time bit `bit` on lie in -- the word
    /// holding `bit`, and the next one or, when it is the last, that one --
    /// and `bit`'s offset in the first.
    fn dyn_words(&mut self, host_addr: Addr, host: u64, bit: ValueId) -> ([Addr; 2], ValueId) {
        let k = self.b.binop_imm(BinOp::Shru, bit, 6);
        let at_last = self.b.binop_imm(BinOp::Eq, k, host.div_ceil(8) as i64 - 1);
        let next = self.b.binop_imm(BinOp::Add, k, 1);
        let next = self.b.binop(BinOp::Sub, next, at_last);
        let words = [k, next].map(|w| {
            let off = self.b.binop_imm(BinOp::Shl, w, 3);
            host_addr.at_multiple(&mut self.b, off, 8)
        });
        (words, self.b.binop_imm(BinOp::And, bit, 63))
    }

    /// `extract_bits` at the run-time bit `bit`.
    pub(super) fn extract_bits_dyn(&mut self, host_addr: Addr, host: u64, bit: ValueId) -> ValueId {
        if host <= 8 {
            let raw = host_addr.load(&mut self.b, host_load_kind(host).0);
            return self.b.binop(BinOp::Shru, raw, bit);
        }
        let ([lo_addr, hi_addr], off) = self.dyn_words(host_addr, host, bit);
        let lo = lo_addr.load(&mut self.b, LoadKind::I64);
        let lo = self.b.binop(BinOp::Shru, lo, off);
        // `hi << (64 - off)`, which is 0 when `off` is 0.
        let hi = hi_addr.load(&mut self.b, LoadKind::I64);
        let hi = self.b.binop_imm(BinOp::Shl, hi, 1);
        let rest = self.b.binop_imm(BinOp::Xor, off, 63);
        let hi = self.b.binop(BinOp::Shl, hi, rest);
        self.b.binop(BinOp::Or, lo, hi)
    }

    /// Repack arrays whose element padding differs across a bit cast.
    pub(super) fn convert_packed_array(
        &mut self,
        v: IrVal,
        src_ty: TypeId,
        dst_ty: TypeId,
    ) -> Option<IrVal> {
        let chunks = self.types().bitcast_chunks(src_ty, dst_ty)?;
        let src = self.as_addr(v, src_ty);
        let dst = self.alloc_temp_addr(dst_ty);
        self.clear(dst, dst_ty);
        for (from, to, n) in chunks {
            let from_addr = src.at(&mut self.b, from / 8);
            let to_addr = dst.at(&mut self.b, to / 8);
            let byte = from_addr.load(&mut self.b, LoadKind::U8);
            let part = self.b.binop_imm(BinOp::Shru, byte, (from % 8) as i64);
            self.insert_bits(to_addr, 1, (to % 8) as u32, n, part);
        }
        Some(self.load_val_from_addr(dst, dst_ty))
    }
}
