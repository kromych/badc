//! Object access: the load / store kind an access takes, its alignment,
//! its address space, and the aggregate copies.

use super::atomic::RmwPlace;
use super::*;
use crate::c5::ast::{expr_ty, mem_transfer_unit};

impl<'a> Walker<'a> {
    /// The alignment that the access to the lvalue `id` records: zero when its place is
    /// aligned for all `width` bytes, as [`Inst::Load`](crate::badc_codegen::ir::Inst::Load)
    /// reads it.
    pub(super) fn lvalue_align(&self, id: ExprId, width: u32) -> u8 {
        match self.strict_align {
            true => access_align(self.place_align(id), width),
            false => 0,
        }
    }

    /// [`Self::lvalue_align`] of the `width` bytes at `field_off` in the aggregate at the
    /// address `obj` yields.
    pub(super) fn member_align(&self, obj: ExprId, field_off: i64, width: u32) -> u8 {
        match self.strict_align {
            true => access_align(offset_align(self.address_align(obj), field_off), width),
            false => 0,
        }
    }

    /// [`Self::lvalue_align`] of what the pointer `e` points to.
    pub(super) fn pointee_align(&self, e: ExprId, width: u32) -> u8 {
        match self.strict_align {
            true => access_align(self.address_align(e), width),
            false => 0,
        }
    }

    /// The alignment of the object that the lvalue `e` designates. A part of an object is as
    /// aligned as its place in it, whatever its own type asks for: a member of a packed
    /// aggregate, or an element of an array in one. Any other object has the alignment of
    /// its type.
    pub(super) fn place_align(&self, e: ExprId) -> u32 {
        let part = match *self.ast.expr(e) {
            Expr::Member { obj, field_off, .. } => (obj, field_off),
            Expr::Index { array, ty, .. } => (array, self.value_size_align(ty).0 as i64),
            Expr::Unary {
                op: UnOp::Deref,
                child,
                ..
            } => (child, 0),
            // The address, as an assignment takes it.
            Expr::Binary { ty, .. } if is_pointer_ty(ty) => return self.address_align(e),
            Expr::Ident { ty, array_size, .. } if array_size != 0 => {
                return self.type_align(self.quals.pointee_ty(ty));
            }
            ref other => return expr_ty(other).map_or(1, |ty| self.type_align(ty)),
        };
        // A link of a chain asks about the whole chain under it.
        if let Some(&held) = self.aligns.borrow().get(&e) {
            return held;
        }
        let align = offset_align(self.address_align(part.0), part.1);
        self.aligns.borrow_mut().insert(e, align);
        align
    }

    /// The alignment of the address that is the value of `e`: that of an array or an
    /// aggregate, which are their address, or of what a pointer points to, which its type
    /// states (C17 6.3.2.3p7).
    pub(super) fn address_align(&self, e: ExprId) -> u32 {
        let node = self.ast.expr(e);
        let Some(ty) = expr_ty(node) else {
            return 1;
        };
        let aggregate = is_struct_value_ty(ty) || self.wide_ld(ty);
        match *node {
            Expr::Ident { array_size, .. } | Expr::Member { array_size, .. }
                if array_size != 0 || aggregate =>
            {
                self.place_align(e)
            }
            Expr::Index { .. }
            | Expr::Unary {
                op: UnOp::Deref, ..
            } if aggregate => self.place_align(e),
            Expr::Unary {
                op: UnOp::AddrOf,
                child,
                ..
            } => self.place_align(child),
            // A row of an array of arrays: the array stepped by whole rows.
            Expr::Binary {
                op: BinOp::Add,
                lhs,
                rhs,
                ..
            } if self.points_to_array(ty) => {
                let array = match expr_ty(self.ast.expr(lhs)).is_some_and(is_pointer_ty) {
                    true => lhs,
                    false => rhs,
                };
                offset_align(self.address_align(array), self.struct_size(ty))
            }
            Expr::Ternary { then_e, else_e, .. } => {
                (self.address_align(then_e)).min(self.address_align(else_e))
            }
            Expr::Comma { rhs, .. } => self.address_align(rhs),
            Expr::Assign { lhs, .. } if aggregate => self.place_align(lhs),
            Expr::Cast { child, .. } if aggregate && self.is_aggregate(child) => {
                self.address_align(child)
            }
            Expr::StmtExpr {
                block, value_item, ..
            } if aggregate => (self.stmt_expr_value(block, value_item))
                .map_or(1, |value| self.address_align(value)),
            _ if aggregate => self.value_size_align(ty).1 as u32,
            _ if is_pointer_ty(ty) => self.type_align(self.quals.pointee_ty(ty)),
            _ => 1,
        }
    }

