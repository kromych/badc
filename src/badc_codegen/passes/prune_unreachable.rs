//! Delete blocks unreachable from the entry after branch folding.
//!
//! `constfold_branch` rewrites a constant-condition `Bz`/`Bnz` to an
//! unconditional `Jmp`, which orphans the not-taken successor. Left in
//! `func.blocks`, that block's instructions are still lowered --
//! including calls and address-of references to external symbols -- so
//! a dead `if (0) ext();` at -O emitted a relocation against `ext` and
//! left it undefined at link. This pass deletes blocks unreachable from
//! block 0, drops their external-reference table entries and the phi
//! predecessors that named them, and renumbers the survivors.
//!
//! Runs after `constfold_branch`. A jump table's target blocks are
//! reachable through the indirect dispatch, not a terminator edge, so
//! reachability seeds them from `func.jump_tables`; `remap_block_ids`
//! renumbers those target lists after compaction. An address-taken
//! label (`Inst::BlockAddr`, recorded in `func.computed_goto_targets`)
//! is likewise entered indirectly, and its address may escape the
//! function, so it is a reachability root once a reachable block takes
//! its address or static data holds it.

use alloc::vec::Vec;

use super::remap_blocks::remap_block_ids;
use crate::badc_codegen::ir::{BlockId, FunctionSsa, Inst, Terminator};

fn push_successors(t: &Terminator, out: &mut Vec<BlockId>) {
    match *t {
        Terminator::Jmp(b) => out.push(b),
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
            out.push(target);
            out.push(fall_through);
        }
        Terminator::Invoke { normal, cleanup } => out.extend([normal, cleanup]),
        Terminator::Return(_)
        | Terminator::TailExt(_)
        | Terminator::Unreachable
        | Terminator::GotoIndirect { .. }
        | Terminator::JumpTable { .. }
        | Terminator::AsmGoto { .. } => {}
    }
}

