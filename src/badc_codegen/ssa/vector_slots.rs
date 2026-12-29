//! Whole-object vector slots as values. A two-cell object accessed whole --
//! 16-byte copies and zero fills, `V128` loads and stores, 16-byte SIMD asm
//! operands -- or by lane at an offset aligned to the lane's width becomes
//! `V128` slot accesses for mem2reg to promote, each lane access a
//! `VecExtract` or `VecInsert` of the slot's vector; a four- or eight-cell
//! one met by `V256` or `V512` accesses becomes one the same way at its
//! width, provided something reads it and it meets a SIMD operand or a
//! vector ABI piece directly or through whole copies. A one-cell object an
//! 8-byte SIMD operand -- of an asm or a SIMD instruction -- meets becomes
//! `F64` accesses the same way
//! ([`cell_slots`]). An asm output keeps its address for `asm_outputs`,
//! which makes it a value stored to the slot.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::super::ir::{
    AsmBlock, AsmConstraint, AsmSeg, BinOp, FunctionSsa, Inst, LoadKind, StoreKind, Terminator,
    ValueId, VecBits,
};
use super::operands::Readers;
use super::tape::{At, Insertion, insert};

/// One rewritten access, by its tape index before the rewrite.
enum Edit {
    /// A lane read: the slot's vector loaded and the lane extracted.
    LaneLoad {
        at: ValueId,
        base: i64,
        byte: u8,
        kind: LoadKind,
    },
    /// A lane write: the slot's vector loaded, the lane inserted, the
    /// vector stored back.
    LaneStore {
        at: ValueId,
        base: i64,
        byte: u8,
        kind: StoreKind,
    },
    Addr {
        at: ValueId,
    },
    Load {
        at: ValueId,
        off: i64,
    },
    Store {
        at: ValueId,
        off: i64,
    },
    /// A whole copy; `align` is the copy's, which the access to the side
    /// in memory keeps (zero when it is the vector's own).
    Copy {
        at: ValueId,
        src: Side,
        dst: Side,
        align: u8,
    },
    Zero {
        at: ValueId,
        off: i64,
    },
    Asm {
        at: ValueId,
        inputs: Vec<(usize, i64)>,
    },
}

#[derive(Clone, Copy)]
enum Side {
    Slot(i64),
    Addr(ValueId),
}

/// The whole-object access kinds of a rewritten slot and its size in
/// 8-byte cells.
#[derive(Clone, Copy)]
struct Whole {
    load: LoadKind,
    store: StoreKind,
    cells: i64,
}

const QUAD: Whole = Whole {
    load: LoadKind::V128,
    store: StoreKind::V128,
    cells: 2,
};

/// The AVX and AVX-512 widths; only code built for them accesses a slot
/// at these kinds, which selects it.
const WIDE: [Whole; 2] = [
    Whole {
        load: LoadKind::V256,
        store: StoreKind::V256,
        cells: 4,
    },
    Whole {
        load: LoadKind::V512,
        store: StoreKind::V512,
        cells: 8,
    },
];

const DOUBLE: Whole = Whole {
    load: LoadKind::F64,
    store: StoreKind::F64,
    cells: 1,
};

/// The byte width of a scalar lane access of `kind`, `None` for the wide and
/// long-double kinds.
fn lane_load_bytes(kind: LoadKind) -> Option<u8> {
    match kind {
        LoadKind::F32 => Some(4),
        LoadKind::F64 => Some(8),
        k => k.int_bytes(),
    }
}

fn lane_store_bytes(kind: StoreKind) -> Option<u8> {
    match kind {
        StoreKind::I8 => Some(1),
        StoreKind::I16 => Some(2),
        StoreKind::I32 | StoreKind::F32 => Some(4),
        StoreKind::I64 | StoreKind::F64 => Some(8),
        _ => None,
    }
}

/// The low half of a 16-byte vector `inst` completes: `inst` inserts the
/// high 8 bytes over a low 8-byte insert nothing else reads, so the vector
/// under that low insert is overwritten everywhere.
pub(crate) fn pair_low(func: &FunctionSsa, uses: &[u32], inst: &Inst) -> Option<ValueId> {
    let half = |kind: StoreKind| matches!(kind, StoreKind::F64 | StoreKind::I64);
    let &Inst::VecInsert {
        vec: low,
        off: 8,
        kind,
        bytes: 16,
        ..
    } = inst
    else {
        return None;
    };
    let low = through_copy(func, uses, low);
    match func.insts.get(low as usize)? {
        &Inst::VecInsert {
            off: 0,
            kind: k,
            bytes: 16,
            ..
        } if half(kind) && half(k) && uses.get(low as usize) == Some(&1) => Some(low),
        _ => None,
    }
}

/// The value a register copy `v` that nothing else reads takes, else `v`.
fn through_copy(func: &FunctionSsa, uses: &[u32], v: ValueId) -> ValueId {
    match func.insts.get(v as usize) {
        Some(&Inst::Copy { value, .. }) if uses.get(v as usize) == Some(&1) => value,
        _ => v,
    }
}

/// The bottom of a run of lane or 128-bit part inserts that `inst` tops and
/// that writes every byte of its vector, each insert below `inst` read by
/// the next alone: the vector under that bottom insert is overwritten
/// everywhere. A run is followed through a bounded number of inserts.
pub(crate) fn covered_bottom(func: &FunctionSsa, uses: &[u32], inst: &Inst) -> Option<ValueId> {
    let &Inst::VecInsert {
        vec,
        off,
        kind,
        bytes,
        ..
    } = inst
    else {
        return None;
    };
    let full = match bytes {
        64 => u64::MAX,
        n if n < 64 => (1u64 << n) - 1,
        _ => return None,
    };
    let width = |kind| match kind {
        StoreKind::V128 => Some(16),
        k => lane_store_bytes(k),
    };
    let lanes = |off: u8, kind| width(kind).map(|n| ((1u64 << n) - 1) << off);
    let mut covered = lanes(off, kind)?;
    let mut below = through_copy(func, uses, vec);
    for _ in 0..256 {
        let &Inst::VecInsert {
            vec,
            off,
            kind,
            bytes: b,
            ..
        } = func.insts.get(below as usize)?
        else {
            return None;
        };
        if b != bytes || uses.get(below as usize) != Some(&1) {
            return None;
        }
        covered |= lanes(off, kind)?;
        if covered == full {
            return Some(below);
        }
        below = through_copy(func, uses, vec);
    }
    None
}

/// [`run_for_target`] with 8-byte vector cells promoted.
#[cfg(test)]
pub(crate) fn run(func: &mut FunctionSsa) -> BTreeSet<i64> {
    run_for_target(func, true)
}

/// Rewrite the eligible slots of `func`; returns them. Without `allow_8byte` no
/// 8-byte `F64` vector cell is promoted, for a SIMD instruction set that is
/// 128-bit only.
pub(crate) fn run_for_target(func: &mut FunctionSsa, allow_8byte: bool) -> BTreeSet<i64> {
    if !applies(func) {
        return BTreeSet::new();
    }
    let mut slots = BTreeSet::new();
    for w in widths(func) {
        let s = eligible(func, false, w);
        if !s.is_empty() {
            rewrite(func, &s, w);
            slots.extend(s);
        }
    }
    if allow_8byte {
        let (cells, int_reads) = cell_slots(func);
        if !cells.is_empty() {
            retype_cells(func, &cells, &int_reads);
            rewrite(func, &cells, DOUBLE);
            slots.extend(cells);
        }
    }
    slots
}

/// Each lane write into a vector wider than 16 bytes as a write into its
/// 128-bit part: the part read out (a `V128` `VecExtract`), the lane
/// inserted into it and the part inserted back. constfold then reads each
/// part through the writes before it, so lane writes into one part chain
/// on that part alone and the vector takes the part once. A lane read
/// above the low part reads the part, which reads of its other lanes share.
pub(crate) fn split_wide_lanes(func: &mut FunctionSsa) {
    split_wide_reads(func);
    let sites: Vec<ValueId> = func
        .blocks
        .iter()
        .flat_map(|b| b.inst_range.clone())
        .filter(|&v| {
            matches!(func.insts[v as usize], Inst::VecInsert { bytes, kind, .. }
                if bytes > 16 && kind != StoreKind::V128)
        })
        .collect();
    if sites.is_empty() {
        return;
    }
    let mut ins: Vec<Insertion> = Vec::with_capacity(2 * sites.len());
    for &v in &sites {
        let Inst::VecInsert {
            vec, off, bytes, ..
        } = func.insts[v as usize]
        else {
            continue;
        };
        let part = off & !15;
        let mut put = |at: At, inst: Inst| {
            ins.push(Insertion {
                at,
                inst,
                is_f32: false,
                copy_of: None,
            })
        };
        put(
            At::Before(v),
            Inst::VecExtract {
                vec,
                off: part,
                kind: LoadKind::V128,
                bytes,
            },
        );
        put(
            At::After(v),
            Inst::VecInsert {
                vec,
                value: v,
                off: part,
                kind: StoreKind::V128,
                bytes,
            },
        );
    }
    let rw = insert(func, &ins);
    // A reader of a split write reads the vector with the part back in.
    let mut whole: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    for (k, &v) in sites.iter().enumerate() {
        let n = rw.remap[v as usize];
        if let Inst::VecInsert {
            vec, off, bytes, ..
        } = &mut func.insts[n as usize]
        {
            *vec = rw.ids[2 * k];
            *off &= 15;
            *bytes = 16;
        }
        whole.insert(n, rw.ids[2 * k + 1]);
    }
    let back: BTreeSet<ValueId> = whole.values().copied().collect();
    let to = |v: &mut ValueId| {
        if let Some(&w) = whole.get(v) {
            *v = w;
        }
    };
    for (i, inst) in func.insts.iter_mut().enumerate() {
        match inst {
            // The part goes back into the vector the write read.
            Inst::VecInsert { vec, .. } if back.contains(&(i as ValueId)) => to(vec),
            _ => inst.for_each_operand_mut(to),
        }
    }
    for b in func.blocks.iter_mut() {
        b.terminator.for_each_operand_mut(to);
    }
}

