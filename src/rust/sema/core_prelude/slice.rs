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

    #[inline]
    pub fn from_ref<T>(s: &T) -> &[T] {
        unsafe { from_raw_parts(s as *const T, 1) }
    }

    #[inline]
    pub fn from_mut<T>(s: &mut T) -> &mut [T] {
        unsafe { from_raw_parts_mut(s as *mut T, 1) }
    }

    pub struct SliceEnumerate<T> {
        pub data: &[T],
        pub idx: usize,
    }

    impl<T> SliceEnumerate<T> {
        #[inline]
        pub fn next(&mut self) -> Option<(usize, &T)> {
            if self.idx < self.data.len() {
                let i = self.idx;
                self.idx += 1;
                unsafe { Option::Some((i, &*self.data.as_ptr().add(i))) }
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
        #[inline]
        fn clone(&self) -> SliceIter<T> {
            SliceIter {
                data: self.data,
                idx: self.idx,
                end: self.end,
            }
        }
    }

    impl<T> crate::default::Default for SliceIter<T> {
        #[inline]
        fn default() -> SliceIter<T> {
            SliceIter {
                data: &[],
                idx: 0,
                end: 0,
            }
        }
    }

    impl<T> SliceIter<T> {
        #[inline]
        pub fn next(&mut self) -> Option<&T> {
            if self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                unsafe { Option::Some(&*self.data.as_ptr().add(i)) }
            } else {
                Option::None
            }
        }

        #[inline]
        pub fn next_back(&mut self) -> Option<&T> {
            if self.idx < self.end {
                self.end -= 1;
                unsafe { Option::Some(&*self.data.as_ptr().add(self.end)) }
            } else {
                Option::None
            }
        }

        #[inline]
        pub fn as_slice(&self) -> &[T] {
            &self.data[self.idx..self.end]
        }

        #[inline]
        pub fn len(&self) -> usize {
            self.end - self.idx
        }

        #[inline]
        pub fn enumerate(self) -> crate::iter::Enumerate<SliceIter<T>> {
            crate::iter::Enumerate {
                iter: self,
                count: 0,
            }
        }

        #[inline]
        pub fn any<F: FnMut(&T) -> bool>(&mut self, mut f: F) -> bool {
            while self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                if f(unsafe { &*self.data.as_ptr().add(i) }) {
                    return true;
                }
            }
            false
        }

        #[inline]
        pub fn all<F: FnMut(&T) -> bool>(&mut self, mut f: F) -> bool {
            while self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                if !f(unsafe { &*self.data.as_ptr().add(i) }) {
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

    #[inline]
    pub fn first<T>(s: &[T]) -> Option<&T> {
        if s.len() > 0 {
            unsafe { Option::Some(&*s.as_ptr()) }
        } else {
            Option::None
        }
    }

    #[inline]
    pub fn last<T>(s: &[T]) -> Option<&T> {
        let n = s.len();
        if n > 0 {
            unsafe { Option::Some(&*s.as_ptr().add(n - 1)) }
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

    #[inline]
    pub fn get<T>(s: &[T], idx: usize) -> Option<&T> {
        if idx < s.len() {
            unsafe { Option::Some(&*s.as_ptr().add(idx)) }
        } else {
            Option::None
        }
    }

    pub fn get_bounds<T>(
        s: &[T],
        bounds: (crate::ops::Bound<usize>, crate::ops::Bound<usize>),
    ) -> Option<&[T]> {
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
        if start <= end && end <= len {
            Option::Some(&s[start..end])
        } else {
            Option::None
        }
    }

    pub fn get_bounds_mut<T>(
        s: &mut [T],
        bounds: (crate::ops::Bound<usize>, crate::ops::Bound<usize>),
    ) -> Option<&mut [T]> {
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
        if start <= end && end <= len {
            Option::Some(&mut s[start..end])
        } else {
            Option::None
        }
    }

    pub struct SliceIterMut<T> {
        pub data: &mut [T],
        pub idx: usize,
        pub end: usize,
    }

    impl<T> crate::default::Default for SliceIterMut<T> {
        #[inline]
        fn default() -> SliceIterMut<T> {
            SliceIterMut {
                data: &mut [],
                idx: 0,
                end: 0,
            }
        }
    }

    impl<T> SliceIterMut<T> {
        #[inline]
        pub fn next(&mut self) -> Option<&mut T> {
            if self.idx < self.end {
                let i = self.idx;
                self.idx += 1;
                unsafe { Option::Some(&mut *self.data.as_mut_ptr().add(i)) }
            } else {
                Option::None
            }
        }

        #[inline]
        pub fn next_back(&mut self) -> Option<&mut T> {
            if self.idx < self.end {
                self.end -= 1;
                unsafe { Option::Some(&mut *self.data.as_mut_ptr().add(self.end)) }
            } else {
                Option::None
            }
        }

        #[inline]
        pub fn as_slice(&self) -> &[T] {
            unsafe { from_raw_parts(self.data.as_ptr().add(self.idx), self.end - self.idx) }
        }

        #[inline]
        pub fn into_slice(self) -> &mut [T] {
            unsafe {
                from_raw_parts_mut(self.data.as_mut_ptr().add(self.idx), self.end - self.idx)
            }
        }

        #[inline]
        pub fn len(&self) -> usize {
            self.end - self.idx
        }
    }

    impl<T> crate::iter::ExactSizeIterator for SliceIter<T> {
        #[inline]
        fn len(&self) -> usize {
            SliceIter::len(self)
        }
    }

    impl<T> crate::iter::ExactSizeIterator for SliceIterMut<T> {
        #[inline]
        fn len(&self) -> usize {
            SliceIterMut::len(self)
        }
    }

    impl<T> crate::iter::Iterator for SliceIter<T> {
        type Item = &T;
        #[inline]
        fn next(&mut self) -> Option<&T> {
            SliceIter::next(self)
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let l = self.end - self.idx;
            (l, Option::Some(l))
        }
    }

    impl<T> crate::iter::DoubleEndedIterator for SliceIter<T> {
        #[inline]
        fn next_back(&mut self) -> Option<&T> {
            SliceIter::next_back(self)
        }
    }

    impl<T> crate::iter::Iterator for SliceIterMut<T> {
        type Item = &mut T;
        #[inline]
        fn next(&mut self) -> Option<&mut T> {
            SliceIterMut::next(self)
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let l = self.end - self.idx;
            (l, Option::Some(l))
        }
    }

    impl<T> crate::iter::DoubleEndedIterator for SliceIterMut<T> {
        #[inline]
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

    impl<T> crate::clone::Clone for Chunks<T> {
        fn clone(&self) -> Chunks<T> {
            Chunks {
                data: self.data,
                size: self.size,
                pos: self.pos,
            }
        }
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

    impl<T> crate::iter::DoubleEndedIterator for Chunks<T> {
        fn next_back(&mut self) -> Option<&[T]> {
            if self.size == 0 || self.pos >= self.data.len() {
                return Option::None;
            }
            let rem = self.data.len() - self.pos;
            let r = rem % self.size;
            let chunk_len = if r == 0 { self.size } else { r };
            let split = self.data.len() - chunk_len;
            let chunk = &self.data[split..];
            self.data = &self.data[..split];
            Option::Some(chunk)
        }
    }

    impl<T> crate::iter::ExactSizeIterator for Chunks<T> {
        fn len(&self) -> usize {
            if self.size == 0 || self.pos >= self.data.len() {
                0
            } else {
                let rem = self.data.len() - self.pos;
                rem / self.size + if rem % self.size != 0 { 1 } else { 0 }
            }
        }
    }

    #[inline]
    pub fn iter<T>(s: &[T]) -> SliceIter<T> {
        let end = s.len();
        SliceIter { data: s, idx: 0, end }
    }

    #[inline]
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

    impl<T> crate::iter::DoubleEndedIterator for ChunksExact<T> {
        fn next_back(&mut self) -> Option<&[T]> {
            if self.size == 0 || self.pos + self.size > self.end {
                return Option::None;
            }
            let new_end = self.end - self.size;
            let chunk = &self.data[new_end..self.end];
            self.end = new_end;
            Option::Some(chunk)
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

    impl<T> crate::iter::DoubleEndedIterator for ChunksMut<T> {
        fn next_back(&mut self) -> Option<&mut [T]> {
            if self.size == 0 || self.pos >= self.len {
                return Option::None;
            }
            let rem = self.len - self.pos;
            let r = rem % self.size;
            let chunk_len = if r == 0 { self.size } else { r };
            let split = self.len - chunk_len;
            self.len = split;
            unsafe { Option::Some(from_raw_parts_mut(self.ptr.add(split), chunk_len)) }
        }
    }

    impl<T> crate::iter::ExactSizeIterator for ChunksMut<T> {
        fn len(&self) -> usize {
            if self.size == 0 || self.pos >= self.len {
                0
            } else {
                let rem = self.len - self.pos;
                rem / self.size + if rem % self.size != 0 { 1 } else { 0 }
            }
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
            let rem = if self.size == 0 { 0 } else { self.total % self.size };
            unsafe { from_raw_parts_mut(self.ptr.add(self.total - rem), rem) }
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

    impl<T> crate::iter::DoubleEndedIterator for ChunksExactMut<T> {
        fn next_back(&mut self) -> Option<&mut [T]> {
            if self.size == 0 || self.pos + self.size > self.end {
                return Option::None;
            }
            self.end -= self.size;
            unsafe { Option::Some(from_raw_parts_mut(self.ptr.add(self.end), self.size)) }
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

    #[inline]
    pub unsafe fn get_unchecked<T>(s: &[T], index: usize) -> &T {
        unsafe { &*s.as_ptr().add(index) }
    }

    #[inline]
    pub fn get_mut<T>(s: &mut [T], index: usize) -> Option<&mut T> {
        if index < s.len() {
            unsafe { Option::Some(&mut *s.as_mut_ptr().add(index)) }
        } else {
            Option::None
        }
    }

    #[inline]
    pub unsafe fn get_unchecked_mut<T>(s: &mut [T], index: usize) -> &mut T {
        unsafe { &mut *s.as_mut_ptr().add(index) }
    }

    #[inline]
    pub fn first_mut<T>(s: &mut [T]) -> Option<&mut T> {
        if s.len() > 0 {
            unsafe { Option::Some(&mut *s.as_mut_ptr()) }
        } else {
            Option::None
        }
    }

    #[inline]
    pub fn last_mut<T>(s: &mut [T]) -> Option<&mut T> {
        let n = s.len();
        if n > 0 {
            unsafe { Option::Some(&mut *s.as_mut_ptr().add(n - 1)) }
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

    pub fn split_at_mut_checked<T>(s: &mut [T], mid: usize) -> Option<(&mut [T], &mut [T])> {
        if mid > s.len() {
            Option::None
        } else {
            Option::Some(split_at_mut(s, mid))
        }
    }

    pub unsafe fn split_at_mut_unchecked<T>(s: &mut [T], mid: usize) -> (&mut [T], &mut [T]) {
        let ptr = s.as_mut_ptr();
        let len = s.len();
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

    pub fn join_os_str<T: crate::convert::AsRef<crate::ffi::OsStr>>(
        s: &[T],
        sep: &crate::ffi::OsStr,
    ) -> crate::ffi::OsString {
        let mut out = crate::ffi::OsString::new();
        let mut i: usize = 0;
        while i < s.len() {
            if i > 0 {
                out.push(sep);
            }
            out.push(<T as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&s[i]));
            i += 1;
        }
        out
    }

    pub fn sort_unstable_by<T, F: FnMut(&T, &T) -> crate::cmp::Ordering>(s: &mut [T], compare: F) {
        sort_by(s, compare);
    }

    pub fn select_nth_unstable_by<T, F: FnMut(&T, &T) -> crate::cmp::Ordering>(
        s: &mut [T],
        index: usize,
        compare: F,
    ) -> (&mut [T], &mut T, &mut [T]) {
        if index >= s.len() {
            panic!("index out of bounds");
        }
        sort_by(s, compare);
        let (left, rest) = split_at_mut(s, index);
        let (mid, right) = split_at_mut(rest, 1);
        (left, &mut mid[0], right)
    }

    pub fn select_nth_unstable<T: crate::cmp::Ord>(
        s: &mut [T],
        index: usize,
    ) -> (&mut [T], &mut T, &mut [T]) {
        select_nth_unstable_by(s, index, |a, b| a.cmp(b))
    }

    pub fn select_nth_unstable_by_key<T, K: crate::cmp::Ord, F: FnMut(&T) -> K>(
        s: &mut [T],
        index: usize,
        mut f: F,
    ) -> (&mut [T], &mut T, &mut [T]) {
        select_nth_unstable_by(s, index, |a, b| f(a).cmp(&f(b)))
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

    pub fn strip_prefix<T: crate::cmp::PartialEq>(s: &[T], prefix: &[T]) -> Option<&[T]> {
        if starts_with(s, prefix) {
            Option::Some(&s[prefix.len()..])
        } else {
            Option::None
        }
    }

    pub fn strip_suffix<T: crate::cmp::PartialEq>(s: &[T], suffix: &[T]) -> Option<&[T]> {
        if ends_with(s, suffix) {
            Option::Some(&s[..s.len() - suffix.len()])
        } else {
            Option::None
        }
    }

    pub fn eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut i: usize = 0;
        while i < a.len() {
            let mut ca = a[i];
            let mut cb = b[i];
            if ca >= b'A' && ca <= b'Z' { ca += 32; }
            if cb >= b'A' && cb <= b'Z' { cb += 32; }
            if ca != cb {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn make_ascii_lowercase(s: &mut [u8]) {
        let mut i: usize = 0;
        while i < s.len() {
            if s[i] >= b'A' && s[i] <= b'Z' {
                s[i] += 32;
            }
            i += 1;
        }
    }

    pub fn make_ascii_uppercase(s: &mut [u8]) {
        let mut i: usize = 0;
        while i < s.len() {
            if s[i] >= b'a' && s[i] <= b'z' {
                s[i] -= 32;
            }
            i += 1;
        }
    }

    pub fn as_chunks<const N: usize, T>(s: &[T]) -> (&[[T; N]], &[T]) {
        assert!(N != 0, "chunk size must be non-zero");
        let len = s.len() / N;
        let rem_off = len * N;
        let head = unsafe { from_raw_parts(s.as_ptr() as *const [T; N], len) };
        let tail = &s[rem_off..];
        (head, tail)
    }

    pub fn as_chunks_mut<const N: usize, T>(s: &mut [T]) -> (&mut [[T; N]], &mut [T]) {
        assert!(N != 0, "chunk size must be non-zero");
        let len = s.len() / N;
        let rem_off = len * N;
        let ptr = s.as_mut_ptr();
        let tail_len = s.len() - rem_off;
        let head = unsafe { from_raw_parts_mut(ptr as *mut [T; N], len) };
        let tail = unsafe { from_raw_parts_mut(ptr.add(rem_off), tail_len) };
        (head, tail)
    }

    pub fn as_rchunks<const N: usize, T>(s: &[T]) -> (&[T], &[[T; N]]) {
        assert!(N != 0, "chunk size must be non-zero");
        let len = s.len() / N;
        let rem = s.len() % N;
        let head = &s[..rem];
        let tail = unsafe { from_raw_parts(s.as_ptr().add(rem) as *const [T; N], len) };
        (head, tail)
    }

    pub fn as_rchunks_mut<const N: usize, T>(s: &mut [T]) -> (&mut [T], &mut [[T; N]]) {
        assert!(N != 0, "chunk size must be non-zero");
        let len = s.len() / N;
        let rem = s.len() % N;
        let ptr = s.as_mut_ptr();
        let head = unsafe { from_raw_parts_mut(ptr, rem) };
        let tail = unsafe { from_raw_parts_mut(ptr.add(rem) as *mut [T; N], len) };
        (head, tail)
    }

    #[inline]
    pub const fn as_flattened<T, const N: usize>(s: &[[T; N]]) -> &[T] {
        unsafe { from_raw_parts(s.as_ptr() as *const T, s.len() * N) }
    }

    #[inline]
    pub const fn as_flattened_mut<T, const N: usize>(s: &mut [[T; N]]) -> &mut [T] {
        unsafe { from_raw_parts_mut(s.as_mut_ptr() as *mut T, s.len() * N) }
    }

    #[inline]
    pub const fn as_array<const N: usize, T>(s: &[T]) -> Option<&[T; N]> {
        if s.len() == N {
            Option::Some(unsafe { &*(s.as_ptr() as *const [T; N]) })
        } else {
            Option::None
        }
    }

    #[inline]
    pub const fn as_array_mut<const N: usize, T>(s: &mut [T]) -> Option<&mut [T; N]> {
        if s.len() == N {
            Option::Some(unsafe { &mut *(s.as_mut_ptr() as *mut [T; N]) })
        } else {
            Option::None
        }
    }

    #[inline]
    pub const fn as_mut_array<const N: usize, T>(s: &mut [T]) -> Option<&mut [T; N]> {
        if s.len() == N {
            Option::Some(unsafe { &mut *(s.as_mut_ptr() as *mut [T; N]) })
        } else {
            Option::None
        }
    }

    pub fn trim_ascii_start(s: &[u8]) -> &[u8] {
        let mut i: usize = 0;
        while i < s.len() {
            let b = s[i];
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' || b == 0x0C {
                i += 1;
            } else {
                break;
            }
        }
        &s[i..]
    }

    pub fn trim_ascii_end(s: &[u8]) -> &[u8] {
        let mut end = s.len();
        while end > 0 {
            let b = s[end - 1];
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' || b == 0x0C {
                end -= 1;
            } else {
                break;
            }
        }
        &s[..end]
    }

    pub fn trim_ascii(s: &[u8]) -> &[u8] {
        trim_ascii_end(trim_ascii_start(s))
    }

    pub fn split_off_first<'a, T>(slice: &mut &'a [T]) -> Option<&'a T> {
        let (first, rest) = split_first(*slice)?;
        *slice = rest;
        Option::Some(first)
    }

    pub fn split_off_first_mut<'a, T>(slice: &mut &'a mut [T]) -> Option<&'a mut T> {
        let len = slice.len();
        if len == 0 {
            return Option::None;
        }
        let ptr = slice.as_mut_ptr();
        unsafe {
            *slice = from_raw_parts_mut(ptr.add(1), len - 1);
            Option::Some(&mut *ptr)
        }
    }

    pub fn split_off_last<'a, T>(slice: &mut &'a [T]) -> Option<&'a T> {
        let (last, rest) = split_last(*slice)?;
        *slice = rest;
        Option::Some(last)
    }

    pub fn split_off_last_mut<'a, T>(slice: &mut &'a mut [T]) -> Option<&'a mut T> {
        let len = slice.len();
        if len == 0 {
            return Option::None;
        }
        let ptr = slice.as_mut_ptr();
        unsafe {
            *slice = from_raw_parts_mut(ptr, len - 1);
            Option::Some(&mut *ptr.add(len - 1))
        }
    }

    pub fn clone_from_slice<T: crate::clone::Clone>(dst: &mut [T], src: &[T]) {
        assert!(dst.len() == src.len(), "source slice length does not match destination slice length");
        let mut i: usize = 0;
        while i < src.len() {
            dst[i] = crate::clone::Clone::clone(&src[i]);
            i += 1;
        }
    }

    pub fn repeat<T: crate::marker::Copy>(s: &[T], n: usize) -> crate::vec::Vec<T> {
        let mut out = crate::vec::Vec::with_capacity(s.len() * n);
        let mut k: usize = 0;
        while k < n {
            let mut i: usize = 0;
            while i < s.len() {
                out.push(s[i]);
                i += 1;
            }
            k += 1;
        }
        out
    }

    #[inline]
    pub fn to_vec<T: crate::clone::Clone>(s: &[T]) -> crate::vec::Vec<T> {
        let n = s.len();
        let mut out = crate::vec::Vec::with_capacity(n);
        let elem_sz = crate::mem::size_of::<T>();
        if crate::mem::__is_bitwise_clone::<T>() {
            if n > 0 && elem_sz > 0 {
                unsafe {
                    crate::alloc::memcpy(out.__ptr as *mut u8, s.as_ptr() as *const u8, n * elem_sz);
                }
            }
            out.__len = n;
            return out;
        }
        let src_base = s.as_ptr() as usize;
        let dst_base = out.__ptr as usize;
        let mut i: usize = 0;
        while i < n {
            unsafe {
                let p = (src_base + i * elem_sz) as *const T;
                let d = (dst_base + i * elem_sz) as *mut T;
                crate::ptr::write(d, crate::clone::Clone::clone(&*p));
            }
            i += 1;
            out.__len = i;
        }
        out
    }

    pub trait SliceConcatExt {
        type Output;
        fn __concat_slice(slice: &[Self]) -> Self::Output;
    }

    impl<T: crate::clone::Clone> SliceConcatExt for &[T] {
        type Output = crate::vec::Vec<T>;
        fn __concat_slice(slice: &[&[T]]) -> crate::vec::Vec<T> {
            let mut total: usize = 0;
            let mut i: usize = 0;
            while i < slice.len() { total += slice[i].len(); i += 1; }
            let mut out = crate::vec::Vec::with_capacity(total);
            i = 0;
            while i < slice.len() {
                let mut j: usize = 0;
                while j < slice[i].len() {
                    out.push(crate::clone::Clone::clone(&slice[i][j]));
                    j += 1;
                }
                i += 1;
            }
            out
        }
    }

    impl<T: crate::clone::Clone> SliceConcatExt for crate::vec::Vec<T> {
        type Output = crate::vec::Vec<T>;
        fn __concat_slice(slice: &[crate::vec::Vec<T>]) -> crate::vec::Vec<T> {
            let mut total: usize = 0;
            let mut i: usize = 0;
            while i < slice.len() { total += slice[i].len(); i += 1; }
            let mut out = crate::vec::Vec::with_capacity(total);
            i = 0;
            while i < slice.len() {
                let s = slice[i].as_slice();
                let mut j: usize = 0;
                while j < s.len() {
                    out.push(crate::clone::Clone::clone(&s[j]));
                    j += 1;
                }
                i += 1;
            }
            out
        }
    }

    impl<T: crate::clone::Clone, const N: usize> SliceConcatExt for [T; N] {
        type Output = crate::vec::Vec<T>;
        fn __concat_slice(slice: &[[T; N]]) -> crate::vec::Vec<T> {
            let mut out = crate::vec::Vec::with_capacity(slice.len() * N);
            let mut i: usize = 0;
            while i < slice.len() {
                let mut j: usize = 0;
                while j < N {
                    out.push(crate::clone::Clone::clone(&slice[i][j]));
                    j += 1;
                }
                i += 1;
            }
            out
        }
    }

    impl SliceConcatExt for &str {
        type Output = crate::string::String;
        fn __concat_slice(slice: &[&str]) -> crate::string::String {
            let mut out = crate::string::String::new();
            let mut i: usize = 0;
            while i < slice.len() {
                out.push_str(slice[i]);
                i += 1;
            }
            out
        }
    }

    impl SliceConcatExt for crate::string::String {
        type Output = crate::string::String;
        fn __concat_slice(slice: &[crate::string::String]) -> crate::string::String {
            let mut out = crate::string::String::new();
            let mut i: usize = 0;
            while i < slice.len() {
                out.push_str(slice[i].as_str());
                i += 1;
            }
            out
        }
    }

    impl<S: crate::borrow::Borrow<str>> SliceConcatExt for S {
        type Output = crate::string::String;
        fn __concat_slice(slice: &[S]) -> crate::string::String {
            let mut out = crate::string::String::new();
            let mut i: usize = 0;
            while i < slice.len() {
                let s: &str = crate::borrow::Borrow::<str>::borrow(&slice[i]);
                out.push_str(s);
                i += 1;
            }
            out
        }
    }

    pub fn concat<Item: SliceConcatExt>(s: &[Item]) -> Item::Output {
        <Item as SliceConcatExt>::__concat_slice(s)
    }

    pub struct ChunkBy<T, P> {
        slice: &[T],
        pred: P,
    }
    impl<T, P: FnMut(&T, &T) -> bool> crate::iter::Iterator for ChunkBy<T, P> {
        type Item = &[T];
        fn next(&mut self) -> Option<&[T]> {
            if self.slice.is_empty() {
                return Option::None;
            }
            let mut len: usize = 1;
            while len < self.slice.len() {
                if !(self.pred)(&self.slice[len - 1], &self.slice[len]) {
                    break;
                }
                len += 1;
            }
            let head = &self.slice[..len];
            self.slice = &self.slice[len..];
            Option::Some(head)
        }
    }
    pub fn chunk_by<T, P: FnMut(&T, &T) -> bool>(s: &[T], pred: P) -> ChunkBy<T, P> {
        ChunkBy { slice: s, pred }
    }

    pub struct SliceSplitInclusive<T, P> {
        slice: &[T],
        pred: P,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceSplitInclusive<T, P> {
        type Item = &[T];
        fn next(&mut self) -> Option<&[T]> {
            if self.slice.is_empty() {
                return Option::None;
            }
            let mut i: usize = 0;
            while i < self.slice.len() {
                if (self.pred)(&self.slice[i]) {
                    let ret = &self.slice[..i + 1];
                    self.slice = &self.slice[i + 1..];
                    return Option::Some(ret);
                }
                i += 1;
            }
            let ret = self.slice;
            self.slice = &self.slice[self.slice.len()..];
            Option::Some(ret)
        }
    }
    pub fn split_inclusive<T, P: FnMut(&T) -> bool>(s: &[T], pred: P) -> SliceSplitInclusive<T, P> {
        SliceSplitInclusive { slice: s, pred }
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

    pub fn write_copy_of_slice<T: crate::marker::Copy>(
        dst: &mut [crate::mem::MaybeUninit<T>],
        src: &[T],
    ) -> &mut [T] {
        assert_eq!(dst.len(), src.len());
        let elem_sz = crate::mem::size_of::<T>();
        let len = dst.len();
        if len > 0 && elem_sz > 0 {
            unsafe {
                crate::alloc::memcpy(
                    dst.as_mut_ptr() as *mut u8,
                    src.as_ptr() as *const u8,
                    len * elem_sz,
                );
            }
        }
        unsafe { from_raw_parts_mut(dst.as_mut_ptr() as *mut T, len) }
    }

    pub fn write_clone_of_slice<T: crate::clone::Clone>(
        dst: &mut [crate::mem::MaybeUninit<T>],
        src: &[T],
    ) -> &mut [T] {
        assert_eq!(dst.len(), src.len());
        let len = dst.len();
        let mut i: usize = 0;
        while i < len {
            dst[i] = crate::mem::MaybeUninit::new(crate::clone::Clone::clone(&src[i]));
            i += 1;
        }
        unsafe { from_raw_parts_mut(dst.as_mut_ptr() as *mut T, len) }
    }

    pub unsafe fn assume_init_drop<T>(s: &mut [crate::mem::MaybeUninit<T>]) {
        let len = s.len();
        let mut i: usize = 0;
        while i < len {
            unsafe {
                crate::ptr::drop_in_place(s[i].as_mut_ptr());
            }
            i += 1;
        }
    }

    pub fn split_off<T, R: crate::ops::RangeBounds<usize>>(
        this: &mut &[T],
        range: R,
    ) -> Option<&[T]> {
        let len = this.len();
        match (
            <R as crate::ops::RangeBounds<usize>>::start_bound(&range),
            <R as crate::ops::RangeBounds<usize>>::end_bound(&range),
        ) {
            (crate::ops::Bound::Unbounded, crate::ops::Bound::Excluded(e)) => {
                let mid = *e;
                if mid > len {
                    Option::None
                } else {
                    let (head, tail) = split_at(*this, mid);
                    *this = tail;
                    Option::Some(head)
                }
            }
            (crate::ops::Bound::Unbounded, crate::ops::Bound::Included(e)) => {
                let mid = *e + 1;
                if *e >= len {
                    Option::None
                } else {
                    let (head, tail) = split_at(*this, mid);
                    *this = tail;
                    Option::Some(head)
                }
            }
            (crate::ops::Bound::Included(s), crate::ops::Bound::Unbounded) => {
                let mid = *s;
                if mid > len {
                    Option::None
                } else {
                    let (head, tail) = split_at(*this, mid);
                    *this = head;
                    Option::Some(tail)
                }
            }
            (crate::ops::Bound::Excluded(s), crate::ops::Bound::Unbounded) => {
                let mid = *s + 1;
                if *s >= len {
                    Option::None
                } else {
                    let (head, tail) = split_at(*this, mid);
                    *this = head;
                    Option::Some(tail)
                }
            }
            (crate::ops::Bound::Unbounded, crate::ops::Bound::Unbounded) => {
                let all = *this;
                let (_, empty) = split_at(all, len);
                *this = empty;
                Option::Some(all)
            }
            _ => Option::None,
        }
    }

    pub fn split_off_mut<T, R: crate::ops::RangeBounds<usize>>(
        this: &mut &mut [T],
        range: R,
    ) -> Option<&mut [T]> {
        let len = this.len();
        let ptr = this.as_mut_ptr();
        match (
            <R as crate::ops::RangeBounds<usize>>::start_bound(&range),
            <R as crate::ops::RangeBounds<usize>>::end_bound(&range),
        ) {
            (crate::ops::Bound::Unbounded, crate::ops::Bound::Excluded(e)) => {
                let mid = *e;
                if mid > len {
                    Option::None
                } else {
                    unsafe {
                        let head = from_raw_parts_mut(ptr, mid);
                        let tail = from_raw_parts_mut(ptr.add(mid), len - mid);
                        *this = tail;
                        Option::Some(head)
                    }
                }
            }
            (crate::ops::Bound::Unbounded, crate::ops::Bound::Included(e)) => {
                let mid = *e + 1;
                if *e >= len {
                    Option::None
                } else {
                    unsafe {
                        let head = from_raw_parts_mut(ptr, mid);
                        let tail = from_raw_parts_mut(ptr.add(mid), len - mid);
                        *this = tail;
                        Option::Some(head)
                    }
                }
            }
            (crate::ops::Bound::Included(s), crate::ops::Bound::Unbounded) => {
                let mid = *s;
                if mid > len {
                    Option::None
                } else {
                    unsafe {
                        let head = from_raw_parts_mut(ptr, mid);
                        let tail = from_raw_parts_mut(ptr.add(mid), len - mid);
                        *this = head;
                        Option::Some(tail)
                    }
                }
            }
            (crate::ops::Bound::Excluded(s), crate::ops::Bound::Unbounded) => {
                let mid = *s + 1;
                if *s >= len {
                    Option::None
                } else {
                    unsafe {
                        let head = from_raw_parts_mut(ptr, mid);
                        let tail = from_raw_parts_mut(ptr.add(mid), len - mid);
                        *this = head;
                        Option::Some(tail)
                    }
                }
            }
            (crate::ops::Bound::Unbounded, crate::ops::Bound::Unbounded) => {
                unsafe {
                    let all = from_raw_parts_mut(ptr, len);
                    let empty = from_raw_parts_mut(ptr.add(len), 0);
                    *this = empty;
                    Option::Some(all)
                }
            }
            _ => Option::None,
        }
    }

    pub fn copy_within<T: crate::marker::Copy, R: crate::ops::RangeBounds<usize>>(
        s: &mut [T],
        src: R,
        dest: usize,
    ) {
        let len = s.len();
        let start: usize = match <R as crate::ops::RangeBounds<usize>>::start_bound(&src) {
            crate::ops::Bound::Included(v) => *v,
            crate::ops::Bound::Excluded(v) => *v + 1usize,
            crate::ops::Bound::Unbounded => 0usize,
        };
        let end: usize = match <R as crate::ops::RangeBounds<usize>>::end_bound(&src) {
            crate::ops::Bound::Included(v) => *v + 1usize,
            crate::ops::Bound::Excluded(v) => *v,
            crate::ops::Bound::Unbounded => len,
        };
        assert!(start <= end && end <= len);
        let count = end - start;
        assert!(dest <= len && count <= len - dest);
        let elem_sz = crate::mem::size_of::<T>();
        if count > 0 && elem_sz > 0 {
            let base = s.as_mut_ptr() as usize;
            unsafe {
                crate::alloc::memmove(
                    (base + dest * elem_sz) as *mut u8,
                    (base + start * elem_sz) as *const u8,
                    count * elem_sz,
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

    pub fn fill_with<T, F: crate::ops::FnMut() -> T>(s: &mut [T], mut f: F) {
        let mut i: usize = 0;
        while i < s.len() {
            s[i] = f();
            i += 1;
        }
    }

    pub fn split_at<T>(s: &[T], mid: usize) -> (&[T], &[T]) {
        (&s[..mid], &s[mid..])
    }

    pub fn split_at_checked<T>(s: &[T], mid: usize) -> Option<(&[T], &[T])> {
        if mid > s.len() {
            Option::None
        } else {
            Option::Some((&s[..mid], &s[mid..]))
        }
    }

    pub unsafe fn split_at_unchecked<T>(s: &[T], mid: usize) -> (&[T], &[T]) {
        (&s[..mid], &s[mid..])
    }

    pub fn is_ascii(s: &[u8]) -> bool {
        let mut i: usize = 0;
        while i < s.len() {
            if s[i] >= 0x80 {
                return false;
            }
            i += 1;
        }
        true
    }

    #[inline]
    unsafe fn copy_one_elem<T>(src: *const T, dst: *mut T) {
        if crate::mem::size_of::<T>() > 0 {
            unsafe {
                crate::ptr::write(dst, *src);
            }
        }
    }

    pub fn sort<T: crate::cmp::Ord>(s: &mut [T]) {
        sort_by(s, |a, b| crate::cmp::Ord::cmp(a, b));
    }

    pub fn sort_by<T, F: FnMut(&T, &T) -> crate::cmp::Ordering>(s: &mut [T], mut cmp: F) {
        let n = s.len();
        let elem_sz = crate::mem::size_of::<T>();
        if n <= 1 || elem_sz == 0 {
            return;
        }
        let run: usize = 24;
        let base_ptr = s.as_mut_ptr();
        let mut start: usize = 0;
        while start < n {
            let end = if start + run < n { start + run } else { n };
            let mut i = start + 1;
            while i < end {
                let mut j = i;
                while j > start {
                    let pa = ((base_ptr as usize) + (j - 1) * elem_sz) as *mut T;
                    let pb = ((base_ptr as usize) + j * elem_sz) as *mut T;
                    if unsafe { cmp(&*pb, &*pa) } == crate::cmp::Ordering::Less {
                        unsafe { crate::ptr::swap(pa, pb); }
                        j -= 1;
                    } else {
                        break;
                    }
                }
                i += 1;
            }
            start = end;
        }
        if n <= run {
            return;
        }
        let align = crate::mem::align_of::<T>();
        let buf = if align > 16 {
            unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    n * elem_sz,
                    align,
                ))
            } as *mut T
        } else {
            unsafe { crate::alloc::malloc(n * elem_sz) } as *mut T
        };
        let mut src = base_ptr;
        let mut dst = buf;
        let mut in_buf = false;
        let mut width = run;
        while width < n {
            let mut lo: usize = 0;
            while lo < n {
                let mid = if lo + width < n { lo + width } else { n };
                let hi = if lo + width * 2 < n { lo + width * 2 } else { n };
                if mid >= hi {
                    let s_lo = ((src as usize) + lo * elem_sz) as *const T;
                    let d_lo = ((dst as usize) + lo * elem_sz) as *mut T;
                    unsafe { crate::ptr::copy_nonoverlapping(s_lo, d_lo, hi - lo); }
                } else {
                    let p_left_last = ((src as usize) + (mid - 1) * elem_sz) as *const T;
                    let p_right_first = ((src as usize) + mid * elem_sz) as *const T;
                    if unsafe { cmp(&*p_left_last, &*p_right_first) } != crate::cmp::Ordering::Greater {
                        let s_lo = ((src as usize) + lo * elem_sz) as *const T;
                        let d_lo = ((dst as usize) + lo * elem_sz) as *mut T;
                        unsafe { crate::ptr::copy_nonoverlapping(s_lo, d_lo, hi - lo); }
                    } else {
                        let mut l = lo;
                        let mut r = mid;
                        let mut k = lo;
                        while l < mid && r < hi {
                            let pl = ((src as usize) + l * elem_sz) as *const T;
                            let pr = ((src as usize) + r * elem_sz) as *const T;
                            let dk = ((dst as usize) + k * elem_sz) as *mut T;
                            if unsafe { cmp(&*pl, &*pr) } != crate::cmp::Ordering::Greater {
                                unsafe { copy_one_elem(pl, dk); }
                                l += 1;
                            } else {
                                unsafe { copy_one_elem(pr, dk); }
                                r += 1;
                            }
                            k += 1;
                        }
                        if l < mid {
                            let pl = ((src as usize) + l * elem_sz) as *const T;
                            let dk = ((dst as usize) + k * elem_sz) as *mut T;
                            unsafe { crate::ptr::copy_nonoverlapping(pl, dk, mid - l); }
                        } else if r < hi {
                            let pr = ((src as usize) + r * elem_sz) as *const T;
                            let dk = ((dst as usize) + k * elem_sz) as *mut T;
                            unsafe { crate::ptr::copy_nonoverlapping(pr, dk, hi - r); }
                        }
                    }
                }
                lo = hi;
            }
            let tmp = src;
            src = dst;
            dst = tmp;
            in_buf = !in_buf;
            width *= 2;
        }
        if in_buf {
            unsafe { crate::ptr::copy_nonoverlapping(buf as *const T, base_ptr, n); }
        }
        unsafe { crate::alloc::__dealloc_aligned(buf as *mut u8, align); }
    }

    pub fn sort_by_key<T, K: crate::cmp::Ord, F: FnMut(&T) -> K>(s: &mut [T], mut f: F) {
        sort_by(s, |a, b| f(a).cmp(&f(b)));
    }

    pub fn sort_unstable_by_key<T, K: crate::cmp::Ord, F: FnMut(&T) -> K>(s: &mut [T], f: F) {
        sort_by_key(s, f);
    }

    pub fn sort_by_cached_key<T, K: crate::cmp::Ord, F: FnMut(&T) -> K>(s: &mut [T], mut f: F) {
        let n = s.len();
        let elem_sz = crate::mem::size_of::<T>();
        if n <= 1 || elem_sz == 0 {
            return;
        }
        let mut pairs: crate::vec::Vec<(K, usize)> = crate::vec::Vec::with_capacity(n);
        let mut i: usize = 0;
        while i < n {
            pairs.push((f(&s[i]), i));
            i += 1;
        }
        sort_by(pairs.as_mut_slice(), |a, b| a.0.cmp(&b.0));
        let base_ptr = s.as_mut_ptr();
        let align = crate::mem::align_of::<T>();
        let buf = if align > 16 {
            unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    n * elem_sz,
                    align,
                ))
            } as *mut T
        } else {
            unsafe { crate::alloc::malloc(n * elem_sz) } as *mut T
        };
        i = 0;
        while i < n {
            let src_i = pairs[i].1;
            let ps = ((base_ptr as usize) + src_i * elem_sz) as *const T;
            let pd = ((buf as usize) + i * elem_sz) as *mut T;
            unsafe { copy_one_elem(ps, pd); }
            i += 1;
        }
        unsafe {
            crate::ptr::copy_nonoverlapping(buf as *const T, base_ptr, n);
            crate::alloc::__dealloc_aligned(buf as *mut u8, align);
        }
    }

    pub fn is_sorted<T: crate::cmp::PartialOrd>(s: &[T]) -> bool {
        let n = s.len();
        let mut i: usize = 1;
        while i < n {
            if !(s[i - 1] <= s[i]) {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn is_sorted_by<T, F: FnMut(&T, &T) -> bool>(s: &[T], mut compare: F) -> bool {
        let n = s.len();
        let mut i: usize = 1;
        while i < n {
            if !compare(&s[i - 1], &s[i]) {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn is_sorted_by_key<T, K: crate::cmp::PartialOrd, F: FnMut(&T) -> K>(
        s: &[T],
        mut f: F,
    ) -> bool {
        let n = s.len();
        if n <= 1 {
            return true;
        }
        let mut prev = f(&s[0]);
        let mut i: usize = 1;
        while i < n {
            let cur = f(&s[i]);
            if !(prev <= cur) {
                return false;
            }
            prev = cur;
            i += 1;
        }
        true
    }

    pub fn partition_point<T, P: FnMut(&T) -> bool>(s: &[T], mut pred: P) -> usize {
        let mut lo: usize = 0;
        let mut hi: usize = s.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2usize;
            if pred(&s[mid]) {
                lo = mid + 1usize;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn partition_dedup_by<T, F: FnMut(&mut T, &mut T) -> bool>(
        s: &mut [T],
        mut same_bucket: F,
    ) -> (&mut [T], &mut [T]) {
        let len = s.len();
        if len <= 1 {
            return s.split_at_mut(len);
        }
        let mut next_read: usize = 1;
        let mut next_write: usize = 1;
        while next_read < len {
            let ptr = s.as_mut_ptr();
            let is_same = unsafe { same_bucket(&mut *ptr.add(next_read), &mut *ptr.add(next_write - 1)) };
            if !is_same {
                if next_read != next_write {
                    s.swap(next_read, next_write);
                }
                next_write += 1;
            }
            next_read += 1;
        }
        s.split_at_mut(next_write)
    }

    pub fn partition_dedup<T: crate::cmp::PartialEq>(s: &mut [T]) -> (&mut [T], &mut [T]) {
        partition_dedup_by(s, |a, b| a == b)
    }

    pub fn partition_dedup_by_key<T, K: crate::cmp::PartialEq, F: FnMut(&mut T) -> K>(
        s: &mut [T],
        mut key: F,
    ) -> (&mut [T], &mut [T]) {
        partition_dedup_by(s, |a, b| key(a) == key(b))
    }

    pub struct ArrayWindows<T, const N: usize> {
        data: &[T],
        idx: usize,
        end: usize,
    }
    impl<T, const N: usize> crate::iter::Iterator for ArrayWindows<T, N> {
        type Item = &[T; N];
        fn next(&mut self) -> Option<&[T; N]> {
            if N == 0 || self.idx + N > self.end {
                Option::None
            } else {
                let p = unsafe { self.data.as_ptr().add(self.idx) as *const [T; N] };
                self.idx += 1;
                Option::Some(unsafe { &*p })
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let rem = if N == 0 || self.idx + N > self.end {
                0
            } else {
                self.end - self.idx - N + 1
            };
            (rem, Option::Some(rem))
        }
    }
    impl<T, const N: usize> crate::iter::DoubleEndedIterator for ArrayWindows<T, N> {
        fn next_back(&mut self) -> Option<&[T; N]> {
            if N == 0 || self.idx + N > self.end {
                Option::None
            } else {
                let start = self.end - N;
                self.end -= 1;
                let p = unsafe { self.data.as_ptr().add(start) as *const [T; N] };
                Option::Some(unsafe { &*p })
            }
        }
    }
    impl<T, const N: usize> crate::iter::ExactSizeIterator for ArrayWindows<T, N> {
        fn len(&self) -> usize {
            if N == 0 || self.idx + N > self.end {
                0
            } else {
                self.end - self.idx - N + 1
            }
        }
    }
    pub fn array_windows<T, const N: usize>(s: &[T]) -> ArrayWindows<T, N> {
        ArrayWindows { data: s, idx: 0, end: s.len() }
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

    pub fn first_chunk_mut<T, const N: usize>(s: &mut [T]) -> Option<&mut [T; N]> {
        if s.len() < N {
            Option::None
        } else {
            unsafe { Option::Some(&mut *(s.as_mut_ptr() as *mut [T; N])) }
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

    pub fn last_chunk_mut<T, const N: usize>(s: &mut [T]) -> Option<&mut [T; N]> {
        if s.len() < N {
            Option::None
        } else {
            let off = s.len() - N;
            unsafe { Option::Some(&mut *(s.as_mut_ptr().add(off) as *mut [T; N])) }
        }
    }

    pub fn split_first_chunk<T, const N: usize>(s: &[T]) -> Option<(&[T; N], &[T])> {
        if s.len() < N {
            Option::None
        } else {
            let head = unsafe { &*(s.as_ptr() as *const [T; N]) };
            let tail = &s[N..];
            Option::Some((head, tail))
        }
    }

    pub fn split_first_chunk_mut<T, const N: usize>(s: &mut [T]) -> Option<(&mut [T; N], &mut [T])> {
        if s.len() < N {
            Option::None
        } else {
            let ptr = s.as_mut_ptr();
            let rem = s.len() - N;
            unsafe {
                let head = &mut *(ptr as *mut [T; N]);
                let tail = from_raw_parts_mut(ptr.add(N), rem);
                Option::Some((head, tail))
            }
        }
    }

    pub fn split_last_chunk<T, const N: usize>(s: &[T]) -> Option<(&[T], &[T; N])> {
        if s.len() < N {
            Option::None
        } else {
            let off = s.len() - N;
            let head = &s[..off];
            let tail = unsafe { &*(s.as_ptr().add(off) as *const [T; N]) };
            Option::Some((head, tail))
        }
    }

    pub fn split_last_chunk_mut<T, const N: usize>(s: &mut [T]) -> Option<(&mut [T], &mut [T; N])> {
        if s.len() < N {
            Option::None
        } else {
            let off = s.len() - N;
            let ptr = s.as_mut_ptr();
            unsafe {
                let head = from_raw_parts_mut(ptr, off);
                let tail = &mut *(ptr.add(off) as *mut [T; N]);
                Option::Some((head, tail))
            }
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

    impl<T> crate::ops::Index<usize> for [T] {
        type Output = T;
        #[inline]
        fn index(&self, index: usize) -> &T {
            &self[index]
        }
    }

    impl<T> crate::ops::IndexMut<usize> for [T] {
        #[inline]
        fn index_mut(&mut self, index: usize) -> &mut T {
            &mut self[index]
        }
    }

    impl<T> crate::ops::Index<crate::ops::Range<usize>> for [T] {
        type Output = [T];
        fn index(&self, index: crate::ops::Range<usize>) -> &[T] {
            &self[index.start..index.end]
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::Range<usize>> for [T] {
        fn index_mut(&mut self, index: crate::ops::Range<usize>) -> &mut [T] {
            &mut self[index.start..index.end]
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeFrom<usize>> for [T] {
        type Output = [T];
        fn index(&self, index: crate::ops::RangeFrom<usize>) -> &[T] {
            &self[index.start..]
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeFrom<usize>> for [T] {
        fn index_mut(&mut self, index: crate::ops::RangeFrom<usize>) -> &mut [T] {
            &mut self[index.start..]
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeTo<usize>> for [T] {
        type Output = [T];
        fn index(&self, index: crate::ops::RangeTo<usize>) -> &[T] {
            &self[..index.end]
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeTo<usize>> for [T] {
        fn index_mut(&mut self, index: crate::ops::RangeTo<usize>) -> &mut [T] {
            &mut self[..index.end]
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeFull> for [T] {
        type Output = [T];
        fn index(&self, _index: crate::ops::RangeFull) -> &[T] {
            self
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeFull> for [T] {
        fn index_mut(&mut self, _index: crate::ops::RangeFull) -> &mut [T] {
            self
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeInclusive<usize>> for [T] {
        type Output = [T];
        fn index(&self, index: crate::ops::RangeInclusive<usize>) -> &[T] {
            if index.exhausted {
                &self[0..0]
            } else {
                &self[index.start..=index.end]
            }
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeInclusive<usize>> for [T] {
        fn index_mut(&mut self, index: crate::ops::RangeInclusive<usize>) -> &mut [T] {
            if index.exhausted {
                &mut self[0..0]
            } else {
                &mut self[index.start..=index.end]
            }
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeToInclusive<usize>> for [T] {
        type Output = [T];
        fn index(&self, index: crate::ops::RangeToInclusive<usize>) -> &[T] {
            &self[..=index.end]
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeToInclusive<usize>> for [T] {
        fn index_mut(&mut self, index: crate::ops::RangeToInclusive<usize>) -> &mut [T] {
            &mut self[..=index.end]
        }
    }

    impl crate::ops::Index<crate::ops::Range<usize>> for str {
        type Output = str;
        fn index(&self, index: crate::ops::Range<usize>) -> &str {
            &self[index.start..index.end]
        }
    }

    impl crate::ops::Index<crate::ops::RangeFrom<usize>> for str {
        type Output = str;
        fn index(&self, index: crate::ops::RangeFrom<usize>) -> &str {
            &self[index.start..]
        }
    }

    impl crate::ops::Index<crate::ops::RangeTo<usize>> for str {
        type Output = str;
        fn index(&self, index: crate::ops::RangeTo<usize>) -> &str {
            &self[..index.end]
        }
    }

    impl crate::ops::Index<crate::ops::RangeFull> for str {
        type Output = str;
        fn index(&self, _index: crate::ops::RangeFull) -> &str {
            self
        }
    }

    impl crate::ops::Index<crate::ops::RangeInclusive<usize>> for str {
        type Output = str;
        fn index(&self, index: crate::ops::RangeInclusive<usize>) -> &str {
            if index.exhausted {
                &self[0..0]
            } else {
                &self[index.start..=index.end]
            }
        }
    }

    impl crate::ops::Index<crate::ops::RangeToInclusive<usize>> for str {
        type Output = str;
        fn index(&self, index: crate::ops::RangeToInclusive<usize>) -> &str {
            &self[..=index.end]
        }
    }

    impl crate::ops::Index<crate::ops::Range<usize>> for crate::string::String {
        type Output = str;
        fn index(&self, index: crate::ops::Range<usize>) -> &str {
            &self.as_str()[index.start..index.end]
        }
    }

    impl crate::ops::Index<crate::ops::RangeFrom<usize>> for crate::string::String {
        type Output = str;
        fn index(&self, index: crate::ops::RangeFrom<usize>) -> &str {
            &self.as_str()[index.start..]
        }
    }

    impl crate::ops::Index<crate::ops::RangeTo<usize>> for crate::string::String {
        type Output = str;
        fn index(&self, index: crate::ops::RangeTo<usize>) -> &str {
            &self.as_str()[..index.end]
        }
    }

    impl crate::ops::Index<crate::ops::RangeFull> for crate::string::String {
        type Output = str;
        fn index(&self, _index: crate::ops::RangeFull) -> &str {
            self.as_str()
        }
    }

    impl crate::ops::Index<crate::ops::RangeInclusive<usize>> for crate::string::String {
        type Output = str;
        fn index(&self, index: crate::ops::RangeInclusive<usize>) -> &str {
            if index.exhausted {
                &self.as_str()[0..0]
            } else {
                &self.as_str()[index.start..=index.end]
            }
        }
    }

    impl crate::ops::Index<crate::ops::RangeToInclusive<usize>> for crate::string::String {
        type Output = str;
        fn index(&self, index: crate::ops::RangeToInclusive<usize>) -> &str {
            &self.as_str()[..=index.end]
        }
    }

    pub fn __index_bounds<T>(
        s: &[T],
        bounds: (crate::ops::Bound<usize>, crate::ops::Bound<usize>),
    ) -> &[T] {
        let start = match bounds.0 {
            crate::ops::Bound::Included(v) => v,
            crate::ops::Bound::Excluded(v) => v + 1,
            crate::ops::Bound::Unbounded => 0,
        };
        let end = match bounds.1 {
            crate::ops::Bound::Included(v) => v + 1,
            crate::ops::Bound::Excluded(v) => v,
            crate::ops::Bound::Unbounded => s.len(),
        };
        &s[start..end]
    }

    pub fn __index_bounds_mut<T>(
        s: &mut [T],
        bounds: (crate::ops::Bound<usize>, crate::ops::Bound<usize>),
    ) -> &mut [T] {
        let start = match bounds.0 {
            crate::ops::Bound::Included(v) => v,
            crate::ops::Bound::Excluded(v) => v + 1,
            crate::ops::Bound::Unbounded => 0,
        };
        let end = match bounds.1 {
            crate::ops::Bound::Included(v) => v + 1,
            crate::ops::Bound::Excluded(v) => v,
            crate::ops::Bound::Unbounded => s.len(),
        };
        &mut s[start..end]
    }

    impl<T> crate::ops::Index<(crate::ops::Bound<usize>, crate::ops::Bound<usize>)> for [T] {
        type Output = [T];
        fn index(&self, index: (crate::ops::Bound<usize>, crate::ops::Bound<usize>)) -> &[T] {
            __index_bounds(self, index)
        }
    }

    impl<T> crate::ops::IndexMut<(crate::ops::Bound<usize>, crate::ops::Bound<usize>)> for [T] {
        fn index_mut(
            &mut self,
            index: (crate::ops::Bound<usize>, crate::ops::Bound<usize>),
        ) -> &mut [T] {
            __index_bounds_mut(self, index)
        }
    }

    pub struct SliceSplit<T, P> {
        slice: &[T],
        pred: P,
        pos: usize,
        done: bool,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceSplit<T, P> {
        type Item = &[T];
        fn next(&mut self) -> crate::option::Option<&[T]> {
            if self.done {
                return crate::option::Option::None;
            }
            let start = self.pos;
            let mut i = start;
            while i < self.slice.len() {
                if (self.pred)(&self.slice[i]) {
                    self.pos = i + 1;
                    return crate::option::Option::Some(&self.slice[start..i]);
                }
                i += 1;
            }
            self.done = true;
            crate::option::Option::Some(&self.slice[start..])
        }
    }
    pub fn split<T, P: FnMut(&T) -> bool>(s: &[T], pred: P) -> SliceSplit<T, P> {
        SliceSplit { slice: s, pred, pos: 0, done: false }
    }
    pub type Split<T, P> = SliceSplit<T, P>;
    pub type RSplit<T, P> = SliceRSplit<T, P>;
    pub type SplitMut<T, P> = SliceSplitMut<T, P>;
    pub type SplitN<T, P> = SliceSplitN<T, P>;
    pub type RSplitN<T, P> = SliceRSplitN<T, P>;
    pub type SplitNMut<T, P> = SliceSplitNMut<T, P>;
    pub type RSplitNMut<T, P> = SliceRSplitNMut<T, P>;
    pub type SplitInclusive<T, P> = SliceSplitInclusive<T, P>;

    pub struct SliceRSplit<T, P> {
        slice: &[T],
        pred: P,
        start: usize,
        end: usize,
        done: bool,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceRSplit<T, P> {
        type Item = &[T];
        fn next(&mut self) -> crate::option::Option<&[T]> {
            if self.done {
                return crate::option::Option::None;
            }
            let hi = self.end;
            let mut i = hi;
            while i > self.start {
                i -= 1;
                if (self.pred)(&self.slice[i]) {
                    self.end = i;
                    return crate::option::Option::Some(&self.slice[i + 1..hi]);
                }
            }
            self.done = true;
            crate::option::Option::Some(&self.slice[self.start..hi])
        }
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::DoubleEndedIterator for SliceRSplit<T, P> {
        fn next_back(&mut self) -> crate::option::Option<&[T]> {
            if self.done {
                return crate::option::Option::None;
            }
            let lo = self.start;
            let mut i = lo;
            while i < self.end {
                if (self.pred)(&self.slice[i]) {
                    self.start = i + 1;
                    return crate::option::Option::Some(&self.slice[lo..i]);
                }
                i += 1;
            }
            self.done = true;
            crate::option::Option::Some(&self.slice[lo..self.end])
        }
    }
    pub fn rsplit<T, P: FnMut(&T) -> bool>(s: &[T], pred: P) -> SliceRSplit<T, P> {
        let n = s.len();
        SliceRSplit { slice: s, pred, start: 0, end: n, done: false }
    }

    pub struct SliceSplitMut<T, P> {
        ptr: *mut T,
        len: usize,
        pred: P,
        done: bool,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceSplitMut<T, P> {
        type Item = &mut [T];
        fn next(&mut self) -> crate::option::Option<&mut [T]> {
            if self.done {
                return crate::option::Option::None;
            }
            let mut i: usize = 0;
            while i < self.len {
                let elem = unsafe { &*self.ptr.add(i) };
                if (self.pred)(elem) {
                    let head = unsafe { from_raw_parts_mut(self.ptr, i) };
                    self.ptr = unsafe { self.ptr.add(i + 1) };
                    self.len = self.len - i - 1;
                    return crate::option::Option::Some(head);
                }
                i += 1;
            }
            self.done = true;
            let rem = unsafe { from_raw_parts_mut(self.ptr, self.len) };
            self.len = 0;
            crate::option::Option::Some(rem)
        }
    }
    pub fn split_mut<T, P: FnMut(&T) -> bool>(s: &mut [T], pred: P) -> SliceSplitMut<T, P> {
        let ptr = s.as_mut_ptr();
        let len = s.len();
        SliceSplitMut { ptr, len, pred, done: false }
    }
    pub fn as_ptr_range<T>(s: &[T]) -> crate::ops::Range<*const T> {
        let start = s.as_ptr();
        let end = unsafe { start.add(s.len()) };
        crate::ops::Range { start, end }
    }
    pub fn as_mut_ptr_range<T>(s: &mut [T]) -> crate::ops::Range<*mut T> {
        let start = s.as_mut_ptr();
        let end = unsafe { start.add(s.len()) };
        crate::ops::Range { start, end }
    }

    pub struct SliceSplitN<T, P> {
        slice: &[T],
        pred: P,
        pos: usize,
        rem: usize,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceSplitN<T, P> {
        type Item = &[T];
        fn next(&mut self) -> crate::option::Option<&[T]> {
            if self.rem == 0 {
                return crate::option::Option::None;
            }
            self.rem -= 1;
            let start = self.pos;
            if self.rem == 0 {
                self.pos = self.slice.len();
                return crate::option::Option::Some(&self.slice[start..]);
            }
            let mut i = start;
            while i < self.slice.len() {
                if (self.pred)(&self.slice[i]) {
                    self.pos = i + 1;
                    return crate::option::Option::Some(&self.slice[start..i]);
                }
                i += 1;
            }
            self.rem = 0;
            crate::option::Option::Some(&self.slice[start..])
        }
    }
    pub fn splitn<T, P: FnMut(&T) -> bool>(s: &[T], n: usize, pred: P) -> SliceSplitN<T, P> {
        SliceSplitN { slice: s, pred, pos: 0, rem: n }
    }

    pub struct SliceRSplitN<T, P> {
        slice: &[T],
        pred: P,
        end: usize,
        rem: usize,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceRSplitN<T, P> {
        type Item = &[T];
        fn next(&mut self) -> crate::option::Option<&[T]> {
            if self.rem == 0 {
                return crate::option::Option::None;
            }
            self.rem -= 1;
            let end = self.end;
            if self.rem == 0 {
                self.end = 0;
                return crate::option::Option::Some(&self.slice[..end]);
            }
            let mut i = end;
            while i > 0 {
                i -= 1;
                if (self.pred)(&self.slice[i]) {
                    self.end = i;
                    return crate::option::Option::Some(&self.slice[i + 1..end]);
                }
            }
            self.rem = 0;
            self.end = 0;
            crate::option::Option::Some(&self.slice[..end])
        }
    }
    pub fn rsplitn<T, P: FnMut(&T) -> bool>(s: &[T], n: usize, pred: P) -> SliceRSplitN<T, P> {
        SliceRSplitN { slice: s, pred, end: s.len(), rem: n }
    }

    pub struct SliceRSplitNMut<T, P> {
        ptr: *mut T,
        len: usize,
        pred: P,
        rem: usize,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceRSplitNMut<T, P> {
        type Item = &mut [T];
        fn next(&mut self) -> crate::option::Option<&mut [T]> {
            if self.rem == 0 {
                return crate::option::Option::None;
            }
            self.rem -= 1;
            if self.rem == 0 {
                let rem = unsafe { from_raw_parts_mut(self.ptr, self.len) };
                self.len = 0;
                return crate::option::Option::Some(rem);
            }
            let mut i = self.len;
            while i > 0 {
                i -= 1;
                let elem = unsafe { &*self.ptr.add(i) };
                if (self.pred)(elem) {
                    let tail = unsafe { from_raw_parts_mut(self.ptr.add(i + 1), self.len - i - 1) };
                    self.len = i;
                    return crate::option::Option::Some(tail);
                }
            }
            self.rem = 0;
            let rem = unsafe { from_raw_parts_mut(self.ptr, self.len) };
            self.len = 0;
            crate::option::Option::Some(rem)
        }
    }
    pub fn rsplitn_mut<T, P: FnMut(&T) -> bool>(
        s: &mut [T],
        n: usize,
        pred: P,
    ) -> SliceRSplitNMut<T, P> {
        let ptr = s.as_mut_ptr();
        let len = s.len();
        SliceRSplitNMut { ptr, len, pred, rem: n }
    }

    pub struct SliceSplitNMut<T, P> {
        ptr: *mut T,
        len: usize,
        pred: P,
        rem: usize,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceSplitNMut<T, P> {
        type Item = &mut [T];
        fn next(&mut self) -> crate::option::Option<&mut [T]> {
            if self.rem == 0 {
                return crate::option::Option::None;
            }
            self.rem -= 1;
            if self.rem == 0 {
                let all = unsafe { from_raw_parts_mut(self.ptr, self.len) };
                self.len = 0;
                return crate::option::Option::Some(all);
            }
            let mut i: usize = 0;
            while i < self.len {
                let elem = unsafe { &*self.ptr.add(i) };
                if (self.pred)(elem) {
                    let head = unsafe { from_raw_parts_mut(self.ptr, i) };
                    self.ptr = unsafe { self.ptr.add(i + 1) };
                    self.len = self.len - i - 1;
                    return crate::option::Option::Some(head);
                }
                i += 1;
            }
            self.rem = 0;
            let rem = unsafe { from_raw_parts_mut(self.ptr, self.len) };
            self.len = 0;
            crate::option::Option::Some(rem)
        }
    }
    pub fn splitn_mut<T, P: FnMut(&T) -> bool>(
        s: &mut [T],
        n: usize,
        pred: P,
    ) -> SliceSplitNMut<T, P> {
        let ptr = s.as_mut_ptr();
        let len = s.len();
        SliceSplitNMut { ptr, len, pred, rem: n }
    }

    pub unsafe fn align_to<T, U>(s: &[T]) -> (&[T], &[U], &[T]) {
        let size_t = crate::mem::size_of::<T>();
        let size_u = crate::mem::size_of::<U>();
        let align_u = crate::mem::align_of::<U>();
        if size_t == 0 || size_u == 0 || align_u == 0 {
            return (s, &[], &[]);
        }
        let addr = s.as_ptr() as usize;
        let mut prefix_len: usize = 0;
        while prefix_len < s.len() && ((addr + prefix_len * size_t) % align_u) != 0 {
            prefix_len += 1;
        }
        let rem_bytes = (s.len() - prefix_len) * size_t;
        let mut mid_len = rem_bytes / size_u;
        while mid_len > 0 && ((mid_len * size_u) % size_t) != 0 {
            mid_len -= 1;
        }
        let suffix_start = prefix_len + (mid_len * size_u) / size_t;
        let prefix = &s[..prefix_len];
        let middle = if mid_len == 0 {
            &[]
        } else {
            from_raw_parts((addr + prefix_len * size_t) as *const U, mid_len)
        };
        let suffix = &s[suffix_start..];
        (prefix, middle, suffix)
    }

    pub unsafe fn align_to_mut<T, U>(s: &mut [T]) -> (&mut [T], &mut [U], &mut [T]) {
        let size_t = crate::mem::size_of::<T>();
        let size_u = crate::mem::size_of::<U>();
        let align_u = crate::mem::align_of::<U>();
        if size_t == 0 || size_u == 0 || align_u == 0 {
            let empty_u = from_raw_parts_mut(s.as_mut_ptr() as *mut U, 0);
            let empty_t = from_raw_parts_mut(s.as_mut_ptr(), 0);
            return (s, empty_u, empty_t);
        }
        let ptr = s.as_mut_ptr();
        let len = s.len();
        let addr = ptr as usize;
        let mut prefix_len: usize = 0;
        while prefix_len < len && ((addr + prefix_len * size_t) % align_u) != 0 {
            prefix_len += 1;
        }
        let rem_bytes = (len - prefix_len) * size_t;
        let mut mid_len = rem_bytes / size_u;
        while mid_len > 0 && ((mid_len * size_u) % size_t) != 0 {
            mid_len -= 1;
        }
        let suffix_start = prefix_len + (mid_len * size_u) / size_t;
        let prefix = from_raw_parts_mut(ptr, prefix_len);
        let middle = if mid_len == 0 {
            from_raw_parts_mut((addr + prefix_len * size_t) as *mut U, 0)
        } else {
            from_raw_parts_mut((addr + prefix_len * size_t) as *mut U, mid_len)
        };
        let suffix = from_raw_parts_mut(ptr.add(suffix_start), len - suffix_start);
        (prefix, middle, suffix)
    }

    pub trait SliceIndex<T: ?Sized> {
        type Output: ?Sized;
        fn get(self, slice: &T) -> Option<&Self::Output>;
        fn get_mut(self, slice: &mut T) -> Option<&mut Self::Output>;
        unsafe fn get_unchecked(self, slice: *const T) -> *const Self::Output;
        unsafe fn get_unchecked_mut(self, slice: *mut T) -> *mut Self::Output;
        fn index(self, slice: &T) -> &Self::Output;
        fn index_mut(self, slice: &mut T) -> &mut Self::Output;
    }

    impl<T> SliceIndex<[T]> for usize {
        type Output = T;
        fn get(self, slice: &[T]) -> Option<&T> {
            if self < slice.len() { Option::Some(&slice[self]) } else { Option::None }
        }
        fn get_mut(self, slice: &mut [T]) -> Option<&mut T> {
            if self < slice.len() { Option::Some(&mut slice[self]) } else { Option::None }
        }
        unsafe fn get_unchecked(self, slice: *const [T]) -> *const T {
            unsafe { (&*slice).as_ptr().add(self) }
        }
        unsafe fn get_unchecked_mut(self, slice: *mut [T]) -> *mut T {
            unsafe { (&mut *slice).as_mut_ptr().add(self) }
        }
        fn index(self, slice: &[T]) -> &T { &slice[self] }
        fn index_mut(self, slice: &mut [T]) -> &mut T { &mut slice[self] }
    }

    impl<T> SliceIndex<[T]> for crate::ops::Range<usize> {
        type Output = [T];
        fn get(self, slice: &[T]) -> Option<&[T]> {
            if self.start <= self.end && self.end <= slice.len() {
                Option::Some(&slice[self.start..self.end])
            } else { Option::None }
        }
        fn get_mut(self, slice: &mut [T]) -> Option<&mut [T]> {
            if self.start <= self.end && self.end <= slice.len() {
                Option::Some(&mut slice[self.start..self.end])
            } else { Option::None }
        }
        unsafe fn get_unchecked(self, slice: *const [T]) -> *const [T] {
            unsafe { &(&*slice)[self.start..self.end] as *const [T] }
        }
        unsafe fn get_unchecked_mut(self, slice: *mut [T]) -> *mut [T] {
            unsafe { &mut (&mut *slice)[self.start..self.end] as *mut [T] }
        }
        fn index(self, slice: &[T]) -> &[T] { &slice[self.start..self.end] }
        fn index_mut(self, slice: &mut [T]) -> &mut [T] { &mut slice[self.start..self.end] }
    }

    impl<T> SliceIndex<[T]> for crate::ops::RangeFrom<usize> {
        type Output = [T];
        fn get(self, slice: &[T]) -> Option<&[T]> {
            if self.start <= slice.len() {
                Option::Some(&slice[self.start..])
            } else { Option::None }
        }
        fn get_mut(self, slice: &mut [T]) -> Option<&mut [T]> {
            if self.start <= slice.len() {
                Option::Some(&mut slice[self.start..])
            } else { Option::None }
        }
        unsafe fn get_unchecked(self, slice: *const [T]) -> *const [T] {
            unsafe { &(&*slice)[self.start..] as *const [T] }
        }
        unsafe fn get_unchecked_mut(self, slice: *mut [T]) -> *mut [T] {
            unsafe { &mut (&mut *slice)[self.start..] as *mut [T] }
        }
        fn index(self, slice: &[T]) -> &[T] { &slice[self.start..] }
        fn index_mut(self, slice: &mut [T]) -> &mut [T] { &mut slice[self.start..] }
    }

    impl<T> SliceIndex<[T]> for crate::ops::RangeTo<usize> {
        type Output = [T];
        fn get(self, slice: &[T]) -> Option<&[T]> {
            if self.end <= slice.len() {
                Option::Some(&slice[..self.end])
            } else { Option::None }
        }
        fn get_mut(self, slice: &mut [T]) -> Option<&mut [T]> {
            if self.end <= slice.len() {
                Option::Some(&mut slice[..self.end])
            } else { Option::None }
        }
        unsafe fn get_unchecked(self, slice: *const [T]) -> *const [T] {
            unsafe { &(&*slice)[..self.end] as *const [T] }
        }
        unsafe fn get_unchecked_mut(self, slice: *mut [T]) -> *mut [T] {
            unsafe { &mut (&mut *slice)[..self.end] as *mut [T] }
        }
        fn index(self, slice: &[T]) -> &[T] { &slice[..self.end] }
        fn index_mut(self, slice: &mut [T]) -> &mut [T] { &mut slice[..self.end] }
    }

    impl<T> SliceIndex<[T]> for crate::ops::RangeFull {
        type Output = [T];
        fn get(self, slice: &[T]) -> Option<&[T]> { Option::Some(slice) }
        fn get_mut(self, slice: &mut [T]) -> Option<&mut [T]> { Option::Some(slice) }
        unsafe fn get_unchecked(self, slice: *const [T]) -> *const [T] { slice }
        unsafe fn get_unchecked_mut(self, slice: *mut [T]) -> *mut [T] { slice }
        fn index(self, slice: &[T]) -> &[T] { slice }
        fn index_mut(self, slice: &mut [T]) -> &mut [T] { slice }
    }

    impl<T> SliceIndex<[T]> for crate::ops::RangeInclusive<usize> {
        type Output = [T];
        fn get(self, slice: &[T]) -> Option<&[T]> {
            if self.start <= self.end && self.end < slice.len() {
                Option::Some(&slice[self.start..=self.end])
            } else { Option::None }
        }
        fn get_mut(self, slice: &mut [T]) -> Option<&mut [T]> {
            if self.start <= self.end && self.end < slice.len() {
                Option::Some(&mut slice[self.start..=self.end])
            } else { Option::None }
        }
        unsafe fn get_unchecked(self, slice: *const [T]) -> *const [T] {
            unsafe { &(&*slice)[self.start..=self.end] as *const [T] }
        }
        unsafe fn get_unchecked_mut(self, slice: *mut [T]) -> *mut [T] {
            unsafe { &mut (&mut *slice)[self.start..=self.end] as *mut [T] }
        }
        fn index(self, slice: &[T]) -> &[T] { &slice[self.start..=self.end] }
        fn index_mut(self, slice: &mut [T]) -> &mut [T] { &mut slice[self.start..=self.end] }
    }

    impl<T> SliceIndex<[T]> for crate::ops::RangeToInclusive<usize> {
        type Output = [T];
        fn get(self, slice: &[T]) -> Option<&[T]> {
            if self.end < slice.len() {
                Option::Some(&slice[..=self.end])
            } else { Option::None }
        }
        fn get_mut(self, slice: &mut [T]) -> Option<&mut [T]> {
            if self.end < slice.len() {
                Option::Some(&mut slice[..=self.end])
            } else { Option::None }
        }
        unsafe fn get_unchecked(self, slice: *const [T]) -> *const [T] {
            unsafe { &(&*slice)[..=self.end] as *const [T] }
        }
        unsafe fn get_unchecked_mut(self, slice: *mut [T]) -> *mut [T] {
            unsafe { &mut (&mut *slice)[..=self.end] as *mut [T] }
        }
        fn index(self, slice: &[T]) -> &[T] { &slice[..=self.end] }
        fn index_mut(self, slice: &mut [T]) -> &mut [T] { &mut slice[..=self.end] }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct Utf8Chunk {
        valid: &str,
        invalid: &[u8],
    }

    impl Utf8Chunk {
        pub fn valid(&self) -> &str { self.valid }
        pub fn invalid(&self) -> &[u8] { self.invalid }
    }

    #[derive(Clone, Debug)]
    pub struct Utf8Chunks {
        source: &[u8],
    }

    impl Utf8Chunks {
        pub fn source(&self) -> &[u8] { self.source }
    }

    impl crate::iter::Iterator for Utf8Chunks {
        type Item = Utf8Chunk;
        fn next(&mut self) -> Option<Utf8Chunk> {
            if self.source.is_empty() {
                return Option::None;
            }
            match crate::str::from_utf8(self.source) {
                crate::result::Result::Ok(valid) => {
                    self.source = &[];
                    Option::Some(Utf8Chunk { valid, invalid: &[] })
                }
                crate::result::Result::Err(err) => {
                    let valid_up_to = err.valid_up_to();
                    let valid = unsafe { crate::str::from_utf8_unchecked(&self.source[..valid_up_to]) };
                    let rem = &self.source[valid_up_to..];
                    let err_len = match err.error_len() {
                        Option::Some(n) => n,
                        Option::None => rem.len(),
                    };
                    let invalid = &rem[..err_len];
                    self.source = &rem[err_len..];
                    Option::Some(Utf8Chunk { valid, invalid })
                }
            }
        }
    }

    pub fn utf8_chunks(s: &[u8]) -> Utf8Chunks {
        Utf8Chunks { source: s }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum GetDisjointMutError {
        IndexOutOfBounds,
        OverlappingIndices,
    }

    impl crate::fmt::Display for GetDisjointMutError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                GetDisjointMutError::IndexOutOfBounds => f.write_str("index out of bounds"),
                GetDisjointMutError::OverlappingIndices => f.write_str("overlapping indices"),
            }
        }
    }

    impl crate::error::Error for GetDisjointMutError {}

    pub fn get_disjoint_mut<T, const N: usize>(
        s: &mut [T],
        ranges: [crate::ops::Range<usize>; N],
    ) -> Result<[&mut [T]; N], GetDisjointMutError> {
        let slen = s.len();
        let mut i: usize = 0;
        while i < N {
            if ranges[i].start > ranges[i].end || ranges[i].end > slen {
                return Result::Err(GetDisjointMutError::IndexOutOfBounds);
            }
            let mut j: usize = 0;
            while j < i {
                if ranges[i].start < ranges[j].end && ranges[j].start < ranges[i].end {
                    return Result::Err(GetDisjointMutError::OverlappingIndices);
                }
                j += 1;
            }
            i += 1;
        }
        let base = s.as_mut_ptr();
        let mut out: [crate::mem::MaybeUninit<&mut [T]>; N] = unsafe {
            crate::mem::MaybeUninit::uninit().assume_init()
        };
        let mut k: usize = 0;
        while k < N {
            let st = ranges[k].start;
            let ln = ranges[k].end - st;
            let sub = unsafe { from_raw_parts_mut(base.add(st), ln) };
            out[k] = crate::mem::MaybeUninit::new(sub);
            k += 1;
        }
        let ptr = (&out as *const [crate::mem::MaybeUninit<&mut [T]>; N]) as *const [&mut [T]; N];
        Result::Ok(unsafe { crate::ptr::read(ptr) })
    }

    pub fn get_disjoint_mut_indices<T, const N: usize>(
        s: &mut [T],
        indices: [usize; N],
    ) -> Result<[&mut T; N], GetDisjointMutError> {
        let slen = s.len();
        let mut i: usize = 0;
        while i < N {
            if indices[i] >= slen {
                return Result::Err(GetDisjointMutError::IndexOutOfBounds);
            }
            let mut j: usize = 0;
            while j < i {
                if indices[i] == indices[j] {
                    return Result::Err(GetDisjointMutError::OverlappingIndices);
                }
                j += 1;
            }
            i += 1;
        }
        let base = s.as_mut_ptr();
        let mut out: [crate::mem::MaybeUninit<&mut T>; N] = unsafe {
            crate::mem::MaybeUninit::uninit().assume_init()
        };
        let mut k: usize = 0;
        while k < N {
            let elem_ref = unsafe { &mut *base.add(indices[k]) };
            out[k] = crate::mem::MaybeUninit::new(elem_ref);
            k += 1;
        }
        let ptr = (&out as *const [crate::mem::MaybeUninit<&mut T>; N]) as *const [&mut T; N];
        Result::Ok(unsafe { crate::ptr::read(ptr) })
    }

    pub unsafe fn get_disjoint_unchecked_mut<T, const N: usize>(
        s: &mut [T],
        ranges: [crate::ops::Range<usize>; N],
    ) -> [&mut [T]; N] {
        let base = s.as_mut_ptr();
        let mut out: [crate::mem::MaybeUninit<&mut [T]>; N] = unsafe {
            crate::mem::MaybeUninit::uninit().assume_init()
        };
        let mut k: usize = 0;
        while k < N {
            let st = ranges[k].start;
            let ln = ranges[k].end - st;
            let sub = unsafe { from_raw_parts_mut(base.add(st), ln) };
            out[k] = crate::mem::MaybeUninit::new(sub);
            k += 1;
        }
        let ptr = (&out as *const [crate::mem::MaybeUninit<&mut [T]>; N]) as *const [&mut [T]; N];
        unsafe { crate::ptr::read(ptr) }
    }

    pub unsafe fn get_disjoint_unchecked_mut_indices<T, const N: usize>(
        s: &mut [T],
        indices: [usize; N],
    ) -> [&mut T; N] {
        let base = s.as_mut_ptr();
        let mut out: [crate::mem::MaybeUninit<&mut T>; N] = unsafe {
            crate::mem::MaybeUninit::uninit().assume_init()
        };
        let mut k: usize = 0;
        while k < N {
            let elem_ref = unsafe { &mut *base.add(indices[k]) };
            out[k] = crate::mem::MaybeUninit::new(elem_ref);
            k += 1;
        }
        let ptr = (&out as *const [crate::mem::MaybeUninit<&mut T>; N]) as *const [&mut T; N];
        unsafe { crate::ptr::read(ptr) }
    }

    pub struct ChunkByMut<T, P> {
        slice: &mut [T],
        predicate: P,
    }

    impl<T, P: crate::ops::FnMut(&T, &T) -> bool> crate::iter::Iterator for ChunkByMut<T, P> {
        type Item = &mut [T];
        fn next(&mut self) -> Option<&mut [T]> {
            let len = self.slice.len();
            if len == 0 {
                return Option::None;
            }
            let mut end: usize = 1;
            while end < len {
                if !(self.predicate)(&self.slice[end - 1], &self.slice[end]) {
                    break;
                }
                end += 1;
            }
            let ptr = self.slice.as_mut_ptr();
            let head = unsafe { from_raw_parts_mut(ptr, end) };
            let tail = unsafe { from_raw_parts_mut(ptr.add(end), len - end) };
            self.slice = tail;
            Option::Some(head)
        }
    }

    pub fn chunk_by_mut<T, P: crate::ops::FnMut(&T, &T) -> bool>(
        s: &mut [T],
        pred: P,
    ) -> ChunkByMut<T, P> {
        ChunkByMut { slice: s, predicate: pred }
    }

    pub struct EscapeAscii {
        bytes: &[u8],
        pos: usize,
        buf: [u8; 4],
        buf_pos: usize,
        buf_len: usize,
    }

    impl EscapeAscii {
        fn fill_next(&mut self) {
            if self.pos >= self.bytes.len() {
                return;
            }
            let b = self.bytes[self.pos];
            self.pos += 1;
            self.buf_pos = 0;
            if b == b'\t' {
                self.buf[0] = b'\\'; self.buf[1] = b't'; self.buf_len = 2;
            } else if b == b'\r' {
                self.buf[0] = b'\\'; self.buf[1] = b'r'; self.buf_len = 2;
            } else if b == b'\n' {
                self.buf[0] = b'\\'; self.buf[1] = b'n'; self.buf_len = 2;
            } else if b == b'\\' {
                self.buf[0] = b'\\'; self.buf[1] = b'\\'; self.buf_len = 2;
            } else if b == b'\'' {
                self.buf[0] = b'\\'; self.buf[1] = b'\''; self.buf_len = 2;
            } else if b == b'"' {
                self.buf[0] = b'\\'; self.buf[1] = b'"'; self.buf_len = 2;
            } else if b >= 0x20 && b <= 0x7e {
                self.buf[0] = b; self.buf_len = 1;
            } else {
                const HEX: &[u8; 16] = b"0123456789abcdef";
                self.buf[0] = b'\\';
                self.buf[1] = b'x';
                self.buf[2] = HEX[(b >> 4) as usize];
                self.buf[3] = HEX[(b & 0xf) as usize];
                self.buf_len = 4;
            }
        }
    }

    impl crate::iter::Iterator for EscapeAscii {
        type Item = u8;
        fn next(&mut self) -> Option<u8> {
            if self.buf_pos >= self.buf_len {
                self.fill_next();
            }
            if self.buf_pos < self.buf_len {
                let b = self.buf[self.buf_pos];
                self.buf_pos += 1;
                Option::Some(b)
            } else {
                Option::None
            }
        }
    }

    impl crate::fmt::Display for EscapeAscii {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut copy = EscapeAscii {
                bytes: self.bytes,
                pos: self.pos,
                buf: self.buf,
                buf_pos: self.buf_pos,
                buf_len: self.buf_len,
            };
            while let Option::Some(b) = copy.next() {
                crate::fmt::Write::write_char(f, b as char)?;
            }
            Result::Ok(())
        }
    }

    impl crate::fmt::Debug for EscapeAscii {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(self, f)
        }
    }

    impl [u8] {
        #[inline]
        pub fn escape_ascii(&self) -> EscapeAscii {
            EscapeAscii {
                bytes: self,
                pos: 0,
                buf: [0; 4],
                buf_pos: 0,
                buf_len: 0,
            }
        }
    }

    impl<const N: usize> [u8; N] {
        #[inline]
        pub fn escape_ascii(&self) -> EscapeAscii {
            let s: &[u8] = self;
            s.escape_ascii()
        }
    }
}

