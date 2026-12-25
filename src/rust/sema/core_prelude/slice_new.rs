
/// Slices. The functions whose first parameter is a slice are its methods.
#[cfg(badc_next)]
pub mod slice {
    use crate::__slice_sort as sort;
    use crate::borrow::Borrow;
    use crate::cmp::Ordering::{self, Equal, Greater, Less};
    use crate::mem::{self, MaybeUninit};
    use crate::ops::{OneSidedRange, OneSidedRangeBound, Range, RangeBounds, RangeInclusive};
    use crate::ptr;
    use crate::string::String;
    use crate::vec::Vec;

    pub use crate::__index::{SliceIndex, range, try_range};
    pub use crate::__slice_iter::{
        ArrayWindows, ChunkBy, ChunkByMut, Chunks, ChunksExact, ChunksExactMut, ChunksMut,
        EscapeAscii, Iter, IterMut, RChunks, RChunksExact, RChunksExactMut, RChunksMut, RSplit,
        RSplitMut, RSplitN, RSplitNMut, Split, SplitInclusive, SplitInclusiveMut, SplitMut, SplitN,
        SplitNMut, Windows,
    };

    #[rustc_intrinsic = "slice_from_raw_parts"]
    pub const unsafe fn from_raw_parts<'a, T>(data: *const T, len: usize) -> &'a [T];

    #[rustc_intrinsic = "slice_from_raw_parts"]
    pub const unsafe fn from_raw_parts_mut<'a, T>(data: *mut T, len: usize) -> &'a mut [T];

    #[rustc_intrinsic = "slice_len"]
    pub const fn len<T>(s: &[T]) -> usize;

    #[rustc_intrinsic = "slice_ptr"]
    pub const fn as_ptr<T>(s: &[T]) -> *const T;

    #[rustc_intrinsic = "slice_ptr"]
    pub const fn as_mut_ptr<T>(s: &mut [T]) -> *mut T;

    #[inline]
    pub const fn from_ref<T>(s: &T) -> &[T] {
        unsafe { from_raw_parts(s, 1) }
    }

    #[inline]
    pub const fn from_mut<T>(s: &mut T) -> &mut [T] {
        unsafe { from_raw_parts_mut(s, 1) }
    }

    // Access to elements.

    #[inline]
    pub const fn is_empty<T>(s: &[T]) -> bool {
        s.len() == 0
    }

    #[inline]
    pub const fn first<T>(s: &[T]) -> Option<&T> {
        if let [first, ..] = s { Some(first) } else { None }
    }

    #[inline]
    pub const fn first_mut<T>(s: &mut [T]) -> Option<&mut T> {
        if let [first, ..] = s { Some(first) } else { None }
    }

    #[inline]
    pub const fn last<T>(s: &[T]) -> Option<&T> {
        if let [.., last] = s { Some(last) } else { None }
    }

    #[inline]
    pub const fn last_mut<T>(s: &mut [T]) -> Option<&mut T> {
        if let [.., last] = s { Some(last) } else { None }
    }

    #[inline]
    pub const fn split_first<T>(s: &[T]) -> Option<(&T, &[T])> {
        if let [first, rest @ ..] = s { Some((first, rest)) } else { None }
    }

    #[inline]
    pub const fn split_first_mut<T>(s: &mut [T]) -> Option<(&mut T, &mut [T])> {
        if let [first, rest @ ..] = s { Some((first, rest)) } else { None }
    }

    #[inline]
    pub const fn split_last<T>(s: &[T]) -> Option<(&T, &[T])> {
        if let [rest @ .., last] = s { Some((last, rest)) } else { None }
    }

    #[inline]
    pub const fn split_last_mut<T>(s: &mut [T]) -> Option<(&mut T, &mut [T])> {
        if let [rest @ .., last] = s { Some((last, rest)) } else { None }
    }

    #[inline]
    pub const fn get<T, I: SliceIndex<[T]>>(s: &[T], index: I) -> Option<&I::Output> {
        index.get(s)
    }

    #[inline]
    pub const fn get_mut<T, I: SliceIndex<[T]>>(s: &mut [T], index: I) -> Option<&mut I::Output> {
        index.get_mut(s)
    }

    #[inline]
    pub const unsafe fn get_unchecked<T, I: SliceIndex<[T]>>(s: &[T], index: I) -> &I::Output {
        unsafe { &*index.get_unchecked(s) }
    }

    #[inline]
    pub const unsafe fn get_unchecked_mut<T, I: SliceIndex<[T]>>(
        s: &mut [T],
        index: I,
    ) -> &mut I::Output {
        unsafe { &mut *index.get_unchecked_mut(s) }
    }

    #[inline]
    pub const fn as_ptr_range<T>(s: &[T]) -> Range<*const T> {
        let start = s.as_ptr();
        start..unsafe { start.add(s.len()) }
    }

    #[inline]
    pub const fn as_mut_ptr_range<T>(s: &mut [T]) -> Range<*mut T> {
        let start = s.as_mut_ptr();
        start..unsafe { start.add(s.len()) }
    }

    // Slices as arrays.

    #[inline]
    pub const fn as_array<T, const N: usize>(s: &[T]) -> Option<&[T; N]> {
        if s.len() == N { Some(unsafe { &*s.as_ptr().cast::<[T; N]>() }) } else { None }
    }

    #[inline]
    pub const fn as_mut_array<T, const N: usize>(s: &mut [T]) -> Option<&mut [T; N]> {
        if s.len() == N { Some(unsafe { &mut *s.as_mut_ptr().cast::<[T; N]>() }) } else { None }
    }

    #[inline]
    pub const fn first_chunk<T, const N: usize>(s: &[T]) -> Option<&[T; N]> {
        if let Some((first, _)) = s.split_first_chunk() { Some(first) } else { None }
    }

    #[inline]
    pub const fn first_chunk_mut<T, const N: usize>(s: &mut [T]) -> Option<&mut [T; N]> {
        if let Some((first, _)) = s.split_first_chunk_mut() { Some(first) } else { None }
    }

    #[inline]
    pub const fn last_chunk<T, const N: usize>(s: &[T]) -> Option<&[T; N]> {
        if let Some((_, last)) = s.split_last_chunk() { Some(last) } else { None }
    }

    #[inline]
    pub const fn last_chunk_mut<T, const N: usize>(s: &mut [T]) -> Option<&mut [T; N]> {
        if let Some((_, last)) = s.split_last_chunk_mut() { Some(last) } else { None }
    }

    #[inline]
    pub const fn split_first_chunk<T, const N: usize>(s: &[T]) -> Option<(&[T; N], &[T])> {
        let Some((first, rest)) = s.split_at_checked(N) else { return None };
        Some((unsafe { &*first.as_ptr().cast::<[T; N]>() }, rest))
    }

    #[inline]
    pub const fn split_first_chunk_mut<T, const N: usize>(
        s: &mut [T],
    ) -> Option<(&mut [T; N], &mut [T])> {
        let Some((first, rest)) = s.split_at_mut_checked(N) else { return None };
        Some((unsafe { &mut *first.as_mut_ptr().cast::<[T; N]>() }, rest))
    }

    #[inline]
    pub const fn split_last_chunk<T, const N: usize>(s: &[T]) -> Option<(&[T], &[T; N])> {
        let Some(mid) = s.len().checked_sub(N) else { return None };
        let (rest, last) = s.split_at(mid);
        Some((rest, unsafe { &*last.as_ptr().cast::<[T; N]>() }))
    }

    #[inline]
    pub const fn split_last_chunk_mut<T, const N: usize>(
        s: &mut [T],
    ) -> Option<(&mut [T], &mut [T; N])> {
        let Some(mid) = s.len().checked_sub(N) else { return None };
        let (rest, last) = s.split_at_mut(mid);
        Some((rest, unsafe { &mut *last.as_mut_ptr().cast::<[T; N]>() }))
    }

    #[inline]
    pub const unsafe fn as_chunks_unchecked<T, const N: usize>(s: &[T]) -> &[[T; N]] {
        unsafe { from_raw_parts(s.as_ptr().cast(), s.len() / N) }
    }

    #[inline]
    pub const unsafe fn as_chunks_unchecked_mut<T, const N: usize>(s: &mut [T]) -> &mut [[T; N]] {
        unsafe { from_raw_parts_mut(s.as_mut_ptr().cast(), s.len() / N) }
    }

    #[inline]
    #[track_caller]
    pub const fn as_chunks<T, const N: usize>(s: &[T]) -> (&[[T; N]], &[T]) {
        assert!(N != 0, "chunk size must be non-zero");
        let (chunks, rest) = s.split_at(s.len() - s.len() % N);
        (unsafe { chunks.as_chunks_unchecked() }, rest)
    }

    #[inline]
    #[track_caller]
    pub const fn as_chunks_mut<T, const N: usize>(s: &mut [T]) -> (&mut [[T; N]], &mut [T]) {
        assert!(N != 0, "chunk size must be non-zero");
        let (chunks, rest) = s.split_at_mut(s.len() - s.len() % N);
        (unsafe { chunks.as_chunks_unchecked_mut() }, rest)
    }

    #[inline]
    #[track_caller]
    pub const fn as_rchunks<T, const N: usize>(s: &[T]) -> (&[T], &[[T; N]]) {
        assert!(N != 0, "chunk size must be non-zero");
        let (rest, chunks) = s.split_at(s.len() % N);
        (rest, unsafe { chunks.as_chunks_unchecked() })
    }

    #[inline]
    #[track_caller]
    pub const fn as_rchunks_mut<T, const N: usize>(s: &mut [T]) -> (&mut [T], &mut [[T; N]]) {
        assert!(N != 0, "chunk size must be non-zero");
        let (rest, chunks) = s.split_at_mut(s.len() % N);
        (rest, unsafe { chunks.as_chunks_unchecked_mut() })
    }