/// Whether `a` and `b` are one value: the same id, or the same constant,
/// copy, extension or immediate operation of one value, as each element of
/// a compound literal converts its initializer anew; `depth` bounds the
/// operands compared.
fn same_value(func: &FunctionSsa, a: ValueId, b: ValueId, depth: u32) -> bool {
    let same = |x: &ValueId, y: &ValueId| depth > 0 && same_value(func, *x, *y, depth - 1);
    a == b
        || func.marks(a) == func.marks(b)
            && match (&func.insts[a as usize], &func.insts[b as usize]) {
                (Inst::Imm(x), Inst::Imm(y)) => x == y,
                (Inst::Copy { value: x, is_fp: f }, Inst::Copy { value: y, is_fp: g }) => {
                    same(x, y) && f == g
                }
                (
                    Inst::Extend {
                        value: x,
                        kind: k,
                        nsw: n,
                    },
                    Inst::Extend {
                        value: y,
                        kind: l,
                        nsw: m,
                    },
                ) => same(x, y) && k == l && n == m,
                (
                    Inst::BinopI {
                        op: o,
                        lhs: x,
                        rhs_imm: i,
                    },
                    Inst::BinopI {
                        op: p,
                        lhs: y,
                        rhs_imm: j,
                    },
                ) => o == p && same(x, y) && i == j,
                _ => false,
            }
}

fn kind_is_int(kind: StoreKind) -> bool {
    matches!(
        kind,
        StoreKind::I8 | StoreKind::I16 | StoreKind::I32 | StoreKind::I64
    )
}

/// Each chain of lane inserts writing one value into every lane of a vector
/// of at most `max` bytes, as one [`Inst::VecSplat`]; an insert of the
/// chain nothing else reads becomes `Undef`.
pub(crate) fn form_splats(func: &mut FunctionSsa, max: u8) {
    let mut uses = alloc::vec![0u32; func.insts.len()];
    let mut count = |a: ValueId| {
        if let Some(u) = uses.get_mut(a as usize) {
            *u += 1;
        }
    };
    func.insts
        .iter()
        .for_each(|inst| inst.for_each_operand(&mut count));
    for b in &func.blocks {
        b.terminator.for_each_operand(&mut count);
    }
    for i in 0..func.insts.len() {
        let Inst::VecInsert {
            value, kind, bytes, ..
        } = func.insts[i]
        else {
            continue;
        };
        let Some(width) = lane_store_bytes(kind).filter(|&w| w <= bytes && bytes <= max) else {
            continue;
        };
        let lanes = u32::from(bytes / width);
        let all = u64::MAX >> (64 - lanes);
        let (mut seen, mut at) = (0u64, i as ValueId);
        for _ in 0..2 * lanes {
            match func.insts[at as usize] {
                Inst::VecInsert {
                    vec,
                    value: v,
                    off,
                    kind: k,
                    bytes: b,
                } if k == kind && b == bytes && same_value(func, v, value, 3) => {
                    seen |= 1 << (off / width);
                    at = vec;
                }
                _ => break,
            }
            if seen == all {
                let Inst::VecInsert { mut vec, .. } = func.insts[i] else {
                    break;
                };
                // A constant's splat needs no register for the constant.
                func.insts[i] = match func.insts[value as usize] {
                    Inst::Imm(imm) if kind_is_int(kind) => Inst::VecConst {
                        bits: VecBits::splat(imm, kind.bytes()),
                        bytes,
                    },
                    _ => Inst::VecSplat { value, kind, bytes },
                };
                while let Some(u) = uses.get_mut(vec as usize) {
                    *u -= 1;
                    let Inst::VecInsert { vec: next, .. } = func.insts[vec as usize] else {
                        break;
                    };
                    if *u != 0 {
                        break;
                    }
                    func.insts[vec as usize] = Inst::Undef;
                    vec = next;
                }
                break;
            }
        }
    }
}

/// The vector under each run of inserts that writes every byte of it
/// ([`covered_bottom`]) as one of no value, without the phis that only such
/// runs read.
pub(crate) fn drop_covered_vectors(func: &mut FunctionSsa) {
    if !(func.insts.iter()).any(|i| matches!(i, Inst::VecInsert { .. })) {
        return;
    }
    let uses = super::operands::compute_use_counts(func);
    // The counts leave out what an unread insert reads.
    let read = (func.insts.iter().zip(uses.iter())).filter(|&(_, &n)| n > 0);
    let reads_value = |&v: &ValueId| match func.insts[v as usize] {
        Inst::VecInsert { vec, .. } => {
            !matches!(func.insts[vec as usize], Inst::Undef | Inst::Imm(0))
        }
        _ => false,
    };
    let bottoms: BTreeSet<ValueId> = read
        .filter_map(|(inst, _)| covered_bottom(func, &uses, inst))
        .filter(reads_value)
        .collect();
    if bottoms.is_empty() {
        return;
    }
    let undefined = |&v: &ValueId| Insertion {
        at: At::Before(v),
        inst: Inst::Undef,
        is_f32: false,
        copy_of: None,
    };
    let rw = insert(func, &bottoms.iter().map(undefined).collect::<Vec<_>>());
    for (&v, &nothing) in bottoms.iter().zip(&rw.ids) {
        if let Inst::VecInsert { vec, .. } = &mut func.insts[rw.remap[v as usize] as usize] {
            *vec = nothing;
        }
    }
    super::tape::drop_idle_phis(func);
}

/// Each chain of lane inserts writing every lane of a vector, some of them
/// with zero, as the inserts of its other lanes into the zero vector: the
/// first of them clears the lanes that it does not write (`movd`).
pub(crate) fn clear_zero_lanes(func: &mut FunctionSsa) {
    let n = func.insts.len();
    let (mut uses, mut inner) = (alloc::vec![0u32; n], alloc::vec![false; n]);
    let mut count = |a: ValueId| {
        if let Some(u) = uses.get_mut(a as usize) {
            *u += 1;
        }
    };
    for inst in &func.insts {
        inst.for_each_operand(&mut count);
        if let Inst::VecInsert { vec, .. } = *inst {
            inner[vec as usize] = true;
        }
    }
    for b in &func.blocks {
        b.terminator.for_each_operand(&mut count);
    }
    for i in (0..n).filter(|&i| !inner[i]) {
        let Inst::VecInsert { kind, bytes, .. } = func.insts[i] else {
            continue;
        };
        let Some(width) = lane_store_bytes(kind) else {
            continue;
        };
        let all = u64::MAX >> (64 - u32::from(bytes / width));
        let (mut chain, mut lanes) = (Vec::new(), Vec::new());
        let (mut seen, mut at) = (0u64, i as ValueId);
        while seen != all {
            match func.insts[at as usize] {
                Inst::VecInsert {
                    vec,
                    value,
                    off,
                    kind: k,
                    bytes: b,
                } if (k, b) == (kind, bytes) && (chain.is_empty() || uses[at as usize] == 1) => {
                    let lane = 1 << (off / width);
                    // A lane written later wins over one written before it.
                    if seen & lane == 0 && !matches!(func.insts[value as usize], Inst::Imm(0)) {
                        lanes.push((value, off));
                    }
                    seen |= lane;
                    chain.push(at);
                    at = vec;
                }
                _ => break,
            }
        }
        if seen != all || lanes.is_empty() || lanes.len() == chain.len() {
            continue;
        }
        let (last, unused) = chain.split_at(lanes.len());
        unused.iter().for_each(|&v| func.blank(v as usize));
        let mut vec = unused[0];
        for (&v, &(value, off)) in last.iter().zip(&lanes).rev() {
            func.insts[v as usize] = Inst::VecInsert {
                vec,
                value,
                off,
                kind,
                bytes,
            };
            vec = v;
        }
    }
}

/// Each chain of lane inserts writing every lane of a vector with the lane
/// of one wider source vector at a common shift, as that source's part at
/// the shift: its 128-bit part of a 32- or 64-byte one, or its 8-byte part
/// of a 16-byte one. An insert of the chain nothing else reads becomes
/// `Undef`.
pub(crate) fn form_parts(func: &mut FunctionSsa) {
    let mut uses = alloc::vec![0u32; func.insts.len()];
    let mut count = |a: ValueId| {
        if let Some(u) = uses.get_mut(a as usize) {
            *u += 1;
        }
    };
    func.insts
        .iter()
        .for_each(|inst| inst.for_each_operand(&mut count));
    for b in &func.blocks {
        b.terminator.for_each_operand(&mut count);
    }
    // The source vector, its width and the shift of the lane `value` reads,
    // for a lane extract of `width` bytes at `off` in the inserted vector.
    let lane =
        |func: &FunctionSsa, value: ValueId, off: u8, width: u8| match func.insts[value as usize] {
            Inst::VecExtract {
                vec,
                off: at,
                kind,
                bytes,
            } if lane_load_bytes(kind) == Some(width) && at >= off => Some((vec, bytes, at - off)),
            _ => None,
        };
    for i in 0..func.insts.len() {
        let Inst::VecInsert {
            value,
            off,
            kind,
            bytes,
            ..
        } = func.insts[i]
        else {
            continue;
        };
        let Some(width) = lane_store_bytes(kind).filter(|&w| w <= bytes) else {
            continue;
        };
        let Some(source) = lane(func, value, off, width) else {
            continue;
        };
        let lanes = u32::from(bytes / width);
        let all = u64::MAX >> (64 - lanes);
        let (mut seen, mut at) = (0u64, i as ValueId);
        for _ in 0..lanes {
            match func.insts[at as usize] {
                Inst::VecInsert {
                    vec,
                    value: v,
                    off,
                    kind: k,
                    bytes: b,
                } if k == kind && b == bytes && lane(func, v, off, width) == Some(source) => {
                    seen |= 1 << (off / width);
                    at = vec;
                }
                _ => break,
            }
        }
        if seen != all {
            continue;
        }
        let (src, src_bytes, shift) = source;
        let part = match (bytes, src_bytes) {
            (16, 32 | 64) if shift % 16 == 0 => Inst::VecExtract {
                vec: src,
                off: shift,
                kind: LoadKind::V128,
                bytes: src_bytes,
            },
            (8, 16) if shift % 8 == 0 => Inst::VecExtract {
                vec: src,
                off: shift,
                kind: LoadKind::F64,
                bytes: 16,
            },
            _ => continue,
        };
        let Inst::VecInsert { mut vec, .. } = func.insts[i] else {
            continue;
        };
        func.insts[i] = part;
        if let Some(u) = uses.get_mut(src as usize) {
            *u += 1;
        }
        while let Some(u) = uses.get_mut(vec as usize) {
            *u -= 1;
            let Inst::VecInsert { vec: next, .. } = func.insts[vec as usize] else {
                break;
            };
            if *u != 0 {
                break;
            }
            func.insts[vec as usize] = Inst::Undef;
            vec = next;
        }
    }
}

