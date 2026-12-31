
/// Slices.
pub mod slice {
    use crate::__ascii_words as ascii;
    use crate::__slice_sort as sort;
    use crate::alloc::{Allocator, Global};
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
    #[badc_checked = "__checked_from_raw_parts"]
    pub const unsafe fn from_raw_parts<'a, T>(data: *const T, len: usize) -> &'a [T];

    #[rustc_intrinsic = "slice_from_raw_parts"]
    #[badc_checked = "__checked_from_raw_parts_mut"]
    pub const unsafe fn from_raw_parts_mut<'a, T>(data: *mut T, len: usize) -> &'a mut [T];

    fn __can_be_slice<T>(data: *const T, len: usize) -> bool {
        let size = size_of::<T>().checked_mul(len);
        crate::ptr::__is_place(data, false) && !data.is_null()
            && size.is_some_and(|size| size <= isize::MAX as usize)
    }
    const unsafe fn __checked_from_raw_parts<'a, T>(data: *const T, len: usize) -> &'a [T] {
        __requires!(
            __can_be_slice(data, len),
            "slice::from_raw_parts requires the pointer to be aligned and non-null, and the \
             total size of the slice not to exceed `isize::MAX`",
        );
        unsafe { from_raw_parts(data, len) }
    }
    const unsafe fn __checked_from_raw_parts_mut<'a, T>(data: *mut T, len: usize) -> &'a mut [T] {
        __requires!(
            __can_be_slice(data, len),
            "slice::from_raw_parts_mut requires the pointer to be aligned and non-null, and the \
             total size of the slice not to exceed `isize::MAX`",
        );
        unsafe { from_raw_parts_mut(data, len) }
    }

    #[inline]
    pub const fn from_ref<T>(s: &T) -> &[T] {
        unsafe { from_raw_parts(s, 1) }
    }

    #[inline]
    pub const fn from_mut<T>(s: &mut T) -> &mut [T] {
        unsafe { from_raw_parts_mut(s, 1) }
    }

    const fn flat_len<T, const N: usize>(arrays: usize) -> usize {
        match arrays.checked_mul(N) {
            Some(len) => len,
            None => panic!("slice len overflow"),
        }
    }

    /// Where a range with one end splits, and whether it selects the front.
    fn split_point(range: impl OneSidedRange<usize>) -> Option<(usize, bool)> {
        Some(match range.bound() {
            (OneSidedRangeBound::StartInclusive, start) => (start, false),
            (OneSidedRangeBound::End, end) => (end, true),
            (OneSidedRangeBound::EndInclusive, last) => (last.checked_add(1)?, true),
        })
    }

