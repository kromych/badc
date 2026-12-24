//! Diagnostics for the Rust frontend.

use alloc::format;
use alloc::string::String;
use core::fmt;

use super::span::{LineMap, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustError {
    pub phase: Phase,
    pub span: Span,
    pub file: Option<String>,
    pub message: String,
}

impl RustError {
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

    /// The error at `span`, unless it has a place already.
    pub fn or_at(mut self, span: Span) -> Self {
        if self.span == Span::DUMMY && self.file.is_none() {
            self.span = span;
        }
        self
    }

    /// The error in `file`, unless it names a file already.
    pub fn or_in(mut self, file: &str) -> Self {
        self.file.get_or_insert_with(|| String::from(file));
        self
    }

    pub fn render_rich(&self, fallback_file: &str, source: &str, map: &LineMap) -> String {
        let fname = self.file.as_deref().unwrap_or(fallback_file);
        if source.is_empty() {
            return format!("{fname}: error: {}", self.message);
        }
        let lc = map.line_col(self.span.start);
        let line_text = map.line_slice(source, lc.line);
        let caret_col = lc.col.saturating_sub(1) as usize;
        let width = self.span.end.saturating_sub(self.span.start).clamp(1, 40) as usize;
        let mut out = format!("{fname}:{}:{}: error: {}\n", lc.line, lc.col, self.message);
        if !line_text.is_empty() {
            let line_num = format!("{}", lc.line);
            let pad = " ".repeat(line_num.len());
            out.push_str(&format!("{pad} |\n{line_num} | {line_text}\n{pad} | "));
            for ch in line_text.chars().take(caret_col) {
                out.push(if ch == '\t' { '\t' } else { ' ' });
            }
            for _ in 0..width {
                out.push('^');
            }
            out.push('\n');
        }
        out
    }
}

impl fmt::Display for RustError {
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
