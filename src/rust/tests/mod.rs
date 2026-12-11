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
    let owned = alloc::string::String::from(src);
    with_large_stack(move || {
        let prog = compile_ok(&owned);
        let vm_res = Vm::new(prog.clone()).run().expect("VM failed");
        assert_eq!(vm_res, expected, "VM mismatch");
        let mut opts = NativeOptions::new();
        opts.verify_ssa = true;
        let jit_res =
            i64::from(jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("JIT -O0 failed"));
        assert_eq!(jit_res, expected, "JIT -O0 mismatch");
        let mut opt_opts = NativeOptions::new().with_optimize();
        opt_opts.verify_ssa = true;
        let jit_opt = i64::from(
            jit_run_with_options(&prog, &[], opt_opts, &mut |_| {}).expect("JIT -O failed"),
        );
        assert_eq!(jit_opt, expected, "JIT -O mismatch");
    });
}

fn expect_compile_err(src: &str, needle: &str) {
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
