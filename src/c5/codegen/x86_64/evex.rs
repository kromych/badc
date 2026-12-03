//! The AVX-512 register file's bounds; the instructions are the generated
//! EVEX catalog's, encoded by [`super::simd`].

use super::asm::{XMM_BASE, YMM_BASE, ZMM_BASE};

/// Whether a register number names something only EVEX encodes: a zmm or a
/// vector register above 15.
pub(crate) fn reg_needs_evex(reg: u8) -> bool {
    (XMM_BASE + 16..XMM_BASE + 32).contains(&reg)
        || (YMM_BASE + 16..YMM_BASE + 32).contains(&reg)
        || (ZMM_BASE..ZMM_BASE + 32).contains(&reg)
}

#[cfg(test)]
mod tests;
