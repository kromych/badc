#[cfg(not(badc_next))]
pub mod char {
    pub const REPLACEMENT_CHARACTER: char = '\u{FFFD}';
    pub const MAX: char = '\u{10FFFF}';
    pub const UNICODE_VERSION: (u8, u8, u8) = (18, 0, 0);

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct DecodeUtf16Error {
        code: u16,
    }
    impl DecodeUtf16Error {
        pub fn unpaired_surrogate(&self) -> u16 {
            self.code
        }
    }
    impl crate::fmt::Display for DecodeUtf16Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "unpaired surrogate found")
        }
    }
    impl crate::error::Error for DecodeUtf16Error {}

    #[derive(Clone, Debug)]
    pub struct DecodeUtf16<I> {
        iter: I,
        buf: crate::option::Option<u16>,
    }
    impl<I: crate::iter::Iterator<Item = u16>> crate::iter::Iterator for DecodeUtf16<I> {
        type Item = crate::result::Result<char, DecodeUtf16Error>;
        fn next(&mut self) -> crate::option::Option<crate::result::Result<char, DecodeUtf16Error>> {
            let u = match self.buf.take() {
                crate::option::Option::Some(u) => u,
                crate::option::Option::None => match self.iter.next() {
                    crate::option::Option::Some(u) => u,
                    crate::option::Option::None => return crate::option::Option::None,
                },
            };
            if u < 0xD800 || u > 0xDFFF {
                return crate::option::Option::Some(crate::result::Result::Ok(unsafe {
                    from_u32_unchecked(u as u32)
                }));
            }
            if u >= 0xDC00 {
                return crate::option::Option::Some(crate::result::Result::Err(DecodeUtf16Error { code: u }));
            }
            let u2 = match self.iter.next() {
                crate::option::Option::Some(v) => v,
                crate::option::Option::None => {
                    return crate::option::Option::Some(crate::result::Result::Err(DecodeUtf16Error { code: u }));
                }
            };
            if u2 < 0xDC00 || u2 > 0xDFFF {
                self.buf = crate::option::Option::Some(u2);
                return crate::option::Option::Some(crate::result::Result::Err(DecodeUtf16Error { code: u }));
            }
            let cp = 0x10000u32 + ((((u - 0xD800) as u32) << 10) | ((u2 - 0xDC00) as u32));
            crate::option::Option::Some(crate::result::Result::Ok(unsafe {
                from_u32_unchecked(cp)
            }))
        }
    }
    pub fn decode_utf16<I: crate::iter::IntoIterator<Item = u16>>(iter: I) -> DecodeUtf16<I::IntoIter> {
        DecodeUtf16 {
            iter: iter.into_iter(),
            buf: crate::option::Option::None,
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct CharTryFromError(pub(crate) ());
    impl crate::fmt::Display for CharTryFromError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "converted integer out of range for `char`")
        }
    }
    impl crate::error::Error for CharTryFromError {}

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct TryFromCharError(pub(crate) ());
    impl crate::fmt::Display for TryFromCharError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad("unicode code point out of range")
        }
    }
    impl crate::error::Error for TryFromCharError {}

    #[derive(Clone)]
    pub struct EscapeDebug {
        buf: [char; 12],
        idx: usize,
        len: usize,
    }
    pub type EscapeDefault = EscapeDebug;
    #[derive(Clone)]
    pub struct EscapeUnicode {
        inner: EscapeDebug,
    }
    impl EscapeUnicode {
        pub fn new(c: char) -> EscapeUnicode {
            EscapeUnicode { inner: EscapeDebug::new_unicode(c) }
        }
    }
    impl crate::iter::Iterator for EscapeUnicode {
        type Item = char;
        fn next(&mut self) -> crate::option::Option<char> { self.inner.next() }
        fn size_hint(&self) -> (usize, crate::option::Option<usize>) { self.inner.size_hint() }
    }
    impl crate::iter::ExactSizeIterator for EscapeUnicode {
        fn len(&self) -> usize { self.inner.len() }
    }
    impl crate::iter::DoubleEndedIterator for EscapeUnicode {
        fn next_back(&mut self) -> crate::option::Option<char> { self.inner.next_back() }
    }
    impl crate::fmt::Display for EscapeUnicode {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { self.inner.fmt(f) }
    }
    impl crate::fmt::Debug for EscapeUnicode {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { self.inner.fmt(f) }
    }
    impl EscapeDebug {
        fn is_printable(cp: u32) -> bool {
            if cp < 0x20 || cp == 0x7f || cp == 0xad || cp == 0xfeff { return false; }
            if cp >= 0x80 && cp <= 0x9f { return false; }
            if cp >= 0x0300 && cp <= 0x036f { return false; }
            if cp >= 0x1ab0 && cp <= 0x1aff { return false; }
            if cp >= 0x1dc0 && cp <= 0x1dff { return false; }
            if cp >= 0x200b && cp <= 0x200f { return false; }
            if cp >= 0x2028 && cp <= 0x202e { return false; }
            if cp >= 0x2060 && cp <= 0x206f { return false; }
            if cp >= 0x20d0 && cp <= 0x20ff { return false; }
            if cp >= 0xfe20 && cp <= 0xfe2f { return false; }
            true
        }
        pub fn new_unicode(c: char) -> EscapeDebug {
            let mut buf = ['\0'; 12];
            buf[0] = '\\'; buf[1] = 'u'; buf[2] = '{';
            let mut len: usize = 3;
            let mut v = c as u32;
            let mut tmp = ['0'; 8];
            let mut tn: usize = 0;
            if v == 0 {
                tmp[0] = '0'; tn = 1;
            } else {
                while v > 0 {
                    let d = (v & 0xf) as u8;
                    tmp[tn] = if d < 10 { (b'0' + d) as char } else { (b'a' + (d - 10)) as char };
                    tn += 1;
                    v >>= 4;
                }
            }
            while tn > 0 {
                tn -= 1;
                buf[len] = tmp[tn];
                len += 1;
            }
            buf[len] = '}';
            len += 1;
            EscapeDebug { buf, idx: 0, len }
        }
        pub fn new(c: char) -> EscapeDebug {
            let mut buf = ['\0'; 12];
            let mut len: usize = 0;
            if c == '\0' {
                buf[0] = '\\'; buf[1] = '0'; len = 2;
            } else if c == '\t' {
                buf[0] = '\\'; buf[1] = 't'; len = 2;
            } else if c == '\r' {
                buf[0] = '\\'; buf[1] = 'r'; len = 2;
            } else if c == '\n' {
                buf[0] = '\\'; buf[1] = 'n'; len = 2;
            } else if c == '\\' {
                buf[0] = '\\'; buf[1] = '\\'; len = 2;
            } else if c == '\'' {
                buf[0] = '\\'; buf[1] = '\''; len = 2;
            } else if c == '"' {
                buf[0] = '\\'; buf[1] = '"'; len = 2;
            } else if EscapeDebug::is_printable(c as u32) {
                buf[0] = c; len = 1;
            } else {
                buf[0] = '\\'; buf[1] = 'u'; buf[2] = '{';
                len = 3;
                let mut v = c as u32;
                let mut tmp = ['0'; 8];
                let mut tn: usize = 0;
                if v == 0 {
                    tmp[0] = '0'; tn = 1;
                } else {
                    while v > 0 {
                        let d = (v & 0xf) as u8;
                        tmp[tn] = if d < 10 { (b'0' + d) as char } else { (b'a' + (d - 10)) as char };
                        tn += 1;
                        v >>= 4;
                    }
                }
                while tn > 0 {
                    tn -= 1;
                    buf[len] = tmp[tn];
                    len += 1;
                }
                buf[len] = '}';
                len += 1;
            }
            EscapeDebug { buf, idx: 0, len }
        }
    }
    impl crate::iter::Iterator for EscapeDebug {
        type Item = char;
        fn next(&mut self) -> crate::option::Option<char> {
            if self.idx < self.len {
                let c = self.buf[self.idx];
                self.idx += 1;
                crate::option::Option::Some(c)
            } else {
                crate::option::Option::None
            }
        }
        fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
            let n = self.len - self.idx;
            (n, crate::option::Option::Some(n))
        }
    }
    impl crate::iter::ExactSizeIterator for EscapeDebug {
        fn len(&self) -> usize {
            self.len - self.idx
        }
    }
    impl crate::iter::DoubleEndedIterator for EscapeDebug {
        fn next_back(&mut self) -> crate::option::Option<char> {
            if self.idx < self.len {
                self.len -= 1;
                crate::option::Option::Some(self.buf[self.len])
            } else {
                crate::option::Option::None
            }
        }
    }
    impl crate::fmt::Display for EscapeDebug {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut i = self.idx;
            while i < self.len {
                crate::fmt::Write::write_char(f, self.buf[i])?;
                i += 1;
            }
            crate::result::Result::Ok(())
        }
    }
    impl crate::fmt::Debug for EscapeDebug {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_char(f, '"')?;
            crate::fmt::Display::fmt(self, f)?;
            crate::fmt::Write::write_char(f, '"')
        }
    }

    #[derive(Clone, Debug)]
    pub struct ToLowercase {
        buf: [char; 3],
        idx: usize,
        end: usize,
    }
    impl ToLowercase {
        pub fn new(c: char) -> ToLowercase {
            let b = c as u32;
            if b == 0x0130 {
                return ToLowercase { buf: ['i', '\u{0307}', '\0'], idx: 0, end: 2 };
            }
            let mapped_u32 = if b >= 65 && b <= 90 {
                b + 32
            } else if (b >= 0xC0 && b <= 0xD6) || (b >= 0xD8 && b <= 0xDE) {
                b + 32
            } else if b == 0x0178 {
                0x00FF
            } else if (b >= 0x0100 && b <= 0x012E && (b & 1) == 0)
                || (b >= 0x0132 && b <= 0x0136 && (b & 1) == 0)
                || (b >= 0x0139 && b <= 0x0147 && (b & 1) == 1)
                || (b >= 0x014A && b <= 0x0176 && (b & 1) == 0)
                || (b >= 0x0179 && b <= 0x017D && (b & 1) == 1)
            {
                b + 1
            } else if (b >= 0x0391 && b <= 0x03A1) || (b >= 0x03A3 && b <= 0x03AB) {
                b + 32
            } else if b >= 0x0410 && b <= 0x042F {
                b + 32
            } else if b >= 0x0400 && b <= 0x040F {
                b + 0x50
            } else if (b >= 0x0460 && b <= 0x0480 && (b & 1) == 0)
                || (b >= 0x048A && b <= 0x04BE && (b & 1) == 0)
                || (b >= 0x04D0 && b <= 0x04FE && (b & 1) == 0)
            {
                b + 1
            } else {
                b
            };
            let mapped = unsafe { crate::mem::transmute::<u32, char>(mapped_u32) };
            ToLowercase { buf: [mapped, '\0', '\0'], idx: 0, end: 1 }
        }
    }
    impl crate::iter::Iterator for ToLowercase {
        type Item = char;
        fn next(&mut self) -> crate::option::Option<char> {
            if self.idx < self.end {
                let c = self.buf[self.idx];
                self.idx += 1;
                crate::option::Option::Some(c)
            } else {
                crate::option::Option::None
            }
        }
    }
    impl crate::iter::DoubleEndedIterator for ToLowercase {
        fn next_back(&mut self) -> crate::option::Option<char> {
            if self.idx < self.end {
                self.end -= 1;
                crate::option::Option::Some(self.buf[self.end])
            } else {
                crate::option::Option::None
            }
        }
    }
    impl crate::iter::ExactSizeIterator for ToLowercase {
        fn len(&self) -> usize { self.end - self.idx }
    }
    impl crate::fmt::Display for ToLowercase {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut i = self.idx;
            while i < self.end {
                let mut tmp = [0u8; 4];
                let s = self.buf[i].encode_utf8(&mut tmp);
                f.write_str(s)?;
                i += 1;
            }
            crate::result::Result::Ok(())
        }
    }

    #[derive(Clone, Debug)]
    pub struct ToUppercase {
        buf: [char; 3],
        idx: usize,
        end: usize,
    }
    impl ToUppercase {
        pub fn new(c: char) -> ToUppercase {
            let b = c as u32;
            let mapped = if b >= 97 && b <= 122 {
                unsafe { crate::mem::transmute::<u32, char>(b - 32) }
            } else if (b >= 0xE0 && b <= 0xF6) || (b >= 0xF8 && b <= 0xFE) {
                unsafe { crate::mem::transmute::<u32, char>(b - 32) }
            } else {
                c
            };
            ToUppercase { buf: [mapped, '\0', '\0'], idx: 0, end: 1 }
        }
    }
    impl crate::iter::Iterator for ToUppercase {
        type Item = char;
        fn next(&mut self) -> crate::option::Option<char> {
            if self.idx < self.end {
                let c = self.buf[self.idx];
                self.idx += 1;
                crate::option::Option::Some(c)
            } else {
                crate::option::Option::None
            }
        }
    }
    impl crate::iter::DoubleEndedIterator for ToUppercase {
        fn next_back(&mut self) -> crate::option::Option<char> {
            if self.idx < self.end {
                self.end -= 1;
                crate::option::Option::Some(self.buf[self.end])
            } else {
                crate::option::Option::None
            }
        }
    }
    impl crate::iter::ExactSizeIterator for ToUppercase {
        fn len(&self) -> usize { self.end - self.idx }
    }
    impl crate::fmt::Display for ToUppercase {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut i = self.idx;
            while i < self.end {
                let mut tmp = [0u8; 4];
                let s = self.buf[i].encode_utf8(&mut tmp);
                f.write_str(s)?;
                i += 1;
            }
            crate::result::Result::Ok(())
        }
    }
    use crate::option::Option;

    pub const fn from_u32(i: u32) -> Option<char> {
        if i <= 0x10FFFF && !(i >= 0xD800 && i <= 0xDFFF) {
            Option::Some(unsafe { crate::mem::transmute::<u32, char>(i) })
        } else {
            Option::None
        }
    }
    pub const unsafe fn from_u32_unchecked(i: u32) -> char {
        unsafe { crate::mem::transmute::<u32, char>(i) }
    }
    pub const fn from_digit(num: u32, radix: u32) -> Option<char> {
        if radix > 36 {
            panic!("from_digit: radix is too high (maximum 36)");
        }
        if num >= radix {
            return Option::None;
        }
        let c = if num < 10 { (b'0' as u32) + num } else { (b'a' as u32) + (num - 10) };
        from_u32(c)
    }
}

