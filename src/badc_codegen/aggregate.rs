//! Aggregate argument and result layouts for the target calling convention.

use super::abi_classify::{
    FlatField, HomogeneousAggregate, ScalarKind, is_abi_vector_width, sysv_array_eightbytes,
};
use super::ir::{AggDesc, AggKind};
use super::target::Target;
use super::types::{
    StructDef, Ty, is_long_double_scalar, is_pointer_ty, is_struct_ty, is_struct_value_ty,
    strip_unsigned, struct_id_of, struct_ptr_depth,
};
use alloc::vec::Vec;

/// Byte width of a non-struct scalar / pointer `ty`, used when
/// flattening an aggregate's array fields into per-element leaves.
/// The `long` width follows the target data model (LP64 vs LLP64).
fn flat_scalar_size(ty: i64, target: Target) -> u32 {
    if is_pointer_ty(ty) {
        return if crate::badc_codegen::types::is_ptr32_ty(ty) {
            4
        } else {
            target.ptr_width_bytes() as u32
        };
    }
    if is_long_double_scalar(ty) {
        return target.long_double().size() as u32;
    }
    let bare = strip_unsigned(ty);
    if bare == Ty::Bool as i64 || bare == Ty::Char as i64 {
        1
    } else if bare == Ty::Short as i64 {
        2
    } else if bare == Ty::Int as i64 || bare == Ty::Float as i64 {
        4
    } else if bare == Ty::Long as i64 {
        target.long_width_bytes() as u32
    } else {
        8
    }
}

/// Flatten an aggregate's leaf scalar fields into `out` as
/// `(offset, size, kind)` triples relative to `base_off`, recursing
/// through nested struct / union values and expanding array fields to
/// one entry per element. Union members overlap at the same offsets,
/// which is what the host-ABI classifier needs (an eightbyte covering
/// any integer member is INTEGER). Bitfields and pointers flatten to
/// `Int`; scalar `float` / `double` to `F32` / `F64`. Free function so
/// the AST walker (which holds only `&[StructDef]`, not a `Compiler`)
/// can build the `AggDesc` the host-ABI classifier consumes.
pub(crate) fn flatten_struct_fields(
    structs: &[StructDef],
    target: Target,
    struct_id: usize,
    base_off: u32,
    out: &mut Vec<FlatField>,
) {
    flatten_leaves(structs, target, struct_id, base_off, true, out);
}

