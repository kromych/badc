//! Rust lexer wrapping `ra_ap_rustc_lexer` into rich `Token`s with spans,
//! unescaped literals, and combined multi-character punctuation.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use ra_ap_rustc_lexer::{
    Base, DocStyle, FrontmatterAllowed, LiteralKind as RLit, TokenKind as RTok,
};

use super::diag::{Phase, RustError};
use super::names;
use super::span::{Edition, Source, Span};
use super::token::{FloatSuffix, IntSuffix, Kw, Token, TokenKind};

/// The tokens of a text, with `TokenKind::Eof` at the end.
pub fn lex(source: &Source) -> Result<Vec<Token>, Vec<RustError>> {
    match lex_with(&source.text, source.edition, source.hides_names()) {
        Ok(mut tokens) => {
            for token in &mut tokens {
                token.span = token.span.placed(source);
            }
            Ok(tokens)
        }
        Err(mut errors) => {
            for error in &mut errors {
                error.span = error.span.placed(source);
            }
            Err(errors)
        }
    }
}

/// The tokens of a text outside of the position space; their spans are offsets.
pub fn lex_text(source: &str) -> Result<Vec<Token>, Vec<RustError>> {
    lex_with(source, Edition::E2021, false)
}

/// The kind of an identifier or a keyword without `r#`.
fn word(text: &str) -> TokenKind {
    match Kw::parse(text) {
        Some(kw) => TokenKind::Kw(kw),
        None => TokenKind::Ident(String::from(text)),
    }
}

/// Whether the raw identifier or lifetime has a name that none can have (Reference,
/// `ident.raw.allowed`, `lex.token.life.raw.reserved`).
fn cannot_be_raw(text: &str) -> bool {
    let name = text.trim_start_matches('\'').trim_start_matches("r#");
    matches!(name, "_" | "crate" | "self" | "Self" | "super")
}

/// The length of the prefix of a token that is one only since edition 2021. Before that, the
/// prefix is a token of its own.
fn separate_prefix(kind: &RTok) -> Option<usize> {
    match kind {
        RTok::Literal {
            kind: RLit::CStr { .. },
            ..
        } => Some(1),
        RTok::Literal {
            kind: RLit::RawCStr { .. },
            ..
        }
        | RTok::RawLifetime => Some(2),
        RTok::ForcedKeywordIdent => Some(1),
        _ => None,
    }
}

