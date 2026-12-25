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
    use crate::string::{self, FromUtf8Error, String};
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
            crate::mem::Alignment::new(self.align()).hash(state);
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
