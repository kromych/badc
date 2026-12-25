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

use crate::badc_codegen::NativeOptions;
use crate::badc_codegen::diag::Diagnostic;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::target::Target;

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

pub(crate) fn run(
    program: &Program,
    args: &[String],
    options: NativeOptions,
    #[cfg(feature = "linker")] sources: &dyn crate::badc_backend::linker::on_demand::RuntimeSources,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<i32, C5Error> {
    if program.target.is_wasm() {
        return Err(C5Error::hard(
            crate::badc_codegen::diag::Code::UNSUPPORTED,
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
        #[cfg(not(feature = "linker"))]
        let sources = None;
        jit_impl::jit_run(program, args, options, sources, report)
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
        #[cfg(feature = "linker")]
        let _ = sources;
        let _ = (program, args, options, report);
        Err(C5Error::internal(
            "JIT: requires the `std` feature on Linux (any arch), \
             macOS/aarch64, or Windows (x86_64 / aarch64)",
        ))
    }
}

/// A program the JIT mapped into this process, as a loader maps a shared
/// object: [`crate::jit_load`] runs its constructors, and dropping it runs the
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

pub(crate) fn jit_load(
    program: &Program,
    options: NativeOptions,
    #[cfg(feature = "linker")] sources: &dyn crate::badc_backend::linker::on_demand::RuntimeSources,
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
        #[cfg(feature = "linker")]
        let _ = sources;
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

#[cfg(feature = "linker")]
pub(crate) fn jit_load_process(
    program: &Program,
    options: NativeOptions,
    sources: &dyn crate::badc_backend::linker::on_demand::RuntimeSources,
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
        let process = jit_impl::load_process(program, options, sources, report)?;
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
mod jit_impl;
#[cfg(all(
    feature = "std",
    any(
        target_os = "linux",
        all(target_os = "macos", target_arch = "aarch64"),
        target_os = "windows",
    ),
))]
mod tls;
