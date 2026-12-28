use super::*;
use crate::badc_codegen::ir::CallOperands;
use crate::badc_codegen::ir::{Block, LoadKind, StoreKind, Terminator};

fn plan(func: &FunctionSsa, target: Target) -> Vec<Hoist> {
    super::plan(func, target, FixedRegs::NONE, &Weights::default())
}

fn allocate_hoisted(func: &mut FunctionSsa, target: Target) -> Allocation {
    super::allocate_hoisted(func, target, FixedRegs::NONE, 0, &[])
}

/// Tape index of the first body instruction in [`loop_func`].
const BODY: u32 = 4;
/// Insertion point [`insert_point`] picks in the default preheader.
const PRE_AT: ValueId = 2;

fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
    let n = insts.len();
    FunctionSsa {
        inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n],
        f32_values: vec![false; n].into(),
        insts: insts.into(),
        blocks: blocks.into(),
        ..Default::default()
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

/// `pre: n0; h: n = phi(n0, back); ...; br c body exit; body: ...; jmp h`
/// with `h_insts` after the phi and `body_insts` in the body, which is
/// the latch: whether the loop's top test rotates into `pre`.
fn rotates(back: ValueId, h_insts: Vec<Inst>, body_insts: Vec<Inst>) -> bool {
    let h_end = 2 + h_insts.len() as u32;
    let body_end = h_end + body_insts.len() as u32;
    let mut insts = vec![
        Inst::Imm(5),
        Inst::Phi {
            incoming: vec![(0, 0), (2, back)],
            kind: LoadKind::I64,
        },
    ];
    insts.extend(h_insts);
    insts.extend(body_insts);
    let func = func_with(
        insts,
        vec![
            block(0..1, Terminator::Jmp(1)),
            block(
                1..h_end,
                Terminator::Bnz {
                    cond: h_end - 1,
                    target: 2,
                    fall_through: 3,
                },
            ),
            block(h_end..body_end, Terminator::Jmp(1)),
            block(body_end..body_end, Terminator::Return(None)),
        ],
    );
    let idom = dominators(&func);
    let preds = SuccGraph::current(&func).preds();
    let loops = crate::badc_codegen::passes::layout::natural_loops(
        &func,
        &idom,
        &preds,
        &crate::badc_codegen::passes::layout::rpo_numbers(&func),
    );
    can_rotate_top_header(&func, &loops[0], 1, 0, 2, 2, 3, &preds)
}

/// A rotated header runs after the body, so its test peels into the
/// preheader only when the phi's back value comes from the body and the
/// body reads none of the header's other values: `while (n-- > 0)`
/// computes the back value `n - 1` in the header itself.
#[test]
fn a_top_test_rotates_only_when_the_body_computes_what_the_header_reads() {
    let addi = |lhs, rhs_imm| Inst::BinopI {
        op: BinOp::Add,
        lhs,
        rhs_imm,
    };
    let gt0 = |lhs| Inst::BinopI {
        op: BinOp::Gt,
        lhs,
        rhs_imm: 0,
    };
    assert!(rotates(3, vec![gt0(1)], vec![addi(1, -1)]));
    assert!(!rotates(2, vec![addi(1, -1), gt0(1)], vec![]));
    assert!(!rotates(4, vec![addi(1, 1), gt0(2)], vec![addi(2, -2)]));
}

fn local(off: i64) -> Inst {
    Inst::LoadLocal {
        disp: 0,
        off,
        kind: LoadKind::I64,
        volatile: false,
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

/// A store keeps a body value read, so nothing under test is dead.
fn sink(value: ValueId) -> Inst {
    Inst::StoreLocal {
        disp: 0,
        off: -1,
        value,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    }
}

/// `pre -> header -> body -> header`. Block 0 is the preheader and
/// the only block outside the loop; the body starts at [`BODY`].
fn loop_func_pre(pre: Vec<Inst>, body: Vec<Inst>) -> FunctionSsa {
    let head = pre.len() as u32;
    let mut insts = pre;
    insts.push(Inst::BinopI {
        op: BinOp::Lt,
        lhs: 0,
        rhs_imm: 7,
    });
    let body_start = insts.len() as u32;
    insts.extend(body);
    let body_end = insts.len() as u32;
    func_with(
        insts,
        vec![
            block(0..head, Terminator::Jmp(1)),
            block(
                head..body_start,
                Terminator::Bz {
                    cond: head,
                    target: 2,
                    fall_through: 2,
                },
            ),
            block(body_start..body_end, Terminator::Jmp(1)),
        ],
    )
}

fn loop_func(body: Vec<Inst>) -> FunctionSsa {
    loop_func_pre(vec![local(2), local(3), local(4)], body)
}

#[test]
fn a_cycle_with_two_entries_hoists_to_their_dominator() {
    // b0: Bnz v0 to b1 or b2 / b1: address, load, store; Jmp b2 /
    // b2: address, load, store, test; Bnz to b1 or b3 / b3: Return.
    // The cycle of b1 and b2 is entered at both: no natural loop.
    let f = func_with(
        vec![
            local(2),
            Inst::ImmData(0x38),
            load(1),
            sink(2),
            Inst::ImmData(0x38),
            load(4),
            sink(5),
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 7,
            },
        ],
        vec![
            block(
                0..1,
                Terminator::Bnz {
                    cond: 0,
                    target: 1,
                    fall_through: 2,
                },
            ),
            block(1..4, Terminator::Jmp(2)),
            block(
                4..8,
                Terminator::Bnz {
                    cond: 7,
                    target: 1,
                    fall_through: 3,
                },
            ),
            block(8..8, Terminator::Return(None)),
        ],
    );
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 1);
    assert_eq!(hoists[0].key, Key::Data(0x38, NO_SYM));
    assert_eq!(hoists[0].redirect, vec![1, 4]);
    assert_eq!(hoists[0].at, 0);
}

#[test]
fn a_site_in_the_destination_is_the_copy_that_serves_the_loop() {
    // The preheader reads the address the body reads: one copy, ahead
    // of the preheader's site, serves both.
    let pre = vec![local(2), local(3), Inst::ImmData(0x38), load(2), sink(3)];
    let body = 6;
    let f = loop_func_pre(pre, vec![Inst::ImmData(0x38), load(body), sink(body + 1)]);
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 1);
    assert_eq!(hoists[0].at, 2);
    assert_eq!(hoists[0].redirect, vec![body, 2]);
    // A call past the preheader's site keeps it: the copy stays at the
    // end, where its range crosses no call.
    let call = Inst::CallExt {
        binding_idx: 0,
        call: CallOperands {
            args: vec![2],
            fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            low_word_args: 0,
            arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
            fp_return: false,
            arg_aggs: Vec::new(),
            ret_agg: None,
            ret_slot_local: 0,
            ..Default::default()
        }
        .into(),
    };
    let pre = vec![
        local(2),
        Inst::ImmData(0x38),
        load(1),
        call,
        sink(3),
        local(3),
    ];
    let body = 7;
    let f = loop_func_pre(pre, vec![Inst::ImmData(0x38), load(body), sink(body + 1)]);
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 1);
    assert_eq!(hoists[0].at, 5);
    assert_eq!(hoists[0].redirect, vec![body]);
}

