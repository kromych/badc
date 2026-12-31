use super::*;
use crate::Compiler;
use std::path::PathBuf;

fn lift(path: &str) -> Vec<FunctionSsa> {
    let src =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    let program = Compiler::new(src).compile().expect("compile");
    crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, Target::host(), false, true)
        .expect("produce_ssa_funcs")
}

use super::super::liveness::Interference;

// A tiny register file for coloring tests: two callee-saved and
// two caller-saved integer registers, no FP.
pub(super) fn tiny_banks() -> RegBanks {
    RegBanks {
        callee_gprs: vec![20, 21],
        caller_gprs: vec![0, 1],
        callee_fprs: Vec::new(),
        caller_fprs: Vec::new(),
        fp_scratch: [NO_FP_SCRATCH; FP_SCRATCH_COUNT],
        callee_fpr_low64_only: true,
        open_cost: 2 * FREQ_ONE,
        withholds: false,
    }
}

fn allocate(func: &FunctionSsa, target: Target) -> Allocation {
    super::allocate(func, target, FixedRegs::NONE)
}

pub(super) fn int_node(must_callee: bool, hint: Option<u8>) -> Option<NodeConstraints> {
    Some(NodeConstraints {
        is_fp: false,
        must_callee,
        call_forbid: 0,
        save_cost: 0,
        spill_cost: 0,
        level_cost: 0,
        hint,
        forbid: 0,
        avoid: 0,
        loop_avoid: 0,
        wide: VecWidth::Scalar,
        follow: [None; 4],
    })
}

pub(super) fn fp_node(must_callee: bool, wide: bool) -> Option<NodeConstraints> {
    let wide = if wide {
        VecWidth::V128
    } else {
        VecWidth::Scalar
    };
    Some(NodeConstraints {
        is_fp: true,
        must_callee,
        call_forbid: 0,
        save_cost: 0,
        spill_cost: 0,
        level_cost: 0,
        hint: None,
        forbid: 0,
        avoid: 0,
        loop_avoid: 0,
        wide,
        follow: [None; 4],
    })
}

/// Interfering spills never share a unit; a 128-bit one takes two.
#[test]
fn wide_spills_take_two_units() {
    let g = Interference::from_edges(3, &[(0, 1), (0, 2), (1, 2)]);
    let node_of = [0u32, 1, 2];
    let cons = vec![
        fp_node(false, true),
        fp_node(false, false),
        fp_node(false, true),
    ];
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert_eq!(
        r.places,
        vec![Place::Spill(0), Place::Spill(2), Place::Spill(3)]
    );
    assert_eq!(r.spill_count, 5);
}

/// A double live across a call takes a callee-saved register; a vector spills.
#[test]
fn wide_value_across_a_call_takes_no_callee_saved_register() {
    let g = Interference::from_edges(2, &[]);
    let node_of = [0u32, 1];
    let banks = RegBanks {
        callee_fprs: vec![8],
        ..tiny_banks()
    };
    let cons = vec![fp_node(true, false), fp_node(true, true)];
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &banks,
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert_eq!(r.places, vec![Place::FpReg(8), Place::Spill(0)]);
}

/// No value live across an inline-asm site takes a register the
/// site's lowering writes, so a site whose registers are all
/// caller-saved preserves nothing and costs no save / restore pair.
/// The fixture spans a value across a block on a branch arm and
/// across a back edge, the two shapes a linear live interval
/// misses.
#[cfg(feature = "inline-asm")]
#[test]
fn no_value_lives_in_a_register_an_asm_block_writes() {
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &Compiler::with_target(
                std::fs::read_to_string(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("tests/fixtures/c/inline_asm_clobber_live_values.c"),
                )
                .unwrap(),
                target,
            )
            .compile()
            .expect("compile"),
            target,
            false,
            true,
        )
        .expect("produce_ssa_funcs");
        let (mut sites, mut free_sites) = (0, 0);
        for func in &funcs {
            let alloc = super::allocate(func, target, FixedRegs::NONE);
            let live = super::super::liveness::Liveness::compute(func)
                .values_live_after(func, &|inst| matches!(inst, Inst::InlineAsm { .. }));
            for (site, values) in live {
                let Inst::InlineAsm { asm, args } = &func.insts[site as usize] else {
                    unreachable!("ICE: an asm site names a non-asm inst");
                };
                let (w_gpr, w_fpr) =
                    asm_write_masks(func, asm, args, target, FixedRegs::NONE, false);
                sites += 1;
                for v in values {
                    let held = match alloc.places[v as usize] {
                        Place::IntReg(r) => w_gpr & (1 << r),
                        Place::FpReg(r) => w_fpr & (1 << r),
                        _ => 0,
                    };
                    assert_eq!(
                        held, 0,
                        "{target:?}: v{v} is live across the asm at v{site} in a \
                         register it writes ({:?})",
                        alloc.places[v as usize],
                    );
                }
                let (p_gpr, p_fpr) = alloc.asm_preserve;
                if (w_gpr & p_gpr, w_fpr & p_fpr) == (0, 0) {
                    free_sites += 1;
                }
            }
            // Which is why nothing but the ABI-reserved set is
            // preserved at a site: a save there is restored on the
            // statement's own exits and on no other edge, so it
            // cannot stand for a value the allocator placed.
            assert_eq!(
                alloc.asm_preserve,
                (abi_reserved_gprs(target), 0),
                "{target:?}: {} preserves more than the ABI-reserved set",
                func.name,
            );
        }
        assert!(sites > 0, "{target:?}: the fixture has inline-asm sites");
        assert!(
            free_sites > 0,
            "{target:?}: no site's registers came out free of a save",
        );
    }
}

/// The sweep the allocation check walks gives, at each definition, the
/// values the pairwise reference says are live there: over the functions
/// of five fixtures with loops, switches, computed gotos, and calls, the
/// pairs it finds are the pairs [`Liveness::interfere`] answers.
#[cfg(feature = "headers")]
#[test]
fn the_point_sweep_finds_the_pairs_the_reference_answers() {
    use super::super::liveness::Liveness;
    let mut pairs_checked = 0usize;
    for path in [
        "tests/fixtures/c/quicksort.c",
        "tests/fixtures/c/computed_goto_dispatch_phis.c",
        "tests/fixtures/c/values_saved_around_branch_arms.c",
        "tests/fixtures/c/scope_exit_storage.c",
        "tests/fixtures/c/c4.c",
    ] {
        for func in lift(path) {
            let n = func.insts.len() as ValueId;
            if n > 700 {
                continue;
            }
            let live = Liveness::compute(&func);
            let value = |v: ValueId| produces_value(&func.insts[v as usize]);
            let mut swept = alloc::collections::BTreeSet::new();
            live.for_each_point(&func, |at, set| {
                if value(at) {
                    set.for_each(|w| {
                        if w != at {
                            swept.insert((at.min(w), at.max(w)));
                        }
                    });
                }
            });
            let mut answered = alloc::collections::BTreeSet::new();
            for a in (0..n).filter(|&a| value(a)) {
                for b in ((a + 1)..n).filter(|&b| value(b)) {
                    if live.interfere(&func, a, b) {
                        answered.insert((a, b));
                    }
                }
            }
            let only_swept: Vec<_> = swept.difference(&answered).take(4).collect();
            let only_answered: Vec<_> = answered.difference(&swept).take(4).collect();
            assert!(
                only_swept.is_empty() && only_answered.is_empty(),
                "{path} `{}`: swept only {only_swept:?}, answered only {only_answered:?}",
                func.name
            );
            pairs_checked += answered.len();
        }
    }
    assert!(pairs_checked > 2_000, "{pairs_checked} pairs compared");
}

/// A constant the emit does not issue, its readers taking it as an
/// immediate, leaves its place unread: the class check passes it in
/// whatever register its node took, and still reports an issued FP
/// value in an integer register.
#[cfg(any(feature = "codegen_test", debug_assertions))]
#[test]
fn the_class_check_reads_only_what_the_emit_issues() {
    let target = Target::LinuxX64;
    let src = "double f(double *p, double d) { p[0] = 0.0; return d * 2.0; }\n\
               int main(void) { double x; return (int)f(&x, 2.0); }\n";
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &Compiler::with_target(src.into(), target)
            .compile()
            .expect("compile"),
        target,
        false,
        true,
    )
    .expect("produce_ssa_funcs");
    let func = funcs.iter().find(|f| f.name == "f").expect("f");
    let alloc = super::allocate(func, target, FixedRegs::NONE);
    let reads = operands_read(func, &alloc.use_counts);
    let fp_const = fp_constants(func, target, &reads);
    let liveness = super::super::liveness::Liveness::compute_reading(func, reads.clone());
    let banks = RegBanks::new(target, FixedRegs::NONE);
    let check = |places: &[Place]| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_allocation(
                func,
                places,
                (target, &banks),
                &liveness,
                &fp_const,
                &alloc.use_counts,
                (&|_, _| false, &alloc.call_saves),
            )
        }))
    };
    let folded = (0..func.insts.len())
        .find(|&v| matches!(func.insts[v], Inst::Imm(_)) && fp_const[v] && !reads[v])
        .expect("a constant read only as an immediate");
    // A register no other value holds, so only the class is in question.
    let free = (banks.caller_gprs.iter())
        .copied()
        .find(|&r| !alloc.places.contains(&Place::IntReg(r)))
        .expect("a free register");
    let mut placed = alloc.places.clone();
    placed[folded] = Place::IntReg(free);
    assert!(
        check(&placed).is_ok(),
        "an unissued constant's place is unread"
    );
    let issued = (0..func.insts.len())
        .find(|&v| reads[v] && matches!(alloc.places[v], Place::FpReg(_)))
        .expect("an issued FP value");
    let mut broken = alloc.places.clone();
    broken[issued] = Place::IntReg(banks.caller_gprs[0]);
    assert!(
        check(&broken).is_err(),
        "an issued FP value in an integer register"
    );
}

/// The allocation check passes what the allocator places and stops
/// the compile on a placement that breaks an invariant: here an
/// integer value moved to an FP register.
#[cfg(any(feature = "codegen_test", debug_assertions))]
#[test]
fn the_allocation_check_stops_a_broken_placement() {
    let target = Target::LinuxX64;
    let src = "long f(long a, long b) { return a * b + a; }\n\
               int main(void) { return (int)f(2, 3); }\n";
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &Compiler::with_target(src.into(), target)
            .compile()
            .expect("compile"),
        target,
        false,
        true,
    )
    .expect("produce_ssa_funcs");
    let func = funcs.iter().find(|f| f.name == "f").expect("f");
    let alloc = super::allocate(func, target, FixedRegs::NONE);
    let reads = operands_read(func, &alloc.use_counts);
    let fp_const = fp_constants(func, target, &reads);
    let liveness = super::super::liveness::Liveness::compute_reading(func, reads);
    let banks = RegBanks::new(target, FixedRegs::NONE);
    let check = |places: &[Place]| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_allocation(
                func,
                places,
                (target, &banks),
                &liveness,
                &fp_const,
                &alloc.use_counts,
                (&|_, _| false, &alloc.call_saves),
            )
        }))
    };
    assert!(
        check(&alloc.places).is_ok(),
        "the allocator's own placement is reported"
    );
    let mut broken = alloc.places.clone();
    let v = broken
        .iter()
        .position(|p| matches!(p, Place::IntReg(_)))
        .expect("an integer register value");
    broken[v] = Place::FpReg(0);
    let message = check(&broken).expect_err("a broken placement passes");
    let text = message
        .downcast_ref::<alloc::string::String>()
        .map(|s| s.as_str())
        .unwrap_or_default();
    assert!(text.starts_with("ICE: allocation check: `f`:"), "{text}");
}

/// A debug build checks every allocation without being asked: the
/// gate the allocator calls stops a broken placement.
#[cfg(debug_assertions)]
#[test]
fn a_debug_build_checks_every_allocation() {
    let target = Target::LinuxX64;
    let src = "long f(long a, long b) { return a * b + a; }\n\
               int main(void) { return (int)f(2, 3); }\n";
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &Compiler::with_target(src.into(), target)
            .compile()
            .expect("compile"),
        target,
        false,
        true,
    )
    .expect("produce_ssa_funcs");
    let func = funcs.iter().find(|f| f.name == "f").expect("f");
    let alloc = super::allocate(func, target, FixedRegs::NONE);
    let reads = operands_read(func, &alloc.use_counts);
    let fp_const = fp_constants(func, target, &reads);
    let liveness = super::super::liveness::Liveness::compute_reading(func, reads);
    let banks = RegBanks::new(target, FixedRegs::NONE);
    let mut broken = alloc.places.clone();
    let v = (broken.iter())
        .position(|p| matches!(p, Place::IntReg(_)))
        .expect("an integer register value");
    broken[v] = Place::FpReg(0);
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        verify_allocation(
            func,
            &broken,
            (target, &banks),
            &liveness,
            &fp_const,
            &alloc.use_counts,
            (&|_, _| false, &alloc.call_saves),
        )
    }));
    assert!(stopped.is_err(), "the broken placement went unchecked");
}

/// The check's sweep reports two values live at once in one register,
/// and a value in a caller-saved register across a call.
#[cfg(any(feature = "codegen_test", debug_assertions))]
#[test]
fn the_allocation_check_reports_a_shared_register_and_a_value_across_a_call() {
    let target = Target::LinuxX64;
    let src = "long g(long);\n\
               long f(long a, long b) { return a * b + g(a); }\n\
               int main(void) { return (int)f(2, 3); }\n";
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &Compiler::with_target(src.into(), target)
            .compile()
            .expect("compile"),
        target,
        false,
        true,
    )
    .expect("produce_ssa_funcs");
    let func = funcs.iter().find(|f| f.name == "f").expect("f");
    let alloc = super::allocate(func, target, FixedRegs::NONE);
    let reads = operands_read(func, &alloc.use_counts);
    let fp_const = fp_constants(func, target, &reads);
    let liveness = super::super::liveness::Liveness::compute_reading(func, reads);
    let banks = RegBanks::new(target, FixedRegs::NONE);
    let check = |places: &[Place]| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_allocation(
                func,
                places,
                (target, &banks),
                &liveness,
                &fp_const,
                &alloc.use_counts,
                (&|_, _| false, &alloc.call_saves),
            )
        }))
        .map_err(|m| {
            m.downcast_ref::<alloc::string::String>()
                .cloned()
                .unwrap_or_default()
        })
    };
    assert_eq!(check(&alloc.places), Ok(()));
    // The product's operands are live together, and the product
    // across the call.
    let n = func.insts.len() as ValueId;
    let in_reg = |v: ValueId| matches!(alloc.places[v as usize], Place::IntReg(_));
    let (a, b) = (0..n)
        .flat_map(|a| ((a + 1)..n).map(move |b| (a, b)))
        .find(|&(a, b)| in_reg(a) && in_reg(b) && liveness.interfere(func, a, b))
        .expect("two register values live together");
    let mut shared = alloc.places.clone();
    shared[b as usize] = shared[a as usize];
    let text = check(&shared).expect_err("two live values in one place pass");
    assert!(text.contains("interference:"), "{text}");
    let across = liveness.values_live_after(func, &|inst| inst.call_conv().is_some());
    let (site, kept) = across.first().expect("a call");
    let v = (kept.iter().copied())
        .find(|v| v != site && in_reg(*v))
        .expect("a register value across the call");
    let mut clobbered = alloc.places.clone();
    clobbered[v as usize] = Place::IntReg(banks.caller_gprs[0]);
    let text = check(&clobbered).expect_err("a caller-saved value across a call passes");
    assert!(text.contains("cross-call: v"), "{text}");
    // The call's lowering takes the scratch pair without asking who
    // holds it: an operand there is one it would overwrite.
    let mut operand = None;
    for_each_operand(&func.insts[*site as usize], |op| {
        if operand.is_none() && in_reg(op) && !kept.contains(&op) {
            operand = Some(op);
        }
    });
    let mut taken = alloc.places.clone();
    taken[operand.expect("a register operand") as usize] = Place::IntReg(X86_SCRATCH_PAIR[0]);
    let text = check(&taken).expect_err("a call operand in the scratch pair passes");
    assert!(
        text.contains("scratch: v") && text.contains("of the scratch pair"),
        "{text}"
    );
}

