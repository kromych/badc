//! Lexical tokens for Zig.

use alloc::string::String;
use alloc::vec::Vec;

use super::span::Span;
use crate::badc_codegen::softfloat::F128;

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Identifiers and literals
    Ident(String),
    Builtin(String),
    IntLit(u128),
    /// An integer literal wider than 128 bits: 64-bit limbs, least significant first.
    BigIntLit(Vec<u64>),
    /// A float literal's value as binary128, the representation of `comptime_float`.
    FloatLit(F128),
    CharLit(u32),
    StringLit(Vec<u8>),
    MultilineStringLine(Vec<u8>),

    // Keywords
    KwAddrspace,
    KwAlign,
    KwAllowzero,
    KwAnd,
    KwAnyframe,
    KwAnytype,
    KwAsm,
    KwBreak,
    KwCallconv,
    KwCatch,
    KwComptime,
    KwConst,
    KwContinue,
    KwDefer,
    KwElse,
    KwEnum,
    KwErrdefer,
    KwError,
    KwExport,
    KwExtern,
    KwFn,
    KwFor,
    KwIf,
    KwInline,
    KwLinksection,
    KwNoalias,
    KwNoinline,
    KwNosuspend,
    KwOpaque,
    KwOr,
    KwOrelse,
    KwPacked,
    KwPub,
    KwResume,
    KwReturn,
    KwStruct,
    KwSuspend,
    KwSwitch,
    KwTest,
    KwThreadlocal,
    KwTry,
    KwUnion,
    KwUnreachable,
    KwVar,
    KwVolatile,
    KwWhile,

    // Delimiters
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Semi,
    Colon,
    Comma,

    // Operators and punctuation
    Dot,
    DotDot,
    DotDotDot,
    DotStar,
    DotQuestion,
    Arrow,    // ->
    FatArrow, // =>
    Question,
    Bang,
    Tilde,
    Eq,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Plus,
    PlusPercent,
    PlusPipe,
    PlusPlus,
    Minus,
    MinusPercent,
    MinusPipe,
    Star,
    StarPercent,
    StarPipe,
    /// Legacy spelling. The lexer emits two `Star` tokens.
    StarStar,
    Slash,
    Percent,
    Amp,
    Pipe,
    PipePipe,
    Caret,
    Shl,
    ShlPipe,
    Shr,

    // Compound assignment
    PlusEq,
    PlusPercentEq,
    PlusPipeEq,
    MinusEq,
    MinusPercentEq,
    MinusPipeEq,
    StarEq,
    StarPercentEq,
    StarPipeEq,
    SlashEq,
    PercentEq,
    AmpEq,
    PipeEq,
    CaretEq,
    ShlEq,
    ShlPipeEq,
    ShrEq,

    Eof,
}

/// Each keyword as spelled, sorted.
pub static KEYWORDS: [(&str, TokenKind); 46] = [
    ("addrspace", TokenKind::KwAddrspace),
    ("align", TokenKind::KwAlign),
    ("allowzero", TokenKind::KwAllowzero),
    ("and", TokenKind::KwAnd),
    ("anyframe", TokenKind::KwAnyframe),
    ("anytype", TokenKind::KwAnytype),
    ("asm", TokenKind::KwAsm),
    ("break", TokenKind::KwBreak),
    ("callconv", TokenKind::KwCallconv),
    ("catch", TokenKind::KwCatch),
    ("comptime", TokenKind::KwComptime),
    ("const", TokenKind::KwConst),
    ("continue", TokenKind::KwContinue),
    ("defer", TokenKind::KwDefer),
    ("else", TokenKind::KwElse),
    ("enum", TokenKind::KwEnum),
    ("errdefer", TokenKind::KwErrdefer),
    ("error", TokenKind::KwError),
    ("export", TokenKind::KwExport),
    ("extern", TokenKind::KwExtern),
    ("fn", TokenKind::KwFn),
    ("for", TokenKind::KwFor),
    ("if", TokenKind::KwIf),
    ("inline", TokenKind::KwInline),
    ("linksection", TokenKind::KwLinksection),
    ("noalias", TokenKind::KwNoalias),
    ("noinline", TokenKind::KwNoinline),
    ("nosuspend", TokenKind::KwNosuspend),
    ("opaque", TokenKind::KwOpaque),
    ("or", TokenKind::KwOr),
    ("orelse", TokenKind::KwOrelse),
    ("packed", TokenKind::KwPacked),
    ("pub", TokenKind::KwPub),
    ("resume", TokenKind::KwResume),
    ("return", TokenKind::KwReturn),
    ("struct", TokenKind::KwStruct),
    ("suspend", TokenKind::KwSuspend),
    ("switch", TokenKind::KwSwitch),
    ("test", TokenKind::KwTest),
    ("threadlocal", TokenKind::KwThreadlocal),
    ("try", TokenKind::KwTry),
    ("union", TokenKind::KwUnion),
    ("unreachable", TokenKind::KwUnreachable),
    ("var", TokenKind::KwVar),
    ("volatile", TokenKind::KwVolatile),
    ("while", TokenKind::KwWhile),
];