/// Each vector that is loaded for reads of its lanes alone, all in its block,
/// as loads of those lanes in its place.
pub(crate) fn load_lanes(func: &mut FunctionSsa) {
    let is_vector = |k| {
        matches!(
            k,
            LoadKind::F64 | LoadKind::V128 | LoadKind::V256 | LoadKind::V512
        )
    };
    let mut reads: BTreeMap<ValueId, Vec<ValueId>> = BTreeMap::new();
    for b in &func.blocks {
        for v in b.inst_range.clone() {
            match func.insts[v as usize] {
                Inst::Load {
                    kind,
                    volatile: false,
                    pc_rel: false,
                    ..
                } if is_vector(kind) => {
                    reads.insert(v, Vec::new());
                }
                Inst::VecExtract { vec, .. } if b.inst_range.contains(&vec) => {
                    if let Some(lanes) = reads.get_mut(&vec) {
                        lanes.push(v);
                    }
                }
                ref inst => inst.for_each_operand(|a| {
                    reads.remove(&a);
                }),
            }
        }
    }
    for b in &func.blocks {
        b.terminator.for_each_operand(|a| {
            reads.remove(&a);
        });
    }
    let mut ins: Vec<Insertion> = Vec::new();
    let mut load_of: Vec<(ValueId, usize)> = Vec::new();
    for (&v, lanes) in &reads {
        let Inst::Load {
            addr,
            disp: base,
            kind: whole,
            align,
            ..
        } = func.insts[v as usize]
        else {
            unreachable!("only loads are recorded");
        };
        let align = if align == 0 { whole.bytes() } else { align };
        let first = ins.len();
        for &lane in lanes {
            let Inst::VecExtract { off, kind, .. } = func.insts[lane as usize] else {
                unreachable!("only reads of lanes are recorded");
            };
            let disp = base + i32::from(off);
            let is_same = |i: &Insertion| matches!(i.inst, Inst::Load { disp: d, kind: k, .. } if (d, k) == (disp, kind));
            if let Some(at) = ins[first..].iter().position(is_same) {
                load_of.push((lane, first + at));
                continue;
            }
            let at = crate::badc_codegen::offset_align(align.into(), off.into());
            load_of.push((lane, ins.len()));
            ins.push(Insertion {
                at: At::Before(v),
                inst: Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    align: if at >= kind.bytes().into() {
                        0
                    } else {
                        at as u8
                    },
                    pc_rel: false,
                },
                is_f32: kind == LoadKind::F32,
                copy_of: None,
            });
        }
    }
    if ins.is_empty() {
        return;
    }
    let rw = insert(func, &ins);
    let mut value: Vec<ValueId> = (0..func.insts.len() as ValueId).collect();
    for (lane, i) in load_of {
        value[rw.remap[lane as usize] as usize] = rw.ids[i];
    }
    func.map_operands(|v| value.get(v as usize).copied().unwrap_or(v));
}

/// The reads half of [`split_wide_lanes`].
fn split_wide_reads(func: &mut FunctionSsa) {
    let sites: Vec<ValueId> = func
        .blocks
        .iter()
        .flat_map(|b| b.inst_range.clone())
        .filter(|&v| {
            matches!(func.insts[v as usize], Inst::VecExtract { bytes, kind, off, .. }
                if bytes > 16 && kind != LoadKind::V128 && off >= 16)
        })
        .collect();
    if sites.is_empty() {
        return;
    }
    let ins: Vec<Insertion> = sites
        .iter()
        .filter_map(|&v| match func.insts[v as usize] {
            Inst::VecExtract {
                vec, off, bytes, ..
            } => Some(Insertion {
                at: At::Before(v),
                inst: Inst::VecExtract {
                    vec,
                    off: off & !15,
                    kind: LoadKind::V128,
                    bytes,
                },
                is_f32: false,
                copy_of: None,
            }),
            _ => None,
        })
        .collect();
    let rw = insert(func, &ins);
    for (k, &v) in sites.iter().enumerate() {
        if let Inst::VecExtract {
            vec, off, bytes, ..
        } = &mut func.insts[rw.remap[v as usize] as usize]
        {
            *vec = rw.ids[k];
            *off &= 15;
            *bytes = 16;
        }
    }
}

/// A 64-bit integer lane that a load, or the read of an 8-byte vector's
/// bits, gives only to one insert into a 16-byte vector, taken as the bits
/// of a double: the load fills an FP register, the 8-byte vector is one,
/// and the insert takes it as it is, with no trip through a general one
/// (x86-64 `vmovq` into the low lane over a vector of no value,
/// `vunpcklpd` pairing it with the high one). A zero inserted into the high
/// lane over such a low insert makes the vector under it the zero, and a
/// 64-bit lane read out only to be taken as a double is read as one.
pub(crate) fn fp_lane_loads(func: &mut FunctionSsa) {
    // Each rewrite below is of a 16-byte vector's lane insert or extract.
    let lane = |i: &Inst| {
        matches!(
            i,
            Inst::VecInsert { bytes: 16, .. } | Inst::VecExtract { bytes: 16, .. }
        )
    };
    if !func.insts.iter().any(lane) {
        return;
    }
    zero_high_lanes(func);
    fp_lane_reads(func);
    let uses = super::operands::compute_use_counts(func);
    let lane_load = |inst: &Inst| {
        matches!(
            inst,
            Inst::Load {
                kind: LoadKind::I64,
                volatile: false,
                ..
            } | Inst::LoadLocal {
                kind: LoadKind::I64,
                volatile: false,
                ..
            } | Inst::LoadIndexed {
                kind: LoadKind::I64,
                index_ext: super::super::ir::IndexExt::None,
                scale: 8,
                abs_base: false,
                ..
            }
        )
    };
    let sites: Vec<(usize, ValueId)> = (func.insts.iter().enumerate())
        .filter_map(|(v, inst)| match *inst {
            Inst::VecInsert {
                vec,
                value,
                off,
                kind: StoreKind::I64,
                bytes: 16,
            } if uses[v] > 0
                && uses[value as usize] == 1
                && (lane_load(&func.insts[value as usize])
                    || bits_of_pair(func, value).is_some())
                && (off == 8 || matches!(func.insts[vec as usize], Inst::Undef | Inst::Imm(0))) =>
            {
                Some((v, value))
            }
            _ => None,
        })
        .collect();
    quiet_int_readers(func, &sites, &uses);
    for (v, value) in sites {
        let pair = bits_of_pair(func, value);
        if let Inst::VecInsert { kind, value: x, .. } = &mut func.insts[v] {
            *kind = StoreKind::F64;
            *x = pair.unwrap_or(*x);
        }
        match &mut func.insts[value as usize] {
            Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::LoadIndexed { kind, .. } => {
                *kind = LoadKind::F64;
            }
            _ => {}
        }
    }
}

/// Make `Undef` of each instruction that reads the value of one of `sites`
/// in an integer position. The insert is the value's one live reader, so
/// each such reader is a dead pure value; left in place it would read a
/// load re-kinded to a double as an integer.
fn quiet_int_readers(func: &mut FunctionSsa, sites: &[(usize, ValueId)], uses: &[u32]) {
    use super::reg_alloc::{OperandFile, operand_files};
    let mut loads = alloc::vec![false; func.insts.len()];
    for &(_, value) in sites {
        loads[value as usize] = true;
    }
    let readers: Vec<usize> = (0..func.insts.len())
        .filter(|&r| {
            let mut int = false;
            operand_files(func, &func.insts[r], &mut |v, file| {
                int |= file == OperandFile::Int && loads.get(v as usize) == Some(&true);
            });
            int
        })
        .collect();
    for r in readers {
        debug_assert_eq!(uses[r], 0, "v{r} reads a lane load and is live");
        func.insts[r] = Inst::Undef;
    }
}

/// A 64-bit lane of a 16-byte vector that only a bit cast to a double
/// reads, read as the double (`FpCast { BitsFp }` of a `VecExtract`).
fn fp_lane_reads(func: &mut FunctionSsa) {
    let uses = super::operands::compute_use_counts(func);
    for v in 0..func.insts.len() {
        let Inst::FpCast {
            kind: super::super::ir::FpCastKind::BitsFp,
            value,
        } = func.insts[v]
        else {
            continue;
        };
        if let Inst::VecExtract {
            vec,
            off,
            kind: LoadKind::I64,
            bytes: 16,
        } = func.insts[value as usize]
            && uses[value as usize] == 1
        {
            func.insts[v] = Inst::VecExtract {
                vec,
                off,
                kind: LoadKind::F64,
                bytes: 16,
            };
        }
    }
}