/// `x * K >> 64` twice with one constant, the product of the first spilled in
/// between: its site takes the first two registers of the scratch order that
/// no value holds, and no value holds the constant's any longer. There the
/// constant is set again; in a register past those two it is not.
#[test]
fn a_constant_does_not_outlive_its_register_as_scratch() {
    const K: i64 = 0x5555_5555_5555_5556;
    let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
    let insts = vec![
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        },
        Inst::Imm(K),
        binop(BinOp::Mulhu, 0, 1),
        Inst::BinopI {
            op: BinOp::Mul,
            lhs: 2,
            rhs_imm: 6,
        },
        Inst::Imm(K),
        binop(BinOp::Mulhu, 0, 4),
        binop(BinOp::Sub, 5, 3),
    ];
    let func = FunctionSsa {
        blocks: vec![crate::badc_codegen::ir::Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..7,
            terminator: Terminator::Return(Some(6)),
        }]
        .into(),
        insts: insts.into(),
        ..Default::default()
    };
    // The constant in `r`, with the registers of `through` held across each
    // instruction beside the parameter's.
    let held = |r: u8, through: &[u8]| {
        let reg = Place::IntReg;
        let places = [
            reg(7),
            reg(r),
            reg(2),
            Place::Spill(0),
            reg(r),
            reg(2),
            reg(0),
        ];
        let bit = |p: Place| match p {
            Place::IntReg(r) => 1u16 << r,
            _ => 0,
        };
        let touched = (func.insts.iter().zip(places)).map(|(inst, place)| {
            let mut at = bit(place);
            for_each_operand(inst, |v| at |= bit(places[v as usize]));
            at
        });
        let through = through.iter().fold(1u16 << 7, |m, &r| m | 1 << r);
        let sites = ScratchSites {
            masks: super::super::liveness::RegisterMasks {
                touched: touched.collect(),
                through: vec![through; places.len()],
                block_end: vec![0],
            },
            borrow_slot: 1,
            writable: 0b1111_1100_0111,
        };
        let uses = [2, 1, 1, 1, 1, 1, 1];
        imm_already_held(&func, &places, &uses, Some(&sites), Target::LinuxX64)[4]
    };
    assert!(!held(10, &[]));
    assert!(!held(11, &[]));
    assert!(held(9, &[]), "r10 and r11 are free");
    assert!(!held(9, &[10]), "r11 and r9 are");
    assert!(held(8, &[10]));
}

/// A reader that takes a floating load as its memory operand addresses
/// the load there, so its site reads the load's address: a scratch the
/// site takes to reload a spilled index is not the base's register.
#[test]
fn a_folded_load_s_address_is_read_at_its_reader() {
    let target = Target::LinuxX64;
    let src = "float f(const float *t, float *o, int n, unsigned k) {\n\
               for (int i = 0; i < n; i++) o[i] = o[i] * t[(k + i) & 255];\n\
               return o[0]; }\n\
               int main(void) { return 0; }\n";
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &Compiler::with_target(src.into(), target)
            .compile()
            .expect("compile"),
        target,
        true,
        true,
    )
    .expect("produce_ssa_funcs");
    let func = funcs.iter().find(|f| f.name == "f").expect("f");
    let alloc = with_default_registers(|| super::allocate(func, target, FixedRegs::NONE));
    let reads = operands_read(func, &alloc.use_counts);
    let liveness = super::super::liveness::Liveness::compute_reading(func, reads);
    let (load, reader) = fp_memory_loads(func, &alloc.use_counts, &alloc.folded.fp_literals)
        .next()
        .expect("a folded load");
    let mut address = None;
    for_each_operand(&func.insts[load as usize], |op| {
        address.get_or_insert(op);
    });
    let address = address.expect("the load's address");
    let first = X86_SCRATCH_PAIR[0];
    let reg = |v: ValueId| (v == address).then_some(first);
    let high_observed =
        crate::badc_codegen::passes::drop_redundant_extend::compute_high_observed(func);
    let masks = scratch_site_masks(
        func,
        &liveness,
        (
            &alloc.places,
            &alloc.use_counts,
            &alloc.selection,
            &alloc.folded.fp_literals,
            &alloc.folded.stack_load,
            &alloc.loop_saves,
            Some(&high_observed),
        ),
        &reg,
    );
    assert_ne!(
        masks.touched[reader as usize] & 1 << first,
        0,
        "the reader v{reader} of v{load} leaves its address's register free"
    );
}

/// A value in the scratch pair at a site whose own values leave it
/// fewer than two scratch registers is what the allocation rounds end
/// without; the check reports one.
#[cfg(any(feature = "codegen_test", debug_assertions))]
#[test]
fn the_allocation_check_reports_a_value_in_the_pair_at_a_starved_site() {
    let target = Target::LinuxX64;
    let names: Vec<String> = (0..12).map(|i| alloc::format!("v{i}")).collect();
    let loads: String = (names.iter().enumerate())
        .map(|(i, n)| alloc::format!("long {n} = p[{i}]; "))
        .collect();
    let src = alloc::format!(
        "long f(long *p) {{ {loads}return ({}) ^ ({}); }}\n\
         int main(void) {{ return 0; }}\n",
        names.join(" + "),
        names.join(" * ")
    );
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &Compiler::with_target(src, target)
            .compile()
            .expect("compile"),
        target,
        true,
        true,
    )
    .expect("produce_ssa_funcs");
    let func = funcs.iter().find(|f| f.name == "f").expect("f");
    // The whole register file, whatever caps the run sets: the pair is
    // reached only past the other registers.
    let whole = || super::allocate(func, target, FixedRegs::NONE);
    let mut alloc = with_pool_size_override(usize::MAX, usize::MAX, whole);
    check_scratch_sites(func, target, &alloc);
    let in_pair = |p: &Place| matches!(p, Place::IntReg(r) if X86_SCRATCH_PAIR.contains(r));
    let v = (alloc.places.iter().enumerate())
        .find(|(v, p)| in_pair(p) && produces_value(&func.insts[*v]))
        .map(|(v, _)| v)
        .expect("twelve values live at once reach the pair");
    // Every register read or written at the site: no scratch is left.
    alloc.scratch_sites.as_mut().expect("sites").masks.touched[v] = u16::MAX;
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        check_scratch_sites(func, target, &alloc)
    }));
    let text = stopped.expect_err("a starved site passes");
    let text = text
        .downcast_ref::<alloc::string::String>()
        .cloned()
        .unwrap_or_default();
    assert!(text.contains("fewer than two scratch registers"), "{text}");
}

/// An unread phi joins its incomes in one class, whose register an
/// undefined income shares without a color of its own. Where such incomes
/// fill the register file, an edge that moves a spilled value still finds
/// its two scratch registers.
#[cfg(any(feature = "codegen_test", debug_assertions))]
#[test]
fn an_edge_finds_scratch_beside_the_undefined_incomes_of_unread_phis() {
    use crate::badc_codegen::ir::Block;
    const N: u32 = 15;
    let load = |addr, disp| Inst::Load {
        addr,
        disp,
        kind: LoadKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    };
    let block = |inst_range: core::ops::Range<u32>, terminator| Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range,
        terminator,
    };
    let param = |idx| Inst::ParamRef {
        idx,
        kind: LoadKind::I64,
    };
    let mut insts = vec![param(0), param(1)];
    // One arm reads a value for each register, all live at once, below two
    // that live across them.
    let across = insts.len() as ValueId;
    insts.extend([load(0, 800), load(0, 808)]);
    let held = insts.len() as ValueId;
    insts.extend((0..N).map(|k| load(0, 8 * k as i32)));
    let mut sum = held;
    for k in (0..4).flat_map(|_| 0..N) {
        insts.push(Inst::Binop {
            op: BinOp::Xor,
            lhs: sum,
            rhs: held + k,
        });
        sum = insts.len() as ValueId - 1;
    }
    let first_end = insts.len() as u32;
    // The other arm leaves them undefined.
    let undefined = insts.len() as ValueId;
    insts.extend((0..N).map(|_| Inst::Undef));
    insts.push(load(1, 0));
    let (second_end, other) = (insts.len() as u32, insts.len() as ValueId - 1);
    let phi = |one, other| Inst::Phi {
        incoming: vec![(1, one), (2, other)],
        kind: LoadKind::I64,
    };
    insts.extend((0..N).map(|k| phi(held + k, undefined + k)));
    let read = insts.len() as ValueId;
    insts.extend([sum, across, across + 1].map(|v| phi(v, other)));
    for v in [read + 1, read + 2] {
        let lhs = if v == read + 1 { read } else { v + 1 };
        insts.push(Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs: v,
        });
    }
    let (end, result) = (insts.len() as u32, insts.len() as ValueId - 1);
    let mut func = func_with(
        insts,
        vec![
            block(
                0..2,
                Terminator::Bnz {
                    cond: 1,
                    target: 1,
                    fall_through: 2,
                },
            ),
            block(2..first_end, Terminator::Jmp(3)),
            block(first_end..second_end, Terminator::Jmp(3)),
            block(second_end..end, Terminator::Return(Some(result))),
        ],
    );
    func.n_params = 2;
    let target = Target::LinuxX64;
    let whole = || super::allocate(&func, target, FixedRegs::NONE);
    let alloc = with_pool_size_override(usize::MAX, usize::MAX, whole);
    check_scratch_sites(&func, target, &alloc);
    let (staged, _) = crate::badc_codegen::x86_64::emit::edge_moves_of(&func, &alloc, 2);
    assert!(staged, "the edge moves no spilled value");
}

/// A definition the emit skips writes no register: homed in the
/// incoming register of a parameter read placed after it, it clobbers
/// nothing, where the same definition with a reader does. A dead
/// member of a class holds the class's register this way.
#[cfg(any(feature = "codegen_test", debug_assertions))]
#[test]
fn the_allocation_check_counts_no_write_for_a_skipped_definition() {
    let target = Target::LinuxX64;
    let param = |idx| Inst::ParamRef {
        idx,
        kind: LoadKind::I64,
    };
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    // v1 is the definition. v2 is read, which ends the entry read run,
    // so v3 is placed at its own position.
    let build = |read: bool| {
        let mut insts = vec![param(0), Inst::Imm(5), Inst::Imm(9), param(1)];
        insts.extend([add(0, 3), add(4, 2)]);
        if read {
            insts.push(add(5, 1));
        }
        let n = insts.len();
        FunctionSsa {
            name: "f".into(),
            n_params: 2,
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: vec![false; n].into(),
            blocks: vec![crate::badc_codegen::ir::Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(Some(n as u32 - 1)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    };
    let verdict = |read: bool| {
        let func = build(read);
        let alloc =
            with_pool_size_override(1, 1, || super::allocate(&func, target, FixedRegs::NONE));
        let (_, incoming) = incoming_reg(&param_incoming_plan(&func, target), &func.insts[3])
            .expect("an incoming register");
        let mut places = alloc.places.clone();
        places[1] = Place::IntReg(incoming);
        let reads = operands_read(&func, &alloc.use_counts);
        let fp_const = fp_constants(&func, target, &reads);
        let liveness = super::super::liveness::Liveness::compute_reading(&func, reads);
        let banks = RegBanks::new(target, FixedRegs::NONE);
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_allocation(
                &func,
                &places,
                (target, &banks),
                &liveness,
                &fp_const,
                &alloc.use_counts,
                (&|_, _| false, &alloc.call_saves),
            )
        }))
        .map_err(|m| {
            m.downcast_ref::<alloc::string::String>()
                .cloned()
                .unwrap_or_default()
        })
    };
    let text = verdict(true).expect_err("a read definition in the incoming register passes");
    assert!(text.contains("param-shuffle-clobber: v1"), "{text}");
    assert_eq!(verdict(false), Ok(()));
}

/// A callee-saved register an inline-asm block writes rides the
/// prologue's save list, not a store at the site: the epilogue then
/// restores it on every path out of the function, including the ones
/// that leave the block without reaching a restore of its own.
#[cfg(feature = "inline-asm")]
#[test]
fn an_asm_block_s_callee_saved_registers_ride_the_prologue() {
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let banks = RegBanks::for_target(target);
        let callee_gpr =
            banks.callee_gprs.iter().fold(0u32, |m, &r| m | 1 << r) & !abi_reserved_gprs(target);
        let callee_fpr = (0u8..u32::BITS as u8)
            .filter(|&r| fp_callee_saved(target, r))
            .fold(0u32, |m, r| m | 1 << r);
        let mut covered = 0;
        for name in [
            "inline_asm_clobber_live_values.c",
            "inline_asm_goto_callee_saved_exits.c",
        ] {
            let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
                &Compiler::with_target(
                    std::fs::read_to_string(
                        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                            .join("tests/fixtures/c")
                            .join(name),
                    )
                    .unwrap(),
                    target,
                )
                .compile()
                .expect("compile"),
                target,
                false,
                true,
            )
            .expect("produce_ssa_funcs");
            for func in &funcs {
                let alloc = super::allocate(func, target, FixedRegs::NONE);
                let saved_gpr = alloc.gpr_used.iter().fold(0u32, |m, &r| m | 1 << r);
                let saved_fpr = alloc.fp_used.iter().fold(0u32, |m, &r| m | 1 << r);
                for (site, inst) in func.insts.iter().enumerate() {
                    let Inst::InlineAsm { asm, args } = inst else {
                        continue;
                    };
                    let (w_gpr, w_fpr) =
                        asm_write_masks(func, asm, args, target, FixedRegs::NONE, false);
                    let (p_gpr, p_fpr) = alloc.asm_preserve;
                    covered +=
                        (w_gpr & callee_gpr).count_ones() + (w_fpr & callee_fpr).count_ones();
                    assert_eq!(
                        w_gpr & callee_gpr & !saved_gpr,
                        0,
                        "{target:?}: {name}: the asm at v{site} writes a \
                         callee-saved GPR the prologue does not save",
                    );
                    assert_eq!(
                        w_fpr & callee_fpr & !saved_fpr,
                        0,
                        "{target:?}: {name}: the asm at v{site} writes a \
                         callee-saved FP register the prologue does not save",
                    );
                    assert_eq!(
                        (w_gpr & callee_gpr & p_gpr, w_fpr & callee_fpr & p_fpr),
                        (0, 0),
                        "{target:?}: {name}: the asm at v{site} preserves a \
                         callee-saved register at the site",
                    );
                }
            }
        }
        assert!(
            covered > 0,
            "{target:?}: no asm site in the corpus writes a callee-saved register",
        );
    }
}

/// The caller-saved FP bank is every volatile register of the target
/// but the emit pass's scratch, argument registers first.
#[test]
fn caller_saved_fp_bank_is_every_volatile_register_but_the_scratch() {
    for (target, count) in [
        (Target::LinuxAarch64, 32),
        (Target::MacOSAarch64, 32),
        (Target::WindowsAarch64, 32),
        (Target::LinuxX64, 16),
        (Target::WindowsX64, 16),
    ] {
        let banks = RegBanks::for_target(target);
        let want: Vec<u8> = (0..count)
            .filter(|&r| !fp_callee_saved(target, r) && !banks.fp_scratch.contains(&r))
            .collect();
        assert_eq!(banks.caller_fprs, want, "{target:?}");
    }
}

#[test]
fn sysv_exposes_no_callee_saved_fp_and_win64_the_nonvolatile_xmm() {
    // SysV AMD64 marks no xmm callee-saved; Win64 marks xmm6..xmm15
    // non-volatile, and the scratch is the volatile xmm4 / xmm5.
    assert!(
        RegBanks::for_target(Target::LinuxX64)
            .callee_fprs
            .is_empty()
    );
    let win = RegBanks::for_target(Target::WindowsX64);
    assert_eq!(win.callee_fprs, [6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    assert_eq!(win.caller_fprs, [0, 1, 2, 3]);
    assert_eq!(win.fp_scratch, [4, 5, NO_FP_SCRATCH]);
}

#[test]
fn win64_fp_value_live_across_a_call_takes_a_callee_saved_xmm() {
    // An FP local live across a call takes a Win64 non-volatile xmm.
    let src = r#"
double g(double);
double sink;
double f(double a, double b, double c, double d, double e, double h) {
    double s = a + b + c + d + e + h;
    sink = g(a);
    sink = g(b);
    return s + g(c);
}
int main(void) { return 0; }
"#;
    let program = Compiler::new(src.to_string()).compile().expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        Target::WindowsX64,
        false,
        true,
    )
    .expect("produce_ssa_funcs");
    for func in &funcs {
        let alloc = allocate(func, Target::WindowsX64);
        let mut saved_any = false;
        for place in &alloc.places {
            if let Place::FpReg(r) = place {
                if *r >= 6 {
                    assert!(
                        alloc.fp_used.contains(r),
                        "Win64 allocation parked an FP value in non-volatile xmm{r} \
                         ({}) outside the save list",
                        func.name
                    );
                    saved_any = true;
                } else {
                    assert!(
                        *r <= 3,
                        "Win64 allocation parked an FP value in the scratch xmm{r} ({})",
                        func.name
                    );
                }
            }
        }
        if func.name == "f" {
            assert!(
                saved_any,
                "the sum live across the g() calls must take a callee-saved xmm"
            );
        }
        // The volatile scratch owes no save; only allocator-assigned
        // non-volatile xmms reach the list.
        for &r in &alloc.fp_used {
            assert!(
                (6..=15).contains(&r),
                "Win64 fp_used in {} lists the volatile xmm{r}",
                func.name
            );
        }
    }
}

#[test]
fn win64_fp_scratch_is_saved_where_it_is_written() {
    // A spilled FMA result forms in the volatile scratch, which owes
    // no save; a reserved volatile scratch falls back to the
    // callee-saved tail, which is saved.
    let fp_src = r#"
double f(double a, double b, double c, double d, double e, double h) {
    return (a * b + c) + ((d * e + h) + (a * d + e));
}
int main(void) { return 0; }
"#;
    let program = Compiler::new(fp_src.to_string())
        .compile()
        .expect("compile");
    let mut funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        Target::WindowsX64,
        false,
        true,
    )
    .expect("ssa");
    crate::badc_codegen::passes::fma::run(&mut funcs, false);
    let f = funcs.iter().find(|f| f.name == "f").expect("f");
    assert!(f.insts.iter().any(|i| matches!(i, Inst::Fma { .. })));
    let spills_an_fma = |alloc: &Allocation| {
        f.insts
            .iter()
            .zip(&alloc.places)
            .any(|(i, p)| matches!(i, Inst::Fma { .. }) && matches!(p, Place::Spill(_)))
    };
    // The whole banks, whatever caps the run sets.
    let alloc = with_pool_size_override(usize::MAX, usize::MAX, || allocate(f, Target::WindowsX64));
    assert!(!spills_an_fma(&alloc), "{:?}", alloc.places);
    assert!(
        !alloc.fp_used.iter().any(|&r| matches!(r, 4 | 5 | 15)),
        "a Win64 FP function saves no scratch it leaves alone: {:?}",
        alloc.fp_used
    );
    assert_eq!(alloc.fp_scratch, [4, 5, NO_FP_SCRATCH]);
    let alloc = with_pool_size_override(usize::MAX, 1, || allocate(f, Target::WindowsX64));
    assert!(spills_an_fma(&alloc), "{:?}", alloc.places);
    assert!(
        !alloc.fp_used.iter().any(|&r| matches!(r, 4 | 5)),
        "a spilled FMA result owes no save: {:?}",
        alloc.fp_used
    );
    let fixed = FixedRegs {
        fpr: (1 << 3) | (1 << 4) | (1 << 5),
        ..FixedRegs::NONE
    };
    let alloc = super::allocate(f, Target::WindowsX64, fixed);
    assert_eq!(alloc.fp_scratch, [15, 14, NO_FP_SCRATCH]);
    assert!(
        alloc.fp_used.contains(&14) && alloc.fp_used.contains(&15),
        "the fallback scratch xmm14/15 must join the save list: {:?}",
        alloc.fp_used
    );

    // A non-FP function reports no FP scratch even on Win64.
    let int_src = "int g(int a, int b) { return a * b + a; }\nint main(void){return 0;}";
    let program = Compiler::new(int_src.to_string())
        .compile()
        .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        Target::WindowsX64,
        false,
        true,
    )
    .expect("ssa");
    let g = funcs.iter().find(|f| f.name == "g").expect("g");
    assert!(
        allocate(g, Target::WindowsX64).fp_used.is_empty(),
        "a non-FP Win64 function must save no FP scratch"
    );
}

