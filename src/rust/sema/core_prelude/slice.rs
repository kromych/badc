pub mod slice {
    use crate::option::Option;
    use crate::result::Result;

    pub type Iter<T> = SliceIter<T>;
    pub type IterMut<T> = SliceIterMut<T>;

    pub unsafe fn from_raw_parts<T>(_data: *const T, _len: usize) -> &[T] {
        panic!("from_raw_parts intrinsic")
    }

    pub unsafe fn from_raw_parts_mut<T>(_data: *mut T, _len: usize) -> &mut [T] {
        panic!("from_raw_parts_mut intrinsic")
    }

    pub fn from_ref<T>(s: &T) -> &[T] {
        unsafe { from_raw_parts(s as *const T, 1) }
    }

    pub fn from_mut<T>(s: &mut T) -> &mut [T] {
        unsafe { from_raw_parts_mut(s as *mut T, 1) }
    }

    pub struct SliceEnumerate<T> {
        pub data: &[T],
        pub idx: usize,
    }

    impl<T> SliceEnumerate<T> {
        pub fn next(&mut self) -> Option<(usize, &T)> {
            if self.idx < self.data.len() {
                let i = self.idx;
                self.idx += 1;
                Option::Some((i, &self.data[i]))
            } else {
                Option::None
            }
        }
    }

    pub struct SliceIter<T> {
        pub data: &[T],
        pub idx: usize,
        pub end: usize,
    }

    impl<T> crate::clone::Clone for SliceIter<T> {
        fn clone(&self) -> SliceIter<T> {
            SliceIter {
                data: self.data,
                idx: self.idx,
                end: self.end,
            }
        }
    }

    impl<T> SliceIter<T> {
        pub fn next(&mut self) -> Option<&T> {
            if self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                Option::Some(&self.data[i])
            } else {
                Option::None
            }
        }

        pub fn next_back(&mut self) -> Option<&T> {
            if self.idx < self.end {
                self.end -= 1;
                Option::Some(&self.data[self.end])
            } else {
                Option::None
            }
        }

        pub fn as_slice(&self) -> &[T] {
            &self.data[self.idx..self.end]
        }

        pub fn len(&self) -> usize {
            self.end - self.idx
        }

        pub fn enumerate(self) -> SliceEnumerate<T> {
            SliceEnumerate {
                data: self.data,
                idx: self.idx,
            }
        }

        pub fn any<F: FnMut(&T) -> bool>(&mut self, mut f: F) -> bool {
            while self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                if f(&self.data[i]) {
                    return true;
                }
            }
            false
        }

        pub fn all<F: FnMut(&T) -> bool>(&mut self, mut f: F) -> bool {
            while self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                if !f(&self.data[i]) {
                    return false;
                }
            }
            true
        }
    }

    pub struct Windows<T> {
        pub data: &[T],
        pub size: usize,
        pub idx: usize,
    }

    impl<T> Windows<T> {
        pub fn next(&mut self) -> Option<&[T]> {
            if self.size > 0 && self.idx + self.size <= self.data.len() {
                let start = self.idx;
                self.idx += 1;
                Option::Some(&self.data[start..start + self.size])
            } else {
                Option::None
            }
        }
    }

    pub fn first<T>(s: &[T]) -> Option<&T> {
        if s.len() > 0 {
            Option::Some(&s[0])
        } else {
            Option::None
        }
    }

    pub fn last<T>(s: &[T]) -> Option<&T> {
        if s.len() > 0 {
            Option::Some(&s[s.len() - 1])
        } else {
            Option::None
        }
    }

    pub fn split_first<T>(s: &[T]) -> Option<(&T, &[T])> {
        if s.len() > 0 {
            Option::Some((&s[0], &s[1..]))
        } else {
            Option::None
        }
    }

    pub fn split_last<T>(s: &[T]) -> Option<(&T, &[T])> {
        if s.len() > 0 {
            Option::Some((&s[s.len() - 1], &s[..s.len() - 1]))
        } else {
            Option::None
        }
    }

    pub fn split_first_mut<T>(s: &mut [T]) -> Option<(&mut T, &mut [T])> {
        if s.len() > 0 {
            let (first, rest) = split_at_mut(s, 1);
            Option::Some((&mut first[0], rest))
        } else {
            Option::None
        }
    }

    pub fn split_last_mut<T>(s: &mut [T]) -> Option<(&mut T, &mut [T])> {
        let len = s.len();
        if len > 0 {
            let (rest, last) = split_at_mut(s, len - 1);
            Option::Some((&mut last[0], rest))
        } else {
            Option::None
        }
    }

    pub fn get<T>(s: &[T], idx: usize) -> Option<&T> {
        if idx < s.len() {
            Option::Some(&s[idx])
        } else {
            Option::None
        }
    }

    pub struct SliceIterMut<T> {
        pub data: &mut [T],
        pub idx: usize,
        pub end: usize,
    }

    impl<T> SliceIterMut<T> {
        pub fn next(&mut self) -> Option<&mut T> {
            if self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                Option::Some(&mut self.data[i])
            } else {
                Option::None
            }
        }

        pub fn next_back(&mut self) -> Option<&mut T> {
            if self.idx < self.end {
                self.end -= 1;
                Option::Some(&mut self.data[self.end])
            } else {
                Option::None
            }
        }

        pub fn len(&self) -> usize {
            self.end - self.idx
        }
    }

    impl<T> crate::iter::ExactSizeIterator for SliceIter<T> {
        fn len(&self) -> usize {
            SliceIter::len(self)
        }
    }

    impl<T> crate::iter::ExactSizeIterator for SliceIterMut<T> {
        fn len(&self) -> usize {
            SliceIterMut::len(self)
        }
    }

    impl<T> crate::iter::Iterator for SliceIter<T> {
        type Item = &T;
        fn next(&mut self) -> Option<&T> {
            SliceIter::next(self)
        }
    }

    impl<T> crate::iter::DoubleEndedIterator for SliceIter<T> {
        fn next_back(&mut self) -> Option<&T> {
            SliceIter::next_back(self)
        }
    }

    impl<T> crate::iter::Iterator for SliceIterMut<T> {
        type Item = &mut T;
        fn next(&mut self) -> Option<&mut T> {
            SliceIterMut::next(self)
        }
    }

    impl<T> crate::iter::DoubleEndedIterator for SliceIterMut<T> {
        fn next_back(&mut self) -> Option<&mut T> {
            SliceIterMut::next_back(self)
        }
    }

    impl<T> crate::iter::Iterator for SliceEnumerate<T> {
        type Item = (usize, &T);
        fn next(&mut self) -> Option<(usize, &T)> {
            SliceEnumerate::next(self)
        }
    }

    impl<T> crate::iter::Iterator for Windows<T> {
        type Item = &[T];
        fn next(&mut self) -> Option<&[T]> {
            Windows::next(self)
        }
    }

    pub struct Chunks<T> {
        pub data: &[T],
        pub size: usize,
        pub pos: usize,
    }

    impl<T> Chunks<T> {
        pub fn next(&mut self) -> Option<&[T]> {
            if self.size == 0 || self.pos >= self.data.len() {
                return Option::None;
            }
            let start = self.pos;
            let mut end = start + self.size;
            if end > self.data.len() {
                end = self.data.len();
            }
            self.pos = end;
            Option::Some(&self.data[start..end])
        }
    }

    impl<T> crate::iter::Iterator for Chunks<T> {
        type Item = &[T];
        fn next(&mut self) -> Option<&[T]> {
            Chunks::next(self)
        }
    }

    pub fn iter<T>(s: &[T]) -> SliceIter<T> {
        let end = s.len();
        SliceIter { data: s, idx: 0, end }
    }

    pub fn iter_mut<T>(s: &mut [T]) -> SliceIterMut<T> {
        let end = s.len();
        SliceIterMut { data: s, idx: 0, end }
    }

    pub struct ChunksExact<T> {
        pub data: &[T],
        pub size: usize,
        pub pos: usize,
        pub end: usize,
    }

    impl<T> ChunksExact<T> {
        pub fn remainder(&self) -> &[T] {
            &self.data[self.end..]
        }
        pub fn next(&mut self) -> Option<&[T]> {
            if self.size == 0 || self.pos + self.size > self.end {
                return Option::None;
            }
            let start = self.pos;
            self.pos += self.size;
            Option::Some(&self.data[start..self.pos])
        }
    }

    impl<T> crate::iter::Iterator for ChunksExact<T> {
        type Item = &[T];
        fn next(&mut self) -> Option<&[T]> {
            ChunksExact::next(self)
        }
    }

    impl<T> crate::iter::ExactSizeIterator for ChunksExact<T> {
        fn len(&self) -> usize {
            if self.size == 0 || self.pos >= self.end { 0 } else { (self.end - self.pos) / self.size }
        }
    }

    pub fn chunks<T>(s: &[T], size: usize) -> Chunks<T> {
        Chunks { data: s, size, pos: 0 }
    }

    pub fn chunks_exact<T>(s: &[T], size: usize) -> ChunksExact<T> {
        let rem = if size == 0 { 0 } else { s.len() % size };
        ChunksExact { data: s, size, pos: 0, end: s.len() - rem }
    }

    pub fn rchunks<T>(s: &[T], size: usize) -> Chunks<T> {
        Chunks { data: s, size, pos: 0 }
    }

    pub fn rchunks_exact<T>(s: &[T], size: usize) -> ChunksExact<T> {
        chunks_exact(s, size)
    }

    pub struct ChunksMut<T> {
        pub ptr: *mut T,
        pub len: usize,
        pub size: usize,
        pub pos: usize,
    }

    impl<T> ChunksMut<T> {
        pub fn next(&mut self) -> Option<&mut [T]> {
            if self.pos >= self.len || self.size == 0 {
                return Option::None;
            }
            let start = self.pos;
            let rem = self.len - start;
            let n = if rem < self.size { rem } else { self.size };
            self.pos = start + n;
            unsafe { Option::Some(from_raw_parts_mut(self.ptr.add(start), n)) }
        }
    }

    impl<T> crate::iter::Iterator for ChunksMut<T> {
        type Item = &mut [T];
        fn next(&mut self) -> Option<&mut [T]> {
            ChunksMut::next(self)
        }
    }

    pub struct ChunksExactMut<T> {
        pub ptr: *mut T,
        pub end: usize,
        pub total: usize,
        pub size: usize,
        pub pos: usize,
    }

    impl<T> ChunksExactMut<T> {
        pub fn into_remainder(self) -> &mut [T] {
            unsafe { from_raw_parts_mut(self.ptr.add(self.end), self.total - self.end) }
        }
        pub fn next(&mut self) -> Option<&mut [T]> {
            if self.size == 0 || self.pos + self.size > self.end {
                return Option::None;
            }
            let start = self.pos;
            self.pos += self.size;
            unsafe { Option::Some(from_raw_parts_mut(self.ptr.add(start), self.size)) }
        }
    }

    impl<T> crate::iter::Iterator for ChunksExactMut<T> {
        type Item = &mut [T];
        fn next(&mut self) -> Option<&mut [T]> {
            ChunksExactMut::next(self)
        }
    }

    impl<T> crate::iter::ExactSizeIterator for ChunksExactMut<T> {
        fn len(&self) -> usize {
            if self.size == 0 || self.pos >= self.end { 0 } else { (self.end - self.pos) / self.size }
        }
    }

    pub fn chunks_mut<T>(s: &mut [T], size: usize) -> ChunksMut<T> {
        ChunksMut { ptr: s.as_mut_ptr(), len: s.len(), size, pos: 0 }
    }

    pub fn chunks_exact_mut<T>(s: &mut [T], size: usize) -> ChunksExactMut<T> {
        let n = s.len();
        let rem = if size == 0 { 0 } else { n % size };
        ChunksExactMut { ptr: s.as_mut_ptr(), end: n - rem, total: n, size, pos: 0 }
    }

    pub fn rchunks_mut<T>(s: &mut [T], size: usize) -> ChunksMut<T> {
        chunks_mut(s, size)
    }

    pub fn rchunks_exact_mut<T>(s: &mut [T], size: usize) -> ChunksExactMut<T> {
        chunks_exact_mut(s, size)
    }

    pub unsafe fn get_unchecked<T>(s: &[T], index: usize) -> &T {
        &s[index]
    }

    pub fn get_mut<T>(s: &mut [T], index: usize) -> Option<&mut T> {
        if index < s.len() {
            Option::Some(&mut s[index])
        } else {
            Option::None
        }
    }

    pub unsafe fn get_unchecked_mut<T>(s: &mut [T], index: usize) -> &mut T {
        &mut s[index]
    }

    pub fn first_mut<T>(s: &mut [T]) -> Option<&mut T> {
        if s.len() > 0 {
            Option::Some(&mut s[0])
        } else {
            Option::None
        }
    }

    pub fn last_mut<T>(s: &mut [T]) -> Option<&mut T> {
        let n = s.len();
        if n > 0 {
            Option::Some(&mut s[n - 1])
        } else {
            Option::None
        }
    }

    pub fn split_at_mut<T>(s: &mut [T], mid: usize) -> (&mut [T], &mut [T]) {
        let ptr = s.as_mut_ptr();
        let len = s.len();
        if mid > len {
            panic!("mid > len");
        }
        unsafe {
            (
                from_raw_parts_mut(ptr, mid),
                from_raw_parts_mut(ptr.add(mid), len - mid),
            )
        }
    }

    pub fn rotate_left<T>(s: &mut [T], mid: usize) {
        let n = s.len();
        if n == 0 || mid == 0 || mid == n {
            return;
        }
        let k = mid % n;
        if k == 0 {
            return;
        }
        reverse(&mut s[..k]);
        reverse(&mut s[k..]);
        reverse(s);
    }

    pub fn rotate_right<T>(s: &mut [T], k: usize) {
        let n = s.len();
        if n == 0 || k == 0 {
            return;
        }
        let r = k % n;
        if r != 0 {
            rotate_left(s, n - r);
        }
    }

    pub fn sort_unstable<T: crate::cmp::Ord>(s: &mut [T]) {
        sort(s);
    }

    pub fn join<T: crate::convert::AsRef<str>>(s: &[T], sep: &str) -> crate::string::String {
        let mut out = crate::string::String::new();
        let mut i: usize = 0;
        while i < s.len() {
            if i > 0 {
                out.push_str(sep);
            }
            out.push_str(<T as crate::convert::AsRef<str>>::as_ref(&s[i]));
            i += 1;
        }
        out
    }

    pub fn sort_unstable_by<T, F: FnMut(&T, &T) -> crate::cmp::Ordering>(s: &mut [T], compare: F) {
        sort_by(s, compare);
    }

    pub fn swap<T>(s: &mut [T], a: usize, b: usize) {
        if a != b {
            let elem_sz = crate::mem::size_of::<T>();
            let base = s.as_mut_ptr() as usize;
            let pa = (base + a * elem_sz) as *mut T;
            let pb = (base + b * elem_sz) as *mut T;
            unsafe { crate::ptr::swap(pa, pb); }
        }
    }

    pub fn reverse<T>(s: &mut [T]) {
        let mut lo: usize = 0;
        let mut hi: usize = s.len();
        while lo + 1 < hi {
            hi -= 1;
            swap(s, lo, hi);
            lo += 1;
        }
    }

    pub fn contains<T: crate::cmp::PartialEq>(s: &[T], x: &T) -> bool {
        let mut i: usize = 0;
        while i < s.len() {
            if s[i] == *x {
                return true;
            }
            i += 1;
        }
        false
    }

    pub fn starts_with<T: crate::cmp::PartialEq>(s: &[T], needle: &[T]) -> bool {
        if needle.len() > s.len() {
            return false;
        }
        let mut i: usize = 0;
        while i < needle.len() {
            if s[i] != needle[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn ends_with<T: crate::cmp::PartialEq>(s: &[T], needle: &[T]) -> bool {
        if needle.len() > s.len() {
            return false;
        }
        let off = s.len() - needle.len();
        let mut i: usize = 0;
        while i < needle.len() {
            if s[off + i] != needle[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn copy_from_slice<T: crate::marker::Copy>(dst: &mut [T], src: &[T]) {
        let elem_sz = crate::mem::size_of::<T>();
        if dst.len() > 0 && elem_sz > 0 {
            unsafe {
                crate::alloc::memcpy(
                    dst.as_mut_ptr() as *mut u8,
                    src.as_ptr() as *const u8,
                    dst.len() * elem_sz,
                );
            }
        }
    }

    pub fn fill<T: crate::clone::Clone>(s: &mut [T], value: T) {
        let mut i: usize = 0;
        while i < s.len() {
            s[i] = value.clone();
            i += 1;
        }
    }

    pub fn split_at<T>(s: &[T], mid: usize) -> (&[T], &[T]) {
        (&s[..mid], &s[mid..])
    }

    pub fn sort<T: crate::cmp::Ord>(s: &mut [T]) {
        let n = s.len();
        let mut i: usize = 1;
        while i < n {
            let mut j = i;
            while j > 0 && s[j] < s[j - 1] {
                swap(s, j - 1, j);
                j -= 1;
            }
            i += 1;
        }
    }

    pub fn sort_by<T, F: FnMut(&T, &T) -> crate::cmp::Ordering>(s: &mut [T], mut cmp: F) {
        let n = s.len();
        let mut i: usize = 1;
        while i < n {
            let mut j = i;
            while j > 0 {
                if cmp(&s[j], &s[j - 1]) == crate::cmp::Ordering::Less {
                    swap(s, j - 1, j);
                    j -= 1;
                } else {
                    break;
                }
            }
            i += 1;
        }
    }

    pub fn windows<T>(s: &[T], size: usize) -> Windows<T> {
        Windows {
            data: s,
            size,
            idx: 0,
        }
    }

    pub fn binary_search<T: crate::cmp::Ord>(s: &[T], x: &T) -> Result<usize, usize> {
        binary_search_by(s, |p| crate::cmp::Ord::cmp(p, x))
    }

    pub fn first_chunk<T, const N: usize>(s: &[T]) -> Option<&[T; N]> {
        if s.len() < N {
            Option::None
        } else {
            unsafe { Option::Some(&*(s.as_ptr() as *const [T; N])) }
        }
    }

    pub fn last_chunk<T, const N: usize>(s: &[T]) -> Option<&[T; N]> {
        if s.len() < N {
            Option::None
        } else {
            let off = s.len() - N;
            unsafe { Option::Some(&*(s.as_ptr().add(off) as *const [T; N])) }
        }
    }

    pub fn binary_search_by<T, F: FnMut(&T) -> crate::cmp::Ordering>(
        s: &[T],
        mut f: F,
    ) -> Result<usize, usize> {
        let mut lo: usize = 0;
        let mut hi: usize = s.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match f(&s[mid]) {
                crate::cmp::Ordering::Less => lo = mid + 1,
                crate::cmp::Ordering::Greater => hi = mid,
                crate::cmp::Ordering::Equal => return Result::Ok(mid),
            }
        }
        Result::Err(lo)
    }

    pub fn binary_search_by_key<T, K, F: FnMut(&T) -> K>(
        s: &[T],
        b: &K,
        mut f: F,
    ) -> Result<usize, usize> {
        let mut lo: usize = 0;
        let mut hi: usize = s.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let k = f(&s[mid]);
            match crate::cmp::Ord::cmp(&k, b) {
                crate::cmp::Ordering::Less => lo = mid + 1,
                crate::cmp::Ordering::Greater => hi = mid,
                crate::cmp::Ordering::Equal => return Result::Ok(mid),
            }
        }
        Result::Err(lo)
    }
}

