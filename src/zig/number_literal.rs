//! A number literal's validation, as `std.zig.number_literal` does it after
//! the tokenizer took the token's bytes, and the messages AstGen gives its
//! failures.

use alloc::format;
use alloc::string::String;

/// What a valid literal is: an integer or a float, in its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Number {
    Int(u32),
    Float(u32),
}

/// Why a literal is invalid, with the offset in it the message points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NumberError {
    LeadingZero,
    DigitAfterBase,
    UpperCaseBase(usize),
    InvalidFloatBase(usize),
    RepeatedUnderscore(usize),
    InvalidUnderscoreAfterSpecial(usize),
    InvalidDigit(usize, u32),
    InvalidDigitExponent(usize),
    DuplicatePeriod,
    DuplicateExponent(usize),
    ExponentAfterUnderscore(usize),
    SpecialAfterUnderscore(usize),
    TrailingSpecial(usize),
    TrailingUnderscore(usize),
    InvalidCharacter(usize),
    InvalidExponentSign(usize),
    PeriodAfterExponent(usize),
}

/// Validate the bytes of a number literal token, which start with a digit.
pub(crate) fn parse(bytes: &[u8]) -> Result<Number, NumberError> {
    use NumberError::*;
    let (mut base, mut i) = (10u32, 0usize);
    if bytes.len() >= 2 && bytes[0] == b'0' {
        match bytes[1] {
            b'b' => (base, i) = (2, 2),
            b'o' => (base, i) = (8, 2),
            b'x' => (base, i) = (16, 2),
            b'B' | b'O' | b'X' => return Err(UpperCaseBase(1)),
            b'.' | b'e' | b'E' => {}
            _ => return Err(LeadingZero),
        }
    }
    if bytes.len() == 2 && base != 10 {
        return Err(DigitAfterBase);
    }
    let (mut underscore, mut period, mut exponent, mut float) = (false, false, false, false);
    let mut special = 0u8;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b'_' => {
                if (i == 2 && base != 10) || special != 0 {
                    return Err(InvalidUnderscoreAfterSpecial(i));
                }
                if underscore {
                    return Err(RepeatedUnderscore(i));
                }
                underscore = true;
                i += 1;
                continue;
            }
            b'e' | b'E' | b'p' | b'P' if base == if matches!(c, b'e' | b'E') { 10 } else { 16 } => {
                if base == 16 && i == 2 {
                    return Err(DigitAfterBase);
                }
                float = true;
                if exponent {
                    return Err(DuplicateExponent(i));
                }
                if underscore {
                    return Err(ExponentAfterUnderscore(i));
                }
                (special, exponent) = (c, true);
                i += 1;
                continue;
            }
            b'.' => {
                if exponent {
                    return Err(PeriodAfterExponent(i));
                }
                float = true;
                if base != 10 && base != 16 {
                    return Err(InvalidFloatBase(1));
                }
                if period {
                    return Err(DuplicatePeriod);
                }
                period = true;
                if underscore {
                    return Err(SpecialAfterUnderscore(i));
                }
                special = c;
                i += 1;
                continue;
            }
            b'+' | b'-' => {
                match special {
                    b'p' | b'P' => {}
                    b'e' | b'E' if base == 10 => {}
                    _ => return Err(InvalidExponentSign(i)),
                }
                special = c;
                i += 1;
                continue;
            }
            _ => {}
        }
        let digit = match c {
            b'0'..=b'9' => u32::from(c - b'0'),
            b'A'..=b'Z' => u32::from(c - b'A') + 10,
            b'a'..=b'z' => u32::from(c - b'a') + 10,
            _ => return Err(InvalidCharacter(i)),
        };
        if digit >= base {
            return Err(InvalidDigit(i, base));
        }
        if exponent && digit >= 10 {
            return Err(InvalidDigitExponent(i));
        }
        (underscore, special) = (false, 0);
        i += 1;
    }
    if underscore {
        return Err(TrailingUnderscore(bytes.len() - 1));
    }
    if special != 0 {
        return Err(TrailingSpecial(bytes.len() - 1));
    }
    Ok(if float {
        Number::Float(base)
    } else {
        Number::Int(base)
    })
}

