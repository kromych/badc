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
    pub struct CharTryFromError;
    impl crate::fmt::Display for CharTryFromError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "converted integer out of range for `char`")
        }
    }
    impl crate::error::Error for CharTryFromError {}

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

    pub const MAX: char = '\u{10FFFF}';
    pub const REPLACEMENT_CHARACTER: char = '\u{FFFD}';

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
        if radix < 2 || radix > 36 || num >= radix {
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

impl crate::convert::AsRef<crate::ffi::OsStr> for &crate::path::Path {
    fn as_ref(&self) -> &crate::ffi::OsStr { self.as_os_str() }
}
impl crate::convert::AsRef<crate::ffi::OsStr> for &crate::path::PathBuf {
    fn as_ref(&self) -> &crate::ffi::OsStr { self.as_os_str() }
}
impl crate::convert::AsRef<crate::path::Path> for &crate::path::Path {
    fn as_ref(&self) -> &crate::path::Path { *self }
}
impl crate::convert::AsRef<crate::path::Path> for &crate::path::PathBuf {
    fn as_ref(&self) -> &crate::path::Path { self.as_path() }
}

pub mod proc_macro {
    use crate::string::String;
    use crate::vec::Vec;
    use crate::option::Option;
    use crate::result::Result;
    use crate::fmt;

    static __AVAILABLE: crate::sync::atomic::AtomicBool =
        crate::sync::atomic::AtomicBool::new(false);
    pub fn __set_available(v: bool) {
        __AVAILABLE.store(v, crate::sync::atomic::Ordering::Relaxed);
    }
    pub fn is_available() -> bool {
        __AVAILABLE.load(crate::sync::atomic::Ordering::Relaxed)
    }

    pub mod tracked {
        pub fn env_var<K: crate::convert::AsRef<str>>(
            key: K,
        ) -> crate::result::Result<crate::string::String, crate::env::VarError> {
            crate::env::var(key.as_ref())
        }
        pub fn path<P: crate::convert::AsRef<str>>(_path: P) {}
    }

    pub mod tracked_env {
        pub fn var<K: crate::convert::AsRef<str>>(
            key: K,
        ) -> crate::result::Result<crate::string::String, crate::env::VarError> {
            crate::env::var(key.as_ref())
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct Span {
        pub __id: u32,
    }
    impl Span {
        pub fn call_site() -> Span { Span { __id: 0 } }
        pub fn mixed_site() -> Span { Span { __id: 1 } }
        pub fn def_site() -> Span { Span { __id: 2 } }
        pub fn resolved_at(&self, other: Span) -> Span { other }
        pub fn located_at(&self, other: Span) -> Span { other }
        pub fn join(&self, _other: Span) -> Option<Span> { Option::Some(*self) }
        pub fn source_text(&self) -> Option<String> { Option::None }
        pub fn byte_range(&self) -> crate::ops::Range<usize> { 0..0 }
        pub fn start(&self) -> Span { *self }
        pub fn end(&self) -> Span { *self }
        pub fn line(&self) -> usize { 1 }
        pub fn column(&self) -> usize { 1 }
        pub fn file(&self) -> String { String::new() }
        pub fn local_file(&self) -> Option<crate::path::PathBuf> { Option::None }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Delimiter {
        Parenthesis,
        Brace,
        Bracket,
        None,
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Spacing {
        Alone,
        Joint,
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Level {
        Error,
        Warning,
        Note,
        Help,
    }

    #[derive(Clone, Debug)]
    pub struct Diagnostic {
        level: Level,
        message: String,
    }
    impl Diagnostic {
        pub fn new<T: crate::convert::Into<String>>(level: Level, message: T) -> Diagnostic {
            Diagnostic { level, message: message.into() }
        }
        pub fn spanned<S, T: crate::convert::Into<String>>(
            _spans: S,
            level: Level,
            message: T,
        ) -> Diagnostic {
            Diagnostic { level, message: message.into() }
        }
        pub fn level(&self) -> Level { self.level }
        pub fn message(&self) -> &str { self.message.as_str() }
        pub fn span_error<S, T: crate::convert::Into<String>>(self, _spans: S, _msg: T) -> Diagnostic { self }
        pub fn error<T: crate::convert::Into<String>>(self, _msg: T) -> Diagnostic { self }
        pub fn span_warning<S, T: crate::convert::Into<String>>(self, _spans: S, _msg: T) -> Diagnostic { self }
        pub fn warning<T: crate::convert::Into<String>>(self, _msg: T) -> Diagnostic { self }
        pub fn span_note<S, T: crate::convert::Into<String>>(self, _spans: S, _msg: T) -> Diagnostic { self }
        pub fn note<T: crate::convert::Into<String>>(self, _msg: T) -> Diagnostic { self }
        pub fn span_help<S, T: crate::convert::Into<String>>(self, _spans: S, _msg: T) -> Diagnostic { self }
        pub fn help<T: crate::convert::Into<String>>(self, _msg: T) -> Diagnostic { self }
        pub fn emit(self) {}
    }

    #[derive(Clone, Debug)]
    pub struct LexError;
    impl fmt::Display for LexError {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            fmt::Write::write_str(f, "cannot parse string into token stream")
        }
    }

    #[derive(Clone, Debug)]
    pub struct Group {
        delimiter: Delimiter,
        stream: TokenStream,
        span: Span,
    }
    impl Group {
        pub fn new(delimiter: Delimiter, stream: TokenStream) -> Group {
            Group { delimiter, stream, span: Span::call_site() }
        }
        pub fn delimiter(&self) -> Delimiter { self.delimiter }
        pub fn stream(&self) -> TokenStream { self.stream.clone() }
        pub fn span(&self) -> Span { self.span }
        pub fn span_open(&self) -> Span { self.span }
        pub fn span_close(&self) -> Span { self.span }
        pub fn set_span(&mut self, span: Span) { self.span = span; }
    }
    impl fmt::Display for Group {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            match self.delimiter {
                Delimiter::Parenthesis => {
                    fmt::Write::write_char(f, '(')?;
                    fmt::Display::fmt(&self.stream, f)?;
                    fmt::Write::write_char(f, ')')
                }
                Delimiter::Bracket => {
                    fmt::Write::write_char(f, '[')?;
                    fmt::Display::fmt(&self.stream, f)?;
                    fmt::Write::write_char(f, ']')
                }
                Delimiter::Brace => {
                    fmt::Write::write_char(f, '{')?;
                    fmt::Display::fmt(&self.stream, f)?;
                    fmt::Write::write_char(f, '}')
                }
                Delimiter::None => {
                    fmt::Write::write_char(f, ' ')?;
                    fmt::Display::fmt(&self.stream, f)?;
                    fmt::Write::write_char(f, ' ')
                }
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct Ident {
        sym: String,
        span: Span,
    }
    impl Ident {
        pub fn new(string: &str, span: Span) -> Ident {
            Ident { sym: String::from(string), span }
        }
        pub fn new_raw(string: &str, span: Span) -> Ident {
            let mut s = String::from("r#");
            s.push_str(string);
            Ident { sym: s, span }
        }
        pub fn span(&self) -> Span { self.span }
        pub fn set_span(&mut self, span: Span) { self.span = span; }
    }
    impl fmt::Display for Ident {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            fmt::Write::write_str(f, self.sym.as_str())
        }
    }

    #[derive(Copy, Clone, Debug)]
    pub struct Punct {
        ch: char,
        spacing: Spacing,
        span: Span,
    }
    impl Punct {
        pub fn new(ch: char, spacing: Spacing) -> Punct {
            Punct { ch, spacing, span: Span::call_site() }
        }
        pub fn as_char(&self) -> char { self.ch }
        pub fn spacing(&self) -> Spacing { self.spacing }
        pub fn span(&self) -> Span { self.span }
        pub fn set_span(&mut self, span: Span) { self.span = span; }
    }
    impl fmt::Display for Punct {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            fmt::Write::write_char(f, self.ch)
        }
    }
    impl crate::cmp::PartialEq<char> for Punct {
        fn eq(&self, other: &char) -> bool {
            self.ch == *other
        }
    }
    impl crate::cmp::PartialEq<Punct> for char {
        fn eq(&self, other: &Punct) -> bool {
            *self == other.ch
        }
    }
    impl crate::cmp::PartialEq for Punct {
        fn eq(&self, other: &Punct) -> bool {
            self.ch == other.ch
        }
    }

    fn __fmt_u128(mut n: u128, suffix: &str) -> String {
        let mut digits: Vec<u8> = Vec::new();
        if n == 0 {
            digits.push(b'0');
        } else {
            while n > 0 {
                digits.push(b'0' + (n % 10) as u8);
                n /= 10;
            }
        }
        let mut s = String::new();
        while let Option::Some(d) = digits.pop() {
            s.push(d as char);
        }
        s.push_str(suffix);
        s
    }

    fn __fmt_i128(n: i128, suffix: &str) -> String {
        let mut s = String::new();
        let mag: u128 = if n < 0 {
            s.push('-');
            n.wrapping_neg() as u128
        } else {
            n as u128
        };
        let body = __fmt_u128(mag, suffix);
        s.push_str(body.as_str());
        s
    }

    fn __quote_str(s: &str) -> String {
        let mut out = String::new();
        out.push('"');
        for c in s.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\0' => out.push_str("\\0"),
                _ => out.push(c),
            }
        }
        out.push('"');
        out
    }

    #[derive(Clone, Debug)]
    pub struct Literal {
        text: String,
        span: Span,
    }
    impl Literal {
        pub fn u8_suffixed(n: u8) -> Literal { Literal { text: __fmt_u128(n as u128, "u8"), span: Span::call_site() } }
        pub fn u16_suffixed(n: u16) -> Literal { Literal { text: __fmt_u128(n as u128, "u16"), span: Span::call_site() } }
        pub fn u32_suffixed(n: u32) -> Literal { Literal { text: __fmt_u128(n as u128, "u32"), span: Span::call_site() } }
        pub fn u64_suffixed(n: u64) -> Literal { Literal { text: __fmt_u128(n as u128, "u64"), span: Span::call_site() } }
        pub fn u128_suffixed(n: u128) -> Literal { Literal { text: __fmt_u128(n, "u128"), span: Span::call_site() } }
        pub fn usize_suffixed(n: usize) -> Literal { Literal { text: __fmt_u128(n as u128, "usize"), span: Span::call_site() } }
        pub fn i8_suffixed(n: i8) -> Literal { Literal { text: __fmt_i128(n as i128, "i8"), span: Span::call_site() } }
        pub fn i16_suffixed(n: i16) -> Literal { Literal { text: __fmt_i128(n as i128, "i16"), span: Span::call_site() } }
        pub fn i32_suffixed(n: i32) -> Literal { Literal { text: __fmt_i128(n as i128, "i32"), span: Span::call_site() } }
        pub fn i64_suffixed(n: i64) -> Literal { Literal { text: __fmt_i128(n as i128, "i64"), span: Span::call_site() } }
        pub fn i128_suffixed(n: i128) -> Literal { Literal { text: __fmt_i128(n, "i128"), span: Span::call_site() } }
        pub fn isize_suffixed(n: isize) -> Literal { Literal { text: __fmt_i128(n as i128, "isize"), span: Span::call_site() } }
        pub fn u8_unsuffixed(n: u8) -> Literal { Literal { text: __fmt_u128(n as u128, ""), span: Span::call_site() } }
        pub fn u16_unsuffixed(n: u16) -> Literal { Literal { text: __fmt_u128(n as u128, ""), span: Span::call_site() } }
        pub fn u32_unsuffixed(n: u32) -> Literal { Literal { text: __fmt_u128(n as u128, ""), span: Span::call_site() } }
        pub fn u64_unsuffixed(n: u64) -> Literal { Literal { text: __fmt_u128(n as u128, ""), span: Span::call_site() } }
        pub fn u128_unsuffixed(n: u128) -> Literal { Literal { text: __fmt_u128(n, ""), span: Span::call_site() } }
        pub fn usize_unsuffixed(n: usize) -> Literal { Literal { text: __fmt_u128(n as u128, ""), span: Span::call_site() } }
        pub fn i8_unsuffixed(n: i8) -> Literal { Literal { text: __fmt_i128(n as i128, ""), span: Span::call_site() } }
        pub fn i16_unsuffixed(n: i16) -> Literal { Literal { text: __fmt_i128(n as i128, ""), span: Span::call_site() } }
        pub fn i32_unsuffixed(n: i32) -> Literal { Literal { text: __fmt_i128(n as i128, ""), span: Span::call_site() } }
        pub fn i64_unsuffixed(n: i64) -> Literal { Literal { text: __fmt_i128(n as i128, ""), span: Span::call_site() } }
        pub fn i128_unsuffixed(n: i128) -> Literal { Literal { text: __fmt_i128(n, ""), span: Span::call_site() } }
        pub fn isize_unsuffixed(n: isize) -> Literal { Literal { text: __fmt_i128(n as i128, ""), span: Span::call_site() } }
        pub fn f32_suffixed(_n: f32) -> Literal { Literal { text: String::from("0.0f32"), span: Span::call_site() } }
        pub fn f32_unsuffixed(_n: f32) -> Literal { Literal { text: String::from("0.0"), span: Span::call_site() } }
        pub fn f64_suffixed(_n: f64) -> Literal { Literal { text: String::from("0.0f64"), span: Span::call_site() } }
        pub fn f64_unsuffixed(_n: f64) -> Literal { Literal { text: String::from("0.0"), span: Span::call_site() } }
        pub fn string(s: &str) -> Literal { Literal { text: __quote_str(s), span: Span::call_site() } }
        pub fn character(c: char) -> Literal {
            let mut out = String::from("'");
            if c == '\'' { out.push_str("\\'"); }
            else if c == '\\' { out.push_str("\\\\"); }
            else if c == '\n' { out.push_str("\\n"); }
            else if c == '\r' { out.push_str("\\r"); }
            else if c == '\t' { out.push_str("\\t"); }
            else { out.push(c); }
            out.push('\'');
            Literal { text: out, span: Span::call_site() }
        }
        pub fn byte_character(b: u8) -> Literal {
            let mut out = String::from("b'");
            out.push(b as char);
            out.push('\'');
            Literal { text: out, span: Span::call_site() }
        }
        pub fn byte_string(b: &[u8]) -> Literal {
            let mut out = String::from("b\"");
            let mut i: usize = 0;
            while i < b.len() {
                let c = b[i];
                if c == b'\\' { out.push_str("\\\\"); }
                else if c == b'"' { out.push_str("\\\""); }
                else if c >= 0x20 && c <= 0x7e { out.push(c as char); }
                else {
                    let hex = b"0123456789abcdef";
                    out.push_str("\\x");
                    out.push(hex[(c >> 4) as usize] as char);
                    out.push(hex[(c & 0xf) as usize] as char);
                }
                i += 1;
            }
            out.push('"');
            Literal { text: out, span: Span::call_site() }
        }
        pub fn c_string(s: &crate::ffi::CStr) -> Literal {
            let mut out = String::from("c");
            let quoted = __quote_str(s.to_str().unwrap_or(""));
            out.push_str(quoted.as_str());
            Literal { text: out, span: Span::call_site() }
        }
        pub fn from_str_checked(s: &str) -> Result<Literal, LexError> { Result::Ok(Literal { text: String::from(s), span: Span::call_site() }) }
        pub fn from_str_unchecked(s: &str) -> Literal { Literal { text: String::from(s), span: Span::call_site() } }
        pub fn span(&self) -> Span { self.span }
        pub fn set_span(&mut self, span: Span) { self.span = span; }
        pub fn subspan<R: crate::ops::RangeBounds<usize>>(&self, _range: R) -> Option<Span> { Option::Some(self.span) }
    }
    impl fmt::Display for Literal {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            fmt::Write::write_str(f, self.text.as_str())
        }
    }
    impl crate::str::FromStr for Literal {
        type Err = LexError;
        fn from_str(s: &str) -> Result<Literal, LexError> { Literal::from_str_checked(s) }
    }

    #[derive(Clone, Debug)]
    pub enum TokenTree {
        Group(Group),
        Ident(Ident),
        Punct(Punct),
        Literal(Literal),
    }
    impl TokenTree {
        pub fn span(&self) -> Span {
            match self {
                TokenTree::Group(g) => g.span(),
                TokenTree::Ident(i) => i.span(),
                TokenTree::Punct(p) => p.span(),
                TokenTree::Literal(l) => l.span(),
            }
        }
        pub fn set_span(&mut self, span: Span) {
            match self {
                TokenTree::Group(g) => g.set_span(span),
                TokenTree::Ident(i) => i.set_span(span),
                TokenTree::Punct(p) => p.set_span(span),
                TokenTree::Literal(l) => l.set_span(span),
            }
        }
    }
    impl fmt::Display for TokenTree {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            match self {
                TokenTree::Group(g) => fmt::Display::fmt(g, f),
                TokenTree::Ident(i) => fmt::Display::fmt(i, f),
                TokenTree::Punct(p) => fmt::Display::fmt(p, f),
                TokenTree::Literal(l) => fmt::Display::fmt(l, f),
            }
        }
    }
    impl crate::convert::From<Group> for TokenTree { fn from(g: Group) -> TokenTree { TokenTree::Group(g) } }
    impl crate::convert::From<Ident> for TokenTree { fn from(i: Ident) -> TokenTree { TokenTree::Ident(i) } }
    impl crate::convert::From<Punct> for TokenTree { fn from(p: Punct) -> TokenTree { TokenTree::Punct(p) } }
    impl crate::convert::From<Literal> for TokenTree { fn from(l: Literal) -> TokenTree { TokenTree::Literal(l) } }

    fn __is_ident_start(b: u8) -> bool {
        (b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || b == b'_' || b >= 0x80
    }
    fn __is_ident_cont(b: u8) -> bool {
        __is_ident_start(b) || (b >= b'0' && b <= b'9')
    }
    fn __is_punct_byte(b: u8) -> bool {
        matches!(
            b,
            b'!' | b'#' | b'$' | b'%' | b'&' | b'*' | b'+' | b',' | b'-' | b'.'
                | b'/' | b':' | b';' | b'<' | b'=' | b'>' | b'?' | b'@' | b'^'
                | b'|' | b'~'
        )
    }

    fn __push_doc_attr(trees: &mut Vec<TokenTree>, is_inner: bool, text: &str) {
        trees.push(TokenTree::Punct(Punct::new('#', Spacing::Alone)));
        if is_inner {
            trees.push(TokenTree::Punct(Punct::new('!', Spacing::Alone)));
        }
        let mut inner_trees: Vec<TokenTree> = Vec::new();
        inner_trees.push(TokenTree::Ident(Ident {
            sym: String::from("doc"),
            span: Span::call_site(),
        }));
        inner_trees.push(TokenTree::Punct(Punct::new('=', Spacing::Alone)));
        inner_trees.push(TokenTree::Literal(Literal::string(text)));
        trees.push(TokenTree::Group(Group::new(
            Delimiter::Bracket,
            TokenStream { trees: inner_trees },
        )));
    }

    fn __lex_group(src: &str, pos: &mut usize, close: u8) -> Result<TokenStream, LexError> {
        let bytes = src.as_bytes();
        let n = bytes.len();
        let mut trees: Vec<TokenTree> = Vec::new();
        while *pos < n {
            let b = bytes[*pos];
            if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
                *pos += 1;
                continue;
            }
            if b == b'/' && *pos + 1 < n && bytes[*pos + 1] == b'/' {
                let is_outer_doc = *pos + 2 < n
                    && bytes[*pos + 2] == b'/'
                    && !(*pos + 3 < n && bytes[*pos + 3] == b'/');
                let is_inner_doc = *pos + 2 < n && bytes[*pos + 2] == b'!';
                let content_start = if is_outer_doc || is_inner_doc {
                    *pos + 3
                } else {
                    *pos + 2
                };
                *pos = content_start;
                while *pos < n && bytes[*pos] != b'\n' {
                    *pos += 1;
                }
                if is_outer_doc || is_inner_doc {
                    let mut end = *pos;
                    if end > content_start && bytes[end - 1] == b'\r' {
                        end -= 1;
                    }
                    __push_doc_attr(&mut trees, is_inner_doc, &src[content_start..end]);
                }
                continue;
            }
            if b == b'/' && *pos + 1 < n && bytes[*pos + 1] == b'*' {
                let is_outer_doc = *pos + 2 < n
                    && bytes[*pos + 2] == b'*'
                    && !(*pos + 3 < n && (bytes[*pos + 3] == b'*' || bytes[*pos + 3] == b'/'));
                let is_inner_doc = *pos + 2 < n && bytes[*pos + 2] == b'!';
                let content_start = if is_outer_doc || is_inner_doc {
                    *pos + 3
                } else {
                    *pos + 2
                };
                *pos += 2;
                let mut depth: usize = 1;
                let mut content_end = *pos;
                while *pos + 1 < n && depth > 0 {
                    if bytes[*pos] == b'/' && bytes[*pos + 1] == b'*' {
                        depth += 1;
                        *pos += 2;
                    } else if bytes[*pos] == b'*' && bytes[*pos + 1] == b'/' {
                        depth -= 1;
                        if depth == 0 {
                            content_end = *pos;
                        }
                        *pos += 2;
                    } else {
                        *pos += 1;
                    }
                }
                if (is_outer_doc || is_inner_doc) && content_end >= content_start {
                    __push_doc_attr(&mut trees, is_inner_doc, &src[content_start..content_end]);
                }
                continue;
            }
            if close != 0 && b == close {
                *pos += 1;
                return Result::Ok(TokenStream { trees });
            }
            if b == b')' || b == b']' || b == b'}' || b == 0x03 {
                return Result::Err(LexError);
            }
            if b == b'(' || b == b'[' || b == b'{' || b == 0x02 {
                let (delim, expected_close) = if b == b'(' {
                    (Delimiter::Parenthesis, b')')
                } else if b == b'[' {
                    (Delimiter::Bracket, b']')
                } else if b == b'{' {
                    (Delimiter::Brace, b'}')
                } else {
                    (Delimiter::None, 0x03)
                };
                *pos += 1;
                let inner = __lex_group(src, pos, expected_close)?;
                trees.push(TokenTree::Group(Group::new(delim, inner)));
                continue;
            }
            // Raw string literals: r"...", r#"..."#, br"...", br#"..."#, cr"...", cr#"..."#
            let raw_start = if b == b'r' {
                Option::Some(*pos + 1)
            } else if (b == b'b' || b == b'c') && *pos + 1 < n && bytes[*pos + 1] == b'r' {
                Option::Some(*pos + 2)
            } else {
                Option::None
            };
            if let Option::Some(mut j) = raw_start {
                let mut hashes: usize = 0;
                while j < n && bytes[j] == b'#' {
                    hashes += 1;
                    j += 1;
                }
                if j < n && bytes[j] == b'"' {
                    let start = *pos;
                    j += 1;
                    let mut closed = false;
                    while j < n {
                        if bytes[j] == b'"' {
                            let mut k: usize = 0;
                            while k < hashes && j + 1 + k < n && bytes[j + 1 + k] == b'#' {
                                k += 1;
                            }
                            if k == hashes {
                                j = j + 1 + hashes;
                                closed = true;
                                break;
                            }
                        }
                        j += 1;
                    }
                    if !closed {
                        return Result::Err(LexError);
                    }
                    *pos = j;
                    trees.push(TokenTree::Literal(Literal {
                        text: String::from(&src[start..j]),
                        span: Span::call_site(),
                    }));
                    continue;
                }
            }
            // Raw identifier: r#ident
            if b == b'r' && *pos + 2 < n && bytes[*pos + 1] == b'#' && __is_ident_start(bytes[*pos + 2]) {
                let start = *pos;
                *pos += 2;
                while *pos < n && __is_ident_cont(bytes[*pos]) {
                    *pos += 1;
                }
                trees.push(TokenTree::Ident(Ident {
                    sym: String::from(&src[start..*pos]),
                    span: Span::call_site(),
                }));
                continue;
            }
            // Byte/C/regular string literal: "...", b"...", c"..."
            let str_q = if b == b'"' {
                Option::Some(*pos)
            } else if (b == b'b' || b == b'c') && *pos + 1 < n && bytes[*pos + 1] == b'"' {
                Option::Some(*pos + 1)
            } else {
                Option::None
            };
            if let Option::Some(qpos) = str_q {
                let start = *pos;
                let mut j = qpos + 1;
                let mut closed = false;
                while j < n {
                    if bytes[j] == b'\\' {
                        j += 2;
                        continue;
                    }
                    if bytes[j] == b'"' {
                        j += 1;
                        closed = true;
                        break;
                    }
                    j += 1;
                }
                if !closed {
                    return Result::Err(LexError);
                }
                *pos = j;
                trees.push(TokenTree::Literal(Literal {
                    text: String::from(&src[start..j]),
                    span: Span::call_site(),
                }));
                continue;
            }
            // Byte char literal: b'...'
            if b == b'b' && *pos + 1 < n && bytes[*pos + 1] == b'\'' {
                let start = *pos;
                let mut j = *pos + 2;
                while j < n {
                    if bytes[j] == b'\\' {
                        j += 2;
                        continue;
                    }
                    if bytes[j] == b'\'' {
                        j += 1;
                        break;
                    }
                    j += 1;
                }
                *pos = j;
                trees.push(TokenTree::Literal(Literal {
                    text: String::from(&src[start..j]),
                    span: Span::call_site(),
                }));
                continue;
            }
            // Char literal vs lifetime starting with '\''
            if b == b'\'' {
                let start = *pos;
                if *pos + 2 < n && bytes[*pos + 1] == b'\\' {
                    let mut j = *pos + 3;
                    while j < n && bytes[j] != b'\'' {
                        j += 1;
                    }
                    if j < n {
                        j += 1;
                        *pos = j;
                        trees.push(TokenTree::Literal(Literal {
                            text: String::from(&src[start..j]),
                            span: Span::call_site(),
                        }));
                        continue;
                    }
                } else {
                    let rest = &src[*pos + 1..];
                    let mut chars = rest.chars();
                    if let Option::Some(ch) = chars.next() {
                        let clen = ch.len_utf8();
                        if *pos + 1 + clen < n && bytes[*pos + 1 + clen] == b'\'' {
                            let end = *pos + 2 + clen;
                            *pos = end;
                            trees.push(TokenTree::Literal(Literal {
                                text: String::from(&src[start..end]),
                                span: Span::call_site(),
                            }));
                            continue;
                        }
                    }
                }
                *pos += 1;
                trees.push(TokenTree::Punct(Punct::new('\'', Spacing::Joint)));
                continue;
            }
            // Numeric literal
            if b >= b'0' && b <= b'9' {
                let start = *pos;
                let is_radix = b == b'0'
                    && *pos + 1 < n
                    && (bytes[*pos + 1] == b'x'
                        || bytes[*pos + 1] == b'X'
                        || bytes[*pos + 1] == b'b'
                        || bytes[*pos + 1] == b'B'
                        || bytes[*pos + 1] == b'o'
                        || bytes[*pos + 1] == b'O');
                let mut seen_dot = false;
                let mut seen_exp = false;
                *pos += 1;
                while *pos < n {
                    let c = bytes[*pos];
                    if __is_ident_cont(c) {
                        if !is_radix && (c == b'e' || c == b'E') {
                            seen_exp = true;
                            if *pos + 1 < n && (bytes[*pos + 1] == b'+' || bytes[*pos + 1] == b'-') {
                                *pos += 2;
                                continue;
                            }
                        }
                        *pos += 1;
                    } else if !is_radix && !seen_dot && !seen_exp && c == b'.' {
                        let next_ok = *pos + 1 >= n
                            || (bytes[*pos + 1] != b'.' && !__is_ident_start(bytes[*pos + 1]));
                        if next_ok {
                            seen_dot = true;
                            *pos += 1;
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                trees.push(TokenTree::Literal(Literal {
                    text: String::from(&src[start..*pos]),
                    span: Span::call_site(),
                }));
                continue;
            }
            // Identifier
            if __is_ident_start(b) {
                let start = *pos;
                *pos += 1;
                while *pos < n && __is_ident_cont(bytes[*pos]) {
                    *pos += 1;
                }
                trees.push(TokenTree::Ident(Ident {
                    sym: String::from(&src[start..*pos]),
                    span: Span::call_site(),
                }));
                continue;
            }
            // Punctuation
            if __is_punct_byte(b) {
                let next_is_punct = *pos + 1 < n
                    && __is_punct_byte(bytes[*pos + 1])
                    && !(bytes[*pos + 1] == b'/' && *pos + 2 < n && (bytes[*pos + 2] == b'/' || bytes[*pos + 2] == b'*'));
                let spacing = if next_is_punct { Spacing::Joint } else { Spacing::Alone };
                *pos += 1;
                trees.push(TokenTree::Punct(Punct::new(b as char, spacing)));
                continue;
            }
            return Result::Err(LexError);
        }
        if close != 0 {
            return Result::Err(LexError);
        }
        Result::Ok(TokenStream { trees })
    }

    #[derive(Clone, Default, Debug)]
    pub struct TokenStream {
        pub trees: Vec<TokenTree>,
    }
    impl TokenStream {
        pub fn new() -> TokenStream { TokenStream { trees: Vec::new() } }
        pub fn is_empty(&self) -> bool { self.trees.is_empty() }
        pub fn from_str_checked(s: &str) -> Result<TokenStream, LexError> {
            let mut pos: usize = 0;
            __lex_group(s, &mut pos, 0)
        }
        pub fn from_str_unchecked(s: &str) -> TokenStream {
            match TokenStream::from_str_checked(s) {
                Result::Ok(ts) => ts,
                Result::Err(_) => TokenStream::new(),
            }
        }
    }
    impl fmt::Display for TokenStream {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            let mut i: usize = 0;
            let mut prev_joint = false;
            while i < self.trees.len() {
                if i > 0 && !prev_joint {
                    fmt::Write::write_char(f, ' ')?;
                }
                fmt::Display::fmt(&self.trees[i], f)?;
                prev_joint = match &self.trees[i] {
                    TokenTree::Punct(p) => matches!(p.spacing(), Spacing::Joint),
                    _ => false,
                };
                i += 1;
            }
            Result::Ok(())
        }
    }
    impl crate::str::FromStr for TokenStream {
        type Err = LexError;
        fn from_str(s: &str) -> Result<TokenStream, LexError> { TokenStream::from_str_checked(s) }
    }
    impl crate::convert::From<TokenTree> for TokenStream {
        fn from(tt: TokenTree) -> TokenStream {
            let mut v = Vec::new();
            v.push(tt);
            TokenStream { trees: v }
        }
    }
    impl crate::iter::FromIterator<TokenTree> for TokenStream {
        fn from_iter<I: crate::iter::IntoIterator<Item = TokenTree>>(iter: I) -> TokenStream {
            let mut ts = TokenStream::new();
            for t in iter { ts.trees.push(t); }
            ts
        }
    }
    impl crate::iter::FromIterator<TokenStream> for TokenStream {
        fn from_iter<I: crate::iter::IntoIterator<Item = TokenStream>>(iter: I) -> TokenStream {
            let mut ts = TokenStream::new();
            for sub in iter {
                for t in sub.trees { ts.trees.push(t); }
            }
            ts
        }
    }
    impl crate::iter::Extend<TokenTree> for TokenStream {
        fn extend<I: crate::iter::IntoIterator<Item = TokenTree>>(&mut self, iter: I) {
            for t in iter { self.trees.push(t); }
        }
    }
    impl crate::iter::Extend<TokenStream> for TokenStream {
        fn extend<I: crate::iter::IntoIterator<Item = TokenStream>>(&mut self, iter: I) {
            for sub in iter {
                for t in sub.trees { self.trees.push(t); }
            }
        }
    }

    pub mod token_stream {
        use super::TokenTree;
        #[derive(Clone, Debug)]
        pub struct IntoIter {
            pub inner: crate::vec::VecIntoIter<TokenTree>,
        }
        impl crate::iter::Iterator for IntoIter {
            type Item = TokenTree;
            fn next(&mut self) -> crate::option::Option<TokenTree> {
                self.inner.next()
            }
        }
    }

    impl crate::iter::IntoIterator for TokenStream {
        type Item = TokenTree;
        type IntoIter = token_stream::IntoIter;
        fn into_iter(self) -> token_stream::IntoIter {
            token_stream::IntoIter { inner: self.trees.into_iter() }
        }
    }
}
