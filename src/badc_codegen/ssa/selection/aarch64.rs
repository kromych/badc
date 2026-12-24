//! ARM64 in-place forms. Discover the live SSA edge before any operand
//! discounts and validate the assigned registers once for emission.
use super::super::reg_alloc::{Allocation, Place};
use crate::badc_codegen::ir::{BinOp, FunctionSsa, IndexExt, Inst, LoadKind, ValueId};
use alloc::vec::Vec;

/// The operands and scale of an ADD with an encodable index shift.
pub(crate) fn index_sum(inst: &Inst) -> Option<(u32, u32, u32)> {
    match *inst {
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } => Some((lhs, rhs, 0)),
        Inst::ShiftOp {
            op: BinOp::Add,
            lhs,
            rhs,
            shift: BinOp::Shl,
            amount: k @ 0..=4,
        } => Some((lhs, rhs, u32::from(k))),
        _ => None,
    }
}

fn extension(inst: &Inst) -> Option<(ValueId, IndexExt)> {
    let (src, ext) = match *inst {
        Inst::BinopI {
            op: BinOp::And,
            lhs,
            rhs_imm: 0xffff_ffff,
        } => (lhs, IndexExt::Uxtw),
        Inst::Extend {
            value,
            kind: LoadKind::I32,
            ..
        } => (value, IndexExt::Sxtw),
        _ => return None,
    };
    Some((src, ext))
}

#[derive(Clone, Copy, Debug)]
struct Index {
    source: ValueId,
    ext: IndexExt,
    producer: ValueId,
    sum: ValueId,
}

/// A cheap proof that the value reaching a logical right shift has a
/// clear upper word. Keep range analysis lazy in the emitter.
pub(crate) fn unsigned_word(inst: &Inst) -> bool {
    match *inst {
        Inst::Load { kind, .. } | Inst::LoadLocal { kind, .. } | Inst::LoadIndexed { kind, .. } => {
            matches!(kind, LoadKind::U8 | LoadKind::U16 | LoadKind::U32)
        }
        Inst::BinopI {
            op: BinOp::And,
            rhs_imm: 0..=0xffff_ffff,
            ..
        } => true,
        _ => false,
    }
}

#[derive(Debug, Clone, Copy)]
struct Insert {
    mask: ValueId,
    shift: ValueId,
    join: ValueId,
    left: u8,
    right: u8,
}

