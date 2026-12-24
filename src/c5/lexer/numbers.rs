//! Numeric literal scanning, suffixes, and conversion to target floating-point formats.

use alloc::format;
use alloc::string::String;

use super::{C5Error, Code, Dollar, Lexer, Tok, Token, ident, ms_sized_suffix};

impl Lexer {
    /// Parse the rest of a C99 6.4.4.2 hexadecimal floating
    /// constant. The integer hex digits occupy `[mant_start,
    /// self.pos)`; `self.pos` points at the `.` or the binary-
    /// exponent letter `p`/`P`. Consumes the optional fractional
    /// digits, the mandatory `p`/`P`, optionally signed, decimal exponent, and an
    /// optional `f`/`F`/`l`/`L` suffix, returning the value as f64.
    fn lex_hex_float(&mut self, mant_start: usize) -> Result<f64, C5Error> {
        let int_end = self.pos;
        let mut frac_start = self.pos;
        if self.pos < self.src.len() && self.src[self.pos] == b'.' {
            self.pos += 1;
            frac_start = self.pos;
            while self.pos < self.src.len() && self.src[self.pos].is_ascii_hexdigit() {
                self.pos += 1;
            }
        }
        let frac_end = self.pos;
        if self.pos >= self.src.len() || (self.src[self.pos] != b'p' && self.src[self.pos] != b'P')
        {
            return Err(C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                "hexadecimal floating constant requires a binary exponent (`p`)",
            ));
        }
        self.pos += 1;
        let exp_neg = if self.pos < self.src.len()
            && (self.src[self.pos] == b'+' || self.src[self.pos] == b'-')
        {
            let neg = self.src[self.pos] == b'-';
            self.pos += 1;
            neg
        } else {
            false
        };
        let exp_start = self.pos;
        let mut exp: i64 = 0;
        while self.pos < self.src.len() && self.src[self.pos].is_ascii_digit() {
            exp = exp
                .saturating_mul(10)
                .saturating_add(i64::from(self.src[self.pos] - b'0'));
            self.pos += 1;
        }
        if self.pos == exp_start {
            return Err(C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                "binary exponent has no digits",
            ));
        }
        let exp = if exp_neg { -exp } else { exp };
        // C99 6.4.4.2p4: `f`/`F` types the constant `float`, `l`/`L`
        // `long double`. A float value is rounded to single precision
        // below.
        if self.pos < self.src.len() && matches!(self.src[self.pos], b'f' | b'F' | b'l' | b'L') {
            self.float_suffix_f32 = matches!(self.src[self.pos], b'f' | b'F');
            self.float_suffix_long = !self.float_suffix_f32;
            self.pos += 1;
        }
        // An `f`-suffixed constant is a value of type float (C99
        // 6.4.4.2p4-5), rounded to single precision once.
        let int = &self.src[mant_start..int_end];
        let frac = &self.src[frac_start..frac_end];
        if self.float_suffix_long {
            let fmt = self.long_double.format();
            self.ld_image =
                crate::badc_codegen::softfloat::F128::from_hex(int, frac, exp, fmt).image(fmt);
        }
        Ok(crate::badc_codegen::softfp::hex_float(
            int,
            frac,
            exp,
            self.float_suffix_f32,
        ))
    }

    /// Consume the C99 6.4.4.1 integer suffix (`u`/`U` and one or two
    /// `l`/`L` in any combination) and record it in the suffix fields
    /// the expression parser types the literal from, then set `ival` to
    /// `val`. Shared by every integer base so no base drops the suffix.
    ///
    /// Where `ms_int_suffixes` holds, `[u]i8`, `[u]i16`, `[u]i32` and
    /// `[u]i64` in place of the `l`s fix the width (MSVC's sized
    /// suffixes): the value
    /// must fit the width's bits and is read at the signedness the `u`
    /// gives, so `0x80000000i32` is negative.
    fn lex_int_suffix(&mut self, val: i64) -> Result<(), C5Error> {
        let mut l_count: u8 = 0;
        let mut u_seen = false;
        while self.pos < self.src.len() && matches!(self.src[self.pos], b'u' | b'U' | b'l' | b'L') {
            match self.src[self.pos] {
                b'l' | b'L' => l_count = l_count.saturating_add(1),
                _ => u_seen = true,
            }
            self.pos += 1;
        }
        self.int_suffix_long = l_count.min(2);
        self.int_suffix_unsigned = u_seen;
        self.ival = val;
        let Some((width, len)) = self.ms_int_width(self.pos).filter(|_| l_count == 0) else {
            return Ok(());
        };
        let bits = u32::from(width);
        if bits < 64 && (val as u64) >> bits != 0 {
            let suffix = String::from_utf8_lossy(&self.src[self.pos..self.pos + len]);
            return Err(C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                format!("integer constant does not fit the {bits} bits of its `{suffix}` suffix"),
            ));
        }
        self.pos += len;
        self.int_suffix_width = width;
        if !u_seen && bits < 64 {
            self.ival = (val << (64 - bits)) >> (64 - bits);
        }
        Ok(())
    }

    /// [`ms_sized_suffix`] at `at`, where the target takes the suffixes.
    fn ms_int_width(&self, at: usize) -> Option<(u8, usize)> {
        self.ms_int_suffixes
            .then(|| ms_sized_suffix(&self.src[at..]))
            .flatten()
    }

    /// Finalize a numeric constant: a digit/suffix run must not be
    /// immediately followed by an identifier character. `1_000`,
    /// `0x1_0000`, `1.0q` are invalid preprocessing numbers (C99 6.4.8)
    /// and require a diagnostic rather than splitting into a number plus
    /// a stray identifier (which the parser would silently misread as a
    /// new declarator, compiling to a truncated value).
    /// The binary64 bits of the decimal floating constant `lit` (digits,
    /// point and exponent, no suffix). An `f`-suffixed constant has type
    /// `float` (C99 6.4.4.2p4) and is rounded once, from its digits, to
    /// binary32, as `strtof` rounds it (F.5); binary64 holds that value
    /// exactly.
    /// The second value is the `long double` image when the constant is
    /// `l`-suffixed, else 0.
    pub(super) fn decimal_float_bits(&self, lit: &str) -> Result<(i64, u128), C5Error> {
        let bad = |e: core::num::ParseFloatError| {
            C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                format!("malformed float literal `{lit}`: {e}"),
            )
        };
        let f = match self.float_suffix_f32 {
            true => f64::from(lit.parse::<f32>().map_err(bad)?),
            false => lit.parse::<f64>().map_err(bad)?,
        };
        let mut image = 0;
        if self.float_suffix_long {
            let fmt = self.long_double.format();
            let v = crate::badc_codegen::softfloat::F128::from_decimal(lit, fmt);
            image = v
                .unwrap_or(crate::badc_codegen::softfloat::F128::NAN)
                .image(fmt);
        }
        Ok((f.to_bits() as i64, image))
    }

    fn end_number(&self) -> Result<(), C5Error> {
        if self.pos < self.src.len() {
            let c = self.src[self.pos];
            let len = ident::char_len(&self.src, self.pos, Dollar::Ident);
            if len > 0 && !c.is_ascii_digit() {
                let shown = String::from_utf8_lossy(&self.src[self.pos..self.pos + len]);
                return Err(C5Error::at(
                    Code::INVALID_TOKEN,
                    &self.file,
                    self.line,
                    format!("invalid numeric constant: unexpected `{shown}` after the number"),
                ));
            }
        }
        Ok(())
    }

    /// An integer or floating constant whose first digit `c` was just read
    /// (C99 6.4.4.1, 6.4.4.2): its value, base and suffixes.
    pub(super) fn lex_number(&mut self, c: char) -> Result<(), C5Error> {
        let int_start = self.pos - 1;
        let mut val = (c as u8 - b'0') as i64;
        // Octal: a leading `0` followed by an octal digit
        // means the literal is base-8 (C99 6.4.4.1: `0644`
        // is `420`). `0` followed by `x`/`X` is hex; that
        // branch is below. A bare `0` keeps `val == 0`.
        if val == 0 && self.pos < self.src.len() && (b'0'..=b'7').contains(&self.src[self.pos]) {
            // Accumulate via wrapping_mul / wrapping_add so a
            // full 64-bit octal pattern (the spelling of
            // ULLONG_MAX) does not trip debug-build overflow
            // detection; the type picker types it per C99
            // 6.4.4.1 from the wrapped bit pattern.
            while self.pos < self.src.len() && (b'0'..=b'7').contains(&self.src[self.pos]) {
                let digit = (self.src[self.pos] - b'0') as i64;
                val = val.wrapping_mul(8).wrapping_add(digit);
                self.pos += 1;
            }
            self.lex_int_suffix(val)?;
            self.tk = Tok(Token::Num as i64);
            self.int_is_decimal = false;
            return self.end_number();
        }
        if val == 0
            && self.pos < self.src.len()
            && (self.src[self.pos] as char == 'b' || self.src[self.pos] as char == 'B')
        {
            let mark = self.pos;
            self.pos += 1;
            // C23 / GNU C extension: `0b`/`0B` prefixes a binary
            // integer literal. Accumulate via wrapping_mul so a
            // 64-bit pattern (`0b1...64...`) doesn't trip
            // debug-build overflow detection.
            let mut consumed = 0;
            while self.pos < self.src.len() {
                let nc = self.src[self.pos];
                let digit = match nc {
                    b'0' => 0i64,
                    b'1' => 1i64,
                    _ => break,
                };
                val = val.wrapping_mul(2).wrapping_add(digit);
                self.pos += 1;
                consumed += 1;
            }
            if consumed == 0 {
                return Err(C5Error::at(
                    Code::INVALID_TOKEN,
                    &self.file,
                    self.line,
                    format!(
                        "binary literal `0{}` has no digits",
                        char::from(self.src[mark])
                    ),
                ));
            }
            self.lex_int_suffix(val)?;
            self.tk = Tok(Token::Num as i64);
            self.int_is_decimal = false;
            return self.end_number();
        }
        if val == 0
            && self.pos < self.src.len()
            && (self.src[self.pos] as char == 'x' || self.src[self.pos] as char == 'X')
        {
            self.pos += 1;
            let hex_body_start = self.pos;
            // Accumulate via wrapping_mul / wrapping_add so a
            // hex literal that fills the full 64-bit range
            // (e.g. `0xFFFFFFFFFFFFFFFEul`) doesn't trip
            // debug-build overflow detection. The value is
            // stored as i64 but interpreted bit-for-bit;
            // wrap-on-overflow is the right shape for
            // "build a 64-bit pattern digit-by-digit."
            while self.pos < self.src.len() {
                let nc = self.src[self.pos] as char;
                let digit = if nc.is_ascii_digit() {
                    (nc as u8 - b'0') as i64
                } else if ('a'..='f').contains(&nc) {
                    (nc as u8 - b'a' + 10) as i64
                } else if ('A'..='F').contains(&nc) {
                    (nc as u8 - b'A' + 10) as i64
                } else {
                    break;
                };
                val = val.wrapping_mul(16).wrapping_add(digit);
                self.pos += 1;
            }
            // C99 6.4.4.2 hex floating constant: the integer
            // hex digits are followed by a `.` and/or the
            // mandatory binary-exponent part `p`/`P`. Detect
            // either marker here; a plain `0x...` with neither
            // stays an integer constant. A `.` that begins `..`
            // is the ellipsis token, not a fractional part
            // (`case 0x10...0x20:` after macro expansion), so a
            // hex integer immediately followed by `...` stays an
            // integer -- a hex float's `.` never precedes a `.`.
            let next_is_dot = self.pos < self.src.len()
                && self.src[self.pos] == b'.'
                && !(self.pos + 1 < self.src.len() && self.src[self.pos + 1] == b'.');
            let next_is_bexp = self.pos < self.src.len()
                && (self.src[self.pos] == b'p' || self.src[self.pos] == b'P');
            if next_is_dot || next_is_bexp {
                let f = self.lex_hex_float(hex_body_start)?;
                self.ival = f.to_bits() as i64;
                self.tk = Tok(Token::FloatNum as i64);
                return self.end_number();
            }
            // C99 6.4.4.1: at least one hex digit must follow
            // `0x`/`0X`. Checked after the hex-float branch so a
            // digit-less integer part of a hex float (`0x.5p0`)
            // stays valid.
            if self.pos == hex_body_start {
                return Err(C5Error::at(
                    Code::INVALID_TOKEN,
                    &self.file,
                    self.line,
                    "hex literal `0x` has no digits",
                ));
            }
            self.lex_int_suffix(val)?;
            self.tk = Tok(Token::Num as i64);
            self.int_is_decimal = false;
            return self.end_number();
        }

        while self.pos < self.src.len() {
            let nc = self.src[self.pos] as char;
            if !nc.is_ascii_digit() {
                break;
            }
            // Decimal-literal accumulator: wrap around at i64
            // overflow rather than panicking under debug
            // builds. C99 says any integer constant outside
            // the representable range has implementation-
            // defined behavior; it folds to the wrapped value
            // at the chosen type's width.
            val = (val as u64)
                .wrapping_mul(10)
                .wrapping_add((nc as u8 - b'0') as u64) as i64;
            self.pos += 1;
        }

        // Decimal integer suffix: u/U/l/L in any combination
        // (1u, 1L, 1ULL, 1lu, ...). When any suffix letter is
        // present, the literal is unambiguously an integer --
        // no float-suffix `f`/`F` can follow because the
        // standard doesn't allow it on integer literals.
        if self.pos < self.src.len()
            && (matches!(self.src[self.pos], b'u' | b'U' | b'l' | b'L')
                || self.ms_int_width(self.pos).is_some())
        {
            self.lex_int_suffix(val)?;
            self.tk = Tok(Token::Num as i64);
            return self.end_number();
        }

        // Float literal: integer body followed by a `.`,
        // `e`/`E` exponent, or an `f`/`F` suffix turns the
        // whole `[int_start..self.pos]` slice into an `f64`.
        // We don't accept a `.` mid-decimal as a separator
        // for anything else (no `1.foo` field access in c5),
        // so the test is unambiguous.
        let next_is_dot = self.pos < self.src.len() && self.src[self.pos] == b'.';
        let next_is_exp =
            self.pos < self.src.len() && (self.src[self.pos] == b'e' || self.src[self.pos] == b'E');
        let next_is_fsuffix =
            self.pos < self.src.len() && (self.src[self.pos] == b'f' || self.src[self.pos] == b'F');
        if next_is_dot || next_is_exp || next_is_fsuffix {
            if next_is_dot {
                self.pos += 1;
                while self.pos < self.src.len() && (self.src[self.pos] as char).is_ascii_digit() {
                    self.pos += 1;
                }
            }
            if self.pos < self.src.len()
                && (self.src[self.pos] == b'e' || self.src[self.pos] == b'E')
            {
                self.pos += 1;
                if self.pos < self.src.len()
                    && (self.src[self.pos] == b'+' || self.src[self.pos] == b'-')
                {
                    self.pos += 1;
                }
                while self.pos < self.src.len() && (self.src[self.pos] as char).is_ascii_digit() {
                    self.pos += 1;
                }
            }
            let body_end = self.pos;
            if self.pos < self.src.len() && matches!(self.src[self.pos], b'f' | b'F' | b'l' | b'L')
            {
                // Floating-point suffix per C99 6.4.4.2p4:
                // `f`/`F` types the constant `float`, `l`/`L`
                // `long double`.
                self.float_suffix_f32 = matches!(self.src[self.pos], b'f' | b'F');
                self.float_suffix_long = !self.float_suffix_f32;
                self.pos += 1;
            }
            let lit = core::str::from_utf8(&self.src[int_start..body_end]).map_err(|e| {
                C5Error::at(
                    Code::INVALID_TOKEN,
                    &self.file,
                    self.line,
                    format!("float literal not valid utf-8: {e}"),
                )
            })?;
            (self.ival, self.ld_image) = self.decimal_float_bits(lit)?;
            self.tk = Tok(Token::FloatNum as i64);
            return self.end_number();
        }

        self.ival = val;
        self.tk = Tok(Token::Num as i64);
        self.end_number()
    }
}
