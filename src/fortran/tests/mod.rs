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

/// Format specifications and whether they are valid: the compile-time check and the format
/// engine, with the check of a format given at run time, have to agree on each.
const FORMAT_CORPUS: &[(&str, bool)] = &[
    ("(I5)", true),
    ("(I5.3,I0,I0.0)", true),
    ("(B8,O8.3,Z4,B0)", true),
    ("(F8.3,F0.2,D15.6)", true),
    ("(E12.4,E12.4E3,ES10.2,EN12.3E2,EX20.5)", true),
    ("(G12.4,G0,G0.5,G12.4E2)", true),
    ("(L,L3,A,A10)", true),
    ("(3I4,2(I3,1X),4(2(I1)))", true),
    ("(I3,/,I3,3/,5X,I3)", true),
    ("(I2,X,I2)", true),
    ("(T10,I2,TL3,TR2,TL1)", true),
    ("(SP,I3,SS,I3,S,I3,BN,BZ)", true),
    ("(RU,RD,RZ,RN,RC,RP,DC,F8.2,DP)", true),
    ("(2P,E12.4,-1P,F8.2,+1P,F8.2,0P)", true),
    ("('it''s',I2,\"q\"\"\",3Habc)", true),
    ("(I3:,I3$,I3)", true),
    ("(1PF6.2,1P2E9.2,1P/,1P:,1P,I3,-2P EN9.2)", true),
    ("(I3 I4,'a'I2,2(I1)I1)", true),
    ("(G0.1)", true),
    ("( 1x, i 1 2 , s p, e n 9 . 2 , r u )", true),
    ("(I3) trailing text", true),
    ("(A,*(I3))", true),
    ("( * ( 5X, 2I3 / ) )", true),
    ("(*(I3,*(I2)))", true),
    ("(*(I3),A)", true),
    (
        "(999999999I3,2147483647(I2),I2147483647,E9.2147483647E2147483647)",
        true,
    ),
    ("(2147483647X,T2147483647,-2147483647P)", true),
    ("I5", false),
    ("(I5", false),
    ("(I)", false),
    ("(F8)", false),
    ("(F)", false),
    ("(E10)", false),
    ("(G12)", false),
    ("(I5.6)", false),
    ("(0I3)", false),
    ("(-2I3)", false),
    ("(+X)", false),
    ("(P)", false),
    ("(T)", false),
    ("(T0)", false),
    ("(RQ)", false),
    ("(A0)", false),
    ("(E10.3E0)", false),
    ("(K5)", false),
    ("('abc)", false),
    ("(10Habc)", false),
    ("(DT)", false),
    ("(I3,(I2)", false),
    ("(F8.)", false),
    ("(2147483648I3)", false),
    ("(T2147483648)", false),
    ("(*I3)", false),
    ("(2*(I3))", false),
    ("(*)", false),
    ("(*(5X,:))", false),
    ("(TL0,I3)", false),
    ("(TR0)", false),
    ("(G0.0)", false),
    ("(G0.3E2)", false),
    ("(,I3)", false),
    ("(I3,)", false),
    ("(I3,,I4)", false),
    ("(1PI3)", false),
    ("(1P'a')", false),
    ("(1P2/)", false),
    ("(I3,\\)", false),
];

// Every complete Fortran program closes its units at exit, including
// programs without I/O. The linker supplies that runtime and the format engine.
#[cfg(all(feature = "linker", feature = "optimizer"))]
fn run_all_opts(src: &str, opts: &CompileOptions) -> i64 {
    let prog = compile_source_with_options(src, opts).unwrap_or_else(|errs| {
        let map = LineMap::new(src);
        let msg: Vec<String> = errs
            .iter()
            .map(|e| e.to_diagnostic("<test>", src, &map).to_string())
            .collect();
        panic!("Fortran compile failed:\n{}", msg.join("\n"));
    });
    let vm_res = vm_run(prog.clone()).unwrap_or_else(|e| panic!("VM execution failed: {e}"));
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

#[cfg(all(feature = "linker", not(feature = "optimizer")))]
fn run_all_opts(src: &str, opts: &CompileOptions) -> i64 {
    let prog = compile_source_with_options(src, opts).expect("compile ok");
    vm_run(prog).expect("vm ok")
}

/// Run `prog` in the VM with the C library sources a link offers, as the CLI does: they
/// hold the format engine.
#[cfg(feature = "linker")]
fn vm_run(prog: crate::Program) -> Result<i64, crate::C5Error> {
    let opts = crate::CompileOptions::default();
    let sources = crate::OnDemandSources::new(prog.target, opts);
    crate::Vm::with_sources(prog, crate::StdHost::default(), &sources).run()
}

/// Preprocessing and module tests exercise the whole frontend even when
/// the runtime needed to check the program's exit status is absent.
#[cfg(not(feature = "linker"))]
fn check_program(src: &str, opts: &CompileOptions, _status: i64) {
    compile_source_with_options(src, opts).expect("compile program");
}

#[cfg(feature = "linker")]
fn check_program(src: &str, opts: &CompileOptions, status: i64) {
    assert_eq!(run_all_opts(src, opts), status);
}

#[cfg(feature = "linker")]
fn run_all(src: &str) -> i64 {
    run_all_opts(src, &CompileOptions::default())
}

#[cfg(feature = "linker")]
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
#[cfg(feature = "linker")]
struct ScratchDir(std::path::PathBuf);

#[cfg(feature = "linker")]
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

#[cfg(feature = "linker")]
impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
