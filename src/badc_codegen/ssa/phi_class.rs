//! Phi-congruence classes for the SSA register allocator.
//!
//! Each phi joins its result with its incoming sources. The register
//! allocator places every member of a congruence class in one
//! location, so the predecessor-exit move that lowers the phi becomes
//! a self-move and is dropped. A class may hold a value only if no two
//! members are simultaneously live -- otherwise one member's emit
//! would overwrite a value another member still needs.
//!
//! Construction follows the out-of-SSA coalescing of Boissinot et al.:
//! start with every value in its own class, then for each phi attempt
//! to merge the result's class with each operand's class, allowing the
//! merge only when no member of one class interferes with any member of
//! the other. The interference test is the value-liveness query in
//! [`super::liveness`]. An operand whose class cannot merge keeps
//! its own location, and the per-arch emit materializes it with a real
//! move on the phi's predecessor edge.
//!
//! Output is consumed by `ssa_alloc::allocate`, which indexes its
//! per-class `places` table through `find`.

use alloc::vec::Vec;

use super::super::ir::{FunctionSsa, Inst, ValueId};
use super::liveness::Interference;

/// Union-find over `ValueId`s. Two values share a class when a chain
/// of non-interfering phi merges connects them.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct PhiClasses {
    /// Parent pointer per value. `parent[v] == v` marks `v` as a root.
    parent: Vec<ValueId>,
}

#[allow(dead_code)]
impl PhiClasses {
    /// Build phi-congruence classes for `func` under the interference
    /// relation `ig` holds over individual values. Each phi result is
    /// merged with each of its operands when, and only when, the combined
    /// class stays interference-free. Processing preserves the invariant
    /// that every class is internally interference-free, so the allocator
    /// may assign one location per class.
    pub(crate) fn build(func: &FunctionSsa, ig: &Interference) -> Self {
        Self::build_with(func, ig, (&[], &[]))
    }

