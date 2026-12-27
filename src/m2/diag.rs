use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::badc_codegen::C5Error;
use crate::badc_codegen::diag::{Code, Diagnostic, Loc};

use super::span::{LineMap, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Lex,
    Syntax,
    Dialect,
    Limit,
    Name,
    Type,
    Semantic,
    /// A warning: a statement that raises a range exception when it runs.
    RangeException,
    /// A warning: a pragma badc does not implement, which it ignores.
    UnknownPragma,
    /// A gm2 enumerator hidden by an implicitly imported constant.
    ShadowedBinding,
}

impl ErrorKind {
    pub const fn diag_code(self) -> Code {
        match self {
            ErrorKind::Lex => Code::INVALID_TOKEN,
            ErrorKind::Syntax | ErrorKind::Dialect => Code::SYNTAX,
            ErrorKind::Limit => Code::LIMIT,
            ErrorKind::Name => Code::UNDECLARED_IDENTIFIER,
            ErrorKind::Type => Code::INCOMPATIBLE_TYPES,
            ErrorKind::Semantic => Code::INVALID_DECLARATION,
            ErrorKind::RangeException => Code::RANGE_EXCEPTION,
            ErrorKind::UnknownPragma => crate::badc_codegen::diag::UNKNOWN_PRAGMA,
            ErrorKind::ShadowedBinding => Code::SHADOWED_BINDING,
        }
    }

    pub const fn is_warning(self) -> bool {
        matches!(
            self,
            ErrorKind::RangeException | ErrorKind::UnknownPragma | ErrorKind::ShadowedBinding
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub kind: ErrorKind,
    pub span: Span,
    pub message: String,
}

impl ParseError {
    pub fn new(kind: ErrorKind, span: Span, message: impl Into<String>) -> Self {
        Self {
            kind,
            span,
            message: message.into(),
        }
    }

    pub fn to_diagnostic(&self, file: &str, source: &str, line_map: &LineMap) -> Diagnostic {
        let lc = line_map.line_col(source, self.span.start);
        let source_line = line_map.line_text(source, lc.line).map(String::from);
        Diagnostic::new(
            self.kind.diag_code(),
            self.kind.diag_code().default_level(),
            Some(Loc::in_unit(file, lc.line, self.span.start)),
            self.message.clone(),
        )
        .with_source_line(source_line)
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}..{}: {}",
            self.span.start, self.span.end, self.message
        )
    }
}

pub fn to_c5_error(errors: &[ParseError], file: &str, source: &str, line_map: &LineMap) -> C5Error {
    let diags: Vec<Diagnostic> = errors
        .iter()
        .map(|e| e.to_diagnostic(file, source, line_map))
        .collect();
    C5Error::Compile(diags)
}
