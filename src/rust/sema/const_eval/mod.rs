//! Compile-time constant evaluator for `const` items, enum discriminants,
//! array lengths `[T; N]`, range pattern bounds, and `static` initializers.

mod expr;
mod fn_eval;

use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::{FnId, GlobalId, HirReloc};
use crate::rust::types::*;

const MAX_CONST_DEPTH: usize = 64;
const MAX_CONST_STEPS: usize = 500_000;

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
    CStr(Vec<u8>),
    FnRef(FnId),
    GlobalRef(GlobalId),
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
                    && let Some(v) = e
                        .variants
                        .iter()
                        .find(|v| v.name == "None" && v.fields.is_empty())
                {
                    ConstVal::Int(v.discriminant).encode(types, e.tag_ty, base_offset, out, relocs);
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
                        bytes: s.as_bytes().to_vec(),
                        align: 1,
                        addend: 0,
                        mutable: false,
                        sub_relocs: Vec::new(),
                    });
                    out[8..16].copy_from_slice(&(s.len() as u64).to_le_bytes());
                }
            }
            ConstVal::Bytes(b) => {
                if sz == 16 && types.is_fat_ptr(ty) {
                    relocs.push(HirReloc::Bytes {
                        offset: base_offset,
                        bytes: b.clone(),
                        align: 1,
                        addend: 0,
                        mutable: false,
                        sub_relocs: Vec::new(),
                    });
                    out[8..16].copy_from_slice(&(b.len() as u64).to_le_bytes());
                } else if sz == 8 {
                    relocs.push(HirReloc::Bytes {
                        offset: base_offset,
                        bytes: b.clone(),
                        align: 1,
                        addend: 0,
                        mutable: false,
                        sub_relocs: Vec::new(),
                    });
                } else if b.len() <= sz {
                    out[..b.len()].copy_from_slice(b);
                }
            }
            ConstVal::CStr(b) => {
                let mut nul = b.clone();
                nul.push(0);
                if sz == 8 {
                    relocs.push(HirReloc::Bytes {
                        offset: base_offset,
                        bytes: nul,
                        align: 1,
                        addend: 0,
                        mutable: false,
                        sub_relocs: Vec::new(),
                    });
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
            ConstVal::GlobalRef(gid) => {
                if sz == 8 {
                    relocs.push(HirReloc::Global {
                        offset: base_offset,
                        target: *gid,
                        addend: 0,
                    });
                }
            }
            ConstVal::LocalRef { .. } => {}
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

fn read_const_enum_disc(types: &TypeTable, val: &ConstVal, ty: TypeId) -> Option<i128> {
    match val {
        ConstVal::Int(n) => Some(*n),
        ConstVal::Aggregate { bytes, relocs } => {
            if let TypeKind::Enum(e) = types.get(ty) {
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

fn decode_const_val(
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
    if ty == TY_STR_REF && sz == 16 {
        let mut lb = [0u8; 8];
        lb.copy_from_slice(&slice[8..16]);
        let len = u64::from_le_bytes(lb) as usize;
        for r in relocs {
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
    match types.get(ty) {
        TypeKind::Bool => ConstVal::Bool(slice[0] != 0),
        TypeKind::Char => {
            ConstVal::Char(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        }
        TypeKind::Int(k) => {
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
        TypeKind::Float(FloatKind::F32) => {
            let mut a = [0u8; 4];
            a.copy_from_slice(slice);
            ConstVal::Float(f64::from(f32::from_bits(u32::from_le_bytes(a))))
        }
        TypeKind::Float(FloatKind::F64) => {
            let mut a = [0u8; 8];
            a.copy_from_slice(slice);
            ConstVal::Float(f64::from_bits(u64::from_le_bytes(a)))
        }
        _ => {
            let mut sub_relocs = Vec::new();
            for r in relocs {
                let roff = match r {
                    HirReloc::Global { offset, .. }
                    | HirReloc::Bytes { offset, .. }
                    | HirReloc::Fn { offset, .. }
                    | HirReloc::ExternFn { offset, .. }
                    | HirReloc::Vtable { offset, .. } => *offset,
                };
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

fn eval_int_binop(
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
