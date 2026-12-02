use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::diag::{ErrorKind, ParseError};
use super::span::Span;
use super::token::{Dialect, IntRadix, Pragma, QuoteKind, Token, TokenKind};

const MAX_LEX_ERRORS: usize = 64;

#[derive(Debug, Clone)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub pragmas: Vec<Pragma>,
    pub errors: Vec<ParseError>,
}

pub fn lex(source: &str, dialect: Dialect) -> LexOutput {
    if source.len() > u32::MAX as usize {
        return LexOutput {
            tokens: alloc::vec![Token::new(TokenKind::Eof, Span::new(0, 0))],
            pragmas: Vec::new(),
            errors: alloc::vec![ParseError::new(
                ErrorKind::Limit,
                Span::new(0, 0),
                "source exceeds 4 GiB offset limit",
            )],
        };
    }

    let mut lexer = Lexer {
        source,
        bytes: source.as_bytes(),
        pos: 0,
        dialect,
        tokens: Vec::new(),
        pragmas: Vec::new(),
        errors: Vec::new(),
    };
    lexer.run();
    LexOutput {
        tokens: lexer.tokens,
        pragmas: lexer.pragmas,
        errors: lexer.errors,
    }
}

struct Lexer<'a> {
    source: &'a str,
    bytes: &'a [u8],
    pos: usize,
    dialect: Dialect,
    tokens: Vec<Token>,
    pragmas: Vec<Pragma>,
    errors: Vec<ParseError>,
}

impl<'a> Lexer<'a> {
    fn run(&mut self) {
        while self.pos < self.bytes.len() {
            self.skip_whitespace();
            if self.pos >= self.bytes.len() {
                break;
            }
            let start = self.pos;
            let b = self.bytes[self.pos];
            if b == 0x1A {
                break;
            }
            match b {
                b'A'..=b'Z' | b'a'..=b'z' => self.scan_ident(),
                b'_' => {
                    if self.dialect == Dialect::Iso {
                        self.scan_ident();
                    } else {
                        self.pos += 1;
                        self.push_error(
                            ErrorKind::Dialect,
                            Span::new(start as u32, self.pos as u32),
                            "underscores in identifiers require ISO Modula-2",
                        );
                    }
                }
                b'0'..=b'9' => self.scan_number(),
                b'\'' => self.scan_string(b'\'', QuoteKind::Single),
                b'"' => self.scan_string(b'"', QuoteKind::Double),
                b'(' => match self.peek(1) {
                    Some(b'*') => self.scan_comment(),
                    Some(b':') if self.dialect == Dialect::Iso => {
                        self.pos += 2;
                        self.push(TokenKind::LBracket, start);
                    }
                    Some(b'!') if self.dialect == Dialect::Iso => {
                        self.pos += 2;
                        self.push(TokenKind::LBrace, start);
                    }
                    _ => {
                        self.pos += 1;
                        self.push(TokenKind::LParen, start);
                    }
                },
                b')' => {
                    self.pos += 1;
                    self.push(TokenKind::RParen, start);
                }
                b'[' => {
                    self.pos += 1;
                    self.push(TokenKind::LBracket, start);
                }
                b']' => {
                    self.pos += 1;
                    self.push(TokenKind::RBracket, start);
                }
                b'{' => {
                    self.pos += 1;
                    self.push(TokenKind::LBrace, start);
                }
                b'}' => {
                    self.pos += 1;
                    self.push(TokenKind::RBrace, start);
                }
                b'+' => {
                    self.pos += 1;
                    self.push(TokenKind::Plus, start);
                }
                b'-' => {
                    self.pos += 1;
                    self.push(TokenKind::Minus, start);
                }
                b'*' => {
                    self.pos += 1;
                    self.push(TokenKind::Star, start);
                }
                b'/' => {
                    self.pos += 1;
                    self.push(TokenKind::Slash, start);
                }
                b'=' => {
                    self.pos += 1;
                    self.push(TokenKind::Eq, start);
                }
                b'#' => {
                    self.pos += 1;
                    self.push(TokenKind::Ne, start);
                }
                b'&' => {
                    self.pos += 1;
                    self.push(TokenKind::And, start);
                }
                b'~' => {
                    self.pos += 1;
                    self.push(TokenKind::Not, start);
                }
                b',' => {
                    self.pos += 1;
                    self.push(TokenKind::Comma, start);
                }
                b';' => {
                    self.pos += 1;
                    self.push(TokenKind::Semicolon, start);
                }
                b'|' => {
                    self.pos += 1;
                    self.push(TokenKind::Bar, start);
                }
                b'^' => {
                    self.pos += 1;
                    self.push(TokenKind::Caret, start);
                }
                b'.' => {
                    if self.peek(1) == Some(b'.') {
                        self.pos += 2;
                        self.push(TokenKind::DotDot, start);
                    } else {
                        self.pos += 1;
                        self.push(TokenKind::Dot, start);
                    }
                }
                b':' => match self.peek(1) {
                    Some(b'=') => {
                        self.pos += 2;
                        self.push(TokenKind::Assign, start);
                    }
                    Some(b')') if self.dialect == Dialect::Iso => {
                        self.pos += 2;
                        self.push(TokenKind::RBracket, start);
                    }
                    _ => {
                        self.pos += 1;
                        self.push(TokenKind::Colon, start);
                    }
                },
                b'<' => match self.peek(1) {
                    Some(b'=') => {
                        self.pos += 2;
                        self.push(TokenKind::Le, start);
                    }
                    Some(b'>') => {
                        self.pos += 2;
                        self.push(TokenKind::Ne, start);
                    }
                    Some(b'*') if self.dialect == Dialect::Iso => self.scan_pragma(),
                    _ => {
                        self.pos += 1;
                        self.push(TokenKind::Lt, start);
                    }
                },
                b'>' => {
                    if self.peek(1) == Some(b'=') {
                        self.pos += 2;
                        self.push(TokenKind::Ge, start);
                    } else {
                        self.pos += 1;
                        self.push(TokenKind::Gt, start);
                    }
                }
                b'!' => {
                    if self.dialect == Dialect::Iso {
                        if self.peek(1) == Some(b')') {
                            self.pos += 2;
                            self.push(TokenKind::RBrace, start);
                        } else {
                            self.pos += 1;
                            self.push(TokenKind::Bar, start);
                        }
                    } else {
                        self.pos += 1;
                        self.push_error(
                            ErrorKind::Dialect,
                            Span::new(start as u32, self.pos as u32),
                            "alternative token '!' requires ISO Modula-2",
                        );
                    }
                }
                b'@' => {
                    if self.dialect == Dialect::Iso {
                        self.pos += 1;
                        self.push(TokenKind::Caret, start);
                    } else {
                        self.pos += 1;
                        self.push_error(
                            ErrorKind::Dialect,
                            Span::new(start as u32, self.pos as u32),
                            "alternative token '@' requires ISO Modula-2",
                        );
                    }
                }
                _ => {
                    let ch = self.source[self.pos..].chars().next().unwrap_or('\0');
                    self.pos += ch.len_utf8();
                    self.push_error(
                        ErrorKind::Lex,
                        Span::new(start as u32, self.pos as u32),
                        format!("unexpected character {:?}", ch),
                    );
                }
            }
        }
        let eof = self.bytes.len() as u32;
        self.tokens
            .push(Token::new(TokenKind::Eof, Span::new(eof, eof)));
    }