/// [`flatten_struct_fields`] for aggregate `struct_id` at `base_off`, where
/// `checked` says whether the leaves' alignment binds: past an array's
/// first element it does not, as the classification takes the first alone.
/// An anonymous member is an aggregate field of its own, so its union rules
/// hold.
fn flatten_leaves(
    structs: &[StructDef],
    target: Target,
    struct_id: usize,
    base_off: u32,
    checked: bool,
    out: &mut Vec<FlatField>,
) {
    let sd = &structs[struct_id];
    let bound = |align: u32| if checked { align } else { 1 };
    let single_fp_vector = sd.is_vector
        && matches!(sd.fields.as_slice(),
            [f] if f.array_size == 1 && scalar_kind(f.ty, target).is_fp_scalar());
    // A GNU C vector at a width the calling conventions name is one ABI
    // object, not its lanes, so the traversal stops here.
    if sd.is_vector && is_abi_vector_width(sd.size as u32, target) {
        out.push(FlatField {
            offset: base_off,
            size: sd.size as u32,
            kind: ScalarKind::Vector,
            align: bound((sd.size as u32).clamp(1, 16)),
            no_class: single_fp_vector,
        });
        return;
    }
    let mut members = sd.anon_members.iter().peekable();
    let mut next = 0;
    while next < sd.fields.len() || members.peek().is_some() {
        if let Some(m) = members.next_if(|m| m.first as usize <= next) {
            let off = base_off + m.offset as u32;
            flatten_leaves(structs, target, m.inner, off, checked, out);
            next = next.max((m.first + m.count) as usize);
            continue;
        }
        let f = &sd.fields[next];
        next += 1;
        let elem_ty = f.ty;
        let is_struct_value = is_struct_value_ty(elem_ty);
        // A bit-field occupies the bytes its bits span from its unit;
        // placed contiguously under `#pragma pack`, they can run past
        // the base type's width.
        let (elem_off, elem_size) = if f.bit_width > 0 {
            let first = f.bit_offset / 8;
            let last = (f.bit_offset + f.bit_width).div_ceil(8);
            (f.offset as u32 + first, last - first)
        } else if is_struct_value {
            (f.offset as u32, structs[struct_id_of(elem_ty)].size as u32)
        } else {
            (f.offset as u32, flat_scalar_size(elem_ty, target))
        };
        let align = match (f.bit_width, sd.is_union) {
            (0, _) => elem_size.clamp(1, 16),
            (w, true) => int_mode_bytes(w),
            (w, false) => bit_field_mode_bytes(w, 8 * f.offset as u32 + f.bit_offset, f.packed),
        };
        let count = if f.array_size > 0 {
            f.array_size as u32
        } else {
            1
        };
        let (first, mut rest) = (out.len(), out.len());
        for i in 0..count {
            let off = base_off + elem_off + i * elem_size;
            let checked = checked && i == 0;
            if is_struct_value {
                flatten_leaves(structs, target, struct_id_of(elem_ty), off, checked, out);
            } else {
                out.push(FlatField {
                    offset: off,
                    size: elem_size,
                    kind: scalar_kind(elem_ty, target),
                    align: if checked { align } else { 1 },
                    no_class: single_fp_vector,
                });
            }
            if i == 0 {
                rest = out.len();
            }
        }
        if count > 1 && matches!(target, Target::ElfX64(_)) {
            let (start, len) = (base_off + elem_off, count * elem_size);
            sysv_array_eightbytes(out, (first, rest), start, len, elem_size);
        }
    }
    push_unnamed_bit_fields(sd, base_off, bound, out);
}

/// The unnamed bit-fields of `sd` at `base`, INTEGER leaves as gcc's System
/// V classification counts them: in a structure the bytes a non-zero width
/// spans, bound as [`bit_field_mode_bytes`] says, in a union its leading
/// bytes, where a zero width still covers the first and the narrowest
/// integer mode holding the width binds the union's offset.
fn push_unnamed_bit_fields(
    sd: &StructDef,
    base: u32,
    bound: impl Fn(u32) -> u32,
    out: &mut Vec<FlatField>,
) {
    for b in &sd.anon_bitfields {
        let (first, end, align) = if sd.is_union {
            let end = b.width.div_ceil(8).max(1).min(sd.size as u32);
            (0, end, int_mode_bytes(b.width))
        } else if b.width > 0 {
            let align = bit_field_mode_bytes(b.width, b.bit_start, b.packed);
            (b.bit_start / 8, (b.bit_start + b.width).div_ceil(8), align)
        } else {
            continue;
        };
        if end > first {
            out.push(FlatField {
                offset: base + first,
                size: end - first,
                kind: ScalarKind::Int,
                align: bound(align),
                no_class: false,
            });
        }
    }
}

/// The boundary a structure's bit-field of `width` bits at bit `pos` of its
/// structure binds: gcc lays it out as an integer of its width, which the
/// System V misalignment rule then holds to that width wherever the
/// structure is placed, when the width is an integer mode's, the field
/// starts on a multiple of it and, past one byte, is not packed. Any other
/// bit-field binds nothing.
fn bit_field_mode_bytes(width: u32, pos: u32, packed: bool) -> u32 {
    let mode = matches!(width, 8 | 16 | 32 | 64 | 128) && pos.is_multiple_of(width);
    if mode && (width == 8 || !packed) {
        width / 8
    } else {
        1
    }
}

/// The bytes of the narrowest integer mode holding `width` bits, the type
/// a union's bit-field takes in the classification: one for a zero width.
fn int_mode_bytes(width: u32) -> u32 {
    width.max(1).div_ceil(8).next_power_of_two()
}

