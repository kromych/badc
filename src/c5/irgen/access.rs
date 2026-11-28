//! Object access: the load / store kind an access takes, its alignment,
//! its address space, and the aggregate copies.

use super::atomic::RmwPlace;
use super::*;
use crate::c5::ast::{expr_ty, mem_transfer_unit};

impl<'a> Walker<'a> {
    /// Alignment the address of the member at `field_off` in the
    /// aggregate `obj` names is proven to satisfy, as [`Inst::Load`]
    /// records it: zero when it already covers `width`. C99 6.3.2.3p7
    /// lets the aggregate's own alignment stand for the base address,
    /// and an unresolved layout keeps the natural assumption.
    pub(super) fn member_align(&self, obj: ExprId, field_off: i64, width: u32) -> u8 {
        let Some(base) = self.object_align(obj) else {
            return 0;
        };
        access_align(offset_align(base, field_off), width)
    }

    /// Alignment the address of the aggregate `e` names: its type's, or,
    /// for a member or an element of an enclosing object, that object's
    /// lowered by the member offset or the element stride, as a packed
    /// aggregate's members are only as aligned as the aggregate itself. An
    /// element of an array whose own alignment is not known takes its type's.
    fn object_align(&self, e: ExprId) -> Option<u32> {
        // A link of a member chain asks about the whole chain under it.
        if !matches!(self.ast.expr(e), Expr::Member { .. } | Expr::Index { .. }) {
            return self.object_align_of(e);
        }
        if let Some(&held) = self.aligns.borrow().get(&e) {
            return held;
        }
        let a = self.object_align_of(e);
        self.aligns.borrow_mut().insert(e, a);
        a
    }

    /// [`Self::object_align`] of `e` from that of the object it is part of.
    fn object_align_of(&self, e: ExprId) -> Option<u32> {
        match self.ast.expr(e) {
            Expr::Member { obj, field_off, .. } => {
                Some(offset_align(self.object_align(*obj)?, *field_off))
            }
            Expr::Index { array, ty, .. } => {
                let stride = match self.struct_align_opt(*ty) {
                    Some(_) => self.struct_size(*ty),
                    None => super::types::type_size_bytes(*ty, self.target) as i64,
                };
                let base = self
                    .object_align(*array)
                    .or_else(|| self.struct_align_opt(*ty))?;
                Some(offset_align(base, stride.max(1)))
            }
            other => expr_ty(other).and_then(|t| self.struct_align_opt(t)),
        }
    }

    /// [`Self::member_align`] for an lvalue expression: only a member
    /// access lowers the bound.
    pub(super) fn lvalue_align(&self, id: ExprId, width: u32) -> u8 {
        match self.ast.expr(id) {
            Expr::Member { obj, field_off, .. } => self.member_align(*obj, *field_off, width),
            _ => 0,
        }
    }

    /// True when the expression's type tag carries the volatile
    /// qualifier (C99 6.7.3). A member access inherits the qualifiers
    /// of the object reached through (C99 6.5.2.3p3-4) and qualifying
    /// an array qualifies its elements (C99 6.7.3p8), so the member and
    /// subscript chain is walked to the base that carries the
    /// qualifier.
    pub(super) fn expr_is_volatile(&self, id: ExprId) -> bool {
        let e = self.ast.expr(id);
        if expr_ty(e).is_some_and(is_volatile_ty) {
            return true;
        }
        let (Expr::Member { obj: base, .. } | Expr::Index { array: base, .. }) = e else {
            return false;
        };
        // A link of a member chain asks about the whole chain under it.
        if let Some(&held) = self.volatiles.borrow().get(&id) {
            return held;
        }
        let v = self.expr_is_volatile(*base);
        self.volatiles.borrow_mut().insert(id, v);
        v
    }

    /// Segment override for an access to an lvalue of type `ty`.
    /// `AsmSeg::None` for the generic space. Only the x86 encoder emits
    /// segment prefixes; elsewhere a qualified access is an error rather
    /// than a silently generic one.
    pub(super) fn access_seg(&self, id: ExprId, ty: i64) -> Result<AsmSeg, WalkError> {
        match segment_of_object_ty(ty) {
            None => Ok(AsmSeg::None),
            Some(_) if !self.target.is_x86_64() => Err(WalkError::UnsupportedExpr {
                id,
                kind: "__seg_gs/__seg_fs access (x86 only)",
            }),
            Some(seg) => Ok(asm_seg_of(seg)),
        }
    }