fn lex_with(
    source: &str,
    edition: Edition,
    hides_names: bool,
) -> Result<Vec<Token>, Vec<RustError>> {
    let mut errors = Vec::new();
    let mut raw_tokens: Vec<Token> = Vec::with_capacity(source.len() / 4 + 8);

    let start_offset = ra_ap_rustc_lexer::strip_shebang(source).unwrap_or(0);
    let mut pos = start_offset;

    'lex: while pos < source.len() {
        let slice = &source[pos..];
        for tok in ra_ap_rustc_lexer::tokenize(slice, FrontmatterAllowed::No) {
            let len = tok.len as usize;
            let start = pos;
            let end = pos + len;
            pos = end;
            let text = &source[start..end];
            let span = Span::new(start, end);

            if let Some(len) = separate_prefix(&tok.kind).filter(|_| edition < Edition::E2021) {
                let kind = match text[..len].strip_prefix('\'') {
                    Some(name) => TokenKind::Lifetime(String::from(name)),
                    None => TokenKind::Ident(String::from(&text[..len])),
                };
                raw_tokens.push(Token::new(kind, Span::new(start, start + len)));
                pos = start + len;
                continue 'lex;
            }
            match tok.kind {
                RTok::Whitespace | RTok::Frontmatter { .. } => {}
                RTok::LineComment { doc_style } => {
                    if let Some(style) = doc_style {
                        let body = text
                            .strip_prefix("///")
                            .or_else(|| text.strip_prefix("//!"))
                            .unwrap_or("");
                        push_doc_attr(&mut raw_tokens, style, body, span);
                    }
                }
                RTok::BlockComment {
                    doc_style,
                    terminated,
                } => {
                    if !terminated {
                        errors.push(RustError::new(
                            Phase::Lex,
                            span,
                            "unterminated block comment",
                        ));
                    } else if let Some(style) = doc_style {
                        let inner = text
                            .strip_prefix("/**")
                            .or_else(|| text.strip_prefix("/*!"))
                            .unwrap_or(text);
                        let body = inner.strip_suffix("*/").unwrap_or(inner);
                        push_doc_attr(&mut raw_tokens, style, body, span);
                    }
                }
                RTok::Ident => {
                    let hidden = || names::hidden(text).filter(|_| hides_names);
                    let kind = match Kw::parse(text) {
                        Some(kw) => TokenKind::Kw(kw),
                        None => TokenKind::Ident(hidden().unwrap_or_else(|| String::from(text))),
                    };
                    raw_tokens.push(Token::new(kind, span));
                }
                RTok::RawIdent | RTok::RawLifetime if cannot_be_raw(text) => {
                    let (name, what) = match text.strip_prefix("'r#") {
                        Some(name) => (name, "lifetime"),
                        None => (text.trim_start_matches("r#"), "identifier"),
                    };
                    let message = format!("`{name}` cannot be a raw {what}");
                    errors.push(RustError::new(Phase::Lex, span, message));
                }
                RTok::RawIdent => {
                    let name = text.strip_prefix("r#").unwrap_or(text);
                    let kind = TokenKind::Ident(String::from(name));
                    raw_tokens.push(Token {
                        is_raw: true,
                        ..Token::new(kind, span)
                    });
                }
                RTok::Lifetime { starts_with_number } => {
                    if starts_with_number {
                        errors.push(RustError::new(
                            Phase::Lex,
                            span,
                            format!("invalid lifetime `{text}`"),
                        ));
                    } else {
                        let name = text.strip_prefix('\'').unwrap_or(text);
                        raw_tokens.push(Token::new(TokenKind::Lifetime(String::from(name)), span));
                    }
                }
                RTok::RawLifetime => {
                    let name = text.strip_prefix("'r#").unwrap_or(text);
                    let kind = TokenKind::Lifetime(String::from(name));
                    raw_tokens.push(Token {
                        is_raw: true,
                        ..Token::new(kind, span)
                    });
                }
                RTok::Literal { kind, suffix_start } => {
                    let suffix_idx = (suffix_start as usize).min(text.len());
                    let body = &text[..suffix_idx];
                    let suffix = &text[suffix_idx..];

                    // Handle nested tuple indexing such as `t.0.1`, where `rustc_lexer`
                    // lexes `0.1` as a single float literal immediately after `.`.
                    if matches!(
                        kind,
                        RLit::Float {
                            base: Base::Decimal,
                            ..
                        }
                    ) && suffix.is_empty()
                        && raw_tokens.last().is_some_and(|t| t.kind == TokenKind::Dot)
                        && !(raw_tokens.len() >= 2
                            && raw_tokens[raw_tokens.len() - 2].kind == TokenKind::Dot
                            && raw_tokens[raw_tokens.len() - 2].span.end()
                                == raw_tokens[raw_tokens.len() - 1].span.start())
                        && let Some(dot_idx) = body.find('.')
                        && !body.contains(['e', 'E'])
                    {
                        let lhs_str = &body[..dot_idx];
                        let rhs_str = &body[dot_idx + 1..];
                        if rhs_str.is_empty()
                            && let Ok(lhs) = lhs_str.replace('_', "").parse::<u128>()
                        {
                            // Handle `self.0.$method` inside macros, where `rustc_lexer` lexes `0.`
                            // as a trailing-dot float literal because `$` is not an ident char.
                            let dot_pos = start + dot_idx;
                            let kind = TokenKind::IntLit {
                                value: lhs,
                                suffix: None,
                            };
                            raw_tokens.push(Token::new(kind, Span::new(start, dot_pos)));
                            raw_tokens.push(Token::new(TokenKind::Dot, Span::new(dot_pos, end)));
                            continue;
                        }
                        if !rhs_str.is_empty()
                            && let (Ok(lhs), Ok(rhs)) = (
                                lhs_str.replace('_', "").parse::<u128>(),
                                rhs_str.replace('_', "").parse::<u128>(),
                            )
                        {
                            let dot_pos = start + dot_idx;
                            let kind = TokenKind::IntLit {
                                value: lhs,
                                suffix: None,
                            };
                            raw_tokens.push(Token::new(kind, Span::new(start, dot_pos)));
                            raw_tokens
                                .push(Token::new(TokenKind::Dot, Span::new(dot_pos, dot_pos + 1)));
                            let kind = TokenKind::IntLit {
                                value: rhs,
                                suffix: None,
                            };
                            raw_tokens.push(Token::new(kind, Span::new(dot_pos + 1, end)));
                            continue;
                        }
                    }

                    match decode_literal(kind, body, suffix, span) {
                        Ok(kind) => {
                            let mut token = Token::new(kind, span);
                            if token.kind.to_source_string() != text {
                                token.spelling = Some(Rc::new(String::from(text)));
                            }
                            raw_tokens.push(token);
                        }
                        Err(e) => errors.push(e),
                    }
                }
                RTok::Semi => raw_tokens.push(Token::new(TokenKind::Semi, span)),
                RTok::Comma => raw_tokens.push(Token::new(TokenKind::Comma, span)),
                RTok::Dot => raw_tokens.push(Token::new(TokenKind::Dot, span)),
                RTok::OpenParen => raw_tokens.push(Token::new(TokenKind::LParen, span)),
                RTok::CloseParen => raw_tokens.push(Token::new(TokenKind::RParen, span)),
                RTok::OpenBrace => raw_tokens.push(Token::new(TokenKind::LBrace, span)),
                RTok::CloseBrace => raw_tokens.push(Token::new(TokenKind::RBrace, span)),
                RTok::OpenBracket => raw_tokens.push(Token::new(TokenKind::LBracket, span)),
                RTok::CloseBracket => raw_tokens.push(Token::new(TokenKind::RBracket, span)),
                RTok::At => raw_tokens.push(Token::new(TokenKind::At, span)),
                RTok::Pound => raw_tokens.push(Token::new(TokenKind::Pound, span)),
                RTok::Tilde => raw_tokens.push(Token::new(TokenKind::Tilde, span)),
                RTok::Question => raw_tokens.push(Token::new(TokenKind::Question, span)),
                RTok::Colon => raw_tokens.push(Token::new(TokenKind::Colon, span)),
                RTok::Dollar => raw_tokens.push(Token::new(TokenKind::Dollar, span)),
                RTok::Eq => raw_tokens.push(Token::new(TokenKind::Eq, span)),
                RTok::Bang => raw_tokens.push(Token::new(TokenKind::Bang, span)),
                RTok::Lt => raw_tokens.push(Token::new(TokenKind::Lt, span)),
                RTok::Gt => raw_tokens.push(Token::new(TokenKind::Gt, span)),
                RTok::Minus => raw_tokens.push(Token::new(TokenKind::Minus, span)),
                RTok::And => raw_tokens.push(Token::new(TokenKind::And, span)),
                RTok::Or => raw_tokens.push(Token::new(TokenKind::Or, span)),
                RTok::Plus => raw_tokens.push(Token::new(TokenKind::Plus, span)),
                RTok::Star => raw_tokens.push(Token::new(TokenKind::Star, span)),
                RTok::Slash => raw_tokens.push(Token::new(TokenKind::Slash, span)),
                RTok::Caret => raw_tokens.push(Token::new(TokenKind::Caret, span)),
                RTok::Percent => raw_tokens.push(Token::new(TokenKind::Percent, span)),
                RTok::Eof => break 'lex,
                RTok::GuardedStrPrefix if edition < Edition::E2024 => {
                    // One `#` token each, before a string literal or other tokens.
                    let hashes = text.bytes().take_while(|&b| b == b'#').count();
                    for k in 0..hashes {
                        raw_tokens.push(Token::new(
                            TokenKind::Pound,
                            Span::new(start + k, start + k + 1),
                        ));
                    }
                    pos = start + hashes;
                    continue 'lex;
                }
                RTok::GuardedStrPrefix => {
                    let rest = source[start..].trim_start_matches('#');
                    let message = match rest.starts_with('"') {
                        true => "invalid string literal",
                        false => "reserved multi-hash token is forbidden",
                    };
                    errors.push(RustError::new(Phase::Lex, span, message));
                }
                RTok::UnknownPrefix if edition < Edition::E2021 => {
                    raw_tokens.push(Token::new(word(text), span));
                }
                RTok::UnknownPrefixLifetime if edition < Edition::E2021 => {
                    let name = text.strip_prefix('\'').unwrap_or(text);
                    raw_tokens.push(Token::new(TokenKind::Lifetime(String::from(name)), span));
                }
                RTok::ForcedKeywordIdent => {
                    let message = String::from("prefix `k` is unknown");
                    errors.push(RustError::new(Phase::Lex, span, message));
                }
                RTok::UnknownPrefix | RTok::UnknownPrefixLifetime => {
                    let message = format!("prefix `{text}` is unknown");
                    errors.push(RustError::new(Phase::Lex, span, message));
                }
                RTok::InvalidIdent | RTok::Unknown => {
                    errors.push(RustError::new(
                        Phase::Lex,
                        span,
                        format!("unexpected token `{text}`"),
                    ));
                }
            }
        }
        break;
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let mut out = combine_punct(raw_tokens);
    for i in 1..out.len() {
        out[i - 1].is_joint = out[i - 1].span.end() == out[i].span.start();
    }
    let eof_pos = source.len();
    out.push(Token::new(TokenKind::Eof, Span::new(eof_pos, eof_pos)));
    Ok(out)
}

