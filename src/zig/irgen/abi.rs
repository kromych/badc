//! Host C ABI classification for Zig aggregate parameters and return values.

use alloc::vec::Vec;

use crate::Target;
use crate::c5::codegen::abi_classify::{
    AggClass, FlatField, HomogeneousAggregate, ScalarKind, classify_aggregate, is_abi_vector_width,
};
use crate::c5::ir::AggDesc;

use crate::zig::ast::{ContainerLayout, PtrSize};
use crate::zig::types::{TypeId, TypeKind, TypeTable};

#[derive(Debug, Clone)]
pub(crate) enum ZigReturnAbi {
    /// Void or scalar return (integer <= 64 bits, pointer, float, enum, error).
    Scalar,
    /// Returned via hidden caller-supplied pointer as argument 0 (SysV MEMORY / Win64).
    OutPtr,
    /// Returned by value in target ABI result registers (GP, FP/HFA, or vector).
    Regs(AggDesc),
    /// Returned via AAPCS64 indirect-result register (`x8`) without shifting arg 0.
    Indirect(AggDesc),
}

impl ZigReturnAbi {
    pub(crate) fn is_out_ptr(&self) -> bool {
        matches!(self, ZigReturnAbi::OutPtr)
    }

    pub(crate) fn agg_desc(&self) -> Option<&AggDesc> {
        match self {
            ZigReturnAbi::Regs(d) | ZigReturnAbi::Indirect(d) => Some(d),
            _ => None,
        }
    }

    pub(crate) fn is_indirect(&self) -> bool {
        matches!(self, ZigReturnAbi::Indirect(_))
    }
}

pub(crate) fn build_agg_desc(types: &TypeTable, target: Target, ty: TypeId) -> AggDesc {
    let size = types.size_of(ty) as u32;
    let align = types.align_of(ty).max(1) as u32;
    let member_align = member_align_of(types, ty);
    let mut fields = Vec::new();
    if size <= 64 {
        flatten_type_fields(types, target, ty, 0, true, 0, &mut fields);
        // An auto-layout struct's fields are not in memory order.
        fields.sort_by_key(|f| f.offset);
    } else {
        // Aggregates > 64 bytes always pass/return indirectly; populate covering
        // 8-byte chunks so SSA inlining copies the full object byte range.
        let mut off = 0u32;
        while off < size {
            let chunk = (size - off).min(8);
            fields.push(FlatField {
                offset: off,
                size: chunk,
                kind: ScalarKind::Int,
                align: chunk.min(align).max(1),
                single_fp_vector: false,
            });
            off += chunk;
        }
    }
    let homogeneous = if size <= 64 {
        homogeneous_aggregate(types, target, ty)
    } else {
        None
    };
    let vector = types.is_vector(ty);
    AggDesc {
        size,
        align,
        member_align,
        fields,
        homogeneous,
        vector,
    }
}

pub(crate) fn zig_param_agg_desc(types: &TypeTable, target: Target, ty: TypeId) -> Option<AggDesc> {
    if !types.is_aggregate(ty) {
        return None;
    }
    if target.is_wasm() {
        let desc = build_agg_desc(types, target, ty);
        return match classify_aggregate(&desc, target.abi(), false) {
            AggClass::ByRef => None,
            _ => Some(desc),
        };
    }
    let desc = build_agg_desc(types, target, ty);
    if desc.homogeneous.is_none() {
        if target == Target::WindowsX64 {
            if !matches!(desc.size, 1 | 2 | 4 | 8) {
                return None;
            }
        } else if desc.size > 16 && target != Target::LinuxX64 {
            return None;
        }
    }
    Some(desc)
}

pub(crate) fn zig_return_abi(types: &TypeTable, target: Target, ty: TypeId) -> ZigReturnAbi {
    if types.is_zero_sized(ty) || !types.is_aggregate(ty) {
        return ZigReturnAbi::Scalar;
    }
    if target.is_wasm() {
        let desc = build_agg_desc(types, target, ty);
        return match classify_aggregate(&desc, target.abi(), true) {
            AggClass::ReturnIndirect => ZigReturnAbi::OutPtr,
            _ => ZigReturnAbi::Regs(desc),
        };
    }
    let aarch64 = target.is_aarch64();
    let win64 = target == Target::WindowsX64;
    let desc = build_agg_desc(types, target, ty);
    if desc.homogeneous.is_some() {
        return ZigReturnAbi::Regs(desc);
    }
    if win64 {
        if matches!(desc.size, 1 | 2 | 4 | 8) {
            ZigReturnAbi::Regs(desc)
        } else {
            ZigReturnAbi::OutPtr
        }
    } else if !aarch64 {
        match classify_aggregate(&desc, target.abi(), true) {
            AggClass::ReturnIndirect => ZigReturnAbi::OutPtr,
            _ => ZigReturnAbi::Regs(desc),
        }
    } else if desc.size <= 16 {
        ZigReturnAbi::Regs(desc)
    } else {
        ZigReturnAbi::Indirect(desc)
    }
}

