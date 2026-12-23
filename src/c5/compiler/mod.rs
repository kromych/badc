use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::CODE_BASE;
use super::diag::{Code, Diagnostic, Level};
use super::error::C5Error;
use super::lexer::{self, Lexer};
use super::preprocessor::{DylibSpec, IncludeRecord, PpReuse, Preprocessor};
use super::program::Program;
use super::symbol::Symbol;
use super::token::Token;
use crate::c5::diag::Site;
use crate::c5::target::Target;

mod aggregate;
mod availability;
mod call_fixups;
mod const_expr;
mod constexpr_eval;
mod control_flow;
mod convert;
mod decl_base;
mod declarator;
mod diag;
mod dllimport;
mod emit;
mod enum_conversion;
mod enum_decl;
mod expr;
mod fallthrough;
mod fn_types;
mod function;
mod global_dtors;
mod global_init;
mod initializer;
mod jumps;
mod library_builtin;
mod locals;
mod loop_idiom;
mod ms_intrinsic;
mod os_log;
mod redeclaration;
mod run_compile;
pub(crate) mod sanitize;
mod seh;
mod sizeof_expr;
#[macro_use]
mod staged;
pub(crate) use sizeof_expr::object_size_fallback;
mod stmt;
mod type_layout;
mod value_builtin;
mod vla_bound;
mod zig_record;
#[cfg(feature = "zig")]
mod zig_translate;
#[cfg(test)]
pub(crate) use emit::SCOPE_UNWIND;
#[cfg(test)]
pub(crate) use emit::TOKENS_ADVANCED;
#[cfg(test)]
pub(crate) use initializer::INIT_BOOKKEEPING;
pub(crate) use initializer::PendingLabelReloc;
pub(crate) use type_layout::{
    StructReturnAbi, host_abi_agg_desc, host_abi_agg_desc_conv, long_double_agg_desc,
    passes_by_reference, struct_return_abi, struct_return_abi_conv, variadic_aggregate_as_integer,
};
pub(crate) mod types;

/// Largest alignment (in bytes) honored on a static object via C11
/// `_Alignas` / the GNU C `aligned` attribute, whether the request comes
/// from the declarator or the object's type. Static objects (file-scope,
/// block-scope static, and initialized or zero-init alike) are placed at
/// this alignment in `.data` / `.bss`; automatic objects stay capped at
/// `MAX_FRAME_ALIGN`. 64 KiB is the largest page size in common use and the
/// granularity a PE image loads at; a Mach-O image keeps less
/// (`BinaryFormat::max_object_align`).
pub(crate) const MAX_STATIC_ALIGN: usize = 65536;

/// Maximum alignment an automatic (stack) object may request. The prologue
/// realigns sp down to the object's alignment (C11 6.7.5 `_Alignas` / GNU
/// `aligned`); a larger request must use static storage. One page bounds the
/// per-frame waste the realignment reserves.
pub(crate) const MAX_FRAME_ALIGN: i64 = 4096;

/// Captured enum tag + constants for DWARF emission. C99 6.7.2.2
/// enums collapse to `int` in c5 -- the tag carries no semantic
/// weight at the type level -- but preserving the (name, value)
/// pairs lets the DWARF emitter produce DW_TAG_enumeration_type
/// + DW_TAG_enumerator children so `(gdb) ptype enum Tag` works.
/// An untagged enum has an empty `name` and gets a DIE without
/// DW_AT_name.
#[derive(Debug, Clone)]
pub struct EnumDef {
    pub name: String,
    pub constants: Vec<(String, i64)>,
    /// The enum's underlying integer type tag (`Ty::Int` for a plain
    /// enum, a sub-int width for `__attribute__((packed))`). A bare
    /// `enum Tag` reference resolves its size / alignment through this.
    pub underlying_ty: i64,
    /// Tag registry index in `Program::structs`, when known.
    pub tag_id: Option<usize>,
}

impl EnumDef {
    /// Byte size of the underlying integer type. Packed enums narrow to
    /// 1/2/4/8; a plain enum is 4. Target-independent: the underlying
    /// type is never `long`.
    pub fn byte_size(&self) -> u8 {
        let t = types::signed_ty(self.underlying_ty);
        if t == super::token::Ty::Char as i64 {
            1
        } else if t == super::token::Ty::Short as i64 {
            2
        } else if t == super::token::Ty::Int as i64 {
            4
        } else {
            8
        }
    }
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    /// Total size in bytes -- sum of field sizes (each placed at
    /// its natural alignment) for structs, `max(field size)` for
    /// unions, padded up to the struct's own alignment. Always at
    /// least 8 (c5 has no zero-sized aggregates).
    pub size: usize,
    /// Alignment of the aggregate in bytes -- the max alignment of
    /// any field, capped at 8 (the rest of c5's IR -- locals,
    /// stack pushes, GOT entries -- is 8-byte slotted, so
    /// over-aligning a struct above 8 buys nothing). `0` until
    /// `parse_aggregate_body` finishes.
    pub align: usize,
    /// The attribute-derived part of `align`: the widest `aligned(N)` /
    /// `_Alignas` reaching the aggregate through its tag, body, members,
    /// or a member's typedef, 0 when the alignment is purely natural.
    pub explicit_align: u32,
    /// The alignment the members require with every `aligned(N)` /
    /// `_Alignas` / `packed` / `#pragma pack` removed, computed
    /// recursively through nested aggregates. `align` cannot report it
    /// once an attribute raised or lowered the aggregate, and object
    /// placement keeps it as a floor. `0` until layout finishes.
    pub natural_align: usize,
    /// The widest member alignment as placed, without an `aligned(N)` on the
    /// aggregate itself: AAPCS64's natural alignment. `0` until layout finishes.
    pub member_align: usize,
    pub fields: Vec<StructField>,
    /// Unnamed bit-fields, in declaration order. C99 6.7.2.1p11 makes
    /// them members that reserve storage, but they have no name, so
    /// they are not addressable and do not appear in `fields`. The
    /// post-body `packed` re-lay replays them from here to reproduce
    /// the placement the natural pass computed.
    pub anon_bitfields: Vec<AnonBitfield>,
    /// Members promoted from an anonymous struct/union, in declaration
    /// order. `fields` cannot express the boundary between this
    /// aggregate's members and a member's own members, which the
    /// post-body `packed` re-lay needs: packing removes the padding
    /// between an aggregate's members, not the padding inside a
    /// member's type.
    pub anon_members: Vec<AnonMember>,
    /// `true` for `union` definitions. The only effect on layout
    /// is that every field sits at offset 0 and the aggregate
    /// size is `max(field size)` instead of the sum. Member
    /// access otherwise reuses the struct path verbatim.
    pub is_union: bool,
    /// `false` for a tag that has been named but whose body has not
    /// been parsed (C99 6.7.2.3 incomplete type). Size cannot stand in
    /// for this: a complete empty `struct {}` and a struct whose only
    /// member is a flexible array both have size 0.
    pub is_complete: bool,
    /// `true` for the synthesized aggregate that models a GNU C vector type
    /// (`__attribute__((vector_size(N)))`). It has one array field of the
    /// element type; the flag lets the cast and binary-operator paths treat it
    /// as a vector (reinterpret casts, element-wise operators) rather than a
    /// plain struct.
    pub is_vector: bool,
    /// `true` for the synthesized aggregate that models the pointee of a
    /// pointer-to-array type (`T (*)[N]`, or `A *` for an array typedef
    /// `A`). It has one array field of the element type; the entry gives
    /// the pointer-to-array tag a first-class type id, so the array layer
    /// survives typedefs and extra pointer levels, and `pointee_size`
    /// yields the row size. Only pointer depths >= 1 of the tag occur:
    /// the last dereference decays to the element pointer (C99 6.3.2.1p3)
    /// instead of producing the depth-0 value.
    pub is_array: bool,
    /// `true` when the source declared no tag and `name` is the synthetic
    /// one the registry needs as a key. C99 6.7.2.3 gives such a type no
    /// name, so DWARF describes it with no `DW_AT_name`; the synthetic
    /// spelling carries a parse-order serial and matches nothing across
    /// translation units.
    pub is_anonymous: bool,
    /// GNU `transparent_union`: a function parameter of this union type
    /// accepts an argument compatible with any member and takes it as
    /// that member. Set only when the attribute is honored
    /// (`mark_transparent_union`).
    pub is_transparent_union: bool,
    /// GNU `designated_init`: an initializer names each member it gives a
    /// value by a designator.
    pub designated_init: bool,
    /// A cast type-name in this unit names the aggregate. C99 6.5.4 makes
    /// that a use of the type whatever becomes of the value, so debug info
    /// keeps a DIE for it with no object of the type declared.
    pub cast_named: bool,
    /// For a variable-length array's type (C99 6.7.5.2): the frame slot of
    /// its byte count, which `sizeof` and pointer arithmetic read; `size` is 0.
    pub vla_size_slot: Option<i64>,
    /// An enumeration tag (C99 6.7.2.2). Its entry is the type only while
    /// incomplete; once the list closes, the type is `enum_underlying`.
    pub is_enum: bool,
    pub enum_underlying: Option<i64>,
    /// An ACLE SVE type (`__SVInt32_t`, `__SVBool_t`). It is sizeless: the
    /// entry stays incomplete, so the rules of an incomplete type apply
    /// besides those the ACLE lifts.
    pub sve: Option<SveType>,
    /// A language's string value: a data pointer and a byte length as the
    /// first two fields. Debuggers preview it as text.
    pub string_view: bool,
    /// The name spells the type in its own language, keyword included;
    /// debuggers show it without a C `struct` / `union` / `enum` keyword.
    pub spelled_name: bool,
    /// A tagged union: field 0 is the tag, an enumeration whose constant
    /// named like a later field is the tag value that selects it.
    pub tagged: bool,
}

/// An ACLE SVE type: a scalable vector, or the predicate `svbool_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SveType {
    /// A vector of elements of size log2 `size`.
    Vector { size: u8, kind: SveElem },
    /// One predicate bit per byte of a vector.
    Predicate,
}

/// The element kind of an SVE vector type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SveElem {
    Signed,
    Unsigned,
    Float,
    BFloat,
}

impl SveType {
    /// The builtin name that spells the type, the inverse of [`Self::of_name`].
    pub(crate) fn builtin_name(self) -> String {
        let (kind, size) = match self {
            SveType::Predicate => return String::from("__SVBool_t"),
            SveType::Vector { size, kind } => (kind, size),
        };
        let kind = match kind {
            SveElem::Signed => "Int",
            SveElem::Unsigned => "Uint",
            SveElem::Float => "Float",
            SveElem::BFloat => "Bfloat",
        };
        alloc::format!("__SV{kind}{}_t", 8u32 << size)
    }

    /// The type the builtin name spells (ACLE, SVE types).
    pub(crate) fn of_name(name: &str) -> Option<Self> {
        use SveElem::*;
        let (kind, bits) = match name.strip_prefix("__SV")?.strip_suffix("_t")? {
            "Bool" => return Some(SveType::Predicate),
            n => {
                let at = n.find(|c: char| c.is_ascii_digit())?;
                let kind = match &n[..at] {
                    "Int" => Signed,
                    "Uint" => Unsigned,
                    "Float" => Float,
                    "Bfloat" => BFloat,
                    _ => return None,
                };
                (kind, n[at..].parse::<u32>().ok()?)
            }
        };
        let size = match (kind, bits) {
            (Signed | Unsigned, 8) => 0,
            (Signed | Unsigned | Float | BFloat, 16) => 1,
            (Signed | Unsigned | Float, 32) => 2,
            (Signed | Unsigned | Float, 64) => 3,
            _ => return None,
        };
        Some(SveType::Vector { size, kind })
    }
}

impl StructDef {
    /// A tag declared without its body: an incomplete type (C99 6.7.2.3).
    pub(crate) fn incomplete_tag(name: &str, is_union: bool, is_enum: bool) -> Self {
        StructDef {
            name: name.to_string(),
            size: 0,
            align: 1,
            explicit_align: 0,
            natural_align: 0,
            member_align: 0,
            fields: Vec::new(),
            anon_bitfields: Vec::new(),
            anon_members: Vec::new(),
            is_union,
            is_complete: false,
            is_vector: false,
            is_array: false,
            is_anonymous: false,
            is_transparent_union: false,
            designated_init: false,
            cast_named: false,
            vla_size_slot: None,
            is_enum,
            enum_underlying: None,
            sve: None,
            string_view: false,
            spelled_name: false,
            tagged: false,
        }
    }

    /// A complete aggregate (`struct` or `union`) with no members yet.
    #[cfg(any(
        feature = "modula2",
        feature = "hare",
        feature = "c3",
        feature = "zig",
        feature = "fortran"
    ))]
    pub(crate) fn empty(name: String, size: usize, align: usize, is_union: bool) -> Self {
        StructDef {
            size,
            align,
            natural_align: align,
            member_align: align,
            is_complete: true,
            ..Self::incomplete_tag(&name, is_union, false)
        }
    }

    /// An enum tag placeholder carrying `underlying` for DWARF / debugger lookup.
    #[cfg(any(feature = "modula2", feature = "hare", feature = "c3", feature = "zig"))]
    pub(crate) fn enum_tag(name: String, underlying: i64) -> Self {
        let mut sd = Self::incomplete_tag(&name, false, true);
        sd.enum_underlying = Some(underlying);
        sd
    }

    /// The keyword that declared the tag.
    pub(super) fn keyword(&self) -> &'static str {
        if self.is_enum {
            "enum"
        } else if self.is_union {
            "union"
        } else {
            "struct"
        }
    }
}

/// One unnamed bit-field of an aggregate (`int :N;`). `before` is the
/// index in `StructDef::fields` of the first named member declared
/// after it, `unit` the declared type's size in bytes, and `width` the
/// requested bit count -- 0 for the C99 6.7.2.1p11 form that only ends
/// the current storage unit. `align` is the unit's MS-layout alignment,
/// `explicit_align` the one its attributes ask for and `type_align` the
/// one a typedef gives its type, each 0 when none. `bit_start` is the
/// aggregate bit its placement begins at.
#[derive(Debug, Clone, Copy)]
pub struct AnonBitfield {
    pub before: u32,
    pub width: u32,
    pub unit: u8,
    pub align: u8,
    pub explicit_align: u32,
    pub type_align: u32,
    pub bit_start: u32,
    /// `packed` on the aggregate or the member, as for [`StructField::packed`].
    pub packed: bool,
}

impl AnonBitfield {
    /// The declared type's alignment outside the MS layout: a typedef's, or the size.
    pub fn declared_align(&self) -> usize {
        if self.type_align > 0 {
            self.type_align as usize
        } else {
            self.unit as usize
        }
    }
}

/// One member promoted from an anonymous struct/union (C11 6.7.2.1p13).
/// `first` is its first entry in `StructDef::fields` and `count` how many
/// it contributed -- 0 when the anonymous aggregate has no named member
/// of its own -- with `offset` the member's byte offset in the enclosing
/// aggregate and `size` its type's size. `inner` is the anonymous
/// aggregate's own definition: the promoted run mirrors its field list
/// one-to-one, so its `anon_members` describe the runs nested inside this
/// one and the records form a tree of arbitrary depth.
#[derive(Debug, Clone, Copy)]
pub struct AnonMember {
    pub first: u32,
    pub count: u32,
    pub offset: usize,
    pub size: usize,
    pub inner: usize,
}

/// A byte range: a declared size and the offset reached inside it.
#[derive(Debug, Clone, Copy)]
pub struct Extent {
    pub size: i64,
    pub offset: i64,
}

impl Extent {
    /// Bytes from the offset to the end. An offset outside the object,
    /// as `&a[N]` and `a - 1` have, leaves no room.
    pub fn remaining(self) -> i64 {
        if self.offset < 0 {
            return 0;
        }
        (self.size - self.offset).max(0)
    }

    pub fn advanced(self, bytes: i64) -> Extent {
        Extent {
            size: self.size,
            offset: self.offset + bytes,
        }
    }
}

/// The object an expression designates, as `__builtin_object_size`
/// reads it: the whole object for types 0 and 2, the closest
/// surrounding subobject for types 1 and 3. Maintained only while an
/// operand of that builtin is being parsed.
#[derive(Debug, Clone, Copy)]
pub struct ObjectRef {
    /// The whole object the chain started at. `None` when it started at
    /// a pointer's target, or when a non-constant subscript left the
    /// offset unknown.
    pub whole: Option<Extent>,
    /// The closest surrounding subobject: the innermost member the
    /// chain selected, or the object itself where it selected none.
    /// `None` when that member has no bound the object can be held to.
    pub sub: Option<Extent>,
    /// Byte size of the array currently designated, which a subscript
    /// narrows the subobject to; `None` when it is not an array.
    pub array: Option<i64>,
    /// The value of the expression is the address of the object
    /// described, rather than a value read from it.
    pub addr: bool,
    /// The chain passed through a pointer, so a trailing member may
    /// extend past its declared bound.
    pub via_pointer: bool,
    /// Struct (not union) containers crossed so far.
    pub records: u32,
    /// Every struct container crossed selected its last member.
    pub at_end: bool,
    /// For an array element that is itself an array, the extent of the
    /// array holding it from the element on: the closest subobject of the
    /// element's address, where the element read as a value is its own.
    pub element_of: Option<Extent>,
    /// Byte size of the array currently designated by its declared type,
    /// whatever the offset: the bound `-fsanitize=bounds` holds a subscript
    /// to. `None` for a pointer's target and an array of no known bound.
    pub bound: Option<i64>,
    /// The array is a trailing member taken to extend past its bound
    /// ([`Compiler::member_is_unbounded`] through a pointer):
    /// `-fsanitize=bounds` leaves its subscripts alone, `bounds-strict`
    /// checks them.
    pub flexible: bool,
}

impl ObjectRef {
    /// A chain starting at a pointer's target.
    pub const THROUGH_POINTER: ObjectRef = ObjectRef {
        whole: None,
        sub: None,
        array: None,
        addr: false,
        via_pointer: true,
        records: 0,
        at_end: true,
        element_of: None,
        bound: None,
        flexible: false,
    };

    /// A chain starting at a declared object of `size` bytes, `array`
    /// bytes of which a subscript indexes into.
    pub fn declared(size: i64, array: Option<i64>) -> ObjectRef {
        let extent = Extent { size, offset: 0 };
        ObjectRef {
            whole: Some(extent),
            sub: Some(extent),
            array,
            addr: false,
            via_pointer: false,
            records: 0,
            at_end: true,
            element_of: None,
            bound: array,
            flexible: false,
        }
    }

    /// Move both extents `bytes` further in, for a step that stays
    /// inside the object it started in.
    pub fn advanced(self, bytes: i64) -> ObjectRef {
        ObjectRef {
            whole: self.whole.map(|e| e.advanced(bytes)),
            sub: self.sub.map(|e| e.advanced(bytes)),
            ..self
        }
    }

    /// A non-constant subscript moved the offset: both extents lose
    /// their answer, while the position in the declared type that a
    /// following member step reads stands.
    pub fn offset_unknown(self) -> ObjectRef {
        ObjectRef {
            whole: None,
            sub: None,
            array: None,
            element_of: None,
            ..self
        }
    }
}

#[derive(Debug, Clone)]
pub struct StructField {
    pub name: String,
    /// Byte offset of the field from the start of the struct.
    /// For a bitfield, the byte offset of the *storage unit*
    /// (8-byte word) the bitfield lives in.
    pub offset: usize,
    /// `ty`-encoded type of the field.
    pub ty: i64,
    /// Mirrors `Symbol::incomplete_enum_tag` for a pointer member; a
    /// member of the enum type itself has no complete type to take.
    pub enum_tag: Option<u32>,
    /// Array dimension if the field was declared as `T xs[N]`;
    /// 0 when the field is a scalar / pointer / struct value.
    /// For a 2D field `T xs[N][M]` this stores the total element
    /// count (`N * M`) and `inner_array_size = M`. `s.xs` decays
    /// to a pointer-to-element the same way a local array does.
    pub array_size: i64,
    /// Inner dimension for a 2D-or-greater array field
    /// (`T xs[N][M]` -> `M`). Mirrors `Symbol::inner_array_size`:
    /// with this set, the `s.xs[i]` postfix scales `i` by
    /// `M * sizeof(T)` and stays at pointer type so the next
    /// `[j]` decays to an element. Used by the 2D-init padding
    /// path. 0 for 1D / scalar fields.
    pub inner_array_size: i64,
    /// Full dimension list for an N-dim array field, outermost
    /// first. Mirrors `Symbol::array_dims`. Empty for non-array
    /// or 1D-array fields. The field-access decay path forms the
    /// row the member's value points to from it.
    pub array_dims: Vec<i64>,
    /// The bound was spelled `[0]` (a GNU zero-length array, complete
    /// with size zero) rather than `[]`; both store `array_size = -1`.
    pub zero_len: bool,
    /// Bit offset within the storage unit. Meaningful only when
    /// `bit_width > 0`.
    pub bit_offset: u32,
    /// Bit width of a bitfield, or 0 for a regular field. Bitfields
    /// pack into shared storage units sized by their base type
    /// (C99 6.7.2.1p11); reads emit a load-shift-mask sequence and
    /// writes emit a load-clear-shift-or-store sequence keyed by
    /// `bit_unit_size`.
    pub bit_width: u32,
    /// Storage-unit size in bytes (1, 2, 4, or 8). Picks the
    /// matching `Lc/Lh/Lw/Li` and `Sc/Sh/Sw/Si` opcodes for the
    /// bitfield read / write so a 32-bit-base bitfield does not
    /// load eight bytes (which would mix in adjacent fields). A packed
    /// field no such window fits inside its aggregate has the 3, 5, 6
    /// or 7 bytes it spans, accessed in pieces.
    /// Meaningful only when `bit_width > 0`; 0 otherwise.
    pub bit_unit_size: u8,
    /// Function-pointer lineage tag (mirrors
    /// `Symbol::fn_ptr_indirection`). 0 for non-fn-ptr fields;
    /// `n >= 1` for fields whose value, after `n - 1` derefs, is
    /// the fn-pointer rvalue. `Symbol::fn_ptr_indirection`'s
    /// convention: 1 means the field IS the fn-pointer, 2 means
    /// it's a pointer-to-fn-pointer, etc. The post-load handler
    /// in member access seeds `pending.fn_ptr_chain_depth` from
    /// this so a following unary `*` recognizes the C99 6.3.2.1
    /// function-to-pointer no-op decay instead of emitting a
    /// spurious `Li` that loads through code memory.
    pub fn_ptr_indirection: i64,
    /// Fn-pointer lineage of the value a call through this field
    /// returns (mirrors `Symbol::fn_ptr_ret_indirection`, same plus-1
    /// convention). The postfix call arm seeds `fn_ptr_chain_depth`
    /// from it so `(*s.cb(x))(y)`-style chains decay instead of
    /// loading through the returned function pointer.
    pub fn_ptr_ret_indirection: i64,
    /// The function type a function-pointer field points to, as
    /// `Symbol::fn_type` holds one; the default for every other field. A
    /// `s.fp(args)` / `s->fp(args)` call converts each argument to its
    /// parameter type (C99 6.5.2.2p7), splits the list at the fixed count
    /// for the host variadic ABI, and marshals by the convention, which
    /// the EFI boot- and runtime-services tables declare on their members.
    pub(crate) fn_type: crate::c5::symbol::FnType,
    /// Non-zero for a field promoted from an anonymous union (C11
    /// 6.7.2.1p13). All members of one anonymous union share the same
    /// value; the same id groups them so a brace-list initializer
    /// treats the whole union as a single positional sub-object
    /// (C99 6.7.8: one initializer fills the first member). Zero for a
    /// regular field and for anonymous-struct members, which keep
    /// distinct positions.
    pub anon_union_group: u32,
    /// Non-zero for a field promoted from an anonymous struct (C11
    /// 6.7.2.1p13). The members keep distinct positions, but the same id
    /// groups them so a brace-enclosed sub-initializer fills the whole
    /// anonymous struct in order (`union { struct { int a, b; }; ... } x =
    /// { { 1, 2 } }`). Zero for a regular field and for anonymous-union
    /// members, which the `anon_union_group` path handles.
    pub anon_struct_group: u32,
    /// Alignment requested for this field by an explicit
    /// `__attribute__((aligned(N)))` / `_Alignas(N)`, or 0 when the
    /// field sits at its type's natural alignment. `packed` drops a
    /// field's natural alignment but not an explicit request (an
    /// `aligned(64)` member stays 64-aligned inside a packed struct), so
    /// the re-lay path needs the request preserved.
    /// The MS layout adds what the field's type requires.
    pub explicit_align: u32,
    /// For a bit-field, the alignment a typedef gives its type, 0 when
    /// none; the MS layout keeps it through packing.
    pub type_align: u32,
    /// Alignment the layout placed this field at, including a
    /// typedef-carried `aligned(N)` the flat field type cannot express.
    /// `__alignof__` on a member lvalue reports it. A bit-field records
    /// the alignment of its storage unit in the MS layout.
    pub align: u32,
    /// How the member declaration spelled the type; see
    /// [`crate::c5::symbol::DeclSpelling`]. Debug info only.
    /// `packed` on the aggregate, the member's declaration or the member
    /// (gcc's `DECL_PACKED`): a packed bit-field wider than a byte is laid
    /// out as a bit-field wherever it starts.
    pub packed: bool,
    pub decl_spelling: crate::c5::symbol::DeclSpelling,
}

impl StructField {
    /// A regular, non-bitfield, non-array member at byte offset `offset`.
    #[cfg(any(
        test,
        feature = "modula2",
        feature = "hare",
        feature = "c3",
        feature = "zig",
        feature = "fortran"
    ))]
    pub(crate) fn plain(name: String, offset: usize, ty: i64) -> Self {
        StructField {
            name,
            offset,
            ty,
            enum_tag: None,
            array_size: 0,
            inner_array_size: 0,
            array_dims: Vec::new(),
            zero_len: false,
            bit_offset: 0,
            bit_width: 0,
            bit_unit_size: 0,
            fn_ptr_indirection: 0,
            fn_ptr_ret_indirection: 0,
            fn_type: crate::c5::symbol::FnType::default(),
            anon_union_group: 0,
            anon_struct_group: 0,
            explicit_align: 0,
            type_align: 0,
            align: 8,
            packed: false,
            decl_spelling: crate::c5::symbol::DeclSpelling::default(),
        }
    }
}

/// What [`Compiler::preprocess_unit`] returns for one unit.
pub struct Preprocessed {
    /// The expanded text.
    pub text: String,
    /// The headers the pass opened, when the options track them.
    pub include_records: Vec<IncludeRecord>,
    /// The `#define` lines the unit ends with, when asked for.
    pub macros: Vec<String>,
    /// The diagnostics the pass reported, in order.
    pub diagnostics: Vec<Diagnostic>,
}

/// Optional preprocessor / driver knobs threaded through compiler
/// construction. Everything here has a sensible default (empty
/// vectors, empty label, tracing off); only callers that need to
/// pass `-D` / `-I` / `-include` / `-H` flags or a real source
/// filename for diagnostics have to fill any of these in.
///
/// Builder-style methods (`with_defines`, `with_undefines`,
/// `with_include_paths`, `with_force_includes`, `with_source_label`,
/// `with_track_includes`) return `self` so the typical CLI shape is
/// `CompileOptions::default().with_defines(d).with_include_paths(p)`.
/// Which vector types of one size convert implicitly, as
/// The string functions `-finline-stringops[=fn,...]` expands inline
/// whatever their length: a call it would
/// make to one of them becomes a loop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InlineStringOps(u8);

