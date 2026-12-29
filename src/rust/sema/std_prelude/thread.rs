/// Threads, and the values that every thread has for itself.
pub mod thread {
    use crate::__lock::Parker;
    use crate::alloc::{GlobalAlloc, Layout, System, handle_alloc_error};
    use crate::any::Any;
    use crate::boxed::Box;
    use crate::cell::{Cell, RefCell, UnsafeCell};
    use crate::env;
    use crate::error::Error;
    use crate::ffi::{CStr, CString};
    use crate::fmt;
    use crate::io;
    use crate::marker::PhantomData;
    use crate::mem;
    use crate::num::NonZero;
    use crate::panic::{self, AssertUnwindSafe};
    use crate::process;
    use crate::ptr::{self, NonNull};
    use crate::string::String;
    use crate::sync::atomic::Ordering::{Acquire, Relaxed, Release};
    use crate::sync::atomic::{self, AtomicBool, AtomicU64, AtomicUsize};
    use crate::sync::{Arc, OnceLock};
    use crate::time::Duration;
    use crate::vec::Vec;

    pub type Result<T> = crate::result::Result<T, Box<dyn Any + Send + 'static>>;

    #[derive(Eq, PartialEq, Clone, Copy, Hash, Debug)]
    pub struct ThreadId(NonZero<u64>);

    impl ThreadId {
        fn new() -> Self {
            static LAST: AtomicU64 = AtomicU64::new(0);
            let last = LAST.fetch_update(Relaxed, Relaxed, |last| last.checked_add(1));
            match last.ok().and_then(|last| NonZero::new(last + 1)) {
                Some(id) => Self(id),
                None => panic!("failed to generate unique thread ID: bitspace exhausted"),
            }
        }
        #[unstable(feature = "thread_id_value")]
        pub fn as_u64(&self) -> NonZero<u64> {
            self.0
        }
    }

    /// The number of the thread that runs `main`, or 0 if that is not a function of Rust.
    static MAIN: AtomicU64 = AtomicU64::new(0);

    /// Calls `main` in the first thread of the program.
    pub(crate) fn __run_main<R>(main: impl FnOnce() -> R) -> R {
        MAIN.store(current_id().as_u64().get(), Relaxed);
        __at_exit::expect();
        let result = main();
        crate::io::__finish_output();
        __at_exit::run();
        result
    }

    struct Inner {
        name: Option<CString>,
        id: ThreadId,
        os_id: OnceLock<u64>,
        parker: Parker,
        /// The number of the handles.
        handles: AtomicUsize,
    }

    /// Handles are in memory of the system. The allocator of the program can use them itself.
    pub struct Thread(NonNull<Inner>);

    unsafe impl Send for Thread {}
    unsafe impl Sync for Thread {}

