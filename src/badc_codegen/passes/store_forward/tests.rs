use super::run_one;
use crate::badc_codegen::ir::CallOperands;
use crate::badc_codegen::ir::{
    Block, FpCastKind, FunctionSsa, IndexExt, Inst, LoadKind, StoreKind, Terminator,
};
use crate::badc_codegen::ssa::reg_alloc::BankCapacity;
use alloc::vec::Vec;

fn fresh(insts: Vec<Inst>, term: Terminator) -> FunctionSsa {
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
        n_params: 2,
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
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
        f32_values: alloc::vec![false; n].into(),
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
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n as u32,
            terminator: term,
        }]
        .into(),
        extern_call_refs: Default::default(),
        extern_imm_code_refs: Default::default(),
        extern_imm_data_refs: Default::default(),
        extern_tls_refs: Default::default(),
        extra_param_widths: Default::default(),
    }
}

/// `AllocaInit(off)` reserves slot `off` for the alloca bookkeeping: a
/// load of it never forwards, while another slot's load does.
#[test]
fn the_slot_alloca_reserves_does_not_forward() {
    for (off, forwarded) in [(-3, false), (-2, true)] {
        let mut f = fresh(
            alloc::vec![
                Inst::AllocaInit(-3),
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    off,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::LoadLocal {
                    off,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        let ret = if forwarded { 1 } else { 3 };
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(r)) if r == ret),
            "slot {off}: {:?}",
            f.blocks[0].terminator
        );
    }
}

/// A store into either half of a 16-byte slot entry invalidates it,
/// one into a disjoint cell does not.
#[test]
fn a_store_overlapping_a_wide_slot_entry_invalidates_it() {
    let wide = |off| Inst::LoadLocal {
        off,
        disp: 0,
        kind: LoadKind::V128,
        volatile: false,
    };
    for (off, disp, forwarded) in [
        (-2, 9, false),
        (-1, 0, false),
        (-3, 0, true),
        (-2, 16, true),
    ] {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                wide(-2),
                Inst::StoreLocal {
                    off,
                    disp,
                    value: 0,
                    kind: StoreKind::I8,
                    volatile: false,
                    nsw: false,
                },
                wide(-2),
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        let ret = if forwarded { 1 } else { 3 };
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(r)) if r == ret),
            "store at slot {off} + {disp}: {:?}",
            f.blocks[0].terminator
        );
    }
}

/// A displaced slot load forwards from its store unless a store between
/// them, to the slot or through its address, overlaps its bytes.
#[test]
fn a_displaced_slot_load_forwards_from_its_store() {
    let local = |off, disp, kind| Inst::LoadLocal {
        off,
        disp,
        kind,
        volatile: false,
    };
    let store = |off, disp, value, kind| Inst::StoreLocal {
        off,
        disp,
        value,
        kind,
        volatile: false,
        nsw: false,
    };
    let through = |addr, disp, kind| Inst::Store {
        addr,
        disp,
        value: 0,
        kind,
        volatile: false,
        align: 8,
        pc_rel: false,
    };
    for (between, forwarded) in [
        (store(-4, 0, 0, StoreKind::I64), true),
        (store(-4, 12, 0, StoreKind::I32), false),
        (store(-3, 0, 0, StoreKind::I32), false),
        (store(-3, 4, 0, StoreKind::I8), false),
        (store(-4, 16, 0, StoreKind::I64), true),
        (through(1, 0, StoreKind::I64), true),
        (through(1, 12, StoreKind::I32), false),
        (through(0, 0, StoreKind::I64), false),
    ] {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::LocalAddr(-4),
                store(-4, 8, 0, StoreKind::I64),
                between.clone(),
                local(-4, 8, LoadKind::I64),
            ],
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        let ret = if forwarded { 0 } else { 4 };
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(r)) if r == ret),
            "{between:?}: {:?}",
            f.blocks[0].terminator
        );
    }
}

/// An unsigned re-read of a signed store's bytes forwards from the first.
#[test]
fn a_slot_load_no_entry_serves_seeds_one_for_its_kind() {
    let store = |disp| Inst::StoreLocal {
        off: -2,
        disp,
        value: 0,
        kind: StoreKind::I32,
        volatile: false,
        nsw: false,
    };
    let load = Inst::LoadLocal {
        off: -2,
        disp: 0,
        kind: LoadKind::U32,
        volatile: false,
    };
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            store(0),
            load.clone(),
            store(4),
            load,
        ],
        Terminator::Return(Some(4)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
        "{:?}",
        f.blocks[0].terminator
    );
}

/// `*p = s; return *p;` forwards the I64 load to the stored value, so
/// the return reads the stored register and the load goes dead.
#[test]
fn store_then_load_i64_redirects_to_stored_value() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(3)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(1))),
        "the I64 load should redirect to the stored value v1",
    );
}

/// A signed sub-width reload becomes an `Extend` of the stored value:
/// `narrow_store` writes the low bytes, the load sign-extends them.
#[test]
fn signed_subwidth_load_becomes_extend() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 1,
                kind: StoreKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(3)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(
            f.insts[3],
            Inst::Extend {
                value: 1,
                kind: LoadKind::I32,
                ..
            }
        ),
        "an I32 reload of an I32 store should become Extend(stored, I32)",
    );
}

fn binop_imm(op: crate::badc_codegen::ir::BinOp, lhs: u32, rhs_imm: i64) -> Inst {
    Inst::BinopI { op, lhs, rhs_imm }
}

