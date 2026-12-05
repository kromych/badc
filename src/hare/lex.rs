use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::error::{ErrorKind, HareError, HareResult, Loc};
use super::token::{NumSuffix, Token, TokenKind, lookup_keyword};

pub struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    file: usize,
    line: u32,
    col: u32,
    pub require_int: bool,
    in_annotation: bool,
    peeked: Option<Token>,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str, file: usize) -> Self {
        Self {
            src: src.as_bytes(),
            pos: 0,
            file,
            line: 1,
            col: 1,
            require_int: false,
            in_annotation: false,
            peeked: None,
        }
    }

    pub fn loc(&self) -> Loc {
        self.peeked.as_ref().map_or(
            Loc {
                file: self.file,
                line: self.line,
                col: self.col,
            },
            |t| t.loc,
        )
    }

    /// Where the next token starts, past any whitespace and comments.
    pub fn token_loc(&mut self) -> HareResult<Loc> {
        if self.peeked.is_none() {
            self.skip_ws_comments_annotations()?;
        }
        Ok(self.loc())
    }

    pub fn unlex(&mut self, tok: Token) {
        debug_assert!(self.peeked.is_none());
        self.peeked = Some(tok);
    }

    fn err<T>(&self, loc: Loc, msg: impl Into<String>) -> HareResult<T> {
        Err(HareError::new(ErrorKind::Lex, loc, msg))
    }

    fn peek_byte(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn peek_byte_at(&self, off: usize) -> Option<u8> {
        self.src.get(self.pos + off).copied()
    }

    /// The character whose encoding starts at byte `start` of the source.
    fn char_at(&self, start: usize) -> char {
        let rest = &self.src[start..self.src.len().min(start + 4)];
        let len = match rest.first() {
            Some(0xF0..) => 4,
            Some(0xE0..) => 3,
            Some(0x80..) => 2,
            _ => 1,
        };
        (core::str::from_utf8(&rest[..len.min(rest.len())]).ok())
            .and_then(|s| s.chars().next())
            .unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    fn bump_byte(&mut self) -> Option<u8> {
        let b = self.peek_byte()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else if (b & 0xC0) != 0x80 {
            self.col += 1;
        }
        Some(b)
    }

    fn bump_char(&mut self) -> HareResult<Option<char>> {
        let Some(&b0) = self.src.get(self.pos) else {
            return Ok(None);
        };
        if b0 < 0x80 {
            self.bump_byte();
            return Ok(Some(b0 as char));
        }
        // The sequence's length from its lead byte (RFC 3629, section 3).
        let len = match b0 {
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => 0,
        };
        let ch = (self.src.get(self.pos..self.pos + len))
            .and_then(|b| core::str::from_utf8(b).ok())
            .and_then(|s| s.chars().next())
            .ok_or_else(|| HareError::new(ErrorKind::Lex, self.loc(), "invalid UTF-8"))?;
        self.pos += len;
        self.col += 1;
        Ok(Some(ch))
    }

    fn skip_ws_comments_annotations(&mut self) -> HareResult<()> {
        loop {
            while let Some(b) = self.peek_byte() {
                if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                    self.bump_byte();
                } else {
                    break;
                }
            }
            if self.peek_byte() == Some(b'/') && self.peek_byte_at(1) == Some(b'/') {
                while let Some(b) = self.bump_byte() {
                    if b == b'\n' {
                        break;
                    }
                }
                continue;
            }
            if self.peek_byte() == Some(b'#') {
                self.lex_annotation()?;
                continue;
            }
            break;
        }
        Ok(())
    }

    fn lex_annotation(&mut self) -> HareResult<()> {
        let loc = self.loc();
        if self.in_annotation {
            return self.err(loc, "cannot nest annotations");
        }
        self.in_annotation = true;
        self.bump_byte(); // '#'
        if self.bump_byte() != Some(b'[') {
            self.in_annotation = false;
            return self.err(loc, "invalid annotation (expected '[')");
        }
        let res = self.lex_annotation_body();
        self.in_annotation = false;
        res
    }

    fn lex_annotation_body(&mut self) -> HareResult<()> {
        let tok = self.next_token()?;
        if !matches!(tok.kind, TokenKind::Name(_)) {
            return self.err(tok.loc, "invalid annotation (expected identifier)");
        }
        loop {
            let tok = self.next_token()?;
            if tok.kind == TokenKind::DoubleColon {
                let next = self.next_token()?;
                if !matches!(next.kind, TokenKind::Name(_)) {
                    return self.err(next.loc, "invalid annotation (expected identifier)");
                }
            } else {
                self.unlex(tok);
                break;
            }
        }
        let tok = self.next_token()?;
        match tok.kind {
            TokenKind::Lparen => {
                self.discard_balanced(TokenKind::Rparen)?;
                let close = self.next_token()?;
                if close.kind != TokenKind::Rbracket {
                    return self.err(close.loc, "invalid annotation (expected ']')");
                }
            }
            TokenKind::Rbracket => {}
            _ => return self.err(tok.loc, "invalid annotation (expected '(' or ']')"),
        }
        Ok(())
    }

    fn discard_balanced(&mut self, closing: TokenKind) -> HareResult<()> {
        let mut stack = alloc::vec![closing];
        while let Some(expected) = stack.last() {
            let tok = self.next_token()?;
            if &tok.kind == expected {
                stack.pop();
                continue;
            }
            match tok.kind {
                TokenKind::Eof => return self.err(tok.loc, "unterminated annotation"),
                TokenKind::Lparen => stack.push(TokenKind::Rparen),
                TokenKind::Lbracket => stack.push(TokenKind::Rbracket),
                TokenKind::Lbrace => stack.push(TokenKind::Rbrace),
                TokenKind::Rparen | TokenKind::Rbracket | TokenKind::Rbrace => {
                    return self.err(tok.loc, "mismatched bracket");
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn next_token(&mut self) -> HareResult<Token> {
        if let Some(tok) = self.peeked.take() {
            return Ok(tok);
        }
        self.skip_ws_comments_annotations()?;
        let loc = self.loc();
        let Some(b) = self.peek_byte() else {
            return Ok(Token {
                kind: TokenKind::Eof,
                loc,
            });
        };
        if b.is_ascii_digit() {
            let tok = self.lex_number(loc)?;
            self.require_int = false;
            return Ok(tok);
        }
        self.require_int = false;
        if b.is_ascii_alphabetic() || b == b'_' || b == b'@' {
            return self.lex_ident(loc);
        }
        match b {
            b'"' => self.lex_string(loc),
            b'`' => self.lex_raw_string(loc),
            b'\'' => self.lex_rune(loc),
            _ => self.lex_punct(loc),
        }
    }

    fn lex_ident(&mut self, loc: Loc) -> HareResult<Token> {
        let start = self.pos;
        self.bump_byte();
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.bump_byte();
            } else {
                break;
            }
        }
        let s = core::str::from_utf8(&self.src[start..self.pos]).unwrap();
        if let Some(kw) = lookup_keyword(s) {
            Ok(Token { kind: kw, loc })
        } else if s.starts_with('@') {
            self.err(loc, format!("unknown attribute {s}"))
        } else {
            Ok(Token {
                kind: TokenKind::Name(String::from(s)),
                loc,
            })
        }
    }

    fn lex_number(&mut self, loc: Loc) -> HareResult<Token> {
        let mut base = 10u32;
        let mut is_float = false;
        let mut digits = String::new();

        if self.peek_byte() == Some(b'0') {
            self.bump_byte();
            match self.peek_byte() {
                Some(b'x') => {
                    self.bump_byte();
                    base = 16;
                }
                Some(b'o') => {
                    self.bump_byte();
                    base = 8;
                }
                Some(b'b') => {
                    self.bump_byte();
                    base = 2;
                }
                Some(b'0'..=b'9' | b'_') => {
                    return self.err(loc, "leading zero in base 10 literal");
                }
                _ => digits.push('0'),
            }
        }

        self.read_digits(&mut digits, base, loc)?;
        if base != 10 && digits.is_empty() {
            return self.err(loc, "expected digit after base prefix");
        }

        // Fractional part
        let mut frac = String::new();
        if !self.require_int
            && matches!(base, 10 | 16)
            && self.peek_byte() == Some(b'.')
            && self.peek_byte_at(1) != Some(b'.')
        {
            is_float = true;
            self.bump_byte();
            self.read_digits(&mut frac, base, loc)?;
            if frac.is_empty() {
                return self.err(loc, "expected digit after decimal point");
            }
        }

        // Exponent (only consume when followed by digit or [+-]digit)
        let mut exp_str = String::new();
        let mut exp_neg = false;
        let has_exp = match (base, self.peek_byte()) {
            (10, Some(b'e' | b'E')) | (16, Some(b'p' | b'P')) => match self.peek_byte_at(1) {
                Some(b'0'..=b'9') => true,
                Some(b'+' | b'-') => matches!(self.peek_byte_at(2), Some(b'0'..=b'9')),
                _ => false,
            },
            _ => false,
        };
        if has_exp {
            let e_ch = self.bump_byte().unwrap();
            if e_ch == b'p' || e_ch == b'P' {
                is_float = true;
            }
            match self.peek_byte() {
                Some(b'+') => {
                    self.bump_byte();
                }
                Some(b'-') => {
                    self.bump_byte();
                    exp_neg = true;
                    is_float = true;
                }
                _ => {}
            }
            while let Some(b) = self.peek_byte() {
                if b.is_ascii_digit() {
                    self.bump_byte();
                    exp_str.push(b as char);
                } else {
                    break;
                }
            }
            if exp_str.is_empty() {
                return self.err(loc, "expected exponent digits");
            }
            if self.peek_byte() == Some(b'_') {
                return self.err(loc, "unexpected '_' in numeric exponent");
            }
        } else if base == 16 && is_float {
            return self.err(loc, "hexadecimal float requires exponent");
        }

        let suffix = self.lex_num_suffix(loc, is_float)?;
        if matches!(suffix, NumSuffix::F32 | NumSuffix::F64) {
            is_float = true;
        }
        if is_float {
            let val = parse_float_lit(base, &digits, &frac, exp_neg, &exp_str)
                .ok_or_else(|| HareError::new(ErrorKind::Lex, loc, "invalid float literal"))?;
            Ok(Token {
                kind: TokenKind::FloatLit { val, suffix },
                loc,
            })
        } else {
            let val = parse_int_lit(base, &digits, &exp_str, suffix).ok_or_else(|| {
                HareError::new(ErrorKind::Lex, loc, "integer literal out of range")
            })?;
            Ok(Token {
                kind: TokenKind::IntLit { val, suffix },
                loc,
            })
        }
    }

    fn read_digits(&mut self, out: &mut String, base: u32, loc: Loc) -> HareResult<()> {
        let mut prev_sep = false;
        while let Some(b) = self.peek_byte() {
            if b == b'_' {
                if out.is_empty() || prev_sep {
                    return self.err(loc, "unexpected '_' in number literal");
                }
                prev_sep = true;
                self.bump_byte();
                continue;
            }
            if (b as char).is_digit(base) {
                prev_sep = false;
                out.push(b as char);
                self.bump_byte();
            } else {
                break;
            }
        }
        if prev_sep {
            return self.err(loc, "expected digit after separator");
        }
        Ok(())
    }

    fn lex_num_suffix(&mut self, loc: Loc, is_float: bool) -> HareResult<NumSuffix> {
        let Some(b) = self.peek_byte() else {
            return Ok(NumSuffix::None);
        };
        if !matches!(b, b'i' | b'u' | b'z' | b'f') {
            return Ok(NumSuffix::None);
        }
        let start = self.pos;
        self.bump_byte();
        while let Some(c) = self.peek_byte() {
            if c.is_ascii_digit() || c == b'_' {
                self.bump_byte();
            } else {
                break;
            }
        }
        let s = core::str::from_utf8(&self.src[start..self.pos]).unwrap();
        let suf = match s {
            "i" => NumSuffix::I,
            "u" => NumSuffix::U,
            "z" => NumSuffix::Z,
            "i8" => NumSuffix::I8,
            "i16" => NumSuffix::I16,
            "i32" => NumSuffix::I32,
            "i64" => NumSuffix::I64,
            "u8" => NumSuffix::U8,
            "u16" => NumSuffix::U16,
            "u32" => NumSuffix::U32,
            "u64" => NumSuffix::U64,
            "f32" => NumSuffix::F32,
            "f64" => NumSuffix::F64,
            _ => return self.err(loc, format!("invalid numeric suffix '{s}'")),
        };
        if is_float && !matches!(suf, NumSuffix::F32 | NumSuffix::F64) {
            return self.err(loc, format!("invalid float suffix '{s}'"));
        }
        Ok(suf)
    }

    fn lex_string(&mut self, loc: Loc) -> HareResult<Token> {
        self.bump_byte(); // '"'
        let mut bytes = Vec::new();
        loop {
            let Some(b) = self.peek_byte() else {
                return self.err(loc, "unterminated string literal");
            };
            match b {
                b'"' => {
                    self.bump_byte();
                    break;
                }
                b'\\' => self.lex_escape(&mut bytes)?,
                _ => {
                    let ch = self.bump_char()?.unwrap();
                    let mut tmp = [0u8; 4];
                    bytes.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
                }
            }
        }
        Ok(Token {
            kind: TokenKind::StrLit(bytes),
            loc,
        })
    }

    fn lex_raw_string(&mut self, loc: Loc) -> HareResult<Token> {
        self.bump_byte(); // '`'
        let mut bytes = Vec::new();
        loop {
            let Some(b) = self.peek_byte() else {
                return self.err(loc, "unterminated raw string literal");
            };
            if b == b'`' {
                self.bump_byte();
                break;
            }
            let ch = self.bump_char()?.unwrap();
            let mut tmp = [0u8; 4];
            bytes.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
        }
        Ok(Token {
            kind: TokenKind::StrLit(bytes),
            loc,
        })
    }

    fn lex_rune(&mut self, loc: Loc) -> HareResult<Token> {
        self.bump_byte(); // '\''
        let ch = match self.peek_byte() {
            None | Some(b'\'') => return self.err(loc, "empty rune literal"),
            Some(b'\\') => {
                let mut bytes = Vec::new();
                self.lex_escape(&mut bytes)?;
                let s = core::str::from_utf8(&bytes)
                    .map_err(|_| HareError::new(ErrorKind::Lex, loc, "invalid UTF-8 in rune"))?;
                let mut it = s.chars();
                let c = it
                    .next()
                    .ok_or_else(|| HareError::new(ErrorKind::Lex, loc, "empty escape"))?;
                if it.next().is_some() {
                    return self.err(loc, "multi-rune escape in rune literal");
                }
                c
            }
            _ => self.bump_char()?.unwrap(),
        };
        if self.bump_byte() != Some(b'\'') {
            return self.err(loc, "unterminated rune literal");
        }
        Ok(Token {
            kind: TokenKind::RuneLit(ch),
            loc,
        })
    }

    fn lex_escape(&mut self, out: &mut Vec<u8>) -> HareResult<()> {
        let loc = self.loc();
        self.bump_byte(); // '\\'
        let Some(b) = self.bump_byte() else {
            return self.err(loc, "unterminated escape sequence");
        };
        match b {
            b'0' => out.push(0x00),
            b'a' => out.push(0x07),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0C),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'v' => out.push(0x0B),
            b'\\' => out.push(b'\\'),
            b'\'' => out.push(b'\''),
            b'"' => out.push(b'"'),
            b'x' => {
                let v = self.read_hex_exact(2, loc)?;
                out.push(v as u8);
            }
            b'u' | b'U' => {
                let n = if b == b'u' { 4 } else { 8 };
                let v = self.read_hex_exact(n, loc)?;
                let ch = char::from_u32(v)
                    .ok_or_else(|| HareError::new(ErrorKind::Lex, loc, "invalid unicode escape"))?;
                let mut tmp = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
            }
            _ => {
                let c = self.char_at(self.pos - 1).escape_debug();
                return self.err(loc, format!("unknown escape '\\{c}'"));
            }
        }
        Ok(())
    }

    fn read_hex_exact(&mut self, n: usize, loc: Loc) -> HareResult<u32> {
        let mut val = 0u32;
        for _ in 0..n {
            let b = self
                .bump_byte()
                .ok_or_else(|| HareError::new(ErrorKind::Lex, loc, "incomplete hex escape"))?;
            let d = (b as char)
                .to_digit(16)
                .ok_or_else(|| HareError::new(ErrorKind::Lex, loc, "invalid hex escape digit"))?;
            val = (val << 4) | d;
        }
        Ok(val)
    }

    fn lex_punct(&mut self, loc: Loc) -> HareResult<Token> {
        use TokenKind::*;
        let b = self.bump_byte().unwrap();
        let kind = match b {
            b'~' => Bnot,
            b',' => Comma,
            b'{' => Lbrace,
            b'[' => Lbracket,
            b'(' => Lparen,
            b'}' => Rbrace,
            b']' => Rbracket,
            b')' => Rparen,
            b';' => Semicolon,
            b'?' => Question,
            b'*' => self.if_eq(TimesEq, Times),
            b'%' => self.if_eq(ModEq, Mod),
            b'/' => self.if_eq(DivEq, Div),
            b'+' => self.if_eq(PlusEq, Plus),
            b'-' => self.if_eq(MinusEq, Minus),
            b'!' => self.if_eq(Nequal, Lnot),
            b':' => {
                if self.peek_byte() == Some(b':') {
                    self.bump_byte();
                    DoubleColon
                } else {
                    Colon
                }
            }
            b'=' => match self.peek_byte() {
                Some(b'=') => {
                    self.bump_byte();
                    Lequal
                }
                Some(b'>') => {
                    self.bump_byte();
                    Arrow
                }
                _ => Equal,
            },
            b'.' => {
                if self.peek_byte() == Some(b'.') {
                    self.bump_byte();
                    if self.peek_byte() == Some(b'.') {
                        self.bump_byte();
                        Ellipsis
                    } else {
                        DoubleDot
                    }
                } else {
                    self.require_int = true;
                    Dot
                }
            }
            b'<' => match self.peek_byte() {
                Some(b'<') => {
                    self.bump_byte();
                    self.if_eq(LshiftEq, Lshift)
                }
                Some(b'=') => {
                    self.bump_byte();
                    LessEq
                }
                _ => Less,
            },
            b'>' => match self.peek_byte() {
                Some(b'>') => {
                    self.bump_byte();
                    self.if_eq(RshiftEq, Rshift)
                }
                Some(b'=') => {
                    self.bump_byte();
                    GreaterEq
                }
                _ => Greater,
            },
            b'&' => match self.peek_byte() {
                Some(b'&') => {
                    self.bump_byte();
                    self.if_eq(LandEq, Land)
                }
                Some(b'=') => {
                    self.bump_byte();
                    BandEq
                }
                _ => Band,
            },
            b'|' => match self.peek_byte() {
                Some(b'|') => {
                    self.bump_byte();
                    self.if_eq(LorEq, Lor)
                }
                Some(b'=') => {
                    self.bump_byte();
                    BorEq
                }
                _ => Bor,
            },
            b'^' => match self.peek_byte() {
                Some(b'^') => {
                    self.bump_byte();
                    self.if_eq(LxorEq, Lxor)
                }
                Some(b'=') => {
                    self.bump_byte();
                    BxorEq
                }
                _ => Bxor,
            },
            _ => {
                let c = self.char_at(self.pos - 1).escape_debug();
                return self.err(loc, format!("unexpected character '{c}'"));
            }
        };
        Ok(Token { kind, loc })
    }

    fn if_eq(&mut self, eq: TokenKind, plain: TokenKind) -> TokenKind {
        if self.peek_byte() == Some(b'=') {
            self.bump_byte();
            eq
        } else {
            plain
        }
    }
}

fn parse_int_lit(base: u32, digits: &str, exp: &str, suffix: NumSuffix) -> Option<u64> {
    let mut val = u64::from_str_radix(digits, base).ok()?;
    if !exp.is_empty() && val != 0 {
        let e: u32 = exp.parse().ok()?;
        for _ in 0..e {
            val = val.checked_mul(10)?;
        }
    }
    let max: u64 = match suffix {
        NumSuffix::I8 | NumSuffix::I16 | NumSuffix::I32 | NumSuffix::I | NumSuffix::I64 => {
            if base == 10 {
                (i64::MAX as u64) + 1
            } else {
                u64::MAX
            }
        }
        NumSuffix::U8
        | NumSuffix::U16
        | NumSuffix::U32
        | NumSuffix::U
        | NumSuffix::U64
        | NumSuffix::Z
        | NumSuffix::None => u64::MAX,
        NumSuffix::F32 | NumSuffix::F64 => unreachable!(),
    };
    if val > max {
        return None;
    }
    Some(val)
}

fn parse_float_lit(
    base: u32,
    int_part: &str,
    frac: &str,
    exp_neg: bool,
    exp_str: &str,
) -> Option<f64> {
    if base == 10 {
        let mut s = String::from(int_part);
        if !frac.is_empty() {
            s.push('.');
            s.push_str(frac);
        }
        if !exp_str.is_empty() {
            s.push('e');
            if exp_neg {
                s.push('-');
            }
            s.push_str(exp_str);
        }
        return s.parse::<f64>().ok();
    }
    // Hexadecimal float: 0x<int>.<frac>p[+-]<exp>. The digits are kept as
    // an integer and the value rounds once to the nearest double, ties to
    // even (IEEE 754-2019, 4.3.1); digits past 120 bits only mark the rest
    // as nonzero.
    let mut mant: u128 = 0;
    let mut sticky = false;
    let mut exp2: i64 = 0;
    for (i, ch) in int_part.chars().chain(frac.chars()).enumerate() {
        let d = ch.to_digit(16)? as u128;
        let in_int = i < int_part.len();
        if mant >> 116 == 0 {
            mant = (mant << 4) | d;
            exp2 -= if in_int { 0 } else { 4 };
        } else {
            sticky |= d != 0;
            exp2 += if in_int { 4 } else { 0 };
        }
    }
    let mut exp: i64 = 0;
    for ch in exp_str.chars() {
        exp = (exp * 10 + ch.to_digit(10)? as i64).min(1 << 40);
    }
    exp2 += if exp_neg { -exp } else { exp };
    Some(round_to_f64(mant, sticky, exp2))
}

/// `m * 2^e2`, with `sticky` set when nonzero bits below `m` were dropped,
/// rounded to the nearest double, ties to even.
fn round_to_f64(m: u128, sticky: bool, e2: i64) -> f64 {
    if m == 0 {
        return 0.0;
    }
    let bits = 128 - i64::from(m.leading_zeros());
    let top = bits - 1 + e2;
    if top > 1023 {
        return f64::INFINITY;
    }
    // The significand keeps 53 bits, and fewer below the normal range.
    let keep = if top >= -1022 { 53 } else { 53 - (-1022 - top) };
    let shift = bits - keep;
    if shift > 128 {
        return 0.0;
    }
    let (q, e) = if shift <= 0 {
        (m, e2)
    } else {
        let shift = shift as u32;
        let q = m.checked_shr(shift).unwrap_or(0);
        let rem = if shift >= 128 {
            m
        } else {
            m & ((1u128 << shift) - 1)
        };
        let half = 1u128 << (shift - 1);
        let up = rem > half || (rem == half && (sticky || q & 1 == 1));
        (q + u128::from(up), e2 + i64::from(shift))
    };
    ldexp_f64(q as f64, e.clamp(-4000, 4000) as i32)
}

fn ldexp_f64(mut x: f64, mut exp: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    if exp > 2099 {
        return x * f64::INFINITY;
    }
    if exp < -2099 {
        return x * 0.0;
    }
    while exp > 1023 && x.is_finite() {
        x *= f64::from_bits(0x7fe0_0000_0000_0000); // 2^1023
        exp -= 1023;
    }
    while exp < -1022 && x != 0.0 {
        x *= f64::from_bits(0x0010_0000_0000_0000); // 2^-1022
        exp += 1022;
    }
    let factor = f64::from_bits(((exp + 1023) as u64) << 52);
    x * factor
}
