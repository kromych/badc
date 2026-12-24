//! A returned call result skips its renormalization when the callee has
//! this function's return contract (`codegen::return_extension`):
//! readers of a narrow result extend it themselves, or the callee did, so
//! the return reads the call, the shape a sibling call takes.

use crate::badc_codegen::Target;
use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, LoadKind, Terminator, ValueId};
use crate::badc_codegen::{ReturnExt, return_extension};
use alloc::collections::BTreeMap;

/// `callee_tags` maps a direct call's target to its callee's return type.
pub(crate) fn run(funcs: &mut [FunctionSsa], callee_tags: &BTreeMap<usize, i64>, target: Target) {
    for func in funcs {
        // A void-function block ending in a call followed by a jump to an empty
        // `Return(None)` block (as in `if (cond) slow();`) forwards to
        // `Return(None)` directly so tail-call detection recognizes it.
        if func
            .ret_type_tag
            .is_some_and(crate::badc_codegen::types::is_void_ty)
        {
            let mut forwarded = false;
            for b in 0..func.blocks.len() {
                let Terminator::Jmp(t) = func.blocks[b].terminator else {
                    continue;
                };
                let t = t as usize;
                if t == b || t >= func.blocks.len() {
                    continue;
                }
                if !matches!(func.blocks[t].terminator, Terminator::Return(None))
                    || !func.blocks[t].inst_range.is_empty()
                {
                    continue;
                }
                let last_call = func.blocks[b]
                    .inst_range
                    .clone()
                    .rev()
                    .find(|&p| !func.insts[p as usize].is_lifetime_marker());
                if last_call.is_some_and(|p| {
                    matches!(
                        func.insts[p as usize],
                        Inst::Call { .. } | Inst::CallExt { .. } | Inst::CallIndirect { .. }
                    )
                }) {
                    func.blocks[b].terminator = Terminator::Return(None);
                    forwarded = true;
                }
            }
            if forwarded {
                super::prune_unreachable::run_one(func);
            }
        }
        let Some(ext) = (func.ret_type_tag).map(|tag| return_extension(tag, target)) else {
            continue;
        };
        if ext == ReturnExt::None {
            continue;
        }
        for b in 0..func.blocks.len() {
            let Terminator::Return(Some(v)) = func.blocks[b].terminator else {
                continue;
            };
            let Some(call) = renormalized_call(func, v, ext) else {
                continue;
            };
            let Inst::Call { target_pc, .. } = func.insts[call as usize] else {
                continue;
            };
            if callee_tags
                .get(&target_pc)
                .is_some_and(|&tag| return_extension(tag, target) == ext)
            {
                let block = &mut func.blocks[b];
                block.terminator = Terminator::Return(Some(call));
            }
        }
    }
}

/// The direct call whose result `v` extends as `ext` names.
fn renormalized_call(func: &FunctionSsa, v: ValueId, ext: ReturnExt) -> Option<ValueId> {
    let (value, matches) = match *func.insts.get(v as usize)? {
        Inst::BinopI {
            op: BinOp::And,
            lhs,
            rhs_imm,
        } => (
            lhs,
            matches!(
                (ext, rhs_imm),
                (ReturnExt::Zero8, 0xff)
                    | (ReturnExt::Zero16, 0xffff)
                    | (ReturnExt::Zero32, 0xffff_ffff)
            ),
        ),
        Inst::Extend { value, kind, .. } => (
            value,
            matches!(
                (ext, kind),
                (ReturnExt::Sign8, LoadKind::I8)
                    | (ReturnExt::Sign16, LoadKind::I16)
                    | (ReturnExt::Sign32, LoadKind::I32)
            ),
        ),
        _ => return None,
    };
    (matches && matches!(func.insts.get(value as usize)?, Inst::Call { .. })).then_some(value)
}