fn store_at(value: u32, kind: StoreKind) -> Inst {
    Inst::Store {
        addr: 0,
        disp: 0,
        value,
        kind,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

fn load_at(kind: LoadKind) -> Inst {
    Inst::Load {
        addr: 0,
        disp: 0,
        kind,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

/// An unsigned sub-width reload of a store at its width becomes the
/// stored value masked to that width, the zero-extension the load
/// performs (C17 6.3.1.3p2).
#[test]
fn unsigned_subwidth_load_masks_the_stored_value() {
    use crate::badc_codegen::ir::BinOp;
    for (store, load, mask) in [
        (StoreKind::I8, LoadKind::U8, 0xff),
        (StoreKind::I16, LoadKind::U16, 0xffff),
        (StoreKind::I32, LoadKind::U32, 0xffff_ffff),
    ] {
        let mut f = fresh(
            alloc::vec![param(0), param(1), store_at(1, store), load_at(load)],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[3], Inst::BinopI { op: BinOp::And, lhs: 1, rhs_imm } if rhs_imm == mask),
            "{load:?}: {:?}",
            f.insts[3],
        );
    }
}

/// A narrow load after a load of the same bytes at the other signedness
/// takes the earlier value through its own extension: the low bytes of
/// either are the location's.
#[test]
fn a_narrow_load_takes_a_load_of_the_other_signedness() {
    use crate::badc_codegen::ir::BinOp;
    let mut f = fresh(
        alloc::vec![
            param(0),
            param(1),
            load_at(LoadKind::I32),
            load_at(LoadKind::U32)
        ],
        Terminator::Return(Some(3)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(
            f.insts[3],
            Inst::BinopI {
                op: BinOp::And,
                lhs: 2,
                rhs_imm: 0xffff_ffff
            }
        ),
        "{:?}",
        f.insts[3],
    );
    let mut f = fresh(
        alloc::vec![
            param(0),
            param(1),
            load_at(LoadKind::U16),
            load_at(LoadKind::I16)
        ],
        Terminator::Return(Some(3)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(
            f.insts[3],
            Inst::Extend {
                value: 2,
                kind: LoadKind::I16,
                ..
            }
        ),
        "{:?}",
        f.insts[3],
    );
}

/// A stored value whose range the load's extension keeps is the load's
/// value as it stands: a reload of `x & 0x7f` at either signedness of
/// a byte reads the masked value itself.
#[test]
fn a_stored_value_the_load_kind_holds_is_taken_as_it_stands() {
    use crate::badc_codegen::ir::BinOp;
    let mut f = fresh(
        alloc::vec![
            param(0),
            param(1),
            binop_imm(BinOp::And, 1, 0x7f),
            store_at(2, StoreKind::I8),
            load_at(LoadKind::U8),
            load_at(LoadKind::I8),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 4,
                rhs: 5
            },
        ],
        Terminator::Return(Some(6)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.insts[6], Inst::Binop { lhs: 2, rhs: 2, .. }),
        "{:?}",
        f.insts[6],
    );
}

/// A block copy between the store and the load clears the table: the
/// copy can write through the destination pointer, so the reload is
/// not forwarded.
/// A store through `p` (v0) a later store to the same bytes overwrites
/// goes, unless something between may read them: a load through
/// another base `q` (v1), a volatile load, a reader of the store's own
/// value; a narrower later store covers only part of it.
#[test]
fn a_store_overwritten_before_any_read_goes() {
    use crate::badc_codegen::ir::NO_VALUE;
    let store = |disp, value, kind| Inst::Store {
        addr: 0,
        disp,
        value,
        kind,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let load = |addr, disp, volatile| Inst::Load {
        addr,
        disp,
        kind: LoadKind::I64,
        volatile,
        align: 0,
        pc_rel: false,
    };
    // Whether the first store (v4) survives `between` and a store of
    // `last` at displacement `at`; the function returns `ret`.
    let survives = |between: Option<Inst>, at: i32, last: StoreKind, ret: u32| {
        let mut insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::Imm(1),
            Inst::Imm(2),
            store(0, 2, StoreKind::I64),
        ];
        insts.extend(between);
        insts.push(store(at, 3, last));
        let mut f = fresh(insts, Terminator::Return(Some(ret)));
        super::drop_overwritten_stores(&mut f, false);
        matches!(f.insts[4], Inst::Store { .. })
    };
    assert!(!survives(None, 0, StoreKind::I64, NO_VALUE));
    assert!(!survives(Some(load(0, 8, false)), 0, StoreKind::I64, 5));
    assert!(survives(Some(load(1, 0, false)), 0, StoreKind::I64, 5));
    assert!(survives(Some(load(0, 0, false)), 0, StoreKind::I64, 5));
    assert!(survives(
        Some(load(0, 8, true)),
        0,
        StoreKind::I64,
        NO_VALUE
    ));
    assert!(!survives(
        Some(load(1, 0, false)),
        0,
        StoreKind::I64,
        NO_VALUE
    ));
    assert!(survives(None, 4, StoreKind::I32, NO_VALUE));
    assert!(survives(None, 0, StoreKind::I64, 4));
}

/// A zero fill a later store covers goes, as does a store a later zero
/// fill covers; a fill the store covers only in part stays.
#[test]
fn a_zero_fill_is_a_store_to_overwrite() {
    let store = |kind| Inst::Store {
        addr: 0,
        disp: 0,
        value: 1,
        kind,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let zero = |size| Inst::Mzero {
        dst: 0,
        size,
        align: 8,
    };
    let params = || {
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
        ]
    };
    let first_goes = |first: Inst, last: Inst| {
        let mut insts = params();
        insts.extend([first, last]);
        let mut f = fresh(insts, Terminator::Return(None));
        super::drop_overwritten_stores(&mut f, false);
        matches!(f.insts[2], Inst::Imm(0))
    };
    assert!(first_goes(zero(8), store(StoreKind::I64)));
    assert!(!first_goes(zero(16), store(StoreKind::I64)));
    assert!(first_goes(store(StoreKind::I32), zero(8)));
}

/// Between two stores to one element of a local array, a read keeps the first
/// if it may be of that element: one of the array with an unknown subscript,
/// one through a pointer from memory, or a copy of the element. One of another
/// array, of the data image, or of what a parameter points to does not.
#[test]
fn a_read_of_another_object_keeps_no_store() {
    let survives = |between: Inst| {
        let store = |value| Inst::StoreLocal {
            off: -4,
            disp: 8,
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
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::U8
            },
            Inst::LocalAddr(-4),
            Inst::LocalAddr(-8),
            Inst::ImmData(64),
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            store(0),
            between,
            store(1),
        ];
        let mut f = fresh(insts, Terminator::Return(Some(7)));
        f.multi_cell_slots = alloc::vec![(-4, 4), (-8, 4)];
        super::drop_overwritten_stores(&mut f, true);
        matches!(f.insts[6], Inst::StoreLocal { .. })
    };
    let element = |base| Inst::LoadIndexed {
        base,
        index: 1,
        index_ext: crate::badc_codegen::ir::IndexExt::None,
        scale: 8,
        disp: 0,
        kind: LoadKind::I64,
        abs_base: false,
    };
    assert!(!survives(element(3)));
    assert!(!survives(element(4)));
    assert!(!survives(element(0)));
    assert!(survives(element(2)));
    assert!(survives(element(5)));
    let copy = |src, size| Inst::Mcpy {
        dst: 0,
        src,
        size,
        align: 8,
    };
    assert!(!survives(copy(3, 32)));
    assert!(!survives(copy(2, 8)));
    assert!(survives(copy(2, 16)));
    assert!(survives(copy(5, 8)));
}

/// A copy reads its source ahead of the bytes it writes: a store to what it
/// reads stays, also where the copy then writes the same bytes.
#[test]
fn a_copy_keeps_the_stores_to_what_it_reads() {
    let kept = |at: i32, dst: i64, src: i64| {
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let at_offset = |rhs_imm| Inst::BinopI {
            op: BinOp::Add,
            lhs: 0,
            rhs_imm,
        };
        let insts = alloc::vec![
            param(0),
            param(1),
            at_offset(dst),
            at_offset(src),
            Inst::Store {
                addr: 0,
                disp: at,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            Inst::Mcpy {
                dst: 2,
                src: 3,
                size: 16,
                align: 8,
            },
        ];
        let mut f = fresh(insts, Terminator::Return(None));
        super::drop_overwritten_stores(&mut f, true);
        matches!(f.insts[4], Inst::Store { .. })
    };
    assert!(!kept(32, 32, 48));
    assert!(!kept(40, 32, 48));
    assert!(kept(48, 32, 48));
    assert!(kept(40, 32, 40));
    assert!(kept(48, 32, 40));
    assert!(kept(40, 40, 32));
}

/// The slots of two 16-byte members of the over-aligned region can be
/// neighbors, and the bytes of the members are not. A write through the
/// address of a member is one of its bytes, and a read through a pointer that
/// may lead to it keeps the store.
#[test]
fn a_member_of_the_region_keeps_the_stores_to_another() {
    let store = |off, disp| Inst::StoreLocal {
        off,
        disp,
        value: 0,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    };
    let through = |addr, disp| Inst::Store {
        addr,
        disp,
        value: 0,
        kind: StoreKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let read = |addr| Inst::Load {
        addr,
        disp: 8,
        kind: LoadKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let kept_beside = |first: Inst, between: Inst, second: Inst| {
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let address = Inst::LocalAddr(-4);
        let insts = alloc::vec![param, address, read(0), first, between, second];
        let mut f = fresh(insts, Terminator::Return(Some(4)));
        f.multi_cell_slots = alloc::vec![(-4, 2), (-3, 2)];
        let member = |slot, off| crate::badc_codegen::ir::RegionMember {
            slot,
            off,
            align: 16,
            size: 16,
        };
        f.over_aligned = alloc::vec![member(-4, 0), member(-3, 16)].into();
        super::drop_overwritten_stores(&mut f, true);
        !matches!(f.insts[3], Inst::Imm(0))
    };
    let kept = |first, second| kept_beside(first, Inst::Imm(0), second);
    assert!(kept(store(-3, 0), store(-4, 8)));
    assert!(kept(store(-4, 8), store(-3, 0)));
    assert!(!kept(store(-3, 8), store(-3, 8)));
    assert!(kept(store(-3, 0), through(1, 8)));
    assert!(kept(through(1, 8), store(-3, 0)));
    assert!(!kept(store(-4, 8), through(1, 8)));
    assert!(!kept(through(1, 8), store(-4, 8)));
    assert!(kept_beside(store(-4, 8), read(2), through(1, 8)));
    assert!(kept_beside(store(-4, 8), read(1), through(1, 8)));
    assert!(!kept_beside(store(-4, 0), read(1), through(1, 0)));
}

/// A copy of the bytes one store just wrote whole stores that value at
/// the destination, and its value is the destination address; a copy
/// wider than the store stays.
#[test]
fn a_copy_of_a_stored_word_stores_the_word() {
    let copy_of = |size| {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I32,
                    volatile: false,
                    align: 0,
                    pc_rel: false,
                },
                Inst::Mcpy {
                    dst: 1,
                    src: 0,
                    size,
                    align: 1,
                },
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        f
    };
    let f = copy_of(4);
    assert!(matches!(
        f.insts[3],
        Inst::Store {
            addr: 1,
            disp: 0,
            value: 1,
            kind: StoreKind::I32,
            align: 1,
            ..
        }
    ));
    assert!(matches!(
        f.blocks[0].terminator,
        Terminator::Return(Some(1))
    ));
    assert!(matches!(copy_of(8).insts[3], Inst::Mcpy { .. }));
}

/// A copy of a frame slot a `StoreLocal` just wrote whole into another
/// slot stores the value there, and a later read of the first slot
/// still forwards: the copy wrote only the destination.
#[test]
fn a_copy_of_a_stored_slot_stores_the_value() {
    let mut f = fresh(
        alloc::vec![
            Inst::LocalAddr(-3),
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::StoreLocal {
                off: -1,
                disp: 0,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LocalAddr(-1),
            Inst::Mcpy {
                dst: 0,
                src: 3,
                size: 8,
                align: 8,
            },
            Inst::LoadLocal {
                off: -1,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
            },
        ],
        Terminator::Return(Some(5)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(
            f.insts[4],
            Inst::Store {
                addr: 0,
                value: 1,
                kind: StoreKind::I64,
                ..
            }
        ),
        "{:?}",
        f.insts[4]
    );
    assert!(matches!(
        f.blocks[0].terminator,
        Terminator::Return(Some(1))
    ));
}

/// Slot -1's store is dead and slot -2's object takes its cell, as slot
/// coalescing may: a copy out of the object reads the object's bytes, so
/// it does not forward slot -1's value.
#[test]
fn a_copy_out_of_an_object_forwards_no_other_slot_on_its_cell() {
    let param = |idx| Inst::ParamRef {
        idx,
        kind: LoadKind::I64,
    };
    let mut f = fresh(
        alloc::vec![
            param(0),
            Inst::StoreLocal {
                off: -1,
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LocalAddr(-2),
            param(1),
            Inst::Mcpy {
                dst: 2,
                src: 3,
                size: 16,
                align: 8,
            },
            param(2),
            binop_imm(crate::badc_codegen::ir::BinOp::Add, 2, 8),
            Inst::Mcpy {
                dst: 5,
                src: 6,
                size: 8,
                align: 4,
            },
        ],
        Terminator::Return(None),
    );
    run_one(&mut f, &[]);
    assert!(matches!(f.insts[7], Inst::Mcpy { .. }), "{:?}", f.insts[7]);
}

/// A store to another field of a 56-byte row leaves a load of row `j`'s
/// field to forward when the row indices are bounded; unbounded, the
/// rows' difference wraps onto any multiple of 8 and the store may reach
/// it.
#[test]
fn a_store_to_another_row_field_keeps_the_load_entry() {
    let rows = |mask: i64| {
        let load = Inst::Load {
            addr: 8,
            disp: 48,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 2,
                    kind: LoadKind::I64
                },
                Inst::BinopI {
                    op: crate::badc_codegen::ir::BinOp::And,
                    lhs: 1,
                    rhs_imm: mask
                },
                Inst::BinopI {
                    op: crate::badc_codegen::ir::BinOp::And,
                    lhs: 2,
                    rhs_imm: mask
                },
                Inst::BinopI {
                    op: crate::badc_codegen::ir::BinOp::Mul,
                    lhs: 3,
                    rhs_imm: 56
                },
                Inst::Binop {
                    op: crate::badc_codegen::ir::BinOp::Add,
                    lhs: 0,
                    rhs: 5
                },
                Inst::BinopI {
                    op: crate::badc_codegen::ir::BinOp::Mul,
                    lhs: 4,
                    rhs_imm: 56
                },
                Inst::Binop {
                    op: crate::badc_codegen::ir::BinOp::Add,
                    lhs: 0,
                    rhs: 7
                },
                load.clone(),
                Inst::Store {
                    addr: 6,
                    disp: 24,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                load,
                Inst::Binop {
                    op: crate::badc_codegen::ir::BinOp::Add,
                    lhs: 9,
                    rhs: 11
                },
            ],
            Terminator::Return(Some(12)),
        );
        run_one(&mut f, &[]);
        f.insts[12].clone()
    };
    assert!(matches!(rows(3), Inst::Binop { rhs: 9, .. }));
    assert!(matches!(rows(-1), Inst::Binop { rhs: 11, .. }));
}

#[test]
fn clobber_between_store_and_load_blocks_forward() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Mcpy {
                dst: 0,
                src: 1,
                size: 8,
                align: 8,
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(4)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(4))),
        "the load past a block copy must not forward",
    );
    assert!(matches!(f.insts[4], Inst::Load { .. }));
}

/// An `Inst::InlineAsm` is an ordering barrier (`asm
/// volatile("" ::: "memory")`): a store before it may not satisfy
/// a load after it.
#[test]
fn inline_asm_barrier_blocks_forwarding() {
    let asm = alloc::boxed::Box::new(crate::badc_codegen::ir::AsmBlock {
        template: Vec::new(),
        operands: Vec::new(),
        clobber_regs: 0,
        clobber_fp_regs: 0,
        late_clobbers: (0, 0),
        clobber_memory: true,
        basic: false,
        volatile: true,
    });
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::InlineAsm {
                asm,
                args: Vec::new()
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(4)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(4))),
        "a load must not forward across an asm barrier",
    );
}

/// A volatile store seeds no forwarding entry: the reload after it
/// must read memory (C99 6.7.3p6).
#[test]
fn volatile_store_seeds_no_forward() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 1,
                kind: StoreKind::I64,
                volatile: true,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(3)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(3))),
        "a load after a volatile store must not forward",
    );
    assert!(matches!(f.insts[3], Inst::Load { .. }));
}

