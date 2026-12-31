use super::*;
use crate::badc_codegen::target::Target;

fn call_to(target_pc: usize) -> Inst {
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

/// Single-block asm callee writing an output through an own local
/// (reloc-splice shape) with `locals` frame slots.
fn asm_callee(ent_pc: usize, locals: i64) -> FunctionSsa {
    asm_callee_with_template(ent_pc, locals, b"mov %0, 1")
}

fn asm_callee_with_template(ent_pc: usize, locals: i64, template: &[u8]) -> FunctionSsa {
    use crate::badc_codegen::ir::{AsmBlock, AsmConstraint, AsmOperand, AsmSeg};
    let insts = alloc::vec![
        Inst::LocalAddr(-1),
        Inst::InlineAsm {
            asm: alloc::boxed::Box::new(AsmBlock {
                template: template.to_vec(),
                operands: alloc::vec![AsmOperand {
                    constraint: AsmConstraint::Reg,
                    is_output: true,
                    is_rw: false,
                    width: 8,
                    seg: AsmSeg::None,
                    static_arg: false,
                    value: false,
                    volatile_object: false,
                    early_clobber: false,
                    regs: 0,
                }],
                clobber_regs: 0,
                clobber_fp_regs: 0,
                late_clobbers: (0, 0),
                clobber_memory: false,
                basic: false,
                volatile: true,
            }),
            args: alloc::vec![0],
        },
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    FunctionSsa {
        ent_pc,
        locals,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..insts.len() as u32,
            terminator: Terminator::Return(Some(2)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// Two-block callee with `locals` slots whose body keeps a call to
/// `inner_pc` (splices through the multi-block path; the inner call
/// survives when `inner_pc` is not a candidate).
fn calling_callee(ent_pc: usize, locals: i64, inner_pc: usize) -> FunctionSsa {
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
        call_to(inner_pc),
        Inst::LoadLocal {
            disp: 0,
            off: -1,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    FunctionSsa {
        ent_pc,
        locals,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..3,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 3..4,
                terminator: Terminator::Return(Some(3)),
            },
        ]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// Caller with `n_calls` sequential calls to `target_pc` and `locals`
/// own slots.
fn multi_call_caller(ent_pc: usize, locals: i64, target_pc: usize, n_calls: usize) -> FunctionSsa {
    let mut insts: Vec<Inst> = (0..n_calls).map(|_| call_to(target_pc)).collect();
    insts.push(Inst::Imm(0));
    let n = insts.len() as u32;
    FunctionSsa {
        ent_pc,
        locals,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
        f32_values: alloc::vec![false; n as usize].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n,
            terminator: Terminator::Return(Some(n - 1)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// Caller returning the sum of `n_calls` calls to `target_pc`, so each
/// spliced body stays live.
fn summing_caller(ent_pc: usize, target_pc: usize, n_calls: usize) -> FunctionSsa {
    let mut insts: Vec<Inst> = alloc::vec![call_to(target_pc)];
    for _ in 1..n_calls {
        let sum = insts.len() as u32 - 1;
        insts.push(call_to(target_pc));
        insts.push(Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Add,
            lhs: sum,
            rhs: sum + 1,
        });
    }
    let n = insts.len() as u32;
    FunctionSsa {
        ent_pc,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
        f32_values: alloc::vec![false; n as usize].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n,
            terminator: Terminator::Return(Some(n - 1)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// `f` with an own object of `cells` cells its code stores to, so the
/// large-stack-frame bound measures growth against that frame.
fn with_own_object(mut f: FunctionSsa, cells: i64) -> FunctionSsa {
    let n = f.insts.len() as u32;
    f.insts.push(Inst::StoreLocal {
        disp: 0,
        off: -cells,
        value: n - 1,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    });
    f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
    f.f32_values.push(false);
    f.blocks[0].inst_range.end = n + 1;
    f.locals = f.locals.max(cells);
    f.multi_cell_slots.push((-cells, cells));
    f
}

/// A callee returning no value stays out of line where the caller reads
/// the call's result, which the splice would leave undefined, and is
/// spliced where the result is unread.
#[test]
fn valueless_callee_is_not_spliced_under_a_read_result() {
    let abi = Target::LinuxX64.abi();
    let callee = FunctionSsa {
        ent_pc: 100,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default()],
        f32_values: alloc::vec![false].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..1,
            terminator: Terminator::Return(None),
        }]
        .into(),
        insts: alloc::vec![Inst::Imm(7)].into(),
        ..Default::default()
    };
    let caller = |next: Inst| FunctionSsa {
        ent_pc: 1,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 2],
        f32_values: alloc::vec![false; 2].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }]
        .into(),
        insts: alloc::vec![call_to(100), next].into(),
        ..Default::default()
    };
    let calls = |f: &FunctionSsa| {
        f.insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { .. }))
            .count()
    };
    let read = Inst::BinopI {
        op: crate::badc_codegen::ir::BinOp::Add,
        lhs: 0,
        rhs_imm: 1,
    };
    let mut funcs = alloc::vec![caller(read), callee.clone()];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(calls(&funcs[0]), 1, "a read result keeps the call");
    let mut funcs = alloc::vec![caller(Inst::Imm(1)), callee];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(calls(&funcs[0]), 0, "an unread result is spliced");
}

/// A function of these blocks, which read `n_params` 64-bit parameters.
fn function(
    ent_pc: usize,
    n_params: usize,
    insts: Vec<Inst>,
    blocks: &[(core::ops::Range<u32>, Terminator)],
) -> FunctionSsa {
    let block = |(inst_range, terminator): &(core::ops::Range<u32>, Terminator)| Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range: inst_range.clone(),
        terminator: *terminator,
    };
    FunctionSsa {
        ent_pc,
        n_params,
        is_internal: true,
        inst_src: alloc::vec![Default::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: blocks.iter().map(block).collect::<Vec<_>>().into(),
        insts: insts.into(),
        ..Default::default()
    }
}

fn param(idx: u32) -> Inst {
    let kind = LoadKind::I64;
    Inst::ParamRef { idx, kind }
}

fn times(lhs: ValueId, rhs_imm: i64) -> Inst {
    let op = BinOp::Mul;
    Inst::BinopI { op, lhs, rhs_imm }
}

fn plus(lhs: ValueId, rhs: ValueId) -> Inst {
    let op = BinOp::Add;
    Inst::Binop { op, lhs, rhs }
}

fn call_with(target_pc: usize, args: &[ValueId]) -> Inst {
    let mut inst = call_to(target_pc);
    if let Inst::Call { call, .. } = &mut inst {
        (call.args, call.fixed_args) = (args.to_vec(), args.len());
    }
    inst
}

/// A caller past its budget is measured with what it has spliced so far
/// folded. Each of these bodies folds to a constant with the argument that
/// it gets, so all of them fit.
#[test]
fn the_budget_of_a_caller_is_for_what_is_left_of_the_splices() {
    let chain: u32 = 40;
    let mut body = alloc::vec![param(0)];
    body.extend((0..chain).map(|lhs| times(lhs, 5)));
    let end = body.len() as u32;
    let result = Terminator::Return(Some(chain));
    let callee = function(
        100,
        1,
        body,
        &[(0..end, Terminator::Jmp(1)), (end..end, result)],
    );
    let mut sums = alloc::vec![Inst::Imm(7), Inst::Imm(0)];
    for _ in 0..150 {
        let sum = sums.len() as ValueId - 1;
        sums.extend([call_with(100, &[0]), plus(sum, sum + 1)]);
    }
    let end = sums.len() as u32;
    let caller = function(1, 0, sums, &[(0..end, Terminator::Return(Some(end - 1)))]);
    let registers = super::super::sroa::Budget {
        usable: 12,
        fields: 12,
        caller: 8,
        unaligned: true,
    };
    for (split, left) in [(None, true), (Some(registers), false)] {
        let mut funcs = alloc::vec![caller.clone(), callee.clone()];
        funcs[0].is_internal = false;
        let limits = Limits {
            cap: 64,
            stack: StackGrowth::DEFAULT,
            repacked: false,
            marked_past_budget: true,
            split,
        };
        run_within(&mut funcs, limits, Target::LinuxX64.abi(), &BTreeMap::new());
        assert_eq!(calls_to(&funcs[0], 100) > 0, left);
    }
}

/// Two sites pass different constants to a function past the bound. It goes
/// into both if that leaves a body inside the bound at each of them.
#[test]
fn a_function_is_weighed_by_what_the_constants_of_a_site_leave() {
    let calls_left = |arm: u32, second: Inst, helper: u32| {
        // `h(p0 ? p1 * 5 * 5 ... : p1 * 7 * 7 ...)`
        let mut body = alloc::vec![param(0), param(1)];
        for factor in [5, 7] {
            let start = body.len() as u32;
            body.push(times(1, factor));
            body.extend((start..start + arm - 1).map(|lhs| times(lhs, factor)));
        }
        let end = body.len() as u32;
        body.push(Inst::Phi {
            incoming: alloc::vec![(1, 1 + arm), (2, end - 1)],
            kind: LoadKind::I64,
        });
        body.push(call_with(200, &[end]));
        let either = Terminator::Bnz {
            cond: 0,
            target: 1,
            fall_through: 2,
        };
        let blocks = [
            (0..2, either),
            (2..2 + arm, Terminator::Jmp(3)),
            (2 + arm..end, Terminator::Jmp(3)),
            (end..end + 2, Terminator::Return(Some(end + 1))),
        ];
        let callee = function(100, 2, body, &blocks);
        let sites = [call_with(100, &[1, 0]), call_with(100, &[2, 0])];
        let mut insts = alloc::vec![param(0), Inst::Imm(1), second];
        insts.extend(sites.into_iter().chain([plus(3, 4)]));
        let caller = function(1, 1, insts, &[(0..6, Terminator::Return(Some(5)))]);
        let mut chain = alloc::vec![param(0)];
        chain.extend((0..helper).map(|lhs| times(lhs, 3)));
        let blocks = [(0..helper + 1, Terminator::Return(Some(helper)))];
        let mut funcs = alloc::vec![caller, callee, function(200, 1, chain, &blocks)];
        funcs[0].is_internal = false;
        run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
        calls_to(&funcs[0], 100)
    };
    assert_eq!(calls_left(150, Inst::Imm(0), 1), 0);
    assert_eq!(calls_left(250, Inst::Imm(0), 1), 2);
    // Both pass the same, or one of them no constant.
    assert_eq!(calls_left(150, Inst::Imm(1), 1), 2);
    assert_eq!(calls_left(150, plus(0, 0), 1), 2);
    // What it alone calls is not part of it.
    assert_eq!(calls_left(150, Inst::Imm(0), 100), 0);
}

/// An argument passed by reference that a leaf reads in every term of a sum
/// is weighed as one read, unless a store between two of them can change it.
#[test]
fn an_argument_read_again_is_weighed_as_one_read() {
    let calls_left = |terms: i32, stores: bool| {
        let read = |addr, disp| Inst::Load {
            addr,
            disp,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let mut body = alloc::vec![param(0), param(1)];
        let mut sum = 0;
        for disp in (0..terms).map(|i| 8 * i) {
            let at = body.len() as ValueId;
            let (lhs, rhs) = (at, at + 1);
            let op = BinOp::Mul;
            body.extend([read(0, disp), read(1, 0)]);
            body.extend([Inst::Binop { op, lhs, rhs }, plus(sum, at + 2)]);
            sum = at + 3;
            if stores {
                body.push(Inst::Store {
                    addr: 0,
                    disp,
                    value: sum,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false,
                });
            }
        }
        let end = body.len() as u32;
        let callee = function(100, 2, body, &[(0..end, Terminator::Return(Some(sum)))]);
        let insts = alloc::vec![
            param(0),
            param(1),
            call_with(100, &[0, 1]),
            call_with(100, &[1, 0]),
            plus(2, 3)
        ];
        let caller = function(1, 2, insts, &[(0..5, Terminator::Return(Some(4)))]);
        let mut funcs = alloc::vec![caller, callee];
        funcs[0].is_internal = false;
        run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
        calls_to(&funcs[0], 100)
    };
    assert_eq!(calls_left(8, false), 0);
    assert_eq!(calls_left(6, true), 2);
    assert_eq!(calls_left(5, true), 0);
}

/// The inliner runs again for a callee whose size is now within its bound as
/// the inliner weighs it, though more instructions than that are left.
#[test]
fn a_callee_that_shrank_is_weighed_as_its_calls_would_be() {
    let shrank = |prev: usize, apart: bool| {
        let access = |disp| Inst::Load {
            addr: 1,
            disp,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        // The sum of 20 reads, of one place or of places apart.
        let mut body = alloc::vec![param(0), plus(0, 0)];
        let mut sum = 0;
        for i in 0..20 {
            let at = body.len() as ValueId;
            body.extend([access(if apart { 8 * i } else { 0 }), plus(sum, at)]);
            sum = at + 1;
        }
        let end = body.len() as u32;
        let callee = function(100, 1, body, &[(0..end, Terminator::Return(Some(sum)))]);
        let insts = alloc::vec![param(0), call_with(100, &[0])];
        let caller = function(1, 1, insts, &[(0..2, Terminator::Return(Some(1)))]);
        let sizes = BTreeMap::from([(1, 3), (100, prev)]);
        direct_call_participant_shrank(&[caller, callee], &sizes, &BTreeMap::new(), 32)
    };
    assert!(shrank(90, false));
    // It had that size before, or has it still.
    assert!(!shrank(30, false));
    assert!(!shrank(90, true));
}

/// A call-free (pooled) callee spliced at 8 sites grows the caller's
/// frame by one region, not one per site.
#[test]
fn callfree_region_pools_across_sites() {
    let abi = Target::LinuxX64.abi();
    let mut funcs = alloc::vec![multi_call_caller(1, 2, 100, 8), asm_callee(100, 4),];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert!(
        funcs[0]
            .insts
            .iter()
            .all(|i| !matches!(i, Inst::Call { .. })),
        "all 8 sites must inline"
    );
    assert_eq!(
        funcs[0].locals, 6,
        "8 splices of a 4-slot call-free callee must add one 4-slot region"
    );
}

/// In a frame repacked after the pass, each of the 8 splices takes slots
/// of its own, and the frame budget still charges the one region.
#[test]
fn repacked_splices_take_slots_of_their_own() {
    let abi = Target::LinuxX64.abi();
    let mut funcs = alloc::vec![multi_call_caller(1, 2, 100, 8), asm_callee(100, 4),];
    run_repacked(&mut funcs, 32, abi, &BTreeMap::new(), true);
    assert!(
        funcs[0]
            .insts
            .iter()
            .all(|i| !matches!(i, Inst::Call { .. })),
        "all 8 sites must inline"
    );
    assert_eq!(funcs[0].locals, 2 + 8 * 4, "one 4-slot region per splice");
}

/// A call-bearing callee off every call cycle reuses one per-callee
/// region across its sites.
#[test]
fn offcycle_callee_region_reused_across_sites() {
    let abi = Target::LinuxX64.abi();
    let mut funcs = alloc::vec![multi_call_caller(1, 2, 200, 2), calling_callee(200, 3, 999),];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    let inner_calls = funcs[0]
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 999))
        .count();
    assert_eq!(inner_calls, 2, "both spliced bodies keep the inner call");
    assert_eq!(
        funcs[0].locals, 5,
        "2 splices of a 3-slot off-cycle callee must share one region"
    );
}

/// A callee whose only call is indirect shares a region across its
/// sites: the target is never spliced and runs in a frame of its
/// own, so the call is opaque like an external one -- neither a
/// cycle member nor a stack-pointer taint source.
#[test]
fn indirect_call_callee_shares_region_across_sites() {
    let abi = Target::LinuxX64.abi();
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
        Inst::Imm(0x4000),
        Inst::CallIndirect {
            target: 2,
            call: CallOperands {
                args: alloc::vec![],
                callee_conv: crate::badc_codegen::target::CallConv::Target,
                fixed_args: 0,
                callee_variadic: false,
                fp_return: false,
                fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                arg_aggs: alloc::vec![].into(),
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
    ];
    let callee = FunctionSsa {
        ent_pc: 200,
        locals: 3,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 5],
        f32_values: alloc::vec![false; 5].into(),
        blocks: alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..4,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 4..5,
                terminator: Terminator::Return(Some(4)),
            },
        ]
        .into(),
        insts: insts.into(),
        ..Default::default()
    };
    let mut funcs = alloc::vec![multi_call_caller(1, 2, 200, 2), callee];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    let indirect = funcs[0]
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::CallIndirect { .. }))
        .count();
    assert_eq!(indirect, 2, "both spliced bodies keep the indirect call");
    assert_eq!(
        funcs[0].locals, 5,
        "2 splices of a 3-slot indirect-calling callee must share one region"
    );
}

