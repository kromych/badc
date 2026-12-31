use super::*;
use crate::badc_codegen::ir::CallOperands;
use crate::badc_codegen::ir::{BinOp, StoreKind};
use crate::badc_codegen::ssa::operands::for_each_operand;

fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
    FunctionSsa {
        inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: vec![false; insts.len()].into(),
        insts: insts.into(),
        blocks: blocks.into(),
        n_params: 1,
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

/// Structural integrity: contiguous ranges cover the tape, every operand
/// resolves, and every phi's incoming covers exactly its predecessors.
fn assert_well_formed(f: &FunctionSsa) {
    let mut expect = 0u32;
    for b in &f.blocks {
        assert_eq!(b.inst_range.start, expect, "ranges must be contiguous");
        assert!(b.inst_range.end >= b.inst_range.start);
        expect = b.inst_range.end;
        match b.terminator {
            Terminator::Jmp(t) => {
                assert!((t as usize) < f.blocks.len())
            }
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
                assert!((target as usize) < f.blocks.len());
                assert!((fall_through as usize) < f.blocks.len());
            }
            _ => {}
        }
    }
    assert_eq!(expect as usize, f.insts.len(), "ranges must cover the tape");
    assert_eq!(f.inst_src.len(), f.insts.len());
    assert_eq!(f.f32_values.len(), f.insts.len());
    for inst in &f.insts {
        for_each_operand(inst, |v| {
            assert!(
                v != NO_VALUE && (v as usize) < f.insts.len(),
                "operand {v} out of range in {inst:?}"
            );
        });
    }
    // Each phi's incoming set is exactly the block's CFG predecessors.
    let preds = predecessors(f);
    for (bi, b) in f.blocks.iter().enumerate() {
        for pc in b.inst_range.clone() {
            if let Inst::Phi { incoming, .. } = &f.insts[pc as usize] {
                let mut got: Vec<BlockId> = incoming.iter().map(|&(p, _)| p).collect();
                got.sort_unstable();
                let mut want = preds[bi].clone();
                want.sort_unstable();
                assert_eq!(got, want, "phi v{pc} preds mismatch in b{bi}");
            }
        }
    }
}

fn predecessors(f: &FunctionSsa) -> Vec<Vec<BlockId>> {
    let mut preds = vec![Vec::new(); f.blocks.len()];
    for (i, b) in f.blocks.iter().enumerate() {
        let succ: Vec<BlockId> = match b.terminator {
            Terminator::Jmp(t) => vec![t],
            Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            } => vec![target, fall_through],
            _ => vec![],
        };
        for s in succ {
            preds[s as usize].push(i as BlockId);
        }
    }
    preds
}

/// The only conditional back edge is the header's; no block chains
/// through a run of unconditional jumps back to the header.
fn assert_single_backedge(f: &FunctionSsa, header: BlockId) {
    let preds = predecessors(f);
    // The header has the entry plus one edge per tail block; each such
    // predecessor jumps unconditionally to the header and to nothing else.
    for &p in &preds[header as usize] {
        if p == 0 {
            continue;
        }
        assert!(
            matches!(f.blocks[p as usize].terminator, Terminator::Jmp(h) if h == header),
            "tail predecessor b{p} must jump straight to the header",
        );
    }
    // No unconditional-jump chain: a Jmp block may not target another
    // Jmp block that targets the header (the regressing for(;;) shape).
    for b in &f.blocks {
        if let Terminator::Jmp(t) = b.terminator
            && t != header
            && let Terminator::Jmp(t2) = f.blocks[t as usize].terminator
            && t2 == header
        {
            panic!("unconditional-branch chain into the header");
        }
    }
}