impl InlineStringOps {
    /// The functions, in the bit order of the set.
    pub const NAMES: [&'static str; 4] = ["memcmp", "memcpy", "memmove", "memset"];
    /// The bare option's set: every function.
    pub const ALL: Self = Self(0b1111);

    /// The set holding the function `name`; `None` for any other name.
    pub fn named(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .position(|n| *n == name)
            .map(|i| Self(1 << i))
    }

    pub fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Whether the set holds the function `name`.
    pub fn has(self, name: &str) -> bool {
        Self::named(name).is_some_and(|f| self.0 & f.0 != 0)
    }
}

/// `-flax-vector-conversions` selects them: none (the default), two
/// integer vectors (clang's default), or any two (gcc's flag; MSVC, whose
/// NEON vectors are all one `__n128`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaxVectors {
    None,
    Integer,
    All,
}

#[derive(Default, Debug, Clone)]
pub struct CompileOptions {
    /// `-D name[=body]` predefines installed before the source
    /// runs through the preprocessor.
    pub defines: Vec<(String, String)>,
    /// `-U name` -- names removed from the predefines table.
    pub undefines: Vec<String>,
    /// `-I path` -- filesystem search paths probed before the
    /// bundled in-binary headers on `#include`.
    pub include_paths: Vec<String>,
    /// Files `#include` and `#embed` read ahead of the filesystem, by path
    /// (see [`CompileOptions::with_files`]).
    pub files: alloc::collections::BTreeMap<String, Vec<u8>>,
    /// `-iquote path` -- search paths for `#include "..."` only,
    /// probed after the including file's directory and before the
    /// `-I` paths.
    pub quote_include_paths: Vec<String>,
    /// `--embed-dir path` -- the directories `#embed` searches.
    pub embed_paths: Vec<String>,
    /// `-isystem path` -- system header directories probed after the `-I`
    /// paths and before the bundled headers.
    pub isystem_paths: Vec<String>,
    /// System header directories probed only after the bundled headers
    /// (the driver fills them from the declared sysroot). A third-party
    /// header the embedded set lacks (`zlib.h`) resolves here without
    /// shadowing a standard header.
    pub system_include_paths: Vec<String>,
    /// On-disk copies of the compiler's own header set (the source
    /// tree's `libc/include` and `libc/compiler/include`,
    /// `$BADC_HOME/include`). A bundled name
    /// found there replaces the in-binary body.
    pub own_header_roots: Vec<String>,
    /// `-nostdinc` -- the bundled standard headers and the system
    /// directories leave the `#include` search, so only `-I`, `-iquote`
    /// and the including file's directory resolve a name. The auto-include
    /// retry is off with it: a unit that asked for no library headers must
    /// not be given one. See [`Preprocessor::set_nostdinc`].
    pub nostdinc: bool,
    /// clang's `-nostdlibinc` -- as `nostdinc`, keeping the compiler's
    /// own headers. See [`Preprocessor::set_nostdlibinc`].
    pub nostdlibinc: bool,
    /// The directory `-print-file-name=include` names, which serves the
    /// compiler's own headers wherever a search path names it. See
    /// [`Preprocessor::set_compiler_include_dir`].
    pub compiler_include_dir: Option<String>,
    /// `-fno-builtin`, which `-ffreestanding` implies -- a call spelled
    /// with a library function's own name is an ordinary call, not a
    /// builtin the compiler may fold. The `__builtin_` spellings keep
    /// folding, and the auto-include retry declares no library name.
    pub no_builtin: bool,
    /// `-fno-builtin-<name>` -- the same, for one library name each:
    /// that name neither folds nor is declared by the auto-include retry.
    pub no_builtin_fns: Vec<String>,
    /// `-finline-stringops[=fn,...]`.
    pub inline_stringops: InlineStringOps,
    /// `-flax-vector-conversions[=...]`: which same-size vector types
    /// convert implicitly; `None` takes the identity's default.
    pub lax_vectors: Option<LaxVectors>,
    /// `-ffreestanding` -- a freestanding implementation (C99 4p6):
    /// `__STDC_HOSTED__` is 0 (C99 6.10.8) and the auto-include retry,
    /// whose headers are hosted ones (C17 4p6), is off.
    pub freestanding: bool,
    /// `-include FILE` -- headers force-included before the source.
    pub force_includes: Vec<String>,
    /// The translation time `__DATE__` / `__TIME__` report, as seconds
    /// since the Unix epoch (C99 6.10.8p1). `None` takes the clock at
    /// translation; the driver resolves `SOURCE_DATE_EPOCH` or one
    /// instant per invocation into `Some` so a build's units agree.
    pub translation_time: Option<i64>,
    /// Filename string used in compiler diagnostics
    /// (`<file>:<line>: error: ...`). Empty for library / fixture
    /// callers; the preprocessor then falls back to the historical
    /// `<source>` placeholder.
    pub source_label: String,
    /// When true the preprocessor records one entry per `#include`
    /// resolve, readable via [`Compiler::include_trace`] (the `-H`
    /// rendering) and [`Compiler::include_records`] (the `-M`
    /// family's prerequisite source). Set by `-H` and by any
    /// dependency-output flag.
    pub track_includes: bool,
    /// When true the preprocessor writes every pragma it consumes into
    /// its output, so `-E` output compiles to the program its source
    /// does. Set by the `-E` path only.
    pub keep_pragmas: bool,
    /// The source is preprocessed already (a `.i` unit): the
    /// preprocessor reads its line markers and pragmas, expands nothing
    /// and includes nothing. See [`Preprocessor::set_preprocessed`].
    pub preprocessed: bool,
    /// The level each diagnostic reports at, as the `-W` family left
    /// it. The pragmas in the unit apply on top of this.
    pub diag: crate::c5::diag::Config,
    /// When true, [`Compiler::compile`] returns
    /// `Program { entry_pc: 0, entry_name: None, .. }`
    /// instead of erroring out on a missing `main` /
    /// `wmain` / `WinMain` / `wWinMain`. Set for `-c`
    /// builds where the resulting Program is fed to the
    /// relocatable codegen (no `_start` stub, no entry-point
    /// requirement -- the linker picks the entry once it
    /// merges every TU).
    pub no_entry_point: bool,
    /// The unit is one of the compiler's own C library sources: its
    /// `#include`s reach the bundled headers as a bundled header's do.
    pub own_source: bool,
    /// Record each file-scope function declaration's type in
    /// `Program::prototypes`.
    pub prototypes: bool,
    /// Translate the unit's declarations and macros into a Zig source,
    /// `Program::zig_translation`.
    pub zig_translate: bool,
    /// When true, every non-static function defined in this unit is
    /// exported in addition to any named by `#pragma export`. Set for
    /// `--shared` builds so a runtime `dlopen` consumer can `dlsym` the
    /// module's entry points without source-level export pragmas,
    /// matching the default visibility of a system toolchain's shared
    /// library.
    pub export_all_functions: bool,
    /// `-fvisibility=`: the visibility of a definition with external
    /// linkage that no attribute or `#pragma GCC visibility` states.
    pub default_visibility: Option<crate::c5::program::SymVisibility>,
    /// `--gnu` -- when true the preprocessor defines the GCC identity
    /// macros (`__GNUC__` and the rest, via
    /// [`Preprocessor::enable_gnu`]). Off by default: badc implements
    /// most but not all of the GNU C surface, so it claims `__GNUC__`
    /// only when the caller opts in.
    pub gnu: bool,
    /// `-fgnuc-version=`: the GNU C version the identity macros claim in
    /// place of [`crate::GNU_COMPAT_VERSION`].
    pub gnuc_version: Option<[u32; 3]>,
    /// `--msvc`: the MSVC identity predefines in place of `__STDC__`
    /// ([`Preprocessor::enable_msvc`]); the Windows targets only.
    pub msvc: bool,
    /// Library functions another input of the link defines. A `#pragma
    /// binding` of one is dropped, so the header declares an ordinary
    /// external function and a call resolves to that definition.
    pub link_defined_fns: Vec<String>,
    /// `-O` -- predefine `NDEBUG` and `__OPTIMIZE__`, both `1`, so a
    /// single flag selects release semantics (optimization passes plus
    /// asserts compiled out). Explicit `-D` / `-U` flags override.
    pub optimize: bool,
    /// `-Wvla-larger-than=N`, in bytes; see [`vla_bound`].
    pub vla_larger_than: Option<u64>,
    /// `-fgnu89-inline` -- make [`crate::c5::symbol::InlineModel::Gnu89`] the unit's
    /// default inline linkage model instead of C99's, and predefine
    /// `__GNUC_GNU_INLINE__` in place of `__GNUC_STDC_INLINE__`.
    pub gnu89_inline: bool,
    /// `-fstrict-flex-arrays=N` -- which trailing array members
    /// `__builtin_object_size` treats as unbounded through a pointer:
    /// 0 (the default) every one, 1 those bounded `[]`,
    /// `[0]` or `[1]`, 2 those bounded `[]` or `[0]`, 3 only `[]`.
    pub strict_flex_arrays: u8,
    /// `-std=gnu*` -- the GNU dialect, which suppresses the
    /// `__STRICT_ANSI__` predefine `--gnu` otherwise installs. Off by
    /// default: without `-std` badc reports strict conformance so a header
    /// takes its standard-C path for the GNU features badc lacks.
    pub gnu_dialect: bool,
    /// Assembler-with-cpp input (a `.S` unit). The preprocessor then
    /// passes a `#` line naming no directive through as text.
    pub asm_source: bool,
    /// Mirror of [`crate::NativeOptions::elf_class`]. The assembler's
    /// starting code mode follows it, 32-bit for ELFCLASS32 and 64-bit for
    /// ELFCLASS64; a `.code16` / `.code32` / `.code64` directive overrides
    /// it from that point on. The preprocessor's data-model predefines
    /// follow it as well (`-m16` / `-m32`).
    pub elf_class: crate::c5::ElfClass,
    /// Mirror of [`crate::NativeOptions::code_model`] (`-mcmodel`).
    /// The preprocessor's `__code_model_*__` predefine follows it.
    pub code_model: crate::c5::CodeModel,
    /// `-fshort-wchar` -- give `wchar_t` an unsigned 16-bit type on
    /// every target, which narrows `L"..."` / `L'...'` elements and the
    /// `__SIZEOF_WCHAR_T__` / `__WCHAR_TYPE__` predefines with it.
    pub short_wchar: bool,
    /// `-mmacosx-version-min=`: the macOS deployment target, `xxxx.yy.zz` in
    /// nibbles, which the `__ENVIRONMENT_*_VERSION_MIN_REQUIRED__`
    /// predefines spell; `None` for 11.0.
    pub macos_min: Option<u32>,
    /// `-mno-sse` / `-mgeneral-regs-only`: the unit keeps off the SIMD
    /// register file, so the preprocessor drops the SSE feature macros.
    pub no_fp_regs: bool,
    /// The x86 extensions `-m<ext>` and `-march=` select: their feature
    /// macros, and under AVX the 32-byte bare `aligned`.
    pub x86_features: crate::c5::X86Features,
    /// The AArch64 extensions `-march=` and `-mcpu=` select, `None` for the
    /// target's default: their feature macros.
    pub aarch64_features: Option<crate::c5::Aarch64Features>,
    /// The CPU `-march=` / `-mcpu=` names.
    pub cpu_name: Option<String>,
    /// See [`crate::c5::preprocessor::aro::Args`].
    #[cfg(feature = "zig")]
    pub aro_args: crate::c5::preprocessor::aro::Args,
    /// An option chose the x86 extensions in [`Self::x86_features`].
    pub x86_isa_chosen: bool,
    /// `-msimd128` on WebAssembly targets: define `__wasm_simd128__` and
    /// enable 128-bit Wasm SIMD lowering.
    pub wasm_simd128: bool,
    /// `-mtail-call` on WebAssembly targets: define `__wasm_tail_call__` and
    /// emit `return_call` / `return_call_indirect`.
    pub wasm_tail_call: bool,
    /// `-fwasm-exceptions` on WebAssembly targets: define
    /// `__wasm_exception_handling__` and `__WASM_EXCEPTIONS__`.
    pub wasm_exceptions: bool,
    /// `-matomics` on WebAssembly targets: define `__wasm_atomics__`.
    pub wasm_atomics: bool,
    /// `-fsigned-char` / `-funsigned-char`, which C99 6.2.5p15 leaves to
    /// the implementation. `None` keeps the target ABI's own choice; see
    /// [`Self::plain_char_signed`], the sole resolution of the pair.
    pub char_signed: Option<bool>,
    /// `-fwrapv` / `-fno-strict-overflow`: a signed `+ - *`, unary `-`,
    /// `++` or `--` is defined to wrap at its type's width. Off, its
    /// overflow is undefined (C99 6.5p5) and the result is marked so.
    pub wrapv: bool,
    /// The runtime checks `-fsanitize=` inserts; see [`sanitize::Sanitize`].
    pub sanitize: sanitize::Sanitize,
    /// `-ftrivial-auto-var-init=`: what an automatic object declared
    /// without an initializer holds on entry to its scope; see
    /// [`AutoVarInit`].
    pub auto_var_init: AutoVarInit,
    /// `-ffp-contract=`; see [`FpContract`].
    pub fp_contract: FpContract,
    /// `-std=`; see [`CStd`].
    pub std: CStd,
    /// Translation phase 1 replaces trigraphs (C17 5.2.1.1).
    pub trigraphs: bool,
    /// The most bytes of static storage a translation unit defines --
    /// initialized and zero-initialized, ordinary and thread-local; a
    /// definition past it is refused. `None`: only the image's bounds.
    pub static_storage_limit: Option<usize>,
    /// The most tokens one line's macro expansion holds; `None` for the
    /// default, 2^24.
    pub macro_expansion_limit: Option<usize>,
}

/// The edition of the C standard a unit is compiled to (`-std=`), held as
/// the `__STDC_VERSION__` it predefines (C99 6.10.8): `None` for C90,
/// which predefines none. Without `-std` badc compiles C17.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CStd(pub Option<u32>);

impl Default for CStd {
    fn default() -> Self {
        Self(Some(201710))
    }
}

impl CStd {
    /// The editions gcc 16's `-std=` names, the GNU dialect included,
    /// with the `__STDC_VERSION__` it predefines for each; `None` for any
    /// other name.
    pub fn from_dialect(name: &str) -> Option<Self> {
        let year = match name {
            "iso9899:1990" => "90",
            "iso9899:199409" => return Some(Self(Some(199409))),
            "iso9899:1999" | "iso9899:199x" => "99",
            "iso9899:2011" => "11",
            "iso9899:2017" | "iso9899:2018" => "17",
            "iso9899:2024" => "23",
            _ => name
                .strip_prefix("gnu")
                .or_else(|| name.strip_prefix('c'))?,
        };
        let version = match year {
            "89" | "90" => None,
            "99" | "9x" => Some(199901),
            "11" | "1x" => Some(201112),
            "17" | "18" => Some(201710),
            "23" | "2x" => Some(202311),
            "2y" => Some(202500),
            _ => return None,
        };
        Some(Self(version))
    }

    /// C23 6.4.1: `bool`, `true` and `false` are keywords.
    pub fn c23_keywords(self) -> bool {
        self.0.is_some_and(|v| v >= 202311)
    }

    /// C23 6.7.7.4p13: an empty parameter list declares no parameters, as
    /// `(void)` does, and the identifier list of a K&R definition is gone.
    pub fn prototypes_only(self) -> bool {
        self.0.is_some_and(|v| v >= 202311)
    }

    /// C90 6.3.2.2: a call to an undeclared identifier declares it
    /// `extern int identifier();`. C99 removed the rule, as it did implicit
    /// `int` (C90 6.5.2).
    pub fn pre_c99(self) -> bool {
        self.0.is_none_or(|v| v < 199901)
    }

    /// The default inline model: GNU89's before C99, which introduced
    /// 6.7.4's, unless `-f[no-]gnu89-inline` says otherwise.
    pub fn gnu89_inline(self) -> bool {
        self.pre_c99()
    }
}

/// `-ffp-contract=`: where a floating product may be contracted with the
/// add or subtract that uses it into one rounding (C99 6.5p8), at `-O`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FpContract {
    /// Nowhere.
    Off,
    /// Within one expression while `#pragma STDC FP_CONTRACT` is on (C99
    /// 7.12.2).
    #[default]
    On,
    /// Wherever the product has no other use, across statements and the
    /// pragma aside.
    Fast,
}

/// `-ftrivial-auto-var-init=`: the initialization the compiler supplies
/// for an automatic object the program declares without an initializer
/// -- scalars, aggregates, arrays and variable-length arrays alike. The
/// store is emitted where the object's storage is established, so a
/// declaration reached by a jump past it (C99 6.8.6.1 `goto`, 6.8.4.2
/// `switch`) is not covered. An object carrying
/// `__attribute__((uninitialized))` or bound to a register by `asm` opts
/// out. Diagnostics and the `-O` promotion of the object are unchanged:
/// the supplied value is an ordinary initializer later stores overwrite.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AutoVarInit {
    /// `uninitialized`: the storage holds whatever the frame held.
    #[default]
    Uninitialized,
    /// `zero`: every byte of the object is zero.
    Zero,
    /// `pattern`: every byte of the object is
    /// [`AUTO_VAR_INIT_PATTERN_BYTE`].
    Pattern,
}

/// The byte `AutoVarInit::Pattern` repeats over the object, for every
/// type and target: the value is unlikely to be a valid pointer or a
/// small count and reads back as a negative integer.
pub const AUTO_VAR_INIT_PATTERN_BYTE: u8 = 0xFE;

impl AutoVarInit {
    /// The byte stored over an uninitialized object, `None` when the
    /// object is left as declared.
    pub(crate) fn fill_byte(self) -> Option<u8> {
        match self {
            Self::Uninitialized => None,
            Self::Zero => Some(0),
            Self::Pattern => Some(AUTO_VAR_INIT_PATTERN_BYTE),
        }
    }
}

impl CompileOptions {
    /// Enable the `--gnu` identity predefines.
    pub fn with_gnu(mut self, gnu: bool) -> Self {
        self.gnu = gnu;
        self
    }
    /// Claim GNU C `version` in the identity macros (`-fgnuc-version=`).
    pub fn with_gnuc_version(mut self, version: Option<[u32; 3]>) -> Self {
        self.gnuc_version = version;
        self
    }
    /// Enable the `--msvc` MSVC identity predefines.
    pub fn with_msvc(mut self, msvc: bool) -> Self {
        self.msvc = msvc;
        self
    }
    /// ELF class of the object being produced; the assembler's
    /// starting code mode follows it.
    pub fn with_elf_class(mut self, class: crate::c5::ElfClass) -> Self {
        self.elf_class = class;
        self
    }
    /// x86-64 code model of the object being produced (`-mcmodel`).
    pub fn with_code_model(mut self, model: crate::c5::CodeModel) -> Self {
        self.code_model = model;
        self
    }
    /// Narrow `wchar_t` to an unsigned 16-bit type (`-fshort-wchar`).
    pub fn with_short_wchar(mut self, on: bool) -> Self {
        self.short_wchar = on;
        self
    }
    /// The macOS deployment target (`-mmacosx-version-min=`).
    pub fn with_macos_min(mut self, version: Option<u32>) -> Self {
        self.macos_min = version;
        self
    }

    pub fn with_no_fp_regs(mut self, on: bool) -> Self {
        self.no_fp_regs = on;
        self
    }

    pub fn with_x86_features(mut self, features: crate::c5::X86Features) -> Self {
        self.x86_features = features;
        self
    }

    pub fn with_aarch64_features(mut self, features: Option<crate::c5::Aarch64Features>) -> Self {
        self.aarch64_features = features;
        self
    }

    /// See [`Self::cpu_name`] and [`Self::x86_isa_chosen`].
    pub fn with_cpu_choice(mut self, cpu_name: Option<String>, x86_isa_chosen: bool) -> Self {
        (self.cpu_name, self.x86_isa_chosen) = (cpu_name, x86_isa_chosen);
        self
    }

    /// Enable or disable WebAssembly 128-bit SIMD (`-msimd128`).
    pub fn with_wasm_simd128(mut self, on: bool) -> Self {
        self.wasm_simd128 = on;
        self
    }

    /// Enable or disable WebAssembly tail calls (`-mtail-call`).
    pub fn with_wasm_tail_call(mut self, on: bool) -> Self {
        self.wasm_tail_call = on;
        self
    }

    /// Enable or disable WebAssembly exception handling (`-fwasm-exceptions`).
    pub fn with_wasm_exceptions(mut self, on: bool) -> Self {
        self.wasm_exceptions = on;
        self
    }

    /// Enable or disable WebAssembly threads/atomics (`-matomics`).
    pub fn with_wasm_atomics(mut self, on: bool) -> Self {
        self.wasm_atomics = on;
        self
    }
    /// Initialize the automatic objects the program leaves
    /// uninitialized (`-ftrivial-auto-var-init=`).
    pub fn with_auto_var_init(mut self, mode: AutoVarInit) -> Self {
        self.auto_var_init = mode;
        self
    }
    /// Take the standard library headers off the `#include` search
    /// (`-nostdinc`).
    pub fn with_nostdinc(mut self, on: bool) -> Self {
        self.nostdinc = on;
        self
    }
    /// Files `#include` and `#embed` read ahead of the filesystem, keyed by
    /// their path from the working directory: an embedder with no
    /// filesystem supplies a program's headers this way, and the include
    /// search finds them through the directories it would probe on disk.
    pub fn with_files(mut self, files: alloc::collections::BTreeMap<String, Vec<u8>>) -> Self {
        self.files = files;
        self
    }
    /// The same, keeping the compiler's own headers (`-nostdlibinc`).
    pub fn with_nostdlibinc(mut self, on: bool) -> Self {
        self.nostdlibinc = on;
        self
    }
    /// Name the compiler's include directory (`-print-file-name=include`).
    pub fn with_compiler_include_dir(mut self, dir: Option<String>) -> Self {
        self.compiler_include_dir = dir;
        self
    }
    /// Whether the C library's headers are off the `#include` search.
    fn library_headers_withdrawn(&self) -> bool {
        self.nostdinc || self.nostdlibinc
    }
    /// Stop treating a library function's own name as a builtin
    /// (`-fno-builtin`).
    pub fn with_no_builtin(mut self, on: bool) -> Self {
        self.no_builtin = on;
        self
    }
    pub fn with_lax_vectors(mut self, lax: Option<LaxVectors>) -> Self {
        self.lax_vectors = lax;
        self
    }
    /// The same for the named library functions (`-fno-builtin-<name>`).
    pub fn with_no_builtin_fns(mut self, names: Vec<String>) -> Self {
        self.no_builtin_fns = names;
        self
    }
    /// Expand the string functions of `ops` inline (`-finline-stringops`).
    pub fn with_inline_stringops(mut self, ops: InlineStringOps) -> Self {
        self.inline_stringops = ops;
        self
    }
    /// Compile for a freestanding implementation (`-ffreestanding`).
    pub fn with_freestanding(mut self, on: bool) -> Self {
        self.freestanding = on;
        self
    }
    /// Refuse a definition that takes the unit's static storage past
    /// `bytes`; see [`Self::static_storage_limit`].
    pub fn with_static_storage_limit(mut self, bytes: usize) -> Self {
        self.static_storage_limit = Some(bytes);
        self
    }
    /// Stop a line's macro expansion at `tokens`; see
    /// [`Self::macro_expansion_limit`].
    pub fn with_macro_expansion_limit(mut self, tokens: usize) -> Self {
        self.macro_expansion_limit = Some(tokens);
        self
    }

    /// Whether the auto-include retry may not declare `name`. The headers
    /// it splices in are hosted ones (C17 4p6), so `-ffreestanding`
    /// withdraws it; `-fno-builtin` withdraws it for every library name
    /// and `-fno-builtin-<name>` for that name; under `-nostdinc` and
    /// `-nostdlibinc` the header the retry would splice in is off the
    /// search, and a preprocessed unit includes nothing. The
    /// undeclared-function error stands instead.
    pub fn declines_auto_include(&self, name: &str) -> bool {
        self.library_headers_withdrawn()
            || self.freestanding
            || self.no_builtin
            || self.preprocessed
            || self.no_builtin_fns.iter().any(|n| n == name)
    }

    /// Define signed overflow to wrap (`-fwrapv`). See [`Self::wrapv`].
    pub fn with_wrapv(mut self, on: bool) -> Self {
        self.wrapv = on;
        self
    }

    /// The runtime checks to insert (`-fsanitize=`).
    pub fn with_sanitize(mut self, sanitize: sanitize::Sanitize) -> Self {
        self.sanitize = sanitize;
        self
    }

    /// Select where products contract (`-ffp-contract=`).
    pub fn with_fp_contract(mut self, mode: FpContract) -> Self {
        self.fp_contract = mode;
        self
    }

    /// Select plain `char`'s signedness (`-fsigned-char` /
    /// `-funsigned-char`); `None` restores the target default.
    pub fn with_char_signed(mut self, signed: Option<bool>) -> Self {
        self.char_signed = signed;
        self
    }

    /// Whether plain `char` is signed in this unit: the target ABI's
    /// choice unless an explicit flag overrode it. Every site that
    /// depends on the signedness -- the `__CHAR_UNSIGNED__` predefine,
    /// `#if` character constants, the lexer's constant folding and the
    /// `char` type tag -- resolves it here.
    pub fn plain_char_signed(&self, target: Target) -> bool {
        self.char_signed
            .unwrap_or_else(|| target.plain_char_signed())
    }

    /// Mark the input as assembler-with-cpp (a `.S` unit).
    pub fn with_asm_source(mut self, on: bool) -> Self {
        self.asm_source = on;
        self
    }
    /// Select the GNU89 inline linkage model as the unit default
    /// (`-fgnu89-inline`).
    pub fn with_gnu89_inline(mut self, on: bool) -> Self {
        self.gnu89_inline = on;
        self
    }
    /// Select which trailing array members are flexible
    /// (`-fstrict-flex-arrays=N`).
    pub fn with_strict_flex_arrays(mut self, level: u8) -> Self {
        self.strict_flex_arrays = level;
        self
    }
    /// Select the GNU dialect (`-std=gnu*`) over strict ISO (`-std=c*`).
    pub fn with_gnu_dialect(mut self, on: bool) -> Self {
        self.gnu_dialect = on;
        self
    }
    /// Select the edition of the C standard (`-std=`).
    pub fn with_std(mut self, std: CStd) -> Self {
        self.std = std;
        self
    }

    /// The `-W` configuration under the edition's rules.
    fn diag_config(&self) -> crate::c5::diag::Config {
        let mut config = self.diag.clone();
        config.pre_c99(self.std.pre_c99());
        config
    }
    /// Replace trigraphs in translation phase 1.
    pub fn with_trigraphs(mut self, trigraphs: bool) -> Self {
        self.trigraphs = trigraphs;
        self
    }
    /// Replace the `-D` predefine list.
    pub fn with_defines(mut self, defines: Vec<(String, String)>) -> Self {
        self.defines = defines;
        self
    }
    /// Replace the `-U` undefine list.
    pub fn with_undefines(mut self, undefines: Vec<String>) -> Self {
        self.undefines = undefines;
        self
    }
    /// Enable the `-O` predefines. See [`Self::optimize`].
    pub fn with_optimize(mut self, on: bool) -> Self {
        self.optimize = on;
        self
    }
    /// See [`Self::vla_larger_than`].
    pub fn with_vla_larger_than(mut self, bound: Option<u64>) -> Self {
        self.vla_larger_than = bound;
        self
    }
    /// Replace the `-I` include-search-path list.
    pub fn with_include_paths(mut self, include_paths: Vec<String>) -> Self {
        self.include_paths = include_paths;
        self
    }
    /// Replace the `-iquote` (quoted-include-only) search-path list.
    pub fn with_embed_paths(mut self, paths: Vec<String>) -> Self {
        self.embed_paths = paths;
        self
    }