/// A callee on a call cycle appends a region per site: a later round
/// can splice its mutual-recursion partner -- and with it another
/// activation of the callee -- inside a prior body, so its regions
/// never share.
#[test]
fn cycle_member_regions_append_per_site() {
    let abi = Target::LinuxX64.abi();
    let partner = FunctionSsa {
        ent_pc: 400,
        is_variadic: true,
        insts: alloc::vec![call_to(300), Inst::Imm(0)].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 2],
        f32_values: alloc::vec![false; 2].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }]
        .into(),
        ..Default::default()
    };
    let mut funcs = alloc::vec![
        multi_call_caller(1, 2, 300, 2),
        calling_callee(300, 2, 400),
        partner,
    ];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(
        funcs[0].locals, 6,
        "2 splices of a 2-slot cycle member must append 2 regions"
    );
}

/// Single-block leaf returning a constant, with `locals` frame slots
/// its body never names. The flat splice reproduces none of them, so
/// it relocates nothing into the caller.
fn flat_leaf(ent_pc: usize, locals: i64) -> FunctionSsa {
    FunctionSsa {
        ent_pc,
        locals,
        insts: alloc::vec![Inst::Imm(7)].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default()],
        f32_values: alloc::vec![false].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..1,
            terminator: Terminator::Return(Some(0)),
        }]
        .into(),
        ..Default::default()
    }
}

/// A required tail call stays a call: the site keeps its callee, and a
/// callee making one keeps its body, where the call ends the function.
#[test]
fn a_required_tail_call_is_neither_spliced_nor_spliced_into() {
    let abi = Target::LinuxX64.abi();
    let calls = |f: &FunctionSsa, pc: usize| {
        f.insts
            .iter()
            .any(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == pc))
    };
    let mark = |f: &mut FunctionSsa| {
        for i in f.insts.iter_mut() {
            if let Inst::Call { call, .. } = i {
                call.must_tail = true;
            }
        }
    };
    for required in [false, true] {
        let mut site = multi_call_caller(1, 0, 600, 1);
        site.insts[1] = Inst::LifetimeEnd(-1);
        site.blocks[0].terminator = Terminator::Return(Some(0));
        if required {
            mark(&mut site);
        }
        let mut funcs = alloc::vec![site, flat_leaf(600, 0)];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(calls(&funcs[0], 600), required, "site, required={required}");
        let mut tailing = multi_call_caller(500, 0, 600, 1);
        tailing.insts[1] = Inst::LifetimeEnd(-1);
        tailing.blocks[0].terminator = Terminator::Return(Some(0));
        if required {
            mark(&mut tailing);
        }
        let mut leaf = flat_leaf(600, 0);
        leaf.is_noinline = true;
        let mut funcs = alloc::vec![multi_call_caller(1, 0, 500, 1), tailing, leaf];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(
            calls(&funcs[0], 500),
            required,
            "callee, required={required}"
        );
    }
}

/// A callee that fills the structure it returns by the structure's slot, and reads it that
/// way, does so in the return slot of the call.
#[test]
fn a_result_written_by_its_slot_lands_in_the_return_slot() {
    use crate::badc_codegen::ir::{AggDesc, AggKind, StoreKind};
    let four_bytes = |n: u32| AggDesc {
        size: n,
        align: 1,
        member_align: 1,
        fields: Vec::new(),
        homogeneous: None,
        kind: AggKind::Composite,
    };
    let body = |insts: Vec<Inst>, terminator: Terminator| FunctionSsa {
        locals: 2,
        inst_src: alloc::vec![Default::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..insts.len() as u32,
            terminator,
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    };
    let store = |value: ValueId, off: i64, disp: i32| Inst::StoreLocal {
        off,
        disp,
        value,
        kind: StoreKind::I16,
        volatile: false,
        nsw: false,
    };
    let load = |off: i64, disp: i32| Inst::LoadLocal {
        off,
        disp,
        kind: LoadKind::U16,
        volatile: false,
    };
    // The last store is inside of a structure of 4 bytes, and not of one of 3.
    for (size, is_spliced) in [(4, true), (3, false)] {
        let insts = alloc::vec![
            Inst::Imm(7),
            store(0, -2, 0),
            load(-2, 0),
            store(2, -2, 2),
            Inst::LocalAddr(-2),
        ];
        let mut callee = body(insts, Terminator::Return(Some(4)));
        callee.ent_pc = 600;
        (callee.ret_agg, callee.agg_descs) = (Some(0), alloc::vec![four_bytes(size)]);
        let mut call = call_to(600);
        if let Inst::Call { call, .. } = &mut call {
            (call.ret_agg, call.ret_slot_local) = (Some(0), -1);
        }
        let insts = alloc::vec![call, load(-1, 2)];
        let mut caller = body(insts, Terminator::Return(Some(1)));
        (caller.ent_pc, caller.agg_descs) = (1, alloc::vec![four_bytes(size)]);
        let mut funcs = alloc::vec![caller, callee];
        run(&mut funcs, 32, Target::LinuxAarch64.abi(), &BTreeMap::new());
        let f = &funcs[0];
        let count = |is: &dyn Fn(&Inst) -> bool| f.insts.iter().filter(|i| is(i)).count();
        let stores = count(&|i| matches!(i, Inst::StoreLocal { off: -1, .. }));
        let loads = count(&|i| matches!(i, Inst::LoadLocal { off: -1, .. }));
        assert_eq!(calls_to(f, 600), usize::from(!is_spliced), "{:?}", f.insts);
        assert_eq!((stores, loads), if is_spliced { (2, 2) } else { (0, 1) });
    }
}

/// The caller frame gate bounds frame growth, so a callee that causes
/// none passes it. A leaf's own declared slots are not that growth:
/// the flat path allocates no caller slot for them. The shape is the
/// one a fixpoint produces -- iteration 1 splices the 400-slot callee
/// (gate not yet hit) and materializes its call to the leaf,
/// iteration 2 re-checks the gate at 402 slots and splices the leaf.
#[test]
fn flat_leaf_inlines_past_the_caller_frame_gate() {
    let abi = Target::LinuxX64.abi();
    for marked in [false, true] {
        let mut leaf = flat_leaf(600, 4);
        leaf.is_inline = marked;
        let mut funcs = alloc::vec![
            multi_call_caller(1, 2, 500, 1),
            calling_callee(500, 400, 600),
            leaf,
        ];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert!(
            funcs[0].locals > CALLER_FRAME_SLOTS,
            "the caller must be past the gate for this to mean anything"
        );
        assert!(
            !funcs[0]
                .insts
                .iter()
                .any(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 600)),
            "marked={marked}: a leaf relocating no slot must still splice"
        );
    }
}

/// The caller frame gate: once a caller's locals exceed both bounds,
/// an optional callee that relocates frame slots is no longer
/// spliced; a mandatory request still is. The per-site regions of an
/// sp-asm callee carry the caller past the bounds inside one round,
/// and the round's splice cap leaves the remaining sites for the next
/// one, where the gate is read.
#[test]
fn caller_frame_gate_blocks_optional_inlining() {
    let abi = Target::LinuxX64.abi();
    let over = 8;
    for always in [false, true] {
        let mut callee = asm_callee_with_template(100, 4, b"mov %%rsp, (%0)");
        callee.is_inline = always;
        callee.is_always_inline = always;
        // 64 splices of 4 slots stay within 11 times the caller's own
        // 30 cells and carry it past both pre-filter bounds.
        let mut funcs = alloc::vec![
            with_own_object(
                multi_call_caller(1, 2, 100, MAX_MULTI_BLOCK_SPLICE_STEPS + over),
                30
            ),
            callee,
        ];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        let calls = funcs[0]
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 100))
            .count();
        assert_eq!(
            calls,
            if always { 0 } else { over },
            "always={always}: gate must block exactly the optional frame-growing case"
        );
    }
}

/// The per-step splice cap bounds optional inlining only: a caller
/// whose optional sites exhaust every round's cap still has its
/// mandatory (`always_inline`) site spliced, wherever it sits.
#[test]
fn mandatory_site_is_spliced_past_the_cap() {
    let abi = Target::LinuxX64.abi();
    let optional_sites = MAX_MULTI_BLOCK_SPLICE_STEPS * INLINE_FIXPOINT_ITERS + 1;
    let mut caller = multi_call_caller(1, 2, 100, optional_sites);
    caller.insts.insert(optional_sites, call_to(200));
    caller
        .inst_src
        .push(crate::badc_codegen::ir::InstSrc::default());
    caller.f32_values.push(false);
    let n = caller.insts.len() as u32;
    caller.blocks[0].inst_range = 0..n;
    caller.blocks[0].terminator = Terminator::Return(Some(n - 1));
    let mut mandatory = asm_callee(200, 4);
    mandatory.is_inline = true;
    mandatory.is_always_inline = true;
    let mut funcs = alloc::vec![caller, asm_callee(100, 4), mandatory];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    let calls = |pc: usize| {
        funcs[0]
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == pc))
            .count()
    };
    assert_eq!(calls(200), 0, "the mandatory site must be spliced");
    assert!(
        calls(100) > 0,
        "the optional sites must have exhausted the cap"
    );
}

/// A body the size of the call it replaces leaves the caller's
/// instruction count alone. The caller is still marked as spliced,
/// which is what routes it to the post-inline promotions.
#[test]
fn a_size_neutral_splice_marks_the_caller() {
    let abi = Target::LinuxX64.abi();
    let mut funcs = alloc::vec![multi_call_caller(1, 2, 600, 1), flat_leaf(600, 0)];
    let before = funcs[0].insts.len();
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(funcs[0].insts.len(), before, "one call for one value");
    assert!(
        !funcs[0]
            .insts
            .iter()
            .any(|i| matches!(i, Inst::Call { .. })),
        "the call is gone"
    );
    assert!(funcs[0].did_inline, "and the caller is marked spliced");
}

/// The frame cost is the slots a splice relocates, so it follows the
/// path the splice takes: zero for a flat single-block callee whatever
/// it declares, the relocated slot count for one the reloc path takes.
#[test]
fn frame_cost_follows_the_splice_path() {
    assert_eq!(callee_facts(&flat_leaf(600, 4), None).frame_cost, 0);
    assert_eq!(callee_facts(&asm_callee(600, 4), None).frame_cost, 4);
    assert_eq!(
        callee_facts(&calling_callee(500, 6, 600), None).frame_cost,
        6
    );
}

fn calls_to(f: &FunctionSsa, pc: usize) -> usize {
    f.insts
        .iter()
        .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == pc))
        .count()
}

/// The frame budget caps what splices add: a caller whose own frame is
/// already past one page still takes a callee that adds a few slots.
#[test]
fn a_large_caller_absorbs_a_small_callee() {
    let abi = Target::LinuxX64.abi();
    let mut funcs = alloc::vec![
        multi_call_caller(1, CALLER_FRAME_ABS_SLOTS + 88, 500, 1),
        calling_callee(500, 4, 600),
        leaf(600),
    ];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(calls_to(&funcs[0], 500), 0, "the small callee is spliced");
}

/// The instruction budget caps what splices add: a caller past it on
/// its own still takes a small callee the source did not mark `inline`.
#[test]
fn a_long_caller_absorbs_a_small_unmarked_callee() {
    let abi = Target::LinuxX64.abi();
    let mut caller = multi_call_caller(1, 1, 500, 1);
    let body: Vec<Inst> = (0..CALLER_INST_BUDGET + 64)
        .flat_map(|_| {
            [
                Inst::Imm(3),
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: true,
                    nsw: false,
                },
            ]
        })
        .collect();
    let n = body.len() as u32;
    for inst in caller.insts.iter_mut() {
        inst.for_each_operand_mut(|v| *v += n);
    }
    let mut insts = body;
    for (i, inst) in insts.iter_mut().enumerate() {
        if let Inst::StoreLocal { value, .. } = inst {
            *value = i as u32 - 1;
        }
    }
    insts.append(&mut caller.insts);
    caller.insts = insts.into();
    let total = caller.insts.len() as u32;
    caller.inst_src = alloc::vec![crate::badc_codegen::ir::InstSrc::default(); total as usize];
    caller.f32_values = alloc::vec![false; total as usize].into();
    caller.blocks[0].inst_range = 0..total;
    caller.blocks[0].terminator = Terminator::Return(Some(total - 1));
    assert!(emitted_inst_count(&caller) > CALLER_INST_BUDGET);
    let mut funcs = alloc::vec![caller, calling_callee(500, 4, 600), leaf(600)];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(calls_to(&funcs[0], 500), 0, "the small callee is spliced");
}

/// Splices are charged against one budget per caller: two callees whose
/// slots together pass it take the first and leave the second.
#[test]
fn splices_past_the_frame_budget_stay_out_of_line() {
    let abi = Target::LinuxX64.abi();
    let half = CALLER_FRAME_ABS_SLOTS / 2 + 44;
    let mut caller = multi_call_caller(1, 0, 500, 1);
    caller.insts.insert(1, call_to(501));
    caller
        .inst_src
        .push(crate::badc_codegen::ir::InstSrc::default());
    caller.f32_values.push(false);
    caller.blocks[0].inst_range = 0..3;
    caller.blocks[0].terminator = Terminator::Return(Some(2));
    // An own frame 11 times which holds both splices, so the absolute
    // bound alone decides.
    let factor = 1 + StackGrowth::DEFAULT.growth / 100;
    let caller = with_own_object(caller, 2 * half / factor + 1);
    let wide = |pc: usize| {
        let mut c = calling_callee(pc, half, 600);
        // One object spans the whole frame, so the splice keeps every cell.
        c.multi_cell_slots = alloc::vec![(-half, half)];
        c
    };
    let mut funcs = alloc::vec![caller, wide(500), wide(501), leaf(600)];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(
        calls_to(&funcs[0], 500) + calls_to(&funcs[0], 501),
        1,
        "exactly one of the two fits the budget"
    );
}

/// The `StackGrowth` bounds: an optional splice whose growth
/// carries the caller's frame past 256 bytes and past 11 times the
/// caller's own frame stays a call; a mandatory one is spliced, and so
/// is one that stays under either bound.
#[test]
fn a_large_frame_callee_stays_out_of_a_small_caller() {
    let abi = Target::LinuxX64.abi();
    let wide = |cells: i64, always: bool| {
        let mut c = calling_callee(500, cells, 600);
        c.multi_cell_slots = alloc::vec![(-cells, cells)];
        c.is_inline = always;
        c.is_always_inline = always;
        c
    };
    for (own, cells, always, spliced) in [
        (2, 40, false, false),
        (2, 40, true, true),
        (4, 30, false, true),
        (0, StackGrowth::DEFAULT.frame / 8, false, true),
    ] {
        let caller = multi_call_caller(1, 0, 500, 1);
        let caller = if own > 0 {
            with_own_object(caller, own)
        } else {
            caller
        };
        let mut funcs = alloc::vec![caller, wide(cells, always), leaf(600)];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        assert_eq!(
            calls_to(&funcs[0], 500) == 0,
            spliced,
            "own={own} callee={cells} always={always}"
        );
    }
    // `-fconserve-stack`: 192 bytes is within 256 but past 100, and
    // 24 cells past 400% over 4.
    for (stack, spliced) in [(StackGrowth::DEFAULT, true), (StackGrowth::CONSERVE, false)] {
        let caller = with_own_object(multi_call_caller(1, 0, 500, 1), 4);
        let mut funcs = alloc::vec![caller, wide(20, false), leaf(600)];
        super::run(
            &mut funcs,
            Limits {
                cap: 32,
                stack,
                repacked: false,
                marked_past_budget: true,
                split: None,
            },
            abi,
            &BTreeMap::new(),
            &BTreeMap::new(),
            None,
            &mut BTreeMap::new(),
            &mut Sink::default(),
        );
        assert_eq!(calls_to(&funcs[0], 500) == 0, spliced, "{}%", stack.growth);
    }
}