/// The 8-byte vector whose whole bits `v` reads as an integer.
fn bits_of_pair(func: &FunctionSsa, v: ValueId) -> Option<ValueId> {
    match func.insts[v as usize] {
        Inst::VecExtract {
            vec,
            off: 0,
            kind: LoadKind::I64,
            bytes: 8,
        } => Some(vec),
        _ => None,
    }
}

/// A zero inserted into the high 64-bit lane of a 16-byte vector over an
/// insert into the low lane of a vector of no value, each read once: the
/// vector under the low insert becomes the zero and the high insert a copy.
fn zero_high_lanes(func: &mut FunctionSsa) {
    let uses = super::operands::compute_use_counts(func);
    let half = |k: StoreKind| matches!(k, StoreKind::I64 | StoreKind::F64);
    let sites: Vec<(usize, ValueId, ValueId)> = (func.insts.iter().enumerate())
        .filter_map(|(v, inst)| {
            let Inst::VecInsert {
                vec: low,
                value,
                off: 8,
                kind,
                bytes: 16,
            } = *inst
            else {
                return None;
            };
            let Inst::VecInsert {
                vec: base,
                off: 0,
                kind: k,
                bytes: 16,
                ..
            } = func.insts[low as usize]
            else {
                return None;
            };
            let zero = matches!(func.insts[value as usize], Inst::Imm(0));
            (zero
                && half(kind)
                && half(k)
                && uses[low as usize] == 1
                && uses[base as usize] == 1
                && matches!(func.insts[base as usize], Inst::Undef | Inst::Imm(0)))
            .then_some((v, low, base))
        })
        .collect();
    for (v, low, base) in sites {
        func.blank(base as usize);
        func.insts[v] = Inst::Copy {
            value: low,
            is_fp: true,
        };
    }
}

pub(crate) fn applies(func: &FunctionSsa) -> bool {
    !(func.is_naked || func.has_returns_twice_call || func.has_sp_asm())
}

/// [`run_for_target`]'s slots once `callee` is spliced: its aggregate parameters are
/// ordinary objects there, and a vector return is read back whole.
pub(crate) fn spliced_slots(callee: &FunctionSsa) -> BTreeSet<i64> {
    let of = |w| eligible(callee, true, w);
    widths(callee).flat_map(of).collect()
}

fn slot_load(off: i64, w: Whole) -> Inst {
    Inst::LoadLocal {
        off,
        disp: 0,
        kind: w.load,
        volatile: false,
    }
}

fn slot_store(off: i64, value: ValueId, w: Whole) -> Inst {
    Inst::StoreLocal {
        off,
        disp: 0,
        value,
        kind: w.store,
        volatile: false,
        nsw: false,
    }
}

/// The sizes a slot of `func` can have that holds a vector: none where nothing
/// is accessed as one, no asm statement takes an address, and no type is one.
fn widths(func: &FunctionSsa) -> impl Iterator<Item = Whole> + use<> {
    let is_wide = |inst: &Inst| match *inst {
        Inst::Load { kind, .. } | Inst::LoadLocal { kind, .. } => {
            matches!(kind, LoadKind::V128 | LoadKind::V256 | LoadKind::V512)
        }
        Inst::Store { kind, .. } | Inst::StoreLocal { kind, .. } => {
            matches!(kind, StoreKind::V128 | StoreKind::V256 | StoreKind::V512)
        }
        Inst::InlineAsm { .. } => true,
        _ => false,
    };
    let has_vectors = !func.vector_objects.is_empty()
        || func.agg_descs.iter().any(|d| d.is_vector())
        || func.insts.iter().any(is_wide);
    let widths = has_vectors.then_some([QUAD].into_iter().chain(WIDE));
    widths.into_iter().flatten()
}

/// The slots of `w`'s size accessed whole at its kinds or by lane. With
/// `spliced`, see [`spliced_slots`].
fn eligible(func: &FunctionSsa, spliced: bool, w: Whole) -> BTreeSet<i64> {
    let bytes = w.cells * 8;
    // A lane access of slot `b` at cell `off` and byte `disp`, of `n` bytes.
    let lane = |b: i64, off: i64, disp: i64, n: Option<u8>, volatile: bool| {
        let at = (off - b) * 8 + disp;
        n.is_some_and(|n| {
            let n = i64::from(n);
            !volatile && at >= 0 && at % n == 0 && at + n <= bytes
        })
    };
    let mut slots: BTreeSet<i64> = func
        .multi_cell_slots
        .iter()
        .filter(|&&(_, cells)| cells == w.cells)
        .map(|&(base, _)| base)
        .collect();
    let params = func.param_local_slots.iter().filter(|_| !spliced);
    for s in params.chain([&func.indirect_result_slot]) {
        slots.remove(s);
    }
    if slots.is_empty() {
        return slots;
    }
    let mut covered = alloc::vec![false; func.insts.len()];
    for b in &func.blocks {
        for v in b.inst_range.clone() {
            covered[v as usize] = true;
        }
    }
    let mut used = alloc::vec![false; func.insts.len()];
    let mut mark = |v: ValueId| {
        if let Some(u) = used.get_mut(v as usize) {
            *u = true;
        }
    };
    for inst in &func.insts {
        inst.for_each_operand(&mut mark);
    }
    for b in &func.blocks {
        b.terminator.for_each_operand(&mut mark);
    }
    // An `asm goto` leaves through its labels too, past a store behind it.
    let goto_asm: BTreeSet<ValueId> = func
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::AsmGoto { .. }) && !b.inst_range.is_empty())
        .map(|b| b.inst_range.end - 1)
        .collect();
    let covering = |off: i64| {
        (0..w.cells)
            .map(move |k| off - k)
            .filter(|b| slots.contains(b))
    };
    let mut reject: BTreeSet<i64> = BTreeSet::new();
    let mut addr: BTreeMap<ValueId, i64> = BTreeMap::new();
    // A slot's address plus a constant byte offset inside it.
    let mut derived: BTreeMap<ValueId, (i64, i64)> = BTreeMap::new();
    let (mut reads, mut simd) = (BTreeSet::new(), BTreeSet::new());
    let mut copies: Vec<(i64, i64)> = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        match *inst {
            Inst::LocalAddr(off) => {
                for b in covering(off) {
                    if b == off && covered[v] {
                        addr.insert(v as ValueId, b);
                    } else {
                        reject.insert(b);
                    }
                }
            }
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } if covered[v] && (0..bytes).contains(&rhs_imm) => {
                if let Some(&b) = addr.get(&lhs) {
                    derived.insert(v as ValueId, (b, rhs_imm));
                }
            }
            Inst::LoadLocal {
                off,
                disp,
                kind,
                volatile,
            } => {
                let whole = disp == 0 && kind == w.load && !volatile;
                let n = lane_load_bytes(kind);
                for b in covering(off) {
                    if b == off && whole {
                        reads.insert(off);
                        simd.insert(off);
                    } else if lane(b, off, i64::from(disp), n, volatile) {
                        reads.insert(b);
                    } else {
                        reject.insert(b);
                    }
                }
            }
            Inst::StoreLocal {
                off,
                disp,
                kind,
                volatile,
                ..
            } => {
                let whole = disp == 0 && kind == w.store && !volatile;
                let n = lane_store_bytes(kind);
                for b in covering(off) {
                    if b == off && whole {
                        simd.insert(off);
                    } else if used[v] || !lane(b, off, i64::from(disp), n, volatile) {
                        reject.insert(b);
                    }
                }
            }
            Inst::AllocaInit(off) => reject.extend(covering(off)),
            Inst::Call { ref call, .. }
            | Inst::CallIndirect { ref call, .. }
            | Inst::CallExt { ref call, .. } => reject.extend(covering(call.ret_slot_local)),
            _ => {}
        }
    }
    for (v, inst) in func.insts.iter().enumerate() {
        let check = |a: ValueId, ok: bool, reject: &mut BTreeSet<i64>| {
            if let Some(b) = addr.get(&a).or(derived.get(&a).map(|(b, _)| b))
                && !(ok && covered[v])
            {
                reject.insert(*b);
            }
        };
        // The slot and byte offset an address operand names.
        let at = |a: ValueId| {
            addr.get(&a)
                .map(|&b| (b, 0))
                .or_else(|| derived.get(&a).copied())
        };
        match inst {
            // The copy's alignment carries to the access that replaces it.
            Inst::Mcpy { dst, src, size, .. } => {
                let ok = *size == bytes && !used[v];
                check(*dst, ok, &mut reject);
                check(*src, ok, &mut reject);
                if let Some(&s) = addr.get(src) {
                    reads.insert(s);
                    if let Some(&d) = addr.get(dst) {
                        copies.push((d, s));
                    }
                }
            }
            Inst::Mzero { dst, size, .. } => check(*dst, *size == bytes && !used[v], &mut reject),
            Inst::Load {
                addr: a,
                disp,
                kind,
                volatile,
                ..
            } => {
                let whole = addr.contains_key(a) && *disp == 0 && *kind == w.load && !*volatile;
                let ok = whole
                    || at(*a).is_some_and(|(b, k)| {
                        lane(
                            b,
                            b,
                            k + i64::from(*disp),
                            lane_load_bytes(*kind),
                            *volatile,
                        )
                    });
                check(*a, ok, &mut reject);
                if let Some((b, _)) = at(*a) {
                    reads.insert(b);
                    if whole {
                        simd.insert(b);
                    }
                }
            }
            Inst::Store {
                addr: a,
                disp,
                value,
                kind,
                volatile,
                ..
            } => {
                let whole = addr.contains_key(a) && *disp == 0 && *kind == w.store && !*volatile;
                let ok = a != value
                    && (whole
                        || !used[v]
                            && at(*a).is_some_and(|(b, k)| {
                                let n = lane_store_bytes(*kind);
                                lane(b, b, k + i64::from(*disp), n, *volatile)
                            }));
                check(*a, ok, &mut reject);
                check(*value, false, &mut reject);
                if whole && let Some(&b) = addr.get(a) {
                    simd.insert(b);
                }
            }
            Inst::InlineAsm { asm, args } => {
                let goto = goto_asm.contains(&(v as ValueId));
                for (i, &a) in args.iter().enumerate() {
                    let op = asm.operands.get(i);
                    let ok = op.is_some_and(|o| {
                        matches!(o.constraint, AsmConstraint::Fp)
                            && i64::from(o.width) == bytes
                            && !o.value
                            && (!o.is_output || !goto)
                    });
                    check(a, ok, &mut reject);
                    if let (Some(&b), Some(o)) = (addr.get(&a), op) {
                        simd.insert(b);
                        if !o.is_output || o.is_rw {
                            reads.insert(b);
                        }
                    }
                }
            }
            _ if derived.contains_key(&(v as ValueId)) => {}
            _ => inst.for_each_operand(|a| check(a, false, &mut reject)),
        }
    }
    let is_vector = |i: u32| {
        let d = &func.agg_descs[i as usize];
        d.is_vector() && d.size as i64 == bytes
    };
    let vector_return = spliced && func.ret_agg.is_some_and(is_vector);
    // Spliced, a vector parameter's object is filled whole from the argument.
    if spliced {
        for (agg, &slot) in func.param_aggs.iter().zip(&func.param_local_slots) {
            if slot != 0 && agg.is_some_and(is_vector) {
                simd.insert(slot);
            }
        }
    }
    for b in &func.blocks {
        let read_back = vector_return && matches!(b.terminator, Terminator::Return(_));
        b.terminator.for_each_operand(|a| {
            if let Some(&s) = addr.get(&a) {
                if read_back {
                    reads.insert(s);
                    simd.insert(s);
                } else {
                    reject.insert(s);
                }
            }
        });
    }
    // An object of a vector type is a vector whatever reads it. Objects of two
    // sizes can share a base slot, whose size no list then names.
    let mut sizes: BTreeMap<i64, Option<i64>> = BTreeMap::new();
    if w.cells != 2 && !func.vector_objects.is_empty() {
        for &(slot, cells) in &func.multi_cell_slots {
            let size = sizes.entry(slot).or_insert(Some(cells));
            *size = size.filter(|&c| c == cells);
        }
    }
    let of_width = |s: &i64| w.cells == 2 || sizes.get(s) == Some(&Some(w.cells));
    simd.extend(func.vector_objects.iter().copied().filter(of_width));
    let addressed: BTreeSet<i64> = addr.values().copied().collect();
    slots.retain(|s| !reject.contains(s) && reads.contains(s) && addressed.contains(s));
    // A copy between two of them makes both vectors when either is one: the
    // vectors are the copy-connected classes holding one.
    let mut parent: BTreeMap<i64, i64> = BTreeMap::new();
    fn root(parent: &mut BTreeMap<i64, i64>, mut x: i64) -> i64 {
        while let Some(&p) = parent.get(&x).filter(|&&p| p != x) {
            let up = parent.get(&p).copied().unwrap_or(p);
            parent.insert(x, up);
            x = p;
        }
        x
    }
    for &(d, s) in copies
        .iter()
        .filter(|(d, s)| slots.contains(d) && slots.contains(s))
    {
        let (rd, rs) = (root(&mut parent, d), root(&mut parent, s));
        if rd != rs {
            parent.insert(rd, rs);
        }
    }
    let seeds: BTreeSet<i64> = (simd.intersection(&slots))
        .map(|&v| root(&mut parent, v))
        .collect();
    (slots.iter().copied())
        .filter(|&v| seeds.contains(&root(&mut parent, v)))
        .collect()
}