/// `long f(long n) { if (n < 2) return n; return n + f(n - 1); }`
/// entry: v0 ParamRef; v1 lt(v0,2); Bz -> base / rec
/// base:  Return(v0)
/// rec:   v2 sub(v0,1); v3 Call(self,[v2]); v4 add(v0,v3); Return(v4)
fn accum_add_long() -> FunctionSsa {
    let mut f = func_with(
        vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 2,
            },
            Inst::BinopI {
                op: BinOp::Sub,
                lhs: 0,
                rhs_imm: 1,
            },
            Inst::Call {
                target_pc: 0,
                call: CallOperands {
                    args: vec![2],
                    fixed_args: 1,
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
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 3,
            },
        ],
        vec![
            block(
                0..2,
                Terminator::Bz {
                    cond: 1,
                    target: 1,
                    fall_through: 2,
                },
            ),
            block(2..2, Terminator::Return(Some(0))),
            block(2..5, Terminator::Return(Some(4))),
        ],
    );
    f.inst_src = vec![crate::badc_codegen::ir::InstSrc::default(); f.insts.len()];
    f.f32_values = vec![false; f.insts.len()].into();
    f
}

#[test]
fn accumulator_add_forms_a_loop_with_acc_phi() {
    let mut f = accum_add_long();
    run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
    assert_well_formed(&f);
    let header = (f.blocks.len() - 1) as BlockId;
    // Entry jumps to the header; the recursive block jumps back to it.
    assert!(matches!(f.blocks[0].terminator, Terminator::Jmp(h) if h == header));
    let phis: Vec<_> = f
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::Phi { .. }))
        .collect();
    // One parameter phi plus the accumulator phi.
    assert_eq!(phis.len(), 2, "param phi + accumulator phi");
    // No self-call survives: the recursion is gone.
    assert!(
        !f.insts
            .iter()
            .any(|i| matches!(i, Inst::Call { target_pc: 0, .. })),
        "the self-call must be eliminated"
    );
    assert_single_backedge(&f, header);
}

/// The entry's test moves into the header, and its `__builtin_expect`
/// prediction with it.
#[test]
fn the_entry_tests_prediction_moves_with_it() {
    let mut f = accum_add_long();
    f.predicted = vec![Some(crate::badc_codegen::ir::Arm::Target)].into();
    run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
    let header = (f.blocks.len() - 1) as BlockId;
    assert_eq!(f.predicted_arm(0), None);
    assert_eq!(
        f.predicted_arm(header),
        Some(crate::badc_codegen::ir::Arm::Target)
    );
}

#[test]
fn accumulator_add_backedge_reextends_narrow_param() {
    // Same shape but the parameter is `signed char` (I8): the back edge
    // must sign-extend the recursive argument to reproduce the entry
    // ParamRef's canonicalization on iterations past the first.
    let mut f = accum_add_long();
    f.insts[0] = Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I8,
    };
    run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
    assert_well_formed(&f);
    // A back-edge Extend{I8} of the recursive argument is present.
    assert!(
        f.insts.iter().any(|i| matches!(
            i,
            Inst::Extend {
                kind: LoadKind::I8,
                ..
            }
        )),
        "callee-narrows back-edge Extend must be present"
    );
}

#[test]
fn narrow_return_reextends_the_accumulator() {
    // `int f(int n){ if(n<2) return n; return (int)(n + f(n-1)); }`:
    // the return applies Extend{I32}, so the accumulator and base return
    // re-narrow with Extend{I32}.
    let mut f = accum_add_long();
    f.insts[0] = Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I32,
    };
    // rec block: ... v4 add(v0,v3); v5 Extend(v4,I32); Return(v5)
    f.insts.push(Inst::Extend {
        value: 4,
        kind: LoadKind::I32,
        nsw: false,
    });
    f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
    f.f32_values.push(false);
    f.blocks[2].inst_range = 2..6;
    f.blocks[2].terminator = Terminator::Return(Some(5));
    run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
    assert_well_formed(&f);
    // Two I32 extends beyond the param back edge: the accumulator step and
    // the base return both re-narrow.
    let i32_extends = f
        .insts
        .iter()
        .filter(|i| {
            matches!(
                i,
                Inst::Extend {
                    kind: LoadKind::I32,
                    ..
                }
            )
        })
        .count();
    assert!(
        i32_extends >= 3,
        "param back edge + acc step + base return all narrow, got {i32_extends}",
    );
}

