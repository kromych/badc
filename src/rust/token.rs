//! Rust token definitions for parsing and declarative macro expansion.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;

use super::hygiene::Context;
use super::span::{Edition, Span};
use super::text::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kw {
    As,
    Break,
    Const,
    Continue,
    Crate,
    /// `$crate` in the body of a macro. Source text cannot have this word.
    DollarCrate,
    Else,
    Enum,
    Extern,
    False,
    Fn,
    For,
    If,
    Impl,
    In,
    Let,
    Loop,
    Match,
    Mod,
    Move,
    Mut,
    Pub,
    Ref,
    Return,
    SelfLower,
    SelfUpper,
    Static,
    Struct,
    Super,
    Trait,
    True,
    Type,
    Unsafe,
    Use,
    Where,
    While,
}

impl Kw {
    /// Whether the word can begin a path.
    pub fn is_path_root(self) -> bool {
        matches!(
            self,
            Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate | Kw::DollarCrate
        )
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "as" => Kw::As,
            "break" => Kw::Break,
            "const" => Kw::Const,
            "continue" => Kw::Continue,
            "crate" => Kw::Crate,
            "$crate" => Kw::DollarCrate,
            "else" => Kw::Else,
            "enum" => Kw::Enum,
            "extern" => Kw::Extern,
            "false" => Kw::False,
            "fn" => Kw::Fn,
            "for" => Kw::For,
            "if" => Kw::If,
            "impl" => Kw::Impl,
            "in" => Kw::In,
            "let" => Kw::Let,
            "loop" => Kw::Loop,
            "match" => Kw::Match,
            "mod" => Kw::Mod,
            "move" => Kw::Move,
            "mut" => Kw::Mut,
            "pub" => Kw::Pub,
            "ref" => Kw::Ref,
            "return" => Kw::Return,
            "self" => Kw::SelfLower,
            "Self" => Kw::SelfUpper,
            "static" => Kw::Static,
            "struct" => Kw::Struct,
            "super" => Kw::Super,
            "trait" => Kw::Trait,
            "true" => Kw::True,
            "type" => Kw::Type,
            "unsafe" => Kw::Unsafe,
            "use" => Kw::Use,
            "where" => Kw::Where,
            "while" => Kw::While,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kw::As => "as",
            Kw::Break => "break",
            Kw::Const => "const",
            Kw::Continue => "continue",
            Kw::Crate => "crate",
            Kw::DollarCrate => "$crate",
            Kw::Else => "else",
            Kw::Enum => "enum",
            Kw::Extern => "extern",
            Kw::False => "false",
            Kw::Fn => "fn",
            Kw::For => "for",
            Kw::If => "if",
            Kw::Impl => "impl",
            Kw::In => "in",
            Kw::Let => "let",
            Kw::Loop => "loop",
            Kw::Match => "match",
            Kw::Mod => "mod",
            Kw::Move => "move",
            Kw::Mut => "mut",
            Kw::Pub => "pub",
            Kw::Ref => "ref",
            Kw::Return => "return",
            Kw::SelfLower => "self",
            Kw::SelfUpper => "Self",
            Kw::Static => "static",
            Kw::Struct => "struct",
            Kw::Super => "super",
            Kw::Trait => "trait",
            Kw::True => "true",
            Kw::Type => "type",
            Kw::Unsafe => "unsafe",
            Kw::Use => "use",
            Kw::Where => "where",
            Kw::While => "while",
        }
    }
}

/// The type that the suffix of an integer literal names.
pub use super::types::IntKind as IntSuffix;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloatSuffix {
    F32,
    F64,
}

impl FloatSuffix {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "f32" => FloatSuffix::F32,
            "f64" => FloatSuffix::F64,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FloatSuffix::F32 => "f32",
            FloatSuffix::F64 => "f64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Delim {
    Paren,
    Bracket,
    Brace,
}

/// The kind of a fragment that a macro substitutes for a metavariable. Macros see each as a
/// unit; an identifier, a lifetime, and a token tree are the tokens themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FragGroup {
    Expr,
    Literal,
    Ty,
    Pat,
    Path,
    Block,
    Stmt,
    Item,
    Vis,
    Meta,
}

