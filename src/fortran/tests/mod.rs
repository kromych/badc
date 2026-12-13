//! Unit and execution tests for the Fortran 90/77 frontend.

mod lexer;
mod modfile;
mod parser;
mod run;
mod sema;

use super::*;
use crate::fortran::lexer::lex;
use crate::fortran::token::TokenKind;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

#[cfg(all(feature = "std", feature = "optimizer"))]
fn run_all_opts(src: &str, opts: &CompileOptions) -> i64 {
    let prog = compile_source_with_options(src, opts).unwrap_or_else(|errs| {
        let map = LineMap::new(src);
        let msg: Vec<String> = errs
            .iter()
            .map(|e| e.to_diagnostic("<test>", src, &map).to_string())
            .collect();
        panic!("Fortran compile failed:\n{}", msg.join("\n"));
    });
    let vm_res = crate::Vm::new(prog.clone())
        .run()
        .unwrap_or_else(|e| panic!("VM execution failed: {e}"));
    let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
    let jit_o0 = crate::jit_run_with_options(
        &prog,
        &[String::from("test")],
        crate::NativeOptions::new().with_verify_ssa(),
        &mut ignore_diag,
    )
    .unwrap_or_else(|e| panic!("JIT -O0 failed: {e}"));
    let jit_opt = crate::jit_run_with_options(
        &prog,
        &[String::from("test")],
        crate::NativeOptions::new()
            .with_optimize()
            .with_verify_ssa(),
        &mut ignore_diag,
    )
    .unwrap_or_else(|e| panic!("JIT -O failed: {e}"));
    assert_eq!(vm_res as i32, jit_o0, "VM ({vm_res}) != JIT -O0 ({jit_o0})");
    assert_eq!(jit_o0, jit_opt, "JIT -O0 ({jit_o0}) != JIT -O ({jit_opt})");
    vm_res
}

#[cfg(all(feature = "std", not(feature = "optimizer")))]
fn run_all_opts(src: &str, opts: &CompileOptions) -> i64 {
    let prog = compile_source_with_options(src, opts).expect("compile ok");
    crate::Vm::new(prog).run().expect("vm ok")
}

#[cfg(feature = "std")]
fn run_all(src: &str) -> i64 {
    run_all_opts(src, &CompileOptions::default())
}

#[cfg(feature = "std")]
fn run_fixed(src: &str) -> i64 {
    let opts = CompileOptions::default().with_form(SourceForm::Fixed { line_length: 72 });
    run_all_opts(src, &opts)
}

/// Preprocess, parse and analyze `src` as `compile_source` does, without lowering.
fn analyze(src: &str) -> Result<(), Vec<FortranError>> {
    analyze_source_with_options(src, &CompileOptions::default()).map(|_| ())
}

/// Each `(label, source)` of `cases` fails analysis.
fn assert_rejected(cases: &[(&str, &str)]) {
    for (label, src) in cases {
        assert!(analyze(src).is_err(), "{label}: accepted:\n{src}");
    }
}

/// A directory under the system temporary directory for one test's files,
/// removed with its contents when dropped.
#[cfg(feature = "std")]
struct ScratchDir(std::path::PathBuf);

#[cfg(feature = "std")]
impl ScratchDir {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("badc-fortran-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        Self(dir)
    }

    /// The path of file `name` in the directory, as a program spells it.
    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

#[cfg(feature = "std")]
impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