/// `int f(int n){ if(n<2) return n; return n + f(n-1); }` as the front end
/// lowers a narrow result: the call is narrowed by `call` where the sum
/// reads it, and the sum re-narrowed by `sum` on return. The base return
/// is the parameter.
fn accum_narrowed_call(param: LoadKind, call: Narrow, sum: Narrow) -> FunctionSsa {
    let mut f = accum_add_long();
    f.insts[0] = Inst::ParamRef {
        idx: 0,
        kind: param,
    };
    // rec block: v2 sub; v3 Call; v4 call(v3); v5 add(v0, v4); v6 sum(v5)
    f.insts[4] = call.inst(3);
    f.insts.push(Inst::Binop {
        op: BinOp::Add,
        lhs: 0,
        rhs: 4,
    });
    f.insts.push(sum.inst(5));
    f.inst_src = vec![crate::badc_codegen::ir::InstSrc::default(); f.insts.len()];
    f.f32_values = vec![false; f.insts.len()].into();
    f.blocks[2].inst_range = 2..7;
    f.blocks[2].terminator = Terminator::Return(Some(6));
    f
}

#[test]
fn a_call_narrowed_at_its_use_still_accumulates() {
    // The use narrows the call to at least the returned width, so the low
    // bits the return keeps are the call's own: the recursion becomes a
    // loop, for a signed result's extension and an unsigned one's mask.
    for (param, call, sum) in [
        (
            LoadKind::I32,
            Narrow::Sign(LoadKind::I32),
            Narrow::Sign(LoadKind::I32),
        ),
        (
            LoadKind::I16,
            Narrow::Sign(LoadKind::I32),
            Narrow::Sign(LoadKind::I16),
        ),
        (
            LoadKind::U32,
            Narrow::Zero(0xffff_ffff),
            Narrow::Zero(0xffff_ffff),
        ),
        (LoadKind::U16, Narrow::Zero(0xffff), Narrow::Zero(0xffff)),
    ] {
        let mut f = accum_narrowed_call(param, call, sum);
        run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
        assert_well_formed(&f);
        assert!(
            !f.insts
                .iter()
                .any(|i| matches!(i, Inst::Call { target_pc: 0, .. })),
            "{param:?} {call:?}: the self-call must be eliminated"
        );
        assert_single_backedge(&f, (f.blocks.len() - 1) as BlockId);
    }
}

#[test]
fn a_call_narrowed_below_the_result_keeps_the_recursion() {
    // An 8-bit view of the call drops bits the wider result keeps.
    for (param, call, sum) in [
        (
            LoadKind::I32,
            Narrow::Sign(LoadKind::I8),
            Narrow::Sign(LoadKind::I32),
        ),
        (LoadKind::U32, Narrow::Zero(0xff), Narrow::Zero(0xffff_ffff)),
    ] {
        assert!(
            unchanged(&accum_narrowed_call(param, call, sum)),
            "{call:?}"
        );
    }
}

#[test]
fn a_base_return_the_narrowing_would_change_keeps_the_recursion() {
    // `long f(long n){ if(n<2) return 1L << 40; return (int)(n + f(n-1)); }`:
    // only the recursive return narrows. The loop would narrow the base
    // return too, so the function keeps its recursion.
    let mut f = accum_add_long();
    f.insts.push(Inst::Extend {
        value: 4,
        kind: LoadKind::I32,
        nsw: false,
    });
    f.insts.push(Inst::Imm(1 << 40));
    f.inst_src = vec![crate::badc_codegen::ir::InstSrc::default(); f.insts.len()];
    f.f32_values = vec![false; f.insts.len()].into();
    f.blocks[1].inst_range = 6..7;
    f.blocks[1].terminator = Terminator::Return(Some(6));
    f.blocks[2].inst_range = 2..6;
    f.blocks[2].terminator = Terminator::Return(Some(5));
    assert!(unchanged(&f));
}

/// `void f(long n){ if(!n) return; g(); f(n-1); }` modeled as a void
/// helper whose returns are Imm(0): the last effectful op is the
/// self-call and the return is a constant.
fn const_void_tail() -> FunctionSsa {
    let mut f = func_with(
        vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::Imm(0), // base return value
            Inst::BinopI {
                op: BinOp::Sub,
                lhs: 0,
                rhs_imm: 1,
            },
            Inst::Call {
                target_pc: 0,
                call: CallOperands {
                    args: vec![2],
                    fixed_args: 1,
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
            },
            Inst::Imm(0), // tail return value
        ],
        vec![
            block(
                0..1,
                Terminator::Bnz {
                    cond: 0,
                    target: 2,
                    fall_through: 1,
                },
            ),
            block(1..2, Terminator::Return(Some(1))),
            block(2..5, Terminator::Return(Some(4))),
        ],
    );
    f.inst_src = vec![crate::badc_codegen::ir::InstSrc::default(); f.insts.len()];
    f.f32_values = vec![false; f.insts.len()].into();
    f
}