impl core::fmt::Display for FragGroup {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            FragGroup::Expr => "expr",
            FragGroup::Literal => "literal",
            FragGroup::Ty => "ty",
            FragGroup::Pat => "pat",
            FragGroup::Path => "path",
            FragGroup::Block => "block",
            FragGroup::Stmt => "stmt",
            FragGroup::Item => "item",
            FragGroup::Vis => "vis",
            FragGroup::Meta => "meta",
        })
    }
}

impl FragGroup {
    /// Whether the parser looks for the borders of the fragment.
    fn is_visible(self) -> bool {
        matches!(self, FragGroup::Expr | FragGroup::Ty | FragGroup::Pat)
    }

    /// Whether what follows the fragment can belong to a larger one of the same kind.
    pub fn goes_on(self) -> bool {
        matches!(self, FragGroup::Expr | FragGroup::Pat)
    }
}

/// The value of an integer literal, in the size of two words without the alignment of `u128`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Wide([u64; 2]);

impl Wide {
    pub fn get(self) -> u128 {
        u128::from(self.0[0]) | u128::from(self.0[1]) << 64
    }
}

impl From<u128> for Wide {
    fn from(value: u128) -> Self {
        Self([value as u64, (value >> 64) as u64])
    }
}

impl core::fmt::Debug for Wide {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.get().fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloatLit {
    pub value: f64,
    pub suffix: Option<FloatSuffix>,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InvalidLit {
    pub text: String,
    /// Why it is no expression.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Kw(Kw),
    Ident(Text),
    Lifetime(Text),
    IntLit {
        value: Wide,
        suffix: Option<IntSuffix>,
        /// Written in decimal digits alone, as the name of a field is.
        is_plain: bool,
    },
    FloatLit(Box<FloatLit>),
    /// A literal with a suffix that no expression has. A macro can take it.
    InvalidLit(Box<InvalidLit>),
    CharLit(char),
    ByteLit(u8),
    StrLit(Text),
    RawStrLit(Text, u8),
    ByteStrLit(Rc<[u8]>),
    CStrLit(Rc<[u8]>),

    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,

    /// The borders of a fragment.
    FragOpen(FragGroup),
    FragClose(FragGroup),

    // Single-character punctuation.
    Semi,
    Comma,
    Dot,
    At,
    Pound,
    Tilde,
    Question,
    Colon,
    Dollar,
    Eq,
    Bang,
    Lt,
    Gt,
    Minus,
    And,
    Or,
    Plus,
    Star,
    Slash,
    Caret,
    Percent,

    // Multi-character punctuation.
    ColonColon,
    Arrow,
    FatArrow,
    DotDot,
    DotDotEq,
    DotDotDot,
    EqEq,
    Ne,
    Le,
    Ge,
    AndAnd,
    OrOr,
    Shl,
    Shr,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    AndEq,
    OrEq,
    CaretEq,
    ShlEq,
    /// `<-`, which the grammar does not use.
    LeftArrow,
    ShrEq,

    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub is_raw: bool,
    /// Nothing separates the token from the next one.
    pub is_joint: bool,
    /// The text of a literal, unless it is plainly the one which `kind` alone gives.
    pub spelling: Option<Rc<String>>,
    /// The macro expansions that made the token.
    pub context: Context,
}

// Macros copy tokens all the time.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Token>() == 48);

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self {
            kind,
            span,
            is_raw: false,
            is_joint: false,
            spelling: None,
            context: Context::default(),
        }
    }

    /// Whether the token is `word`, which is a keyword in some places only.
    pub fn is_word(&self, word: &str) -> bool {
        !self.is_raw && matches!(&self.kind, TokenKind::Ident(name) if name == word)
    }

    /// Whether the token is `word`, which is a keyword from `edition` on.
    pub fn is_word_since(&self, word: &str, edition: Edition) -> bool {
        self.is_word(word) && self.span.edition() >= edition
    }

    /// The name that the token is, if it is no reserved word.
    pub fn name(&self) -> Option<&str> {
        match &self.kind {
            TokenKind::Ident(name) if self.is_raw || !is_reserved(name, self.span.edition()) => {
                Some(name)
            }
            _ => None,
        }
    }

    /// The token as messages name it.
    pub fn description(&self) -> String {
        let what = match &self.kind {
            TokenKind::FragOpen(group) => return format!("`{group}` metavariable"),
            TokenKind::Kw(Kw::DollarCrate) => "reserved identifier ",
            TokenKind::Kw(_) => "keyword ",
            TokenKind::Ident(_) if self.name().is_some() => "",
            TokenKind::Ident(name) => match &**name {
                "_" => "reserved identifier ",
                "async" | "await" | "dyn" => "keyword ",
                _ => "reserved keyword ",
            },
            _ => "",
        };
        format!("{what}`{}`", self.to_source_string())
    }

