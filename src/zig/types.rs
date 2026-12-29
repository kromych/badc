//! Zig type table and target-aware memory layout engine.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::target::{LongDoubleKind, Target};

use super::ast::{ContainerLayout, ExprId, PtrSize};
use super::sema::comptime_val::{ComptimeKey, ComptimeVal, int_eq, no_possible_value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(pub u32);

/// The sentinel of an array or pointer type: a comptime value of its element
/// type, interned by value, so that two sequences whose element types
/// coerce in memory compare their sentinels by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sentinel(u32);

impl Sentinel {
    /// The integer 0, of a string's `[:0]`.
    pub const ZERO: Sentinel = Sentinel(0);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContainerId(pub u32);

impl TypeId {
    pub const VOID: TypeId = TypeId(0);
    pub const NORETURN: TypeId = TypeId(1);
    pub const BOOL: TypeId = TypeId(2);
    pub const TYPE: TypeId = TypeId(3);
    pub const COMPTIME_INT: TypeId = TypeId(4);
    pub const COMPTIME_FLOAT: TypeId = TypeId(5);
    pub const NULL: TypeId = TypeId(6);
    pub const UNDEFINED: TypeId = TypeId(7);
    pub const ENUM_LITERAL: TypeId = TypeId(8);
    pub const ANYERROR: TypeId = TypeId(9);
    pub const ANYOPAQUE: TypeId = TypeId(10);
    pub const U8: TypeId = TypeId(11);
    pub const U16: TypeId = TypeId(12);
    pub const U32: TypeId = TypeId(13);
    pub const U64: TypeId = TypeId(14);
    pub const U128: TypeId = TypeId(15);
    pub const I8: TypeId = TypeId(16);
    pub const I16: TypeId = TypeId(17);
    pub const I32: TypeId = TypeId(18);
    pub const I64: TypeId = TypeId(19);
    pub const I128: TypeId = TypeId(20);
    pub const USIZE: TypeId = TypeId(21);
    pub const ISIZE: TypeId = TypeId(22);
    pub const F16: TypeId = TypeId(23);
    pub const F32: TypeId = TypeId(24);
    pub const F64: TypeId = TypeId(25);
    pub const F128: TypeId = TypeId(26);
    pub const C_CHAR: TypeId = TypeId(27);
    pub const C_SHORT: TypeId = TypeId(28);
    pub const C_USHORT: TypeId = TypeId(29);
    pub const C_INT: TypeId = TypeId(30);
    pub const C_UINT: TypeId = TypeId(31);
    pub const C_LONG: TypeId = TypeId(32);
    pub const C_ULONG: TypeId = TypeId(33);
    pub const C_LONGLONG: TypeId = TypeId(34);
    pub const C_ULONGLONG: TypeId = TypeId(35);
    pub const U0: TypeId = TypeId(36);
    pub const U1: TypeId = TypeId(37);
    /// The type of a generic function's parameter or return value whose
    /// type depends on its comptime arguments (`anytype`, `comptime T: type`).
    pub const GENERIC: TypeId = TypeId(38);
    pub const F80: TypeId = TypeId(39);
    /// C's `long double`: binary64, x87 extended or binary128 by target.
    pub const C_LONGDOUBLE: TypeId = TypeId(40);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CallConvKind {
    Auto,
    C,
    Inline,
    Naked,
    /// `x86_64_win` on a target whose C convention is System V.
    X86_64Win,
    /// `x86_64_sysv` on a target whose C convention is Microsoft x64.
    X86_64Sysv,
}

impl CallConvKind {
    /// The `std.lang.CallingConvention` tag the convention has on `target`.
    pub fn zig_name(self, target: Target) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Inline => "inline",
            Self::Naked => "naked",
            Self::X86_64Win => "x86_64_win",
            Self::X86_64Sysv => "x86_64_sysv",
            Self::C => match target {
                Target::MacOSAarch64 => "aarch64_aapcs_darwin",
                Target::ElfAarch64(_) => "aarch64_aapcs",
                Target::PeAarch64(_) => "aarch64_aapcs_win",
                Target::ElfX64(_) => "x86_64_sysv",
                Target::PeX64(_) => "x86_64_win",
                Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
                    "wasm_mvp"
                }
            },
        }
    }

    /// The convention the tag `name` selects on `target`, when the code
    /// generator lowers it.
    pub fn from_zig_name(target: Target, name: &str) -> Option<Self> {
        Some(match name {
            "auto" => Self::Auto,
            "c" | "C" => Self::C,
            "inline" | "Inline" => Self::Inline,
            "naked" | "Naked" => Self::Naked,
            _ if name == Self::C.zig_name(target) => Self::C,
            "x86_64_win" if matches!(target, Target::ElfX64(_)) => Self::X86_64Win,
            "x86_64_sysv" if matches!(target, Target::PeX64(_)) => Self::X86_64Sysv,
            _ => return None,
        })
    }
}

/// What `&place` takes from a place: its constness, its volatility, whether
/// it is reached through an `allowzero` pointer, an alignment known beyond
/// its type's, and the bits of a host integer it occupies, as Zig's
/// `structFieldPtr` and `elemPtr` derive them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaceAttrs {
    pub is_const: bool,
    pub is_volatile: bool,
    pub is_allowzero: bool,
    pub align: Option<u64>,
    pub packed: Option<PackedOffset>,
}

impl PlaceAttrs {
    /// Those of a constant with its type's alignment.
    pub const CONSTANT: Self = Self {
        is_const: true,
        is_volatile: false,
        is_allowzero: false,
        align: None,
        packed: None,
    };
}

/// Where a bit pointer's child lies in the integer that holds it, Zig's
/// `packed_offset`: `*align(A:bit_offset:host_size) T`, the host size in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackedOffset {
    pub host_size: u16,
    pub bit_offset: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PtrTypeInfo {
    pub size: PtrSize,
    pub is_const: bool,
    pub is_volatile: bool,
    pub is_allowzero: bool,
    pub align: Option<u32>,
    pub sentinel: Option<Sentinel>,
    pub child: TypeId,
    pub packed: Option<PackedOffset>,
}

