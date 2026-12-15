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

/// One comparison supplies CF to the only select reading it. Adding
/// CF uses adc r,0. Adding its complement uses sbb r,-1.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CarryIncrement {
    pub base: ValueId,
    pub on_set: bool,
    pub threshold: i64,
}

pub(super) fn carry_increment(
    func: &FunctionSsa,
    counts: &mut [u32],
    places: &[super::Place],
    sel: ValueId,
) -> Option<CarryIncrement> {
    let Inst::Select {
        cond,
        a,
        b,
        kind: LoadKind::I64,
    } = func.insts[sel as usize]
    else {
        return None;
    };
    let Inst::BinopI { op, rhs_imm, .. } = func.insts[cond as usize] else {
        return None;
    };
    let (less, next) = match op {
        BinOp::Ult => (true, false),
        BinOp::Uge => (false, false),
        BinOp::Ule => (true, true),
        BinOp::Ugt => (false, true),
        _ => return None,
    };
    let threshold = if !next {
        rhs_imm
    } else if crate::c5::codegen::passes::narrow::is_cmp32(&func.cmp32, cond) {
        (rhs_imm as u32).checked_add(1)? as i32 as i64
    } else {
        // Keep sign-extended imm32 encodability, including folded loads.
        let t = (rhs_imm as u64).checked_add(1)? as i64;
        i32::try_from(t).ok()?;
        t
    };
    for (inc, base) in [(a, b), (b, a)] {
        if counts[inc as usize] == 1
            && counts[base as usize] >= 2
            && places[base as usize] == places[sel as usize]
            && matches!(places[sel as usize], super::Place::IntReg(_))
            && matches!(func.insts[inc as usize], Inst::BinopI {
                op: BinOp::Add, lhs, rhs_imm: 1
            } if lhs == base)
        {
            counts[inc as usize] = 0;
            counts[base as usize] -= 1;
            return Some(CarryIncrement {
                base,
                on_set: less == (inc == a),
                threshold,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::Place;
    use super::*;

    #[test]
    fn carry_thresholds_and_reversed_arms() {
        for word in [false, true] {
            for reversed in [false, true] {
                for op in [BinOp::Ult, BinOp::Ule, BinOp::Ugt, BinOp::Uge] {
                    for k in [0, 1, 0x7fffffff, 0xffff_fffe, 0xffff_ffff, -1] {
                        let (a, b) = if reversed { (0, 1) } else { (1, 0) };
                        let f = FunctionSsa {
                            insts: alloc::vec![
                                Inst::Imm(17),
                                Inst::BinopI {
                                    op: BinOp::Add,
                                    lhs: 0,
                                    rhs_imm: 1
                                },
                                Inst::BinopI {
                                    op,
                                    lhs: 0,
                                    rhs_imm: k
                                },
                                Inst::Select {
                                    cond: 2,
                                    a,
                                    b,
                                    kind: LoadKind::I64
                                }
                            ]
                            .into(),
                            cmp32: alloc::vec![false, false, word, false].into(),
                            ..Default::default()
                        };
                        let mut counts = [3, 1, 1, 1];
                        let fold = carry_increment(&f, &mut counts, &[Place::IntReg(1); 4], 3);
                        let bits = |x: i64| if word { x as u32 as u64 } else { x as u64 };
                        let Some(fold) = fold else {
                            assert!(matches!(op, BinOp::Ugt | BinOp::Ule));
                            assert!(bits(k) == bits(-1) || !word && i32::try_from(k + 1).is_err());
                            continue;
                        };
                        assert_eq!(counts, [2, 0, 1, 1]);
                        for x in [0, k - 1, k, k + 1, -1].map(bits) {
                            let take = match op {
                                BinOp::Ult => x < bits(k),
                                BinOp::Ule => x <= bits(k),
                                BinOp::Ugt => x > bits(k),
                                _ => x >= bits(k),
                            };
                            assert_eq!((x < bits(fold.threshold)) == fold.on_set, take != reversed);
                        }
                    }
                }
            }
        }
    }
}
