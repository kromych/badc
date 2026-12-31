/// Indexing of slices and strings.
mod __index {
    use crate::alloc::Allocator;
    use crate::ops::{self, Bound};
    use crate::option::Option::{self, None, Some};
    use crate::range;
    use crate::result::Result::{self, Err, Ok};

    #[diagnostic::on_unimplemented(
        message = "the type `{T}` cannot be indexed by `{Self}`",
        note = "a slice has elements at a `usize` and parts at ranges of `usize`, and a string only parts",
    )]
    pub impl(crate) trait SliceIndex<T: ?Sized> {
        type Output: ?Sized;
        fn get(self, slice: &T) -> Option<&Self::Output>;
        fn get_mut(self, slice: &mut T) -> Option<&mut Self::Output>;
        unsafe fn get_unchecked(self, slice: *const T) -> *const Self::Output;
        unsafe fn get_unchecked_mut(self, slice: *mut T) -> *mut Self::Output;
        #[track_caller]
        fn index(self, slice: &T) -> &Self::Output;
        #[track_caller]
        fn index_mut(self, slice: &mut T) -> &mut Self::Output;
    }

    const impl<T> SliceIndex<[T]> for usize {
        type Output = T;
        #[inline]
        fn get(self, slice: &[T]) -> Option<&T> {
            if self < slice.len() { Some(unsafe { &*slice.as_ptr().add(self) }) } else { None }
        }
        #[inline]
        fn get_mut(self, slice: &mut [T]) -> Option<&mut T> {
            if self < slice.len() { Some(unsafe { &mut *slice.as_mut_ptr().add(self) }) } else { None }
        }
        #[inline]
        #[badc_checked]
        unsafe fn get_unchecked(self, slice: *const [T]) -> *const T {
            __requires!(
                self < slice.len(),
                "slice::get_unchecked requires that the index is within the slice",
            );
            unsafe { (slice as *const T).add(self) }
        }
        #[inline]
        #[badc_checked]
        unsafe fn get_unchecked_mut(self, slice: *mut [T]) -> *mut T {
            __requires!(
                self < slice.len(),
                "slice::get_unchecked_mut requires that the index is within the slice",
            );
            unsafe { (slice as *mut T).add(self) }
        }
        // The compiler indexes a slice with a `usize` itself.
        #[inline]
        #[track_caller]
        fn index(self, slice: &[T]) -> &T {
            &(*slice)[self]
        }
        #[inline]
        #[track_caller]
        fn index_mut(self, slice: &mut [T]) -> &mut T {
            &mut (*slice)[self]
        }
    }

    /// What ranges select a part of.
    pub(crate) trait Sequence {
        /// The names of the module and of the type, for messages.
        const NAMES: (&'static str, &'static str);
        /// The number of elements, or of bytes.
        fn count(&self) -> usize;
        /// Whether a part can start or end at a position up to `count`.
        fn splits_at(&self, at: usize) -> bool;
        unsafe fn part(this: *const Self, start: usize, end: usize) -> *const Self;
        /// Panics with the reason why there is no such part.
        #[track_caller]
        fn fail(&self, start: usize, end: usize) -> !;
    }

    impl<T> Sequence for [T] {
        const NAMES: (&'static str, &'static str) = ("slice", "slice");
        #[inline(always)]
        fn count(&self) -> usize {
            self.len()
        }
        #[inline(always)]
        fn splits_at(&self, _: usize) -> bool {
            true
        }
        #[inline(always)]
        unsafe fn part(this: *const [T], start: usize, end: usize) -> *const [T] {
            unsafe { crate::ptr::slice_from_raw_parts((this as *const T).add(start), end - start) }
        }
        #[cold]
        #[track_caller]
        fn fail(&self, start: usize, end: usize) -> ! {
            no_part(start, end, self.len())
        }
    }

    impl Sequence for str {
        const NAMES: (&'static str, &'static str) = ("str", "string slice");
        #[inline(always)]
        fn count(&self) -> usize {
            self.len()
        }
        #[inline]
        fn splits_at(&self, at: usize) -> bool {
            self.is_char_boundary(at)
        }
        #[inline(always)]
        unsafe fn part(this: *const str, start: usize, end: usize) -> *const str {
            unsafe { <[u8]>::part(this as *const [u8], start, end) as *const str }
        }
        #[cold]
        #[track_caller]
        fn fail(&self, start: usize, end: usize) -> ! {
            let len = self.len();
            if start > len {
                panic!("start byte index {start} is out of bounds for string of length {len}");
            }
            if end > len {
                panic!("end byte index {end} is out of bounds for string of length {len}");
            }
            if start > end {
                panic!("byte range starts at {start} but ends at {end}");
            }
            for (name, at) in [("start", start), ("end", end)] {
                if self.is_char_boundary(at) {
                    continue;
                }
                let range = self.floor_char_boundary(at)..self.ceil_char_boundary(at);
                let c = self[range.start..].chars().next().unwrap();
                panic!(
                    "{name} byte index {at} is not a char boundary; it is inside {c:?} (bytes {range:?} of string)"
                );
            }
            panic!("end byte index {end} is out of bounds for string of length {len}");
        }
    }

    /// The start and the end of a range; `Err` if it is not within a sequence.
    type Span = Result<(usize, usize), (usize, usize)>;

    #[inline(always)]
    fn span(start: usize, end: usize, len: usize) -> Span {
        if start <= end && end <= len { Ok((start, end)) } else { Err((start, end)) }
    }

    #[inline]
    fn inclusive(start: usize, last: usize, exhausted: bool, len: usize) -> Span {
        if last >= len {
            return Err((start, last));
        }
        let end = last + 1;
        span(if exhausted { end } else { start }, end, len)
    }

    fn bounds((start, end): (Bound<usize>, Bound<usize>), len: usize) -> Span {
        let end = match end {
            Bound::Included(last) if last >= len => return Err((0, last)),
            Bound::Included(last) => last + 1,
            Bound::Excluded(end) if end > len => return Err((0, end)),
            Bound::Excluded(end) => end,
            Bound::Unbounded => len,
        };
        match start {
            Bound::Included(start) => span(start, end, len),
            Bound::Excluded(before) if before >= end => Err((before, end)),
            Bound::Excluded(before) => Ok((before + 1, end)),
            Bound::Unbounded => Ok((0, end)),
        }
    }

    /// Panics with the reason why a slice of `len` elements has no part `start..end`.
    #[cold]
    #[track_caller]
    fn no_part(start: usize, end: usize, len: usize) -> ! {
        if start > len {
            panic!("range start index {start} out of range for slice of length {len}");
        }
        if start > end && end <= len {
            panic!("slice index starts at {start} but ends at {end}");
        }
        panic!("range end index {end} out of range for slice of length {len}");
    }

    fn select<R: ops::RangeBounds<usize>>(range: R, len: usize) -> Span {
        bounds((range.start_bound().copied(), range.end_bound().copied()), len)
    }

    /// The part of a slice of `bounds.end` elements that `range` selects.
    #[track_caller]
    #[unstable(feature = "slice_range")]
    pub fn range<R: ops::RangeBounds<usize>>(range: R, bounds: ops::RangeTo<usize>) -> ops::Range<usize> {
        match select(range, bounds.end) {
            Ok((start, end)) => start..end,
            Err((start, end)) => no_part(start, end, bounds.end),
        }
    }

    #[unstable(feature = "slice_range")]
    pub fn try_range<R>(range: R, bounds: ops::RangeTo<usize>) -> Option<ops::Range<usize>>
    where
        R: ops::RangeBounds<usize>,
    {
        let (start, end) = select(range, bounds.end).ok()?;
        Some(start..end)
    }

    #[inline]
    fn part<S: Sequence + ?Sized>(slice: &S, span: Span) -> Option<*const S> {
        let (start, end) = span.ok()?;
        let is_part = slice.splits_at(start) && slice.splits_at(end);
        // SAFETY: the range is within the sequence.
        if is_part { Some(unsafe { S::part(slice, start, end) }) } else { None }
    }

    #[inline]
    #[track_caller]
    fn part_or_fail<S: Sequence + ?Sized>(slice: &S, span: Span) -> *const S {
        match (part(slice, span), span) {
            (Some(part), _) => part,
            (None, Ok((start, end)) | Err((start, end))) => slice.fail(start, end),
        }
    }

    macro_rules! ranges {
        ($($range:ty, $r:ident $len:ident => $span:expr;)*) => { $(
            impl<S: Sequence + ?Sized> SliceIndex<S> for $range {
                type Output = S;
                #[inline]
                fn get(self, slice: &S) -> Option<&S> {
                    let ($r, $len) = (self, slice.count());
                    let part = part(slice, $span)?;
                    Some(unsafe { &*part })
                }
                #[inline]
                fn get_mut(self, slice: &mut S) -> Option<&mut S> {
                    let ($r, $len) = (self, slice.count());
                    let part = part(slice, $span)?;
                    Some(unsafe { &mut *(part as *mut S) })
                }
                #[inline]
                #[badc_checked]
                unsafe fn get_unchecked(self, slice: *const S) -> *const S {
                    let ($r, $len) = (self, unsafe { (*slice).count() });
                    let (start, end) = match $span {
                        Ok(span) | Err(span) => span,
                    };
                    __requires!(
                        start <= end && end <= unsafe { (*slice).count() },
                        "{0}::get_unchecked requires that the range is within the {1}",
                        S::NAMES.0,
                        S::NAMES.1,
                    );
                    unsafe { S::part(slice, start, end) }
                }
                #[inline]
                #[badc_checked]
                unsafe fn get_unchecked_mut(self, slice: *mut S) -> *mut S {
                    let ($r, $len) = (self.clone(), unsafe { (*slice).count() });
                    __requires!(
                        matches!($span, Ok((start, end)) if start <= end && end <= unsafe { (*slice).count() }),
                        "{0}::get_unchecked_mut requires that the range is within the {1}",
                        S::NAMES.0,
                        S::NAMES.1,
                    );
                    unsafe { SliceIndex::<S>::get_unchecked(self, slice as *const S) as *mut S }
                }
                #[inline]
                #[track_caller]
                fn index(self, slice: &S) -> &S {
                    let ($r, $len) = (self, slice.count());
                    unsafe { &*part_or_fail(slice, $span) }
                }
                #[inline]
                #[track_caller]
                fn index_mut(self, slice: &mut S) -> &mut S {
                    let ($r, $len) = (self, slice.count());
                    unsafe { &mut *(part_or_fail(slice, $span) as *mut S) }
                }
            }
        )* };
    }
    ranges! {
        ops::Range<usize>, r len => span(r.start, r.end, len);
        ops::RangeTo<usize>, r len => span(0, r.end, len);
        ops::RangeFrom<usize>, r len => span(r.start, len, len);
        ops::RangeFull, _r len => span(0, len, len);
        ops::RangeInclusive<usize>, r len => inclusive(r.start, r.end, r.exhausted, len);
        ops::RangeToInclusive<usize>, r len => inclusive(0, r.end, false, len);
        range::Range<usize>, r len => span(r.start, r.end, len);
        range::RangeFrom<usize>, r len => span(r.start, len, len);
        range::RangeInclusive<usize>, r len => inclusive(r.start, r.last, false, len);
        range::RangeToInclusive<usize>, r len => inclusive(0, r.last, false, len);
        (Bound<usize>, Bound<usize>), r len => bounds(r, len);
    }

    macro_rules! containers {
        ($([$($params:tt)*] $container:ty, $slice:ty;)*) => { $(
            impl<$($params)* I: SliceIndex<$slice>> ops::Index<I> for $container {
                type Output = I::Output;
                #[inline(always)]
                #[track_caller]
                fn index(&self, index: I) -> &I::Output {
                    let slice: &$slice = self;
                    SliceIndex::index(index, slice)
                }
            }
            impl<$($params)* I: SliceIndex<$slice>> ops::IndexMut<I> for $container {
                #[inline(always)]
                #[track_caller]
                fn index_mut(&mut self, index: I) -> &mut I::Output {
                    let slice: &mut $slice = self;
                    SliceIndex::index_mut(index, slice)
                }
            }
        )* };
    }
    containers! {
        [T,] [T], [T];
        [T, A: Allocator,] crate::vec::Vec<T, A>, [T];
        [] str, str;
        [] crate::string::String, str;
    }

    const impl<T, I, const N: usize> ops::Index<I> for [T; N]
    where
        [T]: ops::Index<I>,
    {
        type Output = <[T] as ops::Index<I>>::Output;
        #[inline(always)]
        #[track_caller]
        fn index(&self, index: I) -> &Self::Output {
            ops::Index::index(self as &[T], index)
        }
    }
    const impl<T, I, const N: usize> ops::IndexMut<I> for [T; N]
    where
        [T]: ops::IndexMut<I>,
    {
        #[inline(always)]
        #[track_caller]
        fn index_mut(&mut self, index: I) -> &mut Self::Output {
            ops::IndexMut::index_mut(self as &mut [T], index)
        }
    }
}
