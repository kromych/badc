//! A small heap block that stays in its function is an object of the frame.
//!
//! The address that `malloc` or `calloc` gives for a constant size becomes that
//! of a frame object, and the calls of `free` go, if the function only reads
//! and writes through it, compares it with a null pointer, and frees it.
//! Nothing can tell the two apart then: a block lasts until it is freed (C17
//! 7.22.3p1), and its allocation may succeed whenever it is tried.
//! [`super::sroa`] splits the object like a local array.
//!
//! A call in a loop takes one object. Every value that points into a block is
//! computed after the call on each path, so none is left from the iteration
//! before.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::invokes::cleans_up;
use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, NO_VALUE, Terminator, ValueId};
use crate::badc_codegen::library_fns::{LibraryCalls, LibraryFn};
use crate::badc_codegen::ssa::operands::{compute_use_counts, for_each_operand, operands_read};
use crate::badc_codegen::ssa::tape::{self, At, Insertion};

/// The largest block that becomes a frame object, in bytes, and what those of
/// one function take of its frame.
const MAX_BLOCK: i64 = 512;
const MAX_FRAME: i64 = 2048;

/// A call that allocates a block, and the calls that free it.
struct Block {
    size: i64,
    is_zeroed: bool,
    frees: Vec<ValueId>,
}

/// Whether a block of `func` became an object.
pub(crate) fn run(func: &mut FunctionSsa, library: &LibraryCalls) -> bool {
    if func.has_returns_twice_call || func.has_seh() || func.is_naked {
        return false;
    }
    let mut blocks = small_blocks(func, library);
    if blocks.is_empty() {
        return false;
    }
    let into = pointers(func, &blocks);
    for v in needed_as_heap(func, library, &into, &mut blocks) {
        blocks.remove(&v);
    }
    let mut left = MAX_FRAME;
    let mut fills: Vec<Insertion> = Vec::new();
    let mut is_changed = false;
    for (v, block) in blocks {
        let cells = (block.size + 7) / 8;
        if cells * 8 > left {
            continue;
        }
        left -= cells * 8;
        func.locals += cells;
        func.multi_cell_slots.push((-func.locals, cells));
        func.insts[v as usize] = Inst::LocalAddr(-func.locals);
        for free in block.frees {
            func.blank(free as usize);
        }
        if block.is_zeroed {
            let (dst, size, align) = (v, block.size, 8);
            fills.push(Insertion {
                at: At::After(v),
                inst: Inst::Mzero { dst, size, align },
                is_f32: false,
                copy_of: None,
            });
        }
        is_changed = true;
    }
    if !fills.is_empty() {
        tape::insert(func, &fills);
    }
    is_changed
}

/// The library function that `inst` calls and the arguments, if the block that
/// holds the call does not end with its cleanup.
fn plain_call<'f>(
    func: &'f FunctionSsa,
    library: &LibraryCalls,
    inst: &'f Inst,
) -> Option<(LibraryFn, &'f [ValueId])> {
    library.get(func, inst).filter(|_| !cleans_up(inst))
}

/// The calls that allocate a block of a small constant size.
fn small_blocks(func: &FunctionSsa, library: &LibraryCalls) -> BTreeMap<ValueId, Block> {
    let imm = |v: ValueId| match func.insts[v as usize] {
        Inst::Imm(k) => Some(k),
        _ => None,
    };
    let insts = func.blocks.iter().flat_map(|b| b.inst_range.clone());
    let sized = insts.filter_map(|v| {
        let (callee, args) = plain_call(func, library, &func.insts[v as usize])?;
        let size = match (callee, args) {
            (LibraryFn::Malloc, &[size]) => imm(size)?,
            (LibraryFn::Calloc, &[n, size]) => imm(n)?.checked_mul(imm(size)?)?,
            _ => return None,
        };
        let block = Block {
            size,
            is_zeroed: callee == LibraryFn::Calloc,
            frees: Vec::new(),
        };
        (1..=MAX_BLOCK).contains(&size).then_some((v, block))
    });
    sized.collect()
}

