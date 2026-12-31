//! Doubles that phis and loads hold as 64-bit integers.
//!
//! An aggregate of doubles copied a word at a time leaves integer phis where
//! a field lives across a join. What enters such a phi is the bits of a double
//! ([`FpCastKind::FpBits`]) and each reader makes a double of them
//! ([`FpCastKind::BitsFp`]): a move between register files per use. A group of
//! joined phis, with the loads they take, holds doubles where that leaves fewer
//! moves to run. An income of another origin is then converted at the end of
//! its block, and the readers of the integer share one conversion.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{
    BlockId, FpCastKind, FunctionSsa, Inst, LoadKind, StoreKind, ValueId,
};
use crate::badc_codegen::ssa::operands::compute_use_counts;
use crate::badc_codegen::ssa::reg_alloc::block_weights;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};

pub(crate) fn run(funcs: &mut [FunctionSsa]) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        run_one(func);
    });
}

/// The operand of `v`, a cast of the given kind.
fn cast_of(func: &FunctionSsa, v: ValueId, want: FpCastKind) -> Option<ValueId> {
    match func.insts.get(v as usize) {
        Some(&Inst::FpCast { kind, value }) if kind == want => Some(value),
        _ => None,
    }
}

/// Whether `v` is a phi or a load that holds a 64-bit integer and could hold
/// a double.
fn is_word(func: &FunctionSsa, v: ValueId) -> bool {
    matches!(
        func.insts.get(v as usize),
        Some(
            Inst::Phi {
                kind: LoadKind::I64,
                ..
            } | Inst::Load {
                kind: LoadKind::I64,
                volatile: false,
                ..
            } | Inst::LoadLocal {
                kind: LoadKind::I64,
                volatile: false,
                ..
            } | Inst::LoadIndexed {
                kind: LoadKind::I64,
                ..
            }
        )
    )
}

/// What a phi of doubles takes on an edge in place of the integer.
enum Income {
    /// The same value: another member of the group, or a constant.
    Same,
    Double(ValueId),
    /// The conversion that this insertion makes.
    Converted(usize),
}

fn root(parent: &mut [ValueId], mut v: ValueId) -> ValueId {
    while parent[v as usize] != v {
        parent[v as usize] = parent[parent[v as usize] as usize];
        v = parent[v as usize];
    }
    v
}

/// The value of a 64-bit integer store, which can store the double instead.
fn stored_word(inst: &Inst) -> Option<ValueId> {
    match *inst {
        Inst::Store {
            value,
            kind: StoreKind::I64,
            ..
        }
        | Inst::StoreLocal {
            value,
            kind: StoreKind::I64,
            ..
        }
        | Inst::StoreIndexed {
            value,
            kind: StoreKind::I64,
            ..
        } => Some(value),
        _ => None,
    }
}

/// The values that are to hold doubles, and those of them that some reader
/// wants as the integer.
struct Choice {
    double: Vec<bool>,
    read_as_word: Vec<bool>,
}

fn choose(func: &FunctionSsa) -> Choice {
    let n = func.insts.len();
    let mut parent: Vec<ValueId> = (0..n as ValueId).collect();
    for (phi, inst) in func.insts.iter().enumerate() {
        if let Inst::Phi { incoming, .. } = inst
            && is_word(func, phi as ValueId)
        {
            for &(_, v) in incoming.iter().filter(|&&(_, v)| is_word(func, v)) {
                let (a, b) = (root(&mut parent, phi as ValueId), root(&mut parent, v));
                parent[b as usize] = a;
            }
        }
    }
    let weights = block_weights(func);
    let weight = |b: usize| weights[b] as i64;
    let uses = compute_use_counts(func);
    let mut block_of = vec![0; n];
    for (b, block) in func.blocks.iter().enumerate() {
        (block.inst_range.clone()).for_each(|v| block_of[v as usize] = b);
    }
    // Per group, the moves that doubles save, less those that they need.
    let mut saved = vec![0i64; n];
    let mut read_as_word = vec![false; n];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if let Some(of) = cast_of(func, v, FpCastKind::BitsFp).filter(|&of| is_word(func, of)) {
                saved[root(&mut parent, of) as usize] += weight(b);
                continue;
            }
            let Inst::Phi { incoming, .. } = inst else {
                let mut stored = stored_word(inst);
                inst.for_each_operand(|of| {
                    // A store may read one value as its address, too.
                    if stored == Some(of) {
                        stored = None;
                    } else {
                        read_as_word[of as usize] |= is_word(func, of);
                    }
                });
                continue;
            };
            for &(pred, of) in incoming {
                if !is_word(func, v) {
                    read_as_word[of as usize] |= is_word(func, of);
                } else if !is_word(func, of) {
                    saved[root(&mut parent, v) as usize] += match func.insts[of as usize] {
                        Inst::Imm(_) | Inst::Undef => 0,
                        _ if cast_of(func, of, FpCastKind::FpBits).is_none() => {
                            -weight(pred as usize)
                        }
                        _ if uses[of as usize] == 1 => weight(block_of[of as usize]),
                        _ => 0,
                    };
                }
            }
        }
        (block.terminator).for_each_operand(|of| read_as_word[of as usize] |= is_word(func, of));
    }
    for v in (0..n).filter(|&v| read_as_word[v]) {
        saved[root(&mut parent, v as ValueId) as usize] -= weight(block_of[v]);
    }
    let double = (0..n as ValueId)
        .map(|v| is_word(func, v) && saved[root(&mut parent, v) as usize] > 0)
        .collect();
    Choice {
        double,
        read_as_word,
    }
}