/// Delete blocks unreachable from the entry. Returns whether any block
/// was removed, so a driver can iterate with the branch fold.
pub(crate) fn run_one(func: &mut FunctionSsa) -> bool {
    let n = func.blocks.len();
    if n == 0 {
        return false;
    }
    // Reachability from block 0 through terminator successors, plus a
    // jump table's target blocks (reached via its indirect dispatch,
    // recorded in `func.jump_tables` rather than the terminator).
    // An address-taken label is a root of its own once its address
    // exists: a reachable block takes it (`Inst::BlockAddr`) or static
    // data holds it. No terminator edge names it, and the address may
    // outlive -- or escape -- the `goto *` that used it. A label whose
    // address only dead code takes is dead with that code.
    let mut reachable = alloc::vec![false; n];
    let mut stack = alloc::vec![0 as BlockId];
    reachable[0] = true;
    // A `__try` region's handler is entered by the exception dispatcher.
    let mut succ: Vec<BlockId> = (func.label_data_relocs.iter().map(|r| r.block))
        .chain(func.seh_scopes.iter().filter_map(|s| s.target))
        .collect();
    loop {
        for &s in &succ {
            if !reachable[s as usize] {
                reachable[s as usize] = true;
                stack.push(s);
            }
        }
        let Some(b) = stack.pop() else {
            break;
        };
        let blk = &func.blocks[b as usize];
        succ.clear();
        push_successors(&blk.terminator, &mut succ);
        if let Terminator::JumpTable { table, .. } | Terminator::AsmGoto { table } = blk.terminator
        {
            succ.extend_from_slice(&func.jump_tables[table as usize]);
        }
        succ.extend(
            blk.inst_range
                .clone()
                .filter_map(|v| match func.insts[v as usize] {
                    Inst::BlockAddr(t) => Some(t),
                    _ => None,
                }),
        );
    }
    if reachable.iter().all(|&r| r) {
        return false;
    }

    // Values defined in doomed blocks: drop their external-reference
    // table entries so no relocation or undefined symbol survives.
    let mut dead_value = alloc::vec![false; func.insts.len()];
    for (b, blk) in func.blocks.iter().enumerate() {
        if !reachable[b] {
            for v in blk.inst_range.clone() {
                dead_value[v as usize] = true;
            }
        }
    }
    let keep = |refs: &[(u32, u32)]| -> Vec<(u32, u32)> {
        refs.iter()
            .copied()
            .filter(|&(v, _)| !dead_value[v as usize])
            .collect()
    };
    func.extern_call_refs = keep(&func.extern_call_refs).into();
    func.extern_imm_code_refs = keep(&func.extern_imm_code_refs).into();
    func.extern_imm_data_refs = keep(&func.extern_imm_data_refs).into();
    func.extern_tls_refs = keep(&func.extern_tls_refs).into();

    // The doomed blocks' instructions stay behind in the flat `insts`
    // array. Rewrite them to inert immediates: an operand list left in
    // one counts as a use in any scan of the whole tape -- the use
    // counts driving the emitters' dead-code skip -- and would carry a
    // value whose every reachable reader is gone into emission, while
    // the static DCE, which reads the blocks, has dropped its referent.
    // This also removes stale block ids (phis, `BlockAddr`) from the
    // remap surface.
    for (v, dead) in dead_value.iter().enumerate() {
        if *dead {
            func.blank(v);
        }
    }

    // Drop every phi incoming that names a doomed predecessor -- an
    // edge from an unreachable block is never taken.
    for inst in func.insts.iter_mut() {
        if let Inst::Phi { incoming, .. } = inst {
            incoming.retain(|&(pred, _)| (pred as usize) < n && reachable[pred as usize]);
        }
    }

    // A `jump_tables` row is live only while a surviving dispatch
    // terminator names it: its block may be unreachable, or the block may
    // survive with a constant-index fold having rewritten the dispatch to
    // a plain `Jmp`. Either way the stale row lists targets that may be
    // doomed, and a removed-block id left in it would make the block-id
    // remap here (and later passes') index out of range -- the hazard the
    // phi cleanup above avoids. A live dispatch keeps its row: its targets
    // were seeded reachable above, so none is doomed.
    let mut live_table = alloc::vec![false; func.jump_tables.len()];
    for (b, blk) in func.blocks.iter().enumerate() {
        if let (true, Terminator::JumpTable { table, .. } | Terminator::AsmGoto { table }) =
            (reachable[b], blk.terminator)
        {
            live_table[table as usize] = true;
        }
    }
    for (t, row) in func.jump_tables.iter_mut().enumerate() {
        if !live_table[t] {
            row.clear();
        }
    }
    // A `goto *` can reach only a label whose address exists.
    func.computed_goto_targets
        .retain(|&t| reachable[t as usize]);

    // Compact the survivors (original order preserved) and renumber.
    let mut order = Vec::new();
    let mut new_id = alloc::vec![BlockId::MAX; n];
    for (old, &live) in reachable.iter().enumerate() {
        if live {
            new_id[old] = order.len() as BlockId;
            order.push(old as BlockId);
        }
    }
    func.blocks = order
        .iter()
        .map(|&o| func.blocks[o as usize].clone())
        .collect();
    remap_block_ids(func, &new_id);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::Block;
    use crate::badc_codegen::ir::CallOperands;
    use alloc::vec;

    fn fresh(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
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
    fn drops_block_orphaned_by_a_folded_branch() {
        // b0 -> b1 (folded Jmp); b2 (Call ext) is now unreachable and
        // carries the only extern_call_ref.
        let mut f = fresh(
            vec![
                Inst::Imm(0), // v0 (b0)
                Inst::Imm(0), // v1 (b1)
                Inst::Call {
                    target_pc: 2,
                    call: CallOperands {
                        args: Vec::new(),
                        fixed_args: 0,
                        callee_variadic: false,
                        fp_return: false,
                        fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                        low_word_args: 0,
                        arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                        callee_conv: crate::badc_codegen::target::CallConv::Target,
                        arg_aggs: Default::default(),
                        ret_agg: None,
                        ret_slot_local: 0,
                        parts: Vec::new(),
                        pack: false,
                        extra_arg_widths: Default::default(),
                        ret_type_tag: None,
                        must_tail: false,
                        on_panic: Default::default(),
                        cells_around: 0,
                    }
                    .into(),
                }, // v2 (b2, dead)
            ],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..2, Terminator::Return(Some(1))),
                block(2..3, Terminator::Jmp(1)),
            ],
        );
        f.extern_call_refs = vec![(2, 7)].into();
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 2, "the unreachable block is removed");
        assert!(
            f.extern_call_refs.is_empty(),
            "the dead call's extern ref is dropped"
        );
        assert!(
            matches!(f.insts[2], Inst::Imm(0)),
            "the orphaned call is rewritten inert; its operands must not \
             count as uses in a scan of the flat array"
        );
        assert!(matches!(f.blocks[0].terminator, Terminator::Jmp(1)));
        assert!(matches!(f.blocks[1].terminator, Terminator::Return(_)));
    }

    #[test]
    fn keeps_a_fully_reachable_function_unchanged() {
        let mut f = fresh(
            vec![Inst::Imm(0), Inst::Imm(0)],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..2, Terminator::Return(Some(1))),
            ],
        );
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 2);
    }

    #[test]
    fn prunes_a_phi_incoming_from_a_removed_predecessor() {
        // b0 -> b1; b2 (dead) also branches to b1, and b1's phi lists
        // both b0 and b2 as predecessors.
        let mut f = fresh(
            vec![
                Inst::Imm(0), // v0 (b0)
                Inst::Phi {
                    incoming: vec![(0, 0), (2, 0)],
                    kind: crate::badc_codegen::ir::LoadKind::I64,
                }, // v1 (b1)
                Inst::Imm(0), // v2 (b2, dead)
            ],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..2, Terminator::Return(Some(1))),
                block(2..3, Terminator::Jmp(1)),
            ],
        );
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 2);
        let Inst::Phi { incoming, .. } = &f.insts[1] else {
            panic!("expected phi");
        };
        assert_eq!(incoming.len(), 1, "the b2 incoming is dropped");
        assert_eq!(incoming[0].0, 0, "b0 survives as block 0");
    }

    #[test]
    fn clears_the_row_of_a_pruned_asm_goto_dispatch() {
        // A folded branch (b0 -> b1) orphans an asm-goto dispatch (b2)
        // whose row names two now-doomed targets (b3, b4). Pruning must
        // clear the row -- leaving the doomed ids in it would make a later
        // block-id remap index out of range (the bug an inlined asm-goto in
        // a constant-dead branch exposes).
        let mut f = fresh(
            vec![
                Inst::Imm(0), // v0 (b0)
                Inst::Imm(0), // v1 (b1)
                Inst::Imm(0), // v2 (b2, dead dispatch)
                Inst::Imm(3), // v3 (b3, dead)
                Inst::Imm(4), // v4 (b4, dead)
            ],
            vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..2, Terminator::Return(Some(1))),
                block(2..3, Terminator::AsmGoto { table: 0 }),
                block(3..4, Terminator::Return(Some(3))),
                block(4..5, Terminator::Return(Some(4))),
            ],
        );
        f.jump_tables = vec![vec![3, 4]].into();
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 2, "the dead dispatch and its targets go");
        assert!(
            f.jump_tables[0].is_empty(),
            "the pruned dispatch's row is cleared, not left with stale ids"
        );
        // Idempotent: a second prune must not index a stale row entry.
        run_one(&mut f);
    }

    #[test]
    fn prunes_orphan_in_a_jump_table_function_keeping_table_targets() {
        // b0 dispatches to [b1, b3]; b2 is orphaned (a folded-away
        // canary body carrying the only extern ref) and must be pruned
        // while the jump-table targets survive and are remapped.
        let mut f = fresh(
            vec![
                Inst::Imm(0), // v0 (b0)
                Inst::Imm(0), // v1 (b1)
                Inst::Call {
                    target_pc: 9,
                    call: CallOperands {
                        args: Vec::new(),
                        fixed_args: 0,
                        callee_variadic: false,
                        fp_return: false,
                        fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                        low_word_args: 0,
                        arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                        callee_conv: crate::badc_codegen::target::CallConv::Target,
                        arg_aggs: Default::default(),
                        ret_agg: None,
                        ret_slot_local: 0,
                        parts: Vec::new(),
                        pack: false,
                        extra_arg_widths: Default::default(),
                        ret_type_tag: None,
                        must_tail: false,
                        on_panic: Default::default(),
                        cells_around: 0,
                    }
                    .into(),
                }, // v2 (b2, dead)
                Inst::Imm(0), // v3 (b3)
            ],
            vec![
                block(0..1, Terminator::JumpTable { idx: 0, table: 0 }),
                block(1..2, Terminator::Return(Some(1))),
                block(2..3, Terminator::Unreachable),
                block(3..4, Terminator::Return(Some(3))),
            ],
        );
        f.jump_tables = vec![vec![1, 3]].into();
        f.extern_call_refs = vec![(2, 7)].into();
        run_one(&mut f);
        assert_eq!(f.blocks.len(), 3, "the orphaned block is removed");
        assert!(
            f.extern_call_refs.is_empty(),
            "the dead call's extern ref is dropped"
        );
        // b3 was renumbered to 2; the table now names [b1, b2].
        assert_eq!(f.jump_tables[0], vec![1, 2]);
    }

    #[test]
    fn an_address_taken_label_lives_while_a_reachable_block_takes_its_address() {
        // b0 takes b2's address and returns; b1 is orphaned by a folded
        // branch and takes its own address, as `({ l: &&l; })` in a dead
        // branch does. b2 stays as an indirect-branch root, b1 goes with
        // the only code that names it, and neither its values nor its
        // target entry survive.
        let mut f = fresh(
            vec![
                Inst::BlockAddr(2), // v0 (b0)
                Inst::BlockAddr(1), // v1 (b1, dead)
                Inst::Imm(5),       // v2 (b1, dead)
                Inst::Imm(0),       // v3 (b2)
            ],
            vec![
                block(0..1, Terminator::Return(Some(0))),
                block(1..3, Terminator::Jmp(2)),
                block(3..4, Terminator::Return(Some(3))),
            ],
        );
        f.computed_goto_targets = vec![1, 2].into();
        assert!(run_one(&mut f));
        assert_eq!(f.blocks.len(), 2, "b1 is removed, b2 kept");
        assert_eq!(*f.computed_goto_targets, vec![1], "b2, renumbered");
        assert!(matches!(f.insts[0], Inst::BlockAddr(1)));
        assert!(matches!(f.insts[2], Inst::Imm(0)), "b1's value is inert");
    }
}