/// `growth` is what `place` adds to the frame for the same request:
/// nothing for a region that holds the request, the difference for
/// the region on top of the frame, the whole request otherwise.
#[test]
fn region_growth_matches_placement() {
    for (pool, needed, locals) in [
        (Some((10, 4)), 3, 20),
        (Some((10, 4)), 6, 14),
        (Some((10, 4)), 6, 20),
        (None, 5, 20),
    ] {
        let mut r = CallerRegions {
            pool,
            ..Default::default()
        };
        let splice = splice_of(Some(RegionKey::Pool), needed);
        let grows = r.growth(&splice, locals);
        let base = r.place(&splice, locals);
        assert_eq!(
            grows,
            (base + needed).max(locals) - locals,
            "{pool:?} {needed} {locals}"
        );
    }
    let alone = splice_of(None, 5);
    assert_eq!(CallerRegions::default().growth(&alone, 20), 5);
}

fn splice_of(key: Option<RegionKey>, needed: i64) -> SpliceFrame {
    SpliceFrame {
        key,
        needed,
        around: 0,
        body: FrameUse {
            chain: needed,
            apart: 0,
        },
        ends_sharing: false,
        is_mandatory: false,
    }
}

/// In a repacked frame the bodies of sibling calls take the same storage. A
/// body inside another's and volatile objects are counted on top.
#[test]
fn a_repacked_frame_is_charged_its_deepest_chain() {
    let abi = Target::LinuxX64.abi();
    let half = CALLER_FRAME_ABS_SLOTS / 2 + 44;
    for (second, inner, is_volatile, repacked, left) in [
        (501, 600, false, true, 0),
        (501, 600, false, false, 1),
        (501, 600, true, true, 1),
        (600, 501, false, true, 1),
    ] {
        let wide = |pc: usize, calls: usize| {
            let mut c = calling_callee(pc, half, calls);
            c.multi_cell_slots = alloc::vec![(-half, half)];
            if let Inst::StoreLocal { volatile, .. } = &mut c.insts[1] {
                *volatile = is_volatile;
            }
            c
        };
        let mut caller = multi_call_caller(1, 0, 500, 2);
        caller.insts[1] = call_to(second);
        let factor = 1 + StackGrowth::DEFAULT.growth / 100;
        let caller = with_own_object(caller, 2 * half / factor + 1);
        let mut funcs = alloc::vec![caller, wide(500, inner), wide(501, 600), leaf(600)];
        run_repacked(&mut funcs, 32, abi, &BTreeMap::new(), repacked);
        assert_eq!(
            calls_to(&funcs[0], 500) + calls_to(&funcs[0], 501),
            left,
            "second={second} inner={inner} volatile={is_volatile} repacked={repacked}"
        );
    }
}

/// A body that brings assembly on the stack pointer into the frame is charged
/// the storage of all others. One that only calls such a function is not.
#[test]
fn the_body_that_ends_the_sharing_is_charged_for_all() {
    let abi = Target::LinuxX64.abi();
    let half = CALLER_FRAME_ABS_SLOTS / 2 + 44;
    let switch = |pc| asm_callee_with_template(pc, 1, b"mov %%rsp, (%0)");
    for (wide_bodies, left) in [(1, 0), (2, 1)] {
        let wide = |pc: usize| {
            let mut c = calling_callee(pc, half, 700);
            c.multi_cell_slots = alloc::vec![(-half, half)];
            c
        };
        let mut caller = multi_call_caller(1, 0, 502, wide_bodies + 1);
        for (i, pc) in (500..500 + wide_bodies).enumerate() {
            caller.insts[i] = call_to(pc);
        }
        let caller = with_own_object(caller, half / 5);
        let mut outside = switch(700);
        outside.is_noinline = true;
        let mut funcs = alloc::vec![caller, wide(500), wide(501), switch(502), outside];
        run_repacked(&mut funcs, 32, abi, &BTreeMap::new(), true);
        assert_eq!(calls_to(&funcs[0], 500) + calls_to(&funcs[0], 501), 0);
        assert_eq!(calls_to(&funcs[0], 502), left, "{wide_bodies} wide bodies");
    }
}

/// The bounds hold for what the optional splices add to a repacked frame: the
/// cells of a mandatory one are the caller's own.
#[test]
fn a_mandatory_body_is_the_callers_own_to_the_bounds() {
    let abi = Target::LinuxX64.abi();
    for (always, repacked, left) in [(true, true, 0), (false, true, 1), (true, false, 1)] {
        let object = |pc: usize, cells: i64| {
            let mut c = calling_callee(pc, cells, 600);
            c.multi_cell_slots = alloc::vec![(-cells, cells)];
            c
        };
        let mut caller = multi_call_caller(1, 0, 500, 2);
        caller.insts[1] = call_to(501);
        let mut first = object(500, 40);
        first.is_always_inline = always;
        let mut funcs = alloc::vec![
            with_own_object(caller, 1),
            first,
            object(501, 300),
            leaf(600)
        ];
        run_repacked(&mut funcs, 32, abi, &BTreeMap::new(), repacked);
        assert_eq!(calls_to(&funcs[0], 500), usize::from(!always));
        assert_eq!(
            calls_to(&funcs[0], 501),
            left,
            "always={always} repacked={repacked}"
        );
    }
}

/// A function passed to itself is the target of a call in its own spliced
/// body. That call stays indirect, so the recursion is not unrolled.
#[test]
fn a_body_is_not_spliced_into_itself_through_a_pointer() {
    let abi = Target::LinuxX64.abi();
    let pass_first = |inst: &mut Inst| {
        let call = inst.call_operands_mut().expect("a call");
        (call.args, call.fixed_args) = (alloc::vec![0], 1);
    };
    let taking = |pc: usize, target: usize| {
        let mut c = calling_callee(pc, 1, target);
        c.n_params = 1;
        c.insts[0] = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        pass_first(&mut c.insts[2]);
        c
    };
    for repacked in [false, true] {
        let mut caller = multi_call_caller(1, 0, 500, 1);
        caller.insts.insert(0, Inst::ImmCode(500));
        caller.inst_src.push(Default::default());
        caller.f32_values.push(false);
        caller.blocks[0].inst_range = 0..3;
        caller.blocks[0].terminator = Terminator::Return(Some(1));
        pass_first(&mut caller.insts[1]);
        let mut applies = taking(501, 0);
        let Inst::Call { call, .. } = core::mem::replace(&mut applies.insts[2], Inst::Imm(0))
        else {
            unreachable!("built as a call");
        };
        applies.insts[2] = Inst::CallIndirect { target: 0, call };
        let mut funcs = alloc::vec![caller, taking(500, 501), applies];
        run_repacked(&mut funcs, 32, abi, &BTreeMap::new(), repacked);
        let count = |is: fn(&Inst) -> bool| funcs[0].insts.iter().filter(|i| is(i)).count();
        assert_eq!(
            count(|i| matches!(i, Inst::Call { .. })),
            0,
            "repacked={repacked}"
        );
        assert_eq!(
            count(|i| matches!(i, Inst::CallIndirect { .. })),
            1,
            "repacked={repacked}"
        );
        assert_eq!(
            count(|i| matches!(i, Inst::StoreLocal { .. })),
            2,
            "repacked={repacked}"
        );
    }
}

/// The absolute frame bound: a callee whose relocated slots would
/// carry the caller's region past one page is not spliced, even though
/// the caller's frame has not grown relative to its pre-inline size,
/// so the relative gate never fires. A mandatory request is still
/// honored.
#[test]
fn caller_frame_absolute_bound_blocks_optional_inlining() {
    let abi = Target::LinuxX64.abi();
    for always in [false, true] {
        // The same shape the relative-gate test uses, whose 400-slot
        // callee is spliced in the first round; here the callee's own
        // slots alone cross the absolute bound, so the caller's
        // starting frame is irrelevant and the relative gate cannot be
        // what blocks it.
        let mut callee = calling_callee(500, CALLER_FRAME_ABS_SLOTS + 1, 600);
        // One object spans the whole frame, so the splice keeps every cell.
        callee.multi_cell_slots =
            alloc::vec![(-(CALLER_FRAME_ABS_SLOTS + 1), CALLER_FRAME_ABS_SLOTS + 1)];
        callee.is_inline = always;
        callee.is_always_inline = always;
        let leaf = FunctionSsa {
            ent_pc: 600,
            insts: alloc::vec![Inst::Imm(7)].into(),
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default()],
            f32_values: alloc::vec![false].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(Some(0)),
            }]
            .into(),
            ..Default::default()
        };
        let mut funcs = alloc::vec![multi_call_caller(1, 2, 500, 1), callee, leaf];
        run(&mut funcs, 32, abi, &BTreeMap::new());
        let calls = funcs[0]
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 500))
            .count();
        assert_eq!(
            calls,
            usize::from(!always),
            "always={always}: absolute bound must block exactly the optional case"
        );
    }
}

/// A callee whose asm names the stack pointer appends a region per
/// site: a stack switch can park one activation -- suspended mid-body
/// on another stack -- while a later site runs, so sites never share.
#[test]
fn sp_asm_callee_regions_append_per_site() {
    let abi = Target::LinuxX64.abi();
    let mut funcs = alloc::vec![
        multi_call_caller(1, 2, 100, 2),
        asm_callee_with_template(100, 4, b"mov %%rsp, (%0)"),
    ];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(
        funcs[0].locals, 10,
        "2 sites of a 4-slot sp-asm callee append"
    );
}

/// A caller that can come to execute stack-pointer asm -- here through
/// a call to a non-candidate holding one -- gets no region sharing for
/// any callee.
#[test]
fn sp_tainted_caller_disables_region_reuse() {
    let abi = Target::LinuxX64.abi();
    let mut caller = multi_call_caller(1, 2, 100, 2);
    caller.insts.insert(0, call_to(999));
    caller
        .inst_src
        .push(crate::badc_codegen::ir::InstSrc::default());
    caller.f32_values.push(false);
    let end = caller.insts.len() as u32;
    caller.blocks[0].inst_range = 0..end;
    caller.blocks[0].terminator = Terminator::Return(Some(end - 1));
    let mut sw = asm_callee_with_template(999, 1, b"mov %%rsp, (%0)");
    sw.is_noinline = true; // keep it out of the candidate set
    let mut funcs = alloc::vec![caller, asm_callee(100, 4), sw];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert_eq!(funcs[0].locals, 10, "sp-tainted caller: sites append");
}

/// Stack-pointer template detection: x86 and arm64 spellings match;
/// mnemonics merely containing the letters do not.
#[test]
fn sp_template_detection() {
    use crate::badc_codegen::ir::AsmBlock;
    let blk = |t: &[u8]| AsmBlock {
        template: t.to_vec(),
        operands: alloc::vec![],
        clobber_regs: 0,
        clobber_fp_regs: 0,
        late_clobbers: (0, 0),
        clobber_memory: false,
        basic: false,
        volatile: true,
    };
    for t in [
        b"mov %%rsp, 24(%%rdx)".as_slice(),
        b"mov %0, %%rsp",
        b"mov x9, sp",
        b"add sp, sp, #16",
        b"mov w9, wsp",
        b"mov %esp, %eax",
    ] {
        assert!(blk(t).references_sp());
    }
    for t in [
        b"casp x0, x1, x2, x3, [x5]".as_slice(),
        b"stp x29, x30, [x8]",
        b"mov %0, 1",
        b"cpuid",
    ] {
        assert!(!blk(t).references_sp());
    }
}

/// Direct-call cycle membership: mutual recursion and self edges are
/// members; acyclic callers and leaves are not.
#[test]
fn call_cycle_membership() {
    let f = |ent_pc: usize, targets: &[usize]| FunctionSsa {
        ent_pc,
        insts: targets.iter().map(|&t| call_to(t)).collect(),
        ..Default::default()
    };
    let funcs = alloc::vec![f(1, &[2]), f(2, &[1]), f(3, &[1]), f(4, &[4]), f(5, &[]),];
    let sccs = call_graph_sccs(&funcs);
    assert_eq!(sccs.cyclic, BTreeSet::from([1, 2, 4]));
    // Mutual recursion is one component; a caller of it is another,
    // numbered above the component it reaches.
    assert_eq!(sccs.comp[0], sccs.comp[1]);
    assert!(sccs.comp[2] > sccs.comp[0]);
}

/// A self-recursive callee is not a candidate: inlining it does not
/// remove the recursion, so it would only unroll the call tree.
#[test]
fn self_recursive_callee_is_rejected() {
    let abi = Target::LinuxX64.abi();
    let call_self = Inst::Call {
        target_pc: 5,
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
    };
    let f = FunctionSsa {
        ent_pc: 5,
        insts: alloc::vec![call_self, Inst::Imm(0)].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 2],
        f32_values: alloc::vec![false; 2].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }]
        .into(),
        ..Default::default()
    };
    let mut reason = alloc::string::String::new();
    assert!(!is_inline_candidate(&f, 32, abi, Some(&mut reason)));
    assert_eq!(reason, "self-recursive");
}

/// A recursive caller's frame is charged for the cells that its code names.
/// One that earlier passes emptied takes a small callee, one that holds an
/// object of that size does not.
#[test]
fn a_recursive_caller_is_judged_by_the_cells_it_uses() {
    let cells = RECURSIVE_FRAME_SLOTS + 8;
    let recursive = || {
        let mut f = summing_caller(1, 100, 2);
        f.insts[0] = call_to(1);
        f.locals = cells;
        f
    };
    let calls_left = |caller: FunctionSsa| {
        let mut funcs = alloc::vec![caller, flat_leaf(100, 0)];
        run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
        calls_to(&funcs[0], 100)
    };
    assert_eq!(calls_left(recursive()), 0);
    assert_eq!(calls_left(with_own_object(recursive(), cells)), 1);
}

