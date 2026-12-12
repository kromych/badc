//! Token definitions for the Fortran 90 lexer and parser.

use alloc::string::String;
use alloc::vec::Vec;

use super::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceForm {
    #[default]
    Free,
    Fixed {
        line_length: usize,
    },
}

impl SourceForm {
    pub const FIXED_72: SourceForm = SourceForm::Fixed { line_length: 72 };
    pub const FIXED_UNLIMITED: SourceForm = SourceForm::Fixed { line_length: 0 };

    pub fn is_fixed(self) -> bool {
        matches!(self, SourceForm::Fixed { .. })
    }

    /// The form of a file with extension `ext` and whether it is preprocessed,
    /// as gfortran reads the extensions: the uppercase spellings run the
    /// preprocessor. `None` for an extension that is not Fortran.
    pub fn for_extension(ext: &str) -> Option<(SourceForm, bool)> {
        (SOURCE_EXTENSIONS.iter())
            .find(|(e, ..)| *e == ext)
            .map(|&(_, form, cpp)| (form, cpp))
    }

    /// The Fortran source extensions, in the order a search probes them.
    pub fn extensions() -> impl Iterator<Item = &'static str> {
        SOURCE_EXTENSIONS.iter().map(|(e, ..)| *e)
    }
}

const SOURCE_EXTENSIONS: [(&str, SourceForm, bool); 16] = [
    ("f90", SourceForm::Free, false),
    ("f95", SourceForm::Free, false),
    ("f03", SourceForm::Free, false),
    ("f08", SourceForm::Free, false),
    ("F90", SourceForm::Free, true),
    ("F95", SourceForm::Free, true),
    ("F03", SourceForm::Free, true),
    ("F08", SourceForm::Free, true),
    ("f", SourceForm::FIXED_72, false),
    ("for", SourceForm::FIXED_72, false),
    ("f77", SourceForm::FIXED_72, false),
    ("ftn", SourceForm::FIXED_72, false),
    ("F", SourceForm::FIXED_72, true),
    ("FOR", SourceForm::FIXED_72, true),
    ("F77", SourceForm::FIXED_72, true),
    ("FTN", SourceForm::FIXED_72, true),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KindSpec {
    Int(i64),
    Name(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }

    pub fn as_ident(&self) -> Option<&str> {
        match &self.kind {
            TokenKind::Ident(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn is_ident(&self, kw: &str) -> bool {
        matches!(&self.kind, TokenKind::Ident(s) if s == kw)
    }
}

/// Keywords are stored as lowercase [`TokenKind::Ident`] since Fortran has no reserved keywords.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Ident(String),
    IntLit {
        value: i128,
        kind: Option<KindSpec>,
    },
    RealLit {
        text: String,
        is_double: bool,
        kind: Option<KindSpec>,
    },
    BozLit {
        radix: u8,
        digits: String,
    },
    StringLit {
        value: String,
        kind: Option<KindSpec>,
    },
    LogicalLit {
        value: bool,
        kind: Option<KindSpec>,
    },
    FormatSpec(String),
    LParen,
    RParen,
    LBracket,
    RBracket,
    ArrayOpen,
    ArrayClose,
    Comma,
    Colon,
    DoubleColon,
    DotDot,
    Percent,
    Assign,
    Arrow,
    Plus,
    Minus,
    Star,
    Slash,
    Power,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Not,
    And,
    Or,
    Eqv,
    Neqv,
    DefinedOp(String),
}

#[derive(Debug, Clone)]
pub struct LogicalStmt {
    pub label: Option<u32>,
    pub tokens: Vec<Token>,
    pub span: Span,
    pub fixed_form: bool,
}