/// The lane stores that each begin a run of lane stores to one slot, in one
/// block with no other access to the slot between, writing every byte of
/// it: nothing reads the vector under the first.
fn blank_runs(
    func: &FunctionSsa,
    edits: &[Edit],
    w: Whole,
    holding: impl Fn(i64) -> Option<i64>,
) -> BTreeSet<ValueId> {
    let bytes = w.cells * 8;
    let full = if bytes >= 64 {
        u64::MAX
    } else {
        (1u64 << bytes) - 1
    };
    let mut touched: BTreeMap<ValueId, Vec<i64>> = BTreeMap::new();
    let mut stores: BTreeMap<ValueId, (i64, u64)> = BTreeMap::new();
    for e in edits {
        let (at, offs) = match e {
            Edit::LaneStore {
                at,
                base,
                byte,
                kind,
            } => {
                if let Some(n) = lane_store_bytes(*kind) {
                    let lanes = ((1u64 << n) - 1) << byte;
                    stores.insert(*at, (*base, lanes));
                    continue;
                }
                (*at, alloc::vec![*base])
            }
            Edit::LaneLoad { at, base, .. } => (*at, alloc::vec![*base]),
            Edit::Load { at, off } | Edit::Store { at, off } | Edit::Zero { at, off } => {
                (*at, alloc::vec![*off])
            }
            Edit::Copy { at, src, dst, .. } => (
                *at,
                [src, dst]
                    .into_iter()
                    .filter_map(|s| match s {
                        Side::Slot(off) => Some(*off),
                        Side::Addr(_) => None,
                    })
                    .collect(),
            ),
            Edit::Asm { at, inputs } => (*at, inputs.iter().map(|&(_, off)| off).collect()),
            Edit::Addr { .. } => continue,
        };
        touched.entry(at).or_default().extend(offs);
    }
    let mut blank = BTreeSet::new();
    for block in &func.blocks {
        let mut runs: BTreeMap<i64, (ValueId, u64)> = BTreeMap::new();
        for v in block.inst_range.clone() {
            if let Some(&(base, lanes)) = stores.get(&v) {
                let run = runs.entry(base).or_insert((v, 0));
                run.1 |= lanes;
                if run.1 == full {
                    blank.insert(run.0);
                    runs.remove(&base);
                }
                continue;
            }
            if let Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } =
                func.insts[v as usize]
                && let Some(base) = holding(off)
            {
                runs.remove(&base);
            }
            for off in touched.get(&v).into_iter().flatten() {
                runs.remove(off);
            }
        }
    }
    blank
}