#[test]
fn invariant_global_address_hoists_to_the_preheader() {
    let mut f = loop_func(vec![Inst::ImmData(0x38), load(BODY), sink(BODY + 1)]);
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 1);
    assert_eq!(hoists[0].key, Key::Data(0x38, NO_SYM));
    assert_eq!(hoists[0].redirect, vec![BODY]);
    assert_eq!(hoists[0].at, PRE_AT);
    apply(&mut f, &hoists);
    let copy = f.blocks[0]
        .inst_range
        .clone()
        .find(|&v| matches!(f.insts[v as usize], Inst::ImmData(0x38)))
        .expect("copy in the preheader");
    let loaded = f.blocks[2]
        .inst_range
        .clone()
        .find(|&v| matches!(f.insts[v as usize], Inst::Load { .. }))
        .expect("load in the body");
    assert!(matches!(f.insts[loaded as usize], Inst::Load { addr, .. } if addr == copy));
}

#[test]
fn a_loop_varying_address_is_not_hoisted() {
    // `base + i` rebuilt from a loop-carried value: an operand makes
    // the address vary, so no part of it is invariant by opcode.
    let mut f = loop_func(vec![
        Inst::Binop {
            op: BinOp::Add,
            lhs: 0,
            rhs: 1,
        },
        load(BODY),
        sink(BODY + 1),
    ]);
    let hoists = plan(&f, Target::LinuxAarch64);
    assert!(hoists.is_empty());
    let before = f.insts.len();
    apply(&mut f, &hoists);
    assert_eq!(f.insts.len(), before);
}

#[test]
fn a_volatile_access_is_left_alone() {
    // The address feeding a volatile access is invariant and hoists;
    // the access itself is neither moved nor duplicated, so it is
    // still performed exactly once per iteration (C99 6.7.3p6).
    let mut f = loop_func(vec![
        Inst::ImmData(0x40),
        Inst::Load {
            addr: BODY,
            disp: 0,
            kind: LoadKind::I64,
            volatile: true,
            align: 0,
            pc_rel: false,
        },
        sink(BODY + 1),
    ]);
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 1);
    apply(&mut f, &hoists);
    let volatile_loads = f
        .blocks
        .iter()
        .flat_map(|b| b.inst_range.clone())
        .filter(|&v| matches!(f.insts[v as usize], Inst::Load { volatile: true, .. }))
        .count();
    assert_eq!(volatile_loads, 1);
    let pre = f.blocks[0].inst_range.clone();
    assert!(f.blocks[2].inst_range.clone().any(|v| matches!(
        f.insts[v as usize],
        Inst::Load { volatile: true, addr, .. } if pre.contains(&addr)
    )));
}

#[test]
fn two_sites_of_one_address_share_a_copy() {
    let mut f = loop_func(vec![
        Inst::ImmData(0x10),
        load(BODY),
        Inst::ImmData(0x10),
        load(BODY + 2),
        Inst::Binop {
            op: BinOp::Add,
            lhs: BODY + 1,
            rhs: BODY + 3,
        },
        sink(BODY + 4),
    ]);
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 1);
    assert_eq!(hoists[0].redirect, vec![BODY, BODY + 2]);
    apply(&mut f, &hoists);
    let body = f.blocks[2].inst_range.clone();
    let from_preheader = body
        .clone()
        .filter(|&v| matches!(f.insts[v as usize], Inst::Load { addr, .. } if addr < body.start))
        .count();
    assert_eq!(from_preheader, 2);
}

#[test]
fn a_wide_constant_hoists_and_a_narrow_one_does_not() {
    let wide = loop_func(vec![Inst::Imm(0x6666_6667), sink(BODY)]);
    assert_eq!(plan(&wide, Target::LinuxAarch64).len(), 1);
    // One movz builds it, so a register held across the loop buys
    // nothing.
    let narrow = loop_func(vec![Inst::Imm(10), sink(BODY)]);
    assert!(plan(&narrow, Target::LinuxAarch64).is_empty());
    // Nor does a `movn` or an `orr` from the zero register.
    for k in [-2, 0x0f0f_0f0f_0f0f_0f0f] {
        let one = loop_func(vec![Inst::Imm(k), sink(BODY)]);
        assert!(plan(&one, Target::LinuxAarch64).is_empty(), "{k:#x}");
    }
    // x86-64 builds either in one instruction.
    assert!(plan(&wide, Target::LinuxX64).is_empty());
}

/// x86-64 has no 64-bit instruction taking an unsigned word above
/// `INT32_MAX` as an immediate: two loop readers make it a candidate.
#[test]
fn a_shared_unsigned_word_is_an_x64_candidate() {
    let k = 0xe30d_c82e;
    let shared = loop_func(vec![Inst::Imm(k), sink(BODY), sink(BODY)]);
    let hoists = plan(&shared, Target::LinuxX64);
    assert_eq!(hoists.len(), 1);
    assert_eq!(hoists[0].key, Key::Imm(k, false));
    let single = loop_func(vec![Inst::Imm(k), sink(BODY)]);
    assert!(plan(&single, Target::LinuxX64).is_empty());
    let signed = loop_func(vec![Inst::Imm(0x6666_6667), sink(BODY), sink(BODY)]);
    assert!(plan(&signed, Target::LinuxX64).is_empty());
}

/// An f32 constant and an integer one with the same bits are
/// different values: the flag decides the width an FP reader
/// transfers the constant at, so it keys the copy and rides it.
#[test]
fn an_f32_constant_keeps_its_flag_on_the_copy() {
    let mut f = loop_func(vec![
        Inst::Imm(0x4048_f5c3),
        sink(BODY),
        Inst::Imm(0x4048_f5c3),
        sink(BODY + 2),
    ]);
    f.f32_values[BODY as usize] = true;
    let hoists = plan(&f, Target::LinuxAarch64);
    // One destination takes at most its register share, so the count
    // this observes distinctness through is bounded by that share.
    let cap = (super::super::reg_alloc::usable_gpr_count(Target::LinuxAarch64, FixedRegs::NONE)
        / 2)
    .max(1);
    assert_eq!(hoists.len(), 2.min(cap));
    assert_eq!(hoists[0].key, Key::Imm(0x4048_f5c3, false));
    if cap >= 2 {
        assert_eq!(hoists[1].key, Key::Imm(0x4048_f5c3, true));
    }
    apply(&mut f, &hoists);
    assert!(!f.f32_values[PRE_AT as usize]);
    if cap >= 2 {
        assert!(f.f32_values[PRE_AT as usize + 1]);
    }
}

