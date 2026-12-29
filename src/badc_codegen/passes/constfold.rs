//! Post-inline constant folding. The inliner substitutes call-site
//! immediates into callee bodies and materializes callee-narrows
//! extends on them (`splice_param_ref`), leaving `Extend(Imm)` /
//! `Binop(Imm, Imm)` / `BinopI(Imm, k)` chains no earlier stage
//! re-folds. Folding them lets the downstream matchers (`rotate`'s
//! constant-count arm, `constfold_branch`, the immediate-form
//! encoders) see plain `Inst::Imm` / `Inst::BinopI` shapes.
//!
//! Rewrites, in-place to a bounded fixed point:
//!   * `Extend { Imm }` -> `Imm` (sign-extended per kind);
//!   * `BinopI { int op, Imm lhs, k }` -> `Imm`;
//!   * `Binop { int op, Imm, Imm }` -> `Imm`;
//!   * `Binop { rhs = Imm }` -> `BinopI` for [`binopi_safe`] ops when
//!     the immediate encodes without a per-use scratch
//!     materialization or the `Imm` def has no other use;
//!   * `Binop { lhs = Imm }` -> the rhs-imm form via commutation or
//!     compare mirroring, then the rule above;
//!   * `Fneg { Imm }` -> `Imm` with the sign bit flipped;
//!   * `Neg { Imm }` -> the negated `Imm`, and `x * -1` / `0 - x` ->
//!     `Neg { x }`, which takes one instruction where the multiply
//!     takes three and needs no constant register;
//!   * a `VecExtract` of a lane a `VecInsert` wrote -> the inserted value
//!     read back as the extract's kind, past the inserts of other lanes,
//!     and of a zero vector -> `Imm(0)` ([`fold_lane_reads`]);
//!   * an integer SIMD row over constant 16-byte vectors -> its value
//!     where that is one 64-bit lane in both halves, and an integer lane
//!     read of it -> `Imm` ([`fold_constant_rows`]).
//!
//! Save for that sign flip, only a plain integer `Inst::Imm` whose
//! `f32_values` flag is clear participates: `ImmData` / `ImmCode` /
//! `ImmExtCode` / `BlockAddr` / `TlsAddr` / `LocalAddr` resolve to
//! addresses at emit time, and an f32 `Imm` carries the low-32 bit
//! pattern in the IR while the evaluator's register convention is
//! f64-widened. Division the evaluator computes but native code traps
//! on (`/ 0`, `i64::MIN / -1`) is refused by `eval::fold_binop`, so
//! folding never changes runtime behavior.
//!
//! Blocks and terminators are untouched and every rewrite is
//! in-place, so `inst_src` / `f32_values` stay parallel. Operand
//! `Imm`s made dead are reaped by the emit's use-count DCE.

use crate::badc_codegen::ir::eval;
use crate::badc_codegen::ir::{
    BinOp, FpCastKind, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, ValueId, VecBits,
    fp_to_int_sat, is_comparison_op,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::operands::{Readers, follow_redirects, operand_reads};
use crate::badc_codegen::ssa::reg_alloc::produces_fp_result;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

pub(crate) fn run(funcs: &mut [FunctionSsa]) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        run_one(func);
    });
}

/// Bound on fold rounds. A round resolves every chain whose defs
/// precede their uses on the inst tape; further rounds only pick up
/// cross-block back-references, which converge in practice within
/// two.
const MAX_ROUNDS: usize = 4;

pub(crate) fn run_one(func: &mut FunctionSsa) {
    // Under `FENV_ACCESS` on a floating operation runs as written (C17
    // F.8.4): no arithmetic, conversion or SIMD row of constants is
    // evaluated here.
    let fenv = func.fenv_access;
    for _ in 0..MAX_ROUNDS {
        let rows = !fenv && (fold_constant_lanes(func) | fold_constant_rows(func));
        let folded = fold_round(func) | rows;
        let lanes = fold_lane_reads(func);
        let forwarded = forward_identities(func);
        if !folded && !lanes && !forwarded {
            break;
        }
    }
    // After the rounds, which fold a round trip of a constant whole and
    // the lane reads of a constant vector's inserts.
    fold_constant_inserts(func);
    if !fenv {
        compared_truncations(func);
    }
    super::narrow::drop_unread_marks(func);
}

/// `(float)(int)x` that only comparisons read is `trunc(x)`: the two are
/// equal wherever the conversion to an integer is defined (C17 6.3.1.4p1)
/// but in the sign of a zero, which a comparison does not see, and the
/// truncation takes no integer round trip.
fn compared_truncations(func: &mut FunctionSsa) {
    let to_fp = |i: &Inst| {
        matches!(
            i,
            Inst::FpCast {
                kind: FpCastKind::IntToFp,
                ..
            }
        )
    };
    if !func.insts.iter().any(to_fp) {
        return;
    }
    let n = func.insts.len();
    let (mut read, mut compared) = (vec![false; n], vec![true; n]);
    for inst in &func.insts {
        let compare = matches!(inst, Inst::Binop { op, .. } if crate::badc_codegen::ir::is_fp_comparison_op(*op));
        inst.for_each_operand(|v| {
            if let Some(r) = read.get_mut(v as usize) {
                *r = true;
                compared[v as usize] &= compare;
            }
        });
    }
    for b in &func.blocks {
        b.terminator.for_each_operand(|v| {
            if let Some(c) = compared.get_mut(v as usize) {
                *c = false;
            }
        });
    }
    let f32 = |func: &FunctionSsa, v: ValueId| func.is_f32(v);
    for i in 0..n {
        let Inst::FpCast {
            kind: FpCastKind::IntToFp,
            value,
        } = func.insts[i]
        else {
            continue;
        };
        let int = match func.insts[value as usize] {
            Inst::Extend {
                value,
                kind: LoadKind::I32,
                ..
            } => value,
            _ => value,
        };
        if let Inst::FpCast {
            kind: FpCastKind::FpToInt,
            value: x,
        } = func.insts[int as usize]
            && read[i]
            && compared[i]
            && f32(func, x) == f32(func, i as ValueId)
        {
            let kind = match f32(func, x) {
                true => Intrinsic::Truncf,
                false => Intrinsic::Trunc,
            };
            func.insts[i] = Inst::Intrinsic {
                kind: kind as i64,
                args: alloc::vec![x],
            };
        }
    }
}

/// A constant written into a lane of an 8-byte vector that is itself a
/// constant -- zero, undefined, or a `VecConst` -- is the constant with that
/// lane replaced: the vector's one 64-bit lane, which the targets build
/// in a general register and move over whole. A splat of a constant is a
/// `VecConst` as well.
fn fold_constant_lanes(func: &mut FunctionSsa) -> bool {
    let mut changed = false;
    for i in 0..func.insts.len() {
        // A splat of a value that has become a constant.
        if let Inst::VecSplat { value, kind, bytes } = func.insts[i]
            && let Some(&Inst::Imm(imm)) = func.insts.get(value as usize)
            && (imm == 0 || kind == StoreKind::int_of_width(store_width(kind)))
        {
            let bits = VecBits::splat(imm, store_width(kind));
            func.insts[i] = Inst::VecConst { bits, bytes };
            changed = true;
            continue;
        }
        let Inst::VecInsert {
            vec,
            value,
            off,
            kind,
            bytes: 8,
        } = func.insts[i]
        else {
            continue;
        };
        let w = u32::from(store_width(kind));
        if !matches!(
            kind,
            StoreKind::I8 | StoreKind::I16 | StoreKind::I32 | StoreKind::I64
        ) || u32::from(off) + w > 8
        {
            continue;
        }
        let Some(&Inst::Imm(x)) = func.insts.get(value as usize) else {
            continue;
        };
        let base = match func.insts.get(vec as usize) {
            Some(Inst::Imm(0) | Inst::Undef) => 0u64,
            Some(&Inst::VecConst { bits, bytes: 8 }) => bits.halves()[0],
            _ => continue,
        };
        let mask = (u64::MAX >> (64 - 8 * w)) << (8 * u32::from(off));
        let merged = (base & !mask) | ((x as u64) << (8 * u32::from(off)) & mask);
        func.insts[i] = Inst::VecConst {
            bits: VecBits::splat(merged as i64, 8),
            bytes: 8,
        };
        changed = true;
    }
    changed
}

/// The 16 bytes of a whole-vector load from constant data at an address
/// and displacement, where the caller knows the data.
pub(crate) type ConstLoad<'a> = &'a dyn Fn(&FunctionSsa, ValueId, i32) -> Option<[u8; 16]>;

/// The 16 bytes of a constant vector `v`, or `None`: a `VecConst`, zero, a
/// load `load` resolves, integer constants inserted into a constant (or into
/// an undefined vector every byte of which the inserts write), or an integer
/// SIMD row over constants ([`crate::badc_codegen::simd::eval_constant`]);
/// `depth` bounds the operands followed.
fn vector_bytes(func: &FunctionSsa, v: ValueId, depth: u32, load: ConstLoad) -> Option<[u8; 16]> {
    let (bytes, known) = vector_bytes_known(func, v, depth, load)?;
    (known == u16::MAX).then_some(bytes)
}

/// [`vector_bytes`] with the mask of the bytes it determines.
fn vector_bytes_known(
    func: &FunctionSsa,
    v: ValueId,
    depth: u32,
    load: ConstLoad,
) -> Option<([u8; 16], u16)> {
    if depth == 0 {
        return None;
    }
    match *func.insts.get(v as usize)? {
        Inst::Imm(0) => Some(([0; 16], u16::MAX)),
        Inst::Undef => Some(([0; 16], 0)),
        Inst::VecConst { bits, bytes: 16 } => Some((bits.to_le_bytes(), u16::MAX)),
        Inst::Copy { value, .. } => vector_bytes_known(func, value, depth - 1, load),
        Inst::Load {
            addr,
            disp,
            kind: LoadKind::V128,
            volatile: false,
            ..
        } => load(func, addr, disp).map(|o| (o, u16::MAX)),
        Inst::VecInsert {
            vec,
            value,
            off,
            kind,
            bytes: 16,
        } => {
            let (mut o, mut known) = vector_bytes_known(func, vec, depth - 1, load)?;
            let w = usize::from(store_width(kind));
            let lane = match (func.insts.get(value as usize)?, kind) {
                (
                    &Inst::Imm(x),
                    StoreKind::I8 | StoreKind::I16 | StoreKind::I32 | StoreKind::I64,
                ) => x,
                (&Inst::VecConst { bits, bytes: 8 }, StoreKind::F64) => bits.halves()[0] as i64,
                _ => return None,
            };
            let at = usize::from(off);
            if at + w > 16 {
                return None;
            }
            o[at..at + w].copy_from_slice(&lane.to_le_bytes()[..w]);
            known |= (u16::MAX >> (16 - w)) << at;
            Some((o, known))
        }
        Inst::SimdVal { op, imm, ref args } => {
            let ops: Option<Vec<[u8; 16]>> = args
                .iter()
                .map(|&a| vector_bytes(func, a, depth - 1, load))
                .collect();
            crate::badc_codegen::simd::eval_constant(op, imm, &ops?).map(|o| (o, u16::MAX))
        }
        _ => None,
    }
}

fn fold_constant_rows(func: &mut FunctionSsa) -> bool {
    fold_constant_rows_with(func, &|_, _, _| None)
}

/// An integer SIMD row over constant 16-byte vectors -- `load` resolving
/// the loads of constant data -- is the `VecConst` of its value, and one
/// whose value is an integer (a lane extract, a sign mask) that `Imm`; an
/// integer lane read of any such row is the lane's constant, extended as the
/// read takes it.
pub(crate) fn fold_constant_rows_with(func: &mut FunctionSsa, load: ConstLoad) -> bool {
    let mut changed = false;
    for i in 0..func.insts.len() {
        match func.insts[i] {
            Inst::SimdVal { op, imm, ref args } => {
                let int = match args[..] {
                    [a] => vector_bytes(func, a, 8, load)
                        .and_then(|a| crate::badc_codegen::simd::eval_constant_int(op, imm, &a)),
                    _ => None,
                };
                let vector = || vector_bytes(func, i as ValueId, 8, load);
                let bits = |o| Inst::VecConst {
                    bits: VecBits::from_le_bytes(o),
                    bytes: 16,
                };
                if let Some(value) = int.map(Inst::Imm).or_else(|| vector().map(bits)) {
                    func.insts[i] = value;
                    changed = true;
                }
            }
            Inst::VecExtract {
                vec,
                off,
                kind,
                bytes: 16,
            } if matches!(func.insts.get(vec as usize), Some(Inst::SimdVal { .. })) => {
                let Some(o) = vector_bytes(func, vec, 8, load) else {
                    continue;
                };
                let at = usize::from(off);
                let le = |n: usize| -> Option<u64> {
                    let mut b = [0u8; 8];
                    b[..n].copy_from_slice(o.get(at..at + n)?);
                    Some(u64::from_le_bytes(b))
                };
                let x = match kind {
                    LoadKind::I8 => le(1).map(|x| x as i8 as i64),
                    LoadKind::U8 => le(1).map(|x| x as i64),
                    LoadKind::I16 => le(2).map(|x| x as i16 as i64),
                    LoadKind::U16 => le(2).map(|x| x as i64),
                    LoadKind::I32 => le(4).map(|x| x as i32 as i64),
                    LoadKind::U32 => le(4).map(|x| x as i64),
                    LoadKind::I64 => le(8).map(|x| x as i64),
                    _ => None,
                };
                if let Some(x) = x {
                    func.insts[i] = Inst::Imm(x);
                    changed = true;
                }
            }
            _ => {}
        }
    }
    changed
}

/// Constants inserted into a 16-byte constant vector, each insert read by the
/// next alone, are the constant with these lanes.
fn fold_constant_inserts(func: &mut FunctionSsa) -> bool {
    let mut uses = vec![0u32; func.insts.len()];
    for inst in &func.insts {
        inst.for_each_operand(|v| {
            if let Some(u) = uses.get_mut(v as usize) {
                *u += 1;
            }
        });
    }
    for b in &func.blocks {
        b.terminator.for_each_operand(|v| {
            if let Some(u) = uses.get_mut(v as usize) {
                *u += 1;
            }
        });
    }
    // The insert at `i` of an integer constant into a 16-byte vector: its
    // vector and the lane written, as a mask and the bits.
    let lane = |func: &FunctionSsa, i: ValueId| -> Option<(ValueId, u128, u128)> {
        let Inst::VecInsert {
            vec,
            value,
            off,
            kind,
            bytes: 16,
        } = func.insts[i as usize]
        else {
            return None;
        };
        // The constant of a floating lane is its bits.
        if store_width(kind) > 8 {
            return None;
        }
        let w = u32::from(store_width(kind));
        let Some(&Inst::Imm(x)) = func.insts.get(value as usize) else {
            return None;
        };
        let at = 8 * u32::from(off);
        let mask = (u128::MAX >> (128 - 8 * w)) << at;
        Some((vec, mask, (u128::from(x as u64) << at) & mask))
    };
    // A chain is folded from its end: an insert another one writes over is
    // inside a chain.
    let mut inner = vec![false; func.insts.len()];
    for i in 0..func.insts.len() {
        if let Some((vec, ..)) = lane(func, i as ValueId)
            && let Some(x) = inner.get_mut(vec as usize)
        {
            *x = true;
        }
    }
    let mut changed = false;
    for last in 0..func.insts.len() {
        if uses[last] == 0 || inner[last] {
            continue;
        }
        let mut chain = Vec::new();
        let (mut at, mut known, mut bits) = (last as ValueId, 0u128, 0u128);
        let base = loop {
            let Some((vec, mask, x)) = lane(func, at) else {
                break None;
            };
            if !chain.is_empty() && uses[at as usize] != 1 {
                break None;
            }
            chain.push(at);
            // A lane written later wins over one written before it.
            bits |= x & !known;
            known |= mask;
            match func.insts[vec as usize] {
                Inst::Imm(0) | Inst::Undef => break Some(0u128),
                Inst::VecConst { bits, bytes: 16 } => {
                    break Some(u128::from_le_bytes(bits.to_le_bytes()));
                }
                _ => at = vec,
            }
        };
        let Some(base) = base else { continue };
        let v = (base & !known) | bits;
        func.insts[last] = Inst::VecConst {
            bits: VecBits::from_le_bytes(v.to_le_bytes()),
            bytes: 16,
        };
        changed = true;
    }
    changed
}