    pub fn to_source_string(&self) -> String {
        if let Some(text) = &self.spelling {
            return String::clone(text);
        }
        if self.is_raw {
            match &self.kind {
                TokenKind::Ident(s) => return format!("r#{s}"),
                TokenKind::Lifetime(s) => return format!("'r#{s}"),
                _ => {}
            }
        }
        self.kind.to_source_string()
    }
}

impl TokenKind {
    /// The first character of an operator that is two tokens where the grammar expects that
    /// character alone, and the rest.
    pub fn split(&self) -> Option<(TokenKind, TokenKind)> {
        Some(match self {
            Self::Shr => (Self::Gt, Self::Gt),
            Self::Ge => (Self::Gt, Self::Eq),
            Self::ShrEq => (Self::Gt, Self::Ge),
            Self::Shl => (Self::Lt, Self::Lt),
            Self::Le => (Self::Lt, Self::Eq),
            Self::ShlEq => (Self::Lt, Self::Le),
            Self::LeftArrow => (Self::Lt, Self::Minus),
            Self::AndAnd => (Self::And, Self::And),
            Self::AndEq => (Self::And, Self::Eq),
            Self::OrOr => (Self::Or, Self::Or),
            Self::OrEq => (Self::Or, Self::Eq),
            Self::PlusEq => (Self::Plus, Self::Eq),
            _ => return None,
        })
    }

    /// The operator that `self` and the character `next` make up together.
    pub fn glue(&self, next: &TokenKind) -> Option<TokenKind> {
        Some(match (self, next) {
            (Self::Eq, Self::Eq) => Self::EqEq,
            (Self::Eq, Self::Gt) => Self::FatArrow,
            (Self::Lt, Self::Eq) => Self::Le,
            (Self::Lt, Self::Lt) => Self::Shl,
            (Self::Lt, Self::Minus) => Self::LeftArrow,
            (Self::Gt, Self::Eq) => Self::Ge,
            (Self::Gt, Self::Gt) => Self::Shr,
            (Self::Shl, Self::Eq) => Self::ShlEq,
            (Self::Shr, Self::Eq) => Self::ShrEq,
            (Self::Bang, Self::Eq) => Self::Ne,
            (Self::Plus, Self::Eq) => Self::PlusEq,
            (Self::Minus, Self::Eq) => Self::MinusEq,
            (Self::Minus, Self::Gt) => Self::Arrow,
            (Self::Star, Self::Eq) => Self::StarEq,
            (Self::Slash, Self::Eq) => Self::SlashEq,
            (Self::Percent, Self::Eq) => Self::PercentEq,
            (Self::Caret, Self::Eq) => Self::CaretEq,
            (Self::And, Self::And) => Self::AndAnd,
            (Self::And, Self::Eq) => Self::AndEq,
            (Self::Or, Self::Or) => Self::OrOr,
            (Self::Or, Self::Eq) => Self::OrEq,
            (Self::Dot, Self::Dot) => Self::DotDot,
            (Self::DotDot, Self::Dot) => Self::DotDotDot,
            (Self::DotDot, Self::Eq) => Self::DotDotEq,
            (Self::Colon, Self::Colon) => Self::ColonColon,
            _ => return None,
        })
    }

    /// Whether a list of generic arguments can begin with the token.
    pub fn opens_args(&self) -> bool {
        matches!(self, Self::Lt | Self::Shl | Self::LeftArrow)
    }

    /// Whether the token is a literal of a number, which can follow a minus sign.
    pub fn is_number(&self) -> bool {
        match self {
            Self::IntLit { .. } | Self::FloatLit(_) => true,
            Self::InvalidLit(lit) => lit.text.starts_with(|c: char| c.is_ascii_digit()),
            _ => false,
        }
    }

    /// Whether it is `other`. The kinds tell most tokens apart without a call.
    #[inline]
    pub fn is(&self, other: &Self) -> bool {
        core::mem::discriminant(self) == core::mem::discriminant(other) && self == other
    }