/// The leaf kind of a non-aggregate member of type `ty`.
fn scalar_kind(ty: i64, target: Target) -> ScalarKind {
    let bare = strip_unsigned(ty);
    if is_pointer_ty(ty) {
        ScalarKind::Int
    } else if is_long_double_scalar(ty) {
        match target.long_double() {
            crate::badc_codegen::target::LongDoubleKind::F64 => ScalarKind::F64,
            crate::badc_codegen::target::LongDoubleKind::X87 => ScalarKind::F80,
            crate::badc_codegen::target::LongDoubleKind::Binary128 => ScalarKind::F128,
        }
    } else if bare == Ty::Float as i64 {
        ScalarKind::F32
    } else if bare == Ty::Double as i64 {
        ScalarKind::F64
    } else {
        ScalarKind::Int
    }
}

/// The AAPCS64 homogeneous aggregate (5.9.5) the struct type `ty` forms on
/// `target`, decided from the members: a struct has the sum of its
/// members' elements, a union the most any member has, an array its
/// element's times its length, and no padding. On macOS an `_Atomic`
/// aggregate or member is none, the platform ABI's classification; elsewhere
/// `_Atomic` is a qualifier the classification looks through.
pub fn homogeneous_aggregate(
    structs: &[StructDef],
    target: Target,
    ty: i64,
) -> Option<HomogeneousAggregate> {
    if !target.is_aarch64() || atomic_opaque(target, ty) {
        return None;
    }
    let (base, count) = homogeneous_elements(structs, target, struct_id_of(ty))?;
    let (kind, width) = base?;
    HomogeneousAggregate::new(kind, width, count)
}

/// Whether `ty` is an `_Atomic` type the macOS AArch64 classification takes
/// as no homogeneous base.
fn atomic_opaque(target: Target, ty: i64) -> bool {
    target == Target::MacOSAarch64 && crate::badc_codegen::types::is_atomic_base_ty(ty)
}

/// The base type as its leaf kind and width, `None` before the first
/// element, and the element count.
fn homogeneous_elements(
    structs: &[StructDef],
    target: Target,
    id: usize,
) -> Option<(Option<(ScalarKind, u32)>, u32)> {
    let sd = &structs[id];
    if sd.is_vector {
        let width = sd.size as u32;
        return HomogeneousAggregate::is_base(ScalarKind::Vector, width)
            .then_some((Some((ScalarKind::Vector, width)), 1));
    }
    if sd.anon_bitfields.iter().any(|b| b.width > 0) {
        return None;
    }
    // An empty record adds no element whatever size it has (MSVC's is 4).
    if sd.fields.is_empty() && sd.anon_members.is_empty() {
        return Some((None, 0));
    }
    let (mut base, mut count) = (None, 0u32);
    let mut add = |kind: Option<(ScalarKind, u32)>, n: u32| {
        if kind.is_some() && base.is_some() && kind != base {
            return None;
        }
        base = base.or(kind);
        count = if sd.is_union {
            count.max(n)
        } else {
            count.saturating_add(n)
        };
        Some(())
    };
    // An anonymous member counts as one member, not as its promoted fields.
    for m in &sd.anon_members {
        let (kind, n) = homogeneous_elements(structs, target, m.inner)?;
        add(kind, n)?;
    }
    for (i, f) in sd.fields.iter().enumerate() {
        let i = i as u32;
        if sd
            .anon_members
            .iter()
            .any(|m| (m.first..m.first + m.count).contains(&i))
        {
            continue;
        }
        if f.bit_width > 0 || f.array_size < 0 || atomic_opaque(target, f.ty) {
            return None;
        }
        let (kind, n) = if is_struct_value_ty(f.ty) {
            homogeneous_elements(structs, target, struct_id_of(f.ty))?
        } else {
            let base = (scalar_kind(f.ty, target), flat_scalar_size(f.ty, target));
            if !HomogeneousAggregate::is_base(base.0, base.1) {
                return None;
            }
            (Some(base), 1)
        };
        let len = u32::try_from(f.array_size.max(1)).unwrap_or(u32::MAX);
        add(kind, n.saturating_mul(len))?;
    }
    let width = base.map_or(0, |(_, w)| w);
    (sd.size as u64 == u64::from(count) * u64::from(width)).then_some((base, count))
}