    const fn flat_len<T, const N: usize>(arrays: usize) -> usize {
        match arrays.checked_mul(N) {
            Some(len) => len,
            None => panic!("slice len overflow"),
        }
    }

    pub const fn as_flattened<T, const N: usize>(s: &[[T; N]]) -> &[T] {
        unsafe { from_raw_parts(s.as_ptr().cast(), flat_len::<T, N>(s.len())) }
    }

    pub const fn as_flattened_mut<T, const N: usize>(s: &mut [[T; N]]) -> &mut [T] {
        unsafe { from_raw_parts_mut(s.as_mut_ptr().cast(), flat_len::<T, N>(s.len())) }
    }

    // Splitting.

    #[inline]
    #[track_caller]
    pub const fn split_at<T>(s: &[T], mid: usize) -> (&[T], &[T]) {
        match s.split_at_checked(mid) {
            Some(parts) => parts,
            None => panic!("mid > len"),
        }
    }

    #[inline]
    #[track_caller]
    pub const fn split_at_mut<T>(s: &mut [T], mid: usize) -> (&mut [T], &mut [T]) {
        match s.split_at_mut_checked(mid) {
            Some(parts) => parts,
            None => panic!("mid > len"),
        }
    }

    #[inline]
    pub const fn split_at_checked<T>(s: &[T], mid: usize) -> Option<(&[T], &[T])> {
        if mid <= s.len() { Some(unsafe { s.split_at_unchecked(mid) }) } else { None }
    }

    #[inline]
    pub const fn split_at_mut_checked<T>(
        s: &mut [T],
        mid: usize,
    ) -> Option<(&mut [T], &mut [T])> {
        if mid <= s.len() { Some(unsafe { s.split_at_mut_unchecked(mid) }) } else { None }
    }

    #[inline]
    pub const unsafe fn split_at_unchecked<T>(s: &[T], mid: usize) -> (&[T], &[T]) {
        let (len, start) = (s.len(), s.as_ptr());
        unsafe { (from_raw_parts(start, mid), from_raw_parts(start.add(mid), len - mid)) }
    }

    #[inline]
    pub const unsafe fn split_at_mut_unchecked<T>(
        s: &mut [T],
        mid: usize,
    ) -> (&mut [T], &mut [T]) {
        let (len, start) = (s.len(), s.as_mut_ptr());
        unsafe { (from_raw_parts_mut(start, mid), from_raw_parts_mut(start.add(mid), len - mid)) }
    }

    /// Where a range with one end splits, and whether it selects the front.
    fn split_point(range: impl OneSidedRange<usize>) -> Option<(usize, bool)> {
        Some(match range.bound() {
            (OneSidedRangeBound::StartInclusive, start) => (start, false),
            (OneSidedRangeBound::End, end) => (end, true),
            (OneSidedRangeBound::EndInclusive, last) => (last.checked_add(1)?, true),
        })
    }

