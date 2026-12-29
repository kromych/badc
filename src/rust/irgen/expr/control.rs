//! Blocks with labels, loops, and the jumps out of them.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::badc_codegen::ir::BlockId;
use crate::rust::hir::*;
use crate::rust::types::*;

use super::super::unwind::Kept;
use super::{AggDst, FieldValue, FnIrGen, IrVal};

/// Something that jumps leave.
pub(super) struct ControlTarget {
    /// Where the jumps go.
    break_bb: BlockId,
    continue_bb: Option<BlockId>,
    /// The slot for the value that `break` passes on.
    result_slot: Option<(i64, TypeId)>,
    scope_depth: usize,
    breaks: Ways,
    continues: Ways,
}

/// The ways out to one place, whose code is not written yet.
#[derive(Default)]
pub(super) struct Ways {
    /// The blocks of the parts that something goes on with, by their numbers.
    blocks: BTreeMap<ExitId, BlockId>,
    /// The number of the last jump that goes there.
    last: u32,
    /// The slots of the scopes that the jumps leave. They are in use until then.
    slots: BTreeSet<i64>,
}

/// The ways out of a function that drop something, and the slot for the value that it returns.
#[derive(Default)]
pub(super) struct Returns {
    pub(super) ways: Ways,
    value: Option<(Option<i64>, TypeId)>,
}

impl FnIrGen<'_, '_> {
    /// Lets `break` and `continue` with `label` jump to these blocks. The result is the slot for
    /// the value of the type `ty` that `break` passes on.
    fn add_target(
        &mut self,
        label: LabelId,
        ty: TypeId,
        break_bb: BlockId,
        continue_bb: Option<BlockId>,
    ) -> Option<i64> {
        let slot = (!self.types().is_zero_sized(ty)).then(|| self.alloc_temp_slot(ty));
        let target = ControlTarget {
            break_bb,
            continue_bb,
            result_slot: slot.map(|slot| (slot, ty)),
            scope_depth: self.scopes.len(),
            breaks: Ways::default(),
            continues: Ways::default(),
        };
        self.targets.insert(label, target);
        slot
    }

    /// Goes on at `bb`, where every value of the type `ty` has been stored in `slot`.
    fn meet_at(&mut self, bb: BlockId, slot: Option<i64>, ty: TypeId) -> IrVal {
        self.enter(bb);
        match slot {
            Some(slot) if !self.terminated => self.load_irval_from_slot(slot, ty),
            _ => IrVal::Void,
        }
    }

    pub(super) fn eval_labeled_block(&mut self, l: &HirLabeled, ty: TypeId) -> IrVal {
        let around = self.landings.live;
        let bb_end = self.b.new_block();
        let slot = self.add_target(l.label, ty, bb_end, None);
        let is_aggregate = self.types().is_aggregate(ty);
        let dst = slot.filter(|_| is_aggregate).map(AggDst::FreshSlot);
        let value = self.eval_block_into(&l.block, dst);
        if !self.terminated {
            if let (Some(slot), None) = (slot, dst) {
                self.store_irval_to_slot(slot, value, ty);
            }
            self.b.jmp(bb_end);
        }
        self.landings.live = around;
        self.end_target(l.label, &l.breaks, ty);
        self.landings.live = around;
        self.meet_at(bb_end, slot, ty)
    }

    pub(super) fn eval_loop(&mut self, l: &HirLoop, ty: TypeId) -> IrVal {
        let around = self.landings.live;
        let (bb_head, bb_end) = (self.b.new_block(), self.b.new_block());
        let slot = self.add_target(l.label, ty, bb_end, Some(bb_head));
        self.b.jmp(bb_head);
        self.b.switch_to(bb_head);
        self.terminated = false;
        let _ = self.eval_block(&l.body);
        if !self.terminated {
            self.b.jmp(bb_head);
        }
        self.landings.live = around;
        let target = self.targets.get_mut(&l.label);
        let mut continues =
            target.map_or_else(Ways::default, |t| core::mem::take(&mut t.continues));
        if self.ways_out(&l.continues, &mut continues, None) {
            self.end_ways(&continues);
            self.b.jmp(bb_head);
        }
        self.end_target(l.label, &l.breaks, ty);
        self.landings.live = around;
        self.meet_at(bb_end, slot, ty)
    }

    /// Writes the ways behind the target `label`, which has a value of the type `ty`. No other
    /// jump leaves it.
    fn end_target(&mut self, label: LabelId, exits: &HirExits, ty: TypeId) {
        let Some(mut target) = self.targets.remove(&label) else {
            return;
        };
        let slot = target.result_slot.map(|(slot, _)| slot);
        if self.ways_out(exits, &mut target.breaks, Some((slot, ty))) {
            self.end_ways(&target.breaks);
            self.b.jmp(target.break_bb);
        }
        self.terminated = true;
    }