/// How a `long double` crosses a call.
pub enum LongDoubleAbi {
    /// As the `double` it is.
    Double,
    /// As a 16-byte object in the storage format: System V AMD64 classifies
    /// it X87 + X87UP, memory as an argument and `st(0)` as a return value
    /// (3.2.3); AAPCS64 gives it a whole vector register, as a one-member
    /// HFA of binary128 (6.8.2).
    Bytes(AggDesc),
    /// By reference, and returned through the hidden pointer: Microsoft x64,
    /// for a type of more than 8 bytes.
    Reference,
}

/// How `conv` passes a `long double` of `target`.
pub fn long_double_abi(
    target: Target,
    conv: crate::badc_codegen::target::CallConv,
) -> LongDoubleAbi {
    use crate::badc_codegen::target::LongDoubleKind;
    let kind = match (target.abi_row(conv), target.long_double()) {
        (_, LongDoubleKind::F64) => return LongDoubleAbi::Double,
        (Target::PeX64(_), _) => return LongDoubleAbi::Reference,
        (_, LongDoubleKind::X87) => ScalarKind::F80,
        (_, LongDoubleKind::Binary128) => ScalarKind::F128,
    };
    LongDoubleAbi::Bytes(AggDesc {
        size: 16,
        align: 16,
        member_align: 16,
        fields: alloc::vec![FlatField {
            offset: 0,
            size: 16,
            kind,
            align: 16,
            no_class: false,
        }],
        homogeneous: HomogeneousAggregate::new(kind, 16, 1),
        kind: AggKind::Composite,
    })
}

/// Build the host-ABI [`AggDesc`] for a by-value aggregate of `ty`, or
/// `None` for a type that takes none: a non-aggregate, a target outside the
/// host ABIs, and an aggregate the convention passes by reference, which
/// reaches the call as its copy's address.
pub(crate) fn host_abi_agg_desc(structs: &[StructDef], target: Target, ty: i64) -> Option<AggDesc> {
    host_abi_agg_desc_conv(
        structs,
        target,
        crate::badc_codegen::target::CallConv::Target,
        ty,
    )
}

/// Whether aggregate `id` holds no member with storage: each member is an
/// unnamed bit-field, a
/// zero-length array, or an empty aggregate or an array of them.
fn is_empty_record(structs: &[StructDef], id: usize) -> bool {
    let sd = &structs[id];
    !sd.is_vector
        && sd.fields.iter().all(|f| {
            f.zero_len
                || (f.bit_width == 0
                    && f.array_size >= 0
                    && is_struct_value_ty(f.ty)
                    && is_empty_record(structs, struct_id_of(f.ty)))
        })
}

/// The bytes a call moves for aggregate `id`: its size, except that on
/// Apple and Windows AArch64 an empty record crosses in nothing whatever
/// size its layout gives it (4 under MSVC's). GNU/Linux moves the size --
/// 0 for an empty record unless an unnamed bit-field gives it bytes.
fn abi_size(structs: &[StructDef], target: Target, id: usize) -> u32 {
    if matches!(
        target,
        Target::MacOSAarch64
            | Target::PeAarch64(_)
            | Target::Wasm32
            | Target::Wasm32Wasi
            | Target::Wasm64
            | Target::Wasm64Wasi
    ) && is_empty_record(structs, id)
    {
        0
    } else {
        structs[id].size as u32
    }
}

fn agg_kind(def: &StructDef) -> AggKind {
    if def.is_vector {
        AggKind::Vector
    } else if def.is_int128() {
        AggKind::Int128
    } else {
        AggKind::Composite
    }
}