fn rewrite(func: &mut FunctionSsa, slots: &BTreeSet<i64>, w: Whole) {
    let addr: BTreeMap<ValueId, i64> = func
        .insts
        .iter()
        .enumerate()
        .filter_map(|(v, inst)| match *inst {
            Inst::LocalAddr(off) if slots.contains(&off) => Some((v as ValueId, off)),
            _ => None,
        })
        .collect();
    let slot_of = |a: ValueId| addr.get(&a).copied();
    // A slot's address plus a constant byte offset inside it.
    let derived: BTreeMap<ValueId, (i64, i64)> = func
        .insts
        .iter()
        .enumerate()
        .filter_map(|(v, inst)| match *inst {
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } => slot_of(lhs).map(|b| (v as ValueId, (b, rhs_imm))),
            _ => None,
        })
        .collect();
    let lane_of = |a: ValueId, disp: i32| {
        let (b, k) = slot_of(a)
            .map(|b| (b, 0))
            .or_else(|| derived.get(&a).copied())?;
        Some((b, (k + i64::from(disp)) as u8))
    };
    let side = |slot: Option<i64>, a: ValueId| slot.map_or(Side::Addr(a), Side::Slot);
    let out_addrs: BTreeSet<ValueId> = func
        .insts
        .iter()
        .filter_map(|inst| match inst {
            Inst::InlineAsm { asm, args } => Some((asm, args)),
            _ => None,
        })
        .flat_map(|(asm, args)| {
            asm.operands
                .iter()
                .zip(args)
                .filter(|(op, _)| op.is_output)
                .map(|(_, &a)| a)
        })
        .collect();
    let slot_holding = |off: i64| (0..w.cells).map(|k| off - k).find(|b| slots.contains(b));
    let mut edits: Vec<Edit> = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        let at = v as ValueId;
        match inst {
            Inst::LocalAddr(_) if addr.contains_key(&at) && !out_addrs.contains(&at) => {
                edits.push(Edit::Addr { at })
            }
            Inst::Load {
                addr: a,
                disp,
                kind,
                ..
            } => {
                if let Some(off) = slot_of(*a)
                    && *disp == 0
                    && *kind == w.load
                {
                    edits.push(Edit::Load { at, off });
                } else if let Some((base, byte)) = lane_of(*a, *disp) {
                    edits.push(Edit::LaneLoad {
                        at,
                        base,
                        byte,
                        kind: *kind,
                    });
                }
            }
            Inst::Store {
                addr: a,
                disp,
                kind,
                ..
            } => {
                if let Some(off) = slot_of(*a)
                    && *disp == 0
                    && *kind == w.store
                {
                    edits.push(Edit::Store { at, off });
                } else if let Some((base, byte)) = lane_of(*a, *disp) {
                    edits.push(Edit::LaneStore {
                        at,
                        base,
                        byte,
                        kind: *kind,
                    });
                }
            }
            // A lane access of a slot by cell and byte offset.
            &Inst::LoadLocal {
                off, disp, kind, ..
            } if slot_holding(off).is_some_and(|b| b != off || disp != 0 || kind != w.load) => {
                let base = slot_holding(off).unwrap_or(off);
                edits.push(Edit::LaneLoad {
                    at,
                    base,
                    byte: ((off - base) * 8 + i64::from(disp)) as u8,
                    kind,
                });
            }
            &Inst::StoreLocal {
                off, disp, kind, ..
            } if slot_holding(off).is_some_and(|b| b != off || disp != 0 || kind != w.store) => {
                let base = slot_holding(off).unwrap_or(off);
                edits.push(Edit::LaneStore {
                    at,
                    base,
                    byte: ((off - base) * 8 + i64::from(disp)) as u8,
                    kind,
                });
            }
            Inst::Mcpy {
                dst, src, align, ..
            } => {
                let (d, s) = (slot_of(*dst), slot_of(*src));
                if d.is_some() || s.is_some() {
                    edits.push(Edit::Copy {
                        at,
                        src: side(s, *src),
                        dst: side(d, *dst),
                        align: if *align >= w.cells as u32 * 8 {
                            0
                        } else {
                            *align as u8
                        },
                    });
                }
            }
            Inst::Mzero { dst, .. } => {
                if let Some(off) = slot_of(*dst) {
                    edits.push(Edit::Zero { at, off });
                }
            }
            Inst::InlineAsm { asm, args } => {
                let inputs: Vec<(usize, i64)> = args
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| !asm.operands[i].is_output)
                    .filter_map(|(i, &a)| slot_of(a).map(|off| (i, off)))
                    .collect();
                if !inputs.is_empty() {
                    edits.push(Edit::Asm { at, inputs });
                }
            }
            _ => {}
        }
    }
    let blank = blank_runs(func, &edits, w, slot_holding);
    let mut ins: Vec<Insertion> = Vec::new();
    for e in &edits {
        let mut put = |at: ValueId, inst: Inst| {
            ins.push(Insertion {
                at: At::Before(at),
                inst,
                is_f32: false,
                copy_of: None,
            })
        };
        match e {
            Edit::LaneLoad { at, base, .. } => put(*at, slot_load(*base, w)),
            Edit::LaneStore { at, base, .. } => {
                put(
                    *at,
                    if blank.contains(at) {
                        Inst::Undef
                    } else {
                        slot_load(*base, w)
                    },
                );
                ins.push(Insertion {
                    at: At::After(*at),
                    inst: slot_store(*base, *at, w),
                    is_f32: false,
                    copy_of: None,
                });
            }
            Edit::Copy { at, src, align, .. } => put(
                *at,
                match *src {
                    Side::Slot(off) => slot_load(off, w),
                    Side::Addr(a) => Inst::Load {
                        addr: a,
                        disp: 0,
                        kind: w.load,
                        volatile: false,
                        align: *align,
                        pc_rel: false,
                    },
                },
            ),
            Edit::Zero { at, .. } => put(*at, Inst::Imm(0)),
            Edit::Asm { at, inputs } => {
                for &(_, off) in inputs {
                    put(*at, slot_load(off, w));
                }
            }
            _ => {}
        }
    }
    let rw = insert(func, &ins);
    let mut next = 0usize;
    let mut take = || {
        next += 1;
        rw.ids[next - 1]
    };
    // A block accumulator naming a rewritten instruction loses that value.
    let bytes = (w.cells * 8) as u8;
    for e in &edits {
        match e {
            Edit::LaneLoad { at, byte, kind, .. } => {
                let vec = take();
                func.insts[rw.remap[*at as usize] as usize] = Inst::VecExtract {
                    vec,
                    off: *byte,
                    kind: *kind,
                    bytes,
                };
            }
            Edit::LaneStore { at, byte, kind, .. } => {
                let vec = take();
                take();
                let n = rw.remap[*at as usize];
                let value = match func.insts[n as usize] {
                    Inst::Store { value, .. } | Inst::StoreLocal { value, .. } => value,
                    _ => continue,
                };
                func.insts[n as usize] = Inst::VecInsert {
                    vec,
                    value,
                    off: *byte,
                    kind: *kind,
                    bytes,
                };
            }
            Edit::Addr { at } => {
                let n = rw.remap[*at as usize];
                func.blank(n as usize);
            }
            Edit::Load { at, off } => {
                func.insts[rw.remap[*at as usize] as usize] = slot_load(*off, w)
            }
            Edit::Store { at, off } => {
                let n = rw.remap[*at as usize] as usize;
                if let Inst::Store { value, .. } = func.insts[n] {
                    func.insts[n] = slot_store(*off, value, w);
                }
            }
            Edit::Copy { at, dst, align, .. } => {
                let load = take();
                let n = rw.remap[*at as usize];
                func.insts[n as usize] = match *dst {
                    Side::Slot(off) => slot_store(off, load, w),
                    Side::Addr(a) => Inst::Store {
                        addr: rw.remap[a as usize],
                        disp: 0,
                        value: load,
                        kind: w.store,
                        volatile: false,
                        align: *align,
                        pc_rel: false,
                    },
                };
            }
            Edit::Zero { at, off } => {
                let zero = take();
                let n = rw.remap[*at as usize];
                func.insts[n as usize] = slot_store(*off, zero, w);
            }
            Edit::Asm { at, inputs } => {
                let loads: Vec<ValueId> = inputs.iter().map(|_| take()).collect();
                let site = rw.remap[*at as usize];
                if let Inst::InlineAsm { asm, args } = &mut func.insts[site as usize] {
                    for (&(i, _), &load) in inputs.iter().zip(&loads) {
                        asm.operands[i].value = true;
                        args[i] = load;
                    }
                }
            }
        }
    }
}

/// Whether operand `i` reads 8 bytes into a SIMD register.
fn simd8_input(asm: &AsmBlock, i: usize) -> bool {
    let op = &asm.operands[i];
    !op.is_output && !op.static_arg && op.width == 8 && asm.operand_class(i) == AsmConstraint::Fp
}

/// Whether operand `i` writes 8 bytes from a SIMD register through the
/// address it is given, which `asm_outputs` may make a value.
fn simd8_output(asm: &AsmBlock, i: usize) -> bool {
    let op = &asm.operands[i];
    op.is_output
        && !op.value
        && !op.volatile_object
        && op.seg == AsmSeg::None
        && op.width == 8
        && op.constraint == AsmConstraint::Fp
}

fn natural(align: u8) -> bool {
    align == 0 || align >= 8
}

fn slot_at(func: &FunctionSsa, a: ValueId) -> Option<i64> {
    match func.insts.get(a as usize) {
        Some(Inst::LocalAddr(off)) => Some(*off),
        _ => None,
    }
}

/// A whole read of a slot, directly or through its address: the slot and
/// the kind.
fn slot_read(func: &FunctionSsa, inst: &Inst) -> Option<(i64, LoadKind)> {
    match *inst {
        Inst::LoadLocal {
            off,
            disp: 0,
            kind,
            volatile: false,
        } => Some((off, kind)),
        Inst::Load {
            addr,
            disp: 0,
            kind,
            volatile: false,
            ..
        } => slot_at(func, addr).map(|off| (off, kind)),
        _ => None,
    }
}

/// A whole write of a slot, directly or through its address: the slot,
/// the value and the kind.
fn slot_write(func: &FunctionSsa, inst: &Inst) -> Option<(i64, ValueId, StoreKind)> {
    match *inst {
        Inst::StoreLocal {
            off,
            disp: 0,
            value,
            kind,
            volatile: false,
            ..
        } => Some((off, value, kind)),
        Inst::Store {
            addr,
            disp: 0,
            value,
            kind,
            volatile: false,
            ..
        } if addr != value => slot_at(func, addr).map(|off| (off, value, kind)),
        _ => None,
    }
}

/// Whether an access of `n` bytes at byte `at` is a lane of a one-cell
/// object: narrower than it, inside its 8 bytes, at an offset its width
/// divides.
fn cell_lane(at: i64, n: Option<u8>) -> bool {
    n.is_some_and(|n| {
        let n = i64::from(n);
        n < 8 && at >= 0 && at % n == 0 && at + n <= 8
    })
}