#[test]
fn a_folded_immediate_the_target_materializes_unfolds_over_a_copy() {
    let body = vec![
        Inst::BinopI {
            op: BinOp::Mul,
            lhs: 0,
            rhs_imm: 0x6666_6667,
        },
        sink(BODY),
    ];
    let mut f = loop_func(body.clone());
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 1);
    assert_eq!(hoists[0].key, Key::Imm(0x6666_6667, false));
    assert_eq!(hoists[0].unfold, vec![BODY]);
    apply(&mut f, &hoists);
    let copy = f.blocks[0]
        .inst_range
        .clone()
        .find(|&v| matches!(f.insts[v as usize], Inst::Imm(0x6666_6667)))
        .expect("copy in the preheader");
    assert!(f.blocks[2].inst_range.clone().any(|v| matches!(
        f.insts[v as usize],
        Inst::Binop { op: BinOp::Mul, rhs, .. } if rhs == copy
    )));
    // x86-64 encodes the same multiply as `imul r, r, imm32`.
    assert!(plan(&loop_func(body), Target::LinuxX64).is_empty());
}

#[test]
fn a_multiply_by_a_small_constant_unfolds_only_where_it_costs() {
    // AArch64 `mul` has no immediate form, so any non-power-of-two
    // multiplier is built into a register at the site.
    let f = loop_func(vec![
        Inst::BinopI {
            op: BinOp::Mul,
            lhs: 0,
            rhs_imm: 10,
        },
        sink(BODY),
    ]);
    assert_eq!(plan(&f, Target::LinuxAarch64).len(), 1);
    assert!(plan(&f, Target::LinuxX64).is_empty());
    // A power of two is a shift on both.
    let shifted = loop_func(vec![
        Inst::BinopI {
            op: BinOp::Mul,
            lhs: 0,
            rhs_imm: 8,
        },
        sink(BODY),
    ]);
    assert!(plan(&shifted, Target::LinuxAarch64).is_empty());
    assert!(plan(&shifted, Target::LinuxX64).is_empty());
}

#[test]
fn a_shift_count_stays_folded() {
    // `x >> 34` rides the instruction's own immediate field on both
    // targets, so the site builds nothing.
    let f = loop_func(vec![
        Inst::BinopI {
            op: BinOp::Shr,
            lhs: 0,
            rhs_imm: 34,
        },
        sink(BODY),
    ]);
    assert!(plan(&f, Target::LinuxAarch64).is_empty());
    assert!(plan(&f, Target::LinuxX64).is_empty());
}

#[test]
fn a_bitmask_immediate_stays_folded() {
    // A bitmask immediate stays in the instruction; the 32-bit form of a
    // low-word mask clears the high word, so a reader of that word keeps the copy.
    let f = loop_func(vec![
        Inst::BinopI {
            op: BinOp::And,
            lhs: 0,
            rhs_imm: 0xff,
        },
        sink(BODY),
    ]);
    assert!(plan(&f, Target::LinuxAarch64).is_empty());
    let xor = |kind| {
        loop_func(vec![
            Inst::BinopI {
                op: BinOp::Xor,
                lhs: 0,
                rhs_imm: 0x5555_5555,
            },
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: BODY,
                kind,
                volatile: false,
                nsw: false,
            },
        ])
    };
    assert_eq!(plan(&xor(StoreKind::I64), Target::LinuxAarch64).len(), 1);
    assert!(plan(&xor(StoreKind::I32), Target::LinuxAarch64).is_empty());
}

#[test]
fn a_materialization_outside_every_loop_stays_put() {
    let f = loop_func_pre(
        vec![local(2), local(3), Inst::ImmData(0x8)],
        vec![load(2), sink(BODY)],
    );
    assert!(plan(&f, Target::LinuxAarch64).is_empty());
}

#[test]
fn the_dead_original_keeps_no_reader() {
    let mut f = loop_func(vec![Inst::ImmData(0x20), load(BODY), sink(BODY + 1)]);
    let hoists = plan(&f, Target::LinuxAarch64);
    apply(&mut f, &hoists);
    let uses = super::super::operands::compute_use_counts(&f);
    let site = f.blocks[2]
        .inst_range
        .clone()
        .find(|&v| matches!(f.insts[v as usize], Inst::ImmData(0x20)))
        .expect("the original stays on the tape");
    assert_eq!(uses[site as usize], 0);
}

#[test]
fn a_rejected_plan_restores_the_tape() {
    let mut f = loop_func(vec![Inst::ImmData(0x20), load(BODY), sink(BODY + 1)]);
    let before = f.clone();
    let hoists = plan(&f, Target::LinuxAarch64);
    let undo = apply(&mut f, &hoists);
    assert_ne!(f.insts.len(), before.insts.len());
    undo.restore(&mut f);
    assert_eq!(f.insts.len(), before.insts.len());
    assert_eq!(f.blocks[2].inst_range, before.blocks[2].inst_range);
    assert!(matches!(f.blocks[0].terminator, Terminator::Jmp(1)));
}

#[test]
fn a_bound_symbol_rides_the_copy() {
    let mut f = loop_func(vec![Inst::ImmData(0), load(BODY), sink(BODY + 1)]);
    f.extern_imm_data_refs.push((BODY, 9));
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 1);
    assert_eq!(hoists[0].key, Key::Data(0, 9));
    apply(&mut f, &hoists);
    let copy = f.blocks[0]
        .inst_range
        .clone()
        .find(|&v| matches!(f.insts[v as usize], Inst::ImmData(0)))
        .expect("copy in the preheader");
    assert!(f.extern_imm_data_refs.contains(&(copy, 9)));
}

#[test]
fn two_symbols_at_one_offset_stay_apart() {
    let mut f = loop_func(vec![
        Inst::ImmData(0),
        load(BODY),
        Inst::ImmData(0),
        load(BODY + 2),
        Inst::Binop {
            op: BinOp::Add,
            lhs: BODY + 1,
            rhs: BODY + 3,
        },
        sink(BODY + 4),
    ]);
    f.extern_imm_data_refs.push((BODY, 9));
    f.extern_imm_data_refs.push((BODY + 2, 11));
    let cap = (super::super::reg_alloc::usable_gpr_count(Target::LinuxAarch64, FixedRegs::NONE)
        / 2)
    .max(1);
    let hoists = plan(&f, Target::LinuxAarch64);
    assert_eq!(hoists.len(), 2.min(cap));
    if cap >= 2 {
        assert_ne!(hoists[0].key, hoists[1].key);
    }
}

#[test]
fn the_copy_clears_the_incoming_argument_reads() {
    let body = vec![Inst::ImmData(0x20), load(BODY), sink(BODY + 1)];
    let param = Inst::ParamRef {
        idx: 0,
        kind: LoadKind::I64,
    };
    let f = loop_func_pre(vec![param.clone(), local(3), local(4)], body.clone());
    assert_eq!(plan(&f, Target::LinuxAarch64)[0].at, PRE_AT);
    // Nothing may precede a parameter read, so a destination that
    // ends in one offers no position and the sites stay where they are.
    let part = Inst::ParamPart {
        idx: 0,
        part: 0,
        kind: LoadKind::I64,
    };
    for read in [param, part] {
        let trailing = loop_func_pre(vec![local(2), local(3), read], body.clone());
        assert!(plan(&trailing, Target::LinuxAarch64).is_empty());
    }
}

