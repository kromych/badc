//! Host-ABI classification of aggregate (struct / union / vector)
//! values for the platform calling conventions (System V AMD64, Win64,
//! AAPCS64). Given an aggregate's [`AggDesc`] -- its size, the byte
//! ranges + leaf kinds of its fields and its AAPCS64 homogeneous
//! aggregate -- decide whether it is passed / returned
//! in registers (and which class each register slot is), by an
//! implicit reference, on the stack, or via a hidden return pointer.
//!
//! The classifier is pure and target-driven through [`Abi`]; the
//! register-bank-exhaustion decision (an aggregate that wants
//! registers but finds too few left) is made later in
//! `plan_call_args`, which is the only place that tracks remaining
//! registers. This module only encodes the size / field-class rules.

use super::Abi;
use crate::badc_codegen::ir::{AggDesc, AggKind};
use crate::badc_codegen::target::{Arch, Target};

/// Leaf kind, after flattening nested structs / arrays / bitfields.
/// Width is carried separately in [`FlatField`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScalarKind {
    Int,
    F32,
    F64,
    /// x87 80-bit `long double` in a 16-byte field (System V x86-64).
    F80,
    /// System V COMPLEX_X87, a single complex value with two x87 parts.
    ComplexF80,
    /// IEEE binary128 `long double` (AAPCS64 ELF).
    F128,
    /// A GNU C `vector_size` value. Both ABIs classify a vector by its
    /// whole width rather than by its lanes, so the flattening stops at
    /// the vector and the leaf's size is the vector's own.
    Vector,
}

impl ScalarKind {
    /// Whether the leaf is a floating-point scalar. A vector leaf is
    /// not, so the per-member floating-point gates skip it.
    pub fn is_fp_scalar(self) -> bool {
        matches!(
            self,
            ScalarKind::F32 | ScalarKind::F64 | ScalarKind::F80 | ScalarKind::F128
        )
    }
}

/// One flattened leaf field of an aggregate: its byte offset from
/// the aggregate's start, its byte width, and its scalar kind.
/// Produced by [`super::aggregate::flatten_struct_fields`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FlatField {
    pub offset: u32,
    pub size: u32,
    pub kind: ScalarKind,
    /// The boundary the System V classification requires of `offset`:
    /// the scalar's size, or for a union's bit-field the narrowest integer
    /// mode holding its width. A structure's bit-field binds its width when
    /// gcc lays it out as an integer of that width, else 1, as past an
    /// array's first element, which the classification does not examine.
    pub align: u32,
    /// The System V classification gives the leaf no class, which sends
    /// its aggregate to memory: a floating-point vector of one element, or
    /// data [`sysv_array_eightbytes`] leaves in an eightbyte with no class.
    pub no_class: bool,
}

/// A homogeneous aggregate (AAPCS64 5.9.5): one to four elements of one
/// base type, element `k` at `k * width` -- a floating-point type (HFA) or
/// a 64- or 128-bit short vector, vectors of one width being one type (HVA).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HomogeneousAggregate {
    kind: ScalarKind,
    width: u8,
    count: u8,
}

impl HomogeneousAggregate {
    /// Whether a leaf of `kind` and `width` bytes is a base type.
    pub fn is_base(kind: ScalarKind, width: u32) -> bool {
        matches!(
            (kind, width),
            (ScalarKind::F32, 4)
                | (ScalarKind::F64, 8)
                | (ScalarKind::F128, 16)
                | (ScalarKind::Vector, 8 | 16)
        )
    }

    pub fn new(kind: ScalarKind, width: u32, count: u32) -> Option<Self> {
        if !Self::is_base(kind, width) {
            return None;
        }
        let count = u8::try_from(count).ok().filter(|n| (1..=4).contains(n))?;
        Some(Self {
            kind,
            width: width as u8,
            count,
        })
    }

    pub fn count(self) -> usize {
        usize::from(self.count)
    }

    pub(crate) fn width(self) -> u32 {
        u32::from(self.width)
    }

    /// `(byte_offset, byte_size)` of each element, in register order.
    pub(crate) fn members(self) -> alloc::vec::Vec<(u32, u32)> {
        let width = self.width();
        (0..u32::from(self.count))
            .map(|k| (k * width, width))
            .collect()
    }

    /// A 16-byte element fills a whole vector register (6.8.2), a narrower
    /// one the low bytes of its own.
    fn reg_class(self) -> RegClass {
        if self.width == 16 {
            RegClass::Vector
        } else {
            RegClass::Sse
        }
    }
}

/// The register class a single eightbyte / member slot occupies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegClass {
    /// An integer / general-purpose register.
    Integer,
    /// The low eight bytes of a floating-point (SSE / NEON) register.
    Sse,
    /// A whole 16-byte vector register: the System V SSE + SSEUP
    /// eightbyte pair (psABI 3.2.3) and the AAPCS64 Stage C.1 128-bit
    /// Short Vector (6.4.2) both occupy one register across their full
    /// width, so the slot is 16 bytes wide rather than 8.
    Vector,
    /// A whole 32-byte vector register: System V SSE followed by three
    /// SSEUP eightbytes, a ymm register once AVX is enabled (psABI 3.2.3),
    /// which the x86-64 baseline always is. A named argument and a result
    /// only; an unnamed argument goes in memory.
    Vector256,
    /// The top of the x87 register stack, `st(0)`: System V AMD64 3.2.3
    /// returns an X87 + X87UP pair there, a sole `long double`. No argument
    /// takes it.
    X87,
    /// A System V eightbyte no field overlaps (3.2.3 NO_CLASS): it takes no
    /// register, and the slots after it keep their offsets.
    NoClass,
}

impl RegClass {
    /// Bytes the slot transfers.
    pub(crate) fn width(self) -> u32 {
        match self {
            RegClass::Vector | RegClass::X87 => 16,
            RegClass::Vector256 => 32,
            _ => 8,
        }
    }
}

/// The System V slots of `classes` that take a register, in register order,
/// each with the offset of the bytes it carries: the slots tile the
/// aggregate from offset 0, `width()` bytes apiece.
pub fn register_slots(classes: &[RegClass]) -> impl Iterator<Item = (RegClass, u32)> + '_ {
    classes
        .iter()
        .scan(0u32, |off, &class| {
            let at = *off;
            *off += class.width();
            Some((class, at))
        })
        .filter(|&(class, _)| class != RegClass::NoClass)
}

/// How an aggregate is passed as an argument or produced as a
/// return value on the host ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AggClass {
    /// Passed / returned in these register slots, in order. The
    /// k-th slot holds bytes `[8*k, 8*k+8)` (an HFA's slots hold
    /// the consecutive members). All-or-nothing for arguments: if
    /// too few registers remain, `plan_call_args` downgrades this
    /// to `ByStack`.
    Regs(alloc::vec::Vec<RegClass>),
    /// Argument passed by an implicit reference: the caller copies
    /// the aggregate to a temporary and passes its address in the
    /// next integer slot (AAPCS64 / Win64 over the by-value size).
    ByRef,
    /// Argument passed wholly on the outgoing-args stack
    /// (System V MEMORY class).
    ByStack,
    /// Return value produced through a hidden pointer the caller
    /// supplies (System V > 16 bytes, AAPCS64 via x8, Win64 over
    /// the by-value size).
    ReturnIndirect,
    /// An SVE vector, or predicate when `pred`: a named one takes the next
    /// z or p argument register while they last, and any other passes as
    /// the address of a copy the caller makes (AAPCS64 6.8.2, the Pure
    /// Scalable Type rules).
    Scalable { pred: bool },
}