/// Bytes a lane insert of `kind` writes.
fn store_width(kind: StoreKind) -> u8 {
    match kind {
        StoreKind::I8 => 1,
        StoreKind::I16 => 2,
        StoreKind::I32 | StoreKind::F32 => 4,
        StoreKind::V128 => 16,
        StoreKind::V256 => 32,
        StoreKind::V512 => 64,
        _ => 8,
    }
}

/// Inserts `fold_lane_reads` looks through for the lane it reads.
const LANE_DEPTH: u32 = 64;

/// A 16-byte vector built as its low 8 bytes inserted into zero and its
/// high 8 bytes inserted over that, when the zero and the low insert have
/// no other reader: every byte is written, so the zero is undefined and the
/// low insert needs no clearing of the bytes above its lane.
fn blank_under_pairs(func: &mut FunctionSsa) -> bool {
    let mut uses = vec![0u32; func.insts.len()];
    let mut count = |v: ValueId| {
        if let Some(u) = uses.get_mut(v as usize) {
            *u += 1;
        }
    };
    func.insts
        .iter()
        .for_each(|inst| inst.for_each_operand(&mut count));
    func.blocks
        .iter()
        .for_each(|b| b.terminator.for_each_operand(&mut count));
    let mut changed = false;
    for i in 0..func.insts.len() {
        let low = crate::badc_codegen::ssa::vector_slots::pair_low(func, &uses, &func.insts[i]);
        if let Some(low) = low
            && let Inst::VecInsert { vec: zero, .. } = func.insts[low as usize]
            && uses[zero as usize] == 1
            && matches!(func.insts[zero as usize], Inst::Imm(0))
        {
            func.insts[zero as usize] = Inst::Undef;
            changed = true;
        }
    }
    changed
}

/// Rewrite each `VecExtract` whose lane the vector's inserts determine:
/// the value an insert of the same lane and width wrote, read back as the
/// extract's kind reads it from memory (a sign or zero extension of its low
/// bytes, or the value itself), looking past inserts of disjoint lanes; a
/// lane inside a 128-bit part written whole, that lane of the part; a lane
/// of a zero vector, zero, and of an undefined one, undefined. A lane
/// insert over an insert of the same
/// lane takes that insert's vector. Returns whether anything was rewritten.
fn fold_lane_reads(func: &mut FunctionSsa) -> bool {
    let mut changed = blank_under_pairs(func);
    // A lane written over the same lane of an insert writes over that
    // insert's vector.
    for i in 0..func.insts.len() {
        let Inst::VecInsert { vec, off, kind, .. } = func.insts[i] else {
            continue;
        };
        if let Inst::VecInsert {
            vec: base,
            off: at,
            kind: under,
            ..
        } = func.insts[vec as usize]
            && at == off
            && store_width(under) == store_width(kind)
            && let Inst::VecInsert { vec, .. } = &mut func.insts[i]
        {
            *vec = base;
            changed = true;
        }
    }
    'reads: for i in 0..func.insts.len() {
        let Inst::VecExtract {
            mut vec, off, kind, ..
        } = func.insts[i]
        else {
            continue;
        };
        let read = vec;
        let width = match kind {
            LoadKind::F32 => 4,
            LoadKind::F64 => 8,
            LoadKind::V128 => 16,
            k => match k.int_bytes() {
                Some(n) => n,
                None => continue,
            },
        };
        let mut found = None;
        for _ in 0..LANE_DEPTH {
            match func.insts[vec as usize] {
                Inst::VecInsert {
                    vec: base,
                    value,
                    off: at,
                    kind: stored,
                    ..
                } => {
                    let n = store_width(stored);
                    if at == off && n == width {
                        found = Some((value, stored));
                        break;
                    }
                    if at + n <= off || off + width <= at {
                        vec = base;
                        continue;
                    }
                    // A lane of a part written whole is that lane of the part.
                    if stored == StoreKind::V128 && at <= off && off + width <= at + 16 {
                        func.insts[i] = Inst::VecExtract {
                            vec: value,
                            off: off - at,
                            kind,
                            bytes: 16,
                        };
                        changed = true;
                        continue 'reads;
                    }
                    break;
                }
                // Every lane of a splat is its value.
                Inst::VecSplat {
                    value,
                    kind: stored,
                    ..
                } => {
                    if store_width(stored) == width {
                        found = Some((value, stored));
                    }
                    break;
                }
                // And of a constant, its bytes at the offset the read takes
                // within the pattern.
                Inst::VecConst { bits, .. } => {
                    let [low, high] = bits.halves();
                    let half = if off % 16 < 8 { low } else { high };
                    if off % 8 + width > 8 {
                        break;
                    }
                    let lane = half >> (8 * u32::from(off % 8));
                    let read = match kind {
                        LoadKind::I8 => Some(lane as i8 as i64),
                        LoadKind::U8 => Some(lane as u8 as i64),
                        LoadKind::I16 => Some(lane as i16 as i64),
                        LoadKind::U16 => Some(lane as u16 as i64),
                        LoadKind::I32 => Some(lane as i32 as i64),
                        LoadKind::U32 => Some(lane as u32 as i64),
                        LoadKind::I64 => Some(lane as i64),
                        _ => None,
                    };
                    if let Some(k) = read {
                        func.insts[i] = Inst::Imm(k);
                        changed = true;
                    }
                    break;
                }
                Inst::Imm(0) if !matches!(kind, LoadKind::F32 | LoadKind::F64) => {
                    func.insts[i] = Inst::Imm(0);
                    changed = true;
                    break;
                }
                // A lane of an undefined vector is undefined.
                Inst::Undef => {
                    func.insts[i] = Inst::Undef;
                    changed = true;
                    break;
                }
                Inst::Copy { value, .. } => vec = value,
                _ => break,
            }
        }
        // Past inserts of other lanes the read takes the vector it reached,
        // which a fold of that vector's lanes then sees.
        let Some((value, stored)) = found else {
            if vec != read
                && let Inst::VecExtract { vec: v, .. } = &mut func.insts[i]
            {
                *v = vec;
                changed = true;
            }
            continue;
        };
        let float = matches!(stored, StoreKind::F32 | StoreKind::F64);
        func.insts[i] = match kind {
            LoadKind::F32 | LoadKind::F64 if float => Inst::Copy { value, is_fp: true },
            LoadKind::V128 if stored == StoreKind::V128 => Inst::Copy { value, is_fp: true },
            LoadKind::I64 if !float => Inst::Copy {
                value,
                is_fp: false,
            },
            LoadKind::I32 | LoadKind::I16 | LoadKind::I8 if !float => Inst::Extend {
                value,
                kind,
                nsw: false,
            },
            LoadKind::U32 | LoadKind::U16 | LoadKind::U8 if !float => Inst::BinopI {
                op: BinOp::And,
                lhs: value,
                rhs_imm: (1i64 << (8 * width)) - 1,
            },
            _ => continue,
        };
        changed = true;
    }
    changed
}

/// Producer depth `is_bool_value` chases through phis and extends.
const BOOL_DEPTH: u32 = 8;

/// Whether `v` is provably 0 or 1: a comparison result, a 0/1
/// constant, or a phi / integer-extend chain of such. Phi cycles
/// terminate on the depth bound.
fn is_bool_value(func: &FunctionSsa, v: ValueId, depth: u32) -> bool {
    if depth == 0 || v == NO_VALUE {
        return false;
    }
    if func.is_f32(v) {
        return false;
    }
    match func.insts.get(v as usize) {
        Some(Inst::Imm(k)) => *k == 0 || *k == 1,
        Some(Inst::Binop { op, .. }) | Some(Inst::BinopI { op, .. }) => is_comparison_op(*op),
        Some(Inst::SimdVal { op, .. }) => crate::badc_codegen::simd::int_bits(*op) == Some(1),
        Some(Inst::Extend { value, kind, .. }) => {
            !matches!(kind, LoadKind::F32 | LoadKind::F64) && is_bool_value(func, *value, depth - 1)
        }
        Some(Inst::Phi { incoming, kind }) => {
            !matches!(kind, LoadKind::F32 | LoadKind::F64)
                && !incoming.is_empty()
                && incoming
                    .iter()
                    .all(|&(_, s)| is_bool_value(func, s, depth - 1))
        }
        _ => false,
    }
}

/// The operand an instruction reproduces bit for bit, if any: `x != 0`
/// over a provably 0/1 `x` (`is_bool_value`) -- the short-circuit lowering
/// re-normalizes an `&&` / `||` operand a comparison or `!` already
/// normalized -- an integer operation by its identity constant, `x & x` /
/// `x | x`, the low word of an address that has no more, two tests of which
/// one implies the other, a copy between general
/// registers, a merge of one value ([`merged_value`]), the bits of a double
/// read back as the double, and an [`Inst::NonZero`] that says nothing new.
fn forwarded_operand(func: &FunctionSsa, idx: usize) -> Option<ValueId> {
    if func.is_f32(idx as ValueId) {
        return None;
    }
    if let Inst::Copy {
        value,
        is_fp: false,
    } = func.insts[idx]
        && !func.is_f32(value)
        && func
            .insts
            .get(value as usize)
            .is_some_and(|i| !produces_fp_result(i))
    {
        return Some(value);
    }
    if let Some(v) = merged_value(func, idx) {
        return Some(v);
    }
    // The bits of a double as an integer and back, or the other way round.
    if let Inst::FpCast { kind, value } = func.insts[idx]
        && let Some(&Inst::FpCast {
            kind: inner,
            value: v,
        }) = func.insts.get(value as usize)
        && matches!(
            (kind, inner),
            (FpCastKind::BitsFp, FpCastKind::FpBits) | (FpCastKind::FpBits, FpCastKind::BitsFp)
        )
        && !func.is_f32(v)
    {
        return Some(v);
    }
    // What is not zero without a statement of it needs none.
    if let Inst::NonZero(v) = func.insts[idx]
        && matches!(
            func.insts.get(v as usize),
            Some(Inst::NonZero(_) | Inst::LocalAddr(_) | Inst::Imm(1..))
        )
    {
        return Some(v);
    }
    if let Inst::Binop {
        op: BinOp::And | BinOp::Or,
        lhs,
        rhs,
    } = func.insts[idx]
        && lhs == rhs
    {
        return Some(lhs);
    }
    if let Inst::Binop {
        op: BinOp::And,
        lhs,
        rhs,
    } = func.insts[idx]
        && let Some(v) = implying_test(func, lhs, rhs)
    {
        return Some(v);
    }
    let (op, lhs, imm) = match &func.insts[idx] {
        Inst::BinopI { op, lhs, rhs_imm } => (*op, *lhs, *rhs_imm),
        Inst::Binop { op, lhs, rhs } => (*op, *lhs, imm_of(func, *rhs)?),
        _ => return None,
    };
    let identity = match op {
        BinOp::Ne => imm == 0 && is_bool_value(func, lhs, BOOL_DEPTH),
        BinOp::Add | BinOp::Sub | BinOp::Or | BinOp::Xor => imm == 0,
        BinOp::Shl | BinOp::Shr | BinOp::Shru => imm == 0,
        BinOp::Mul | BinOp::Div | BinOp::Divu => imm == 1,
        BinOp::And => imm == -1 || imm == 0xffff_ffff && is_short_address(func, lhs),
        _ => false,
    };
    identity.then_some(lhs)
}

/// Whether `v` is an address that its low 32 bits hold: one of an object of
/// the frame or of the program, inside the object, of a function, or of a
/// thread's storage, where addresses have 32 bits. A sum with any other value
/// can leave the address space, and wraps in it.
fn is_short_address(func: &FunctionSsa, v: ValueId) -> bool {
    let of = |v: ValueId| func.insts.get(v as usize);
    func.short_addresses
        && match of(v) {
            Some(
                Inst::LocalAddr(_)
                | Inst::ImmData(_)
                | Inst::ImmCode(_)
                | Inst::ImmExtCode(_)
                | Inst::TlsAddr(_),
            ) => true,
            Some(&Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            }) => match of(lhs) {
                Some(&Inst::LocalAddr(base)) => {
                    let object = func.multi_cell_slots.iter().find(|o| o.0 == base);
                    (0..=8 * object.map_or(1, |o| o.1)).contains(&rhs_imm)
                }
                _ => false,
            },
            _ => false,
        }
}

/// The one integer that a phi has from every edge, or from every one that
/// does not bring the phi itself. Its definition dominates the edges, and
/// with them the phi. A phi with one edge stays: a branch on its value there
/// decides the tests of it (`merge_blocks::forward_phis`).
fn merged_value(func: &FunctionSsa, idx: usize) -> Option<ValueId> {
    let Inst::Phi {
        incoming,
        kind: LoadKind::I64,
    } = &func.insts[idx]
    else {
        return None;
    };
    let mut values = (incoming.iter().map(|i| i.1)).filter(|&v| v != idx as ValueId);
    let v = values.next()?;
    let is_one = incoming.len() > 1 && values.all(|other| other == v);
    let inst = func.insts.get(v as usize)?;
    (is_one && !produces_fp_result(inst)).then_some(v)
}

/// The operand of `a & b` that implies the other: `x < 0` or `x > 0` beside
/// `x != 0`, both of the same width.
fn implying_test(func: &FunctionSsa, a: ValueId, b: ValueId) -> Option<ValueId> {
    let test = |v: ValueId| match func.insts.get(v as usize) {
        Some(&Inst::BinopI {
            op,
            lhs,
            rhs_imm: 0,
        }) => Some((op, (lhs, func.marks(v).cmp32))),
        _ => None,
    };
    let ((op_a, x), (op_b, y)) = (test(a)?, test(b)?);
    let implies = |op, other| matches!(op, BinOp::Lt | BinOp::Gt) && other == BinOp::Ne;
    if x != y {
        return None;
    }
    match (implies(op_a, op_b), implies(op_b, op_a)) {
        (true, _) => Some(a),
        (_, true) => Some(b),
        _ => None,
    }
}

/// The operand of `v`'s definition when that definition is a negate.
fn negated_value(func: &FunctionSsa, v: ValueId) -> Option<ValueId> {
    match func.insts.get(v as usize) {
        Some(Inst::Neg(x)) => Some(*x),
        _ => None,
    }
}

/// The operand of a doubly-applied negation: `-(-x)` is `x` for every
/// two's-complement value, the type minimum included.
fn double_negate_operand(func: &FunctionSsa, idx: usize) -> Option<ValueId> {
    let Inst::Neg(v) = func.insts[idx] else {
        return None;
    };
    match func.insts.get(v as usize) {
        Some(Inst::Neg(inner)) => Some(*inner),
        _ => None,
    }
}

/// The arm a select yields when that does not depend on its condition's
/// value at run time: the condition is a constant, or both arms are one
/// value.
fn select_arm(func: &FunctionSsa, idx: usize) -> Option<ValueId> {
    let Inst::Select { cond, a, b, .. } = func.insts[idx] else {
        return None;
    };
    if a == b {
        return Some(a);
    }
    match func.insts.get(cond as usize) {
        Some(Inst::Imm(k)) => Some(if *k != 0 { a } else { b }),
        _ => None,
    }
}

/// Redirect every consumer of an instruction [`forwarded_operand`],
/// [`double_negate_operand`] or [`select_arm`] answers to that operand,
/// leaving the instruction dead. The operand dominates each redirected
/// use, since it dominates the instruction.
/// Returns whether any operand actually changed.
/// The operand a whole-vector operation with a zero or all-ones operand
/// equals: `a + 0`, `a - 0`, `a | 0`, `a ^ 0` and `a & ~0` are `a`; `a & 0`
/// is the zero and `a | ~0` the all-ones constant. A zero is the zero fill
/// a promoted vector takes (`Imm(0)`) or a constant splat of zero.
fn vector_identity(func: &FunctionSsa, i: usize) -> Option<ValueId> {
    let Inst::VecBinop { op, lhs, rhs, .. } = func.insts[i] else {
        return None;
    };
    let splat = |v: ValueId| match func.insts.get(v as usize) {
        Some(Inst::Imm(0)) => Some(0u64),
        Some(&Inst::VecConst { bits, .. }) => match bits {
            VecBits::ZERO => Some(0),
            VecBits::ONES => Some(u64::MAX),
            _ => None,
        },
        _ => None,
    };
    let constant = |v: ValueId| matches!(func.insts.get(v as usize), Some(Inst::VecConst { .. }));
    match (op, splat(lhs), splat(rhs)) {
        (BinOp::Add | BinOp::Or | BinOp::Xor, _, Some(0)) | (BinOp::Sub, _, Some(0)) => Some(lhs),
        (BinOp::Add | BinOp::Or | BinOp::Xor, Some(0), _) => Some(rhs),
        (BinOp::And, _, Some(u64::MAX)) => Some(lhs),
        (BinOp::And, Some(u64::MAX), _) => Some(rhs),
        (BinOp::And, _, Some(0)) if constant(rhs) => Some(rhs),
        (BinOp::And, Some(0), _) if constant(lhs) => Some(lhs),
        (BinOp::Or, _, Some(u64::MAX)) => Some(rhs),
        (BinOp::Or, Some(u64::MAX), _) => Some(lhs),
        _ => None,
    }
}

