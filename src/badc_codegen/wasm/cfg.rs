//! Dominator-tree CFG structurization ("Beyond Relooper") and fallback state
//! dispatcher for irreducible CFGs and GNU C computed gotos (`GotoIndirect`).

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BlockId, FunctionSsa, Inst, Terminator, ValueId};
use crate::badc_codegen::passes::layout::{is_irreducible, rpo_numbers};
use crate::badc_codegen::ssa::mem2reg::{SuccGraph, dominators};

/// Structured control-flow tree lowered from a `FunctionSsa` CFG.
#[derive(Debug, Clone)]
pub(crate) enum StructuredCfg {
    /// Reducible CFG lowered via Ramsey's dominator-tree algorithm.
    Tree(Vec<StructNode>),
    /// Irreducible CFG or computed-goto function lowered via a `loop` +
    /// `br_table` state dispatcher over dense `1..=K` block IDs.
    Dispatch {
        /// Ordered reachable blocks; index `i` has runtime label ID `(i + 1) as i32`.
        blocks: Vec<BlockId>,
        /// Mapping from `BlockId` to dense `1..=K` runtime label ID.
        block_to_id: BTreeMap<BlockId, i32>,
    },
}

/// One structured control-flow construct inside a reducible Wasm body.
#[derive(Debug, Clone)]
pub(crate) enum StructNode {
    /// `(block $label <body...> )` -- branches to `target` exit after this block.
    Block {
        target: BlockId,
        body: Vec<StructNode>,
    },
    /// `(loop $header <body...> )` -- branches to `header` restart this loop.
    Loop {
        header: BlockId,
        body: Vec<StructNode>,
    },
    /// Instructions of basic block `block`, followed by its structured terminator.
    BasicBlock { block: BlockId, term: StructTerm },
}

/// How a branch edge `(from -> to)` is lowered inside the structured tree.
#[derive(Debug, Clone)]
pub(crate) enum BranchAction {
    /// Emit phi edge moves for `(from -> to)` then branch to enclosing label `to`.
    Branch { to: BlockId },
    /// Emit phi edge moves for `(from -> to)` then emit `to`'s subtree inline.
    Inline { to: BlockId, body: Vec<StructNode> },
}

/// Structured lowering of a basic block's terminator.
#[derive(Debug, Clone)]
pub(crate) enum StructTerm {
    Jmp(BranchAction),
    /// Branch on `cond`: `invert == false` means `if (cond != 0) then_ else else_` (`Bnz`);
    /// `invert == true` means `if (cond == 0) then_ else else_` (`Bz`).
    Cond {
        cond: ValueId,
        invert: bool,
        low_word: bool,
        then_: BranchAction,
        else_: BranchAction,
    },
    /// `br_table` over `targets` (`idx` is bounds-checked by IRGen).
    JumpTable {
        idx: ValueId,
        targets: Vec<BlockId>,
    },
    Return(Option<ValueId>),
    TailExt(i64),
    Unreachable,
}

/// Phi edge move `(dst_phi_value, src_value)` along `(pred -> succ)`.
pub(crate) fn phi_edge_moves(
    func: &FunctionSsa,
    pred: BlockId,
    succ: BlockId,
) -> Vec<(ValueId, ValueId)> {
    let mut moves = Vec::new();
    let range = func.blocks[succ as usize].inst_range.clone();
    for v in range {
        let Inst::Phi { incoming, .. } = &func.insts[v as usize] else {
            break;
        };
        if let Some(&(_, src)) = incoming.iter().find(|&&(p, _)| p == pred)
            && !matches!(func.insts.get(src as usize), Some(Inst::Undef))
            && src != v
        {
            moves.push((v, src));
        }
    }
    moves
}