#[test]
fn the_copy_stays_ahead_of_a_fusable_compare() {
    // The destination's compare feeds its conditional terminator;
    // nothing may land between the two.
    let mut f = loop_func(vec![Inst::ImmData(0x20), load(BODY), sink(BODY + 1)]);
    f.insts[1] = Inst::BinopI {
        op: BinOp::Lt,
        lhs: 0,
        rhs_imm: 1,
    };
    f.blocks[0].terminator = Terminator::Bz {
        cond: 1,
        target: 1,
        fall_through: 1,
    };
    assert_eq!(plan(&f, Target::LinuxAarch64)[0].at, 1);
}

#[test]
fn one_destination_takes_no_more_than_the_register_share() {
    let cap = (super::super::reg_alloc::usable_gpr_count(Target::LinuxAarch64, FixedRegs::NONE)
        / 2)
    .max(1);
    // Each load feeds a running sum, so no materialization is dead.
    let mut body: Vec<Inst> = Vec::new();
    let (mut idx, mut acc) = (BODY, NO_VALUE);
    for i in 0..(cap + 4) {
        body.push(Inst::ImmData(0x100 + i as i64 * 8));
        body.push(load(idx));
        let loaded = idx + 1;
        idx += 2;
        acc = if acc == NO_VALUE {
            loaded
        } else {
            body.push(Inst::Binop {
                op: BinOp::Add,
                lhs: acc,
                rhs: loaded,
            });
            idx += 1;
            idx - 1
        };
    }
    body.push(sink(acc));
    assert_eq!(plan(&loop_func(body), Target::LinuxAarch64).len(), cap);
}

#[test]
fn a_function_that_can_return_twice_is_left_alone() {
    let mut f = loop_func(vec![Inst::ImmData(0x38), load(BODY), sink(BODY + 1)]);
    assert_eq!(plan(&f, Target::LinuxAarch64).len(), 1);
    f.has_returns_twice_call = true;
    assert!(plan(&f, Target::LinuxAarch64).is_empty());
}

#[test]
fn a_hoist_that_would_buy_a_callee_saved_register_is_dropped() {
    // The body calls, so a value held across it lands in the
    // callee-saved bank and the prologue grows by a save / restore
    // pair the loop never repays.
    let mut f = loop_func(vec![
        Inst::ImmData(0x38),
        load(BODY),
        Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args: vec![BODY + 1],
                fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: 0,
                ..Default::default()
            }
            .into(),
        },
        sink(BODY + 2),
    ]);
    assert_eq!(plan(&f, Target::LinuxAarch64).len(), 1);
    allocate_hoisted(&mut f, Target::LinuxAarch64);
    let pre = f.blocks[0].inst_range.clone();
    assert!(
        !pre.clone()
            .any(|v| matches!(f.insts[v as usize], Inst::ImmData(0x38)))
    );
}

#[test]
fn partial_prefix_hoists_when_full_batch_exceeds_budget() {
    // The budget is the default register file's, which the pressure
    // caps would shrink.
    super::super::reg_alloc::with_default_registers(|| {
        // 13 distinct wide constants exceed AArch64's free caller-saved budget
        // when hoisted together, so an all-or-nothing gate would hoist none;
        // prefix pruning keeps the highest-profit subset at zero extra cost.
        let mut body = Vec::new();
        let mut acc = 1u32; // preheader `Imm(0)`
        for i in 0..13i64 {
            let k = 0x1234_5678_0000i64 + i * 0x1_0001;
            let c = BODY + body.len() as u32;
            body.push(Inst::Imm(k));
            let add = BODY + body.len() as u32;
            body.push(Inst::Binop {
                op: BinOp::Add,
                lhs: acc,
                rhs: c,
            });
            acc = add;
        }
        body.push(sink(acc));
        let mut f = loop_func(body);
        assert!(plan(&f, Target::LinuxAarch64).len() > 4);
        let alloc = allocate_hoisted(&mut f, Target::LinuxAarch64);
        let pre = f.blocks[0].inst_range.clone();
        let hoisted_count = pre
            .filter(|&v| matches!(f.insts[v as usize], Inst::Imm(k) if k >= 0x1234_5678_0000))
            .count();
        assert!(
            hoisted_count > 0,
            "prefix pruning should hoist the subset that fits in free registers"
        );
        assert!(
            alloc.gpr_used.is_empty(),
            "prefix pruning must not buy callee-saved registers"
        );
    });
}

/// `held` values loaded ahead of a loop whose body reads each of them
/// and `cap` data addresses, the loop's candidate copies.
fn loop_under_pressure(held: usize) -> FunctionSsa {
    let mut pre: Vec<Inst> = Vec::new();
    for i in 0..held {
        pre.push(Inst::ImmData(0x800 + i as i64 * 8));
        pre.push(load(2 * i as u32));
    }
    let base = pre.len() as u32 + 1;
    let cap = register_share(Target::LinuxAarch64, FixedRegs::NONE);
    let mut body: Vec<Inst> = Vec::new();
    let mut acc = 1;
    let mut push = |body: &mut Vec<Inst>, rhs: ValueId| {
        body.push(Inst::Binop {
            op: BinOp::Add,
            lhs: acc,
            rhs,
        });
        acc = base + body.len() as u32 - 1;
    };
    for i in 0..cap {
        body.push(Inst::ImmData(0x100 + i as i64 * 8));
        body.push(load(base + body.len() as u32 - 1));
        let loaded = base + body.len() as u32 - 1;
        push(&mut body, loaded);
    }
    for i in 1..held {
        push(&mut body, 2 * i as u32 + 1);
    }
    body.push(sink(acc));
    loop_func_pre(pre, body)
}

#[test]
fn the_screen_keeps_the_copies_registers_are_left_for() {
    super::super::reg_alloc::with_default_registers(|| {
        let target = Target::LinuxAarch64;
        for held in [2, 10, 14] {
            let mut f = loop_under_pressure(held);
            let hoists = plan(&f, target);
            let base = super::super::reg_alloc::allocate(&f, target, FixedRegs::NONE);
            let cfg = CfgInfo::build(&f, &on_cycles(&f));
            let room = Room::of(&f, target, FixedRegs::NONE, &base, &cfg.dest, &hoists);
            let kept = room.screen(&f, hoists.clone(), false);
            assert!(kept.len() <= hoists.len(), "{held}");
            assert_eq!(kept.is_empty(), held == 14, "{held}: {} kept", kept.len());
            let (undo, copies) = apply_with_ids(&mut f, &kept);
            let alt = super::super::reg_alloc::allocate(&f, target, FixedRegs::NONE);
            assert!(
                copies
                    .iter()
                    .all(|&c| !matches!(alt.places[c as usize], Place::Spill(_))),
                "{held}"
            );
            undo.restore(&mut f);
        }
    });
}

