//! Map Hare types to `badc` SSA scalar/aggregate ABI descriptors.

use alloc::vec::Vec;

use crate::Target;
use crate::c5::codegen::CallConv;
use crate::c5::codegen::abi_classify::{
    AggClass, FlatField, HomogeneousAggregate, RegClass, ScalarKind, arg_align, classify_aggregate,
    register_slots,
};
use crate::c5::ir::{AggDesc, LoadKind, StoreKind};
use crate::c5::op::VaArgDesc;

use super::super::ast::PrimType;
use super::super::types::{ArrayKind, SIZE_UNDEFINED, TyKind, TypeId, TypeStore};

#[derive(Debug, Clone)]
pub(crate) enum ParamAbi {
    ZeroSized,
    Scalar {
        load_kind: LoadKind,
        store_kind: StoreKind,
        is_fp: bool,
        is_f32: bool,
        width: u8,
    },
    AggInRegs(AggDesc),
    AggByRef {
        size: i64,
        align: u32,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum ReturnAbi {
    Void,
    Scalar {
        load_kind: LoadKind,
        is_fp: bool,
        is_f32: bool,
    },
    AggRegs(AggDesc),
    AggIndirect(AggDesc),
    AggOutPtr {
        size: i64,
        align: u32,
    },
}

pub(crate) fn is_zero_sized(ts: &TypeStore, ty: TypeId) -> bool {
    let d = ts.dealias(ty);
    if matches!(
        d,
        TypeId::VOID
            | TypeId::DONE
            | TypeId::NOMEM
            | TypeId::NEVER
            | TypeId::UNDEFINED
            | TypeId::INVALID
    ) {
        return true;
    }
    ts.size_of(d) == 0
}

pub(crate) fn is_aggregate(ts: &TypeStore, ty: TypeId) -> bool {
    if is_zero_sized(ts, ty) {
        return false;
    }
    let d = ts.dealias(ty);
    matches!(
        ts.get(d).kind,
        TyKind::Struct { .. }
            | TyKind::Union { .. }
            | TyKind::Tuple(_)
            | TyKind::Tagged(_)
            | TyKind::Slice(_)
            | TyKind::Array { .. }
            | TyKind::Prim(PrimType::Str | PrimType::Valist)
    )
}

pub(crate) fn is_float(ts: &TypeStore, ty: TypeId) -> bool {
    matches!(ts.dealias(ty), TypeId::F32 | TypeId::F64)
}

pub(crate) fn is_f32(ts: &TypeStore, ty: TypeId) -> bool {
    ts.dealias(ty) == TypeId::F32
}

pub(crate) fn ptr_load_kind(ts: &TypeStore) -> LoadKind {
    if ts.ptr_size() == 4 {
        LoadKind::U32
    } else {
        LoadKind::I64
    }
}

pub(crate) fn ptr_store_kind(ts: &TypeStore) -> StoreKind {
    if ts.ptr_size() == 4 {
        StoreKind::I32
    } else {
        StoreKind::I64
    }
}

pub(crate) fn hare_c_type_tag(ts: &TypeStore, ty: TypeId) -> i64 {
    use crate::c5::compiler::types::{UNSIGNED_BIT, void_ty};
    use crate::c5::token::Ty;
    if is_zero_sized(ts, ty) {
        return void_ty();
    }
    let d = ts.enum_storage(ty);
    match ts.get(d).kind {
        TyKind::Prim(PrimType::Bool) => Ty::Bool as i64,
        TyKind::Prim(PrimType::I8) => Ty::Char as i64,
        TyKind::Prim(PrimType::U8) => (Ty::Char as i64) | UNSIGNED_BIT,
        TyKind::Prim(PrimType::I16) => Ty::Short as i64,
        TyKind::Prim(PrimType::U16) => (Ty::Short as i64) | UNSIGNED_BIT,
        TyKind::Prim(PrimType::I32 | PrimType::Int) => Ty::Int as i64,
        TyKind::Prim(PrimType::U32 | PrimType::Uint | PrimType::Rune) => {
            (Ty::Int as i64) | UNSIGNED_BIT
        }
        TyKind::Prim(PrimType::I64) => Ty::LongLong as i64,
        TyKind::Prim(PrimType::U64) => (Ty::LongLong as i64) | UNSIGNED_BIT,
        TyKind::Prim(PrimType::F32) => Ty::Float as i64,
        TyKind::Prim(PrimType::F64) => Ty::Double as i64,
        TyKind::Prim(PrimType::Size | PrimType::Uintptr | PrimType::Null)
        | TyKind::Pointer { .. }
        | TyKind::Func(_) => (Ty::Int as i64) + (Ty::Ptr as i64),
        _ => void_ty(),
    }
}

/// WebAssembly Basic C ABI single-leaf scalar aggregate detection: recursively
/// unwrap a struct/tuple/union/1-element array containing a single non-empty
/// scalar leaf at offset 0 whose size equals the aggregate size.
pub(crate) fn wasm_single_leaf_desc(ts: &TypeStore, target: Target, ty: TypeId) -> Option<AggDesc> {
    if !is_aggregate(ts, ty) || is_zero_sized(ts, ty) {
        return None;
    }
    let d = ts.dealias(ty);
    let total = ts.size_of(d);
    if total == 0 || total == SIZE_UNDEFINED || total > 8 {
        return None;
    }
    match &ts.get(d).kind {
        TyKind::Prim(PrimType::Str) | TyKind::Slice(_) | TyKind::Tagged(_) => return None,
        TyKind::Union { fields } => {
            let non_zst: Vec<TypeId> = fields
                .iter()
                .map(|f| f.ty)
                .filter(|&ft| !is_zero_sized(ts, ft))
                .collect();
            if non_zst.len() != 1 {
                return None;
            }
            let inner = non_zst[0];
            if ts.size_of(inner) != total {
                return None;
            }
            if is_aggregate(ts, inner) {
                return wasm_single_leaf_desc(ts, target, inner);
            }
        }
        TyKind::Struct { fields, .. } => {
            let non_zst: Vec<(u64, TypeId)> = fields
                .iter()
                .filter(|f| !is_zero_sized(ts, f.ty))
                .map(|f| (f.offset, f.ty))
                .collect();
            if non_zst.len() != 1 || non_zst[0].0 != 0 || ts.size_of(non_zst[0].1) != total {
                return None;
            }
            if is_aggregate(ts, non_zst[0].1) {
                return wasm_single_leaf_desc(ts, target, non_zst[0].1);
            }
        }
        TyKind::Tuple(elems) => {
            let non_zst: Vec<(u64, TypeId)> = elems
                .iter()
                .filter(|e| !is_zero_sized(ts, e.ty))
                .map(|e| (e.offset, e.ty))
                .collect();
            if non_zst.len() != 1 || non_zst[0].0 != 0 || ts.size_of(non_zst[0].1) != total {
                return None;
            }
            if is_aggregate(ts, non_zst[0].1) {
                return wasm_single_leaf_desc(ts, target, non_zst[0].1);
            }
        }
        TyKind::Array {
            elem,
            kind: ArrayKind::Bounded(1) | ArrayKind::Expandable(1),
        } => {
            if ts.size_of(*elem) != total {
                return None;
            }
            if is_aggregate(ts, *elem) {
                return wasm_single_leaf_desc(ts, target, *elem);
            }
        }
        _ => return None,
    }
    let desc = build_agg_desc(ts, target, d);
    (desc.fields.len() == 1 && desc.fields[0].offset == 0 && desc.fields[0].size == desc.size)
        .then_some(desc)
}

pub(crate) fn load_kind(ts: &TypeStore, ty: TypeId) -> LoadKind {
    let d = ts.enum_storage(ty);
    match ts.get(d).kind {
        TyKind::Prim(PrimType::Bool | PrimType::U8) => LoadKind::U8,
        TyKind::Prim(PrimType::I8) => LoadKind::I8,
        TyKind::Prim(PrimType::U16) => LoadKind::U16,
        TyKind::Prim(PrimType::I16) => LoadKind::I16,
        TyKind::Prim(PrimType::U32 | PrimType::Uint | PrimType::Rune) => LoadKind::U32,
        TyKind::Prim(PrimType::I32 | PrimType::Int) => LoadKind::I32,
        TyKind::Prim(PrimType::F32) => LoadKind::F32,
        TyKind::Prim(PrimType::F64) => LoadKind::F64,
        TyKind::Prim(PrimType::I64 | PrimType::U64) => LoadKind::I64,
        TyKind::Prim(PrimType::Size | PrimType::Uintptr | PrimType::Null)
        | TyKind::Pointer { .. }
        | TyKind::Func(_) => ptr_load_kind(ts),
        _ => LoadKind::I64,
    }
}

pub(crate) fn store_kind(ts: &TypeStore, ty: TypeId) -> StoreKind {
    let d = ts.enum_storage(ty);
    match ts.get(d).kind {
        TyKind::Prim(PrimType::Bool | PrimType::U8 | PrimType::I8) => StoreKind::I8,
        TyKind::Prim(PrimType::U16 | PrimType::I16) => StoreKind::I16,
        TyKind::Prim(
            PrimType::U32 | PrimType::Uint | PrimType::I32 | PrimType::Int | PrimType::Rune,
        ) => StoreKind::I32,
        TyKind::Prim(PrimType::F32) => StoreKind::F32,
        TyKind::Prim(PrimType::F64) => StoreKind::F64,
        TyKind::Prim(PrimType::Size | PrimType::Uintptr | PrimType::Null)
        | TyKind::Pointer { .. }
        | TyKind::Func(_) => ptr_store_kind(ts),
        _ => StoreKind::I64,
    }
}

pub(crate) fn scalar_width(ts: &TypeStore, ty: TypeId) -> u8 {
    let sz = ts.size_of(ts.dealias(ty));
    match sz {
        1 => 1,
        2 => 2,
        4 => 4,
        _ => 8,
    }
}

/// Flatten a Hare aggregate into leaf scalar fields for SysV / AAPCS64 / Win64 ABI classification.
fn flatten_hare_fields(ts: &TypeStore, ty: TypeId, base_off: u32, out: &mut Vec<FlatField>) {
    if is_zero_sized(ts, ty) {
        return;
    }
    let d = ts.enum_storage(ty);
    match &ts.get(d).kind {
        TyKind::Prim(PrimType::F32) => out.push(FlatField {
            offset: base_off,
            size: 4,
            kind: ScalarKind::F32,
            align: 4,
            single_fp_vector: false,
        }),
        TyKind::Prim(PrimType::F64) => out.push(FlatField {
            offset: base_off,
            size: 8,
            kind: ScalarKind::F64,
            align: 8,
            single_fp_vector: false,
        }),
        TyKind::Prim(PrimType::Str) | TyKind::Slice(_) => {
            // { data: *opaque, length: size, capacity: size }
            let psz = ts.size_of(TypeId::UINTPTR) as u32;
            for k in 0..3 {
                out.push(FlatField {
                    offset: base_off + k * psz,
                    size: psz,
                    kind: ScalarKind::Int,
                    align: psz,
                    single_fp_vector: false,
                });
            }
        }
        TyKind::Prim(PrimType::Valist) => {
            let sz = ts.size_of(d) as u32;
            let al = (ts.align_of(d).max(1)) as u32;
            let mut off = 0u32;
            while off < sz {
                let step = (sz - off).min(8);
                out.push(FlatField {
                    offset: base_off + off,
                    size: step,
                    kind: ScalarKind::Int,
                    align: al.min(step),
                    single_fp_vector: false,
                });
                off += step;
            }
        }
        TyKind::Prim(_) | TyKind::Pointer { .. } | TyKind::Func(_) => {
            let sz = (ts.size_of(d).max(1)) as u32;
            let al = (ts.align_of(d).max(1)) as u32;
            out.push(FlatField {
                offset: base_off,
                size: sz,
                kind: ScalarKind::Int,
                align: al,
                single_fp_vector: false,
            });
        }
        TyKind::Struct { fields, .. } => {
            for f in fields {
                flatten_hare_fields(ts, f.ty, base_off + f.offset as u32, out);
            }
        }
        TyKind::Union { fields } => {
            for f in fields {
                flatten_hare_fields(ts, f.ty, base_off, out);
            }
        }
        TyKind::Tuple(elems) => {
            for el in elems {
                flatten_hare_fields(ts, el.ty, base_off + el.offset as u32, out);
            }
        }
        TyKind::Tagged(members) => {
            out.push(FlatField {
                offset: base_off,
                size: 4,
                kind: ScalarKind::Int,
                align: 4,
                single_fp_vector: false,
            });
            for &m in members {
                if !is_zero_sized(ts, m) {
                    let poff = ts.tagged_payload_offset(m) as u32;
                    flatten_hare_fields(ts, m, base_off + poff, out);
                }
            }
        }
        TyKind::Array {
            elem,
            kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
        } => {
            let esz = ts.size_of(*elem);
            if esz == 0 || esz == SIZE_UNDEFINED {
                return;
            }
            let total = esz.saturating_mul(*n);
            if total > 64 {
                out.push(FlatField {
                    offset: base_off,
                    size: total.min(u64::from(u32::MAX)) as u32,
                    kind: ScalarKind::Int,
                    align: (ts.align_of(*elem).clamp(1, 16)) as u32,
                    single_fp_vector: false,
                });
                return;
            }
            for i in 0..*n {
                flatten_hare_fields(ts, *elem, base_off + (i * esz) as u32, out);
            }
        }
        _ => {}
    }
}

fn homogeneous_elements(ts: &TypeStore, ty: TypeId) -> Option<(Option<(ScalarKind, u32)>, u32)> {
    if is_zero_sized(ts, ty) {
        return Some((None, 0));
    }
    let d = ts.dealias(ty);
    let combine = |iter: &mut dyn Iterator<Item = TypeId>, is_union: bool| {
        let (mut base, mut count) = (None, 0u32);
        for sub_ty in iter {
            let (kind, n) = homogeneous_elements(ts, sub_ty)?;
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
        (ts.size_of(d) == u64::from(count) * u64::from(width)).then_some((base, count))
    };
    match &ts.get(d).kind {
        TyKind::Prim(PrimType::F32) => Some((Some((ScalarKind::F32, 4)), 1)),
        TyKind::Prim(PrimType::F64) => Some((Some((ScalarKind::F64, 8)), 1)),
        TyKind::Struct { fields, .. } => combine(&mut fields.iter().map(|f| f.ty), false),
        TyKind::Union { fields } => combine(&mut fields.iter().map(|f| f.ty), true),
        TyKind::Tuple(elems) => combine(&mut elems.iter().map(|e| e.ty), false),
        TyKind::Array {
            elem,
            kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
        } => {
            let (kind, elem_cnt) = homogeneous_elements(ts, *elem)?;
            let len = u32::try_from(*n).ok()?;
            let count = elem_cnt.checked_mul(len)?;
            let width = kind.map_or(0, |(_, w)| w);
            (ts.size_of(d) == u64::from(count) * u64::from(width)).then_some((kind, count))
        }
        _ => None,
    }
}

/// Detect AAPCS64 homogeneous floating-point aggregate (1..=4 identical f32 or f64 elements).
fn detect_hfa(ts: &TypeStore, target: Target, ty: TypeId) -> Option<HomogeneousAggregate> {
    if !matches!(
        target,
        Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64
    ) {
        return None;
    }
    let (Some((kind, width)), count) = homogeneous_elements(ts, ty)? else {
        return None;
    };
    if !(1..=4).contains(&count) {
        return None;
    }
    HomogeneousAggregate::new(kind, width, count)
}

pub(crate) fn build_agg_desc(ts: &TypeStore, target: Target, ty: TypeId) -> AggDesc {
    let d = ts.dealias(ty);
    let size = ts.size_of(d) as u32;
    let align = (ts.align_of(d).max(1)) as u32;
    let mut fields = Vec::new();
    flatten_hare_fields(ts, d, 0, &mut fields);
    let homogeneous = detect_hfa(ts, target, d);
    AggDesc {
        size,
        align,
        member_align: align,
        fields,
        homogeneous,
        vector: false,
    }
}

pub(crate) fn classify_param_abi(ts: &TypeStore, target: Target, ty: TypeId) -> ParamAbi {
    classify_param_abi_variadic(ts, target, ty, false)
}

pub(crate) fn classify_param_abi_variadic(
    ts: &TypeStore,
    target: Target,
    ty: TypeId,
    variadic: bool,
) -> ParamAbi {
    if is_zero_sized(ts, ty) {
        return ParamAbi::ZeroSized;
    }
    if !is_aggregate(ts, ty) {
        return ParamAbi::Scalar {
            load_kind: load_kind(ts, ty),
            store_kind: store_kind(ts, ty),
            is_fp: is_float(ts, ty),
            is_f32: is_f32(ts, ty),
            width: scalar_width(ts, ty),
        };
    }
    let desc = build_agg_desc(ts, target, ty);
    let size = desc.size as i64;
    let align = desc.align;
    let row = target.abi_row(CallConv::Target);
    // Windows AArch64 passes every variadic composite > 16 bytes by reference
    // (including HFAs); non-variadic HFAs and other AArch64 targets pass HFAs in regs.
    if desc.homogeneous.is_some() && !(variadic && row == Target::WindowsAarch64 && desc.size > 16)
    {
        return ParamAbi::AggInRegs(desc);
    }
    match row {
        Target::WindowsX64 => {
            if matches!(desc.size, 1 | 2 | 4 | 8) {
                ParamAbi::AggInRegs(desc)
            } else {
                ParamAbi::AggByRef { size, align }
            }
        }
        Target::LinuxX64 => ParamAbi::AggInRegs(desc),
        Target::LinuxAarch64 | Target::MacOSAarch64 | Target::WindowsAarch64 => {
            if desc.size <= 16 {
                ParamAbi::AggInRegs(desc)
            } else {
                ParamAbi::AggByRef { size, align }
            }
        }
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            if let Some(unboxed) = wasm_single_leaf_desc(ts, target, ty) {
                ParamAbi::AggInRegs(unboxed)
            } else {
                ParamAbi::AggByRef { size, align }
            }
        }
    }
}

/// Build the packed [`VaArgDesc`] for `vaarg(ap, ty)` on `target` plus whether
/// the backend expects a 3rd stack-temporary argument (`HOMOGENEOUS` on AAPCS64
/// or `EIGHTBYTES` on SysV x86-64). Mirrors `c5::compiler::expr::parse_va_arg_operands`.
pub(crate) fn build_va_arg_desc(ts: &TypeStore, target: Target, ty: TypeId) -> (VaArgDesc, bool) {
    let mk = |size, kind, align| VaArgDesc {
        size,
        kind,
        align,
        by_ref: false,
        elements: 0,
        eightbytes: 0,
    };
    if is_zero_sized(ts, ty) {
        return (mk(0, VaArgDesc::NONE, 8), false);
    }
    if !is_aggregate(ts, ty) {
        let is_fp = is_float(ts, ty);
        let sz = if is_fp { 8 } else { ts.size_of(ty) as u32 };
        let kind = if is_fp {
            VaArgDesc::FLOAT
        } else {
            VaArgDesc::INT
        };
        return (mk(sz, kind, 8), false);
    }
    let agg = build_agg_desc(ts, target, ty);
    let abi_obj = target.abi();
    let row = target.abi_row(CallConv::Target);
    let by_ref = match row {
        Target::LinuxAarch64 | Target::MacOSAarch64 => agg.size > 16 && agg.homogeneous.is_none(),
        Target::WindowsAarch64 => agg.size > 16,
        Target::WindowsX64 => !matches!(agg.size, 1 | 2 | 4 | 8),
        Target::LinuxX64 => false,
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            wasm_single_leaf_desc(ts, target, ty).is_none()
        }
    };
    let slot_align = arg_align(agg.align, agg.member_align, abi_obj).clamp(8, 16);
    if by_ref {
        let mut d = mk(agg.size, VaArgDesc::INT, 8);
        d.by_ref = true;
        return (d, false);
    }
    if abi_obj.aarch64_host_variadic()
        && let Some(hfa) = agg.homogeneous
    {
        let mut d = mk(agg.size, VaArgDesc::HOMOGENEOUS, slot_align);
        d.elements = hfa.count() as u8;
        return (d, true);
    }
    if abi_obj.sysv_host_variadic() {
        let AggClass::Regs(classes) = classify_aggregate(&agg, abi_obj, false) else {
            return (mk(agg.size, VaArgDesc::MEMORY, slot_align), false);
        };
        return match classes.as_slice() {
            [RegClass::Sse] => (mk(agg.size, VaArgDesc::FLOAT, slot_align), false),
            [RegClass::Vector] => (mk(agg.size, VaArgDesc::VECTOR, slot_align), false),
            [RegClass::Vector256] => (mk(agg.size, VaArgDesc::MEMORY, slot_align), false),
            c if c.iter().all(|c| *c == RegClass::Integer)
                && c.len() == agg.size.div_ceil(8) as usize =>
            {
                (mk(agg.size, VaArgDesc::INT, slot_align), false)
            }
            _ => {
                let codes = register_slots(&classes).fold(0u8, |codes, (class, off)| {
                    let k = 2 * (off / 8);
                    codes
                        | match class {
                            RegClass::Integer => VaArgDesc::EB_INTEGER << k,
                            RegClass::Sse => VaArgDesc::EB_SSE << k,
                            RegClass::Vector => {
                                (VaArgDesc::EB_SSE << k) | (VaArgDesc::EB_SSEUP << (k + 2))
                            }
                            _ => 0,
                        }
                });
                let mut d = mk(agg.size, VaArgDesc::EIGHTBYTES, slot_align);
                d.eightbytes = codes;
                (d, true)
            }
        };
    }
    (mk(agg.size, VaArgDesc::INT, slot_align), false)
}

pub(crate) fn classify_return_abi(ts: &TypeStore, target: Target, ty: TypeId) -> ReturnAbi {
    if is_zero_sized(ts, ty) {
        return ReturnAbi::Void;
    }
    if !is_aggregate(ts, ty) {
        return ReturnAbi::Scalar {
            load_kind: load_kind(ts, ty),
            is_fp: is_float(ts, ty),
            is_f32: is_f32(ts, ty),
        };
    }
    let desc = build_agg_desc(ts, target, ty);
    let size = desc.size as i64;
    let align = desc.align;
    if desc.homogeneous.is_some() {
        return ReturnAbi::AggRegs(desc);
    }
    let row = target.abi_row(CallConv::Target);
    match row {
        Target::WindowsX64 => {
            if matches!(desc.size, 1 | 2 | 4 | 8) {
                ReturnAbi::AggRegs(desc)
            } else {
                ReturnAbi::AggOutPtr { size, align }
            }
        }
        Target::LinuxX64 => match classify_aggregate(&desc, row.abi(), true) {
            AggClass::ReturnIndirect => ReturnAbi::AggOutPtr { size, align },
            _ => ReturnAbi::AggRegs(desc),
        },
        Target::LinuxAarch64 | Target::MacOSAarch64 | Target::WindowsAarch64 => {
            if desc.size <= 16 {
                ReturnAbi::AggRegs(desc)
            } else {
                ReturnAbi::AggIndirect(desc)
            }
        }
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            if let Some(unboxed) = wasm_single_leaf_desc(ts, target, ty) {
                ReturnAbi::AggRegs(unboxed)
            } else {
                ReturnAbi::AggOutPtr { size, align }
            }
        }
    }
}
