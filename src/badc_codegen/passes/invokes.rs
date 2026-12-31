//! The calls that a panic can leave for a cleanup of the function. Such a call ends its block,
//! with the reads of its result registers behind it, because what follows it does not run
//! before the cleanup.
//!
//! The call says that it has the cleanup ([`OnPanic::CleansUp`]), so that no other call of the
//! block gets it, for which there may be nothing to clean up yet.
//!
//! A pass that puts instructions behind the call, or removes the call, leaves it to
//! [`run_one`] to restore this. The inliner hands the cleanup of a call to the calls of the body
//! that takes its place ([`hand_on`]).

use crate::badc_codegen::ir::{Block, BlockId, FunctionSsa, Inst, OnPanic, Terminator, ValueId};

/// Whether `inst` is the call with the cleanup of its block.
pub(crate) fn cleans_up(inst: &Inst) -> bool {
    let call = inst.call_operands();
    call.is_some_and(|call| call.on_panic == OnPanic::CleansUp)
}

/// Whether `inst` can be behind the call: it reads a register of the result, or is what is left
/// of an unused one.
fn is_part(inst: &Inst) -> bool {
    matches!(inst, Inst::RetPart { .. } | Inst::Undef)
}

/// The call at the end of `block` that has its cleanup, if there is one.
pub fn last_call(func: &FunctionSsa, block: &Block) -> Option<ValueId> {
    let mut insts = block.inst_range.clone().rev();
    let last = insts.find(|&v| !is_part(&func.insts[v as usize]))?;
    cleans_up(&func.insts[last as usize]).then_some(last)
}

/// Moves what follows a call with a cleanup to a block of its own, and drops the cleanup of a
/// call that is gone.
pub(crate) fn run_one(func: &mut FunctionSsa) {
    for b in 0..func.blocks.len() {
        let block = &func.blocks[b];
        let Terminator::Invoke { normal, cleanup } = block.terminator else {
            continue;
        };
        if last_call(func, block).is_some() {
            continue;
        }
        let mut insts = block.inst_range.clone();
        match insts.rfind(|&v| cleans_up(&func.insts[v as usize])) {
            Some(call) => {
                split_behind(func, b as BlockId, call);
            }
            None => {
                func.blocks[b].terminator = Terminator::Jmp(normal);
                redirect(func, b as BlockId, None, cleanup);
            }
        }
    }
}

/// Gives what follows `call` and its parts in block `b` to a new block, which takes over the
/// exits of `b`. Only a cleanup for this call stays.
pub(super) fn split_behind(func: &mut FunctionSsa, b: BlockId, call: ValueId) -> BlockId {
    let new = func.blocks.len() as BlockId;
    let end = func.blocks[b as usize].inst_range.end;
    let parts = (call + 1..end).take_while(|&v| is_part(&func.insts[v as usize]));
    let parts = parts.count() as ValueId;
    let cleans_up = cleans_up(&func.insts[call as usize]);
    let block = &mut func.blocks[b as usize];
    let inst_range = call + 1 + parts..end;
    block.inst_range.end = inst_range.start;
    let terminator = match &mut block.terminator {
        Terminator::Invoke { normal, .. } if cleans_up => {
            Terminator::Jmp(core::mem::replace(normal, new))
        }
        other => core::mem::replace(other, Terminator::Jmp(new)),
    };
    let (start_pc, term_src) = (0, block.term_src);
    let rest = Block {
        start_pc,
        term_src,
        inst_range,
        terminator,
    };
    func.push_block_in_scope_of(rest, b);
    if let Some(predicted) = func.predicted.get_mut(b as usize).map(Option::take)
        && predicted.is_some()
    {
        func.predicted.resize(new as usize + 1, None);
        func.predicted[new as usize] = predicted;
    }
    let exits = crate::badc_codegen::ssa::mem2reg::successors(
        &terminator,
        &func.computed_goto_targets,
        &func.jump_tables,
    );
    for exit in exits {
        redirect(func, b, Some(new), exit);
    }
    new
}

/// Changes the block from which the phis of `to` take the values that came from `from`.
fn redirect(func: &mut FunctionSsa, from: BlockId, by: Option<BlockId>, to: BlockId) {
    for v in func.blocks[to as usize].inst_range.clone() {
        let Inst::Phi { incoming, .. } = &mut func.insts[v as usize] else {
            break;
        };
        match by {
            Some(by) => incoming
                .iter_mut()
                .filter(|(pred, _)| *pred == from)
                .for_each(|(pred, _)| *pred = by),
            None => incoming.retain(|&(pred, _)| pred != from),
        }
    }
}

/// Hands on the cleanup of the call that was at the end of block `b`. The code in its place is
/// in the blocks `spans`, each from an instruction on.
pub(crate) fn hand_on(func: &mut FunctionSsa, b: BlockId, spans: &[(BlockId, ValueId)]) {
    let Terminator::Invoke { normal, cleanup } = func.blocks[b as usize].terminator else {
        return;
    };
    func.blocks[b as usize].terminator = Terminator::Jmp(normal);
    let landing = func.blocks.len() as BlockId;
    let end = func.insts.len() as ValueId;
    let block = Block {
        start_pc: 0,
        term_src: func.blocks[b as usize].term_src,
        inst_range: end..end,
        terminator: Terminator::Jmp(cleanup),
    };
    func.push_block_in_scope_of(block, b);
    let mut is_used = false;
    for &(block, at) in spans {
        let (mut block, mut at) = (block, at);
        while let Some((call, on_panic)) = next_open(func, block, at) {
            is_used = true;
            if on_panic == OnPanic::GoesOn {
                // The cleanup of the callee is over.
                func.blocks[block as usize].inst_range.end = call;
                func.blocks[block as usize].terminator = Terminator::Jmp(landing);
                break;
            }
            let rest = split_behind(func, block, call);
            if let Some(call) = func.insts[call as usize].call_operands_mut() {
                call.on_panic = OnPanic::CleansUp;
            }
            func.blocks[block as usize].terminator = Terminator::Invoke {
                normal: rest,
                cleanup: landing,
            };
            (block, at) = (rest, func.blocks[rest as usize].inst_range.start);
        }
    }
    redirect(func, b, is_used.then_some(landing), cleanup);
    if !is_used {
        func.blocks[landing as usize].terminator = Terminator::Unreachable;
    }
}