#[test]
fn const_void_tail_forms_a_loop_without_acc_phi() {
    let mut f = const_void_tail();
    run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
    assert_well_formed(&f);
    let header = (f.blocks.len() - 1) as BlockId;
    assert!(matches!(f.blocks[0].terminator, Terminator::Jmp(h) if h == header));
    // One parameter phi, no accumulator phi (constant tail).
    let phis = f
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::Phi { .. }))
        .count();
    assert_eq!(phis, 1, "only the parameter phi");
    assert!(
        !f.insts
            .iter()
            .any(|i| matches!(i, Inst::Call { target_pc: 0, .. })),
    );
    assert_single_backedge(&f, header);
}

/// `const_void_tail` with both returns naming no value, as a `void`
/// function lowers them.
fn valueless_void_tail() -> FunctionSsa {
    let mut f = const_void_tail();
    f.blocks[1].terminator = Terminator::Return(None);
    f.blocks[2].terminator = Terminator::Return(None);
    f
}

#[test]
fn valueless_void_tail_forms_a_loop() {
    let mut f = valueless_void_tail();
    run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
    assert_well_formed(&f);
    let header = (f.blocks.len() - 1) as BlockId;
    assert!(matches!(f.blocks[0].terminator, Terminator::Jmp(h) if h == header));
    assert!(
        !f.insts
            .iter()
            .any(|i| matches!(i, Inst::Call { target_pc: 0, .. })),
    );
    assert!(
        f.blocks
            .iter()
            .all(|b| !matches!(b.terminator, Terminator::Return(Some(_)))),
        "the exit names no value"
    );
    assert_single_backedge(&f, header);
}

#[test]
fn differing_constant_exits_are_rejected() {
    let mut f = const_void_tail();
    f.blocks[1].terminator = Terminator::Return(None);
    assert!(unchanged(&f));
}

fn unchanged(f: &FunctionSsa) -> bool {
    let before = alloc::format!("{:?}", f.insts);
    let mut c = f.clone();
    run(core::slice::from_mut(&mut c), crate::Target::LinuxX64);
    before == alloc::format!("{:?}", c.insts) && c.blocks.len() == f.blocks.len()
}

#[test]
fn variadic_is_rejected() {
    let mut f = accum_add_long();
    f.is_variadic = true;
    assert!(unchanged(&f));
}

/// The rewrite moves the entry's body into the loop header, so a label
/// address naming the entry would re-run the prologue.
#[test]
fn a_label_at_the_entry_keeps_the_recursion() {
    let mut f = accum_add_long();
    f.computed_goto_targets = vec![0].into();
    assert!(unchanged(&f));
    let mut f = accum_add_long();
    f.label_data_relocs = vec![crate::badc_codegen::ir::LabelDataReloc {
        data_offset: 0,
        block: 0,
    }]
    .into();
    assert!(unchanged(&f));
}

/// A label past the entry keeps its block through the rewrite.
#[test]
fn a_label_past_the_entry_keeps_its_block() {
    let mut f = accum_add_long();
    f.computed_goto_targets = vec![1].into();
    assert!(!unchanged(&f));
    run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
    assert_eq!(*f.computed_goto_targets, vec![1]);
    assert!(matches!(f.blocks[1].terminator, Terminator::Return(_)));
}

#[test]
fn fp_accumulator_is_rejected() {
    // An Fadd combine is not an associative integer op.
    let mut f = accum_add_long();
    f.insts[4] = Inst::Binop {
        op: BinOp::Fadd,
        lhs: 0,
        rhs: 3,
    };
    assert!(unchanged(&f));
}