    pub fn split_off<'a, T, R: OneSidedRange<usize>>(s: &mut &'a [T], range: R) -> Option<&'a [T]> {
        let (mid, is_front) = split_point(range)?;
        let (front, back) = s.split_at_checked(mid)?;
        let (taken, rest) = if is_front { (front, back) } else { (back, front) };
        *s = rest;
        Some(taken)
    }

    pub fn split_off_mut<'a, T, R: OneSidedRange<usize>>(
        s: &mut &'a mut [T],
        range: R,
    ) -> Option<&'a mut [T]> {
        let (mid, is_front) = split_point(range)?;
        if mid > s.len() {
            return None;
        }
        let (front, back) = mem::take(s).split_at_mut(mid);
        let (taken, rest) = if is_front { (front, back) } else { (back, front) };
        *s = rest;
        Some(taken)
    }

    #[inline]
    pub const fn split_off_first<'a, T>(s: &mut &'a [T]) -> Option<&'a T> {
        let Some((first, rest)) = s.split_first() else { return None };
        *s = rest;
        Some(first)
    }

    #[inline]
    pub const fn split_off_first_mut<'a, T>(s: &mut &'a mut [T]) -> Option<&'a mut T> {
        let Some((first, rest)) = mem::replace(s, &mut []).split_first_mut() else { return None };
        *s = rest;
        Some(first)
    }

    #[inline]
    pub const fn split_off_last<'a, T>(s: &mut &'a [T]) -> Option<&'a T> {
        let Some((last, rest)) = s.split_last() else { return None };
        *s = rest;
        Some(last)
    }

    #[inline]
    pub const fn split_off_last_mut<'a, T>(s: &mut &'a mut [T]) -> Option<&'a mut T> {
        let Some((last, rest)) = mem::replace(s, &mut []).split_last_mut() else { return None };
        *s = rest;
        Some(last)
    }

    // Iteration.

    #[inline]
    pub const fn iter<T>(s: &[T]) -> Iter<'_, T> {
        Iter::new(s)
    }

    #[inline]
    pub const fn iter_mut<T>(s: &mut [T]) -> IterMut<'_, T> {
        IterMut::new(s)
    }

    #[track_caller]
    pub const fn windows<T>(s: &[T], size: usize) -> Windows<'_, T> {
        Windows::new(s, crate::num::NonZero::new(size).expect("window size must be non-zero"))
    }

    #[track_caller]
    pub const fn array_windows<T, const N: usize>(s: &[T]) -> ArrayWindows<'_, T, N> {
        assert!(N != 0, "window size must be non-zero");
        ArrayWindows::new(s)
    }

    macro_rules! chunks {
        ($($name:ident: $slice:ty => $chunks:ident<$lifetime:lifetime>;)*) => { $(
            #[track_caller]
            pub const fn $name<$lifetime, T>(
                s: $slice,
                chunk_size: usize,
            ) -> $chunks<$lifetime, T> {
                assert!(chunk_size != 0, "chunk size must be non-zero");
                $chunks::new(s, chunk_size)
            }
        )* };
    }
    chunks! {
        chunks: &'a [T] => Chunks<'a>;
        chunks_exact: &'a [T] => ChunksExact<'a>;
        chunks_mut: &'a mut [T] => ChunksMut<'a>;
        chunks_exact_mut: &'a mut [T] => ChunksExactMut<'a>;
        rchunks: &'a [T] => RChunks<'a>;
        rchunks_exact: &'a [T] => RChunksExact<'a>;
        rchunks_mut: &'a mut [T] => RChunksMut<'a>;
        rchunks_exact_mut: &'a mut [T] => RChunksExactMut<'a>;
    }

    pub const fn chunk_by<T, F: FnMut(&T, &T) -> bool>(s: &[T], pred: F) -> ChunkBy<'_, T, F> {
        ChunkBy::new(s, pred)
    }

    pub const fn chunk_by_mut<T, F: FnMut(&T, &T) -> bool>(
        s: &mut [T],
        pred: F,
    ) -> ChunkByMut<'_, T, F> {
        ChunkByMut::new(s, pred)
    }

    macro_rules! splits {
        ($($name:ident($slice:ty $(, $n:ident)?) => $split:ident<$lifetime:lifetime>;)*) => { $(
            #[inline]
            pub fn $name<$lifetime, T, F: FnMut(&T) -> bool>(
                s: $slice,
                $($n: usize,)?
                pred: F,
            ) -> $split<$lifetime, T, F> {
                $split::new(s, $($n,)? pred)
            }
        )* };
    }
    splits! {
        split(&'a [T]) => Split<'a>;
        split_mut(&'a mut [T]) => SplitMut<'a>;
        split_inclusive(&'a [T]) => SplitInclusive<'a>;
        split_inclusive_mut(&'a mut [T]) => SplitInclusiveMut<'a>;
        rsplit(&'a [T]) => RSplit<'a>;
        rsplit_mut(&'a mut [T]) => RSplitMut<'a>;
        splitn(&'a [T], n) => SplitN<'a>;
        splitn_mut(&'a mut [T], n) => SplitNMut<'a>;
        rsplitn(&'a [T], n) => RSplitN<'a>;
        rsplitn_mut(&'a mut [T], n) => RSplitNMut<'a>;
    }

    // Searching.

    #[inline]
    pub fn contains<T: PartialEq>(s: &[T], x: &T) -> bool {
        s.iter().any(|element| *element == *x)
    }

    pub fn starts_with<T: PartialEq>(s: &[T], needle: &[T]) -> bool {
        let n = needle.len();
        s.len() >= n && needle == &s[..n]
    }

    pub fn ends_with<T: PartialEq>(s: &[T], needle: &[T]) -> bool {
        let (m, n) = (s.len(), needle.len());
        m >= n && needle == &s[m - n..]
    }

    /// What can be compared with the start and the end of a slice.
    pub trait SlicePattern {
        type Item;
        fn as_slice(&self) -> &[Self::Item];
    }
    impl<T> SlicePattern for [T] {
        type Item = T;
        #[inline]
        fn as_slice(&self) -> &[T] {
            self
        }
    }
    impl<T, const N: usize> SlicePattern for [T; N] {
        type Item = T;
        #[inline]
        fn as_slice(&self) -> &[T] {
            self
        }
    }

    pub fn strip_prefix<'a, T: PartialEq, P: SlicePattern<Item = T> + ?Sized>(
        s: &'a [T],
        prefix: &P,
    ) -> Option<&'a [T]> {
        let prefix = prefix.as_slice();
        let (head, tail) = s.split_at_checked(prefix.len())?;
        if head == prefix { Some(tail) } else { None }
    }

    pub fn strip_suffix<'a, T: PartialEq, P: SlicePattern<Item = T> + ?Sized>(
        s: &'a [T],
        suffix: &P,
    ) -> Option<&'a [T]> {
        let suffix = suffix.as_slice();
        let (head, tail) = s.split_at(s.len().checked_sub(suffix.len())?);
        if tail == suffix { Some(head) } else { None }
    }

    pub fn strip_circumfix<'a, T, S, P>(s: &'a [T], prefix: &P, suffix: &S) -> Option<&'a [T]>
    where
        T: PartialEq,
        S: SlicePattern<Item = T> + ?Sized,
        P: SlicePattern<Item = T> + ?Sized,
    {
        strip_suffix(strip_prefix(s, prefix)?, suffix)
    }

    pub fn trim_prefix<'a, T: PartialEq, P: SlicePattern<Item = T> + ?Sized>(
        s: &'a [T],
        prefix: &P,
    ) -> &'a [T] {
        strip_prefix(s, prefix).unwrap_or(s)
    }

    pub fn trim_suffix<'a, T: PartialEq, P: SlicePattern<Item = T> + ?Sized>(
        s: &'a [T],
        suffix: &P,
    ) -> &'a [T] {
        strip_suffix(s, suffix).unwrap_or(s)
    }

    #[unstable(feature = "slice_split_once")]
    pub fn split_once<T, F: FnMut(&T) -> bool>(s: &[T], pred: F) -> Option<(&[T], &[T])> {
        let at = s.iter().position(pred)?;
        Some((&s[..at], &s[at + 1..]))
    }

    #[unstable(feature = "slice_split_once")]
    pub fn rsplit_once<T, F: FnMut(&T) -> bool>(s: &[T], pred: F) -> Option<(&[T], &[T])> {
        let at = s.iter().rposition(pred)?;
        Some((&s[..at], &s[at + 1..]))
    }

    pub const fn binary_search<T: Ord>(s: &[T], x: &T) -> Result<usize, usize> {
        s.binary_search_by(|element| element.cmp(x))
    }

    pub const fn binary_search_by<'a, T, F>(s: &'a [T], mut f: F) -> Result<usize, usize>
    where
        F: FnMut(&'a T) -> Ordering,
    {
        // Which of several equal elements is found follows from the probes.
        let (mut base, mut size) = (0, s.len());
        if size == 0 {
            return Err(0);
        }
        while size > 1 {
            let half = size / 2;
            if f(unsafe { s.get_unchecked(base + half) }) != Greater {
                base += half;
            }
            size -= half;
        }
        match f(unsafe { s.get_unchecked(base) }) {
            Equal => Ok(base),
            Less => Err(base + 1),
            Greater => Err(base),
        }
    }

    pub const fn binary_search_by_key<'a, T, B: Ord, F>(s: &'a [T], b: &B, mut f: F) -> Result<usize, usize>
    where
        F: FnMut(&'a T) -> B,
    {
        s.binary_search_by(|element| f(element).cmp(b))
    }

    pub const fn partition_point<T, P: FnMut(&T) -> bool>(s: &[T], mut pred: P) -> usize {
        let order = |element: &T| if pred(element) { Less } else { Greater };
        s.binary_search_by(order).unwrap_or_else(|at| at)
    }

    pub fn is_sorted<T: PartialOrd>(s: &[T]) -> bool {
        s.array_windows().all(|[a, b]| a <= b)
    }

    pub fn is_sorted_by<'a, T, F: FnMut(&'a T, &'a T) -> bool>(s: &'a [T], mut compare: F) -> bool {
        s.array_windows().all(|[a, b]| compare(a, b))
    }

    pub fn is_sorted_by_key<'a, T, F: FnMut(&'a T) -> K, K: PartialOrd>(s: &'a [T], f: F) -> bool {
        s.iter().is_sorted_by_key(f)
    }

    /// The number of elements from the start of `s` to `address`.
    fn elements_before<T>(s: &[T], address: *const T) -> Option<usize> {
        let size = size_of::<T>();
        if size == 0 {
            panic!("elements are zero-sized");
        }
        let bytes = address.addr().wrapping_sub(s.as_ptr().addr());
        if bytes % size == 0 { Some(bytes / size) } else { None }
    }

    pub fn element_offset<T>(s: &[T], element: &T) -> Option<usize> {
        elements_before(s, element).filter(|at| *at < s.len())
    }

    pub fn subslice_range<T>(s: &[T], subslice: &[T]) -> Option<crate::range::Range<usize>> {
        let start = elements_before(s, subslice.as_ptr())?;
        let end = start.wrapping_add(subslice.len());
        if start <= s.len() && end <= s.len() {
            Some(crate::range::Range { start, end })
        } else {
            None
        }
    }

    // Moving elements.

    #[inline]
    #[track_caller]
    pub const fn swap<T>(s: &mut [T], a: usize, b: usize) {
        let (_, _) = (&s[a], &s[b]);
        let start = s.as_mut_ptr();
        unsafe { ptr::swap(start.add(a), start.add(b)) }
    }

    pub const fn reverse<T>(s: &mut [T]) {
        let (mut front, mut back) = (0, s.len());
        while front + 1 < back {
            back -= 1;
            s.swap(front, back);
            front += 1;
        }
    }

    pub const fn rotate_left<T>(s: &mut [T], mid: usize) {
        assert!(mid <= s.len(), "assertion failed: mid <= self.len()");
        rotate(s, mid);
    }

    pub const fn rotate_right<T>(s: &mut [T], k: usize) {
        assert!(k <= s.len(), "assertion failed: k <= self.len()");
        rotate(s, s.len() - k);
    }

    /// Moves the element at `mid` to the front.
    fn rotate<T>(s: &mut [T], mid: usize) {
        if size_of::<T>() == 0 || mid == 0 || mid == s.len() {
            return;
        }
        s[..mid].reverse();
        s[mid..].reverse();
        s.reverse();
    }

    pub fn fill<T: Clone>(s: &mut [T], value: T) {
        if let Some((last, rest)) = s.split_last_mut() {
            for element in rest {
                element.clone_from(&value);
            }
            *last = value;
        }
    }

    pub fn fill_with<T, F: FnMut() -> T>(s: &mut [T], mut f: F) {
        for element in s {
            *element = f();
        }
    }

    #[track_caller]
    pub const fn clone_from_slice<T: Clone>(s: &mut [T], src: &[T]) {
        if mem::__is_bitwise_clone::<T>() {
            return copy_elements(s, src);
        }
        assert!(s.len() == src.len(), "destination and source slices have different lengths");
        for (to, from) in s.iter_mut().zip(src) {
            to.clone_from(from);
        }
    }

    #[inline]
    #[track_caller]
    pub const fn copy_from_slice<T: Copy>(s: &mut [T], src: &[T]) {
        copy_elements(s, src);
    }

    /// Copies elements whose clones are copies.
    #[track_caller]
    fn copy_elements<T>(s: &mut [T], src: &[T]) {
        let (to, from) = (s.len(), src.len());
        if to != from {
            panic!(
                "copy_from_slice: source slice length ({from}) does not match destination slice length ({to})"
            );
        }
        unsafe { ptr::copy_nonoverlapping(src.as_ptr(), s.as_mut_ptr(), to) }
    }

    #[track_caller]
    pub fn copy_within<T: Copy, R: RangeBounds<usize>>(s: &mut [T], src: R, dest: usize) {
        let Range { start, end } = range(src, ..s.len());
        let count = end - start;
        assert!(dest <= s.len() - count, "dest is out of bounds");
        let first = s.as_mut_ptr();
        unsafe { ptr::copy(first.add(start), first.add(dest), count) }
    }

    #[track_caller]
    pub const fn swap_with_slice<T>(s: &mut [T], other: &mut [T]) {
        assert!(s.len() == other.len(), "destination and source slices have different lengths");
        // SAFETY: the slices are borrowed mutably, so they do not overlap.
        unsafe { ptr::swap_nonoverlapping(s.as_mut_ptr(), other.as_mut_ptr(), s.len()) }
    }

    #[unstable(feature = "slice_partition_dedup")]
    pub fn partition_dedup<T: PartialEq>(s: &mut [T]) -> (&mut [T], &mut [T]) {
        s.partition_dedup_by(|a, b| a == b)
    }

    #[unstable(feature = "slice_partition_dedup")]
    pub fn partition_dedup_by<T, F>(s: &mut [T], mut same_bucket: F) -> (&mut [T], &mut [T])
    where
        F: FnMut(&mut T, &mut T) -> bool,
    {
        let mut kept = crate::cmp::min(s.len(), 1);
        for at in kept..s.len() {
            let (before, rest) = s.split_at_mut(at);
            if !same_bucket(&mut rest[0], &mut before[kept - 1]) {
                s.swap(kept, at);
                kept += 1;
            }
        }
        s.split_at_mut(kept)
    }

    #[unstable(feature = "slice_partition_dedup")]
    pub fn partition_dedup_by_key<T, K, F>(s: &mut [T], mut key: F) -> (&mut [T], &mut [T])
    where
        F: FnMut(&mut T) -> K,
        K: PartialEq,
    {
        s.partition_dedup_by(|a, b| key(a) == key(b))
    }

    /// The numbers of `U` and of remaining `T` that `len` elements aligned for `U` consist of.
    fn regroup<T, U>(len: usize) -> (usize, usize) {
        let (t, u) = (size_of::<T>(), size_of::<U>());
        let (mut common, mut rest) = (t, u);
        while rest != 0 {
            (common, rest) = (rest, common % rest);
        }
        let group = u / common;
        (len / group * (t / common), len % group)
    }

    pub unsafe fn align_to<T, U>(s: &[T]) -> (&[T], &[U], &[T]) {
        let before = s.as_ptr().align_offset(align_of::<U>());
        if size_of::<T>() == 0 || size_of::<U>() == 0 || before > s.len() {
            return (s, &[], &[]);
        }
        let (left, rest) = s.split_at(before);
        let (count, after) = regroup::<T, U>(rest.len());
        let (middle, right) = rest.split_at(rest.len() - after);
        (left, unsafe { from_raw_parts(middle.as_ptr().cast(), count) }, right)
    }

    pub unsafe fn align_to_mut<T, U>(s: &mut [T]) -> (&mut [T], &mut [U], &mut [T]) {
        let before = s.as_ptr().align_offset(align_of::<U>());
        if size_of::<T>() == 0 || size_of::<U>() == 0 || before > s.len() {
            return (s, &mut [], &mut []);
        }
        let (left, rest) = s.split_at_mut(before);
        let (count, after) = regroup::<T, U>(rest.len());
        let (middle, right) = rest.split_at_mut(rest.len() - after);
        (left, unsafe { from_raw_parts_mut(middle.as_mut_ptr().cast(), count) }, right)
    }

    // Several mutable parts.

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum GetDisjointMutError {
        IndexOutOfBounds,
        OverlappingIndices,
    }

    impl crate::fmt::Display for GetDisjointMutError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(match self {
                GetDisjointMutError::IndexOutOfBounds => "an index is out of bounds",
                GetDisjointMutError::OverlappingIndices => "there were overlapping indices",
            })
        }
    }

    impl crate::error::Error for GetDisjointMutError {}

    pub unsafe trait GetDisjointMutIndex: Clone {
        fn is_in_bounds(&self, len: usize) -> bool;
        fn is_overlapping(&self, other: &Self) -> bool;
    }

    macro_rules! disjoint_indices {
        ($($index:ty: $a:ident $b:ident $len:ident => $is_in_bounds:expr, $overlap:expr;)*) => { $(
            unsafe impl GetDisjointMutIndex for $index {
                #[inline]
                fn is_in_bounds(&self, $len: usize) -> bool {
                    let $a = self;
                    $is_in_bounds
                }
                #[inline]
                fn is_overlapping(&self, $b: &Self) -> bool {
                    let $a = self;
                    $overlap
                }
            }
        )* };
    }
    disjoint_indices! {
        usize: a b len => *a < len, *a == *b;
        Range<usize>: a b len =>
            a.start <= a.end && a.end <= len, a.start < b.end && b.start < a.end;
        RangeInclusive<usize>: a b len =>
            a.start() <= a.end() && *a.end() < len, a.start() <= b.end() && b.start() <= a.end();
        crate::range::Range<usize>: a b len =>
            a.start <= a.end && a.end <= len, a.start < b.end && b.start < a.end;
        crate::range::RangeInclusive<usize>: a b len =>
            a.start <= a.last && a.last < len, a.start <= b.last && b.start <= a.last;
    }

    pub unsafe fn get_disjoint_unchecked_mut<T, I, const N: usize>(
        s: &mut [T],
        indices: [I; N],
    ) -> [&mut I::Output; N]
    where
        I: GetDisjointMutIndex + SliceIndex<[T]>,
    {
        let s: *mut [T] = s;
        indices.map(|index| unsafe { &mut *index.get_unchecked_mut(s) })
    }

    pub fn get_disjoint_mut<T, I, const N: usize>(
        s: &mut [T],
        indices: [I; N],
    ) -> Result<[&mut I::Output; N], GetDisjointMutError>
    where
        I: GetDisjointMutIndex + SliceIndex<[T]>,
    {
        for (i, index) in indices.iter().enumerate() {
            if !index.is_in_bounds(s.len()) {
                return Err(GetDisjointMutError::IndexOutOfBounds);
            }
            if indices[..i].iter().any(|other| index.is_overlapping(other)) {
                return Err(GetDisjointMutError::OverlappingIndices);
            }
        }
        Ok(unsafe { get_disjoint_unchecked_mut(s, indices) })
    }

    // Sorting.

    pub fn sort<T: Ord>(s: &mut [T]) {
        sort::stable(s, &mut T::lt);
    }

    pub fn sort_by<T, F: FnMut(&T, &T) -> Ordering>(s: &mut [T], mut compare: F) {
        sort::stable(s, &mut |a: &T, b: &T| compare(a, b) == Less);
    }

    pub fn sort_by_key<T, K: Ord, F: FnMut(&T) -> K>(s: &mut [T], mut f: F) {
        sort::stable(s, &mut |a: &T, b: &T| f(a).lt(&f(b)));
    }

    pub fn sort_by_cached_key<T, K: Ord, F: FnMut(&T) -> K>(s: &mut [T], f: F) {
        if s.len() < 2 {
            return;
        }
        let mut keys: Vec<(K, usize)> = s.iter().map(f).enumerate().map(|(i, k)| (k, i)).collect();
        keys.sort_unstable();
        for i in 0..s.len() {
            // The element has moved with the exchanges before.
            let mut from = keys[i].1;
            while from < i {
                from = keys[from].1;
            }
            keys[i].1 = from;
            s.swap(i, from);
        }
    }

    pub fn sort_unstable<T: Ord>(s: &mut [T]) {
        sort::unstable(s, &mut T::lt);
    }

    pub fn sort_unstable_by<T, F: FnMut(&T, &T) -> Ordering>(s: &mut [T], mut compare: F) {
        sort::unstable(s, &mut |a: &T, b: &T| compare(a, b) == Less);
    }

    pub fn sort_unstable_by_key<T, K: Ord, F: FnMut(&T) -> K>(s: &mut [T], mut f: F) {
        sort::unstable(s, &mut |a: &T, b: &T| f(a).lt(&f(b)));
    }

    pub fn select_nth_unstable<T: Ord>(
        s: &mut [T],
        index: usize,
    ) -> (&mut [T], &mut T, &mut [T]) {
        sort::select(s, index, &mut T::lt)
    }

    pub fn select_nth_unstable_by<T, F: FnMut(&T, &T) -> Ordering>(
        s: &mut [T],
        index: usize,
        mut compare: F,
    ) -> (&mut [T], &mut T, &mut [T]) {
        sort::select(s, index, &mut |a: &T, b: &T| compare(a, b) == Less)
    }

    pub fn select_nth_unstable_by_key<T, K: Ord, F: FnMut(&T) -> K>(
        s: &mut [T],
        index: usize,
        mut f: F,
    ) -> (&mut [T], &mut T, &mut [T]) {
        sort::select(s, index, &mut |a: &T, b: &T| f(a).lt(&f(b)))
    }

    // Owned copies.

    pub fn to_vec<T: Clone>(s: &[T]) -> Vec<T> {
        let mut all = Vec::with_capacity(s.len());
        if mem::__is_bitwise_clone::<T>() {
            unsafe {
                ptr::copy_nonoverlapping(s.as_ptr(), all.as_mut_ptr(), s.len());
                all.set_len(s.len());
            }
        } else {
            for element in s {
                all.push(element.clone());
            }
        }
        all
    }

    pub fn repeat<T: Copy>(s: &[T], n: usize) -> Vec<T> {
        let mut all = Vec::with_capacity(s.len().checked_mul(n).expect("capacity overflow"));
        for _ in 0..n {
            all.extend_from_slice(s);
        }
        all
    }

    pub trait Concat<Item: ?Sized> {
        type Output;
        #[unstable(feature = "slice_concat_trait")]
        fn concat(slice: &Self) -> Self::Output;
    }

    pub trait Join<Separator> {
        type Output;
        #[unstable(feature = "slice_concat_trait")]
        fn join(slice: &Self, sep: Separator) -> Self::Output;
    }

    pub fn concat<T, Item: ?Sized>(s: &[T]) -> <[T] as Concat<Item>>::Output
    where
        [T]: Concat<Item>,
    {
        Concat::concat(s)
    }

    pub fn join<T, Separator>(s: &[T], sep: Separator) -> <[T] as Join<Separator>>::Output
    where
        [T]: Join<Separator>,
    {
        Join::join(s, sep)
    }

    pub fn connect<T, Separator>(s: &[T], sep: Separator) -> <[T] as Join<Separator>>::Output
    where
        [T]: Join<Separator>,
    {
        Join::join(s, sep)
    }

    /// The length of parts with a separator between two of them.
    fn joined_len(parts: impl ExactSizeIterator<Item = usize>, separator: usize) -> usize {
        let separators = separator.checked_mul(parts.len().saturating_sub(1));
        parts
            .fold(separators, |sum, len| sum?.checked_add(len))
            .expect("attempt to join into collection with len > usize::MAX")
    }

    fn join_slices<T: Clone, V: Borrow<[T]>>(parts: &[V], separator: &[T]) -> Vec<T> {
        let lengths = parts.iter().map(|part| part.borrow().len());
        let mut all = Vec::with_capacity(joined_len(lengths, separator.len()));
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                all.extend_from_slice(separator);
            }
            all.extend_from_slice(part.borrow());
        }
        all
    }

    impl<T: Clone, V: Borrow<[T]>> Concat<T> for [V] {
        type Output = Vec<T>;
        fn concat(slice: &Self) -> Vec<T> {
            join_slices(slice, &[])
        }
    }
    impl<T: Clone, V: Borrow<[T]>> Join<&T> for [V] {
        type Output = Vec<T>;
        fn join(slice: &Self, sep: &T) -> Vec<T> {
            join_slices(slice, from_ref(sep))
        }
    }
    impl<T: Clone, V: Borrow<[T]>> Join<&[T]> for [V] {
        type Output = Vec<T>;
        fn join(slice: &Self, sep: &[T]) -> Vec<T> {
            join_slices(slice, sep)
        }
    }

    impl<S: Borrow<str>> Concat<str> for [S] {
        type Output = String;
        fn concat(slice: &Self) -> String {
            Join::join(slice, "")
        }
    }
    impl<S: Borrow<str>> Join<&str> for [S] {
        type Output = String;
        fn join(slice: &Self, sep: &str) -> String {
            let lengths = slice.iter().map(|part| part.borrow().len());
            let mut all = String::with_capacity(joined_len(lengths, sep.len()));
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
        fn join(slice: &Self, sep: &crate::ffi::OsStr) -> crate::ffi::OsString {
            let mut all = crate::ffi::OsString::new();
            for (i, part) in slice.iter().enumerate() {
                if i > 0 {
                    all.push(sep);
                }
                all.push::<&crate::ffi::OsStr>(part.borrow());
            }
            all
        }
    }

    // Slices of values that may be uninitialized.

    pub fn write_copy_of_slice<'a, T: Copy>(
        s: &'a mut [MaybeUninit<T>],
        src: &[T],
    ) -> &'a mut [T] {
        copy_elements(s, unsafe { from_raw_parts(src.as_ptr().cast(), src.len()) });
        unsafe { s.assume_init_mut() }
    }

    pub fn write_clone_of_slice<'a, T: Clone>(
        s: &'a mut [MaybeUninit<T>],
        src: &[T],
    ) -> &'a mut [T] {
        assert_eq!(s.len(), src.len(), "destination and source slices have different lengths");
        for (to, from) in s.iter_mut().zip(src) {
            to.write(from.clone());
        }
        unsafe { s.assume_init_mut() }
    }

    #[inline]
    pub unsafe fn assume_init_drop<T>(s: &mut [MaybeUninit<T>]) {
        unsafe { ptr::drop_in_place(s.assume_init_mut()) }
    }

    #[inline]
    pub const unsafe fn assume_init_ref<T>(s: &[MaybeUninit<T>]) -> &[T] {
        unsafe { from_raw_parts(s.as_ptr().cast(), s.len()) }
    }

    #[inline]
    pub const unsafe fn assume_init_mut<T>(s: &mut [MaybeUninit<T>]) -> &mut [T] {
        unsafe { from_raw_parts_mut(s.as_mut_ptr().cast(), s.len()) }
    }

    // Slices of bytes.

    pub const fn is_ascii(s: &[u8]) -> bool {
        let mut rest = s;
        while let [first, tail @ ..] = rest {
            if !first.is_ascii() {
                return false;
            }
            rest = tail;
        }
        true
    }

    pub const fn eq_ignore_ascii_case(s: &[u8], other: &[u8]) -> bool {
        let (mut a, mut b) = (s, other);
        while let ([x, a_rest @ ..], [y, b_rest @ ..]) = (a, b) {
            if !x.eq_ignore_ascii_case(y) {
                return false;
            }
            (a, b) = (a_rest, b_rest);
        }
        a.len() == b.len()
    }

    pub const fn make_ascii_uppercase(s: &mut [u8]) {
        let mut i = 0;
        while i < s.len() {
            s[i].make_ascii_uppercase();
            i += 1;
        }
    }

    pub const fn make_ascii_lowercase(s: &mut [u8]) {
        let mut i = 0;
        while i < s.len() {
            s[i].make_ascii_lowercase();
            i += 1;
        }
    }

    pub fn to_ascii_uppercase(s: &[u8]) -> Vec<u8> {
        let mut all = s.to_vec();
        all.make_ascii_uppercase();
        all
    }

    pub fn to_ascii_lowercase(s: &[u8]) -> Vec<u8> {
        let mut all = s.to_vec();
        all.make_ascii_lowercase();
        all
    }

    pub const fn trim_ascii_start(s: &[u8]) -> &[u8] {
        let mut rest = s;
        while let [first, tail @ ..] = rest {
            if !first.is_ascii_whitespace() {
                break;
            }
            rest = tail;
        }
        rest
    }

    pub const fn trim_ascii_end(s: &[u8]) -> &[u8] {
        let mut rest = s;
        while let [head @ .., last] = rest {
            if !last.is_ascii_whitespace() {
                break;
            }
            rest = head;
        }
        rest
    }

    pub const fn trim_ascii(s: &[u8]) -> &[u8] {
        s.trim_ascii_start().trim_ascii_end()
    }

    pub fn escape_ascii(s: &[u8]) -> EscapeAscii<'_> {
        EscapeAscii::new(s)
    }

    pub fn utf8_chunks(s: &[u8]) -> crate::str::Utf8Chunks<'_> {
        crate::str::Utf8Chunks::__new(s)
    }
}

