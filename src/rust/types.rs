//! Concrete Rust type table and target-aware layout computation.

use crate::hash::HashMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicU32, Ordering};

mod enums;
mod layout;
mod niche;

use layout::{Layout, Progress};

use super::ast::FnKind;
use super::call_kind::CallKind;
use crate::badc_codegen::target::Target;
pub use enums::{Tag, TagNiche};
pub use layout::{Frame, Missing, Parts, Places, field};
pub use niche::Niche;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Repr {
    /// The default representation is written out.
    pub is_rust: bool,
    pub is_c: bool,
    /// A value is passed as that of the only field with a size, if there is one alone.
    pub is_transparent: bool,
    pub packed: Option<u32>,
    pub align: Option<u32>,
    pub int_tag: Option<IntKind>,
    /// Holds what can change behind a shared reference. It can have all values there, so that
    /// a niche of a field is none of the type.
    pub is_cell: bool,
    /// A vector, which has the alignment of its size.
    pub is_simd: bool,
    /// The first and the last value of the scalar in the first field that has a size, if they
    /// are not those of its type.
    pub first_value: Option<u128>,
    pub last_value: Option<u128>,
    /// The last two arguments of the type are these values.
    pub has_range_arguments: bool,
    /// A value is passed to a function as its address, as an array of C is.
    pub is_passed_by_address: bool,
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

    /// The type if it has the same size on all targets.
    pub fn portable(self) -> Option<FixedInt> {
        Some(match self {
            IntKind::I8 => FixedInt::I8,
            IntKind::I16 => FixedInt::I16,
            IntKind::I32 => FixedInt::I32,
            IntKind::I64 => FixedInt::I64,
            IntKind::I128 => FixedInt::I128,
            IntKind::U8 => FixedInt::U8,
            IntKind::U16 => FixedInt::U16,
            IntKind::U32 => FixedInt::U32,
            IntKind::U64 => FixedInt::U64,
            IntKind::U128 => FixedInt::U128,
            IntKind::Isize | IntKind::Usize => return None,
        })
    }

    /// The type with the same numbers on a target whose addresses have the size `word`.
    pub fn fixed(self, word: Word) -> FixedInt {
        self.portable().unwrap_or(match self.signed() {
            true => word.signed(),
            false => word.unsigned(),
        })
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
}

/// The size of an address, which `isize` and `usize` have as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Four,
    Eight,
}

impl Word {
    pub fn of(target: Target) -> Self {
        match target.is_ilp32() {
            true => Self::Four,
            false => Self::Eight,
        }
    }

    pub fn bytes(self) -> u64 {
        self.unsigned().bytes()
    }

    /// The number of bytes, for the memory of the compiler.
    pub fn size(self) -> usize {
        self.bytes() as usize
    }

    pub fn unsigned(self) -> FixedInt {
        match self {
            Self::Four => FixedInt::U32,
            Self::Eight => FixedInt::U64,
        }
    }

    pub fn signed(self) -> FixedInt {
        match self {
            Self::Four => FixedInt::I32,
            Self::Eight => FixedInt::I64,
        }
    }
}

/// An integer type with the same size on all targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FixedInt {
    I8,
    I16,
    I32,
    I64,
    I128,
    U8,
    U16,
    U32,
    U64,
    U128,
}

impl From<FixedInt> for IntKind {
    fn from(kind: FixedInt) -> Self {
        match kind {
            FixedInt::I8 => Self::I8,
            FixedInt::I16 => Self::I16,
            FixedInt::I32 => Self::I32,
            FixedInt::I64 => Self::I64,
            FixedInt::I128 => Self::I128,
            FixedInt::U8 => Self::U8,
            FixedInt::U16 => Self::U16,
            FixedInt::U32 => Self::U32,
            FixedInt::U64 => Self::U64,
            FixedInt::U128 => Self::U128,
        }
    }
}

impl FixedInt {
    pub fn signed(self) -> bool {
        IntKind::from(self).signed()
    }