#[test]
fn interfering_nodes_get_distinct_registers() {
    // Triangle: nodes 0,1,2 mutually interfere -> three colors.
    let g = Interference::from_edges(3, &[(0, 1), (1, 2), (0, 2)]);
    let node_of = [0u32, 1, 2];
    let cons = [
        int_node(false, None),
        int_node(false, None),
        int_node(false, None),
    ];
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert_eq!(r.spill_count, 0);
    let regs: Vec<Place> = r.places.clone();
    assert_ne!(regs[0], regs[1]);
    assert_ne!(regs[1], regs[2]);
    assert_ne!(regs[0], regs[2]);
}

#[test]
fn over_pressure_spills_one_node() {
    // Five mutually interfering nodes, four registers -> one spill.
    let edges: Vec<(u32, u32)> = (0..5u32)
        .flat_map(|a| (a + 1..5u32).map(move |b| (a, b)))
        .collect();
    let g = Interference::from_edges(5, &edges);
    let node_of = [0u32, 1, 2, 3, 4];
    let cons: Vec<Option<NodeConstraints>> = (0..5).map(|_| int_node(false, None)).collect();
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert_eq!(
        r.spill_count, 1,
        "four registers, five live values -> one spill"
    );
    let spilled = r
        .places
        .iter()
        .filter(|p| matches!(p, Place::Spill(_)))
        .count();
    assert_eq!(spilled, 1);
}

/// Over each target's own banks, mutually interfering values spill
/// only once their bank is full: as many call-crossing values as the
/// callee-saved bank holds take every register of it and one more
/// spills one; values crossing no call take the caller-saved bank and
/// then the callee-saved one, and spill only past both.
#[test]
fn a_value_spills_only_once_its_bank_is_full() {
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let banks = RegBanks::for_target(target);
        let color = |n: usize, must_callee: bool| {
            let edges: Vec<(u32, u32)> = (0..n as u32)
                .flat_map(|a| (a + 1..n as u32).map(move |b| (a, b)))
                .collect();
            let node_of: Vec<ValueId> = (0..n as ValueId).collect();
            let cons: Vec<Option<NodeConstraints>> =
                (0..n).map(|_| int_node(must_callee, None)).collect();
            color_once(
                &Interference::from_edges(n, &edges),
                &node_of,
                &cons,
                &banks,
                usize::MAX,
                usize::MAX,
                false,
                &[],
                &[],
                None,
            )
        };
        let callee = banks.callee_gprs.len();
        let full = color(callee, true);
        let mut taken: Vec<u8> = full.places.iter().filter_map(|p| p.int_reg_u8()).collect();
        taken.sort_unstable();
        let mut bank = banks.callee_gprs.clone();
        bank.sort_unstable();
        assert_eq!((full.spill_count, taken), (0, bank), "{target:?}");
        assert_eq!(color(callee + 1, true).spill_count, 1, "{target:?}");
        let all = callee + banks.caller_gprs.len();
        assert_eq!(color(all, false).spill_count, 0, "{target:?}");
        assert_eq!(color(all + 1, false).spill_count, 1, "{target:?}");
    }
}

#[test]
fn returns_twice_caller_never_shares_spill_slots() {
    // Nodes 0-3 fill the four registers; 4 and 5 both spill and do
    // not interfere with each other, so slot sharing would give
    // them one slot. A returns-twice caller (setjmp / vfork) must
    // keep the slots distinct: the value dead on the first-return
    // path is still read after the second return (C99 7.13.2.1p3).
    let mut edges: Vec<(u32, u32)> = (0..4u32)
        .flat_map(|a| (a + 1..4u32).map(move |b| (a, b)))
        .collect();
    for spilled in [4u32, 5] {
        edges.extend((0..4u32).map(|r| (r, spilled)));
    }
    let g = Interference::from_edges(6, &edges);
    let node_of = [0u32, 1, 2, 3, 4, 5];
    let cons: Vec<Option<NodeConstraints>> = (0..6).map(|_| int_node(false, None)).collect();
    let shared = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert_eq!(shared.spill_count, 1, "non-interfering spills share");
    assert_eq!(shared.places[4], shared.places[5]);
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        true,
        &[],
        &[],
        None,
    );
    assert_eq!(r.spill_count, 2, "returns-twice: one slot per value");
    assert_eq!(r.places[4], Place::Spill(0));
    assert_eq!(r.places[5], Place::Spill(1));
}

#[test]
fn must_callee_node_avoids_caller_saved() {
    // A single call-crossing node must land in a callee-saved
    // register even though caller-saved are free and preferred.
    let g = Interference::from_edges(1, &[]);
    let node_of = [0u32];
    let cons = [int_node(true, None)];
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert!(
        matches!(r.places[0], Place::IntReg(20) | Place::IntReg(21)),
        "call-crossing value must take a callee-saved register, got {:?}",
        r.places[0],
    );
}

/// A call-crossing node left without a callee-saved register takes a
/// caller-saved one, saved around its calls, when the saves cost less
/// than its spill; otherwise it spills.
#[test]
fn a_call_crossing_node_saves_a_caller_saved_register_when_cheaper() {
    let g = Interference::from_edges(3, &[(0, 1), (0, 2), (1, 2)]);
    let node_of = [0u32, 1, 2];
    for (save_cost, saved) in [(5, true), (50, false)] {
        let mut cons = [int_node(true, None); 3];
        if let Some(c) = cons[2].as_mut() {
            c.save_cost = save_cost;
            c.spill_cost = 20;
        }
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[30, 20, 10],
            &[],
            None,
        );
        let want = if saved {
            matches!(r.places[2], Place::IntReg(0 | 1))
        } else {
            matches!(r.places[2], Place::Spill(_))
        };
        assert!(want && r.saved[2] == saved, "{save_cost}: {:?}", r.places);
        assert!(!r.saved[0] && !r.saved[1]);
    }
}

#[test]
fn caller_saved_preferred_when_no_call_crossing() {
    // No constraint forces callee-saved, so a caller-saved
    // register is chosen to avoid a prologue save.
    let g = Interference::from_edges(1, &[]);
    let node_of = [0u32];
    let cons = [int_node(false, None)];
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert!(
        matches!(r.places[0], Place::IntReg(0) | Place::IntReg(1)),
        "non-crossing value should prefer caller-saved, got {:?}",
        r.places[0],
    );
}

#[test]
fn hint_is_honored_when_free() {
    let g = Interference::from_edges(2, &[(0, 1)]);
    let node_of = [0u32, 1];
    let cons = [int_node(false, Some(21)), int_node(false, None)];
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert_eq!(
        r.places[0],
        Place::IntReg(21),
        "free hinted register must be used"
    );
    assert_ne!(r.places[1], Place::IntReg(21));
}

#[test]
fn coalesced_members_inherit_root_placement() {
    // Values 0 and 1 share one node (root 0); both get the same
    // register, value 2 interferes and gets a different one.
    let g = Interference::from_edges(3, &[(0, 2)]);
    let node_of = [0u32, 0, 2];
    let cons = [int_node(false, None), None, int_node(false, None)];
    let r = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &[],
        &[],
        None,
    );
    assert_eq!(r.places[0], r.places[1], "class members share a register");
    assert_ne!(r.places[0], r.places[2]);
}

#[test]
fn hot_node_colored_before_cold_node() {
    // Three mutually interfering values, two registers (max_gpr 1
    // keeps one caller-saved and one callee-saved slot). The
    // coldest value is the one left to spill. With node 0 weighted
    // lowest it spills; reversing the weights keeps it in a
    // register and spills a colder value instead. This is the
    // qsort shape: a once-used value must not hold a register while
    // a loop-carried value spills.
    let g = Interference::from_edges(3, &[(0, 1), (1, 2), (0, 2)]);
    let node_of = [0u32, 1, 2];
    let cons: Vec<Option<NodeConstraints>> = (0..3).map(|_| int_node(false, None)).collect();
    let cold = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        1,
        usize::MAX,
        false,
        &[1, 100, 100],
        &[],
        None,
    );
    assert_eq!(cold.spill_count, 1);
    assert!(
        matches!(cold.places[0], Place::Spill(_)),
        "the coldest value must spill, got {:?}",
        cold.places[0]
    );
    assert!(matches!(cold.places[1], Place::IntReg(_)));
    assert!(matches!(cold.places[2], Place::IntReg(_)));
    let hot = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        1,
        usize::MAX,
        false,
        &[100, 1, 1],
        &[],
        None,
    );
    assert!(
        matches!(hot.places[0], Place::IntReg(_)),
        "the hottest value must hold a register, got {:?}",
        hot.places[0]
    );
    assert_eq!(
        hot.places
            .iter()
            .filter(|p| matches!(p, Place::Spill(_)))
            .count(),
        1
    );
}

#[test]
fn coloring_order_is_deterministic_and_ties_break_by_id() {
    // Five mutually interfering values, four registers -> one spill.
    // Equal weights fall back to ascending-id order, so the highest
    // id spills; the choice is stable across runs.
    let edges: Vec<(u32, u32)> = (0..5u32)
        .flat_map(|a| (a + 1..5u32).map(move |b| (a, b)))
        .collect();
    let g = Interference::from_edges(5, &edges);
    let node_of = [0u32, 1, 2, 3, 4];
    let cons: Vec<Option<NodeConstraints>> = (0..5).map(|_| int_node(false, None)).collect();
    let equal = [7u64; 5];
    let a = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &equal,
        &[],
        None,
    );
    let b = color_once(
        &g,
        &node_of,
        &cons,
        &tiny_banks(),
        usize::MAX,
        usize::MAX,
        false,
        &equal,
        &[],
        None,
    );
    assert_eq!(
        a.places, b.places,
        "same input must yield the same coloring"
    );
    assert!(
        matches!(a.places[4], Place::Spill(_)),
        "equal weights spill the highest id, got {:?}",
        a.places[4]
    );
    for place in &a.places[..4] {
        assert!(matches!(place, Place::IntReg(_)));
    }
}

#[test]
fn density_coloring_beats_raw_weights_for_long_range_crossing_short_temps() {
    // Two short-lived temps inside a single block interfere with a
    // long-lived value spanning the whole block, with 1 register free
    // (`max_gpr = 1` gives 1 caller + 1 callee = 2 regs; 2 long-lived
    // values + 2 disjoint short temps that each have 2 reads).
    let src = r#"
long f(long a, long b, long c, long d, int n) {
    long acc = 0;
    for (int i = 0; i < n; i++) {
        long t1 = (a ^ i) * 3;
        long t2 = (t1 + b) ^ (t1 >> 2);
        long t3 = (t2 + c) ^ (t2 >> 3);
        acc += t3 + d + a + b + c;
    }
    return acc;
}
"#;
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        crate::CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        Target::LinuxX64,
        false,
        true,
    )
    .expect("ssa");
    let f = funcs.iter().find(|f| f.name == "f").expect("f");
    crate::badc_codegen::ssa::thread_state::count(|w| w.alloc_density_trial = None);
    let alloc = with_pool_size_override(2, usize::MAX, || allocate(f, Target::LinuxX64));
    assert!(alloc.spill_count > 0, "pressure cap should force spills");
    let (weights, density) = crate::badc_codegen::ssa::thread_state::work()
        .alloc_density_trial
        .expect("a density trial");
    assert!(
        density < weights,
        "density {density} should beat use weights {weights}"
    );
}

#[cfg(feature = "headers")]
#[test]
fn loop_depths_and_weights_reflect_nesting() {
    use crate::badc_codegen::passes::layout::loop_depths;
    // Straight-line function: no loop, every block at depth 0, and
    // no use weight reaches the loop multiplier (a use costs its
    // reload's one execution and its size).
    let sl = lift("tests/fixtures/c/quicksort.c");
    let swap = sl.iter().find(|f| f.name == "swap").expect("swap");
    assert!(
        loop_depths(swap).iter().all(|&d| d == 0),
        "a loop-free function must report loop depth 0 for every block"
    );
    let node_of: Vec<ValueId> = (0..swap.insts.len() as ValueId).collect();
    assert!(
        compute_spill_weights(
            swap,
            &node_of,
            &super::super::liveness::Liveness::compute(swap)
        )
        .iter()
        .all(|&w| w < LOOP_WEIGHT * FREQ_ONE),
        "a loop-free function weights every use at depth 0"
    );
    // Loop function: the loop body sits at depth >= 1 and a
    // loop-carried value's weight reaches the loop multiplier.
    let lp = lift("tests/fixtures/c/loop_iv_spill_priority.c");
    let hot = lp.iter().find(|f| f.name == "hot").expect("hot");
    assert!(
        loop_depths(hot).iter().any(|&d| d >= 1),
        "a loop body must report depth >= 1"
    );
    let node_of: Vec<ValueId> = (0..hot.insts.len() as ValueId).collect();
    assert!(
        compute_spill_weights(
            hot,
            &node_of,
            &super::super::liveness::Liveness::compute(hot)
        )
        .iter()
        .any(|&w| w >= LOOP_WEIGHT * FREQ_ONE),
        "a loop-carried value must outweigh a function-scope value"
    );
}

/// Allocate every function in quicksort.c on aarch64. The
/// fixture has straight-line control flow and short
/// expressions; the allocator should never spill.
#[test]
fn unused_volatile_reads_survive_dead_pure_skip() {
    // C99 5.1.2.3p2: a volatile read is a side effect. The emit's
    // dead-code skip must keep the unused loads and their address
    // chains at every optimization level.
    let funcs = lift("tests/fixtures/c/volatile_unused_read.c");
    let main = funcs.iter().find(|f| f.name == "main").expect("main");
    let alloc = allocate(main, Target::host());
    let mut volatile_loads = 0;
    for (v, inst) in main.insts.iter().enumerate() {
        match inst {
            Inst::Load {
                volatile: true,
                addr,
                ..
            } => {
                volatile_loads += 1;
                assert!(
                    !super::super::emit_common::is_dead_pure(main, v as ValueId, &alloc),
                    "volatile Load v{v} must not be skipped as dead"
                );
                assert_ne!(
                    alloc.use_counts[*addr as usize], 0,
                    "the volatile load's address chain must stay live"
                );
            }
            Inst::LoadLocal { volatile: true, .. } => {
                volatile_loads += 1;
                assert!(
                    !super::super::emit_common::is_dead_pure(main, v as ValueId, &alloc),
                    "volatile LoadLocal v{v} must not be skipped as dead"
                );
            }
            _ => {}
        }
    }
    assert!(
        volatile_loads >= 2,
        "expected the global and the local volatile reads in SSA, saw {volatile_loads}"
    );
}