/// Read each operand `v` as `redirect[v]`, following chains; whether any changed.
fn apply_redirects(func: &mut FunctionSsa, redirect: &mut [Option<ValueId>]) -> bool {
    follow_redirects(redirect);
    func.map_operands(|v| redirect.get(v as usize).copied().flatten().unwrap_or(v))
}

fn forward_identities(func: &mut FunctionSsa) -> bool {
    let n = func.insts.len();
    let mut redirect: Vec<Option<ValueId>> = (0..n)
        .map(|i| {
            forwarded_operand(func, i)
                .or_else(|| double_negate_operand(func, i))
                .or_else(|| select_arm(func, i))
                .or_else(|| vector_identity(func, i))
        })
        .collect();
    if !redirect.iter().any(Option::is_some) {
        return false;
    }
    apply_redirects(func, &mut redirect)
}

/// The constant the operation `v` computes from `l` and `r`: a comparison
/// or a division marked for its 32-bit form reads the low words, as the
/// emitted compare or division does, since its operands may have lost the
/// extensions the mark made redundant.
fn fold_binop_of(func: &FunctionSsa, v: ValueId, op: BinOp, l: i64, r: i64) -> Option<i64> {
    if crate::badc_codegen::ir::is_fp_comparison_op(op) {
        return fold_fp_compare(func, v, op, l, r);
    }
    if super::narrow::is_narrow_div(func, v) {
        return super::narrow::fold_div32(op, l, r);
    }
    super::narrow::fold_at_width(op, l, r, super::narrow::is_cmp32(&func.cmp32, v))
}

/// A floating comparison `v` of the constants `l` and `r`, at the
/// operands' precision: with neither a NaN it raises no exception (IEEE
/// 754 5.11), so its result is fixed.
fn fold_fp_compare(func: &FunctionSsa, v: ValueId, op: BinOp, l: i64, r: i64) -> Option<i64> {
    let Inst::Binop { lhs, .. } = *func.insts.get(v as usize)? else {
        return None;
    };
    let single = func.is_f32(lhs);
    let value = |bits: i64| {
        if single {
            f64::from(f32::from_bits(bits as u32))
        } else {
            f64::from_bits(bits as u64)
        }
    };
    let (a, b) = (value(l), value(r));
    if a.is_nan() || b.is_nan() {
        return None;
    }
    let holds = match crate::badc_codegen::ir::fp_relation(op) {
        BinOp::Feq => a == b,
        BinOp::Fne | BinOp::Fone => a != b,
        BinOp::Flt => a < b,
        BinOp::Fgt => a > b,
        BinOp::Fle => a <= b,
        BinOp::Fge => a >= b,
        BinOp::Funo => false,
        _ => return None,
    };
    Some(i64::from(holds))
}

/// Node budget for one per-incoming evaluation. A shared operand is
/// re-evaluated per use, so the budget caps a wide expression tree
/// rather than its depth alone; it also terminates the recursion.
const SELECT_EVAL_BUDGET: u32 = 96;

/// Evaluate `v` with `pivot` bound to `bind`, over the same integer
/// `Extend` / `Bswap` / `BitCount` / `BinopI` / `Binop` set [`fold_round`]
/// folds. Any other def, and any operand the shared resolver cannot pin to
/// an integer immediate, makes the value unknown.
fn eval_with(
    func: &FunctionSsa,
    v: ValueId,
    pivot: ValueId,
    bind: i64,
    budget: &mut u32,
) -> Option<i64> {
    *budget = budget.checked_sub(1)?;
    if v == pivot {
        return Some(bind);
    }
    if let Some(k) = imm_of(func, v) {
        return Some(k);
    }
    if func.is_f32(v) {
        return None;
    }
    match *func.insts.get(v as usize)? {
        Inst::Extend { value, kind, .. } => Some(eval::eval_extend(
            eval_with(func, value, pivot, bind, budget)?,
            kind,
        )),
        Inst::Bswap { value, width } => Some(eval::eval_bswap(
            eval_with(func, value, pivot, bind, budget)?,
            width,
        )),
        Inst::BitCount { op, value, width } => Some(eval::eval_bit_count(
            op,
            eval_with(func, value, pivot, bind, budget)?,
            width,
        )),
        Inst::BinopI { op, lhs, rhs_imm } => fold_binop_of(
            func,
            v,
            op,
            eval_with(func, lhs, pivot, bind, budget)?,
            rhs_imm,
        ),
        Inst::Binop { op, lhs, rhs } => {
            let l = eval_with(func, lhs, pivot, bind, budget)?;
            let r = eval_with(func, rhs, pivot, bind, budget)?;
            fold_binop_of(func, v, op, l, r)
        }
        _ => None,
    }
}

/// Nesting budget and value-set cap for [`select_values`]. Nested `?:`
/// merges a phi into a phi, so the walk crosses a few levels; the cap
/// bounds the per-consumer evaluation count. The budget also terminates
/// the walk over a loop phi, which reaches itself.
const SELECT_SET_DEPTH: u32 = 4;
const SELECT_SET_MAX: usize = 8;

/// Accumulate the distinct integer constants `v` can produce: an
/// immediate, or the union over a phi's incomings. False when any
/// incoming is not one of those, when the set exceeds the cap, or on an
/// FP-kind phi, whose incomings are bit patterns the integer evaluator
/// must not compute on.
fn collect_select_values(func: &FunctionSsa, v: ValueId, depth: u32, out: &mut Vec<i64>) -> bool {
    if let Some(k) = imm_of(func, v) {
        if !out.contains(&k) {
            out.push(k);
        }
        return out.len() <= SELECT_SET_MAX;
    }
    let Some(Inst::Phi { incoming, kind }) = func.insts.get(v as usize) else {
        return false;
    };
    if matches!(kind, LoadKind::F32 | LoadKind::F64) || depth == 0 {
        return false;
    }
    incoming
        .iter()
        .all(|&(_, iv)| collect_select_values(func, iv, depth - 1, out))
}

/// The set of integer constants a phi can produce, when it can produce
/// more than one. An all-agreeing phi resolves through [`imm_of`]
/// already, so it is left to [`fold_round`].
fn select_values(func: &FunctionSsa, v: ValueId) -> Option<Vec<i64>> {
    if !matches!(func.insts.get(v as usize), Some(Inst::Phi { .. })) {
        return None;
    }
    let mut values = Vec::new();
    if !collect_select_values(func, v, SELECT_SET_DEPTH, &mut values) {
        return None;
    }
    (values.len() > 1).then_some(values)
}

/// Fold a consumer of a select whose result is the same for every value
/// the select can produce: `> 3ul` on a `c ? 1 : 0` is 0 either way, and
/// so is a mask selecting none of the bits the incomings set. The
/// condition stays unknown; the consumer does not depend on it. Walks
/// forward from each select, so the cost tracks its use chain and a
/// consumer folds at any distance down it -- an intermediate whose own
/// value differs per incoming is walked through, not folded.
///
/// -O only: such a value is not a constant expression (C99 6.6), so this
/// is the optimizer proving the consumer invariant, never the front end
/// widening what it accepts.
pub(crate) fn fold_selects(func: &mut FunctionSsa) -> bool {
    let selects: Vec<(ValueId, Vec<i64>)> = (0..func.insts.len() as ValueId)
        .filter_map(|v| select_values(func, v).map(|values| (v, values)))
        .collect();
    if selects.is_empty() {
        return false;
    }
    let users = Readers::of_function(func);
    // Per-walk visited marks, stamped with the walk's index so the reset
    // between selects is free rather than a scan of the whole tape.
    let mut seen = vec![0u32; func.insts.len()];
    let mut queue: Vec<ValueId> = Vec::new();
    let mut changed = false;
    for (walk, (pivot, values)) in selects.iter().enumerate() {
        let stamp = walk as u32 + 1;
        queue.clear();
        queue.extend_from_slice(users.of(*pivot));
        while let Some(u) = queue.pop() {
            if core::mem::replace(&mut seen[u as usize], stamp) == stamp {
                continue;
            }
            if !matches!(
                func.insts[u as usize],
                Inst::Extend { .. }
                    | Inst::Bswap { .. }
                    | Inst::BitCount { .. }
                    | Inst::BinopI { .. }
                    | Inst::Binop { .. }
            ) {
                continue;
            }
            if !func.is_f32(u) {
                let mut uniform = None;
                for &bind in values {
                    let mut budget = SELECT_EVAL_BUDGET;
                    match eval_with(func, u, *pivot, bind, &mut budget) {
                        Some(k) if uniform.is_none_or(|prev| prev == k) => uniform = Some(k),
                        _ => {
                            uniform = None;
                            break;
                        }
                    }
                }
                if let Some(k) = uniform {
                    func.insts[u as usize] = Inst::Imm(k);
                    changed = true;
                }
            }
            queue.extend_from_slice(users.of(u));
        }
    }
    changed
}

/// Program-level facts for deciding that a symbol address is non-null:
/// the referent must be defined in this unit and not weak. An undefined
/// symbol may bind to address zero (a weak reference by ELF rule, any
/// extern under a model that places objects at absolute addresses), and
/// a weak definition is preemptible, so both stay out.
pub(crate) struct AddrFacts {
    /// Parser-symbol indices with a non-weak definition in this unit.
    nonnull_syms: BTreeSet<u32>,
    /// Entry PCs of non-weak functions defined in this unit. An extern
    /// function referenced by address carries a placeholder ent_pc with
    /// no body, so membership -- not the extern-ref table -- is what
    /// separates the two.
    nonnull_code_pcs: BTreeSet<usize>,
    /// Data-segment `[lo, hi)` ranges of weak definitions; an `ImmData`
    /// offset inside one is preemptible storage.
    weak_data: Vec<(i64, i64)>,
    /// As `weak_data`, for the TLS block.
    weak_tls: Vec<(i64, i64)>,
}

impl AddrFacts {
    /// Whether the function at `pc` is defined in this unit and not weak, so
    /// its address compares unequal to a null pointer.
    pub(crate) fn code_is_nonnull(&self, pc: usize) -> bool {
        self.nonnull_code_pcs.contains(&pc)
    }
}

pub(crate) fn addr_facts(program: &crate::badc_codegen::program::Program) -> AddrFacts {
    use crate::badc_codegen::symbol::SymbolClass;
    let mut facts = AddrFacts {
        nonnull_syms: BTreeSet::new(),
        nonnull_code_pcs: BTreeSet::new(),
        weak_data: Vec::new(),
        weak_tls: Vec::new(),
    };
    for (i, s) in program.symbols.iter().enumerate() {
        if !s.defined_here {
            continue;
        }
        if !s.is_weak {
            facts.nonnull_syms.insert(i as u32);
            if s.class == SymbolClass::Fun as i64 {
                facts.nonnull_code_pcs.insert(s.val as usize);
            }
        } else if s.class == SymbolClass::Glo as i64 && s.reserved_data_bytes > 0 {
            let range = (s.val, s.val + s.reserved_data_bytes);
            if s.is_thread_local {
                facts.weak_tls.push(range);
            } else {
                facts.weak_data.push(range);
            }
        }
    }
    facts
}

/// Whether `v` produces an address that cannot compare equal to a null
/// pointer constant (C99 6.3.2.3p3, 6.5.9p6): a local slot, a block
/// address, an import stub, or a code / data / TLS address whose
/// referent has a non-weak definition in this unit per [`AddrFacts`]. A
/// displacement chain on such a base is not walked through: the IR does
/// not distinguish pointer arithmetic (in-bounds by C99 6.5.6p8) from
/// integer arithmetic on a converted address, and the latter may wrap
/// to zero.
fn is_nonnull_addr(
    func: &FunctionSsa,
    extern_syms: &BTreeMap<u32, u32>,
    facts: &AddrFacts,
    v: ValueId,
) -> bool {
    // An extern-resolved instruction is judged by its symbol; its
    // payload is a placeholder.
    if let Some(sym) = extern_syms.get(&v) {
        return facts.nonnull_syms.contains(sym);
    }
    let outside =
        |ranges: &[(i64, i64)], off: i64| !ranges.iter().any(|&(lo, hi)| off >= lo && off < hi);
    match func.insts.get(v as usize) {
        Some(Inst::ImmCode(pc)) => facts.nonnull_code_pcs.contains(pc),
        Some(Inst::ImmData(off)) => outside(&facts.weak_data, *off),
        Some(Inst::TlsAddr(off)) => outside(&facts.weak_tls, *off),
        Some(Inst::ImmExtCode(_) | Inst::LocalAddr(_) | Inst::BlockAddr(_)) => true,
        _ => false,
    }
}

/// The identity of an address-constant producer, for deciding that two
/// SSA values denote the same link-time address. Extern-resolved
/// instructions are keyed by their parser symbol: their payload is a
/// placeholder, and the first function's entry PC is also 0, so the
/// payload alone cannot distinguish them.
#[derive(PartialEq, Eq)]
enum AddrIdent {
    Code(usize),
    Data(i64),
    Tls(i64),
    ExtCode(i64),
    Local(i64),
    ExternSym(u32),
}

fn addr_ident(
    func: &FunctionSsa,
    extern_syms: &BTreeMap<u32, u32>,
    v: ValueId,
) -> Option<AddrIdent> {
    if let Some(&sym) = extern_syms.get(&v) {
        return Some(AddrIdent::ExternSym(sym));
    }
    Some(match func.insts.get(v as usize)? {
        Inst::ImmCode(pc) => AddrIdent::Code(*pc),
        Inst::ImmData(off) => AddrIdent::Data(*off),
        Inst::TlsAddr(off) => AddrIdent::Tls(*off),
        Inst::ImmExtCode(idx) => AddrIdent::ExtCode(*idx),
        Inst::LocalAddr(slot) => AddrIdent::Local(*slot),
        _ => return None,
    })
}

/// Fold the comparisons a compile-time assertion on a symbol address
/// reduces to, so the branch fold can drop the arm that calls the
/// assertion's never-defined helper:
///
///   * `addr == 0` / `addr != 0` where `addr` is non-null per
///     [`is_nonnull_addr`];
///   * `a OP b` where both operands resolve to the same value or to
///     the same address constant (C99 6.5.9p6: pointers to the same
///     object or function compare equal) -- the shape inlining leaves
///     when a call site passes the same function the callee compares
///     its parameter against, one operand spliced from the caller and
///     one from the callee.
///
/// -O only: an address is not a constant expression (C99 6.6), so this
/// is the optimizer proving the comparison invariant.
pub(crate) fn fold_addr_compares(func: &mut FunctionSsa, facts: &AddrFacts) -> bool {
    let extern_syms: BTreeMap<u32, u32> = func
        .extern_imm_code_refs
        .iter()
        .chain(&func.extern_imm_data_refs)
        .chain(&func.extern_tls_refs)
        .copied()
        .collect();
    let mut changed = false;
    for idx in 0..func.insts.len() {
        let folded = match &func.insts[idx] {
            Inst::BinopI {
                op: op @ (BinOp::Eq | BinOp::Ne),
                lhs,
                rhs_imm: 0,
            } if is_nonnull_addr(func, &extern_syms, facts, *lhs) => {
                Some(i64::from(*op == BinOp::Ne))
            }
            Inst::Binop { op, lhs, rhs } => same_operand_compare(*op).filter(|_| {
                let (l, r) = (*lhs, *rhs);
                l == r
                    || matches!(
                        (
                            addr_ident(func, &extern_syms, l),
                            addr_ident(func, &extern_syms, r),
                        ),
                        (Some(a), Some(b)) if a == b
                    )
            }),
            _ => None,
        };
        if let Some(k) = folded {
            func.insts[idx] = Inst::Imm(k);
            changed = true;
        }
    }
    changed
}

