//! Block-scope declarations (C99 6.7) and the initializers they carry.

use super::access::{
    access_align, repeat_byte, seg_copy_bytes, store_kind_for, store_kind_for_width,
};
use super::types::is_floating_scalar;
use super::*;
use crate::c5::ast::expr_ty;

impl<'a> Walker<'a> {
    /// Walk a local declaration, on the initializer's shape: no
    /// instruction without one (C99 6.7.8p10), a store for a scalar,
    /// and an `Inst::Mcpy` from the staged template for a brace list
    /// whose every element folded to a constant.
    pub(super) fn walk_decl(&mut self, b: &mut SsaBuilder, id: DeclId) -> Result<(), WalkError> {
        match self.ast.decl(id) {
            Decl::Local {
                sym: _,
                ty,
                slot_off,
                init,
            } => {
                let slot = *slot_off;
                let ty = *ty;
                let init_clone = init.clone();
                let temps = self.call_temps.len();
                self.emit_local_init(b, slot, ty, &init_clone)?;
                self.end_call_temps(b, temps);
                Ok(())
            }
            Decl::Vla {
                elem_size,
                ptr_slot,
                size_slot,
                dim,
                fill,
                align,
                ..
            } => {
                // C99 6.7.6.2: allocate `count * sizeof(elem)` bytes from the
                // stack via the alloca intrinsic, with room to round the base
                // up to `align` (C11 6.7.5), store the base pointer for decay
                // and the byte count for `sizeof`.
                let elem_size = *elem_size;
                let ptr_slot = *ptr_slot;
                let size_slot = *size_slot;
                let dim = *dim;
                let fill = *fill;
                let align = i64::from(*align);
                let n = self.walk_expr_rvalue(b, dim)?;
                let bytes = if elem_size == 1 {
                    n
                } else {
                    b.binop_imm(BinOp::Mul, n, elem_size)
                };
                b.store_local(size_slot, bytes, StoreKind::I64);
                let ptr = if align > 16 {
                    let padded = b.binop_imm(BinOp::Add, bytes, align - 16);
                    let raw = b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![padded]);
                    let up = b.binop_imm(BinOp::Add, raw, align - 1);
                    b.binop_imm(BinOp::And, up, -align)
                } else {
                    b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![bytes])
                };
                b.store_local(ptr_slot, ptr, StoreKind::I64);
                if let Some(byte) = fill {
                    self.fill_loop(b, ptr, bytes, byte, false);
                }
                Ok(())
            }
            Decl::StaticLocal { .. } => {
                // C99 6.2.4p3 + 6.7.8p4: storage and initializer live in
                // the data segment, so the body emits nothing and the
                // references resolve through the Glo path.
                Ok(())
            }
            Decl::Tag { .. } => Ok(()),
        }
    }

    /// Store a scalar `v` of type `src_ty` into the 16-byte `__int128`
    /// object at `dst_addr`: converted to 64 bits it fills the low half
    /// and its sign the high half (C99 6.3.1.3 / 6.3.1.8). The cast,
    /// initializer and assignment paths share it, since each would
    /// otherwise read the scalar as a struct-rvalue address. A floating
    /// source converts through [`Self::fp_to_int128`].
    pub(super) fn store_scalar_as_int128(
        &mut self,
        b: &mut SsaBuilder,
        dst_addr: ValueId,
        v: ValueId,
        src_ty: i64,
        dst_ty: i64,
    ) {
        if is_floating_scalar(src_ty) {
            let pair = self.fp_to_int128(b, v, !is_unsigned_ty(dst_ty));
            self.int128_store(b, dst_addr, pair);
            return;
        }
        let low_ty = with_signedness_of(Ty::LongLong as i64, src_ty);
        let low = self.convert_scalar_value(b, v, src_ty, low_ty);
        let store_kind = store_kind_for(low_ty, self.target);
        b.store(dst_addr, low, store_kind);
        let zero_extend = is_unsigned_ty(src_ty) || is_pointer_ty(src_ty);
        let high = if zero_extend {
            b.imm(0)
        } else {
            b.binop_imm(BinOp::Shr, low, 63)
        };
        let hi_addr = b.binop_imm(BinOp::Add, dst_addr, 8);
        b.store(hi_addr, high, store_kind);
    }

    /// Copy the `size` bytes staged at `src_data_off` into the local at
    /// `slot`, through volatile accesses when `vol` (C99 6.7.3p6).
    fn init_from_template(
        &mut self,
        b: &mut SsaBuilder,
        slot: i64,
        src_data_off: i64,
        size: i64,
        vol: bool,
    ) {
        let dst = b.local_addr(slot);
        let src = b.imm_data(src_data_off);
        let align = offset_align(SLOT_ALIGN, src_data_off);
        if vol {
            seg_copy_bytes(
                b,
                dst,
                AsmSeg::None,
                src,
                AsmSeg::None,
                size,
                align,
                false,
                true,
            );
        } else {
            b.mcpy(dst, src, size, align);
        }
    }

    /// Whether `elements` store every byte of `[0, size)`. A bit-field, a
    /// `long double` (whose storage may hold padding past its format) and an
    /// element of no known width store none for this purpose.
    fn elements_cover(&self, elements: &[crate::c5::ast::RuntimeInitElement], size: i64) -> bool {
        let mut spans: alloc::vec::Vec<(i64, i64)> = elements
            .iter()
            .filter(|e| e.bitfield.is_none())
            .filter_map(|e| {
                let bytes = match e.value {
                    RuntimeInitValue::Copy { bytes, .. } | RuntimeInitValue::Zero { bytes } => {
                        bytes
                    }
                    RuntimeInitValue::Expr(_) if is_long_double_scalar(e.ty) => 0,
                    // A pointer to a structure shares its band; only a
                    // structure value takes the structure's size.
                    RuntimeInitValue::Expr(_) if is_struct_value_ty(e.ty) => self.struct_size(e.ty),
                    RuntimeInitValue::Expr(_) => {
                        super::types::type_size_bytes(e.ty, self.target) as i64
                    }
                };
                (bytes > 0).then_some((e.offset, e.offset + bytes))
            })
            .collect();
        spans.sort_unstable();
        let mut reach = 0;
        for (start, end) in spans {
            if start > reach {
                return false;
            }
            reach = reach.max(end);
        }
        reach >= size
    }

    /// Store `byte` over the first `size` bytes of the local at `slot`,
    /// in place of copying a staged template: one `Mzero` for a zero byte,
    /// else whole units of the `SLOT_ALIGN`-aligned slot down to the tail,
    /// and past the inline bound a loop. A volatile object takes stores,
    /// which carry the flag, even for a zero byte (C99 6.7.3p6).
    fn init_fill(&mut self, b: &mut SsaBuilder, slot: i64, size: i64, byte: u8, vol: bool) {
        if size <= 0 {
            return;
        }
        let dst = b.local_addr(slot);
        let stores = byte != 0 || vol;
        if stores && mem_transfer_accesses(size, SLOT_ALIGN) > MAX_MEM_FILL_ACCESSES {
            let bytes = b.imm(size);
            self.fill_loop(b, dst, bytes, byte, vol);
            return;
        }
        Self::fill_inline(b, dst, (size, SLOT_ALIGN), byte, vol);
    }

    /// Store `byte` over `size` bytes at `dst`, aligned to `align`: one
    /// `Mzero` for a zero byte of an object that is not volatile, else a
    /// store a unit, no byte past `size` written.
    fn fill_inline(
        b: &mut SsaBuilder,
        dst: ValueId,
        (size, align): (i64, u32),
        byte: u8,
        vol: bool,
    ) {
        if byte == 0 && !vol {
            b.mzero(dst, size, align);
            return;
        }
        for (off, width) in mem_transfer_chunks(size, align) {
            let p = if off == 0 {
                dst
            } else {
                b.binop_imm(BinOp::Add, dst, off)
            };
            let v = b.imm(repeat_byte(byte, width));
            b.store_vol(p, v, store_kind_for_width(width), vol);
        }
    }

    /// Store `byte` over `bytes` bytes at `dst` with a loop of 8-byte
    /// stores. The count rounds up to a multiple of 8, which stays
    /// inside the object: a frame slot and an `alloca` allocation are
    /// both 8-aligned and sized in units of at least that.
    fn fill_loop(&mut self, b: &mut SsaBuilder, dst: ValueId, bytes: ValueId, byte: u8, vol: bool) {
        let cursor = b.alloc_synthetic_local();
        let rounded = b.binop_imm(BinOp::Add, bytes, 7);
        let rounded = b.binop_imm(BinOp::And, rounded, -8);
        let end = b.binop(BinOp::Add, dst, rounded);
        b.store_local(cursor, dst, StoreKind::I64);
        let header = b.new_block();
        let body = b.new_block();
        let after = b.new_block();
        b.jmp(header);
        b.switch_to(header);
        let p = b.load_local(cursor, LoadKind::I64);
        let more = b.binop(BinOp::Ult, p, end);
        b.branch_zero(more, after, body);
        b.switch_to(body);
        let v = b.imm(repeat_byte(byte, 8));
        b.store_vol(p, v, StoreKind::I64, vol);
        let next = b.binop_imm(BinOp::Add, p, 8);
        b.store_local(cursor, next, StoreKind::I64);
        b.jmp(header);
        b.switch_to(after);
    }

    /// Emit the initialization of a frame slot from a [`LocalInit`].
    /// Shared by local-variable declarations (`Decl::Local`) and
    /// block-scope compound literals (`Expr::CompoundLiteral`), both
    /// of which lower the same C99 6.7.8 / 6.5.2.5 initializer
    /// shapes into the same slot.
    pub(super) fn emit_local_init(
        &mut self,
        b: &mut SsaBuilder,
        slot: i64,
        ty: i64,
        init: &LocalInit,
    ) -> Result<(), WalkError> {
        self.init_atomic_storage(b, slot, ty);
        match init {
            // An object declared without an initializer is indeterminate
            // each time its declaration is reached (C17 6.2.4p6). Stating
            // it for a scalar keeps a value from an earlier pass round a
            // loop from reaching the next; an array or aggregate is left to
            // the passes that split it.
            LocalInit::None if self.wide_ld(ty) => Ok(()),
            LocalInit::None => {
                let kind = store_kind_for(ty, self.target);
                if self.optimize
                    && matches!(
                        kind,
                        StoreKind::I8 | StoreKind::I16 | StoreKind::I32 | StoreKind::I64
                    )
                    && !is_struct_value_ty(ty)
                    && !self.quals.is_volatile_object_ty(ty)
                    && !self.quals.is_atomic_object_ty(ty)
                    && !self.fun.array_slots.contains(&slot)
                    && !self
                        .fun
                        .multi_cell_slots
                        .iter()
                        .any(|&(base, _)| base == slot)
                {
                    let u = b.undef();
                    b.store_local(slot, u, kind);
                }
                Ok(())
            }
            LocalInit::Scalar(init_id) => {
                let v = self.walk_copy_operand(b, *init_id)?;
                if self.wide_ld(ty) {
                    let dst = b.local_addr(slot);
                    self.ld_copy(b, dst, v, 0);
                    return Ok(());
                }
                // C99 6.7.8p13: a struct-value initializer copies the
                // source's bytes, `v` being the source address. A scalar
                // source of a 128-bit slot is widened into it instead --
                // `v` is then a value, and an Mcpy from it would
                // fault.
                if is_struct_value_ty(ty) {
                    let dst = b.local_addr(slot);
                    let src_ty = expr_ty(self.ast.expr(*init_id)).unwrap_or(ty);
                    if self.is_int128_value_ty(ty) && !is_struct_ty(src_ty) {
                        self.store_scalar_as_int128(b, dst, v, src_ty, ty);
                        return Ok(());
                    }
                    let size = self.struct_size(ty);
                    let align = self.struct_align(ty);
                    let (src_vol, dst_vol) = (self.expr_is_volatile(*init_id), is_volatile_ty(ty));
                    if src_vol || dst_vol {
                        seg_copy_bytes(
                            b,
                            dst,
                            AsmSeg::None,
                            v,
                            AsmSeg::None,
                            size,
                            align,
                            src_vol,
                            dst_vol,
                        );
                    } else {
                        b.mcpy(dst, v, size, align);
                    }
                    return Ok(());
                }
                let kind = store_kind_for(ty, self.target);
                // A direct `StoreLocal` keeps the slot mem2reg-promotable.
                // The `F32` s-view store is narrowed by the per-arch emit
                // when the value is still double.
                b.store_local_vol(slot, v, kind, self.quals.is_volatile_object_ty(ty));
                Ok(())
            }
            LocalInit::Aggregate {
                src_data_off,
                size_bytes,
            } => {
                self.init_from_template(b, slot, *src_data_off, *size_bytes, is_volatile_ty(ty));
                Ok(())
            }
            LocalInit::Fill { byte, size_bytes } => {
                self.init_fill(b, slot, *size_bytes, *byte, is_volatile_ty(ty));
                Ok(())
            }
            LocalInit::Runtime {
                zero_init,
                elements,
                ..
            } => {
                // C99 6.7.8p19 zero prelude (if the parser emitted one),
                // ahead of the per-element stores; elements storing every
                // byte leave it nothing to zero.
                let zero_init = zero_init.filter(|z| {
                    let size = match *z {
                        LocalInitPrelude::Template { size_bytes, .. }
                        | LocalInitPrelude::Fill { size_bytes, .. } => size_bytes,
                    };
                    !self.elements_cover(elements, size)
                });
                match &zero_init {
                    Some(LocalInitPrelude::Template {
                        src_data_off,
                        size_bytes,
                    }) => self.init_from_template(
                        b,
                        slot,
                        *src_data_off,
                        *size_bytes,
                        is_volatile_ty(ty),
                    ),
                    Some(LocalInitPrelude::Fill { byte, size_bytes }) => {
                        self.init_fill(b, slot, *size_bytes, *byte, is_volatile_ty(ty))
                    }
                    None => {}
                }
                for elem in elements {
                    let value = match elem.value {
                        // A range designator copies the bytes of the
                        // range's first, already-stored span. It is a bit
                        // copy, so scalar widths use integer kinds: an
                        // f32 sNaN through a float register would
                        // quieten.
                        RuntimeInitValue::Copy { src_off, bytes } => {
                            debug_assert!(elem.bitfield.is_none());
                            let base = b.local_addr(slot);
                            let dst = if elem.offset == 0 {
                                base
                            } else {
                                b.binop_imm(BinOp::Add, base, elem.offset)
                            };
                            let src = if src_off == 0 {
                                base
                            } else {
                                b.binop_imm(BinOp::Add, base, src_off)
                            };
                            let scalar = !(is_struct_value_ty(elem.ty));
                            let kinds = match bytes {
                                1 => Some((LoadKind::U8, StoreKind::I8)),
                                2 => Some((LoadKind::U16, StoreKind::I16)),
                                4 => Some((LoadKind::U32, StoreKind::I32)),
                                8 => Some((LoadKind::I64, StoreKind::I64)),
                                _ => None,
                            };
                            match kinds {
                                Some((lk, sk)) if scalar => {
                                    let vol = is_volatile_ty(elem.ty) || is_volatile_ty(ty);
                                    let v = b.load_vol(src, lk, vol);
                                    b.store_vol(dst, v, sk, vol);
                                }
                                // Both ends are offsets into the same
                                // 8-aligned frame slot.
                                _ => {
                                    let align = offset_align(SLOT_ALIGN, elem.offset)
                                        .min(offset_align(SLOT_ALIGN, src_off));
                                    if is_volatile_ty(ty) {
                                        seg_copy_bytes(
                                            b,
                                            dst,
                                            AsmSeg::None,
                                            src,
                                            AsmSeg::None,
                                            bytes,
                                            align,
                                            true,
                                            true,
                                        );
                                    } else {
                                        b.mcpy(dst, src, bytes, align);
                                    }
                                }
                            }
                            continue;
                        }
                        RuntimeInitValue::Zero { bytes } => {
                            let base = b.local_addr(slot);
                            let dst = if elem.offset == 0 {
                                base
                            } else {
                                b.binop_imm(BinOp::Add, base, elem.offset)
                            };
                            let span = (bytes, offset_align(SLOT_ALIGN, elem.offset));
                            Self::fill_inline(b, dst, span, 0, is_volatile_ty(ty));
                            continue;
                        }
                        RuntimeInitValue::Expr(value) => value,
                    };
                    let v = match elem.bitfield {
                        Some(bf) => self.bitfield_store_value(b, bf, value)?,
                        None => self.walk_copy_operand(b, value)?,
                    };
                    let base = b.local_addr(slot);
                    let addr = if elem.offset == 0 {
                        base
                    } else {
                        b.binop_imm(BinOp::Add, base, elem.offset)
                    };
                    // A bitfield member: read-modify-write the storage unit
                    // rather than a full-width store, so adjacent bitfields
                    // in the same unit are preserved (the slot was
                    // zero-seeded, so the field's own bits start clear).
                    if let Some(bf) = elem.bitfield {
                        // Frame storage is always in the generic space.
                        self.store_into_bitfield(
                            b,
                            addr,
                            bf,
                            v,
                            AsmSeg::None,
                            is_volatile_ty(elem.ty) || is_volatile_ty(ty),
                            access_align(
                                offset_align(SLOT_ALIGN, elem.offset),
                                bf.unit_size as u32,
                            ),
                        );
                        continue;
                    }
                    // C99 6.7.8p13: a struct or union member initialized
                    // by one expression of compatible type copies the
                    // source's bytes from the address `v` holds, rather
                    // than storing it as a scalar.
                    let vol = is_volatile_ty(elem.ty) || is_volatile_ty(ty);
                    if self.wide_ld(elem.ty) {
                        let align = access_align(offset_align(SLOT_ALIGN, elem.offset), 8);
                        self.ld_copy(b, addr, v, align);
                        continue;
                    }
                    if is_struct_value_ty(elem.ty) {
                        let size = self.struct_size(elem.ty);
                        let align = self.struct_align(elem.ty);
                        let src_vol = self.expr_is_volatile(value);
                        if vol || src_vol {
                            seg_copy_bytes(
                                b,
                                addr,
                                AsmSeg::None,
                                v,
                                AsmSeg::None,
                                size,
                                align,
                                src_vol,
                                vol,
                            );
                        } else {
                            b.mcpy(addr, v, size, align);
                        }
                        continue;
                    }
                    let kind = store_kind_for(elem.ty, self.target);
                    b.store_vol(addr, v, kind, vol);
                }
                Ok(())
            }
        }
    }
}