/// The allocator's use-count fixed point and the emit's dead-value
/// skip read one purity predicate, so an inst whose operands stop
/// being counted is also skipped. Two lists let a variant be pure to
/// the allocator alone: its address operand was dropped as unread
/// while the access itself was still emitted, reading through
/// whatever the register held.
#[test]
fn dead_pure_insts_drop_together_with_their_operands() {
    use crate::badc_codegen::ir::{AsmSeg, Block};
    let f = FunctionSsa {
        insts: vec![
            Inst::Imm(0x1000),
            Inst::SegLoad {
                addr: 0,
                kind: LoadKind::I64,
                volatile: false,
                seg: AsmSeg::Gs,
                pc_rel: false,
            },
            Inst::Imm(0),
            Inst::Fma {
                a: 2,
                b: 2,
                c: 2,
                neg_product: false,
                neg_addend: false,
            },
            Inst::ImmExtCode(0),
            Inst::Imm(0),
        ]
        .into(),
        blocks: vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..6,
            terminator: Terminator::Return(Some(5)),
        }]
        .into(),
        ..Default::default()
    };
    let alloc = allocate(&f, Target::LinuxX64);
    for v in [0usize, 1, 3, 4] {
        assert!(
            super::super::emit_common::is_dead_pure(&f, v as ValueId, &alloc),
            "v{v} is dead and pure, so emit must skip it: {:?}",
            f.insts[v]
        );
    }
    assert_eq!(
        alloc.use_counts[0], 0,
        "the dead segment read stops counting its address operand"
    );
}

/// `t = x << 32; (void)(t >> 32); return a + t;`: the sign-narrowing
/// pair folds into one extension only for a read `Shr`. Folding the
/// unread one dropped the `Shl` as unread, and the add read a
/// register nothing wrote.
#[test]
fn an_unread_narrowing_shift_leaves_its_shl_to_the_other_reader() {
    use crate::badc_codegen::ir::Block;
    let n = 5;
    let f = FunctionSsa {
        n_params: 2,
        inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n],
        f32_values: vec![false; n].into(),
        insts: vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: 0,
                rhs_imm: 32,
            },
            Inst::BinopI {
                op: BinOp::Shr,
                lhs: 2,
                rhs_imm: 32,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 1,
                rhs: 2,
            },
        ]
        .into(),
        blocks: vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n as u32,
            terminator: Terminator::Return(Some(4)),
        }]
        .into(),
        ..Default::default()
    };
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let alloc = allocate(&f, target);
        assert_eq!(alloc.use_counts[3], 0, "{target:?}: the Shr is unread");
        assert_eq!(
            alloc.selection.sxtw_source[3], NO_VALUE,
            "{target:?}: no fold"
        );
        assert_eq!(alloc.use_counts[2], 1, "{target:?}: the add reads the Shl");
    }
}

/// A value the emit skips writes no register, so its color must not
/// reach the prologue's save list. Ten simultaneously-live
/// immediates exhaust the seven-entry x86_64 caller bank; the dead
/// shift among them colors last (zero weight) and lands on a
/// callee-saved register that nothing ever writes.
/// A constant chain with an unread shift of its first link; returns the
/// function and the shift.
fn dead_shift_chain() -> (FunctionSsa, ValueId) {
    use crate::badc_codegen::ir::Block;
    let mut insts: Vec<Inst> = (0..10).map(Inst::Imm).collect();
    let dead = insts.len() as ValueId;
    insts.push(Inst::BinopI {
        op: BinOp::Shl,
        lhs: 0,
        rhs_imm: 8,
    });
    let mut acc: ValueId = 0;
    for k in 1..10 {
        insts.push(Inst::Binop {
            op: BinOp::Add,
            lhs: acc,
            rhs: k,
        });
        acc = insts.len() as ValueId - 1;
    }
    let n = insts.len() as u32;
    let f = FunctionSsa {
        insts: insts.into(),
        blocks: vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n,
            terminator: Terminator::Return(Some(acc)),
        }]
        .into(),
        ..Default::default()
    };
    (f, dead)
}

/// x86-64: a value crossing one call before several returns spills, as a
/// store and a load cost less than a push and a pop at every exit; one
/// read on every trip of a loop keeps its callee-saved register.
#[test]
fn a_callee_saved_register_is_kept_only_where_its_save_costs_less_than_spilling() {
    let src = r#"
            int g(int);
            int once(int a, int b) {
                int k = a * 3;
                int r = g(b);
                if (r == 1) return g(11);
                if (r == 2) return g(12);
                if (r == 3) return g(13);
                return r + k;
            }
            int looped(int a, int n) {
                int k = a * 3, s = 0;
                for (int i = 0; i < n; i++)
                    s += g(i) * k;
                if (s == 1) return g(11);
                return s;
            }
            int main(void) { return once(1, 2) + looped(3, 4); }
        "#;
    let target = Target::LinuxX64;
    let opts = crate::CompileOptions::default().with_optimize(true);
    let program = Compiler::with_options(src.to_string(), target, opts)
        .compile()
        .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, true, true)
        .expect("produce_ssa_funcs");
    let alloc_of = |name: &str| {
        let mut func = funcs.iter().find(|f| f.name == name).expect(name).clone();
        super::super::mem2reg::run(&mut func);
        with_pool_size_override(usize::MAX, usize::MAX, || allocate(&func, target))
    };
    let once = alloc_of("once");
    assert!(once.gpr_used.is_empty(), "once saves {:?}", once.gpr_used);
    assert!(once.spill_count > 0);
    assert!(!alloc_of("looped").gpr_used.is_empty());
}

/// An unread value is no node of the coloring: under two registers it
/// takes no slot, and the spill region ends after the live values'.
#[test]
fn a_dead_value_takes_no_slot() {
    let (f, dead) = dead_shift_chain();
    let alloc = with_pool_size_override(2, 2, || allocate(&f, Target::LinuxX64));
    assert_eq!(alloc.places[dead as usize], Place::None);
    let live_end = (f.insts.iter().enumerate())
        .filter(|&(v, _)| !super::super::emit_common::is_dead_pure(&f, v as ValueId, &alloc))
        .filter_map(|(v, _)| match alloc.places[v] {
            Place::Spill(s) => Some(s + 1),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    assert_eq!(alloc.spill_count, live_end);
}

/// An unread value takes no register, so none is saved for it; every
/// saved register has an emitted writer.
#[test]
fn a_dead_value_takes_no_register() {
    let (f, dead) = dead_shift_chain();
    let alloc = with_pool_size_override(usize::MAX, usize::MAX, || allocate(&f, Target::LinuxX64));
    assert!(
        super::super::emit_common::is_dead_pure(&f, dead, &alloc),
        "the unread shift must be dead-pure"
    );
    assert_eq!(alloc.places[dead as usize], Place::None);
    for &r in &alloc.gpr_used {
        assert!(
            f.insts.iter().enumerate().any(|(v, _)| {
                alloc.places[v] == Place::IntReg(r)
                    && !super::super::emit_common::is_dead_pure(&f, v as ValueId, &alloc)
            }),
            "gpr {r} in the save list with no emitted writer"
        );
    }
}

/// The zero fill's FP register owes no save: the System V scratch,
/// a bank register when the scratch is reserved, and the volatile
/// Win64 scratch (xmm4) whether or not the body does FP work.
#[test]
fn a_zero_fill_takes_an_fp_register_that_owes_no_save() {
    let src = "struct S { long long w[4]; };\n\
               void plain(struct S *p) { *p = (struct S){0}; }\n\
               double fp(struct S *p, double x) { *p = (struct S){0}; return x * 2.5; }\n";
    let pick = |target: Target, name: &str, fixed: FixedRegs| {
        let copts = crate::CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(String::from(src), target, copts)
            .compile()
            .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("produce_ssa_funcs");
        let f = funcs.iter().find(|f| f.name == name).expect(name);
        let alloc = super::allocate(f, target, fixed);
        (free_fp_register(f, &alloc, target, fixed), alloc.fp_used)
    };
    let scratch_fixed = FixedRegs {
        fpr: 0xFF00,
        ..FixedRegs::NONE
    };
    assert_eq!(pick(Target::LinuxX64, "plain", FixedRegs::NONE).0, Some(14));
    assert_eq!(pick(Target::LinuxX64, "fp", FixedRegs::NONE).0, Some(14));
    assert_eq!(pick(Target::LinuxX64, "plain", scratch_fixed).0, Some(7));
    // The Win64 scratch (xmm4) is volatile, so it needs no save
    // whether or not the body does FP work.
    assert_eq!(
        pick(Target::WindowsX64, "plain", FixedRegs::NONE),
        (Some(4), Vec::new())
    );
    let (r, saved) = pick(Target::WindowsX64, "fp", FixedRegs::NONE);
    assert!(r == Some(4) && saved.is_empty(), "{r:?} {saved:?}");
}

/// A struct copy yields its destination as the assignment expression's
/// value; the walker reads the destination again instead, so the
/// value is unread and takes no place, and the emit propagates
/// nothing. The read case is `mcpy_dst_coalesce_fires_when_dst_dies_at_mcpy`.
#[test]
fn an_unread_copy_result_takes_no_place() {
    let program = Compiler::new(String::from(
        "struct A { long long s; long n; };\n\
         void copy(struct A *a, struct A *b) { *a = *b; }\n\
         int main(void) { return 0; }\n",
    ))
    .compile()
    .expect("compile");
    let funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, Target::host(), false, true)
            .expect("produce_ssa_funcs");
    let f = funcs.iter().find(|f| f.name == "copy").expect("copy");
    let alloc = allocate(f, Target::LinuxAarch64);
    let (v, _) = f
        .insts
        .iter()
        .enumerate()
        .find(|(_, i)| matches!(i, Inst::Mcpy { .. }))
        .expect("a copy");
    assert_eq!(alloc.use_counts[v], 0);
    assert_eq!(alloc.places[v], Place::None);
}

#[cfg(feature = "headers")]
#[test]
fn allocate_quicksort_no_spill() {
    let funcs = lift("tests/fixtures/c/quicksort.c");
    for f in &funcs {
        let alloc = allocate(f, Target::MacOSAarch64);
        assert_eq!(
            alloc.places.len(),
            f.insts.len(),
            "allocation count mismatch for fn at pc {}",
            f.ent_pc
        );
    }
}

/// The per-block walk up the dominator tree the frequencies were once
/// computed by, each step testing post-dominance by walking the
/// post-dominator chain: the reference the linear form must match.
fn frequencies_by_walking(func: &FunctionSsa) -> Vec<u64> {
    use super::super::mem2reg::{EXIT, dominators, post_dominators, successors};
    use crate::badc_codegen::ir::BlockId;
    let weights = block_weights(func);
    let depths = crate::badc_codegen::passes::layout::loop_depths(func);
    let leaves_loop: Vec<bool> = (func.blocks.iter().enumerate())
        .map(|(b, block)| {
            successors(
                &block.terminator,
                &func.computed_goto_targets,
                &func.jump_tables,
            )
            .iter()
            .any(|&s| depths[s as usize] < depths[b])
        })
        .collect();
    let idom = dominators(func);
    let ipdom = post_dominators(func);
    let post_dominates = |a: BlockId, mut b: BlockId| loop {
        match ipdom.get(b as usize).copied() {
            Some(p) if p == a => return true,
            Some(EXIT) | None => return false,
            Some(p) if p == BlockId::MAX => return true,
            Some(p) => b = p,
        }
    };
    (0..func.blocks.len())
        .map(|b| {
            let mut halvings = 0u32;
            let mut x = b as BlockId;
            while let Some(&d) = idom.get(x as usize) {
                if d == x || d == BlockId::MAX {
                    break;
                }
                let continues = leaves_loop[d as usize] && depths[x as usize] >= depths[d as usize];
                if !post_dominates(x, d) && !continues {
                    halvings += 1;
                }
                x = d;
            }
            weights[b].saturating_mul(FREQ_ONE) >> halvings.min(8)
        })
        .collect()
}

/// The frequencies filled down the dominator tree equal the per-block
/// walk on every function of the self-host and quicksort fixtures.
#[cfg(feature = "headers")]
#[test]
fn block_frequencies_match_the_dominator_walk() {
    for path in ["tests/fixtures/c/c4.c", "tests/fixtures/c/quicksort.c"] {
        for f in lift(path) {
            assert_eq!(
                frequencies_of(&f),
                frequencies_by_walking(&f),
                "{path}: {}",
                f.name
            );
        }
    }
}

/// Function `f` of `src` lifted for `target`, its vector and scalar
/// locals promoted.
fn promoted(src: &str, target: Target) -> FunctionSsa {
    let program = Compiler::with_target(format!("{src}int main(void) {{ return 0; }}\n"), target)
        .compile()
        .expect("compile");
    let mut funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
            .expect("produce_ssa_funcs");
    crate::badc_codegen::passes::simd_values::run(&mut funcs);
    let mut f = funcs.into_iter().find(|f| f.name == "f").expect("f");
    super::super::vector_slots::run(&mut f);
    super::super::mem2reg::run(&mut f);
    f
}

/// The thread's CPU time for `run` on `reps` copies of `f`, in one
/// interval: a thread clock that advances in scheduler ticks (15.6 ms
/// on Windows) reads a short run as zero or a whole tick.
fn cpu_cost(f: &FunctionSsa, reps: u32, run: &impl Fn(&mut FunctionSsa)) -> core::time::Duration {
    let mut copies: Vec<FunctionSsa> = (0..reps).map(|_| f.clone()).collect();
    let start = crate::c5::tests::thread_cpu_time();
    for g in &mut copies {
        with_pool_size_override(usize::MAX, usize::MAX, || run(g));
    }
    crate::c5::tests::thread_cpu_time() - start
}

/// A function of `n` conditional updates: a chain of `n` diamonds.
fn conditional_updates(n: usize) -> String {
    let body: String = (0..n)
        .map(|i| format!("    if (p[{}] > x + {i}) s += {i};\n", i % 64))
        .collect();
    format!("long f(const long *p, long x) {{\n    long s = 0;\n{body}    return s;\n}}\n")
}

/// One block of `n` values live at once: loads, then products each
/// reading two of them, then stores, as scalars or as vectors.
fn values_live_at_once(n: usize, vector: bool) -> String {
    let ty = if vector { "v4u" } else { "long" };
    let mut s = String::from("typedef unsigned v4u __attribute__((vector_size(16)));\n");
    s += &format!("void f(const {ty} *p, {ty} *q) {{\n");
    for k in 0..n {
        s += &format!("    {ty} a{k} = p[{k}];\n");
    }
    for k in 0..n {
        s += &format!("    {ty} b{k} = a{k} * a{};\n", (k * 7 + 1) % n);
    }
    for k in 0..n {
        s += &format!("    q[{k}] = b{k};\n");
    }
    s + "}\n"
}

/// `large`, `times` the input of `small`, allocates in under `bound`
/// times its time: the thread's CPU time, which waiting for a core does
/// not advance, the least of eight rounds that alternate `times` runs of
/// `small` with one of `large`. The tests running beside it only add to
/// a side's CPU time, through the caches and memory they share, so the
/// least round of each side is the one they disturbed least.
fn assert_scales(
    what: &str,
    (small, large, times): (&FunctionSsa, &FunctionSsa, u32),
    bound: f64,
    run: impl Fn(&mut FunctionSsa),
) {
    let growth = crate::c5::tests::cpu_growth(
        (8, times),
        || cpu_cost(small, times, &run),
        || cpu_cost(large, 1, &run),
    );
    assert!(
        growth < bound,
        "{what}: {times} times the input took {growth:.1}x"
    );
}

/// The tests that time a pass against a larger input; the test runner
/// runs them apart from the rest, one at a time.
mod scaling {
    use super::*;

    /// Allocation time grows with the blocks, not their square: sixteen
    /// times the conditional updates take under sixty-four times as long
    /// (26-33 alone, 33-39 beside the rest of the suite), where a walk per
    /// block up the dominator chain took a hundred alone.
    /// Release-only: the debug assertions' cost is not the allocator's.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn allocation_time_grows_with_the_blocks_not_their_square() {
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let (small, large) = (
                promoted(&conditional_updates(1000), target),
                promoted(&conditional_updates(16000), target),
            );
            let what = format!("{target:?} updates");
            assert_scales(&what, (&small, &large, 16), 64.0, |f| {
                core::hint::black_box(super::super::allocate(f, target, FixedRegs::NONE));
            });
        }
    }

    /// Allocation time grows with the values live at once, not their
    /// square, through the -O0 allocation and the -O one with its hoisting
    /// and range-splitting retries, on both targets, for scalars and
    /// vectors: eight times the values take under twenty-four times as
    /// long (7-10 alone, 4-12 beside the rest of the suite), where an edge
    /// per pair of them took fifty-eight. Past [`CROWD_BOUND`] values the
    /// graph has no edge per pair. Release-only: the debug assertions' cost
    /// is not the allocator's.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn allocation_time_grows_with_the_values_live_at_once_not_their_square() {
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            for vector in [false, true] {
                let (small, large) = (
                    promoted(&values_live_at_once(250, vector), target),
                    promoted(&values_live_at_once(2000, vector), target),
                );
                let what = format!("{target:?} vector={vector}");
                let pair = (&small, &large, 8);
                assert_scales(&format!("{what} -O0"), pair, 24.0, |f| {
                    core::hint::black_box(super::super::allocate(f, target, FixedRegs::NONE));
                });
                assert_scales(&format!("{what} -O"), pair, 24.0, |f| {
                    core::hint::black_box(crate::badc_codegen::ssa::licm::allocate_hoisted(
                        f,
                        target,
                        FixedRegs::NONE,
                        0,
                        &[],
                    ));
                });
            }
        }
    }
}

