//! Block permutation and block-id remapping.
//!
//! [`permute_blocks`] reorders `func.blocks` and rewrites every
//! block-id reference to the new numbering. Instructions never move
//! between blocks: each block keeps its `inst_range` slice of the
//! flat `insts` array, so value ids, liveness, and the allocator's
//! input are unaffected. The complete block-id reference surface is
//! the terminators' targets (`Jmp`, `Bz`, `Bnz`),
//! `Phi::incoming` predecessor ids, `Inst::BlockAddr`,
//! `FunctionSsa::computed_goto_targets`,
//! `FunctionSsa::label_data_relocs`, and the
//! `FunctionSsa::jump_tables` target lists (`Terminator::JumpTable`
//! itself carries only the table index).

use alloc::vec::Vec;

use crate::badc_codegen::ir::{BlockId, FunctionSsa, Inst, Terminator};

/// Reorder `func.blocks` so old block `order[i]` becomes block `i`,
/// remapping every block-id reference. `order` must be a permutation
/// of `0..func.blocks.len()`.
pub(crate) fn permute_blocks(func: &mut FunctionSsa, order: &[BlockId]) {
    let n = func.blocks.len();
    assert_eq!(order.len(), n, "order must cover every block");
    let mut new_id: Vec<BlockId> = alloc::vec![BlockId::MAX; n];
    for (new_idx, &old) in order.iter().enumerate() {
        assert!(
            (old as usize) < n && new_id[old as usize] == BlockId::MAX,
            "order must be a permutation of the block ids"
        );
        new_id[old as usize] = new_idx as BlockId;
    }
    func.blocks = order
        .iter()
        .map(|&old| func.blocks[old as usize].clone())
        .collect();
    remap_block_ids(func, &new_id);
}

/// Map one recorded reference. Every reference must name a block the
/// map keeps: a pass that deletes blocks scrubs the references to them
/// first, or the stale id lands back in the function and faults a
/// later remap.
fn mapped(new_id: &[BlockId], old: BlockId, surface: &str) -> BlockId {
    debug_assert!(
        (old as usize) < new_id.len() && new_id[old as usize] != BlockId::MAX,
        "{surface} names block {old}, which the block-id map does not keep",
    );
    new_id[old as usize]
}

