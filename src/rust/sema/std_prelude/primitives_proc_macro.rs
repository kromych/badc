pub mod char {
    pub struct EscapeDebug {
        buf: [char; 12],
        idx: usize,
        len: usize,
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
        pub const FRAC_PI_4: f32 = 0.78539816339744830961;
        pub const E: f32 = 2.71828182845904523536;
        pub const LN_2: f32 = 0.69314718055994530941;
        pub const LN_10: f32 = 2.30258509299404568401;
        pub const SQRT_2: f32 = 1.41421356237309504880;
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
        pub const FRAC_PI_4: f64 = 0.78539816339744830961;
        pub const E: f64 = 2.71828182845904523536;
        pub const LN_2: f64 = 0.69314718055994530941;
        pub const LN_10: f64 = 2.30258509299404568401;
        pub const SQRT_2: f64 = 1.41421356237309504880;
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

    pub fn is_available() -> bool { false }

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
            fmt::Display::fmt(&self.stream, f)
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

    #[derive(Clone, Debug)]
    pub struct Literal {
        text: String,
        span: Span,
    }
    impl Literal {
        pub fn u8_suffixed(_n: u8) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u16_suffixed(_n: u16) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u32_suffixed(_n: u32) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u64_suffixed(_n: u64) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u128_suffixed(_n: u128) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn usize_suffixed(_n: usize) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i8_suffixed(_n: i8) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i16_suffixed(_n: i16) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i32_suffixed(_n: i32) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i64_suffixed(_n: i64) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i128_suffixed(_n: i128) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn isize_suffixed(_n: isize) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u8_unsuffixed(_n: u8) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u16_unsuffixed(_n: u16) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u32_unsuffixed(_n: u32) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u64_unsuffixed(_n: u64) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn u128_unsuffixed(_n: u128) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn usize_unsuffixed(_n: usize) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i8_unsuffixed(_n: i8) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i16_unsuffixed(_n: i16) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i32_unsuffixed(_n: i32) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i64_unsuffixed(_n: i64) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn i128_unsuffixed(_n: i128) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn isize_unsuffixed(_n: isize) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn f32_suffixed(_n: f32) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn f32_unsuffixed(_n: f32) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn f64_suffixed(_n: f64) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn f64_unsuffixed(_n: f64) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn string(s: &str) -> Literal { Literal { text: String::from(s), span: Span::call_site() } }
        pub fn character(_c: char) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn byte_character(_b: u8) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn byte_string(_b: &[u8]) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
        pub fn c_string(_s: &crate::ffi::CStr) -> Literal { Literal { text: String::new(), span: Span::call_site() } }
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

    #[derive(Clone, Default, Debug)]
    pub struct TokenStream {
        pub trees: Vec<TokenTree>,
    }
    impl TokenStream {
        pub fn new() -> TokenStream { TokenStream { trees: Vec::new() } }
        pub fn is_empty(&self) -> bool { self.trees.is_empty() }
        pub fn from_str_checked(_s: &str) -> Result<TokenStream, LexError> { Result::Ok(TokenStream::new()) }
        pub fn from_str_unchecked(_s: &str) -> TokenStream { TokenStream::new() }
    }
    impl fmt::Display for TokenStream {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            let mut i: usize = 0;
            while i < self.trees.len() {
                fmt::Display::fmt(&self.trees[i], f)?;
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
