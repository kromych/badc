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
