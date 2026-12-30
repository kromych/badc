//! What the text of character and string literals stands for.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::iter::Peekable;
use core::str::CharIndices;

use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::TokenKind;

/// A literal between quotes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Quoted {
    Char,
    Byte,
    Str,
    ByteStr,
    CStr,
}

/// What is around the quotes of a literal.
#[derive(Clone, Copy)]
pub(super) enum Hashes {
    NotRaw,
    /// The number of `#` of a raw literal, which has no escapes.
    Raw(u8),
}

impl Quoted {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Char => "character",
            Self::Byte => "byte",
            Self::Str => "string",
            Self::ByteStr => "byte string",
            Self::CStr => "C string",
        }
    }

    /// The token of the literal `body` at `span`, which is complete and has no suffix.
    pub(super) fn decode(
        self,
        body: &str,
        hashes: Hashes,
        span: Span,
    ) -> Result<TokenKind, RustError> {
        let count = match hashes {
            Hashes::NotRaw => 0,
            Hashes::Raw(count) => count.into(),
        };
        let start = body.find(['"', '\'']).map_or(0, |quote| quote + 1);
        let end = body.len() - 1 - count;
        let text = Text {
            text: &body[start..end],
            span: span.part(start, end),
            kind: self,
            is_raw: matches!(hashes, Hashes::Raw(_)),
        };
        Ok(match (self, hashes) {
            (Self::Char, _) => TokenKind::CharLit(text.char()?),
            (Self::Byte, _) => TokenKind::ByteLit(text.char()? as u8),
            (Self::Str, Hashes::NotRaw) => TokenKind::StrLit(text.string()?.into()),
            (Self::Str, Hashes::Raw(count)) => TokenKind::RawStrLit(text.string()?.into(), count),
            (Self::ByteStr, _) => TokenKind::ByteStrLit(text.bytes()?.into()),
            (Self::CStr, _) => TokenKind::CStrLit(text.bytes()?.into()),
        })
    }

    /// Whether it consists of ASCII characters and bytes, not of any characters.
    fn is_bytes(self) -> bool {
        matches!(self, Self::Byte | Self::ByteStr)
    }
}

/// The text between the quotes of a literal.
#[derive(Clone, Copy)]
struct Text<'a> {
    text: &'a str,
    /// The place of the text.
    span: Span,
    kind: Quoted,
    is_raw: bool,
}

/// A part of a literal's value.
enum Unit {
    Char(char),
    Byte(u8),
}

type Chars<'a> = Peekable<CharIndices<'a>>;

