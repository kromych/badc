//! Diagnostics for the Rust frontend.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use super::span::{Place, SourceMap, Span};
use crate::badc_codegen::diag::{Code, Diagnostic, Level, Loc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Lex,
    Macro,
    Parse,
    Sema,
    Lower,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Lex => "lex",
            Phase::Macro => "macro",
            Phase::Parse => "parse",
            Phase::Sema => "sema",
            Phase::Lower => "lower",
        }
    }

    /// The catalog code an error of this phase reports under.
    pub const fn diag_code(self) -> Code {
        match self {
            Phase::Lex => Code::INVALID_TOKEN,
            Phase::Macro | Phase::Parse => Code::SYNTAX,
            Phase::Sema | Phase::Lower => Code::INVALID_DECLARATION,
        }
    }
}

/// What explains an error: what another place has to do with it, or how to correct it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Note {
    /// `Span::DUMMY` if it has no place.
    pub span: Span,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RustError {
    pub phase: Phase,
    /// The place of the error; `Span::DUMMY` if it has none.
    pub span: Span,
    pub message: String,
    pub notes: Vec<Note>,
    /// Whether it says nothing new, because an error that is reported already is the reason.
    pub is_consequence: bool,
    /// Whether another error of the same body, if there is one, is the reason.
    pub may_follow: bool,
}

impl RustError {
    pub fn new(phase: Phase, span: Span, message: impl Into<String>) -> Self {
        Self {
            phase,
            span,
            message: message.into(),
            notes: Vec::new(),
            is_consequence: false,
            may_follow: false,
        }
    }

    pub fn with_note(mut self, span: Span, message: impl Into<String>) -> Self {
        let message = message.into();
        self.notes.push(Note { span, message });
        self
    }

    /// What stops the check of code at `span` that depends on something erroneous.
    pub fn consequence(span: Span) -> Self {
        let mut error = Self::new(Phase::Sema, span, "this follows from another error");
        error.is_consequence = true;
        error
    }

    /// The error at `span`, unless it has a place already.
    pub fn or_at(mut self, span: Span) -> Self {
        if self.span == Span::DUMMY {
            self.span = span;
        }
        self
    }

    /// The error as one of the diagnostics that all languages share.
    pub fn to_diagnostic(&self, sources: &SourceMap) -> Diagnostic {
        let (code, text) = (self.phase.diag_code(), self.message.clone());
        let (loc, line) = place_in(sources, self.span);
        let error = Diagnostic::new(code, Level::Error, loc, text).with_source_line(line);
        self.notes.iter().fold(error, |error, note| {
            let (loc, line) = place_in(sources, note.span);
            error.with_echoed_note(loc, note.message.clone(), line)
        })
    }

    /// The message and the notes, each with its place and the line of the text there.
    pub fn render(&self, sources: &SourceMap) -> String {
        let mut out = excerpt(sources, self.span, "error", &self.message);
        for note in &self.notes {
            out.push_str(&excerpt(sources, note.span, "note", &note.message));
        }
        out
    }
}

/// The place of `span`, and the line of the text there.
fn place_in(sources: &SourceMap, span: Span) -> (Option<Loc>, Option<String>) {
    let (start, end) = (span.start(), span.end());
    let Some((_, source)) = sources.find(start) else {
        return (None, None);
    };
    let Place { file, at } = source.place(start);
    let loc = Loc::new(&file, at.line).with_columns(at.col, end.saturating_sub(start));
    let line = source.line(source.line_of(start));
    let line = Some(line).filter(|line| !line.is_empty());
    (Some(loc), line.map(String::from))
}

/// The `message` of the kind `what` about `span`, with the line of the text there.
fn excerpt(sources: &SourceMap, span: Span, what: &str, message: &str) -> String {
    let Some((_, source)) = sources.find(span.start()) else {
        return format!("{what}: {message}\n");
    };
    let line = source.line(source.line_of(span.start()));
    let Place { file, at } = source.place(span.start());
    let mut out = format!("{file}:{}:{}: {what}: {message}\n", at.line, at.col);
    if line.is_empty() {
        return out;
    }
    let number = format!("{}", at.line);
    let margin = " ".repeat(number.len());
    let blank = |c: char| if c == '\t' { '\t' } else { ' ' };
    let indent: String = line.chars().take(at.col as usize - 1).map(blank).collect();
    let width = span.end().saturating_sub(span.start()).clamp(1, 40);
    let carets = "^".repeat(width as usize);
    out.push_str(&format!(
        "{margin} |\n{number} | {line}\n{margin} | {indent}{carets}\n"
    ));
    out
}

impl From<RustError> for Vec<RustError> {
    fn from(error: RustError) -> Self {
        vec![error]
    }
}

impl fmt::Display for RustError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (at, phase) = (self.span.start(), self.phase.as_str());
        write!(f, "{at} [{phase}]: {}", self.message)
    }
}

/// The errors of a compilation with the texts that they refer to.
#[derive(Debug)]
pub struct Errors {
    pub list: Vec<RustError>,
    pub sources: Rc<SourceMap>,
}

impl fmt::Display for Errors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for error in &self.list {
            f.write_str(&error.render(&self.sources))?;
        }
        Ok(())
    }
}
