/// Characters. Their classes and case mappings are in `unicode_tables`.
pub mod char {
    use crate::fmt;
    use crate::iter::FusedIterator;
    use crate::unicode_tables as tables;

    pub const MAX: char = '\u{10ffff}';
    pub const REPLACEMENT_CHARACTER: char = '\u{fffd}';
    pub const UNICODE_VERSION: (u8, u8, u8) = tables::VERSION;

    pub const fn from_u32(code: u32) -> Option<char> {
        if code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff) {
            return None;
        }
        // SAFETY: the number is a Unicode scalar value.
        Some(unsafe { from_u32_unchecked(code) })
    }

    #[badc_checked]
    pub const unsafe fn from_u32_unchecked(code: u32) -> char {
        __requires!(from_u32(code).is_some(), "invalid value for `char`");
        unsafe { crate::mem::transmute(code) }
    }

    pub const fn from_digit(num: u32, radix: u32) -> Option<char> {
        if radix > 36 {
            panic!("from_digit: radix is too high (maximum 36)");
        }
        if num >= radix {
            return None;
        }
        let digit = num as u8;
        Some((if digit < 10 { b'0' + digit } else { b'a' + digit - 10 }) as char)
    }

    /// The number in the `count` characters from `at` on.
    const fn number(table: &[u8], at: usize, count: usize) -> u32 {
        let mut value = 0;
        let mut i = 0;
        while i < count {
            value = value << 6 | (table[at + i] - b'0') as u32;
            i += 1;
        }
        value
    }

    /// The count of the records, `width` characters each, whose first number is at most
    /// `code`. They are in ascending order.
    const fn records_up_to(table: &[u8], width: usize, code: u32) -> usize {
        let mut low = 0;
        let mut high = table.len() / width;
        while low < high {
            let middle = (low + high) / 2;
            if number(table, middle * width, 4) <= code {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    /// Whether a character has the property that begins and ends at the table's numbers.
    pub(crate) const fn __has(property: &[u8], c: char) -> bool {
        records_up_to(property, 4, c as u32) % 2 == 1
    }

    /// What a character maps to, or `None` if it is not in the tables.
    fn image(runs: &[u8], special: &[u8], c: char) -> Option<Sequence<3>> {
        let code = c as u32;
        // SAFETY: the tables have scalar values.
        let char_at = |table, at, offset| unsafe { from_u32_unchecked(number(table, at, 4) + offset) };
        let entry = records_up_to(special, 16, code);
        if entry > 0 && number(special, (entry - 1) * 16, 4) == code {
            let chars = [1, 2, 3].map(|i| char_at(special, (entry - 1) * 16 + i * 4, 0));
            return Some(Sequence { chars, start: 0, end: if chars[2] == '\0' { 2 } else { 3 } });
        }
        let run = (records_up_to(runs, 11, code).checked_sub(1)?) * 11;
        let offset = code - number(runs, run, 4);
        let (count, stride) = (number(runs, run + 4, 2), number(runs, run + 6, 1));
        if offset % stride != 0 || offset / stride >= count {
            return None;
        }
        Some(Sequence { chars: [char_at(runs, run + 7, offset), '\0', '\0'], start: 0, end: 1 })
    }

    /// Up to `N` characters.
    #[derive(Clone)]
    struct Sequence<const N: usize> {
        chars: [char; N],
        start: usize,
        end: usize,
    }

    impl<const N: usize> Sequence<N> {
        fn one(c: char) -> Self {
            Sequence { chars: [c; N], start: 0, end: 1 }
        }
    }

    impl Sequence<10> {
        fn backslash(c: char) -> Self {
            let mut sequence = Self::one('\\');
            sequence.chars[1] = c;
            sequence.end = 2;
            sequence
        }

        /// The form `\u{..}` with as many hexadecimal digits as needed.
        fn unicode(c: char) -> Self {
            let mut sequence = Self::backslash('u');
            sequence.chars[2] = '{';
            let digits = (c as u32 | 1).ilog2() / 4 + 1;
            let mut end = 3;
            for i in (0..digits).rev() {
                let digit = (c as u32 >> (4 * i)) & 15;
                sequence.chars[end] = from_digit(digit, 16).unwrap();
                end += 1;
            }
            sequence.chars[end] = '}';
            sequence.end = end + 1;
            sequence
        }
    }

    macro_rules! sequences {
        ($($(#[$attr:meta])* $name:ident($n:literal) $($double_ended:ident)?;)*) => { $(
            $(#[$attr])*
            #[derive(Clone)]
            pub struct $name(Sequence<$n>);

            impl Iterator for $name {
                type Item = char;
                fn next(&mut self) -> Option<char> {
                    if self.0.start == self.0.end {
                        return None;
                    }
                    self.0.start += 1;
                    Some(self.0.chars[self.0.start - 1])
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    let len = self.0.end - self.0.start;
                    (len, Some(len))
                }
            }
            impl ExactSizeIterator for $name {}
            impl FusedIterator for $name {}
            impl crate::fmt::Display for $name {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    self.0.chars[self.0.start..self.0.end]
                        .iter()
                        .try_for_each(|&c| crate::fmt::Write::write_char(f, c))
                }
            }
            sequences!(@$($double_ended)? $name);
        )* };
        (@double_ended $name:ident) => {
            impl fmt::Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let left = &self.0.chars[self.0.start..self.0.end];
                    let left = fmt::from_fn(|f| f.debug_tuple("IntoIter").field(&left).finish());
                    let left = fmt::from_fn(|f| f.debug_tuple("CaseMappingIter").field(&left).finish());
                    f.debug_tuple(stringify!($name)).field(&left).finish()
                }
            }
            impl DoubleEndedIterator for $name {
                fn next_back(&mut self) -> Option<char> {
                    if self.0.start == self.0.end {
                        return None;
                    }
                    self.0.end -= 1;
                    Some(self.0.chars[self.0.end])
                }
            }
        };
        (@ $name:ident) => {
            impl fmt::Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let left = format_args!("'{self}'");
                    let left = fmt::from_fn(|f| f.debug_tuple("EscapeIterInner").field(&left).finish());
                    f.debug_tuple(stringify!($name)).field(&left).finish()
                }
            }
        };
    }
    sequences! {
        EscapeUnicode(10);
        EscapeDefault(10);
        EscapeDebug(10);
        ToLowercase(3) double_ended;
        ToUppercase(3) double_ended;
        #[unstable(feature = "titlecase")]
        ToTitlecase(3) double_ended;
        #[unstable(feature = "casefold")]
        ToCasefold(3) double_ended;
    }

    impl EscapeUnicode {
        pub(crate) fn __of(c: char) -> Self {
            EscapeUnicode(Sequence::unicode(c))
        }
    }

    impl EscapeDefault {
        pub(crate) fn __of(c: char) -> Self {
            EscapeDefault(match c {
                '\t' => Sequence::backslash('t'),
                '\r' => Sequence::backslash('r'),
                '\n' => Sequence::backslash('n'),
                '\\' | '\'' | '"' => Sequence::backslash(c),
                ' '..='~' => Sequence::one(c),
                _ => Sequence::unicode(c),
            })
        }
    }

    impl EscapeDebug {
        /// The escape in a literal, where the quotes of the other kind stay as they are.
        pub(crate) fn __of(c: char, single_quote: bool, double_quote: bool) -> Self {
            EscapeDebug(match c {
                '\0' => Sequence::backslash('0'),
                '\t' => Sequence::backslash('t'),
                '\r' => Sequence::backslash('r'),
                '\n' => Sequence::backslash('n'),
                '\\' => Sequence::backslash('\\'),
                '\'' if single_quote => Sequence::backslash('\''),
                '"' if double_quote => Sequence::backslash('"'),
                ' '..='~' => Sequence::one(c),
                _ if __has(tables::ESCAPED, c) => Sequence::unicode(c),
                _ => Sequence::one(c),
            })
        }
    }

    impl ToLowercase {
        pub(crate) fn __of(c: char) -> Self {
            if c.is_ascii() {
                return ToLowercase(Sequence::one(c.to_ascii_lowercase()));
            }
            let mapped = image(tables::TO_LOWER, tables::TO_LOWER_SPECIAL, c);
            ToLowercase(mapped.unwrap_or_else(|| Sequence::one(c)))
        }
    }

    impl ToUppercase {
        pub(crate) fn __of(c: char) -> Self {
            if c.is_ascii() {
                return ToUppercase(Sequence::one(c.to_ascii_uppercase()));
            }
            let mapped = image(tables::TO_UPPER, tables::TO_UPPER_SPECIAL, c);
            ToUppercase(mapped.unwrap_or_else(|| Sequence::one(c)))
        }
    }

    impl ToTitlecase {
        pub(crate) fn __of(c: char) -> Self {
            let mapped = image(tables::TO_TITLE, tables::TO_TITLE_SPECIAL, c);
            ToTitlecase(mapped.unwrap_or_else(|| ToUppercase::__of(c).0))
        }
    }

    impl ToCasefold {
        pub(crate) fn __of(c: char) -> Self {
            let mapped = image(tables::TO_FOLDED, tables::TO_FOLDED_SPECIAL, c);
            ToCasefold(mapped.unwrap_or_else(|| ToLowercase::__of(c).0))
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    #[unstable(feature = "titlecase")]
    pub enum CharCase {
        Lower = 0,
        Title = 2,
        Upper = 3,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct DecodeUtf16Error {
        code: u16,
    }

    impl DecodeUtf16Error {
        pub fn unpaired_surrogate(&self) -> u16 {
            self.code
        }
    }

    impl crate::fmt::Display for DecodeUtf16Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            write!(f, "unpaired surrogate found: {:x}", self.code)
        }
    }

    impl crate::error::Error for DecodeUtf16Error {}

    #[derive(Clone, Debug)]
    pub struct DecodeUtf16<I: Iterator<Item = u16>> {
        iter: I,
        /// A unit that was read to complete a pair and does not.
        next: Option<u16>,
    }

    pub fn decode_utf16<I: IntoIterator<Item = u16>>(iter: I) -> DecodeUtf16<I::IntoIter> {
        DecodeUtf16 { iter: iter.into_iter(), next: None }
    }

    impl<I: Iterator<Item = u16>> Iterator for DecodeUtf16<I> {
        type Item = Result<char, DecodeUtf16Error>;

        fn next(&mut self) -> Option<Result<char, DecodeUtf16Error>> {
            let code = self.next.take().or_else(|| self.iter.next())?;
            if let Some(c) = from_u32(code as u32) {
                return Some(Ok(c));
            }
            if code < 0xdc00
                && let Some(low) = self.iter.next()
            {
                if low >= 0xdc00 && low <= 0xdfff {
                    let pair = ((code & 0x3ff) as u32) << 10 | (low & 0x3ff) as u32;
                    // SAFETY: a surrogate pair is a scalar value.
                    return Some(Ok(unsafe { from_u32_unchecked(0x10000 + pair) }));
                }
                self.next = Some(low);
            }
            Some(Err(DecodeUtf16Error { code }))
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            let (low, high) = self.iter.size_hint();
            let (more_low, more_high) = match self.next {
                None => (0, 0),
                Some(code) if from_u32(code as u32).is_some() || high == Some(0) => (1, 1),
                // It can be the first unit of a pair.
                Some(_) => (0, 1),
            };
            (low.div_ceil(2) + more_low, high.and_then(|h| h.checked_add(more_high)))
        }
    }

    impl<I: Iterator<Item = u16> + FusedIterator> FusedIterator for DecodeUtf16<I> {}

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum CharErrorKind {
        EmptyString,
        TooManyChars,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ParseCharError {
        kind: CharErrorKind,
    }

    impl crate::fmt::Display for ParseCharError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(match self.kind {
                CharErrorKind::EmptyString => "cannot parse char from empty string",
                CharErrorKind::TooManyChars => "too many characters in string",
            })
        }
    }

    impl crate::error::Error for ParseCharError {}

    impl crate::str::FromStr for char {
        type Err = ParseCharError;
        fn from_str(s: &str) -> Result<char, ParseCharError> {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (None, _) => Err(ParseCharError { kind: CharErrorKind::EmptyString }),
                (Some(c), None) => Ok(c),
                _ => Err(ParseCharError { kind: CharErrorKind::TooManyChars }),
            }
        }
    }

    macro_rules! char_errors {
        ($($name:ident, $message:literal;)*) => { $(
            #[derive(Copy, Clone, Debug, PartialEq, Eq)]
            pub struct $name(pub(crate) ());
            impl crate::fmt::Display for $name {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    f.pad($message)
                }
            }
            impl crate::error::Error for $name {}
        )* };
    }
    char_errors! {
        CharTryFromError, "converted integer out of range for `char`";
        TryFromCharError, "unicode code point out of range";
    }
}

