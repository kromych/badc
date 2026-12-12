//! The operand rules Zig's inline assembly shares with the C frontend.

use alloc::format;
use alloc::string::String;

use crate::c5::Target;
use crate::c5::asm::{AsmOperandType, asm_constraint_error, parse_asm_constraint};
use crate::c5::ir::AsmConstraint;

use super::types::{TypeId, TypeKind, TypeTable};

/// The class of constraint `cstr`: LLVM's `{reg}` names a general register,
/// x86 `v` any SSE register, and the GCC letters take the C operand rules.
pub(crate) fn constraint_class(
    target: Target,
    cstr: &str,
    is_output: bool,
    n_outputs: usize,
) -> Result<AsmConstraint, String> {
    let body = cstr.trim().trim_start_matches(['=', '+', '&', '%']);
    if let Some(reg) = body.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
        return match crate::c5::codegen::clobber_registers(target, reg.trim()) {
            Some((gpr, _)) if gpr.count_ones() == 1 => {
                Ok(AsmConstraint::Fixed(gpr.trailing_zeros() as u8))
            }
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

/// What the C operand rules read of an operand of type `ty`.
pub(crate) fn operand_type(types: &TypeTable, ty: TypeId) -> AsmOperandType {
    AsmOperandType {
        size: types.size_of(ty),
        floating: types.is_float(ty),
        scalar: !types.is_aggregate(ty),
        vector: matches!(types.get(ty), TypeKind::Vector(_)),
    }
}