pub mod f32 {
    pub const RADIX: u32 = 2;
    pub const MANTISSA_DIGITS: u32 = 24;
    pub const DIGITS: u32 = 6;
    pub const EPSILON: f32 = 1.1920929e-7;
    pub const MIN: f32 = -3.40282347e+38;
    pub const MAX: f32 = 3.40282347e+38;
    pub const MIN_POSITIVE: f32 = 1.17549435e-38;
    pub const MIN_EXP: i32 = -125;
    pub const MAX_EXP: i32 = 128;
    pub const INFINITY: f32 = 1.0f32 / 0.0f32;
    pub const NEG_INFINITY: f32 = -1.0f32 / 0.0f32;
    pub const NAN: f32 = 0.0f32 / 0.0f32;

    pub mod consts {
        pub const PI: f32 = 3.14159265358979323846;
        pub const TAU: f32 = 6.28318530717958647692;
        pub const FRAC_PI_2: f32 = 1.57079632679489661923;
        pub const FRAC_PI_3: f32 = 1.04719755119659774615;
        pub const FRAC_PI_4: f32 = 0.78539816339744830961;
        pub const FRAC_PI_6: f32 = 0.52359877559829887307;
        pub const FRAC_PI_8: f32 = 0.39269908169872415480;
        pub const FRAC_1_PI: f32 = 0.31830988618379067153;
        pub const FRAC_2_PI: f32 = 0.63661977236758134307;
        pub const FRAC_2_SQRT_PI: f32 = 1.12837916709551257389;
        pub const SQRT_2: f32 = 1.41421356237309504880;
        pub const FRAC_1_SQRT_2: f32 = 0.70710678118654752440;
        pub const E: f32 = 2.71828182845904523536;
        pub const LOG2_E: f32 = 1.44269504088896340735;
        pub const LOG2_10: f32 = 3.32192809488736234787;
        pub const LOG10_E: f32 = 0.43429448190325182765;
        pub const LOG10_2: f32 = 0.30102999566398119521;
        pub const LN_2: f32 = 0.69314718055994530941;
        pub const LN_10: f32 = 2.30258509299404568401;
        pub const GOLDEN_RATIO: f32 = 1.618033988749894848204586834365638118;
        pub const EULER_GAMMA: f32 = 0.577215664901532860606512090082402431;
    }
}