    macro_rules! chunks {
        ($($name:ident $(($mut:ident))? => $chunks:ident;)*) => { $(
            #[track_caller]
            pub const fn $name(&$($mut)? self, chunk_size: usize) -> $chunks<'_, T> {
                assert!(chunk_size != 0, "chunk size must be non-zero");
                $chunks::new(self, chunk_size)
            }
        )* };
    }
    impl<T> [T] {
        chunks! {
            chunks => Chunks;
            chunks_exact => ChunksExact;
            chunks_mut(mut) => ChunksMut;
            chunks_exact_mut(mut) => ChunksExactMut;
            rchunks => RChunks;
            rchunks_exact => RChunksExact;
            rchunks_mut(mut) => RChunksMut;
            rchunks_exact_mut(mut) => RChunksExactMut;
        }
    }

    macro_rules! splits {
        ($($name:ident $(($mut:ident))? $([$n:ident])? => $split:ident;)*) => { $(
            #[inline]
            pub fn $name<F: FnMut(&T) -> bool>(
                &$($mut)? self,
                $($n: usize,)?
                pred: F,
            ) -> $split<'_, T, F> {
                $split::new(self, $($n,)? pred)
            }
        )* };
    }
    impl<T> [T] {
        splits! {
            split => Split;
            split_mut(mut) => SplitMut;
            split_inclusive => SplitInclusive;
            split_inclusive_mut(mut) => SplitInclusiveMut;
            rsplit => RSplit;
            rsplit_mut(mut) => RSplitMut;
            splitn[n] => SplitN;
            splitn_mut(mut)[n] => SplitNMut;
            rsplitn[n] => RSplitN;
            rsplitn_mut(mut)[n] => RSplitNMut;
        }
    }

    /// What can be compared with the start and the end of a slice.
    #[unstable(feature = "slice_pattern")]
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

    /// The number of elements from the start of `s` to `address`.
    fn elements_before<T>(s: &[T], address: *const T) -> Option<usize> {
        let size = size_of::<T>();
        if size == 0 {
            panic!("elements are zero-sized");
        }
        let bytes = address.addr().wrapping_sub(s.as_ptr().addr());
        if bytes % size == 0 { Some(bytes / size) } else { None }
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

    #[unstable(feature = "get_disjoint_mut_helpers")]
    pub impl(crate) unsafe trait GetDisjointMutIndex: Clone {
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

    #[unstable(feature = "slice_concat_trait")]
    pub trait Concat<Item: ?Sized> {
        type Output;
        #[unstable(feature = "slice_concat_trait")]
        fn concat(slice: &Self) -> Self::Output;
    }

    #[unstable(feature = "slice_concat_trait")]
    pub trait Join<Separator> {
        type Output;
        #[unstable(feature = "slice_concat_trait")]
        fn join(slice: &Self, sep: Separator) -> Self::Output;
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

    impl<T> [MaybeUninit<T>] {
        // Slices of values that may be uninitialized.

        pub const fn write_copy_of_slice<'a>(&'a mut self, src: &[T]) -> &'a mut [T]
        where
            T: Copy,
        {
            copy_elements(self, unsafe { from_raw_parts(src.as_ptr().cast(), src.len()) });
            unsafe { self.assume_init_mut() }
        }

        pub fn write_clone_of_slice<'a>(&'a mut self, src: &[T]) -> &'a mut [T]
        where
            T: Clone,
        {
            assert_eq!(self.len(), src.len(), "destination and source slices have different lengths");
            // A panic drops the clones that are there.
            let mut clones = unsafe { mem::__Written::at(self.as_mut_ptr().cast::<T>()) };
            src.iter().for_each(|value| unsafe { clones.push(value.clone()) });
            clones.keep();
            unsafe { self.assume_init_mut() }
        }

        #[inline]
        pub unsafe fn assume_init_drop(&mut self) {
            unsafe { ptr::drop_in_place(self.assume_init_mut()) }
        }

        #[inline]
        pub const unsafe fn assume_init_ref(&self) -> &[T] {
            unsafe { from_raw_parts(self.as_ptr().cast(), self.len()) }
        }

        #[inline]
        pub const unsafe fn assume_init_mut(&mut self) -> &mut [T] {
            unsafe { from_raw_parts_mut(self.as_mut_ptr().cast(), self.len()) }
        }
    }

    impl<T, const N: usize> [[T; N]] {
        pub const fn as_flattened(&self) -> &[T] {
            unsafe { from_raw_parts(self.as_ptr().cast(), flat_len::<T, N>(self.len())) }
        }

        pub const fn as_flattened_mut(&mut self) -> &mut [T] {
            unsafe { from_raw_parts_mut(self.as_mut_ptr().cast(), flat_len::<T, N>(self.len())) }
        }
    }

    impl<T> [T] {
        #[rustc_intrinsic = "slice_len"]
        pub const fn len(&self) -> usize;

        #[rustc_intrinsic = "slice_ptr"]
        pub const fn as_ptr(&self) -> *const T;

        #[rustc_intrinsic = "slice_ptr"]
        pub const fn as_mut_ptr(&mut self) -> *mut T;

        // Access to elements.

        #[inline]
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }

        #[inline]
        pub const fn first(&self) -> Option<&T> {
            if let [first, ..] = self { Some(first) } else { None }
        }

        #[inline]
        pub const fn first_mut(&mut self) -> Option<&mut T> {
            if let [first, ..] = self { Some(first) } else { None }
        }

        #[inline]
        pub const fn last(&self) -> Option<&T> {
            if let [.., last] = self { Some(last) } else { None }
        }

        #[inline]
        pub const fn last_mut(&mut self) -> Option<&mut T> {
            if let [.., last] = self { Some(last) } else { None }
        }

        #[inline]
        pub const fn split_first(&self) -> Option<(&T, &[T])> {
            if let [first, rest @ ..] = self { Some((first, rest)) } else { None }
        }

        #[inline]
        pub const fn split_first_mut(&mut self) -> Option<(&mut T, &mut [T])> {
            if let [first, rest @ ..] = self { Some((first, rest)) } else { None }
        }

        #[inline]
        pub const fn split_last(&self) -> Option<(&T, &[T])> {
            if let [rest @ .., last] = self { Some((last, rest)) } else { None }
        }

        #[inline]
        pub const fn split_last_mut(&mut self) -> Option<(&mut T, &mut [T])> {
            if let [rest @ .., last] = self { Some((last, rest)) } else { None }
        }

        #[inline]
        pub const fn get<I: SliceIndex<[T]>>(&self, index: I) -> Option<&I::Output> {
            index.get(self)
        }

        #[inline]
        pub const fn get_mut<I: SliceIndex<[T]>>(&mut self, index: I) -> Option<&mut I::Output> {
            index.get_mut(self)
        }

        #[inline]
        #[badc_checked]
        pub const unsafe fn get_unchecked<I: SliceIndex<[T]>>(&self, index: I) -> &I::Output {
            unsafe { &*index.get_unchecked(self) }
        }

        #[inline]
        #[badc_checked]
        pub const unsafe fn get_unchecked_mut<I: SliceIndex<[T]>>(&mut self, index: I) -> &mut I::Output {
            unsafe { &mut *index.get_unchecked_mut(self) }
        }

        #[inline]
        pub const fn as_ptr_range(&self) -> Range<*const T> {
            let start = self.as_ptr();
            start..unsafe { start.add(self.len()) }
        }

        #[inline]
        pub const fn as_mut_ptr_range(&mut self) -> Range<*mut T> {
            let start = self.as_mut_ptr();
            start..unsafe { start.add(self.len()) }
        }

        // Slices as arrays.

        #[inline]
        pub const fn as_array<const N: usize>(&self) -> Option<&[T; N]> {
            if self.len() == N { Some(unsafe { &*self.as_ptr().cast::<[T; N]>() }) } else { None }
        }

        #[inline]
        pub const fn as_mut_array<const N: usize>(&mut self) -> Option<&mut [T; N]> {
            if self.len() == N { Some(unsafe { &mut *self.as_mut_ptr().cast::<[T; N]>() }) } else { None }
        }

        #[inline]
        pub const fn first_chunk<const N: usize>(&self) -> Option<&[T; N]> {
            if let Some((first, _)) = self.split_first_chunk() { Some(first) } else { None }
        }

        #[inline]
        pub const fn first_chunk_mut<const N: usize>(&mut self) -> Option<&mut [T; N]> {
            if let Some((first, _)) = self.split_first_chunk_mut() { Some(first) } else { None }
        }

        #[inline]
        pub const fn last_chunk<const N: usize>(&self) -> Option<&[T; N]> {
            if let Some((_, last)) = self.split_last_chunk() { Some(last) } else { None }
        }

        #[inline]
        pub const fn last_chunk_mut<const N: usize>(&mut self) -> Option<&mut [T; N]> {
            if let Some((_, last)) = self.split_last_chunk_mut() { Some(last) } else { None }
        }

        #[inline]
        pub const fn split_first_chunk<const N: usize>(&self) -> Option<(&[T; N], &[T])> {
            let Some((first, rest)) = self.split_at_checked(N) else { return None };
            Some((unsafe { &*first.as_ptr().cast::<[T; N]>() }, rest))
        }

        #[inline]
        pub const fn split_first_chunk_mut<const N: usize>(&mut self) -> Option<(&mut [T; N], &mut [T])> {
            let Some((first, rest)) = self.split_at_mut_checked(N) else { return None };
            Some((unsafe { &mut *first.as_mut_ptr().cast::<[T; N]>() }, rest))
        }

        #[inline]
        pub const fn split_last_chunk<const N: usize>(&self) -> Option<(&[T], &[T; N])> {
            let Some(mid) = self.len().checked_sub(N) else { return None };
            let (rest, last) = self.split_at(mid);
            Some((rest, unsafe { &*last.as_ptr().cast::<[T; N]>() }))
        }

        #[inline]
        pub const fn split_last_chunk_mut<const N: usize>(&mut self) -> Option<(&mut [T], &mut [T; N])> {
            let Some(mid) = self.len().checked_sub(N) else { return None };
            let (rest, last) = self.split_at_mut(mid);
            Some((rest, unsafe { &mut *last.as_mut_ptr().cast::<[T; N]>() }))
        }

        #[inline]
        #[badc_checked]
        pub const unsafe fn as_chunks_unchecked<const N: usize>(&self) -> &[[T; N]] {
            __requires!(
                N != 0 && self.len() % N == 0,
                "slice::as_chunks_unchecked requires `N != 0` and the slice to split exactly \
                 into `N`-element chunks",
            );
            unsafe { from_raw_parts(self.as_ptr().cast(), self.len() / N) }
        }

        #[inline]
        #[badc_checked]
        pub const unsafe fn as_chunks_unchecked_mut<const N: usize>(&mut self) -> &mut [[T; N]] {
            __requires!(
                N != 0 && self.len() % N == 0,
                "slice::as_chunks_unchecked requires `N != 0` and the slice to split exactly \
                 into `N`-element chunks",
            );
            unsafe { from_raw_parts_mut(self.as_mut_ptr().cast(), self.len() / N) }
        }

        #[inline]
        #[track_caller]
        pub const fn as_chunks<const N: usize>(&self) -> (&[[T; N]], &[T]) {
            assert!(N != 0, "chunk size must be non-zero");
            let (chunks, rest) = self.split_at(self.len() - self.len() % N);
            (unsafe { chunks.as_chunks_unchecked() }, rest)
        }

        #[inline]
        #[track_caller]
        pub const fn as_chunks_mut<const N: usize>(&mut self) -> (&mut [[T; N]], &mut [T]) {
            assert!(N != 0, "chunk size must be non-zero");
            let (chunks, rest) = self.split_at_mut(self.len() - self.len() % N);
            (unsafe { chunks.as_chunks_unchecked_mut() }, rest)
        }

        #[inline]
        #[track_caller]
        pub const fn as_rchunks<const N: usize>(&self) -> (&[T], &[[T; N]]) {
            assert!(N != 0, "chunk size must be non-zero");
            let (rest, chunks) = self.split_at(self.len() % N);
            (rest, unsafe { chunks.as_chunks_unchecked() })
        }

        #[inline]
        #[track_caller]
        pub const fn as_rchunks_mut<const N: usize>(&mut self) -> (&mut [T], &mut [[T; N]]) {
            assert!(N != 0, "chunk size must be non-zero");
            let (rest, chunks) = self.split_at_mut(self.len() % N);
            (rest, unsafe { chunks.as_chunks_unchecked_mut() })
        }

        // Splitting.

        #[inline]
        #[track_caller]
        pub const fn split_at(&self, mid: usize) -> (&[T], &[T]) {
            match self.split_at_checked(mid) {
                Some(parts) => parts,
                None => panic!("mid > len"),
            }
        }

        #[inline]
        #[track_caller]
        pub const fn split_at_mut(&mut self, mid: usize) -> (&mut [T], &mut [T]) {
            match self.split_at_mut_checked(mid) {
                Some(parts) => parts,
                None => panic!("mid > len"),
            }
        }

        #[inline]
        pub const fn split_at_checked(&self, mid: usize) -> Option<(&[T], &[T])> {
            if mid <= self.len() { Some(unsafe { self.split_at_unchecked(mid) }) } else { None }
        }

        #[inline]
        pub const fn split_at_mut_checked(&mut self, mid: usize) -> Option<(&mut [T], &mut [T])> {
            if mid <= self.len() { Some(unsafe { self.split_at_mut_unchecked(mid) }) } else { None }
        }

        #[inline]
        #[badc_checked]
        pub const unsafe fn split_at_unchecked(&self, mid: usize) -> (&[T], &[T]) {
            __requires!(
                mid <= self.len(),
                "slice::split_at_unchecked requires the index to be within the slice",
            );
            let (len, start) = (self.len(), self.as_ptr());
            unsafe { (from_raw_parts(start, mid), from_raw_parts(start.add(mid), len - mid)) }
        }

        #[inline]
        #[badc_checked]
        pub const unsafe fn split_at_mut_unchecked(&mut self, mid: usize) -> (&mut [T], &mut [T]) {
            __requires!(
                mid <= self.len(),
                "slice::split_at_mut_unchecked requires the index to be within the slice",
            );
            let (len, start) = (self.len(), self.as_mut_ptr());
            unsafe { (from_raw_parts_mut(start, mid), from_raw_parts_mut(start.add(mid), len - mid)) }
        }

        pub fn split_off<'a, R: OneSidedRange<usize>>(self: &mut &'a  Self, range: R) -> Option<&'a [T]> {
            let (mid, is_front) = split_point(range)?;
            let (front, back) = self.split_at_checked(mid)?;
            let (taken, rest) = if is_front { (front, back) } else { (back, front) };
            *self = rest;
            Some(taken)
        }

        pub fn split_off_mut<'a, R: OneSidedRange<usize>>(self: &mut &'a  mut Self, range: R) -> Option<&'a mut [T]> {
            let (mid, is_front) = split_point(range)?;
            if mid > self.len() {
                return None;
            }
            let (front, back) = mem::take(self).split_at_mut(mid);
            let (taken, rest) = if is_front { (front, back) } else { (back, front) };
            *self = rest;
            Some(taken)
        }

        #[inline]
        pub const fn split_off_first<'a>(self: &mut &'a  Self) -> Option<&'a T> {
            let Some((first, rest)) = self.split_first() else { return None };
            *self = rest;
            Some(first)
        }

        #[inline]
        pub const fn split_off_first_mut<'a>(self: &mut &'a  mut Self) -> Option<&'a mut T> {
            let Some((first, rest)) = mem::replace(self, &mut []).split_first_mut() else { return None };
            *self = rest;
            Some(first)
        }

        #[inline]
        pub const fn split_off_last<'a>(self: &mut &'a  Self) -> Option<&'a T> {
            let Some((last, rest)) = self.split_last() else { return None };
            *self = rest;
            Some(last)
        }

        #[inline]
        pub const fn split_off_last_mut<'a>(self: &mut &'a  mut Self) -> Option<&'a mut T> {
            let Some((last, rest)) = mem::replace(self, &mut []).split_last_mut() else { return None };
            *self = rest;
            Some(last)
        }

        // Iteration.

        #[inline]
        pub const fn iter(&self) -> Iter<'_, T> {
            Iter::new(self)
        }

        #[inline]
        pub const fn iter_mut(&mut self) -> IterMut<'_, T> {
            IterMut::new(self)
        }

        #[track_caller]
        pub const fn windows(&self, size: usize) -> Windows<'_, T> {
            Windows::new(self, crate::num::NonZero::new(size).expect("window size must be non-zero"))
        }

        #[track_caller]
        pub const fn array_windows<const N: usize>(&self) -> ArrayWindows<'_, T, N> {
            assert!(N != 0, "window size must be non-zero");
            ArrayWindows::new(self)
        }

        pub const fn chunk_by<F: FnMut(&T, &T) -> bool>(&self, pred: F) -> ChunkBy<'_, T, F> {
            ChunkBy::new(self, pred)
        }

        pub const fn chunk_by_mut<F: FnMut(&T, &T) -> bool>(&mut self, pred: F) -> ChunkByMut<'_, T, F> {
            ChunkByMut::new(self, pred)
        }

        // Searching.

        #[inline]
        pub fn contains(&self, x: &T) -> bool
        where
            T: PartialEq,
        {
            self.iter().any(|element| *element == *x)
        }

        pub fn starts_with(&self, needle: &[T]) -> bool
        where
            T: PartialEq,
        {
            let n = needle.len();
            self.len() >= n && needle == &self[..n]
        }

        pub fn ends_with(&self, needle: &[T]) -> bool
        where
            T: PartialEq,
        {
            let (m, n) = (self.len(), needle.len());
            m >= n && needle == &self[m - n..]
        }

        pub fn strip_prefix<'a, P: SlicePattern<Item = T> + ?Sized>(&'a self, prefix: &P) -> Option<&'a [T]>
        where
            T: PartialEq,
        {
            let prefix = prefix.as_slice();
            let (head, tail) = self.split_at_checked(prefix.len())?;
            if head == prefix { Some(tail) } else { None }
        }

        pub fn strip_suffix<'a, P: SlicePattern<Item = T> + ?Sized>(&'a self, suffix: &P) -> Option<&'a [T]>
        where
            T: PartialEq,
        {
            let suffix = suffix.as_slice();
            let (head, tail) = self.split_at(self.len().checked_sub(suffix.len())?);
            if tail == suffix { Some(head) } else { None }
        }

        pub fn strip_circumfix<'a, S, P>(&'a self, prefix: &P, suffix: &S) -> Option<&'a [T]>
        where
            T: PartialEq,
            S: SlicePattern<Item = T> + ?Sized,
            P: SlicePattern<Item = T> + ?Sized,
        {
            self.strip_prefix(prefix)?.strip_suffix(suffix)
        }

        pub fn trim_prefix<'a, P: SlicePattern<Item = T> + ?Sized>(&'a self, prefix: &P) -> &'a [T]
        where
            T: PartialEq,
        {
            self.strip_prefix(prefix).unwrap_or(self)
        }

        pub fn trim_suffix<'a, P: SlicePattern<Item = T> + ?Sized>(&'a self, suffix: &P) -> &'a [T]
        where
            T: PartialEq,
        {
            self.strip_suffix(suffix).unwrap_or(self)
        }

        #[unstable(feature = "slice_split_once")]
        pub fn split_once<F: FnMut(&T) -> bool>(&self, pred: F) -> Option<(&[T], &[T])> {
            let at = self.iter().position(pred)?;
            Some((&self[..at], &self[at + 1..]))
        }

        #[unstable(feature = "slice_split_once")]
        pub fn rsplit_once<F: FnMut(&T) -> bool>(&self, pred: F) -> Option<(&[T], &[T])> {
            let at = self.iter().rposition(pred)?;
            Some((&self[..at], &self[at + 1..]))
        }

        pub const fn binary_search(&self, x: &T) -> Result<usize, usize>
        where
            T: Ord,
        {
            self.binary_search_by(|element| element.cmp(x))
        }

        pub const fn binary_search_by<'a, F>(&'a self, mut f: F) -> Result<usize, usize>
        where
            F: FnMut(&'a T) -> Ordering,
        {
            // Which of several equal elements is found follows from the probes.
            let (mut base, mut size) = (0, self.len());
            if size == 0 {
                return Err(0);
            }
            while size > 1 {
                let half = size / 2;
                if f(unsafe { self.get_unchecked(base + half) }) != Greater {
                    base += half;
                }
                size -= half;
            }
            match f(unsafe { self.get_unchecked(base) }) {
                Equal => Ok(base),
                Less => Err(base + 1),
                Greater => Err(base),
            }
        }

        pub const fn binary_search_by_key<'a, B: Ord, F>(&'a self, b: &B, mut f: F) -> Result<usize, usize>
        where
            F: FnMut(&'a T) -> B,
        {
            self.binary_search_by(|element| f(element).cmp(b))
        }

        pub const fn partition_point<P: FnMut(&T) -> bool>(&self, mut pred: P) -> usize {
            let order = |element: &T| if pred(element) { Less } else { Greater };
            self.binary_search_by(order).unwrap_or_else(|at| at)
        }

        pub fn is_sorted(&self) -> bool
        where
            T: PartialOrd,
        {
            self.array_windows().all(|[a, b]| a <= b)
        }

        pub fn is_sorted_by<'a, F: FnMut(&'a T, &'a T) -> bool>(&'a self, mut compare: F) -> bool {
            self.array_windows().all(|[a, b]| compare(a, b))
        }

        pub fn is_sorted_by_key<'a, F: FnMut(&'a T) -> K, K: PartialOrd>(&'a self, f: F) -> bool {
            self.iter().is_sorted_by_key(f)
        }

        pub fn element_offset(&self, element: &T) -> Option<usize> {
            elements_before(self, element).filter(|at| *at < self.len())
        }

        pub fn subslice_range(&self, subslice: &[T]) -> Option<crate::range::Range<usize>> {
            let start = elements_before(self, subslice.as_ptr())?;
            let end = start.wrapping_add(subslice.len());
            if start <= self.len() && end <= self.len() {
                Some(crate::range::Range { start, end })
            } else {
                None
            }
        }

        // Moving elements.

        #[inline]
        #[track_caller]
        pub const fn swap(&mut self, a: usize, b: usize) {
            let (_, _) = (&self[a], &self[b]);
            let start = self.as_mut_ptr();
            unsafe { ptr::swap(start.add(a), start.add(b)) }
        }

        pub const fn reverse(&mut self) {
            let (mut front, mut back) = (0, self.len());
            while front + 1 < back {
                back -= 1;
                self.swap(front, back);
                front += 1;
            }
        }

        pub const fn rotate_left(&mut self, mid: usize) {
            assert!(mid <= self.len(), "assertion failed: mid <= self.len()");
            rotate(self, mid);
        }

        pub const fn rotate_right(&mut self, k: usize) {
            assert!(k <= self.len(), "assertion failed: k <= self.len()");
            rotate(self, self.len() - k);
        }

        pub fn fill(&mut self, value: T)
        where
            T: Clone,
        {
            if mem::__clones_trivially::<T>()
                && let Some(first) = self.first_mut()
            {
                *first = value;
                return unsafe { ptr::__repeat(self.as_mut_ptr(), 1, self.len()) };
            }
            if let Some((last, rest)) = self.split_last_mut() {
                for element in rest {
                    element.clone_from(&value);
                }
                *last = value;
            }
        }

        pub fn fill_with<F: FnMut() -> T>(&mut self, mut f: F) {
            for element in self {
                *element = f();
            }
        }

        #[track_caller]
        pub const fn clone_from_slice(&mut self, src: &[T])
        where
            T: Clone,
        {
            if mem::__clones_trivially::<T>() {
                return copy_elements(self, src);
            }
            assert!(self.len() == src.len(), "destination and source slices have different lengths");
            for (to, from) in self.iter_mut().zip(src) {
                to.clone_from(from);
            }
        }

        #[inline]
        #[track_caller]
        pub const fn copy_from_slice(&mut self, src: &[T])
        where
            T: Copy,
        {
            copy_elements(self, src);
        }

        #[track_caller]
        pub fn copy_within<R: RangeBounds<usize>>(&mut self, src: R, dest: usize)
        where
            T: Copy,
        {
            let Range { start, end } = range(src, ..self.len());
            let count = end - start;
            assert!(dest <= self.len() - count, "dest is out of bounds");
            let first = self.as_mut_ptr();
            unsafe { ptr::copy(first.add(start), first.add(dest), count) }
        }

        #[track_caller]
        pub const fn swap_with_slice(&mut self, other: &mut [T]) {
            assert!(self.len() == other.len(), "destination and source slices have different lengths");
            // SAFETY: the slices are borrowed mutably, so they do not overlap.
            unsafe { ptr::swap_nonoverlapping(self.as_mut_ptr(), other.as_mut_ptr(), self.len()) }
        }

        #[unstable(feature = "slice_partition_dedup")]
        pub fn partition_dedup(&mut self) -> (&mut [T], &mut [T])
        where
            T: PartialEq,
        {
            self.partition_dedup_by(|a, b| a == b)
        }

        #[unstable(feature = "slice_partition_dedup")]
        pub fn partition_dedup_by<F>(&mut self, mut same_bucket: F) -> (&mut [T], &mut [T])
        where
            F: FnMut(&mut T, &mut T) -> bool,
        {
            let mut kept = crate::cmp::min(self.len(), 1);
            for at in kept..self.len() {
                let (before, rest) = self.split_at_mut(at);
                if !same_bucket(&mut rest[0], &mut before[kept - 1]) {
                    self.swap(kept, at);
                    kept += 1;
                }
            }
            self.split_at_mut(kept)
        }

        #[unstable(feature = "slice_partition_dedup")]
        pub fn partition_dedup_by_key<K, F>(&mut self, mut key: F) -> (&mut [T], &mut [T])
        where
            F: FnMut(&mut T) -> K,
            K: PartialEq,
        {
            self.partition_dedup_by(|a, b| key(a) == key(b))
        }

        pub unsafe fn align_to<U>(&self) -> (&[T], &[U], &[T]) {
            let before = self.as_ptr().align_offset(align_of::<U>());
            if size_of::<T>() == 0 || size_of::<U>() == 0 || before > self.len() {
                return (self, &[], &[]);
            }
            let (left, rest) = self.split_at(before);
            let (count, after) = regroup::<T, U>(rest.len());
            let (middle, right) = rest.split_at(rest.len() - after);
            (left, unsafe { from_raw_parts(middle.as_ptr().cast(), count) }, right)
        }

        pub unsafe fn align_to_mut<U>(&mut self) -> (&mut [T], &mut [U], &mut [T]) {
            let before = self.as_ptr().align_offset(align_of::<U>());
            if size_of::<T>() == 0 || size_of::<U>() == 0 || before > self.len() {
                return (self, &mut [], &mut []);
            }
            let (left, rest) = self.split_at_mut(before);
            let (count, after) = regroup::<T, U>(rest.len());
            let (middle, right) = rest.split_at_mut(rest.len() - after);
            (left, unsafe { from_raw_parts_mut(middle.as_mut_ptr().cast(), count) }, right)
        }

        pub unsafe fn get_disjoint_unchecked_mut<I, const N: usize>(&mut self, indices: [I; N]) -> [&mut I::Output; N]
        where
            I: GetDisjointMutIndex + SliceIndex<[T]>,
        {
            let s: *mut [T] = self;
            indices.map(|index| unsafe { &mut *index.get_unchecked_mut(self) })
        }

        pub fn get_disjoint_mut<I, const N: usize>(&mut self, indices: [I; N]) -> Result<[&mut I::Output; N], GetDisjointMutError>
        where
            I: GetDisjointMutIndex + SliceIndex<[T]>,
        {
            for (i, index) in indices.iter().enumerate() {
                if !index.is_in_bounds(self.len()) {
                    return Err(GetDisjointMutError::IndexOutOfBounds);
                }
                if indices[..i].iter().any(|other| index.is_overlapping(other)) {
                    return Err(GetDisjointMutError::OverlappingIndices);
                }
            }
            Ok(unsafe { self.get_disjoint_unchecked_mut(indices) })
        }

        // Sorting.

        pub fn sort(&mut self)
        where
            T: Ord,
        {
            sort::stable(self, &mut T::lt);
        }

        pub fn sort_by<F: FnMut(&T, &T) -> Ordering>(&mut self, mut compare: F) {
            sort::stable(self, &mut |a: &T, b: &T| compare(a, b) == Less);
        }

        pub fn sort_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, mut f: F) {
            sort::stable(self, &mut |a: &T, b: &T| f(a).lt(&f(b)));
        }

        pub fn sort_by_cached_key<K: Ord, F: FnMut(&T) -> K>(&mut self, f: F) {
            if self.len() < 2 {
                return;
            }
            let mut keys: Vec<(K, usize)> = self.iter().map(f).enumerate().map(|(i, k)| (k, i)).collect();
            keys.sort_unstable();
            for i in 0..self.len() {
                // The element has moved with the exchanges before.
                let mut from = keys[i].1;
                while from < i {
                    from = keys[from].1;
                }
                keys[i].1 = from;
                self.swap(i, from);
            }
        }

        pub fn sort_unstable(&mut self)
        where
            T: Ord,
        {
            sort::unstable(self, &mut T::lt);
        }

        pub fn sort_unstable_by<F: FnMut(&T, &T) -> Ordering>(&mut self, mut compare: F) {
            sort::unstable(self, &mut |a: &T, b: &T| compare(a, b) == Less);
        }

        pub fn sort_unstable_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, mut f: F) {
            sort::unstable(self, &mut |a: &T, b: &T| f(a).lt(&f(b)));
        }

        pub fn select_nth_unstable(&mut self, index: usize) -> (&mut [T], &mut T, &mut [T])
        where
            T: Ord,
        {
            sort::select(self, index, &mut T::lt)
        }

        pub fn select_nth_unstable_by<F: FnMut(&T, &T) -> Ordering>(&mut self, index: usize, mut compare: F) -> (&mut [T], &mut T, &mut [T]) {
            sort::select(self, index, &mut |a: &T, b: &T| compare(a, b) == Less)
        }

        pub fn select_nth_unstable_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, index: usize, mut f: F) -> (&mut [T], &mut T, &mut [T]) {
            sort::select(self, index, &mut |a: &T, b: &T| f(a).lt(&f(b)))
        }

        // Owned copies.

        pub fn to_vec(&self) -> Vec<T>
        where
            T: Clone,
        {
            self.to_vec_in(Global)
        }

        #[unstable(feature = "allocator_ext")]
        pub fn to_vec_in<A: Allocator>(&self, alloc: A) -> Vec<T, A>
        where
            T: Clone,
        {
            let mut all = Vec::with_capacity_in(self.len(), alloc);
            if mem::__clones_trivially::<T>() {
                unsafe {
                    ptr::copy_nonoverlapping(self.as_ptr(), all.as_mut_ptr(), self.len());
                    all.set_len(self.len());
                }
            } else {
                for element in self {
                    all.push(element.clone());
                }
            }
            all
        }

        /// The vector takes the allocation.
        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn into_vec<A: Allocator>(self: Box<Self, A>) -> Vec<T, A> {
            let (raw, alloc) = Box::into_raw_with_allocator(self);
            let len = raw.len();
            unsafe { Vec::from_raw_parts_in(raw.cast(), len, len, alloc) }
        }

        pub fn repeat(&self, n: usize) -> Vec<T>
        where
            T: Copy,
        {
            let total = self.len().checked_mul(n).expect("capacity overflow");
            let mut all = Vec::with_capacity(total);
            if total > 0 {
                all.extend_from_slice(self);
                unsafe {
                    ptr::__repeat(all.as_mut_ptr(), self.len(), total);
                    all.set_len(total);
                }
            }
            all
        }

        pub fn concat<Item: ?Sized>(&self) -> <[T] as Concat<Item>>::Output
        where
            [T]: Concat<Item>,
        {
            Concat::concat(self)
        }

        pub fn join<Separator>(&self, sep: Separator) -> <[T] as Join<Separator>>::Output
        where
            [T]: Join<Separator>,
        {
            Join::join(self, sep)
        }

        pub fn connect<Separator>(&self, sep: Separator) -> <[T] as Join<Separator>>::Output
        where
            [T]: Join<Separator>,
        {
            Join::join(self, sep)
        }
    }

    impl [u8] {
        // Slices of bytes.

        pub const fn is_ascii(&self) -> bool {
            ascii::len(self) == self.len()
        }

        pub const fn eq_ignore_ascii_case(&self, other: &[u8]) -> bool {
            ascii::are_equal(self, other)
        }

        pub const fn make_ascii_uppercase(&mut self) {
            ascii::change_case(self, b'a');
        }

        pub const fn make_ascii_lowercase(&mut self) {
            ascii::change_case(self, b'A');
        }

        pub fn to_ascii_uppercase(&self) -> Vec<u8> {
            let mut all = self.to_vec();
            all.make_ascii_uppercase();
            all
        }

        pub fn to_ascii_lowercase(&self) -> Vec<u8> {
            let mut all = self.to_vec();
            all.make_ascii_lowercase();
            all
        }

        pub const fn trim_ascii_start(&self) -> &[u8] {
            let mut rest = self;
            while let [first, tail @ ..] = rest {
                if !first.is_ascii_whitespace() {
                    break;
                }
                rest = tail;
            }
            rest
        }

        pub const fn trim_ascii_end(&self) -> &[u8] {
            let mut rest = self;
            while let [head @ .., last] = rest {
                if !last.is_ascii_whitespace() {
                    break;
                }
                rest = head;
            }
            rest
        }

        pub const fn trim_ascii(&self) -> &[u8] {
            self.trim_ascii_start().trim_ascii_end()
        }

        pub fn escape_ascii(&self) -> EscapeAscii<'_> {
            EscapeAscii::new(self)
        }

        pub fn utf8_chunks(&self) -> crate::str::Utf8Chunks<'_> {
            crate::str::Utf8Chunks::__new(self)
        }
    }
}

