use super::*;

#[test]
fn inclusive_signed_limit_needs_a_representable_successor() {
    let idom = [0, 0];
    let dom = DomOrder::build(&idom);
    let bound = |c| {
        let func = FunctionSsa {
            insts: vec![
                Inst::Imm(0),
                Inst::Phi {
                    incoming: vec![(0, 0), (1, 3)],
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Le,
                    lhs: 1,
                    rhs_imm: c,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs_imm: 1,
                },
            ]
            .into(),
            ..FunctionSsa::default()
        };
        match_header_bound(
            &func,
            2,
            true,
            1,
            0,
            StepWidth::I64,
            0,
            &idom,
            &dom,
            &[0, 1, 1, 1],
        )
    };
    assert!(matches!(
        bound(i64::MAX - 1),
        Some((BoundVal::Const(i64::MAX), false))
    ));
    assert!(bound(i64::MAX).is_none());
}

/// `for (p = start; p != end; p += step)`, `end` being value 4, computed from
/// the parameters 0 (`start`) and 1 and from value 3.
fn pointer_loop(step: i64, distance: Inst, end: Inst) -> FunctionSsa {
    let param = |idx| Inst::ParamRef {
        idx,
        kind: LoadKind::I64,
    };
    let block = |inst_range, terminator| Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range,
        terminator,
    };
    let insts = vec![
        param(0),
        param(1),
        Inst::Imm(0),
        distance,
        end,
        Inst::Phi {
            incoming: vec![(0, 0), (2, 7)],
            kind: LoadKind::I64,
        },
        Inst::Binop {
            op: BinOp::Eq,
            lhs: 5,
            rhs: 4,
        },
        Inst::BinopI {
            op: BinOp::Add,
            lhs: 5,
            rhs_imm: step,
        },
    ];
    FunctionSsa {
        inst_src: vec![InstSrc::default(); insts.len()],
        insts: insts.into(),
        blocks: vec![
            block(0..5, Terminator::Jmp(1)),
            block(
                5..7,
                Terminator::Bnz {
                    cond: 6,
                    target: 3,
                    fall_through: 2,
                },
            ),
            block(7..8, Terminator::Jmp(1)),
            block(8..8, Terminator::Return(Some(5))),
        ]
        .into(),
        ..FunctionSsa::default()
    }
}

/// A loop takes a count if the end of its pointer is a whole number of steps
/// ahead of the start. The test stays for any other end, which the pointer
/// reaches only after a wrap, or never.
#[test]
fn a_loop_over_a_pointer_counts_the_steps_to_its_end() {
    let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
    let binop_i = |op, lhs, rhs_imm| Inst::BinopI { op, lhs, rhs_imm };
    let sum = || binop(BinOp::Add, 0, 3);
    let shifted = |amount| Inst::ShiftOp {
        op: BinOp::Add,
        lhs: 0,
        rhs: 1,
        shift: BinOp::Shl,
        amount,
    };
    let count = |step, distance, end| {
        let (f, headers) = pointers::counted(&pointer_loop(step, distance, end), None).unwrap();
        assert_eq!(headers, BTreeSet::from([1]));
        crate::badc_codegen::ssa::verify::check(&f).unwrap();
        let Terminator::Bnz { cond, .. } = f.blocks[1].terminator else {
            panic!("{f:?}");
        };
        match f.insts[cond as usize] {
            Inst::Binop {
                op: BinOp::Uge,
                rhs,
                ..
            } => Some(f.insts[rhs as usize].clone()),
            Inst::Binop { op: BinOp::Eq, .. } => None,
            _ => panic!("{f:?}"),
        }
    };
    let none = || Inst::Imm(0);
    let n = count(8, binop_i(BinOp::Shl, 1, 3), sum());
    assert!(
        matches!(
            n,
            Some(Inst::BinopI {
                op: BinOp::Shru,
                lhs: 3,
                rhs_imm: 3
            })
        ),
        "{n:?}"
    );
    let n = count(4, binop_i(BinOp::Shl, 1, 5), sum());
    assert!(
        matches!(
            n,
            Some(Inst::BinopI {
                op: BinOp::Shru,
                lhs: 3,
                rhs_imm: 2
            })
        ),
        "{n:?}"
    );
    let n = count(8, none(), shifted(3));
    const LOW: i64 = i64::MAX >> 2;
    assert!(
        matches!(
            n,
            Some(Inst::BinopI {
                op: BinOp::And,
                lhs: 1,
                rhs_imm: LOW
            })
        ),
        "{n:?}"
    );
    let n = count(24, binop_i(BinOp::Mul, 1, 24), sum());
    assert!(
        matches!(
            n,
            Some(Inst::BinopI {
                op: BinOp::And,
                lhs: 1,
                rhs_imm: LOW
            })
        ),
        "{n:?}"
    );
    let n = count(1, none(), binop(BinOp::Add, 1, 0));
    assert!(matches!(n, Some(Inst::ParamRef { idx: 1, .. })), "{n:?}");
    let n = count(8, none(), binop_i(BinOp::Add, 0, 48));
    assert!(matches!(n, Some(Inst::Imm(6))), "{n:?}");

    for (step, distance, end) in [
        (8, binop_i(BinOp::Shl, 1, 2), sum()),
        (24, binop_i(BinOp::Shl, 1, 3), sum()),
        (8, binop_i(BinOp::Mul, 1, 24), sum()),
        (8, none(), shifted(2)),
        (8, none(), binop_i(BinOp::Add, 0, 44)),
        (8, none(), binop_i(BinOp::Add, 0, -48)),
        (8, none(), binop(BinOp::Add, 1, 1)),
        (
            8,
            none(),
            Inst::Copy {
                value: 1,
                is_fp: false,
            },
        ),
    ] {
        let n = count(step, distance.clone(), end.clone());
        assert!(n.is_none(), "{step} {distance:?} {end:?}: {n:?}");
    }
    let falls = pointer_loop(-8, binop_i(BinOp::Shl, 1, 3), sum());
    assert!(pointers::counted(&falls, None).is_none());
}