/// Whether `func` still holds any deferred query intrinsic that
/// [`resolve_constant_p`] resolves.
pub(crate) fn has_deferred_queries(func: &FunctionSsa) -> bool {
    use crate::badc_codegen::op::Intrinsic;
    func.insts.iter().any(|inst| {
        matches!(
            inst,
            Inst::Intrinsic { kind, .. }
                if *kind == Intrinsic::ConstantP as i64
                    || *kind == Intrinsic::ObjectSize as i64
                    || *kind == Intrinsic::SubobjectBound as i64
                    || Intrinsic::is_builtin_arg(*kind)
        )
    })
}

/// Resolve every remaining deferred `__builtin_constant_p` to 0 and
/// `__builtin_object_size` to its type's fallback. Called once the
/// branch-fold fixed point stalls: no later pass discovers new constants or
/// objects, so an operand not resolved by now never is.
pub(crate) fn resolve_constant_p(
    func: &mut FunctionSsa,
    target: crate::badc_codegen::target::Target,
) -> bool {
    use crate::badc_codegen::op::Intrinsic;
    let n = func.insts.len();
    let mut redirect = alloc::vec![None; n];
    let mut changed = false;
    for i in 0..n {
        let answer = match &func.insts[i] {
            Inst::Intrinsic { kind, .. } if *kind == Intrinsic::ConstantP as i64 => Inst::Imm(0),
            Inst::Intrinsic { kind, args } if *kind == Intrinsic::ObjectSize as i64 => {
                let ty = args.get(1).and_then(|&t| imm_of(func, t)).unwrap_or(0);
                Inst::Imm(crate::badc_codegen::ir::object_size_fallback(ty, target))
            }
            // A subobject bound no query is left to read is its pointer, and
            // a builtin's argument no fold took is the argument itself;
            // forwarding uses preserves every bank and width.
            Inst::Intrinsic { kind, args }
                if *kind == Intrinsic::SubobjectBound as i64
                    || Intrinsic::is_builtin_arg(*kind) =>
            {
                redirect[i] = Some(args[0]);
                Inst::Imm(0)
            }
            _ => continue,
        };
        func.insts[i] = answer;
        if let Some(f) = func.f32_values.get_mut(i) {
            *f = false;
        }
        changed = true;
    }
    if redirect.iter().any(Option::is_some) {
        apply_redirects(func, &mut redirect);
    }
    changed
}

/// Ops both per-arch emitters lower in `BinopI` form. The x86_64
/// `emit_binop_imm` panics on Div / Divu / Mod / Modu; the aarch64
/// one bails on Mod / Modu (no third scratch register). FP ops keep
/// register operands. Everything else has an immediate-form arm in
/// both emitters.
fn binopi_safe(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add
            | BinOp::Sub
            | BinOp::Mul
            | BinOp::And
            | BinOp::Or
            | BinOp::Xor
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::Shru
            | BinOp::Ror
            | BinOp::Ror32
            | BinOp::Eq
            | BinOp::Ne
            | BinOp::Lt
            | BinOp::Gt
            | BinOp::Le
            | BinOp::Ge
            | BinOp::Ult
            | BinOp::Ugt
            | BinOp::Ule
            | BinOp::Uge
    )
}

/// Whether `op` with immediate `imm` encodes in both per-arch
/// emitters without a per-use scratch materialization of the
/// immediate. Derived from the two `emit_binop_imm` peephole sets:
/// shifts embed a 6-bit count, add/sub take imm12 (aarch64) / imm32
/// (x86_64), compares cmp-imm12 / cmp-imm32, mul lowers to a
/// shift-by-log2; `And 0xffffffff` and `Xor -1` have dedicated
/// single-instruction forms. Anything else loads the immediate into
/// a scratch register at every use, so rewriting a shared immediate
/// operand would duplicate its materialization.
fn imm_encodes_free(op: BinOp, imm: i64) -> bool {
    match op {
        BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror => (0..64).contains(&imm),
        BinOp::Ror32 => (0..32).contains(&imm),
        BinOp::Add | BinOp::Sub => imm.unsigned_abs() < 4096,
        BinOp::Mul => imm > 0 && (imm as u64).is_power_of_two(),
        BinOp::And => imm == 0xffff_ffff,
        BinOp::Xor => imm == -1,
        BinOp::Eq
        | BinOp::Ne
        | BinOp::Lt
        | BinOp::Gt
        | BinOp::Le
        | BinOp::Ge
        | BinOp::Ult
        | BinOp::Ugt
        | BinOp::Ule
        | BinOp::Uge => (0..4096).contains(&imm),
        _ => false,
    }
}

/// `x OP x` for the integer comparisons: reflexive ops yield 1, the
/// strict ones 0 (C99 6.5.8p6, 6.5.9). These opcodes never carry
/// floating operands -- the FP comparisons are the separate `Feq` /
/// `Flt` / ... family -- so the NaN caveat does not arise.
fn same_operand_compare(op: BinOp) -> Option<i64> {
    Some(match op {
        BinOp::Eq | BinOp::Le | BinOp::Ge | BinOp::Ule | BinOp::Uge => 1,
        BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Ult | BinOp::Ugt => 0,
        _ => return None,
    })
}

/// `imm OP x` recast as `x OP' imm`: the op itself for commutative
/// ops, the mirrored comparison for ordered compares. `None` for the
/// non-commutative rest (Sub, shifts, division, FP).
pub(crate) fn mirror(op: BinOp) -> Option<BinOp> {
    Some(match op {
        BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Eq | BinOp::Ne => op,
        BinOp::Lt => BinOp::Gt,
        BinOp::Gt => BinOp::Lt,
        BinOp::Le => BinOp::Ge,
        BinOp::Ge => BinOp::Le,
        BinOp::Ult => BinOp::Ugt,
        BinOp::Ugt => BinOp::Ult,
        BinOp::Ule => BinOp::Uge,
        BinOp::Uge => BinOp::Ule,
        _ => return None,
    })
}

/// Resolve `v` to its integer constant when its def is a plain
/// `Inst::Imm` not flagged f32. Out-of-range ids (`NO_VALUE`) and
/// address-bearing immediates resolve to `None`.
fn imm_of(func: &FunctionSsa, v: ValueId) -> Option<i64> {
    imm_through_phis(&func.insts, &func.f32_values, v)
}

/// The constant operand `v` of `op`: a floating comparison reads one of
/// either precision, which [`fold_fp_compare`] tells apart.
fn operand_imm(func: &FunctionSsa, op: BinOp, v: ValueId) -> Option<i64> {
    if crate::badc_codegen::ir::is_fp_comparison_op(op) {
        imm_through_phis(&func.insts, &[], v)
    } else {
        imm_of(func, v)
    }
}

/// Recursion budget for the multi-incoming phi merge. Each level
/// multiplies by the operand count, so the bound keeps the walk cheap
/// while still crossing the few merges a folded control-flow chain
/// stacks up.
const PHI_MERGE_DEPTH: u32 = 4;

/// Shared constant resolver: names an `Inst::Imm`, or reaches one
/// through phis. An empty `f32_values` accepts every `Imm`, for callers
/// with no float-immediate distinction to make.
pub(super) fn imm_through_phis(insts: &[Inst], f32_values: &[bool], v: ValueId) -> Option<i64> {
    imm_through_phis_depth(insts, f32_values, v, PHI_MERGE_DEPTH)
}

fn imm_through_phis_depth(
    insts: &[Inst],
    f32_values: &[bool],
    v: ValueId,
    depth: u32,
) -> Option<i64> {
    match insts.get(v as usize)? {
        Inst::Imm(k) if !matches!(f32_values.get(v as usize), Some(true)) => Some(*k),
        // An instruction reads an indeterminate value as the zero the
        // allocation places for it.
        Inst::Undef if !matches!(f32_values.get(v as usize), Some(true)) => Some(0),
        // Every predecessor supplying the same constant makes the merge
        // that constant, whichever edge is taken. A `&&` / `||` whose
        // arms decide the same way reaches the fold in this shape, as
        // does any merge of equal constants an inline exposed, and a
        // merge a pruned branch left with one predecessor. An
        // indeterminate income may be any value, so it takes the one the
        // others agree on. The depth bound also terminates a loop phi,
        // whose back edge reaches itself.
        Inst::Phi { incoming, .. } => {
            if depth == 0 {
                return None;
            }
            let mut agreed = None;
            for &(_, v) in incoming {
                if matches!(insts.get(v as usize), Some(Inst::Undef)) {
                    continue;
                }
                let k = imm_through_phis_depth(insts, f32_values, v, depth - 1)?;
                if agreed.is_some_and(|a| a != k) {
                    return None;
                }
                agreed = Some(k);
            }
            agreed
        }
        _ => None,
    }
}

/// Whether an `And` by `mask` leaves every bit a `width`-byte reversal or
/// count reads (the low `width * 8`) unchanged.
fn low_mask_transparent(mask: i64, width: u8) -> bool {
    match width {
        2 => mask & 0xffff == 0xffff,
        4 => mask & 0xffff_ffff == 0xffff_ffff,
        _ => mask == -1,
    }
}

/// The constant an `Or` sets its bits with, when `v` is that `Or`.
fn or_imm(func: &FunctionSsa, v: ValueId) -> Option<i64> {
    match func.insts.get(v as usize)? {
        Inst::BinopI {
            op: BinOp::Or,
            rhs_imm,
            ..
        } => Some(*rhs_imm),
        _ => None,
    }
}

/// The value an `And` masks, when `v` is that `And` and its mask keeps
/// every bit a left shift by `k` keeps (bits `0..=63 - k`).
fn masked_before_shl(func: &FunctionSsa, v: ValueId, k: i64) -> Option<ValueId> {
    let Some(&Inst::BinopI {
        op: BinOp::And,
        lhs,
        rhs_imm,
    }) = func.insts.get(v as usize)
    else {
        return None;
    };
    let kept = u64::MAX.checked_shr(u32::try_from(k).ok()?)?;
    ((1..64).contains(&k) && rhs_imm as u64 & kept == kept).then_some(lhs)
}

/// `(x, k)` when `v` is `x op k` or `k op x`; a constant with other readers
/// is not in the instruction.
fn with_constant(func: &FunctionSsa, v: ValueId, op: BinOp) -> Option<(ValueId, i64)> {
    match *func.insts.get(v as usize)? {
        Inst::BinopI {
            op: found,
            lhs,
            rhs_imm,
        } => (found == op).then_some((lhs, rhs_imm)),
        Inst::Binop {
            op: found,
            lhs,
            rhs,
        } if found == op => match imm_of(func, rhs) {
            Some(k) => Some((lhs, k)),
            None => Some((rhs, imm_of(func, lhs)?)),
        },
        _ => None,
    }
}

/// How far `b` is ahead of `a`, if each is the same value plus a constant.
fn distance(func: &FunctionSsa, a: ValueId, b: ValueId) -> Option<i64> {
    let sum = |v| with_constant(func, v, BinOp::Add).unwrap_or((v, 0));
    let ((x, j), (y, k)) = (sum(a), sum(b));
    (x == y).then(|| k.wrapping_sub(j))
}

/// `(n, s)` when `v` is the quotient or the remainder, as `op` says, of a
/// signed division of `n` by `1 << s`, which truncates (C17 6.5.5p6).
fn divided_by_power(func: &FunctionSsa, v: ValueId, op: BinOp) -> Option<(ValueId, u32)> {
    let Some(&Inst::Binop {
        op: found,
        lhs,
        rhs,
    }) = func.insts.get(v as usize)
    else {
        return None;
    };
    let d = imm_of(func, rhs)?;
    let whole = found == op && !super::narrow::is_narrow_div(func, v);
    (whole && d > 0 && d & (d - 1) == 0).then(|| (lhs, d.trailing_zeros()))
}

/// `(n, s)` when `v` is `n % (1 << s) < 0`.
fn negative_remainder(func: &FunctionSsa, v: ValueId) -> Option<(ValueId, u32)> {
    match func.insts.get(v as usize) {
        Some(&Inst::BinopI {
            op: BinOp::Lt,
            lhs,
            rhs_imm: 0,
        }) if !super::narrow::is_cmp32(&func.cmp32, v) => divided_by_power(func, lhs, BinOp::Mod),
        _ => None,
    }
}

/// The shift or the mask that a division by a power of two is if it rounds
/// down, where the source corrects one that truncates. With `r` the
/// remainder of `n` by `d = 1 << s`, `n / d - (r < 0)` is `n >> s`, and
/// `r + (-(r < 0) & d)` is `n & (d - 1)`, for every `n`.
fn floored_by_power(func: &FunctionSsa, op: BinOp, lhs: ValueId, rhs: ValueId) -> Option<Inst> {
    let correction = |v: ValueId| {
        let (all, d) = with_constant(func, v, BinOp::And)?;
        let (n, s) = negative_remainder(func, negated_value(func, all)?)?;
        (d == 1i64 << s).then_some((n, s))
    };
    let (op, (lhs, s)) = match op {
        BinOp::Sub => (
            BinOp::Shr,
            divided_by_power(func, lhs, BinOp::Div)
                .filter(|d| negative_remainder(func, rhs) == Some(*d))?,
        ),
        BinOp::Add => {
            let sum =
                |r, c| divided_by_power(func, r, BinOp::Mod).filter(|d| correction(c) == Some(*d));
            (BinOp::And, sum(lhs, rhs).or_else(|| sum(rhs, lhs))?)
        }
        _ => return None,
    };
    let rhs_imm = if op == BinOp::Shr {
        i64::from(s)
    } else {
        (1i64 << s) - 1
    };
    Some(Inst::BinopI { op, lhs, rhs_imm })
}

/// The test for zero that an unsigned comparison with the constant `k` is.
fn zero_test(op: BinOp, k: i64) -> Option<BinOp> {
    match (op, k) {
        (BinOp::Ugt, 0) | (BinOp::Uge, 1) => Some(BinOp::Ne),
        (BinOp::Ule, 0) | (BinOp::Ult, 1) => Some(BinOp::Eq),
        _ => None,
    }
}

/// The test for the greatest value that an unsigned comparison of `x + 1`
/// with `x` is.
fn wraps_past_end(
    func: &FunctionSsa,
    idx: usize,
    op: BinOp,
    lhs: ValueId,
    rhs: ValueId,
) -> Option<Inst> {
    let is_next = |next: ValueId, x: ValueId| {
        matches!(func.insts.get(next as usize),
            Some(&Inst::BinopI { op: BinOp::Add, lhs, rhs_imm: 1 }) if lhs == x)
    };
    let (op, x) = match op {
        BinOp::Ult if is_next(lhs, rhs) => (BinOp::Eq, rhs),
        BinOp::Uge if is_next(lhs, rhs) => (BinOp::Ne, rhs),
        BinOp::Ugt if is_next(rhs, lhs) => (BinOp::Eq, lhs),
        BinOp::Ule if is_next(rhs, lhs) => (BinOp::Ne, lhs),
        _ => return None,
    };
    let is_whole = !func.marks(idx as ValueId).cmp32;
    is_whole.then_some(Inst::BinopI {
        op,
        lhs: x,
        rhs_imm: -1,
    })
}

/// `x` when `v` is `x ^ k` with the sign bit of `k` clear, that of its low
/// word for a comparison of `low` words: `v` has the sign of `x`.
fn same_sign(func: &FunctionSsa, v: ValueId, low: bool) -> Option<ValueId> {
    let (x, k) = with_constant(func, v, BinOp::Xor)?;
    let sign = if low { k as i32 >= 0 } else { k >= 0 };
    sign.then_some(x)
}

