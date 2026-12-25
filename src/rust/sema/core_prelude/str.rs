#[cfg(not(badc_next))]
pub mod str {
    use crate::option::Option;
    use crate::result::Result;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct Utf8Error {
        pub valid_up_to: usize,
    }

    impl Utf8Error {
        pub const fn valid_up_to(&self) -> usize {
            self.valid_up_to
        }
        pub const fn error_len(&self) -> Option<usize> {
            Option::Some(1)
        }
    }

    impl crate::fmt::Display for Utf8Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("invalid utf-8 sequence")
        }
    }

    impl crate::error::Error for Utf8Error {}

    pub const unsafe fn from_utf8_unchecked(v: &[u8]) -> &str {
        unsafe { *(&v as *const &[u8] as *const &str) }
    }

    pub const unsafe fn from_utf8_unchecked_mut(mut v: &mut [u8]) -> &mut str {
        unsafe { *(&mut v as *mut &mut [u8] as *mut &mut str) }
    }

    pub const fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> {
        let len = v.len();
        let ptr = v.as_ptr() as usize;
        let mut i: usize = 0;
        while i + 8 <= len {
            let mut w: u64 = 0;
            unsafe {
                let p = (ptr + i) as *const u8;
                if ((ptr + i) & 7) == 0 {
                    w = *(p as *const u64);
                } else {
                    let mut k: usize = 0;
                    while k < 8 {
                        w |= (*((ptr + i + k) as *const u8) as u64) << (k * 8);
                        k += 1;
                    }
                }
            }
            if (w & 0x8080_8080_8080_8080u64) != 0 {
                break;
            }
            i += 8;
        }
        while i < len {
            let b0 = v[i];
            if b0 < 0x80 {
                i += 1;
            } else if b0 >= 0xC2 && b0 <= 0xDF {
                if i + 1 >= len || (v[i + 1] & 0xC0) != 0x80 {
                    return Result::Err(Utf8Error { valid_up_to: i });
                }
                i += 2;
            } else if b0 >= 0xE0 && b0 <= 0xEF {
                if i + 2 >= len {
                    return Result::Err(Utf8Error { valid_up_to: i });
                }
                let b1 = v[i + 1];
                let b2 = v[i + 2];
                let ok1 = if b0 == 0xE0 {
                    b1 >= 0xA0 && b1 <= 0xBF
                } else if b0 == 0xED {
                    b1 >= 0x80 && b1 <= 0x9F
                } else {
                    (b1 & 0xC0) == 0x80
                };
                if !ok1 || (b2 & 0xC0) != 0x80 {
                    return Result::Err(Utf8Error { valid_up_to: i });
                }
                i += 3;
            } else if b0 >= 0xF0 && b0 <= 0xF4 {
                if i + 3 >= len {
                    return Result::Err(Utf8Error { valid_up_to: i });
                }
                let b1 = v[i + 1];
                let b2 = v[i + 2];
                let b3 = v[i + 3];
                let ok1 = if b0 == 0xF0 {
                    b1 >= 0x90 && b1 <= 0xBF
                } else if b0 == 0xF4 {
                    b1 >= 0x80 && b1 <= 0x8F
                } else {
                    (b1 & 0xC0) == 0x80
                };
                if !ok1 || (b2 & 0xC0) != 0x80 || (b3 & 0xC0) != 0x80 {
                    return Result::Err(Utf8Error { valid_up_to: i });
                }
                i += 4;
            } else {
                return Result::Err(Utf8Error { valid_up_to: i });
            }
        }
        Result::Ok(unsafe { from_utf8_unchecked(v) })
    }

    pub const fn from_utf8_mut(v: &mut [u8]) -> Result<&mut str, Utf8Error> {
        match from_utf8(v) {
            Result::Ok(_) => Result::Ok(unsafe { from_utf8_unchecked_mut(v) }),
            Result::Err(e) => Result::Err(e),
        }
    }

    pub trait FromStr: crate::marker::Sized {
        type Err;
        fn from_str(s: &str) -> Result<Self, Self::Err>;
    }

    fn is_ascii_ws(b: u8) -> bool {
        b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' || b == 0x0c || b == 0x0b
    }

    pub fn trim(s: &str) -> &str {
        let bytes = s.as_bytes();
        let mut lo: usize = 0;
        let mut hi: usize = bytes.len();
        while lo < hi && is_ascii_ws(bytes[lo]) {
            lo += 1;
        }
        while hi > lo && is_ascii_ws(bytes[hi - 1]) {
            hi -= 1;
        }
        &s[lo..hi]
    }

    pub fn starts_with(s: &str, pat: &str) -> bool {
        let sb = s.as_bytes();
        let pb = pat.as_bytes();
        if pb.len() > sb.len() {
            return false;
        }
        let mut i: usize = 0;
        while i < pb.len() {
            if sb[i] != pb[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn ends_with(s: &str, pat: &str) -> bool {
        let sb = s.as_bytes();
        let pb = pat.as_bytes();
        if pb.len() > sb.len() {
            return false;
        }
        let off = sb.len() - pb.len();
        let mut i: usize = 0;
        while i < pb.len() {
            if sb[off + i] != pb[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn strip_prefix(s: &str, pat: &str) -> Option<&str> {
        if starts_with(s, pat) {
            Option::Some(&s[pat.len()..])
        } else {
            Option::None
        }
    }

    pub fn strip_circumfix(s: &str, prefix: &str, suffix: &str) -> Option<&str> {
        match strip_prefix(s, prefix) {
            Option::Some(rest) => strip_suffix(rest, suffix),
            Option::None => Option::None,
        }
    }

    pub fn trim_prefix(s: &str, pat: &str) -> &str {
        match strip_prefix(s, pat) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_suffix(s: &str, pat: &str) -> &str {
        match strip_suffix(s, pat) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_prefix_char(s: &str, ch: char) -> &str {
        match strip_prefix_char(s, ch) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_suffix_char(s: &str, ch: char) -> &str {
        match strip_suffix_char(s, ch) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_prefix_fn<F: FnMut(char) -> bool>(s: &str, f: F) -> &str {
        match strip_prefix_fn(s, f) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_suffix_fn<F: FnMut(char) -> bool>(s: &str, f: F) -> &str {
        match strip_suffix_fn(s, f) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_prefix_char_slice(s: &str, pat: &[char]) -> &str {
        match strip_prefix_char_slice(s, pat) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_suffix_char_slice(s: &str, pat: &[char]) -> &str {
        match strip_suffix_char_slice(s, pat) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_prefix_char_arr<const N: usize>(s: &str, pat: [char; N]) -> &str {
        match strip_prefix_char_arr(s, pat) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub fn trim_suffix_char_arr<const N: usize>(s: &str, pat: [char; N]) -> &str {
        match strip_suffix_char_arr(s, pat) {
            Option::Some(rest) => rest,
            Option::None => s,
        }
    }

    pub struct SplitChar {
        pub s: &str,
        pub sep: char,
        pub pos: usize,
        pub end: usize,
        pub done: bool,
    }
    pub type Split<P> = SplitChar;

    impl SplitChar {
        pub fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let start = self.pos;
            match find_char(&self.s[start..self.end], self.sep) {
                Option::Some(rel) => {
                    let i = start + rel;
                    self.pos = i + self.sep.len_utf8();
                    Option::Some(&self.s[start..i])
                }
                Option::None => {
                    self.done = true;
                    Option::Some(&self.s[start..self.end])
                }
            }
        }

        pub fn next_back(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            match rfind_char(&self.s[self.pos..self.end], self.sep) {
                Option::Some(rel) => {
                    let i = self.pos + rel;
                    let old_end = self.end;
                    self.end = i;
                    Option::Some(&self.s[i + self.sep.len_utf8()..old_end])
                }
                Option::None => {
                    self.done = true;
                    Option::Some(&self.s[self.pos..self.end])
                }
            }
        }
    }

    impl crate::iter::Iterator for SplitChar {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            SplitChar::next(self)
        }
    }

    impl crate::iter::DoubleEndedIterator for SplitChar {
        fn next_back(&mut self) -> Option<&str> {
            SplitChar::next_back(self)
        }
    }

    pub fn split(s: &str, ch: char) -> SplitChar {
        SplitChar {
            s,
            sep: ch,
            pos: 0,
            end: s.len(),
            done: false,
        }
    }

    pub struct Bytes {
        pub data: &[u8],
        pub idx: usize,
        pub end: usize,
    }

    impl Bytes {
        pub fn next(&mut self) -> Option<u8> {
            if self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                Option::Some(self.data[i])
            } else {
                Option::None
            }
        }
        pub fn next_back(&mut self) -> Option<u8> {
            if self.idx < self.end {
                self.end -= 1;
                Option::Some(self.data[self.end])
            } else {
                Option::None
            }
        }
    }

    impl crate::iter::Iterator for Bytes {
        type Item = u8;
        fn next(&mut self) -> Option<u8> {
            Bytes::next(self)
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = self.end - self.idx;
            (n, Option::Some(n))
        }
    }

    impl crate::iter::DoubleEndedIterator for Bytes {
        fn next_back(&mut self) -> Option<u8> {
            Bytes::next_back(self)
        }
    }

    impl crate::iter::ExactSizeIterator for Bytes {
        fn len(&self) -> usize {
            self.end - self.idx
        }
    }

    pub fn bytes(s: &str) -> Bytes {
        let bs = s.as_bytes();
        Bytes { data: bs, idx: 0, end: bs.len() }
    }

    pub struct Chars {
        pub data: &[u8],
        pub idx: usize,
        pub end: usize,
    }

    impl Chars {
        pub fn as_str(&self) -> &str {
            unsafe { from_utf8_unchecked(&self.data[self.idx..self.end]) }
        }
        pub fn next(&mut self) -> Option<char> {
            if self.idx >= self.end {
                return Option::None;
            }
            let b0 = self.data[self.idx];
            if b0 < 0x80 {
                self.idx += 1;
                Option::Some(b0 as char)
            } else if b0 < 0xE0 && self.idx + 1 < self.end {
                let cp = (((b0 & 0x1F) as u32) << 6) | ((self.data[self.idx + 1] & 0x3F) as u32);
                self.idx += 2;
                Option::Some(unsafe { crate::mem::transmute::<u32, char>(cp) })
            } else if b0 < 0xF0 && self.idx + 2 < self.end {
                let cp = (((b0 & 0x0F) as u32) << 12)
                    | (((self.data[self.idx + 1] & 0x3F) as u32) << 6)
                    | ((self.data[self.idx + 2] & 0x3F) as u32);
                self.idx += 3;
                Option::Some(unsafe { crate::mem::transmute::<u32, char>(cp) })
            } else if self.idx + 3 < self.end {
                let cp = (((b0 & 0x07) as u32) << 18)
                    | (((self.data[self.idx + 1] & 0x3F) as u32) << 12)
                    | (((self.data[self.idx + 2] & 0x3F) as u32) << 6)
                    | ((self.data[self.idx + 3] & 0x3F) as u32);
                self.idx += 4;
                Option::Some(unsafe { crate::mem::transmute::<u32, char>(cp) })
            } else {
                self.idx = self.end;
                Option::None
            }
        }
        pub fn next_back(&mut self) -> Option<char> {
            if self.idx >= self.end {
                return Option::None;
            }
            let mut p = self.end - 1;
            while p > self.idx && (self.data[p] & 0xC0) == 0x80 {
                p -= 1;
            }
            let b0 = self.data[p];
            let len = self.end - p;
            self.end = p;
            if b0 < 0x80 {
                Option::Some(b0 as char)
            } else if b0 < 0xE0 && len >= 2 {
                let cp = (((b0 & 0x1F) as u32) << 6) | ((self.data[p + 1] & 0x3F) as u32);
                Option::Some(unsafe { crate::mem::transmute::<u32, char>(cp) })
            } else if b0 < 0xF0 && len >= 3 {
                let cp = (((b0 & 0x0F) as u32) << 12)
                    | (((self.data[p + 1] & 0x3F) as u32) << 6)
                    | ((self.data[p + 2] & 0x3F) as u32);
                Option::Some(unsafe { crate::mem::transmute::<u32, char>(cp) })
            } else if len >= 4 {
                let cp = (((b0 & 0x07) as u32) << 18)
                    | (((self.data[p + 1] & 0x3F) as u32) << 12)
                    | (((self.data[p + 2] & 0x3F) as u32) << 6)
                    | ((self.data[p + 3] & 0x3F) as u32);
                Option::Some(unsafe { crate::mem::transmute::<u32, char>(cp) })
            } else {
                Option::None
            }
        }
    }

    impl crate::iter::Iterator for Chars {
        type Item = char;
        fn next(&mut self) -> Option<char> {
            Chars::next(self)
        }
    }

    impl crate::iter::DoubleEndedIterator for Chars {
        fn next_back(&mut self) -> Option<char> {
            Chars::next_back(self)
        }
    }

    impl crate::clone::Clone for Chars {
        fn clone(&self) -> Chars {
            Chars { data: self.data, idx: self.idx, end: self.end }
        }
    }

    pub fn chars(s: &str) -> Chars {
        let bs = s.as_bytes();
        Chars { data: bs, idx: 0, end: bs.len() }
    }

    #[derive(Clone)]
    pub struct CharIndices {
        pub s: &str,
        pub idx: usize,
        pub end: usize,
    }

    impl CharIndices {
        pub fn as_str(&self) -> &str {
            &self.s[self.idx..self.end]
        }
        pub fn offset(&self) -> usize {
            self.idx
        }
        #[inline]
        pub fn next(&mut self) -> Option<(usize, char)> {
            let bs = self.s.as_bytes();
            if self.idx >= self.end {
                return Option::None;
            }
            let pos = self.idx;
            let b0 = bs[pos];
            if b0 < 0x80 {
                self.idx += 1;
                Option::Some((pos, b0 as char))
            } else if b0 < 0xE0 && pos + 1 < self.end {
                let cp = (((b0 & 0x1F) as u32) << 6) | ((bs[pos + 1] & 0x3F) as u32);
                self.idx += 2;
                Option::Some((pos, unsafe { crate::mem::transmute::<u32, char>(cp) }))
            } else if b0 < 0xF0 && pos + 2 < self.end {
                let cp = (((b0 & 0x0F) as u32) << 12)
                    | (((bs[pos + 1] & 0x3F) as u32) << 6)
                    | ((bs[pos + 2] & 0x3F) as u32);
                self.idx += 3;
                Option::Some((pos, unsafe { crate::mem::transmute::<u32, char>(cp) }))
            } else if pos + 3 < self.end {
                let cp = (((b0 & 0x07) as u32) << 18)
                    | (((bs[pos + 1] & 0x3F) as u32) << 12)
                    | (((bs[pos + 2] & 0x3F) as u32) << 6)
                    | ((bs[pos + 3] & 0x3F) as u32);
                self.idx += 4;
                Option::Some((pos, unsafe { crate::mem::transmute::<u32, char>(cp) }))
            } else {
                self.idx = self.end;
                Option::None
            }
        }
        pub fn next_back(&mut self) -> Option<(usize, char)> {
            let bs = self.s.as_bytes();
            if self.idx >= self.end {
                return Option::None;
            }
            let mut p = self.end - 1;
            while p > self.idx && (bs[p] & 0xC0) == 0x80 {
                p -= 1;
            }
            let mut tmp = CharIndices { s: self.s, idx: p, end: self.end };
            self.end = p;
            tmp.next()
        }
    }

    impl crate::iter::Iterator for CharIndices {
        type Item = (usize, char);
        fn next(&mut self) -> Option<(usize, char)> {
            CharIndices::next(self)
        }
    }

    impl crate::iter::DoubleEndedIterator for CharIndices {
        fn next_back(&mut self) -> Option<(usize, char)> {
            CharIndices::next_back(self)
        }
    }

    pub fn char_indices(s: &str) -> CharIndices {
        CharIndices { s, idx: 0, end: s.len() }
    }

    pub struct Lines {
        pub s: &str,
        pub pos: usize,
        pub end: usize,
    }

    impl Lines {
        pub fn next(&mut self) -> Option<&str> {
            let bs = self.s.as_bytes();
            if self.pos >= self.end {
                return Option::None;
            }
            let start = self.pos;
            let mut i = start;
            while i < self.end && bs[i] != b'\n' {
                i += 1;
            }
            let end = if i > start && bs[i - 1] == b'\r' { i - 1 } else { i };
            self.pos = if i < self.end { i + 1 } else { self.end };
            Option::Some(&self.s[start..end])
        }

        pub fn next_back(&mut self) -> Option<&str> {
            let bs = self.s.as_bytes();
            if self.pos >= self.end {
                return Option::None;
            }
            let mut end = self.end;
            if bs[end - 1] == b'\n' {
                end -= 1;
            }
            let mut i = end;
            while i > self.pos && bs[i - 1] != b'\n' {
                i -= 1;
            }
            self.end = i;
            let line_end = if end > i && bs[end - 1] == b'\r' { end - 1 } else { end };
            Option::Some(&self.s[i..line_end])
        }
    }

    impl crate::iter::Iterator for Lines {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            Lines::next(self)
        }
    }

    impl crate::iter::DoubleEndedIterator for Lines {
        fn next_back(&mut self) -> Option<&str> {
            Lines::next_back(self)
        }
    }

    pub fn lines(s: &str) -> Lines {
        Lines { s, pos: 0, end: s.len() }
    }

    pub fn strip_suffix(s: &str, pat: &str) -> Option<&str> {
        if ends_with(s, pat) {
            Option::Some(&s[..s.len() - pat.len()])
        } else {
            Option::None
        }
    }

    pub fn find(s: &str, pat: &str) -> Option<usize> {
        let sb = s.as_bytes();
        let pb = pat.as_bytes();
        if pb.len() == 0 {
            return Option::Some(0);
        }
        if pb.len() > sb.len() {
            return Option::None;
        }
        let limit = sb.len() - pb.len();
        let mut i: usize = 0;
        while i <= limit {
            let mut j: usize = 0;
            let mut ok = true;
            while j < pb.len() {
                if sb[i + j] != pb[j] {
                    ok = false;
                    break;
                }
                j += 1;
            }
            if ok {
                return Option::Some(i);
            }
            i += 1;
        }
        Option::None
    }

    pub fn as_bytes(s: &str) -> &[u8] {
        s.as_bytes()
    }

    pub fn len(s: &str) -> usize {
        s.len()
    }

    pub fn is_empty(s: &str) -> bool {
        s.is_empty()
    }

    pub fn parse<F: FromStr>(s: &str) -> crate::result::Result<F, F::Err> {
        F::from_str(s)
    }

    pub struct SplitWhitespace {
        s: &str,
    }
    impl crate::clone::Clone for SplitWhitespace {
        fn clone(&self) -> SplitWhitespace { SplitWhitespace { s: self.s } }
    }
    impl crate::iter::Iterator for SplitWhitespace {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            let bs = self.s.as_bytes();
            let mut start: usize = 0;
            while start < bs.len() && (bs[start] == b' ' || bs[start] == b'\t' || bs[start] == b'\n' || bs[start] == b'\r' || bs[start] == 0x0b || bs[start] == 0x0c) {
                start += 1;
            }
            if start >= bs.len() {
                self.s = "";
                return Option::None;
            }
            let mut end = start;
            while end < bs.len() && !(bs[end] == b' ' || bs[end] == b'\t' || bs[end] == b'\n' || bs[end] == b'\r' || bs[end] == 0x0b || bs[end] == 0x0c) {
                end += 1;
            }
            let tok = &self.s[start..end];
            self.s = &self.s[end..];
            Option::Some(tok)
        }
    }
    impl crate::iter::DoubleEndedIterator for SplitWhitespace {
        fn next_back(&mut self) -> Option<&str> {
            let bs = self.s.as_bytes();
            let mut end = bs.len();
            while end > 0 && (bs[end - 1] == b' ' || bs[end - 1] == b'\t' || bs[end - 1] == b'\n' || bs[end - 1] == b'\r' || bs[end - 1] == 0x0b || bs[end - 1] == 0x0c) {
                end -= 1;
            }
            if end == 0 {
                self.s = "";
                return Option::None;
            }
            let mut start = end;
            while start > 0 && !(bs[start - 1] == b' ' || bs[start - 1] == b'\t' || bs[start - 1] == b'\n' || bs[start - 1] == b'\r' || bs[start - 1] == 0x0b || bs[start - 1] == 0x0c) {
                start -= 1;
            }
            let tok = &self.s[start..end];
            self.s = &self.s[..start];
            Option::Some(tok)
        }
    }
    pub fn split_whitespace(s: &str) -> SplitWhitespace {
        SplitWhitespace { s }
    }
    #[derive(Clone)]
    pub struct SplitAsciiWhitespace {
        s: &str,
    }
    impl crate::iter::Iterator for SplitAsciiWhitespace {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            let bs = self.s.as_bytes();
            let n = bs.len();
            let mut i: usize = 0;
            while i < n && bs[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= n {
                self.s = "";
                return Option::None;
            }
            let start = i;
            while i < n && !bs[i].is_ascii_whitespace() {
                i += 1;
            }
            let tok = &self.s[start..i];
            self.s = &self.s[i..];
            Option::Some(tok)
        }
    }
    impl crate::iter::DoubleEndedIterator for SplitAsciiWhitespace {
        fn next_back(&mut self) -> Option<&str> {
            let bs = self.s.as_bytes();
            let mut end = bs.len();
            while end > 0 && bs[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
            if end == 0 {
                self.s = "";
                return Option::None;
            }
            let mut start = end;
            while start > 0 && !bs[start - 1].is_ascii_whitespace() {
                start -= 1;
            }
            let tok = &self.s[start..end];
            self.s = &self.s[..start];
            Option::Some(tok)
        }
    }
    pub fn split_ascii_whitespace(s: &str) -> SplitAsciiWhitespace {
        SplitAsciiWhitespace { s }
    }

    pub struct SplitCharSlice {
        s: &str,
        pats: &[char],
        done: bool,
    }
    impl crate::iter::Iterator for SplitCharSlice {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let mut ci = char_indices(self.s);
            while let Option::Some((idx, c)) = ci.next() {
                let mut j: usize = 0;
                while j < self.pats.len() {
                    if self.pats[j] == c {
                        let out = &self.s[..idx];
                        self.s = &self.s[idx + c.len_utf8()..];
                        return Option::Some(out);
                    }
                    j += 1;
                }
            }
            self.done = true;
            Option::Some(self.s)
        }
    }
    impl crate::iter::DoubleEndedIterator for SplitCharSlice {
        fn next_back(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let bs = self.s.as_bytes();
            let mut end = bs.len();
            while end > 0 {
                let mut start = end - 1;
                while start > 0 && (bs[start] & 0xC0) == 0x80 {
                    start -= 1;
                }
                let mut ci = char_indices(&self.s[start..end]);
                if let Option::Some((_, c)) = ci.next() {
                    let mut j: usize = 0;
                    while j < self.pats.len() {
                        if self.pats[j] == c {
                            let out = &self.s[end..];
                            self.s = &self.s[..start];
                            return Option::Some(out);
                        }
                        j += 1;
                    }
                }
                end = start;
            }
            self.done = true;
            Option::Some(self.s)
        }
    }
    pub fn split_char_slice(s: &str, pats: &[char]) -> SplitCharSlice {
        SplitCharSlice { s, pats, done: false }
    }
    pub fn split_char_arr<const N: usize>(s: &str, pats: [char; N]) -> SplitCharArr<N> {
        SplitCharArr { s, pats, done: false }
    }
    pub struct SplitCharArr<const N: usize> {
        s: &str,
        pats: [char; N],
        done: bool,
    }
    impl<const N: usize> crate::iter::Iterator for SplitCharArr<N> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let mut ci = char_indices(self.s);
            while let Option::Some((idx, c)) = ci.next() {
                let mut j: usize = 0;
                while j < N {
                    if self.pats[j] == c {
                        let out = &self.s[..idx];
                        self.s = &self.s[idx + c.len_utf8()..];
                        return Option::Some(out);
                    }
                    j += 1;
                }
            }
            self.done = true;
            Option::Some(self.s)
        }
    }
    impl<const N: usize> crate::iter::DoubleEndedIterator for SplitCharArr<N> {
        fn next_back(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let bs = self.s.as_bytes();
            let mut end = bs.len();
            while end > 0 {
                let mut start = end - 1;
                while start > 0 && (bs[start] & 0xC0) == 0x80 {
                    start -= 1;
                }
                let mut ci = char_indices(&self.s[start..end]);
                if let Option::Some((_, c)) = ci.next() {
                    let mut j: usize = 0;
                    while j < N {
                        if self.pats[j] == c {
                            let out = &self.s[end..];
                            self.s = &self.s[..start];
                            return Option::Some(out);
                        }
                        j += 1;
                    }
                }
                end = start;
            }
            self.done = true;
            Option::Some(self.s)
        }
    }

    pub fn contains(s: &str, pat: &str) -> bool {
        find(s, pat).is_some()
    }

    pub fn is_ascii(s: &str) -> bool {
        let bs = s.as_bytes();
        let mut i: usize = 0;
        while i < bs.len() {
            if bs[i] >= 0x80 {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn is_char_boundary(s: &str, index: usize) -> bool {
        let bs = s.as_bytes();
        if index == 0 || index == bs.len() {
            return true;
        }
        if index > bs.len() {
            return false;
        }
        (bs[index] as i8) >= -64
    }

    pub fn get_bounds(
        s: &str,
        bounds: (crate::ops::Bound<usize>, crate::ops::Bound<usize>),
    ) -> Option<&str> {
        let len = s.len();
        let start = match bounds.0 {
            crate::ops::Bound::Included(n) => n,
            crate::ops::Bound::Excluded(n) => match n.checked_add(1) {
                Option::Some(v) => v,
                Option::None => return Option::None,
            },
            crate::ops::Bound::Unbounded => 0,
        };
        let end = match bounds.1 {
            crate::ops::Bound::Included(n) => match n.checked_add(1) {
                Option::Some(v) => v,
                Option::None => return Option::None,
            },
            crate::ops::Bound::Excluded(n) => n,
            crate::ops::Bound::Unbounded => len,
        };
        if start <= end && end <= len && is_char_boundary(s, start) && is_char_boundary(s, end) {
            Option::Some(&s[start..end])
        } else {
            Option::None
        }
    }

    pub fn get_bounds_mut(
        s: &mut str,
        bounds: (crate::ops::Bound<usize>, crate::ops::Bound<usize>),
    ) -> Option<&mut str> {
        let len = s.len();
        let start = match bounds.0 {
            crate::ops::Bound::Included(n) => n,
            crate::ops::Bound::Excluded(n) => match n.checked_add(1) {
                Option::Some(v) => v,
                Option::None => return Option::None,
            },
            crate::ops::Bound::Unbounded => 0,
        };
        let end = match bounds.1 {
            crate::ops::Bound::Included(n) => match n.checked_add(1) {
                Option::Some(v) => v,
                Option::None => return Option::None,
            },
            crate::ops::Bound::Excluded(n) => n,
            crate::ops::Bound::Unbounded => len,
        };
        if start <= end && end <= len && is_char_boundary(s, start) && is_char_boundary(s, end) {
            Option::Some(&mut s[start..end])
        } else {
            Option::None
        }
    }

    pub fn floor_char_boundary(s: &str, index: usize) -> usize {
        if index >= s.len() {
            return s.len();
        }
        let mut i = index;
        while i > 0 && !is_char_boundary(s, i) {
            i -= 1;
        }
        i
    }

    pub fn ceil_char_boundary(s: &str, index: usize) -> usize {
        if index >= s.len() {
            return s.len();
        }
        let mut i = index;
        while i < s.len() && !is_char_boundary(s, i) {
            i += 1;
        }
        i
    }

    #[inline]
    pub fn find_char(s: &str, ch: char) -> Option<usize> {
        let cp = ch as u32;
        if cp < 0x80 {
            let b = cp as u8;
            let bs = s.as_bytes();
            let mut i: usize = 0;
            while i < bs.len() {
                if bs[i] == b {
                    return Option::Some(i);
                }
                i += 1;
            }
            return Option::None;
        }
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next() {
            if c == ch {
                return Option::Some(idx);
            }
        }
        Option::None
    }

    #[inline]
    pub fn contains_char(s: &str, ch: char) -> bool {
        find_char(s, ch).is_some()
    }

    #[inline]
    pub fn starts_with_char(s: &str, ch: char) -> bool {
        let cp = ch as u32;
        if cp < 0x80 {
            let bs = s.as_bytes();
            return !bs.is_empty() && bs[0] == (cp as u8);
        }
        match chars(s).next() {
            Option::Some(c) => c == ch,
            Option::None => false,
        }
    }

    #[inline]
    pub fn ends_with_char(s: &str, ch: char) -> bool {
        let cp = ch as u32;
        if cp < 0x80 {
            let bs = s.as_bytes();
            return !bs.is_empty() && bs[bs.len() - 1] == (cp as u8);
        }
        match char_indices(s).next_back() {
            Option::Some((_, c)) => c == ch,
            Option::None => false,
        }
    }

    pub fn strip_prefix_char(s: &str, ch: char) -> Option<&str> {
        let mut ci = char_indices(s);
        match ci.next() {
            Option::Some((_, c)) if c == ch => Option::Some(ci.as_str()),
            _ => Option::None,
        }
    }

    pub fn strip_suffix_char(s: &str, ch: char) -> Option<&str> {
        let mut ci = char_indices(s);
        match ci.next_back() {
            Option::Some((idx, c)) if c == ch => Option::Some(&s[..idx]),
            _ => Option::None,
        }
    }

    pub fn strip_circumfix_char(s: &str, prefix: char, suffix: char) -> Option<&str> {
        match strip_prefix_char(s, prefix) {
            Option::Some(rest) => strip_suffix_char(rest, suffix),
            Option::None => Option::None,
        }
    }

    pub struct StrSplitFn<F> {
        pub s: &str,
        pub f: F,
        pub finished: bool,
    }

    impl<F: FnMut(char) -> bool> crate::iter::Iterator for StrSplitFn<F> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.finished {
                return Option::None;
            }
            let mut ci = char_indices(self.s);
            while let Option::Some((idx, ch)) = ci.next() {
                if (self.f)(ch) {
                    let head = &self.s[..idx];
                    self.s = ci.as_str();
                    return Option::Some(head);
                }
            }
            self.finished = true;
            Option::Some(self.s)
        }
    }

    impl<F: FnMut(char) -> bool> crate::iter::DoubleEndedIterator for StrSplitFn<F> {
        fn next_back(&mut self) -> Option<&str> {
            if self.finished {
                return Option::None;
            }
            let mut ci = char_indices(self.s);
            while let Option::Some((idx, ch)) = ci.next_back() {
                if (self.f)(ch) {
                    let end_sep = idx + ch.len_utf8();
                    let tail = &self.s[end_sep..];
                    self.s = &self.s[..idx];
                    return Option::Some(tail);
                }
            }
            self.finished = true;
            Option::Some(self.s)
        }
    }

    pub fn split_fn<F: FnMut(char) -> bool>(s: &str, f: F) -> StrSplitFn<F> {
        StrSplitFn { s, f, finished: false }
    }

    pub struct StrRSplitFn<F> {
        pub inner: StrSplitFn<F>,
    }

    impl<F: FnMut(char) -> bool> crate::iter::Iterator for StrRSplitFn<F> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            crate::iter::DoubleEndedIterator::next_back(&mut self.inner)
        }
    }

    impl<F: FnMut(char) -> bool> crate::iter::DoubleEndedIterator for StrRSplitFn<F> {
        fn next_back(&mut self) -> Option<&str> {
            crate::iter::Iterator::next(&mut self.inner)
        }
    }

    pub fn rsplit_fn<F: FnMut(char) -> bool>(s: &str, f: F) -> StrRSplitFn<F> {
        StrRSplitFn { inner: StrSplitFn { s, f, finished: false } }
    }

    pub fn starts_with_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> bool {
        match chars(s).next() {
            Option::Some(c) => f(c),
            Option::None => false,
        }
    }

    pub fn ends_with_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> bool {
        match char_indices(s).next_back() {
            Option::Some((_, c)) => f(c),
            Option::None => false,
        }
    }

    pub fn find_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> Option<usize> {
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next() {
            if f(c) {
                return Option::Some(idx);
            }
        }
        Option::None
    }

    pub fn contains_fn<F: FnMut(char) -> bool>(s: &str, f: F) -> bool {
        find_fn(s, f).is_some()
    }

    pub fn strip_prefix_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> Option<&str> {
        let mut ci = char_indices(s);
        match ci.next() {
            Option::Some((_, c)) if f(c) => Option::Some(ci.as_str()),
            _ => Option::None,
        }
    }

    pub fn strip_suffix_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> Option<&str> {
        let mut ci = char_indices(s);
        match ci.next_back() {
            Option::Some((idx, c)) if f(c) => Option::Some(&s[..idx]),
            _ => Option::None,
        }
    }

    pub fn trim_start_matches(s: &str, pat: &str) -> &str {
        if pat.len() == 0 {
            return s;
        }
        let mut rest = s;
        while let Option::Some(next) = strip_prefix(rest, pat) {
            rest = next;
        }
        rest
    }

    pub fn trim_end_matches(s: &str, pat: &str) -> &str {
        if pat.len() == 0 {
            return s;
        }
        let mut rest = s;
        while let Option::Some(next) = strip_suffix(rest, pat) {
            rest = next;
        }
        rest
    }

    pub fn trim_start_matches_char(s: &str, ch: char) -> &str {
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next() {
            if c != ch {
                return &s[idx..];
            }
        }
        ""
    }

    pub fn trim_end_matches_char(s: &str, ch: char) -> &str {
        let mut ci = char_indices(s);
        let mut end = s.len();
        while let Option::Some((idx, c)) = ci.next_back() {
            if c != ch {
                return &s[..end];
            }
            end = idx;
        }
        ""
    }

    pub fn trim_start_matches_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> &str {
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next() {
            if !f(c) {
                return &s[idx..];
            }
        }
        ""
    }

    pub fn trim_end_matches_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> &str {
        let mut ci = char_indices(s);
        let mut end = s.len();
        while let Option::Some((idx, c)) = ci.next_back() {
            if !f(c) {
                return &s[..end];
            }
            end = idx;
        }
        ""
    }

    pub fn split_at(s: &str, mid: usize) -> (&str, &str) {
        match split_at_checked(s, mid) {
            Option::Some(pair) => pair,
            Option::None => panic!("failed to slice string"),
        }
    }

    pub fn split_at_mut(s: &mut str, mid: usize) -> (&mut str, &mut str) {
        match split_at_mut_checked(s, mid) {
            Option::Some(pair) => pair,
            Option::None => panic!("failed to slice string"),
        }
    }
    pub fn split_at_mut_checked(s: &mut str, mid: usize) -> Option<(&mut str, &mut str)> {
        if !s.is_char_boundary(mid) {
            return Option::None;
        }
        let (a, b) = unsafe { s.as_bytes_mut() }.split_at_mut(mid);
        unsafe {
            Option::Some((
                crate::mem::transmute::<&mut [u8], &mut str>(a),
                crate::mem::transmute::<&mut [u8], &mut str>(b),
            ))
        }
    }
    pub fn split_at_checked(s: &str, mid: usize) -> Option<(&str, &str)> {
        if is_char_boundary(s, mid) {
            Option::Some(unsafe { split_at_unchecked(s, mid) })
        } else {
            Option::None
        }
    }

    pub unsafe fn split_at_unchecked(s: &str, mid: usize) -> (&str, &str) {
        let (a, b) = s.as_bytes().split_at(mid);
        unsafe { (from_utf8_unchecked(a), from_utf8_unchecked(b)) }
    }

    pub struct SplitNChar {
        pub s: &str,
        pub sep: char,
        pub pos: usize,
        pub rem: usize,
        pub done: bool,
    }

    impl SplitNChar {
        pub fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[self.pos..]);
            }
            let start = self.pos;
            match find_char(&self.s[start..], self.sep) {
                Option::Some(rel) => {
                    let i = start + rel;
                    self.pos = i + self.sep.len_utf8();
                    self.rem -= 1;
                    Option::Some(&self.s[start..i])
                }
                Option::None => {
                    self.rem = 0;
                    self.done = true;
                    Option::Some(&self.s[start..])
                }
            }
        }
    }

    impl crate::iter::Iterator for SplitNChar {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            SplitNChar::next(self)
        }
    }

    pub fn splitn_char(s: &str, n: usize, ch: char) -> SplitNChar {
        SplitNChar {
            s,
            sep: ch,
            pos: 0,
            rem: n,
            done: n == 0,
        }
    }

    pub struct SplitNStr {
        pub s: &str,
        pub pat: &str,
        pub pos: usize,
        pub rem: usize,
        pub done: bool,
    }

    impl SplitNStr {
        pub fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[self.pos..]);
            }
            let rest = &self.s[self.pos..];
            match find(rest, self.pat) {
                Option::Some(off) => {
                    let start = self.pos;
                    self.pos = start + off + self.pat.len();
                    self.rem -= 1;
                    Option::Some(&self.s[start..start + off])
                }
                Option::None => {
                    self.rem = 0;
                    self.done = true;
                    Option::Some(rest)
                }
            }
        }
    }

    impl crate::iter::Iterator for SplitNStr {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            SplitNStr::next(self)
        }
    }

    pub fn splitn(s: &str, n: usize, pat: &str) -> SplitNStr {
        SplitNStr { s, pat, pos: 0, rem: n, done: n == 0 }
    }

    pub struct SplitNFn<F> {
        pub s: &str,
        pub pred: F,
        pub pos: usize,
        pub rem: usize,
        pub done: bool,
    }
    impl<F: FnMut(char) -> bool> crate::iter::Iterator for SplitNFn<F> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            if self.rem <= 1 {
                self.done = true;
                return Option::Some(&self.s[self.pos..]);
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((off, ch)) = ci.next() {
                if (self.pred)(ch) {
                    let out = &rest[..off];
                    self.pos += off + ch.len_utf8();
                    self.rem -= 1;
                    return Option::Some(out);
                }
            }
            self.done = true;
            Option::Some(rest)
        }
    }
    pub fn splitn_fn<F: FnMut(char) -> bool>(s: &str, n: usize, pred: F) -> SplitNFn<F> {
        SplitNFn { s, pred, pos: 0, rem: n, done: n == 0 }
    }

    pub struct SplitNCharArr<const N: usize> {
        pub s: &str,
        pub pats: [char; N],
        pub pos: usize,
        pub rem: usize,
        pub done: bool,
    }
    impl<const N: usize> crate::iter::Iterator for SplitNCharArr<N> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[self.pos..]);
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((off, ch)) = ci.next() {
                let mut k: usize = 0;
                while k < N {
                    if self.pats[k] == ch {
                        let out = &rest[..off];
                        self.pos += off + ch.len_utf8();
                        self.rem -= 1;
                        return Option::Some(out);
                    }
                    k += 1;
                }
            }
            self.rem = 0;
            self.done = true;
            Option::Some(rest)
        }
    }
    pub fn splitn_char_arr<const N: usize>(s: &str, n: usize, pats: [char; N]) -> SplitNCharArr<N> {
        SplitNCharArr { s, pats, pos: 0, rem: n, done: n == 0 }
    }

    pub struct SplitNCharSlice {
        pub s: &str,
        pub pats: &[char],
        pub pos: usize,
        pub rem: usize,
        pub done: bool,
    }
    impl crate::iter::Iterator for SplitNCharSlice {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[self.pos..]);
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((off, ch)) = ci.next() {
                let mut k: usize = 0;
                while k < self.pats.len() {
                    if self.pats[k] == ch {
                        let out = &rest[..off];
                        self.pos += off + ch.len_utf8();
                        self.rem -= 1;
                        return Option::Some(out);
                    }
                    k += 1;
                }
            }
            self.rem = 0;
            self.done = true;
            Option::Some(rest)
        }
    }
    pub fn splitn_char_slice(s: &str, n: usize, pats: &[char]) -> SplitNCharSlice {
        SplitNCharSlice { s, pats, pos: 0, rem: n, done: n == 0 }
    }

    pub struct RSplitNCharArr<const N: usize> {
        pub s: &str,
        pub pats: [char; N],
        pub end: usize,
        pub rem: usize,
        pub done: bool,
    }
    impl<const N: usize> crate::iter::Iterator for RSplitNCharArr<N> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[..self.end]);
            }
            let head = &self.s[..self.end];
            let mut ci = char_indices(head);
            let mut found: Option<(usize, usize)> = Option::None;
            while let Option::Some((off, ch)) = ci.next() {
                let mut k: usize = 0;
                while k < N {
                    if self.pats[k] == ch {
                        found = Option::Some((off, ch.len_utf8()));
                        break;
                    }
                    k += 1;
                }
            }
            match found {
                Option::Some((off, clen)) => {
                    let old_end = self.end;
                    self.end = off;
                    self.rem -= 1;
                    Option::Some(&self.s[off + clen..old_end])
                }
                Option::None => {
                    self.rem = 0;
                    self.done = true;
                    Option::Some(head)
                }
            }
        }
    }
    pub fn rsplitn_char_arr<const N: usize>(s: &str, n: usize, pats: [char; N]) -> RSplitNCharArr<N> {
        RSplitNCharArr { s, pats, end: s.len(), rem: n, done: n == 0 }
    }

    pub struct RSplitNCharSlice {
        pub s: &str,
        pub pats: &[char],
        pub end: usize,
        pub rem: usize,
        pub done: bool,
    }
    impl crate::iter::Iterator for RSplitNCharSlice {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[..self.end]);
            }
            let head = &self.s[..self.end];
            let mut ci = char_indices(head);
            let mut found: Option<(usize, usize)> = Option::None;
            while let Option::Some((off, ch)) = ci.next() {
                let mut k: usize = 0;
                while k < self.pats.len() {
                    if self.pats[k] == ch {
                        found = Option::Some((off, ch.len_utf8()));
                        break;
                    }
                    k += 1;
                }
            }
            match found {
                Option::Some((off, clen)) => {
                    let old_end = self.end;
                    self.end = off;
                    self.rem -= 1;
                    Option::Some(&self.s[off + clen..old_end])
                }
                Option::None => {
                    self.rem = 0;
                    self.done = true;
                    Option::Some(head)
                }
            }
        }
    }
    pub fn rsplitn_char_slice(s: &str, n: usize, pats: &[char]) -> RSplitNCharSlice {
        RSplitNCharSlice { s, pats, end: s.len(), rem: n, done: n == 0 }
    }

    pub struct RSplitNChar {
        pub s: &str,
        pub sep: char,
        pub end: usize,
        pub rem: usize,
        pub done: bool,
    }

    impl RSplitNChar {
        pub fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[..self.end]);
            }
            match rfind_char(&self.s[..self.end], self.sep) {
                Option::Some(i) => {
                    let prev_end = self.end;
                    self.end = i;
                    self.rem -= 1;
                    Option::Some(&self.s[i + self.sep.len_utf8()..prev_end])
                }
                Option::None => {
                    self.rem = 0;
                    self.done = true;
                    Option::Some(&self.s[..self.end])
                }
            }
        }
    }

    impl crate::iter::Iterator for RSplitNChar {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            RSplitNChar::next(self)
        }
    }

    pub fn rsplitn_char(s: &str, n: usize, ch: char) -> RSplitNChar {
        RSplitNChar {
            s,
            sep: ch,
            end: s.len(),
            rem: n,
            done: n == 0,
        }
    }

    pub struct RSplitNStr {
        pub s: &str,
        pub pat: &str,
        pub end: usize,
        pub rem: usize,
        pub done: bool,
    }

    impl RSplitNStr {
        pub fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[..self.end]);
            }
            let head = &self.s[..self.end];
            match rfind(head, self.pat) {
                Option::Some(off) => {
                    let prev_end = self.end;
                    self.end = off;
                    self.rem -= 1;
                    Option::Some(&self.s[off + self.pat.len()..prev_end])
                }
                Option::None => {
                    self.rem = 0;
                    self.done = true;
                    Option::Some(head)
                }
            }
        }
    }

    impl crate::iter::Iterator for RSplitNStr {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            RSplitNStr::next(self)
        }
    }

    pub fn rsplitn(s: &str, n: usize, pat: &str) -> RSplitNStr {
        RSplitNStr {
            s,
            pat,
            end: s.len(),
            rem: n,
            done: n == 0,
        }
    }

    pub struct RSplitNFn<F> {
        pub s: &str,
        pub pred: F,
        pub end: usize,
        pub rem: usize,
        pub done: bool,
    }

    impl<F: FnMut(char) -> bool> crate::iter::Iterator for RSplitNFn<F> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done || self.rem == 0 {
                return Option::None;
            }
            if self.rem == 1 {
                self.rem = 0;
                self.done = true;
                return Option::Some(&self.s[..self.end]);
            }
            let head = &self.s[..self.end];
            let mut ci = char_indices(head);
            let mut last_match: Option<(usize, usize)> = Option::None;
            while let Option::Some((off, ch)) = ci.next() {
                if (self.pred)(ch) {
                    last_match = Option::Some((off, ch.len_utf8()));
                }
            }
            match last_match {
                Option::Some((off, clen)) => {
                    let prev_end = self.end;
                    self.end = off;
                    self.rem -= 1;
                    Option::Some(&self.s[off + clen..prev_end])
                }
                Option::None => {
                    self.rem = 0;
                    self.done = true;
                    Option::Some(head)
                }
            }
        }
    }

    pub fn rsplitn_fn<F: FnMut(char) -> bool>(s: &str, n: usize, pred: F) -> RSplitNFn<F> {
        RSplitNFn {
            s,
            pred,
            end: s.len(),
            rem: n,
            done: n == 0,
        }
    }

    pub struct MatchesStr {
        pub s: &str,
        pub pat: &str,
        pub pos: usize,
        pub done: bool,
    }

    impl MatchesStr {
        pub fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            if self.pat.is_empty() {
                if self.pos > self.s.len() {
                    self.done = true;
                    return Option::None;
                }
                let p = self.pos;
                if p == self.s.len() {
                    self.done = true;
                } else {
                    let b = self.s.as_bytes()[p];
                    let step = if b < 0x80 { 1 } else if (b & 0xE0) == 0xC0 { 2 } else if (b & 0xF0) == 0xE0 { 3 } else { 4 };
                    self.pos = if p + step <= self.s.len() { p + step } else { self.s.len() };
                }
                return Option::Some(&self.s[p..p]);
            }
            let rest = &self.s[self.pos..];
            match find(rest, self.pat) {
                Option::Some(off) => {
                    let start = self.pos + off;
                    let end = start + self.pat.len();
                    self.pos = end;
                    Option::Some(&self.s[start..end])
                }
                Option::None => {
                    self.done = true;
                    Option::None
                }
            }
        }
    }

    impl crate::iter::Iterator for MatchesStr {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            MatchesStr::next(self)
        }
    }

    pub fn matches(s: &str, pat: &str) -> MatchesStr {
        MatchesStr { s, pat, pos: 0, done: false }
    }

    pub struct MatchesChar {
        pub s: &str,
        pub ch: char,
        pub pos: usize,
    }

    impl MatchesChar {
        pub fn next(&mut self) -> Option<&str> {
            let bytes = self.s.as_bytes();
            let mut ci = Chars { data: bytes, idx: self.pos, end: bytes.len() };
            loop {
                let start = ci.idx;
                match ci.next() {
                    Option::Some(c) => {
                        if c == self.ch {
                            self.pos = ci.idx;
                            return Option::Some(&self.s[start..ci.idx]);
                        }
                    }
                    Option::None => {
                        self.pos = bytes.len();
                        return Option::None;
                    }
                }
            }
        }
    }

    impl crate::iter::Iterator for MatchesChar {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            MatchesChar::next(self)
        }
    }

    pub fn matches_char(s: &str, ch: char) -> MatchesChar {
        MatchesChar { s, ch, pos: 0 }
    }

    pub struct MatchesFn<F> {
        pub s: &str,
        pub f: F,
        pub pos: usize,
    }

    impl<F: FnMut(char) -> bool> crate::iter::Iterator for MatchesFn<F> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            let bytes = self.s.as_bytes();
            let mut ci = Chars { data: bytes, idx: self.pos, end: bytes.len() };
            loop {
                let start = ci.idx;
                match ci.next() {
                    Option::Some(c) => {
                        if (self.f)(c) {
                            self.pos = ci.idx;
                            return Option::Some(&self.s[start..ci.idx]);
                        }
                    }
                    Option::None => {
                        self.pos = bytes.len();
                        return Option::None;
                    }
                }
            }
        }
    }

    pub fn matches_fn<F: FnMut(char) -> bool>(s: &str, f: F) -> MatchesFn<F> {
        MatchesFn { s, f, pos: 0 }
    }

    pub fn eq_ignore_ascii_case(a: &str, b: &str) -> bool {
        let ab = a.as_bytes();
        let bb = b.as_bytes();
        if ab.len() != bb.len() {
            return false;
        }
        let mut i: usize = 0;
        while i < ab.len() {
            let ca = if ab[i] >= b'A' && ab[i] <= b'Z' { ab[i] + 32 } else { ab[i] };
            let cb = if bb[i] >= b'A' && bb[i] <= b'Z' { bb[i] + 32 } else { bb[i] };
            if ca != cb {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn repeat(s: &str, n: usize) -> crate::string::String {
        let capacity = s.len().checked_mul(n).expect("capacity overflow");
        let mut out = crate::string::String::with_capacity(capacity);
        for _ in 0..n {
            out.push_str(s);
        }
        out
    }

    pub const fn replace(s: &str, from: &str, to: &str) -> crate::string::String {
        let mut out = crate::string::String::new();
        if from.len() == 0 {
            out.push_str(s);
            return out;
        }
        let mut rest = s;
        while let Option::Some(pos) = find(rest, from) {
            out.push_str(&rest[..pos]);
            out.push_str(to);
            rest = &rest[pos + from.len()..];
        }
        out.push_str(rest);
        out
    }

    pub fn replace_char(s: &str, from: char, to: &str) -> crate::string::String {
        let mut out = crate::string::String::new();
        let mut ci = chars(s);
        while let Option::Some(c) = ci.next() {
            if c == from {
                out.push_str(to);
            } else {
                out.push(c);
            }
        }
        out
    }

    pub fn replace_chars(s: &str, from: &[char], to: &str) -> crate::string::String {
        let mut out = crate::string::String::new();
        let mut ci = chars(s);
        while let Option::Some(c) = ci.next() {
            let mut matched = false;
            let mut i: usize = 0;
            while i < from.len() {
                if from[i] == c {
                    matched = true;
                    break;
                }
                i += 1;
            }
            if matched {
                out.push_str(to);
            } else {
                out.push(c);
            }
        }
        out
    }

    pub fn replacen(s: &str, from: &str, to: &str, count: usize) -> crate::string::String {
        let mut out = crate::string::String::new();
        if count == 0 || from.len() == 0 {
            out.push_str(s);
            return out;
        }
        let mut rest = s;
        let mut done: usize = 0;
        while done < count {
            match find(rest, from) {
                Option::Some(pos) => {
                    out.push_str(&rest[..pos]);
                    out.push_str(to);
                    rest = &rest[pos + from.len()..];
                    done += 1;
                }
                Option::None => break,
            }
        }
        out.push_str(rest);
        out
    }

    pub fn replacen_char(s: &str, from: char, to: &str, count: usize) -> crate::string::String {
        let mut out = crate::string::String::new();
        let mut ci = chars(s);
        let mut done: usize = 0;
        while let Option::Some(c) = ci.next() {
            if c == from && done < count {
                out.push_str(to);
                done += 1;
            } else {
                out.push(c);
            }
        }
        out
    }

    pub fn replace_fn<F: crate::ops::FnMut(char) -> bool>(
        s: &str,
        mut pred: F,
        to: &str,
    ) -> crate::string::String {
        let mut out = crate::string::String::new();
        let mut ci = chars(s);
        while let Option::Some(c) = ci.next() {
            if pred(c) {
                out.push_str(to);
            } else {
                out.push(c);
            }
        }
        out
    }

    pub fn to_ascii_lowercase(s: &str) -> crate::string::String {
        let mut out = crate::string::String::with_capacity(s.len());
        let mut ci = chars(s);
        while let Option::Some(c) = ci.next() {
            out.push(c.to_ascii_lowercase());
        }
        out
    }

    pub fn to_ascii_uppercase(s: &str) -> crate::string::String {
        let mut out = crate::string::String::with_capacity(s.len());
        let mut ci = chars(s);
        while let Option::Some(c) = ci.next() {
            out.push(c.to_ascii_uppercase());
        }
        out
    }

    pub fn make_ascii_lowercase(s: &mut str) {
        let bs = unsafe { s.as_bytes_mut() };
        let mut i: usize = 0;
        while i < bs.len() {
            let b = bs[i];
            if b >= b'A' && b <= b'Z' {
                bs[i] = b + 32;
            }
            i += 1;
        }
    }

    pub fn make_ascii_uppercase(s: &mut str) {
        let bs = unsafe { s.as_bytes_mut() };
        let mut i: usize = 0;
        while i < bs.len() {
            let b = bs[i];
            if b >= b'a' && b <= b'z' {
                bs[i] = b - 32;
            }
            i += 1;
        }
    }

    pub fn to_lowercase(s: &str) -> crate::string::String {
        let mut out = crate::string::String::with_capacity(s.len());
        for c in s.chars() {
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        }
        out
    }

    pub fn to_uppercase(s: &str) -> crate::string::String {
        let mut out = crate::string::String::with_capacity(s.len());
        for c in s.chars() {
            for uc in c.to_uppercase() {
                out.push(uc);
            }
        }
        out
    }

    pub fn __parse_u128(s: &str) -> Result<u128, crate::num::ParseIntError> {
        let bs = s.as_bytes();
        if bs.len() == 0 {
            return Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::Empty });
        }
        let mut i: usize = 0;
        if bs[0] == b'+' {
            i = 1;
            if i >= bs.len() {
                return Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::InvalidDigit });
            }
        }
        let mut acc: u128 = 0;
        while i < bs.len() {
            let b = bs[i];
            if b < b'0' || b > b'9' {
                return Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::InvalidDigit });
            }
            let d = (b - b'0') as u128;
            match acc.checked_mul(10) {
                Option::Some(m) => match m.checked_add(d) {
                    Option::Some(n) => { acc = n; }
                    Option::None => return Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }),
                },
                Option::None => return Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }),
            }
            i += 1;
        }
        Result::Ok(acc)
    }

    pub fn __parse_i128(s: &str) -> Result<i128, crate::num::ParseIntError> {
        let bs = s.as_bytes();
        if bs.len() == 0 {
            return Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::Empty });
        }
        let mut neg = false;
        let mut i: usize = 0;
        if bs[0] == b'-' {
            neg = true;
            i = 1;
        } else if bs[0] == b'+' {
            i = 1;
        }
        if i >= bs.len() {
            return Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::InvalidDigit });
        }
        let mut acc: i128 = 0;
        while i < bs.len() {
            let b = bs[i];
            if b < b'0' || b > b'9' {
                return Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::InvalidDigit });
            }
            let d = (b - b'0') as i128;
            match acc.checked_mul(10) {
                Option::Some(m) => {
                    let next = if neg { m.checked_sub(d) } else { m.checked_add(d) };
                    match next {
                        Option::Some(n) => { acc = n; }
                        Option::None => return Result::Err(crate::num::ParseIntError { kind: if neg { crate::num::IntErrorKind::NegOverflow } else { crate::num::IntErrorKind::PosOverflow } }),
                    }
                }
                Option::None => return Result::Err(crate::num::ParseIntError { kind: if neg { crate::num::IntErrorKind::NegOverflow } else { crate::num::IntErrorKind::PosOverflow } }),
            }
            i += 1;
        }
        Result::Ok(acc)
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct ParseBoolError;
    impl crate::fmt::Display for ParseBoolError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("provided string was not `true` or `false`")
        }
    }
    impl crate::error::Error for ParseBoolError {}

    impl FromStr for bool {
        type Err = ParseBoolError;
        fn from_str(s: &str) -> Result<bool, ParseBoolError> {
            if s == "true" {
                Result::Ok(true)
            } else if s == "false" {
                Result::Ok(false)
            } else {
                Result::Err(ParseBoolError)
            }
        }
    }

    impl FromStr for i8 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i8, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) if v < (i8::MIN as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::NegOverflow }), Result::Ok(v) if v > (i8::MAX as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Ok(v) => Result::Ok(v as i8), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for i16 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i16, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) if v < (i16::MIN as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::NegOverflow }), Result::Ok(v) if v > (i16::MAX as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Ok(v) => Result::Ok(v as i16), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for i32 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i32, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) if v < (i32::MIN as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::NegOverflow }), Result::Ok(v) if v > (i32::MAX as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Ok(v) => Result::Ok(v as i32), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for i64 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i64, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) if v < (i64::MIN as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::NegOverflow }), Result::Ok(v) if v > (i64::MAX as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Ok(v) => Result::Ok(v as i64), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for i128 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i128, crate::num::ParseIntError> { __parse_i128(s) } }
    impl FromStr for isize { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<isize, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) if v < (isize::MIN as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::NegOverflow }), Result::Ok(v) if v > (isize::MAX as i128) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Ok(v) => Result::Ok(v as isize), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u8 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u8, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) if v <= (u8::MAX as u128) => Result::Ok(v as u8), Result::Ok(_) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u16 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u16, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) if v <= (u16::MAX as u128) => Result::Ok(v as u16), Result::Ok(_) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u32 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u32, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) if v <= (u32::MAX as u128) => Result::Ok(v as u32), Result::Ok(_) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u64 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u64, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) if v <= (u64::MAX as u128) => Result::Ok(v as u64), Result::Ok(_) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u128 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u128, crate::num::ParseIntError> { __parse_u128(s) } }
    impl FromStr for usize { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<usize, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) if v <= (usize::MAX as u128) => Result::Ok(v as usize), Result::Ok(_) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::PosOverflow }), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for char {
        type Err = crate::num::ParseIntError;
        fn from_str(s: &str) -> Result<char, crate::num::ParseIntError> {
            let mut it = chars(s);
            match it.next() {
                Option::Some(c) => match it.next() {
                    Option::None => Result::Ok(c),
                    Option::Some(_) => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::InvalidDigit }),
                },
                Option::None => Result::Err(crate::num::ParseIntError { kind: crate::num::IntErrorKind::Empty }),
            }
        }
    }

    unsafe extern "C" {
        fn strtod(nptr: *const u8, endptr: *mut *mut u8) -> f64;
        #[cfg(not(windows))]
        fn strtof(nptr: *const u8, endptr: *mut *mut u8) -> f32;
    }
    #[cfg(windows)]
    unsafe fn strtof(nptr: *const u8, endptr: *mut *mut u8) -> f32 {
        unsafe { strtod(nptr, endptr) as f32 }
    }

    fn __validate_float_str(s: &str) -> i32 {
        let bs = s.as_bytes();
        let n = bs.len();
        if n == 0 {
            return 0;
        }
        let mut i: usize = 0;
        let mut neg = false;
        if bs[i] == b'-' {
            neg = true;
            i += 1;
        } else if bs[i] == b'+' {
            i += 1;
        }
        if i >= n {
            return 0;
        }
        let rest = &s[i..];
        if eq_ignore_ascii_case(rest, "inf") || eq_ignore_ascii_case(rest, "infinity") {
            return if neg { 2 } else { 3 };
        }
        if eq_ignore_ascii_case(rest, "nan") {
            return if neg { 4 } else { 5 };
        }
        let mut digits: usize = 0;
        while i < n && bs[i] >= b'0' && bs[i] <= b'9' {
            digits += 1;
            i += 1;
        }
        if i < n && bs[i] == b'.' {
            i += 1;
            while i < n && bs[i] >= b'0' && bs[i] <= b'9' {
                digits += 1;
                i += 1;
            }
        }
        if digits == 0 {
            return 0;
        }
        if i < n && (bs[i] == b'e' || bs[i] == b'E') {
            i += 1;
            if i < n && (bs[i] == b'-' || bs[i] == b'+') {
                i += 1;
            }
            let mut edigits: usize = 0;
            while i < n && bs[i] >= b'0' && bs[i] <= b'9' {
                edigits += 1;
                i += 1;
            }
            if edigits == 0 {
                return 0;
            }
        }
        if i != n {
            return 0;
        }
        1
    }

    pub fn __parse_f64(s: &str) -> Result<f64, crate::num::ParseFloatError> {
        let kind = __validate_float_str(s);
        if kind == 0 {
            return Result::Err(crate::num::ParseFloatError::__for(s));
        }
        if kind == 2 {
            return Result::Ok(-1.0_f64 / 0.0_f64);
        }
        if kind == 3 {
            return Result::Ok(1.0_f64 / 0.0_f64);
        }
        if kind == 4 {
            return Result::Ok(-(0.0_f64 / 0.0_f64));
        }
        if kind == 5 {
            return Result::Ok(0.0_f64 / 0.0_f64);
        }
        let bs = s.as_bytes();
        let n = bs.len();
        unsafe {
            let mut endp: *mut u8 = 0 as *mut u8;
            if n < 128 {
                let mut buf = [0u8; 128];
                crate::alloc::memcpy(buf.as_mut_ptr(), bs.as_ptr(), n);
                buf[n] = 0;
                Result::Ok(strtod(buf.as_ptr(), &mut endp))
            } else {
                let buf = crate::alloc::malloc(n + 1);
                if (buf as usize) == 0 {
                    return Result::Err(crate::num::ParseFloatError::__for(s));
                }
                crate::alloc::memcpy(buf, bs.as_ptr(), n);
                *buf.add(n) = 0;
                let val = strtod(buf as *const u8, &mut endp);
                crate::alloc::free(buf);
                Result::Ok(val)
            }
        }
    }

    pub fn __parse_f32(s: &str) -> Result<f32, crate::num::ParseFloatError> {
        let kind = __validate_float_str(s);
        if kind == 0 {
            return Result::Err(crate::num::ParseFloatError::__for(s));
        }
        if kind == 2 {
            return Result::Ok((-1.0_f64 / 0.0_f64) as f32);
        }
        if kind == 3 {
            return Result::Ok((1.0_f64 / 0.0_f64) as f32);
        }
        if kind == 4 {
            return Result::Ok((-(0.0_f64 / 0.0_f64)) as f32);
        }
        if kind == 5 {
            return Result::Ok((0.0_f64 / 0.0_f64) as f32);
        }
        let bs = s.as_bytes();
        let n = bs.len();
        unsafe {
            let mut endp: *mut u8 = 0 as *mut u8;
            if n < 128 {
                let mut buf = [0u8; 128];
                crate::alloc::memcpy(buf.as_mut_ptr(), bs.as_ptr(), n);
                buf[n] = 0;
                Result::Ok(strtof(buf.as_ptr(), &mut endp))
            } else {
                let buf = crate::alloc::malloc(n + 1);
                if (buf as usize) == 0 {
                    return Result::Err(crate::num::ParseFloatError::__for(s));
                }
                crate::alloc::memcpy(buf, bs.as_ptr(), n);
                *buf.add(n) = 0;
                let val = strtof(buf as *const u8, &mut endp);
                crate::alloc::free(buf);
                Result::Ok(val)
            }
        }
    }

    impl FromStr for f64 {
        type Err = crate::num::ParseFloatError;
        fn from_str(s: &str) -> Result<f64, crate::num::ParseFloatError> {
            __parse_f64(s)
        }
    }

    impl FromStr for f32 {
        type Err = crate::num::ParseFloatError;
        fn from_str(s: &str) -> Result<f32, crate::num::ParseFloatError> {
            __parse_f32(s)
        }
    }

    impl FromStr for crate::string::String {
        type Err = crate::num::ParseIntError;
        fn from_str(s: &str) -> Result<crate::string::String, crate::num::ParseIntError> {
            Result::Ok(crate::string::String::from(s))
        }
    }


    pub fn rfind(s: &str, pat: &str) -> Option<usize> {
        let sb = s.as_bytes();
        let pb = pat.as_bytes();
        if pb.is_empty() {
            return Option::Some(sb.len());
        }
        if pb.len() > sb.len() {
            return Option::None;
        }
        let mut i = sb.len() - pb.len() + 1;
        while i > 0 {
            i -= 1;
            let mut ok = true;
            let mut j: usize = 0;
            while j < pb.len() {
                if sb[i + j] != pb[j] {
                    ok = false;
                    break;
                }
                j += 1;
            }
            if ok {
                return Option::Some(i);
            }
        }
        Option::None
    }

    pub fn rfind_char(s: &str, ch: char) -> Option<usize> {
        let target = ch as u32;
        if target < 128 {
            let bs = s.as_bytes();
            let tb = target as u8;
            let mut i = bs.len();
            while i > 0 {
                i -= 1;
                if bs[i] == tb {
                    return Option::Some(i);
                }
            }
            return Option::None;
        }
        let mut it = char_indices(s);
        while let Option::Some((idx, c)) = it.next_back() {
            if c == ch {
                return Option::Some(idx);
            }
        }
        Option::None
    }

    pub fn rfind_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> Option<usize> {
        let mut it = char_indices(s);
        while let Option::Some((idx, c)) = it.next_back() {
            if f(c) {
                return Option::Some(idx);
            }
        }
        Option::None
    }

    pub fn rsplit_once(s: &str, ch: char) -> Option<(&str, &str)> {
        let bytes = s.as_bytes();
        let target = ch as u32;
        if target > 127 {
            return Option::None;
        }
        let tb = target as u8;
        let mut i = bytes.len();
        while i > 0 {
            i -= 1;
            if bytes[i] == tb {
                return Option::Some((&s[..i], &s[i + 1..]));
            }
        }
        Option::None
    }

    pub fn rsplit_once_str(s: &str, pat: &str) -> Option<(&str, &str)> {
        match rfind(s, pat) {
            Option::Some(idx) => Option::Some((&s[..idx], &s[idx + pat.len()..])),
            Option::None => Option::None,
        }
    }

    pub fn split_once(s: &str, ch: char) -> Option<(&str, &str)> {
        match find_char(s, ch) {
            Option::Some(idx) => Option::Some((&s[..idx], &s[idx + ch.len_utf8()..])),
            Option::None => Option::None,
        }
    }

    pub fn split_once_str(s: &str, pat: &str) -> Option<(&str, &str)> {
        match find(s, pat) {
            Option::Some(idx) => Option::Some((&s[..idx], &s[idx + pat.len()..])),
            Option::None => Option::None,
        }
    }

    pub fn split_once_fn<F: FnMut(char) -> bool>(s: &str, mut pred: F) -> Option<(&str, &str)> {
        let mut ci = char_indices(s);
        while let Option::Some((idx, ch)) = ci.next() {
            if pred(ch) {
                return Option::Some((&s[..idx], &s[idx + ch.len_utf8()..]));
            }
        }
        Option::None
    }

    pub fn rsplit_once_fn<F: FnMut(char) -> bool>(s: &str, mut pred: F) -> Option<(&str, &str)> {
        let mut last: Option<(usize, usize)> = Option::None;
        let mut ci = char_indices(s);
        while let Option::Some((idx, ch)) = ci.next() {
            if pred(ch) {
                last = Option::Some((idx, ch.len_utf8()));
            }
        }
        match last {
            Option::Some((idx, len)) => Option::Some((&s[..idx], &s[idx + len..])),
            Option::None => Option::None,
        }
    }

    pub fn split_once_char_slice(s: &str, pats: &[char]) -> Option<(&str, &str)> {
        let mut ci = char_indices(s);
        while let Option::Some((idx, ch)) = ci.next() {
            let mut i: usize = 0;
            while i < pats.len() {
                if pats[i] == ch {
                    return Option::Some((&s[..idx], &s[idx + ch.len_utf8()..]));
                }
                i += 1;
            }
        }
        Option::None
    }

    pub fn split_once_char_arr<const N: usize>(s: &str, pats: [char; N]) -> Option<(&str, &str)> {
        split_once_char_slice(s, &pats)
    }

    pub fn rsplit_once_char_slice(s: &str, pats: &[char]) -> Option<(&str, &str)> {
        let mut last: Option<(usize, usize)> = Option::None;
        let mut ci = char_indices(s);
        while let Option::Some((idx, ch)) = ci.next() {
            let mut i: usize = 0;
            while i < pats.len() {
                if pats[i] == ch {
                    last = Option::Some((idx, ch.len_utf8()));
                    break;
                }
                i += 1;
            }
        }
        match last {
            Option::Some((idx, len)) => Option::Some((&s[..idx], &s[idx + len..])),
            Option::None => Option::None,
        }
    }

    pub fn rsplit_once_char_arr<const N: usize>(s: &str, pats: [char; N]) -> Option<(&str, &str)> {
        rsplit_once_char_slice(s, &pats)
    }

    pub struct RSplitCharSlice {
        pub s: &str,
        pub pats: &[char],
        pub end: usize,
        pub done: bool,
    }
    impl crate::iter::Iterator for RSplitCharSlice {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let prefix = &self.s[..self.end];
            let mut last: Option<(usize, usize)> = Option::None;
            let mut ci = char_indices(prefix);
            while let Option::Some((idx, ch)) = ci.next() {
                let mut i: usize = 0;
                while i < self.pats.len() {
                    if self.pats[i] == ch {
                        last = Option::Some((idx, ch.len_utf8()));
                        break;
                    }
                    i += 1;
                }
            }
            match last {
                Option::Some((idx, len)) => {
                    let out = &prefix[idx + len..];
                    self.end = idx;
                    Option::Some(out)
                }
                Option::None => {
                    self.done = true;
                    Option::Some(prefix)
                }
            }
        }
    }
    pub fn rsplit_char_slice(s: &str, pats: &[char]) -> RSplitCharSlice {
        RSplitCharSlice { s, pats, end: s.len(), done: false }
    }
    pub struct RSplitCharArr<const N: usize> {
        pub s: &str,
        pub pats: [char; N],
        pub end: usize,
        pub done: bool,
    }
    impl<const N: usize> crate::iter::Iterator for RSplitCharArr<N> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let prefix = &self.s[..self.end];
            let mut last: Option<(usize, usize)> = Option::None;
            let mut ci = char_indices(prefix);
            while let Option::Some((idx, ch)) = ci.next() {
                let mut i: usize = 0;
                while i < N {
                    if self.pats[i] == ch {
                        last = Option::Some((idx, ch.len_utf8()));
                        break;
                    }
                    i += 1;
                }
            }
            match last {
                Option::Some((idx, len)) => {
                    let out = &prefix[idx + len..];
                    self.end = idx;
                    Option::Some(out)
                }
                Option::None => {
                    self.done = true;
                    Option::Some(prefix)
                }
            }
        }
    }
    pub fn rsplit_char_arr<const N: usize>(s: &str, pats: [char; N]) -> RSplitCharArr<N> {
        RSplitCharArr { s, pats, end: s.len(), done: false }
    }

    pub struct SplitInclusiveChar {
        pub s: &str,
        pub ch: char,
        pub pos: usize,
    }
    impl crate::iter::Iterator for SplitInclusiveChar {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            match find_char(rest, self.ch) {
                Option::Some(idx) => {
                    let end = idx + self.ch.len_utf8();
                    self.pos += end;
                    Option::Some(&rest[..end])
                }
                Option::None => {
                    self.pos = self.s.len();
                    Option::Some(rest)
                }
            }
        }
    }
    pub fn split_inclusive_char(s: &str, ch: char) -> SplitInclusiveChar {
        SplitInclusiveChar { s, ch, pos: 0 }
    }
    pub type SplitInclusive<P> = SplitInclusiveChar;

    pub struct SplitInclusiveStr {
        pub s: &str,
        pub pat: &str,
        pub pos: usize,
    }
    impl crate::iter::Iterator for SplitInclusiveStr {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            match find(rest, self.pat) {
                Option::Some(idx) => {
                    let end = idx + self.pat.len();
                    let adv = if end == 0 { 1 } else { end };
                    self.pos += adv;
                    Option::Some(&rest[..end])
                }
                Option::None => {
                    self.pos = self.s.len();
                    Option::Some(rest)
                }
            }
        }
    }
    pub fn split_inclusive_str(s: &str, pat: &str) -> SplitInclusiveStr {
        SplitInclusiveStr { s, pat, pos: 0 }
    }
    pub fn split_inclusive(s: &str, pat: &str) -> SplitInclusiveStr {
        SplitInclusiveStr { s, pat, pos: 0 }
    }

    pub struct SplitInclusiveFn<F> {
        pub s: &str,
        pub pred: F,
        pub pos: usize,
    }
    impl<F: FnMut(char) -> bool> crate::iter::Iterator for SplitInclusiveFn<F> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((idx, ch)) = ci.next() {
                if (self.pred)(ch) {
                    let end = idx + ch.len_utf8();
                    self.pos += end;
                    return Option::Some(&rest[..end]);
                }
            }
            self.pos = self.s.len();
            Option::Some(rest)
        }
    }
    pub fn split_inclusive_fn<F: FnMut(char) -> bool>(s: &str, pred: F) -> SplitInclusiveFn<F> {
        SplitInclusiveFn { s, pred, pos: 0 }
    }

    pub struct SplitInclusiveCharArr<const N: usize> {
        pub s: &str,
        pub pats: [char; N],
        pub pos: usize,
    }
    impl<const N: usize> crate::iter::Iterator for SplitInclusiveCharArr<N> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((idx, ch)) = ci.next() {
                let mut i: usize = 0;
                while i < N {
                    if self.pats[i] == ch {
                        let end = idx + ch.len_utf8();
                        self.pos += end;
                        return Option::Some(&rest[..end]);
                    }
                    i += 1;
                }
            }
            self.pos = self.s.len();
            Option::Some(rest)
        }
    }
    pub fn split_inclusive_char_arr<const N: usize>(s: &str, pats: [char; N]) -> SplitInclusiveCharArr<N> {
        SplitInclusiveCharArr { s, pats, pos: 0 }
    }

    pub struct SplitInclusiveCharSlice {
        pub s: &str,
        pub pats: &[char],
        pub pos: usize,
    }
    impl crate::iter::Iterator for SplitInclusiveCharSlice {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((idx, ch)) = ci.next() {
                let mut i: usize = 0;
                while i < self.pats.len() {
                    if self.pats[i] == ch {
                        let end = idx + ch.len_utf8();
                        self.pos += end;
                        return Option::Some(&rest[..end]);
                    }
                    i += 1;
                }
            }
            self.pos = self.s.len();
            Option::Some(rest)
        }
    }
    pub fn split_inclusive_char_slice(s: &str, pats: &[char]) -> SplitInclusiveCharSlice {
        SplitInclusiveCharSlice { s, pats, pos: 0 }
    }

    pub struct SplitTerminatorChar {
        pub s: &str,
        pub ch: char,
        pub pos: usize,
        pub end: usize,
        pub done: bool,
    }
    impl crate::iter::Iterator for SplitTerminatorChar {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let rest = &self.s[self.pos..self.end];
            match find_char(rest, self.ch) {
                Option::Some(idx) => {
                    self.pos += idx + self.ch.len_utf8();
                    Option::Some(&rest[..idx])
                }
                Option::None => {
                    self.done = true;
                    Option::Some(rest)
                }
            }
        }
    }
    impl crate::iter::DoubleEndedIterator for SplitTerminatorChar {
        fn next_back(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let rest = &self.s[self.pos..self.end];
            match rfind_char(rest, self.ch) {
                Option::Some(idx) => {
                    let clen = self.ch.len_utf8();
                    let out = &rest[idx + clen..];
                    self.end = self.pos + idx;
                    Option::Some(out)
                }
                Option::None => {
                    self.done = true;
                    Option::Some(rest)
                }
            }
        }
    }
    pub fn split_terminator_char(s: &str, ch: char) -> SplitTerminatorChar {
        if s.is_empty() {
            return SplitTerminatorChar { s, ch, pos: 0, end: 0, done: true };
        }
        let clen = ch.len_utf8();
        let end = match rfind_char(s, ch) {
            Option::Some(idx) if idx + clen == s.len() => idx,
            _ => s.len(),
        };
        SplitTerminatorChar { s, ch, pos: 0, end, done: false }
    }
    pub fn rsplit_terminator_char(s: &str, ch: char) -> crate::iter::Rev<SplitTerminatorChar> {
        crate::iter::Iterator::rev(split_terminator_char(s, ch))
    }

    pub struct SplitTerminatorStr {
        pub s: &str,
        pub pat: &str,
        pub pos: usize,
        pub end: usize,
        pub done: bool,
    }
    impl crate::iter::Iterator for SplitTerminatorStr {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let rest = &self.s[self.pos..self.end];
            if self.pat.is_empty() {
                if self.pos >= self.end {
                    self.done = true;
                    return Option::Some("");
                }
                let mut ci = char_indices(rest);
                let step = match ci.next() {
                    Option::Some((_, c)) => c.len_utf8(),
                    Option::None => 1,
                };
                self.pos += step;
                return Option::Some(&rest[..0]);
            }
            match find(rest, self.pat) {
                Option::Some(idx) => {
                    self.pos += idx + self.pat.len();
                    Option::Some(&rest[..idx])
                }
                Option::None => {
                    self.done = true;
                    Option::Some(rest)
                }
            }
        }
    }
    impl crate::iter::DoubleEndedIterator for SplitTerminatorStr {
        fn next_back(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let rest = &self.s[self.pos..self.end];
            if self.pat.is_empty() {
                if self.pos >= self.end {
                    self.done = true;
                    return Option::Some("");
                }
                let mut ci = char_indices(rest);
                let step = match ci.next_back() {
                    Option::Some((_, c)) => c.len_utf8(),
                    Option::None => 1,
                };
                self.end -= step;
                return Option::Some("");
            }
            match rfind(rest, self.pat) {
                Option::Some(idx) => {
                    let out = &rest[idx + self.pat.len()..];
                    self.end = self.pos + idx;
                    Option::Some(out)
                }
                Option::None => {
                    self.done = true;
                    Option::Some(rest)
                }
            }
        }
    }
    pub fn split_terminator_str(s: &str, pat: &str) -> SplitTerminatorStr {
        if s.is_empty() {
            return SplitTerminatorStr { s, pat, pos: 0, end: 0, done: true };
        }
        let end = if !pat.is_empty() && ends_with(s, pat) {
            s.len() - pat.len()
        } else {
            s.len()
        };
        SplitTerminatorStr { s, pat, pos: 0, end, done: false }
    }
    pub fn split_terminator(s: &str, pat: &str) -> SplitTerminatorStr {
        split_terminator_str(s, pat)
    }
    pub fn rsplit_terminator_str(s: &str, pat: &str) -> crate::iter::Rev<SplitTerminatorStr> {
        crate::iter::Iterator::rev(split_terminator_str(s, pat))
    }
    pub fn rsplit_terminator(s: &str, pat: &str) -> crate::iter::Rev<SplitTerminatorStr> {
        crate::iter::Iterator::rev(split_terminator_str(s, pat))
    }

    pub struct SplitTerminatorFn<F> {
        pub s: &str,
        pub pred: F,
        pub pos: usize,
    }
    impl<F: FnMut(char) -> bool> crate::iter::Iterator for SplitTerminatorFn<F> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((idx, ch)) = ci.next() {
                if (self.pred)(ch) {
                    self.pos += idx + ch.len_utf8();
                    return Option::Some(&rest[..idx]);
                }
            }
            self.pos = self.s.len();
            Option::Some(rest)
        }
    }
    pub fn split_terminator_fn<F: FnMut(char) -> bool>(s: &str, pred: F) -> SplitTerminatorFn<F> {
        SplitTerminatorFn { s, pred, pos: 0 }
    }

    pub struct SplitTerminatorCharArr<const N: usize> {
        pub s: &str,
        pub pats: [char; N],
        pub pos: usize,
    }
    impl<const N: usize> crate::iter::Iterator for SplitTerminatorCharArr<N> {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((idx, ch)) = ci.next() {
                let mut i: usize = 0;
                while i < N {
                    if self.pats[i] == ch {
                        self.pos += idx + ch.len_utf8();
                        return Option::Some(&rest[..idx]);
                    }
                    i += 1;
                }
            }
            self.pos = self.s.len();
            Option::Some(rest)
        }
    }
    pub fn split_terminator_char_arr<const N: usize>(s: &str, pats: [char; N]) -> SplitTerminatorCharArr<N> {
        SplitTerminatorCharArr { s, pats, pos: 0 }
    }

    pub struct SplitTerminatorCharSlice {
        pub s: &str,
        pub pats: &[char],
        pub pos: usize,
    }
    impl crate::iter::Iterator for SplitTerminatorCharSlice {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((idx, ch)) = ci.next() {
                let mut i: usize = 0;
                while i < self.pats.len() {
                    if self.pats[i] == ch {
                        self.pos += idx + ch.len_utf8();
                        return Option::Some(&rest[..idx]);
                    }
                    i += 1;
                }
            }
            self.pos = self.s.len();
            Option::Some(rest)
        }
    }
    pub fn split_terminator_char_slice(s: &str, pats: &[char]) -> SplitTerminatorCharSlice {
        SplitTerminatorCharSlice { s, pats, pos: 0 }
    }

    pub struct MatchIndicesStr {
        pub s: &str,
        pub pat: &str,
        pub pos: usize,
        pub done: bool,
    }
    impl crate::iter::Iterator for MatchIndicesStr {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            if self.done || self.pos > self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            match find(rest, self.pat) {
                Option::Some(off) => {
                    let start = self.pos + off;
                    let plen = self.pat.len();
                    if plen == 0 {
                        if start >= self.s.len() {
                            self.done = true;
                        } else {
                            self.pos = start + 1;
                        }
                    } else {
                        self.pos = start + plen;
                    }
                    Option::Some((start, &self.s[start..start + plen]))
                }
                Option::None => {
                    self.done = true;
                    Option::None
                }
            }
        }
    }
    pub fn match_indices(s: &str, pat: &str) -> MatchIndicesStr {
        MatchIndicesStr { s, pat, pos: 0, done: false }
    }

    pub struct MatchIndicesChar {
        pub s: &str,
        pub ch: char,
        pub pos: usize,
    }
    impl crate::iter::Iterator for MatchIndicesChar {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            match find_char(rest, self.ch) {
                Option::Some(off) => {
                    let start = self.pos + off;
                    let len = self.ch.len_utf8();
                    self.pos = start + len;
                    Option::Some((start, &self.s[start..start + len]))
                }
                Option::None => {
                    self.pos = self.s.len();
                    Option::None
                }
            }
        }
    }
    pub fn match_indices_char(s: &str, ch: char) -> MatchIndicesChar {
        MatchIndicesChar { s, ch, pos: 0 }
    }

    pub struct MatchIndicesFn<F> {
        pub s: &str,
        pub pred: F,
        pub pos: usize,
    }
    impl<F: FnMut(char) -> bool> crate::iter::Iterator for MatchIndicesFn<F> {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((off, ch)) = ci.next() {
                if (self.pred)(ch) {
                    let start = self.pos + off;
                    let len = ch.len_utf8();
                    self.pos = start + len;
                    return Option::Some((start, &self.s[start..start + len]));
                }
            }
            self.pos = self.s.len();
            Option::None
        }
    }
    pub fn match_indices_fn<F: FnMut(char) -> bool>(s: &str, pred: F) -> MatchIndicesFn<F> {
        MatchIndicesFn { s, pred, pos: 0 }
    }

    pub struct MatchIndicesCharSlice {
        pub s: &str,
        pub pat: &[char],
        pub pos: usize,
    }
    impl crate::iter::Iterator for MatchIndicesCharSlice {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((off, ch)) = ci.next() {
                let mut j: usize = 0;
                while j < self.pat.len() {
                    if self.pat[j] == ch {
                        let start = self.pos + off;
                        let len = ch.len_utf8();
                        self.pos = start + len;
                        return Option::Some((start, &self.s[start..start + len]));
                    }
                    j += 1;
                }
            }
            self.pos = self.s.len();
            Option::None
        }
    }
    pub fn match_indices_char_slice(s: &str, pat: &[char]) -> MatchIndicesCharSlice {
        MatchIndicesCharSlice { s, pat, pos: 0 }
    }

    pub struct MatchIndicesCharArr<const N: usize> {
        pub s: &str,
        pub pat: [char; N],
        pub pos: usize,
    }
    impl<const N: usize> crate::iter::Iterator for MatchIndicesCharArr<N> {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            if self.pos >= self.s.len() {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            let mut ci = char_indices(rest);
            while let Option::Some((off, ch)) = ci.next() {
                let mut j: usize = 0;
                while j < N {
                    if self.pat[j] == ch {
                        let start = self.pos + off;
                        let len = ch.len_utf8();
                        self.pos = start + len;
                        return Option::Some((start, &self.s[start..start + len]));
                    }
                    j += 1;
                }
            }
            self.pos = self.s.len();
            Option::None
        }
    }
    pub fn match_indices_char_arr<const N: usize>(s: &str, pat: [char; N]) -> MatchIndicesCharArr<N> {
        MatchIndicesCharArr { s, pat, pos: 0 }
    }

    pub struct RMatchIndicesStr {
        pub s: &str,
        pub pat: &str,
        pub end: usize,
        pub done: bool,
    }
    impl crate::iter::Iterator for RMatchIndicesStr {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            if self.done {
                return Option::None;
            }
            if self.pat.is_empty() {
                let pos = self.end;
                if pos == 0 {
                    self.done = true;
                    return Option::Some((0, ""));
                }
                let mut prev = pos - 1;
                while prev > 0 && (self.s.as_bytes()[prev] & 0xC0) == 0x80 {
                    prev -= 1;
                }
                self.end = prev;
                return Option::Some((pos, &self.s[pos..pos]));
            }
            let head = &self.s[..self.end];
            match rfind(head, self.pat) {
                Option::Some(off) => {
                    self.end = off;
                    Option::Some((off, &self.s[off..off + self.pat.len()]))
                }
                Option::None => {
                    self.done = true;
                    Option::None
                }
            }
        }
    }
    pub fn rmatch_indices(s: &str, pat: &str) -> RMatchIndicesStr {
        RMatchIndicesStr { s, pat, end: s.len(), done: false }
    }

    pub struct RMatchIndicesChar {
        pub s: &str,
        pub ch: char,
        pub end: usize,
    }
    impl crate::iter::Iterator for RMatchIndicesChar {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            if self.end == 0 {
                return Option::None;
            }
            let head = &self.s[..self.end];
            match rfind_char(head, self.ch) {
                Option::Some(off) => {
                    let len = self.ch.len_utf8();
                    self.end = off;
                    Option::Some((off, &self.s[off..off + len]))
                }
                Option::None => {
                    self.end = 0;
                    Option::None
                }
            }
        }
    }
    pub fn rmatch_indices_char(s: &str, ch: char) -> RMatchIndicesChar {
        RMatchIndicesChar { s, ch, end: s.len() }
    }

    pub struct RMatchIndicesFn<F> {
        pub s: &str,
        pub pred: F,
        pub end: usize,
    }
    impl<F: FnMut(char) -> bool> crate::iter::Iterator for RMatchIndicesFn<F> {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            let mut pos = self.end;
            while pos > 0 {
                let mut start = pos - 1;
                while start > 0 && (self.s.as_bytes()[start] & 0xC0) == 0x80 {
                    start -= 1;
                }
                let ch = match chars(&self.s[start..pos]).next() {
                    Option::Some(c) => c,
                    Option::None => {
                        self.end = 0;
                        return Option::None;
                    }
                };
                if (self.pred)(ch) {
                    self.end = start;
                    return Option::Some((start, &self.s[start..pos]));
                }
                pos = start;
            }
            self.end = 0;
            Option::None
        }
    }
    pub fn rmatch_indices_fn<F: FnMut(char) -> bool>(s: &str, pred: F) -> RMatchIndicesFn<F> {
        RMatchIndicesFn { s, pred, end: s.len() }
    }

    pub struct RMatchIndicesCharSlice {
        pub s: &str,
        pub pat: &[char],
        pub end: usize,
    }
    impl crate::iter::Iterator for RMatchIndicesCharSlice {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            let mut pos = self.end;
            while pos > 0 {
                let mut start = pos - 1;
                while start > 0 && (self.s.as_bytes()[start] & 0xC0) == 0x80 {
                    start -= 1;
                }
                let ch = match chars(&self.s[start..pos]).next() {
                    Option::Some(c) => c,
                    Option::None => {
                        self.end = 0;
                        return Option::None;
                    }
                };
                let mut j: usize = 0;
                while j < self.pat.len() {
                    if self.pat[j] == ch {
                        self.end = start;
                        return Option::Some((start, &self.s[start..pos]));
                    }
                    j += 1;
                }
                pos = start;
            }
            self.end = 0;
            Option::None
        }
    }
    pub fn rmatch_indices_char_slice(s: &str, pat: &[char]) -> RMatchIndicesCharSlice {
        RMatchIndicesCharSlice { s, pat, end: s.len() }
    }

    pub struct RMatchIndicesCharArr<const N: usize> {
        pub s: &str,
        pub pat: [char; N],
        pub end: usize,
    }
    impl<const N: usize> crate::iter::Iterator for RMatchIndicesCharArr<N> {
        type Item = (usize, &str);
        fn next(&mut self) -> Option<(usize, &str)> {
            let mut pos = self.end;
            while pos > 0 {
                let mut start = pos - 1;
                while start > 0 && (self.s.as_bytes()[start] & 0xC0) == 0x80 {
                    start -= 1;
                }
                let ch = match chars(&self.s[start..pos]).next() {
                    Option::Some(c) => c,
                    Option::None => {
                        self.end = 0;
                        return Option::None;
                    }
                };
                let mut j: usize = 0;
                while j < N {
                    if self.pat[j] == ch {
                        self.end = start;
                        return Option::Some((start, &self.s[start..pos]));
                    }
                    j += 1;
                }
                pos = start;
            }
            self.end = 0;
            Option::None
        }
    }
    pub fn rmatch_indices_char_arr<const N: usize>(s: &str, pat: [char; N]) -> RMatchIndicesCharArr<N> {
        RMatchIndicesCharArr { s, pat, end: s.len() }
    }

    pub struct SplitStr {
        pub s: &str,
        pub pat: &str,
        pub pos: usize,
        pub done: bool,
    }
    impl SplitStr {
        pub fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let rest = &self.s[self.pos..];
            if self.pat.is_empty() {
                if self.pos >= self.s.len() {
                    self.done = true;
                    return Option::Some("");
                }
                let start = self.pos;
                self.pos += 1;
                return Option::Some(&self.s[start..start]);
            }
            match find(rest, self.pat) {
                Option::Some(off) => {
                    let start = self.pos;
                    self.pos = start + off + self.pat.len();
                    Option::Some(&self.s[start..start + off])
                }
                Option::None => {
                    self.done = true;
                    Option::Some(rest)
                }
            }
        }
    }
    impl crate::iter::Iterator for SplitStr {
        type Item = &str;
        fn next(&mut self) -> Option<&str> { SplitStr::next(self) }
    }
    pub fn split_str(s: &str, pat: &str) -> SplitStr {
        SplitStr { s, pat, pos: 0, done: false }
    }

    pub struct RSplitChar {
        pub s: &str,
        pub sep: char,
        pub end: usize,
        pub done: bool,
    }
    impl RSplitChar {
        pub fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            match rfind_char(&self.s[..self.end], self.sep) {
                Option::Some(i) => {
                    let seg = &self.s[i + self.sep.len_utf8()..self.end];
                    self.end = i;
                    Option::Some(seg)
                }
                Option::None => {
                    self.done = true;
                    Option::Some(&self.s[..self.end])
                }
            }
        }
    }
    impl crate::iter::Iterator for RSplitChar {
        type Item = &str;
        fn next(&mut self) -> Option<&str> { RSplitChar::next(self) }
    }
    pub fn rsplit(s: &str, ch: char) -> RSplitChar {
        RSplitChar { s, sep: ch, end: s.len(), done: false }
    }

    pub struct RSplitStr {
        pub s: &str,
        pub pat: &str,
        pub end: usize,
        pub done: bool,
    }
    impl RSplitStr {
        pub fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let prefix = &self.s[..self.end];
            match rfind(prefix, self.pat) {
                Option::Some(idx) => {
                    let seg = &self.s[idx + self.pat.len()..self.end];
                    self.end = idx;
                    Option::Some(seg)
                }
                Option::None => {
                    self.done = true;
                    Option::Some(prefix)
                }
            }
        }
    }
    impl crate::iter::Iterator for RSplitStr {
        type Item = &str;
        fn next(&mut self) -> Option<&str> { RSplitStr::next(self) }
    }
    pub fn rsplit_str(s: &str, pat: &str) -> RSplitStr {
        RSplitStr { s, pat, end: s.len(), done: false }
    }

    pub fn starts_with_char_slice(s: &str, pat: &[char]) -> bool {
        match chars(s).next() {
            Option::Some(c) => {
                let mut i: usize = 0;
                while i < pat.len() {
                    if pat[i] == c { return true; }
                    i += 1;
                }
                false
            }
            Option::None => false,
        }
    }
    pub fn starts_with_char_arr<const N: usize>(s: &str, pat: [char; N]) -> bool {
        starts_with_char_slice(s, &pat[..])
    }
    pub fn ends_with_char_slice(s: &str, pat: &[char]) -> bool {
        match chars(s).next_back() {
            Option::Some(c) => {
                let mut i: usize = 0;
                while i < pat.len() {
                    if pat[i] == c { return true; }
                    i += 1;
                }
                false
            }
            Option::None => false,
        }
    }
    pub fn ends_with_char_arr<const N: usize>(s: &str, pat: [char; N]) -> bool {
        ends_with_char_slice(s, &pat[..])
    }
    pub fn strip_prefix_char_slice(s: &str, pat: &[char]) -> Option<&str> {
        match chars(s).next() {
            Option::Some(c) => {
                let mut i: usize = 0;
                while i < pat.len() {
                    if pat[i] == c { return Option::Some(&s[c.len_utf8()..]); }
                    i += 1;
                }
                Option::None
            }
            Option::None => Option::None,
        }
    }
    pub fn strip_prefix_char_arr<const N: usize>(s: &str, pat: [char; N]) -> Option<&str> {
        strip_prefix_char_slice(s, &pat[..])
    }
    pub fn strip_suffix_char_slice(s: &str, pat: &[char]) -> Option<&str> {
        match char_indices(s).next_back() {
            Option::Some((idx, c)) => {
                let mut i: usize = 0;
                while i < pat.len() {
                    if pat[i] == c { return Option::Some(&s[..idx]); }
                    i += 1;
                }
                Option::None
            }
            Option::None => Option::None,
        }
    }
    pub fn strip_suffix_char_arr<const N: usize>(s: &str, pat: [char; N]) -> Option<&str> {
        strip_suffix_char_slice(s, &pat[..])
    }
    pub fn find_char_slice(s: &str, pat: &[char]) -> Option<usize> {
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next() {
            let mut i: usize = 0;
            while i < pat.len() {
                if pat[i] == c { return Option::Some(idx); }
                i += 1;
            }
        }
        Option::None
    }
    pub fn find_char_arr<const N: usize>(s: &str, pat: [char; N]) -> Option<usize> {
        find_char_slice(s, &pat[..])
    }
    pub fn rfind_char_slice(s: &str, pat: &[char]) -> Option<usize> {
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next_back() {
            let mut i: usize = 0;
            while i < pat.len() {
                if pat[i] == c { return Option::Some(idx); }
                i += 1;
            }
        }
        Option::None
    }
    pub fn rfind_char_arr<const N: usize>(s: &str, pat: [char; N]) -> Option<usize> {
        rfind_char_slice(s, &pat[..])
    }
    pub fn contains_char_slice(s: &str, pat: &[char]) -> bool {
        find_char_slice(s, pat).is_some()
    }
    pub fn contains_char_arr<const N: usize>(s: &str, pat: [char; N]) -> bool {
        find_char_slice(s, &pat[..]).is_some()
    }
    pub fn trim_start_matches_char_slice(s: &str, pat: &[char]) -> &str {
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next() {
            let mut matched = false;
            let mut i: usize = 0;
            while i < pat.len() {
                if pat[i] == c { matched = true; break; }
                i += 1;
            }
            if !matched { return &s[idx..]; }
        }
        ""
    }
    pub fn trim_start_matches_char_arr<const N: usize>(s: &str, pat: [char; N]) -> &str {
        trim_start_matches_char_slice(s, &pat[..])
    }
    pub fn trim_end_matches_char_slice(s: &str, pat: &[char]) -> &str {
        let mut ci = char_indices(s);
        let mut end = s.len();
        while let Option::Some((idx, c)) = ci.next_back() {
            let mut matched = false;
            let mut i: usize = 0;
            while i < pat.len() {
                if pat[i] == c { matched = true; break; }
                i += 1;
            }
            if !matched { return &s[..end]; }
            end = idx;
        }
        ""
    }
    pub fn trim_end_matches_char_arr<const N: usize>(s: &str, pat: [char; N]) -> &str {
        trim_end_matches_char_slice(s, &pat[..])
    }
    pub fn trim_matches(s: &str, pat: &str) -> &str {
        trim_end_matches(trim_start_matches(s, pat), pat)
    }
    pub fn trim_matches_char(s: &str, ch: char) -> &str {
        trim_end_matches_char(trim_start_matches_char(s, ch), ch)
    }
    pub fn trim_matches_char_slice(s: &str, pat: &[char]) -> &str {
        trim_end_matches_char_slice(trim_start_matches_char_slice(s, pat), pat)
    }
    pub fn trim_matches_char_arr<const N: usize>(s: &str, pat: [char; N]) -> &str {
        trim_matches_char_slice(s, &pat[..])
    }
    pub fn trim_matches_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> &str {
        let mut ci = char_indices(s);
        let mut start = s.len();
        while let Option::Some((idx, c)) = ci.next() {
            if !f(c) { start = idx; break; }
        }
        let s2 = &s[start..];
        let mut ci2 = char_indices(s2);
        let mut end = s2.len();
        while let Option::Some((idx, c)) = ci2.next_back() {
            if !f(c) { return &s2[..end]; }
            end = idx;
        }
        ""
    }
    pub fn trim_start(s: &str) -> &str {
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next() {
            if !c.is_whitespace() { return &s[idx..]; }
        }
        ""
    }
    pub fn trim_end(s: &str) -> &str {
        let mut ci = char_indices(s);
        let mut end = s.len();
        while let Option::Some((idx, c)) = ci.next_back() {
            if !c.is_whitespace() { return &s[..end]; }
            end = idx;
        }
        ""
    }
    pub fn trim_ascii_start(s: &str) -> &str {
        let bytes = s.as_bytes();
        let mut i: usize = 0;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        &s[i..]
    }
    pub fn trim_ascii_end(s: &str) -> &str {
        let bytes = s.as_bytes();
        let mut end: usize = bytes.len();
        while end > 0 && bytes[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        &s[..end]
    }
    pub fn trim_ascii(s: &str) -> &str {
        trim_ascii_end(trim_ascii_start(s))
    }

    #[derive(Clone)]
    pub struct EscapeDebug {
        buf: crate::string::String,
        pos: usize,
    }
    impl crate::iter::Iterator for EscapeDebug {
        type Item = char;
        fn next(&mut self) -> Option<char> {
            let s = self.buf.as_str();
            if self.pos >= s.len() {
                return Option::None;
            }
            let mut it = char_indices(&s[self.pos..]);
            if let Option::Some((_, c)) = it.next() {
                self.pos += c.len_utf8();
                Option::Some(c)
            } else {
                Option::None
            }
        }
    }
    impl crate::fmt::Display for EscapeDebug {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str(&self.buf.as_str()[self.pos..])
        }
    }
    impl crate::fmt::Debug for EscapeDebug {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&&self.buf.as_str()[self.pos..], f)
        }
    }
    fn decode_utf8_char(bytes: &[u8], pos: usize) -> (char, usize) {
        let b0 = bytes[pos];
        if b0 < 0x80 {
            (b0 as char, 1)
        } else if b0 < 0xE0 && pos + 1 < bytes.len() {
            let cp = (((b0 & 0x1F) as u32) << 6) | ((bytes[pos + 1] & 0x3F) as u32);
            (unsafe { crate::mem::transmute::<u32, char>(cp) }, 2)
        } else if b0 < 0xF0 && pos + 2 < bytes.len() {
            let cp = (((b0 & 0x0F) as u32) << 12)
                | (((bytes[pos + 1] & 0x3F) as u32) << 6)
                | ((bytes[pos + 2] & 0x3F) as u32);
            (unsafe { crate::mem::transmute::<u32, char>(cp) }, 3)
        } else if pos + 3 < bytes.len() {
            let cp = (((b0 & 0x07) as u32) << 18)
                | (((bytes[pos + 1] & 0x3F) as u32) << 12)
                | (((bytes[pos + 2] & 0x3F) as u32) << 6)
                | ((bytes[pos + 3] & 0x3F) as u32);
            (unsafe { crate::mem::transmute::<u32, char>(cp) }, 4)
        } else {
            ('\u{FFFD}', 1)
        }
    }
    #[derive(Clone, Debug)]
    pub struct EncodeUtf16 {
        s: &str,
        pos: usize,
        extra: u16,
    }
    impl crate::iter::Iterator for EncodeUtf16 {
        type Item = u16;
        fn next(&mut self) -> Option<u16> {
            if self.extra != 0 {
                let x = self.extra;
                self.extra = 0;
                return Option::Some(x);
            }
            let bytes = self.s.as_bytes();
            if self.pos >= bytes.len() {
                return Option::None;
            }
            let (ch, w) = decode_utf8_char(bytes, self.pos);
            self.pos += w;
            let cp = ch as u32;
            if cp <= 0xFFFF {
                Option::Some(cp as u16)
            } else {
                let adj = cp - 0x10000;
                let hi = (0xD800 + (adj >> 10)) as u16;
                let lo = (0xDC00 + (adj & 0x3FF)) as u16;
                self.extra = lo;
                Option::Some(hi)
            }
        }
    }
    pub fn encode_utf16(s: &str) -> EncodeUtf16 {
        EncodeUtf16 { s, pos: 0, extra: 0 }
    }

    pub fn escape_debug(s: &str) -> EscapeDebug {
        let mut out = crate::string::String::with_capacity(s.len());
        let mut it = chars(s);
        while let Option::Some(c) = it.next() {
            match c {
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                '\n' => out.push_str("\\n"),
                '\\' => out.push_str("\\\\"),
                '\'' => out.push_str("\\'"),
                '\"' => out.push_str("\\\""),
                '\0' => out.push_str("\\0"),
                _ => {
                    let cp = c as u32;
                    if cp < 0x20 || cp == 0x7F {
                        out.push_str("\\u{");
                        let hex = b"0123456789abcdef";
                        if cp >= 0x10 {
                            out.push(hex[((cp >> 4) & 0xF) as usize] as char);
                        }
                        out.push(hex[(cp & 0xF) as usize] as char);
                        out.push('}');
                    } else {
                        out.push(c);
                    }
                }
            }
        }
        EscapeDebug { buf: out, pos: 0 }
    }

    pub type EscapeUnicode = EscapeDebug;

    pub fn escape_unicode(s: &str) -> EscapeUnicode {
        let mut buf = crate::string::String::new();
        for c in chars(s) {
            for e in c.escape_unicode() {
                buf.push(e);
            }
        }
        EscapeDebug { buf, pos: 0 }
    }

    pub type EscapeDefault = EscapeDebug;

    pub fn escape_default(s: &str) -> EscapeDefault {
        let mut out = crate::string::String::with_capacity(s.len());
        let mut it = chars(s);
        while let Option::Some(c) = it.next() {
            match c {
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                '\n' => out.push_str("\\n"),
                '\\' => out.push_str("\\\\"),
                '\'' => out.push_str("\\'"),
                '\"' => out.push_str("\\\""),
                _ => {
                    let cp = c as u32;
                    if cp >= 0x20 && cp <= 0x7E {
                        out.push(c);
                    } else {
                        out.push_str("\\u{");
                        let hex = b"0123456789abcdef";
                        let mut shift: u32 = 20;
                        let mut started = false;
                        while shift > 0 {
                            let nib = ((cp >> shift) & 0xF) as usize;
                            if started || nib != 0 {
                                out.push(hex[nib] as char);
                                started = true;
                            }
                            shift -= 4;
                        }
                        out.push(hex[(cp & 0xF) as usize] as char);
                        out.push('}');
                    }
                }
            }
        }
        EscapeDebug { buf: out, pos: 0 }
    }
}

pub mod ascii {
    use crate::option::Option;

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

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    #[repr(u8)]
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
        pub const unsafe fn from_u8_unchecked(b: u8) -> Char {
            unsafe { crate::mem::transmute::<u8, Char>(b) }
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

