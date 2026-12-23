//! Type-system helpers for the c5 compiler.
//!
//! Pulled out of `compiler/mod.rs` because they're all pure functions
//! over the `i64` type-tag encoding -- no `Compiler` access, no
//! mutable state -- and the parser, codegen lowering, and constant
//! folder all reach for them. Keeping the helpers in their own file
//! makes the parser entry points easier to scan; nothing else changed.
//!
//! ## Type-tag encoding
//!
//! Every value type in c5 is an `i64` tag whose layout is:
//!
//! ```text
//!   Ty::Char (= 0)         band: [0, 1) for scalars, +2 per `*` level
//!   Ty::Int  (= 1)         band: [1, 100) -- shares the integer band
//!                          with `char`, even/odd alternation by `*`
//!   Ty::Float  (= 100)     band: [100, 200)
//!   Ty::Double (= 200)     band: [200, 300)
//!   Ty::Long   (= 300)     band: [300, 400)
//!   <struct N>  (= 1000+N*1000)  STRUCT_BASE..; +2 per `*` inside band
//! ```
//!
//! Each non-integer band is 100 wide, supporting up to 50 `*` levels
//! per base type before the encoding wraps. Inside a band, the
//! existing `+= Ty::Ptr` arithmetic still adds one pointer level, so
//! `int*` = 3, `int**` = 5, `long*` = 302, `float**` = 104, etc.
//!
//! Struct types share the same `i64` namespace but live above
//! `STRUCT_BASE` (1000) with a 1000-wide stride per struct id. Within
//! a struct band, pointer depth still uses `+= Ty::Ptr`, so `struct
//! Foo *` is `STRUCT_BASE + N*STRIDE + 2`. The wide stride leaves
//! plenty of room for deeply-nested pointer levels without colliding
//! with the next struct id.