/// The bits a conversion of the constant `k` gives (C99 6.3.1.4, 6.3.1.5),
/// rounded once to nearest as the default floating environment does.
/// `src_f32` / `dst_f32` say the operand / result is a `float`, held in the
/// low word. A NaN keeps its runtime conversion, which quiets a signaling
/// one, and so does a value out of the integer range, whose conversion is
/// undefined; the saturating conversions are defined for every operand.
fn eval_fp_cast(kind: FpCastKind, k: i64, src_f32: bool, dst_f32: bool) -> Option<i64> {
    const TWO_63: f64 = 9_223_372_036_854_775_808.0;
    let real = || {
        let x = if src_f32 {
            f64::from(f32::from_bits(k as u32))
        } else {
            f64::from_bits(k as u64)
        };
        (!x.is_nan()).then_some(x)
    };
    let float = |x: f32| i64::from(x.to_bits());
    let double = |x: f64| x.to_bits() as i64;
    Some(match kind {
        FpCastKind::F32ToF64 if src_f32 && !dst_f32 => double(real()?),
        FpCastKind::F64ToF32 if !src_f32 && dst_f32 => float(real()? as f32),
        FpCastKind::FpBits | FpCastKind::BitsFp if !src_f32 && !dst_f32 => k,
        FpCastKind::IntToFp if !src_f32 && dst_f32 => float(k as f32),
        FpCastKind::IntToFp if !src_f32 => double(k as f64),
        FpCastKind::UIntToFp if !src_f32 && dst_f32 => float(k as u64 as f32),
        FpCastKind::UIntToFp if !src_f32 => double(k as u64 as f64),
        // `as` truncates toward zero, which in range is the C conversion.
        FpCastKind::FpToInt if !dst_f32 => real().filter(|x| (-TWO_63..TWO_63).contains(x))? as i64,
        FpCastKind::UFpToInt if !dst_f32 => {
            real().filter(|&x| x > -1.0 && x < 2.0 * TWO_63)? as u64 as i64
        }
        FpCastKind::FpToIntSat | FpCastKind::UFpToIntSat if !dst_f32 => {
            let x = if src_f32 {
                f64::from(f32::from_bits(k as u32))
            } else {
                f64::from_bits(k as u64)
            };
            fp_to_int_sat(x, kind == FpCastKind::FpToIntSat)
        }
        _ => return None,
    })
}

/// The bits an arithmetic operation on the constants `l` and `r` gives
/// (C99 6.5.5, 6.5.6), rounded once to nearest as the default floating
/// environment does; `f32` says the operands and the result are `float`s.
/// A NaN operand or result keeps its runtime operation, whose NaN the
/// target's unit chooses.
fn eval_fp_binop(op: BinOp, l: i64, r: i64, f32: bool) -> Option<i64> {
    fn arith<T>(op: BinOp, a: T, b: T) -> Option<T>
    where
        T: core::ops::Add<Output = T>
            + core::ops::Sub<Output = T>
            + core::ops::Mul<Output = T>
            + core::ops::Div<Output = T>,
    {
        Some(match op {
            BinOp::Fadd => a + b,
            BinOp::Fsub => a - b,
            BinOp::Fmul | BinOp::FmulContractible => a * b,
            BinOp::Fdiv => a / b,
            _ => return None,
        })
    }
    if f32 {
        let (a, b) = (f32::from_bits(l as u32), f32::from_bits(r as u32));
        let x = arith(op, a, b)?;
        (!a.is_nan() && !b.is_nan() && !x.is_nan()).then(|| i64::from(x.to_bits()))
    } else {
        let (a, b) = (f64::from_bits(l as u64), f64::from_bits(r as u64));
        let x = arith(op, a, b)?;
        (!a.is_nan() && !b.is_nan() && !x.is_nan()).then(|| x.to_bits() as i64)
    }
}

/// The bits that an operation of [`Intrinsic::is_fp_unary`] gives for a
/// constant, by the same rules. Each is exact or rounded once.
fn eval_fp_unary(kind: i64, bits: i64) -> Option<i64> {
    use crate::math::{ceil, ceilf, fabs, fabsf, floor, floorf, sqrt, sqrtf, trunc, truncf};
    let wide = f64::from_bits(bits as u64);
    let single = f32::from_bits(bits as u32);
    let f64_bits = |x: f64| (!x.is_nan()).then(|| x.to_bits() as i64);
    let f32_bits = |x: f32| (!x.is_nan()).then(|| i64::from(x.to_bits()));
    match Intrinsic::from_i64(kind)? {
        Intrinsic::Sqrt => f64_bits(sqrt(wide)),
        Intrinsic::Fabs => f64_bits(fabs(wide)),
        Intrinsic::Floor => f64_bits(floor(wide)),
        Intrinsic::Ceil => f64_bits(ceil(wide)),
        Intrinsic::Trunc => f64_bits(trunc(wide)),
        Intrinsic::Sqrtf => f32_bits(sqrtf(single)),
        Intrinsic::Fabsf => f32_bits(fabsf(single)),
        Intrinsic::Floorf => f32_bits(floorf(single)),
        Intrinsic::Ceilf => f32_bits(ceilf(single)),
        Intrinsic::Truncf => f32_bits(truncf(single)),
        _ => None,
    }
}