/// A byte-access helper the way the byte-merge pass leaves it: one
/// wide load plus a byte-order reversal carrying the result, with
/// the superseded per-byte tree still in the arena unread.
fn superseded_byte_helper(ent_pc: usize, groups: usize, merged: bool) -> FunctionSsa {
    let mut insts = alloc::vec![Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64,
    }];
    if merged {
        insts.push(Inst::Load {
            addr: 0,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        });
        insts.push(Inst::Bswap { value: 1, width: 8 });
    }
    let mut acc = NO_VALUE;
    for g in 0..groups {
        insts.push(Inst::Load {
            addr: 0,
            disp: g as i32,
            kind: LoadKind::U8,
            volatile: false,
            align: 0,
            pc_rel: false,
        });
        let byte = insts.len() as ValueId - 1;
        // In range and nonzero, so the cleanup the size is measured
        // after keeps every shift.
        insts.push(Inst::BinopI {
            op: BinOp::Shl,
            lhs: byte,
            rhs_imm: (8 * (g % 7 + 1)) as i64,
        });
        let shifted = insts.len() as ValueId - 1;
        acc = if acc == NO_VALUE {
            shifted
        } else {
            insts.push(Inst::Binop {
                op: BinOp::Or,
                lhs: acc,
                rhs: shifted,
            });
            insts.len() as ValueId - 1
        };
    }
    // The merge repoints the Return at the wide load and leaves the
    // tree unread; without it the tree is the body.
    let result = if merged { 2 } else { acc };
    let n = insts.len() as u32;
    FunctionSsa {
        ent_pc,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n,
            terminator: Terminator::Return(Some(result)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// The cap is a code-growth bound, so it measures what the emit
/// issues: a helper whose arena is four times the cap still inlines
/// when what survives is three instructions.
#[test]
fn superseded_values_do_not_count_against_the_body_cap() {
    let abi = Target::LinuxX64.abi();
    let f = superseded_byte_helper(5, 40, true);
    assert!(f.insts.len() > 3 * 32, "the arena must exceed the cap");
    assert_eq!(
        emitted_inst_count(&f),
        4,
        "ParamRef + Load + Bswap + Return"
    );
    assert!(is_inline_candidate(&f, 32, abi, None));
}

/// The same arena with the tree still feeding the Return: nothing is
/// superseded, the emit issues all of it, and the cap holds.
#[test]
fn live_body_over_the_cap_stays_out_of_line() {
    let abi = Target::LinuxX64.abi();
    let f = superseded_byte_helper(5, 40, false);
    assert_eq!(emitted_inst_count(&f), f.insts.len() + 1);
    let mut reason = alloc::string::String::new();
    assert!(!is_inline_candidate(&f, 32, abi, Some(&mut reason)));
    assert_eq!(reason, "121 insts > cap 32");
}

/// `superseded_byte_helper(_, n, false)` emits `3n + 1`
/// instructions: the `n` whose body lands just under `bound`, and the
/// `n` whose body lands well past it.
fn helper_ns(bound: usize) -> (usize, usize) {
    ((bound - 1) / 3, (2 * bound) / 3)
}

/// The `inline` specifier raises the body-size bound; it does not
/// remove it. A marked body between `cap` and `MARKED_CAP_FACTOR`
/// times it is a candidate, one past the product is not, and the
/// report names the bound that was applied. A mandatory request is
/// admitted at either size.
#[test]
fn the_inline_specifier_raises_the_body_cap_without_removing_it() {
    let abi = Target::LinuxX64.abi();
    let cap = 32u32;
    let marked = cap as usize * MARKED_CAP_FACTOR;
    let (n_under, n_over) = helper_ns(marked);
    let mut under = superseded_byte_helper(5, n_under, false);
    under.is_inline = true;
    assert!(emitted_inst_count(&under) > cap as usize);
    assert!(emitted_inst_count(&under) <= marked);
    assert!(is_inline_candidate(&under, cap, abi, None));

    let mut over = superseded_byte_helper(5, n_over, false);
    over.is_inline = true;
    let n = emitted_inst_count(&over);
    assert!(n > marked);
    let mut reason = alloc::string::String::new();
    assert!(!is_inline_candidate(&over, cap, abi, Some(&mut reason)));
    assert_eq!(reason, alloc::format!("{n} insts > cap {marked}"));

    over.is_always_inline = true;
    assert!(
        is_inline_candidate(&over, cap, abi, None),
        "a mandatory request carries no size bound"
    );
}

/// The same bound over the expanded count the round admits on: a
/// marked callee under `MARKED_CAP_FACTOR` times the cap is spliced
/// into its caller, one past it keeps its call.
#[test]
fn a_marked_body_past_the_raised_cap_keeps_its_call() {
    let abi = Target::LinuxX64.abi();
    let cap = 32u32;
    let (n_under, n_over) = helper_ns(cap as usize * MARKED_CAP_FACTOR);
    for (n, spliced) in [(n_under, true), (n_over, false)] {
        let mut callee = superseded_byte_helper(100, n, false);
        callee.is_inline = true;
        let mut funcs = alloc::vec![
            FunctionSsa {
                ent_pc: 1,
                insts: alloc::vec![call_to(100)].into(),
                inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 1],
                f32_values: alloc::vec![false; 1].into(),
                blocks: alloc::vec![Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..1,
                    terminator: Terminator::Return(Some(0)),
                }]
                .into(),
                ..Default::default()
            },
            callee,
        ];
        run(&mut funcs, cap, abi, &BTreeMap::new());
        let calls = funcs[0]
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == 100))
            .count();
        assert_eq!(
            calls,
            usize::from(!spliced),
            "n={n}: a marked body is bounded at {b} emitted instructions",
            b = cap as usize * MARKED_CAP_FACTOR
        );
    }
}

/// A body measures small while its own calls are still calls; the
/// caller pays the callee's expanded body once per site. The
/// candidacy count weighs that expansion, so a mid-level helper
/// under the cap on its own but over it once its leaves fold in
/// stays out of line, and the leaves it calls do not.
#[test]
fn expanded_body_over_the_cap_stays_out_of_line() {
    // A leaf of 22 emitted instructions, and a mid-level body whose
    // own values are 2 and which calls the leaf twice.
    let leaf = superseded_byte_helper(1, 7, false);
    assert_eq!(emitted_inst_count(&leaf), 22);
    let mid = FunctionSsa {
        ent_pc: 2,
        insts: alloc::vec![call_to(1), call_to(1)].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 2],
        f32_values: alloc::vec![false; 2].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }]
        .into(),
        ..Default::default()
    };
    assert_eq!(emitted_inst_count(&mid), 3);
    let funcs = alloc::vec![leaf, mid];
    let sccs = call_graph_sccs(&funcs);
    let read: Vec<&FunctionSsa> = funcs.iter().collect();
    let own: Vec<_> = funcs.iter().map(|f| Some(emitted_inst_count(f))).collect();
    // 3 + 2 * (22 - 1): each site trades its one call for the body.
    assert_eq!(
        inlined_inst_counts(&read, &Indices::new(&funcs), &own, &|i| sccs.comp[i], 32),
        alloc::vec![22, 45]
    );
    let admitted = |cap: u32| {
        let e = inlined_inst_counts(&read, &Indices::new(&funcs), &own, &|i| sccs.comp[i], cap);
        (0..2).filter(|&i| e[i] <= cap as usize).count()
    };
    // The leaf fits a cap of 32; the mid-level body does not, though
    // the values it holds do.
    assert_eq!(admitted(32), 1);
    assert_eq!(admitted(64), 2);
}

/// A call inside a cycle counts as one: the splice declines it, so it
/// cannot expand away and must not run the estimate up.
#[test]
fn a_call_inside_a_cycle_does_not_expand_the_estimate() {
    let mutual = |ent_pc: usize, target: usize| FunctionSsa {
        ent_pc,
        insts: alloc::vec![Inst::Imm(0), call_to(target)].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 2],
        f32_values: alloc::vec![false; 2].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }]
        .into(),
        ..Default::default()
    };
    let funcs = alloc::vec![mutual(1, 2), mutual(2, 1)];
    let sccs = call_graph_sccs(&funcs);
    assert_eq!(sccs.cyclic, BTreeSet::from([1, 2]));
    let read: Vec<&FunctionSsa> = funcs.iter().collect();
    let own: Vec<_> = funcs.iter().map(|f| Some(emitted_inst_count(f))).collect();
    assert_eq!(
        inlined_inst_counts(&read, &Indices::new(&funcs), &own, &|i| sccs.comp[i], 32),
        alloc::vec![2, 2]
    );
}

/// The arena holds no branches, so a body whose live values fit the
/// cap can still emit past it. Counting values alone admitted
/// 30-block bodies at a cap of 64.
#[test]
fn block_branches_count_against_the_body_cap() {
    let abi = Target::LinuxX64.abi();
    // `n` blocks of one live value each, chained to a single Return:
    // a power of the parameter, read by the next block's.
    let chain = |n: usize| {
        let step = |i: usize| match i {
            0 => Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            _ => Inst::Binop {
                op: crate::badc_codegen::ir::BinOp::Mul,
                lhs: i as u32 - 1,
                rhs: 0,
            },
        };
        let insts: Vec<Inst> = (0..n).map(step).collect();
        FunctionSsa {
            ent_pc: 5,
            n_params: 1,
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            blocks: (0..n as u32)
                .map(|i| Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: i..i + 1,
                    terminator: if i as usize + 1 == n {
                        Terminator::Return(Some(i))
                    } else {
                        Terminator::Jmp(i + 1)
                    },
                })
                .collect(),
            insts: insts.into(),
            ..Default::default()
        }
    };
    let f = chain(20);
    assert_eq!(emitted_inst_count(&f), 40, "20 values and 20 branches");
    let mut reason = alloc::string::String::new();
    assert!(!is_inline_candidate(&f, 32, abi, Some(&mut reason)));
    assert_eq!(reason, "40 insts > cap 32");
    assert!(is_inline_candidate(&chain(15), 32, abi, None));
}

/// The splice reproduces the emitted body, not the arena: a
/// superseded tree copied at every call site would cost the caller's
/// arena, and every pass behind this one, for code no emit issues.
#[test]
fn splice_drops_the_superseded_tree() {
    let callee = superseded_byte_helper(5, 40, true);
    let arg = Inst::Imm(0);
    let mut call = call_to(5);
    if let Inst::Call { call, .. } = &mut call {
        let CallOperands { args, .. } = &mut **call;
        args.push(0);
    }
    let caller = FunctionSsa {
        ent_pc: 1,
        insts: alloc::vec![arg, call].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 2],
        f32_values: alloc::vec![false; 2].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }]
        .into(),
        ..Default::default()
    };
    let mut funcs = alloc::vec![callee, caller];
    run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
    let out = &funcs[1];
    assert!(
        !out.insts.iter().any(|i| matches!(i, Inst::Call { .. })),
        "the call must have been spliced"
    );
    assert!(
        out.insts.len() < 8,
        "the splice carried {} insts into the caller; only the wide \
         load and its reversal are emitted",
        out.insts.len()
    );
}

/// The multi-block splice counts new value ids in one pass and
/// re-derives them while emitting, so both must drop the same
/// values or the caller names ids past its arena.
#[test]
fn multi_block_splice_ids_stay_within_the_arena() {
    // Two blocks joining through a phi that reads the wide load; the
    // superseded tree sits in the second block with nothing reading it.
    let mut callee = superseded_byte_helper(5, 20, true);
    let split = 3;
    let n = callee.insts.len() as u32;
    callee.insts.push(Inst::Phi {
        incoming: alloc::vec![(0, 2)],
        kind: LoadKind::I64,
    });
    callee
        .inst_src
        .push(crate::badc_codegen::ir::InstSrc::default());
    callee.f32_values.push(false);
    callee.blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..split,
            terminator: Terminator::Bz {
                cond: 2,
                target: 1,
                fall_through: 1,
            },
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: split..n + 1,
            terminator: Terminator::Return(Some(n)),
        },
    ]
    .into();
    let mut call = call_to(5);
    if let Inst::Call { call, .. } = &mut call {
        let CallOperands { args, .. } = &mut **call;
        args.push(0);
    }
    let caller = FunctionSsa {
        ent_pc: 1,
        insts: alloc::vec![Inst::Imm(0), call].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 2],
        f32_values: alloc::vec![false; 2].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }]
        .into(),
        extern_call_refs: alloc::vec![(1, 9)].into(),
        ..Default::default()
    };
    let mut funcs = alloc::vec![callee, caller];
    run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
    let out = &funcs[1];
    assert!(
        !out.insts.iter().any(|i| matches!(i, Inst::Call { .. })),
        "the call must have been spliced"
    );
    assert!(
        out.extern_call_refs.is_empty(),
        "the spliced call's symbol reference names no call: {:?}",
        out.extern_call_refs
    );
    let arena = out.insts.len() as ValueId;
    for (i, inst) in out.insts.iter().enumerate() {
        inst.for_each_operand(|v| {
            assert!(v < arena, "v{i} operands value {v} past {arena}");
        });
    }
    for blk in &out.blocks {
        let mut term = blk.terminator;
        term.for_each_operand_mut(|v| {
            assert!(*v < arena, "terminator names value {v} past {arena}");
        });
        assert!(blk.inst_range.end <= arena);
    }
}

/// A two-Return callee is a candidate whose returns route into a
/// postfix join phi: an integer one, a `double` one returning constants,
/// which join in the FP file, and not a floating one of a type the join
/// does not take (here none recorded).
#[test]
fn multi_return_candidacy_needs_a_joinable_result() {
    let abi = Target::LinuxX64.abi();
    // block 0: Bz(cond) -> b1 / b2; b1: Return(imm); b2: Return(imm).
    let two_return = |ret_is_fp: bool, ret_type_tag: Option<i64>| FunctionSsa {
        n_params: 1,
        ret_is_fp,
        ret_type_tag,
        insts: alloc::vec![Inst::Imm(0), Inst::Imm(1), Inst::Imm(2)].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 3],
        f32_values: alloc::vec![false; 3].into(),
        blocks: alloc::vec![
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
        ]
        .into(),
        ..Default::default()
    };
    assert!(is_inline_candidate(&two_return(false, None), 32, abi, None));
    let double = Some(crate::badc_codegen::types::Ty::Double as i64);
    assert!(is_inline_candidate(
        &two_return(true, double),
        32,
        abi,
        None
    ));
    let mut reason = alloc::string::String::new();
    assert!(!is_inline_candidate(
        &two_return(true, None),
        32,
        abi,
        Some(&mut reason)
    ));
    assert_eq!(reason, "2 FP Return blocks (need 1)");
}

/// A variadic always_inline callee cannot be inlined; the candidate
/// filter reports the reason through the optional sink.
#[test]
fn variadic_reject_reason_is_reported() {
    let f = FunctionSsa {
        is_variadic: true,
        is_always_inline: true,
        insts: vec![Inst::Intrinsic {
            kind: crate::badc_codegen::op::Intrinsic::VaStart as i64,
            args: Vec::new(),
        }]
        .into(),
        blocks: vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..1,
            terminator: Terminator::Return(None),
        }]
        .into(),
        ..Default::default()
    };
    let mut reason = alloc::string::String::new();
    let ok = is_inline_candidate(&f, 32, Target::LinuxX64.abi(), Some(&mut reason));
    assert!(!ok);
    assert_eq!(reason, "variadic body reads its argument tail");
}

/// A volatile access the splice would drop keeps the callee out of
/// line (C99 5.1.2.3p2 / 6.7.3p6): a dead volatile read of a cell
/// past the declared parameters (no argument to materialize the cell
/// from) and a volatile local store both reject; the same shapes
/// without `volatile` stay candidates. A callee without inline asm
/// keeps the strict flat-path gates, so the negative-slot store
/// still rejects when volatile. A volatile read of a declared
/// parameter's cell is materialized instead and stays a candidate.
/// An atomic access through a pointer -- a load, a store, a
/// read-modify-write, a compare-and-exchange -- names no frame state, so
/// a body holding one, the accessor shape of `atomic_load_explicit`, is a
/// candidate as a plain load or store through the pointer is.
#[test]
fn an_atomic_accessor_is_a_candidate() {
    use crate::badc_codegen::ir::{AtomicRmwOp, MemOrder};
    let abi = Target::LinuxX64.abi();
    let order = MemOrder::Relaxed;
    let param = Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64,
    };
    let bodies = [
        alloc::vec![
            param.clone(),
            Inst::AtomicLoad {
                addr: 0,
                width: 8,
                order
            }
        ],
        alloc::vec![
            param.clone(),
            Inst::Imm(1),
            Inst::AtomicRmw {
                op: AtomicRmwOp::Add,
                addr: 0,
                value: 1,
                width: 8,
                order,
            },
        ],
        alloc::vec![
            param.clone(),
            Inst::Imm(1),
            Inst::AtomicCas {
                addr: 0,
                expected: 1,
                desired: 1,
                width: 8,
                order,
            },
        ],
    ];
    for insts in bodies {
        let ret = insts.len() as ValueId - 1;
        let f = FunctionSsa {
            n_params: 1,
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..insts.len() as u32,
                terminator: Terminator::Return(Some(ret)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        };
        assert!(is_inline_candidate(&f, 32, abi, None), "{:?}", f.insts);
    }
}

#[test]
fn volatile_access_rejects_inlining() {
    let abi = Target::LinuxX64.abi();
    let single = |insts: Vec<Inst>, ret: ValueId| FunctionSsa {
        n_params: 1,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..insts.len() as u32,
            terminator: Terminator::Return(Some(ret)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    };
    let in_range = single(
        alloc::vec![
            Inst::LoadLocal {
                disp: 0,
                off: 2,
                kind: LoadKind::I32,
                volatile: true,
            },
            Inst::Imm(1),
        ],
        1,
    );
    assert_eq!(
        materialized_param_cells(&in_range, &value_use_mask(&in_range)),
        BTreeSet::from([2])
    );
    assert!(is_inline_candidate(&in_range, 32, abi, None));
    for volatile in [false, true] {
        let read = single(
            alloc::vec![
                Inst::LoadLocal {
                    disp: 0,
                    off: 3,
                    kind: LoadKind::I32,
                    volatile,
                },
                Inst::Imm(1),
            ],
            1,
        );
        let write = single(
            alloc::vec![
                Inst::Imm(3),
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I32,
                    volatile,
                    nsw: false,
                },
                Inst::Imm(4),
            ],
            2,
        );
        for f in [&read, &write] {
            assert_eq!(
                is_inline_candidate(f, 32, abi, None),
                !volatile,
                "volatile={volatile} candidacy must be {}",
                !volatile
            );
        }
    }
}

