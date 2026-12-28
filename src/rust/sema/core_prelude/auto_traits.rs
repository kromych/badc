/// The impls of the auto traits for types with raw pointers, cells, and parts that do not tell
/// whether the traits hold.
mod __auto_traits {
    use crate::cell::{Cell, OnceCell, RefCell, UnsafeCell};
    use crate::marker::{PhantomPinned, Send, Sync, Unpin};
    use crate::panic::{AssertUnwindSafe, RefUnwindSafe, UnwindSafe};
    use crate::ptr::NonNull;
    use crate::sync::atomic;

    /// `Send` and `Sync` for types that own values, and `Unpin` and `UnwindSafe` as for the values.
    macro_rules! owners {
        ($($name:path, <$($t:ident),*>;)*) => { $(
            unsafe impl<$($t: Send),*> Send for $name<$($t),*> {}
            unsafe impl<$($t: Sync),*> Sync for $name<$($t),*> {}
            impl<$($t: Unpin),*> Unpin for $name<$($t),*> {}
            impl<$($t: UnwindSafe),*> UnwindSafe for $name<$($t),*> {}
        )* };
    }

    /// Traits that hold for all arguments, and those that hold for none.
    macro_rules! always {
        ($($tr:ident for $($name:ty),*;)*) => { $($( impl $tr for $name {} )*)* };
    }
    macro_rules! never {
        ($($tr:ident for $($name:ty),*;)*) => { $($( impl !$tr for $name {} )*)* };
    }

    macro_rules! send_and_sync {
        ($($name:ty),* $(,)?) => { $( unsafe impl Send for $name {} unsafe impl Sync for $name {} )* };
    }

    impl<T: ?Sized> !Send for *const T {}
    impl<T: ?Sized> !Send for *mut T {}
    impl<T: ?Sized> !Send for NonNull<T> {}
    unsafe impl<T: ?Sized + Sync> Send for &T {}
    impl<T: ?Sized> !Sync for *const T {}
    impl<T: ?Sized> !Sync for *mut T {}
    impl<T: ?Sized> !Sync for NonNull<T> {}

    impl<T: ?Sized> Unpin for &T {}
    impl<T: ?Sized> Unpin for &mut T {}
    impl<T: ?Sized> Unpin for *const T {}
    impl<T: ?Sized> Unpin for *mut T {}
    impl !Unpin for PhantomPinned {}

    impl<T: ?Sized> !UnwindSafe for &mut T {}
    impl<T: ?Sized + RefUnwindSafe> UnwindSafe for &T {}
    impl<T: ?Sized + RefUnwindSafe> UnwindSafe for *const T {}
    impl<T: ?Sized + RefUnwindSafe> UnwindSafe for *mut T {}
    impl<T: ?Sized + RefUnwindSafe> UnwindSafe for NonNull<T> {}
    impl<T> UnwindSafe for AssertUnwindSafe<T> {}
    impl<T> RefUnwindSafe for AssertUnwindSafe<T> {}

    impl<T: ?Sized> !Sync for UnsafeCell<T> {}
    impl<T: ?Sized> !RefUnwindSafe for UnsafeCell<T> {}
    unsafe impl<T: ?Sized + Send> Send for Cell<T> {}
    impl<T: ?Sized> !Sync for Cell<T> {}
    unsafe impl<T: ?Sized + Send> Send for RefCell<T> {}
    impl<T: ?Sized> !Sync for RefCell<T> {}
    impl<T> !Sync for OnceCell<T> {}

    unsafe impl<T: ?Sized + Send> Send for crate::boxed::Box<T> {}
    unsafe impl<T: ?Sized + Sync> Sync for crate::boxed::Box<T> {}
    impl<T: ?Sized> Unpin for crate::boxed::Box<T> {}
    owners! {
        crate::vec::Vec, <T>;
        crate::vec::IntoIter, <T>;
    }

    // These hold mutable references.
    unsafe impl<T: Send> Send for crate::collections::vec_deque::Drain<'_, T> {}
    unsafe impl<T: Sync> Sync for crate::collections::vec_deque::Drain<'_, T> {}
    impl<T: RefUnwindSafe> UnwindSafe for crate::collections::vec_deque::Drain<'_, T> {}

    impl<T: ?Sized> !Send for crate::rc::Rc<T> {}
    impl<T: ?Sized> !Sync for crate::rc::Rc<T> {}
    impl<T: ?Sized + RefUnwindSafe> UnwindSafe for crate::rc::Rc<T> {}
    impl<T: ?Sized + RefUnwindSafe> RefUnwindSafe for crate::rc::Rc<T> {}
    impl<T: ?Sized> !Send for crate::rc::Weak<T> {}
    impl<T: ?Sized> !Sync for crate::rc::Weak<T> {}
    unsafe impl<T: ?Sized + Sync + Send> Send for crate::sync::Arc<T> {}
    unsafe impl<T: ?Sized + Sync + Send> Sync for crate::sync::Arc<T> {}
    impl<T: ?Sized + UnwindSafe> UnwindSafe for crate::boxed::Box<T> {}
    impl<T: ?Sized + RefUnwindSafe> UnwindSafe for crate::sync::Arc<T> {}
    unsafe impl<T: ?Sized + Sync + Send> Send for crate::sync::Weak<T> {}
    unsafe impl<T: ?Sized + Sync + Send> Sync for crate::sync::Weak<T> {}

    macro_rules! atomics {
        ($($name:ident),*) => { $(
            unsafe impl Sync for atomic::$name {}
            impl RefUnwindSafe for atomic::$name {}
        )* };
    }
    atomics! {
        AtomicBool, AtomicI8, AtomicI16, AtomicI32, AtomicI64, AtomicIsize,
        AtomicU8, AtomicU16, AtomicU32, AtomicU64, AtomicUsize
    }
    unsafe impl<T> Send for atomic::AtomicPtr<T> {}
    unsafe impl<T> Sync for atomic::AtomicPtr<T> {}
    impl<T> RefUnwindSafe for atomic::AtomicPtr<T> {}

    send_and_sync! { crate::task::Waker, crate::string::Drain<'_> }
    never! {
        Send for crate::task::Context<'_>;
        Sync for crate::task::Context<'_>;
    }
    always! { Unpin for crate::task::Waker; }

    impl<F: Unpin> Unpin for crate::future::PollFn<F> {}
    impl<T> Unpin for crate::future::Ready<T> {}
}