/// Functions on ASCII bytes that take a word at a time.
mod __ascii_words {
    const BYTES: usize = size_of::<usize>();

    /// A word all of whose bytes are `byte`.
    const fn each(byte: u8) -> usize {
        usize::MAX / 0xff * byte as usize
    }

    /// The word with the 26 letters from `first` on in the other case.
    #[inline]
    const fn other_case(word: usize, first: u8) -> usize {
        // Bit 7 of a sum says whether the byte is `first` or more, and whether it is behind the
        // last letter. No sum carries into the next byte.
        let low = word & each(0x7f);
        let is_from_first = low + each(0x80 - first);
        let is_behind_last = low + each(0x80 - 26 - first);
        let letters = is_from_first & !is_behind_last & !word & each(0x80);
        word ^ letters >> 2
    }

    #[inline]
    const fn other_case_of(byte: u8, first: u8) -> u8 {
        if byte.wrapping_sub(first) < 26 { byte ^ 0x20 } else { byte }
    }

    /// How many bytes at the start are ASCII.
    pub const fn len(bytes: &[u8]) -> usize {
        let mut words = bytes.as_chunks::<BYTES>().0;
        while let [word, rest @ ..] = words {
            if usize::from_ne_bytes(*word) & each(0x80) != 0 {
                break;
            }
            words = rest;
        }
        let mut len = (bytes.len() / BYTES - words.len()) * BYTES;
        while len < bytes.len() && bytes[len] < 0x80 {
            len += 1;
        }
        len
    }