/// Structurize `func`'s CFG into either a reducible [`StructuredCfg::Tree`]
/// or a [`StructuredCfg::Dispatch`] state machine.
pub(crate) fn structurize(func: &FunctionSsa, force_dispatch: bool) -> StructuredCfg {
    let n = func.blocks.len();
    if n == 0 {
        return StructuredCfg::Tree(Vec::new());
    }
    let rpo = rpo_numbers(func);
    let idom = dominators(func);
    let has_computed_goto = !func.computed_goto_targets.is_empty()
        || !func.label_data_relocs.is_empty()
        || func.blocks.iter().any(|b| {
            matches!(b.terminator, Terminator::GotoIndirect { .. })
                || b.inst_range
                    .clone()
                    .any(|i| matches!(func.insts[i as usize], Inst::BlockAddr(_)))
        });

    if force_dispatch || has_computed_goto || is_irreducible(func, &idom, &rpo) {
        return build_dispatch(func, &rpo);
    }

    let graph = SuccGraph::current(func);
    let preds = graph.preds();

    // Irreducible graphs took the dispatcher above. Every retreating
    // edge in the remaining graph targets a dominator of its source.
    let mut is_loop_header = vec![false; n];
    let mut forward_preds = vec![0usize; n];
    for (b, ps) in preds.iter().enumerate() {
        if rpo[b] == usize::MAX {
            continue;
        }
        for &p in ps {
            if rpo[p as usize] == usize::MAX {
                continue;
            }
            if rpo[b] <= rpo[p as usize] {
                is_loop_header[b] = true;
            } else {
                forward_preds[b] += 1;
            }
        }
    }

    let mut is_merge = vec![false; n];
    for b in 0..n {
        if forward_preds[b] >= 2 {
            is_merge[b] = true;
        }
    }
    // Every non-back-edge JumpTable target needs an enclosing Wasm block label
    // so `br_table` can branch directly to it without duplicating its subtree.
    for (b, blk) in func.blocks.iter().enumerate() {
        if rpo[b] == usize::MAX {
            continue;
        }
        if let Terminator::JumpTable { table, .. } = blk.terminator {
            for &t in &func.jump_tables[table as usize] {
                if rpo[t as usize] > rpo[b] {
                    is_merge[t as usize] = true;
                }
            }
        }
    }

    let mut dom_children: Vec<Vec<BlockId>> = vec![Vec::new(); n];
    for b in 1..n {
        if rpo[b] == usize::MAX {
            continue;
        }
        let parent = idom[b];
        if parent != BlockId::MAX && (parent as usize) < n {
            dom_children[parent as usize].push(b as BlockId);
        }
    }

    let builder = TreeBuilder {
        func,
        rpo: &rpo,
        is_loop_header: &is_loop_header,
        is_merge: &is_merge,
        dom_children: &dom_children,
    };
    StructuredCfg::Tree(builder.do_tree(0))
}

fn build_dispatch(func: &FunctionSsa, rpo: &[usize]) -> StructuredCfg {
    let n = func.blocks.len();
    let graph = SuccGraph::current(func);
    let mut keep = vec![false; n];
    let mut work = Vec::new();
    let seed = |b: usize, keep: &mut [bool], work: &mut Vec<usize>| {
        if b < keep.len() && !keep[b] {
            keep[b] = true;
            work.push(b);
        }
    };
    for (b, &r) in rpo.iter().enumerate() {
        if r != usize::MAX {
            seed(b, &mut keep, &mut work);
        }
    }
    for &b in &func.computed_goto_targets {
        seed(b as usize, &mut keep, &mut work);
    }
    for r in &func.label_data_relocs {
        seed(r.block as usize, &mut keep, &mut work);
    }
    while let Some(b) = work.pop() {
        for v in func.blocks[b].inst_range.clone() {
            if let Inst::BlockAddr(tb) = func.insts[v as usize] {
                seed(tb as usize, &mut keep, &mut work);
            }
        }
        for &tb in graph.of(b as BlockId) {
            seed(tb as usize, &mut keep, &mut work);
        }
    }

    let mut blocks: Vec<BlockId> = (0..n).filter(|&b| keep[b]).map(|b| b as BlockId).collect();
    blocks.sort_by_key(|&b| (rpo[b as usize], b));
    let mut block_to_id = BTreeMap::new();
    for (idx, &b) in blocks.iter().enumerate() {
        block_to_id.insert(b, (idx + 1) as i32);
    }
    StructuredCfg::Dispatch {
        blocks,
        block_to_id,
    }
}

struct TreeBuilder<'a> {
    func: &'a FunctionSsa,
    rpo: &'a [usize],
    is_loop_header: &'a [bool],
    is_merge: &'a [bool],
    dom_children: &'a [Vec<BlockId>],
}

impl<'a> TreeBuilder<'a> {
    fn do_tree(&self, x: BlockId) -> Vec<StructNode> {
        let mut out = Vec::new();
        self.tree_into(x, &mut out);
        out
    }