/// Returns whether the function changed.
pub(crate) fn run_one(func: &mut FunctionSsa) -> bool {
    let n = func.insts.len();
    let reads_double = |v| cast_of(func, v, FpCastKind::BitsFp).is_some_and(|of| is_word(func, of));
    // A handler of structured exceptions reads a register at its start.
    if !(0..n as ValueId).any(reads_double) || func.has_seh() {
        return false;
    }
    let choice = choose(func);
    if !choice.double.contains(&true) {
        return false;
    }
    let mut ins: Vec<Insertion> = Vec::new();
    let mut insert = |at, kind, value| {
        ins.push(Insertion {
            at,
            inst: Inst::FpCast { kind, value },
            is_f32: false,
            copy_of: None,
        });
        ins.len() - 1
    };
    let mut words: Vec<(ValueId, usize)> = Vec::new();
    let mut converted: BTreeMap<(BlockId, ValueId), usize> = BTreeMap::new();
    let mut phis: Vec<(ValueId, Vec<Income>)> = Vec::new();
    for block in &func.blocks {
        let range = block.inst_range.clone();
        let is_phi = |v: ValueId| matches!(func.insts[v as usize], Inst::Phi { .. });
        let phis_end = range.clone().find(|&v| !is_phi(v)).unwrap_or(range.end);
        for v in range.clone().filter(|&v| choice.double[v as usize]) {
            if choice.read_as_word[v as usize] {
                let next = phis_end.max(v + 1);
                let at = match next < range.end {
                    true => At::Before(next),
                    false => At::After(range.end - 1),
                };
                words.push((v, insert(at, FpCastKind::FpBits, v)));
            }
            let Inst::Phi { incoming, .. } = &func.insts[v as usize] else {
                continue;
            };
            let incomes = incoming.iter().map(|&(pred, of)| {
                let is_constant = matches!(func.insts[of as usize], Inst::Imm(_) | Inst::Undef);
                if is_constant || choice.double[of as usize] {
                    return Income::Same;
                }
                if let Some(double) = cast_of(func, of, FpCastKind::FpBits) {
                    return Income::Double(double);
                }
                let at = tape::at_end(func, pred);
                let made = converted.entry((pred, of));
                Income::Converted(*made.or_insert_with(|| insert(at, FpCastKind::BitsFp, of)))
            });
            phis.push((v, incomes.collect()));
        }
    }
    let tape::Rewrite { remap, ids } = tape::insert(func, &ins);
    let new = |v: ValueId| remap[v as usize] as usize;
    let mut is_double = vec![false; func.insts.len()];
    for v in (0..n).filter(|&v| choice.double[v]) {
        is_double[new(v as ValueId)] = true;
    }
    let mut word: Vec<ValueId> = (0..func.insts.len() as ValueId).collect();
    for (v, i) in words {
        word[new(v)] = ids[i];
    }
    let mut double: Vec<ValueId> = (0..func.insts.len() as ValueId).collect();
    for (phi, incomes) in phis {
        if let Inst::Phi { incoming, kind } = &mut func.insts[new(phi)] {
            *kind = LoadKind::F64;
            for ((_, of), income) in incoming.iter_mut().zip(incomes) {
                match income {
                    Income::Same => {}
                    Income::Double(v) => *of = remap[v as usize],
                    Income::Converted(i) => *of = ids[i],
                }
            }
        }
    }
    for v in 0..func.insts.len() {
        let is_phi = matches!(func.insts[v], Inst::Phi { .. });
        if is_double[v] && is_phi {
            continue;
        }
        if let Some(of) = cast_of(func, v as ValueId, FpCastKind::BitsFp)
            && is_double[of as usize]
        {
            double[v] = of;
            continue;
        }
        if cast_of(func, v as ValueId, FpCastKind::FpBits).is_some() {
            continue;
        }
        let stored = stored_word(&func.insts[v]).filter(|&of| is_double[of as usize]);
        let reads_word = |of: ValueId| word[of as usize] != of;
        let mut changes = is_double[v] || stored.is_some();
        func.insts[v].for_each_operand(|of| changes |= reads_word(of));
        if !changes {
            continue;
        }
        let inst = &mut func.insts[v];
        inst.for_each_operand_mut(|of| *of = word[*of as usize]);
        match inst {
            Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::LoadIndexed { kind, .. }
                if is_double[v] =>
            {
                *kind = LoadKind::F64;
            }
            Inst::Store { kind, value, .. }
            | Inst::StoreLocal { kind, value, .. }
            | Inst::StoreIndexed { kind, value, .. } => {
                if let Some(of) = stored {
                    (*kind, *value) = (StoreKind::F64, of);
                }
            }
            _ => {}
        }
    }
    for b in 0..func.blocks.len() {
        let mut reads_word = false;
        (func.blocks[b].terminator).for_each_operand(|of| reads_word |= word[of as usize] != of);
        if reads_word {
            (func.blocks[b].terminator).for_each_operand_mut(|of| *of = word[*of as usize]);
        }
    }
    func.map_operands(|v| double.get(v as usize).copied().unwrap_or(v));
    for v in (0..func.insts.len()).filter(|&v| double[v] != v as ValueId) {
        func.blank(v);
    }
    true
}

#[cfg(test)]
mod tests;