    /// The type of `id` when it is an aggregate rvalue whose bytes sit
    /// in a named address space. The address-as-value production is
    /// segment-neutral; the copy consumers (assignment, initialization,
    /// argument and return passing, 128-bit half loads) read the bytes
    /// and are not.
    pub(super) fn seg_aggregate_ty(&self, id: ExprId) -> Option<i64> {
        expr_ty(self.ast.expr(id))
            .filter(|t| is_struct_value_ty(*t) && segment_of_object_ty(*t).is_some())
    }

    /// Walk `id` as an rvalue a copy consumer will read the bytes of.
    /// An aggregate in a named address space is copied into a frame slot
    /// through that segment first and the slot's address stands in;
    /// every other expression walks unchanged.
    pub(super) fn walk_copy_operand(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
    ) -> Result<ValueId, WalkError> {
        let v = self.walk_expr_rvalue(b, id)?;
        self.flatten_copy_operand(b, id, v)
    }

    /// [`Self::walk_copy_operand`] for a site that has already walked
    /// the operand and holds its address.
    pub(super) fn flatten_copy_operand(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        v: ValueId,
    ) -> Result<ValueId, WalkError> {
        let Some(ty) = self.seg_aggregate_ty(id) else {
            return Ok(v);
        };
        let seg = self.access_seg(id, ty)?;
        let size = self.struct_size(ty);
        let align = self.struct_align(ty);
        let slot = b.alloc_synthetic_struct(size, i64::from(align));
        let dst = b.local_addr(slot);
        let vol = is_volatile_ty(ty) || self.expr_is_volatile(id);
        seg_copy_bytes(b, dst, AsmSeg::None, v, seg, size, align, vol, false);
        Ok(dst)
    }

    /// The 16-byte object a `long double` value `v` of `ty` crosses a call
    /// as where the ABI moves it that way (`long_double_agg_desc`): the
    /// value in the storage format. Yields its address.
    pub(super) fn long_double_image(&self, b: &mut SsaBuilder, v: ValueId, ty: i64) -> ValueId {
        let slot = b.alloc_synthetic_struct(16, 16);
        let addr = b.local_addr(slot);
        b.store(addr, v, store_kind_for(ty, self.target));
        addr
    }

    /// Whether a value of type `ty` crosses a call on `conv`, as an argument
    /// or the result, in the FP register bank rather than as a `long double`
    /// image.
    pub(super) fn crosses_in_fp_reg(&self, conv: crate::c5::codegen::CallConv, ty: i64) -> bool {
        super::types::is_floating_scalar(ty)
            && !(is_long_double_scalar(ty)
                && crate::c5::compiler::long_double_agg_desc(self.target, conv).is_some())
    }

    /// Volatility of a read-modify-write access. A slot is the object's
    /// own storage, so its top-level qualifier governs (C99 6.7.5.1p1);
    /// a place reached through an address keeps the whole-tag reading,
    /// which over-approximates the level the qualifier sits at.
    pub(super) fn rmw_is_volatile(&self, place: &RmwPlace, ty: i64, lvalue: ExprId) -> bool {
        match place {
            RmwPlace::Slot(_) => is_volatile_object_ty(ty),
            _ => is_volatile_ty(ty) || self.expr_is_volatile(lvalue),
        }
    }
}

/// Alignment `at` as [`Inst::Load`] records it for a `width`-byte
/// access: zero once it already covers the width.
pub(super) fn access_align(at: u32, width: u32) -> u8 {
    if at >= width { 0 } else { at as u8 }
}

/// Byte width of a scalar load kind.
pub(super) fn load_kind_width(kind: LoadKind) -> u32 {
    match kind {
        LoadKind::I8 | LoadKind::U8 => 1,
        LoadKind::I16 | LoadKind::U16 => 2,
        LoadKind::I32 | LoadKind::U32 | LoadKind::F32 => 4,
        LoadKind::I64 | LoadKind::F64 => 8,
        LoadKind::F80 | LoadKind::F128 | LoadKind::V128 => 16,
        LoadKind::V256 => 32,
        LoadKind::V512 => 64,
        LoadKind::SveVector | LoadKind::SvePredicate => 0,
    }
}

