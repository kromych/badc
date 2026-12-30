//! What a loop needs ahead of its copies: one block that leads back to its header, and
//! values that the code behind the ways out of its body can read.
//!
//! A `continue` leads back from the middle of the body (C17 6.8.6.2). A check of a
//! subscript or of a divisor leads out of it, to a panic: from there no way leads to a
//! return, which makes the copies of the loop worth the same as without the check.

use super::super::inline::live_inst_mask;
use super::super::layout::NaturalLoop;
use super::*;
use crate::badc_codegen::ir::StoreKind;
use crate::badc_codegen::ssa::reg_alloc::{ResultKind, result_kind};
use crate::badc_codegen::ssa::tape::{self, At, Insertion};

/// The blocks behind the ways out of the body of a loop, at most.
const MAX_BLOCKS: usize = 64;

/// Whether a block of `l` other than its header has a way out.
pub(super) fn has_way_out(func: &FunctionSsa, l: &NaturalLoop) -> bool {
    let graph = SuccGraph::current(func);
    let mut body = l.body.iter().filter(|&&b| b != l.header);
    body.any(|&b| !graph.of(b).iter().all(|&to| l.contains(to)))
}

/// The blocks that the ways out of the body of `l` lead to, the one of its header left
/// out, if no way leads on to a return or back.
pub(super) fn dead_ends(func: &FunctionSsa, l: &NaturalLoop) -> Option<BTreeSet<BlockId>> {
    let graph = SuccGraph::current(func);
    let leaves = |&b: &BlockId| graph.of(b).iter().copied().filter(|&to| !l.contains(to));
    let body = l.body.iter().filter(|&&b| b != l.header);
    let mut work: Vec<BlockId> = body.flat_map(leaves).collect();
    let mut found = BTreeSet::new();
    while let Some(b) = work.pop() {
        let goes_on = matches!(
            func.blocks[b as usize].terminator,
            Terminator::Jmp(_)
                | Terminator::Bz { .. }
                | Terminator::Bnz { .. }
                | Terminator::Invoke { .. }
                | Terminator::Unreachable
        );
        if b == 0 || !goes_on || l.contains(b) || found.len() == MAX_BLOCKS {
            return None;
        }
        if found.insert(b) {
            work.extend(graph.of(b));
        }
    }
    Some(found)
}

/// The values of the blocks `body` that code of the blocks `behind` reads, if all of them
/// are integers.
pub(super) fn read_behind(
    func: &FunctionSsa,
    body: &[BlockId],
    behind: &BTreeSet<BlockId>,
) -> Option<BTreeSet<ValueId>> {
    let mut read = BTreeSet::new();
    let live = live_inst_mask(func);
    for_each_read(func, body, behind, &live, |v, _| {
        read.insert(v);
    });
    let is_int = |&v: &ValueId| matches!(result_kind(&func.insts[v as usize]), ResultKind::Int);
    read.iter().all(is_int).then_some(read)
}

/// Calls `f` for each value of `body` that live code of the blocks `behind` reads, with the
/// block at whose start it is there, or at whose end for a phi of the next one.
fn for_each_read(
    func: &FunctionSsa,
    body: &[BlockId],
    behind: &BTreeSet<BlockId>,
    live: &[bool],
    mut f: impl FnMut(ValueId, (BlockId, bool)),
) {
    let is_inside = |v: ValueId| {
        let holds = |&b: &BlockId| func.blocks[b as usize].inst_range.contains(&v);
        body.iter().any(holds)
    };
    for &b in behind {
        let block = &func.blocks[b as usize];
        for v in block.inst_range.clone() {
            match &func.insts[v as usize] {
                Inst::Phi { incoming, .. } => {
                    // What comes from a block of the loop is copied with that block.
                    let later = incoming.iter().filter(|(from, _)| behind.contains(from));
                    later
                        .filter(|(_, v)| is_inside(*v))
                        .for_each(|&(from, v)| f(v, (from, true)));
                }
                inst if live[v as usize] => inst.for_each_operand(|v| {
                    if is_inside(v) {
                        f(v, (b, false));
                    }
                }),
                _ => {}
            }
        }
        block.terminator.for_each_operand(|v| {
            if is_inside(v) {
                f(v, (b, false));
            }
        });
    }
}

/// Drops the dead values of the blocks `behind` a loop. They may name values of its body,
/// of which each copy has its own.
pub(super) fn drop_dead(func: &mut FunctionSsa, behind: &BTreeSet<BlockId>) {
    if behind.is_empty() {
        return;
    }
    let live = live_inst_mask(func);
    for &b in behind {
        for v in func.blocks[b as usize].inst_range.clone() {
            if !live[v as usize] && func.is_pure(&func.insts[v as usize]) {
                func.blank(v as usize);
            }
        }
    }
}

