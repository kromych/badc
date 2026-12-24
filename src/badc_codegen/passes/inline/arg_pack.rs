//! GCC's `__builtin_va_arg_pack` and `__builtin_va_arg_pack_len`, resolved
//! from the variadic arguments of the call the inliner splices a body at.

use crate::badc_codegen::ir::{CallOperands, FunctionSsa, Inst, ValueId};
use crate::badc_codegen::op::Intrinsic;
use alloc::vec::Vec;

/// A call's variadic arguments and the placement facts it records for each.
pub(super) struct ArgPack {
    /// The first one's index: the call's `fixed_args`.
    from: usize,
    fp: Vec<bool>,
    low_word: Vec<bool>,
    widths: Vec<u32>,
    aggs: Vec<Option<u32>>,
    /// The call passes on its own caller's pack as well.
    forwards: bool,
}

/// What a body reads of its pack: nothing, or whether the count too.
pub(super) fn reads(func: &FunctionSsa) -> Option<bool> {
    let len = Intrinsic::VaArgPackLen as i64;
    let mut found = None;
    for inst in &func.insts {
        match inst {
            Inst::Intrinsic { kind, .. } if *kind == len => return Some(true),
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. }
                if call.pack =>
            {
                found = Some(false)
            }
            _ => {}
        }
    }
    found
}

impl ArgPack {
    /// The pack of the call `call`.
    pub(super) fn at(call: &CallOperands) -> Self {
        let from = call.fixed_args.min(call.args.len());
        let tail = from..call.args.len();
        ArgPack {
            from,
            fp: tail.clone().map(|i| call.fp_arg_mask.has(i)).collect(),
            low_word: tail
                .clone()
                .map(|i| i < 64 && call.low_word_args >> i & 1 != 0)
                .collect(),
            widths: tail.clone().map(|i| call.arg_widths.bytes(i)).collect(),
            aggs: tail
                .map(|i| call.arg_aggs.get(i).copied().flatten())
                .collect(),
            forwards: call.pack,
        }
    }

    /// Whether a callee that `reads` its pack splices at `call`: a variadic
    /// one returning no aggregate, its count a constant there.
    pub(super) fn admits(reads: Option<bool>, call: &CallOperands) -> bool {
        let Some(len) = reads else { return true };
        call.callee_variadic
            && call.ret_slot_local == 0
            && !(len && call.pack && call.args.len() > call.fixed_args)
    }

    /// Resolve a spliced `inst` against the site's caller-space `args`.
    pub(super) fn expand(&self, inst: &mut Inst, args: &[ValueId]) {
        let extra = &args[self.from.min(args.len())..];
        match inst {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. }
                if call.pack =>
            {
                let base = call.args.len();
                call.args.extend_from_slice(extra);
                if self.aggs.iter().any(Option::is_some) {
                    call.arg_aggs.resize(base, None);
                    call.arg_aggs.extend_from_slice(&self.aggs);
                }
                for k in 0..extra.len() {
                    let i = base + k;
                    if self.fp[k] {
                        call.fp_arg_mask.set(i);
                    }
                    if self.low_word[k] && i < 64 {
                        call.low_word_args |= 1 << i;
                    }
                    call.arg_widths.set(i, self.widths[k]);
                }
                call.pack = self.forwards;
            }
            Inst::Intrinsic { kind, .. }
                if *kind == Intrinsic::VaArgPackLen as i64 && !self.forwards =>
            {
                *inst = Inst::Imm(extra.len() as i64);
            }
            _ => {}
        }
    }
}