impl NumberError {
    /// AstGen's message, the offset it points at, and its note.
    pub(crate) fn message(self, bytes: &[u8]) -> (usize, String, Option<&'static str>) {
        use NumberError::*;
        let at = |i: usize| char::from(bytes[i]);
        let text = String::from_utf8_lossy(bytes);
        let base = |b: u32| match b {
            2 => "binary",
            8 => "octal",
            16 => "hex",
            _ => "decimal",
        };
        match self {
            LeadingZero => {
                let note = (!bytes.contains(&b'.')).then_some("use '0o' prefix for octal literals");
                (0, format!("number '{text}' has leading zero"), note)
            }
            DigitAfterBase => (0, "expected a digit after base prefix".into(), None),
            UpperCaseBase(i) => (i, "base prefix must be lowercase".into(), None),
            InvalidFloatBase(i) => (i, "invalid base for float literal".into(), None),
            RepeatedUnderscore(i) => (i, "repeated digit separator".into(), None),
            InvalidUnderscoreAfterSpecial(i) => {
                (i, "expected digit before digit separator".into(), None)
            }
            InvalidDigit(i, b) => (
                i,
                format!("invalid digit '{}' for {} base", at(i), base(b)),
                None,
            ),
            InvalidDigitExponent(i) => (i, format!("invalid digit '{}' in exponent", at(i)), None),
            DuplicatePeriod => (0, "duplicate period".into(), None),
            DuplicateExponent(i) => (i, "duplicate exponent".into(), None),
            ExponentAfterUnderscore(i) => (i, "expected digit before exponent".into(), None),
            SpecialAfterUnderscore(i) => (i, format!("expected digit before '{}'", at(i)), None),
            TrailingSpecial(i) => (i, format!("expected digit after '{}'", at(i - 1)), None),
            TrailingUnderscore(i) => (i, "trailing digit separator".into(), None),
            InvalidCharacter(i) => (i, format!("invalid character '{}'", at(i)), None),
            InvalidExponentSign(i) => {
                let m = format!(
                    "sign '{}' cannot follow digit '{}' in hex base",
                    at(i),
                    at(i - 1)
                );
                (i, m, None)
            }
            PeriodAfterExponent(i) => (i, "unexpected period after exponent".into(), None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NumberError::*;
    use super::*;

    /// std.zig.number_literal's own cases, and one of each failure.
    #[test]
    fn literals_validate_as_zig_std_does() {
        assert_eq!(parse(b"3E2"), Ok(Number::Float(10)));
        assert_eq!(parse(b"0x3E2"), Ok(Number::Int(16)));
        assert_eq!(parse(b"0x3p2"), Ok(Number::Float(16)));
        assert_eq!(parse(b"3E2.5"), Err(PeriodAfterExponent(3)));
        assert_eq!(parse(b"3E.5"), Err(PeriodAfterExponent(2)));
        assert_eq!(parse(b"3E1."), Err(PeriodAfterExponent(3)));
        assert_eq!(parse(b"0o3.1"), Err(InvalidFloatBase(1)));
        assert_eq!(parse(b"0o3e1"), Err(InvalidDigit(3, 8)));
        assert_eq!(parse(b"1_000.5e-3"), Ok(Number::Float(10)));
        assert_eq!(parse(b"0x1.8p+1"), Ok(Number::Float(16)));
        assert_eq!(parse(b"0b1010"), Ok(Number::Int(2)));
        assert_eq!(parse(b"0"), Ok(Number::Int(10)));
        assert_eq!(parse(b"0.5"), Ok(Number::Float(10)));
        assert_eq!(parse(b"0X1F"), Err(UpperCaseBase(1)));
        assert_eq!(parse(b"017"), Err(LeadingZero));
        assert_eq!(parse(b"0x"), Err(DigitAfterBase));
        assert_eq!(parse(b"0xp1"), Err(DigitAfterBase));
        assert_eq!(parse(b"1__0"), Err(RepeatedUnderscore(2)));
        assert_eq!(parse(b"0x_1"), Err(InvalidUnderscoreAfterSpecial(2)));
        assert_eq!(parse(b"12a"), Err(InvalidDigit(2, 10)));
        assert_eq!(parse(b"1e1a"), Err(InvalidDigit(3, 10)));
        assert_eq!(parse(b"0x1pa"), Err(InvalidDigitExponent(4)));
        assert_eq!(parse(b"1e2e3"), Err(DuplicateExponent(3)));
        assert_eq!(parse(b"1_e2"), Err(ExponentAfterUnderscore(2)));
        assert_eq!(parse(b"1_.5"), Err(SpecialAfterUnderscore(2)));
        assert_eq!(parse(b"1e"), Err(TrailingSpecial(1)));
        assert_eq!(parse(b"1_"), Err(TrailingUnderscore(1)));
        assert_eq!(parse(b"0x1e+2"), Err(InvalidExponentSign(4)));
        assert_eq!(parse(b"0b1p1"), Err(InvalidDigit(3, 2)));
        let (at, m, note) = LeadingZero.message(b"017");
        assert_eq!((at, m.as_str()), (0, "number '017' has leading zero"));
        assert_eq!(note, Some("use '0o' prefix for octal literals"));
        let (at, m, _) = InvalidDigit(2, 10).message(b"12a");
        assert_eq!((at, m.as_str()), (2, "invalid digit 'a' for decimal base"));
    }
}
