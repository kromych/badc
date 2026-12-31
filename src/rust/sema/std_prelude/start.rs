/// What a program does before its first function runs.
#[cfg(unix)]
mod __start {
    /// Opens the null device in place of the standard streams that are closed. The next files that
    /// the program opens would be in their place.
    pub fn open_streams() {
        unsafe extern "C" {
            fn fcntl(fd: i32, command: i32, ...) -> i32;
            fn open(path: *const u8, flags: i32, ...) -> i32;
        }
        const F_GETFD: i32 = 1;
        const O_RDWR: i32 = 2;
        for fd in 0..3 {
            // A new descriptor has the lowest free number.
            if unsafe { fcntl(fd, F_GETFD) } == -1
                && unsafe { open(c"/dev/null".as_ptr().cast(), O_RDWR) } == -1
            {
                crate::process::abort();
            }
        }
    }
}

/// The message for a thread that has used its whole stack. Below that is a page without access,
/// which every function touches first, so the program ends there.
#[cfg(unix)]
mod __stack_end {
    use crate::cell::Cell;
    use crate::process;
    use crate::ptr;
    use crate::sync::atomic::{AtomicBool, Ordering};

    /// The first address of the page without access, and the first one behind it. In older
    /// versions of glibc the page is the lowest one of the stack.
    #[thread_local]
    static END: Cell<(usize, usize)> = Cell::new((0, 0));

    /// Whether the program has the handler.
    static IS_ON: AtomicBool = AtomicBool::new(false);

    #[cfg(target_os = "macos")]
    mod abi {
        pub const SIGBUS: i32 = 10;
        pub const SA_ONSTACK: i32 = 1;
        pub const SA_SIGINFO: i32 = 0x40;
        pub const SS_DISABLE: i32 = 4;
        pub const MAP_PRIVATE_ANONYMOUS: i32 = 0x1002;

        #[repr(C)]
        pub struct Action {
            pub handler: usize,
            pub mask: u32,
            pub flags: i32,
        }
        #[repr(C)]
        pub struct Stack {
            pub start: *mut u8,
            pub size: usize,
            pub flags: i32,
        }
        #[repr(C)]
        pub struct Info {
            numbers: [u32; 6],
            pub address: usize,
        }
    }

    #[cfg(target_os = "linux")]
    mod abi {
        pub const SIGBUS: i32 = 7;
        pub const SA_ONSTACK: i32 = 0x0800_0000;
        pub const SA_SIGINFO: i32 = 4;
        pub const SS_DISABLE: i32 = 2;
        pub const MAP_PRIVATE_ANONYMOUS: i32 = 0x22;

        #[repr(C)]
        pub struct Action {
            pub handler: usize,
            pub mask: [u64; 16],
            pub flags: i32,
            restorer: usize,
        }
        #[repr(C)]
        pub struct Stack {
            pub start: *mut u8,
            pub flags: i32,
            pub size: usize,
        }
        #[repr(C)]
        pub struct Info {
            numbers: [u32; 4],
            pub address: usize,
        }
    }

    use abi::*;

    const SIGSEGV: i32 = 11;
    const SIG_DFL: usize = 0;
    const PROT_NONE: i32 = 0;
    const PROT_READ_WRITE: i32 = 3;

    unsafe extern "C" {
        fn sigaction(signal: i32, new: *const Action, old: *mut Action) -> i32;
        fn sigaltstack(new: *const Stack, old: *mut Stack) -> i32;
        fn mmap(at: *mut u8, size: usize, access: i32, flags: i32, fd: i32, offset: i64) -> *mut u8;
        fn mprotect(at: *mut u8, size: usize, access: i32) -> i32;
        fn munmap(at: *mut u8, size: usize) -> i32;
        fn getpagesize() -> i32;
        fn pthread_self() -> usize;
    }

    /// The lowest address of the stack of this thread, or 0.
    #[cfg(target_os = "macos")]
    fn lowest() -> usize {
        unsafe extern "C" {
            fn pthread_get_stackaddr_np(thread: usize) -> usize;
            fn pthread_get_stacksize_np(thread: usize) -> usize;
        }
        let thread = unsafe { pthread_self() };
        unsafe { pthread_get_stackaddr_np(thread) - pthread_get_stacksize_np(thread) }
    }

    #[cfg(target_os = "linux")]
    fn lowest() -> usize {
        unsafe extern "C" {
            fn pthread_getattr_np(thread: usize, attributes: *mut usize) -> i32;
            fn pthread_attr_getstack(
                attributes: *const usize,
                start: *mut usize,
                size: *mut usize,
            ) -> i32;
            fn pthread_attr_destroy(attributes: *mut usize) -> i32;
        }
        let (mut start, mut size) = (0, 0);
        // As in `thread`, no system has more than 64 bytes of attributes.
        let mut attributes = [0usize; 16];
        let attributes = attributes.as_mut_ptr();
        if unsafe { pthread_getattr_np(pthread_self(), attributes) } == 0 {
            unsafe {
                pthread_attr_getstack(attributes, &mut start, &mut size);
                pthread_attr_destroy(attributes);
            }
        }
        start
    }