/// The single leaf value of aggregate `id` under WebAssembly Tool Conventions
/// Basic C ABI, or `None` when `id` is empty, has more than one leaf, or carries
/// trailing padding.
fn wasm_single_leaf(structs: &[StructDef], target: Target, id: usize) -> Option<FlatField> {
    let sd = &structs[id];
    if sd.sve.is_some() {
        return None;
    }
    if sd.is_int128() {
        return Some(FlatField {
            offset: 0,
            size: 16,
            kind: ScalarKind::Int,
            align: 16,
            no_class: false,
        });
    }
    if sd.is_vector {
        return (sd.size == 16).then_some(FlatField {
            offset: 0,
            size: 16,
            kind: ScalarKind::Vector,
            align: 16,
            no_class: false,
        });
    }
    if !sd.anon_bitfields.is_empty() {
        return None;
    }
    let mut leaf: Option<FlatField> = None;
    let mut members = sd.anon_members.iter().peekable();
    let mut next = 0;
    while next < sd.fields.len() || members.peek().is_some() {
        let candidate = if let Some(m) = members.next_if(|m| m.first as usize <= next) {
            next = next.max((m.first + m.count) as usize);
            if is_empty_record(structs, m.inner) {
                continue;
            }
            if m.offset != 0 {
                return None;
            }
            wasm_single_leaf(structs, target, m.inner)?
        } else {
            let f = &sd.fields[next];
            next += 1;
            if f.zero_len {
                continue;
            }
            if f.array_size > 1 || f.offset != 0 {
                return None;
            }
            if is_struct_value_ty(f.ty) {
                let fid = struct_id_of(f.ty);
                if is_empty_record(structs, fid) {
                    continue;
                }
                wasm_single_leaf(structs, target, fid)?
            } else {
                if f.bit_width > 0 && f.bit_offset != 0 {
                    return None;
                }
                let size = flat_scalar_size(f.ty, target);
                FlatField {
                    offset: 0,
                    size,
                    kind: scalar_kind(f.ty, target),
                    align: size.clamp(1, 16),
                    no_class: false,
                }
            }
        };
        if leaf.is_some() {
            return None;
        }
        leaf = Some(candidate);
    }
    leaf.filter(|f| f.size as usize == sd.size)
}

/// WebAssembly Basic C ABI aggregate descriptor for `id`, or `None` when the
/// aggregate passes indirectly by pointer in linear memory.
fn wasm_agg_desc(structs: &[StructDef], target: Target, id: usize) -> Option<AggDesc> {
    let sd = &structs[id];
    if sd.sve.is_some() {
        return None;
    }
    let align = (sd.align.max(1)) as u32;
    let member_align = (sd.member_align.max(1)) as u32;
    if is_empty_record(structs, id) {
        return Some(AggDesc {
            size: 0,
            align,
            member_align,
            fields: Vec::new(),
            homogeneous: None,
            kind: AggKind::Composite,
        });
    }
    let leaf = wasm_single_leaf(structs, target, id)?;
    Some(AggDesc {
        size: sd.size as u32,
        align,
        member_align,
        fields: alloc::vec![leaf],
        homogeneous: None,
        kind: agg_kind(sd),
    })
}

