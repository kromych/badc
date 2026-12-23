//! In-process JIT runtime.
//!
//! Lowers the program with the same encoder + lowering pass the AOT
//! native backend uses, then loads the result into an mmap'd
//! executable page and calls into it. No `_start` stub: Rust calls
//! `main` directly with argc/argv in System V / AAPCS64 ABI
//! registers, which is exactly what the AOT `_start` stub would have
//! set up.
//!
//! ## Supported hosts
//!
//! * **Linux/aarch64** -- mmap RW, mprotect to RX, dc cvau / ic ivau
//!   I-cache flush.
//! * **Linux/x86_64** -- mmap RW, mprotect to RX, no I-cache flush
//!   (x86 has coherent I-cache).
//! * **macOS/aarch64 (Apple Silicon)** -- mmap RWX with `MAP_JIT`,
//!   then toggle the per-thread W^X bit via `pthread_jit_write_protect_np`
//!   to enable writes during patching, again to enable execution
//!   before the call. `sys_icache_invalidate` flushes the I-cache.
//! * **Windows/x86_64 + Windows/aarch64** -- VirtualAlloc with
//!   PAGE_READWRITE, VirtualProtect to PAGE_EXECUTE_READ once
//!   patches are in. FlushInstructionCache for I-cache (no-op on
//!   x86, real on aarch64). Symbol resolution goes through
//!   LoadLibraryA + GetProcAddress per declared dylib (kernel32,
//!   msvcrt, ws2_32, ...).
//!
//! ## How libc is reached
//!
//! A writable "fake GOT" region holds one `u64` slot per resolved
//! import. POSIX populates it with `dlopen(NULL, RTLD_NOW)` +
//! `dlsym` for each symbol; Windows walks each declared dylib with
//! `LoadLibraryA` + `GetProcAddress`. The
//! codegen's existing GOT relocations get patched against this
//! region using the same instruction-encoding logic the AOT writers
//! use. There's no `_start` libc-exit fixup -- Rust catches `main`'s
//! return value directly via the `extern "C"` transmute call.
//!
//! The on-demand C-library sources join the run as further units, as a
//! native link joins them, binding ahead of the loaded libraries.
//!
//! macOS/aarch64 needs the `MAP_JIT` + `pthread_jit_write_protect_np`
//! toggle to satisfy the hardware-enforced W^X on Apple Silicon.
//! Works with cargo's ad-hoc-signed binaries; a hardened-runtime
//! binary would need `com.apple.security.cs.allow-jit`.

use alloc::string::String;

use super::super::diag::Diagnostic;
use super::super::error::C5Error;
use super::super::program::Program;
use super::NativeOptions;
use crate::c5::target::Target;

#[cfg(test)]
thread_local! {
    /// Set by a test: the next load on this thread fails once its units are
    /// placed.
    pub(crate) static FAIL_ONCE_PLACED: core::cell::Cell<bool> =
        const { core::cell::Cell::new(false) };
    /// Set by a test: the address a load on this thread asks the system to
    /// map a unit's data at.
    pub(crate) static DATA_AT: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// Read by a test: the times a release has waited for a handler's call.
#[cfg(all(test, windows))]
pub(crate) static RELEASE_WAITS: core::sync::atomic::AtomicUsize =
    core::sync::atomic::AtomicUsize::new(0);

/// The calling process's environment vector, which `main` takes as its
/// third parameter (C17 J.5.1) and a C library passes to constructors:
/// `environ` on Linux, `_NSGetEnviron` on macOS, and on Windows the vector
/// msvcrt's `__getmainargs` fills, as an image's startup passes it. Null
/// on a host the JIT does not run on.
pub fn host_environment() -> *const *const core::ffi::c_char {
    #[cfg(all(feature = "std", target_os = "linux"))]
    {
        unsafe extern "C" {
            static environ: *const *const core::ffi::c_char;
        }
        unsafe { environ }
    }
    #[cfg(all(feature = "std", target_os = "macos"))]
    {
        unsafe extern "C" {
            fn _NSGetEnviron() -> *mut *const *const core::ffi::c_char;
        }
        unsafe { *_NSGetEnviron() }
    }
    #[cfg(all(feature = "std", target_os = "windows"))]
    {
        use core::ffi::{c_char, c_int, c_void};
        unsafe extern "system" {
            fn LoadLibraryA(name: *const c_char) -> *mut c_void;
            fn GetProcAddress(handle: *mut c_void, name: *const c_char) -> *mut c_void;
        }
        type GetMainArgs = unsafe extern "C" fn(
            *mut c_int,
            *mut *mut *mut c_char,
            *mut *mut *mut c_char,
            c_int,
            *mut c_int,
        ) -> c_int;
        let crt = unsafe { LoadLibraryA(c"msvcrt.dll".as_ptr()) };
        let f = if crt.is_null() {
            core::ptr::null_mut()
        } else {
            unsafe { GetProcAddress(crt, c"__getmainargs".as_ptr()) }
        };
        if f.is_null() {
            return core::ptr::null();
        }
        let f: GetMainArgs = unsafe { core::mem::transmute(f) };
        let (mut argc, mut argv, mut envp, mut startup) =
            (0, core::ptr::null_mut(), core::ptr::null_mut(), 0);
        unsafe { f(&mut argc, &mut argv, &mut envp, 0, &mut startup) };
        envp as *const *const c_char
    }
    #[cfg(not(all(
        feature = "std",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    )))]
    {
        core::ptr::null()
    }
}

/// Compile, lower, and run `program` in-process. Returns the exit
/// code as it would appear from a child process. `args` becomes the
/// hosted program's argv. Discards what the lowering reports; a
/// caller with a diagnostic configuration passes a reporter to
/// [`jit_run_with_options`].
pub fn jit_run(program: &Program, args: &[String]) -> Result<i32, C5Error> {
    jit_run_with_options(program, args, NativeOptions::default(), &mut |_| {})
}

/// Variant of [`jit_run`] that accepts user-controllable
/// [`NativeOptions`]. `optimize` runs the SSA optimization passes
/// before lowering (the same passes the native `-O` path uses, since
/// both share `x86_64::lower` / `aarch64::lower`); the other knobs
/// control `OutputKind`, DWARF emission, and so on.
///
/// `report` takes each diagnostic the lowering produced, before the
/// image runs: the image may call `exit`, which ends the process, so
/// a report cannot ride the return value. A row the command line
/// raised to an error fails the lowering instead.
pub fn jit_run_with_options(
    program: &Program,
    args: &[String],
    options: NativeOptions,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<i32, C5Error> {
    if program.target.is_wasm() {
        return Err(C5Error::hard(
            crate::c5::diag::Code::UNSUPPORTED,
            "JIT is not supported for WebAssembly",
        ));
    }
    #[cfg(all(
        feature = "std",
        any(
            target_os = "linux",
            all(target_os = "macos", target_arch = "aarch64"),
            target_os = "windows",
        ),
    ))]
    {
        #[cfg(feature = "linker")]
        {
            let front =
                crate::c5::compiler::CompileOptions::default().with_optimize(options.optimize);
            let sources = crate::c5::linker::OnDemandSources::new(Target::host(), front);
            jit_impl::jit_run(program, args, options, Some(&sources), report)
        }
        #[cfg(not(feature = "linker"))]
        jit_impl::jit_run(program, args, options, None, report)
    }
    #[cfg(not(all(
        feature = "std",
        any(
            target_os = "linux",
            all(target_os = "macos", target_arch = "aarch64"),
            target_os = "windows",
        ),
    )))]
    {
        let _ = (program, args, options, report);
        Err(C5Error::internal(
            "JIT: requires the `std` feature on Linux (any arch), \
             macOS/aarch64, or Windows (x86_64 / aarch64)",
        ))
    }
}

/// [`jit_run_with_options`] joining `sources` as a native link joins them.
#[cfg(feature = "linker")]
pub fn jit_run_with_sources(
    program: &Program,
    args: &[String],
    options: NativeOptions,
    sources: &crate::c5::linker::OnDemandSources,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<i32, C5Error> {
    if program.target.is_wasm() {
        return Err(C5Error::hard(
            crate::c5::diag::Code::UNSUPPORTED,
            "JIT is not supported for WebAssembly",
        ));
    }
    #[cfg(all(
        feature = "std",
        any(
            target_os = "linux",
            all(target_os = "macos", target_arch = "aarch64"),
            target_os = "windows",
        ),
    ))]
    {
        jit_impl::jit_run(program, args, options, Some(sources), report)
    }
    #[cfg(not(all(
        feature = "std",
        any(
            target_os = "linux",
            all(target_os = "macos", target_arch = "aarch64"),
            target_os = "windows",
        ),
    )))]
    {
        let _ = sources;
        jit_run_with_options(program, args, options, report)
    }
}

/// A program the JIT mapped into this process, as a loader maps a shared
/// object: [`jit_load`] runs its constructors, and dropping it runs the
/// `atexit` handlers registered on the dropping thread and its destructors,
/// last registered first, and unmaps it. The addresses it returns are valid
/// while it lives; an `exit` the program calls ends the process.
pub struct JitModule {
    loaded: Loaded,
}

#[cfg(all(
    feature = "std",
    any(
        target_os = "linux",
        all(target_os = "macos", target_arch = "aarch64"),
        target_os = "windows",
    ),
))]
type Loaded = jit_impl::Loaded;
#[cfg(not(all(
    feature = "std",
    any(
        target_os = "linux",
        all(target_os = "macos", target_arch = "aarch64"),
        target_os = "windows",
    ),
)))]
type Loaded = core::convert::Infallible;

impl JitModule {
    /// The address of the function or object the program defines with
    /// external linkage as `name`.
    pub fn symbol(&self, name: &str) -> Option<*const core::ffi::c_void> {
        self.symbols().find(|&(n, _)| n == name).map(|(_, a)| a)
    }

    /// Each function and object the program defines with external
    /// linkage, by name, with its address.
    pub fn symbols(&self) -> impl Iterator<Item = (&str, *const core::ffi::c_void)> {
        #[cfg(all(
            feature = "std",
            any(
                target_os = "linux",
                all(target_os = "macos", target_arch = "aarch64"),
                target_os = "windows",
            ),
        ))]
        return (self.loaded.symbols.iter())
            .map(|(n, &a)| (n.as_str(), a as *const core::ffi::c_void));
        #[cfg(not(all(
            feature = "std",
            any(
                target_os = "linux",
                all(target_os = "macos", target_arch = "aarch64"),
                target_os = "windows",
            ),
        )))]
        core::iter::empty()
    }

    /// The machine code of the program's unit, as mapped.
    pub fn code(&self) -> &[u8] {
        #[cfg(all(
            feature = "std",
            any(
                target_os = "linux",
                all(target_os = "macos", target_arch = "aarch64"),
                target_os = "windows",
            ),
        ))]
        return self.loaded.code();
        #[cfg(not(all(
            feature = "std",
            any(
                target_os = "linux",
                all(target_os = "macos", target_arch = "aarch64"),
                target_os = "windows",
            ),
        )))]
        match self.loaded {}
    }
}

impl Drop for JitModule {
    fn drop(&mut self) {
        #[cfg(all(
            feature = "std",
            any(
                target_os = "linux",
                all(target_os = "macos", target_arch = "aarch64"),
                target_os = "windows",
            ),
        ))]
        self.loaded.stop();
    }
}

/// Map `program` into this process for the host and run its constructors,
/// without running `main`; `report` takes each diagnostic the lowering
/// produced. A program without `main` is compiled with
/// `CompileOptions::with_no_entry_point`.
pub fn jit_load(
    program: &Program,
    options: NativeOptions,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<JitModule, C5Error> {
    #[cfg(all(
        feature = "std",
        any(
            target_os = "linux",
            all(target_os = "macos", target_arch = "aarch64"),
            target_os = "windows",
        ),
    ))]
    {
        #[cfg(feature = "linker")]
        let sources = crate::c5::linker::OnDemandSources::new(
            Target::host(),
            crate::c5::compiler::CompileOptions::default().with_optimize(options.optimize),
        );
        #[cfg(feature = "linker")]
        let sources = Some(&sources);
        #[cfg(not(feature = "linker"))]
        let sources = None;
        let loaded = jit_impl::load(program, options, sources, report, false)?;
        loaded.start();
        Ok(JitModule { loaded })
    }
    #[cfg(not(all(
        feature = "std",
        any(
            target_os = "linux",
            all(target_os = "macos", target_arch = "aarch64"),
            target_os = "windows",
        ),
    )))]
    {
        let _ = (program, options, report);
        Err(C5Error::internal(
            "JIT: requires the `std` feature on Linux (any arch), \
             macOS/aarch64, or Windows (x86_64 / aarch64)",
        ))
    }
}

/// A program the JIT mapped to own the process, as an image does: its exit
/// calls and `atexit` registrations are the C library's, and
/// [`JitProcess::exec`] runs it and ends the process.
pub struct JitProcess {
    process: Process,
}

// SAFETY: the mappings and library handles are the process's; nothing of
// the loaded program belongs to the thread that loaded it.
unsafe impl Send for JitProcess {}

#[cfg(all(
    feature = "std",
    any(
        target_os = "linux",
        all(target_os = "macos", target_arch = "aarch64"),
        target_os = "windows",
    ),
))]
type Process = jit_impl::Process;
#[cfg(not(all(
    feature = "std",
    any(
        target_os = "linux",
        all(target_os = "macos", target_arch = "aarch64"),
        target_os = "windows",
    ),
)))]
type Process = core::convert::Infallible;

impl JitProcess {
    /// Run the constructors and `main` with `args` as its argument vector
    /// on this thread, then the C library's `exit` with `main`'s value
    /// (C17 5.1.2.2.3). An image runs `main` on the process's initial
    /// thread, which a caller after the same signals, thread-specific
    /// data and thread identity calls this on.
    pub fn exec(self, args: &[String]) -> ! {
        #[cfg(all(
            feature = "std",
            any(
                target_os = "linux",
                all(target_os = "macos", target_arch = "aarch64"),
                target_os = "windows",
            ),
        ))]
        self.process.exec(args);
        #[cfg(not(all(
            feature = "std",
            any(
                target_os = "linux",
                all(target_os = "macos", target_arch = "aarch64"),
                target_os = "windows",
            ),
        )))]
        {
            let _ = args;
            match self.process {}
        }
    }
}

/// Map `program` into this process for the host to own it, joining
/// `sources` as a native link joins them; `report` takes each diagnostic
/// the lowering produced.
#[cfg(feature = "linker")]
pub fn jit_load_process(
    program: &Program,
    options: NativeOptions,
    sources: &crate::c5::linker::OnDemandSources,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<JitProcess, C5Error> {
    #[cfg(all(
        feature = "std",
        any(
            target_os = "linux",
            all(target_os = "macos", target_arch = "aarch64"),
            target_os = "windows",
        ),
    ))]
    {
        let process = jit_impl::load_process(program, options, Some(sources), report)?;
        Ok(JitProcess { process })
    }
    #[cfg(not(all(
        feature = "std",
        any(
            target_os = "linux",
            all(target_os = "macos", target_arch = "aarch64"),
            target_os = "windows",
        ),
    )))]
    {
        let _ = (program, options, sources, report);
        Err(C5Error::internal(
            "JIT: requires the `std` feature on Linux (any arch), \
             macOS/aarch64, or Windows (x86_64 / aarch64)",
        ))
    }
}

/// Pick the target appropriate for the current host. JIT only knows
/// how to lower for the host arch -- there's no cross-arch JIT.
#[allow(dead_code)]
fn host_target() -> Result<Target, C5Error> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Ok(Target::MacOSAarch64)
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Ok(Target::LinuxAarch64)
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Ok(Target::LinuxX64)
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        Ok(Target::WindowsAarch64)
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Ok(Target::WindowsX64)
    } else {
        Err(C5Error::internal(
            "JIT: host OS/arch unsupported (need Linux/aarch64, Linux/x86_64, \
             macOS/aarch64, Windows/aarch64, or Windows/x86_64)",
        ))
    }
}