/// In the low word of ((x & mask) << left) | (y >> right), the
/// right-hand field replaces exactly the zeros below the left-hand
/// field. Non-overlap also permits XOR and ADD. Shift x at the AND
/// and use BFXIL at the join, keeping the same live intervals.
fn insert(func: &FunctionSsa, counts: &[u32], start: ValueId, join: ValueId) -> Option<Insert> {
    let Inst::ShiftOp {
        op: BinOp::Or | BinOp::Xor | BinOp::Add,
        lhs: shift,
        rhs,
        shift: BinOp::Shru,
        amount: right @ 1..=31,
    } = func.insts[join as usize]
    else {
        return None;
    };
    if !(start..join).contains(&shift) || counts[shift as usize] != 1 {
        return None;
    }
    let Inst::BinopI {
        op: BinOp::Shl,
        lhs: mask,
        rhs_imm: left @ 1..=31,
    } = func.insts[shift as usize]
    else {
        return None;
    };
    if !(start..shift).contains(&mask) || counts[mask as usize] != 1 {
        return None;
    }
    let Inst::BinopI {
        op: BinOp::And,
        rhs_imm,
        ..
    } = func.insts[mask as usize]
    else {
        return None;
    };
    let left = left as u8;
    let clear = 32u8.checked_sub(right + left)?;
    if rhs_imm as u32 != u32::MAX << clear || !unsigned_word(&func.insts[rhs as usize]) {
        return None;
    }
    Some(Insert {
        mask,
        shift,
        join,
        left,
        right,
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum InsertStep {
    Shift(u8),
    Skip,
    Insert(u8),
}

#[derive(Default, Clone, Debug)]
pub(crate) struct Candidates {
    inserts: Vec<Insert>,
    indices: Vec<Index>,
    masks: Vec<(ValueId, ValueId)>,
}
impl Candidates {
    pub(crate) fn collect(func: &FunctionSsa, counts: &[u32]) -> Self {
        let mut out = Self::default();
        for block in &func.blocks {
            for id in block.inst_range.clone() {
                let i = id as usize;
                if counts[i] == 0 {
                    continue;
                }
                let inst = &func.insts[i];
                if let Some(candidate) = insert(func, counts, block.inst_range.start, id) {
                    out.inserts.push(candidate);
                }
                if let Inst::BinopI {
                    op: BinOp::And,
                    lhs,
                    rhs_imm: 0xffff_ffff,
                } = *inst
                    && lhs < id
                    && block.inst_range.contains(&lhs)
                    && counts[lhs as usize] == 1
                    && crate::badc_codegen::aarch64::emit::supports_word_output(
                        &func.insts[lhs as usize],
                    )
                {
                    out.masks.push((lhs, id));
                }
                if let Some((_, producer, _)) = index_sum(inst)
                    && producer < id
                    && block.inst_range.contains(&producer)
                    && counts[producer as usize] == 1
                    && let Some((source, ext)) = extension(&func.insts[producer as usize])
                {
                    out.indices.push(Index {
                        source,
                        ext,
                        producer,
                        sum: id,
                    });
                }
            }
        }
        out
    }

    pub(crate) fn resolve(&self, alloc: &Allocation, high: &[bool]) -> Forms {
        let mut forms = Forms::default();
        for &Index {
            source,
            ext,
            producer,
            sum,
        } in &self.indices
        {
            let v = producer as usize;
            let Place::IntReg(reg) = alloc.places[v] else {
                continue;
            };
            if alloc.places.get(source as usize) == Some(&Place::IntReg(reg))
                && alloc.use_counts[v] == 1
                && alloc.use_counts[sum as usize] != 0
                && high[sum as usize]
                && !alloc.selection.branch_fused[sum as usize]
                && !alloc.selection.bit_not.contains_key(&sum)
            {
                forms.indices.push((producer, sum, ext, reg));
            }
        }
        for &(producer, mask) in &self.masks {
            let v = producer as usize;
            let m = mask as usize;
            if !high[v]
                && alloc.use_counts[v] == 1
                && alloc.use_counts[m] != 0
                && matches!(alloc.places[v], Place::IntReg(_))
                && alloc.places[m] == alloc.places[v]
                && !alloc.selection.branch_fused[m]
                && !alloc.selection.bit_not.contains_key(&mask)
            {
                forms.masks.push((producer, mask));
            }
        }
        for &Insert {
            mask,
            shift,
            join,
            left,
            right,
        } in &self.inserts
        {
            let (m, s, j) = (mask as usize, shift as usize, join as usize);
            if !high[j]
                && alloc.use_counts[m] == 1
                && alloc.use_counts[s] == 1
                && alloc.use_counts[j] != 0
                && matches!(alloc.places[m], Place::IntReg(_))
                && alloc.places[m] == alloc.places[s]
                && alloc.places[s] == alloc.places[j]
                && !alloc.selection.branch_fused[m]
                && !alloc.selection.branch_fused[j]
                && !alloc.selection.bit_not.contains_key(&mask)
            {
                forms.inserts.extend([
                    (mask, InsertStep::Shift(left)),
                    (shift, InsertStep::Skip),
                    (join, InsertStep::Insert(right)),
                ]);
            }
        }
        forms.inserts.sort_unstable_by_key(|row| row.0);
        forms.masks.sort_unstable_by_key(|row| row.0);
        forms.indices.sort_unstable_by_key(|row| row.0);
        forms
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Forms {
    inserts: Vec<(ValueId, InsertStep)>,
    indices: Vec<(ValueId, ValueId, IndexExt, u8)>,
    masks: Vec<(ValueId, ValueId)>,
}
impl Forms {
    pub(crate) fn insert_step(&self, v: ValueId) -> Option<InsertStep> {
        let i = self.inserts.binary_search_by_key(&v, |row| row.0).ok()?;
        Some(self.inserts[i].1)
    }

    pub(crate) fn word_mask(&self, v: ValueId) -> Option<ValueId> {
        let i = self.masks.binary_search_by_key(&v, |row| row.0).ok()?;
        Some(self.masks[i].1)
    }

    pub(crate) fn index(&self, v: ValueId) -> Option<(ValueId, IndexExt, u8)> {
        let i = self.indices.binary_search_by_key(&v, |row| row.0).ok()?;
        let (_, sum, ext, reg) = self.indices[i];
        Some((sum, ext, reg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, Terminator};
    use crate::badc_codegen::ssa::{
        FixedRegs,
        operands::compute_use_counts,
        reg_alloc::{allocate, with_default_registers},
    };
    use crate::badc_codegen::target::Target;
    use alloc::vec;

    fn spaced(producer: Inst, user: Inst) -> FunctionSsa {
        let mut insts = vec![Inst::Imm(23), Inst::Imm(-1), producer];
        insts.resize(10, Inst::Undef);
        insts.push(user);
        FunctionSsa {
            insts: insts.into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..11,
                terminator: Terminator::Return(Some(10)),
            }]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn extended_index_follows_the_live_edge_and_requires_one_register() {
        let mut f = spaced(
            Inst::BinopI {
                op: BinOp::And,
                lhs: 1,
                rhs_imm: 0xffff_ffff,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 2,
            },
        );
        let mut a = with_default_registers(|| allocate(&f, Target::LinuxAarch64, FixedRegs::NONE));
        let mut high = vec![true; 11];
        let candidates = Candidates::collect(&f, &compute_use_counts(&f));
        a.places[1] = Place::IntReg(1);
        a.places[2] = Place::IntReg(1);
        assert_eq!(
            candidates.resolve(&a, &high).index(2),
            Some((10, IndexExt::Uxtw, 1))
        );
        high[10] = false;
        assert!(candidates.resolve(&a, &high).index(2).is_none());
        high[10] = true;
        a.places[1] = Place::IntReg(3);
        assert!(candidates.resolve(&a, &high).index(2).is_none());

        f.insts[9] = Inst::Neg(2);
        f.insts[10] = Inst::Binop {
            op: BinOp::Add,
            lhs: 9,
            rhs: 2,
        };
        assert!(
            Candidates::collect(&f, &compute_use_counts(&f))
                .indices
                .is_empty()
        );
    }

    #[test]
    fn bit_insert_requires_disjoint_fields_and_a_tied_destination() {
        let mut f = spaced(
            Inst::BinopI {
                op: BinOp::And,
                lhs: 0,
                rhs_imm: 0xffff_fffe,
            },
            Inst::ShiftOp {
                op: BinOp::Xor,
                lhs: 3,
                rhs: 4,
                shift: BinOp::Shru,
                amount: 13,
            },
        );
        f.insts[3] = Inst::BinopI {
            op: BinOp::Shl,
            lhs: 2,
            rhs_imm: 18,
        };
        f.insts[4] = Inst::BinopI {
            op: BinOp::And,
            lhs: 1,
            rhs_imm: 0xffff_ffff,
        };
        let mut a = with_default_registers(|| allocate(&f, Target::LinuxAarch64, FixedRegs::NONE));
        let mut high = vec![false; 11];
        let candidates = Candidates::collect(&f, &compute_use_counts(&f));
        for v in [2, 3, 10] {
            a.places[v] = Place::IntReg(3);
        }
        let forms = candidates.resolve(&a, &high);
        assert!(matches!(forms.insert_step(2), Some(InsertStep::Shift(18))));
        assert!(matches!(forms.insert_step(3), Some(InsertStep::Skip)));
        assert!(matches!(
            forms.insert_step(10),
            Some(InsertStep::Insert(13))
        ));
        high[10] = true;
        assert!(candidates.resolve(&a, &high).inserts.is_empty());
        high[10] = false;
        a.places[10] = Place::IntReg(4);
        assert!(candidates.resolve(&a, &high).inserts.is_empty());

        let rejected = |f: &FunctionSsa| {
            Candidates::collect(f, &compute_use_counts(f))
                .inserts
                .is_empty()
        };
        for mask in [0xffff_ffff, 0xffff_fffc] {
            f.insts[2] = Inst::BinopI {
                op: BinOp::And,
                lhs: 0,
                rhs_imm: mask,
            };
            assert!(rejected(&f));
        }
        f.insts[2] = Inst::BinopI {
            op: BinOp::And,
            lhs: 0,
            rhs_imm: 0xffff_fffe,
        };
        f.insts[4] = Inst::Imm(-1);
        assert!(rejected(&f));
        f.insts[4] = Inst::BinopI {
            op: BinOp::And,
            lhs: 2,
            rhs_imm: 0xffff_ffff,
        };
        assert!(rejected(&f));
    }

    #[test]
    fn word_mask_requires_a_low_only_producer_and_materialized_mask() {
        let f = spaced(
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
            Inst::BinopI {
                op: BinOp::And,
                lhs: 2,
                rhs_imm: 0xffff_ffff,
            },
        );
        let mut a = with_default_registers(|| allocate(&f, Target::LinuxAarch64, FixedRegs::NONE));
        let mut high = vec![false; 11];
        let candidates = Candidates::collect(&f, &compute_use_counts(&f));
        a.places[2] = Place::IntReg(3);
        a.places[10] = Place::IntReg(3);
        assert_eq!(candidates.resolve(&a, &high).word_mask(2), Some(10));
        high[2] = true;
        assert!(candidates.resolve(&a, &high).word_mask(2).is_none());
        high[2] = false;
        a.selection.branch_fused[10] = true;
        assert!(candidates.resolve(&a, &high).word_mask(2).is_none());
    }
}