impl Text<'_> {
    fn string(self) -> Result<String, RustError> {
        let mut out = String::with_capacity(self.text.len());
        self.each_unit(|unit| match unit {
            Unit::Char(c) => out.push(c),
            Unit::Byte(b) => out.push(char::from(b)),
        })?;
        Ok(out)
    }

    fn bytes(self) -> Result<Vec<u8>, RustError> {
        let mut out = Vec::with_capacity(self.text.len());
        self.each_unit(|unit| match unit {
            Unit::Char(c) => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            Unit::Byte(b) => out.push(b),
        })?;
        Ok(out)
    }

    /// The value of a character or byte literal.
    fn char(self) -> Result<char, RustError> {
        let name = self.kind.name();
        let mut chars = self.text.char_indices().peekable();
        let unit = match chars.next() {
            None => return self.fail(0, format!("empty {name} literal")),
            Some((at, '\\')) => self.escape(&mut chars, at)?,
            Some((at, c @ ('\n' | '\r' | '\t' | '\''))) => {
                let shown = c.escape_default();
                return self.fail(at, format!("{name} constant must be escaped: `{shown}`"));
            }
            Some((at, c)) if self.kind.is_bytes() && !c.is_ascii() => {
                return self.fail(at, "non-ASCII character in byte literal");
            }
            Some((_, c)) => Unit::Char(c),
        };
        if chars.next().is_some() {
            let (of, open) = match self.kind.is_bytes() {
                true => ("byte", 2),
                false => ("codepoint", 1),
            };
            let (start, end) = (self.span.start() - open, self.span.end() + 1);
            let message = format!("{name} literal may only contain one {of}");
            let error = RustError::new(Phase::Lex, self.span.with(start, end), message);
            return Err(error.with_note(Span::DUMMY, "a string has double quotes"));
        }
        Ok(match unit {
            Unit::Char(c) => c,
            Unit::Byte(b) => char::from(b),
        })
    }

    /// Reports an error in the text from `at` on.
    fn fail<T>(self, at: usize, message: impl Into<String>) -> Result<T, RustError> {
        let len = self.text[at..].chars().next().map_or(0, char::len_utf8);
        Err(RustError::new(
            Phase::Lex,
            self.span.part(at, at + len),
            message,
        ))
    }

    fn each_unit(self, mut put: impl FnMut(Unit)) -> Result<(), RustError> {
        let mut chars = self.text.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            match c {
                // Reference, `lex.token.literal.str.syntax`: `STRING_CONTINUE`
                '\\' if !self.is_raw && chars.next_if(|(_, c)| *c == '\n').is_some() => {
                    let is_space = |(_, c): &(usize, char)| matches!(c, '\t' | '\n' | '\r' | ' ');
                    while chars.next_if(is_space).is_some() {}
                }
                '\\' if !self.is_raw => put(self.escape(&mut chars, at)?),
                '\r' if self.is_raw => return self.fail(at, "bare CR not allowed in raw string"),
                '\r' => return self.fail(at, "bare CR not allowed in string, use `\\r` instead"),
                '\0' if self.kind == Quoted::CStr => return self.null(at),
                c if self.kind.is_bytes() && !c.is_ascii() => {
                    let raw = if self.is_raw { "raw " } else { "" };
                    let message = format!("non-ASCII character in {raw}byte string literal");
                    return self.fail(at, message);
                }
                c => put(Unit::Char(c)),
            }
        }
        Ok(())
    }

    fn null<T>(self, at: usize) -> Result<T, RustError> {
        self.fail(at, "null characters in C string literals are not supported")
    }

    /// What the escape stands for that begins with the backslash at `start`.
    fn escape(self, chars: &mut Chars<'_>, start: usize) -> Result<Unit, RustError> {
        let Some((at, c)) = chars.next() else {
            return self.fail(start, "incomplete escape sequence");
        };
        Ok(match c {
            'n' => Unit::Byte(b'\n'),
            'r' => Unit::Byte(b'\r'),
            't' => Unit::Byte(b'\t'),
            '\\' | '\'' | '"' => Unit::Char(c),
            '0' if self.kind == Quoted::CStr => return self.null(start),
            '0' => Unit::Byte(0),
            'x' => {
                let value = self.hex_digit(chars, start)? << 4 | self.hex_digit(chars, start)?;
                match value as u8 {
                    0 if self.kind == Quoted::CStr => return self.null(start),
                    0x80.. if matches!(self.kind, Quoted::Char | Quoted::Str) => {
                        return self.fail(start, "out of range hex escape");
                    }
                    byte => Unit::Byte(byte),
                }
            }
            'u' if self.kind.is_bytes() => {
                return self.fail(start, "unicode escape in byte string");
            }
            'u' => match self.unicode_escape(chars, start)? {
                '\0' if self.kind == Quoted::CStr => return self.null(start),
                c => Unit::Char(c),
            },
            _ => {
                let kind = if self.kind.is_bytes() {
                    "byte"
                } else {
                    "character"
                };
                let shown = c.escape_default();
                return self.fail(at, format!("unknown {kind} escape: `{shown}`"));
            }
        })
    }

    fn hex_digit(self, chars: &mut Chars<'_>, start: usize) -> Result<u32, RustError> {
        let Some((at, c)) = chars.next() else {
            return self.fail(start, "numeric character escape is too short");
        };
        match c.to_digit(16) {
            Some(digit) => Ok(digit),
            None => {
                let message = format!("invalid character in numeric character escape: `{c}`");
                self.fail(at, message)
            }
        }
    }

    /// The character of `{1f600}` after `\u`.
    fn unicode_escape(self, chars: &mut Chars<'_>, start: usize) -> Result<char, RustError> {
        if chars.next_if(|(_, c)| *c == '{').is_none() {
            return self.fail(start, "incorrect unicode escape sequence");
        }
        let (mut value, mut count) = (0u32, 0);
        loop {
            match chars.next() {
                None => return self.fail(start, "unterminated unicode escape"),
                Some((_, '}')) if count == 0 => return self.fail(start, "empty unicode escape"),
                Some((_, '}')) if count > 6 => return self.fail(start, "overlong unicode escape"),
                Some((_, '}')) => break,
                Some((at, '_')) if count == 0 => {
                    return self.fail(at, "invalid start of unicode escape: `_`");
                }
                Some((_, '_')) => {}
                Some((at, c)) => {
                    let Some(digit) = c.to_digit(16) else {
                        let message = format!("invalid character in unicode escape: `{c}`");
                        return self.fail(at, message);
                    };
                    value = value << 4 | digit;
                    count += 1;
                }
            }
        }
        match char::from_u32(value) {
            Some(c) => Ok(c),
            None => self.fail(start, "invalid unicode character escape"),
        }
    }
}
