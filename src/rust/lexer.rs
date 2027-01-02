//! Rust lexer wrapping `ra_ap_rustc_lexer` into rich `Token`s with spans,
//! unescaped literals, and combined multi-character punctuation.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

use ra_ap_rustc_lexer::{
    Base, DocStyle, FrontmatterAllowed, LiteralKind as RLit, TokenKind as RTok, is_id_continue,
    is_id_start,
};

mod strings;

use super::diag::{Phase, RustError};
use super::names;
use super::span::{Edition, Source, Span};
use super::text::Text;
use super::token::{FloatLit, FloatSuffix, IntSuffix, InvalidLit, Kw, Token, TokenKind};
use crate::hash::HashMap;
use strings::{Hashes, Quoted};

/// The tokens of a text, with `TokenKind::Eof` at the end.
pub fn lex(source: &Source) -> Result<Vec<Token>, Vec<RustError>> {
    lex_range(source, 0..source.text.len())
}

/// The same for the part of a text at `span`, which begins and ends between two tokens.
pub fn lex_part(source: &Source, span: Span) -> Result<Vec<Token>, Vec<RustError>> {
    let offset = |pos: u32| (pos - source.start) as usize;
    lex_range(source, offset(span.start())..offset(span.end()))
}

fn lex_range(source: &Source, range: Range<usize>) -> Result<Vec<Token>, Vec<RustError>> {
    let start = range.start as u32;
    let placed = |span: Span| {
        let (from, to) = (span.start() + start, span.end() + start);
        span.with(from, to).placed(source)
    };
    match lex_with(&source.text[range], source.edition, source.hides_names()) {
        Ok(mut tokens) => {
            tokens.iter_mut().for_each(|t| t.span = placed(t.span));
            Ok(tokens)
        }
        Err(mut errors) => {
            errors.iter_mut().for_each(|e| e.span = placed(e.span));
            Err(errors)
        }
    }
}

/// The tokens of a text outside of the position space; their spans are offsets in the normalized
/// text.
pub fn lex_text(source: &str, edition: Edition) -> Result<Vec<Token>, Vec<RustError>> {
    let normalized = normalized(source);
    lex_with(normalized.as_deref().unwrap_or(source), edition, false)
}

/// A text without its byte order mark and with LF for each CR LF, if that is another one
/// (Reference, `input.byte-order-mark` and `input.crlf`).
pub(super) fn normalized(text: &str) -> Option<String> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let has_crlf = body.as_bytes().contains(&b'\r') && body.contains("\r\n");
    (has_crlf || body.len() < text.len()).then(|| body.replace("\r\n", "\n"))
}

/// The kind of an identifier or a keyword without `r#`.
fn word(text: &str) -> TokenKind {
    match Kw::parse(text) {
        Some(kw) => TokenKind::Kw(kw),
        None => TokenKind::Ident(text.into()),
    }
}

/// The name in the normalization form C, in which names are compared (Reference,
/// `ident.normalization`).
pub(super) fn in_nfc(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    match name.is_ascii() {
        true => String::from(name),
        false => name.nfc().collect(),
    }
}

/// The part of `text` before what is no part of a name (Reference, `ident.syntax`), and the rest.
pub(super) fn split_name(text: &str) -> (&str, &str) {
    let mut end = 0;
    for c in text.chars() {
        let is_part = match end {
            0 => is_id_start(c),
            _ => is_id_continue(c),
        };
        if !is_part {
            break;
        }
        end += c.len_utf8();
    }
    text.split_at(end)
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

/// Whether a look at the literal `text` shows that `kind` alone gives this text.
fn is_plain(kind: &TokenKind, text: &str) -> bool {
    let quoted = |quote: char| {
        let inner = text.strip_prefix(quote).and_then(|t| t.strip_suffix(quote));
        let is_plain = |b: u8| matches!(b, b' '..=b'~') && b != b'\\' && b != quote as u8;
        inner.is_some_and(|inner| inner.bytes().all(is_plain))
    };
    match kind {
        TokenKind::StrLit(_) => quoted('"'),
        TokenKind::CharLit(_) => quoted('\''),
        TokenKind::IntLit { is_plain, .. } => *is_plain,
        _ => false,
    }
}

/// The names in a text. The tokens with the same name share it.
#[derive(Default)]
struct Names<'a>(HashMap<&'a str, Text>);

