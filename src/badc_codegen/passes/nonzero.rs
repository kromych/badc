//! The end of the facts that [`Inst::NonZero`] states: each reader takes the
//! value itself. The folds have read the facts by then, and the passes over
//! memory, loops and registers need not look through them.

use crate::badc_codegen::ir::{FunctionSsa, Inst, ValueId};
use alloc::vec::Vec;

pub(crate) fn states_one(func: &FunctionSsa) -> bool {
    (func.insts.iter()).any(|i| matches!(i, Inst::NonZero(_)))
}

pub(crate) fn drop_facts(func: &mut FunctionSsa) {
    if !states_one(func) {
        return;
    }
    let n = func.insts.len();
    let value = |mut v: ValueId| {
        // Code nothing reaches may hold a cycle.
        for _ in 0..n {
            match func.insts.get(v as usize) {
                Some(&Inst::NonZero(of)) => v = of,
                _ => break,
            }
        }
        v
    };
    let values: Vec<ValueId> = (0..n as ValueId).map(value).collect();
    func.map_operands(|v| values.get(v as usize).copied().unwrap_or(v));
    for v in 0..n {
        if matches!(func.insts[v], Inst::NonZero(_)) {
            func.blank(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, LoadKind, Terminator};

    #[test]
    fn readers_and_terminators_take_the_value() {
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let load = Inst::Load {
            addr: 2,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let mut f = FunctionSsa {
            insts: alloc::vec![param, Inst::NonZero(0), Inst::NonZero(1), load].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..4,
                terminator: Terminator::Return(Some(2)),
            }]
            .into(),
            ..Default::default()
        };
        drop_facts(&mut f);
        assert!(!states_one(&f));
        assert!(matches!(f.insts[3], Inst::Load { addr: 0, .. }));
        assert_eq!(f.blocks[0].terminator, Terminator::Return(Some(0)));
    }
}
