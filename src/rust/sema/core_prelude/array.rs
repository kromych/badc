/// Arrays. A function here whose first parameter is the array is a method of `[T; N]`.
#[cfg(badc_next)]
pub mod array {
    use crate::borrow::{Borrow, BorrowMut};
    use crate::fmt;
    use crate::iter::{
        DoubleEndedIterator, ExactSizeIterator, FusedIterator, IntoIterator, Iterator, remaining,
        repeat_n,
    };
    use crate::mem::{ManuallyDrop, MaybeUninit};
    use crate::num::NonZero;
    use crate::ops::{ControlFlow, FromResidual, Range, Residual, Try};
    use crate::ptr;
    use crate::slice;

    #[derive(Debug, Copy, Clone)]
    pub struct TryFromSliceError(());

    impl fmt::Display for TryFromSliceError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad("could not convert slice to array")
        }
    }

    impl crate::error::Error for TryFromSliceError {}

    const impl From<!> for TryFromSliceError {
        fn from(x: !) -> TryFromSliceError {
            x
        }
    }

    const impl<'a, T, const N: usize> TryFrom<&'a [T]> for &'a [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &'a [T]) -> Result<&'a [T; N], TryFromSliceError> {
            if slice.len() == N {
                Ok(unsafe { &*slice.as_ptr().cast() })
            } else {
                Err(TryFromSliceError(()))
            }
        }
    }

    const impl<'a, T, const N: usize> TryFrom<&'a mut [T]> for &'a mut [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &'a mut [T]) -> Result<&'a mut [T; N], TryFromSliceError> {
            if slice.len() == N {
                Ok(unsafe { &mut *slice.as_mut_ptr().cast() })
            } else {
                Err(TryFromSliceError(()))
            }
        }
    }

    const impl<T, const N: usize> Borrow<[T]> for [T; N] {
        fn borrow(&self) -> &[T] {
            self
        }
    }
    const impl<T, const N: usize> BorrowMut<[T]> for [T; N] {
        fn borrow_mut(&mut self) -> &mut [T] {
            self
        }
    }
    const impl<T: Copy, const N: usize> TryFrom<&[T]> for [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &[T]) -> Result<[T; N], TryFromSliceError> {
            <&Self>::try_from(slice).copied()
        }
    }

    const impl<T: Copy, const N: usize> TryFrom<&mut [T]> for [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &mut [T]) -> Result<[T; N], TryFromSliceError> {
            <Self>::try_from(&*slice)
        }
    }

    pub const fn from_ref<T>(s: &T) -> &[T; 1] {
        unsafe { &*ptr::from_ref(s).cast() }
    }

    pub const fn from_mut<T>(s: &mut T) -> &mut [T; 1] {
        unsafe { &mut *ptr::from_mut(s).cast() }
    }

    pub fn from_fn<T, const N: usize, F: FnMut(usize) -> T>(mut f: F) -> [T; N] {
        let mut items = IntoIter::empty();
        while items.end < N {
            let x = f(items.end);
            unsafe { items.push(x) };
        }
        unsafe { items.into_array() }
    }

    /// The type that wraps an array of outputs the way `R` wraps one.
    type Wrap<R, const N: usize> =
        <<R as Try>::Residual as Residual<[<R as Try>::Output; N]>>::TryType;

    pub const fn try_from_fn<R, const N: usize, F>(mut f: F) -> Wrap<R, N>
    where
        R: Try<Residual: Residual<[R::Output; N]>>,
        F: FnMut(usize) -> R,
    {
        let mut items = IntoIter::empty();
        while items.end < N {
            match f(items.end).branch() {
                ControlFlow::Continue(x) => unsafe { items.push(x) },
                ControlFlow::Break(r) => return FromResidual::from_residual(r),
            }
        }
        Try::from_output(unsafe { items.into_array() })
    }

    pub fn repeat<T: Clone, const N: usize>(val: T) -> [T; N] {
        let mut items = repeat_n(val, N);
        from_fn(|_| unsafe { items.next().unwrap_unchecked() })
    }

    pub fn map<T, const N: usize, F: FnMut(T) -> U, U>(array: [T; N], mut f: F) -> [U; N] {
        let mut items = array.into_iter();
        from_fn(|_| f(unsafe { items.next().unwrap_unchecked() }))
    }

    pub const fn try_map<T, const N: usize, R>(array: [T; N], mut f: impl FnMut(T) -> R) -> Wrap<R, N>
    where
        R: Try<Residual: Residual<[R::Output; N]>>,
    {
        let mut items = array.into_iter();
        try_from_fn(|_| f(unsafe { items.next().unwrap_unchecked() }))
    }

    pub const fn as_slice<T, const N: usize>(array: &[T; N]) -> &[T] {
        array
    }

    pub const fn as_mut_slice<T, const N: usize>(array: &mut [T; N]) -> &mut [T] {
        array
    }

    pub const fn each_ref<T, const N: usize>(array: &[T; N]) -> [&T; N] {
        from_fn(|i| &array[i])
    }

    pub const fn each_mut<T, const N: usize>(array: &mut [T; N]) -> [&mut T; N] {
        let first = array.as_mut_ptr();
        from_fn(|i| unsafe { &mut *first.add(i) })
    }

    /// The next `N` items, or those that are left.
    pub(crate) fn fill<I: Iterator, const N: usize>(
        iter: &mut I,
    ) -> Result<[I::Item; N], IntoIter<I::Item, N>> {
        let mut items = IntoIter::empty();
        while items.end < N {
            match iter.next() {
                Some(x) => unsafe { items.push(x) },
                None => return Err(items),
            }
        }
        Ok(unsafe { items.into_array() })
    }

    /// The last `count` items in their order, or those that are left. They are `Ok` if `N` of
    /// them were found.
    pub(crate) fn fill_back<I: DoubleEndedIterator, const N: usize>(
        iter: &mut I,
        count: usize,
    ) -> Result<[I::Item; N], IntoIter<I::Item, N>> {
        let mut items = IntoIter::<I::Item, N>::empty();
        (items.start, items.end) = (N, N);
        while N - items.start < count
            && let Some(x) = iter.next_back()
        {
            items.start -= 1;
            unsafe { items.first().add(items.start).write(x) };
        }
        if items.start == 0 { Ok(unsafe { items.into_array() }) } else { Err(items) }
    }

    pub struct IntoIter<T, const N: usize> {
        items: [MaybeUninit<T>; N],
        /// The items from `start` to `end` are present.
        start: usize,
        end: usize,
    }

    impl<T, const N: usize> IntoIter<T, N> {
        pub fn new(array: [T; N]) -> Self {
            array.into_iter()
        }
        #[unstable(feature = "array_into_iter_constructors")]
        pub const unsafe fn new_unchecked(
            buffer: [MaybeUninit<T>; N],
            initialized: Range<usize>,
        ) -> Self {
            IntoIter { items: buffer, start: initialized.start, end: initialized.end }
        }
        #[unstable(feature = "array_into_iter_constructors")]
        pub const fn empty() -> Self {
            let items = MaybeUninit::<[MaybeUninit<T>; N]>::uninit();
            unsafe { Self::new_unchecked(items.assume_init(), 0..0) }
        }
        pub fn as_slice(&self) -> &[T] {
            let first = self.items.as_ptr().cast::<T>();
            unsafe { slice::from_raw_parts(first.add(self.start), self.end - self.start) }
        }
        pub fn as_mut_slice(&mut self) -> &mut [T] {
            unsafe { slice::from_raw_parts_mut(self.first().add(self.start), self.len()) }
        }
        fn first(&mut self) -> *mut T {
            self.items.as_mut_ptr().cast()
        }
        unsafe fn push(&mut self, x: T) {
            unsafe { self.first().add(self.end).write(x) };
            self.end += 1;
        }
        /// The whole array, all items of which must be present.
        unsafe fn into_array(self) -> [T; N] {
            let this = ManuallyDrop::new(self);
            unsafe { this.items.as_ptr().cast::<[T; N]>().read() }
        }
    }

    impl<'a, T, const N: usize> IntoIterator for &'a [T; N] {
        type Item = &'a T;
        type IntoIter = crate::slice::Iter<'a, T>;
        #[inline]
        fn into_iter(self) -> crate::slice::Iter<'a, T> {
            self.iter()
        }
    }
    impl<'a, T, const N: usize> IntoIterator for &'a mut [T; N] {
        type Item = &'a mut T;
        type IntoIter = crate::slice::IterMut<'a, T>;
        #[inline]
        fn into_iter(self) -> crate::slice::IterMut<'a, T> {
            self.iter_mut()
        }
    }
    impl<T, const N: usize> IntoIterator for [T; N] {
        type Item = T;
        type IntoIter = IntoIter<T, N>;
        fn into_iter(self) -> IntoIter<T, N> {
            let this = ManuallyDrop::new(self);
            let items = ptr::from_ref(&*this).cast::<[MaybeUninit<T>; N]>();
            unsafe { IntoIter::new_unchecked(items.read(), 0..N) }
        }
    }

    impl<T, const N: usize> Iterator for IntoIter<T, N> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            if self.start == self.end {
                return None;
            }
            let i = self.start;
            self.start += 1;
            Some(unsafe { self.first().add(i).read() })
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.len(), Some(self.len()))
        }
        fn count(self) -> usize {
            self.len()
        }
        fn last(mut self) -> Option<T> {
            self.next_back()
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let there = n.min(self.len());
            let gone = ptr::from_mut(&mut self.as_mut_slice()[..there]);
            self.start += there;
            unsafe { gone.drop_in_place() };
            remaining(n - there)
        }
    }

    impl<T, const N: usize> DoubleEndedIterator for IntoIter<T, N> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            if self.start == self.end {
                return None;
            }
            self.end -= 1;
            let i = self.end;
            Some(unsafe { self.first().add(i).read() })
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let there = n.min(self.len());
            let keep = self.len() - there;
            let gone = ptr::from_mut(&mut self.as_mut_slice()[keep..]);
            self.end -= there;
            unsafe { gone.drop_in_place() };
            remaining(n - there)
        }
    }

    impl<T, const N: usize> ExactSizeIterator for IntoIter<T, N> {
        fn len(&self) -> usize {
            self.end - self.start
        }
        fn is_empty(&self) -> bool {
            self.start == self.end
        }
    }

    impl<T, const N: usize> FusedIterator for IntoIter<T, N> {}

    impl<T, const N: usize> Drop for IntoIter<T, N> {
        fn drop(&mut self) {
            unsafe { ptr::from_mut(self.as_mut_slice()).drop_in_place() }
        }
    }

    impl<T, const N: usize> Default for IntoIter<T, N> {
        fn default() -> Self {
            Self::empty()
        }
    }

    impl<T: Clone, const N: usize> Clone for IntoIter<T, N> {
        fn clone(&self) -> Self {
            let mut items = Self::empty();
            while items.end < self.len() {
                let x = self.as_slice()[items.end].clone();
                unsafe { items.push(x) };
            }
            items
        }
    }

    impl<T: fmt::Debug, const N: usize> fmt::Debug for IntoIter<T, N> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoIter").field(&self.as_slice()).finish()
        }
    }
}
