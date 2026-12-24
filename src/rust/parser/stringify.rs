//! The text that `stringify!` makes of tokens.

use alloc::string::String;

use super::builtin_macros::strip_hygiene_suffix;
use crate::rust::token::{Kw, Token, TokenKind};

/// The keywords that the lexer reads as identifiers.
const KEYWORDS: &[&str] = &[
    "abstract", "async", "await", "become", "box", "do", "dyn", "final", "gen", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// Tokens that touch in the source touch in the text. Between others there is a space, except
/// where none is usual.
pub(super) fn stringify(tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut last: Option<&Token> = None;
    for t in tokens {
        if matches!(
            t.kind,
            TokenKind::FragOpen(_) | TokenKind::FragClose(_) | TokenKind::Eof
        ) {
            continue;
        }
        if last.is_some_and(|last| has_space(last, t)) {
            out.push(' ');
        }
        match &t.kind {
            TokenKind::Ident(name) if !t.is_raw => out.push_str(strip_hygiene_suffix(name)),
            _ => out.push_str(&t.to_source_string()),
        }
        last = Some(t);
    }
    out
}

fn has_space(a: &Token, b: &Token) -> bool {
    use TokenKind as K;
    match (&a.kind, &b.kind) {
        (K::LBrace, K::RBrace) => return false,
        (K::LBrace, _) | (_, K::RBrace) => return true,
        (K::LParen | K::LBracket, _) | (_, K::RParen | K::RBracket) => return false,
        _ => {}
    }
    let is_near = a.span.end == b.span.start && a.span != b.span;
    !is_near
        && match (&a.kind, &b.kind) {
            (K::Dot, next) if !is_punct(next) => false,
            (K::Dollar, K::Ident(_)) => false,
            (last, K::Comma | K::Semi | K::Dot) if !is_punct(last) => false,
            (K::Ident(name), K::LParen) => !a.is_raw && KEYWORDS.contains(&name.as_str()),
            (K::Kw(Kw::Fn | Kw::SelfUpper | Kw::Pub), K::LParen) => false,
            (K::Pound, K::LBracket) => false,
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
    )
}
