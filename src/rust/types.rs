//! Concrete Rust type table and target-aware layout computation.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use hashbrown::HashMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Repr {
    pub is_c: bool,
    pub is_transparent: bool,
    pub packed: Option<u32>,
    pub align: Option<u32>,
    pub int_tag: Option<IntKind>,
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

#[derive(Debug, Clone)]
pub struct StructType {
    pub name: String,
    pub is_tuple: bool,
    pub repr: Repr,
    pub fields: Vec<StructFieldInfo>,
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone)]
pub struct UnionType {
    pub name: String,
    pub repr: Repr,
    pub fields: Vec<StructFieldInfo>,
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone)]
pub struct EnumVariantInfo {
    pub name: String,
    pub discriminant: i128,
    pub is_tuple: bool,
    pub fields: Vec<StructFieldInfo>, // offsets are relative to the variant payload start
    pub payload_size: u64,
    pub payload_align: u64,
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
    pub variants: Vec<EnumVariantInfo>,
    pub size: u64,
    pub align: u64,
    /// When `Some(niche)`, this 2-variant Rust enum uses niche optimization:
    /// `none_idx` is represented by writing `niche_val` at `niche_offset` (type `niche_ty`),
    /// and `some_idx` stores its single non-ZST field directly at offset 0 (no separate tag).
    pub niche: Option<EnumNiche>,
    /// True only while this enum is an unresolved forward-declaration stub
    /// (variants not populated yet); never treated as uninhabited while true.
    pub is_stub: bool,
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
    pub is_c_abi: bool,
    pub is_variadic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DynTraitType {
    pub trait_id: usize,
    pub name: String,
    pub type_args: Vec<TypeId>,
    pub assoc_bindings: Vec<(String, TypeId)>,
    pub fn_sig: Option<(Vec<TypeId>, TypeId)>,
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
    pin_last_types: alloc::collections::BTreeSet<TypeId>,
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
            kinds,
            unary_cache,
            array_cache: HashMap::new(),
            tuple_cache: HashMap::new(),
            fn_ptr_cache: HashMap::new(),
            dyn_trait_cache: HashMap::new(),
            pin_last_types: alloc::collections::BTreeSet::new(),
        }
    }

    pub fn mark_pin_last(&mut self, id: TypeId) {
        self.pin_last_types.insert(id);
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

    pub fn get_mut(&mut self, id: TypeId) -> &mut TypeKind {
        &mut self.kinds[id.0 as usize]
    }

    pub fn push(&mut self, kind: TypeKind) -> TypeId {
        let id = TypeId(self.kinds.len() as u32);
        self.kinds.push(kind);
        self.unary_cache.push(UnaryInternCache::default());
        id
    }

    pub fn int_type(&self, k: IntKind) -> TypeId {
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
        let id = self.push(TypeKind::Ptr { mutable, inner });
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
        let id = self.push(TypeKind::Ref { mutable, inner });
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
        let id = self.push(TypeKind::Slice(elem));
        self.unary_cache[idx].slice = Some(id);
        id
    }

    pub fn intern_array(&mut self, elem: TypeId, len: u64) -> TypeId {
        if let Some(&id) = self.array_cache.get(&(elem, len)) {
            return id;
        }
        let id = self.push(TypeKind::Array { elem, len });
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
        let mut offsets = Vec::with_capacity(elems.len());
        let mut off = 0u64;
        let mut max_align = 1u64;
        for &et in &elems {
            let ea = self.align_of(et).max(1);
            let es = self.size_of(et);
            off = align_up(off, ea);
            offsets.push(off);
            off = off.saturating_add(es);
            max_align = max_align.max(ea);
        }
        let size = align_up(off, max_align);
        let id = self.push(TypeKind::Tuple(TupleType {
            elems: elems.clone(),
            offsets,
            size,
            align: max_align,
        }));
        self.tuple_cache.insert(elems, id);
        id
    }

    pub fn recompute_all_aggregate_layouts(&mut self) -> bool {
        self.recompute_aggregate_layouts_from(0)
    }

    pub fn recompute_aggregate_layouts_from(&mut self, start: usize) -> bool {
        let mut changed = false;
        for i in start..self.kinds.len() {
            match self.kinds[i].clone() {
                TypeKind::Tuple(t) => {
                    let mut offsets = Vec::with_capacity(t.elems.len());
                    let mut off = 0u64;
                    let mut max_align = 1u64;
                    for &et in &t.elems {
                        let ea = self.align_of(et).max(1);
                        let es = self.size_of(et);
                        off = align_up(off, ea);
                        offsets.push(off);
                        off = off.saturating_add(es);
                        max_align = max_align.max(ea);
                    }
                    let size = align_up(off, max_align);
                    if let TypeKind::Tuple(tm) = &mut self.kinds[i]
                        && (tm.size != size || tm.align != max_align || tm.offsets != offsets)
                    {
                        tm.offsets = offsets;
                        tm.size = size;
                        tm.align = max_align;
                        changed = true;
                    }
                }
                TypeKind::Struct(st) if !st.fields.is_empty() => {
                    let flist: Vec<(String, TypeId)> =
                        st.fields.iter().map(|f| (f.name.clone(), f.ty)).collect();
                    let pin_last = self.pin_last_types.contains(&TypeId(i as u32));
                    let (fields, size, align) =
                        self.layout_fields_with_tail_pin(&flist, st.repr, pin_last);
                    let off_diff = st
                        .fields
                        .iter()
                        .zip(fields.iter())
                        .any(|(a, b)| a.offset != b.offset);
                    if let TypeKind::Struct(sm) = &mut self.kinds[i]
                        && (sm.size != size || sm.align != align || off_diff)
                    {
                        let sm = alloc::rc::Rc::make_mut(sm);
                        sm.fields = fields;
                        sm.size = size;
                        sm.align = align;
                        changed = true;
                    }
                }
                TypeKind::Union(ut) if !ut.fields.is_empty() => {
                    let flist: Vec<(String, TypeId)> =
                        ut.fields.iter().map(|f| (f.name.clone(), f.ty)).collect();
                    let (fields, size, align) = self.layout_union(&flist, ut.repr);
                    if let TypeKind::Union(um) = &mut self.kinds[i]
                        && (um.size != size || um.align != align)
                    {
                        um.fields = fields;
                        um.size = size;
                        um.align = align;
                        changed = true;
                    }
                }
                TypeKind::Enum(et) if et.has_payload && !et.variants.is_empty() => {
                    let (payload_offset, variants, size, align, niche, tagless_zst) =
                        self.layout_enum_variants(et.repr, et.tag_ty, &et.variants);
                    let field_changed = et.variants.iter().zip(variants.iter()).any(|(a, b)| {
                        a.payload_size != b.payload_size
                            || a.payload_align != b.payload_align
                            || a.fields
                                .iter()
                                .zip(b.fields.iter())
                                .any(|(fa, fb)| fa.offset != fb.offset)
                    });
                    if let TypeKind::Enum(em) = &mut self.kinds[i]
                        && (em.size != size
                            || em.align != align
                            || em.payload_offset != payload_offset
                            || em.niche != niche
                            || em.tagless_zst != tagless_zst
                            || field_changed)
                    {
                        let em = alloc::rc::Rc::make_mut(em);
                        em.payload_offset = payload_offset;
                        em.variants = variants;
                        em.size = size;
                        em.align = align;
                        em.niche = niche;
                        em.tagless_zst = tagless_zst;
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        changed
    }

    pub fn intern_fn_ptr(&mut self, fp: FnPtrType) -> TypeId {
        if let Some(&id) = self.fn_ptr_cache.get(&fp) {
            return id;
        }
        let id = self.push(TypeKind::FnPtr(fp.clone()));
        self.fn_ptr_cache.insert(fp, id);
        id
    }

    pub fn intern_dyn_trait(&mut self, mut dt: DynTraitType) -> TypeId {
        dt.assoc_bindings.sort_by(|a, b| a.0.cmp(&b.0));
        if let Some(&id) = self.dyn_trait_cache.get(&dt) {
            return id;
        }
        let id = self.push(TypeKind::DynTrait(dt.clone()));
        self.dyn_trait_cache.insert(dt, id);
        id
    }

    #[inline]
    pub fn is_unsized(&self, mut id: TypeId) -> bool {
        for _ in 0..17 {
            match self.get(id) {
                TypeKind::Str | TypeKind::Slice(_) | TypeKind::DynTrait(_) => return true,
                TypeKind::Struct(st) => match st.fields.last() {
                    Some(f) => id = f.ty,
                    None => return false,
                },
                _ => return false,
            }
        }
        false
    }

    #[inline]
    pub fn unsized_tail_is_dyn(&self, mut id: TypeId) -> bool {
        for _ in 0..17 {
            match self.get(id) {
                TypeKind::DynTrait(_) => return true,
                TypeKind::Struct(st) => match st.fields.last() {
                    Some(f) => id = f.ty,
                    None => return false,
                },
                _ => return false,
            }
        }
        false
    }

    /// Unwrap `#[repr(transparent)]` single-non-ZST-field wrappers (structs and
    /// 1-variant enums) to their underlying ABI type.
    pub fn unwrap_transparent_abi(&self, mut id: TypeId) -> TypeId {
        for _ in 0..16 {
            match self.get(id) {
                TypeKind::Struct(st) if st.repr.is_transparent => {
                    let mut non_zst = st.fields.iter().filter(|f| !self.is_zero_sized(f.ty));
                    if let Some(f) = non_zst.next()
                        && non_zst.next().is_none()
                        && f.offset == 0
                    {
                        id = f.ty;
                        continue;
                    }
                    break;
                }
                TypeKind::Enum(et)
                    if et.repr.is_transparent
                        && et.variants.len() == 1
                        && et.payload_offset == 0 =>
                {
                    let mut non_zst = et.variants[0]
                        .fields
                        .iter()
                        .filter(|f| !self.is_zero_sized(f.ty));
                    if let Some(f) = non_zst.next()
                        && non_zst.next().is_none()
                        && f.offset == 0
                    {
                        id = f.ty;
                        continue;
                    }
                    break;
                }
                _ => break,
            }
        }
        id
    }

    /// Unwrap a chain of single-field offset-0 transparent wrapper structs
    /// (e.g. `NoDrop<ManuallyDrop<T>>`) down to the leaf type `T`.
    pub fn peel_single_field_wrappers(&self, mut id: TypeId) -> TypeId {
        for _ in 0..8 {
            if let TypeKind::Struct(st) = self.get(id)
                && st.fields.len() == 1
                && st.fields[0].offset == 0
            {
                id = st.fields[0].ty;
            } else {
                break;
            }
        }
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

    /// For a slice/`str` DST or a custom DST struct ending in `[T]`/`str`,
    /// returns `(tail_offset_bytes, elem_ty, container_align)`.
    pub fn dst_slice_tail_layout(&self, mut id: TypeId) -> Option<(u64, TypeId, u64)> {
        let mut prefix_off: u64 = 0;
        let outer_align = self.align_of(id).max(1);
        for _ in 0..17 {
            match self.get(id) {
                TypeKind::Slice(elem) => return Some((prefix_off, *elem, outer_align)),
                TypeKind::Str => return Some((prefix_off, TY_U8, outer_align)),
                TypeKind::Struct(st) => {
                    let last = st.fields.last()?;
                    prefix_off = prefix_off.saturating_add(last.offset);
                    id = last.ty;
                }
                _ => return None,
            }
        }
        None
    }

    /// For a `dyn Trait` or a custom DST struct ending in `dyn Trait`,
    /// returns `(prefix_size_bytes, prefix_align, packed_cap)`.
    pub fn dst_dyn_tail_layout(&self, mut id: TypeId) -> Option<(u64, u64, Option<u64>)> {
        let mut prefix_size: u64 = 0;
        let mut prefix_align: u64 = 1;
        let mut packed_cap: Option<u64> = None;
        for _ in 0..17 {
            match self.get(id) {
                TypeKind::DynTrait(_) => return Some((prefix_size, prefix_align, packed_cap)),
                TypeKind::Struct(st) => {
                    let last = st.fields.last()?;
                    prefix_size = prefix_size.saturating_add(last.offset);
                    prefix_align = prefix_align.max(st.align.max(1));
                    if let Some(p) = st.repr.packed {
                        let p = u64::from(p.max(1));
                        packed_cap = Some(packed_cap.map_or(p, |prev| prev.min(p)));
                    }
                    id = last.ty;
                }
                _ => return None,
            }
        }
        None
    }

    pub fn size_of(&self, id: TypeId) -> u64 {
        match self.get(id) {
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
        match self.get(id) {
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

    pub fn find_type_niche(&self, id: TypeId) -> Option<(u64, TypeId, i128)> {
        self.find_type_niche_depth(id, 0)
    }

    fn find_type_niche_depth(&self, id: TypeId, depth: usize) -> Option<(u64, TypeId, i128)> {
        if depth > 16 {
            return None;
        }
        match self.get(id) {
            TypeKind::Ref { .. } | TypeKind::FnPtr(_) => Some((0, TY_U64, 0)),
            TypeKind::Bool => Some((0, TY_U8, 2)),
            TypeKind::Char => Some((0, TY_U32, 0x11_0000)),
            TypeKind::Struct(s) => {
                if s.repr.packed.is_some() {
                    return None;
                }
                let base = struct_base_name(&s.name);
                if matches!(
                    base,
                    "MaybeUninit" | "UnsafeCell" | "SyncUnsafeCell" | "Cell"
                ) {
                    return None;
                }
                let mut non_zst_iter = s.fields.iter().filter(|f| !self.is_zero_sized(f.ty));
                let first = non_zst_iter.next()?;
                let single_at_zero = non_zst_iter.next().is_none() && first.offset == 0;
                if single_at_zero {
                    match base {
                        "NonNull" if first.name == "pointer" => {
                            if matches!(self.get(first.ty), TypeKind::Ptr { .. }) {
                                return Some((0, TY_U64, 0));
                            }
                        }
                        "Box" if first.name == "__ptr" => {
                            if matches!(self.get(first.ty), TypeKind::Ptr { .. }) {
                                return Some((0, TY_U64, 0));
                            }
                        }
                        "Arc" if first.name == "__arc_ptr" => {
                            if matches!(self.get(first.ty), TypeKind::Ptr { .. }) {
                                return Some((0, TY_U64, 0));
                            }
                        }
                        "Rc" if first.name == "__rc_ptr" => {
                            if matches!(self.get(first.ty), TypeKind::Ptr { .. }) {
                                return Some((0, TY_U64, 0));
                            }
                        }
                        "NonZeroU8" | "NonZeroI8" | "NonZeroU16" | "NonZeroI16" | "NonZeroU32"
                        | "NonZeroI32" | "NonZeroU64" | "NonZeroI64" | "NonZeroU128"
                        | "NonZeroI128" | "NonZeroUsize" | "NonZeroIsize" | "NonZero"
                            if s.repr.is_transparent =>
                        {
                            if matches!(self.get(first.ty), TypeKind::Int(_)) {
                                return Some((0, first.ty, 0));
                            }
                        }
                        "OwnedFd" | "BorrowedFd"
                            if s.repr.is_transparent
                                && first.name == "fd"
                                && first.ty == TY_I32 =>
                        {
                            return Some((0, TY_I32, -1));
                        }
                        _ => {}
                    }
                }
                for f in &s.fields {
                    if self.is_zero_sized(f.ty) {
                        continue;
                    }
                    if let Some((noff, nty, nval)) = self.find_type_niche_depth(f.ty, depth + 1) {
                        return Some((f.offset.saturating_add(noff), nty, nval));
                    }
                }
                None
            }
            TypeKind::Tuple(t) => {
                for (&elem, &off) in t.elems.iter().zip(t.offsets.iter()) {
                    if self.is_zero_sized(elem) {
                        continue;
                    }
                    if let Some((noff, nty, nval)) = self.find_type_niche_depth(elem, depth + 1) {
                        return Some((off.saturating_add(noff), nty, nval));
                    }
                }
                None
            }
            TypeKind::Enum(e)
                if !e.variants.is_empty()
                    && !e.repr.is_c
                    && e.tag_ty != TY_UNIT
                    && (!e.has_payload || (e.niche.is_none() && e.payload_offset == 0)) =>
            {
                let (lo, hi) = match self.int_kind(e.tag_ty) {
                    Some(IntKind::U8) => (0i128, i128::from(u8::MAX)),
                    Some(IntKind::I8) => (i128::from(i8::MIN), i128::from(i8::MAX)),
                    Some(IntKind::U16) => (0i128, i128::from(u16::MAX)),
                    Some(IntKind::I16) => (i128::from(i16::MIN), i128::from(i16::MAX)),
                    Some(IntKind::U32) => (0i128, i128::from(u32::MAX)),
                    Some(IntKind::I32) => (i128::from(i32::MIN), i128::from(i32::MAX)),
                    Some(IntKind::U64 | IntKind::Usize) => (0i128, i128::from(u64::MAX)),
                    Some(IntKind::I64 | IntKind::Isize) => {
                        (i128::from(i64::MIN), i128::from(i64::MAX))
                    }
                    _ => return None,
                };
                if !e.variants.iter().any(|v| v.discriminant == 0) {
                    return Some((0, e.tag_ty, 0));
                }
                let max_d = e.variants.iter().map(|v| v.discriminant).max().unwrap_or(0);
                if max_d < hi {
                    return Some((0, e.tag_ty, max_d + 1));
                }
                let min_d = e.variants.iter().map(|v| v.discriminant).min().unwrap_or(0);
                if min_d > lo {
                    return Some((0, e.tag_ty, min_d - 1));
                }
                None
            }
            TypeKind::Enum(e)
                if e.repr.is_transparent && e.variants.len() == 1 && e.payload_offset == 0 =>
            {
                let mut non_zst = e.variants[0]
                    .fields
                    .iter()
                    .filter(|f| !self.is_zero_sized(f.ty));
                let first = non_zst.next()?;
                if non_zst.next().is_some() || first.offset != 0 {
                    return None;
                }
                self.find_type_niche_depth(first.ty, depth + 1)
            }
            _ => None,
        }
    }

    #[allow(clippy::type_complexity)]
    fn detect_enum_niche_layout(
        &self,
        variants: &[EnumVariantInfo],
    ) -> Option<(EnumNiche, Vec<EnumVariantInfo>, u64, u64)> {
        if variants.len() != 2 {
            return None;
        }
        let try_pair = |some_idx: usize, none_idx: usize| {
            let some_flist: Vec<(String, TypeId)> = variants[some_idx]
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.ty))
                .collect();
            let (some_fields, some_size, some_align) =
                self.layout_fields(&some_flist, Repr::default());
            if some_size == 0 {
                return None;
            }
            let none_flist: Vec<(String, TypeId)> = variants[none_idx]
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.ty))
                .collect();
            let (mut none_fields, none_size, none_align) =
                self.layout_fields(&none_flist, Repr::default());
            if none_size > 0 && none_align > some_align {
                return None;
            }
            let mut chosen: Option<(u64, TypeId, i128, u64)> = None;
            for f in &some_fields {
                if self.is_zero_sized(f.ty) {
                    continue;
                }
                let Some((noff, nty, nval)) = self.find_type_niche(f.ty) else {
                    continue;
                };
                let abs_off = f.offset.saturating_add(noff);
                let nsz = self.size_of(nty);
                if none_size == 0 {
                    chosen = Some((abs_off, nty, nval, 0));
                    break;
                }
                if none_size <= abs_off {
                    chosen = Some((abs_off, nty, nval, 0));
                    break;
                }
                let after = align_up(abs_off.saturating_add(nsz), none_align);
                if after.saturating_add(none_size) <= some_size {
                    chosen = Some((abs_off, nty, nval, after));
                    break;
                }
            }
            let (niche_offset, niche_ty, niche_val, none_base) = chosen?;
            if none_base > 0 {
                for f in &mut none_fields {
                    f.offset = f.offset.saturating_add(none_base);
                }
            }
            let mut some_non_zst = some_fields.iter().filter(|f| !self.is_zero_sized(f.ty));
            let single_payload_ty = match (some_non_zst.next(), some_non_zst.next()) {
                (Some(f), None) if none_size == 0 && f.offset == 0 => f.ty,
                _ => TY_UNIT,
            };
            let niche = EnumNiche {
                some_idx,
                none_idx,
                payload_ty: single_payload_ty,
                niche_offset,
                niche_ty,
                niche_val,
            };
            let mut out_vars = Vec::with_capacity(2);
            for (vi, v) in variants.iter().enumerate() {
                if vi == some_idx {
                    out_vars.push(EnumVariantInfo {
                        name: v.name.clone(),
                        discriminant: v.discriminant,
                        is_tuple: v.is_tuple,
                        fields: some_fields.clone(),
                        payload_size: some_size,
                        payload_align: some_align,
                    });
                } else {
                    out_vars.push(EnumVariantInfo {
                        name: v.name.clone(),
                        discriminant: v.discriminant,
                        is_tuple: v.is_tuple,
                        fields: none_fields.clone(),
                        payload_size: none_size,
                        payload_align: none_align,
                    });
                }
            }
            let max_al = some_align.max(none_align).max(1);
            Some((niche, out_vars, some_size, max_al))
        };
        try_pair(0, 1).or_else(|| try_pair(1, 0))
    }

    pub fn is_uninhabited(&self, id: TypeId) -> bool {
        self.is_uninhabited_depth(id, 0)
    }

    fn is_uninhabited_depth(&self, id: TypeId, depth: usize) -> bool {
        if depth > 16 {
            return false;
        }
        match self.get(id) {
            TypeKind::Never => true,
            TypeKind::Enum(e) => {
                !e.is_stub
                    && (e.variants.is_empty()
                        || e.variants.iter().all(|v| {
                            v.fields
                                .iter()
                                .any(|f| self.is_uninhabited_depth(f.ty, depth + 1))
                        }))
            }
            TypeKind::Struct(s) => s
                .fields
                .iter()
                .any(|f| self.is_uninhabited_depth(f.ty, depth + 1)),
            TypeKind::Tuple(t) => t
                .elems
                .iter()
                .any(|&e| self.is_uninhabited_depth(e, depth + 1)),
            TypeKind::Array { elem, len } => {
                *len > 0 && self.is_uninhabited_depth(*elem, depth + 1)
            }
            _ => false,
        }
    }

    /// Compute payload offsets, variant layouts, total size, alignment, niche,
    /// and tagless-ZST flag for a payload-carrying enum.
    pub fn layout_enum_variants(
        &self,
        repr: Repr,
        tag_ty: TypeId,
        variants_in: &[EnumVariantInfo],
    ) -> (u64, Vec<EnumVariantInfo>, u64, u64, Option<EnumNiche>, bool) {
        if repr.is_transparent && variants_in.len() == 1 {
            let v = &variants_in[0];
            let flist: Vec<(String, TypeId)> =
                v.fields.iter().map(|f| (f.name.clone(), f.ty)).collect();
            let (fields, psize, palign) = self.layout_fields(&flist, repr);
            let al = palign.max(u64::from(repr.align.unwrap_or(1)));
            let size = align_up(psize, al);
            let variants = vec![EnumVariantInfo {
                name: v.name.clone(),
                discriminant: v.discriminant,
                is_tuple: v.is_tuple,
                fields,
                payload_size: psize,
                payload_align: palign,
            }];
            return (0, variants, size, al, None, false);
        }

        let tag_size = self.size_of(tag_ty);
        let tag_align = self.align_of(tag_ty).max(1);
        let compact_rust =
            !repr.is_c && !repr.is_transparent && repr.packed.is_none() && repr.int_tag.is_none();
        let repr_int_only = !repr.is_c && !repr.is_transparent && repr.int_tag.is_some();

        if compact_rust && variants_in.len() >= 2 {
            let mut inhabited_idx: Option<usize> = None;
            let mut inhabited_count = 0usize;
            for (vi, v) in variants_in.iter().enumerate() {
                if !v.fields.iter().any(|f| self.is_uninhabited(f.ty)) {
                    inhabited_idx = Some(vi);
                    inhabited_count += 1;
                }
            }
            if inhabited_count == 0
                || (inhabited_count == 1
                    && variants_in[inhabited_idx.unwrap()]
                        .fields
                        .iter()
                        .all(|f| self.is_zero_sized(f.ty)))
            {
                let mut variants = Vec::with_capacity(variants_in.len());
                let mut max_al = u64::from(repr.align.unwrap_or(1)).max(1);
                for v in variants_in {
                    let flist: Vec<(String, TypeId)> =
                        v.fields.iter().map(|f| (f.name.clone(), f.ty)).collect();
                    let (fields, psize, palign) = self.layout_fields(&flist, Repr::default());
                    if !v.fields.iter().any(|f| self.is_uninhabited(f.ty)) {
                        max_al = max_al.max(palign);
                    }
                    variants.push(EnumVariantInfo {
                        name: v.name.clone(),
                        discriminant: v.discriminant,
                        is_tuple: v.is_tuple,
                        fields,
                        payload_size: psize,
                        payload_align: palign,
                    });
                }
                return (0, variants, 0, max_al, None, true);
            }
        }

        if compact_rust
            && let Some((niche, variants, psize_some, max_al)) =
                self.detect_enum_niche_layout(variants_in)
        {
            let al = max_al.max(u64::from(repr.align.unwrap_or(1)));
            let size = align_up(psize_some, al);
            return (0, variants, size, al, Some(niche), false);
        }

        let inline_tag = compact_rust || repr_int_only;
        let mut variants = Vec::with_capacity(variants_in.len());
        let mut max_p_size = if inline_tag { tag_size } else { 0u64 };
        let mut max_p_align = 1u64;
        for v in variants_in {
            let flist: Vec<(String, TypeId)> =
                v.fields.iter().map(|f| (f.name.clone(), f.ty)).collect();
            let (fields, psize, palign) = if compact_rust {
                self.layout_fields_after_prefix(&flist, tag_size)
            } else if repr_int_only {
                self.layout_fields_c_after_prefix(&flist, tag_size, repr.packed)
            } else {
                let c_repr = Repr {
                    is_c: true,
                    packed: repr.packed,
                    ..Repr::default()
                };
                self.layout_fields(&flist, c_repr)
            };
            max_p_size = max_p_size.max(psize);
            max_p_align = max_p_align.max(palign);
            variants.push(EnumVariantInfo {
                name: v.name.clone(),
                discriminant: v.discriminant,
                is_tuple: v.is_tuple,
                fields,
                payload_size: psize,
                payload_align: palign,
            });
        }
        let al = tag_align
            .max(max_p_align)
            .max(u64::from(repr.align.unwrap_or(1)));
        let (poff, size) = if inline_tag {
            (0, align_up(max_p_size, al))
        } else {
            let poff = align_up(tag_size, max_p_align);
            (poff, align_up(poff.saturating_add(max_p_size), al))
        };
        (poff, variants, size, al, None, false)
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
                let mut s = String::from("fn(");
                for (i, &p) in fp.params.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&self.type_name(p));
                }
                s.push_str(") -> ");
                s.push_str(&self.type_name(fp.ret));
                s
            }
            TypeKind::DynTrait(dt) => format!("dyn {}", dt.name),
        }
    }

    /// Compute field offsets, total size, and alignment for a struct.
    pub fn layout_fields(
        &self,
        fields: &[(String, TypeId)],
        repr: Repr,
    ) -> (Vec<StructFieldInfo>, u64, u64) {
        self.layout_fields_with_tail_pin(fields, repr, false)
    }

    /// Compute field offsets, optionally pinning the last field in place so
    /// generic structs with `?Sized` tail fields (e.g. `GuestMemoryInner<T: ?Sized>`)
    /// share identical prefix field offsets across sized and unsized instantiations.
    pub fn layout_fields_with_tail_pin(
        &self,
        fields: &[(String, TypeId)],
        repr: Repr,
        pin_last: bool,
    ) -> (Vec<StructFieldInfo>, u64, u64) {
        let mut out: Vec<StructFieldInfo> = fields
            .iter()
            .map(|(name, ty)| StructFieldInfo {
                name: name.clone(),
                ty: *ty,
                offset: 0,
            })
            .collect();
        let has_unsized_tail =
            pin_last || fields.last().is_some_and(|(_, ty)| self.is_unsized(*ty));
        let can_reorder = !repr.is_c
            && !repr.is_transparent
            && repr.packed != Some(1)
            && repr.int_tag.is_none()
            && fields.len() > 1;
        let mut order: Vec<usize> = (0..fields.len()).collect();
        if can_reorder {
            let sort_len = if has_unsized_tail {
                fields.len() - 1
            } else {
                fields.len()
            };
            let pack_cap = repr.packed.map(|p| u64::from(p.max(1)));
            order[..sort_len].sort_by(|&a, &b| {
                let mut aa = self.align_of(fields[a].1).max(1);
                let mut ab = self.align_of(fields[b].1).max(1);
                if let Some(cap) = pack_cap {
                    aa = aa.min(cap);
                    ab = ab.min(cap);
                }
                ab.cmp(&aa)
            });
        }
        let mut off = 0u64;
        let mut max_align = 1u64;
        for idx in order {
            let ty = fields[idx].1;
            let mut fa = self.align_of(ty).max(1);
            if let Some(p) = repr.packed {
                fa = fa.min(u64::from(p.max(1)));
            }
            let fs = self.size_of(ty);
            off = align_up(off, fa);
            out[idx].offset = off;
            off = off.saturating_add(fs);
            max_align = max_align.max(fa);
        }
        if let Some(a) = repr.align {
            max_align = max_align.max(u64::from(a.max(1)));
        }
        let size = align_up(off, max_align);
        (out, size, max_align)
    }

    /// Lay out a default-repr enum variant's fields directly after the tag
    /// (`[0..prefix_size)`), packing smaller-aligned fields into the alignment
    /// gap before larger-aligned fields to match Rust's compact enum layout.
    pub fn layout_fields_after_prefix(
        &self,
        fields: &[(String, TypeId)],
        prefix_size: u64,
    ) -> (Vec<StructFieldInfo>, u64, u64) {
        let mut out: Vec<StructFieldInfo> = fields
            .iter()
            .map(|(name, ty)| StructFieldInfo {
                name: name.clone(),
                ty: *ty,
                offset: 0,
            })
            .collect();
        let mut remaining: Vec<usize> = (0..fields.len()).collect();
        let mut off = prefix_size;
        let mut max_align = 1u64;
        while !remaining.is_empty() {
            // Prefer the largest-aligned field that fits at `off` without padding;
            // otherwise pick the smallest-aligned remaining field to fill the gap.
            let pick_pos = remaining
                .iter()
                .enumerate()
                .filter(|&(_, &idx)| {
                    let fa = self.align_of(fields[idx].1).max(1);
                    off.is_multiple_of(fa)
                })
                .max_by_key(|&(pos, &idx)| {
                    let fa = self.align_of(fields[idx].1).max(1);
                    let fs = self.size_of(fields[idx].1);
                    (fa, fs, usize::MAX - pos)
                })
                .map(|(pos, _)| pos)
                .unwrap_or_else(|| {
                    remaining
                        .iter()
                        .enumerate()
                        .min_by_key(|&(pos, &idx)| {
                            let fa = self.align_of(fields[idx].1).max(1);
                            let fs = self.size_of(fields[idx].1);
                            (fa, fs, pos)
                        })
                        .map_or(0, |(pos, _)| pos)
                });
            let idx = remaining.remove(pick_pos);
            let ty = fields[idx].1;
            let fa = self.align_of(ty).max(1);
            let fs = self.size_of(ty);
            off = align_up(off, fa);
            out[idx].offset = off;
            off = off.saturating_add(fs);
            max_align = max_align.max(fa);
        }
        (out, off, max_align)
    }

    /// Lay out a `#[repr(Int)]` (RFC 2195) enum variant's fields in C declaration order
    /// directly after the tag (`[0..prefix_size)`).
    pub fn layout_fields_c_after_prefix(
        &self,
        fields: &[(String, TypeId)],
        prefix_size: u64,
        packed: Option<u32>,
    ) -> (Vec<StructFieldInfo>, u64, u64) {
        let mut out = Vec::with_capacity(fields.len());
        let mut off = prefix_size;
        let mut max_align = 1u64;
        for (name, ty) in fields {
            let mut fa = self.align_of(*ty).max(1);
            if let Some(p) = packed {
                fa = fa.min(u64::from(p.max(1)));
            }
            let fs = self.size_of(*ty);
            off = align_up(off, fa);
            out.push(StructFieldInfo {
                name: name.clone(),
                ty: *ty,
                offset: off,
            });
            off = off.saturating_add(fs);
            max_align = max_align.max(fa);
        }
        (out, off, max_align)
    }

    /// Compute layout for a union (all fields at offset 0).
    pub fn layout_union(
        &self,
        fields: &[(String, TypeId)],
        repr: Repr,
    ) -> (Vec<StructFieldInfo>, u64, u64) {
        let mut out = Vec::with_capacity(fields.len());
        let mut max_size = 0u64;
        let mut max_align = 1u64;
        for (name, ty) in fields {
            let mut fa = self.align_of(*ty).max(1);
            if let Some(p) = repr.packed {
                fa = fa.min(u64::from(p.max(1)));
            }
            max_size = max_size.max(self.size_of(*ty));
            max_align = max_align.max(fa);
            out.push(StructFieldInfo {
                name: name.clone(),
                ty: *ty,
                offset: 0,
            });
        }
        if let Some(a) = repr.align {
            max_align = max_align.max(u64::from(a.max(1)));
        }
        let size = align_up(max_size, max_align);
        (out, size, max_align)
    }

    /// Whether a value of `ty` holds an `UnsafeCell` outside of any pointer.
    pub fn has_interior_mutability(&self, ty: TypeId) -> bool {
        let any =
            |fields: &[StructFieldInfo]| fields.iter().any(|f| self.has_interior_mutability(f.ty));
        match self.get(ty) {
            TypeKind::Struct(st) => {
                st.name.split('<').next() == Some("UnsafeCell") || any(&st.fields)
            }
            TypeKind::Union(ut) => any(&ut.fields),
            TypeKind::Enum(et) => et.variants.iter().any(|v| any(&v.fields)),
            TypeKind::Tuple(tt) => tt.elems.iter().any(|&e| self.has_interior_mutability(e)),
            TypeKind::Array { elem, len } => *len > 0 && self.has_interior_mutability(*elem),
            _ => false,
        }
    }
}

pub fn struct_base_name(name: &str) -> &str {
    let no_gen = name.split('<').next().unwrap_or(name);
    no_gen.rsplit("::").next().unwrap_or(no_gen)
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
