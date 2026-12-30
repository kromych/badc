use super::*;
use crate::badc_codegen::ir::{Block, Terminator};

/// The pass over one function with no other function in view: every
/// call parameter is opaque, which is what the pre-footprint
/// admission did.
fn split_objects(func: &mut FunctionSsa, budget: usize) -> Vec<Split> {
    super::split_objects(
        func,
        regs(budget),
        &FootprintMap::new(),
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut None,
    )
    .splits
}

fn run(func: &mut FunctionSsa, budget: usize) -> Vec<i64> {
    super::run(func, regs(budget), &FootprintMap::new())
}

fn regs(usable: usize) -> Budget {
    Budget {
        usable,
        fields: usable,
        caller: usable,
        unaligned: false,
    }
}

fn func(insts: Vec<Inst>, term: Terminator, multi_cell: Vec<(i64, i64)>) -> FunctionSsa {
    let n = insts.len() as u32;
    FunctionSsa {
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        insts: insts.into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n,
            terminator: term,
        }]
        .into(),
        multi_cell_slots: multi_cell,
        locals: 4,
        ..FunctionSsa::default()
    }
}

/// A 16-byte object of two integer eightbytes passed by value to an
/// external call, after `extra`.
fn passed_object(extra: Vec<Inst>) -> FunctionSsa {
    let mut insts = alloc::vec![
        Inst::LocalAddr(-2),
        Inst::Imm(7),
        store(0, 1),
        Inst::Store {
            addr: 0,
            disp: 8,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        },
    ];
    insts.extend(extra);
    insts.push(Inst::CallExt {
        binding_idx: 0,
        call: CallOperands {
            args: alloc::vec![0],
            fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            low_word_args: 0,
            arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
            fp_return: false,
            arg_aggs: alloc::vec![Some(0)].into(),
            ret_agg: None,
            ret_slot_local: 0,
            ..Default::default()
        }
        .into(),
    });
    let mut f = func(insts, Terminator::Return(None), alloc::vec![(-2, 2)]);
    f.agg_descs = alloc::vec![crate::badc_codegen::ir::AggDesc {
        size: 16,
        align: 8,
        member_align: 8,
        fields: Vec::new(),
        homogeneous: None,
        kind: crate::badc_codegen::ir::AggKind::Composite,
    }];
    f
}

/// An object only written and passed by value takes no argument copy:
/// the copy would move the bytes the call's transfer moves. A call
/// taking thousands of call results compiled for minutes under the
/// two-register caps while sroa split them a few per round. An object
/// also read is copied.
#[test]
fn only_an_object_read_besides_its_call_takes_an_argument_copy() {
    let mut f = passed_object(Vec::new());
    assert!(copy_arguments(&mut f).is_empty());
    let mut f = passed_object(alloc::vec![load(0)]);
    assert_eq!(copy_arguments(&mut f).len(), 1);
}

fn store(addr: ValueId, value: ValueId) -> Inst {
    Inst::Store {
        addr,
        disp: 0,
        value,
        kind: StoreKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}
fn load(addr: ValueId) -> Inst {
    Inst::Load {
        addr,
        disp: 0,
        kind: LoadKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}
fn add_imm(lhs: ValueId, k: i64) -> Inst {
    Inst::BinopI {
        op: BinOp::Add,
        lhs,
        rhs_imm: k,
    }
}

/// Two-element local array `a` at base slot -2: a[0]=v0 via
/// LocalAddr(-2), a[1]=v3 via LocalAddr(-2)+8, then read back.
fn two_elem_array() -> FunctionSsa {
    let insts = alloc::vec![
        Inst::Imm(5),        // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2  a[0] = 5
        Inst::Imm(7),        // v3
        Inst::LocalAddr(-2), // v4
        add_imm(4, 8),       // v5  &a[1]
        store(5, 3),         // v6  a[1] = 7
        Inst::LocalAddr(-2), // v7
        load(7),             // v8  a[0]
        Inst::LocalAddr(-2), // v9
        add_imm(9, 8),       // v10 &a[1]
        load(10),            // v11 a[1]
        Inst::Binop {
            op: BinOp::Add,
            lhs: 8,
            rhs: 11,
        }, // v12 a[0] + a[1]
    ];
    func(insts, Terminator::Return(Some(12)), alloc::vec![(-2, 2)])
}

#[test]
fn const_index_array_splits_and_promotes() {
    let mut f = two_elem_array();
    let promoted = run(&mut f, 64);
    assert_eq!(promoted, alloc::vec![-2], "the array's base slot promotes");
    assert!(
        !f.insts.iter().any(|i| matches!(
            i,
            Inst::StoreLocal {
                disp: 0,
                off: -2 | -1,
                ..
            }
        )),
        "promoted stores are neutralized"
    );
}

/// An array of four words and a count behind it, `a[p & mask] = p` and then
/// the count and the first element read back; `extra` follows.
fn array_and_count(mask: i64, extra: Vec<Inst>) -> FunctionSsa {
    let binop_i = |op, lhs, rhs_imm| Inst::BinopI { op, lhs, rhs_imm };
    let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
    let mut insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        }, // v0
        Inst::LocalAddr(-5),          // v1
        add_imm(1, 32),               // v2  &count
        store(2, 0),                  // v3  count = p
        binop_i(BinOp::And, 0, mask), // v4
        binop_i(BinOp::Shl, 4, 3),    // v5
        binop(BinOp::Add, 1, 5),      // v6  &a[p & mask]
        store(6, 0),                  // v7
        load(2),                      // v8
        load(1),                      // v9
        binop(BinOp::Add, 8, 9),      // v10
    ];
    insts.extend(extra);
    let mut f = func(insts, Terminator::Return(Some(10)), alloc::vec![(-5, 5)]);
    f.n_params = 1;
    f.locals = 5;
    f
}

/// A store at a variable offset keeps the bytes that it can reach in memory,
/// not a member beside them. It keeps the object whole if the member is in
/// its reach, if the reach goes past the object, and if the address goes on.
#[test]
fn an_index_with_a_bound_keeps_only_its_array() {
    let mut f = array_and_count(3, Vec::new());
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1);
    assert_eq!(
        (split[0].keys.clone(), split[0].address_live),
        (alloc::vec![(32, 8)], true)
    );
    assert!(matches!(f.insts[8], Inst::LoadLocal { .. }));
    assert!(matches!(f.insts[9], Inst::Load { addr: 1, .. }));
    assert!(matches!(f.insts[7], Inst::Store { addr: 6, .. }));

    for (mask, extra) in [
        (7, Vec::new()),
        (i64::MAX, Vec::new()),
        (3, alloc::vec![store(0, 6)]),
        (3, alloc::vec![add_imm(6, 8), store(11, 0)]),
    ] {
        let mut f = array_and_count(mask, extra.clone());
        assert!(split_objects(&mut f, 64).is_empty(), "{mask} {extra:?}");
    }
}

/// A read at an offset that nothing bounds can be of any byte of the object and changes
/// none: a member beside the elements becomes a value, and its stores go to the object as
/// well. A write at such an offset can change the member.
#[test]
fn an_index_without_a_bound_may_read_beside_a_member() {
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    for (access, splits) in [(load(6), 1), (store(6, 0), 0)] {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            },
            Inst::LocalAddr(-5),
            add_imm(1, 24), // v2: the address of the position
            store(2, 0),
            load(2), // v4: the position
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: 4,
                rhs_imm: 3,
            },
            add(1, 5), // v6: the address of the element there
            access,
            add_imm(4, 1),
            store(2, 8),
            load(2),
            add(4, 10),
        ];
        let mut f = func(insts, Terminator::Return(Some(11)), alloc::vec![(-5, 5)]);
        f.n_params = 1;
        f.locals = 5;
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), splits);
        let count = |is: fn(&Inst) -> bool| f.insts.iter().filter(|i| is(i)).count();
        let stores = count(|i| matches!(i, Inst::Store { .. }));
        let loads = count(|i| matches!(i, Inst::Load { .. }));
        let values = count(|i| matches!(i, Inst::StoreLocal { .. } | Inst::LoadLocal { .. }));
        if splits == 0 {
            assert_eq!((stores, loads, values), (3, 2, 0));
            continue;
        }
        assert_eq!(
            (split[0].keys.clone(), split[0].address_live),
            (alloc::vec![(24, 8)], true)
        );
        assert_eq!((stores, loads, values), (2, 1, 4));
    }
}

