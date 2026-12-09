//! Lexical analyzer for Zig source files.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::diag::{Phase, ZigError};
use super::span::Span;
use super::token::{KEYWORDS, PUNCTUATION, Token, TokenKind};

pub fn lex(source: &str) -> Result<Vec<Token>, Vec<ZigError>> {
    let mut l = Lexer::new(source);
    l.run()
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    errors: Vec<ZigError>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        let bytes = source.as_bytes();
        // Skip optional UTF-8 BOM.
        let pos = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };
        Self {
            src: bytes,
            pos,
            errors: Vec::new(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn peek_at(&self, delta: usize) -> Option<u8> {
        self.src.get(self.pos + delta).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn err(&mut self, start: usize, end: usize, msg: impl Into<String>) {
        self.errors
            .push(ZigError::new(Phase::Lex, Span::new(start, end), msg));
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            while let Some(b) = self.peek() {
                if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.peek() == Some(b'/') && self.peek_at(1) == Some(b'/') {
                self.pos += 2;
                while let Some(b) = self.peek() {
                    if b == b'\n' {
                        break;
                    }
                    self.pos += 1;
                }
                continue;
            }
            break;
        }
    }

    fn run(&mut self) -> Result<Vec<Token>, Vec<ZigError>> {
        let mut tokens = Vec::new();
        loop {
            self.skip_ws_and_comments();
            let start = self.pos;
            let Some(b) = self.peek() else {
                tokens.push(Token::new(TokenKind::Eof, Span::new(start, start)));
                break;
            };
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                    let tok = self.lex_ident_or_kw(start);
                    tokens.push(tok);
                }
                b'0'..=b'9' => {
                    let tok = self.lex_number(start);
                    tokens.push(tok);
                }
                b'"' => {
                    let tok = self.lex_string(start);
                    tokens.push(tok);
                }
                b'\'' => {
                    let tok = self.lex_char(start);
                    tokens.push(tok);
                }
                b'\\' if self.peek_at(1) == Some(b'\\') => {
                    let tok = self.lex_multiline_string(start);
                    tokens.push(tok);
                }
                b'@' => {
                    let tok = self.lex_at(start);
                    tokens.push(tok);
                }
                _ => {
                    let tok = self.lex_punct(start);
                    tokens.push(tok);
                }
            }
        }
        if self.errors.is_empty() {
            Ok(tokens)
        } else {
            Err(core::mem::take(&mut self.errors))
        }
    }

    fn lex_ident_or_kw(&mut self, start: usize) -> Token {
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let s = core::str::from_utf8(&self.src[start..self.pos]).unwrap_or("");
        let kind = KEYWORDS
            .iter()
            .find(|(w, _)| *w == s)
            .map_or_else(|| TokenKind::Ident(String::from(s)), |(_, k)| k.clone());
        Token::new(kind, Span::new(start, self.pos))
    }

    fn lex_at(&mut self, start: usize) -> Token {
        self.pos += 1; // consume '@'
        if self.peek() == Some(b'"') {
            // Escaped identifier: @"..."
            let bytes = self.lex_quoted_bytes(start, b'"');
            let s = String::from_utf8(bytes)
                .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
            return Token::new(TokenKind::Ident(s), Span::new(start, self.pos));
        }
        let name_start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == name_start {
            self.err(
                start,
                self.pos,
                "expected builtin name or escaped identifier after '@'",
            );
            return Token::new(
                TokenKind::Builtin(String::new()),
                Span::new(start, self.pos),
            );
        }
        let name = core::str::from_utf8(&self.src[name_start..self.pos]).unwrap_or("");
        Token::new(
            TokenKind::Builtin(String::from(name)),
            Span::new(start, self.pos),
        )
    }

    fn lex_multiline_string(&mut self, start: usize) -> Token {
        self.pos += 2; // consume '\\'
        let content_start = self.pos;
        while let Some(b) = self.peek() {
            if b == b'\n' {
                break;
            }
            self.pos += 1;
        }
        let mut line = &self.src[content_start..self.pos];
        if line.ends_with(b"\r") {
            line = &line[..line.len() - 1];
        }
        Token::new(
            TokenKind::MultilineStringLine(line.to_vec()),
            Span::new(start, self.pos),
        )
    }

    fn lex_string(&mut self, start: usize) -> Token {
        let bytes = self.lex_quoted_bytes(start, b'"');
        Token::new(TokenKind::StringLit(bytes), Span::new(start, self.pos))
    }

    fn lex_char(&mut self, start: usize) -> Token {
        self.pos += 1; // consume '\''
        let cp = match self.peek() {
            Some(b'\\') => {
                self.pos += 1;
                self.lex_escape_codepoint(start)
            }
            Some(b'\'') | Some(b'\n') | None => {
                self.err(start, self.pos, "empty or unterminated character literal");
                0
            }
            Some(_) => {
                // Decode UTF-8 scalar value.
                let rest = &self.src[self.pos..];
                match core::str::from_utf8(rest)
                    .ok()
                    .and_then(|s| s.chars().next())
                {
                    Some(c) => {
                        self.pos += c.len_utf8();
                        c as u32
                    }
                    None => {
                        let byte = self.src[self.pos];
                        self.pos += 1;
                        u32::from(byte)
                    }
                }
            }
        };
        if self.peek() == Some(b'\'') {
            self.pos += 1;
        } else {
            self.err(start, self.pos, "expected closing `'` in character literal");
            while let Some(b) = self.peek() {
                if b == b'\'' {
                    self.pos += 1;
                    break;
                }
                if b == b'\n' {
                    break;
                }
                self.pos += 1;
            }
        }
        Token::new(TokenKind::CharLit(cp), Span::new(start, self.pos))
    }

    fn lex_escape_codepoint(&mut self, start: usize) -> u32 {
        match self.bump() {
            Some(b'n') => b'\n' as u32,
            Some(b'r') => b'\r' as u32,
            Some(b't') => b'\t' as u32,
            Some(b'\\') => b'\\' as u32,
            Some(b'\'') => b'\'' as u32,
            Some(b'"') => b'"' as u32,
            Some(b'x') => {
                let mut val = 0u32;
                for _ in 0..2 {
                    match self.peek().and_then(hex_digit) {
                        Some(d) => {
                            self.pos += 1;
                            val = (val << 4) | d;
                        }
                        None => {
                            self.err(start, self.pos, "invalid \\x escape sequence");
                            break;
                        }
                    }
                }
                val
            }
            Some(b'u') => {
                if self.peek() != Some(b'{') {
                    self.err(start, self.pos, "expected '{' in \\u{...} escape");
                    return 0;
                }
                self.pos += 1;
                let mut val = 0u32;
                let mut digits = 0usize;
                while let Some(b) = self.peek() {
                    if b == b'}' {
                        self.pos += 1;
                        break;
                    }
                    if let Some(d) = hex_digit(b) {
                        self.pos += 1;
                        val = (val << 4) | d;
                        digits += 1;
                    } else {
                        self.err(start, self.pos, "invalid hex digit in \\u{...} escape");
                        break;
                    }
                }
                if digits == 0 || val > 0x10FFFF {
                    self.err(start, self.pos, "invalid Unicode scalar value in \\u{...}");
                    return 0;
                }
                val
            }
            other => {
                self.err(
                    start,
                    self.pos,
                    format!(
                        "unknown escape sequence `\\{}`",
                        other.map(|c| c as char).unwrap_or('?')
                    ),
                );
                0
            }
        }
    }

    fn lex_quoted_bytes(&mut self, start: usize, quote: u8) -> Vec<u8> {
        self.pos += 1; // consume opening quote
        let mut out = Vec::new();
        loop {
            match self.bump() {
                None | Some(b'\n') => {
                    self.err(start, self.pos, "unterminated string literal");
                    break;
                }
                Some(b) if b == quote => break,
                Some(b'\\') => {
                    let is_hex_byte = self.peek() == Some(b'x');
                    let cp = self.lex_escape_codepoint(start);
                    if is_hex_byte {
                        out.push((cp & 0xFF) as u8);
                    } else if let Some(ch) = char::from_u32(cp) {
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    } else {
                        out.push((cp & 0xFF) as u8);
                    }
                }
                Some(b) => out.push(b),
            }
        }
        out
    }

    fn lex_number(&mut self, start: usize) -> Token {
        if self.peek() == Some(b'0') {
            match self.peek_at(1) {
                Some(b'x' | b'X') => return self.lex_hex_number(start),
                Some(b'b' | b'B') => return self.lex_radix_int(start, 2),
                Some(b'o' | b'O') => return self.lex_radix_int(start, 8),
                _ => {}
            }
        }
        // Decimal integer or float.
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let mut is_float = false;
        // '.' is fractional part only if not '..' and followed by an ASCII digit.
        if self.peek() == Some(b'.')
            && self.peek_at(1) != Some(b'.')
            && self.peek_at(1).is_some_and(|c| c.is_ascii_digit())
        {
            is_float = true;
            self.pos += 1;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        let raw = core::str::from_utf8(&self.src[start..self.pos]).unwrap_or("");
        let clean: String = raw.chars().filter(|&c| c != '_').collect();
        if is_float {
            let val = clean.parse::<f64>().unwrap_or_else(|_| {
                self.err(start, self.pos, format!("invalid float literal `{raw}`"));
                0.0
            });
            Token::new(TokenKind::FloatLit(val), Span::new(start, self.pos))
        } else {
            let digits = clean.bytes().map(|b| u64::from(b - b'0'));
            Token::new(int_token(digits, 10), Span::new(start, self.pos))
        }
    }

    fn lex_radix_int(&mut self, start: usize, radix: u32) -> Token {
        self.pos += 2; // skip 0b / 0o
        let mut digits = Vec::new();
        let mut any = false;
        while let Some(b) = self.peek() {
            if b == b'_' {
                self.pos += 1;
                continue;
            }
            let d = match b {
                b'0'..=b'9' => (b - b'0') as u32,
                _ => break,
            };
            if d >= radix {
                self.err(start, self.pos + 1, "digit out of range for radix");
                self.pos += 1;
                continue;
            }
            any = true;
            digits.push(u64::from(d));
            self.pos += 1;
        }
        if !any {
            self.err(start, self.pos, "expected digits after radix prefix");
        }
        Token::new(
            int_token(digits.into_iter(), u64::from(radix)),
            Span::new(start, self.pos),
        )
    }

    fn lex_hex_number(&mut self, start: usize) -> Token {
        self.pos += 2; // skip 0x
        let digits_start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_hexdigit() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let mut is_float = false;
        let mut frac_start = self.pos;
        let mut frac_end = self.pos;
        if self.peek() == Some(b'.')
            && self.peek_at(1) != Some(b'.')
            && self.peek_at(1).is_some_and(|c| c.is_ascii_hexdigit())
        {
            is_float = true;
            self.pos += 1;
            frac_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_hexdigit() || b == b'_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            frac_end = self.pos;
        }
        let mut exp_val: i32 = 0;
        if matches!(self.peek(), Some(b'p' | b'P')) {
            is_float = true;
            self.pos += 1;
            let mut neg = false;
            if self.peek() == Some(b'-') {
                neg = true;
                self.pos += 1;
            } else if self.peek() == Some(b'+') {
                self.pos += 1;
            }
            while let Some(b) = self.peek() {
                if b == b'_' {
                    self.pos += 1;
                } else if b.is_ascii_digit() {
                    exp_val = exp_val.saturating_mul(10).saturating_add((b - b'0') as i32);
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if neg {
                exp_val = -exp_val;
            }
        }
        if !is_float {
            let digits: Vec<u64> = self.src[digits_start..self.pos]
                .iter()
                .filter_map(|&b| hex_digit(b).map(u64::from))
                .collect();
            if digits.is_empty() {
                self.err(start, self.pos, "expected hex digits after 0x");
            }
            return Token::new(
                int_token(digits.into_iter(), 16),
                Span::new(start, self.pos),
            );
        }
        // Parse hexadecimal floating-point literal: 0x<int>.<frac>p<exp>.
        let int_end = if frac_start > digits_start {
            frac_start.saturating_sub(1)
        } else {
            digits_start
        };
        let int_slice = &self.src[digits_start..int_end.min(self.pos)];
        let frac_slice = &self.src[frac_start..frac_end];
        let mut acc: f64 = 0.0;
        for &b in int_slice {
            if let Some(d) = hex_digit(b) {
                acc = acc * 16.0 + (d as f64);
            }
        }
        let mut frac_scale: f64 = 1.0 / 16.0;
        for &b in frac_slice {
            if let Some(d) = hex_digit(b) {
                acc += (d as f64) * frac_scale;
                frac_scale /= 16.0;
            }
        }
        let val = libm::ldexp(acc, exp_val);
        Token::new(TokenKind::FloatLit(val), Span::new(start, self.pos))
    }

    fn lex_punct(&mut self, start: usize) -> Token {
        let rest = &self.src[self.pos..];
        let (kind, len) = match PUNCTUATION
            .iter()
            .find(|(p, _)| rest.starts_with(p.as_bytes()))
        {
            Some((p, k)) => (k.clone(), p.len()),
            None => {
                self.err(
                    start,
                    start + 1,
                    format!("unexpected byte 0x{:02x}", rest[0]),
                );
                (TokenKind::Semi, 1)
            }
        };
        self.pos += len;
        Token::new(kind, Span::new(start, self.pos))
    }
}

fn hex_digit(b: u8) -> Option<u32> {
    match b {
        b'0'..=b'9' => Some((b - b'0') as u32),
        b'a'..=b'f' => Some((b - b'a' + 10) as u32),
        b'A'..=b'F' => Some((b - b'A' + 10) as u32),
        _ => None,
    }
}

/// The token of an integer literal's digits in `radix`: `IntLit` when the
/// value fits in 128 bits, otherwise `BigIntLit` with its 64-bit limbs,
/// least significant first.
fn int_token(digits: impl Iterator<Item = u64>, radix: u64) -> TokenKind {
    let mut limbs: Vec<u64> = Vec::new();
    for d in digits {
        let mut carry = u128::from(d);
        for limb in limbs.iter_mut() {
            let v = u128::from(*limb) * u128::from(radix) + carry;
            *limb = v as u64;
            carry = v >> 64;
        }
        if carry != 0 {
            limbs.push(carry as u64);
        }
    }
    match limbs.len() {
        0 => TokenKind::IntLit(0),
        1 => TokenKind::IntLit(u128::from(limbs[0])),
        2 => TokenKind::IntLit(u128::from(limbs[0]) | (u128::from(limbs[1]) << 64)),
        _ => TokenKind::BigIntLit(limbs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    fn kinds(src: &str) -> Vec<TokenKind> {
        lex(src).expect("lex").into_iter().map(|t| t.kind).collect()
    }

    /// Keywords, identifiers, a builtin, and integer literals in their bases
    /// with digit separators; a comment yields no token.
    #[test]
    fn literals_keywords_and_builtins() {
        use TokenKind::*;
        let ident = |s: &str| Ident(s.to_string());
        assert_eq!(
            kinds("// note\nconst x: u32 = 0x1_F + 'a' + @as(u8, 0o17);"),
            vec![
                KwConst,
                ident("x"),
                Colon,
                ident("u32"),
                Eq,
                IntLit(31),
                Plus,
                CharLit(97),
                Plus,
                Builtin("as".to_string()),
                LParen,
                ident("u8"),
                Comma,
                IntLit(15),
                RParen,
                Semi,
                Eof,
            ]
        );
    }

    /// Each spelling in the tables lexes to its token, and a diagnostic
    /// names the token by it.
    #[test]
    fn each_keyword_and_operator_lexes_to_its_spelling() {
        for (spelled, kind) in KEYWORDS.iter().chain(&PUNCTUATION) {
            assert_eq!(kinds(spelled), [kind.clone(), TokenKind::Eof], "{spelled}");
            assert_eq!(kind.to_string(), alloc::format!("'{spelled}'"));
        }
        assert_eq!(TokenKind::Eof.to_string(), "end of file");
        assert_eq!(
            TokenKind::Ident("x".to_string()).to_string(),
            "identifier 'x'"
        );
    }

    /// An unterminated string is a lexical error at its place.
    #[test]
    fn an_unterminated_string_is_a_lexical_error() {
        let errs = lex("const s = \"open;").unwrap_err();
        assert_eq!(errs[0].phase, Phase::Lex);
        assert_eq!(errs[0].span.start, 10);
    }
}