/// A volatile load neither reuses an available value nor seeds one:
/// each source-level read performs its own access (C99 5.1.2.3p2).
#[test]
fn volatile_load_neither_reuses_nor_seeds() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: true,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: true,
                align: 0,
                pc_rel: false
            },
            Inst::Binop {
                op: crate::badc_codegen::ir::BinOp::Add,
                lhs: 3,
                rhs: 4
            },
        ],
        Terminator::Return(Some(5)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.insts[5], Inst::Binop { lhs: 3, rhs: 4, .. }),
        "volatile loads must not forward from the store or each other",
    );
}

/// `slot = s; return slot;` forwards the I64 slot reload to the
/// stored value.
#[test]
fn store_local_then_load_local_redirects() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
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
        ],
        Terminator::Return(Some(2)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(0))),
        "the slot reload should redirect to the stored value v0",
    );
}

/// A whole vector stored to a slot and reloaded as the same vector kind
/// is the stored register's value; an immediate vector, a pattern in a
/// general register, still reads memory.
#[test]
fn a_vector_slot_reload_redirects_to_the_stored_vector() {
    for (value, forwards) in [
        (
            Inst::ParamPart {
                idx: 0,
                part: 0,
                kind: LoadKind::V128,
            },
            true,
        ),
        (Inst::Imm(0), false),
    ] {
        let mut f = fresh(
            alloc::vec![
                value,
                Inst::StoreLocal {
                    disp: 0,
                    off: -2,
                    value: 0,
                    kind: StoreKind::V128,
                    volatile: false,
                    nsw: false,
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: -2,
                    kind: LoadKind::V128,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(2)),
        );
        run_one(&mut f, &[]);
        let redirected = matches!(f.blocks[0].terminator, Terminator::Return(Some(0)));
        assert_eq!(redirected, forwards, "{:?}", f.insts[0]);
    }
}

/// The forward distance counts the instructions the emit performs: a
/// run of constants nothing reads leaves the reload in reach, the same
/// run of live arithmetic does not.
#[test]
fn unread_constants_add_no_forward_distance() {
    for (live, forwards) in [(false, true), (true, false)] {
        let mut insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        ];
        for k in 0..20 {
            insts.push(if live {
                Inst::BinopI {
                    op: crate::badc_codegen::ir::BinOp::Add,
                    lhs: if k == 0 {
                        0
                    } else {
                        insts.len() as ValueId - 1
                    },
                    rhs_imm: 1,
                }
            } else {
                Inst::Imm(0)
            });
        }
        let chain = insts.len() as ValueId - 1;
        insts.push(Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        });
        let load = chain + 1;
        insts.push(Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Add,
            lhs: chain,
            rhs: load,
        });
        let n = insts.len() as ValueId - 1;
        let mut f = fresh(insts, Terminator::Return(Some(n)));
        run_one(&mut f, &[]);
        let forwarded = matches!(f.insts[n as usize], Inst::Binop { rhs: 0, .. });
        assert_eq!(forwarded, forwards, "live arithmetic in between: {live}");
    }
}

