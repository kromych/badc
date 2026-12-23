//! Type representation and target-aware layout calculation for C3.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;

/// Index into [`TypeTable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TypeId(pub u32);

impl TypeId {
    pub const VOID: TypeId = TypeId(0);
    pub const BOOL: TypeId = TypeId(1);
    pub const CHAR: TypeId = TypeId(2); // u8
    pub const ICHAR: TypeId = TypeId(3); // i8
    pub const SHORT: TypeId = TypeId(4); // i16
    pub const USHORT: TypeId = TypeId(5); // u16
    pub const INT: TypeId = TypeId(6); // i32
    pub const UINT: TypeId = TypeId(7); // u32
    pub const LONG: TypeId = TypeId(8); // i64 (always 64-bit in C3)
    pub const ULONG: TypeId = TypeId(9); // u64
    pub const INT128: TypeId = TypeId(10);
    pub const UINT128: TypeId = TypeId(11);
    pub const ISZ: TypeId = TypeId(12); // i64 on 64-bit targets
    pub const USZ: TypeId = TypeId(13); // u64 on 64-bit targets
    pub const IPTR: TypeId = TypeId(14);
    pub const UPTR: TypeId = TypeId(15);
    pub const FLOAT: TypeId = TypeId(16); // f32
    pub const DOUBLE: TypeId = TypeId(17); // f64
    pub const FAULT: TypeId = TypeId(18); // u64 fault tag
    pub const TYPEID: TypeId = TypeId(19); // u64 type id
    pub const ANY: TypeId = TypeId(20); // { void*, typeid }
    pub const VOID_PTR: TypeId = TypeId(21); // void*
    pub const CHAR_PTR: TypeId = TypeId(22); // char* (ZString)
    pub const STRING: TypeId = TypeId(23); // char[] (String)
    pub const FLOAT16: TypeId = TypeId(24); // IEEE-754 binary16 (2 bytes)
    pub const BFLOAT: TypeId = TypeId(25); // bfloat16 (2 bytes)
    pub const CT_UNTYPED_LIST: TypeId = TypeId(26);
    pub const CT_MEMBER_REF: TypeId = TypeId(27);
    pub const CT_REFLECT_REF: TypeId = TypeId(28);