/// Puts the values `read` of the loop `body` into slots, from which the blocks `behind` load
/// them. Once the body has copies, [`mem2reg`] makes them values again.
pub(super) fn put_in_slots(
    func: &mut FunctionSsa,
    body: &[BlockId],
    behind: &BTreeSet<BlockId>,
    read: &BTreeSet<ValueId>,
) {
    let live = live_inst_mask(func);
    let is_phi =
        |func: &FunctionSsa, v: ValueId| matches!(func.insts[v as usize], Inst::Phi { .. });
    let last_phi = |func: &FunctionSsa, b: BlockId| {
        let range = func.blocks[b as usize].inst_range.clone();
        range.take_while(|&v| is_phi(func, v)).last()
    };
    let slot_of: BTreeMap<ValueId, i64> = (read.iter().zip(1..))
        .map(|(&v, k)| (v, -(func.locals + k)))
        .collect();
    func.locals += read.len() as i64;
    let mut ins: Vec<Insertion> = Vec::new();
    let mut add = |at: At, inst: Inst| {
        ins.push(Insertion {
            at,
            inst,
            is_f32: false,
            copy_of: None,
        });
        ins.len() - 1
    };
    for &b in body {
        for v in func.blocks[b as usize].inst_range.clone() {
            let Some(&off) = slot_of.get(&v) else {
                continue;
            };
            let behind_it = if is_phi(func, v) {
                last_phi(func, b)
            } else {
                None
            };
            let store = Inst::StoreLocal {
                off,
                disp: 0,
                value: v,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            };
            add(At::After(behind_it.unwrap_or(v)), store);
        }
    }
    let mut loads: BTreeMap<(ValueId, (BlockId, bool)), usize> = BTreeMap::new();
    for_each_read(func, body, behind, &live, |v, place| {
        loads.insert((v, place), 0);
    });
    for (&(v, (b, is_end)), load) in &mut loads {
        let block = &func.blocks[b as usize];
        let at = match last_phi(func, b) {
            _ if is_end => tape::at_end(func, b),
            Some(phi) => At::After(phi),
            None if block.inst_range.is_empty() => At::Empty(b),
            None => At::Before(block.inst_range.start),
        };
        let inst = Inst::LoadLocal {
            off: slot_of[&v],
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
        };
        *load = add(at, inst);
    }
    let tape::Rewrite { remap, ids } = tape::insert(func, &ins);
    let loads: BTreeMap<(ValueId, (BlockId, bool)), ValueId> = (loads.into_iter())
        .map(|((v, place), k)| ((remap[v as usize], place), ids[k]))
        .collect();
    for &b in behind {
        let read_at = |v: &mut ValueId, place: (BlockId, bool)| {
            if let Some(&load) = loads.get(&(*v, place)) {
                *v = load;
            }
        };
        for v in func.blocks[b as usize].inst_range.clone() {
            match &mut func.insts[v as usize] {
                Inst::Phi { incoming, .. } => {
                    let later = incoming
                        .iter_mut()
                        .filter(|(from, _)| behind.contains(from));
                    later.for_each(|(from, v)| read_at(v, (*from, true)));
                }
                inst => inst.for_each_operand_mut(|v| read_at(v, (b, false))),
            }
        }
        let end = &mut func.blocks[b as usize].terminator;
        end.for_each_operand_mut(|v| read_at(v, (b, false)));
    }
}

/// Gives each loop with several ways back to its header one block that they all go through,
/// if the loop can have copies and counts to a trip that unrolls.
pub(super) fn join_ways_back(func: &mut FunctionSsa) {
    let Some(Loops { preds, all }) = Loops::of(func) else {
        return;
    };
    let several = |l: &NaturalLoop| {
        let back = preds[l.header as usize].iter().copied();
        let mut back: Vec<BlockId> = back.filter(|&b| l.contains(b)).collect();
        back.sort_unstable();
        back.dedup();
        if back.len() < 2 || !nest::can_copy(func, l) {
            return None;
        }
        let trips = Counter::of_ways(func, l.header, &l.body, &preds)?.trips(func)?;
        (trips <= MAX_TRIP).then_some((l.header, back))
    };
    let found: Vec<(BlockId, Vec<BlockId>)> = all.iter().filter_map(several).collect();
    for (header, back) in &found {
        join(func, *header, back);
    }
}

fn join(func: &mut FunctionSsa, header: BlockId, back: &[BlockId]) {
    let (new, end) = (func.blocks.len() as BlockId, func.insts.len() as ValueId);
    let block = Block {
        start_pc: 0,
        term_src: func.blocks[back[0] as usize].term_src,
        inst_range: end..end,
        terminator: Terminator::Jmp(header),
    };
    func.push_block_in_scope_of(block, header);
    for &b in back {
        match &mut func.blocks[b as usize].terminator {
            Terminator::Jmp(to) => *to = new,
            Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            } => {
                for to in [target, fall_through] {
                    if *to == header {
                        *to = new;
                    }
                }
            }
            _ => unreachable!("a block that can have copies ends in a branch"),
        }
    }
    let phis: Vec<ValueId> = (func.blocks[header as usize].inst_range.clone())
        .filter(|&v| matches!(func.insts[v as usize], Inst::Phi { .. }))
        .collect();
    let mut ins: Vec<Insertion> = Vec::new();
    // The value that comes back to each phi: one of the insertions, or one that all ways bring.
    let mut brought: Vec<Result<usize, ValueId>> = Vec::new();
    for &v in &phis {
        let Inst::Phi { incoming, kind } = &func.insts[v as usize] else {
            continue;
        };
        let ways = incoming.iter().filter(|(from, _)| back.contains(from));
        let ways: Vec<(BlockId, ValueId)> = ways.copied().collect();
        brought.push(match ways[..] {
            [(_, first), ..] if ways.iter().all(|w| w.1 == first) => Err(first),
            _ => {
                ins.push(Insertion {
                    at: At::Empty(new),
                    inst: Inst::Phi {
                        incoming: ways,
                        kind: *kind,
                    },
                    is_f32: func.f32_values.get(v as usize) == Some(&true),
                    copy_of: None,
                });
                Ok(ins.len() - 1)
            }
        });
    }
    let tape::Rewrite { remap, ids } = tape::insert(func, &ins);
    for (v, value) in phis.into_iter().zip(brought) {
        let value = value.map_or_else(|v| remap[v as usize], |k| ids[k]);
        if let Inst::Phi { incoming, .. } = &mut func.insts[remap[v as usize] as usize] {
            incoming.retain(|(from, _)| !back.contains(from));
            incoming.push((new, value));
        }
    }
}
