//! Diagnostics for the C3 frontend.

use alloc::boxed::Box;
use alloc::string::String;
use core::fmt;

use super::span::{LineMap, Span};
use crate::badc_codegen::diag::{Code, Diagnostic, Level, Loc, Note};

/// Frontend phase that reported an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Lex,
    Parse,
    Sema,
    Lower,
}

impl Phase {
    /// The catalog code an error of this phase reports under.
    pub const fn diag_code(self) -> Code {
        match self {
            Phase::Lex => Code::INVALID_TOKEN,
            Phase::Parse => Code::SYNTAX,
            Phase::Sema | Phase::Lower => Code::INVALID_DECLARATION,
        }
    }
}

/// One diagnostic from lexing, parsing, semantic analysis, or lowering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C3Error {
    pub phase: Phase,
    pub span: Span,
    pub file: Option<String>,
    pub message: String,
    pub note: Option<Box<Note>>,
}

impl C3Error {
    pub fn new(phase: Phase, span: Span, message: impl Into<String>) -> Self {
        Self {
            phase,
            span,
            file: None,
            message: message.into(),
            note: None,
        }
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// This error as the shared diagnostic record: in `file` with text
    /// `source`, unless it names its own file.
    pub fn to_diagnostic(&self, file: &str, source: &str, map: &LineMap) -> Diagnostic {
        let name = self.file.as_deref().unwrap_or(file);
        let (loc, line) = locate(self.span, name, source, map);
        let text = self.message.clone();
        let mut diagnostic = Diagnostic::new(self.phase.diag_code(), Level::Error, Some(loc), text)
            .with_source_line(line);
        if let Some(note) = self.note.as_deref() {
            diagnostic.notes.push(note.clone());
        }
        diagnostic
    }
}

/// The location of `span` in `file`, whose text is `source`, and the text of its line.
pub(crate) fn locate(span: Span, file: &str, source: &str, map: &LineMap) -> (Loc, Option<String>) {
    // A bundled unit isn't among the caller's source files. Its offsets
    // refer to the embedded module even when the caller supplies main.c3.
    let bundled;
    let (source, map) = if let Some(text) = super::stdlib::bundled_source(file) {
        bundled = LineMap::new(text);
        (text, &bundled)
    } else {
        (source, map)
    };
    let lc = map.line_col(span.start);
    let width = span.end.saturating_sub(span.start);
    let loc = Loc::new(file, lc.line).with_columns(lc.col, width);
    let line = map.line_slice(source, lc.line);
    (loc, (!line.is_empty()).then(|| String::from(line)))
}

impl fmt::Display for C3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{file}: ")?;
        }
        write!(f, "{}", self.message)
    }
}
