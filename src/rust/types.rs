//! Concrete Rust type table and target-aware layout computation.

use crate::hash::HashMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;
use core::ops::{Deref, DerefMut};

mod layout;

use layout::{Layout, Progress};

use super::call_kind::CallKind;
pub use layout::{Frame, Missing, Niche, Parts, field, tag_type};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Repr {
    pub is_c: bool,
    pub is_transparent: bool,
    pub packed: Option<u32>,
    pub align: Option<u32>,
    pub int_tag: Option<IntKind>,
    /// The values that a field never has are no values that the type never has.
    pub hides_niches: bool,
    /// The last field of the struct stays the last because it can have no size.
    pub keeps_last: bool,
    /// Holds what can change behind a shared reference.
    pub is_cell: bool,
    /// A vector, which has the alignment of its size.
    pub is_simd: bool,
    /// The bits that the scalar at the start of the type never has.
    pub hole: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntKind {
    I8,
    I16,
    I32,
    I64,
    I128,
    Isize,
    U8,
    U16,
    U32,
    U64,
    U128,
    Usize,
}

impl IntKind {
    pub fn signed(self) -> bool {
        matches!(
            self,
            IntKind::I8
                | IntKind::I16
                | IntKind::I32
                | IntKind::I64
                | IntKind::I128
                | IntKind::Isize
        )
    }

    pub fn bits(self) -> u16 {
        match self {
            IntKind::I8 | IntKind::U8 => 8,
            IntKind::I16 | IntKind::U16 => 16,
            IntKind::I32 | IntKind::U32 => 32,
            IntKind::I64 | IntKind::U64 | IntKind::Isize | IntKind::Usize => 64,
            IntKind::I128 | IntKind::U128 => 128,
        }
    }

    pub fn bytes(self) -> u64 {
        u64::from(self.bits() / 8)
    }

    /// The smallest and the largest value. That of `u128` has the bits of -1.
    pub fn limits(self) -> (i128, i128) {
        let unused = 128 - u32::from(self.bits());
        match self.signed() {
            true => (i128::MIN >> unused, i128::MAX >> unused),
            false => (0, (u128::MAX >> unused) as i128),
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        use IntKind::*;
        let all = [
            I8, I16, I32, I64, I128, Isize, U8, U16, U32, U64, U128, Usize,
        ];
        all.into_iter().find(|kind| kind.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            IntKind::I8 => "i8",
            IntKind::I16 => "i16",
            IntKind::I32 => "i32",
            IntKind::I64 => "i64",
            IntKind::I128 => "i128",
            IntKind::Isize => "isize",
            IntKind::U8 => "u8",
            IntKind::U16 => "u16",
            IntKind::U32 => "u32",
            IntKind::U64 => "u64",
            IntKind::U128 => "u128",
            IntKind::Usize => "usize",
        }
    }

    pub fn from_repr_name(s: &str) -> Option<Self> {
        Some(match s {
            "i8" => IntKind::I8,
            "i16" => IntKind::I16,
            "i32" => IntKind::I32,
            "i64" => IntKind::I64,
            "i128" => IntKind::I128,
            "isize" => IntKind::Isize,
            "u8" => IntKind::U8,
            "u16" => IntKind::U16,
            "u32" => IntKind::U32,
            "u64" => IntKind::U64,
            "u128" => IntKind::U128,
            "usize" => IntKind::Usize,
            _ => return None,
        })
    }

    pub fn min_val(self) -> i128 {
        match self {
            IntKind::I8 => i128::from(i8::MIN),
            IntKind::I16 => i128::from(i16::MIN),
            IntKind::I32 => i128::from(i32::MIN),
            IntKind::I64 | IntKind::Isize => i128::from(i64::MIN),
            IntKind::I128 => i128::MIN,
            IntKind::U8
            | IntKind::U16
            | IntKind::U32
            | IntKind::U64
            | IntKind::U128
            | IntKind::Usize => 0,
        }
    }

    pub fn max_val_u128(self) -> u128 {
        match self {
            IntKind::I8 => i8::MAX as u128,
            IntKind::I16 => i16::MAX as u128,
            IntKind::I32 => i32::MAX as u128,
            IntKind::I64 | IntKind::Isize => i64::MAX as u128,
            IntKind::I128 => i128::MAX as u128,
            IntKind::U8 => u128::from(u8::MAX),
            IntKind::U16 => u128::from(u16::MAX),
            IntKind::U32 => u128::from(u32::MAX),
            IntKind::U64 | IntKind::Usize => u128::from(u64::MAX),
            IntKind::U128 => u128::MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloatKind {
    F32,
    F64,
}

impl FloatKind {
    pub fn bits(self) -> u16 {
        match self {
            FloatKind::F32 => 32,
            FloatKind::F64 => 64,
        }
    }

    pub fn bytes(self) -> u64 {
        match self {
            FloatKind::F32 => 4,
            FloatKind::F64 => 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            FloatKind::F32 => "f32",
            FloatKind::F64 => "f64",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StructFieldInfo {
    pub name: String,
    pub ty: TypeId,
    pub offset: u64,
}

/// The fields or the variants of a type. A type that is only named does not have them.
#[derive(Debug, Clone)]
pub struct Known<T>(Option<T>);

impl<T> Known<T> {
    pub const NOT_YET: Self = Self(None);
}

impl<T> From<T> for Known<T> {
    fn from(value: T) -> Self {
        Self(Some(value))
    }
}

impl<T> Deref for Known<T> {
    type Target = T;

    fn deref(&self) -> &T {
        let parts = self.0.as_ref();
        parts.expect("the layout is demanded before the parts of a type are used")
    }
}

impl<T> DerefMut for Known<T> {
    fn deref_mut(&mut self) -> &mut T {
        let parts = self.0.as_mut();
        parts.expect("the layout is demanded before the parts of a type are used")
    }
}

impl<'a, T> IntoIterator for &'a Known<Vec<T>> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// What a pointer to a type holds besides the address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metadata {
    None,
    /// The number of elements of a slice, or of bytes of a `str`.
    Length,
    Vtable,
}

#[derive(Debug, Clone)]
pub struct StructType {
    pub name: String,
    pub is_tuple: bool,
    pub repr: Repr,
    pub fields: Known<Vec<StructFieldInfo>>,
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone)]
pub struct UnionType {
    pub name: String,
    pub repr: Repr,
    pub fields: Known<Vec<StructFieldInfo>>,
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone)]
pub struct EnumVariantInfo {
    pub name: String,
    pub discriminant: i128,
    pub is_tuple: bool,
    pub fields: Vec<StructFieldInfo>, // offsets are relative to the variant payload start
}

impl EnumVariantInfo {
    /// Whether the variant's path names a constructor: `V()` with no fields declares a
    /// function, `V` a value.
    pub fn has_ctor(&self) -> bool {
        self.is_tuple || !self.fields.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumNiche {
    pub some_idx: usize,
    pub none_idx: usize,
    pub payload_ty: TypeId,
    pub niche_offset: u64,
    pub niche_ty: TypeId,
    pub niche_val: i128,
}

impl EnumNiche {
    pub fn is_scalar(&self, types: &TypeTable, enum_size: u64) -> bool {
        enum_size > 0
            && enum_size <= 8
            && self.niche_offset == 0
            && !matches!(
                types.int_kind(self.niche_ty),
                Some(IntKind::I128 | IntKind::U128)
            )
            && types.size_of(self.niche_ty) == enum_size
    }
}

#[derive(Debug, Clone)]
pub struct EnumType {
    pub name: String,
    pub repr: Repr,
    pub tag_ty: TypeId,
    pub has_payload: bool,
    pub payload_offset: u64,
    pub variants: Known<Vec<EnumVariantInfo>>,
    pub size: u64,
    pub align: u64,
    /// When `Some(niche)`, this 2-variant Rust enum uses niche optimization:
    /// `none_idx` is represented by writing `niche_val` at `niche_offset` (type `niche_ty`),
    /// and `some_idx` stores its single non-ZST field directly at offset 0 (no separate tag).
    pub niche: Option<EnumNiche>,
    /// True when a compact Rust multi-variant enum has at most one inhabited
    /// variant and that variant is zero-sized (e.g. `Option<Infallible>`),
    /// giving total size 0 without mutating `tag_ty`.
    pub tagless_zst: bool,
}

#[derive(Debug, Clone)]
pub struct TupleType {
    pub elems: Vec<TypeId>,
    pub offsets: Vec<u64>,
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FnPtrType {
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub call: CallKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DynTraitType {
    pub trait_id: usize,
    pub name: String,
    pub type_args: Vec<TypeId>,
    pub assoc_bindings: Vec<(String, TypeId)>,
    pub fn_sig: Option<(Vec<TypeId>, TypeId)>,
    /// The auto traits, with their names.
    pub autos: Vec<(usize, String)>,
}

#[derive(Debug, Clone)]
pub enum TypeKind {
    Unit,
    Never,
    Bool,
    Char,
    Int(IntKind),
    Float(FloatKind),
    Str,
    Slice(TypeId),
    Ptr { mutable: bool, inner: TypeId },
    Ref { mutable: bool, inner: TypeId },
    Array { elem: TypeId, len: u64 },
    Tuple(TupleType),
    Struct(alloc::rc::Rc<StructType>),
    Union(UnionType),
    Enum(alloc::rc::Rc<EnumType>),
    FnPtr(FnPtrType),
    DynTrait(DynTraitType),
}

impl TypeKind {
    /// A struct whose fields are not known.
    pub fn named_struct(name: String, is_tuple: bool, repr: Repr) -> Self {
        Self::Struct(alloc::rc::Rc::new(StructType {
            name,
            is_tuple,
            repr,
            fields: Known::NOT_YET,
            size: 0,
            align: 1,
        }))
    }
}

/// Pre-interned primitive TypeIds.
pub const TY_UNIT: TypeId = TypeId(0);
pub const TY_NEVER: TypeId = TypeId(1);
pub const TY_BOOL: TypeId = TypeId(2);
pub const TY_CHAR: TypeId = TypeId(3);
pub const TY_I8: TypeId = TypeId(4);
pub const TY_I16: TypeId = TypeId(5);
pub const TY_I32: TypeId = TypeId(6);
pub const TY_I64: TypeId = TypeId(7);
pub const TY_I128: TypeId = TypeId(8);
pub const TY_ISIZE: TypeId = TypeId(9);
pub const TY_U8: TypeId = TypeId(10);
pub const TY_U16: TypeId = TypeId(11);
pub const TY_U32: TypeId = TypeId(12);
pub const TY_U64: TypeId = TypeId(13);
pub const TY_U128: TypeId = TypeId(14);
pub const TY_USIZE: TypeId = TypeId(15);
pub const TY_F32: TypeId = TypeId(16);
pub const TY_F64: TypeId = TypeId(17);
pub const TY_STR: TypeId = TypeId(18);
pub const TY_STR_REF: TypeId = TypeId(19);

pub fn int_type(k: IntKind) -> TypeId {
    match k {
        IntKind::I8 => TY_I8,
        IntKind::I16 => TY_I16,
        IntKind::I32 => TY_I32,
        IntKind::I64 => TY_I64,
        IntKind::I128 => TY_I128,
        IntKind::Isize => TY_ISIZE,
        IntKind::U8 => TY_U8,
        IntKind::U16 => TY_U16,
        IntKind::U32 => TY_U32,
        IntKind::U64 => TY_U64,
        IntKind::U128 => TY_U128,
        IntKind::Usize => TY_USIZE,
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct UnaryInternCache {
    ref_immut: Option<TypeId>,
    ref_mut: Option<TypeId>,
    ptr_immut: Option<TypeId>,
    ptr_mut: Option<TypeId>,
    slice: Option<TypeId>,
}

#[derive(Debug, Clone)]
pub struct TypeTable {
    kinds: Vec<TypeKind>,
    unary_cache: Vec<UnaryInternCache>,
    array_cache: HashMap<(TypeId, u64), TypeId>,
    tuple_cache: HashMap<Vec<TypeId>, TypeId>,
    fn_ptr_cache: HashMap<FnPtrType, TypeId>,
    dyn_trait_cache: HashMap<DynTraitType, TypeId>,
    layouts: Vec<Layout>,
    /// The types that are being laid out, each inside the one before it.
    active: Vec<TypeId>,
    /// Circles of types that contain one another by value.
    endless: Vec<Vec<TypeId>>,
    frames: HashMap<TypeId, Frame>,
    /// The last type whose size was asked for before it was known.
    asked_early: Cell<Option<TypeId>>,
}

impl Default for TypeTable {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeTable {
    pub fn new() -> Self {
        let kinds = vec![
            TypeKind::Unit,                  // 0
            TypeKind::Never,                 // 1
            TypeKind::Bool,                  // 2
            TypeKind::Char,                  // 3
            TypeKind::Int(IntKind::I8),      // 4
            TypeKind::Int(IntKind::I16),     // 5
            TypeKind::Int(IntKind::I32),     // 6
            TypeKind::Int(IntKind::I64),     // 7
            TypeKind::Int(IntKind::I128),    // 8
            TypeKind::Int(IntKind::Isize),   // 9
            TypeKind::Int(IntKind::U8),      // 10
            TypeKind::Int(IntKind::U16),     // 11
            TypeKind::Int(IntKind::U32),     // 12
            TypeKind::Int(IntKind::U64),     // 13
            TypeKind::Int(IntKind::U128),    // 14
            TypeKind::Int(IntKind::Usize),   // 15
            TypeKind::Float(FloatKind::F32), // 16
            TypeKind::Float(FloatKind::F64), // 17
            TypeKind::Str,                   // 18
            TypeKind::Ref {
                mutable: false,
                inner: TY_STR,
            }, // 19
        ];
        let mut unary_cache = vec![UnaryInternCache::default(); kinds.len()];
        unary_cache[TY_STR.0 as usize].ref_immut = Some(TY_STR_REF);
        Self {
            layouts: vec![Layout::LEAF; kinds.len()],
            active: Vec::new(),
            endless: Vec::new(),
            frames: HashMap::default(),
            asked_early: Cell::new(None),
            kinds,
            unary_cache,
            array_cache: HashMap::default(),
            tuple_cache: HashMap::default(),
            fn_ptr_cache: HashMap::default(),
            dyn_trait_cache: HashMap::default(),
        }
    }

    pub fn len(&self) -> usize {
        self.kinds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    pub fn get(&self, id: TypeId) -> &TypeKind {
        &self.kinds[id.0 as usize]
    }

    fn push(&mut self, kind: TypeKind, layout: Layout) -> TypeId {
        let id = TypeId(self.kinds.len() as u32);
        self.kinds.push(kind);
        self.layouts.push(layout);
        self.unary_cache.push(UnaryInternCache::default());
        id
    }

    pub fn intern_ptr(&mut self, mutable: bool, inner: TypeId) -> TypeId {
        let idx = inner.0 as usize;
        let cached = if mutable {
            self.unary_cache[idx].ptr_mut
        } else {
            self.unary_cache[idx].ptr_immut
        };
        if let Some(id) = cached {
            return id;
        }
        let id = self.push(TypeKind::Ptr { mutable, inner }, Layout::LEAF);
        if mutable {
            self.unary_cache[idx].ptr_mut = Some(id);
        } else {
            self.unary_cache[idx].ptr_immut = Some(id);
        }
        id
    }

    pub fn intern_ref(&mut self, mutable: bool, inner: TypeId) -> TypeId {
        let idx = inner.0 as usize;
        let cached = if mutable {
            self.unary_cache[idx].ref_mut
        } else {
            self.unary_cache[idx].ref_immut
        };
        if let Some(id) = cached {
            return id;
        }
        let id = self.push(TypeKind::Ref { mutable, inner }, Layout::LEAF);
        if mutable {
            self.unary_cache[idx].ref_mut = Some(id);
        } else {
            self.unary_cache[idx].ref_immut = Some(id);
        }
        id
    }

    pub fn intern_slice(&mut self, elem: TypeId) -> TypeId {
        let idx = elem.0 as usize;
        if let Some(id) = self.unary_cache[idx].slice {
            return id;
        }
        let id = self.push(TypeKind::Slice(elem), Layout::LEAF);
        self.unary_cache[idx].slice = Some(id);
        id
    }

    pub fn intern_array(&mut self, elem: TypeId, len: u64) -> TypeId {
        if let Some(&id) = self.array_cache.get(&(elem, len)) {
            return id;
        }
        let id = self.push(TypeKind::Array { elem, len }, Layout::LEAF);
        self.array_cache.insert((elem, len), id);
        id
    }

    pub fn intern_tuple(&mut self, elems: Vec<TypeId>) -> TypeId {
        if elems.is_empty() {
            return TY_UNIT;
        }
        if let Some(&id) = self.tuple_cache.get(&elems) {
            return id;
        }
        let tuple = TupleType {
            elems: elems.clone(),
            offsets: Vec::new(),
            size: 0,
            align: 1,
        };
        let id = self.push(TypeKind::Tuple(tuple), Layout::new(Progress::Open));
        // It has a layout at once if its elements have one.
        let _ = self.lay_out(id);
        self.tuple_cache.insert(elems, id);
        id
    }

    pub fn intern_fn_ptr(&mut self, fp: FnPtrType) -> TypeId {
        if let Some(&id) = self.fn_ptr_cache.get(&fp) {
            return id;
        }
        let id = self.push(TypeKind::FnPtr(fp.clone()), Layout::LEAF);
        self.fn_ptr_cache.insert(fp, id);
        id
    }

    pub fn intern_dyn_trait(&mut self, mut dt: DynTraitType) -> TypeId {
        dt.assoc_bindings.sort_by(|a, b| a.0.cmp(&b.0));
        if let Some(&id) = self.dyn_trait_cache.get(&dt) {
            return id;
        }
        let id = self.push(TypeKind::DynTrait(dt.clone()), Layout::LEAF);
        self.dyn_trait_cache.insert(dt, id);
        id
    }

    /// True for fat pointer types (`&[T]`, `&mut [T]`, `&str`, `*const [T]`, `*mut [T]`, `*const str`).
    #[inline]
    pub fn is_fat_ptr(&self, id: TypeId) -> bool {
        match self.get(id) {
            TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => self.is_unsized(*inner),
            _ => false,
        }
    }

    pub fn fat_ptr_elem(&self, id: TypeId) -> Option<TypeId> {
        match self.get(id) {
            TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => match self.get(*inner) {
                TypeKind::Slice(e) => Some(*e),
                TypeKind::Str => Some(TY_U8),
                _ => None,
            },
            _ => None,
        }
    }

    /// The offset of the field `index` of the struct or the tuple `id`.
    pub fn field_offset(&self, id: TypeId, index: usize) -> u64 {
        match self.laid_out(id) {
            TypeKind::Struct(s) => s.fields[index].offset,
            TypeKind::Tuple(t) => t.offsets[index],
            _ => unreachable!("only structs and tuples have such fields"),
        }
    }

    /// The largest alignment of the fields of a struct with `#[repr(packed)]`.
    pub fn packed_align(&self, id: TypeId) -> Option<u64> {
        match self.get(id) {
            TypeKind::Struct(s) => s.repr.packed.map(|align| u64::from(align.max(1))),
            _ => None,
        }
    }

    pub fn size_of(&self, id: TypeId) -> u64 {
        match self.laid_out(id) {
            TypeKind::Unit | TypeKind::Never => 0,
            TypeKind::Bool => 1,
            TypeKind::Char => 4,
            TypeKind::Int(k) => k.bytes(),
            TypeKind::Float(k) => k.bytes(),
            TypeKind::Str | TypeKind::Slice(_) | TypeKind::DynTrait(_) => 0,
            TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => {
                if self.is_unsized(*inner) { 16 } else { 8 }
            }
            TypeKind::Array { elem, len } => self.size_of(*elem).saturating_mul(*len),
            TypeKind::Tuple(t) => t.size,
            TypeKind::Struct(s) => s.size,
            TypeKind::Union(u) => u.size,
            TypeKind::Enum(e) => e.size,
            TypeKind::FnPtr(_) => 8,
        }
    }

    pub fn align_of(&self, id: TypeId) -> u64 {
        match self.laid_out(id) {
            TypeKind::Unit | TypeKind::Never | TypeKind::Bool => 1,
            TypeKind::Char => 4,
            TypeKind::Int(k) => k.bytes().min(16),
            TypeKind::Float(k) => k.bytes(),
            TypeKind::Str | TypeKind::DynTrait(_) => 1,
            TypeKind::Slice(e) => self.align_of(*e),
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_) => 8,
            TypeKind::Array { elem, .. } => self.align_of(*elem),
            TypeKind::Tuple(t) => t.align,
            TypeKind::Struct(s) => s.align,
            TypeKind::Union(u) => u.align,
            TypeKind::Enum(e) => e.align,
        }
    }

    pub fn is_zero_sized(&self, id: TypeId) -> bool {
        !self.is_unsized(id) && self.size_of(id) == 0
    }

    /// True for types that live in memory / pass as aggregates rather than a
    /// single 64-bit scalar register.
    pub fn is_aggregate(&self, id: TypeId) -> bool {
        match self.get(id) {
            TypeKind::Unit
            | TypeKind::Never
            | TypeKind::Bool
            | TypeKind::Char
            | TypeKind::Float(_)
            | TypeKind::FnPtr(_) => false,
            TypeKind::Int(IntKind::I128 | IntKind::U128) => true,
            TypeKind::Int(_) => false,
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } => self.is_fat_ptr(id),
            TypeKind::Enum(e) => {
                if self.is_zero_sized(id) {
                    false
                } else if let Some(niche) = e.niche {
                    !niche.is_scalar(self, e.size)
                } else {
                    e.has_payload
                        || matches!(self.int_kind(e.tag_ty), Some(IntKind::I128 | IntKind::U128))
                }
            }
            TypeKind::Struct(_)
            | TypeKind::Union(_)
            | TypeKind::Tuple(_)
            | TypeKind::Array { .. } => !self.is_zero_sized(id),
            TypeKind::Str | TypeKind::Slice(_) | TypeKind::DynTrait(_) => true,
        }
    }

    pub fn int_kind(&self, id: TypeId) -> Option<IntKind> {
        match self.get(id) {
            TypeKind::Int(k) => Some(*k),
            _ => None,
        }
    }

    pub fn float_kind(&self, id: TypeId) -> Option<FloatKind> {
        match self.get(id) {
            TypeKind::Float(k) => Some(*k),
            _ => None,
        }
    }

    pub fn is_signed_int(&self, id: TypeId) -> bool {
        self.int_kind(id).is_some_and(IntKind::signed)
    }

    pub fn is_int(&self, id: TypeId) -> bool {
        self.int_kind(id).is_some()
    }

    pub fn is_float(&self, id: TypeId) -> bool {
        self.float_kind(id).is_some()
    }

    pub fn is_numeric(&self, id: TypeId) -> bool {
        self.is_int(id) || self.is_float(id)
    }

    pub fn is_thin_ptr_or_ref(&self, id: TypeId) -> bool {
        matches!(self.get(id), TypeKind::Ptr { .. } | TypeKind::Ref { .. }) && !self.is_fat_ptr(id)
    }

    pub fn deref_inner(&self, id: TypeId) -> Option<TypeId> {
        match self.get(id) {
            TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => Some(*inner),
            _ => None,
        }
    }

    pub fn is_str_ref(&self, id: TypeId) -> bool {
        matches!(self.get(id), TypeKind::Ref { inner, .. } if *inner == TY_STR)
    }

    /// Whether `as` converts `from` to `to` other than by coercion.
    pub fn is_primitive_cast(&self, from: TypeId, to: TypeId) -> bool {
        use TypeKind::{Bool, Char, Float, FnPtr, Int, Ptr, Ref};
        match (self.get(from), self.get(to)) {
            (Int(_) | Float(_), Int(_) | Float(_)) => true,
            (Bool | Char | Ptr { .. } | FnPtr(_), Int(_)) => true,
            (Int(IntKind::U8), Char) => true,
            (Int(_) | Ref { .. } | FnPtr(_), Ptr { .. }) => true,
            // A thin pointer has no metadata for a wide one.
            (Ptr { .. }, Ptr { .. }) => !self.is_fat_ptr(to) || self.is_fat_ptr(from),
            (FnPtr(_), FnPtr(_)) => true,
            _ => self.is_fieldless_enum(from) && self.is_int(to),
        }
    }

    pub fn is_fieldless_enum(&self, id: TypeId) -> bool {
        matches!(self.get(id), TypeKind::Enum(e) if !e.has_payload)
    }

    pub fn type_name(&self, id: TypeId) -> String {
        match self.get(id) {
            TypeKind::Unit => String::from("()"),
            TypeKind::Never => String::from("!"),
            TypeKind::Bool => String::from("bool"),
            TypeKind::Char => String::from("char"),
            TypeKind::Int(k) => String::from(k.name()),
            TypeKind::Float(k) => String::from(k.name()),
            TypeKind::Str => String::from("str"),
            TypeKind::Slice(e) => format!("[{}]", self.type_name(*e)),
            TypeKind::Ptr { mutable, inner } => {
                if *mutable {
                    format!("*mut {}", self.type_name(*inner))
                } else {
                    format!("*const {}", self.type_name(*inner))
                }
            }
            TypeKind::Ref { mutable, inner } => {
                if *mutable {
                    format!("&mut {}", self.type_name(*inner))
                } else {
                    format!("&{}", self.type_name(*inner))
                }
            }
            TypeKind::Array { elem, len } => format!("[{}; {len}]", self.type_name(*elem)),
            TypeKind::Tuple(t) => {
                let mut s = String::from("(");
                for (i, &e) in t.elems.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&self.type_name(e));
                }
                if t.elems.len() == 1 {
                    s.push(',');
                }
                s.push(')');
                s
            }
            TypeKind::Struct(st) => st.name.clone(),
            TypeKind::Union(u) => u.name.clone(),
            TypeKind::Enum(e) => e.name.clone(),
            TypeKind::FnPtr(fp) => {
                let params: Vec<String> = fp.params.iter().map(|&p| self.type_name(p)).collect();
                let ret = (fp.ret != TY_UNIT).then(|| self.type_name(fp.ret));
                fp.call.show(params.join(", "), ret)
            }
            TypeKind::DynTrait(dt) => {
                let autos = dt.autos.iter().map(|(_, name)| name.as_str());
                let principal = Some(dt.name.as_str()).filter(|name| !name.is_empty());
                let all: Vec<&str> = principal.into_iter().chain(autos).collect();
                format!("dyn {}", all.join(" + "))
            }
        }
    }
}

pub fn align_up(offset: u64, align: u64) -> u64 {
    let a = align.max(1);
    let rem = offset % a;
    if rem == 0 {
        offset
    } else {
        offset.saturating_add(a - rem)
    }
}