    /// Whether the bytes are equal if letters have the same case.
    pub const fn are_equal(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let ((mut a_words, a), (mut b_words, b)) = (a.as_chunks::<BYTES>(), b.as_chunks::<BYTES>());
        while let ([x, a_rest @ ..], [y, b_rest @ ..]) = (a_words, b_words) {
            let (x, y) = (usize::from_ne_bytes(*x), usize::from_ne_bytes(*y));
            if other_case(x, b'A') != other_case(y, b'A') {
                return false;
            }
            (a_words, b_words) = (a_rest, b_rest);
        }
        let mut i = 0;
        while i < a.len() {
            if other_case_of(a[i], b'A') != other_case_of(b[i], b'A') {
                return false;
            }
            i += 1;
        }
        true
    }

    /// Gives the letters from `first` on, `a` or `A`, the other case.
    pub const fn change_case(bytes: &mut [u8], first: u8) {
        let (mut words, last) = bytes.as_chunks_mut::<BYTES>();
        while let [word, rest @ ..] = words {
            *word = other_case(usize::from_ne_bytes(*word), first).to_ne_bytes();
            words = rest;
        }
        let mut i = 0;
        while i < last.len() {
            last[i] = other_case_of(last[i], first);
            i += 1;
        }
    }
}

/// Sorting. If a comparison panics, the slice has each of its elements exactly once.
mod __slice_sort {
    use crate::cmp;
    use crate::marker::Freeze;
    use crate::mem::{self, ManuallyDrop, MaybeUninit};
    use crate::ptr;
    use crate::vec::Vec;

