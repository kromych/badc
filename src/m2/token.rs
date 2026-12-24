use alloc::string::String;

use super::span::Span;

/// The language a compilation reads: ISO/IEC 10514-1 or Wirth's PIM, each
/// alone or with the extensions GNU Modula-2 accepts beyond it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dialect {
    Pim,
    #[default]
    Iso,
    Gm2Pim,
    Gm2Iso,
}

impl Dialect {
    /// ISO/IEC 10514-1, with or without the GNU Modula-2 extensions.
    pub const fn iso(self) -> bool {
        matches!(self, Dialect::Iso | Dialect::Gm2Iso)
    }

    /// PIM, with or without the GNU Modula-2 extensions.
    pub const fn pim(self) -> bool {
        !self.iso()
    }

    /// Whether the GNU Modula-2 extensions are on.
    pub const fn gm2(self) -> bool {
        matches!(self, Dialect::Gm2Pim | Dialect::Gm2Iso)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntRadix {
    Decimal,
    Octal,
    Hex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteKind {
    Single,
    Double,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pragma {
    pub text: String,
    pub span: Span,
    /// Whether the lexer evaluated it.
    pub evaluated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub const fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TokenKind {
    // Keywords (PIM + ISO/IEC 10514-1)
    And,
    Array,
    Asm,
    Begin,
    By,
    Case,
    Const,
    Definition,
    Div,
    Do,
    Else,
    Elsif,
    End,
    Except,
    Exit,
    Export,
    Finally,
    For,
    Forward,
    From,
    If,
    Implementation,
    Import,
    In,
    Loop,
    Mod,
    Module,
    Not,
    Of,
    Or,
    PackedSet,
    Pointer,
    Procedure,
    Qualified,
    Record,
    Rem,
    Repeat,
    Retry,
    Return,
    Set,
    Then,
    To,
    Type,
    Until,
    Var,
    Volatile,
    While,
    With,

    // Identifiers and literals
    Ident,
    IntLit { value: u128, radix: IntRadix },
    RealLit(crate::badc_codegen::softfloat::F128),
    CharLit(u32),
    StringLit(QuoteKind),

    // Operators and delimiters
    Plus,
    Minus,
    Star,
    Slash,
    Assign,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Dot,
    DotDot,
    Comma,
    Semicolon,
    Colon,
    Bar,
    Caret,

    // The `<*` and `*>` of a pragma listing gm2's `bytealignment`, whose
    // body is read as tokens.
    PragmaOpen,
    PragmaEnd,

    Eof,
}

impl TokenKind {
    pub fn keyword(word: &str, dialect: Dialect) -> Option<TokenKind> {
        let kind = match word {
            "AND" => TokenKind::And,
            "ARRAY" => TokenKind::Array,
            "BEGIN" => TokenKind::Begin,
            "BY" => TokenKind::By,
            "CASE" => TokenKind::Case,
            "CONST" => TokenKind::Const,
            "DEFINITION" => TokenKind::Definition,
            "DIV" => TokenKind::Div,
            "DO" => TokenKind::Do,
            "ELSE" => TokenKind::Else,
            "ELSIF" => TokenKind::Elsif,
            "END" => TokenKind::End,
            "EXIT" => TokenKind::Exit,
            "EXPORT" => TokenKind::Export,
            "FOR" => TokenKind::For,
            "FROM" => TokenKind::From,
            "IF" => TokenKind::If,
            "IMPLEMENTATION" => TokenKind::Implementation,
            "IMPORT" => TokenKind::Import,
            "IN" => TokenKind::In,
            "LOOP" => TokenKind::Loop,
            "MOD" => TokenKind::Mod,
            "MODULE" => TokenKind::Module,
            "NOT" => TokenKind::Not,
            "OF" => TokenKind::Of,
            "OR" => TokenKind::Or,
            "POINTER" => TokenKind::Pointer,
            "PROCEDURE" => TokenKind::Procedure,
            "QUALIFIED" => TokenKind::Qualified,
            "RECORD" => TokenKind::Record,
            "REPEAT" => TokenKind::Repeat,
            "RETURN" => TokenKind::Return,
            "SET" => TokenKind::Set,
            "THEN" => TokenKind::Then,
            "TO" => TokenKind::To,
            "TYPE" => TokenKind::Type,
            "UNTIL" => TokenKind::Until,
            "VAR" => TokenKind::Var,
            "WHILE" => TokenKind::While,
            "WITH" => TokenKind::With,
            "EXCEPT" if dialect.iso() => TokenKind::Except,
            "FINALLY" if dialect.iso() => TokenKind::Finally,
            "FORWARD" if dialect.iso() => TokenKind::Forward,
            "PACKEDSET" if dialect.iso() => TokenKind::PackedSet,
            "REM" if dialect.iso() => TokenKind::Rem,
            "RETRY" if dialect.iso() => TokenKind::Retry,
            // GNU Modula-2 reserves both in its PIM and ISO modes alike.
            "ASM" if dialect.gm2() => TokenKind::Asm,
            "VOLATILE" if dialect.gm2() => TokenKind::Volatile,
            _ => return None,
        };
        Some(kind)
    }

    pub const fn describe(self) -> &'static str {
        match self {
            TokenKind::And => "'AND'",
            TokenKind::Array => "'ARRAY'",
            TokenKind::Asm => "'ASM'",
            TokenKind::Begin => "'BEGIN'",
            TokenKind::By => "'BY'",
            TokenKind::Case => "'CASE'",
            TokenKind::Const => "'CONST'",
            TokenKind::Definition => "'DEFINITION'",
            TokenKind::Div => "'DIV'",
            TokenKind::Do => "'DO'",
            TokenKind::Else => "'ELSE'",
            TokenKind::Elsif => "'ELSIF'",
            TokenKind::End => "'END'",
            TokenKind::Except => "'EXCEPT'",
            TokenKind::Exit => "'EXIT'",
            TokenKind::Export => "'EXPORT'",
            TokenKind::Finally => "'FINALLY'",
            TokenKind::For => "'FOR'",
            TokenKind::Forward => "'FORWARD'",
            TokenKind::From => "'FROM'",
            TokenKind::If => "'IF'",
            TokenKind::Implementation => "'IMPLEMENTATION'",
            TokenKind::Import => "'IMPORT'",
            TokenKind::In => "'IN'",
            TokenKind::Loop => "'LOOP'",
            TokenKind::Mod => "'MOD'",
            TokenKind::Module => "'MODULE'",
            TokenKind::Not => "'NOT'",
            TokenKind::Of => "'OF'",
            TokenKind::Or => "'OR'",
            TokenKind::PackedSet => "'PACKEDSET'",
            TokenKind::Pointer => "'POINTER'",
            TokenKind::Procedure => "'PROCEDURE'",
            TokenKind::Qualified => "'QUALIFIED'",
            TokenKind::Record => "'RECORD'",
            TokenKind::Rem => "'REM'",
            TokenKind::Repeat => "'REPEAT'",
            TokenKind::Retry => "'RETRY'",
            TokenKind::Return => "'RETURN'",
            TokenKind::Set => "'SET'",
            TokenKind::Then => "'THEN'",
            TokenKind::To => "'TO'",
            TokenKind::Type => "'TYPE'",
            TokenKind::Until => "'UNTIL'",
            TokenKind::Var => "'VAR'",
            TokenKind::Volatile => "'VOLATILE'",
            TokenKind::While => "'WHILE'",
            TokenKind::With => "'WITH'",
            TokenKind::Ident => "identifier",
            TokenKind::IntLit { .. } => "integer literal",
            TokenKind::RealLit(_) => "real literal",
            TokenKind::CharLit(_) => "character literal",
            TokenKind::StringLit(_) => "string literal",
            TokenKind::Plus => "'+'",
            TokenKind::Minus => "'-'",
            TokenKind::Star => "'*'",
            TokenKind::Slash => "'/'",
            TokenKind::Assign => "':='",
            TokenKind::Eq => "'='",
            TokenKind::Ne => "'#'",
            TokenKind::Lt => "'<'",
            TokenKind::Le => "'<='",
            TokenKind::Gt => "'>'",
            TokenKind::Ge => "'>='",
            TokenKind::LParen => "'('",
            TokenKind::RParen => "')'",
            TokenKind::LBracket => "'['",
            TokenKind::RBracket => "']'",
            TokenKind::LBrace => "'{'",
            TokenKind::RBrace => "'}'",
            TokenKind::Dot => "'.'",
            TokenKind::DotDot => "'..'",
            TokenKind::Comma => "','",
            TokenKind::Semicolon => "';'",
            TokenKind::Colon => "':'",
            TokenKind::Bar => "'|'",
            TokenKind::Caret => "'^'",
            TokenKind::PragmaOpen => "'<*'",
            TokenKind::PragmaEnd => "'*>'",
            TokenKind::Eof => "end of file",
        }
    }
}