    pub fn with_quote_include_paths(mut self, paths: Vec<String>) -> Self {
        self.quote_include_paths = paths;
        self
    }
    /// Replace the `-isystem` directory list.
    pub fn with_isystem_paths(mut self, paths: Vec<String>) -> Self {
        self.isystem_paths = paths;
        self
    }
    /// Replace the system header directories (probed after the bundled
    /// headers).
    pub fn with_system_include_paths(mut self, paths: Vec<String>) -> Self {
        self.system_include_paths = paths;
        self
    }
    /// Replace the on-disk overlay roots of the compiler's own headers.
    pub fn with_own_header_roots(mut self, paths: Vec<String>) -> Self {
        self.own_header_roots = paths;
        self
    }
    /// Replace the `-include FILE` force-include list.
    pub fn with_force_includes(mut self, force_includes: Vec<String>) -> Self {
        self.force_includes = force_includes;
        self
    }
    /// Fix the translation time. See [`Self::translation_time`].
    pub fn with_translation_time(mut self, secs: Option<i64>) -> Self {
        self.translation_time = secs;
        self
    }
    /// Set the source-file label used in diagnostics.
    pub fn with_source_label(mut self, label: impl Into<String>) -> Self {
        self.source_label = label.into();
        self
    }
    /// Flip include tracking on or off. See [`Self::track_includes`].
    pub fn with_track_includes(mut self, on: bool) -> Self {
        self.track_includes = on;
        self
    }
    /// See [`Self::keep_pragmas`].
    pub fn with_keep_pragmas(mut self, on: bool) -> Self {
        self.keep_pragmas = on;
        self
    }
    /// See [`Self::preprocessed`].
    pub fn with_preprocessed(mut self, on: bool) -> Self {
        self.preprocessed = on;
        self
    }
    /// Install the levels the `-W` family selected. See
    /// [`Self::diag`].
    pub fn with_diag(mut self, config: crate::c5::diag::Config) -> Self {
        self.diag = config;
        self
    }
    /// Export every non-static function. See
    /// [`Self::export_all_functions`].
    pub fn with_export_all_functions(mut self, on: bool) -> Self {
        self.export_all_functions = on;
        self
    }
    /// See [`Self::default_visibility`].
    pub fn with_default_visibility(mut self, v: Option<crate::c5::program::SymVisibility>) -> Self {
        self.default_visibility = v;
        self
    }
    /// Drop the "must define main" requirement. Returns a
    /// `Program` with `entry_pc = 0` / `entry_name = None`
    /// when no entry function is defined, instead of erroring.
    /// Used by the relocatable `-c` path where the entry is a
    /// link-time decision.
    pub fn with_no_entry_point(mut self, on: bool) -> Self {
        self.no_entry_point = on;
        self
    }
    /// See [`Self::own_source`].
    pub fn with_own_source(mut self, on: bool) -> Self {
        self.own_source = on;
        self
    }
    /// See [`Self::prototypes`].
    pub fn with_prototypes(mut self, on: bool) -> Self {
        self.prototypes = on;
        self
    }
    /// See [`Self::aro_args`].
    #[cfg(feature = "zig")]
    pub fn with_aro_args(mut self, args: crate::c5::preprocessor::aro::Args) -> Self {
        self.aro_args = args;
        self
    }

    /// See [`Self::zig_translate`].
    pub fn with_zig_translate(mut self, on: bool) -> Self {
        self.zig_translate = on;
        self
    }
    /// See [`Self::link_defined_fns`].
    pub fn with_link_defined_fns(mut self, names: Vec<String>) -> Self {
        self.link_defined_fns = names;
        self
    }
}

/// Ephemeral side-channel state passed between parser layers --
/// the "stuff a deeper parse needs to relay back to its caller
/// without bloating its return type." Groups the
/// declarator-handoff flags, the array-decay sizeof recovery
/// channel, and the function-pointer chain-depth tracker into
/// one carrier so the
/// `Compiler` field list reads as "lexer + symbols + codegen
/// output + transient state" instead of eleven loose fields.
/// Sentinel `array_size` for a C99 6.7.6.2 variable-length array
/// declarator: distinct from `0` (scalar), `> 0` (constant array),
/// and `-1` (deferred / flexible `T x[]`). The dimension expression
/// rides on `Pending::vla_dim_expr`.
pub(in crate::c5::compiler) const VLA_ARRAY_SIZE: i64 = -2;

/// The size slot of a variable-length array type whose size a prototype
/// leaves unspecified (C99 6.7.5.2p4); no frame holds it, and a
/// definition gives the parameter its evaluated type on entry.
pub(in crate::c5::compiler) const VLA_UNSPECIFIED_SLOT: i64 = i64::MIN;

#[derive(Debug)]
pub(in crate::c5::compiler) struct Pending {
    /// Side channel from the base-type parsers
    /// (`parse_decl_base_type`, the inline base-type loop in
    /// `run_compile`, and `parse_aggregate_body`) to the
    /// function-decl path: set to `true` when the just-consumed
    /// base spelled bare `void`, `false` otherwise. The type
    /// encoding itself collapses both `void` and `char` to
    /// `Ty::Char | UNSIGNED_BIT` (so `void *` arithmetic,
    /// sizeof, struct-field layout, and function-pointer
    /// encoding stay byte-identical to the legacy void-as-char
    /// behavior); the void-ness is carried out-of-band here.
    /// Cleared at the start of every base-type parse and
    /// consumed by the function-decl path right after
    /// `parse_declarator` returns -- `returns_void` on the
    /// function's symbol is set when the flag is true *and* the
    /// declarator added no leading `*`s.
    pub base_was_void: bool,

    /// The last base-type parse read specifiers naming no type and took
    /// `int` (C99 6.7.2p2); the declaration or type name reports it.
    pub base_implicit_int: bool,

    /// Side channel from `parse_decl_base_type`: the base specifiers
    /// included a `const` qualifier. The declaration path reads it to mark
    /// a plain integer-scalar object `const`-qualified so a later constant
    /// expression can fold its value (C99 6.6 leaves this to the
    /// implementation; common practice folds `const int N = ...`).
    pub base_is_const: bool,

    /// Side channel from `parse_decl_base_type`: the base specifiers
    /// included `restrict`, and the symbol-table index of the typedef
    /// they named the base type through. Debug info only -- nothing
    /// else reads either, so neither reaching a declaration it does
    /// not belong to can change generated code.
    pub spell_base_const: bool,
    pub spell_base_restrict: bool,
    pub spell_base_typedef: Option<u32>,
    pub spell_base_addr_space: (u32, u8),

    /// Side channel from `parse_decl_base_type`: the base type named an
    /// enum tag that has no definition yet, so it took `int`.
    pub base_enum_tag: Option<u32>,

    /// Side channel from `parse_declarator` to `run_compile`: when
    /// the declarator's nested-paren branch encounters a "function
    /// returning function pointer" shape (`T (*name(args1))(args2)`),
    /// it parses `args1` via `parse_function_params` and stashes
    /// them here so the caller can bind `name` as a function and
    /// continue with the body. `args2` is consumed as a no-op via
    /// the trailing-decoration loop. None when the declarator
    /// wasn't this shape.
    pub fn_params: Option<function::ParsedParams>,

    /// Side channel from `parse_declarator` to its caller: when
    /// the declarator was function-pointer-shaped, this is the
    /// number of pointer levels between the resulting variable's
    /// loaded value and the underlying fn-pointer rvalue, plus 1
    /// (matching `Symbol::fn_ptr_indirection`'s convention).
    /// `None` when the declarator wasn't fn-pointer-shaped, so
    /// the caller doesn't have to clear a stale value before
    /// each parse. The caller takes() the value when binding the
    /// symbol.
    pub fn_ptr_indirection: Option<i64>,

    /// Companion to `fn_ptr_indirection`: fn-pointer lineage of the
    /// value a call through the declared pointer returns, in the same
    /// plus-1 convention (0 = no lineage, 1 = the result IS a fn
    /// pointer). Set by `parse_declarator` when signature-bearing
    /// declarator groups enclose the innermost one
    /// (`int (*(*p)(int))(int)` records indirection 1, return
    /// lineage 1), taken alongside `fn_ptr_indirection`.
    pub fn_ptr_ret_indirection: i64,

    /// Set by a `parse_declarator` frame whose parenthesised group
    /// carried its own function signature; the enclosing frame takes it
    /// after the nested recursion to learn the fn-pointer lineage was
    /// already fixed by an inner group, so the enclosing pointer levels
    /// belong to the return type (`fn_ptr_ret_indirection`), not to
    /// `fn_ptr_indirection`.
    pub fn_ptr_group_resolved: bool,

    /// Set by a declarator frame before it parses its parenthesised inner
    /// declarator, which then continues the same entity's function types.
    pub declarator_in_group: bool,
    /// The function types a declarator spells past its entity's own,
    /// innermost first, results unset, with the pointer levels from the
    /// previous result to each (`int (*(*f)(void))(int)` spells `(int)` one
    /// level past `(void)`).
    pub fn_ret_chain: alloc::vec::Vec<(crate::c5::symbol::FnType, i64)>,
    /// Pointer levels of the entity's declarator the own signature and
    /// `fn_ret_chain` account for.
    pub fn_chain_levels: i64,
    /// Array levels the declarator's groups derived since its last
    /// signature (`(*f(void))[3]`), counted into the next chain depth.
    pub fn_chain_array_levels: i64,
    /// Pointer levels the declarator applies to its base type before its
    /// outermost signature: the base's function type lies these levels,
    /// plus `fn_chain_array_levels`, below that signature's result.
    pub fn_base_levels: i64,
    /// Pointer levels of the declarator frames enclosing a group's content.
    pub declarator_path_levels: i64,
    /// The declarator spelled its entity's own signature.
    pub fn_own_sig: bool,
    /// The base type's function type at the entity's declarator start,
    /// the result of the last signature the declarator adds.
    pub fn_decl_base: Option<(crate::c5::symbol::FnType, i64)>,

    /// Set when the base type of the declarator currently being parsed
    /// came from a function-TYPE typedef (`typedef RET F(args)`), so the
    /// declarator absorbs the first `*` (it forms the pointer-to-function
    /// the typedef already half-encodes). Consumed and cleared by
    /// `parse_declarator`.
    pub base_is_function_type: bool,

    /// Set by `parse_declarator` when the declared identifier has a bare
    /// function type: the base came from a function-TYPE typedef and no
    /// pointer level was added (`F name`, not `F *name`). Per C99 6.9.1 such
    /// an identifier is a function declaration, not a function-pointer object.
    /// Read once by the file-scope declaration path.
    pub bare_function_type_declarator: bool,

    /// Inner dimensions (below the outermost) for the next
    /// `collect_array_initializer` call, outermost first. Set by
    /// callers from the declarator's `array_dims[1..]` so a nested
    /// `{ ... }` at each level can be zero-padded to the element count
    /// its sub-array spans (the product of the dimensions below it),
    /// keeping every level on the right stride for N-dim arrays. Empty
    /// means "flatten without padding" (1D arrays, struct-array
    /// initializers that own their layout). The collector reads-and-
    /// clears this on entry and reinstates the tail before recursing
    /// into a nested brace.
    pub init_inner_dims: alloc::vec::Vec<i64>,

    /// Target array bound for the next `collect_array_initializer`
    /// call. Set by callers that know the declarator's `[N]` so
    /// the string-literal branch can drop the trailing NUL when
    /// the literal would otherwise overflow by exactly one byte
    /// per C99 6.7.8p14. Zero means "no bound" (deferred-size
    /// array). Read-and-cleared on entry.
    pub init_target_array_size: i64,

    /// Set whenever the most recent `expr()` step ended with an
    /// array-decay-to-pointer (a bare array variable, or a
    /// struct field whose declared shape is `T xs[N]`). Carries
    /// the array's element count so `sizeof(<expr>)` can return
    /// `array_size * sizeof(elem)` instead of the decayed
    /// pointer's `sizeof(T*) = 8`. Cleared at the top of every
    /// `expr()` call so a previous decay doesn't leak into an
    /// unrelated sizeof.
    /// Side channel from the base-type parsers to the declarator-
    /// binding sites: when the base type was a typedef whose
    /// alias resolved to an array, this carries the typedef's
    /// element count so the bound declarator can inherit the
    /// array-ness. C99 6.7.7 paragraph 3: a typedef name
    /// "denotes the same type" as its aliased type, including
    /// the array length. Cleared by every base-type parse
    /// (`0` means "not from an array typedef").
    pub typedef_base_array_size: i64,
    /// Dimension list (outermost first) accompanying
    /// `typedef_base_array_size` when the typedef alias is a
    /// multi-dimensional array; empty for a 1-D alias. It, the count and
    /// `typedef_base_zero_len` describe one array and are written
    /// together, through [`Pending::set_base_array`] and
    /// [`Pending::clear_base_array`].
    pub typedef_base_array_dims: alloc::vec::Vec<i64>,
    /// Set alongside `typedef_base_array_size == -1` when the alias is a
    /// zero-length array (`typedef T A[0]`) rather than an incomplete
    /// one (`typedef T A[]`). Both carry the same `-1` count and both
    /// occupy no storage; only the zero-length form is a complete type,
    /// so `sizeof` through it is 0 instead of a diagnostic.
    pub typedef_base_zero_len: bool,
    /// A derivation of the current declarator applies to an array-typedef
    /// base: a pointer to the array or an array of it (C99 6.7.5p4). The
    /// declared entity has the base's array type only when none did
    /// (6.7.7p3): `A x` is `T[N]`, `A *p` and `A *(*f)(void)` are not.
    pub base_array_taken: bool,
    /// Whether a `const` follows the declarator's outermost `*`
    /// (`T *const p`, `T *const a[]`). That qualifier applies to the
    /// declared object itself, unlike a `const` in the specifiers of a
    /// pointer declaration (`const T *p`), which applies to the pointee.
    pub declarator_outer_const: bool,
    /// `declarator_outer_const` for `restrict` (`T *restrict p`).
    /// Debug info only.
    pub declarator_outer_restrict: bool,
    /// `(N, level)` from a pointer-level `__attribute__((address_space(N)))`
    /// in the declarator. Debug info only.
    pub declarator_addr_space: (u32, u8),
    /// Set true while parsing a block-scope object declarator, where
    /// a non-constant array dimension is a C99 6.7.6.2 variable-length
    /// array. Elsewhere (file scope, struct member, typedef, cast,
    /// sizeof) a non-constant dimension is a constraint violation.
    pub vla_allowed: bool,
    /// The declarator's parsed VLA dimension expression, set when the
    /// leading `[expr]` was non-constant and `vla_allowed`. `None` for
    /// a constant-dimension array. Consumed by the local-decl site.
    pub vla_dim_expr: Option<crate::c5::ast::ExprId>,
    /// The byte-count stores of the variable-length arrays a block-scope
    /// declarator's pointer points to, which run where the declaration is
    /// reached (C99 6.8p3). Consumed by the declaration's site.
    pub vm_bound_stores: alloc::vec::Vec<crate::c5::ast::ExprId>,
    /// A parameter's variable inner bounds, by position among its inner
    /// bounds, which its declarator then attaches to the parameter.
    pub vm_param_bounds: alloc::vec::Vec<(usize, Option<function::ParamSize>)>,
    /// True when the declarator's leading dimension was spelled `[0]`.
    /// Both `T x[0]` and `T x[]` reach the object allocators as
    /// `array_size == -1`, but they declare different objects: `[0]` is
    /// a complete GNU zero-length array (`sizeof` 0, no elements), while
    /// empty brackets leave the type incomplete until an initializer or
    /// C99 6.9.2p2 completion supplies a count. Written while a declarator
    /// is parsed; `parse_declarator` scopes it to that declarator and
    /// returns it.
    pub declarator_zero_len_array: bool,
    /// Where the name of the declarator `parse_named_declarator` last read
    /// is: its first identifier, which precedes any parameter list in it
    /// (C17 6.7.6).
    pub declarator_name_at: Option<Site>,
    /// Set by `sizeof_operand_bytes` to the VLA's runtime-byte-count
    /// slot when the operand is a variable-length array (C99
    /// 6.5.3.4p2); the `sizeof` site then emits a runtime load instead
    /// of a constant. `None` for a constant-size operand.
    pub sizeof_vla_size_slot: Option<i64>,
    /// The expression storing a variable-length array type name's size in
    /// that slot, which the `sizeof` evaluates first.
    pub sizeof_vla_store: Option<super::ast::ExprId>,
    /// The `sizeof` operand as a Zig translation spells it.
    pub sizeof_spelling: Option<super::ast::Spelling>,
    /// Set by the constant-expression evaluator when it fails because it
    /// reached a non-constant operand (a runtime identifier, call, ...),
    /// as opposed to a malformed constant (division by zero, ...). Lets
    /// the array-declarator distinguish a C99 6.7.6.2 VLA dimension from
    /// a genuine constant-expression error that must be diagnosed.
    pub const_expr_nonconst: bool,
    /// Set by the constant-expression evaluator when a fold consumed a
    /// compound literal, which denotes an object (C99 6.5.2.5p4) rather
    /// than a value; `__builtin_constant_p` answers 0 for such an operand.
    pub const_expr_compound_literal: bool,
    /// The function type a function or function-pointer typedef, `typeof`
    /// or `__auto_type` base names, which a declarator spelling its own
    /// signature replaces with that signature's (its result's type is the
    /// one `take_decl_ret_fn` builds). `None` for any other base type;
    /// cleared by every base-type parse.
    pub fn_ptr_type: Option<crate::c5::symbol::FnType>,
    /// The convention the attributes of the declarator group being parsed
    /// name for the signature after it (GNU attribute syntax).
    pub group_conv: Option<crate::c5::target::CallConv>,
    /// The declarator group being parsed opens with a block pointer.
    pub group_block: bool,
    /// Fn-pointer lineage of the return value of the function pointer an
    /// in-progress postfix call will call (`tbl[i](args)`, `(*fp)(args)`),
    /// in `Symbol::fn_ptr_ret_indirection`'s plus-1 convention. Set at the
    /// identifier, array-decay and member sites, kept across a subscript
    /// index and cleared at each statement; the postfix call arm takes it
    /// to seed `fn_ptr_chain_depth` when the result is a function pointer.
    pub indirect_callee_ret_fn_ptr: i64,
    /// Set while parsing a function-pointer declarator's parameter list.
    /// The parameters form a prototype: their names are irrelevant, so
    /// `parse_function_params` records each type without binding the name
    /// (a named parameter that shadows an enclosing function's parameter --
    /// a callback type nested in another prototype -- must not trip the
    /// duplicate-parameter check).
    pub parsing_fn_ptr_proto: bool,
    /// Set while parsing a struct/union member's declarator, carrying the
    /// member identifier's pre-declarator symbol entry. C99 6.2.3 puts
    /// members in their own name space, but the declarator parser writes
    /// the shared symbol slot (class, type, array shape); the aggregate
    /// path restores this snapshot so an object of the same name keeps its
    /// own declaration.
    pub member_decl_save: Option<(usize, alloc::boxed::Box<crate::c5::symbol::Symbol>)>,
    pub in_member_declarator: bool,
    /// Array shape (`inner_array_size`, `array_dims`) the identifier a
    /// declarator just bound carried before that declarator overwrote it.
    /// The scope save runs after the declarator, so it would otherwise
    /// record the new binding's shape as the outer one's (C99 6.2.1p4).
    /// Taken by `shadow_symbol` / `capture_block_shadow` for that symbol.
    pub declarator_prior_shape: Option<(usize, i64, alloc::vec::Vec<i64>)>,
    /// Set by `parse_function_params` immediately before the per-parameter
    /// `parse_declarator` call and taken (cleared) at the top of that call,
    /// so it applies only to the parameter's own declarator and not to any
    /// nested one. In parameter position a function-typed declarator
    /// `RET (name)(args)` decays to a pointer to function (C99 6.7.5.3p8),
    /// the same as `RET (*name)(args)`.
    pub param_decl_context: bool,
    /// The element count of the array the value just parsed decayed from
    /// (C99 6.3.2.1p3), its elements of the type the value points to: the
    /// outermost bound, -1 for a zero-length array, 0 for no array.
    pub last_array_decay_size: i64,

    /// Full dimension list, outermost first, of the array expression that
    /// most recently decayed to a pointer. `&arr` reads it to rebuild the
    /// pointer-to-array aggregate (C99 6.5.3.2p3), where
    /// `last_array_decay_size` holds only the outermost dimension. Cleared
    /// the same way so it doesn't leak.
    pub last_array_decay_dims: alloc::vec::Vec<i64>,
    /// The array type (struct id) of the variable-length array the value
    /// just parsed decayed from, for `&`, `sizeof` and `typeof`.
    pub last_array_decay_vla: Option<usize>,

    /// Set by `parse_typeof_specifier` to true when its operand was an
    /// array type (a bare array expression or an array-shaped type name).
    /// `__builtin_types_compatible_p` reads it so `typeof(arr)` compares
    /// unequal to `typeof(&arr[0])` (C99 6.7.6.2 array vs pointer), which
    /// the flat type system otherwise collapses through array-to-pointer
    /// decay. Consumed and reset by each `parse_generic_type_name` reader.
    pub typeof_operand_was_array: bool,

    /// Element count of a 1D array expression operand of `typeof`,
    /// captured before the unevaluated parse restores the decay
    /// markers. `parse_typeof_specifier` moves it onto
    /// `typedef_base_array_size` so a declarator through the specifier
    /// gets the dimension, mirroring an array typedef base.
    pub typeof_operand_array_size: i64,

    /// Byte width of a `typeof` operand that decayed with its byte count
    /// recorded (a string literal, a row a subscript or `*` selects).
    /// Without recorded bounds `parse_typeof_specifier` recovers the
    /// element count as `bytes / sizeof(elem)`, so the specifier is the
    /// array type rather than the decayed element pointer.
    pub typeof_operand_array_bytes: i64,

    /// Exact dimensions of a `typeof` operand that decayed from an
    /// array whose full shape is known (a pointer-to-array deref / row
    /// select, or a zero-length array). Outermost first; -1 marks an
    /// unspecified bound and 0 a zero-length one, matching the type-name
    /// dims encoding. Preferred over the count / byte channels, which
    /// cannot express those bounds or a multi-dimensional row.
    pub typeof_operand_array_dims: alloc::vec::Vec<i64>,

    /// Companion to `last_array_decay_size` where the decay knows the
    /// array's byte size directly: a row a subscript or unary `*` selects
    /// through a pointer to an array, a string literal, a
    /// multi-dimensional compound literal. `sizeof` prefers it. Cleared
    /// the same way as `last_array_decay_size` so it doesn't leak.
    pub last_array_decay_bytes: i64,

    /// The object the running expression designates, for
    /// `__builtin_object_size`. Taken at the top of every postfix step
    /// and re-set by the steps that keep designating one, so it never
    /// outlives the step that set it.
    pub object_ref: Option<ObjectRef>,

    /// Operands of `__builtin_object_size` being parsed. `object_ref`
    /// is maintained only inside one, so no other translation pays for
    /// the constant folds the tracking needs.
    pub object_size_operands: u32,

    /// Depth from the value currently in the accumulator down to
    /// a function-pointer rvalue, or -1 if the running expression
    /// has no function-pointer lineage. Concretely:
    ///
    ///   * 0  -- value IS a fn pointer; one more unary `*` is the
    ///           C function-pointer-decay no-op.
    ///   * N>0 -- N more derefs to reach the fn pointer.
    ///   * -1 -- not in a fn-ptr-tracked chain; existing behavior.
    ///
    /// Seeded by the identifier-load path from
    /// `Symbol::fn_ptr_indirection` and updated by unary `*` /
    /// `&`. Cleared by `mark_emit_other` so any unrelated emit
    /// invalidates the trace; identifier loads and `*` re-set it
    /// when applicable. Used to suppress the spurious `Li` that
    /// the existing unary `*` handler would emit when chasing a
    /// function pointer whose return type is itself a pointer
    /// (so the post-`*` type still satisfies `is_pointer_ty` and
    /// the call-site fallback can't fire).
    pub fn_ptr_chain_depth: i64,

    /// True when `fn_ptr_chain_depth` describes an array's *element*
    /// rather than the value in hand: an array of function pointers
    /// decays to a pointer to one, and the decay seeds the depth from
    /// the element so `(*arr[i])(...)` still sees the 6.3.2.1p4 no-op.
    /// Cleared with `fn_ptr_chain_depth`.
    pub fn_ptr_depth_is_array_elem: bool,

    /// Symbol index of the Token::Loc whose value was loaded by
    /// the most recently emitted scalar load (`LoadKind::I64` /
    /// `LoadKind::U8` / `LoadKind::I16` / `LoadKind::I32`, or the fused local-load
    /// shorthand) in the identifier-rvalue path. The
    /// assignment / address-of
    /// callers consult this when they pop or rewrite that
    /// trailing load: if the load is removed before the
    /// program text is finalized, the symbol's was_read flag
    /// must be reverted to its prior state -- the load never
    /// ran, but the symbol may still have been read by an
    /// earlier expression. Cleared by `mark_emit_scalar_load`
    /// whenever a scalar load lands at the tail through a path
    /// that is not the identifier-rvalue branch (field access,
    /// array indexing, deref, bitfield extraction) so a downstream
    /// pop/rewrite does not retract was_read from a symbol
    /// whose load is no longer trailing.
    pub last_loaded_local: Option<usize>,

    /// `was_read` value the most recently parsed identifier
    /// load saw on the symbol immediately before flipping it
    /// to true. Captured in lockstep with `last_loaded_local`
    /// so `take_last_loaded_local` can restore the prior state
    /// when the load gets popped or rewritten -- preserving
    /// reads recorded by earlier expressions in the function.
    pub last_loaded_local_prior_was_read: bool,

    /// `pending_stores` value the most recently parsed
    /// identifier load saw on the symbol immediately before
    /// clearing it. Captured in lockstep with
    /// `last_loaded_local` so a tentative load that the
    /// surrounding assignment / address-of rewrites does not
    /// permanently drop the dead-store entries -- they restore
    /// alongside `was_read`.
    pub last_loaded_local_prior_pending: Vec<crate::c5::diag::Site>,

    /// The latest scalar assignment to a local, with the local and the
    /// `was_read` it marked: an assignment whose value is used reads its
    /// left operand, as `-Wunused-but-set-variable` counts it, and a
    /// context discarding that value restores the flag.
    pub value_assignment: Option<(crate::c5::ast::ExprId, usize, bool)>,

    /// AST id of the rhs expression that the bitfield write path
    /// (`emit_bitfield_access`'s Assign branch) just parsed. The
    /// storage emit the same routine produces afterwards triggers
    /// `ast_apply_assign`, which clears `ast_acc` -- so the
    /// caller can't observe the rhs from `ast_acc`. Captured
    /// here before the store runs and read by the Member handler
    /// in `expr.rs` to build `Expr::BitfieldAssign`. `None`
    /// outside the bitfield-assign window.
    pub bf_assign_rhs: Option<crate::c5::ast::ExprId>,