/// A merge or a comparison of the object's address that nothing reads, as a
/// fold leaves behind, is no use of the address. One that is read is.
#[test]
fn an_unread_value_does_not_keep_an_object() {
    let phi = Inst::Phi {
        incoming: alloc::vec![(0, 1), (0, 4)],
        kind: LoadKind::I64,
    };
    let test = Inst::BinopI {
        op: BinOp::Eq,
        lhs: 1,
        rhs_imm: 0,
    };
    for user in [phi, test] {
        for (returned, splits) in [(12, 1), (13, 0)] {
            let mut insts = two_elem_array().insts.to_vec();
            insts.push(user.clone());
            let end = Terminator::Return(Some(returned));
            let mut f = func(insts, end, alloc::vec![(-2, 2)]);
            assert_eq!(split_objects(&mut f, 64).len(), splits, "{user:?}");
        }
    }
}

#[test]
fn dead_local_addr_neutralized() {
    let mut f = two_elem_array();
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1);
    assert_eq!(
        (split[0].base, split[0].slots.clone()),
        (-2, alloc::vec![-2, -1])
    );
    // Store/Load rewritten to per-element slots (-2 for a[0], -1 for a[1]).
    assert!(matches!(
        f.insts[2],
        Inst::StoreLocal {
            disp: 0,
            off: -2,
            ..
        }
    ));
    assert!(matches!(
        f.insts[6],
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    assert!(matches!(
        f.insts[8],
        Inst::LoadLocal {
            disp: 0,
            off: -2,
            ..
        }
    ));
    assert!(matches!(
        f.insts[11],
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            ..
        }
    ));
    // Base-address instructions (LocalAddr + Add) neutralized.
    for id in [1usize, 4, 5, 7, 9, 10] {
        assert!(
            matches!(f.insts[id], Inst::Imm(0)),
            "address expr v{id} must be neutralized, got {:?}",
            f.insts[id]
        );
    }
}

#[test]
fn over_budget_object_not_split() {
    // The two-element array needs 2 register slots; a budget of 1
    // leaves it memory-resident (the re-run would spill it back).
    let mut f = two_elem_array();
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 1);
    assert!(split.is_empty(), "over-budget object must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// Two objects whose joint demand exceeds the budget while each fits it
/// split in one round: the budget bounds what one object's fields take.
#[test]
fn budget_bounds_each_object_not_the_round() {
    let mut insts = two_elem_array().insts;
    let k = insts.len() as ValueId;
    // One-cell object at -3: store then load one 8-byte field.
    insts.push(Inst::Imm(9)); //          v13
    insts.push(Inst::LocalAddr(-3)); //   v14
    insts.push(store(k + 1, k)); //       v15
    insts.push(Inst::LocalAddr(-3)); //   v16
    insts.push(load(k + 3)); //           v17
    insts.push(Inst::Binop {
        op: BinOp::Add,
        lhs: 12,
        rhs: k + 4,
    }); //                                v18
    let mut f = func(
        insts.to_vec(),
        Terminator::Return(Some(k + 5)),
        alloc::vec![(-2, 2), (-3, 1)],
    );
    let split = split_objects(&mut f, 2);
    assert_eq!(
        split
            .iter()
            .map(|s| (s.base, s.slots.clone()))
            .collect::<Vec<_>>(),
        alloc::vec![(-3, alloc::vec![-3]), (-2, alloc::vec![-2, -1])],
        "each object fits the budget on its own"
    );
}

/// A 4-byte load or store at `disp` through the address `addr`.
fn load32(addr: ValueId, disp: i32) -> Inst {
    Inst::Load {
        addr,
        disp,
        kind: LoadKind::I32,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}
/// A float load of the bytes at `disp`: read where an integer store
/// writes, the type pun keeps its field in the frame.
fn pun(addr: ValueId, disp: i32, kind: LoadKind) -> Inst {
    Inst::Load {
        addr,
        disp,
        kind,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}
fn store32(addr: ValueId, disp: i32, value: ValueId) -> Inst {
    Inst::Store {
        addr,
        disp,
        value,
        kind: StoreKind::I32,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

/// Two 4-byte fields share one cell, so they take fresh slots. Both are
/// read as floats and stay in the frame after the mem2reg re-run, two
/// cells for an object of one: the retry leaves both in the object,
/// which has nothing left to give up, and the round's other object
/// promotes.
#[test]
fn fields_stranded_past_the_object_size_stay_in_it() {
    let mut insts = two_elem_array().insts;
    let k = insts.len() as ValueId;
    insts.push(Inst::LocalAddr(-3)); // k
    insts.push(Inst::Imm(9)); //         k+1
    insts.push(pun(k, 0, LoadKind::F32)); // k+2
    insts.push(pun(k, 4, LoadKind::F32)); // k+3
    insts.push(store32(k, 0, k + 1)); // k+4
    insts.push(store32(k, 4, k + 1)); // k+5
    insts.push(Inst::Binop {
        op: BinOp::Add,
        lhs: k + 2,
        rhs: k + 3,
    }); //                               k+6
    insts.push(Inst::Binop {
        op: BinOp::Add,
        lhs: 12,
        rhs: k + 6,
    }); //                               k+7
    let mut f = func(
        insts.to_vec(),
        Terminator::Return(Some(k + 7)),
        alloc::vec![(-2, 2), (-3, 1)],
    );
    let promoted = run(&mut f, 64);
    assert_eq!(promoted, alloc::vec![-2], "the array still promotes");
    assert!(
        matches!(f.insts[k as usize], Inst::LocalAddr(-3))
            && matches!(f.insts[k as usize + 2], Inst::Load { .. })
            && matches!(f.insts[k as usize + 4], Inst::Store { .. }),
        "the object keeps its memory accesses: {:?}",
        f.insts
    );
}

/// One field of a one-cell object stays in a fresh slot and the other
/// is lifted: a cell for an object of one, so the retry leaves the first
/// field in the object and moves only the second.
#[test]
fn a_stranded_field_stays_in_its_object() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2),      // v0
        Inst::Imm(9),             // v1
        pun(0, 0, LoadKind::F32), // v2
        store32(0, 4, 1),         // v3
        load32(0, 4),             // v4
        store32(0, 0, 1),         // v5
        Inst::Binop {
            op: BinOp::Add,
            lhs: 2,
            rhs: 4,
        }, // v6
    ];
    let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 1)]);
    let promoted = run(&mut f, 64);
    assert!(promoted.is_empty(), "the object keeps its storage");
    assert!(
        matches!(f.insts[0], Inst::LocalAddr(-2))
            && matches!(f.insts[2], Inst::Load { disp: 0, .. })
            && matches!(f.insts[6], Inst::Binop { lhs: 2, rhs: 1, .. }),
        "the stranded field reads memory, the other its stored value: {:?}",
        f.insts
    );
}

/// A field read before any store holds an indeterminate value there,
/// which mem2reg supplies: both fields lift and the object goes.
#[test]
fn a_field_read_before_any_store_lifts_with_its_object() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        Inst::Imm(9),        // v1
        load32(0, 0),        // v2
        store32(0, 4, 1),    // v3
        load32(0, 4),        // v4
        store32(0, 0, 1),    // v5
        Inst::Binop {
            op: BinOp::Add,
            lhs: 2,
            rhs: 4,
        }, // v6
    ];
    let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 1)]);
    assert_eq!(run(&mut f, 64), alloc::vec![-2]);
    assert!(
        matches!(f.insts[2], Inst::Undef)
            && matches!(f.insts[6], Inst::Binop { lhs: 2, rhs: 1, .. }),
        "{:?}",
        f.insts
    );
}

/// A two-cell object with one field left in a fresh slot and two lifted
/// frees more cells than it keeps: the split stands.
#[test]
fn a_stranded_field_within_the_object_size_keeps_the_split() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2),      // v0
        Inst::Imm(9),             // v1
        pun(0, 0, LoadKind::F32), // v2
        store32(0, 4, 1),         // v3
        add_imm(0, 8),            // v4
        store(4, 1),              // v5
        load32(0, 4),             // v6
        load(4),                  // v7
        store32(0, 0, 1),         // v8
        Inst::Binop {
            op: BinOp::Add,
            lhs: 2,
            rhs: 6,
        }, // v9
        Inst::Binop {
            op: BinOp::Add,
            lhs: 9,
            rhs: 7,
        }, // v10
    ];
    let mut f = func(insts, Terminator::Return(Some(10)), alloc::vec![(-2, 2)]);
    let promoted = run(&mut f, 64);
    assert!(promoted.is_empty(), "one field stays in the frame");
    assert!(
        matches!(f.insts[0], Inst::Imm(0))
            && matches!(f.insts[2], Inst::LoadLocal { disp: 0,  off, .. } if off < -4),
        "the object gives up its storage and the stranded field reads its slot: {:?}",
        f.insts
    );
}

