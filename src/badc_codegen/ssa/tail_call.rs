//! Whether the call a block returns is made as a tail call: the epilogue,
//! then a jump to the callee, whose own return reaches this function's
//! caller. The checks every native target shares are here; the target adds
//! its own, on the indirect target's register and on the argument plan. A
//! call the language requires ([`CallOperands::must_tail`]) is made whatever
//! the frame holds, or fails the function at the call.

use super::super::ir::{Block, CallOperands, FunctionSsa, Inst, Terminator, ValueId};
use super::emit_common::Unsupported;
use super::reg_alloc::Allocation;
use crate::badc_codegen::target::{CallConv, Target};
use crate::badc_codegen::{ArgPlacement, ResolvedImports, ReturnExt, return_extension};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

/// The callee a tail call jumps to: a function of the unit by its entry pc,
/// a library function by its import slot, or the value of a target address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Callee {
    Local(usize),
    Import(usize),
    Indirect(ValueId),
}

/// A call [`site`] admits, before the target's own checks.
pub(crate) struct Site<'a> {
    /// The call instruction.
    pub(crate) v: ValueId,
    pub(crate) callee: Callee,
    pub(crate) call: &'a CallOperands,
    /// The language requires the tail call.
    pub(crate) required: bool,
}

/// Why a call is not made as a tail call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decline {
    /// Sibling calls are off (`-fno-optimize-sibling-calls`).
    Disabled,
    /// The block does not return the call's value, or a returns-twice call
    /// needs the frame.
    NotReturned,
    /// Either function is variadic, or the call places its arguments as a
    /// call to one does.
    Variadic,
    /// The callee follows another calling convention.
    Convention,
    /// The two functions return their results differently, or the type of
    /// one is not recorded.
    Result,
    /// An aggregate is passed or returned.
    Aggregate,
    /// A library callee is declared without a prototype.
    Unprototyped,
    /// An argument is passed in memory.
    StackArgument,
    /// An address into the frame may outlive it.
    FrameAddress,
    /// An indirect branch is hardened: retpolines, straight-line speculation
    /// barriers, Control Flow Guard, or branch target identification.
    HardenedBranch,
    /// An SVE value is passed, or the function follows the SVE procedure
    /// call standard.
    Sve,
    /// No register the epilogue leaves alone is free for the callee's
    /// address.
    NoRegister,
}

impl Decline {
    /// The reason as a report about a required tail call states it.
    pub fn text(self) -> &'static str {
        match self {
            Decline::Disabled => "sibling calls are off",
            Decline::NotReturned => "the call is not what the function returns",
            Decline::Variadic => "a variadic function calls or is called",
            Decline::Convention => "the callee follows another calling convention",
            Decline::Result => "the two functions return their results differently",
            Decline::Aggregate => "an aggregate is passed by value",
            Decline::Unprototyped => "the callee has no prototype",
            Decline::StackArgument => "an argument is passed in memory",
            Decline::FrameAddress => "an address into the frame may outlive it",
            Decline::HardenedBranch => "the indirect branch is hardened",
            Decline::Sve => "an SVE value is passed",
            Decline::NoRegister => "no register is free for the callee's address",
        }
    }
}

/// The call ending `block` that the language requires as a tail call: the
/// shape the SSA checker holds, the call followed by lifetime markers and
/// the `Return` of its value or of nothing.
pub(crate) fn required_call(func: &FunctionSsa, block: &Block) -> Option<ValueId> {
    let Terminator::Return(ret) = block.terminator else {
        return None;
    };
    let mut code = block.inst_range.clone().rev();
    let last = code.find(|&p| !func.insts[p as usize].is_lifetime_marker())?;
    let call = func.insts[last as usize].call_operands()?;
    (call.must_tail && ret.is_none_or(|r| r == last)).then_some(last)
}