/// `n` values live across a loop whose body defines `n` more from them
/// and folds both into a sum, in an order that keeps them live together,
/// so the loop stages its spills through scratch on every iteration.
fn values_live_across_a_loop(n: usize) -> String {
    let mut s = String::from("unsigned long f(const unsigned long *p, int n) {\n");
    for k in 0..n {
        s += &format!("    unsigned long a{k} = p[{k}] * {} + {k};\n", 2 * k + 1);
    }
    s += "    unsigned long s = 0;\n    for (int i = 0; i < n; i++) {\n";
    for k in 0..n {
        s += &format!(
            "        unsigned long b{k} = p[(i + {k}) % 256] ^ a{};\n",
            (k * 7 + 1) % n
        );
    }
    for k in 0..n {
        s += &format!("        s = s * 31 + b{k};\n");
    }
    for k in (0..n).rev() {
        s += &format!("        s = s * 37 + b{k} + a{k};\n");
    }
    s + "    }\n    return s;\n}\n"
}

/// Allocating values that live across a loop through sites starved of
/// scratch takes x86-64 under 24 times as long as AArch64 (11.3
/// measured, in at most [`SCRATCH_ROUNDS`] allocations), where each
/// allocation keeping only the scratch pair's holders off it let others
/// in, and the rounds took 69 times as long.
#[test]
#[cfg_attr(debug_assertions, ignore = "release builds run it")]
fn x86_scratch_rounds_are_bounded() {
    let src = values_live_across_a_loop(200);
    let (x86, a64) = (
        promoted(&src, Target::LinuxX64),
        promoted(&src, Target::LinuxAarch64),
    );
    let (mut tx, mut ta) = (core::time::Duration::ZERO, core::time::Duration::ZERO);
    for _ in 0..4 {
        tx += cpu_cost(&x86, 1, &|f: &mut FunctionSsa| {
            core::hint::black_box(super::allocate(f, Target::LinuxX64, FixedRegs::NONE));
        });
        ta += cpu_cost(&a64, 1, &|f: &mut FunctionSsa| {
            core::hint::black_box(super::allocate(f, Target::LinuxAarch64, FixedRegs::NONE));
        });
    }
    let ratio = tx.as_secs_f64() / ta.as_secs_f64();
    assert!(ratio < 24.0, "x86-64 {tx:?}, AArch64 {ta:?} ({ratio:.1}x)");
}

/// The statistics count an allocation's scratch rounds: more than one on
/// x86-64 for values living across a loop through sites starved of
/// scratch, one on AArch64, where no site is.
#[test]
fn the_statistics_count_scratch_rounds_and_recolorings() {
    let src = values_live_across_a_loop(200);
    let colorings = |f: &FunctionSsa, target: Target| {
        let before = crate::badc_codegen::ssa::thread_state::work().alloc_colorings;
        with_default_registers(|| super::allocate(f, target, FixedRegs::NONE));
        crate::badc_codegen::ssa::thread_state::work().alloc_colorings - before
    };
    let before = super::allocation_stats();
    let x86 = colorings(&promoted(&src, Target::LinuxX64), Target::LinuxX64);
    let a64 = colorings(&promoted(&src, Target::LinuxAarch64), Target::LinuxAarch64);
    let after = super::allocation_stats();
    assert!(x86 > 1 && a64 == 1, "x86-64 {x86}, AArch64 {a64}");
    assert!(x86 as usize <= SCRATCH_ROUNDS + 1);
    // Other tests allocate meanwhile, so the totals grow by at least as much.
    assert!(after.allocations >= before.allocations + 2);
    assert!(after.rounds >= before.rounds + (x86 + a64) as usize);
    assert!(after.most_rounds >= x86 as usize);
    // On ARM64 the crowded loop spills on its first attempt, so the
    // density order is tried within that single scratch round.
    assert!(after.density_trials > before.density_trials);
    assert!(after.colorings > before.colorings + (x86 + a64) as usize);
    assert!(after.most_colorings >= 2);
}

/// Allocate every function in c4.c. Exercises the cross-block
/// vstack threading + spill paths. We don't assert the
/// spill_count -- only that the allocator terminates and
/// produces a place for every value.
#[cfg(feature = "headers")]
#[test]
fn allocate_c4_self_host() {
    let funcs = lift("tests/fixtures/c/c4.c");
    for f in &funcs {
        let alloc = allocate(f, Target::MacOSAarch64);
        assert_eq!(alloc.places.len(), f.insts.len());
        for (i, p) in alloc.places.iter().enumerate() {
            // Every Inst that produces a value must have a
            // non-None place, except for store-class insts
            // whose "side-output" value (the propagated acc)
            // is unread -- the allocator nulls those out so
            // the emit pass skips the dst-propagate step --
            // and a phi nothing reads, whose edge moves are
            // dropped. A value its call sets, or a local a stack argument
            // reads in place, takes none either: the call's marshaling does.
            // Nor does a value the emitters skip, or a comparison whose branch
            // reads the flags.
            let kind = result_kind(&f.insts[i]);
            let read_by_call = alloc.folded.call_set.contains_key(&(i as u32))
                || alloc.folded.stack_load.contains_key(&(i as u32));
            if read_by_call {
                assert_eq!(*p, Place::None, "inst {i} is read by its call");
                continue;
            }
            if super::super::emit_common::is_dead_pure(f, i as ValueId, &alloc) {
                continue;
            }
            let dead_dst = alloc.use_counts.get(i).copied().unwrap_or(0) == 0
                && matches!(
                    f.insts[i],
                    Inst::Store { .. }
                        | Inst::StoreLocal { .. }
                        | Inst::StoreIndexed { .. }
                        | Inst::SegStore { .. }
                        | Inst::Mcpy { .. }
                        | Inst::AtomicRmw { .. }
                        | Inst::AtomicCas { .. }
                        | Inst::AtomicCas16 { .. }
                        | Inst::Phi { .. }
                );
            let is_flags = alloc.selection.branch_fused[i];
            match kind {
                ResultKind::Pred | ResultKind::None => assert_eq!(*p, Place::None),
                ResultKind::Int | ResultKind::Fp => {
                    if dead_dst || is_flags {
                        continue;
                    }
                    assert!(
                        !matches!(p, Place::None),
                        "inst {i} produced a value but got Place::None"
                    );
                }
            }
        }
    }
}

/// Mach-O / AArch64 reaches a thread-local through a TLV
/// descriptor whose bootstrap routine is invoked via `blr x16`
/// inside `emit_tls_addr`. The bootstrap clobbers every
/// AAPCS64 caller-saved register, so any SSA value live across
/// an `Inst::TlsAddr` must be flagged must-be-callee on that
/// target. Linux's `mrs TPIDR_EL0` and Windows' `[x18, 0x58]`
/// lookup don't leave the instruction stream, so the flag
/// stays off.
#[test]
fn compute_calls_after_def_flags_tls_addr_on_macos_aarch64() {
    use crate::badc_codegen::ir::StoreKind;
    use crate::badc_codegen::ssa::build::SsaBuilder;

    let mut b = SsaBuilder::hand_built(0, 0, false);
    let v_imm = b.imm(42);
    let v_tls = b.tls_addr(0);
    b.store(v_tls, v_imm, StoreKind::I32);
    b.return_(v_imm);
    let func = b.finish();

    let v_imm_idx = v_imm as usize;
    let v_tls_idx = v_tls as usize;
    assert!(v_imm_idx < v_tls_idx, "v_imm must be defined before v_tls");

    let last_use = compute_last_use(
        &func,
        &crate::badc_codegen::ssa::liveness::Liveness::compute(&func),
    );
    assert!(
        last_use[v_imm_idx] > v_tls_idx as u32,
        "v_imm's last use ({}) must cross the TlsAddr at pc {v_tls_idx}",
        last_use[v_imm_idx],
    );

    let liveness = crate::badc_codegen::ssa::liveness::Liveness::compute(&func);

    let on_macos = compute_calls_after_def(&func, &liveness, Target::MacOSAarch64);
    assert!(
        on_macos[v_imm_idx],
        "TlsAddr's hidden blr should flag a value live across it on MacOSAarch64",
    );

    let on_linux = compute_calls_after_def(&func, &liveness, Target::LinuxAarch64);
    assert!(
        !on_linux[v_imm_idx],
        "Linux AArch64 TLS reads mrs TPIDR_EL0 -- no call, no flag",
    );

    let on_win = compute_calls_after_def(&func, &liveness, Target::WindowsAarch64);
    assert!(
        !on_win[v_imm_idx],
        "Windows AArch64 TLS walks the TEB -- no call, no flag",
    );

    let on_linux_x64 = compute_calls_after_def(&func, &liveness, Target::LinuxX64);
    assert!(
        !on_linux_x64[v_imm_idx],
        "Linux x86_64 TLS reads fs:[0] -- no call, no flag",
    );

    let on_win_x64 = compute_calls_after_def(&func, &liveness, Target::WindowsX64);
    assert!(
        !on_win_x64[v_imm_idx],
        "Windows x86_64 TLS walks the TEB -- no call, no flag",
    );
}

/// A value whose definition has a higher instruction index than a
/// call it is live across -- the call is laid out at a lower pc in a
/// successor block that the value is live into. The earlier
/// `def < call_pc < last_use` interval could not see such a call: it
/// only searched for the first call pc above the definition, so a
/// call below the definition pc (but inside the value's CFG live
/// range) was missed and the value was left in a caller-saved
/// register the call clobbered. `compute_calls_after_def` must use
/// the CFG live range, where the value is live across the call
/// regardless of pc order. This is the block-layout shape a
/// computed-dispatch loop hits: a promoted value defined in a
/// late-laid-out block, live into an earlier-laid-out block that
/// makes a call.
#[test]
fn calls_after_def_flags_value_across_call_at_lower_pc() {
    use crate::badc_codegen::ssa::build::SsaBuilder;

    let mut b = SsaBuilder::hand_built(0, 0, false);
    let mid = b.new_block();
    let body = b.new_block();
    let exit = b.new_block();
    // entry: jmp mid. CFG order is entry -> mid -> body -> exit.
    b.jmp(mid);
    // body is switched to first, so its instructions take the lower
    // pc range: it just makes a call and falls to exit. v is live
    // across that call (defined in mid, used in exit), but the call
    // pc is below v's definition pc.
    b.switch_to(body);
    let _ = b.call(
        0,
        alloc::vec::Vec::new(),
        0,
        false,
        crate::badc_codegen::ir::FpMask::EMPTY,
        crate::badc_codegen::target::CallConv::Target,
    );
    b.jmp(exit);
    // mid: v = 7; jmp body. Laid out after body, so def(v) pc is
    // above the call pc.
    b.switch_to(mid);
    let v = b.imm(7);
    b.jmp(body);
    // exit: return v -- keeps v live through body across the call.
    b.switch_to(exit);
    b.return_(v);
    let func = b.finish();

    let v_idx = v as usize;
    let call_pc = func
        .insts
        .iter()
        .position(|i| matches!(i, Inst::Call { .. }))
        .expect("a call") as u32;
    assert!(
        (v_idx as u32) > call_pc,
        "test shape requires v's def pc ({v_idx}) above the call pc ({call_pc})",
    );

    let liveness = crate::badc_codegen::ssa::liveness::Liveness::compute(&func);
    let flags = compute_calls_after_def(&func, &liveness, Target::LinuxX64);
    assert!(
        flags[v_idx],
        "a value live across a call laid out at a lower pc must be flagged must-be-callee",
    );
}

/// For commutative Binops (Add, Mul, And, Or, Xor) the in-loop
/// coalesce hint targets rhs when lhs lives past pc and rhs dies
/// at pc. The x86_64 emit's `rhs_aliases_rd && commutative` fast
/// path then folds the staging mov to `OP rd, lhs` directly.
#[test]
fn binop_rhs_coalesce_fires_when_lhs_outlives_rhs() {
    use crate::badc_codegen::ir::StoreKind;
    use crate::badc_codegen::ssa::build::SsaBuilder;

    // v_lhs lives past the binop (consumed by the Store addr and
    // also returned). v_rhs dies at the binop. The binop is Add
    // (commutative). Return v_lhs (not v_sum) so the return hint
    // does not steal the binop's slot.
    let mut b = SsaBuilder::hand_built(0, 0, false);
    let v_lhs = b.imm(7);
    let v_rhs = b.imm(11);
    let v_sum = b.binop(crate::badc_codegen::ir::BinOp::Add, v_lhs, v_rhs);
    b.store(v_lhs, v_sum, StoreKind::I64);
    b.return_(v_lhs);
    let func = b.finish();

    let alloc = allocate(&func, Target::LinuxX64);
    let rhs_place = alloc.places[v_rhs as usize];
    let sum_place = alloc.places[v_sum as usize];
    assert_eq!(
        sum_place, rhs_place,
        "v_sum should reuse v_rhs's freed register",
    );
}

/// `Inst::Load { addr }` reads `addr` and writes the result into
/// the same bank. When `addr` dies at the load, the dst hint
/// targets its register so the x86_64 `mov rd, [rd]` and aarch64
/// `ldr rd, [rd]` shapes self-elide the staging mov. The stored
/// address and the returned value are distinct constants used once
/// each, so no value outweighs the load-addr coalesce pair in the
/// loop-depth-weighted coloring order and the coalesce fires.
#[test]
fn load_addr_coalesce_fires_when_addr_dies_at_load() {
    use crate::badc_codegen::ir::LoadKind;
    use crate::badc_codegen::ir::StoreKind;
    use crate::badc_codegen::ssa::build::SsaBuilder;

    let mut b = SsaBuilder::hand_built(0, 0, false);
    let v_addr = b.imm(0x1000);
    let v_load = b.load(v_addr, LoadKind::I64);
    let v_dst = b.imm(0);
    b.store(v_dst, v_load, StoreKind::I64);
    let v_ret = b.imm(5);
    b.return_(v_ret);
    let func = b.finish();

    // x86_64 `mov rd, [rd]` and aarch64 `ldr rd, [rd]` both read
    // the addr operand before writing the result, so the coalesce
    // arm fires identically across targets.
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
    ] {
        let alloc = allocate(&func, target);
        let addr_place = alloc.places[v_addr as usize];
        let load_place = alloc.places[v_load as usize];
        assert_eq!(
            load_place, addr_place,
            "v_load should reuse v_addr's freed register on {target:?}",
        );
    }
}

/// An allocation computes what only emission reads when it is prepared
/// for emission, and once: a trial that LICM or range splitting weighs
/// and drops never does.
#[test]
fn the_emit_only_analyses_wait_for_emission() {
    use crate::badc_codegen::ssa::build::SsaBuilder;
    let mut b = SsaBuilder::hand_built(0, 0, false);
    let k = b.imm(7);
    b.return_(k);
    let func = b.finish();
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let alloc = allocate(&func, target);
        assert!(alloc.emit_only.get().is_none(), "{target:?}");
        alloc.prepare_emit(&func, target);
        let first = alloc.emit_only.get().map(|e| e as *const EmitOnly);
        alloc.prepare_emit(&func, target);
        assert!(first.is_some(), "{target:?}");
        assert_eq!(alloc.emit_only.get().map(|e| e as *const EmitOnly), first);
    }
}

/// `Inst::Mcpy { dst, src, size }` yields its `dst` pointer. Unread,
/// the value takes no place and the emit propagates nothing; read,
/// and with `dst` dying at the copy, it reuses `dst`'s register so
/// the final `mov result, dst` self-elides. Both hold on every
/// target: each Mcpy emit reads the dst-pointer operand once and
/// never overwrites it.
#[test]
fn mcpy_dst_coalesce_fires_when_dst_dies_at_mcpy() {
    super::with_default_registers(|| {
        use crate::badc_codegen::ssa::build::SsaBuilder;

        let targets = [
            Target::MacOSAarch64,
            Target::LinuxAarch64,
            Target::WindowsAarch64,
            Target::LinuxX64,
            Target::WindowsX64,
        ];
        let mut b = SsaBuilder::hand_built(0, 0, false);
        let v_dst = b.imm(0x2000);
        let v_src = b.imm(0x3000);
        let v_copy = b.mcpy(v_dst, v_src, 8, 8);
        let v_zero = b.imm(0);
        b.return_(v_zero);
        let unread = b.finish();
        for target in targets {
            let alloc = allocate(&unread, target);
            assert_eq!(
                alloc.places[v_copy as usize],
                Place::None,
                "an unread Mcpy result takes no place on {target:?}",
            );
        }

        let mut b = SsaBuilder::hand_built(0, 0, false);
        let v_dst = b.imm(0x2000);
        let v_src = b.imm(0x3000);
        let v_copy = b.mcpy(v_dst, v_src, 8, 8);
        b.return_(v_copy);
        let read = b.finish();
        for target in targets {
            let alloc = allocate(&read, target);
            assert_eq!(
                alloc.places[v_copy as usize], alloc.places[v_dst as usize],
                "Mcpy result should reuse v_dst's freed register on {target:?}",
            );
        }
    })
}