#[test]
fn copies_that_fit_take_one_trial_allocation() {
    super::super::reg_alloc::with_default_registers(|| {
        let mut f = loop_under_pressure(2);
        let n = plan(&f, Target::LinuxAarch64).len();
        let work = || super::super::thread_state::work().alloc_analyses;
        let before = work();
        allocate_hoisted(&mut f, Target::LinuxAarch64);
        let hoisted = (f.blocks[0].inst_range.clone())
            .filter(|&v| matches!(f.insts[v as usize], Inst::ImmData(k) if k < 0x800))
            .count();
        assert!(hoisted > 0 && hoisted <= n, "{hoisted} of {n}");
        assert!(work() - before <= 3, "{} allocations", work() - before);
    });
}

#[test]
fn invariant_fp_mul_over_inline_imm_hoists_on_x86_64() {
    // On x86-64, an `Inst::Imm` (-2.0) inside a loop is not hoisted as a
    // constant, but `plan_pure` hoists `Fmul(Imm(-2.0), p)` by cloning
    // the `Imm` ahead of the hoisted multiply.
    let mut f = loop_func(vec![
        Inst::Imm((-2.0f64).to_bits() as i64),
        Inst::Binop {
            op: BinOp::Fmul,
            lhs: 1, // preheader value
            rhs: BODY,
        },
        sink(BODY + 1),
    ]);
    allocate_hoisted(&mut f, Target::LinuxX64);
    assert!(
        f.blocks[0].inst_range.clone().any(|v| matches!(
            f.insts[v as usize],
            Inst::Binop {
                op: BinOp::Fmul,
                ..
            }
        )),
        "Fmul over loop-local Imm(-2.0) should hoist to preheader on x86-64"
    );
}

/// `x * 1.5 + 2.25` over a double loaded in the loop.
fn fma_of_two_constants() -> FunctionSsa {
    loop_func(vec![
        Inst::LoadLocal {
            disp: 0,
            off: 5,
            kind: LoadKind::F64,
            volatile: false,
        },
        Inst::Imm(1.5f64.to_bits() as i64),
        Inst::Imm(2.25f64.to_bits() as i64),
        Inst::Fma {
            a: BODY,
            b: BODY + 1,
            c: BODY + 2,
            neg_product: false,
            neg_addend: false,
        },
        sink(BODY + 3),
    ])
}

/// An x86-64 fused multiply-add takes one memory operand, so of two
/// constant operands both are held in registers, each a RIP-relative
/// load per iteration until they move to the preheader.
#[test]
fn x86_64_floating_constants_a_reader_holds_move_out_of_the_loop() {
    let mut f = fma_of_two_constants();
    super::super::reg_alloc::with_default_registers(|| allocate_hoisted(&mut f, Target::LinuxX64));
    let in_preheader = |k: f64| {
        (f.blocks[0].inst_range.clone())
            .any(|v| matches!(f.insts[v as usize], Inst::Imm(b) if b == k.to_bits() as i64))
    };
    assert!(in_preheader(1.5) && in_preheader(2.25));
}

/// A constant every reader takes as its memory operand stays: it costs
/// no instruction of its own in the loop.
#[test]
fn an_x86_64_floating_constant_every_reader_folds_stays() {
    let f = loop_func(vec![
        Inst::LoadLocal {
            disp: 0,
            off: 5,
            kind: LoadKind::F64,
            volatile: false,
        },
        Inst::Imm(1.5f64.to_bits() as i64),
        Inst::Binop {
            op: BinOp::Fmul,
            lhs: BODY,
            rhs: BODY + 1,
        },
        sink(BODY + 2),
    ]);
    super::super::reg_alloc::with_default_registers(|| {
        assert!(plan(&f, Target::LinuxX64).is_empty());
        assert_eq!(plan(&fma_of_two_constants(), Target::LinuxX64).len(), 2);
    });
}

/// Constants held in FP registers count against the FP bank's share,
/// so they displace none of the addresses the integer bank keeps.
#[test]
fn floating_constants_take_the_fp_banks_share() {
    // The share is the default register file's.
    super::super::reg_alloc::with_default_registers(|| {
        let target = Target::LinuxX64;
        let cap = register_share(target, FixedRegs::NONE);
        let mut body = fma_of_two_constants().insts[BODY as usize..].to_vec();
        body.truncate(5);
        let (mut idx, mut acc) = (BODY + 5, NO_VALUE);
        for i in 0..cap {
            body.push(Inst::ImmData(0x100 + i as i64 * 8));
            body.push(load(idx));
            let loaded = idx + 1;
            idx += 2;
            acc = if acc == NO_VALUE {
                loaded
            } else {
                body.push(Inst::Binop {
                    op: BinOp::Add,
                    lhs: acc,
                    rhs: loaded,
                });
                idx += 1;
                idx - 1
            };
        }
        body.push(sink(acc));
        let hoists = plan(&loop_func(body), target);
        assert_eq!(hoists.iter().filter(|h| h.fp).count(), 2);
        assert_eq!(hoists.len(), cap + 2);
    });
}

#[test]
fn the_placement_gate_leaves_a_consistent_function() {
    let mut f = loop_func(vec![Inst::ImmData(0x38), load(BODY), sink(BODY + 1)]);
    let alloc = allocate_hoisted(&mut f, Target::LinuxAarch64);
    assert_eq!(alloc.places.len(), f.insts.len());
    for b in &f.blocks {
        assert!(b.inst_range.end as usize <= f.insts.len());
    }
}

/// `pre -> header -> body -> header`, `header -> exit`: the body reads
/// `read` and adds it to a sum the header carries, so the read is
/// live and the body writes nothing unless `extra` does.
/// `pre` holds `ImmData(0x38)` at 0 and `Imm(0)` at 1.
fn sum_loop(read: Inst, extra: Vec<Inst>) -> FunctionSsa {
    let mut insts = vec![Inst::ImmData(0x38), Inst::Imm(0)];
    // Header: the sum's phi and the trip test.
    let body = 4 + extra.len() as u32;
    insts.push(Inst::Phi {
        incoming: vec![(0, 1), (2, body + 1)],
        kind: LoadKind::I64,
    });
    insts.push(Inst::BinopI {
        op: BinOp::Lt,
        lhs: 2,
        rhs_imm: 7,
    });
    insts.extend(extra);
    insts.push(read);
    insts.push(Inst::Binop {
        op: BinOp::Add,
        lhs: 2,
        rhs: body,
    });
    let n = insts.len() as u32;
    func_with(
        insts,
        vec![
            block(0..2, Terminator::Jmp(1)),
            block(
                2..4,
                Terminator::Bz {
                    cond: 3,
                    target: 3,
                    fall_through: 2,
                },
            ),
            block(4..n, Terminator::Jmp(1)),
            block(n..n, Terminator::Return(Some(2))),
        ],
    )
}

