//! Programs compiled and run in the VM and the JIT at -O0 and -O.

use super::*;

// Execution-only suites need the Fortran runtime. Keep the suites with
// independent lowering checks available without the linker.
#[cfg(feature = "linker")]
mod arrays;
#[cfg(feature = "linker")]
mod characters;
#[cfg(feature = "linker")]
mod control;
#[cfg(feature = "linker")]
mod derived_types;
mod dummies;
#[cfg(feature = "linker")]
mod elementwise;
mod entry;
#[cfg(feature = "linker")]
mod fold;
mod frame_slots;
#[cfg(feature = "linker")]
mod intrinsics;
mod io;
#[cfg(feature = "linker")]
mod legacy;
#[cfg(feature = "linker")]
mod modules;
#[cfg(feature = "linker")]
mod pointers;
#[cfg(feature = "linker")]
mod procedures;
