//! Unit and execution tests for the Fortran 90/77 frontend.

mod lexer;
mod modfile;
mod parser;
mod sema;

use super::*;
use crate::fortran::lexer::lex;
use crate::fortran::token::TokenKind;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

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
