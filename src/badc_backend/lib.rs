//! Object formats, debug information, linking and execution of badc SSA.

// Cargo forces a lib test target with --all-targets even with lib.test=false.
// The badc test harness includes these modules directly so their white-box
// tests can compile source programs without a dependency on a frontend here.
#![cfg(not(test))]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(not(feature = "full"), allow(dead_code))]
#![allow(clippy::doc_lazy_continuation, clippy::doc_overindented_list_items)]

extern crate alloc;

pub use ::badc_codegen::{badc_codegen, hash, math};

#[path = "mod.rs"]
pub mod badc_backend;
