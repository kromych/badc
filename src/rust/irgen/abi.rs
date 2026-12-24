//! Target C ABI classification for Rust aggregate parameters and return values.

use alloc::vec::Vec;

use crate::Target;
use crate::c5::codegen::abi_classify::{
    AggClass, FlatField, HomogeneousAggregate, ScalarKind, classify_aggregate,
};
use crate::c5::ir::AggDesc;

use crate::rust::types::{FloatKind, IntKind, TypeId, TypeKind, TypeTable};

#[derive(Debug, Clone)]
pub(crate) enum RustReturnAbi {
    /// Void or scalar return (integer <= 64 bits, thin pointer, float, fieldless enum).
    Scalar,
    /// Returned via hidden caller-supplied pointer as argument 0 (SysV MEMORY / Win64).
    OutPtr,
    /// Returned by value in target ABI result registers (GP, FP/HFA).
    Regs(AggDesc),
    /// Returned via AAPCS64 indirect-result register (`x8`) without shifting arg 0.
    Indirect(AggDesc),
}

impl RustReturnAbi {
    pub(crate) fn is_out_ptr(&self) -> bool {
        matches!(self, RustReturnAbi::OutPtr)
    }

    pub(crate) fn agg_desc(&self) -> Option<&AggDesc> {
        match self {
            RustReturnAbi::Regs(d) | RustReturnAbi::Indirect(d) => Some(d),
            _ => None,
        }
    }

    pub(crate) fn is_indirect(&self) -> bool {
        matches!(self, RustReturnAbi::Indirect(_))
    }
}