    /// [`Self::build`], then each pair of `joined` -- a result and an
    /// operand dying at it that the lowering writes the result over --
    /// merged the same way, so the two share a register and the copy
    /// between them goes; unless one class holds a value `crosses` marks,
    /// live across a call, and the other none, which the merge would send
    /// to a saved register or a slot as well.
    pub(crate) fn build_with(
        func: &FunctionSsa,
        ig: &Interference,
        (joined, crosses): (&[(ValueId, ValueId)], &[bool]),
    ) -> Self {
        let n = func.insts.len();
        let mut classes = Self {
            parent: (0..n as ValueId).collect(),
        };
        let phis = (0..n).filter_map(|idx| match &func.insts[idx] {
            Inst::Phi { incoming, .. } => Some((idx as ValueId, incoming)),
            _ => None,
        });
        let mut pairs: Vec<(ValueId, ValueId)> = Vec::new();
        for (idx, incoming) in phis {
            pairs.extend(incoming.iter().map(|(_, s)| (idx, *s)));
        }
        let phi_pairs = pairs.len();
        if pairs.is_empty() && joined.is_empty() {
            return classes;
        }

        // The members of each class form a ring. Splicing two rings
        // exchanges only the successors of the roots.
        let mut size = alloc::vec![1u32; n];
        let mut next = classes.parent.clone();
        let mut crossing = crosses.to_vec();
        crossing.resize(n, false);
        let candidates = pairs.into_iter().chain(joined.iter().copied());
        'pairs: for (k, (idx, src)) in candidates.enumerate() {
            if idx as usize >= n || src as usize >= n {
                continue;
            }
            let idx = idx as usize;
            let rr = classes.find(idx as ValueId);
            let rs = classes.find(src);
            if rr == rs {
                continue;
            }
            // Never coalesce two values whose register class differs:
            // the allocator places every class member in one physical
            // location, and an FP value and an integer value cannot
            // share a register or a slot's classification. An FP phi's
            // operands are FP, so this normally never fires, but it
            // guards against an FP-classed operand merging with an
            // integer-classed one (a class-crossing location share).
            if super::reg_alloc::produces_fp_result(&func.insts[idx])
                != super::reg_alloc::produces_fp_result(&func.insts[src as usize])
            {
                continue;
            }
            // Scan only the smaller class for interference.
            let (keep, drop) = if size[rr as usize] >= size[rs as usize] {
                (rr, rs)
            } else {
                (rs, rr)
            };
            if k >= phi_pairs && crossing[keep as usize] != crossing[drop as usize] {
                // A lone intermediate of an accumulator fills a hole in its saved range.
                let fills_gap = crossing[rs as usize]
                    && size[rr as usize] == 1
                    && matches!(func.insts[src as usize], Inst::Phi { .. })
                    && idx + 1 < n
                    && classes.find((idx + 1) as ValueId) == rs
                    && matches!(func.insts[idx+1], Inst::Binop { lhs, rhs, .. } if lhs == idx as u32 || rhs == idx as u32);
                if !fills_gap {
                    continue;
                }
            }
            let mut m = drop;
            loop {
                for &nb in ig.neighbors(m) {
                    if classes.find(nb) == keep {
                        continue 'pairs;
                    }
                }
                m = next[m as usize];
                if m == drop {
                    break;
                }
            }
            next.swap(keep as usize, drop as usize);
            size[keep as usize] += size[drop as usize];
            crossing[keep as usize] |= crossing[drop as usize];
            classes.parent[drop as usize] = keep;
        }
        classes
    }

    /// Find the root of `v`'s class, compressing the path on the way.
    /// Iterative to avoid recursion overflow on deeply chained phis.
    pub(crate) fn find(&mut self, v: ValueId) -> ValueId {
        let mut cur = v;
        while self.parent[cur as usize] != cur {
            cur = self.parent[cur as usize];
        }
        let root = cur;
        cur = v;
        while self.parent[cur as usize] != cur {
            let next = self.parent[cur as usize];
            self.parent[cur as usize] = root;
            cur = next;
        }
        root
    }

    /// Number of values the union-find tracks. Equals
    /// `func.insts.len()` at construction time.
    pub(crate) fn len(&self) -> usize {
        self.parent.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, FunctionSsa, LoadKind, Terminator};
    use alloc::string::String;
    use alloc::vec;

    /// Interference over individual values, what `build` consumes.
    fn value_interference(func: &FunctionSsa) -> Interference {
        let live = super::super::liveness::Liveness::compute(func);
        let ids: Vec<ValueId> = (0..func.insts.len() as ValueId).collect();
        live.interference(func, &ids)
    }

    fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        FunctionSsa {
            use_counts: Default::default(),
            settled: Default::default(),
            cfg: Default::default(),
            seh_scopes: Default::default(),
            block_seh: Default::default(),
            predicted: Default::default(),
            funclet_slots: Default::default(),
            name: String::new(),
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
    fn joined_classes_keep_their_members_conflicts_and_call_crossings() {
        let mut insts = vec![Inst::Imm(0); 6];
        for (a, b) in [(1, 3), (4, 5)] {
            insts.push(Inst::Phi {
                incoming: vec![(0, a), (1, b)],
                kind: LoadKind::I64,
            });
        }
        let func = func_with(insts, vec![]);
        let ig = Interference::from_edges(8, &[(3, 5)]);
        let joined = [(6, 2), (6, 7), (7, 0)];
        let crosses = [true, true, false, false, true, false, false, false];
        let mut classes = PhiClasses::build_with(&func, &ig, (&joined, &crosses));
        let (a, b) = (classes.find(6), classes.find(7));
        assert_ne!(a, b);
        assert_ne!(classes.find(2), a);
        assert_eq!(classes.find(0), b);
        assert_eq!(classes.find(3), a);
        assert_eq!(classes.find(5), b);
    }

    #[test]
    fn every_value_is_its_own_singleton_class_when_no_phi() {
        // b0: v0=Imm(7), v1=Imm(11); return v1.
        let insts = vec![Inst::Imm(7), Inst::Imm(11)];
        let blocks = vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }];
        let func = func_with(insts, blocks);
        let mut classes = PhiClasses::build(&func, &value_interference(&func));
        assert_eq!(classes.find(0), 0);
        assert_eq!(classes.find(1), 1);
    }

    #[test]
    fn diamond_phi_merges_non_interfering_operands_with_result() {
        // b0: v0=Imm(0); Bz v0 -> b1 else b2
        // b1: v1=Imm(1); Jmp b3
        // b2: v2=Imm(2); Jmp b3
        // b3: v3=Phi[b1:v1, b2:v2]; Return v3
        // v1 dies on the b1->b3 edge, v2 on the b2->b3 edge; neither
        // interferes with v3, so all three join one class.
        let insts = vec![
            Inst::Imm(0),
            Inst::Imm(1),
            Inst::Imm(2),
            Inst::Phi {
                incoming: vec![(1, 1), (2, 2)],
                kind: LoadKind::I64,
            },
        ];
        let blocks = vec![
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
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 2..3,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..4,
                terminator: Terminator::Return(Some(3)),
            },
        ];
        let func = func_with(insts, blocks);
        let mut classes = PhiClasses::build(&func, &value_interference(&func));
        let root = classes.find(3);
        assert_eq!(classes.find(1), root, "v1 operand must join the phi class");
        assert_eq!(classes.find(2), root, "v2 operand must join the phi class");
    }

    #[test]
    fn class_differing_operand_is_not_coalesced() {
        // b0: v0=Imm(0); Bz v0 -> b1 else b2
        // b1: v1=Fneg(...)  (FP-classed); Jmp b3
        // b2: v2=Imm(2)     (integer-classed); Jmp b3
        // b3: v3=Phi[b1:v1, b2:v2] kind F64 (FP-classed); Return v3
        // v1 and v2 both die on their edge and neither interferes with
        // v3, but v2 is integer-classed while the phi is FP-classed: the
        // class guard must keep v2 in its own singleton class even though
        // the interference test would otherwise allow the merge.
        let insts = vec![
            Inst::Imm(0),
            Inst::Fneg(0),
            Inst::Imm(2),
            Inst::Phi {
                incoming: vec![(1, 1), (2, 2)],
                kind: LoadKind::F64,
            },
        ];
        let blocks = vec![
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
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 2..3,
                terminator: Terminator::Jmp(3),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..4,
                terminator: Terminator::Return(Some(3)),
            },
        ];
        let func = func_with(insts, blocks);
        let mut classes = PhiClasses::build(&func, &value_interference(&func));
        let root = classes.find(3);
        // The FP-classed operand v1 joins the FP phi class.
        assert_eq!(
            classes.find(1),
            root,
            "FP operand v1 must join the phi class"
        );
        // The integer-classed operand v2 must stay in its own class.
        assert_ne!(
            classes.find(2),
            root,
            "integer operand v2 must not coalesce with an FP phi"
        );
    }

    #[test]
    fn interfering_operand_stays_out_of_the_phi_class() {
        // b0: v0=Imm(0); Jmp b1
        // b1: v1=Phi[b0:v0, b1:v2]; v2=BinopI add v1,1; v3=Binop add v1,v2
        //     ; Bz v3 -> b1 else b2     (v1 used after v2's def -> they
        //     interfere; the back-edge operand v2 must NOT join v1)
        // b2: Return v1
        use crate::badc_codegen::ir::BinOp;
        let insts = vec![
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
            Inst::Binop {
                op: BinOp::Add,
                lhs: 1,
                rhs: 2,
            },
        ];
        let blocks = vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..4,
                terminator: Terminator::Bz {
                    cond: 3,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 4..4,
                terminator: Terminator::Return(Some(1)),
            },
        ];
        let func = func_with(insts, blocks);
        let mut classes = PhiClasses::build(&func, &value_interference(&func));
        // v1 is live past v2's definition (v3 reads both), so v1 and
        // v2 interfere and must occupy distinct classes.
        assert_ne!(
            classes.find(1),
            classes.find(2),
            "interfering back-edge operand must not coalesce with the phi result"
        );
        // The init operand v0 dies into the phi and does join.
        assert_eq!(classes.find(0), classes.find(1));
    }

    #[test]
    fn no_congruence_class_contains_interfering_values() {
        // Two loops chained through one Imm(0): the first loop's phi
        // reads it on the entry edge, and the constant is also the
        // entry value of the second loop's phi (incoming b1:v0), so it
        // stays live across the first loop. The builder must never put
        // two simultaneously-live values in one class regardless of
        // merge order; verify the invariant directly.
        use crate::badc_codegen::ir::BinOp;
        // b0: v0=Imm(0); Jmp b1
        // b1: v1=Phi[b0:v0, b1:v2]; v2=BinopI add v1,1; Bz v2 -> b2 else b1
        // b2: v3=Phi[b1:v0, b2:v4]; v4=BinopI add v3,1; Bz v4 -> b3 else b2
        // b3: Return v3
        let insts = vec![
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
            Inst::Phi {
                incoming: vec![(1, 0), (2, 4)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 3,
                rhs_imm: 1,
            },
        ];
        let blocks = vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..3,
                terminator: Terminator::Bz {
                    cond: 2,
                    target: 2,
                    fall_through: 1,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..5,
                terminator: Terminator::Bz {
                    cond: 4,
                    target: 3,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 5..5,
                terminator: Terminator::Return(Some(3)),
            },
        ];
        let func = func_with(insts, blocks);
        let live = super::super::liveness::Liveness::compute(&func);
        let mut classes = PhiClasses::build(&func, &value_interference(&func));
        // Core invariant: every congruence class is interference-free.
        let n = func.insts.len();
        for a in 0..n as ValueId {
            for b in (a + 1)..n as ValueId {
                if classes.find(a) == classes.find(b) {
                    assert!(
                        !live.interfere(&func, a, b),
                        "v{a} and v{b} interfere yet share a congruence class"
                    );
                }
            }
        }
        // The constant is live across the first phi (the second loop
        // reads it), so it must not coalesce with that phi.
        assert_ne!(
            classes.find(0),
            classes.find(1),
            "a value live past the phi must not coalesce with it"
        );
    }
}
