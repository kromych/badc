//! Diagnostics for the Zig frontend.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use super::span::{LineMap, Span};
use crate::badc_codegen::diag::{Code, Diagnostic, Level, Loc};

/// A file a diagnostic points into: its name, its text, and its line map.
pub type SourceRef<'a> = (&'a str, &'a str, &'a LineMap);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Lex,
    Parse,
    Sema,
    Lower,
    /// A defect in badc found while compiling, not in the program.
    Internal,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Lex => "lex",
            Phase::Parse => "parse",
            Phase::Sema => "sema",
            Phase::Lower => "lower",
            Phase::Internal => "internal",
        }
    }

    /// The catalog code an error of this phase reports under.
    pub const fn diag_code(self) -> Code {
        match self {
            Phase::Lex => Code::INVALID_TOKEN,
            Phase::Parse => Code::SYNTAX,
            Phase::Sema | Phase::Lower => Code::INVALID_DECLARATION,
            Phase::Internal => Code::INTERNAL,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZigError {
    pub phase: Phase,
    pub span: Span,
    pub file: Option<String>,
    pub message: String,
    pub notes: Vec<ZigNote>,
}

/// A location an error refers to, such as the call that led to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZigNote {
    pub span: Span,
    pub file: Option<String>,
    pub message: String,
}

impl ZigError {
    pub fn new(phase: Phase, span: Span, message: impl Into<String>) -> Self {
        Self {
            phase,
            span,
            file: None,
            message: message.into(),
            notes: Vec::new(),
        }
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// This error and its notes as the shared diagnostic record;
    /// `source_of` gives the file an error or a note names, or the root's
    /// for `None`.
    pub fn to_diagnostic<'a>(
        &self,
        source_of: impl Fn(Option<&str>) -> SourceRef<'a>,
    ) -> Diagnostic {
        let (loc, line) = locate(source_of(self.file.as_deref()), self.span);
        let text = self.message.clone();
        let code = self.phase.diag_code();
        let mut d = Diagnostic::new(code, Level::Error, Some(loc), text).with_source_line(line);
        for n in &self.notes {
            let (loc, line) = locate(source_of(n.file.as_deref()), n.span);
            d = d.with_echoed_note(Some(loc), n.message.clone(), line);
        }
        d
    }
}

/// Where `span` is in `file`, and the text of its line.
fn locate((name, source, map): SourceRef<'_>, span: Span) -> (Loc, Option<String>) {
    let lc = map.line_col(span.start);
    let width = span.end.saturating_sub(span.start);
    let line = map.line_slice(source, lc.line);
    let loc = Loc::new(name, lc.line).with_columns(lc.col, width);
    (loc, (!line.is_empty()).then(|| String::from(line)))
}

impl fmt::Display for ZigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(
                f,
                "{file}:{} [{}]: {}",
                self.span.start,
                self.phase.as_str(),
                self.message
            )
        } else {
            write!(
                f,
                "{} [{}]: {}",
                self.span.start,
                self.phase.as_str(),
                self.message
            )
        }
    }
}