/// Width of the aggregate when it is one vector value and nothing
/// else -- a `vector_size` object, or a composite whose only leaf is
/// one. `None` otherwise, which sends the aggregate to the composite
/// rules.
fn sole_vector_width(size: u32, fields: &[FlatField]) -> Option<u32> {
    match fields {
        [f] if f.kind == ScalarKind::Vector && f.offset == 0 && f.size == size => Some(size),
        _ => None,
    }
}

/// Register class of a vector argument of `width` bytes, or `None` when
/// the width is not one the vector rules name. System V AMD64 psABI
/// 3.2.3 gives a 16-byte vector the SSE + SSEUP pair -- one whole vector
/// register -- and an 8-byte one (`__m64`) a single SSE eightbyte;
/// AAPCS64 6.4.2 Stage C.1 allocates a 64- or 128-bit Short Vector to
/// `v[NSRN]`. Both stop there: a narrower width is not a vector to
/// either, and a wider one exceeds the register, so both fall back to
/// the composite rules the size selects.
fn vector_reg_class(width: u32) -> Option<RegClass> {
    match width {
        16 => Some(RegClass::Vector),
        8 => Some(RegClass::Sse),
        _ => None,
    }
}

/// Whether the calling conventions of `target` have a vector rule at
/// `width`: 8 and 16 bytes (System V AMD64 3.2.3, AAPCS64 6.4.2 Stage C.1),
/// and on x86-64 the 32 bytes of `__m256`. The flattening keeps a vector of
/// such a width whole; at any other width neither ABI names a vector, so its
/// lanes stand as the members they are and the composite rules decide.
pub fn is_abi_vector_width(width: u32, target: Target) -> bool {
    vector_reg_class(width).is_some() || width == 32 && target.is_x86_64()
}

/// A GNU vector narrower than the 8- and 16-byte Short Vectors, for which
/// AAPCS64 6.4.2 has no rule. It passes as a 32-bit integer argument, the
/// form clang-compiled callers use on every AArch64 target, and returns in v0.
pub(crate) fn is_narrow_vector(desc: &AggDesc) -> bool {
    desc.is_vector() && desc.size < 8
}

/// `(element, lane)` byte widths of a narrow vector returned with its
/// elements widened to equal lanes of d0: one of integer elements, more
/// than one. Any other narrow vector returns as its bytes in the low bytes
/// of v0.
pub(crate) fn narrow_vector_lanes(desc: &AggDesc) -> Option<(u32, u32)> {
    let elem = desc.fields.first()?;
    let count = desc.fields.len() as u32;
    (is_narrow_vector(desc) && elem.kind == ScalarKind::Int && count > 1)
        .then_some((elem.size, 8 / count))
}

pub(crate) fn arg_align(align: u32, member_align: u32, abi: Abi) -> u32 {
    if abi.natural_composite_align {
        member_align
    } else {
        align
    }
}

/// Classify the aggregate `desc` lays out for `abi`. `is_return` picks
/// the return-value rules (indirect via hidden pointer) over the
/// argument rules (by-reference / by-stack).
pub fn classify_aggregate(desc: &AggDesc, abi: Abi, is_return: bool) -> AggClass {
    match abi.arch {
        Arch::X86_64 => {
            if abi.position_indexed_args {
                classify_win64(desc, is_return)
            } else {
                classify_sysv(desc, is_return)
            }
        }
        Arch::Aarch64 => {
            // AAPCS64: Linux / macOS aarch64 and Windows aarch64, which
            // follows AAPCS64 aggregate rules.
            classify_aapcs64(desc, is_return)
        }
        Arch::Wasm32 | Arch::Wasm64 => classify_wasm32(desc, is_return),
    }
}

/// WebAssembly Tool Conventions Basic C ABI: empty aggregates take no values;
/// a single-leaf scalar or 16-byte vector unboxes to one value; 16-byte
/// `i128`/`fp128` splits into two 64-bit integer params and returns indirectly;
/// every other aggregate passes by pointer in linear memory or returns via a
/// hidden `sret` pointer.
fn classify_wasm32(desc: &AggDesc, is_return: bool) -> AggClass {
    let indirect = if is_return {
        AggClass::ReturnIndirect
    } else {
        AggClass::ByRef
    };
    if desc.size == 0 {
        return AggClass::Regs(alloc::vec::Vec::new());
    }
    if desc.is_vector() && desc.size == 16 {
        return AggClass::Regs(alloc::vec![RegClass::Vector]);
    }
    if let [f] = desc.fields.as_slice()
        && f.offset == 0
        && f.size == desc.size
    {
        return match f.kind {
            ScalarKind::F128 => {
                if is_return {
                    AggClass::ReturnIndirect
                } else {
                    AggClass::Regs(alloc::vec![RegClass::Integer, RegClass::Integer])
                }
            }
            ScalarKind::Int if f.size == 16 => {
                if is_return {
                    AggClass::ReturnIndirect
                } else {
                    AggClass::Regs(alloc::vec![RegClass::Integer, RegClass::Integer])
                }
            }
            ScalarKind::Int if f.size <= 8 => AggClass::Regs(alloc::vec![RegClass::Integer]),
            ScalarKind::F32 | ScalarKind::F64 => AggClass::Regs(alloc::vec![RegClass::Sse]),
            ScalarKind::Vector if f.size == 16 => AggClass::Regs(alloc::vec![RegClass::Vector]),
            _ => indirect,
        };
    }
    indirect
}

/// Win64 (x64): an aggregate whose size is exactly 1, 2, 4, or 8
/// bytes is passed / returned by value in a single GPR; every
/// other size goes by implicit reference (argument) or hidden
/// pointer (return), but for the results `__m128`, `__m256`, and, as gcc and
/// clang return it, `__int128`, which are in xmm0 or ymm0.
fn classify_win64(desc: &AggDesc, is_return: bool) -> AggClass {
    let class = match (desc.size, desc.kind) {
        (1 | 2 | 4 | 8, _) => RegClass::Integer,
        _ if !is_return => return AggClass::ByRef,
        (16, AggKind::Vector | AggKind::Int128) => RegClass::Vector,
        (32, AggKind::Vector) => RegClass::Vector256,
        _ => return AggClass::ReturnIndirect,
    };
    AggClass::Regs(alloc::vec![class])
}