fn load_at(disp: i32) -> Inst {
    Inst::Load {
        addr: 0,
        disp,
        kind: LoadKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

/// A load of the data image in a loop that writes nothing moves to the
/// preheader, and the sum reads the copy.
#[test]
fn a_data_load_in_a_loop_that_writes_nothing_moves_out() {
    let mut f = sum_loop(load_at(8), vec![]);
    let loads = plan_loads(&f, 0x48, &[], &Weights::default());
    assert_eq!(loads.len(), 1);
    assert_eq!(loads[0].redirect, vec![4]);
    apply_loads(&mut f, &loads);
    let copy = (f.blocks[0].inst_range.clone())
        .find(|&v| matches!(f.insts[v as usize], Inst::Load { .. }))
        .expect("copy in the preheader");
    let add = f.blocks[2].inst_range.end - 1;
    assert!(matches!(f.insts[add as usize], Inst::Binop { rhs, .. } if rhs == copy));
}

/// A frame slot's load moves the same way.
#[test]
fn a_frame_slot_load_moves_out() {
    let f = sum_loop(local(-2), vec![]);
    assert_eq!(plan_loads(&f, 0, &[], &Weights::default()).len(), 1);
}

/// The copy runs even when the loop runs no iteration, so a load that
/// could fault stays: one past the data image, of an address another
/// unit's symbol gives, or a volatile one; and one the loop's own
/// store may change stays too.
#[test]
fn a_load_that_could_fault_or_change_stays() {
    assert!(
        plan_loads(
            &sum_loop(load_at(8), vec![]),
            0x40 + 8 - 1,
            &[],
            &Weights::default()
        )
        .is_empty()
    );
    let mut bound = sum_loop(load_at(8), vec![]);
    bound.extern_imm_data_refs.push((0, 3));
    assert!(plan_loads(&bound, 0x48, &[], &Weights::default()).is_empty());
    let volatile = Inst::Load {
        addr: 0,
        disp: 8,
        kind: LoadKind::I64,
        volatile: true,
        align: 0,
        pc_rel: false,
    };
    assert!(plan_loads(&sum_loop(volatile, vec![]), 0x48, &[], &Weights::default()).is_empty());
    let store = Inst::Store {
        addr: 0,
        disp: 12,
        value: 1,
        kind: StoreKind::I32,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    assert!(
        plan_loads(
            &sum_loop(load_at(8), vec![store]),
            0x48,
            &[],
            &Weights::default()
        )
        .is_empty()
    );
}

/// A load through a parameter moves if its bytes are in the object that each
/// call passes the address of, and stays if there may be none.
#[test]
fn a_load_from_the_object_of_a_parameter_moves_out() {
    let moved = |object: Vec<u64>| {
        let mut f = sum_loop(load_at(8), vec![]);
        f.insts[0] = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        f.param_objects = object;
        plan_loads(&f, 0, &[], &Weights::default()).len()
    };
    assert_eq!(moved(vec![16]), 1);
    assert_eq!(moved(vec![15]), 0);
    assert_eq!(moved(vec![0]), 0);
    assert_eq!(moved(vec![]), 0);
}

/// An x86-64 floating add takes the load as its memory operand, a load
/// the loop still issues: moving it saves one there as on AArch64.
#[test]
fn a_load_its_reader_folds_moves_out_on_both_targets() {
    let mut f = sum_loop(
        Inst::Load {
            addr: 0,
            disp: 8,
            kind: LoadKind::F64,
            volatile: false,
            align: 0,
            pc_rel: false,
        },
        vec![],
    );
    let add = f.blocks[2].inst_range.end as usize - 1;
    f.insts[add] = Inst::Binop {
        op: BinOp::Fadd,
        lhs: 2,
        rhs: add as ValueId - 1,
    };
    assert_eq!(plan_loads(&f, 0x48, &[], &Weights::default()).len(), 1);
}

/// A store of the loop to other bytes of the same base, or a floating
/// intrinsic, leaves the load free to move; a volatile store to other
/// bytes keeps it.
#[test]
fn a_data_load_beside_a_store_to_other_bytes_moves_out() {
    assert_eq!(
        plan_loads(
            &sum_loop(load_at(8), vec![store_at(16)]),
            0x48,
            &[],
            &Weights::default()
        )
        .len(),
        1
    );
    assert_eq!(
        plan_loads(
            &sum_loop(load_at(8), vec![store_at(0)]),
            0x48,
            &[],
            &Weights::default()
        )
        .len(),
        1
    );
    let sqrt = Inst::Intrinsic {
        kind: crate::badc_codegen::op::Intrinsic::Sqrt as i64,
        args: vec![1],
    };
    assert_eq!(
        plan_loads(
            &sum_loop(load_at(8), vec![sqrt]),
            0x48,
            &[],
            &Weights::default()
        )
        .len(),
        1
    );
    let volatile = Inst::Store {
        addr: 0,
        disp: 16,
        value: 1,
        kind: StoreKind::I64,
        volatile: true,
        align: 0,
        pc_rel: false,
    };
    assert!(
        plan_loads(
            &sum_loop(load_at(8), vec![volatile]),
            0x48,
            &[],
            &Weights::default()
        )
        .is_empty()
    );
}

fn store_at(disp: i32) -> Inst {
    Inst::Store {
        addr: 0,
        disp,
        value: 1,
        kind: StoreKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

/// `pre (ImmData, Imm 0, pre_tail) -> header -> body -> header`,
/// `header -> exit`, the body summing a load at `[v0 + 8]`.
fn loop_after(pre_tail: Vec<Inst>) -> FunctionSsa {
    let mut insts = vec![Inst::ImmData(0x38), Inst::Imm(0)];
    insts.extend(pre_tail);
    let h = insts.len() as u32;
    insts.push(Inst::Phi {
        incoming: vec![(0, 1), (2, h + 3)],
        kind: LoadKind::I64,
    });
    insts.push(Inst::BinopI {
        op: BinOp::Lt,
        lhs: h,
        rhs_imm: 7,
    });
    insts.push(load_at(8));
    insts.push(Inst::Binop {
        op: BinOp::Add,
        lhs: h,
        rhs: h + 2,
    });
    func_with(
        insts,
        vec![
            block(0..h, Terminator::Jmp(1)),
            block(
                h..h + 2,
                Terminator::Bz {
                    cond: h + 1,
                    target: 3,
                    fall_through: 2,
                },
            ),
            block(h + 2..h + 4, Terminator::Jmp(1)),
            block(h + 4..h + 4, Terminator::Return(Some(h))),
        ],
    )
}

/// A store at the end of the destination block -- `p = &x; for (;;)
/// ... *p` -- writes what the loop reads, so the copy goes after it.
#[test]
fn a_copy_follows_the_writes_of_its_destination() {
    let mut f = loop_after(vec![store_at(8)]);
    let loads = plan_loads(&f, 0x48, &[], &Weights::default());
    assert_eq!(loads.len(), 1);
    assert_eq!(loads[0].at, At::After(2));
    apply_loads(&mut f, &loads);
    assert!(
        matches!(
            f.insts[3],
            Inst::Load {
                addr: 0,
                disp: 8,
                ..
            }
        ),
        "{:?}",
        f.insts
    );
    assert_eq!(f.blocks[0].inst_range, 0..4);
}

/// `pre -> (arm ->) header`: an arm between the destination and the
/// loop stores what the loop reads, so no copy runs ahead of it; an arm
/// writing nothing lets the load move.
#[test]
fn a_write_on_the_way_into_the_loop_keeps_the_load() {
    let build = |arm: Vec<Inst>| {
        let mut insts = vec![Inst::ImmData(0x38), Inst::Imm(0), Inst::Imm(1)];
        let a = insts.len() as u32;
        insts.extend(arm);
        let h = insts.len() as u32;
        insts.push(Inst::Phi {
            incoming: vec![(0, 1), (1, 1), (3, h + 3)],
            kind: LoadKind::I64,
        });
        insts.push(Inst::BinopI {
            op: BinOp::Lt,
            lhs: h,
            rhs_imm: 7,
        });
        insts.push(load_at(8));
        insts.push(Inst::Binop {
            op: BinOp::Add,
            lhs: h,
            rhs: h + 2,
        });
        func_with(
            insts,
            vec![
                block(
                    0..a,
                    Terminator::Bz {
                        cond: 2,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(a..h, Terminator::Jmp(2)),
                block(
                    h..h + 2,
                    Terminator::Bz {
                        cond: h + 1,
                        target: 4,
                        fall_through: 3,
                    },
                ),
                block(h + 2..h + 4, Terminator::Jmp(2)),
                block(h + 4..h + 4, Terminator::Return(Some(h))),
            ],
        )
    };
    assert!(plan_loads(&build(vec![store_at(8)]), 0x48, &[], &Weights::default()).is_empty());
    assert_eq!(
        plan_loads(&build(vec![]), 0x48, &[], &Weights::default()).len(),
        1
    );
}

fn mul(lhs: ValueId, rhs: ValueId) -> Inst {
    Inst::Binop {
        op: BinOp::Mul,
        lhs,
        rhs,
    }
}

/// Integer arithmetic over values defined before a loop moves out of
/// it, a chain over a moved value with it, and equal sites share one
/// copy.
#[test]
fn invariant_arithmetic_moves_before_the_loop() {
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    let plus3 = Inst::BinopI {
        op: BinOp::Add,
        lhs: BODY,
        rhs_imm: 3,
    };
    let mut f = loop_func(vec![
        mul(0, 1),
        plus3,
        mul(0, 1),
        add(BODY + 1, BODY + 2),
        sink(BODY + 3),
    ]);
    let hoists = plan_pure(&f, &Weights::default());
    let sites: Vec<Vec<ValueId>> = hoists.iter().map(|h| h.sites.clone()).collect();
    assert_eq!(
        sites,
        vec![vec![BODY, BODY + 2], vec![BODY + 1], vec![BODY + 3]]
    );
    apply_pure(&mut f, &hoists);
    let at = f.blocks[2].inst_range.end - 1;
    let Inst::StoreLocal { value, .. } = f.insts[at as usize] else {
        panic!("{:?}", f.insts[at as usize]);
    };
    assert!(
        f.blocks[0].inst_range.contains(&value),
        "the sink reads a copy"
    );
}

/// Sites share a copy when they are one value number: a sum in either
/// operand order is, a conversion at two result widths is not, and a
/// copy two renormalizations share is marked only if both are.
#[test]
fn sites_share_a_copy_by_value_number() {
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    let cast = || Inst::FpCast {
        kind: crate::badc_codegen::ir::FpCastKind::IntToFp,
        value: 0,
    };
    let extend = |nsw| Inst::Extend {
        value: 1,
        kind: LoadKind::I32,
        nsw,
    };
    let mut body = vec![add(0, 1), add(1, 0), cast(), cast()];
    body.extend([extend(true), extend(false)]);
    body.extend((0..6).map(|i| sink(BODY + i)));
    let mut f = loop_func(body);
    f.f32_values[BODY as usize + 3] = true;
    let hoists = plan_pure(&f, &Weights::default());
    let sites: Vec<Vec<ValueId>> = hoists.iter().map(|h| h.sites.clone()).collect();
    assert_eq!(
        sites,
        vec![
            vec![BODY, BODY + 1],
            vec![BODY + 2],
            vec![BODY + 3],
            vec![BODY + 4, BODY + 5]
        ]
    );
    let (_, copies) = apply_pure(&mut f, &hoists);
    assert!(!f.f32_values[copies[1] as usize] && f.f32_values[copies[2] as usize]);
    assert!(matches!(
        f.insts[copies[3] as usize],
        Inst::Extend { nsw: false, .. }
    ));
}

/// The copy runs even when the loop runs no iteration, so what can trap
/// stays -- a division by a register, by zero or by -1 -- while one by
/// another constant moves; a comparison stays with the branch it fuses
/// into, and arithmetic over a value the loop defines stays.
#[test]
fn trapping_varying_and_compare_arithmetic_stays() {
    let div_by = |rhs_imm| Inst::BinopI {
        op: BinOp::Div,
        lhs: 0,
        rhs_imm,
    };
    for body in [
        vec![
            Inst::Binop {
                op: BinOp::Div,
                lhs: 0,
                rhs: 1,
            },
            sink(BODY),
        ],
        vec![div_by(-1), sink(BODY)],
        vec![div_by(0), sink(BODY)],
        vec![
            Inst::Binop {
                op: BinOp::Lt,
                lhs: 0,
                rhs: 1,
            },
            sink(BODY),
        ],
        vec![local(5), mul(BODY, 1), sink(BODY + 1)],
    ] {
        assert!(
            plan_pure(&loop_func(body.clone()), &Weights::default()).is_empty(),
            "{body:?}"
        );
    }
    assert_eq!(
        plan_pure(&loop_func(vec![div_by(3), sink(BODY)]), &Weights::default()).len(),
        1
    );
}

/// `pre -> outer -> inner -> body -> inner`, `inner -> outer`: the outer
/// header tests `pre`'s value 0 and the inner one its value 2. The body
/// starts at `pre.len() + 2`.
fn nested_loops(pre: Vec<Inst>, body: Vec<Inst>) -> FunctionSsa {
    let outer = pre.len() as u32;
    let mut insts = pre;
    for (lhs, rhs_imm) in [(0, 7), (2, 9)] {
        insts.push(Inst::BinopI {
            op: BinOp::Lt,
            lhs,
            rhs_imm,
        });
    }
    insts.extend(body);
    let end = insts.len() as u32;
    let test = |cond, target, fall_through| Terminator::Bz {
        cond,
        target,
        fall_through,
    };
    func_with(
        insts,
        vec![
            block(0..outer, Terminator::Jmp(1)),
            block(outer..outer + 1, test(outer, 2, 2)),
            block(outer + 1..outer + 2, test(outer + 1, 1, 3)),
            block(outer + 2..end, Terminator::Jmp(2)),
        ],
    )
}

/// The copies move before the outer of two loops and are live across
/// both, so twice as many as the register file holds overflow it: the
/// register share of them moves, without a spill, and the rest stay at
/// their sites in the inner loop.
#[test]
fn moved_arithmetic_takes_no_more_than_the_register_share() {
    super::super::reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
        let target = Target::LinuxAarch64;
        let n = 2 * super::super::reg_alloc::usable_gpr_count(target, FixedRegs::NONE) as u32;
        let body = (0..n).flat_map(|k| {
            let add = Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                rhs_imm: 8 * i64::from(k) + 8,
            };
            [add, sink(5 + 2 * k)]
        });
        let mut f = nested_loops(vec![local(2), local(3), local(4)], body.collect());
        assert_eq!(plan_pure(&f, &Weights::default()).len(), n as usize);
        let alloc = allocate_hoisted(&mut f, target);
        assert_eq!(alloc.spill_count, 0);
        let moved = (f.blocks[0].inst_range.clone())
            .filter(|&v| matches!(f.insts[v as usize], Inst::BinopI { lhs: 1, .. }))
            .count();
        assert_eq!(moved, register_share(target, FixedRegs::NONE));
    });
}

/// A register file's worth of values defined before the loops is read
/// twice per inner iteration, so the copies, read once, are what the
/// allocation spills: a copy of one instruction would be reloaded where
/// it stood and stays, while the last copy of a chain of three removes
/// the chain for its reload and moves.
#[test]
fn a_spilled_copy_moves_only_when_it_removes_more_than_its_reloads() {
    super::super::reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
        let target = Target::LinuxAarch64;
        let live = super::super::reg_alloc::usable_gpr_count(target, FixedRegs::NONE) as u32;
        let mut pre = vec![local(2), local(3), local(4)];
        pre.extend((0..live).map(|k| local(10 + i64::from(k))));
        let single = pre.len() as u32 + 2;
        let chain = single + 2;
        let mut body = vec![
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                rhs_imm: 8,
            },
            sink(single),
            mul(0, 1),
            Inst::BinopI {
                op: BinOp::Add,
                lhs: chain,
                rhs_imm: 3,
            },
            Inst::BinopI {
                op: BinOp::Xor,
                lhs: chain + 1,
                rhs_imm: 5,
            },
            sink(chain + 2),
        ];
        for _ in 0..2 {
            body.extend((0..live).map(|k| sink(3 + k)));
        }
        let mut f = nested_loops(pre, body);
        assert_eq!(plan_pure(&f, &Weights::default()).len(), 4);
        allocate_hoisted(&mut f, target);
        let in_pre = |pred: &dyn Fn(&Inst) -> bool| {
            (f.blocks[0].inst_range.clone()).any(|v| pred(&f.insts[v as usize]))
        };
        assert!(!in_pre(&|i| matches!(
            i,
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                ..
            }
        )));
        assert!(in_pre(&|i| matches!(
            i,
            Inst::BinopI { op: BinOp::Xor, .. }
        )));
    });
}