impl<'a> Names<'a> {
    /// `name` in the normalization form C.
    fn get(&mut self, name: &'a str) -> Text {
        match name.is_ascii() {
            true => self.0.entry(name).or_insert_with(|| name.into()).clone(),
            false => in_nfc(name).into(),
        }
    }
}

fn lex_with(
    source: &str,
    edition: Edition,
    hides_names: bool,
) -> Result<Vec<Token>, Vec<RustError>> {
    let mut errors = Vec::new();
    let mut raw_tokens = Joined(Vec::with_capacity(source.len() / 5 + 8));
    let mut names = Names::default();

    // Reference, `input.shebang`
    let mut pos = ra_ap_rustc_lexer::strip_shebang(source).unwrap_or(0);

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
                    Some(name) => TokenKind::Lifetime(names.get(name)),
                    None => TokenKind::Ident(names.get(&text[..len])),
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
                        errors.extend(find_cr(body, "doc-comment", span));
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
                        errors.extend(find_cr(body, "block doc-comment", span));
                        push_doc_attr(&mut raw_tokens, style, body, span);
                    }
                }
                RTok::Ident => {
                    let kind = match Kw::parse(text) {
                        Some(kw) => TokenKind::Kw(kw),
                        None => {
                            TokenKind::Ident(match names::hidden(text).filter(|_| hides_names) {
                                Some(hidden) => hidden.into(),
                                None => names.get(text),
                            })
                        }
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
                    let kind = TokenKind::Ident(names.get(name));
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
                        raw_tokens.push(Token::new(TokenKind::Lifetime(names.get(name)), span));
                    }
                }
                RTok::RawLifetime => {
                    let name = text.strip_prefix("'r#").unwrap_or(text);
                    let kind = TokenKind::Lifetime(names.get(name));
                    raw_tokens.push(Token {
                        is_raw: true,
                        ..Token::new(kind, span)
                    });
                }
                RTok::Literal { kind, suffix_start } => {
                    let suffix_idx = (suffix_start as usize).min(text.len());
                    let body = &text[..suffix_idx];
                    let suffix = &text[suffix_idx..];
                    if suffix == "_" {
                        let message = "underscore literal suffix is not allowed";
                        errors.push(RustError::new(Phase::Lex, span, message));
                        continue;
                    }

                    match decode_literal(kind, body, suffix, span) {
                        Ok(kind) => {
                            let mut token = Token::new(kind, span);
                            if !is_plain(&token.kind, text) {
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
                    raw_tokens.push(Token::new(TokenKind::Lifetime(names.get(name)), span));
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

    let mut out = raw_tokens.0;
    let eof_pos = source.len();
    out.push(Token::new(TokenKind::Eof, Span::new(eof_pos, eof_pos)));
    Ok(out)
}

/// The error for a carriage return in the documentation comment at `span`, whose text follows three
/// characters (Reference, `comments.doc.bare-crs`).
fn find_cr(body: &str, what: &str, span: Span) -> Option<RustError> {
    let at = 3 + body.find('\r')?;
    let message = format!("bare CR not allowed in {what}");
    Some(RustError::new(Phase::Lex, span.part(at, at + 1), message))
}

fn push_doc_attr(raw_tokens: &mut Joined, style: DocStyle, body: &str, span: Span) {
    raw_tokens.push(Token::new(TokenKind::Pound, span));
    if matches!(style, DocStyle::Inner) {
        raw_tokens.push(Token::new(TokenKind::Bang, span));
    }
    raw_tokens.push(Token::new(TokenKind::LBracket, span));
    raw_tokens.push(Token::new(TokenKind::Ident("doc".into()), span));
    raw_tokens.push(Token::new(TokenKind::Eq, span));
    let kind = TokenKind::RawStrLit(body.into(), min_raw_str_hashes(body));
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

/// The tokens of a text. Adjacent characters are joined to the longest operators that they make up.
struct Joined(Vec<Token>);

impl Joined {
    fn push(&mut self, token: Token) {
        if let Some(last) = self.0.last_mut()
            && last.span.end() == token.span.start()
        {
            if let Some(kind) = last.kind.glue(&token.kind) {
                *last = Token::new(kind, last.span.merge(token.span));
                return;
            }
            last.is_joint = true;
        }
        self.0.push(token);
    }
}

/// The token of the literal `body` with its suffix. A suffix that the literal cannot have is an error
/// only if the program uses the literal (Reference, `lex.token.literal.suffix.validity`).
fn decode_literal(
    kind: RLit,
    body: &str,
    suffix: &str,
    span: Span,
) -> Result<TokenKind, RustError> {
    let fail = |message: String| Err(RustError::new(Phase::Lex, span, message));
    let invalid = |reason: String| {
        let text = format!("{body}{suffix}");
        Ok(TokenKind::InvalidLit(Box::new(InvalidLit { text, reason })))
    };
    let float = |suffix: Option<FloatSuffix>| {
        let raw = body.replace('_', "");
        match raw.parse() {
            Ok(value) => Ok(TokenKind::FloatLit(Box::new(FloatLit {
                value,
                suffix,
                raw,
            }))),
            Err(_) => fail(format!("invalid float literal `{body}`")),
        }
    };
    let (quoted, raw) = match kind {
        RLit::Int {
            empty_int: true, ..
        } => return fail("no valid digits found for number".into()),
        RLit::Int { base, .. } => {
            let (digits, radix) = match base {
                Base::Binary => (&body[2..], "binary"),
                Base::Octal => (&body[2..], "octal"),
                Base::Hexadecimal => (&body[2..], "hexadecimal"),
                Base::Decimal => (body, "decimal"),
            };
            match FloatSuffix::parse(suffix) {
                None => {}
                float_suffix if base == Base::Decimal => return float(float_suffix),
                Some(_) => return invalid(format!("{radix} float literal is not supported")),
            }
            let int_suffix = IntSuffix::named(suffix);
            if int_suffix.is_none() && !suffix.is_empty() {
                return invalid(no_suffix(suffix, "number"));
            }
            return match u128::from_str_radix(&digits.replace('_', ""), base as u32) {
                Ok(value) => Ok(TokenKind::IntLit {
                    value: value.into(),
                    suffix: int_suffix,
                    is_plain: is_plain_number(body),
                }),
                Err(_) => fail(format!("invalid integer literal `{body}`")),
            };
        }
        RLit::Float {
            base,
            empty_exponent,
        } => {
            if base != Base::Decimal {
                return fail("non-decimal float literal is not allowed".into());
            }
            if empty_exponent {
                return fail("expected at least one digit in exponent".into());
            }
            let float_suffix = FloatSuffix::parse(suffix);
            if float_suffix.is_none() && !suffix.is_empty() {
                return invalid(no_suffix(suffix, "float"));
            }
            return float(float_suffix);
        }
        RLit::Char { terminated } => (Quoted::Char, terminated.then_some(Hashes::NotRaw)),
        RLit::Byte { terminated } => (Quoted::Byte, terminated.then_some(Hashes::NotRaw)),
        RLit::Str { terminated } => (Quoted::Str, terminated.then_some(Hashes::NotRaw)),
        RLit::ByteStr { terminated } => (Quoted::ByteStr, terminated.then_some(Hashes::NotRaw)),
        RLit::CStr { terminated } => (Quoted::CStr, terminated.then_some(Hashes::NotRaw)),
        RLit::RawStr { n_hashes } => (Quoted::Str, n_hashes.map(Hashes::Raw)),
        RLit::RawByteStr { n_hashes } => (Quoted::ByteStr, n_hashes.map(Hashes::Raw)),
        RLit::RawCStr { n_hashes } => (Quoted::CStr, n_hashes.map(Hashes::Raw)),
    };
    let Some(hashes) = raw else {
        return fail(format!("unterminated {} literal", quoted.name()));
    };
    let token = quoted.decode(body, hashes, span)?;
    match suffix.is_empty() {
        true => Ok(token),
        false => {
            let name = match quoted {
                Quoted::Char => "char",
                _ => quoted.name(),
            };
            invalid(format!("suffixes on {name} literals are invalid"))
        }
    }
}

/// Whether an integer literal has decimal digits alone, and none before the first that counts.
fn is_plain_number(body: &str) -> bool {
    let has_digits_alone = body.bytes().all(|b| b.is_ascii_digit());
    has_digits_alone && (body == "0" || !body.starts_with('0'))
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

#[cfg(test)]
mod tests {
    use super::lex_text;
    use crate::rust::diag::RustError;
    use crate::rust::span::Edition;
    use crate::rust::token::{Kw, TokenKind};

    #[test]
    fn what_can_come_before_the_first_token() {
        for before in ["", "\u{feff}", "#!/bin/sh\n", "\u{feff}#!/bin/sh\n"] {
            let text = alloc::format!("{before}fn");
            let tokens = lex_text(&text, Edition::E2024).unwrap();
            assert_eq!(tokens[0].kind, TokenKind::Kw(Kw::Fn));
            let before = before.trim_start_matches('\u{feff}');
            assert_eq!(tokens[0].span.start() as usize, before.len());
        }
        for text in ["fn\u{feff}", "\u{feff}\u{feff}fn"] {
            assert!(lex_text(text, Edition::E2024).is_err());
        }
    }

    #[test]
    fn carriage_returns() {
        let text = |text: &str| {
            let tokens = lex_text(text, Edition::E2024).map_err(|mut e| e.remove(0))?;
            Ok(match &tokens[0].kind {
                TokenKind::StrLit(text) | TokenKind::RawStrLit(text, _) => text.into(),
                kind => kind.to_source_string(),
            })
        };
        let ok = [
            ("\"a\r\nb\"", "a\nb"),
            ("\"a\\\r\n \t\n b\"", "ab"),
            ("r\"a\r\nb\"", "a\nb"),
            ("fn\r{}", "fn"),
            ("// a\rb\nfn", "fn"),
        ];
        for (written, wanted) in ok {
            assert_eq!(
                text(written).map_err(|e: RustError| e.message),
                Ok(wanted.into())
            );
        }
        let errors = [
            (
                "\"a\rb\"",
                2,
                "bare CR not allowed in string, use `\\r` instead",
            ),
            (
                "\"a\r\r\nb\"",
                2,
                "bare CR not allowed in string, use `\\r` instead",
            ),
            (
                "b\"a\rb\"",
                3,
                "bare CR not allowed in string, use `\\r` instead",
            ),
            ("r#\"a\rb\"#", 4, "bare CR not allowed in raw string"),
            ("\"a\\\rb\"", 3, "unknown character escape: `\\r`"),
            ("'\r'", 1, "character constant must be escaped: `\\r`"),
            ("/// a\rb", 5, "bare CR not allowed in doc-comment"),
            ("/** a\rb */", 5, "bare CR not allowed in block doc-comment"),
        ];
        for (written, place, message) in errors {
            let error = text(written).unwrap_err();
            assert_eq!(
                (error.span.start(), &*error.message),
                (place, message),
                "{written:?}"
            );
        }
    }
}