/// A field on its object's own cell that mem2reg leaves in the frame
/// keeps the split: the slot names the storage the field already had.
#[test]
fn own_cell_left_in_the_frame_keeps_its_split() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2),      // v0
        pun(0, 0, LoadKind::F32), // v1
        Inst::Imm(3),             // v2
        store32(0, 0, 2),         // v3
    ];
    let mut f = func(insts, Terminator::Return(Some(1)), alloc::vec![(-2, 1)]);
    let promoted = run(&mut f, 64);
    assert!(promoted.is_empty(), "nothing is lifted");
    assert!(
        matches!(
            f.insts[1],
            Inst::LoadLocal {
                disp: 0,
                off: -2,
                ..
            }
        ) && matches!(
            f.insts[3],
            Inst::StoreLocal {
                disp: 0,
                off: -2,
                ..
            }
        ),
        "the field reads and writes its cell: {:?}",
        f.insts
    );
}

#[test]
fn runtime_index_object_not_split() {
    // a[0]=v0 (constant), then a load at a runtime offset.
    let insts = alloc::vec![
        Inst::Imm(5),        // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2 a[0]=5
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        }, // v3 runtime k
        Inst::LocalAddr(-2), // v4
        Inst::Binop {
            op: BinOp::Add,
            lhs: 4,
            rhs: 3,
        }, // v5 &a[k] (runtime)
        load(5),             // v6
    ];
    let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 2)]);
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 64);
    assert!(split.is_empty(), "runtime-index object must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

#[test]
fn escaped_address_object_not_split() {
    // Const-index stores plus the base address escaping through the
    // terminator: the whole object must stay memory-resident.
    let insts = alloc::vec![
        Inst::Imm(5),        // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2 a[0]=5
        Inst::LocalAddr(-2), // v3 escapes below
    ];
    let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 2)]);
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 64);
    assert!(split.is_empty(), "escaped-address object must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

#[test]
fn function_without_candidate_objects_untouched() {
    // No multi-cell locals: nothing to scalarize, and the mem2reg
    // re-run never fires.
    let insts = alloc::vec![
        Inst::Imm(1),
        Inst::LoadLocal {
            disp: 0,
            off: 2,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let mut f = func(insts, Terminator::Return(Some(1)), alloc::vec![]);
    let before = alloc::format!("{:?}", f.insts);
    let promoted = run(&mut f, 64);
    assert!(promoted.is_empty());
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// A struct with a 4-byte member at offset 0 and an 8-byte member at
/// offset 8: the fields are not slot-pitch aligned as a group, so
/// each takes a fresh slot.
#[test]
fn sub_word_fields_take_fresh_slots() {
    let insts = alloc::vec![
        Inst::Imm(3),        // v0
        Inst::LocalAddr(-4), // v1
        Inst::Store {
            addr: 1,
            disp: 0,
            value: 0,
            kind: StoreKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v2 s.state = 3
        Inst::LocalAddr(-4), // v3
        Inst::Load {
            addr: 3,
            disp: 0,
            kind: LoadKind::U32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v4 s.state
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-4, 4)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the struct splits");
    // Offset 0 is a lone 8-aligned field, so it reuses cell 0.
    assert!(matches!(
        f.insts[2],
        Inst::StoreLocal {
            disp: 0,
            off: -4,
            kind: StoreKind::I32,
            ..
        }
    ));
    assert!(matches!(
        f.insts[4],
        Inst::LoadLocal {
            disp: 0,
            off: -4,
            kind: LoadKind::U32,
            ..
        }
    ));
}

/// A one-cell aggregate splits and promotes end to end: both
/// members are lifted and the base slot is reported fully promoted.
#[test]
fn one_cell_aggregate_promotes_through_run() {
    let insts = alloc::vec![
        Inst::Imm(1),        // v0
        Inst::LocalAddr(-2), // v1
        Inst::Store {
            addr: 1,
            disp: 0,
            value: 0,
            kind: StoreKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v2
        Inst::Imm(2),        // v3
        Inst::LocalAddr(-2), // v4
        Inst::Store {
            addr: 4,
            disp: 4,
            value: 3,
            kind: StoreKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v5
        Inst::LocalAddr(-2), // v6
        Inst::Load {
            addr: 6,
            disp: 0,
            kind: LoadKind::U32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v7
        Inst::LocalAddr(-2), // v8
        Inst::Load {
            addr: 8,
            disp: 4,
            kind: LoadKind::U32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v9
        Inst::Binop {
            op: BinOp::Add,
            lhs: 7,
            rhs: 9,
        }, // v10
    ];
    let mut f = func(insts, Terminator::Return(Some(10)), alloc::vec![(-2, 1)]);
    let promoted = run(&mut f, 64);
    assert_eq!(promoted, alloc::vec![-2], "the one-cell base promotes");
    assert!(
        !f.insts
            .iter()
            .any(|i| matches!(i, Inst::Store { .. } | Inst::StoreLocal { disp: 0, .. })),
        "no member store survives: {:?}",
        f.insts
    );
    // The re-run forwarded both member loads to the stored values.
    assert!(
        f.insts.iter().any(|i| matches!(
            i,
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 3,
            }
        )),
        "the sum reads the stored values directly: {:?}",
        f.insts
    );
}

/// Two fields inside one 8-byte cell cannot reuse the object's
/// storage; both take fresh slots below the existing frame.
#[test]
fn fields_sharing_a_cell_take_fresh_slots() {
    let insts = alloc::vec![
        Inst::Imm(1),        // v0
        Inst::LocalAddr(-2), // v1
        Inst::Store {
            addr: 1,
            disp: 0,
            value: 0,
            kind: StoreKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v2
        Inst::LocalAddr(-2), // v3
        Inst::Store {
            addr: 3,
            disp: 4,
            value: 0,
            kind: StoreKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v4
        Inst::LocalAddr(-2), // v5
        Inst::Load {
            addr: 5,
            disp: 4,
            kind: LoadKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v6
    ];
    let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 1)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1);
    let slots = &split[0].slots;
    assert!(
        slots.iter().all(|&s| s < -4),
        "fields sharing a cell take fresh slots, got {slots:?}"
    );
}

/// A narrower access inside a field reads the field's low bytes: the
/// 4-byte load of an 8-byte store's bytes is the sign extension of the
/// field's value.
#[test]
fn a_narrower_access_inside_a_field_reads_its_bytes() {
    let insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64
        }, // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2 8-byte store at 0
        Inst::LocalAddr(-2), // v3
        Inst::Load {
            addr: 3,
            disp: 0,
            kind: LoadKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v4 4-byte load at 0
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 1)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "{:?}", f.insts);
    let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
        panic!("{:?}", f.insts)
    };
    let Inst::Extend {
        value,
        kind: LoadKind::I32,
        ..
    } = f.insts[r as usize]
    else {
        panic!("{:?}", f.insts)
    };
    assert!(
        matches!(
            f.insts[value as usize],
            Inst::LoadLocal {
                kind: LoadKind::I64,
                ..
            }
        ),
        "{:?}",
        f.insts
    );
}

/// An access reaching past the field it starts in leaves the object in
/// memory: the fields do not partition it.
#[test]
fn overlapping_widths_not_split() {
    let insts = alloc::vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64
        }, // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2 8-byte store at 0
        Inst::LocalAddr(-2), // v3
        Inst::Load {
            addr: 3,
            disp: 6,
            kind: LoadKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v4 4-byte load at 6
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 64);
    assert!(split.is_empty(), "overlapping widths must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// A store of an immediate spanning a narrower field is
/// object-granularity initialization -- what an aggregate's zero
/// fill emits per cell -- and decomposes into a store of the bytes
/// that land on each field, which is what lets the object split.
#[test]
fn constant_fill_over_a_narrower_field_splits() {
    let insts = alloc::vec![
        Inst::Imm(0x9abc_def0_1234_5678u64 as i64), // v0
        Inst::LocalAddr(-2),                        // v1
        store(1, 0),                                // v2 8-byte fill at 0
        Inst::LocalAddr(-2),                        // v3
        Inst::Load {
            addr: 3,
            disp: 0,
            kind: LoadKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v4 4-byte load at 0
        Inst::Load {
            addr: 3,
            disp: 4,
            kind: LoadKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v5 4-byte load at 4
        Inst::Binop {
            op: BinOp::Add,
            lhs: 4,
            rhs: 5,
        }, // v6
    ];
    let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 1)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the fill must not block the split");
    // The fill became one immediate + store per field, little-endian:
    // the low word to the field at 0, the high word to the field at 4.
    let imms: Vec<i64> = f
        .insts
        .iter()
        .filter_map(|i| match i {
            Inst::Imm(k) => Some(*k),
            _ => None,
        })
        .collect();
    assert!(
        imms.contains(&0x1234_5678) && imms.contains(&(0x9abc_def0u32 as i32 as i64)),
        "each field takes the bytes of the constant that land on it: {imms:x?}"
    );
    assert!(
        !f.insts.iter().any(|i| matches!(i, Inst::Store { .. })),
        "no address-based store survives the split"
    );
}

/// A store of an immediate that is itself a field keeps its width:
/// demotion is for a store spanning more than one field, so an
/// ordinary constant member assignment stays a plain access.
#[test]
fn constant_store_matching_a_field_stays_an_access() {
    let insts = alloc::vec![
        Inst::Imm(7),        // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2 8-byte store at 0
        Inst::LocalAddr(-2), // v3
        load(3),             // v4 8-byte load at 0
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 1)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1);
    assert!(
        f.insts.iter().any(|i| matches!(
            i,
            Inst::StoreLocal {
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                ..
            }
        )),
        "the store keeps its own value and width: {:?}",
        f.insts
    );
}

/// A template `Mcpy` filling the object decomposes into a per-field
/// load from the template plus a store to the field slot.
#[test]
fn block_initializer_splits_into_field_copies() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        Inst::ImmData(64),   // v1
        Inst::Mcpy {
            dst: 0,
            src: 1,
            size: 16,
            align: 8
        }, // v2
        Inst::LocalAddr(-2), // v3
        Inst::Load {
            addr: 3,
            disp: 8,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v4
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the initialized object splits");
    // The Mcpy became one load/store pair for the single live field.
    let pairs: Vec<_> = f
        .insts
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, Inst::StoreLocal { disp: 0, .. }))
        .collect();
    assert_eq!(pairs.len(), 1, "one field copy, got {:?}", f.insts);
    let (si, _) = pairs[0];
    assert!(
        matches!(
            f.insts[si - 1],
            Inst::Load {
                addr: 1,
                disp: 8,
                kind: LoadKind::I64,
                ..
            }
        ),
        "field copy reads the template at the field offset, got {:?}",
        f.insts[si - 1]
    );
    // The block range covers the grown tape.
    assert_eq!(f.blocks[0].inst_range, 0..f.insts.len() as u32);
}

/// A field past the displacement a byte load encodes keeps it; the
/// emitter picks the address form.
#[test]
fn far_field_copy_reads_at_its_displacement() {
    let insts = alloc::vec![
        Inst::LocalAddr(-1126), // v0
        Inst::ImmData(64),      // v1
        Inst::Mcpy {
            dst: 0,
            src: 1,
            size: 9004,
            align: 4
        }, // v2
        Inst::LocalAddr(-1126), // v3
        Inst::Load {
            addr: 3,
            disp: 8192,
            kind: LoadKind::U8,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v4
    ];
    let mut f = func(
        insts,
        Terminator::Return(Some(4)),
        alloc::vec![(-1126, 1126)],
    );
    f.locals = 1126;
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the object splits");
    assert!(
        f.insts.iter().any(|i| matches!(
            i,
            Inst::Load {
                addr: 1,
                disp: 8192,
                ..
            }
        )),
        "the field is read at its displacement: {:?}",
        f.insts
    );
    assert!(
        !f.insts.iter().any(|i| matches!(i, Inst::BinopI { .. })),
        "no address is added for the field: {:?}",
        f.insts
    );
}

/// A field copied out past the displacement a byte store encodes keeps
/// it through the copy's destination.
#[test]
fn far_field_copy_out_writes_at_its_displacement() {
    let insts = alloc::vec![
        Inst::Imm(3),          // v0
        Inst::LocalAddr(-601), // v1
        Inst::Store {
            addr: 1,
            disp: 4800,
            value: 0,
            kind: StoreKind::I8,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v2
        Inst::ImmData(64),     // v3
        Inst::Mcpy {
            dst: 3,
            src: 1,
            size: 4808,
            align: 1
        }, // v4
    ];
    let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-601, 601)]);
    f.locals = 601;
    let split = split_objects(&mut f, 1024);
    assert_eq!(split.len(), 1, "the object splits");
    let dst = f
        .insts
        .iter()
        .position(|i| matches!(i, Inst::ImmData(64)))
        .expect("the destination") as ValueId;
    assert!(
        f.insts.iter().any(|i| matches!(
            i,
            Inst::Store {
                addr,
                disp: 4800,
                ..
            } if *addr == dst
        )),
        "the field is written through the destination at its displacement: {:?}",
        f.insts
    );
    assert!(
        !f.insts.iter().any(|i| matches!(i, Inst::BinopI { .. })),
        "no address is added for the field: {:?}",
        f.insts
    );
}

/// A block copy reading the object stores each field in its span
/// through the copy's destination, read from the field's slot.
#[test]
fn block_copy_out_of_object_stores_its_fields() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        Inst::ImmData(64),   // v1
        Inst::Mcpy {
            dst: 1,
            src: 0,
            size: 16,
            align: 8
        }, // v2
        Inst::LocalAddr(-2), // v3
        load(3),             // v4
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the object splits");
    assert!(
        matches!(
            f.insts[2],
            Inst::LoadLocal {
                disp: 0,
                off: -2,
                ..
            }
        ) && matches!(
            f.insts[3],
            Inst::Store {
                addr: 1,
                disp: 0,
                kind: StoreKind::I64,
                ..
            }
        ),
        "the field moves through the destination: {:?}",
        f.insts
    );
    assert!(!f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })));
}

/// A copy that starts inside an object fills the members from there on. Two
/// objects that both split move the members slot to slot.
#[test]
fn a_copy_into_the_middle_of_an_object_fills_its_members() {
    let copy = |dst, src| Inst::Mcpy {
        dst,
        src,
        size: 16,
        align: 8,
    };
    let insts = alloc::vec![
        Inst::ImmData(64),   // v0
        Inst::LocalAddr(-2), // v1  a, two cells
        copy(1, 0),          // v2
        load(1),             // v3
        Inst::LocalAddr(-5), // v4  b, three cells
        store(4, 3),         // v5
        add_imm(4, 8),       // v6
        copy(6, 1),          // v7  b[1..] = a
        add_imm(4, 16),      // v8
        load(8),             // v9
        load(6),             // v10
        Inst::Binop {
            op: BinOp::Add,
            lhs: 9,
            rhs: 10,
        }, // v11
        load(4),             // v12
        Inst::Binop {
            op: BinOp::Add,
            lhs: 11,
            rhs: 12,
        }, // v13
    ];
    let objects = alloc::vec![(-2, 2), (-5, 3)];
    let mut f = func(insts, Terminator::Return(Some(13)), objects);
    f.locals = 5;
    let mut promoted = run(&mut f, 64);
    promoted.sort_unstable();
    assert_eq!(promoted, [-5, -2]);
    assert!(!f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })));
    // One past the end of the object is no part of it.
    let past = alloc::vec![
        Inst::ImmData(64),
        Inst::LocalAddr(-2),
        add_imm(1, 8),
        copy(2, 0),
        load(2)
    ];
    let mut f = func(past, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
    assert!(split_objects(&mut f, 64).is_empty());
}

