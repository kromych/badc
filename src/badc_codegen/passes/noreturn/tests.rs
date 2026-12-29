use super::*;
use crate::badc_codegen::ir::CallOperands;
use crate::badc_codegen::ir::{BinOp, LoadKind, ValueId};
use alloc::vec;

fn call(target_pc: usize) -> Inst {
    Inst::Call {
        target_pc,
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

fn func(ent_pc: usize, insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
    FunctionSsa {
        name: alloc::format!("f{ent_pc}"),
        ent_pc,
        inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: vec![false; insts.len()].into(),
        insts: insts.into(),
        blocks: blocks.into(),
        ..FunctionSsa::default()
    }
}

/// `long f(void) { return g() + 1; }` with `g` at `target`.
fn returns_call_plus_one(ent_pc: usize, target: usize) -> FunctionSsa {
    func(
        ent_pc,
        vec![
            call(target),
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 0,
                rhs_imm: 1,
            },
        ],
        vec![block(0..2, Terminator::Return(Some(1)))],
    )
}

/// A body whose only exit is the trap that seals a call to `target`.
fn sealed_call(ent_pc: usize, target: usize) -> FunctionSsa {
    func(
        ent_pc,
        vec![call(target)],
        vec![block(0..1, Terminator::Unreachable)],
    )
}

/// Callees known not to return: the entries `entries`, the parser symbols
/// `declared` and the `CallExt` bindings `bindings`.
fn known(entries: &[usize], declared: &[u32], bindings: &[i64]) -> Known {
    Known {
        declared: declared.iter().copied().collect(),
        bindings: bindings.iter().copied().collect(),
        entries: entries.iter().copied().collect(),
    }
}

fn sealed(f: &FunctionSsa) -> bool {
    f.blocks.len() == 1
        && f.blocks[0].terminator == Terminator::Unreachable
        && f.blocks[0].inst_range == (0..1)
}

#[test]
fn a_returned_call_to_a_noreturn_function_ends_its_block() {
    // `return exit_like() + 1;`: the add and the return are unreachable.
    let mut funcs = vec![returns_call_plus_one(10, 20)];
    seal_all(&mut funcs, known(&[20], &[], &[]), false);
    assert!(sealed(&funcs[0]), "{:?}", funcs[0].blocks);
    assert!(super::super::super::ssa::verify::check(&funcs[0]).is_ok());
}

/// `return g();` with `g` required as a tail call keeps its return when
/// `g` does not return: the jump needs it.
#[test]
fn a_required_tail_call_to_a_noreturn_function_keeps_its_return() {
    let mut tail = call(20);
    if let Inst::Call { call, .. } = &mut tail {
        call.must_tail = true;
    }
    let mut funcs = vec![func(
        10,
        vec![tail],
        vec![block(0..1, Terminator::Return(Some(0)))],
    )];
    seal_all(&mut funcs, known(&[20], &[], &[]), false);
    assert_eq!(funcs[0].blocks[0].terminator, Terminator::Return(Some(0)));
    assert!(super::super::super::ssa::verify::check(&funcs[0]).is_ok());
}

#[test]
fn a_call_another_unit_defines_ends_its_block_by_its_declaration() {
    let mut f = returns_call_plus_one(10, 0);
    f.extern_call_refs = vec![(0, 3)].into();
    let mut funcs = vec![f];
    seal_all(&mut funcs, known(&[], &[3], &[]), false);
    assert!(sealed(&funcs[0]));
}

#[test]
fn a_library_binding_that_does_not_return_ends_its_block() {
    let mut f = returns_call_plus_one(10, 0);
    f.insts[0] = Inst::CallExt {
        binding_idx: 7,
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
        .into(),
    };
    let mut funcs = vec![f];
    seal_all(&mut funcs, known(&[], &[], &[7]), false);
    assert!(sealed(&funcs[0]));
}

#[test]
fn a_trap_inside_an_expression_ends_its_block() {
    // `return (x, __builtin_trap(), 0) + 1;`: the trap is an operand of
    // `,`, not a statement the walker seals, and the rest is unreachable.
    let mut f = returns_call_plus_one(10, 0);
    f.insts[0] = Inst::Intrinsic {
        kind: crate::badc_codegen::op::Intrinsic::Trap as i64,
        args: Vec::new(),
    };
    let mut funcs = vec![f];
    seal_all(&mut funcs, known(&[], &[], &[]), false);
    assert!(sealed(&funcs[0]), "{:?}", funcs[0].blocks);
}

#[test]
fn a_chain_of_functions_no_path_of_which_returns_is_inferred() {
    // f30 -> f20 -> f10 -> `die` (declared): each caller's return is
    // unreachable once its callee is known not to return. Without the
    // inference only the declared call is sealed.
    let build = || {
        vec![
            sealed_call(10, 40),
            returns_call_plus_one(20, 10),
            returns_call_plus_one(30, 20),
        ]
    };
    let mut funcs = build();
    seal_all(&mut funcs, known(&[40], &[], &[]), true);
    assert!(funcs.iter().all(sealed), "{funcs:?}");
    let mut funcs = build();
    seal_all(&mut funcs, known(&[40], &[], &[]), false);
    assert!(!sealed(&funcs[1]) && !sealed(&funcs[2]));
}

#[test]
fn a_loop_with_no_exit_does_not_return() {
    // `void spin(void) { for (;;) ; }` and its caller.
    let spin = func(
        10,
        Vec::new(),
        vec![
            block(0..0, Terminator::Jmp(1)),
            block(0..0, Terminator::Jmp(1)),
        ],
    );
    let mut funcs = vec![spin, returns_call_plus_one(20, 10)];
    seal_all(&mut funcs, known(&[], &[], &[]), true);
    assert!(sealed(&funcs[1]));
}

#[test]
fn a_weak_or_naked_definition_is_not_inferred() {
    for weak in [true, false] {
        let mut f = sealed_call(10, 40);
        f.is_weak = weak;
        f.is_naked = !weak;
        let mut funcs = vec![f, returns_call_plus_one(20, 10)];
        seal_all(&mut funcs, known(&[40], &[], &[]), true);
        assert!(!sealed(&funcs[1]), "weak {weak}");
    }
}

#[test]
fn a_merge_past_the_sealed_call_keeps_its_other_incomes() {
    // b0: Bz c -> b2 / b1; b1: call die; v2 = 5; Jmp b3;
    // b2: v3 = 6; Jmp b3; b3: v4 = Phi[b1: v2, b2: v3]; Return v4.
    let insts = vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        },
        call(40),
        Inst::Imm(5),
        Inst::Imm(6),
        Inst::Phi {
            incoming: vec![(1, 2), (2, 3)],
            kind: LoadKind::I64,
        },
    ];
    let blocks = vec![
        block(
            0..1,
            Terminator::Bz {
                cond: 0,
                target: 2,
                fall_through: 1,
            },
        ),
        block(1..3, Terminator::Jmp(3)),
        block(3..4, Terminator::Jmp(3)),
        block(4..5, Terminator::Return(Some(4))),
    ];
    let mut funcs = vec![func(10, insts, blocks)];
    seal_all(&mut funcs, known(&[40], &[], &[]), true);
    let f = &funcs[0];
    assert!(super::super::super::ssa::verify::check(f).is_ok(), "{f:?}");
    let phi = f
        .insts
        .iter()
        .find_map(|i| match i {
            Inst::Phi { incoming, .. } => Some(incoming.clone()),
            _ => None,
        })
        .unwrap();
    let v: Vec<ValueId> = phi.iter().map(|&(_, v)| v).collect();
    assert_eq!(v.len(), 1, "{phi:?}");
    assert!(matches!(f.insts[v[0] as usize], Inst::Imm(6)));
    assert!(
        f.blocks
            .iter()
            .any(|b| b.terminator == Terminator::Unreachable
                && matches!(
                    f.insts[b.inst_range.end as usize - 1],
                    Inst::Call { target_pc: 40, .. }
                )),
        "{:?}",
        f.blocks
    );
}
