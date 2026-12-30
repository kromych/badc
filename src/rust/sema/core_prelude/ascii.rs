
pub mod ascii {
    use crate::option::Option;

    /// The methods of these types, from before they had them themselves.
    #[deprecated]
    pub trait AsciiExt {
        type Owned;
        fn is_ascii(&self) -> bool;
        fn to_ascii_uppercase(&self) -> Self::Owned;
        fn to_ascii_lowercase(&self) -> Self::Owned;
        fn eq_ignore_ascii_case(&self, other: &Self) -> bool;
        fn make_ascii_uppercase(&mut self);
        fn make_ascii_lowercase(&mut self);
    }
    macro_rules! ascii_ext {
        ($($ty:ty: $owned:ty;)*) => { $(
            impl AsciiExt for $ty {
                type Owned = $owned;
                fn is_ascii(&self) -> bool { self.is_ascii() }
                fn to_ascii_uppercase(&self) -> $owned { self.to_ascii_uppercase() }
                fn to_ascii_lowercase(&self) -> $owned { self.to_ascii_lowercase() }
                fn eq_ignore_ascii_case(&self, other: &Self) -> bool { self.eq_ignore_ascii_case(other) }
                fn make_ascii_uppercase(&mut self) { self.make_ascii_uppercase() }
                fn make_ascii_lowercase(&mut self) { self.make_ascii_lowercase() }
            }
        )* };
    }
    ascii_ext! {
        u8: u8;
        char: char;
        [u8]: crate::vec::Vec<u8>;
        str: crate::string::String;
    }

    pub struct EscapeDefault {
        buf: [u8; 4],
        start: usize,
        end: usize,
    }

    impl EscapeDefault {
        pub fn as_slice(&self) -> &[u8] {
            &self.buf[self.start..self.end]
        }
    }

    impl crate::clone::Clone for EscapeDefault {
        fn clone(&self) -> EscapeDefault {
            EscapeDefault { buf: self.buf, start: self.start, end: self.end }
        }
    }

    impl crate::iter::Iterator for EscapeDefault {
        type Item = u8;
        fn next(&mut self) -> Option<u8> {
            if self.start < self.end {
                let b = self.buf[self.start];
                self.start += 1;
                Option::Some(b)
            } else {
                Option::None
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = self.end - self.start;
            (n, Option::Some(n))
        }
    }

    impl crate::iter::DoubleEndedIterator for EscapeDefault {
        fn next_back(&mut self) -> Option<u8> {
            if self.start < self.end {
                self.end -= 1;
                Option::Some(self.buf[self.end])
            } else {
                Option::None
            }
        }
    }

    impl crate::iter::ExactSizeIterator for EscapeDefault {
        fn len(&self) -> usize {
            self.end - self.start
        }
    }

    impl crate::fmt::Display for EscapeDefault {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match crate::str::from_utf8(&self.buf[self.start..self.end]) {
                crate::result::Result::Ok(s) => f.write_str(s),
                crate::result::Result::Err(_) => crate::result::Result::Ok(()),
            }
        }
    }

