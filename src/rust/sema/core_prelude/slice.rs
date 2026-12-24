pub mod slice {
    use crate::borrow::Borrow;
    use crate::option::Option;
    use crate::result::Result;
    use crate::string::String;
    use crate::vec::Vec;

    pub type Iter<T> = SliceIter<T>;
    pub type IterMut<T> = SliceIterMut<T>;

    #[rustc_intrinsic = "slice_from_raw_parts"]
    pub const unsafe fn from_raw_parts<T>(_data: *const T, _len: usize) -> &[T] {
        panic!("from_raw_parts intrinsic")
    }

    #[rustc_intrinsic = "slice_from_raw_parts"]
    pub const unsafe fn from_raw_parts_mut<T>(_data: *mut T, _len: usize) -> &mut [T] {
        panic!("from_raw_parts_mut intrinsic")
    }

    #[cfg(badc_next)]
    #[rustc_intrinsic = "slice_len"]
    pub const fn len<T>(s: &[T]) -> usize;
    #[cfg(badc_next)]
    #[rustc_intrinsic = "slice_ptr"]
    pub const fn as_ptr<T>(s: &[T]) -> *const T;
    #[cfg(badc_next)]
    #[rustc_intrinsic = "slice_ptr"]
    pub const fn as_mut_ptr<T>(s: &mut [T]) -> *mut T;
    #[cfg(badc_next)]
    pub const fn is_empty<T>(s: &[T]) -> bool {
        len(s) == 0
    }
    #[cfg(badc_next)]
    #[inline]
    pub fn get<T, I: SliceIndex<[T]>>(s: &[T], index: I) -> Option<&I::Output> {
        index.get(s)
    }
    #[cfg(badc_next)]
    #[inline]
    pub fn get_mut<T, I: SliceIndex<[T]>>(s: &mut [T], index: I) -> Option<&mut I::Output> {
        index.get_mut(s)
    }
    #[cfg(badc_next)]
    #[inline]
    pub unsafe fn get_unchecked<T, I: SliceIndex<[T]>>(s: &[T], index: I) -> &I::Output {
        unsafe { &*index.get_unchecked(s) }
    }
    #[cfg(badc_next)]
    #[inline]
    pub unsafe fn get_unchecked_mut<T, I: SliceIndex<[T]>>(s: &mut [T], index: I) -> &mut I::Output {
        unsafe { &mut *index.get_unchecked_mut(s) }
    }
    #[cfg(badc_next)]
    #[track_caller]
    pub fn swap_with_slice<T>(s: &mut [T], other: &mut [T]) {
        assert!(s.len() == other.len(), "destination and source slices have different lengths");
        // SAFETY: the slices are borrowed mutably, so they do not overlap.
        unsafe { crate::ptr::swap_nonoverlapping(s.as_mut_ptr(), other.as_mut_ptr(), s.len()) }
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

    impl<T: crate::fmt::Debug> crate::fmt::Debug for SliceIter<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_tuple("Iter").field(&self.as_slice()).finish()
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for SliceIterMut<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_tuple("IterMut").field(&self.as_slice()).finish()
        }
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
        v: &[T],
        size: usize,
    }

    impl<T> crate::clone::Clone for Windows<T> {
        fn clone(&self) -> Windows<T> {
            Windows { v: self.v, size: self.size }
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

    #[cfg(not(badc_next))]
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
            let window = self.v.get(..self.size)?;
            self.v = &self.v[1..];
            Option::Some(window)
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = (self.v.len() + 1).saturating_sub(self.size);
            (n, Option::Some(n))
        }
        fn count(self) -> usize {
            self.len()
        }
        fn nth(&mut self, n: usize) -> Option<&[T]> {
            self.v = &self.v[crate::cmp::min(n, self.v.len())..];
            self.next()
        }
        fn last(mut self) -> Option<&[T]> {
            self.next_back()
        }
    }

    impl<T> crate::iter::DoubleEndedIterator for Windows<T> {
        fn next_back(&mut self) -> Option<&[T]> {
            let start = self.v.len().checked_sub(self.size)?;
            let window = &self.v[start..];
            self.v = &self.v[..self.v.len() - 1];
            Option::Some(window)
        }
    }

    impl<T> crate::iter::ExactSizeIterator for Windows<T> {}
    impl<T> crate::iter::FusedIterator for Windows<T> {}

    /// The iterators over the chunks of a slice. Those whose name starts with `R` cut from the
    /// end; `rem` holds the elements that do not fill a chunk.
    macro_rules! chunk_types {
        ($($name:ident $exact:ident $constructor:ident $constructor_exact:ident:
            $slice:ty, $split:ident, $from_end:literal;)*) => { $(
            pub struct $name<T> {
                v: $slice,
                size: usize,
            }

            pub struct $exact<T> {
                v: $slice,
                rem: $slice,
                size: usize,
            }

            pub fn $constructor<T>(s: $slice, size: usize) -> $name<T> {
                assert!(size != 0, "chunk size must be non-zero");
                $name { v: s, size }
            }

            pub fn $constructor_exact<T>(s: $slice, size: usize) -> $exact<T> {
                assert!(size != 0, "chunk size must be non-zero");
                let extra = s.len() % size;
                let mid = if $from_end { extra } else { s.len() - extra };
                let (head, tail) = $split(s, mid);
                if $from_end {
                    $exact { v: tail, rem: head, size }
                } else {
                    $exact { v: head, rem: tail, size }
                }
            }

            chunk_iterator!($name, $slice, $split, $from_end);
            chunk_iterator!($exact, $slice, $split, $from_end);
        )* };
    }

    macro_rules! chunk_iterator {
        ($name:ident, $slice:ty, $split:ident, $from_end:literal) => {
            impl<T> $name<T> {
                /// Takes `n` elements off the end or the start of the rest.
                fn cut(&mut self, n: usize, from_end: bool) -> $slice {
                    let v = unsafe { crate::ptr::read(&self.v) };
                    let mid = if from_end { v.len() - n } else { n };
                    let (head, tail) = $split(v, mid);
                    if from_end {
                        self.v = head;
                        tail
                    } else {
                        self.v = tail;
                        head
                    }
                }
            }

            impl<T> crate::iter::Iterator for $name<T> {
                type Item = $slice;
                fn next(&mut self) -> Option<$slice> {
                    match crate::cmp::min(self.v.len(), self.size) {
                        0 => Option::None,
                        n => Option::Some(self.cut(n, $from_end)),
                    }
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    let n = self.v.len().div_ceil(self.size);
                    (n, Option::Some(n))
                }
                fn count(self) -> usize {
                    self.len()
                }
                fn nth(&mut self, n: usize) -> Option<$slice> {
                    let skipped = crate::cmp::min(n.saturating_mul(self.size), self.v.len());
                    self.cut(skipped, $from_end);
                    self.next()
                }
                fn last(mut self) -> Option<$slice> {
                    self.next_back()
                }
            }

            impl<T> crate::iter::DoubleEndedIterator for $name<T> {
                fn next_back(&mut self) -> Option<$slice> {
                    if self.v.is_empty() {
                        return Option::None;
                    }
                    let n = match self.v.len() % self.size {
                        0 => self.size,
                        extra => extra,
                    };
                    Option::Some(self.cut(n, !$from_end))
                }
            }

            impl<T> crate::iter::ExactSizeIterator for $name<T> {}
            impl<T> crate::iter::FusedIterator for $name<T> {}
        };
    }

    chunk_types! {
        Chunks ChunksExact chunks chunks_exact: &[T], split_at, false;
        RChunks RChunksExact rchunks rchunks_exact: &[T], split_at, true;
        ChunksMut ChunksExactMut chunks_mut chunks_exact_mut: &mut [T], split_at_mut, false;
        RChunksMut RChunksExactMut rchunks_mut rchunks_exact_mut: &mut [T], split_at_mut, true;
    }

    macro_rules! shared_chunk_types {
        ($($name:ident { $($field:ident),* })*) => { $(
            impl<T> crate::clone::Clone for $name<T> {
                fn clone(&self) -> $name<T> {
                    $name { $($field: self.$field),* }
                }
            }
        )* };
    }
    shared_chunk_types! {
        Chunks { v, size }
        RChunks { v, size }
        ChunksExact { v, rem, size }
        RChunksExact { v, rem, size }
    }

    macro_rules! chunk_remainders {
        ($($shared:ident $exclusive:ident)*) => { $(
            impl<T> $shared<T> {
                pub fn remainder(&self) -> &[T] {
                    self.rem
                }
            }
            impl<T> $exclusive<T> {
                pub fn into_remainder(self) -> &mut [T] {
                    self.rem
                }
            }
        )* };
    }
    chunk_remainders! { ChunksExact ChunksExactMut RChunksExact RChunksExactMut }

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

    #[cfg(not(badc_next))]
    #[inline]
    pub unsafe fn get_unchecked<T>(s: &[T], index: usize) -> &T {
        unsafe { &*s.as_ptr().add(index) }
    }

    #[cfg(not(badc_next))]
    #[inline]
    pub fn get_mut<T>(s: &mut [T], index: usize) -> Option<&mut T> {
        if index < s.len() {
            unsafe { Option::Some(&mut *s.as_mut_ptr().add(index)) }
        } else {
            Option::None
        }
    }

    #[cfg(not(badc_next))]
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
        assert!(mid <= len, "mid > len");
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
        assert!(mid <= s.len(), "mid > len");
        reverse(&mut s[..mid]);
        reverse(&mut s[mid..]);
        reverse(s);
    }

    pub fn rotate_right<T>(s: &mut [T], k: usize) {
        assert!(k <= s.len(), "k > len");
        rotate_left(s, s.len() - k);
    }

    pub fn sort_unstable<T: crate::cmp::Ord>(s: &mut [T]) {
        sort(s);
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
        let a: *mut T = &mut s[a];
        let b: *mut T = &mut s[b];
        unsafe { crate::ptr::swap(a, b); }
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

    pub fn strip_circumfix<T: crate::cmp::PartialEq>(s: &[T], prefix: &[T], suffix: &[T]) -> Option<&[T]> {
        strip_suffix(strip_prefix(s, prefix)?, suffix)
    }

    pub fn trim_prefix<T: crate::cmp::PartialEq>(s: &[T], prefix: &[T]) -> &[T] {
        strip_prefix(s, prefix).unwrap_or(s)
    }

    pub fn trim_suffix<T: crate::cmp::PartialEq>(s: &[T], suffix: &[T]) -> &[T] {
        strip_suffix(s, suffix).unwrap_or(s)
    }

    pub fn element_offset<T>(s: &[T], element: &T) -> Option<usize> {
        let size = crate::mem::size_of::<T>();
        assert!(size != 0, "elements are zero-sized");
        let start = s.as_ptr() as usize;
        let bytes = (element as *const T as usize).wrapping_sub(start);
        if bytes % size == 0 && bytes / size < s.len() { Option::Some(bytes / size) } else { Option::None }
    }

    pub fn to_ascii_lowercase(s: &[u8]) -> crate::vec::Vec<u8> {
        let mut v = s.to_vec();
        make_ascii_lowercase(&mut v);
        v
    }

    pub fn to_ascii_uppercase(s: &[u8]) -> crate::vec::Vec<u8> {
        let mut v = s.to_vec();
        make_ascii_uppercase(&mut v);
        v
    }

    pub unsafe fn as_chunks_unchecked<const N: usize, T>(s: &[T]) -> &[[T; N]] {
        unsafe { from_raw_parts(s.as_ptr() as *const [T; N], s.len() / N) }
    }

    pub unsafe fn as_chunks_unchecked_mut<const N: usize, T>(s: &mut [T]) -> &mut [[T; N]] {
        let n = s.len() / N;
        unsafe { from_raw_parts_mut(s.as_mut_ptr() as *mut [T; N], n) }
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

    pub trait Concat<Item: ?Sized> {
        type Output;
        fn concat(slice: &Self) -> Self::Output;
    }

    pub trait Join<Separator> {
        type Output;
        fn join(slice: &Self, sep: Separator) -> Self::Output;
    }

    pub fn concat<T, Item: ?Sized>(s: &[T]) -> <[T] as Concat<Item>>::Output
    where
        [T]: Concat<Item>,
    {
        <[T] as Concat<Item>>::concat(s)
    }

    pub fn join<T, Separator>(s: &[T], sep: Separator) -> <[T] as Join<Separator>>::Output
    where
        [T]: Join<Separator>,
    {
        <[T] as Join<Separator>>::join(s, sep)
    }

    pub fn connect<T, Separator>(s: &[T], sep: Separator) -> <[T] as Join<Separator>>::Output
    where
        [T]: Join<Separator>,
    {
        <[T] as Join<Separator>>::join(s, sep)
    }

    /// The elements of all parts, with `sep` between two parts.
    fn __join_slices<T: Clone, V: Borrow<[T]>>(parts: &[V], sep: &[T]) -> Vec<T> {
        let mut len = sep.len() * parts.len().saturating_sub(1);
        for part in parts {
            let part: &[T] = part.borrow();
            len += part.len();
        }
        let mut all = Vec::with_capacity(len);
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                all.extend_from_slice(sep);
            }
            all.extend_from_slice(part.borrow());
        }
        all
    }

    impl<T: Clone, V: Borrow<[T]>> Concat<T> for [V] {
        type Output = Vec<T>;
        fn concat(slice: &[V]) -> Vec<T> { __join_slices(slice, &[]) }
    }
    impl<T: Clone, V: Borrow<[T]>> Join<&T> for [V] {
        type Output = Vec<T>;
        fn join(slice: &[V], sep: &T) -> Vec<T> { __join_slices(slice, from_ref(sep)) }
    }
    impl<T: Clone, V: Borrow<[T]>> Join<&[T]> for [V] {
        type Output = Vec<T>;
        fn join(slice: &[V], sep: &[T]) -> Vec<T> { __join_slices(slice, sep) }
    }

    impl<S: Borrow<str>> Concat<str> for [S] {
        type Output = String;
        fn concat(slice: &[S]) -> String { <[S] as Join<&str>>::join(slice, "") }
    }
    impl<S: Borrow<str>> Join<&str> for [S] {
        type Output = String;
        fn join(slice: &[S], sep: &str) -> String {
            let mut all = String::new();
            for (i, part) in slice.iter().enumerate() {
                if i > 0 {
                    all.push_str(sep);
                }
                all.push_str(part.borrow());
            }
            all
        }
    }
    impl<S: Borrow<crate::ffi::OsStr>> Join<&crate::ffi::OsStr> for [S] {
        type Output = crate::ffi::OsString;
        fn join(slice: &[S], sep: &crate::ffi::OsStr) -> crate::ffi::OsString {
            let mut all = crate::ffi::OsString::new();
            for (i, part) in slice.iter().enumerate() {
                if i > 0 {
                    all.push(sep);
                }
                let part: &crate::ffi::OsStr = part.borrow();
                all.push(part);
            }
            all
        }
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
        assert!(
            dst.len() == src.len(),
            "copy_from_slice: source slice length ({}) does not match destination slice length ({})",
            src.len(),
            dst.len(),
        );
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
        let crate::ops::Range { start, end } = range(src, ..len);
        let count = end - start;
        assert!(dest <= len - count, "dest is out of bounds");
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

    /// The bounds of `range` in a sequence whose length is `bounds.end`.
    pub fn range<R: crate::ops::RangeBounds<usize>>(
        range: R,
        bounds: crate::ops::RangeTo<usize>,
    ) -> crate::ops::Range<usize> {
        let len = bounds.end;
        let start: usize = match range.start_bound() {
            crate::ops::Bound::Included(n) => *n,
            crate::ops::Bound::Excluded(n) => {
                (*n).checked_add(1).expect("attempted to index slice from after maximum usize")
            }
            crate::ops::Bound::Unbounded => 0,
        };
        let end: usize = match range.end_bound() {
            crate::ops::Bound::Included(n) => {
                (*n).checked_add(1).expect("attempted to index slice up to maximum usize")
            }
            crate::ops::Bound::Excluded(n) => *n,
            crate::ops::Bound::Unbounded => len,
        };
        assert!(start <= end, "slice index starts at {start} but ends at {end}");
        assert!(end <= len, "range end index {end} out of range for slice of length {len}");
        start..end
    }

    pub fn split_at<T>(s: &[T], mid: usize) -> (&[T], &[T]) {
        assert!(mid <= s.len(), "mid > len");
        let ptr = s.as_ptr();
        unsafe { (from_raw_parts(ptr, mid), from_raw_parts(ptr.add(mid), s.len() - mid)) }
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
        assert!(size != 0, "window size must be non-zero");
        Windows { v: s, size }
    }

    #[cfg(not(badc_next))]
    pub fn swap_with_slice<T>(s: &mut [T], other: &mut [T]) {
        assert!(s.len() == other.len(), "destination and source slices have different lengths");
        for i in 0..s.len() {
            crate::mem::swap(&mut s[i], &mut other[i]);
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

    pub fn binary_search_by_key<T, K: crate::cmp::Ord, F: FnMut(&T) -> K>(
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

    #[cfg(not(badc_next))]
    pub use self::__range_index::{__index_bounds, __index_bounds_mut};
    #[cfg(not(badc_next))]
    mod __range_index {
    use super::*;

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
    }

    pub struct SliceSplit<T, P> {
        slice: &[T],
        pred: P,
        start: usize,
        end: usize,
        done: bool,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceSplit<T, P> {
        type Item = &[T];
        fn next(&mut self) -> crate::option::Option<&[T]> {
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
    impl<T, P: FnMut(&T) -> bool> crate::iter::DoubleEndedIterator for SliceSplit<T, P> {
        fn next_back(&mut self) -> crate::option::Option<&[T]> {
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
    pub fn split<T, P: FnMut(&T) -> bool>(s: &[T], pred: P) -> SliceSplit<T, P> {
        let n = s.len();
        SliceSplit { slice: s, pred, start: 0, end: n, done: false }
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
    pub struct SliceSplitInclusiveMut<T, P> {
        ptr: *mut T,
        len: usize,
        pred: P,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceSplitInclusiveMut<T, P> {
        type Item = &mut [T];
        fn next(&mut self) -> crate::option::Option<&mut [T]> {
            if self.len == 0 {
                return crate::option::Option::None;
            }
            let mut n: usize = 0;
            while n < self.len {
                let elem = unsafe { &*self.ptr.add(n) };
                n += 1;
                if (self.pred)(elem) {
                    break;
                }
            }
            let head = unsafe { from_raw_parts_mut(self.ptr, n) };
            self.ptr = unsafe { self.ptr.add(n) };
            self.len -= n;
            crate::option::Option::Some(head)
        }
    }
    pub fn split_inclusive_mut<T, P: FnMut(&T) -> bool>(s: &mut [T], pred: P) -> SliceSplitInclusiveMut<T, P> {
        let len = s.len();
        SliceSplitInclusiveMut { ptr: s.as_mut_ptr(), len, pred }
    }
    pub struct SliceRSplitMut<T, P> {
        ptr: *mut T,
        len: usize,
        pred: P,
        done: bool,
    }
    impl<T, P: FnMut(&T) -> bool> crate::iter::Iterator for SliceRSplitMut<T, P> {
        type Item = &mut [T];
        fn next(&mut self) -> crate::option::Option<&mut [T]> {
            if self.done {
                return crate::option::Option::None;
            }
            let end = self.len;
            let mut lo = end;
            while lo > 0 {
                let elem = unsafe { &*self.ptr.add(lo - 1) };
                if (self.pred)(elem) {
                    self.len = lo - 1;
                    return crate::option::Option::Some(unsafe { from_raw_parts_mut(self.ptr.add(lo), end - lo) });
                }
                lo -= 1;
            }
            self.done = true;
            crate::option::Option::Some(unsafe { from_raw_parts_mut(self.ptr, end) })
        }
    }
    pub fn rsplit_mut<T, P: FnMut(&T) -> bool>(s: &mut [T], pred: P) -> SliceRSplitMut<T, P> {
        let len = s.len();
        SliceRSplitMut { ptr: s.as_mut_ptr(), len, pred, done: false }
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

    #[cfg(badc_next)]
    pub use crate::__index::SliceIndex;
    #[cfg(not(badc_next))]
    pub use self::__slice_index::SliceIndex;
    #[cfg(not(badc_next))]
    mod __slice_index {
    use super::*;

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

    /// The `start..end` form of a pair of bounds; `None` when it overflows.
    fn __bound_pair(b: (crate::ops::Bound<usize>, crate::ops::Bound<usize>), len: usize) -> Option<(usize, usize)> {
        let start = match b.0 {
            crate::ops::Bound::Included(n) => n,
            crate::ops::Bound::Excluded(n) => n.checked_add(1)?,
            crate::ops::Bound::Unbounded => 0,
        };
        let end = match b.1 {
            crate::ops::Bound::Included(n) => n.checked_add(1)?,
            crate::ops::Bound::Excluded(n) => n,
            crate::ops::Bound::Unbounded => len,
        };
        Option::Some((start, end))
    }

    fn __inclusive_pair(r: crate::ops::RangeInclusive<usize>) -> Option<(usize, usize)> {
        let end = r.end.checked_add(1)?;
        Option::Some((if r.exhausted { end } else { r.start }, end))
    }

    /// Implements the index for a range type through its `start..end` form.
    macro_rules! __range_index {
        ($($range:ty, $r:ident, $len:ident => $pair:expr;)*) => { $(
            __range_index!(@for [T], [T], |_s, _i| true; $range, $r, $len => $pair; T);
            __range_index!(@for str, str, crate::str::is_char_boundary; $range, $r, $len => $pair;);
        )* };
        (@for $seq:ty, $out:ty, $splits:expr; $range:ty, $r:ident, $len:ident => $pair:expr; $($t:ident)?) => {
            impl<$($t)?> SliceIndex<$seq> for $range {
                type Output = $out;
                fn get(self, slice: &$seq) -> Option<&$out> {
                    let ($r, $len) = (self, slice.len());
                    let (start, end): (usize, usize) = $pair?;
                    if start <= end && end <= slice.len() && $splits(slice, start) && $splits(slice, end) {
                        Option::Some(&slice[start..end])
                    } else {
                        Option::None
                    }
                }
                fn get_mut(self, slice: &mut $seq) -> Option<&mut $out> {
                    let ($r, $len) = (self, slice.len());
                    let (start, end): (usize, usize) = $pair?;
                    if start <= end && end <= slice.len() && $splits(slice, start) && $splits(slice, end) {
                        Option::Some(&mut slice[start..end])
                    } else {
                        Option::None
                    }
                }
                unsafe fn get_unchecked(self, slice: *const $seq) -> *const $out {
                    unsafe { SliceIndex::<$seq>::index(self, &*slice) as *const $out }
                }
                unsafe fn get_unchecked_mut(self, slice: *mut $seq) -> *mut $out {
                    unsafe { SliceIndex::<$seq>::index_mut(self, &mut *slice) as *mut $out }
                }
                fn index(self, slice: &$seq) -> &$out {
                    let ($r, $len) = (self, slice.len());
                    let (start, end): (usize, usize) = $pair.expect("range bound overflows usize");
                    &slice[start..end]
                }
                fn index_mut(self, slice: &mut $seq) -> &mut $out {
                    let ($r, $len) = (self, slice.len());
                    let (start, end): (usize, usize) = $pair.expect("range bound overflows usize");
                    &mut slice[start..end]
                }
            }
        };
    }
    __range_index! {
        crate::ops::Range<usize>, r, _len => Option::Some((r.start, r.end));
        crate::ops::RangeFrom<usize>, r, len => Option::Some((r.start, len));
        crate::ops::RangeTo<usize>, r, _len => Option::Some((0, r.end));
        crate::ops::RangeFull, _r, len => Option::Some((0, len));
        crate::ops::RangeInclusive<usize>, r, _len => __inclusive_pair(r);
        crate::ops::RangeToInclusive<usize>, r, _len => __inclusive_pair(0..=r.end);
        (crate::ops::Bound<usize>, crate::ops::Bound<usize>), r, len => __bound_pair(r, len);
    }
    }

    #[cfg(not(badc_next))]
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct Utf8Chunk {
        valid: &str,
        invalid: &[u8],
    }

    #[cfg(not(badc_next))]
    impl Utf8Chunk {
        pub fn valid(&self) -> &str { self.valid }
        pub fn invalid(&self) -> &[u8] { self.invalid }
    }

    #[cfg(not(badc_next))]
    #[derive(Clone, Debug)]
    pub struct Utf8Chunks {
        source: &[u8],
    }

    #[cfg(not(badc_next))]
    impl Utf8Chunks {
        pub fn source(&self) -> &[u8] { self.source }
    }

    #[cfg(not(badc_next))]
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

    #[cfg(not(badc_next))]
    pub fn utf8_chunks(s: &[u8]) -> Utf8Chunks {
        Utf8Chunks { source: s }
    }
    #[cfg(badc_next)]
    pub fn utf8_chunks(s: &[u8]) -> crate::str::Utf8Chunks<'_> {
        crate::str::Utf8Chunks::__new(s)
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

