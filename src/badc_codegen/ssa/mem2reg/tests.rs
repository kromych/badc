use super::*;
use crate::badc_codegen::ir::{
    Block, CallOperands, FpCastKind, Inst, LoadKind, NO_VALUE, StoreKind, Terminator,
};

fn empty_block(term: Terminator) -> Block {
    Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..0,
        terminator: term,
    }
}

/// The successor graph is held for the block list and jump tables it
/// was built from: a read keeps it, and a write to a jump table or to a
/// terminator builds it afresh.
#[test]
fn the_held_successor_graph_follows_the_blocks_and_tables() {
    let mut f = FunctionSsa {
        blocks: alloc::vec![
            empty_block(Terminator::AsmGoto { table: 0 }),
            empty_block(Terminator::Jmp(2)),
            empty_block(Terminator::Return(None)),
        ]
        .into(),
        jump_tables: alloc::vec![alloc::vec![1]].into(),
        ..Default::default()
    };
    let first = SuccGraph::current(&f);
    assert!(alloc::sync::Arc::ptr_eq(&first, &SuccGraph::current(&f)));
    assert_eq!(first.of(0), [1]);
    f.jump_tables[0].push(2);
    assert_eq!(SuccGraph::current(&f).of(0), [1, 2]);
    f.blocks[1].terminator = Terminator::Return(None);
    assert!(SuccGraph::current(&f).of(1).is_empty());
    assert_eq!(check_held_cfg(&f), Ok(()));
}

/// The dominator tree is held under the successor graph's key: a read
/// shares it, and a write to a terminator derives it afresh.
#[test]
fn the_held_dominator_tree_follows_the_blocks() {
    let mut f = FunctionSsa {
        blocks: alloc::vec![
            empty_block(Terminator::Jmp(1)),
            empty_block(Terminator::Jmp(2)),
            empty_block(Terminator::Return(None)),
        ]
        .into(),
        ..Default::default()
    };
    let first = dominators(&f);
    assert!(alloc::sync::Arc::ptr_eq(&first, &dominators(&f)));
    assert_eq!(*first, [0, 0, 1]);
    f.blocks[0].terminator = Terminator::Jmp(2);
    assert_eq!(*dominators(&f), [0, NO_BLOCK, 0]);
    assert_eq!(check_held_cfg(&f), Ok(()));
}

/// The loops and the depths in them are held under that key as well.
#[test]
fn the_held_loops_follow_the_blocks() {
    use crate::badc_codegen::passes::layout::{loop_depths, natural_loops};
    let mut f = FunctionSsa {
        blocks: alloc::vec![
            empty_block(Terminator::Jmp(1)),
            empty_block(Terminator::Bnz {
                cond: 0,
                target: 1,
                fall_through: 2,
            }),
            empty_block(Terminator::Return(None)),
        ]
        .into(),
        ..Default::default()
    };
    let first = natural_loops(&f);
    assert!(alloc::sync::Arc::ptr_eq(&first, &natural_loops(&f)));
    assert_eq!((first.len(), &first[0].body[..]), (1, &[1][..]));
    assert_eq!(*loop_depths(&f), [0, 1, 0]);
    f.blocks[1].terminator = Terminator::Jmp(2);
    assert!(natural_loops(&f).is_empty());
    assert_eq!(*loop_depths(&f), [0, 0, 0]);
    assert_eq!(check_held_cfg(&f), Ok(()));
}

/// Give every `LocalAddr` a reader, a store through it at the end of
/// the last block, so its slot escapes.
fn with_read_addresses(mut insts: Vec<Inst>, mut blocks: Vec<Block>) -> (Vec<Inst>, Vec<Block>) {
    let n = insts.len() as ValueId;
    let addrs: Vec<ValueId> = (0..n)
        .filter(|&v| matches!(insts[v as usize], Inst::LocalAddr(_)))
        .collect();
    for a in addrs {
        insts.push(Inst::Store {
            addr: a,
            disp: 0,
            value: a,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        });
    }
    if let Some(b) = blocks.last_mut()
        && b.inst_range.end == n
    {
        b.inst_range.end = insts.len() as ValueId;
    }
    (insts, blocks)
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

/// A predecessor whose branch reads the phi heading it takes the read a
/// load through an address phi splits into after that phi: `e && (*i =
/// h)` ends in a block of one phi its branch tests, and `*h` below reads
/// the objects the phi merges. The SSA check holds after every pass.
#[cfg(all(feature = "headers", feature = "optimizer"))]
#[test]
fn a_split_read_follows_the_phi_its_predecessor_branches_on() {
    let src = "int a(int *e) {\n\
                   int **g = 0; int ***h = &g; int ****i = &h;\n\
                   if (e && (*i = h)) ;\n\
                   return 0 == *h;\n\
               }\n\
               int b(void) { int c; return a(&c); }\n";
    for &target in crate::badc_codegen::test_targets::ELF_TARGETS {
        let opts = crate::CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let program = crate::Compiler::with_options(alloc::string::String::from(src), target, opts)
            .compile()
            .expect("compile");
        let native = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            ..crate::NativeOptions::new()
                .with_optimize()
                .with_verify_ssa()
        };
        crate::badc_codegen::lower_for(&program, target, native).expect("lower");
    }
}

/// `scc` groups a cycle into one component and numbers the
/// components so that every condensation edge points at a lower id.
/// Both group-lifetime sweeps in `slot_coalesce` read the relation
/// off that order in a single pass, so a violation would silently
/// truncate a lifetime.
#[test]
fn scc_numbers_components_in_reverse_topological_order() {
    // 0 -> 1 -> 2 -> 1 (cycle), 2 -> 3 (exit); 4 is unreachable and
    // branches into the cycle.
    let blocks = alloc::vec![
        empty_block(Terminator::Jmp(1)),
        empty_block(Terminator::Jmp(2)),
        empty_block(Terminator::Bz {
            cond: NO_VALUE,
            target: 1,
            fall_through: 3,
        }),
        empty_block(Terminator::Return(None)),
        empty_block(Terminator::Jmp(1)),
    ];
    let f = func_with(Vec::new(), blocks);
    let g = SuccGraph::new(&f);
    let (comp, ncomp) = g.scc();
    assert_eq!(ncomp, 4, "the 1-2 cycle is one component, the rest single");
    assert_eq!(comp[1], comp[2], "a cycle is one component");
    for b in [0usize, 3, 4] {
        assert_ne!(comp[b], comp[1]);
    }
    for b in 0..f.blocks.len() {
        for &s in g.of(b as BlockId) {
            let (c, d) = (comp[b], comp[s as usize]);
            assert!(
                d <= c,
                "edge {b}->{s} crosses components {c}->{d} the wrong way"
            );
        }
    }
    let (off, by_comp) = SuccGraph::blocks_by_comp(&comp, ncomp);
    assert_eq!(by_comp.len(), f.blocks.len());
    for c in 0..ncomp {
        for &b in &by_comp[off[c] as usize..off[c + 1] as usize] {
            assert_eq!(comp[b as usize] as usize, c);
        }
    }
}

#[test]
fn address_taken_slot_is_not_address_free() {
    // Slot -1 is loaded and stored; slot -2 has its address
    // taken. Only -1 is address-free.
    let insts = alloc::vec![
        Inst::Imm(1),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::LocalAddr(-2),
        Inst::StoreLocal {
            disp: 0,
            off: -2,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
    ];
    let blocks = alloc::vec![empty_block(Terminator::Return(None))];
    let (insts, blocks) = with_read_addresses(insts, blocks);
    let f = func_with(insts, blocks);
    let p = address_free_slots(&f);
    assert!(p.contains(&-1), "address-free slot -1 should be promotable");
    assert!(
        !p.contains(&-2),
        "address-taken slot -2 must not be promotable"
    );
}

#[test]
fn volatile_slot_is_not_promotable() {
    // Slot -1 is accessed only through volatile LoadLocal /
    // StoreLocal (C99 6.7.3p6): every access must reach memory,
    // so the slot is excluded from promotion.
    let insts = alloc::vec![
        Inst::Imm(1),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: true,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: true,
        },
    ];
    let blocks = alloc::vec![empty_block(Terminator::Return(Some(2)))];
    let f = func_with(insts, blocks);
    assert!(
        !address_free_slots(&f).contains(&-1),
        "volatile-accessed slot -1 must stay memory-resident"
    );
}

/// A call writes its result over the value stored before it, in the same block
/// and in a later one, so the load after it reads memory.
#[test]
fn a_store_does_not_reach_past_a_call_that_writes_its_slot() {
    let call = Inst::Call {
        target_pc: 0,
        call: CallOperands {
            ret_agg: Some(0),
            ret_slot_local: -1,
            ..Default::default()
        }
        .into(),
    };
    let insts = alloc::vec![
        Inst::Imm(5),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        call,
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let block = |inst_range, terminator| Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range,
        terminator,
    };
    let result = Terminator::Return(Some(3));
    let one = alloc::vec![block(0..4, result)];
    let two = alloc::vec![block(0..2, Terminator::Jmp(1)), block(2..4, result)];
    for blocks in [one, two] {
        let mut f = func_with(insts.clone(), blocks);
        f.locals = 1;
        run(&mut f);
        assert!(
            matches!(f.insts[3], Inst::LoadLocal { off: -1, .. }),
            "{:?}",
            f.insts
        );
        assert!(
            matches!(f.insts[1], Inst::StoreLocal { off: -1, .. }),
            "{:?}",
            f.insts
        );
        assert_eq!(f.blocks.last().unwrap().terminator, result);
    }
}