/// Sorting. Whenever a comparison is called, the slice holds each of its elements exactly once,
/// so a comparison that panics loses and repeats nothing.
#[cfg(badc_next)]
mod __slice_sort {
    use crate::cmp;
    use crate::mem::MaybeUninit;
    use crate::ptr;
    use crate::vec::Vec;

    /// Up to this length elements are inserted one after the other.
    const SHORT: usize = 20;

    /// The number of elements at the start that are sorted, and whether each is less than the one
    /// before.
    fn run<T>(v: &[T], less: &mut impl FnMut(&T, &T) -> bool) -> (usize, bool) {
        if v.len() < 2 {
            return (v.len(), false);
        }
        let descends = less(&v[1], &v[0]);
        let mut n = 2;
        while n < v.len() && less(&v[n], &v[n - 1]) == descends {
            n += 1;
        }
        (n, descends)
    }

    /// Sorts `v`, whose first `sorted` elements are sorted.
    fn insert<T>(v: &mut [T], sorted: usize, less: &mut impl FnMut(&T, &T) -> bool) {
        for i in sorted..v.len() {
            let mut at = i;
            while at > 0 && less(&v[i], &v[at - 1]) {
                at -= 1;
            }
            // SAFETY: the element moves over those between the two places.
            unsafe {
                let place = v.as_mut_ptr().add(at);
                let element = ptr::read(&v[i]);
                ptr::copy(place, place.add(1), i - at);
                ptr::write(place, element);
            }
        }
    }