/// The first call in `block` from `at` on that a panic leaves for the caller, or that goes on
/// with one.
fn next_open(func: &FunctionSsa, block: BlockId, at: ValueId) -> Option<(ValueId, OnPanic)> {
    let block = &func.blocks[block as usize];
    let on_panic = |v: ValueId| func.insts[v as usize].call_operands().map(|c| c.on_panic);
    let mut calls = (at..block.inst_range.end).filter_map(|v| Some((v, on_panic(v)?)));
    calls.find(|(_, on_panic)| matches!(on_panic, OnPanic::Leaves | OnPanic::GoesOn))
}

#[cfg(test)]
pub(super) mod tests {
    use alloc::vec::Vec;

    use super::*;
    use crate::badc_codegen::ir::{BinOp, FpMask};
    use crate::badc_codegen::ssa::build::SsaBuilder;
    use crate::badc_codegen::ssa::tape::{At, Insertion, insert};
    use crate::badc_codegen::ssa::verify;
    use crate::badc_codegen::target::CallConv;

    fn call(b: &mut SsaBuilder, callee: usize) -> ValueId {
        b.call(
            callee,
            Vec::new(),
            0,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        )
    }

    /// Returns the result of 10 and has a cleanup for the call, which calls 20.
    pub(in super::super) fn with_cleanup() -> (FunctionSsa, ValueId) {
        let mut b = SsaBuilder::hand_built(1, 0, false);
        let cleanup = b.new_block();
        let result = call(&mut b, 10);
        b.clean_up(cleanup);
        b.return_(result);
        b.switch_to(cleanup);
        call(&mut b, 20);
        b.set_on_panic(OnPanic::GoesOn);
        b.unreachable();
        (b.finish(), result)
    }

    fn landings(f: &FunctionSsa) -> usize {
        let has_cleanup = |b: &&Block| matches!(b.terminator, Terminator::Invoke { .. });
        f.blocks.iter().filter(has_cleanup).count()
    }

    #[test]
    fn what_is_put_behind_a_call_runs_only_where_it_returns() {
        let (mut f, result) = with_cleanup();
        let sum = Insertion {
            at: At::After(result),
            inst: Inst::BinopI {
                op: BinOp::Add,
                lhs: result,
                rhs_imm: 1,
            },
            is_f32: false,
            copy_of: None,
        };
        insert(&mut f, &[sum]);
        verify::check(&f).unwrap();
        assert_eq!(landings(&f), 1);
    }

    #[test]
    fn a_zero_for_an_undefined_value_is_not_behind_a_call_with_a_cleanup() {
        let (mut f, result) = with_cleanup();
        let undefined = Insertion {
            at: At::After(result),
            inst: Inst::Undef,
            is_f32: false,
            copy_of: None,
        };
        insert(&mut f, &[undefined]);
        let is_undefined = |i: &Inst| matches!(i, Inst::Undef);
        let undefined = f.insts.iter().position(is_undefined).unwrap() as ValueId;
        for block in &mut f.blocks {
            if let Terminator::Return(v) = &mut block.terminator {
                *v = Some(undefined);
            }
        }
        verify::check(&f).unwrap();
        assert!(crate::badc_codegen::ssa::mem2reg::zero_read_undefs(&mut f));
        verify::check(&f).unwrap();
        assert_eq!(landings(&f), 1);
    }

    #[test]
    fn a_call_that_is_gone_has_no_cleanup() {
        let (mut f, result) = with_cleanup();
        f.insts[result as usize] = Inst::Imm(3);
        assert!(verify::check(&f).is_err());
        run_one(&mut f);
        verify::check(&f).unwrap();
        assert_eq!(landings(&f), 0);
    }

    /// What the cleanup drops can be made between the two calls.
    #[test]
    fn a_call_does_not_get_the_cleanup_of_a_later_one() {
        let mut b = SsaBuilder::hand_built(1, 0, false);
        let cleanup = b.new_block();
        let first = call(&mut b, 9);
        b.set_on_panic(OnPanic::Leaves);
        let second = call(&mut b, 10);
        b.clean_up(cleanup);
        b.return_(second);
        b.switch_to(cleanup);
        call(&mut b, 20);
        b.set_on_panic(OnPanic::GoesOn);
        b.unreachable();
        let mut f = b.finish();
        verify::check(&f).unwrap();
        f.insts[second as usize] = Inst::Imm(3);
        run_one(&mut f);
        verify::check(&f).unwrap();
        assert_eq!(landings(&f), 0);
        let of_first = f.insts[first as usize].call_operands().unwrap();
        assert_eq!(of_first.on_panic, OnPanic::Leaves);
    }
}