/// A frame load of bytes a block copy filled reads the copy's source at
/// the same offset: a frame object, or the pointer the copy read
/// through. A store after the copy keeps the frame load.
#[test]
fn a_load_of_copied_bytes_reads_the_copy_source() {
    for (src, stored, want) in [
        (
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            false,
            Inst::Load {
                addr: 0,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ),
        (
            Inst::LocalAddr(-6),
            false,
            Inst::LoadLocal {
                off: -6,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
            },
        ),
        (
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            true,
            Inst::LoadLocal {
                off: -2,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
            },
        ),
    ] {
        let mut f = fresh(
            alloc::vec![
                src,
                Inst::LocalAddr(-2),
                Inst::Mcpy {
                    dst: 1,
                    src: 0,
                    size: 16,
                    align: 8,
                },
                if stored {
                    Inst::StoreLocal {
                        disp: 0,
                        off: -4,
                        value: 0,
                        kind: StoreKind::I64,
                        volatile: false,
                        nsw: false,
                    }
                } else {
                    Inst::Imm(0)
                },
                Inst::LoadLocal {
                    off: -2,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        assert_eq!(format!("{:?}", f.insts[4]), format!("{want:?}"));
    }
}

/// Each frame object has its own number, whatever its size: a copy into
/// the 16-byte object -2 leaves a load of object -1 reading that object.
#[test]
fn a_copy_into_one_object_leaves_the_next_one_alone() {
    let load = Inst::LoadLocal {
        off: -1,
        disp: 0,
        kind: LoadKind::I64,
        volatile: false,
    };
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::LocalAddr(-2),
            Inst::Mcpy {
                dst: 1,
                src: 0,
                size: 16,
                align: 8,
            },
            load.clone(),
        ],
        Terminator::Return(Some(3)),
    );
    run_one(&mut f, &[]);
    assert_eq!(format!("{:?}", f.insts[3]), format!("{load:?}"));
}

/// A call between the slot store and the reload blocks the forward:
/// not for aliasing (the callee cannot reach the slot) but because
/// forwarding would keep the value live across the call.
#[test]
fn store_local_does_not_forward_across_call() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::Call {
                target_pc: 0,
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
                .into()
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ],
        Terminator::Return(Some(3)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(3))),
        "a reload after a call must stay a reload",
    );
}