#[cfg(all(
    feature = "std",
    any(
        target_os = "linux",
        all(target_os = "macos", target_arch = "aarch64"),
        target_os = "windows",
    ),
))]
mod jit_impl {
    use super::super::super::diag::{Code, Diagnostic};
    use super::super::super::error::C5Error;
    use super::super::super::program::Program;
    use super::super::ssa::shadow;
    use super::super::{AddrPart, Build, NativeOptions, ResolvedImports, UnitDef, UnitDefs};
    use super::host_target;
    use crate::c5::object::weak_undef;
    use crate::c5::target::Target;
    use alloc::collections::{BTreeMap, BTreeSet};
    use alloc::format;
    use alloc::string::String;
    // Only the POSIX bind_imports path uses `to_string` (for the
    // dlopen-NULL error); Windows reaches for `format!` instead.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    use alloc::vec::Vec;
    use std::cell::RefCell;
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};

    thread_local! {
        /// atexit handlers registered by JIT'd code during the
        /// currently-executing `jit_run`, in registration order. C11
        /// 7.22.4.2p1 requires LIFO drain order; the post-`main_fn`
        /// drain walks the Vec in reverse.
        ///
        /// Each entry carries the raw handler pointer plus an argument
        /// word. C89-style `atexit(handler)` stores the handler as a
        /// `(void)` function and ignores the arg; `__cxa_atexit(handler,
        /// arg, dso)` stores the handler as a `(void*)` function and
        /// the arg word it was given. Both shapes are ABI-compatible
        /// with `extern "C" fn(*mut c_void)` on every supported target:
        /// the extra register on a no-arg handler call is harmless.
        ///
        /// Scoped to the executing thread so concurrent `jit_run`
        /// invocations on the cargo test harness's parallel scheduler
        /// do not see each other's handler PCs. `jit_run` saves any
        /// pre-existing entries (a nested call) on entry, drains the
        /// current call's entries after `main_fn` returns, then
        /// restores the prior state. arg is stored as `usize` so the
        /// `RefCell<Vec<...>>` need not enforce `Sync` on the raw
        /// pointer; the lifetime is owned by the JIT data region the
        /// caller passed in (typically NULL or a `&__dso_handle`).
        static JIT_ATEXIT_CHAIN: RefCell<Vec<(extern "C" fn(*mut c_void), usize)>> =
            const { RefCell::new(Vec::new()) };
        /// The `at_quick_exit` handlers, which `quick_exit` runs instead.
        static JIT_QUICK_EXIT_CHAIN: RefCell<Vec<extern "C" fn()>> =
            const { RefCell::new(Vec::new()) };
    }

    /// Replacement for libc's `atexit` when JIT'd code resolves
    /// the symbol through `dlsym`. C89 signature: handler takes
    /// no args. We coerce it to the `(void*)` shape and store a
    /// NULL arg so the drain path can run both shapes uniformly.
    extern "C" fn jit_atexit_thunk(handler: extern "C" fn()) -> c_int {
        let handler_with_arg: extern "C" fn(*mut c_void) =
            unsafe { core::mem::transmute(handler as *const ()) };
        push_atexit_entry(handler_with_arg, core::ptr::null_mut())
    }

    /// Replacement for libc's `__cxa_atexit` when JIT'd code
    /// resolves the symbol through `dlsym`. glibc's `atexit()` is
    /// a header-side inline that forwards to `__cxa_atexit(fn,
    /// NULL, &__dso_handle)`, so on Linux the JIT-side `atexit`
    /// call lands here instead of on `jit_atexit_thunk`. The
    /// `dso_handle` arg is ignored: the JIT runtime owns the
    /// lifetime of the handler region.
    extern "C" fn jit_cxa_atexit_thunk(
        handler: extern "C" fn(*mut c_void),
        arg: *mut c_void,
        _dso_handle: *mut c_void,
    ) -> c_int {
        push_atexit_entry(handler, arg)
    }

    fn push_atexit_entry(handler: extern "C" fn(*mut c_void), arg: *mut c_void) -> c_int {
        // Stash arg as usize so the RefCell holds plain data; the
        // pointer survives the round-trip because the JIT runtime
        // owns the arg's lifetime (callers pass NULL or a
        // `&__dso_handle` from the JIT data region).
        JIT_ATEXIT_CHAIN.with(|chain| chain.borrow_mut().push((handler, arg as usize)));
        0
    }

    /// Register the guest's `__attribute__((destructor))` functions on the
    /// atexit chain, which drains LIFO when the program ends, so they fire
    /// in reverse of their `.init_array` layout -- a C library's
    /// `.fini_array` walk -- and after any handler a constructor installs.
    fn register_dtors(fini_addrs: &[usize]) {
        for &addr in fini_addrs {
            // A no-arg destructor is ABI-compatible with the `(void*)`
            // atexit handler shape; the extra argument register is unread.
            let dtor: extern "C" fn(*mut c_void) =
                unsafe { core::mem::transmute(addr as *const ()) };
            push_atexit_entry(dtor, core::ptr::null_mut());
        }
    }

    thread_local! {
        /// On the worker thread running the guest, where `enter_main` saved
        /// the stack pointer (POSIX) or 1 (Windows); 0 on any other thread.
        static JIT_EXIT_CONTEXT: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
        /// Set when the guest ended the program by an exit call rather than
        /// by returning from the function `enter_main` called.
        static JIT_EXITED: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
    }

    unsafe extern "C" {
        fn _exit(status: c_int) -> !;
    }

    /// Replacement for libc's `exit`. C99 7.20.4.3: the atexit handlers
    /// run first. `atexit` was intercepted into the JIT-side chain, which the
    /// host's `exit` knows nothing about. The program then ends as a return
    /// from its `main` does: the process is the test runner's or the
    /// driver's, and outlives the program. The C library's streams are the
    /// process's, and the process's own `exit` flushes them; walking them
    /// here would contend with every other program the process runs.
    extern "C" fn jit_exit_thunk(status: c_int) -> ! {
        drain_jit_atexit_chain();
        end_program(status, true)
    }

    /// Replacement for `_exit` and `_Exit`, which run no atexit handler
    /// (C99 7.20.4.4, POSIX `_exit`).
    extern "C" fn jit_immediate_exit_thunk(status: c_int) -> ! {
        JIT_ATEXIT_CHAIN.with(|chain| chain.borrow_mut().clear());
        JIT_QUICK_EXIT_CHAIN.with(|chain| chain.borrow_mut().clear());
        end_program(status, false)
    }

    /// Replacement for `quick_exit`: the `at_quick_exit` handlers run, last
    /// registered first, and then no atexit handler (C11 7.22.4.7).
    extern "C" fn jit_quick_exit_thunk(status: c_int) -> ! {
        while let Some(handler) = JIT_QUICK_EXIT_CHAIN.with(|chain| chain.borrow_mut().pop()) {
            handler();
        }
        jit_immediate_exit_thunk(status)
    }

    /// Replacement for `at_quick_exit` and glibc's `__cxa_at_quick_exit`,
    /// whose second operand names the registering object.
    extern "C" fn jit_at_quick_exit_thunk(handler: extern "C" fn(), _dso: *mut c_void) -> c_int {
        JIT_QUICK_EXIT_CHAIN.with(|chain| chain.borrow_mut().push(handler));
        0
    }

    /// End the guest program with `status`. On the worker thread the call
    /// `run_program` made returns it; the frames between are the guest's
    /// and the exit thunks', which hold nothing to drop. A thread the guest
    /// started has nowhere to return to, and its exit ends the process, as
    /// C specifies.
    fn end_program(status: c_int, ran_handlers: bool) -> ! {
        let context = JIT_EXIT_CONTEXT.with(|c| c.get());
        if context != 0 {
            JIT_EXITED.with(|e| e.set(true));
            leave_program(context, status);
        }
        if ran_handlers {
            std::process::exit(status);
        }
        unsafe { _exit(status) }
    }

    /// Run the guest's constructors and its `main` on this thread, then
    /// end the program as `exit` does with `main`'s value (C99 5.1.2.2.3).
    /// An exit call in any of them, or in a handler, ends it early; returns
    /// the program's status.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn run_program(
        init_addrs: &[usize],
        fini_addrs: &[usize],
        entry: usize,
        argc: c_int,
        argv: *const *const c_char,
    ) -> c_int {
        register_dtors(fini_addrs);
        let envp = super::host_environment();
        let mut saved = 0usize;
        let saved = &raw mut saved;
        JIT_EXIT_CONTEXT.with(|c| c.set(saved as usize));
        let exited = || JIT_EXITED.with(|e| e.replace(false));
        let status = 'run: {
            for &ctor in init_addrs {
                let status = unsafe { enter_main(saved, ctor, argc, argv, envp) };
                if exited() {
                    break 'run status;
                }
            }
            let status = unsafe { enter_main(saved, entry, argc, argv, envp) };
            if exited() {
                break 'run status;
            }
            let exit = jit_exit_thunk as *const () as usize;
            let null = core::ptr::null();
            unsafe { enter_main(saved, exit, status, null, null) }
        };
        JIT_EXIT_CONTEXT.with(|c| c.set(0));
        status
    }

    /// The same on Windows, where the guest's thread ends with its status:
    /// every path leaves through `ExitThread`, so this never returns.
    #[cfg(target_os = "windows")]
    fn run_program(
        init_addrs: &[usize],
        fini_addrs: &[usize],
        entry: usize,
        argc: c_int,
        argv: *const *const c_char,
    ) -> ! {
        register_dtors(fini_addrs);
        JIT_EXIT_CONTEXT.with(|c| c.set(1));
        for &addr in init_addrs {
            let ctor: extern "C" fn() = unsafe { core::mem::transmute(addr as *const ()) };
            ctor();
        }
        let main_fn: extern "C" fn(c_int, *const *const c_char, *const *const c_char) -> c_int =
            unsafe { core::mem::transmute(entry as *const ()) };
        jit_exit_thunk(main_fn(argc, argv, super::host_environment()))
    }

    #[cfg(target_os = "windows")]
    fn leave_program(_context: usize, status: c_int) -> ! {
        unsafe extern "system" {
            fn ExitThread(code: u32) -> !;
        }
        unsafe { ExitThread(status as u32) }
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn leave_program(context: usize, status: c_int) -> ! {
        unsafe { leave_main(context as *const usize, status) }
    }

    /// Call `f(argc, argv)` with the callee-saved registers on the stack and
    /// the stack pointer in `*saved`, from where `leave_main` returns from
    /// this call with a status in place of `f`'s value.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[unsafe(naked)]
    unsafe extern "C" fn enter_main(
        saved: *mut usize,
        f: usize,
        argc: c_int,
        argv: *const *const c_char,
        envp: *const *const c_char,
    ) -> c_int {
        core::arch::naked_asm!(
            "push rbp",
            "mov rbp, rsp",
            "push rbx",
            "push r12",
            "push r13",
            "push r14",
            "push r15",
            "sub rsp, 8",
            "mov [rdi], rsp",
            "mov rax, rsi",
            "mov edi, edx",
            "mov rsi, rcx",
            "mov rdx, r8",
            "call rax",
            "add rsp, 8",
            "pop r15",
            "pop r14",
            "pop r13",
            "pop r12",
            "pop rbx",
            "pop rbp",
            "ret",
        )
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[unsafe(naked)]
    unsafe extern "C" fn leave_main(saved: *const usize, status: c_int) -> ! {
        core::arch::naked_asm!(
            "mov rsp, [rdi]",
            "mov eax, esi",
            "add rsp, 8",
            "pop r15",
            "pop r14",
            "pop r13",
            "pop r12",
            "pop rbx",
            "pop rbp",
            "ret",
        )
    }

    #[cfg(all(any(target_os = "linux", target_os = "macos"), target_arch = "aarch64"))]
    #[unsafe(naked)]
    unsafe extern "C" fn enter_main(
        saved: *mut usize,
        f: usize,
        argc: c_int,
        argv: *const *const c_char,
        envp: *const *const c_char,
    ) -> c_int {
        core::arch::naked_asm!(
            "stp x29, x30, [sp, #-160]!",
            "mov x29, sp",
            "stp x19, x20, [sp, #16]",
            "stp x21, x22, [sp, #32]",
            "stp x23, x24, [sp, #48]",
            "stp x25, x26, [sp, #64]",
            "stp x27, x28, [sp, #80]",
            "stp d8, d9, [sp, #96]",
            "stp d10, d11, [sp, #112]",
            "stp d12, d13, [sp, #128]",
            "stp d14, d15, [sp, #144]",
            "mov x9, sp",
            "str x9, [x0]",
            "mov x9, x1",
            "mov w0, w2",
            "mov x1, x3",
            "mov x2, x4",
            "blr x9",
            "ldp d14, d15, [sp, #144]",
            "ldp d12, d13, [sp, #128]",
            "ldp d10, d11, [sp, #112]",
            "ldp d8, d9, [sp, #96]",
            "ldp x27, x28, [sp, #80]",
            "ldp x25, x26, [sp, #64]",
            "ldp x23, x24, [sp, #48]",
            "ldp x21, x22, [sp, #32]",
            "ldp x19, x20, [sp, #16]",
            "ldp x29, x30, [sp], #160",
            "ret",
        )
    }

    #[cfg(all(any(target_os = "linux", target_os = "macos"), target_arch = "aarch64"))]
    #[unsafe(naked)]
    unsafe extern "C" fn leave_main(saved: *const usize, status: c_int) -> ! {
        core::arch::naked_asm!(
            "ldr x9, [x0]",
            "mov sp, x9",
            "mov w0, w1",
            "ldp d14, d15, [sp, #144]",
            "ldp d12, d13, [sp, #128]",
            "ldp d10, d11, [sp, #112]",
            "ldp d8, d9, [sp, #96]",
            "ldp x27, x28, [sp, #80]",
            "ldp x25, x26, [sp, #64]",
            "ldp x23, x24, [sp, #48]",
            "ldp x21, x22, [sp, #32]",
            "ldp x19, x20, [sp, #16]",
            "ldp x29, x30, [sp], #160",
            "ret",
        )
    }

    /// A Linux host the JIT has no register-level return for: the guest's
    /// functions are called directly, and an exit call ends the process.
    #[cfg(all(
        target_os = "linux",
        not(any(target_arch = "x86_64", target_arch = "aarch64"))
    ))]
    unsafe extern "C" fn enter_main(
        _saved: *mut usize,
        f: usize,
        argc: c_int,
        argv: *const *const c_char,
        envp: *const *const c_char,
    ) -> c_int {
        let f: extern "C" fn(c_int, *const *const c_char, *const *const c_char) -> c_int =
            unsafe { core::mem::transmute(f as *const ()) };
        f(argc, argv, envp)
    }

    #[cfg(all(
        target_os = "linux",
        not(any(target_arch = "x86_64", target_arch = "aarch64"))
    ))]
    unsafe extern "C" fn leave_main(_saved: *const usize, status: c_int) -> ! {
        std::process::exit(status)
    }

    /// Return the JIT-side thunk address for a libc symbol whose
    /// host implementation must not be handed to JIT'd code,
    /// otherwise 0. The host's libc atexit registers handler PCs
    /// into the host's own `__cxa_finalize` list, but those PCs
    /// sit in the JIT mmap region that `JitRegion::drop` unmaps
    /// before the host process exits -- so handing the host's
    /// atexit address to JIT'd code yields a dangling pointer at
    /// process teardown, and the host's exit functions would end
    /// the host process. Intercepting the binding at JIT
    /// bind_imports time means every JIT'd `atexit` /
    /// `__cxa_atexit` / exit call lands on our thunks instead. A program
    /// that owns the process ([`JitProcess::exec`](super::JitProcess::exec))
    /// binds the C library's own, [`process_registration_addr`] for those
    /// it keeps in a static archive.
    fn atexit_thunk_addr(name: &str, owned: bool) -> u64 {
        // A bundled Windows header's `__c5_quick_exit` is the one served.
        let name = crate::c5::object::crt_defined::crt_function(name).unwrap_or(name);
        if owned {
            return process_registration_addr(name);
        }
        #[cfg(target_os = "windows")]
        if let Some(addr) = handlers::thunk(name) {
            return addr;
        }
        match name {
            "atexit" => jit_atexit_thunk as *const () as usize as u64,
            "__cxa_atexit" => jit_cxa_atexit_thunk as *const () as usize as u64,
            "exit" => jit_exit_thunk as *const () as usize as u64,
            // `ExitProcess` runs none of the program's atexit handlers.
            "_exit" | "_Exit" | "ExitProcess" => {
                jit_immediate_exit_thunk as *const () as usize as u64
            }
            "quick_exit" => jit_quick_exit_thunk as *const () as usize as u64,
            "at_quick_exit" | "__cxa_at_quick_exit" => {
                jit_at_quick_exit_thunk as *const () as usize as u64
            }
            _ => 0,
        }
    }

    /// glibc's libc_nonshared.a members `atexit` and `at_quick_exit`, which
    /// libc.so.6 does not export, over the functions it does, for a program
    /// that owns the process; 0 for another name or C library.
    fn process_registration_addr(name: &str) -> u64 {
        #[cfg(target_os = "linux")]
        {
            unsafe extern "C" {
                fn __cxa_atexit(
                    f: extern "C" fn(*mut c_void),
                    arg: *mut c_void,
                    dso: *mut c_void,
                ) -> c_int;
                fn __cxa_at_quick_exit(f: extern "C" fn(*mut c_void), dso: *mut c_void) -> c_int;
            }
            extern "C" fn atexit(f: extern "C" fn(*mut c_void)) -> c_int {
                unsafe { __cxa_atexit(f, core::ptr::null_mut(), core::ptr::null_mut()) }
            }
            extern "C" fn at_quick_exit(f: extern "C" fn(*mut c_void)) -> c_int {
                unsafe { __cxa_at_quick_exit(f, core::ptr::null_mut()) }
            }
            match name {
                "atexit" => return atexit as *const () as usize as u64,
                "at_quick_exit" => return at_quick_exit as *const () as usize as u64,
                _ => {}
            }
        }
        let _ = name;
        0
    }

    /// `__dso_handle`, the Itanium C++ ABI's handle of the image a unit runs
    /// in, which a Mach-O link defines as the image's header: the host
    /// executable's header, where the JIT's code runs. Elsewhere the
    /// runtime's object defines it, as in a native link. 0 for another name.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn image_handle_addr(name: &str) -> u64 {
        #[cfg(target_os = "macos")]
        if name == "__dso_handle" {
            unsafe extern "C" {
                fn _dyld_get_image_header(image_index: u32) -> *const c_void;
            }
            return unsafe { _dyld_get_image_header(0) } as u64;
        }
        let _ = name;
        0
    }

    /// Run every atexit handler registered during the current program,
    /// last registered first. A handler registered while the chain drains
    /// runs next (C11 7.22.4.4). No borrow is held across a handler call,
    /// which may itself end the program.
    fn drain_jit_atexit_chain() {
        while let Some((handler, arg)) = JIT_ATEXIT_CHAIN.with(|chain| chain.borrow_mut().pop()) {
            handler(arg as *mut c_void);
        }
    }

    type PriorExitChains = (
        Vec<(extern "C" fn(*mut c_void), usize)>,
        Vec<extern "C" fn()>,
    );

    /// Save the current thread's atexit chain (any entries left over
    /// from a nested `jit_run` invocation on the same thread) so the
    /// outer call's drain does not consume them. Restore by passing
    /// the returned Vec to [`restore_jit_atexit_chain`].
    fn take_prior_jit_atexit_chain() -> PriorExitChains {
        (
            JIT_ATEXIT_CHAIN.with(|chain| chain.borrow_mut().drain(..).collect()),
            JIT_QUICK_EXIT_CHAIN.with(|chain| chain.borrow_mut().drain(..).collect()),
        )
    }

    fn restore_jit_atexit_chain((atexit, quick): PriorExitChains) {
        JIT_ATEXIT_CHAIN.with(|chain| *chain.borrow_mut() = atexit);
        JIT_QUICK_EXIT_CHAIN.with(|chain| *chain.borrow_mut() = quick);
    }

    /// The on-demand sources a run may join; none without the linker.
    #[cfg(feature = "linker")]
    pub(super) type Sources<'a> = Option<&'a crate::c5::linker::OnDemandSources>;
    #[cfg(not(feature = "linker"))]
    pub(super) type Sources<'a> = Option<&'a core::convert::Infallible>;

    pub fn jit_run(
        program: &Program,
        args: &[String],
        options: NativeOptions,
        sources: Sources<'_>,
        report: &mut dyn FnMut(&Diagnostic),
    ) -> Result<i32, C5Error> {
        entry_takes_argv(program)?;
        // Reset the per-thread atexit chain so this invocation's
        // drain only processes its own entries. Any pre-existing
        // entries (from a nested `jit_run` further up the stack on
        // this thread) are saved here and restored after the drain.
        let prior_atexit = take_prior_jit_atexit_chain();
        let result = jit_run_inner(program, args, options, sources, report);
        restore_jit_atexit_chain(prior_atexit);
        result
    }

    /// The run calls its entry as `main(argc, argv)`; the Windows C
    /// runtime's other entries take other arguments.
    fn entry_takes_argv(program: &Program) -> Result<(), C5Error> {
        match (program.entry_name.as_deref())
            .filter(|n| matches!(*n, "wmain" | "WinMain" | "wWinMain"))
        {
            None => Ok(()),
            Some(name) => Err(C5Error::hard(
                crate::c5::diag::Code::UNSUPPORTED,
                alloc::format!(
                    "JIT: the run calls its entry as `main(argc, argv)`, and `{name}` takes \
                     other arguments; build an image to run it"
                ),
            )),
        }
    }

    /// Load `program` to run as the process's own ([`Process::exec`]).
    pub(super) fn load_process(
        program: &Program,
        options: NativeOptions,
        sources: Sources<'_>,
        report: &mut dyn FnMut(&Diagnostic),
    ) -> Result<Process, C5Error> {
        entry_takes_argv(program)?;
        let loaded = load(program, options, sources, report, true)?;
        let got = &loaded.bound[0].got;
        let on_exit = if cfg!(target_os = "linux") {
            "__cxa_atexit"
        } else {
            "atexit"
        };
        match (got.resolve_symbol("exit"), got.resolve_symbol(on_exit)) {
            (0, _) | (_, 0) => Err(C5Error::internal(format!(
                "JIT: the C library exports no `exit` or `{on_exit}`"
            ))),
            (exit, on_exit) => Ok(Process {
                loaded,
                exit,
                on_exit,
            }),
        }
    }

    /// A program loaded to own the process: its exit calls and handler
    /// registrations bind to the C library, whose `exit` and registration
    /// function these are.
    pub(super) struct Process {
        loaded: Loaded,
        exit: u64,
        on_exit: u64,
    }

    /// The destructors of the program that owns the process.
    static PROCESS_FINI: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();

    /// Run [`PROCESS_FINI`] in reverse of their `.init_array` layout, as the
    /// C library's `.fini_array` walk does. Registered as an `atexit` and a
    /// `__cxa_atexit` handler, which shapes are ABI-compatible.
    extern "C" fn run_process_fini(_: *mut c_void) {
        for &f in PROCESS_FINI.get().into_iter().flatten().rev() {
            let f: extern "C" fn() = unsafe { core::mem::transmute(f as *const ()) };
            f();
        }
    }

    impl Process {
        /// Run the program on this thread as an image's entry does: the
        /// destructors registered on the C library's exit chain ahead of
        /// any handler, the constructors, `main`, and `exit` with `main`'s
        /// value (C17 5.1.2.2.3), which runs no thread-exit processing.
        /// The mapping lives until the process ends.
        pub(super) fn exec(self, args: &[String]) -> ! {
            use std::io::Write;
            let _ = std::io::stdout().flush();
            let loaded = alloc::boxed::Box::leak(alloc::boxed::Box::new(self.loaded));
            if PROCESS_FINI.set(loaded.fini.clone()).is_ok() && !loaded.fini.is_empty() {
                let on_exit: extern "C" fn(extern "C" fn(*mut c_void), usize, usize) -> c_int =
                    unsafe { core::mem::transmute(self.on_exit as usize as *const ()) };
                on_exit(run_process_fini, 0, 0);
            }
            let argv: Vec<*const c_char> = (args.iter())
                .map(|a| CString::new(a.as_str()).unwrap_or_default().into_raw() as *const c_char)
                .chain(core::iter::once(core::ptr::null()))
                .collect();
            let argv = argv.leak().as_ptr();
            type Entry = extern "C" fn(c_int, *const *const c_char, *const *const c_char) -> c_int;
            let argc = args.len() as c_int;
            let envp = super::host_environment();
            for &ctor in &loaded.init {
                let ctor: Entry = unsafe { core::mem::transmute(ctor as *const ()) };
                ctor(argc, argv, envp);
            }
            let main: Entry = unsafe { core::mem::transmute(loaded.entry as *const ()) };
            let status = main(argc, argv, envp);
            let exit: extern "C" fn(c_int) -> ! =
                unsafe { core::mem::transmute(self.exit as usize as *const ()) };
            exit(status)
        }
    }

    /// A unit of the run, lowered and bound to its own definitions.
    struct JitUnit {
        program: Program,
        build: Build,
        defs: UnitDefs,
        weak: BTreeSet<String>,
        /// Whether the unit is the program's own, not a library member.
        is_user: bool,
    }

    /// A definition in one of the run's units.
    #[derive(Clone, Copy)]
    struct Remote {
        unit: usize,
        def: UnitDef,
    }

    /// Each external name's definition and whether it is weak.
    type LinkTable = BTreeMap<String, (Remote, bool)>;

    /// The C library's symbol for a name the program references and the
    /// library exports under another name.
    type Spellings = BTreeMap<String, String>;

    fn spelled<'a>(spellings: &'a Spellings, name: &'a str) -> &'a str {
        spellings.get(name).map_or(name, String::as_str)
    }

    /// The dllimport names the C library exports, which bind to it ahead of
    /// a definition in the run, as a PE link resolves `__imp_X`.
    type Supplied = BTreeSet<String>;

    /// The names a unit's dllimport declarations reference.
    fn dllimport_names(program: &Program) -> BTreeSet<&str> {
        (program.symbols.iter())
            .filter(|s| {
                s.dllimport
                    && !s.defined_here
                    && s.class != crate::c5::symbol::SymbolClass::Sys as i64
            })
            .map(|s| s.link_name())
            .collect()
    }

    fn prepare_unit(
        program: &Program,
        target: Target,
        options: &NativeOptions,
        report: &mut dyn FnMut(&Diagnostic),
    ) -> Result<JitUnit, C5Error> {
        use super::super::LowerMode;
        let options = NativeOptions {
            in_process: true,
            ..options.clone()
        };
        let mut program = program.clone();
        // The JIT fills each import's slot with the library's address, so
        // `&puts` and a data slot naming it take that slot's value, as in an
        // image whose loader binds the slots (C99 6.5.9p6).
        program.bind_trampoline_slots = true;
        // Lower the compacted image, as every other lowering consumer
        // does: the static DCE drops functions only a dead data object
        // reaches, so an uncompacted `.data` keeps relocations against
        // functions this build never emits. The data region is one flat
        // mapping with no zero-fill tail. The probe's bodies are the ones
        // lowered, moved to the packed layout.
        // The data is one flat mapping within the code's reach, zero-filled
        // storage included: past it there is nothing to lay out.
        let within_reach = |bytes: u64| match bytes >= CODE_REACH {
            false => Ok(()),
            true => Err(C5Error::hard(
                Code::LIMIT,
                format!(
                    "JIT: the program's {bytes} bytes of static storage are past the \
                     {CODE_REACH}-byte reach of the code that addresses them"
                ),
            )),
        };
        let whole = program.image_len() == 0 || shadow::data_dce_disabled();
        let (program, prebuilt, probed) = if whole {
            let image_len = program.image_len();
            within_reach(image_len as u64)?;
            reserve_image(&mut program.data, image_len)?;
            program.data.resize(image_len, 0);
            program.zero_fill_len = 0;
            (program, None, Vec::new())
        } else {
            let imports = ResolvedImports::resolve(&program)?;
            let mode = LowerMode::DataLivenessProbe;
            let probe = super::super::lower_arch(
                crate::c5::vm::run_ctfe_call,
                &program,
                target,
                options.clone(),
                &imports,
                None,
                mode,
            )?;
            let mut found = probe
                .data_liveness
                .expect("the liveness probe always reports");
            // An object runs to the next one's start.
            let (starts, end) = (&found.sets.starts, program.image_len() as i64);
            let ends = starts.iter().skip(1).chain(core::iter::once(&end));
            let live = (starts.iter().zip(ends).zip(&found.sets.data_live))
                .filter(|&(_, &live)| live)
                .map(|((start, end), _)| (end - start).max(0) as u64);
            within_reach(live.fold(0u64, u64::saturating_add))?;
            let identity = shadow::DataMap::identity(&program);
            let (packed, _, _) = shadow::apply_data_liveness(
                program,
                &found.sets,
                &found.sets.func_pcs,
                shadow::ZeroFill::Off,
                true,
                page_size() as i64,
                Some((&mut found.ssa.funcs, &identity)),
            );
            (packed, Some(found.ssa), probe.diagnostics)
        };
        let mut build = lower_for_jit(&program, target, options, prebuilt)?;
        for d in probed.iter().chain(&build.diagnostics) {
            report(d);
        }
        // TODO: register unwind data with the language handler for JIT code.
        if !build.seh_rows.is_empty() {
            return Err(C5Error::hard(
                crate::c5::diag::Code::UNSUPPORTED,
                "SEH under --jit not implemented yet",
            ));
        }
        // A thread-pointer-relative access has no block to reach here: the
        // executing thread's TLS belongs to the host runtime.
        if !build.elf_tpoff_fixups.is_empty()
            || !build.macho_tlv_fixups.is_empty()
            || !build.tls_index_fixups.is_empty()
        {
            return Err(unsupported_thread_local(&program));
        }
        // The asm the unit holds is placed with its code, and a name it
        // defines binds ahead of the unit's C definitions, as in an image.
        use super::super::asm_fold::{bind_label_calls, fold_asm_sections};
        let mut defs = super::super::unit_definitions(&program, &build);
        for (name, def) in super::super::section_bounds(&program, &build) {
            defs.entry(name).or_insert(def);
        }
        let labels = fold_asm_sections(&program, &mut build, target, &defs, "the JIT")?;
        bind_label_calls(&mut build, &labels, &defs, target.is_aarch64())?;
        defs.extend(labels.iter().map(|(name, at)| (name.clone(), at.as_def())));
        bind_jit_unit_refs(&defs, &dllimport_names(&program), &mut build);
        resolve_jit_asm_sym_targets(&defs, &mut build);
        let weak = (program.weak_link_names().into_iter())
            .map(String::from)
            .collect();
        Ok(JitUnit {
            program,
            build,
            defs,
            weak,
            is_user: true,
        })
    }

    /// Names no other unit's definition binds (C99 6.2.2p2).
    fn internal_names(program: &Program) -> BTreeSet<&str> {
        (program.symbols.iter())
            .filter(|s| s.linkage == crate::c5::symbol::Linkage::Internal)
            .map(|s| s.link_name())
            .collect()
    }

    impl JitUnit {
        #[cfg(feature = "linker")]
        fn data_bound(&self, name: &str) -> bool {
            (self.build.imports.data_bindings.iter()).any(|(local, ..)| local == name)
        }

        /// The strong external names referenced, neither defined nor bound.
        #[cfg(feature = "linker")]
        fn undefined(&self) -> BTreeSet<String> {
            use crate::c5::asm::AsmSectionTarget;
            let build = &self.build;
            let extern_fns: BTreeMap<u64, &str> = (self.program.extern_function_imports.iter())
                .map(|(pc, name)| (*pc as u64, name.as_str()))
                .collect();
            let names: BTreeSet<&str> = (build.user_extern_call_sites.iter())
                .map(|s| s.symbol_name.as_str())
                .chain(
                    build
                        .user_extern_data_refs
                        .iter()
                        .map(|r| r.symbol_name.as_str()),
                )
                .chain(
                    build
                        .extern_data_relocs
                        .iter()
                        .map(|r| r.symbol_name.as_str()),
                )
                .chain(
                    (build.code_relocs.iter())
                        .filter_map(|r| extern_fns.get(&r.target_ent_pc).copied()),
                )
                .chain(build.asm_sym_fixups.iter().filter_map(|f| match &f.target {
                    AsmSectionTarget::Symbol(n) => Some(n.as_str()),
                    _ => None,
                }))
                .collect();
            let internal = internal_names(&self.program);
            (names.into_iter())
                .filter(|n| {
                    !self.defs.contains_key(*n)
                        && !self.weak.contains(*n)
                        && !self.data_bound(n)
                        && !internal.contains(n)
                })
                .map(String::from)
                .collect()
        }
    }

    /// The program's units, then the members a native link would pull for them:
    /// the pool is offered once a name stays undefined that the C library lacks
    /// and the JIT does not serve ([`atexit_thunk_addr`]). With them, the C
    /// library's symbol for each name it exports as another.
    #[cfg(feature = "linker")]
    fn join_on_demand(
        mut units: Vec<JitUnit>,
        sources: Sources<'_>,
        target: Target,
        options: &NativeOptions,
        owned: bool,
    ) -> Result<(Vec<JitUnit>, Spellings, Supplied), C5Error> {
        let mut undefined: BTreeSet<String> = units.iter().flat_map(JitUnit::undefined).collect();
        undefined.retain(|n| atexit_thunk_addr(n, owned) == 0);
        let mut defined: BTreeSet<String> = BTreeSet::new();
        for unit in &units {
            let (strong, weak) = unit.program.link_definitions();
            defined.extend(strong.into_iter().chain(weak));
        }
        undefined.retain(|n| !defined.contains(n));
        // A name `-u` lists is one the run references; only a member can
        // define it.
        let mut stalled = false;
        for n in sources.map_or(&[][..], |s| s.required()) {
            if !defined.contains(n) {
                stalled |= undefined.insert(n.clone());
            }
        }
        let mut libc = crate::c5::linker::TargetCLibrary::new(target);
        for n in &undefined {
            stalled |= !(n.starts_with("__imp_")
                || crate::c5::linker::link_resolves_symbol(n)
                || libc.admit(n));
        }
        let mut spellings: Spellings = (undefined.iter())
            .filter_map(|n| Some((n.clone(), String::from(libc.export_symbol(n)?))))
            .collect();
        if let Some(sources) = sources.filter(|_| stalled) {
            let members = sources.members()?;
            let mut embedded_opts = options.clone().for_embedded_sources();
            embedded_opts.dump_ssa = false;
            crate::c5::linker::on_demand::select(members, &mut defined, &mut undefined, |m| {
                let mut unit = prepare_unit(&m.program, target, &embedded_opts, &mut |_| {})?;
                unit.is_user = false;
                let refs = (unit.undefined().into_iter())
                    .filter(|n| atexit_thunk_addr(n, owned) == 0)
                    .collect();
                units.push(unit);
                Ok(refs)
            })?;
        }
        for n in &undefined {
            libc.admit_system(n);
            if let Some(sym) = libc.export_symbol(n) {
                spellings.insert(n.clone(), String::from(sym));
            }
        }
        let supplied = supplied_imports(&mut libc, &units, &mut spellings);
        open_c_library_parts(&libc, &mut units);
        Ok((units, spellings, supplied))
    }

    /// The units' dllimport names the C library admits, with their spellings.
    #[cfg(feature = "linker")]
    fn supplied_imports(
        libc: &mut crate::c5::linker::TargetCLibrary,
        units: &[JitUnit],
        spellings: &mut Spellings,
    ) -> Supplied {
        let names = units.iter().flat_map(|u| dllimport_names(&u.program));
        let supplied: Supplied = names.filter(|n| libc.admit(n)).map(String::from).collect();
        for n in &supplied {
            if let Some(sym) = libc.export_symbol(n) {
                spellings.insert(n.clone(), String::from(sym));
            }
        }
        supplied
    }

    /// Open the libraries of the C library that admitted a name beside each
    /// unit's own: a function a program declares itself (C99 7.1.4p2) names
    /// no library, and glibc's libm and the rest are not all loaded in the
    /// host process, as a native link records each in DT_NEEDED.
    #[cfg(feature = "linker")]
    fn open_c_library_parts(libc: &crate::c5::linker::TargetCLibrary, units: &mut [JitUnit]) {
        let admitted = (libc.libraries()).filter(|l| !l.soname.is_empty() && !l.exports.is_empty());
        let paths: Vec<&str> = admitted.map(|l| l.soname.as_str()).collect();
        for unit in units {
            let dylibs = &mut unit.build.imports.dylibs;
            for &path in &paths {
                if !dylibs.iter().any(|d| d.path == path) {
                    dylibs.push(super::super::ResolvedDylib {
                        name: String::from(path),
                        path: String::from(path),
                        main_executable: false,
                    });
                }
            }
        }
    }

    fn link_table(units: &[JitUnit]) -> LinkTable {
        let mut table = LinkTable::new();
        for (unit, u) in units.iter().enumerate() {
            let (strong, weak) = u.program.link_definitions();
            let named = (strong.iter().map(|n| (n, false))).chain(weak.iter().map(|n| (n, true)));
            for (name, is_weak) in named {
                // A table function's other name is its definition's.
                let other = || crate::c5::object::crt_defined::program_alias(name, |_| false);
                let other = || u.defs.get(other()?.as_str());
                let Some(&def) = u.defs.get(name.as_str()).or_else(other) else {
                    continue;
                };
                let replace = match table.get(name) {
                    None => true,
                    Some(&(held, held_weak)) => {
                        crate::c5::joined::replaces(units[held.unit].is_user, held_weak, is_weak)
                    }
                };
                if replace {
                    table.insert(name.clone(), (Remote { unit, def }, is_weak));
                }
            }
        }
        table
    }

    /// A unit bound to the others, whose addresses are patched in once placed.
    struct BoundUnit {
        program: Program,
        build: Build,
        got: Got,
        /// GOT slots past the imports, veneer address fields, data slots.
        remote_slots: Vec<(usize, Remote)>,
        remote_veneers: Vec<(usize, Remote)>,
        remote_data: Vec<(usize, Remote, i64)>,
    }

    /// Bind unit `index` to the others' definitions (C99 6.9p5), else the host's.
    fn bind_unit(
        index: usize,
        unit: JitUnit,
        table: &LinkTable,
        (spellings, supplied): (&Spellings, &Supplied),
        machine: crate::c5::target::Machine,
        owned: bool,
    ) -> Result<BoundUnit, C5Error> {
        let JitUnit {
            program,
            mut build,
            defs,
            weak,
            is_user: _,
        } = unit;
        let internal = internal_names(&program);
        let notes = program.undefined_notes();
        let remote = |name: &str| {
            let &(r, _) = table.get(name)?;
            (r.unit != index && !internal.contains(name)).then_some(r)
        };
        // A dllimport name the C library lacks takes the definition in the run.
        let imported: BTreeSet<&str> = (dllimport_names(&program).into_iter())
            .filter(|n| supplied.contains(*n))
            .collect();
        bind_jit_unit_refs(&defs, &imported, &mut build);
        // Another unit's definition outranks a header's binding of a function,
        // as in an image, where the binding references the export's name.
        let defined_imports: Vec<(usize, Remote)> = (build.imports.imports.iter().enumerate())
            .filter_map(|(i, imp)| {
                let mach_o = imp
                    .real_symbol
                    .strip_prefix('_')
                    .filter(|_| cfg!(target_os = "macos"));
                Some((i, remote(mach_o.unwrap_or(&imp.real_symbol))?))
            })
            .collect();
        let mut remote_refs = Vec::new();
        route_jit_data_imports(&mut build, (&weak, &notes), machine, spellings, &mut |r| {
            let to = (remote(&r.symbol_name))
                .filter(|_| r.direct_pcrel.is_none() && !imported.contains(r.symbol_name.as_str()));
            if let Some(to) = to {
                remote_refs.push((r.instr_offset, to));
            }
            to.is_some()
        })?;

        // One slot per import, then one per data reference to another unit.
        let n_imports = build.imports.imports.len();
        let mut got = Got::new(n_imports + remote_refs.len());
        got.bind_imports(&build.imports, owned)?;
        // A call to a function the unit declares and neither defines nor
        // binds takes another unit's definition, else the loaded C library's
        // export of that name, as a dynamic linker's lookup would. A weak
        // name nothing exports is the null address; any other is refused.
        let mut remote_veneers = Vec::new();
        for site in core::mem::take(&mut build.user_extern_call_sites) {
            let name = site.symbol_name.as_str();
            let to = remote(name);
            let addr = match (to, atexit_thunk_addr(name, owned)) {
                (Some(_), _) => 0,
                (None, 0) => got.resolve_symbol(spelled(spellings, name)),
                (None, a) => a,
            };
            let bound = if to.is_some() || addr != 0 {
                let field = branch_to_veneer(machine, &mut build.text, site.instr_offset, addr);
                if let (Some(field), Some(to)) = (field, to) {
                    remote_veneers.push((field, to));
                }
                field.is_some()
            } else if weak.contains(name) {
                weak_undef::branch_to_nop(machine, &mut build.text, site.instr_offset)
            } else {
                return Err(undefined_reference(name, &notes));
            };
            if !bound {
                return Err(C5Error::internal(format!(
                    "JIT: the call to `{name}` is not a branch"
                )));
            }
        }
        // A data import's slot must resolve, as the code dereferences it.
        for fx in &build.got_fixups {
            if fx.is_data_load && got.slot_value(fx.import_index) == 0 {
                let name = &build.imports.imports[fx.import_index].real_symbol;
                return Err(undefined_reference(name, &notes));
            }
        }
        for (k, &(instr_offset, _)) in remote_refs.iter().enumerate() {
            build.got_fixups.push(super::super::GotFixup {
                instr_offset,
                part: AddrPart::Whole,
                import_index: n_imports + k,
                is_data_load: true,
            });
        }
        // The named slots bind as in an image.
        let mut remote_data = Vec::new();
        super::super::bind_named_slots(&program, &mut build, &defs, true, &mut |build, r| {
            let bound =
                (build.imports.data_bindings.iter()).find(|(local, ..)| *local == r.symbol_name);
            let to = remote(&r.symbol_name).filter(|_| bound.is_none());
            if let Some(to) = to {
                remote_data.push((r.data_offset as usize, to, r.addend));
                return Ok(true);
            }
            let host = bound.map_or(spelled(spellings, &r.symbol_name), |(_, h, _)| h);
            let c_name = if cfg!(target_os = "macos") {
                host.strip_prefix('_').unwrap_or(host)
            } else {
                host
            };
            // A slot naming a function the JIT serves holds it, as a call binds it.
            let addr = match atexit_thunk_addr(c_name, owned) {
                0 => got.resolve_symbol(host),
                served => served,
            };
            let at = r.data_offset as usize;
            match build.data.get_mut(at..at + 8) {
                _ if addr == 0 => Ok(false),
                Some(slot) => {
                    slot.copy_from_slice(&addr.wrapping_add_signed(r.addend).to_le_bytes());
                    Ok(true)
                }
                None => Err(C5Error::internal(format!(
                    "JIT: extern data slot {at:#x} past the data image"
                ))),
            }
        })?;
        got.append_to(&mut build.data);
        Ok(BoundUnit {
            program,
            build,
            got,
            remote_slots: (remote_refs.into_iter().enumerate())
                .map(|(k, (_, to))| (n_imports + k, to))
                .chain(defined_imports)
                .collect(),
            remote_veneers,
            remote_data,
        })
    }

    struct PlacedUnit {
        data: Option<DataRegion>,
        data_vmaddr: u64,
        code: JitRegion,
        code_vmaddr: u64,
    }

    /// Room in `data` for an image of `len` bytes, or the limit: a failed
    /// `resize` ends the process.
    fn reserve_image(data: &mut Vec<u8>, len: usize) -> Result<(), C5Error> {
        data.try_reserve_exact(len.saturating_sub(data.len()))
            .map_err(|_| {
                C5Error::hard(
                    Code::LIMIT,
                    format!(
                        "the program's static storage is {len} bytes, more than this run can hold"
                    ),
                )
            })
    }

    /// How far apart `build`'s code and data may lie: the code addresses the
    /// data pc-relatively -- a signed 32-bit displacement on x86-64, `adrp`'s
    /// 4 GiB on AArch64 -- and a pc-relative word of the data image into the
    /// code bounds the distance further.
    fn code_data_reach(build: &Build) -> u64 {
        (build.data_pcrel_relocs.iter())
            .filter(|r| !r.target_in_data)
            .map(|r| match (r.branch26, r.width) {
                (true, _) => 1u64 << 27,
                (false, 4) => 1 << 31,
                _ => u64::MAX,
            })
            .fold(CODE_REACH, u64::min)
    }

    /// How far code addresses data pc-relatively: a signed 32-bit
    /// displacement on x86-64, `adrp`'s 4 GiB on AArch64.
    const CODE_REACH: u64 = if cfg!(target_arch = "x86_64") {
        1 << 31
    } else {
        1 << 32
    };

    /// Map `unit`'s data, and its code with the read-only blob at its tail.
    fn place_unit(unit: &BoundUnit) -> Result<PlacedUnit, C5Error> {
        let build = &unit.build;
        // The data page is RW (no exec permission); an attempt to execute
        // through it faults with the expected SIGSEGV / EXCEPTION.
        let data = if !build.data.is_empty() {
            #[cfg(test)]
            let hint = super::DATA_AT.with(|a| a.get());
            #[cfg(not(test))]
            let hint = 0;
            Some(DataRegion::new(&build.data, build.data_align, hint)?)
        } else {
            None
        };
        let data_vmaddr = data.as_ref().map(|r| r.as_ptr() as u64).unwrap_or(0);
        let reach = code_data_reach(build);
        if build.data.len() as u64 >= reach {
            return Err(C5Error::hard(
                Code::LIMIT,
                format!(
                    "JIT: the program's {} bytes of data are past the {reach}-byte reach of \
                     the code that addresses them",
                    build.data.len()
                ),
            ));
        }
        let near = data.is_some().then_some(reach).map(|reach| Near {
            data: data_vmaddr,
            span: build.data.len() as u64,
            reach,
        });
        let code = JitRegion::new(&build.text, &build.rodata.bytes, near)?;
        let code_vmaddr = code.as_ptr() as u64;
        Ok(PlacedUnit {
            data,
            data_vmaddr,
            code,
            code_vmaddr,
        })
    }

    /// Where the read-only blob starts in a unit's code region: the page
    /// after the code, so it takes a protection of its own.
    fn rodata_offset(build: &Build) -> usize {
        round_up_to_page(build.text.len().max(1))
    }

    /// A program mapped into this process: its units' code and data, the
    /// address of each external definition, its constructors and
    /// destructors in run order, and its entry.
    pub(super) struct Loaded {
        bound: Vec<BoundUnit>,
        placed: Vec<PlacedUnit>,
        pub(super) symbols: BTreeMap<String, usize>,
        pub(super) init: Vec<usize>,
        pub(super) fini: Vec<usize>,
        entry: usize,
    }

    impl Loaded {
        /// The machine code of the program's own unit, as mapped.
        pub(super) fn code(&self) -> &[u8] {
            let len = self.bound[0].build.text.len();
            unsafe { core::slice::from_raw_parts(self.placed[0].code.as_ptr(), len) }
        }

        /// Register the destructors and run the constructors on this
        /// thread, as a loader does for a shared object it maps.
        pub(super) fn start(&self) {
            register_dtors(&self.fini);
            for &ctor in &self.init {
                let ctor: extern "C" fn() = unsafe { core::mem::transmute(ctor as *const ()) };
                ctor();
            }
        }

        /// Run the `atexit` handlers registered on this thread and the
        /// destructors, last registered first.
        pub(super) fn stop(&self) {
            drain_jit_atexit_chain();
        }
    }

    fn jit_run_inner(
        program: &Program,
        args: &[String],
        options: NativeOptions,
        sources: Sources<'_>,
        report: &mut dyn FnMut(&Diagnostic),
    ) -> Result<i32, C5Error> {
        let loaded = load(program, options, sources, report, false)?;
        // Build a System V argv: a NULL-terminated array of `char *`
        // pointers. The CStrings live for the duration of the call;
        // the function pointer table only needs to outlive the
        // single `main_fn(...)` invocation.
        let argv_cstrings: Vec<CString> = args
            .iter()
            .map(|s| CString::new(s.as_str()).unwrap_or_default())
            .collect();
        let mut argv_ptrs: Vec<*const c_char> =
            argv_cstrings.iter().map(|cs| cs.as_ptr()).collect();
        argv_ptrs.push(std::ptr::null());
        // SAFETY: the JIT'd main was lowered with extern "C" / System V
        // ABI conventions and reachable via a normal `call`-equivalent
        // (transmuting + invoking is the same as the call instruction
        // a parent function would make). main reads argc/argv from
        // the System V argument registers and returns its exit code
        // in rax / x0.
        //
        // Dispatch through a fresh `pthread_create` worker on POSIX
        // hosts. The cargo test harness's parallel scheduler runs
        // each lib test on a thread it owns; calling the JIT'd code
        // directly on that thread exposes it to whatever signal mask,
        // stack guard size, alternate-stack setup, and TLS the
        // harness has installed for itself. A pthread worker has the
        // kernel-defaulted register state, signal mask, and TLS, so
        // the JIT'd code observes the environment a freshly-launched
        // native binary would. Windows keeps the in-thread call: it
        // has no concurrent native-fixture parity harness pressuring
        // the same thread.
        run_main_threaded(
            loaded.entry as *const u8,
            args.len() as c_int,
            argv_ptrs.as_ptr(),
            argv_cstrings,
            loaded.init.clone(),
            loaded.fini.clone(),
        )
    }

    /// Lower `program` for the host, join the units it needs, and map and
    /// bind them.
    pub(super) fn load(
        program: &Program,
        options: NativeOptions,
        sources: Sources<'_>,
        report: &mut dyn FnMut(&Diagnostic),
        owned: bool,
    ) -> Result<Loaded, C5Error> {
        let target = host_target()?;
        let machine = if target.is_aarch64() {
            crate::c5::target::Machine::Aarch64
        } else {
            crate::c5::target::Machine::X86_64
        };
        #[cfg(feature = "linker")]
        let (units, spellings, supplied) = {
            let joined = match sources {
                Some(sources) => sources.joined_units(program)?,
                None => None,
            };
            let units = (joined
                .as_deref()
                .unwrap_or(core::slice::from_ref(program))
                .iter())
            .map(|p| prepare_unit(p, target, &options, report))
            .collect::<Result<_, _>>()?;
            join_on_demand(units, sources, target, &options, owned)?
        };
        #[cfg(not(feature = "linker"))]
        let (units, spellings, supplied) = {
            let _ = sources;
            let user = prepare_unit(program, target, &options, report)?;
            (alloc::vec![user], Spellings::new(), Supplied::new())
        };
        let links = link_table(&units);
        let bound = (units.into_iter().enumerate())
            .map(|(i, u)| bind_unit(i, u, &links, (&spellings, &supplied), machine, owned))
            .collect::<Result<Vec<_>, _>>()?;
        let mut placed = bound
            .iter()
            .map(place_unit)
            .collect::<Result<Vec<_>, _>>()?;
        let bases: Vec<(u64, u64)> = (placed.iter())
            .map(|p| (p.code_vmaddr, p.data_vmaddr))
            .collect();
        let address = |r: Remote| match r.def {
            UnitDef::Text(off) => bases[r.unit].0 + off as u64,
            UnitDef::Data(off) => bases[r.unit].1 + off,
        };
        #[cfg(test)]
        if super::FAIL_ONCE_PLACED.with(|f| f.take()) {
            return Err(C5Error::internal(String::from(
                "a load made to fail once placed",
            )));
        }
        for (unit, at) in bound.iter().zip(&mut placed) {
            patch_unit(target, unit, at)?;
            let code =
                unsafe { core::slice::from_raw_parts_mut(at.code.as_mut_ptr(), at.code.len()) };
            for &(field, to) in &unit.remote_veneers {
                code[field..field + 8].copy_from_slice(&address(to).to_le_bytes());
            }
            if let Some(region) = &mut at.data {
                let bytes = region.as_mut_slice(unit.build.data.len());
                for &(slot, to) in &unit.remote_slots {
                    let at = unit.got.offset + slot * 8;
                    bytes[at..at + 8].copy_from_slice(&address(to).to_le_bytes());
                }
                for &(slot, to, addend) in &unit.remote_data {
                    let value = address(to).wrapping_add_signed(addend);
                    bytes[slot..slot + 8].copy_from_slice(&value.to_le_bytes());
                }
            }
        }
        for (unit, at) in bound.iter().zip(&placed) {
            at.code.make_executable()?;
            flush_icache(at.code.as_ptr(), at.code.len());
            if let Some(region) = &at.data {
                region.protect_prefix(unit.build.data_relro_len)?;
            }
        }

        #[cfg(feature = "linker")]
        let ahead = sources.map_or(0, |s| s.ahead());
        #[cfg(not(feature = "linker"))]
        let ahead = 0;
        let place = |i: usize| crate::c5::joined::link_position(i, ahead);
        // Constructor / destructor addresses in `.init_array` layout
        // order (prioritized ascending, then unprioritized, by link order
        // within a priority). Resolved
        // through `pc_to_native`; DCE keeps these functions (they are
        // roots), so a present entry is expected.
        let ordered_addrs = |dtor: bool| -> Vec<usize> {
            let mut v: Vec<(Option<u32>, usize, usize)> = Vec::new();
            for (i, (unit, at)) in bound.iter().zip(&placed).enumerate() {
                let funcs = unit
                    .program
                    .init_funcs
                    .iter()
                    .filter(|f| f.is_destructor == dtor);
                for f in funcs {
                    if let Some(&off) = unit.build.pc_to_native.get(f.ent_pc)
                        && off != usize::MAX
                    {
                        v.push((f.priority, place(i), at.code.as_ptr() as usize + off));
                    }
                }
            }
            v.sort_by_key(|&(p, place, _)| (p.is_none(), p.unwrap_or(0), place));
            v.into_iter().map(|(.., addr)| addr).collect()
        };
        // The C runtime's `.CRT$X*` tables, ordered as link.exe orders a
        // grouped section: by section name, then unit and slot. The
        // initializers and constructors run ahead of the constructors above,
        // the pre-terminators and terminators after the destructors, each
        // table forward as the MSVC runtime calls it.
        let mut crt: Vec<(&str, usize, usize)> = Vec::new();
        for (i, (unit, at)) in bound.iter().zip(&placed).enumerate() {
            let mut tables: Vec<_> = (unit.program.symbols.iter())
                .filter(|s| s.class == crate::c5::symbol::SymbolClass::Glo as i64 && s.defined_here)
                .filter_map(|s| Some((s.section_name.as_deref()?.strip_prefix(".CRT$X")?, s)))
                .collect();
            if let Some((t, _)) = tables.iter().find(|(t, _)| t.starts_with('L')) {
                return Err(C5Error::hard(
                    crate::c5::diag::Code::UNSUPPORTED,
                    format!(
                        "JIT: `.CRT$X{t}` holds TLS callbacks, which need an image's TLS directory"
                    ),
                ));
            }
            tables.retain(|(t, _)| matches!(t.as_bytes().first(), Some(b'I' | b'C' | b'P' | b'T')));
            tables.sort_by_key(|(_, s)| s.val);
            for (t, s) in tables {
                for k in 0..s.data_byte_size.max(0) as usize / 8 {
                    let slot = (at.data_vmaddr as usize + s.val as usize + k * 8) as *const usize;
                    // SAFETY: the slot lies in the unit's mapped, patched data.
                    let f = unsafe { slot.read_unaligned() };
                    if f != 0 {
                        crt.push((t, place(i), f));
                    }
                }
            }
        }
        crt.sort_by_key(|&(t, place, _)| (t, place));
        let table = |t: u8| {
            (crt.iter())
                .filter(move |e| e.0.as_bytes()[0] == t)
                .map(|e| e.2)
        };
        let init_addrs: Vec<usize> = (table(b'I').chain(table(b'C')))
            .chain(ordered_addrs(false))
            .collect();
        let crt_exit: Vec<usize> = table(b'P').chain(table(b'T')).collect();
        let fini_addrs: Vec<usize> = (crt_exit.into_iter().rev())
            .chain(ordered_addrs(true))
            .collect();

        let symbols = (links.iter())
            .map(|(name, &(r, _))| (name.clone(), address(r) as usize))
            .collect();
        let entry = placed[0].code.as_ptr() as usize + bound[0].build.entry_offset;
        Ok(Loaded {
            bound,
            placed,
            symbols,
            init: init_addrs,
            fini: fini_addrs,
            entry,
        })
    }

    /// Patch `unit`'s own fixups against its mapped addresses.
    fn patch_unit(target: Target, unit: &BoundUnit, at: &mut PlacedUnit) -> Result<(), C5Error> {
        let build = &unit.build;
        let (code_vmaddr, data_vmaddr) = (at.code_vmaddr, at.data_vmaddr);
        let got_vmaddr = data_vmaddr + unit.got.offset as u64;
        // Apply pointer-to-global initializers (`int *p = &x;`)
        // against the runtime data_vmaddr. The Build's
        // `data_relocs` lists each 8-byte slot whose contents
        // should be the runtime address of another data-segment
        // global. The lowering wrote `target_offset` (or the
        // preferred VA) into those slots; the JIT resolves
        // them in place against the mmap'd page's address.
        if let Some(region) = &mut at.data {
            let bytes = region.as_mut_slice(build.data.len());
            // An address constant below its object (`buf - 1`) carries a
            // target the offset wraps to, as the image writers apply it.
            for r in &build.data_relocs {
                let absolute = data_vmaddr.wrapping_add(r.target_offset);
                let off = r.data_offset as usize;
                if off + 8 > bytes.len() {
                    return Err(C5Error::internal(format!(
                        "JIT: data reloc offset {off:#x} past end of data region ({})",
                        bytes.len()
                    )));
                }
                bytes[off..off + 8].copy_from_slice(&absolute.to_le_bytes());
            }
        }
        // Resolve the blob's address fixups and entry slots against
        // the mapped base: each table entry holds `target -
        // table_base`, both inside this mapping.
        if !build.abs_addr_refs.is_empty() {
            return Err(C5Error::internal(
                "JIT: absolute address fields reached an in-memory build",
            ));
        }
        let rodata_blob_off = rodata_offset(build);
        if !build.rodata.bytes.is_empty() {
            // The absolute-slot form is relocatable-only.
            if !build.rodata.abs64.is_empty() {
                return Err(C5Error::internal(
                    "JIT: absolute table slots reached an in-memory build",
                ));
            }
            let full_len = rodata_blob_off + build.rodata.bytes.len();
            let bytes = unsafe { core::slice::from_raw_parts_mut(at.code.as_mut_ptr(), full_len) };
            for fx in &build.rodata.addr_fixups {
                patch_addr_load(
                    target,
                    bytes,
                    code_vmaddr,
                    fx.code_offset as u64,
                    code_vmaddr + rodata_blob_off as u64 + fx.rodata_offset,
                    fx.part,
                    "rodata fixup",
                )?;
            }
            for r in &build.rodata.rel32 {
                let value = r.text_offset as i64 - (rodata_blob_off as u64 + r.base_offset) as i64;
                let Ok(v) = i32::try_from(value) else {
                    return Err(C5Error::internal(format!(
                        "JIT: rodata rel32 slot {:#x}: displacement {value:#x} exceeds 32 bits",
                        r.slot_offset,
                    )));
                };
                let off = rodata_blob_off + r.slot_offset as usize;
                bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        // A slot naming a C-library function holds the import's own
        // address, which its GOT slot carries, as `&f` in code takes it.
        if !build.data_import_binds.is_empty()
            && let Some(region) = &mut at.data
        {
            let bytes = region.as_mut_slice(build.data.len());
            for b in &build.data_import_binds {
                let value = unit.got.slot_value(b.import).wrapping_add_signed(b.addend);
                let off = b.data_offset as usize;
                let Some(slot) = bytes.get_mut(off..off + 8) else {
                    return Err(C5Error::internal(format!(
                        "JIT: import slot {off:#x} past end of data region ({})",
                        bytes.len()
                    )));
                };
                slot.copy_from_slice(&value.to_le_bytes());
            }
        }
        // Now that the code region's runtime address is known,
        // patch every CodeReloc slot in the data region to point
        // at the function's actual code byte offset. Mirrors the
        // per-format writers' code-reloc handling but uses the
        // mmap'd region pointer directly.
        if !build.code_relocs.is_empty()
            && let Some(region) = &mut at.data
        {
            let bytes = region.as_mut_slice(build.data.len());
            for r in &build.code_relocs {
                let ent_pc = r.target_ent_pc as usize;
                let Some(native_off) = build.native_entry(ent_pc) else {
                    return Err(C5Error::internal(format!(
                        "JIT: code reloc references missing ent_pc {ent_pc}"
                    )));
                };
                let absolute = (code_vmaddr + native_off as u64).wrapping_add_signed(r.addend);
                let off = r.data_offset as usize;
                if off + 8 > bytes.len() {
                    return Err(C5Error::internal(format!(
                        "JIT: code reloc offset {off:#x} past end of data region ({})",
                        bytes.len()
                    )));
                }
                bytes[off..off + 8].copy_from_slice(&absolute.to_le_bytes());
            }
        }
        // A pc-relative word of the data image holds the distance to its
        // target, in the data image or the code.
        if !build.data_pcrel_relocs.is_empty()
            && let Some(region) = &mut at.data
        {
            let bytes = region.as_mut_slice(build.data.len());
            for r in &build.data_pcrel_relocs {
                if r.image_relative {
                    return Err(C5Error::internal(
                        "JIT: an image-relative data slot has no image base",
                    ));
                }
                let base = if r.target_in_data {
                    data_vmaddr
                } else {
                    code_vmaddr
                };
                let at = r.slot_data_offset as usize;
                let value =
                    base.wrapping_add(r.target_offset) as i64 - (data_vmaddr + at as u64) as i64;
                if r.branch26 {
                    let word = bytes
                        .get(at..at + 4)
                        .map(|w| u32::from_le_bytes(w.try_into().unwrap()));
                    let Some(word) = word
                        .and_then(|w| crate::c5::codegen::aarch64::patch::branch26_word(w, value))
                    else {
                        return Err(C5Error::hard(
                            Code::RELOCATION,
                            format!("JIT: the branch at data slot {at:#x} cannot reach {value:#x}"),
                        ));
                    };
                    bytes[at..at + 4].copy_from_slice(&word.to_le_bytes());
                    continue;
                }
                let width = r.width as usize;
                let fits = width == 8 || i32::try_from(value).is_ok();
                let Some(slot) = bytes.get_mut(at..at + width).filter(|_| fits) else {
                    return Err(C5Error::internal(format!(
                        "JIT: data pcrel slot {at:#x} cannot take {value:#x}"
                    )));
                };
                slot.copy_from_slice(&value.to_le_bytes()[..width]);
            }
        }
        // `&&label` initializer slots: the emit already resolved each
        // label to a text offset, so only the code region's runtime
        // address has to be added.
        if !build.label_relocs.is_empty()
            && let Some(region) = &mut at.data
        {
            let bytes = region.as_mut_slice(build.data.len());
            for r in &build.label_relocs {
                let absolute = code_vmaddr + r.text_offset;
                let off = r.data_offset as usize;
                if off + 8 > bytes.len() {
                    return Err(C5Error::internal(format!(
                        "JIT: label reloc offset {off:#x} past end of data region ({})",
                        bytes.len()
                    )));
                }
                bytes[off..off + 8].copy_from_slice(&absolute.to_le_bytes());
            }
        }
        apply_jit_fixups(
            target,
            unsafe { core::slice::from_raw_parts_mut(at.code.as_mut_ptr(), build.text.len()) },
            code_vmaddr,
            data_vmaddr,
            got_vmaddr,
            build,
        )
    }

    /// Stack bytes for the worker thread running the guest's `main`,
    /// matching the 8 MiB a process main thread receives on the
    /// supported hosts.
    const JIT_MAIN_STACK_BYTES: usize = 8 * 1024 * 1024;

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn run_main_threaded(
        entry_ptr: *const u8,
        argc: c_int,
        argv: *const *const c_char,
        _argv_owned: Vec<CString>,
        init_addrs: Vec<usize>,
        fini_addrs: Vec<usize>,
    ) -> Result<i32, C5Error> {
        // pthread_t is an opaque pointer on Linux and macOS (8 bytes
        // on every supported host arch). pthread_attr_t is 64 bytes
        // (Linux glibc x86_64/aarch64: 56; macOS: 64); an
        // over-aligned 64-byte buffer covers both.
        type PthreadT = usize;
        #[repr(C, align(16))]
        struct PthreadAttrT([u8; 64]);
        unsafe extern "C" {
            fn pthread_create(
                tid: *mut PthreadT,
                attr: *const c_void,
                start: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
                arg: *mut c_void,
            ) -> c_int;
            fn pthread_join(tid: PthreadT, retval: *mut *mut c_void) -> c_int;
            fn pthread_attr_init(attr: *mut PthreadAttrT) -> c_int;
            fn pthread_attr_setstacksize(attr: *mut PthreadAttrT, stack_size: usize) -> c_int;
            fn pthread_attr_destroy(attr: *mut PthreadAttrT) -> c_int;
        }

        // The spawning thread owns the payload until the worker has
        // joined; the worker reads it and leaves the status in it.
        struct Payload {
            entry_addr: usize,
            argc: c_int,
            argv: *const *const c_char,
            init_addrs: Vec<usize>,
            fini_addrs: Vec<usize>,
            status: c_int,
        }
        let mut payload = Payload {
            entry_addr: entry_ptr as usize,
            argc,
            argv,
            init_addrs,
            fini_addrs,
            status: 0,
        };

        unsafe extern "C" fn worker(arg: *mut c_void) -> *mut c_void {
            // SAFETY: arg points at the spawning thread's payload, which
            // that thread keeps alive and untouched until the join.
            let payload = unsafe { &mut *(arg as *mut Payload) };
            payload.status = run_program(
                &payload.init_addrs,
                &payload.fini_addrs,
                payload.entry_addr,
                payload.argc,
                payload.argv,
            );
            core::ptr::null_mut()
        }

        // The guest's `main` gets a process-main-sized stack. The
        // platform default for a bare pthread (512 KiB on macOS) is
        // far below the 8 MiB a real main thread receives, and
        // alloca / VLA storage now genuinely consumes stack.
        let mut attr = PthreadAttrT([0u8; 64]);
        let attr_ptr: *const c_void = if unsafe { pthread_attr_init(&mut attr) } == 0 {
            let rc = unsafe { pthread_attr_setstacksize(&mut attr, JIT_MAIN_STACK_BYTES) };
            debug_assert_eq!(rc, 0, "pthread_attr_setstacksize failed");
            &attr as *const PthreadAttrT as *const c_void
        } else {
            core::ptr::null()
        };
        let mut tid: PthreadT = 0;
        let raw_payload = &raw mut payload as *mut c_void;
        let rc = unsafe { pthread_create(&mut tid, attr_ptr, worker, raw_payload) };
        if !attr_ptr.is_null() {
            unsafe { pthread_attr_destroy(&mut attr) };
        }
        if rc != 0 {
            return Err(C5Error::internal(format!(
                "JIT: pthread_create failed (rc={rc})"
            )));
        }
        let join_rc = unsafe { pthread_join(tid, core::ptr::null_mut()) };
        if join_rc != 0 {
            return Err(C5Error::internal(format!(
                "JIT: pthread_join failed (rc={join_rc})"
            )));
        }
        // _argv_owned dropped here, after the worker has joined and
        // any reads through `argv` have completed.
        Ok(payload.status)
    }

    #[cfg(target_os = "windows")]
    fn run_main_threaded(
        entry_ptr: *const u8,
        argc: c_int,
        argv: *const *const c_char,
        _argv_owned: Vec<CString>,
        init_addrs: Vec<usize>,
        fini_addrs: Vec<usize>,
    ) -> Result<i32, C5Error> {
        // Windows kernel32 thread API. HANDLE is a pointer-sized
        // opaque token; DWORD is 32-bit. The thread entry shape is
        // `DWORD WINAPI ThreadProc(LPVOID)`. On x86_64 / aarch64
        // Windows the WINAPI calling convention coincides with
        // `extern "C"`.
        type Handle = *mut c_void;
        unsafe extern "system" {
            fn CreateThread(
                lp_thread_attributes: *mut c_void,
                dw_stack_size: usize,
                lp_start_address: unsafe extern "system" fn(*mut c_void) -> u32,
                lp_parameter: *mut c_void,
                dw_creation_flags: u32,
                lp_thread_id: *mut u32,
            ) -> Handle;
            fn WaitForSingleObject(handle: Handle, dw_milliseconds: u32) -> u32;
            fn GetExitCodeThread(handle: Handle, lp_exit_code: *mut u32) -> i32;
            fn CloseHandle(handle: Handle) -> i32;
        }

        // The spawning thread owns the payload until the worker has
        // ended; the worker only reads it.
        struct Payload {
            entry_addr: usize,
            argc: c_int,
            argv: *const *const c_char,
            init_addrs: Vec<usize>,
            fini_addrs: Vec<usize>,
        }
        let payload = Payload {
            entry_addr: entry_ptr as usize,
            argc,
            argv,
            init_addrs,
            fini_addrs,
        };

        // The program's status is the thread's exit code, a 32-bit DWORD
        // the caller widens back to i32; a negative status round-trips
        // through the two's-complement representation.
        unsafe extern "system" fn worker(arg: *mut c_void) -> u32 {
            // SAFETY: arg points at the spawning thread's payload, which
            // that thread keeps alive until this thread has ended.
            let payload = unsafe { &*(arg as *const Payload) };
            run_program(
                &payload.init_addrs,
                &payload.fini_addrs,
                payload.entry_addr,
                payload.argc,
                payload.argv,
            )
        }

        let mut thread_id: u32 = 0;
        let raw_payload = &raw const payload as *mut c_void;
        // Reserve a process-main-sized stack for the guest's `main`
        // (the PE-header default is 1 MiB); alloca / VLA storage now
        // genuinely consumes stack.
        let handle: Handle = unsafe {
            CreateThread(
                core::ptr::null_mut(),
                JIT_MAIN_STACK_BYTES,
                worker,
                raw_payload,
                0,
                &mut thread_id,
            )
        };
        if handle.is_null() {
            return Err(C5Error::internal("JIT: CreateThread returned NULL"));
        }
        const INFINITE: u32 = 0xFFFF_FFFF;
        let wait_rc = unsafe { WaitForSingleObject(handle, INFINITE) };
        if wait_rc != 0 {
            unsafe { CloseHandle(handle) };
            return Err(C5Error::internal(format!(
                "JIT: WaitForSingleObject failed (rc={wait_rc:#x})"
            )));
        }
        let mut exit_code: u32 = 0;
        let ok = unsafe { GetExitCodeThread(handle, &mut exit_code) };
        unsafe { CloseHandle(handle) };
        if ok == 0 {
            return Err(C5Error::internal("JIT: GetExitCodeThread failed"));
        }
        Ok(exit_code as i32)
    }

    /// Refuse a program whose code reaches a `_Thread_local` object.
    /// Supporting one needs a lowering the JIT does not have: the native
    /// backends address the block off the thread pointer, which here is
    /// the host runtime's and admits no guest template, so the access
    /// would have to route through a JIT-owned per-thread block instead.
    fn unsupported_thread_local(program: &Program) -> C5Error {
        let named = program
            .symbols
            .iter()
            .find(|s| s.is_thread_local && !s.name.is_empty())
            .map(|s| format!(" (`{}`)", s.name))
            .unwrap_or_default();
        C5Error::hard(
            Code::UNSUPPORTED,
            format!(
                "JIT: thread-local storage{named} is not supported by the \
             in-process JIT: the executing thread's TLS block belongs to \
             the host runtime. Compile to a native image instead."
            ),
        )
    }

    /// Point the call or tail branch at `offset` to a veneer appended to
    /// `text` that jumps to the absolute `addr`: `jmp [rip+0]` and the
    /// address on x86-64, `ldr x16, #8; br x16` and the address on AArch64.
    /// The address field's offset; `None` when no such branch reaches it.
    fn branch_to_veneer(
        machine: crate::c5::target::Machine,
        text: &mut Vec<u8>,
        offset: usize,
        addr: u64,
    ) -> Option<usize> {
        use crate::c5::target::Machine;
        match machine {
            Machine::X86_64 => {
                let at = text.len();
                let rel = i32::try_from(at as i64 - (offset as i64 + 5)).ok()?;
                if !matches!(text.get(offset), Some(0xE8 | 0xE9)) {
                    return None;
                }
                text[offset + 1..offset + 5].copy_from_slice(&rel.to_le_bytes());
                text.extend_from_slice(&[0xFF, 0x25, 0, 0, 0, 0]);
                text.extend_from_slice(&addr.to_le_bytes());
                Some(text.len() - 8)
            }
            Machine::Aarch64 => {
                text.resize((text.len() + 7) & !7, 0);
                let at = text.len();
                let insn = text.get(offset..offset + 4)?;
                let insn = u32::from_le_bytes([insn[0], insn[1], insn[2], insn[3]]);
                let delta = (at as i64 - offset as i64) / 4;
                if !matches!(insn & 0x7C00_0000, 0x1400_0000) || delta >= 1 << 25 {
                    return None;
                }
                let patched = (insn & 0xFC00_0000) | (delta as u32 & 0x03FF_FFFF);
                text[offset..offset + 4].copy_from_slice(&patched.to_le_bytes());
                text.extend_from_slice(&0x5800_0050u32.to_le_bytes());
                text.extend_from_slice(&0xD61F_0200u32.to_le_bytes());
                text.extend_from_slice(&addr.to_le_bytes());
                Some(text.len() - 8)
            }
        }
    }

    /// The linker's undefined-symbol message, with the program's note for `name`.
    fn undefined_reference(name: &str, notes: &BTreeMap<String, String>) -> C5Error {
        let note = notes
            .get(name)
            .map_or_else(String::new, |n| format!(": {n}"));
        C5Error::hard(
            Code::UNDEFINED_SYMBOL,
            format!("undefined reference to `{name}`{note}"),
        )
    }

    /// Bind each by-name reference to a definition of this unit to it, as
    /// a single-file image does: the JIT image is the unit. A name in
    /// `imported` is left to the library.
    fn bind_jit_unit_refs(
        defs: &super::super::UnitDefs,
        imported: &BTreeSet<&str>,
        build: &mut Build,
    ) {
        for r in core::mem::take(&mut build.user_extern_data_refs) {
            let name = r.symbol_name.as_str();
            match defs.get(name).filter(|_| !imported.contains(name)) {
                Some(&def) => {
                    let addend = r.direct_pcrel.map_or(0, |a| a + 4);
                    def.bind(build, r.instr_offset, super::super::AddrPart::Whole, addend);
                }
                None => build.user_extern_data_refs.push(r),
            }
        }
    }

    /// Route `#pragma binding(data ...)` references, asm operands included,
    /// through flat-lookup imports in the fake GOT. A reference with no
    /// binding that no other unit (`remote`) defines takes the loaded C
    /// library's export of its name, as a call does, unless the name is
    /// weak, which is the null address; a name the library lacks is refused
    /// once the imports bind.
    fn route_jit_data_imports(
        build: &mut Build,
        (weak, notes): (&BTreeSet<String>, &BTreeMap<String, String>),
        machine: crate::c5::target::Machine,
        spellings: &Spellings,
        remote: &mut dyn FnMut(&super::super::UserExternDataRef) -> bool,
    ) -> Result<(), C5Error> {
        use crate::c5::asm::AsmSectionTarget;
        let mut slots = super::super::DataImportSlots::new(build, true, "the JIT");
        for r in core::mem::take(&mut build.user_extern_data_refs) {
            if slots.binds(&r.symbol_name) {
                slots.route_ref(build, &r)?;
            } else if remote(&r) {
            } else if !weak.contains(r.symbol_name.as_str()) {
                if !slots.admit_flat(&r.symbol_name, spelled(spellings, &r.symbol_name)) {
                    return Err(undefined_reference(&r.symbol_name, notes));
                }
                slots.route_ref(build, &r)?;
            } else if !weak_undef::address_to_zero(machine, &mut build.text, r.instr_offset) {
                return Err(C5Error::hard(
                    Code::RELOCATION,
                    format!(
                        "unresolved weak reference to `{}`: cannot resolve the referencing \
                         instruction to address 0",
                        r.symbol_name
                    ),
                ));
            }
        }
        for fx in core::mem::take(&mut build.asm_sym_fixups) {
            match &fx.target {
                AsmSectionTarget::Symbol(name) if slots.binds(name) => {
                    slots.route_asm_operand(build, &fx, name)?
                }
                _ => build.asm_sym_fixups.push(fx),
            }
        }
        Ok(())
    }

    fn lower_for_jit(
        program: &Program,
        target: Target,
        options: NativeOptions,
        prebuilt: Option<shadow::PrebuiltSsa>,
    ) -> Result<Build, C5Error> {
        // Same plumbing as `super::lower_for`: resolve once, lower
        // with that view, then stitch the imports back onto the
        // returned `Build` so the JIT loader can populate its
        // fake-GOT region from the same enumeration the lowering
        // saw. Prebuilt bodies, not the ASTs, say which imports are used.
        let imports = match &prebuilt {
            Some(p) => ResolvedImports::resolve_with(program, &p.funcs)?,
            None => ResolvedImports::resolve(program)?,
        };
        let mut build = crate::c5::codegen::lower_arch(
            crate::c5::vm::run_ctfe_call,
            program,
            target,
            options,
            &imports,
            prebuilt,
            crate::c5::codegen::LowerMode::Full,
        )?;
        build.imports = imports;
        build.abi = target.abi();
        build.data_relocs = program.data_relocs.clone();
        (build.code_relocs, build.data_import_binds) =
            crate::c5::codegen::split_import_slots(program, &build.imports, &program.code_relocs)?;
        crate::c5::codegen::bind_code_reloc_aliases(program, &mut build.code_relocs);
        build.extern_data_relocs = program.extern_data_relocs.clone();
        crate::c5::codegen::emit_ssa_dump(&mut build);
        Ok(build)
    }

    // ----------------------------------------------------------------
    // Memory allocation. We use raw mmap / mprotect / munmap on POSIX
    // and VirtualAlloc / VirtualProtect / VirtualFree on Windows --
    // pulling in `libc` or `region` as Cargo deps would change the
    // crate's no-deps story for one feature, and the intrinsic surface
    // here is small and stable across the supported hosts.
    // ----------------------------------------------------------------

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    const PROT_READ: c_int = 1;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    const PROT_WRITE: c_int = 2;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    const PROT_EXEC: c_int = 4;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    const MAP_PRIVATE: c_int = 0x02;
    #[cfg(target_os = "macos")]
    const MAP_FIXED: c_int = 0x10;

    // Linux's MAP_ANONYMOUS = 0x20; Darwin's MAP_ANON = 0x1000. The
    // headers spell them differently but the runtime semantics --
    // "back the mapping with anonymous pages" -- are identical.
    #[cfg(target_os = "linux")]
    const MAP_ANONYMOUS: c_int = 0x20;
    #[cfg(target_os = "macos")]
    const MAP_ANONYMOUS: c_int = 0x1000;

    /// macOS-only `MAP_JIT`. Required for any region that must be
    /// both writable and executable on Apple Silicon; without it,
    /// asking for `PROT_EXEC` on a writable mapping is rejected by
    /// the kernel. The hardware-enforced W^X toggle that gates each
    /// access lives in `pthread_jit_write_protect_np`.
    #[cfg(target_os = "macos")]
    const MAP_JIT: c_int = 0x800;

    // Windows VirtualAlloc / VirtualProtect constants.
    #[cfg(target_os = "windows")]
    const MEM_COMMIT: u32 = 0x1000;
    #[cfg(target_os = "windows")]
    const MEM_RESERVE: u32 = 0x2000;
    #[cfg(target_os = "windows")]
    const MEM_RELEASE: u32 = 0x8000;
    #[cfg(target_os = "windows")]
    const PAGE_READWRITE: u32 = 0x04;
    #[cfg(target_os = "windows")]
    const PAGE_EXECUTE_READ: u32 = 0x20;
    #[cfg(target_os = "windows")]
    const PAGE_READONLY: u32 = 0x02;

    /// `(void *) -1` -- the sentinel mmap returns on failure.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn map_failed() -> *mut c_void {
        usize::MAX as *mut c_void
    }

    /// Where the code must lie: every byte of it and of the `span`-byte
    /// data region at `data` within `reach` bytes of each other, the data
    /// holding a pc-relative word into the code (a B or BL a section of
    /// file-scope asm places there reaches 128 MiB).
    #[derive(Clone, Copy)]
    struct Near {
        data: u64,
        span: u64,
        reach: u64,
    }

    /// Addresses `JitRegion::map_near` tries on each side of the data.
    const MAX_PLACEMENTS: u64 = 2048;

    /// RAII wrapper around an executable mmap region. Drop calls
    /// `munmap` so even early-return paths don't leak the mapping. The pages
    /// from `ro` on hold the unit's read-only data, which is never writable
    /// or executable once relocated.
    struct JitRegion {
        ptr: *mut u8,
        len: usize,
        ro: usize,
        /// macOS: the thread is in write mode for this region, from its
        /// mapping until `make_executable`. A region dropped in between,
        /// on a load that failed, puts the thread back in execute mode:
        /// the bit covers every `MAP_JIT` region of the thread, the ones
        /// of modules already loaded included.
        #[cfg(target_os = "macos")]
        writing: core::cell::Cell<bool>,
    }

    impl JitRegion {
        /// A writable mapping of `len` bytes at `hint`, or where the system
        /// places it. Linux: RW now, mprotect to RX once written. macOS
        /// arm64: RWX with MAP_JIT, the per-thread W^X bit toggled to write.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        fn map(hint: u64, len: usize) -> Option<*mut c_void> {
            unsafe extern "C" {
                fn mmap(
                    addr: *mut c_void,
                    len: usize,
                    prot: c_int,
                    flags: c_int,
                    fd: c_int,
                    offset: i64,
                ) -> *mut c_void;
            }
            #[cfg(target_os = "linux")]
            let (prot, flags) = (PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS);
            #[cfg(target_os = "macos")]
            let (prot, flags) = (
                PROT_READ | PROT_WRITE | PROT_EXEC,
                MAP_PRIVATE | MAP_ANONYMOUS | MAP_JIT,
            );
            let ptr = unsafe { mmap(hint as *mut c_void, len, prot, flags, -1, 0) };
            (ptr != map_failed()).then_some(ptr)
        }

        #[cfg(any(target_os = "linux", target_os = "macos"))]
        fn unmap(ptr: *mut c_void, len: usize) {
            unsafe extern "C" {
                fn munmap(addr: *mut c_void, len: usize) -> c_int;
            }
            unsafe { munmap(ptr, len) };
        }

        #[cfg(any(target_os = "linux", target_os = "macos"))]
        fn new(code: &[u8], rodata: &[u8], near: Option<Near>) -> Result<Self, C5Error> {
            let ro = round_up_to_page(code.len().max(1));
            let len = ro + round_up_to_page(rodata.len());
            let Some(ptr) = Self::map_near(len, near) else {
                return Err(C5Error::internal(format!(
                    "JIT: mmap failed: {}",
                    std::io::Error::last_os_error()
                )));
            };
            // macOS: the read-only pages leave the MAP_JIT mapping, which a
            // thread in write mode can write whatever its protection.
            #[cfg(target_os = "macos")]
            if len > ro {
                unsafe extern "C" {
                    fn mmap(
                        addr: *mut c_void,
                        len: usize,
                        prot: c_int,
                        flags: c_int,
                        fd: c_int,
                        offset: i64,
                    ) -> *mut c_void;
                }
                let at = unsafe { (ptr as *mut u8).add(ro) } as *mut c_void;
                let flags = MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED;
                let p = unsafe { mmap(at, len - ro, PROT_READ | PROT_WRITE, flags, -1, 0) };
                if p != at {
                    Self::unmap(ptr, len);
                    return Err(C5Error::internal(format!(
                        "JIT: mmap of the read-only data failed: {}",
                        std::io::Error::last_os_error()
                    )));
                }
            }

            // macOS: a freshly mmap'd MAP_JIT region defaults to RX
            // for the executing thread. Flip the per-thread toggle to
            // enable writes before we copy the code in or apply
            // fixups; `make_executable` flips it back.
            #[cfg(target_os = "macos")]
            unsafe {
                jit_write_protect(false);
            }

            // SAFETY: `ptr` points at `len` writable bytes; `code`
            // fits since `len >= code.len()`. Both regions are
            // disjoint by construction (fresh mmap).
            unsafe {
                std::ptr::copy_nonoverlapping(code.as_ptr(), ptr as *mut u8, code.len());
                let tail = (ptr as *mut u8).add(ro);
                std::ptr::copy_nonoverlapping(rodata.as_ptr(), tail, rodata.len());
            }
            Ok(JitRegion {
                ptr: ptr as *mut u8,
                len,
                ro,
                #[cfg(target_os = "macos")]
                writing: core::cell::Cell::new(true),
            })
        }

        /// Windows allocates RW first, copies the code in, then
        /// flips to PAGE_EXECUTE_READ via `make_executable`. No
        /// per-access W^X toggle; VirtualProtect is a one-shot.
        #[cfg(target_os = "windows")]
        fn map(hint: u64, len: usize) -> Option<*mut c_void> {
            let ptr = unsafe {
                VirtualAlloc(
                    hint as *mut c_void,
                    len,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_READWRITE,
                )
            };
            (!ptr.is_null()).then_some(ptr)
        }

        #[cfg(target_os = "windows")]
        fn unmap(ptr: *mut c_void, _len: usize) {
            unsafe { VirtualFree(ptr, 0, MEM_RELEASE) };
        }

        #[cfg(target_os = "windows")]
        fn new(code: &[u8], rodata: &[u8], near: Option<Near>) -> Result<Self, C5Error> {
            let ro = round_up_to_page(code.len().max(1));
            let len = ro + round_up_to_page(rodata.len());
            let Some(ptr) = Self::map_near(len, near) else {
                return Err(C5Error::internal(format!(
                    "JIT: VirtualAlloc failed: {}",
                    std::io::Error::last_os_error()
                )));
            };
            unsafe {
                std::ptr::copy_nonoverlapping(code.as_ptr(), ptr as *mut u8, code.len());
                let tail = (ptr as *mut u8).add(ro);
                std::ptr::copy_nonoverlapping(rodata.as_ptr(), tail, rodata.len());
            }
            Ok(JitRegion {
                ptr: ptr as *mut u8,
                len,
                ro,
            })
        }

        /// A mapping of `len` bytes within `near`'s reach of the data
        /// region when there is one: tried at addresses stepping away from
        /// the region on either side, an allocation granule apart, then
        /// wherever the system places it -- the relocation then reports
        /// the distance if it does not reach.
        fn map_near(len: usize, near: Option<Near>) -> Option<*mut c_void> {
            let Some(n) = near else {
                return Self::map(0, len);
            };
            let gran = granularity() as u64;
            let len64 = len as u64;
            let fits = |p: u64| {
                let (lo, hi) = (p.min(n.data), (p + len64).max(n.data + n.span));
                hi - lo <= n.reach
            };
            let after = (n.data + n.span).next_multiple_of(gran);
            let before = n.data.saturating_sub(len64) / gran * gran;
            for k in 0..(n.reach / gran).min(MAX_PLACEMENTS) {
                for at in [after + k * gran, before.saturating_sub(k * gran)] {
                    let Some(p) = Self::map(at, len) else {
                        continue;
                    };
                    if fits(p as u64) {
                        return Some(p);
                    }
                    Self::unmap(p, len);
                }
            }
            Self::map(0, len)
        }

        fn make_executable(&self) -> Result<(), C5Error> {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            {
                unsafe extern "C" {
                    fn mprotect(addr: *mut c_void, len: usize, prot: c_int) -> c_int;
                }
                let protect = |at: usize, len: usize, prot: c_int| {
                    let addr = unsafe { self.ptr.add(at) } as *mut c_void;
                    if len == 0 || unsafe { mprotect(addr, len, prot) } == 0 {
                        return Ok(());
                    }
                    Err(C5Error::internal(format!(
                        "JIT: mprotect failed: {}",
                        std::io::Error::last_os_error()
                    )))
                };
                #[cfg(target_os = "linux")]
                protect(0, self.ro, PROT_READ | PROT_EXEC)?;
                protect(self.ro, self.len - self.ro, PROT_READ)?;
            }
            #[cfg(target_os = "macos")]
            unsafe {
                // Re-enable the W^X bit so the just-patched region is
                // executable. The mapping was already PROT_READ |
                // PROT_EXEC at the page-table level (MAP_JIT keeps
                // both bits set); the toggle is what the hardware
                // enforces per-access.
                jit_write_protect(true);
                self.writing.set(false);
            }
            #[cfg(target_os = "windows")]
            for (at, len, prot) in [
                (0, self.ro, PAGE_EXECUTE_READ),
                (self.ro, self.len - self.ro, PAGE_READONLY),
            ] {
                let mut old: u32 = 0;
                let addr = unsafe { self.ptr.add(at) } as *mut c_void;
                if len != 0 && unsafe { VirtualProtect(addr, len, prot, &mut old as *mut u32) } == 0
                {
                    return Err(C5Error::internal(format!(
                        "JIT: VirtualProtect failed: {}",
                        std::io::Error::last_os_error()
                    )));
                }
            }
            Ok(())
        }

        fn as_ptr(&self) -> *const u8 {
            self.ptr
        }

        fn as_mut_ptr(&self) -> *mut u8 {
            self.ptr
        }

        fn len(&self) -> usize {
            self.len
        }
    }

    // Windows kernel32 surface used by the JIT. Declared once at
    // module scope so VirtualAlloc / VirtualProtect / VirtualFree /
    // FlushInstructionCache / GetSystemInfo / LoadLibraryA /
    // GetProcAddress are visible to every helper. The names match
    // the Win32 API verbatim; the loader resolves them through the
    // process's already-loaded kernel32.dll.
    #[cfg(target_os = "windows")]
    unsafe extern "system" {
        fn VirtualAlloc(
            addr: *mut c_void,
            size: usize,
            allocation_type: u32,
            protect: u32,
        ) -> *mut c_void;
        fn VirtualProtect(
            addr: *mut c_void,
            size: usize,
            new_protect: u32,
            old_protect: *mut u32,
        ) -> c_int;
        fn VirtualFree(addr: *mut c_void, size: usize, free_type: u32) -> c_int;
        fn FlushInstructionCache(process: *mut c_void, addr: *const c_void, size: usize) -> c_int;
        fn GetCurrentProcess() -> *mut c_void;
        fn GetSystemInfo(info: *mut SystemInfo);
        fn LoadLibraryA(name: *const c_char) -> *mut c_void;
        fn FreeLibrary(handle: *mut c_void) -> c_int;
        fn GetProcAddress(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    /// SYSTEM_INFO. We only need `dwPageSize`, but Win32 fills the
    /// entire struct so its size has to match. The first union field
    /// is a DWORD on x64 (the OEM-id / processor-architecture tuple);
    /// we don't read past dwPageSize so we treat the leading bytes as
    /// a placeholder.
    #[cfg(target_os = "windows")]
    #[repr(C)]
    struct SystemInfo {
        // dwOemId / wProcessorArchitecture / wReserved -- 4 bytes.
        _oem_id: u32,
        page_size: u32,
        _minimum_application_address: *mut c_void,
        _maximum_application_address: *mut c_void,
        _active_processor_mask: usize,
        _number_of_processors: u32,
        _processor_type: u32,
        allocation_granularity: u32,
        _processor_level: u16,
        _processor_revision: u16,
    }

    /// Per-thread Apple Silicon W^X toggle. `enable_writes = true`
    /// makes every MAP_JIT region on this thread writable and
    /// non-executable; `false` makes them executable and read-only.
    /// Called only on macOS; the shim is what `pthread_jit_write_protect_np`
    /// expects (`int enabled` -- 1 means "write-protect on" =
    /// executable, 0 means "writable").
    #[cfg(target_os = "macos")]
    unsafe fn jit_write_protect(executable: bool) {
        unsafe extern "C" {
            fn pthread_jit_write_protect_np(enabled: c_int);
        }
        unsafe { pthread_jit_write_protect_np(if executable { 1 } else { 0 }) };
    }

    /// Read-write data region. Same mmap shape as `JitRegion` but
    /// stays RW for the lifetime of the run -- the JIT'd code reads
    /// strings + globals here through RIP-relative / ADRP+ADD
    /// loads patched by [`apply_jit_fixups`].
    struct DataRegion {
        // Allocation base handed back to `munmap` / `VirtualFree`. `ptr`
        // may be rounded up from it to meet a static object's alignment.
        map_ptr: *mut u8,
        // Usable data base, aligned to the program's data alignment.
        ptr: *mut u8,
        // Read by `munmap` on POSIX; Windows `VirtualFree(MEM_RELEASE)`
        // requires size = 0, so the field is dead on that target.
        #[cfg_attr(target_os = "windows", allow(dead_code))]
        len: usize,
    }

    impl DataRegion {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        fn new(data: &[u8], data_align: usize, hint: u64) -> Result<Self, C5Error> {
            unsafe extern "C" {
                fn mmap(
                    addr: *mut c_void,
                    len: usize,
                    prot: c_int,
                    flags: c_int,
                    fd: c_int,
                    offset: i64,
                ) -> *mut c_void;
            }
            // mmap only guarantees page alignment. A static object may
            // request a wider boundary (a page-multiple per-CPU stack),
            // so over-allocate by the shortfall and round the usable base
            // up to `align`; the data offsets then land on their boundary.
            let page = page_size();
            let align = data_align.max(page).max(1).next_power_of_two();
            let len = round_up_to_page(data.len()) + (align - page);
            let ptr = unsafe {
                mmap(
                    hint as *mut c_void,
                    len,
                    PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS,
                    -1,
                    0,
                )
            };
            if ptr == map_failed() {
                return Err(C5Error::internal(format!(
                    "JIT: data mmap failed: {}",
                    std::io::Error::last_os_error()
                )));
            }
            let base = ((ptr as usize + align - 1) & !(align - 1)) as *mut u8;
            unsafe {
                std::ptr::copy_nonoverlapping(data.as_ptr(), base, data.len());
            }
            Ok(DataRegion {
                map_ptr: ptr as *mut u8,
                ptr: base,
                len,
            })
        }

        #[cfg(target_os = "windows")]
        fn new(data: &[u8], _data_align: usize, hint: u64) -> Result<Self, C5Error> {
            // VirtualAlloc returns memory aligned to the allocation
            // granularity (64 KiB), which already meets the static-object
            // alignment ceiling, so no extra rounding is needed here.
            let len = round_up_to_page(data.len());
            let alloc = |at: u64| unsafe {
                VirtualAlloc(
                    at as *mut c_void,
                    len,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_READWRITE,
                )
            };
            // A hint the system cannot honor falls back to its own placement.
            let ptr = Some(alloc(hint))
                .filter(|p| !p.is_null())
                .unwrap_or_else(|| alloc(0));
            if ptr.is_null() {
                return Err(C5Error::internal(format!(
                    "JIT: data VirtualAlloc failed: {}",
                    std::io::Error::last_os_error()
                )));
            }
            unsafe {
                std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
            }
            Ok(DataRegion {
                map_ptr: ptr as *mut u8,
                ptr: ptr as *mut u8,
                len,
            })
        }

        fn as_ptr(&self) -> *const u8 {
            self.ptr
        }

        /// C11 6.4.5p7, 6.7.3p6: the read-only and relro regions, relocated,
        /// are no longer writable: the whole pages of `data[..len]`.
        fn protect_prefix(&self, len: usize) -> Result<(), C5Error> {
            let len = len / page_size() * page_size();
            if len == 0 {
                return Ok(());
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            let ok = {
                unsafe extern "C" {
                    fn mprotect(addr: *mut c_void, len: usize, prot: c_int) -> c_int;
                }
                unsafe { mprotect(self.ptr as *mut c_void, len, PROT_READ) == 0 }
            };
            #[cfg(target_os = "windows")]
            let ok = {
                let mut old: u32 = 0;
                let p = self.ptr as *mut c_void;
                unsafe { VirtualProtect(p, len, PAGE_READONLY, &mut old as *mut u32) != 0 }
            };
            match ok {
                true => Ok(()),
                false => Err(C5Error::internal(format!(
                    "JIT: protecting the read-only data failed: {}",
                    std::io::Error::last_os_error()
                ))),
            }
        }

        /// Mutable view into the JIT data region. Used by the
        /// JIT runner to apply pointer-to-global initializers
        /// against the mmap'd page's runtime address (the file
        /// image holds the preferred / writer-time bytes; the
        /// JIT resolves them in place after mapping).
        fn as_mut_slice(&mut self, len: usize) -> &mut [u8] {
            // SAFETY: the region is freshly mmap'd RW, and the
            // exclusive `&mut self` borrow guarantees the only
            // outstanding reference to the bytes is the one we
            // hand back.
            unsafe { core::slice::from_raw_parts_mut(self.ptr, len) }
        }
    }

    impl Drop for DataRegion {
        fn drop(&mut self) {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            unsafe {
                unsafe extern "C" {
                    fn munmap(addr: *mut c_void, len: usize) -> c_int;
                }
                munmap(self.map_ptr as *mut c_void, self.len);
            }
            #[cfg(target_os = "windows")]
            unsafe {
                VirtualFree(self.map_ptr as *mut c_void, 0, MEM_RELEASE);
            }
        }
    }

    // ----------------------------------------------------------------
    // "Fake GOT": u64 slots in the unit's data, one per IMPORTS row.
    // The JIT'd code accesses libc symbols by loading through these
    // slots, exactly the way the ELF loader-resolved .got would be
    // accessed in the AOT path. Resolving is done at JIT time via
    // dlopen(NULL, RTLD_NOW) + dlsym -- failure to resolve a name
    // leaves a 0 in the slot, which will fault if (and only if) the
    // code tries to call it. This lets a program that imports
    // `dlopen` keep working even if `dlopen` itself isn't reachable
    // through the global handle -- as long as no codepath actually
    // invokes it.
    // ----------------------------------------------------------------

    /// `dlopen` flags. `RTLD_NOW` resolves all undefined symbols at
    /// load time; with `path = NULL` the returned handle searches
    /// every library already loaded into the process, which is what
    /// gives us libc + libdl + Rust's own deps in one shot.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    const RTLD_NOW: c_int = 2;

    /// A unit's GOT: one slot per import, then one per data reference to
    /// another unit, which the unit's data image carries from `offset` so the
    /// code reaches them as it reaches the data; and the loader handles the
    /// imports bind through, held until `Drop`.
    struct Got {
        slots: Vec<u64>,
        offset: usize,
        /// Loader handles for both import binding and extern-data
        /// resolution, each holding a reference Drop releases: `dlopen`,
        /// `LoadLibraryA`. A program's modules stay loaded while it runs,
        /// whatever another program's region releases. Both bind and
        /// resolve search the full set.
        lib_handles: Vec<*mut c_void>,
    }

    impl Got {
        fn new(n_slots: usize) -> Self {
            Got {
                slots: alloc::vec![0; n_slots],
                offset: 0,
                lib_handles: Vec::new(),
            }
        }

        /// Append the slots to `data`, 8-byte aligned.
        fn append_to(&mut self, data: &mut Vec<u8>) {
            if self.slots.is_empty() {
                return;
            }
            self.offset = data.len().next_multiple_of(8);
            data.resize(self.offset, 0);
            data.extend(self.slots.iter().flat_map(|v| v.to_le_bytes()));
        }

        /// Resolve every binding in `imports` and write each resulting
        /// address into the slot at `8 * idx`. Slot order matches
        /// the lowering's view (it embedded `idx` into the GOT
        /// fixups), so the patcher's `import_index` indexes straight
        /// into this region. Symbols missing from the host's loaded
        /// scope leave a 0 slot rather than aborting -- the call
        /// will SIGSEGV when used, which is the right "this isn't
        /// in libc" failure mode for a JIT.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        fn bind_imports(&mut self, imports: &ResolvedImports, owned: bool) -> Result<(), C5Error> {
            unsafe extern "C" {
                fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
                fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
            }
            let handle = unsafe { dlopen(std::ptr::null(), RTLD_NOW) };
            if handle.is_null() {
                return Err(C5Error::internal(
                    "JIT: dlopen(NULL, RTLD_NOW) returned null -- can't resolve libc symbols",
                ));
            }
            self.lib_handles.push(handle);

            // `dlopen(NULL)` sees only what the host process already
            // loaded, which is not every library the unit's bindings
            // name: on Linux each is its own .so (libc.so.6, libm.so.6,
            // libdl.so.2, ...) and the Rust test binary pulls in some
            // but not all, and on macOS a binding may name a dylib
            // outside libSystem (libiconv). Open each declared dylib
            // path so the symbols the program imports are reachable
            // through dlsym below. Failures fall through silently --
            // the matching dlsym will leave a 0 slot, which is the same
            // "not reachable" failure mode the global-handle path
            // produces.
            for d in &imports.dylibs {
                if let Ok(cs) = CString::new(d.path.as_str()) {
                    let h = unsafe { dlopen(cs.as_ptr(), RTLD_NOW) };
                    if !h.is_null() {
                        self.lib_handles.push(h);
                    }
                }
            }

            // Strip the leading underscore on macOS for `dlsym` --
            // the symbol stored in the binding is the Mach-O view
            // (`_printf`), but `dlsym` wants the C view (`printf`).
            // On Linux the binding is already underscoreless. The
            // global handle covers libSystem on macOS and most of
            // libc on Linux; the per-dylib handles above pick up
            // libm / libdl on Linux.
            for (i, imp) in imports.imports.iter().enumerate() {
                let lookup_name = if cfg!(target_os = "macos") {
                    imp.real_symbol
                        .strip_prefix('_')
                        .unwrap_or(&imp.real_symbol)
                } else {
                    imp.real_symbol.as_str()
                };
                let mut addr: u64 = atexit_thunk_addr(lookup_name, owned);
                if addr == 0 {
                    addr = image_handle_addr(&imp.real_symbol);
                }
                if addr == 0 {
                    let cs = match CString::new(lookup_name) {
                        Ok(cs) => cs,
                        Err(_) => continue, // unreachable: symbol names are static ASCII
                    };
                    for h in &self.lib_handles {
                        let a = unsafe { dlsym(*h, cs.as_ptr()) } as u64;
                        if a != 0 {
                            addr = a;
                            break;
                        }
                    }
                }
                self.slots[i] = addr;
            }
            Ok(())
        }

        /// Windows: there's no `dlopen(NULL)` equivalent that gives
        /// you every library loaded into the process, so we walk
        /// each declared dylib (`kernel32`, `msvcrt`, `ws2_32`, ...)
        /// and `LoadLibraryA` it. Already-loaded DLLs (kernel32) get
        /// their refcount bumped; the rest are mapped in. Each
        /// import then resolves through `GetProcAddress` against its
        /// dylib's handle.
        #[cfg(target_os = "windows")]
        fn bind_imports(&mut self, imports: &ResolvedImports, owned: bool) -> Result<(), C5Error> {
            // Load each dylib once and stash the handle keyed by
            // dylib_index so we don't pay per-import overhead.
            let mut handles: Vec<*mut c_void> = Vec::with_capacity(imports.dylibs.len());
            for dylib in &imports.dylibs {
                let cs = CString::new(dylib.path.as_str()).map_err(|_| {
                    C5Error::internal(format!(
                        "JIT: dylib path `{}` contained an interior NUL",
                        dylib.path
                    ))
                })?;
                // A counted reference, also to a module already loaded: an
                // uncounted one would let another program's release unload
                // the module under this one.
                let h = unsafe { LoadLibraryA(cs.as_ptr()) };
                if h.is_null() {
                    return Err(C5Error::internal(format!(
                        "JIT: LoadLibraryA(\"{}\") failed: {}",
                        dylib.path,
                        std::io::Error::last_os_error()
                    )));
                }
                handles.push(h);
                // Every handle joins the shared set so extern-data
                // resolution searches exactly what import binding used.
                self.lib_handles.push(h);
            }
            // The C runtime joins the set as `dlopen(NULL)` does on POSIX,
            // for the calls `resolve_symbol` answers that no binding names.
            let h = unsafe { LoadLibraryA(c"msvcrt.dll".as_ptr()) };
            if !h.is_null() {
                self.lib_handles.push(h);
            }
            for (i, imp) in imports.imports.iter().enumerate() {
                let mut addr = atexit_thunk_addr(imp.real_symbol.as_str(), owned);
                if addr == 0 {
                    let cs = match CString::new(imp.real_symbol.as_str()) {
                        Ok(cs) => cs,
                        Err(_) => continue, // unreachable: symbol names are static ASCII
                    };
                    if let Some(&h) = handles.get(imp.dylib_index) {
                        addr = unsafe { GetProcAddress(h, cs.as_ptr()) } as u64;
                    }
                    // A flat lookup takes the name from any loaded module.
                    if addr == 0 && imp.flat_lookup {
                        addr = self.resolve_symbol(imp.real_symbol.as_str());
                    }
                }
                self.slots[i] = addr;
            }
            Ok(())
        }

        /// The address `bind_imports` resolved slot `idx` to; 0 means
        /// it could not resolve the symbol.
        fn slot_value(&self, idx: usize) -> u64 {
            self.slots[idx]
        }

        /// Resolve a symbol name to its runtime address through the
        /// loader handles bound by `bind_imports`. Used for
        /// pointer-to-extern-data initializers; 0 means unresolved.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        fn resolve_symbol(&self, name: &str) -> u64 {
            unsafe extern "C" {
                fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
            }
            // macOS dlsym wants the underscoreless C name; data symbols
            // carry no leading underscore, so the strip is a no-op there
            // and a guard for any decorated name.
            let lookup = if cfg!(target_os = "macos") {
                name.strip_prefix('_').unwrap_or(name)
            } else {
                name
            };
            let addr = image_handle_addr(name);
            if addr != 0 {
                return addr;
            }
            let cs = match CString::new(lookup) {
                Ok(cs) => cs,
                Err(_) => return 0,
            };
            for &h in &self.lib_handles {
                let a = unsafe { dlsym(h, cs.as_ptr()) } as u64;
                if a != 0 {
                    return a;
                }
            }
            0
        }

        /// Windows resolver over the same handle set `bind_imports`
        /// populated, so an extern-data symbol in an already-loaded module
        /// resolves. 0
        /// means unresolved and the caller errors.
        #[cfg(target_os = "windows")]
        fn resolve_symbol(&self, name: &str) -> u64 {
            let cs = match CString::new(name) {
                Ok(cs) => cs,
                Err(_) => return 0,
            };
            for &h in &self.lib_handles {
                let a = unsafe { GetProcAddress(h, cs.as_ptr()) } as u64;
                if a != 0 {
                    return a;
                }
            }
            0
        }
    }

    impl Drop for Got {
        fn drop(&mut self) {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            unsafe {
                unsafe extern "C" {
                    fn dlclose(handle: *mut c_void) -> c_int;
                }
                for &h in &self.lib_handles {
                    if !h.is_null() {
                        dlclose(h);
                    }
                }
            }
            #[cfg(target_os = "windows")]
            unsafe {
                for &h in &self.lib_handles {
                    FreeLibrary(h);
                }
            }
        }
    }

    /// Patch the lowered code's GOT, data, and function-pointer
    /// fixups against the runtime mmap addresses. The patch math
    /// mirrors the ELF writer's `patch_got_call` / `patch_addr_load`
    /// helpers -- the difference is that here `code_vmaddr` /
    /// `data_vmaddr` / `got_vmaddr` are mmap'd page runtime
    /// addresses, not fixed ELF vmaddr_base values.
    /// (`build.entry_offset` is unaffected: there's no `_start` stub
    /// prepended in JIT, so byte offsets in `build.text` match
    /// runtime offsets exactly.)
    fn apply_jit_fixups(
        target: Target,
        code: &mut [u8],
        code_vmaddr: u64,
        data_vmaddr: u64,
        got_vmaddr: u64,
        build: &Build,
    ) -> Result<(), C5Error> {
        for fx in &build.got_fixups {
            let slot_vmaddr = got_vmaddr + (fx.import_index as u64) * 8;
            if fx.is_data_load {
                patch_got_data_load(
                    target,
                    code,
                    code_vmaddr,
                    fx.instr_offset as u64,
                    slot_vmaddr,
                    fx.part,
                    "GOT data fixup",
                )?;
            } else {
                patch_got_call(
                    target,
                    code,
                    code_vmaddr,
                    fx.instr_offset as u64,
                    slot_vmaddr,
                    fx.part,
                    "GOT fixup",
                )?;
            }
        }
        for fx in &build.data_fixups {
            patch_addr_load(
                target,
                code,
                code_vmaddr,
                fx.instr_offset as u64,
                (data_vmaddr + fx.data_offset).wrapping_add_signed(fx.addend),
                fx.part,
                "data fixup",
            )?;
        }
        for fx in &build.func_fixups {
            patch_addr_load(
                target,
                code,
                code_vmaddr,
                fx.instr_offset as u64,
                (code_vmaddr + fx.target_native_offset as u64).wrapping_add_signed(fx.addend),
                fx.part,
                "func fixup",
            )?;
        }
        for r in &build.text_pcrel_relocs {
            let at = r.site_text_offset as usize;
            let value = data_vmaddr.wrapping_add(r.target_data_offset) as i64
                - (code_vmaddr + at as u64) as i64;
            let width = r.width as usize;
            let fits = width == 8 || i32::try_from(value).is_ok();
            let Some(field) = code.get_mut(at..at + width).filter(|_| fits) else {
                return Err(C5Error::internal(format!(
                    "JIT: text pcrel field at +{at:#x} cannot take {value:#x}"
                )));
            };
            field.copy_from_slice(&value.to_le_bytes()[..width]);
        }
        apply_jit_asm_sym_fixups(code, code_vmaddr, data_vmaddr, build)?;
        Ok(())
    }

    /// Rewrite each inline-asm symbol-operand record naming a definition of
    /// this unit to its offset: the unit's definition is its resolution, as
    /// in a single-file image.
    fn resolve_jit_asm_sym_targets(defs: &super::super::UnitDefs, build: &mut Build) {
        use super::super::UnitDef;
        use crate::c5::asm::AsmSectionTarget;
        for r in &mut build.asm_sym_fixups {
            if let AsmSectionTarget::Symbol(name) = &r.target {
                match defs.get(name.as_str()) {
                    Some(&UnitDef::Data(off)) => r.target = AsmSectionTarget::Data(off),
                    Some(&UnitDef::Text(off)) => r.target = AsmSectionTarget::Text(off),
                    None => {}
                }
            }
        }
    }

    /// Patch function-body inline-asm symbol-operand sites (aarch64): the
    /// target resolves to a runtime address (this unit's data or one of its
    /// functions) and the field kind selects the patch. A name the unit does
    /// not define is refused.
    fn apply_jit_asm_sym_fixups(
        code: &mut [u8],
        code_vmaddr: u64,
        data_vmaddr: u64,
        build: &Build,
    ) -> Result<(), C5Error> {
        use super::super::aarch64::patch as a64patch;
        use crate::c5::asm::{AsmRelocKind, AsmSectionTarget, patch_asm_insn_field};
        let internal = |m: String| C5Error::internal(m);
        for r in &build.asm_sym_fixups {
            let target_vmaddr = match &r.target {
                AsmSectionTarget::Data(off) => (data_vmaddr + off).wrapping_add_signed(r.addend),
                AsmSectionTarget::Text(off) => {
                    (code_vmaddr + *off as u64).wrapping_add_signed(r.addend)
                }
                AsmSectionTarget::Symbol(name) => {
                    return Err(undefined_reference(name, &BTreeMap::new()));
                }
                other => {
                    return Err(internal(format!(
                        "JIT: asm operand relocation target {other:?} is not a data offset \
                         or symbol"
                    )));
                }
            };
            let at = r.instr_offset;
            let site_vmaddr = (code_vmaddr + at as u64) as i64;
            // The JIT reaches every target in place, so a GOT access takes
            // its direct form.
            let kind = crate::c5::asm::relax_a64_got(r.kind, code, at)
                .map_err(|m| internal(format!("JIT: {m}")))?;
            match kind {
                AsmRelocKind::A64AdrpPage21 => {
                    a64patch::patch_adrp(code, at, site_vmaddr, target_vmaddr as i64)
                }
                AsmRelocKind::A64AddLo12 | AsmRelocKind::A64LdstLo12(_) => {
                    a64patch::patch_lo12(code, at, target_vmaddr as i64)
                }
                kind => {
                    if let AsmRelocKind::A64MovwAbs {
                        group,
                        signed,
                        check,
                    } = kind
                    {
                        let word = u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
                        let patched = a64patch::movw_const_word(
                            word,
                            group,
                            signed,
                            check,
                            target_vmaddr as i64,
                        )
                        .map_err(|m| internal(format!("JIT: {m}")))?;
                        code[at..at + 4].copy_from_slice(&patched.to_le_bytes());
                        continue;
                    }
                    let disp = target_vmaddr as i64 - site_vmaddr;
                    match patch_asm_insn_field(code, at, kind, true, 4, disp) {
                        Ok(true) => continue,
                        Ok(false) => {
                            return Err(internal(format!(
                                "JIT: asm operand relocation kind {kind:?} has no patch"
                            )));
                        }
                        Err(m) => return Err(internal(format!("JIT: {m}"))),
                    }
                }
            }
            .map_err(|e| internal(e.describe("JIT: asm operand fixup")))?;
        }
        Ok(())
    }

    /// Patch a "call libc through GOT slot" sequence. aarch64
    /// emits `adrp + ldr + blr` -- patch the adrp+ldr immediates so
    /// the loaded pointer is the GOT slot. x86_64 emits
    /// `call qword [rip + disp32]` -- patch the disp32.
    fn patch_got_call(
        target: Target,
        code: &mut [u8],
        code_vmaddr: u64,
        instr_offset: u64,
        target_vmaddr: u64,
        part: AddrPart,
        label: &str,
    ) -> Result<(), C5Error> {
        match target {
            Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
                patch_adrp_ldr(code, code_vmaddr, instr_offset, target_vmaddr, part, label)
            }
            Target::LinuxX64 | Target::WindowsX64 => {
                super::super::require_whole_addr(part, label)?;
                patch_call_qword_rip32(code, code_vmaddr, instr_offset, target_vmaddr, label)
            }
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => Err(
                C5Error::hard(Code::UNSUPPORTED, "JIT is not supported for WebAssembly"),
            ),
        }
    }

    /// aarch64 `adrp Xd, page; ldr Xd, [Xd, #imm12]` patcher. The
    /// value loaded from `target_vmaddr` is the GOT slot's stored
    /// host address; a call site follows with `blr xd`, a data
    /// site continues with the address in `xd`. The destination
    /// register is recovered from the placeholder adrp (x16 at
    /// call sites, the allocator's choice at data sites).
    fn patch_adrp_ldr(
        code: &mut [u8],
        code_vmaddr: u64,
        instr_offset: u64,
        target_vmaddr: u64,
        part: AddrPart,
        label: &str,
    ) -> Result<(), C5Error> {
        super::super::aarch64::patch::patch_slot(
            code,
            instr_offset as usize,
            (code_vmaddr + instr_offset) as i64,
            target_vmaddr as i64,
            super::super::aarch64::patch::SlotWidth::W64,
            part,
        )
        .map_err(|e| C5Error::internal(e.describe(&format!("JIT: {label}"))))
    }

    /// Patch an extern-data reference so the register receives the
    /// imported object's address from its GOT slot. aarch64 rewrites
    /// the `adrp + add` placeholder into `adrp + ldr` (same shape as
    /// a call's slot load); x86_64 flips the emitter's
    /// `lea rd, [rip+disp32]` into `mov rd, [rip+disp32]` -- the
    /// rewrite the PE writer's IAT data path applies.
    fn patch_got_data_load(
        target: Target,
        code: &mut [u8],
        code_vmaddr: u64,
        instr_offset: u64,
        target_vmaddr: u64,
        part: AddrPart,
        label: &str,
    ) -> Result<(), C5Error> {
        match target {
            Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
                patch_adrp_ldr(code, code_vmaddr, instr_offset, target_vmaddr, part, label)
            }
            Target::LinuxX64 | Target::WindowsX64 => {
                super::super::require_whole_addr(part, label)?;
                let op_off = instr_offset as usize + 1;
                if code[op_off] != 0x8D {
                    return Err(C5Error::internal(format!(
                        "JIT: {label} expected lea opcode 0x8D at text+{op_off:#x}, \
                             found {:#04x}",
                        code[op_off],
                    )));
                }
                code[op_off] = 0x8B;
                patch_rip_disp32(code, code_vmaddr, instr_offset + 3, target_vmaddr, label)
            }
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => Err(
                C5Error::hard(Code::UNSUPPORTED, "JIT is not supported for WebAssembly"),
            ),
        }
    }

    /// x86_64 `call qword [rip + disp32]` patcher. disp32 is
    /// measured from the byte just past the call (i.e. from
    /// `instr_vmaddr + CALL_QWORD_RIP32_LEN`).
    fn patch_call_qword_rip32(
        code: &mut [u8],
        code_vmaddr: u64,
        instr_offset: u64,
        target_vmaddr: u64,
        label: &str,
    ) -> Result<(), C5Error> {
        const CALL_LEN: u64 = super::super::x86_64::CALL_QWORD_RIP32_LEN as u64;
        let instr_vmaddr = code_vmaddr + instr_offset;
        let after = instr_vmaddr + CALL_LEN;
        let delta = target_vmaddr as i64 - after as i64;
        if !(i32::MIN as i64..=i32::MAX as i64).contains(&delta) {
            return Err(C5Error::internal(format!(
                "JIT: {label} disp {delta} doesn't fit in 32 bits"
            )));
        }
        let disp32 = delta as i32;
        let off = (instr_offset + CALL_LEN - 4) as usize;
        code[off..off + 4].copy_from_slice(&disp32.to_le_bytes());
        Ok(())
    }

    /// Patch a "load this address into the accumulator" sequence at
    /// `instr_offset` so the loaded value equals `target_vmaddr`.
    /// aarch64 uses an `adrp + add` pair; x86_64 uses a single
    /// `lea r13, [rip + disp32]`.
    fn patch_addr_load(
        target: Target,
        code: &mut [u8],
        code_vmaddr: u64,
        instr_offset: u64,
        target_vmaddr: u64,
        part: AddrPart,
        label: &str,
    ) -> Result<(), C5Error> {
        match target {
            Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
                patch_adrp_add(code, code_vmaddr, instr_offset, target_vmaddr, part, label)
            }
            Target::LinuxX64 | Target::WindowsX64 => {
                let field = super::super::x86_disp32_field(instr_offset, part, label)?;
                patch_rip_disp32(code, code_vmaddr, field, target_vmaddr, label)
            }
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => Err(
                C5Error::hard(Code::UNSUPPORTED, "JIT is not supported for WebAssembly"),
            ),
        }
    }

    fn patch_adrp_add(
        code: &mut [u8],
        code_vmaddr: u64,
        instr_offset: u64,
        target_vmaddr: u64,
        part: AddrPart,
        label: &str,
    ) -> Result<(), C5Error> {
        super::super::aarch64::patch::patch_addr(
            code,
            instr_offset as usize,
            (code_vmaddr + instr_offset) as i64,
            target_vmaddr as i64,
            part,
        )
        .map_err(|e| C5Error::internal(e.describe(&format!("JIT: {label}"))))
    }

    /// Patch the rip-relative displacement at `field`.
    fn patch_rip_disp32(
        code: &mut [u8],
        code_vmaddr: u64,
        field: u64,
        target_vmaddr: u64,
        label: &str,
    ) -> Result<(), C5Error> {
        let after = code_vmaddr + field + 4;
        let delta = target_vmaddr as i64 - after as i64;
        if !(i32::MIN as i64..=i32::MAX as i64).contains(&delta) {
            return Err(C5Error::internal(format!(
                "JIT: {label} disp {delta} doesn't fit in 32 bits"
            )));
        }
        let disp32 = delta as i32;
        let off = field as usize;
        code[off..off + 4].copy_from_slice(&disp32.to_le_bytes());
        Ok(())
    }

    impl Drop for JitRegion {
        fn drop(&mut self) {
            #[cfg(target_os = "macos")]
            if self.writing.get() {
                unsafe { jit_write_protect(true) };
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            unsafe {
                unsafe extern "C" {
                    fn munmap(addr: *mut c_void, len: usize) -> c_int;
                }
                munmap(self.ptr as *mut c_void, self.len);
            }
            #[cfg(target_os = "windows")]
            unsafe {
                handlers::release(self.ptr as usize, self.ptr as usize + self.len);
                VirtualFree(self.ptr as *mut c_void, 0, MEM_RELEASE);
            }
        }
    }

    /// The exception handlers a program registers point into its code, which
    /// its region frees when the run ends; the system removes a vectored
    /// handler without waiting for the calls to it. The host calls the
    /// program's vectored handlers from dispatchers of its own, and freeing
    /// the region waits until each call has returned or its thread has ended
    /// and restores the top-level filter the program replaced.
    #[cfg(target_os = "windows")]
    mod handlers {
        use std::os::raw::c_void;
        use std::sync::{Mutex, MutexGuard};

        unsafe extern "system" {
            fn AddVectoredExceptionHandler(first: u32, handler: usize) -> usize;
            fn AddVectoredContinueHandler(first: u32, handler: usize) -> usize;
            fn RemoveVectoredExceptionHandler(handle: usize) -> u32;
            fn RemoveVectoredContinueHandler(handle: usize) -> u32;
            fn SetUnhandledExceptionFilter(filter: usize) -> usize;
            fn GetCurrentThreadId() -> u32;
            fn OpenThread(access: u32, inherit: i32, thread_id: u32) -> *mut c_void;
            fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
            fn CloseHandle(handle: *mut c_void) -> i32;
        }

        type Handler = unsafe extern "system" fn(*mut c_void) -> i32;

        const EXCEPTION: usize = 0;
        const CONTINUE: usize = 1;
        const CONTINUE_EXECUTION: i32 = -1;
        const SYNCHRONIZE: u32 = 0x0010_0000;

        /// A vectored handler and a handle to the thread of each call to it.
        struct Entry {
            handler: usize,
            key: i64,
            calls: Vec<usize>,
        }

        /// The vectored handlers of one kind in call order: those to be called
        /// first have negative keys, the latest the lowest. A removed handler
        /// is kept until its calls end.
        struct List {
            live: Vec<Entry>,
            removed: Vec<Entry>,
            first: i64,
            last: i64,
            dispatchers: [usize; 2],
        }

        impl List {
            fn entry(&mut self, key: i64) -> Option<&mut Entry> {
                (self.live.iter_mut().chain(&mut self.removed)).find(|e| e.key == key)
            }

            /// Drop the calls whose thread has ended and the handlers left with none.
            fn sweep(&mut self) {
                for e in &mut self.removed {
                    e.calls.retain(|&thread| {
                        let ended = unsafe { WaitForSingleObject(thread as *mut c_void, 0) } == 0;
                        if ended {
                            unsafe { CloseHandle(thread as *mut c_void) };
                        }
                        !ended
                    });
                }
                self.removed.retain(|e| !e.calls.is_empty());
            }
        }

        static LISTS: [Mutex<List>; 2] = [const {
            Mutex::new(List {
                live: Vec::new(),
                removed: Vec::new(),
                first: 0,
                last: 0,
                dispatchers: [0; 2],
            })
        }; 2];

        fn list(kind: usize) -> MutexGuard<'static, List> {
            LISTS[kind].lock().unwrap_or_else(|e| e.into_inner())
        }

        /// Call the handlers on one side of the system's list in turn, as it does.
        unsafe extern "system" fn dispatch<const KIND: usize, const FIRST: bool>(
            pointers: *mut c_void,
        ) -> i32 {
            let (mut thread, mut after, mut result) = (0, i64::MIN, 0);
            while result != CONTINUE_EXECUTION {
                let mut l = list(KIND);
                let Some(e) = (l.live.iter_mut()).find(|e| e.key > after && (e.key < 0) == FIRST)
                else {
                    break;
                };
                if thread == 0 {
                    thread = unsafe { OpenThread(SYNCHRONIZE, 0, GetCurrentThreadId()) } as usize;
                }
                e.calls.push(thread);
                after = e.key;
                let handler: Handler = unsafe { core::mem::transmute(e.handler as *const ()) };
                drop(l);
                result = unsafe { handler(pointers) };
                if let Some(e) = list(KIND).entry(after)
                    && let Some(at) = e.calls.iter().position(|&t| t == thread)
                {
                    e.calls.swap_remove(at);
                }
            }
            if thread != 0 {
                unsafe { CloseHandle(thread as *mut c_void) };
            }
            result
        }

        const DISPATCH: [[Handler; 2]; 2] = [
            [dispatch::<EXCEPTION, true>, dispatch::<EXCEPTION, false>],
            [dispatch::<CONTINUE, true>, dispatch::<CONTINUE, false>],
        ];

        fn add(kind: usize, first: u32, handler: usize) -> usize {
            let mut l = list(kind);
            let side = usize::from(first == 0);
            if l.dispatchers[side] == 0 {
                let dispatcher = DISPATCH[kind][side] as *const () as usize;
                l.dispatchers[side] = unsafe {
                    match kind {
                        EXCEPTION => AddVectoredExceptionHandler(first, dispatcher),
                        _ => AddVectoredContinueHandler(first, dispatcher),
                    }
                };
                if l.dispatchers[side] == 0 {
                    return 0;
                }
            }
            let entry = |key| Entry {
                handler,
                key,
                calls: Vec::new(),
            };
            if side == 0 {
                l.first -= 1;
                let key = l.first;
                l.live.insert(0, entry(key));
                key as usize
            } else {
                l.last += 1;
                let key = l.last;
                l.live.push(entry(key));
                key as usize
            }
        }

        fn remove(kind: usize, handle: usize) -> u32 {
            let mut l = list(kind);
            let Some(at) = l.live.iter().position(|e| e.key as usize == handle) else {
                return unsafe {
                    match kind {
                        EXCEPTION => RemoveVectoredExceptionHandler(handle),
                        _ => RemoveVectoredContinueHandler(handle),
                    }
                };
            };
            let entry = l.live.remove(at);
            l.removed.push(entry);
            l.sweep();
            1
        }

        /// Each top-level filter installed, the one it replaced, and the one
        /// the system holds after: a filter in code allocated at run time
        /// reads back null (measured on Windows 11 x64).
        static FILTERS: Mutex<Vec<(usize, usize, usize)>> = Mutex::new(Vec::new());

        extern "system" fn add_exception(first: u32, handler: usize) -> usize {
            add(EXCEPTION, first, handler)
        }
        extern "system" fn add_continue(first: u32, handler: usize) -> usize {
            add(CONTINUE, first, handler)
        }
        extern "system" fn remove_exception(handle: usize) -> u32 {
            remove(EXCEPTION, handle)
        }
        extern "system" fn remove_continue(handle: usize) -> u32 {
            remove(CONTINUE, handle)
        }
        extern "system" fn set_filter(filter: usize) -> usize {
            let mut f = FILTERS.lock().unwrap_or_else(|e| e.into_inner());
            let prior = unsafe { SetUnhandledExceptionFilter(filter) };
            let held = unsafe { SetUnhandledExceptionFilter(filter) };
            f.push((filter, prior, held));
            prior
        }

        /// The thunk a program's call to `name` binds to, if any.
        pub(super) fn thunk(name: &str) -> Option<u64> {
            let addr = match name {
                "AddVectoredExceptionHandler" => add_exception as *const () as usize,
                "AddVectoredContinueHandler" => add_continue as *const () as usize,
                "RemoveVectoredExceptionHandler" => remove_exception as *const () as usize,
                "RemoveVectoredContinueHandler" => remove_continue as *const () as usize,
                "SetUnhandledExceptionFilter" => set_filter as *const () as usize,
                _ => return None,
            };
            Some(addr as u64)
        }

        /// Undo the registrations whose handler lies in `[lo, hi)` after their calls.
        pub(super) fn release(lo: usize, hi: usize) {
            let inside = |a: usize| (lo..hi).contains(&a);
            for kind in [EXCEPTION, CONTINUE] {
                let mut l = list(kind);
                let gone: Vec<Entry> = l.live.extract_if(.., |e| inside(e.handler)).collect();
                l.removed.extend(gone);
                loop {
                    l.sweep();
                    if !l.removed.iter().any(|e| inside(e.handler)) {
                        break;
                    }
                    drop(l);
                    #[cfg(test)]
                    super::super::RELEASE_WAITS.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
                    std::thread::sleep(core::time::Duration::from_millis(1));
                    l = list(kind);
                }
            }
            // Reading the filter swaps it out and back, so a region that set
            // none leaves it alone. Else walk back from the filter in place
            // past each of the region's to the one the earliest replaced.
            let mut f = FILTERS.lock().unwrap_or_else(|e| e.into_inner());
            if !f.iter().any(|&(filter, ..)| inside(filter)) {
                return;
            }
            let current = unsafe { SetUnhandledExceptionFilter(0) };
            let mut restore = current;
            for &(filter, prior, held) in f.iter().rev() {
                if held == restore && inside(filter) {
                    restore = prior;
                }
            }
            unsafe { SetUnhandledExceptionFilter(restore) };
            f.retain(|&(filter, ..)| !inside(filter));
        }
    }

    /// Round `n` up to a multiple of the host page size. mprotect /
    /// VirtualProtect both require page-aligned inputs; mmap /
    /// VirtualAlloc return a page-aligned pointer regardless of the
    /// requested length, but rounding the length here keeps the two
    /// consistent.
    fn round_up_to_page(n: usize) -> usize {
        crate::c5::layout::round_up(n, page_size())
    }

    /// The boundary a mapping starts on: the page, or Windows' 64 KiB
    /// allocation granularity.
    fn granularity() -> usize {
        #[cfg(target_os = "windows")]
        {
            let mut info: SystemInfo = unsafe { core::mem::zeroed() };
            unsafe { GetSystemInfo(&mut info as *mut SystemInfo) };
            (info.allocation_granularity as usize).max(page_size())
        }
        #[cfg(not(target_os = "windows"))]
        {
            page_size()
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn page_size() -> usize {
        unsafe extern "C" {
            fn getpagesize() -> c_int;
        }
        let p = unsafe { getpagesize() };
        if p > 0 { p as usize } else { 4096 }
    }

    /// Windows reports the page size through GetSystemInfo (almost
    /// always 4096 on x86_64 / aarch64, but spec says "ask").
    #[cfg(target_os = "windows")]
    fn page_size() -> usize {
        let mut info: SystemInfo = unsafe { core::mem::zeroed() };
        unsafe { GetSystemInfo(&mut info as *mut SystemInfo) };
        if info.page_size > 0 {
            info.page_size as usize
        } else {
            4096
        }
    }

    // ----------------------------------------------------------------
    // I-cache coherence after writing JIT code. x86_64 has a coherent
    // I-cache so the function is a no-op there; aarch64 requires an
    // explicit clean + invalidate per cache line, terminated by dsb +
    // isb, so the instruction stream sees the new bytes before
    // control branches into them.
    // ----------------------------------------------------------------

    #[cfg(all(target_arch = "x86_64", any(target_os = "linux", target_os = "macos"),))]
    fn flush_icache(_ptr: *const u8, _len: usize) {}

    /// macOS arm64: defer to Apple's published API. `sys_icache_invalidate`
    /// is in libSystem (always linked) and is the supported interface
    /// for JITs on Apple Silicon -- it issues dc cvau / ic ivau / dsb
    /// / isb with the cache-line size reported by the running CPU.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn flush_icache(ptr: *const u8, len: usize) {
        unsafe extern "C" {
            fn sys_icache_invalidate(start: *mut c_void, len: usize);
        }
        unsafe { sys_icache_invalidate(ptr as *mut c_void, len) };
    }

    /// Windows: kernel32's `FlushInstructionCache` covers both
    /// architectures. It's a no-op on x86_64 (the I-cache is
    /// coherent with stores, but Microsoft's compiler-generated JIT
    /// support code calls it anyway, so we mirror that) and the
    /// "supported way" on aarch64.
    #[cfg(target_os = "windows")]
    fn flush_icache(ptr: *const u8, len: usize) {
        unsafe {
            FlushInstructionCache(GetCurrentProcess(), ptr as *const c_void, len);
        }
    }

    /// Linux aarch64: issue the cache-maintenance sequence
    /// directly. ARM ARM allows D-cache and I-cache to have
    /// different line sizes; the smallest the architecture
    /// permits is 16 bytes. Using 16 emits more iterations than
    /// necessary on most cores (typical line is 64) but is always
    /// correct.
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    fn flush_icache(ptr: *const u8, len: usize) {
        let line: usize = 16;
        let start = ptr as usize;
        let end = start + len;

        // Clean D-cache to point of unification: writes the JIT'd
        // bytes from the D-cache out to memory.
        let mut p = start;
        while p < end {
            unsafe {
                core::arch::asm!(
                    "dc cvau, {x}",
                    x = in(reg) p,
                    options(nostack, preserves_flags)
                );
            }
            p += line;
        }
        unsafe {
            core::arch::asm!("dsb ish", options(nostack, preserves_flags));
        }

        // Invalidate I-cache to point of unification: the next
        // instruction fetch from the JIT'd region will reload from
        // memory.
        let mut p = start;
        while p < end {
            unsafe {
                core::arch::asm!(
                    "ic ivau, {x}",
                    x = in(reg) p,
                    options(nostack, preserves_flags)
                );
            }
            p += line;
        }
        unsafe {
            core::arch::asm!("dsb ish", options(nostack, preserves_flags));
            core::arch::asm!("isb", options(nostack, preserves_flags));
        }
    }

    #[cfg(test)]
    mod placement {
        use super::{CODE_REACH, JitRegion, Near, code_data_reach, load, page_size};

        /// The code addresses its data pc-relatively, so a data image with
        /// no word into the code still bounds the distance: the signed
        /// 32-bit displacement on x86-64, `adrp`'s reach on AArch64.
        #[test]
        fn code_is_mapped_within_its_own_reach_of_the_data() {
            let build = crate::c5::codegen::Build::default();
            let want: u64 = if cfg!(target_arch = "x86_64") {
                1 << 31
            } else {
                1 << 32
            };
            assert_eq!(code_data_reach(&build), want);
        }

        /// The code a data image branches into is mapped within the
        /// branch's 128 MiB of the data wherever the data lies: here an
        /// address far from where the system places a mapping by itself.
        #[test]
        fn code_is_mapped_within_reach_of_the_data_branching_into_it() {
            let near = Near {
                data: 0x3000_0000_0000,
                span: 0x1_0000,
                reach: 1 << 27,
            };
            let len = page_size();
            let p = JitRegion::map_near(len, Some(near)).expect("map") as u64;
            JitRegion::unmap(p as *mut core::ffi::c_void, len);
            let (lo, hi) = (
                p.min(near.data),
                (p + len as u64).max(near.data + near.span),
            );
            assert!(
                hi - lo <= near.reach,
                "code at {p:#x}, data at {:#x}",
                near.data
            );
        }

        /// The code reaches the GOT pc-relatively, as it reaches the data:
        /// the GOT and the code lie within that reach of each other
        /// wherever the data is placed, here far from where the system maps
        /// by itself.
        #[test]
        fn the_got_is_within_reach_of_the_code_wherever_the_data_lies() {
            const SRC: &str = "#include <stdlib.h>\nint g = 35;\n\
                int f(void) { return g + atoi(\"7\"); }\n";
            let front = crate::CompileOptions::default().with_no_entry_point(true);
            let program = crate::Compiler::with_options(SRC.into(), crate::Target::host(), front);
            let program = program.compile().expect("compiles");
            let far: u64 = 0x3000_0000_0000;
            crate::c5::codegen::DATA_AT.with(|a| a.set(far));
            let options = crate::NativeOptions::default();
            let loaded = load(&program, options, None, &mut |_| {}, false);
            crate::c5::codegen::DATA_AT.with(|a| a.set(0));
            let loaded = loaded.expect("loads");
            let (unit, at) = (&loaded.bound[0], &loaded.placed[0]);
            assert!(
                at.data_vmaddr.abs_diff(far) < 1 << 20,
                "data at {:#x}",
                at.data_vmaddr
            );
            assert!(
                !unit.build.got_fixups.is_empty(),
                "`atoi` is called through the GOT"
            );
            let got = at.data_vmaddr + unit.got.offset as u64;
            let got_end = got + 8 * unit.got.slots.len() as u64;
            let code_end = at.code_vmaddr + at.code.len() as u64;
            let (lo, hi) = (got.min(at.code_vmaddr), got_end.max(code_end));
            assert!(
                hi - lo <= CODE_REACH,
                "GOT at {got:#x}, code at {:#x}",
                at.code_vmaddr
            );
            let f: extern "C" fn() -> i32 = unsafe { core::mem::transmute(loaded.symbols["f"]) };
            assert_eq!(f(), 42);
        }
    }
}