/// Byte width of a scalar store kind.
pub(super) fn store_kind_width(kind: StoreKind) -> u32 {
    match kind {
        StoreKind::I8 => 1,
        StoreKind::I16 => 2,
        StoreKind::I32 | StoreKind::F32 => 4,
        StoreKind::I64 | StoreKind::F64 => 8,
        StoreKind::F80 | StoreKind::F128 | StoreKind::V128 => 16,
        StoreKind::V256 => 32,
        StoreKind::V512 => 64,
    }
}

/// Integer load kind for a `width`-byte access. Unsigned below eight
/// bytes: a bit transfer must not sign-extend from the unit's top bit.
pub(super) fn load_kind_for_width(width: u32) -> LoadKind {
    match width {
        1 => LoadKind::U8,
        2 => LoadKind::U16,
        4 => LoadKind::U32,
        _ => LoadKind::I64,
    }
}

/// Integer store kind for a `width`-byte access.
pub(super) fn store_kind_for_width(width: u32) -> StoreKind {
    match width {
        1 => StoreKind::I8,
        2 => StoreKind::I16,
        4 => StoreKind::I32,
        _ => StoreKind::I64,
    }
}

/// Map a c5 type tag to the matching `LoadKind`. Mirrors
/// `compiler::types::load_op_for`.
pub(super) fn load_kind_for(ty: i64, target: Target) -> LoadKind {
    // A wide-format `long double` object narrows to the f64 the
    // compute path carries as it loads.
    if is_long_double_scalar(ty) {
        match target.long_double() {
            LongDoubleKind::X87 => return LoadKind::F80,
            LongDoubleKind::Binary128 => return LoadKind::F128,
            LongDoubleKind::F64 => {}
        }
    }
    // The SSA backend loads a `double` into an FP register.
    load_kind(ty, target, LoadKind::F64)
}

/// Map the type-system segment qualifier onto the IR's segment tag.
fn asm_seg_of(seg: Segment) -> AsmSeg {
    match seg {
        Segment::Gs => AsmSeg::Gs,
        Segment::Fs => AsmSeg::Fs,
    }
}

/// Scalar load from `addr`, riding `seg`'s override when the lvalue's
/// type named an address space. Every scalar lvalue read routes here.
/// Copy `size` bytes from `src` to `dst` in the widest chunks the
/// endpoint alignment allows, each endpoint riding its own segment
/// override and volatility. `Inst::Mcpy` carries neither, so a copy
/// with a qualified endpoint -- either or both -- takes this cover.
/// Past the inline access bound the whole units copy in a loop.
#[allow(clippy::too_many_arguments)]
pub(super) fn seg_copy_bytes(
    b: &mut SsaBuilder,
    dst: ValueId,
    dst_seg: AsmSeg,
    src: ValueId,
    src_seg: AsmSeg,
    size: i64,
    align: u32,
    src_vol: bool,
    dst_vol: bool,
) {
    let unit = i64::from(mem_transfer_unit(align));
    let looped = if mem_transfer_accesses(size, align) > MAX_MEM_FILL_ACCESSES {
        size / unit * unit
    } else {
        0
    };
    if looped > 0 {
        let ends = [(src, src_seg, src_vol), (dst, dst_seg, dst_vol)];
        copy_loop(b, ends, looped, unit as u32);
    }
    for (off, width) in mem_transfer_chunks(size - looped, align) {
        let off = off + looped;
        let at = |b: &mut SsaBuilder, base: ValueId| {
            if off == 0 {
                base
            } else {
                b.binop_imm(BinOp::Add, base, off)
            }
        };
        let chunk_align = offset_align(align, off).min(u32::from(u8::MAX)) as u8;
        let sp = at(b, src);
        let v = load_place(
            b,
            sp,
            load_kind_for_width(width),
            src_seg,
            src_vol,
            chunk_align,
        );
        let dp = at(b, dst);
        store_place(
            b,
            dp,
            v,
            store_kind_for_width(width),
            dst_seg,
            dst_vol,
            chunk_align,
        );
    }
}