    /// Up to this length elements are inserted one after the other.
    const SHORT: usize = 20;
    /// Up to this length [`sort_short`] sorts elements of a few words that no comparison changes.
    const MAX_SHORT: usize = 32;

    /// Whether [`sort_short`] sorts elements of the type without unpredictable branches.
    trait InRegisters {
        const IS: bool;
    }
    impl<T> InRegisters for T {
        default const IS: bool = false;
    }
    impl<T: Freeze> InRegisters for T {
        const IS: bool = size_of::<T>() <= 2 * size_of::<usize>();
    }

    const fn short_len<T>() -> usize {
        if <T as InRegisters>::IS { MAX_SHORT } else { SHORT }
    }

    /// The number of elements at the start that are sorted, and whether each is less than the one
    /// before.
    fn run<T>(v: &[T], less: &mut impl FnMut(&T, &T) -> bool) -> (usize, bool) {
        if v.len() < 2 {
            return (v.len(), false);
        }
        // SAFETY: both elements are in the slice.
        let mut is_down = |n: usize| unsafe { less(v.get_unchecked(n), v.get_unchecked(n - 1)) };
        let descends = is_down(1);
        let mut n = 2;
        if descends {
            while n < v.len() && is_down(n) {
                n += 1;
            }
        } else {
            while n < v.len() && !is_down(n) {
                n += 1;
            }
        }
        (n, descends)
    }