    pub fn stable<T>(v: &mut [T], less: &mut impl FnMut(&T, &T) -> bool) {
        if size_of::<T>() == 0 {
            return;
        }
        let (sorted, descends) = run(v, less);
        if descends {
            v[..sorted].reverse();
        }
        if sorted == v.len() {
            return;
        }
        if v.len() <= SHORT {
            return insert(v, sorted, less);
        }
        let mut buffer = Vec::with_capacity(v.len());
        merge_sort(v, buffer.spare_capacity_mut(), less);
    }

    fn merge_sort<T>(
        v: &mut [T],
        buffer: &mut [MaybeUninit<T>],
        less: &mut impl FnMut(&T, &T) -> bool,
    ) {
        if v.len() <= SHORT {
            return insert(v, 1, less);
        }
        let mid = v.len() / 2;
        merge_sort(&mut v[..mid], buffer, less);
        merge_sort(&mut v[mid..], buffer, less);
        if less(&v[mid], &v[mid - 1]) {
            merge(v, mid, buffer, less);
        }
    }

    /// Merges the sorted parts before and behind `mid` in the buffer, then copies them back.
    fn merge<T>(
        v: &mut [T],
        mid: usize,
        buffer: &mut [MaybeUninit<T>],
        less: &mut impl FnMut(&T, &T) -> bool,
    ) {
        let (mut a, mut b) = (0, mid);
        for place in &mut buffer[..v.len()] {
            let is_second = a == mid || (b < v.len() && less(&v[b], &v[a]));
            let next = if is_second { &mut b } else { &mut a };
            place.write(unsafe { ptr::read(&v[*next]) });
            *next += 1;
        }
        // SAFETY: the buffer holds each element once.
        unsafe { ptr::copy_nonoverlapping(buffer.as_ptr().cast::<T>(), v.as_mut_ptr(), v.len()) }
    }

    pub fn unstable<T>(v: &mut [T], less: &mut impl FnMut(&T, &T) -> bool) {
        if size_of::<T>() == 0 {
            return;
        }
        let (sorted, descends) = run(v, less);
        if sorted == v.len() {
            if descends {
                v.reverse();
            }
            return;
        }
        let limit = 2 * v.len().ilog2();
        quicksort(v, None, limit, less);
    }

