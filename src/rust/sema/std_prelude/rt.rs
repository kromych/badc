pub mod rt {
    /// Run `main`; the result is the exit status of the program.
    pub(crate) fn lang_start<T: crate::process::Termination>(main: fn() -> T) -> i32 {
        #[cfg(unix)]
        {
            unsafe extern "C" {
                fn signal(signum: i32, handler: usize) -> usize;
            }
            const SIGPIPE: i32 = 13;
            const SIG_IGN: usize = 1;
            // A write to a closed pipe is an error and does not end the program.
            unsafe { signal(SIGPIPE, SIG_IGN) };
        }
        return crate::thread::__run_main(|| {
            // A panic that nothing else catches ends the program.
            let result = crate::panic::catch_unwind(|| main().report().__number());
            result.unwrap_or_else(|payload| {
                let guard = crate::thread::__NoPanic(
                    "fatal runtime error: drop of the panic payload panicked, aborting",
                );
                drop(payload);
                crate::mem::forget(guard);
                101
            })
        });
    }

    /// `panic!(msg)` before the edition 2021.
    #[cfg(any(unix, windows))]
    #[track_caller]
    pub const fn begin_panic<M: crate::any::Any + Send>(msg: M) -> ! {
        crate::__std_panicking::panic_any(msg)
    }
    #[cfg(not(any(unix, windows)))]
    #[track_caller]
    pub const fn begin_panic(msg: &'static str) -> ! {
        crate::panicking::panic(msg)
    }
}