impl char {
    pub const MIN: char = '\0';
    pub const MAX: char = '\u{10ffff}';
    pub const MAX_LEN_UTF8: usize = 4;
    pub const MAX_LEN_UTF16: usize = 2;
    pub const REPLACEMENT_CHARACTER: char = '\u{fffd}';
    pub const UNICODE_VERSION: (u8, u8, u8) = crate::unicode_tables::VERSION;

    pub const fn from_u32(code: u32) -> Option<char> {
        crate::char::from_u32(code)
    }
    #[badc_checked]
    pub const unsafe fn from_u32_unchecked(code: u32) -> char {
        unsafe { crate::char::from_u32_unchecked(code) }
    }
    pub const fn from_digit(num: u32, radix: u32) -> Option<char> {
        crate::char::from_digit(num, radix)
    }
    pub fn decode_utf16<I: IntoIterator<Item = u16>>(iter: I) -> crate::char::DecodeUtf16<I::IntoIter> {
        crate::char::decode_utf16(iter)
    }

    #[inline]
    pub const fn to_digit(self, radix: u32) -> Option<u32> {
        assert!(
            radix >= 2 && radix <= 36,
            "to_digit: invalid radix -- radix must be in the range 2 to 36 inclusive"
        );
        // Other characters are far from both ranges, below them, too.
        let code = self as u32;
        let digit = match code.wrapping_sub('0' as u32) {
            digit @ 0..10 => digit,
            _ => match (code | 0x20).wrapping_sub('a' as u32) {
                letter @ 0..26 => letter + 10,
                _ => return None,
            },
        };
        if digit < radix { Some(digit) } else { None }
    }
    pub const fn is_digit(self, radix: u32) -> bool {
        self.to_digit(radix).is_some()
    }