/// A single-block helper whose inline asm writes an output through an
/// own local (`get_current` / `__rdmsr` shape) is a candidate on the
/// reloc path -- the output address is a negative-slot `LocalAddr` the
/// multi-block splice relocates -- and `needs_reloc_splice` routes it
/// off the flat path. An input-only single-block asm (`__wrmsr` shape)
/// is likewise admitted. The same output addressing a parameter cell
/// relocates when the walker's prologue spill precedes it (the spill
/// initializes the fresh caller slot); without the spill and without
/// a declared parameter to materialize from, the candidate is
/// rejected.
#[test]
fn output_asm_to_own_local_inlines() {
    use crate::badc_codegen::ir::{AsmBlock, AsmConstraint, AsmOperand, AsmSeg};
    let abi = Target::LinuxX64.abi();
    let reg_output = || AsmBlock {
        template: b"mov %0, 1".to_vec(),
        operands: alloc::vec![AsmOperand {
            constraint: AsmConstraint::Reg,
            is_output: true,
            is_rw: false,
            width: 8,
            seg: AsmSeg::None,
            static_arg: false,
            value: false,
            volatile_object: false,
            early_clobber: false,
            regs: 0,
        }],
        clobber_regs: 0,
        clobber_fp_regs: 0,
        late_clobbers: (0, 0),
        clobber_memory: false,
        basic: false,
        volatile: true,
    };
    // Spill (params only): v0 ParamRef, v1 StoreLocal; then v2
    // LocalAddr(slot); v3 asm writes the output through v2; v4 reads
    // the slot; Return(v4).
    let out_via_local = |slot: i64, spill: bool| {
        let mut insts = alloc::vec::Vec::new();
        if spill {
            insts.push(Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            });
            insts.push(Inst::StoreLocal {
                disp: 0,
                off: slot,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            });
        }
        let addr = insts.len() as u32;
        insts.push(Inst::LocalAddr(slot));
        insts.push(Inst::InlineAsm {
            asm: alloc::boxed::Box::new(reg_output()),
            args: alloc::vec![addr],
        });
        insts.push(Inst::LoadLocal {
            disp: 0,
            off: slot,
            kind: LoadKind::I64,
            volatile: false,
        });
        let n = insts.len() as u32;
        FunctionSsa {
            locals: if slot < 0 { -slot } else { 0 },
            n_params: usize::from(spill),
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
            f32_values: alloc::vec![false; n as usize].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(n - 1)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    };
    let own = out_via_local(-1, false);
    assert!(is_inline_candidate(&own, 32, abi, None));
    assert!(needs_reloc_splice(&own, &value_use_mask(&own)));
    let param = out_via_local(2, true);
    assert!(is_inline_candidate(&param, 32, abi, None));
    assert!(needs_reloc_splice(&param, &value_use_mask(&param)));
    // Without the spill and without a matching argument (n_params is
    // 0 here), the cell can be neither relocated nor materialized.
    let unspilled = out_via_local(2, false);
    let mut reason = alloc::string::String::new();
    assert!(!is_inline_candidate(&unspilled, 32, abi, Some(&mut reason)));
    assert_eq!(reason, "LocalAddr of non-relocated parameter cell 2");

    // Input-only single-block asm: admitted, routed to the reloc splice.
    let input_only = FunctionSsa {
        n_params: 1,
        insts: alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::InlineAsm {
                asm: alloc::boxed::Box::new(AsmBlock {
                    template: b"nop".to_vec(),
                    operands: alloc::vec![AsmOperand {
                        constraint: AsmConstraint::Reg,
                        is_output: false,
                        is_rw: false,
                        width: 8,
                        seg: AsmSeg::None,
                        static_arg: false,
                        value: false,
                        volatile_object: false,
                        early_clobber: false,
                        regs: 0,
                    }],
                    clobber_regs: 0,
                    clobber_fp_regs: 0,
                    late_clobbers: (0, 0),
                    clobber_memory: true,
                    basic: false,
                    volatile: true,
                }),
                args: alloc::vec![0],
            },
            Inst::Imm(0),
        ]
        .into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 3],
        f32_values: alloc::vec![false; 3].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }]
        .into(),
        ..Default::default()
    };
    assert!(is_inline_candidate(&input_only, 32, abi, None));
    assert!(needs_reloc_splice(
        &input_only,
        &value_use_mask(&input_only)
    ));
}

/// Both segment-access variants are inline candidates, and the operand
/// walk routes them: an unrouted address operand would keep the callee's
/// `ValueId` and land the access at an unrelated offset from the segment
/// base. A segment base is per-CPU state rather than frame state, so the
/// splice has nothing frame-bound to relocate.
#[test]
fn segment_access_operands_are_routed() {
    use crate::badc_codegen::ir::AsmSeg;
    let abi = Target::LinuxX64.abi();
    // v0/v1 params, v2 = v0 + v1, v3 = load through %gs:v2.
    let read = FunctionSsa {
        n_params: 2,
        insts: alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
            Inst::SegLoad {
                addr: 2,
                kind: LoadKind::I64,
                volatile: false,
                seg: AsmSeg::Gs,
                pc_rel: false,
            },
        ]
        .into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 4],
        f32_values: alloc::vec![false; 4].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..4,
            terminator: Terminator::Return(Some(3)),
        }]
        .into(),
        ..Default::default()
    };
    let mut reason = alloc::string::String::new();
    assert!(
        is_inline_candidate(&read, 32, abi, Some(&mut reason)),
        "{reason}"
    );
    // The same with a store: v3 = v0 + v1, %fs:v3 = v2.
    let write = FunctionSsa {
        n_params: 3,
        insts: alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64,
            },
            Inst::ParamRef {
                idx: 2,
                kind: LoadKind::I64,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
            Inst::SegStore {
                addr: 3,
                value: 2,
                kind: StoreKind::I64,
                volatile: false,
                seg: AsmSeg::Fs,
                pc_rel: false,
            },
        ]
        .into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 5],
        f32_values: alloc::vec![false; 5].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..5,
            terminator: Terminator::Return(Some(4)),
        }]
        .into(),
        ..Default::default()
    };
    reason.clear();
    assert!(
        is_inline_candidate(&write, 32, abi, Some(&mut reason)),
        "{reason}"
    );
    // Operand routing, the half an allow-list entry cannot supply.
    let remap = alloc::vec![7, 8, 9, 10, 11];
    let mut load = read.insts[3].clone();
    remap_inst_operands(&mut load, &remap);
    assert!(matches!(load, Inst::SegLoad { addr: 9, .. }));
    let mut store = write.insts[4].clone();
    remap_inst_operands(&mut store, &remap);
    assert!(matches!(
        store,
        Inst::SegStore {
            addr: 10,
            value: 9,
            ..
        }
    ));
}

/// A naked function is never inlined: its body is raw asm carrying its
/// own calling convention, so splicing it into a caller would transfer
/// control through the inlined return and corrupt the frame -- the
/// coroutine context-switch hang.
#[test]
fn naked_function_is_never_inlined() {
    use crate::badc_codegen::ir::AsmBlock;
    let asm = AsmBlock {
        template: b"ret".to_vec(),
        operands: alloc::vec![],
        clobber_regs: 0,
        clobber_fp_regs: 0,
        late_clobbers: (0, 0),
        clobber_memory: false,
        basic: false,
        volatile: true,
    };
    let f = FunctionSsa {
        is_naked: true,
        on_frames: Default::default(),
        insts: alloc::vec![
            Inst::InlineAsm {
                asm: alloc::boxed::Box::new(asm),
                args: alloc::vec![],
            },
            Inst::Imm(0),
        ]
        .into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 2],
        f32_values: alloc::vec![false; 2].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..2,
            terminator: Terminator::Return(Some(1)),
        }]
        .into(),
        ..Default::default()
    };
    let mut reason = alloc::string::String::new();
    assert!(!is_inline_candidate(
        &f,
        32,
        Target::LinuxX64.abi(),
        Some(&mut reason)
    ));
    assert_eq!(reason, "naked function");
}

/// A callee that never returns stays out of line: one declared
/// `_Noreturn`, whatever its body's shape, and one whose body has no
/// `Return` block. A mandatory request overrides both.
#[test]
fn a_callee_that_never_returns_is_not_inlined_unless_mandatory() {
    let abi = Target::LinuxX64.abi();
    let leaf = |terminator: Terminator, is_noreturn: bool, is_always_inline: bool| FunctionSsa {
        is_noreturn,
        is_always_inline,
        ret_type_tag: Some(crate::badc_codegen::types::void_ty()),
        insts: alloc::vec![Inst::Imm(0)].into(),
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default()],
        f32_values: alloc::vec![false].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..1,
            terminator,
        }]
        .into(),
        ..Default::default()
    };
    let mut reason = alloc::string::String::new();
    let candidate = |f: &FunctionSsa, reason: &mut alloc::string::String| {
        is_inline_candidate(f, 32, abi, Some(reason))
    };
    let returns = Terminator::Return(None);
    assert!(
        candidate(&leaf(returns, false, false), &mut reason),
        "{reason}"
    );
    assert!(!candidate(&leaf(returns, true, false), &mut reason));
    assert_eq!(reason, "never returns");
    assert!(
        candidate(&leaf(returns, true, true), &mut reason),
        "{reason}"
    );
    let sealed = Terminator::Unreachable;
    assert!(!candidate(&leaf(sealed, false, false), &mut reason));
    assert_eq!(reason, "never returns");
    assert!(
        candidate(&leaf(sealed, false, true), &mut reason),
        "{reason}"
    );
}

/// `unhonoured_inline` flags a called-but-uninlinable always_inline
/// callee with its reason and omits an uncalled one.
#[test]
fn unhonoured_flags_only_called_callees() {
    let abi = Target::LinuxX64.abi();
    let caller = FunctionSsa {
        ent_pc: 1,
        name: "use".into(),
        insts: vec![Inst::Call {
            target_pc: 5,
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
        }]
        .into(),
        ..Default::default()
    };
    let va_body = || {
        (
            vec![Inst::Intrinsic {
                kind: crate::badc_codegen::op::Intrinsic::VaStart as i64,
                args: Vec::new(),
            }],
            vec![Block {
                start_pc: 5,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(None),
            }],
        )
    };
    let (insts, blocks) = va_body();
    let callee = FunctionSsa {
        ent_pc: 5,
        name: "va".into(),
        is_variadic: true,
        is_always_inline: true,
        insts: insts.into(),
        blocks: blocks.into(),
        ..Default::default()
    };
    let (insts, blocks) = va_body();
    let uncalled = FunctionSsa {
        ent_pc: 9,
        name: "va_unused".into(),
        is_variadic: true,
        is_always_inline: true,
        insts: insts.into(),
        blocks: blocks.into(),
        ..Default::default()
    };
    let funcs = [caller, callee, uncalled];
    let hits = unhonoured_inline(&funcs, 32, abi, Request::Mandatory);
    assert_eq!(hits.len(), 1);
    let (idx, reason) = &hits[0];
    assert_eq!(funcs[*idx].name, "va");
    assert_eq!(reason, "variadic body reads its argument tail");
}

/// A variadic callee that runs none of the `va_start` family reads
/// only its named parameters, so it is a candidate and the mandatory
/// report has nothing to say about it.
#[test]
fn a_variadic_body_without_va_start_is_a_candidate() {
    let abi = Target::LinuxX64.abi();
    let empty = FunctionSsa {
        ent_pc: 5,
        name: "validate".into(),
        is_variadic: true,
        is_always_inline: true,
        n_params: 1,
        blocks: vec![Block {
            start_pc: 5,
            term_src: Default::default(),
            inst_range: 0..0,
            terminator: Terminator::Return(None),
        }]
        .into(),
        ..Default::default()
    };
    let mut reason = alloc::string::String::new();
    assert!(
        is_inline_candidate(&empty, 32, abi, Some(&mut reason)),
        "{reason}"
    );
}

