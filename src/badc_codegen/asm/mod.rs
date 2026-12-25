//! The target-neutral assembler. Assembler source -- a `.s` unit, a
//! file-scope `asm` block, or an extended inline-asm template -- is
//! preprocessed here, parsed into section items, laid out, and
//! materialized into section bytes plus relocations. The per-target
//! mnemonic parsers and encoders live under `codegen/x86_64` and
//! `codegen/aarch64` and consume these types.
//!
//! The submodules are an internal split; the module re-exports their
//! surface, so callers name `crate::badc_codegen::asm::<item>` throughout.

mod align;
mod constraint;
mod directive;
mod expr;
mod layout;
mod macros;
mod operand;
mod section;
mod sink;
mod source;
mod template;
mod text;
mod unit;

pub use unit::AsmUnit;
pub use unit::{AssemblerOptions, assemble};

#[cfg(test)]
mod tests;

pub use align::*;
pub use constraint::*;
pub(crate) use directive::*;
pub(crate) use expr::*;
pub(crate) use macros::*;

/// The error a build without the `inline-asm` feature gives an `asm`
/// statement.
pub const NO_INLINE_ASM: &str =
    "this build of badc has no inline assembler (the `inline-asm` feature)";

/// The error a build without the `assembler` feature gives file-scope
/// `asm` and assembly source.
pub(crate) const NO_ASSEMBLER: &str =
    "this build of badc has no assembler (the `assembler` feature)";
pub(crate) use layout::*;
pub use operand::*;
pub use section::*;
pub(crate) use sink::*;
pub(crate) use source::*;
pub use template::*;
pub use text::*;

/// The text of file-scope assembly as [`crate::badc_codegen::program::Program`]
/// keeps it, prepared by `prepare_file_asm_text`.
pub fn file_asm_text(text: &str, comments: AsmComments) -> alloc::string::String {
    prepare_file_asm_text(text, comments).text
}
