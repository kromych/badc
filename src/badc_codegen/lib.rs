//! Shared compiler infrastructure, independent of any particular frontend.

#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(not(feature = "full"), allow(dead_code))]
#![allow(clippy::doc_lazy_continuation, clippy::doc_overindented_list_items)]

extern crate alloc;

#[path = "mod.rs"]
pub mod badc_codegen;
pub mod hash;
pub mod math;

#[path = "../badc_backend/mod.rs"]
pub mod badc_backend;