fn member_align_of(types: &TypeTable, ty: TypeId) -> u32 {
    match types.get(ty) {
        TypeKind::Struct(s) => {
            if s.layout == ContainerLayout::Packed {
                1
            } else {
                s.fields
                    .iter()
                    .filter(|f| !f.is_comptime)
                    .map(|f| types.align_of(f.ty))
                    .max()
                    .unwrap_or(1)
                    .clamp(1, s.align.max(1)) as u32
            }
        }
        TypeKind::Array(a) => types.align_of(a.child).max(1) as u32,
        _ => types.align_of(ty).max(1) as u32,
    }
}

/// An `f80` is the x87 class on x86-64 System V and, as Zig lowers it
/// where the target has no x87, a 16-byte integer elsewhere.
fn scalar_kind_of(types: &TypeTable, target: Target, ty: TypeId) -> ScalarKind {
    match types.get(ty) {
        TypeKind::Float { bits: 32 } => ScalarKind::F32,
        TypeKind::Float { bits: 64 } => ScalarKind::F64,
        TypeKind::Float { bits: 80 } if target == Target::LinuxX64 => ScalarKind::F80,
        TypeKind::Float { bits: 128 } => ScalarKind::F128,
        _ => ScalarKind::Int,
    }
}

fn flatten_type_fields(
    types: &TypeTable,
    target: Target,
    ty: TypeId,
    base_off: u32,
    checked: bool,
    depth: u32,
    out: &mut Vec<FlatField>,
) {
    if depth >= 32 || out.len() >= 128 || base_off > 64 {
        return;
    }
    let bound = |align: u32| if checked { align } else { 1 };
    match types.get(ty) {
        TypeKind::Vector(_) if types.packed_lanes(ty).is_some() => {
            push_words(out, base_off, types.size_of(ty) as u32, |_| 1);
        }
        TypeKind::Vector(v) => {
            let sz = types.size_of(ty) as u32;
            let ek = scalar_kind_of(types, target, v.child);
            let whole = is_abi_vector_width(sz) || (sz == 32 && target == Target::LinuxX64);
            if whole {
                out.push(FlatField {
                    offset: base_off,
                    size: sz,
                    kind: ScalarKind::Vector,
                    align: bound(sz.clamp(1, 16)),
                    single_fp_vector: v.len == 1 && ek.is_fp_scalar(),
                });
                return;
            }
            let esz = types.size_of(v.child).max(1) as u32;
            for i in 0..v.len.min(64) {
                if out.len() >= 64 {
                    break;
                }
                flatten_type_fields(
                    types,
                    target,
                    v.child,
                    base_off.saturating_add(i.saturating_mul(esz)),
                    checked && i == 0,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Struct(s) => {
            let packed = s.layout == ContainerLayout::Packed;
            if packed {
                push_words(out, base_off, types.size_of(ty) as u32, |_| 1);
                return;
            }
            for f in &s.fields {
                if f.is_comptime || out.len() >= 64 {
                    continue;
                }
                flatten_type_fields(
                    types,
                    target,
                    f.ty,
                    base_off.saturating_add(f.offset.min(u64::from(u32::MAX)) as u32),
                    checked,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Array(a) => {
            let esz = types.size_of(a.child) as u32;
            let total = a.len + if a.sentinel.is_some() { 1 } else { 0 };
            for i in 0..total.min(64) as u32 {
                if out.len() >= 64 {
                    break;
                }
                flatten_type_fields(
                    types,
                    target,
                    a.child,
                    base_off.saturating_add(i.saturating_mul(esz)),
                    checked && i == 0,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
            let psz = types.target.ptr_width_bytes() as u32;
            out.push(FlatField {
                offset: base_off,
                size: psz,
                kind: ScalarKind::Int,
                align: bound(psz),
                single_fp_vector: false,
            });
            out.push(FlatField {
                offset: base_off + psz,
                size: psz,
                kind: ScalarKind::Int,
                align: bound(psz),
                single_fp_vector: false,
            });
        }
        TypeKind::Optional(child) => {
            if types.optional_null_is_zero(*child) {
                let size = types.size_of(*child) as u32;
                out.push(FlatField {
                    offset: base_off,
                    size,
                    kind: ScalarKind::Int,
                    align: bound(size),
                    single_fp_vector: false,
                });
            } else {
                flatten_type_fields(types, target, *child, base_off, checked, depth + 1, out);
                let foff = types.optional_flag_offset(*child) as u32;
                out.push(FlatField {
                    offset: base_off + foff,
                    size: 1,
                    kind: ScalarKind::Int,
                    align: 1,
                    single_fp_vector: false,
                });
            }
        }
        TypeKind::ErrorUnion { payload, .. } => {
            out.push(FlatField {
                offset: base_off,
                size: 2,
                kind: ScalarKind::Int,
                align: bound(2),
                single_fp_vector: false,
            });
            if !types.is_zero_sized(*payload) {
                let poff = types.error_union_payload_offset(*payload) as u32;
                flatten_type_fields(
                    types,
                    target,
                    *payload,
                    base_off + poff,
                    checked,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Union(u) => {
            if target.is_wasm() {
                for f in &u.fields {
                    if types.is_zero_sized(f.ty) || out.len() >= 64 {
                        continue;
                    }
                    flatten_type_fields(
                        types,
                        target,
                        f.ty,
                        base_off.saturating_add(u.payload_offset.min(u64::from(u32::MAX)) as u32),
                        checked,
                        depth + 1,
                        out,
                    );
                }
                if let Some(tty) = u.runtime_tag() {
                    flatten_type_fields(
                        types,
                        target,
                        tty,
                        base_off.saturating_add(u.tag_offset.min(u64::from(u32::MAX)) as u32),
                        checked,
                        depth + 1,
                        out,
                    );
                }
                return;
            }
            let sz = u.size as u32;
            let mut off = 0u32;
            while off < sz && out.len() < 64 {
                let chunk = (sz - off).min(8);
                out.push(FlatField {
                    offset: base_off + off,
                    size: chunk,
                    kind: ScalarKind::Int,
                    align: bound(chunk.min(u.align as u32).max(1)),
                    single_fp_vector: false,
                });
                off += chunk;
            }
        }
        TypeKind::Int { bits, .. } if *bits > 64 => {
            let sz = types.size_of(ty) as u32;
            if target.is_wasm() && sz == 16 {
                out.push(FlatField {
                    offset: base_off,
                    size: 16,
                    kind: ScalarKind::Int,
                    align: bound(16),
                    single_fp_vector: false,
                });
            } else {
                push_words(out, base_off, sz, bound);
            }
        }
        TypeKind::Enum(e) if types.is_aggregate(e.backing_ty) => {
            flatten_type_fields(
                types,
                target,
                e.backing_ty,
                base_off,
                checked,
                depth + 1,
                out,
            );
        }
        _ => {
            let sz = types.size_of(ty) as u32;
            if sz == 0 {
                return;
            }
            let al = types.align_of(ty).max(1) as u32;
            out.push(FlatField {
                offset: base_off,
                size: sz,
                kind: scalar_kind_of(types, target, ty),
                align: bound(al),
                single_fp_vector: false,
            });
        }
    }
}

/// The integer words of the `size` bytes at `off`, each of up to 8 bytes,
/// aligned as `align` gives for its width.
fn push_words(out: &mut Vec<FlatField>, off: u32, size: u32, align: impl Fn(u32) -> u32) {
    for at in (0..size).step_by(8) {
        let chunk = (size - at).min(8);
        out.push(FlatField {
            offset: off + at,
            size: chunk,
            kind: ScalarKind::Int,
            align: align(chunk),
            single_fp_vector: false,
        });
    }
}

fn homogeneous_aggregate(
    types: &TypeTable,
    target: Target,
    ty: TypeId,
) -> Option<HomogeneousAggregate> {
    if !target.is_aarch64() {
        return None;
    }
    let mut leaves: Vec<(ScalarKind, u32)> = Vec::new();
    if !collect_hfa_leaves(types, ty, 0, &mut leaves) {
        return None;
    }
    if leaves.is_empty() || leaves.len() > 4 {
        return None;
    }
    let first = leaves[0];
    if !matches!(
        first.0,
        ScalarKind::F32 | ScalarKind::F64 | ScalarKind::F128 | ScalarKind::Vector
    ) {
        return None;
    }
    if leaves.iter().any(|&x| x != first) {
        return None;
    }
    let total = first.1 * (leaves.len() as u32);
    if total != types.size_of(ty) as u32 {
        return None;
    }
    HomogeneousAggregate::new(first.0, first.1, leaves.len() as u32)
}

fn collect_hfa_leaves(
    types: &TypeTable,
    ty: TypeId,
    depth: u32,
    out: &mut Vec<(ScalarKind, u32)>,
) -> bool {
    if depth >= 16 || out.len() > 4 {
        return false;
    }
    match types.get(ty) {
        TypeKind::Float { bits: 32 } => {
            out.push((ScalarKind::F32, 4));
            true
        }
        TypeKind::Float { bits: 64 } => {
            out.push((ScalarKind::F64, 8));
            true
        }
        TypeKind::Float { bits: 128 } => {
            out.push((ScalarKind::F128, 16));
            true
        }
        TypeKind::Vector(_) => {
            let sz = types.size_of(ty) as u32;
            if is_abi_vector_width(sz) {
                out.push((ScalarKind::Vector, sz));
                true
            } else {
                false
            }
        }
        TypeKind::Array(a) => {
            let total = a.len + if a.sentinel.is_some() { 1 } else { 0 };
            if total == 0 || total > 4 {
                return false;
            }
            for _ in 0..total {
                if !collect_hfa_leaves(types, a.child, depth + 1, out) {
                    return false;
                }
            }
            true
        }
        TypeKind::Struct(s) if s.layout != ContainerLayout::Packed => {
            for f in &s.fields {
                if f.is_comptime || types.is_zero_sized(f.ty) {
                    continue;
                }
                if !collect_hfa_leaves(types, f.ty, depth + 1, out) {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}