/// System V AMD64 (3.2.3): aggregates larger than 32 bytes, or with a field
/// off the alignment its `align` names, are MEMORY class, and so is one
/// holding a leaf of no class: a floating-point vector of one element, which
/// the psABI does not classify and gcc-compiled code passes in memory, or
/// data gcc's array rule leaves unclassified. Otherwise each eightbyte
/// starts NO_CLASS and merges the classes of the fields overlapping it,
/// those of a vector past its first being SSEUP and the second of an x87
/// value X87UP. SSE followed by SSEUP is one vector register, X87
/// followed by X87UP the x87 register stack's top, which only a return
/// value takes, and an eightbyte left NO_CLASS takes no register. More than
/// two eightbytes are in memory unless SSEUP follows SSE in all of them.
fn classify_sysv(desc: &AggDesc, is_return: bool) -> AggClass {
    let (size, fields) = (desc.size, desc.fields.as_slice());
    let memory = if is_return {
        AggClass::ReturnIndirect
    } else {
        AggClass::ByStack
    };
    if size == 0 {
        return AggClass::Regs(alloc::vec::Vec::new());
    }
    // System V AMD64 3.2.3 returns the real and imaginary parts in
    // st(0) and st(1). A record of two long doubles still uses memory.
    if is_return
        && matches!(
            fields,
            [FlatField {
                kind: ScalarKind::ComplexF80,
                ..
            }]
        )
    {
        return AggClass::Regs(alloc::vec![RegClass::X87, RegClass::X87]);
    }
    if desc.is_vector() && size == 32 {
        return AggClass::Regs(alloc::vec![RegClass::Vector256]);
    }
    if size > 32
        || fields
            .iter()
            .any(|f| f.no_class || f.offset % f.align.max(1) != 0)
    {
        return memory;
    }
    let n = size.div_ceil(8) as usize;
    let mut eightbytes = [Eightbyte::NoClass; 4];
    for f in fields {
        for (k, eb) in eightbytes.iter_mut().enumerate().take(n) {
            let lo = 8 * k as u32;
            if f.offset >= lo + 8 || f.offset + f.size <= lo {
                continue;
            }
            // `high`: not the field's first eightbyte.
            let high = lo > f.offset;
            let class = match f.kind {
                ScalarKind::Int => Eightbyte::Integer,
                ScalarKind::F80 if high => Eightbyte::X87Up,
                ScalarKind::F80 => Eightbyte::X87,
                ScalarKind::Vector | ScalarKind::F128 if high => Eightbyte::SseUp,
                _ => Eightbyte::Sse,
            };
            *eb = eb.merge(class);
        }
    }
    if n > 2 {
        use Eightbyte::{Sse, SseUp};
        return match eightbytes {
            [Sse, SseUp, SseUp, SseUp] => AggClass::Regs(alloc::vec![RegClass::Vector256]),
            _ => memory,
        };
    }
    let eightbytes = &eightbytes[..n];
    // Rule 5: MEMORY anywhere, an X87UP not after X87 or an X87 not before
    // X87UP sends the whole aggregate to memory, and an x87 argument goes
    // there too.
    let x87_pair = |k: usize| {
        eightbytes[k] == Eightbyte::X87 && eightbytes.get(k + 1) == Some(&Eightbyte::X87Up)
    };
    let stray_x87 = (0..n).any(|k| match eightbytes[k] {
        Eightbyte::X87 => !x87_pair(k),
        Eightbyte::X87Up => k == 0 || !x87_pair(k - 1),
        _ => false,
    });
    if eightbytes.contains(&Eightbyte::Memory)
        || stray_x87
        || (!is_return && eightbytes.contains(&Eightbyte::X87))
    {
        return memory;
    }
    let mut classes = alloc::vec::Vec::with_capacity(n);
    let mut k = 0;
    while k < n {
        classes.push(match eightbytes[k] {
            Eightbyte::Integer => RegClass::Integer,
            Eightbyte::NoClass => RegClass::NoClass,
            Eightbyte::Sse if eightbytes.get(k + 1) == Some(&Eightbyte::SseUp) => {
                k += 1;
                RegClass::Vector
            }
            // Rule 5: SSEUP after anything but SSE is SSE.
            Eightbyte::Sse | Eightbyte::SseUp => RegClass::Sse,
            Eightbyte::X87 => {
                k += 1;
                RegClass::X87
            }
            Eightbyte::X87Up | Eightbyte::Memory => unreachable!("sent to memory above"),
        });
        k += 1;
    }
    while classes.last() == Some(&RegClass::NoClass) {
        classes.pop();
    }
    AggClass::Regs(classes)
}

/// gcc's System V classification (classify_argument) of an array of `len`
/// bytes at `start` with `elem`-byte elements: `leaves[first..rest]` are its
/// first element's leaves and `leaves[rest..]` the others'. The first element is classified at its offset and its
/// eightbyte classes repeat over the array's. When it lies in one
/// eightbyte, every eightbyte of the array takes its class, one holding only
/// padding included. When it straddles a boundary, an eightbyte holding a
/// later element's data takes no class where the first element has none;
/// gcc drops that data, so the aggregate goes to memory, as clang passes it.
pub(crate) fn sysv_array_eightbytes(
    leaves: &mut alloc::vec::Vec<FlatField>,
    (first, rest): (usize, usize),
    start: u32,
    len: u32,
    elem: u32,
) {
    let end = start + len;
    if rest == first || end > 16 {
        return;
    }
    let in_word = |f: &FlatField, w: u32| f.offset < 8 * w + 8 && f.offset + f.size > 8 * w;
    let lo = start / 8;
    let span = (start % 8 + elem).div_ceil(8);
    if span == 1 {
        let element = &leaves[first..rest];
        let int = element.iter().any(|f| f.kind == ScalarKind::Int);
        let kind = if int {
            ScalarKind::Int
        } else {
            element[0].kind
        };
        for w in lo + 1..=(end - 1) / 8 {
            let mut later = leaves[rest..].iter().filter(|f| in_word(f, w));
            if !later.any(|f| !int || f.kind == ScalarKind::Int) {
                leaves.push(FlatField {
                    offset: 8 * w,
                    size: 1,
                    kind,
                    align: 1,
                    no_class: false,
                });
            }
        }
        return;
    }
    for w in lo..=(end - 1) / 8 {
        let src = lo + (w - lo) % span;
        if !leaves[first..rest].iter().any(|f| in_word(f, src)) {
            (leaves[rest..].iter_mut().filter(|f| in_word(f, w))).for_each(|f| f.no_class = true);
        }
    }
}

/// A System V eightbyte's class while the fields overlapping it merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Eightbyte {
    NoClass,
    Integer,
    Sse,
    SseUp,
    X87,
    X87Up,
    Memory,
}

impl Eightbyte {
    /// 3.2.3 rule 4, in its order: equal classes stay, NO_CLASS yields to
    /// the other, then MEMORY, then INTEGER takes precedence, an x87 class
    /// beside any other is MEMORY, and any other pair is SSE.
    fn merge(self, other: Self) -> Self {
        use Eightbyte::{Integer, Memory, NoClass, X87, X87Up};
        match (self, other) {
            (a, b) if a == b => a,
            (NoClass, c) | (c, NoClass) => c,
            (Memory, _) | (_, Memory) => Memory,
            (Integer, _) | (_, Integer) => Integer,
            (X87 | X87Up, _) | (_, X87 | X87Up) => Memory,
            _ => Eightbyte::Sse,
        }
    }
}