    /// Whether an expression can begin with it.
    pub fn starts_operand(&self) -> bool {
        matches!(
            self,
            Self::IntLit { .. }
                | Self::FloatLit(_)
                | Self::CharLit(_)
                | Self::ByteLit(_)
                | Self::StrLit(_)
                | Self::RawStrLit(_, _)
                | Self::ByteStrLit(_)
                | Self::CStrLit(_)
                | Self::InvalidLit(_)
                | Self::Ident(_)
                | Self::Lifetime(_)
                | Self::ColonColon
                | Self::Lt
                | Self::Shl
                | Self::Pound
                | Self::LParen
                | Self::LBracket
                | Self::LBrace
                | Self::Minus
                | Self::Bang
                | Self::Star
                | Self::And
                | Self::AndAnd
                | Self::Or
                | Self::OrOr
                | Self::DotDot
                | Self::DotDotEq
                | Self::FragOpen(FragGroup::Expr | FragGroup::Ty)
                | Self::Kw(
                    Kw::True
                        | Kw::False
                        | Kw::Move
                        | Kw::SelfLower
                        | Kw::SelfUpper
                        | Kw::Super
                        | Kw::Crate
                        | Kw::DollarCrate
                        | Kw::If
                        | Kw::Match
                        | Kw::Loop
                        | Kw::While
                        | Kw::For
                        | Kw::Break
                        | Kw::Continue
                        | Kw::Return
                        | Kw::Unsafe
                        | Kw::Const
                )
        )
    }

    pub fn is_literal(&self) -> bool {
        matches!(
            self,
            Self::IntLit { .. }
                | Self::FloatLit(_)
                | Self::InvalidLit(_)
                | Self::CharLit(_)
                | Self::ByteLit(_)
                | Self::StrLit(_)
                | Self::RawStrLit(..)
                | Self::ByteStrLit(_)
                | Self::CStrLit(_)
        )
    }

    /// Whether this is a border of a fragment that the parser does not look for.
    pub fn is_hidden_border(&self) -> bool {
        matches!(self, TokenKind::FragOpen(g) | TokenKind::FragClose(g) if !g.is_visible())
    }

    pub fn is_open_delim(&self) -> Option<Delim> {
        match self {
            TokenKind::LParen => Some(Delim::Paren),
            TokenKind::LBracket => Some(Delim::Bracket),
            TokenKind::LBrace => Some(Delim::Brace),
            _ => None,
        }
    }

    pub fn is_close_delim(&self) -> Option<Delim> {
        match self {
            TokenKind::RParen => Some(Delim::Paren),
            TokenKind::RBracket => Some(Delim::Bracket),
            TokenKind::RBrace => Some(Delim::Brace),
            _ => None,
        }
    }

