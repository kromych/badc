//! Critical-edge splitting.
//!
//! The per-arch emit places phi-moves for a successor's phis at the
//! end of the predecessor, before its terminator. A predecessor with
//! more than one successor therefore runs those moves on every one of
//! its edges, clobbering whatever register the phi's destination holds
//! on the paths the phi does not reach.
//!
//! The condition the emit needs is exactly: a block with more than one
//! successor must have no successor carrying a phi that names it. That
//! is the classic critical edge -- a phi block has two or more
//! predecessors -- stated as the property the emit reads, so a phi
//! reached over a single edge is covered too.
//!
//! The fix: for every such edge, insert a synthetic empty block that
//! lives only on that edge. It holds the phi-moves and an
//! unconditional jump to the original successor. The pred's
//! conditional branch now targets the synthetic block, so the moves
//! execute only when the edge is taken.
//!
//! Pass runs after `ssa_mem2reg` / `inline` / `rotate` /
//! `constfold_branch`, all of which can change the CFG. Each
//! split inserts one `Terminator::Jmp` block; the inst range stays
//! empty so the emit's per-block walk sees no body instructions and
//! falls straight to `emit_phi_predecessor_moves` + the terminator.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::badc_codegen::ir::{Block, BlockId, FunctionSsa, Inst, Terminator};

pub(crate) fn run(funcs: &mut [FunctionSsa]) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        split(func);
    });
}

/// The edges out of a block with more than one successor whose phi moves
/// would run on every edge: the ones `split` removes. An indirect branch's
/// are the emit's to refuse.
pub(crate) fn unsplit_edges(func: &FunctionSsa) -> impl Iterator<Item = (BlockId, BlockId)> + '_ {
    func.blocks
        .iter()
        .enumerate()
        .flat_map(move |(idx, block)| {
            let mut succs = match block.terminator {
                Terminator::GotoIndirect { .. } => Vec::new(),
                ref term => successors(term, &func.jump_tables),
            };
            if succs.len() < 2 {
                succs.clear();
            }
            succs.dedup();
            let pred = idx as BlockId;
            succs
                .into_iter()
                .filter(move |&succ| edge_carries_phi_moves(func, pred, succ))
                .map(move |succ| (pred, succ))
        })
}

/// True when `succ` opens with a phi that names `pred`, i.e. the edge
/// `pred -> succ` carries predecessor-exit moves. Phis lead a block, so
/// the scan stops at the first non-phi.
fn edge_carries_phi_moves(func: &FunctionSsa, pred: BlockId, succ: BlockId) -> bool {
    for id in func.blocks[succ as usize].inst_range.clone() {
        let Inst::Phi { incoming, .. } = &func.insts[id as usize] else {
            break;
        };
        if incoming.iter().any(|(b, _)| *b == pred) {
            return true;
        }
    }
    false
}

/// A label whose phi names the function's one indirect branch hands its
/// address (`BlockAddr`, target list, static-data slots) to a new empty
/// block that jumps to it, and the phi's moves run there.
fn split_label_addresses(func: &mut FunctionSsa) {
    let sites: Vec<BlockId> = func.indirect_branches().collect();
    let [site] = sites[..] else {
        return;
    };
    let labels: Vec<BlockId> = func
        .computed_goto_targets
        .iter()
        .copied()
        .filter(|&l| edge_carries_phi_moves(func, site, l))
        .collect();
    if labels.is_empty() {
        return;
    }
    let insts_end = func.insts.len() as u32;
    let mut address: Vec<BlockId> = (0..func.blocks.len() as BlockId).collect();
    for l in labels {
        let e = func.blocks.len() as BlockId;
        func.push_block_in_scope_of(
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: insts_end..insts_end,
                terminator: Terminator::Jmp(l),
            },
            l,
        );
        for id in func.blocks[l as usize].inst_range.clone() {
            let Inst::Phi { incoming, .. } = &mut func.insts[id as usize] else {
                break;
            };
            for (b, _) in incoming.iter_mut() {
                if *b == site {
                    *b = e;
                }
            }
        }
        address[l as usize] = e;
    }
    for t in func.computed_goto_targets.iter_mut() {
        *t = address[*t as usize];
    }
    for r in func.label_data_relocs.iter_mut() {
        r.block = address[r.block as usize];
    }
    for inst in func.insts.iter_mut() {
        if let Inst::BlockAddr(b) = inst {
            *b = address[*b as usize];
        }
    }
}

