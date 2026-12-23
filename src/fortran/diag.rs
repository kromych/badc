//! Diagnostics for the Fortran 90 frontend.

use alloc::string::String;
use core::fmt;

use super::span::{LineMap, Span};
use crate::badc_codegen::diag::{Code, Diagnostic, Level, Loc};

/// Frontend phase that reported an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Preprocess,
    Lex,
    Parse,
    Sema,
    Lower,
}

impl Phase {
    /// The catalog code an error of this phase reports under.
    pub const fn diag_code(self) -> Code {
        match self {
            Phase::Preprocess | Phase::Lex => Code::INVALID_TOKEN,
            Phase::Parse => Code::SYNTAX,
            Phase::Sema | Phase::Lower => Code::INVALID_DECLARATION,
        }
    }
}

/// One diagnostic from preprocessing, lexing, parsing, semantic analysis, or lowering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FortranError {
    pub phase: Phase,
    pub span: Span,
    pub file: Option<String>,
    pub message: String,
}

impl FortranError {
    pub fn new(phase: Phase, span: Span, message: impl Into<String>) -> Self {
        Self {
            phase,
            span,
            file: None,
            message: message.into(),
        }
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// This error as the shared diagnostic record: in `file` with text
    /// `source`, unless it names its own file.
    pub fn to_diagnostic(&self, file: &str, source: &str, map: &LineMap) -> Diagnostic {
        let lc = map.line_col(self.span.start);
        let name = self.file.as_deref().unwrap_or(file);
        let width = self.span.end.saturating_sub(self.span.start);
        let loc = Loc::new(name, lc.line).with_columns(lc.col, width);
        let line = map.line_slice(source, lc.line);
        let text = self.message.clone();
        Diagnostic::new(self.phase.diag_code(), Level::Error, Some(loc), text)
            .with_source_line((!line.is_empty()).then(|| String::from(line)))
    }
}

impl fmt::Display for FortranError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{file}: ")?;
        }
        write!(f, "{}", self.message)
    }
}