    pub const fn len_utf8(self) -> usize {
        match self as u32 {
            0..0x80 => 1,
            0x80..0x800 => 2,
            0x800..0x10000 => 3,
            _ => 4,
        }
    }
    pub const fn len_utf16(self) -> usize {
        if self as u32 >= 0x10000 { 2 } else { 1 }
    }
    pub const fn encode_utf8(self, dst: &mut [u8]) -> &mut str {
        let code = self as u32;
        let len = self.len_utf8();
        if len > dst.len() {
            panic!("encode_utf8: the buffer is too small for the character");
        }
        if len == 1 {
            dst[0] = code as u8;
        } else {
            let mut i = len - 1;
            let mut rest = code;
            while i > 0 {
                dst[i] = 0x80 | (rest & 0x3f) as u8;
                rest >>= 6;
                i -= 1;
            }
            // As many of the high bits are set as there are bytes.
            dst[0] = !(0xff >> len) as u8 | rest as u8;
        }
        // SAFETY: the bytes encode one character.
        unsafe { crate::str::from_raw_parts_mut(dst.as_mut_ptr(), len) }
    }
    pub const fn encode_utf16(self, dst: &mut [u16]) -> &mut [u16] {
        let code = self as u32;
        let len = self.len_utf16();
        if len > dst.len() {
            panic!("encode_utf16: the buffer is too small for the character");
        }
        if len == 1 {
            dst[0] = code as u16;
        } else {
            dst[0] = 0xd800 | ((code - 0x10000) >> 10) as u16;
            dst[1] = 0xdc00 | (code & 0x3ff) as u16;
        }
        // SAFETY: the length was checked.
        unsafe { crate::slice::from_raw_parts_mut(dst.as_mut_ptr(), len) }
    }

