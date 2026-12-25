pub mod panic {
    use crate::any::Any;
    use crate::boxed::Box;
    use crate::fmt;
    use crate::future::Future;
    use crate::ops::{Deref, DerefMut};
    use crate::pin::Pin;
    use crate::string::String;
    use crate::task::{Context, Poll};

    #[cfg(any(unix, windows))]
    pub use crate::__std_panicking::{
        catch_unwind, panic_any, resume_unwind, set_hook, take_hook, update_hook,
    };

    #[cfg(not(any(unix, windows)))]
    pub fn catch_unwind<F: FnOnce() -> R + UnwindSafe, R>(f: F) -> crate::thread::Result<R> {
        Ok(f())
    }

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
    impl<T> From<T> for AssertUnwindSafe<T> {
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
        pub(crate) can_unwind: bool,
    }
    pub type PanicHookInfo<'a> = PanicInfo<'a>;

    impl<'a> PanicInfo<'a> {
        pub(crate) const fn __new(
            message: &'a fmt::Arguments<'a>,
            location: &'static Location<'static>,
        ) -> Self {
            Self { message: Some(message), payload: &(), location, can_unwind: true }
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
            self.can_unwind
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
                .field("can_unwind", &self.can_unwind)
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

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    #[non_exhaustive]
    pub enum BacktraceStyle {
        Short,
        Full,
        Off,
    }
    // There are no backtraces.
    pub fn set_backtrace_style(_style: BacktraceStyle) {}
    pub fn get_backtrace_style() -> Option<BacktraceStyle> {
        None
    }
}

/// From a panic to its hook and to what catches it. A jump out of the panicking function takes
/// the place of unwinding.
// TODO: the values that the functions between them own are not dropped.
#[cfg(any(unix, windows))]
mod __std_panicking {
    use crate::any::Any;
    use crate::boxed::Box;
    use crate::cell::Cell;
    use crate::fmt;
    use crate::io::Write;
    use crate::mem;
    use crate::panic::{Location, PanicInfo, PanicMessage, UnwindSafe};
    use crate::process;
    use crate::ptr;
    use crate::string::{String, ToString};
    use crate::sync::{PoisonError, RwLock};
    use crate::thread;

    /// What a panic carries to `catch_unwind`.
    trait Payload {
        fn get(&mut self) -> &(dyn Any + Send);
        fn take(&mut self) -> Box<dyn Any + Send>;
    }

    /// A value that has been given to the panic.
    struct Value<T>(Option<T>);

    impl<T: Any + Send> Payload for Value<T> {
        fn get(&mut self) -> &(dyn Any + Send) {
            match &self.0 {
                Some(value) => value,
                None => process::abort(),
            }
        }
        fn take(&mut self) -> Box<dyn Any + Send> {
            match self.0.take() {
                Some(value) => Box::new(value),
                None => process::abort(),
            }
        }
    }

    /// A message that is formatted when it is asked for.
    struct Text<'a> {
        message: PanicMessage<'a>,
        text: Option<String>,
    }

    impl Text<'_> {
        fn text(&mut self) -> &mut String {
            let message = &self.message;
            self.text.get_or_insert_with(|| message.to_string())
        }
    }
    impl Payload for Text<'_> {
        fn get(&mut self) -> &(dyn Any + Send) {
            self.text()
        }
        fn take(&mut self) -> Box<dyn Any + Send> {
            Box::new(mem::take(self.text()))
        }
    }

    struct State {
        /// The panics that nothing has caught yet.
        panics: Cell<usize>,
        /// Whether the hook is running.
        in_hook: Cell<bool>,
        /// The innermost `catch_unwind`: null in a thread that does not come from this library,
        /// `PROGRAM` outside of all of them in the main thread.
        frame: Cell<*mut Frame>,
    }

    const PROGRAM: *mut Frame = ptr::without_provenance_mut(1);

    #[thread_local]
    static STATE: State = State {
        panics: Cell::new(0),
        in_hook: Cell::new(false),
        frame: Cell::new(ptr::null_mut()),
    };

    type Hook = Box<dyn Fn(&PanicInfo<'_>) + Sync + Send>;

    /// The hook that the program has set.
    static HOOK: RwLock<Option<Hook>> = RwLock::new(None);

    pub fn panicking() -> bool {
        STATE.panics.get() != 0
    }

    /// A panic of the current thread that nothing catches ends the program.
    pub fn enter_main() {
        STATE.frame.set(PROGRAM);
    }

    fn change_hook(change: impl FnOnce(Hook) -> Option<Hook>) {
        if panicking() {
            panic!("cannot modify the panic hook from a panicking thread");
        }
        let mut hook = HOOK.write().unwrap_or_else(PoisonError::into_inner);
        let old = hook.take().unwrap_or_else(|| Box::new(default_hook));
        *hook = change(old);
    }
    pub fn set_hook(hook: Hook) {
        let mut replaced = None;
        change_hook(|old| {
            replaced = Some(old);
            Some(hook)
        });
    }
    pub fn take_hook() -> Hook {
        let mut taken = None;
        change_hook(|old| {
            taken = Some(old);
            None
        });
        taken.unwrap()
    }
    pub fn update_hook<F>(hook: F)
    where
        F: Fn(&(dyn Fn(&PanicInfo<'_>) + Send + Sync + 'static), &PanicInfo<'_>)
            + Sync
            + Send
            + 'static,
    {
        change_hook(|old| Some(Box::new(move |info: &PanicInfo<'_>| hook(&*old, info))));
    }

    fn report(message: fmt::Arguments<'_>) {
        let _ = crate::io::stderr().write_fmt(message);
    }

    fn default_hook(info: &PanicInfo<'_>) {
        let id = thread::__os_id();
        let text = info.payload_as_str().unwrap_or("Box<dyn Any>");
        thread::__with_name(|name| {
            let (name, at) = (name.unwrap_or("<unnamed>"), info.location);
            let message = format_args!("\nthread '{name}' ({id}) panicked at {at}:\n{text}\n");
            if !crate::io::__write_captured(message) {
                report(message);
            }
        });
    }

    /// Where the panics of `core` arrive.
    pub fn panic_handler(info: &PanicInfo<'_>) -> ! {
        let message = info.message();
        match message.as_str() {
            Some(text) => run_hook(&mut Value(Some(text)), info),
            None => run_hook(&mut Text { message, text: None }, info),
        }
    }

    #[cold]
    #[track_caller]
    pub fn panic_any<M: 'static + Any + Send>(value: M) -> ! {
        let location = Location::caller();
        let info = PanicInfo { message: None, payload: &(), location, can_unwind: true };
        run_hook(&mut Value(Some(value)), &info)
    }

    fn run_hook(payload: &mut dyn Payload, info: &PanicInfo<'_>) -> ! {
        let &PanicInfo { message, location, can_unwind, .. } = info;
        if STATE.in_hook.get() {
            let text = info.message().as_str().unwrap_or("");
            report(format_args!(
                "panicked at {location}:\n{text}\nthread panicked while processing panic. aborting.\n"
            ));
            process::abort();
        }
        STATE.panics.set(STATE.panics.get() + 1);
        STATE.in_hook.set(true);
        let info = PanicInfo { message, payload: payload.get(), location, can_unwind };
        match &*HOOK.read().unwrap_or_else(PoisonError::into_inner) {
            Some(hook) => hook(&info),
            None => default_hook(&info),
        }
        STATE.in_hook.set(false);
        if !can_unwind {
            report(format_args!("thread caused non-unwinding panic. aborting.\n"));
            process::abort();
        }
        raise(payload.take())
    }

    /// Panics without the hook.
    pub fn resume_unwind(payload: Box<dyn Any + Send>) -> ! {
        if STATE.in_hook.get() {
            report(format_args!("thread panicked while processing panic. aborting.\n"));
            process::abort();
        }
        STATE.panics.set(STATE.panics.get() + 1);
        raise(payload)
    }

    /// The registers at a call of `catch_unwind`, and what a panic leaves for it.
    #[repr(C, align(16))]
    struct Frame {
        registers: [u64; 64],
        outer: *mut Frame,
        payload: Option<Box<dyn Any + Send>>,
    }

    #[cfg(unix)]
    unsafe extern "C" {
        fn _setjmp(registers: *mut u8) -> i32;
        fn _longjmp(registers: *mut u8, value: i32) -> !;
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    unsafe extern "C" {
        fn setjmp(registers: *mut u8, frame: *mut u8) -> i32;
        fn longjmp(registers: *mut u8, value: i32) -> !;
    }
    #[cfg(all(windows, target_arch = "aarch64"))]
    unsafe extern "C" {
        fn __c5_aarch64_setjmp(registers: *mut u8) -> i32;
        fn __c5_aarch64_longjmp(registers: *mut u8, value: i32) -> !;
    }

    fn raise(payload: Box<dyn Any + Send>) -> ! {
        let frame = STATE.frame.get();
        if frame == PROGRAM {
            process::exit(101);
        }
        if frame.is_null() {
            report(format_args!("fatal runtime error: failed to initiate panic, aborting\n"));
            process::abort();
        }
        unsafe {
            (*frame).payload = Some(payload);
            let registers = frame.cast::<u8>();
            #[cfg(unix)]
            _longjmp(registers, 1);
            #[cfg(all(windows, target_arch = "x86_64"))]
            longjmp(registers, 1);
            #[cfg(all(windows, target_arch = "aarch64"))]
            __c5_aarch64_longjmp(registers, 1);
        }
    }

    #[inline(never)]
    pub fn catch_unwind<F: FnOnce() -> R + UnwindSafe, R>(f: F) -> thread::Result<R> {
        // After the jump back, a local that has changed since `setjmp` has no certain value, so
        // none tells whether `f` was called.
        let f = mem::ManuallyDrop::new(f);
        let outer = STATE.frame.get();
        let mut frame = Frame { registers: [0; 64], outer, payload: None };
        let this = &raw mut frame;
        STATE.frame.set(this);
        let registers = this.cast::<u8>();
        unsafe {
            // The function whose registers are saved must not return before the jump.
            #[cfg(unix)]
            let caught = _setjmp(registers);
            #[cfg(all(windows, target_arch = "x86_64"))]
            let caught = setjmp(registers, ptr::null_mut());
            #[cfg(all(windows, target_arch = "aarch64"))]
            let caught = __c5_aarch64_setjmp(registers);
            if caught == 0 {
                let value = ptr::read(&*f)();
                STATE.frame.set((*this).outer);
                return Ok(value);
            }
            let frame = &mut *STATE.frame.get();
            STATE.frame.set(frame.outer);
            STATE.panics.set(STATE.panics.get() - 1);
            match frame.payload.take() {
                Some(payload) => Err(payload),
                None => process::abort(),
            }
        }
    }
}
