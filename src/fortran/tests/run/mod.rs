//! Programs compiled and run in the VM and the JIT at -O0 and -O.

use super::*;

mod arrays;
mod characters;
mod control;
mod derived_types;
mod entry;
mod fold;
mod frame_slots;
mod intrinsics;
mod io;
mod legacy;
mod modules;
mod pointers;
mod procedures;