    impl crate::fmt::Debug for EscapeDefault {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.debug_struct("EscapeDefault").finish_non_exhaustive()
        }
    }

    pub fn escape_default(c: u8) -> EscapeDefault {
        let mut buf: [u8; 4] = [0; 4];
        let end: usize = match c {
            b'\t' => { buf[0] = b'\\'; buf[1] = b't'; 2 }
            b'\r' => { buf[0] = b'\\'; buf[1] = b'r'; 2 }
            b'\n' => { buf[0] = b'\\'; buf[1] = b'n'; 2 }
            b'\\' => { buf[0] = b'\\'; buf[1] = b'\\'; 2 }
            b'\'' => { buf[0] = b'\\'; buf[1] = b'\''; 2 }
            b'\"' => { buf[0] = b'\\'; buf[1] = b'\"'; 2 }
            0x20..=0x7e => { buf[0] = c; 1 }
            _ => {
                let hex = b"0123456789abcdef";
                buf[0] = b'\\';
                buf[1] = b'x';
                buf[2] = hex[((c >> 4) & 0xf) as usize];
                buf[3] = hex[(c & 0xf) as usize];
                4
            }
        };
        EscapeDefault { buf, start: 0, end }
    }

    impl crate::fmt::Display for Char {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            crate::fmt::Display::fmt(&(*self as u8 as char), f)
        }
    }

    impl crate::fmt::Debug for Char {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            let c = *self as u8 as char;
            match c {
                '\0' | '\t' | '\r' | '\n' => crate::fmt::Debug::fmt(&c, f),
                _ if c.is_ascii_control() => write!(f, "'\\x{:02x}'", *self as u8),
                _ => crate::fmt::Debug::fmt(&c, f),
            }
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    #[repr(u8)]
    #[unstable(feature = "ascii_char")]
    pub enum Char {
        Null = 0, StartOfHeading = 1, StartOfText = 2, EndOfText = 3,
        EndOfTransmission = 4, Enquiry = 5, Acknowledge = 6, Bell = 7,
        Backspace = 8, CharacterTabulation = 9, LineFeed = 10, LineTabulation = 11,
        FormFeed = 12, CarriageReturn = 13, ShiftOut = 14, ShiftIn = 15,
        DataLinkEscape = 16, DeviceControlOne = 17, DeviceControlTwo = 18,
        DeviceControlThree = 19, DeviceControlFour = 20, NegativeAcknowledge = 21,
        SynchronousIdle = 22, EndOfTransmissionBlock = 23, Cancel = 24,
        EndOfMedium = 25, Substitute = 26, Escape = 27,
        InformationSeparatorFour = 28, InformationSeparatorThree = 29,
        InformationSeparatorTwo = 30, InformationSeparatorOne = 31,
        Space = 32, ExclamationMark = 33, QuotationMark = 34, NumberSign = 35,
        DollarSign = 36, PercentSign = 37, Ampersand = 38, Apostrophe = 39,
        LeftParenthesis = 40, RightParenthesis = 41, Asterisk = 42, PlusSign = 43,
        Comma = 44, HyphenMinus = 45, FullStop = 46, Solidus = 47,
        Digit0 = 48, Digit1 = 49, Digit2 = 50, Digit3 = 51, Digit4 = 52,
        Digit5 = 53, Digit6 = 54, Digit7 = 55, Digit8 = 56, Digit9 = 57,
        Colon = 58, Semicolon = 59, LessThanSign = 60, EqualsSign = 61,
        GreaterThanSign = 62, QuestionMark = 63, CommercialAt = 64,
        CapitalA = 65, CapitalB = 66, CapitalC = 67, CapitalD = 68, CapitalE = 69,
        CapitalF = 70, CapitalG = 71, CapitalH = 72, CapitalI = 73, CapitalJ = 74,
        CapitalK = 75, CapitalL = 76, CapitalM = 77, CapitalN = 78, CapitalO = 79,
        CapitalP = 80, CapitalQ = 81, CapitalR = 82, CapitalS = 83, CapitalT = 84,
        CapitalU = 85, CapitalV = 86, CapitalW = 87, CapitalX = 88, CapitalY = 89,
        CapitalZ = 90, LeftSquareBracket = 91, ReverseSolidus = 92,
        RightSquareBracket = 93, CircumflexAccent = 94, LowLine = 95,
        GraveAccent = 96,
        SmallA = 97, SmallB = 98, SmallC = 99, SmallD = 100, SmallE = 101,
        SmallF = 102, SmallG = 103, SmallH = 104, SmallI = 105, SmallJ = 106,
        SmallK = 107, SmallL = 108, SmallM = 109, SmallN = 110, SmallO = 111,
        SmallP = 112, SmallQ = 113, SmallR = 114, SmallS = 115, SmallT = 116,
        SmallU = 117, SmallV = 118, SmallW = 119, SmallX = 120, SmallY = 121,
        SmallZ = 122, LeftCurlyBracket = 123, VerticalLine = 124,
        RightCurlyBracket = 125, Tilde = 126, Delete = 127,
    }

    impl Char {
        #[inline]
        pub const fn from_u8(b: u8) -> Option<Char> {
            if b <= 127 {
                Option::Some(unsafe { crate::mem::transmute::<u8, Char>(b) })
            } else {
                Option::None
            }
        }
        #[inline]
        #[badc_checked]
        pub const unsafe fn from_u8_unchecked(b: u8) -> Char {
            __requires!(b <= 127, "`ascii::Char::from_u8_unchecked` input cannot exceed 127.");
            unsafe { crate::mem::transmute::<u8, Char>(b) }
        }
        #[inline]
        pub const fn digit(d: u8) -> Option<Char> {
            if d < 10 { Option::Some(unsafe { Self::digit_unchecked(d) }) } else { Option::None }
        }
        #[inline]
        #[track_caller]
        #[badc_checked]
        pub const unsafe fn digit_unchecked(d: u8) -> Char {
            __requires!(d < 10, "`ascii::Char::digit_unchecked` input cannot exceed 9.");
            unsafe { Self::from_u8_unchecked(b'0' + d) }
        }
        #[inline]
        pub const fn to_u8(self) -> u8 {
            self as u8
        }
        #[inline]
        pub const fn to_char(self) -> char {
            (self as u8) as char
        }
        #[inline]
        pub const fn as_str(&self) -> &str {
            let bytes: &[u8] = unsafe {
                crate::slice::from_raw_parts(self as *const Char as *const u8, 1)
            };
            unsafe { crate::str::from_utf8_unchecked(bytes) }
        }
    }

    impl [Char] {
        #[inline]
        #[unstable(feature = "ascii_char")]
        pub const fn as_str(&self) -> &str {
            let bytes: &[u8] = unsafe {
                crate::slice::from_raw_parts(self.as_ptr() as *const u8, self.len())
            };
            unsafe { crate::str::from_utf8_unchecked(bytes) }
        }
        #[inline]
        #[unstable(feature = "maybe_uninit_as_bytes")]
        pub const fn as_bytes(&self) -> &[u8] {
            unsafe { crate::slice::from_raw_parts(self.as_ptr() as *const u8, self.len()) }
        }
    }

    impl<const N: usize> [Char; N] {
        #[inline]
        pub const fn as_str(&self) -> &str {
            let bytes: &[u8] = unsafe {
                crate::slice::from_raw_parts(self.as_ptr() as *const u8, N)
            };
            unsafe { crate::str::from_utf8_unchecked(bytes) }
        }
        #[inline]
        pub const fn as_bytes(&self) -> &[u8] {
            unsafe { crate::slice::from_raw_parts(self.as_ptr() as *const u8, N) }
        }
    }

    impl [u8] {
        #[inline]
        #[unstable(feature = "ascii_char")]
        pub const fn as_ascii(&self) -> Option<&[Char]> {
            let mut i: usize = 0;
            while i < self.len() {
                if self[i] >= 0x80 {
                    return Option::None;
                }
                i += 1;
            }
            Option::Some(unsafe {
                crate::slice::from_raw_parts(self.as_ptr() as *const Char, self.len())
            })
        }
    }

    impl<const N: usize> [u8; N] {
        #[inline]
        pub const fn as_ascii(&self) -> Option<&[Char; N]> {
            let mut i: usize = 0;
            while i < N {
                if self[i] >= 0x80 {
                    return Option::None;
                }
                i += 1;
            }
            Option::Some(unsafe {
                &*(self as *const [u8; N] as *const [Char; N])
            })
        }
    }
}