/// AAPCS64 (6.8.2): a homogeneous floating-point aggregate is passed /
/// returned in consecutive SIMD registers, one per element. Otherwise
/// a composite of 16 bytes or less occupies one or two GPRs; a larger
/// one is passed by reference (argument) or via the x8 indirect-result
/// register (return). A narrow vector returns in v0.
fn classify_aapcs64(desc: &AggDesc, is_return: bool) -> AggClass {
    if let Some(hfa) = desc.homogeneous {
        return AggClass::Regs(alloc::vec![hfa.reg_class(); hfa.count()]);
    }
    let size = desc.size;
    if size == 0 {
        return AggClass::Regs(alloc::vec::Vec::new());
    }
    if let Some(c) = sole_vector_width(size, &desc.fields).and_then(vector_reg_class) {
        return AggClass::Regs(alloc::vec![c]);
    }
    if is_return && is_narrow_vector(desc) {
        return AggClass::Regs(alloc::vec![RegClass::Sse]);
    }
    if size <= 16 {
        let n = size.div_ceil(8) as usize; // 1 or 2 GPRs
        AggClass::Regs(alloc::vec![RegClass::Integer; n])
    } else if is_return {
        AggClass::ReturnIndirect
    } else {
        AggClass::ByRef
    }
}

/// `(byte_offset, byte_size)` of each SIMD register slot the aggregate
/// occupies, passed or returned (`is_return`), in register order: an HFA's
/// elements (AAPCS64 6.8.2), the single slot a Short Vector fills, or the
/// low bytes of v0 a narrow vector returns in. `None` when
/// the aggregate takes no SIMD register. The aarch64 emit drives its
/// per-slot load / store width from this, so a 16-byte vector moves as one
/// `q` access instead of the HFA element's `d` or `s`.
pub(crate) fn fp_member_layout(
    desc: &AggDesc,
    is_return: bool,
) -> Option<alloc::vec::Vec<(u32, u32)>> {
    if let Some(hfa) = desc.homogeneous {
        return Some(hfa.members());
    }
    if is_return && is_narrow_vector(desc) {
        return Some(alloc::vec![(0, desc.size)]);
    }
    let width = sole_vector_width(desc.size, &desc.fields)?;
    vector_reg_class(width)?;
    Some(alloc::vec![(0, width)])
}

/// One register of an aggregate passed or returned in registers: its
/// class, the bytes of the aggregate it carries, and the flattened
/// fields lying wholly inside them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegPart {
    pub class: RegClass,
    pub offset: u32,
    pub width: u32,
    pub fields: alloc::vec::Vec<FlatField>,
}