/// Rewrite every block-id reference through `new_id` (indexed by the
/// old id). The caller has already reordered `func.blocks` to match.
pub(crate) fn remap_block_ids(func: &mut FunctionSsa, new_id: &[BlockId]) {
    for block in func.blocks.iter_mut() {
        match &mut block.terminator {
            Terminator::Jmp(t) => *t = mapped(new_id, *t, "terminator"),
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
                *target = mapped(new_id, *target, "terminator");
                *fall_through = mapped(new_id, *fall_through, "terminator");
            }
            Terminator::Invoke { normal, cleanup } => {
                *normal = mapped(new_id, *normal, "terminator");
                *cleanup = mapped(new_id, *cleanup, "terminator");
            }
            Terminator::Return(_)
            | Terminator::TailExt(_)
            | Terminator::Unreachable
            | Terminator::GotoIndirect { .. }
            | Terminator::JumpTable { .. }
            | Terminator::AsmGoto { .. } => {}
        }
    }
    for inst in func.insts.iter_mut() {
        match inst {
            Inst::BlockAddr(b) => *b = mapped(new_id, *b, "BlockAddr"),
            Inst::Phi { incoming, .. } => {
                for (b, _) in incoming.iter_mut() {
                    *b = mapped(new_id, *b, "phi incoming");
                }
            }
            _ => {}
        }
    }
    for table in func.jump_tables.iter_mut() {
        for t in table.iter_mut() {
            *t = mapped(new_id, *t, "jump table target");
        }
    }
    for t in func.computed_goto_targets.iter_mut() {
        *t = mapped(new_id, *t, "computed goto target");
    }
    for r in func.label_data_relocs.iter_mut() {
        r.block = mapped(new_id, r.block, "label data relocation target");
    }
    for t in func.seh_scopes.iter_mut().filter_map(|s| s.target.as_mut()) {
        *t = mapped(new_id, *t, "`__try` handler entry");
    }
    if !func.block_seh.is_empty() {
        let mut scopes = alloc::vec![None; func.blocks.len()];
        for (old, &new) in new_id.iter().enumerate() {
            if let Some(slot) = scopes.get_mut(new as usize) {
                *slot = func.block_seh.get(old).copied().flatten();
            }
        }
        func.block_seh = scopes.into();
    }
    if !func.predicted.is_empty() {
        let mut arms = alloc::vec![None; func.blocks.len()];
        for (old, &new) in new_id.iter().enumerate() {
            if let Some(slot) = arms.get_mut(new as usize) {
                *slot = func.predicted.get(old).copied().flatten();
            }
        }
        func.predicted = arms.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, LoadKind};
    use alloc::vec;

    fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: vec![false; insts.len()].into(),
            insts: insts.into(),
            blocks: blocks.into(),
            ..FunctionSsa::default()
        }
    }

    fn block(range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        }
    }

    #[test]
    fn permutation_remaps_jump_table_targets() {
        let mut f = func_with(
            vec![Inst::Imm(0)],
            vec![
                block(0..1, Terminator::JumpTable { idx: 0, table: 0 }),
                block(1..1, Terminator::Return(None)),
                block(1..1, Terminator::Return(None)),
            ],
        );
        f.jump_tables = vec![vec![1, 2, 1]].into();
        permute_blocks(&mut f, &[0, 2, 1]);
        assert_eq!(f.jump_tables[0], vec![2, 1, 2]);
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::JumpTable { table: 0, .. }
        ));
    }

    #[test]
    fn permutation_remaps_terminators_phis_block_addrs_and_goto_targets() {
        // b0 -> b1 -> b2(ret); b1 holds a phi from b0 and a BlockAddr(2).
        let mut f = func_with(
            vec![
                Inst::Imm(1),
                Inst::Phi {
                    incoming: vec![(0, 0)],
                    kind: LoadKind::I64,
                },
                Inst::BlockAddr(2),
            ],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(
                    1..3,
                    Terminator::Bz {
                        cond: 1,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(3..3, Terminator::Return(None)),
            ],
        );
        f.computed_goto_targets = vec![2].into();
        // New order: [0, 2, 1] -- old b2 becomes b1, old b1 becomes b2.
        permute_blocks(&mut f, &[0, 2, 1]);
        assert!(matches!(f.blocks[0].terminator, Terminator::Jmp(2)));
        assert!(matches!(f.blocks[1].terminator, Terminator::Return(_)));
        assert!(matches!(
            f.blocks[2].terminator,
            Terminator::Bz {
                target: 1,
                fall_through: 2,
                ..
            }
        ));
        let Inst::Phi { incoming, .. } = &f.insts[1] else {
            panic!("expected phi");
        };
        assert_eq!(incoming[0].0, 0);
        assert!(matches!(f.insts[2], Inst::BlockAddr(1)));
        assert_eq!(*f.computed_goto_targets, vec![1]);
        // Instructions did not move: block ranges follow their blocks.
        assert_eq!(f.blocks[2].inst_range, 1..3);
    }

    #[test]
    #[should_panic(expected = "permutation")]
    fn duplicate_entry_in_order_panics() {
        let mut f = func_with(
            vec![Inst::Imm(0)],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..1, Terminator::Return(None)),
            ],
        );
        permute_blocks(&mut f, &[0, 0]);
    }

    #[test]
    #[should_panic(expected = "cover every block")]
    fn short_order_panics() {
        let mut f = func_with(
            vec![Inst::Imm(0)],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..1, Terminator::Return(None)),
            ],
        );
        permute_blocks(&mut f, &[0]);
    }
}