/// One-cell objects an 8-byte SIMD operand reads or writes: accessed whole
/// or by lane, every value read whole from one going to such an operand, into another
/// such object or to memory, every value written to one a constant or read
/// from such an object or memory. `F64` accesses carry their bits in the
/// SIMD file. Objects joined by a value take part together, when one of
/// them meets an operand.
fn cell_slots(func: &FunctionSsa) -> (BTreeSet<i64>, BTreeSet<ValueId>) {
    // What an object meets that is one of them.
    let meets = |inst: &Inst| match inst {
        Inst::ParamPart { kind, .. } | Inst::RetPart { kind, .. } => *kind == LoadKind::F64,
        Inst::VecBinop { bytes, .. } => *bytes == 8,
        Inst::SimdVal { .. } | Inst::InlineAsm { .. } | Inst::AggParts { .. } => true,
        _ => false,
    };
    if func.vector_objects.is_empty() && !func.insts.iter().any(meets) {
        return Default::default();
    }
    let n = func.insts.len();
    let by = Readers::of_function(func);
    let mut ends = alloc::vec![false; n];
    let mut covered = alloc::vec![false; n];
    for b in &func.blocks {
        b.terminator.for_each_operand(|a| {
            if let Some(e) = ends.get_mut(a as usize) {
                *e = true;
            }
        });
        for v in b.inst_range.clone() {
            covered[v as usize] = true;
        }
    }
    let unread = |v: ValueId| by.of(v).is_empty() && !ends[v as usize];
    let goto_asm: BTreeSet<ValueId> = func
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::AsmGoto { .. }) && !b.inst_range.is_empty())
        .map(|b| b.inst_range.end - 1)
        .collect();
    // A lane load or store through address `a` at byte `k` of the object.
    let lane_access = |u: ValueId, a: ValueId, k: i64| match func.insts[u as usize] {
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            ..
        } => addr == a && cell_lane(k + i64::from(disp), lane_load_bytes(kind)),
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            volatile: false,
            ..
        } => addr == a && value != a && cell_lane(k + i64::from(disp), lane_store_bytes(kind)),
        _ => false,
    };
    let addr_use = |u: ValueId, a: ValueId| match &func.insts[u as usize] {
        _ if lane_access(u, a, 0) => true,
        // The object's address plus a constant, used only by lane accesses.
        &Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } if lhs == a && (0..8).contains(&rhs_imm) => {
            !ends[u as usize] && by.of(u).iter().all(|&x| lane_access(x, u, rhs_imm))
        }
        Inst::InlineAsm { asm, args } => {
            !goto_asm.contains(&u)
                && args
                    .iter()
                    .enumerate()
                    .all(|(i, &x)| x != a || simd8_output(asm, i))
        }
        Inst::Mcpy {
            dst, src, size: 8, ..
        } => (*dst == a) != (*src == a) && unread(u),
        Inst::Mzero { dst, size: 8, .. } => *dst == a && unread(u),
        inst => match (slot_read(func, inst), slot_write(func, inst)) {
            (Some((_, kind)), _) => matches!(kind, LoadKind::I64 | LoadKind::F64),
            (_, Some((_, value, kind))) => {
                value != a && matches!(kind, StoreKind::I64 | StoreKind::F64)
            }
            _ => false,
        },
    };
    // The cells of the multi-cell objects, as disjoint runs by first cell.
    let mut runs: BTreeMap<i64, i64> = BTreeMap::new();
    let mut objects: Vec<(i64, i64)> = (func.multi_cell_slots.iter())
        .filter(|&&(_, c)| c > 1)
        .map(|&(b, c)| (b, b + c))
        .collect();
    objects.sort_unstable();
    for (lo, hi) in objects {
        match runs.last_key_value() {
            Some((&start, &end)) if lo <= end => {
                runs.insert(start, end.max(hi));
            }
            _ => {
                runs.insert(lo, hi);
            }
        }
    }
    let multi = |off: i64| {
        runs.range(..=off)
            .next_back()
            .is_some_and(|(_, &end)| off < end)
    };
    let (mut slots, mut reject) = (BTreeSet::new(), BTreeSet::new());
    for (v, inst) in func.insts.iter().enumerate() {
        let (off, ok) = match *inst {
            Inst::LocalAddr(off) => (
                off,
                covered[v]
                    && !ends[v]
                    && (by.of(v as ValueId).iter()).all(|&u| addr_use(u, v as ValueId)),
            ),
            Inst::LoadLocal {
                off,
                disp,
                kind,
                volatile,
            } => (
                off,
                !volatile
                    && (disp == 0 && matches!(kind, LoadKind::I64 | LoadKind::F64)
                        || cell_lane(i64::from(disp), lane_load_bytes(kind))),
            ),
            Inst::StoreLocal {
                off,
                disp,
                kind,
                volatile,
                ..
            } => (
                off,
                !volatile
                    && (disp == 0 && matches!(kind, StoreKind::I64 | StoreKind::F64)
                        || cell_lane(i64::from(disp), lane_store_bytes(kind))),
            ),
            Inst::AllocaInit(off) => {
                reject.insert(off);
                continue;
            }
            Inst::Call { ref call, .. }
            | Inst::CallIndirect { ref call, .. }
            | Inst::CallExt { ref call, .. } => {
                reject.insert(call.ret_slot_local);
                continue;
            }
            _ => continue,
        };
        if off < 0 && !multi(off) {
            slots.insert(off);
        }
        if !ok {
            reject.insert(off);
        }
    }
    reject.extend(func.param_local_slots.iter().copied());
    reject.insert(func.indirect_result_slot);
    // An object read or written by lane holds an 8-byte vector only when it
    // is also read or written whole as one (`F64`).
    let mut whole_f64: BTreeSet<i64> = BTreeSet::new();
    let mut lanes: BTreeSet<i64> = BTreeSet::new();
    for inst in &func.insts {
        match *inst {
            Inst::LoadLocal {
                off,
                disp: 0,
                kind: LoadKind::F64,
                ..
            }
            | Inst::StoreLocal {
                off,
                disp: 0,
                kind: StoreKind::F64,
                ..
            } => {
                whole_f64.insert(off);
            }
            Inst::LoadLocal {
                off, disp, kind, ..
            } if cell_lane(i64::from(disp), lane_load_bytes(kind)) => {
                lanes.insert(off);
            }
            Inst::StoreLocal {
                off, disp, kind, ..
            } if cell_lane(i64::from(disp), lane_store_bytes(kind)) => {
                lanes.insert(off);
            }
            ref inst => match (slot_read(func, inst), slot_write(func, inst)) {
                (Some((off, LoadKind::F64)), _) | (_, Some((off, _, StoreKind::F64))) => {
                    whole_f64.insert(off);
                }
                _ => {}
            },
        }
    }
    // An 8-byte SIMD asm operand reads or writes the object whole too.
    for inst in &func.insts {
        if let Inst::InlineAsm { asm, args } = inst {
            for (i, &a) in args.iter().enumerate() {
                if (simd8_output(asm, i) || simd8_input(asm, i))
                    && let Some(Inst::LocalAddr(off)) = func.insts.get(a as usize)
                {
                    whole_f64.insert(*off);
                }
            }
        }
    }
    // A whole copy of a vector object's bits into another makes that one a
    // vector too.
    loop {
        let before = whole_f64.len();
        for inst in &func.insts {
            if let Some((dst, value, StoreKind::I64)) = slot_write(func, inst)
                && let Some((src, LoadKind::I64)) = slot_read(func, &func.insts[value as usize])
                && whole_f64.contains(&src)
            {
                whole_f64.insert(dst);
            }
        }
        if whole_f64.len() == before {
            break;
        }
    }
    // Lane accesses through an address are counted by the uses above; an
    // object with one and no whole `F64` access is not a vector.
    for (v, inst) in func.insts.iter().enumerate() {
        if let Inst::LocalAddr(off) = *inst
            && by.of(v as ValueId).iter().any(|&u| {
                lane_access(u, v as ValueId, 0) || matches!(func.insts[u as usize], Inst::BinopI { op: BinOp::Add, lhs, .. } if lhs == v as ValueId)
            })
        {
            lanes.insert(off);
        }
    }
    // An object of an 8-byte vector type holds one whatever accesses it.
    whole_f64.extend(func.vector_objects.iter().copied());
    reject.extend(lanes.difference(&whole_f64).copied());
    slots.retain(|s| !reject.contains(s));
    // A read whose kind turns: every reader takes the bits in the SIMD file.
    let load_use = |u: ValueId, v: ValueId, slots: &BTreeSet<i64>| match &func.insts[u as usize] {
        Inst::InlineAsm { asm, args } => args
            .iter()
            .enumerate()
            .all(|(i, &x)| x != v || simd8_input(asm, i)),
        inst => match slot_write(func, inst) {
            Some((off, value, _)) => value == v && slots.contains(&off),
            None => matches!(*inst, Inst::Store {
                addr,
                value,
                kind: StoreKind::I64 | StoreKind::F64,
                volatile: false,
                align,
                ..
            } if value == v && addr != v && natural(align) && unread(u)),
        },
    };
    let bits = |v: ValueId, slots: &BTreeSet<i64>| {
        !ends[v as usize] && by.of(v).iter().all(|&u| load_use(u, v, slots))
    };
    let source = |value: ValueId, slots: &BTreeSet<i64>| {
        let inst = &func.insts[value as usize];
        match (slot_read(func, inst), inst) {
            (Some((s, kind)), _) => kind == LoadKind::F64 || slots.contains(&s),
            (
                _,
                Inst::Imm(_)
                | Inst::Load {
                    kind: LoadKind::F64,
                    ..
                },
            ) => true,
            (
                _,
                Inst::Load {
                    kind: LoadKind::I64,
                    align,
                    volatile: false,
                    ..
                },
            ) => natural(*align) && bits(value, slots),
            _ => false,
        }
    };
    loop {
        let mut drop: Vec<i64> = Vec::new();
        for (v, inst) in func.insts.iter().enumerate() {
            let v = v as ValueId;
            // A vector object's 64-bit integer read is its lane's.
            if let Some((off, LoadKind::I64)) = slot_read(func, inst)
                && slots.contains(&off)
                && !bits(v, &slots)
                && !whole_f64.contains(&off)
            {
                drop.push(off);
            }
            if let Some((off, value, StoreKind::I64)) = slot_write(func, inst)
                && slots.contains(&off)
                && !(unread(v) && source(value, &slots))
            {
                drop.push(off);
            }
        }
        if drop.is_empty() {
            break;
        }
        for s in drop {
            slots.remove(&s);
        }
    }
    // Objects one value passes between, or a copy joins, take part together.
    let mut parent: BTreeMap<i64, i64> = slots.iter().map(|&s| (s, s)).collect();
    let root = |p: &BTreeMap<i64, i64>, mut s: i64| {
        while p[&s] != s {
            s = p[&s];
        }
        s
    };
    let join = |p: &mut BTreeMap<i64, i64>, a: i64, b: i64| {
        let (ra, rb) = (root(p, a), root(p, b));
        p.insert(ra, rb);
    };
    let mut carrier: BTreeMap<ValueId, i64> = BTreeMap::new();
    let mut touched: Vec<i64> = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        let (value, off) = match (slot_read(func, inst), slot_write(func, inst), inst) {
            (Some((off, _)), ..) => (v as ValueId, off),
            (_, Some((off, value, _)), _) => (value, off),
            (.., Inst::Mcpy { dst, src, .. }) => {
                if let (Some(d), Some(s)) = (slot_at(func, *dst), slot_at(func, *src))
                    && slots.contains(&d)
                    && slots.contains(&s)
                {
                    join(&mut parent, d, s);
                }
                continue;
            }
            (.., Inst::InlineAsm { asm, args }) => {
                for (i, &a) in args.iter().enumerate() {
                    let met = match func.insts.get(a as usize) {
                        Some(Inst::LocalAddr(off)) if simd8_output(asm, i) => Some(*off),
                        Some(r) if simd8_input(asm, i) => slot_read(func, r).map(|(s, _)| s),
                        _ => None,
                    };
                    touched.extend(met.filter(|s| slots.contains(s)));
                }
                continue;
            }
            _ => continue,
        };
        if !slots.contains(&off) {
            continue;
        }
        // A vector part of the call boundary meets the object it passes
        // through: a parameter or result part stored there, or a read of
        // it that a return carries out.
        let part = match &func.insts[value as usize] {
            Inst::ParamPart { kind, .. } | Inst::RetPart { kind, .. } => *kind == LoadKind::F64,
            // An 8-byte result of a SIMD instruction stored there.
            Inst::VecBinop { bytes: 8, .. } => true,
            Inst::SimdVal { op, .. } => crate::badc_codegen::simd::get(*op).ret_bytes() == 8,
            Inst::InlineAsm { asm, .. } => asm.operands.iter().any(|o| {
                o.value && o.is_output && o.width == 8 && o.constraint == AsmConstraint::Fp
            }),
            // An argument part, or a SIMD instruction's 8-byte operand.
            _ => by.of(value).iter().any(|&u| {
                matches!(
                    func.insts[u as usize],
                    Inst::AggParts { .. } | Inst::SimdVal { .. } | Inst::VecBinop { bytes: 8, .. }
                )
            }),
        };
        if part {
            touched.push(off);
        }
        match carrier.get(&value) {
            Some(&s) => join(&mut parent, s, off),
            None => {
                carrier.insert(value, off);
            }
        }
    }
    touched.extend(func.vector_objects.iter().filter(|s| slots.contains(s)));
    let met: BTreeSet<i64> = touched.iter().map(|&s| root(&parent, s)).collect();
    slots.retain(|&s| met.contains(&root(&parent, s)));
    // The 64-bit integer reads that stay integers: lane reads of a vector.
    let int_reads = (func.insts.iter().enumerate())
        .filter_map(|(v, inst)| match slot_read(func, inst) {
            Some((off, LoadKind::I64)) if slots.contains(&off) && !bits(v as ValueId, &slots) => {
                Some(v as ValueId)
            }
            _ => None,
        })
        .collect();
    (slots, int_reads)
}