#[test]
fn run_neutralizes_writes_to_write_only_slot() {
    // Address-free slot -1 is stored twice (two distinct int
    // values) and never loaded; both stores are dead per C99
    // 6.2.4p2 and must be neutralized to `Inst::Imm(0)` so the
    // dead-pure emit drops them.
    let insts = alloc::vec![
        Inst::Imm(1),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I32,
            volatile: false,
            nsw: false,
        },
        Inst::Imm(2),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 2,
            kind: StoreKind::I32,
            volatile: false,
            nsw: false,
        },
        Inst::Imm(99),
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..5,
        terminator: Terminator::Return(Some(4)),
    }];
    let mut f = func_with(insts, blocks);
    let _ = run(&mut f);
    // Both StoreLocal positions now hold Imm(0).
    match &f.insts[1] {
        Inst::Imm(0) => {}
        other => panic!("expected first StoreLocal to be neutralized, got {other:?}"),
    }
    match &f.insts[3] {
        Inst::Imm(0) => {}
        other => panic!("expected second StoreLocal to be neutralized, got {other:?}"),
    }
    // The Return's value still points at Imm(99).
    match f.blocks[0].terminator {
        Terminator::Return(Some(v)) => assert_eq!(v, 4),
        ref other => panic!("terminator should still return v4, got {other:?}"),
    }
    // The Imm RHS of the first StoreLocal is still in the IR
    // (the emit's is_dead_pure check drops it because the
    // neutralized store no longer references it); confirm the
    // Imm(99) used by Return is also still in place and
    // unmodified.
    match &f.insts[0] {
        Inst::Imm(1) => {}
        other => panic!("first store's RHS Imm(1) must remain, got {other:?}"),
    }
    match &f.insts[4] {
        Inst::Imm(99) => {}
        other => panic!("returned Imm(99) must remain, got {other:?}"),
    }
    // No StoreLocal targeting slot -1 survives.
    for (i, inst) in f.insts.iter().enumerate() {
        if let Inst::StoreLocal {
            disp: 0, off: -1, ..
        } = inst
        {
            panic!("StoreLocal to slot -1 at id {i} should have been neutralized");
        }
    }
}

#[test]
fn dominance_of_a_diamond() {
    // 0 -> {1, 2} -> 3. Both arms join at 3.
    let blocks = alloc::vec![
        empty_block(Terminator::Bz {
            cond: NO_VALUE,
            target: 1,
            fall_through: 2,
        }),
        empty_block(Terminator::Jmp(3)),
        empty_block(Terminator::Jmp(3)),
        empty_block(Terminator::Return(None)),
    ];
    let f = func_with(Vec::new(), blocks);
    let idom = dominators(&f);
    // Every block is dominated directly by the entry.
    assert_eq!(*idom, alloc::vec![0, 0, 0, 0]);
    let df = dominance_frontiers(&f, &idom);
    assert_eq!(df[0], BTreeSet::new());
    assert_eq!(df[1], BTreeSet::from([3]));
    assert_eq!(df[2], BTreeSet::from([3]));
    assert_eq!(df[3], BTreeSet::new());
}

#[test]
fn dominance_of_a_loop() {
    // 0 -> 1(header); 1 -> {3(exit), 2(body)}; 2 -> 1(back edge).
    let blocks = alloc::vec![
        empty_block(Terminator::Jmp(1)),
        empty_block(Terminator::Bz {
            cond: NO_VALUE,
            target: 3,
            fall_through: 2,
        }),
        empty_block(Terminator::Jmp(1)),
        empty_block(Terminator::Return(None)),
    ];
    let f = func_with(Vec::new(), blocks);
    let idom = dominators(&f);
    assert_eq!(idom[0], 0);
    assert_eq!(idom[1], 0, "loop header dominated by entry, not body");
    assert_eq!(idom[2], 1);
    assert_eq!(idom[3], 1);
    let df = dominance_frontiers(&f, &idom);
    // The back edge puts the header in the body's (and its own)
    // dominance frontier.
    assert!(df[2].contains(&1), "back edge -> header in body DF");
    assert!(df[1].contains(&1), "loop header is in its own DF");
}

#[test]
fn a_phi_naming_its_later_predecessor_first_reads_each_object() {
    // Block 0 branches to blocks 1 and 2, each storing its own object
    // and passing its address to block 3's phi, which names block 2
    // first; block 3 loads through the phi.
    let store = |off, value| Inst::StoreLocal {
        disp: 0,
        off,
        value,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    };
    let insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64
        },
        Inst::Imm(7),
        store(-1, 1),
        Inst::LocalAddr(-1),
        Inst::Imm(9),
        store(-2, 4),
        Inst::LocalAddr(-2),
        Inst::Phi {
            incoming: alloc::vec![(2, 6), (1, 3)],
            kind: LoadKind::I64,
        },
        Inst::Load {
            addr: 7,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        },
    ];
    let block = |range: core::ops::Range<ValueId>, terminator| Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: range,
        terminator,
    };
    let blocks = alloc::vec![
        block(
            0..1,
            Terminator::Bz {
                cond: 0,
                target: 2,
                fall_through: 1,
            },
        ),
        block(1..4, Terminator::Jmp(3)),
        block(4..7, Terminator::Jmp(3)),
        block(7..9, Terminator::Return(Some(8))),
    ];
    let mut f = func_with(insts, blocks);
    run(&mut f);
    let value = |mut v: ValueId| {
        while let Some(Inst::Copy { value, .. }) = f.insts.get(v as usize) {
            v = *value;
        }
        f.insts.get(v as usize).cloned()
    };
    let Terminator::Return(Some(r)) = f.blocks[3].terminator else {
        panic!("{:?}", f.blocks[3].terminator)
    };
    let Some(Inst::Phi { incoming, .. }) = value(r) else {
        panic!("{:?}", f.insts)
    };
    let arms: Vec<(BlockId, Option<i64>)> = incoming
        .iter()
        .map(|&(b, v)| match value(v) {
            Some(Inst::Imm(k)) => (b, Some(k)),
            _ => (b, None),
        })
        .collect();
    assert_eq!(
        arms,
        alloc::vec![(2, Some(9)), (1, Some(7))],
        "{:?}",
        f.insts
    );
}

/// `x = param; p = &x; q = &p; return **q`: once `q` is a value, `p` is read
/// at its address, and then `x` is.
#[test]
fn an_object_behind_a_promoted_pointer_is_promoted() {
    let store = |off, value| Inst::StoreLocal {
        disp: 0,
        off,
        value,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    };
    let load = |addr| Inst::Load {
        addr,
        disp: 0,
        kind: LoadKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64
        },
        store(-1, 0),
        Inst::LocalAddr(-1),
        store(-2, 2),
        Inst::LocalAddr(-2),
        store(-3, 4),
        Inst::LoadLocal {
            disp: 0,
            off: -3,
            kind: LoadKind::I64,
            volatile: false,
        },
        load(6),
        load(7),
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..9,
        terminator: Terminator::Return(Some(8)),
    }];
    let mut f = func_with(insts, blocks);
    f.locals = 3;
    let mut promoted = run(&mut f);
    promoted.sort_unstable();
    assert_eq!(promoted, [-3, -2, -1]);
    let Terminator::Return(Some(mut r)) = f.blocks[0].terminator else {
        panic!("{:?}", f.blocks[0].terminator)
    };
    while let Inst::Copy { value, .. } = f.insts[r as usize] {
        r = value;
    }
    assert_eq!(r, 0, "{:?}", f.insts);
}

/// Block 0 branches to blocks 1 and 2; block 1 stores 7 in object -1
/// and passes its address to block 3's phi, block 2 passes the pointer
/// parameter, and block 3 loads through the phi. `jump` is block 2's
/// terminator.
fn object_or_pointer(jump: Terminator) -> FunctionSsa {
    let insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64
        }, // v0
        Inst::ParamRef {
            idx: 1,
            kind: LoadKind::I64
        }, // v1
        Inst::Imm(7),        // v2
        store(2),            // v3
        Inst::LocalAddr(-1), // v4
        Inst::Phi {
            incoming: alloc::vec![(1, 4), (2, 1)],
            kind: LoadKind::I64,
        }, // v5
        Inst::Load {
            addr: 5,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        }, // v6
    ];
    let blocks = alloc::vec![
        block(
            0..2,
            Terminator::Bz {
                cond: 0,
                target: 2,
                fall_through: 1,
            },
        ),
        block(2..5, Terminator::Jmp(3)),
        block(5..5, jump),
        block(5..7, Terminator::Return(Some(6))),
    ];
    func_with(insts, blocks)
}

/// A phi choosing an object or memory elsewhere: the object's arm reads
/// the value stored and the other loads through its pointer at the end
/// of its predecessor, so the object keeps no address.
#[test]
fn a_phi_of_an_object_and_a_pointer_reads_each_arm() {
    let mut f = object_or_pointer(Terminator::Jmp(3));
    run(&mut f);
    let value = |mut v: ValueId| {
        while let Some(Inst::Copy { value, .. }) = f.insts.get(v as usize) {
            v = *value;
        }
        f.insts.get(v as usize).cloned()
    };
    let Terminator::Return(Some(r)) = f.blocks[3].terminator else {
        panic!("{:?}", f.blocks[3].terminator)
    };
    let Some(Inst::Phi { incoming, .. }) = value(r) else {
        panic!("{:?}", f.insts)
    };
    let arms: Vec<_> = incoming.iter().map(|&(b, v)| (b, value(v))).collect();
    assert!(
        matches!(
            arms.as_slice(),
            [
                (1, Some(Inst::Imm(7))),
                (
                    2,
                    Some(Inst::Load {
                        addr: 1,
                        disp: 0,
                        ..
                    })
                )
            ]
        ),
        "{:?}",
        f.insts
    );
    let reads_through_pointer = (f.blocks[2].inst_range.clone())
        .any(|v| matches!(f.insts[v as usize], Inst::Load { addr: 1, .. }));
    assert!(reads_through_pointer, "{:?} {:?}", f.insts, f.blocks);
    assert!(!reads_an_address(&f), "{:?}", f.insts);
}

/// Whether an operand names a frame object's address.
fn reads_an_address(f: &FunctionSsa) -> bool {
    let mut any = false;
    for inst in &f.insts {
        inst.for_each_operand(|v| any |= matches!(f.insts[v as usize], Inst::LocalAddr(_)));
    }
    any
}

/// The pointer's predecessor branching elsewhere too keeps the load
/// through the phi: hoisted there, it would read memory on a path that
/// never read it.
#[test]
fn a_pointer_arm_from_a_conditional_predecessor_keeps_the_phi() {
    let mut f = object_or_pointer(Terminator::Bnz {
        cond: 0,
        target: 3,
        fall_through: 1,
    });
    run(&mut f);
    let through_phi = |i: &Inst| match i {
        Inst::Load { addr, .. } => matches!(f.insts[*addr as usize], Inst::Phi { .. }),
        _ => false,
    };
    assert!(f.insts.iter().any(through_phi), "{:?}", f.insts);
}