    // Appends the tree of `x` to `out`. The subtree of the last merge child
    // follows its block at the same level, so a chain of merges is a loop
    // here, appending to one vector.
    fn tree_into(&self, mut x: BlockId, out: &mut Vec<StructNode>) {
        loop {
            let mut merge_children: Vec<BlockId> = self.dom_children[x as usize]
                .iter()
                .copied()
                .filter(|&c| self.is_merge[c as usize])
                .collect();
            merge_children.sort_by_key(|&c| self.rpo[c as usize]);
            let mut body = vec![self.do_body(x)];
            let last = merge_children.pop();
            for target in merge_children {
                body = vec![StructNode::Block { target, body }];
                self.tree_into(target, &mut body);
            }
            if self.is_loop_header[x as usize] {
                if let Some(target) = last {
                    body = vec![StructNode::Block { target, body }];
                    self.tree_into(target, &mut body);
                }
                out.push(StructNode::Loop { header: x, body });
                return;
            }
            let Some(target) = last else {
                out.append(&mut body);
                return;
            };
            out.push(StructNode::Block { target, body });
            x = target;
        }
    }

    fn do_body(&self, x: BlockId) -> StructNode {
        let blk = &self.func.blocks[x as usize];
        let low_word = self
            .func
            .low_word_tests
            .get(x as usize)
            .copied()
            .unwrap_or(false);
        let term = match blk.terminator {
            Terminator::Jmp(to) => StructTerm::Jmp(self.do_branch(x, to)),
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => {
                if target == fall_through {
                    StructTerm::Jmp(self.do_branch(x, target))
                } else {
                    StructTerm::Cond {
                        cond,
                        invert: true,
                        low_word,
                        then_: self.do_branch(x, target),
                        else_: self.do_branch(x, fall_through),
                    }
                }
            }
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => {
                if target == fall_through {
                    StructTerm::Jmp(self.do_branch(x, target))
                } else {
                    StructTerm::Cond {
                        cond,
                        invert: false,
                        low_word,
                        then_: self.do_branch(x, target),
                        else_: self.do_branch(x, fall_through),
                    }
                }
            }
            Terminator::JumpTable { idx, table } => StructTerm::JumpTable {
                idx,
                targets: self.func.jump_tables[table as usize].clone(),
            },
            Terminator::Return(rv) => StructTerm::Return(rv),
            Terminator::TailExt(idx) => StructTerm::TailExt(idx),
            Terminator::Unreachable => StructTerm::Unreachable,
            // A panic ends the program on WebAssembly.
            Terminator::Invoke { normal, .. } => StructTerm::Jmp(self.do_branch(x, normal)),
            Terminator::GotoIndirect { .. } | Terminator::AsmGoto { .. } => {
                unreachable!("GotoIndirect/AsmGoto handled outside reducible tree")
            }
        };
        StructNode::BasicBlock { block: x, term }
    }

