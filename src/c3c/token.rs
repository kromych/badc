//! C3 lexical tokens.

use alloc::string::String;
use alloc::vec::Vec;

use super::span::Span;

/// Integer literal width/signedness suffix (e.g. `u`, `i64`, `u128`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntSuffix {
    None,
    NonDecimal,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    I128,
    U128,
    Unsigned,
    SignedLong,
    UnsignedLong,
}

/// Floating-point literal width suffix (`f` / `f32`, `f64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatSuffix {
    None,
    F32,
    F64,
}

/// Lexical token kinds for C3.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Identifiers by C3 lexical category
    Ident(String),        // lowercase / ordinary identifier
    TypeIdent(String),    // CamelCase type identifier
    ConstIdent(String),   // ALL_CAPS constant/enum/fault identifier
    CtIdent(String),      // $ident
    CtTypeIdent(String),  // $Type
    CtConstIdent(String), // $CONST
    HashIdent(String),    // #ident
    AtIdent(String),      // @ident
    AtTypeIdent(String),  // @Type
    AtConstIdent(String), // @CONST
    BuiltinIdent(String), // $$ident

    // Literals
    IntLit(u128, IntSuffix),
    FloatLit(f64, FloatSuffix),
    CharLit(u64, u8), // value, byte count (1..=8)
    StringLit(Vec<u8>),
    BytesLit(Vec<u8>),

    // Keywords
    Alias,
    Asm,
    Assert,
    Attrdef,
    Bitstruct,
    Break,
    Case,
    Catch,
    Const,
    Constdef,
    Constset,
    Continue,
    Default,
    Defer,
    Do,
    Else,
    Enum,
    Extern,
    False,
    Faultdef,
    Fn,
    For,
    Foreach,
    ForeachR,
    If,
    Import,
    Inline,
    Interface,
    Lengthof,
    Macro,
    Module,
    Nextcase,
    Null,
    Return,
    Static,
    Struct,
    Switch,
    Tlocal,
    True,
    Try,
    Typedef,
    Typeid,
    Union,
    Var,
    While,

    // Built-in primitive type keywords
    Void,
    Any,
    Fault,
    Bool,
    Char,
    Ichar,
    Short,
    Ushort,
    Int,
    Uint,
    Long,
    Ulong,
    Int128,
    Uint128,
    Isz,
    Usz,
    Iptr,
    Uptr,
    Float16,
    BFloat,
    Float,
    Double,

    // Compile-time `$keyword` forms
    CtAlignof,
    CtAssert,
    CtCase,
    CtDefault,
    CtDefined,
    CtEcho,
    CtElse,
    CtEmbed,
    CtEndfor,
    CtEndforeach,
    CtEndif,
    CtEndswitch,
    CtError,
    CtEval,
    CtEvalType,
    CtExtNameof,
    CtFeature,
    CtFor,
    CtForeach,
    CtIf,
    CtNameof,
    CtQnameof,
    CtSizeof,
    CtStringify,
    CtSwitch,
    CtTypefrom,
    CtTypeof,
    CtVaarg,
    CtVacount,
    CtVasplat,

    /// Doc comment `<* ... *>` carrying design-by-contract `@require`/`@ensure` clauses.
    DocComment(String),

    // Punctuation & operators
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LVec, // [<
    RVec, // >]
    Comma,
    Semi,
    Colon,
    Scope, // ::
    Dot,
    DotDot,   // ..
    Ellipsis, // ...
    Arrow,    // ->
    Implies,  // =>
    Question,
    QuestQuest, // ??
    Elvis,      // ?:
    Bang,
    BangBang, // !!
    Tilde,
    At,
    Hash,
    Dollar,
    Plus,
    PlusPlus,
    PlusEq,
    Minus,
    MinusMinus,
    MinusEq,
    Star,
    StarEq,
    Slash,
    SlashEq,
    Percent,
    PercentEq,
    Amp,
    AmpAmp,
    AmpEq,
    Pipe,
    PipePipe,
    PipeEq,
    Caret,
    CaretEq,
    Shl,
    ShlEq,
    Shr,
    ShrEq,
    Eq,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    CtConcat,   // +++
    CtConcatEq, // +++=
    CtAnd,      // &&&
    CtOr,       // |||
    CtTernary,  // ???

    Eof,
}

impl TokenKind {
    pub fn is_primitive_type(&self) -> bool {
        matches!(
            self,
            TokenKind::Void
                | TokenKind::Any
                | TokenKind::Fault
                | TokenKind::Bool
                | TokenKind::Char
                | TokenKind::Ichar
                | TokenKind::Short
                | TokenKind::Ushort
                | TokenKind::Int
                | TokenKind::Uint
                | TokenKind::Long
                | TokenKind::Ulong
                | TokenKind::Int128
                | TokenKind::Uint128
                | TokenKind::Isz
                | TokenKind::Usz
                | TokenKind::Iptr
                | TokenKind::Uptr
                | TokenKind::Float16
                | TokenKind::BFloat
                | TokenKind::Float
                | TokenKind::Double
                | TokenKind::Typeid
        )
    }

    pub fn as_ident_str(&self) -> Option<&str> {
        match self {
            TokenKind::Ident(s)
            | TokenKind::TypeIdent(s)
            | TokenKind::ConstIdent(s)
            | TokenKind::CtIdent(s)
            | TokenKind::CtTypeIdent(s)
            | TokenKind::CtConstIdent(s)
            | TokenKind::HashIdent(s)
            | TokenKind::AtIdent(s)
            | TokenKind::AtTypeIdent(s)
            | TokenKind::AtConstIdent(s)
            | TokenKind::BuiltinIdent(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// A single lexed token with its byte span.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}