    pub fn bits(self) -> u16 {
        match self {
            Self::I8 | Self::U8 => 8,
            Self::I16 | Self::U16 => 16,
            Self::I32 | Self::U32 => 32,
            Self::I64 | Self::U64 => 64,
            Self::I128 | Self::U128 => 128,
        }
    }

    pub fn bytes(self) -> u64 {
        u64::from(self.bits() / 8)
    }

    /// The type with the same sign that has this size.
    pub fn with_bytes(self, bytes: u64) -> Option<Self> {
        use FixedInt::*;
        let all = [I8, I16, I32, I64, I128, U8, U16, U32, U64, U128];
        let is_it = |kind: &Self| kind.bytes() == bytes && kind.signed() == self.signed();
        all.into_iter().find(is_it)
    }

    /// The largest number with as many bits as the type.
    pub fn mask(self) -> u128 {
        u128::MAX >> (128 - u32::from(self.bits()))
    }

    /// The smallest and the largest value. That of `u128` has the bits of -1.
    pub fn limits(self) -> (i128, i128) {
        let unused = 128 - u32::from(self.bits());
        match self.signed() {
            true => (i128::MIN >> unused, i128::MAX >> unused),
            false => (0, (u128::MAX >> unused) as i128),
        }
    }

    /// Whether each number of the type fills the bits of a register as the same bits of `to` do.
    pub fn extends_as(self, to: FixedInt) -> bool {
        match (self.signed(), to.signed()) {
            (true, false) => to.bits() >= 64,
            (false, true) => to.bits() >= 64 || self.bits() < to.bits(),
            _ => self.bits() <= to.bits(),
        }
    }

    /// The low bits of `value` as a number of the type; one of `u128` as its bit pattern.
    pub fn wrap(self, value: i128) -> i128 {
        let unused = 128 - u32::from(self.bits());
        let high = value << unused;
        match self.signed() {
            true => high >> unused,
            false => (high as u128 >> unused) as i128,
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
    /// The last field stays the last because it can have no size in another instance.
    pub has_open_end: bool,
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
    pub fields: Vec<StructFieldInfo>,
}

impl EnumVariantInfo {
    /// Whether the variant's path names a constructor: `V()` with no fields declares a
    /// function, `V` a value.
    pub fn has_ctor(&self) -> bool {
        self.is_tuple || !self.fields.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct EnumType {
    pub name: String,
    pub repr: Repr,
    /// Whether a variant has fields.
    pub has_fields: bool,
    pub variants: Known<Vec<EnumVariantInfo>>,
    pub tag: Known<Tag>,
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone)]
pub struct TupleType {
    pub elems: Vec<TypeId>,
    pub offsets: Vec<u64>,
    pub size: u64,
    pub align: u64,
}

/// The lifetimes that the binder of a function pointer or an object type binds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum BoundLifetimes {
    #[default]
    None,
    /// Each place of one.
    At(Arc<[BoundAt]>),
    /// They were in a projection or an `impl Trait` type, and nothing tells where they are in the
    /// type that it stands for. The number is that of the type which had it.
    Lost(u64),
}

/// The place of a lifetime of a binder.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BoundAt {
    /// The numbers of the parts that lead to the type that has the lifetime, and the number of the
    /// lifetime there.
    pub way: Vec<u16>,
    /// The number of the lifetime among those of the binder, in the order of their first places.
    pub lifetime: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FnPtrType {
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub call: CallKind,
    pub binds: BoundLifetimes,
}

/// The value of a generic parameter in an instance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonoArg {
    Type(TypeId),
    Const(i128),
}

/// A type of trait objects.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DynTraitType {
    pub principal: DynPrincipal,
    /// The associated types that it states, by their names.
    pub assocs: Vec<(String, TypeId)>,
    /// The auto traits, with their names.
    pub autos: Vec<(usize, String)>,
    pub binds: BoundLifetimes,
}