/// A phi the promotion forms -- a pointer local set to an object's
/// address or to the pointer parameter -- is split as one already in
/// the tape is, and the object promotes.
#[test]
fn a_phi_the_promotion_forms_is_split() {
    let ptr = |value| Inst::StoreLocal {
        disp: 0,
        off: -2,
        value,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    };
    let insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64
        }, // v0
        Inst::ParamRef {
            idx: 1,
            kind: LoadKind::I64
        }, // v1
        Inst::Imm(7),        // v2
        store(2),            // v3
        Inst::LocalAddr(-1), // v4
        ptr(4),              // v5
        ptr(1),              // v6
        Inst::LoadLocal {
            disp: 0,
            off: -2,
            kind: LoadKind::I64,
            volatile: false,
        }, // v7
        Inst::Load {
            addr: 7,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        }, // v8
    ];
    let blocks = alloc::vec![
        block(
            0..2,
            Terminator::Bz {
                cond: 0,
                target: 2,
                fall_through: 1,
            },
        ),
        block(2..6, Terminator::Jmp(3)),
        block(6..7, Terminator::Jmp(3)),
        block(7..9, Terminator::Return(Some(8))),
    ];
    let mut f = func_with(insts, blocks);
    f.locals = 2;
    let promoted = run(&mut f);
    assert!(
        promoted.contains(&-1) && promoted.contains(&-2),
        "{promoted:?}"
    );
    let in_frame = |i: &Inst| matches!(i, Inst::LoadLocal { .. } | Inst::StoreLocal { .. });
    assert!(!f.insts.iter().any(in_frame), "{:?}", f.insts);
    assert!(!reads_an_address(&f), "{:?}", f.insts);
}

#[test]
fn run_promotes_dominating_store_to_cross_block_load() {
    // Block 0: x = 5 (slot -1), jmp 1. Block 1: return x.
    // The store dominates the load with no merge, so x promotes:
    // the store becomes Imm(0) (neutralized) and the return reads
    // the stored value directly.
    let insts = alloc::vec![
        Inst::Imm(5),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 2..3,
            terminator: Terminator::Return(Some(2)),
        },
    ];
    let mut f = func_with(insts, blocks);
    run(&mut f);
    // The store and the load are neutralized.
    assert!(matches!(f.insts[1], Inst::Imm(0)));
    assert!(matches!(f.insts[2], Inst::Imm(0)));
    // The return now reads the stored value (id 0), not the load.
    assert!(matches!(
        f.blocks[1].terminator,
        Terminator::Return(Some(0))
    ));
}

/// A slot written as a double in block 0 and read in block 1, where
/// `tail` follows the load of `load`.
fn bits_slot(load: LoadKind, tail: Vec<Inst>, ret: ValueId) -> FunctionSsa {
    let mut insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::F64,
        },
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::F64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: load,
            volatile: false,
        },
    ];
    insts.extend(tail);
    let end = insts.len() as u32;
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 2..end,
            terminator: Terminator::Return(Some(ret)),
        },
    ];
    func_with(insts, blocks)
}

/// A slot written as a double and as an integer lives in the integer
/// file: the double's store moves its bits there, and a read as a
/// double moves them back.
#[test]
fn a_slot_written_in_both_register_files_moves_the_bits() {
    let tail = alloc::vec![
        Inst::BinopI {
            op: BinOp::Xor,
            lhs: 2,
            rhs_imm: 1,
        },
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::F64,
            volatile: false,
        },
    ];
    let mut f = bits_slot(LoadKind::I64, tail, 5);
    run(&mut f);
    assert!(
        matches!(
            f.insts[1],
            Inst::FpCast {
                kind: FpCastKind::FpBits,
                value: 0
            }
        ),
        "{:?}",
        f.insts
    );
    assert!(
        matches!(f.insts[3], Inst::BinopI { lhs: 1, .. }),
        "{:?}",
        f.insts
    );
    assert!(
        matches!(
            f.insts[5],
            Inst::FpCast {
                kind: FpCastKind::BitsFp,
                value: 3
            }
        ),
        "{:?}",
        f.insts
    );
    assert!(matches!(
        f.blocks[1].terminator,
        Terminator::Return(Some(5))
    ));
}

/// A slot written only as a double and read as an integer stays in the
/// FP file; the read moves the bits.
#[test]
fn a_double_read_as_an_integer_moves_the_bits() {
    let mut f = bits_slot(LoadKind::I64, Vec::new(), 2);
    run(&mut f);
    assert!(
        matches!(
            f.insts[2],
            Inst::FpCast {
                kind: FpCastKind::FpBits,
                value: 0
            }
        ),
        "{:?}",
        f.insts
    );
    assert!(matches!(
        f.blocks[1].terminator,
        Terminator::Return(Some(2))
    ));
}

/// A double's store read as the stored value cannot become the bits, so
/// a slot that also holds an integer keeps it in memory.
#[test]
fn a_read_store_keeps_a_two_file_slot_in_memory() {
    let tail = alloc::vec![
        Inst::Fneg(1),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 2,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
    ];
    let mut f = bits_slot(LoadKind::I64, tail, 3);
    run(&mut f);
    assert!(
        matches!(f.insts[1], Inst::StoreLocal { .. }),
        "{:?}",
        f.insts
    );
    assert!(
        matches!(f.insts[2], Inst::LoadLocal { .. }),
        "{:?}",
        f.insts
    );
}

/// An 8-byte copy between two one-cell objects, its addresses computed
/// just ahead of it, is a load and a store, and both objects promote:
/// the copy of a double's bits returns their cast.
#[test]
fn a_word_copy_between_objects_promotes_both() {
    let insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::F64,
        },
        Inst::StoreLocal {
            disp: 0,
            off: -2,
            value: 0,
            kind: StoreKind::F64,
            volatile: false,
            nsw: false,
        },
        Inst::LocalAddr(-1),
        Inst::LocalAddr(-2),
        Inst::Mcpy {
            dst: 2,
            src: 3,
            size: 8,
            align: 8,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..6,
        terminator: Terminator::Return(Some(5)),
    }];
    let mut f = func_with(insts, blocks);
    run(&mut f);
    assert!(
        matches!(
            f.insts[2],
            Inst::FpCast {
                kind: FpCastKind::FpBits,
                value: 0
            }
        ),
        "{:?}",
        f.insts
    );
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
        "{:?}",
        f.insts
    );
    assert!(
        !f.insts
            .iter()
            .any(|i| matches!(i, Inst::Mcpy { .. } | Inst::LocalAddr(_)))
    );
}

/// A double's bits moved through an integer slot and read back as a
/// double are the double.
#[test]
fn bits_moved_back_to_their_file_are_the_value() {
    let insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::F64,
        },
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::F64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::StoreLocal {
            disp: 0,
            off: -2,
            value: 2,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -2,
            kind: LoadKind::F64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..5,
        terminator: Terminator::Return(Some(4)),
    }];
    let mut f = func_with(insts, blocks);
    run(&mut f);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(0))),
        "{:?}",
        f.insts
    );
}

/// A constant stored at an FP kind and read back at that kind, in the
/// shape of `run_promotes_dominating_store_to_cross_block_load`.
fn constant_slot(store: StoreKind, load: LoadKind, f32_flag: bool) -> FunctionSsa {
    let insts = alloc::vec![
        Inst::Imm(0x3ff8_0000_0000_0000),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: store,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: load,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 2..3,
            terminator: Terminator::Return(Some(2)),
        },
    ];
    let mut f = func_with(insts, blocks);
    f.f32_values[0] = f32_flag;
    f
}

/// A constant stored at `F64`, or at `F32` with the single-precision flag,
/// is an FP store: the slot promotes and the return reads the constant.
#[test]
fn run_promotes_a_constant_stored_at_an_fp_kind() {
    for (store, load) in [
        (StoreKind::F64, LoadKind::F64),
        (StoreKind::F32, LoadKind::F32),
    ] {
        let mut f = constant_slot(store, load, true);
        run(&mut f);
        assert!(
            matches!(f.blocks[1].terminator, Terminator::Return(Some(0))),
            "{store:?}: {:?}",
            f.insts
        );
    }
    let mut f = constant_slot(StoreKind::F32, LoadKind::F32, false);
    run(&mut f);
    assert!(
        matches!(f.insts[1], Inst::StoreLocal { disp: 0, .. }),
        "an unflagged constant at F32 stays in memory: {:?}",
        f.insts
    );
}

/// A double slot written with a constant on one path and a converted
/// integer on the other promotes through a phi.
#[test]
fn run_promotes_a_double_slot_merging_a_constant_and_a_conversion() {
    let insts = alloc::vec![
        Inst::Imm(0), // v0: 0.0
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::F64,
            volatile: false,
            nsw: false,
        }, // v1
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        }, // v2
        Inst::FpCast {
            kind: FpCastKind::IntToFp,
            value: 2,
        }, // v3
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::F64,
            volatile: false,
            nsw: false,
        }, // v4
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::F64,
            volatile: false,
        }, // v5
    ];
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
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
            terminator: Terminator::Jmp(2),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 5..6,
            terminator: Terminator::Return(Some(5)),
        },
    ];
    let mut f = func_with(insts, blocks);
    run(&mut f);
    assert!(
        !f.insts.iter().any(|i| matches!(
            i,
            Inst::StoreLocal { disp: 0, .. } | Inst::LoadLocal { disp: 0, .. }
        )),
        "the slot promotes: {:?}",
        f.insts
    );
}

#[test]
fn run_leaves_address_taken_slot_in_memory() {
    // Slot -1's load sits past the `LocalAddr`; run must not touch it.
    let insts = alloc::vec![
        Inst::Imm(5),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LocalAddr(-1),
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..4,
        terminator: Terminator::Return(Some(3)),
    }];
    let (insts, blocks) = with_read_addresses(insts, blocks);
    let mut f = func_with(insts, blocks);
    run(&mut f);
    assert!(
        matches!(f.insts[1], Inst::StoreLocal { disp: 0, .. }),
        "address-taken slot's store must remain"
    );
    assert!(matches!(
        f.blocks[0].terminator,
        Terminator::Return(Some(3))
    ));
}

