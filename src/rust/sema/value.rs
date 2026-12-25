//! The values of constants, and the expressions and patterns that they are.

use super::typeck::defs::Res;
use super::*;

/// The value of a constant of a type that goes with it.
#[derive(Debug, Clone)]
pub(crate) enum ConstVal {
    Bool(bool),
    Char(u32),
    Int(i128),
    /// A number, not a NaN.
    Float(f64),
    Str(String),
    /// Any other value.
    Data(Data),
    /// The static has the value once it is final.
    Late(GlobalId),
}

/// The bytes of a value, and the addresses in them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Data {
    pub bytes: Vec<u8>,
    pub relocs: Vec<HirReloc>,
}

impl From<Data> for HirGlobalInit {
    fn from(data: Data) -> Self {
        HirGlobalInit::of(data.bytes, data.relocs)
    }
}

/// The integer of the kind `kind` in the little-endian `bytes`.
fn int_of(kind: IntKind, bytes: &[u8]) -> i128 {
    let bytes = bytes.iter().rev();
    let value = bytes.fold(0, |v: i128, &b| v << 8 | i128::from(b));
    let unused = 128 - u32::from(kind.bits());
    match kind.signed() {
        true => value << unused >> unused,
        false => value,
    }
}

fn float_of(kind: FloatKind, bytes: &[u8]) -> f64 {
    let bits = int_of(IntKind::U128, bytes) as u64;
    match kind {
        FloatKind::F32 => f32::from_bits(bits as u32).into(),
        FloatKind::F64 => f64::from_bits(bits),
    }
}

impl Data {
    /// The bytes that the address at `at` points to, and the addresses in them.
    fn behind(&self, at: usize) -> Option<(&[u8], &[HirReloc])> {
        self.relocs.iter().find_map(|r| match r {
            HirReloc::Bytes {
                offset,
                bytes,
                sub_relocs,
                addend: 0,
                ..
            } if *offset == at => Some((&bytes[..], &sub_relocs[..])),
            _ => None,
        })
    }

    fn length_at(&self, at: usize) -> usize {
        int_of(IntKind::Usize, &self.bytes[at..at + 8]) as usize
    }

    fn has_address(&self, at: usize, size: usize) -> bool {
        let mut offsets = self.relocs.iter().map(HirReloc::offset);
        offsets.any(|offset| (at..at + size).contains(&offset))
    }
}

impl ConstVal {
    pub fn as_i128(&self) -> Option<i128> {
        match self {
            ConstVal::Int(v) => Some(*v),
            ConstVal::Bool(b) => Some((*b).into()),
            ConstVal::Char(c) => Some((*c).into()),
            _ => None,
        }
    }

    pub fn of(types: &TypeTable, ty: TypeId, data: Data) -> Self {
        let bytes = &data.bytes[..];
        if ty == TY_STR_REF
            && let Some((text, _)) = data.behind(0)
            && let Some(text) = text.get(..data.length_at(8))
            && let Ok(text) = core::str::from_utf8(text)
        {
            return ConstVal::Str(text.into());
        }
        if !data.relocs.is_empty() {
            return ConstVal::Data(data);
        }
        match *types.get(ty) {
            TypeKind::Bool => ConstVal::Bool(bytes[0] != 0),
            TypeKind::Char => ConstVal::Char(int_of(IntKind::U32, bytes) as u32),
            TypeKind::Int(kind) => ConstVal::Int(int_of(kind, bytes)),
            TypeKind::Float(kind) if !float_of(kind, bytes).is_nan() => {
                ConstVal::Float(float_of(kind, bytes))
            }
            _ => ConstVal::Data(data),
        }
    }

    /// The bytes of the value, which has the type `ty`. One that is not final has none.
    pub fn data(&self, types: &TypeTable, ty: TypeId) -> Data {
        let size = types.size_of(ty) as usize;
        let mut relocs = Vec::new();
        let (low, high) = match self {
            ConstVal::Data(data) => return data.clone(),
            ConstVal::Late(_) => (0, 0),
            ConstVal::Str(text) => {
                relocs.push(HirReloc::Bytes {
                    offset: 0,
                    bytes: Rc::new(text.as_bytes().to_vec()),
                    align: 1,
                    addend: 0,
                    mutable: false,
                    sub_relocs: Rc::default(),
                });
                (0, text.len() as i128)
            }
            ConstVal::Float(v) if size == 4 => (i128::from((*v as f32).to_bits()), 0),
            ConstVal::Float(v) => (i128::from(v.to_bits()), 0),
            value => (value.as_i128().unwrap_or(0), 0),
        };
        let mut bytes = (low | high << 64).to_le_bytes().to_vec();
        bytes.resize(size, 0);
        Data { bytes, relocs }
    }
}

impl Sema {
    /// The value as an expression.
    pub(crate) fn const_expr(&self, value: &ConstVal, ty: TypeId, span: Span) -> HirExpr {
        let kind = match value {
            ConstVal::Bool(b) => HirExprKind::BoolLit(*b),
            ConstVal::Char(c) => HirExprKind::CharLit(*c),
            ConstVal::Int(v) => HirExprKind::IntLit(*v),
            ConstVal::Float(v) => HirExprKind::FloatLit(*v),
            ConstVal::Str(text) => HirExprKind::StrLit(text.clone()),
            ConstVal::Late(id) => HirExprKind::Global(*id),
            ConstVal::Data(data) if data.bytes.is_empty() => HirExprKind::Unit,
            ConstVal::Data(Data { bytes, relocs }) => {
                HirExprKind::ConstBytes(Box::new(HirConstBytes {
                    bytes: bytes.clone(),
                    align: self.types.align_of(ty).max(1) as usize,
                    relocs: relocs.clone(),
                }))
            }
        };
        HirExpr { kind, ty, span }
    }