/// Each operator and delimiter as spelled, sorted by the first byte, and for
/// one first byte the longer spellings first.
pub static PUNCTUATION: [(&str, TokenKind); 62] = [
    ("!=", TokenKind::BangEq),
    ("!", TokenKind::Bang),
    ("%=", TokenKind::PercentEq),
    ("%", TokenKind::Percent),
    ("&=", TokenKind::AmpEq),
    ("&", TokenKind::Amp),
    ("(", TokenKind::LParen),
    (")", TokenKind::RParen),
    ("*%=", TokenKind::StarPercentEq),
    ("*|=", TokenKind::StarPipeEq),
    ("*=", TokenKind::StarEq),
    ("*%", TokenKind::StarPercent),
    ("*|", TokenKind::StarPipe),
    ("*", TokenKind::Star),
    ("+%=", TokenKind::PlusPercentEq),
    ("+|=", TokenKind::PlusPipeEq),
    ("+=", TokenKind::PlusEq),
    ("+%", TokenKind::PlusPercent),
    ("+|", TokenKind::PlusPipe),
    ("++", TokenKind::PlusPlus),
    ("+", TokenKind::Plus),
    (",", TokenKind::Comma),
    ("-%=", TokenKind::MinusPercentEq),
    ("-|=", TokenKind::MinusPipeEq),
    ("-=", TokenKind::MinusEq),
    ("-%", TokenKind::MinusPercent),
    ("-|", TokenKind::MinusPipe),
    ("->", TokenKind::Arrow),
    ("-", TokenKind::Minus),
    ("...", TokenKind::DotDotDot),
    ("..", TokenKind::DotDot),
    (".*", TokenKind::DotStar),
    (".?", TokenKind::DotQuestion),
    (".", TokenKind::Dot),
    ("/=", TokenKind::SlashEq),
    ("/", TokenKind::Slash),
    (":", TokenKind::Colon),
    (";", TokenKind::Semi),
    ("<<|=", TokenKind::ShlPipeEq),
    ("<<=", TokenKind::ShlEq),
    ("<<|", TokenKind::ShlPipe),
    ("<=", TokenKind::LtEq),
    ("<<", TokenKind::Shl),
    ("<", TokenKind::Lt),
    ("==", TokenKind::EqEq),
    ("=>", TokenKind::FatArrow),
    ("=", TokenKind::Eq),
    (">>=", TokenKind::ShrEq),
    (">=", TokenKind::GtEq),
    (">>", TokenKind::Shr),
    (">", TokenKind::Gt),
    ("?", TokenKind::Question),
    ("[", TokenKind::LBracket),
    ("]", TokenKind::RBracket),
    ("^=", TokenKind::CaretEq),
    ("^", TokenKind::Caret),
    ("{", TokenKind::LBrace),
    ("|=", TokenKind::PipeEq),
    ("||", TokenKind::PipePipe),
    ("|", TokenKind::Pipe),
    ("}", TokenKind::RBrace),
    ("~", TokenKind::Tilde),
];

/// The places in a table of spellings where those with each first byte begin,
/// in the order of the bytes.
struct FirstBytes([u8; 129]);

impl FirstBytes {
    const fn of(table: &[(&str, TokenKind)]) -> Self {
        let mut begin = [0; 129];
        let (mut byte, mut at) = (0, 0);
        while byte < 128 {
            begin[byte] = at as u8;
            while at < table.len() && table[at].0.as_bytes()[0] as usize == byte {
                at += 1;
            }
            byte += 1;
        }
        assert!(at == table.len(), "the table is sorted by the first byte");
        begin[128] = at as u8;
        Self(begin)
    }

    /// The spellings in `table` with this first byte.
    fn group<'a, T>(&self, table: &'a [T], byte: u8) -> &'a [T] {
        match self.0.get(byte as usize..byte as usize + 2) {
            Some(&[from, to]) => &table[from as usize..to as usize],
            _ => &[],
        }
    }
}

/// The keyword that is spelled `word`.
pub fn keyword(word: &str) -> Option<TokenKind> {
    static BEGIN: FirstBytes = FirstBytes::of(&KEYWORDS);
    let group = BEGIN.group(&KEYWORDS, *word.as_bytes().first()?);
    let (_, kind) = group.iter().find(|(w, _)| *w == word)?;
    Some(kind.clone())
}

/// The longest operator or delimiter that `text` begins with, and its length.
pub fn punctuation(text: &[u8]) -> Option<(TokenKind, usize)> {
    static BEGIN: FirstBytes = FirstBytes::of(&PUNCTUATION);
    let group = BEGIN.group(&PUNCTUATION, *text.first()?);
    let (p, kind) = group.iter().find(|(p, _)| text.starts_with(p.as_bytes()))?;
    Some((kind.clone(), p.len()))
}

/// A token as a diagnostic names it.
impl core::fmt::Display for TokenKind {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let spelled = KEYWORDS.iter().chain(&PUNCTUATION).find(|(_, k)| k == self);
        match (self, spelled) {
            (_, Some((s, _))) => write!(f, "'{s}'"),
            (TokenKind::StarStar, _) => f.write_str("'**'"),
            (TokenKind::Ident(s), _) => write!(f, "identifier '{s}'"),
            (TokenKind::Builtin(s), _) => write!(f, "'@{s}'"),
            (TokenKind::IntLit(_) | TokenKind::BigIntLit(_) | TokenKind::FloatLit(_), _) => {
                f.write_str("a number")
            }
            (TokenKind::CharLit(_), _) => f.write_str("a character literal"),
            (TokenKind::StringLit(_) | TokenKind::MultilineStringLine(_), _) => {
                f.write_str("a string literal")
            }
            _ => f.write_str("end of file"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    /// An identifier spelled `@"..."`.
    pub quoted: bool,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self {
            kind,
            span,
            quoted: false,
        }
    }
}