fn push_doc_attr(raw_tokens: &mut Vec<Token>, style: DocStyle, body: &str, span: Span) {
    raw_tokens.push(Token::new(TokenKind::Pound, span));
    if matches!(style, DocStyle::Inner) {
        raw_tokens.push(Token::new(TokenKind::Bang, span));
    }
    raw_tokens.push(Token::new(TokenKind::LBracket, span));
    raw_tokens.push(Token::new(TokenKind::Ident(String::from("doc")), span));
    raw_tokens.push(Token::new(TokenKind::Eq, span));
    let kind = TokenKind::RawStrLit(String::from(body), min_raw_str_hashes(body));
    raw_tokens.push(Token::new(kind, span));
    raw_tokens.push(Token::new(TokenKind::RBracket, span));
}

fn min_raw_str_hashes(s: &str) -> u8 {
    let mut n = 0usize;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] == b'#' {
                j += 1;
            }
            let hashes = j - (i + 1);
            if hashes + 1 > n {
                n = hashes + 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    n.min(255) as u8
}

fn combine_punct(mut raw: Vec<Token>) -> Vec<Token> {
    let mut out = Vec::with_capacity(raw.len() + 1);
    let mut i = 0;
    while i < raw.len() {
        // Try 3-character punctuation when strictly adjacent.
        if i + 2 < raw.len()
            && raw[i].span.end() == raw[i + 1].span.start()
            && raw[i + 1].span.end() == raw[i + 2].span.start()
            && let Some(kind) = match (&raw[i].kind, &raw[i + 1].kind, &raw[i + 2].kind) {
                (TokenKind::Dot, TokenKind::Dot, TokenKind::Eq) => Some(TokenKind::DotDotEq),
                (TokenKind::Dot, TokenKind::Dot, TokenKind::Dot) => Some(TokenKind::DotDotDot),
                (TokenKind::Lt, TokenKind::Lt, TokenKind::Eq) => Some(TokenKind::ShlEq),
                (TokenKind::Gt, TokenKind::Gt, TokenKind::Eq) => Some(TokenKind::ShrEq),
                _ => None,
            }
        {
            out.push(Token::new(kind, raw[i].span.merge(raw[i + 2].span)));
            i += 3;
            continue;
        }

        // Try 2-character punctuation when strictly adjacent.
        if i + 1 < raw.len()
            && raw[i].span.end() == raw[i + 1].span.start()
            && let Some(kind) = match (&raw[i].kind, &raw[i + 1].kind) {
                (TokenKind::Colon, TokenKind::Colon) => Some(TokenKind::ColonColon),
                (TokenKind::Minus, TokenKind::Gt) => Some(TokenKind::Arrow),
                (TokenKind::Eq, TokenKind::Gt) => Some(TokenKind::FatArrow),
                (TokenKind::Dot, TokenKind::Dot) => Some(TokenKind::DotDot),
                (TokenKind::Eq, TokenKind::Eq) => Some(TokenKind::EqEq),
                (TokenKind::Bang, TokenKind::Eq) => Some(TokenKind::Ne),
                (TokenKind::Lt, TokenKind::Eq) => Some(TokenKind::Le),
                (TokenKind::Gt, TokenKind::Eq) => Some(TokenKind::Ge),
                (TokenKind::And, TokenKind::And) => Some(TokenKind::AndAnd),
                (TokenKind::Or, TokenKind::Or) => Some(TokenKind::OrOr),
                (TokenKind::Lt, TokenKind::Lt) => Some(TokenKind::Shl),
                (TokenKind::Gt, TokenKind::Gt) => Some(TokenKind::Shr),
                (TokenKind::Plus, TokenKind::Eq) => Some(TokenKind::PlusEq),
                (TokenKind::Minus, TokenKind::Eq) => Some(TokenKind::MinusEq),
                (TokenKind::Star, TokenKind::Eq) => Some(TokenKind::StarEq),
                (TokenKind::Slash, TokenKind::Eq) => Some(TokenKind::SlashEq),
                (TokenKind::Percent, TokenKind::Eq) => Some(TokenKind::PercentEq),
                (TokenKind::And, TokenKind::Eq) => Some(TokenKind::AndEq),
                (TokenKind::Or, TokenKind::Eq) => Some(TokenKind::OrEq),
                (TokenKind::Caret, TokenKind::Eq) => Some(TokenKind::CaretEq),
                _ => None,
            }
        {
            out.push(Token::new(kind, raw[i].span.merge(raw[i + 1].span)));
            i += 2;
            continue;
        }

        let eof = Token::new(TokenKind::Eof, Span::DUMMY);
        out.push(core::mem::replace(&mut raw[i], eof));
        i += 1;
    }
    out
}

