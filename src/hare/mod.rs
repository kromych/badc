//! Hare language frontend targeting badc's SSA middle end and native backends.

pub mod ast;
pub mod error;
pub mod lex;
pub mod parse;
pub mod token;

pub use error::{ErrorKind, HareError, HareResult, Loc};