    /// True while the trailing emit is an indirect-call shape
    /// (the indirect-call tag, optionally followed by a
    /// stack-arg cleanup). Set at the indirect-call site,
    /// preserved across the matching cleanup, cleared by any
    /// other emit. Read by
    /// `Self::last_emit_was_indirect_call` to suppress the
    /// type-warning on `T x = fp();` shapes where c5 can't see
    /// the callee's return type.
    pub last_emit_was_indirect_call: bool,

    /// True while the trailing emit is a literal-zero integer
    /// immediate. Set by `emit_imm(0)`, cleared by every other
    /// emit. Read by
    /// `Self::last_emit_is_zero` to suppress the NULL-idiom
    /// warning on `pointer = 0`.
    pub last_imm_was_zero: bool,

    /// Number of grouping parentheses stripped from around a compound
    /// literal by `skip_opt_compound_literal_cast` (`((T){...})`,
    /// C99 6.5.1/6.5.2.5). The aggregate-initializer dispatch consumes
    /// this many closing `)` after the literal's brace list. 0 when the
    /// literal carried no surrounding parentheses.
    pub compound_lit_close_parens: i64,

    /// Alignment (bytes) carried by the base type of the declaration
    /// under parse, from a typedef whose type has a GNU
    /// `aligned(N)` attribute. Distinct from `attrs.align` (an object /
    /// member `_Alignas`, raise-only): a type attribute sets the
    /// alignment and may lower it below the natural value, so the
    /// struct-field layout uses it to replace the field's natural
    /// alignment rather than raising it. Seeded when a typedef-name
    /// resolves as a base type; 0 for a type with natural alignment.
    pub type_align: i64,
    /// The attributes and function specifiers of the declaration under
    /// parse.
    pub attrs: DeclAttrs,
    /// A consumed `register` storage-class specifier. Gates the GNU
    /// explicit-register `asm("reg")` declarator suffix; a plain
    /// `register` without the suffix stays the historical no-op hint.
    pub saw_register_storage: bool,
    /// Set by an `__auto_type` base-type parse: the declaration must
    /// hold exactly one declarator. The declaration takes it after its
    /// specifiers, before an initializer can declare anything.
    pub auto_type_single_declarator: bool,
}

/// The attributes and function specifiers a declaration names (GNU
/// attribute syntax, C99 6.7.4). Those among the declaration specifiers
/// apply to every declarator, those in or after a declarator to it alone,
/// so a declaration snapshots the value after its specifiers and restores
/// it at each declarator.
#[derive(Clone, Debug, Default)]
pub(super) struct DeclAttrs {
    /// `unused` / `[[maybe_unused]]` (C23 6.7.12.4): no unused-variable
    /// diagnostic for the declared locals.
    pub maybe_unused: bool,
    pub transparent_union: bool,
    pub designated_init: bool,
    /// `_Alignas(N)` / `aligned(N)` / `__declspec(align(N))`, 0 for none.
    pub align: i64,
    /// The `_Alignas(N)` share of `align`: C11 6.7.5 makes it raise-only and
    /// an alignment below the type's a constraint violation, where a GNU
    /// `aligned(N)` on a variable sets the alignment and may lower it.
    pub alignas: i64,
    /// Member-level `packed`: the field's alignment is 1, whatever the
    /// aggregate's own `packed`.
    pub packed: bool,
    /// `vector_size(N)` in bytes, 0 for none.
    pub vector_size: i64,
    /// `mode(M)` as `(bytes, is_float)`, for the base type of an enum and
    /// the declared type of an object, member or typedef.
    pub mode: Option<(u8, bool)>,
    /// `__declspec(thread)`.
    pub thread_local: bool,
    /// `__declspec(dllexport)`: the name joins the export list, as by
    /// `#pragma export`.
    pub dllexport: bool,
    /// `__declspec(dllimport)`, see [`dllimport`].
    pub dllimport: bool,
    pub constructor: bool,
    pub destructor: bool,
    /// The `N` of `constructor(N)` / `destructor(N)`.
    pub init_priority: Option<u32>,
    /// The symbol of `cleanup(fn)`'s function, called with the variable's
    /// address at each exit from its scope.
    pub cleanup: Option<usize>,
    /// `uninitialized`: the object is left out of `-ftrivial-auto-var-init`.
    pub uninitialized: bool,
    pub weak: bool,
    pub selectany: bool,
    /// `ms_abi` / `sysv_abi`, normalized against the target: `Target` is the
    /// target's own, including where the attribute is inert.
    pub call_conv: Option<crate::c5::target::CallConv>,
    /// `used`: the definition stays in the object unreferenced.
    pub used: bool,
    /// `visibility(...)`: `Some` of the visibility it names (`Some(None)`
    /// for `"default"`), `None` for the `#pragma GCC visibility` extent's
    /// choice.
    pub visibility: Option<Option<crate::c5::program::SymVisibility>>,
    pub section: Option<alloc::string::String>,
    /// `deprecated`, or unavailable on the target.
    pub deprecated: Option<crate::c5::symbol::Disuse>,
    pub deprecated_type: Option<alloc::boxed::Box<diag::DeprecatedUse>>,
    /// `error("message")` (`true`) or `warning("message")`.
    pub call_diagnostic: Option<(bool, alloc::string::String)>,
    pub patchable_entry: Option<(u32, u32)>,
    /// `nonnull`'s parameters as `(number, (file, line, column))`, 0 for
    /// every pointer parameter, and `returns_nonnull`'s site.
    pub nonnull: Vec<(u32, (u32, u32, u32))>,
    pub returns_nonnull: Option<(u32, u32, u32)>,
    pub no_instrument: bool,
    pub no_stack_protector: bool,
    /// The target `alias("target")` names.
    pub alias: Option<alloc::string::String>,
    /// An `inline` function specifier or the request `always_inline` makes.
    pub is_inline: bool,
    /// `always_inline` / MSVC `__forceinline`; implies `is_inline`.
    pub is_always_inline: bool,
    pub is_noinline: bool,
    /// The `inline` / `__forceinline` specifier itself, which the linkage
    /// model reads (C99 6.7.4p6-p7) and `always_inline` does not set.
    pub saw_inline_specifier: bool,
    /// `gnu_inline`: the GNU89 inline model for the declared function.
    pub is_gnu_inline: bool,
    /// `naked`: no prologue, epilogue or implicit return.
    pub is_naked: bool,
    /// `_Noreturn` / `noreturn` (C11 6.7.4), the keyword or the attribute.
    pub noreturn: bool,
    /// GNU `__attribute__((returns_twice))`: the callee may return more than
    /// once into the caller's frame (like `setjmp`).
    pub returns_twice: bool,
    /// `address_space(N)`: non-generic address space number for DWARF.
    pub addr_space: Option<u32>,
    /// WebAssembly `import_module("...")`, `import_name("...")`, `export_name("...")`.
    pub import_module: Option<alloc::string::String>,
    pub import_name: Option<alloc::string::String>,
    pub export_name: Option<alloc::string::String>,
}

/// The declaration-specifier carriers of an enclosing, still-open
/// declaration, detached while a nested statement block parses (a GNU
/// statement expression in a `typeof` operand or an initializer). The
/// block's own declarations reset or consume these fields on entry, so
/// without the detach the enclosing declaration would read the inner
/// declaration's state -- e.g. `register typeof(({...})) v asm("reg")`
/// losing its storage class.
pub(super) struct DeclSpecifiers {
    saw_register_storage: bool,
    base_is_const: bool,
    type_align: i64,
    attrs: DeclAttrs,
}

impl Pending {
    /// Record the array an array-typedef or `typeof` base names: its element
    /// count (`-1` for an unspecified bound), its bounds when it has more
    /// than one, and whether it is a zero-length array.
    pub(super) fn set_base_array(&mut self, size: i64, dims: alloc::vec::Vec<i64>, zero_len: bool) {
        self.typedef_base_array_size = size;
        self.typedef_base_array_dims = dims;
        self.typedef_base_zero_len = zero_len;
    }

    /// Record that the base names no array.
    pub(super) fn clear_base_array(&mut self) {
        self.set_base_array(0, alloc::vec::Vec::new(), false);
    }

    /// Detach the specifier carriers; the nested block starts clean, as
    /// any declaration does.
    pub(super) fn take_decl_specifiers(&mut self) -> DeclSpecifiers {
        DeclSpecifiers {
            attrs: core::mem::take(&mut self.attrs),
            saw_register_storage: core::mem::take(&mut self.saw_register_storage),
            base_is_const: core::mem::take(&mut self.base_is_const),
            type_align: core::mem::take(&mut self.type_align),
        }
    }

    pub(super) fn restore_decl_specifiers(&mut self, s: DeclSpecifiers) {
        self.attrs = s.attrs;
        self.saw_register_storage = s.saw_register_storage;
        self.base_is_const = s.base_is_const;
        self.type_align = s.type_align;
    }

    /// Detach the declared-type carriers seeded by a base-type or
    /// `typeof` specifier. An attribute argument (`aligned(sizeof(T))`,
    /// `vector_size(N)`, `_Alignas(T)`, ...) re-enters the expression
    /// and type-name parsers, which reset these carriers on entry;
    /// `skip_attribute_specifiers` detaches them around the attribute
    /// so it cannot alter the type of the declarator it annotates.
    pub(super) fn take_decl_type_carriers(&mut self) -> DeclTypeCarriers {
        DeclTypeCarriers {
            base_was_void: core::mem::take(&mut self.base_was_void),
            base_is_const: core::mem::take(&mut self.base_is_const),
            spell_base_const: core::mem::take(&mut self.spell_base_const),
            spell_base_restrict: core::mem::take(&mut self.spell_base_restrict),
            spell_base_typedef: self.spell_base_typedef.take(),
            spell_base_addr_space: core::mem::take(&mut self.spell_base_addr_space),
            base_enum_tag: self.base_enum_tag.take(),
            base_is_function_type: core::mem::take(&mut self.base_is_function_type),
            fn_ptr_indirection: self.fn_ptr_indirection.take(),
            fn_ptr_ret_indirection: core::mem::take(&mut self.fn_ptr_ret_indirection),
            fn_ptr_type: self.fn_ptr_type.take(),
            typedef_base_array_size: core::mem::take(&mut self.typedef_base_array_size),
            typedef_base_array_dims: core::mem::take(&mut self.typedef_base_array_dims),
            typedef_base_zero_len: core::mem::take(&mut self.typedef_base_zero_len),
            typeof_operand_was_array: core::mem::take(&mut self.typeof_operand_was_array),
            type_align: core::mem::take(&mut self.type_align),
        }
    }

    pub(super) fn restore_decl_type_carriers(&mut self, s: DeclTypeCarriers) {
        self.base_was_void = s.base_was_void;
        self.base_is_const = s.base_is_const;
        self.spell_base_const = s.spell_base_const;
        self.spell_base_restrict = s.spell_base_restrict;
        self.spell_base_typedef = s.spell_base_typedef;
        self.spell_base_addr_space = s.spell_base_addr_space;
        self.base_enum_tag = s.base_enum_tag;
        self.base_is_function_type = s.base_is_function_type;
        self.fn_ptr_indirection = s.fn_ptr_indirection;
        self.fn_ptr_ret_indirection = s.fn_ptr_ret_indirection;
        self.fn_ptr_type = s.fn_ptr_type;
        self.set_base_array(
            s.typedef_base_array_size,
            s.typedef_base_array_dims,
            s.typedef_base_zero_len,
        );
        self.typeof_operand_was_array = s.typeof_operand_was_array;
        self.type_align = s.type_align;
    }
}

/// The declared-type carriers of the declaration being parsed, detached
/// while an attribute specifier's arguments parse. See
/// [`Pending::take_decl_type_carriers`].
pub(super) struct DeclTypeCarriers {
    base_was_void: bool,
    base_is_const: bool,
    spell_base_const: bool,
    spell_base_restrict: bool,
    spell_base_typedef: Option<u32>,
    spell_base_addr_space: (u32, u8),
    base_enum_tag: Option<u32>,
    base_is_function_type: bool,
    fn_ptr_indirection: Option<i64>,
    fn_ptr_ret_indirection: i64,
    fn_ptr_type: Option<crate::c5::symbol::FnType>,
    typedef_base_array_size: i64,
    typedef_base_zero_len: bool,
    typedef_base_array_dims: alloc::vec::Vec<i64>,
    typeof_operand_was_array: bool,
    type_align: i64,
}

impl Default for Pending {
    fn default() -> Self {
        Self {
            base_was_void: false,
            base_implicit_int: false,
            base_is_const: false,
            spell_base_const: false,
            spell_base_restrict: false,
            spell_base_typedef: None,
            spell_base_addr_space: (0, 0),
            base_enum_tag: None,
            fn_params: None,
            fn_ptr_indirection: None,
            fn_ptr_ret_indirection: 0,
            fn_ptr_group_resolved: false,
            declarator_in_group: false,
            fn_ret_chain: alloc::vec::Vec::new(),
            fn_chain_levels: 0,
            fn_chain_array_levels: 0,
            fn_base_levels: 0,
            declarator_path_levels: 0,
            fn_own_sig: false,
            fn_decl_base: None,
            base_is_function_type: false,
            bare_function_type_declarator: false,
            init_inner_dims: alloc::vec::Vec::new(),
            init_target_array_size: 0,
            typedef_base_array_size: 0,
            typedef_base_zero_len: false,
            typedef_base_array_dims: alloc::vec::Vec::new(),
            base_array_taken: false,
            declarator_outer_const: false,
            declarator_outer_restrict: false,
            declarator_addr_space: (0, 0),
            vla_allowed: false,
            vla_dim_expr: None,
            vm_bound_stores: alloc::vec::Vec::new(),
            vm_param_bounds: alloc::vec::Vec::new(),
            declarator_zero_len_array: false,
            declarator_name_at: None,
            sizeof_vla_size_slot: None,
            sizeof_vla_store: None,
            sizeof_spelling: None,
            const_expr_nonconst: false,
            const_expr_compound_literal: false,
            fn_ptr_type: None,
            group_conv: None,
            group_block: false,
            indirect_callee_ret_fn_ptr: 0,
            parsing_fn_ptr_proto: false,
            member_decl_save: None,
            in_member_declarator: false,
            declarator_prior_shape: None,
            param_decl_context: false,
            last_array_decay_size: 0,
            last_array_decay_dims: alloc::vec::Vec::new(),
            last_array_decay_vla: None,
            typeof_operand_was_array: false,
            typeof_operand_array_size: 0,
            typeof_operand_array_bytes: 0,
            typeof_operand_array_dims: alloc::vec::Vec::new(),
            last_array_decay_bytes: 0,
            object_ref: None,
            object_size_operands: 0,
            // `-1` means "not in a fn-ptr-tracked chain"; see field
            // docs above.
            fn_ptr_chain_depth: -1,
            fn_ptr_depth_is_array_elem: false,
            last_loaded_local: None,
            last_loaded_local_prior_was_read: false,
            last_loaded_local_prior_pending: Vec::new(),
            value_assignment: None,
            bf_assign_rhs: None,
            last_emit_was_indirect_call: false,
            last_imm_was_zero: false,
            compound_lit_close_parens: 0,
            type_align: 0,
            attrs: DeclAttrs::default(),
            saw_register_storage: false,
            auto_type_single_declarator: false,
        }
    }
}

/// Per-function state of one label name, held in `Compiler::labels`.
#[derive(Clone, Copy)]
pub(super) struct LabelState {
    /// AST slot shared by the label's references and its labeled
    /// statement, allocated on the first mention either way.
    id: super::ast::LabelId,
    /// Set once the labeled statement is parsed. A second one for
    /// the same name violates C99 6.8.1p3.
    defined: bool,
}

/// One `__label__` binding: the key its name interns under, and the
/// block-nesting depth of the declaring block.
struct LocalLabelBinding {
    key: String,
    depth: usize,
}

/// GNU C `__label__` bindings for the blocks open in the current
/// function, keyed by the name's symbol-table index -- the lexer
/// interns one entry per spelling, so a name is a `usize` here.
/// Declaring, resolving and closing a block each cost one map probe
/// per name rather than a scan of the declaring block's list.
#[derive(Default)]
pub(super) struct LocalLabelScopes {
    /// Per name, the bindings currently in scope, innermost last: a
    /// declaration pushes, its block's exit pops. `last()` is the
    /// binding a reference resolves to, so an inner declaration
    /// shadows an outer one.
    active: crate::hash::HashMap<usize, Vec<LocalLabelBinding>>,
    /// Per open block, the names it declared, so its exit pops exactly
    /// its own bindings.
    declared: Vec<Vec<usize>>,
    /// Makes each declaration's key unique within the function, which
    /// keeps two sibling blocks declaring one name apart.
    seq: u32,
}

impl LocalLabelScopes {
    /// Drop every binding. Called at each function start.
    fn clear(&mut self) {
        self.active.clear();
        self.declared.clear();
        self.seq = 0;
    }

    fn open(&mut self) {
        self.declared.push(Vec::new());
    }

    fn close(&mut self) {
        for idx in self.declared.pop().unwrap_or_default() {
            if let crate::hash::Entry::Occupied(mut e) = self.active.entry(idx) {
                e.get_mut().pop();
                if e.get().is_empty() {
                    e.remove();
                }
            }
        }
    }

    /// Bind the name at symbol index `idx` in the innermost open block
    /// and return its key. `None` when that block already declares the
    /// name, which is an error.
    fn declare(&mut self, idx: usize, name: &str) -> Option<String> {
        let depth = self.declared.len();
        if self.innermost(idx).is_some_and(|b| b.depth == depth) {
            return None;
        }
        let key = format!("{name}#{}", self.seq);
        self.seq += 1;
        self.active.entry(idx).or_default().push(LocalLabelBinding {
            key: key.clone(),
            depth,
        });
        self.declared
            .last_mut()
            .expect("a block scope is open while parsing its `__label__` declaration")
            .push(idx);
        Some(key)
    }

    /// The key the name at symbol index `idx` resolves to, or `None`
    /// when no open block declares it (a function-scoped label).
    fn resolve(&self, idx: usize) -> Option<&str> {
        self.innermost(idx).map(|b| b.key.as_str())
    }

    fn innermost(&self, idx: usize) -> Option<&LocalLabelBinding> {
        let found = self.active.get(&idx).and_then(|s| s.last());
        note_local_label_lookup(usize::from(found.is_some()), self.active.len());
        found
    }
}

#[cfg(test)]
thread_local! {
    /// Label lookups, `__label__` bindings those lookups examined, and
    /// bindings that were in scope at them. Read by the scaling test,
    /// which bounds the second against the first and the third.
    pub(crate) static LOCAL_LABEL_LOOKUP: core::cell::Cell<(usize, usize, usize)> =
        const { core::cell::Cell::new((0, 0, 0)) };
}

#[cfg(test)]
fn note_local_label_lookup(examined: usize, in_scope: usize) {
    LOCAL_LABEL_LOOKUP.with(|c| {
        let (n, e, s) = c.get();
        c.set((n + 1, e + examined, s + in_scope));
    });
}

#[cfg(not(test))]
fn note_local_label_lookup(_examined: usize, _in_scope: usize) {}