pub mod f64 {
    pub const RADIX: u32 = 2;
    pub const MANTISSA_DIGITS: u32 = 53;
    pub const DIGITS: u32 = 15;
    pub const EPSILON: f64 = 2.2204460492503131e-16;
    pub const MIN: f64 = -1.7976931348623157e+308;
    pub const MAX: f64 = 1.7976931348623157e+308;
    pub const MIN_POSITIVE: f64 = 2.2250738585072014e-308;
    pub const MIN_EXP: i32 = -1021;
    pub const MAX_EXP: i32 = 1024;
    pub const INFINITY: f64 = 1.0f64 / 0.0f64;
    pub const NEG_INFINITY: f64 = -1.0f64 / 0.0f64;
    pub const NAN: f64 = 0.0f64 / 0.0f64;

    pub mod consts {
        pub const PI: f64 = 3.14159265358979323846;
        pub const TAU: f64 = 6.28318530717958647692;
        pub const FRAC_PI_2: f64 = 1.57079632679489661923;
        pub const FRAC_PI_3: f64 = 1.04719755119659774615;
        pub const FRAC_PI_4: f64 = 0.78539816339744830961;
        pub const FRAC_PI_6: f64 = 0.52359877559829887307;
        pub const FRAC_PI_8: f64 = 0.39269908169872415480;
        pub const FRAC_1_PI: f64 = 0.31830988618379067153;
        pub const FRAC_2_PI: f64 = 0.63661977236758134307;
        pub const FRAC_2_SQRT_PI: f64 = 1.12837916709551257389;
        pub const SQRT_2: f64 = 1.41421356237309504880;
        pub const FRAC_1_SQRT_2: f64 = 0.70710678118654752440;
        pub const E: f64 = 2.71828182845904523536;
        pub const LOG2_E: f64 = 1.44269504088896340735;
        pub const LOG2_10: f64 = 3.32192809488736234787;
        pub const LOG10_E: f64 = 0.43429448190325182765;
        pub const LOG10_2: f64 = 0.30102999566398119521;
        pub const LN_2: f64 = 0.69314718055994530941;
        pub const LN_10: f64 = 2.30258509299404568401;
        pub const GOLDEN_RATIO: f64 = 1.618033988749894848204586834365638118;
        pub const EULER_GAMMA: f64 = 0.577215664901532860606512090082402431;
    }
}