    /// Writes the code of the ways out, on which the slot has the value of the type that leaves.
    /// Then the code behind them follows, if something goes there.
    fn ways_out(
        &mut self,
        exits: &HirExits,
        ways: &mut Ways,
        value: Option<(Option<i64>, TypeId)>,
    ) -> bool {
        let around = self.landings.live;
        let mut last = None;
        let closed: Vec<i64> = (ways.slots.iter().copied())
            .filter(|slot| self.open.insert(*slot))
            .collect();
        for (i, exit) in exits.list.iter().enumerate().rev() {
            let Some(block) = ways.blocks.remove(&ExitId(i as u32)) else {
                continue;
            };
            self.enter(block);
            self.set_src(exit.block.span);
            if let (Some(held), Some((slot, ty))) = (exit.held, value) {
                let align = self.types().align_of(ty) as i64;
                self.keep(held, slot.map_or(Kept::Nowhere(align), Kept::In));
            }
            let _ = self.eval_block(&exit.block);
            self.landings.live = around;
            if self.terminated {
                continue;
            }
            let next = match exit.next {
                Some(id) => ways.block(id, || self.b.new_block()),
                None => *last.get_or_insert_with(|| self.b.new_block()),
            };
            self.b.jmp(next);
        }
        closed.iter().for_each(|slot| _ = self.open.remove(slot));
        self.terminated = true;
        if let Some(last) = last {
            self.enter(last);
        }
        !self.terminated
    }

    fn end_ways(&mut self, ways: &Ways) {
        ways.slots.iter().for_each(|slot| self.end_storage(*slot));
    }

    pub(super) fn eval_break(
        &mut self,
        label: LabelId,
        value: Option<&HirExpr>,
        exit: Option<ExitId>,
    ) {
        let slot = self.targets[&label].result_slot;
        if let Some(value) = value {
            self.pass_on(value, slot.map(|(slot, _)| slot));
        }
        self.jump_out(label, false, exit);
    }

    pub(super) fn eval_continue(&mut self, label: LabelId, exit: Option<ExitId>) {
        self.jump_out(label, true, exit);
    }

    /// Evaluates a value that leaves scopes in the slot, or without one if it has no size.
    fn pass_on(&mut self, value: &HirExpr, slot: Option<i64>) {
        let ty = value.ty;
        let dst = slot.filter(|_| self.types().is_aggregate(ty));
        let dst = dst.map(AggDst::FreshSlot);
        let passed = self.eval_expr_into(value, dst);
        if let (Some(slot), None, false) = (slot, dst, self.terminated) {
            self.store_irval_to_slot(slot, passed, ty);
        }
    }

    /// Leaves the scopes in the target `label`, and jumps behind it or to the next turn.
    fn jump_out(&mut self, label: LabelId, is_turn: bool, exit: Option<ExitId>) {
        if self.terminated {
            return;
        }
        let target = &self.targets[&label];
        let depth = target.scope_depth;
        let to = match (is_turn, target.continue_bb) {
            (false, _) => target.break_bb,
            (true, Some(head)) => head,
            (true, None) => unreachable!("`continue` names a loop"),
        };
        let Some(exit) = exit else {
            self.leave_scopes(depth);
            self.b.jmp(to);
            self.terminated = true;
            return;
        };
        let target = self.targets.get_mut(&label);
        let target = target.expect("a jump names a block around it");
        let ways = match is_turn {
            true => &mut target.continues,
            false => &mut target.breaks,
        };
        self.jumps += 1;
        ways.last = self.jumps;
        let block = ways.block(exit, || self.b.new_block());
        self.b.jmp(block);
        self.terminated = true;
    }

    /// Returns a value from the function by the part `exit` of the ways out.
    pub(super) fn return_by(&mut self, value: Option<&HirExpr>, exit: ExitId) {
        if let Some(value) = value {
            let ty = value.ty;
            let (slot, _) = self.returns.value.unwrap_or_else(|| {
                let in_memory = match self.f.async_meta {
                    None => self.result_memory(),
                    Some(_) => None,
                };
                let slot = match in_memory {
                    Some(AggDst::FreshSlot(slot)) => Some(slot),
                    _ if self.types().is_zero_sized(ty) => None,
                    _ => Some(self.alloc_slot(ty)),
                };
                (slot, ty)
            });
            self.returns.value = Some((slot, ty));
            self.pass_on(value, slot);
        }
        if !self.terminated {
            self.jumps += 1;
            self.returns.ways.last = self.jumps;
            let block = self.returns.ways.block(exit, || self.b.new_block());
            self.b.jmp(block);
            self.terminated = true;
        }
    }

    /// Writes the ways out of the function.
    pub(super) fn emit_returns(&mut self) {
        let Returns { mut ways, value } = core::mem::take(&mut self.returns);
        let f = self.f;
        if !self.ways_out(&f.returns, &mut ways, value) {
            return;
        }
        let value = match value {
            Some((Some(slot), ty)) => self.load_irval_from_slot(slot, ty),
            _ => IrVal::Void,
        };
        let value = match &f.async_meta {
            Some(meta) => self.ready(meta, FieldValue::Is(value)),
            None => value,
        };
        self.emit_return(value);
    }
}

impl ControlTarget {
    pub(super) fn ways(&mut self) -> [&mut Ways; 2] {
        [&mut self.breaks, &mut self.continues]
    }
}

impl Ways {
    /// A scope with these slots closes, before which there were so many jumps. The slots are
    /// also in use behind a jump that has left it.
    pub(super) fn leave(&mut self, slots: &[i64], before: u32) {
        if self.last > before {
            self.slots.extend(slots);
        }
    }

    /// The block of a part, which `new` makes for the first one that goes there.
    fn block(&mut self, exit: ExitId, new: impl FnOnce() -> BlockId) -> BlockId {
        *self.blocks.entry(exit).or_insert_with(new)
    }
}
