//! A call to a function of the unit that writes only its own frame, calls
//! nothing, runs no asm, touches nothing volatile or atomic, and has no loop
//! or trap is not evaluated when its result is unused (C11 5.1.2.3p4), and
//! the references its arguments made go with it.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use hashbrown::{HashMap, HashSet};

use crate::c5::codegen::ssa::mem2reg::successors;
use crate::c5::ir::{FunctionSsa, Inst, Terminator};
use crate::c5::program::Program;

/// Delete the unused-result calls of `funcs` to its functions with no effect.
pub(crate) fn run(funcs: &mut [FunctionSsa], program: &Program) {
    let interposable: HashSet<usize> = (program.symbols.iter())
        .filter(|s| program.interposable_refs && s.is_interposable_definition())
        .map(|s| s.val as usize)
        .collect();
    let quiet_flags: Vec<Option<usize>> =
        crate::c5::codegen::ssa::parallel::map_slice(funcs, |f| {
            (!f.is_weak && !f.is_naked && !interposable.contains(&f.ent_pc) && has_no_effect(f))
                .then_some(f.ent_pc)
        });
    let quiet: HashSet<usize> = quiet_flags.into_iter().flatten().collect();
    if quiet.is_empty() {
        return;
    }
    let entry_of: HashMap<u32, usize> = (program.symbols.iter().enumerate())
        .filter(|(_, s)| s.defined_here && s.is_fun_entity() && !s.is_weak && !s.is_alias)
        .map(|(i, s)| (i as u32, s.val as usize))
        .collect();
    crate::c5::codegen::ssa::parallel::for_each_mut(funcs, |func| {
        drop_calls(func, &quiet, &entry_of);
    });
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
fn drop_calls(func: &mut FunctionSsa, quiet: &HashSet<usize>, entry_of: &HashMap<u32, usize>) {
    let named: HashMap<u32, u32> = func.extern_call_refs.iter().copied().collect();
    let has_candidate = func.insts.iter().enumerate().any(|(i, inst)| match inst {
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
        }
        _ => false,
    });
    if !has_candidate {
        return;
    }
    let reads = crate::c5::codegen::ssa::operands::live_reads(func);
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
    for i in dead {
        func.insts[i] = Inst::Imm(0);
    }
}
