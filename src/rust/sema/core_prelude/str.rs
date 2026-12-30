/// String slices.
pub mod str {
    use self::pattern::{DoubleEndedSearcher, Pattern, ReverseSearcher, Searcher};
    use crate::iter::FusedIterator;
    use crate::slice::SliceIndex;
    use crate::string::String;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct Utf8Error {
        valid_up_to: usize,
        /// The number of bytes that start no character; `None` if the input ends in one.
        error_len: Option<u8>,
    }

    impl Utf8Error {
        pub const fn valid_up_to(&self) -> usize {
            self.valid_up_to
        }
        pub const fn error_len(&self) -> Option<usize> {
            match self.error_len {
                Some(len) => Some(len as usize),
                None => None,
            }
        }
    }

    impl crate::fmt::Display for Utf8Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            let from = self.valid_up_to;
            match self.error_len {
                Some(len) => write!(f, "invalid utf-8 sequence of {len} bytes from index {from}"),
                None => write!(f, "incomplete utf-8 byte sequence from index {from}"),
            }
        }
    }

    impl crate::error::Error for Utf8Error {}

    /// The length of the sequence of two to four bytes at `i`, or the length of the error.
    const fn sequence_len(v: &[u8], i: usize) -> Result<usize, Option<u8>> {
        // The second byte excludes overlong forms, surrogates, and values over 0x10ffff.
        let (len, low, high) = match v[i] {
            0xc2..=0xdf => (2, 0x80, 0xbf),
            0xe0 => (3, 0xa0, 0xbf),
            0xed => (3, 0x80, 0x9f),
            0xe1..=0xef => (3, 0x80, 0xbf),
            0xf0 => (4, 0x90, 0xbf),
            0xf1..=0xf3 => (4, 0x80, 0xbf),
            0xf4 => (4, 0x80, 0x8f),
            _ => return Err(Some(1)),
        };
        if i + 1 >= v.len() {
            return Err(None);
        }
        if v[i + 1] < low || v[i + 1] > high {
            return Err(Some(1));
        }
        let mut k = 2;
        while k < len {
            if i + k >= v.len() {
                return Err(None);
            }
            if v[i + k] & 0xc0 != 0x80 {
                return Err(Some(k as u8));
            }
            k += 1;
        }
        Ok(len)
    }

    const LOW_BITS: u64 = 0x0101_0101_0101_0101;
    const HIGH_BITS: u64 = 0x8080_8080_8080_8080;

    /// The eight bytes at `i`, the first of them in the low bits on a little-endian target.
    #[inline]
    const unsafe fn word_at(v: &[u8], i: usize) -> u64 {
        unsafe { (v.as_ptr().add(i) as *const u64).read_unaligned() }
    }

    /// The position from `i` on of the first byte that is not ASCII.
    const fn skip_ascii(v: &[u8], mut i: usize) -> usize {
        // SAFETY: the word is in the slice.
        while i + 8 <= v.len() && unsafe { word_at(v, i) } & HIGH_BITS == 0 {
            i += 8;
        }
        while i < v.len() && v[i] < 0x80 {
            i += 1;
        }
        i
    }

    /// Whether a word has a byte that is zero (Warren, Hacker's Delight, 6-1).
    #[inline]
    const fn has_zero_byte(word: u64) -> bool {
        word.wrapping_sub(LOW_BITS) & !word & HIGH_BITS != 0
    }

    /// The first position of a byte.
    fn memchr(byte: u8, v: &[u8]) -> Option<usize> {
        let repeated = LOW_BITS * byte as u64;
        let mut i = 0;
        // SAFETY: the word is in the slice.
        while i + 8 <= v.len() && !has_zero_byte(unsafe { word_at(v, i) } ^ repeated) {
            i += 8;
        }
        while i < v.len() {
            if v[i] == byte {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// The last position of a byte.
    fn memrchr(byte: u8, v: &[u8]) -> Option<usize> {
        let repeated = LOW_BITS * byte as u64;
        let mut i = v.len();
        // SAFETY: the word is in the slice.
        while i >= 8 && !has_zero_byte(unsafe { word_at(v, i - 8) } ^ repeated) {
            i -= 8;
        }
        while i > 0 {
            i -= 1;
            if v[i] == byte {
                return Some(i);
            }
        }
        None
    }

    impl str {
        pub const fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> { from_utf8(v) }
        pub const fn from_utf8_mut(v: &mut [u8]) -> Result<&mut str, Utf8Error> { from_utf8_mut(v) }
        pub const unsafe fn from_utf8_unchecked(v: &[u8]) -> &str {
            unsafe { from_utf8_unchecked(v) }
        }
        pub const unsafe fn from_utf8_unchecked_mut(v: &mut [u8]) -> &mut str {
            unsafe { from_utf8_unchecked_mut(v) }
        }
    }

    pub const fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> {
        let mut i = skip_ascii(v, 0);
        while i < v.len() {
            match sequence_len(v, i) {
                Ok(len) => i = skip_ascii(v, i + len),
                Err(error_len) => return Err(Utf8Error { valid_up_to: i, error_len }),
            }
        }
        // SAFETY: every sequence was checked.
        Ok(unsafe { from_utf8_unchecked(v) })
    }

    pub const fn from_utf8_mut(v: &mut [u8]) -> Result<&mut str, Utf8Error> {
        match from_utf8(v) {
            // SAFETY: every sequence was checked.
            Ok(_) => Ok(unsafe { from_utf8_unchecked_mut(v) }),
            Err(e) => Err(e),
        }
    }

    pub const unsafe fn from_utf8_unchecked(v: &[u8]) -> &str {
        unsafe { crate::mem::transmute(v) }
    }

    pub const unsafe fn from_utf8_unchecked_mut(v: &mut [u8]) -> &mut str {
        unsafe { &mut *(v as *mut [u8] as *mut str) }
    }

    #[unstable(feature = "str_from_raw_parts")]
    pub const unsafe fn from_raw_parts<'a>(ptr: *const u8, len: usize) -> &'a str {
        unsafe { from_utf8_unchecked(crate::slice::from_raw_parts(ptr, len)) }
    }

    #[unstable(feature = "str_from_raw_parts")]
    pub const unsafe fn from_raw_parts_mut<'a>(ptr: *mut u8, len: usize) -> &'a mut str {
        unsafe { from_utf8_unchecked_mut(crate::slice::from_raw_parts_mut(ptr, len)) }
    }

    pub unsafe fn from_boxed_utf8_unchecked(v: crate::boxed::Box<[u8]>) -> crate::boxed::Box<str> {
        unsafe { crate::boxed::Box::from_raw(crate::boxed::Box::into_raw(v) as *mut str) }
    }

    /// The bounds must be character boundaries of the string in ascending order.
    #[inline]
    const unsafe fn part(s: &str, start: usize, end: usize) -> &str {
        unsafe { from_raw_parts(s.as_ptr().add(start), end - start) }
    }

    /// The six bits that a continuation byte adds.
    #[inline]
    fn low_six(v: &[u8], i: usize) -> u32 {
        (v[i] & 0x3f) as u32
    }

    /// The first character and its length.
    #[inline]
    fn first_char(s: &str) -> Option<(char, usize)> {
        let v = s.as_bytes();
        if v.is_empty() {
            return None;
        }
        let first = v[0] as u32;
        let (code, len) = if first < 0x80 {
            (first, 1)
        } else if first < 0xe0 {
            ((first & 0x1f) << 6 | low_six(v, 1), 2)
        } else if first < 0xf0 {
            ((first & 0xf) << 12 | low_six(v, 1) << 6 | low_six(v, 2), 3)
        } else {
            ((first & 7) << 18 | low_six(v, 1) << 12 | low_six(v, 2) << 6 | low_six(v, 3), 4)
        };
        // SAFETY: the bytes of a string are valid UTF-8.
        Some((unsafe { crate::char::from_u32_unchecked(code) }, len))
    }

    /// The last character and its length.
    #[inline]
    fn last_char(s: &str) -> Option<(char, usize)> {
        let v = s.as_bytes();
        let mut start = v.len();
        while start > 0 {
            start -= 1;
            if v[start] & 0xc0 != 0x80 {
                break;
            }
        }
        // SAFETY: the byte at `start` begins a character.
        first_char(unsafe { part(s, start, v.len()) })
    }

    pub trait FromStr: Sized {
        type Err;
        fn from_str(s: &str) -> Result<Self, Self::Err>;
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    #[non_exhaustive]
    pub struct ParseBoolError;

    impl crate::fmt::Display for ParseBoolError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad("provided string was not `true` or `false`")
        }
    }

    impl crate::error::Error for ParseBoolError {}

    impl FromStr for bool {
        type Err = ParseBoolError;
        fn from_str(s: &str) -> Result<bool, ParseBoolError> {
            match s {
                "true" => Ok(true),
                "false" => Ok(false),
                _ => Err(ParseBoolError),
            }
        }
    }

    /// A valid part and the invalid bytes after it.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Utf8Chunk<'a> {
        valid: &'a str,
        invalid: &'a [u8],
    }

    impl<'a> Utf8Chunk<'a> {
        pub fn valid(&self) -> &'a str {
            self.valid
        }
        pub fn invalid(&self) -> &'a [u8] {
            self.invalid
        }
    }

    #[derive(Clone)]
    pub struct Utf8Chunks<'a> {
        source: &'a [u8],
    }

    impl<'a> Utf8Chunks<'a> {
        pub(crate) fn __new(source: &'a [u8]) -> Self {
            Utf8Chunks { source }
        }
    }

    impl<'a> Iterator for Utf8Chunks<'a> {
        type Item = Utf8Chunk<'a>;
        fn next(&mut self) -> Option<Utf8Chunk<'a>> {
            if self.source.is_empty() {
                return None;
            }
            let (valid, invalid) = match from_utf8(self.source) {
                Ok(_) => (self.source.len(), 0),
                Err(e) => {
                    let rest = self.source.len() - e.valid_up_to;
                    (e.valid_up_to, e.error_len().unwrap_or(rest))
                }
            };
            let (chunk, rest) = self.source.split_at(valid + invalid);
            self.source = rest;
            let (valid, invalid) = chunk.split_at(valid);
            // SAFETY: the first part was checked.
            Some(Utf8Chunk { valid: unsafe { from_utf8_unchecked(valid) }, invalid })
        }
    }

    impl FusedIterator for Utf8Chunks<'_> {}

    impl crate::fmt::Debug for Utf8Chunks<'_> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.write_str("Utf8Chunks { source: \"")?;
            for chunk in self.clone() {
                crate::fmt::Display::fmt(&chunk.valid.escape_debug(), f)?;
                for b in chunk.invalid {
                    write!(f, "\\x{b:02X}")?;
                }
            }
            f.write_str("\" }")
        }
    }
    /// Searching a string for a character, a set of characters, or a string.
    #[unstable(feature = "pattern")]
    pub mod pattern {
        use super::{first_char, last_char, memchr, memrchr, part};

        /// A part of the haystack that a searcher has looked at.
        #[derive(Copy, Clone, Eq, PartialEq, Debug)]
        #[unstable(feature = "pattern")]
        pub enum SearchStep {
            Match(usize, usize),
            Reject(usize, usize),
            Done,
        }

        /// Reports the haystack from its start on in adjacent steps, whose ends are on
        /// character boundaries.
        #[unstable(feature = "pattern")]
        pub unsafe trait Searcher<'a> {
            fn haystack(&self) -> &'a str;
            fn next(&mut self) -> SearchStep;
            fn next_match(&mut self) -> Option<(usize, usize)> {
                loop {
                    match self.next() {
                        SearchStep::Match(start, end) => return Some((start, end)),
                        SearchStep::Reject(..) => {}
                        SearchStep::Done => return None,
                    }
                }
            }
            fn next_reject(&mut self) -> Option<(usize, usize)> {
                loop {
                    match self.next() {
                        SearchStep::Reject(start, end) => return Some((start, end)),
                        SearchStep::Match(..) => {}
                        SearchStep::Done => return None,
                    }
                }
            }
        }

        /// Reports the haystack from its end on.
        #[unstable(feature = "pattern")]
        pub unsafe trait ReverseSearcher<'a>: Searcher<'a> {
            fn next_back(&mut self) -> SearchStep;
            fn next_match_back(&mut self) -> Option<(usize, usize)> {
                loop {
                    match self.next_back() {
                        SearchStep::Match(start, end) => return Some((start, end)),
                        SearchStep::Reject(..) => {}
                        SearchStep::Done => return None,
                    }
                }
            }
            fn next_reject_back(&mut self) -> Option<(usize, usize)> {
                loop {
                    match self.next_back() {
                        SearchStep::Reject(start, end) => return Some((start, end)),
                        SearchStep::Match(..) => {}
                        SearchStep::Done => return None,
                    }
                }
            }
        }

        /// A searcher that finds the same matches from both ends.
        #[unstable(feature = "pattern")]
        pub trait DoubleEndedSearcher<'a>: ReverseSearcher<'a> {}

        /// A pattern with a UTF-8 text.
        #[derive(Clone, Copy, Eq, PartialEq, Debug)]
        #[unstable(feature = "pattern")]
        pub enum Utf8Pattern<'a> {
            StringPattern(&'a [u8]),
            CharPattern(char),
        }

        /// What the search functions of `str` look for.
        #[unstable(feature = "pattern")]
        pub trait Pattern: Sized {
            type Searcher<'a>: Searcher<'a>;

            fn into_searcher(self, haystack: &str) -> Self::Searcher<'_>;

            fn is_contained_in(self, haystack: &str) -> bool {
                self.into_searcher(haystack).next_match().is_some()
            }

            fn is_prefix_of(self, haystack: &str) -> bool {
                matches!(self.into_searcher(haystack).next(), SearchStep::Match(0, _))
            }

            fn is_suffix_of<'a>(self, haystack: &'a str) -> bool
            where
                Self::Searcher<'a>: ReverseSearcher<'a>,
            {
                match self.into_searcher(haystack).next_back() {
                    SearchStep::Match(_, end) => end == haystack.len(),
                    _ => false,
                }
            }

            fn strip_prefix_of(self, haystack: &str) -> Option<&str> {
                match self.into_searcher(haystack).next() {
                    // SAFETY: a searcher reports character boundaries.
                    SearchStep::Match(0, end) => Some(unsafe { part(haystack, end, haystack.len()) }),
                    _ => None,
                }
            }

            fn strip_suffix_of<'a>(self, haystack: &'a str) -> Option<&'a str>
            where
                Self::Searcher<'a>: ReverseSearcher<'a>,
            {
                match self.into_searcher(haystack).next_back() {
                    // SAFETY: a searcher reports character boundaries.
                    SearchStep::Match(start, end) if end == haystack.len() => {
                        Some(unsafe { part(haystack, 0, start) })
                    }
                    _ => None,
                }
            }

            fn as_utf8_pattern(&self) -> Option<Utf8Pattern<'_>> {
                None
            }
        }

        mod char_set {
            use super::super::{first_char, last_char, part};
            use super::{DoubleEndedSearcher, ReverseSearcher, SearchStep, Searcher, step};

            /// A set of characters, which matches one character at a time.
            pub trait CharSet {
                fn has(&mut self, c: char) -> bool;
            }

            impl<F: FnMut(char) -> bool> CharSet for F {
                #[inline]
                fn has(&mut self, c: char) -> bool {
                    self(c)
                }
            }

            impl<const N: usize> CharSet for [char; N] {
                #[inline]
                fn has(&mut self, c: char) -> bool {
                    self.contains(&c)
                }
            }

            impl<const N: usize> CharSet for &[char; N] {
                #[inline]
                fn has(&mut self, c: char) -> bool {
                    self.contains(&c)
                }
            }

            impl CharSet for &[char] {
                #[inline]
                fn has(&mut self, c: char) -> bool {
                    self.contains(&c)
                }
            }

            #[derive(Clone)]
            pub struct CharSetSearcher<'a, S> {
                pub(super) haystack: &'a str,
                /// The bounds of the part without a step yet.
                pub(super) front: usize,
                pub(super) back: usize,
                pub(super) set: S,
            }

            impl<S> crate::fmt::Debug for CharSetSearcher<'_, S> {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    f.debug_struct("CharSetSearcher")
                        .field("haystack", &self.haystack)
                        .field("front", &self.front)
                        .field("back", &self.back)
                        .finish()
                }
            }

            unsafe impl<'a, S: CharSet> Searcher<'a> for CharSetSearcher<'a, S> {
                fn haystack(&self) -> &'a str {
                    self.haystack
                }

                #[inline]
                fn next(&mut self) -> SearchStep {
                    let start = self.front;
                    // SAFETY: both bounds are character boundaries.
                    match first_char(unsafe { part(self.haystack, start, self.back) }) {
                        Some((c, width)) => {
                            self.front = start + width;
                            step(self.set.has(c), start, start + width)
                        }
                        None => SearchStep::Done,
                    }
                }
            }

            unsafe impl<'a, S: CharSet> ReverseSearcher<'a> for CharSetSearcher<'a, S> {
                #[inline]
                fn next_back(&mut self) -> SearchStep {
                    let end = self.back;
                    // SAFETY: both bounds are character boundaries.
                    match last_char(unsafe { part(self.haystack, self.front, end) }) {
                        Some((c, width)) => {
                            self.back = end - width;
                            step(self.set.has(c), end - width, end)
                        }
                        None => SearchStep::Done,
                    }
                }
            }

            impl<'a, S: CharSet> DoubleEndedSearcher<'a> for CharSetSearcher<'a, S> {}
        }
        use self::char_set::{CharSet, CharSetSearcher};

        #[unstable(feature = "pattern")]
        pub type CharPredicateSearcher<'a, F> = CharSetSearcher<'a, F>;
        #[unstable(feature = "pattern")]
        pub type CharArraySearcher<'a, const N: usize> = CharSetSearcher<'a, [char; N]>;
        #[unstable(feature = "pattern")]
        pub type CharArrayRefSearcher<'a, 'b, const N: usize> = CharSetSearcher<'a, &'b [char; N]>;
        #[unstable(feature = "pattern")]
        pub type CharSliceSearcher<'a, 'b> = CharSetSearcher<'a, &'b [char]>;

        #[inline]
        fn step(is_match: bool, start: usize, end: usize) -> SearchStep {
            if is_match { SearchStep::Match(start, end) } else { SearchStep::Reject(start, end) }
        }

        macro_rules! char_set_pattern {
            () => {
                type Searcher<'a> = CharSetSearcher<'a, Self>;
                fn into_searcher(self, haystack: &str) -> CharSetSearcher<'_, Self> {
                    CharSetSearcher { haystack, front: 0, back: haystack.len(), set: self }
                }
            };
        }

        impl<F: FnMut(char) -> bool> Pattern for F {
            char_set_pattern!();
        }
        impl<const N: usize> Pattern for [char; N] {
            char_set_pattern!();
        }
        impl<const N: usize> Pattern for &[char; N] {
            char_set_pattern!();
        }
        impl Pattern for &[char] {
            char_set_pattern!();
        }

        #[derive(Clone, Debug)]
        #[unstable(feature = "pattern")]
        pub struct CharSearcher<'a> {
            haystack: &'a str,
            front: usize,
            back: usize,
            needle: char,
        }

        unsafe impl<'a> Searcher<'a> for CharSearcher<'a> {
            fn haystack(&self) -> &'a str {
                self.haystack
            }

            #[inline]
            fn next(&mut self) -> SearchStep {
                let start = self.front;
                // SAFETY: both bounds are character boundaries.
                match first_char(unsafe { part(self.haystack, start, self.back) }) {
                    Some((c, width)) => {
                        self.front = start + width;
                        step(c == self.needle, start, start + width)
                    }
                    None => SearchStep::Done,
                }
            }

            /// Looks for the last byte of the character, which few other characters share.
            fn next_match(&mut self) -> Option<(usize, usize)> {
                let mut buffer = [0; 4];
                let needle = self.needle.encode_utf8(&mut buffer).as_bytes();
                let last = needle.len() - 1;
                let bytes = self.haystack.as_bytes();
                let mut from = self.front;
                while let Some(i) = memchr(needle[last], &bytes[from..self.back]) {
                    let end = from + i + 1;
                    if end - self.front > last && bytes[end - 1 - last..end] == *needle {
                        self.front = end;
                        return Some((end - 1 - last, end));
                    }
                    from = end;
                }
                self.front = self.back;
                None
            }
        }

        unsafe impl<'a> ReverseSearcher<'a> for CharSearcher<'a> {
            #[inline]
            fn next_back(&mut self) -> SearchStep {
                let end = self.back;
                // SAFETY: both bounds are character boundaries.
                match last_char(unsafe { part(self.haystack, self.front, end) }) {
                    Some((c, width)) => {
                        self.back = end - width;
                        step(c == self.needle, end - width, end)
                    }
                    None => SearchStep::Done,
                }
            }

            fn next_match_back(&mut self) -> Option<(usize, usize)> {
                let mut buffer = [0; 4];
                let needle = self.needle.encode_utf8(&mut buffer).as_bytes();
                let last = needle.len() - 1;
                let bytes = self.haystack.as_bytes();
                let mut to = self.back;
                while let Some(i) = memrchr(needle[last], &bytes[self.front..to]) {
                    let end = self.front + i + 1;
                    if end - self.front > last && bytes[end - 1 - last..end] == *needle {
                        self.back = end - 1 - last;
                        return Some((end - 1 - last, end));
                    }
                    to = end - 1;
                }
                self.back = self.front;
                None
            }
        }

        impl<'a> DoubleEndedSearcher<'a> for CharSearcher<'a> {}

        impl Pattern for char {
            type Searcher<'a> = CharSearcher<'a>;

            fn into_searcher(self, haystack: &str) -> CharSearcher<'_> {
                CharSearcher { haystack, front: 0, back: haystack.len(), needle: self }
            }

            fn is_prefix_of(self, haystack: &str) -> bool {
                self.encode_utf8(&mut [0; 4]).is_prefix_of(haystack)
            }

            fn is_suffix_of<'a>(self, haystack: &'a str) -> bool
            where
                CharSearcher<'a>: ReverseSearcher<'a>,
            {
                self.encode_utf8(&mut [0; 4]).is_suffix_of(haystack)
            }

            fn strip_prefix_of(self, haystack: &str) -> Option<&str> {
                self.encode_utf8(&mut [0; 4]).strip_prefix_of(haystack)
            }

            fn strip_suffix_of<'a>(self, haystack: &'a str) -> Option<&'a str>
            where
                CharSearcher<'a>: ReverseSearcher<'a>,
            {
                self.encode_utf8(&mut [0; 4]).strip_suffix_of(haystack)
            }

            fn as_utf8_pattern(&self) -> Option<Utf8Pattern<'_>> {
                Some(Utf8Pattern::CharPattern(*self))
            }
        }

        /// The two-way string matching of Crochemore and Perrin (1991), which takes linear
        /// time and constant space. With `BACK` both strings are read from the end.
        #[derive(Clone, Debug)]
        struct TwoWay<const BACK: bool> {
            /// Where the needle is cut: the right part is compared first.
            split: usize,
            /// How far the window moves if only the left part differs.
            period: usize,
            /// How much of the needle matches already after such a move.
            overlap: usize,
            /// The low six bits of every byte of the needle.
            bytes: u64,
        }

        impl<const BACK: bool> TwoWay<BACK> {
            #[inline]
            fn at(s: &[u8], i: usize) -> u8 {
                if BACK { s[s.len() - 1 - i] } else { s[i] }
            }

            /// The start and the period of the largest suffix, for bytes in ascending or
            /// descending order.
            fn maximal_suffix(needle: &[u8], descending: bool) -> (usize, usize) {
                let (mut start, mut candidate, mut offset, mut period) = (0, 1, 0, 1);
                while candidate + offset < needle.len() {
                    let new = Self::at(needle, candidate + offset);
                    let old = Self::at(needle, start + offset);
                    if new == old {
                        if offset + 1 == period {
                            candidate += period;
                            offset = 0;
                        } else {
                            offset += 1;
                        }
                    } else if (new < old) != descending {
                        candidate += offset + 1;
                        offset = 0;
                        period = candidate - start;
                    } else {
                        start = candidate;
                        candidate += 1;
                        offset = 0;
                        period = 1;
                    }
                }
                (start, period)
            }

            fn new(needle: &[u8]) -> Self {
                let n = needle.len();
                let ascending = Self::maximal_suffix(needle, false);
                let descending = Self::maximal_suffix(needle, true);
                let (split, period) = if ascending.0 > descending.0 { ascending } else { descending };
                let mut bytes = 0;
                for &b in needle {
                    bytes |= 1u64 << (b & 63);
                }
                let is_periodic = split + period <= n
                    && (0..split).all(|i| Self::at(needle, i) == Self::at(needle, i + period));
                if is_periodic {
                    TwoWay { split, period, overlap: n - period, bytes }
                } else {
                    // A lower bound of the period.
                    let period = crate::cmp::max(split, n - split) + 1;
                    TwoWay { split, period, overlap: 0, bytes }
                }
            }

            /// The first position from `pos` on at which the text has the needle.
            fn find(&self, text: &[u8], needle: &[u8], mut pos: usize) -> Option<usize> {
                let n = needle.len();
                let mut known = 0;
                while pos + n <= text.len() {
                    if self.bytes >> (Self::at(text, pos + n - 1) & 63) & 1 == 0 {
                        pos += n;
                        known = 0;
                        continue;
                    }
                    let mut i = crate::cmp::max(known, self.split);
                    while i < n && Self::at(needle, i) == Self::at(text, pos + i) {
                        i += 1;
                    }
                    if i < n {
                        pos += i - self.split + 1;
                        known = 0;
                        continue;
                    }
                    let mut i = self.split;
                    while i > known && Self::at(needle, i - 1) == Self::at(text, pos + i - 1) {
                        i -= 1;
                    }
                    if i <= known {
                        return Some(pos);
                    }
                    pos += self.period;
                    known = self.overlap;
                }
                None
            }
        }

        /// The progress of a string search from one end, in bytes from that end.
        #[derive(Clone, Debug)]
        struct StrSearch<const BACK: bool> {
            pos: usize,
            tables: Option<TwoWay<BACK>>,
            /// For an empty needle: the position is reported as a match already.
            matched: bool,
            finished: bool,
        }

        impl<const BACK: bool> StrSearch<BACK> {
            const fn new() -> Self {
                StrSearch { pos: 0, tables: None, matched: false, finished: false }
            }

            /// The positions of the next match.
            fn next_match(&mut self, haystack: &str, needle: &str) -> Option<(usize, usize)> {
                if needle.is_empty() {
                    loop {
                        match self.next(haystack, needle) {
                            SearchStep::Match(start, end) => return Some((start, end)),
                            SearchStep::Reject(..) => {}
                            SearchStep::Done => return None,
                        }
                    }
                }
                match self.find(haystack.as_bytes(), needle.as_bytes()) {
                    Some(start) => {
                        self.pos = start + needle.len();
                        Some((start, self.pos))
                    }
                    None => {
                        self.pos = haystack.len();
                        None
                    }
                }
            }

            fn find(&mut self, haystack: &[u8], needle: &[u8]) -> Option<usize> {
                if let [byte] = *needle {
                    let found = if BACK {
                        let rest = &haystack[..haystack.len() - self.pos];
                        memrchr(byte, rest).map(|i| rest.len() - 1 - i)
                    } else {
                        memchr(byte, &haystack[self.pos..])
                    };
                    return found.map(|i| self.pos + i);
                }
                self.tables.get_or_insert_with(|| TwoWay::new(needle)).find(haystack, needle, self.pos)
            }

            fn next(&mut self, haystack: &str, needle: &str) -> SearchStep {
                let start = self.pos;
                if needle.is_empty() {
                    if self.finished {
                        return SearchStep::Done;
                    }
                    self.matched = !self.matched;
                    if self.matched {
                        return SearchStep::Match(start, start);
                    }
                    // SAFETY: the position is a character boundary.
                    let next = if BACK {
                        last_char(unsafe { part(haystack, 0, haystack.len() - start) })
                    } else {
                        first_char(unsafe { part(haystack, start, haystack.len()) })
                    };
                    return match next {
                        Some((_, width)) => {
                            self.pos = start + width;
                            SearchStep::Reject(start, self.pos)
                        }
                        None => {
                            self.finished = true;
                            SearchStep::Done
                        }
                    };
                }
                if start == haystack.len() {
                    return SearchStep::Done;
                }
                match self.find(haystack.as_bytes(), needle.as_bytes()) {
                    Some(found) if found == start => {
                        self.pos = start + needle.len();
                        SearchStep::Match(start, self.pos)
                    }
                    found => {
                        self.pos = found.unwrap_or(haystack.len());
                        SearchStep::Reject(start, self.pos)
                    }
                }
            }
        }

        /// The searches from the two ends do not affect each other.
        #[derive(Clone, Debug)]
        #[unstable(feature = "pattern")]
        pub struct StrSearcher<'a, 'b> {
            haystack: &'a str,
            needle: &'b str,
            forward: StrSearch<false>,
            backward: StrSearch<true>,
        }

        unsafe impl<'a, 'b> Searcher<'a> for StrSearcher<'a, 'b> {
            fn haystack(&self) -> &'a str {
                self.haystack
            }

            fn next(&mut self) -> SearchStep {
                self.forward.next(self.haystack, self.needle)
            }

            fn next_match(&mut self) -> Option<(usize, usize)> {
                self.forward.next_match(self.haystack, self.needle)
            }
        }

        unsafe impl<'a, 'b> ReverseSearcher<'a> for StrSearcher<'a, 'b> {
            fn next_back(&mut self) -> SearchStep {
                let len = self.haystack.len();
                match self.backward.next(self.haystack, self.needle) {
                    SearchStep::Match(start, end) => SearchStep::Match(len - end, len - start),
                    SearchStep::Reject(start, end) => SearchStep::Reject(len - end, len - start),
                    SearchStep::Done => SearchStep::Done,
                }
            }

            fn next_match_back(&mut self) -> Option<(usize, usize)> {
                let len = self.haystack.len();
                let found = self.backward.next_match(self.haystack, self.needle);
                found.map(|(start, end)| (len - end, len - start))
            }
        }

        impl<'b> Pattern for &'b str {
            type Searcher<'a> = StrSearcher<'a, 'b>;

            fn into_searcher(self, haystack: &str) -> StrSearcher<'_, 'b> {
                StrSearcher {
                    haystack,
                    needle: self,
                    forward: StrSearch::new(),
                    backward: StrSearch::new(),
                }
            }

            fn is_prefix_of(self, haystack: &str) -> bool {
                haystack.as_bytes().starts_with(self.as_bytes())
            }

            fn is_suffix_of<'a>(self, haystack: &'a str) -> bool
            where
                StrSearcher<'a, 'b>: ReverseSearcher<'a>,
            {
                haystack.as_bytes().ends_with(self.as_bytes())
            }

            fn strip_prefix_of(self, haystack: &str) -> Option<&str> {
                if self.is_prefix_of(haystack) {
                    // SAFETY: a character of the haystack ends where the prefix ends.
                    Some(unsafe { part(haystack, self.len(), haystack.len()) })
                } else {
                    None
                }
            }

            fn strip_suffix_of<'a>(self, haystack: &'a str) -> Option<&'a str>
            where
                StrSearcher<'a, 'b>: ReverseSearcher<'a>,
            {
                if self.is_suffix_of(haystack) {
                    // SAFETY: a character of the haystack starts where the suffix starts.
                    Some(unsafe { part(haystack, 0, haystack.len() - self.len()) })
                } else {
                    None
                }
            }

            fn as_utf8_pattern(&self) -> Option<Utf8Pattern<'_>> {
                Some(Utf8Pattern::StringPattern(self.as_bytes()))
            }
        }

        /// The functions of a pattern that stands for the string slice `$text`.
        macro_rules! string_pattern {
            ($self:ident => $text:expr) => {
                type Searcher<'a> = StrSearcher<'a, 'b>;
                fn into_searcher($self, haystack: &str) -> StrSearcher<'_, 'b> {
                    $text.into_searcher(haystack)
                }
                fn is_prefix_of($self, haystack: &str) -> bool {
                    $text.is_prefix_of(haystack)
                }
                fn is_suffix_of<'a>($self, haystack: &'a str) -> bool
                where
                    StrSearcher<'a, 'b>: ReverseSearcher<'a>,
                {
                    $text.is_suffix_of(haystack)
                }
                fn strip_prefix_of($self, haystack: &str) -> Option<&str> {
                    $text.strip_prefix_of(haystack)
                }
                fn strip_suffix_of<'a>($self, haystack: &'a str) -> Option<&'a str>
                where
                    StrSearcher<'a, 'b>: ReverseSearcher<'a>,
                {
                    $text.strip_suffix_of(haystack)
                }
                fn as_utf8_pattern(&$self) -> Option<Utf8Pattern<'_>> {
                    Some(Utf8Pattern::StringPattern($self.as_bytes()))
                }
            };
        }

        impl<'b, 'c> Pattern for &'c &'b str {
            string_pattern!(self => (*self));
        }
        impl<'b> Pattern for &'b crate::string::String {
            string_pattern!(self => self.as_str());
        }
    }

    #[derive(Clone)]
    pub struct Chars<'a> {
        rest: &'a str,
    }

    impl<'a> Chars<'a> {
        pub fn as_str(&self) -> &'a str {
            self.rest
        }
    }

    impl Iterator for Chars<'_> {
        type Item = char;
        #[inline]
        fn next(&mut self) -> Option<char> {
            let (c, len) = first_char(self.rest)?;
            // SAFETY: the first character ends at `len`.
            self.rest = unsafe { part(self.rest, len, self.rest.len()) };
            Some(c)
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let len = self.rest.len();
            (len.div_ceil(4), Some(len))
        }
        fn count(self) -> usize {
            self.rest.as_bytes().iter().filter(|&&b| b & 0xc0 != 0x80).count()
        }
        fn last(mut self) -> Option<char> {
            self.next_back()
        }
    }

    impl DoubleEndedIterator for Chars<'_> {
        #[inline]
        fn next_back(&mut self) -> Option<char> {
            let (c, len) = last_char(self.rest)?;
            // SAFETY: the last character starts there.
            self.rest = unsafe { part(self.rest, 0, self.rest.len() - len) };
            Some(c)
        }
    }

    impl FusedIterator for Chars<'_> {}

    impl crate::fmt::Debug for Chars<'_> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.write_str("Chars(")?;
            f.debug_list().entries(self.clone()).finish()?;
            f.write_str(")")
        }
    }

    #[derive(Clone, Debug)]
    pub struct CharIndices<'a> {
        front_offset: usize,
        iter: Chars<'a>,
    }

    impl<'a> CharIndices<'a> {
        pub fn as_str(&self) -> &'a str {
            self.iter.as_str()
        }
        pub fn offset(&self) -> usize {
            self.front_offset
        }
    }

    impl Iterator for CharIndices<'_> {
        type Item = (usize, char);
        #[inline]
        fn next(&mut self) -> Option<(usize, char)> {
            let index = self.front_offset;
            let before = self.iter.rest.len();
            let c = self.iter.next()?;
            self.front_offset += before - self.iter.rest.len();
            Some((index, c))
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
        fn count(self) -> usize {
            self.iter.count()
        }
        fn last(mut self) -> Option<(usize, char)> {
            self.next_back()
        }
    }

    impl DoubleEndedIterator for CharIndices<'_> {
        #[inline]
        fn next_back(&mut self) -> Option<(usize, char)> {
            let c = self.iter.next_back()?;
            Some((self.front_offset + self.iter.rest.len(), c))
        }
    }

    impl FusedIterator for CharIndices<'_> {}

    #[derive(Clone, Debug)]
    pub struct Bytes<'a>(crate::iter::Copied<crate::slice::Iter<'a, u8>>);

    impl Iterator for Bytes<'_> {
        type Item = u8;
        #[inline]
        fn next(&mut self) -> Option<u8> {
            self.0.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.0.size_hint()
        }
        fn count(self) -> usize {
            self.0.count()
        }
        fn last(self) -> Option<u8> {
            self.0.last()
        }
        fn nth(&mut self, n: usize) -> Option<u8> {
            self.0.nth(n)
        }
    }

    impl DoubleEndedIterator for Bytes<'_> {
        #[inline]
        fn next_back(&mut self) -> Option<u8> {
            self.0.next_back()
        }
        fn nth_back(&mut self, n: usize) -> Option<u8> {
            self.0.nth_back(n)
        }
    }

    impl ExactSizeIterator for Bytes<'_> {
        fn len(&self) -> usize {
            self.0.len()
        }
    }

    impl FusedIterator for Bytes<'_> {}

    /// The parts of a string between the matches of a pattern.
    struct SplitInternal<'a, P: Pattern> {
        /// The bounds of the part that is not split yet.
        start: usize,
        end: usize,
        matcher: P::Searcher<'a>,
        /// Whether an empty part at the end counts.
        allow_trailing_empty: bool,
        finished: bool,
    }

    impl<'a, P: Pattern> SplitInternal<'a, P> {
        fn new(s: &'a str, pat: P, allow_trailing_empty: bool) -> Self {
            SplitInternal {
                start: 0,
                end: s.len(),
                matcher: pat.into_searcher(s),
                allow_trailing_empty,
                finished: false,
            }
        }

        #[inline]
        fn part(&self, start: usize, end: usize) -> &'a str {
            // SAFETY: a searcher reports character boundaries.
            unsafe { part(self.matcher.haystack(), start, end) }
        }

        fn remainder(&self) -> Option<&'a str> {
            if self.finished { None } else { Some(self.part(self.start, self.end)) }
        }

        fn get_end(&mut self) -> Option<&'a str> {
            let rest = self.remainder()?;
            self.finished = true;
            if self.allow_trailing_empty || !rest.is_empty() { Some(rest) } else { None }
        }

        /// The part before the next match, with the match if `INCLUSIVE`.
        fn next<const INCLUSIVE: bool>(&mut self) -> Option<&'a str> {
            if self.finished {
                return None;
            }
            match self.matcher.next_match() {
                Some((start, end)) => {
                    let found = self.part(self.start, if INCLUSIVE { end } else { start });
                    self.start = end;
                    Some(found)
                }
                None => self.get_end(),
            }
        }

        fn next_back<const INCLUSIVE: bool>(&mut self) -> Option<&'a str>
        where
            P::Searcher<'a>: ReverseSearcher<'a>,
        {
            if self.finished {
                return None;
            }
            if !self.allow_trailing_empty {
                self.allow_trailing_empty = true;
                match self.next_back::<INCLUSIVE>() {
                    Some(found) if !found.is_empty() => return Some(found),
                    _ if self.finished => return None,
                    _ => {}
                }
            }
            match self.matcher.next_match_back() {
                Some((start, end)) => {
                    let found = self.part(end, self.end);
                    self.end = if INCLUSIVE { end } else { start };
                    Some(found)
                }
                None => self.get_end(),
            }
        }
    }

    struct SplitNInternal<'a, P: Pattern> {
        iter: SplitInternal<'a, P>,
        count: usize,
    }

    impl<'a, P: Pattern> SplitNInternal<'a, P> {
        fn next(&mut self) -> Option<&'a str> {
            self.count = self.count.checked_sub(1)?;
            if self.count == 0 { self.iter.get_end() } else { self.iter.next::<false>() }
        }
        fn next_back(&mut self) -> Option<&'a str>
        where
            P::Searcher<'a>: ReverseSearcher<'a>,
        {
            self.count = self.count.checked_sub(1)?;
            if self.count == 0 { self.iter.get_end() } else { self.iter.next_back::<false>() }
        }
    }

    /// Implements `Clone` and `Debug` for an iterator with these fields.
    macro_rules! pattern_iterator_traits {
        ($($name:ident { $($field:tt),* })*) => { $(
            impl<'a, P: Pattern<Searcher<'a>: Clone>> Clone for $name<'a, P> {
                fn clone(&self) -> Self {
                    $name { $($field: self.$field.clone()),* }
                }
            }
            impl<'a, P: Pattern<Searcher<'a>: crate::fmt::Debug>> crate::fmt::Debug for $name<'a, P> {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    f.debug_struct(stringify!($name))$(.field(stringify!($field), &self.$field))*.finish()
                }
            }
        )* };
        ($($name:ident(_))*) => { $(
            impl<'a, P: Pattern<Searcher<'a>: Clone>> Clone for $name<'a, P> {
                fn clone(&self) -> Self {
                    $name(self.0.clone())
                }
            }
            impl<'a, P: Pattern<Searcher<'a>: crate::fmt::Debug>> crate::fmt::Debug for $name<'a, P> {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    f.debug_tuple(stringify!($name)).field(&self.0).finish()
                }
            }
        )* };
    }

    pattern_iterator_traits! {
        SplitInternal { start, end, matcher, allow_trailing_empty, finished }
        SplitNInternal { iter, count }
    }

    /// Defines an iterator from the start and the one from the end. `$next` and `$next_back`
    /// make the next item from the field.
    macro_rules! pattern_iterators {
        ($($forward:ident, $reverse:ident($inner:ty) -> $item:ty {
            $($double_ended:ident)? |$it:ident| $next:expr, $next_back:expr
        })*) => { $(
            pub struct $forward<'a, P: Pattern>($inner);
            pub struct $reverse<'a, P: Pattern>($inner);

            impl<'a, P: Pattern> Iterator for $forward<'a, P> {
                type Item = $item;
                #[inline]
                fn next(&mut self) -> Option<$item> {
                    let $it = &mut self.0;
                    $next
                }
            }
            impl<'a, P: Pattern<Searcher<'a>: ReverseSearcher<'a>>> Iterator for $reverse<'a, P> {
                type Item = $item;
                #[inline]
                fn next(&mut self) -> Option<$item> {
                    let $it = &mut self.0;
                    $next_back
                }
            }
            impl<'a, P: Pattern> FusedIterator for $forward<'a, P> {}
            impl<'a, P: Pattern<Searcher<'a>: ReverseSearcher<'a>>> FusedIterator for $reverse<'a, P> {}
            pattern_iterators!(@$($double_ended)? $forward, $reverse, $item, $it, $next, $next_back);
            pattern_iterator_traits! { $forward(_) $reverse(_) }
        )* };
        (@double_ended $forward:ident, $reverse:ident, $item:ty, $it:ident, $next:expr, $next_back:expr) => {
            impl<'a, P: Pattern<Searcher<'a>: DoubleEndedSearcher<'a>>> DoubleEndedIterator for $forward<'a, P> {
                #[inline]
                fn next_back(&mut self) -> Option<$item> {
                    let $it = &mut self.0;
                    $next_back
                }
            }
            impl<'a, P: Pattern<Searcher<'a>: DoubleEndedSearcher<'a>>> DoubleEndedIterator for $reverse<'a, P> {
                #[inline]
                fn next_back(&mut self) -> Option<$item> {
                    let $it = &mut self.0;
                    $next
                }
            }
        };
        (@ $($rest:tt)*) => {};
    }

    /// A match and its position.
    #[inline]
    fn found<'a>(haystack: &'a str, (start, end): (usize, usize)) -> (usize, &'a str) {
        // SAFETY: a searcher reports character boundaries.
        (start, unsafe { part(haystack, start, end) })
    }

    pattern_iterators! {
        Split, RSplit(SplitInternal<'a, P>) -> &'a str {
            double_ended |it| it.next::<false>(), it.next_back::<false>()
        }
        SplitTerminator, RSplitTerminator(SplitInternal<'a, P>) -> &'a str {
            double_ended |it| it.next::<false>(), it.next_back::<false>()
        }
        SplitN, RSplitN(SplitNInternal<'a, P>) -> &'a str {
            |it| it.next(), it.next_back()
        }
        MatchIndices, RMatchIndices(P::Searcher<'a>) -> (usize, &'a str) {
            double_ended |it|
            it.next_match().map(|m| found(it.haystack(), m)),
            it.next_match_back().map(|m| found(it.haystack(), m))
        }
        Matches, RMatches(P::Searcher<'a>) -> &'a str {
            double_ended |it|
            it.next_match().map(|m| found(it.haystack(), m).1),
            it.next_match_back().map(|m| found(it.haystack(), m).1)
        }
    }

    macro_rules! split_remainder {
        ($($name:ident $(. $field:ident)?)*) => { $(
            impl<'a, P: Pattern> $name<'a, P> {
                /// The part that is not split yet.
                pub fn remainder(&self) -> Option<&'a str> {
                    self.0$(.$field)?.remainder()
                }
            }
        )* };
    }
    split_remainder!(Split RSplit SplitTerminator RSplitTerminator SplitN.iter RSplitN.iter SplitInclusive);

    pub struct SplitInclusive<'a, P: Pattern>(SplitInternal<'a, P>);

    impl<'a, P: Pattern> Iterator for SplitInclusive<'a, P> {
        type Item = &'a str;
        #[inline]
        fn next(&mut self) -> Option<&'a str> {
            self.0.next::<true>()
        }
    }

    impl<'a, P: Pattern<Searcher<'a>: DoubleEndedSearcher<'a>>> DoubleEndedIterator for SplitInclusive<'a, P> {
        #[inline]
        fn next_back(&mut self) -> Option<&'a str> {
            self.0.next_back::<true>()
        }
    }

    impl<'a, P: Pattern> FusedIterator for SplitInclusive<'a, P> {}

    pattern_iterator_traits! { SplitInclusive { 0 } }

    #[derive(Clone, Debug)]
    pub struct Lines<'a>(SplitInclusive<'a, char>);

    fn without_line_end(line: &str) -> &str {
        match line.strip_suffix('\n') {
            Some(line) => line.strip_suffix('\r').unwrap_or(line),
            None => line,
        }
    }

    impl<'a> Lines<'a> {
        #[unstable(feature = "str_lines_remainder")]
        pub fn remainder(&self) -> Option<&'a str> {
            self.0.remainder()
        }
    }

    impl<'a> Iterator for Lines<'a> {
        type Item = &'a str;
        fn next(&mut self) -> Option<&'a str> {
            self.0.next().map(without_line_end)
        }
        fn last(mut self) -> Option<&'a str> {
            self.next_back()
        }
    }

    impl<'a> DoubleEndedIterator for Lines<'a> {
        fn next_back(&mut self) -> Option<&'a str> {
            self.0.next_back().map(without_line_end)
        }
    }

    impl FusedIterator for Lines<'_> {}

    /// The older name of `Lines`.
    #[derive(Clone, Debug)]
    pub struct LinesAny<'a>(Lines<'a>);

    impl<'a> Iterator for LinesAny<'a> {
        type Item = &'a str;
        fn next(&mut self) -> Option<&'a str> {
            self.0.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.0.size_hint()
        }
    }
    impl<'a> DoubleEndedIterator for LinesAny<'a> {
        fn next_back(&mut self) -> Option<&'a str> {
            self.0.next_back()
        }
    }
    impl FusedIterator for LinesAny<'_> {}

    /// Defines the iterator over the words between characters that satisfy the predicate.
    macro_rules! words {
        ($($name:ident, $is_space:expr;)*) => { $(
            #[derive(Clone, Debug)]
            pub struct $name<'a> {
                /// What is left between the separators found, until there are no more.
                rest: Option<&'a str>,
            }
            impl<'a> $name<'a> {
                fn new(s: &'a str) -> Self {
                    $name { rest: Some(s) }
                }
                pub fn remainder(&self) -> Option<&'a str> {
                    self.rest
                }
            }
            impl<'a> Iterator for $name<'a> {
                type Item = &'a str;
                fn next(&mut self) -> Option<&'a str> {
                    loop {
                        let rest = self.rest?;
                        let (word, after) = match rest.split_once($is_space) {
                            Some((word, after)) => (word, Some(after)),
                            None => (rest, None),
                        };
                        self.rest = after;
                        if !word.is_empty() {
                            return Some(word);
                        }
                    }
                }
                fn last(mut self) -> Option<&'a str> {
                    self.next_back()
                }
            }
            impl<'a> DoubleEndedIterator for $name<'a> {
                fn next_back(&mut self) -> Option<&'a str> {
                    loop {
                        let rest = self.rest?;
                        let (before, word) = match rest.rsplit_once($is_space) {
                            Some((before, word)) => (Some(before), word),
                            None => (None, rest),
                        };
                        self.rest = before;
                        if !word.is_empty() {
                            return Some(word);
                        }
                    }
                }
            }
            impl FusedIterator for $name<'_> {}
        )* };
    }
    words! {
        SplitWhitespace, char::is_whitespace;
        SplitAsciiWhitespace, |c: char| c.is_ascii_whitespace();
    }

    #[derive(Clone)]
    pub struct EncodeUtf16<'a> {
        chars: Chars<'a>,
        /// The second unit of a surrogate pair, or 0.
        extra: u16,
    }

    impl Iterator for EncodeUtf16<'_> {
        type Item = u16;
        fn next(&mut self) -> Option<u16> {
            if self.extra != 0 {
                return Some(crate::mem::replace(&mut self.extra, 0));
            }
            let mut units = [0; 2];
            let c = self.chars.next()?;
            if c.encode_utf16(&mut units).len() == 2 {
                self.extra = units[1];
            }
            Some(units[0])
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            // One to three bytes make one unit, four bytes make two.
            let len = self.chars.rest.len();
            let extra = (self.extra != 0) as usize;
            (len.div_ceil(3) + extra, Some(len + extra))
        }
    }

    impl FusedIterator for EncodeUtf16<'_> {}

    impl crate::fmt::Debug for EncodeUtf16<'_> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("EncodeUtf16").finish_non_exhaustive()
        }
    }

    /// Defines the iterator over the characters' escape sequences.
    macro_rules! escapes {
        ($($name:ident, $escape:expr;)*) => { $(
            #[derive(Clone, Debug)]
            pub struct $name<'a> {
                current: Option<crate::char::$name>,
                chars: Chars<'a>,
            }
            impl<'a> $name<'a> {
                fn new(s: &'a str) -> Self {
                    let mut chars = s.chars();
                    $name { current: chars.next().map($escape), chars }
                }
            }
            impl Iterator for $name<'_> {
                type Item = char;
                fn next(&mut self) -> Option<char> {
                    loop {
                        match self.current.as_mut()?.next() {
                            Some(c) => return Some(c),
                            None => self.current = self.chars.next().map($escape),
                        }
                    }
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    let current = self.current.as_ref().map_or(0, |e| e.len());
                    let (min, max) = self.chars.size_hint();
                    let max = max.and_then(|n| n.checked_mul(10)?.checked_add(current));
                    (min + current, max)
                }
            }
            impl FusedIterator for $name<'_> {}
            impl crate::fmt::Display for $name<'_> {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    self.clone().try_for_each(|c| crate::fmt::Write::write_char(f, c))
                }
            }
        )* };
    }
    escapes! {
        EscapeDebug, |c| crate::char::EscapeDebug::__of(c, true, true);
        EscapeDefault, |c| crate::char::EscapeDefault::__of(c);
        EscapeUnicode, |c| crate::char::EscapeUnicode::__of(c);
    }

    /// Whether the characters start with a cased one after any that do not affect case.
    fn is_next_to_cased(mut chars: impl Iterator<Item = char>) -> bool {
        chars.find(|&c| !c.is_case_ignorable()).is_some_and(char::is_cased)
    }

    /// The start of the string as long as it is ASCII, converted, and the rest.
    /// There is memory for as many bytes as the whole string has.
    fn convert_ascii(s: &str, convert: impl FnOnce(&mut [u8])) -> (String, &str) {
        let bytes = s.as_bytes();
        let ascii = crate::__ascii_words::len(bytes);
        let mut start = Vec::with_capacity(bytes.len());
        start.extend_from_slice(&bytes[..ascii]);
        convert(&mut start);
        // SAFETY: ASCII stays ASCII, and a character begins at the first other byte.
        unsafe { (String::from_utf8_unchecked(start), s.get_unchecked(ascii..)) }
    }

    /// The lowercase of U+03A3 at `i`, which has another form at the end of a word.
    fn lowercase_sigma(s: &str, i: usize) -> char {
        let (before, after) = s.split_at(i);
        let is_final = is_next_to_cased(before.chars().rev()) && !is_next_to_cased(after.chars().skip(1));
        if is_final { '\u{3c2}' } else { '\u{3c3}' }
    }

    impl str {
        #[rustc_intrinsic = "slice_len"]
        pub const fn len(&self) -> usize;
        #[rustc_intrinsic = "slice_ptr"]
        pub const fn as_ptr(&self) -> *const u8;
        #[rustc_intrinsic = "slice_ptr"]
        pub const fn as_mut_ptr(&mut self) -> *mut u8;
        #[rustc_intrinsic = "transmute"]
        pub const fn as_bytes(&self) -> &[u8];
        #[rustc_intrinsic = "transmute"]
        pub const unsafe fn as_bytes_mut(&mut self) -> &mut [u8];
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }
        #[unstable(feature = "str_as_str")]
        pub const fn as_str(&self) -> &str {
            self
        }

        pub const fn is_char_boundary(&self, index: usize) -> bool {
            let v = self.as_bytes();
            if index == 0 || index == v.len() {
                return true;
            }
            index < v.len() && v[index] & 0xc0 != 0x80
        }

        pub const fn floor_char_boundary(&self, index: usize) -> usize {
            if index >= self.len() {
                return self.len();
            }
            let mut i = index;
            while !self.is_char_boundary(i) {
                i -= 1;
            }
            i
        }

        pub const fn ceil_char_boundary(&self, index: usize) -> usize {
            if index >= self.len() {
                return self.len();
            }
            let mut i = index;
            while !self.is_char_boundary(i) {
                i += 1;
            }
            i
        }

        #[rustc_const_unstable(feature = "const_index")]
        pub const fn get<I: SliceIndex<str>>(&self, index: I) -> Option<&I::Output> {
            index.get(self)
        }
        pub const fn get_mut<I: SliceIndex<str>>(&mut self, index: I) -> Option<&mut I::Output> {
            index.get_mut(self)
        }
        #[badc_checked]
        pub unsafe fn get_unchecked<I: SliceIndex<str>>(&self, index: I) -> &I::Output {
            unsafe { &*index.get_unchecked(self) }
        }
        #[badc_checked]
        pub unsafe fn get_unchecked_mut<I: SliceIndex<str>>(&mut self, index: I) -> &mut I::Output {
            unsafe { &mut *index.get_unchecked_mut(self) }
        }
        pub unsafe fn slice_unchecked(&self, begin: usize, end: usize) -> &str {
            unsafe { part(self, begin, end) }
        }
        pub unsafe fn slice_mut_unchecked(&mut self, begin: usize, end: usize) -> &mut str {
            unsafe { from_raw_parts_mut(self.as_mut_ptr().add(begin), end - begin) }
        }

        pub const fn split_at(&self, mid: usize) -> (&str, &str) {
            match self.split_at_checked(mid) {
                Some(parts) => parts,
                None => crate::__index::Sequence::fail(self, 0, mid),
            }
        }
        pub const fn split_at_mut(&mut self, mid: usize) -> (&mut str, &mut str) {
            match self.split_at_mut_checked(mid) {
                Some(parts) => parts,
                None => crate::__index::Sequence::fail(self, 0, mid),
            }
        }
        pub const fn split_at_checked(&self, mid: usize) -> Option<(&str, &str)> {
            if !self.is_char_boundary(mid) {
                return None;
            }
            // SAFETY: `mid` is a character boundary.
            Some(unsafe { (part(self, 0, mid), part(self, mid, self.len())) })
        }
        pub const fn split_at_mut_checked(&mut self, mid: usize) -> Option<(&mut str, &mut str)> {
            if !self.is_char_boundary(mid) {
                return None;
            }
            let (ptr, len) = (self.as_mut_ptr(), self.len());
            // SAFETY: `mid` is a character boundary, and the parts do not overlap.
            Some(unsafe { (from_raw_parts_mut(ptr, mid), from_raw_parts_mut(ptr.add(mid), len - mid)) })
        }

        pub fn chars(&self) -> Chars<'_> {
            Chars { rest: self }
        }
        pub fn char_indices(&self) -> CharIndices<'_> {
            CharIndices { front_offset: 0, iter: self.chars() }
        }
        pub fn bytes(&self) -> Bytes<'_> {
            Bytes(self.as_bytes().iter().copied())
        }
        pub fn split_whitespace(&self) -> SplitWhitespace<'_> {
            SplitWhitespace::new(self)
        }
        pub fn split_ascii_whitespace(&self) -> SplitAsciiWhitespace<'_> {
            SplitAsciiWhitespace::new(self)
        }
        pub fn lines(&self) -> Lines<'_> {
            Lines(self.split_inclusive('\n'))
        }
        pub fn lines_any(&self) -> LinesAny<'_> {
            LinesAny(self.lines())
        }
        pub fn encode_utf16(&self) -> EncodeUtf16<'_> {
            EncodeUtf16 { chars: self.chars(), extra: 0 }
        }
        pub fn escape_debug(&self) -> EscapeDebug<'_> {
            EscapeDebug::new(self)
        }
        pub fn escape_default(&self) -> EscapeDefault<'_> {
            EscapeDefault::new(self)
        }
        pub fn escape_unicode(&self) -> EscapeUnicode<'_> {
            EscapeUnicode::new(self)
        }

        pub fn contains<P: Pattern>(&self, pat: P) -> bool {
            pat.is_contained_in(self)
        }
        pub fn starts_with<P: Pattern>(&self, pat: P) -> bool {
            pat.is_prefix_of(self)
        }
        pub fn ends_with<P: Pattern>(&self, pat: P) -> bool
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            pat.is_suffix_of(self)
        }
        pub fn find<P: Pattern>(&self, pat: P) -> Option<usize> {
            pat.into_searcher(self).next_match().map(|(start, _)| start)
        }
        pub fn rfind<P: Pattern>(&self, pat: P) -> Option<usize>
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            pat.into_searcher(self).next_match_back().map(|(start, _)| start)
        }

        pub fn split<P: Pattern>(&self, pat: P) -> Split<'_, P> {
            Split(SplitInternal::new(self, pat, true))
        }
        pub fn split_inclusive<P: Pattern>(&self, pat: P) -> SplitInclusive<'_, P> {
            SplitInclusive(SplitInternal::new(self, pat, false))
        }
        pub fn rsplit<P: Pattern>(&self, pat: P) -> RSplit<'_, P>
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            RSplit(SplitInternal::new(self, pat, true))
        }
        pub fn split_terminator<P: Pattern>(&self, pat: P) -> SplitTerminator<'_, P> {
            SplitTerminator(SplitInternal::new(self, pat, false))
        }
        pub fn rsplit_terminator<P: Pattern>(&self, pat: P) -> RSplitTerminator<'_, P>
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            RSplitTerminator(SplitInternal::new(self, pat, false))
        }
        pub fn splitn<P: Pattern>(&self, n: usize, pat: P) -> SplitN<'_, P> {
            SplitN(SplitNInternal { iter: SplitInternal::new(self, pat, true), count: n })
        }
        pub fn rsplitn<P: Pattern>(&self, n: usize, pat: P) -> RSplitN<'_, P>
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            RSplitN(SplitNInternal { iter: SplitInternal::new(self, pat, true), count: n })
        }
        pub fn split_once<P: Pattern>(&self, delimiter: P) -> Option<(&str, &str)> {
            let (start, end) = delimiter.into_searcher(self).next_match()?;
            // SAFETY: a searcher reports character boundaries.
            Some(unsafe { (part(self, 0, start), part(self, end, self.len())) })
        }
        pub fn rsplit_once<P: Pattern>(&self, delimiter: P) -> Option<(&str, &str)>
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            let (start, end) = delimiter.into_searcher(self).next_match_back()?;
            // SAFETY: a searcher reports character boundaries.
            Some(unsafe { (part(self, 0, start), part(self, end, self.len())) })
        }
        pub fn matches<P: Pattern>(&self, pat: P) -> Matches<'_, P> {
            Matches(pat.into_searcher(self))
        }
        pub fn rmatches<P: Pattern>(&self, pat: P) -> RMatches<'_, P>
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            RMatches(pat.into_searcher(self))
        }
        pub fn match_indices<P: Pattern>(&self, pat: P) -> MatchIndices<'_, P> {
            MatchIndices(pat.into_searcher(self))
        }
        pub fn rmatch_indices<P: Pattern>(&self, pat: P) -> RMatchIndices<'_, P>
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            RMatchIndices(pat.into_searcher(self))
        }

        pub fn trim_matches<P: Pattern>(&self, pat: P) -> &str
        where
            for<'a> P::Searcher<'a>: DoubleEndedSearcher<'a>,
        {
            let mut matcher = pat.into_searcher(self);
            let Some((start, first_end)) = matcher.next_reject() else {
                return unsafe { part(self, 0, 0) };
            };
            let end = matcher.next_reject_back().map_or(first_end, |(_, end)| end);
            // SAFETY: a searcher reports character boundaries.
            unsafe { part(self, start, end) }
        }
        pub fn trim_start_matches<P: Pattern>(&self, pat: P) -> &str {
            let start = pat.into_searcher(self).next_reject().map_or(self.len(), |(start, _)| start);
            // SAFETY: a searcher reports character boundaries.
            unsafe { part(self, start, self.len()) }
        }
        pub fn trim_end_matches<P: Pattern>(&self, pat: P) -> &str
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            let end = pat.into_searcher(self).next_reject_back().map_or(0, |(_, end)| end);
            // SAFETY: a searcher reports character boundaries.
            unsafe { part(self, 0, end) }
        }
        pub fn trim_left_matches<P: Pattern>(&self, pat: P) -> &str {
            self.trim_start_matches(pat)
        }
        pub fn trim_right_matches<P: Pattern>(&self, pat: P) -> &str
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            self.trim_end_matches(pat)
        }
        pub fn trim(&self) -> &str {
            self.trim_matches(char::is_whitespace)
        }
        pub fn trim_start(&self) -> &str {
            self.trim_start_matches(char::is_whitespace)
        }
        pub fn trim_end(&self) -> &str {
            self.trim_end_matches(char::is_whitespace)
        }
        pub fn trim_left(&self) -> &str {
            self.trim_start()
        }
        pub fn trim_right(&self) -> &str {
            self.trim_end()
        }

        pub fn strip_prefix<P: Pattern>(&self, prefix: P) -> Option<&str> {
            prefix.strip_prefix_of(self)
        }
        pub fn strip_suffix<P: Pattern>(&self, suffix: P) -> Option<&str>
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            suffix.strip_suffix_of(self)
        }
        pub fn strip_circumfix<P: Pattern, S: Pattern>(&self, prefix: P, suffix: S) -> Option<&str>
        where
            for<'a> S::Searcher<'a>: ReverseSearcher<'a>,
        {
            suffix.strip_suffix_of(prefix.strip_prefix_of(self)?)
        }
        pub fn trim_prefix<P: Pattern>(&self, prefix: P) -> &str {
            prefix.strip_prefix_of(self).unwrap_or(self)
        }
        pub fn trim_suffix<P: Pattern>(&self, suffix: P) -> &str
        where
            for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
        {
            suffix.strip_suffix_of(self).unwrap_or(self)
        }

        pub const fn trim_ascii_start(&self) -> &str {
            // SAFETY: only ASCII characters are removed.
            unsafe { from_utf8_unchecked(self.as_bytes().trim_ascii_start()) }
        }
        pub const fn trim_ascii_end(&self) -> &str {
            // SAFETY: only ASCII characters are removed.
            unsafe { from_utf8_unchecked(self.as_bytes().trim_ascii_end()) }
        }
        pub const fn trim_ascii(&self) -> &str {
            // SAFETY: only ASCII characters are removed.
            unsafe { from_utf8_unchecked(self.as_bytes().trim_ascii()) }
        }

        pub fn parse<F: FromStr>(&self) -> Result<F, F::Err> {
            F::from_str(self)
        }

        pub const fn is_ascii(&self) -> bool {
            skip_ascii(self.as_bytes(), 0) == self.len()
        }
        pub const fn eq_ignore_ascii_case(&self, other: &str) -> bool {
            self.as_bytes().eq_ignore_ascii_case(other.as_bytes())
        }
        #[unstable(feature = "casefold")]
        pub fn eq_ignore_case_unnormalized(&self, other: &str) -> bool {
            let folded = self.chars().flat_map(char::to_casefold_unnormalized);
            folded.eq(other.chars().flat_map(char::to_casefold_unnormalized))
        }
        pub const fn make_ascii_uppercase(&mut self) {
            // SAFETY: ASCII letters replace ASCII letters.
            unsafe { self.as_bytes_mut() }.make_ascii_uppercase()
        }
        pub const fn make_ascii_lowercase(&mut self) {
            // SAFETY: ASCII letters replace ASCII letters.
            unsafe { self.as_bytes_mut() }.make_ascii_lowercase()
        }
        #[unstable(feature = "str_copy_from_str")]
        #[track_caller]
        pub fn copy_from_str(&mut self, src: &str) {
            // SAFETY: the whole string is replaced.
            unsafe { self.as_bytes_mut() }.copy_from_slice(src.as_bytes())
        }

        /// The range of `substr` if it points into the string.
        pub fn substr_range(&self, substr: &str) -> Option<crate::range::Range<usize>> {
            let start = (substr.as_ptr() as usize).checked_sub(self.as_ptr() as usize)?;
            let end = start.checked_add(substr.len())?;
            if end <= self.len() { Some(crate::range::Range { start, end }) } else { None }
        }

        pub fn replace<P: Pattern>(&self, from: P, to: &str) -> String {
            self.replacen(from, to, usize::MAX)
        }
        pub fn replacen<P: Pattern>(&self, pat: P, to: &str, count: usize) -> String {
            let mut result = String::with_capacity(self.len());
            let mut rest = 0;
            for (start, matched) in self.match_indices(pat).take(count) {
                // SAFETY: a searcher reports character boundaries.
                result.push_str(unsafe { part(self, rest, start) });
                result.push_str(to);
                rest = start + matched.len();
            }
            // SAFETY: the end of a match is a character boundary.
            result.push_str(unsafe { part(self, rest, self.len()) });
            result
        }
        pub fn repeat(&self, n: usize) -> String {
            // SAFETY: the bytes are those of a string, repeated.
            unsafe { String::from_utf8_unchecked(self.as_bytes().repeat(n)) }
        }
        pub fn to_ascii_uppercase(&self) -> String {
            let mut result = String::from(self);
            result.make_ascii_uppercase();
            result
        }
        pub fn to_ascii_lowercase(&self) -> String {
            let mut result = String::from(self);
            result.make_ascii_lowercase();
            result
        }

        pub fn to_lowercase(&self) -> String {
            let (mut result, rest) = convert_ascii(self, <[u8]>::make_ascii_lowercase);
            let start = self.len() - rest.len();
            for (i, c) in rest.char_indices() {
                match c {
                    '\u{3a3}' => result.push(lowercase_sigma(self, start + i)),
                    _ => result.extend(c.to_lowercase()),
                }
            }
            result
        }
        pub fn to_uppercase(&self) -> String {
            let (mut result, rest) = convert_ascii(self, <[u8]>::make_ascii_uppercase);
            for c in rest.chars() {
                result.extend(c.to_uppercase());
            }
            result
        }
        #[unstable(feature = "casefold")]
        pub fn to_casefold_unnormalized(&self) -> String {
            let mut result = String::with_capacity(self.len());
            for c in self.chars() {
                result.extend(c.to_casefold_unnormalized());
            }
            result
        }
        /// Converts the first cased character to titlecase and those after it to lowercase.
        #[unstable(feature = "titlecase")]
        pub fn word_to_titlecase(&self) -> String {
            let mut result = String::with_capacity(self.len());
            let mut in_word = false;
            for (i, c) in self.char_indices() {
                if !in_word {
                    in_word = c.is_cased();
                    result.extend(c.to_titlecase());
                } else if c == '\u{3a3}' {
                    result.push(lowercase_sigma(self, i));
                } else {
                    result.extend(c.to_lowercase());
                }
            }
            result
        }
    }
}
