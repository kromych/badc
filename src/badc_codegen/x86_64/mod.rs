//! x86_64 backend: the instruction encoder (`encode`) and the SSA-to-machine
//! lowering (`emit`). The encoder's public surface is re-exported so callers
//! reference it as `x86_64::<item>` regardless of the internal split.

pub(crate) mod asm;
pub(crate) mod emit;
pub(crate) mod encode;
pub(crate) mod evex;
pub(crate) mod intel;
pub(crate) mod isa_x86_evex_table;
pub(crate) mod isa_x86_simd_table;
mod isa_x86_table;
pub(crate) mod prefix_pad;
pub(crate) mod simd;
pub(crate) mod table;
pub(crate) mod text;
pub(crate) mod x87;
pub(crate) mod x87_routines;

// Resolve the codegen-level paths the two large modules reference relative to
// their original location, now that they sit one level deeper.
pub(crate) use super::*;
pub(crate) use encode::*;