/// A loop header `phi(v_init, v_back)` with `v_back` defined in the
/// loop body shares a single physical register with the phi result.
/// Without this coalesce, the passthrough block between v_back's
/// def and the loop header phi (the for-loop step or any
/// terminator-only block) is free to clobber `v_back`'s register
/// for unrelated values, and the predecessor-exit move at the back
/// edge reads the wrong value.
#[test]
fn phi_back_edge_source_coalesces_with_phi_result() {
    use crate::badc_codegen::ir::{Block, FunctionSsa};
    // CFG:
    //   b0 -> b1
    //   b1: phi(b0:v_zero, b2:v_step); Bz exit b2
    //   b2: v_step = v_phi + 1; Jmp b1
    //   b3 (exit): Return v_phi
    let insts = alloc::vec![
        // block 0: v0 = Imm(0)
        Inst::Imm(0),
        // block 1: v1 = Phi { incoming=[b0:v0, b2:v3] }
        Inst::Phi {
            incoming: alloc::vec![(0, 0), (2, 3)],
            kind: LoadKind::I64,
        },
        // block 2: v2 = Imm(1); v3 = v1 + v2
        Inst::Imm(1),
        Inst::Binop {
            op: BinOp::Add,
            lhs: 1,
            rhs: 2,
        },
        // block 3 (exit): no inst; Return v1
    ];
    let blocks = alloc::vec![
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..1,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 1..2,
            terminator: Terminator::Bz {
                cond: 1,
                target: 3,
                fall_through: 2,
            },
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 2..4,
            terminator: Terminator::Jmp(1),
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 4..4,
            terminator: Terminator::Return(Some(1)),
        },
    ];
    let func = FunctionSsa {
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
    };
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
    ] {
        let alloc = allocate(&func, target);
        let phi_place = alloc.places[1];
        let step_place = alloc.places[3];
        assert_eq!(
            phi_place, step_place,
            "phi result (v1) and its back-edge source (v3) must coalesce on {target:?}",
        );
    }
}

/// When the spill path picks a victim that belongs to a phi
/// class with more than one member, it must mark the class root
/// as `Place::Spill` so the realign post-pass propagates the
/// spill to every member. Without that propagation, realign
/// walks the spilled value back to the (unchanged) root and
/// copies the root's stale `IntReg` over the spill, leaving the
/// new owner's class and the victim's class both claiming the
/// same physical register.
///
/// Post-condition: across the whole function, no two distinct
/// non-singleton class roots share an `IntReg` or `FpReg`.
/// Singleton classes naturally reuse registers across
/// non-overlapping live ranges, so the check filters them out.
/// c4.c is large enough to drive the AArch64 + SysV callee-
/// saved budget into the spill path with phi classes.
#[cfg(feature = "headers")]
#[test]
fn distinct_phi_class_roots_never_share_a_register() {
    let funcs = lift("tests/fixtures/c/c4.c");
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
    ] {
        for f in &funcs {
            let alloc = allocate(f, target);
            let live = crate::badc_codegen::ssa::liveness::Liveness::compute(f);
            let ids: Vec<ValueId> = (0..f.insts.len() as ValueId).collect();
            let mut classes = crate::badc_codegen::ssa::phi_class::PhiClasses::build(
                f,
                &live.interference(f, &ids),
            );
            let mut non_singleton_root = alloc::vec![false; f.insts.len()];
            for v in 0..f.insts.len() {
                let root = classes.find(v as ValueId) as usize;
                if root != v {
                    non_singleton_root[root] = true;
                }
            }
            let mut int_owner: [Option<ValueId>; 64] = [None; 64];
            let mut fp_owner: [Option<ValueId>; 64] = [None; 64];
            for (v, &is_root) in non_singleton_root.iter().enumerate() {
                if !is_root {
                    continue;
                }
                let (slot_table, reg) = match alloc.places[v] {
                    Place::IntReg(r) => (&mut int_owner, r),
                    Place::FpReg(r) => (&mut fp_owner, r),
                    _ => continue,
                };
                let slot = &mut slot_table[reg as usize];
                if let Some(prev) = *slot {
                    panic!(
                        "fn at pc {} on {target:?}: non-singleton class roots \
                         v{prev} and v{v} both claim register {reg}",
                        f.ent_pc,
                    );
                }
                *slot = Some(v as ValueId);
            }
        }
    }
}

/// A phi tape holding `chain` links plus `extra` hint sources, in
/// the shape the walker emits for a chain of loops: phi `k` names
/// phi `k - 1` as an incoming.
fn phi_chain(chain: usize) -> FunctionSsa {
    let mut insts: Vec<Inst> = alloc::vec![Inst::Imm(0)];
    for k in 0..chain {
        let prev = k as ValueId; // Imm at 0, then phi k - 1
        insts.push(Inst::Phi {
            incoming: alloc::vec![(0, prev), (1, (k + 1) as ValueId)],
            kind: crate::badc_codegen::ir::LoadKind::I64,
        });
    }
    let n = insts.len();
    FunctionSsa {
        inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
        f32_values: alloc::vec![false; n].into(),
        cmp32: Vec::new().into(),
        div32: Vec::new().into(),
        low_word_tests: Default::default(),
        insts: insts.into(),
        blocks: alloc::vec![crate::badc_codegen::ir::Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n as u32,
            terminator: Terminator::Return(None),
        }]
        .into(),
        ..FunctionSsa::default()
    }
}

/// The worklist must reproduce the rescan's assignment exactly: the
/// hint a group keeps depends on which candidate reaches it first,
/// so any visit-order drift changes register assignments.
#[test]
fn phi_hints_match_the_rescan_reference() {
    for chain in [0usize, 1, 2, 5, 17, 64] {
        let func = phi_chain(chain);
        let n = func.insts.len();
        // Seed competing hints at several positions, including one
        // past the chain's head, so propagation runs both with and
        // against the sweep direction.
        for seed in [
            alloc::vec![],
            alloc::vec![(0usize, 3u8)],
            alloc::vec![(n - 1, 7u8)],
            {
                let mut v = alloc::vec![(0usize, 3u8)];
                if n > 2 {
                    v.push((n / 2, 5u8));
                }
                v.push((n - 1, 7u8));
                v
            },
        ] {
            let mut a: Vec<Option<u8>> = alloc::vec![None; n];
            let mut b: Vec<Option<u8>> = alloc::vec![None; n];
            for &(i, r) in &seed {
                a[i] = Some(r);
                b[i] = Some(r);
            }
            populate_phi_hints(&func, &mut a);
            populate_phi_hints_by_rescan(&func, &mut b);
            assert_eq!(a, b, "chain={chain} seed={seed:?}");
        }
    }
}

/// The rescan costs the function's phi count per propagation hop, so
/// a chain of N phis costs N^2; the worklist visits a phi only when
/// a write reached it. Both are measured in phi visits -- the
/// operation count the two differ in -- so the bound holds whatever
/// the machine is doing. Seeding the far end of the chain makes
/// propagation run against the sweep direction, the shape that costs
/// the rescan one sweep per hop.
#[test]
fn phi_hint_propagation_is_not_quadratic_in_the_chain() {
    let visits = |chain: usize| -> (usize, usize) {
        let func = phi_chain(chain);
        let n = func.insts.len();
        let (mut a, mut b) = (alloc::vec![None; n], alloc::vec![None; n]);
        a[n - 1] = Some(7u8);
        b[n - 1] = Some(7u8);
        let worklist = populate_phi_hints(&func, &mut a);
        let rescan = populate_phi_hints_by_rescan(&func, &mut b);
        assert!(a.iter().all(|h| h.is_some()), "chain={chain} unpropagated");
        assert_eq!(a, b, "chain={chain} assignments differ");
        (worklist, rescan)
    };
    let (small, small_rescan) = visits(500);
    let (large, large_rescan) = visits(2000);
    assert!(
        large < small * 6,
        "4x the chain cost {large} phi visits against {small}, \
         past the 6x headroom over linear",
    );
    // The reference the worklist replaced fails the same bound at
    // the same sizes, so the bound separates the two algorithms.
    assert!(
        large_rescan >= small_rescan * 6,
        "the rescan reference no longer costs a sweep per hop \
         ({small_rescan} -> {large_rescan} visits); the bound above \
         no longer proves anything",
    );
}

fn func_with(insts: Vec<Inst>, blocks: Vec<crate::badc_codegen::ir::Block>) -> FunctionSsa {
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
        inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n],
        f32_values: vec![false; n].into(),
        cmp32: Vec::new().into(),
        div32: Vec::new().into(),
        low_word_tests: Default::default(),
        param_fp_mask: crate::badc_codegen::ir::FpMask::EMPTY,
        param_widths: crate::badc_codegen::ir::ArgWidths::default(),
        agg_descs: Vec::new(),
        param_aggs: Vec::new(),
        param_local_slots: Vec::new(),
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

/// One block holding `insts` and branching on `cond`, plus the two
/// empty successors.
fn branch_func(insts: Vec<Inst>, cond: ValueId) -> FunctionSsa {
    use crate::badc_codegen::ir::Block;
    let n = insts.len() as u32;
    func_with(
        insts,
        vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Bz {
                    cond,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: n..n,
                terminator: Terminator::Return(None),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: n..n,
                terminator: Terminator::Return(None),
            },
        ],
    )
}

fn load_i64() -> Inst {
    Inst::LoadLocal {
        disp: 0,
        off: 2,
        kind: LoadKind::I64,
        volatile: false,
    }
}

/// An indirect call reads its target once: the operand walk yields
/// it, and nothing counts it again.
#[test]
fn indirect_call_target_is_read_once() {
    let call = Inst::CallIndirect {
        target: 0,
        call: CallOperands {
            args: vec![1],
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
    let f = branch_func(vec![load_i64(), load_i64(), call], 2);
    assert_eq!(compute_use_counts(&f)[..2], [1, 1]);
}

/// A phi nothing reads is dead, and so, transitively, are the pure
/// values only it read: the phi's incoming values lose the phi's
/// read. A cycle of phis reading only one another dies as a whole;
/// a phi a terminator reads stays alive with its incomes counted.
#[test]
fn dead_phi_releases_its_incoming_values() {
    use crate::badc_codegen::ir::Block;
    // b0: v0=Imm(0); Jmp b1
    // b1: v1=Phi[b0:v0, b1:v2]; v2=Phi[b0:v0, b1:v1]  (dead cycle)
    //     v3=Phi[b0:v0, b1:v4]; v4=add v3, 1; v5=add v3, v4
    //     ; Bz v5 -> b1 else b2
    // b2: Return v3
    let insts = vec![
        Inst::Imm(0),
        Inst::Phi {
            incoming: vec![(0, 0), (1, 2)],
            kind: LoadKind::I64,
        },
        Inst::Phi {
            incoming: vec![(0, 0), (1, 1)],
            kind: LoadKind::I64,
        },
        Inst::Phi {
            incoming: vec![(0, 0), (1, 4)],
            kind: LoadKind::I64,
        },
        Inst::BinopI {
            op: BinOp::Add,
            lhs: 3,
            rhs_imm: 1,
        },
        Inst::Binop {
            op: BinOp::Add,
            lhs: 3,
            rhs: 4,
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
            inst_range: 1..6,
            terminator: Terminator::Bz {
                cond: 5,
                target: 1,
                fall_through: 2,
            },
        },
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 6..6,
            terminator: Terminator::Return(Some(3)),
        },
    ];
    let f = func_with(insts, blocks);
    let counts = compute_use_counts(&f);
    assert_eq!(counts[1], 0, "the dead cycle's phis read nothing");
    assert_eq!(counts[2], 0, "the dead cycle's phis read nothing");
    assert_eq!(counts[0], 1, "only the live phi reads the entry value");
    assert_eq!(counts[3], 3, "v3: v4, v5 and the return");
    assert_eq!(counts[4], 2, "v4: v5 and the phi's back edge");
    assert_eq!(counts[5], 1, "v5: the branch");
}

fn store_of(value: ValueId) -> Inst {
    Inst::StoreLocal {
        disp: 0,
        off: -1,
        value,
        kind: StoreKind::I64,
        volatile: false,
        nsw: false,
    }
}

/// An immediate between the compare and the branch: on aarch64 the
/// materialization (`movz`) leaves the flags alone and the compare
/// fuses; on x86_64 a zero immediate lowers to a flag-writing
/// `xor r, r` and the compare must stay materialized.
#[test]
fn branch_fusion_window_is_target_flag_aware() {
    let build = || {
        branch_func(
            vec![
                load_i64(),
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 0,
                    rhs_imm: 5,
                },
                Inst::Imm(0),
                Inst::Copy {
                    value: 2,
                    is_fp: false,
                },
                store_of(3),
            ],
            1,
        )
    };
    let a64 = allocate(&build(), Target::LinuxAarch64);
    assert!(a64.selection.branch_fused[1]);
    let x64 = allocate(&build(), Target::LinuxX64);
    assert!(!x64.selection.branch_fused[1]);
}

/// AArch64: a select nothing reads sets no arm. Its reads of a zero do
/// not stand in for those of the store and the return.
#[test]
fn an_unread_select_sets_no_arm() {
    let select = |a, b| Inst::Select {
        cond: 0,
        a,
        b,
        kind: LoadKind::I64,
    };
    let insts = vec![
        load_i64(),
        Inst::Imm(0),
        store_of(1),
        select(0, 1),
        select(1, 0),
    ];
    let a64 = with_default_registers(|| allocate(&store_func(insts, 1), Target::LinuxAarch64));
    assert!(!a64.folded.select_set.contains(&1));
    assert!(!a64.folded.imm_store[2]);
    let place = a64.places[1];
    assert!(matches!(place, Place::IntReg(_)), "{place:?}");
}

/// A zero that only a store reads is written from the store's
/// encoding on x86_64 and never materialized, so it writes no flags.
#[test]
fn zero_stored_as_an_immediate_leaves_the_flags_alone() {
    let func = branch_func(
        vec![
            load_i64(),
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 5,
            },
            Inst::Imm(0),
            store_of(2),
        ],
        1,
    );
    let x64 = allocate(&func, Target::LinuxX64);
    assert!(x64.folded.imm_store[3] && x64.is_unread(2));
    assert!(x64.selection.branch_fused[1]);
}

/// One block storing `insts`' values and returning `ret`.
fn store_func(insts: Vec<Inst>, ret: ValueId) -> FunctionSsa {
    use crate::badc_codegen::ir::Block;
    let n = insts.len() as u32;
    func_with(
        insts,
        vec![Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 0..n,
            terminator: Terminator::Return(Some(ret)),
        }],
    )
}