/// A copy of bytes that may lie anywhere is taken apart where the target
/// reads a word at any address, and the reads say what they know.
#[test]
fn an_unaligned_copy_splits_where_the_target_allows_it() {
    let insts = alloc::vec![
        Inst::ImmData(65),   // v0
        Inst::LocalAddr(-2), // v1
        Inst::Mcpy {
            dst: 1,
            src: 0,
            size: 16,
            align: 1
        }, // v2
        load(1),             // v3
    ];
    for unaligned in [false, true] {
        let object = alloc::vec![(-2, 2)];
        let mut f = func(insts.clone(), Terminator::Return(Some(3)), object);
        let regs = Budget {
            unaligned,
            ..regs(64)
        };
        let none = (&FootprintMap::new(), &BTreeSet::new(), &BTreeMap::new());
        let round = super::split_objects(&mut f, regs, none.0, none.1, none.2, &mut None);
        assert_eq!(round.splits.len(), usize::from(unaligned));
        let marked = (f.insts.iter()).filter(|i| {
            matches!(
                i,
                Inst::Load {
                    addr: 0,
                    align: 1,
                    ..
                }
            )
        });
        assert_eq!(marked.count(), usize::from(unaligned));
    }
}

/// Bytes a block initializer defines and no access names take fields
/// of their own when a copy reads them out.
#[test]
fn copy_out_of_initialized_bytes_takes_fields_for_them() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        Inst::ImmData(64),   // v1
        Inst::Mcpy {
            dst: 0,
            src: 1,
            size: 16,
            align: 8
        }, // v2
        Inst::ImmData(128),  // v3
        Inst::Mcpy {
            dst: 3,
            src: 0,
            size: 16,
            align: 8
        }, // v4
    ];
    let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 2)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the object splits");
    let dst = f
        .insts
        .iter()
        .position(|i| matches!(i, Inst::ImmData(128)))
        .expect("the destination") as ValueId;
    let fills = f
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::StoreLocal { disp: 0, .. }))
        .count();
    let outs = f
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::Store { addr, .. } if *addr == dst))
        .count();
    assert_eq!(
        (fills, outs),
        (2, 2),
        "two words in, two out: {:?}",
        f.insts
    );
    assert!(!f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })));
}