/// A slot whose address is taken anywhere in the function never
/// forwards: a store through the pointer could sit between the
/// slot store and the reload.
#[test]
fn address_taken_slot_does_not_forward() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::LocalAddr(-1),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::Store {
                addr: 1,
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            },
        ],
        Terminator::Return(Some(4)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(4))),
        "an address-taken slot must not forward",
    );
}

/// A volatile slot store pins the slot: neither it nor any access
/// of the slot forwards (C99 6.7.3p6).
#[test]
fn volatile_store_local_does_not_forward() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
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
                volatile: false,
            },
        ],
        Terminator::Return(Some(2)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
        "a volatile-stored slot must not forward",
    );
}

/// A second store to the slot replaces the tracked value: the
/// reload forwards to the newer store, not the older one.
#[test]
fn second_store_local_replaces_entry() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 1,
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
        ],
        Terminator::Return(Some(4)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(1))),
        "the reload should forward to the second store's value",
    );
}

/// A signed sub-width slot reload becomes an `Extend` of the
/// stored value, as for the pointer path.
#[test]
fn signed_subwidth_slot_reload_becomes_extend() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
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
                kind: LoadKind::I32,
                volatile: false,
            },
        ],
        Terminator::Return(Some(2)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(
            f.insts[2],
            Inst::Extend {
                value: 0,
                kind: LoadKind::I32,
                ..
            }
        ),
        "an I32 slot reload of an I32 store should become Extend(stored, I32)",
    );
}

/// A call's aggregate-return slot is written by the call itself, so
/// it never forwards even without a `LocalAddr`.
#[test]
fn call_ret_slot_does_not_forward() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::StoreLocal {
                disp: 0,
                off: -2,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::Call {
                target_pc: 0,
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
                    ret_agg: Some(0),
                    ret_slot_local: -2,
                    parts: Vec::new(),
                    pack: false,
                    extra_arg_widths: Default::default(),
                    ret_type_tag: None,
                    must_tail: false,
                    on_panic: Default::default(),
                    cells_around: 0,
                }
                .into()
            },
            Inst::LoadLocal {
                disp: 0,
                off: -2,
                kind: LoadKind::I64,
                volatile: false,
            },
        ],
        Terminator::Return(Some(3)),
    );
    run_one(&mut f, &[]);
    assert!(
        matches!(f.blocks[0].terminator, Terminator::Return(Some(3))),
        "a call result slot must not forward across the call",
    );
}

/// Two loads of the same location with no write between: the second
/// forwards to the first.
#[test]
fn load_to_load_forwards_same_kind() {
    let mut f = fresh(
        alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Binop {
                op: crate::badc_codegen::ir::BinOp::Add,
                lhs: 2,
                rhs: 3
            },
        ],
        Terminator::Return(Some(4)),
    );
    run_one(&mut f, &[]);
    // v3 redirects to v2, so the add reads v2 twice.
    assert!(
        matches!(f.insts[4], Inst::Binop { lhs: 2, rhs: 2, .. }),
        "the second identical load should forward to the first",
    );
}

fn param(idx: u8) -> Inst {
    Inst::ParamRef {
        idx: idx.into(),
        kind: LoadKind::I64,
    }
}

fn load_indexed(base: u32, index: u32, scale: u8, kind: LoadKind) -> Inst {
    Inst::LoadIndexed {
        base,
        index,
        index_ext: IndexExt::None,
        scale,
        disp: 0,
        kind,
        abs_base: false,
    }
}

fn store_indexed(base: u32, index: u32, scale: u8, value: u32, kind: StoreKind) -> Inst {
    Inst::StoreIndexed {
        base,
        index,
        index_ext: IndexExt::None,
        scale,
        disp: 0,
        value,
        kind,
        abs_base: false,
    }
}

/// v0 = base, v1 = index, v2 = a second index / pointer / value;
/// v3 = `first`, then `between`, then a final `LoadIndexed` of
/// `(v0, v1, scale 1, kind)`, which the function returns. Yields the
/// value returned and the final load's instruction after the pass.
fn indexed_reload(first: Inst, between: Vec<Inst>, kind: LoadKind) -> (u32, Inst) {
    let mut insts = alloc::vec![param(0), param(1), param(2), first];
    insts.extend(between);
    let last = insts.len() as u32;
    insts.push(load_indexed(0, 1, 1, kind));
    let mut f = fresh(insts, Terminator::Return(Some(last)));
    run_one(&mut f, &[]);
    let Terminator::Return(Some(v)) = f.blocks[0].terminator else {
        unreachable!()
    };
    (v, f.insts[last as usize].clone())
}

#[test]
fn indexed_load_to_load_forwards_on_the_same_key() {
    let (v, _) = indexed_reload(
        load_indexed(0, 1, 1, LoadKind::U8),
        Vec::new(),
        LoadKind::U8,
    );
    assert_eq!(
        v, 3,
        "a second load of (base, index, scale, kind) reuses the first"
    );
}