fn decode_literal(
    kind: RLit,
    body: &str,
    suffix: &str,
    span: Span,
) -> Result<TokenKind, RustError> {
    let invalid = |reason: String| TokenKind::InvalidLit {
        text: format!("{body}{suffix}"),
        reason,
    };
    let what = match kind {
        RLit::Int { .. } | RLit::Float { .. } => None,
        RLit::Char { .. } => Some("char"),
        RLit::Byte { .. } => Some("byte"),
        RLit::Str { .. } | RLit::RawStr { .. } => Some("string"),
        RLit::ByteStr { .. } | RLit::RawByteStr { .. } => Some("byte string"),
        RLit::CStr { .. } | RLit::RawCStr { .. } => Some("C string"),
    };
    if let Some(what) = what.filter(|_| !suffix.is_empty()) {
        // Without the suffix it still has to be a literal.
        decode_literal(kind, body, "", span)?;
        return Ok(invalid(format!("suffixes on {what} literals are invalid")));
    }
    match kind {
        RLit::Int { base, empty_int } => {
            if empty_int {
                return Err(RustError::new(Phase::Lex, span, "empty integer literal"));
            }
            // Float literals written without a decimal point (e.g. `1f32`, `0f64`).
            if matches!(suffix, "f32" | "f64") {
                let radix = match base {
                    Base::Binary => Some("binary"),
                    Base::Octal => Some("octal"),
                    Base::Hexadecimal => Some("hexadecimal"),
                    Base::Decimal => None,
                };
                if let Some(radix) = radix {
                    return Ok(invalid(format!("{radix} float literal is not supported")));
                }
                let cleaned = body.replace('_', "");
                let val: f64 = cleaned.parse().map_err(|_| {
                    RustError::new(Phase::Lex, span, format!("invalid float literal `{body}`"))
                })?;
                return Ok(TokenKind::FloatLit {
                    value: val,
                    suffix: FloatSuffix::parse(suffix),
                    raw: cleaned,
                });
            }
            let int_suffix = if suffix.is_empty() {
                None
            } else {
                match IntSuffix::named(suffix) {
                    Some(s) => Some(s),
                    None => return Ok(invalid(no_suffix(suffix, "number"))),
                }
            };
            let digits = match base {
                Base::Binary => body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")),
                Base::Octal => body.strip_prefix("0o").or_else(|| body.strip_prefix("0O")),
                Base::Hexadecimal => body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")),
                Base::Decimal => Some(body),
            }
            .unwrap_or(body);
            let cleaned = digits.replace('_', "");
            let value = u128::from_str_radix(&cleaned, base as u32).map_err(|_| {
                RustError::new(
                    Phase::Lex,
                    span,
                    format!("invalid integer literal `{body}`"),
                )
            })?;
            Ok(TokenKind::IntLit {
                value,
                suffix: int_suffix,
            })
        }
        RLit::Float {
            base,
            empty_exponent,
        } => {
            if base != Base::Decimal {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "non-decimal float literal is not allowed",
                ));
            }
            if empty_exponent {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "float literal has empty exponent",
                ));
            }
            let flt_suffix = if suffix.is_empty() {
                None
            } else {
                match FloatSuffix::parse(suffix) {
                    Some(s) => Some(s),
                    None => return Ok(invalid(no_suffix(suffix, "float"))),
                }
            };
            let cleaned = body.replace('_', "");
            let value: f64 = cleaned.parse().map_err(|_| {
                RustError::new(Phase::Lex, span, format!("invalid float literal `{body}`"))
            })?;
            Ok(TokenKind::FloatLit {
                value,
                suffix: flt_suffix,
                raw: cleaned,
            })
        }
        RLit::Char { terminated } => {
            if !terminated {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "unterminated character literal",
                ));
            }
            let inner = body
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "malformed character literal"))?;
            let c = unescape_char(inner, span)?;
            Ok(TokenKind::CharLit(c))
        }
        RLit::Byte { terminated } => {
            if !terminated {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "unterminated byte literal",
                ));
            }
            let inner = body
                .strip_prefix("b'")
                .and_then(|s| s.strip_suffix('\''))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "malformed byte literal"))?;
            let b = unescape_byte(inner, span)?;
            Ok(TokenKind::ByteLit(b))
        }
        RLit::Str { terminated } => {
            if !terminated {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "unterminated string literal",
                ));
            }
            let inner = body
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "malformed string literal"))?;
            Ok(TokenKind::StrLit(unescape_str(inner, span)?))
        }
        RLit::ByteStr { terminated } => {
            if !terminated {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "unterminated byte string literal",
                ));
            }
            let inner = body
                .strip_prefix("b\"")
                .and_then(|s| s.strip_suffix('"'))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "malformed byte string literal"))?;
            Ok(TokenKind::ByteStrLit(unescape_bytes(inner, span)?))
        }
        RLit::CStr { terminated } => {
            if !terminated {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "unterminated C string literal",
                ));
            }
            let inner = body
                .strip_prefix("c\"")
                .and_then(|s| s.strip_suffix('"'))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "malformed C string literal"))?;
            let bytes = unescape_cstr(inner, span)?;
            if bytes.contains(&0) {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "C string literal cannot contain interior NUL byte",
                ));
            }
            Ok(TokenKind::CStrLit(bytes))
        }
        RLit::RawStr { n_hashes } => {
            let n = n_hashes.ok_or_else(|| {
                RustError::new(Phase::Lex, span, "unterminated raw string literal")
            })? as usize;
            let content = strip_raw_delims(body, 1, n, span)?;
            Ok(TokenKind::RawStrLit(
                content.replace("\r\n", "\n"),
                n.min(255) as u8,
            ))
        }
        RLit::RawByteStr { n_hashes } => {
            let n = n_hashes.ok_or_else(|| {
                RustError::new(Phase::Lex, span, "unterminated raw byte string literal")
            })? as usize;
            let content = strip_raw_delims(body, 2, n, span)?;
            Ok(TokenKind::ByteStrLit(
                content.replace("\r\n", "\n").into_bytes(),
            ))
        }
        RLit::RawCStr { n_hashes } => {
            let n = n_hashes.ok_or_else(|| {
                RustError::new(Phase::Lex, span, "unterminated raw C string literal")
            })? as usize;
            let content = strip_raw_delims(body, 2, n, span)?;
            let normalized = content.replace("\r\n", "\n");
            if normalized.as_bytes().contains(&0) {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "C string literal cannot contain interior NUL byte",
                ));
            }
            Ok(TokenKind::CStrLit(normalized.into_bytes()))
        }
    }
}