/// What an object type has besides auto traits.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DynPrincipal {
    None,
    Trait {
        id: usize,
        name: String,
        args: Vec<MonoArg>,
    },
    /// A trait of functions, `dyn Fn(A) -> B`.
    Fn {
        kind: FnKind,
        params: Vec<TypeId>,
        ret: TypeId,
    },
}

impl DynPrincipal {
    fn name(&self) -> Option<&str> {
        match self {
            Self::None => None,
            Self::Trait { name, .. } => Some(name),
            Self::Fn { kind, .. } => Some(kind.trait_name()),
        }
    }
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
    Struct(Arc<StructType>),
    Union(UnionType),
    Enum(Arc<EnumType>),
    FnPtr(FnPtrType),
    DynTrait(DynTraitType),
}

impl TypeKind {
    /// A struct whose fields are not known.
    pub fn named_struct(name: String, is_tuple: bool, repr: Repr) -> Self {
        Self::Struct(Arc::new(StructType {
            name,
            is_tuple,
            has_open_end: false,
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

pub fn int_type(k: impl Into<IntKind>) -> TypeId {
    match k.into() {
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

/// The length from which on names of types are cut.
pub const MAX_NAME: usize = 2048;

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
    word: Word,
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
    /// The states of coroutines, and what they hold besides their fields once that is known.
    frames: HashMap<TypeId, Option<Frame>>,
    asked_early: AskedEarly,
}

/// The last type whose size was asked for before it was known, if there is one. Threads share the
/// table.
#[derive(Debug)]
struct AskedEarly(AtomicU32);

impl AskedEarly {
    const NOTHING: u32 = u32::MAX;

    const fn new() -> Self {
        Self(AtomicU32::new(Self::NOTHING))
    }

    fn note(&self, id: TypeId) {
        self.0.store(id.0, Ordering::Relaxed);
    }

    fn take(&self) -> Option<TypeId> {
        let id = self.0.swap(Self::NOTHING, Ordering::Relaxed);
        (id != Self::NOTHING).then_some(TypeId(id))
    }
}

impl Clone for AskedEarly {
    fn clone(&self) -> Self {
        Self(AtomicU32::new(self.0.load(Ordering::Relaxed)))
    }
}

impl TypeTable {
    pub fn new(word: Word) -> Self {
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
            word,
            layouts: vec![Layout::LEAF; kinds.len()],
            active: Vec::new(),
            endless: Vec::new(),
            frames: HashMap::default(),
            asked_early: AskedEarly::new(),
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

    /// The size of a thin pointer.
    pub fn word(&self) -> Word {
        self.word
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
        dt.assocs.sort_by(|a, b| a.0.cmp(&b.0));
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

    /// Whether the type is an integer of two words.
    pub fn is_int128(&self, id: TypeId) -> bool {
        matches!(self.int_kind(id), Some(IntKind::I128 | IntKind::U128))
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
            TypeKind::Enum(e) if e.variants.len() == 1 => e.variants[0].fields[index].offset,
            _ => unreachable!("only structs, tuples, and enums with one variant have such fields"),
        }
    }

    /// The largest alignment of the fields of a struct with `#[repr(packed)]`.
    pub fn packed_align(&self, id: TypeId) -> Option<u64> {
        let packed = match self.get(id) {
            TypeKind::Struct(s) => s.repr.packed,
            TypeKind::Union(u) => u.repr.packed,
            _ => None,
        };
        packed.map(|align| u64::from(align.max(1)))
    }

    pub fn size_of(&self, id: TypeId) -> u64 {
        match self.laid_out(id) {
            TypeKind::Unit | TypeKind::Never => 0,
            TypeKind::Bool => 1,
            TypeKind::Char => 4,
            TypeKind::Int(k) => k.fixed(self.word).bytes(),
            TypeKind::Float(k) => k.bytes(),
            TypeKind::Str | TypeKind::Slice(_) | TypeKind::DynTrait(_) => 0,
            TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => {
                let words = if self.is_unsized(*inner) { 2 } else { 1 };
                words * self.word.bytes()
            }
            TypeKind::Array { elem, len } => self.size_of(*elem).saturating_mul(*len),
            TypeKind::Tuple(t) => t.size,
            TypeKind::Struct(s) => s.size,
            TypeKind::Union(u) => u.size,
            TypeKind::Enum(e) => e.size,
            TypeKind::FnPtr(_) => self.word.bytes(),
        }
    }

    pub fn align_of(&self, id: TypeId) -> u64 {
        match self.laid_out(id) {
            TypeKind::Unit | TypeKind::Never | TypeKind::Bool => 1,
            TypeKind::Char => 4,
            TypeKind::Int(k) => k.fixed(self.word).bytes(),
            TypeKind::Float(k) => k.bytes(),
            TypeKind::Str | TypeKind::DynTrait(_) => 1,
            TypeKind::Slice(e) => self.align_of(*e),
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_) => self.word.bytes(),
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
            TypeKind::Enum(e) => e.scalar().is_none() && !self.is_zero_sized(id),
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

    /// The integer type with the same numbers as the type, if that is one.
    pub fn fixed_int(&self, id: TypeId) -> Option<FixedInt> {
        self.int_kind(id).map(|kind| kind.fixed(self.word))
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
        matches!(self.get(id), TypeKind::Enum(e) if !e.has_fields)
    }

    /// The name of the type. What follows after the first part of a long one is `_`.
    pub fn type_name(&self, id: TypeId) -> String {
        let mut name = String::new();
        self.write_name(id, &mut name);
        name
    }

    fn write_name(&self, id: TypeId, out: &mut String) {
        if out.len() > MAX_NAME {
            return out.push('_');
        }
        let mut around = |start: &str, inner: TypeId, end: &str| {
            out.push_str(start);
            self.write_name(inner, out);
            out.push_str(end);
        };
        match self.get(id) {
            TypeKind::Unit => out.push_str("()"),
            TypeKind::Never => out.push('!'),
            TypeKind::Bool => out.push_str("bool"),
            TypeKind::Char => out.push_str("char"),
            TypeKind::Int(k) => out.push_str(k.name()),
            TypeKind::Float(k) => out.push_str(k.name()),
            TypeKind::Str => out.push_str("str"),
            TypeKind::Slice(e) => around("[", *e, "]"),
            TypeKind::Array { elem, len } => around("[", *elem, &format!("; {len}]")),
            TypeKind::Ptr { mutable, inner } => {
                around(if *mutable { "*mut " } else { "*const " }, *inner, "");
            }
            TypeKind::Ref { mutable, inner } => {
                around(if *mutable { "&mut " } else { "&" }, *inner, "");
            }
            TypeKind::Tuple(t) => {
                out.push('(');
                self.write_names(&t.elems, out);
                out.push_str(if t.elems.len() == 1 { ",)" } else { ")" });
            }
            TypeKind::Struct(st) => out.push_str(&st.name),
            TypeKind::Union(u) => out.push_str(&u.name),
            TypeKind::Enum(e) => out.push_str(&e.name),
            TypeKind::FnPtr(fp) => {
                let start = out.len();
                self.write_names(&fp.params, out);
                let end = out.len();
                let ret = (fp.ret != TY_UNIT).then(|| {
                    self.write_name(fp.ret, out);
                    out.split_off(end)
                });
                let params = out.split_off(start);
                out.push_str(&fp.call.show(params, ret));
            }
            TypeKind::DynTrait(dt) => {
                let autos = dt.autos.iter().map(|(_, name)| name.as_str());
                let all: Vec<&str> = dt.principal.name().into_iter().chain(autos).collect();
                out.push_str("dyn ");
                out.push_str(&all.join(" + "));
            }
        }
    }

    fn write_names(&self, list: &[TypeId], out: &mut String) {
        for (i, &ty) in list.iter().enumerate() {
            out.push_str(if i > 0 { ", " } else { "" });
            self.write_name(ty, out);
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