/// `long f(long n, float x) { if (!n) { g = x; return n; } return n + f(n - 1, x); }`
#[test]
fn a_floating_parameter_is_carried_around_the_loop() {
    let param = |idx, kind| Inst::ParamRef { idx, kind };
    let mut f = accum_add_long();
    let mut call = f.insts[3].clone();
    call.call_operands_mut().unwrap().args = vec![4, 1];
    let (n, g, x) = (0, 2, 1);
    f.insts = vec![
        param(0, LoadKind::I64),
        param(1, LoadKind::F32),
        Inst::ImmData(0),
        Inst::Store {
            addr: g,
            disp: 0,
            value: x,
            kind: StoreKind::F32,
            volatile: false,
            align: 0,
            pc_rel: false,
        },
        Inst::BinopI {
            op: BinOp::Sub,
            lhs: n,
            rhs_imm: 1,
        },
        call,
        Inst::Binop {
            op: BinOp::Add,
            lhs: n,
            rhs: 5,
        },
    ]
    .into();
    let test = Terminator::Bz {
        cond: n,
        target: 1,
        fall_through: 2,
    };
    f.blocks = vec![
        block(0..2, test),
        block(2..4, Terminator::Return(Some(n))),
        block(4..7, Terminator::Return(Some(6))),
    ]
    .into();
    f.inst_src = vec![crate::badc_codegen::ir::InstSrc::default(); 7];
    f.f32_values = vec![false, true, false, false, false, false, false].into();
    f.n_params = 2;
    f.param_fp_mask = crate::badc_codegen::ir::FpMask::from_bits(0b10);
    run(core::slice::from_mut(&mut f), crate::Target::LinuxX64);
    assert_well_formed(&f);
    let is_phi = |i: &Inst| matches!(i, Inst::Phi { kind, .. } if *kind == LoadKind::F32);
    let phi = f.insts.iter().position(is_phi).expect("a phi of the float");
    assert!(f.f32_values[phi]);
    assert!(!f.insts.iter().any(|i| matches!(i, Inst::Call { .. })));
}

#[test]
fn address_taken_param_is_rejected() {
    // A LocalAddr anywhere keeps the body recursive: the slot the address
    // names is reused across loop iterations. Append a (dead) LocalAddr of
    // the parameter slot to the recursive block.
    let mut f = accum_add_long();
    f.insts.push(Inst::LocalAddr(2));
    f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
    f.f32_values.push(false);
    f.blocks[2].inst_range = 2..6;
    assert!(unchanged(&f));
}

#[test]
fn subtraction_combine_is_rejected() {
    // `return n - f(n-1)` is not associative; stay recursive.
    let mut f = accum_add_long();
    f.insts[4] = Inst::Binop {
        op: BinOp::Sub,
        lhs: 0,
        rhs: 3,
    };
    assert!(unchanged(&f));
}

#[test]
fn pure_value_tail_is_left_to_emit_conversion() {
    // `return f(n-1)` -- the return is the call value. This pass leaves
    // it for the emit-time jmp conversion.
    let mut f = func_with(
        vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 2,
            },
            Inst::BinopI {
                op: BinOp::Sub,
                lhs: 0,
                rhs_imm: 1,
            },
            Inst::Call {
                target_pc: 0,
                call: CallOperands {
                    args: vec![2],
                    fixed_args: 1,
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
            },
        ],
        vec![
            block(
                0..2,
                Terminator::Bz {
                    cond: 1,
                    target: 1,
                    fall_through: 2,
                },
            ),
            block(2..2, Terminator::Return(Some(0))),
            block(2..4, Terminator::Return(Some(3))),
        ],
    );
    f.inst_src = vec![crate::badc_codegen::ir::InstSrc::default(); f.insts.len()];
    f.f32_values = vec![false; f.insts.len()].into();
    assert!(unchanged(&f));
}

#[test]
fn store_local_body_is_rejected() {
    // A slot store means unpromoted frame state; keep recursive.
    let mut f = accum_add_long();
    f.insts.push(Inst::StoreLocal {
        disp: 0,
        off: -1,
        value: 0,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    });
    f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
    f.f32_values.push(false);
    f.blocks[2].inst_range = 2..6;
    assert!(unchanged(&f));
}
