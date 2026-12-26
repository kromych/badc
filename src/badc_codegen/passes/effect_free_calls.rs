//! A call to a function of the unit that writes only its own frame, calls
//! nothing, runs no asm, touches nothing volatile or atomic, and has no loop
//! or trap is not evaluated when its result is unused (C11 5.1.2.3p4), and
//! the references its arguments made go with it.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::badc_codegen::ir::{FunctionSsa, Inst, Terminator};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::mem2reg::successors;

/// Delete the unused-result calls of `funcs` to its functions with no effect.
pub(crate) fn run(funcs: &mut [FunctionSsa], program: &Program) {
    let interposable: BTreeSet<usize> = (program.symbols.iter())
        .filter(|s| program.interposable_refs && s.is_interposable_definition())
        .map(|s| s.val as usize)
        .collect();
    let quiet: BTreeSet<usize> = (funcs.iter())
        .filter(|f| !f.is_weak && !f.is_naked && !interposable.contains(&f.ent_pc))
        .filter(|f| has_no_effect(f))
        .map(|f| f.ent_pc)
        .collect();
    if quiet.is_empty() {
        return;
    }
    let entry_of: BTreeMap<u32, usize> = (program.symbols.iter().enumerate())
        .filter(|(_, s)| s.defined_here && s.is_fun_entity() && !s.is_weak && !s.is_alias)
        .map(|(i, s)| (i as u32, s.val as usize))
        .collect();
    for func in funcs.iter_mut() {
        drop_calls(func, &quiet, &entry_of);
    }
}

/// Whether every path of `func` returns, writing only its own frame.
fn has_no_effect(func: &FunctionSsa) -> bool {
    if func.has_seh() || func.blocks.is_empty() {
        return false;
    }
    let rpo = super::layout::rpo_numbers(func);
    let own_frame = |addr| {
        let (base, _) = super::byteload::resolve_base_offset(func, addr, 0);
        matches!(func.insts.get(base as usize), Some(Inst::LocalAddr(_)))
    };
    func.blocks.iter().enumerate().all(|(b, block)| {
        let exits = matches!(
            block.terminator,
            Terminator::Jmp(_)
                | Terminator::Bz { .. }
                | Terminator::Bnz { .. }
                | Terminator::Return(_)
                | Terminator::JumpTable { .. }
        );
        // An edge against reverse postorder closes a loop.
        let forward = successors(
            &block.terminator,
            &func.computed_goto_targets,
            &func.jump_tables,
        )
        .into_iter()
        .all(|s| rpo[s as usize] > rpo[b]);
        exits
            && forward
            && block.inst_range.clone().all(|v| {
                let inst = &func.insts[v as usize];
                func.is_pure(inst)
                    || match *inst {
                        Inst::Phi { .. }
                        | Inst::ParamRef { .. }
                        | Inst::AllocaInit(0)
                        | Inst::LifetimeEnd(_)
                        | Inst::StoreLocal {
                            volatile: false, ..
                        } => true,
                        Inst::Store {
                            addr,
                            volatile: false,
                            ..
                        } => own_frame(addr),
                        _ => false,
                    }
            })
    })
}

/// Delete each call of `func` to a function of `quiet` whose result nothing
/// reads; a call naming its callee by symbol reaches that definition.
fn drop_calls(func: &mut FunctionSsa, quiet: &BTreeSet<usize>, entry_of: &BTreeMap<u32, usize>) {
    let named: BTreeMap<u32, u32> = func.extern_call_refs.iter().copied().collect();
    let reads = crate::badc_codegen::ssa::operands::compute_use_counts(func);
    // A `RetPart` reads the result registers of the call before it.
    let mut parted = BTreeSet::new();
    for block in &func.blocks {
        let mut last = None;
        for v in block.inst_range.clone() {
            match func.insts[v as usize] {
                Inst::Call { .. } => last = Some(v as usize),
                Inst::RetPart { .. } => parted.extend(last),
                _ => {}
            }
        }
    }
    let dead: Vec<usize> = (func.insts.iter().enumerate())
        .filter(|&(i, inst)| match inst {
            Inst::Call {
                target_pc, call, ..
            } => {
                let entry = match named.get(&(i as u32)) {
                    Some(sym) => entry_of.get(sym).copied(),
                    None => Some(*target_pc),
                };
                entry.is_some_and(|e| quiet.contains(&e))
                    && call.ret_agg.is_none()
                    && call.ret_slot_local == 0
                    && call.parts.is_empty()
                    && !parted.contains(&i)
                    && reads.get(i) == Some(&0)
            }
            _ => false,
        })
        .map(|(i, _)| i)
        .collect();
    if dead.is_empty() {
        return;
    }
    for i in dead {
        func.blank(i);
    }
    super::invokes::run_one(func);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, LoadKind};
    use alloc::vec;

    #[test]
    fn a_dead_recurrence_does_not_demand_a_call_result() {
        let mut f = FunctionSsa {
            insts: vec![
                Inst::Call {
                    target_pc: 17,
                    call: Default::default(),
                },
                Inst::Phi {
                    incoming: vec![(0, 0), (1, 2)],
                    kind: LoadKind::I64,
                },
                Inst::Neg(1),
            ]
            .into(),
            blocks: vec![
                Block {
                    start_pc: 0,
                    inst_range: 0..1,
                    term_src: Default::default(),
                    terminator: Terminator::Jmp(1),
                },
                Block {
                    start_pc: 1,
                    inst_range: 1..3,
                    term_src: Default::default(),
                    terminator: Terminator::Bnz {
                        cond: 2,
                        target: 1,
                        fall_through: 2,
                    },
                },
                Block {
                    start_pc: 3,
                    inst_range: 3..3,
                    term_src: Default::default(),
                    terminator: Terminator::Return(None),
                },
            ]
            .into(),
            ..Default::default()
        };
        let quiet = BTreeSet::from([17]);
        drop_calls(&mut f, &quiet, &BTreeMap::new());
        assert!(matches!(f.insts[0], Inst::Call { .. }));
        f.blocks[1].terminator = Terminator::Jmp(1);
        drop_calls(&mut f, &quiet, &BTreeMap::new());
        assert!(matches!(f.insts[0], Inst::Imm(0)));
    }
}
