//! The text that `stringify!` makes of tokens.

use alloc::string::String;
use alloc::vec::Vec;

use super::builtin_macros::strip_hygiene_suffix;
use crate::rust::token::{Kw, Token, TokenKind};

/// The reserved words that the lexer reads as identifiers.
const KEYWORDS: &[&str] = &[
    "_", "abstract", "async", "await", "become", "box", "do", "dyn", "final", "gen", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// What stands before a token.
enum Last<'a> {
    Nothing,
    Token(&'a Token),
    /// What a macro substituted for `$x`.
    Fragment,
}

/// Tokens that touch in the source touch in the text. Between others there is a space, except
/// where none is usual.
// TODO: rustc breaks lines longer than 78 columns, and only some fragments are marked.
pub(super) fn stringify(tokens: &[Token]) -> String {
    let mut out = String::new();
    // Whether the braces around the token have spaces inside.
    let mut braces = Vec::new();
    let mut last = Last::Nothing;
    for (i, t) in tokens.iter().enumerate() {
        let next = match &t.kind {
            TokenKind::Eof => continue,
            TokenKind::FragOpen(_) | TokenKind::LParen | TokenKind::LBracket => Last::Nothing,
            TokenKind::LBrace => Last::Nothing,
            TokenKind::FragClose(_) => Last::Fragment,
            _ => Last::Token(t),
        };
        let has_space = match &t.kind {
            TokenKind::FragClose(_) | TokenKind::RParen | TokenKind::RBracket => false,
            TokenKind::RBrace => braces.pop() == Some(true),
            _ => has_space(&last, t),
        };
        if has_space {
            out.push(' ');
        }
        last = next;
        match &t.kind {
            TokenKind::FragOpen(_) | TokenKind::FragClose(_) => {}
            TokenKind::Ident(name) if !t.is_raw => out.push_str(strip_hygiene_suffix(name)),
            _ => out.push_str(&t.to_source_string()),
        }
        if t.kind == TokenKind::LBrace {
            let is_empty = tokens
                .get(i + 1)
                .is_some_and(|t| t.kind == TokenKind::RBrace);
            let is_spaced = !t.is_joint && !is_empty;
            braces.push(is_spaced);
            if is_spaced {
                out.push(' ');
            }
        }
    }
    out
}

fn has_space(last: &Last, t: &Token) -> bool {
    use TokenKind as K;
    let last = match last {
        Last::Nothing => return false,
        Last::Token(t) if t.is_joint => return false,
        Last::Token(t) => Some(*t),
        Last::Fragment => None,
    };
    let kind = last.map(|t| &t.kind);
    let after_punct = kind.is_some_and(is_punct);
    match (kind, &t.kind) {
        (Some(K::Dot), next) if !is_punct(next) => false,
        (Some(K::Dollar), K::Ident(_) | K::Kw(_)) => false,
        (_, K::Comma | K::Semi | K::Dot) if !after_punct => false,
        (Some(K::Ident(name)), K::LParen | K::Bang) => {
            KEYWORDS.contains(&name.as_str()) && last.is_some_and(|t| !t.is_raw)
        }
        (Some(K::Kw(Kw::Fn | Kw::SelfUpper | Kw::Pub)), K::LParen) => false,
        (Some(K::Pound), K::LBracket) => false,
        _ => true,
    }
}

fn is_punct(kind: &TokenKind) -> bool {
    use TokenKind as K;
    !matches!(
        kind,
        K::Kw(_)
            | K::Ident(_)
            | K::Lifetime(_)
            | K::IntLit { .. }
            | K::FloatLit { .. }
            | K::UnknownSuffixedLit(_)
            | K::CharLit(_)
            | K::ByteLit(_)
            | K::StrLit(_)
            | K::RawStrLit(..)
            | K::ByteStrLit(_)
            | K::CStrLit(_)
            | K::LParen
            | K::RParen
            | K::LBracket
            | K::RBracket
            | K::LBrace
            | K::RBrace
            | K::FragOpen(_)
    )
}