    pub fn escape_unicode(self) -> crate::char::EscapeUnicode {
        crate::char::EscapeUnicode::__of(self)
    }
    pub fn escape_default(self) -> crate::char::EscapeDefault {
        crate::char::EscapeDefault::__of(self)
    }
    pub fn escape_debug(self) -> crate::char::EscapeDebug {
        crate::char::EscapeDebug::__of(self, true, true)
    }

    pub fn is_alphabetic(self) -> bool {
        self.is_ascii_alphabetic() || !self.is_ascii() && crate::char::__has(crate::unicode_tables::ALPHABETIC, self)
    }
    pub fn is_numeric(self) -> bool {
        self.is_ascii_digit() || !self.is_ascii() && crate::char::__has(crate::unicode_tables::NUMERIC, self)
    }
    pub fn is_alphanumeric(self) -> bool {
        self.is_alphabetic() || self.is_numeric()
    }
    pub const fn is_lowercase(self) -> bool {
        self.is_ascii_lowercase() || !self.is_ascii() && crate::char::__has(crate::unicode_tables::LOWERCASE, self)
    }
    pub const fn is_uppercase(self) -> bool {
        self.is_ascii_uppercase() || !self.is_ascii() && crate::char::__has(crate::unicode_tables::UPPERCASE, self)
    }
    #[unstable(feature = "titlecase")]
    pub fn is_titlecase(self) -> bool {
        crate::char::__has(crate::unicode_tables::TITLECASE, self)
    }
    #[unstable(feature = "titlecase")]
    pub fn case(self) -> Option<crate::char::CharCase> {
        if self.is_lowercase() {
            Some(crate::char::CharCase::Lower)
        } else if self.is_uppercase() {
            Some(crate::char::CharCase::Upper)
        } else if self.is_titlecase() {
            Some(crate::char::CharCase::Title)
        } else {
            None
        }
    }
    #[unstable(feature = "titlecase")]
    pub fn is_cased(self) -> bool {
        self.case().is_some()
    }
    #[unstable(feature = "case_ignorable")]
    pub fn is_case_ignorable(self) -> bool {
        crate::char::__has(crate::unicode_tables::CASE_IGNORABLE, self)
    }
    #[unstable(feature = "default_ignorable")]
    pub fn is_default_ignorable(self) -> bool {
        crate::char::__has(crate::unicode_tables::DEFAULT_IGNORABLE, self)
    }
    pub const fn is_whitespace(self) -> bool {
        matches!(
            self,
            '\t'..='\r'
                | ' '
                | '\u{85}'
                | '\u{a0}'
                | '\u{1680}'
                | '\u{2000}'..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
        )
    }
    pub const fn is_control(self) -> bool {
        matches!(self, '\0'..='\x1f' | '\x7f'..='\u{9f}')
    }