#[test]
fn run_promotes_address_free_slot_with_alloca_present() {
    // A non-zero `AllocaInit` marks a dynamic-sp function. Its
    // reserved slot rides sp, but the fixed locals and the
    // allocator spills stay frame-pointer-relative, so an
    // address-free slot still promotes. Slot -1 is stored then
    // loaded with `AllocaInit(-8)` present: the store neutralizes
    // and the load redirects to the stored value.
    let insts = alloc::vec![
        Inst::Imm(5),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::AllocaInit(-8),
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..4,
        terminator: Terminator::Return(Some(3)),
    }];
    let mut f = func_with(insts, blocks);
    let promoted = run(&mut f);
    assert!(
        promoted.contains(&-1),
        "address-free slot -1 must promote despite AllocaInit"
    );
    assert!(matches!(f.insts[1], Inst::Imm(0)), "store must neutralize");
    assert!(
        matches!(f.insts[2], Inst::AllocaInit(-8)),
        "AllocaInit marker must survive the rewrite"
    );
    assert!(matches!(
        f.blocks[0].terminator,
        Terminator::Return(Some(0))
    ));
}

/// `AllocaInit(off)` reserves slot `off` for the alloca bookkeeping, so
/// an access to it never promotes.
#[test]
fn run_keeps_the_reserved_alloca_slot_in_memory() {
    let insts = alloc::vec![
        Inst::AllocaInit(-8),
        Inst::Imm(5),
        Inst::StoreLocal {
            disp: 0,
            off: -8,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -8,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..4,
        terminator: Terminator::Return(Some(3)),
    }];
    let mut f = func_with(insts, blocks);
    assert!(run(&mut f).is_empty());
    assert!(matches!(f.insts[3], Inst::LoadLocal { off: -8, .. }));
    assert!(matches!(
        f.blocks[0].terminator,
        Terminator::Return(Some(3))
    ));
}

#[test]
fn run_sign_extends_signed_narrow_load() {
    // A signed char (I8) slot promotes: the load becomes an
    // `Extend` of the reaching value, reproducing the sign
    // extension a frame load performs. The store is neutralized.
    let insts = alloc::vec![
        Inst::Imm(300),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I8,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I8,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..3,
        terminator: Terminator::Return(Some(2)),
    }];
    let mut f = func_with(insts, blocks);
    run(&mut f);
    assert!(
        matches!(
            f.insts[2],
            Inst::Extend {
                value: 0,
                kind: LoadKind::I8,
                ..
            }
        ),
        "load should become Extend, got {:?}",
        f.insts[2]
    );
    assert!(matches!(f.insts[1], Inst::Imm(0)), "store neutralized");
}

/// The mark of a store states that the value fits the type of the store. A
/// slot that is read through a narrower type extends less of it, which the
/// value need not fit.
#[test]
fn a_marked_store_marks_an_extension_of_its_own_width() {
    let marked_as = |kind| {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I32,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I32,
                volatile: false,
                nsw: true,
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind,
                volatile: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }];
        let mut f = func_with(insts, blocks);
        run(&mut f);
        match f.insts[1] {
            Inst::Extend {
                value: 0,
                kind: k,
                nsw,
            } if k == kind => nsw,
            ref other => panic!("{other:?}"),
        }
    };
    assert!(marked_as(LoadKind::I32));
    assert!(!marked_as(LoadKind::I16));
    assert!(!marked_as(LoadKind::I8));
}

#[test]
fn run_masks_unsigned_narrow_load() {
    // An unsigned char (U8) slot promotes: the load becomes a mask
    // of the reaching store value, reproducing the zero-extension
    // a frame load would perform. The store is neutralized.
    let insts = alloc::vec![
        Inst::Imm(300),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I8,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::U8,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..3,
        terminator: Terminator::Return(Some(2)),
    }];
    let mut f = func_with(insts, blocks);
    run(&mut f);
    assert!(
        matches!(
            f.insts[2],
            Inst::BinopI {
                op: BinOp::And,
                lhs: 0,
                rhs_imm: 0xff,
            }
        ),
        "load should become `value & 0xff`, got {:?}",
        f.insts[2]
    );
    assert!(matches!(f.insts[1], Inst::Imm(0)), "store neutralized");
}

#[test]
fn run_promotes_disjoint_mixed_width_reused_slot() {
    // Slot -1 is reused for two disjoint-lifetime variables of
    // different widths: an I64 in block 0, then an I32 constant in
    // block 1. The uniform-width narrow path rejects the slot, but
    // each load has a single reaching store of matching width, so
    // both lifetimes promote. This is the frame-packing shape that
    // left an `"i"` inline-asm constant operand a `LoadLocal`.
    let insts = alloc::vec![
        Inst::Imm(7),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::Imm(2307),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::I32,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I32,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..6,
            terminator: Terminator::Return(Some(5)),
        },
    ];
    let mut f = func_with(insts, blocks);
    let promoted = run(&mut f);
    assert!(
        promoted.contains(&-1),
        "mixed-width reused slot must promote"
    );
    // The I32 constant load folds straight to its Imm (fits I32),
    // so the return reads the constant, not a frame load.
    assert!(matches!(
        f.blocks[1].terminator,
        Terminator::Return(Some(3))
    ));
    assert!(matches!(f.insts[4], Inst::Imm(0)), "I32 store neutralized");
    assert!(matches!(f.insts[1], Inst::Imm(0)), "I64 store neutralized");
}

#[test]
fn run_keeps_wide_load_of_narrow_store_in_memory() {
    // Slot -1 is stored as I32 then read as I64 -- a type-pun
    // reading bytes the narrow store never wrote. Promoting it
    // would fabricate the high bytes, so the slot stays
    // frame-resident.
    let insts = alloc::vec![
        Inst::Imm(5),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I32,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..3,
        terminator: Terminator::Return(Some(2)),
    }];
    let mut f = func_with(insts, blocks);
    run(&mut f);
    assert!(
        matches!(f.insts[1], Inst::StoreLocal { disp: 0, .. }),
        "narrow store must remain"
    );
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
        "wide load must remain in memory"
    );
}

#[test]
fn phi_placement_at_diamond_join() {
    // Slot -1 assigned in both arms of a diamond; the join (3)
    // needs a phi.
    let insts = alloc::vec![
        Inst::Imm(0), // block 0 cond
        Inst::Imm(1), // block 1
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::Imm(2), // block 2
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        }, // block 3
    ];
    let blocks = alloc::vec![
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
            inst_range: 1..3,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..5,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 5..6,
            terminator: Terminator::Return(Some(5)),
        },
    ];
    let f = func_with(insts, blocks);
    let promotable = address_free_slots(&f);
    assert!(promotable.contains(&-1));
    let idom = dominators(&f);
    let df = dominance_frontiers(&f, &idom);
    let live = slot_live_in_sets(
        &f,
        &promotable,
        &SlotEscape::new(&f, &promotable),
        &BTreeSet::new(),
    );
    let phis = phi_placement(&f, &promotable, &df, &live);
    assert_eq!(phis.get(&-1), Some(&BTreeSet::from([3])));
}

#[test]
fn insert_phis_prepends_phi_per_slot_at_join_and_remaps_ids() {
    // Diamond: 0 -> {1, 2} -> 3. Slot -1 is stored in both
    // arms; insert_phis must prepend an Inst::Phi at block 3
    // and remap every existing ValueId in 3 to its post-phi
    // index. The phi starts with an empty `incoming` list (the
    // renamer fills it).
    let insts = alloc::vec![
        // block 0
        Inst::Imm(0),
        // block 1
        Inst::Imm(1),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        // block 2
        Inst::Imm(2),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        // block 3
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![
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
            inst_range: 1..3,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..5,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 5..6,
            terminator: Terminator::Return(Some(5)),
        },
    ];
    let mut f = func_with(insts, blocks);
    let promotable = BTreeSet::from([-1i64]);
    let idom = dominators(&f);
    let df = dominance_frontiers(&f, &idom);
    let live = slot_live_in_sets(
        &f,
        &promotable,
        &SlotEscape::new(&f, &promotable),
        &BTreeSet::new(),
    );
    let phi_blocks = phi_placement(&f, &promotable, &df, &live);
    let mut slot_kind = alloc::collections::BTreeMap::new();
    slot_kind.insert(-1i64, LoadKind::I64);
    let phi_id_at = insert_phis(&mut f, &phi_blocks, &slot_kind);

    // Block 3 grew by one phi at the head; the LoadLocal that
    // used to sit at id 5 now sits at id 6 inside the expanded
    // 5..7 range. The phi for slot -1 in block 3 is at id 5.
    assert_eq!(f.blocks[3].inst_range, 5..7);
    let phi_id = *phi_id_at
        .get(&(3 as BlockId, -1i64))
        .expect("phi for (block 3, slot -1) must be recorded");
    assert_eq!(phi_id, 5);
    match &f.insts[5] {
        Inst::Phi { incoming, kind } => {
            assert!(incoming.is_empty(), "phi starts with empty incoming");
            assert_eq!(*kind, LoadKind::I64);
        }
        other => panic!("expected Inst::Phi at id 5, got {other:?}"),
    }
    // The LoadLocal slid forward by one phi.
    match &f.insts[6] {
        Inst::LoadLocal {
            disp: 0, off, kind, ..
        } => {
            assert_eq!(*off, -1);
            assert_eq!(*kind, LoadKind::I64);
        }
        other => panic!("expected LoadLocal at id 6, got {other:?}"),
    }
    // Predecessor blocks gained no phis; their ranges held.
    assert_eq!(f.blocks[0].inst_range, 0..1);
    assert_eq!(f.blocks[1].inst_range, 1..3);
    assert_eq!(f.blocks[2].inst_range, 3..5);
    // The StoreLocal value operands in blocks 1 and 2 still
    // point at their Imm definitions, remapped through
    // value_remap (which is identity here since no phi sits at
    // their block heads).
    match &f.insts[2] {
        Inst::StoreLocal { disp: 0, value, .. } => assert_eq!(*value, 1),
        other => panic!("expected StoreLocal at id 2, got {other:?}"),
    }
    match &f.insts[4] {
        Inst::StoreLocal { disp: 0, value, .. } => assert_eq!(*value, 3),
        other => panic!("expected StoreLocal at id 4, got {other:?}"),
    }
    // The Return terminator's value operand was at old id 5;
    // value_remap shifts it to 6 (the same shift the LoadLocal
    // took).
    match f.blocks[3].terminator {
        Terminator::Return(Some(v)) => assert_eq!(v, 6),
        ref other => panic!("expected Return at block 3, got {other:?}"),
    }
}