fn fold_round(func: &mut FunctionSsa) -> bool {
    let uses = operand_reads(func);
    // A shared immediate operand only moves into the instruction when
    // the encoding is materialization-free; a sole use may always
    // move (the per-use materialization replaces the def's).
    let to_imm_form = |op: BinOp, value_id: ValueId, imm: i64| -> bool {
        binopi_safe(op)
            && (imm_encodes_free(op, imm) || uses.get(value_id as usize).copied().unwrap_or(0) == 1)
    };
    let mut changed = false;
    for idx in 0..func.insts.len() {
        let f32 = |v: usize| func.is_f32(v as ValueId);
        // IEEE 754 negation flips the sign bit, exactly for every value;
        // an f32 `Imm` holds its pattern in the low word.
        if let Inst::Fneg(src) = func.insts[idx]
            && let Some(&Inst::Imm(k)) = func.insts.get(src as usize)
            && f32(idx) == f32(src as usize)
        {
            func.insts[idx] = Inst::Imm(k ^ if f32(idx) { 0x8000_0000 } else { i64::MIN });
            changed = true;
            continue;
        }
        if let Inst::FpCast { kind, value } = func.insts[idx]
            && (!func.fenv_access || matches!(kind, FpCastKind::FpBits | FpCastKind::BitsFp))
            && let Some(&Inst::Imm(k)) = func.insts.get(value as usize)
            && let Some(folded) = eval_fp_cast(kind, k, f32(value as usize), f32(idx))
        {
            func.insts[idx] = Inst::Imm(folded);
            changed = true;
            continue;
        }
        if let Inst::Binop { op, lhs, rhs } = func.insts[idx]
            && !func.fenv_access
            && let Some(&Inst::Imm(l)) = func.insts.get(lhs as usize)
            && let Some(&Inst::Imm(r)) = func.insts.get(rhs as usize)
            && f32(lhs as usize) == f32(idx)
            && f32(rhs as usize) == f32(idx)
            && let Some(folded) = eval_fp_binop(op, l, r, f32(idx))
        {
            func.insts[idx] = Inst::Imm(folded);
            changed = true;
            continue;
        }
        if let Inst::Intrinsic { kind, args } = &func.insts[idx]
            && !func.fenv_access
            && let &[arg] = &args[..]
            && let Some(&Inst::Imm(k)) = func.insts.get(arg as usize)
            && let Some(folded) = eval_fp_unary(*kind, k)
        {
            func.insts[idx] = Inst::Imm(folded);
            changed = true;
            continue;
        }
        if f32(idx) {
            continue;
        }
        let new_inst = match &func.insts[idx] {
            Inst::BinopI {
                op: op @ (BinOp::Eq | BinOp::Ne),
                lhs,
                rhs_imm: 0,
            } if matches!(func.insts.get(*lhs as usize), Some(Inst::NonZero(_)))
                && !func.marks(idx as ValueId).cmp32 =>
            {
                Some(Inst::Imm(i64::from(*op == BinOp::Ne)))
            }
            // An extend reads the low bits of its operand, which an `Or`
            // with all of them set fixes.
            Inst::Extend { value, kind, .. } => imm_of(func, *value)
                .or_else(|| {
                    or_imm(func, *value)
                        .filter(|&k| eval::eval_extend(k, *kind) == eval::eval_extend(-1, *kind))
                })
                .map(|k| Inst::Imm(eval::eval_extend(k, *kind))),
            Inst::Udiv128 { hi, lo, divisor } => {
                match (imm_of(func, *hi), imm_of(func, *lo), imm_of(func, *divisor)) {
                    (Some(h), Some(l), Some(d)) => eval::udiv128(h, l, d).map(Inst::Imm),
                    _ => None,
                }
            }
            Inst::Bswap { value, width } => match imm_of(func, *value) {
                Some(k) => Some(Inst::Imm(eval::eval_bswap(k, *width))),
                // The reversal reads only the low `width` bytes, so a
                // mask that keeps those bytes intact (the walker's
                // conversion to the operation's unsigned width) is
                // transparent to it.
                None => match func.insts.get(*value as usize) {
                    Some(Inst::BinopI {
                        op: BinOp::And,
                        lhs,
                        rhs_imm,
                    }) if low_mask_transparent(*rhs_imm, *width) => Some(Inst::Bswap {
                        value: *lhs,
                        width: *width,
                    }),
                    _ => None,
                },
            },
            Inst::BitCount { op, value, width } => match imm_of(func, *value) {
                Some(k) => Some(Inst::Imm(eval::eval_bit_count(*op, k, *width))),
                None => match func.insts.get(*value as usize) {
                    Some(Inst::BinopI {
                        op: BinOp::And,
                        lhs,
                        rhs_imm,
                    }) if low_mask_transparent(*rhs_imm, *width) => Some(Inst::BitCount {
                        op: *op,
                        value: *lhs,
                        width: *width,
                    }),
                    _ => None,
                },
            },
            Inst::Neg(value) => imm_of(func, *value).map(|k| Inst::Imm(k.wrapping_neg())),
            // `a + -b` is `a - b` and `a - -b` is `a + b`, exact modulo
            // 2^64 either way; the negate goes dead when this was its
            // only use.
            Inst::Binop {
                op: op @ (BinOp::Add | BinOp::Sub),
                lhs,
                rhs,
            } if negated_value(func, *rhs).is_some() => {
                negated_value(func, *rhs).map(|x| Inst::Binop {
                    op: if *op == BinOp::Add {
                        BinOp::Sub
                    } else {
                        BinOp::Add
                    },
                    lhs: *lhs,
                    rhs: x,
                })
            }
            Inst::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            } if negated_value(func, *lhs).is_some() => {
                negated_value(func, *lhs).map(|x| Inst::Binop {
                    op: BinOp::Sub,
                    lhs: *rhs,
                    rhs: x,
                })
            }
            // `-x - 1` is `~x` for every two's-complement value.
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm: -1,
            }
            | Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm: 1,
            } if negated_value(func, *lhs).is_some() => {
                negated_value(func, *lhs).map(|x| Inst::BinopI {
                    op: BinOp::Xor,
                    lhs: x,
                    rhs_imm: -1,
                })
            }
            // `x * -1` is `-x` and `0 - x` is `-x`, for every value:
            // two's-complement multiply and subtract are exact modulo
            // 2^64, and so is the negate they become.
            Inst::BinopI {
                op: BinOp::Mul,
                lhs,
                rhs_imm: -1,
            } => Some(Inst::Neg(*lhs)),
            // As the builder has it (`SsaBuilder::binop_imm`).
            Inst::BinopI {
                op: BinOp::Mul,
                lhs,
                rhs_imm: by @ 2..,
            } if (*by as u64).is_power_of_two() => Some(Inst::BinopI {
                op: BinOp::Shl,
                lhs: *lhs,
                rhs_imm: i64::from(by.trailing_zeros()),
            }),
            Inst::Binop {
                op: BinOp::Mul,
                lhs,
                rhs,
            } if imm_of(func, *rhs) == Some(-1) && imm_of(func, *lhs).is_none() => {
                Some(Inst::Neg(*lhs))
            }
            Inst::Binop {
                op: BinOp::Mul,
                lhs,
                rhs,
            } if imm_of(func, *lhs) == Some(-1) && imm_of(func, *rhs).is_none() => {
                Some(Inst::Neg(*rhs))
            }
            Inst::Binop {
                op: BinOp::Sub,
                lhs,
                rhs,
            } if imm_of(func, *lhs) == Some(0) && imm_of(func, *rhs).is_none() => {
                Some(Inst::Neg(*rhs))
            }
            // All ones absorb an `Or`, and an `Or` that sets every bit of
            // a mask fixes the masked value.
            Inst::BinopI {
                op: BinOp::Or,
                rhs_imm: -1,
                ..
            } => Some(Inst::Imm(-1)),
            Inst::Binop {
                op: BinOp::Or,
                lhs,
                rhs,
            } if imm_of(func, *lhs) == Some(-1) || imm_of(func, *rhs) == Some(-1) => {
                Some(Inst::Imm(-1))
            }
            Inst::BinopI {
                op: BinOp::And,
                lhs,
                rhs_imm,
            } if or_imm(func, *lhs).is_some_and(|k| rhs_imm & !k == 0) => Some(Inst::Imm(*rhs_imm)),
            // A value less itself, or exclusive-ored with itself, is zero.
            Inst::Binop {
                op: BinOp::Sub | BinOp::Xor,
                lhs,
                rhs,
            } if lhs == rhs => Some(Inst::Imm(0)),
            Inst::Binop {
                op: op @ (BinOp::Add | BinOp::Sub),
                lhs,
                rhs,
            } if floored_by_power(func, *op, *lhs, *rhs).is_some() => {
                floored_by_power(func, *op, *lhs, *rhs)
            }
            Inst::BinopI {
                op: op @ (BinOp::Lt | BinOp::Ge),
                lhs,
                rhs_imm: 0,
            } if same_sign(func, *lhs, func.marks(idx as ValueId).cmp32).is_some() => {
                same_sign(func, *lhs, func.marks(idx as ValueId).cmp32).map(|x| Inst::BinopI {
                    op: *op,
                    lhs: x,
                    rhs_imm: 0,
                })
            }
            // Sums that wrap differ as well if what they add to a value does.
            Inst::Binop {
                op: op @ (BinOp::Eq | BinOp::Ne),
                lhs,
                rhs,
            } if distance(func, *lhs, *rhs).is_some() => distance(func, *lhs, *rhs).map(|d| {
                let is_same = d == 0 || func.marks(idx as ValueId).cmp32 && d as i32 == 0;
                Inst::Imm(i64::from(is_same == (*op == BinOp::Eq)))
            }),
            // `x + 1` is below `x` where it wraps.
            Inst::Binop { op, lhs, rhs }
                if wraps_past_end(func, idx, *op, *lhs, *rhs).is_some() =>
            {
                wraps_past_end(func, idx, *op, *lhs, *rhs)
            }
            // No value is below zero unsigned.
            Inst::BinopI {
                op: op @ (BinOp::Ult | BinOp::Uge),
                rhs_imm: 0,
                ..
            } => Some(Inst::Imm(i64::from(*op == BinOp::Uge))),
            Inst::BinopI { op, lhs, rhs_imm } if zero_test(*op, *rhs_imm).is_some() => {
                zero_test(*op, *rhs_imm).map(|op| Inst::BinopI {
                    op,
                    lhs: *lhs,
                    rhs_imm: 0,
                })
            }
            // The shift discards every bit the mask clears.
            Inst::BinopI {
                op: BinOp::Shl,
                lhs,
                rhs_imm,
            } if masked_before_shl(func, *lhs, *rhs_imm).is_some() => {
                masked_before_shl(func, *lhs, *rhs_imm).map(|x| Inst::BinopI {
                    op: BinOp::Shl,
                    lhs: x,
                    rhs_imm: *rhs_imm,
                })
            }
            Inst::BinopI { op, lhs, rhs_imm } => imm_of(func, *lhs)
                .and_then(|l| fold_binop_of(func, idx as ValueId, *op, l, *rhs_imm))
                .map(Inst::Imm),
            Inst::Binop { op, lhs, rhs } if lhs == rhs && same_operand_compare(*op).is_some() => {
                same_operand_compare(*op).map(Inst::Imm)
            }
            Inst::Binop { op, lhs, rhs } => {
                match (operand_imm(func, *op, *lhs), operand_imm(func, *op, *rhs)) {
                    (Some(l), Some(r)) => {
                        fold_binop_of(func, idx as ValueId, *op, l, r).map(Inst::Imm)
                    }
                    (None, Some(r)) if to_imm_form(*op, *rhs, r) => Some(Inst::BinopI {
                        op: *op,
                        lhs: *lhs,
                        rhs_imm: r,
                    }),
                    (Some(l), None) => {
                        mirror(*op)
                            .filter(|m| to_imm_form(*m, *lhs, l))
                            .map(|m| Inst::BinopI {
                                op: m,
                                lhs: *rhs,
                                rhs_imm: l,
                            })
                    }
                    _ => None,
                }
            }
            // Deferred `__builtin_constant_p`: the operand folded to an
            // integer immediate, so the answer is 1. `imm_of` refuses
            // address-bearing immediates, which are not constants here.
            // The address-and-width form of a load folds on const data.
            Inst::Intrinsic { kind, args }
                if *kind == crate::badc_codegen::op::Intrinsic::ConstantP as i64
                    && args.len() == 1 =>
            {
                args.first()
                    .and_then(|&a| imm_of(func, a))
                    .map(|_| Inst::Imm(1))
            }
            _ => None,
        };
        if let Some(inst) = new_inst {
            func.insts[idx] = inst;
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, LoadKind, Terminator};
    use alloc::vec;
    use alloc::vec::Vec;

    fn fresh(insts: Vec<Inst>) -> FunctionSsa {
        let n = insts.len();
        FunctionSsa {
            use_counts: Default::default(),
            settled: Default::default(),
            cfg: Default::default(),
            seh_scopes: Default::default(),
            block_seh: Default::default(),
            predicted: Default::default(),
            funclet_slots: Default::default(),
            name: alloc::string::String::new(),
            ent_pc: 0,
            end_pc: 0,
            locals: 0,
            ssp: crate::badc_codegen::ir::SspFacts::default(),
            has_returns_twice_call: false,
            did_inline: false,
            frees_rbp: false,
            edges_split: false,
            fenv_access: false,
            ret_low_word: false,
            short_addresses: false,
            n_params: 0,
            is_variadic: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_naked: false,
            on_frames: Default::default(),
            is_noreturn: false,
            conv: crate::badc_codegen::target::CallConv::Target,
            general_regs_only: false,
            tls_dynamic: false,
            section: None,
            patchable_entry: None,
            type_hash: None,
            no_instrument: false,
            no_stack_protector: false,
            is_weak: false,
            is_internal: false,
            const_params: 0,
            restrict_params: 0,
            param_objects: Default::default(),
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: vec![false; n].into(),
            cmp32: Vec::new().into(),
            div32: Vec::new().into(),
            low_word_tests: Default::default(),
            param_fp_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            param_widths: crate::badc_codegen::ir::ArgWidths::default(),
            agg_descs: Vec::new(),
            param_aggs: Vec::new(),
            param_local_slots: Vec::new(),
            ret_agg: None,
            sve_pcs: None,
            ret_is_fp: false,
            ret_type_tag: None,
            indirect_result_slot: 0,
            computed_goto_targets: Default::default(),
            label_data_relocs: Default::default(),
            jump_tables: Default::default(),
            multi_cell_slots: Vec::new(),
            array_slots: Default::default(),
            vector_objects: Default::default(),
            owned_params: Default::default(),
            synthetic_base: 0,
            unshared: Default::default(),
            result_param: false,
            over_aligned: Default::default(),
            frame_align: 0,
            realign_region_bytes: 0,
            insts: insts.into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(None),
            }]
            .into(),
            extern_call_refs: Default::default(),
            extern_imm_code_refs: Default::default(),
            extern_imm_data_refs: Default::default(),
            extern_tls_refs: Default::default(),
            extra_param_widths: Default::default(),
        }
    }

    /// A read of an upper lane, past an insert into the lower half, of a part
    /// that was written whole reads the part, and past its own inserts the
    /// vector under it, at the offset within the part.
    #[test]
    fn a_lane_read_past_other_lanes_keeps_its_part() {
        let part = |vec, off| Inst::VecExtract {
            vec,
            off,
            kind: LoadKind::V128,
            bytes: 32,
        };
        let insert = |vec, value, off, kind, bytes| Inst::VecInsert {
            vec,
            value,
            off,
            kind,
            bytes,
        };
        let mut f = fresh(vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::V256,
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::F32,
            },
            part(0, 16),
            insert(2, 1, 0, StoreKind::F32, 16),
            insert(0, 3, 16, StoreKind::V128, 32),
            part(4, 0),
            insert(5, 1, 12, StoreKind::F32, 16),
            insert(4, 6, 0, StoreKind::V128, 32),
            Inst::VecExtract {
                vec: 7,
                off: 28,
                kind: LoadKind::F32,
                bytes: 32,
            },
        ]);
        while fold_lane_reads(&mut f) {}
        assert!(
            matches!(
                f.insts[8],
                Inst::VecExtract {
                    vec: 2,
                    off: 12,
                    bytes: 16,
                    ..
                }
            ),
            "{:?}",
            f.insts[8]
        );
    }

    #[test]
    fn binop_of_two_imms_folds() {
        let mut f = fresh(vec![
            Inst::Imm(2),
            Inst::Imm(3),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[2], Inst::Imm(5)));
    }

    #[test]
    fn chain_through_extend_folds_in_one_run() {
        // Post-inline shape: Imm -> callee-narrows Extend -> shift.
        let mut f = fresh(vec![
            Inst::Imm(0xff),
            Inst::Extend {
                value: 0,
                kind: LoadKind::I8,
                nsw: false,
            },
            Inst::BinopI {
                op: BinOp::Mul,
                lhs: 1,
                rhs_imm: 2,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[1], Inst::Imm(-1)));
        assert!(matches!(f.insts[2], Inst::Imm(-2)));
    }

    #[test]
    fn div_mod_by_zero_is_refused() {
        for op in [BinOp::Div, BinOp::Mod, BinOp::Divu, BinOp::Modu] {
            let mut f = fresh(vec![
                Inst::Imm(7),
                Inst::Imm(0),
                Inst::Binop { op, lhs: 0, rhs: 1 },
            ]);
            run_one(&mut f);
            assert!(matches!(f.insts[2], Inst::Binop { .. }), "{op:?}");
        }
    }

    #[test]
    fn min_over_minus_one_is_refused() {
        for op in [BinOp::Div, BinOp::Mod] {
            let mut f = fresh(vec![
                Inst::Imm(i64::MIN),
                Inst::Imm(-1),
                Inst::Binop { op, lhs: 0, rhs: 1 },
            ]);
            run_one(&mut f);
            assert!(matches!(f.insts[2], Inst::Binop { .. }), "{op:?}");
        }
    }

    /// A 128-by-64 division of constants folds where it would not fault.
    #[test]
    fn a_fitting_128_by_64_division_of_constants_folds() {
        for (hi, lo, divisor, want) in [
            (1, 0, 3, Some(0x5555_5555_5555_5555)),
            (0, -1, -1, Some(1)),
            (2, 5, 2, None),
            (0, 7, 0, None),
        ] {
            let mut f = fresh(vec![
                Inst::Imm(hi),
                Inst::Imm(lo),
                Inst::Imm(divisor),
                Inst::Udiv128 {
                    hi: 0,
                    lo: 1,
                    divisor: 2,
                },
            ]);
            run_one(&mut f);
            match want {
                Some(q) => assert!(
                    matches!(f.insts[3], Inst::Imm(k) if k == q),
                    "{:?}",
                    f.insts[3]
                ),
                None => assert!(
                    matches!(f.insts[3], Inst::Udiv128 { .. }),
                    "{:?}",
                    f.insts[3]
                ),
            }
        }
    }

    /// Unsigned, `x < 0` and `x >= 0` are constants. The other comparisons with
    /// 0 and those with 1 that tell 0 from the rest are tests for zero.
    #[test]
    fn an_unsigned_comparison_with_zero_or_one_is_a_constant_or_a_test_for_zero() {
        let compare = |op, rhs_imm| Inst::BinopI {
            op,
            lhs: 0,
            rhs_imm,
        };
        for (op, k, want) in [
            (BinOp::Ult, 0, Inst::Imm(0)),
            (BinOp::Uge, 0, Inst::Imm(1)),
            (BinOp::Ule, 0, compare(BinOp::Eq, 0)),
            (BinOp::Ugt, 0, compare(BinOp::Ne, 0)),
            (BinOp::Ult, 1, compare(BinOp::Eq, 0)),
            (BinOp::Uge, 1, compare(BinOp::Ne, 0)),
            (BinOp::Ule, 1, compare(BinOp::Ule, 1)),
            (BinOp::Ugt, 1, compare(BinOp::Ugt, 1)),
            (BinOp::Lt, 1, compare(BinOp::Lt, 1)),
            (BinOp::Gt, 0, compare(BinOp::Gt, 0)),
        ] {
            let mut f = fresh(vec![Inst::LocalAddr(0), compare(op, k)]);
            run_one(&mut f);
            let (got, want) = (format!("{:?}", f.insts[1]), format!("{want:?}"));
            assert_eq!(got, want, "{op:?} {k}");
        }
    }

    #[test]
    fn an_identity_operation_forwards_its_operand() {
        let forwards = [
            (BinOp::Add, 0),
            (BinOp::Sub, 0),
            (BinOp::Or, 0),
            (BinOp::Xor, 0),
            (BinOp::Shl, 0),
            (BinOp::Shr, 0),
            (BinOp::Shru, 0),
            (BinOp::Mul, 1),
            (BinOp::Div, 1),
            (BinOp::Divu, 1),
            (BinOp::And, -1),
        ];
        let keeps = [
            (BinOp::Add, 1),
            (BinOp::And, 0xffff_ffff),
            (BinOp::Mod, 1),
            (BinOp::Modu, 1),
            (BinOp::Ne, 0),
        ];
        for (op, k, forwarded) in forwards
            .iter()
            .map(|&(op, k)| (op, k, true))
            .chain(keeps.iter().map(|&(op, k)| (op, k, false)))
        {
            let mut f = fresh(vec![
                Inst::LocalAddr(0),
                Inst::BinopI {
                    op,
                    lhs: 0,
                    rhs_imm: k,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs_imm: 8,
                },
            ]);
            run_one(&mut f);
            let reads = match f.insts[2] {
                Inst::BinopI { lhs, .. } => lhs,
                ref other => panic!("{other:?}"),
            };
            assert_eq!(reads == 0, forwarded, "{op:?} {k}");
        }
    }

    /// A left shift by `k` reads its operand's low `64 - k` bits, so a mask
    /// that keeps them all is skipped and one that clears one stays.
    #[test]
    fn a_mask_a_left_shift_discards_is_skipped() {
        let run = |mask: i64, k: i64| {
            let mut f = fresh(vec![
                Inst::LocalAddr(0),
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: 0,
                    rhs_imm: mask,
                },
                Inst::BinopI {
                    op: BinOp::Shl,
                    lhs: 1,
                    rhs_imm: k,
                },
            ]);
            run_one(&mut f);
            match f.insts[2] {
                Inst::BinopI {
                    op: BinOp::Shl,
                    lhs,
                    rhs_imm,
                } if rhs_imm == k => lhs,
                ref other => panic!("{other:?}"),
            }
        };
        assert_eq!(run(0x3f_ffff, 42), 0, "22 bits kept by a shift by 42");
        assert_eq!(run(0xff_ffff_ffff, 24), 0, "40 bits kept by a shift by 24");
        // `(unsigned long long)hi << 32`: the zero extension of a 32-bit value.
        assert_eq!(run(0xffff_ffff, 32), 0, "32 bits kept by a shift by 32");
        assert_eq!(run(-2, 63), 1, "bit 0 cleared");
        assert_eq!(run(0x1f_ffff, 42), 1, "bit 21 cleared");
        assert_eq!(run(0x7fff_ffff, 32), 1, "bit 31 cleared");
    }

    /// The low word of an address is the address where it has 32 bits, also of
    /// one inside an object. Elsewhere, and past the object, bits can be lost.
    #[test]
    fn the_low_word_of_a_short_address_is_the_address() {
        let masked = |address: Inst, short: bool| {
            let low = Inst::BinopI {
                op: BinOp::And,
                lhs: 1,
                rhs_imm: 0xffff_ffff,
            };
            let read = Inst::Load {
                addr: 2,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            };
            let mut f = fresh(vec![Inst::LocalAddr(-3), address, low, read]);
            f.multi_cell_slots = vec![(-3, 3)];
            f.short_addresses = short;
            run_one(&mut f);
            !matches!(f.insts[3], Inst::Load { addr: 2, .. })
        };
        let member = |rhs_imm| Inst::BinopI {
            op: BinOp::Add,
            lhs: 0,
            rhs_imm,
        };
        for (address, is_short) in [
            (Inst::LocalAddr(-3), true),
            (Inst::ImmData(16), true),
            (member(8), true),
            (member(24), true),
            (member(25), false),
            (member(-8), false),
            (member(0xffff_fff8), false),
        ] {
            assert_eq!(masked(address.clone(), true), is_short, "{address:?}");
            assert!(!masked(address, false));
        }
    }

    /// The bits of a double as an integer and back are the double, and those
    /// of an integer as a double and back the integer.
    #[test]
    fn a_round_trip_of_bits_is_the_value() {
        let cast = |kind, value| Inst::FpCast { kind, value };
        let param = |idx, kind| Inst::ParamRef { idx, kind };
        let mut f = fresh(vec![
            param(0, LoadKind::F64),
            param(1, LoadKind::I64),
            cast(FpCastKind::FpBits, 0),
            cast(FpCastKind::BitsFp, 2),
            cast(FpCastKind::BitsFp, 1),
            cast(FpCastKind::FpBits, 4),
            cast(FpCastKind::FpToInt, 3),
            Inst::Neg(5),
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[6], Inst::FpCast { value: 0, .. }));
        assert!(matches!(f.insts[7], Inst::Neg(1)));
    }

    /// `x + 1 < x`, unsigned, is the overflow check of the addition: `x` is
    /// the greatest value. Of `x + 2`, and signed, it is left as it is.
    #[test]
    fn an_overflow_check_of_the_next_value_is_one_comparison() {
        let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        let add = |rhs_imm| Inst::BinopI {
            op: BinOp::Add,
            lhs: 0,
            rhs_imm,
        };
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let mut f = fresh(vec![
            param,
            add(1),
            add(2),
            binop(BinOp::Ult, 1, 0),
            binop(BinOp::Ule, 0, 1),
            binop(BinOp::Ult, 2, 0),
            binop(BinOp::Lt, 1, 0),
            binop(BinOp::Ugt, 1, 0),
        ]);
        run_one(&mut f);
        let is_end = |v: usize, op: BinOp| matches!(f.insts[v], Inst::BinopI { op: o, lhs: 0, rhs_imm: -1 } if o == op);
        assert!(
            is_end(3, BinOp::Eq) && is_end(4, BinOp::Ne),
            "{:?}",
            f.insts
        );
        for v in 5..8 {
            assert!(matches!(f.insts[v], Inst::Binop { .. }), "{:?}", f.insts[v]);
        }
    }

    /// Two sums of one value are equal if they add the same, all of it or its
    /// low word as the comparison reads them. Their order depends on the
    /// value, and that of two values is not known.
    #[test]
    fn sums_of_one_value_are_equal_if_they_add_the_same() {
        let add = |lhs, rhs_imm| Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        };
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        let mut f = fresh(vec![
            param(0),
            param(1),
            add(0, 8),
            add(0, 24),
            add(0, 8 + (1 << 32)),
            add(1, 8),
            binop(BinOp::Eq, 2, 3),
            binop(BinOp::Ne, 0, 3),
            binop(BinOp::Eq, 2, 4),
            binop(BinOp::Eq, 2, 4),
            binop(BinOp::Ult, 2, 3),
            binop(BinOp::Eq, 2, 5),
        ]);
        let is_low: Vec<bool> = (0..f.insts.len()).map(|v| v == 9).collect();
        f.cmp32 = is_low.into();
        run_one(&mut f);
        for (v, k) in [(6, 0), (7, 1), (8, 0), (9, 1)] {
            assert!(
                matches!(f.insts[v], Inst::Imm(i) if i == k),
                "{v}: {:?}",
                f.insts[v]
            );
        }
        for v in 10..12 {
            assert!(matches!(f.insts[v], Inst::Binop { .. }), "{:?}", f.insts[v]);
        }
    }

    /// The readers of a merge of one value read that value, also where a
    /// loop brings the merge back to itself. A merge of two values stays, as
    /// does one with a single edge.
    #[test]
    fn a_merge_of_one_value_is_that_value() {
        let phi = |values: &[ValueId]| Inst::Phi {
            incoming: (0..).zip(values.iter().copied()).collect(),
            kind: LoadKind::I64,
        };
        let load = |addr| Inst::Load {
            addr,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let mut f = fresh(vec![
            Inst::LocalAddr(-1),
            Inst::LocalAddr(-2),
            phi(&[0, 0]),
            phi(&[1, 3, 3]),
            phi(&[0, 1]),
            phi(&[0]),
            load(2),
            load(3),
            load(4),
            load(5),
        ]);
        run_one(&mut f);
        let read: Vec<ValueId> = (f.insts.iter())
            .filter_map(|i| match i {
                Inst::Load { addr, .. } => Some(*addr),
                _ => None,
            })
            .collect();
        assert_eq!(read, [0, 1, 4, 5]);
    }

    /// The value that cannot be zero decides its own tests, not those of
    /// the operand, which may be zero where the value is never made.
    #[test]
    fn a_value_that_is_never_zero_decides_its_own_tests() {
        let zero = |op, lhs| Inst::BinopI {
            op,
            lhs,
            rhs_imm: 0,
        };
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let mut f = fresh(vec![
            param,
            Inst::NonZero(0),
            Inst::NonZero(1),
            zero(BinOp::Eq, 2),
            zero(BinOp::Ne, 1),
            zero(BinOp::Eq, 0),
            zero(BinOp::Lt, 1),
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[3], Inst::Imm(0)), "{:?}", f.insts[3]);
        assert!(matches!(f.insts[4], Inst::Imm(1)), "{:?}", f.insts[4]);
        assert!(matches!(
            f.insts[5],
            Inst::BinopI {
                op: BinOp::Eq,
                lhs: 0,
                ..
            }
        ));
        assert!(matches!(
            f.insts[6],
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 1,
                ..
            }
        ));
    }

    /// A negated constant is the constant with its sign bit flipped: bit
    /// 63 of a double, bit 31 of a float's low-word pattern, zero
    /// included. A negation whose width differs from its operand's stays.
    #[test]
    fn negated_constant_flips_its_sign_bit() {
        let run = |bits: i64, f32_src: bool, f32_neg: bool| {
            let mut f = fresh(vec![Inst::Imm(bits), Inst::Fneg(0)]);
            f.f32_values = vec![f32_src, f32_neg].into();
            run_one(&mut f);
            f.insts[1].clone()
        };
        let neg = |x: f64| (-x).to_bits() as i64;
        assert!(
            matches!(run(2.5f64.to_bits() as i64, false, false), Inst::Imm(k) if k == neg(2.5))
        );
        assert!(matches!(run(0, false, false), Inst::Imm(i64::MIN)));
        let f32_bits = 2.5f32.to_bits() as i64;
        assert!(
            matches!(run(f32_bits, true, true), Inst::Imm(k) if k == (-2.5f32).to_bits() as i64)
        );
        assert!(matches!(run(f32_bits, true, false), Inst::Fneg(0)));
    }

    /// A quotient and a remainder corrected to round down are a shift and a
    /// mask if the divisor is a power of two. By another divisor only the
    /// test for the correction gets shorter, and a divisor below zero, whose
    /// remainders round up, stays as written.
    #[test]
    fn a_division_corrected_to_round_down_is_a_shift_or_a_mask() {
        let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        let zero = |op, lhs| Inst::BinopI {
            op,
            lhs,
            rhs_imm: 0,
        };
        let folded = |d: i64| {
            let param = Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            };
            let mut f = fresh(vec![
                param,
                Inst::Imm(d),
                binop(BinOp::Div, 0, 1),
                binop(BinOp::Mod, 0, 1),
                zero(BinOp::Ne, 3),
                binop(BinOp::Xor, 3, 1),
                zero(BinOp::Lt, 5),
                binop(BinOp::And, 4, 6),
                binop(BinOp::Sub, 2, 7),
                Inst::Neg(7),
                binop(BinOp::And, 1, 9),
                binop(BinOp::Add, 3, 10),
                binop(BinOp::Xor, 8, 11),
            ]);
            run_one(&mut f);
            f
        };
        for s in [1, 3, 62] {
            let f = folded(1 << s);
            let expect = [(8, BinOp::Shr, s), (11, BinOp::And, (1 << s) - 1)];
            for (v, op, imm) in expect {
                assert!(
                    matches!(f.insts[v], Inst::BinopI { op: o, lhs: 0, rhs_imm } if o == op && rhs_imm == imm),
                    "{s}: {:?}",
                    f.insts[v]
                );
            }
        }
        let f = folded(10);
        assert!(matches!(
            f.insts[6],
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 3,
                rhs_imm: 0
            }
        ));
        assert!(matches!(
            f.insts[8],
            Inst::Binop {
                op: BinOp::Sub,
                lhs: 2,
                rhs: 6
            }
        ));
        let f = folded(-8);
        assert!(matches!(
            f.insts[6],
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 5,
                rhs_imm: 0
            }
        ));
        assert!(matches!(
            f.insts[8],
            Inst::Binop {
                op: BinOp::Sub,
                lhs: 2,
                rhs: 7
            }
        ));
    }

    #[test]
    fn rhs_imm_rewrites_to_binopi_for_safe_ops() {
        let mut f = fresh(vec![
            Inst::LocalAddr(0),
            Inst::Imm(9),
            Inst::Binop {
                op: BinOp::Shru,
                lhs: 0,
                rhs: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(
            f.insts[2],
            Inst::BinopI {
                op: BinOp::Shru,
                lhs: 0,
                rhs_imm: 9,
            }
        ));
    }

    /// A product by a power of two has one form, whether the lowering or a fold
    /// makes it, so the passes that look for a scaled subscript find one.
    #[test]
    fn a_product_by_a_power_of_two_is_a_shift() {
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        for (by, op, rhs_imm) in [
            (64, BinOp::Shl, 6),
            (1 << 62, BinOp::Shl, 62),
            (24, BinOp::Mul, 24),
            (-8, BinOp::Mul, -8),
            (i64::MIN, BinOp::Mul, i64::MIN),
        ] {
            let product = Inst::Binop {
                op: BinOp::Mul,
                lhs: 0,
                rhs: 1,
            };
            let mut f = fresh(vec![param.clone(), Inst::Imm(by), product]);
            run_one(&mut f);
            let Inst::BinopI {
                op: o, rhs_imm: k, ..
            } = f.insts[2]
            else {
                panic!("{:?}", f.insts[2]);
            };
            assert_eq!((o, k), (op, rhs_imm));
        }
    }

    #[test]
    fn div_mod_never_rewrite_to_binopi() {
        // Pins BINOPI_SAFE to the emitters' coverage: the x86_64
        // BinopI arm panics on Div / Divu / Mod / Modu and the
        // aarch64 arm bails on Mod / Modu.
        for op in [BinOp::Div, BinOp::Divu, BinOp::Mod, BinOp::Modu] {
            assert!(!binopi_safe(op), "{op:?}");
            let mut f = fresh(vec![
                Inst::LocalAddr(0),
                Inst::Imm(2),
                Inst::Binop { op, lhs: 0, rhs: 1 },
            ]);
            run_one(&mut f);
            assert!(matches!(f.insts[2], Inst::Binop { .. }), "{op:?}");
        }
        for op in [
            BinOp::Fadd,
            BinOp::Fsub,
            BinOp::Fmul,
            BinOp::Fdiv,
            BinOp::Feq,
            BinOp::Fne,
            BinOp::Flt,
            BinOp::Fgt,
            BinOp::Fle,
            BinOp::Fge,
            BinOp::FltQuiet,
            BinOp::FgtQuiet,
            BinOp::FleQuiet,
            BinOp::FgeQuiet,
            BinOp::Fone,
            BinOp::Funo,
        ] {
            assert!(!binopi_safe(op), "{op:?}");
        }
        for op in [
            BinOp::Add,
            BinOp::Sub,
            BinOp::Mul,
            BinOp::And,
            BinOp::Or,
            BinOp::Xor,
            BinOp::Shl,
            BinOp::Shr,
            BinOp::Shru,
            BinOp::Ror,
            BinOp::Eq,
            BinOp::Ne,
            BinOp::Lt,
            BinOp::Gt,
            BinOp::Le,
            BinOp::Ge,
            BinOp::Ult,
            BinOp::Ugt,
            BinOp::Ule,
            BinOp::Uge,
        ] {
            assert!(binopi_safe(op), "{op:?}");
        }
    }

    #[test]
    fn lhs_imm_commutes_and_mirrors() {
        // 5 + x -> x + 5.
        let mut f = fresh(vec![
            Inst::Imm(5),
            Inst::LocalAddr(0),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(
            f.insts[2],
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                rhs_imm: 5,
            }
        ));
        // 5 < x -> x > 5.
        let mut f = fresh(vec![
            Inst::Imm(5),
            Inst::LocalAddr(0),
            Inst::Binop {
                op: BinOp::Lt,
                lhs: 0,
                rhs: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(
            f.insts[2],
            Inst::BinopI {
                op: BinOp::Gt,
                lhs: 1,
                rhs_imm: 5,
            }
        ));
        // 5 - x has no rhs-imm form; it must stay put.
        let mut f = fresh(vec![
            Inst::Imm(5),
            Inst::LocalAddr(0),
            Inst::Binop {
                op: BinOp::Sub,
                lhs: 0,
                rhs: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[2], Inst::Binop { op: BinOp::Sub, .. }));
    }

    #[test]
    fn f32_flagged_imm_does_not_fold() {
        // An f32 Imm carries the low-32 bit pattern; folding it with
        // the f64-widened evaluator convention would corrupt it.
        let mut f = fresh(vec![
            Inst::Imm(0x3f80_0000),
            Inst::Extend {
                value: 0,
                kind: LoadKind::I32,
                nsw: false,
            },
        ]);
        f.f32_values[0] = true;
        run_one(&mut f);
        assert!(matches!(f.insts[1], Inst::Extend { .. }));
    }

    #[test]
    fn address_imms_do_not_fold() {
        // ImmData is a data-segment offset patched at write time, not
        // an integer constant; it must survive as the BinopI operand.
        let mut f = fresh(vec![
            Inst::ImmData(64),
            Inst::Imm(8),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[0], Inst::ImmData(64)));
        assert!(matches!(
            f.insts[2],
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 0,
                rhs_imm: 8,
            }
        ));
    }

    #[test]
    fn shared_wide_imm_keeps_register_form() {
        // A scratch-materialized immediate (Xor with a wide constant)
        // shared by two ops must stay a register operand: rewriting
        // both would duplicate the constant materialization per use.
        let mut f = fresh(vec![
            Inst::LocalAddr(0),
            Inst::Imm(0x0123_4567_89ab_cdef),
            Inst::Binop {
                op: BinOp::Xor,
                lhs: 0,
                rhs: 1,
            },
            Inst::Binop {
                op: BinOp::Xor,
                lhs: 0,
                rhs: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[2], Inst::Binop { .. }));
        assert!(matches!(f.insts[3], Inst::Binop { .. }));
    }

    #[test]
    fn single_use_wide_imm_rewrites() {
        let mut f = fresh(vec![
            Inst::LocalAddr(0),
            Inst::Imm(0x0123_4567_89ab_cdef),
            Inst::Binop {
                op: BinOp::Xor,
                lhs: 0,
                rhs: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(
            f.insts[2],
            Inst::BinopI {
                op: BinOp::Xor,
                lhs: 0,
                rhs_imm: 0x0123_4567_89ab_cdef,
            }
        ));
    }

    #[test]
    fn extend_of_imm_folds_per_kind() {
        let mut f = fresh(vec![
            Inst::Imm(0x1_8000),
            Inst::Extend {
                value: 0,
                kind: LoadKind::I16,
                nsw: false,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[1], Inst::Imm(-32768)));
    }

    #[test]
    fn an_undefined_phi_income_takes_the_constant_the_others_agree_on() {
        // `int x; if (c) x = 7; return x + 1;`: the edge with no store may
        // carry any value, so the merge is 7. Two disagreeing constants
        // still leave it unknown.
        let merge = |second: Inst| {
            fresh(vec![
                Inst::Undef,
                Inst::Imm(7),
                second,
                Inst::Phi {
                    incoming: vec![(0, 0), (1, 1), (2, 2)],
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs_imm: 1,
                },
            ])
        };
        let mut f = merge(Inst::Imm(7));
        run_one(&mut f);
        assert!(matches!(f.insts[4], Inst::Imm(8)), "{:?}", f.insts[4]);
        let mut f = merge(Inst::Imm(9));
        run_one(&mut f);
        assert!(matches!(f.insts[4], Inst::BinopI { .. }));
        // A phi none of whose incomes is defined has no value to agree on.
        let all_undef = [
            Inst::Undef,
            Inst::Phi {
                incoming: vec![(0, 0)],
                kind: LoadKind::I64,
            },
        ];
        assert_eq!(imm_through_phis(&all_undef, &[], 1), None);
    }

    #[test]
    fn an_undefined_value_an_instruction_reads_folds_as_zero() {
        // A bit-field store into a fresh object reads its storage unit:
        // `(u & ~3) | 1` over the unread unit is 1.
        let mut f = fresh(vec![
            Inst::Undef,
            Inst::BinopI {
                op: BinOp::And,
                lhs: 0,
                rhs_imm: !3,
            },
            Inst::BinopI {
                op: BinOp::Or,
                lhs: 1,
                rhs_imm: 1,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(f.insts[2], Inst::Imm(1)), "{:?}", f.insts);
    }

    /// `phi(1, 0)` at index 2, with `insts[3..]` as the consumers under test.
    fn with_select(mut consumers: Vec<Inst>) -> FunctionSsa {
        let mut insts = vec![
            Inst::Imm(1),
            Inst::Imm(0),
            Inst::Phi {
                incoming: vec![(0, 0), (1, 1)],
                kind: LoadKind::I64,
            },
        ];
        insts.append(&mut consumers);
        fresh(insts)
    }

    #[test]
    fn select_invariant_comparison_folds() {
        // Both incomings are <= 3, so `ugt 3` is 0 either way. The select
        // itself is left alone: its value does depend on the condition.
        let mut f = with_select(vec![Inst::BinopI {
            op: BinOp::Ugt,
            lhs: 2,
            rhs_imm: 3,
        }]);
        assert!(fold_selects(&mut f));
        assert!(matches!(f.insts[3], Inst::Imm(0)));
        assert!(matches!(f.insts[2], Inst::Phi { .. }));
    }

    #[test]
    fn select_variant_consumer_is_left_alone() {
        // `+ 1` is 2 or 1: the consumer does depend on the condition.
        let mut f = with_select(vec![Inst::BinopI {
            op: BinOp::Add,
            lhs: 2,
            rhs_imm: 1,
        }]);
        assert!(!fold_selects(&mut f));
        assert!(matches!(f.insts[3], Inst::BinopI { .. }));
    }

    #[test]
    fn select_invariant_mask_folds_through_a_variant_chain() {
        // The `or` intermediates differ per incoming (5 / 4), so they are
        // walked through rather than folded; the mask over them selects
        // no bit either can set, so it folds.
        let mut f = with_select(vec![
            Inst::BinopI {
                op: BinOp::Or,
                lhs: 2,
                rhs_imm: 4,
            },
            Inst::BinopI {
                op: BinOp::And,
                lhs: 3,
                rhs_imm: 0x1_8000,
            },
        ]);
        assert!(fold_selects(&mut f));
        assert!(matches!(f.insts[3], Inst::BinopI { op: BinOp::Or, .. }));
        assert!(matches!(f.insts[4], Inst::Imm(0)));
    }

    #[test]
    fn nested_select_contributes_its_values_to_the_outer_set() {
        // A nested `?:` merges a phi into a phi: the outer phi can produce
        // 1, 2 or 3, so `ugt 3` is 0 for every one of them.
        let mut f = fresh(vec![
            Inst::Imm(1),
            Inst::Imm(2),
            Inst::Phi {
                incoming: vec![(0, 0), (1, 1)],
                kind: LoadKind::I64,
            },
            Inst::Imm(3),
            Inst::Phi {
                incoming: vec![(0, 2), (1, 3)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Ugt,
                lhs: 4,
                rhs_imm: 3,
            },
        ]);
        assert_eq!(select_values(&f, 4), Some(vec![1, 2, 3]));
        assert!(fold_selects(&mut f));
        assert!(matches!(f.insts[5], Inst::Imm(0)));
    }

    #[test]
    fn loop_counter_phi_is_not_a_select() {
        // `phi(0, phi + 1)`: the back edge is not an immediate, so the set
        // of values is unknown and a comparison on it must survive.
        let mut f = fresh(vec![
            Inst::Imm(0),
            Inst::Phi {
                incoming: vec![(0, 0), (1, 2)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                rhs_imm: 1,
            },
            Inst::BinopI {
                op: BinOp::Ugt,
                lhs: 1,
                rhs_imm: 3,
            },
        ]);
        assert_eq!(select_values(&f, 1), None);
        assert!(!fold_selects(&mut f));
    }

    #[test]
    fn select_with_a_non_constant_incoming_is_refused() {
        // A loop-carried phi has an incoming that is not an immediate, so
        // the set of values it can take is unknown.
        let mut f = fresh(vec![
            Inst::Imm(1),
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            Inst::Phi {
                incoming: vec![(0, 0), (1, 1)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Ugt,
                lhs: 2,
                rhs_imm: 3,
            },
        ]);
        assert!(!fold_selects(&mut f));
        assert!(matches!(f.insts[3], Inst::BinopI { .. }));
    }

    #[test]
    fn fp_kind_select_is_refused() {
        // An F64 phi merges bit patterns; the integer evaluator must not
        // compute on them.
        let mut f = fresh(vec![
            Inst::Imm(1),
            Inst::Imm(0),
            Inst::Phi {
                incoming: vec![(0, 0), (1, 1)],
                kind: LoadKind::F64,
            },
            Inst::BinopI {
                op: BinOp::Ugt,
                lhs: 2,
                rhs_imm: 3,
            },
        ]);
        assert!(!fold_selects(&mut f));
    }

    #[test]
    fn same_operand_integer_compares_fold() {
        for (op, want) in [
            (BinOp::Eq, 1),
            (BinOp::Le, 1),
            (BinOp::Ge, 1),
            (BinOp::Ule, 1),
            (BinOp::Uge, 1),
            (BinOp::Ne, 0),
            (BinOp::Lt, 0),
            (BinOp::Gt, 0),
            (BinOp::Ult, 0),
            (BinOp::Ugt, 0),
        ] {
            let mut f = fresh(vec![Inst::LocalAddr(0), Inst::Binop { op, lhs: 0, rhs: 0 }]);
            run_one(&mut f);
            assert!(
                matches!(f.insts[1], Inst::Imm(k) if k == want),
                "{op:?} -> {want}"
            );
        }
        // A shift or a product on a shared operand stays put.
        for op in [BinOp::Shl, BinOp::Mul] {
            let mut f = fresh(vec![Inst::LocalAddr(0), Inst::Binop { op, lhs: 0, rhs: 0 }]);
            run_one(&mut f);
            assert!(matches!(f.insts[1], Inst::Binop { .. }), "{op:?}");
        }
    }

    #[test]
    fn a_conversion_of_a_constant_folds_where_defined() {
        let f64b = |x: f64| x.to_bits() as i64;
        let f32b = |x: f32| i64::from(x.to_bits());
        let folds = [
            (
                FpCastKind::F32ToF64,
                f32b(1.5),
                (true, false),
                Some(f64b(1.5)),
            ),
            (
                FpCastKind::F64ToF32,
                f64b(0.1),
                (false, true),
                Some(f32b(0.1)),
            ),
            (FpCastKind::IntToFp, -7, (false, false), Some(f64b(-7.0))),
            // One rounding to `float`, not two through `double`.
            (
                FpCastKind::IntToFp,
                0x20_0000_2000_0001,
                (false, true),
                Some(0x5a00_0001),
            ),
            (
                FpCastKind::UIntToFp,
                -1,
                (false, false),
                Some(f64b(18_446_744_073_709_551_616.0)),
            ),
            (
                FpCastKind::UIntToFp,
                -1,
                (false, true),
                Some(f32b(18_446_744_073_709_551_616.0)),
            ),
            (FpCastKind::FpToInt, f64b(-2.75), (false, false), Some(-2)),
            (FpCastKind::FpToInt, f32b(-2.75), (true, false), Some(-2)),
            (
                FpCastKind::FpToInt,
                f64b(-9_223_372_036_854_775_808.0),
                (false, false),
                Some(i64::MIN),
            ),
            (
                FpCastKind::UFpToInt,
                f64b(3e9),
                (false, false),
                Some(3_000_000_000),
            ),
            (FpCastKind::UFpToInt, f64b(-0.5), (false, false), Some(0)),
            // Out of range, a NaN, or an operand of the other width.
            (
                FpCastKind::FpToInt,
                f64b(9_223_372_036_854_775_808.0),
                (false, false),
                None,
            ),
            (FpCastKind::UFpToInt, f64b(-1.0), (false, false), None),
            // The saturating conversions fold every operand.
            (
                FpCastKind::FpToIntSat,
                f64b(1e300),
                (false, false),
                Some(i64::MAX),
            ),
            (
                FpCastKind::FpToIntSat,
                f64b(f64::NEG_INFINITY),
                (false, false),
                Some(i64::MIN),
            ),
            (
                FpCastKind::FpToIntSat,
                f64b(f64::NAN),
                (false, false),
                Some(0),
            ),
            (FpCastKind::FpToIntSat, f32b(-2.75), (true, false), Some(-2)),
            (FpCastKind::UFpToIntSat, f64b(-1.0), (false, false), Some(0)),
            (
                FpCastKind::UFpToIntSat,
                f64b(1.9e19),
                (false, false),
                Some(-1),
            ),
            (
                FpCastKind::UFpToIntSat,
                f64b(f64::NAN),
                (false, false),
                Some(0),
            ),
            (FpCastKind::F32ToF64, f32b(f32::NAN), (true, false), None),
            (FpCastKind::F64ToF32, f64b(f64::NAN), (false, true), None),
            (FpCastKind::F32ToF64, f64b(1.5), (false, false), None),
            (FpCastKind::IntToFp, f32b(1.5), (true, false), None),
        ];
        for (kind, k, (src_f32, dst_f32), want) in folds {
            assert_eq!(
                eval_fp_cast(kind, k, src_f32, dst_f32),
                want,
                "{kind:?} {k:#x}"
            );
        }
    }

    #[test]
    fn a_compare_marked_for_32_bits_folds_on_the_low_words() {
        // The sign extension of 0xFEFE_FEFE against its zero extension:
        // unequal as 64-bit values, equal in the low word a 32-bit compare
        // reads.
        for (marked, want) in [(true, 0), (false, 1)] {
            let mut f = fresh(vec![
                Inst::Imm(0xFEFE_FEFE_u32 as i32 as i64),
                Inst::BinopI {
                    op: BinOp::Ne,
                    lhs: 0,
                    rhs_imm: 0xFEFE_FEFE,
                },
            ]);
            f.cmp32 = vec![false, marked].into();
            run_one(&mut f);
            assert!(
                matches!(f.insts[1], Inst::Imm(k) if k == want),
                "marked {marked}"
            );
        }
    }

    #[test]
    fn same_operand_arithmetic_folds() {
        for (op, zero) in [
            (BinOp::Sub, true),
            (BinOp::Xor, true),
            (BinOp::And, false),
            (BinOp::Or, false),
        ] {
            let mut f = fresh(vec![
                Inst::LocalAddr(0),
                Inst::Binop { op, lhs: 0, rhs: 0 },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs_imm: 8,
                },
            ]);
            run_one(&mut f);
            if zero {
                assert!(
                    matches!(f.insts[1], Inst::Imm(0)),
                    "{op:?}: {:?}",
                    f.insts[1]
                );
            } else {
                assert!(
                    matches!(f.insts[2], Inst::BinopI { lhs: 0, .. }),
                    "{op:?} forwards its operand: {:?}",
                    f.insts[2]
                );
            }
        }
    }

    #[test]
    fn set_bits_absorb_what_reads_only_them() {
        let or_then = |k: i64, reader: Inst| {
            let mut f = fresh(vec![
                Inst::LocalAddr(0),
                Inst::BinopI {
                    op: BinOp::Or,
                    lhs: 0,
                    rhs_imm: k,
                },
                reader,
            ]);
            run_one(&mut f);
            f.insts[if k == -1 { 1 } else { 2 }].clone()
        };
        let and = |m: i64| Inst::BinopI {
            op: BinOp::And,
            lhs: 1,
            rhs_imm: m,
        };
        let extend = |kind: LoadKind| Inst::Extend {
            value: 1,
            kind,
            nsw: false,
        };
        assert!(matches!(or_then(-1, and(7)), Inst::Imm(-1)));
        assert!(matches!(or_then(0xff, and(0x0f)), Inst::Imm(0x0f)));
        assert!(matches!(or_then(0xff, and(0x1ff)), Inst::BinopI { .. }));
        assert!(matches!(
            or_then(0xffff_ffff, and(0xffff_ffff)),
            Inst::Imm(0xffff_ffff)
        ));
        assert!(matches!(
            or_then(0xffff_ffff, extend(LoadKind::I32)),
            Inst::Imm(-1)
        ));
        assert!(matches!(or_then(0xff, extend(LoadKind::I8)), Inst::Imm(-1)));
        assert!(matches!(
            or_then(0x7fff_ffff, extend(LoadKind::I32)),
            Inst::Extend { .. }
        ));
    }

    fn facts(nonnull_pcs: &[usize]) -> AddrFacts {
        AddrFacts {
            nonnull_syms: BTreeSet::new(),
            nonnull_code_pcs: nonnull_pcs.iter().copied().collect(),
            weak_data: Vec::new(),
            weak_tls: Vec::new(),
        }
    }

    #[test]
    fn null_compare_of_defined_function_address_folds() {
        // `addr == 0` on a defined function's address is 0; `!= 0` is 1.
        let mut f = fresh(vec![
            Inst::ImmCode(7),
            Inst::BinopI {
                op: BinOp::Eq,
                lhs: 0,
                rhs_imm: 0,
            },
            Inst::BinopI {
                op: BinOp::Ne,
                lhs: 0,
                rhs_imm: 0,
            },
        ]);
        assert!(fold_addr_compares(&mut f, &facts(&[7])));
        assert!(matches!(f.insts[1], Inst::Imm(0)));
        assert!(matches!(f.insts[2], Inst::Imm(1)));
    }

    #[test]
    fn null_compare_of_extern_placeholder_pc_is_refused() {
        // An extern function's placeholder ent_pc is not a defined pc,
        // so its address may bind to zero.
        let mut f = fresh(vec![
            Inst::ImmCode(7),
            Inst::BinopI {
                op: BinOp::Eq,
                lhs: 0,
                rhs_imm: 0,
            },
        ]);
        assert!(!fold_addr_compares(&mut f, &facts(&[])));
        assert!(matches!(f.insts[1], Inst::BinopI { .. }));
    }

    #[test]
    fn null_compare_of_weak_or_extern_sym_ref_is_refused() {
        // An extern-resolved instruction is judged by its symbol: sym 5
        // has no non-weak definition here, so no fold.
        let mut f = fresh(vec![
            Inst::ImmCode(0),
            Inst::BinopI {
                op: BinOp::Eq,
                lhs: 0,
                rhs_imm: 0,
            },
        ]);
        f.extern_imm_code_refs.push((0, 5));
        assert!(!fold_addr_compares(&mut f, &facts(&[0])));
        assert!(matches!(f.insts[1], Inst::BinopI { .. }));
        // The same sym with a non-weak definition folds.
        let mut g = fresh(vec![
            Inst::ImmCode(0),
            Inst::BinopI {
                op: BinOp::Eq,
                lhs: 0,
                rhs_imm: 0,
            },
        ]);
        g.extern_imm_code_refs.push((0, 5));
        let mut fx = facts(&[]);
        fx.nonnull_syms.insert(5);
        assert!(fold_addr_compares(&mut g, &fx));
        assert!(matches!(g.insts[1], Inst::Imm(0)));
    }

    #[test]
    fn null_compare_of_weak_data_range_is_refused() {
        let mut fx = facts(&[]);
        fx.weak_data.push((64, 72));
        // Inside the weak definition's range: refused.
        let mut f = fresh(vec![
            Inst::ImmData(64),
            Inst::BinopI {
                op: BinOp::Ne,
                lhs: 0,
                rhs_imm: 0,
            },
        ]);
        assert!(!fold_addr_compares(&mut f, &fx));
        // Outside it: this unit's non-weak storage, never null.
        let mut g = fresh(vec![
            Inst::ImmData(128),
            Inst::BinopI {
                op: BinOp::Ne,
                lhs: 0,
                rhs_imm: 0,
            },
        ]);
        assert!(fold_addr_compares(&mut g, &fx));
        assert!(matches!(g.insts[1], Inst::Imm(1)));
    }

    #[test]
    fn identical_address_constant_operands_fold() {
        // Two distinct defs of the same function address -- the shape
        // inlining leaves -- compare as the same pointer.
        let mut f = fresh(vec![
            Inst::ImmCode(7),
            Inst::ImmCode(7),
            Inst::Binop {
                op: BinOp::Ne,
                lhs: 0,
                rhs: 1,
            },
        ]);
        assert!(fold_addr_compares(&mut f, &facts(&[])));
        assert!(matches!(f.insts[2], Inst::Imm(0)));
        // Two extern placeholders with the same payload but different
        // symbols are different addresses: refused.
        let mut g = fresh(vec![
            Inst::ImmCode(0),
            Inst::ImmCode(0),
            Inst::Binop {
                op: BinOp::Ne,
                lhs: 0,
                rhs: 1,
            },
        ]);
        g.extern_imm_code_refs.push((0, 3));
        g.extern_imm_code_refs.push((1, 4));
        assert!(!fold_addr_compares(&mut g, &facts(&[])));
        // The same extern symbol on both sides is one address.
        let mut h = fresh(vec![
            Inst::ImmCode(0),
            Inst::ImmCode(0),
            Inst::Binop {
                op: BinOp::Eq,
                lhs: 0,
                rhs: 1,
            },
        ]);
        h.extern_imm_code_refs.push((0, 3));
        h.extern_imm_code_refs.push((1, 3));
        assert!(fold_addr_compares(&mut h, &facts(&[])));
        assert!(matches!(h.insts[2], Inst::Imm(1)));
    }

    /// `x != 0` over a comparison result redirects its consumers to
    /// the comparison; the renormalize goes dead.
    #[test]
    fn bool_renormalize_redirects_to_the_source() {
        let mut f = fresh(vec![
            Inst::LoadLocal {
                disp: 0,
                off: 2,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 3,
            },
            Inst::BinopI {
                op: BinOp::Ne,
                lhs: 1,
                rhs_imm: 0,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 2,
                kind: crate::badc_codegen::ir::StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        ]);
        run_one(&mut f);
        assert!(
            matches!(
                f.insts[3],
                Inst::StoreLocal {
                    disp: 0,
                    value: 1,
                    ..
                }
            ),
            "store must read the comparison, got {:?}",
            f.insts[3]
        );
    }

    /// `x != 0` over a value that is not provably 0/1 keeps its
    /// consumers.
    #[test]
    fn renormalize_of_a_non_bool_value_stays() {
        let mut f = fresh(vec![
            Inst::LoadLocal {
                disp: 0,
                off: 2,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 0,
                rhs_imm: 3,
            },
            Inst::BinopI {
                op: BinOp::Ne,
                lhs: 1,
                rhs_imm: 0,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 2,
                kind: crate::badc_codegen::ir::StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(
            f.insts[3],
            Inst::StoreLocal {
                disp: 0,
                value: 2,
                ..
            }
        ));
    }

    /// A phi merging a comparison with a 0/1 constant is 0/1, so a
    /// renormalize over it also redirects (the short-circuit merge
    /// shape).
    #[test]
    fn bool_renormalize_sees_through_a_bool_phi() {
        let mut f = fresh(vec![
            Inst::LoadLocal {
                disp: 0,
                off: 2,
                kind: LoadKind::I64,
                volatile: false,
            },
            Inst::BinopI {
                op: BinOp::Ugt,
                lhs: 0,
                rhs_imm: 9,
            },
            Inst::Imm(0),
            Inst::Phi {
                incoming: vec![(0, 1), (1, 2)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Ne,
                lhs: 3,
                rhs_imm: 0,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 4,
                kind: crate::badc_codegen::ir::StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        ]);
        run_one(&mut f);
        assert!(matches!(
            f.insts[5],
            Inst::StoreLocal {
                disp: 0,
                value: 3,
                ..
            }
        ));
    }
}
