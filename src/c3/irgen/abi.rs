//! Host C ABI classification for C3 aggregate parameters and return values.
//!
//! Builds `badc_codegen::ir::AggDesc` descriptors matching `badc`'s native backends
//! (AAPCS64, System V AMD64, and Microsoft x64) so C3 `extern fn` calls,
//! `@export` / `@cname` definitions, internal functions, and function pointers
//! share the platform C ABI uniformly across VM, JIT, and native codegen.

use alloc::vec::Vec;

use crate::Target;
use crate::badc_codegen::abi_classify::{
    AggClass, FlatField, HomogeneousAggregate, ScalarKind, classify_aggregate, is_abi_vector_width,
};
use crate::badc_codegen::ir::{AggDesc, AggKind};

use crate::c3::types::{TypeId, TypeKind, TypeTable};

#[derive(Debug, Clone)]
pub(crate) enum C3ReturnAbi {
    /// Void or scalar return (integer, pointer, float, double, enum, fault, typeid).
    Scalar,
    /// Returned via hidden caller-supplied pointer as argument 0 (SysV MEMORY / Win64).
    OutPtr,
    /// Returned by value in target ABI result registers (GP, FP/HFA, or vector).
    Regs(AggDesc),
    /// Returned via AAPCS64 indirect-result register (`x8`) without shifting arg 0.
    Indirect(AggDesc),
}

impl C3ReturnAbi {
    pub(crate) fn is_out_ptr(&self) -> bool {
        matches!(self, C3ReturnAbi::OutPtr)
    }

    pub(crate) fn agg_desc(&self) -> Option<&AggDesc> {
        match self {
            C3ReturnAbi::Regs(d) | C3ReturnAbi::Indirect(d) => Some(d),
            _ => None,
        }
    }

    pub(crate) fn is_indirect(&self) -> bool {
        matches!(self, C3ReturnAbi::Indirect(_))
    }
}

/// Build the host-ABI `AggDesc` for any C3 aggregate type.
pub(crate) fn build_agg_desc(types: &TypeTable, target: Target, ty: TypeId) -> AggDesc {
    let ut = types.underlying_repr(ty);
    let size = if (matches!(target, Target::MacOSAarch64 | Target::PeAarch64(_))
        || target.is_wasm())
        && is_empty_struct(types, ut)
    {
        0
    } else {
        types.size_of(ut) as u32
    };
    let align = types.align_of(ut).max(1) as u32;
    let member_align = member_align_of(types, ut);
    let mut fields = Vec::new();
    if size <= 64 {
        flatten_type_fields(types, target, ut, 0, true, 0, &mut fields);
    }
    let homogeneous = if size <= 64 {
        homogeneous_aggregate(types, target, ut)
    } else {
        None
    };
    let kind = if types.is_vector(ut) {
        AggKind::Vector
    } else if types.is_int128(ut) {
        AggKind::Int128
    } else {
        AggKind::Composite
    };
    AggDesc {
        size,
        align,
        member_align,
        fields,
        homogeneous,
        kind,
    }
}

/// Classify a by-value parameter of type `ty` under `target`'s host C ABI.
/// Returns `Some(desc)` when the aggregate is marshaled via `param_aggs`/`arg_aggs`,
/// or `None` when it is scalar or passed by reference (`c3_passes_by_reference`).
pub(crate) fn c3_param_agg_desc(types: &TypeTable, target: Target, ty: TypeId) -> Option<AggDesc> {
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
    if !matches!(
        target,
        Target::MacOSAarch64
            | Target::ElfAarch64(_)
            | Target::PeAarch64(_)
            | Target::ElfX64(_)
            | Target::PeX64(_)
    ) {
        return None;
    }
    let desc = build_agg_desc(types, target, ty);
    if desc.homogeneous.is_none() {
        if matches!(target, Target::PeX64(_)) {
            if !matches!(desc.size, 1 | 2 | 4 | 8) {
                return None;
            }
        } else if desc.size > 16 && !matches!(target, Target::ElfX64(_)) {
            return None;
        }
    }
    Some(desc)
}

/// Whether `ty` is passed by the address of a caller-allocated copy under `target`'s C ABI.
pub(crate) fn c3_passes_by_reference(
    types: &TypeTable,
    target: Target,
    ty: TypeId,
    variadic: bool,
) -> bool {
    if !types.is_aggregate(ty) {
        return false;
    }
    let size = types.size_of(ty);
    let homogeneous = || homogeneous_aggregate(types, target, ty).is_some();
    match target {
        Target::ElfAarch64(_) | Target::MacOSAarch64 => size > 16 && !homogeneous(),
        Target::PeAarch64(_) => size > 16 && (variadic || !homogeneous()),
        Target::PeX64(_) => !matches!(size, 1 | 2 | 4 | 8),
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            !variadic && c3_param_agg_desc(types, target, ty).is_none()
        }
        _ => false,
    }
}

