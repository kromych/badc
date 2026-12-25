use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::diag::{ErrorKind, ParseError};
use super::span::Span;
use super::token::{Dialect, IntRadix, Pragma, QuoteKind, Token, TokenKind};
use crate::badc_codegen::Target;

const MAX_LEX_ERRORS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
enum PragmaVal {
    Undef,
    Bool(bool),
    Int(i64),
    Str(String),
}

impl PragmaVal {
    fn as_bool(&self) -> bool {
        match self {
            PragmaVal::Undef => false,
            PragmaVal::Bool(b) => *b,
            PragmaVal::Int(n) => *n != 0,
            PragmaVal::Str(s) => !s.is_empty(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CondFrame {
    parent_active: bool,
    branch_taken: bool,
    active: bool,
    seen_else: bool,
    open_span: Span,
}

#[derive(Debug, Clone)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub pragmas: Vec<Pragma>,
    pub errors: Vec<ParseError>,
}

pub fn lex(source: &(impl AsRef<[u8]> + ?Sized), dialect: Dialect) -> LexOutput {
    lex_with_defines_and_undefines(source, dialect, &[], &[])
}

pub fn lex_with_defines(
    source: &(impl AsRef<[u8]> + ?Sized),
    dialect: Dialect,
    defines: &[(String, String)],
) -> LexOutput {
    lex_with_defines_and_undefines(source, dialect, defines, &[])
}

pub fn lex_with_defines_and_undefines(
    source: &(impl AsRef<[u8]> + ?Sized),
    dialect: Dialect,
    defines: &[(String, String)],
    undefines: &[String],
) -> LexOutput {
    lex_for_target(source, dialect, None, defines, undefines)
}

/// [`lex_with_defines_and_undefines`], with the pragma symbols that name
/// `target` ([`target_symbols`]) defined before `defines`. The source is
/// bytes: a string literal holds the bytes between its quotes.
pub fn lex_for_target(
    source: &(impl AsRef<[u8]> + ?Sized),
    dialect: Dialect,
    target: Option<Target>,
    defines: &[(String, String)],
    undefines: &[String],
) -> LexOutput {
    let source = source.as_ref();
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

    let mut pragma_env = BTreeMap::new();
    pragma_env.insert(String::from("BADC"), PragmaVal::Bool(true));
    pragma_env.insert(String::from("ISO"), PragmaVal::Bool(dialect.iso()));
    pragma_env.insert(String::from("M2ISO"), PragmaVal::Bool(dialect.iso()));
    pragma_env.insert(String::from("PIM"), PragmaVal::Bool(dialect.pim()));
    for (name, val) in target.map(target_symbols).into_iter().flatten() {
        pragma_env.insert(String::from(name), val);
    }
    for (k, v) in defines {
        let val = if v.is_empty() || v.eq_ignore_ascii_case("TRUE") {
            PragmaVal::Bool(true)
        } else if v.eq_ignore_ascii_case("FALSE") {
            PragmaVal::Bool(false)
        } else if let Ok(n) = v.parse::<i64>() {
            PragmaVal::Int(n)
        } else {
            PragmaVal::Str(v.clone())
        };
        pragma_env.insert(k.clone(), val);
    }
    for name in undefines {
        pragma_env.remove(name);
    }

    let mut lexer = Lexer {
        bytes: source,
        // A UTF-8 byte order mark marks the encoding, not a token.
        pos: if source.starts_with(b"\xEF\xBB\xBF") {
            3
        } else {
            0
        },
        dialect,
        tokens: Vec::new(),
        pragmas: Vec::new(),
        errors: Vec::new(),
        cond_stack: Vec::new(),
        pragma_env,
        declaration_pragma: None,
    };
    lexer.run();
    LexOutput {
        tokens: lexer.tokens,
        pragmas: lexer.pragmas,
        errors: lexer.errors,
    }
}

/// The equations XDS sets for the target platform: `TARGET_CPU`,
/// `TARGET_OS`, `TARGET_FAMILY` (`UNIX`, `WIN32`), `TARGET_BIGENDIAN` and
/// `ENV_TARGET`, which badc spells as `--target` does.
fn target_symbols(target: Target) -> [(&'static str, PragmaVal); 5] {
    let (cpu, os, family) = match target {
        Target::LinuxX64 => ("X86_64", "LINUX", "UNIX"),
        Target::LinuxAarch64 => ("AARCH64", "LINUX", "UNIX"),
        Target::MacOSAarch64 => ("AARCH64", "MACOS", "UNIX"),
        Target::WindowsX64 => ("X86_64", "WINNT", "WIN32"),
        Target::WindowsAarch64 => ("AARCH64", "WINNT", "WIN32"),
        Target::Wasm32 => ("WASM32", "FREESTANDING", "WASM"),
        Target::Wasm32Wasi => ("WASM32", "WASI", "WASM"),
        Target::Wasm64 => ("WASM64", "FREESTANDING", "WASM"),
        Target::Wasm64Wasi => ("WASM64", "WASI", "WASM"),
    };
    let text = |s: &str| PragmaVal::Str(String::from(s));
    [
        ("TARGET_CPU", text(cpu)),
        ("TARGET_OS", text(os)),
        ("TARGET_FAMILY", text(family)),
        (
            "TARGET_BIGENDIAN",
            PragmaVal::Bool(!target.is_little_endian()),
        ),
        ("ENV_TARGET", text(target.id_str())),
    ]
}

struct Lexer<'a> {
    bytes: &'a [u8],
    pos: usize,
    dialect: Dialect,
    tokens: Vec<Token>,
    pragmas: Vec<Pragma>,
    errors: Vec<ParseError>,
    cond_stack: Vec<CondFrame>,
    pragma_env: BTreeMap<String, PragmaVal>,
    /// Where the open declaration pragma, read as tokens, starts.
    declaration_pragma: Option<usize>,
}

impl<'a> Lexer<'a> {
    /// The text of the ASCII token at `start..end`.
    fn text(&self, start: usize, end: usize) -> &'a str {
        core::str::from_utf8(&self.bytes[start..end]).unwrap_or("")
    }

    fn is_active(&self) -> bool {
        self.cond_stack.last().is_none_or(|f| f.active)
    }

    fn run(&mut self) {
        while self.pos < self.bytes.len() {
            if !self.is_active() {
                self.skip_inactive();
                continue;
            }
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
                // PIM's identifiers are letters and digits; an underscore is
                // read in both dialects, as GNU Modula-2 reads it.
                b'A'..=b'Z' | b'a'..=b'z' | b'_' => self.scan_ident(),
                b'0'..=b'9' => self.scan_number(),
                b'\'' => self.scan_string(b'\'', QuoteKind::Single),
                b'"' => self.scan_string(b'"', QuoteKind::Double),
                b'(' => match self.peek(1) {
                    Some(b'*') => self.scan_comment(),
                    Some(b':') if self.dialect.iso() => {
                        self.pos += 2;
                        self.push(TokenKind::LBracket, start);
                    }
                    Some(b'!') if self.dialect.iso() => {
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
                b'*' if self.declaration_pragma.is_some() && self.peek(1) == Some(b'>') => {
                    self.pos += 2;
                    self.declaration_pragma = None;
                    self.push(TokenKind::PragmaEnd, start);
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
                    Some(b')') if self.dialect.iso() => {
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
                    // `<*` opens a pragma in both dialects, as GNU Modula-2
                    // reads it; no PIM expression has `<` before `*`.
                    Some(b'*') => self.scan_pragma(),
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
                    if self.dialect.iso() {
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
                    if self.dialect.iso() {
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
                    let chunk = self.bytes[self.pos..].utf8_chunks().next();
                    let msg = match chunk.and_then(|c| c.valid().chars().next()) {
                        Some(ch) => {
                            self.pos += ch.len_utf8();
                            format!("unexpected character {ch:?}")
                        }
                        None => {
                            self.pos += 1;
                            format!("unexpected byte 0x{:02X}", self.bytes[start])
                        }
                    };
                    self.push_error(
                        ErrorKind::Lex,
                        Span::new(start as u32, self.pos as u32),
                        msg,
                    );
                }
            }
        }
        while let Some(frame) = self.cond_stack.pop() {
            self.push_error(
                ErrorKind::Lex,
                frame.open_span,
                "unterminated conditional pragma '<* IF ... *>'",
            );
        }
        if let Some(start) = self.declaration_pragma {
            let span = Span::new(start as u32, self.bytes.len() as u32);
            self.push_error(ErrorKind::Lex, span, "unterminated pragma");
        }
        let eof = self.bytes.len() as u32;
        self.tokens
            .push(Token::new(TokenKind::Eof, Span::new(eof, eof)));
    }

    fn skip_inactive(&mut self) {
        while self.pos < self.bytes.len() && !self.is_active() {
            let b = self.bytes[self.pos];
            if b == 0x1A {
                self.pos = self.bytes.len();
                return;
            }
            if b == b'(' && self.peek(1) == Some(b'*') {
                self.scan_comment();
            } else if b == b'<' && self.peek(1) == Some(b'*') {
                self.scan_pragma();
            } else if b == b'\'' || b == b'"' {
                let q = b;
                self.pos += 1;
                while let Some(&c) = self.bytes.get(self.pos) {
                    self.pos += 1;
                    if c == q || c == b'\n' || c == b'\r' {
                        break;
                    }
                }
            } else {
                self.pos += 1;
            }
        }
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
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = self.text(start, self.pos);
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
                    self.push(
                        TokenKind::RealLit(crate::badc_codegen::softfloat::F128::ZERO),
                        start,
                    );
                    return;
                }
            }
            let raw = self.text(start, self.pos);
            // Keep all digits the widest target can represent until the
            // expression receives its real type.
            use crate::badc_codegen::softfloat::{F128, Format};
            match F128::from_decimal(raw, Format::F128) {
                Some(v) if v.is_finite() => self.push(TokenKind::RealLit(v), start),
                _ => {
                    self.push_error(
                        ErrorKind::Lex,
                        Span::new(start as u32, self.pos as u32),
                        "real literal out of range",
                    );
                    self.push(
                        TokenKind::RealLit(crate::badc_codegen::softfloat::F128::ZERO),
                        start,
                    );
                }
            }
            return;
        }

        while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9' | b'A'..=b'F')) {
            self.pos += 1;
        }

        // Lowercase hexadecimal digits are an extension; ISO 10514-1 spells them
        // in capitals
        // and/or a lowercase `h` suffix (e.g. `0Dh`, `04ffh`, `0FFFFFFFFh`)
        // when followed by a non-identifier character.
        let lower_hex_end = if self.peek(0) != Some(b'H') {
            let mut j = self.pos;
            while matches!(
                self.bytes.get(j),
                Some(b'0'..=b'9' | b'A'..=b'F' | b'a'..=b'f')
            ) {
                j += 1;
            }
            if matches!(self.bytes.get(j), Some(b'H' | b'h'))
                && !matches!(
                    self.bytes.get(j + 1),
                    Some(b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'_')
                )
            {
                Some(j)
            } else {
                None
            }
        } else {
            None
        };

        if let Some(hex_end) = lower_hex_end {
            self.pos = hex_end;
        }

        if matches!(self.peek(0), Some(b'H')) || lower_hex_end.is_some() {
            let digits = self.text(start, self.pos);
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
            let digits = self.text(start, self.pos - 1);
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
            let digits = self.text(start, self.pos - 1);
            if !digits.bytes().all(|b| matches!(b, b'0'..=b'7')) {
                self.push_error(
                    ErrorKind::Lex,
                    Span::new(start as u32, self.pos as u32),
                    "invalid digit in octal character literal",
                );
                self.push(TokenKind::CharLit(0), start);
            } else {
                match u32::from_str_radix(digits, 8) {
                    Ok(value) if value <= 255 => self.push(TokenKind::CharLit(value), start),
                    _ => {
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
            let digits = self.text(start, self.pos);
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
            return;
        }
        // ACK's `(*$Foreign*)`, which the parser evaluates before a definition module.
        let body = &self.bytes[start + 2..self.pos - 2];
        let rest = body.strip_prefix(b"$Foreign");
        if self.dialect == Dialect::Pim
            && self.is_active()
            && rest.is_some_and(|r| r.first().is_none_or(u8::is_ascii_whitespace))
        {
            self.pragmas.push(Pragma {
                text: String::from_utf8_lossy(body).trim().into(),
                span: Span::new(start as u32, self.pos as u32),
                evaluated: false,
            });
        }
    }

    fn scan_pragma(&mut self) {
        let start = self.pos;
        self.pos += 2;
        let body_start = self.pos;
        if self.is_active()
            && self.declaration_pragma.is_none()
            && lists_decl_attribute(&self.bytes[body_start..], self.dialect)
        {
            self.declaration_pragma = Some(start);
            self.push(TokenKind::PragmaOpen, start);
            return;
        }
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' || b == b'\'' {
                let q = b;
                self.pos += 1;
                while self.pos < self.bytes.len()
                    && self.bytes[self.pos] != q
                    && self.bytes[self.pos] != b'\n'
                    && self.bytes[self.pos] != b'\r'
                {
                    self.pos += 1;
                }
                if self.pos < self.bytes.len() && self.bytes[self.pos] == q {
                    self.pos += 1;
                }
                continue;
            }
            if b == b'*' && self.peek(1) == Some(b'>') {
                let body_end = self.pos;
                self.pos += 2;
                let span = Span::new(start as u32, self.pos as u32);
                let body = String::from_utf8_lossy(&self.bytes[body_start..body_end]);
                let was_active = self.is_active();
                let directive = self.handle_pragma_directive(&body, span);
                if was_active || directive == Directive::Conditional {
                    self.pragmas.push(Pragma {
                        text: body.into_owned(),
                        span,
                        evaluated: directive != Directive::Other,
                    });
                }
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

    fn handle_pragma_directive(&mut self, body: &str, span: Span) -> Directive {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            return Directive::Other;
        }
        let mut p = PragmaParser::new(trimmed, &self.pragma_env);
        let Some(first) = p.peek_word() else {
            // `<* +FLAG *>` / `<* -FLAG *>`.
            let flag = (trimmed.strip_prefix('+').map(|r| (r.trim(), true)))
                .or_else(|| trimmed.strip_prefix('-').map(|r| (r.trim(), false)))
                .filter(|&(name, _)| is_pragma_ident(name));
            let Some((name, on)) = flag else {
                return Directive::Other;
            };
            if self.is_active() {
                self.pragma_env
                    .insert(String::from(name), PragmaVal::Bool(on));
            }
            return Directive::Evaluated;
        };

        if first.eq_ignore_ascii_case("IF") {
            p.consume_word();
            let parent_active = self.is_active();
            let cond = if parent_active {
                p.parse_expr().as_bool()
            } else {
                false
            };
            let hit_limit = p.hit_limit;
            if hit_limit {
                self.push_error(
                    ErrorKind::Limit,
                    span,
                    "pragma expression nesting limit exceeded",
                );
            }
            self.cond_stack.push(CondFrame {
                parent_active,
                branch_taken: cond,
                active: parent_active && cond,
                seen_else: false,
                open_span: span,
            });
            return Directive::Conditional;
        }
        if first.eq_ignore_ascii_case("ELSIF") {
            p.consume_word();
            let Some(top) = self.cond_stack.last_mut() else {
                self.push_error(
                    ErrorKind::Lex,
                    span,
                    "unexpected '<* ELSIF ... *>' without matching '<* IF *>'",
                );
                return Directive::Conditional;
            };
            if top.seen_else {
                top.active = false;
                self.push_error(
                    ErrorKind::Lex,
                    span,
                    "unexpected '<* ELSIF ... *>' after '<* ELSE *>'",
                );
                return Directive::Conditional;
            }
            let cond = if top.parent_active && !top.branch_taken {
                p.parse_expr().as_bool()
            } else {
                false
            };
            let hit_limit = p.hit_limit;
            top.active = top.parent_active && !top.branch_taken && cond;
            if top.active {
                top.branch_taken = true;
            }
            if hit_limit {
                self.push_error(
                    ErrorKind::Limit,
                    span,
                    "pragma expression nesting limit exceeded",
                );
            }
            return Directive::Conditional;
        }
        if first.eq_ignore_ascii_case("ELSE") {
            let Some(top) = self.cond_stack.last_mut() else {
                self.push_error(
                    ErrorKind::Lex,
                    span,
                    "unexpected '<* ELSE *>' without matching '<* IF *>'",
                );
                return Directive::Conditional;
            };
            if top.seen_else {
                top.active = false;
                self.push_error(ErrorKind::Lex, span, "duplicate '<* ELSE *>' pragma");
                return Directive::Conditional;
            }
            top.seen_else = true;
            top.active = top.parent_active && !top.branch_taken;
            if top.active {
                top.branch_taken = true;
            }
            return Directive::Conditional;
        }
        if first.eq_ignore_ascii_case("END") {
            if self.cond_stack.pop().is_none() {
                self.push_error(
                    ErrorKind::Lex,
                    span,
                    "unexpected '<* END *>' without matching '<* IF *>'",
                );
            }
            return Directive::Conditional;
        }

        if self.is_active() {
            // Support `<* DEFINE NAME = expr *>`, `<* SET NAME = expr *>`,
            // `<* NAME = expr *>`, and `<* NAME := expr *>`.
            if first.eq_ignore_ascii_case("DEFINE") || first.eq_ignore_ascii_case("SET") {
                p.consume_word();
                if let Some(name) = p.consume_word() {
                    let name = String::from(name);
                    if p.eat_str(":=") || p.eat_str("=") {
                        let val = p.parse_expr();
                        let hit_limit = p.hit_limit;
                        self.pragma_env.insert(name, val);
                        if hit_limit {
                            self.push_error(
                                ErrorKind::Limit,
                                span,
                                "pragma expression nesting limit exceeded",
                            );
                        }
                    } else {
                        self.pragma_env.insert(name, PragmaVal::Bool(true));
                    }
                }
                return Directive::Evaluated;
            } else {
                let name = String::from(p.consume_word().unwrap_or(""));
                if !name.is_empty() && (p.eat_str(":=") || p.eat_str("=")) {
                    let val = p.parse_expr();
                    let hit_limit = p.hit_limit;
                    if val != PragmaVal::Undef {
                        self.pragma_env.insert(name, val);
                    }
                    if hit_limit {
                        self.push_error(
                            ErrorKind::Limit,
                            span,
                            "pragma expression nesting limit exceeded",
                        );
                    }
                    return Directive::Evaluated;
                }
            }
        }
        Directive::Other
    }
}

/// What the lexer did with a pragma: `IF` to `END`, a definition, option or
/// equation it evaluated, or neither.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Directive {
    Conditional,
    Evaluated,
    Other,
}

/// A declaration attribute needs its position in the token stream.
fn lists_decl_attribute(rest: &[u8], dialect: Dialect) -> bool {
    let Some(end) = rest.windows(2).position(|w| w == b"*>") else {
        return false;
    };
    let body = &rest[..end];
    let mut depth = 0usize;
    let mut item = true;
    for (i, &b) in body.iter().enumerate() {
        if item && !b.is_ascii_whitespace() {
            item = false;
            let word = body[i..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_');
            let name = &body[i..i + word.count()];
            if name == b"bytealignment"
                || (dialect.gm2() && matches!(name, b"noreturn" | b"unused"))
            {
                return true;
            }
        }
        match b {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => item = true,
            _ => {}
        }
    }
    false
}

fn is_pragma_ident(s: &str) -> bool {
    let mut chars = s.bytes();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == b'_')
        && chars.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

struct PragmaParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
    hit_limit: bool,
    env: &'a BTreeMap<String, PragmaVal>,
}

impl<'a> PragmaParser<'a> {
    const MAX_DEPTH: usize = 64;

    fn new(src: &'a str, env: &'a BTreeMap<String, PragmaVal>) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            depth: 0,
            hit_limit: false,
            env,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek_word(&mut self) -> Option<&'a str> {
        self.skip_ws();
        let start = self.pos;
        let &first = self.bytes.get(start)?;
        if !(first.is_ascii_alphabetic() || first == b'_') {
            return None;
        }
        let mut end = start + 1;
        while let Some(&b) = self.bytes.get(end) {
            if b.is_ascii_alphanumeric() || b == b'_' {
                end += 1;
            } else {
                break;
            }
        }
        Some(&self.src[start..end])
    }

    fn consume_word(&mut self) -> Option<&'a str> {
        let w = self.peek_word()?;
        self.pos += w.len();
        Some(w)
    }

    fn eat_word_ci(&mut self, kw: &str) -> bool {
        if let Some(w) = self.peek_word()
            && w.eq_ignore_ascii_case(kw)
        {
            self.pos += w.len();
            true
        } else {
            false
        }
    }

    fn eat_str(&mut self, s: &str) -> bool {
        self.skip_ws();
        if self.src[self.pos..].starts_with(s) {
            self.pos += s.len();
            true
        } else {
            false
        }
    }

    fn parse_expr(&mut self) -> PragmaVal {
        let mut lhs = self.parse_and();
        while self.eat_word_ci("OR") {
            let rhs = self.parse_and();
            lhs = PragmaVal::Bool(lhs.as_bool() || rhs.as_bool());
        }
        lhs
    }

    fn parse_and(&mut self) -> PragmaVal {
        let mut lhs = self.parse_not();
        while self.eat_word_ci("AND") || self.eat_str("&") {
            let rhs = self.parse_not();
            lhs = PragmaVal::Bool(lhs.as_bool() && rhs.as_bool());
        }
        lhs
    }

    fn parse_not(&mut self) -> PragmaVal {
        if let Some(v) = self.parse_negation(Self::parse_not) {
            return v;
        }
        self.parse_cmp()
    }

    /// `NOT x` / `~x`, `x` read by `operand`; `None` without the operator.
    fn parse_negation(&mut self, operand: fn(&mut Self) -> PragmaVal) -> Option<PragmaVal> {
        if !(self.eat_word_ci("NOT") || self.eat_str("~")) {
            return None;
        }
        if self.depth >= Self::MAX_DEPTH {
            self.hit_limit = true;
            return Some(PragmaVal::Bool(false));
        }
        self.depth += 1;
        let v = operand(self);
        self.depth -= 1;
        Some(PragmaVal::Bool(!v.as_bool()))
    }

    /// A relation's right operand: a primary, negated or not. A relation is
    /// not one, so `a = b = c` does not chain.
    fn parse_relation_operand(&mut self) -> PragmaVal {
        match self.parse_negation(Self::parse_relation_operand) {
            Some(v) => v,
            None => self.parse_primary(),
        }
    }

    fn parse_cmp(&mut self) -> PragmaVal {
        let lhs = self.parse_primary();
        let op = if self.eat_str("<=") {
            Some("<=")
        } else if self.eat_str(">=") {
            Some(">=")
        } else if self.eat_str("<>") || self.eat_str("#") {
            Some("#")
        } else if self.eat_str("=") {
            Some("=")
        } else if self.eat_str("<") {
            Some("<")
        } else if self.eat_str(">") {
            Some(">")
        } else {
            None
        };
        let Some(op) = op else {
            return lhs;
        };
        let rhs = self.parse_relation_operand();
        let res = match (&lhs, &rhs) {
            (PragmaVal::Int(a), PragmaVal::Int(b)) => match op {
                "=" => a == b,
                "#" => a != b,
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                ">=" => a >= b,
                _ => false,
            },
            (PragmaVal::Str(a), PragmaVal::Str(b)) => match op {
                "=" => a == b,
                "#" => a != b,
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                ">=" => a >= b,
                _ => false,
            },
            (PragmaVal::Bool(a), PragmaVal::Bool(b)) => match op {
                "=" => a == b,
                "#" => a != b,
                _ => false,
            },
            (PragmaVal::Undef, PragmaVal::Undef) => op == "=",
            _ => op == "#",
        };
        PragmaVal::Bool(res)
    }

    fn parse_primary(&mut self) -> PragmaVal {
        self.skip_ws();
        if self.eat_str("(") {
            if self.depth >= Self::MAX_DEPTH {
                self.hit_limit = true;
                return PragmaVal::Undef;
            }
            self.depth += 1;
            let v = self.parse_expr();
            self.depth -= 1;
            self.eat_str(")");
            return v;
        }
        if let Some(&q @ (b'"' | b'\'')) = self.bytes.get(self.pos) {
            self.pos += 1;
            let start = self.pos;
            while let Some(&b) = self.bytes.get(self.pos) {
                if b == q {
                    let s = &self.src[start..self.pos];
                    self.pos += 1;
                    return PragmaVal::Str(String::from(s));
                }
                self.pos += 1;
            }
            return PragmaVal::Str(String::from(&self.src[start..self.pos]));
        }
        let saved = self.pos;
        let neg = self.eat_str("-");
        if matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
            let start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            let num_slice = if neg {
                &self.src[saved..self.pos]
            } else {
                &self.src[start..self.pos]
            };
            let n = num_slice.parse::<i64>().unwrap_or(0);
            return PragmaVal::Int(n);
        }
        if neg {
            self.pos = saved;
            return PragmaVal::Undef;
        }
        if let Some(w) = self.consume_word() {
            if w.eq_ignore_ascii_case("TRUE") {
                return PragmaVal::Bool(true);
            }
            if w.eq_ignore_ascii_case("FALSE") {
                return PragmaVal::Bool(false);
            }
            if w.eq_ignore_ascii_case("DEFINED") {
                let has_paren = self.eat_str("(");
                let name = self.consume_word().unwrap_or("");
                if has_paren {
                    self.eat_str(")");
                }
                return PragmaVal::Bool(
                    self.env
                        .get(name)
                        .is_some_and(|v| !matches!(v, PragmaVal::Undef)),
                );
            }
            if w.eq_ignore_ascii_case("THEN") {
                return PragmaVal::Undef;
            }
            return self.env.get(w).cloned().unwrap_or(PragmaVal::Undef);
        }
        PragmaVal::Undef
    }
}
