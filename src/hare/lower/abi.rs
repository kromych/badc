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
        TyKind::Prim(
            PrimType::I64 | PrimType::U64 | PrimType::Size | PrimType::Uintptr | PrimType::Null,
        )
        | TyKind::Pointer { .. }
        | TyKind::Func(_) => LoadKind::I64,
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
    match ts.get(d).kind.clone() {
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
        TyKind::Struct { packed, fields } => {
            for f in fields {
                let start = out.len();
                flatten_hare_fields(ts, f.ty, base_off + f.offset as u32, out);
                if packed {
                    for ff in &mut out[start..] {
                        ff.align = 1;
                    }
                }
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
            // Tag u32 at offset 0.
            out.push(FlatField {
                offset: base_off,
                size: 4,
                kind: ScalarKind::Int,
                align: 4,
                single_fp_vector: false,
            });
            // Union of all non-zero-sized payloads at their aligned offsets.
            for m in members {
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
            let esz = ts.size_of(elem);
            if esz == 0 || esz == SIZE_UNDEFINED {
                return;
            }
            let total = esz.saturating_mul(n);
            // Large arrays (> 64 bytes) always classify as MEMORY/by-ref, but
            // `AggDesc.fields` must still cover the full byte span because the
            // inliner (`agg_pieces`) copies returned aggregates by their fields.
            if total > 64 {
                out.push(FlatField {
                    offset: base_off,
                    size: total.min(u64::from(u32::MAX)) as u32,
                    kind: ScalarKind::Int,
                    align: (ts.align_of(elem).clamp(1, 16)) as u32,
                    single_fp_vector: false,
                });
                return;
            }
            for i in 0..n {
                flatten_hare_fields(ts, elem, base_off + (i * esz) as u32, out);
            }
        }
        _ => {}
    }
}

/// Detect AAPCS64 homogeneous floating-point aggregate (1..=4 identical f32 or f64 fields).
fn detect_hfa(target: Target, size: u32, fields: &[FlatField]) -> Option<HomogeneousAggregate> {
    if !matches!(
        target,
        Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64
    ) {
        return None;
    }
    if fields.is_empty() || fields.len() > 4 {
        return None;
    }
    let first = fields[0];
    if !matches!(first.kind, ScalarKind::F32 | ScalarKind::F64) {
        return None;
    }
    if size != first.size * (fields.len() as u32) {
        return None;
    }
    for (k, f) in fields.iter().enumerate() {
        if f.kind != first.kind || f.size != first.size || f.offset != (k as u32) * first.size {
            return None;
        }
    }
    HomogeneousAggregate::new(first.kind, first.size, fields.len() as u32)
}

pub(crate) fn build_agg_desc(ts: &TypeStore, target: Target, ty: TypeId) -> AggDesc {
    let d = ts.dealias(ty);
    let size = ts.size_of(d) as u32;
    let align = (ts.align_of(d).max(1)) as u32;
    let mut fields = Vec::new();
    flatten_hare_fields(ts, d, 0, &mut fields);
    let homogeneous = detect_hfa(target, size, &fields);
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
    }
}

/// Build the packed [`VaArgDesc`] for `vaarg(ap, ty)` on `target` plus whether
/// the backend expects a 3rd stack-temporary argument (`HOMOGENEOUS` on AAPCS64
/// or `EIGHTBYTES` on SysV x86-64). Mirrors `c5::compiler::expr::parse_va_arg_operands`.
pub(crate) fn build_va_arg_desc(ts: &TypeStore, target: Target, ty: TypeId) -> (VaArgDesc, bool) {
    if is_zero_sized(ts, ty) {
        return (
            VaArgDesc {
                size: 0,
                kind: VaArgDesc::NONE,
                align: 8,
                by_ref: false,
                elements: 0,
                eightbytes: 0,
            },
            false,
        );
    }
    if !is_aggregate(ts, ty) {
        let is_fp = is_float(ts, ty);
        let sz = if is_fp { 8 } else { ts.size_of(ty) as u32 };
        return (
            VaArgDesc {
                size: sz,
                kind: if is_fp {
                    VaArgDesc::FLOAT
                } else {
                    VaArgDesc::INT
                },
                align: 8,
                by_ref: false,
                elements: 0,
                eightbytes: 0,
            },
            false,
        );
    }
    let agg = build_agg_desc(ts, target, ty);
    let abi_obj = target.abi();
    let row = target.abi_row(CallConv::Target);
    let by_ref = match row {
        Target::LinuxAarch64 | Target::MacOSAarch64 => agg.size > 16 && agg.homogeneous.is_none(),
        Target::WindowsAarch64 => agg.size > 16,
        Target::WindowsX64 => !matches!(agg.size, 1 | 2 | 4 | 8),
        Target::LinuxX64 => false,
    };
    let slot_align = arg_align(agg.align, agg.member_align, abi_obj).clamp(8, 16);
    if by_ref {
        return (
            VaArgDesc {
                size: agg.size,
                kind: VaArgDesc::INT,
                align: 8,
                by_ref: true,
                elements: 0,
                eightbytes: 0,
            },
            false,
        );
    }
    if abi_obj.aarch64_host_variadic()
        && let Some(hfa) = agg.homogeneous
    {
        return (
            VaArgDesc {
                size: agg.size,
                kind: VaArgDesc::HOMOGENEOUS,
                align: slot_align,
                by_ref: false,
                elements: hfa.count() as u8,
                eightbytes: 0,
            },
            true,
        );
    }
    if abi_obj.sysv_host_variadic() {
        let AggClass::Regs(classes) = classify_aggregate(&agg, abi_obj, false) else {
            return (
                VaArgDesc {
                    size: agg.size,
                    kind: VaArgDesc::MEMORY,
                    align: slot_align,
                    by_ref: false,
                    elements: 0,
                    eightbytes: 0,
                },
                false,
            );
        };
        match classes.as_slice() {
            [RegClass::Sse] => {
                return (
                    VaArgDesc {
                        size: agg.size,
                        kind: VaArgDesc::FLOAT,
                        align: slot_align,
                        by_ref: false,
                        elements: 0,
                        eightbytes: 0,
                    },
                    false,
                );
            }
            [RegClass::Vector] => {
                return (
                    VaArgDesc {
                        size: agg.size,
                        kind: VaArgDesc::VECTOR,
                        align: slot_align,
                        by_ref: false,
                        elements: 0,
                        eightbytes: 0,
                    },
                    false,
                );
            }
            [RegClass::Vector256] => {
                return (
                    VaArgDesc {
                        size: agg.size,
                        kind: VaArgDesc::MEMORY,
                        align: slot_align,
                        by_ref: false,
                        elements: 0,
                        eightbytes: 0,
                    },
                    false,
                );
            }
            c if c.iter().all(|c| *c == RegClass::Integer)
                && c.len() == agg.size.div_ceil(8) as usize =>
            {
                return (
                    VaArgDesc {
                        size: agg.size,
                        kind: VaArgDesc::INT,
                        align: slot_align,
                        by_ref: false,
                        elements: 0,
                        eightbytes: 0,
                    },
                    false,
                );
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
                return (
                    VaArgDesc {
                        size: agg.size,
                        kind: VaArgDesc::EIGHTBYTES,
                        align: slot_align,
                        by_ref: false,
                        elements: 0,
                        eightbytes: codes,
                    },
                    true,
                );
            }
        }
    }
    (
        VaArgDesc {
            size: agg.size,
            kind: VaArgDesc::INT,
            align: slot_align,
            by_ref: false,
            elements: 0,
            eightbytes: 0,
        },
        false,
    )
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
    }
}
