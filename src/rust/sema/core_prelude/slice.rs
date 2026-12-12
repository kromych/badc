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

    pub struct SliceIterMut<T> {
        pub data: &mut [T],
        pub idx: usize,
        pub end: usize,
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
        let buf = unsafe { crate::alloc::malloc(n * elem_sz) } as *mut T;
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
        unsafe { crate::alloc::free(buf as *mut u8); }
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
        let buf = unsafe { crate::alloc::malloc(n * elem_sz) } as *mut T;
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
            crate::alloc::free(buf as *mut u8);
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

    pub struct SliceRSplit<T, P> {
        slice: &[T],
        pred: P,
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
            while i > 0 {
                i -= 1;
                if (self.pred)(&self.slice[i]) {
                    self.end = i;
                    return crate::option::Option::Some(&self.slice[i + 1..hi]);
                }
            }
            self.done = true;
            crate::option::Option::Some(&self.slice[..hi])
        }
    }
    pub fn rsplit<T, P: FnMut(&T) -> bool>(s: &[T], pred: P) -> SliceRSplit<T, P> {
        let n = s.len();
        SliceRSplit { slice: s, pred, end: n, done: false }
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
}