/// `insert_phis` renumbers every value when it prepends phis. The
/// cross-TU relocation tables key on value-ids, so they must be
/// remapped too -- otherwise the linker patches the wrong
/// instruction and an extern symbol resolves to unrelated data.
#[test]
fn insert_phis_remaps_extern_reloc_value_ids() {
    // Same diamond as above, with an `ImmData` in block 3 that
    // carries an extern data relocation. The phi prepended at
    // block 3's head shifts the LoadLocal from id 5 to 6 and the
    // ImmData from id 6 to 7; the extern ref must follow to 7.
    let insts = alloc::vec![
        Inst::Imm(0),
        Inst::Imm(1),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::Imm(2),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::ImmData(0),
    ];
    let blocks = alloc::vec![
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
            inst_range: 1..3,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..5,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 5..7,
            terminator: Terminator::Return(Some(6)),
        },
    ];
    let mut f = func_with(insts, blocks);
    // Extern data reloc on the ImmData at id 6 (parser symbol 42).
    f.extern_imm_data_refs = alloc::vec![(6, 42)].into();
    // The other three tables move the same way. An entry past the
    // tape names nothing and is dropped.
    f.extern_call_refs = alloc::vec![(6, 43), (9, 40)].into();
    f.extern_imm_code_refs = alloc::vec![(6, 44)].into();
    f.extern_tls_refs = alloc::vec![(6, 45)].into();
    let promotable = BTreeSet::from([-1i64]);
    let idom = dominators(&f);
    let df = dominance_frontiers(&f, &idom);
    let live = slot_live_in_sets(
        &f,
        &promotable,
        &SlotEscape::new(&f, &promotable),
        &BTreeSet::new(),
    );
    let phi_blocks = phi_placement(&f, &promotable, &df, &live);
    let mut slot_kind = alloc::collections::BTreeMap::new();
    slot_kind.insert(-1i64, LoadKind::I64);
    insert_phis(&mut f, &phi_blocks, &slot_kind);
    // The ImmData slid from id 6 to id 7 behind the prepended phi.
    assert!(
        matches!(f.insts[7], Inst::ImmData(0)),
        "ImmData should sit at id 7 after the phi prepend, got {:?}",
        f.insts[7]
    );
    assert_eq!(
        f.extern_imm_data_refs,
        alloc::vec![(7, 42)],
        "extern data reloc value-id must remap with the renumbering",
    );
    assert_eq!(f.extern_call_refs, alloc::vec![(7, 43)]);
    assert_eq!(f.extern_imm_code_refs, alloc::vec![(7, 44)]);
    assert_eq!(f.extern_tls_refs, alloc::vec![(7, 45)]);
}

#[test]
#[cfg(feature = "std")]
fn run_under_phi_promote_fills_phi_incoming_at_join() {
    // Diamond: 0 -> {1, 2} -> 3.
    // Slot -1: stored in both arms with distinct values.
    // The join load reads the merged value through the phi.
    // The rename fills the phi's `incoming` with one
    // (pred, value) entry per CFG edge.
    let insts = alloc::vec![
        // block 0: id 0
        Inst::Imm(0),
        // block 1: ids 1..3
        Inst::Imm(11),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        // block 2: ids 3..5
        Inst::Imm(22),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        // block 3: id 5
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![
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
            inst_range: 1..3,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..5,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 5..6,
            terminator: Terminator::Return(Some(5)),
        },
    ];
    let mut f = func_with(insts, blocks);
    let promoted = with_phi_promote_override(true, || run(&mut f));
    assert!(
        promoted.contains(&-1),
        "phi-promoted slot must appear in the returned list"
    );
    // The phi sits at the head of block 3. Find it and verify
    // its incoming records both predecessors with the right
    // reaching values.
    let phi_id = f.blocks[3].inst_range.start as usize;
    match &f.insts[phi_id] {
        Inst::Phi { incoming, kind } => {
            assert_eq!(*kind, LoadKind::I64);
            assert_eq!(
                incoming.len(),
                2,
                "diamond join phi must have two incoming entries"
            );
            let from_1 = incoming.iter().find(|(b, _)| *b == 1);
            let from_2 = incoming.iter().find(|(b, _)| *b == 2);
            let (_, v1) = from_1.expect("phi.incoming missing block 1 edge");
            let (_, v2) = from_2.expect("phi.incoming missing block 2 edge");
            // Block 1 stored Imm(11) (originally at id 1).
            // Block 2 stored Imm(22) (originally at id 3).
            // After insert_phis shifts by one phi at block 3,
            // those Imm definitions sit at the same ids since
            // no phi was prepended at blocks 1 / 2.
            match &f.insts[*v1 as usize] {
                Inst::Imm(11) => {}
                other => panic!("incoming from block 1 should be Imm(11), got {other:?}"),
            }
            match &f.insts[*v2 as usize] {
                Inst::Imm(22) => {}
                other => panic!("incoming from block 2 should be Imm(22), got {other:?}"),
            }
        }
        other => panic!("expected Inst::Phi at block 3 head, got {other:?}"),
    }
    // The block-1 / block-2 StoreLocals were redirected to the
    // stored value and then neutralized to Imm(0); without this
    // neutralization each predecessor would still emit a store
    // to the c5 frame slot. After insert_phis the StoreLocals
    // sit at the same positions (no phi was prepended at blocks
    // 1 / 2) so the original ids 2 and 4 are still where to look.
    match &f.insts[2] {
        Inst::Imm(0) => {}
        other => panic!("block 1 StoreLocal should be neutralized to Imm(0), got {other:?}"),
    }
    match &f.insts[4] {
        Inst::Imm(0) => {}
        other => panic!("block 2 StoreLocal should be neutralized to Imm(0), got {other:?}"),
    }
    // The block-3 LoadLocal got its operand redirected to the
    // phi value. The instruction itself stays in place as a
    // dead-pure pure load that the emit's is_dead_pure check
    // drops; what matters here is that the Return's value
    // operand now points at the phi (id 5) rather than at the
    // LoadLocal (id 6).
    let phi_id_u32 = phi_id as u32;
    match f.blocks[3].terminator {
        Terminator::Return(Some(v)) => assert_eq!(
            v, phi_id_u32,
            "Return's operand should be redirected from the LoadLocal to the phi"
        ),
        ref other => panic!("expected Return at block 3, got {other:?}"),
    }
}

/// `int f(int c){ int x; if(c) x=7; return x; }` with `x` at `slot`,
/// stored on the taken arm only.
fn stored_on_one_arm(slot: i64) -> FunctionSsa {
    let insts = alloc::vec![
        Inst::Imm(0), // block 0: cond
        Inst::Imm(7), // block 1
        Inst::StoreLocal {
            disp: 0,
            off: slot,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: slot,
            kind: LoadKind::I64,
            volatile: false,
        }, // block 2
    ];
    let blocks = alloc::vec![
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
            inst_range: 1..3,
            terminator: Terminator::Jmp(2),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..4,
            terminator: Terminator::Return(Some(3)),
        },
    ];
    func_with(insts, blocks)
}

#[test]
#[cfg(feature = "std")]
fn a_local_stored_on_one_arm_merges_an_undefined_value() {
    // The edge from block 0 carries no store: the phi takes an
    // `Inst::Undef` the entry block defines, and the slot leaves memory.
    let mut f = stored_on_one_arm(-1);
    let promoted = with_phi_promote_override(true, || run(&mut f));
    assert_eq!(promoted, alloc::vec![-1]);
    let Terminator::Return(Some(r)) = f.blocks[2].terminator else {
        panic!("block 2 returns");
    };
    let Inst::Phi { incoming, .. } = &f.insts[r as usize] else {
        panic!("the return reads the phi: {:?}", f.insts[r as usize]);
    };
    let from = |b: BlockId| incoming.iter().find(|(p, _)| *p == b).unwrap().1;
    assert!(matches!(f.insts[from(1) as usize], Inst::Imm(7)));
    assert!(matches!(f.insts[from(0) as usize], Inst::Undef));
    assert!(f.blocks[0].inst_range.contains(&from(0)));
    assert!(
        !f.insts.iter().any(|i| matches!(
            i,
            Inst::LoadLocal { disp: 0, .. } | Inst::StoreLocal { disp: 0, .. }
        )),
        "{:?}",
        f.insts
    );
    assert!(super::super::verify::check(&f).is_ok());
}

#[test]
fn a_parameter_cell_or_a_filled_local_read_on_an_unstored_path_stays_in_memory() {
    // A parameter cell holds its argument at the entry, and a call's
    // result temporary the call's result: neither is undefined there.
    let mut param = stored_on_one_arm(2);
    assert!(run(&mut param).is_empty());
    let mut result = stored_on_one_arm(-1);
    result.insts.push(Inst::CallExt {
        binding_idx: 0,
        call: CallOperands {
            args: Vec::new(),
            fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            low_word_args: 0,
            arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
            fp_return: false,
            arg_aggs: Default::default(),
            ret_agg: None,
            ret_slot_local: -1,
            ..Default::default()
        }
        .into(),
    });
    result
        .inst_src
        .push(crate::badc_codegen::ir::InstSrc::default());
    result.f32_values.push(false);
    result.blocks[2].inst_range = 3..5;
    assert!(run(&mut result).is_empty());
    for f in [&param, &result] {
        assert!(
            f.insts
                .iter()
                .any(|i| matches!(i, Inst::LoadLocal { disp: 0, .. }))
        );
        assert!(
            !f.insts
                .iter()
                .any(|i| matches!(i, Inst::Undef | Inst::Phi { .. }))
        );
    }
}