    pub fn is_ct_only(self) -> bool {
        matches!(
            self,
            Self::CT_UNTYPED_LIST | Self::CT_MEMBER_REF | Self::CT_REFLECT_REF
        )
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConstVal {
    Int(i128),
    Uint(u128),
    Float(f64),
    Bool(bool),
    String(Vec<u8>),
    Bytes(Vec<u8>),
    Null,
    Fault(u32),
    Typeid(u64),
    List(Vec<ConstVal>),
    GlobalAddr {
        gid: u32,
        offset: i64,
    },
    GlobalSlice {
        gid: u32,
        len: u64,
    },
    /// The value of type `ty` at byte `offset` of the object of constant
    /// global `gid`: the whole object at offset 0, or a member or element.
    GlobalValue {
        gid: u32,
        offset: u64,
        ty: TypeId,
    },
    Fn(u32),
    Member {
        owner_ty: TypeId,
        field_idx: u32,
    },
}

impl ConstVal {
    /// The name of the variant, for internal errors.
    pub fn form_name(&self) -> &'static str {
        match self {
            ConstVal::Int(_) => "Int",
            ConstVal::Uint(_) => "Uint",
            ConstVal::Float(_) => "Float",
            ConstVal::Bool(_) => "Bool",
            ConstVal::String(_) => "String",
            ConstVal::Bytes(_) => "Bytes",
            ConstVal::Null => "Null",
            ConstVal::Fault(_) => "Fault",
            ConstVal::Typeid(_) => "Typeid",
            ConstVal::List(_) => "List",
            ConstVal::GlobalAddr { .. } => "GlobalAddr",
            ConstVal::GlobalSlice { .. } => "GlobalSlice",
            ConstVal::GlobalValue { .. } => "GlobalValue",
            ConstVal::Fn(_) => "Fn",
            ConstVal::Member { .. } => "Member",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FieldLayout {
    pub name: String,
    pub ty: TypeId,
    pub offset: u64,
    pub is_inline: bool,
    pub bitfield: Option<BitFieldInfo>,
}

#[derive(Debug, Clone, Copy)]
pub struct BitFieldInfo {
    pub backing: TypeId,
    pub bit_lo: u32,
    pub bit_width: u32,
    pub is_bigendian: bool,
}

#[derive(Debug, Clone)]
pub struct StructLayout {
    pub name: String,
    pub is_union: bool,
    pub packed: bool,
    pub fields: Vec<FieldLayout>,
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone)]
pub struct EnumVariantLayout {
    pub name: String,
    pub value: i128,
    pub const_value: Option<ConstVal>,
    pub assoc_values: Vec<ConstVal>,
}

#[derive(Debug, Clone)]
pub struct EnumLayout {
    pub name: String,
    pub backing: TypeId,
    pub is_constset: bool,
    pub is_inline_backing: bool,
    pub assoc_fields: Vec<(String, TypeId)>,
    pub variants: Vec<EnumVariantLayout>,
}

#[derive(Debug, Clone)]
pub struct BitstructLayout {
    pub name: String,
    pub backing: TypeId,
    pub is_bigendian: bool,
    pub fields: Vec<(String, TypeId, u32, u32)>, // name, field_ty, bit_lo, bit_width
}

#[derive(Debug, Clone)]
pub struct InterfaceMethodSig {
    pub name: String,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub is_optional: bool,
}

#[derive(Debug, Clone)]
pub struct InterfaceLayout {
    pub name: String,
    pub parents: Vec<TypeId>,
    pub methods: Vec<InterfaceMethodSig>,
}

#[derive(Debug, Clone)]
pub enum TypeKind {
    Void,
    Bool,
    Int {
        bits: u8,
        signed: bool,
    },
    Float {
        bits: u8,
        bfloat: bool,
    },
    Fault,
    Typeid,
    Any,
    Interface(InterfaceLayout),
    Ptr(TypeId),
    Array {
        elem: TypeId,
        len: u64,
    },
    Slice(TypeId),
    Vector {
        elem: TypeId,
        len: u64,
    },
    Struct(StructLayout),
    Enum(EnumLayout),
    Bitstruct(BitstructLayout),
    Distinct {
        name: String,
        inner: TypeId,
        is_inline: bool,
        is_constinit: bool,
    },
    Optional(TypeId),
    FnPtr {
        ret: TypeId,
        params: Vec<TypeId>,
        variadic: bool,
    },
}

#[derive(Debug, Clone)]
pub struct TypeEntry {
    pub kind: TypeKind,
    pub size: u64,
    pub align: u64,
}

/// Arena of resolved C3 types for a compilation.
#[derive(Debug, Clone)]
pub struct TypeTable {
    pub target: Target,
    pub entries: Vec<TypeEntry>,
    ptr_cache: BTreeMap<TypeId, TypeId>,
    slice_cache: BTreeMap<TypeId, TypeId>,
    array_cache: BTreeMap<(TypeId, u64), TypeId>,
    vec_cache: BTreeMap<(TypeId, u64), TypeId>,
    simd_vec_cache: BTreeMap<(TypeId, u64), TypeId>,
    opt_cache: BTreeMap<TypeId, TypeId>,
    fn_ptr_cache: BTreeMap<(TypeId, Vec<TypeId>, bool), TypeId>,
}

impl TypeTable {
    pub fn new(target: Target) -> Self {
        let mut t = Self {
            target,
            entries: Vec::new(),
            ptr_cache: BTreeMap::new(),
            slice_cache: BTreeMap::new(),
            array_cache: BTreeMap::new(),
            vec_cache: BTreeMap::new(),
            simd_vec_cache: BTreeMap::new(),
            opt_cache: BTreeMap::new(),
            fn_ptr_cache: BTreeMap::new(),
        };
        t.push_raw(TypeKind::Void, 0, 1); // 0 VOID
        t.push_raw(TypeKind::Bool, 1, 1); // 1 BOOL
        t.push_raw(
            TypeKind::Int {
                bits: 8,
                signed: false,
            },
            1,
            1,
        ); // 2 CHAR
        t.push_raw(
            TypeKind::Int {
                bits: 8,
                signed: true,
            },
            1,
            1,
        ); // 3 ICHAR
        t.push_raw(
            TypeKind::Int {
                bits: 16,
                signed: true,
            },
            2,
            2,
        ); // 4 SHORT
        t.push_raw(
            TypeKind::Int {
                bits: 16,
                signed: false,
            },
            2,
            2,
        ); // 5 USHORT
        t.push_raw(
            TypeKind::Int {
                bits: 32,
                signed: true,
            },
            4,
            4,
        ); // 6 INT
        t.push_raw(
            TypeKind::Int {
                bits: 32,
                signed: false,
            },
            4,
            4,
        ); // 7 UINT
        t.push_raw(
            TypeKind::Int {
                bits: 64,
                signed: true,
            },
            8,
            8,
        ); // 8 LONG
        t.push_raw(
            TypeKind::Int {
                bits: 64,
                signed: false,
            },
            8,
            8,
        ); // 9 ULONG
        t.push_raw(
            TypeKind::Int {
                bits: 128,
                signed: true,
            },
            16,
            16,
        ); // 10 INT128
        t.push_raw(
            TypeKind::Int {
                bits: 128,
                signed: false,
            },
            16,
            16,
        ); // 11 UINT128
        let ptr_sz = target.ptr_width_bytes() as u64;
        let ptr_bits = (ptr_sz * 8) as u8;
        t.push_raw(
            TypeKind::Int {
                bits: ptr_bits,
                signed: true,
            },
            ptr_sz,
            ptr_sz,
        ); // 12 ISZ
        t.push_raw(
            TypeKind::Int {
                bits: ptr_bits,
                signed: false,
            },
            ptr_sz,
            ptr_sz,
        ); // 13 USZ
        t.push_raw(
            TypeKind::Int {
                bits: ptr_bits,
                signed: true,
            },
            ptr_sz,
            ptr_sz,
        ); // 14 IPTR
        t.push_raw(
            TypeKind::Int {
                bits: ptr_bits,
                signed: false,
            },
            ptr_sz,
            ptr_sz,
        ); // 15 UPTR
        t.push_raw(
            TypeKind::Float {
                bits: 32,
                bfloat: false,
            },
            4,
            4,
        ); // 16 FLOAT
        t.push_raw(
            TypeKind::Float {
                bits: 64,
                bfloat: false,
            },
            8,
            8,
        ); // 17 DOUBLE
        t.push_raw(TypeKind::Fault, ptr_sz, ptr_sz); // 18 FAULT
        t.push_raw(TypeKind::Typeid, ptr_sz, ptr_sz); // 19 TYPEID
        t.push_raw(TypeKind::Any, 2 * ptr_sz, ptr_sz); // 20 ANY
        let vp = t.push_raw(TypeKind::Ptr(TypeId::VOID), ptr_sz, ptr_sz); // 21 VOID_PTR
        t.ptr_cache.insert(TypeId::VOID, vp);
        let cp = t.push_raw(TypeKind::Ptr(TypeId::CHAR), ptr_sz, ptr_sz); // 22 CHAR_PTR
        t.ptr_cache.insert(TypeId::CHAR, cp);
        let st = t.push_raw(TypeKind::Slice(TypeId::CHAR), 2 * ptr_sz, ptr_sz); // 23 STRING
        t.slice_cache.insert(TypeId::CHAR, st);
        let f16 = t.push_raw(
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            },
            2,
            2,
        ); // 24 FLOAT16
        let bf16 = t.push_raw(
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            },
            2,
            2,
        ); // 25 BFLOAT
        let ct_ul = t.push_raw(
            TypeKind::Distinct {
                name: String::from("untypedlist"),
                inner: TypeId::VOID,
                is_inline: false,
                is_constinit: false,
            },
            0,
            1,
        ); // 26 CT_UNTYPED_LIST
        let ct_mr = t.push_raw(
            TypeKind::Distinct {
                name: String::from("member_ref"),
                inner: TypeId::VOID,
                is_inline: false,
                is_constinit: false,
            },
            0,
            1,
        ); // 27 CT_MEMBER_REF
        let ct_rr = t.push_raw(
            TypeKind::Distinct {
                name: String::from("reflection_ref"),
                inner: TypeId::VOID,
                is_inline: false,
                is_constinit: false,
            },
            0,
            1,
        ); // 28 CT_REFLECT_REF
        debug_assert_eq!(vp, TypeId::VOID_PTR);
        debug_assert_eq!(cp, TypeId::CHAR_PTR);
        debug_assert_eq!(st, TypeId::STRING);
        debug_assert_eq!(f16, TypeId::FLOAT16);
        debug_assert_eq!(bf16, TypeId::BFLOAT);
        debug_assert_eq!(ct_ul, TypeId::CT_UNTYPED_LIST);
        debug_assert_eq!(ct_mr, TypeId::CT_MEMBER_REF);
        debug_assert_eq!(ct_rr, TypeId::CT_REFLECT_REF);
        t
    }

    fn push_raw(&mut self, kind: TypeKind, size: u64, align: u64) -> TypeId {
        let id = TypeId(self.entries.len() as u32);
        self.entries.push(TypeEntry { kind, size, align });
        id
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: TypeId) -> &TypeEntry {
        &self.entries[id.index()]
    }

    pub fn size_of(&self, id: TypeId) -> u64 {
        self.entries[id.index()].size
    }

    pub fn align_of(&self, id: TypeId) -> u64 {
        self.entries[id.index()].align.max(1)
    }

    pub fn ptr_size(&self) -> u64 {
        self.target.ptr_width_bytes() as u64
    }

    pub fn make_ptr(&mut self, elem: TypeId) -> TypeId {
        if let Some(&id) = self.ptr_cache.get(&elem) {
            return id;
        }
        let psz = self.ptr_size();
        let id = self.push_raw(TypeKind::Ptr(elem), psz, psz);
        self.ptr_cache.insert(elem, id);
        id
    }

    pub fn make_slice(&mut self, elem: TypeId) -> TypeId {
        if let Some(&id) = self.slice_cache.get(&elem) {
            return id;
        }
        let psz = self.ptr_size();
        let id = self.push_raw(TypeKind::Slice(elem), 2 * psz, psz);
        self.slice_cache.insert(elem, id);
        id
    }

    pub fn make_array(&mut self, elem: TypeId, len: u64) -> TypeId {
        if let Some(&id) = self.array_cache.get(&(elem, len)) {
            return id;
        }
        let esz = self.size_of(elem);
        let ealign = self.align_of(elem);
        let stride = align_up(esz, ealign);
        let size = stride.saturating_mul(len);
        let id = self.push_raw(TypeKind::Array { elem, len }, size, ealign);
        self.array_cache.insert((elem, len), id);
        id
    }

    pub fn make_vector(&mut self, elem: TypeId, len: u64) -> TypeId {
        if let Some(&id) = self.vec_cache.get(&(elem, len)) {
            return id;
        }
        let esz = self.size_of(elem);
        let size = esz.saturating_mul(len);
        // C3 non-@simd vectors use their element ABI alignment.
        let align = self.align_of(elem).max(1);
        let id = self.push_raw(TypeKind::Vector { elem, len }, size, align);
        self.vec_cache.insert((elem, len), id);
        id
    }

    pub fn make_simd_vector(&mut self, elem: TypeId, len: u64) -> TypeId {
        if let Some(&id) = self.simd_vec_cache.get(&(elem, len)) {
            return id;
        }
        let esz = self.size_of(elem);
        let size = esz.saturating_mul(len);
        let ealign = self.align_of(elem).max(1);
        let simd_align = size.max(1).next_power_of_two().clamp(ealign, 64);
        let id = self.push_raw(TypeKind::Vector { elem, len }, size, simd_align);
        self.simd_vec_cache.insert((elem, len), id);
        id
    }

    /// The vector of `of`'s length and layout, `@simd` or not, with elements of type `elem`.
    pub fn vector_with_elem(&mut self, of: TypeId, elem: TypeId) -> Option<TypeId> {
        let repr = self.underlying_repr(of);
        let TypeKind::Vector { elem: old, len } = self.get(repr).kind else {
            return None;
        };
        Some(if self.simd_vec_cache.get(&(old, len)) == Some(&repr) {
            self.make_simd_vector(elem, len)
        } else {
            self.make_vector(elem, len)
        })
    }

    pub fn make_optional(&mut self, inner: TypeId) -> TypeId {
        if self.is_optional(inner) {
            return inner;
        }
        if let Some(&id) = self.opt_cache.get(&inner) {
            return id;
        }
        let fsz = self.ptr_size();
        let (size, align) = if inner == TypeId::VOID {
            (fsz, fsz)
        } else {
            let isz = self.size_of(inner);
            let ial = self.align_of(inner);
            let align = ial.max(fsz);
            let fault_off = align_up(isz, fsz);
            (align_up(fault_off + fsz, align), align)
        };
        let id = self.push_raw(TypeKind::Optional(inner), size, align);
        self.opt_cache.insert(inner, id);
        id
    }

    pub fn optional_fault_offset(&self, opt_ty: TypeId) -> u64 {
        let fsz = self.ptr_size();
        match self.get(opt_ty).kind {
            TypeKind::Optional(inner) => {
                if inner == TypeId::VOID {
                    0
                } else {
                    align_up(self.size_of(inner), fsz)
                }
            }
            _ => 0,
        }
    }

    pub fn make_fn_ptr(&mut self, ret: TypeId, params: Vec<TypeId>, variadic: bool) -> TypeId {
        let key = (ret, params.clone(), variadic);
        if let Some(&id) = self.fn_ptr_cache.get(&key) {
            return id;
        }
        let psz = self.ptr_size();
        let id = self.push_raw(
            TypeKind::FnPtr {
                ret,
                params,
                variadic,
            },
            psz,
            psz,
        );
        self.fn_ptr_cache.insert(key, id);
        id
    }

    pub fn make_unique_fn_ptr(
        &mut self,
        ret: TypeId,
        params: Vec<TypeId>,
        variadic: bool,
    ) -> TypeId {
        let psz = self.ptr_size();
        self.push_raw(
            TypeKind::FnPtr {
                ret,
                params,
                variadic,
            },
            psz,
            psz,
        )
    }

    pub fn alloc_struct_placeholder(
        &mut self,
        name: String,
        is_union: bool,
        packed: bool,
    ) -> TypeId {
        self.push_raw(
            TypeKind::Struct(StructLayout {
                name,
                is_union,
                packed,
                fields: Vec::new(),
                size: 0,
                align: 1,
            }),
            0,
            1,
        )
    }

    pub fn finish_struct(&mut self, id: TypeId, layout: StructLayout) {
        let size = layout.size;
        let align = layout.align.max(1);
        self.entries[id.index()] = TypeEntry {
            kind: TypeKind::Struct(layout),
            size,
            align,
        };
    }

    pub fn add_enum(&mut self, layout: EnumLayout) -> TypeId {
        let size = self.size_of(layout.backing);
        let align = self.align_of(layout.backing);
        self.push_raw(TypeKind::Enum(layout), size, align)
    }

    pub fn add_bitstruct(
        &mut self,
        layout: BitstructLayout,
        explicit_align: Option<u64>,
    ) -> TypeId {
        let size = self.size_of(layout.backing);
        let align = explicit_align.unwrap_or_else(|| self.align_of(layout.backing));
        self.push_raw(TypeKind::Bitstruct(layout), size, align)
    }

    pub fn alloc_bitstruct_placeholder(&mut self, name: String) -> TypeId {
        self.push_raw(
            TypeKind::Bitstruct(BitstructLayout {
                name,
                backing: TypeId::UINT,
                fields: Vec::new(),
                is_bigendian: false,
            }),
            4,
            4,
        )
    }

    pub fn finish_bitstruct(
        &mut self,
        id: TypeId,
        layout: BitstructLayout,
        explicit_align: Option<u64>,
    ) {
        let size = self.size_of(layout.backing);
        let align = explicit_align.unwrap_or_else(|| self.align_of(layout.backing));
        self.entries[id.index()] = TypeEntry {
            kind: TypeKind::Bitstruct(layout),
            size,
            align,
        };
    }

    /// Settles the size and alignment of each typedef and array from its
    /// inner type; one pass settles at least one more link of each chain.
    pub fn refresh_distinct_layouts(&mut self) {
        for _ in 0..=self.entries.len() {
            let mut changed = false;
            for idx in 0..self.entries.len() {
                match self.entries[idx].kind {
                    TypeKind::Distinct { inner, .. } => {
                        let al = self.entries[idx]
                            .align
                            .max(self.entries[inner.index()].align);
                        let sz = align_up(self.entries[inner.index()].size, al);
                        if self.entries[idx].size != sz || self.entries[idx].align != al {
                            self.entries[idx].size = sz;
                            self.entries[idx].align = al;
                            changed = true;
                        }
                    }
                    TypeKind::Array { elem, len } => {
                        let esz = self.entries[elem.index()].size;
                        let eal = self.entries[elem.index()].align.max(1);
                        let stride = align_up(esz, eal);
                        let sz = stride.saturating_mul(len);
                        if self.entries[idx].size != sz || self.entries[idx].align != eal {
                            self.entries[idx].size = sz;
                            self.entries[idx].align = eal;
                            changed = true;
                        }
                    }
                    TypeKind::Vector { elem, len } => {
                        let esz = self.entries[elem.index()].size;
                        let eal = self.entries[elem.index()].align.max(1);
                        let sz = esz.saturating_mul(len);
                        let is_simd = self
                            .simd_vec_cache
                            .get(&(elem, len))
                            .is_some_and(|&sid| sid.index() == idx);
                        let al = if is_simd {
                            sz.max(1).next_power_of_two().clamp(eal, 64)
                        } else {
                            eal
                        };
                        if self.entries[idx].size != sz || self.entries[idx].align != al {
                            self.entries[idx].size = sz;
                            self.entries[idx].align = al;
                            changed = true;
                        }
                    }
                    TypeKind::Optional(inner) if inner != TypeId::VOID => {
                        let fsz = self.ptr_size();
                        let isz = self.entries[inner.index()].size;
                        let ial = self.entries[inner.index()].align.max(1);
                        let align = ial.max(fsz);
                        let fault_off = align_up(isz, fsz);
                        let sz = align_up(fault_off + fsz, align);
                        if self.entries[idx].size != sz || self.entries[idx].align != align {
                            self.entries[idx].size = sz;
                            self.entries[idx].align = align;
                            changed = true;
                        }
                    }
                    _ => {}
                }
            }
            if !changed {
                break;
            }
        }
    }

    pub fn finish_distinct(
        &mut self,
        id: TypeId,
        inner: TypeId,
        is_inline: bool,
        is_constinit: bool,
        explicit_align: Option<u64>,
    ) {
        let align = self.align_of(inner).max(explicit_align.unwrap_or(1));
        let size = align_up(self.size_of(inner), align);
        let name = match &self.entries[id.index()].kind {
            TypeKind::Distinct { name, .. } => name.clone(),
            _ => String::new(),
        };
        self.entries[id.index()] = TypeEntry {
            kind: TypeKind::Distinct {
                name,
                inner,
                is_inline,
                is_constinit,
            },
            size,
            align,
        };
    }

    /// Whether two values of `id` can be compared for `==`/`!=` with raw byte `memcmp`.
    /// Returns `false` for floats (`-0.0 == +0.0`, `NaN != NaN`), slices (value equality),
    /// structs/unions (padding/overloads/float fields), and any type with `@operator(==)`.
    pub fn can_memcmp_eq<F: Fn(TypeId) -> bool>(&self, id: TypeId, has_eq_overload: &F) -> bool {
        self.can_memcmp_eq_rec(id, has_eq_overload, 0)
    }

    fn can_memcmp_eq_rec<F: Fn(TypeId) -> bool>(
        &self,
        id: TypeId,
        has_eq_overload: &F,
        depth: u32,
    ) -> bool {
        if depth as usize >= self.entries.len() || has_eq_overload(id) {
            return false;
        }
        match &self.entries[id.index()].kind {
            TypeKind::Bool
            | TypeKind::Int { .. }
            | TypeKind::Ptr(_)
            | TypeKind::FnPtr { .. }
            | TypeKind::Fault
            | TypeKind::Typeid => true,
            TypeKind::Enum(el) => self.can_memcmp_eq_rec(el.backing, has_eq_overload, depth + 1),
            TypeKind::Bitstruct(bl) => {
                self.can_memcmp_eq_rec(bl.backing, has_eq_overload, depth + 1)
            }
            TypeKind::Distinct { inner, .. } => {
                self.can_memcmp_eq_rec(*inner, has_eq_overload, depth + 1)
            }
            TypeKind::Array { elem, .. } => {
                self.can_memcmp_eq_rec(*elem, has_eq_overload, depth + 1)
            }
            _ => false,
        }
    }

    pub fn add_interface_placeholder(&mut self, name: String) -> TypeId {
        let psz = self.ptr_size();
        self.push_raw(
            TypeKind::Interface(InterfaceLayout {
                name,
                parents: Vec::new(),
                methods: Vec::new(),
            }),
            2 * psz,
            psz,
        )
    }

    pub fn finish_interface(&mut self, id: TypeId, layout: InterfaceLayout) {
        let psz = self.ptr_size();
        self.entries[id.index()] = TypeEntry {
            kind: TypeKind::Interface(layout),
            size: 2 * psz,
            align: psz,
        };
    }

    pub fn is_interface(&self, id: TypeId) -> bool {
        matches!(
            self.get(self.underlying_repr(id)).kind,
            TypeKind::Interface(_)
        )
    }

    pub fn interface_layout(&self, id: TypeId) -> Option<&InterfaceLayout> {
        match &self.get(self.underlying_repr(id)).kind {
            TypeKind::Interface(l) => Some(l),
            _ => None,
        }
    }

    pub fn interface_inherits(&self, child: TypeId, parent: TypeId) -> bool {
        let uc = self.underlying_repr(child);
        let up = self.underlying_repr(parent);
        if uc == up {
            return true;
        }
        let Some(il) = self.interface_layout(uc) else {
            return false;
        };
        il.parents.iter().any(|&p| self.underlying_repr(p) == up)
    }

    pub fn add_distinct(&mut self, name: String, inner: TypeId, is_inline: bool) -> TypeId {
        let size = self.size_of(inner);
        let align = self.align_of(inner);
        self.push_raw(
            TypeKind::Distinct {
                name,
                inner,
                is_inline,
                is_constinit: false,
            },
            size,
            align,
        )
    }

    pub fn is_constinit_distinct(&self, id: TypeId) -> bool {
        matches!(
            self.get(id).kind,
            TypeKind::Distinct {
                is_constinit: true,
                ..
            }
        )
    }

    /// True if `from` reaches `to` by following zero or more `inline` distinct typedef links
    /// (e.g. `PathPosix -> inline PathCommon -> inline String -> inline char[]`).
    pub fn is_inline_distinct_subtype(&self, mut from: TypeId, to: TypeId) -> bool {
        for _ in 0..self.entries.len() {
            if from == to {
                return true;
            }
            if let TypeKind::Distinct {
                inner,
                is_inline: true,
                ..
            } = self.get(from).kind
            {
                from = inner;
            } else {
                break;
            }
        }
        false
    }

    pub fn unwrap_distinct(&self, mut id: TypeId) -> TypeId {
        for _ in 0..self.entries.len() {
            match self.get(id).kind {
                TypeKind::Distinct { inner, .. } => id = inner,
                _ => return id,
            }
        }
        id
    }

    pub fn unwrap_inline_distinct(&self, mut id: TypeId) -> TypeId {
        for _ in 0..self.entries.len() {
            match self.get(id).kind {
                TypeKind::Distinct {
                    inner,
                    is_inline: true,
                    ..
                } => id = inner,
                _ => return id,
            }
        }
        id
    }

    pub fn is_non_inline_distinct(&self, id: TypeId) -> bool {
        matches!(
            self.get(id).kind,
            TypeKind::Distinct {
                is_inline: false,
                ..
            }
        )
    }

    /// Return all `(byte_offset, ancestor_ty)` reached by following `inline` struct fields.
    pub fn inline_ancestors(&self, id: TypeId) -> Vec<(u64, TypeId)> {
        let mut out = Vec::new();
        self.collect_inline_ancestors(id, 0, 0, &mut out);
        out
    }

    fn collect_inline_ancestors(
        &self,
        id: TypeId,
        base_off: u64,
        depth: u32,
        out: &mut Vec<(u64, TypeId)>,
    ) {
        if depth as usize >= self.entries.len() {
            return;
        }
        let base = self.unwrap_distinct(id);
        let TypeKind::Struct(s) = &self.get(base).kind else {
            return;
        };
        let inline_fields: Vec<(u64, TypeId)> = s
            .fields
            .iter()
            .filter(|f| f.is_inline)
            .map(|f| (f.offset, f.ty))
            .collect();
        for (foff, fty) in inline_fields {
            let total = base_off + foff;
            out.push((total, fty));
            self.collect_inline_ancestors(fty, total, depth + 1, out);
        }
    }

    /// Direct `inline` parent type for `typeid.parent` / subtyping:
    /// - for a struct with an `inline` field, that field's type;
    /// - for an `inline` typedef (`typedef T = inline U`), `U`;
    /// - otherwise `None` (mapped to `void::typeid`).
    pub fn direct_inline_parent(&self, id: TypeId) -> Option<TypeId> {
        match &self.get(id).kind {
            TypeKind::Struct(s) if !s.is_union => {
                s.fields.iter().find(|f| f.is_inline).map(|f| f.ty)
            }
            TypeKind::Distinct {
                inner,
                is_inline: true,
                ..
            } => Some(*inner),
            _ => None,
        }
    }

    /// If `derived` has an `inline` ancestor of type `base`, return its byte offset.
    pub fn inline_substruct_offset(&self, derived: TypeId, base: TypeId) -> Option<u64> {
        let target = self.unwrap_inline_distinct(base);
        for (off, anc) in self.inline_ancestors(derived) {
            if anc == base || self.unwrap_inline_distinct(anc) == target {
                return Some(off);
            }
        }
        None
    }

    pub fn underlying_repr(&self, mut id: TypeId) -> TypeId {
        for _ in 0..self.entries.len() {
            match self.get(id).kind {
                TypeKind::Distinct { inner, .. } => id = inner,
                TypeKind::Enum(ref e) => id = e.backing,
                TypeKind::Bitstruct(ref b) => id = b.backing,
                _ => return id,
            }
        }
        id
    }

    pub fn is_optional(&self, id: TypeId) -> bool {
        matches!(self.get(id).kind, TypeKind::Optional(_))
    }

    pub fn unwrap_optional(&self, id: TypeId) -> TypeId {
        match self.get(id).kind {
            TypeKind::Optional(inner) => inner,
            _ => id,
        }
    }

    pub fn is_int(&self, id: TypeId) -> bool {
        matches!(
            self.get(self.underlying_repr(id)).kind,
            TypeKind::Int { .. }
        )
    }

    pub fn int_info(&self, id: TypeId) -> Option<(u8, bool)> {
        match self.get(self.underlying_repr(id)).kind {
            TypeKind::Int { bits, signed } => Some((bits, signed)),
            _ => None,
        }
    }

    pub fn is_int128(&self, id: TypeId) -> bool {
        matches!(
            self.get(self.underlying_repr(id)).kind,
            TypeKind::Int { bits: 128, .. }
        )
    }

    pub fn is_float(&self, id: TypeId) -> bool {
        matches!(
            self.get(self.underlying_repr(id)).kind,
            TypeKind::Float { .. }
        )
    }

    pub fn float_bits(&self, id: TypeId) -> Option<u8> {
        match self.get(self.underlying_repr(id)).kind {
            TypeKind::Float { bits, .. } => Some(bits),
            _ => None,
        }
    }

    pub fn float_kind(&self, id: TypeId) -> Option<super::float16::FloatKind> {
        use super::float16::FloatKind;
        match self.get(self.underlying_repr(id)).kind {
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            } => Some(FloatKind::F16),
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            } => Some(FloatKind::Bf16),
            TypeKind::Float { bits: 32, .. } => Some(FloatKind::F32),
            TypeKind::Float { bits: 64, .. } => Some(FloatKind::F64),
            _ => None,
        }
    }

    pub fn is_half_float(&self, id: TypeId) -> bool {
        self.float_kind(id).is_some_and(|k| k.is_half())
    }

    pub fn is_bool(&self, id: TypeId) -> bool {
        matches!(self.get(self.underlying_repr(id)).kind, TypeKind::Bool)
    }

    pub fn is_ptr(&self, id: TypeId) -> bool {
        matches!(self.get(self.underlying_repr(id)).kind, TypeKind::Ptr(_))
    }

    pub fn ptr_elem(&self, id: TypeId) -> Option<TypeId> {
        match self.get(self.underlying_repr(id)).kind {
            TypeKind::Ptr(e) => Some(e),
            _ => None,
        }
    }

    pub fn is_slice(&self, id: TypeId) -> bool {
        matches!(self.get(self.underlying_repr(id)).kind, TypeKind::Slice(_))
    }

    pub fn slice_elem(&self, id: TypeId) -> Option<TypeId> {
        match self.get(self.underlying_repr(id)).kind {
            TypeKind::Slice(e) => Some(e),
            _ => None,
        }
    }

    pub fn array_info(&self, id: TypeId) -> Option<(TypeId, u64)> {
        match self.get(self.underlying_repr(id)).kind {
            TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } => Some((elem, len)),
            _ => None,
        }
    }

    pub fn is_vector(&self, id: TypeId) -> bool {
        matches!(
            self.get(self.underlying_repr(id)).kind,
            TypeKind::Vector { .. }
        )
    }

    pub fn vector_info(&self, id: TypeId) -> Option<(TypeId, u64)> {
        match self.get(self.underlying_repr(id)).kind {
            TypeKind::Vector { elem, len } => Some((elem, len)),
            _ => None,
        }
    }

    pub fn is_aggregate(&self, id: TypeId) -> bool {
        matches!(
            self.get(self.underlying_repr(id)).kind,
            TypeKind::Struct(_)
                | TypeKind::Array { .. }
                | TypeKind::Slice(_)
                | TypeKind::Vector { .. }
                | TypeKind::Any
                | TypeKind::Interface(_)
                | TypeKind::Optional(_)
                | TypeKind::Int { bits: 128, .. }
        )
    }

    /// Look up field `name` in a struct (including recursively in `inline` fields)
    /// or bitstruct. Returns `(byte_offset, field_ty, bitfield_info)`.
    /// The index of the member `name` in the flattened fields of the struct
    /// or union `id`.
    pub fn member_index(&self, id: TypeId, name: &str) -> Option<u32> {
        match &self.get(self.unwrap_distinct(id)).kind {
            TypeKind::Struct(s) => (s.fields.iter())
                .position(|f| f.name == name)
                .and_then(|i| u32::try_from(i).ok()),
            _ => None,
        }
    }

    pub fn lookup_field(
        &self,
        id: TypeId,
        name: &str,
    ) -> Option<(u64, TypeId, Option<BitFieldInfo>)> {
        self.lookup_field_rec(id, name, 0)
    }

    fn lookup_field_rec(
        &self,
        id: TypeId,
        name: &str,
        depth: u32,
    ) -> Option<(u64, TypeId, Option<BitFieldInfo>)> {
        if depth as usize >= self.entries.len() {
            return None;
        }
        let base = self.unwrap_distinct(id);
        match &self.get(base).kind {
            TypeKind::Struct(s) => {
                for f in &s.fields {
                    if f.name == name {
                        return Some((f.offset, f.ty, f.bitfield));
                    }
                }
                for f in &s.fields {
                    if f.is_inline
                        && let Some((sub_off, fty, bf)) =
                            self.lookup_field_rec(f.ty, name, depth + 1)
                    {
                        return Some((f.offset.saturating_add(sub_off), fty, bf));
                    }
                }
                None
            }
            TypeKind::Bitstruct(b) => {
                for (fname, fty, bit_lo, bit_width) in &b.fields {
                    if fname == name {
                        return Some((
                            0,
                            *fty,
                            Some(BitFieldInfo {
                                backing: b.backing,
                                bit_lo: *bit_lo,
                                bit_width: *bit_width,
                                is_bigendian: b.is_bigendian,
                            }),
                        ));
                    }
                }
                None
            }
            _ => None,
        }
    }

    /// Deterministic, cross-TU ABI-stable non-zero `typeid` derived from the
    /// qualified type name C3 reflection reports.
    pub fn stable_typeid(&self, id: TypeId) -> u64 {
        if id == TypeId::VOID {
            return 0;
        }
        fnv1a_nonzero_for_target(self.target, self.type_name(id).as_bytes())
    }

    pub fn type_name(&self, id: TypeId) -> String {
        self.type_name_rec(id, 0)
    }

    fn type_name_rec(&self, id: TypeId, depth: u32) -> String {
        if depth >= 32 {
            return String::from("...");
        }
        match &self.get(id).kind {
            TypeKind::Void => String::from("void"),
            TypeKind::Bool => String::from("bool"),
            TypeKind::Int {
                bits: 8,
                signed: false,
            } => String::from("char"),
            TypeKind::Int {
                bits: 8,
                signed: true,
            } => String::from("ichar"),
            TypeKind::Int {
                bits: 16,
                signed: true,
            } => String::from("short"),
            TypeKind::Int {
                bits: 16,
                signed: false,
            } => String::from("ushort"),
            TypeKind::Int {
                bits: 32,
                signed: true,
            } => String::from("int"),
            TypeKind::Int {
                bits: 32,
                signed: false,
            } => String::from("uint"),
            TypeKind::Int {
                bits: 64,
                signed: true,
            } => String::from("long"),
            TypeKind::Int {
                bits: 64,
                signed: false,
            } => String::from("ulong"),
            TypeKind::Int {
                bits: 128,
                signed: true,
            } => String::from("int128"),
            TypeKind::Int {
                bits: 128,
                signed: false,
            } => String::from("uint128"),
            TypeKind::Int { bits, signed } => format!("{}{bits}", if *signed { "i" } else { "u" }),
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            } => String::from("float16"),
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            } => String::from("bfloat"),
            TypeKind::Float { bits: 32, .. } => String::from("float"),
            TypeKind::Float { bits: 64, .. } => String::from("double"),
            TypeKind::Float { bits, .. } => format!("f{bits}"),
            TypeKind::Fault => String::from("fault"),
            TypeKind::Typeid => String::from("typeid"),
            TypeKind::Any => String::from("any"),
            TypeKind::Interface(i) => i.name.clone(),
            TypeKind::Ptr(e) => format!("{}*", self.type_name_rec(*e, depth + 1)),
            TypeKind::Array { elem, len } => {
                format!("{}[{len}]", self.type_name_rec(*elem, depth + 1))
            }
            TypeKind::Slice(e) => format!("{}[]", self.type_name_rec(*e, depth + 1)),
            TypeKind::Vector { elem, len: 0 } => {
                format!("{}[<*>]", self.type_name_rec(*elem, depth + 1))
            }
            TypeKind::Vector { elem, len } => {
                let is_simd = self
                    .simd_vec_cache
                    .get(&(*elem, *len))
                    .is_some_and(|&sid| sid == id);
                if is_simd {
                    format!("{}[<{len}>] @simd", self.type_name_rec(*elem, depth + 1))
                } else {
                    format!("{}[<{len}>]", self.type_name_rec(*elem, depth + 1))
                }
            }
            TypeKind::Struct(s) => s.name.clone(),
            TypeKind::Enum(e) => e.name.clone(),
            TypeKind::Bitstruct(b) => b.name.clone(),
            TypeKind::Distinct { name, .. } => name.clone(),
            TypeKind::Optional(inner) => format!("{}?", self.type_name_rec(*inner, depth + 1)),
            TypeKind::FnPtr {
                ret,
                params,
                variadic,
            } => {
                let mut ps: Vec<String> = params
                    .iter()
                    .map(|&p| self.type_name_rec(p, depth + 1))
                    .collect();
                if *variadic {
                    ps.push(String::from("..."));
                }
                format!(
                    "fn {}({})",
                    self.type_name_rec(*ret, depth + 1),
                    ps.join(", ")
                )
            }
        }
    }
}

