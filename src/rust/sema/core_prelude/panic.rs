pub mod panic {
    use crate::any::Any;
    use crate::boxed::Box;
    use crate::fmt;
    use crate::future::Future;
    use crate::ops::{Deref, DerefMut};
    use crate::pin::Pin;
    use crate::string::String;
    use crate::task::{Context, Poll};

    #[cfg(has_std)]
    pub use crate::__std_panicking::{
        BacktraceStyle, catch_unwind, get_backtrace_style, panic_any, resume_unwind,
        set_backtrace_style, set_hook, take_hook, update_hook,
    };

    // TODO: the impls that the references and cells of the library need.
    #[diagnostic::on_unimplemented(message = "the type `{Self}` may not be safely transferred across an unwind boundary")]
    pub auto trait UnwindSafe {}
    pub auto trait RefUnwindSafe {}

    #[derive(Default)]
    pub struct AssertUnwindSafe<T>(pub T);

    const impl<T> Deref for AssertUnwindSafe<T> {
        type Target = T;
        fn deref(&self) -> &T {
            &self.0
        }
    }
    const impl<T> DerefMut for AssertUnwindSafe<T> {
        fn deref_mut(&mut self) -> &mut T {
            &mut self.0
        }
    }
    impl<T: fmt::Debug> fmt::Debug for AssertUnwindSafe<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("AssertUnwindSafe").field(&self.0).finish()
        }
    }
    impl<T: UnwindSafe> From<T> for AssertUnwindSafe<T> {
        fn from(value: T) -> Self {
            Self(value)
        }
    }
    impl<R, F: FnOnce() -> R> FnOnce<()> for AssertUnwindSafe<F> {
        type Output = R;
        extern "rust-call" fn call_once(self, _args: ()) -> R {
            (self.0)()
        }
    }
    impl<F: Future> Future for AssertUnwindSafe<F> {
        type Output = F::Output;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
            unsafe { self.map_unchecked_mut(|x| &mut x.0) }.poll(cx)
        }
    }

    /// A place in a source file. The compiler makes the values. After the text of `file_` comes
    /// a zero byte.
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Location<'a> {
        file_: &'a str,
        line_: u32,
        col_: u32,
    }

    #[rustc_intrinsic]
    const fn caller_location() -> &'static Location<'static>;

    impl<'a> Location<'a> {
        #[track_caller]
        #[inline]
        pub const fn caller() -> &'static Location<'static> {
            caller_location()
        }
        pub const fn file(&self) -> &'a str {
            self.file_
        }
        pub const fn file_as_c_str(&self) -> &'a crate::ffi::CStr {
            let (ptr, len) = (self.file_.as_ptr(), self.file_.len() + 1);
            unsafe {
                let bytes = crate::slice::from_raw_parts(ptr, len);
                crate::ffi::CStr::from_bytes_with_nul_unchecked(bytes)
            }
        }
        pub const fn line(&self) -> u32 {
            self.line_
        }
        pub const fn column(&self) -> u32 {
            self.col_
        }
    }
    impl fmt::Display for Location<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}:{}:{}", self.file_, self.line_, self.col_)
        }
    }
    impl fmt::Debug for Location<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Location")
                .field("file", &self.file_)
                .field("line", &self.line_)
                .field("column", &self.col_)
                .finish()
        }
    }

    /// What the panic handler and the panic hook learn about a panic.
    // TODO: `core::panic::PanicInfo` without a payload and `std::panic::PanicHookInfo` without
    // `message` are two types; `core` and `std` have the same modules here.
    pub struct PanicInfo<'a> {
        pub(crate) message: Option<&'a fmt::Arguments<'a>>,
        pub(crate) payload: &'a (dyn Any + Send),
        pub(crate) location: &'static Location<'static>,
        pub(crate) end: __End,
    }

    /// What follows the message of a panic.
    #[derive(Copy, Clone, PartialEq, Eq)]
    pub(crate) enum __End {
        Unwind,
        Abort,
        /// The program ends, and the frames are not shown again.
        AbortInCleanup,
        /// The program ends without the hook, for which there can be no memory.
        OutOfMemory,
    }
    pub type PanicHookInfo<'a> = PanicInfo<'a>;

    impl<'a> PanicInfo<'a> {
        pub(crate) const fn __new(
            message: &'a fmt::Arguments<'a>,
            location: &'static Location<'static>,
        ) -> Self {
            Self { message: Some(message), payload: &(), location, end: __End::Unwind }
        }
        pub fn message(&self) -> PanicMessage<'_> {
            PanicMessage { message: self.message }
        }
        pub fn payload(&self) -> &(dyn Any + Send) {
            self.payload
        }
        pub fn payload_as_str(&self) -> Option<&str> {
            if let Some(text) = self.payload.downcast_ref::<&'static str>() {
                Some(text)
            } else {
                self.payload.downcast_ref::<String>().map(String::as_str)
            }
        }
        pub fn location(&self) -> Option<&'static Location<'static>> {
            Some(self.location)
        }
        #[unstable(feature = "panic_can_unwind")]
        pub fn can_unwind(&self) -> bool {
            self.end == __End::Unwind
        }
    }
    impl fmt::Display for PanicInfo<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "panicked at {}", self.location)?;
            match (self.message, self.payload_as_str()) {
                (Some(message), _) => write!(f, ":\n{message}"),
                (None, Some(text)) => write!(f, ":\n{text}"),
                (None, None) => Ok(()),
            }
        }
    }
    impl fmt::Debug for PanicInfo<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("PanicHookInfo")
                .field("payload", &self.payload)
                .field("location", &self.location)
                .field("can_unwind", &self.can_unwind())
                .finish()
        }
    }

    pub struct PanicMessage<'a> {
        message: Option<&'a fmt::Arguments<'a>>,
    }
    impl PanicMessage<'_> {
        pub const fn as_str(&self) -> Option<&'static str> {
            match self.message {
                Some(message) => message.as_str(),
                None => None,
            }
        }
    }
    impl fmt::Display for PanicMessage<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self.message {
                Some(message) => f.write_fmt(*message),
                None => Ok(()),
            }
        }
    }
    impl fmt::Debug for PanicMessage<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(self, f)
        }
    }
}