/// Classify how a function returning `ty` returns its value under `target`'s C ABI.
pub(crate) fn c3_return_abi(types: &TypeTable, target: Target, ty: TypeId) -> C3ReturnAbi {
    if ty == TypeId::VOID || !types.is_aggregate(ty) {
        return C3ReturnAbi::Scalar;
    }
    if target.is_wasm() {
        let desc = build_agg_desc(types, target, ty);
        return match classify_aggregate(&desc, target.abi(), true) {
            AggClass::ReturnIndirect => C3ReturnAbi::OutPtr,
            _ => C3ReturnAbi::Regs(desc),
        };
    }
    let aarch64 = target.is_aarch64();
    let win64 = matches!(target, Target::PeX64(_));
    if !aarch64 && !matches!(target, Target::ElfX64(_) | Target::PeX64(_)) {
        return C3ReturnAbi::OutPtr;
    }
    let desc = build_agg_desc(types, target, ty);
    if desc.homogeneous.is_some() {
        return C3ReturnAbi::Regs(desc);
    }
    if win64 && desc.is_vector() && !types.is_simd_vector(ty) {
        if matches!(desc.size, 1 | 2 | 4 | 8) {
            C3ReturnAbi::Regs(desc)
        } else {
            C3ReturnAbi::OutPtr
        }
    } else if !aarch64 {
        match classify_aggregate(&desc, target.abi(), true) {
            AggClass::ReturnIndirect => C3ReturnAbi::OutPtr,
            _ => C3ReturnAbi::Regs(desc),
        }
    } else if desc.size <= 16 {
        C3ReturnAbi::Regs(desc)
    } else {
        C3ReturnAbi::Indirect(desc)
    }
}

fn is_empty_struct(types: &TypeTable, ty: TypeId) -> bool {
    is_empty_struct_rec(types, ty, 0)
}

fn is_empty_struct_rec(types: &TypeTable, ty: TypeId, depth: u32) -> bool {
    if depth >= 32 {
        return false;
    }
    let ut = types.underlying_repr(ty);
    match &types.get(ut).kind {
        TypeKind::Struct(s) => s
            .fields
            .iter()
            .all(|f| is_empty_struct_rec(types, f.ty, depth + 1)),
        TypeKind::Array { elem, len } => *len == 0 || is_empty_struct_rec(types, *elem, depth + 1),
        _ => false,
    }
}