/// Copy `bytes` bytes, a multiple of `unit`, between the `(address,
/// segment, volatile)` ends `[source, destination]` with one `unit`-wide
/// load and store per iteration of an indexed loop.
fn copy_loop(b: &mut SsaBuilder, ends: [(ValueId, AsmSeg, bool); 2], bytes: i64, unit: u32) {
    let [(src, src_seg, src_vol), (dst, dst_seg, dst_vol)] = ends;
    let cursor = b.alloc_synthetic_local();
    let start = b.imm(0);
    b.store_local(cursor, start, StoreKind::I64);
    let end = b.imm(bytes);
    let header = b.new_block();
    let body = b.new_block();
    let after = b.new_block();
    b.jmp(header);
    b.switch_to(header);
    let i = b.load_local(cursor, LoadKind::I64);
    let more = b.binop(BinOp::Ult, i, end);
    b.branch_zero(more, after, body);
    b.switch_to(body);
    let sp = b.binop(BinOp::Add, src, i);
    let v = load_place(
        b,
        sp,
        load_kind_for_width(unit),
        src_seg,
        src_vol,
        unit as u8,
    );
    let dp = b.binop(BinOp::Add, dst, i);
    let kind = store_kind_for_width(unit);
    store_place(b, dp, v, kind, dst_seg, dst_vol, unit as u8);
    let next = b.binop_imm(BinOp::Add, i, i64::from(unit));
    b.store_local(cursor, next, StoreKind::I64);
    b.jmp(header);
    b.switch_to(after);
}

pub(super) fn load_place(
    b: &mut SsaBuilder,
    addr: ValueId,
    kind: LoadKind,
    seg: AsmSeg,
    vol: bool,
    align: u8,
) -> ValueId {
    match seg {
        AsmSeg::None => b.load_at(addr, kind, vol, align),
        // A named address space names per-CPU / per-thread storage the
        // ABI keeps naturally aligned, and only x86 targets have one.
        seg => b.seg_load(addr, kind, seg, vol),
    }
}

/// Store companion to [`load_place`].
pub(super) fn store_place(
    b: &mut SsaBuilder,
    addr: ValueId,
    value: ValueId,
    kind: StoreKind,
    seg: AsmSeg,
    vol: bool,
    align: u8,
) {
    match seg {
        AsmSeg::None => {
            b.store_at(addr, value, kind, vol, align);
        }
        seg => {
            b.seg_store(addr, value, kind, seg, vol);
        }
    }
}

/// `byte` repeated across `width` bytes, as the immediate a store of
/// that width takes.
pub(super) fn repeat_byte(byte: u8, width: u32) -> i64 {
    let mut v: u64 = 0;
    for _ in 0..width {
        v = (v << 8) | u64::from(byte);
    }
    v as i64
}

/// Mirror of [`load_kind_for`] for stores.
pub(super) fn store_kind_for(ty: i64, target: Target) -> StoreKind {
    // A wide-format `long double` store widens the f64 exactly into
    // the storage format.
    if is_long_double_scalar(ty) {
        match target.long_double() {
            LongDoubleKind::X87 => return StoreKind::F80,
            LongDoubleKind::Binary128 => return StoreKind::F128,
            LongDoubleKind::F64 => {}
        }
    }
    // A store width carries no signedness, so the bare band type is enough;
    // `strip_unsigned` also clears the segment bits so a `__seg_gs` /
    // `__seg_fs`-qualified type classifies by its underlying width.
    let stripped = strip_unsigned(ty);
    if is_pointer_ty(ty) {
        return if crate::c5::compiler::types::is_ptr32_ty(ty) {
            StoreKind::I32
        } else {
            StoreKind::I64
        };
    }
    if stripped == Ty::Bool as i64 || stripped == Ty::Char as i64 {
        StoreKind::I8
    } else if stripped == Ty::Short as i64 {
        StoreKind::I16
    } else if stripped == Ty::Int as i64 {
        StoreKind::I32
    } else if stripped == Ty::Float as i64 {
        StoreKind::F32
    } else if stripped == Ty::Double as i64 {
        StoreKind::F64
    } else if stripped == Ty::Long as i64 && target.is_windows() {
        StoreKind::I32
    } else {
        StoreKind::I64
    }
}