/// By value, the call whose block it may point into, or [`NO_VALUE`].
fn pointers(func: &FunctionSsa, blocks: &BTreeMap<ValueId, Block>) -> Vec<ValueId> {
    let mut into: Vec<ValueId> = alloc::vec![NO_VALUE; func.insts.len()];
    for &v in blocks.keys() {
        into[v as usize] = v;
    }
    loop {
        let mut is_settled = true;
        for v in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
            if into[v as usize] != NO_VALUE {
                continue;
            }
            let from = |v: &ValueId| Some(into[*v as usize]).filter(|&c| c != NO_VALUE);
            let block = match &func.insts[v as usize] {
                Inst::NonZero(p) | Inst::Copy { value: p, .. } => from(p),
                Inst::BinopI {
                    op: BinOp::Add | BinOp::Sub,
                    lhs,
                    ..
                } => from(lhs),
                Inst::Binop { op, lhs, rhs } if *op == BinOp::Add => from(lhs).or(from(rhs)),
                Inst::Binop { op, lhs, .. } if *op == BinOp::Sub => from(lhs),
                Inst::Phi { incoming, .. } => incoming.iter().find_map(|(_, p)| from(p)),
                _ => None,
            };
            if let Some(block) = block {
                into[v as usize] = block;
                is_settled = false;
            }
        }
        if is_settled {
            return into;
        }
    }
}

/// The blocks whose address has a use that a frame object cannot serve. Adds
/// the calls that free the others.
fn needed_as_heap(
    func: &FunctionSsa,
    library: &LibraryCalls,
    into: &[ValueId],
    blocks: &mut BTreeMap<ValueId, Block>,
) -> BTreeSet<ValueId> {
    let block_of = |v: ValueId| into.get(v as usize).copied().filter(|&c| c != NO_VALUE);
    let start_of = |mut v: ValueId| {
        while let Inst::NonZero(p) | Inst::Copy { value: p, .. } = func.insts[v as usize] {
            v = p;
        }
        v
    };
    let reads = operands_read(func, &compute_use_counts(func));
    let mut needed: BTreeSet<ValueId> = BTreeSet::new();
    let insts = func.blocks.iter().flat_map(|b| b.inst_range.clone());
    for v in insts.filter(|&v| reads[v as usize]) {
        let inst = &func.insts[v as usize];
        // The operands that may be the address of a block.
        let served: [ValueId; 2] = match *inst {
            Inst::Phi { ref incoming, .. } => {
                if let Some(c) = block_of(v)
                    && incoming.iter().any(|&(_, p)| block_of(p) != Some(c))
                {
                    needed.insert(c);
                    needed.extend(incoming.iter().filter_map(|&(_, p)| block_of(p)));
                }
                continue;
            }
            Inst::NonZero(p) | Inst::Copy { value: p, .. } => [p, NO_VALUE],
            Inst::BinopI { op, lhs, rhs_imm } => match op {
                BinOp::Add | BinOp::Sub => [lhs, NO_VALUE],
                BinOp::Eq | BinOp::Ne if rhs_imm == 0 => [lhs, NO_VALUE],
                _ => [NO_VALUE; 2],
            },
            Inst::Binop { op, lhs, rhs } => match op {
                BinOp::Add if block_of(lhs).is_none() => [rhs, NO_VALUE],
                BinOp::Add | BinOp::Sub => [lhs, NO_VALUE],
                _ => [NO_VALUE; 2],
            },
            Inst::Load {
                addr,
                kind,
                volatile: false,
                ..
            } if kind.bytes() <= 8 => [addr, NO_VALUE],
            Inst::Store {
                addr,
                value,
                kind,
                volatile: false,
                ..
            } if kind.object_bytes() <= 8 && block_of(value).is_none() => [addr, NO_VALUE],
            Inst::LoadIndexed {
                base, index, kind, ..
            } if kind.bytes() <= 8 && block_of(index).is_none() => [base, NO_VALUE],
            Inst::StoreIndexed {
                base,
                index,
                value,
                kind,
                ..
            } if kind.object_bytes() <= 8
                && block_of(index).is_none()
                && block_of(value).is_none() =>
            {
                [base, NO_VALUE]
            }
            Inst::Mcpy {
                dst, src, align, ..
            } if align <= 8 => [dst, src],
            Inst::Mzero { dst, align, .. } if align <= 8 => [dst, NO_VALUE],
            _ => match plain_call(func, library, inst) {
                Some((LibraryFn::Free, &[p])) => match blocks.get_mut(&start_of(p)) {
                    Some(block) => {
                        block.frees.push(v);
                        [p, NO_VALUE]
                    }
                    None => [NO_VALUE; 2],
                },
                _ => [NO_VALUE; 2],
            },
        };
        for_each_operand(inst, |p| {
            if !served.contains(&p) {
                needed.extend(block_of(p));
            }
        });
    }
    for block in &func.blocks {
        let is_test = matches!(
            block.terminator,
            Terminator::Bz { .. } | Terminator::Bnz { .. }
        );
        if !is_test {
            (block.terminator).for_each_operand(|p| needed.extend(block_of(p)));
        }
    }
    needed
}

#[cfg(test)]
mod tests;