fn member_align_of(types: &TypeTable, ty: TypeId) -> u32 {
    let ut = types.underlying_repr(ty);
    match &types.get(ut).kind {
        TypeKind::Struct(s) => {
            if s.packed {
                1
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
        _ => types.align_of(ut).max(1) as u32,
    }
}

fn scalar_kind_of(types: &TypeTable, ty: TypeId) -> ScalarKind {
    let ut = types.underlying_repr(ty);
    match types.get(ut).kind {
        TypeKind::Float { bits: 32, .. } => ScalarKind::F32,
        TypeKind::Float { bits: 64, .. } => ScalarKind::F64,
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
    if depth >= 32 || out.len() >= 64 || base_off > 64 {
        return;
    }
    let ut = types.underlying_repr(ty);
    let bound = |align: u32| if checked { align } else { 1 };
    match &types.get(ut).kind {
        TypeKind::Vector { elem, len } => {
            let elem = *elem;
            let len = (*len).min(64) as u32;
            let sz = types.size_of(ut) as u32;
            let ek = scalar_kind_of(types, elem);
            let single_fp_vector = len == 1 && ek.is_fp_scalar();
            let whole =
                is_abi_vector_width(sz) || (sz == 32 && matches!(target, Target::ElfX64(_)));
            if whole {
                out.push(FlatField {
                    offset: base_off,
                    size: sz,
                    kind: ScalarKind::Vector,
                    align: bound(sz.clamp(1, 16)),
                    no_class: single_fp_vector,
                });
                return;
            }
            let esz = types.size_of(elem).max(1) as u32;
            for i in 0..len {
                if out.len() >= 64 {
                    break;
                }
                flatten_type_fields(
                    types,
                    target,
                    elem,
                    base_off.saturating_add(i.saturating_mul(esz)),
                    checked && i == 0,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Struct(s) => {
            let packed = s.packed;
            let fields: Vec<(u64, TypeId)> = s.fields.iter().map(|f| (f.offset, f.ty)).collect();
            for (foff, fty) in fields {
                if out.len() >= 64 {
                    break;
                }
                flatten_type_fields(
                    types,
                    target,
                    fty,
                    base_off.saturating_add(foff.min(u64::from(u32::MAX)) as u32),
                    checked && !packed,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Array { elem, len } => {
            let elem = *elem;
            let len = (*len).min(64) as u32;
            let esz = types.size_of(elem) as u32;
            for i in 0..len {
                if out.len() >= 64 {
                    break;
                }
                flatten_type_fields(
                    types,
                    target,
                    elem,
                    base_off.saturating_add(i.saturating_mul(esz)),
                    checked && i == 0,
                    depth + 1,
                    out,
                );
            }
        }
        TypeKind::Slice(_) | TypeKind::Any | TypeKind::Interface(_) => {
            let psz = types.ptr_size() as u32;
            out.push(FlatField {
                offset: base_off,
                size: psz,
                kind: ScalarKind::Int,
                align: bound(psz),
                no_class: false,
            });
            out.push(FlatField {
                offset: base_off + psz,
                size: psz,
                kind: ScalarKind::Int,
                align: bound(psz),
                no_class: false,
            });
        }
        TypeKind::Int { bits: 128, .. } => {
            if target.is_wasm() {
                out.push(FlatField {
                    offset: base_off,
                    size: 16,
                    kind: ScalarKind::Int,
                    align: bound(16),
                    no_class: false,
                });
            } else {
                out.push(FlatField {
                    offset: base_off,
                    size: 8,
                    kind: ScalarKind::Int,
                    align: bound(16),
                    no_class: false,
                });
                out.push(FlatField {
                    offset: base_off + 8,
                    size: 8,
                    kind: ScalarKind::Int,
                    align: bound(8),
                    no_class: false,
                });
            }
        }
        TypeKind::Optional(inner) => {
            let inner = *inner;
            if inner != TypeId::VOID {
                flatten_type_fields(types, target, inner, base_off, checked, depth + 1, out);
            }
            let fsz = types.ptr_size() as u32;
            let foff = types.optional_fault_offset(ut) as u32;
            out.push(FlatField {
                offset: base_off.saturating_add(foff),
                size: fsz,
                kind: ScalarKind::Int,
                align: bound(fsz),
                no_class: false,
            });
        }
        TypeKind::Void => {}
        _ => {
            let sz = types.size_of(ut).max(1) as u32;
            out.push(FlatField {
                offset: base_off,
                size: sz,
                kind: scalar_kind_of(types, ut),
                align: bound(sz.clamp(1, 16)),
                no_class: false,
            });
        }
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
    let (base, count) = homogeneous_elements(types, ty, 0)?;
    let (kind, width) = base?;
    HomogeneousAggregate::new(kind, width, count)
}

fn homogeneous_elements(
    types: &TypeTable,
    ty: TypeId,
    depth: u32,
) -> Option<(Option<(ScalarKind, u32)>, u32)> {
    if depth >= 32 {
        return None;
    }
    let ut = types.underlying_repr(ty);
    match &types.get(ut).kind {
        TypeKind::Vector { .. } => {
            let width = types.size_of(ut) as u32;
            HomogeneousAggregate::is_base(ScalarKind::Vector, width)
                .then_some((Some((ScalarKind::Vector, width)), 1))
        }
        TypeKind::Struct(s) => {
            if s.fields.is_empty() {
                return Some((None, 0));
            }
            let is_union = s.is_union;
            let total_size = s.size;
            let field_tys: Vec<TypeId> = s.fields.iter().map(|f| f.ty).collect();
            let (mut base, mut count) = (None, 0u32);
            for fty in field_tys {
                let (kind, n) = homogeneous_elements(types, fty, depth + 1)?;
                if kind.is_some() && base.is_some() && kind != base {
                    return None;
                }
                base = base.or(kind);
                count = if is_union {
                    count.max(n)
                } else {
                    count.saturating_add(n)
                };
            }
            let width = base.map_or(0, |(_, w)| w);
            (total_size == u64::from(count) * u64::from(width)).then_some((base, count))
        }
        TypeKind::Array { elem, len } => {
            let (kind, n) = homogeneous_elements(types, *elem, depth + 1)?;
            let count = n.saturating_mul(u32::try_from(*len).unwrap_or(u32::MAX));
            let width = kind.map_or(0, |(_, w)| w);
            (types.size_of(ut) == u64::from(count) * u64::from(width)).then_some((kind, count))
        }
        TypeKind::Float { bits: 32, .. } => Some((Some((ScalarKind::F32, 4)), 1)),
        TypeKind::Float { bits: 64, .. } => Some((Some((ScalarKind::F64, 8)), 1)),
        _ => None,
    }
}