#[test]
fn invariant_mul_add_with_loop_local_imm_hoists() {
    let mut f = nested_loops(
        vec![local(2), local(3), local(4)],
        vec![
            Inst::Imm(0x68),
            Inst::MulAdd {
                a: 0,
                b: 5,
                c: 1,
                neg_product: false,
            },
            sink(6),
        ],
    );
    let hoists = plan_pure(&f, &Weights::default());
    assert_eq!(hoists.len(), 1);
    allocate_hoisted(&mut f, Target::LinuxAarch64);
    let in_pre = (f.blocks[0].inst_range.clone())
        .any(|v| matches!(f.insts[v as usize], Inst::MulAdd { .. }));
    assert!(in_pre, "loop-invariant MulAdd should hoist into preheader");
}

#[test]
fn invariant_mul_add_with_loop_local_imm_data_hoists() {
    let mut f = nested_loops(
        vec![local(2), local(3), local(4)],
        vec![
            Inst::ImmData(0x20),
            Inst::Imm(0x68),
            Inst::MulAdd {
                a: 0,
                b: 6,
                c: 5,
                neg_product: false,
            },
            sink(7),
        ],
    );
    f.extern_imm_data_refs.push((5, 42));
    let hoists = plan_pure(&f, &Weights::default());
    assert_eq!(hoists.len(), 1);
    allocate_hoisted(&mut f, Target::LinuxAarch64);
    let pre_ma = (f.blocks[0].inst_range.clone())
        .find(|&v| matches!(f.insts[v as usize], Inst::MulAdd { .. }))
        .expect("MulAdd over loop-local ImmData should hoist into preheader");
    let Inst::MulAdd { c, .. } = f.insts[pre_ma as usize] else {
        unreachable!()
    };
    assert!(matches!(f.insts[c as usize], Inst::ImmData(0x20)));
    assert!(f.extern_imm_data_refs.contains(&(c, 42)));
}

