//! The values of constants, and the expressions and patterns that they are.

use core::cell::RefCell;

use super::typeck::defs::Res;
use super::typeck::ty::TyKind;
use super::*;

/// The statics on the way to a part of a pattern, each of which refers to the next.
const MAX_STATICS: usize = 128;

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

    /// The pattern that only values equal to `value` match. The value has to be equal to others by
    /// its parts (Reference, `patterns.const.structural-equality`).
    pub(crate) fn const_pat(&mut self, value: &ConstVal, ty: TypeId, span: Span) -> Res<HirPat> {
        let adts = RefCell::default();
        let data = value.data(&self.types, ty);
        let data = self.with_statics(data, 0);
        let found = self.pat_at((&data, 0), ty, span, &adts)?;
        for ty in adts.into_inner() {
            if !self.is_structural(ty) {
                let name = self.types.type_name(ty);
                let message = format!("constant of non-structural type `{name}` in a pattern");
                return Err(RustError::new(Phase::Sema, span, message));
            }
        }
        Ok(found)
    }

    /// The data with the values of the statics that it refers to and that cannot change (Reference,
    /// `patterns.const.immutable`) in the place of their addresses.
    fn with_statics(&mut self, data: Data, depth: usize) -> Data {
        let Data { bytes, relocs } = data;
        // A static can refer to itself. No pattern has an end then.
        if depth > MAX_STATICS {
            return Data { bytes, relocs };
        }
        let relocs = relocs.into_iter().map(|r| match r {
            HirReloc::Global {
                offset,
                target,
                addend: 0,
            } => match self.fixed_value(target) {
                Some((value, align)) => {
                    let Data { bytes, relocs } = self.with_statics(value, depth + 1);
                    HirReloc::Bytes {
                        offset,
                        bytes: Rc::new(bytes),
                        align,
                        addend: 0,
                        mutable: false,
                        sub_relocs: Rc::new(relocs),
                    }
                }
                None => r,
            },
            HirReloc::Bytes {
                offset,
                bytes,
                align,
                addend,
                mutable,
                sub_relocs,
            } if !sub_relocs.is_empty() => {
                let behind = Data {
                    bytes: bytes.to_vec(),
                    relocs: sub_relocs.to_vec(),
                };
                let sub_relocs = Rc::new(self.with_statics(behind, depth + 1).relocs);
                HirReloc::Bytes {
                    offset,
                    bytes,
                    align,
                    addend,
                    mutable,
                    sub_relocs,
                }
            }
            other => other,
        });
        let relocs = relocs.collect();
        Data { bytes, relocs }
    }

    /// The value of a static and its alignment, if nothing can change it.
    fn fixed_value(&mut self, id: GlobalId) -> Option<(Data, usize)> {
        self.initialize(id).ok()?;
        let global = &self.globals[id.0 as usize];
        let ty = global.ty;
        if global.is_mut || self.types.has_interior_mutability(ty) {
            return None;
        }
        let align = self.types.align_of(ty).max(1) as usize;
        let data = match global.init()? {
            HirGlobalInit::Missing => return None,
            HirGlobalInit::Zero => Data {
                bytes: alloc::vec![0; self.types.size_of(ty) as usize],
                relocs: Vec::new(),
            },
            HirGlobalInit::Bytes { bytes, relocs } => Data {
                bytes: bytes.clone(),
                relocs: relocs.clone(),
            },
        };
        Some((data, align))
    }

    /// Whether the struct or enum compares its values part by part: `PartialEq` is derived for it,
    /// or the library says so.
    fn is_structural(&mut self, ty: TypeId) -> bool {
        let of = self.ty_of(ty);
        let TyKind::Adt(id, _) = *self.tys.kind(of) else {
            return true;
        };
        let head = self.head_of(of);
        [("cmp", "PartialEq"), ("marker", "StructuralPartialEq")]
            .into_iter()
            .any(|(module, name)| {
                let trait_id = self.core_trait_id(module, name);
                let impls = trait_id.map(|t| self.impls_for(t, head, false));
                impls.unwrap_or_default().into_iter().any(|i| {
                    let is_own = self.trait_impl(i).is_ok_and(
                        |info| matches!(self.tys.kind(info.self_ty), TyKind::Adt(own, _) if *own == id),
                    );
                    is_own && (module == "marker" || self.trait_impls[i].block.is_derived)
                })
            })
    }

    /// The pattern for the part of the type `ty` that begins at `at`. The structs and enums in it
    /// are added to `adts`.
    fn pat_at(
        &self,
        (data, at): (&Data, usize),
        ty: TypeId,
        span: Span,
        adts: &RefCell<Vec<TypeId>>,
    ) -> Res<HirPat> {
        let types = &self.types;
        let size = types.size_of(ty) as usize;
        let own = data.bytes.get(at..at + size).unwrap_or(&[]);
        let error = |message: &str| RustError::new(Phase::Sema, span, message);
        let unfit = || error("constant value cannot be used as a pattern");
        let address = || {
            error(
                "function pointers and raw pointers not derived from integers in patterns behave \
                 unpredictably and should not be relied upon",
            )
        };
        let part =
            |offset: u64, ty: TypeId| self.pat_at((data, at + offset as usize), ty, span, adts);
        let fields = |of: &[StructFieldInfo]| {
            let of = of.iter().enumerate();
            let pats = of.map(|(i, f)| Ok((i, part(f.offset, f.ty)?)));
            pats.collect::<Res<Vec<_>>>()
        };
        let kind = match types.get(ty) {
            TypeKind::Bool => HirPatKind::BoolLit(own[0] != 0),
            TypeKind::Char => HirPatKind::IntLit(int_of(IntKind::U32, own)),
            TypeKind::Int(kind) => HirPatKind::IntLit(int_of(*kind, own)),
            TypeKind::Float(kind) => {
                let value = float_of(*kind, own);
                if value.is_nan() {
                    return Err(error("cannot use NaN in patterns"));
                }
                HirPatKind::FloatLit(value)
            }
            TypeKind::Array { elem, len } => {
                let stride = types.size_of(*elem);
                // Without a size, all elements are the same.
                let len = if stride == 0 { (*len).min(1) } else { *len };
                let elems = (0..len).map(|i| Ok((i as usize, part(i * stride, *elem)?)));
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
            TypeKind::Struct(s) => {
                adts.borrow_mut().push(ty);
                HirPatKind::Struct {
                    fields: fields(&s.fields)?,
                }
            }
            TypeKind::Enum(e) => {
                adts.borrow_mut().push(ty);
                let index = self.variant_at(e, data, at).ok_or_else(unfit)?;
                let variant = &e.variants[index];
                HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                    variant_idx: index,
                    fields: fields(&variant.fields)?,
                }))
            }
            TypeKind::Ref { inner, .. } => {
                let unsized_len = types.is_unsized(*inner).then(|| data.length_at(at + 8));
                let (bytes, relocs) = match (data.behind(at), unsized_len) {
                    (Some(found), _) => found,
                    (None, Some(0)) => (&[][..], &[][..]),
                    // An address without a value behind it, such as that of `&()`.
                    (None, _) if types.size_of(*inner) == 0 => (&[][..], &[][..]),
                    (None, _) => return Err(unfit()),
                };
                match (types.get(*inner), unsized_len) {
                    (TypeKind::Str, Some(len)) => {
                        let text = bytes.get(..len).and_then(|b| core::str::from_utf8(b).ok());
                        HirPatKind::StrLit(text.ok_or_else(unfit)?.into())
                    }
                    (TypeKind::Slice(elem), Some(len)) if *elem == TY_U8 => {
                        HirPatKind::ByteStrLit(bytes.get(..len).ok_or_else(unfit)?.to_vec())
                    }
                    (kind, len) => {
                        let behind = Data {
                            bytes: bytes.to_vec(),
                            relocs: relocs.to_vec(),
                        };
                        let part = |at, ty| self.pat_at((&behind, at), ty, span, adts);
                        match (kind, len) {
                            (TypeKind::Slice(elem), Some(len)) => {
                                let stride = types.size_of(*elem) as usize;
                                let elems = (0..len).map(|i| part(i * stride, *elem));
                                HirPatKind::Slice(Box::new(HirSlicePat {
                                    prefix: elems.collect::<Res<_>>()?,
                                    rest: HirRest::Absent,
                                    suffix: Vec::new(),
                                }))
                            }
                            (_, None) => HirPatKind::Deref(Box::new(part(0, *inner)?)),
                            _ => return Err(unfit()),
                        }
                    }
                }
            }
            TypeKind::Ptr { .. } if own.len() == 8 && !data.has_address(at, 8) => {
                HirPatKind::IntLit(int_of(IntKind::Usize, own))
            }
            TypeKind::Ptr { .. } | TypeKind::FnPtr { .. } => return Err(address()),
            TypeKind::Union(_) => return Err(error("cannot use unions in constant patterns")),
            _ if own.is_empty() => HirPatKind::Wildcard,
            _ => return Err(unfit()),
        };
        let is_empty = own.is_empty();
        let kind = if is_empty { HirPatKind::Wildcard } else { kind };
        Ok(HirPat { kind, ty, span })
    }

    /// The index of the variant that the value of the enum `e` at `at` is.
    fn variant_at(&self, e: &EnumType, data: &Data, at: usize) -> Option<usize> {
        let bits = match e.tag_place() {
            None => Some(0),
            Some((offset, kind)) => {
                let (start, size) = (at + offset as usize, kind.bytes() as usize);
                let own = data.bytes.get(start..start + size)?;
                let bits = int_of(IntKind::U128, own) as u128;
                (!data.has_address(start, size)).then_some(bits)
            }
        };
        e.variant_with(bits)
    }
}