/// A call marked as required that is not the one its block returns, which
/// no target makes as a tail call.
pub(crate) fn misplaced_required_call(func: &FunctionSsa) -> Option<ValueId> {
    let marked =
        |v: &ValueId| (func.insts[*v as usize].call_operands()).is_some_and(|c| c.must_tail);
    func.blocks.iter().find_map(|b| {
        let at = required_call(func, b);
        b.inst_range.clone().filter(|v| Some(*v) != at).find(marked)
    })
}

/// The report on a required tail call the target declines for `why`.
pub(crate) fn required_text(why: &str) -> alloc::string::String {
    alloc::format!("required tail call cannot be made: {why}")
}

/// Each block's tail call, as `plan` decides it; a call the language
/// requires that `plan` declines fails the function at that call.
pub(crate) fn plan_blocks<T>(
    func: &FunctionSsa,
    mut plan: impl FnMut(&Block) -> Result<T, Decline>,
) -> Result<Vec<Option<T>>, Unsupported> {
    if let Some(v) = misplaced_required_call(func) {
        return Err(Unsupported::at(
            required_text(Decline::NotReturned.text()),
            v,
        ));
    }
    let decide = |b: &Block| match plan(b) {
        Ok(t) => Ok(Some(t)),
        Err(why) => match required_call(func, b) {
            Some(v) => Err(Unsupported::at(required_text(why.text()), v)),
            None => Ok(None),
        },
    };
    func.blocks.iter().map(decide).collect()
}

/// The call `block` returns, under the checks every native target shares:
/// both functions are on one convention, neither is variadic, they agree on
/// the result's extension and register class, and a library callee has
/// a prototype. The target's argument plan and [`frame_released`]
/// complete the decision. A required call is
/// planned with sibling calls off and after a returns-twice call: once the
/// jump is made the function has ended, and a second return into it is
/// undefined (C17 7.13.2.1p2).
pub(crate) fn site<'a>(
    func: &'a FunctionSsa,
    alloc: &Allocation,
    block: &Block,
    sibling_calls: bool,
    ret_tags: &BTreeMap<usize, i64>,
    imports: &ResolvedImports,
    target: Target,
) -> Result<Site<'a>, Decline> {
    let required = required_call(func, block);
    if !sibling_calls && required.is_none() {
        return Err(Decline::Disabled);
    }
    if func.is_variadic {
        return Err(Decline::Variadic);
    }
    let (v, void) = match required {
        Some(v) => (v, matches!(block.terminator, Terminator::Return(None))),
        None => {
            super::emit_common::tail_call_site(func, alloc, block).ok_or(Decline::NotReturned)?
        }
    };
    let ext = |tag: i64| return_extension(tag, target);
    let own = match func.ret_type_tag {
        Some(tag) => ext(tag),
        None if required.is_some() && func.ret_agg.is_some() => ReturnExt::None,
        None => return Err(Decline::Result),
    };
    let (callee, call) = match &func.insts[v as usize] {
        Inst::Call { target_pc, call } => (Callee::Local(*target_pc), &**call),
        Inst::CallExt {
            binding_idx, call, ..
        } => {
            let index = imports
                .index_of_binding(*binding_idx)
                .ok_or(Decline::Unprototyped)?;
            (Callee::Import(index), &**call)
        }
        Inst::CallIndirect { target, call } => (Callee::Indirect(*target), &**call),
        _ => return Err(Decline::NotReturned),
    };
    if required.is_some() && call.ret_agg != func.ret_agg {
        return Err(Decline::Result);
    }
    if required.is_none() && (call.ret_agg.is_some() || call.arg_aggs.iter().any(Option::is_some)) {
        return Err(Decline::Aggregate);
    }
    // The frontend checked that a required call has its caller's signature.
    let checked = !void && required.is_none();
    // A call with fewer named arguments than arguments (without a prototype
    // on Win64) takes a variadic call's placement.
    let placed_as_variadic = call.fixed_args < call.args.len();
    match callee {
        Callee::Local(pc) => {
            if call.callee_variadic || placed_as_variadic {
                return Err(Decline::Variadic);
            }
            if call.callee_conv != func.conv {
                return Err(Decline::Convention);
            }
            if checked && ext(*ret_tags.get(&pc).ok_or(Decline::Result)?) != own {
                return Err(Decline::Result);
            }
        }
        // A library callee extends nothing, and the extension this call
        // would apply to its result is skipped by the jump.
        Callee::Import(index) => {
            let imp = &imports.imports[index];
            if !imp.prototyped {
                return Err(Decline::Unprototyped);
            }
            if call.callee_variadic {
                return Err(Decline::Variadic);
            }
            if func.conv != CallConv::Target {
                return Err(Decline::Convention);
            }
            let theirs = || imp.return_type_tag.map(ext).ok_or(Decline::Result);
            let extends = required.is_none() && own != ReturnExt::None;
            if extends || (checked && theirs()? != ReturnExt::None) {
                return Err(Decline::Result);
            }
        }
        Callee::Indirect(_) => {
            if call.callee_variadic || placed_as_variadic {
                return Err(Decline::Variadic);
            }
            if call.callee_conv != func.conv {
                return Err(Decline::Convention);
            }
            if checked && !indirect_result_agrees(func, v, call.fp_return, own) {
                return Err(Decline::Result);
            }
        }
    }
    Ok(Site {
        v,
        callee,
        call,
        required: required.is_some(),
    })
}