    pub fn to_lowercase(self) -> crate::char::ToLowercase {
        crate::char::ToLowercase::__of(self)
    }
    pub fn to_uppercase(self) -> crate::char::ToUppercase {
        crate::char::ToUppercase::__of(self)
    }
    #[unstable(feature = "titlecase")]
    pub fn to_titlecase(self) -> crate::char::ToTitlecase {
        crate::char::ToTitlecase::__of(self)
    }
    #[unstable(feature = "casefold")]
    pub fn to_casefold_unnormalized(self) -> crate::char::ToCasefold {
        crate::char::ToCasefold::__of(self)
    }

    pub const fn is_ascii(&self) -> bool {
        (*self as u32) < 0x80
    }
    pub const fn to_ascii_uppercase(&self) -> char {
        if self.is_ascii_lowercase() { (*self as u8 - 32) as char } else { *self }
    }
    pub const fn to_ascii_lowercase(&self) -> char {
        if self.is_ascii_uppercase() { (*self as u8 + 32) as char } else { *self }
    }
    pub const fn eq_ignore_ascii_case(&self, other: &char) -> bool {
        self.to_ascii_lowercase() == other.to_ascii_lowercase()
    }
    pub const fn make_ascii_uppercase(&mut self) {
        *self = self.to_ascii_uppercase();
    }
    pub const fn make_ascii_lowercase(&mut self) {
        *self = self.to_ascii_lowercase();
    }
    pub const fn is_ascii_alphabetic(&self) -> bool {
        matches!(*self, 'a'..='z' | 'A'..='Z')
    }
    pub const fn is_ascii_uppercase(&self) -> bool {
        matches!(*self, 'A'..='Z')
    }
    pub const fn is_ascii_lowercase(&self) -> bool {
        matches!(*self, 'a'..='z')
    }
    pub const fn is_ascii_alphanumeric(&self) -> bool {
        matches!(*self, '0'..='9' | 'a'..='z' | 'A'..='Z')
    }
    pub const fn is_ascii_digit(&self) -> bool {
        matches!(*self, '0'..='9')
    }
    #[unstable(feature = "is_ascii_octdigit")]
    pub const fn is_ascii_octdigit(&self) -> bool {
        matches!(*self, '0'..='7')
    }
    pub const fn is_ascii_hexdigit(&self) -> bool {
        matches!(*self, '0'..='9' | 'a'..='f' | 'A'..='F')
    }
    pub const fn is_ascii_punctuation(&self) -> bool {
        matches!(*self, '!'..='/' | ':'..='@' | '['..='`' | '{'..='~')
    }
    pub const fn is_ascii_graphic(&self) -> bool {
        matches!(*self, '!'..='~')
    }
    pub const fn is_ascii_whitespace(&self) -> bool {
        matches!(*self, '\t' | '\n' | '\x0c' | '\r' | ' ')
    }
    pub const fn is_ascii_control(&self) -> bool {
        matches!(*self, '\0'..='\x1f' | '\x7f')
    }
}