/// Says that a literal of the class `what` cannot have the suffix.
fn no_suffix(suffix: &str, what: &str) -> String {
    let width = |letters: &[char]| {
        let width = suffix.strip_prefix(letters)?;
        let is_number = !width.is_empty() && width.bytes().all(|b| b.is_ascii_digit());
        is_number.then_some(width)
    };
    if let Some(width) = width(&['i', 'u']).filter(|_| what == "number") {
        return format!("invalid width `{width}` for integer literal");
    }
    match width(&['f']) {
        Some(width) => format!("invalid width `{width}` for float literal"),
        None => format!("invalid suffix `{suffix}` for {what} literal"),
    }
}

fn strip_raw_delims(
    body: &str,
    prefix_len: usize,
    hashes: usize,
    span: Span,
) -> Result<&str, RustError> {
    let start = prefix_len + hashes + 1; // prefix + `#*` + `"`
    let end_trim = 1 + hashes; // `"` + `#*`
    if body.len() < start + end_trim {
        return Err(RustError::new(
            Phase::Lex,
            span,
            "malformed raw string literal",
        ));
    }
    Ok(&body[start..body.len() - end_trim])
}

fn unescape_char(s: &str, span: Span) -> Result<char, RustError> {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return Err(RustError::new(Phase::Lex, span, "empty character literal"));
    };
    let c = if first == '\\' {
        parse_escape(&mut chars, span)?
    } else {
        first
    };
    if chars.next().is_some() {
        return Err(RustError::new(
            Phase::Lex,
            span,
            "character literal may only contain one codepoint",
        ));
    }
    Ok(c)
}

