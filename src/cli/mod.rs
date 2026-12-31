//! The `badc` command-line driver: argument parsing, the output
//! modes, and the diagnostics they print.

/// `print!` for the driver's standard output ([`output::write_stdout`]).
macro_rules! out {
    ($($t:tt)*) => {
        $crate::cli::output::write_stdout(format_args!($($t)*))
    };
}

/// `println!` for the driver's standard output ([`output::write_stdout`]).
macro_rules! outln {
    () => {
        out!("\n")
    };
    ($($t:tt)*) => {
        $crate::cli::output::write_stdout(format_args!("{}\n", format_args!($($t)*)))
    };
}

mod ar;
mod args;
#[cfg(feature = "c3")]
mod c3;
#[cfg(feature = "c3")]
mod c3_project;
mod cache;
mod compile;
mod deps;
mod diag;
mod driver;
mod dump;
#[cfg(feature = "fortran")]
mod fortran;
#[cfg(feature = "hare")]
mod hare;
#[cfg(feature = "hare")]
mod hare_build;
mod inputs;
mod jit_link;
#[cfg(feature = "modula2")]
mod m2;
mod m2_paths;
mod native_link;
mod objects;
mod options;
mod output;
mod paths;
mod preprocess;
#[cfg(any(
    feature = "modula2",
    feature = "c3",
    feature = "zig",
    feature = "fortran"
))]
mod programs;
mod rsp;
mod runtime_sets;
#[cfg(feature = "rust")]
mod rust;
#[cfg(feature = "rust")]
mod rust_crates;
#[cfg(feature = "rust")]
mod rust_externs;
#[cfg(feature = "rust")]
mod rust_library;
#[cfg(feature = "rust")]
mod rust_macros;
#[cfg(feature = "rust")]
mod rust_records;
mod script_link;
pub(crate) mod stats;
mod usage;
mod vm;
#[cfg(feature = "zig")]
mod zig;

pub(crate) use compile::{DRIVER_STACKS, STACK_GRANTED};
pub(crate) use driver::run;

/// A program the driver leaves to the process's initial thread, which runs
/// it once the driver's thread has ended, as an image's `main` runs.
pub(crate) type Exec = Box<dyn FnOnce() -> ! + Send>;

static EXEC: std::sync::Mutex<Option<Exec>> = std::sync::Mutex::new(None);

/// Leave `exec` to the initial thread; the driver returns after it.
fn hand_off(exec: Exec) {
    *EXEC.lock().unwrap_or_else(|e| e.into_inner()) = Some(exec);
}

/// Whether the driver left a program to the initial thread.
#[cfg(feature = "hare")]
fn exec_pending() -> bool {
    EXEC.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// The program the driver left, taken once its thread has ended.
pub(crate) fn handed_off() -> Option<Exec> {
    EXEC.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// `--jit`: `program` loaded to own the process, for the initial thread to
/// run with `args` as its argument vector.
fn jit_exec(
    program: &badc::Program,
    args: &[String],
    options: badc::NativeOptions,
    sources: &badc::OnDemandSources,
    report: &mut dyn FnMut(&badc::diag::Diagnostic),
) -> Exec {
    match badc::jit_load_process(program, options, sources, report) {
        Ok(process) => {
            let args = args.to_vec();
            Box::new(move || process.exec(&args))
        }
        Err(e) => {
            diag::eprint_diagnostic(e);
            std::process::exit(1);
        }
    }
}