#[test]
fn a_load_no_store_reaches_becomes_undefined_and_zero_where_read() {
    // `int x = x;`: the load reads nothing stored, so it becomes the
    // indeterminate value in place; the store forwards it to the
    // return, which reads it as the zero the allocation places.
    let insts = alloc::vec![
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..3,
        terminator: Terminator::Return(Some(2)),
    }];
    let mut f = func_with(insts, blocks);
    assert_eq!(run(&mut f), alloc::vec![-1]);
    assert!(matches!(f.insts[0], Inst::Undef));
    assert!(matches!(
        f.blocks[0].terminator,
        Terminator::Return(Some(0))
    ));
    zero_read_undefs(&mut f);
    assert!(matches!(f.insts[0], Inst::Imm(0)));
}

/// A stored vector with one lane written has a value in the other. An insert
/// that writes the other lane replaces the undefined vector below only where
/// something reads that insert.
#[test]
fn an_undefined_vector_below_an_unread_insert_is_zero() {
    let below_stored = |stored: ValueId| {
        let insert = |vec, off| Inst::VecInsert {
            vec,
            value: 0,
            off,
            kind: StoreKind::I64,
            bytes: 16,
        };
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::Undef,
            insert(1, 0),
            insert(2, 8),
            Inst::Store {
                addr: 0,
                disp: 0,
                value: stored,
                kind: StoreKind::V128,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ];
        let blocks = alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..5,
            terminator: Terminator::Return(None),
        }];
        let mut f = func_with(insts, blocks);
        zero_read_undefs(&mut f);
        f.insts[1].clone()
    };
    assert!(matches!(below_stored(2), Inst::Imm(0)));
    assert!(matches!(below_stored(3), Inst::Undef));
}

#[test]
#[cfg(feature = "std")]
fn an_undefined_phi_income_stays_undefined() {
    // Only the phi reads the entry's `Undef`: no instruction needs a
    // value for it.
    let mut f = stored_on_one_arm(-1);
    with_phi_promote_override(true, || run(&mut f));
    let undefs = |f: &FunctionSsa| f.insts.iter().filter(|i| matches!(i, Inst::Undef)).count();
    assert_eq!(undefs(&f), 1);
    zero_read_undefs(&mut f);
    assert_eq!(undefs(&f), 1);
}

#[test]
fn predecessors_invert_terminator_successors() {
    // Block 0 conditionally branches to 1 (target) / 2
    // (fall-through); both jump to 3.
    let blocks = alloc::vec![
        empty_block(Terminator::Bz {
            cond: NO_VALUE,
            target: 1,
            fall_through: 2,
        }),
        empty_block(Terminator::Jmp(3)),
        empty_block(Terminator::Jmp(3)),
        empty_block(Terminator::Return(None)),
    ];
    let f = func_with(Vec::new(), blocks);
    let preds = predecessors(&f);
    assert_eq!(preds[0], Vec::<BlockId>::new());
    assert_eq!(preds[1], alloc::vec![0]);
    assert_eq!(preds[2], alloc::vec![0]);
    assert_eq!(preds[3], alloc::vec![1, 2]);
}

#[test]
fn predecessor_lists_ascend_and_keep_an_edges_repeats() {
    // Block 2 branches to 1 both ways; blocks 0 and 3 jump to 1.
    let blocks = alloc::vec![
        empty_block(Terminator::Jmp(1)),
        empty_block(Terminator::Return(None)),
        empty_block(Terminator::Bnz {
            cond: NO_VALUE,
            target: 1,
            fall_through: 1,
        }),
        empty_block(Terminator::Jmp(1)),
    ];
    let f = func_with(Vec::new(), blocks);
    let graph = SuccGraph::new(&f);
    assert_eq!(graph.preds()[1], alloc::vec![0, 2, 2, 3]);
}

/// Loop-head dom-tree children where the body has multiple
/// StoreLocals to the same slot must each see the loop-head phi
/// as the reaching def, not an intra-body intermediate. The
/// previous forward-walk of `Frame::Restore` left the slot's
/// `current` at the body's second-to-last store value, so the
/// loop-exit sibling inherited that intermediate.
///
/// CFG:
///   b0 (entry): store slot=-1 = imm(0); Jmp b1
///   b1 (loop head): phi(slot=-1); Bz cond -> b3 (exit) / b2 (body)
///   b2 (body): store slot=-1 = imm(7); store slot=-1 = imm(9); Jmp b1
///   b3 (exit): load slot=-1; Return(load)
///
/// b2 and b3 are both dom-tree children of b1. After mem2reg
/// the load in b3 must redirect to the phi at b1's head; the
/// forward-walk bug routed it to the imm(7) intermediate.
#[test]
fn loop_exit_sees_loop_head_phi_not_body_intermediate() {
    let insts = alloc::vec![
        // b0
        Inst::Imm(0), // v0
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        }, // v1
        // b1: condition operand (placeholder; the body emits a
        // constant so the branch is deterministic; not subject
        // to constfold here since this test runs mem2reg only).
        Inst::Imm(1), // v2
        // b2: store -1 = imm(7); store -1 = imm(9)
        Inst::Imm(7), // v3
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        }, // v4
        Inst::Imm(9), // v5
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 5,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        }, // v6
        // b3: load -1
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        }, // v7
    ];
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 2..3,
            terminator: Terminator::Bz {
                cond: 2,
                target: 3,
                fall_through: 2,
            },
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..7,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 7..8,
            terminator: Terminator::Return(Some(7)),
        },
    ];
    let mut f = func_with(insts, blocks);
    with_phi_promote_override(true, || {
        let _ = run(&mut f);
    });
    // mem2reg renumbers insts when it inserts phis at block
    // heads, so the loop-head phi can land at any id. The
    // post-condition: the Return operand must resolve to an
    // `Inst::Phi` (the loop-head merge for slot -1). Under the
    // pre-fix forward-walk of Frame::Restore, the operand
    // landed at one of the body's `Inst::Imm` intermediates
    // (imm(7) or imm(9)), never an `Inst::Phi`.
    let Terminator::Return(Some(ret_v)) = f.blocks.last().unwrap().terminator else {
        panic!("expected Return terminator on the last block");
    };
    assert!(
        matches!(f.insts[ret_v as usize], Inst::Phi { .. }),
        "loop-exit Return must reach the loop-head phi for \
         slot -1; instead got v{ret_v} = {:?}",
        f.insts[ret_v as usize],
    );
}

/// A chain of diamonds, each storing a slot of its own in both arms
/// and loading it at the join, and one slot stored at the entry and
/// loaded at every join. The sets hold a member or two a block, so past
/// the row limit they are lists, which answer as the rows do. Where the
/// last join loads every slot and nothing stores them, each is live
/// through every block: the lists would hold more than the rows, and
/// the rows stand.
#[test]
fn sparse_slot_liveness_is_lists_that_answer_as_the_rows_do() {
    const K: usize = 64;
    let (load, store) = (
        |off: i64| Inst::LoadLocal {
            disp: 0,
            off,
            kind: LoadKind::I64,
            volatile: false,
        },
        |off: i64| Inst::StoreLocal {
            off,
            disp: 0,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
    );
    for scoped in [true, false] {
        let mut insts = alloc::vec![Inst::Imm(1), store(-1)];
        let mut blocks: Vec<Block> = Vec::new();
        for d in 0..K {
            let (head, own) = ((4 * d) as BlockId, -(d as i64) - 2);
            let at = insts.len() as u32;
            let lead = if d == 0 { 0 } else { at };
            blocks.push(Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: lead..at,
                terminator: Terminator::Bz {
                    cond: 0,
                    target: head + 1,
                    fall_through: head + 2,
                },
            });
            for _ in 0..2 {
                insts.push(store(if scoped { own } else { -1 }));
                let at = insts.len() as u32;
                blocks.push(Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: at - 1..at,
                    terminator: Terminator::Jmp(head + 3),
                });
            }
            let at = insts.len() as u32;
            let last = d + 1 == K;
            if scoped {
                insts.push(load(own));
            } else if last {
                insts.extend((2..=K as i64 + 1).map(|s| load(-s)));
            }
            insts.push(load(-1));
            blocks.push(Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: at..insts.len() as u32,
                terminator: match last {
                    true => Terminator::Return(Some(at)),
                    false => Terminator::Jmp(head + 4),
                },
            });
        }
        let f = func_with(insts, blocks);
        let promotable: BTreeSet<i64> = (1..=K as i64 + 1).map(|s| -s).collect();
        let escape = SlotEscape::new(&f, &promotable);
        let rows = slot_live_in_sets_within(&f, &promotable, &escape, &promotable, usize::MAX);
        let sought = slot_live_in_sets_within(&f, &promotable, &escape, &promotable, 0);
        assert!(matches!(rows.sets, LiveInSets::Rows { .. }));
        assert_eq!(matches!(sought.sets, LiveInSets::Lists(_)), scoped);
        for b in 0..f.blocks.len() as BlockId {
            for &slot in &promotable {
                assert_eq!(
                    rows.contains(b, slot),
                    sought.contains(b, slot),
                    "block {b}, slot {slot}"
                );
            }
        }
        if let LiveInSets::Lists(lists) = &sought.sets {
            let members: usize = lists.iter().map(Vec::len).sum();
            assert!(members <= 2 * f.blocks.len(), "{members} members");
        }
    }
}