/// A different index value, scale, base or width is another key.
#[test]
fn indexed_load_with_another_key_reads_memory() {
    for first in [
        load_indexed(0, 2, 1, LoadKind::U8),
        load_indexed(2, 1, 1, LoadKind::U8),
        load_indexed(0, 1, 1, LoadKind::U16),
        load_indexed(0, 1, 4, LoadKind::U32),
    ] {
        let (v, last) = indexed_reload(first.clone(), Vec::new(), LoadKind::U8);
        assert_eq!(v, 4, "{first:?} must not satisfy the load");
        assert!(matches!(last, Inst::LoadIndexed { .. }));
    }
}

#[test]
fn indexed_store_forwards_by_width_and_signedness() {
    let (v, last) = indexed_reload(
        store_indexed(0, 1, 1, 2, StoreKind::I8),
        Vec::new(),
        LoadKind::I8,
    );
    assert_eq!(v, 4);
    assert!(
        matches!(
            last,
            Inst::Extend {
                value: 2,
                kind: LoadKind::I8,
                ..
            }
        ),
        "a signed reload sign-extends the stored value: {last:?}"
    );
    let (v, last) = indexed_reload(
        store_indexed(0, 1, 1, 2, StoreKind::I8),
        Vec::new(),
        LoadKind::U8,
    );
    assert_eq!(v, 4);
    assert!(
        matches!(
            last,
            Inst::BinopI {
                op: crate::badc_codegen::ir::BinOp::And,
                lhs: 2,
                rhs_imm: 0xff
            }
        ),
        "an unsigned sub-width reload masks the stored value: {last:?}"
    );
}

/// Every instruction that can write the element between the two
/// accesses sends the second one to memory. `v2` may equal `v1` at run
/// time, so a store through another index value is such a write.
#[test]
fn indexed_forward_stops_at_every_possible_write() {
    let asm = alloc::boxed::Box::new(crate::badc_codegen::ir::AsmBlock {
        template: Vec::new(),
        operands: Vec::new(),
        clobber_regs: 0,
        clobber_fp_regs: 0,
        late_clobbers: (0, 0),
        clobber_memory: true,
        basic: false,
        volatile: true,
    });
    let plain_store = |volatile| Inst::Store {
        addr: 2,
        disp: 0,
        value: 2,
        kind: StoreKind::I8,
        volatile,
        align: 0,
        pc_rel: false,
    };
    let barriers: Vec<Inst> = alloc::vec![
        store_indexed(0, 2, 1, 2, StoreKind::I8),
        store_indexed(2, 1, 1, 2, StoreKind::I8),
        plain_store(false),
        plain_store(true),
        Inst::Mcpy {
            dst: 2,
            src: 0,
            size: 16,
            align: 1,
        },
        Inst::Mzero {
            dst: 2,
            size: 16,
            align: 1,
        },
        Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args: Vec::new(),
                fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                ..Default::default()
            }
            .into()
        },
        Inst::InlineAsm {
            asm,
            args: Vec::new(),
        },
    ];
    for barrier in barriers {
        for first in [
            load_indexed(0, 1, 1, LoadKind::I8),
            store_indexed(0, 1, 1, 2, StoreKind::I8),
        ] {
            let (v, last) =
                indexed_reload(first.clone(), alloc::vec![barrier.clone()], LoadKind::I8);
            assert_eq!(v, 5, "{first:?} forwarded across {barrier:?}");
            assert!(
                matches!(last, Inst::LoadIndexed { .. }),
                "{first:?} forwarded across {barrier:?}: {last:?}"
            );
        }
    }
    // A frame store reaches the element only where a `LocalAddr` of its
    // slot is read.
    let slot_store = Inst::StoreLocal {
        disp: 0,
        off: 8,
        value: 2,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    };
    let addressed = alloc::vec![
        Inst::LocalAddr(8),
        Inst::StoreLocal {
            disp: 0,
            off: 8,
            value: 4,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
    ];
    for (between, reaches) in [(alloc::vec![slot_store], false), (addressed, true)] {
        for first in [
            load_indexed(0, 1, 1, LoadKind::I8),
            store_indexed(0, 1, 1, 2, StoreKind::I8),
        ] {
            // A forward redirects the read or rewrites the load in place.
            let load = 4 + between.len() as u32;
            let (v, last) = indexed_reload(first.clone(), between.clone(), LoadKind::I8);
            let read = v == load && matches!(last, Inst::LoadIndexed { .. });
            assert_eq!(read, reaches, "{first:?} across {between:?}: {last:?}");
        }
    }
}

/// A volatile load reads only: the entries around it stay valid.
#[test]
fn indexed_forward_passes_a_volatile_load() {
    let volatile_load = Inst::Load {
        addr: 2,
        disp: 0,
        kind: LoadKind::I8,
        volatile: true,
        align: 0,
        pc_rel: false,
    };
    let (v, _) = indexed_reload(
        load_indexed(0, 1, 1, LoadKind::I8),
        alloc::vec![volatile_load],
        LoadKind::I8,
    );
    assert_eq!(v, 3);
}

/// An indexed store can write the location a pointer entry names.
#[test]
fn indexed_store_drops_pointer_entries() {
    let mut f = fresh(
        alloc::vec![
            param(0),
            param(1),
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I8,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            store_indexed(1, 0, 1, 1, StoreKind::I8),
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I8,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(4)),
    );
    run_one(&mut f, &[]);
    assert!(matches!(
        f.blocks[0].terminator,
        Terminator::Return(Some(4))
    ));
}

use crate::badc_codegen::ir::{BinOp, ValueId};

fn load_of(addr: ValueId) -> Inst {
    Inst::Load {
        addr,
        disp: 0,
        kind: LoadKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

/// `insts` over two blocks split at `split`, the first jumping to the
/// second, which returns `ret`.
fn two_blocks(insts: Vec<Inst>, split: u32, ret: ValueId) -> FunctionSsa {
    let n = insts.len() as u32;
    let mut f = fresh(insts, Terminator::Return(Some(ret)));
    let block = |r: core::ops::Range<u32>, terminator| crate::badc_codegen::ir::Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: r,
        terminator,
    };
    f.blocks = alloc::vec![
        block(0..split, Terminator::Jmp(1)),
        block(split..n, Terminator::Return(Some(ret))),
    ]
    .into();
    f
}

/// A block its one predecessor alone reaches reuses a load that block
/// made.
#[test]
fn a_load_forwards_into_a_block_one_predecessor_reaches() {
    let param = Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64,
    };
    let add = Inst::Binop {
        op: BinOp::Add,
        lhs: 1,
        rhs: 2,
    };
    let mut f = two_blocks(alloc::vec![param, load_of(0), load_of(0), add], 2, 3);
    run_one(&mut f, &[]);
    assert!(
        matches!(f.insts[3], Inst::Binop { lhs: 1, rhs: 1, .. }),
        "{:?}",
        f.insts[3]
    );
}

