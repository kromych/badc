//! aarch64 backend: the instruction encoder (`encode`) and the SSA-to-machine
//! lowering (`emit`). The encoder's public surface is re-exported so callers
//! reference it as `aarch64::<item>` regardless of the internal split.

pub mod asm;
mod binary128;
pub mod emit;
pub mod encode;
mod isa_a64_table;
pub mod patch;
mod sysreg_a64_table;
pub mod table;
pub mod text;

// Resolve the codegen-level paths the two large modules reference relative to
// their original location, now that they sit one level deeper.
pub(crate) use super::*;
pub use encode::*;
