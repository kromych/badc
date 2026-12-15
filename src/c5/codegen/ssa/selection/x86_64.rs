//! Integer condition encodings and inline assembly flag outputs.
use crate::c5::ir::{BinOp, FunctionSsa, Inst, LoadKind, ValueId};

/// An integer load whose zero test is a compare of its memory operand:
/// one access of the load's own width, which a volatile load, one split
/// under a proven alignment, a segment load and a widening index rule out.
pub(super) fn zero_testable_load(inst: &Inst) -> bool {
    let kind = match inst {
        Inst::Load {
            kind,
            volatile: false,
            align: 0,
            ..
        }
        | Inst::LoadLocal {
            kind,
            volatile: false,
            ..
        }
        | Inst::LoadIndexed {
            kind,
            index_ext: crate::c5::ir::IndexExt::None,
            ..
        }
        | Inst::SegLoad {
            kind,
            volatile: false,
            ..
        } => *kind,
        _ => return false,
    };
    !matches!(
        kind,
        LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
    )
}

/// If `v` is an x86-64 `=@cc*` inline-asm flag output whose statement has no
/// non-value register store-backs that could clobber flags on exit, return its
/// condition-code nibble.
pub(crate) fn asm_flag_output_nibble(func: &FunctionSsa, v: ValueId) -> Option<u8> {
    use crate::c5::ir::AsmConstraint;
    let (site, op_idx) = match func.insts.get(v as usize)? {
        Inst::InlineAsm { asm, .. } => {
            let first = asm.operands.iter().position(|o| o.value && o.is_output)?;
            (v, first)
        }
        Inst::AsmOut { op, .. } => {
            let mut s = v.checked_sub(1)?;
            loop {
                match func.insts.get(s as usize)? {
                    Inst::InlineAsm { .. } => break (s, *op as usize),
                    Inst::AsmOut { .. } => s = s.checked_sub(1)?,
                    _ => return None,
                }
            }
        }
        _ => return None,
    };
    let Inst::InlineAsm { asm, .. } = func.insts.get(site as usize)? else {
        return None;
    };
    let AsmConstraint::Flags(nibble) = asm.operands.get(op_idx)?.constraint else {
        return None;
    };
    let has_mem_storeback = asm.operands.iter().any(|o| {
        o.is_output
            && !o.value
            && !matches!(
                o.constraint,
                AsmConstraint::Mem | AsmConstraint::MemBase | AsmConstraint::Bound(_)
            )
    });
    if has_mem_storeback {
        return None;
    }
    Some(nibble)
}

/// Whether x86-64 tests the fused mask `imm` with `bt`: its one bit is
/// out of every `test` immediate's reach.
pub(crate) fn x86_mask_takes_bt(imm: i64) -> bool {
    !(0..=u32::MAX as i64).contains(&imm) && i32::try_from(imm).is_err()
}

/// The flag source whose condition can feed a branch or select.
pub(crate) enum Condition {
    Compare(BinOp),
    Mask { carry: bool },
    Zero,
    Asm(u8),
}

/// A memory comparison reads the original load width. A consumer testing
/// just the low word cannot use the flags from a full quadword test.
pub(crate) fn condition(func: &FunctionSsa, v: ValueId, low_word: bool) -> Option<Condition> {
    let inst = func.insts.get(v as usize)?;
    match *inst {
        Inst::BinopI {
            op: BinOp::And,
            rhs_imm,
            ..
        } if super::branch_mask_fuses(rhs_imm, low_word, true) => Some(Condition::Mask {
            carry: x86_mask_takes_bt(rhs_imm),
        }),
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } if crate::c5::ir::is_comparison_op(op) => {
            Some(Condition::Compare(op))
        }
        Inst::InlineAsm { .. } | Inst::AsmOut { .. } => {
            asm_flag_output_nibble(func, v).map(Condition::Asm)
        }
        Inst::Load { kind, .. }
        | Inst::LoadLocal { kind, .. }
        | Inst::LoadIndexed { kind, .. }
        | Inst::SegLoad { kind, .. }
            if !(low_word && kind == LoadKind::I64) && zero_testable_load(inst) =>
        {
            Some(Condition::Zero)
        }
        _ => None,
    }
}