/// A copy onto the same bytes of the object changes nothing and goes.
#[test]
fn copy_onto_its_own_bytes_is_dropped() {
    let insts = alloc::vec![
        Inst::Imm(5),        // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2
        Inst::LocalAddr(-2), // v3
        Inst::Mcpy {
            dst: 3,
            src: 1,
            size: 8,
            align: 8
        }, // v4
        load(1),             // v5
    ];
    let mut f = func(insts, Terminator::Return(Some(5)), alloc::vec![(-2, 1)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the object splits");
    assert!(
        matches!(f.insts[4], Inst::Imm(0)),
        "the copy goes: {:?}",
        f.insts
    );
}

/// A copy between two spans of one object is not modeled.
#[test]
fn copy_within_one_object_not_split() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        add_imm(0, 8),       // v1
        Inst::Mcpy {
            dst: 1,
            src: 0,
            size: 8,
            align: 8
        }, // v2
        load(1),             // v3
    ];
    let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 2)]);
    let before = alloc::format!("{:?}", f.insts);
    assert!(
        split_objects(&mut f, 64).is_empty(),
        "the object must not split"
    );
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// An FP field in a copy's span moves at its FP kind.
#[test]
fn fp_field_copied_out_moves_at_its_kind() {
    let insts = alloc::vec![
        Inst::Imm(0),        // v0
        Inst::LocalAddr(-2), // v1
        Inst::Store {
            addr: 1,
            disp: 0,
            value: 0,
            kind: StoreKind::F64,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v2
        Inst::ImmData(64),   // v3
        Inst::Mcpy {
            dst: 3,
            src: 1,
            size: 8,
            align: 8
        }, // v4
    ];
    let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 1)]);
    assert_eq!(split_objects(&mut f, 64).len(), 1, "the object splits");
    assert!(
        f.insts.iter().any(|i| matches!(
            i,
            Inst::Store {
                addr: 3,
                kind: StoreKind::F64,
                ..
            }
        )) && !f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })),
        "the field is stored through the destination at F64: {:?}",
        f.insts
    );
}

/// A zero fill decomposes into a store of the zero at an FP field's kind.
#[test]
fn fp_field_filled_at_its_kind() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        Inst::Mzero {
            dst: 0,
            size: 8,
            align: 8
        }, // v1
        Inst::Load {
            addr: 0,
            disp: 0,
            kind: LoadKind::F64,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v2
    ];
    let mut f = func(insts, Terminator::Return(Some(2)), alloc::vec![(-2, 1)]);
    assert_eq!(split_objects(&mut f, 64).len(), 1, "the object splits");
    assert!(
        f.insts.iter().any(|i| matches!(
            i,
            Inst::StoreLocal {
                disp: 0,
                kind: StoreKind::F64,
                ..
            }
        )),
        "the zero is stored at F64: {:?}",
        f.insts
    );
}

/// An FP field a copy initializes keeps its object.
#[test]
fn fp_field_under_a_copy_keeps_its_object() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        Inst::ImmData(64),   // v1
        Inst::Mcpy {
            dst: 0,
            src: 1,
            size: 8,
            align: 8
        }, // v2
        Inst::Load {
            addr: 0,
            disp: 0,
            kind: LoadKind::F64,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v3
    ];
    let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 1)]);
    let before = alloc::format!("{:?}", f.insts);
    assert!(
        split_objects(&mut f, 64).is_empty(),
        "the object must not split"
    );
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// A copy into another candidate whose fields in the copied span differ
/// from its source's keeps the source in memory: the destination splits
/// first and decomposes the copy into its loads.
#[test]
fn copy_into_another_candidate_keeps_its_source_this_round() {
    let insts = alloc::vec![
        Inst::Imm(5),        // v0
        Inst::LocalAddr(-2), // v1
        store32(1, 0, 0),    // v2 source fields
        store32(1, 4, 0),    // v3
        Inst::LocalAddr(-4), // v4
        Inst::Mcpy {
            dst: 4,
            src: 1,
            size: 8,
            align: 8
        }, // v5
        load(4),             // v6 destination field
    ];
    let mut f = func(
        insts,
        Terminator::Return(Some(6)),
        alloc::vec![(-2, 1), (-4, 1)],
    );
    let split = split_objects(&mut f, 64);
    assert_eq!(
        split.iter().map(|s| s.base).collect::<Vec<_>>(),
        alloc::vec![-4],
        "only the destination splits this round"
    );
}

/// Two objects copied into each other with the same fields split in one
/// round, and each copy moves the field from slot to slot: the objects
/// of a swap through a temporary wait on no one.
#[test]
fn copies_between_objects_of_the_same_fields_move_slot_to_slot() {
    let swap = || {
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2
            Inst::LocalAddr(-4), // v3
            Inst::Mcpy {
                dst: 3,
                src: 1,
                size: 8,
                align: 8
            }, // v4 -4 = -2
            Inst::Mcpy {
                dst: 1,
                src: 3,
                size: 8,
                align: 8
            }, // v5 -2 = -4
            load(1),             // v6
            load(3),             // v7
            Inst::Binop {
                op: BinOp::Add,
                lhs: 6,
                rhs: 7,
            }, // v8
        ];
        func(
            insts,
            Terminator::Return(Some(8)),
            alloc::vec![(-2, 1), (-4, 1)],
        )
    };
    let mut f = swap();
    let split = split_objects(&mut f, 64);
    assert_eq!(
        split.iter().map(|s| s.base).collect::<Vec<_>>(),
        alloc::vec![-4, -2],
        "both objects split"
    );
    let moves: Vec<(i64, i64)> = (1..f.insts.len())
        .filter_map(|i| match (&f.insts[i - 1], &f.insts[i]) {
            (Inst::LoadLocal { off: from, .. }, Inst::StoreLocal { off: to, value, .. })
                if *value as usize == i - 1 =>
            {
                Some((*from, *to))
            }
            _ => None,
        })
        .collect();
    assert_eq!(moves, alloc::vec![(-2, -4), (-4, -2)], "{:?}", f.insts);
    assert!(
        !(f.insts.iter()).any(|i| matches!(
            i,
            Inst::Mcpy { .. } | Inst::Load { .. } | Inst::Store { .. } | Inst::LocalAddr(_)
        )),
        "no access reaches memory: {:?}",
        f.insts
    );
    let mut f = swap();
    assert_eq!(run(&mut f, 64), alloc::vec![-4, -2], "both promote");
}

