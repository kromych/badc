use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::Target;

use super::ast::{BinOp, Ident, PrimType, Variadism};
use super::hir::ConstVal;

pub const SIZE_UNDEFINED: u64 = u64::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);

impl TypeId {
    pub const BOOL: TypeId = TypeId(0);
    pub const DONE: TypeId = TypeId(1);
    pub const F32: TypeId = TypeId(2);
    pub const F64: TypeId = TypeId(3);
    pub const I8: TypeId = TypeId(4);
    pub const I16: TypeId = TypeId(5);
    pub const I32: TypeId = TypeId(6);
    pub const I64: TypeId = TypeId(7);
    pub const INT: TypeId = TypeId(8);
    pub const NEVER: TypeId = TypeId(9);
    pub const NOMEM: TypeId = TypeId(10);
    pub const NULL: TypeId = TypeId(11);
    pub const OPAQUE: TypeId = TypeId(12);
    pub const RUNE: TypeId = TypeId(13);
    pub const SIZE: TypeId = TypeId(14);
    pub const STR: TypeId = TypeId(15);
    pub const U8: TypeId = TypeId(16);
    pub const U16: TypeId = TypeId(17);
    pub const U32: TypeId = TypeId(18);
    pub const U64: TypeId = TypeId(19);
    pub const UINT: TypeId = TypeId(20);
    pub const UINTPTR: TypeId = TypeId(21);
    pub const VOID: TypeId = TypeId(22);
    pub const VALIST: TypeId = TypeId(23);
    pub const UNDEFINED: TypeId = TypeId(24);
    pub const INVALID: TypeId = TypeId(25);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayKind {
    Bounded(u64),
    Unbounded,
    Expandable(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldLayout {
    pub name: Option<String>,
    pub ty: TypeId,
    pub offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupleElem {
    pub ty: TypeId,
    pub offset: u64,
}

#[derive(Debug, Clone)]
pub struct FuncParamInfo {
    pub name: String,
    pub ty: TypeId,
    pub default_val: Option<ConstVal>,
}

impl PartialEq for FuncParamInfo {
    fn eq(&self, other: &Self) -> bool {
        self.ty == other.ty && self.default_val == other.default_val
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FuncSig {
    pub params: Vec<FuncParamInfo>,
    pub variadism: Variadism,
    pub result: TypeId,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TyKind {
    Prim(PrimType),
    Undefined,
    Invalid,
    Alias {
        ident: Ident,
        exported: bool,
        target: Option<TypeId>,
    },
    Enum {
        ident: Ident,
        exported: bool,
        storage: TypeId,
        variants: BTreeMap<String, i128>,
    },
    Error(TypeId),
    Pointer {
        nullable: bool,
        referent: TypeId,
    },
    Slice(TypeId),
    Array {
        elem: TypeId,
        kind: ArrayKind,
    },
    Struct {
        packed: bool,
        fields: Vec<FieldLayout>,
    },
    Union {
        fields: Vec<FieldLayout>,
    },
    Tuple(Vec<TupleElem>),
    /// Invariant: sorted by `hash`, flattened (no nested tagged), deduplicated.
    Tagged(Vec<TypeId>),
    Func(FuncSig),
    /// Flexible integer constant range.
    IconConst {
        min: i128,
        max: i128,
    },
    Fconst,
    Rconst(u32),
}

/// How a cast between two types, one of them a tagged union, converts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagConv {
    /// The value is stored as this member of the target.
    Into(TypeId),
    /// This member of the operand is extracted and converted to the target.
    OutOf(TypeId),
    /// Tag and payload are copied: the target's members include the operand's.
    Widen,
    /// Tag and payload are copied: the operand's members include the target's.
    Narrow,
    /// Each operand member converts to its paired member of the target, or to it (6.10).
    Remap(Vec<(TypeId, TypeId)>),
}

/// What a match case, type test or type assertion selects in a tagged union.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagSelect {
    /// The whole member.
    Member(TypeId),
    /// A tagged union whose members are all members of the scrutinee.
    Subset(Vec<TypeId>),
    /// Part of a member that is itself a tagged union, selected again within it.
    Within(TypeId),
}

/// The members a type test, assertion, or match case reaches, from the outer union in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagPath {
    Member(TypeId),
    /// Within the member, itself a tagged union, what the inner path reaches.
    Within(TypeId, Box<TagPath>),
    /// A case that is a tagged union: the members holding its members, in order.
    Any(Vec<CaseMember>),
}

/// A member that is, or holds, a member of a case that is a tagged union.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseMember {
    Is(TypeId),
    Holds(TypeId, Vec<CaseMember>),
}

#[derive(Debug, Clone)]
pub struct TyEntry {
    pub kind: TyKind,
    pub size: u64,
    pub align: u64,
    pub hash: u32,
}

pub struct TypeStore {
    entries: Vec<TyEntry>,
    ptr_size: u64,
}

const FNV_INIT: u32 = 2166136261;
const FNV_PRIME: u32 = 16777619;

fn fnv1a_byte(h: u32, b: u8) -> u32 {
    (h ^ (b as u32)).wrapping_mul(FNV_PRIME)
}

fn fnv1a_u32(mut h: u32, v: u32) -> u32 {
    for b in v.to_le_bytes() {
        h = fnv1a_byte(h, b);
    }
    h
}

fn fnv1a_u64(mut h: u32, v: u64) -> u32 {
    for b in v.to_le_bytes() {
        h = fnv1a_byte(h, b);
    }
    h
}

fn fnv1a_str(mut h: u32, s: &str) -> u32 {
    for &b in s.as_bytes() {
        h = fnv1a_byte(h, b);
    }
    h
}

fn fnv1a_ident(mut h: u32, id: &Ident) -> u32 {
    for seg in id.0.iter().rev() {
        h = fnv1a_str(h, seg);
        h = fnv1a_byte(h, 0);
    }
    h
}

fn hash_const_val(mut h: u32, v: &ConstVal) -> u32 {
    match v {
        ConstVal::Bool(b) => fnv1a_byte(fnv1a_byte(h, 1), *b as u8),
        ConstVal::Int(n) => fnv1a_u64(fnv1a_byte(h, 2), *n as u64),
        ConstVal::Uint(n) => fnv1a_u64(fnv1a_byte(h, 3), *n),
        ConstVal::Float(f) => {
            let bits = if f.is_nan() {
                f64::NAN.to_bits()
            } else {
                f.to_bits()
            };
            fnv1a_u64(fnv1a_byte(h, 4), bits)
        }
        ConstVal::Rune(r) => fnv1a_u32(fnv1a_byte(h, 5), *r),
        ConstVal::Str(bytes) => {
            h = fnv1a_byte(h, 6);
            for &b in bytes {
                h = fnv1a_byte(h, b);
            }
            h
        }
        ConstVal::Null => fnv1a_byte(h, 7),
        ConstVal::Void => fnv1a_byte(h, 8),
        ConstVal::Done => fnv1a_byte(h, 9),
        ConstVal::Nomem => fnv1a_byte(h, 10),
        ConstVal::Undefined => fnv1a_byte(h, 11),
        ConstVal::Array(arr) => {
            h = fnv1a_byte(h, 12);
            h = fnv1a_u64(h, arr.len);
            for e in &arr.elems {
                h = hash_const_val(h, e);
            }
            h
        }
        ConstVal::Slice {
            start, len, cap, ..
        } => {
            h = fnv1a_byte(h, 13);
            h = fnv1a_u64(h, *start);
            h = fnv1a_u64(h, *len);
            fnv1a_u64(h, *cap)
        }
        ConstVal::Struct(fs) | ConstVal::Tuple(fs) => {
            h = fnv1a_byte(h, 14);
            for (o, _, fv) in fs {
                h = fnv1a_u64(h, *o);
                h = hash_const_val(h, fv);
            }
            h
        }
        ConstVal::Tagged { tag, val } => {
            h = fnv1a_u32(fnv1a_byte(h, 15), tag.0);
            hash_const_val(h, val)
        }
        ConstVal::Addr { sym, offset } => {
            h = fnv1a_u32(fnv1a_byte(h, 16), sym.0);
            fnv1a_u64(h, *offset as u64)
        }
    }
}

pub fn checked_align_up(val: u64, align: u64) -> Option<u64> {
    if align <= 1 {
        return Some(val);
    }
    let rem = val % align;
    if rem == 0 {
        Some(val)
    } else {
        val.checked_add(align - rem)
    }
}

pub fn align_up(val: u64, align: u64) -> u64 {
    checked_align_up(val, align).unwrap_or(SIZE_UNDEFINED)
}

impl TypeStore {
    pub fn ptr_size(&self) -> u64 {
        self.ptr_size
    }

    pub fn new(target: Target) -> Self {
        let ptr_sz = target.ptr_width_bytes() as u64;
        let mut s = Self {
            entries: Vec::new(),
            ptr_size: ptr_sz,
        };
        let valist_sz = match target {
            Target::ElfX64(_) => 24,
            Target::ElfAarch64(_) => 32,
            Target::MacOSAarch64
            | Target::WindowsX64
            | Target::WindowsAarch64
            | Target::Wasm64
            | Target::Wasm64Wasi => 8,
            Target::Wasm32 | Target::Wasm32Wasi => 4,
        };
        // Storage discriminant numbers follow the Hare ABI type-hash encoding
        // (with `void` hashing to 0).
        let builtins: &[(TyKind, u64, u64, u8)] = &[
            (TyKind::Prim(PrimType::Bool), 1, 1, 0),
            (TyKind::Prim(PrimType::Done), 0, 0, 1),
            (TyKind::Prim(PrimType::F32), 4, 4, 2),
            (TyKind::Prim(PrimType::F64), 8, 8, 3),
            (TyKind::Prim(PrimType::I8), 1, 1, 7),
            (TyKind::Prim(PrimType::I16), 2, 2, 4),
            (TyKind::Prim(PrimType::I32), 4, 4, 5),
            (TyKind::Prim(PrimType::I64), 8, 8, 6),
            (TyKind::Prim(PrimType::Int), 4, 4, 8),
            (TyKind::Prim(PrimType::Never), 0, 0, 9),
            (TyKind::Prim(PrimType::Nomem), 0, 0, 10),
            (TyKind::Prim(PrimType::Null), ptr_sz, ptr_sz, 11),
            (TyKind::Prim(PrimType::Opaque), SIZE_UNDEFINED, 0, 12),
            (TyKind::Prim(PrimType::Rune), 4, 4, 13),
            (TyKind::Prim(PrimType::Size), ptr_sz, ptr_sz, 14),
            (TyKind::Prim(PrimType::Str), 3 * ptr_sz, ptr_sz, 15),
            (TyKind::Prim(PrimType::U8), 1, 1, 19),
            (TyKind::Prim(PrimType::U16), 2, 2, 16),
            (TyKind::Prim(PrimType::U32), 4, 4, 17),
            (TyKind::Prim(PrimType::U64), 8, 8, 18),
            (TyKind::Prim(PrimType::Uint), 4, 4, 20),
            (TyKind::Prim(PrimType::Uintptr), ptr_sz, ptr_sz, 21),
            (TyKind::Prim(PrimType::Void), 0, 0, 23),
            (TyKind::Prim(PrimType::Valist), valist_sz, ptr_sz, 34),
            (TyKind::Undefined, 0, 0, 22),
            (TyKind::Invalid, 0, 0, 39),
        ];
        for (kind, size, align, tag) in builtins {
            let hash = if matches!(kind, TyKind::Prim(PrimType::Void)) {
                0
            } else {
                fnv1a_byte(FNV_INIT, *tag)
            };
            s.entries.push(TyEntry {
                kind: kind.clone(),
                size: *size,
                align: *align,
                hash,
            });
        }
        s
    }

    pub fn prim_id(p: PrimType) -> TypeId {
        match p {
            PrimType::Bool => TypeId::BOOL,
            PrimType::Done => TypeId::DONE,
            PrimType::F32 => TypeId::F32,
            PrimType::F64 => TypeId::F64,
            PrimType::I8 => TypeId::I8,
            PrimType::I16 => TypeId::I16,
            PrimType::I32 => TypeId::I32,
            PrimType::I64 => TypeId::I64,
            PrimType::Int => TypeId::INT,
            PrimType::Never => TypeId::NEVER,
            PrimType::Nomem => TypeId::NOMEM,
            PrimType::Null => TypeId::NULL,
            PrimType::Opaque => TypeId::OPAQUE,
            PrimType::Rune => TypeId::RUNE,
            PrimType::Size => TypeId::SIZE,
            PrimType::Str => TypeId::STR,
            PrimType::U8 => TypeId::U8,
            PrimType::U16 => TypeId::U16,
            PrimType::U32 => TypeId::U32,
            PrimType::U64 => TypeId::U64,
            PrimType::Uint => TypeId::UINT,
            PrimType::Uintptr => TypeId::UINTPTR,
            PrimType::Valist => TypeId::VALIST,
            PrimType::Void => TypeId::VOID,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: TypeId) -> &TyEntry {
        &self.entries[id.0 as usize]
    }

    pub fn size_of(&self, id: TypeId) -> u64 {
        self.entries[id.0 as usize].size
    }

    pub fn align_of(&self, id: TypeId) -> u64 {
        self.entries[id.0 as usize].align
    }

    pub fn hash_of(&self, id: TypeId) -> u32 {
        self.entries[id.0 as usize].hash
    }

    fn push(&mut self, entry: TyEntry) -> TypeId {
        let id = TypeId(self.entries.len() as u32);
        self.entries.push(entry);
        id
    }

    fn intern_structural(&mut self, kind: TyKind, size: u64, align: u64, hash: u32) -> TypeId {
        for (i, e) in self.entries.iter().enumerate() {
            if e.hash == hash && e.kind == kind {
                return TypeId(i as u32);
            }
        }
        self.push(TyEntry {
            kind,
            size,
            align,
            hash,
        })
    }

    pub fn mk_alias(&mut self, ident: Ident, exported: bool) -> TypeId {
        let hash = fnv1a_ident(fnv1a_byte(FNV_INIT, 24), &ident);
        self.push(TyEntry {
            kind: TyKind::Alias {
                ident,
                exported,
                target: None,
            },
            size: SIZE_UNDEFINED,
            align: 0,
            hash,
        })
    }

    pub fn set_alias_size_align(&mut self, alias_id: TypeId, size: u64, align: u64) {
        let entry = &mut self.entries[alias_id.0 as usize];
        entry.size = size;
        entry.align = align;
    }

    pub fn set_alias_target(&mut self, alias_id: TypeId, target: TypeId) {
        let (sz, al) = (self.size_of(target), self.align_of(target));
        let e = &mut self.entries[alias_id.0 as usize];
        if let TyKind::Alias { target: slot, .. } = &mut e.kind {
            *slot = Some(target);
        }
        e.size = sz;
        e.align = al;
    }

    pub fn insert_enum_variant(&mut self, enum_id: TypeId, name: String, val: i128) {
        if let TyKind::Enum { variants, .. } = &mut self.entries[enum_id.0 as usize].kind {
            variants.insert(name, val);
        }
    }

    pub fn mk_enum(
        &mut self,
        ident: Ident,
        exported: bool,
        storage: TypeId,
        variants: BTreeMap<String, i128>,
    ) -> TypeId {
        let sz = self.size_of(storage);
        let al = self.align_of(storage);
        let h0 = fnv1a_u32(fnv1a_byte(FNV_INIT, 26), self.hash_of(storage));
        let hash = fnv1a_ident(h0, &ident);
        self.push(TyEntry {
            kind: TyKind::Enum {
                ident,
                exported,
                storage,
                variants,
            },
            size: sz,
            align: al,
            hash,
        })
    }

    pub fn mk_error(&mut self, inner: TypeId) -> TypeId {
        if matches!(self.get(inner).kind, TyKind::Error(_)) {
            return inner;
        }
        let sz = self.size_of(inner);
        let al = self.align_of(inner);
        let hash = fnv1a_u32(fnv1a_byte(FNV_INIT, 38), self.hash_of(inner));
        self.intern_structural(TyKind::Error(inner), sz, al, hash)
    }

    pub fn mk_pointer(&mut self, referent: TypeId, nullable: bool) -> TypeId {
        let h = fnv1a_u32(
            fnv1a_byte(fnv1a_byte(FNV_INIT, 28), u8::from(nullable)),
            self.hash_of(referent),
        );
        self.intern_structural(
            TyKind::Pointer { nullable, referent },
            self.ptr_size,
            self.ptr_size,
            h,
        )
    }

    pub fn mk_slice(&mut self, elem: TypeId) -> TypeId {
        let h = fnv1a_u32(fnv1a_byte(FNV_INIT, 29), self.hash_of(elem));
        self.intern_structural(TyKind::Slice(elem), 3 * self.ptr_size, self.ptr_size, h)
    }

    pub fn mk_array(&mut self, elem: TypeId, kind: ArrayKind) -> TypeId {
        let esz = self.size_of(elem);
        let eal = self.align_of(elem);
        let (size, len_val, ktag) = match kind {
            ArrayKind::Bounded(n) => {
                let sz = if esz == SIZE_UNDEFINED {
                    SIZE_UNDEFINED
                } else {
                    esz.saturating_mul(n)
                };
                (sz, n, 0u32)
            }
            ArrayKind::Unbounded => (SIZE_UNDEFINED, SIZE_UNDEFINED, 1u32),
            ArrayKind::Expandable(n) => {
                let sz = if esz == SIZE_UNDEFINED {
                    SIZE_UNDEFINED
                } else {
                    esz.saturating_mul(n)
                };
                (sz, n, 2u32)
            }
        };
        let mut h = fnv1a_byte(FNV_INIT, 25);
        h = fnv1a_u32(h, self.hash_of(elem));
        h = fnv1a_u64(h, len_val);
        h = fnv1a_u32(h, ktag);
        self.intern_structural(TyKind::Array { elem, kind }, size, eal, h)
    }

    pub fn mk_struct(&mut self, packed: bool, raw_fields: Vec<(Option<String>, TypeId)>) -> TypeId {
        let mut fields = Vec::with_capacity(raw_fields.len());
        let mut off = 0u64;
        let mut max_align = 0u64;
        let mut undefined = false;
        for (name, ty) in raw_fields {
            let fsz = self.size_of(ty);
            let fal = if packed { 1 } else { self.align_of(ty) };
            if fsz == SIZE_UNDEFINED {
                undefined = true;
            }
            if !packed && fal > 1 {
                off = align_up(off, fal);
            }
            if fal > max_align {
                max_align = fal;
            }
            fields.push(FieldLayout {
                name,
                ty,
                offset: off,
            });
            if !undefined {
                off = off.saturating_add(fsz);
            }
        }
        let align = if packed {
            if fields.is_empty() || (off == 0 && !undefined) {
                0
            } else {
                1
            }
        } else {
            max_align
        };
        let size = if undefined {
            SIZE_UNDEFINED
        } else if !packed && align > 1 {
            align_up(off, align)
        } else {
            off
        };
        let h = self.hash_struct_fields(packed, &fields);
        self.intern_structural(TyKind::Struct { packed, fields }, size, align, h)
    }

    fn hash_struct_fields(&self, packed: bool, fields: &[FieldLayout]) -> u32 {
        let mut h = fnv1a_byte(FNV_INIT, 30);
        h = fnv1a_byte(h, u8::from(packed));
        for f in fields {
            if let Some(n) = &f.name {
                h = fnv1a_str(h, n);
            }
            h = fnv1a_u32(h, self.hash_of(f.ty));
            h = fnv1a_u64(h, f.offset);
        }
        h
    }

    pub fn mk_union(&mut self, raw_fields: Vec<(Option<String>, TypeId)>) -> TypeId {
        let mut fields = Vec::with_capacity(raw_fields.len());
        let mut max_size = 0u64;
        let mut max_align = 0u64;
        let mut undefined = false;
        for (name, ty) in raw_fields {
            let fsz = self.size_of(ty);
            let fal = self.align_of(ty);
            if fsz == SIZE_UNDEFINED {
                undefined = true;
            } else if fsz > max_size {
                max_size = fsz;
            }
            if fal > max_align {
                max_align = fal;
            }
            fields.push(FieldLayout {
                name,
                ty,
                offset: 0,
            });
        }
        let size = if undefined {
            SIZE_UNDEFINED
        } else {
            align_up(max_size, max_align)
        };
        let mut h = fnv1a_byte(FNV_INIT, 33);
        for f in &fields {
            if let Some(n) = &f.name {
                h = fnv1a_str(h, n);
            }
            h = fnv1a_u32(h, self.hash_of(f.ty));
        }
        self.intern_structural(TyKind::Union { fields }, size, max_align, h)
    }

    pub fn mk_tuple(&mut self, elems: Vec<TypeId>) -> TypeId {
        let mut items = Vec::with_capacity(elems.len());
        let mut off = 0u64;
        let mut max_align = 0u64;
        let mut undefined = false;
        for ty in elems {
            let fsz = self.size_of(ty);
            let fal = self.align_of(ty);
            if fsz == SIZE_UNDEFINED {
                undefined = true;
            }
            if fal > 1 {
                off = align_up(off, fal);
            }
            if fal > max_align {
                max_align = fal;
            }
            items.push(TupleElem { ty, offset: off });
            if !undefined {
                off = off.saturating_add(fsz);
            }
        }
        let size = if undefined {
            SIZE_UNDEFINED
        } else {
            align_up(off, max_align)
        };
        let mut h = fnv1a_byte(FNV_INIT, 32);
        for it in &items {
            h = fnv1a_u32(h, self.hash_of(it.ty));
        }
        self.intern_structural(TyKind::Tuple(items), size, max_align, h)
    }

    pub fn mk_tagged(&mut self, raw_members: Vec<TypeId>) -> TypeId {
        let mut flat = Vec::new();
        for m in raw_members {
            self.flatten_tagged_into(m, &mut flat);
        }
        flat.sort_by_key(|&id| (self.hash_of(id), id.0));
        flat.dedup();
        if flat.len() == 1 {
            return flat[0];
        }
        let mut max_payload_align = 0u64;
        let mut max_end = 0u64;
        let mut max_payload_size = 0u64;
        let mut undefined = false;
        for &m in &flat {
            let sz = self.size_of(m);
            let al = self.align_of(m);
            if sz == SIZE_UNDEFINED {
                undefined = true;
            } else {
                if sz > max_payload_size {
                    max_payload_size = sz;
                }
                let end = align_up(4, al.max(1)).saturating_add(sz);
                if end > max_end {
                    max_end = end;
                }
            }
            if al > max_payload_align {
                max_payload_align = al;
            }
        }
        let align = max_payload_align.max(4);
        let size = if undefined {
            SIZE_UNDEFINED
        } else if max_payload_size == 0 {
            4
        } else {
            align_up(max_end, align)
        };
        let mut h = fnv1a_byte(FNV_INIT, 31);
        for &m in &flat {
            h = fnv1a_u32(h, self.hash_of(m));
        }
        self.intern_structural(TyKind::Tagged(flat), size, align, h)
    }

    fn flatten_tagged_into(&self, ty: TypeId, out: &mut Vec<TypeId>) {
        if let TyKind::Tagged(members) = &self.get(ty).kind {
            for &m in members {
                self.flatten_tagged_into(m, out);
            }
        } else {
            out.push(ty);
        }
    }

    pub fn mk_func(&mut self, sig: FuncSig) -> TypeId {
        let mut h = fnv1a_byte(FNV_INIT, 27);
        h = fnv1a_u32(h, self.hash_of(sig.result));
        h = fnv1a_byte(h, sig.variadism as u8);
        for p in &sig.params {
            h = fnv1a_u32(h, self.hash_of(p.ty));
            if let Some(ref dv) = p.default_val {
                h = hash_const_val(h, dv);
            }
        }
        self.intern_structural(TyKind::Func(sig), SIZE_UNDEFINED, 0, h)
    }

    pub fn mk_iconst(&mut self, min: i128, max: i128) -> TypeId {
        let id = self.entries.len() as u32;
        self.push(TyEntry {
            kind: TyKind::IconConst { min, max },
            size: 0,
            align: 0,
            hash: fnv1a_u32(fnv1a_byte(FNV_INIT, 36), id),
        })
    }

    pub fn mk_fconst(&mut self) -> TypeId {
        let id = self.entries.len() as u32;
        self.push(TyEntry {
            kind: TyKind::Fconst,
            size: 0,
            align: 0,
            hash: fnv1a_u32(fnv1a_byte(FNV_INIT, 35), id),
        })
    }

    pub fn mk_rconst(&mut self, ch: u32) -> TypeId {
        let id = self.entries.len() as u32;
        self.push(TyEntry {
            kind: TyKind::Rconst(ch),
            size: 0,
            align: 0,
            hash: fnv1a_u32(fnv1a_byte(FNV_INIT, 37), id),
        })
    }

    pub fn strip_error(&self, mut ty: TypeId) -> TypeId {
        while let TyKind::Error(inner) = self.get(ty).kind {
            ty = inner;
        }
        ty
    }

    pub fn dealias(&self, mut ty: TypeId) -> TypeId {
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > 128 {
                return TypeId::INVALID;
            }
            match self.get(ty).kind {
                TyKind::Error(inner) => ty = inner,
                TyKind::Alias {
                    target: Some(inner),
                    ..
                } => ty = inner,
                _ => return ty,
            }
        }
    }

    pub fn dealias_keep_error(&self, mut ty: TypeId) -> TypeId {
        let mut guard = 0;
        while let TyKind::Alias {
            target: Some(inner),
            ..
        } = self.get(ty).kind
        {
            guard += 1;
            if guard > 128 {
                return TypeId::INVALID;
            }
            ty = inner;
        }
        ty
    }

    pub fn is_error(&self, ty: TypeId) -> bool {
        let d = self.dealias_keep_error(ty);
        matches!(self.get(d).kind, TyKind::Error(_)) || self.dealias(d) == TypeId::NOMEM
    }

    pub fn is_flexible(&self, ty: TypeId) -> bool {
        matches!(
            self.get(ty).kind,
            TyKind::IconConst { .. } | TyKind::Fconst | TyKind::Rconst(_)
        )
    }

    pub fn is_integer(&self, ty: TypeId) -> bool {
        match self.get(self.dealias(ty)).kind {
            TyKind::Prim(
                PrimType::I8
                | PrimType::I16
                | PrimType::I32
                | PrimType::I64
                | PrimType::Int
                | PrimType::U8
                | PrimType::U16
                | PrimType::U32
                | PrimType::U64
                | PrimType::Uint
                | PrimType::Size
                | PrimType::Uintptr,
            )
            | TyKind::IconConst { .. } => true,
            TyKind::Enum { storage, .. } => self.is_integer(storage),
            _ => false,
        }
    }

    /// The mask taken of a shift amount: a value of up to 32 bits is shifted
    /// at 32 bits and others, flexible constants included, at 64, by the
    /// amount modulo that width, the implementation-defined result of an
    /// amount at or past the type's width (6.7.39.3, 6.7.39.4).
    pub(crate) fn shift_mask(&self, ty: TypeId) -> u32 {
        match self.size_of(self.enum_storage(ty)) {
            1..=4 => 31,
            _ => 63,
        }
    }

    pub fn is_signed(&self, ty: TypeId) -> bool {
        match self.get(self.dealias(ty)).kind {
            TyKind::Prim(
                PrimType::I8 | PrimType::I16 | PrimType::I32 | PrimType::I64 | PrimType::Int,
            ) => true,
            TyKind::Enum { storage, .. } => self.is_signed(storage),
            TyKind::IconConst { min, .. } => min < 0,
            _ => false,
        }
    }

    pub fn is_float(&self, ty: TypeId) -> bool {
        matches!(
            self.get(self.dealias(ty)).kind,
            TyKind::Prim(PrimType::F32 | PrimType::F64) | TyKind::Fconst
        )
    }

    pub fn is_numeric(&self, ty: TypeId) -> bool {
        self.is_integer(ty) || self.is_float(ty)
    }

    /// Whether the arithmetic or logical `op` applies to `ty`: a logical one to
    /// bool, `%`, a bitwise one, or a shift to an integer, and `+ - * /` to a
    /// number (6.7.37-6.7.43); a comparison is not one of them.
    pub(crate) fn arith_applies(&self, op: BinOp, ty: TypeId) -> bool {
        match op {
            BinOp::Land | BinOp::Lor | BinOp::Lxor => self.dealias(ty) == TypeId::BOOL,
            BinOp::Mod | BinOp::Band | BinOp::Bor | BinOp::Bxor | BinOp::Shl | BinOp::Shr => {
                self.is_integer(ty)
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => self.is_numeric(ty),
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => false,
        }
    }

    pub fn is_enum(&self, ty: TypeId) -> bool {
        matches!(self.get(self.dealias(ty)).kind, TyKind::Enum { .. })
    }

    pub fn is_tagged(&self, ty: TypeId) -> bool {
        matches!(self.get(self.dealias(ty)).kind, TyKind::Tagged(_))
    }

    pub fn enum_storage(&self, ty: TypeId) -> TypeId {
        match self.get(self.dealias(ty)).kind {
            TyKind::Enum { storage, .. } => storage,
            _ => self.dealias(ty),
        }
    }

    pub fn int_bounds(&self, ty: TypeId) -> Option<(i128, i128)> {
        let d = self.enum_storage(ty);
        Some(match self.get(d).kind {
            TyKind::Prim(PrimType::I8) => (i8::MIN as i128, i8::MAX as i128),
            TyKind::Prim(PrimType::I16) => (i16::MIN as i128, i16::MAX as i128),
            TyKind::Prim(PrimType::I32 | PrimType::Int) => (i32::MIN as i128, i32::MAX as i128),
            TyKind::Prim(PrimType::I64) => (i64::MIN as i128, i64::MAX as i128),
            TyKind::Prim(PrimType::U8) => (0, u8::MAX as i128),
            TyKind::Prim(PrimType::U16) => (0, u16::MAX as i128),
            TyKind::Prim(PrimType::U32 | PrimType::Uint | PrimType::Rune) => (0, u32::MAX as i128),
            TyKind::Prim(PrimType::U64) => (0, u64::MAX as i128),
            TyKind::Prim(PrimType::Size | PrimType::Uintptr) => {
                let max = if self.ptr_size == 4 {
                    u32::MAX as i128
                } else {
                    u64::MAX as i128
                };
                (0, max)
            }
            _ => return None,
        })
    }

    pub fn default_concrete(&self, ty: TypeId) -> TypeId {
        match self.get(ty).kind {
            TyKind::IconConst { min, max } => {
                if min >= i32::MIN as i128 && max <= i32::MAX as i128 {
                    TypeId::INT
                } else if min >= i64::MIN as i128 && max <= i64::MAX as i128 {
                    TypeId::I64
                } else {
                    TypeId::U64
                }
            }
            TyKind::Fconst => TypeId::F64,
            TyKind::Rconst(_) => TypeId::RUNE,
            _ => ty,
        }
    }

    /// Look up field `name` in struct/union `ty`, descending into embedded
    /// anonymous fields and accumulating byte offset.
    pub fn find_field(&self, ty: TypeId, name: &str) -> Option<(u64, TypeId)> {
        self.find_field_rec(ty, name, 0)
    }

    fn find_field_rec(&self, ty: TypeId, name: &str, depth: u32) -> Option<(u64, TypeId)> {
        if depth > crate::hare::parse::depth_limit() {
            return None;
        }
        let fields = match &self.get(self.dealias(ty)).kind {
            TyKind::Struct { fields, .. } | TyKind::Union { fields } => fields,
            _ => return None,
        };
        for f in fields {
            match &f.name {
                Some(n) if n == name => return Some((f.offset, f.ty)),
                None => {
                    if let Some((sub_off, sub_ty)) = self.find_field_rec(f.ty, name, depth + 1) {
                        return Some((f.offset.saturating_add(sub_off), sub_ty));
                    }
                }
                _ => {}
            }
        }
        None
    }

    pub fn struct_subtype(&self, to: TypeId, from: TypeId) -> bool {
        self.struct_subtype_rec(to, from, 0)
    }

    fn struct_subtype_rec(&self, to: TypeId, from: TypeId, depth: u32) -> bool {
        if depth > crate::hare::parse::depth_limit() {
            return false;
        }
        let d = self.dealias(from);
        let TyKind::Struct { fields, .. } = &self.get(d).kind else {
            return false;
        };
        let Some(first) = fields.first() else {
            return false;
        };
        if first.offset != 0 {
            return false;
        }
        let fty = self.strip_error(first.ty);
        let t = self.strip_error(to);
        fty == t || self.struct_subtype_rec(t, fty, depth + 1)
    }

    /// The members of `case` when it is a tagged union not a member of `tagged`.
    pub fn union_case_members(&self, tagged: TypeId, case: TypeId) -> Option<Vec<TypeId>> {
        if self.tagged_direct_member(tagged, case).is_some() {
            return None;
        }
        match &self.get(self.dealias(case)).kind {
            TyKind::Tagged(members) => Some(members.clone()),
            _ => None,
        }
    }

    /// Whether `ty` is a tagged union holding one of `wanted` at any depth.
    pub fn tagged_holds_any(&self, ty: TypeId, wanted: &[TypeId]) -> bool {
        let TyKind::Tagged(members) = &self.get(self.dealias(ty)).kind else {
            return false;
        };
        (members.iter()).any(|&m| wanted.contains(&m) || self.tagged_holds_any(m, wanted))
    }

    pub fn tagged_payload_offset(&self, member: TypeId) -> u64 {
        let al = self.align_of(member).max(1);
        align_up(4, al)
    }

    pub fn tagged_subset_compat(&self, superset: TypeId, subset: TypeId) -> bool {
        let (TyKind::Tagged(sup), TyKind::Tagged(sub)) = (
            &self.get(self.dealias(superset)).kind,
            &self.get(self.dealias(subset)).kind,
        ) else {
            return false;
        };
        sub.iter().all(|m| sup.contains(m))
    }

    /// Return the direct member of `tagged` matching `target` (exact match first,
    /// then unambiguous error-stripped match without conflating `void` and `!void`).
    pub fn tagged_direct_member(&self, tagged: TypeId, target: TypeId) -> Option<TypeId> {
        let TyKind::Tagged(members) = &self.get(self.dealias(tagged)).kind else {
            return None;
        };
        if let Some(&m) = members.iter().find(|&&m| m == target) {
            return Some(m);
        }
        let mut found = None;
        let st = self.strip_error(target);
        for &m in members {
            let sm = self.strip_error(m);
            if sm == st && (sm != TypeId::VOID || self.is_error(m) == self.is_error(target)) {
                if found.is_some() {
                    return None;
                }
                found = Some(m);
            }
        }
        found
    }

    /// The member of `tagged` a value of type `subtype` is stored as: the
    /// member itself, the one member equal to it without the error flag, or the
    /// one member it is assignable to (spec 6.7.47.9), for a flexible
    /// constant assignable to several the one its default type selects.
    pub fn tagged_select_subtype(&self, tagged: TypeId, subtype: TypeId) -> Option<TypeId> {
        let TyKind::Tagged(members) = &self.get(self.dealias(tagged)).kind else {
            return None;
        };
        if let Some(m) = self.tagged_direct_member(tagged, subtype) {
            return Some(m);
        }
        let mut assignable = members.iter().filter(|&&m| self.is_assignable(m, subtype));
        match (assignable.next(), assignable.next()) {
            (Some(&m), None) => Some(m),
            (Some(_), Some(_)) if self.is_flexible(subtype) => {
                let def = self.default_concrete(subtype);
                self.tagged_select_subtype(tagged, def)
            }
            _ => None,
        }
    }

    /// What the type test or match case `target` selects in `tagged`
    /// (specification 6.7.36.14, 6.7.46.3): a direct member, a subset tagged
    /// union, the member `target` equals when both are dealiased, or the
    /// member that is a tagged union within which `target` selects. `None`
    /// when it selects no member or two, which makes the test invalid.
    pub fn tagged_case_select(&self, tagged: TypeId, target: TypeId) -> Option<TagSelect> {
        self.tagged_case_select_rec(tagged, target, 0)
    }

    fn tagged_case_select_rec(
        &self,
        tagged: TypeId,
        target: TypeId,
        depth: u32,
    ) -> Option<TagSelect> {
        if depth > crate::hare::parse::depth_limit() {
            return None;
        }
        if let Some(m) = self.tagged_direct_member(tagged, target) {
            return Some(TagSelect::Member(m));
        }
        let td = self.dealias(target);
        if self.tagged_subset_compat(tagged, target)
            && let TyKind::Tagged(members) = &self.get(td).kind
        {
            return Some(TagSelect::Subset(members.clone()));
        }
        let TyKind::Tagged(members) = &self.get(self.dealias(tagged)).kind else {
            return None;
        };
        let mut found = None;
        for &m in members {
            let md = self.dealias(m);
            let hit = if md == td {
                let void_err = self.strip_error(m) == TypeId::VOID
                    && self.is_error(m) != self.is_error(target);
                (!void_err).then_some(TagSelect::Member(m))
            } else {
                let nested = matches!(self.get(md).kind, TyKind::Tagged(_));
                (nested && self.tagged_case_select_rec(m, target, depth + 1).is_some())
                    .then_some(TagSelect::Within(m))
            };
            if hit.is_some() && found.is_some() {
                return None;
            }
            found = found.or(hit);
        }
        found
    }

    /// The first type of `tagged` that no type in `cases` selects: a member,
    /// or one of the members of a member that is itself a tagged union.
    pub fn tagged_uncovered(&self, tagged: TypeId, cases: &[TypeId]) -> Option<TypeId> {
        let TyKind::Tagged(members) = &self.get(self.dealias(tagged)).kind else {
            return None;
        };
        for &m in members {
            let mut within = Vec::new();
            let mut whole = false;
            for &c in cases {
                match self.tagged_case_select(tagged, c) {
                    Some(TagSelect::Member(s)) => whole |= s == m,
                    Some(TagSelect::Subset(ss)) => whole |= ss.contains(&m),
                    Some(TagSelect::Within(s)) if s == m => within.push(c),
                    Some(TagSelect::Within(_)) | None => {}
                }
            }
            if whole {
                continue;
            }
            if within.is_empty() {
                return Some(m);
            }
            if let Some(u) = self.tagged_uncovered(m, &within) {
                return Some(u);
            }
        }
        None
    }

    /// What a type test, assertion, or match case of `target` reaches in a tagged
    /// union `from` or in the tagged union a pointer `from` refers to.
    pub fn test_path(&self, from: TypeId, target: TypeId) -> Option<TagPath> {
        match self.get(self.dealias(from)).kind {
            TyKind::Tagged(_) => self.tag_path(from, target),
            TyKind::Pointer { referent, .. }
                if self.is_tagged(referent) && self.dealias(target) != TypeId::NULL =>
            {
                let want = self.pointer_case_referent(target);
                let same = self.dealias(want) == self.dealias(referent);
                if same {
                    None
                } else {
                    self.tag_path(referent, want)
                }
            }
            _ => None,
        }
    }

    /// What `target` reaches in `tagged` (`tagged_case_select`).
    pub fn tag_path(&self, tagged: TypeId, target: TypeId) -> Option<TagPath> {
        if let Some(wanted) = self.union_case_members(tagged, target) {
            return Some(TagPath::Any(self.case_paths(tagged, &wanted)));
        }
        match self.tagged_case_select(tagged, target)? {
            TagSelect::Member(m) => Some(TagPath::Member(m)),
            TagSelect::Within(m) => Some(TagPath::Within(m, Box::new(self.tag_path(m, target)?))),
            TagSelect::Subset(ms) => Some(TagPath::Any(self.case_paths(tagged, &ms))),
        }
    }

    /// The members of `tagged` that are or hold one of `wanted`, in its order.
    fn case_paths(&self, tagged: TypeId, wanted: &[TypeId]) -> Vec<CaseMember> {
        let TyKind::Tagged(level) = &self.get(self.dealias(tagged)).kind else {
            return Vec::new();
        };
        let path = |m| {
            if wanted.contains(&m) {
                Some(CaseMember::Is(m))
            } else if self.tagged_holds_any(m, wanted) {
                Some(CaseMember::Holds(m, self.case_paths(m, wanted)))
            } else {
                None
            }
        };
        level.iter().filter_map(|&m| path(m)).collect()
    }

    /// The type a match case on a pointer to a tagged union selects in the
    /// referent: the referent of a pointer case, or the zero-sized case type.
    pub fn pointer_case_referent(&self, case: TypeId) -> TypeId {
        match self.get(self.dealias(case)).kind {
            TyKind::Pointer { referent, .. } => referent,
            _ => case,
        }
    }

    pub fn is_assignable(&self, to_orig: TypeId, from_orig: TypeId) -> bool {
        let to_is_tagged = matches!(self.get(self.dealias(to_orig)).kind, TyKind::Tagged(_));
        let (to, from) = if to_is_tagged {
            (self.strip_error(to_orig), self.strip_error(from_orig))
        } else {
            (self.dealias(to_orig), self.dealias(from_orig))
        };
        if to == from && to != TypeId::VOID {
            return true;
        }
        if matches!(from, TypeId::INVALID | TypeId::NEVER | TypeId::UNDEFINED) {
            return true;
        }
        if matches!(to, TypeId::INVALID | TypeId::UNDEFINED) {
            return true;
        }
        if self.is_flexible(from) {
            return self.flexible_fits(to_orig, from_orig);
        }
        if self.is_flexible(to) {
            return self.flexible_fits(from_orig, to_orig);
        }
        match self.get(to).kind {
            TyKind::Prim(
                PrimType::I8 | PrimType::I16 | PrimType::I32 | PrimType::I64 | PrimType::Int,
            ) => {
                self.is_integer(from)
                    && self.is_signed(from)
                    && self.size_of(to) >= self.size_of(from)
            }
            TyKind::Prim(
                PrimType::U8
                | PrimType::U16
                | PrimType::U32
                | PrimType::U64
                | PrimType::Uint
                | PrimType::Size,
            ) => {
                self.is_integer(from)
                    && !self.is_signed(from)
                    && self.size_of(to) >= self.size_of(from)
            }
            TyKind::Prim(PrimType::F64) => self.is_float(from),
            TyKind::Prim(PrimType::Rune) => self.enum_storage(from) == TypeId::RUNE,
            TyKind::Prim(PrimType::Void) => {
                to == from && self.is_error(to_orig) == self.is_error(from_orig)
            }
            TyKind::Pointer {
                nullable: to_null,
                referent: to_ref,
            } => self.pointer_assignable(to_null, to_ref, from),
            TyKind::Slice(to_elem) => self.slice_assignable(to_elem, from),
            TyKind::Array {
                elem: to_elem,
                kind: to_kind,
            } => self.array_assignable(to_elem, to_kind, from),
            TyKind::Tagged(_) => {
                self.tagged_select_subtype(to_orig, from_orig).is_some()
                    || self.tagged_subset_compat(to_orig, from_orig)
            }
            TyKind::Alias {
                target: Some(t), ..
            } => self.is_assignable(t, from_orig),
            _ => false,
        }
    }

    fn pointer_assignable(&self, to_null: bool, to_ref: TypeId, from: TypeId) -> bool {
        let to_sec = self.strip_error(to_ref);
        match self.get(from).kind {
            TyKind::Prim(PrimType::Null) => to_null,
            TyKind::Pointer {
                nullable: from_null,
                referent: from_ref,
            } => {
                if from_null && !to_null {
                    return false;
                }
                let from_sec = self.strip_error(from_ref);
                if self.struct_subtype(to_sec, from_sec) {
                    return true;
                }
                if to_sec == TypeId::OPAQUE {
                    return true;
                }
                if let (
                    &TyKind::Array { elem: te, kind: tk },
                    &TyKind::Array { elem: fe, kind: fk },
                ) = (
                    &self.get(self.dealias(to_sec)).kind,
                    &self.get(self.dealias(from_sec)).kind,
                ) {
                    let elem_ok = self.strip_error(te) == self.strip_error(fe);
                    let len_ok = match (tk, fk) {
                        (ArrayKind::Unbounded, _) => true,
                        (ArrayKind::Bounded(tn), ArrayKind::Bounded(fn_)) => tn == fn_,
                        (ArrayKind::Bounded(tn), ArrayKind::Expandable(fn_)) => tn >= fn_,
                        _ => false,
                    };
                    return elem_ok && len_ok;
                }
                to_sec == from_sec
            }
            _ => false,
        }
    }

    fn slice_assignable(&self, to_elem: TypeId, mut from: TypeId) -> bool {
        if let TyKind::Pointer {
            nullable: false,
            referent,
        } = self.get(from).kind
        {
            let inner = self.dealias(referent);
            if matches!(self.get(inner).kind, TyKind::Array { .. }) {
                from = inner;
            } else {
                return false;
            }
        }
        let from_elem = match self.get(from).kind {
            TyKind::Slice(e) => e,
            TyKind::Array {
                elem,
                kind: ArrayKind::Bounded(_) | ArrayKind::Expandable(_),
            } => elem,
            _ => return false,
        };
        let te = self.strip_error(to_elem);
        let fe = self.strip_error(from_elem);
        te == TypeId::OPAQUE || te == fe || (self.is_flexible(fe) && self.flexible_fits(te, fe))
    }

    fn array_assignable(&self, to_elem: TypeId, to_kind: ArrayKind, from: TypeId) -> bool {
        let TyKind::Array {
            elem: from_elem,
            kind: from_kind,
        } = self.get(from).kind
        else {
            return false;
        };
        let same_elem = to_elem == from_elem
            || (self.is_flexible(from_elem) && self.flexible_fits(to_elem, from_elem));
        if !same_elem {
            return false;
        }
        match (to_kind, from_kind) {
            (ArrayKind::Bounded(tn), ArrayKind::Expandable(fn_)) => tn >= fn_,
            (ArrayKind::Bounded(tn), ArrayKind::Bounded(fn_)) => tn == fn_,
            _ => false,
        }
    }

    pub fn flexible_fits(&self, target: TypeId, flex: TypeId) -> bool {
        let td = self.dealias(target);
        if matches!(self.get(td).kind, TyKind::Tagged(_)) {
            return self.tagged_select_subtype(target, flex).is_some();
        }
        match self.get(flex).kind {
            TyKind::IconConst { min, max } => {
                if let TyKind::IconConst { .. } = self.get(td).kind {
                    return true;
                }
                if self.is_integer(td)
                    && let Some((_, hi)) = self.int_bounds(td)
                {
                    let bits = self.size_of(td) * 8;
                    let signed_lo = if bits >= 64 {
                        i64::MIN as i128
                    } else {
                        -(1i128 << (bits - 1))
                    };
                    return min >= signed_lo && max <= hi;
                }
                false
            }
            TyKind::Fconst => self.is_float(td),
            TyKind::Rconst(ch) => {
                if self.enum_storage(td) == TypeId::RUNE
                    || matches!(self.get(td).kind, TyKind::Rconst(_))
                {
                    return true;
                }
                if self.is_integer(td)
                    && let Some((lo, hi)) = self.int_bounds(td)
                {
                    let v = ch as i128;
                    return v >= lo && v <= hi;
                }
                false
            }
            _ => false,
        }
    }

    /// How `from` casts to `to` when either is a tagged union (specification
    /// 6.7.36.7): into the member of `to` that `from` selects, out of the member
    /// of `from` that `to` selects, or between tagged unions one of whose member
    /// sets holds the other.
    pub fn tagged_cast(&self, to: TypeId, from: TypeId) -> Option<TagConv> {
        if self.is_tagged(to)
            && let Some(m) = self.tagged_select_subtype(to, from)
        {
            return Some(TagConv::Into(m));
        }
        if self.is_tagged(from)
            && let Some(m) = self.tagged_select_subtype(from, to)
        {
            return Some(TagConv::OutOf(m));
        }
        if self.tagged_subset_compat(to, from) {
            return Some(TagConv::Widen);
        }
        self.tagged_subset_compat(from, to)
            .then_some(TagConv::Narrow)
    }

    /// What each member of `from` becomes in `to`, a tagged union or not, under the
    /// result type reduction (6.10): itself, or the nullable pointer that removed it.
    pub fn reduced_members(&self, from: TypeId, to: TypeId) -> Vec<(TypeId, Option<TypeId>)> {
        let members = |t: TypeId| match &self.get(self.dealias(t)).kind {
            TyKind::Tagged(ms) => ms.clone(),
            _ => alloc::vec![self.dealias(t)],
        };
        let widens = |m: TypeId, t: TypeId| {
            matches!(
                (&self.get(m).kind, &self.get(t).kind),
                (
                    TyKind::Pointer { referent: a, nullable: false },
                    TyKind::Pointer { referent: b, nullable: true },
                ) if a == b
            )
        };
        let targets = members(to);
        let find = |hit: &dyn Fn(TypeId) -> bool| targets.iter().copied().find(|&t| hit(t));
        let image = |m| find(&|t| t == m).or_else(|| find(&|t| widens(m, t)));
        members(from).into_iter().map(|m| (m, image(m))).collect()
    }

    pub fn is_castable(&self, to_orig: TypeId, from_orig: TypeId) -> Option<TypeId> {
        if matches!(to_orig, TypeId::INVALID | TypeId::UNDEFINED) {
            return Some(to_orig);
        }
        let to_d = self.dealias(to_orig);
        let from_d = self.dealias(from_orig);
        if matches!(self.get(from_d).kind, TyKind::Tagged(_))
            || matches!(self.get(to_d).kind, TyKind::Tagged(_))
        {
            return self.tagged_cast(to_orig, from_orig).map(|c| match c {
                TagConv::Into(m) | TagConv::OutOf(m) => m,
                TagConv::Widen | TagConv::Narrow | TagConv::Remap(_) => to_orig,
            });
        }
        if to_d == from_d {
            return Some(to_orig);
        }
        if self.is_flexible(from_d) {
            return match self.get(from_d).kind {
                TyKind::IconConst { .. } => {
                    if self.is_numeric(to_d) || to_d == TypeId::RUNE || self.is_enum(to_d) {
                        Some(to_orig)
                    } else {
                        None
                    }
                }
                TyKind::Fconst => self.is_numeric(to_d).then_some(to_orig),
                TyKind::Rconst(_) => {
                    (to_d == TypeId::RUNE || self.is_integer(to_d)).then_some(to_orig)
                }
                _ => None,
            };
        }
        let ok = match self.get(from_d).kind {
            TyKind::Prim(
                PrimType::I8
                | PrimType::I16
                | PrimType::I32
                | PrimType::I64
                | PrimType::Int
                | PrimType::U8
                | PrimType::U16
                | PrimType::U32
                | PrimType::U64
                | PrimType::Uint
                | PrimType::Size,
            ) => self.is_numeric(to_d) || to_d == TypeId::RUNE || self.is_enum(to_d),
            TyKind::Prim(PrimType::Rune) => self.is_integer(to_d) || self.is_enum(to_d),
            TyKind::Enum { storage, .. } => {
                if storage == TypeId::RUNE {
                    to_d == TypeId::RUNE || self.is_enum(to_d)
                } else {
                    self.is_integer(to_d) || self.is_enum(to_d)
                }
            }
            TyKind::Prim(PrimType::F32 | PrimType::F64) => self.is_numeric(to_d),
            TyKind::Prim(PrimType::Uintptr) => {
                matches!(
                    self.get(to_d).kind,
                    TyKind::Pointer { .. } | TyKind::Prim(PrimType::Null)
                ) || self.is_numeric(to_d)
                    || self.is_enum(to_d)
            }
            TyKind::Pointer { .. } => matches!(
                self.get(to_d).kind,
                TyKind::Pointer { .. } | TyKind::Prim(PrimType::Null | PrimType::Uintptr)
            ),
            TyKind::Prim(PrimType::Null) => matches!(
                self.get(to_d).kind,
                TyKind::Pointer { .. } | TyKind::Prim(PrimType::Uintptr)
            ),
            TyKind::Slice(_) => match self.get(to_d).kind {
                TyKind::Slice(_) => true,
                TyKind::Pointer { referent, .. } => {
                    matches!(self.get(self.dealias(referent)).kind, TyKind::Array { .. })
                }
                _ => false,
            },
            TyKind::Array { .. } => matches!(
                self.get(to_d).kind,
                TyKind::Array {
                    kind: ArrayKind::Bounded(_),
                    ..
                } | TyKind::Slice(_)
            ),
            _ => false,
        };
        ok.then_some(to_orig)
    }

    pub fn promote_numeric(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        if a == b {
            return Some(a);
        }
        if self.is_flexible(a) || self.is_flexible(b) {
            return self.promote_flexible(a, b);
        }
        let da = self.dealias(a);
        let db = self.dealias(b);
        if da == db {
            let a_alias = matches!(self.get(a).kind, TyKind::Alias { .. });
            let b_alias = matches!(self.get(b).kind, TyKind::Alias { .. });
            if a_alias && b_alias {
                return None;
            }
            if a_alias {
                return Some(a);
            }
            if b_alias {
                return Some(b);
            }
            if matches!(self.get(a).kind, TyKind::Error(_)) {
                return Some(a);
            }
            return Some(b);
        }
        if self.is_enum(db) && da == self.enum_storage(db) {
            return Some(b);
        }
        if self.is_enum(da) && db == self.enum_storage(da) {
            return Some(a);
        }
        let ad = self.enum_storage(a);
        let bd = self.enum_storage(b);
        if ad == bd {
            return Some(if self.is_enum(a) { ad } else { a });
        }
        if self.is_float(ad) && self.is_float(bd) {
            return Some(TypeId::F64);
        }
        if self.is_integer(ad) && self.is_integer(bd) {
            if (ad == TypeId::UINTPTR && bd == TypeId::SIZE)
                || (ad == TypeId::SIZE && bd == TypeId::UINTPTR)
            {
                return Some(TypeId::UINTPTR);
            }
            if ad == TypeId::UINTPTR || bd == TypeId::UINTPTR {
                return None;
            }
            if self.is_signed(ad) != self.is_signed(bd) {
                return None;
            }
            let asz = self.size_of(ad);
            let bsz = self.size_of(bd);
            if asz > bsz {
                return Some(ad);
            }
            if bsz > asz {
                return Some(bd);
            }
            return None;
        }
        if matches!(
            (&self.get(ad).kind, &self.get(bd).kind),
            (
                TyKind::Pointer { .. },
                TyKind::Prim(PrimType::Null | PrimType::Uintptr)
            )
        ) {
            return Some(a);
        }
        if matches!(
            (&self.get(ad).kind, &self.get(bd).kind),
            (
                TyKind::Prim(PrimType::Null | PrimType::Uintptr),
                TyKind::Pointer { .. }
            )
        ) {
            return Some(b);
        }
        if (ad == TypeId::UINTPTR && bd == TypeId::NULL)
            || (ad == TypeId::NULL && bd == TypeId::UINTPTR)
        {
            return Some(TypeId::UINTPTR);
        }
        None
    }

    /// Reduces branch result types into a single Hare type or tagged union.
    pub fn reduce_result(&mut self, raw: &[TypeId]) -> Option<TypeId> {
        if raw.is_empty() {
            return Some(TypeId::NEVER);
        }
        // Flatten any nested tagged unions and drop `never`/`invalid`.
        let mut flat = Vec::new();
        for &t in raw {
            if matches!(t, TypeId::NEVER | TypeId::INVALID) {
                continue;
            }
            self.flatten_tagged_into(t, &mut flat);
        }
        if flat.is_empty() {
            return Some(TypeId::NEVER);
        }
        for t in &mut flat {
            if self.is_flexible(*t) {
                *t = self.default_concrete(*t);
            }
        }
        let mut have_null = false;
        let mut kept: Vec<TypeId> = Vec::new();
        let mut ptr_indices: Vec<usize> = Vec::new();
        for &m in &flat {
            if matches!(m, TypeId::NEVER | TypeId::INVALID) {
                continue;
            }
            if self.dealias(m) == TypeId::NULL {
                have_null = true;
                continue;
            }
            if let TyKind::Pointer { nullable, referent } = self.get(self.dealias(m)).kind {
                let mut merged = false;
                for &idx in &ptr_indices {
                    if kept[idx] == m {
                        merged = true;
                        break;
                    }
                    if kept[idx] == self.dealias(kept[idx])
                        && m == self.dealias(m)
                        && let TyKind::Pointer {
                            nullable: other_null,
                            referent: other_ref,
                        } = self.get(kept[idx]).kind
                        && referent == other_ref
                        && (nullable || other_null)
                    {
                        kept[idx] = self.mk_pointer(referent, true);
                        merged = true;
                        break;
                    }
                }
                if !merged {
                    ptr_indices.push(kept.len());
                    kept.push(m);
                }
            } else {
                kept.push(m);
            }
        }
        if have_null {
            if ptr_indices.len() == 1 {
                let idx = ptr_indices[0];
                if let TyKind::Pointer { referent, .. } = self.get(self.dealias(kept[idx])).kind {
                    kept[idx] = self.mk_pointer(referent, true);
                }
            } else if ptr_indices.is_empty() && kept.is_empty() {
                return Some(TypeId::NULL);
            } else {
                return None;
            }
        }
        if kept.is_empty() {
            return Some(TypeId::NEVER);
        }
        Some(self.mk_tagged(kept))
    }

    pub fn is_unresolved_alias(&self, ty: TypeId) -> bool {
        matches!(self.get(ty).kind, TyKind::Alias { target: None, .. })
    }

    pub fn contains_unresolved_alias(&self, ty: TypeId) -> bool {
        self.contains_unresolved_alias_rec(ty, 0)
    }

    fn contains_unresolved_alias_rec(&self, ty: TypeId, depth: u32) -> bool {
        if depth > crate::hare::parse::depth_limit() {
            return false;
        }
        match &self.get(ty).kind {
            TyKind::Alias { target: None, .. } => true,
            TyKind::Alias {
                target: Some(t), ..
            }
            | TyKind::Error(t)
            | TyKind::Array { elem: t, .. } => self.contains_unresolved_alias_rec(*t, depth + 1),
            TyKind::Tuple(elems) => elems
                .iter()
                .any(|el| self.contains_unresolved_alias_rec(el.ty, depth + 1)),
            TyKind::Tagged(members) => members
                .iter()
                .any(|&m| self.contains_unresolved_alias_rec(m, depth + 1)),
            TyKind::Struct { fields, .. } | TyKind::Union { fields } => fields
                .iter()
                .any(|f| self.contains_unresolved_alias_rec(f.ty, depth + 1)),
            _ => false,
        }
    }

    /// Recomputes layouts of composite types that referenced a pre-allocated alias
    /// before its target was filled in.
    pub fn recompute_layouts(&mut self) {
        let max_iters = self.entries.len().max(1);
        let mut any_hash_changed = false;
        for _ in 0..max_iters {
            let mut changed = false;
            for i in 0..self.entries.len() {
                if self.entries[i].size != SIZE_UNDEFINED {
                    continue;
                }
                let kind = self.entries[i].kind.clone();
                let updated = match kind {
                    TyKind::Alias {
                        target: Some(t), ..
                    } => {
                        let sz = self.size_of(t);
                        let al = self.align_of(t);
                        (sz != SIZE_UNDEFINED).then_some((sz, al))
                    }
                    TyKind::Error(inner) => {
                        let sz = self.size_of(inner);
                        let al = self.align_of(inner);
                        (sz != SIZE_UNDEFINED).then_some((sz, al))
                    }
                    TyKind::Array {
                        elem,
                        kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                    } => {
                        let esz = self.size_of(elem);
                        let eal = self.align_of(elem);
                        if esz != SIZE_UNDEFINED {
                            esz.checked_mul(n)
                                .filter(|&s| s != SIZE_UNDEFINED)
                                .map(|s| (s, eal))
                        } else {
                            None
                        }
                    }
                    TyKind::Tuple(ref elems) => {
                        let mut off = 0u64;
                        let mut max_al = 0u64;
                        let mut ok = true;
                        let mut new_elems = Vec::with_capacity(elems.len());
                        for el in elems {
                            let sz = self.size_of(el.ty);
                            let al = self.align_of(el.ty);
                            if sz == SIZE_UNDEFINED {
                                ok = false;
                                break;
                            }
                            if al > 1 {
                                let Some(aoff) = checked_align_up(off, al) else {
                                    ok = false;
                                    break;
                                };
                                off = aoff;
                            }
                            max_al = max_al.max(al);
                            new_elems.push(TupleElem {
                                ty: el.ty,
                                offset: off,
                            });
                            let Some(next) = off.checked_add(sz).filter(|&s| s != SIZE_UNDEFINED)
                            else {
                                ok = false;
                                break;
                            };
                            off = next;
                        }
                        if ok
                            && let Some(sz) =
                                checked_align_up(off, max_al).filter(|&s| s != SIZE_UNDEFINED)
                        {
                            self.entries[i].kind = TyKind::Tuple(new_elems);
                            Some((sz, max_al))
                        } else {
                            None
                        }
                    }
                    TyKind::Tagged(ref members) => {
                        let mut max_payload_size = 0u64;
                        let mut max_al = 0u64;
                        let mut max_end = 0u64;
                        let mut ok = true;
                        for &m in members {
                            let sz = self.size_of(m);
                            let al = self.align_of(m);
                            if sz == SIZE_UNDEFINED {
                                ok = false;
                                break;
                            }
                            max_payload_size = max_payload_size.max(sz);
                            max_al = max_al.max(al);
                            let Some(end) = checked_align_up(4, al.max(1))
                                .and_then(|p| p.checked_add(sz))
                                .filter(|&s| s != SIZE_UNDEFINED)
                            else {
                                ok = false;
                                break;
                            };
                            max_end = max_end.max(end);
                        }
                        if ok {
                            let align = max_al.max(4);
                            let sz = if max_payload_size == 0 {
                                Some(4)
                            } else {
                                checked_align_up(max_end, align).filter(|&s| s != SIZE_UNDEFINED)
                            };
                            sz.map(|s| (s, align))
                        } else {
                            None
                        }
                    }
                    TyKind::Union { ref fields } => {
                        let mut max_sz = 0u64;
                        let mut max_al = 0u64;
                        let mut ok = true;
                        for f in fields {
                            let sz = self.size_of(f.ty);
                            let al = self.align_of(f.ty);
                            if sz == SIZE_UNDEFINED {
                                ok = false;
                                break;
                            }
                            max_sz = max_sz.max(sz);
                            max_al = max_al.max(al);
                        }
                        if ok {
                            checked_align_up(max_sz, max_al)
                                .filter(|&s| s != SIZE_UNDEFINED)
                                .map(|s| (s, max_al))
                        } else {
                            None
                        }
                    }
                    TyKind::Struct { packed, ref fields } => {
                        let mut off = 0u64;
                        let mut max_al = 0u64;
                        let mut ok = true;
                        let mut new_fields = Vec::with_capacity(fields.len());
                        for (fi, f) in fields.iter().enumerate() {
                            let sz = self.size_of(f.ty);
                            let al = if packed { 1 } else { self.align_of(f.ty) };
                            if sz == SIZE_UNDEFINED && fi + 1 != fields.len() {
                                ok = false;
                                break;
                            }
                            if !packed && al > 1 {
                                let Some(aoff) = checked_align_up(off, al) else {
                                    ok = false;
                                    break;
                                };
                                off = aoff;
                            }
                            max_al = max_al.max(al);
                            new_fields.push(FieldLayout {
                                name: f.name.clone(),
                                ty: f.ty,
                                offset: off,
                            });
                            if sz == SIZE_UNDEFINED {
                                ok = false;
                                break;
                            }
                            let Some(next) = off.checked_add(sz).filter(|&s| s != SIZE_UNDEFINED)
                            else {
                                ok = false;
                                break;
                            };
                            off = next;
                        }
                        if ok {
                            let align = if packed {
                                if new_fields.is_empty() || off == 0 {
                                    0
                                } else {
                                    1
                                }
                            } else {
                                max_al
                            };
                            let sz = if packed || align <= 1 {
                                Some(off)
                            } else {
                                checked_align_up(off, align).filter(|&s| s != SIZE_UNDEFINED)
                            };
                            if let Some(sz) = sz {
                                let new_hash = self.hash_struct_fields(packed, &new_fields);
                                if new_hash != self.entries[i].hash {
                                    self.entries[i].hash = new_hash;
                                    any_hash_changed = true;
                                }
                                self.entries[i].kind = TyKind::Struct {
                                    packed,
                                    fields: new_fields,
                                };
                                Some((sz, align))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some((sz, al)) = updated {
                    self.entries[i].size = sz;
                    self.entries[i].align = al;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        if any_hash_changed {
            self.refresh_structural_hashes();
        }
    }

    fn refresh_structural_hashes(&mut self) {
        let max_iters = self.entries.len().max(1);
        for _ in 0..max_iters {
            let mut changed = false;
            for i in 0..self.entries.len() {
                let new_hash = match &self.entries[i].kind {
                    TyKind::Error(inner) => {
                        fnv1a_u32(fnv1a_byte(FNV_INIT, 38), self.hash_of(*inner))
                    }
                    TyKind::Pointer { nullable, referent } => fnv1a_u32(
                        fnv1a_byte(fnv1a_byte(FNV_INIT, 28), u8::from(*nullable)),
                        self.hash_of(*referent),
                    ),
                    TyKind::Slice(elem) => fnv1a_u32(fnv1a_byte(FNV_INIT, 29), self.hash_of(*elem)),
                    TyKind::Array { elem, kind } => {
                        let (len_val, ktag) = match kind {
                            ArrayKind::Bounded(n) => (*n, 0u32),
                            ArrayKind::Unbounded => (SIZE_UNDEFINED, 1u32),
                            ArrayKind::Expandable(n) => (*n, 2u32),
                        };
                        let mut h = fnv1a_byte(FNV_INIT, 25);
                        h = fnv1a_u32(h, self.hash_of(*elem));
                        h = fnv1a_u64(h, len_val);
                        fnv1a_u32(h, ktag)
                    }
                    TyKind::Struct { packed, fields } => self.hash_struct_fields(*packed, fields),
                    TyKind::Union { fields } => {
                        let mut h = fnv1a_byte(FNV_INIT, 33);
                        for f in fields {
                            if let Some(n) = &f.name {
                                h = fnv1a_str(h, n);
                            }
                            h = fnv1a_u32(h, self.hash_of(f.ty));
                        }
                        h
                    }
                    TyKind::Tuple(items) => {
                        let mut h = fnv1a_byte(FNV_INIT, 32);
                        for it in items {
                            h = fnv1a_u32(h, self.hash_of(it.ty));
                        }
                        h
                    }
                    TyKind::Tagged(members) => {
                        let mut sorted = members.clone();
                        sorted.sort_by_key(|&id| (self.hash_of(id), id.0));
                        let mut h = fnv1a_byte(FNV_INIT, 31);
                        for &m in &sorted {
                            h = fnv1a_u32(h, self.hash_of(m));
                        }
                        if sorted != *members {
                            self.entries[i].kind = TyKind::Tagged(sorted);
                            changed = true;
                        }
                        h
                    }
                    TyKind::Func(sig) => {
                        let mut h = fnv1a_byte(FNV_INIT, 27);
                        h = fnv1a_u32(h, self.hash_of(sig.result));
                        h = fnv1a_byte(h, sig.variadism as u8);
                        for p in &sig.params {
                            h = fnv1a_u32(h, self.hash_of(p.ty));
                            if let Some(ref dv) = p.default_val {
                                h = hash_const_val(h, dv);
                            }
                        }
                        h
                    }
                    _ => self.entries[i].hash,
                };
                if new_hash != self.entries[i].hash {
                    self.entries[i].hash = new_hash;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Returns true if `ty` has undefined alignment (`opaque`, `fn(...)`, `never`).
    pub fn has_undefined_align(&self, ty: TypeId) -> bool {
        let d = self.dealias(ty);
        matches!(
            self.get(d).kind,
            TyKind::Func(_) | TyKind::Prim(PrimType::Opaque | PrimType::Never)
        )
    }

    /// Returns true if computing the byte size of `id` overflows `size` (`usize::MAX`).
    pub fn layout_overflows(&self, id: TypeId) -> bool {
        self.layout_overflows_rec(id, 0)
    }

    fn layout_overflows_rec(&self, id: TypeId, depth: u32) -> bool {
        if depth > crate::hare::parse::depth_limit() {
            return false;
        }
        match &self.get(id).kind {
            TyKind::Alias {
                target: Some(t), ..
            }
            | TyKind::Error(t) => self.layout_overflows_rec(*t, depth + 1),
            TyKind::Array {
                elem,
                kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
            } => {
                let esz = self.size_of(*elem);
                if esz == SIZE_UNDEFINED {
                    return false;
                }
                esz.checked_mul(*n).is_none_or(|s| s == SIZE_UNDEFINED)
            }
            TyKind::Struct { packed, fields } => {
                let mut off = 0u64;
                let mut max_al = if *packed { 1u64 } else { 0u64 };
                for f in fields {
                    let fsz = self.size_of(f.ty);
                    let fal = if *packed { 1 } else { self.align_of(f.ty) };
                    if fsz == SIZE_UNDEFINED {
                        return false;
                    }
                    if !*packed && fal > 1 {
                        let Some(aoff) = checked_align_up(off, fal) else {
                            return true;
                        };
                        off = aoff;
                    }
                    if fal > max_al {
                        max_al = fal;
                    }
                    let Some(next) = off.checked_add(fsz) else {
                        return true;
                    };
                    if next == SIZE_UNDEFINED {
                        return true;
                    }
                    off = next;
                }
                if !*packed && max_al > 1 {
                    checked_align_up(off, max_al).is_none_or(|s| s == SIZE_UNDEFINED)
                } else {
                    false
                }
            }
            TyKind::Union { fields } => {
                let mut max_sz = 0u64;
                let mut max_al = 0u64;
                for f in fields {
                    let fsz = self.size_of(f.ty);
                    let fal = self.align_of(f.ty);
                    if fsz == SIZE_UNDEFINED {
                        return false;
                    }
                    max_sz = max_sz.max(fsz);
                    max_al = max_al.max(fal);
                }
                checked_align_up(max_sz, max_al).is_none_or(|s| s == SIZE_UNDEFINED)
            }
            TyKind::Tuple(elems) => {
                let mut off = 0u64;
                let mut max_al = 0u64;
                for el in elems {
                    let fsz = self.size_of(el.ty);
                    let fal = self.align_of(el.ty);
                    if fsz == SIZE_UNDEFINED {
                        return false;
                    }
                    if fal > 1 {
                        let Some(aoff) = checked_align_up(off, fal) else {
                            return true;
                        };
                        off = aoff;
                    }
                    max_al = max_al.max(fal);
                    let Some(next) = off.checked_add(fsz) else {
                        return true;
                    };
                    if next == SIZE_UNDEFINED {
                        return true;
                    }
                    off = next;
                }
                checked_align_up(off, max_al).is_none_or(|s| s == SIZE_UNDEFINED)
            }
            TyKind::Tagged(members) => {
                let mut max_al = 0u64;
                let mut max_end = 0u64;
                let mut has_payload = false;
                for &m in members {
                    let sz = self.size_of(m);
                    let al = self.align_of(m);
                    if sz == SIZE_UNDEFINED {
                        return false;
                    }
                    if sz > 0 {
                        has_payload = true;
                        let Some(poff) = checked_align_up(4, al.max(1)) else {
                            return true;
                        };
                        let Some(end) = poff.checked_add(sz) else {
                            return true;
                        };
                        if end == SIZE_UNDEFINED {
                            return true;
                        }
                        max_end = max_end.max(end);
                    }
                    max_al = max_al.max(al);
                }
                if !has_payload {
                    return false;
                }
                let align = max_al.max(4);
                checked_align_up(max_end, align).is_none_or(|s| s == SIZE_UNDEFINED)
            }
            _ => false,
        }
    }

    /// Promotes two types where at least one is flexible. Two flexible types of
    /// different storage (`iconst` vs `rconst`) do not promote to each other.
    pub fn promote_flexible(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        if self.is_flexible(a) && self.is_flexible(b) {
            let bounds = match (&self.get(a).kind, &self.get(b).kind) {
                (
                    TyKind::IconConst { min: a0, max: a1 },
                    TyKind::IconConst { min: b0, max: b1 },
                ) => Some(((*a0).min(*b0), (*a1).max(*b1))),
                (TyKind::Fconst, TyKind::Fconst) | (TyKind::Rconst(_), TyKind::Rconst(_)) => {
                    return Some(a);
                }
                _ => return None,
            };
            return bounds.map(|(lo, hi)| self.mk_iconst(lo, hi));
        }
        let (concrete, flex) = if self.is_flexible(a) {
            (b, a)
        } else if self.is_flexible(b) {
            (a, b)
        } else {
            return (a == b).then_some(a);
        };
        if let TyKind::Tagged(ms) = self.get(self.dealias(concrete)).kind.clone() {
            let mut found = None;
            for m in ms {
                if let Some(p) = self.promote_flexible(m, flex) {
                    if found.is_some() {
                        let def = self.default_concrete(flex);
                        return self.is_assignable(concrete, def).then_some(def);
                    }
                    found = Some(p);
                }
            }
            return found;
        }
        self.flexible_fits(concrete, flex).then_some(concrete)
    }

    pub fn format_type(&self, ty: TypeId) -> String {
        match &self.get(ty).kind {
            TyKind::Prim(p) => String::from(p.as_str()),
            TyKind::Alias { ident, .. } | TyKind::Enum { ident, .. } => ident.unparse(),
            TyKind::Error(inner) => alloc::format!("!{}", self.format_type(*inner)),
            TyKind::Pointer { nullable, referent } => {
                if *nullable {
                    alloc::format!("nullable *{}", self.format_type(*referent))
                } else {
                    alloc::format!("*{}", self.format_type(*referent))
                }
            }
            TyKind::Slice(e) => alloc::format!("[]{}", self.format_type(*e)),
            TyKind::Array { elem, kind } => match kind {
                ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => {
                    alloc::format!("[{}]{}", n, self.format_type(*elem))
                }
                ArrayKind::Unbounded => alloc::format!("[*]{}", self.format_type(*elem)),
            },
            TyKind::Struct { .. } => String::from("struct { ... }"),
            TyKind::Union { .. } => String::from("union { ... }"),
            TyKind::Tuple(elems) => {
                let parts: Vec<String> = elems.iter().map(|e| self.format_type(e.ty)).collect();
                alloc::format!("({})", parts.join(", "))
            }
            TyKind::Tagged(members) => {
                let parts: Vec<String> = members.iter().map(|&m| self.format_type(m)).collect();
                alloc::format!("({})", parts.join(" | "))
            }
            TyKind::Func(_) => String::from("fn(...)"),
            TyKind::IconConst { .. } => String::from("iconst"),
            TyKind::Fconst => String::from("fconst"),
            TyKind::Rconst(_) => String::from("rconst"),
            TyKind::Undefined => String::from("@undefined"),
            TyKind::Invalid => String::from("<invalid>"),
        }
    }
}