#[test]
fn x64_imm_cost_charges_exactly_the_movabs_constants() {
    use crate::badc_codegen::x86_64::encode::{Reg, emit_mov_r_imm64};
    for k in [
        1,
        -1,
        i64::from(i32::MIN),
        0x8000_0001,
        i64::from(u32::MAX),
        1 << 32,
        i64::MIN,
    ] {
        let mut code = super::super::code_buf::CodeBuf::default();
        emit_mov_r_imm64(&mut code, Reg::RAX, k);
        let movabs = code.len() == 10;
        assert_eq!(
            imm_cost(Target::LinuxX64, k),
            if movabs { 2 } else { 1 },
            "{k:#x}"
        );
    }
}

/// `do { old = *p; *p = old + 1; } while (old < 10); return old;`: the
/// promoted value's phi makes the single-block loop's back edge critical,
/// and `old`, live on the exit, would take the back edge's phi move. The
/// edge is split, and its block follows the latch.
#[test]
fn rmw_promotion_splits_the_critical_back_edge_it_makes() {
    let mut f = func_with(
        vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                rhs_imm: 1,
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 2,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 1,
                rhs_imm: 10,
            },
        ],
        vec![
            block(0..1, Terminator::Jmp(1)),
            block(
                1..5,
                Terminator::Bnz {
                    cond: 4,
                    target: 1,
                    fall_through: 2,
                },
            ),
            block(5..5, Terminator::Return(Some(1))),
        ],
    );
    f.n_params = 1;
    f.edges_split = true;
    let skip = alloc::collections::BTreeSet::new();
    let weights = Weights::default();
    let plans = plan_rmw(
        &f,
        Target::LinuxAarch64,
        FixedRegs::NONE,
        &[],
        None,
        &weights,
        &skip,
    );
    assert_eq!(plans.len(), 1, "one read-modify-write loop");
    let (phis, _) = apply_rmw_loop(&mut f, &plans[0]);
    assert!(!phis.is_empty(), "the location is promoted");
    assert_eq!(crate::badc_codegen::ssa::verify::check(&f), Ok(()));
    let latch = (f.blocks.iter())
        .position(|b| matches!(b.terminator, Terminator::Bnz { .. }))
        .expect("the latch");
    let Terminator::Bnz { target, .. } = f.blocks[latch].terminator else {
        unreachable!()
    };
    assert_eq!(
        target as usize,
        latch + 1,
        "the back edge's block follows the latch"
    );
    assert_eq!(
        f.blocks[latch + 1].terminator,
        Terminator::Jmp(latch as BlockId)
    );
}
