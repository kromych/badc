use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Loc {
    pub file: usize,
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    User = 1,
    Lex = 2,
    Parse = 3,
    Check = 4,
    /// A broken invariant of badc's own, found after checking.
    Internal = 5,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HareError {
    pub kind: ErrorKind,
    pub loc: Loc,
    pub file_name: String,
    pub message: String,
    /// Additional diagnostics recovered after the primary error.
    pub extra: Vec<HareError>,
    /// The warnings the checker reported before it failed.
    pub warnings: Vec<crate::diag::Diagnostic>,
}

impl HareError {
    pub fn new(kind: ErrorKind, loc: Loc, message: impl Into<String>) -> Self {
        Self {
            kind,
            loc,
            file_name: String::new(),
            message: message.into(),
            extra: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub fn with_file(mut self, name: impl Into<String>) -> Self {
        if self.file_name.is_empty() {
            self.file_name = name.into();
        }
        self
    }

    pub fn exit_code(&self) -> i32 {
        match self.kind {
            ErrorKind::User => 1,
            ErrorKind::Lex => 2,
            ErrorKind::Parse => 3,
            ErrorKind::Check => 4,
            ErrorKind::Internal => 1,
        }
    }

    /// Return the primary error followed by any recovered extra errors.
    pub fn all_errors(&self) -> Vec<&HareError> {
        let mut out = Vec::with_capacity(1 + self.extra.len());
        out.push(self);
        for e in &self.extra {
            out.push(e);
        }
        out
    }

    /// Format this error (and any recovered extra errors) with offending source
    /// line excerpts and `^` carets pointing at each diagnostic column.
    pub fn render_with_sources(&self, sources: &[(&str, &str)]) -> String {
        let mut out = String::new();
        for (idx, err) in self.all_errors().into_iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&format!("{err}"));
            if err.loc.line > 0
                && let Some((_, src)) = sources.get(err.loc.file)
            {
                let line_idx = (err.loc.line - 1) as usize;
                let raw_line = src.lines().nth(line_idx).or_else(|| {
                    (src.ends_with('\n') && line_idx == src.lines().count()).then_some("")
                });
                if let Some(raw_line) = raw_line {
                    let line_text = raw_line.strip_suffix('\r').unwrap_or(raw_line);
                    let lnum = format!("{}", err.loc.line);
                    let gutter_pad = " ".repeat(lnum.len());
                    out.push_str(&format!("\n {lnum} | {line_text}"));
                    let target_col = (err.loc.col.saturating_sub(1)) as usize;
                    let mut caret_pad = String::new();
                    let mut cols_seen = 0usize;
                    for ch in line_text.chars() {
                        if cols_seen >= target_col {
                            break;
                        }
                        caret_pad.push(if ch == '\t' { '\t' } else { ' ' });
                        cols_seen += 1;
                    }
                    for _ in cols_seen..target_col {
                        caret_pad.push(' ');
                    }
                    out.push_str(&format!("\n {gutter_pad} | {caret_pad}^"));
                }
            }
        }
        out
    }
}

impl fmt::Display for HareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = if self.file_name.is_empty() {
            "<input>"
        } else {
            &self.file_name
        };
        let label = match self.kind {
            ErrorKind::User => "error",
            ErrorKind::Lex => "syntax error",
            ErrorKind::Parse => "syntax error",
            ErrorKind::Check => "error",
            ErrorKind::Internal => "internal compiler error",
        };
        if self.loc.line > 0 {
            write!(
                f,
                "{}:{}:{}: {}: {}",
                name, self.loc.line, self.loc.col, label, self.message
            )
        } else {
            write!(f, "{}: {}: {}", name, label, self.message)
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for HareError {}

pub type HareResult<T> = Result<T, HareError>;
