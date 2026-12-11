//! End-to-end tests of the Rust frontend, organized by feature domain.

mod core_lang;
mod drops_alloc_std;
mod generics_closures;
mod regressions;
mod traits_const_dyn;

use crate::{NativeOptions, Vm, jit_run_with_options};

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

fn run_rust_both(src: &str, expected: i64) {
    let prog = compile_ok(src);
    let vm_res = Vm::new(prog.clone()).run().expect("VM failed");
    assert_eq!(vm_res, expected, "VM mismatch");
    let mut opts = NativeOptions::new();
    opts.verify_ssa = true;
    let jit_res =
        i64::from(jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("JIT -O0 failed"));
    assert_eq!(jit_res, expected, "JIT -O0 mismatch");
    let mut opt_opts = NativeOptions::new().with_optimize();
    opt_opts.verify_ssa = true;
    let jit_opt =
        i64::from(jit_run_with_options(&prog, &[], opt_opts, &mut |_| {}).expect("JIT -O failed"));
    assert_eq!(jit_opt, expected, "JIT -O mismatch");
}

fn expect_compile_err(src: &str, needle: &str) {
    match compile_source(src) {
        Ok(_) => panic!("expected compile error containing `{needle}`, but compilation succeeded"),
        Err(errs) => {
            let rendered = format_errors(src, &errs);
            assert!(
                rendered.contains(needle),
                "expected error containing `{needle}`, got:\n{rendered}"
            );
        }
    }
}