/// A copy into a candidate declined for its own use (its address reaches
/// the terminator) stores the source's fields into its memory.
#[test]
fn copy_into_a_declined_candidate_splits_its_source() {
    let insts = alloc::vec![
        Inst::Imm(5),        // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2 source field
        Inst::LocalAddr(-4), // v3
        Inst::Mcpy {
            dst: 3,
            src: 1,
            size: 8,
            align: 8
        }, // v4
    ];
    let mut f = func(
        insts,
        Terminator::Return(Some(3)),
        alloc::vec![(-2, 1), (-4, 1)],
    );
    let split = split_objects(&mut f, 64);
    assert_eq!(
        split.iter().map(|s| s.base).collect::<Vec<_>>(),
        alloc::vec![-2],
        "the source splits"
    );
    assert!(
        matches!(f.insts[3], Inst::LocalAddr(-4))
            && f.insts.iter().any(|i| matches!(
                i,
                Inst::Store {
                    addr: 3,
                    disp: 0,
                    ..
                }
            ))
            && !f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })),
        "the copy stores the field into the declined object: {:?}",
        f.insts
    );
}

/// A copy out of sixteen byte fields moves sixteen values where the block
/// copy takes two words: past the caller-saved file it keeps the copy.
#[test]
fn copy_out_moving_more_values_than_scratch_registers_keeps_its_block_copy() {
    let shape = || {
        let mut insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            }, // v0
            Inst::LocalAddr(-2), // v1
        ];
        for disp in 0..16 {
            insts.push(Inst::Store {
                addr: 1,
                disp,
                value: 0,
                kind: StoreKind::I8,
                volatile: false,
                align: 0,
                pc_rel: false,
            });
        }
        insts.push(Inst::ImmData(64));
        let dst = insts.len() as ValueId - 1;
        insts.push(Inst::Mcpy {
            dst,
            src: 1,
            size: 16,
            align: 1,
        });
        func(insts, Terminator::Return(Some(0)), alloc::vec![(-2, 2)])
    };
    let split = |caller: usize| {
        let mut f = shape();
        let regs = Budget {
            usable: 64,
            fields: 64,
            caller,
            unaligned: false,
        };
        let n = super::split_objects(
            &mut f,
            regs,
            &FootprintMap::new(),
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut None,
        )
        .splits
        .len();
        (n, f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })))
    };
    assert_eq!(split(16), (0, true), "sixteen values fill the file");
    assert_eq!(
        split(17),
        (1, false),
        "with a spare register the copy splits"
    );
}

/// A round asks for another before promotion when an object it left waits
/// on a copy the round decomposed, and not when nothing it declined can
/// split without promotion.
#[test]
fn round_reports_work_left_for_the_next_round() {
    let more = |f: &mut FunctionSsa, budget: usize| {
        super::split_objects(
            f,
            regs(budget),
            &FootprintMap::new(),
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut None,
        )
        .more
    };
    let chain = || {
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store32(1, 0, 0),    // v2 source fields
            store32(1, 4, 0),    // v3
            Inst::LocalAddr(-4), // v4
            Inst::Mcpy {
                dst: 4,
                src: 1,
                size: 8,
                align: 8
            }, // v5
            load(4),             // v6 destination field
        ];
        func(
            insts,
            Terminator::Return(Some(6)),
            alloc::vec![(-2, 1), (-4, 1)],
        )
    };
    assert!(more(&mut chain(), 64), "the source waits on the copy");
    let mut f = two_elem_array();
    let mut insts = f.insts.clone();
    let k = insts.len() as ValueId;
    insts.push(Inst::LocalAddr(-3)); // k
    insts.push(load(k)); //             k+1
    insts.push(Inst::Binop {
        op: BinOp::Add,
        lhs: 12,
        rhs: k + 1,
    }); //                              k+2
    f = func(
        insts.to_vec(),
        Terminator::Return(Some(k + 2)),
        alloc::vec![(-2, 2), (-3, 1)],
    );
    assert!(
        !more(&mut f, 2),
        "an object within the budget splits at once"
    );
    assert!(!more(&mut two_elem_array(), 64), "nothing is left");
}

/// An object whose address expressions have no consumer gives them up.
#[test]
fn object_nothing_reaches_gives_up_its_address() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        add_imm(0, 8),       // v1
        Inst::Imm(1),        // v2
    ];
    let mut f = func(insts, Terminator::Return(Some(2)), alloc::vec![(-2, 2)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the object goes");
    assert!(split[0].slots.is_empty(), "with no field to move");
    assert!(
        matches!(f.insts[0], Inst::Imm(0)) && matches!(f.insts[1], Inst::Imm(0)),
        "its address expressions are neutralized: {:?}",
        f.insts
    );
}

/// An object of `cells` cells written at 0 and 8, then copied out
/// through a pointer parameter.
fn copied_out(cells: i64) -> FunctionSsa {
    let insts = alloc::vec![
        Inst::Imm(5),        // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2
        add_imm(1, 8),       // v3
        store(3, 0),         // v4
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        }, // v5
        Inst::Mcpy {
            dst: 5,
            src: 1,
            size: 16,
            align: 8
        }, // v6
    ];
    func(insts, Terminator::Return(Some(0)), alloc::vec![(-2, cells)])
}

/// An object holding an array keeps its block copy out.
#[test]
fn array_bearing_object_keeps_its_block_copy() {
    let mut f = copied_out(2);
    f.array_slots = alloc::vec![-2].into();
    let before = alloc::format!("{:?}", f.insts);
    assert!(
        split_objects(&mut f, 64).is_empty(),
        "the object must not split"
    );
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    let mut g = copied_out(2);
    assert_eq!(
        split_objects(&mut g, 64).len(),
        1,
        "without the array it splits"
    );
}

/// An object of more cells than the register budget keeps its block
/// copy out.
#[test]
fn object_past_the_register_budget_keeps_its_block_copy() {
    let mut f = copied_out(4);
    let before = alloc::format!("{:?}", f.insts);
    assert!(
        split_objects(&mut f, 3).is_empty(),
        "the object must not split"
    );
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    let mut g = copied_out(4);
    assert_eq!(
        split_objects(&mut g, 4).len(),
        1,
        "within the budget it splits"
    );
}

/// Loads nothing reads observe no field: an object holding only such
/// loads gives up its storage with them.
#[test]
fn unconsumed_loads_go_with_their_object() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        load(0),             // v1 read by nothing
        add_imm(0, 8),       // v2
        load(2),             // v3 read by nothing
        Inst::Imm(1),        // v4
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the object goes");
    assert!(split[0].slots.is_empty(), "with no field to move");
    assert!(
        f.insts[..4].iter().all(|i| matches!(i, Inst::Imm(0))),
        "its loads and address expressions are neutralized: {:?}",
        f.insts
    );
}

/// A block write to an object nothing reads goes with the object.
#[test]
fn block_write_to_an_object_nothing_reads_is_dropped() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        Inst::ImmData(64),   // v1
        Inst::Mcpy {
            dst: 0,
            src: 1,
            size: 16,
            align: 8
        }, // v2
        load(0),             // v3 read by nothing
        Inst::Imm(1),        // v4
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the object goes");
    assert!(
        [0, 2, 3]
            .iter()
            .all(|&i| matches!(f.insts[i], Inst::Imm(0))),
        "its address, its copy and its load are neutralized: {:?}",
        f.insts
    );
}

/// A load nothing reads beside the accesses of a split object does not
/// become a slot load.
#[test]
fn unconsumed_load_of_a_split_object_is_dropped() {
    let insts = alloc::vec![
        Inst::Imm(5),        // v0
        Inst::LocalAddr(-2), // v1
        store(1, 0),         // v2
        load(1),             // v3 read by nothing
        load(1),             // v4
    ];
    let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 1)]);
    assert_eq!(split_objects(&mut f, 64).len(), 1, "the object splits");
    assert!(
        matches!(f.insts[3], Inst::Imm(0))
            && matches!(
                f.insts[4],
                Inst::LoadLocal {
                    disp: 0,
                    off: -2,
                    ..
                }
            ),
        "only the read load reads the slot: {:?}",
        f.insts
    );
}