    /// Render token back to source text for `stringify!` and diagnostics.
    pub fn to_source_string(&self) -> String {
        match self {
            TokenKind::Kw(k) => String::from(k.as_str()),
            TokenKind::Ident(s) => String::from(s),
            TokenKind::Lifetime(s) => format!("'{s}"),
            TokenKind::IntLit { value, suffix, .. } => {
                format!("{}{}", value.get(), suffix.map_or("", IntSuffix::name))
            }
            TokenKind::FloatLit(lit) => {
                let FloatLit { value, suffix, raw } = &**lit;
                let s = if raw.is_empty() {
                    format!("{value}")
                } else {
                    raw.clone()
                };
                match suffix {
                    Some(sfx) => format!("{s}{}", sfx.as_str()),
                    None => s,
                }
            }
            TokenKind::InvalidLit(lit) => lit.text.clone(),
            TokenKind::CharLit(c) => format!("{c:?}"),
            TokenKind::ByteLit(b) => {
                let mut out = String::from("b'");
                match *b {
                    b'\\' => out.push_str("\\\\"),
                    b'\'' => out.push_str("\\'"),
                    b'\n' => out.push_str("\\n"),
                    b'\r' => out.push_str("\\r"),
                    b'\t' => out.push_str("\\t"),
                    b'\0' => out.push_str("\\0"),
                    0x20..=0x7e => out.push(*b as char),
                    other => out.push_str(&format!("\\x{other:02x}")),
                }
                out.push('\'');
                out
            }
            TokenKind::StrLit(s) => format!("{s:?}"),
            TokenKind::RawStrLit(s, hashes) => {
                let h = "#".repeat(*hashes as usize);
                format!("r{h}\"{s}\"{h}")
            }
            TokenKind::ByteStrLit(bytes) => {
                let mut out = String::from("b\"");
                for &b in bytes.iter() {
                    match b {
                        b'\\' => out.push_str("\\\\"),
                        b'"' => out.push_str("\\\""),
                        b'\n' => out.push_str("\\n"),
                        b'\r' => out.push_str("\\r"),
                        b'\t' => out.push_str("\\t"),
                        b'\0' => out.push_str("\\0"),
                        0x20..=0x7e => out.push(b as char),
                        other => out.push_str(&format!("\\x{other:02x}")),
                    }
                }
                out.push('"');
                out
            }
            TokenKind::CStrLit(bytes) => {
                let mut out = String::from("c\"");
                for &b in bytes.iter() {
                    match b {
                        b'\\' => out.push_str("\\\\"),
                        b'"' => out.push_str("\\\""),
                        b'\n' => out.push_str("\\n"),
                        b'\r' => out.push_str("\\r"),
                        b'\t' => out.push_str("\\t"),
                        b'\0' => out.push_str("\\0"),
                        0x20..=0x7e => out.push(b as char),
                        other => out.push_str(&format!("\\x{other:02x}")),
                    }
                }
                out.push('"');
                out
            }
            TokenKind::LParen => String::from("("),
            TokenKind::RParen => String::from(")"),
            TokenKind::LBracket => String::from("["),
            TokenKind::RBracket => String::from("]"),
            TokenKind::LBrace => String::from("{"),
            TokenKind::RBrace => String::from("}"),
            TokenKind::FragOpen(_) | TokenKind::FragClose(_) => String::new(),
            TokenKind::Semi => String::from(";"),
            TokenKind::Comma => String::from(","),
            TokenKind::Dot => String::from("."),
            TokenKind::At => String::from("@"),
            TokenKind::Pound => String::from("#"),
            TokenKind::Tilde => String::from("~"),
            TokenKind::Question => String::from("?"),
            TokenKind::Colon => String::from(":"),
            TokenKind::Dollar => String::from("$"),
            TokenKind::Eq => String::from("="),
            TokenKind::Bang => String::from("!"),
            TokenKind::Lt => String::from("<"),
            TokenKind::Gt => String::from(">"),
            TokenKind::Minus => String::from("-"),
            TokenKind::And => String::from("&"),
            TokenKind::Or => String::from("|"),
            TokenKind::Plus => String::from("+"),
            TokenKind::Star => String::from("*"),
            TokenKind::Slash => String::from("/"),
            TokenKind::Caret => String::from("^"),
            TokenKind::Percent => String::from("%"),
            TokenKind::ColonColon => String::from("::"),
            TokenKind::Arrow => String::from("->"),
            TokenKind::FatArrow => String::from("=>"),
            TokenKind::DotDot => String::from(".."),
            TokenKind::DotDotEq => String::from("..="),
            TokenKind::DotDotDot => String::from("..."),
            TokenKind::EqEq => String::from("=="),
            TokenKind::Ne => String::from("!="),
            TokenKind::Le => String::from("<="),
            TokenKind::Ge => String::from(">="),
            TokenKind::AndAnd => String::from("&&"),
            TokenKind::OrOr => String::from("||"),
            TokenKind::Shl => String::from("<<"),
            TokenKind::Shr => String::from(">>"),
            TokenKind::PlusEq => String::from("+="),
            TokenKind::MinusEq => String::from("-="),
            TokenKind::StarEq => String::from("*="),
            TokenKind::SlashEq => String::from("/="),
            TokenKind::PercentEq => String::from("%="),
            TokenKind::AndEq => String::from("&="),
            TokenKind::OrEq => String::from("|="),
            TokenKind::CaretEq => String::from("^="),
            TokenKind::ShlEq => String::from("<<="),
            TokenKind::LeftArrow => String::from("<-"),
            TokenKind::ShrEq => String::from(">>="),
            TokenKind::Eof => String::from("<eof>"),
        }
    }
}

/// Whether the word is reserved in `edition` and no keyword of its own for the lexer.
pub fn is_reserved(word: &str, edition: Edition) -> bool {
    match word {
        "_" | "abstract" | "become" | "box" | "do" | "final" | "macro" | "override" | "priv"
        | "typeof" | "unsized" | "virtual" | "yield" => true,
        "async" | "await" | "dyn" | "try" => edition >= Edition::E2018,
        "gen" => edition >= Edition::E2024,
        _ => false,
    }
}