/// A store of the value the location holds -- read from it, or stored
/// to it, with nothing between that may write it -- goes, and a use of
/// the store's id reads the value. A store through another base between
/// keeps it, as does a store of another value.
#[test]
fn a_store_of_the_value_the_location_holds_goes() {
    let gone = |insts: Vec<Inst>, store: usize| {
        let n = insts.len() as ValueId;
        let mut f = fresh(insts, Terminator::Return(Some(n - 1)));
        run_one(&mut f, &[]);
        matches!(f.insts[store], Inst::Imm(_))
    };
    let other = Inst::Store {
        addr: 1,
        disp: 0,
        value: 2,
        kind: StoreKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let reloaded = alloc::vec![param(0), param(1), load_of(0), store_at(2, StoreKind::I64)];
    assert!(gone(reloaded.clone(), 3));
    let mut narrow = reloaded.clone();
    narrow[2] = load_at(LoadKind::U16);
    narrow[3] = store_at(2, StoreKind::I16);
    assert!(gone(narrow, 3));
    let restored = alloc::vec![
        param(0),
        param(1),
        store_at(1, StoreKind::I32),
        load_at(LoadKind::I8),
        store_at(1, StoreKind::I32),
    ];
    assert!(gone(restored, 4));
    let mut between = reloaded.clone();
    between.insert(3, other);
    assert!(!gone(between, 4));
    let mut another = reloaded;
    another[3] = store_at(1, StoreKind::I64);
    assert!(!gone(another, 3));
}

/// The distance a forward is bounded by runs along the path: a block
/// laid out in the arena after unrelated instructions, as a spliced body
/// is, continues the count of its one predecessor. Here block 2 follows
/// block 0 directly while block 1's chain sits between them.
#[test]
fn the_forward_distance_runs_along_the_path_not_the_arena() {
    let mut insts = alloc::vec![param(0), load_of(0)];
    insts.extend(live_filler(2));
    let chain = insts.len() as ValueId - 1;
    let reload = insts.len() as ValueId;
    insts.extend([
        load_of(0),
        Inst::Binop {
            op: BinOp::Add,
            lhs: 1,
            rhs: reload,
        },
    ]);
    let n = insts.len() as u32;
    let mut f = fresh(insts, Terminator::Return(Some(n - 1)));
    let block = |r: core::ops::Range<u32>, terminator| crate::badc_codegen::ir::Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: r,
        terminator,
    };
    f.blocks = alloc::vec![
        block(
            0..2,
            Terminator::Bnz {
                cond: 1,
                target: 2,
                fall_through: 1,
            }
        ),
        block(2..reload, Terminator::Return(Some(chain))),
        block(reload..n, Terminator::Return(Some(n - 1))),
    ]
    .into();
    run_one(&mut f, &[]);
    assert!(
        matches!(f.insts[n as usize - 1], Inst::Binop { lhs: 1, rhs: 1, .. }),
        "{:?}",
        f.insts[n as usize - 1]
    );
}

/// An entry too far to serve gives way to the next load of its
/// location, which the load after it then reuses.
#[test]
fn a_load_stands_in_for_an_entry_too_far_to_serve() {
    let param = Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64,
    };
    let mut insts = alloc::vec![param, load_of(0)];
    insts.extend(live_filler(2));
    let near = insts.len() as ValueId;
    insts.extend([load_of(0), load_of(0)]);
    insts.push(Inst::Binop {
        op: BinOp::Sub,
        lhs: near,
        rhs: near + 1,
    });
    let ret = near + 2;
    let mut f = two_blocks(insts, 2, ret);
    run_one(&mut f, &[]);
    assert!(
        matches!(f.insts[ret as usize], Inst::Binop { lhs, rhs, .. } if lhs == near && rhs == near),
        "{:?}",
        f.insts[ret as usize]
    );
}

/// Arithmetic from the parameter `v0`, starting at value `start`, that
/// the emit performs past the forward bound: each step reads the one
/// before it.
fn live_filler(start: ValueId) -> Vec<Inst> {
    (0..super::MAX_FORWARD_DISTANCE + 2)
        .map(|k| Inst::BinopI {
            op: BinOp::Add,
            lhs: if k == 0 { 0 } else { start + k - 1 },
            rhs_imm: 1,
        })
        .collect()
}

#[test]
fn a_long_store_forward_needs_register_headroom() {
    for (params, gprs, forward) in [(2u8, 9, true), (2, 4, false), (10, 9, false)] {
        let mut insts: Vec<_> = (0..params).map(param).collect();
        insts.push(store_at(1, StoreKind::I64));
        insts.extend(live_filler(insts.len() as ValueId));
        let reload = insts.len() as ValueId;
        insts.push(load_of(0));
        insts.push(Inst::Binop {
            op: BinOp::Xor,
            lhs: reload - 1,
            rhs: reload,
        });
        // The remaining parameters are live through the entire chain.
        for rhs in 2..u32::from(params) {
            insts.push(Inst::Binop {
                op: BinOp::Xor,
                lhs: insts.len() as ValueId - 1,
                rhs,
            });
        }
        let ret = insts.len() as ValueId - 1;
        let mut f = fresh(insts, Terminator::Return(Some(ret)));
        let banks = BankCapacity {
            total: [gprs, 32],
            callee: [0, 8],
        };
        super::run_one_with(&mut f, &[], &super::CallSummaries::empty(), Some(banks));
        let Inst::Binop { rhs, .. } = f.insts[reload as usize + 1] else {
            panic!()
        };
        assert_eq!(rhs, if forward { 1 } else { reload });
    }
}