use crate::c5::ir::LoadKind;
pub(super) use crate::c5::layout::round_up;
use crate::c5::simd::SveElem;
use crate::c5::token::{Tok, Token, Ty};
use crate::c5::types;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Base of the struct-tag namespace. Every primitive (including
/// the long band at 300) sits below this.
pub(crate) const STRUCT_BASE: i64 = 1000;
/// Per-struct stride. Struct id `N` occupies `[STRUCT_BASE +
/// N*STRIDE, STRUCT_BASE + (N+1)*STRIDE)`.
pub(crate) const STRUCT_STRIDE: i64 = 1000;

/// Width of each non-struct band (float, double, long). 50 pointer
/// levels per band given the +2-per-`*` step.
const FP_BAND_SIZE: i64 = 100;

/// High-bit flag set on a type tag to mark its underlying integer
/// as unsigned. Orthogonal to the band scheme: stripped before any
/// band-classifier helper consults it (`is_pointer_ty`,
/// `is_long_ty`, `pointee_size_no_struct`, `load_op_for`, ...) so
/// the bit is invisible everywhere except the few sites that
/// directly query signedness (relational compares, signed/unsigned
/// load fixups). Set by `parse_decl_base_type` when the
/// declaration spelled `unsigned`, by typedef expansion of a
/// `typedef u32 ...` shape, and by struct-field type tagging.
///
/// Bit chosen well above the band ranges: `STRUCT_BASE +
/// N*STRIDE` for any plausible N stays under 1<<30, and the
/// non-struct bands max out at 400.
pub(crate) const UNSIGNED_BIT: i64 = 1 << 30;

/// `true` if `ty`'s underlying integer is tagged unsigned.
pub(crate) fn is_unsigned_ty(ty: i64) -> bool {
    (ty & UNSIGNED_BIT) != 0
}

/// `ty` tagged unsigned.
pub(crate) fn unsigned_ty(ty: i64) -> i64 {
    ty | UNSIGNED_BIT
}

/// The `size_t` type tag: `unsigned long` on LP64 and ILP32,
/// `unsigned long long` on LLP64.
pub(crate) fn size_t_ty(target: crate::c5::Target) -> i64 {
    match target.is_windows() {
        true => unsigned_ty(Ty::LongLong as i64),
        false => unsigned_ty(Ty::Long as i64),
    }
}

/// `ty` without the unsigned marker; [`strip_unsigned`] drops the other
/// markers as well.
pub(crate) fn signed_ty(ty: i64) -> i64 {
    ty & !UNSIGNED_BIT
}

/// `ty` with its signedness forgotten: the unsigned and plain-`char`
/// markers dropped, so the three character types and an integer's two
/// signednesses compare equal.
pub(crate) fn sign_blind(ty: i64) -> i64 {
    ty & !(UNSIGNED_BIT | PLAIN_CHAR_BIT)
}

/// `ty` tagged with the signedness `of` carries.
pub(crate) fn with_signedness_of(ty: i64, of: i64) -> i64 {
    ty | (of & UNSIGNED_BIT)
}

/// High-bit flag marking a character type spelled plain `char`. C99
/// 6.2.5p15 makes it a type distinct from `signed char` and `unsigned
/// char` with the representation of one of them, so the tag keeps the
/// target's [`UNSIGNED_BIT`] for loads, stores and promotions and this
/// bit for identity: generic selection, compatibility and type names
/// see three types. Stripped by [`strip_unsigned`] like the other
/// markers. Sits above [`CONST_BIT`].
pub(crate) const PLAIN_CHAR_BIT: i64 = 1 << 61;

/// The tag of plain `char`, `signed` on a target whose plain char is.
pub(crate) fn plain_char_ty(signed: bool) -> i64 {
    let ty = Ty::Char as i64 | PLAIN_CHAR_BIT;
    if signed { ty } else { ty | UNSIGNED_BIT }
}

/// Whether `ty` is plain `char` ([`PLAIN_CHAR_BIT`]).
pub(crate) fn is_plain_char_ty(ty: i64) -> bool {
    ty & PLAIN_CHAR_BIT != 0
}

/// `ty` with the markers of `of` that tell types of one band apart: its
/// signedness, plain `char` and `void`.
pub(crate) fn with_identity_markers_of(ty: i64, of: i64) -> i64 {
    ty | (of & (UNSIGNED_BIT | VOID_BIT | PLAIN_CHAR_BIT))
}

/// High-bit flag marking an enumerated type (C99 6.7.2.2). The tag keeps
/// the band and bits of the integer type the enum's definition chose, which
/// loads, stores, promotions and conversions read, and carries the enum's
/// tag-registry id for identity: generic selection, compatibility and type
/// names tell two enumerated types apart, while each is compatible with
/// its integer type (6.7.2.2p4). The id takes the bits above the scalar
/// bands, which end below `1 << ENUM_ID_SHIFT`, and is meaningful only
/// under this flag, which no aggregate tag carries. Stripped by
/// [`strip_unsigned`] like the other markers.
pub(crate) const ENUM_BIT: i64 = 1 << 62;
const ENUM_ID_SHIFT: i64 = 10;
const ENUM_ID_BITS: i64 = 18;
const ENUM_ID_MASK: i64 = ((1 << ENUM_ID_BITS) - 1) << ENUM_ID_SHIFT;

/// The tag of the enumerated type with registry id `id` over the integer
/// type `underlying`. TODO: an id past the field keeps the integer type
/// alone.
pub(crate) fn enum_ty(underlying: i64, id: usize) -> i64 {
    let id = id as i64;
    if id >> ENUM_ID_BITS != 0 {
        return underlying;
    }
    without_enum(underlying) | ENUM_BIT | (id << ENUM_ID_SHIFT)
}

/// The registry id of the enumerated type `ty` is or is derived from.
pub(crate) fn enum_id_of(ty: i64) -> Option<usize> {
    (ty & ENUM_BIT != 0).then_some(((ty & ENUM_ID_MASK) >> ENUM_ID_SHIFT) as usize)
}

/// `ty` with its enumerated type replaced by the compatible integer type.
pub(crate) fn without_enum(ty: i64) -> i64 {
    if ty & ENUM_BIT != 0 {
        ty & !(ENUM_BIT | ENUM_ID_MASK)
    } else {
        ty
    }
}

/// C99 6.2.7p1 over two tags that may name enumerated types: equal, or
/// equal once the one enumerated type is replaced by its integer type
/// (6.7.2.2p4). Two enumerated types are compatible only with themselves.
pub(crate) fn enum_compatible(a: i64, b: i64) -> bool {
    a == b
        || (without_enum(a) == without_enum(b)
            && (enum_id_of(a).is_none() || enum_id_of(b).is_none()))
}

/// High-bit flag marking a type tag `volatile`-qualified at some level
/// (C99 6.7.3), the conservative reading code generation takes: every
/// access *through* such a tag is a volatile access, so the bit stays
/// when a dereference drops the qualified level (extra volatility only
/// inhibits optimization; 5.1.2.3p2 forbids eliding or coalescing an
/// access to a volatile object). Orthogonal to the band scheme like
/// [`UNSIGNED_BIT`] and stripped by [`strip_unsigned`]. The levels the
/// qualifier applies to are [`VOL_LVL_MASK`]'s; type identity reads them
/// and never this bit.
pub(crate) const VOLATILE_BIT: i64 = 1 << 29;

/// `true` if `ty` carries the volatile qualifier at any level.
pub(crate) fn is_volatile_ty(ty: i64) -> bool {
    (ty & VOLATILE_BIT) != 0
}

/// Whether `ty` carries a volatile marker: [`VOLATILE_BIT`] or a level's.
pub(crate) fn has_volatile_marker(ty: i64) -> bool {
    ty & VOLATILE_MASK != 0
}

/// `ty` without [`VOLATILE_BIT`], its levels' volatile markers kept.
pub(crate) fn without_volatile_bit(ty: i64) -> i64 {
    ty & !VOLATILE_BIT
}

/// `ty` without any volatile marker.
pub(crate) fn without_volatile(ty: i64) -> i64 {
    ty & !VOLATILE_MASK
}

/// The levels of `ty` a `volatile` qualifies, as [`VOL_LVL_MASK`] records
/// them.
pub(crate) fn volatile_levels(ty: i64) -> i64 {
    ty & VOL_LVL_MASK
}

/// The `const` and `volatile` `ty` records level by level.
pub(crate) fn level_qual_bits(ty: i64) -> i64 {
    ty & (CONST_LVL_MASK | VOL_LVL_MASK)
}

/// `ty` without [`level_qual_bits`].
pub(crate) fn without_level_qual_bits(ty: i64) -> i64 {
    ty & !(CONST_LVL_MASK | VOL_LVL_MASK)
}

/// The qualifiers an access through `ty` reads: its volatility and its
/// address space.
pub(crate) fn access_quals(ty: i64) -> i64 {
    ty & (VOLATILE_MASK | SEG_MASK)
}

/// The qualifiers of `ty`'s derivations ([`DERIVATION_QUAL_MASK`]).
pub(crate) fn derivation_quals(ty: i64) -> i64 {
    ty & DERIVATION_QUAL_MASK
}

/// `ty` without [`derivation_quals`].
pub(crate) fn without_derivation_quals(ty: i64) -> i64 {
    ty & !DERIVATION_QUAL_MASK
}

/// `ty` with the qualifier bits `quals` taken from another tag by one of
/// the extractors above.
pub(crate) fn with_quals(ty: i64, quals: i64) -> i64 {
    ty | quals
}

/// `ty` with [`VOLATILE_BIT`] where `of` has it.
pub(crate) fn with_volatile_bit_of(ty: i64, of: i64) -> i64 {
    ty | (of & VOLATILE_BIT)
}

/// The marker bits of `ty`: those [`strip_unsigned`] drops.
pub(crate) fn markers_of(ty: i64) -> i64 {
    ty ^ strip_unsigned(ty)
}

/// `true` if the object a declaration gives this tag is itself
/// volatile-qualified (`volatile T x`, `T *volatile p`), as opposed to
/// one that merely points at volatile data (`volatile T *p`). Governs
/// whether the object's own storage is a volatile lvalue; accesses
/// *through* the tag stay on [`is_volatile_ty`]. A level past the field
/// takes the conservative answer.
pub(crate) fn is_volatile_object_ty(ty: i64) -> bool {
    match volatile_level_bit(ptr_depth_of(ty)) {
        0 => is_volatile_ty(ty),
        bit => ty & bit != 0,
    }
}

/// Every volatile marker. Sites that move the qualifier onto a rebuilt
/// tag, or that must ignore volatility entirely, take them as a unit.
pub(crate) const VOLATILE_MASK: i64 = VOLATILE_BIT | VOL_LVL_MASK;

/// The bits qualifying a tag's derivations level by level -- `const`,
/// `volatile`, `_Atomic` and a named address space -- rather than naming
/// its type.
pub(crate) const DERIVATION_QUAL_MASK: i64 =
    VOLATILE_MASK | CONST_LVL_MASK | ATOMIC_LVL_MASK | SEG_MASK | SEG_LVL_MASK;

/// Add one pointer derivation level. The pointer object is unqualified
/// until a post-`*` qualifier says otherwise.
pub(crate) fn add_ptr_level(ty: i64) -> i64 {
    ty + Ty::Ptr as i64
}

/// `ty` with its outermost pointer level removed and every qualifier bit
/// kept, as the tag spells the level below; [`pointee_ty`] also drops the
/// removed level's qualifiers.
pub(crate) fn remove_ptr_level(ty: i64) -> i64 {
    ty - Ty::Ptr as i64
}

/// `ty` with every pointer level removed and every qualifier bit kept: the
/// type its derivations start from, as the tag spells it.
pub(crate) fn strip_ptr_levels(ty: i64) -> i64 {
    ty - ptr_depth_of(ty) * Ty::Ptr as i64
}

/// `ty` with `depth` pointer levels added.
pub(crate) fn add_ptr_levels(ty: i64, depth: i64) -> i64 {
    ty + depth * Ty::Ptr as i64
}

/// Size in bytes of a value of non-atomic type `ty` on `target`: 8 for a
/// pointer (4 for a 32-bit one), the ABI width of a scalar (`long` is 4
/// under LLP64, a `long double` the target's format), the laid-out size of
/// an aggregate in `structs`. `float` is IEEE 754 single precision.
pub(crate) fn value_size(ty: i64, structs: &[StructDef], target: crate::c5::Target) -> usize {
    if is_long_double_scalar(ty) {
        return target.long_double().size();
    }
    if is_pointer_ty(ty) {
        return if is_ptr32_ty(ty) {
            4
        } else {
            target.ptr_width_bytes()
        };
    }
    let ty = strip_unsigned(ty);
    if is_struct_ty(ty) {
        return structs.get(struct_id_of(ty)).map_or(0, |s| s.size);
    }
    match ty {
        t if t == Ty::Bool as i64 || t == Ty::Char as i64 => 1,
        t if t == Ty::Short as i64 => 2,
        t if t == Ty::Int as i64 || t == Ty::Float as i64 => 4,
        t if t == Ty::Long as i64 => target.long_width_bytes(),
        _ => 8,
    }
}

/// The pointer levels a type may have: a level is 2 in a tag's band of
/// 100, so a 50th would read as another type. C17 5.2.4.1 asks for 12.
pub(crate) const MAX_PTR_LEVELS: i64 = 49;

/// The largest object type, in bytes: what the lower half of a 48-bit
/// address space holds, the most an image of any target here can. C17
/// 5.2.4.1 asks for 65,535.
pub(crate) const MAX_OBJECT_BYTES: i64 = (1 << 47) - 1;

/// `ty` with derivation level `level` removed: the function level of a
/// function-type typedef's tag, which stands for the function as a pointer
/// one level above its return type, absorbed by the first `*` applied to
/// it. The qualifiers recorded for the levels above move down with them;
/// the return type's, below it, stay.
pub(crate) fn absorb_function_level(ty: i64, level: i64) -> i64 {
    let drop_level = |mask: i64, shift: i64| {
        let levels = (ty & mask) >> shift;
        let below = levels & ((1 << level) - 1);
        ((below | ((levels >> (level + 1)) << level)) << shift) & mask
    };
    let quals = drop_level(CONST_LVL_MASK, CONST_LVL_SHIFT)
        | drop_level(VOL_LVL_MASK, VOL_LVL_SHIFT)
        | drop_level(ATOMIC_LVL_MASK, ATOMIC_LVL_SHIFT);
    let level_masks = CONST_LVL_MASK | VOL_LVL_MASK | ATOMIC_LVL_MASK;
    let mut out = ((ty & !level_masks) - Ty::Ptr as i64) | quals;
    let seg_level = (ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT;
    if ty & SEG_MASK != 0 && seg_level > level && seg_level < PTR32_CONFLICT {
        out = (out & !SEG_LVL_MASK) | ((seg_level - 1) << SEG_LVL_SHIFT);
    }
    out
}

/// The pointee type (C99 6.5.3.2p4): one level down, without the removed
/// level's `const`, `volatile` and object address space, which qualified
/// the pointer. [`VOLATILE_BIT`] stays.
pub(crate) fn pointee_ty(ty: i64) -> i64 {
    let mut ty = strip_object_const(ty) & !volatile_level_bit(ptr_depth_of(ty));
    if segment_of_object_ty(ty).is_some() || is_ptr32_ty(ty) {
        ty &= !(SEG_MASK | SEG_LVL_MASK);
    }
    ty - Ty::Ptr as i64
}

/// Fold type-qualifier bits into a tag. A `const`, a `volatile` or an
/// `_Atomic` is recorded at the tag's current pointer depth in
/// [`CONST_LVL_MASK`], [`VOL_LVL_MASK`] (beside [`VOLATILE_BIT`]) or
/// [`ATOMIC_LVL_MASK`], past which [`ATOMIC_BIT`] stays. A segment
/// qualifier stamps the tag's current pointer depth into [`SEG_LVL_MASK`].
pub(crate) fn apply_qual_bits(ty: i64, bits: i64) -> i64 {
    let space = bits & SEG_MASK;
    let prior = ty & SEG_MASK;
    let mut ty = ty | (bits & !SEG_MASK);
    if bits & VOLATILE_BIT != 0 {
        ty |= volatile_level_bit(ptr_depth_of(ty));
    }
    if bits & CONST_BIT != 0 {
        ty = (ty & !CONST_BIT) | const_level_bit(ptr_depth_of(ty));
    }
    let atomic = atomic_level_bit(ptr_depth_of(ty));
    if bits & ATOMIC_BIT != 0 && atomic != 0 {
        ty = (ty & !ATOMIC_BIT) | atomic;
    }
    let depth = ptr_depth_of(ty);
    let level = match (space, prior) {
        (0, _) => return ty,
        // TODO: a named address space past the field's levels.
        _ if depth >= PTR32_CONFLICT => return ty,
        (PTR32_SPACE, 0) if depth == 0 => PTR32_MISPLACED,
        (PTR32_SPACE, 0) => depth - 1,
        (PTR32_SPACE, _) | (_, PTR32_SPACE) => PTR32_CONFLICT,
        (_, 0) => depth,
        // The first segment keyword of a tag stands.
        _ => return ty,
    };
    let space = if level == PTR32_CONFLICT {
        PTR32_SPACE
    } else {
        space
    };
    (ty & !(SEG_MASK | SEG_LVL_MASK)) | space | (level << SEG_LVL_SHIFT)
}

/// MSVC's `__ptr32`: the third address space of the [`SEG_MASK`] field,
/// recorded at the level of the type the 32-bit pointer points to. The
/// value widens by sign extension (`__sptr`), so a 64-bit register holds it
/// sign-extended, a load extends and a store truncates.
pub(crate) const PTR32_SPACE: i64 = SEG_GS_BIT | SEG_FS_BIT;

/// The levels [`apply_qual_bits`] records for a `__ptr32` beside a segment
/// qualifier and for one that follows no `*`, which [`ptr32_misplaced`]
/// reports.
const PTR32_CONFLICT: i64 = 0x1E;
const PTR32_MISPLACED: i64 = 0x1F;

/// Whether `ty` is a 32-bit (`__ptr32`) pointer.
pub(crate) fn is_ptr32_ty(ty: i64) -> bool {
    ty & SEG_MASK == PTR32_SPACE
        && is_pointer_ty(ty)
        && ((ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT) + 1 == ptr_depth_of(ty)
}

/// The error a `__ptr32` that cannot apply to `ty` gives, if one did not.
pub(crate) fn ptr32_misplaced(ty: i64) -> Option<&'static str> {
    if ty & SEG_MASK != PTR32_SPACE {
        return None;
    }
    match (ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT {
        PTR32_MISPLACED => Some("`__ptr32` qualifies a pointer, after its `*`"),
        PTR32_CONFLICT => Some("`__ptr32` with a named address space is not supported"),
        _ => None,
    }
}

/// High-bit flags marking a type tag qualified by an x86 named address
/// space (GNU C `__seg_gs` / `__seg_fs`). An access to an object so
/// qualified rides a segment-override prefix (`%gs:` / `%fs:`).
/// Orthogonal to the band scheme like [`UNSIGNED_BIT`] and stripped by
/// [`strip_unsigned`]. x86-only; the two spellings never both appear on
/// one tag.
///
/// [`SEG_LVL_MASK`] records the pointer depth at which the qualifier
/// applies, as an absolute level: `int __seg_gs g` stores level 0,
/// `int __seg_gs *p` still stores level 0 while the tag's own depth is
/// 1, and `int * __seg_gs p` stores level 1. Band arithmetic
/// (`ty +/- Ty::Ptr`) leaves the field untouched, so a dereference or
/// an address-of moves the tag's depth relative to the fixed level and
/// [`segment_of_object_ty`] answers per derivation with no per-site
/// bookkeeping: the qualifier governs an access exactly when the tag's
/// depth equals the recorded level.
pub(crate) const SEG_GS_BIT: i64 = 1 << 31;
pub(crate) const SEG_FS_BIT: i64 = 1 << 32;
pub(crate) const SEG_MASK: i64 = SEG_GS_BIT | SEG_FS_BIT;

/// Pointer level the segment qualifier applies at (5 bits: levels below
/// [`PTR32_CONFLICT`]). Zero, and meaningless, when no segment bit is set.
/// TODO: one level field per tag, so qualifying two derivations
/// (`int __seg_gs * __seg_gs p`) keeps only the outermost.
const SEG_LVL_SHIFT: i64 = 38;
const SEG_LVL_MASK: i64 = 0x1F << SEG_LVL_SHIFT;

/// The request bit for `_Atomic`, which [`apply_qual_bits`] moves into
/// [`ATOMIC_LVL_MASK`] as it does [`CONST_BIT`].
pub(crate) const ATOMIC_BIT: i64 = 1 << 33;

/// The derivation levels `_Atomic` qualifies (C11 6.7.3), as
/// [`CONST_LVL_MASK`] counts them; bits 34..37.
const ATOMIC_LVL_BITS: i64 = 4;
const ATOMIC_LVL_SHIFT: i64 = 34;
pub(crate) const ATOMIC_LVL_MASK: i64 = ((1 << ATOMIC_LVL_BITS) - 1) << ATOMIC_LVL_SHIFT;

fn atomic_level_bit(level: i64) -> i64 {
    if (0..ATOMIC_LVL_BITS).contains(&level) {
        1 << (ATOMIC_LVL_SHIFT + level)
    } else {
        0
    }
}

/// The object itself is `_Atomic` (`_Atomic(int *) p`, not `_Atomic int *p`).
pub(crate) fn is_atomic_object_ty(ty: i64) -> bool {
    ty & atomic_level_bit(ptr_depth_of(ty)) != 0
}

pub(crate) fn atomic_unrecorded(ty: i64) -> bool {
    ty & ATOMIC_BIT != 0
}

/// The non-atomic version C11 6.3.2.1p2 gives an atomic lvalue's value.
pub(crate) fn non_atomic_ty(ty: i64) -> i64 {
    ty & !atomic_level_bit(ptr_depth_of(ty))
}

/// The generic atomic library functions (the libatomic ABI): link name,
/// declaring slot, prototype.
pub(crate) const ATOMIC_LIBCALLS: &[(&str, &str, &str)] = &[
    (
        "__atomic_load",
        "__atomic_load.libcall",
        "void(size_t, void *, void *, int)",
    ),
    (
        "__atomic_store",
        "__atomic_store.libcall",
        "void(size_t, void *, void *, int)",
    ),
    (
        "__atomic_exchange",
        "__atomic_exchange.libcall",
        "void(size_t, void *, void *, void *, int)",
    ),
    (
        "__atomic_compare_exchange",
        "__atomic_compare_exchange.libcall",
        "_Bool(size_t, void *, void *, void *, int, int)",
    ),
];

/// The runtime routines a `long double` wider than binary64 computes
/// through: the libgcc name for binary128, the compiler-rt name for the x87
/// format, and the prototype. The walker finds each by its binary128 name
/// with `.libcall` appended, the slot no source name reaches.
const LD_ARITH: &str = "long double(long double, long double)";
const LD_COMPARE: &str = "int(long double, long double)";
pub(crate) const LONG_DOUBLE_LIBCALLS: &[(&str, &str, &str)] = &[
    ("__addtf3", "__addxf3", LD_ARITH),
    ("__subtf3", "__subxf3", LD_ARITH),
    ("__multf3", "__mulxf3", LD_ARITH),
    ("__divtf3", "__divxf3", LD_ARITH),
    ("__eqtf2", "__eqxf2", LD_COMPARE),
    ("__netf2", "__nexf2", LD_COMPARE),
    ("__lttf2", "__ltxf2", LD_COMPARE),
    ("__letf2", "__lexf2", LD_COMPARE),
    ("__gttf2", "__gtxf2", LD_COMPARE),
    ("__getf2", "__gexf2", LD_COMPARE),
    ("__unordtf2", "__unordxf2", LD_COMPARE),
    ("__extendsftf2", "__extendsfxf2", "long double(float)"),
    ("__extenddftf2", "__extenddfxf2", "long double(double)"),
    ("__trunctfsf2", "__truncxfsf2", "float(long double)"),
    ("__trunctfdf2", "__truncxfdf2", "double(long double)"),
    ("__floatditf", "__floatdixf", "long double(long long)"),
    (
        "__floatunditf",
        "__floatundixf",
        "long double(unsigned long long)",
    ),
    ("__fixtfdi", "__fixxfdi", "long long(long double)"),
    (
        "__fixunstfdi",
        "__fixunsxfdi",
        "unsigned long long(long double)",
    ),
    ("__floattitf", "__floattixf", "long double(__int128)"),
    (
        "__floatuntitf",
        "__floatuntixf",
        "long double(unsigned __int128)",
    ),
    ("__fixtfti", "__fixxfti", "__int128(long double)"),
    (
        "__fixunstfti",
        "__fixunsxfti",
        "unsigned __int128(long double)",
    ),
];

/// How an `_Atomic` object is reached: the instructions over this many
/// bytes, a spin on the lock word at this offset, or [`ATOMIC_LIBCALLS`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AtomicAccess {
    Inline(u8),
    LockWord(usize),
    Library,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct AtomicLayout {
    pub(crate) size: usize,
    pub(crate) align: usize,
    pub(crate) access: AtomicAccess,
}

/// An `_Atomic` object over a type of `size` bytes and alignment `align`
/// (C11 6.2.5p27), laid out as the target's system compiler does: MSVC, and
/// a freestanding unit, append a lock word as `struct { T v; int lock; }`;
/// clang rounds below 16 up to a power of two; gcc keeps the size.
pub(crate) fn atomic_layout(
    size: usize,
    align: usize,
    target: crate::c5::target::Target,
    freestanding: bool,
) -> AtomicLayout {
    let inline = |n: usize| AtomicLayout {
        size: n,
        align: align.max(n),
        access: AtomicAccess::Inline(n as u8),
    };
    match size {
        1 | 2 | 4 | 8 => inline(size),
        _ if freestanding || target.is_windows() || target.is_wasm() => {
            let lock = round_up(size, 4);
            let align = align.max(4);
            AtomicLayout {
                size: round_up(lock + 4, align),
                align,
                access: AtomicAccess::LockWord(lock),
            }
        }
        16 => inline(16),
        1..16 if target == crate::c5::target::Target::MacOSAarch64 => {
            inline(size.next_power_of_two())
        }
        _ => AtomicLayout {
            size,
            align,
            access: AtomicAccess::Library,
        },
    }
}

/// High-bit flag marking a type tag whose base type was spelled `void`.
/// `void` keeps `unsigned char`'s representation (1-byte `sizeof` under
/// the GNU extension, +1 `void *` arithmetic stride, U8 access width),
/// so the tag stays in the char band and this orthogonal bit carries
/// the distinct-incomplete-type identity C99 6.2.5p19 gives `void`.
/// Stripped by [`strip_unsigned`] like the other qualifier bits, so
/// band classifiers and codegen are unaffected; identity-sensitive
/// sites ([`is_void_ty`], [`is_void_ptr_ty`], the 6.5.15p6 conditional
/// rule, `_Generic` matching) test the bit.
pub(crate) const VOID_BIT: i64 = 1 << 28;

/// High-bit flag marking a type tag whose base type was spelled `long
/// double`: a `double`-band type whose storage follows the target
/// (`Target::long_double`, see doc/std-conformance.md). Stripped by
/// [`strip_unsigned`] like the other orthogonal markers, so band
/// classifiers see a `double`; the layout, the load and store kinds and
/// the identity-sensitive sites ([`is_long_double_ty`]) test the bit.
///
/// Sits above [`SEG_LVL_MASK`] (bits 38..42).
pub(crate) const LONG_DOUBLE_BIT: i64 = 1 << 43;

/// True when `ty`'s base type was spelled `long double`, at any
/// qualification or pointer depth.
/// `ty`, a `double` tag, made `long double`.
pub(crate) fn as_long_double(ty: i64) -> i64 {
    ty | LONG_DOUBLE_BIT
}

/// The `long double` type tag.
pub(crate) fn long_double_ty() -> i64 {
    as_long_double(Ty::Double as i64)
}

pub(crate) fn is_long_double_ty(ty: i64) -> bool {
    (ty & LONG_DOUBLE_BIT) != 0
}

/// True for a scalar `long double` -- not a pointer to one.
pub(crate) fn is_long_double_scalar(ty: i64) -> bool {
    is_long_double_ty(ty) && strip_unsigned(ty) == Ty::Double as i64
}

/// Bit fields marking the derivation levels a `const` and a `volatile`
/// qualify (C99 6.7.3), one bit per absolute level as [`SEG_LVL_MASK`]
/// counts them: `const T *` sets level 0, `T *const` level 1, and an
/// array's level 0 is its elements' (6.7.3p8). Band arithmetic leaves
/// the fields in place; [`pointee_ty`] drops the removed level's bits,
/// and [`is_const_object_ty`] / [`is_volatile_object_ty`] answer per
/// derivation. Bits 44..51 and 52..59, above [`LONG_DOUBLE_BIT`].
/// TODO: a qualifier past level 7 is not recorded.
const QUAL_LVL_BITS: i64 = 8;
const CONST_LVL_SHIFT: i64 = 44;
pub(crate) const CONST_LVL_MASK: i64 = ((1 << QUAL_LVL_BITS) - 1) << CONST_LVL_SHIFT;
const VOL_LVL_SHIFT: i64 = 52;
pub(crate) const VOL_LVL_MASK: i64 = ((1 << QUAL_LVL_BITS) - 1) << VOL_LVL_SHIFT;

/// The levels of [`CONST_LVL_MASK`] and [`VOL_LVL_MASK`] above the base:
/// the pointer derivations' own qualifiers, which a rebuilt
/// aggregate-backed tag carries over while the element's level lives in
/// the aggregate.
pub(crate) const QUAL_PTR_LVL_MASK: i64 = (CONST_LVL_MASK & !(1 << CONST_LVL_SHIFT))
    | (VOL_LVL_MASK & !(1 << VOL_LVL_SHIFT))
    | (ATOMIC_LVL_MASK & !(1 << ATOMIC_LVL_SHIFT));

/// The qualifiers of the pointer derivations `ty` adds over an array
/// element of `elem_depth` levels, numbered from level 1 as the
/// aggregate-backed pointer-to-array tag counts them; the element's own
/// levels stay in the aggregate. A named address space moves with the
/// pointer it qualifies: a segment on a pointer object above the
/// element, a `__ptr32` on the pointer to the array or above. One at
/// the element's own level rides in the element type.
pub(crate) fn ptr_quals_over_array(ty: i64, elem_depth: i64) -> i64 {
    let rebase = |mask: i64, shift: i64| ((((ty & mask) >> shift) >> elem_depth) << shift) & mask;
    let space = ty & SEG_MASK;
    let level = (ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT;
    let first = if space == PTR32_SPACE {
        elem_depth
    } else {
        elem_depth + 1
    };
    let segment = match level {
        _ if space == 0 => 0,
        // A misplaced or conflicting `__ptr32` keeps its marker for the report.
        PTR32_CONFLICT.. => ty & (SEG_MASK | SEG_LVL_MASK),
        _ if level < first => 0,
        _ => space | ((level - elem_depth) << SEG_LVL_SHIFT),
    };
    (ty & VOLATILE_BIT)
        | segment
        | (rebase(CONST_LVL_MASK, CONST_LVL_SHIFT)
            | rebase(VOL_LVL_MASK, VOL_LVL_SHIFT)
            | rebase(ATOMIC_LVL_MASK, ATOMIC_LVL_SHIFT))
            & QUAL_PTR_LVL_MASK
}

/// The request `Compiler::lex_qualifier_bits` returns for `const`:
/// [`apply_qual_bits`] records it at the tag's current depth in
/// [`CONST_LVL_MASK`] and clears it, so no stored tag carries it.
pub(crate) const CONST_BIT: i64 = 1 << 60;

/// `ty` without the `const`, `volatile` and `_Atomic` of derivation `level`.
pub(crate) fn unqualified_at_level(ty: i64, level: i64) -> i64 {
    ty & !(const_level_bit(level) | volatile_level_bit(level) | atomic_level_bit(level))
}

/// The [`CONST_LVL_MASK`] bit for `level`, 0 past the field.
fn const_level_bit(level: i64) -> i64 {
    if (0..QUAL_LVL_BITS).contains(&level) {
        1 << (CONST_LVL_SHIFT + level)
    } else {
        0
    }
}

/// Whether `ty` records `const`, `volatile` and `_Atomic` at derivation
/// `level`, 0 being the base type.
#[cfg(feature = "zig")]
pub(crate) fn level_qualifiers(ty: i64, level: i64) -> (bool, bool, bool) {
    let has = |bit: i64| ty & bit != 0;
    (
        has(const_level_bit(level)),
        has(volatile_level_bit(level)),
        has(atomic_level_bit(level)),
    )
}

/// The [`VOL_LVL_MASK`] bit for `level`, 0 past the field.
fn volatile_level_bit(level: i64) -> i64 {
    if (0..QUAL_LVL_BITS).contains(&level) {
        1 << (VOL_LVL_SHIFT + level)
    } else {
        0
    }
}

/// True if the object a declaration gives this tag is itself
/// const-qualified (`const T x`, `T *const p`), as opposed to one that
/// points at const data (`const T *p`).
pub(crate) fn is_const_object_ty(ty: i64) -> bool {
    ty & const_level_bit(ptr_depth_of(ty)) != 0
}

/// Add `const` qualification to the object itself (C23 6.7.1p6: a
/// `constexpr` object is implicitly `const`-qualified; for a pointer
/// type, the pointer itself is `const`-qualified, not the pointee).
pub(crate) fn add_object_const(ty: i64) -> i64 {
    ty | const_level_bit(ptr_depth_of(ty))
}

/// Drop the `const` and the `_Atomic` on the type itself, keeping a
/// pointee's: the conversion C11 6.3.2.1p2 applies to an lvalue's value,
/// 6.5.4p5 to a cast's and 6.7.6.3p15 to a parameter's type, as far as
/// the tag records it exactly. `volatile` stays for the accesses the
/// value reaches; [`unqualified_version_ty`] drops it as well.
pub(crate) fn strip_object_const(ty: i64) -> i64 {
    let depth = ptr_depth_of(ty);
    ty & !(const_level_bit(depth) | atomic_level_bit(depth))
}

/// The unqualified version of a type (C11 6.2.5p26) as C23 6.7.2.5
/// `typeof_unqual` names it: no `const`, `volatile` or `_Atomic` on the
/// type itself. The segment qualifier is kept. TODO: its lvalue
/// conversion.
pub(crate) fn unqualified_version_ty(ty: i64) -> i64 {
    let ty = strip_object_const(ty) & !volatile_level_bit(ptr_depth_of(ty));
    exact_volatile_ty(ty)
}

/// `ty` with no qualifier on itself or on what it points to: the form in
/// which C99 6.5.6p3 compares the operands of a pointer difference,
/// pointers to qualified or unqualified versions of compatible types.
pub(crate) fn unqualified_pointee_ty(ty: i64) -> i64 {
    let depth = ptr_depth_of(ty);
    let ty = unqualified_version_ty(ty);
    if depth == 0 {
        return ty;
    }
    exact_volatile_ty(ty & !(const_level_bit(depth - 1) | volatile_level_bit(depth - 1)))
}

/// `ty` without [`VOLATILE_BIT`] when no level it records is volatile,
/// as a dereference of a volatile pointer level leaves it: the type
/// itself, rather than the conservative reading of its accesses.
pub(crate) fn exact_volatile_ty(ty: i64) -> i64 {
    if ty & VOL_LVL_MASK == 0 && volatile_level_bit(ptr_depth_of(ty)) != 0 {
        ty & !VOLATILE_BIT
    } else {
        ty
    }
}

/// The `const` and `volatile` of `from`'s pointee placed at `to`'s
/// pointee level, with `from`'s [`VOLATILE_BIT`]: the qualification
/// C99 6.5.15p6 carries from either arm onto the result pointer type.
pub(crate) fn pointee_qual_bits(from: i64, to: i64) -> i64 {
    let (from_depth, to_depth) = (ptr_depth_of(from), ptr_depth_of(to));
    if from_depth == 0 || to_depth == 0 {
        return 0;
    }
    let mut bits = from & VOLATILE_BIT;
    if from & const_level_bit(from_depth - 1) != 0 {
        bits |= const_level_bit(to_depth - 1);
    }
    if from & volatile_level_bit(from_depth - 1) != 0 {
        bits |= volatile_level_bit(to_depth - 1);
    }
    bits
}

/// The `const` and `volatile` of the type `ty` points to, an array's being
/// its elements' (C99 6.7.3p8); `None` when `ty` is no pointer.
fn pointee_quals(ty: i64, structs: &[StructDef]) -> Option<(bool, bool)> {
    let depth = ptr_depth_of(ty);
    if depth == 0 {
        return None;
    }
    let array = (depth == 1 && is_struct_ty(ty))
        .then(|| structs.get(struct_id_of(ty)).filter(|s| s.is_array))
        .flatten();
    let (ty, level) = match array {
        Some(s) => (s.fields[0].ty, ptr_depth_of(s.fields[0].ty)),
        None => (ty, depth - 1),
    };
    Some((
        ty & const_level_bit(level) != 0,
        ty & volatile_level_bit(level) != 0,
    ))
}

/// Whether converting a pointer of type `from` to type `to` drops the
/// `const`, and the `volatile`, of the pointed-to type, which C99
/// 6.5.16.1p1 requires `to`'s pointee to keep.
pub(crate) fn discarded_pointee_quals(to: i64, from: i64, structs: &[StructDef]) -> (bool, bool) {
    match (pointee_quals(to, structs), pointee_quals(from, structs)) {
        (Some(t), Some(f)) => (f.0 && !t.0, f.1 && !t.1),
        _ => (false, false),
    }
}

/// A pointer tag as C99 6.5.16.1p1 compares it with another: without the
/// qualifiers of the pointer and of the type it points to, the latter being
/// [`discarded_pointee_quals`]' to check, and without [`VOLATILE_BIT`].
/// Each deeper level keeps its qualifiers, which a compatible type matches
/// exactly (6.7.3p9).
pub(crate) fn pointer_conversion_key(ty: i64) -> i64 {
    let depth = ptr_depth_of(ty);
    let outer = const_level_bit(depth)
        | volatile_level_bit(depth)
        | atomic_level_bit(depth)
        | const_level_bit(depth - 1)
        | volatile_level_bit(depth - 1);
    let ty = ty & !(outer | VOLATILE_BIT | CONST_BIT);
    // A 32-bit pointer converts to and from a 64-bit one (MSVC).
    if segment_of_object_ty(ty).is_some() || is_ptr32_ty(ty) {
        ty & !(SEG_MASK | SEG_LVL_MASK)
    } else {
        ty
    }
}

/// The x86 named address space a type tag carries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Segment {
    Gs,
    Fs,
}

/// The named address space qualifying `ty` at any derivation level,
/// or `None`.
pub(crate) fn segment_of_ty(ty: i64) -> Option<Segment> {
    match ty & SEG_MASK {
        SEG_GS_BIT => Some(Segment::Gs),
        SEG_FS_BIT => Some(Segment::Fs),
        _ => None,
    }
}

/// The named address space an access to an object of type `ty` rides,
/// or `None` when the tag is unqualified or the qualifier sits on a
/// pointee below the outermost derivation (`int __seg_gs *p`: `p`
/// itself is a generic-space object; `*p` is not).
pub(crate) fn segment_of_object_ty(ty: i64) -> Option<Segment> {
    let seg = segment_of_ty(ty)?;
    if (ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT == ptr_depth_of(ty) {
        Some(seg)
    } else {
        None
    }
}

/// DWARF `DW_AT_address_class` value and derivation level for an x86 named
/// address space (`__seg_fs` = 1, `__seg_gs` = 2, matching GCC's
/// `ADDR_SPACE_SEG_FS` / `ADDR_SPACE_SEG_GS`), or `None`.
pub(crate) fn dwarf_segment_address_space(ty: i64) -> Option<(u32, u8)> {
    let class = match segment_of_ty(ty)? {
        Segment::Fs => 1,
        Segment::Gs => 2,
    };
    let level = ((ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT) as u8;
    Some((class, level))
}

/// Drop the qualifiers an assignment does not carry. C99 6.3.2.1p2
/// gives the value of an lvalue the unqualified version of the
/// lvalue's type, and 6.5.16.1p1 constrains only the pointed-to
/// types, so a qualifier on the object itself never takes part in
/// compatibility. `const` and `volatile` go at every level; the
/// constraint on a pointee's qualification is the conversion's check
/// (`discarded-qualifiers`, `incompatible-pointer-types`). An
/// `_Atomic` and a named address space are dropped only when they
/// qualify the object, a pointee's being part of its type.
pub(crate) fn unqualified_object_ty(ty: i64) -> i64 {
    let ty = non_atomic_ty(ty) & !(VOLATILE_MASK | CONST_LVL_MASK);
    if segment_of_object_ty(ty).is_some() {
        ty & !(SEG_MASK | SEG_LVL_MASK)
    } else {
        ty
    }
}

/// The segment-qualifier bit pattern of `ty` when the qualifier
/// applies to the object itself, else 0. For re-application onto a
/// derived tag through [`apply_qual_bits`].
pub(crate) fn object_segment_bits(ty: i64) -> i64 {
    if segment_of_object_ty(ty).is_some() {
        ty & SEG_MASK
    } else {
        0
    }
}

/// What a tag's pointer derivations start from (C17 6.2.5p20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Derivation {
    /// The struct of this id.
    Struct(usize),
    /// The scalar whose band the tag is in: its base tag, `Ty::Char` or
    /// `Ty::Int` in the band the two share.
    Scalar(i64),
}

/// A tag's [`Derivation`] and its pointer depth, ignoring the marker
/// bits; `None` for a tag in no band, or between two pointer levels of a
/// struct's band.
pub(crate) fn derivation_of(ty: i64) -> Option<(Derivation, i64)> {
    let ptr = Ty::Ptr as i64;
    let bare = strip_unsigned(ty);
    if bare < 0 {
        return None;
    }
    if is_struct_ty(bare) {
        let at = (bare - STRUCT_BASE) % STRUCT_STRIDE;
        return (at % ptr == 0).then(|| (Derivation::Struct(struct_id_of(bare)), at / ptr));
    }
    if bare < FP_BAND_SIZE {
        let leaf = if bare % ptr == 0 { Ty::Char } else { Ty::Int };
        return Some((Derivation::Scalar(leaf as i64), bare / ptr));
    }
    let bands = [
        Ty::Float,
        Ty::Double,
        Ty::Long,
        Ty::Short,
        Ty::LongLong,
        Ty::Bool,
    ];
    let base = bands
        .into_iter()
        .map(|t| t as i64)
        .find(|&b| in_band(bare, b))?;
    Some((Derivation::Scalar(base), (bare - base) / ptr))
}

/// Pointer-derivation depth of a tag, across every band.
pub(crate) fn ptr_depth_of(ty: i64) -> i64 {
    let ty = strip_unsigned(ty);
    if is_struct_ty(ty) {
        struct_ptr_depth(ty)
    } else if is_floating_ty(ty) {
        fp_ptr_depth(ty)
    } else if is_long_long_ty(ty) {
        long_long_ptr_depth(ty)
    } else if is_long_ty(ty) {
        long_ptr_depth(ty)
    } else if is_short_ty(ty) {
        short_ptr_depth(ty)
    } else if is_bool_ty(ty) {
        bool_ptr_depth(ty)
    } else {
        ty / Ty::Ptr as i64
    }
}

/// Apply a C99 6.3.1.3 integer conversion to a constant value:
/// narrow to `bytes` width and re-interpret by the target's
/// signedness. `_Bool` maps any nonzero value to 1 (6.3.1.2). An
/// 8-byte target keeps the full `i64` (pointers and `long long`
/// included). Used by the constant-expression evaluator so a cast
/// like `(int)UINT_MAX` folds to `-1` at parse time rather than
/// retaining the un-narrowed operand.
pub(crate) fn narrow_const_int(bytes: usize, unsigned: bool, is_bool: bool, v: i128) -> i128 {
    if is_bool {
        return (v != 0) as i128;
    }
    if bytes >= 16 {
        return v;
    }
    let bits = (bytes * 8) as u32;
    let mask: i128 = ((1u128 << bits) - 1) as i128;
    let truncated = v & mask;
    if unsigned {
        truncated
    } else {
        let sign_bit: i128 = 1i128 << (bits - 1);
        (truncated ^ sign_bit).wrapping_sub(sign_bit)
    }
}

/// Drop the qualifier bits (`UNSIGNED_BIT`, `PLAIN_CHAR_BIT`,
/// `VOLATILE_BIT`, `VOID_BIT`, the segment, `const`, `volatile` and
/// `_Atomic` fields, the enumerated-type identity).
/// Use to recover the bare band-encoded type before
/// consulting a helper that classifies by band. Most of the helpers in
/// this module call this at their entry; outside callers only need it
/// when storing a type tag where a non-bit-flagged tag is expected
/// (e.g., switch-table comparisons against `Ty::Int as i64`).
pub(crate) fn strip_unsigned(ty: i64) -> i64 {
    without_enum(ty)
        & !(UNSIGNED_BIT
            | PLAIN_CHAR_BIT
            | VOLATILE_BIT
            | VOL_LVL_MASK
            | SEG_MASK
            | SEG_LVL_MASK
            | VOID_BIT
            | LONG_DOUBLE_BIT
            | CONST_LVL_MASK
            | CONST_BIT
            | ATOMIC_LVL_MASK
            | ATOMIC_BIT)
}

/// `ty`, declared through an enum tag before its definition and so built on
/// the tag's incomplete entry `id`, or on the `int` placeholder the PE
/// targets give it, over the integer type `underlying` the definition
/// chose: the enumerated type at the same derivations and qualifiers. A
/// type built on anything else is returned unchanged.
pub(crate) fn rebase_enum_placeholder(ty: i64, id: usize, underlying: i64) -> i64 {
    let placeholder = if is_struct_ty(ty) && struct_id_of(ty) == id {
        struct_ty_for(id)
    } else if !is_struct_ty(ty) && enum_id_of(ty) == Some(id) {
        Ty::Int as i64
    } else {
        return ty;
    };
    let (base, bare) = (without_enum(ty), strip_unsigned(ty));
    let rebased = (bare - placeholder + strip_unsigned(underlying))
        | (base ^ bare)
        | (underlying & UNSIGNED_BIT);
    enum_ty(rebased, id)
}

/// The scalar `void` type tag.
pub(crate) fn void_ty() -> i64 {
    Ty::Char as i64 | UNSIGNED_BIT | VOID_BIT
}

/// The `void *` type tag.
pub(crate) fn void_ptr_ty() -> i64 {
    void_ty() + Ty::Ptr as i64
}

/// A pointer to `const`-qualified `elem` (`const void *` for `void`).
pub(crate) fn pointer_to_const(elem: i64) -> i64 {
    (elem | const_level_bit(ptr_depth_of(elem))) + Ty::Ptr as i64
}

/// True for scalar `void`, at any qualification.
pub(crate) fn is_void_ty(ty: i64) -> bool {
    (ty & VOID_BIT) != 0 && strip_unsigned(ty) == Ty::Char as i64
}

/// True for a depth-1 `void *`, at any qualification. Exact: character
/// pointers carry no [`VOID_BIT`] and answer false.
pub(crate) fn is_void_ptr_ty(ty: i64) -> bool {
    (ty & VOID_BIT) != 0 && strip_unsigned(ty) == Ty::Char as i64 + Ty::Ptr as i64
}

/// Render the derivation suffix of a tag with `depth` pointer levels:
/// one `*` per level, with any named-address-space keyword written at
/// the derivation [`SEG_LVL_MASK`] records. Two tags that differ only
/// in that qualifier must not render alike.
/// The qualifier keywords `ty` records at derivation `level`, each
/// followed by a space.
fn level_quals(ty: i64, level: i64) -> &'static str {
    const SPELLED: [&str; 8] = [
        "",
        "const ",
        "volatile ",
        "const volatile ",
        "_Atomic ",
        "const _Atomic ",
        "volatile _Atomic ",
        "const volatile _Atomic ",
    ];
    let bit = |b: i64, n: usize| usize::from(ty & b != 0) << n;
    SPELLED[bit(const_level_bit(level), 0)
        | bit(volatile_level_bit(level), 1)
        | bit(atomic_level_bit(level), 2)]
}

/// `ty` spelled over the typedef `name` of type `base_ty`: its qualifiers
/// and the pointer levels `ty` adds to it kept. `None` when `ty` is not
/// `base_ty` with pointer levels added.
pub(crate) fn format_type_over(ty: i64, name: &str, base_ty: i64) -> Option<alloc::string::String> {
    let (depth, base_depth) = (ptr_depth_of(ty), ptr_depth_of(base_ty));
    let below = ty - (depth - base_depth) * Ty::Ptr as i64;
    if depth < base_depth || unqualified_object_ty(below) != unqualified_object_ty(base_ty) {
        return None;
    }
    let stars = qualified_stars(ty, (base_depth + 1) as usize..(depth + 1) as usize);
    Some(alloc::format!(
        "{}{name}{stars}",
        level_quals(ty, base_depth)
    ))
}

/// The `*` of each pointer level of `ty` in `levels`, each followed by the
/// `const` and `volatile` that qualify that level.
fn qualified_stars(ty: i64, levels: core::ops::Range<usize>) -> alloc::string::String {
    let mut s = alloc::string::String::new();
    for level in levels {
        if s.ends_with("const") || s.ends_with("volatile") || s.ends_with("_Atomic") {
            s.push(' ');
        }
        s.push('*');
        let quals = level_quals(ty, level as i64);
        if !quals.is_empty() {
            s.push(' ');
            s.push_str(quals.trim_end());
        }
    }
    s
}

/// The `*` run of a spelled type: a `const` and a `volatile` after each
/// level they qualify and the segment keyword at the level it applies to.
fn ptr_suffix(ty: i64, depth: usize) -> alloc::string::String {
    let stars = |levels: core::ops::Range<usize>| qualified_stars(ty, levels);
    if ty & SEG_MASK == PTR32_SPACE {
        let lvl = (((ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT) as usize + 1).min(depth);
        let (below, above) = (stars(1..lvl + 1), stars(lvl + 1..depth + 1));
        let sep = if above.is_empty() { "" } else { " " };
        return alloc::format!("{below} __ptr32{sep}{above}");
    }
    let Some(seg) = segment_of_ty(ty) else {
        return stars(1..depth + 1);
    };
    let kw = match seg {
        Segment::Gs => " __seg_gs",
        Segment::Fs => " __seg_fs",
    };
    let lvl = (((ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT) as usize).min(depth);
    let (below, above) = (stars(1..lvl + 1), stars(lvl + 1..depth + 1));
    if above.is_empty() {
        alloc::format!("{below}{kw}")
    } else {
        alloc::format!("{below}{kw} {above}")
    }
}

/// What the text of a type states: its C spelling, or its compatibility
/// class (C17 6.2.7p1, 6.7.6.3p15), which every type compatible with it
/// shares, declared in the same translation unit or another. A class holds
/// the untagged aggregates being expanded, so a cycle among them ends.
#[derive(Clone, Copy)]
pub(super) enum TypeText<'a> {
    Spelling,
    Class(&'a core::cell::RefCell<alloc::vec::Vec<usize>>),
}

/// The text of `ty`, a type that leads to no function.
pub(super) fn type_text(ty: i64, structs: &[StructDef], how: TypeText) -> alloc::string::String {
    match how {
        TypeText::Spelling => format_type(ty, structs),
        TypeText::Class(open) => type_class(ty, structs, open),
    }
}

/// The class of `ty`: its spelling, but an enumerated type is its integer
/// type (6.7.2.2p4), an array has no bound (6.7.6.2p6), and an untagged
/// structure or union, which no tag relates across translation units, is
/// its members' names, classes and bit-field widths in order, a union's in
/// any order (6.2.7p1). A tag names a tagged one, whose members may be
/// unknown where it is incomplete.
fn type_class(
    ty: i64,
    structs: &[StructDef],
    open: &core::cell::RefCell<alloc::vec::Vec<usize>>,
) -> alloc::string::String {
    let ty = without_enum(ty);
    let bare = strip_unsigned(ty);
    let Some(s) = (bare >= STRUCT_BASE)
        .then(|| structs.get(struct_id_of(bare)))
        .flatten()
    else {
        return format_type(ty, structs);
    };
    let (id, depth) = (struct_id_of(bare), struct_ptr_depth(bare) as usize);
    if s.is_array {
        let f = &s.fields[0];
        let elem = type_class(f.ty, structs, open);
        let dims = "[]".repeat(f.array_dims.len().max(1));
        return alloc::format!("{elem} ({}){dims}", ptr_suffix(ty, depth));
    }
    if !(s.is_anonymous || s.name.is_empty()) || s.is_enum || s.is_vector {
        return format_type(ty, structs);
    }
    let cycle = open.borrow().iter().position(|&o| o == id);
    let body = if let Some(k) = cycle {
        alloc::format!("^{k}")
    } else {
        open.borrow_mut().push(id);
        let mut members: alloc::vec::Vec<alloc::string::String> = s
            .fields
            .iter()
            .map(|f| {
                let ty = match f.fn_ptr_indirection {
                    0 => type_class(f.ty, structs, open),
                    d => fn_type_text_as(f.ty, &f.fn_type, d, structs, TypeText::Class(open)),
                };
                let dims = match f.array_dims.len() {
                    0 | 1 => usize::from(f.array_size != 0),
                    n => n,
                };
                alloc::format!("{}:{ty}{}:{}", f.name, "[]".repeat(dims), f.bit_width)
            })
            .chain(
                s.anon_bitfields
                    .iter()
                    .map(|b| alloc::format!("@{}:{}", b.before, b.width)),
            )
            .collect();
        open.borrow_mut().pop();
        if s.is_union {
            members.sort();
        }
        members.join(";")
    };
    let quals = level_quals(ty, 0);
    alloc::format!("{quals}{} {{{body}}}{}", s.keyword(), ptr_suffix(ty, depth))
}

/// Render a c5 type tag back into a C-like spelling: `int`, `char *`,
/// `unsigned long **`, `struct ShellText *`, etc. Used by the
/// redeclaration-mismatch warning so the user can see the prior and
/// current signatures rather than just "different parameter list".
/// `structs` is the compiler's struct registry -- when supplied, the
/// renderer looks up the struct's source name; the fallback
/// `struct@N` shows up only when the table isn't reachable
/// (e.g. unit tests that build types by hand).
pub(crate) fn format_type(ty: i64, structs: &[StructDef]) -> alloc::string::String {
    use alloc::format;
    let unsigned = (ty & UNSIGNED_BIT) != 0;
    let bare = strip_unsigned(ty);
    let base_const = level_quals(ty, 0);
    let prefix = format!("{base_const}{}", if unsigned { "unsigned " } else { "" });
    if (ty & VOID_BIT) != 0 && (0..100).contains(&bare) {
        return format!("{base_const}void{}", ptr_suffix(ty, (bare / 2) as usize));
    }
    if let Some(id) = enum_id_of(ty) {
        let name = structs
            .get(id)
            .map(|s| s.name.as_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("<anonymous>");
        let Ok(depth) = usize::try_from(ptr_depth_of(ty)) else {
            return format!("{prefix}ty@{bare}");
        };
        let kw = match structs.get(id) {
            Some(s) if s.spelled_name => "",
            _ => "enum ",
        };
        return format!("{base_const}{kw}{name}{}", ptr_suffix(ty, depth));
    }
    if bare >= STRUCT_BASE {
        let id = struct_id_of(bare);
        let depth = struct_ptr_depth(bare) as usize;
        // The aggregate that models a pointer-to-array pointee.
        if let Some(f) = structs.get(id).filter(|s| s.is_array).map(|s| &s.fields[0]) {
            let dims = if f.array_dims.len() >= 2 {
                f.array_dims.clone()
            } else {
                alloc::vec![f.array_size]
            };
            let dim = |&d: &i64| if d < 0 { "[]".into() } else { format!("[{d}]") };
            let dims: alloc::string::String = dims.iter().map(dim).collect();
            return format!(
                "{} ({}){dims}",
                format_type(f.ty, structs),
                ptr_suffix(ty, depth)
            );
        }
        // A GNU vector, spelled as its lane type and the attribute that
        // declares it; its interned name encodes the lane type's tag.
        if let Some(s) = structs.get(id).filter(|s| s.is_vector) {
            let lane = format_type(s.fields[0].ty, structs);
            return format!(
                "{base_const}{lane} __attribute__((vector_size({}))){}",
                s.size,
                ptr_suffix(ty, depth)
            );
        }
        let name = structs
            .get(id)
            .map(|s| s.name.as_str())
            .filter(|n| !n.is_empty())
            .map(alloc::string::ToString::to_string)
            .unwrap_or_else(|| format!("@{id}"));
        let kw = match structs.get(id) {
            // The 128-bit integer, laid out by the struct machinery.
            Some(s) if s.name == "__int128" || s.sve.is_some() || s.spelled_name => "",
            Some(s) => s.keyword(),
            None => "struct",
        };
        let sep = if kw.is_empty() { "" } else { " " };
        return format!("{prefix}{kw}{sep}{name}{}", ptr_suffix(ty, depth));
    }
    let (base, leaf) = if in_band(bare, Ty::Float as i64) {
        (Ty::Float as i64, "float")
    } else if in_band(bare, Ty::Double as i64) {
        let long = ty & LONG_DOUBLE_BIT != 0;
        (
            Ty::Double as i64,
            if long { "long double" } else { "double" },
        )
    } else if in_band(bare, Ty::Long as i64) {
        (Ty::Long as i64, "long")
    } else if in_band(bare, Ty::Short as i64) {
        (Ty::Short as i64, "short")
    } else if in_band(bare, Ty::LongLong as i64) {
        (Ty::LongLong as i64, "long long")
    } else if in_band(bare, Ty::Bool as i64) {
        (Ty::Bool as i64, "_Bool")
    } else if (0..100).contains(&bare) {
        // Integer family: char = 0, int = 1, then +2 per `*` level. Each
        // character type spells its own signedness.
        let depth = (bare / 2) as usize;
        let suffix = ptr_suffix(ty, depth);
        if bare % 2 != 0 {
            return format!("{prefix}int{suffix}");
        }
        let name = if ty & PLAIN_CHAR_BIT != 0 {
            "char"
        } else if unsigned {
            "unsigned char"
        } else {
            "signed char"
        };
        return format!("{base_const}{name}{suffix}");
    } else {
        return format!("{prefix}ty@{bare}");
    };
    let depth = ((bare - base) / 2) as usize;
    format!("{prefix}{leaf}{}", ptr_suffix(ty, depth))
}

/// Render a function signature: `<return> (<params>[, ...])`. Used by
/// the redeclaration-mismatch warning to print the prior and current
/// shapes side-by-side. `structs` plumbs through to `format_type` so
/// struct-typed parameters render as `struct Name *` instead of
/// `struct@N *`.
pub(super) fn format_signature(
    return_ty: i64,
    params: &[i64],
    is_variadic: bool,
    structs: &[StructDef],
) -> alloc::string::String {
    alloc::format!(
        "{} ({})",
        format_type(return_ty, structs),
        format_params(params, is_variadic, structs)
    )
}

/// Render function type `f` with `depth` pointer levels above it, whose
/// innermost return type is `ret`: `double (*)(double)`, `int (*)()` for
/// one with no prototype. The outermost levels carry the qualifiers `tag`
/// records for its top `depth` levels: `void (* const *)(void)`. A class
/// has an unqualified return (C17 6.7.6.3p5).
fn format_fn_type(
    ret: i64,
    f: &crate::c5::symbol::FnType,
    (tag, depth): (i64, i64),
    structs: &[StructDef],
    how: TypeText,
) -> alloc::string::String {
    let top = usize::try_from(ptr_depth_of(tag)).unwrap_or(0);
    let mut decl = alloc::string::String::new();
    let mut level = Some((f, depth));
    while let Some((f, depth)) = level {
        let params = if f.params.prototyped {
            format_fn_params(&f.params, structs, how)
        } else {
            alloc::string::String::new()
        };
        let depth = depth as usize;
        let mut stars = if decl.is_empty() && depth <= top {
            qualified_stars(tag, top + 1 - depth..top + 1)
        } else {
            "*".repeat(depth)
        };
        if f.block && stars.starts_with('*') {
            stars.replace_range(..1, "^");
        }
        let conv = match f.conv {
            crate::c5::target::CallConv::Target => "",
            crate::c5::target::CallConv::Ms => "__attribute__((ms_abi))",
            crate::c5::target::CallConv::SysV => "__attribute__((sysv_abi))",
            crate::c5::target::CallConv::Sve => "__attribute__((aarch64_sve_pcs))",
        };
        decl = match (depth == 0 && decl.is_empty(), conv.is_empty()) {
            (true, true) => alloc::format!("({params})"),
            (true, false) => alloc::format!("({params}) {conv}"),
            (false, true) => alloc::format!("({stars}{decl})({params})"),
            (false, false) => alloc::format!("({conv} {stars}{decl})({params})"),
        };
        level = f.ret.as_ref().map(|(r, d)| (&**r, *d));
    }
    let ret = match how {
        TypeText::Spelling => ret,
        TypeText::Class(_) => unqualified_version_ty(ret),
    };
    alloc::format!("{} {decl}", type_text(ret, structs, how))
}

/// The spelling of a value tagged `tag` that leads to `f`, `depth` levels
/// above it: the tag holds the return type plus a pointer level for each
/// pointer in the chain, one for a designator.
pub(super) fn fn_type_spelling(
    tag: i64,
    f: &crate::c5::symbol::FnType,
    depth: i64,
    structs: &[StructDef],
) -> alloc::string::String {
    fn_type_text_as(tag, f, depth, structs, TypeText::Spelling)
}

/// [`fn_type_spelling`], or the type's class.
pub(super) fn fn_type_text_as(
    tag: i64,
    f: &crate::c5::symbol::FnType,
    depth: i64,
    structs: &[StructDef],
    how: TypeText,
) -> alloc::string::String {
    let mut levels = depth.max(1);
    let mut next = f.ret.as_ref();
    while let Some((r, d)) = next {
        levels += d;
        next = r.ret.as_ref();
    }
    let levels = levels.min(ptr_depth_of(tag));
    let ret = (0..levels).fold(tag, |t, _| pointee_ty(t));
    format_fn_type(ret, f, (tag, depth), structs, how)
}

/// A function type's parameter list, each parameter that leads to a
/// function by its declarator; a class drops each parameter's own
/// qualifiers (C17 6.7.6.3p15).
fn format_fn_params(
    p: &crate::c5::symbol::FnParams,
    structs: &[StructDef],
    how: TypeText,
) -> alloc::string::String {
    let mut parts: alloc::vec::Vec<alloc::string::String> = p
        .types
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            let t = match how {
                TypeText::Spelling => t,
                TypeText::Class(_) => unqualified_version_ty(t),
            };
            match p.fn_type(i) {
                Some((f, depth)) => fn_type_text_as(t, f, depth, structs, how),
                None => type_text(t, structs, how),
            }
        })
        .collect();
    if p.variadic {
        parts.push("...".into());
    }
    if parts.is_empty() {
        "void".into()
    } else {
        parts.join(", ")
    }
}

/// A parameter list as a prototype spells it; an empty one is `void`.
fn format_params(
    params: &[i64],
    is_variadic: bool,
    structs: &[StructDef],
) -> alloc::string::String {
    let mut parts: alloc::vec::Vec<alloc::string::String> =
        params.iter().map(|&p| format_type(p, structs)).collect();
    if is_variadic {
        parts.push("...".into());
    }
    if parts.is_empty() {
        "void".into()
    } else {
        parts.join(", ")
    }
}

pub(crate) fn is_struct_ty(ty: i64) -> bool {
    let ty = strip_unsigned(ty);
    ty >= STRUCT_BASE
}

pub(crate) fn struct_id_of(ty: i64) -> usize {
    let ty = strip_unsigned(ty);
    ((ty - STRUCT_BASE) / STRUCT_STRIDE) as usize
}

pub(crate) fn struct_ptr_depth(ty: i64) -> i64 {
    let ty = strip_unsigned(ty);
    ((ty - STRUCT_BASE) % STRUCT_STRIDE) / Ty::Ptr as i64
}

/// True when `ty` names an aggregate *value* -- a struct, union, GNU C
/// vector or 128-bit integer object -- rather than a pointer to one. The
/// distinction decides whether a type is copied by extent or held in a
/// register, so it gates aggregate assignment, argument passing, member
/// access and the initializer traversal.
pub(crate) fn is_struct_value_ty(ty: i64) -> bool {
    is_struct_ty(ty) && struct_ptr_depth(ty) == 0
}

/// True when `ty` is a character type (C99 6.2.5p3: `char`, `signed
/// char`, `unsigned char`) rather than a pointer to one. The `-fstack-
/// protector` buffer-size rule applies to arrays of these only.
pub(crate) fn is_char_value_ty(ty: i64) -> bool {
    strip_unsigned(ty) == Ty::Char as i64
}

/// What an automatic object of type `ty` -- an array of `array_size`
/// elements when that is non-zero, `multi_dim` when the declaration had
/// more than one dimension -- contributes to the function's stack-protector
/// classification. `elem_size` gives the byte size of `ty`; the caller owns
/// the target-dependent sizing. An array whose element type is a character
/// type counts by its byte extent, an array of anything else counts as an
/// array, and an aggregate contributes whatever its members do. A
/// multidimensional array's element type is the inner array, not the
/// character type, so it counts as an array only.
pub(crate) fn ssp_classify(
    structs: &[StructDef],
    ty: i64,
    array_size: i64,
    multi_dim: bool,
    elem_size: &dyn Fn(i64) -> usize,
) -> crate::c5::ir::SspFacts {
    // A struct cannot contain itself by value, so the walk terminates; the
    // bound only keeps a malformed table from recursing without end.
    fn walk(
        structs: &[StructDef],
        ty: i64,
        array_size: i64,
        multi_dim: bool,
        elem_size: &dyn Fn(i64) -> usize,
        depth: u32,
        out: &mut crate::c5::ir::SspFacts,
    ) {
        if depth > 16 {
            return;
        }
        if array_size > 0 {
            out.has_array = true;
            if is_char_value_ty(ty) && !multi_dim {
                let bytes = (elem_size(ty) as i64).saturating_mul(array_size);
                out.char_array_bytes = out
                    .char_array_bytes
                    .max(bytes.clamp(0, u32::MAX as i64) as u32);
            }
        }
        if !is_struct_value_ty(ty) {
            return;
        }
        let Some(def) = structs.get(struct_id_of(ty)) else {
            return;
        };
        for f in &def.fields {
            walk(
                structs,
                f.ty,
                f.array_size,
                f.array_dims.len() > 1,
                elem_size,
                depth + 1,
                out,
            );
        }
    }
    let mut out = crate::c5::ir::SspFacts::default();
    walk(structs, ty, array_size, multi_dim, elem_size, 0, &mut out);
    out
}

/// The innermost element type and the bounds, outermost first, of the array
/// aggregate `id`: an aggregate whose element is another one (a
/// variable-length array of rows) contributes its bounds, as an array of
/// arrays is (C99 6.7.5.2p3). A negative bound is unspecified or variable.
pub(super) fn array_shape(structs: &[StructDef], mut id: usize) -> (i64, alloc::vec::Vec<i64>) {
    let mut dims = alloc::vec::Vec::new();
    loop {
        let f = &structs[id].fields[0];
        match f.array_dims.len() >= 2 {
            true => dims.extend(&f.array_dims),
            false => dims.push(f.array_size),
        }
        let inner = struct_id_of(f.ty);
        if !is_struct_value_ty(f.ty) || f.ty != struct_ty_for(inner) || !structs[inner].is_array {
            return (f.ty, dims);
        }
        id = inner;
    }
}

pub(crate) fn struct_ty_for(id: usize) -> i64 {
    STRUCT_BASE + (id as i64) * STRUCT_STRIDE
}

/// `true` when `ty` is a GNU C vector type: an aggregate *value* (not a
/// pointer to one) whose synthesized `StructDef` carries `is_vector`.
pub(crate) fn is_vector_ty(structs: &[StructDef], ty: i64) -> bool {
    if !is_struct_ty(ty) || struct_ptr_depth(ty) != 0 {
        return false;
    }
    let id = struct_id_of(ty);
    id < structs.len() && structs[id].is_vector
}

/// True when `ty` (unsigned bit stripped) lands in the 100-wide band
/// starting at `base`. Each non-integer scalar family (`_Bool`, float,
/// double, long, long long, short) reserves its own band; the +2-per-`*`
/// scheme places pointers inside it.
fn in_band(ty: i64, base: i64) -> bool {
    let ty = strip_unsigned(ty);
    (base..base + FP_BAND_SIZE).contains(&ty)
}

/// Pointer depth within the band starting at `base`: 0 for the scalar,
/// 1 for `*`, 2 for `**`, ...; 0 when `ty` is not in the band.
fn band_ptr_depth(ty: i64, base: i64) -> i64 {
    let ty = strip_unsigned(ty);
    if in_band(ty, base) {
        (ty - base) / Ty::Ptr as i64
    } else {
        0
    }
}

/// `ty` is a `_Bool` (or pointer to one). `_Bool` lives in its own
/// 100-wide band starting at `Ty::Bool` (600); the same +2-per-`*`
/// scheme as the integer family applies inside the band, so
/// `_Bool*` = 602, `_Bool**` = 604, etc.
pub(crate) fn is_bool_ty(ty: i64) -> bool {
    in_band(ty, Ty::Bool as i64)
}

/// Pointer depth within the bool band. Returns 0 for a scalar
/// `_Bool`, 1 for `_Bool*`, etc.
pub(super) fn bool_ptr_depth(ty: i64) -> i64 {
    band_ptr_depth(ty, Ty::Bool as i64)
}

pub(crate) fn is_float_ty(ty: i64) -> bool {
    in_band(ty, Ty::Float as i64)
}

pub(crate) fn is_double_ty(ty: i64) -> bool {
    in_band(ty, Ty::Double as i64)
}

/// `ty` is a `long` (or pointer to one). Long lives in its own
/// 100-wide band starting at `Ty::Long`; the same +2-per-`*`
/// scheme as the integer family applies inside the band, so
/// `long*` = 302, `long**` = 304, etc.
pub(crate) fn is_long_ty(ty: i64) -> bool {
    in_band(ty, Ty::Long as i64)
}

/// Pointer depth within the long band. Returns 0 for a scalar
/// `long`, 1 for `long*`, 2 for `long**`, etc.
pub(super) fn long_ptr_depth(ty: i64) -> i64 {
    band_ptr_depth(ty, Ty::Long as i64)
}

/// `ty` is a `long long` (or pointer to one). Long-long lives in
/// its own 100-wide band starting at `Ty::LongLong` (500); the
/// same +2-per-`*` scheme as the integer family applies inside
/// the band, so `long long*` = 502, `long long**` = 504, etc.
pub(crate) fn is_long_long_ty(ty: i64) -> bool {
    in_band(ty, Ty::LongLong as i64)
}

/// Pointer depth within the long-long band. Returns 0 for a
/// scalar `long long`, 1 for `long long*`, etc.
pub(super) fn long_long_ptr_depth(ty: i64) -> i64 {
    band_ptr_depth(ty, Ty::LongLong as i64)
}

/// C99 6.3.1.1 integer promotions: any operand whose rank is below
/// `int` (i.e. char or short, signed or unsigned) is converted to
/// `int` for the purpose of arithmetic. The signed-int range can
/// hold every value of the original type because c5's int is 4
/// bytes vs char's 1 / short's 2, so the result is always the
/// signed `Ty::Int` -- the "convert to unsigned int" branch of the
/// C99 rule never fires here. An enumerated type yields its compatible
/// integer type (C99 6.7.2.2p4) at every rank.
pub(super) fn integer_promote(ty: i64) -> i64 {
    let stripped = strip_unsigned(ty);
    // `_Bool` (6.3.1.1) and the sub-int integer types all have a
    // rank below `int` and every value they hold fits in a signed
    // `int`, so they promote to signed `int`.
    if stripped == Ty::Char as i64 || stripped == Ty::Short as i64 || stripped == Ty::Bool as i64 {
        Ty::Int as i64
    } else {
        without_enum(ty)
    }
}

/// The type the default argument promotions (C99 6.5.2.2p6) give a value
/// of type `ty`, where they change it: `int` for the types of rank below
/// it, `double` for `float`.
pub(super) fn argument_promotion(ty: i64) -> Option<i64> {
    let base = strip_unsigned(unqualified_object_ty(ty));
    if base == Ty::Float as i64 {
        return Some(Ty::Double as i64);
    }
    let promoted = integer_promote(base);
    (promoted != base).then_some(promoted)
}

/// C99 integer-conversion rank for the post-integer-promotion
/// types c5 supports. Higher number = higher rank; the actual
/// values are arbitrary, only ordering matters.
///   int        -> 1
///   long       -> 2
///   long long  -> 3
fn integer_rank(ty: i64) -> u8 {
    let stripped = strip_unsigned(ty);
    if is_long_long_ty(stripped) {
        3
    } else if is_long_ty(stripped) {
        2
    } else {
        // Already integer-promoted, so int / unsigned int.
        1
    }
}

/// True if a signed type of `signed_rank` can represent every value
/// of an unsigned type at `unsigned_rank` on `target`.
///
/// On LP64 (`long` is 8 bytes), signed long holds all uint values.
/// On LLP64 (`long` is 4 bytes), signed long is the same width as
/// unsigned int, so it can't represent uint's high half. Long long
/// (always 8 bytes) holds all uint values everywhere; it also holds
/// all unsigned long values on LLP64 but not on LP64 (where ulong
/// is also 8 bytes).
fn signed_holds_unsigned(signed_rank: u8, unsigned_rank: u8, target: crate::c5::Target) -> bool {
    if target.long_width_bytes() == 4 {
        // LLP64 / ILP32: int=4, long=4, long long=8.
        // signed long long (rank 3) holds unsigned int (rank 1) and
        //   unsigned long (rank 2).
        // signed long (rank 2) is same width as unsigned int (rank 1)
        //   -- cannot hold its high values.
        // signed int (rank 1) is same width as unsigned int (rank 1)
        //   -- already same rank, doesn't hit this path.
        signed_rank == 3 && unsigned_rank <= 2
    } else {
        // LP64: int=4, long=8, long long=8.
        // signed long (rank 2) holds unsigned int (rank 1).
        // signed long long (rank 3) holds unsigned int (rank 1).
        // signed long long (rank 3) does NOT hold unsigned long
        //   (rank 2) -- they're the same width.
        signed_rank >= 2 && unsigned_rank == 1
    }
}

/// C99 6.3.1.8 usual arithmetic conversions: pick the common type
/// for a binary integer operation. Used by relational compares to
/// decide between the signed (`BinOp::Lt/Gt/Le/Ge`) and unsigned
/// (`BinOp::Ult/Ugt/Ule/Uge`) variants, and by arithmetic to tag the
/// result type so subsequent shifts / compares route correctly.
///
/// Algorithm:
///   1. Apply integer promotions to both operands (char / short
///      -> int).
///   2. If both promoted operands have the same signedness, the
///      common type is the higher-rank one with the same
///      signedness.
///   3. If mixed signedness:
///      a. If the unsigned operand's rank >= the signed operand's,
///         the common type is unsigned at the unsigned rank.
///      b. Else if the signed type can hold every value of the
///         unsigned type (depends on the target's data model),
///         the common type is signed at the signed rank.
///      c. Otherwise the common type is unsigned at the signed
///         operand's rank.
///
/// The data-model-dependent step is rule (b): on LP64 a signed
/// long can hold all unsigned int values (long is wider); on LLP64
/// it can't (long and unsigned int are both 32-bit), so unsigned
/// wins. `Ty::LongLong` wins everywhere it appears.
pub(super) fn usual_arith_common_ty(a: i64, b: i64, target: crate::c5::Target) -> i64 {
    let a = integer_promote(a);
    let b = integer_promote(b);
    let a_unsigned = is_unsigned_ty(a);
    let b_unsigned = is_unsigned_ty(b);
    let a_rank = integer_rank(a);
    let b_rank = integer_rank(b);
    let max_rank = a_rank.max(b_rank);

    let (result_rank, result_unsigned) = if a_unsigned == b_unsigned {
        // Same signedness: higher rank wins, signedness preserved.
        (max_rank, a_unsigned)
    } else {
        // Mixed signedness. Identify the (rank, signedness) of
        // each operand class.
        let (u_rank, s_rank) = if a_unsigned {
            (a_rank, b_rank)
        } else {
            (b_rank, a_rank)
        };
        if u_rank >= s_rank {
            // Unsigned wins.
            (u_rank, true)
        } else if signed_holds_unsigned(s_rank, u_rank, target) {
            // Signed wins (signed type can hold all unsigned values).
            (s_rank, false)
        } else {
            // Signed has higher rank but can't hold the unsigned's
            // values: result is unsigned at the signed's rank.
            (s_rank, true)
        }
    };

    let base = match result_rank {
        3 => Ty::LongLong as i64,
        2 => Ty::Long as i64,
        _ => Ty::Int as i64,
    };
    if result_unsigned {
        base | UNSIGNED_BIT
    } else {
        base
    }
}

/// `ty` is a `short` (or pointer to one). Short lives in its own
/// 100-wide band starting at `Ty::Short` (400); the same +2-per-`*`
/// scheme as the integer family applies inside the band, so
/// `short*` = 402, `short**` = 404, etc.
pub(super) fn is_short_ty(ty: i64) -> bool {
    in_band(ty, Ty::Short as i64)
}

/// Pointer depth within the short band. Returns 0 for a scalar
/// `short`, 1 for `short*`, 2 for `short**`, etc.
pub(super) fn short_ptr_depth(ty: i64) -> i64 {
    band_ptr_depth(ty, Ty::Short as i64)
}

/// `ty` is a value of any floating-point type (or pointer to one).
pub(super) fn is_floating_ty(ty: i64) -> bool {
    is_float_ty(ty) || is_double_ty(ty)
}

/// `ty` is a *scalar* float/double -- not a pointer to one.
pub(super) fn is_floating_scalar(ty: i64) -> bool {
    let ty = strip_unsigned(ty);
    ty == Ty::Float as i64 || ty == Ty::Double as i64
}

/// True for a scalar integer type (`char` / `short` / `int` / `long` /
/// `long long` / `_Bool`, signed or unsigned) with no pointer level --
/// i.e. a value that folds to an `i64`. Excludes pointers, structs, and
/// floating types. Used to gate `const`-object value folding.
pub(crate) fn is_integer_scalar_ty(ty: i64) -> bool {
    !is_pointer_ty(ty) && !is_struct_ty(ty) && !is_floating_scalar(ty)
}

pub(super) fn fp_ptr_depth(ty: i64) -> i64 {
    let ty = strip_unsigned(ty);
    if is_float_ty(ty) {
        (ty - Ty::Float as i64) / Ty::Ptr as i64
    } else if is_double_ty(ty) {
        (ty - Ty::Double as i64) / Ty::Ptr as i64
    } else {
        0
    }
}

/// True if `ty` represents a pointer (any base type, any depth).
/// Used everywhere the integer-family `>= Ty::Ptr` test was the
/// quick proxy for "is a pointer"; the bands for floats, longs,
/// and structs have their own depth predicates that this helper
/// unifies.
pub(crate) fn is_pointer_ty(ty: i64) -> bool {
    let ty = strip_unsigned(ty);
    if is_struct_ty(ty) {
        struct_ptr_depth(ty) > 0
    } else if is_floating_ty(ty) {
        fp_ptr_depth(ty) > 0
    } else if is_long_long_ty(ty) {
        long_long_ptr_depth(ty) > 0
    } else if is_long_ty(ty) {
        long_ptr_depth(ty) > 0
    } else if is_short_ty(ty) {
        short_ptr_depth(ty) > 0
    } else if is_bool_ty(ty) {
        bool_ptr_depth(ty) > 0
    } else {
        ty >= Ty::Ptr as i64
    }
}

/// Element size in bytes of a pointee for the given pointer type
/// (without struct-table awareness).
///   * `char*` -> 1 byte
///   * one-level `int*` -> 4 bytes (`int` is 32-bit)
///   * one-level `long*` -> 8 bytes
///   * deeper pointers (`int**`, `long**`, etc.) -> 8 bytes
///     (because the pointee is itself a pointer)
///   * `float*` / `double*` -> 8 (c5 keeps FP at 8 bytes; the
///     IEEE 754 single-precision narrowing is future work)
/// Pointer-to-struct goes through [`Compiler::pointee_size`](crate::c5::compiler::Compiler::pointee_size)
/// instead so the scale picks up the struct's real size.
pub(super) fn pointee_size_no_struct(ty: i64, target: crate::c5::Target) -> i64 {
    if ptr_depth_of(ty) > 1 {
        return if is_ptr32_ty(pointee_ty(ty)) {
            4
        } else {
            target.ptr_width_bytes() as i64
        };
    }
    let ty = strip_unsigned(ty);
    if ty == Ty::Ptr as i64 {
        1
    } else if ty == (Ty::Int as i64) + (Ty::Ptr as i64) {
        // Bare `int*` -- pointee is a 4-byte int.
        4
    } else if ty == (Ty::Short as i64) + (Ty::Ptr as i64) {
        // Bare `short*` -- pointee is a 2-byte short.
        2
    } else if ty == (Ty::Bool as i64) + (Ty::Ptr as i64) {
        // Bare `_Bool*` -- pointee is a 1-byte `_Bool`.
        1
    } else if ty == (Ty::Float as i64) + (Ty::Ptr as i64) {
        // Bare `float*` -- pointee is a 4-byte single-precision
        // float; `(float *)p + 1` strides four bytes, and the
        // single-precision narrow-load `LoadKind::F32` reads the same
        // 4 bytes.
        4
    } else {
        8
    }
}

/// Result type for a binary operation with a floating operand: C99
/// 6.3.1.8p1 takes `long double` if either operand is one, else `double`
/// if either is, else `float`.
pub(super) fn fp_result_ty(lhs: i64, rhs: i64) -> i64 {
    if is_long_double_scalar(lhs) || is_long_double_scalar(rhs) {
        return Ty::Double as i64 | LONG_DOUBLE_BIT;
    }
    let lhs = strip_unsigned(lhs);
    let rhs = strip_unsigned(rhs);
    if lhs == Ty::Double as i64 || rhs == Ty::Double as i64 {
        Ty::Double as i64
    } else {
        Ty::Float as i64
    }
}

/// True for any token that may be freely consumed at a declaration
/// prefix as a no-op: type qualifiers (`const`/`volatile`/`restrict`),
/// integer-type modifiers (`signed`/`unsigned`/`short`/`long`/`_Bool`),
/// and function specifiers (`inline`/`register`/`auto`). The
/// `signed`, `unsigned`, and `long` modifiers carry semantic weight
/// (`signed` affects `char`'s signedness; `unsigned` flips the
/// type-tag bit that routes compares through unsigned ops; `long`
/// selects the 64-bit `Ty::Long` storage class), but at the
/// *modifier-loop* level they're still consumed by
/// `parse_decl_base_type` -- they drive flag bits rather than
/// producing a separate token stream.
pub(super) fn is_decl_modifier(tk: Tok) -> bool {
    tk == Token::TypeQual
        || tk == Token::IntMod
        || tk == Token::Signed
        || tk == Token::Unsigned
        || tk == Token::Long
        || tk == Token::Short
        || tk == Token::FuncSpec
        || tk == Token::Inline
        || tk == Token::ForceInline
        || tk == Token::Noreturn
        || tk == Token::Atomic
        || tk == Token::Attribute
}

/// True for any token that may start a c5 declaration -- a base-type
/// keyword, a struct prefix, a storage-class prefix, or any of the
/// no-op modifiers above. Used by the parser to decide whether the
/// next statement at block/file scope is a declaration or an
/// expression / control-flow statement.
pub(super) fn is_type_start_token(tk: Tok) -> bool {
    tk == Token::Int
        || tk == Token::Char
        || tk == Token::Void
        || tk == Token::Float
        || tk == Token::Double
        || tk == Token::Struct
        || tk == Token::Union
        || tk == Token::Enum
        || tk == Token::Extern
        || tk == Token::Static
        || tk == Token::Constexpr
        || tk == Token::Typeof
        || tk == Token::AutoType
        || is_decl_modifier(tk)
}

/// Pick the right load op for the given `ty`, factoring in the
/// target's data model (LP64 vs LLP64 picks for `long`).
///   * `Ty::Char` (scalar)   -> `LoadKind::U8` / `LoadKind::I8` (1-byte)
///   * `Ty::Short` (scalar)  -> `LoadKind::I16` / `LoadKind::U16` (2-byte)
///   * `Ty::Int` (scalar)    -> `LoadKind::I32`  / `LoadKind::U32` (4-byte)
///   * `Ty::Long` (scalar)   -> 4-byte on Windows / 8-byte on Unix
///   * `Ty::LongLong` (scalar) -> always 8-byte (`LoadKind::I64`)
///   * everything else       -> `LoadKind::I64`
///
/// Pointers (any base type) go through `LoadKind::I64` because every
/// pointer is 8 bytes regardless of its pointee width or target.
///
/// The signed / unsigned split for `char` / `short` / `int`
/// picks between the sign- and zero-extending load ops; the
/// matching store widths (1 / 2 / 4 / 8 bytes) don't care
/// about signedness.
/// Load-instruction kind for a scalar `ty`. Every arm is
/// consumer-independent except the `double` leaf, which differs by
/// backend: the parser's trailing-load classifier carries the f64 bit
/// pattern in a GPR (it passes `LoadKind::I64`), while the SSA backend
/// loads a `double` into an FP register (it passes `LoadKind::F64`).
pub(crate) fn load_kind(ty: i64, target: crate::c5::Target, double_kind: LoadKind) -> LoadKind {
    let unsigned = is_unsigned_ty(ty);
    let stripped = strip_unsigned(ty);
    if is_pointer_ty(ty) {
        // Pointers follow the target pointer width (4 bytes zero-extended on
        // ILP32, 8 bytes on LP64/LLP64), except `__ptr32`, which sign-extends.
        return if is_ptr32_ty(ty) {
            LoadKind::I32
        } else if target.ptr_width_bytes() == 4 {
            LoadKind::U32
        } else {
            LoadKind::I64
        };
    }
    if stripped == Ty::Bool as i64 {
        // `_Bool` is a 1-byte slot holding 0 or 1; always
        // zero-extends on load.
        LoadKind::U8
    } else if stripped == Ty::Char as i64 {
        if unsigned { LoadKind::U8 } else { LoadKind::I8 }
    } else if stripped == Ty::Short as i64 {
        if unsigned {
            LoadKind::U16
        } else {
            LoadKind::I16
        }
    } else if stripped == Ty::Int as i64 {
        if unsigned {
            LoadKind::U32
        } else {
            LoadKind::I32
        }
    } else if stripped == Ty::Float as i64 {
        // 4-byte single-precision load that widens to f64.
        LoadKind::F32
    } else if stripped == Ty::Double as i64 {
        double_kind
    } else if stripped == Ty::Long as i64 && target.long_width_bytes() == 4 {
        // LLP64 / ILP32: `long` is 32 bits, same load path as int.
        if unsigned {
            LoadKind::U32
        } else {
            LoadKind::I32
        }
    } else {
        LoadKind::I64
    }
}

pub(super) fn load_op_for(ty: i64, target: crate::c5::Target) -> LoadKind {
    // The parser carries a `double` as its 8-byte f64 bit pattern in a
    // GPR, so the double leaf is I64.
    load_kind(ty, target, LoadKind::I64)
}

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

#[cfg(test)]
mod ty_tag {
    #[test]
    fn a_tag_derives_from_its_band_or_its_struct() {
        let int = Ty::Int as i64;
        assert_eq!(
            derivation_of(add_ptr_level(add_ptr_level(int))),
            Some((Derivation::Scalar(int), 2))
        );
        let uchar_p = add_ptr_level(Ty::Char as i64 | UNSIGNED_BIT);
        assert_eq!(
            derivation_of(uchar_p),
            Some((Derivation::Scalar(Ty::Char as i64), 1))
        );
        let short_p = add_ptr_level(Ty::Short as i64);
        assert_eq!(
            derivation_of(short_p),
            Some((Derivation::Scalar(Ty::Short as i64), 1))
        );
        let s3 = struct_ty_for(3);
        assert_eq!(
            derivation_of(add_ptr_level(s3)),
            Some((Derivation::Struct(3), 1))
        );
        // Between two pointer levels of a struct's band, and in no band.
        assert_eq!(derivation_of(s3 + 1), None);
        assert_eq!(derivation_of(Ty::Bool as i64 + FP_BAND_SIZE), None);
    }

    use super::*;
    // The +2-per-level even-stride pointer encoding -- the shape the
    // AST->SSA walker and DWARF emitter open-coded before they shared
    // `is_pointer_ty`. The base band ([0, 100): char / int) admits any
    // offset >= Ty::Ptr; every other band reserves even offsets.
    fn pointer_by_even_stride(ty: i64) -> bool {
        let stripped = strip_unsigned(ty);
        let base = stripped - (stripped % 100);
        let off = stripped - base;
        if base == 0 {
            off >= Ty::Ptr as i64
        } else {
            off >= 2 && (off % 2) == 0
        }
    }

    // Every tag a declarator actually emits: the char/int base band,
    // and the float/double/long/short/longlong/bool/struct bands at the
    // +2-per-level even stride.
    fn producible_tags() -> alloc::vec::Vec<i64> {
        let mut tags = alloc::vec::Vec::new();
        for t in 0..100i64 {
            tags.push(t);
        }
        for band in [
            Ty::Float as i64,
            Ty::Double as i64,
            Ty::Long as i64,
            Ty::Short as i64,
            Ty::LongLong as i64,
            Ty::Bool as i64,
        ] {
            for d in 0..40i64 {
                tags.push(band + d * Ty::Ptr as i64);
            }
        }
        for id in 0..8i64 {
            let sb = STRUCT_BASE + id * STRUCT_STRIDE;
            for d in 0..40i64 {
                tags.push(sb + d * Ty::Ptr as i64);
            }
        }
        tags
    }

    #[test]
    fn void_identity_is_exact() {
        let uchar = Ty::Char as i64 | UNSIGNED_BIT;
        let ptr = Ty::Ptr as i64;
        assert!(is_void_ty(void_ty()));
        assert!(is_void_ty(void_ty() | VOLATILE_BIT));
        assert!(!is_void_ty(uchar));
        assert!(!is_void_ty(void_ty() + ptr));
        assert!(is_void_ptr_ty(void_ty() + ptr));
        assert!(is_void_ptr_ty((void_ty() + ptr) | VOLATILE_BIT));
        assert!(!is_void_ptr_ty(uchar + ptr));
        assert!(!is_void_ptr_ty(Ty::Char as i64 + ptr));
        assert!(!is_void_ptr_ty(void_ty() + 2 * ptr));
        // Representation: strips to unsigned char, so size / load /
        // arithmetic classifiers are unaffected.
        assert_eq!(strip_unsigned(void_ty()), Ty::Char as i64);
        assert!(is_unsigned_ty(void_ty()));
        assert_eq!(
            pointee_size_no_struct(
                strip_unsigned(void_ty() + ptr),
                crate::c5::target::Target::LinuxX64
            ),
            1
        );
    }

    /// The declarator's qualifier algebra: `apply_qual_bits` records a
    /// volatile at the derivation built so far, which `add_ptr_level`
    /// leaves below the new one.
    #[test]
    fn volatile_object_tracks_the_outermost_derivation() {
        let int = Ty::Int as i64;
        let vol = VOLATILE_BIT;
        // `volatile T x` -- the object is volatile.
        assert!(is_volatile_object_ty(apply_qual_bits(int, vol)));
        // `volatile T *p` -- the pointee is, `p` is not.
        let pointee_vol = add_ptr_level(apply_qual_bits(int, vol));
        assert!(is_volatile_ty(pointee_vol));
        assert!(!is_volatile_object_ty(pointee_vol));
        // `T *volatile p` -- the pointer object is.
        let obj_vol = apply_qual_bits(add_ptr_level(int), vol);
        assert!(is_volatile_object_ty(obj_vol));
        // `volatile T *volatile p` -- both.
        assert!(is_volatile_object_ty(apply_qual_bits(pointee_vol, vol)));
        // `volatile T **p` -- neither pointer level is qualified.
        assert!(!is_volatile_object_ty(add_ptr_level(pointee_vol)));
        // `volatile T *volatile *p` -- the inner pointer is, `p` is not.
        assert!(!is_volatile_object_ty(add_ptr_level(apply_qual_bits(
            pointee_vol,
            vol
        ))));
        assert_eq!(add_ptr_level(int), int + Ty::Ptr as i64);
        assert_eq!(strip_unsigned(pointee_vol), int + Ty::Ptr as i64);
        // Band classifiers see through every marker.
        assert!(is_pointer_ty(pointee_vol));
        assert!(is_pointer_ty(obj_vol));
        // The level is part of the tag: `T *volatile *` and `volatile T **`
        // differ from each other and from `T **`.
        let inner_vol = add_ptr_level(obj_vol);
        let base_vol = add_ptr_level(pointee_vol);
        let plain = int + 2 * Ty::Ptr as i64;
        assert!(inner_vol != base_vol && inner_vol != plain && base_vol != plain);
        assert_eq!(strip_unsigned(inner_vol), plain);
        // A dereference drops the removed level's qualifier from the type
        // and keeps the conservative marker for the access.
        let deref = pointee_ty(obj_vol);
        assert!(!is_volatile_object_ty(deref) && is_volatile_ty(deref));
        assert_eq!(exact_volatile_ty(deref), int);
        assert_eq!(pointee_ty(inner_vol), obj_vol);
        // Past the recorded levels, the object takes the conservative answer.
        let deep = apply_qual_bits(int + 8 * Ty::Ptr as i64, vol);
        assert!(is_volatile_object_ty(deep) && is_volatile_object_ty(deep + Ty::Ptr as i64));
    }

    /// The segment qualifier records the derivation level it applies
    /// at, so plain band arithmetic (dereference, address-of, decay)
    /// keeps [`segment_of_object_ty`] exact with no per-site updates.
    #[test]
    fn segment_object_tracks_the_qualified_derivation() {
        let int = Ty::Int as i64;
        let ptr = Ty::Ptr as i64;
        // `int __seg_gs g` -- the object is in the named space.
        let gs_int = apply_qual_bits(int, SEG_GS_BIT);
        assert_eq!(segment_of_object_ty(gs_int), Some(Segment::Gs));
        // `int __seg_gs *p` -- `p` is generic, `*p` is not; `&*p`
        // (plain `+ Ty::Ptr`) restores the pointer reading.
        let p = add_ptr_level(gs_int);
        assert_eq!(segment_of_object_ty(p), None);
        assert_eq!(segment_of_ty(p), Some(Segment::Gs));
        assert_eq!(segment_of_object_ty(p - ptr), Some(Segment::Gs));
        assert_eq!(segment_of_object_ty(p - ptr + ptr), None);
        // `int __seg_gs **pp` -- only the second dereference is
        // qualified.
        let pp = add_ptr_level(p);
        assert_eq!(segment_of_object_ty(pp), None);
        assert_eq!(segment_of_object_ty(pp - ptr), None);
        assert_eq!(segment_of_object_ty(pp - 2 * ptr), Some(Segment::Gs));
        // `int * __seg_fs q` -- the pointer object is qualified, its
        // pointee is not.
        let q = apply_qual_bits(add_ptr_level(int), SEG_FS_BIT);
        assert_eq!(segment_of_object_ty(q), Some(Segment::Fs));
        assert_eq!(segment_of_object_ty(q - ptr), None);
        // A struct-band tag records its own depth the same way.
        let gs_struct = apply_qual_bits(STRUCT_BASE, SEG_GS_BIT);
        assert_eq!(segment_of_object_ty(gs_struct), Some(Segment::Gs));
        assert_eq!(segment_of_object_ty(gs_struct + ptr), None);
        // Band classifiers see through the qualifier and its level.
        assert!(is_pointer_ty(p));
        assert_eq!(strip_unsigned(p), int + ptr);
    }

    /// The `const` field records the derivation each qualifier applies
    /// to, so band arithmetic keeps `is_const_object_ty` exact and
    /// `strip_object_const` drops only the outermost one.
    #[test]
    fn const_tracks_the_qualified_derivation() {
        let int = Ty::Int as i64;
        let ptr = Ty::Ptr as i64;
        // `const int x` -- the object is const.
        let cint = apply_qual_bits(int, CONST_BIT);
        assert!(is_const_object_ty(cint));
        assert_eq!(strip_object_const(cint), int);
        // `const int *p` -- `p` is unqualified, `*p` is const, and
        // `&*p` (plain `+ Ty::Ptr`) restores the pointer reading.
        let p = add_ptr_level(cint);
        assert!(!is_const_object_ty(p));
        assert!(is_const_object_ty(p - ptr));
        assert!(!is_const_object_ty(p - ptr + ptr));
        assert_eq!(strip_object_const(p), p);
        assert_ne!(p, int + ptr);
        // `int *const q` -- the pointer object is const, its pointee not.
        let q = apply_qual_bits(add_ptr_level(int), CONST_BIT);
        assert!(is_const_object_ty(q));
        assert!(!is_const_object_ty(q - ptr));
        assert_eq!(strip_object_const(q), int + ptr);
        // `const int *const r` -- both levels; the value keeps the
        // pointee's.
        let r = apply_qual_bits(p, CONST_BIT);
        assert_eq!(strip_object_const(r), p);
        assert_eq!(pointee_qual_bits(r, int + ptr), p - (int + ptr));
        assert_eq!(pointee_qual_bits(q, int + ptr), 0);
        assert_eq!(pointee_qual_bits(int, int + ptr), 0);
        // A struct-band tag records its own depth the same way.
        let cs = apply_qual_bits(STRUCT_BASE, CONST_BIT);
        assert!(is_const_object_ty(cs));
        assert!(!is_const_object_ty(cs + ptr));
        assert!(is_const_object_ty(cs + ptr - ptr));
        // Band classifiers and the assignment view see through the
        // field, the request bit never survives, and the other markers
        // are untouched.
        assert!(is_pointer_ty(p));
        assert_eq!(strip_unsigned(r), int + ptr);
        assert_eq!(unqualified_object_ty(r), int + ptr);
        assert_eq!(r & CONST_BIT, 0);
        assert!(is_unsigned_ty(apply_qual_bits(
            int | UNSIGNED_BIT,
            CONST_BIT
        )));
        assert!(is_void_ty(apply_qual_bits(void_ty(), CONST_BIT)));
        assert_eq!(QUAL_PTR_LVL_MASK & r, q & CONST_LVL_MASK);
        // `volatile` is not the object-level const strip's to drop; the
        // unqualified version drops it at the type's own level only.
        let pv = apply_qual_bits(add_ptr_level(int), VOLATILE_BIT);
        assert_eq!(strip_object_const(pv), pv);
        assert_eq!(unqualified_version_ty(pv), int + ptr);
        let vp = add_ptr_level(apply_qual_bits(int, VOLATILE_BIT));
        assert_eq!(unqualified_version_ty(vp), vp);
        assert_eq!(unqualified_version_ty(r), p);
        assert_eq!(unqualified_version_ty(cint), int);
    }

    #[test]
    fn a_spelling_terminates_for_every_tag() {
        // A function chain deeper than its `int *` tag spells from the
        // tag's base; a tag below every band spells as no type.
        let f = crate::c5::symbol::FnType::default();
        let s = fn_type_spelling(add_ptr_level(Ty::Int as i64), &f, 2, &[]);
        assert_eq!(s, "int (**)()");
        assert!(format_type(-1, &[]).contains("ty@"));
    }

    #[test]
    fn a_block_pointer_spells_its_caret() {
        let f = crate::c5::symbol::FnType {
            block: true,
            ..Default::default()
        };
        let s = fn_type_spelling(add_ptr_level(Ty::Int as i64), &f, 1, &[]);
        assert_eq!(s, "int (^)()");
    }

    #[test]
    fn format_type_spells_const_at_its_level() {
        let int = Ty::Int as i64;
        let cint = apply_qual_bits(int, CONST_BIT);
        assert_eq!(format_type(cint, &[]), "const int");
        assert_eq!(format_type(add_ptr_level(cint), &[]), "const int*");
        let q = apply_qual_bits(add_ptr_level(int), CONST_BIT);
        assert_eq!(format_type(q, &[]), "int* const");
        assert_eq!(format_type(add_ptr_level(q), &[]), "int* const *");
        assert_eq!(
            format_type(apply_qual_bits(add_ptr_level(cint), CONST_BIT), &[]),
            "const int* const"
        );
        assert_eq!(
            format_type(add_ptr_level(apply_qual_bits(void_ty(), CONST_BIT)), &[]),
            "const void*"
        );
        assert_eq!(
            format_type(apply_qual_bits(int | UNSIGNED_BIT, CONST_BIT), &[]),
            "const unsigned int"
        );
        assert_eq!(format_type(add_ptr_level(int), &[]), "int*");
        // `volatile` is spelled at its level as `const` is.
        let v = VOLATILE_BIT;
        let pv = apply_qual_bits(add_ptr_level(int), v);
        assert_eq!(format_type(add_ptr_level(pv), &[]), "int* volatile *");
        assert_eq!(
            format_type(apply_qual_bits(cint, v), &[]),
            "const volatile int"
        );
        assert_eq!(
            format_type(apply_qual_bits(q, v), &[]),
            "int* const volatile"
        );
    }

    #[test]
    fn is_pointer_ty_matches_producible_tags() {
        for &ty in &producible_tags() {
            for u in [0i64, UNSIGNED_BIT, UNSIGNED_BIT | VOID_BIT] {
                let t = ty | u;
                assert_eq!(
                    is_pointer_ty(t),
                    pointer_by_even_stride(t),
                    "is_pointer_ty disagrees on producible tag {t}"
                );
            }
        }
        // The even-stride approximation misreads a struct pointer whose
        // depth is a multiple of STRUCT_STRIDE / Ty::Ptr (50): the offset
        // wraps to 0 mod 100. is_pointer_ty decodes the struct band
        // directly and is correct. No declarator emits 50 levels, so the
        // difference is unreachable, but it pins the canonical answer.
        let deep = STRUCT_BASE + 50 * Ty::Ptr as i64;
        assert!(is_pointer_ty(deep));
        assert!(!pointer_by_even_stride(deep));
    }

    #[test]
    fn an_untagged_aggregate_is_its_members_whatever_its_ordinal() {
        use crate::c5::types::{StructDef, StructField};
        let int = Ty::Int as i64;
        let untagged = |id: usize, member: &str, ty: i64| {
            let mut s =
                StructDef::incomplete_tag(&alloc::format!("__anon_struct_{id}"), false, false);
            (s.is_anonymous, s.is_complete) = (true, true);
            s.fields = alloc::vec![StructField::plain(member.into(), 0, ty)];
            s
        };
        let next = add_ptr_level(struct_ty_for(3));
        let structs = [
            untagged(0, "a", int),
            untagged(1, "a", int),
            untagged(2, "b", int),
            untagged(3, "next", next),
        ];
        let open = core::cell::RefCell::new(alloc::vec::Vec::new());
        let class = |id| {
            type_text(
                add_ptr_level(struct_ty_for(id)),
                &structs,
                TypeText::Class(&open),
            )
        };
        assert_eq!(class(0), class(1));
        assert_ne!(class(0), class(2));
        assert_eq!(class(3), "struct {next:struct {^0}*:0}*");
        assert_eq!(format_type(next, &structs), "struct __anon_struct_3*");
    }
}
