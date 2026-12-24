//! The operand rules Zig's inline assembly shares with the C frontend.

use alloc::format;
use alloc::string::String;

use crate::badc_codegen::Target;
use crate::badc_codegen::asm::{AsmOperandType, asm_constraint_error, parse_asm_constraint};
use crate::badc_codegen::ir::AsmConstraint;

use super::types::{TypeId, TypeKind, TypeTable};

/// The register LLVM's `{reg}` constraint names, as `(gpr, fpr)` masks.
fn named_register(target: Target, cstr: &str) -> Option<Option<(u32, u32)>> {
    let body = cstr.trim().trim_start_matches(['=', '+', '&', '%']);
    let reg = body.strip_prefix('{')?.strip_suffix('}')?;
    Some(crate::badc_codegen::clobber_registers(target, reg.trim()))
}

/// The class of constraint `cstr`: LLVM's `{reg}` names a general or a SIMD
/// register, x86 `v` any SSE register, and the GCC letters take the C
/// operand rules.
pub(crate) fn constraint_class(
    target: Target,
    cstr: &str,
    is_output: bool,
    n_outputs: usize,
) -> Result<AsmConstraint, String> {
    let body = cstr.trim().trim_start_matches(['=', '+', '&', '%']);
    if let Some(named) = named_register(target, cstr) {
        return match named {
            Some((gpr, 0)) if gpr.count_ones() == 1 => {
                Ok(AsmConstraint::Fixed(gpr.trailing_zeros() as u8))
            }
            Some((0, fpr)) if fpr.count_ones() == 1 => Ok(AsmConstraint::Fp),
            _ => Err(format!("inline asm: unsupported constraint `{cstr}`")),
        };
    }
    if body == "v" && !target.is_aarch64() {
        return Ok(AsmConstraint::Fp);
    }
    parse_asm_constraint(body, is_output, n_outputs, !target.is_aarch64())
        .map(|(c, _)| c)
        .ok_or_else(|| asm_constraint_error(body, is_output, n_outputs))
}

/// The SIMD registers an `Fp` operand of constraint `cstr` may take, as
/// [`crate::badc_codegen::ir::AsmOperand::fp_regs`] holds them.
pub(crate) fn fp_regs(target: Target, constraint: AsmConstraint, cstr: &str) -> u32 {
    match named_register(target, cstr) {
        Some(Some((0, fpr))) if constraint == AsmConstraint::Fp => fpr,
        _ => crate::badc_codegen::asm::asm_fp_regs(target, constraint, cstr),
    }
}

/// What the C operand rules read of an operand of type `ty`.
pub(crate) fn operand_type(types: &TypeTable, ty: TypeId) -> AsmOperandType {
    AsmOperandType {
        size: types.size_of(ty),
        floating: types.is_float(ty),
        scalar: !types.is_aggregate(ty),
        vector: matches!(types.get(ty), TypeKind::Vector(_)),
    }
}
