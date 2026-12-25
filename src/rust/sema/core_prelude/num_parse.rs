/// Conversions of text to numbers.
mod __num_parse {
    use crate::num::{IntErrorKind, ParseFloatError, ParseIntError};
    use crate::option::Option::{None, Some};
    use crate::result::Result::{self, Err, Ok};
    use crate::str::FromStr;

    macro_rules! integers {
        ($($t:ident)*) => {$(
            impl $t {
                pub const fn from_str_radix(src: &str, radix: u32) -> Result<$t, ParseIntError> {
                    if radix < 2 || radix > 36 {
                        panic!(
                            "from_ascii_bytes_radix: radix must lie in the range `[2, 36]` - found {radix}"
                        );
                    }
                    let is_signed = $t::MIN != 0;
                    let mut is_negative = false;
                    let mut digits = src.as_bytes();
                    match digits {
                        [] => return Err(ParseIntError { kind: IntErrorKind::Empty }),
                        [b'+' | b'-'] => {
                            return Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
                        }
                        [b'+', rest @ ..] => digits = rest,
                        [b'-', rest @ ..] if is_signed => {
                            digits = rest;
                            is_negative = true;
                        }
                        _ => {}
                    }
                    // Each digit needs four bits at most.
                    let max_len = ($t::BITS / 4) as usize - is_signed as usize;
                    let cannot_overflow = radix <= 16 && digits.len() <= max_len;
                    let mut value: $t = 0;
                    while let [c, rest @ ..] = digits {
                        let Some(digit) = (*c as char).to_digit(radix) else {
                            return Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
                        };
                        let digit = digit as $t;
                        let next = if cannot_overflow {
                            let product = value.wrapping_mul(radix as $t);
                            Some(if is_negative { product - digit } else { product + digit })
                        } else {
                            match value.checked_mul(radix as $t) {
                                Some(product) if is_negative => product.checked_sub(digit),
                                Some(product) => product.checked_add(digit),
                                None => None,
                            }
                        };
                        value = match next {
                            Some(value) => value,
                            None if is_negative => {
                                return Err(ParseIntError { kind: IntErrorKind::NegOverflow });
                            }
                            None => return Err(ParseIntError { kind: IntErrorKind::PosOverflow }),
                        };
                        digits = rest;
                    }
                    Ok(value)
                }
            }
            impl FromStr for $t {
                type Err = ParseIntError;
                #[inline]
                fn from_str(src: &str) -> Result<$t, ParseIntError> {
                    $t::from_str_radix(src, 10)
                }
            }
        )*};
    }
    integers!(u8 u16 u32 u64 usize u128 i8 i16 i32 i64 isize i128);

    /// The rest of the text after its leading digits.
    fn after_digits(mut text: &[u8]) -> &[u8] {
        while let [b'0'..=b'9', rest @ ..] = text {
            text = rest;
        }
        text
    }

    /// Whether the text is a decimal number without a sign.
    fn is_decimal(text: &[u8]) -> bool {
        let mut rest = after_digits(text);
        let mut digits = text.len() - rest.len();
        if let [b'.', fraction @ ..] = rest {
            rest = after_digits(fraction);
            digits += fraction.len() - rest.len();
        }
        if let [b'e' | b'E', exponent @ ..] = rest {
            let exponent = match exponent {
                [b'+' | b'-', digits @ ..] => digits,
                _ => exponent,
            };
            rest = after_digits(exponent);
            if rest.len() == exponent.len() {
                return false;
            }
        }
        digits > 0 && rest.is_empty()
    }

    unsafe extern "C" {
        fn strtod(text: *const u8, end: *mut *mut u8) -> f64;
        #[cfg(not(windows))]
        fn strtof(text: *const u8, end: *mut *mut u8) -> f32;
    }
    // TODO: this rounds twice, and the C functions depend on the locale.
    #[cfg(windows)]
    unsafe fn strtof(text: *const u8, end: *mut *mut u8) -> f32 {
        unsafe { strtod(text, end) as f32 }
    }

    macro_rules! floats {
        ($($t:ident $convert:ident)*) => {$(
            impl FromStr for $t {
                type Err = ParseFloatError;
                fn from_str(src: &str) -> Result<$t, ParseFloatError> {
                    let (text, is_negative) = match src.as_bytes() {
                        [b'-', rest @ ..] => (rest, true),
                        [b'+', rest @ ..] => (rest, false),
                        text => (text, false),
                    };
                    let is = |name: &str| text.eq_ignore_ascii_case(name.as_bytes());
                    let value = if is("inf") || is("infinity") {
                        $t::INFINITY
                    } else if is("nan") {
                        $t::NAN
                    } else if is_decimal(text) {
                        let mut c_text = crate::vec::Vec::with_capacity(text.len() + 1);
                        c_text.extend_from_slice(text);
                        c_text.push(0);
                        // SAFETY: the text ends with a null byte.
                        unsafe { $convert(c_text.as_ptr(), crate::ptr::null_mut()) }
                    } else {
                        return Err(ParseFloatError::__for(src));
                    };
                    Ok(if is_negative { -value } else { value })
                }
            }
        )*};
    }
    floats!(f32 strtof f64 strtod);

    impl FromStr for crate::string::String {
        type Err = crate::convert::Infallible;
        #[inline]
        fn from_str(src: &str) -> Result<crate::string::String, crate::convert::Infallible> {
            Ok(crate::string::String::from(src))
        }
    }
}
