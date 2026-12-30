//! The comparison of strings with the literals in patterns.

use alloc::vec;

use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind, ValueId};
use crate::rust::types::{TY_I32, TY_USIZE};

use super::CSig;
use super::expr::FnIrGen;

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn emit_memcmp_call(&mut self, lhs: ValueId, rhs: ValueId, len: ValueId) -> ValueId {
        // A module for no system has no C library to take the function from.
        let is_bare = self.m.freestanding || self.m.target.is_freestanding();
        if !is_bare {
            let sig = CSig {
                params: &[TY_USIZE; 3],
                ret: TY_I32,
                is_variadic: false,
            };
            let c = self.call_c("memcmp", sig, vec![lhs, rhs, len]);
            return self.b.extend(c, LoadKind::I32);
        }
        let idx_slot = self.b.alloc_synthetic_local();
        let res_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(idx_slot, z, StoreKind::I64);
        self.b.store_local(res_slot, z, StoreKind::I32);
        let bb_head = self.b.new_block();
        let bb_body = self.b.new_block();
        let bb_diff = self.b.new_block();
        let bb_step = self.b.new_block();
        let bb_done = self.b.new_block();
        self.b.jmp(bb_head);
        self.b.switch_to(bb_head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let more = self.b.binop(BinOp::Ult, i, len);
        self.b.branch_nonzero(more, bb_body, bb_done);
        self.b.switch_to(bb_body);
        let lp = self.b.binop(BinOp::Add, lhs, i);
        let rp = self.b.binop(BinOp::Add, rhs, i);
        let lb = self.b.load(lp, LoadKind::U8);
        let rb = self.b.load(rp, LoadKind::U8);
        let diff = self.b.binop(BinOp::Sub, lb, rb);
        let is_diff = self.b.binop_imm(BinOp::Ne, diff, 0);
        self.b.branch_nonzero(is_diff, bb_diff, bb_step);
        self.b.switch_to(bb_diff);
        self.b.store_local(res_slot, diff, StoreKind::I32);
        self.b.jmp(bb_done);
        self.b.switch_to(bb_step);
        let next_i = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next_i, StoreKind::I64);
        self.b.jmp(bb_head);
        self.b.switch_to(bb_done);
        self.b.load_local(res_slot, LoadKind::I32)
    }

    /// Whether the bytes at `at`, of which there are `len`, are those of `text`.
    pub(super) fn is_text(&mut self, (at, len): (ValueId, ValueId), text: &[u8]) -> ValueId {
        let has_len = self.b.binop_imm(BinOp::Eq, len, text.len() as i64);
        if text.is_empty() {
            return has_len;
        }
        let slot = self.b.alloc_synthetic_local();
        let no = self.b.imm(0);
        self.b.store_local(slot, no, StoreKind::I8);
        let (bb_compare, bb_done) = (self.b.new_block(), self.b.new_block());
        self.b.branch_nonzero(has_len, bb_compare, bb_done);
        self.b.switch_to(bb_compare);
        let is_it = self.has_bytes(at, text);
        self.b.store_local(slot, is_it, StoreKind::I8);
        self.b.jmp(bb_done);
        self.b.switch_to(bb_done);
        self.b.load_local(slot, LoadKind::U8)
    }

    /// Whether the bytes of `text` are at `at`, where there are as many.
    pub(super) fn has_bytes(&mut self, at: ValueId, text: &[u8]) -> ValueId {
        if text.is_empty() {
            return self.b.imm(1);
        }
        let len = self.b.imm(text.len() as i64);
        let text = self.m.intern_bytes(text, true);
        let text = self.b.imm_data(text);
        let order = self.emit_memcmp_call(at, text, len);
        self.b.binop_imm(BinOp::Eq, order, 0)
    }
}