/// A chain of diamonds, each storing a slot of its own in one arm and
/// loading it at the join: the slot is read on a path no store reaches,
/// as a structure returned with a member set on one path only is. Each
/// slot's lists stop at its own diamond, where its stores may reach, so
/// they hold a few members a diamond rather than one a block before it.
/// They are a part of the rows, and phis go where the rows place them.
#[test]
fn slot_liveness_stops_where_no_store_reaches() {
    const K: usize = 64;
    let mut insts = alloc::vec![Inst::Imm(1)];
    let mut blocks: Vec<Block> = Vec::new();
    for d in 0..K {
        let (head, own) = ((3 * d) as BlockId, -(d as i64) - 1);
        let at = insts.len() as u32;
        let block = |range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        };
        let (cond, fall_through) = (0, head + 2);
        blocks.push(block(
            at..at,
            Terminator::Bz {
                cond,
                target: head + 1,
                fall_through,
            },
        ));
        insts.push(Inst::StoreLocal {
            off: own,
            disp: 0,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        });
        blocks.push(block(at..at + 1, Terminator::Jmp(head + 2)));
        insts.push(Inst::LoadLocal {
            disp: 0,
            off: own,
            kind: LoadKind::I64,
            volatile: false,
        });
        let last = d + 1 == K;
        blocks.push(block(
            at + 1..at + 2,
            match last {
                true => Terminator::Return(Some(at + 1)),
                false => Terminator::Jmp(head + 3),
            },
        ));
    }
    let f = func_with(insts, blocks);
    let promotable: BTreeSet<i64> = (1..=K as i64).map(|s| -s).collect();
    let escape = SlotEscape::new(&f, &promotable);
    let none = BTreeSet::new();
    let rows = slot_live_in_sets_within(&f, &promotable, &escape, &none, usize::MAX);
    let sought = slot_live_in_sets_within(&f, &promotable, &escape, &none, 0);
    let LiveInSets::Lists(lists) = &sought.sets else {
        panic!("the sets are rows");
    };
    let members: usize = lists.iter().map(Vec::len).sum();
    assert!(members <= 2 * K, "{members} members over {K} diamonds");
    for b in 0..f.blocks.len() as BlockId {
        for &slot in &promotable {
            assert!(rows.contains(b, slot) || !sought.contains(b, slot));
        }
    }
    let df = dominance_frontiers(&f, &dominators(&f));
    assert_eq!(
        phi_placement(&f, &promotable, &df, &rows),
        phi_placement(&f, &promotable, &df, &sought)
    );
}

/// The iterative scheme of Cooper, Harvey and Kennedy, the reference
/// [`dominators_of`] is checked against.
fn dominators_by_iteration(graph: &SuccGraph) -> Vec<BlockId> {
    let n = graph.offsets.len() - 1;
    let mut idom = alloc::vec![NO_BLOCK; n];
    if n == 0 {
        return idom;
    }
    let po = graph.postorder();
    // Postorder number per block; entry has the highest number.
    let mut po_num = alloc::vec![usize::MAX; n];
    for (i, &b) in po.iter().enumerate() {
        po_num[b as usize] = i;
    }
    idom[0] = 0;
    // Reverse postorder, entry first.
    let rpo: Vec<BlockId> = po.iter().rev().copied().collect();
    let mut changed = true;
    while changed {
        changed = false;
        for &b in &rpo {
            if b == 0 || po_num[b as usize] == usize::MAX {
                continue;
            }
            let mut new_idom = NO_BLOCK;
            for &p in graph.preds_of(b) {
                if idom[p as usize] == NO_BLOCK {
                    continue;
                }
                new_idom = if new_idom == NO_BLOCK {
                    p
                } else {
                    intersect(p, new_idom, &idom, &po_num)
                };
            }
            if new_idom != NO_BLOCK && idom[b as usize] != new_idom {
                idom[b as usize] = new_idom;
                changed = true;
            }
        }
    }
    idom
}

/// The tests that time a pass against a larger input; the test runner
/// runs them apart from the rest, one at a time.
mod scaling {
    use super::*;

    /// A chain of blocks, every other one jumping to the last: a switch of
    /// ranges tested in turn, each body leaving for the block after it. The
    /// merge's dominator is the first block, and each body's is a block of
    /// the chain; eight times the blocks take under 24 times the thread CPU
    /// time, where the walk up the tree for each of the merge's
    /// predecessors took 64.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn dominators_of_a_chain_into_one_merge_take_linear_time() {
        use crate::c5::tests::thread_cpu_time;
        let chain = |n: usize| {
            let edges = (0..n).map(|b| match b {
                b if b + 1 == n => Vec::new(),
                b if b % 2 == 0 => {
                    alloc::vec![(b + 1) as BlockId, ((b + 2).min(n - 1)) as BlockId]
                }
                _ => alloc::vec![(n - 1) as BlockId],
            });
            SuccGraph::from_edges(edges.collect::<Vec<_>>().into_iter())
        };
        let (small, large) = (chain(20_000), chain(160_000));
        let cost = |g: &SuccGraph, reps: u32| {
            let start = thread_cpu_time();
            for _ in 0..reps {
                assert_eq!(dominators_of(g)[g.offsets.len() - 2], 0);
            }
            thread_cpu_time() - start
        };
        let growth = crate::c5::tests::cpu_growth((8, 8), || cost(&small, 8), || cost(&large, 1));
        assert!(
            growth < 24.0,
            "8x the blocks took {growth:.1}x the CPU time"
        );
    }
}

/// Random flow graphs of up to 24 blocks, some with blocks the entry
/// does not reach, and a chain of blocks that all jump to one: the
/// dominators agree with the iterative scheme's on each.
#[test]
fn dominators_agree_with_the_iterative_scheme() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound as u64) as usize
    };
    for round in 0..4000 {
        let n = 1 + next(24);
        let edges = (0..n).map(|_| {
            let fan = next(4);
            (0..fan).map(|_| next(n) as BlockId).collect::<Vec<_>>()
        });
        let graph = SuccGraph::from_edges(edges.collect::<Vec<_>>().into_iter());
        assert_eq!(
            dominators_of(&graph),
            dominators_by_iteration(&graph),
            "round {round}"
        );
    }
    const N: usize = 3000;
    let chain = (0..N).map(|b| match b {
        b if b + 1 == N => Vec::new(),
        b if b % 2 == 0 => alloc::vec![(b + 1) as BlockId, ((b + 2).min(N - 1)) as BlockId],
        _ => alloc::vec![(N - 1) as BlockId],
    });
    let graph = SuccGraph::from_edges(chain.collect::<Vec<_>>().into_iter());
    assert_eq!(dominators_of(&graph), dominators_by_iteration(&graph));
}

