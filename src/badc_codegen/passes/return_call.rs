//! A returned call result skips its renormalization when the callee has
//! this function's return contract (`codegen::return_extension`):
//! readers of a narrow result extend it themselves, or the callee did, so
//! the return reads the call, the shape a sibling call takes.
//!
//! `return c ? f(x) : g(x);` brings both results to one block. A call that its
//! arm ends in is returned in the arm, where it can be a sibling call.

use crate::badc_codegen::Target;
use crate::badc_codegen::ir::{
    BinOp, Block, BlockId, FunctionSsa, Inst, LoadKind, Terminator, ValueId,
};
use crate::badc_codegen::ssa::emit_common::frame_outlives_no_address;
use crate::badc_codegen::ssa::operands::compute_use_counts;
use crate::badc_codegen::{ReturnExt, return_extension};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

/// `callee_tags` maps a direct call's target to its callee's return type.
pub(crate) fn run(
    funcs: &mut [FunctionSsa],
    callee_tags: &BTreeMap<usize, i64>,
    target: Target,
    sibling_calls: bool,
) {
    for func in funcs {
        let releases_frame =
            !func.is_variadic && !func.has_returns_twice_call && frame_outlives_no_address(func);
        if sibling_calls && releases_frame && !target.is_wasm() {
            return_in_arms(func, target, |arm, ext| {
                sibling_call(arm, ext, callee_tags, target)
            });
        }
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
            let chain = extensions(func, v, ext);
            let &[_, .., call] = &chain[..] else {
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

/// A block that jumps to one which only returns what each of its predecessors
/// brings, extended or not.
pub(super) struct Arm<'a> {
    func: &'a FunctionSsa,
    live: &'a [u32],
    block: &'a Block,
    value: ValueId,
    is_extended: bool,
}

impl Arm<'_> {
    fn emits(&self, v: ValueId) -> bool {
        let inst = &self.func.insts[v as usize];
        !inst.is_lifetime_marker() && (self.live[v as usize] > 0 || !self.func.is_pure(inst))
    }

    /// What the function returns behind a call of itself in this block, if the
    /// value is extended here as the return extends it.
    pub(super) fn of_self_call(&self, ext: ReturnExt) -> Option<ValueId> {
        let is_own = |v: ValueId| {
            matches!(&self.func.insts[v as usize],
                Inst::Call { target_pc, .. } if *target_pc == self.func.ent_pc)
        };
        let fits = !self.is_extended || renormalized(self.func, self.value, ext).is_some();
        (fits && self.block.inst_range.clone().any(is_own)).then_some(self.value)
    }
}

/// Makes each arm that `takes` gives a value for return that value itself.
pub(super) fn return_in_arms(
    func: &mut FunctionSsa,
    target: Target,
    takes: impl Fn(&Arm, ReturnExt) -> Option<ValueId>,
) {
    let Some(ext) = func.ret_type_tag.map(|tag| return_extension(tag, target)) else {
        return;
    };
    if func.blocks.len() < 3 || func.has_seh() {
        return;
    }
    let live = compute_use_counts(func);
    // The arms of each such block, and what they return.
    let mut found: Vec<(BlockId, BTreeMap<BlockId, ValueId>)> = Vec::new();
    for (to, join) in func.blocks.iter().enumerate() {
        let Terminator::Return(Some(r)) = join.terminator else {
            continue;
        };
        let is_phi = |v: ValueId| {
            join.inst_range.contains(&v) && matches!(func.insts[v as usize], Inst::Phi { .. })
        };
        let chain = extensions(func, r, ext);
        let brought = chain.last().copied().filter(|&v| is_phi(v));
        let Some(Inst::Phi { incoming, .. }) = brought.map(|v| &func.insts[v as usize]) else {
            continue;
        };
        let arm = |block, value| Arm {
            func,
            live: &live,
            block,
            value,
            is_extended: chain.len() > 1,
        };
        let has_code = |v: ValueId| !chain.contains(&v) && !is_phi(v) && arm(join, v).emits(v);
        if join.inst_range.clone().any(has_code) {
            continue;
        }
        let taken = incoming.iter().filter_map(|&(b, value)| {
            let block = &func.blocks[b as usize];
            let is_arm = matches!(block.terminator, Terminator::Jmp(t) if t as usize == to);
            Some((b, is_arm.then(|| takes(&arm(block, value), ext))??))
        });
        let arms: BTreeMap<BlockId, ValueId> = taken.collect();
        if !arms.is_empty() {
            found.push((to as BlockId, arms));
        }
    }
    for (to, arms) in &found {
        for (&b, &value) in arms {
            func.blocks[b as usize].terminator = Terminator::Return(Some(value));
        }
        let join = func.blocks[*to as usize].inst_range.clone();
        // The phis with one way in left, and what it brings.
        let mut single: Vec<(ValueId, ValueId)> = Vec::new();
        for v in join.clone() {
            if let Inst::Phi { incoming, .. } = &mut func.insts[v as usize] {
                incoming.retain(|(from, _)| !arms.contains_key(from));
                if let [(_, value)] = incoming[..] {
                    single.push((v, value));
                }
            }
        }
        // The block returns, so nothing outside of it reads its phis.
        let read = |v: &mut ValueId| {
            if let Some(&(_, value)) = single.iter().find(|(phi, _)| phi == v) {
                *v = value;
            }
        };
        for v in join {
            func.insts[v as usize].for_each_operand_mut(read);
        }
        let end = &mut func.blocks[*to as usize].terminator;
        end.for_each_operand_mut(read);
        single.iter().for_each(|&(phi, _)| func.blank(phi as usize));
    }
    if !found.is_empty() {
        super::prune_unreachable::run_one(func);
    }
}

/// The call that ends `arm` and gives its value, if the callee returns as the
/// function does and takes nothing from its frame.
fn sibling_call(
    arm: &Arm,
    ext: ReturnExt,
    callee_tags: &BTreeMap<usize, i64>,
    target: Target,
) -> Option<ValueId> {
    let func = arm.func;
    let chain = extensions(func, arm.value, ext);
    let call = *chain.last()?;
    let of = func.insts[call as usize].call_operands()?;
    let is_last = |&v: &ValueId| v == call || !chain.contains(&v) && arm.emits(v);
    let returns_alike = match &func.insts[call as usize] {
        Inst::Call { target_pc, .. } => {
            (callee_tags.get(target_pc)).is_some_and(|&tag| return_extension(tag, target) == ext)
        }
        Inst::CallIndirect { .. } => {
            ext == ReturnExt::None || ext.high_word_only() && func.ret_low_word
        }
        _ => ext == ReturnExt::None,
    };
    let is_plain = !of.callee_variadic
        && of.fixed_args >= of.args.len()
        && of.ret_agg.is_none()
        && of.arg_aggs.iter().all(Option::is_none);
    (returns_alike && is_plain && arm.block.inst_range.clone().rev().find(is_last) == Some(call))
        .then_some(call)
}

/// `v`, and each value that the one before it extends as `ext` names. A variable is
/// extended where it is read, and again where it is returned.
fn extensions(func: &FunctionSsa, v: ValueId, ext: ReturnExt) -> Vec<ValueId> {
    core::iter::successors(Some(v), |&v| renormalized(func, v, ext)).collect()
}

/// The value that `v` extends as `ext` names.
fn renormalized(func: &FunctionSsa, v: ValueId, ext: ReturnExt) -> Option<ValueId> {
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
    matches.then_some(value)
}
