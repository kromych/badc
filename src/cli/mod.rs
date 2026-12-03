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
#[cfg(feature = "c3c")]
mod c3_project;
#[cfg(feature = "c3c")]
mod c3c;
mod compile;
mod deps;
mod diag;
mod driver;
mod dump;
mod inputs;
mod native_link;
mod objects;
mod options;
mod output;
mod paths;
mod preprocess;
mod script_link;
pub(crate) mod stats;
mod usage;
mod vm;

pub(crate) use compile::{DRIVER_STACKS, STACK_GRANTED};
pub(crate) use driver::run;