/// [`host_abi_agg_desc`] for a function or call site on `conv`
/// (`__attribute__((ms_abi))` / `((sysv_abi))`). `target` still fixes
/// the member layout -- scalar widths are a property of the target, not
/// of the calling convention -- while the classification follows the
/// convention's ABI row.
pub fn host_abi_agg_desc_conv(
    structs: &[StructDef],
    target: Target,
    conv: crate::badc_codegen::target::CallConv,
    ty: i64,
) -> Option<AggDesc> {
    let row = target.abi_row(conv);
    if is_long_double_scalar(ty) {
        return match long_double_abi(target, conv) {
            LongDoubleAbi::Bytes(desc) => Some(desc),
            LongDoubleAbi::Double | LongDoubleAbi::Reference => None,
        };
    }
    if !is_struct_ty(ty) || struct_ptr_depth(ty) != 0 {
        return None;
    }
    let id = struct_id_of(ty);
    if id >= structs.len() || structs[id].sve.is_some() {
        return None;
    }
    if target.is_wasm() {
        return wasm_agg_desc(structs, target, id);
    }
    if !matches!(
        target,
        Target::MacOSAarch64
            | Target::ElfAarch64(_)
            | Target::PeAarch64(_)
            | Target::ElfX64(_)
            | Target::PeX64(_)
    ) {
        return None;
    }
    let size = abi_size(structs, target, id);
    let align = (structs[id].align.max(1)) as u32;
    let member_align = (structs[id].member_align.max(1)) as u32;
    let mut fields = Vec::new();
    if size <= AggDesc::MAX_LISTED {
        flatten_struct_fields(structs, target, id, 0, &mut fields);
    }
    // AAPCS64 6.8.2: a homogeneous floating-point aggregate passes in the
    // FP argument bank, up to four registers -- a four-`double` HFA is 32
    // bytes, past the by-reference threshold. Admit it on AArch64 ahead of
    // the size / FP-class gates.
    let homogeneous = homogeneous_aggregate(structs, target, ty);
    if homogeneous.is_none() {
        if matches!(row, Target::PeX64(_)) {
            // Win64: only a 1-, 2-, 4-, or 8-byte aggregate is passed by
            // value in a register; any other goes by reference
            // (`passes_by_reference`), as its copy's address.
            if !matches!(size, 1 | 2 | 4 | 8) {
                return None;
            }
        } else if size > 16 && !matches!(row, Target::ElfX64(_)) {
            // AArch64 passes a larger non-HFA aggregate by reference, as its
            // copy's address. System V x86_64 passes it inline on the stack
            // (MEMORY class), handled by the marshal.
            return None;
        }
        // A floating-point member changes none of this: System V x86_64
        // gives its eightbyte the SSE class, AAPCS64 passes a non-HFA
        // composite in the general-purpose registers (5.4.2 C.10), and Win64
        // passes an aggregate of 1, 2, 4 or 8 bytes as an integer.
    }
    Some(AggDesc {
        size,
        align,
        member_align,
        fields,
        homogeneous,
        kind: agg_kind(&structs[id]),
    })
}

/// The alignment a variadic `ty` is placed and read at: its stack slot's on
/// 64-bit targets, natural alignment clamped to [4, 16] on wasm32.
pub fn va_arg_align(
    structs: &[StructDef],
    target: Target,
    conv: crate::badc_codegen::target::CallConv,
    ty: i64,
) -> u32 {
    if target.is_wasm() {
        if let Some(d) = host_abi_agg_desc(structs, target, ty) {
            return d.align.clamp(4, 16);
        }
        return if is_struct_value_ty(ty) {
            4
        } else {
            flat_scalar_size(ty, target).clamp(4, 16)
        };
    }
    host_abi_agg_desc_conv(structs, target, conv, ty).map_or(8, |d| {
        let abi = target.abi_for(conv);
        abi.stack_arg_align(crate::badc_codegen::abi_classify::arg_align(
            d.align,
            d.member_align,
            abi,
        ))
    })
}

/// Whether a by-value aggregate of `ty` in the variadic part of a call on
/// `conv` is passed as its bytes in one general-purpose register: at most
/// eight bytes, and an ABI class that is neither no register (an empty
/// aggregate), the SIMD bank, nor memory -- System V 3.2.3 sends an
/// aggregate with an unaligned field there whatever its size.
pub(crate) fn variadic_aggregate_as_integer(
    structs: &[StructDef],
    target: Target,
    conv: crate::badc_codegen::target::CallConv,
    ty: i64,
) -> bool {
    use crate::badc_codegen::abi_classify::{AggClass, RegClass, classify_aggregate};
    let size = structs.get(struct_id_of(ty)).map_or(0, |s| s.size);
    if !is_struct_value_ty(ty) || size > 8 {
        return false;
    }
    let Some(desc) = host_abi_agg_desc_conv(structs, target, conv, ty) else {
        return true;
    };
    match classify_aggregate(&desc, target.abi_for(conv), false) {
        AggClass::Regs(c) => {
            !c.is_empty() && !(c.iter()).any(|r| matches!(r, RegClass::Sse | RegClass::Vector))
        }
        _ => false,
    }
}

