/// Impls that connect types of different modules.
#[cfg(badc_next)]
mod __impls {
    use crate::borrow::{Cow, ToOwned};
    use crate::boxed::Box;
    use crate::cell::{Cell, LazyCell};
    use crate::cmp::Ordering;
    use crate::convert::{AsMut, AsRef, From, TryFrom};
    use crate::fmt;
    use crate::future::{Future, Pending, PollFn, Ready};
    use crate::hash::{Hash, Hasher};
    use crate::mem::{DropGuard, ManuallyDrop, MaybeUninit};
    use crate::num::TryFromIntError;
    use crate::ops::{ControlFlow, Deref, DerefMut};
    use crate::pin::Pin;
    use crate::rc::Rc;
    use crate::ffi::{CStr, CString, IntoStringError, NulError};
    use crate::iter::{FusedIterator, StepBy, TrustedLen};
    use crate::string::{self, FromUtf8Error, FromUtf16Error, String};
    use crate::sync::Arc;
    use crate::sync::atomic::{self, AtomicPtr};
    use crate::task::{Context, Poll};
    use crate::vec::Vec;

    impl<'a, T> From<Cow<'a, [T]>> for Vec<T>
    where
        [T]: ToOwned<Owned = Vec<T>>,
    {
        fn from(s: Cow<'a, [T]>) -> Self {
            s.into_owned()
        }
    }
    impl<T: Clone, const N: usize> From<&[T; N]> for Vec<T> {
        fn from(s: &[T; N]) -> Self {
            Self::from(s.as_slice())
        }
    }
    impl<T: Clone, const N: usize> From<&mut [T; N]> for Vec<T> {
        fn from(s: &mut [T; N]) -> Self {
            Self::from(s.as_slice())
        }
    }
    impl<T, const N: usize> TryFrom<Vec<T>> for Box<[T; N]> {
        type Error = Vec<T>;
        fn try_from(vec: Vec<T>) -> Result<Self, Vec<T>> {
            match vec.len() == N {
                true => Ok(unsafe { Box::from_raw(Box::into_raw(vec.into_boxed_slice()).cast()) }),
                false => Err(vec),
            }
        }
    }
    impl TryFrom<Vec<u8>> for String {
        type Error = FromUtf8Error;
        fn try_from(bytes: Vec<u8>) -> Result<Self, FromUtf8Error> {
            Self::from_utf8(bytes)
        }
    }
    impl TryFrom<CString> for String {
        type Error = IntoStringError;
        fn try_from(text: CString) -> Result<Self, IntoStringError> {
            text.into_string()
        }
    }
    impl crate::str::FromStr for CString {
        type Err = NulError;
        fn from_str(text: &str) -> Result<Self, NulError> {
            Self::new(text)
        }
    }
    impl crate::ops::Index<crate::range::RangeFrom<usize>> for CStr {
        type Output = CStr;
        fn index(&self, range: crate::range::RangeFrom<usize>) -> &CStr {
            &self[range.start..]
        }
    }
    impl<I: FusedIterator> FusedIterator for StepBy<I> {}
    impl FusedIterator for crate::ascii::EscapeDefault {}
    impl fmt::Debug for string::Drain<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Drain").field(&self.as_str()).finish()
        }
    }

    /// The units of a text in UTF-16 with this order of bytes, and whether a byte is left over.
    fn units(
        bytes: &[u8],
        unit: fn([u8; 2]) -> u16,
    ) -> (impl Iterator<Item = u16> + '_, bool) {
        let (pairs, rest) = bytes.as_chunks::<2>();
        (pairs.iter().map(move |pair| unit(*pair)), !rest.is_empty())
    }
    macro_rules! utf16 {
        ($($name:ident $lossy:ident $unit:ident;)*) => {
            impl String {
                $(
                    pub fn $name(v: &[u8]) -> Result<String, FromUtf16Error> {
                        let (units, is_odd) = units(v, u16::$unit);
                        let text = char::decode_utf16(units).collect::<Result<String, _>>();
                        match text {
                            Ok(text) if !is_odd => Ok(text),
                            _ => Err(FromUtf16Error::__new()),
                        }
                    }
                    pub fn $lossy(v: &[u8]) -> String {
                        let (units, is_odd) = units(v, u16::$unit);
                        let chars = char::decode_utf16(units);
                        let chars = chars.map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER));
                        let mut text: String = chars.collect();
                        if is_odd {
                            text.push(char::REPLACEMENT_CHARACTER);
                        }
                        text
                    }
                )*
            }
        };
    }
    utf16! {
        from_utf16le from_utf16le_lossy from_le_bytes;
        from_utf16be from_utf16be_lossy from_be_bytes;
    }
    impl FromUtf8Error {
        pub fn into_utf8_lossy(self) -> String {
            String::from_utf8_lossy(&self.into_bytes()).into_owned()
        }
    }

    impl<T> Vec<T> {
        pub fn insert_mut(&mut self, index: usize, element: T) -> &mut T {
            self.insert(index, element);
            &mut self[index]
        }
    }
    impl<T, const N: usize> Vec<[T; N]> {
        pub fn into_flattened(self) -> Vec<T> {
            let (start, len, capacity) = self.into_raw_parts();
            let len = match size_of::<T>() {
                0 => {
                    len.checked_mul(N).expect("the product of vec len and N shouldn't overflow")
                }
                _ => len * N,
            };
            let capacity = if size_of::<T>() == 0 { usize::MAX } else { capacity * N };
            // SAFETY: the memory has the same size and alignment for the elements of the arrays.
            unsafe { Vec::from_raw_parts(start.cast(), len, capacity) }
        }
    }
    impl fmt::Debug for crate::alloc::Layout {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let align = self.align();
            let align = fmt::from_fn(|f| write!(f, "{align} (1 << {})", align.trailing_zeros()));
            f.debug_struct("Layout").field("size", &self.size()).field("align", &align).finish()
        }
    }
    impl crate::alloc::Layout {
        pub const fn repeat_packed(&self, n: usize) -> Result<Self, crate::alloc::LayoutError> {
            // More than any layout can have, if the product overflows.
            let size = match self.size().checked_mul(n) {
                Some(size) => size,
                None => usize::MAX,
            };
            Self::from_size_align(size, self.align())
        }
    }

    /// The elements of an array in a box.
    pub struct BoxedArrayIntoIter<T, const N: usize> {
        inner: crate::vec::IntoIter<T>,
    }
    impl<T, const N: usize> BoxedArrayIntoIter<T, N> {
        pub fn as_slice(&self) -> &[T] {
            self.inner.as_slice()
        }
        pub fn as_mut_slice(&mut self) -> &mut [T] {
            self.inner.as_mut_slice()
        }
    }
    impl<T, const N: usize> Iterator for BoxedArrayIntoIter<T, N> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.inner.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
        fn count(self) -> usize {
            self.inner.len()
        }
        fn last(mut self) -> Option<T> {
            self.next_back()
        }
    }
    impl<T, const N: usize> DoubleEndedIterator for BoxedArrayIntoIter<T, N> {
        fn next_back(&mut self) -> Option<T> {
            self.inner.next_back()
        }
    }
    impl<T, const N: usize> ExactSizeIterator for BoxedArrayIntoIter<T, N> {
        fn len(&self) -> usize {
            self.inner.len()
        }
    }
    impl<T, const N: usize> FusedIterator for BoxedArrayIntoIter<T, N> {}
    unsafe impl<T, const N: usize> TrustedLen for BoxedArrayIntoIter<T, N> {}
    impl<T: Clone, const N: usize> Clone for BoxedArrayIntoIter<T, N> {
        fn clone(&self) -> Self {
            Self { inner: self.inner.clone() }
        }
    }
    impl<T: fmt::Debug, const N: usize> fmt::Debug for BoxedArrayIntoIter<T, N> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("BoxedArrayIntoIter").field(&self.as_slice()).finish()
        }
    }
    impl<T, const N: usize> !Iterator for Box<[T; N]> {}
    impl<'a, T, const N: usize> !Iterator for &'a Box<[T; N]> {}
    impl<'a, T, const N: usize> !Iterator for &'a mut Box<[T; N]> {}
    impl<T, const N: usize> IntoIterator for Box<[T; N]> {
        type Item = T;
        type IntoIter = BoxedArrayIntoIter<T, N>;
        fn into_iter(self) -> BoxedArrayIntoIter<T, N> {
            BoxedArrayIntoIter { inner: (self as Box<[T]>).into_vec().into_iter() }
        }
    }
    impl<'a, T, const N: usize> IntoIterator for &'a Box<[T; N]> {
        type Item = &'a T;
        type IntoIter = crate::slice::Iter<'a, T>;
        fn into_iter(self) -> crate::slice::Iter<'a, T> {
            self.iter()
        }
    }
    impl<'a, T, const N: usize> IntoIterator for &'a mut Box<[T; N]> {
        type Item = &'a mut T;
        type IntoIter = crate::slice::IterMut<'a, T>;
        fn into_iter(self) -> crate::slice::IterMut<'a, T> {
            self.iter_mut()
        }
    }

    impl AsMut<str> for String {
        fn as_mut(&mut self) -> &mut str {
            self
        }
    }
    impl AsRef<str> for string::Drain<'_> {
        fn as_ref(&self) -> &str {
            self.as_str()
        }
    }
    impl AsRef<[u8]> for string::Drain<'_> {
        fn as_ref(&self) -> &[u8] {
            self.as_str().as_bytes()
        }
    }
    const impl<T> Default for [T; 0] {
        fn default() -> [T; 0] {
            []
        }
    }
    macro_rules! default_arrays {
        ($($n:literal)*) => { $(
            impl<T: Default> Default for [T; $n] {
                fn default() -> [T; $n] {
                    crate::array::from_fn(|_| T::default())
                }
            }
        )* };
    }
    default_arrays! {
        1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32
    }
    impl Default for &mut str {
        fn default() -> Self {
            unsafe { str::from_utf8_unchecked_mut(&mut []) }
        }
    }

    impl<T, const N: usize> AsRef<[Cell<T>; N]> for Cell<[T; N]> {
        fn as_ref(&self) -> &[Cell<T>; N] {
            self.as_array_of_cells()
        }
    }
    impl<T, const N: usize> AsRef<[Cell<T>]> for Cell<[T; N]> {
        fn as_ref(&self) -> &[Cell<T>] {
            self.as_array_of_cells()
        }
    }
    impl<T> AsRef<[Cell<T>]> for Cell<[T]> {
        fn as_ref(&self) -> &[Cell<T>] {
            self.as_slice_of_cells()
        }
    }
    impl<T, F> From<T> for LazyCell<T, F> {
        fn from(value: T) -> Self {
            Self::__from_value(value)
        }
    }

    impl<T, const N: usize> From<[MaybeUninit<T>; N]> for MaybeUninit<[T; N]> {
        fn from(array: [MaybeUninit<T>; N]) -> Self {
            unsafe { crate::mem::transmute_copy(&array) }
        }
    }
    impl<T, const N: usize> From<MaybeUninit<[T; N]>> for [MaybeUninit<T>; N] {
        fn from(array: MaybeUninit<[T; N]>) -> Self {
            unsafe { crate::mem::transmute_copy(&array) }
        }
    }
    impl<T, const N: usize> AsRef<[MaybeUninit<T>; N]> for MaybeUninit<[T; N]> {
        fn as_ref(&self) -> &[MaybeUninit<T>; N] {
            unsafe { &*(&raw const *self).cast() }
        }
    }
    impl<T, const N: usize> AsRef<[MaybeUninit<T>]> for MaybeUninit<[T; N]> {
        fn as_ref(&self) -> &[MaybeUninit<T>] {
            <Self as AsRef<[MaybeUninit<T>; N]>>::as_ref(self)
        }
    }
    impl<T, const N: usize> AsMut<[MaybeUninit<T>; N]> for MaybeUninit<[T; N]> {
        fn as_mut(&mut self) -> &mut [MaybeUninit<T>; N] {
            unsafe { &mut *(&raw mut *self).cast() }
        }
    }
    impl<T, const N: usize> AsMut<[MaybeUninit<T>]> for MaybeUninit<[T; N]> {
        fn as_mut(&mut self) -> &mut [MaybeUninit<T>] {
            <Self as AsMut<[MaybeUninit<T>; N]>>::as_mut(self)
        }
    }

    impl<T: ?Sized + PartialOrd> PartialOrd for ManuallyDrop<T> {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            (**self).partial_cmp(&**other)
        }
    }
    impl<T: ?Sized + Ord> Ord for ManuallyDrop<T> {
        fn cmp(&self, other: &Self) -> Ordering {
            (**self).cmp(&**other)
        }
    }
    impl<T: ?Sized + Hash> Hash for ManuallyDrop<T> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            (**self).hash(state);
        }
    }
    impl<T: fmt::Debug, F: FnOnce(T)> fmt::Debug for DropGuard<T, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&**self, f)
        }
    }
    impl Hash for atomic::Ordering {
        fn hash<H: Hasher>(&self, state: &mut H) {
            crate::mem::discriminant(self).hash(state);
        }
    }
    impl Hash for crate::alloc::Layout {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.size().hash(state);
            self.align().hash(state);
        }
    }
    impl<B: Hash, C: Hash> Hash for ControlFlow<B, C> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            crate::mem::discriminant(self).hash(state);
            match self {
                Self::Continue(c) => c.hash(state),
                Self::Break(b) => b.hash(state),
            }
        }
    }
    impl<B, C> ControlFlow<B, C> {
        pub const fn break_ok(self) -> Result<B, C> {
            match self {
                Self::Continue(c) => Err(c),
                Self::Break(b) => Ok(b),
            }
        }
        pub const fn continue_ok(self) -> Result<C, B> {
            match self {
                Self::Continue(c) => Ok(c),
                Self::Break(b) => Err(b),
            }
        }
    }
    impl From<!> for TryFromIntError {
        fn from(never: !) -> Self {
            match never {}
        }
    }
    impl<T> fmt::Pointer for AtomicPtr<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Pointer::fmt(&self.load(atomic::Ordering::Relaxed), f)
        }
    }

    impl<Ptr: fmt::Debug> fmt::Debug for Pin<Ptr> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&self.pointer, f)
        }
    }
    impl<Ptr: fmt::Display> fmt::Display for Pin<Ptr> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(&self.pointer, f)
        }
    }
    impl<Ptr: fmt::Pointer> fmt::Pointer for Pin<Ptr> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Pointer::fmt(&self.pointer, f)
        }
    }
    impl<T> Default for Pin<Box<T>>
    where
        Box<T>: Default,
    {
        fn default() -> Self {
            Box::into_pin(Box::default())
        }
    }
    impl<T> Default for Pin<Rc<T>>
    where
        Rc<T>: Default,
    {
        fn default() -> Self {
            unsafe { Pin::new_unchecked(Rc::default()) }
        }
    }
    impl<T> Default for Pin<Arc<T>>
    where
        Arc<T>: Default,
    {
        fn default() -> Self {
            unsafe { Pin::new_unchecked(Arc::default()) }
        }
    }
    impl<P> Future for Pin<P>
    where
        P: DerefMut<Target: Future>,
    {
        type Output = <<P as Deref>::Target as Future>::Output;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            <P::Target as Future>::poll(self.as_deref_mut(), cx)
        }
    }

    impl<T: fmt::Debug> fmt::Debug for Ready<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Ready").field(&self.0).finish()
        }
    }
    impl<T: Clone> Clone for Ready<T> {
        fn clone(&self) -> Self {
            Self(self.0.clone())
        }
    }
    impl<T> Ready<T> {
        pub fn into_inner(self) -> T {
            self.0.expect("Called `into_inner()` on `Ready` after completion")
        }
    }
    impl<T> fmt::Debug for Pending<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Pending").finish()
        }
    }
    impl<T> Clone for Pending<T> {
        fn clone(&self) -> Self {
            crate::future::pending()
        }
    }
    impl<F> fmt::Debug for PollFn<F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("PollFn").finish()
        }
    }

    #[cfg(unix)]
    mod descriptors {
        use crate::boxed::Box;
        use crate::os::fd::{AsFd, AsRawFd, BorrowedFd, RawFd};
        use crate::rc::Rc;
        use crate::sync::Arc;

        impl<T: AsFd + ?Sized> AsFd for Rc<T> {
            fn as_fd(&self) -> BorrowedFd<'_> {
                (**self).as_fd()
            }
        }
        impl<T: AsFd + ?Sized> AsFd for Arc<T> {
            fn as_fd(&self) -> BorrowedFd<'_> {
                (**self).as_fd()
            }
        }
        impl<T: AsRawFd> AsRawFd for Rc<T> {
            fn as_raw_fd(&self) -> RawFd {
                (**self).as_raw_fd()
            }
        }
        impl<T: AsRawFd> AsRawFd for Arc<T> {
            fn as_raw_fd(&self) -> RawFd {
                (**self).as_raw_fd()
            }
        }
        impl<T: AsRawFd> AsRawFd for Box<T> {
            fn as_raw_fd(&self) -> RawFd {
                (**self).as_raw_fd()
            }
        }
    }

    #[cfg(windows)]
    mod handles {
        use crate::boxed::Box;
        use crate::os::windows::io::{AsHandle, AsSocket, BorrowedHandle, BorrowedSocket};
        use crate::rc::Rc;
        use crate::sync::Arc;

        macro_rules! forward {
            ($($pointer:ident)*) => { $(
                impl<T: AsHandle + ?Sized> AsHandle for $pointer<T> {
                    fn as_handle(&self) -> BorrowedHandle<'_> {
                        (**self).as_handle()
                    }
                }
                impl<T: AsSocket + ?Sized> AsSocket for $pointer<T> {
                    fn as_socket(&self) -> BorrowedSocket<'_> {
                        (**self).as_socket()
                    }
                }
            )* };
        }
        forward!(Rc Arc);
    }
}
