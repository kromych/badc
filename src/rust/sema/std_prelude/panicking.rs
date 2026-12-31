/// From a panic to its hook and to what catches it.
mod __std_panicking {
    use crate::any::Any;
    use crate::backtrace::{__Stack, __rust_end_short_backtrace};
    use crate::boxed::Box;
    use crate::cell::Cell;
    use crate::fmt;
    use crate::io::Write;
    use crate::mem;
    #[cfg(any(unix, windows))]
    use crate::mem::ManuallyDrop;
    use crate::panic::{__End, Location, PanicInfo, PanicMessage, UnwindSafe};
    use crate::process;
    use crate::string::{String, ToString};
    use crate::sync::atomic::{AtomicBool, AtomicU8, Ordering};
    use crate::sync::{Mutex, PoisonError, RwLock};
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
    }

    #[thread_local]
    static STATE: State = State { panics: Cell::new(0), in_hook: Cell::new(false) };

    type Hook = Box<dyn Fn(&PanicInfo<'_>) + Sync + Send>;

    /// The hook that the program has set.
    static HOOK: RwLock<Option<Hook>> = RwLock::new(None);

    pub fn panicking() -> bool {
        STATE.panics.get() != 0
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
    #[unstable(feature = "panic_update_hook")]
    pub fn update_hook<F>(hook: F)
    where
        F: Fn(&(dyn Fn(&PanicInfo<'_>) + Send + Sync + 'static), &PanicInfo<'_>)
            + Sync
            + Send
            + 'static,
    {
        change_hook(|old| Some(Box::new(move |info: &PanicInfo<'_>| hook(&*old, info))));
    }

    pub fn report(message: fmt::Arguments<'_>) {
        let _ = crate::io::stderr().write_fmt(message);
    }

    fn default_hook(info: &PanicInfo<'_>) {
        /// Whether a message has said how to get a backtrace.
        static HAS_ADVISED: AtomicBool = AtomicBool::new(false);
        /// Keeps the messages of threads apart.
        static LOCK: Mutex<()> = Mutex::new(());
        let style = match info.end {
            __End::AbortInCleanup => None,
            _ if STATE.panics.get() > 1 => get_backtrace_style().map(|_| BacktraceStyle::Full),
            _ => get_backtrace_style(),
        };
        let write = |text: fmt::Arguments<'_>| {
            if !crate::io::__write_captured(text) {
                report(text);
            }
        };
        let id = thread::__os_id();
        let text = info.payload_as_str().unwrap_or("Box<dyn Any>");
        let _lock = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        thread::__with_name(|name| {
            let (name, at) = (name.unwrap_or("<unnamed>"), info.location);
            write(format_args!("\nthread '{name}' ({id}) panicked at {at}:\n{text}\n"));
        });
        match style {
            Some(BacktraceStyle::Off) if HAS_ADVISED.swap(true, Ordering::Relaxed) => {}
            _ => show_frames(style, &write),
        }
    }

    /// Shows the frames, or says how to get them.
    fn show_frames(style: Option<BacktraceStyle>, write: &dyn Fn(fmt::Arguments<'_>)) {
        match style {
            None => {}
            Some(BacktraceStyle::Off) => write(format_args!(
                "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n"
            )),
            Some(style) => {
                write(format_args!("{}", __Stack { is_full: style == BacktraceStyle::Full }));
            }
        }
    }

    /// Ends the program, for whose data there is no memory.
    fn end_without_memory(message: PanicMessage<'_>) -> ! {
        static HAS_FAILED: AtomicBool = AtomicBool::new(false);
        report(format_args!("{message}\n"));
        // To show the frames takes memory as well.
        if HAS_FAILED.swap(true, Ordering::Relaxed) {
            report(format_args!("skipping backtrace printing to avoid potential recursion\n"));
        } else {
            show_frames(get_backtrace_style(), &report);
        }
        process::abort()
    }

    /// Where the panics of `core` arrive.
    #[inline(never)]
    pub fn rust_begin_unwind(info: &PanicInfo<'_>) -> ! {
        let message = info.message();
        __rust_end_short_backtrace(|| match message.as_str() {
            _ if info.end == __End::OutOfMemory => end_without_memory(message),
            Some(text) => run_hook(&mut Value(Some(text)), info),
            None => run_hook(&mut Text { message, text: None }, info),
        })
    }

    /// `panic!(value)` before the edition 2021, and [`panic_any`].
    #[cold]
    #[inline(never)]
    #[track_caller]
    pub const fn begin_panic<M: Any + Send>(value: M) -> ! {
        let location = Location::caller();
        let info = PanicInfo { message: None, payload: &(), location, end: __End::Unwind };
        __rust_end_short_backtrace(|| run_hook(&mut Value(Some(value)), &info))
    }

    #[inline]
    #[track_caller]
    pub fn panic_any<M: 'static + Any + Send>(value: M) -> ! {
        begin_panic(value)
    }

    fn run_hook(payload: &mut dyn Payload, info: &PanicInfo<'_>) -> ! {
        let &PanicInfo { message, location, end, .. } = info;
        if STATE.in_hook.get() {
            let text = info.message().as_str().unwrap_or("");
            report(format_args!(
                "panicked at {location}:\n{text}\nthread panicked while processing panic. aborting.\n"
            ));
            process::abort();
        }
        STATE.panics.set(STATE.panics.get() + 1);
        STATE.in_hook.set(true);
        let info = PanicInfo { message, payload: payload.get(), location, end };
        match &*HOOK.read().unwrap_or_else(PoisonError::into_inner) {
            Some(hook) => hook(&info),
            None => default_hook(&info),
        }
        STATE.in_hook.set(false);
        if end != __End::Unwind {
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

    fn raise(payload: Box<dyn Any + Send>) -> ! {
        #[cfg(panic = "unwind")]
        crate::__unwind::raise(payload);
        #[cfg(not(panic = "unwind"))]
        {
            let _ = payload;
            process::abort();
        }
    }

    /// Without unwinding, a panic ends the program.
    #[cfg(not(any(unix, windows)))]
    pub fn catch_unwind<F: FnOnce() -> R + UnwindSafe, R>(f: F) -> thread::Result<R> {
        Ok(f())
    }
    #[cfg(any(unix, windows))]
    pub fn catch_unwind<F: FnOnce() -> R + UnwindSafe, R>(f: F) -> thread::Result<R> {
        union Data<F, R> {
            f: ManuallyDrop<F>,
            value: ManuallyDrop<R>,
        }
        unsafe fn call<F: FnOnce() -> R, R>(data: *mut u8) {
            let data = data.cast::<Data<F, R>>();
            unsafe {
                let f = ManuallyDrop::take(&mut (*data).f);
                (*data).value = ManuallyDrop::new(f());
            }
        }
        let mut data = Data { f: ManuallyDrop::new(f) };
        match unsafe { crate::__unwind::catch(call::<F, R>, (&raw mut data).cast()) } {
            None => Ok(ManuallyDrop::into_inner(unsafe { data.value })),
            Some(payload) => {
                STATE.panics.set(STATE.panics.get() - 1);
                Err(payload)
            }
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    #[non_exhaustive]
    #[unstable(feature = "panic_backtrace_config")]
    pub enum BacktraceStyle {
        Short,
        Full,
        Off,
    }
    /// The style that the program or the environment asks for, or 0.
    static STYLE: AtomicU8 = AtomicU8::new(0);

    #[unstable(feature = "panic_backtrace_config")]
    pub fn set_backtrace_style(style: BacktraceStyle) {
        STYLE.store(1 + style as u8, Ordering::Relaxed);
    }

    /// `None` where the program does not know its frames.
    #[unstable(feature = "panic_backtrace_config")]
    pub fn get_backtrace_style() -> Option<BacktraceStyle> {
        if !cfg!(any(unix, windows)) {
            return None;
        }
        let known = |style| match style {
            1 => BacktraceStyle::Short,
            2 => BacktraceStyle::Full,
            _ => BacktraceStyle::Off,
        };
        let style = STYLE.load(Ordering::Relaxed);
        if style != 0 {
            return Some(known(style));
        }
        let asked = match crate::env::var_os("RUST_BACKTRACE") {
            None => BacktraceStyle::Off,
            Some(value) if value == "0" => BacktraceStyle::Off,
            Some(value) if value == "full" => BacktraceStyle::Full,
            Some(_) => BacktraceStyle::Short,
        };
        let is_first =
            STYLE.compare_exchange(0, 1 + asked as u8, Ordering::Relaxed, Ordering::Relaxed);
        Some(is_first.map_or_else(known, |_| asked))
    }
}