/// The decline names the intrinsic rather than its opcode, and an
/// unrecognized opcode reads as that rather than as frame-bound.
#[test]
fn unhonoured_names_the_intrinsic() {
    let abi = Target::LinuxX64.abi();
    let call = |target_pc| Inst::Call {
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
    };
    let reason_for_opt = |kind: i64| {
        let caller = FunctionSsa {
            ent_pc: 1,
            name: "use".into(),
            insts: vec![call(5)].into(),
            ..Default::default()
        };
        let callee = FunctionSsa {
            ent_pc: 5,
            name: "sp".into(),
            is_always_inline: true,
            insts: vec![Inst::Intrinsic {
                kind,
                args: Vec::new(),
            }]
            .into(),
            blocks: vec![crate::badc_codegen::ir::Block {
                start_pc: 5,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: crate::badc_codegen::ir::Terminator::Return(Some(0)),
            }]
            .into(),
            ..Default::default()
        };
        let funcs = [caller, callee];
        let (_, reason) = unhonoured_inline(&funcs, 32, abi, Request::Mandatory)
            .into_iter()
            .next()
            .expect("a called always_inline callee is always reported");
        // A shape the filter admits leaves the caller-side text; the
        // rejections this checks are the filter's own.
        (reason != "the call in `use` was not spliced").then_some(reason)
    };
    let reason_for = |kind: i64| reason_for_opt(kind).expect("declined");
    assert_eq!(
        reason_for(crate::badc_codegen::op::Intrinsic::Alloca as i64),
        "frame-bound intrinsic Alloca"
    );
    // A stack-pointer read is the caller's after the splice, which is
    // its inlined meaning, so it keeps nothing out of line.
    assert!(reason_for_opt(crate::badc_codegen::op::Intrinsic::StackPointer as i64).is_none());
    assert_eq!(
        reason_for(1_000_000),
        "unrecognized intrinsic opcode 1000000"
    );
}
/// A parameter past the ABI's argument registers has no prologue
/// spill, so its cell read is resolved to the call-site argument
/// rather than relocated. The read's own width conversion carries
/// over: signed narrow sign-extends, unsigned narrow masks. A write
/// to the cell, or its address being taken, materializes the cell
/// instead; a cell past the declared parameters or with an FP-kind
/// access keeps the rejection.
#[test]
fn stack_passed_parameter_cell_is_read_from_the_argument() {
    let abi = Target::LinuxX64.abi();
    // Two declared parameters; the second reads its cell (slot 3).
    let cell_read = |kind: LoadKind, extra: Option<Inst>| {
        let mut insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::StoreLocal {
                disp: 0,
                off: 2,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::LoadLocal {
                disp: 0,
                off: 3,
                kind,
                volatile: false,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 2,
            },
        ];
        if let Some(e) = extra {
            insts.push(e);
        }
        let n = insts.len() as u32;
        FunctionSsa {
            n_params: 2,
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
            f32_values: alloc::vec![false; n as usize].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(3)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    };
    for kind in [
        LoadKind::I64,
        LoadKind::I32,
        LoadKind::I16,
        LoadKind::I8,
        LoadKind::U32,
        LoadKind::U16,
        LoadKind::U8,
    ] {
        let f = cell_read(kind, None);
        let mut reason = alloc::string::String::new();
        assert!(
            is_inline_candidate(&f, 32, abi, Some(&mut reason)),
            "{kind:?}: {reason}"
        );
        assert_eq!(
            forwarded_param_cells(&f, &value_use_mask(&f)),
            BTreeSet::from([3])
        );
    }
    // The conversion the splice emits for each kind.
    let emit = |kind: LoadKind| {
        let (mut i, mut s, mut f) = (
            alloc::vec::Vec::new(),
            alloc::vec::Vec::new(),
            alloc::vec::Vec::new(),
        );
        let v = splice_param_ref(
            kind,
            5,
            crate::badc_codegen::ir::InstSrc::default(),
            &mut i,
            &mut s,
            &mut f,
        );
        assert_eq!(i.len(), param_read_insts(kind) as usize);
        (v, i)
    };
    let (v, insts) = emit(LoadKind::I64);
    assert_eq!((v, insts.len()), (5, 0));
    let (v, insts) = emit(LoadKind::I32);
    assert_eq!(v, 0);
    assert!(matches!(
        insts[0],
        Inst::Extend {
            value: 5,
            kind: LoadKind::I32,
            ..
        }
    ));
    let (v, insts) = emit(LoadKind::U16);
    assert_eq!(v, 0);
    assert!(matches!(
        insts[0],
        Inst::BinopI {
            op: BinOp::And,
            lhs: 5,
            rhs_imm: 0xffff
        }
    ));
    // A cell the body writes, or whose address it takes, cannot
    // forward; it is materialized -- relocated into a fresh caller
    // slot the splice initializes from the argument -- and the callee
    // routes to the relocating splice.
    let written = cell_read(
        LoadKind::I64,
        Some(Inst::StoreLocal {
            disp: 0,
            off: 3,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        }),
    );
    let used = value_use_mask(&written);
    assert!(forwarded_param_cells(&written, &used).is_empty());
    assert_eq!(
        materialized_param_cells(&written, &used),
        BTreeSet::from([3])
    );
    assert!(needs_reloc_splice(&written, &used));
    let mut reason = alloc::string::String::new();
    assert!(
        is_inline_candidate(&written, 32, abi, Some(&mut reason)),
        "{reason}"
    );
    let addressed = cell_read(LoadKind::I64, Some(Inst::LocalAddr(3)));
    let used = value_use_mask(&addressed);
    assert!(forwarded_param_cells(&addressed, &used).is_empty());
    assert_eq!(
        materialized_param_cells(&addressed, &used),
        BTreeSet::from([3])
    );
    assert!(is_inline_candidate(&addressed, 32, abi, None));
    // A cell index past the declared parameters has no argument.
    let mut past = cell_read(LoadKind::I64, None);
    past.n_params = 1;
    assert!(forwarded_param_cells(&past, &value_use_mask(&past)).is_empty());
    assert!(!is_inline_candidate(&past, 32, abi, None));
    // An FP-kind access reads the walker's entry conversion, not the
    // raw cell: neither forwarded nor materialized.
    let fp = cell_read(
        LoadKind::F64,
        Some(Inst::StoreLocal {
            disp: 0,
            off: 3,
            value: 3,
            kind: StoreKind::F64,
            volatile: false,
            nsw: false,
        }),
    );
    let used = value_use_mask(&fp);
    assert!(forwarded_param_cells(&fp, &used).is_empty());
    assert!(materialized_param_cells(&fp, &used).is_empty());
    assert!(!is_inline_candidate(&fp, 32, abi, None));
}

/// A stack-passed parameter's cell the body assigns is materialized:
/// the splice relocates it into a fresh caller slot, synthesizes the
/// initializing store from the call-site argument in the prefix, and
/// the call-free callee's sites share one pooled region.
#[test]
fn assigned_stack_passed_parameter_cell_is_materialized() {
    let abi = Target::LinuxX64.abi();
    // v0 read cell 2, v1 = v0 + 1, v2 write it back, v3 re-read;
    // Return(v3).
    let insts = alloc::vec![
        Inst::LoadLocal {
            disp: 0,
            off: 2,
            kind: LoadKind::I64,
            volatile: false,
        },
        Inst::BinopI {
            op: BinOp::Add,
            lhs: 0,
            rhs_imm: 1,
        },
        Inst::StoreLocal {
            disp: 0,
            off: 2,
            value: 1,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        },
        Inst::LoadLocal {
            disp: 0,
            off: 2,
            kind: LoadKind::I64,
            volatile: false,
        },
    ];
    let callee = FunctionSsa {
        ent_pc: 100,
        n_params: 1,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 4],
        f32_values: alloc::vec![false; 4].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..4,
            terminator: Terminator::Return(Some(3)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    };
    let used = value_use_mask(&callee);
    assert_eq!(
        materialized_param_cells(&callee, &used),
        BTreeSet::from([2])
    );
    assert!(needs_reloc_splice(&callee, &used));
    assert!(is_inline_candidate(&callee, 32, abi, None));
    let call = |arg: ValueId| Inst::Call {
        target_pc: 100,
        call: CallOperands {
            args: alloc::vec![arg],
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
    };
    let caller_insts = alloc::vec![
        Inst::Imm(41),
        call(0),
        Inst::Imm(7),
        call(2),
        Inst::Binop {
            op: BinOp::Add,
            lhs: 1,
            rhs: 3,
        },
    ];
    let caller = FunctionSsa {
        ent_pc: 1,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 5],
        f32_values: alloc::vec![false; 5].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..5,
            terminator: Terminator::Return(Some(4)),
        }]
        .into(),
        insts: caller_insts.into(),
        ..Default::default()
    };
    let mut funcs = alloc::vec![caller, callee];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    let caller = &funcs[0];
    assert!(
        caller.insts.iter().all(|i| !matches!(i, Inst::Call { .. })),
        "both sites must inline"
    );
    assert_eq!(caller.locals, 1, "two sites share one 1-slot region");
    // Each site carries the synthesized init (an I64 store of the
    // argument Imm into the relocated slot) plus the body's store.
    let stores: Vec<i64> = caller
        .insts
        .iter()
        .filter_map(|i| match i {
            Inst::StoreLocal {
                off,
                value,
                kind: StoreKind::I64,
                volatile: false, ..
            } => {
                if matches!(caller.insts.get(*value as usize), Some(Inst::Imm(k)) if *k == 41 || *k == 7)
                {
                    Some(*off)
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect();
    assert_eq!(stores, alloc::vec![-1, -1], "one init store per site");
    assert!(
        caller
            .insts
            .iter()
            .all(|i| !matches!(i, Inst::LoadLocal { off, .. } if *off >= 0)),
        "every cell read must address the relocated slot"
    );
}

/// One-instruction leaf returning a constant: the smallest shape the
/// candidate filter admits.
fn leaf_callee(ent_pc: usize) -> FunctionSsa {
    let insts = alloc::vec![Inst::Imm(ent_pc as i64)];
    FunctionSsa {
        ent_pc,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 1],
        f32_values: alloc::vec![false; 1].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..1,
            terminator: Terminator::Return(Some(0)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// Driver calling every entry pc in `targets` once.
fn driver(ent_pc: usize, targets: &[usize]) -> FunctionSsa {
    let insts: Vec<Inst> = targets.iter().map(|&t| call_to(t)).collect();
    let n = insts.len() as u32;
    FunctionSsa {
        ent_pc,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n,
            terminator: Terminator::Return(None),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// The pass copied the candidate map once per caller, so a module of
/// N helpers materialized N^2 candidate entries. The count is the
/// thread's candidate entries, which every candidate set the pass
/// builds feeds, so the bound holds whatever the machine is doing.
/// Quadrupling the helper count must not quadruple the entries --
/// 16x is what a per-caller copy would spend.
#[test]
fn candidate_bookkeeping_is_not_quadratic_in_the_module() {
    let entries = |n: usize| -> u64 {
        let mut funcs: Vec<FunctionSsa> = (0..n).map(|i| leaf_callee(i + 1)).collect();
        funcs.push(driver(0, &(1..=n).collect::<Vec<_>>()));
        crate::badc_codegen::ssa::thread_state::count(|w| w.inline_candidate_entries = 0);
        run(&mut funcs, 64, Target::LinuxX64.abi(), &BTreeMap::new());
        assert!(
            !funcs
                .last()
                .unwrap()
                .insts
                .iter()
                .any(|i| matches!(i, Inst::Call { .. })),
            "the driver's calls must all have been spliced",
        );
        crate::badc_codegen::ssa::thread_state::work().inline_candidate_entries
    };
    let (small, large) = (entries(500), entries(2000));
    assert!(small > 0, "no candidate bookkeeping to compare");
    assert!(
        large < small * 6,
        "4x the module materialized {large} candidate entries against \
         {small}, past the 6x headroom over linear",
    );
}

/// A callee whose over-aligned region needs exactly 16 splices; its
/// entries relocate into the caller's region behind the caller's own,
/// and repeated sites of the shared per-callee record add nothing.
#[test]
fn region_16_callee_merges_into_caller() {
    let abi = Target::LinuxX64.abi();
    let member = |slot, off| crate::badc_codegen::ir::RegionMember {
        slot,
        off,
        align: 16,
        size: 16,
    };
    let mut callee = asm_callee(100, 2);
    callee.over_aligned = alloc::vec![member(-1, 0)].into();
    callee.frame_align = 16;
    callee.realign_region_bytes = 16;
    let mut caller = multi_call_caller(1, 2, 100, 2);
    caller.over_aligned = alloc::vec![member(-2, 0)].into();
    caller.frame_align = 16;
    caller.realign_region_bytes = 16;
    let mut funcs = alloc::vec![caller, callee];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert!(
        funcs[0]
            .insts
            .iter()
            .all(|i| !matches!(i, Inst::Call { .. })),
        "a 16-aligned-region callee must inline"
    );
    assert_eq!(
        funcs[0].over_aligned,
        alloc::vec![member(-2, 0), member(-3, 16)],
        "callee entry must relocate behind the caller's region"
    );
    assert_eq!(funcs[0].frame_align, 16);
    assert_eq!(
        funcs[0].realign_region_bytes, 32,
        "two sites of one shared record must add the region once"
    );
}

/// A callee whose region alignment is above 16 splices; its entry lands
/// behind the caller's 16-byte region at the next 32-byte offset, and
/// the caller's region takes the 32-byte alignment its prologue
/// realigns sp to.
#[test]
fn region_above_16_callee_merges_at_its_alignment() {
    let abi = Target::LinuxX64.abi();
    let member = |slot, off, align| crate::badc_codegen::ir::RegionMember {
        slot,
        off,
        align,
        size: align,
    };
    let mut callee = asm_callee(100, 2);
    callee.over_aligned = alloc::vec![member(-1, 0, 32)].into();
    callee.frame_align = 32;
    callee.realign_region_bytes = 32;
    let mut caller = multi_call_caller(1, 2, 100, 1);
    caller.over_aligned = alloc::vec![member(-2, 0, 16)].into();
    caller.frame_align = 16;
    caller.realign_region_bytes = 16;
    let mut funcs = alloc::vec![caller, callee];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert!(
        funcs[0]
            .insts
            .iter()
            .all(|i| !matches!(i, Inst::Call { .. })),
        "an above-16 region callee must inline"
    );
    assert_eq!(
        funcs[0].over_aligned,
        alloc::vec![member(-2, 0, 16), member(-3, 32, 32)]
    );
    assert_eq!(funcs[0].frame_align, 32);
    assert_eq!(funcs[0].realign_region_bytes, 64);
}

/// Caller whose only call is indirect through an `ImmCode(k)`.
fn indirect_pair_caller(ent_pc: usize, k: usize, callee_variadic: bool) -> FunctionSsa {
    let insts = alloc::vec![
        Inst::ImmCode(k),
        Inst::CallIndirect {
            target: 0,
            call: CallOperands {
                args: alloc::vec![],
                fixed_args: 0,
                callee_variadic,
                fp_return: false,
                fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                callee_conv: crate::badc_codegen::target::CallConv::Target,
                arg_aggs: alloc::vec![].into(),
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
        Inst::Imm(0),
    ];
    FunctionSsa {
        ent_pc,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); 3],
        f32_values: alloc::vec![false; 3].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..3,
            terminator: Terminator::Return(Some(2)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// A result-slot write is recognized through any chain of constant
/// additions to the slot's address, as the shared decomposition follows.
#[test]
fn a_slot_address_is_recognized_through_constant_additions() {
    let add = |lhs, rhs_imm| Inst::BinopI {
        op: BinOp::Add,
        lhs,
        rhs_imm,
    };
    let func = FunctionSsa {
        insts: alloc::vec![
            Inst::LocalAddr(-3),
            add(0, 8),
            add(1, 4),
            Inst::Imm(16),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 3,
                rhs: 0,
            },
            Inst::LocalAddr(-4),
        ]
        .into(),
        ..Default::default()
    };
    let at = |addr| slot_base_offset(&func, addr, -3);
    assert_eq!([0, 1, 2, 4].map(at), [Some(0), Some(8), Some(12), Some(16)]);
    assert_eq!(at(5), None, "another slot");
    assert_eq!(slot_base_offset(&func, 2, -4), None);
}

/// The flat splice builds the caller's tape through `tape::Rebuild`: an
/// instruction it keeps takes its 32-bit marks to its new id, here two
/// ids on, past the two instructions the callee adds.
#[test]
fn a_kept_instruction_keeps_its_marks_across_a_splice() {
    let one = |insts: Vec<Inst>, ret: ValueId| {
        let n = insts.len();
        FunctionSsa {
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(Some(ret)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    };
    let lt = Inst::Binop {
        op: BinOp::Lt,
        lhs: 0,
        rhs: 1,
    };
    let mut caller = one(alloc::vec![call_to(600), Inst::Imm(5), lt], 2);
    caller.ent_pc = 1;
    caller.cmp32 = alloc::vec![false, false, true].into();
    caller.div32 = alloc::vec![false, true].into();
    let add = Inst::BinopI {
        op: BinOp::Add,
        lhs: 0,
        rhs_imm: 4,
    };
    let mut callee = one(alloc::vec![Inst::Imm(3), add], 1);
    callee.ent_pc = 600;
    let mut funcs = alloc::vec![caller, callee];
    run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
    let f = &funcs[0];
    assert_eq!(calls_to(f, 600), 0, "the callee is spliced");
    let at = |want: fn(&Inst) -> bool| f.insts.iter().position(want).expect("kept") as ValueId;
    let marked = |marks: &[bool]| -> Vec<ValueId> {
        (0..marks.len() as ValueId)
            .filter(|&v| marks[v as usize])
            .collect()
    };
    let is_lt = |i: &Inst| matches!(i, Inst::Binop { op: BinOp::Lt, .. });
    assert_eq!(marked(&f.cmp32), [at(is_lt)]);
    assert_eq!(marked(&f.div32), [at(|i| matches!(i, Inst::Imm(5)))]);
}

/// A one-block callee of `n` instructions: a `volatile` load and the
/// sums chained on it, the last returned, which no splice folds.
fn chain(ent_pc: usize, n: usize) -> FunctionSsa {
    let mut insts = alloc::vec![
        Inst::ImmData(0),
        Inst::Load {
            addr: 0,
            disp: 0,
            kind: crate::badc_codegen::ir::LoadKind::I64,
            volatile: true,
            align: 0,
            pc_rel: false,
        },
    ];
    for v in 2..n as u32 {
        insts.push(Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Add,
            lhs: v - 1,
            rhs: 1,
        });
    }
    FunctionSsa {
        ent_pc,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
        f32_values: alloc::vec![false; n].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n as u32,
            terminator: Terminator::Return(Some(n as u32 - 1)),
        }]
        .into(),
        insts: insts.into(),
        is_inline: true,
        ..Default::default()
    }
}

/// Without the exemption an `inline` callee's splices stop where the
/// caller's budget runs out, site by site; with it, every site splices.
#[test]
fn a_run_without_the_inline_exemption_stops_at_the_budget() {
    let abi = Target::LinuxX64.abi();
    for exempt in [true, false] {
        let mut funcs = alloc::vec![summing_caller(1, 600, 200), chain(600, 40)];
        let before = emitted_inst_count(&funcs[0]);
        super::run(
            &mut funcs,
            Limits {
                cap: 64,
                stack: StackGrowth::DEFAULT,
                repacked: false,
                marked_past_budget: exempt,
                split: None,
            },
            abi,
            &BTreeMap::new(),
            &BTreeMap::new(),
            None,
            &mut BTreeMap::new(),
            &mut Sink::default(),
        );
        let left = calls_to(&funcs[0], 600);
        if exempt {
            assert_eq!(left, 0);
        } else {
            assert!(left > 0, "some sites stay calls");
            let grown = emitted_inst_count(&funcs[0]) - before;
            assert!(grown <= CALLER_INST_BUDGET, "grew {grown}");
        }
    }
}

/// The flat splice sizes the caller's tape for the caller and the
/// bodies it splices: the room left is the calls the bodies replace.
#[test]
fn a_flat_splice_builds_its_tape_without_growing_it() {
    let mut funcs = alloc::vec![summing_caller(1, 600, 200), chain(600, 40)];
    let before = funcs[0].insts.len();
    run(&mut funcs, 64, Target::LinuxX64.abi(), &BTreeMap::new());
    let f = &funcs[0];
    assert_eq!(calls_to(f, 600), 0, "every site is spliced");
    assert_eq!(f.insts.len(), before - 200 + 200 * 40);
    assert_eq!(f.insts.capacity(), f.insts.len() + 200);
}

fn leaf(ent_pc: usize) -> FunctionSsa {
    FunctionSsa {
        ent_pc,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default()],
        f32_values: alloc::vec![false].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..1,
            terminator: Terminator::Return(Some(0)),
        }]
        .into(),
        insts: alloc::vec![Inst::Imm(7)].into(),
        ..Default::default()
    }
}

fn devirt(
    funcs: &mut [FunctionSsa],
    sp: &[usize],
    regions: &BTreeMap<usize, CallerRegions>,
    syms: &BTreeMap<u32, usize>,
) -> bool {
    devirt_with(funcs, sp, regions, syms, &BTreeMap::new())
}

/// The pass entry points with no imported targets, the shape the
/// tests below build; the imported path has its own tests.
fn run(funcs: &mut Vec<FunctionSsa>, cap: u32, abi: Abi, code_syms: &BTreeMap<u32, usize>) {
    run_repacked(funcs, cap, abi, code_syms, false);
}

fn run_repacked(
    funcs: &mut Vec<FunctionSsa>,
    cap: u32,
    abi: Abi,
    code_syms: &BTreeMap<u32, usize>,
    repacked: bool,
) {
    let limits = Limits {
        cap,
        stack: StackGrowth::DEFAULT,
        repacked,
        marked_past_budget: true,
        split: None,
    };
    run_within(funcs, limits, abi, code_syms);
}

fn run_within(
    funcs: &mut Vec<FunctionSsa>,
    limits: Limits,
    abi: Abi,
    code_syms: &BTreeMap<u32, usize>,
) {
    super::run(
        funcs,
        limits,
        abi,
        code_syms,
        &BTreeMap::new(),
        Some(&BTreeSet::new()),
        &mut BTreeMap::new(),
        &mut Sink::default(),
    );
}

fn devirtualize(funcs: &mut [FunctionSsa], code_syms: &BTreeMap<u32, usize>) {
    super::devirtualize(funcs, code_syms, &BTreeMap::new());
}

fn import(sym: Option<u32>, is_variadic: bool) -> ExternFnTarget {
    ExternFnTarget {
        sym,
        is_variadic,
        conv: crate::badc_codegen::target::CallConv::Target,
    }
}

/// A call through the address of a function this unit imports
/// becomes the direct call on the import's placeholder ent_pc, so
/// the address is never materialized. A prototype that disagrees
/// with the import's, a reference naming another symbol, and an
/// address that names no import each hold it back.
#[test]
fn indirect_call_of_an_imported_address_becomes_direct() {
    let imports: BTreeMap<usize, ExternFnTarget> =
        [(200usize, import(Some(7), false))].into_iter().collect();
    let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false)];
    assert!(devirt_with(
        &mut funcs,
        &[],
        &BTreeMap::new(),
        &BTreeMap::new(),
        &imports
    ));
    assert!(matches!(
        funcs[0].insts[1],
        Inst::Call { target_pc: 200, .. }
    ));

    // The pointer says variadic, the import is not.
    let mut funcs = alloc::vec![indirect_pair_caller(1, 200, true)];
    assert!(!devirt_with(
        &mut funcs,
        &[],
        &BTreeMap::new(),
        &BTreeMap::new(),
        &imports
    ));

    // The reference names symbol 9, the import is symbol 7.
    let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false)];
    funcs[0].extern_imm_code_refs = alloc::vec![(0, 9)].into();
    assert!(!devirt_with(
        &mut funcs,
        &[],
        &BTreeMap::new(),
        &BTreeMap::new(),
        &imports
    ));

    // No import at that ent_pc.
    let mut funcs = alloc::vec![indirect_pair_caller(1, 300, false)];
    assert!(!devirt_with(
        &mut funcs,
        &[],
        &BTreeMap::new(),
        &BTreeMap::new(),
        &imports
    ));
}

fn devirt_with(
    funcs: &mut [FunctionSsa],
    sp: &[usize],
    regions: &BTreeMap<usize, CallerRegions>,
    syms: &BTreeMap<u32, usize>,
    extern_fns: &BTreeMap<usize, ExternFnTarget>,
) -> bool {
    let sp: BTreeSet<usize> = sp.iter().copied().collect();
    let pcs: Vec<usize> = funcs.iter().map(|f| f.ent_pc).collect();
    let regions = |i: usize| regions.get(&pcs[i]);
    !devirtualize_indirect_calls(funcs, &sp, regions, syms, extern_fns).is_empty()
}

/// The pair rewrites into the direct call; the guards each hold it
/// back: a variadic-ness mismatch, a stack-pointer-asm target, and a
/// cycle-closing edge.
#[test]
fn indirect_call_of_imm_code_becomes_direct() {
    let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), leaf(200)];
    assert!(devirt(&mut funcs, &[], &BTreeMap::new(), &BTreeMap::new()));
    assert!(matches!(
        funcs[0].insts[1],
        Inst::Call { target_pc: 200, .. }
    ));

    let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), {
        let mut f = leaf(200);
        f.is_variadic = true;
        f
    }];
    assert!(!devirt(&mut funcs, &[], &BTreeMap::new(), &BTreeMap::new()));

    let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), leaf(200)];
    assert!(!devirt(
        &mut funcs,
        &[200],
        &BTreeMap::new(),
        &BTreeMap::new()
    ));

    // 200 calls 1 directly: the edge 1 -> 200 would close a cycle.
    let mut funcs = alloc::vec![
        indirect_pair_caller(1, 200, false),
        calling_callee(200, 0, 1),
    ];
    assert!(!devirt(&mut funcs, &[], &BTreeMap::new(), &BTreeMap::new()));
}

