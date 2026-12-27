//! Blocks with labels, loops, and the jumps out of them.

use crate::badc_codegen::ir::BlockId;
use crate::rust::hir::*;
use crate::rust::types::*;

use super::{AggDst, ControlTarget, FnIrGen, IrVal};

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
        };
        self.targets.insert(label, target);
        slot
    }

    /// Goes on at `bb`, where every value of the type `ty` has been stored in `slot`.
    fn meet_at(&mut self, bb: BlockId, slot: Option<i64>, ty: TypeId) -> IrVal {
        self.terminated = false;
        self.b.switch_to(bb);
        slot.map_or(IrVal::Void, |slot| self.load_irval_from_slot(slot, ty))
    }

    /// The value of a block, which `break` can leave if it has a label.
    pub(super) fn eval_labeled_block(
        &mut self,
        label: Option<LabelId>,
        block: &HirBlock,
        ty: TypeId,
    ) -> IrVal {
        let Some(label) = label else {
            return self.eval_block(block);
        };
        let around = self.landings.live;
        let bb_end = self.b.new_block();
        let slot = self.add_target(label, ty, bb_end, None);
        let is_aggregate = self.types().is_aggregate(ty);
        let dst = slot.filter(|_| is_aggregate).map(AggDst::FreshSlot);
        let value = self.eval_block_into(block, dst);
        if !self.terminated {
            if let (Some(slot), None) = (slot, dst) {
                self.store_irval_to_slot(slot, value, ty);
            }
            self.b.jmp(bb_end);
        }
        self.targets.remove(&label);
        self.landings.live = around;
        self.meet_at(bb_end, slot, ty)
    }

    pub(super) fn eval_loop(&mut self, label: LabelId, body: &HirBlock, ty: TypeId) -> IrVal {
        let around = self.landings.live;
        let (bb_head, bb_end) = (self.b.new_block(), self.b.new_block());
        let slot = self.add_target(label, ty, bb_end, Some(bb_head));
        self.b.jmp(bb_head);
        self.b.switch_to(bb_head);
        self.terminated = false;
        let _ = self.eval_block(body);
        if !self.terminated {
            self.b.jmp(bb_head);
        }
        self.targets.remove(&label);
        self.landings.live = around;
        if ty == TY_NEVER {
            self.terminated = true;
            return IrVal::Void;
        }
        self.meet_at(bb_end, slot, ty)
    }

    pub(super) fn eval_break(&mut self, label: LabelId, value: Option<&HirExpr>) {
        let target = &self.targets[&label];
        let (bb, slot, depth) = (target.break_bb, target.result_slot, target.scope_depth);
        if let Some(value) = value {
            let dst = slot.filter(|&(_, ty)| self.types().is_aggregate(ty));
            let dst = dst.map(|(slot, _)| AggDst::FreshSlot(slot));
            let passed = self.eval_expr_into(value, dst);
            if let (Some((slot, ty)), None, false) = (slot, dst, self.terminated) {
                self.store_irval_to_slot(slot, passed, ty);
            }
        }
        self.jump_out(bb, depth);
    }

    pub(super) fn eval_continue(&mut self, label: LabelId) {
        let target = &self.targets[&label];
        let head = target.continue_bb.expect("`continue` names a loop");
        self.jump_out(head, target.scope_depth);
    }

    /// Leaves the scopes inside the one of the number `depth`, and jumps to `bb`.
    fn jump_out(&mut self, bb: BlockId, depth: usize) {
        if !self.terminated {
            self.leave_scopes(depth);
            self.b.jmp(bb);
            self.terminated = true;
        }
    }
}
