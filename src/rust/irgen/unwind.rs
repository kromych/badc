//! Where a panic goes on that leaves a call: first the cleanups that are in force there, and then
//! the caller.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{ArgWidths, BlockId, FpMask, LoadKind, OnPanic, StoreKind, ValueId};
use crate::badc_codegen::target::CallConv;
use crate::rust::hir::*;
use crate::rust::types::*;

use super::expr::{FnIrGen, IrVal};

/// What is left to drop at a point of a function.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Live {
    pub cleanup: Option<CleanupId>,
    /// The value that leaves scopes while their variables are dropped, as an index of `held`.
    held: Option<usize>,
    /// The future for which a coroutine waits, by the number of the place.
    pub awaited: Option<u32>,
}

#[derive(Default)]
pub(super) struct Landings {
    /// What is in force at the current expression.
    pub live: Live,
    held: Vec<(HirHeld, ValueId)>,
    blocks: BTreeMap<Live, BlockId>,
    /// Those whose code is not written yet.
    open: Vec<(Live, BlockId)>,
    /// Whether the code that is written runs because of a panic. Another one that leaves a call
    /// in it ends the program.
    is_cleanup: bool,
}

impl FnIrGen<'_, '_> {
    /// Changes what a panic runs from here on.
    pub(super) fn enter_cleanup(&mut self, id: Option<CleanupId>) {
        if !self.landings.is_cleanup {
            self.landings.live.cleanup = id;
        }
    }

    /// Goes on after a call that a panic can leave, the last instruction.
    pub(super) fn after_call(&mut self) {
        if self.landings.is_cleanup || self.m.hir.unwind.is_none() {
            return;
        }
        match self.landing(self.landings.live) {
            Some(block) => self.b.clean_up(block),
            None => self.b.set_on_panic(OnPanic::Leaves),
        }
    }

    /// The block that drops what is `live` and goes on in the caller. There is none if a panic
    /// has nothing to do in this function.
    fn landing(&mut self, live: Live) -> Option<BlockId> {
        let is_border = !self.f.head.call.abi.unwinds();
        if self.m.hir.unwind.is_none() || live == Live::default() && !is_border {
            return None;
        }
        if let Some(&block) = self.landings.blocks.get(&live) {
            return Some(block);
        }
        let block = self.b.new_block();
        self.landings.blocks.insert(live, block);
        self.landings.open.push((live, block));
        Some(block)
    }

    /// Runs `last` while a value of the type `ty` is kept, which a panic drops as `held` says.
    pub(super) fn hold(&mut self, value: IrVal, ty: TypeId, held: HirHeld, last: &HirBlock) {
        let align = self.types().align_of(ty) as i64;
        let address = match self.types().is_zero_sized(ty) {
            true => self.b.imm(align),
            false => self.materialize_addr(value, ty),
        };
        let index = self.landings.held.len();
        self.landings.held.push((held, address));
        let outer = self.landings.live.held.replace(index);
        let _ = self.eval_block(last);
        self.landings.live.held = outer;
    }

    /// Writes the code of the landings.
    pub(super) fn emit_landings(&mut self) {
        let Some(unwind) = self.m.hir.unwind else {
            return;
        };
        self.landings.is_cleanup = true;
        while let Some((live, block)) = self.landings.open.pop() {
            self.terminated = false;
            self.b.switch_to(block);
            if live == Live::default() {
                self.call_last(unwind.cannot_unwind, OnPanic::Never);
                continue;
            }
            let next = self.drop_next(live);
            if self.terminated {
                continue;
            }
            match self.landing(next) {
                Some(block) => self.b.jmp(block),
                None => self.call_last(unwind.resume, OnPanic::GoesOn),
            }
        }
        self.terminated = true;
    }

    /// Drops one of the things that are `live` and returns what is left.
    fn drop_next(&mut self, live: Live) -> Live {
        if let Some(at) = live.awaited {
            self.drop_awaited(at);
            let awaited = None;
            return Live { awaited, ..live };
        }
        if let Some((held, address)) = live.held.map(|i| self.landings.held[i])
            && held.until == live.cleanup
        {
            self.emit_drop_at(address, held.drop_fn);
            let held = None;
            return Live { held, ..live };
        }
        let f = self.f;
        let Some(cleanup) = live.cleanup.map(|id| &f.cleanups[id.0 as usize]) else {
            return Live::default();
        };
        let _ = self.eval_block(&cleanup.block);
        let cleanup = cleanup.outer;
        Live { cleanup, ..live }
    }

    /// Calls the function `f`, which does not return and has no parameters.
    fn call_last(&mut self, f: FnId, on_panic: OnPanic) {
        let pc = self.m.entry_of(f);
        let (args, conv) = (Vec::new(), CallConv::Target);
        self.b.call(pc, args, 0, false, FpMask::EMPTY, conv);
        self.b.set_on_panic(on_panic);
        self.end_code();
    }

    /// Calls the function pointer with its argument. The value is whether a panic left the call.
    pub(super) fn eval_catch(&mut self, call: &HirCallIndirect) -> IrVal {
        let mut values = Vec::with_capacity(2);
        for e in core::iter::once(&*call.callee).chain(&call.args) {
            let value = self.eval_expr(e);
            if self.terminated {
                return IrVal::Void;
            }
            values.push(self.as_scalar(value, e.ty));
        }
        let (function, args) = (values.remove(0), values);
        let (n, mut widths) = (args.len(), ArgWidths::default());
        (0..n).for_each(|i| widths.set(i, 8));
        let (fp, conv) = (FpMask::EMPTY, CallConv::Target);
        let made = self
            .b
            .call_indirect(function, args, false, n, false, fp, conv);
        self.b.set_call_arg_widths(made, widths);
        if self.m.hir.unwind.is_none() {
            return IrVal::Scalar(self.b.imm(0));
        }
        let (bb_caught, bb_done) = (self.b.new_block(), self.b.new_block());
        self.b.clean_up(bb_caught);
        let is_caught = self.b.alloc_synthetic_local();
        for (value, next) in [(0, bb_caught), (1, bb_done)] {
            let value = self.b.imm(value);
            self.b.store_local(is_caught, value, StoreKind::I8);
            self.b.jmp(bb_done);
            self.b.switch_to(next);
        }
        IrVal::Scalar(self.b.load_local(is_caught, LoadKind::U8))
    }
}