/// A volatile load is an access whether or not its value is read
/// (C99 6.7.3p6), so it keeps the object in memory.
#[test]
fn unconsumed_volatile_load_keeps_its_object() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        Inst::Load {
            addr: 0,
            disp: 0,
            kind: LoadKind::I64,
            volatile: true,
            align: 0,
            pc_rel: false
        }, // v1 read by nothing
        Inst::Imm(1),        // v2
    ];
    let mut f = func(insts, Terminator::Return(Some(2)), alloc::vec![(-2, 1)]);
    let before = alloc::format!("{:?}", f.insts);
    assert!(
        split_objects(&mut f, 64).is_empty(),
        "the object must not split"
    );
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// A by-value aggregate parameter's body slot is filled by the
/// prologue, not by the tape, so it is never a candidate.
#[test]
fn aggregate_parameter_slot_not_split() {
    let insts = alloc::vec![
        Inst::LocalAddr(-2), // v0
        load(0),             // v1
    ];
    let mut f = func(insts, Terminator::Return(Some(1)), alloc::vec![(-2, 2)]);
    f.param_local_slots = alloc::vec![-2];
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 64);
    assert!(split.is_empty(), "parameter storage must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// The caller-side temporary a callee's aggregate return
/// materializes into is filled through the host ABI, named only by
/// the call's `ret_slot_local`. Redirecting its member loads to
/// field slots would leave them reading storage nothing wrote.
#[test]
fn aggregate_return_temp_not_split() {
    let insts = alloc::vec![
        Inst::Call {
            target_pc: 7,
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
        }, // v0
        Inst::LocalAddr(-2), // v1
        load(1),             // v2
        Inst::LocalAddr(-2), // v3
        add_imm(3, 8),       // v4
        load(4),             // v5
    ];
    let mut f = func(insts, Terminator::Return(Some(5)), alloc::vec![(-2, 2)]);
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 64);
    assert!(split.is_empty(), "an aggregate-return temp must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// A cell the tape also names directly is read and written under a
/// second name the redirect would not follow.
#[test]
fn cell_with_a_direct_slot_access_not_split() {
    let insts = alloc::vec![
        Inst::Imm(5), // v0
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false
        }, // v1  a[1] through the slot
        Inst::LocalAddr(-2), // v2
        store(2, 0),  // v3  a[0] through the address
        Inst::LocalAddr(-2), // v4
        add_imm(4, 8), // v5
        load(5),      // v6  a[1] through the address
    ];
    let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 2)]);
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 64);
    assert!(split.is_empty(), "a directly named cell must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// A volatile access keeps the object memory-resident (C99 6.7.3p6).
#[test]
fn volatile_access_not_split() {
    let insts = alloc::vec![
        Inst::Imm(1),        // v0
        Inst::LocalAddr(-2), // v1
        Inst::Store {
            addr: 1,
            disp: 0,
            value: 0,
            kind: StoreKind::I64,
            volatile: true,
            align: 0,
            pc_rel: false
        }, // v2
    ];
    let mut f = func(insts, Terminator::Return(Some(2)), alloc::vec![(-2, 1)]);
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 64);
    assert!(split.is_empty(), "volatile access must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

fn load_as(addr: ValueId, disp: i32, kind: LoadKind) -> Inst {
    Inst::Load {
        addr,
        disp,
        kind,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

/// A vector member moves to a slot with the cells that it takes, and a copy
/// between two such objects moves it whole.
#[test]
fn vector_fields_take_slots_of_their_width() {
    let store_as = |addr, disp, value, kind| Inst::Store {
        addr,
        disp,
        value,
        kind,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let insts = alloc::vec![
        Inst::ImmData(0),                    // v0
        load_as(0, 0, LoadKind::V256),       // v1
        load_as(0, 32, LoadKind::V128),      // v2
        Inst::Imm(7),                        // v3
        Inst::LocalAddr(-7),                 // v4
        store_as(4, 0, 1, StoreKind::V256),  // v5
        store_as(4, 32, 2, StoreKind::V128), // v6
        store_as(4, 48, 3, StoreKind::I8),   // v7
        Inst::LocalAddr(-14),                // v8
        Inst::Mcpy {
            dst: 8,
            src: 4,
            size: 56,
            align: 32
        }, // v9
        load_as(8, 32, LoadKind::V128),      // v10
        store_as(0, 64, 10, StoreKind::V128), // v11
        load_as(8, 0, LoadKind::V256),       // v12
        store_as(0, 96, 12, StoreKind::V256), // v13
        load_as(8, 48, LoadKind::U8),        // v14
    ];
    let objects = || alloc::vec![(-7, 7), (-14, 7)];
    let mut f = func(insts.clone(), Terminator::Return(Some(14)), objects());
    assert_eq!(split_objects(&mut f, 64).len(), 2, "both objects split");
    let moved: Vec<LoadKind> = (f.insts.iter())
        .filter_map(|i| match i {
            Inst::LoadLocal { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect();
    let (wide, half, byte) = (LoadKind::V256, LoadKind::V128, LoadKind::U8);
    assert_eq!(moved, [wide, half, byte, half, wide, byte], "{:?}", f.insts);
    let mut f = func(insts, Terminator::Return(Some(14)), objects());
    assert_eq!(run(&mut f, 64).len(), 2, "both promote");
    let stored = |kind| {
        (f.insts.iter()).find_map(|i| match i {
            Inst::Store { value, kind: k, .. } if *k == kind => Some(*value),
            _ => None,
        })
    };
    let loaded = [stored(StoreKind::V256), stored(StoreKind::V128)];
    assert_eq!(loaded, [Some(1), Some(2)], "{:?}", f.insts);
}

/// A vector under a zero fill is a vector constant.
#[test]
fn a_filled_vector_field_is_a_constant() {
    let insts = alloc::vec![
        Inst::ImmData(0),    // v0
        Inst::LocalAddr(-6), // v1
        Inst::Mzero {
            dst: 1,
            size: 48,
            align: 32
        }, // v2
        load_as(1, 0, LoadKind::V256), // v3
        Inst::Store {
            addr: 0,
            disp: 0,
            value: 3,
            kind: StoreKind::V256,
            volatile: false,
            align: 0,
            pc_rel: false,
        }, // v4
        load_as(1, 32, LoadKind::I64), // v5
    ];
    let mut f = func(insts, Terminator::Return(Some(5)), alloc::vec![(-6, 6)]);
    assert_eq!(run(&mut f, 64), alloc::vec![-6]);
    let stored = (f.insts.iter()).find_map(|i| match i {
        Inst::Store { value, .. } => Some(&f.insts[*value as usize]),
        _ => None,
    });
    assert!(
        matches!(
            stored,
            Some(Inst::VecConst {
                bits: VecBits::ZERO,
                bytes: 32,
            })
        ),
        "{:?}",
        f.insts
    );
}

/// A long double member is read and written 16 bytes wide, and a
/// field slot is one cell: the object stays in memory.
#[test]
fn access_wider_than_a_word_not_split() {
    let int_store = |disp| Inst::Store {
        addr: 1,
        disp,
        value: 0,
        kind: StoreKind::I32,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let insts = alloc::vec![
        Inst::Imm(1),        // v0
        Inst::LocalAddr(-4), // v1
        int_store(0),        // v2
        int_store(4),        // v3
        Inst::Load {
            addr: 1,
            disp: 16,
            kind: LoadKind::F80,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v4
        Inst::Store {
            addr: 1,
            disp: 16,
            value: 4,
            kind: StoreKind::F80,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v5
        Inst::Load {
            addr: 1,
            disp: 4,
            kind: LoadKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false
        }, // v6
    ];
    let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-4, 4)]);
    let before = alloc::format!("{:?}", f.insts);
    let split = split_objects(&mut f, 64);
    assert!(split.is_empty(), "a 16-byte access must not split");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// One-parameter callee with the given body, entered at `ent_pc`.
fn callee(ent_pc: usize, insts: Vec<Inst>, term: Terminator) -> FunctionSsa {
    let n = insts.len() as u32;
    FunctionSsa {
        ent_pc,
        n_params: 1,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        insts: insts.into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n,
            terminator: term,
        }]
        .into(),
        ..FunctionSsa::default()
    }
}

fn param() -> Inst {
    Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64,
    }
}

fn call_to(target_pc: usize, args: Vec<ValueId>) -> Inst {
    Inst::Call {
        target_pc,
        call: CallOperands {
            fixed_args: args.len(),
            callee_variadic: false,
            args,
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
    }
}

/// A body reaching its pointer parameter only through constant
/// offsets reports those ranges; the caller handing the pointer on
/// inherits them, shifted by the argument's own offset.
#[test]
fn param_footprint_records_ranges_and_forwards() {
    let leaf = callee(
        100,
        alloc::vec![
            param(), // v0
            Inst::Load {
                addr: 0,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v1  reads [8, 16)
            Inst::Imm(5), // v2
            store(0, 2), // v3  writes [0, 8)
        ],
        Terminator::Return(Some(1)),
    );
    let mid = callee(
        200,
        alloc::vec![
            param(),                      // v0
            add_imm(0, 16),               // v1
            call_to(100, alloc::vec![1]), // v2
        ],
        Terminator::Return(Some(2)),
    );
    let fps = param_footprints(&[leaf, mid]);
    assert_eq!(fps[&(100, 0)].reads, alloc::vec![(8, 8)]);
    assert_eq!(fps[&(100, 0)].writes, alloc::vec![(0, 8)]);
    assert_eq!(fps[&(200, 0)].reads, alloc::vec![(24, 8)]);
    assert_eq!(fps[&(200, 0)].writes, alloc::vec![(16, 8)]);
}

/// A body that lets the pointer reach anything else keeps no
/// footprint, so an object handed to it is declined as before.
#[test]
fn param_footprint_absent_when_the_pointer_escapes() {
    let escaping = callee(
        100,
        alloc::vec![
            param(),             // v0
            Inst::LocalAddr(-1), // v1
            store(1, 0),         // v2  the pointer itself is stored
        ],
        Terminator::Return(Some(2)),
    );
    let variadic = FunctionSsa {
        is_variadic: true,
        ..callee(200, alloc::vec![param()], Terminator::Return(Some(0)))
    };
    let naked = FunctionSsa {
        is_naked: true,
        on_frames: Default::default(),
        ..callee(300, alloc::vec![Inst::Imm(0)], Terminator::Return(Some(0)))
    };
    let fps = param_footprints(&[escaping, variadic, naked]);
    assert!(!fps.contains_key(&(100, 0)), "a stored pointer is opaque");
    assert!(!fps.contains_key(&(200, 0)), "a variadic body is opaque");
    assert!(!fps.contains_key(&(300, 0)), "a naked body is opaque");
}

/// Caller holding a two-cell object at -2: field 0 written then
/// read, field 8 written then read, and the object's address handed
/// to `target`.
fn caller_passing_object(target: usize) -> FunctionSsa {
    let insts = alloc::vec![
        Inst::Imm(1),                    // v0
        Inst::LocalAddr(-2),             // v1
        store(1, 0),                     // v2  o.a = 1
        Inst::Imm(2),                    // v3
        Inst::LocalAddr(-2),             // v4
        add_imm(4, 8),                   // v5
        store(5, 3),                     // v6  o.b = 2
        Inst::LocalAddr(-2),             // v7
        call_to(target, alloc::vec![7]), // v8
        Inst::LocalAddr(-2),             // v9
        load(9),                         // v10 o.a
        Inst::LocalAddr(-2),             // v11
        add_imm(11, 8),                  // v12
        load(12),                        // v13 o.b
        Inst::Binop {
            op: BinOp::Add,
            lhs: 10,
            rhs: 13,
        }, // v14
        Inst::LocalAddr(-2),             // v15
        add_imm(15, 8),                  // v16
        load(16),                        // v17 o.b again: two reads, one write
        Inst::Binop {
            op: BinOp::Add,
            lhs: 14,
            rhs: 17,
        }, // v18
    ];
    func(insts, Terminator::Return(Some(18)), alloc::vec![(-2, 2)])
}

/// An object a call reaches gives up the fields that call cannot
/// write: the written field keeps its storage and its accesses, the
/// other moves to a slot, and the base address survives for the
/// callee to read.
#[test]
fn call_argument_object_splits_the_fields_the_callee_cannot_write() {
    let writer = callee(
        100,
        alloc::vec![param(), Inst::Imm(9), store(0, 1)],
        Terminator::Return(Some(2)),
    );
    let fps = param_footprints(&[writer]);
    let mut f = caller_passing_object(100);
    let split = super::split_objects(
        &mut f,
        regs(64),
        &fps,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut None,
    )
    .splits;
    assert_eq!(split.len(), 1, "the object splits partially");
    assert!(split[0].address_live, "its storage stays for the callee");
    assert!(
        matches!(f.insts[1], Inst::LocalAddr(-2)),
        "the base address must survive"
    );
    assert!(
        matches!(f.insts[10], Inst::Load { .. }),
        "the written field keeps its memory read"
    );
    assert!(
        matches!(f.insts[13], Inst::LoadLocal { disp: 0, .. }),
        "the untouched field reads its slot"
    );
    assert!(
        matches!(f.insts[6], Inst::StoreLocal { disp: 0, .. }),
        "and writes it, with no memory write left"
    );
}

/// A field the callee only reads still moves to a slot, and its
/// store writes both, so the bytes the call sees stay current.
#[test]
fn a_field_the_callee_reads_keeps_its_memory_write() {
    let reader = callee(
        100,
        alloc::vec![
            param(),
            Inst::Load {
                addr: 0,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(1)),
    );
    let fps = param_footprints(&[reader]);
    let mut f = caller_passing_object(100);
    let split = super::split_objects(
        &mut f,
        regs(64),
        &fps,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut None,
    )
    .splits;
    assert_eq!(split.len(), 1);
    assert!(split[0].address_live);
    let stores = f
        .insts
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, Inst::Store { .. } | Inst::StoreLocal { disp: 0, .. }))
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    assert_eq!(
        stores.len(),
        3,
        "the read field's store is mirrored into its slot: {:?}",
        f.insts
    );
    assert!(
        matches!(f.insts[stores[1]], Inst::Store { .. })
            && matches!(f.insts[stores[2]], Inst::StoreLocal { disp: 0, .. }),
        "the memory write comes first, then the slot's"
    );
}

/// The mirror is not free: a field the call reads whose writes match
/// its reads pays a store for every load it saves, so it stays in
/// the object.
#[test]
fn a_read_field_with_no_reuse_stays_in_the_object() {
    let reader = callee(
        100,
        alloc::vec![
            param(),
            Inst::Load {
                addr: 0,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(1)),
    );
    let fps = param_footprints(&[reader]);
    let mut f = caller_passing_object(100);
    // Drop the second read of the field, leaving one of each.
    f.insts[17] = Inst::Imm(0);
    let split = super::split_objects(
        &mut f,
        regs(64),
        &fps,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut None,
    )
    .splits;
    assert_eq!(split.len(), 1);
    assert!(
        matches!(f.insts[13], Inst::Load { .. }),
        "the mirrored field must not pay for itself"
    );
    assert!(
        matches!(f.insts[10], Inst::LoadLocal { disp: 0, .. }),
        "the untouched field still promotes"
    );
}

/// An opaque parameter declines the object, as every other use this
/// pass does not model does.
#[test]
fn call_with_an_opaque_parameter_declines_the_object() {
    let mut f = caller_passing_object(100);
    let before = alloc::format!("{:?}", f.insts);
    let split = super::split_objects(
        &mut f,
        regs(64),
        &FootprintMap::new(),
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut None,
    )
    .splits;
    assert!(split.is_empty(), "an unsummarised callee declines");
    assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
}

/// An over-aligned object splits like any other and, fully split,
/// gives up its region record; one a call still reaches keeps its
/// storage and the record with it.
#[test]
fn over_aligned_object_splits_and_drops_its_region_record() {
    let member = |slot| crate::badc_codegen::ir::RegionMember {
        slot,
        off: 0,
        align: 16,
        size: 16,
    };
    let mut f = two_elem_array();
    f.over_aligned = alloc::vec![member(-2)].into();
    f.frame_align = 16;
    f.realign_region_bytes = 16;
    let split = split_objects(&mut f, 64);
    assert_eq!(split.len(), 1, "the region object splits");
    assert!(
        f.over_aligned.is_empty(),
        "a split object has no storage to place"
    );
    assert_eq!(f.frame_align, 0);
    assert_eq!(f.realign_region_bytes, 0);

    let reader = callee(
        100,
        alloc::vec![
            param(),
            Inst::Load {
                addr: 0,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ],
        Terminator::Return(Some(1)),
    );
    let fps = param_footprints(&[reader]);
    let mut f = caller_passing_object(100);
    let base = f.multi_cell_slots[0].0;
    f.over_aligned = alloc::vec![member(base)].into();
    f.frame_align = 16;
    f.realign_region_bytes = 16;
    let split = super::split_objects(
        &mut f,
        regs(64),
        &fps,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut None,
    )
    .splits;
    assert_eq!(split.len(), 1);
    assert!(split[0].address_live);
    assert_eq!(
        f.over_aligned,
        alloc::vec![member(base)],
        "an object a call reaches keeps its region storage"
    );
    assert_eq!(f.frame_align, 16);
}