pub(crate) fn build_agg_desc(types: &TypeTable, target: Target, ty: TypeId) -> AggDesc {
    let ty = types.unwrap_transparent_abi(ty);
    let size = types.size_of(ty) as u32;
    let align = types.align_of(ty).max(1) as u32;
    let member_align = member_align_of(types, ty);
    let mut fields = Vec::new();
    if size <= 64 {
        flatten_type_fields(types, ty, 0, true, 0, &mut fields);
    } else {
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
    AggDesc {
        size,
        align,
        member_align,
        fields,
        homogeneous,
        vector: false,
    }
}

pub(crate) fn rust_param_agg_desc(
    types: &TypeTable,
    target: Target,
    ty: TypeId,
) -> Option<AggDesc> {
    let ty = types.unwrap_transparent_abi(ty);
    if !types.is_aggregate(ty) {
        return None;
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

pub(crate) fn rust_return_abi(types: &TypeTable, target: Target, ty: TypeId) -> RustReturnAbi {
    let ty = types.unwrap_transparent_abi(ty);
    if types.is_zero_sized(ty) || !types.is_aggregate(ty) {
        return RustReturnAbi::Scalar;
    }
    let aarch64 = target.is_aarch64();
    let win64 = target == Target::WindowsX64;
    let desc = build_agg_desc(types, target, ty);
    if desc.homogeneous.is_some() {
        return RustReturnAbi::Regs(desc);
    }
    if win64 {
        if matches!(desc.size, 1 | 2 | 4 | 8) {
            RustReturnAbi::Regs(desc)
        } else {
            RustReturnAbi::OutPtr
        }
    } else if !aarch64 {
        match classify_aggregate(&desc, target.abi(), true) {
            AggClass::ReturnIndirect => RustReturnAbi::OutPtr,
            _ => RustReturnAbi::Regs(desc),
        }
    } else if desc.size <= 16 {
        RustReturnAbi::Regs(desc)
    } else {
        RustReturnAbi::Indirect(desc)
    }
}

fn member_align_of(types: &TypeTable, ty: TypeId) -> u32 {
    match types.get(ty) {
        TypeKind::Struct(s) => {
            if let Some(p) = s.repr.packed {
                p.max(1)
            } else {
                s.fields
                    .iter()
                    .map(|f| types.align_of(f.ty))
                    .max()
                    .unwrap_or(1)
                    .clamp(1, s.align.max(1)) as u32
            }
        }
        TypeKind::Array { elem, .. } => types.align_of(*elem).max(1) as u32,
        _ => types.align_of(ty).max(1) as u32,
    }
}

fn flatten_type_fields(
    types: &TypeTable,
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
        TypeKind::Unit
        | TypeKind::Never
        | TypeKind::Str
        | TypeKind::Slice(_)
        | TypeKind::DynTrait(_) => {}
        TypeKind::Bool => out.push(FlatField {
            offset: base_off,
            size: 1,
            kind: ScalarKind::Int,
            align: 1,
            single_fp_vector: false,
        }),
        TypeKind::Char => out.push(FlatField {
            offset: base_off,
            size: 4,
            kind: ScalarKind::Int,
            align: bound(4),
            single_fp_vector: false,
        }),
        TypeKind::Int(IntKind::I128 | IntKind::U128) => {
            out.push(FlatField {
                offset: base_off,
                size: 8,
                kind: ScalarKind::Int,
                align: bound(8),
                single_fp_vector: false,
            });
            out.push(FlatField {
                offset: base_off + 8,
                size: 8,
                kind: ScalarKind::Int,
                align: bound(8),
                single_fp_vector: false,
            });
        }
        TypeKind::Int(k) => {
            let sz = k.bytes() as u32;
            out.push(FlatField {
                offset: base_off,
                size: sz,
                kind: ScalarKind::Int,
                align: bound(sz),
                single_fp_vector: false,
            });
        }
        TypeKind::Float(FloatKind::F32) => out.push(FlatField {
            offset: base_off,
            size: 4,
            kind: ScalarKind::F32,
            align: bound(4),
            single_fp_vector: false,
        }),
        TypeKind::Float(FloatKind::F64) => out.push(FlatField {
            offset: base_off,
            size: 8,
            kind: ScalarKind::F64,
            align: bound(8),
            single_fp_vector: false,
        }),
        TypeKind::Ptr { .. } | TypeKind::Ref { .. } => {
            if types.is_fat_ptr(ty) {
                out.push(FlatField {
                    offset: base_off,
                    size: 8,
                    kind: ScalarKind::Int,
                    align: bound(8),
                    single_fp_vector: false,
                });
                out.push(FlatField {
                    offset: base_off + 8,
                    size: 8,
                    kind: ScalarKind::Int,
                    align: bound(8),
                    single_fp_vector: false,
                });
            } else {
                out.push(FlatField {
                    offset: base_off,
                    size: 8,
                    kind: ScalarKind::Int,
                    align: bound(8),
                    single_fp_vector: false,
                });
            }
        }
        TypeKind::FnPtr(_) => out.push(FlatField {
            offset: base_off,
            size: 8,
            kind: ScalarKind::Int,
            align: bound(8),
            single_fp_vector: false,
        }),
        TypeKind::Struct(s) => {
            if s.repr.packed.is_some() {
                push_int_chunks(base_off, s.size as u32, 1, out);
                return;
            }
            // The fields are not all that the state of a coroutine holds.
            if types.frame(ty).is_some() {
                let al = s.align.clamp(1, 8) as u32;
                push_int_chunks(base_off, s.size as u32, bound(al), out);
                return;
            }
            for f in &s.fields {
                if out.len() >= 64 {
                    break;
                }
                flatten_type_fields(
                    types,
                    f.ty,
                    base_off.saturating_add(f.offset as u32),
                    checked,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Tuple(t) => {
            for (&et, &off) in t.elems.iter().zip(t.offsets.iter()) {
                if out.len() >= 64 {
                    break;
                }
                flatten_type_fields(
                    types,
                    et,
                    base_off.saturating_add(off as u32),
                    checked,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Array { elem, len } => {
            let esz = types.size_of(*elem) as u32;
            for i in 0..(*len).min(64) as u32 {
                if out.len() >= 64 {
                    break;
                }
                flatten_type_fields(
                    types,
                    *elem,
                    base_off.saturating_add(i.saturating_mul(esz)),
                    checked && i == 0,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Union(u) => {
            let al = u.align.clamp(1, 8) as u32;
            push_int_chunks(base_off, u.size as u32, bound(al), out);
        }
        TypeKind::Enum(e) => {
            if !e.has_payload {
                flatten_type_fields(types, e.tag_ty, base_off, checked, depth + 1, out);
            } else if let Some(niche) = e.niche
                && niche.payload_ty != crate::rust::types::TY_UNIT
            {
                flatten_type_fields(types, niche.payload_ty, base_off, checked, depth + 1, out);
            } else if e.repr.is_transparent && e.variants.len() == 1 && e.payload_offset == 0 {
                for f in &e.variants[0].fields {
                    if out.len() >= 64 {
                        break;
                    }
                    flatten_type_fields(
                        types,
                        f.ty,
                        base_off.saturating_add(f.offset as u32),
                        checked,
                        depth + 1,
                        out,
                    );
                }
            } else {
                // Classify payload enums via integer eightbytes (safe and uniform across all variants).
                let al = e.align.clamp(1, 8) as u32;
                push_int_chunks(base_off, e.size as u32, bound(al), out);
            }
        }
    }
}

fn push_int_chunks(base_off: u32, size: u32, align: u32, out: &mut Vec<FlatField>) {
    let mut off = 0u32;
    while off < size {
        let chunk = (size - off).min(8);
        out.push(FlatField {
            offset: base_off + off,
            size: chunk,
            kind: ScalarKind::Int,
            align: align.min(chunk).max(1),
            single_fp_vector: false,
        });
        off += chunk;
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
    let mut base: Option<(ScalarKind, u32)> = None;
    let mut count = 0u32;
    if !collect_hfa(types, ty, 0, &mut base, &mut count, 0) {
        return None;
    }
    let (kind, width) = base?;
    if count == 0 || count > 4 {
        return None;
    }
    if u64::from(count) * u64::from(width) != types.size_of(ty) {
        return None;
    }
    HomogeneousAggregate::new(kind, width, count)
}

fn collect_hfa(
    types: &TypeTable,
    ty: TypeId,
    base_off: u64,
    base: &mut Option<(ScalarKind, u32)>,
    count: &mut u32,
    depth: u32,
) -> bool {
    if depth >= 16 || *count > 4 {
        return false;
    }
    if types.is_zero_sized(ty) {
        return true;
    }
    match types.get(ty) {
        TypeKind::Float(fk) => {
            let (k, w) = match fk {
                FloatKind::F32 => (ScalarKind::F32, 4u32),
                FloatKind::F64 => (ScalarKind::F64, 8u32),
            };
            if let Some((bk, bw)) = *base {
                if bk != k || bw != w {
                    return false;
                }
            } else {
                *base = Some((k, w));
            }
            if base_off != u64::from(*count) * u64::from(w) {
                return false;
            }
            *count += 1;
            true
        }
        TypeKind::Struct(s) if s.repr.packed.is_none() => {
            for f in &s.fields {
                if !collect_hfa(types, f.ty, base_off + f.offset, base, count, depth + 1) {
                    return false;
                }
            }
            true
        }
        TypeKind::Tuple(t) => {
            for (&et, &off) in t.elems.iter().zip(t.offsets.iter()) {
                if !collect_hfa(types, et, base_off + off, base, count, depth + 1) {
                    return false;
                }
            }
            true
        }
        TypeKind::Array { elem, len } => {
            let esz = types.size_of(*elem);
            for i in 0..*len {
                if !collect_hfa(types, *elem, base_off + i * esz, base, count, depth + 1) {
                    return false;
                }
            }
            true
        }
        TypeKind::Enum(e)
            if e.repr.is_transparent && e.variants.len() == 1 && e.payload_offset == 0 =>
        {
            for f in &e.variants[0].fields {
                if !collect_hfa(types, f.ty, base_off + f.offset, base, count, depth + 1) {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}