pub mod i8 { pub const MIN: i8 = -128; pub const MAX: i8 = 127; pub const BITS: u32 = 8; }
pub mod i16 { pub const MIN: i16 = -32768; pub const MAX: i16 = 32767; pub const BITS: u32 = 16; }
pub mod i32 { pub const MIN: i32 = -2147483648; pub const MAX: i32 = 2147483647; pub const BITS: u32 = 32; }
pub mod i64 { pub const MIN: i64 = -9223372036854775808; pub const MAX: i64 = 9223372036854775807; pub const BITS: u32 = 64; }
pub mod i128 { pub const MIN: i128 = -170141183460469231731687303715884105728; pub const MAX: i128 = 170141183460469231731687303715884105727; pub const BITS: u32 = 128; }
pub mod isize { pub const MIN: isize = -9223372036854775808; pub const MAX: isize = 9223372036854775807; pub const BITS: u32 = 64; }
pub mod u8 { pub const MIN: u8 = 0; pub const MAX: u8 = 255; pub const BITS: u32 = 8; }
pub mod u16 { pub const MIN: u16 = 0; pub const MAX: u16 = 65535; pub const BITS: u32 = 16; }
pub mod u32 { pub const MIN: u32 = 0; pub const MAX: u32 = 4294967295; pub const BITS: u32 = 32; }
pub mod u64 { pub const MIN: u64 = 0; pub const MAX: u64 = 18446744073709551615; pub const BITS: u32 = 64; }
pub mod u128 { pub const MIN: u128 = 0; pub const MAX: u128 = 340282366920938463463374607431768211455; pub const BITS: u32 = 128; }
pub mod usize { pub const MIN: usize = 0; pub const MAX: usize = 18446744073709551615; pub const BITS: u32 = 64; }
