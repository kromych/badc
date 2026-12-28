//! Target C ABI classification for Rust aggregate parameters and return values.

use alloc::vec;
use alloc::vec::Vec;

use crate::Target;
use crate::badc_codegen::abi_classify::{
    AggClass, FlatField, HomogeneousAggregate, ScalarKind, classify_aggregate, is_abi_vector_width,
};
use crate::badc_codegen::ir::AggDesc;

use crate::rust::call_kind::Abi;
use crate::rust::types::{FloatKind, TypeId, TypeKind, TypeTable, int_type};

#[derive(Debug, Clone)]
pub(crate) enum RustReturnAbi {
    /// Void or scalar return (integer <= 64 bits, thin pointer, float, fieldless enum).
    Scalar,
    /// Returned via hidden caller-supplied pointer as argument 0 (SysV MEMORY / Win64, and
    /// functions of Rust on every target).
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
        flatten(types, target, ty, 0, &mut fields);
    } else {
        let mut off = 0u32;
        while off < size {
            let chunk = (size - off).min(8);
            fields.push(FlatField {
                offset: off,
                size: chunk,
                kind: ScalarKind::Int,
                align: chunk.min(align).max(1),
                no_class: false,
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

/// How a parameter of the type `ty` that is no scalar gets to a function with the ABI `abi`:
/// `None` for the address of memory that the caller gives away.
pub(crate) fn rust_param_agg_desc(
    types: &TypeTable,
    target: Target,
    abi: Abi,
    ty: TypeId,
) -> Option<AggDesc> {
    let ty = types.unwrap_transparent_abi(ty);
    let by_address = matches!(types.get(ty), TypeKind::Struct(s) if s.repr.is_passed_by_address);
    if by_address || !types.is_aggregate(ty) {
        return None;
    }
    if target.is_wasm() {
        return scalar_desc(types, ty);
    }
    let desc = build_agg_desc(types, target, ty);
    if desc.homogeneous.is_none() {
        if matches!(target, Target::PeX64(_)) {
            if !matches!(desc.size, 1 | 2 | 4 | 8) {
                return None;
            }
        } else if desc.size > 16 && (abi.is_rust() || !matches!(target, Target::ElfX64(_))) {
            // The C ABI of System V copies the value to the stack, but for a vector.
            let class = classify_aggregate(&desc, target.abi(), false);
            return matches!(class, AggClass::Regs(_)).then_some(desc);
        }
    }
    Some(desc)
}

pub(crate) fn rust_return_abi(
    types: &TypeTable,
    target: Target,
    abi: Abi,
    ty: TypeId,
) -> RustReturnAbi {
    let ty = types.unwrap_transparent_abi(ty);
    if types.is_zero_sized(ty) || !types.is_aggregate(ty) {
        return RustReturnAbi::Scalar;
    }
    if target.is_wasm() {
        let desc = scalar_desc(types, ty).filter(|desc| desc.size <= 8);
        return desc.map_or(RustReturnAbi::OutPtr, RustReturnAbi::Regs);
    }
    let aarch64 = target.is_aarch64();
    let win64 = matches!(target, Target::PeX64(_));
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
    } else if abi.is_rust() {
        RustReturnAbi::OutPtr
    } else {
        RustReturnAbi::Indirect(desc)
    }
}

/// A type whose values WebAssembly passes as the one scalar that they consist of. Those of
/// others are passed by their address (Tool Conventions, Basic C ABI).
fn scalar_desc(types: &TypeTable, ty: TypeId) -> Option<AggDesc> {
    let scalar = only_scalar(types, ty)?;
    let size = types.size_of(ty) as u32;
    if types.size_of(scalar) as u32 != size {
        return None;
    }
    let align = types.align_of(ty).max(1) as u32;
    Some(AggDesc {
        size,
        align,
        member_align: member_align_of(types, ty),
        fields: vec![FlatField {
            offset: 0,
            size,
            kind: match types.float_kind(scalar) {
                Some(FloatKind::F32) => ScalarKind::F32,
                Some(FloatKind::F64) => ScalarKind::F64,
                None => ScalarKind::Int,
            },
            align: size,
            no_class: false,
        }],
        homogeneous: None,
        vector: false,
    })
}

/// The type of the scalar that a value of the type consists of, if there is one alone.
fn only_scalar(types: &TypeTable, ty: TypeId) -> Option<TypeId> {
    if types.frame(ty).is_some() || types.is_fat_ptr(ty) {
        return None;
    }
    let part = match types.get(ty) {
        TypeKind::Array { elem, len: 1 } => *elem,
        TypeKind::Array { .. } => return None,
        TypeKind::Struct(_) | TypeKind::Tuple(_) | TypeKind::Union(_) | TypeKind::Enum(_) => {
            let parts = groups(types, ty).into_iter().flatten().map(|(_, ty)| ty);
            let mut parts = parts.filter(|&ty| !types.is_zero_sized(ty));
            let part = parts.next()?;
            if parts.next().is_some() {
                return None;
            }
            part
        }
        _ => return Some(ty),
    };
    only_scalar(types, part)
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

/// The groups of values, with their offsets, of which a value of the type `ty` consists: one
/// for each field of a union and each variant of an enum. The state of a coroutine has none.
fn groups(types: &TypeTable, ty: TypeId) -> Vec<Vec<(u64, TypeId)>> {
    match types.get(ty) {
        _ if types.frame(ty).is_some() => Vec::new(),
        TypeKind::Struct(s) => vec![s.fields.iter().map(|f| (f.offset, f.ty)).collect()],
        TypeKind::Tuple(t) => {
            let elems = t.offsets.iter().copied().zip(t.elems.iter().copied());
            vec![elems.collect()]
        }
        TypeKind::Union(u) => u.fields.iter().map(|f| vec![(0, f.ty)]).collect(),
        TypeKind::Enum(e) => {
            let tag = e.tag_place().map(|(offset, kind)| (offset, int_type(kind)));
            let variants = e.variants.iter();
            let fields = variants.map(|v| v.fields.iter().map(|f| (f.offset, f.ty)));
            fields
                .map(|fields| tag.into_iter().chain(fields).collect())
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Whether the type is a vector that the calling conventions of the target pass as a whole.
fn is_whole_vector(types: &TypeTable, target: Target, ty: TypeId) -> bool {
    let size = types.size_of(ty) as u32;
    let is_vector = matches!(types.get(ty), TypeKind::Struct(s) if s.repr.is_simd);
    is_vector && (is_abi_vector_width(size) || size == 32 && matches!(target, Target::ElfX64(_)))
}

/// Adds the scalars and the vectors at `offset` that a value of the type `ty` can consist of.
fn flatten(types: &TypeTable, target: Target, ty: TypeId, offset: u64, out: &mut Vec<FlatField>) {
    let mut push = |at: u64, size: u64, kind| {
        let (offset, size) = ((offset + at) as u32, size as u32);
        let field = FlatField {
            offset,
            size,
            kind,
            align: size.min(16),
            no_class: false,
        };
        if !out.contains(&field) {
            out.push(field);
        }
    };
    let size = types.size_of(ty);
    let mut words = || {
        let starts = (0..size).step_by(8);
        starts.for_each(|at| push(at, (size - at).min(8), ScalarKind::Int));
    };
    match types.get(ty) {
        TypeKind::Float(FloatKind::F32) => push(0, 4, ScalarKind::F32),
        TypeKind::Float(FloatKind::F64) => push(0, 8, ScalarKind::F64),
        TypeKind::Bool
        | TypeKind::Char
        | TypeKind::Int(_)
        | TypeKind::Ptr { .. }
        | TypeKind::Ref { .. }
        | TypeKind::FnPtr(_) => words(),
        _ if types.frame(ty).is_some() => words(),
        _ if is_whole_vector(types, target, ty) => push(0, size, ScalarKind::Vector),
        TypeKind::Array { elem, len } => {
            let size = types.size_of(*elem);
            let elems = if size == 0 { 0 } else { *len };
            (0..elems).for_each(|i| flatten(types, target, *elem, offset + i * size, out));
        }
        _ => {
            for (at, ty) in groups(types, ty).into_iter().flatten() {
                flatten(types, target, ty, offset + at, out);
            }
        }
    }
}

/// How many values of the type `base`, with its size, a value of the type `ty` consists of, if
/// there is nothing else in it (AAPCS64 5.9.5).
fn elements(
    types: &TypeTable,
    target: Target,
    ty: TypeId,
    base: &mut Option<(ScalarKind, u64)>,
) -> Option<u64> {
    let size = types.size_of(ty);
    if size == 0 {
        return Some(0);
    }
    let mut one = |found| u64::from(*base.get_or_insert(found) == found);
    let count = match types.get(ty) {
        TypeKind::Float(FloatKind::F32) => one((ScalarKind::F32, size)),
        TypeKind::Float(FloatKind::F64) => one((ScalarKind::F64, size)),
        _ if is_whole_vector(types, target, ty) => one((ScalarKind::Vector, size)),
        TypeKind::Array { elem, len } => elements(types, target, *elem, base)? * len,
        _ => {
            let mut most = 0;
            for group in groups(types, ty) {
                let mut count = 0;
                for (_, ty) in group {
                    count += elements(types, target, ty, base)?;
                }
                most = count.max(most);
            }
            most
        }
    };
    let width = base.map_or(0, |(_, width)| width);
    (count * width == size).then_some(count)
}

fn homogeneous_aggregate(
    types: &TypeTable,
    target: Target,
    ty: TypeId,
) -> Option<HomogeneousAggregate> {
    let mut base = None;
    let count = target
        .is_aarch64()
        .then(|| elements(types, target, ty, &mut base))??;
    let (kind, width) = base?;
    let is_short = (1..=4).contains(&count);
    is_short.then(|| HomogeneousAggregate::new(kind, width as u32, count as u32))?
}