/// The register parts of the aggregate `desc` lays out, passed
/// (`is_return` false) or returned in registers under `abi`, in register
/// order: an HFA's elements, else the eightbytes with their classes.
/// `None` when it takes no register, and for a vector register, whose
/// lanes no scalar access names.
pub(crate) fn register_parts(
    desc: &AggDesc,
    abi: Abi,
    is_return: bool,
) -> Option<alloc::vec::Vec<RegPart>> {
    let AggClass::Regs(classes) = classify_aggregate(desc, abi, is_return) else {
        return None;
    };
    if classes.is_empty() || classes.contains(&RegClass::X87) {
        return None;
    }
    let (size, fields) = (desc.size, &desc.fields);
    let layout: alloc::vec::Vec<(u32, u32, RegClass)> = match desc.homogeneous {
        Some(hfa) if abi.arch == Arch::Aarch64 => hfa
            .members()
            .into_iter()
            .map(|(off, msize)| (off, msize, hfa.reg_class()))
            .collect(),
        _ => register_slots(&classes)
            .map(|(class, off)| (off, (size - off).min(class.width()), class))
            .collect(),
    };
    Some(
        layout
            .into_iter()
            .map(|(offset, width, class)| RegPart {
                class,
                offset,
                width,
                fields: fields
                    .iter()
                    .filter(|f| f.offset >= offset && f.offset + f.size <= offset + width)
                    .copied()
                    .collect(),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ff(offset: u32, size: u32, kind: ScalarKind) -> FlatField {
        FlatField {
            offset,
            size,
            kind,
            align: size.clamp(1, 16),
            no_class: false,
        }
    }

    /// An aggregate of `size` bytes with `fields` that is no HFA.
    fn desc(size: u32, fields: &[FlatField]) -> AggDesc {
        AggDesc {
            size,
            align: 8,
            member_align: 8,
            fields: fields.to_vec(),
            homogeneous: None,
            kind: AggKind::Composite,
        }
    }

    /// [`desc`] for a homogeneous aggregate of `count` elements the kind
    /// and width of the first field.
    fn hfa(size: u32, fields: &[FlatField], kind: ScalarKind, count: u32) -> AggDesc {
        let width = fields[0].size;
        AggDesc {
            homogeneous: Some(HomogeneousAggregate::new(kind, width, count).expect("homogeneous")),
            ..desc(size, fields)
        }
    }

    fn sysv() -> Abi {
        Target::LinuxX64.abi()
    }
    fn aapcs() -> Abi {
        Target::LinuxAarch64.abi()
    }
    fn win64() -> Abi {
        Target::WindowsX64.abi()
    }

    // ---- System V ----

    #[test]
    fn sysv_two_ints_one_int_eightbyte() {
        // struct { int a, b; } -> 8 bytes, one INTEGER eightbyte.
        let f = [ff(0, 4, ScalarKind::Int), ff(4, 4, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(8, &f), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
    }

    #[test]
    fn sysv_two_doubles_two_sse() {
        // struct { double x, y; } -> 16 bytes, two SSE eightbytes.
        let f = [ff(0, 8, ScalarKind::F64), ff(8, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&desc(16, &f), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Sse, RegClass::Sse])
        );
    }

    #[test]
    fn sysv_mixed_double_then_int() {
        // struct { double d; int i; } -> 16 bytes: SSE, INTEGER.
        let f = [ff(0, 8, ScalarKind::F64), ff(8, 4, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(16, &f), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Sse, RegClass::Integer])
        );
    }

    #[test]
    fn sysv_int_and_float_in_first_eightbyte_is_integer() {
        // struct { int i; float f; } -> 8 bytes, one eightbyte
        // holding both an int and a float -> INTEGER.
        let f = [ff(0, 4, ScalarKind::Int), ff(4, 4, ScalarKind::F32)];
        assert_eq!(
            classify_aggregate(&desc(8, &f), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
    }

    #[test]
    fn sysv_two_floats_one_sse_eightbyte() {
        // struct { float a, b; } -> 8 bytes, one SSE eightbyte.
        let f = [ff(0, 4, ScalarKind::F32), ff(4, 4, ScalarKind::F32)];
        assert_eq!(
            classify_aggregate(&desc(8, &f), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Sse])
        );
    }

    #[test]
    fn sysv_over_16_arg_is_stack_return_is_indirect() {
        let f = [
            ff(0, 8, ScalarKind::Int),
            ff(8, 8, ScalarKind::Int),
            ff(16, 8, ScalarKind::Int),
        ];
        assert_eq!(
            classify_aggregate(&desc(24, &f), sysv(), false),
            AggClass::ByStack
        );
        assert_eq!(
            classify_aggregate(&desc(24, &f), sysv(), true),
            AggClass::ReturnIndirect
        );
    }

    /// An eightbyte no field overlaps is NO_CLASS and takes no register:
    /// `struct __attribute__((aligned(16))) { double d; }` is one SSE
    /// register, and a NO_CLASS eightbyte ahead of a field keeps the field's
    /// offset.
    #[test]
    fn sysv_padding_eightbyte_takes_no_register() {
        for (kind, class) in [
            (ScalarKind::F64, RegClass::Sse),
            (ScalarKind::Int, RegClass::Integer),
        ] {
            for is_return in [false, true] {
                assert_eq!(
                    classify_aggregate(&desc(16, &[ff(0, 8, kind)]), sysv(), is_return),
                    AggClass::Regs(alloc::vec![class])
                );
            }
        }
        let high = [ff(8, 8, ScalarKind::F64)];
        let AggClass::Regs(classes) = classify_aggregate(&desc(16, &high), sysv(), false) else {
            panic!("in registers")
        };
        assert_eq!(classes, [RegClass::NoClass, RegClass::Sse]);
        assert_eq!(
            register_slots(&classes).collect::<alloc::vec::Vec<_>>(),
            [(RegClass::Sse, 8)]
        );
        let parts = register_parts(&desc(16, &high), sysv(), true).expect("one register");
        assert_eq!(
            parts
                .iter()
                .map(|p| (p.class, p.offset, p.fields.len()))
                .collect::<alloc::vec::Vec<_>>(),
            [(RegClass::Sse, 8, 1)]
        );
    }

    /// A field off its natural alignment makes the aggregate MEMORY class
    /// both ways -- `int` at offset 1 of a packed struct -- unless it is a
    /// bit-field, whose bytes no alignment binds; aligned fields in a packed
    /// struct keep their classes.
    #[test]
    fn sysv_misaligned_field_is_memory_class() {
        let packed = [ff(0, 1, ScalarKind::Int), ff(1, 4, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(5, &packed), sysv(), false),
            AggClass::ByStack
        );
        assert_eq!(
            classify_aggregate(&desc(5, &packed), sysv(), true),
            AggClass::ReturnIndirect
        );
        let double = [ff(0, 1, ScalarKind::Int), ff(1, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&desc(9, &double), sysv(), false),
            AggClass::ByStack
        );
        let bits = [
            ff(0, 1, ScalarKind::Int),
            FlatField {
                align: 1,
                ..ff(1, 2, ScalarKind::Int)
            },
        ];
        assert_eq!(
            classify_aggregate(&desc(3, &bits), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
        let aligned = [ff(0, 4, ScalarKind::Int), ff(4, 4, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(8, &aligned), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
        // AAPCS64 has no such rule.
        assert_eq!(
            classify_aggregate(&desc(5, &packed), aapcs(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
    }

    /// The overlapping members of a union merge per eightbyte: two doubles
    /// are one SSE eightbyte, a 16-byte vector beside a double one whole
    /// vector register (SSE + SSEUP), four floats beside the vector two SSE
    /// eightbytes, and an integer member makes its eightbyte INTEGER.
    #[test]
    fn sysv_union_members_merge_per_eightbyte() {
        let two_doubles = [ff(0, 8, ScalarKind::F64), ff(0, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&desc(8, &two_doubles), sysv(), true),
            AggClass::Regs(alloc::vec![RegClass::Sse])
        );
        let vector_double = [ff(0, 16, ScalarKind::Vector), ff(0, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&desc(16, &vector_double), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Vector])
        );
        let mut floats_vector: alloc::vec::Vec<FlatField> =
            (0..4).map(|i| ff(4 * i, 4, ScalarKind::F32)).collect();
        floats_vector.push(ff(0, 16, ScalarKind::Vector));
        assert_eq!(
            classify_aggregate(&desc(16, &floats_vector), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Sse, RegClass::Sse])
        );
        let double_long = [ff(0, 8, ScalarKind::F64), ff(0, 8, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(8, &double_long), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
    }

    #[test]
    fn sysv_long_double_is_memory_as_argument_and_st0_as_return() {
        // `long double`, bare or as a struct's only member: X87 + X87UP.
        let f = [ff(0, 16, ScalarKind::F80)];
        assert_eq!(
            classify_aggregate(&desc(16, &f), sysv(), false),
            AggClass::ByStack
        );
        assert_eq!(
            classify_aggregate(&desc(16, &f), sysv(), true),
            AggClass::Regs(alloc::vec![RegClass::X87])
        );
        // A union with a `double`: the eightbyte merges X87 and SSE to
        // MEMORY, returned through the hidden pointer.
        let u = [ff(0, 16, ScalarKind::F80), ff(0, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&desc(16, &u), sysv(), true),
            AggClass::ReturnIndirect
        );
        // Two members exceed two eightbytes with no SSE first: MEMORY.
        let two = [ff(0, 16, ScalarKind::F80), ff(16, 16, ScalarKind::F80)];
        assert_eq!(
            classify_aggregate(&desc(32, &two), sysv(), true),
            AggClass::ReturnIndirect
        );
    }

    /// Overlapping x87 members merge to the same X87 + X87UP pair, so
    /// `union { long double a, b; }` returns in st(0) and is passed in
    /// memory. An integer member takes the low eightbyte INTEGER, which
    /// leaves X87UP after something other than X87: MEMORY both ways.
    #[test]
    fn sysv_union_of_long_doubles_returns_in_st0() {
        let u = [ff(0, 16, ScalarKind::F80), ff(0, 16, ScalarKind::F80)];
        assert_eq!(
            classify_aggregate(&desc(16, &u), sysv(), true),
            AggClass::Regs(alloc::vec![RegClass::X87])
        );
        assert_eq!(
            classify_aggregate(&desc(16, &u), sysv(), false),
            AggClass::ByStack
        );
        let with_long = [ff(0, 16, ScalarKind::F80), ff(0, 8, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(16, &with_long), sysv(), true),
            AggClass::ReturnIndirect
        );
        assert_eq!(
            classify_aggregate(&desc(16, &with_long), sysv(), false),
            AggClass::ByStack
        );
    }

    // ---- AAPCS64 ----

    #[test]
    fn aapcs_hfa_four_floats() {
        let f = [
            ff(0, 4, ScalarKind::F32),
            ff(4, 4, ScalarKind::F32),
            ff(8, 4, ScalarKind::F32),
            ff(12, 4, ScalarKind::F32),
        ];
        assert_eq!(
            classify_aggregate(&hfa(16, &f, ScalarKind::F32, 4), aapcs(), false),
            AggClass::Regs(alloc::vec![RegClass::Sse; 4])
        );
    }

    #[test]
    fn aapcs_hfa_two_doubles() {
        let f = [ff(0, 8, ScalarKind::F64), ff(8, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&hfa(16, &f, ScalarKind::F64, 2), aapcs(), true),
            AggClass::Regs(alloc::vec![RegClass::Sse, RegClass::Sse])
        );
    }

    /// The registers follow the HFA's elements, not its leaves: the two
    /// members of `union { double a, b; }` overlap in one element.
    #[test]
    fn aapcs_union_hfa_takes_a_register_per_element() {
        let f = [ff(0, 8, ScalarKind::F64), ff(0, 8, ScalarKind::F64)];
        let u = hfa(8, &f, ScalarKind::F64, 1);
        for is_return in [false, true] {
            assert_eq!(
                classify_aggregate(&u, aapcs(), is_return),
                AggClass::Regs(alloc::vec![RegClass::Sse])
            );
        }
        assert_eq!(fp_member_layout(&u, true), Some(alloc::vec![(0, 8)]));
        let parts = register_parts(&u, aapcs(), true).expect("one register");
        assert_eq!(
            parts
                .iter()
                .map(|p| (p.class, p.offset, p.width, p.fields.len()))
                .collect::<alloc::vec::Vec<_>>(),
            [(RegClass::Sse, 0, 8, 2)]
        );
    }

    #[test]
    fn aapcs_long_double_hfa_takes_whole_vector_registers() {
        // `long double`, bare or as a struct's only member: one quad.
        let one = [ff(0, 16, ScalarKind::F128)];
        assert_eq!(
            classify_aggregate(&hfa(16, &one, ScalarKind::F128, 1), aapcs(), false),
            AggClass::Regs(alloc::vec![RegClass::Vector])
        );
        let four = [
            ff(0, 16, ScalarKind::F128),
            ff(16, 16, ScalarKind::F128),
            ff(32, 16, ScalarKind::F128),
            ff(48, 16, ScalarKind::F128),
        ];
        assert_eq!(
            classify_aggregate(&hfa(64, &four, ScalarKind::F128, 4), aapcs(), true),
            AggClass::Regs(alloc::vec![RegClass::Vector; 4])
        );
        // Beside a `double` it is no HFA: the 32-byte composite goes by
        // reference.
        let mixed = [ff(0, 16, ScalarKind::F128), ff(16, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&desc(32, &mixed), aapcs(), false),
            AggClass::ByRef
        );
    }

    #[test]
    fn aapcs_mixed_fp_not_hfa_uses_gprs() {
        // struct { float f; double d; } -> not homogeneous -> 16B
        // composite in two GPRs.
        let f = [ff(0, 4, ScalarKind::F32), ff(8, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&desc(16, &f), aapcs(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer, RegClass::Integer])
        );
    }

    #[test]
    fn aapcs_small_int_struct_one_gpr() {
        let f = [ff(0, 4, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(4, &f), aapcs(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
    }

    #[test]
    fn aapcs_over_16_arg_byref_return_indirect() {
        let f = [
            ff(0, 8, ScalarKind::Int),
            ff(8, 8, ScalarKind::Int),
            ff(16, 8, ScalarKind::Int),
        ];
        assert_eq!(
            classify_aggregate(&desc(24, &f), aapcs(), false),
            AggClass::ByRef
        );
        assert_eq!(
            classify_aggregate(&desc(24, &f), aapcs(), true),
            AggClass::ReturnIndirect
        );
    }

    #[test]
    fn aapcs_five_floats_not_hfa() {
        // 5 members exceeds the HFA limit of 4 -> 20B -> by ref / indirect.
        assert_eq!(HomogeneousAggregate::new(ScalarKind::F32, 4, 5), None);
        assert_eq!(HomogeneousAggregate::new(ScalarKind::F64, 8, 0), None);
        let f: alloc::vec::Vec<FlatField> = (0..5).map(|i| ff(i * 4, 4, ScalarKind::F32)).collect();
        assert_eq!(
            classify_aggregate(&desc(20, &f), aapcs(), false),
            AggClass::ByRef
        );
    }

    // ---- vectors ----

    fn vec(size: u32) -> [FlatField; 1] {
        [ff(0, size, ScalarKind::Vector)]
    }

    #[test]
    fn sysv_vector16_is_one_whole_vector_register() {
        // psABI 3.2.3: SSE + SSEUP, one xmm across its full width.
        assert_eq!(
            classify_aggregate(&desc(16, &vec(16)), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Vector])
        );
        assert_eq!(
            classify_aggregate(&desc(16, &vec(16)), sysv(), true),
            AggClass::Regs(alloc::vec![RegClass::Vector])
        );
    }

    #[test]
    fn aapcs_vector16_is_one_whole_vector_register() {
        // AAPCS64 6.4.2 C.1: a 128-bit Short Vector in v[NSRN].
        assert_eq!(
            classify_aggregate(&desc(16, &vec(16)), aapcs(), false),
            AggClass::Regs(alloc::vec![RegClass::Vector])
        );
        assert_eq!(
            classify_aggregate(&desc(16, &vec(16)), aapcs(), true),
            AggClass::Regs(alloc::vec![RegClass::Vector])
        );
    }

    #[test]
    fn vector8_is_a_single_sse_eightbyte() {
        // The 64-bit form fits the low half of a vector register, which
        // is the plain SSE slot on both ABIs.
        for abi in [sysv(), aapcs()] {
            assert_eq!(
                classify_aggregate(&desc(8, &vec(8)), abi, false),
                AggClass::Regs(alloc::vec![RegClass::Sse])
            );
        }
    }

    #[test]
    fn only_named_widths_flatten_to_a_vector_leaf() {
        // The flattening keeps a vector whole exactly where a calling
        // convention has a rule for it. Below 64 bits neither does, so a
        // 4-byte vector reaches the classifier as its lanes and takes a
        // general-purpose register; above 128 bits only x86-64 has one, for
        // 256 bits, and the size rules send any other vector to memory.
        for target in [Target::LinuxX64, Target::WindowsX64, Target::LinuxAarch64] {
            let named = [4, 8, 16, 32, 64].map(|width| is_abi_vector_width(width, target));
            assert_eq!(named, [false, true, true, target.is_x86_64(), false]);
        }
        let lanes: alloc::vec::Vec<FlatField> = (0..4).map(|i| ff(i, 1, ScalarKind::Int)).collect();
        for abi in [sysv(), aapcs()] {
            assert_eq!(
                classify_aggregate(&desc(4, &lanes), abi, false),
                AggClass::Regs(alloc::vec![RegClass::Integer])
            );
        }
    }

    #[test]
    fn sysv_single_fp_vector_is_memory_class() {
        // `float` / `double` with a `vector_size` of its own width, bare or
        // beside a `float`: System V MEMORY. AAPCS64 keeps the 4-byte one a
        // composite in a general-purpose register, and Win64 goes by size.
        let single = |kind, size| FlatField {
            no_class: true,
            ..ff(0, size, kind)
        };
        let f1 = [single(ScalarKind::F32, 4)];
        let d1 = [single(ScalarKind::Vector, 8)];
        let with_float = [single(ScalarKind::F32, 4), ff(4, 4, ScalarKind::F32)];
        for (size, fields) in [(4, &f1[..]), (8, &d1[..]), (8, &with_float[..])] {
            assert_eq!(
                classify_aggregate(&desc(size, fields), sysv(), false),
                AggClass::ByStack
            );
            assert_eq!(
                classify_aggregate(&desc(size, fields), sysv(), true),
                AggClass::ReturnIndirect
            );
        }
        for abi in [aapcs(), win64()] {
            assert_eq!(
                classify_aggregate(&desc(4, &f1), abi, false),
                AggClass::Regs(alloc::vec![RegClass::Integer])
            );
        }
    }

    #[test]
    fn aapcs64_narrow_vectors_return_in_a_simd_register() {
        // A bare vector narrower than 8 bytes passes as a 32-bit integer and
        // returns in v0: a `float` or a single element as its bytes in the
        // low bytes, several integer elements widened to equal lanes of d0.
        // A struct holding one keeps the general registers.
        let lane = FlatField {
            no_class: true,
            ..ff(0, 4, ScalarKind::F32)
        };
        let lanes = |n: u32, w: u32| -> alloc::vec::Vec<FlatField> {
            (0..n).map(|i| ff(i * w, w, ScalarKind::Int)).collect()
        };
        let bare = |fields: &[FlatField]| AggDesc {
            kind: AggKind::Vector,
            ..desc(fields.iter().map(|f| f.size).sum(), fields)
        };
        // (element count, element bytes, widened (element, lane) bytes); no
        // count is the `float` vector.
        let cases = [
            (0, 4, None),
            (1, 4, None),
            (1, 2, None),
            (1, 1, None),
            (2, 2, Some((2, 4))),
            (4, 1, Some((1, 2))),
            (2, 1, Some((1, 4))),
        ];
        for &(n, w, widened) in &cases {
            let fields = if n == 0 {
                alloc::vec![lane]
            } else {
                lanes(n, w)
            };
            let d = bare(&fields);
            assert_eq!(
                classify_aggregate(&d, aapcs(), false),
                AggClass::Regs(alloc::vec![RegClass::Integer])
            );
            assert_eq!(
                classify_aggregate(&d, aapcs(), true),
                AggClass::Regs(alloc::vec![RegClass::Sse])
            );
            assert_eq!(fp_member_layout(&d, true), Some(alloc::vec![(0, d.size)]));
            assert_eq!(fp_member_layout(&d, false), None);
            assert_eq!(narrow_vector_lanes(&d), widened, "{} bytes", d.size);
        }
        let held = desc(4, &[lane]);
        assert_eq!(
            classify_aggregate(&held, aapcs(), true),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
        assert_eq!(fp_member_layout(&held, true), None);
        assert_eq!(
            classify_aggregate(&bare(&[lane]), sysv(), true),
            AggClass::ReturnIndirect
        );
    }

    #[test]
    fn a_32_byte_vector_is_one_ymm_register_on_system_v() {
        // System V passes and returns a 32-byte vector whole in a ymm
        // register under AVX, which the x86-64 baseline has; a structure of
        // the same bytes stays MEMORY. AAPCS64 has no such register and
        // passes the composite by reference.
        let lanes: alloc::vec::Vec<FlatField> =
            (0..32).map(|i| ff(i, 1, ScalarKind::Int)).collect();
        let vector = AggDesc {
            kind: AggKind::Vector,
            ..desc(32, &lanes)
        };
        for is_return in [false, true] {
            assert_eq!(
                classify_aggregate(&vector, sysv(), is_return),
                AggClass::Regs(alloc::vec![RegClass::Vector256])
            );
        }
        assert_eq!(classify_aggregate(&vector, aapcs(), false), AggClass::ByRef);
        // A structure or union whose only member is the vector is the
        // vector: the flattening keeps it one field.
        let wrapper = desc(32, &[ff(0, 32, ScalarKind::Vector)]);
        for is_return in [false, true] {
            assert_eq!(
                classify_aggregate(&wrapper, sysv(), is_return),
                AggClass::Regs(alloc::vec![RegClass::Vector256])
            );
        }
        assert_eq!(
            classify_aggregate(&desc(32, &lanes), sysv(), false),
            AggClass::ByStack
        );
        assert_eq!(
            classify_aggregate(&desc(32, &lanes), aapcs(), false),
            AggClass::ByRef
        );
        for abi in [sysv(), aapcs()] {
            assert_eq!(
                classify_aggregate(&desc(32, &lanes), abi, true),
                AggClass::ReturnIndirect
            );
        }
    }

    #[test]
    fn a_union_with_a_32_byte_vector_is_one_ymm_register_on_system_v() {
        // 3.2.3 rule 5: SSE and three SSEUP eightbytes, which other members
        // keep where their eightbytes have the classes of the vector's.
        let vector = ff(0, 32, ScalarKind::Vector);
        let class = |fields: &[FlatField], is_return| {
            classify_aggregate(&desc(32, fields), sysv(), is_return)
        };
        let (double, float) = (ff(0, 8, ScalarKind::F64), ff(0, 4, ScalarKind::F32));
        for other in [vector, ff(0, 16, ScalarKind::Vector), double, float] {
            for is_return in [false, true] {
                let found = class(&[vector, other], is_return);
                let whole = AggClass::Regs(alloc::vec![RegClass::Vector256]);
                assert_eq!(found, whole, "{other:?}");
            }
        }
        // SSEUP beside SSE is SSE, and beside INTEGER it is INTEGER.
        let upper = ff(8, 8, ScalarKind::F64);
        for other in [upper, ff(0, 4, ScalarKind::Int), ff(24, 8, ScalarKind::Int)] {
            assert_eq!(class(&[vector, other], false), AggClass::ByStack);
            assert_eq!(class(&[vector, other], true), AggClass::ReturnIndirect);
        }
        let halves = [
            ff(0, 16, ScalarKind::Vector),
            ff(16, 16, ScalarKind::Vector),
        ];
        assert_eq!(class(&halves, true), AggClass::ReturnIndirect);
    }

    #[test]
    fn a_vector_member_makes_its_eightbyte_sse() {
        // System V classes the eightbyte a 64-bit vector occupies SSE and
        // the one holding the trailing `int` INTEGER, in either order:
        // `struct { u8x8 v; int i; }` passes in xmm0 and rdi.
        let f = [ff(0, 8, ScalarKind::Vector), ff(8, 4, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(16, &f), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Sse, RegClass::Integer])
        );
        let g = [ff(0, 4, ScalarKind::Int), ff(8, 8, ScalarKind::Vector)];
        assert_eq!(
            classify_aggregate(&desc(16, &g), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer, RegClass::Sse])
        );
        // Two of them are two SSE eightbytes.
        let h = [ff(0, 8, ScalarKind::Vector), ff(8, 8, ScalarKind::Vector)];
        assert_eq!(
            classify_aggregate(&desc(16, &h), sysv(), false),
            AggClass::Regs(alloc::vec![RegClass::Sse, RegClass::Sse])
        );
        // AAPCS64 makes the pair a homogeneous short-vector aggregate: one
        // SIMD register per vector.
        assert_eq!(
            classify_aggregate(&hfa(16, &h, ScalarKind::Vector, 2), aapcs(), false),
            AggClass::Regs(alloc::vec![RegClass::Sse, RegClass::Sse])
        );
    }

    #[test]
    fn vector_with_another_member_is_a_plain_composite() {
        // `struct { u8x16 v; int i; }` is 32 bytes and not one vector, so
        // the composite rules apply.
        let f = [ff(0, 16, ScalarKind::Vector), ff(16, 4, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(32, &f), sysv(), false),
            AggClass::ByStack
        );
        assert_eq!(
            classify_aggregate(&desc(32, &f), aapcs(), false),
            AggClass::ByRef
        );
    }

    #[test]
    fn wide_values_by_reference_on_win64() {
        // Win64 passes a 16-byte value by an implicit reference whatever
        // its type; only 1, 2, 4 and 8 bytes ride a register. The results
        // `__m128`, `__int128`, and `__m256` are in xmm0 or ymm0, and a
        // structure of one through the hidden pointer as any structure of its
        // size. TODO: `__m512` in zmm0.
        for (kind, size, register) in [
            (AggKind::Composite, 16, None),
            (AggKind::Vector, 16, Some(RegClass::Vector)),
            (AggKind::Int128, 16, Some(RegClass::Vector)),
            (AggKind::Composite, 32, None),
            (AggKind::Vector, 32, Some(RegClass::Vector256)),
            (AggKind::Vector, 64, None),
        ] {
            let d = AggDesc {
                kind,
                ..desc(size, &vec(size))
            };
            let result =
                register.map_or(AggClass::ReturnIndirect, |r| AggClass::Regs(alloc::vec![r]));
            assert_eq!(classify_aggregate(&d, win64(), false), AggClass::ByRef);
            assert_eq!(classify_aggregate(&d, win64(), true), result, "{kind:?}");
        }
        assert_eq!(
            classify_aggregate(&desc(8, &vec(8)), win64(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
    }

    #[test]
    fn vector_width_decides_the_homogeneous_base() {
        // A 64- or 128-bit vector is a base type (HVA); a vector of any
        // other width is not.
        for (width, base) in [(4, false), (8, true), (16, true), (32, false)] {
            assert_eq!(
                HomogeneousAggregate::is_base(ScalarKind::Vector, width),
                base
            );
        }
        let two = [
            ff(0, 16, ScalarKind::Vector),
            ff(16, 16, ScalarKind::Vector),
        ];
        let hva = hfa(32, &two, ScalarKind::Vector, 2);
        assert_eq!(
            classify_aggregate(&hva, aapcs(), true),
            AggClass::Regs(alloc::vec![RegClass::Vector; 2])
        );
        assert_eq!(
            fp_member_layout(&hva, true),
            Some(alloc::vec![(0, 16), (16, 16)])
        );
        // The SIMD-slot layout covers a sole vector as one whole slot.
        assert_eq!(
            fp_member_layout(&desc(16, &vec(16)), true),
            Some(alloc::vec![(0, 16)])
        );
        assert_eq!(
            fp_member_layout(&desc(8, &vec(8)), true),
            Some(alloc::vec![(0, 8)])
        );
        assert_eq!(fp_member_layout(&desc(4, &vec(4)), true), None);
        // An HFA still reports its members.
        let f = [ff(0, 8, ScalarKind::F64), ff(8, 8, ScalarKind::F64)];
        assert_eq!(
            fp_member_layout(&hfa(16, &f, ScalarKind::F64, 2), true),
            Some(alloc::vec![(0, 8), (8, 8)])
        );
    }

    #[test]
    fn vector_slot_is_sixteen_bytes_wide() {
        assert_eq!(RegClass::Vector.width(), 16);
        assert_eq!(RegClass::Sse.width(), 8);
        assert_eq!(RegClass::Integer.width(), 8);
    }

    // ---- Win64 ----

    #[test]
    fn win64_size8_in_one_gpr() {
        let f = [ff(0, 4, ScalarKind::Int), ff(4, 4, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(8, &f), win64(), false),
            AggClass::Regs(alloc::vec![RegClass::Integer])
        );
    }

    #[test]
    fn win64_double_pair_still_one_gpr_or_indirect() {
        // Win64 has no HFA: a 16-byte struct goes by reference
        // (argument) / hidden pointer (return) even if all-FP.
        let f = [ff(0, 8, ScalarKind::F64), ff(8, 8, ScalarKind::F64)];
        assert_eq!(
            classify_aggregate(&desc(16, &f), win64(), false),
            AggClass::ByRef
        );
        assert_eq!(
            classify_aggregate(&desc(16, &f), win64(), true),
            AggClass::ReturnIndirect
        );
    }

    #[test]
    fn win64_size3_by_ref() {
        let f = [ff(0, 1, ScalarKind::Int), ff(1, 2, ScalarKind::Int)];
        assert_eq!(
            classify_aggregate(&desc(3, &f), win64(), false),
            AggClass::ByRef
        );
    }

    /// The parts of a `struct { long a, b; }` on either ABI are its two
    /// eightbytes, an HFA's its members on AAPCS64 and its SSE eightbytes
    /// on System V, a 12-byte aggregate's tail is a 4-byte part, a
    /// one-eightbyte aggregate holds both of its `int`s in one part, and a
    /// vector or a memory-class aggregate has none.
    #[test]
    fn register_parts_follow_the_class_layout() {
        let two_longs = [ff(0, 8, ScalarKind::Int), ff(8, 8, ScalarKind::Int)];
        for abi in [sysv(), aapcs()] {
            let parts = register_parts(&desc(16, &two_longs), abi, false).expect("in registers");
            assert_eq!(
                parts
                    .iter()
                    .map(|p| (p.class, p.offset, p.width, p.fields.len()))
                    .collect::<alloc::vec::Vec<_>>(),
                [(RegClass::Integer, 0, 8, 1), (RegClass::Integer, 8, 8, 1)]
            );
        }
        let two_doubles = [ff(0, 8, ScalarKind::F64), ff(8, 8, ScalarKind::F64)];
        for (d, abi) in [
            (desc(16, &two_doubles), sysv()),
            (hfa(16, &two_doubles, ScalarKind::F64, 2), aapcs()),
        ] {
            let parts = register_parts(&d, abi, true).expect("in registers");
            assert!(
                parts
                    .iter()
                    .all(|p| p.class == RegClass::Sse && p.fields.len() == 1)
            );
        }
        let three_floats = [
            ff(0, 4, ScalarKind::F32),
            ff(4, 4, ScalarKind::F32),
            ff(8, 4, ScalarKind::F32),
        ];
        let parts = register_parts(&hfa(12, &three_floats, ScalarKind::F32, 3), aapcs(), false)
            .expect("an HFA");
        assert_eq!(
            parts
                .iter()
                .map(|p| (p.offset, p.width))
                .collect::<alloc::vec::Vec<_>>(),
            [(0, 4), (4, 4), (8, 4)]
        );
        let sse =
            register_parts(&desc(12, &three_floats), sysv(), false).expect("two SSE eightbytes");
        assert_eq!(
            sse.iter()
                .map(|p| (p.class, p.offset, p.width, p.fields.len()))
                .collect::<alloc::vec::Vec<_>>(),
            [(RegClass::Sse, 0, 8, 2), (RegClass::Sse, 8, 4, 1)]
        );
        let long_int = [ff(0, 8, ScalarKind::Int), ff(8, 4, ScalarKind::Int)];
        let parts = register_parts(&desc(12, &long_int), sysv(), false).expect("in registers");
        assert_eq!(
            (parts[1].offset, parts[1].width, parts[1].fields.len()),
            (8, 4, 1)
        );
        let two_ints = [ff(0, 4, ScalarKind::Int), ff(4, 4, ScalarKind::Int)];
        for abi in [sysv(), aapcs(), win64()] {
            let parts = register_parts(&desc(8, &two_ints), abi, false).expect("one register");
            assert_eq!((parts.len(), parts[0].fields.len()), (1, 2));
        }
        let vector = register_parts(&desc(16, &[ff(0, 16, ScalarKind::Vector)]), sysv(), false)
            .expect("one vector register");
        assert_eq!(
            (vector.len(), vector[0].class, vector[0].width),
            (1, RegClass::Vector, 16)
        );
        let big = [
            ff(0, 8, ScalarKind::Int),
            ff(8, 8, ScalarKind::Int),
            ff(16, 8, ScalarKind::Int),
        ];
        assert!(register_parts(&desc(24, &big), sysv(), false).is_none());
        assert!(register_parts(&desc(24, &big), aapcs(), true).is_none());
        assert!(register_parts(&desc(12, &long_int), win64(), false).is_none());
    }
}