    /// Moves an element, which goes through registers if it has a few words.
    #[inline]
    unsafe fn move_to<T>(from: *const T, to: *mut T) {
        unsafe {
            if size_of::<T>() <= 2 * size_of::<usize>() {
                to.write(from.read());
            } else {
                ptr::copy_nonoverlapping(from, to, 1);
            }
        }
    }

    /// An element without a place in the slice, and the place that is open instead, where it goes
    /// in the end.
    struct Open<T> {
        element: ManuallyDrop<T>,
        place: *mut T,
    }
    impl<T> Open<T> {
        unsafe fn at(place: *mut T) -> Self {
            Open { element: ManuallyDrop::new(unsafe { place.read() }), place }
        }
    }
    impl<T> Drop for Open<T> {
        #[inline]
        fn drop(&mut self) {
            unsafe { ptr::copy_nonoverlapping(&*self.element, self.place, 1) }
        }
    }

    /// Sorts `v`, whose first `sorted` elements are sorted. There is at least one of them.
    fn insert<T>(v: &mut [T], sorted: usize, less: &mut impl FnMut(&T, &T) -> bool) {
        let first = v.as_mut_ptr();
        for i in sorted..v.len() {
            // SAFETY: the places are in the slice.
            unsafe {
                let mut before = first.add(i - 1);
                if !less(&*before.add(1), &*before) {
                    continue;
                }
                let mut open = Open::at(before.add(1));
                loop {
                    ptr::copy_nonoverlapping(before, open.place, 1);
                    open.place = before;
                    if before == first {
                        break;
                    }
                    before = before.sub(1);
                    if !less(&open.element, &*before) {
                        break;
                    }
                }
            }
        }
    }

