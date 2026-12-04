//! Lexer for C3 source files.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::diag::{C3Error, Phase};
use super::span::Span;
use super::token::{FloatSuffix, IntSuffix, Token, TokenKind};

/// Lex `source` into a flat token stream ending with `TokenKind::Eof`.
pub fn lex(source: &str) -> Result<Vec<Token>, Vec<C3Error>> {
    let mut lx = Lexer::new(source);
    let mut out = Vec::new();
    loop {
        lx.skip_ws_and_comments();
        let start = lx.pos as u32;
        if lx.eof() {
            out.push(Token {
                kind: TokenKind::Eof,
                span: Span::new(start, start),
            });
            break;
        }
        if let Some(tok) = lx.next_token() {
            out.push(tok);
        }
    }
    if lx.errors.is_empty() {
        Ok(out)
    } else {
        Err(lx.errors)
    }
}

struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    errors: Vec<C3Error>,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        let bytes = src.as_bytes();
        let mut pos = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };
        if bytes[pos..].starts_with(b"#!") {
            while pos < bytes.len() && bytes[pos] != b'\n' {
                pos += 1;
            }
        }
        Self {
            src,
            bytes,
            pos,
            errors: Vec::new(),
        }
    }

    fn eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> u8 {
        self.bytes.get(self.pos).copied().unwrap_or(0)
    }

    fn peek_at(&self, delta: usize) -> u8 {
        self.bytes.get(self.pos + delta).copied().unwrap_or(0)
    }

    fn bump(&mut self) -> u8 {
        let b = self.peek();
        if self.pos < self.bytes.len() {
            self.pos += 1;
        }
        b
    }

    fn err(&mut self, start: u32, msg: impl Into<String>) {
        let end = (self.pos as u32).max(start + 1);
        self.errors
            .push(C3Error::new(Phase::Lex, Span::new(start, end), msg));
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            while !self.eof() && self.peek().is_ascii_whitespace() {
                self.pos += 1;
            }
            if self.peek() == b'/' && self.peek_at(1) == b'/' {
                self.pos += 2;
                while !self.eof() && self.peek() != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            // C3 block comments nest; like canonical `c3c`, EOF ends an open block comment.
            if self.peek() == b'/' && self.peek_at(1) == b'*' {
                self.pos += 2;
                let mut depth = 1usize;
                while !self.eof() && depth > 0 {
                    if self.peek() == b'/' && self.peek_at(1) == b'*' {
                        depth += 1;
                        self.pos += 2;
                    } else if self.peek() == b'*' && self.peek_at(1) == b'/' {
                        depth -= 1;
                        self.pos += 2;
                    } else {
                        self.pos += 1;
                    }
                }
                continue;
            }
            // C3 doc comments `<* ... *>`: emit `DocComment` only when contracts appear,
            // otherwise skip like a regular comment so non-contract docs never affect grammar.
            if self.peek() == b'<' && self.peek_at(1) == b'*' {
                let start = self.pos;
                let mut scan = self.pos + 2;
                let bytes = self.src.as_bytes();
                while scan < bytes.len()
                    && !(bytes[scan] == b'*' && bytes.get(scan + 1) == Some(&b'>'))
                {
                    scan += 1;
                }
                if scan < bytes.len() {
                    let body = &self.src[start + 2..scan];
                    if doc_comment_has_directive(body) {
                        break;
                    }
                    self.pos = scan + 2;
                    continue;
                }
                self.err(start as u32, "unterminated doc comment");
                self.pos = bytes.len();
                continue;
            }
            break;
        }
    }

    fn next_token(&mut self) -> Option<Token> {
        let start = self.pos as u32;
        let b = self.peek();

        if b == b'<' && self.peek_at(1) == b'*' {
            self.pos += 2;
            let body_start = self.pos;
            while !self.eof() && !(self.peek() == b'*' && self.peek_at(1) == b'>') {
                self.pos += 1;
            }
            let body = String::from(&self.src[body_start..self.pos]);
            if !self.eof() {
                self.pos += 2;
            }
            return Some(Token {
                kind: TokenKind::DocComment(body),
                span: Span::new(start, self.pos as u32),
            });
        }

        if b.is_ascii_digit() {
            return Some(self.lex_number());
        }
        if b == b'"' {
            return Some(self.lex_string());
        }
        if b == b'`' {
            return Some(self.lex_raw_string());
        }
        if b == b'\'' {
            return Some(self.lex_char());
        }
        // Hex / base64 byte literals: x"...", b64"..."
        if b == b'x'
            && (self.peek_at(1) == b'"' || self.peek_at(1) == b'\'' || self.peek_at(1) == b'`')
        {
            return Some(self.lex_hex_bytes());
        }
        if self.bytes[self.pos..].starts_with(b"b64\"")
            || self.bytes[self.pos..].starts_with(b"b64'")
            || self.bytes[self.pos..].starts_with(b"b64`")
        {
            return Some(self.lex_b64_bytes());
        }
        if b == b'$' {
            return Some(self.lex_dollar());
        }
        if b == b'@' && is_ident_start(self.peek_at(1)) {
            return Some(self.lex_prefixed_ident(b'@'));
        }
        if b == b'#' && is_ident_start(self.peek_at(1)) {
            return Some(self.lex_prefixed_ident(b'#'));
        }
        if is_ident_start(b) {
            return Some(self.lex_ident_or_keyword());
        }
        self.lex_punct(start)
    }

    fn lex_ident_slice(&mut self) -> &'a str {
        let start = self.pos;
        while !self.eof() && is_ident_continue(self.peek()) {
            self.pos += 1;
        }
        &self.src[start..self.pos]
    }

    fn lex_ident_or_keyword(&mut self) -> Token {
        let start = self.pos as u32;
        let text = self.lex_ident_slice();
        if text.len() > 127 {
            self.err(
                start,
                format!(
                    "An identifier cannot be longer than 127 characters, but this one was {} characters",
                    text.len()
                ),
            );
        }
        let kind = keyword_of(text).unwrap_or_else(|| classify_plain_ident(text));
        Token {
            kind,
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_dollar(&mut self) -> Token {
        let start = self.pos as u32;
        self.pos += 1;
        if self.peek() == b'$' {
            self.pos += 1;
            let name = self.lex_ident_slice();
            return Token {
                kind: TokenKind::BuiltinIdent(String::from(name)),
                span: Span::new(start, self.pos as u32),
            };
        }
        if is_ident_start(self.peek()) {
            let name = self.lex_ident_slice();
            if name.len() > 127 {
                self.err(
                    start,
                    format!(
                        "An identifier cannot be longer than 127 characters, but this one was {} characters",
                        name.len()
                    ),
                );
            }
            let kind = ct_keyword_of(name).unwrap_or_else(|| match ident_case(name) {
                IdentCase::Const => TokenKind::CtConstIdent(String::from(name)),
                IdentCase::Type => TokenKind::CtTypeIdent(String::from(name)),
                IdentCase::Lower => TokenKind::CtIdent(String::from(name)),
            });
            return Token {
                kind,
                span: Span::new(start, self.pos as u32),
            };
        }
        Token {
            kind: TokenKind::Dollar,
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_prefixed_ident(&mut self, prefix: u8) -> Token {
        let start = self.pos as u32;
        self.pos += 1;
        let name = self.lex_ident_slice();
        if name.len() > 127 {
            self.err(
                start,
                format!(
                    "An identifier cannot be longer than 127 characters, but this one was {} characters",
                    name.len()
                ),
            );
        }
        let kind = if prefix == b'#' {
            TokenKind::HashIdent(String::from(name))
        } else {
            match ident_case(name) {
                IdentCase::Const => TokenKind::AtConstIdent(String::from(name)),
                IdentCase::Type => TokenKind::AtTypeIdent(String::from(name)),
                IdentCase::Lower => TokenKind::AtIdent(String::from(name)),
            }
        };
        Token {
            kind,
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_number(&mut self) -> Token {
        let start = self.pos as u32;
        if self.peek() == b'0' {
            match self.peek_at(1) {
                b'x' | b'X' => {
                    self.pos += 2;
                    return self.lex_hex_number(start);
                }
                b'b' | b'B' => {
                    self.pos += 2;
                    return self.lex_radix_int(start, 2);
                }
                b'o' | b'O' => {
                    self.pos += 2;
                    return self.lex_radix_int(start, 8);
                }
                _ => {}
            }
        }
        let digit_start = self.pos;
        while !self.eof() && (self.peek().is_ascii_digit() || self.peek() == b'_') {
            self.pos += 1;
        }
        let mut is_float = false;
        let next1 = self.peek_at(1);
        let next2 = self.peek_at(2);
        let dot_starts_float = self.peek() == b'.'
            && next1 != b'.'
            && (next1.is_ascii_digit()
                || !is_ident_start(next1)
                || (matches!(next1, b'e' | b'E')
                    && (next2.is_ascii_digit() || matches!(next2, b'+' | b'-')))
                || (matches!(next1, b'f' | b'F' | b'd' | b'D') && !is_ident_continue(next2)));
        if dot_starts_float {
            is_float = true;
            self.pos += 1;
            while !self.eof() && (self.peek().is_ascii_digit() || self.peek() == b'_') {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), b'e' | b'E') {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), b'+' | b'-') {
                self.pos += 1;
            }
            while !self.eof() && (self.peek().is_ascii_digit() || self.peek() == b'_') {
                self.pos += 1;
            }
        }
        let num_end = self.pos;
        if self.src[digit_start..num_end].contains("__") {
            self.err(start, "consecutive underscores are not allowed in numbers");
        }
        let suf_start = self.pos;
        while !self.eof() && is_ident_continue(self.peek()) {
            self.pos += 1;
        }
        let suf = &self.src[suf_start..self.pos];
        if is_float || matches!(suf, "f" | "F" | "f32" | "f64" | "d" | "D") {
            let clean: String = self.src[digit_start..num_end]
                .chars()
                .filter(|&c| c != '_')
                .collect();
            let val = clean.parse::<f64>().unwrap_or_else(|_| {
                self.err(start, format!("invalid floating-point literal `{clean}`"));
                0.0
            });
            let fsuf = match suf {
                "" => FloatSuffix::None,
                "f" | "F" | "f32" => FloatSuffix::F32,
                "f64" | "d" | "D" => FloatSuffix::F64,
                _ => {
                    self.err(start, format!("unknown float suffix `{suf}`"));
                    FloatSuffix::None
                }
            };
            if !val.is_finite() || (fsuf == FloatSuffix::F32 && !(val as f32).is_finite()) {
                self.err(start, "The float value is out of range.");
            }
            return Token {
                kind: TokenKind::FloatLit(val, fsuf),
                span: Span::new(start, self.pos as u32),
            };
        }
        let val = parse_radix_u128(&self.src[digit_start..num_end], 10).unwrap_or_else(|| {
            self.err(start, "integer literal overflows 128 bits");
            0
        });
        let isuf = self.parse_int_suffix(start, suf);
        Token {
            kind: TokenKind::IntLit(val, isuf),
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_hex_number(&mut self, start: u32) -> Token {
        let dig_start = self.pos;
        while !self.eof() && (self.peek().is_ascii_hexdigit() || self.peek() == b'_') {
            self.pos += 1;
        }
        if (self.peek() == b'.'
            && self.peek_at(1) != b'.'
            && (self.peek_at(1).is_ascii_hexdigit()
                || matches!(self.peek_at(1), b'p' | b'P')
                || !is_ident_start(self.peek_at(1))))
            || matches!(self.peek(), b'p' | b'P')
        {
            if self.peek() == b'.' {
                self.pos += 1;
                while !self.eof() && (self.peek().is_ascii_hexdigit() || self.peek() == b'_') {
                    self.pos += 1;
                }
            }
            let frac_end = self.pos;
            if self.src[dig_start..frac_end].contains("__") {
                self.err(start, "consecutive underscores are not allowed in numbers");
            }
            if !self.src[dig_start..frac_end]
                .bytes()
                .any(|b| b.is_ascii_hexdigit())
            {
                self.err(
                    start,
                    "hexadecimal float literal requires at least one digit",
                );
            }
            let mut exp: i32 = 0;
            if matches!(self.peek(), b'p' | b'P') {
                self.pos += 1;
                let sign: i32 = if self.peek() == b'-' {
                    self.pos += 1;
                    -1
                } else {
                    if self.peek() == b'+' {
                        self.pos += 1;
                    }
                    1
                };
                let es = self.pos;
                while !self.eof() && (self.peek().is_ascii_digit() || self.peek() == b'_') {
                    self.pos += 1;
                }
                if self.src[es..self.pos].contains("__") {
                    self.err(start, "consecutive underscores are not allowed in numbers");
                }
                let exp_clean: String = self.src[es..self.pos]
                    .chars()
                    .filter(|&c| c != '_')
                    .collect();
                if exp_clean.is_empty() {
                    self.err(
                        start,
                        "Hex floating point exponent requires at least one digit",
                    );
                }
                exp = match exp_clean.parse::<i32>() {
                    Ok(v) => sign.saturating_mul(v),
                    Err(_) if !exp_clean.is_empty() => {
                        if sign < 0 {
                            i32::MIN
                        } else {
                            i32::MAX
                        }
                    }
                    Err(_) => 0,
                };
            } else {
                self.err(start, "Hex floating points must end with 'p' or 'P'");
            }
            let ss = self.pos;
            while !self.eof() && is_ident_continue(self.peek()) {
                self.pos += 1;
            }
            let fsuf = match &self.src[ss..self.pos] {
                "" => FloatSuffix::None,
                "f" | "F" | "f32" => FloatSuffix::F32,
                "f64" | "d" | "D" => FloatSuffix::F64,
                other => {
                    self.err(start, format!("unknown hex float suffix `{other}`"));
                    FloatSuffix::None
                }
            };
            let val = parse_hex_float(&self.src[dig_start..frac_end], exp);
            if !val.is_finite() || (fsuf == FloatSuffix::F32 && !(val as f32).is_finite()) {
                self.err(start, "The float value is out of range.");
            }
            return Token {
                kind: TokenKind::FloatLit(val, fsuf),
                span: Span::new(start, self.pos as u32),
            };
        }
        let num_end = self.pos;
        if self.src[dig_start..num_end].contains("__") {
            self.err(start, "consecutive underscores are not allowed in numbers");
        }
        let ss = self.pos;
        while !self.eof() && is_ident_continue(self.peek()) {
            self.pos += 1;
        }
        let val = parse_radix_u128(&self.src[dig_start..num_end], 16).unwrap_or_else(|| {
            self.err(start, "hexadecimal literal overflows 128 bits");
            0
        });
        let mut suf = self.parse_int_suffix(start, &self.src[ss..self.pos]);
        if suf == IntSuffix::None {
            suf = IntSuffix::NonDecimal;
        }
        Token {
            kind: TokenKind::IntLit(val, suf),
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_radix_int(&mut self, start: u32, radix: u32) -> Token {
        let dig_start = self.pos;
        while !self.eof() {
            let b = self.peek();
            let ok = b == b'_'
                || (radix == 2 && matches!(b, b'0' | b'1'))
                || (radix == 8 && matches!(b, b'0'..=b'7'));
            if !ok {
                break;
            }
            self.pos += 1;
        }
        let num_end = self.pos;
        if self.src[dig_start..num_end].contains("__") {
            self.err(start, "consecutive underscores are not allowed in numbers");
        }
        let ss = self.pos;
        while !self.eof() && is_ident_continue(self.peek()) {
            self.pos += 1;
        }
        let val = parse_radix_u128(&self.src[dig_start..num_end], radix).unwrap_or_else(|| {
            self.err(start, "integer literal overflows 128 bits");
            0
        });
        let mut suf = self.parse_int_suffix(start, &self.src[ss..self.pos]);
        if suf == IntSuffix::None {
            suf = IntSuffix::NonDecimal;
        }
        Token {
            kind: TokenKind::IntLit(val, suf),
            span: Span::new(start, self.pos as u32),
        }
    }

    fn parse_int_suffix(&mut self, start: u32, suf: &str) -> IntSuffix {
        match suf {
            "" => IntSuffix::None,
            "i8" => IntSuffix::I8,
            "u8" => IntSuffix::U8,
            "i16" => IntSuffix::I16,
            "u16" => IntSuffix::U16,
            "i32" => IntSuffix::I32,
            "u32" => IntSuffix::U32,
            "i64" => IntSuffix::I64,
            "u64" => IntSuffix::U64,
            "i128" => IntSuffix::I128,
            "u128" => IntSuffix::U128,
            "u" | "U" => IntSuffix::Unsigned,
            "l" | "L" => IntSuffix::SignedLong,
            "ll" | "LL" => IntSuffix::I128,
            "ul" | "UL" | "lu" | "LU" => IntSuffix::UnsignedLong,
            "ull" | "ULL" | "llu" | "LLU" => IntSuffix::U128,
            _ => {
                self.err(start, format!("unknown integer suffix `{suf}`"));
                IntSuffix::None
            }
        }
    }

    fn lex_escape(&mut self, start: u32, out: &mut Vec<u8>) {
        if self.eof() {
            self.err(start, "unterminated escape sequence");
            return;
        }
        match self.bump() {
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'0' => out.push(0),
            b'\\' => out.push(b'\\'),
            b'\'' => out.push(b'\''),
            b'"' => out.push(b'"'),
            b'a' => out.push(0x07),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0C),
            b'v' => out.push(0x0B),
            b'e' => out.push(0x1B),
            b'x' => {
                let v = self.lex_hex_digits(2, start);
                out.push(v as u8);
            }
            b'u' => {
                let v = self.lex_hex_digits(4, start);
                push_utf8(out, v);
            }
            b'U' => {
                let v = self.lex_hex_digits(8, start);
                push_utf8(out, v);
            }
            other => {
                self.err(start, format!("invalid escape `\\{}`", other as char));
                out.push(other);
            }
        }
    }

    fn lex_hex_digits(&mut self, count: usize, start: u32) -> u32 {
        let mut val = 0u32;
        for _ in 0..count {
            let b = self.peek();
            let Some(d) = hex_digit(b) else {
                self.err(start, "expected hexadecimal digit in escape");
                return val;
            };
            self.pos += 1;
            val = (val << 4) | d;
        }
        val
    }

    fn lex_string(&mut self) -> Token {
        let start = self.pos as u32;
        self.pos += 1;
        let mut out = Vec::new();
        while !self.eof() && self.peek() != b'"' {
            if self.peek() == b'\\' {
                self.pos += 1;
                self.lex_escape(start, &mut out);
            } else {
                out.push(self.bump());
            }
        }
        if self.eof() {
            self.err(start, "unterminated string literal");
        } else {
            self.pos += 1;
        }
        Token {
            kind: TokenKind::StringLit(out),
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_raw_string(&mut self) -> Token {
        let start = self.pos as u32;
        self.pos += 1;
        let mut out = Vec::new();
        while !self.eof() {
            if self.peek() == b'`' {
                if self.peek_at(1) == b'`' {
                    out.push(b'`');
                    self.pos += 2;
                } else {
                    self.pos += 1;
                    return Token {
                        kind: TokenKind::StringLit(out),
                        span: Span::new(start, self.pos as u32),
                    };
                }
            } else {
                out.push(self.bump());
            }
        }
        self.err(start, "unterminated raw string literal");
        Token {
            kind: TokenKind::StringLit(out),
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_char(&mut self) -> Token {
        let start = self.pos as u32;
        self.pos += 1;
        let mut bytes = Vec::new();
        let mut unicode_cp: Option<(u32, u8)> = None;
        let mut raw_byte_count = 0usize;
        let mut had_unicode = false;
        while !self.eof() && self.peek() != b'\'' {
            if self.peek() == b'\\' {
                self.pos += 1;
                if !self.eof() && matches!(self.peek(), b'u' | b'U') {
                    had_unicode = true;
                    let esc = self.bump();
                    let digits = if esc == b'U' { 8 } else { 4 };
                    let cp = self.lex_hex_digits(digits, start);
                    if raw_byte_count == 0 && unicode_cp.is_none() {
                        let w = if esc == b'U' || cp > 0xffff {
                            4
                        } else if cp > 0xff {
                            2
                        } else {
                            1
                        };
                        unicode_cp = Some((cp, w));
                    } else {
                        push_utf8(&mut bytes, cp);
                    }
                    raw_byte_count += 1;
                } else {
                    self.lex_escape(start, &mut bytes);
                    raw_byte_count += 1;
                }
            } else if self.peek() >= 0x80 && raw_byte_count == 0 && unicode_cp.is_none() {
                if let Some(ch) = self.src[self.pos..].chars().next() {
                    had_unicode = true;
                    let cp = ch as u32;
                    let w = if cp > 0xffff {
                        4
                    } else if cp > 0xff {
                        2
                    } else {
                        1
                    };
                    self.pos += ch.len_utf8();
                    unicode_cp = Some((cp, w));
                    raw_byte_count += 1;
                } else {
                    bytes.push(self.bump());
                    raw_byte_count += 1;
                }
            } else {
                if self.peek() >= 0x80 {
                    had_unicode = true;
                }
                bytes.push(self.bump());
                raw_byte_count += 1;
            }
        }
        if self.eof() {
            self.err(start, "unterminated character literal");
        } else {
            self.pos += 1;
        }
        if raw_byte_count == 0 && unicode_cp.is_none() {
            self.err(start, "character literal cannot be empty");
        } else if bytes.len() > 8 {
            self.err(start, "character literal exceeds 8 bytes");
        }
        if had_unicode && raw_byte_count > 1 {
            self.err(
                start,
                "unicode character literal can only contain one character",
            );
        }
        if let Some((cp, w)) = unicode_cp
            && raw_byte_count == 1
        {
            return Token {
                kind: TokenKind::CharLit(u64::from(cp), w),
                span: Span::new(start, self.pos as u32),
            };
        }
        let mut val = 0u64;
        for &b in bytes.iter().take(8) {
            val = (val << 8) | u64::from(b);
        }
        let width = bytes.len().clamp(1, 8) as u8;
        Token {
            kind: TokenKind::CharLit(val, width),
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_hex_bytes(&mut self) -> Token {
        let start = self.pos as u32;
        self.pos += 1; // skip 'x'
        let delim = self.bump();
        let mut out = Vec::new();
        let mut hi: Option<u8> = None;
        while !self.eof() && self.peek() != delim {
            let b = self.bump();
            if b.is_ascii_whitespace() {
                continue;
            }
            let Some(d) = hex_digit(b) else {
                self.err(start, "invalid hex digit in hex byte literal");
                continue;
            };
            if let Some(h) = hi.take() {
                out.push((h << 4) | (d as u8));
            } else {
                hi = Some(d as u8);
            }
        }
        if hi.is_some() {
            self.err(start, "odd number of hex digits in byte literal");
        }
        if self.eof() {
            self.err(start, "unterminated hex byte literal");
        } else {
            self.pos += 1;
            if out.is_empty() && hi.is_none() {
                self.err(start, "byte literal must be at least 1 byte");
            }
        }
        Token {
            kind: TokenKind::BytesLit(out),
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_b64_bytes(&mut self) -> Token {
        let start = self.pos as u32;
        self.pos += 3; // skip 'b64'
        let delim = self.bump();
        let mut raw = Vec::new();
        while !self.eof() && self.peek() != delim {
            let b = self.bump();
            if !b.is_ascii_whitespace() {
                raw.push(b);
            }
        }
        if self.eof() {
            self.err(start, "unterminated base64 byte literal");
        } else {
            self.pos += 1;
        }
        let out = match decode_base64(&raw) {
            Some(v) => {
                if v.is_empty() {
                    self.err(start, "byte literal must be at least 1 byte");
                }
                v
            }
            None => {
                self.err(start, "invalid base64 byte literal");
                Vec::new()
            }
        };
        Token {
            kind: TokenKind::BytesLit(out),
            span: Span::new(start, self.pos as u32),
        }
    }

    fn lex_punct(&mut self, start: u32) -> Option<Token> {
        let b0 = self.peek();
        let b1 = self.peek_at(1);
        let b2 = self.peek_at(2);
        let b3 = self.peek_at(3);

        // 4-char token
        if b0 == b'+' && b1 == b'+' && b2 == b'+' && b3 == b'=' {
            self.pos += 4;
            return Some(Token {
                kind: TokenKind::CtConcatEq,
                span: Span::new(start, self.pos as u32),
            });
        }

        // 3-char tokens
        let three = match (b0, b1, b2) {
            (b'.', b'.', b'.') => Some(TokenKind::Ellipsis),
            (b'<', b'<', b'=') => Some(TokenKind::ShlEq),
            (b'>', b'>', b'=') => Some(TokenKind::ShrEq),
            (b'+', b'+', b'+') => Some(TokenKind::CtConcat),
            (b'&', b'&', b'&') => Some(TokenKind::CtAnd),
            (b'|', b'|', b'|') => Some(TokenKind::CtOr),
            (b'?', b'?', b'?') => Some(TokenKind::CtTernary),
            _ => None,
        };
        if let Some(kind) = three {
            self.pos += 3;
            return Some(Token {
                kind,
                span: Span::new(start, self.pos as u32),
            });
        }

        // 2-char tokens
        let two = match (b0, b1) {
            (b':', b':') => Some(TokenKind::Scope),
            (b'.', b'.') => Some(TokenKind::DotDot),
            (b'-', b'>') => Some(TokenKind::Arrow),
            (b'=', b'>') => Some(TokenKind::Implies),
            (b'?', b'?') => Some(TokenKind::QuestQuest),
            (b'?', b':') => Some(TokenKind::Elvis),
            (b'!', b'!') => Some(TokenKind::BangBang),
            (b'[', b'<') => Some(TokenKind::LVec),
            (b'>', b']') => Some(TokenKind::RVec),
            (b'+', b'+') => Some(TokenKind::PlusPlus),
            (b'+', b'=') => Some(TokenKind::PlusEq),
            (b'-', b'-') => Some(TokenKind::MinusMinus),
            (b'-', b'=') => Some(TokenKind::MinusEq),
            (b'*', b'=') => Some(TokenKind::StarEq),
            (b'/', b'=') => Some(TokenKind::SlashEq),
            (b'%', b'=') => Some(TokenKind::PercentEq),
            (b'&', b'&') => Some(TokenKind::AmpAmp),
            (b'&', b'=') => Some(TokenKind::AmpEq),
            (b'|', b'|') => Some(TokenKind::PipePipe),
            (b'|', b'=') => Some(TokenKind::PipeEq),
            (b'^', b'=') => Some(TokenKind::CaretEq),
            (b'<', b'<') => Some(TokenKind::Shl),
            (b'<', b'=') => Some(TokenKind::LtEq),
            (b'>', b'>') => Some(TokenKind::Shr),
            (b'>', b'=') => Some(TokenKind::GtEq),
            (b'=', b'=') => Some(TokenKind::EqEq),
            (b'!', b'=') => Some(TokenKind::BangEq),
            _ => None,
        };
        if let Some(kind) = two {
            self.pos += 2;
            return Some(Token {
                kind,
                span: Span::new(start, self.pos as u32),
            });
        }

        self.pos += 1;
        let one = match b0 {
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b'[' => TokenKind::LBracket,
            b']' => TokenKind::RBracket,
            b',' => TokenKind::Comma,
            b';' => TokenKind::Semi,
            b':' => TokenKind::Colon,
            b'.' => TokenKind::Dot,
            b'?' => TokenKind::Question,
            b'!' => TokenKind::Bang,
            b'~' => TokenKind::Tilde,
            b'@' => TokenKind::At,
            b'#' => TokenKind::Hash,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            b'/' => TokenKind::Slash,
            b'%' => TokenKind::Percent,
            b'&' => TokenKind::Amp,
            b'|' => TokenKind::Pipe,
            b'^' => TokenKind::Caret,
            b'=' => TokenKind::Eq,
            b'<' => TokenKind::Lt,
            b'>' => TokenKind::Gt,
            other => {
                // Skip remaining UTF-8 continuation bytes so `self.pos` always stays on a char boundary.
                while self.pos < self.bytes.len() && (self.bytes[self.pos] & 0xC0) == 0x80 {
                    self.pos += 1;
                }
                self.err(start, format!("unexpected character `{}`", other as char));
                return None;
            }
        };
        Some(Token {
            kind: one,
            span: Span::new(start, self.pos as u32),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IdentCase {
    Lower,
    Type,
    Const,
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn ident_case(s: &str) -> IdentCase {
    let trimmed = s.trim_start_matches('_');
    let Some(first) = trimmed.bytes().next() else {
        return IdentCase::Lower;
    };
    if !first.is_ascii_uppercase() {
        return IdentCase::Lower;
    }
    if trimmed.bytes().any(|b| b.is_ascii_lowercase()) {
        IdentCase::Type
    } else {
        IdentCase::Const
    }
}

fn classify_plain_ident(s: &str) -> TokenKind {
    match ident_case(s) {
        IdentCase::Const => TokenKind::ConstIdent(String::from(s)),
        IdentCase::Type => TokenKind::TypeIdent(String::from(s)),
        IdentCase::Lower => TokenKind::Ident(String::from(s)),
    }
}

fn keyword_of(s: &str) -> Option<TokenKind> {
    Some(match s {
        "alias" => TokenKind::Alias,
        "asm" => TokenKind::Asm,
        "assert" => TokenKind::Assert,
        "attrdef" => TokenKind::Attrdef,
        "bitstruct" => TokenKind::Bitstruct,
        "break" => TokenKind::Break,
        "case" => TokenKind::Case,
        "catch" => TokenKind::Catch,
        "const" => TokenKind::Const,
        "constdef" => TokenKind::Constdef,
        "constset" => TokenKind::Constset,
        "continue" => TokenKind::Continue,
        "default" => TokenKind::Default,
        "defer" => TokenKind::Defer,
        "do" => TokenKind::Do,
        "else" => TokenKind::Else,
        "enum" => TokenKind::Enum,
        "extern" => TokenKind::Extern,
        "false" => TokenKind::False,
        "faultdef" => TokenKind::Faultdef,
        "fn" => TokenKind::Fn,
        "for" => TokenKind::For,
        "foreach" => TokenKind::Foreach,
        "foreach_r" => TokenKind::ForeachR,
        "if" => TokenKind::If,
        "import" => TokenKind::Import,
        "inline" => TokenKind::Inline,
        "interface" => TokenKind::Interface,
        "lengthof" => TokenKind::Lengthof,
        "macro" => TokenKind::Macro,
        "module" => TokenKind::Module,
        "nextcase" => TokenKind::Nextcase,
        "null" => TokenKind::Null,
        "return" => TokenKind::Return,
        "static" => TokenKind::Static,
        "struct" => TokenKind::Struct,
        "switch" => TokenKind::Switch,
        "tlocal" => TokenKind::Tlocal,
        "true" => TokenKind::True,
        "try" => TokenKind::Try,
        "typedef" => TokenKind::Typedef,
        "typeid" => TokenKind::Typeid,
        "union" => TokenKind::Union,
        "var" => TokenKind::Var,
        "while" => TokenKind::While,
        "void" => TokenKind::Void,
        "any" => TokenKind::Any,
        "fault" => TokenKind::Fault,
        "bool" => TokenKind::Bool,
        "char" => TokenKind::Char,
        "ichar" => TokenKind::Ichar,
        "short" => TokenKind::Short,
        "ushort" => TokenKind::Ushort,
        "int" => TokenKind::Int,
        "uint" => TokenKind::Uint,
        "long" => TokenKind::Long,
        "ulong" => TokenKind::Ulong,
        "int128" => TokenKind::Int128,
        "uint128" => TokenKind::Uint128,
        "isz" | "sz" => TokenKind::Isz,
        "usz" => TokenKind::Usz,
        "iptr" => TokenKind::Iptr,
        "uptr" => TokenKind::Uptr,
        "float16" => TokenKind::Float16,
        "bfloat" => TokenKind::BFloat,
        "float" => TokenKind::Float,
        "double" | "float128" => TokenKind::Double,
        _ => return None,
    })
}

fn ct_keyword_of(s: &str) -> Option<TokenKind> {
    Some(match s {
        "alignof" => TokenKind::CtAlignof,
        "assert" => TokenKind::CtAssert,
        "case" => TokenKind::CtCase,
        "default" => TokenKind::CtDefault,
        "defined" => TokenKind::CtDefined,
        "echo" => TokenKind::CtEcho,
        "else" => TokenKind::CtElse,
        "embed" => TokenKind::CtEmbed,
        "endfor" => TokenKind::CtEndfor,
        "endforeach" => TokenKind::CtEndforeach,
        "endif" => TokenKind::CtEndif,
        "endswitch" => TokenKind::CtEndswitch,
        "error" => TokenKind::CtError,
        "eval" => TokenKind::CtEval,
        "evaltype" => TokenKind::CtEvalType,
        "extnameof" => TokenKind::CtExtNameof,
        "feature" | "feat" => TokenKind::CtFeature,
        "for" => TokenKind::CtFor,
        "foreach" => TokenKind::CtForeach,
        "if" => TokenKind::CtIf,
        "nameof" => TokenKind::CtNameof,
        "qnameof" => TokenKind::CtQnameof,
        "sizeof" => TokenKind::CtSizeof,
        "stringify" => TokenKind::CtStringify,
        "switch" => TokenKind::CtSwitch,
        "typefrom" | "Typefrom" => TokenKind::CtTypefrom,
        "typeof" | "Typeof" => TokenKind::CtTypeof,
        "vaarg" => TokenKind::CtVaarg,
        "vacount" => TokenKind::CtVacount,
        "vasplat" => TokenKind::CtVasplat,
        _ => return None,
    })
}

/// Returns the byte offset inside `body` where C3's contract directive section begins
/// (matching canonical `parse_doc_start`: line-initial `@` followed by an ASCII lowercase letter,
/// with only spaces/tabs/`\r` between `<*` or `\n` and `@`).
pub(crate) fn find_doc_directive_start(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut may_have_contract = true;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                may_have_contract = true;
                i += 1;
            }
            b' ' | b'\t' | b'\r' => {
                i += 1;
            }
            b'@' if may_have_contract
                && bytes.get(i + 1).is_some_and(|b| b.is_ascii_lowercase()) =>
            {
                return Some(i);
            }
            _ => {
                may_have_contract = false;
                i += 1;
            }
        }
    }
    None
}

fn doc_comment_has_directive(body: &str) -> bool {
    find_doc_directive_start(body).is_some()
}

fn hex_digit(b: u8) -> Option<u32> {
    match b {
        b'0'..=b'9' => Some(u32::from(b - b'0')),
        b'a'..=b'f' => Some(u32::from(b - b'a') + 10),
        b'A'..=b'F' => Some(u32::from(b - b'A') + 10),
        _ => None,
    }
}

fn parse_radix_u128(s: &str, radix: u32) -> Option<u128> {
    let mut acc: u128 = 0;
    let mut saw_digit = false;
    for b in s.bytes() {
        if b == b'_' {
            continue;
        }
        saw_digit = true;
        let d = hex_digit(b)? as u128;
        acc = acc.checked_mul(u128::from(radix))?.checked_add(d)?;
    }
    saw_digit.then_some(acc)
}

fn parse_hex_float(mant: &str, exp2: i32) -> f64 {
    let mut val = 0.0f64;
    let mut frac_scale = 1.0f64;
    let mut in_frac = false;
    for b in mant.bytes() {
        if b == b'_' {
            continue;
        }
        if b == b'.' {
            in_frac = true;
            continue;
        }
        if let Some(d) = hex_digit(b) {
            if !in_frac {
                val = val * 16.0 + f64::from(d);
            } else {
                frac_scale *= 16.0;
                val += f64::from(d) / frac_scale;
            }
        }
    }
    libm::ldexp(val, exp2)
}

fn push_utf8(out: &mut Vec<u8>, cp: u32) {
    let ch = char::from_u32(cp).unwrap_or('\u{FFFD}');
    let mut buf = [0u8; 4];
    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
}

fn decode_base64(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0u32;
    let mut eq_count = 0usize;
    for &b in input {
        if b == b'=' {
            eq_count += 1;
            if eq_count > 2 {
                return None;
            }
            continue;
        }
        if eq_count > 0 {
            return None;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}
