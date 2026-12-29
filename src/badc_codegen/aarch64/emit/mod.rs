//! AArch64 native emit over the SSA and allocator output. A shape it
//! cannot lower is an `Unsupported` the caller turns into a compile
//! error.
//!
//! Frame layout, top to bottom, growing down from the caller's sp:
//!
//! ```text
//!   incoming stack arguments      [fp + 16 + off]
//!   register save area            (host variadic callee, above the record)
//!   saved fp, saved lr            [fp +  0]
//!   top save block                [fp - saves_top ..]         (Windows, unfolded)
//!   canary                        [fp + canary_slot_off()]    (protected frames)
//!   locals area                   [fp - locals_bytes .. fp - locals_shift()]
//!   parameter cells               [fp + param_cells_off ..]
//!   allocator spill slots         ...
//!   inline-asm scratch            [fp + asm_scratch_off ..]
//!   over-aligned region           [fp + align_region_off ..]  (16-mode only)
//!   saved callee-saved GPRs       (no top save block)
//!   saved callee-saved FP regs    (no top save block)
//!   outgoing argument area        [sp .. sp + outgoing_bytes]
//! ```
//!
//! `Place::Spill(N)` is 8-byte slot N of the allocator spill region, at
//! `fp - frame.alloc_spill_base - (N+1)*8`; a 128-bit spill also takes N+1.

#![allow(clippy::too_many_arguments)]

use super::super::ir::{
    BinOp, BitCountOp, BlockId, FunctionSsa, IndexExt, Inst, LoadKind, StoreKind, Terminator,
    VecBits,
};
use super::encode::{
    BranchKind, Cond, Fixup, Insn, JB_D8_OFF, JB_PC_OFF, JB_SP_OFF, JB_X19_OFF, JB_X29_OFF,
    PltCallFixup, Reg, emit, emit_add_sp_imm, emit_mov_reg, emit_setjmp_aarch64, emit_sub_sp_imm,
    enc_add_imm, enc_add_reg, enc_adr, enc_adrp, enc_and_reg, enc_asrv, enc_b, enc_b_cond, enc_bl,
    enc_blr, enc_br, enc_cas, enc_cbnz, enc_cbz, enc_cinc, enc_cmp_reg, enc_cset, enc_eor_reg,
    enc_fadd_d, enc_fcmp_d, enc_fcmp_s, enc_fcvt_d_s, enc_fcvt_s_d, enc_fcvtzs_x_d, enc_fcvtzs_x_s,
    enc_fcvtzu_x_d, enc_fcvtzu_x_s, enc_fdiv_d, enc_fmov_d_to_x, enc_fmov_w_to_s, enc_fmov_x_to_d,
    enc_fmul_d, enc_fneg_d, enc_fsub_d, enc_ldapr, enc_ldp_d_off, enc_ldp_d_post, enc_ldp_off,
    enc_ldp_post, enc_ldp_unit_off, enc_ldp_unit_post, enc_ldr_d_imm, enc_ldr_d_post, enc_ldr_imm,
    enc_ldr_post, enc_ldr_reg_lsl3, enc_ldr_w_post, enc_ldr32_imm, enc_ldrb_imm, enc_ldrh_imm,
    enc_ldrsw_imm, enc_ldrsw_reg_lsl2, enc_lse, enc_lslv, enc_lsrv, enc_movz, enc_msub, enc_mul,
    enc_mvn, enc_neg, enc_orr_reg, enc_ret, enc_scvtf_d_x, enc_scvtf_s_x, enc_sdiv, enc_stp_d_off,
    enc_stp_d_pre, enc_stp_off, enc_stp_pre, enc_stp_unit_off, enc_stp_unit_post, enc_str_d_imm,
    enc_str_d_pre, enc_str_imm, enc_str_pre, enc_str_w_post, enc_str32_imm, enc_strb_imm,
    enc_strh_imm, enc_sub_imm, enc_sub_reg, enc_subs_imm, enc_ucvtf_d_x, enc_ucvtf_s_x, enc_udiv,
    load_imm64, patch,
};
use super::ssa::code_buf::{CodeBuf, SpillWidth};
use super::ssa::emit_common::{
    Emit, MAX_UNPROBED_STACK_STEP, PlaceMove, STACK_PROBE_PAGE, STACK_PROBE_UNROLL_MAX,
    Unsupported, param_entry_ext, place_same_loc,
};
use super::ssa::reg_alloc::{Allocation, ArgSet, Place};
use super::{AddrPart, DataFixup};
use crate::badc_codegen::fixups::LiteralUse;
use crate::badc_codegen::target::Target;
use alloc::vec::Vec;

use super::*;

mod arith;
mod call;
mod early_exit;
mod frame;
mod function;
mod inline_asm;
mod inst;
mod intrinsic;
mod mem;
mod simd;
mod sve;
mod sve_rows;
#[cfg(test)]
mod tests;

use arith::*;
use call::*;
use early_exit::*;
use frame::*;
use function::*;
use inline_asm::*;
use inst::*;
use intrinsic::*;
use mem::*;
use simd::*;

pub(crate) use arith::{
    binop_imm_materializes, branch_fuses, cmp_imm_value, cmp_imm12, compare_fuses,
    supports_word_output,
};
pub(crate) use frame::{
    Frame, asm_site_bound_values, asm_site_write_masks, asm_staged_hints, frame_pointer_free,
};
pub(crate) use function::emit_function;
pub(super) use inline_asm::a64_align_asm_stream;
pub use inline_asm::{AsmOperands, encode_a64_file_asm_section_code};
pub(super) use mem::{
    borrow_regs, bound_base, emit_agg_load_int, emit_mem, emit_reg_disp, enc_store_unit,
    object_base,
};

/// A form outside the implemented subset, named by `reason`.
fn unsupported(reason: impl Into<alloc::borrow::Cow<'static, str>>) -> Unsupported {
    let reason = reason.into();
    super::ssa::emit_common::trace_bail("aarch64", &reason);
    Unsupported::new(reason)
}

/// [`unsupported`] as an emit result.
fn fail<T>(reason: impl Into<alloc::borrow::Cow<'static, str>>) -> Emit<T> {
    Err(unsupported(reason))
}

/// [`unsupported`], traced with the value and place that produced it.
fn bail(reason: &'static str, value: u32, place: Place) -> Unsupported {
    #[cfg(feature = "codegen_test")]
    if std::env::var("BADC_DUMP_SSA").is_ok() {
        eprintln!(
            "ssa emit aarch64: bailed -- {reason} v{value} place={:?}",
            place
        );
    }
    let _ = (value, place);
    Unsupported::new(reason)
}

/// The allocator's location for `v`; `Place::None` for a value it never
/// placed.
pub(super) fn place_of(alloc: &Allocation, v: u32) -> Place {
    alloc.places.get(v as usize).copied().unwrap_or(Place::None)
}