compiler_state! {
/// Single-pass C compiler. Holds the lexer, the symbol table, and the
/// codegen scaffolding. `compile(self)` consumes the compiler and produces
/// a [`Program`] ready for the VM.
pub struct Compiler {
    @[hand]
    lex: Lexer,
    @[keep Keyed]
    symbols: Vec<Symbol>,
    /// Side hash index over `symbols`, kept in lockstep with it so
    /// `find_symbol` / `resolve_symbol` are O(1) amortised instead of
    /// scanning the whole vector on every identifier.
    @[keep Keyed]
    symbol_index: lexer::SymbolIndex,
    /// Indices into `symbols` whose binding an inner scope rebound and
    /// which the scope-exit unwind has yet to restore. `symbols` is
    /// interned, not a scope stack, so a function's bindings are
    /// scattered through it; without this list every scope exit would
    /// have to scan the whole table. Maintained by `shadow_symbol` /
    /// `capture_block_shadow` and drained by `unwind_scope_bound`,
    /// which keeps the entries whose binding outlives the scope (a
    /// file-scope register variable is permanently `Loc`).
    @[keep Paired]
    scope_bound: Vec<u32>,
    /// Open nested-block scopes' saved bindings, innermost last. A
    /// level is pushed at block / `for`-init entry and drained at its
    /// exit through `restore_block_shadow`; any rebinding site reached
    /// while a level is open (declaration, enum body, block-scope or
    /// implicit function declaration) saves the outer binding into the
    /// innermost level. Empty at the function-body top level, whose
    /// bindings use the symbol's `outer` record instead.
    @[keep Paired]
    block_scopes: Vec<Vec<stmt::BlockShadow>>,
    /// Parameter lists being parsed: each holds a level of
    /// `block_scopes` for the enumeration constants it declares
    /// (C99 6.2.1p4), at file scope too.
    @[keep Paired]
    param_list_scopes: u32,

    // --- Codegen state ---
    /// Next available `ent_pc` identifier for a user function or
    /// Sys trampoline. Bumped once per function at recording time
    /// so `ent_pc` / `end_pc` form a strictly increasing,
    /// non-overlapping per-TU sequence the linker can rebase
    /// across translation units.
    @[copy]
    next_ent_pc: usize,
    @[hand]
    data: Vec<u8>,
    /// Start offsets of anonymous data objects (string literals,
    /// `__func__`) recorded as they are placed in `data`, for static
    /// DCE object boundaries. See `Program::data_object_starts`.
    @[len]
    data_object_starts: Vec<i64>,
    /// `[lo, hi)` ranges of anonymous immutable data (string literals,
    /// `__func__` arrays, staged local-initializer templates). See
    /// `Program::const_data_ranges`.
    @[len]
    const_data_ranges: Vec<(i64, i64)>,
    /// The offset of an empty string literal lexed last, whose range waits
    /// for the bytes of a concatenated part or for its NUL.
    @[copy]
    pending_empty_literal: Option<i64>,
    /// Alignment-padding ranges within `data`. See
    /// `Program::data_pad_ranges`.
    @[len]
    data_pad_ranges: Vec<(i64, i64)>,
    /// Above-8 alignment boundaries within `data`. See
    /// `Program::data_align_marks`.
    @[len]
    data_align_marks: Vec<(i64, i64)>,
    /// Element count the most recent flexible array member fill wrote.
    /// Read by the speculative pass that sizes a FAM-bearing object's
    /// storage before the real fill runs; `None` between measurements.
    @[keep Transient]
    flex_array_measured_count: Option<usize>,
    /// Type of the current expression -- set by `expr` callees, read by callers
    /// to decide between byte and word loads/stores and for pointer scaling.
    @[keep Transient]
    ty: i64,
    /// Number of local-variable slots currently reserved in the active stack
    /// frame. User-declared locals push it up monotonically; call-arg staging
    /// (parse_function_args) bumps it temporarily for each in-flight call's
    /// reverse-push temp slots and then restores it.
    @[copy frame]
    loc_offs: i64,
    /// Per-function floor the call-argument staging recycle may not drop
    /// below. A block-scope compound literal reserves storage that lasts to
    /// the end of the enclosing block (C99 6.5.2.5p5); when it is evaluated
    /// inside a call argument, that storage sits above the recycle's saved
    /// `loc_offs`. Raising this to the literal's top keeps the recycle from
    /// reclaiming it for a later full-expression's temporaries. Reset per
    /// function.
    @[copy frame]
    committed_loc_offs: i64,
    /// Per-function high-water mark of `loc_offs` -- the SSA
    /// builder uses it to size the function's local slot count
    /// so the prologue reserves enough stack for every nested-call
    /// temp the function ever needs.
    @[copy frame]
    max_loc_offs: i64,
    /// `(base_offset, cells)` for each multi-cell temporary the parser
    /// allocates that carries no symbol (a struct call result, a
    /// struct-by-value parameter copy, a struct compound literal). Slot
    /// coalescing reserves these interior cells; without a symbol they are
    /// absent from the per-function variable list. Reset per function.
    @[len frame]
    multi_cell_temps: alloc::vec::Vec<(i64, i64)>,
    /// The `multi_cell_temps` holding an array, for `FunctionSsa::array_slots`.
    @[len frame]
    array_temps: alloc::vec::Vec<i64>,
    /// The `multi_cell_temps` of a GNU vector type, for `FunctionSsa::vector_objects`.
    @[len frame]
    vector_temps: alloc::vec::Vec<i64>,
    /// `(slot_off, align, size_bytes)` for each automatic object in the current
    /// function whose required alignment exceeds 16 (C11 6.7.5). Drained at
    /// function close into `FinishedFunction::over_aligned_slots`. Reset per
    /// function.
    @[len frame]
    func_over_aligned: alloc::vec::Vec<(i64, i64, i64)>,

    /// True once the current function has applied the address-of operator
    /// to one of its automatic objects, directly or through a member,
    /// element or cast of one. Feeds
    /// [`crate::c5::ir::SspFacts::addr_taken`], which
    /// `-fstack-protector-strong` reads. Reset per function.
    @[copy frame]
    func_local_addr_taken: bool,

    /// True once the current function has emitted at least one
    /// alloca intrinsic. Drives the function-end backpatch that
    /// grows the function's local count to include the alloca
    /// arena and sets the matching `Inst::AllocaInit`'s operand to
    /// the alloca-top slot index. Reset on each new function
    /// definition.
    @[copy frame]
    uses_alloca_in_current_fn: bool,

    /// Count of C99 6.7.6.2 variable-length arrays declared so far in
    /// the current function. Snapshotted around a block's declarations
    /// so `parse_block_stmt` knows whether to bracket the block with
    /// the alloca-arena save / restore that reclaims VLA storage on
    /// exit. Reset on each new function definition.
    @[copy frame]
    func_vla_decls: usize,

    /// The byte count expression of each variable-length array type, by
    /// the slot the count is stored in: the `-Wvla-larger-than=` bound of
    /// an object declared through the type.
    @[keep Tree]
    vla_type_sizes: crate::hash::HashMap<i64, super::ast::ExprId>,

    /// Half-open `self.ast.stmts` ranges owned by statement
    /// expressions `({ ... })` parsed in the current function. A
    /// statement expression pushes its block's statements into the
    /// shared statement arena, but those are sub-statements of the
    /// expression, not top-level block items; the decl-path capture
    /// in `parse_block_stmt` / the function-body loop skips any id
    /// inside one of these ranges so the statements are walked only
    /// once (through the `Expr::StmtExpr` node). Pruned as each
    /// enclosing declaration is captured; cleared per function.
    @[keep Tree]
    stmt_expr_arena_ranges: Vec<(usize, usize)>,

    /// Nesting depth of operands that are not evaluated: the operands of
    /// `sizeof`, `_Alignof` and `typeof`, of `__builtin_object_size` and
    /// `__builtin_constant_p`, `_Generic`'s controlling expression, the
    /// `?:` arm a constant condition skips and the `&&` / `||` operand a
    /// constant short-circuits, and a speculative parse. A diagnostic about
    /// the value the operand would compute stays quiet there.
    @[keep Paired]
    unevaluated: u32,
    /// The integer literals that stand for a folded `__builtin_object_size`,
    /// which C does not count as integer constant expressions.
    @[keep Tree]
    folded_builtin_lits: Vec<super::ast::ExprId>,
    /// The `fallthrough` attribute statements of the function being parsed.
    @[keep Tree]
    fallthrough_marks: crate::hash::HashSet<super::ast::StmtId>,
    /// The parameter lists declaring no prototype that `-Wstrict-prototypes`
    /// reports: `(id, file, line)`.
    @[keep Completion]
    unprototyped_lists: Vec<(u32, String, crate::c5::diag::Site)>,
    /// The functions a file-scope declaration that is no definition named,
    /// and whether one of those declarations had a prototype.
    @[keep Keyed]
    file_scope_fn_decls: crate::hash::HashMap<String, bool>,

    /// Nesting depth of unevaluated constant-expression operands
    /// (short-circuited `&&` / `||` right sides and not-taken `?:`
    /// arms). C99 6.6p4 forbids a zero divisor in a constant
    /// expression, but an unevaluated operand must not trigger the
    /// diagnostic (`1 ? 2 : 1/0` is accepted).
    @[keep Paired]
    const_unevaluated: u32,

    /// Nesting depth of constant-expression contexts where a reference
    /// to a `const`-qualified scalar object folds to its recorded
    /// initializer value (`Symbol::const_object_value`). The fold applies
    /// to case labels (including GNU ranges) and `static_assert`, and not
    /// to array bounds, enum values,
    /// bitfield widths, or alignment specifiers; the entry points for
    /// the folding contexts raise this depth.
    @[keep Paired]
    const_object_fold: u32,

    /// The source span, from its first token to its leaf, of the last
    /// address-constant probe that failed at the leaf: a probe started
    /// inside it reaches the same leaf and fails the same way.
    @[keep Transient]
    address_probe_miss: Option<(usize, usize)>,

    /// Nesting depth of initializers for an object with static storage
    /// duration declared inside a function body. C99 6.7.8p4 requires
    /// those to be constant expressions; an automatic object's
    /// initializer at the same nesting has no such requirement.
    @[keep Paired]
    static_duration_init: u32,
    /// Non-zero while parsing the initializer of a C23 `constexpr` object,
    /// enabling C23 6.7.10 representability checks on scalar elements.
    @[keep Paired]
    pub(super) constexpr_init: u32,

    /// Per-function AST. The arena is reset at every function
    /// entry; the SSA walker reads from these snapshots at codegen
    /// entry.
    @[keep Tree]
    pub(super) ast: super::ast::Ast,

    /// ExprId of the value currently in the c5 accumulator,
    /// matching the parser's "every expression leaves its result
    /// in `a`" invariant. `None` between statements or when the
    /// expression site doesn't produce an AST node (address-only
    /// producers that the call-site path consumes directly).
    @[keep Transient]
    pub(super) ast_acc: Option<super::ast::ExprId>,

    /// The function type of each expression of the current AST that has
    /// one, and its pointer depth: the prototype a call through it takes.
    @[keep Tree]
    pub(super) expr_fns:
        alloc::collections::BTreeMap<super::ast::ExprId, (super::symbol::FnType, i64)>,

    /// The enumerated type of an expression whose node type does not give
    /// it: a constant, a conditional, a unary `+` (none) sharing its node.
    @[keep Tree]
    pub(super) expr_enums: alloc::collections::BTreeMap<super::ast::ExprId, Option<i64>>,

    /// ExprIds matching values on the c5 stack-machine stack --
    /// the stack push records the current `ast_acc` here;
    /// arithmetic / store ops pop the top entry. `Option`
    /// because some parser sites push address-only producers
    /// (address-of-local for a temp, data-segment immediate)
    /// that aren't AST-wired yet; pushing `None` keeps the
    /// vstack depth in lockstep with the c5 stack so a later pop
    /// hits the right slot rather than a stale value
    /// from a previous statement. `Vec` is per-function, never
    /// grows past the deepest expression nesting in any one
    /// function.
    @[keep Paired]
    pub(super) ast_vstack: Vec<Option<super::ast::ExprId>>,

    /// Per-function AST snapshots, captured at every function's
    /// closing return. The codegen entry walks these in order to
    /// produce one `FunctionSsa` per source function. Order
    /// matches function-definition order.
    @[keep Completion]
    pub(super) finished_functions: Vec<super::ast::FinishedFunction>,
    /// Memoized lowered SSA bodies for frontend `constexpr` CTFE calls, keyed
    /// by `FinishedFunction::ent_pc` so repeated CTFE calls do not re-walk
    /// every function in the unit.
    @[keep Keyed]
    pub(super) ctfe_ssa_cache: alloc::collections::BTreeMap<usize, Vec<super::ir::FunctionSsa>>,

    /// Synthesized `FunctionSsa` entries for parser-emitted
    /// helpers that aren't built from source (sys-trampolines).
    /// The codegen reads these directly via `produce_ssa_funcs`.
    @[keep Keyed]
    pub(super) synthetic_ssa_funcs: Vec<super::ir::FunctionSsa>,

    /// Cross-helper carry: `emit_local_init_store` stashes the
    /// initializer's ExprId here so the calling `parse_*_local_decl`
    /// can wrap it in `Decl::Local { init: Scalar(_) }`. Always
    /// cleared to None by the consumer; None on entry means an
    /// uninitialized local declaration.
    @[keep Transient]
    pub(super) pending_local_init_ast: Option<super::ast::ExprId>,

    /// Cross-helper carry for aggregate (constant brace-list)
    /// local initializers: `emit_local_array_init` stashes the
    /// staged `(src_data_off, size_bytes)` here so the decl site
    /// can build `Decl::Local { init: Aggregate(_) }`. Holds the
    /// Mcpy source descriptor; `None` means the decl is scalar /
    /// uninitialized.
    @[keep Transient]
    pub(super) pending_local_aggregate_ast: Option<super::ast::LocalInitPrelude>,

    /// Cross-helper carry for runtime brace-list local
    /// initializers: `emit_local_array_init_runtime` and
    /// `emit_struct_local_init_runtime` append one entry per
    /// element-store, so the decl site can build
    /// `Decl::Local { init: Runtime { zero_init, elements } }`.
    /// The optional `zero_init` is filled by the preceding
    /// `emit_local_array_init` Mcpy-zero prelude (struct path);
    /// the array path has no zero prelude today.
    @[keep Transient]
    pending_local_runtime_elements: initializer::RuntimeInitStores,

    // --- Lex-time scope depth ---
    /// Number of currently-open `break`-eligible scopes
    /// (`while` / `for` / `do-while` bodies, plus `switch`
    /// bodies). Used to flag `break` outside any such scope.
    /// The walker handles branch-target resolution from the
    /// AST; only the depth counter survives here for the
    /// "break outside loop / switch" check.
    @[keep Paired]
    loop_break_depth: usize,
    /// Number of currently-open `continue`-eligible scopes
    /// (loops only; `switch` doesn't open one).
    @[keep Paired]
    loop_continue_depth: usize,
    /// The open parts of `__try` statements, outermost first.
    @[keep Paired]
    seh_contexts: Vec<seh::SehContext>,
    /// The filter and `__finally` funclets of the function being parsed.
    @[keep Completion]
    seh_funclets: u32,
    /// The `__try` statements of the function being parsed.
    @[keep Completion]
    seh_trys: u32,
    /// Recursion depth shared by the recursive-descent entry points
    /// (statements, expressions, constant expressions, declarators,
    /// initializer lists). Bounded by `MAX_NEST_DEPTH` via
    /// `with_nesting` so pathological nesting is diagnosed instead
    /// of exhausting the native stack.
    @[keep Paired]
    nest_depth: usize,
    /// Set once a type is given more pointer levels than a tag holds.
    @[keep Transient]
    ptr_levels_past: core::cell::Cell<bool>,
    /// A type was built whose size is past `PTRDIFF_MAX`
    /// ([`Self::bounded_size`]); the next token reports it.
    @[keep Transient]
    size_past: core::cell::Cell<bool>,
    /// Every label named in the current function, keyed by its
    /// resolved name (see `resolve_label_name`). Ties the parser's
    /// name-keyed view to the AST's flat per-function label-id space,
    /// so a `goto` resolves regardless of source order;
    /// `Compiler::run_compile` validates every `goto` target against
    /// it at function end. Cleared at every function start.
    @[mark]
    labels: staged::LoggedMap<String, LabelState>,
    /// Names of `goto label` statements whose target wasn't yet
    /// defined when the goto was parsed. Each name is rechecked
    /// against `labels` at function end; an unresolved entry is
    /// a compile error.
    @[len]
    unresolved_gotos: Vec<String>,
    /// The `__label__` bindings of the open blocks: an inner
    /// declaration shadows an outer one and two sibling blocks
    /// declaring the same name get distinct keys. Cleared at every
    /// function start.
    @[keep Paired]
    local_label_scopes: LocalLabelScopes,
    /// Per nested `switch` body, the labels seen so far. The AST emitter
    /// records each case's value on its `Stmt::Case` node; this stack also
    /// gates `case` legality.
    @[keep Paired]
    switch_cases: Vec<stmt::SwitchLabels>,
    /// The array size expressions of the parameter list being parsed.
    @[keep Paired]
    param_sizes: Vec<function::ParamSize>,
    /// The parameters of the list being parsed that are declared `nonnull`
    /// themselves, as [`DeclAttrs::nonnull`] holds them.
    @[keep Paired]
    param_nonnull: Vec<(u32, (u32, u32, u32))>,
    /// Per nested `switch` body: `true` once a `default:` label
    /// was seen.
    @[keep Paired]
    switch_defaults: Vec<bool>,

    /// Tag types and synthesized aggregates, indexed by struct id.
    @[keep Keyed]
    pub(super) structs: Vec<StructDef>,
    /// The tag definitions read so far, by the offset of their `{`: the
    /// entry and the lexer past the `}`. A parse that reaches such a `{`
    /// again after a rewind -- a type probe, a pre-scan -- reads the entry
    /// the first reading made, so the type both readings name is one.
    @[keep Keyed]
    tag_bodies: crate::hash::HashMap<usize, (usize, crate::c5::lexer::LexerSnapshot)>,
    /// The `va_list` record `__builtin_va_list` names, once registered.
    @[keep Keyed]
    va_list_record: Option<usize>,
    /// Struct, union and enum tags share one name space (C99 6.2.3) and
    /// have block scope (6.2.1): the file scope first, a scope per open
    /// block. `self.structs` keeps a popped scope's tags reachable by id.
    @[keep Keyed]
    pub(super) tag_scopes: type_layout::TagScopes,
    /// Captured enum definitions. Populated by `parse_enum_body`
    /// when the parser sees `enum Tag { ... }`; the (tag, constants)
    /// pairs feed the DWARF emitter's enum DIEs.
    @[keep Keyed]
    pub(super) enums: Vec<EnumDef>,
    /// Incomplete enum tags a declaration used; the definition rewrites
    /// the types built on the tag's entry.
    @[keep Keyed]
    pub(super) enum_placeholder_tags: Vec<u32>,
    /// The `deprecated` struct, union and enum tags and members: the entry,
    /// the member's name or an empty one for the tag, and the message.
    @[keep Keyed]
    pub(super) deprecated_tags: Vec<(u32, alloc::boxed::Box<str>, crate::c5::symbol::Disuse)>,

    /// Where every controllable diagnostic the front end reports goes.
    /// The sink resolves each one's level and drops the ignored ones.
    @[hand]
    sink: crate::c5::diag::Sink,

    /// Diagnostics still formatted as text at their site: the
    /// preprocessor's warnings and the auto-include notes.
    /// TODO: fold into `sink` when those sites take catalog rows.
    @[keep Unit]
    notes: Vec<String>,

    /// File-scope `asm("...")` templates, validated at parse time
    /// (section data directives only). The codegen materializes them
    /// into the object's named sections under the emit target's
    /// directive conventions.
    @[keep Completion]
    pub(super) file_asm: Vec<String>,

    /// `.weak` symbol names from file-scope asm, bound STB_WEAK by the
    /// object writer wherever the name surfaces.
    @[keep Completion]
    pub(super) asm_weak_names: Vec<String>,
    /// `.globl` symbol names from file-scope asm, given an undefined global
    /// entry when the unit neither defines nor references the name.
    @[keep Completion]
    pub(super) asm_global_names: Vec<String>,
    /// The names the two lists above hold.
    @[keep Completion]
    pub(super) asm_bound_names: [crate::hash::HashSet<String>; 2],
    /// Symbol visibility named by `.hidden` / `.internal` / `.protected` in
    /// file-scope asm.
    @[keep Completion]
    pub(super) asm_visibility: Vec<(String, crate::c5::program::SymVisibility)>,
    /// Names `.variant_pcs` marks in file-scope asm.
    @[keep Completion]
    pub(super) asm_variant_pcs: Vec<String>,
    /// `.set name, target` symbol aliases from file-scope asm, merged
    /// onto `Program::function_aliases`.
    @[keep Completion]
    pub(super) asm_sym_sets: Vec<(String, String, i64)>,
    /// `#pragma weak` names and their alias targets, in source order.
    @[keep Completion]
    pragma_weak: Vec<(String, Option<String>)>,
    /// `.file "name"` operands from file-scope asm, in directive order.
    @[keep Completion]
    pub(super) asm_file_names: Vec<String>,
    /// `.ident` strings from file-scope asm, in directive order.
    @[keep Completion]
    pub(super) asm_idents: Vec<String>,
    /// Sink the parse-time validation materializes every file-scope asm
    /// template into, in source order. Per unit, as the codegen sink is:
    /// a location expression may reach a label an earlier template
    /// defined (`.size name, .-name` split across two `asm()`).
    @[keep Completion]
    pub(super) asm_validate_sink: crate::c5::asm::AsmSectionSink,

    /// Include resolutions recorded by the preprocessor when
    /// [`CompileOptions::track_includes`] was set. Empty otherwise.
    /// Renders the `-H` trace and the `-M` family's prerequisites.
    @[keep Unit]
    include_records: Vec<IncludeRecord>,
    /// The preprocessor's `system_headers`: files whose declarations the
    /// unused-binding diagnostics skip.
    @[keep Unit]
    system_headers: alloc::collections::BTreeSet<String>,

    /// `#pragma entrypoint(<name>)` value drained from the
    /// preprocessor. Default `None` means "use `main`".
    /// Read in `compile()` to compute `entry_pc` and threaded onto
    /// `Program::entry_name`.
    @[keep Unit]
    pp_entrypoint: Option<String>,
    /// `#pragma subsystem(<kind>)` value drained from the
    /// preprocessor. Default `None` means "PE writer
    /// picks `Console`". Read only by the PE writers.
    @[keep Unit]
    pp_subsystem: Option<crate::c5::preprocessor::Subsystem>,
    /// `#pragma comment(lib, ...)` names drained from the preprocessor.
    @[keep Unit]
    pp_default_libs: Vec<String>,
    /// `#pragma comment(linker, ...)` strings drained from the preprocessor.
    @[keep Unit]
    pp_linker_directives: Vec<String>,

    /// `#pragma intrinsic("name")` map drained from the
    /// preprocessor. Used at declaration time to stamp
    /// `Symbol::intrinsic` on matching callables so the
    /// call-site lowering can substitute an `Inst::Intrinsic`
    /// emit for the regular call + stack-cleanup sequence.
    @[keep Unit]
    pp_intrinsics: alloc::collections::BTreeMap<String, i64>,
    /// [`Preprocessor::functions`].
    @[keep Unit]
    pp_functions: alloc::collections::BTreeSet<String>,
    /// [`Preprocessor::unresolved_intrinsics`].
    @[keep Unit]
    pp_unresolved_intrinsics: Vec<(String, crate::c5::diag::Loc)>,

    /// Thread-local data segment. Same shape as `data` but the
    /// codegen lowers accesses with the per-target TLS sequence
    /// (TPIDR_EL0 + offset on aarch64, fs:0 + offset on x86_64,
    /// the .tls$ callback chain on Win64). Each `_Thread_local`
    /// global gets `slots_of_type(ty) * 8` bytes here, with
    /// `Symbol::val` holding the byte offset within `tls_data`.
    /// A `_Thread_local int x = 5;` initializer fills its slice and
    /// raises `tls_init_size` so its bytes go into .tdata; an
    /// uninitialised variable stays zero-filled in .tbss.
    @[len]
    tls_data: Vec<u8>,
    /// Number of bytes at the start of [`Self::tls_data`] that
    /// are statically initialized by an explicit
    /// `_Thread_local int x = 5;` initializer. The remainder
    /// (`tls_data.len() - tls_init_size`) is zero-fill. Today
    /// only TLS initializer variants supported by the parser
    /// land here; uninitialised TLS keeps the field at 0 and
    /// the bytes are zeros.
    @[copy]
    tls_init_size: usize,
    /// Address-of-global initializers seen at file scope:
    /// `int *p = &x;`. Each entry says "the 8 bytes at
    /// `data_offset` in the data segment must contain the
    /// runtime address of `target_offset` in the same
    /// segment." Threaded through to `Program::data_relocs`;
    /// the per-format writer materializes the relocation as
    /// either an absolute write (ELF / ET_EXEC), a Mach-O
    /// rebase opcode, or a PE `.reloc` entry.
    @[hand]
    data_relocs: Vec<crate::c5::program::DataReloc>,
    /// Pointer-to-extern-data static initializers; the target symbol is
    /// resolved by name at link time. See [`program::ExternDataReloc`](crate::c5::program::ExternDataReloc).
    @[hand]
    pub(super) extern_data_relocs: Vec<crate::c5::program::ExternDataReloc>,
    /// Function-pointer relocations for static initializers like
    /// `static const VTable v = { .xClose = my_close };`. Each
    /// entry is the byte offset in `data` of an 8-byte slot plus
    /// the ent_pc of the function to point at; the per-format
    /// writers patch the slot to the real code address at write or
    /// load time. The VM reads the slot directly because c5
    /// function pointers carry the small `CODE_BASE + ent_pc` bias
    /// and the indirect-call lowering recognizes that range.
    @[hand]
    code_relocs: Vec<crate::c5::program::CodeReloc>,
    /// Address-constant initializers of `_Thread_local` objects. Slots are
    /// `tls_data` offsets; see [`program::Program::tls_data_relocs`](crate::c5::program::Program::tls_data_relocs).
    @[len]
    pub(super) tls_data_relocs: Vec<crate::c5::program::DataReloc>,
    /// [`Self::extern_data_relocs`] whose slot is in `tls_data`.
    @[len]
    pub(super) tls_extern_data_relocs: Vec<crate::c5::program::ExternDataReloc>,
    /// [`Self::code_relocs`] whose slot is in `tls_data`.
    @[len]
    pub(super) tls_code_relocs: Vec<crate::c5::program::CodeReloc>,
    /// Per-`tls_code_relocs` originating symbol index, as
    /// [`Self::code_reloc_sym_idx`] is for `code_relocs`.
    @[len]
    pub(super) tls_code_reloc_sym_idx: Vec<usize>,
    /// `&&label` initializer elements staged while parsing the current
    /// function body; moved onto `FinishedFunction::label_data_slots` at
    /// function close.
    @[hand]
    pending_label_relocs: Vec<PendingLabelReloc>,
    /// Set while a function body is being parsed, so `&&label` resolves
    /// against a label scope rather than lexing as the logical-AND
    /// operator.
    @[keep Completion]
    in_function_body: bool,
    /// Names from `#pragma export(<name>)` directives, in
    /// declaration order. Validated at the end of
    /// [`Self::run_compile`] -- each must resolve to a
    /// `Token::Fun` symbol -- and copied onto
    /// `Program::exports` together with the function's
    /// ent_pc. Empty for executables that don't reach
    /// for the directive.
    @[keep Completion]
    pending_exports: Vec<String>,
    /// The names in `pending_exports` only `__declspec(dllexport)` asked
    /// for. As with MSVC, the attribute exports the entity from the unit
    /// that defines it; a unit that only declares it exports nothing.
    @[keep Completion]
    declspec_exports: alloc::collections::BTreeSet<String>,
    /// Functions defined with `__attribute__((constructor))` /
    /// `((destructor))`, accumulated in source order and copied onto
    /// `Program::init_funcs`. Populated at each function-body open
    /// when the symbol carries `is_constructor` / `is_destructor`.
    @[keep Completion]
    init_funcs: Vec<crate::c5::program::InitFunc>,
    /// `__attribute__((alias("target")))` function declarations, moved
    /// onto `Program::function_aliases`.
    @[keep Completion]
    function_aliases: Vec<crate::c5::program::FunctionAlias>,
    /// Aliases whose target was not yet defined when the declarator was
    /// parsed. The target may be defined later in the unit, so resolution
    /// is retried once the unit is complete.
    /// Each entry is the alias symbol, its target name, and whether the
    /// declarator was an object rather than a function.
    @[keep Completion]
    pending_aliases: Vec<(usize, String, bool)>,
    /// Each object alias bound in the unit and the object it names. The
    /// alias shares the object's storage, which a later declaration or
    /// the end of the unit may move (C99 6.9.2), so it is placed once the
    /// unit is complete.
    @[keep Completion]
    object_aliases: Vec<(usize, usize)>,
    /// Names given external linkage by a file-scope `asm(".globl name");`.
    /// The directive may precede the definition, so the names are applied
    /// once the unit is complete.
    @[keep Completion]
    pending_asm_globl: Vec<String>,
    /// File-scope object definitions whose type was incomplete at the
    /// declarator: an aggregate or enum tag not yet defined. C99 6.9.2p2
    /// completes a tentative definition with the type the unit ends with,
    /// so each entry -- the symbol, the tag, and the declarator's line --
    /// is sized once the unit is complete.
    @[keep Completion]
    pending_incomplete_objects: Vec<(usize, usize, usize)>,
    /// File-scope arrays declared `T x[];` that no later declaration has
    /// sized yet. Their one-element bound (C99 6.9.2p2) is provisional, so
    /// `__builtin_object_size` does not answer from it.
    @[keep Completion]
    provisional_bounds: alloc::collections::BTreeSet<usize>,
    /// Return type of the function whose body is currently being
    /// parsed (0 outside any function). Used by the `return s`
    /// path to emit a struct-copy through the hidden out-pointer
    /// when the function's declared return type is a struct
    /// value -- the caller pre-allocates a result temp and passes
    /// its address at param val=2; struct-returning callees treat
    /// declared params as starting at val=3.
    @[keep Completion]
    current_func_return_ty: i64,
    /// The function being defined and its parameters.
    @[keep Completion]
    object_size_scope: Option<(usize, Vec<usize>)>,

    /// True while parsing the body of a function whose declared
    /// return type was bare `void` (`Symbol::returns_void`): a bare
    /// `return;` is accepted and an operand of non-void type diagnosed
    /// (C99 6.8.6.4p1). Set at function-body entry, cleared at exit.
    @[keep Completion]
    current_func_returns_void: bool,
    /// True while parsing the body of a function whose parameter list
    /// ends in `...`, the only place `va_start` may appear (C99
    /// 7.15.1.4p1). Set at function-body entry, cleared at exit.
    @[keep Completion]
    current_func_variadic: bool,
    /// A `__builtin_va_arg_pack()` no call has taken yet, and its line.
    @[copy]
    pending_arg_pack: Option<(super::ast::ExprId, usize)>,
    /// The last named parameter of the function being defined, which
    /// `va_start` names (C99 7.15.1.4p4): its symbol, its slot, and whether
    /// it was declared `register`.
    @[keep Completion]
    current_func_last_param: Option<(usize, i64, bool)>,
    /// `register` arrays the expressions under parse converted to a
    /// pointer (C99 6.3.2.1p3), by the node that names each, its symbol and
    /// line, until a subscript, `sizeof` or `typeof` takes the node whole
    /// ([`Self::check_register_decays`]).
    @[keep Tree]
    register_decays: Vec<(super::ast::ExprId, usize, usize)>,
    /// Calling convention of the function body being parsed, taken off
    /// its symbol at the opening brace. Propagated onto
    /// `FinishedFunction::conv`.
    @[keep Completion]
    current_func_conv: crate::c5::target::CallConv,
    /// The attributes and function specifiers of the definition whose
    /// body is being parsed, taken from the declaration before the body
    /// so its own declarations start from none.
    @[keep Completion]
    current_func_attrs: DeclAttrs,
    /// `FnType::ret` of the function body being parsed: the function
    /// type a returned pointer to a function points to.
    @[keep Completion]
    current_func_ret_fn: Option<(alloc::boxed::Box<crate::c5::symbol::FnType>, i64)>,
    /// `_Noreturn` (C11 6.7.4) on any declaration of the function whose
    /// body is being parsed, taken off its symbol at the opening brace.
    /// Propagated onto `FinishedFunction::is_noreturn`.
    @[keep Completion]
    current_func_is_noreturn: bool,
    /// `returns_nonnull` on the function whose body is being parsed.
    @[keep Completion]
    current_func_returns_nonnull: Option<(u32, u32, u32)>,

    /// Preprocessor failure (e.g. unterminated `#if`) deferred from
    /// `with_target` until `compile` runs, so the construction API
    /// stays infallible (matches all the `Compiler::new(src).compile()`
    /// callers in tests / examples). `None` if preprocessing
    /// succeeded.
    @[keep Unit]
    deferred_error: Option<C5Error>,

    /// Dylibs + bindings the preprocessor extracted from the
    /// per-target header. Threaded onto `Program` so `emit_native`
    /// can drive its import table from this list rather than the
    /// codegen's hardcoded knowledge of which libc symbols live
    /// where.
    @[keep Unit]
    dylibs: Vec<DylibSpec>,

    /// Source offsets of the string initializers reported as longer than
    /// their arrays: a literal read for its type and then for its value,
    /// as `__auto_type` reads it, is reported once.
    @[copy]
    warned_string_overruns: alloc::collections::BTreeSet<usize>,
    /// Where the operand the precedence loop is extending begins, so a
    /// diagnostic about a call can spell the callee expression.
    @[keep Transient]
    operand_start: usize,
    /// Where the last expression parsed began.
    @[keep Transient]
    value_start: crate::c5::diag::Site,
    /// Where the innermost statement being parsed began, the position its
    /// AST nodes give the diagnostic pragmas.
    @[keep Transient]
    stmt_start: Option<u32>,
    /// The function type the elements of the array being initialized lead
    /// to and their depth, for the conversion check of each element.
    @[keep Transient]
    array_elem_fn: Option<(crate::c5::symbol::FnType, i64)>,
    /// An initializer fill runs only to measure what it reaches: a value
    /// is skipped rather than evaluated, so a run-time one takes its place.
    @[keep Paired]
    measuring_init: bool,
    /// The composite type and the function body of each identifier with
    /// linkage, by its spelling: every declaration of it denotes the one
    /// entity whatever slot binds it (C99 6.2.2p2).
    @[keep Keyed]
    linked_entities: crate::hash::HashMap<alloc::string::String, redeclaration::LinkedEntity>,

    /// The native target this compilation is producing for.
    /// Drives data-model picks: `long` is 8 bytes on LP64
    /// (Linux / macOS) and 4 bytes on LLP64 (Windows). Stored
    /// here so per-`ty` helpers (`size_of_type`, `align_of_type`,
    /// `load_op_for`) can pick the right width without threading the
    /// target through every call site.
    @[keep Unit]
    target: Target,
    /// What a bare `__attribute__((aligned))` resolves to:
    /// `__BIGGEST_ALIGNMENT__`, 32 under AVX.
    @[keep Unit]
    biggest_align: i64,
    /// The macOS deployment target, `major << 16 | minor << 8 | patch`.
    @[keep Unit]
    macos_min: u32,

    /// Side-channel state shared between parser layers -- the
    /// transient flags / decay records / chain-depth counters
    /// the recursive descent reaches for. Grouped into one
    /// carrier so `Compiler` doesn't grow per parser-feature.
    /// Reset to `Pending::default()` at compiler construction.
    @[keep Transient]
    pending: Pending,

    /// Symbols with at least one entry in `Symbol::pending_stores`.
    /// Tracked separately so the branch and call AST emitters
    /// can flush every pending store without walking the full
    /// symbol table on each control-flow point. Cleared in
    /// lockstep with the per-symbol vectors.
    @[keep Transient]
    pending_store_symbols: Vec<usize>,

    /// Whether the `dead-store` row reports anywhere in this unit,
    /// resolved once from the command line and the pragmas. The
    /// parser's per-store bookkeeping is only worth its cost when it
    /// does.
    @[keep Unit]
    warn_dead_store: bool,
    /// `--msvc` on a Windows target: the unit takes cl's rules where they
    /// depart from C17's.
    @[keep Unit]
    msvc: bool,
    /// Mirror of [`CompileOptions::no_entry_point`]. Drops the
    /// "must define main / wmain / WinMain / wWinMain" check
    /// in `resolve_entry_and_dllmain_pcs`; `compile()` then
    /// returns a `Program` with `entry_pc = 0` /
    /// `entry_name = None` if no entry symbol exists.
    @[keep Unit]
    no_entry_point: bool,
    /// Mirror of [`CompileOptions::prototypes`].
    @[keep Unit]
    prototypes: bool,
    /// The declarations and macros [`CompileOptions::zig_translate`]
    /// translates; entries are keyed by tag or added as a file-scope
    /// declaration completes.
    @[keep Completion]
    zig: Option<alloc::boxed::Box<zig_record::ZigRecord>>,

    /// Base alignment the `.data` image requires, at least 8. Raised
    /// to 16 when a file-scope object requests `_Alignas(16)`.
    @[keep Unit]
    data_align: usize,
    /// The static storage no initializer names, at provisional offsets.
    @[mark]
    zero_region: crate::c5::layout::ZeroRegion,
    /// The same for thread-local storage, at provisional template offsets.
    @[mark]
    tls_zero_region: crate::c5::layout::ZeroRegion,
    @[keep Transient]
    image_align_error: Option<crate::c5::diag::Diagnostic>,
    /// Alignment of the thread-local image, at least 8: the largest
    /// alignment among the objects reserved in it.
    @[copy]
    tls_align: usize,

    /// Mirror of [`CompileOptions::export_all_functions`]. When set,
    /// `resolve_exports` adds every non-static defined function to the
    /// export list so a `--shared` consumer can `dlsym` it.
    @[keep Unit]
    export_all_functions: bool,
    @[keep Unit]
    default_visibility: Option<crate::c5::program::SymVisibility>,
    /// Mirror of [`CompileOptions::no_builtin`] and
    /// [`CompileOptions::no_builtin_fns`]. Read by the library-name
    /// folds, which decline under them, and by a builtin's fallback
    /// call, which binds without a declaration where the auto-include
    /// retry would decline the name.
    @[keep Unit]
    no_builtin: bool,
    @[keep Unit]
    no_builtin_fns: Vec<String>,
    /// Mirror of [`CompileOptions::inline_stringops`].
    @[keep Unit]
    inline_stringops: InlineStringOps,
    /// [`CompileOptions::lax_vectors`], or the identity's default.
    @[keep Unit]
    lax_vectors: LaxVectors,
    /// Mirror of [`CompileOptions::optimize`]. Gates the parse-side
    /// transforms that are optimizations rather than lowerings.
    @[keep Unit]
    optimize: bool,
    /// Mirror of [`CompileOptions::std`].
    @[keep Unit]
    std: CStd,
    @[keep Unit]
    vla_larger_than: Option<u64>,
    /// The C library's headers are off the search (`-nostdinc`,
    /// `-nostdlibinc`), read where `no_builtin` is.
    @[keep Unit]
    nostdinc: bool,
    /// Mirror of [`CompileOptions::freestanding`], read where `nostdinc` is.
    @[keep Unit]
    freestanding: bool,
    /// Mirror of [`CompileOptions::static_storage_limit`].
    @[keep Unit]
    static_storage_limit: Option<usize>,
    /// Mirror of [`CompileOptions::x86_features`], which the program carries.
    @[keep Unit]
    x86_features: crate::c5::X86Features,
    /// Mirror of [`CompileOptions::no_fp_regs`], which the program carries.
    @[keep Unit]
    no_fp_regs: bool,
    /// Mirror of [`CompileOptions::wasm_simd128`], which the program carries.
    @[keep Unit]
    wasm_simd128: bool,
    /// The `_Atomic` object types the unit forms, for
    /// [`Self::declare_atomic_libcalls`].
    @[keep Keyed]
    atomic_types_formed: Vec<i64>,
    /// A generic `__atomic_load` / `__atomic_store` named an object of a
    /// size no instruction covers.
    @[keep Unit]
    atomic_generic_libcalls: bool,
    /// Mirror of [`CompileOptions::preprocessed`], read where `nostdinc` is.
    @[keep Unit]
    preprocessed: bool,
    /// Mirror of [`CompileOptions::wrapv`].
    @[keep Unit]
    wrapv: bool,
    /// The runtime checks `-fsanitize=` inserts.
    @[keep Unit]
    sanitize: sanitize::Sanitize,
    /// The handlers' `TypeDescriptor`s, by the name, kind and `info` they
    /// carry.
    @[hand]
    ubsan_types: alloc::collections::BTreeMap<(String, u16, u16), i64>,
    /// Each source file's name for the handlers, by name.
    @[hand]
    ubsan_files: alloc::collections::BTreeMap<String, i64>,
    /// A data offset past every descriptor and name the two maps hold.
    @[hand]
    ubsan_interned_end: i64,
    /// The subscript node and index node of the last subscript a bounds
    /// check was attached to, which a `&` applied to that subscript lets
    /// reach one past the last element.
    @[keep Transient]
    bounds_subscript: Option<(super::ast::ExprId, super::ast::ExprId)>,
    /// The handlers the unit's checks call, by symbol slot: the name and
    /// the prototype.
    @[keep Keyed]
    ubsan_handlers: alloc::collections::BTreeMap<usize, (String, &'static str)>,
    /// The line and column of the last binary operator, which a check's
    /// site names.
    @[keep Transient]
    operator_at: (u32, u32),
    /// The line and column of the designator of the lvalue node built next
    /// (its identifier, member name, `*`, or a subscript's array operand),
    /// which a load check's site names.
    @[keep Transient]
    lvalue_at: (u32, u32),
    /// Mirror of [`CompileOptions::fp_contract`].
    @[keep Unit]
    fp_contract: FpContract,
    /// Mirror of [`CompileOptions::auto_var_init`]. Read where an
    /// automatic object without an initializer is bound.
    @[keep Unit]
    auto_var_init: AutoVarInit,
    /// Mirror of [`CompileOptions::elf_class`]: the assembler's
    /// starting code mode.
    @[keep Unit]
    elf_class: crate::c5::ElfClass,

    /// The unit's default inline linkage model, from
    /// [`CompileOptions::gnu89_inline`]. A function carrying
    /// `__attribute__((gnu_inline))` uses [`InlineModel::Gnu89`](crate::c5::symbol::InlineModel::Gnu89)
    /// regardless.
    @[keep Unit]
    inline_model: crate::c5::symbol::InlineModel,
    /// Mirror of [`CompileOptions::strict_flex_arrays`].
    @[keep Unit]
    strict_flex_arrays: u8,

    /// File-name table. Index 0 is the user's translation unit;
    /// every distinct filename observed via the lexer's
    /// `(file, line)` state (i.e. crossing a GNU line marker on
    /// `#include` enter / a `#line N "file"` directive) gets
    /// a fresh entry. The DWARF emitter writes one
    /// `DW_LNE_define_file` per entry and switches with the
    /// walker's per-Inst `inst_src` file index.
    @[keep Keyed]
    source_files: Vec<String>,
    /// Name -> index into `source_files`. The table is append-only, so
    /// this is a pure index over it; without it every declaration site
    /// re-scans the whole table comparing full paths.
    @[keep Keyed]
    source_file_index: crate::hash::HashMap<String, usize>,
    /// The index the last lookup found: a run of declarations is in one file.
    @[keep Keyed]
    last_source_file: usize,
    /// Label of the primary translation-unit source as supplied
    /// through [`CompileOptions::source_label`]. Compared against
    /// [`lexer::Lexer::file`] at declaration sites so unused-symbol
    /// diagnostics can skip declarations that landed via
    /// `#include`d headers (which the user can't act on from
    /// this TU). Empty when the caller didn't set a label; the
    /// preprocessor's `"<source>"` placeholder then stands in.
    @[keep Unit]
    source_label: String,
    /// The unit is assembler source (`.s` / `.S`), carried to
    /// `Program::asm_unit` for the object writer's assembled-unit shape.
    @[keep Unit]
    asm_unit: bool,
    /// Per-function locals + parameters captured at body close,
    /// before the c5 shadow-symbol restore unwinds the binding.
    /// The DWARF emitter walks this list to attach
    /// `DW_TAG_variable` / `DW_TAG_formal_parameter` DIEs to the
    /// matching subprogram, which lets lldb's `frame variable` and
    /// `watchpoint set variable foo` work for c5-emitted code.
    @[keep Completion]
    variables: Vec<crate::c5::program::VariableInfo>,
    /// Block-scoped locals captured at each block exit, before the
    /// shadow-symbol restore unwinds their binding and removes them
    /// from the symbol table the function-close collection walks.
    /// Drained into `variables` at function close with the function's
    /// entry PC. The entries flatten into function scope; precise
    /// `DW_TAG_lexical_block` ranges are not emitted yet (TODO).
    @[len frame]
    pending_block_locals: Vec<crate::c5::program::VariableInfo>,
    /// Stack of block scopes carrying `__attribute__((cleanup(fn)))`
    /// variables, innermost last, in declaration order. A block exit emits
    /// `fn(&var)` in reverse order (C++-style) on every path
    /// out: fall-through, `return`, `break`, `continue` and `goto`. Entries
    /// are snapshots of the declared binding: the symbol slot is rebound when
    /// an inner scope shadows the name, and an exit emitted inside such a
    /// scope must address the registered binding, not the current one.
    @[keep Paired]
    cleanup_scopes: Vec<jumps::CleanupScope>,
    /// Per cleanup list a `return` runs, what the function's returns
    /// running it share.
    @[keep Completion]
    return_exits: alloc::collections::BTreeMap<stmt::ReturnExitKey, stmt::ReturnExit>,
    /// The function's scopes, labels and jumps; see [`jumps`].
    @[hand]
    jumps: jumps::Jumps,
    /// `cleanup_scopes` depth at each enclosing `break` target (loop or
    /// `switch`) and `continue` target (loop only), innermost last. A
    /// `break` / `continue` cleans the scopes above the recorded depth.
    @[keep Paired]
    break_cleanup_depths: Vec<usize>,
    @[keep Paired]
    continue_cleanup_depths: Vec<usize>,
    /// Name of the C function whose body is currently being
    /// emitted. Set on function-entry emit and cleared on the
    /// closing return.
    @[keep Completion]
    current_function_name: String,
    /// Parallel symbol index for each entry in `code_relocs`.
    /// `parse_constant_init_value` records a CodeReloc with the
    /// callee's `Symbol::val` at parse time -- which is `0` for
    /// any function whose body hasn't been emitted yet (e.g. a
    /// dispatch table that names every callback before any
    /// callback's body lands). [`Compiler::resolve_code_relocs`]
    /// reads this index post-parse and rewrites each CodeReloc's
    /// `target_ent_pc` to the originating symbol's now-resolved
    /// `Symbol::val`.
    @[hand]
    code_reloc_sym_idx: Vec<usize>,

    /// `Program::data` offsets that currently carry an initializer
    /// relocation, so a byte write can ask whether the range it
    /// overwrites holds one and run the C99 6.7.8p19 retirement only
    /// where there is something to retire. A bound on the highest
    /// recorded offset does not answer that: an element holding the
    /// address of a compound literal appends the literal, then writes the
    /// pointer back into the element's slot below it, so the write offset
    /// retreats below the highest recorded slot on every such element.
    @[hand]
    pub(super) init_reloc_slots: alloc::collections::BTreeSet<u64>,
    /// Per-libc-symbol trampoline registry. When source code
    /// reaches for the *address* of a `Token::Sys` binding --
    /// either bare (`fp = lstat;`) or in a static initializer
    /// (a function-pointer dispatch table referencing libc) --
    /// c5 has no compile-time
    /// libc address to fold in. Instead the parser synthesizes a
    /// tiny c5 function that re-pushes its parameters and
    /// re-dispatches through an external call. Each entry maps
    /// `sys_sym_idx` to a
    /// fresh synthetic-symbol idx whose `.val` carries the
    /// trampoline's `ent_pc`; the walker reads that live `val`
    /// through `live_fun_val` when it emits the matching
    /// `Inst::ImmCode` for the address-of site, and
    /// `resolve_code_relocs` patches any data-slot CodeReloc
    /// against the same `Symbol::val`. Trampolines are
    /// emitted in [`Self::emit_sys_trampolines`] after every
    /// real function body lands so they never split a caller
    /// mid-emission.
    @[keep Keyed]
    sys_trampoline_sym: alloc::collections::BTreeMap<usize, usize>,
    /// [`Program::sys_trampolines`].
    @[keep Keyed]
    sys_trampolines: Vec<(u64, i64)>,
    /// Declarations recorded so far; see `BindingInfo::decl_seq`.
    @[keep Sequence]
    decl_count: u32,

    /// Per-TU counter for anonymous compound-literal backing
    /// symbols. C99 6.5.2.5 compound literals at file scope
    /// (`Type *p = &(Type){ ... };`) need a synthetic symbol so the
    /// linker can resolve the `&` reloc; the name is
    /// `__compound.<n>` with `n` incrementing on every literal.
    /// The same counter feeds block-scope compound literals that
    /// spill to internal-linkage storage. Reset implicitly via
    /// `Compiler::default()` on every fresh compile.
    @[copy]
    next_compound_literal_id: usize,

    /// `(data offset, symbol index)` of every staged-literal symbol,
    /// ascending by offset. `truncate_data` retires the suffix whose
    /// storage it reclaims: those offsets go back to unrelated objects,
    /// and the data-object model identifies an object by its start.
    @[hand]
    staged_literal_syms: Vec<(i64, usize)>,

    /// `(function, spelling, data offset)` of every `__func__` object
    /// already materialized. C99 6.4.2.2 declares one object per
    /// function, so a second reference resolves to the same storage.
    @[len]
    func_name_objects: Vec<(String, String, i64)>,
    /// Per-TU counter for the `__func__.<n>` backing symbols, shared
    /// across the three spellings.
    @[copy]
    next_func_name_id: usize,

    /// Symbol indices of block-scope statics' emission records pushed
    /// while the current function body parses. Function close stamps
    /// each record's `owner_ent_pc` (mirrors `pending_block_locals`).
    @[hand]
    pending_block_static_syms: Vec<usize>,
    /// Suffix counter for `name.<n>` emission records.
    @[copy]
    next_block_static_id: usize,

    /// Original `(source, opts)` snapshot captured in `with_options`
    /// when auto-include retry is permitted. On a "unknown function
    /// `name`" error during [`Self::compile`] the snapshot is
    /// re-used: the header that declares `name` (looked up in
    /// `headers::header_declaring`) is appended to
    /// `opts.force_includes` and a fresh `Compiler` runs the source
    /// from scratch. A call needs a prior declaration (C17 6.5.1p2, the
    /// implicit declaration C90 6.3.2.2 allowed is gone); the retry
    /// supplies the one a library function's header carries. `None`
    /// after the first retry attempt, so the recursion stops at one level.
    @[keep Unit]
    retry_state: Option<(alloc::sync::Arc<String>, CompileOptions)>,
    /// The unit's text as written, which diagnostics quote.
    @[keep Unit]
    unit_text: Option<alloc::sync::Arc<String>>,
    /// The files diagnostics quoted, by the name their lines carry.
    @[keep Unit]
    written: core::cell::RefCell<alloc::collections::BTreeMap<String, Option<diag::Written>>>,

    /// The first pass's recorded preprocessor state, letting a retry
    /// reuse that pass instead of re-preprocessing when the appended
    /// force-include provably cannot change it.
    @[keep Unit]
    pp_reuse: Option<PpReuse>,
}
}

impl Compiler {
    /// Construct a compiler for the default target (the host).
    /// Equivalent to `Compiler::with_target(source,
    /// Target::default_target())`. Most tests reach for this; the
    /// CLI uses the explicit-target form so `--target=` flows
    /// through to the codegen.
    pub fn new(source: String) -> Self {
        Self::with_target(source, Target::default_target())
    }

    /// Construct a compiler for a specific native target with all
    /// driver options left at their defaults.
    pub fn with_target(source: String, target: Target) -> Self {
        Self::with_options(source, target, CompileOptions::default())
    }

    /// The `-H`-shape include trace. Empty when constructed
    /// without `CompileOptions::with_track_includes(true)`.
    pub fn include_trace(&self) -> Vec<String> {
        self.include_records
            .iter()
            .filter(|r| r.status != crate::IncludeStatus::Embedded)
            .map(IncludeRecord::trace_line)
            .collect()
    }

    /// The recorded `#include` resolutions, in directive order.
    /// Feeds `depfile::prerequisites` for the `-M` flag family.
    pub fn include_records(&self) -> &[IncludeRecord] {
        &self.include_records
    }

    /// The preprocessing failure deferred from construction, if any.
    /// `compile` reports it too; a caller that stops at the
    /// preprocessor (`-M` / `-MM`) reads it here instead.
    pub fn preprocess_error(&self) -> Option<&C5Error> {
        self.deferred_error.as_ref()
    }

    /// Diagnostics the preprocessor produced. `compile` folds these
    /// into `Program::text_diagnostics`; a caller that stops at the
    /// preprocessor reads them here.
    pub fn preprocess_warnings(&self) -> &[String] {
        &self.notes
    }

    /// Cataloged diagnostics reported so far. Construction reports the
    /// ones that come out of the `#pragma` set, before any parse.
    pub fn diagnostics(&self) -> &[crate::c5::diag::Diagnostic] {
        self.sink.diagnostics()
    }

    /// Construct a compiler with the full set of preprocessor /
    /// driver knobs bundled into a [`CompileOptions`] struct.
    /// This is the single shared implementation behind every
    /// `Compiler::new` and `Compiler::with_target` callable;
    /// callers that need `-D` / `-I` / `-include` / source-label
    /// / `-H` flags reach for this directly.
    ///
    /// Preprocessor failures (unterminated `#if`, duplicate
    /// `#else`, ...) are stored on the struct and surfaced when
    /// [`Self::compile`] runs -- this keeps the construction API
    /// infallible so the `Compiler::new(src).compile()` shape
    /// every existing caller uses keeps working.
    /// Run the preprocessor on `source` with the same setup
    /// `with_options` performs and return the expanded text. Used
    /// by the `--dump-pp` / `-E` CLI mode to surface what the
    /// lexer is about to see, without paying for the parse / codegen
    /// passes. Errors propagate via `Result` rather than the
    /// deferred-error channel because the caller has no compiler
    /// state to attach them to.
    pub fn preprocess(
        source: String,
        target: Target,
        opts: CompileOptions,
    ) -> Result<String, C5Error> {
        Self::preprocess_tracked(source, target, opts).map(|(text, _)| text)
    }

    /// As [`Self::preprocess`], also returning the include records the run
    /// opened. The assembler driver needs both from one pass: the expanded
    /// text to assemble and the records to render `-M` dependencies from.
    pub fn preprocess_tracked(
        source: String,
        target: Target,
        opts: CompileOptions,
    ) -> Result<(String, Vec<IncludeRecord>), C5Error> {
        let mut pp = Self::configure_preprocessor(target, &opts);
        let text = pp.process(&source)?;
        Ok((text, pp.include_records))
    }

    /// [`Self::preprocess`], with the names the `#pragma weak name = target`
    /// lines the pass consumed define.
    pub(crate) fn preprocess_weak_aliases(
        source: String,
        target: Target,
        opts: CompileOptions,
    ) -> Result<(String, Vec<String>), C5Error> {
        let mut pp = Self::configure_preprocessor(target, &opts);
        let text = pp.process(&source)?;
        let aliases = pp
            .weak_pragmas
            .into_iter()
            .filter(|(_, target)| target.is_some());
        Ok((text, aliases.map(|(name, _)| name).collect()))
    }

    /// The `#define` lines of the macros `source` ends with (`-dM -E`).
    pub fn preprocess_macros(
        source: String,
        target: Target,
        opts: CompileOptions,
    ) -> Result<Vec<String>, C5Error> {
        let mut pp = Self::configure_preprocessor(target, &opts);
        pp.process(&source)?;
        Ok(pp.macro_definitions())
    }

    /// One unit through the preprocessor to its end, for `-E`: the text, the
    /// include records, the closing macro definitions when `macros` asks for
    /// them (`-dM`), and every diagnostic the pass reported. An error among
    /// those fails the unit after its text is written; a hard error stops
    /// the pass and carries the ones before it.
    pub fn preprocess_unit(
        source: String,
        target: Target,
        opts: CompileOptions,
        macros: bool,
    ) -> Result<Preprocessed, C5Error> {
        let mut pp = Self::configure_preprocessor(target, &opts);
        let text = pp.process_to_end(&source)?;
        Ok(Preprocessed {
            macros: if macros {
                pp.macro_definitions()
            } else {
                Vec::new()
            },
            diagnostics: pp.sink.take(),
            include_records: pp.include_records,
            text,
        })
    }

    /// Assemble one assembly source unit for `target`, yielding the program the
    /// object writers consume. The unit routes through the same
    /// section-directive engine as a file-scope `asm("...")`, so the two
    /// accept the same constructs and diagnose the rest identically, each
    /// error at its source line.
    pub fn assemble(text: &str, target: Target, opts: CompileOptions) -> Result<Program, C5Error> {
        let label = opts.source_label.clone();
        let (text, lines) = crate::c5::asm::AsmSourceMap::read(text, &label);
        // No C source and no retry state: the auto-include retry rebuilds
        // from the source string, which would drop the ingested unit.
        let mut this = Self::build("", target, opts);
        // A row at the level its code resolves to; an ignored warning is none.
        let diagnostic = |sink: &crate::c5::diag::Sink, e: crate::c5::asm::AsmError| {
            let loc = lines.loc(e.line);
            let level = match e.is_error() {
                true => Level::Error,
                false => sink.level(e.code, loc.as_ref()),
            };
            let text = crate::c5::asm::source_message(&e.text);
            let d = match loc {
                Some(loc) => Diagnostic::new(e.code, level, Some(loc), text),
                None => Diagnostic::new(e.code, level, None, alloc::format!("{label}: {text}")),
            };
            let d = e.invoked_at.iter().fold(d, |d, &line| {
                d.with_note(lines.loc(line), "macro invoked from here")
            });
            (level != Level::Ignore).then_some(d)
        };
        match this.ingest_file_scope_asm(&text, false) {
            Ok(warnings) => {
                for e in warnings {
                    if let Some(d) = diagnostic(&this.sink, e) {
                        this.sink.record(d);
                    }
                }
            }
            Err(rows) => {
                let rows = rows.0.into_iter();
                let rows = rows.filter_map(|e| diagnostic(&this.sink, e));
                return Err(C5Error::Compile(rows.collect()));
            }
        }
        let mut program = this.compile_one_pass()?;
        // The reserved `.data` prefix keeps a c5 global's address away from
        // the null pointer. An assembled unit has no C source and so no c5
        // global; every byte it defines lives in an asm section, leaving the
        // prefix as eight bytes of `.data` the source does not define.
        program.data.clear();
        Ok(program)
    }

    /// Construct a `Preprocessor` from `opts`. Shared by the `-E`
    /// dump path and the compile path, which differ only in how they
    /// drive `process()` afterward.
    fn configure_preprocessor(target: Target, opts: &CompileOptions) -> Preprocessor {
        let mut pp = Preprocessor::new(target.id_str(), target, env!("CARGO_PKG_VERSION"));
        // The `-W` family governs this pass's diagnostics too; the
        // pragmas it records then refine them per position.
        pp.sink.set_config(opts.diag_config());
        // `-m16` / `-m32` reach the front end as an ELFCLASS32 object, and
        // those units take the i386 predefine set.
        // `-mcmodel` moves the `__code_model_*__` name the same way, and
        // `-fshort-wchar` the `wchar_t` pair.
        pp.set_unit_model(opts.elf_class, opts.code_model, opts.short_wchar);
        if target == Target::MacOSAarch64 {
            pp.set_macos_min(opts.macos_min);
        }
        if opts.no_fp_regs {
            pp.drop_simd_macros();
        }
        if target.is_x86_64() {
            pp.set_x86_features(opts.x86_features);
        }
        if target.is_wasm() {
            pp.set_wasm_simd128(opts.wasm_simd128);
            pp.set_wasm_tail_call(opts.wasm_tail_call);
            pp.set_wasm_exceptions(opts.wasm_exceptions);
            pp.set_wasm_atomics(opts.wasm_atomics);
        }
        if target.is_aarch64() {
            let features = opts.aarch64_features.unwrap_or_else(|| {
                crate::c5::Aarch64Features::default_for(target == Target::MacOSAarch64)
            });
            let features = if opts.no_fp_regs {
                features.without_fp()
            } else {
                features
            };
            pp.set_aarch64_features(features, opts.short_wchar);
        }
        pp.set_plain_char_signed(opts.plain_char_signed(target));
        if opts.gnu {
            if let Some(version) = opts.gnuc_version {
                pp.set_gnuc_version(version);
            }
            pp.enable_gnu(opts.gnu89_inline, !opts.gnu_dialect);
        }
        if opts.msvc && target.is_windows() {
            pp.enable_msvc(target);
        }
        pp.set_source_label(&opts.source_label);
        pp.set_own_source(opts.own_source);
        pp.set_std(opts.std);
        pp.set_trigraphs(opts.trigraphs);
        pp.set_track_includes(opts.track_includes);
        pp.set_keep_pragmas(opts.keep_pragmas);
        pp.set_preprocessed(opts.preprocessed);
        pp.set_asm_source(opts.asm_source);
        if let Some(secs) = opts.translation_time {
            pp.set_translation_time(secs);
        }
        for path in &opts.include_paths {
            pp.add_search_path(path);
        }
        for path in &opts.quote_include_paths {
            pp.add_quote_path(path);
        }
        for path in &opts.embed_paths {
            pp.add_embed_path(path);
        }
        for path in &opts.isystem_paths {
            pp.add_isystem_path(path);
        }
        for path in &opts.system_include_paths {
            pp.add_system_fallback_path(path);
        }
        for path in &opts.own_header_roots {
            pp.add_own_header_root(path);
        }
        pp.set_files(&opts.files);
        pp.set_nostdinc(opts.nostdinc);
        pp.set_nostdlibinc(opts.nostdlibinc);
        if let Some(dir) = &opts.compiler_include_dir {
            pp.set_compiler_include_dir(dir);
        }
        pp.set_no_builtin(opts.no_builtin);
        for name in &opts.no_builtin_fns {
            pp.set_no_builtin_name(name);
        }
        pp.set_hosted(!opts.freestanding);
        if let Some(tokens) = opts.macro_expansion_limit {
            pp.set_expansion_limit(tokens);
        }
        for name in &opts.force_includes {
            pp.add_force_include(name);
        }
        #[cfg(feature = "zig")]
        if opts.zig_translate {
            Self::configure_aro(&mut pp, target, opts);
            return pp;
        }
        // `-O` predefines `__OPTIMIZE__` before the CLI lists so `-D` and
        // `-U` override it. `NDEBUG` is the user's.
        if opts.optimize {
            pp.define("__OPTIMIZE__", "1");
        }
        for (name, body) in &opts.defines {
            pp.define(name, body);
        }
        for name in &opts.undefines {
            pp.undef(name);
        }
        pp
    }

    /// The predefines and operators of the Aro configuration `zig
    /// translate-c` runs for the unit, then the `-D` and `-U` options and
    /// those `translate-c` adds after them, each on a line of Aro's
    /// `<command line>` source.
    #[cfg(feature = "zig")]
    fn configure_aro(pp: &mut Preprocessor, target: Target, opts: &CompileOptions) {
        use crate::c5::preprocessor::aro::{self, Mode};
        use crate::zig::cpu::{CpuChoice, feature_names};
        let args = opts.aro_args;
        let ilp32 = opts.elf_class == crate::c5::ElfClass::Elf32 || target.is_ilp32();
        let x86 = opts.x86_isa_chosen.then_some(opts.x86_features);
        let cpu = CpuChoice::of_options(target, opts.cpu_name.clone(), opts.aarch64_features, x86);
        pp.adopt_aro(aro::Unit {
            target,
            ilp32,
            std_version: opts.std.0,
            gnu: !args.iso,
            hosted: !opts.freestanding,
            optimize: args.mode != Mode::Debug,
            optimize_size: args.mode == Mode::ReleaseSmall,
            macos_min: opts.macos_min,
            short_wchar: opts.short_wchar,
            char_signed: opts.plain_char_signed(target),
            code_model: opts.code_model,
            cpu: feature_names(target, &cpu),
        });
        let mut line = 0;
        for (name, body) in &opts.defines {
            line += 1;
            pp.define_logged(name, body, ("<command line>", line, 9));
        }
        for name in &opts.undefines {
            line += 1;
            pp.undef(name);
        }
        let added = aro::command_line_defines(target, ilp32, args.mode, args.link_libc);
        for (name, body) in added {
            line += 1;
            pp.define_logged(name, body, ("<command line>", line, 9));
        }
    }

    /// Reserve `n_slots` eight-byte frame cells and return the
    /// negative base offset, bumping the high-water mark. Callers
    /// own any `multi_cell_temps` push and any `loc_offs` recycle.
    pub(super) fn reserve_slots(&mut self, n_slots: i64) -> i64 {
        // A zero-size object (GNU C's empty aggregate) takes a cell too, so
        // its address is its own and inside the frame.
        self.loc_offs += n_slots.max(1);
        if self.loc_offs > self.max_loc_offs {
            self.max_loc_offs = self.loc_offs;
        }
        -self.loc_offs
    }

    /// Mark the block-lifetime storage based at `base` (the most negative
    /// slot of the object) as committed, so the call-argument staging
    /// recycle cannot reclaim it while evaluating an enclosing expression.
    pub(super) fn commit_block_slot(&mut self, base: i64) {
        self.committed_loc_offs = self.committed_loc_offs.max(-base);
    }

    pub fn with_options(source: String, target: Target, opts: CompileOptions) -> Self {
        // The retry re-runs the compile from this source, so it is kept
        // rather than copied; only the options, which the retry extends
        // with a force-include, need a copy. Recording for pass reuse is
        // skipped when the retry is off for every name.
        let retry_opts = opts.clone();
        let record = !(opts.library_headers_withdrawn()
            || opts.freestanding
            || opts.no_builtin
            || opts.preprocessed
            || opts.zig_translate);
        let source = alloc::sync::Arc::new(source);
        let mut this = Self::build_recording(&source, target, opts, record);
        this.unit_text = Some(source.clone());
        this.retry_state = Some((source, retry_opts));
        this
    }

    fn build(source: &str, target: Target, opts: CompileOptions) -> Self {
        Self::build_recording(source, target, opts, false)
    }

    /// Run the preprocessor and construct the compiler. With `record`,
    /// the run additionally captures the reuse state the auto-include
    /// retry consults ([`Self::build_retry`]).
    fn build_recording(source: &str, target: Target, opts: CompileOptions, record: bool) -> Self {
        // Run the preprocessor first so we know the
        // `#pragma binding(...)` set before seeding the symbol
        // table. The bindings come from whichever standard headers
        // the source `#include`s (or doesn't); a fixture that needs
        // `printf` but skips `<stdio.h>` will fail with a clear
        // "no `#pragma binding(... ::printf, ...)` is in scope"
        // error out of the codegen's import resolver, not a
        // mysterious link-time mismatch.
        let mut pp = Self::configure_preprocessor(target, &opts);
        #[cfg(feature = "codegen_test")]
        let pp_start = std::time::Instant::now();
        let (preprocessed, pp_reuse, deferred_error) = if record {
            match pp.process_recording(source) {
                Ok((s, cache)) => (s, Some(cache), None),
                Err(e) => (String::new(), None, Some(e)),
            }
        } else {
            match pp.process(source) {
                Ok(s) => (s, None, None),
                Err(e) => (String::new(), None, Some(e)),
            }
        };
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_TIME_PASSES").is_ok() {
            eprintln!("pass: preprocess -- {}us", pp_start.elapsed().as_micros());
        }
        let mut this = Self::finish_build(pp, preprocessed, deferred_error, target, opts);
        this.pp_reuse = pp_reuse;
        this
    }

    /// One auto-include retry pass: reuse the recorded first pass when
    /// the appended force-include provably cannot change it, else run a
    /// full build from source.
    fn build_retry(
        source: &str,
        target: Target,
        opts: CompileOptions,
        prior: Option<&PpReuse>,
    ) -> Self {
        if let Some(prior) = prior {
            let mut pp = Self::configure_preprocessor(target, &opts);
            #[cfg(feature = "codegen_test")]
            let pp_start = std::time::Instant::now();
            if let Some(text) = pp.process_reusing(prior) {
                #[cfg(feature = "codegen_test")]
                if std::env::var("BADC_TIME_PASSES").is_ok() {
                    eprintln!(
                        "pass: preprocess (source pass reused) -- {}us",
                        pp_start.elapsed().as_micros()
                    );
                }
                return Self::finish_build(pp, text, None, target, opts);
            }
        }
        Self::build(source, target, opts)
    }

    /// Construct the compiler from a finished preprocessor run.
    fn finish_build(
        mut pp: Preprocessor,
        preprocessed: String,
        deferred_error: Option<C5Error>,
        target: Target,
        opts: CompileOptions,
    ) -> Self {
        // Debug knob: when BADC_DUMP_PP is set, write the post-
        // preprocessor source to /tmp/badc-pp.c so the exact token
        // stream the lexer is about to see can be inspected. Read
        // only under the `codegen_test` feature so a production build
        // never consults the environment.
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_DUMP_PP").is_ok() {
            let _ = std::fs::write("/tmp/badc-pp.c", &preprocessed);
        }
        let zig = opts
            .zig_translate
            .then(|| zig_record::ZigRecord::new(pp.logged_macros()));
        let mut dylibs = pp.dylibs;
        for spec in &mut dylibs {
            (spec.bindings).retain(|b| !opts.link_defined_fns.contains(&b.local_name));
        }
        let pending_exports = pp.exports;
        let pragma_weak = pp.weak_pragmas;
        // The preprocessor's diagnostics head the unit's, and the pragmas
        // it recorded are keyed on byte offsets into `preprocessed`, which
        // is what the lexer reads, so they govern the parser's as well.
        let pp_diagnostics = pp.sink.take();
        let pp_control = pp.sink.into_control();
        let pp_include_records = pp.include_records;
        let pp_system_headers = pp.system_headers;
        let pp_entrypoint = pp.entrypoint;
        let pp_subsystem = pp.subsystem;
        let pp_default_libs = pp.default_libs;
        let pp_linker_directives = pp.linker_directives;
        let pp_intrinsics = pp.intrinsics;
        let pp_functions = pp.functions;
        let pp_unresolved_intrinsics = pp.unresolved_intrinsics;

        let mut symbols = Vec::new();
        let mut symbol_index = lexer::SymbolIndex::new();
        let shadowed = lexer::init_symbols(&mut symbols, &mut symbol_index, &dylibs);
        if opts.std.c23_keywords() {
            lexer::init_c23_keywords(&mut symbols, &mut symbol_index);
        }
        if target.ms_extensions() {
            lexer::init_ms_keywords(&mut symbols, &mut symbol_index);
        }
        // The dead-store bookkeeping is a cost the parser pays only when
        // the row reports somewhere, which a pragma decides as much as
        // the command line does.
        let warn_dead_store = opts.diag.level(crate::c5::diag::Code::DEAD_STORE)
            != crate::c5::diag::Level::Ignore
            || pp_control.may_report(crate::c5::diag::Code::DEAD_STORE);
        let mut sink = crate::c5::diag::Sink::new(opts.diag_config(), pp_control);
        for d in pp_diagnostics {
            sink.record(d);
        }
        for b in shadowed {
            sink.emit(
                crate::c5::diag::Code::SHADOWED_BINDING,
                None,
                format!(
                    "`#pragma binding({}::{}, \"{}\")` is shadowed by an earlier \
                     binding from `{}`; the later binding is ignored. Remove or \
                     reorder one of the two.",
                    b.dylib, b.local_name, b.real_symbol, b.kept_dylib
                ),
            );
        }

        // Pointers are data offsets in the interpreter and in constant
        // folding, so no object may sit at offset 0, the null pointer.
        let data: Vec<u8> = alloc::vec![0u8; crate::c5::layout::DATA_GUARD];

        let lex = {
            let mut l = Lexer::new(preprocessed);
            l.column_places = core::mem::take(&mut pp.column_places);
            l.literal_macros = core::mem::take(&mut pp.literal_macros);
            // Wide literals take their element width, and `L'...'` its
            // type, from the target's `wchar_t`.
            let wchar = target.wchar_type(opts.short_wchar);
            l.wchar_bytes = wchar.bytes;
            l.wchar_signed = wchar.signed;
            l.char_signed = opts.plain_char_signed(target);
            l.ms_int_suffixes = target.ms_extensions();
            l.long_double = target.long_double();
            l.fp_contract_default = opts.fp_contract == FpContract::On;
            l.fp_contract = l.fp_contract_default;
            l
        };
        Self {
            lex,
            symbols,
            symbol_index,
            scope_bound: Vec::new(),
            block_scopes: Vec::new(),
            param_list_scopes: 0,
            deferred_error,
            dylibs,
            warned_string_overruns: alloc::collections::BTreeSet::new(),
            operand_start: 0,
            value_start: crate::c5::diag::Site::default(),
            stmt_start: None,
            array_elem_fn: None,
            measuring_init: false,
            linked_entities: crate::hash::HashMap::default(),
            target,
            biggest_align: if target.is_x86_64() {
                i64::from(opts.x86_features.biggest_alignment())
            } else {
                16
            },
            macos_min: opts.macos_min.unwrap_or(11 << 16),
            next_ent_pc: 0,
            data,
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            pending_empty_literal: None,
            data_pad_ranges: Vec::new(),
            data_align_marks: Vec::new(),
            flex_array_measured_count: None,
            ty: 0,
            loc_offs: 0,
            committed_loc_offs: 0,
            max_loc_offs: 0,
            multi_cell_temps: alloc::vec::Vec::new(),
            array_temps: alloc::vec::Vec::new(),
            vector_temps: alloc::vec::Vec::new(),
            func_over_aligned: alloc::vec::Vec::new(),
            func_local_addr_taken: false,
            uses_alloca_in_current_fn: false,
            func_vla_decls: 0,
            vla_type_sizes: crate::hash::HashMap::default(),
            stmt_expr_arena_ranges: Vec::new(),
            const_unevaluated: 0,
            unevaluated: 0,
            folded_builtin_lits: Vec::new(),
            fallthrough_marks: crate::hash::HashSet::default(),
            unprototyped_lists: Vec::new(),
            file_scope_fn_decls: crate::hash::HashMap::default(),
            const_object_fold: 0,
            address_probe_miss: None,
            static_duration_init: 0,
            constexpr_init: 0,
            ast: super::ast::Ast::new(),
            ast_acc: None,
            expr_fns: alloc::collections::BTreeMap::new(),
            expr_enums: alloc::collections::BTreeMap::new(),
            ast_vstack: Vec::new(),
            finished_functions: Vec::new(),
            ctfe_ssa_cache: alloc::collections::BTreeMap::new(),
            synthetic_ssa_funcs: Vec::new(),
            pending_local_init_ast: None,
            pending_local_aggregate_ast: None,
            pending_local_runtime_elements: Default::default(),
            loop_break_depth: 0,
            loop_continue_depth: 0,
            seh_contexts: Vec::new(),
            seh_funclets: 0,
            seh_trys: 0,
            nest_depth: 0,
            ptr_levels_past: core::cell::Cell::new(false),
            size_past: core::cell::Cell::new(false),
            labels: staged::LoggedMap::default(),
            unresolved_gotos: Vec::new(),
            local_label_scopes: LocalLabelScopes::default(),
            switch_cases: Vec::new(),
            param_sizes: Vec::new(),
            param_nonnull: Vec::new(),
            switch_defaults: Vec::new(),
            structs: Vec::new(),
            va_list_record: None,
            tag_bodies: crate::hash::HashMap::default(),
            tag_scopes: type_layout::TagScopes::file_scope(),
            enums: Vec::new(),
            enum_placeholder_tags: Vec::new(),
            deprecated_tags: Vec::new(),
            sink,
            notes: Vec::new(),
            file_asm: Vec::new(),
            asm_weak_names: Vec::new(),
            asm_global_names: Vec::new(),
            asm_bound_names: Default::default(),
            asm_visibility: Vec::new(),
            asm_variant_pcs: Vec::new(),
            asm_sym_sets: Vec::new(),
            pragma_weak,
            asm_file_names: Vec::new(),
            asm_idents: Vec::new(),
            asm_validate_sink: Default::default(),
            include_records: pp_include_records,
            system_headers: pp_system_headers,
            pp_entrypoint,
            pp_subsystem,
            pp_default_libs,
            pp_linker_directives,
            pp_intrinsics,
            pp_functions,
            pp_unresolved_intrinsics,
            tls_data: Vec::new(),
            tls_init_size: 0,
            data_relocs: Vec::new(),
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            tls_code_reloc_sym_idx: Vec::new(),
            pending_label_relocs: Vec::new(),
            in_function_body: false,
            pending_exports,
            declspec_exports: alloc::collections::BTreeSet::new(),
            init_funcs: Vec::new(),
            function_aliases: Vec::new(),
            pending_aliases: Vec::new(),
            object_aliases: Vec::new(),
            pending_incomplete_objects: Vec::new(),
            provisional_bounds: alloc::collections::BTreeSet::new(),
            pending_asm_globl: Vec::new(),
            current_func_return_ty: 0,
            object_size_scope: None,
            current_func_returns_void: false,
            current_func_variadic: false,
            pending_arg_pack: None,
            current_func_last_param: None,
            register_decays: Vec::new(),
            current_func_conv: crate::c5::target::CallConv::Target,
            current_func_attrs: DeclAttrs::default(),
            current_func_ret_fn: None,
            current_func_is_noreturn: false,
            current_func_returns_nonnull: None,
            pending: Pending::default(),
            pending_store_symbols: Vec::new(),
            warn_dead_store,
            no_entry_point: opts.no_entry_point,
            prototypes: opts.prototypes,
            zig,
            msvc: opts.msvc && target.is_windows(),
            data_align: 8,
            zero_region: Default::default(),
            tls_zero_region: Default::default(),
            image_align_error: None,
            tls_align: crate::c5::layout::TLS_ALIGN_MIN,
            export_all_functions: opts.export_all_functions,
            default_visibility: opts.default_visibility,
            no_builtin: opts.no_builtin,
            inline_stringops: opts.inline_stringops,
            lax_vectors: opts
                .lax_vectors
                .unwrap_or(if opts.msvc && target.is_windows() {
                    LaxVectors::All
                } else {
                    LaxVectors::None
                }),
            nostdinc: opts.library_headers_withdrawn(),
            freestanding: opts.freestanding,
            static_storage_limit: opts.static_storage_limit,
            x86_features: opts.x86_features,
            no_fp_regs: opts.no_fp_regs,
            wasm_simd128: opts.wasm_simd128,
            atomic_types_formed: Vec::new(),
            atomic_generic_libcalls: false,
            preprocessed: opts.preprocessed,
            auto_var_init: opts.auto_var_init,
            wrapv: opts.wrapv,
            sanitize: opts.sanitize,
            ubsan_types: alloc::collections::BTreeMap::new(),
            ubsan_files: alloc::collections::BTreeMap::new(),
            ubsan_interned_end: 0,
            bounds_subscript: None,
            ubsan_handlers: alloc::collections::BTreeMap::new(),
            operator_at: (0, 0),
            lvalue_at: (0, 0),
            fp_contract: opts.fp_contract,
            no_builtin_fns: opts.no_builtin_fns.clone(),
            optimize: opts.optimize,
            std: opts.std,
            vla_larger_than: opts.vla_larger_than,
            elf_class: opts.elf_class,
            inline_model: if opts.gnu89_inline {
                crate::c5::symbol::InlineModel::Gnu89
            } else {
                crate::c5::symbol::InlineModel::C99
            },
            strict_flex_arrays: opts.strict_flex_arrays,
            source_files: Vec::new(),
            source_file_index: crate::hash::HashMap::default(),
            last_source_file: 0,
            source_label: opts.source_label.clone(),
            asm_unit: opts.asm_source,
            variables: Vec::new(),
            pending_block_locals: Vec::new(),
            cleanup_scopes: Vec::new(),
            return_exits: alloc::collections::BTreeMap::new(),
            jumps: jumps::Jumps::default(),
            break_cleanup_depths: Vec::new(),
            continue_cleanup_depths: Vec::new(),
            current_function_name: String::new(),
            code_reloc_sym_idx: Vec::new(),
            sys_trampoline_sym: alloc::collections::BTreeMap::new(),
            sys_trampolines: Vec::new(),
            decl_count: 0,
            init_reloc_slots: alloc::collections::BTreeSet::new(),
            next_compound_literal_id: 0,
            staged_literal_syms: Vec::new(),
            func_name_objects: Vec::new(),
            next_func_name_id: 0,
            pending_block_static_syms: Vec::new(),
            next_block_static_id: 0,
            retry_state: None,
            unit_text: None,
            written: core::cell::RefCell::default(),
            pp_reuse: None,
        }
    }

    /// Resolve the ent_pcs for the program entry point
    /// (`main` or the `#pragma entrypoint(<name>)` override) and
    /// for an optional user-defined `DllMain`.
    ///
    /// `main` is optional today: shared-library output
    /// (`OutputKind::SharedLibrary`) doesn't need an entry point,
    /// and the executable-output writer surfaces a clear error if
    /// `entry_pc` doesn't land on real code. When neither `main`,
    /// any `#pragma export(...)`, nor a user-defined `DllMain` is
    /// present we still refuse, since the result would be an
    /// image with no callable entries at all.
    ///
    /// `#pragma entrypoint(<name>)` overrides the canonical
    /// `main`. The override goes through the same symbol-table
    /// lookup so the diagnostic is uniform: a missing entrypoint
    /// always reads `<name>() not defined`.
    ///
    /// A user-defined `DllMain` (any source-level function with
    /// that exact name) overrides the boilerplate `mov eax, 1;
    /// ret` DllMain stub the PE shared-library writer otherwise
    /// emits. We record the ent_pc here unconditionally --
    /// the VM / JIT / non-PE writers ignore it, and the PE writer
    /// only consults it for `--shared` builds. No signature
    /// validation: c5 trusts user `main` the same way and DllMain
    /// is just a different ABI.
    fn resolve_entry_and_dllmain_pcs(
        &self,
    ) -> Result<(usize, Option<usize>, Option<String>), C5Error> {
        let pragma_name = self.pp_entrypoint.as_deref();
        let default_name: &str = pragma_name.unwrap_or("main");
        let lookup_fun = |name: &str| {
            lexer::find_symbol(&self.symbols, &self.symbol_index, name)
                .filter(|&idx| self.symbols[idx].class == Token::Fun as i64)
        };
        // Without `#pragma entrypoint(<name>)`, accept any of
        // `main` / `wmain` / `WinMain` / `wWinMain` in that
        // priority order; the last three are the Windows C runtime's.
        let resolved_idx = lookup_fun(default_name).or_else(|| {
            if pragma_name.is_some() || !self.target.is_windows() {
                None
            } else {
                ["wmain", "WinMain", "wWinMain"]
                    .iter()
                    .find_map(|&n| lookup_fun(n).map(|idx| (n, idx)))
                    .map(|(_, idx)| idx)
            }
        });

        let dllmain_idx = lexer::find_symbol(&self.symbols, &self.symbol_index, "DllMain");
        let has_user_dllmain =
            dllmain_idx.is_some_and(|idx| self.symbols[idx].class == Token::Fun as i64);

        let (entry_pc, entry_name) = match resolved_idx {
            Some(idx) => (
                self.symbols[idx].val as usize,
                Some(self.symbols[idx].link_name().into()),
            ),
            None if !self.pending_exports.is_empty() || has_user_dllmain || self.no_entry_point => {
                (0, None)
            }
            None => {
                return Err(self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!("{default_name}() not defined"),
                ));
            }
        };
        let dllmain_pc =
            dllmain_idx.and_then(|idx| has_user_dllmain.then(|| self.symbols[idx].val as usize));
        Ok((entry_pc, dllmain_pc, entry_name))
    }

    /// Resolve `#pragma export(<name>)` directives against the
    /// now-finalized symbol table: the functions, and the names of the
    /// objects with external linkage, this unit defines. Anything else
    /// gets a clear diagnostic so a misspelled export doesn't silently
    /// produce a shared object missing the symbol the user expected.
    ///
    /// Drains `self.pending_exports` -- callers should only invoke
    /// once on the way out of `compile()`.
    /// The file-scope typedef names (C17 6.7.8) with the size and alignment
    /// of the type each names, an array's included, and the record a
    /// typedef of a complete structure or union names.
    fn typedef_layouts(&self) -> Vec<crate::c5::program::TypedefLayout> {
        let mut out = Vec::new();
        // A function type has no size (C17 6.5.3.4p1).
        let named = |s: &&crate::c5::symbol::Symbol| {
            s.class == Token::Typedef as i64 && !s.is_function_type
        };
        for s in self.symbols.iter().filter(named) {
            let ty = s.type_;
            let record = (types::is_struct_ty(ty) && types::struct_ptr_depth(ty) == 0)
                .then(|| types::struct_id_of(ty));
            if record.is_some_and(|id| {
                let d = &self.structs[id];
                !d.is_complete || d.is_vector || d.is_array
            }) || s.array_size < 0
            {
                continue;
            }
            let count = match s.array_dims.len() {
                0 | 1 => s.array_size.max(1),
                _ => s.array_dims.iter().product(),
            } as usize;
            let align = match s.type_align {
                0 => self.align_of_type(ty),
                a => a as usize,
            };
            let integer = s.array_size == 0 && types::is_integer_scalar_ty(ty);
            out.push(crate::c5::program::TypedefLayout {
                name: s.name.clone(),
                size: self.size_of_type(ty) * count,
                align,
                record: record.filter(|_| s.array_size == 0),
                signed: integer.then(|| !types::is_unsigned_ty(ty) && !types::is_bool_ty(ty)),
            });
        }
        out
    }

    /// Each file-scope function declaration with a prototype, each object
    /// declared and not defined, and each named record's member, with the
    /// type of its address, and each typedef name, spelled in C. A record or enum a typedef names is
    /// spelled by the first such name, as the tag may be the implementation's
    /// own or absent where the C library's typedef is the interface, and a
    /// `va_list` parameter by that name.
    fn function_prototypes(&self) -> Vec<(String, String)> {
        // A copy of the registry whose entries to rename carry a placeholder
        // tag, replaced in the spelling by the typedef name.
        let mut structs = self.structs.clone();
        let va_list =
            (self.va_list_record).map(|id| alloc::format!("struct {}*", structs[id].name));
        let name_va_list = |text: String| match &va_list {
            Some(record) => replace_word(&text, record, "va_list"),
            None => text,
        };
        let mut names: Vec<(String, &str)> = Vec::new();
        let rename = |structs: &mut Vec<StructDef>, id: usize| -> Option<String> {
            let d = &mut structs[id];
            if d.name.starts_with("__badc_typedef_") {
                return None;
            }
            let kind = match (d.enum_underlying.is_some(), d.is_union) {
                (true, _) => "enum",
                (false, true) => "union",
                (false, false) => "struct",
            };
            d.name = alloc::format!("__badc_typedef_{id}");
            Some(alloc::format!("{kind} {}", d.name))
        };
        for s in self
            .symbols
            .iter()
            .filter(|s| s.class == Token::Typedef as i64)
        {
            let ty = s.type_;
            let id = match types::enum_id_of(ty) {
                Some(id) => id,
                None if types::is_struct_ty(ty) => types::struct_id_of(ty),
                None => continue,
            };
            let bare = s.array_size == 0
                && if types::enum_id_of(ty).is_some() {
                    types::ptr_depth_of(ty) == 0
                } else {
                    types::struct_ptr_depth(ty) == 0
                };
            if bare && let Some(spelled) = rename(&mut structs, id) {
                names.push((spelled, s.name.as_str()));
            }
        }
        let functions = (self.symbols.iter()).filter(|s| {
            (s.class == Token::Fun as i64 || s.class == Token::Sys as i64)
                && s.fn_type.params.prototyped
                && !s.name.is_empty()
        });
        let mut out = Vec::new();
        for s in functions {
            let mut text =
                types::fn_type_spelling(self.ptr_level(s.type_), &s.fn_type, 1, &structs);
            for (spelled, name) in &names {
                text = replace_word(&text, spelled, name);
            }
            text = name_va_list(text);
            out.push((s.name.clone(), text));
        }
        // An object declared and not defined, as the type of its address:
        // `char**` for `char *optarg`, `char* (*)[2]` for `char *tzname[2]`.
        let objects = (self.symbols.iter()).filter(|s| {
            s.class == Token::Glo as i64
                && s.linkage == crate::c5::symbol::Linkage::External
                && !s.defined_here
                && !s.is_thread_local
                && !s.name.is_empty()
                && !s.fn_type.params.prototyped
                && s.fn_type.ret.is_none()
        });
        for s in objects {
            let elem = types::format_type(s.type_, &structs);
            let mut text = match (s.array_size, s.array_dims.len()) {
                (0, _) => alloc::format!("{elem}*"),
                (n, _) if n < 0 => alloc::format!("{elem} (*)[]"),
                (n, 0 | 1) => alloc::format!("{elem} (*)[{n}]"),
                (_, _) => continue,
            };
            for (spelled, name) in &names {
                text = replace_word(&text, spelled, name);
            }
            out.push((s.name.clone(), text));
        }
        // A typedef name, as `typedef <name>`, with the type of a pointer to
        // the type it names: `long*` for `typedef long ssize_t`. One naming
        // a record or an enumeration is its spelling of that type.
        for (idx, s) in self.symbols.iter().enumerate() {
            if s.class != Token::Typedef as i64 || s.name.is_empty() || s.array_dims.len() > 1 {
                continue;
            }
            let ty = s.type_;
            let tagged = (types::is_struct_ty(ty) && types::struct_ptr_depth(ty) == 0)
                || (types::enum_id_of(ty).is_some() && types::ptr_depth_of(ty) == 0);
            let mut text = match (self.symbol_fn(idx), s.array_size) {
                (Some((f, _)), 0) if s.is_function_type => {
                    types::fn_type_spelling(ty, &f, 1, &structs)
                }
                (Some((f, depth)), 0) => {
                    types::fn_type_spelling(self.ptr_level(ty), &f, depth + 1, &structs)
                }
                (Some(_), _) => continue,
                (None, 0) if tagged => continue,
                (None, 0) => alloc::format!("{}*", types::format_type(ty, &structs)),
                (None, n) if n < 0 => continue,
                (None, n) => alloc::format!("{} (*)[{n}]", types::format_type(ty, &structs)),
            };
            for (spelled, name) in &names {
                text = replace_word(&text, spelled, name);
            }
            text = name_va_list(text);
            out.push((alloc::format!("typedef {}", s.name), text));
        }
        // Each member of a named record, as `member <record>.<member>`, with
        // the type of its address; a bit-field has none.
        for d in &structs {
            if !d.is_complete || d.is_vector || d.is_array || d.enum_underlying.is_some() {
                continue;
            }
            let kind = if d.is_union { "union" } else { "struct" };
            let spelled = alloc::format!("{kind} {}", d.name);
            let record = match names.iter().find(|(s, _)| *s == spelled) {
                Some((_, name)) => (*name).to_string(),
                None if d.name.starts_with("__anon_") => continue,
                None => spelled,
            };
            for f in &d.fields {
                if f.bit_width > 0 || f.name.is_empty() || f.array_dims.len() > 1 {
                    continue;
                }
                let elem = types::format_type(f.ty, &structs);
                let mut text = match (f.fn_ptr_indirection, f.array_size) {
                    (0, 0) => alloc::format!("{elem}*"),
                    (0, n) if n < 0 => alloc::format!("{elem} (*)[]"),
                    (0, n) => alloc::format!("{elem} (*)[{n}]"),
                    (k, 0) => {
                        types::fn_type_spelling(self.ptr_level(f.ty), &f.fn_type, k + 1, &structs)
                    }
                    _ => continue,
                };
                for (spelled, name) in &names {
                    text = replace_word(&text, spelled, name);
                }
                text = name_va_list(text);
                // A member of an unnamed record type has no spelling.
                if text.contains("__anon_") {
                    continue;
                }
                out.push((alloc::format!("member {record}.{}", f.name), text));
            }
        }
        out
    }

    fn resolve_exports(
        &mut self,
    ) -> Result<(Vec<crate::c5::program::ExportedFunction>, Vec<String>), C5Error> {
        use crate::c5::symbol::Linkage;
        let mut exports = Vec::with_capacity(self.pending_exports.len());
        let mut objects = Vec::new();
        for name in core::mem::take(&mut self.pending_exports) {
            let Some(idx) = lexer::find_symbol(&self.symbols, &self.symbol_index, &name) else {
                return Err(self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!(
                        "`#pragma export({name})` -- no such symbol; the name must \
                     refer to a function or an object defined in this source"
                    ),
                ));
            };
            let sym = &self.symbols[idx];
            if sym.class == Token::Glo as i64
                && sym.defined_here
                && sym.linkage == Linkage::External
                && !sym.is_thread_local
            {
                objects.push(sym.link_name().into());
                continue;
            }
            let defined_fn = sym.class == Token::Fun as i64 && sym.defined_here;
            if self.declspec_exports.contains(&name) && !defined_fn {
                continue;
            }
            if sym.class != Token::Fun as i64 {
                return Err(self.compile_err(
                    Code::INVALID_PRAGMA,
                    format!(
                        "`#pragma export({name})` -- `{name}` is not a function or an \
                         object with external linkage this source defines"
                    ),
                ));
            }
            exports.push(crate::c5::program::ExportedFunction {
                name,
                ent_pc: self.symbols[idx].val as usize,
            });
        }
        // For a `--shared` build, export every non-static function
        // defined in this unit, matching the default visibility a
        // system toolchain gives a shared library: a runtime `dlopen`
        // consumer resolves an entry point (e.g. a module init
        // function) by name without a source-level pragma.
        // Functions named by `#pragma export` above are skipped here to
        // avoid duplicate export entries.
        if self.export_all_functions {
            use crate::c5::symbol::Linkage;
            for sym in &self.symbols {
                if sym.class != Token::Fun as i64
                    || sym.linkage != Linkage::External
                    || !sym.defined_here
                {
                    continue;
                }
                if exports.iter().any(|e| e.name == sym.link_name()) {
                    continue;
                }
                exports.push(crate::c5::program::ExportedFunction {
                    name: sym.link_name().into(),
                    ent_pc: sym.val as usize,
                });
            }
        }
        Ok((exports, objects))
    }

    fn failed(&mut self, e: C5Error) -> C5Error {
        self.with_echoes(e).after(self.sink.take())
    }

    /// Recover the function name from a compile error whose
    /// message has the shape ``unknown function `<name>`...``,
    /// returning `None` for any other error. Used to drive the
    /// auto-include retry in [`Self::compile`]: `header_declaring`
    /// keys off the extracted name to pick the right `#include`.
    fn parse_unknown_function_name_from(err: &C5Error) -> Option<String> {
        err.diagnostics().iter().find_map(|d| {
            let start = d.text.find("unknown function `")? + "unknown function `".len();
            let rest = &d.text[start..];
            let end = rest.find('`')?;
            Some(rest[..end].to_string())
        })
    }

    /// Compile the source. On success, the returned `Program`
    /// carries the per-function SSA + static data segment + the
    /// ent_pc of `main`.
    ///
    /// Auto-include retry: when the first pass fails with
    /// `unknown function `name`` and `name` is declared by one of
    /// the embedded standard headers (per `headers::header_declaring`
    /// + the build-time index in `BINDING_TO_HEADER`), this method
    /// transparently re-runs the compile with the matching header
    /// force-included, supplying the declaration a call needs (C17
    /// 6.5.1p2). The retry runs only once -- a second-pass failure
    /// propagates the original error.
    pub fn compile(mut self) -> Result<Program, C5Error> {
        let retry_state = self.retry_state.take();
        let pp_reuse = self.pp_reuse.take();
        let target = self.target;
        let mut result = self.compile_one_pass();
        let Some((source, mut opts)) = retry_state else {
            return result;
        };
        // Auto-include retry. Each pass that fails on an undeclared
        // function names the header declaring it; force-include that
        // header and run again. Looping (rather than retrying once)
        // resolves several independent missing headers. The
        // force-include set only grows, and a header already in it ends
        // the loop, so progress is monotone.
        let mut infos: Vec<String> = Vec::new();
        let mut autos: Vec<crate::c5::program::AutoInclude> = Vec::new();
        loop {
            let e = match result {
                Ok(mut prog) => {
                    // Surface each recovery through the same diagnostic
                    // pipeline the CLI colourizes (`info:` -> bold
                    // green), oldest first above the retry pass's own
                    // warnings.
                    for info in infos.into_iter().rev() {
                        prog.notes.insert(0, info);
                    }
                    for a in &mut autos {
                        a.bound = (prog.symbols.iter())
                            .any(|s| s.name == a.name && s.class == Token::Sys as i64);
                    }
                    prog.auto_includes = autos;
                    return Ok(prog);
                }
                Err(e) => e,
            };
            let Some(name) = Self::parse_unknown_function_name_from(&e) else {
                return Err(e);
            };
            if opts.declines_auto_include(&name) {
                return Err(e);
            }
            let header = match super::headers::header_declaring(&name, target) {
                Some(h) => h,
                None => return Err(e),
            };
            if opts.force_includes.iter().any(|h| h == header) {
                return Err(e);
            }
            opts.force_includes.push(header.to_string());
            infos.push(format!(
                "info: auto-including <{header}> for undeclared `{name}`"
            ));
            autos.push(crate::c5::program::AutoInclude {
                name,
                header: header.to_string(),
                bound: false,
            });
            let mut pass = Self::build_retry(&source, target, opts.clone(), pp_reuse.as_ref());
            pass.unit_text = Some(source.clone());
            result = pass.compile_one_pass();
        }
    }

    /// C99 6.9.2: a tentative definition and the later declarations of the
    /// object denote one object. A definition that did not fit the
    /// tentative's reservation, or a type completed after it, took fresh
    /// storage, leaving the references emitted before it addressing the
    /// abandoned slot. Move them onto the object's final storage: identifier
    /// snapshots in the parsed functions, and the pointer initializers
    /// already written into the data segment. Only object base addresses
    /// reach either channel, and the abandoned slot holds no other object,
    /// so the byte range identifies the relocated object alone.
    fn rebase_relocated_globals(&mut self) {
        let moves: Vec<(i64, i64, i64)> = self
            .symbols
            .iter()
            .flat_map(|s| {
                s.relocated_from
                    .iter()
                    .filter(|&&(old_off, _)| old_off != s.val)
                    .map(|&(old_off, old_bytes)| (old_off, old_bytes, s.val))
            })
            .collect();
        if moves.is_empty() {
            return;
        }
        let remap = RelocatedGlobals(moves.clone());
        for f in &mut self.finished_functions {
            use crate::c5::layout::DataOffsets;
            f.ast.remap_data_offsets(&remap);
        }
        let pw = self.target.ptr_width_bytes();
        for r in &mut self.data_relocs {
            let Some(&(old, _, new)) = moves.iter().find(|m| m.0 == r.target_anchor as i64) else {
                continue;
            };
            let target = r.target_offset as i64 - old + new;
            r.target_offset = target as u64;
            r.target_anchor = new as u64;
            let at = r.data_offset as usize;
            self.data[at..at + pw].copy_from_slice(&(target as u64).to_le_bytes()[..pw]);
        }
        for r in &mut self.tls_data_relocs {
            let Some(&(old, _, new)) = moves.iter().find(|m| m.0 == r.target_anchor as i64) else {
                continue;
            };
            let target = r.target_offset as i64 - old + new;
            r.target_offset = target as u64;
            r.target_anchor = new as u64;
            let at = r.data_offset as usize;
            self.tls_data[at..at + pw].copy_from_slice(&(target as u64).to_le_bytes()[..pw]);
        }
        for s in &mut self.symbols {
            s.relocated_from.clear();
        }
    }

    /// Run the full compile pipeline once with no auto-include
    /// retry. Shared by [`Self::compile`] (first pass) and by the
    /// retry branch inside the same method.
    fn compile_one_pass(mut self) -> Result<Program, C5Error> {
        if let Some(e) = self.deferred_error.take() {
            return Err(self.with_echoes(e));
        }
        // A hard error leaves with the diagnostics reported before it,
        // which the sink would otherwise keep for a caller that never
        // comes. The preprocessor's error already carries its own.
        #[cfg(feature = "codegen_test")]
        let parse_start = std::time::Instant::now();
        self.run_compile().map_err(|e| self.failed(e))?;
        self.declare_atomic_libcalls();
        self.declare_long_double_libcalls();
        self.declare_ubsan_handlers();
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_TIME_PASSES").is_ok() {
            eprintln!(
                "pass: run_compile (parse + AST build) -- {}us",
                parse_start.elapsed().as_micros()
            );
        }
        #[cfg(feature = "codegen_test")]
        let post_start = std::time::Instant::now();
        // Trampolines must land before the code-reloc resolve
        // pass: every static-init function-pointer site that
        // names a libc symbol references its trampoline by
        // sym idx, and `resolve_code_relocs` reads the
        // trampoline's `Symbol::val` (set during
        // `emit_sys_trampolines`) to backfill each CodeReloc's
        // `target_ent_pc`.
        self.emit_sys_trampolines();
        let registrations = self.reserve_destructor_registrations();
        self.resolve_code_relocs().map_err(|e| self.failed(e))?;
        // Cross-TU / undefined extern linkage. One model for every
        // consumer: the linker resolves the references, the VM and
        // the JIT refuse the unresolved ones, and no mode falls
        // back to phantom storage or a colliding pc.
        //
        // Every extern-declared `Token::Fun` symbol with no body in
        // this TU gets a unique placeholder ent_pc (past
        // `text.len()`), then has `Symbol::val` rewritten to that
        // PC. The walker reads `Symbol::val` through `live_fun_val`
        // when lowering an `Inst::Call`, so the matching call site
        // carries the placeholder as its `target_pc`. The native
        // codegen detects the placeholder (outside `[0,
        // text.len())`) and emits a `RelocCallSite` against the
        // symbol's name instead of resolving in place.
        let extern_imports = {
            use crate::c5::symbol::Linkage;
            let undefined_by_name = |sym: &crate::c5::symbol::Symbol| match sym.linkage {
                Linkage::External => true,
                Linkage::Internal => !sym.is_alias,
                _ => false,
            };
            let mut imports: alloc::vec::Vec<(usize, String)> = alloc::vec::Vec::new();
            let mut next_pc = self.next_ent_pc + 1;
            for sym in self.symbols.iter_mut() {
                // `is_fun_entity`: a scoped function declaration keeps
                // its entity on the slot after the name unbinds; it
                // still needs an import placeholder for its calls.
                // So does a `static` one no body defines (C99 6.9p3).
                if !sym.is_fun_entity() || sym.defined_here || !undefined_by_name(sym) {
                    continue;
                }
                imports.push((next_pc, sym.link_name().into()));
                sym.val = next_pc as i64;
                next_pc += 1;
            }
            // C99 6.2.2p2: an inline definition's identifier keeps
            // external linkage, so `&f` must denote the program's one
            // definition. The body carries `inline_body_name`, so the
            // identifier is free to take an import placeholder; `val`
            // keeps the real ent_pc and direct calls stay local. An
            // entry nothing references emits no symbol.
            for sym in self.symbols.iter_mut() {
                if !sym.is_fun_entity() || sym.inline_body_name.is_none() {
                    continue;
                }
                imports.push((next_pc, sym.link_name().into()));
                sym.inline_addr_pc = Some(next_pc as i64);
                next_pc += 1;
            }
            // C99 6.7.1 + 6.9.2: an `extern T x;` / `extern T
            // x[N];` declaration with no defining initializer in
            // this TU contributes no storage. The parser-time
            // tentative slot at `sym.val` is meaningless once the
            // unit is linked against the defining TU; clear it so
            // the walker's `live_glo_addr` returns
            // `GloAddr::Extern` and routes the address producer
            // through `imm_data_extern`. Without this clear, the
            // walker emits `Inst::ImmData(stale_offset)` and the
            // ET_REL writer lowers it as a `.data section symbol +
            // 0` reloc, losing the symbol identity needed for
            // cross-TU resolution. The same clear keeps a `#pragma
            // binding(data ...)` local (e.g. environ) undefined so
            // its references route through the GOT / loader import
            // instead of an uninitialized local slot.
            for sym in self.symbols.iter_mut() {
                if sym.declares_no_storage() {
                    sym.defined_here = false;
                    sym.val = 0;
                }
            }
            // A pointer-to-data initializer parsed while its target was an
            // undefined extern was recorded by name. When this unit later
            // defines the object, rewrite the entry as a direct data
            // relocation: the reference must bind to the definition, not
            // surface as an import of a symbol the unit itself defines.
            let mut still_extern = alloc::vec::Vec::new();
            for r in core::mem::take(&mut self.extern_data_relocs) {
                let defined = self.symbols.iter().position(|s| {
                    s.class == Token::Glo as i64
                        && s.defined_here
                        && !s.is_thread_local
                        && s.link_name() == r.symbol_name
                });
                let Some(sym_idx) = defined else {
                    still_extern.push(r);
                    continue;
                };
                let target = self.symbols[sym_idx].val + r.addend;
                let off = r.data_offset as usize;
                let pw = self.target.ptr_width_bytes();
                self.data[off..off + pw].copy_from_slice(&(target as u64).to_le_bytes()[..pw]);
                self.data_relocs.push(crate::c5::program::DataReloc {
                    data_offset: r.data_offset,
                    target_offset: target as u64,
                    target_anchor: self.symbols[sym_idx].val as u64,
                    target_sym: Some(sym_idx as u32),
                });
            }
            self.extern_data_relocs = still_extern;
            // Same rewrite for a `_Thread_local` slot: only the segment the
            // slot lives in differs.
            let mut still_extern = alloc::vec::Vec::new();
            for r in core::mem::take(&mut self.tls_extern_data_relocs) {
                let defined = self.symbols.iter().position(|s| {
                    s.class == Token::Glo as i64
                        && s.defined_here
                        && !s.is_thread_local
                        && s.link_name() == r.symbol_name
                });
                let Some(sym_idx) = defined else {
                    still_extern.push(r);
                    continue;
                };
                let target = self.symbols[sym_idx].val + r.addend;
                let off = r.data_offset as usize;
                let pw = self.target.ptr_width_bytes();
                self.tls_data[off..off + pw].copy_from_slice(&(target as u64).to_le_bytes()[..pw]);
                self.tls_data_relocs.push(crate::c5::program::DataReloc {
                    data_offset: r.data_offset,
                    target_offset: target as u64,
                    target_anchor: self.symbols[sym_idx].val as u64,
                    target_sym: Some(sym_idx as u32),
                });
            }
            self.tls_extern_data_relocs = still_extern;
            self.rebase_relocated_globals();
            // Record each defined object's byte size for the object
            // writers' symbol tables; the writers have no type layout.
            for i in 0..self.symbols.len() {
                let s = &self.symbols[i];
                if s.class != Token::Glo as i64 || !s.defined_here {
                    continue;
                }
                // A staged literal recorded its own reserved extent; its
                // `type_` describes one element.
                if s.is_compound_literal {
                    continue;
                }
                let elem = self.size_of_type(s.type_) as i64;
                let s = &mut self.symbols[i];
                s.data_byte_size = if s.is_zero_len_array {
                    0
                } else if s.array_size > 0 {
                    elem * s.array_size
                } else {
                    elem + s.fam_init_bytes
                };
            }
            // An object alias keeps its declared type; its symbol takes
            // the aliased object's size.
            for &(alias, target) in &self.object_aliases {
                self.symbols[alias].data_byte_size = self.symbols[target].data_byte_size;
            }
            // Function-pointer initializers (`int (*const fp)
            // (...) = some_fn;`) recorded a `code_relocs` row
            // whose `target_ent_pc` was the symbol's val at
            // parse time -- before the loop above assigned
            // placeholder PCs to extern callees. Refresh each
            // row whose source symbol is an extern function so
            // the ET_REL writer can identify it as a cross-TU
            // reference. Local code_relocs already carry the
            // function's ent_pc and keep it. An inline definition's
            // address takes the same route through `inline_addr_pc`:
            // the slot must hold the program's definition, not this
            // unit's body (C99 6.2.2p2).
            let addr_pc = |sym: &crate::c5::symbol::Symbol| -> Option<u64> {
                if let Some(pc) = sym.inline_addr_pc {
                    return Some(pc as u64);
                }
                (sym.is_fun_entity() && !sym.defined_here && undefined_by_name(sym))
                    .then_some(sym.val as u64)
            };
            for (reloc, &sym_idx) in self
                .code_relocs
                .iter_mut()
                .zip(self.code_reloc_sym_idx.iter())
            {
                if sym_idx == usize::MAX || sym_idx >= self.symbols.len() {
                    continue;
                }
                if let Some(pc) = addr_pc(&self.symbols[sym_idx]) {
                    reloc.target_ent_pc = pc;
                }
            }
            for (reloc, &sym_idx) in self
                .tls_code_relocs
                .iter_mut()
                .zip(self.tls_code_reloc_sym_idx.iter())
            {
                if sym_idx == usize::MAX || sym_idx >= self.symbols.len() {
                    continue;
                }
                if let Some(pc) = addr_pc(&self.symbols[sym_idx]) {
                    reloc.target_ent_pc = pc;
                }
            }
            imports
        };
        self.emit_destructor_registrations(registrations);
        let (entry_pc, dllmain_pc, resolved_entry_name) = self
            .resolve_entry_and_dllmain_pcs()
            .map_err(|e| self.failed(e))?;
        let (exports, exported_objects) = self.resolve_exports().map_err(|e| self.failed(e))?;
        self.lay_out_thread_locals();
        let tls_zero_fill_len = self.place_thread_local_zero_region();
        let typedefs = self.typedef_layouts();
        let prototypes = if self.prototypes {
            self.function_prototypes()
        } else {
            Vec::new()
        };
        #[cfg(feature = "zig")]
        let zig_translation = self.zig_translation();
        #[cfg(not(feature = "zig"))]
        let zig_translation = String::new();
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_TIME_PASSES").is_ok() {
            eprintln!(
                "pass: compiler post-parse (trampolines, relocs, imports, exports) -- {}us",
                post_start.elapsed().as_micros()
            );
        }
        // `.set name, target` aliases from file-scope asm. The binding follows
        // the unit's `.globl` / `.weak` directives, in either order and from
        // either statement, so the object writer settles it.
        let strlen_folds = !self.library_name_is_opaque("strlen");
        let variant_pcs = self.variant_pcs_names();
        let asm_definitions = self.file_scope_asm_definitions();
        let mut function_aliases = self.function_aliases;
        for (name, target, addend) in self.asm_sym_sets {
            function_aliases.push(crate::c5::program::FunctionAlias {
                name,
                target,
                bind: crate::c5::program::AliasBind::Assigned,
                addend,
            });
        }
        let zero_region = self.zero_region;
        let mut program = Program {
            target: self.target,
            data: self.data,
            file_asm: self.file_asm,
            asm_weak_names: self.asm_weak_names,
            asm_global_names: self.asm_global_names,
            asm_definitions,
            asm_visibility: self.asm_visibility,
            variant_pcs,
            asm_unit: self.asm_unit,
            asm_file_names: self.asm_file_names,
            asm_idents: self.asm_idents,
            data_align: self.data_align,
            image_align_error: self.image_align_error,
            data_ro_len: 0,
            data_relro_len: 0,
            zero_fill_len: 0,
            data_object_starts: self.data_object_starts,
            const_data_ranges: self.const_data_ranges,
            data_pad_ranges: self.data_pad_ranges,
            data_align_marks: self.data_align_marks,
            entry_pc,
            warnings: self.sink.take(),
            diag_control: self.sink.control().clone(),
            notes: self.notes,
            tls_data: self.tls_data,
            tls_init_size: self.tls_init_size,
            tls_zero_fill_len,
            tls_align: self.tls_align,
            exports,
            exported_objects,
            data_relocs: self.data_relocs,
            extern_data_relocs: self.extern_data_relocs,
            code_relocs: self.code_relocs,
            sys_trampolines: self.sys_trampolines,
            bind_trampoline_slots: false,
            weak_refs_by_name: false,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: self.fp_contract == FpContract::Fast,
            tls_data_relocs: self.tls_data_relocs,
            tls_extern_data_relocs: self.tls_extern_data_relocs,
            tls_code_relocs: self.tls_code_relocs,
            dylibs: self.dylibs,
            dllmain_pc,
            source_files: self.source_files,
            dwarf_language: crate::c5::program::DW_LANG_C99,
            debug_names: alloc::collections::BTreeMap::new(),
            // `source_label` carries the path the CLI passed at
            // `with_source_label`; mirror it onto the returned
            // `Program` so DWARF emitters that consume the path
            // (DW_AT_name on the CU DIE, line-program file 0)
            // don't surface empty fields when the caller forgets
            // to set it explicitly. Downstream emitters overwrite
            // the field when they have a more specific value.
            source_path: self.source_label.clone(),
            variables: self.variables,
            // Struct registry, exposed so the DWARF emitter can
            // walk member offsets / bitfield layouts and produce
            // `DW_TAG_structure_type` DIEs. The VM /
            // JIT / interpreter ignore this field.
            typedefs,
            prototypes,
            zig_translation,
            structs: self.structs,
            enums: self.enums,
            // Resolved entry name. Includes the value from a
            // source-level `#pragma entrypoint(<name>)` plus the
            // CRT-recognized fallbacks (`wmain`, `WinMain`,
            // `wWinMain`) chosen when `main` is absent.
            entry_name: resolved_entry_name,
            entry_pragma: self.pp_entrypoint.clone(),
            default_libs: core::mem::take(&mut self.pp_default_libs),
            linker_directives: core::mem::take(&mut self.pp_linker_directives),
            auto_includes: Vec::new(),
            freestanding: self.freestanding,
            x86_features: self.x86_features,
            no_fp_regs: self.no_fp_regs,
            wasm_simd128: self.wasm_simd128,
            strlen_folds,
            subsystem: self.pp_subsystem,
            // Compile output is pre-optimizer; only the explicit
            // `optimize()` step flips this on.
            finished_functions: self.finished_functions,
            // Snapshot the symbol table for the SSA walker. Only
            // the `array_size` and `type_` fields are read today,
            // but cloning the full Symbol keeps the walker's view
            // in sync with any later field additions.
            symbols: self.symbols,
            synthetic_ssa_funcs: self.synthetic_ssa_funcs,
            // The single-TU compile path doesn't run the walker
            // eagerly; produce_ssa_funcs invokes it at codegen
            // time via finished_functions. Leave empty so the
            // codegen sees the walker as the source of truth.
            user_ssa_funcs: Vec::new(),
            extern_function_imports: extern_imports,
            init_funcs: self.init_funcs,
            function_aliases,
        };
        program.place_zero_region(zero_region);
        Ok(program)
    }
}