/// How an argument of `ty` on `conv` reaches its callee by value.
#[derive(Clone, Debug)]
pub enum AggArg {
    /// Its bytes, in registers or the argument area as the descriptor says.
    Bytes(AggDesc),
    /// The address of a copy the caller makes and the callee owns.
    Copy,
    /// Its bytes as one integer argument: a small variadic aggregate.
    Bits,
    /// Its address, where the target has no C rule for it.
    Address,
}

/// How an argument of `ty` on `conv`, in the variadic part of the call when
/// `variadic`, is passed: the decision every front end's calls and procedures
/// share.
pub fn aggregate_arg(
    structs: &[StructDef],
    target: Target,
    conv: crate::badc_codegen::target::CallConv,
    ty: i64,
    variadic: bool,
) -> AggArg {
    if passes_by_reference(structs, target, conv, ty, variadic) {
        AggArg::Copy
    } else if variadic && variadic_aggregate_as_integer(structs, target, conv, ty) {
        AggArg::Bits
    } else {
        host_abi_agg_desc_conv(structs, target, conv, ty).map_or(AggArg::Address, AggArg::Bytes)
    }
}

/// Whether an argument of `ty` on `conv` is passed as the address of a copy
/// the caller makes and the callee owns: under AAPCS64 a composite over 16
/// bytes other than a homogeneous aggregate (B.4), and on Windows AArch64 any
/// variadic one over 16 bytes; under the Microsoft x64 convention an
/// aggregate of any size but 1, 2, 4 or 8 bytes, and a wider `long double`.
pub fn passes_by_reference(
    structs: &[StructDef],
    target: Target,
    conv: crate::badc_codegen::target::CallConv,
    ty: i64,
    variadic: bool,
) -> bool {
    if is_long_double_scalar(ty) {
        return matches!(long_double_abi(target, conv), LongDoubleAbi::Reference);
    }
    if !is_struct_value_ty(ty) || struct_id_of(ty) >= structs.len() {
        return false;
    }
    let id = struct_id_of(ty);
    if structs[id].sve.is_some() {
        return false;
    }
    let size = structs[id].size;
    let homogeneous = || homogeneous_aggregate(structs, target, ty).is_some();
    match target.abi_row(conv) {
        Target::ElfAarch64(_) | Target::MacOSAarch64 => size > 16 && !homogeneous(),
        Target::PeAarch64(_) => size > 16 && (variadic || !homogeneous()),
        Target::PeX64(_) => !matches!(size, 1 | 2 | 4 | 8),
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            wasm_agg_desc(structs, target, id).is_none()
        }
        _ => false,
    }
}

/// How a function returns a value of its declared return type.
#[derive(Clone, Debug)]
pub enum StructReturnAbi {
    /// Scalar / void / pointer return -- not a by-value aggregate.
    NotStruct,
    /// c5 by-address convention: the caller passes a result-temp
    /// pointer as a hidden argument and the callee writes through it.
    /// Used on non-host targets and for aggregates the host-ABI path
    /// does not yet cover (floating-point / mixed members).
    OutPtr,
    /// AAPCS64 6.9: an aggregate of at most 16 bytes returned in the
    /// general-purpose result registers (x0, x1).
    Regs(AggDesc),
    /// AAPCS64 6.9: an aggregate larger than 16 bytes returned through
    /// the caller-supplied indirect-result register x8.
    Indirect(AggDesc),
}

/// Classify a function's return-value convention from its declared
/// return type. Integer-class AArch64 aggregates use the host ABI
/// (registers or x8); every other aggregate keeps the c5 out-pointer
/// convention. See [`host_abi_agg_desc`] for the argument-side gate.
pub fn struct_return_abi(structs: &[StructDef], target: Target, ty: i64) -> StructReturnAbi {
    struct_return_abi_conv(
        structs,
        target,
        crate::badc_codegen::target::CallConv::Target,
        ty,
    )
}