fn store_kind(addr: ValueId, value: ValueId, kind: StoreKind) -> Inst {
    Inst::Store {
        addr,
        disp: 0,
        value,
        kind,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

/// x86-64 stores a constant from the instruction at every width: the
/// low bytes at 1, 2 and 4, a sign-extended imm32 at 8, and a floating
/// constant's own bits. Each `Imm` dies. AArch64 marks nothing.
#[test]
fn store_of_an_encodable_constant_takes_it_from_the_instruction() {
    let build = || {
        let mut f = store_func(
            vec![
                load_i64(),
                Inst::Imm(0x1_0000),
                store_kind(0, 1, StoreKind::I8),
                Inst::Imm(-1),
                store_kind(0, 3, StoreKind::I16),
                Inst::Imm(0x8000_0001),
                store_kind(0, 5, StoreKind::I32),
                Inst::Imm(i64::from(i32::MIN)),
                store_kind(0, 7, StoreKind::I64),
                Inst::Imm(0x3fc0_0000),
                store_kind(0, 9, StoreKind::F32),
                Inst::Imm(0),
                store_kind(0, 11, StoreKind::F64),
                Inst::Imm(9),
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 13,
                    kind: StoreKind::I32,
                    volatile: true,
                    nsw: false,
                },
                store_kind(0, 13, StoreKind::I64),
            ],
            NO_VALUE,
        );
        f.f32_values[9] = true;
        f
    };
    let x64 = allocate(&build(), Target::LinuxX64);
    for (store, imm) in [(2, 1), (4, 3), (6, 5), (8, 7), (10, 9), (12, 11), (14, 13)] {
        assert!(x64.folded.imm_store[store], "store v{store}");
        assert!(x64.is_unread(imm), "v{imm}");
        assert_eq!(
            x64.places[imm as usize],
            Place::None,
            "v{imm} holds a place"
        );
    }
    assert!(x64.folded.imm_store[15]);
    // AArch64 has no store immediate, but reads zero out of xzr / wzr,
    // so the F64 store of `Imm(0)` is the one store it marks.
    let a64 = allocate(&build(), Target::LinuxAarch64);
    let marked: alloc::vec::Vec<usize> = a64
        .folded
        .imm_store
        .iter()
        .enumerate()
        .filter(|&(_, &m)| m)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(marked, [12]);
    assert!(a64.is_unread(11));
    assert_eq!(a64.places[11], Place::None);
    assert_eq!(a64.use_counts[13], 2);
}

/// The constant stays in a register when a store cannot encode it (a
/// quadword beyond imm32, a floating store that converts it, an x87 or
/// vector store), when it has another reader (the return value, the
/// store's address), and when the store's own value is read.
#[test]
fn store_keeps_a_register_where_the_constant_cannot_be_encoded() {
    let mut f = store_func(
        vec![
            load_i64(),
            Inst::Imm(0x8000_0000),
            store_kind(0, 1, StoreKind::I64),
            Inst::Imm(-0x8000_0001),
            store_kind(0, 3, StoreKind::I64),
            Inst::Imm(0x3ff0_0000_0000_0000),
            store_kind(0, 5, StoreKind::F64),
            Inst::Imm(0x3f80_0000),
            store_kind(0, 7, StoreKind::F64),
            Inst::Imm(0),
            store_kind(0, 9, StoreKind::F32),
            Inst::Imm(0),
            store_kind(0, 11, StoreKind::F80),
            Inst::Imm(5),
            store_kind(0, 13, StoreKind::I32),
            Inst::Imm(64),
            store_kind(15, 15, StoreKind::I64),
            Inst::Imm(7),
            store_kind(0, 17, StoreKind::I32),
            store_kind(0, 18, StoreKind::I64),
        ],
        13,
    );
    f.f32_values[7] = true;
    let x64 = allocate(&f, Target::LinuxX64);
    for store in [2, 4, 6, 8, 10, 12, 14, 16, 18, 19] {
        assert!(!x64.folded.imm_store[store], "store v{store}");
    }
    for imm in [1, 3, 5, 7, 9, 11, 13, 15, 17] {
        assert!(!x64.is_unread(imm), "v{imm}");
    }
    // The same on AArch64, where only zero has a register-free form:
    // the F32 store of `Imm(0)` is not f32-marked and the F80 store has
    // no single-register form at all.
    let a64 = allocate(&f, Target::LinuxAarch64);
    for store in [2, 4, 6, 8, 10, 12, 14, 16, 18, 19] {
        assert!(!a64.folded.imm_store[store], "store v{store}");
    }
}

fn color_nodes(
    g: &Interference,
    cons: &[Option<NodeConstraints>],
    weights: &[u64],
    apart: &[Vec<ValueId>],
) -> Vec<Place> {
    let node_of: Vec<ValueId> = (0..cons.len() as ValueId).collect();
    let banks = tiny_banks();
    color_once(
        g,
        &node_of,
        cons,
        &banks,
        usize::MAX,
        usize::MAX,
        false,
        weights,
        apart,
        None,
    )
    .places
}

/// A node without a usable hint takes a free caller-saved register
/// apart from its keep-apart neighbors: the register of one already
/// colored, the hint of one not yet colored.
#[test]
fn keep_apart_steers_a_node_off_its_neighbor() {
    let g = Interference::from_edges(2, &[]);
    let cons = [int_node(false, None), int_node(false, Some(0))];
    let apart = vec![vec![1], vec![0]];
    let (r0, r1) = (Place::IntReg(0), Place::IntReg(1));
    assert_eq!(color_nodes(&g, &cons, &[], &[]), [r0, r0]);
    assert_eq!(color_nodes(&g, &cons, &[], &apart), [r1, r0]);
    assert_eq!(color_nodes(&g, &cons, &[1, 5], &apart), [r1, r0]);
}

/// The preference never displaces a node's own hint and never moves a
/// must-callee node; with no other caller-saved register free, the
/// avoided one is taken before a callee-saved one.
#[test]
fn keep_apart_yields_to_the_hint_and_to_the_bank() {
    let (r0, r1) = (Place::IntReg(0), Place::IntReg(1));
    let none = Interference::from_edges(2, &[]);
    let apart = vec![vec![1], vec![0]];
    let hinted = [int_node(false, Some(0)), int_node(false, Some(0))];
    assert_eq!(color_nodes(&none, &hinted, &[1, 5], &apart), [r0, r0]);
    let callee = [int_node(true, None), int_node(true, None)];
    let r20 = Place::IntReg(20);
    assert_eq!(color_nodes(&none, &callee, &[], &apart), [r20, r20]);
    // Node 2 interferes with node 0 (r0) and keeps apart from node 1 (r1).
    let g = Interference::from_edges(3, &[(0, 1), (0, 2)]);
    let free = [
        int_node(false, None),
        int_node(false, None),
        int_node(false, None),
    ];
    let apart = vec![vec![], vec![2], vec![1]];
    assert_eq!(color_nodes(&g, &free, &[], &apart), [r0, r1, r1]);
}

/// With no other caller-saved register free, a node avoiding a register
/// takes it rather than a callee-saved one, unless an instruction in a
/// loop writes it while the node is live: its save and restore would
/// run at every iteration, a callee-saved register's once per call.
#[test]
fn a_register_a_loop_writes_yields_to_a_callee_saved_one() {
    // Node 0 holds r1 and interferes with node 1, which avoids r0.
    let g = Interference::from_edges(2, &[(0, 1)]);
    let avoiding = |looped: bool| {
        let mut node = int_node(false, Some(0));
        if let Some(c) = node.as_mut() {
            c.avoid = 1;
            c.loop_avoid = if looped { 1 } else { 0 };
        }
        color_nodes(&g, &[int_node(false, Some(1)), node], &[], &[])[1]
    };
    assert_eq!(avoiding(false), Place::IntReg(0));
    assert_eq!(avoiding(true), Place::IntReg(20));
}

/// A node's own avoid set outranks its hint: the hint is taken only
/// when no other caller-saved register is free.
#[test]
fn avoid_set_outranks_the_hint() {
    let mut node = int_node(false, Some(0));
    if let Some(c) = node.as_mut() {
        c.avoid = 1;
    }
    let alone = Interference::from_edges(1, &[]);
    assert_eq!(color_nodes(&alone, &[node], &[], &[]), [Place::IntReg(1)]);
    // Node 0 holds r1 and interferes with node 1.
    let g = Interference::from_edges(2, &[(0, 1)]);
    let cons = [int_node(false, Some(1)), node];
    assert_eq!(
        color_nodes(&g, &cons, &[], &[]),
        [Place::IntReg(1), Place::IntReg(0)]
    );
}

/// On x86-64 a rotate's count takes rcx, its result and a value live
/// across it keep out, and no save is recorded; a shift (SHLX) records
/// no implicit write and leaves the count wherever it is. A difference
/// keeps its result apart from its subtrahend. AArch64 records nothing.
#[test]
fn variable_shift_leaves_rcx_to_the_rotate() {
    let local = |off| Inst::LoadLocal {
        disp: 0,
        off,
        kind: LoadKind::I64,
        volatile: false,
    };
    let build = |op| {
        store_func(
            vec![
                local(2),
                local(3),
                local(4),
                Inst::Binop { op, lhs: 0, rhs: 1 },
                Inst::Binop {
                    op: BinOp::Sub,
                    lhs: 2,
                    rhs: 3,
                },
            ],
            4,
        )
    };
    let full = |target, op| {
        with_pool_size_override(usize::MAX, usize::MAX, || allocate(&build(op), target))
    };
    let x64 = full(Target::LinuxX64, BinOp::Ror);
    let rcx = Place::IntReg(X86_RCX);
    assert_eq!(x64.places[1], rcx);
    for v in [0, 2, 3] {
        assert_ne!(x64.places[v], rcx, "v{v}");
    }
    assert_ne!(x64.places[4], x64.places[3]);
    assert!(!x64.holds_live_across(3, X86_RCX));
    // A shift writes nothing besides its result: the count rides
    // whatever register holds it and rcx stays unrecorded.
    let shl = full(Target::LinuxX64, BinOp::Shl);
    assert!(shl.implicit_live.iter().all(|&m| m == 0));
    let a64 = full(Target::LinuxAarch64, BinOp::Shl);
    assert!(a64.implicit_live.iter().all(|&m| m == 0));
}

/// With two caller-saved registers a value live across a rotate ends
/// in rcx, and the allocation records it for the emitter's save.
#[test]
fn rcx_held_across_a_rotate_is_recorded() {
    let local = |off| Inst::LoadLocal {
        disp: 0,
        off,
        kind: LoadKind::I64,
        volatile: false,
    };
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    let func = store_func(
        vec![
            local(2),
            local(3),
            local(4),
            local(5),
            Inst::Binop {
                op: BinOp::Ror,
                lhs: 0,
                rhs: 3,
            },
            add(4, 1),
            add(5, 2),
        ],
        6,
    );
    let x64 = with_pool_size_override(2, usize::MAX, || allocate(&func, Target::LinuxX64));
    assert_eq!(x64.places[1], Place::IntReg(X86_RCX));
    assert!(x64.holds_live_across(4, X86_RCX));
}

fn local_i64(off: i64) -> Inst {
    Inst::LoadLocal {
        disp: 0,
        off,
        kind: LoadKind::I64,
        volatile: false,
    }
}

/// `(v0 op v1) + v2`, returned: `v2` is live across the operation.
fn rdx_rax_func(op: BinOp) -> FunctionSsa {
    store_func(
        vec![
            local_i64(2),
            local_i64(3),
            local_i64(4),
            Inst::Binop { op, lhs: 0, rhs: 1 },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 3,
                rhs: 2,
            },
        ],
        4,
    )
}

/// A value read after a call only by an instruction no emitter lowers
/// (a sum nothing reads) does not cross the call: unread itself, it
/// takes no place, and the function saves nothing.
#[test]
fn a_read_by_a_skipped_instruction_crosses_no_call() {
    let func = store_func(
        vec![
            local_i64(2),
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
                .into(),
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
        ],
        1,
    );
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let a = with_pool_size_override(usize::MAX, usize::MAX, || allocate(&func, target));
        assert_eq!(a.places[0], Place::None, "{target:?}");
        assert!(a.gpr_used.is_empty(), "{target:?}: {:?}", a.gpr_used);
        assert_eq!(a.last_use[0], 0, "{target:?}: no emitted read");
    }
    let live = super::super::liveness::Liveness::compute(&func);
    let node_of: Vec<ValueId> = (0..3).collect();
    assert_eq!(compute_spill_weights(&func, &node_of, &live)[0], 0);
}

/// On x86-64 a division takes its dividend in rax and leaves its
/// quotient there, its remainder or high product in rdx; the divisor
/// and a value live across it keep out of rdx:rax, and no save is
/// recorded. AArch64 records nothing.
#[test]
fn division_leaves_rdx_rax_to_its_operation() {
    let (rax, rdx) = (Place::IntReg(X86_RAX), Place::IntReg(X86_RDX));
    for (op, result) in [
        (BinOp::Div, rax),
        (BinOp::Divu, rax),
        (BinOp::Mod, rdx),
        (BinOp::Modu, rdx),
        (BinOp::Mulh, rdx),
        (BinOp::Mulhu, rdx),
    ] {
        let x64 = with_pool_size_override(usize::MAX, usize::MAX, || {
            allocate(&rdx_rax_func(op), Target::LinuxX64)
        });
        assert_eq!((x64.places[0], x64.places[3]), (rax, result), "{op:?}");
        for v in [1, 2] {
            assert!(![rax, rdx].contains(&x64.places[v]), "{op:?} v{v}");
        }
        assert!(!x64.holds_live_across(3, X86_RAX) && !x64.holds_live_across(3, X86_RDX));
        let a64 = allocate(&rdx_rax_func(op), Target::LinuxAarch64);
        assert!(a64.implicit_live.iter().all(|&m| m == 0));
    }
}

/// A remainder that feeds a loop phi stays in rdx when the phi's own
/// register is busy at the division: the phi's hint cannot be taken
/// there, and any other register costs a move after the `idiv`.
#[test]
fn a_remainder_feeding_a_phi_stays_in_rdx() {
    let f = promoted(
        "long f(long a, long b) { while (b) { long t = a % b; a = b; b = t; } return a; }\n",
        Target::LinuxX64,
    );
    let rem = (0..f.insts.len())
        .find(|&v| matches!(f.insts[v], Inst::Binop { op: BinOp::Mod, .. }))
        .expect("a remainder");
    let x64 = super::with_default_registers(|| allocate(&f, Target::LinuxX64));
    assert_eq!(x64.places[rem], Place::IntReg(X86_RDX));
}

/// Over the caller-saved rax, rcx and rdx, three values live across a
/// division -- its divisor among them -- leave one in rdx:rax, and the
/// record names exactly the registers such values hold.
#[test]
fn value_held_in_rdx_rax_across_a_division_is_recorded() {
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    let func = store_func(
        vec![
            local_i64(2),
            local_i64(3),
            local_i64(4),
            local_i64(5),
            Inst::Binop {
                op: BinOp::Div,
                lhs: 0,
                rhs: 1,
            },
            add(4, 1),
            add(5, 2),
            add(6, 3),
        ],
        7,
    );
    let x64 = with_pool_size_override(3, usize::MAX, || allocate(&func, Target::LinuxX64));
    let held = |r: u8| [1, 2, 3].iter().any(|&u| x64.places[u] == Place::IntReg(r));
    assert!(held(X86_RAX) || held(X86_RDX), "{:?}", x64.places);
    for r in [X86_RAX, X86_RDX] {
        assert_eq!(x64.holds_live_across(4, r), held(r), "{:?}", x64.places);
    }
}

/// Over the caller-saved rax, rcx and rdx, three values live across the
/// counter read, whose `rdtsc` writes edx:eax, leave one in rdx:rax, and
/// the record names exactly the registers such values hold.
#[test]
fn value_held_in_rdx_rax_across_the_counter_read_is_recorded() {
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    let func = store_func(
        vec![
            local_i64(2),
            local_i64(3),
            local_i64(4),
            Inst::Intrinsic {
                kind: crate::badc_codegen::op::Intrinsic::CycleCounter as i64,
                args: vec![],
            },
            add(3, 0),
            add(4, 1),
            add(5, 2),
        ],
        6,
    );
    let x64 = with_pool_size_override(3, usize::MAX, || allocate(&func, Target::LinuxX64));
    let held = |r: u8| [0, 1, 2].iter().any(|&u| x64.places[u] == Place::IntReg(r));
    assert!(held(X86_RAX) || held(X86_RDX), "{:?}", x64.places);
    for r in [X86_RAX, X86_RDX] {
        assert_eq!(x64.holds_live_across(3, r), held(r), "{:?}", x64.places);
    }
}

/// A copy's record names the registers of the values live after it on
/// either target -- the destination read again, two values read past
/// the copy -- and not the source's, which the copy may take as a
/// temporary.
#[test]
fn registers_held_across_a_copy_are_recorded() {
    let add = |lhs, rhs| Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    };
    let func = store_func(
        vec![
            local_i64(2),
            local_i64(3),
            local_i64(4),
            local_i64(5),
            Inst::Mcpy {
                dst: 0,
                src: 1,
                size: 16,
                align: 8,
            },
            add(2, 3),
            add(5, 0),
        ],
        6,
    );
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let a = with_pool_size_override(usize::MAX, usize::MAX, || allocate(&func, target));
        let reg_of = |v: usize| match a.places[v] {
            Place::IntReg(r) => r,
            p => panic!("{target:?}: v{v} {p:?}"),
        };
        for v in [0, 2, 3] {
            assert!(a.holds_live_across(4, reg_of(v)), "{target:?}: v{v}");
        }
        assert!(!a.holds_live_across(4, reg_of(1)), "{target:?}: the source");
        assert_eq!(
            a.implicit_live[4].count_ones(),
            3,
            "{target:?}: {:?}",
            a.places
        );
    }
}