/// Objects moved off their tentative reservation, as `(old offset, reserved
/// bytes, new offset)`. Reuses the compaction pass's offset surface so both
/// rebases reach the same fields.
struct RelocatedGlobals(Vec<(i64, i64, i64)>);

impl RelocatedGlobals {
    fn shift(&self, off: i64) -> i64 {
        match self
            .0
            .iter()
            .find(|&&(old, bytes, _)| off >= old && off < old + bytes)
        {
            Some(&(old, _, new)) => new + (off - old),
            None => off,
        }
    }
}

impl crate::c5::layout::DataRemap for RelocatedGlobals {
    /// Every offset is a candidate: an object outside the move table
    /// shifts by zero.
    fn in_data(&self, _off: i64) -> bool {
        true
    }

    fn remap(&self, off: i64, _anchor: i64) -> Option<i64> {
        Some(self.shift(off))
    }

    fn remap_span(&self, lo: i64, hi: i64) -> Option<(i64, i64)> {
        Some((self.shift(lo), self.shift(lo) + (hi - lo)))
    }
}

/// `text` with each occurrence of `word` that is a whole word replaced by
/// `with`: where an edge of `word` is an identifier character, no identifier
/// character continues it on that side. An empty `word` occurs nowhere.
fn replace_word(text: &str, word: &str, with: &str) -> String {
    if word.is_empty() {
        return text.to_string();
    }
    let ident = |c: char| c == '_' || c.is_ascii_alphanumeric();
    let (open, close) = (word.starts_with(ident), word.ends_with(ident));
    let mut out = String::new();
    let mut from = 0;
    for (i, _) in text.match_indices(word) {
        let end = i + word.len();
        if (open && text[..i].ends_with(ident)) || (close && text[end..].starts_with(ident)) {
            continue;
        }
        out += &text[from..i];
        out += with;
        from = end;
    }
    out + &text[from..]
}

#[cfg(test)]
mod replace_word_tests {
    use super::replace_word;

    #[test]
    fn an_empty_word_occurs_nowhere() {
        assert_eq!(replace_word("int (*)(void)", "", "x"), "int (*)(void)");
    }

    #[test]
    fn a_word_neither_continues_nor_ends_an_identifier() {
        let text = "void (*)(va_list, __builtin_va_list, va_list_t, va_list)";
        let want = "void (*)(V, __builtin_va_list, va_list_t, V)";
        assert_eq!(replace_word(text, "va_list", "V"), want);
        // An edge that is no identifier character bounds nothing.
        assert_eq!(replace_word("struct S**", "struct S*", "T"), "T*");
    }
}