pub fn align_up(v: u64, align: u64) -> u64 {
    let a = align.max(1);
    if a.is_power_of_two() {
        match v.checked_add(a - 1) {
            Some(x) => x & !(a - 1),
            None => u64::MAX,
        }
    } else {
        let rem = v % a;
        if rem == 0 {
            v
        } else {
            v.saturating_add(a - rem)
        }
    }
}

/// Deterministic 64-bit FNV-1a hash guaranteed non-zero, used for ABI-stable
/// cross-TU `typeid`, `faultdef`, and interface method identifiers.
pub fn fnv1a_64_nonzero(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    if h == 0 { 1 } else { h }
}

/// Target-width non-zero FNV-1a hash (`u32` on 32-bit targets, `u64` on 64-bit).
pub fn fnv1a_nonzero_for_target(target: Target, bytes: &[u8]) -> u64 {
    let h = fnv1a_64_nonzero(bytes);
    if target.is_ilp32() {
        let folded = (h ^ (h >> 32)) as u32;
        u64::from(if folded == 0 { 1 } else { folded })
    } else {
        h
    }
}

/// Mix a `(concrete_typeid, interface_method_hash)` pair into a single 64-bit dispatch key.
pub const fn iface_dispatch_key(typeid: u64, method_hash: u64) -> u64 {
    (typeid ^ method_hash).wrapping_mul(0x9e3779b97f4a7c15)
}