    unsafe extern "C" fn handle(signal: i32, info: *const Info, _context: *mut u8) {
        let address = unsafe { (*info).address };
        let (start, end) = END.get();
        if (start..end).contains(&address) {
            crate::thread::__with_name(|name| {
                let (name, id) = (name.unwrap_or("<unknown>"), crate::thread::__os_id());
                crate::__std_panicking::report(format_args!(
                    "\nthread '{name}' ({id}) has overflowed its stack\n\
                     fatal runtime error: stack overflow, aborting\n"
                ));
            });
            process::abort();
        }
        // The access happens again, without this function.
        let mut action = unsafe { crate::mem::zeroed::<Action>() };
        action.handler = SIG_DFL;
        unsafe { sigaction(signal, &action, ptr::null_mut()) };
    }

    /// The other stack of a thread, on which the handler runs.
    pub struct HandlerStack(*mut u8);

    /// For the frames of the handler and those of the message, which at `-O0` can be large.
    const SIZE: usize = 1 << 17;

    impl HandlerStack {
        /// Gives this thread one, if the program has the handler.
        pub fn new() -> Self {
            const NONE: HandlerStack = HandlerStack(ptr::null_mut());
            if !IS_ON.load(Ordering::Acquire) {
                return NONE;
            }
            let page = unsafe { getpagesize() } as usize;
            let lowest = lowest();
            END.set((lowest.saturating_sub(page), lowest + if cfg!(target_os = "linux") { page } else { 0 }));
            let mut old = unsafe { crate::mem::zeroed::<Stack>() };
            unsafe { sigaltstack(ptr::null(), &mut old) };
            if old.flags & SS_DISABLE == 0 {
                return NONE;
            }
            let (access, flags) = (PROT_READ_WRITE, MAP_PRIVATE_ANONYMOUS);
            let memory = unsafe { mmap(ptr::null_mut(), page + SIZE, access, flags, -1, 0) };
            if memory.addr() == usize::MAX {
                return NONE;
            }
            unsafe { mprotect(memory, page, PROT_NONE) };
            let mut own = unsafe { crate::mem::zeroed::<Stack>() };
            (own.start, own.size) = (unsafe { memory.add(page) }, SIZE);
            unsafe { sigaltstack(&own, ptr::null_mut()) };
            Self(memory)
        }
    }

    impl Drop for HandlerStack {
        fn drop(&mut self) {
            if self.0.is_null() {
                return;
            }
            let mut none = unsafe { crate::mem::zeroed::<Stack>() };
            (none.flags, none.size) = (SS_DISABLE, SIZE);
            let page = unsafe { getpagesize() } as usize;
            unsafe {
                sigaltstack(&none, ptr::null_mut());
                munmap(self.0, page + SIZE);
            }
        }
    }

    /// Has the program say that a thread has used its stack, unless it does something else about
    /// the signals already.
    pub fn watch() {
        for signal in [SIGSEGV, SIGBUS] {
            let mut action = unsafe { crate::mem::zeroed::<Action>() };
            unsafe { sigaction(signal, ptr::null(), &mut action) };
            if action.handler == SIG_DFL {
                action.handler = handle as *const () as usize;
                action.flags = SA_SIGINFO | SA_ONSTACK;
                unsafe { sigaction(signal, &action, ptr::null_mut()) };
                IS_ON.store(true, Ordering::Release);
            }
        }
        // The first thread keeps it to the end.
        crate::mem::forget(HandlerStack::new());
    }
}

/// The message for a thread that has used its whole stack.
#[cfg(windows)]
mod __stack_end {

    #[repr(C)]
    struct Pointers {
        record: *const u32,
        context: *mut u8,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AddVectoredExceptionHandler(
            is_first: u32,
            handler: unsafe extern "system" fn(*const Pointers) -> i32,
        ) -> *mut u8;
        fn SetThreadStackGuarantee(size: *mut u32) -> i32;
    }

    unsafe extern "system" fn handle(pointers: *const Pointers) -> i32 {
        const EXCEPTION_STACK_OVERFLOW: u32 = 0xc000_00fd;
        const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
        if unsafe { *(*pointers).record } == EXCEPTION_STACK_OVERFLOW {
            crate::thread::__with_name(|name| {
                let (name, id) = (name.unwrap_or("<unknown>"), crate::thread::__os_id());
                crate::__std_panicking::report(format_args!(
                    "\nthread '{name}' ({id}) has overflowed its stack\n"
                ));
            });
        }
        EXCEPTION_CONTINUE_SEARCH
    }

    /// The part of the stack of a thread that is left for the handler.
    pub struct HandlerStack;

    impl HandlerStack {
        pub fn new() -> Self {
            // Enough for the message at `-O0`.
            let mut size = 0x10000;
            unsafe { SetThreadStackGuarantee(&mut size) };
            Self
        }
    }

    /// Has the program say that a thread has used its stack.
    pub fn watch() {
        unsafe { AddVectoredExceptionHandler(0, handle) };
        HandlerStack::new();
    }
}