/// An `extern_imm_code_refs` entry admits the rewrite only when the
/// symbol resolves to the payload ent_pc: a defined function at
/// ent_pc 0 and an unresolved reference carry the same entry shape.
#[test]
fn devirt_consults_the_symbol_for_a_ref_carrying_target() {
    let mut pair = indirect_pair_caller(1, 0, false);
    pair.extern_imm_code_refs = alloc::vec![(0, 7)].into();
    let mut funcs = alloc::vec![pair.clone(), leaf(0)];
    assert!(!devirt(&mut funcs, &[], &BTreeMap::new(), &BTreeMap::new()));

    let syms: BTreeMap<u32, usize> = [(7u32, 0usize)].into_iter().collect();
    let mut funcs = alloc::vec![pair, leaf(0)];
    assert!(devirt(&mut funcs, &[], &BTreeMap::new(), &syms));
    assert!(matches!(funcs[0].insts[1], Inst::Call { target_pc: 0, .. }));
}

/// A target reaching a callee with a shared region record in this
/// caller stays indirect: inlining it could re-splice that callee
/// inside its own recorded copy.
#[test]
fn devirt_skips_target_reaching_a_recorded_region() {
    let mut funcs = alloc::vec![
        indirect_pair_caller(1, 200, false),
        calling_callee(200, 0, 300),
        leaf(300),
    ];
    let mut regions: BTreeMap<usize, CallerRegions> = BTreeMap::new();
    regions
        .entry(1)
        .or_default()
        .per_callee
        .insert(300, Some((0, 4)));
    assert!(!devirt(&mut funcs, &[], &regions, &BTreeMap::new()));
    // The same record in another caller does not constrain this one.
    let mut other: BTreeMap<usize, CallerRegions> = BTreeMap::new();
    other
        .entry(9)
        .or_default()
        .per_callee
        .insert(300, Some((0, 4)));
    assert!(devirt(&mut funcs, &[], &other, &BTreeMap::new()));
}

/// `run` pairs, devirtualizes and then inlines the target: no call
/// of either form is left.
#[test]
fn run_inlines_the_devirtualized_call() {
    let abi = Target::LinuxX64.abi();
    let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), leaf(200)];
    run(&mut funcs, 32, abi, &BTreeMap::new());
    assert!(
        funcs[0]
            .insts
            .iter()
            .all(|i| !matches!(i, Inst::Call { .. } | Inst::CallIndirect { .. })),
        "the devirtualized call must inline"
    );
}

/// The standalone sweep derives the stack-pointer set itself: a
/// target holding stack-pointer asm stays indirect, a plain one
/// rewrites.
#[test]
fn standalone_devirtualize_guards_sp_targets() {
    let mut funcs = alloc::vec![
        indirect_pair_caller(1, 200, false),
        asm_callee_with_template(200, 0, b"mov sp, x0"),
    ];
    devirtualize(&mut funcs, &BTreeMap::new());
    assert!(matches!(funcs[0].insts[1], Inst::CallIndirect { .. }));

    let mut funcs = alloc::vec![indirect_pair_caller(1, 200, false), leaf(200)];
    devirtualize(&mut funcs, &BTreeMap::new());
    assert!(matches!(funcs[0].insts[1], Inst::Call { .. }));
}

/// The splice-time predicate behind the pool downgrade: an in-body
/// `ImmCode` target or an `ImmCode` argument feeding a `ParamRef`
/// target counts; anything else does not.
#[test]
fn splice_devirt_predicate_matches_the_sweep() {
    let body = indirect_pair_caller(5, 200, false);
    assert!(splice_may_gain_direct_call(&body, &[], &[]));

    let mut param_target = indirect_pair_caller(5, 200, false);
    param_target.insts[0] = Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64,
    };
    let caller_imm = [Inst::ImmCode(200)];
    let caller_plain = [Inst::Imm(3)];
    assert!(splice_may_gain_direct_call(
        &param_target,
        &[0],
        &caller_imm
    ));
    assert!(!splice_may_gain_direct_call(
        &param_target,
        &[0],
        &caller_plain
    ));
}

/// `agg_parts` rewrites a by-value aggregate argument into the value of
/// its register-passed pieces. A splice fills the parameter's cell from
/// the argument's address, so it declines such a site rather than
/// copying from the value; an address-form argument binds as it is.
#[test]
fn a_splice_declines_an_aggregate_argument_in_pieces() {
    let callee = FunctionSsa {
        param_aggs: alloc::vec![Some(0)],
        param_local_slots: alloc::vec![-2],
        ..Default::default()
    };
    let pieces = alloc::vec![
        Inst::Imm(1),
        Inst::Imm(2),
        Inst::AggParts {
            desc: 0,
            parts: alloc::vec![0, 1],
            fp_mask: 0,
        },
    ];
    assert_eq!(
        splice_arg_addresses(&pieces, &[2], &[Some(0)], &callee),
        None
    );
    let address = alloc::vec![Inst::LocalAddr(-4)];
    let bound = splice_arg_addresses(&address, &[0], &[Some(0)], &callee);
    assert_eq!(bound, Some(alloc::vec![0]));
}