/// The whole `I64` accesses of `slots`, the memory reads stored into them
/// and the memory writes of what they hold, as `F64`; `int_reads` stay
/// integer reads, which `rewrite` makes lane reads.
fn retype_cells(func: &mut FunctionSsa, slots: &BTreeSet<i64>, int_reads: &BTreeSet<ValueId>) {
    let mut bits: BTreeSet<ValueId> = BTreeSet::new();
    for (v, inst) in func.insts.iter().enumerate() {
        if let Some((off, LoadKind::I64)) = slot_read(func, inst)
            && slots.contains(&off)
            && !int_reads.contains(&(v as ValueId))
        {
            bits.insert(v as ValueId);
        }
        if let Some((off, value, _)) = slot_write(func, inst)
            && slots.contains(&off)
            && matches!(
                func.insts[value as usize],
                Inst::Load {
                    kind: LoadKind::I64,
                    ..
                }
            )
        {
            bits.insert(value);
        }
    }
    for (v, inst) in func.insts.iter_mut().enumerate() {
        match inst {
            Inst::LoadLocal { kind, .. } | Inst::Load { kind, .. }
                if bits.contains(&(v as ValueId)) =>
            {
                *kind = LoadKind::F64
            }
            Inst::StoreLocal {
                off, disp: 0, kind, ..
            } if slots.contains(off) && *kind == StoreKind::I64 => *kind = StoreKind::F64,
            Inst::Store { value, kind, .. } if bits.contains(value) => *kind = StoreKind::F64,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::BinOp;

    /// Two comparisons of one shape, one of them marked to read the low
    /// words, are not one value.
    #[test]
    fn marks_separate_two_values_of_one_shape() {
        let lt = Inst::BinopI {
            op: BinOp::Lt,
            lhs: 0,
            rhs_imm: 5,
        };
        let mut f = FunctionSsa {
            insts: alloc::vec![Inst::Imm(0), lt.clone(), lt].into(),
            ..Default::default()
        };
        assert!(same_value(&f, 1, 2, 3));
        f.cmp32 = alloc::vec![false, true, false].into();
        assert!(!same_value(&f, 1, 2, 3));
    }

    /// A run of inserts over every lane does not read the vector it starts
    /// from, here the one of the iteration before. A run over some lanes does.
    #[test]
    fn a_vector_written_in_every_lane_starts_from_nothing() {
        use crate::badc_codegen::ir::{Block, Terminator};
        let start = |second_lane| {
            let insert = |vec, value, off| Inst::VecInsert {
                vec,
                value,
                off,
                kind: StoreKind::I64,
                bytes: 16,
            };
            let block = |inst_range, terminator| Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range,
                terminator,
            };
            let mut f = FunctionSsa {
                insts: alloc::vec![
                    Inst::VecConst {
                        bits: VecBits::splat(1, 8),
                        bytes: 16,
                    },
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64,
                    },
                    Inst::Phi {
                        incoming: alloc::vec![(0, 0), (1, 4)],
                        kind: LoadKind::V128,
                    },
                    insert(2, 1, 0),
                    insert(3, 1, second_lane),
                    Inst::VecExtract {
                        vec: 4,
                        off: 8,
                        kind: LoadKind::I64,
                        bytes: 16,
                    },
                ]
                .into(),
                blocks: alloc::vec![
                    block(0..2, Terminator::Jmp(1)),
                    block(
                        2..6,
                        Terminator::Bz {
                            cond: 5,
                            target: 1,
                            fall_through: 2,
                        },
                    ),
                    block(6..6, Terminator::Return(Some(5))),
                ]
                .into(),
                ..Default::default()
            };
            drop_covered_vectors(&mut f);
            let start = f.insts.iter().find_map(|i| match i {
                Inst::VecInsert { vec, off: 0, .. } => Some(f.insts[*vec as usize].clone()),
                _ => None,
            });
            let phis = (f.insts.iter()).filter(|i| matches!(i, Inst::Phi { .. }));
            (start, phis.count())
        };
        let (every, some) = (start(8), start(0));
        assert!(matches!(every, (Some(Inst::Undef), 0)), "{every:?}");
        assert!(matches!(some, (Some(Inst::Phi { .. }), 1)), "{some:?}");
    }

    /// The lanes read of a loaded vector are loads of their own, each lane
    /// once. A vector that something else reads, or one read in another block,
    /// stays whole.
    #[test]
    fn lanes_of_a_loaded_vector_are_loaded() {
        use crate::badc_codegen::ir::{Block, Terminator};
        let extract = |off, kind| Inst::VecExtract {
            vec: 1,
            off,
            kind,
            bytes: 32,
        };
        let insts = [
            Inst::ImmData(0),
            Inst::Load {
                addr: 0,
                disp: 8,
                kind: LoadKind::V256,
                volatile: false,
                align: 8,
                pc_rel: false,
            },
            extract(20, LoadKind::I32),
            extract(16, LoadKind::V128),
            extract(20, LoadKind::I32),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 2,
                rhs: 4,
            },
        ];
        let block = |inst_range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        };
        let loads = |blocks: Vec<Block>| {
            let mut f = FunctionSsa {
                insts: insts.to_vec().into(),
                blocks: blocks.into(),
                ..Default::default()
            };
            load_lanes(&mut f);
            let sum = (f.insts.iter()).find_map(|i| match i {
                Inst::Binop { lhs, rhs, .. } => Some((*lhs, *rhs)),
                _ => None,
            });
            let loads = f.insts.iter().filter_map(|i| match i {
                Inst::Load {
                    disp, kind, align, ..
                } => Some((*disp, *kind, *align)),
                _ => None,
            });
            (loads.collect::<Vec<_>>(), sum)
        };
        let whole = (8, LoadKind::V256, 8);
        let (found, sum) = loads(alloc::vec![block(0..6, Terminator::Return(Some(5)))]);
        let lanes = [(28, LoadKind::I32, 0), (24, LoadKind::V128, 8), whole];
        assert_eq!((&found[..], sum), (&lanes[..], Some((1, 1))));
        let (found, _) = loads(alloc::vec![block(0..6, Terminator::Return(Some(1)))]);
        assert_eq!(found, [whole]);
        let two = [
            block(0..2, Terminator::Jmp(1)),
            block(2..6, Terminator::Return(Some(5))),
        ];
        assert_eq!(loads(two.to_vec()).0, [whole]);
    }

    /// A lane load an insert takes as a double is read by no instruction as
    /// an integer: a dead reader that took it so is gone.
    #[test]
    fn a_lane_load_taken_as_a_double_keeps_no_integer_reader() {
        use crate::badc_codegen::ir::{Block, Terminator};
        let load = Inst::LoadLocal {
            disp: 0,
            off: 2,
            kind: LoadKind::I64,
            volatile: false,
        };
        let dead = Inst::BinopI {
            op: BinOp::Or,
            lhs: 1,
            rhs_imm: 0,
        };
        let insert = Inst::VecInsert {
            vec: 0,
            value: 1,
            off: 0,
            kind: StoreKind::I64,
            bytes: 16,
        };
        let mut f = FunctionSsa {
            insts: alloc::vec![Inst::Undef, load, dead, insert].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..4,
                terminator: Terminator::Return(Some(3)),
            }]
            .into(),
            ..Default::default()
        };
        fp_lane_loads(&mut f);
        assert!(matches!(
            f.insts[1],
            Inst::LoadLocal {
                kind: LoadKind::F64,
                ..
            }
        ));
        assert!(matches!(f.insts[2], Inst::Undef));
        assert!(matches!(
            f.insts[3],
            Inst::VecInsert {
                kind: StoreKind::F64,
                ..
            }
        ));
    }
}