    /// Sorts the parts that the divisions leave, and keeps the order of equal elements.
    fn sort_short<T>(v: &mut [T], less: &mut impl FnMut(&T, &T) -> bool) {
        let (len, half) = (v.len(), v.len() / 2);
        if len < 8 || !<T as InRegisters>::IS {
            return insert(v, cmp::min(len, 1), less);
        }
        let mut room = MaybeUninit::<[T; MAX_SHORT + 8]>::uninit();
        let (first, halves) = (v.as_mut_ptr(), room.as_mut_ptr().cast::<T>());
        // SAFETY: the slice has all elements until both halves are sorted in the other memory,
        // which has all of them from then on.
        unsafe {
            for (start, count) in [(0, half), (half, len - half)] {
                let (from, to) = (first.add(start), halves.add(start));
                let sorted = if count < 8 {
                    sort_four(from, to, less);
                    4
                } else {
                    let fours = halves.add(len);
                    sort_four(from, fours, less);
                    sort_four(from.add(4), fours.add(4), less);
                    if !merge_halves(fours, 8, to, less) {
                        return insert(v, 1, less);
                    }
                    8
                };
                for i in sorted..count {
                    let element = ManuallyDrop::new(from.add(i).read());
                    let mut open = to.add(i);
                    while open != to && less(&element, &*open.sub(1)) {
                        move_to(open.sub(1), open);
                        open = open.sub(1);
                    }
                    move_to(&*element, open);
                }
            }
            let back = CopyBack { from: halves, to: first, len };
            if merge_halves(halves, len, first, less) {
                mem::forget(back);
            } else {
                drop(back);
                insert(v, 1, less);
            }
        }
    }

    /// Copies elements that a panic would lose.
    struct CopyBack<T> {
        from: *const T,
        to: *mut T,
        len: usize,
    }
    impl<T> Drop for CopyBack<T> {
        fn drop(&mut self) {
            unsafe { ptr::copy_nonoverlapping(self.from, self.to, self.len) }
        }
    }

    /// Sorts four elements into other memory.
    #[inline]
    unsafe fn sort_four<T>(from: *const T, to: *mut T, less: &mut impl FnMut(&T, &T) -> bool) {
        unsafe {
            // Two pairs, `a` and `b`, `c` and `d`, are in order. Then the least of all is `a` or
            // `c`, and the greatest `b` or `d`.
            let is_down = less(&*from.add(1), &*from) as usize;
            let (a, b) = (from.add(is_down), from.add(1 - is_down));
            let is_down = less(&*from.add(3), &*from.add(2)) as usize;
            let (c, d) = (from.add(2 + is_down), from.add(3 - is_down));
            let (is_c_least, is_b_greatest) = (less(&*c, &*a), less(&*d, &*b));
            let least = if is_c_least { c } else { a };
            let greatest = if is_b_greatest { b } else { d };
            // The other two, in the order that equal elements keep.
            let other = if is_b_greatest { c } else { b };
            let left = if is_c_least { a } else { other };
            let other = if is_c_least { b } else { c };
            let right = if is_b_greatest { d } else { other };
            let is_down = less(&*right, &*left);
            move_to(least, to);
            move_to(if is_down { right } else { left }, to.add(1));
            move_to(if is_down { left } else { right }, to.add(2));
            move_to(greatest, to.add(3));
        }
    }

