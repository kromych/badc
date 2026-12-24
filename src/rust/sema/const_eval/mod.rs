//! Compile-time constant evaluator for `const` items, enum discriminants,
//! array lengths `[T; N]`, range pattern bounds, and `static` initializers.

mod expr;
mod fn_eval;

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::{ExternFnId, FnId, GlobalId, HirReloc};
use crate::rust::types::*;

const MAX_CONST_DEPTH: usize = 256;
const MAX_CONST_STEPS: usize = 10_000_000;

enum ConstControl {
    Value(ConstVal, TypeId),
    Return(ConstVal, TypeId),
    Break(Option<String>, ConstVal, TypeId),
    Continue(Option<String>),
}

#[derive(Debug, Clone)]
pub(crate) enum ConstVal {
    Unit,
    UntypedNone,
    Int(i128),
    Float(f64),
    Bool(bool),
    Char(u32),
    Str(String),
    Bytes(Vec<u8>),
    FnRef(FnId),
    ExternFnRef(ExternFnId),
    GlobalRef(GlobalId),
    DeferredGlobal(GlobalId),
    LocalRef {
        frame: usize,
        name: String,
        mutable: bool,
    },
    Aggregate {
        bytes: Vec<u8>,
        relocs: Vec<HirReloc>,
    },
}

impl ConstVal {
    pub(crate) fn as_i128(&self) -> Option<i128> {
        match self {
            ConstVal::Int(v) => Some(*v),
            ConstVal::Bool(b) => Some(i128::from(*b)),
            ConstVal::Char(c) => Some(i128::from(*c)),
            _ => None,
        }
    }

    /// Encode this constant value into raw little-endian bytes and relocations
    /// for storage of type `ty`.
    pub(crate) fn encode(
        &self,
        types: &TypeTable,
        ty: TypeId,
        base_offset: usize,
        out: &mut [u8],
        relocs: &mut Vec<HirReloc>,
    ) {
        let sz = types.size_of(ty) as usize;
        if sz == 0 || out.len() < sz {
            return;
        }
        match self {
            ConstVal::Unit => {}
            ConstVal::UntypedNone => {
                if let TypeKind::Enum(e) = types.get(ty)
                    && let Some(v_idx) = e
                        .variants
                        .iter()
                        .position(|v| v.name == "None" && v.fields.is_empty())
                {
                    encode_enum_tag_or_niche(types, e, v_idx, base_offset, out, relocs);
                }
            }
            ConstVal::Bool(b) => {
                out[0] = u8::from(*b);
            }
            ConstVal::Char(c) => {
                out[..4].copy_from_slice(&c.to_le_bytes());
            }
            ConstVal::Int(v) => match sz {
                1 => out[0] = *v as u8,
                2 => out[..2].copy_from_slice(&(*v as i16).to_le_bytes()),
                4 => out[..4].copy_from_slice(&(*v as i32).to_le_bytes()),
                8 => out[..8].copy_from_slice(&(*v as i64).to_le_bytes()),
                16 => out[..16].copy_from_slice(&v.to_le_bytes()),
                _ => {}
            },
            ConstVal::Float(f) => match sz {
                4 => out[..4].copy_from_slice(&(*f as f32).to_bits().to_le_bytes()),
                8 => out[..8].copy_from_slice(&f.to_bits().to_le_bytes()),
                _ => {}
            },
            ConstVal::Str(s) => {
                // `&str` is a 16-byte fat pointer `(ptr, len)`.
                if sz == 16 {
                    relocs.push(HirReloc::Bytes {
                        offset: base_offset,
                        bytes: Rc::new(s.as_bytes().to_vec()),
                        align: 1,
                        addend: 0,
                        mutable: false,
                        sub_relocs: Rc::new(Vec::new()),
                    });
                    out[8..16].copy_from_slice(&(s.len() as u64).to_le_bytes());
                }
            }
            ConstVal::Bytes(b) => {
                if sz == 16 && types.is_fat_ptr(ty) {
                    relocs.push(HirReloc::Bytes {
                        offset: base_offset,
                        bytes: Rc::new(b.clone()),
                        align: 1,
                        addend: 0,
                        mutable: false,
                        sub_relocs: Rc::new(Vec::new()),
                    });
                    out[8..16].copy_from_slice(&(b.len() as u64).to_le_bytes());
                } else if sz == 8 {
                    relocs.push(HirReloc::Bytes {
                        offset: base_offset,
                        bytes: Rc::new(b.clone()),
                        align: 1,
                        addend: 0,
                        mutable: false,
                        sub_relocs: Rc::new(Vec::new()),
                    });
                } else if b.len() <= sz {
                    out[..b.len()].copy_from_slice(b);
                }
            }
            ConstVal::FnRef(fid) => {
                if sz == 8 {
                    relocs.push(HirReloc::Fn {
                        offset: base_offset,
                        target: *fid,
                    });
                }
            }
            ConstVal::ExternFnRef(eid) => {
                if sz == 8 {
                    relocs.push(HirReloc::ExternFn {
                        offset: base_offset,
                        target: *eid,
                    });
                }
            }
            ConstVal::GlobalRef(gid) => {
                if sz == 8 {
                    relocs.push(HirReloc::Global {
                        offset: base_offset,
                        target: *gid,
                        addend: 0,
                    });
                }
            }
            ConstVal::DeferredGlobal(_) | ConstVal::LocalRef { .. } => {}
            ConstVal::Aggregate { bytes, relocs: sub } => {
                let n = bytes.len().min(sz);
                out[..n].copy_from_slice(&bytes[..n]);
                for r in sub {
                    let mut r2 = r.clone();
                    match &mut r2 {
                        HirReloc::Global { offset, .. }
                        | HirReloc::Bytes { offset, .. }
                        | HirReloc::Fn { offset, .. }
                        | HirReloc::ExternFn { offset, .. }
                        | HirReloc::Vtable { offset, .. } => *offset += base_offset,
                    }
                    relocs.push(r2);
                }
            }
        }
    }
}

