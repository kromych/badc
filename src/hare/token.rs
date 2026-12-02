use alloc::string::String;
use alloc::vec::Vec;

use super::error::Loc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumSuffix {
    None,
    I,
    U,
    Z,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Attributes
    AttrDefined,
    AttrFini,
    AttrInit,
    AttrPacked,
    AttrSymbol,
    AttrTest,
    AttrThreadlocal,
    AttrUndefined,

    // Keywords
    Underscore,
    Abort,
    Align,
    Alloc,
    Append,
    As,
    Assert,
    Bool,
    Break,
    Case,
    Const,
    Continue,
    Def,
    Defer,
    Delete,
    Done,
    Else,
    Enum,
    Export,
    F32,
    F64,
    False,
    Fn,
    For,
    Free,
    I8,
    I16,
    I32,
    I64,
    If,
    Insert,
    Int,
    Is,
    Len,
    Let,
    Match,
    Never,
    Nomem,
    Null,
    Nullable,
    Offset,
    Opaque,
    Return,
    Rune,
    Size,
    Static,
    Str,
    Struct,
    Switch,
    True,
    Type,
    U8,
    U16,
    U32,
    U64,
    Uint,
    Uintptr,
    Union,
    Use,
    Vaarg,
    Vaend,
    Valist,
    Vastart,
    Void,
    Yield,

    // Operators and punctuation
    Arrow,       // =>
    BandEq,      // &=
    Band,        // &
    Bnot,        // ~
    Bor,         // |
    BorEq,       // |=
    Bxor,        // ^
    BxorEq,      // ^=
    Colon,       // :
    DoubleColon, // ::
    Comma,       // ,
    Div,         // /
    DivEq,       // /=
    Dot,         // .
    DoubleDot,   // ..
    Ellipsis,    // ...
    Equal,       // =
    Lequal,      // ==
    Greater,     // >
    GreaterEq,   // >=
    Land,        // &&
    LandEq,      // &&=
    Lbrace,      // {
    Lbracket,    // [
    Less,        // <
    LessEq,      // <=
    Lnot,        // !
    Nequal,      // !=
    Lor,         // ||
    LorEq,       // ||=
    Lparen,      // (
    Lshift,      // <<
    LshiftEq,    // <<=
    Lxor,        // ^^
    LxorEq,      // ^^=
    Minus,       // -
    MinusEq,     // -=
    Mod,         // %
    ModEq,       // %=
    Plus,        // +
    PlusEq,      // +=
    Question,    // ?
    Rbrace,      // }
    Rbracket,    // ]
    Rparen,      // )
    Rshift,      // >>
    RshiftEq,    // >>=
    Semicolon,   // ;
    Times,       // *
    TimesEq,     // *=

    // Payload tokens
    Name(String),
    IntLit { val: u64, suffix: NumSuffix },
    FloatLit { val: f64, suffix: NumSuffix },
    RuneLit(char),
    StrLit(Vec<u8>),

    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub loc: Loc,
}

pub fn lookup_keyword(s: &str) -> Option<TokenKind> {
    use TokenKind::*;
    Some(match s {
        "@defined" => AttrDefined,
        "@fini" => AttrFini,
        "@init" => AttrInit,
        "@packed" => AttrPacked,
        "@symbol" => AttrSymbol,
        "@test" => AttrTest,
        "@threadlocal" => AttrThreadlocal,
        "@undefined" => AttrUndefined,
        "_" => Underscore,
        "abort" => Abort,
        "align" => Align,
        "alloc" => Alloc,
        "append" => Append,
        "as" => As,
        "assert" => Assert,
        "bool" => Bool,
        "break" => Break,
        "case" => Case,
        "const" => Const,
        "continue" => Continue,
        "def" => Def,
        "defer" => Defer,
        "delete" => Delete,
        "done" => Done,
        "else" => Else,
        "enum" => Enum,
        "export" => Export,
        "f32" => F32,
        "f64" => F64,
        "false" => False,
        "fn" => Fn,
        "for" => For,
        "free" => Free,
        "i8" => I8,
        "i16" => I16,
        "i32" => I32,
        "i64" => I64,
        "if" => If,
        "insert" => Insert,
        "int" => Int,
        "is" => Is,
        "len" => Len,
        "let" => Let,
        "match" => Match,
        "never" => Never,
        "nomem" => Nomem,
        "null" => Null,
        "nullable" => Nullable,
        "offset" => Offset,
        "opaque" => Opaque,
        "return" => Return,
        "rune" => Rune,
        "size" => Size,
        "static" => Static,
        "str" => Str,
        "struct" => Struct,
        "switch" => Switch,
        "true" => True,
        "type" => Type,
        "u8" => U8,
        "u16" => U16,
        "u32" => U32,
        "u64" => U64,
        "uint" => Uint,
        "uintptr" => Uintptr,
        "union" => Union,
        "use" => Use,
        "vaarg" => Vaarg,
        "vaend" => Vaend,
        "valist" => Valist,
        "vastart" => Vastart,
        "void" => Void,
        "yield" => Yield,
        _ => return None,
    })
}