/// [`struct_return_abi`] for a function or call site on `conv`; see
/// [`host_abi_agg_desc_conv`] for why the layout and the classification
/// take different targets.
pub fn struct_return_abi_conv(
    structs: &[StructDef],
    target: Target,
    conv: crate::badc_codegen::target::CallConv,
    ty: i64,
) -> StructReturnAbi {
    let row = target.abi_row(conv);
    if is_long_double_scalar(ty) {
        return match long_double_abi(target, conv) {
            LongDoubleAbi::Double => StructReturnAbi::NotStruct,
            LongDoubleAbi::Bytes(desc) if !target.is_wasm() => StructReturnAbi::Regs(desc),
            LongDoubleAbi::Bytes(_) | LongDoubleAbi::Reference => StructReturnAbi::OutPtr,
        };
    }
    if !is_struct_ty(ty) || struct_ptr_depth(ty) != 0 {
        return StructReturnAbi::NotStruct;
    }
    // An SVE value returns in z0 or p0.
    if structs
        .get(struct_id_of(ty))
        .is_some_and(|s| s.sve.is_some())
    {
        return StructReturnAbi::NotStruct;
    }
    if target.is_wasm() {
        let id = struct_id_of(ty);
        if id >= structs.len() {
            return StructReturnAbi::OutPtr;
        }
        let Some(desc) = wasm_agg_desc(structs, target, id) else {
            return StructReturnAbi::OutPtr;
        };
        return match crate::badc_codegen::abi_classify::classify_aggregate(&desc, row.abi(), true) {
            crate::badc_codegen::abi_classify::AggClass::ReturnIndirect => StructReturnAbi::OutPtr,
            _ => StructReturnAbi::Regs(desc),
        };
    }
    let aarch64 = matches!(
        target,
        Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_)
    );
    if !aarch64 && !matches!(row, Target::ElfX64(_) | Target::PeX64(_)) {
        return StructReturnAbi::OutPtr;
    }
    let id = struct_id_of(ty);
    if id >= structs.len() {
        return StructReturnAbi::OutPtr;
    }
    let size = abi_size(structs, target, id);
    let align = (structs[id].align.max(1)) as u32;
    let member_align = (structs[id].member_align.max(1)) as u32;
    let mut fields = Vec::new();
    if size <= AggDesc::MAX_LISTED {
        flatten_struct_fields(structs, target, id, 0, &mut fields);
    }
    // AAPCS64 6.9: a homogeneous floating-point aggregate returns in up to
    // four consecutive FP registers (v0..v3), independent of the 16-byte
    // integer-register threshold -- a four-`double` HFA is 32 bytes.
    let homogeneous = homogeneous_aggregate(structs, target, ty);
    let desc = AggDesc {
        size,
        align,
        member_align,
        fields,
        homogeneous,
        kind: agg_kind(&structs[id]),
    };
    if homogeneous.is_some() {
        return StructReturnAbi::Regs(desc);
    }
    if !aarch64 {
        // System V AMD64 3.2.3: the eightbyte classes place the value in
        // rax/rdx, xmm0/xmm1 or st(0). Win64 returns 1, 2, 4, or 8 bytes in
        // rax and a vector or `__int128` in xmm0. Any other value returns through
        // the hidden pointer the caller passes as the first integer
        // argument, which the c5 out-pointer convention matches.
        match crate::badc_codegen::abi_classify::classify_aggregate(&desc, row.abi(), true) {
            crate::badc_codegen::abi_classify::AggClass::ReturnIndirect => StructReturnAbi::OutPtr,
            _ => StructReturnAbi::Regs(desc),
        }
    } else if size <= 16 {
        // AAPCS64 6.9 x0/x1.
        StructReturnAbi::Regs(desc)
    } else {
        // AAPCS64: > 16 bytes returns through the x8 indirect-result
        // register.
        StructReturnAbi::Indirect(desc)
    }
}