pub(super) fn encode_enum_tag_or_niche(
    types: &TypeTable,
    e: &EnumType,
    v_idx: usize,
    base_offset: usize,
    bytes: &mut [u8],
    relocs: &mut Vec<HirReloc>,
) {
    if let Some(niche) = e.niche {
        if v_idx == niche.none_idx {
            let noff = niche.niche_offset as usize;
            let nsz = types.size_of(niche.niche_ty) as usize;
            if noff + nsz <= bytes.len() {
                ConstVal::Int(niche.niche_val).encode(
                    types,
                    niche.niche_ty,
                    base_offset + noff,
                    &mut bytes[noff..noff + nsz],
                    relocs,
                );
            }
        }
    } else if e.tag_ty != TY_UNIT {
        ConstVal::Int(e.variants[v_idx].discriminant).encode(
            types,
            e.tag_ty,
            base_offset,
            bytes,
            relocs,
        );
    }
}

fn read_const_enum_disc(types: &TypeTable, val: &ConstVal, ty: TypeId) -> Option<i128> {
    if let TypeKind::Enum(e) = types.get(ty)
        && e.variants.len() == 1
        && e.tag_ty == TY_UNIT
    {
        return Some(e.variants[0].discriminant);
    }
    match val {
        ConstVal::UntypedNone => {
            if let TypeKind::Enum(e) = types.get(ty) {
                e.variants
                    .iter()
                    .find(|v| v.name == "None" && v.fields.is_empty())
                    .map(|v| v.discriminant)
            } else {
                None
            }
        }
        ConstVal::Int(n) => {
            if let TypeKind::Enum(e) = types.get(ty)
                && let Some(niche) = e.niche
            {
                let is_none = mask_int(types, niche.niche_ty, *n)
                    == mask_int(types, niche.niche_ty, niche.niche_val);
                let vidx = if is_none {
                    niche.none_idx
                } else {
                    niche.some_idx
                };
                return Some(e.variants[vidx].discriminant);
            }
            Some(*n)
        }
        ConstVal::Aggregate { bytes, relocs } => {
            if let TypeKind::Enum(e) = types.get(ty) {
                if let Some(niche) = e.niche {
                    let noff = niche.niche_offset as usize;
                    let nsz = types.size_of(niche.niche_ty) as usize;
                    let has_reloc = relocs.iter().any(|r| {
                        let roff = hir_reloc_offset(r);
                        roff >= noff && roff < noff + nsz
                    });
                    let is_none = !has_reloc
                        && decode_const_val(types, niche.niche_ty, noff, bytes, relocs)
                            .as_i128()
                            .is_some_and(|v| {
                                mask_int(types, niche.niche_ty, v)
                                    == mask_int(types, niche.niche_ty, niche.niche_val)
                            });
                    let vidx = if is_none {
                        niche.none_idx
                    } else {
                        niche.some_idx
                    };
                    return Some(e.variants[vidx].discriminant);
                }
                decode_const_val(types, e.tag_ty, 0, bytes, relocs).as_i128()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn const_vals_equal(types: &TypeTable, a: &ConstVal, b: &ConstVal, ty: TypeId) -> bool {
    match (a, b) {
        (ConstVal::Int(x), ConstVal::Int(y)) => mask_int(types, ty, *x) == mask_int(types, ty, *y),
        (ConstVal::Bool(x), ConstVal::Bool(y)) => x == y,
        (ConstVal::Char(x), ConstVal::Char(y)) => x == y,
        (ConstVal::Float(x), ConstVal::Float(y)) => x == y,
        (ConstVal::Str(x), ConstVal::Str(y)) => x == y,
        (ConstVal::Bytes(x), ConstVal::Bytes(y)) => x == y,
        (ConstVal::Unit, ConstVal::Unit) => true,
        (ConstVal::UntypedNone, ConstVal::UntypedNone) => true,
        (ConstVal::Aggregate { bytes: bx, .. }, ConstVal::Aggregate { bytes: by, .. }) => bx == by,
        _ => false,
    }
}

pub(super) fn hir_reloc_offset(r: &HirReloc) -> usize {
    match r {
        HirReloc::Global { offset, .. }
        | HirReloc::Bytes { offset, .. }
        | HirReloc::Fn { offset, .. }
        | HirReloc::ExternFn { offset, .. }
        | HirReloc::Vtable { offset, .. } => *offset,
    }
}

pub(super) fn shift_hir_reloc(r: &HirReloc, delta: isize) -> HirReloc {
    let mut c = r.clone();
    match &mut c {
        HirReloc::Global { offset, .. }
        | HirReloc::Bytes { offset, .. }
        | HirReloc::Fn { offset, .. }
        | HirReloc::ExternFn { offset, .. }
        | HirReloc::Vtable { offset, .. } => {
            *offset = (*offset as isize + delta) as usize;
        }
    }
    c
}

pub(crate) fn decode_const_val(
    types: &TypeTable,
    ty: TypeId,
    off: usize,
    bytes: &[u8],
    relocs: &[HirReloc],
) -> ConstVal {
    let sz = types.size_of(ty) as usize;
    if sz == 0 || off + sz > bytes.len() {
        return ConstVal::Unit;
    }
    let slice = &bytes[off..off + sz];
    let reloc_slice = if relocs.is_empty() {
        relocs
    } else if relocs.len() > 16 {
        let lo = relocs.partition_point(|r| hir_reloc_offset(r) < off);
        let hi = lo + relocs[lo..].partition_point(|r| hir_reloc_offset(r) < off + sz);
        &relocs[lo..hi]
    } else {
        relocs
    };
    if ty == TY_STR_REF && sz == 16 && !reloc_slice.is_empty() {
        let mut lb = [0u8; 8];
        lb.copy_from_slice(&slice[8..16]);
        let len = u64::from_le_bytes(lb) as usize;
        for r in reloc_slice {
            if let HirReloc::Bytes {
                offset,
                bytes: rbytes,
                ..
            } = r
                && *offset == off
            {
                let end = len.min(rbytes.len());
                if let Ok(s) = core::str::from_utf8(&rbytes[..end]) {
                    return ConstVal::Str(String::from(s));
                }
            }
        }
    }
    let has_reloc = !reloc_slice.is_empty()
        && reloc_slice.iter().any(|r| {
            let roff = hir_reloc_offset(r);
            roff >= off && roff < off + sz
        });
    match types.get(ty) {
        TypeKind::Bool if !has_reloc => ConstVal::Bool(slice[0] != 0),
        TypeKind::Char if !has_reloc => {
            ConstVal::Char(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        }
        TypeKind::Int(k) if !has_reloc => {
            let v: i128 = match k {
                IntKind::I8 => i128::from(slice[0] as i8),
                IntKind::U8 => i128::from(slice[0]),
                IntKind::I16 => i128::from(i16::from_le_bytes([slice[0], slice[1]])),
                IntKind::U16 => i128::from(u16::from_le_bytes([slice[0], slice[1]])),
                IntKind::I32 => {
                    i128::from(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
                }
                IntKind::U32 => {
                    i128::from(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
                }
                IntKind::I64 | IntKind::Isize => {
                    let mut a = [0u8; 8];
                    a.copy_from_slice(slice);
                    i128::from(i64::from_le_bytes(a))
                }
                IntKind::U64 | IntKind::Usize => {
                    let mut a = [0u8; 8];
                    a.copy_from_slice(slice);
                    i128::from(u64::from_le_bytes(a))
                }
                IntKind::I128 | IntKind::U128 => {
                    let mut a = [0u8; 16];
                    a.copy_from_slice(slice);
                    i128::from_le_bytes(a)
                }
            };
            ConstVal::Int(v)
        }
        TypeKind::Float(FloatKind::F32) if !has_reloc => {
            let mut a = [0u8; 4];
            a.copy_from_slice(slice);
            ConstVal::Float(f64::from(f32::from_bits(u32::from_le_bytes(a))))
        }
        TypeKind::Float(FloatKind::F64) if !has_reloc => {
            let mut a = [0u8; 8];
            a.copy_from_slice(slice);
            ConstVal::Float(f64::from_bits(u64::from_le_bytes(a)))
        }
        _ => {
            let mut sub_relocs = Vec::new();
            for r in reloc_slice {
                let roff = hir_reloc_offset(r);
                if roff >= off && roff < off + sz {
                    let mut r2 = r.clone();
                    match &mut r2 {
                        HirReloc::Global { offset, .. }
                        | HirReloc::Bytes { offset, .. }
                        | HirReloc::Fn { offset, .. }
                        | HirReloc::ExternFn { offset, .. }
                        | HirReloc::Vtable { offset, .. } => *offset -= off,
                    }
                    sub_relocs.push(r2);
                }
            }
            ConstVal::Aggregate {
                bytes: slice.to_vec(),
                relocs: sub_relocs,
            }
        }
    }
}

pub(super) fn coerce_const_val(
    types: &TypeTable,
    val: ConstVal,
    from_ty: TypeId,
    to_ty: TypeId,
) -> (ConstVal, TypeId) {
    if from_ty == to_ty {
        return (val, to_ty);
    }
    match val {
        ConstVal::Int(n) if types.is_int(to_ty) => {
            (ConstVal::Int(mask_int(types, to_ty, n)), to_ty)
        }
        ConstVal::Float(f) if types.is_float(to_ty) => (ConstVal::Float(f), to_ty),
        ConstVal::UntypedNone => (ConstVal::UntypedNone, to_ty),
        ConstVal::Aggregate {
            ref bytes,
            ref relocs,
        } => match (types.get(from_ty), types.get(to_ty)) {
            (TypeKind::Tuple(ft), TypeKind::Tuple(tt)) if ft.elems.len() == tt.elems.len() => {
                let mut out_bytes = alloc::vec![0u8; tt.size as usize];
                let mut out_relocs = Vec::new();
                for i in 0..ft.elems.len() {
                    let ev =
                        decode_const_val(types, ft.elems[i], ft.offsets[i] as usize, bytes, relocs);
                    let (cv, _) = coerce_const_val(types, ev, ft.elems[i], tt.elems[i]);
                    let o = tt.offsets[i] as usize;
                    let esz = types.size_of(tt.elems[i]) as usize;
                    cv.encode(
                        types,
                        tt.elems[i],
                        o,
                        &mut out_bytes[o..o + esz],
                        &mut out_relocs,
                    );
                }
                (
                    ConstVal::Aggregate {
                        bytes: out_bytes,
                        relocs: out_relocs,
                    },
                    to_ty,
                )
            }
            (TypeKind::Array { elem: fe, len: fl }, TypeKind::Array { elem: te, len: tl })
                if fl == tl =>
            {
                let fesz = types.size_of(*fe) as usize;
                let tesz = types.size_of(*te) as usize;
                let mut out_bytes = alloc::vec![0u8; tesz.saturating_mul(*tl as usize)];
                let mut out_relocs = Vec::new();
                for i in 0..(*tl as usize) {
                    let ev = decode_const_val(types, *fe, i * fesz, bytes, relocs);
                    let (cv, _) = coerce_const_val(types, ev, *fe, *te);
                    let o = i * tesz;
                    cv.encode(types, *te, o, &mut out_bytes[o..o + tesz], &mut out_relocs);
                }
                (
                    ConstVal::Aggregate {
                        bytes: out_bytes,
                        relocs: out_relocs,
                    },
                    to_ty,
                )
            }
            _ => (val, from_ty),
        },
        other => (other, from_ty),
    }
}

/// The scalar `cv` of the type `from` cast with `as` to the scalar type `to`.
pub(crate) fn cast_scalar(
    types: &TypeTable,
    cv: &ConstVal,
    from: TypeId,
    to: TypeId,
) -> Option<ConstVal> {
    let int = match cv {
        ConstVal::Int(v) => Some(*v),
        ConstVal::Bool(b) => Some(i128::from(*b)),
        ConstVal::Char(c) => Some(i128::from(*c)),
        _ => None,
    };
    Some(match (types.get(to), int, cv) {
        (TypeKind::Int(_), Some(v), _) => ConstVal::Int(mask_int(types, to, v)),
        (TypeKind::Char, Some(v), _) => ConstVal::Char(v as u32),
        (TypeKind::Ptr { .. }, Some(v), _) => ConstVal::Int(v),
        (TypeKind::Float(kind), Some(v), _) => {
            let is_f32 = *kind == FloatKind::F32;
            ConstVal::Float(match (types.is_signed_int(from), is_f32) {
                (true, true) => f64::from(v as f32),
                (true, false) => v as f64,
                (false, true) => f64::from(v as u128 as f32),
                (false, false) => v as u128 as f64,
            })
        }
        (TypeKind::Int(IntKind::U128), _, ConstVal::Float(f)) => ConstVal::Int(*f as u128 as i128),
        (TypeKind::Int(kind), _, ConstVal::Float(f)) => {
            let (min, max) = kind.limits();
            ConstVal::Int((*f as i128).clamp(min, max))
        }
        (TypeKind::Float(FloatKind::F32), _, ConstVal::Float(f)) => {
            ConstVal::Float(f64::from(*f as f32))
        }
        (TypeKind::Float(_), _, ConstVal::Float(f)) => ConstVal::Float(*f),
        _ => return None,
    })
}

pub(crate) fn mask_int(types: &TypeTable, ty: TypeId, v: i128) -> i128 {
    let Some(k) = types.int_kind(ty) else {
        return v;
    };
    match k {
        IntKind::I8 => (v as i8) as i128,
        IntKind::I16 => (v as i16) as i128,
        IntKind::I32 => (v as i32) as i128,
        IntKind::I64 | IntKind::Isize => (v as i64) as i128,
        IntKind::I128 => v,
        IntKind::U8 => i128::from(v as u8),
        IntKind::U16 => i128::from(v as u16),
        IntKind::U32 => i128::from(v as u32),
        IntKind::U64 | IntKind::Usize => i128::from(v as u64),
        IntKind::U128 => v,
    }
}

pub(crate) fn eval_int_binop(
    op: BinOpKind,
    a: i128,
    b: i128,
    signed: bool,
    types: &TypeTable,
    ty: TypeId,
    span: crate::rust::span::Span,
) -> Result<(ConstVal, TypeId), RustError> {
    let ua = a as u128;
    let ub = b as u128;
    let res = match op {
        BinOpKind::Add => (ConstVal::Int(mask_int(types, ty, a.wrapping_add(b))), ty),
        BinOpKind::Sub => (ConstVal::Int(mask_int(types, ty, a.wrapping_sub(b))), ty),
        BinOpKind::Mul => (ConstVal::Int(mask_int(types, ty, a.wrapping_mul(b))), ty),
        BinOpKind::Div => {
            if b == 0 {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    "division by zero in constant",
                ));
            }
            let q = if signed {
                a.wrapping_div(b)
            } else {
                (ua / ub) as i128
            };
            (ConstVal::Int(mask_int(types, ty, q)), ty)
        }
        BinOpKind::Rem => {
            if b == 0 {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    "remainder by zero in constant",
                ));
            }
            let r = if signed {
                a.wrapping_rem(b)
            } else {
                (ua % ub) as i128
            };
            (ConstVal::Int(mask_int(types, ty, r)), ty)
        }
        BinOpKind::BitAnd => (ConstVal::Int(mask_int(types, ty, a & b)), ty),
        BinOpKind::BitOr => (ConstVal::Int(mask_int(types, ty, a | b)), ty),
        BinOpKind::BitXor => (ConstVal::Int(mask_int(types, ty, a ^ b)), ty),
        BinOpKind::Shl => (
            ConstVal::Int(mask_int(types, ty, a.wrapping_shl(b as u32))),
            ty,
        ),
        BinOpKind::Shr => {
            let v = if signed {
                a.wrapping_shr(b as u32)
            } else {
                ua.wrapping_shr(b as u32) as i128
            };
            (ConstVal::Int(mask_int(types, ty, v)), ty)
        }
        BinOpKind::Eq => (ConstVal::Bool(a == b), TY_BOOL),
        BinOpKind::Ne => (ConstVal::Bool(a != b), TY_BOOL),
        BinOpKind::Lt => (
            ConstVal::Bool(if signed { a < b } else { ua < ub }),
            TY_BOOL,
        ),
        BinOpKind::Le => (
            ConstVal::Bool(if signed { a <= b } else { ua <= ub }),
            TY_BOOL,
        ),
        BinOpKind::Gt => (
            ConstVal::Bool(if signed { a > b } else { ua > ub }),
            TY_BOOL,
        ),
        BinOpKind::Ge => (
            ConstVal::Bool(if signed { a >= b } else { ua >= ub }),
            TY_BOOL,
        ),
        _ => {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "invalid binary operator on integers in constant",
            ));
        }
    };
    Ok(res)
}