    /// Sorts elements that are not less than `before`; after `limit` divisions by heapsort.
    fn quicksort<'a, T>(
        mut v: &'a mut [T],
        mut before: Option<&'a T>,
        mut limit: u32,
        less: &mut impl FnMut(&T, &T) -> bool,
    ) {
        while v.len() > SHORT {
            if limit == 0 {
                return heapsort(v, less);
            }
            limit -= 1;
            let pivot = pivot(v, less);
            let (mid, is_done) = divide(v, pivot, before, less);
            let (left, right) = v.split_at_mut(mid);
            let (middle, right) = right.split_first_mut().unwrap();
            if !is_done {
                quicksort(left, before, limit, less);
            }
            before = Some(middle);
            v = right;
        }
        insert(v, cmp::min(v.len(), 1), less);
    }

    /// Moves the elements less than the one at `pivot` before it. If it equals `before`, none is
    /// less: then the equal ones move there, and that part is done.
    fn divide<T>(
        v: &mut [T],
        pivot: usize,
        before: Option<&T>,
        less: &mut impl FnMut(&T, &T) -> bool,
    ) -> (usize, bool) {
        let is_least = before.is_some_and(|before| !less(before, &v[pivot]));
        v.swap(0, pivot);
        let mut mid = 0;
        for i in 1..v.len() {
            let is_left = if is_least { !less(&v[0], &v[i]) } else { less(&v[i], &v[0]) };
            if is_left {
                mid += 1;
                v.swap(mid, i);
            }
        }
        v.swap(0, mid);
        (mid, is_least)
    }

    /// The position of the median of three elements.
    fn median<T>(
        v: &[T],
        a: usize,
        b: usize,
        c: usize,
        less: &mut impl FnMut(&T, &T) -> bool,
    ) -> usize {
        let is_a_less = less(&v[a], &v[b]);
        if is_a_less != less(&v[a], &v[c]) {
            a
        } else if is_a_less == less(&v[b], &v[c]) {
            b
        } else {
            c
        }
    }

    fn pivot<T>(v: &[T], less: &mut impl FnMut(&T, &T) -> bool) -> usize {
        let step = v.len() / 9;
        let mut third = |at: usize| median(v, at, at + step, at + 2 * step, less);
        let (a, b, c) = (third(0), third(3 * step), third(6 * step));
        median(v, a, b, c, less)
    }

    fn heapsort<T>(v: &mut [T], less: &mut impl FnMut(&T, &T) -> bool) {
        let len = v.len();
        for i in (0..len + len / 2).rev() {
            // First the heap is built, then its greatest element goes to the end.
            let (mut node, end) = if i >= len {
                (i - len, len)
            } else {
                v.swap(0, i);
                (0, i)
            };
            loop {
                let mut child = 2 * node + 1;
                if child >= end {
                    break;
                }
                if child + 1 < end && less(&v[child], &v[child + 1]) {
                    child += 1;
                }
                if !less(&v[node], &v[child]) {
                    break;
                }
                v.swap(node, child);
                node = child;
            }
        }
    }

    pub fn select<'a, T>(
        v: &'a mut [T],
        index: usize,
        less: &mut impl FnMut(&T, &T) -> bool,
    ) -> (&'a mut [T], &'a mut T, &'a mut [T]) {
        let len = v.len();
        if index >= len {
            panic!("partition_at_index index {index} greater than length of slice {len}");
        }
        if size_of::<T>() != 0 {
            place(v, index, less);
        }
        let (left, right) = v.split_at_mut(index);
        let (middle, right) = right.split_first_mut().unwrap();
        (left, middle, right)
    }

    /// Moves the element there that sorting would. A division takes linear time; when many did not
    /// find it, the pivots are chosen so that each leaves at most seven tenths of the elements.
    fn place<T>(mut v: &mut [T], mut index: usize, less: &mut impl FnMut(&T, &T) -> bool) {
        let mut before = None;
        let mut limit = 16;
        while v.len() > SHORT {
            let pivot = if limit == 0 { median_of_medians(v, less) } else { pivot(v, less) };
            limit = u32::saturating_sub(limit, 1);
            let (mid, is_done) = divide(v, pivot, before, less);
            if index == mid || (is_done && index < mid) {
                return;
            }
            let (left, right) = v.split_at_mut(mid);
            if index < mid {
                v = left;
            } else {
                let (middle, right) = right.split_first_mut().unwrap();
                before = Some(&*middle);
                index -= mid + 1;
                v = right;
            }
        }
        insert(v, 1, less);
    }

    fn median_of_medians<T>(v: &mut [T], less: &mut impl FnMut(&T, &T) -> bool) -> usize {
        let groups = v.len() / 5;
        for i in 0..groups {
            insert(&mut v[5 * i..5 * i + 5], 1, less);
            v.swap(i, 5 * i + 2);
        }
        place(&mut v[..groups], groups / 2, less);
        groups / 2
    }
}

#[cfg(badc_next)]
mod __slice_iter {
    use crate::__iter_adapters::FlatMap;
    use crate::ascii::EscapeDefault;
    use crate::cmp;
    use crate::fmt::{self, Debug};
    use crate::iter::{
        DoubleEndedIterator, ExactSizeIterator, FusedIterator, IntoIterator, Iterator,
    };
    use crate::marker::PhantomData;
    use crate::mem;
    use crate::num::NonZero;
    use crate::ptr::NonNull;
    use crate::slice::{from_raw_parts, from_raw_parts_mut};

    type Hint = (usize, Option<usize>);

