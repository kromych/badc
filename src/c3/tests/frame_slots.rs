//! The C3 frontend's contract with the shared frame passes.

use super::{
    CompileOptions, LowerOptions, Target, analyze, compile_source_with_options, lower_to_program,
    run_all,
};
use crate::badc_codegen::{ir::Inst, ssa};
use alloc::vec::Vec;

const TARGETS: [Target; 3] = [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64];

#[test]
fn disjoint_locals_share_storage_and_the_parameter_keeps_its_home() {
    let src = r#"
        fn int chain(int n) {
            int a = n + 1;
            int b = a + 2;
            int c = b + 3;
            int d = c + 4;
            return d + 5;
        }
        fn int main() => chain(27);
    "#;
    assert_eq!(run_all(src), 42);
    for target in TARGETS {
        let opts = CompileOptions::default()
            .with_target(target)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let mut funcs = ssa::bodies::prebuilt(&prog).to_vec();
        let idx = funcs
            .iter()
            .position(|f| f.name.ends_with("_chain"))
            .unwrap();
        let pc = funcs[idx].ent_pc;
        let before = funcs[idx].locals;
        let param = prog
            .variables
            .iter()
            .find(|v| v.function_bc_pc as usize == pc && v.is_parameter && v.name == "n")
            .unwrap();
        let moves = ssa::slot_coalesce::run_with_parameters(
            &mut funcs,
            false,
            Default::default(),
            &prog.variables,
        );
        assert!(funcs[idx].locals < before, "{target:?}: {before} cells");
        assert_ne!(moves[&pc].get(param.fp_slot), Some(None), "{target:?}");
    }
}

#[test]
fn hidden_returns_have_distinct_slots_and_live_addresses_survive_calls() {
    let src = r#"
        struct Boxed { long a; long b; long c; long d; }
        fn Boxed make(long n) { return { n, n+1, n+2, n+3 }; }
        fn long read(Boxed* p) => p.a + p.d;
        fn int main() {
            Boxed first = make(8);
            Boxed* held = &first;
            Boxed second = make(10);
            return (int)(read(held) + second.a + second.d);
        }
    "#;
    assert_eq!(run_all(src), 42);
    for target in TARGETS {
        let opts = CompileOptions::default()
            .with_target(target)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let funcs = ssa::bodies::prebuilt(&prog);
        let make = funcs.iter().find(|f| f.name.ends_with("_make")).unwrap();
        let slots = funcs
            .iter()
            .flat_map(|f| f.insts.iter())
            .filter_map(|inst| match inst {
                Inst::Call { target_pc, call } if *target_pc == make.ent_pc => {
                    Some(call.ret_slot_local)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(slots.len(), 2, "{target:?}");
        assert!(slots.iter().all(|&slot| slot < 0), "{target:?}");
        assert_ne!(slots[0], slots[1], "{target:?}");
    }
}

#[test]
fn fixed_frames_are_isolated_from_movable_callers() {
    let mut src = alloc::string::String::from(
        r#"
        fn int plain(int* p) => *p;
        fn int load(int* p) => $$volatile_load(p);
        fn void save(int* p) { $$volatile_store(p, 9); }
    "#,
    );
    if cfg!(feature = "inline-asm") {
        src.push_str(
            r#"
            fn void raw() @naked { asm("ret"); }
            fn void block() { asm("nop"); }
        "#,
        );
    }
    let opts = CompileOptions::default()
        .with_target(Target::LinuxX64)
        .with_stdlib(false);
    let prog = compile_source_with_options(&src, &opts).unwrap();
    let funcs = ssa::bodies::prebuilt(&prog);
    for f in funcs {
        if f.name.ends_with("_plain") {
            assert_eq!(f.synthetic_base, 0);
            assert!(!f.is_noinline);
        } else {
            assert!(f.synthetic_base < 0 && f.is_noinline, "{}", f.name);
        }
    }
    // Standalone HIR has lost volatile qualifiers.
    let typed = analyze(&src).unwrap();
    let prog = lower_to_program(&typed, Target::LinuxX64, LowerOptions::default());
    let raw = ssa::bodies::prebuilt(&prog);
    assert_eq!(raw.len(), funcs.len());
    assert!(raw.iter().all(|f| f.synthetic_base < 0 && f.is_noinline));
}

#[test]
fn generated_entry_and_test_wrappers_use_the_builder_frame() {
    for (test, src) in [
        (false, "fn int main() => 0;"),
        (true, "fn void check() @test { }"),
    ] {
        let opts = CompileOptions::default()
            .with_test_mode(test)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let entry = ssa::bodies::prebuilt(&prog)
            .iter()
            .find(|f| f.ent_pc == prog.entry_pc)
            .expect("entry wrapper");
        assert_eq!(entry.synthetic_base, 0);
    }
}

#[test]
fn only_private_argument_copies_are_reusable_after_a_call() {
    let src = r#"
        struct Boxed { long a; long b; long c; long d; }
        fn long consume(Boxed copy, Boxed* source) {
            copy.a++;
            source.b++;
            return copy.a + source.b;
        }
        fn int main() {
            Boxed item = { 7, 0, 0, 0 };
            long a = consume(item, &item);
            long b = consume(item, &item);
            long c = consume(item, &item);
            long d = consume(item, &item);
            return (int)(a + b + c + d + item.a - 7);
        }
    "#;
    assert_eq!(run_all(src), 42);
    for target in [
        Target::LinuxAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default()
            .with_target(target)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let mut funcs = ssa::bodies::prebuilt(&prog).to_vec();
        let caller = funcs
            .iter()
            .find(|f| {
                f.insts
                    .iter()
                    .any(|inst| matches!(inst, Inst::LifetimeEnd(_)))
            })
            .expect("caller owns ABI copies");
        let pc = caller.ent_pc;
        let copies: Vec<_> = caller
            .insts
            .iter()
            .filter_map(|inst| match inst {
                Inst::LifetimeEnd(slot) => Some(*slot),
                _ => None,
            })
            .collect();
        assert_eq!(copies.len(), 4, "{target:?}");
        let moves = ssa::slot_coalesce::run(&mut funcs, true, Default::default());
        for slot in copies {
            assert_eq!(moves[&pc].get(slot), Some(None), "{target:?}");
        }
    }
}
