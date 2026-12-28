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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RustError {
    pub phase: Phase,
    /// The place of the error; `Span::DUMMY` if it has none.
    pub span: Span,
    pub message: String,
    /// Whether it says nothing new, because an error that is reported already is the reason.
    pub is_consequence: bool,
}

impl RustError {
    pub fn new(phase: Phase, span: Span, message: impl Into<String>) -> Self {
        Self {
            phase,
            span,
            message: message.into(),
            is_consequence: false,
        }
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
        let (start, end) = (self.span.start(), self.span.end());
        let Some((_, source)) = sources.find(start) else {
            return Diagnostic::new(code, Level::Error, None, text);
        };
        let Place { file, at } = source.place(start);
        let loc = Loc::new(&file, at.line).with_columns(at.col, end.saturating_sub(start));
        let line = source.line(source.line_of(start));
        let line = Some(line).filter(|line| !line.is_empty());
        Diagnostic::new(code, Level::Error, Some(loc), text)
            .with_source_line(line.map(String::from))
    }

    /// The message with its place and the line of the text there.
    pub fn render(&self, sources: &SourceMap) -> String {
        let Some((_, source)) = sources.find(self.span.start()) else {
            return format!("error: {}\n", self.message);
        };
        let line = source.line(source.line_of(self.span.start()));
        let Place { file, at } = source.place(self.span.start());
        let mut out = format!("{file}:{}:{}: error: {}\n", at.line, at.col, self.message);
        if line.is_empty() {
            return out;
        }
        let number = format!("{}", at.line);
        let margin = " ".repeat(number.len());
        let blank = |c: char| if c == '\t' { '\t' } else { ' ' };
        let indent: String = line.chars().take(at.col as usize - 1).map(blank).collect();
        let width = self
            .span
            .end()
            .saturating_sub(self.span.start())
            .clamp(1, 40);
        let carets = "^".repeat(width as usize);
        out.push_str(&format!(
            "{margin} |\n{number} | {line}\n{margin} | {indent}{carets}\n"
        ));
        out
    }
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