/// Live-in dataflow over a CFG whose block indices run opposite to
/// the control flow: block 0 jumps to the highest index, which
/// falls through down to block 1, where the slot is loaded. Every
/// edge therefore runs from a higher index to a lower one, so a
/// descending-index sweep advances the analysis by one block per
/// pass and needs as many passes as there are blocks. The slot is
/// live in at every block on the chain and the entry.
#[test]
fn slot_live_in_converges_on_reverse_block_layout() {
    const N: usize = 512;
    let insts = alloc::vec![Inst::LoadLocal {
        disp: 0,
        off: -1,
        kind: LoadKind::I64,
        volatile: false,
    }];
    // b0 -> b(N-1) -> b(N-2) -> ... -> b1, with the load in b1.
    let mut blocks = alloc::vec![empty_block(Terminator::Jmp((N - 1) as BlockId))];
    blocks.push(Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..1,
        terminator: Terminator::Return(Some(0)),
    });
    for b in 2..N {
        blocks.push(empty_block(Terminator::Jmp((b - 1) as BlockId)));
    }
    let f = func_with(insts, blocks);
    let promotable = BTreeSet::from([-1i64]);
    let live = slot_live_in_sets(
        &f,
        &promotable,
        &SlotEscape::new(&f, &promotable),
        &BTreeSet::new(),
    );
    for b in 0..N {
        assert!(
            live.contains(b as BlockId, -1),
            "slot -1 must be live in at block {b}"
        );
    }
    // A slot live in at the entry is read before any definition: the
    // load becomes the indeterminate value.
    let mut f = f;
    assert_eq!(run(&mut f), alloc::vec![-1]);
    assert!(matches!(f.insts[0], Inst::Undef));
}
#[test]
fn run_promotes_the_loads_before_the_address_is_taken() {
    // Slot -1 is stored, loaded, then has its address taken and is
    // loaded again. The first load reads the reaching store; the
    // store and the second load stay in memory, and the slot keeps
    // its frame location.
    let insts = alloc::vec![
        Inst::Imm(5),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::LocalAddr(-1),
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::Binop {
            op: BinOp::Add,
            lhs: 2,
            rhs: 4,
        },
    ];
    let blocks = alloc::vec![Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: 0..6,
        terminator: Terminator::Return(Some(5)),
    }];
    let (insts, blocks) = with_read_addresses(insts, blocks);
    let mut f = func_with(insts, blocks);
    let promoted = run(&mut f);
    assert!(
        promoted.is_empty(),
        "the stores stay, so no frame location is dropped"
    );
    assert!(matches!(
        f.insts[1],
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    assert!(matches!(
        f.insts[4],
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    assert!(
        matches!(f.insts[5], Inst::Binop { lhs: 0, rhs: 4, .. }),
        "the load before the LocalAddr reads the stored value, the one after reads memory: {:?}",
        f.insts[5]
    );
}

#[test]
fn address_taken_in_a_loop_body_reaches_the_load_above_it() {
    // 0 -> 1, 1 -> {1, 2}. Slot -1 is stored in block 0 and loaded
    // at the head of block 1, which takes its address further down
    // and loops. The back edge carries the escaped state to the
    // block's entry, so the load reads memory on every iteration.
    let insts = alloc::vec![
        Inst::Imm(5),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::LocalAddr(-1),
    ];
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 2..4,
            terminator: Terminator::Bnz {
                cond: 2,
                target: 1,
                fall_through: 2,
            },
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 4..4,
            terminator: Terminator::Return(Some(2)),
        },
    ];
    let (insts, blocks) = with_read_addresses(insts, blocks);
    let mut f = func_with(insts, blocks);
    assert!(run(&mut f).is_empty());
    assert!(matches!(
        f.insts[1],
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    assert!(matches!(
        f.insts[2],
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    assert!(matches!(
        f.blocks[1].terminator,
        Terminator::Bnz { cond: 2, .. }
    ));
    assert!(matches!(
        f.blocks[2].terminator,
        Terminator::Return(Some(2))
    ));
}

#[test]
fn escaped_slot_join_load_reads_the_phi_and_keeps_the_stores() {
    // Diamond 0 -> {1, 2} -> 3. Slot -1 is stored in both arms and
    // loaded at the join before its address is taken there. The
    // join load reads a phi of the two stores; both stores and the
    // load past the LocalAddr stay.
    let insts = alloc::vec![
        // block 0: id 0
        Inst::Imm(0),
        // block 1: ids 1..3
        Inst::Imm(11),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        // block 2: ids 3..5
        Inst::Imm(22),
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        // block 3: ids 5..9
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::LocalAddr(-1),
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::Binop {
            op: BinOp::Add,
            lhs: 5,
            rhs: 7,
        },
    ];
    let blocks = alloc::vec![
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
            inst_range: 1..3,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..5,
            terminator: Terminator::Jmp(3),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 5..9,
            terminator: Terminator::Return(Some(8)),
        },
    ];
    let (insts, blocks) = with_read_addresses(insts, blocks);
    let mut f = func_with(insts, blocks);
    let promoted = with_phi_promote_override(true, || run(&mut f));
    assert!(
        promoted.is_empty(),
        "the stores stay, so no frame location is dropped"
    );
    assert!(matches!(
        f.insts[2],
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    assert!(matches!(
        f.insts[4],
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    // One phi is prepended at block 3; the ids there shift by one.
    let phi_id = f.blocks[3].inst_range.start;
    match &f.insts[phi_id as usize] {
        Inst::Phi { incoming, .. } => {
            let from = |b: BlockId| incoming.iter().find(|(p, _)| *p == b).map(|(_, v)| *v);
            assert!(matches!(
                from(1).map(|v| &f.insts[v as usize]),
                Some(Inst::Imm(11))
            ));
            assert!(matches!(
                from(2).map(|v| &f.insts[v as usize]),
                Some(Inst::Imm(22))
            ));
        }
        other => panic!("expected a phi at the head of block 3, got {other:?}"),
    }
    assert!(matches!(f.insts[7], Inst::LocalAddr(-1)));
    assert!(matches!(
        f.insts[8],
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    assert!(
        matches!(&f.insts[9], Inst::Binop { lhs, rhs: 8, .. } if *lhs == phi_id),
        "the join load reads the phi, the load past the LocalAddr reads memory: {:?}",
        f.insts[9]
    );
    assert!(matches!(
        f.blocks[3].terminator,
        Terminator::Return(Some(9))
    ));
}

/// A diamond and a block looping on itself: each arm and the entry are
/// post-dominated by the join, the join by the exit alone, and the
/// loop, which reaches no exit, by nothing. The arms run on half the
/// paths through the entry, the join on all of them.
#[test]
fn post_dominators_and_frequencies_of_a_diamond() {
    let insts = alloc::vec![Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64
    }];
    let mut entry = empty_block(Terminator::Bz {
        cond: 0,
        target: 2,
        fall_through: 1,
    });
    entry.inst_range = 0..1;
    let f = func_with(
        insts,
        alloc::vec![
            entry,
            empty_block(Terminator::Jmp(3)),
            empty_block(Terminator::Jmp(3)),
            empty_block(Terminator::Return(None)),
            empty_block(Terminator::Jmp(4)),
        ],
    );
    assert_eq!(post_dominators(&f), [3, 3, 3, EXIT, NO_BLOCK]);
    let one = super::super::reg_alloc::FREQ_ONE;
    assert_eq!(
        super::super::reg_alloc::frequencies_of(&f)[..4],
        [one, one / 2, one / 2, one]
    );
}

/// A loop whose header tests for its exit: the body, which the header
/// does not post-dominate, runs as often as the header, and the exit
/// as often as the entry.
#[test]
fn a_loop_body_runs_as_often_as_its_exit_test() {
    let insts = alloc::vec![Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64
    }];
    let mut entry = empty_block(Terminator::Jmp(1));
    entry.inst_range = 0..1;
    let f = func_with(
        insts,
        alloc::vec![
            entry,
            empty_block(Terminator::Bz {
                cond: 0,
                target: 3,
                fall_through: 2,
            }),
            empty_block(Terminator::Jmp(1)),
            empty_block(Terminator::Return(None)),
        ],
    );
    let freqs = super::super::reg_alloc::frequencies_of(&f);
    let one = super::super::reg_alloc::FREQ_ONE;
    assert!(freqs[1] > one, "{freqs:?}");
    assert_eq!(freqs[2], freqs[1], "{freqs:?}");
    assert_eq!(freqs[3], one, "{freqs:?}");
}

fn block(range: core::ops::Range<u32>, terminator: Terminator) -> Block {
    Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: range,
        terminator,
    }
}

fn store(value: ValueId) -> Inst {
    Inst::StoreLocal {
        disp: 0,
        off: -1,
        value,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    }
}

fn load() -> Inst {
    Inst::LoadLocal {
        disp: 0,
        off: -1,
        kind: LoadKind::I64,
        volatile: false,
    }
}

/// A counter in slot -1 driven by computed gotos: b0 stores 0 and
/// dispatches, the label b1 adds 1 and dispatches, the label b2
/// returns the counter. `factored` sends both dispatches through b3,
/// which only branches on a phi of the targets (`passes::factor_gotos`);
/// otherwise each site branches itself.
fn counter(factored: bool) -> FunctionSsa {
    let mut insts = alloc::vec![
        Inst::Imm(0),
        store(0),
        Inst::BlockAddr(1),
        load(),
        Inst::BinopI {
            op: BinOp::Add,
            lhs: 3,
            rhs_imm: 1,
        },
        store(4),
        Inst::BlockAddr(2),
        load(),
    ];
    let site = |target, dispatch| {
        if factored {
            Terminator::Jmp(dispatch)
        } else {
            Terminator::GotoIndirect { target }
        }
    };
    let mut blocks = alloc::vec![
        block(0..3, site(2, 3)),
        block(3..7, site(6, 3)),
        block(7..8, Terminator::Return(Some(7))),
    ];
    if factored {
        insts.push(Inst::Phi {
            incoming: alloc::vec![(0, 2), (1, 6)],
            kind: LoadKind::I64,
        });
        blocks.push(block(8..9, Terminator::GotoIndirect { target: 8 }));
    }
    let mut f = func_with(insts, blocks);
    f.computed_goto_targets = alloc::vec![1, 2].into();
    f
}

fn phis_in(f: &FunctionSsa, b: usize) -> Vec<&Vec<(BlockId, ValueId)>> {
    f.blocks[b]
        .inst_range
        .clone()
        .filter_map(|v| match &f.insts[v as usize] {
            Inst::Phi { incoming, .. } => Some(incoming),
            _ => None,
        })
        .collect()
}

fn slot_traffic(f: &FunctionSsa) -> usize {
    f.insts
        .iter()
        .filter(|i| {
            matches!(
                i,
                Inst::LoadLocal { disp: 0, .. } | Inst::StoreLocal { disp: 0, .. }
            )
        })
        .count()
}

/// Behind one dispatch block the counter merges there, over the jumps
/// into it; the labels, reached from it alone, take no phi.
#[test]
fn a_slot_live_across_a_factored_dispatch_merges_in_the_dispatch_block() {
    let mut f = counter(true);
    let promoted = run(&mut f);
    assert_eq!(promoted, alloc::vec![-1]);
    assert_eq!(slot_traffic(&f), 0);
    assert!(phis_in(&f, 1).is_empty() && phis_in(&f, 2).is_empty());
    let phis = phis_in(&f, 3);
    assert_eq!(phis.len(), 2, "the targets' phi and the counter's");
    let preds = |p: &Vec<(BlockId, ValueId)>| p.iter().map(|&(b, _)| b).collect::<Vec<_>>();
    assert!(phis.iter().all(|p| preds(p) == alloc::vec![0, 1]));
}

/// With a branch per site the counter would merge at both labels, over
/// edges whose moves the two branches cannot keep apart: it stays in
/// memory.
#[test]
fn a_slot_merging_at_a_label_two_indirect_branches_reach_stays_in_memory() {
    let mut f = counter(false);
    let promoted = run(&mut f);
    assert!(promoted.is_empty());
    assert_eq!(slot_traffic(&f), 4);
    assert!((0..3).all(|b| phis_in(&f, b).is_empty()));
}

/// One indirect branch and a direct edge into its label: the phi at the
/// label names the branch, and `split_crit_edges` gives the label an
/// address block for its moves.
#[test]
fn a_label_one_indirect_branch_reaches_takes_its_phi() {
    let mut f = counter(false);
    // b1 now jumps to b2 instead of dispatching.
    f.blocks[1].terminator = Terminator::Jmp(2);
    let promoted = run(&mut f);
    assert_eq!(promoted, alloc::vec![-1]);
    assert_eq!(slot_traffic(&f), 0);
    let phis = phis_in(&f, 2);
    assert_eq!(phis.len(), 1);
    let mut preds: Vec<BlockId> = phis[0].iter().map(|&(b, _)| b).collect();
    preds.sort_unstable();
    assert_eq!(preds, alloc::vec![0, 1]);
}

/// A marked store becomes the marked extension the header's phi merges;
/// a load past it extends the stored value itself.
#[test]
fn marked_store_becomes_the_extension_the_phi_merges() {
    let store = |value, nsw| Inst::StoreLocal {
        disp: 0,
        off: -1,
        value,
        kind: StoreKind::I32,
        volatile: false,
        nsw,
    };
    let load = || Inst::LoadLocal {
        disp: 0,
        off: -1,
        kind: LoadKind::I32,
        volatile: false,
    };
    let insts = alloc::vec![
        Inst::Imm(0),
        store(0, false),
        load(),
        Inst::BinopI {
            op: BinOp::Add,
            lhs: 2,
            rhs_imm: 1,
        },
        store(3, true),
        load(),
    ];
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 2..6,
            terminator: Terminator::Bnz {
                cond: 5,
                target: 1,
                fall_through: 2,
            },
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 6..6,
            terminator: Terminator::Return(Some(5)),
        },
    ];
    let mut f = func_with(insts, blocks);
    with_phi_promote_override(true, || run(&mut f));
    // The phi goes in at the header's head, so the ids after it move.
    let add = f
        .insts
        .iter()
        .position(|i| matches!(i, Inst::BinopI { op: BinOp::Add, .. }))
        .expect("the step") as ValueId;
    let extend_of = |nsw: bool| {
        f.insts.iter().position(|i| {
            matches!(i, Inst::Extend { value, kind: LoadKind::I32, nsw: mark }
                if *value == add && *mark == nsw)
        })
    };
    let marked = extend_of(true).expect("the marked store's extension") as ValueId;
    assert!(extend_of(false).is_some(), "the reload: {:?}", f.insts);
    assert!(
        f.insts
            .iter()
            .any(|i| matches!(i, Inst::Phi { incoming, .. }
            if incoming.iter().any(|&(b, v)| b == 1 && v == marked))),
        "the phi merges the marked extension: {:?}",
        f.insts
    );
}
