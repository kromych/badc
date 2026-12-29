//! Where a panic goes on that leaves a call: first the cleanups that are in force there, and then
//! the caller.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{
    ArgWidths, BinOp, BlockId, FpMask, FunctionSsa, LoadKind, OnPanic, StoreKind, ValueId,
};
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::symbol::{Linkage, Symbol, SymbolClass};
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types::Ty;
use crate::rust::hir::*;
use crate::rust::types::*;

use super::ModuleIrGen;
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
    held: Vec<(HirHeld, Kept)>,
    blocks: BTreeMap<Live, BlockId>,
    /// Those whose code is not written yet.
    open: Vec<(Live, BlockId)>,
    /// Whether the code that is written runs because of a panic. Another one that leaves a call
    /// in it ends the program.
    pub(super) is_cleanup: bool,
}

/// Where a value is that is kept while variables are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kept {
    At(ValueId),
    /// In the slot, for code that comes from several places.
    In(i64),
    /// It has no size, but this alignment.
    Nowhere(i64),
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
        let kept = match self.types().is_zero_sized(ty) {
            true => Kept::Nowhere(self.types().align_of(ty) as i64),
            false => Kept::At(self.materialize_addr(value, ty)),
        };
        let outer = self.landings.live.held;
        self.keep(held, kept);
        let _ = self.eval_block(last);
        self.landings.live.held = outer;
    }

    /// From here on a panic drops the value that is `kept` as `held` says.
    pub(super) fn keep(&mut self, held: HirHeld, kept: Kept) {
        let all = &mut self.landings.held;
        let known = all.iter().rposition(|h| *h == (held, kept));
        let index = known.unwrap_or_else(|| {
            all.push((held, kept));
            all.len() - 1
        });
        self.landings.live.held = Some(index);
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
        // The cleanups that follow one another were made in the opposite order.
        if let Some((held, kept)) = live.held.map(|i| self.landings.held[i])
            && live.cleanup <= held.until
        {
            let address = match kept {
                Kept::At(address) => address,
                Kept::In(slot) => self.b.local_addr(slot),
                Kept::Nowhere(align) => self.b.imm(align),
            };
            self.emit_drop_at(address, held.drop_fn);
            let held = None;
            return Live { held, ..live };
        }
        let f = self.f;
        let Some(cleanup) = live.cleanup.map(|id| &f.cleanups[id.0 as usize]) else {
            return Live::default();
        };
        debug_assert!(
            cleanup.is_used,
            "a panic runs the cleanup {:?} of `{}`, which it cannot reach",
            live.cleanup, f.head.name
        );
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
        self.call_with_words(function, args);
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

/// The tables of the frames, one for each section with code.
impl ModuleIrGen<'_> {
    /// Declares the functions that have the tables in place of their code.
    pub(super) fn predeclare_frame_tables(&mut self) {
        let is_asked = |frames: &HirFrames| self.reachable_fns[frames.table.0 as usize];
        if !self.hir.frames.as_ref().is_some_and(is_asked) {
            return;
        }
        let is_reachable = |f: &&HirFn| self.reachable_fns[f.id.0 as usize];
        let fns = self.hir.fns.iter().filter(is_reachable);
        let mut sections: BTreeSet<Option<String>> =
            fns.map(|f| f.head.link_section.clone()).collect();
        sections.insert(None);
        for section in sections {
            let pc = self.alloc_ent_pc();
            let mut sym = Symbol::named(FRAMES.into());
            sym.class = SymbolClass::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.linkage = Linkage::Internal;
            sym.section_name.clone_from(&section);
            self.symbols.push(sym);
            self.frame_tables.push((section, pc));
        }
    }

    pub(super) fn emit_frame_tables(&mut self) {
        for (section, pc) in &self.frame_tables {
            let mut b = SsaBuilder::with_movable_slots(*pc, 0, false, 0);
            b.set_name(FRAMES.into());
            let none = b.imm(0);
            b.return_(none);
            let mut ssa = b.finish();
            ssa.section.clone_from(section);
            ssa.is_noinline = true;
            self.ssa_funcs.push(ssa);
        }
    }

    /// The function `f` of the library, which returns the table with the number that it gets.
    pub(super) fn frame_table_fn(&self, f: &HirFn) -> FunctionSsa {
        let mut b = SsaBuilder::with_movable_slots(self.fn_ent_pcs[&f.id], 1, false, 0);
        b.set_name(f.symbol());
        let mut widths = ArgWidths::default();
        widths.set(0, 8);
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::LongLong as i64, self.target);
        let number = b.param_ref(0, LoadKind::I64);
        let none = b.imm(0);
        let mut found = none;
        for (i, (_, pc)) in self.frame_tables.iter().enumerate() {
            let i = b.imm(i as i64);
            let is_it = b.binop(BinOp::Eq, number, i);
            let mask = b.binop(BinOp::Sub, none, is_it);
            let table = b.imm_code(*pc);
            let table = b.binop(BinOp::And, table, mask);
            found = b.binop(BinOp::Or, found, table);
        }
        b.return_(found);
        b.finish()
    }
}

const FRAMES: &str = "frames";
