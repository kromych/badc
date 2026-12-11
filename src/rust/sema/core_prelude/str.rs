pub mod str {
    use crate::option::Option;
    use crate::result::Result;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct Utf8Error {
        pub valid_up_to: usize,
    }

    impl Utf8Error {
        pub fn valid_up_to(&self) -> usize {
            self.valid_up_to
        }
        pub fn error_len(&self) -> Option<usize> {
            Option::Some(1)
        }
    }

    pub unsafe fn from_utf8_unchecked(v: &[u8]) -> &str {
        unsafe { *(&v as *const &[u8] as *const &str) }
    }

    pub fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> {
        let len = v.len();
        let mut i: usize = 0;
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

    pub struct SplitChar {
        pub s: &str,
        pub sep: u8,
        pub pos: usize,
        pub done: bool,
    }

    impl SplitChar {
        pub fn next(&mut self) -> Option<&str> {
            if self.done {
                return Option::None;
            }
            let bytes = self.s.as_bytes();
            let start = self.pos;
            let mut i = start;
            while i < bytes.len() {
                if bytes[i] == self.sep {
                    self.pos = i + 1;
                    return Option::Some(&self.s[start..i]);
                }
                i += 1;
            }
            self.done = true;
            Option::Some(&self.s[start..])
        }
    }

    impl crate::iter::Iterator for SplitChar {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            SplitChar::next(self)
        }
    }

    pub fn split(s: &str, ch: char) -> SplitChar {
        SplitChar {
            s,
            sep: (ch as u32) as u8,
            pos: 0,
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
    }

    impl crate::iter::DoubleEndedIterator for Bytes {
        fn next_back(&mut self) -> Option<u8> {
            Bytes::next_back(self)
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
    }

    impl Lines {
        pub fn next(&mut self) -> Option<&str> {
            let bs = self.s.as_bytes();
            if self.pos >= bs.len() {
                return Option::None;
            }
            let start = self.pos;
            let mut i = start;
            while i < bs.len() && bs[i] != b'\n' {
                i += 1;
            }
            let end = if i > start && bs[i - 1] == b'\r' { i - 1 } else { i };
            self.pos = if i < bs.len() { i + 1 } else { bs.len() };
            Option::Some(&self.s[start..end])
        }
    }

    impl crate::iter::Iterator for Lines {
        type Item = &str;
        fn next(&mut self) -> Option<&str> {
            Lines::next(self)
        }
    }

    pub fn lines(s: &str) -> Lines {
        Lines { s, pos: 0 }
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

    pub fn find_char(s: &str, ch: char) -> Option<usize> {
        let mut ci = char_indices(s);
        while let Option::Some((idx, c)) = ci.next() {
            if c == ch {
                return Option::Some(idx);
            }
        }
        Option::None
    }

    pub fn contains_char(s: &str, ch: char) -> bool {
        find_char(s, ch).is_some()
    }

    pub fn starts_with_char(s: &str, ch: char) -> bool {
        match chars(s).next() {
            Option::Some(c) => c == ch,
            Option::None => false,
        }
    }

    pub fn ends_with_char(s: &str, ch: char) -> bool {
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
        (&s[..mid], &s[mid..])
    }

    pub struct SplitNChar {
        pub s: &str,
        pub sep: u8,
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
            let bytes = self.s.as_bytes();
            let start = self.pos;
            let mut i = start;
            while i < bytes.len() {
                if bytes[i] == self.sep {
                    self.pos = i + 1;
                    self.rem -= 1;
                    return Option::Some(&self.s[start..i]);
                }
                i += 1;
            }
            self.rem = 0;
            self.done = true;
            Option::Some(&self.s[start..])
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
            sep: (ch as u32) as u8,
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
        let mut out = crate::string::String::with_capacity(s.len() * n);
        let mut i: usize = 0;
        while i < n {
            out.push_str(s);
            i += 1;
        }
        out
    }

    pub fn replace(s: &str, from: &str, to: &str) -> crate::string::String {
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

    pub fn to_lowercase(s: &str) -> crate::string::String {
        to_ascii_lowercase(s)
    }

    pub fn to_uppercase(s: &str) -> crate::string::String {
        to_ascii_uppercase(s)
    }

    pub fn __parse_u128(s: &str) -> Result<u128, crate::num::ParseIntError> {
        let bs = s.as_bytes();
        if bs.len() == 0 {
            return Result::Err(crate::num::ParseIntError);
        }
        let mut i: usize = 0;
        if bs[0] == b'+' {
            i = 1;
            if i >= bs.len() {
                return Result::Err(crate::num::ParseIntError);
            }
        }
        let mut acc: u128 = 0;
        while i < bs.len() {
            let b = bs[i];
            if b < b'0' || b > b'9' {
                return Result::Err(crate::num::ParseIntError);
            }
            acc = acc * 10 + ((b - b'0') as u128);
            i += 1;
        }
        Result::Ok(acc)
    }

    pub fn __parse_i128(s: &str) -> Result<i128, crate::num::ParseIntError> {
        let bs = s.as_bytes();
        if bs.len() == 0 {
            return Result::Err(crate::num::ParseIntError);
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
            return Result::Err(crate::num::ParseIntError);
        }
        let mut acc: i128 = 0;
        while i < bs.len() {
            let b = bs[i];
            if b < b'0' || b > b'9' {
                return Result::Err(crate::num::ParseIntError);
            }
            let d = (b - b'0') as i128;
            acc = if neg { acc * 10 - d } else { acc * 10 + d };
            i += 1;
        }
        Result::Ok(acc)
    }

    impl FromStr for bool {
        type Err = crate::num::ParseIntError;
        fn from_str(s: &str) -> Result<bool, crate::num::ParseIntError> {
            if s == "true" {
                Result::Ok(true)
            } else if s == "false" {
                Result::Ok(false)
            } else {
                Result::Err(crate::num::ParseIntError)
            }
        }
    }

    impl FromStr for i8 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i8, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) => Result::Ok(v as i8), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for i16 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i16, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) => Result::Ok(v as i16), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for i32 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i32, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) => Result::Ok(v as i32), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for i64 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i64, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) => Result::Ok(v as i64), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for i128 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<i128, crate::num::ParseIntError> { __parse_i128(s) } }
    impl FromStr for isize { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<isize, crate::num::ParseIntError> { match __parse_i128(s) { Result::Ok(v) => Result::Ok(v as isize), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u8 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u8, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) => Result::Ok(v as u8), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u16 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u16, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) => Result::Ok(v as u16), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u32 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u32, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) => Result::Ok(v as u32), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u64 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u64, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) => Result::Ok(v as u64), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for u128 { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<u128, crate::num::ParseIntError> { __parse_u128(s) } }
    impl FromStr for usize { type Err = crate::num::ParseIntError; fn from_str(s: &str) -> Result<usize, crate::num::ParseIntError> { match __parse_u128(s) { Result::Ok(v) => Result::Ok(v as usize), Result::Err(e) => Result::Err(e) } } }
    impl FromStr for crate::string::String {
        type Err = crate::num::ParseIntError;
        fn from_str(s: &str) -> Result<crate::string::String, crate::num::ParseIntError> {
            Result::Ok(crate::string::String::from(s))
        }
    }

    pub fn parse<F: FromStr>(s: &str) -> Result<F, F::Err> {
        F::from_str(s)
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
        let mut found: Option<usize> = Option::None;
        let mut it = char_indices(s);
        while let Option::Some((idx, c)) = it.next() {
            if c == ch {
                found = Option::Some(idx);
            }
        }
        found
    }

    pub fn rfind_fn<F: FnMut(char) -> bool>(s: &str, mut f: F) -> Option<usize> {
        let mut found: Option<usize> = Option::None;
        let mut it = char_indices(s);
        while let Option::Some((idx, c)) = it.next() {
            if f(c) {
                found = Option::Some(idx);
            }
        }
        found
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
}

