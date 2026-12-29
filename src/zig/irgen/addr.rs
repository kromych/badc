//! Addresses, and the loads, stores, copies, and clears through them.

use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::offset_align;
use crate::badc_codegen::ssa::build::SsaBuilder;

/// An address, and the alignment that is known of it. That can be lower than the alignment of
/// the type of the object there, and every access through the address states it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Addr {
    pub(super) ptr: ValueId,
    align: u32,
}

impl Addr {
    pub(super) fn new(ptr: ValueId, align: u64) -> Self {
        let align = align.clamp(1, 1 << 31) as u32;
        Self { ptr, align }
    }

    /// Whether an object that is aligned to `align` can be here.
    pub(super) fn is_aligned(self, align: u64) -> bool {
        u64::from(self.align) >= align
    }

    /// The address `off` bytes after this one.
    pub(super) fn at(self, b: &mut SsaBuilder, off: u64) -> Self {
        let ptr = match off {
            0 => self.ptr,
            _ => b.binop_imm(BinOp::Add, self.ptr, off as i64),
        };
        let align = offset_align(self.align, off as i64);
        Self { ptr, align }
    }

    /// The address `off` bytes after this one, where `off` is a multiple of `unit`.
    pub(super) fn at_multiple(self, b: &mut SsaBuilder, off: ValueId, unit: u64) -> Self {
        let ptr = b.binop(BinOp::Add, self.ptr, off);
        let align = offset_align(self.align, unit as i64);
        Self { ptr, align }
    }

    pub(super) fn load(self, b: &mut SsaBuilder, kind: LoadKind) -> ValueId {
        b.load_at(self.ptr, kind, false, self.stated(kind.bytes()))
    }

    pub(super) fn store(self, b: &mut SsaBuilder, v: ValueId, kind: StoreKind) {
        b.store_at(self.ptr, v, kind, false, self.stated(kind.object_bytes()));
    }

    /// The alignment as an access to `width` bytes states it: 0 where it covers them.
    fn stated(self, width: u8) -> u8 {
        match self.align >= u32::from(width) {
            true => 0,
            false => self.align as u8,
        }
    }

    /// Copies the `size` bytes at `src` here.
    pub(super) fn copy_from(self, b: &mut SsaBuilder, src: Self, size: u64) {
        b.mcpy(self.ptr, src.ptr, size as i64, self.align.min(src.align));
    }

    /// Clears the `size` bytes here.
    pub(super) fn clear(self, b: &mut SsaBuilder, size: u64) {
        b.mzero(self.ptr, size as i64, self.align);
    }

    /// The address `ptr`, which is `a` or `b`.
    pub(super) fn one_of(ptr: ValueId, a: Self, b: Self) -> Self {
        let align = a.align.min(b.align);
        Self { ptr, align }
    }
}