/// A target address's callee has no recorded type: its result is in this
/// function's register class and width, and needs no extension past what
/// this function's return applies.
fn indirect_result_agrees(func: &FunctionSsa, v: ValueId, fp_return: bool, own: ReturnExt) -> bool {
    let Some(tag) = func.ret_type_tag else {
        return false;
    };
    let is_f32 =
        crate::badc_codegen::types::is_float_ty(crate::badc_codegen::types::strip_unsigned(tag));
    if fp_return != func.ret_is_fp || (func.ret_is_fp && func.is_f32(v) != is_f32) {
        return false;
    }
    own == ReturnExt::None || (own.high_word_only() && func.ret_low_word)
}

/// A call's arguments in memory, which only a required call places: they
/// take the slots this function's caller reserved for its own, which hold
/// them when the call needs no more bytes and no more alignment there than
/// this function does.
pub(crate) fn incoming_area_holds(
    func: &FunctionSsa,
    abi: crate::badc_codegen::Abi,
    plan: &crate::badc_codegen::CallPlan,
    required: bool,
) -> Result<(), Decline> {
    if stack_slots(plan).next().is_none() {
        return Ok(());
    }
    let own = super::emit_common::param_plan(func, abi, func.n_params);
    let holds = plan.stack_bytes <= own.stack_bytes && plan.sp_align <= own.sp_align;
    match required && holds {
        true => Ok(()),
        false => Err(Decline::StackArgument),
    }
}

/// Offset and width of each word or partial word `plan` places in memory.
pub(crate) fn stack_slots(
    plan: &crate::badc_codegen::CallPlan,
) -> impl Iterator<Item = (u32, u32)> + '_ {
    let slots = plan.placements.iter().enumerate();
    slots.flat_map(|(i, p)| {
        let (off, len) = match *p {
            ArgPlacement::Stack(off) => (off, plan.stack_widths.bytes(i)),
            ArgPlacement::StructStack { off, size, .. } => (off, size),
            ArgPlacement::StructSplit { off, size, .. } => (off, size - 8),
            _ => (0, 0),
        };
        // Copy whole stack words, with narrow pieces at the boundaries
        // of packed arguments. Both stack areas are at least word-aligned.
        crate::badc_codegen::access_pieces(off, len, 8, true)
    })
}

/// No address into the frame outlives it, which the jump releases. One a
/// required call is passed is the program's to keep from being used.
pub(crate) fn frame_released(func: &FunctionSsa, required: bool) -> Result<(), Decline> {
    match required || super::emit_common::frame_outlives_no_address(func) {
        true => Ok(()),
        false => Err(Decline::FrameAddress),
    }
}