/// Split `func`'s edges that carry phi moves out of a block with more than
/// one successor; the `(predecessor, new block)` pairs.
pub(crate) fn split(func: &mut FunctionSsa) -> Vec<(BlockId, BlockId)> {
    func.edges_split = true;
    if func.blocks.is_empty() {
        return Vec::new();
    }
    split_label_addresses(func);
    let n_original = func.blocks.len();
    // The `(successor, predecessor)` pairs a phi names, the edges with
    // moves, gathered once: a wide merge is not searched for each edge.
    let mut named: BTreeSet<(BlockId, BlockId)> = BTreeSet::new();
    for (b, block) in func.blocks.iter().enumerate() {
        for id in block.inst_range.clone() {
            let Inst::Phi { incoming, .. } = &func.insts[id as usize] else {
                break;
            };
            #[cfg(test)]
            crate::badc_codegen::ssa::thread_state::count(|w| {
                w.split_phi_entries += incoming.len() as u64
            });
            named.extend(incoming.iter().map(|&(p, _)| (b as BlockId, p)));
        }
    }
    // Splits to apply, deferred so we don't mutate the block list
    // while we walk it. Each entry is `(pred, original_succ)`; a
    // predecessor's are adjacent.
    let mut splits: Vec<(BlockId, BlockId)> = Vec::new();
    for (idx, block) in func.blocks.iter().enumerate().take(n_original) {
        // An indirect branch lands on the labels' own addresses.
        if matches!(block.terminator, Terminator::GotoIndirect { .. }) {
            continue;
        }
        let mut succs = successors(&block.terminator, &func.jump_tables);
        if succs.len() < 2 {
            continue;
        }
        // One split per (pred, succ) pair: a `Bz target=S fall_through=S`
        // names the same successor twice. An edge no phi names has no moves.
        succs.dedup();
        let moved = |&succ: &BlockId| {
            (succ as usize) < n_original && named.contains(&(succ, idx as BlockId))
        };
        splits.extend(
            succs
                .into_iter()
                .filter(moved)
                .map(|succ| (idx as BlockId, succ)),
        );
    }
    if splits.is_empty() {
        return Vec::new();
    }
    // Each split appends one block whose inst_range is empty (a
    // zero-length window past `insts.len()`). The per-arch emit
    // skips the body loop trivially and falls through to the
    // phi-move + terminator pass.
    let insts_end = func.insts.len() as u32;
    // `(original_succ, pred)` to the block now on that edge.
    let mut on_edge: BTreeMap<(BlockId, BlockId), BlockId> = BTreeMap::new();
    for of_pred in splits.chunk_by(|a, b| a.0 == b.0) {
        let pred = of_pred[0].0;
        for &(_, original_succ) in of_pred {
            let new_id = func.blocks.len() as BlockId;
            func.push_block_in_scope_of(
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: insts_end..insts_end,
                    terminator: Terminator::Jmp(original_succ),
                },
                pred,
            );
            on_edge.insert((original_succ, pred), new_id);
        }
        // Every reference of the predecessor's terminator to a split
        // successor, both arms or each table entry naming it, becomes the
        // one block that runs the phi-moves and jumps on.
        let to = |b: BlockId| on_edge.get(&(b, pred)).copied().unwrap_or(b);
        let term = func.blocks[pred as usize].terminator;
        func.blocks[pred as usize].terminator = match term {
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => Terminator::Bz {
                cond,
                target: to(target),
                fall_through: to(fall_through),
            },
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => Terminator::Bnz {
                cond,
                target: to(target),
                fall_through: to(fall_through),
            },
            Terminator::JumpTable { table, .. } | Terminator::AsmGoto { table } => {
                for t in func.jump_tables[table as usize].iter_mut() {
                    *t = to(*t);
                }
                term
            }
            Terminator::Invoke { normal, cleanup } => Terminator::Invoke {
                normal: to(normal),
                cleanup: to(cleanup),
            },
            other => other,
        };
    }
    // A phi entry naming a split predecessor names the block on that edge.
    let merges: BTreeSet<BlockId> = on_edge.keys().map(|&(succ, _)| succ).collect();
    for succ in merges {
        for id in func.blocks[succ as usize].inst_range.clone() {
            let Inst::Phi { incoming, .. } = &mut func.insts[id as usize] else {
                continue;
            };
            #[cfg(test)]
            crate::badc_codegen::ssa::thread_state::count(|w| {
                w.split_phi_entries += incoming.len() as u64
            });
            for (b, _) in incoming.iter_mut() {
                if let Some(&new_id) = on_edge.get(&(succ, *b)) {
                    *b = new_id;
                }
            }
        }
    }
    on_edge
        .into_iter()
        .map(|((_, pred), new_id)| (pred, new_id))
        .collect()
}