fn unescape_byte(s: &str, span: Span) -> Result<u8, RustError> {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return Err(RustError::new(Phase::Lex, span, "empty byte literal"));
    };
    let b = if first == '\\' {
        parse_byte_escape(&mut chars, span)?
    } else if first.is_ascii() {
        first as u8
    } else {
        return Err(RustError::new(
            Phase::Lex,
            span,
            "non-ASCII character in byte literal",
        ));
    };
    if chars.next().is_some() {
        return Err(RustError::new(
            Phase::Lex,
            span,
            "byte literal may only contain one byte",
        ));
    }
    Ok(b)
}

fn unescape_str(s: &str, span: Span) -> Result<String, RustError> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if matches!(chars.peek(), Some('\n' | '\r')) {
                // String continuation: skip newline and leading horizontal whitespace.
                while let Some(&nc) = chars.peek() {
                    if matches!(nc, ' ' | '\t' | '\n' | '\r') {
                        chars.next();
                    } else {
                        break;
                    }
                }
                continue;
            }
            out.push(parse_escape(&mut chars, span)?);
        } else if c == '\r' && chars.peek() == Some(&'\n') {
            continue;
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

fn unescape_bytes(s: &str, span: Span) -> Result<Vec<u8>, RustError> {
    let mut out = Vec::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if matches!(chars.peek(), Some('\n' | '\r')) {
                while let Some(&nc) = chars.peek() {
                    if matches!(nc, ' ' | '\t' | '\n' | '\r') {
                        chars.next();
                    } else {
                        break;
                    }
                }
                continue;
            }
            out.push(parse_byte_escape(&mut chars, span)?);
        } else if c == '\r' && chars.peek() == Some(&'\n') {
            continue;
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    Ok(out)
}

fn unescape_cstr(s: &str, span: Span) -> Result<Vec<u8>, RustError> {
    let mut out = Vec::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if matches!(chars.peek(), Some('\n' | '\r')) {
                while let Some(&nc) = chars.peek() {
                    if matches!(nc, ' ' | '\t' | '\n' | '\r') {
                        chars.next();
                    } else {
                        break;
                    }
                }
                continue;
            }
            if chars.peek() == Some(&'u') {
                let ch = parse_escape(&mut chars, span)?;
                let mut buf = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            } else {
                out.push(parse_byte_escape(&mut chars, span)?);
            }
        } else if c == '\r' && chars.peek() == Some(&'\n') {
            continue;
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    Ok(out)
}

fn parse_escape(chars: &mut impl Iterator<Item = char>, span: Span) -> Result<char, RustError> {
    let Some(esc) = chars.next() else {
        return Err(RustError::new(
            Phase::Lex,
            span,
            "incomplete escape sequence",
        ));
    };
    match esc {
        'n' => Ok('\n'),
        'r' => Ok('\r'),
        't' => Ok('\t'),
        '\\' => Ok('\\'),
        '\'' => Ok('\''),
        '"' => Ok('"'),
        '0' => Ok('\0'),
        'x' => {
            let h1 = chars
                .next()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "invalid \\x escape"))?;
            let h2 = chars
                .next()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "invalid \\x escape"))?;
            let val = (h1 << 4) | h2;
            if val > 0x7f {
                return Err(RustError::new(
                    Phase::Lex,
                    span,
                    "\\x escape out of ASCII range in char/string literal",
                ));
            }
            Ok(val as u8 as char)
        }
        'u' => {
            if chars.next() != Some('{') {
                return Err(RustError::new(Phase::Lex, span, "expected `{` after \\u"));
            }
            let mut val: u32 = 0;
            let mut digits = 0;
            let mut closed = false;
            for c in chars.by_ref() {
                if c == '}' {
                    closed = true;
                    break;
                }
                if c == '_' {
                    continue;
                }
                let d = c.to_digit(16).ok_or_else(|| {
                    RustError::new(Phase::Lex, span, "invalid hex digit in \\u{}")
                })?;
                val = (val << 4) | d;
                digits += 1;
                if digits > 6 {
                    return Err(RustError::new(Phase::Lex, span, "too many digits in \\u{}"));
                }
            }
            if !closed || digits == 0 {
                return Err(RustError::new(Phase::Lex, span, "malformed \\u{} escape"));
            }
            char::from_u32(val)
                .ok_or_else(|| RustError::new(Phase::Lex, span, "invalid unicode scalar in \\u{}"))
        }
        other => Err(RustError::new(
            Phase::Lex,
            span,
            format!("unknown escape sequence `\\{other}`"),
        )),
    }
}

fn parse_byte_escape(chars: &mut impl Iterator<Item = char>, span: Span) -> Result<u8, RustError> {
    let Some(esc) = chars.next() else {
        return Err(RustError::new(Phase::Lex, span, "incomplete byte escape"));
    };
    match esc {
        'n' => Ok(b'\n'),
        'r' => Ok(b'\r'),
        't' => Ok(b'\t'),
        '\\' => Ok(b'\\'),
        '\'' => Ok(b'\''),
        '"' => Ok(b'"'),
        '0' => Ok(0),
        'x' => {
            let h1 = chars
                .next()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "invalid \\x escape"))?;
            let h2 = chars
                .next()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| RustError::new(Phase::Lex, span, "invalid \\x escape"))?;
            Ok(((h1 << 4) | h2) as u8)
        }
        other => Err(RustError::new(
            Phase::Lex,
            span,
            format!("unknown byte escape `\\{other}`"),
        )),
    }
}
