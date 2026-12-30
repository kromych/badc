mod cli;
#[cfg(any(target_os = "linux", test))]
mod heap;
#[cfg(target_os = "windows")]
mod win_alloc;

fn main() {
    restore_sigpipe();
    // Run the driver on a thread with an explicit stack reservation:
    // the parser bounds nesting with a diagnostic, but a debug build
    // would overflow the platform-default stack before reaching the
    // bound.
    let spawn = |stack: usize| {
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn(move || {
                cli::STACK_GRANTED.store(stack, std::sync::atomic::Ordering::Relaxed);
                badc::set_worker_stack(stack);
                badc::fit_expr_depth_to_stack(stack);
                #[cfg(feature = "zig")]
                badc::zig::fit_comptime_depth_to_stack(stack);
                cli::run()
            })
    };
    let driver = (cli::DRIVER_STACKS.iter())
        .find_map(|&stack| spawn(stack).ok())
        .expect("spawn driver thread");
    if let Err(e) = driver.join() {
        std::panic::resume_unwind(e);
    }
    if let Some(exec) = cli::handed_off() {
        exec();
    }
    cli::stats::report_allocations();
}

/// A write to a closed pipe ends the process by `SIGPIPE`, as it ends a C
/// program; the Rust runtime ignores the signal before `main`, which turns
/// each such write into an error.
#[cfg(unix)]
fn restore_sigpipe() {
    unsafe extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }
    const SIGPIPE: i32 = 13;
    const SIG_DFL: usize = 0;
    // SAFETY: installs the default disposition before any thread starts.
    unsafe {
        signal(SIGPIPE, SIG_DFL);
    }
}

#[cfg(not(unix))]
fn restore_sigpipe() {}