    /// The iterators over single elements.
    macro_rules! elements {
        ($($name:ident: $slice:ty => $item:ty, $as_ptr:ident, $at:ident => $element:expr;)*) => { $(
            pub struct $name<'a, T: 'a> {
                start: NonNull<T>,
                /// For elements without a size the address is that of `start` plus their number.
                end: *const T,
                lives: PhantomData<$item>,
            }

            impl<'a, T> $name<'a, T> {
                const HAS_SIZE: bool = size_of::<T>() != 0;

                #[inline]
                pub(crate) const fn new(slice: $slice) -> Self {
                    let len = slice.len();
                    // SAFETY: the pointer of a slice is not null, and the end is part of it.
                    unsafe {
                        let start = NonNull::new_unchecked(slice.$as_ptr() as *mut T);
                        let first = start.as_ptr() as *const T;
                        let end =
                            if Self::HAS_SIZE { first.add(len) } else { first.wrapping_byte_add(len) };
                        $name { start, end, lives: PhantomData }
                    }
                }

                #[inline(always)]
                fn left(&self) -> usize {
                    let start = self.start.as_ptr() as *const T;
                    if Self::HAS_SIZE {
                        unsafe { self.end.offset_from_unsigned(start) }
                    } else {
                        self.end.addr().wrapping_sub(start.addr())
                    }
                }

                /// Gives the first element's address and moves the start by `n` elements.
                #[inline(always)]
                unsafe fn front(&mut self, n: usize) -> *mut T {
                    let first = self.start.as_ptr();
                    if Self::HAS_SIZE {
                        self.start = unsafe { NonNull::new_unchecked(first.add(n)) };
                    } else {
                        self.end = self.end.wrapping_byte_sub(n);
                    }
                    first
                }

                /// Moves the end by `n` elements and gives the address of the first one behind it.
                #[inline(always)]
                unsafe fn back(&mut self, n: usize) -> *mut T {
                    if Self::HAS_SIZE {
                        self.end = unsafe { self.end.sub(n) };
                        self.end as *mut T
                    } else {
                        self.end = self.end.wrapping_byte_sub(n);
                        self.start.as_ptr()
                    }
                }
            }

            impl<'a, T> Iterator for $name<'a, T> {
                type Item = $item;
                #[inline]
                fn next(&mut self) -> Option<$item> {
                    if self.start.as_ptr() as *const T == self.end {
                        return None;
                    }
                    let $at = unsafe { self.front(1) };
                    Some($element)
                }
                #[inline]
                fn size_hint(&self) -> Hint {
                    (self.left(), Some(self.left()))
                }
                #[inline]
                fn count(self) -> usize {
                    self.left()
                }
                #[inline]
                fn nth(&mut self, n: usize) -> Option<$item> {
                    self.advance_by(n).ok()?;
                    self.next()
                }
                #[inline]
                fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
                    let taken = cmp::min(n, self.left());
                    unsafe { self.front(taken) };
                    NonZero::new(n - taken).map_or(Ok(()), Err)
                }
                #[inline]
                fn last(mut self) -> Option<$item> {
                    self.next_back()
                }
            }

            impl<'a, T> DoubleEndedIterator for $name<'a, T> {
                #[inline]
                fn next_back(&mut self) -> Option<$item> {
                    if self.start.as_ptr() as *const T == self.end {
                        return None;
                    }
                    let $at = unsafe { self.back(1) };
                    Some($element)
                }
                #[inline]
                fn nth_back(&mut self, n: usize) -> Option<$item> {
                    self.advance_back_by(n).ok()?;
                    self.next_back()
                }
                #[inline]
                fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
                    let taken = cmp::min(n, self.left());
                    unsafe { self.back(taken) };
                    NonZero::new(n - taken).map_or(Ok(()), Err)
                }
            }

            impl<T> ExactSizeIterator for $name<'_, T> {}
            impl<T> FusedIterator for $name<'_, T> {}

            impl<T: Debug> Debug for $name<'_, T> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_tuple(stringify!($name)).field(&self.as_slice()).finish()
                }
            }

            impl<T> AsRef<[T]> for $name<'_, T> {
                #[inline]
                fn as_ref(&self) -> &[T] {
                    self.as_slice()
                }
            }

            impl<T> Default for $name<'_, T> {
                fn default() -> Self {
                    Self::new(Default::default())
                }
            }

            impl<'a, T> IntoIterator for $slice {
                type Item = $item;
                type IntoIter = $name<'a, T>;
                #[inline]
                fn into_iter(self) -> $name<'a, T> {
                    $name::new(self)
                }
            }

            unsafe impl<T: Sync> Sync for $name<'_, T> {}
        )* };
    }
    elements! {
        Iter: &'a [T] => &'a T, as_ptr, at => unsafe { &*at };
        IterMut: &'a mut [T] => &'a mut T, as_mut_ptr, at => unsafe { &mut *at };
    }
    unsafe impl<T: Sync> Send for Iter<'_, T> {}
    unsafe impl<T: Send> Send for IterMut<'_, T> {}

    impl<'a, T> Iter<'a, T> {
        #[inline]
        pub fn as_slice(&self) -> &'a [T] {
            unsafe { from_raw_parts(self.start.as_ptr(), self.left()) }
        }
    }
    impl<T> Clone for Iter<'_, T> {
        #[inline]
        fn clone(&self) -> Self {
            Iter { ..*self }
        }
    }
    impl<'a, T> IterMut<'a, T> {
        #[inline]
        pub fn into_slice(self) -> &'a mut [T] {
            unsafe { from_raw_parts_mut(self.start.as_ptr(), self.left()) }
        }
        #[inline]
        pub fn as_slice(&self) -> &[T] {
            unsafe { from_raw_parts(self.start.as_ptr(), self.left()) }
        }
    }

    /// A borrowed slice from which iterators take parts.
    trait Part: Default {
        type Element;
        fn elements(&self) -> &[Self::Element];
        unsafe fn cut(self, mid: usize) -> (Self, Self);
        /// Takes the first `n` elements, of at least as many.
        #[inline(always)]
        fn front(&mut self, n: usize) -> Self {
            let front;
            (front, *self) = unsafe { mem::take(self).cut(n) };
            front
        }
        /// Takes the elements from `mid` on.
        #[inline(always)]
        fn back(&mut self, mid: usize) -> Self {
            let back;
            (*self, back) = unsafe { mem::take(self).cut(mid) };
            back
        }
    }
    impl<T> Part for &[T] {
        type Element = T;
        #[inline(always)]
        fn elements(&self) -> &[T] {
            self
        }
        #[inline(always)]
        unsafe fn cut(self, mid: usize) -> (Self, Self) {
            unsafe { self.split_at_unchecked(mid) }
        }
    }
    impl<T> Part for &mut [T] {
        type Element = T;
        #[inline(always)]
        fn elements(&self) -> &[T] {
            self
        }
        #[inline(always)]
        unsafe fn cut(self, mid: usize) -> (Self, Self) {
            unsafe { self.split_at_mut_unchecked(mid) }
        }
    }

    /// The iterators over chunks. `$from_end` says that they start at the end of the slice; `rem`
    /// holds the elements that do not fill a chunk.
    macro_rules! chunks {
        ($($slice:ty, $from_end:literal: $chunks:ident $exact:ident $split_at:ident;)*) => { $(
            #[derive(Debug)]
            pub struct $chunks<'a, T: 'a> {
                v: $slice,
                chunk_size: usize,
            }

            #[derive(Debug)]
            pub struct $exact<'a, T: 'a> {
                v: $slice,
                rem: $slice,
                chunk_size: usize,
            }

            impl<'a, T> $chunks<'a, T> {
                pub(crate) const fn new(v: $slice, chunk_size: usize) -> Self {
                    $chunks { v, chunk_size }
                }
            }

            impl<'a, T> $exact<'a, T> {
                pub(crate) const fn new(slice: $slice, chunk_size: usize) -> Self {
                    let extra = slice.len() % chunk_size;
                    let (v, rem) = if $from_end {
                        let (rem, v) = slice.$split_at(extra);
                        (v, rem)
                    } else {
                        slice.$split_at(slice.len() - extra)
                    };
                    $exact { v, rem, chunk_size }
                }
            }

            chunk_iterator!($chunks, $slice, $from_end);
            chunk_iterator!($exact, $slice, $from_end);
        )* };
    }
    macro_rules! chunk_iterator {
        ($name:ident, $slice:ty, $from_end:literal) => {
            impl<'a, T> $name<'a, T> {
                /// Takes `n` elements at the side of the first or of the last chunk.
                #[inline(always)]
                fn take(&mut self, n: usize, is_first: bool) -> $slice {
                    if is_first == $from_end {
                        self.v.back(self.v.len() - n)
                    } else {
                        self.v.front(n)
                    }
                }
            }

            impl<'a, T> Iterator for $name<'a, T> {
                type Item = $slice;
                #[inline]
                fn next(&mut self) -> Option<$slice> {
                    match cmp::min(self.v.len(), self.chunk_size) {
                        0 => None,
                        n => Some(self.take(n, true)),
                    }
                }
                #[inline]
                fn size_hint(&self) -> Hint {
                    let n = self.v.len().div_ceil(self.chunk_size);
                    (n, Some(n))
                }
                #[inline]
                fn count(self) -> usize {
                    self.len()
                }
                #[inline]
                fn nth(&mut self, n: usize) -> Option<$slice> {
                    self.take(cmp::min(n.saturating_mul(self.chunk_size), self.v.len()), true);
                    self.next()
                }
                #[inline]
                fn last(mut self) -> Option<$slice> {
                    self.next_back()
                }
            }

            impl<'a, T> DoubleEndedIterator for $name<'a, T> {
                #[inline]
                fn next_back(&mut self) -> Option<$slice> {
                    self.nth_back(0)
                }
                #[inline]
                fn nth_back(&mut self, n: usize) -> Option<$slice> {
                    let len = self.len();
                    if n >= len {
                        self.take(self.v.len(), false);
                        return None;
                    }
                    // The last chunk may be shorter.
                    let kept = (len - n).saturating_mul(self.chunk_size);
                    self.take(self.v.len().saturating_sub(kept), false);
                    let before = (len - n - 1) * self.chunk_size;
                    Some(self.take(self.v.len() - before, false))
                }
            }

            impl<T> ExactSizeIterator for $name<'_, T> {}
            impl<T> FusedIterator for $name<'_, T> {}
        };
    }
    chunks! {
        &'a [T], false: Chunks ChunksExact split_at;
        &'a mut [T], false: ChunksMut ChunksExactMut split_at_mut;
        &'a [T], true: RChunks RChunksExact split_at;
        &'a mut [T], true: RChunksMut RChunksExactMut split_at_mut;
    }

    macro_rules! exact_chunks {
        ($($shared:ident $exclusive:ident;)*) => { $(
            impl<'a, T> $shared<'a, T> {
                pub const fn remainder(&self) -> &'a [T] {
                    self.rem
                }
            }
            impl<'a, T> $exclusive<'a, T> {
                pub const fn into_remainder(self) -> &'a mut [T] {
                    self.rem
                }
            }
        )* };
    }
    exact_chunks! {
        ChunksExact ChunksExactMut;
        RChunksExact RChunksExactMut;
    }

    /// Clones of iterators that consist of values that can be copied.
    macro_rules! copies {
        ($($name:ident $(, $n:ident)?;)*) => { $(
            impl<T $(, const $n: usize)?> Clone for $name<'_, T $(, $n)?> {
                #[inline]
                fn clone(&self) -> Self {
                    $name { ..*self }
                }
            }
        )* };
    }
    copies! {
        Chunks;
        ChunksExact;
        RChunks;
        RChunksExact;
        Windows;
        ArrayWindows, N;
    }

    #[derive(Debug)]
    pub struct Windows<'a, T: 'a> {
        v: &'a [T],
        size: NonZero<usize>,
    }

    #[derive(Debug)]
    pub struct ArrayWindows<'a, T: 'a, const N: usize> {
        v: &'a [T],
    }

    impl<'a, T> Windows<'a, T> {
        pub(crate) const fn new(v: &'a [T], size: NonZero<usize>) -> Self {
            Windows { v, size }
        }
    }

    impl<'a, T, const N: usize> ArrayWindows<'a, T, N> {
        pub(crate) const fn new(v: &'a [T]) -> Self {
            ArrayWindows { v }
        }
    }

    macro_rules! windows {
        ($($name:ident $(, $n:ident)?: $item:ty, $this:ident => $size:expr,
            $first:ident => $front:expr, $last:ident => $back:expr;)*) => { $(
            impl<'a, T $(, const $n: usize)?> Iterator for $name<'a, T $(, $n)?> {
                type Item = $item;
                #[inline]
                fn next(&mut self) -> Option<$item> {
                    let ($this, $first) = (&*self, self.v);
                    let window = $front?;
                    self.v = &self.v[1..];
                    Some(window)
                }
                #[inline]
                fn size_hint(&self) -> Hint {
                    let $this = self;
                    let n = self.v.len().checked_sub($size).map_or(0, |n| n + 1);
                    (n, Some(n))
                }
                #[inline]
                fn count(self) -> usize {
                    self.len()
                }
                #[inline]
                fn nth(&mut self, n: usize) -> Option<$item> {
                    self.v = &self.v[cmp::min(n, self.v.len())..];
                    self.next()
                }
                #[inline]
                fn last(mut self) -> Option<$item> {
                    self.next_back()
                }
            }

            impl<'a, T $(, const $n: usize)?> DoubleEndedIterator for $name<'a, T $(, $n)?> {
                #[inline]
                fn next_back(&mut self) -> Option<$item> {
                    let ($this, $last) = (&*self, self.v);
                    let window = $back?;
                    self.v = &self.v[..self.v.len() - 1];
                    Some(window)
                }
                #[inline]
                fn nth_back(&mut self, n: usize) -> Option<$item> {
                    self.v = &self.v[..self.v.len().saturating_sub(n)];
                    self.next_back()
                }
            }

            impl<T $(, const $n: usize)?> ExactSizeIterator for $name<'_, T $(, $n)?> {}
            impl<T $(, const $n: usize)?> FusedIterator for $name<'_, T $(, $n)?> {}
        )* };
    }
    windows! {
        Windows: &'a [T], this => this.size.get(),
            v => v.get(..this.size.get()), v => v.get(v.len().checked_sub(this.size.get())?..);
        ArrayWindows, N: &'a [T; N], _this => N, v => v.first_chunk(), v => v.last_chunk();
    }

    /// Iterators over the parts between elements for which `pred` holds.
    macro_rules! splits {
        ($($slice:ty: $split:ident $inclusive:ident $reverse:ident $limited:ident
            $reverse_limited:ident;)*) => { $(
            pub struct $split<'a, T: 'a, P: FnMut(&T) -> bool> {
                v: $slice,
                pred: P,
                finished: bool,
            }
            pub struct $inclusive<'a, T: 'a, P: FnMut(&T) -> bool> {
                v: $slice,
                pred: P,
                finished: bool,
            }
            pub struct $reverse<'a, T: 'a, P: FnMut(&T) -> bool> {
                inner: $split<'a, T, P>,
            }
            pub struct $limited<'a, T: 'a, P: FnMut(&T) -> bool> {
                inner: GenericSplitN<$split<'a, T, P>>,
            }
            pub struct $reverse_limited<'a, T: 'a, P: FnMut(&T) -> bool> {
                inner: GenericSplitN<$reverse<'a, T, P>>,
            }

            impl<'a, T, P: FnMut(&T) -> bool> $split<'a, T, P> {
                pub(crate) fn new(v: $slice, pred: P) -> Self {
                    $split { v, pred, finished: false }
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> $inclusive<'a, T, P> {
                pub(crate) fn new(v: $slice, pred: P) -> Self {
                    let finished = v.is_empty();
                    $inclusive { v, pred, finished }
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> $reverse<'a, T, P> {
                pub(crate) fn new(v: $slice, pred: P) -> Self {
                    $reverse { inner: $split::new(v, pred) }
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> $limited<'a, T, P> {
                pub(crate) fn new(v: $slice, count: usize, pred: P) -> Self {
                    $limited { inner: GenericSplitN { iter: $split::new(v, pred), count } }
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> $reverse_limited<'a, T, P> {
                pub(crate) fn new(v: $slice, count: usize, pred: P) -> Self {
                    $reverse_limited { inner: GenericSplitN { iter: $reverse::new(v, pred), count } }
                }
            }

            impl<'a, T, P: FnMut(&T) -> bool> Iterator for $split<'a, T, P> {
                type Item = $slice;
                fn next(&mut self) -> Option<$slice> {
                    if self.finished {
                        return None;
                    }
                    let Some(at) = self.v.iter().position(|x| (self.pred)(x)) else {
                        return self.finish();
                    };
                    let mut part = self.v.front(at + 1);
                    Some(part.front(at))
                }
                fn size_hint(&self) -> Hint {
                    if self.finished { (0, Some(0)) } else { (1, Some(self.v.len() + 1)) }
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> DoubleEndedIterator for $split<'a, T, P> {
                fn next_back(&mut self) -> Option<$slice> {
                    if self.finished {
                        return None;
                    }
                    let Some(at) = self.v.iter().rposition(|x| (self.pred)(x)) else {
                        return self.finish();
                    };
                    let mut part = self.v.back(at);
                    Some(part.back(1))
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> Finish for $split<'a, T, P> {
                fn finish(&mut self) -> Option<$slice> {
                    if mem::replace(&mut self.finished, true) {
                        return None;
                    }
                    Some(mem::take(&mut self.v))
                }
            }

            impl<'a, T, P: FnMut(&T) -> bool> Iterator for $inclusive<'a, T, P> {
                type Item = $slice;
                fn next(&mut self) -> Option<$slice> {
                    if self.finished {
                        return None;
                    }
                    let at = self.v.iter().position(|x| (self.pred)(x));
                    let n = at.map_or(self.v.len(), |at| at + 1);
                    self.finished = n == self.v.len();
                    Some(self.v.front(n))
                }
                fn size_hint(&self) -> Hint {
                    if self.finished { (0, Some(0)) } else { (1, Some(cmp::max(1, self.v.len()))) }
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> DoubleEndedIterator for $inclusive<'a, T, P> {
                fn next_back(&mut self) -> Option<$slice> {
                    if self.finished {
                        return None;
                    }
                    // The last element ends the last part, whether `pred` holds for it or not.
                    let before = &self.v[..self.v.len().saturating_sub(1)];
                    let at = before.iter().rposition(|x| (self.pred)(x));
                    let start = at.map_or(0, |at| at + 1);
                    self.finished = start == 0;
                    Some(self.v.back(start))
                }
            }

            impl<'a, T, P: FnMut(&T) -> bool> Iterator for $reverse<'a, T, P> {
                type Item = $slice;
                #[inline]
                fn next(&mut self) -> Option<$slice> {
                    self.inner.next_back()
                }
                #[inline]
                fn size_hint(&self) -> Hint {
                    self.inner.size_hint()
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> DoubleEndedIterator for $reverse<'a, T, P> {
                #[inline]
                fn next_back(&mut self) -> Option<$slice> {
                    self.inner.next()
                }
            }
            impl<'a, T, P: FnMut(&T) -> bool> Finish for $reverse<'a, T, P> {
                #[inline]
                fn finish(&mut self) -> Option<$slice> {
                    self.inner.finish()
                }
            }

            split_iterator!($limited, $slice);
            split_iterator!($reverse_limited, $slice);
            split_traits!($split, this => v: this.v, finished: this.finished);
            split_traits!($inclusive, this => v: this.v, finished: this.finished);
            split_traits!($reverse, this => v: this.inner.v, finished: this.inner.finished);
            split_traits!($limited, this => inner: this.inner);
            split_traits!($reverse_limited, this => inner: this.inner);
        )* };
    }
    macro_rules! split_iterator {
        ($name:ident, $slice:ty) => {
            impl<'a, T, P: FnMut(&T) -> bool> Iterator for $name<'a, T, P> {
                type Item = $slice;
                #[inline]
                fn next(&mut self) -> Option<$slice> {
                    self.inner.next()
                }
                #[inline]
                fn size_hint(&self) -> Hint {
                    self.inner.size_hint()
                }
            }
        };
    }
    macro_rules! split_traits {
        ($name:ident, $this:ident => $($field:ident: $value:expr),*) => {
            impl<T, P: FnMut(&T) -> bool> FusedIterator for $name<'_, T, P> {}
            impl<T: Debug, P: FnMut(&T) -> bool> Debug for $name<'_, T, P> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let $this = self;
                    f.debug_struct(stringify!($name))$(.field(stringify!($field), &$value))*.finish()
                }
            }
        };
    }
    splits! {
        &'a [T]: Split SplitInclusive RSplit SplitN RSplitN;
        &'a mut [T]: SplitMut SplitInclusiveMut RSplitMut SplitNMut RSplitNMut;
    }

    impl<T, P: Clone + FnMut(&T) -> bool> Clone for Split<'_, T, P> {
        fn clone(&self) -> Self {
            Split { v: self.v, pred: self.pred.clone(), finished: self.finished }
        }
    }
    impl<T, P: Clone + FnMut(&T) -> bool> Clone for SplitInclusive<'_, T, P> {
        fn clone(&self) -> Self {
            SplitInclusive { v: self.v, pred: self.pred.clone(), finished: self.finished }
        }
    }
    impl<T, P: Clone + FnMut(&T) -> bool> Clone for RSplit<'_, T, P> {
        fn clone(&self) -> Self {
            RSplit { inner: self.inner.clone() }
        }
    }

    /// An iterator that can give everything that is left as its last item.
    trait Finish: Iterator {
        fn finish(&mut self) -> Option<Self::Item>;
    }

    #[derive(Debug)]
    struct GenericSplitN<I> {
        iter: I,
        count: usize,
    }

    impl<I: Finish> Iterator for GenericSplitN<I> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            self.count = self.count.checked_sub(1)?;
            if self.count == 0 { self.iter.finish() } else { self.iter.next() }
        }
        fn size_hint(&self) -> Hint {
            let (least, most) = self.iter.size_hint();
            let most = most.map_or(self.count, |most| cmp::min(self.count, most));
            (cmp::min(self.count, least), Some(most))
        }
    }

    macro_rules! chunks_by {
        ($($name:ident: $slice:ty;)*) => { $(
            pub struct $name<'a, T: 'a, P> {
                slice: $slice,
                predicate: P,
            }

            impl<'a, T, P> $name<'a, T, P> {
                pub(crate) const fn new(slice: $slice, predicate: P) -> Self {
                    $name { slice, predicate }
                }
            }

            impl<'a, T, P: FnMut(&T, &T) -> bool> Iterator for $name<'a, T, P> {
                type Item = $slice;
                fn next(&mut self) -> Option<$slice> {
                    let n = self.slice.array_windows().position(|[a, b]| !(self.predicate)(a, b));
                    let n = n.map_or(self.slice.len(), |at| at + 1);
                    if n == 0 { None } else { Some(self.slice.front(n)) }
                }
                fn size_hint(&self) -> Hint {
                    let n = self.slice.len();
                    (cmp::min(n, 1), Some(n))
                }
                fn last(mut self) -> Option<$slice> {
                    self.next_back()
                }
            }

            impl<'a, T, P: FnMut(&T, &T) -> bool> DoubleEndedIterator for $name<'a, T, P> {
                fn next_back(&mut self) -> Option<$slice> {
                    let at = self.slice.array_windows().rposition(|[a, b]| !(self.predicate)(a, b));
                    if self.slice.is_empty() { None } else { Some(self.slice.back(at.map_or(0, |at| at + 1))) }
                }
            }

            impl<'a, T, P: FnMut(&T, &T) -> bool> FusedIterator for $name<'a, T, P> {}

            impl<T: Debug, P> Debug for $name<'_, T, P> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct(stringify!($name)).field("slice", &self.slice).finish()
                }
            }
        )* };
    }
    chunks_by! {
        ChunkBy: &'a [T];
        ChunkByMut: &'a mut [T];
    }

    impl<T, P: Clone> Clone for ChunkBy<'_, T, P> {
        fn clone(&self) -> Self {
            ChunkBy { slice: self.slice, predicate: self.predicate.clone() }
        }
    }

    #[derive(Clone)]
    pub struct EscapeAscii<'a> {
        inner: FlatMap<Iter<'a, u8>, EscapeDefault, fn(&'a u8) -> EscapeDefault>,
    }

    impl<'a> EscapeAscii<'a> {
        pub(crate) fn new(bytes: &'a [u8]) -> Self {
            let escape = |byte: &'a u8| crate::ascii::escape_default(*byte);
            EscapeAscii { inner: Iter::new(bytes).flat_map(escape) }
        }
    }

    impl Iterator for EscapeAscii<'_> {
        type Item = u8;
        #[inline]
        fn next(&mut self) -> Option<u8> {
            self.inner.next()
        }
        #[inline]
        fn size_hint(&self) -> Hint {
            self.inner.size_hint()
        }
        #[inline]
        fn last(mut self) -> Option<u8> {
            self.next_back()
        }
    }

    impl DoubleEndedIterator for EscapeAscii<'_> {
        #[inline]
        fn next_back(&mut self) -> Option<u8> {
            self.inner.next_back()
        }
    }

    impl FusedIterator for EscapeAscii<'_> {}

    impl fmt::Display for EscapeAscii<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.clone().try_for_each(|byte| fmt::Write::write_char(f, byte as char))
        }
    }

    impl Debug for EscapeAscii<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("EscapeAscii").finish_non_exhaustive()
        }
    }
}