impl PtrTypeInfo {
    /// The place the pointer points to.
    pub fn pointee(&self) -> PlaceAttrs {
        PlaceAttrs {
            is_const: self.is_const,
            is_volatile: self.is_volatile,
            // A C pointer admits zero, but accessing its pointee requires a nonzero address.
            is_allowzero: self.is_allowzero && self.size != PtrSize::C,
            align: self.align.map(u64::from),
            packed: self.packed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ArrayTypeInfo {
    pub len: u64,
    pub child: TypeId,
    pub sentinel: Option<Sentinel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VectorTypeInfo {
    pub len: u32,
    pub child: TypeId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FnTypeInfo {
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub is_varargs: bool,
    pub callconv: CallConvKind,
    /// The `incoming_stack_alignment` of the convention's options.
    pub stack_align: Option<u64>,
    /// Bit `i` is set when parameter `i` is declared `comptime`, for the first 32.
    pub comptime_params: u32,
    /// Bit `i` is set when parameter `i` is `noalias`, for the first 32.
    pub noalias_params: u32,
}

impl FnTypeInfo {
    /// A function without runtime bits, as in Zig's `fnHasRuntimeBits`.
    pub fn is_generic(&self, types: &TypeTable) -> bool {
        self.comptime_params != 0
            || types.is_comptime_only(self.ret)
            || self
                .params
                .iter()
                .any(|&t| t == TypeId::NORETURN || types.is_comptime_only(t))
    }
}

#[derive(Debug, Clone)]
pub struct StructFieldInfo {
    pub name: String,
    pub ty: TypeId,
    pub is_comptime: bool,
    pub offset: u64,
    pub bit_offset: u32,
    pub bit_width: u32,
    /// The declared `align(N)`; 0 when the field takes its type's.
    pub align: u64,
    pub default_expr: Option<(FileId, ExprId)>,
    pub comptime_val_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub name: String,
    pub layout: ContainerLayout,
    pub backing_ty: Option<TypeId>,
    pub is_tuple: bool,
    pub fields: Vec<StructFieldInfo>,
    pub size: u64,
    pub align: u64,
    pub container_id: Option<ContainerId>,
}

#[derive(Debug, Clone)]
pub struct EnumFieldInfo {
    pub name: String,
    value: ComptimeVal,
}

impl EnumFieldInfo {
    /// A field whose tag value is `value`, a comptime value of the tag type.
    pub fn new(name: String, value: ComptimeVal) -> Self {
        debug_assert!(matches!(
            value,
            ComptimeVal::Int(_) | ComptimeVal::BigInt(_)
        ));
        Self { name, value }
    }

    pub fn value(&self) -> &ComptimeVal {
        &self.value
    }
}

#[derive(Debug, Clone)]
pub struct EnumInfo {
    pub name: String,
    pub backing_ty: TypeId,
    /// Whether the tag type is declared, `enum(T)`, not inferred.
    pub tag_explicit: bool,
    pub fields: Vec<EnumFieldInfo>,
    pub non_exhaustive: bool,
    pub container_id: Option<ContainerId>,
}

#[derive(Debug, Clone)]
pub struct UnionFieldInfo {
    pub name: String,
    pub ty: TypeId,
    /// The declared `align(N)`; 0 when the field takes its type's.
    pub align: u64,
    tag: ComptimeVal,
}

impl UnionFieldInfo {
    /// A field whose tag value is `tag`, a comptime value of the tag type.
    pub fn new(name: String, ty: TypeId, align: u64, tag: ComptimeVal) -> Self {
        debug_assert!(matches!(tag, ComptimeVal::Int(_) | ComptimeVal::BigInt(_)));
        Self {
            name,
            ty,
            align,
            tag,
        }
    }

    pub fn tag(&self) -> &ComptimeVal {
        &self.tag
    }
}

#[derive(Debug, Clone)]
pub struct UnionInfo {
    pub name: String,
    pub layout: ContainerLayout,
    pub tag_ty: Option<TypeId>,
    /// The tag a bare union carries in the safe build modes, as Zig's
    /// safety tag: laid out, set and checked as `tag_ty` is, and not part of
    /// the union's type.
    pub safety_tag: Option<TypeId>,
    /// A packed union's declared backing integer, `packed union(T)`.
    pub backing_ty: Option<TypeId>,
    pub fields: Vec<UnionFieldInfo>,
    /// The offset of the tag, if the union stores one.
    pub tag_offset: Option<u64>,
    pub payload_offset: u64,
    pub size: u64,
    pub align: u64,
    pub container_id: Option<ContainerId>,
}

impl UnionInfo {
    /// The type of the tag: the declared one or the safety tag's.
    pub fn tag_type(&self) -> Option<TypeId> {
        self.tag_ty.or(self.safety_tag)
    }

    /// The tag stored beside the payload, and its offset.
    pub fn stored_tag(&self) -> Option<(TypeId, u64)> {
        self.tag_type().zip(self.tag_offset)
    }

    /// The fields that can be active: those whose type has a value.
    pub fn possible_fields<'a>(
        &'a self,
        types: &'a TypeTable,
    ) -> impl Iterator<Item = &'a UnionFieldInfo> {
        (self.fields.iter()).filter(|f| !no_possible_value(types, f.ty))
    }

    /// The field whose tag value is `v`.
    pub fn field_with_tag(&self, types: &TypeTable, v: &ComptimeVal) -> Option<usize> {
        let ty = types.tag_int_ty(self.tag_type()?);
        (self.fields.iter()).position(|f| int_eq(types, ty, f.tag(), v))
    }
}

impl EnumInfo {
    /// The field whose value is `v`.
    pub fn field_with(&self, types: &TypeTable, v: &ComptimeVal) -> Option<&EnumFieldInfo> {
        (self.fields.iter()).find(|f| int_eq(types, self.backing_ty, f.value(), v))
    }
}

#[derive(Debug, Clone)]
pub enum TypeKind {
    Void,
    NoReturn,
    Bool,
    Type,
    ComptimeInt,
    ComptimeFloat,
    Null,
    Undefined,
    EnumLiteral,
    AnyError,
    AnyOpaque,
    Generic,
    Int {
        signed: bool,
        bits: u16,
    },
    Float {
        bits: u16,
    },
    Pointer(PtrTypeInfo),
    Array(ArrayTypeInfo),
    Vector(VectorTypeInfo),
    Optional(TypeId),
    ErrorSet(Vec<String>),
    ErrorUnion {
        err: TypeId,
        payload: TypeId,
    },
    Fn(FnTypeInfo),
    Struct(Rc<StructInfo>),
    Enum(Rc<EnumInfo>),
    Union(Rc<UnionInfo>),
    Opaque {
        name: String,
        container_id: Option<ContainerId>,
    },
}

#[derive(Debug, Clone)]
pub struct TypeTable {
    pub target: Target,
    types: Vec<TypeKind>,
    int_cache: BTreeMap<(bool, u16), TypeId>,
    ptr_cache: BTreeMap<PtrTypeInfo, TypeId>,
    array_cache: BTreeMap<ArrayTypeInfo, TypeId>,
    vec_cache: BTreeMap<VectorTypeInfo, TypeId>,
    opt_cache: BTreeMap<TypeId, TypeId>,
    err_union_cache: BTreeMap<(TypeId, TypeId), TypeId>,
    err_set_cache: BTreeMap<Vec<String>, TypeId>,
    fn_cache: BTreeMap<FnTypeInfo, TypeId>,
    /// The name of each inferred error set, an error set no other is equal to.
    inferred_names: BTreeMap<TypeId, String>,
    sentinels: Vec<ComptimeVal>,
    sentinel_ids: BTreeMap<ComptimeKey, Sentinel>,
    /// The name of each error, by its code less one.
    pub error_names: Vec<String>,
    /// [`Self::is_comptime_only`] of types whose reachable containers have
    /// their final fields: no later resolution changes these.
    comptime_only_final: BTreeMap<TypeId, bool>,
    /// The containers whose fields are not resolved: nothing sizes them.
    unresolved: BTreeSet<TypeId>,
}

/// Whether `name` is a primitive's, which a declaration may take only as
/// `@"name"`: the names `std.zig.primitives` lists, and `i` or `u` followed
/// by digits.
pub fn is_primitive_name(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "anyerror",
        "anyframe",
        "anyopaque",
        "bool",
        "c_char",
        "c_int",
        "c_long",
        "c_longdouble",
        "c_longlong",
        "c_short",
        "c_uint",
        "c_ulong",
        "c_ulonglong",
        "c_ushort",
        "comptime_float",
        "comptime_int",
        "f128",
        "f16",
        "f32",
        "f64",
        "f80",
        "false",
        "isize",
        "noreturn",
        "null",
        "true",
        "type",
        "undefined",
        "usize",
        "void",
    ];
    let int = name.strip_prefix(['i', 'u']);
    int.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        || NAMES.contains(&name)
}

/// Zig's error for a name of the form of an integer type that names none:
/// `i0`, a width past 65535, or a width with a leading zero.
pub fn int_type_name_error(name: &str) -> Option<String> {
    let rest = name.strip_prefix(['u', 'i'])?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if name == "i0" {
        Some(String::from("signed integer cannot have bit width 0"))
    } else if rest.parse::<u16>().is_err() {
        Some(format!(
            "primitive integer type `{name}` exceeds maximum bit width of 65535"
        ))
    } else if rest.len() > 1 && rest.starts_with('0') {
        Some(format!("primitive integer type `{name}` has leading zero"))
    } else {
        None
    }
}

impl TypeTable {
    pub fn new(target: Target) -> Self {
        let mut tt = Self {
            target,
            types: Vec::new(),
            int_cache: BTreeMap::new(),
            ptr_cache: BTreeMap::new(),
            array_cache: BTreeMap::new(),
            vec_cache: BTreeMap::new(),
            opt_cache: BTreeMap::new(),
            err_union_cache: BTreeMap::new(),
            err_set_cache: BTreeMap::new(),
            fn_cache: BTreeMap::new(),
            inferred_names: BTreeMap::new(),
            sentinels: Vec::new(),
            sentinel_ids: BTreeMap::new(),
            error_names: Vec::new(),
            comptime_only_final: BTreeMap::new(),
            unresolved: BTreeSet::new(),
        };
        tt.intern_sentinel(ComptimeVal::Int(0));
        let push = |tt: &mut Self, k: TypeKind| -> TypeId {
            let id = TypeId(tt.types.len() as u32);
            tt.types.push(k);
            id
        };
        assert_eq!(push(&mut tt, TypeKind::Void), TypeId::VOID);
        assert_eq!(push(&mut tt, TypeKind::NoReturn), TypeId::NORETURN);
        assert_eq!(push(&mut tt, TypeKind::Bool), TypeId::BOOL);
        assert_eq!(push(&mut tt, TypeKind::Type), TypeId::TYPE);
        assert_eq!(push(&mut tt, TypeKind::ComptimeInt), TypeId::COMPTIME_INT);
        assert_eq!(
            push(&mut tt, TypeKind::ComptimeFloat),
            TypeId::COMPTIME_FLOAT
        );
        assert_eq!(push(&mut tt, TypeKind::Null), TypeId::NULL);
        assert_eq!(push(&mut tt, TypeKind::Undefined), TypeId::UNDEFINED);
        assert_eq!(push(&mut tt, TypeKind::EnumLiteral), TypeId::ENUM_LITERAL);
        assert_eq!(push(&mut tt, TypeKind::AnyError), TypeId::ANYERROR);
        assert_eq!(push(&mut tt, TypeKind::AnyOpaque), TypeId::ANYOPAQUE);

        let reg_int = |tt: &mut Self, signed: bool, bits: u16, expected: TypeId| {
            let id = TypeId(tt.types.len() as u32);
            assert_eq!(id, expected);
            tt.types.push(TypeKind::Int { signed, bits });
            tt.int_cache.insert((signed, bits), id);
        };
        reg_int(&mut tt, false, 8, TypeId::U8);
        reg_int(&mut tt, false, 16, TypeId::U16);
        reg_int(&mut tt, false, 32, TypeId::U32);
        reg_int(&mut tt, false, 64, TypeId::U64);
        reg_int(&mut tt, false, 128, TypeId::U128);
        reg_int(&mut tt, true, 8, TypeId::I8);
        reg_int(&mut tt, true, 16, TypeId::I16);
        reg_int(&mut tt, true, 32, TypeId::I32);
        reg_int(&mut tt, true, 64, TypeId::I64);
        reg_int(&mut tt, true, 128, TypeId::I128);
        let ptr_bits = (target.ptr_width_bytes() * 8) as u16;
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: false,
                    bits: ptr_bits
                }
            ),
            TypeId::USIZE
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: true,
                    bits: ptr_bits
                }
            ),
            TypeId::ISIZE
        );
        assert_eq!(push(&mut tt, TypeKind::Float { bits: 16 }), TypeId::F16);
        assert_eq!(push(&mut tt, TypeKind::Float { bits: 32 }), TypeId::F32);
        assert_eq!(push(&mut tt, TypeKind::Float { bits: 64 }), TypeId::F64);
        assert_eq!(push(&mut tt, TypeKind::Float { bits: 128 }), TypeId::F128);

        let c_long_bits = (target.long_width_bytes() * 8) as u16;
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: true,
                    bits: 8
                }
            ),
            TypeId::C_CHAR
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: true,
                    bits: 16
                }
            ),
            TypeId::C_SHORT
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: false,
                    bits: 16
                }
            ),
            TypeId::C_USHORT
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: true,
                    bits: 32
                }
            ),
            TypeId::C_INT
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: false,
                    bits: 32
                }
            ),
            TypeId::C_UINT
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: true,
                    bits: c_long_bits
                }
            ),
            TypeId::C_LONG
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: false,
                    bits: c_long_bits
                }
            ),
            TypeId::C_ULONG
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: true,
                    bits: 64
                }
            ),
            TypeId::C_LONGLONG
        );
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Int {
                    signed: false,
                    bits: 64
                }
            ),
            TypeId::C_ULONGLONG
        );
        reg_int(&mut tt, false, 0, TypeId::U0);
        reg_int(&mut tt, false, 1, TypeId::U1);
        assert_eq!(push(&mut tt, TypeKind::Generic), TypeId::GENERIC);
        assert_eq!(push(&mut tt, TypeKind::Float { bits: 80 }), TypeId::F80);
        let long_double_bits = match target.long_double() {
            LongDoubleKind::F64 => 64,
            LongDoubleKind::X87 => 80,
            LongDoubleKind::Binary128 => 128,
        };
        assert_eq!(
            push(
                &mut tt,
                TypeKind::Float {
                    bits: long_double_bits
                }
            ),
            TypeId::C_LONGDOUBLE
        );
        tt
    }

    pub fn len(&self) -> usize {
        self.types.len()
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    pub fn get(&self, id: TypeId) -> &TypeKind {
        &self.types[id.0 as usize]
    }

    pub fn get_mut(&mut self, id: TypeId) -> &mut TypeKind {
        &mut self.types[id.0 as usize]
    }

    pub fn intern_int(&mut self, signed: bool, bits: u16) -> TypeId {
        if let Some(&id) = self.int_cache.get(&(signed, bits)) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Int { signed, bits });
        self.int_cache.insert((signed, bits), id);
        id
    }

    pub fn intern_ptr(&mut self, mut info: PtrTypeInfo) -> TypeId {
        info.is_allowzero |= info.size == PtrSize::C;
        // A host as wide as the child is no host; a bit pointer states its alignment.
        if info.size != PtrSize::One {
            info.packed = None;
        }
        if let Some(p) = info.packed {
            if u64::from(p.host_size) * 8 == self.bit_size_of(info.child) {
                info.packed = None;
            } else {
                info.align = info.align.or(Some(self.align_of(info.child).max(1) as u32));
            }
        }
        if let Some(&id) = self.ptr_cache.get(&info) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Pointer(info.clone()));
        self.ptr_cache.insert(info, id);
        id
    }

    pub fn intern_slice(
        &mut self,
        child: TypeId,
        is_const: bool,
        sentinel: Option<Sentinel>,
    ) -> TypeId {
        self.intern_ptr(PtrTypeInfo {
            size: PtrSize::Slice,
            is_const,
            is_volatile: false,
            is_allowzero: false,
            align: None,
            sentinel,
            child,
            packed: None,
        })
    }

    pub fn intern_one_ptr(&mut self, child: TypeId, is_const: bool) -> TypeId {
        self.intern_ptr(PtrTypeInfo {
            size: PtrSize::One,
            is_const,
            is_volatile: false,
            is_allowzero: false,
            align: None,
            sentinel: None,
            child,
            packed: None,
        })
    }

    pub fn intern_many_ptr(
        &mut self,
        child: TypeId,
        is_const: bool,
        sentinel: Option<Sentinel>,
    ) -> TypeId {
        self.intern_ptr(PtrTypeInfo {
            size: PtrSize::Many,
            is_const,
            is_volatile: false,
            is_allowzero: false,
            align: None,
            sentinel,
            child,
            packed: None,
        })
    }

    /// A slice of known length points to the whole array, with its
    /// sentinel on the array type and its qualifiers on the pointer.
    pub fn slice_array_ptr(&mut self, slice: TypeId, len: usize) -> Option<TypeId> {
        let TypeKind::Pointer(p) = self.get(slice).clone() else {
            return None;
        };
        if p.size != PtrSize::Slice {
            return None;
        }
        let child = self.intern_array(len as u64, p.child, p.sentinel);
        Some(self.intern_ptr(PtrTypeInfo {
            size: PtrSize::One,
            child,
            sentinel: None,
            ..p
        }))
    }

    pub fn is_array_ptr(&self, ty: TypeId) -> bool {
        matches!(self.get(ty), TypeKind::Pointer(p)
            if p.size == PtrSize::One && matches!(self.get(p.child), TypeKind::Array(_)))
    }

    pub fn intern_array(&mut self, len: u64, child: TypeId, sentinel: Option<Sentinel>) -> TypeId {
        let info = ArrayTypeInfo {
            len,
            child,
            sentinel,
        };
        if let Some(&id) = self.array_cache.get(&info) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Array(info.clone()));
        self.array_cache.insert(info, id);
        id
    }

    /// `std.math.Log2Int(ty)`, elementwise for a vector: the unsigned integer
    /// that holds every shift amount below the bit width of `ty`.
    pub fn log2_int_type(&mut self, ty: TypeId) -> Option<TypeId> {
        if let TypeKind::Vector(v) = self.get(ty) {
            let (len, child) = (v.len, v.child);
            let elem = self.log2_int_type(child)?;
            return Some(self.intern_vector(len, elem));
        }
        let (_, bits) = self.int_info(ty)?;
        Some(self.intern_int(
            false,
            (u16::BITS - bits.saturating_sub(1).leading_zeros()) as u16,
        ))
    }

    pub fn intern_vector(&mut self, len: u32, child: TypeId) -> TypeId {
        let info = VectorTypeInfo { len, child };
        if let Some(&id) = self.vec_cache.get(&info) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Vector(info.clone()));
        self.vec_cache.insert(info, id);
        id
    }

    /// The place a pointer of type `ptr_ty` points to.
    pub fn pointee_place(&self, ptr_ty: TypeId) -> Option<PlaceAttrs> {
        match self.get(ptr_ty) {
            TypeKind::Pointer(p) => Some(p.pointee()),
            _ => None,
        }
    }

    /// Field `idx` of the place `base` of the struct or union `holder`, by
    /// Zig's `fieldPtrAlign`: an extern struct's field narrows the place's
    /// alignment to its offset, an extern or packed union's takes the
    /// place's, and another field takes its own unless the place's is lower.
    /// An alignment that only repeats the field type's is dropped where the
    /// place has none of its own.
    pub fn field_place(&self, base: PlaceAttrs, holder: TypeId, idx: usize) -> PlaceAttrs {
        let (layout, holder_align, fty, own, off, comptime) = match self.get(holder) {
            TypeKind::Struct(s) => match s.fields.get(idx) {
                // A field of a packed struct lies in the bits of its host integer.
                Some(f) if s.layout == ContainerLayout::Packed && !f.is_comptime => {
                    let host = base.packed.unwrap_or(PackedOffset {
                        host_size: self.bit_size_of(holder).div_ceil(8) as u16,
                        bit_offset: 0,
                    });
                    let packed = Some(PackedOffset {
                        host_size: host.host_size,
                        bit_offset: host.bit_offset + f.bit_offset as u16,
                    });
                    let align = Some(base.align.unwrap_or(s.align.max(1)));
                    return PlaceAttrs {
                        align,
                        packed,
                        ..base
                    };
                }
                Some(f) => (s.layout, s.align, f.ty, f.align, f.offset, f.is_comptime),
                None => return base,
            },
            TypeKind::Union(u) => match u.fields.get(idx) {
                Some(f) => (u.layout, u.align, f.ty, f.align, 0, false),
                None => return base,
            },
            _ => return base,
        };
        let natural = self.align_of(fty);
        let outer = base.align.unwrap_or(holder_align.max(1));
        let is_union = matches!(self.get(holder), TypeKind::Union(_));
        let align = match layout {
            _ if comptime => (own != 0).then_some(own),
            ContainerLayout::Packed if !is_union => Some(outer),
            ContainerLayout::Extern | ContainerLayout::Packed if is_union => {
                base.align.or((natural != outer).then_some(outer))
            }
            ContainerLayout::Extern => {
                let a = offset_align(outer, off);
                (base.align.is_some() || own != 0 || a != natural).then_some(a)
            }
            _ => {
                let a = if own != 0 { own } else { natural };
                match outer < a {
                    true => Some(outer),
                    false => (own != 0 || a != natural).then_some(a),
                }
            }
        };
        PlaceAttrs { align, ..base }
    }

    /// The payload of the optional or error union `holder` in the place
    /// `base`, by Zig's `analyzeOptionalPayloadPtr` and
    /// `analyzeErrUnionPayloadPtr`: the latter keeps only that it is constant.
    pub fn payload_place(&self, base: PlaceAttrs, holder: TypeId) -> PlaceAttrs {
        match self.get(holder) {
            TypeKind::ErrorUnion { .. } => PlaceAttrs {
                is_const: base.is_const,
                ..Default::default()
            },
            _ => base,
        }
    }

    /// Element `index` of type `elem` of the place `base`, by Zig's
    /// `elemPtrType`; an index known only at run time counts as 1.
    pub fn elem_place(&self, base: PlaceAttrs, elem: TypeId, index: Option<u64>) -> PlaceAttrs {
        let align = match base.align {
            Some(a) if self.size_of(elem) == 0 => Some(a),
            Some(a) if self.is_comptime_only(elem) => Some(a.min(self.align_of(elem))),
            // Only the low bits of the byte offset affect alignment.
            Some(a) => Some(offset_align(
                a,
                index.unwrap_or(1).wrapping_mul(self.size_of(elem)),
            )),
            None => None,
        };
        PlaceAttrs { align, ..base }
    }

    /// Pointer addition and subtraction preserve the qualifiers and narrow
    /// an explicit alignment to what the byte offset guarantees.
    pub fn offset_ptr(&mut self, ty: TypeId, index: Option<u64>) -> TypeId {
        let TypeKind::Pointer(p) = self.get(ty) else {
            return ty;
        };
        if p.align.is_none() {
            return ty;
        }
        let attrs = self.elem_place(p.pointee(), p.child, index);
        self.attrs_ptr(p.size, p.child, attrs, p.sentinel)
    }

    /// The alignment of the peer type of pointers `a` and `b`: none when
    /// neither has one, else the lower of the two, a pointer without one
    /// counting its child's.
    pub fn peer_ptr_align(&self, a: &PtrTypeInfo, b: &PtrTypeInfo) -> Option<u32> {
        if a.align.is_none() && b.align.is_none() {
            return None;
        }
        let of = |p: &PtrTypeInfo| p.align.map_or(self.align_of(p.child), u64::from);
        Some(of(a).min(of(b)) as u32)
    }

    /// The type of `&place` for a place of type `child` with `attrs`.
    /// The type of slicing elements `elem` reached through a place with
    /// `attrs` from `start` to `end`, as Zig's `analyzeSlice` gives it: a
    /// pointer to an array when both are comptime-known, else a slice, with
    /// the given sentinel, else the sequence's when the slice ends at its
    /// length.
    #[allow(clippy::too_many_arguments)]
    pub fn slice_result_ty(
        &mut self,
        elem: TypeId,
        attrs: PlaceAttrs,
        start: Option<u64>,
        end: Option<u64>,
        ends_at_len: bool,
        seq_sentinel: Option<Sentinel>,
        sentinel: Option<Sentinel>,
    ) -> TypeId {
        let attrs = self.elem_place(attrs, elem, start);
        let sentinel = sentinel.or(seq_sentinel.filter(|_| ends_at_len));
        match (start, end) {
            (Some(lo), Some(hi)) if hi >= lo => {
                let arr = self.intern_array(hi - lo, elem, sentinel);
                self.place_ptr(arr, attrs)
            }
            _ => self.attrs_ptr(PtrSize::Slice, elem, attrs, sentinel),
        }
    }

    /// The sentinel `val`, a comptime value of a sequence's element type.
    pub fn intern_sentinel(&mut self, val: ComptimeVal) -> Sentinel {
        let key = val.to_key();
        if let Some(&s) = self.sentinel_ids.get(&key) {
            return s;
        }
        let s = Sentinel(self.sentinels.len() as u32);
        self.sentinels.push(val);
        self.sentinel_ids.insert(key, s);
        s
    }

    pub fn sentinel_val(&self, s: Sentinel) -> &ComptimeVal {
        &self.sentinels[s.0 as usize]
    }

    /// `v`, of type `ty`, as Zig prints a value in `@compileLog` and in a
    /// type's name; `bytes` reads the string a pointer refers to.
    pub fn value_text(
        &self,
        v: &ComptimeVal,
        ty: TypeId,
        bytes: &dyn Fn(&ComptimeVal) -> Option<Vec<u8>>,
    ) -> String {
        let list = |items: Vec<String>| match items.is_empty() {
            true => String::from(".{}"),
            false => format!(".{{ {} }}", items.join(", ")),
        };
        match (v, self.get(ty)) {
            (ComptimeVal::RuntimeValue, _) => String::from("[runtime value]"),
            (ComptimeVal::Undef, _) => String::from("undefined"),
            (ComptimeVal::Void, _) => String::from("{}"),
            (ComptimeVal::Null | ComptimeVal::Optional(None), _) => String::from("null"),
            (ComptimeVal::Bool(b), _) => format!("{b}"),
            (ComptimeVal::Int(_) | ComptimeVal::BigInt(_), TypeKind::Enum(e)) => {
                match e.field_with(self, v) {
                    Some(f) => format!(".{}", f.name),
                    None => match super::sema::comptime_val::int_value(self, v, e.backing_ty) {
                        Some(n) => format!("@enumFromInt({n})"),
                        None => String::from("@enumFromInt(?)"),
                    },
                }
            }
            (ComptimeVal::Int(i), _) => format!("{i}"),
            (ComptimeVal::BigInt(b), _) => format!("{b}"),
            (ComptimeVal::Float(f), _) => format!("{f}"),
            (ComptimeVal::Type(t), _) => self.type_name(*t),
            (ComptimeVal::EnumLiteral(n), _) => format!(".{n}"),
            (ComptimeVal::Error(c) | ComptimeVal::ErrorUnion(Err(c)), _) => {
                let name = self.error_names.get((*c as usize).wrapping_sub(1));
                format!("error.{}", name.map_or("?", |n| n.as_str()))
            }
            (ComptimeVal::Optional(Some(p)), TypeKind::Optional(c)) => {
                self.value_text(p, *c, bytes)
            }
            (ComptimeVal::ErrorUnion(Ok(p)), TypeKind::ErrorUnion { payload, .. }) => {
                self.value_text(p, *payload, bytes)
            }
            (ComptimeVal::Bytes(b), _) => format!("{:?}", String::from_utf8_lossy(b)),
            (
                ComptimeVal::Array(e) | ComptimeVal::Vector(e),
                TypeKind::Array(ArrayTypeInfo { child, .. }),
            )
            | (
                ComptimeVal::Array(e) | ComptimeVal::Vector(e),
                TypeKind::Vector(VectorTypeInfo { child, .. }),
            ) => {
                let items = e.iter().map(|x| self.value_text(x, *child, bytes));
                list(items.collect())
            }
            (ComptimeVal::Struct(vals), TypeKind::Struct(s)) => {
                let items = (s.fields.iter().zip(vals)).map(|(f, x)| {
                    let t = self.value_text(x, f.ty, bytes);
                    if s.is_tuple {
                        t
                    } else {
                        format!(".{} = {t}", f.name)
                    }
                });
                list(items.collect())
            }
            (
                ComptimeVal::Union {
                    field_idx, payload, ..
                },
                TypeKind::Union(u),
            ) => match u.fields.get(*field_idx) {
                Some(f) => {
                    let t = self.value_text(payload, f.ty, bytes);
                    format!(".{{ .{} = {t} }}", f.name)
                }
                None => String::from(".{}"),
            },
            (ComptimeVal::Ptr(_) | ComptimeVal::Slice { .. }, TypeKind::Pointer(_)) => {
                match bytes(v) {
                    Some(b) => format!("{:?}", String::from_utf8_lossy(&b)),
                    None => String::from("[pointer]"),
                }
            }
            _ => String::from("[value]"),
        }
    }

    /// The sentinel `s` of a sequence of `child`, as a type's name gives it.
    fn sentinel_text(&self, s: Sentinel, child: TypeId) -> String {
        self.value_text(self.sentinel_val(s), child, &|_| None)
    }

    /// The sentinel of the sequence a value of `ty` is sliced as.
    pub fn seq_sentinel(&self, ty: TypeId) -> Option<Sentinel> {
        match self.get(ty) {
            TypeKind::Array(a) => a.sentinel,
            TypeKind::Pointer(p) => match self.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => a.sentinel,
                _ => p.sentinel,
            },
            _ => None,
        }
    }

    pub fn place_ptr(&mut self, child: TypeId, attrs: PlaceAttrs) -> TypeId {
        self.attrs_ptr(PtrSize::One, child, attrs, None)
    }

    /// A pointer of `size` to `child` that carries `attrs`.
    pub fn attrs_ptr(
        &mut self,
        size: PtrSize,
        child: TypeId,
        attrs: PlaceAttrs,
        sentinel: Option<Sentinel>,
    ) -> TypeId {
        self.intern_ptr(PtrTypeInfo {
            size,
            is_const: attrs.is_const,
            is_volatile: attrs.is_volatile,
            is_allowzero: attrs.is_allowzero,
            align: attrs.align.map(|a| a as u32),
            sentinel,
            child,
            packed: attrs.packed,
        })
    }

    /// The pointer type `ty`, or the optional pointer type, without `const`
    /// (`is_const`) or without `volatile`.
    pub fn without_qualifier(&mut self, ty: TypeId, is_const: bool) -> TypeId {
        match self.get(ty).clone() {
            TypeKind::Optional(inner) => {
                let inner = self.without_qualifier(inner, is_const);
                self.intern_optional(inner)
            }
            TypeKind::Pointer(mut p) => {
                match is_const {
                    true => p.is_const = false,
                    false => p.is_volatile = false,
                }
                self.intern_ptr(p)
            }
            _ => ty,
        }
    }

    pub fn intern_optional(&mut self, child: TypeId) -> TypeId {
        if let Some(&id) = self.opt_cache.get(&child) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Optional(child));
        self.opt_cache.insert(child, id);
        id
    }

    pub fn intern_error_set(&mut self, mut names: Vec<String>) -> TypeId {
        names.sort();
        names.dedup();
        if let Some(&id) = self.err_set_cache.get(&names) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::ErrorSet(names.clone()));
        self.err_set_cache.insert(names, id);
        id
    }

    /// A new inferred error set named `name`, with no members until they are
    /// set.
    pub fn new_inferred_error_set(&mut self, name: String) -> TypeId {
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::ErrorSet(Vec::new()));
        self.inferred_names.insert(id, name);
        id
    }

    pub fn is_inferred_error_set(&self, id: TypeId) -> bool {
        self.inferred_names.contains_key(&id)
    }

    pub fn set_inferred_members(&mut self, id: TypeId, mut names: Vec<String>) {
        names.sort();
        names.dedup();
        self.types[id.0 as usize] = TypeKind::ErrorSet(names);
    }

    pub fn intern_error_union(&mut self, err: TypeId, payload: TypeId) -> TypeId {
        if let Some(&id) = self.err_union_cache.get(&(err, payload)) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::ErrorUnion { err, payload });
        self.err_union_cache.insert((err, payload), id);
        id
    }

    pub fn intern_fn(&mut self, info: FnTypeInfo) -> TypeId {
        if let Some(&id) = self.fn_cache.get(&info) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Fn(info.clone()));
        self.fn_cache.insert(info, id);
        id
    }

    pub fn alloc_struct(&mut self, info: StructInfo) -> TypeId {
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Struct(Rc::new(info)));
        id
    }

    pub fn alloc_enum(&mut self, info: EnumInfo) -> TypeId {
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Enum(Rc::new(info)));
        id
    }

    pub fn alloc_union(&mut self, info: UnionInfo) -> TypeId {
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Union(Rc::new(info)));
        id
    }

    pub fn alloc_opaque(&mut self, name: String, container_id: Option<ContainerId>) -> TypeId {
        let id = TypeId(self.types.len() as u32);
        self.types.push(TypeKind::Opaque { name, container_id });
        id
    }

    pub fn parse_primitive_name(&mut self, name: &str) -> Option<TypeId> {
        match name {
            "void" => Some(TypeId::VOID),
            "noreturn" => Some(TypeId::NORETURN),
            "bool" => Some(TypeId::BOOL),
            "type" => Some(TypeId::TYPE),
            "comptime_int" => Some(TypeId::COMPTIME_INT),
            "comptime_float" => Some(TypeId::COMPTIME_FLOAT),
            "anyerror" => Some(TypeId::ANYERROR),
            "anyopaque" => Some(TypeId::ANYOPAQUE),
            "usize" => Some(TypeId::USIZE),
            "isize" => Some(TypeId::ISIZE),
            "f16" => Some(TypeId::F16),
            "f32" => Some(TypeId::F32),
            "f64" => Some(TypeId::F64),
            "f80" => Some(TypeId::F80),
            "f128" => Some(TypeId::F128),
            "c_char" => Some(TypeId::C_CHAR),
            "c_short" => Some(TypeId::C_SHORT),
            "c_ushort" => Some(TypeId::C_USHORT),
            "c_int" => Some(TypeId::C_INT),
            "c_uint" => Some(TypeId::C_UINT),
            "c_long" => Some(TypeId::C_LONG),
            "c_ulong" => Some(TypeId::C_ULONG),
            "c_longlong" => Some(TypeId::C_LONGLONG),
            "c_ulonglong" => Some(TypeId::C_ULONGLONG),
            "c_longdouble" => Some(TypeId::C_LONGDOUBLE),
            _ => {
                let bytes = name.as_bytes();
                if bytes.len() >= 2 && (bytes[0] == b'u' || bytes[0] == b'i') {
                    let rest = &name[1..];
                    if int_type_name_error(name).is_none()
                        && let Ok(bits) = rest.parse::<u16>()
                    {
                        return Some(self.intern_int(bytes[0] == b'i', bits));
                    }
                }
                None
            }
        }
    }

    pub fn is_int(&self, id: TypeId) -> bool {
        matches!(self.get(id), TypeKind::Int { .. } | TypeKind::ComptimeInt)
    }

    /// The element type of a vector, else `id`, as Zig's `scalarType`.
    pub fn scalar_type(&self, id: TypeId) -> TypeId {
        match self.get(id) {
            TypeKind::Vector(v) => v.child,
            _ => id,
        }
    }

    /// The values of the enum `id`'s fields, or of a tagged union's tags,
    /// in declaration order; `None` for any other type.
    pub fn named_tag_values(&self, id: TypeId) -> Option<Vec<ComptimeVal>> {
        self.assert_resolved(id);
        match self.get(id) {
            TypeKind::Enum(e) => Some(e.fields.iter().map(|f| f.value().clone()).collect()),
            TypeKind::Union(u) if u.tag_ty.is_some() => {
                Some(u.fields.iter().map(|f| f.tag().clone()).collect())
            }
            _ => None,
        }
    }

    /// Whether `v` is a value of the non-exhaustive enum `id` that names no
    /// field.
    pub fn is_unnamed_enum_value(&self, id: TypeId, v: &ComptimeVal) -> bool {
        self.assert_resolved(id);
        matches!(self.get(id), TypeKind::Enum(e) if e.non_exhaustive && e.field_with(self, v).is_none())
    }

    /// The tag value of the union `ty`'s field `idx`.
    pub fn union_field_tag(&self, ty: TypeId, idx: usize) -> Option<&ComptimeVal> {
        match self.get(ty) {
            TypeKind::Union(u) => u.fields.get(idx).map(UnionFieldInfo::tag),
            _ => None,
        }
    }

    /// The integer type of the tag type `ty`: an enum's tag type, else `ty`.
    pub fn tag_int_ty(&self, ty: TypeId) -> TypeId {
        match self.get(ty) {
            TypeKind::Enum(e) => e.backing_ty,
            _ => ty,
        }
    }

    pub fn int_info(&self, id: TypeId) -> Option<(bool, u16)> {
        match self.get(id) {
            TypeKind::Int { signed, bits } => Some((*signed, *bits)),
            _ => None,
        }
    }

    /// `id` under its optionals and error unions, as Zig's `optEuBaseType`.
    pub fn opt_eu_base(&self, mut id: TypeId) -> TypeId {
        loop {
            match self.get(id) {
                TypeKind::Optional(c) => id = *c,
                TypeKind::ErrorUnion { payload, .. } => id = *payload,
                _ => return id,
            }
        }
    }

    pub fn is_float(&self, id: TypeId) -> bool {
        matches!(
            self.get(id),
            TypeKind::Float { .. } | TypeKind::ComptimeFloat
        )
    }

    pub fn float_bits(&self, id: TypeId) -> Option<u16> {
        match self.get(id) {
            TypeKind::Float { bits } => Some(*bits),
            _ => None,
        }
    }

    /// The width of an `f80` or `f128` type, whose values are storage
    /// images that compute through the runtime routines.
    pub fn wide_float_bits(&self, id: TypeId) -> Option<u16> {
        self.float_bits(id).filter(|&bits| bits > 64)
    }

    /// The type whose declarations a decl literal of result type `ty` names:
    /// `ty` with error unions, optionals and single-item pointers unwrapped.
    pub fn decl_literal_scope(&self, mut ty: TypeId) -> TypeId {
        loop {
            ty = match self.get(ty) {
                TypeKind::ErrorUnion { payload, .. } => *payload,
                TypeKind::Optional(child) => *child,
                TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                _ => return ty,
            };
        }
    }

    /// The type a `.{ ... }` initializer builds for result type `t`: `t`
    /// with every optional and error union around it removed, as Zig's
    /// `optEuBaseType`.
    pub fn init_result_type(&self, mut t: TypeId) -> TypeId {
        loop {
            t = match self.get(t) {
                TypeKind::Optional(c) => *c,
                TypeKind::ErrorUnion { payload, .. } => *payload,
                _ => return t,
            };
        }
    }

    /// Whether values of `id` exist only at comptime: `type` and the other
    /// comptime types, and an aggregate, optional or error union that holds
    /// one. By Zig 0.17.1's rules (its `Type.zig` `classify`) every pointer is
    /// a run-time value, whatever its pointee.
    pub fn is_comptime_only(&self, id: TypeId) -> bool {
        self.comptime_only_in(id, &mut BTreeSet::new())
    }

    /// Records whether the fields of the container `id` are unresolved.
    pub fn set_unresolved(&mut self, id: TypeId, unresolved: bool) {
        match unresolved {
            true => self.unresolved.insert(id),
            false => self.unresolved.remove(&id),
        };
    }

    /// Whether the fields of the container `id` are unresolved.
    pub fn is_unresolved(&self, id: TypeId) -> bool {
        self.unresolved.contains(&id)
    }

    /// Fails unless the fields of the container `id`, which give its layout
    /// and an enum's tags, are resolved.
    #[track_caller]
    pub fn assert_resolved(&self, id: TypeId) {
        let name = || self.type_name(id);
        assert!(!self.is_unresolved(id), "layout of unresolved `{}`", name());
    }

    /// Whether `id` has a layout: no container it holds in place is
    /// unresolved.
    pub fn has_layout(&self, mut id: TypeId) -> bool {
        loop {
            id = match self.get(id) {
                TypeKind::Array(a) => a.child,
                TypeKind::Vector(v) => v.child,
                TypeKind::Optional(c) => *c,
                TypeKind::ErrorUnion { payload, .. } => *payload,
                _ => return !self.is_unresolved(id),
            };
        }
    }

    /// The kept [`Self::is_comptime_only`] of `id`, if any.
    pub fn comptime_only_final(&self, id: TypeId) -> Option<bool> {
        self.comptime_only_final.get(&id).copied()
    }

    /// Keeps `known` as `id`'s answer, once every container `id` reaches
    /// has its final fields.
    pub fn keep_comptime_only(&mut self, id: TypeId, known: bool) {
        self.comptime_only_final.insert(id, known);
    }

    fn comptime_only_in(&self, id: TypeId, seen: &mut BTreeSet<TypeId>) -> bool {
        let kind = self.get(id);
        match kind {
            TypeKind::Type
            | TypeKind::ComptimeInt
            | TypeKind::ComptimeFloat
            | TypeKind::Null
            | TypeKind::Undefined
            | TypeKind::EnumLiteral
            | TypeKind::Generic
            | TypeKind::Fn(_) => return true,
            TypeKind::Struct(_)
            | TypeKind::Union(_)
            | TypeKind::Array(_)
            | TypeKind::Vector(_)
            | TypeKind::Optional(_)
            | TypeKind::ErrorUnion { .. } => {}
            _ => return false,
        }
        if let Some(known) = self.comptime_only_final(id) {
            return known;
        }
        if !seen.insert(id) {
            return false;
        }
        match kind {
            TypeKind::Struct(s) => {
                (s.fields.iter()).any(|f| !f.is_comptime && self.comptime_only_in(f.ty, seen))
            }
            TypeKind::Union(u) => u.fields.iter().any(|f| self.comptime_only_in(f.ty, seen)),
            TypeKind::Array(a) => self.comptime_only_in(a.child, seen),
            TypeKind::Vector(v) => self.comptime_only_in(v.child, seen),
            TypeKind::Optional(c) => self.comptime_only_in(*c, seen),
            TypeKind::ErrorUnion { payload, .. } => self.comptime_only_in(*payload, seen),
            _ => false,
        }
    }

    /// Whether `?child` has no presence flag: a null pointer (the first
    /// word for slices) or a zero error code denotes null.
    pub fn optional_null_is_zero(&self, child: TypeId) -> bool {
        match self.get(child) {
            TypeKind::Pointer(p) => !p.is_allowzero && p.size != PtrSize::C,
            TypeKind::ErrorSet(_) | TypeKind::AnyError => true,
            _ => false,
        }
    }

    /// Byte offset of the `is_some` flag inside a non-null-ptr `Optional(child)`.
    pub fn optional_flag_offset(&self, child: TypeId) -> u64 {
        self.size_of(child)
    }

    /// Byte offset of the payload inside an `ErrorUnion { err, payload }`.
    pub fn error_union_payload_offset(&self, payload: TypeId) -> u64 {
        let palign = self.align_of(payload).max(1);
        align_up(2, palign)
    }

    /// Arrays store consecutive elements at their ABI stride. A bit cast
    /// concatenates the value bits, omitting each element's padding.
    fn bitcast_stride(&self, mut ty: TypeId) -> (u64, u64) {
        loop {
            match self.get(ty) {
                TypeKind::Array(a) => ty = a.child,
                TypeKind::Vector(v) if self.soft_float(v.child) => ty = v.child,
                _ => return (self.bit_size_of(ty), 8 * self.size_of(ty)),
            }
        }
    }

    /// Source bit, destination bit, and width of each part contained in
    /// one byte on either side. Contiguous layouts use a byte copy.
    pub(crate) fn bitcast_chunks(
        &self,
        src: TypeId,
        dst: TypeId,
    ) -> Option<impl Iterator<Item = (u64, u64, u32)> + use<>> {
        let (s, d) = (self.bitcast_stride(src), self.bitcast_stride(dst));
        let len = self.bit_size_of(src);
        let contiguous = |(width, stride)| width == stride || width == len;
        if s == d || contiguous(s) && contiguous(d) || len == 0 || len != self.bit_size_of(dst) {
            return None;
        }
        let mut pos = 0;
        Some(core::iter::from_fn(move || {
            if pos == len {
                return None;
            }
            let part = |(width, stride): (u64, u64)| {
                let bit = pos / width * stride + pos % width;
                (bit, (width - pos % width).min(8 - bit % 8))
            };
            let (from, a) = part(s);
            let (to, b) = part(d);
            let n = a.min(b);
            pos += n;
            Some((from, to, n as u32))
        }))
    }

    pub fn bit_size_of(&self, id: TypeId) -> u64 {
        match self.get(id) {
            TypeKind::Void
            | TypeKind::NoReturn
            | TypeKind::Type
            | TypeKind::ComptimeInt
            | TypeKind::ComptimeFloat
            | TypeKind::Null
            | TypeKind::Undefined
            | TypeKind::EnumLiteral
            | TypeKind::AnyOpaque
            | TypeKind::Generic
            | TypeKind::Opaque { .. }
            | TypeKind::Fn(_) => 0,
            TypeKind::Bool => 1,
            TypeKind::Int { bits, .. } => u64::from(*bits),
            TypeKind::Float { bits } => u64::from(*bits),
            TypeKind::Enum(e) => {
                self.assert_resolved(id);
                self.bit_size_of(e.backing_ty)
            }
            TypeKind::Struct(s) if s.layout == ContainerLayout::Packed => {
                self.assert_resolved(id);
                if let Some(bt) = s.backing_ty {
                    self.bit_size_of(bt)
                } else {
                    s.fields.iter().map(|f| u64::from(f.bit_width)).sum()
                }
            }
            TypeKind::Union(u) if u.layout == ContainerLayout::Packed => match u.backing_ty {
                Some(bt) => self.bit_size_of(bt),
                None => (u.fields.iter().map(|f| self.bit_size_of(f.ty)))
                    .max()
                    .unwrap_or(0),
            },
            TypeKind::Vector(v) => u64::from(v.len) * self.bit_size_of(v.child),
            TypeKind::Array(a) => {
                let len = a.len + u64::from(a.sentinel.is_some());
                len.saturating_mul(self.bit_size_of(a.child))
            }
            _ => self.size_of(id) * 8,
        }
    }

    /// Whether floats of `ty` have no hardware support on the target, as
    /// The bit width of a lane of the vector `ty` when its lanes are packed
    /// by bit size, which Zig does for an element whose bit size is not its
    /// byte size (`bool`, `u4`, `u24`), lane `i` at bit `i * width`.
    pub fn packed_lanes(&self, ty: TypeId) -> Option<u32> {
        let TypeKind::Vector(v) = self.get(ty) else {
            return None;
        };
        let bits = self.bit_size_of(v.child);
        (!self.soft_float(v.child) && bits != 8 * self.size_of(v.child)).then_some(bits as u32)
    }

    /// `std.zig.target.compilerRtFloatAbi`: `f80` without an x87 `long
    /// double`, `f128` off x86 without a binary128 one. Zig lays a vector of
    /// them out as an array; any other vector takes the next power of two of
    /// its lanes' bytes in size and alignment, which aarch64 caps at 16.
    fn soft_float(&self, ty: TypeId) -> bool {
        let long_double = self.target.long_double();
        match self.get(ty) {
            TypeKind::Float { bits: 80 } => long_double != LongDoubleKind::X87,
            TypeKind::Float { bits: 128 } => {
                !self.target.is_x86_64() && long_double != LongDoubleKind::Binary128
            }
            _ => false,
        }
    }

    pub fn size_of(&self, id: TypeId) -> u64 {
        match self.get(id) {
            TypeKind::Void
            | TypeKind::NoReturn
            | TypeKind::Type
            | TypeKind::ComptimeInt
            | TypeKind::ComptimeFloat
            | TypeKind::Null
            | TypeKind::Undefined
            | TypeKind::EnumLiteral
            | TypeKind::AnyOpaque
            | TypeKind::Generic
            | TypeKind::Opaque { .. }
            | TypeKind::Fn(_) => 0,
            TypeKind::Bool => 1,
            TypeKind::AnyError | TypeKind::ErrorSet(_) => 2,
            TypeKind::Int { bits, .. } => int_byte_size(*bits),
            // An `f80` takes 16 bytes, as on every target Zig supports.
            TypeKind::Float { bits } => u64::from(bits.next_power_of_two()) / 8,
            TypeKind::Pointer(p) => {
                let psz = self.target.ptr_width_bytes() as u64;
                match p.size {
                    PtrSize::One | PtrSize::Many | PtrSize::C => psz,
                    PtrSize::Slice => 2 * psz,
                }
            }
            TypeKind::Array(a) => {
                let total_elems = a.len + if a.sentinel.is_some() { 1 } else { 0 };
                total_elems.saturating_mul(self.size_of(a.child))
            }
            TypeKind::Vector(v) if self.soft_float(v.child) => {
                u64::from(v.len).saturating_mul(self.size_of(v.child))
            }
            TypeKind::Vector(v) => {
                let bits = u64::from(v.len).saturating_mul(self.bit_size_of(v.child));
                match bits {
                    0 => 0,
                    _ => bits.div_ceil(8).next_power_of_two(),
                }
            }
            TypeKind::Optional(child) => {
                if self.optional_null_is_zero(*child) {
                    self.size_of(*child)
                } else {
                    let csz = self.size_of(*child);
                    let cal = self.align_of(*child).max(1);
                    align_up(csz + 1, cal)
                }
            }
            TypeKind::ErrorUnion { payload, .. } => {
                let psz = self.size_of(*payload);
                if psz == 0 {
                    2
                } else {
                    let pal = self.align_of(*payload).max(2);
                    let poff = align_up(2, self.align_of(*payload).max(1));
                    align_up(poff + psz, pal)
                }
            }
            TypeKind::Enum(e) => {
                self.assert_resolved(id);
                self.size_of(e.backing_ty)
            }
            TypeKind::Struct(_) | TypeKind::Union(_) => self.container_layout(id).0,
        }
    }

    /// The size and alignment of the struct or union `id`.
    fn container_layout(&self, id: TypeId) -> (u64, u64) {
        self.assert_resolved(id);
        match self.get(id) {
            TypeKind::Struct(s) => (s.size, s.align.max(1)),
            TypeKind::Union(u) => (u.size, u.align.max(1)),
            _ => (0, 1),
        }
    }

    pub fn align_of(&self, id: TypeId) -> u64 {
        match self.get(id) {
            TypeKind::Void
            | TypeKind::NoReturn
            | TypeKind::Type
            | TypeKind::ComptimeInt
            | TypeKind::ComptimeFloat
            | TypeKind::Null
            | TypeKind::Undefined
            | TypeKind::EnumLiteral
            | TypeKind::AnyOpaque
            | TypeKind::Generic
            | TypeKind::Opaque { .. } => 1,
            // Zig's `minFunctionAlignment`: an instruction's on aarch64.
            TypeKind::Fn(_) => match self.target.is_aarch64() {
                true => 4,
                false => 1,
            },
            TypeKind::Bool => 1,
            TypeKind::AnyError | TypeKind::ErrorSet(_) => 2,
            TypeKind::Int { bits, .. } => int_byte_size(*bits).clamp(1, 16),
            // The halves of a float without a C type are 64-bit integers.
            TypeKind::Float { .. } if self.soft_float(id) => 8,
            TypeKind::Float { bits } => (u64::from(bits.next_power_of_two()) / 8).clamp(1, 16),
            TypeKind::Pointer(_) => self.target.ptr_width_bytes() as u64,
            TypeKind::Array(a) => self.align_of(a.child),
            TypeKind::Vector(v) if self.soft_float(v.child) => self.align_of(v.child),
            TypeKind::Vector(_) => match self.size_of(id) {
                0 => 1,
                sz if self.target.is_aarch64() => sz.min(16),
                sz => sz,
            },
            TypeKind::Optional(child) => {
                if self.optional_null_is_zero(*child) {
                    self.align_of(*child)
                } else {
                    self.align_of(*child).max(1)
                }
            }
            TypeKind::ErrorUnion { payload, .. } => {
                if self.size_of(*payload) == 0 {
                    2
                } else {
                    self.align_of(*payload).max(2)
                }
            }
            TypeKind::Enum(e) => {
                self.assert_resolved(id);
                self.align_of(e.backing_ty)
            }
            TypeKind::Struct(_) | TypeKind::Union(_) => self.container_layout(id).1,
        }
    }

    /// True if values of `id` are represented in memory as an aggregate (rather than a single scalar SSA value).
    pub fn is_aggregate(&self, id: TypeId) -> bool {
        match self.get(id) {
            TypeKind::Struct(s) => s.size > 0,
            TypeKind::Union(u) => u.size > 0,
            TypeKind::Array(_) => self.size_of(id) > 0,
            TypeKind::Vector(_) => self.size_of(id) > 0,
            TypeKind::Pointer(p) => p.size == PtrSize::Slice,
            TypeKind::Optional(child) => {
                self.is_slice(*child) || !self.optional_null_is_zero(*child)
            }
            TypeKind::ErrorUnion { payload, .. } => self.size_of(*payload) > 0,
            TypeKind::Int { bits, .. } if *bits > 64 => true,
            TypeKind::Float { bits } if *bits > 64 => true,
            TypeKind::Enum(e) => self.is_aggregate(e.backing_ty),
            _ => false,
        }
    }

    pub fn is_zero_sized(&self, id: TypeId) -> bool {
        self.size_of(id) == 0
    }

    pub fn is_slice(&self, id: TypeId) -> bool {
        matches!(self.get(id), TypeKind::Pointer(p) if p.size == PtrSize::Slice)
    }

    /// The element `@memset`, `@memcpy` and `@memmove` access through
    /// `ptr`: an array's element behind a single-item pointer, the pointee
    /// behind any other pointer.
    pub fn memory_elem(&self, ptr: TypeId) -> Option<TypeId> {
        let TypeKind::Pointer(p) = self.get(ptr) else {
            return None;
        };
        match (p.size, self.get(p.child)) {
            (PtrSize::One, TypeKind::Array(a)) => Some(a.child),
            _ => Some(p.child),
        }
    }

    pub fn is_vector(&self, id: TypeId) -> bool {
        matches!(self.get(id), TypeKind::Vector(_))
    }

    /// The signedness of an integer, or of an enum's backing integer,
    /// wider than 64 bits.
    pub fn wide_int_signed(&self, id: TypeId) -> Option<bool> {
        match self.get(id) {
            TypeKind::Int { signed, bits } if *bits > 64 => Some(*signed),
            TypeKind::Enum(e) => self.wide_int_signed(e.backing_ty),
            _ => None,
        }
    }

    pub fn container_id_of(&self, id: TypeId) -> Option<ContainerId> {
        match self.get(id) {
            TypeKind::Struct(s) => s.container_id,
            TypeKind::Enum(e) => e.container_id,
            TypeKind::Union(u) => u.container_id,
            TypeKind::Opaque { container_id, .. } => *container_id,
            _ => None,
        }
    }

    /// Whether `id` is a C pointer `[*c]T`.
    pub fn is_c_ptr(&self, id: TypeId) -> bool {
        matches!(self.get(id), TypeKind::Pointer(p) if p.size == PtrSize::C)
    }

    pub fn type_name(&self, id: TypeId) -> String {
        if let Some(name) = self.inferred_names.get(&id) {
            return name.clone();
        }
        match id {
            TypeId::VOID => return String::from("void"),
            TypeId::NORETURN => return String::from("noreturn"),
            TypeId::BOOL => return String::from("bool"),
            TypeId::TYPE => return String::from("type"),
            TypeId::COMPTIME_INT => return String::from("comptime_int"),
            TypeId::COMPTIME_FLOAT => return String::from("comptime_float"),
            TypeId::NULL => return String::from("@TypeOf(null)"),
            TypeId::UNDEFINED => return String::from("@TypeOf(undefined)"),
            TypeId::ENUM_LITERAL => return String::from("@EnumLiteral()"),
            TypeId::ANYERROR => return String::from("anyerror"),
            TypeId::ANYOPAQUE => return String::from("anyopaque"),
            TypeId::GENERIC => return String::from("anytype"),
            TypeId::USIZE => return String::from("usize"),
            TypeId::ISIZE => return String::from("isize"),
            TypeId::C_CHAR => return String::from("c_char"),
            TypeId::C_INT => return String::from("c_int"),
            TypeId::C_UINT => return String::from("c_uint"),
            TypeId::C_LONG => return String::from("c_long"),
            TypeId::C_ULONG => return String::from("c_ulong"),
            TypeId::C_LONGDOUBLE => return String::from("c_longdouble"),
            _ => {}
        }
        match self.get(id) {
            TypeKind::Int { signed, bits } => {
                format!("{}{}", if *signed { "i" } else { "u" }, bits)
            }
            TypeKind::Float { bits } => format!("f{bits}"),
            TypeKind::Pointer(p) => {
                let s = (p
                    .sentinel
                    .map(|s| format!(":{}", self.sentinel_text(s, p.child))))
                .unwrap_or_default();
                let mut name = match p.size {
                    PtrSize::One => String::from("*"),
                    PtrSize::Many => format!("[*{s}]"),
                    PtrSize::Slice => format!("[{s}]"),
                    PtrSize::C => String::from("[*c]"),
                };
                if p.is_allowzero && p.size != PtrSize::C {
                    name.push_str("allowzero ");
                }
                match (p.align, p.packed) {
                    (Some(a), Some(b)) => {
                        let (bit, host) = (b.bit_offset, b.host_size);
                        name.push_str(&format!("align({a}:{bit}:{host}) "));
                    }
                    (Some(a), None) => name.push_str(&format!("align({a}) ")),
                    _ => {}
                }
                if p.is_const {
                    name.push_str("const ");
                }
                if p.is_volatile {
                    name.push_str("volatile ");
                }
                name + &self.type_name(p.child)
            }
            TypeKind::Array(a) => {
                let s = (a
                    .sentinel
                    .map(|s| format!(":{}", self.sentinel_text(s, a.child))))
                .unwrap_or_default();
                format!("[{}{s}]{}", a.len, self.type_name(a.child))
            }
            TypeKind::Vector(v) => format!("@Vector({}, {})", v.len, self.type_name(v.child)),
            TypeKind::Optional(c) => format!("?{}", self.type_name(*c)),
            TypeKind::ErrorSet(names) => format!("error{{{}}}", names.join(",")),
            TypeKind::ErrorUnion { err, payload } => {
                format!("{}!{}", self.type_name(*err), self.type_name(*payload))
            }
            TypeKind::Fn(f) => {
                let mut ps: Vec<String> = (f.params.iter().enumerate())
                    .map(|(i, &p)| {
                        let bit = |m: u32, q: &'static str| {
                            if i < 32 && m & (1 << i) != 0 { q } else { "" }
                        };
                        let ct = bit(f.comptime_params, "comptime ");
                        let na = bit(f.noalias_params, "noalias ");
                        format!("{ct}{na}{}", self.type_name(p))
                    })
                    .collect();
                if f.is_varargs {
                    ps.push(String::from("..."));
                }
                let cc = match (f.callconv, f.stack_align) {
                    (CallConvKind::Auto, _) => String::new(),
                    (CallConvKind::C, None) => String::from("callconv(.c) "),
                    (CallConvKind::Inline, _) => String::from("callconv(.@\"inline\") "),
                    (CallConvKind::Naked, _) => String::from("callconv(.naked) "),
                    (k, align) => {
                        let a = align.map_or(String::from("null"), |a| format!("{a}"));
                        let tag = k.zig_name(self.target);
                        format!("callconv(.{{ .{tag} = .{{ .incoming_stack_alignment = {a} }} }}) ")
                    }
                };
                format!("fn ({}) {cc}{}", ps.join(", "), self.type_name(f.ret))
            }
            TypeKind::Struct(s) => s.name.clone(),
            TypeKind::Enum(e) => e.name.clone(),
            TypeKind::Union(u) => u.name.clone(),
            TypeKind::Opaque { name, .. } => name.clone(),
            _ => String::from("<type>"),
        }
    }

    /// Compute layout for a struct's fields in place and update `size` and `align`.
    pub fn layout_struct(&self, s: &mut StructInfo) {
        if s.layout == ContainerLayout::Packed {
            let mut bit_cursor = 0u32;
            for f in &mut s.fields {
                if f.is_comptime {
                    f.offset = 0;
                    f.bit_offset = 0;
                    f.bit_width = 0;
                    continue;
                }
                let bw = self.bit_size_of(f.ty) as u32;
                f.bit_offset = bit_cursor;
                f.bit_width = bw;
                f.offset = u64::from(bit_cursor / 8);
                bit_cursor += bw;
            }
            if let Some(bt) = s.backing_ty {
                s.size = self.size_of(bt);
                s.align = self.align_of(bt).max(1);
            } else {
                s.size = int_byte_size(u16::try_from(bit_cursor).unwrap_or(u16::MAX));
                s.align = s.size.clamp(1, 16);
            }
            return;
        }

        let field_align = |f: &StructFieldInfo| match f.align {
            0 => self.align_of(f.ty).max(1),
            a => a,
        };
        let mut order: Vec<usize> = (0..s.fields.len())
            .filter(|&i| !s.fields[i].is_comptime)
            .collect();
        // Zig lays out an auto-layout struct, not a tuple, by descending
        // field alignment (`resolveStructLayout`), equal ones in order.
        if s.layout == ContainerLayout::Auto && !s.is_tuple {
            order.sort_by_key(|&i| core::cmp::Reverse(field_align(&s.fields[i])));
        }
        let (mut offset, mut max_align) = (0u64, 1u64);
        for i in order {
            let fal = field_align(&s.fields[i]);
            // A zero-size field is aligned and aligns the struct too, as
            // a C zero-length array member does.
            offset = align_up(offset, fal);
            s.fields[i].offset = offset;
            offset += self.size_of(s.fields[i].ty);
            max_align = max_align.max(fal);
        }
        for f in s.fields.iter_mut().filter(|f| f.is_comptime) {
            f.offset = 0;
        }
        s.align = max_align;
        s.size = align_up(offset, max_align);
    }

    /// The layout of a union, by Zig's `resolveUnionLayout`: the tag or the
    /// payload comes first, whichever has the larger alignment, the tag when
    /// they are equal. Only the whole is padded. A union of which no more than
    /// one field can be active stores no tag.
    pub fn layout_union(&self, u: &mut UnionInfo) {
        let (mut payload_size, mut payload_align) = (0u64, 1u64);
        for f in &u.fields {
            let align = match f.align {
                0 => self.align_of(f.ty),
                a => a,
            };
            payload_size = payload_size.max(self.size_of(f.ty));
            payload_align = payload_align.max(align);
        }
        if let Some(bt) = u.backing_ty {
            (payload_size, payload_align) = (self.size_of(bt), self.align_of(bt).max(1));
        }
        let stored = (u.tag_type()).filter(|_| u.possible_fields(self).nth(1).is_some());
        let (tag_size, tag_align) = match stored {
            Some(t) => (self.size_of(t), self.align_of(t).max(1)),
            None => (0, 1),
        };
        let (tag_offset, payload_offset) = match tag_align >= payload_align {
            true => (0, tag_size),
            false => (align_up(payload_size, tag_align), 0),
        };
        u.tag_offset = stored.map(|_| tag_offset);
        u.payload_offset = payload_offset;
        u.align = tag_align.max(payload_align);
        u.size = align_up(tag_size + payload_size, u.align);
    }

    /// Minimal unsigned integer type capable of holding `count` enum variants (`0..count`).
    pub fn enum_backing_for_count(&mut self, count: usize) -> TypeId {
        if count <= 1 {
            TypeId::U0
        } else {
            let max_val = (count - 1) as u64;
            let bits = (64 - max_val.leading_zeros()).max(1) as u16;
            self.intern_int(false, bits)
        }
    }

    /// Whether `==` and `!=` take two values of type `id`: a packed struct
    /// or union, a pointer that is not a slice, an optional of such a type,
    /// and every scalar but an error union.
    pub fn equality_comparable(&self, id: TypeId) -> bool {
        match self.get(id) {
            TypeKind::Struct(_) | TypeKind::Union(_) => self.is_packed(id),
            TypeKind::Pointer(p) => p.size != PtrSize::Slice,
            TypeKind::Optional(c) | TypeKind::Vector(VectorTypeInfo { child: c, .. }) => {
                self.equality_comparable(*c)
            }
            TypeKind::NoReturn
            | TypeKind::Array(_)
            | TypeKind::Undefined
            | TypeKind::Null
            | TypeKind::ErrorUnion { .. } => false,
            _ => true,
        }
    }

    /// A packed struct or packed union.
    pub fn is_packed(&self, id: TypeId) -> bool {
        match self.get(id) {
            TypeKind::Struct(s) => s.layout == ContainerLayout::Packed,
            TypeKind::Union(u) => u.layout == ContainerLayout::Packed,
            _ => false,
        }
    }

    /// Resolve the backing integer type of a packed struct or union, or
    /// of an enum.
    pub fn backing_int_of(&mut self, id: TypeId) -> Option<TypeId> {
        match self.get(id).clone() {
            TypeKind::Enum(e) => Some(e.backing_ty),
            TypeKind::Union(u) if u.layout == ContainerLayout::Packed => {
                let bits = self.bit_size_of(id).min(65535) as u16;
                Some(u.backing_ty.unwrap_or_else(|| self.intern_int(false, bits)))
            }
            TypeKind::Struct(s) if s.layout == ContainerLayout::Packed => {
                if let Some(bt) = s.backing_ty {
                    Some(bt)
                } else {
                    let bits = self.bit_size_of(id).min(65535) as u16;
                    Some(self.intern_int(false, bits))
                }
            }
            TypeKind::Int { .. } => Some(id),
            _ => None,
        }
    }
}

/// The bounds of an integer type that `i128` holds.
pub fn int_bounds(signed: bool, bits: u16) -> Option<(i128, i128)> {
    match (signed, u32::from(bits)) {
        (_, 0) => Some((0, 0)),
        (true, b @ 1..=128) => Some((i128::MIN >> (128 - b), i128::MAX >> (128 - b))),
        (false, b @ 1..=127) => Some((0, i128::MAX >> (127 - b))),
        _ => None,
    }
}

pub fn int_byte_size(bits: u16) -> u64 {
    match bits {
        0 => 0,
        1..=8 => 1,
        9..=16 => 2,
        17..=32 => 4,
        33..=64 => 8,
        65..=128 => 16,
        _ => align_up(u64::from(bits).div_ceil(8), 16),
    }
}

/// The alignment of byte offset `off` within a place aligned to `align`.
fn offset_align(align: u64, off: u64) -> u64 {
    match off {
        0 => align,
        _ => align.min(1 << off.trailing_zeros()),
    }
}

pub fn align_up(offset: u64, align: u64) -> u64 {
    if align <= 1 {
        return offset;
    }
    let rem = offset % align;
    if rem == 0 {
        offset
    } else {
        offset + (align - rem)
    }
}
