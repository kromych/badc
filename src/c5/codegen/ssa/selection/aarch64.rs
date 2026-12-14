//! ARM64 in-place forms. Discover the live SSA edge before any operand
//! discounts and validate the assigned registers once for emission.
use super::super::reg_alloc::{Allocation, Place};
use crate::c5::ir::{BinOp, FunctionSsa, IndexExt, Inst, LoadKind, ValueId};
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

#[derive(Default, Clone, Debug)]
pub(crate) struct Candidates {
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
                if let Inst::BinopI {
                    op: BinOp::And,
                    lhs,
                    rhs_imm: 0xffff_ffff,
                } = *inst
                    && lhs < id
                    && block.inst_range.contains(&lhs)
                    && counts[lhs as usize] == 1
                    && crate::c5::codegen::aarch64::emit::supports_word_output(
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
        forms.masks.sort_unstable_by_key(|row| row.0);
        forms.indices.sort_unstable_by_key(|row| row.0);
        forms
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Forms {
    indices: Vec<(ValueId, ValueId, IndexExt, u8)>,
    masks: Vec<(ValueId, ValueId)>,
}
impl Forms {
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
    use crate::c5::codegen::ssa::{
        FixedRegs, Target, operands::compute_use_counts, reg_alloc::allocate,
    };
    use crate::c5::ir::{Block, Terminator};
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
        let mut a = allocate(&f, Target::LinuxAarch64, FixedRegs::NONE);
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
        let mut a = allocate(&f, Target::LinuxAarch64, FixedRegs::NONE);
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
