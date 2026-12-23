//! Structured diagnostics: one identity per diagnostic, one place that
//! decides its severity, and one place that prints it.
//!
//! A site reports through a [`Sink`], which resolves the level from the
//! catalog default, then the command line ([`Config`]), then the
//! diagnostic pragmas in effect at the source position ([`Control`]).
//! Whatever survives is a [`Diagnostic`], printed by [`Diagnostic::render`].
//!
//! The catalog carries the driver rows. The preprocessor, front end,
//! assembler, object writer and linker rows arrive with the sites that
//! emit them; `pedantic` has no driver row, since no command-line
//! diagnostic is about ISO C conformance, and fills in with them.

mod catalog;
mod code;
mod control;
mod foreign;
mod foreign_names;
mod message;
mod print;
mod sink;

#[cfg(test)]
mod tests;

pub use catalog::{Row, rows};
pub use code::{Class, Code, Groups, Level, Status};
pub(crate) const UNKNOWN_PRAGMA: Code = Code::new(1004);
pub use control::{Config, Control, Selector, WarningOption};
pub use foreign::defined_elsewhere;
#[cfg(feature = "zig")]
pub(crate) use foreign::{foreign_warning_slot, foreign_warning_slot_of};
pub use message::{Columns, Diagnostic, Loc, Note};
pub use print::{RESET, Severity, explain, list_catalog};
pub use sink::Sink;

/// Where a diagnostic reports: a line of the lexer's file and, when the
/// parser recorded it, the unit offset of the construct's first token, at
/// which the diagnostic pragmas resolve (C99 6.10.9); else they resolve at
/// the line's start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Site {
    pub line: usize,
    pub offset: Option<u32>,
}

impl Site {
    pub(crate) fn line(line: usize) -> Self {
        Site { line, offset: None }
    }
}