    /// The alignment of an object of the type `ty`: the one that the name of the type gives
    /// it, or that of its layout.
    fn type_align(&self, ty: i64) -> u32 {
        let natural = || self.value_size_align(ty).1.max(1) as u32;
        self.quals.lowered_align(ty).unwrap_or_else(natural)
    }

    /// Whether the value of `e` is an address: that of an aggregate, or of a `long double` that
    /// is held in memory.
    pub(super) fn is_aggregate(&self, e: ExprId) -> bool {
        expr_ty(self.ast.expr(e)).is_some_and(|ty| is_struct_value_ty(ty) || self.wide_ld(ty))
    }

    /// Whether `ty` is a pointer to an array, whose bytes [`Self::struct_size`] gives.
    fn points_to_array(&self, ty: i64) -> bool {
        struct_ptr_depth(ty) == 1
            && is_struct_ty(ty)
            && (self.structs.get(struct_id_of(ty))).is_some_and(|s| s.is_array)
    }

    /// The expression whose value the statement expression over `block` has.
    fn stmt_expr_value(&self, block: StmtId, value_item: u32) -> Option<ExprId> {
        let mut item = match self.ast.stmt(block) {
            Stmt::Compound(items) => *items.get(value_item as usize)?,
            _ => block,
        };
        while let Stmt::Labeled { body, .. } = self.ast.stmt(item) {
            item = *body;
        }
        match self.ast.stmt(item) {
            Stmt::Expr(e) => Some(*e),
            _ => None,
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
    /// An aggregate in a named address space, or at an address below the
    /// alignment of its type, is copied into a frame slot first and the
    /// slot's address stands in; every other expression walks unchanged.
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
        let Some(ty) = expr_ty(self.ast.expr(id)).filter(|&ty| is_struct_value_ty(ty)) else {
            return Ok(v);
        };
        let seg = self.access_seg(id, ty)?;
        self.aligned_copy(b, id, v, ty, seg)
    }

    /// The value of the `long double` lvalue `id` at `addr`, for a format that is held in
    /// memory: its address, or that of an aligned copy.
    pub(super) fn read_wide_ld(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        addr: ValueId,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        self.aligned_copy(b, id, addr, ty, AsmSeg::None)
    }

    fn aligned_copy(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        v: ValueId,
        ty: i64,
        seg: AsmSeg,
    ) -> Result<ValueId, WalkError> {
        let (size, align) = self.value_size_align(ty);
        let at = match self.strict_align {
            true => self.address_align(id).min(align as u32),
            false => align as u32,
        };
        if seg == AsmSeg::None && at >= align as u32 {
            return Ok(v);
        }
        let slot = b.alloc_synthetic_struct(size as i64, align as i64);
        let dst = b.local_addr(slot);
        let vol = is_volatile_ty(ty) || self.expr_is_volatile(id);
        seg_copy_bytes(b, dst, AsmSeg::None, v, seg, size as i64, at, vol, false);
        Ok(dst)
    }

    /// Whether a value of type `ty` crosses a call, as an argument or the
    /// result, in the FP register bank rather than as a `long double` image
    /// or its address.
    pub(super) fn crosses_in_fp_reg(&self, ty: i64) -> bool {
        super::types::is_floating_scalar(ty) && !self.wide_ld(ty)
    }

    /// Volatility of a read-modify-write access. A slot is the object's
    /// own storage, so its top-level qualifier governs (C99 6.7.5.1p1);
    /// a place reached through an address keeps the whole-tag reading,
    /// which over-approximates the level the qualifier sits at.
    pub(super) fn rmw_is_volatile(&self, place: &RmwPlace, ty: i64, lvalue: ExprId) -> bool {
        match place {
            RmwPlace::Slot(_) => self.quals.is_volatile_object_ty(ty),
            _ => is_volatile_ty(ty) || self.expr_is_volatile(lvalue),
        }
    }
}

/// Alignment `at` as [`Inst::Load`](crate::badc_codegen::ir::Inst::Load) records it for a `width`-byte
/// access: zero once it already covers the width.
pub(super) fn access_align(at: u32, width: u32) -> u8 {
    if at >= width { 0 } else { at as u8 }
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
/// `crate::badc_codegen::types::load_op_for`.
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
        return if crate::badc_codegen::types::is_ptr32_ty(ty) || target.ptr_width_bytes() == 4 {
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
    } else if stripped == Ty::Long as i64 && target.long_width_bytes() == 4 {
        StoreKind::I32
    } else {
        StoreKind::I64
    }
}