    fn peek(&self, ahead: usize) -> Option<u8> {
        self.bytes.get(self.pos + ahead).copied()
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        self.tokens
            .push(Token::new(kind, Span::new(start as u32, self.pos as u32)));
    }

    fn push_error(&mut self, kind: ErrorKind, span: Span, msg: impl Into<String>) {
        if self.errors.len() < MAX_LEX_ERRORS {
            self.errors.push(ParseError::new(kind, span, msg));
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0B | 0x0C) {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn scan_ident(&mut self) {
        let start = self.pos;
        let allow_underscore = self.dialect == Dialect::Iso;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_alphanumeric() || (allow_underscore && b == b'_') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = &self.source[start..self.pos];
        let kind = TokenKind::keyword(text, self.dialect).unwrap_or(TokenKind::Ident);
        self.push(kind, start);
    }

    fn scan_number(&mut self) {
        let start = self.pos;
        while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        let dec_end = self.pos;

        // A single `.` not starting `..` opens a real literal (PIM 3.2, ISO 6.4.6).
        if self.peek(0) == Some(b'.') && self.peek(1) != Some(b'.') {
            self.pos += 1;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if matches!(self.peek(0), Some(b'E' | b'e')) {
                let exp_marker = self.pos;
                let lower = self.bytes[self.pos] == b'e';
                self.pos += 1;
                if lower {
                    self.push_error(
                        ErrorKind::Lex,
                        Span::new(exp_marker as u32, self.pos as u32),
                        "exponent in real literal must use uppercase 'E'",
                    );
                }
                if matches!(self.peek(0), Some(b'+' | b'-')) {
                    self.pos += 1;
                }
                let exp_digits_start = self.pos;
                while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
                if self.pos == exp_digits_start {
                    self.push_error(
                        ErrorKind::Lex,
                        Span::new(start as u32, self.pos as u32),
                        "expected exponent digits in real literal",
                    );
                    self.push(TokenKind::RealLit(0.0), start);
                    return;
                }
            }
            let raw = &self.source[start..self.pos];
            match raw.parse::<f64>() {
                Ok(v) if v.is_finite() => self.push(TokenKind::RealLit(v), start),
                _ => {
                    self.push_error(
                        ErrorKind::Lex,
                        Span::new(start as u32, self.pos as u32),
                        "real literal out of range",
                    );
                    self.push(TokenKind::RealLit(0.0), start);
                }
            }
            return;
        }

        while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9' | b'A'..=b'F')) {
            self.pos += 1;
        }

        if self.peek(0) == Some(b'H') {
            let digits = &self.source[start..self.pos];
            self.pos += 1;
            match u128::from_str_radix(digits, 16) {
                Ok(value) => self.push(
                    TokenKind::IntLit {
                        value,
                        radix: IntRadix::Hex,
                    },
                    start,
                ),
                Err(_) => {
                    self.push_error(
                        ErrorKind::Lex,
                        Span::new(start as u32, self.pos as u32),
                        "hexadecimal integer literal out of range",
                    );
                    self.push(
                        TokenKind::IntLit {
                            value: 0,
                            radix: IntRadix::Hex,
                        },
                        start,
                    );
                }
            }
        } else if self.pos > start + 1 && self.bytes[self.pos - 1] == b'B' {
            let digits = &self.source[start..self.pos - 1];
            if !digits.bytes().all(|b| matches!(b, b'0'..=b'7')) {
                self.push_error(
                    ErrorKind::Lex,
                    Span::new(start as u32, self.pos as u32),
                    "invalid digit in octal integer literal",
                );
                self.push(
                    TokenKind::IntLit {
                        value: 0,
                        radix: IntRadix::Octal,
                    },
                    start,
                );
            } else {
                match u128::from_str_radix(digits, 8) {
                    Ok(value) => self.push(
                        TokenKind::IntLit {
                            value,
                            radix: IntRadix::Octal,
                        },
                        start,
                    ),
                    Err(_) => {
                        self.push_error(
                            ErrorKind::Lex,
                            Span::new(start as u32, self.pos as u32),
                            "octal integer literal out of range",
                        );
                        self.push(
                            TokenKind::IntLit {
                                value: 0,
                                radix: IntRadix::Octal,
                            },
                            start,
                        );
                    }
                }
            }
        } else if self.pos > start + 1 && self.bytes[self.pos - 1] == b'C' {
            let digits = &self.source[start..self.pos - 1];
            if !digits.bytes().all(|b| matches!(b, b'0'..=b'7')) {
                self.push_error(
                    ErrorKind::Lex,
                    Span::new(start as u32, self.pos as u32),
                    "invalid digit in octal character literal",
                );
                self.push(TokenKind::CharLit(0), start);
            } else {
                match u32::from_str_radix(digits, 8) {
                    Ok(value) => self.push(TokenKind::CharLit(value), start),
                    Err(_) => {
                        self.push_error(
                            ErrorKind::Lex,
                            Span::new(start as u32, self.pos as u32),
                            "character literal out of range",
                        );
                        self.push(TokenKind::CharLit(0), start);
                    }
                }
            }
        } else if self.pos == dec_end {
            let digits = &self.source[start..self.pos];
            match digits.parse::<u128>() {
                Ok(value) => self.push(
                    TokenKind::IntLit {
                        value,
                        radix: IntRadix::Decimal,
                    },
                    start,
                ),
                Err(_) => {
                    self.push_error(
                        ErrorKind::Lex,
                        Span::new(start as u32, self.pos as u32),
                        "decimal integer literal out of range",
                    );
                    self.push(
                        TokenKind::IntLit {
                            value: 0,
                            radix: IntRadix::Decimal,
                        },
                        start,
                    );
                }
            }
        } else {
            self.push_error(
                ErrorKind::Lex,
                Span::new(start as u32, self.pos as u32),
                "invalid integer literal (hexadecimal literal must end with 'H')",
            );
            self.push(
                TokenKind::IntLit {
                    value: 0,
                    radix: IntRadix::Decimal,
                },
                start,
            );
        }
    }

    fn scan_string(&mut self, quote: u8, kind: QuoteKind) {
        let start = self.pos;
        self.pos += 1;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == quote {
                self.pos += 1;
                self.push(TokenKind::StringLit(kind), start);
                return;
            }
            if b == b'\n' || b == b'\r' {
                break;
            }
            self.pos += 1;
        }
        self.push_error(
            ErrorKind::Lex,
            Span::new(start as u32, self.pos as u32),
            "unterminated string literal",
        );
        self.push(TokenKind::StringLit(kind), start);
    }