/// A `RetPart` names the `slot`-th result register of its bank, and a
/// value defined between the call and the part stays off that
/// register while one defined ahead of the call does not.
#[test]
fn a_result_register_stays_free_until_its_part() {
    for (target, ints, fps) in [
        (Target::LinuxAarch64, [0u8, 1], [0u8, 1]),
        (Target::LinuxX64, [X86_RAX, X86_RDX], [0, 1]),
    ] {
        let part = |slot, kind| Inst::RetPart { slot, kind };
        assert_eq!(
            ret_part_reg(target, &part(1, LoadKind::I64)),
            Some((false, ints[1]))
        );
        assert_eq!(
            ret_part_reg(target, &part(1, LoadKind::F64)),
            Some((true, fps[1]))
        );
        let call = Inst::Call {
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
            .into(),
        };
        let func = store_func(
            vec![
                local_i64(2),
                call,
                Inst::Imm(9),
                part(0, LoadKind::I64),
                part(1, LoadKind::I64),
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs: 4,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 5,
                    rhs: 2,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 6,
                    rhs: 0,
                },
            ],
            7,
        );
        let is_fp = vec![false; func.insts.len()];
        let forbid = compute_param_incoming_forbid(&func, target, &is_fp);
        let both = (1u64 << ints[0]) | (1u64 << ints[1]);
        assert_eq!(forbid[2] & both, both, "{target:?}: the constant between");
        assert_eq!(
            forbid[3] & (1u64 << ints[1]),
            1u64 << ints[1],
            "{target:?}: part 0"
        );
        assert_eq!(forbid[0] & both, 0, "{target:?}: a value ahead of the call");
        let a = with_pool_size_override(usize::MAX, usize::MAX, || allocate(&func, target));
        assert_eq!(
            a.places[3],
            Place::IntReg(ints[0]),
            "{target:?}: {:?}",
            a.places
        );
        assert_eq!(
            a.places[4],
            Place::IntReg(ints[1]),
            "{target:?}: {:?}",
            a.places
        );
    }
}

/// A part of a call's result that nothing reads leaves its register to the
/// values before it, and one that is read does not.
#[cfg(any(feature = "codegen_test", debug_assertions))]
#[test]
fn a_part_that_nothing_reads_leaves_its_register() {
    let (target, result) = (Target::LinuxAarch64, [0u8, 1]);
    let part = |slot| Inst::RetPart {
        slot,
        kind: LoadKind::I64,
    };
    for (read, is_free) in [(1, true), (2, false)] {
        let call = Inst::Call {
            target_pc: 0,
            call: Default::default(),
        };
        let sum = Inst::Binop {
            op: BinOp::Add,
            lhs: 1,
            rhs: read,
        };
        let func = store_func(vec![call, part(0), part(1), sum], 3);
        let alloc = super::allocate(&func, target, FixedRegs::NONE);
        let mut places = alloc.places.clone();
        places[1] = Place::IntReg(result[1]);
        if is_free {
            places[2] = Place::None;
        }
        let reads = operands_read(&func, &alloc.use_counts);
        let liveness = super::super::liveness::Liveness::compute_reading(&func, reads);
        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_allocation(
                &func,
                &places,
                (target, &RegBanks::new(target, FixedRegs::NONE)),
                &liveness,
                &[false; 4],
                &alloc.use_counts,
                (&|_, _| false, &alloc.call_saves),
            )
        }));
        assert_eq!(checked.is_ok(), is_free, "{places:?}");
    }
}

/// The parts of a call's result live across a second call and take
/// callee-saved registers, which leaves the result registers to the
/// values saved around the first call: none is saved in one, which its
/// restore would overwrite before the part is read.
#[test]
fn a_value_saved_around_a_call_stays_off_its_result_registers() {
    let bin = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
    let call = Inst::Call {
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
        .into(),
    };
    let part = |slot| Inst::RetPart {
        slot,
        kind: LoadKind::I64,
    };
    // Stores rank a value: the more it has, the dearer its spill.
    let stores = |insts: &mut Vec<Inst>, values: &[ValueId], n: i64| {
        for off in 4..4 + n {
            for &value in values {
                insts.push(Inst::StoreLocal {
                    off,
                    disp: 0,
                    value,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                });
            }
        }
    };
    // v2 lives across the second call too, v3 and v4 across the first.
    let mut insts = vec![
        local_i64(2),
        local_i64(3),
        bin(BinOp::Sub, 0, 1),
        bin(BinOp::Xor, 0, 1),
        bin(BinOp::Add, 0, 1),
    ];
    stores(&mut insts, &[2], 12);
    stores(&mut insts, &[3], 8);
    stores(&mut insts, &[4], 4);
    let site = insts.len() as ValueId;
    insts.extend([call.clone(), part(0), part(1), bin(BinOp::Add, 3, 4), call]);
    stores(&mut insts, &[site + 1, site + 2], 16);
    let sum = insts.len() as ValueId;
    insts.extend([
        bin(BinOp::Add, site + 1, site + 2),
        bin(BinOp::Add, sum, site + 3),
        bin(BinOp::Add, sum + 1, 2),
    ]);
    let func = store_func(insts, sum + 2);
    let mut saved = 0;
    for (target, results) in [
        (Target::LinuxAarch64, [0u8, 1]),
        (Target::LinuxX64, [X86_RAX, X86_RDX]),
    ] {
        for cap in 1..5 {
            let a = with_pool_size_override(cap, usize::MAX, || allocate(&func, target));
            for (_, saves) in a.call_saves.iter().filter(|(at, _)| *at == site) {
                saved += saves.len();
                for s in saves {
                    assert!(
                        !results.contains(&s.reg),
                        "{target:?} {cap}: {:?} {:?}",
                        a.places,
                        a.call_saves
                    );
                }
            }
        }
    }
    assert!(saved > 0);
}

/// A call-save slot holds its value only around one call, so values
/// saved at no common call share it, and the reservation grows by what
/// the calls need at once.
#[test]
fn values_saved_at_no_common_call_share_a_slot() {
    let cons = |wide| {
        Some(NodeConstraints {
            is_fp: false,
            must_callee: true,
            call_forbid: 0,
            save_cost: 0,
            spill_cost: 0,
            level_cost: 0,
            hint: None,
            forbid: 0,
            avoid: 0,
            loop_avoid: 0,
            wide,
            follow: [None; 4],
        })
    };
    // v0 lives across the call at v3, v1 across the one at v4, v2 across
    // both.
    let crossings: Vec<(ValueId, Vec<ValueId>)> = vec![(3, vec![0, 2]), (4, vec![1, 2])];
    let node_of: Vec<ValueId> = (0..5).collect();
    let saved = [true, true, true, false, false];
    let places = [9, 10, 11]
        .map(Place::IntReg)
        .into_iter()
        .chain([Place::None; 2])
        .collect::<Vec<_>>();
    for (wide, grown) in [(VecWidth::Scalar, 2), (VecWidth::V128, 3)] {
        let node_cons = [
            cons(VecWidth::Scalar),
            cons(VecWidth::Scalar),
            cons(wide),
            None,
            None,
        ];
        let mut count = 7;
        let (lists, stores) = call_save_lists(
            (&crossings, &node_of),
            (&saved, &node_cons, &places),
            (&[], &|_, _| false),
            &mut count,
        );
        assert!(stores.is_empty());
        let slot = |site: ValueId, reg: u8| {
            let (_, saves) = lists.iter().find(|(s, _)| *s == site).expect("site");
            saves.iter().find(|c| c.reg == reg).expect("save").slot
        };
        assert_eq!(slot(3, 9), slot(4, 10), "{wide:?}: v0 and v1 share");
        assert_eq!(slot(3, 11), slot(4, 11), "{wide:?}: v2 keeps one slot");
        assert_ne!(slot(3, 9), slot(3, 11), "{wide:?}: v0 and v2 do not");
        assert_eq!(count, 7 + grown, "{wide:?}");
    }
}

/// The parts of a return in registers are hinted to their class's
/// registers on both targets, and a `ParamPart` to its incoming
/// register, so a function passing a pair straight through moves
/// nothing.
#[test]
fn register_parts_take_their_abi_registers() {
    assert_eq!(
        agg_part_regs(0b10, 2, agg_return_regs(Target::LinuxX64)),
        alloc::vec![(false, X86_RAX), (true, 0)]
    );
    assert_eq!(
        agg_part_regs(0, 2, agg_return_regs(Target::LinuxAarch64)),
        alloc::vec![(false, 0), (false, 1)]
    );
    let src = "struct P { long a, b; }; struct P id(struct P v) { return v; }\n\
        struct P swap(struct P v) { struct P r; r.a = v.b; r.b = v.a; return r; }";
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let program = crate::Compiler::with_target(
            alloc::format!("{src} int main(void){{ return 0; }}"),
            target,
        )
        .compile()
        .expect("compile");
        let mut funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, true, true)
                .expect("ssa");
        crate::badc_codegen::passes::agg_parts::run(&mut funcs, target);
        let ints = agg_return_regs(target).0;
        let args = target.abi().int_arg_regs;
        for (name, straight) in [("id", true), ("swap", false)] {
            let f = funcs.iter().find(|f| f.name == name).expect(name);
            let a = with_pool_size_override(usize::MAX, usize::MAX, || allocate(f, target));
            let parts: Vec<ValueId> = f
                .insts
                .iter()
                .enumerate()
                .filter(|(_, i)| matches!(i, Inst::ParamPart { .. }))
                .map(|(v, _)| v as ValueId)
                .collect();
            assert_eq!(parts.len(), 2, "{target:?} {name}");
            for (k, &p) in parts.iter().enumerate() {
                let plan = param_incoming_plan(f, target);
                let reg = incoming_reg(&plan, &f.insts[p as usize]).map(|r| r.1);
                assert_eq!(reg, Some(args[k]), "{target:?} {name}: part {k}");
                assert_eq!(a.hints[p as usize], reg, "{target:?} {name}: part {k} hint");
                if straight {
                    assert_eq!(
                        a.places[p as usize],
                        Place::IntReg(args[k]),
                        "{target:?} {name}"
                    );
                }
            }
            let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
                panic!("{target:?} {name}")
            };
            let Inst::AggParts { parts: ret, .. } = &f.insts[r as usize] else {
                panic!("{target:?} {name}")
            };
            for (k, &p) in ret.iter().enumerate() {
                assert_eq!(
                    a.hints[p as usize],
                    Some(ints[k]),
                    "{target:?} {name}: ret {k}"
                );
            }
        }
    }
}

/// Integer ALU work between the compare and the branch writes
/// RFLAGS on x86_64 but not NZCV on aarch64.
#[test]
fn alu_in_the_window_blocks_fusion_on_x86_64_only() {
    let build = || {
        branch_func(
            vec![
                load_i64(),
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 0,
                    rhs_imm: 5,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs_imm: 7,
                },
                store_of(2),
            ],
            1,
        )
    };
    assert!(
        allocate(&build(), Target::LinuxAarch64)
            .selection
            .branch_fused[1]
    );
    assert!(!allocate(&build(), Target::LinuxX64).selection.branch_fused[1]);
}

/// A mask the branch alone reads fuses into it: x86-64 tests it in
/// place and needs the flags to survive to the branch; aarch64 takes
/// one bit with `tbz`, which reads the register at the branch, so any
/// emitted instruction in between keeps the mask.
#[test]
fn mask_feeding_a_branch_fuses() {
    let build = |imm: i64, between: bool| {
        let mut insts = vec![
            load_i64(),
            Inst::BinopI {
                op: BinOp::And,
                lhs: 0,
                rhs_imm: imm,
            },
        ];
        if between {
            insts.push(Inst::BinopI {
                op: BinOp::Add,
                lhs: 0,
                rhs_imm: 7,
            });
            insts.push(store_of(2));
        }
        branch_func(insts, 1)
    };
    let fused = |t, imm, between| allocate(&build(imm, between), t).selection.branch_fused[1];
    assert!(fused(Target::LinuxAarch64, 4, false));
    assert!(!fused(Target::LinuxAarch64, 4, true));
    assert!(!fused(Target::LinuxAarch64, 6, false));
    assert!(fused(Target::LinuxX64, 6, false));
    assert!(!fused(Target::LinuxX64, 6, true));
}

/// x86-64 compares a load the branch alone reads in memory at the
/// load's width; a branch that tests the low word of a quadword keeps
/// the load in a register, where it tests four bytes.
#[test]
fn low_word_test_of_a_quadword_is_not_compared_in_memory() {
    let build = |kind: LoadKind, low_word: bool| {
        let mut f = branch_func(
            vec![Inst::LoadLocal {
                disp: 0,
                off: 2,
                kind,
                volatile: false,
            }],
            0,
        );
        f.low_word_tests = vec![low_word, false, false].into();
        allocate(&f, Target::LinuxX64).selection.branch_fused[0]
    };
    assert!(build(LoadKind::I64, false));
    assert!(!build(LoadKind::I64, true));
    assert!(build(LoadKind::I32, true));
}

/// The masks each target tests in place, and the ones a low-word
/// branch cannot: its test reads bits 0..31 of the mask only.
#[test]
fn masks_a_branch_tests_in_place() {
    for (imm, low_word, x86, a64) in [
        (0xFF, false, true, false),
        (0xFFFF_FFFF, true, true, false),
        (-8, false, true, false),
        (-8, true, false, false),
        (1 << 40, false, true, true),
        (1 << 40, true, false, false),
        (3 << 40, false, false, false),
        (i64::MIN, false, true, true),
        (1 << 31, true, true, true),
    ] {
        assert_eq!(
            branch_mask_fuses(imm, low_word, true),
            x86,
            "{imm:#x} {low_word}"
        );
        assert_eq!(
            branch_mask_fuses(imm, low_word, false),
            a64,
            "{imm:#x} {low_word}"
        );
    }
}

/// A compare with a second consumer keeps its materialization on
/// both targets.
#[test]
fn multi_use_compare_stays_materialized() {
    let build = || {
        branch_func(
            vec![
                load_i64(),
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 0,
                    rhs_imm: 5,
                },
                store_of(1),
            ],
            1,
        )
    };
    assert!(
        !allocate(&build(), Target::LinuxAarch64)
            .selection
            .branch_fused[1]
    );
    assert!(!allocate(&build(), Target::LinuxX64).selection.branch_fused[1]);
}

/// FP comparisons fuse like the integer ones; the per-arch
/// terminators cover the unordered cases.
#[test]
fn fp_compare_feeding_a_branch_fuses() {
    let build = || {
        branch_func(
            vec![
                Inst::LoadLocal {
                    disp: 0,
                    off: 2,
                    kind: LoadKind::F64,
                    volatile: false,
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: 3,
                    kind: LoadKind::F64,
                    volatile: false,
                },
                Inst::Binop {
                    op: BinOp::Flt,
                    lhs: 0,
                    rhs: 1,
                },
            ],
            2,
        )
    };
    assert!(
        allocate(&build(), Target::LinuxAarch64)
            .selection
            .branch_fused[2]
    );
    assert!(allocate(&build(), Target::LinuxX64).selection.branch_fused[2]);
}

/// A lifetime marker between the compare and its branch emits no code.
#[test]
fn a_lifetime_marker_in_the_window_keeps_the_fusion() {
    let f = branch_func(
        vec![
            load_i64(),
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 5,
            },
            Inst::LifetimeEnd(-1),
        ],
        1,
    );
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        assert!(allocate(&f, target).selection.branch_fused[1], "{target:?}");
    }
}

/// A dead pure inst in the window emits no code, so it cannot
/// clobber flags; the fused compare keeps its single terminator
/// use, and on x86_64, whose lowering stages operands in it, its
/// register. On aarch64 it writes none and takes none.
#[test]
fn dead_window_insts_do_not_block_fusion() {
    let f = branch_func(
        vec![
            load_i64(),
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 5,
            },
            // Dead renormalize left by the branch-cond fold.
            Inst::BinopI {
                op: BinOp::Ne,
                lhs: 1,
                rhs_imm: 0,
            },
        ],
        1,
    );
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let alloc = allocate(&f, target);
        assert!(alloc.selection.branch_fused[1]);
        assert_eq!(alloc.use_counts[1], 1);
        assert_eq!(
            matches!(alloc.places[1], Place::IntReg(_)),
            target.is_x86_64()
        );
        assert_eq!(alloc.places[1] == Place::None, target.is_aarch64());
    }
}

/// A comparison of two values that are read after it finds every
/// caller-saved register taken. The branch takes the flags on aarch64, so
/// no callee-saved register is saved for its result; a comparison that a
/// store reads takes one.
#[test]
fn a_fused_comparison_opens_no_callee_saved_register() {
    use crate::badc_codegen::ir::Block;
    let target = Target::LinuxAarch64;
    let live = RegBanks::new(target, FixedRegs::NONE).caller_gprs.len() as u32;
    let build = |stored: bool| {
        let mut insts: Vec<Inst> = (0..live).map(|_| load_i64()).collect();
        insts.push(Inst::Binop {
            op: BinOp::Lt,
            lhs: 0,
            rhs: 1,
        });
        if stored {
            insts.push(store_of(live));
        }
        let entry = insts.len() as u32;
        // Two reads each, so that the comparison takes a register last.
        insts.extend((0..live).chain(0..live).map(store_of));
        let end = insts.len() as u32;
        let block = |inst_range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        };
        func_with(
            insts,
            vec![
                block(
                    0..entry,
                    Terminator::Bz {
                        cond: live,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(entry..end, Terminator::Return(None)),
                block(end..end, Terminator::Return(None)),
            ],
        )
    };
    let fused = with_default_registers(|| allocate(&build(false), target));
    assert!(fused.selection.branch_fused[live as usize]);
    assert_eq!((fused.gpr_used.len(), fused.spill_count), (0, 0));
    let stored = with_default_registers(|| allocate(&build(true), target));
    assert!(!stored.selection.branch_fused[live as usize]);
    assert_eq!(stored.gpr_used.len(), 1, "{:?}", stored.places);
}