    fn do_branch(&self, from: BlockId, to: BlockId) -> BranchAction {
        if self.rpo[to as usize] <= self.rpo[from as usize] || self.is_merge[to as usize] {
            BranchAction::Branch { to }
        } else {
            BranchAction::Inline {
                to,
                body: self.do_tree(to),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::Block;

    fn mk_block(term: Terminator) -> Block {
        Block {
            inst_range: 0..0,
            terminator: term,
            start_pc: 0,
            term_src: Default::default(),
        }
    }

    #[test]
    fn self_backedge_keeps_a_loop_label() {
        let f = FunctionSsa {
            blocks: vec![mk_block(Terminator::Jmp(1)), mk_block(Terminator::Jmp(1))].into(),
            ..Default::default()
        };
        let StructuredCfg::Tree(nodes) = structurize(&f, false) else {
            panic!("single-entry loop");
        };
        let StructNode::BasicBlock {
            term: StructTerm::Jmp(BranchAction::Inline { body, .. }),
            ..
        } = &nodes[0]
        else {
            panic!("entry jump")
        };
        assert!(matches!(body[0], StructNode::Loop { header: 1, .. }));
    }

    #[test]
    fn diamond_structurizes_to_block_and_if() {
        let f = FunctionSsa {
            insts: vec![Inst::Imm(1)].into(),
            blocks: vec![
                Block {
                    inst_range: 0..1,
                    terminator: Terminator::Bnz {
                        cond: 0,
                        target: 1,
                        fall_through: 2,
                    },
                    start_pc: 0,
                    term_src: Default::default(),
                },
                mk_block(Terminator::Jmp(3)),
                mk_block(Terminator::Jmp(3)),
                mk_block(Terminator::Return(Some(0))),
            ]
            .into(),
            ..Default::default()
        };
        match structurize(&f, false) {
            StructuredCfg::Tree(nodes) => {
                assert!(matches!(nodes[0], StructNode::Block { target: 3, .. }));
                assert!(matches!(nodes[1], StructNode::BasicBlock { block: 3, .. }));
            }
            StructuredCfg::Dispatch { .. } => panic!("diamond should be reducible"),
        }
    }

    fn branch(target: BlockId, fall_through: BlockId) -> Block {
        Block {
            inst_range: 0..1,
            ..mk_block(Terminator::Bnz {
                cond: 0,
                target,
                fall_through,
            })
        }
    }

    #[test]
    fn consecutive_diamonds_sit_at_one_level() {
        let mut blocks = Vec::new();
        for d in 0..3 {
            let h = 3 * d;
            blocks.push(branch(h + 1, h + 2));
            blocks.push(mk_block(Terminator::Jmp(h + 3)));
            blocks.push(mk_block(Terminator::Jmp(h + 3)));
        }
        blocks.push(mk_block(Terminator::Return(Some(0))));
        let f = FunctionSsa {
            insts: vec![Inst::Imm(1)].into(),
            blocks: blocks.into(),
            ..Default::default()
        };
        let StructuredCfg::Tree(nodes) = structurize(&f, false) else {
            panic!("consecutive diamonds are reducible");
        };
        assert_eq!(nodes.len(), 4);
        for (d, node) in nodes[..3].iter().enumerate() {
            let StructNode::Block { target, body } = node else {
                panic!("merge block {d}")
            };
            assert_eq!(*target, 3 * d as BlockId + 3);
            assert!(
                matches!(body[..], [StructNode::BasicBlock { block, .. }] if block == 3 * d as BlockId)
            );
        }
        assert!(matches!(nodes[3], StructNode::BasicBlock { block: 9, .. }));
    }

    #[test]
    fn a_loop_header_keeps_its_merge_inside_the_loop() {
        let f = FunctionSsa {
            insts: vec![Inst::Imm(1)].into(),
            blocks: vec![
                mk_block(Terminator::Jmp(1)),
                branch(2, 3),
                mk_block(Terminator::Jmp(4)),
                mk_block(Terminator::Jmp(4)),
                branch(1, 5),
                mk_block(Terminator::Return(Some(0))),
            ]
            .into(),
            ..Default::default()
        };
        let StructuredCfg::Tree(nodes) = structurize(&f, false) else {
            panic!("a single-entry loop is reducible");
        };
        let StructNode::BasicBlock {
            term: StructTerm::Jmp(BranchAction::Inline { body, .. }),
            ..
        } = &nodes[0]
        else {
            panic!("entry jump")
        };
        let [StructNode::Loop { header: 1, body }] = &body[..] else {
            panic!("loop")
        };
        assert!(matches!(
            body[..],
            [
                StructNode::Block { target: 4, .. },
                StructNode::BasicBlock { block: 4, .. }
            ]
        ));
    }

    #[test]
    fn irreducible_cfg_uses_dispatcher() {
        // 0 -> {1, 2}, 1 -> {2, 3}, 2 -> {1, 3}, 3 -> ret
        let f = FunctionSsa {
            insts: vec![Inst::Imm(1)].into(),
            blocks: vec![
                Block {
                    inst_range: 0..1,
                    terminator: Terminator::Bnz {
                        cond: 0,
                        target: 1,
                        fall_through: 2,
                    },
                    start_pc: 0,
                    term_src: Default::default(),
                },
                mk_block(Terminator::Bnz {
                    cond: 0,
                    target: 2,
                    fall_through: 3,
                }),
                mk_block(Terminator::Bnz {
                    cond: 0,
                    target: 1,
                    fall_through: 3,
                }),
                mk_block(Terminator::Return(Some(0))),
            ]
            .into(),
            ..Default::default()
        };
        match structurize(&f, false) {
            StructuredCfg::Dispatch {
                blocks,
                block_to_id,
            } => {
                assert_eq!(blocks.len(), 4);
                assert_eq!(block_to_id[&0], 1);
            }
            StructuredCfg::Tree(_) => panic!("irreducible CFG must use dispatcher"),
        }
    }
}