/// The body of 10 has a call that a panic can leave, one that none leaves, and a cleanup of its
/// own for a third, behind which the panic goes on. The caller has a cleanup for the call of 10.
#[test]
fn a_spliced_body_takes_over_the_cleanup_of_its_call() {
    use crate::badc_codegen::ir::{FpMask, OnPanic};
    use crate::badc_codegen::passes::invokes;
    use crate::badc_codegen::target::CallConv;
    let (caller, _) = invokes::tests::with_cleanup();
    let mut b = crate::badc_codegen::ssa::build::SsaBuilder::hand_built(10, 0, false);
    let cleanup = b.new_block();
    let call = |b: &mut crate::badc_codegen::ssa::build::SsaBuilder, callee, on_panic| {
        let v = b.call(
            callee,
            Vec::new(),
            0,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_on_panic(on_panic);
        v
    };
    call(&mut b, 30, OnPanic::Leaves);
    call(&mut b, 31, OnPanic::Never);
    let result = call(&mut b, 32, OnPanic::Leaves);
    b.clean_up(cleanup);
    b.return_(result);
    b.switch_to(cleanup);
    call(&mut b, 33, OnPanic::Never);
    call(&mut b, 34, OnPanic::GoesOn);
    b.unreachable();
    let mut funcs = alloc::vec![caller, b.finish()];
    let abi = Target::LinuxX64.abi();
    run(&mut funcs, 32, abi, &BTreeMap::new());
    let caller = &funcs[0];
    crate::badc_codegen::ssa::verify::check(caller).unwrap();

    let called = |v: ValueId| match &caller.insts[v as usize] {
        Inst::Call { target_pc, .. } => Some(*target_pc),
        _ => None,
    };
    // What a panic runs that leaves the call of `callee`, up to the end of the function.
    let after_panic_in = |callee: usize| -> Option<Vec<usize>> {
        let ends = |b: &&Block| invokes::last_call(caller, b).and_then(called) == Some(callee);
        let block = caller.blocks.iter().find(ends)?;
        let Terminator::Invoke { cleanup, .. } = block.terminator else {
            return None;
        };
        let (mut at, mut calls) = (cleanup, Vec::new());
        loop {
            let block = &caller.blocks[at as usize];
            calls.extend(block.inst_range.clone().filter_map(called));
            match block.terminator {
                Terminator::Jmp(next) => at = next,
                _ => return Some(calls),
            }
        }
    };
    assert_eq!(after_panic_in(30), Some(alloc::vec![20]));
    assert_eq!(after_panic_in(31), None);
    assert_eq!(after_panic_in(32), Some(alloc::vec![33, 20]));
}

/// What is left of an unused part of the result is behind the call, which has the cleanup.
#[test]
fn a_spliced_block_takes_over_the_cleanup_of_a_call_with_unused_parts() {
    use crate::badc_codegen::ir::{FpMask, OnPanic};
    use crate::badc_codegen::passes::invokes;
    use crate::badc_codegen::ssa::tape::{At, Insertion, insert};
    use crate::badc_codegen::target::CallConv;
    let (mut caller, result) = invokes::tests::with_cleanup();
    let unused = Insertion {
        at: At::After(result),
        inst: Inst::Undef,
        is_f32: false,
        copy_of: None,
    };
    insert(&mut caller, &[unused]);
    let mut b = crate::badc_codegen::ssa::build::SsaBuilder::hand_built(10, 0, false);
    let conv = CallConv::Target;
    let inner = b.call(30, Vec::new(), 0, false, FpMask::EMPTY, conv);
    b.set_on_panic(OnPanic::Leaves);
    b.return_(inner);
    let mut funcs = alloc::vec![caller, b.finish()];
    run(&mut funcs, 32, Target::LinuxX64.abi(), &BTreeMap::new());
    let caller = &funcs[0];
    crate::badc_codegen::ssa::verify::check(caller).unwrap();
    let mut last = caller
        .blocks
        .iter()
        .filter_map(|b| invokes::last_call(caller, b));
    let last = last.next().map(|v| &caller.insts[v as usize]);
    assert!(matches!(last, Some(Inst::Call { target_pc: 30, .. })));
}

/// The records of functions that call `calls`, of the components `comps`. All
/// but the first are internal.
fn records(calls: &[&[usize]], comps: &[usize]) -> Vec<Record> {
    let record = |((i, calls), &comp): ((usize, &&[usize]), &usize)| Record {
        origin: Origin {
            has_all_sites: i != 0,
            locals: 0,
            own: FrameUse::default(),
            insts: 1,
            comp,
        },
        state: CallerState::default(),
        known: Known {
            targets: Some(calls.to_vec()),
            ..Default::default()
        },
        offer: None,
    };
    calls.iter().enumerate().zip(comps).map(record).collect()
}

/// A caller reads the bodies of what it calls and of what these call. A change
/// of a function on a cycle is one for all on it, and an edge against the order
/// of the components tells nothing.
#[test]
fn a_body_is_new_to_the_callers_of_its_callers() {
    let calls: [&[usize]; 9] = [
        &[11],
        &[12, 13],
        &[13],
        &[],
        &[15],
        &[14],
        &[13, 17],
        &[13],
        &[10],
    ];
    let mut funcs: Vec<FunctionSsa> = (10..19).map(leaf).collect();
    let mut records = records(&calls, &[7, 6, 5, 4, 3, 3, 2, 1, 0]);
    for (record, (f, since)) in
        (records.iter_mut()).zip(funcs.iter_mut().zip([1, 1, 3, 2, 1, 4, 1, 1, 1]))
    {
        let (body, facts) = (f.body_key(), callee_facts(f, None));
        record.offer = Some(Offer { body, facts, since });
    }
    let indices = Indices::new(&funcs);
    let last = |admitted: [bool; 9]| {
        let candidates = Candidates {
            indices: &indices,
            admitted: &admitted,
        };
        candidates.last_changes(9, &records)
    };
    assert_eq!(last([true; 9])[..6], [3, 3, 3, 2, 4, 4]);
    assert_eq!(last([true; 9])[6..], [9, 9, 9]);
    // Nothing goes on in the calls of a function that is no candidate.
    let mut admitted = [true; 9];
    admitted[2] = false;
    assert_eq!(last(admitted)[..2], [2, 2]);
}

/// A function in a section of its own is not spliced into one outside of it.
/// The next round, which another function needs, has nothing new for that one.
#[test]
fn a_round_leaves_a_caller_alone_that_it_has_nothing_new_for() {
    let calls = |f: &FunctionSsa| f.insts.iter().any(|i| matches!(i, Inst::Call { .. }));
    let entries = |callers: usize| {
        let placed = FunctionSsa {
            section: Some("placed".into()),
            ..leaf_callee(1)
        };
        let mut funcs = alloc::vec![placed, leaf_callee(2), driver(3, &[2])];
        funcs.extend((0..callers).map(|i| driver(4 + i, &[1])));
        crate::badc_codegen::ssa::thread_state::count(|w| w.inline_candidate_entries = 0);
        run(&mut funcs, 64, Target::LinuxX64.abi(), &BTreeMap::new());
        assert!(!calls(&funcs[2]) && funcs[3..].iter().all(calls));
        crate::badc_codegen::ssa::thread_state::work().inline_candidate_entries
    };
    assert_eq!((entries(0), entries(1)), (1, 2));
}

/// A round goes from the callers to what they call. A caller reads the bodies
/// of its callees, and of theirs. A callee that it leaves without a site goes
/// instead of being rewritten, and so does what only that one called. Callers
/// on a cycle come last and together.
#[test]
fn a_round_goes_from_the_callers_to_what_they_call() {
    let calls: [&[usize]; 6] = [&[11], &[12], &[13], &[], &[15], &[14, 13]];
    let mut funcs: Vec<FunctionSsa> = (10..16).map(leaf).collect();
    let mut records = records(&calls, &[0; 6]);
    let indices = Indices::new(&funcs);
    let waits = calls.iter().map(|calls| !calls.is_empty()).collect();
    let sites = alloc::vec![0, 1, 1, 2, 1, 1];
    let candidates = Candidates {
        indices: &indices,
        admitted: &[true; 6],
    };
    let mut schedule = Schedule::new(&records, waits, sites, candidates);
    assert_eq!(schedule.next(), [0]);
    assert_eq!(
        candidates.read_by(&[0], &records),
        BTreeSet::from([1, 2, 3])
    );
    // 10 takes the bodies of 11 and 12, and is left with the call of 13.
    schedule.done(0, &[11]);
    assert_eq!(schedule.replace(&[11], &[13]), [1]);
    schedule.drop_unused(alloc::vec![1], &mut funcs, &mut records);
    let left: Vec<usize> = (0..6).filter(|&i| !funcs[i].insts.is_empty()).collect();
    assert_eq!(left, [0, 3, 4, 5]);
    assert_eq!(schedule.sites[3], 2);
    assert_eq!(schedule.next(), [4, 5]);
    assert!(schedule.next().is_empty());
}

/// A function that nothing reaches any longer is dropped, and its calls with
/// it. One stays whose address is taken, that another unit can call, or that a
/// function that stays calls.
#[test]
fn a_function_without_callers_is_dropped() {
    let internal = |f: FunctionSsa| FunctionSsa {
        is_internal: true,
        ..f
    };
    let unit = || {
        alloc::vec![
            multi_call_caller(1, 0, 600, 1),
            internal(multi_call_caller(2, 0, 600, 1)),
            internal(multi_call_caller(600, 0, 700, 2)),
            internal(leaf(700)),
            leaf(800),
        ]
    };
    for (escaping, left) in [
        (Some(BTreeSet::new()), alloc::vec![1, 800]),
        (Some(BTreeSet::from([2])), alloc::vec![1, 2, 800]),
        (Some(BTreeSet::from([700])), alloc::vec![1, 700, 800]),
        (None, alloc::vec![1, 2, 600, 700, 800]),
    ] {
        let mut funcs = unit();
        super::run(
            &mut funcs,
            Limits {
                cap: 32,
                stack: StackGrowth::DEFAULT,
                repacked: false,
                marked_past_budget: true,
                split: None,
            },
            Target::LinuxX64.abi(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            escaping.as_ref(),
            &mut BTreeMap::new(),
            &mut Sink::default(),
        );
        let pcs: Vec<usize> = funcs.iter().map(|f| f.ent_pc).collect();
        assert_eq!(pcs, left, "{escaping:?}");
    }
}

/// `n` loads at constant offsets from a pointer, summed; past the test of a
/// second parameter, a call and `end`.
fn guarded_sum(n: u32, end: Terminator) -> FunctionSsa {
    let param = |idx| Inst::ParamRef {
        idx,
        kind: LoadKind::I64,
    };
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    let mut insts = alloc::vec![param(0), param(1)];
    for i in 0..n {
        let at = insts.len() as ValueId;
        insts.extend([
            Inst::Imm(i64::from(8 * i + 8)),
            add(0, at),
            Inst::Load {
                addr: at + 1,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            add(at + 2, if i == 0 { 0 } else { at - 1 }),
        ]);
    }
    let sum = insts.len() as u32;
    insts.push(call_to(900));
    let block = |inst_range, terminator| Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range,
        terminator,
    };
    let test = Terminator::Bz {
        cond: 1,
        target: 2,
        fall_through: 1,
    };
    FunctionSsa {
        ent_pc: 5,
        n_params: 2,
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: alloc::vec![
            block(0..sum, test),
            block(sum..sum, Terminator::Return(Some(sum - 1))),
            block(sum..sum + 1, end),
        ]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// The offsets fold into the loads. A body whose one call ends its path is
/// measured without them; one whose call comes back, as it stands.
#[test]
fn a_call_that_ends_its_path_leaves_a_leaf() {
    let failing = guarded_sum(20, Terminator::Unreachable);
    let returning = guarded_sum(20, Terminator::Jmp(1));
    let raw = emitted_inst_count(&failing);
    assert_eq!(raw, 2 + 4 * 20 + 1 + 3);
    assert_eq!(emitted_after_cleanup(&failing, raw, 64), raw - 2 * 20);
    assert_eq!(emitted_after_cleanup(&returning, raw, 64), raw);
}

/// `n` parameters stored to an object of `n` cells and read back into a sum.
/// Before it is read, `leaves` may take its address, value 0, away.
fn sum_through_object(n: u32, leaves: Option<Inst>) -> FunctionSsa {
    let slot = -i64::from(n) - 2;
    let mut insts = alloc::vec![Inst::LocalAddr(slot)];
    for idx in 0..n {
        let value = insts.len() as ValueId;
        insts.extend([
            Inst::ParamRef {
                idx,
                kind: LoadKind::I64,
            },
            Inst::Store {
                addr: 0,
                disp: 8 * idx as i32,
                value,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ]);
    }
    insts.extend(leaves);
    let mut sum = NO_VALUE;
    for idx in 0..n {
        let at = insts.len() as ValueId;
        insts.push(Inst::Load {
            addr: 0,
            disp: 8 * idx as i32,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        });
        if sum == NO_VALUE {
            sum = at;
            continue;
        }
        insts.push(Inst::Binop {
            op: BinOp::Add,
            lhs: sum,
            rhs: at,
        });
        sum = at + 1;
    }
    let len = insts.len() as u32;
    FunctionSsa {
        ent_pc: 5,
        n_params: n as usize,
        locals: i64::from(n) + 2,
        synthetic_base: 0,
        multi_cell_slots: alloc::vec![(slot, i64::from(n))],
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
        f32_values: alloc::vec![false; insts.len()].into(),
        blocks: alloc::vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..len,
            terminator: Terminator::Return(Some(sum)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

/// The [`settled_form`] of `f` as the judgement of a callee asks for it.
fn form_of(f: &FunctionSsa, cap: u32, split: super::super::sroa::Budget) -> Option<FunctionSsa> {
    let likely = likely(f, &live_inst_mask(f));
    settled_form(f, emitted_inst_count(f), cap, split, Some(likely))
}

/// Where nothing folds, the estimate of a body is what its form counts. An object
/// stays whose address leaves the body, that a volatile access reads, or that has
/// more fields than the split takes.
#[test]
fn a_body_is_weighed_as_if_its_objects_were_split_and_its_blocks_merged() {
    let split = super::super::sroa::Budget {
        usable: 12,
        fields: 12,
        caller: 8,
        unaligned: true,
    };
    let estimate = |f: &FunctionSsa| {
        let Likely {
            insts,
            cells,
            splits,
        } = likely(f, &live_inst_mask(f));
        (insts, cells, splits)
    };
    let body = sum_through_object(4, None);
    let settled = form_of(&body, 16, split).expect("holds an object");
    assert_eq!(estimate(&body), (emitted_inst_count(&settled), 0, true));

    let store = |value| Inst::Store {
        addr: 1,
        disp: 0,
        value,
        kind: StoreKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let mut passed = call_to(900);
    if let Inst::Call { call, .. } = &mut passed {
        call.args = alloc::vec![0];
    }
    let mut read = body.clone();
    let last = read
        .insts
        .iter()
        .rposition(|i| matches!(i, Inst::Load { .. }));
    if let Inst::Load { volatile, .. } = &mut read.insts[last.expect("loads")] {
        *volatile = true;
    }
    for f in [
        sum_through_object(4, Some(store(0))),
        sum_through_object(4, Some(passed)),
        read,
    ] {
        assert_eq!(estimate(&f), (emitted_inst_count(&f), 4, false));
    }
    let most = super::super::sroa::MAX_FIELDS as u32;
    assert!(estimate(&sum_through_object(most, None)).2);
    assert!(!estimate(&sum_through_object(most + 1, None)).2);
}

#[test]
fn a_loop_is_told_by_the_paths_and_not_by_the_order_of_the_blocks() {
    let body = |ends: &[Terminator]| {
        let block = |&terminator: &Terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..0,
            terminator,
        };
        FunctionSsa {
            blocks: ends.iter().map(block).collect::<Vec<_>>().into(),
            ..Default::default()
        }
    };
    let (jump, end) = (Terminator::Jmp, Terminator::Return(None));
    let either = |target, fall_through| Terminator::Bnz {
        cond: 0,
        target,
        fall_through,
    };
    assert!(!has_loop(&body(&[jump(3), end, jump(1), either(1, 2)])));
    assert!(has_loop(&body(&[jump(1), either(1, 2), end])));
    assert!(has_loop(&body(&[jump(2), either(2, 3), jump(1), end])));
    // Nothing leads to the cycle.
    assert!(!has_loop(&body(&[end, jump(2), jump(1)])));
}

/// The parts of an object that two calls fill are values. The cleanup stays with the second call
/// and reads what the first one gave, and what follows the calls runs only where they return.
#[test]
fn a_settled_body_keeps_the_cleanup_of_its_call() {
    use crate::badc_codegen::ir::{FpMask, LoadKind, OnPanic, StoreKind};
    use crate::badc_codegen::passes::invokes;
    use crate::badc_codegen::ssa::build::SsaBuilder;
    use crate::badc_codegen::target::CallConv;
    let call = |b: &mut SsaBuilder, callee, args: Vec<ValueId>, on_panic| {
        let fixed = args.len();
        let conv = CallConv::Target;
        let v = b.call(callee, args, fixed, false, FpMask::EMPTY, conv);
        b.set_on_panic(on_panic);
        v
    };
    let mut b = SsaBuilder::hand_built(10, 0, false);
    let pair = b.alloc_synthetic_struct(16, 8);
    let cleanup = b.new_block();
    let first = call(&mut b, 30, Vec::new(), OnPanic::Leaves);
    let at = b.local_addr(pair);
    b.store(at, first, StoreKind::I64);
    let second = call(&mut b, 31, Vec::new(), OnPanic::Leaves);
    b.clean_up(cleanup);
    let behind = b.binop_imm(BinOp::Add, at, 8);
    b.store(behind, second, StoreKind::I64);
    let parts = [at, behind].map(|at| b.load(at, LoadKind::I64));
    let sum = b.binop(BinOp::Add, parts[0], parts[1]);
    b.return_(sum);
    b.switch_to(cleanup);
    let made = b.load(at, LoadKind::I64);
    call(&mut b, 33, alloc::vec![made], OnPanic::Never);
    call(&mut b, 34, Vec::new(), OnPanic::GoesOn);
    b.unreachable();
    let split = super::super::sroa::Budget {
        usable: 12,
        fields: 12,
        caller: 8,
        unaligned: true,
    };
    let settled = form_of(&b.finish(), 16, split).expect("holds an object");
    crate::badc_codegen::ssa::verify::check(&settled).unwrap();
    assert!((settled.insts.iter()).all(|i| !matches!(i, Inst::Load { .. } | Inst::Store { .. })));
    let to = |callee: usize| {
        let is_it = |i: &Inst| matches!(i, Inst::Call { target_pc, .. } if *target_pc == callee);
        settled.insts.iter().position(is_it).map(|v| v as ValueId)
    };
    let is_invoke = |b: &&Block| matches!(b.terminator, Terminator::Invoke { .. });
    let mut landings = settled.blocks.iter().filter(is_invoke);
    let of_second = landings
        .next()
        .and_then(|b| invokes::last_call(&settled, b));
    assert!(of_second.is_some() && of_second == to(31));
    assert!(landings.next().is_none());
    let in_cleanup = to(33).and_then(|v| settled.insts[v as usize].call_operands());
    assert_eq!(
        in_cleanup.map(|c| c.args.clone()),
        to(30).map(|v| alloc::vec![v])
    );
}

/// A callee is weighed, charged, and spliced with its small aggregates in
/// registers. An object whose address leaves the body keeps its cells and
/// its extent, and only the unused cells around it go. A body that calls has no
/// form where no object can be split.
#[test]
fn a_callee_is_read_with_its_aggregates_in_registers() {
    let split = super::super::sroa::Budget {
        usable: 12,
        fields: 12,
        caller: 8,
        unaligned: true,
    };
    let form = |f: &FunctionSsa| form_of(f, 16, split).expect("holds an object");
    let body = sum_through_object(4, None);
    let settled = form(&body);
    assert!((settled.insts.iter()).all(|i| !matches!(i, Inst::Load { .. } | Inst::Store { .. })));
    assert_eq!((settled.locals, settled.multi_cell_slots.len()), (0, 0));
    assert_eq!(emitted_inst_count(&settled), 4 + 3 + 1);
    assert_eq!(callee_facts(&settled, None).frame_cost, 0);
    assert_eq!(callee_facts(&body, None).frame_cost, 6);

    let stored = Inst::Store {
        addr: 1,
        disp: 0,
        value: 0,
        kind: StoreKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let kept = form(&sum_through_object(4, Some(stored)));
    assert_eq!(
        (kept.locals, &kept.multi_cell_slots[..]),
        (4, &[(-4, 4)][..])
    );
    assert!(matches!(kept.insts[0], Inst::LocalAddr(-4)));
    let mut passed = call_to(900);
    if let Inst::Call { call, .. } = &mut passed {
        call.args = alloc::vec![0];
    }
    assert!(form_of(&sum_through_object(4, Some(passed)), 16, split).is_none());

    let mandatory = FunctionSsa {
        is_always_inline: true,
        ..body.clone()
    };
    assert!(form_of(&mandatory, 16, split).is_none());

    // A body of one block without an aggregate is read as it stands. Blocks
    // in a row count as the one that they become.
    let row = |n: u32| {
        let jump = |b: u32| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 1..1,
            terminator: match b + 1 < n {
                true => Terminator::Jmp(b + 1),
                false => Terminator::Return(Some(0)),
            },
        };
        let mut f = leaf(6);
        let mut blocks: Vec<Block> = (0..n).map(jump).collect();
        blocks[0].inst_range = 0..f.insts.len() as u32;
        f.blocks = blocks.into();
        f
    };
    assert!(form_of(&row(1), 16, split).is_none());
    assert!(form_of(&row(100), 16, split).is_none());
    let settled = form_of(&row(40), 16, split).expect("of several blocks");
    assert_eq!(settled.blocks.len(), 1);

    // The packing names such an object past the cells of the frame.
    let aligned = FunctionSsa {
        over_aligned: alloc::vec![crate::badc_codegen::ir::RegionMember {
            slot: -6,
            off: 0,
            size: 32,
            align: 32,
        }]
        .into(),
        frame_align: 32,
        realign_region_bytes: 32,
        ..body
    };
    assert!(form_of(&aligned, 16, split).is_none());
}