    impl Thread {
        fn new(id: ThreadId, name: Option<String>) -> Self {
            let name = name.map(|name| {
                CString::new(name).expect("thread name may not contain interior null bytes")
            });
            let (os_id, parker, handles) = (OnceLock::new(), Parker::new(), AtomicUsize::new(1));
            let layout = Layout::new::<Inner>();
            let Some(place) = NonNull::new(unsafe { System.alloc(layout) }) else {
                handle_alloc_error(layout)
            };
            let place = place.cast::<Inner>();
            unsafe { place.write(Inner { name, id, os_id, parker, handles }) };
            Self(place)
        }
        fn inner(&self) -> &Inner {
            unsafe { self.0.as_ref() }
        }
        fn is_main(&self) -> bool {
            self.id().0.get() == MAIN.load(Relaxed)
        }
        fn c_name(&self) -> Option<&CStr> {
            match &self.inner().name {
                Some(name) => Some(name),
                None => self.is_main().then_some(c"main"),
            }
        }
        pub fn unpark(&self) {
            self.inner().parker.unpark();
        }
        pub fn id(&self) -> ThreadId {
            self.inner().id
        }
        #[unstable(feature = "thread_os_id")]
        pub fn os_id(&self) -> Option<u64> {
            self.inner().os_id.get().copied()
        }
        pub fn name(&self) -> Option<&str> {
            // It was made from a string.
            self.c_name().map(|name| unsafe { str::from_utf8_unchecked(name.to_bytes()) })
        }
    }
    impl Clone for Thread {
        fn clone(&self) -> Self {
            if self.inner().handles.fetch_add(1, Relaxed) > isize::MAX as usize {
                process::abort();
            }
            Self(self.0)
        }
    }
    impl Drop for Thread {
        fn drop(&mut self) {
            if self.inner().handles.fetch_sub(1, Release) == 1 {
                atomic::fence(Acquire);
                unsafe {
                    self.0.drop_in_place();
                    System.dealloc(self.0.as_ptr().cast(), Layout::new::<Inner>());
                }
            }
        }
    }
    impl fmt::Debug for Thread {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Thread")
                .field("id", &self.id())
                .field("name", &self.name())
                .finish_non_exhaustive()
        }
    }

    /// What a thread knows about itself.
    enum Current {
        Unknown,
        Known(Thread),
        /// The thread has dropped its values.
        Gone,
    }

    #[thread_local]
    static CURRENT: RefCell<Current> = RefCell::new(Current::Unknown);
    #[thread_local]
    static ID: Cell<Option<ThreadId>> = Cell::new(None);

    #[unstable(feature = "current_thread_id")]
    pub fn current_id() -> ThreadId {
        ID.get().unwrap_or_else(|| {
            let id = ThreadId::new();
            ID.set(Some(id));
            id
        })
    }

    fn set_current(thread: Thread) {
        ID.set(Some(thread.id()));
        let _ = thread.inner().os_id.set(__native::os_id());
        __at_exit::enable();
        CURRENT.replace(Current::Known(thread));
    }

    /// The current thread, unless it has dropped its values.
    fn try_current() -> Option<Thread> {
        match &*CURRENT.borrow() {
            Current::Known(thread) => return Some(thread.clone()),
            Current::Gone => return None,
            Current::Unknown => {}
        }
        let thread = Thread::new(current_id(), None);
        set_current(thread.clone());
        Some(thread)
    }

    pub fn current() -> Thread {
        try_current().expect(
            "use of std::thread::current() is not possible after the thread's local data has \
             been destroyed",
        )
    }

    /// The number of the current thread in the system.
    pub(crate) fn __os_id() -> u64 {
        __native::os_id()
    }

    pub(crate) fn __with_name<R>(f: impl FnOnce(Option<&str>) -> R) -> R {
        let thread = try_current();
        f(thread.as_ref().and_then(Thread::name))
    }

    /// Ends the program if a panic drops it.
    pub(crate) struct __NoPanic(pub &'static str);

    impl Drop for __NoPanic {
        fn drop(&mut self) {
            let _ = io::Write::write_fmt(&mut io::stderr(), format_args!("{}\n", self.0));
            process::abort();
        }
    }

    pub fn park() {
        let guard = __NoPanic("an irrecoverable error occurred while synchronizing threads");
        unsafe { current().inner().parker.park() };
        mem::forget(guard);
    }
    pub fn park_timeout(dur: Duration) {
        let guard = __NoPanic("an irrecoverable error occurred while synchronizing threads");
        unsafe { current().inner().parker.park_timeout(dur) };
        mem::forget(guard);
    }
    #[deprecated(since = "1.6.0", note = "replaced by `std::thread::park_timeout`")]
    pub fn park_timeout_ms(ms: u32) {
        park_timeout(Duration::from_millis(ms.into()));
    }
    pub fn sleep(dur: Duration) {
        __native::sleep(dur);
    }
    #[deprecated(since = "1.6.0", note = "replaced by `std::thread::sleep`")]
    pub fn sleep_ms(ms: u32) {
        sleep(Duration::from_millis(ms.into()));
    }
    pub fn yield_now() {
        __native::yield_now();
    }
    pub fn available_parallelism() -> io::Result<NonZero<usize>> {
        __native::processors()
    }
    pub fn panicking() -> bool {
        crate::__std_panicking::panicking()
    }

    #[derive(Debug)]
    pub struct Builder {
        name: Option<String>,
        stack_size: Option<usize>,
        no_hooks: bool,
    }

    impl Builder {
        pub fn new() -> Self {
            Self { name: None, stack_size: None, no_hooks: false }
        }
        pub fn name(mut self, name: String) -> Self {
            self.name = Some(name);
            self
        }
        pub fn stack_size(mut self, size: usize) -> Self {
            self.stack_size = Some(size);
            self
        }
        #[unstable(feature = "thread_spawn_hook")]
        pub fn no_hooks(mut self) -> Self {
            self.no_hooks = true;
            self
        }
        pub fn spawn<F, T>(self, f: F) -> io::Result<JoinHandle<T>>
        where
            F: FnOnce() -> T + Send + 'static,
            T: Send + 'static,
        {
            unsafe { self.spawn_unchecked(f) }
        }
        /// # Safety
        /// What `f` and its result borrow lives until the thread ends.
        pub unsafe fn spawn_unchecked<F, T>(self, f: F) -> io::Result<JoinHandle<T>>
        where
            F: FnOnce() -> T + Send,
            T: Send,
        {
            Ok(JoinHandle(unsafe { self.start(None, f) }?))
        }
        pub fn spawn_scoped<'scope, 'env, F, T>(
            self,
            scope: &'scope Scope<'scope, 'env>,
            f: F,
        ) -> io::Result<ScopedJoinHandle<'scope, T>>
        where
            F: FnOnce() -> T + Send + 'scope,
            T: Send + 'scope,
        {
            let threads = Some(Arc::clone(&scope.threads));
            Ok(ScopedJoinHandle(unsafe { self.start(threads, f) }?))
        }

        /// # Safety
        /// As for `spawn_unchecked`.
        unsafe fn start<'scope, F, T>(
            self,
            scope: Option<Arc<ScopeThreads>>,
            f: F,
        ) -> io::Result<Handle<'scope, T>>
        where
            F: FnOnce() -> T + Send,
            T: Send,
        {
            let stack_size = self.stack_size.unwrap_or_else(default_stack_size);
            let thread = Thread::new(ThreadId::new(), self.name);
            let outcome = Arc::new(Outcome { scope, value: UnsafeCell::new(None), _of: PhantomData });
            let (theirs, handle) = (Arc::clone(&outcome), thread.clone());
            let share_capture = crate::io::__share_capture();
            let main = move || {
                if let Some(name) = handle.c_name() {
                    __native::set_name(name);
                }
                set_current(handle);
                if let Some(share_capture) = share_capture {
                    share_capture();
                }
                let f = || crate::backtrace::__rust_begin_short_backtrace(f);
                let value = panic::catch_unwind(AssertUnwindSafe(f));
                unsafe { *theirs.value.get() = Some(value) };
                drop(theirs);
            };
            if let Some(scope) = &outcome.scope {
                scope.enter();
            }
            let main: Box<dyn FnOnce() + Send + '_> = Box::new(main);
            let main = unsafe { mem::transmute::<_, Box<dyn FnOnce() + Send + 'static>>(main) };
            Ok(Handle { native: __native::Thread::start(stack_size, main)?, thread, outcome })
        }
    }

    type Main = Box<dyn FnOnce() + Send>;

    /// Runs all of a new thread, for which `data` is a `Box<Main>`. That is freed before the
    /// thread drops its values, which the allocator can use.
    fn __run_thread(data: *mut u8) {
        #[cfg(any(unix, windows))]
        let _stack = crate::__stack_end::HandlerStack::new();
        __at_exit::expect();
        {
            let main = unsafe { Box::from_raw(data.cast::<Main>()) };
            main();
        }
        __at_exit::run();
    }

    fn default_stack_size() -> usize {
        // Without optimization the frames are large, so this is more than programs need elsewhere.
        const DEFAULT: usize = 8 << 20;
        static SIZE: OnceLock<usize> = OnceLock::new();
        *SIZE.get_or_init(|| {
            let size = env::var_os("RUST_MIN_STACK");
            size.and_then(|size| size.to_str()?.parse().ok()).unwrap_or(DEFAULT)
        })
    }

    pub fn spawn<F, T>(f: F) -> JoinHandle<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        Builder::new().spawn(f).expect("failed to spawn thread")
    }

    /// What a thread returns. The thread and its handle have it.
    struct Outcome<'scope, T> {
        scope: Option<Arc<ScopeThreads>>,
        value: UnsafeCell<Option<Result<T>>>,
        _of: PhantomData<Option<&'scope ScopeThreads>>,
    }

    // The handle reads the value only after the thread has ended.
    unsafe impl<T: Send> Sync for Outcome<'_, T> {}
    unsafe impl<T: Send> Send for Outcome<'_, T> {}

    impl<T> Drop for Outcome<'_, T> {
        fn drop(&mut self) {
            let has_unseen_panic = matches!(self.value.get_mut(), Some(Err(_)));
            let guard = __NoPanic("fatal runtime error: thread result panicked on drop, aborting");
            *self.value.get_mut() = None;
            mem::forget(guard);
            if let Some(scope) = &self.scope {
                scope.leave(has_unseen_panic);
            }
        }
    }

    struct Handle<'scope, T> {
        native: __native::Thread,
        thread: Thread,
        outcome: Arc<Outcome<'scope, T>>,
    }

    impl<T> Handle<'_, T> {
        fn join(mut self) -> Result<T> {
            self.native.join();
            let outcome = Arc::get_mut(&mut self.outcome);
            let value = outcome.and_then(|outcome| outcome.value.get_mut().take());
            value.expect("threads should not terminate unexpectedly")
        }
        fn is_finished(&self) -> bool {
            Arc::strong_count(&self.outcome) == 1
        }
    }

    pub struct JoinHandle<T>(Handle<'static, T>);

    impl<T> JoinHandle<T> {
        pub fn thread(&self) -> &Thread {
            &self.0.thread
        }
        pub fn join(self) -> Result<T> {
            self.0.join()
        }
        pub fn is_finished(&self) -> bool {
            self.0.is_finished()
        }
        /// What the system knows the thread by.
        pub(crate) fn __id(&self) -> __native::Id {
            self.0.native.id()
        }
        pub(crate) fn __into_id(self) -> __native::Id {
            self.0.native.into_id()
        }
    }
    #[cfg(windows)]
    impl<T> crate::os::windows::io::AsRawHandle for JoinHandle<T> {
        fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle {
            self.__id().cast()
        }
    }
    #[cfg(windows)]
    impl<T> crate::os::windows::io::IntoRawHandle for JoinHandle<T> {
        fn into_raw_handle(self) -> crate::os::windows::io::RawHandle {
            self.__into_id().cast()
        }
    }
    #[cfg(windows)]
    impl<T> crate::os::windows::io::AsHandle for JoinHandle<T> {
        fn as_handle(&self) -> crate::os::windows::io::BorrowedHandle<'_> {
            unsafe { crate::os::windows::io::BorrowedHandle::borrow_raw(self.__id().cast()) }
        }
    }
    #[cfg(windows)]
    impl<T> From<JoinHandle<T>> for crate::os::windows::io::OwnedHandle {
        fn from(thread: JoinHandle<T>) -> Self {
            use crate::os::windows::io::{FromRawHandle, IntoRawHandle};
            unsafe { Self::from_raw_handle(thread.into_raw_handle()) }
        }
    }
    impl<T> fmt::Debug for JoinHandle<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("JoinHandle").finish_non_exhaustive()
        }
    }

    pub struct ScopedJoinHandle<'scope, T>(Handle<'scope, T>);

    impl<'scope, T> ScopedJoinHandle<'scope, T> {
        pub fn thread(&self) -> &Thread {
            &self.0.thread
        }
        pub fn join(self) -> Result<T> {
            self.0.join()
        }
        pub fn is_finished(&self) -> bool {
            self.0.is_finished()
        }
    }
    impl<T> fmt::Debug for ScopedJoinHandle<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("ScopedJoinHandle").finish_non_exhaustive()
        }
    }

    pub struct Scope<'scope, 'env: 'scope> {
        threads: Arc<ScopeThreads>,
        scope: PhantomData<&'scope mut &'scope ()>,
        env: PhantomData<&'env mut &'env ()>,
    }

    /// The threads of a scope and the one that waits for them.
    struct ScopeThreads {
        running: AtomicUsize,
        has_panicked: AtomicBool,
        owner: Thread,
    }

    impl ScopeThreads {
        fn enter(&self) {
            if self.running.fetch_add(1, Relaxed) > usize::MAX / 2 {
                self.leave(false);
                panic!("too many running threads in thread scope");
            }
        }
        fn leave(&self, has_panicked: bool) {
            if has_panicked {
                self.has_panicked.store(true, Relaxed);
            }
            if self.running.fetch_sub(1, Release) == 1 {
                self.owner.unpark();
            }
        }
    }

    #[track_caller]
    pub fn scope<'env, F, T>(f: F) -> T
    where
        F: for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> T,
    {
        let owner = try_current().unwrap_or_else(|| Thread::new(current_id(), None));
        let (running, has_panicked) = (AtomicUsize::new(0), AtomicBool::new(false));
        let threads = Arc::new(ScopeThreads { running, has_panicked, owner });
        let scope = Scope { threads, scope: PhantomData, env: PhantomData };
        let result = panic::catch_unwind(AssertUnwindSafe(|| f(&scope)));
        while scope.threads.running.load(Acquire) != 0 {
            unsafe { scope.threads.owner.inner().parker.park() };
        }
        match result {
            Err(payload) => panic::resume_unwind(payload),
            Ok(_) if scope.threads.has_panicked.load(Relaxed) => panic!("a scoped thread panicked"),
            Ok(result) => result,
        }
    }

    impl<'scope, 'env> Scope<'scope, 'env> {
        pub fn spawn<F, T>(&'scope self, f: F) -> ScopedJoinHandle<'scope, T>
        where
            F: FnOnce() -> T + Send + 'scope,
            T: Send + 'scope,
        {
            Builder::new().spawn_scoped(self, f).expect("failed to spawn thread")
        }
    }
    impl fmt::Debug for Scope<'_, '_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Scope")
                .field("num_running_threads", &self.threads.running.load(Relaxed))
                .field("a_thread_panicked", &self.threads.has_panicked.load(Relaxed))
                .field("main_thread", &self.threads.owner)
                .finish_non_exhaustive()
        }
    }

    /// The access to a value that every thread has. The function returns null after the value was
    /// dropped. It makes the value if there is none, from its argument if that has one.
    pub struct LocalKey<T: 'static>(fn(Option<&mut Option<T>>) -> *const T);

    #[non_exhaustive]
    #[derive(Clone, Copy, Eq, PartialEq, Debug)]
    pub struct AccessError;

    impl fmt::Display for AccessError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad("already destroyed")
        }
    }
    impl Error for AccessError {}
    impl<T: 'static> fmt::Debug for LocalKey<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("LocalKey").finish_non_exhaustive()
        }
    }

    #[cold]
    #[track_caller]
    fn no_access(error: AccessError) -> ! {
        panic!("cannot access a Thread Local Storage value during or after destruction: {error:?}")
    }

    impl<T: 'static> LocalKey<T> {
        pub const fn __new(get: fn(Option<&mut Option<T>>) -> *const T) -> Self {
            Self(get)
        }
        #[track_caller]
        pub fn with<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> R {
            match self.try_with(f) {
                Ok(result) => result,
                Err(error) => no_access(error),
            }
        }
        #[inline]
        pub fn try_with<F, R>(&'static self, f: F) -> crate::result::Result<R, AccessError>
        where
            F: FnOnce(&T) -> R,
        {
            let value = unsafe { (self.0)(None).as_ref() };
            Ok(f(value.ok_or(AccessError)?))
        }
        /// Calls `f` with the value, and with `first` if the value was there before.
        #[track_caller]
        fn first_with<R>(&'static self, first: T, f: impl FnOnce(Option<T>, &T) -> R) -> R {
            let mut first = Some(first);
            match unsafe { (self.0)(Some(&mut first)).as_ref() } {
                Some(value) => f(first, value),
                None => no_access(AccessError),
            }
        }
    }
    impl<T: 'static> LocalKey<Cell<T>> {
        #[track_caller]
        pub fn set(&'static self, value: T) {
            self.first_with(Cell::new(value), |first, cell| {
                if let Some(value) = first {
                    cell.set(value.into_inner());
                }
            });
        }
        #[track_caller]
        pub fn get(&'static self) -> T
        where
            T: Copy,
        {
            self.with(Cell::get)
        }
        #[track_caller]
        pub fn take(&'static self) -> T
        where
            T: Default,
        {
            self.with(Cell::take)
        }
        #[track_caller]
        pub fn replace(&'static self, value: T) -> T {
            self.with(|cell| cell.replace(value))
        }
        #[track_caller]
        pub fn update(&'static self, f: impl FnOnce(T) -> T)
        where
            T: Copy,
        {
            self.with(|cell| cell.set(f(cell.get())));
        }
    }
    impl<T: 'static> LocalKey<RefCell<T>> {
        #[track_caller]
        pub fn with_borrow<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> R {
            self.with(|cell| f(&cell.borrow()))
        }
        #[track_caller]
        pub fn with_borrow_mut<F: FnOnce(&mut T) -> R, R>(&'static self, f: F) -> R {
            self.with(|cell| f(&mut cell.borrow_mut()))
        }
        #[track_caller]
        pub fn set(&'static self, value: T) {
            self.first_with(RefCell::new(value), |first, cell| {
                if let Some(value) = first {
                    *cell.borrow_mut() = value.into_inner();
                }
            });
        }
        #[track_caller]
        pub fn take(&'static self) -> T
        where
            T: Default,
        {
            self.with(RefCell::take)
        }
        #[track_caller]
        pub fn replace(&'static self, value: T) -> T {
            self.with(|cell| cell.replace(value))
        }
    }

    #[derive(Clone, Copy)]
    enum Local {
        New,
        Alive,
        Dropped,
    }

    /// The place of a value that a thread makes at the first use. The value stays there: it is
    /// also dropped in its place.
    pub struct __Lazy<T> {
        state: Cell<Local>,
        value: UnsafeCell<mem::MaybeUninit<T>>,
    }

    impl<T: 'static> __Lazy<T> {
        pub const fn new() -> Self {
            Self { state: Cell::new(Local::New), value: UnsafeCell::new(mem::MaybeUninit::uninit()) }
        }
        #[inline]
        pub fn get(&self, first: Option<&mut Option<T>>, make: fn() -> T) -> *const T {
            match self.state.get() {
                Local::Alive => self.value.get().cast(),
                Local::New => self.make(first, make),
                Local::Dropped => ptr::null(),
            }
        }
        #[cold]
        fn make(&self, first: Option<&mut Option<T>>, make: fn() -> T) -> *const T {
            let value = first.and_then(Option::take).unwrap_or_else(make);
            let place = self.value.get().cast::<T>();
            // `make` can have used the place itself.
            if let Local::Alive = self.state.get() {
                drop(unsafe { place.replace(value) });
                return place;
            }
            unsafe { place.write(value) };
            self.state.set(Local::Alive);
            if mem::needs_drop::<T>() {
                __at_exit::register(ptr::from_ref(self).cast_mut().cast(), |place| {
                    let place = unsafe { &*place.cast::<Self>() };
                    place.state.set(Local::Dropped);
                    unsafe { place.value.get().cast::<T>().drop_in_place() };
                });
            }
            place
        }
    }

    /// The place of a value with a destructor that is a constant at first.
    pub struct __Constant<T> {
        value: UnsafeCell<mem::ManuallyDrop<T>>,
        state: Cell<ConstantState>,
    }

    #[derive(Clone, Copy)]
    enum ConstantState {
        Unused,
        Used,
        Dropped,
    }

    impl<T: 'static> __Constant<T> {
        pub const fn new(value: T) -> Self {
            let value = UnsafeCell::new(mem::ManuallyDrop::new(value));
            Self { value, state: Cell::new(ConstantState::Unused) }
        }
        #[inline]
        pub fn get(&self) -> *const T {
            match self.state.get() {
                ConstantState::Used => {}
                ConstantState::Unused => self.start(),
                ConstantState::Dropped => return ptr::null(),
            }
            self.value.get().cast()
        }
        #[cold]
        fn start(&self) {
            self.state.set(ConstantState::Used);
            __at_exit::register(ptr::from_ref(self).cast_mut().cast(), |place| {
                let place = unsafe { &*place.cast::<Self>() };
                place.state.set(ConstantState::Dropped);
                unsafe { mem::ManuallyDrop::drop(&mut *place.value.get()) };
            });
        }
    }

    /// The end of a thread. The library calls `run` in the threads that it starts, in that of
    /// `main`, and before the program exits. The system calls it in the others.
    pub(crate) mod __at_exit {
        use super::{__native, CURRENT, Current, __NoPanic};
        use crate::alloc::{GlobalAlloc, Layout, System, handle_alloc_error};
        use crate::cell::Cell;
        use crate::mem;
        use crate::ptr;

        type Destructor = (*mut u8, fn(*mut u8));

        /// A list in memory of the system. The allocator of the program can have thread-local
        /// values itself, and is not used.
        struct List {
            items: Cell<*mut Destructor>,
            len: Cell<usize>,
            room: Cell<usize>,
        }

        impl List {
            fn push(&self, item: Destructor) {
                let (len, room) = (self.len.get(), self.room.get());
                if len == room {
                    self.resize(room.max(4) * 2);
                }
                unsafe { self.items.get().add(len).write(item) };
                self.len.set(len + 1);
            }

            fn pop(&self) -> Option<Destructor> {
                let len = self.len.get().checked_sub(1)?;
                self.len.set(len);
                Some(unsafe { self.items.get().add(len).read() })
            }

            /// Makes room for `room` items, or gives the memory back if that is 0.
            fn resize(&self, room: usize) {
                let layout = |n| Layout::array::<Destructor>(n).expect("capacity overflow");
                let (items, old) = (self.items.get().cast::<u8>(), layout(self.room.get()));
                let new = layout(room);
                let items = unsafe {
                    match (old.size(), room) {
                        (0, _) => System.alloc(new),
                        (_, 0) => {
                            System.dealloc(items, old);
                            ptr::null_mut()
                        }
                        _ => System.realloc(items, old, new.size()),
                    }
                };
                if items.is_null() && room > 0 {
                    handle_alloc_error(new);
                }
                self.items.set(items.cast());
                self.room.set(room);
            }
        }

        #[thread_local]
        static DESTRUCTORS: List =
            List { items: Cell::new(ptr::null_mut()), len: Cell::new(0), room: Cell::new(0) };
        #[thread_local]
        static IS_ENABLED: Cell<bool> = Cell::new(false);

        /// Makes the end of the current thread call `destructor` with `place`.
        pub fn register(place: *mut u8, destructor: fn(*mut u8)) {
            enable();
            DESTRUCTORS.push((place, destructor));
        }

        /// The current thread calls `run` at its end.
        pub fn expect() {
            IS_ENABLED.set(true);
        }

        /// Makes the end of the current thread call `run`.
        pub fn enable() {
            if !IS_ENABLED.replace(true) {
                __native::at_exit();
            }
        }

        pub fn run() {
            let guard = __NoPanic("fatal runtime error: thread local panicked on drop, aborting");
            // A destructor can use other values and so register more destructors.
            while let Some((place, destructor)) = DESTRUCTORS.pop() {
                destructor(place);
            }
            if DESTRUCTORS.room.get() > 0 {
                DESTRUCTORS.resize(0);
            }
            drop(CURRENT.replace(Current::Gone));
            mem::forget(guard);
        }
    }

    #[cfg(unix)]
    pub(crate) mod __native {
        use crate::boxed::Box;
        use crate::ffi::CStr;
        use crate::io;
        use crate::mem;
        use crate::num::NonZero;
        use crate::ptr;
        use crate::thread::{Main, __at_exit, __run_thread};
        use crate::time::Duration;

        #[cfg(target_os = "macos")]
        pub type Id = usize;
        #[cfg(not(target_os = "macos"))]
        pub type Id = u64;

        #[repr(C)]
        struct Timespec {
            tv_sec: i64,
            tv_nsec: i64,
        }

        unsafe extern "C" {
            fn pthread_attr_init(attributes: *mut usize) -> i32;
            fn pthread_attr_destroy(attributes: *mut usize) -> i32;
            fn pthread_attr_setstacksize(attributes: *mut usize, size: usize) -> i32;
            fn pthread_create(
                thread: *mut Id,
                attributes: *const usize,
                main: extern "C" fn(*mut u8) -> *mut u8,
                data: *mut u8,
            ) -> i32;
            fn pthread_join(thread: Id, value: *mut *mut u8) -> i32;
            fn pthread_detach(thread: Id) -> i32;
            fn nanosleep(time: *const Timespec, rest: *mut Timespec) -> i32;
            fn sched_yield() -> i32;
            fn sysconf(name: i32) -> isize;
        }

        /// A thread that runs on without its handle if nothing joins it.
        pub struct Thread(Id);

        impl Thread {
            pub fn start(stack_size: usize, main: Main) -> io::Result<Self> {
                extern "C" fn start(data: *mut u8) -> *mut u8 {
                    __run_thread(data);
                    ptr::null_mut()
                }
                // The size must be a multiple of that of a page, and enough for the system.
                const UNIT: usize = 1 << 16;
                let size = stack_size.max(2 * UNIT).checked_next_multiple_of(UNIT);
                let size = size.ok_or(io::ErrorKind::InvalidInput)?;
                let data = Box::into_raw(Box::new(main));
                // No system has more than 64 bytes of attributes.
                let mut attributes = [0usize; 16];
                let attributes = attributes.as_mut_ptr();
                let mut id: Id = 0;
                let result = unsafe {
                    pthread_attr_init(attributes);
                    let mut result = pthread_attr_setstacksize(attributes, size);
                    if result == 0 {
                        result = pthread_create(&mut id, attributes, start, data.cast());
                    }
                    pthread_attr_destroy(attributes);
                    result
                };
                if result != 0 {
                    drop(unsafe { Box::from_raw(data) });
                    return Err(io::Error::from_raw_os_error(result));
                }
                Ok(Self(id))
            }
            pub fn join(self) {
                let result = unsafe { pthread_join(self.into_id(), ptr::null_mut()) };
                assert!(
                    result == 0,
                    "failed to join thread: {}",
                    io::Error::from_raw_os_error(result)
                );
            }
            pub fn id(&self) -> Id {
                self.0
            }
            pub fn into_id(self) -> Id {
                mem::ManuallyDrop::new(self).0
            }
        }
        impl Drop for Thread {
            fn drop(&mut self) {
                unsafe { pthread_detach(self.0) };
            }
        }

        /// Makes the system call `__at_exit::run` at the end of the current thread.
        pub fn at_exit() {
            extern "C" fn run(_: *mut u8) {
                __at_exit::run();
            }
            unsafe {
                #[cfg(target_os = "macos")]
                {
                    #[link(name = "c")]
                    unsafe extern "C" {
                        fn _tlv_atexit(f: extern "C" fn(*mut u8), data: *mut u8);
                    }
                    _tlv_atexit(run, ptr::null_mut());
                }
                #[cfg(target_os = "linux")]
                {
                    #[link(name = "c")]
                    unsafe extern "C" {
                        fn __cxa_thread_atexit_impl(
                            f: extern "C" fn(*mut u8),
                            data: *mut u8,
                            object: *const u8,
                        ) -> i32;
                    }
                    // Any address of the program or library tells the system which one it is.
                    static OBJECT: u8 = 0;
                    __cxa_thread_atexit_impl(run, ptr::null_mut(), &OBJECT);
                }
            }
        }

        pub fn set_name(name: &CStr) {
            #[cfg(target_os = "macos")]
            unsafe extern "C" {
                fn pthread_setname_np(name: *const u8) -> i32;
            }
            #[cfg(target_os = "linux")]
            unsafe extern "C" {
                fn prctl(option: i32, name: *const u8, a: usize, b: usize, c: usize) -> i32;
            }
            // With the zero byte at the end. Longer names are cut.
            const LIMIT: usize = if cfg!(target_os = "macos") { 64 } else { 16 };
            let mut text = [0u8; LIMIT];
            for (to, from) in text[..LIMIT - 1].iter_mut().zip(name.to_bytes()) {
                *to = *from;
            }
            unsafe {
                #[cfg(target_os = "macos")]
                pthread_setname_np(text.as_ptr());
                #[cfg(target_os = "linux")]
                prctl(15, text.as_ptr(), 0, 0, 0);
            }
        }

        pub fn sleep(time: Duration) {
            const EINTR: i32 = 4;
            let mut rest = Timespec {
                tv_sec: time.as_secs().try_into().unwrap_or(i64::MAX),
                tv_nsec: time.subsec_nanos().into(),
            };
            let rest = &raw mut rest;
            unsafe { while nanosleep(rest, rest) != 0 && *io::__errno() == EINTR {} }
        }

        pub fn yield_now() {
            unsafe { sched_yield() };
        }

        // TODO: the quota of a control group on Linux.
        pub fn processors() -> io::Result<NonZero<usize>> {
            #[cfg(target_os = "linux")]
            {
                unsafe extern "C" {
                    fn sched_getaffinity(process: i32, size: usize, set: *mut u64) -> i32;
                }
                let mut set = [0u64; 16];
                if unsafe { sched_getaffinity(0, size_of_val(&set), set.as_mut_ptr()) } == 0 {
                    let count = set.iter().map(|part| part.count_ones() as usize).sum();
                    if let Some(count) = NonZero::new(count) {
                        return Ok(count);
                    }
                }
            }
            const ONLINE: i32 = if cfg!(target_os = "macos") { 58 } else { 84 };
            match unsafe { sysconf(ONLINE) } {
                -1 => Err(io::Error::last_os_error()),
                count => Ok(NonZero::new(count as usize).unwrap_or(NonZero::<usize>::MIN)),
            }
        }

        pub fn os_id() -> u64 {
            #[cfg(target_os = "macos")]
            {
                unsafe extern "C" {
                    fn pthread_threadid_np(thread: usize, id: *mut u64) -> i32;
                }
                let mut id = 0;
                unsafe { pthread_threadid_np(0, &mut id) };
                id
            }
            #[cfg(target_os = "linux")]
            {
                unsafe extern "C" {
                    fn syscall(number: isize, ...) -> isize;
                }
                const GETTID: isize = if cfg!(target_arch = "x86_64") { 186 } else { 178 };
                unsafe { syscall(GETTID) as u64 }
            }
        }
    }

    /// WASI Preview 1 has no threads.
    #[cfg(target_os = "wasi")]
    pub(crate) mod __native {
        use crate::ffi::{CStr, c_long};
        use crate::io;
        use crate::num::NonZero;
        use crate::thread::Main;
        use crate::time::Duration;

        pub type Id = u64;

        #[repr(C)]
        struct Timespec {
            tv_sec: i64,
            tv_nsec: c_long,
        }

        unsafe extern "C" {
            fn nanosleep(time: *const Timespec, rest: *mut Timespec) -> i32;
            fn sched_yield() -> i32;
        }

        pub enum Thread {}

        impl Thread {
            pub fn start(_stack_size: usize, _main: Main) -> io::Result<Self> {
                Err(io::Error::__UNSUPPORTED)
            }
            pub fn join(self) {
                match self {}
            }
            pub fn id(&self) -> Id {
                match *self {}
            }
            pub fn into_id(self) -> Id {
                match self {}
            }
        }

        /// The library calls `__at_exit::run` in the thread of `main` and before the exit.
        pub fn at_exit() {}
        pub fn set_name(_: &CStr) {}

        pub fn sleep(time: Duration) {
            let time = Timespec {
                tv_sec: time.as_secs().try_into().unwrap_or(i64::MAX),
                tv_nsec: time.subsec_nanos() as c_long,
            };
            unsafe { nanosleep(&time, crate::ptr::null_mut()) };
        }
        pub fn yield_now() {
            unsafe { sched_yield() };
        }
        pub fn processors() -> io::Result<NonZero<usize>> {
            Err(io::Error::__UNSUPPORTED)
        }
        pub fn os_id() -> u64 {
            1
        }
    }

    #[cfg(windows)]
    pub(crate) mod __native {
        use crate::boxed::Box;
        use crate::ffi::CStr;
        use crate::io;
        use crate::mem;
        use crate::num::NonZero;
        use crate::ptr;
        use crate::sync::OnceLock;
        use crate::thread::{Main, __at_exit, __run_thread};
        use crate::time::{Duration, __milliseconds};
        use crate::vec::Vec;

        /// A handle.
        pub type Id = *mut u8;

        #[repr(C)]
        struct SystemInfo {
            architecture: u32,
            page_size: u32,
            addresses: [usize; 3],
            processors: u32,
            rest: [u32; 3],
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateThread(
                attributes: *mut u8,
                stack_size: usize,
                main: extern "system" fn(*mut u8) -> u32,
                data: *mut u8,
                flags: u32,
                id: *mut u32,
            ) -> Id;
            fn WaitForSingleObject(handle: Id, milliseconds: u32) -> u32;
            fn CloseHandle(handle: Id) -> i32;
            fn GetCurrentThread() -> Id;
            fn GetCurrentThreadId() -> u32;
            fn SetThreadDescription(thread: Id, name: *const u16) -> i32;
            fn FlsAlloc(callback: extern "system" fn(*mut u8)) -> u32;
            fn FlsSetValue(index: u32, value: *mut u8) -> i32;
            fn GetSystemInfo(info: *mut SystemInfo);
            fn SwitchToThread() -> i32;
            fn Sleep(milliseconds: u32);
            fn CreateWaitableTimerExW(
                attributes: *mut u8,
                name: *const u16,
                flags: u32,
                access: u32,
            ) -> Id;
            fn SetWaitableTimer(
                timer: Id,
                due: *const i64,
                period: i32,
                callback: *mut u8,
                data: *mut u8,
                resumes: i32,
            ) -> i32;
        }
        const INFINITE: u32 = u32::MAX;

        /// A thread that runs on without its handle if nothing joins it.
        pub struct Thread(Id);

        // The system locks what the handle stands for.
        unsafe impl Send for Thread {}
        unsafe impl Sync for Thread {}

        impl Thread {
            pub fn start(stack_size: usize, main: Main) -> io::Result<Self> {
                extern "system" fn start(data: *mut u8) -> u32 {
                    __run_thread(data);
                    0
                }
                const IS_RESERVATION: u32 = 0x10000;
                let data = Box::into_raw(Box::new(main));
                let null = ptr::null_mut();
                let handle = unsafe {
                    CreateThread(null, stack_size, start, data.cast(), IS_RESERVATION, null.cast())
                };
                if handle.is_null() {
                    let error = io::Error::last_os_error();
                    drop(unsafe { Box::from_raw(data) });
                    return Err(error);
                }
                Ok(Self(handle))
            }
            pub fn join(self) {
                if unsafe { WaitForSingleObject(self.0, INFINITE) } == u32::MAX {
                    panic!("failed to join on thread: {}", io::Error::last_os_error());
                }
            }
            pub fn id(&self) -> Id {
                self.0
            }
            pub fn into_id(self) -> Id {
                mem::ManuallyDrop::new(self).0
            }
        }
        impl Drop for Thread {
            fn drop(&mut self) {
                unsafe { CloseHandle(self.0) };
            }
        }

        /// Makes the system call `__at_exit::run` at the end of the current thread.
        pub fn at_exit() {
            extern "system" fn run(_: *mut u8) {
                __at_exit::run();
            }
            // The system calls the function of a slot in each thread that has set the slot.
            static SLOT: OnceLock<u32> = OnceLock::new();
            let slot = *SLOT.get_or_init(|| unsafe { FlsAlloc(run) });
            unsafe { FlsSetValue(slot, ptr::without_provenance_mut(1)) };
        }

        pub fn set_name(name: &CStr) {
            let name = name.to_string_lossy();
            let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
            unsafe { SetThreadDescription(GetCurrentThread(), name.as_ptr()) };
        }

        pub fn sleep(time: Duration) {
            if time.is_zero() || !sleep_precisely(time) {
                unsafe { Sleep(__milliseconds(time)) };
            }
        }
        fn sleep_precisely(time: Duration) -> bool {
            const HIGH_RESOLUTION: u32 = 2;
            const ALL_ACCESS: u32 = 0x1F_0003;
            // A negative number of 100 ns is a time from now on.
            let Ok(due) = i64::try_from(time.as_nanos().div_ceil(100)) else {
                return false;
            };
            let (due, null) = (-due, ptr::null_mut());
            unsafe {
                let timer = CreateWaitableTimerExW(null, null.cast(), HIGH_RESOLUTION, ALL_ACCESS);
                if timer.is_null() {
                    return false;
                }
                let is_done = SetWaitableTimer(timer, &due, 0, null, null, 0) != 0
                    && WaitForSingleObject(timer, INFINITE) == 0;
                CloseHandle(timer);
                is_done
            }
        }

        pub fn yield_now() {
            unsafe { SwitchToThread() };
        }

        pub fn processors() -> io::Result<NonZero<usize>> {
            let count = unsafe {
                let mut info = mem::zeroed::<SystemInfo>();
                GetSystemInfo(&mut info);
                info.processors as usize
            };
            Ok(NonZero::new(count).unwrap_or(NonZero::<usize>::MIN))
        }

        pub fn os_id() -> u64 {
            unsafe { GetCurrentThreadId().into() }
        }
    }
}