    /// The pattern that only values equal to `value` match.
    pub(crate) fn const_pat(&self, value: &ConstVal, ty: TypeId, span: Span) -> Res<HirPat> {
        self.pat_at(&value.data(&self.types, ty), 0, ty, span)
    }

    fn pat_at(&self, data: &Data, at: usize, ty: TypeId, span: Span) -> Res<HirPat> {
        let types = &self.types;
        let size = types.size_of(ty) as usize;
        let own = data.bytes.get(at..at + size).unwrap_or(&[]);
        if own.is_empty() {
            let kind = HirPatKind::Wildcard;
            return Ok(HirPat { kind, ty, span });
        }
        let error = || {
            let message = "constant value cannot be used as a pattern";
            RustError::new(Phase::Sema, span, message)
        };
        let part = |offset: u64, ty: TypeId| self.pat_at(data, at + offset as usize, ty, span);
        let fields = |of: &[StructFieldInfo], start: u64| {
            let of = of.iter().enumerate();
            let pats = of.map(|(i, f)| Ok((i, part(start + f.offset, f.ty)?)));
            pats.collect::<Res<Vec<_>>>()
        };
        let kind = match types.get(ty) {
            TypeKind::Bool => HirPatKind::BoolLit(own[0] != 0),
            TypeKind::Char => HirPatKind::IntLit(int_of(IntKind::U32, own)),
            TypeKind::Int(kind) => HirPatKind::IntLit(int_of(*kind, own)),
            TypeKind::Float(kind) => HirPatKind::FloatLit(float_of(*kind, own)),
            TypeKind::Array { elem, len } => {
                let stride = types.size_of(*elem);
                let elems = (0..*len).map(|i| Ok((i as usize, part(i * stride, *elem)?)));
                HirPatKind::Array {
                    elems: elems.collect::<Res<_>>()?,
                }
            }
            TypeKind::Tuple(t) => {
                let elems = t.elems.iter().zip(t.offsets.iter()).enumerate();
                let elems = elems.map(|(i, (&ty, &offset))| Ok((i, part(offset, ty)?)));
                HirPatKind::Tuple {
                    elems: elems.collect::<Res<_>>()?,
                }
            }
            TypeKind::Struct(s) => HirPatKind::Struct {
                fields: fields(&s.fields, 0)?,
            },
            TypeKind::Enum(e) => {
                let index = self.variant_at(e, data, at).ok_or_else(error)?;
                let variant = &e.variants[index];
                HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                    variant_idx: index,
                    discriminant: variant.discriminant,
                    fields: fields(&variant.fields, e.payload_offset)?,
                }))
            }
            TypeKind::Ref { inner, .. } => {
                let unsized_len = types.is_unsized(*inner).then(|| data.length_at(at + 8));
                let (bytes, relocs) = match (data.behind(at), unsized_len) {
                    (Some(found), _) => found,
                    (None, Some(0)) => (&[][..], &[][..]),
                    (None, _) => return Err(error()),
                };
                match (types.get(*inner), unsized_len) {
                    (TypeKind::Str, Some(len)) => {
                        let text = bytes.get(..len).and_then(|b| core::str::from_utf8(b).ok());
                        HirPatKind::StrLit(text.ok_or_else(error)?.into())
                    }
                    (TypeKind::Slice(elem), Some(len)) if *elem == TY_U8 => {
                        HirPatKind::ByteStrLit(bytes.get(..len).ok_or_else(error)?.to_vec())
                    }
                    (kind, len) => {
                        let behind = Data {
                            bytes: bytes.to_vec(),
                            relocs: relocs.to_vec(),
                        };
                        let part = |at, ty| self.pat_at(&behind, at, ty, span);
                        match (kind, len) {
                            (TypeKind::Slice(elem), Some(len)) => {
                                let stride = types.size_of(*elem) as usize;
                                let elems = (0..len).map(|i| part(i * stride, *elem));
                                HirPatKind::Slice(Box::new(HirSlicePat {
                                    prefix: elems.collect::<Res<_>>()?,
                                    has_rest: false,
                                    rest_binding: None,
                                    suffix: Vec::new(),
                                }))
                            }
                            (_, None) => HirPatKind::Deref(Box::new(part(0, *inner)?)),
                            _ => return Err(error()),
                        }
                    }
                }
            }
            TypeKind::Ptr { .. } if own.len() == 8 && !data.has_address(at, 8) => {
                HirPatKind::IntLit(int_of(IntKind::Usize, own))
            }
            _ => return Err(error()),
        };
        Ok(HirPat { kind, ty, span })
    }

    /// The index of the variant that the value of the enum `e` at `at` is.
    fn variant_at(&self, e: &EnumType, data: &Data, at: usize) -> Option<usize> {
        let number = |offset: u64, ty: TypeId| {
            let (start, size) = (at + offset as usize, self.types.size_of(ty) as usize);
            let own = data.bytes.get(start..start + size)?;
            let is_address = data.has_address(start, size);
            let number = int_of(self.types.int_kind(ty)?, own);
            Some(number).filter(|_| !is_address)
        };
        if let Some(niche) = e.niche {
            let is_none = number(niche.niche_offset, niche.niche_ty) == Some(niche.niche_val);
            return Some(if is_none {
                niche.none_idx
            } else {
                niche.some_idx
            });
        }
        if e.tag_ty == TY_UNIT {
            return (e.variants.len() == 1).then_some(0);
        }
        let tag = number(0, e.tag_ty)?;
        e.variants.iter().position(|v| v.discriminant == tag)
    }
}
