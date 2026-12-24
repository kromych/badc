//! End-to-end tests of the Rust frontend, organized by feature domain.

mod arithmetic;
mod core_lang;
mod drops_alloc_std;
mod generics_closures;
mod layout;
mod reference;
mod regressions;
mod traits_const_dyn;

use crate::{
    NativeOptions, OutputKind, Target, Vm, emit_native_with_options, jit_run_with_options,
};

use super::*;

fn format_errors(src: &str, errs: &[RustError]) -> alloc::string::String {
    let map = LineMap::new(src);
    let mut out = alloc::string::String::new();
    for e in errs {
        out.push_str(&e.render_rich("<test>", src, &map));
    }
    out
}

fn compile_ok(src: &str) -> crate::Program {
    compile_source(src).unwrap_or_else(|errs| {
        panic!("Rust compile failed:\n{}", format_errors(src, &errs));
    })
}

fn with_large_stack(f: impl FnOnce() + Send + 'static) {
    let handle = std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(f)
        .expect("spawn rust test thread");
    if let Err(payload) = handle.join() {
        std::panic::resume_unwind(payload);
    }
}

fn run_rust_both(src: &str, expected: i64) {
    if reference::requested() {
        return reference::run(src, expected);
    }
    let owned = alloc::string::String::from(src);
    with_large_stack(move || {
        let prog = compile_ok(&owned);
        let vm_res = Vm::new(prog.clone()).run().expect("VM failed");
        assert_eq!(vm_res, expected, "VM mismatch");
        run_jit(&prog, expected);
    });
}

/// Runs a program that catches panics. That takes a non-local jump, which the VM does not have.
fn run_rust_jit(src: &str, expected: i64) {
    if reference::requested() {
        return reference::run(src, expected);
    }
    let owned = alloc::string::String::from(src);
    with_large_stack(move || run_jit(&compile_ok(&owned), expected));
}

fn run_jit(prog: &crate::Program, expected: i64) {
    for (mut opts, level) in [
        (NativeOptions::new(), "-O0"),
        (NativeOptions::new().with_optimize(), "-O"),
    ] {
        opts.verify_ssa = true;
        let res = jit_run_with_options(prog, &[], opts, &mut |_| {})
            .unwrap_or_else(|e| panic!("JIT {level} failed: {e:?}"));
        assert_eq!(i64::from(res), expected, "JIT {level} mismatch");
    }
}

/// Compiles `src` to a relocatable object for each target.
fn compile_for(targets: &'static [Target], src: &'static str) {
    if reference::requested() {
        for &target in targets {
            reference::check(src, Some(target), &[]).unwrap_or_else(|e| panic!("{target:?}: {e}"));
        }
        return;
    }
    with_large_stack(move || {
        for &target in targets {
            let opts = CompileOptions::default().with_target(target);
            let prog = compile_source_with_options(src, &opts).unwrap_or_else(|e| {
                panic!("compile failed for {target:?}:\n{}", format_errors(src, &e));
            });
            let mut opts = NativeOptions::new().with_optimize();
            opts.output_kind = OutputKind::Relocatable;
            opts.verify_ssa = true;
            let object = emit_native_with_options(&prog, target, opts)
                .unwrap_or_else(|e| panic!("emit_native failed for {target:?}: {e}"));
            assert!(!object.is_empty());
        }
    });
}

fn expect_compile_err(src: &str, needle: &str) {
    if reference::requested() {
        let accepted = reference::check(src, None, &[]).is_ok();
        assert!(!accepted, "rustc accepts it");
        return;
    }
    let owned = alloc::string::String::from(src);
    let want = alloc::string::String::from(needle);
    with_large_stack(move || match compile_source(&owned) {
        Ok(_) => panic!("expected compile error containing `{want}`, but compilation succeeded"),
        Err(errs) => {
            let rendered = format_errors(&owned, &errs);
            assert!(
                rendered.contains(&want),
                "expected error containing `{want}`, got:\n{rendered}"
            );
        }
    });
}
