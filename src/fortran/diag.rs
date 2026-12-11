//! Diagnostics for the Fortran 90 frontend.

use alloc::format;
use alloc::string::String;
use core::fmt;

use super::span::{LineMap, Span};

/// Frontend phase that reported an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Preprocess,
    Lex,
    Parse,
    Sema,
    Lower,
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

    /// Render `<file>:<line>:<col>: error: <message>`.
    pub fn render_plain(&self, file: &str, map: &LineMap) -> String {
        let lc = map.line_col(self.span.start);
        let name = self.file.as_deref().unwrap_or(file);
        format!("{name}:{}:{}: error: {}", lc.line, lc.col, self.message)
    }

    /// Render with the source line and a caret underline underneath.
    pub fn render_rich(&self, file: &str, source: &str, map: &LineMap) -> String {
        let lc = map.line_col(self.span.start);
        let name = self.file.as_deref().unwrap_or(file);
        let snippet = map.line_slice(source, lc.line);
        let mut out = format!("{name}:{}:{}: error: {}", lc.line, lc.col, self.message);
        if !snippet.is_empty() {
            out.push('\n');
            out.push_str("  ");
            out.push_str(snippet);
            out.push('\n');
            out.push_str("  ");
            let mut pad = (lc.col.saturating_sub(1) as usize).min(snippet.len());
            while pad > 0 && !snippet.is_char_boundary(pad) {
                pad -= 1;
            }
            for ch in snippet[..pad].chars() {
                out.push(if ch == '\t' { '\t' } else { ' ' });
            }
            let width = (self.span.end.saturating_sub(self.span.start) as usize)
                .clamp(1, snippet.len().saturating_sub(pad).max(1));
            out.push('^');
            for _ in 1..width {
                out.push('~');
            }
        }
        out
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