/// Past the distance a constant always serves; another value not across a call,
/// nor where the function would have to save a register for it.
#[test]
fn a_far_forward_takes_no_saved_register() {
    let call = || Inst::Call {
        target_pc: 0,
        call: Default::default(),
    };
    let double = Inst::ParamRef {
        idx: 1,
        kind: LoadKind::F64,
    };
    for (value, call, callee, is_kept) in [
        (Inst::Imm(5), None, 8, true),
        (param(1), None, 0, true),
        (param(1), Some(call()), 0, false),
        (param(1), None, 8, false),
        (double.clone(), None, 0, true),
        (double, None, 8, false),
    ] {
        let is_fp = matches!(
            value,
            Inst::ParamRef {
                kind: LoadKind::F64,
                ..
            }
        );
        let (stored, kind) = match is_fp {
            true => (StoreKind::F64, LoadKind::F64),
            false => (StoreKind::I64, LoadKind::I64),
        };
        let mut insts = alloc::vec![param(0), value];
        insts.push(Inst::StoreLocal {
            off: -1,
            disp: 0,
            value: 1,
            kind: stored,
            volatile: false,
            nsw: false,
        });
        insts.extend(live_filler(3));
        insts.extend(call);
        let read = insts.len() as ValueId;
        insts.push(Inst::LoadLocal {
            off: -1,
            disp: 0,
            kind,
            volatile: false,
        });
        insts.push(store_at(read, stored));
        let mut f = fresh(insts, Terminator::Return(Some(read - 1)));
        f.locals = 1;
        let banks = BankCapacity {
            total: [9, 9],
            callee: [callee; 2],
        };
        super::run_one_with(&mut f, &[], &super::CallSummaries::empty(), Some(banks));
        let &Inst::Store { value, .. } = &f.insts[read as usize + 1] else {
            panic!()
        };
        assert_eq!(value == 1, is_kept, "{:?}", f.insts);
    }
}

#[test]
fn indexed_forward_is_bounded_by_distance() {
    let filler = live_filler(4);
    let (v, _) = indexed_reload(load_indexed(0, 1, 1, LoadKind::I8), filler, LoadKind::I8);
    assert_ne!(v, 3, "a reuse past the bound reloads");
}

/// A double stored from a floating register and read back as a 64-bit
/// integer, or the reverse, is the bit-for-bit cast of the stored
/// value, and an 8-byte store of that cast stores its operand.
#[test]
fn a_load_of_the_other_register_file_moves_the_bits() {
    for (param, stored, loaded, cast) in [
        (
            LoadKind::F64,
            StoreKind::F64,
            LoadKind::I64,
            FpCastKind::FpBits,
        ),
        (
            LoadKind::I64,
            StoreKind::I64,
            LoadKind::F64,
            FpCastKind::BitsFp,
        ),
    ] {
        let store = |off, value, kind| Inst::StoreLocal {
            off,
            disp: 0,
            value,
            kind,
            volatile: false,
            nsw: false,
        };
        let restored = if stored == StoreKind::F64 {
            StoreKind::I64
        } else {
            StoreKind::F64
        };
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: param
                },
                store(-2, 0, stored),
                Inst::LoadLocal {
                    off: -2,
                    disp: 0,
                    kind: loaded,
                    volatile: false,
                },
                store(-3, 2, restored),
            ],
            Terminator::Return(Some(2)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[2], Inst::FpCast { kind, value: 0 } if kind == cast),
            "{cast:?}: {:?}",
            f.insts[2]
        );
        assert!(
            matches!(f.insts[3], Inst::StoreLocal { value: 0, kind, .. } if kind == stored),
            "{cast:?}: {:?}",
            f.insts[3]
        );
    }
}

/// An integer store of a double held in an FP register writes the
/// double's bits: an 8-byte reload of either kind reads them, and a
/// narrower one reads memory.
#[test]
fn an_integer_store_of_a_double_is_the_double() {
    for (stored, loaded, want) in [
        (StoreKind::I64, LoadKind::I64, Some(FpCastKind::FpBits)),
        (StoreKind::I64, LoadKind::F64, None),
        (StoreKind::I32, LoadKind::I32, None),
    ] {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::F64
                },
                Inst::StoreLocal {
                    off: -2,
                    disp: 0,
                    value: 0,
                    kind: stored,
                    volatile: false,
                    nsw: false,
                },
                Inst::LoadLocal {
                    off: -2,
                    disp: 0,
                    kind: loaded,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(2)),
        );
        run_one(&mut f, &[]);
        let ret = match f.blocks[0].terminator {
            Terminator::Return(Some(r)) => r,
            _ => unreachable!(),
        };
        match want {
            Some(cast) => assert!(
                ret == 2 && matches!(f.insts[2], Inst::FpCast { kind, value: 0 } if kind == cast),
                "{stored:?} -> {loaded:?}: {:?}",
                f.insts[2]
            ),
            None if stored == StoreKind::I32 => assert!(
                ret == 2 && matches!(f.insts[2], Inst::LoadLocal { .. }),
                "{stored:?} -> {loaded:?}: {:?}",
                f.insts[2]
            ),
            None => assert_eq!(ret, 0, "{stored:?} -> {loaded:?} reuses the double"),
        }
    }
}

/// A reload rewritten to the cast or the extension of the stored value
/// serves the next reload of its kind.
#[test]
fn a_rewritten_reload_serves_the_next_one() {
    for (param, stored, loaded) in [
        (LoadKind::F64, StoreKind::F64, LoadKind::I64),
        (LoadKind::I64, StoreKind::I32, LoadKind::I32),
    ] {
        let load = Inst::LoadLocal {
            off: -2,
            disp: 0,
            kind: loaded,
            volatile: false,
        };
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: param
                },
                Inst::StoreLocal {
                    off: -2,
                    disp: 0,
                    value: 0,
                    kind: stored,
                    volatile: false,
                    nsw: false,
                },
                load.clone(),
                load,
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(
                f.insts[2],
                Inst::FpCast { value: 0, .. } | Inst::Extend { value: 0, .. }
            ),
            "{loaded:?}: {:?}",
            f.insts[2]
        );
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
            "{loaded:?}: {:?}",
            f.blocks[0].terminator
        );
    }
}

#[test]
fn non_volatile_seg_load_forwards_and_volatile_does_not() {
    use crate::badc_codegen::ir::AsmSeg;
    let make = |volatile: bool| {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::SegLoad {
                    addr: 0,
                    kind: LoadKind::I64,
                    volatile,
                    seg: AsmSeg::Gs,
                    pc_rel: false,
                },
                Inst::SegLoad {
                    addr: 0,
                    kind: LoadKind::I64,
                    volatile,
                    seg: AsmSeg::Gs,
                    pc_rel: false,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs: 2,
                },
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        f
    };
    let f_nv = make(false);
    assert!(
        matches!(
            f_nv.insts[3],
            Inst::Binop {
                op: BinOp::Add,
                lhs: 1,
                rhs: 1
            }
        ),
        "non-volatile SegLoad should forward: {:?}",
        f_nv.insts[3]
    );
    let f_vol = make(true);
    assert!(
        matches!(
            f_vol.insts[3],
            Inst::Binop {
                op: BinOp::Add,
                lhs: 1,
                rhs: 2
            }
        ),
        "volatile SegLoad must not forward: {:?}",
        f_vol.insts[3]
    );
}