    fn scan_comment(&mut self) {
        let start = self.pos;
        self.pos += 2;
        let mut depth: u32 = 1;
        while self.pos < self.bytes.len() && depth > 0 {
            if self.bytes[self.pos] == b'(' && self.peek(1) == Some(b'*') {
                depth += 1;
                self.pos += 2;
            } else if self.bytes[self.pos] == b'*' && self.peek(1) == Some(b')') {
                depth -= 1;
                self.pos += 2;
            } else {
                self.pos += 1;
            }
        }
        if depth > 0 {
            self.push_error(
                ErrorKind::Lex,
                Span::new(start as u32, self.pos as u32),
                "unterminated comment",
            );
        }
    }

    fn scan_pragma(&mut self) {
        let start = self.pos;
        self.pos += 2;
        let body_start = self.pos;
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'*' && self.peek(1) == Some(b'>') {
                let body_end = self.pos;
                self.pos += 2;
                self.pragmas.push(Pragma {
                    text: String::from(&self.source[body_start..body_end]),
                    span: Span::new(start as u32, self.pos as u32),
                });
                return;
            }
            self.pos += 1;
        }
        self.push_error(
            ErrorKind::Lex,
            Span::new(start as u32, self.pos as u32),
            "unterminated pragma",
        );
    }
}