fn successors(term: &Terminator, jump_tables: &[Vec<BlockId>]) -> Vec<BlockId> {
    match term {
        Terminator::Jmp(b) => alloc::vec![*b],
        Terminator::Bz {
            target,
            fall_through,
            ..
        }
        | Terminator::Bnz {
            target,
            fall_through,
            ..
        } => alloc::vec![*target, *fall_through],
        Terminator::Invoke { normal, cleanup } => alloc::vec![*normal, *cleanup],
        // Distinct targets, in the table's order: one split per edge.
        Terminator::JumpTable { table, .. } | Terminator::AsmGoto { table } => {
            let mut seen: BTreeSet<BlockId> = BTreeSet::new();
            let table = jump_tables[*table as usize].iter();
            table.copied().filter(|&t| seen.insert(t)).collect()
        }
        // An indirect branch's successors live on the function, not the
        // terminator; `split` skips such a predecessor outright.
        Terminator::GotoIndirect { .. }
        | Terminator::Return(_)
        | Terminator::TailExt(_)
        | Terminator::Unreachable => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, FunctionSsa, Inst, LoadKind, Terminator};
    use alloc::vec;

    fn fresh(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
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
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            cmp32: Vec::new().into(),
            div32: Vec::new().into(),
            low_word_tests: Default::default(),
            param_fp_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            param_widths: crate::badc_codegen::ir::ArgWidths::default(),
            agg_descs: alloc::vec::Vec::new(),
            param_aggs: alloc::vec::Vec::new(),
            param_local_slots: alloc::vec::Vec::new(),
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
            has_returns_twice_call: false,
            did_inline: false,
            frees_rbp: false,
            edges_split: false,
            fenv_access: false,
            ret_low_word: false,
            short_addresses: false,
            insts: insts.into(),
            blocks: blocks.into(),
            extern_call_refs: Default::default(),
            extern_imm_code_refs: Default::default(),
            extern_imm_data_refs: Default::default(),
            extern_tls_refs: Default::default(),
            extra_param_widths: Default::default(),
        }
    }

    #[test]
    fn straight_line_function_no_split() {
        let mut f = fresh(
            vec![Inst::Imm(0)],
            vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(Some(0)),
            }],
        );
        let n_before = f.blocks.len();
        split(&mut f);
        assert_eq!(f.blocks.len(), n_before);
    }

    #[test]
    fn non_critical_edge_does_not_split() {
        // b0 -[Bz]-> b1 (single pred), fall b2 (single pred).
        // Neither successor has another predecessor, so no edge
        // is critical.
        let mut f = fresh(
            vec![Inst::Imm(0), Inst::Imm(1), Inst::Imm(2)],
            vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Bz {
                        cond: 0,
                        target: 1,
                        fall_through: 2,
                    },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 1..2,
                    terminator: Terminator::Return(Some(1)),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 2..3,
                    terminator: Terminator::Return(Some(2)),
                },
            ],
        );
        let n_before = f.blocks.len();
        split(&mut f);
        assert_eq!(f.blocks.len(), n_before);
    }

    #[test]
    fn critical_edge_gets_split_and_phi_incoming_rewired() {
        // CFG: b0 -[Bz]-> b3 (taken), fall b1
        //      b1 -[Jmp]-> b3
        //      b2 (unreachable header for the test) -> b3
        // b3 has a phi merging from b0 and b1 (two predecessors).
        // The b0 -> b3 edge is critical: b0 has 2 successors and
        // b3 has 2+ predecessors.
        let mut f = fresh(
            vec![
                Inst::Imm(0),
                Inst::Imm(1),
                Inst::Phi {
                    incoming: alloc::vec![(0, 0), (1, 1)],
                    kind: LoadKind::I64,
                },
            ],
            vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Bz {
                        cond: 0,
                        target: 2,
                        fall_through: 1,
                    },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 1..2,
                    terminator: Terminator::Jmp(2),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 2..3,
                    terminator: Terminator::Return(Some(2)),
                },
            ],
        );
        split(&mut f);
        // One critical edge -> one synthetic block appended.
        assert_eq!(f.blocks.len(), 4);
        // b0's terminator points to the new block on the taken
        // arm; fall_through stays unchanged.
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Bz {
                target: 3,
                fall_through: 1,
                ..
            }
        ));
        // The synthetic block jumps to the original successor and
        // has an empty inst range.
        assert!(matches!(f.blocks[3].terminator, Terminator::Jmp(2)));
        assert_eq!(f.blocks[3].inst_range.len(), 0);
        // b2's phi now reads from the synthetic block id on the
        // arm that was rewritten; the other arm (b1) is unchanged.
        let Inst::Phi { incoming, .. } = &f.insts[2] else {
            panic!("expected phi");
        };
        assert!(incoming.iter().any(|(b, _)| *b == 3));
        assert!(incoming.iter().any(|(b, _)| *b == 1));
        assert!(!incoming.iter().any(|(b, _)| *b == 0));
    }

    /// A conditional whose merge block carries a phi: the split must happen
    /// even though the function records an address-taken label. Taking a
    /// label's address without ever branching to it (`({ __label__ h; h:
    /// (unsigned long)&&h; })`, the current instruction address) leaves
    /// `computed_goto_targets` non-empty in a function the inliner has
    /// already given phis.
    #[test]
    fn address_taken_label_does_not_block_the_split() {
        let mut f = fresh(
            vec![
                Inst::Imm(0),
                Inst::Imm(1),
                Inst::Phi {
                    incoming: alloc::vec![(0, 0), (1, 1)],
                    kind: LoadKind::I64,
                },
            ],
            vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Bz {
                        cond: 0,
                        target: 2,
                        fall_through: 1,
                    },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 1..2,
                    terminator: Terminator::Jmp(2),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 2..3,
                    terminator: Terminator::Return(Some(2)),
                },
            ],
        );
        f.computed_goto_targets = alloc::vec![1].into();
        split(&mut f);
        assert_eq!(f.blocks.len(), 4);
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Bz {
                target: 3,
                fall_through: 1,
                ..
            }
        ));
        assert!(matches!(f.blocks[3].terminator, Terminator::Jmp(2)));
        // The label's block id is what `Inst::BlockAddr` and the target
        // list name, so the split must leave it alone.
        assert_eq!(*f.computed_goto_targets, alloc::vec![1]);
        let Inst::Phi { incoming, .. } = &f.insts[2] else {
            panic!("expected phi");
        };
        assert!(incoming.iter().any(|(b, _)| *b == 3));
        assert!(!incoming.iter().any(|(b, _)| *b == 0));
    }

    /// The condition is the one the emit reads: a phi naming a
    /// two-successor predecessor. A single-predecessor successor is split
    /// too -- its moves would otherwise run on the alternate edge.
    #[test]
    fn single_predecessor_phi_edge_is_split() {
        let mut f = fresh(
            vec![
                Inst::Imm(0),
                Inst::Phi {
                    incoming: alloc::vec![(0, 0)],
                    kind: LoadKind::I64,
                },
                Inst::Imm(2),
            ],
            vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Bz {
                        cond: 0,
                        target: 1,
                        fall_through: 2,
                    },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 1..2,
                    terminator: Terminator::Return(Some(1)),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 2..3,
                    terminator: Terminator::Return(Some(2)),
                },
            ],
        );
        split(&mut f);
        assert_eq!(f.blocks.len(), 4);
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Bz {
                target: 3,
                fall_through: 2,
                ..
            }
        ));
        let Inst::Phi { incoming, .. } = &f.insts[1] else {
            panic!("expected phi");
        };
        assert_eq!(incoming.as_slice(), &[(3, 0)]);
    }

    /// A successor named by both arms takes one synthetic block, and the
    /// phi's single incoming is renamed once.
    #[test]
    fn successor_named_by_both_arms_splits_once() {
        let mut f = fresh(
            vec![
                Inst::Imm(0),
                Inst::Phi {
                    incoming: alloc::vec![(0, 0)],
                    kind: LoadKind::I64,
                },
            ],
            vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Bz {
                        cond: 0,
                        target: 1,
                        fall_through: 1,
                    },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 1..2,
                    terminator: Terminator::Return(Some(1)),
                },
            ],
        );
        split(&mut f);
        assert_eq!(f.blocks.len(), 3);
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Bz {
                target: 2,
                fall_through: 2,
                ..
            }
        ));
        let Inst::Phi { incoming, .. } = &f.insts[1] else {
            panic!("expected phi");
        };
        assert_eq!(incoming.as_slice(), &[(2, 0)]);
    }

    /// b0 branches indirectly to the labels b1 and b2; b3 jumps to b1, whose
    /// phi merges b0's and b3's values. `BlockAddr(1)` and a static-data
    /// slot name b1; `sites` extra blocks end in their own indirect branch.
    fn label_phi(sites: usize) -> FunctionSsa {
        let mut f = fresh(
            vec![
                Inst::BlockAddr(1),
                Inst::Phi {
                    incoming: alloc::vec![(0, 0), (3, 3)],
                    kind: LoadKind::I64,
                },
                Inst::Imm(2),
                Inst::Imm(3),
            ],
            vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::GotoIndirect { target: 0 },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 1..2,
                    terminator: Terminator::Return(Some(1)),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 2..3,
                    terminator: Terminator::Return(Some(2)),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 3..4,
                    terminator: Terminator::Jmp(1),
                },
            ],
        );
        for _ in 0..sites {
            f.blocks.push(Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 4..4,
                terminator: Terminator::GotoIndirect { target: 3 },
            });
        }
        f.computed_goto_targets = alloc::vec![1, 2].into();
        f.label_data_relocs = alloc::vec![crate::badc_codegen::ir::LabelDataReloc {
            data_offset: 0,
            block: 1,
        }]
        .into();
        f
    }

    /// An indirect branch lands on a label's own address, so the edge into a
    /// label carrying its phi cannot be split; the label's address moves to
    /// a new block that jumps to the label and names the edge in the phi.
    #[test]
    fn label_phi_named_by_the_indirect_branch_takes_an_address_block() {
        let mut f = label_phi(0);
        split(&mut f);
        assert_eq!(f.blocks.len(), 5);
        assert_eq!(f.blocks[4].terminator, Terminator::Jmp(1));
        assert!(f.blocks[4].inst_range.is_empty());
        assert_eq!(*f.computed_goto_targets, alloc::vec![4, 2]);
        assert!(matches!(f.insts[0], Inst::BlockAddr(4)));
        assert_eq!(f.label_data_relocs[0].block, 4);
        let Inst::Phi { incoming, .. } = &f.insts[1] else {
            panic!("expected phi");
        };
        assert_eq!(incoming.as_slice(), &[(4, 0), (3, 3)]);
        // The direct edge into the label stays.
        assert_eq!(f.blocks[3].terminator, Terminator::Jmp(1));
    }

    /// With two indirect branches the address block would need a phi of its
    /// own, so the label keeps its address; mem2reg places no such phi.
    #[test]
    fn a_label_two_indirect_branches_reach_keeps_its_address() {
        let mut f = label_phi(1);
        let n_before = f.blocks.len();
        split(&mut f);
        assert_eq!(f.blocks.len(), n_before);
        assert_eq!(*f.computed_goto_targets, alloc::vec![1, 2]);
        assert!(matches!(f.insts[0], Inst::BlockAddr(1)));
    }

    #[test]
    fn jump_table_entries_retargeted_to_trampoline() {
        // b0 -[JumpTable [1, 2, 1]]-> b1 (phi), b2 (no phi)
        // b3 -[Jmp]-> b1
        // b1 has two predecessors and a phi, so both table entries
        // naming it must retarget to one synthetic trampoline; the
        // phi's b0 incoming renames to the trampoline. b2 has a
        // single predecessor and stays a direct entry.
        let mut f = fresh(
            vec![
                Inst::Imm(0),
                Inst::Phi {
                    incoming: alloc::vec![(0, 0), (3, 3)],
                    kind: LoadKind::I64,
                },
                Inst::Imm(2),
                Inst::Imm(3),
            ],
            vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::JumpTable { idx: 0, table: 0 },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 1..2,
                    terminator: Terminator::Return(Some(1)),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 2..3,
                    terminator: Terminator::Return(Some(2)),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 3..4,
                    terminator: Terminator::Jmp(1),
                },
            ],
        );
        f.jump_tables = alloc::vec![alloc::vec![1, 2, 1]].into();
        split(&mut f);
        assert_eq!(f.blocks.len(), 5);
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::JumpTable { idx: 0, table: 0 }
        ));
        assert_eq!(f.jump_tables[0], alloc::vec![4, 2, 4]);
        assert!(matches!(f.blocks[4].terminator, Terminator::Jmp(1)));
        assert_eq!(f.blocks[4].inst_range.len(), 0);
        let Inst::Phi { incoming, .. } = &f.insts[1] else {
            panic!("expected phi");
        };
        assert!(incoming.iter().any(|(b, _)| *b == 4));
        assert!(incoming.iter().any(|(b, _)| *b == 3));
        assert!(!incoming.iter().any(|(b, _)| *b == 0));
    }
}