    /// Merges the sorted halves of `len` elements, of which the first is not the longer one, into
    /// other memory: the lesser elements from the front, and as many from the back. Returns
    /// whether both ends have met. They do unless the comparisons contradict each other.
    #[inline]
    unsafe fn merge_halves<T>(
        from: *const T,
        len: usize,
        to: *mut T,
        less: &mut impl FnMut(&T, &T) -> bool,
    ) -> bool {
        unsafe {
            let half = len / 2;
            let (mut left, mut right, mut front) = (from, from.add(half), to);
            // Each is one behind the last element that is left.
            let (mut left_end, mut right_end, mut back) = (right, from.add(len), to.add(len));
            for _ in 0..half {
                let is_right = less(&*right, &*left);
                move_to(if is_right { right } else { left }, front);
                right = right.add(is_right as usize);
                left = left.add(!is_right as usize);
                front = front.add(1);
                let is_left = less(&*right_end.sub(1), &*left_end.sub(1));
                back = back.sub(1);
                move_to(if is_left { left_end } else { right_end }.sub(1), back);
                left_end = left_end.sub(is_left as usize);
                right_end = right_end.sub(!is_left as usize);
            }
            if len % 2 != 0 {
                let is_left = left < left_end;
                move_to(if is_left { left } else { right }, front);
                left = left.add(is_left as usize);
                right = right.wrapping_add(!is_left as usize);
            }
            left == left_end && right == right_end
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
        if v.len() <= short_len::<T>() {
            return if sorted > v.len() / 2 { insert(v, sorted, less) } else { sort_short(v, less) };
        }
        let mut buffer = Vec::with_capacity(v.len());
        let buffer = buffer.spare_capacity_mut();
        if has_runs(v, less) {
            merge_sort(v, buffer, less);
        } else {
            quicksort_stable(v, buffer, 2 * v.len().ilog2(), less);
        }
    }

    /// Whether less than every eighth element or so breaks the order. The merges leave out the
    /// parts that are in order already.
    fn has_runs<T>(v: &[T], less: &mut impl FnMut(&T, &T) -> bool) -> bool {
        let mut breaks = 0;
        (1..v.len()).all(|i| {
            // SAFETY: both elements are in the slice.
            breaks += unsafe { less(v.get_unchecked(i), v.get_unchecked(i - 1)) } as usize;
            breaks <= SHORT + i / 8
        })
    }

    /// Sorts `v`; after `limit` divisions by merging.
    fn quicksort_stable<T>(
        mut v: &mut [T],
        buffer: &mut [MaybeUninit<T>],
        mut limit: u32,
        less: &mut impl FnMut(&T, &T) -> bool,
    ) {
        while v.len() > short_len::<T>() {
            if limit == 0 {
                return merge_sort(v, buffer, less);
            }
            limit -= 1;
            let pivot = pivot(v, less);
            let mid = divide_stable(v, pivot, false, buffer, |x, pivot| less(x, pivot));
            if mid == 0 {
                // The pivot is the least element, and those that equal it are in their places then.
                let mid = divide_stable(v, pivot, true, buffer, |x, pivot| !less(pivot, x));
                v = &mut v[mid..];
                continue;
            }
            let (left, right) = v.split_at_mut(mid);
            quicksort_stable(left, buffer, limit, less);
            v = right;
        }
        sort_short(v, less);
    }

    /// Moves the elements for which `is_left` holds with the one at `pivot` before the others, and
    /// returns their number. Both parts keep their order. The pivot itself goes left if
    /// `takes_pivot` says so.
    fn divide_stable<T>(
        v: &mut [T],
        pivot: usize,
        takes_pivot: bool,
        buffer: &mut [MaybeUninit<T>],
        mut is_left: impl FnMut(&T, &T) -> bool,
    ) -> usize {
        let len = v.len();
        let (from, to) = (v.as_mut_ptr(), buffer[..len].as_mut_ptr().cast::<T>());
        // SAFETY: the elements stay in the slice until the last comparison, but for the pivot,
        // which goes back if one of them panics. The places in the buffer are different ones.
        unsafe {
            let end = from.add(len);
            let mut middle = Open::at(from.add(pivot));
            // One part grows from the start of the buffer, the other one from its end. No branch
            // depends on a comparison, and only the count on the one before it.
            let (mut next, mut behind, mut count) = (from, to.add(len), 0);
            let mut place = |goes_left: bool| {
                behind = behind.sub(1);
                let part = if goes_left { to } else { behind };
                let place = part.add(count);
                count += goes_left as usize;
                place
            };
            while next != middle.place {
                let goes_left = is_left(&*next, &middle.element);
                move_to(next, place(goes_left));
                next = next.add(1);
            }
            let own = place(takes_pivot);
            next = next.add(1);
            while next != end {
                let goes_left = is_left(&*next, &middle.element);
                move_to(next, place(goes_left));
                next = next.add(1);
            }
            if count != 0 {
                middle.place = own;
                drop(middle);
                ptr::copy_nonoverlapping(to, from, count);
                let (mut last, mut open) = (to.add(len), from.add(count));
                while open != end {
                    last = last.sub(1);
                    ptr::copy_nonoverlapping(last, open, 1);
                    open = open.add(1);
                }
            }
            count
        }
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

    /// Merges the sorted parts before and behind `mid`. The first one goes to the buffer.
    fn merge<T>(
        v: &mut [T],
        mid: usize,
        buffer: &mut [MaybeUninit<T>],
        less: &mut impl FnMut(&T, &T) -> bool,
    ) {
        /// The elements that are left in the buffer, and the open places for them.
        struct Rest<T> {
            next: *const T,
            end: *const T,
            place: *mut T,
        }
        impl<T> Drop for Rest<T> {
            fn drop(&mut self) {
                unsafe {
                    let count = self.end.offset_from_unsigned(self.next);
                    ptr::copy_nonoverlapping(self.next, self.place, count);
                }
            }
        }
        // SAFETY: there are as many open places as elements in the buffer. They end where the
        // rest of the second part begins.
        unsafe {
            let (place, next) = (v.as_mut_ptr(), buffer.as_mut_ptr().cast::<T>());
            ptr::copy_nonoverlapping(place, next, mid);
            let mut rest = Rest { next, end: next.add(mid), place };
            let (mut second, end) = (place.add(mid).cast_const(), place.add(v.len()).cast_const());
            while rest.next != rest.end && second != end {
                let is_second = less(&*second, &*rest.next);
                let from = if is_second { second } else { rest.next };
                ptr::copy_nonoverlapping(from, rest.place, 1);
                rest.place = rest.place.add(1);
                second = second.add(is_second as usize);
                rest.next = rest.next.add(!is_second as usize);
            }
        }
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
        while v.len() > short_len::<T>() {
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
        sort_short(v, less);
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
        let (first, others) = v.split_first_mut().unwrap();
        // SAFETY: the first element goes back to its place.
        let pivot = unsafe { Open::at(first) };
        let mid = match is_least {
            true => partition(others, |x| !less(&pivot.element, x)),
            false => partition(others, |x| less(x, &pivot.element)),
        };
        drop(pivot);
        v.swap(0, mid);
        (mid, is_least)
    }

    /// Moves the elements for which `is_left` holds before the others, and returns their number.
    /// No branch depends on the result.
    fn partition<T>(v: &mut [T], mut is_left: impl FnMut(&T) -> bool) -> usize {
        if v.is_empty() {
            return 0;
        }
        // SAFETY: all places are in the slice. The open one is the last that was looked at, behind
        // the elements of the right side, the first of which moves there.
        unsafe {
            let (first, end) = (v.as_mut_ptr(), v.as_mut_ptr().add(v.len()));
            let mut open = Open::at(first);
            let (mut next, mut right) = (first.add(1), first);
            while next != end {
                let goes_left = is_left(&*next);
                swap_through(right, next, open.place);
                open.place = next;
                right = right.add(goes_left as usize);
                next = next.add(1);
            }
            let goes_left = is_left(&open.element);
            ptr::copy(right, open.place, 1);
            open.place = right;
            right.offset_from_unsigned(first) + goes_left as usize
        }
    }

    /// Moves the element at `right` to `open`, and the one at `next` to `right`. Elements of a few
    /// words are read first, so that `next` is read once with a comparison before.
    #[inline]
    unsafe fn swap_through<T>(right: *mut T, next: *const T, open: *mut T) {
        unsafe {
            if size_of::<T>() <= 2 * size_of::<usize>() {
                let element = next.read();
                open.write(right.read());
                right.write(element);
            } else {
                ptr::copy(right, open, 1);
                ptr::copy_nonoverlapping(next, right, 1);
            }
        }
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
                #[rustc_const_unstable(feature = "const_slice_make_iter")]
                pub const fn remainder(&self) -> &'a [T] {
                    self.rem
                }
            }
            impl<'a, T> $exclusive<'a, T> {
                #[rustc_const_unstable(feature = "const_slice_make_iter")]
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
        inner: FlatMap<Iter<'a, u8>, EscapeDefault, fn(&u8) -> EscapeDefault>,
    }

    impl<'a> EscapeAscii<'a> {
        pub(crate) fn new(bytes: &'a [u8]) -> Self {
            let escape = |byte: &u8| crate::ascii::escape_default(*byte);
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
