//! The comparison of strings with the literals in patterns.

use alloc::vec;

use crate::badc_codegen::ir::{ArgWidths, BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::rust::types::*;

use super::expr::{FnIrGen, IrVal};

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn emit_memcmp_call(&mut self, lhs: ValueId, rhs: ValueId, len: ValueId) -> ValueId {
        if !self.m.freestanding {
            let memcmp_b = self.m.ensure_c_binding("memcmp");
            let mut w = ArgWidths::default();
            w.set(0, 8);
            w.set(1, 8);
            w.set(2, 8);
            let c = self
                .b
                .call_ext(memcmp_b, vec![lhs, rhs, len], FpMask::EMPTY, false);
            self.b.set_call_arg_widths(c, w);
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

    pub(super) fn emit_str_lit_eq(&mut self, val: IrVal, ty: TypeId, lit: &[u8]) -> ValueId {
        let (ptr, len) = match self.types().get(ty).clone() {
            TypeKind::Ref { inner, .. } => match self.types().get(inner).clone() {
                TypeKind::Array { len, .. } => (self.as_scalar(val, ty), self.b.imm(len as i64)),
                _ => {
                    let a = self.materialize_addr(val, ty);
                    let p = self.b.load(a, LoadKind::I64);
                    let len_addr = self.b.binop_imm(BinOp::Add, a, 8);
                    let l = self.b.load(len_addr, LoadKind::I64);
                    (p, l)
                }
            },
            TypeKind::Array { len, .. } => (self.materialize_addr(val, ty), self.b.imm(len as i64)),
            _ => {
                let a = self.materialize_addr(val, ty);
                let p = self.b.load(a, LoadKind::I64);
                let len_addr = self.b.binop_imm(BinOp::Add, a, 8);
                let l = self.b.load(len_addr, LoadKind::I64);
                (p, l)
            }
        };
        let lit_len = self.b.imm(lit.len() as i64);
        let len_eq = self.b.binop(BinOp::Eq, len, lit_len);
        if lit.is_empty() {
            return len_eq;
        }
        let res_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(res_slot, z, StoreKind::I8);
        let bb_cmp = self.b.new_block();
        let bb_done = self.b.new_block();
        self.b.branch_nonzero(len_eq, bb_cmp, bb_done);
        self.b.switch_to(bb_cmp);
        let lit_off = self.m.intern_bytes(lit, true);
        let lit_ptr = self.b.imm_data(lit_off);
        let c32 = self.emit_memcmp_call(ptr, lit_ptr, lit_len);
        let eq = self.b.binop_imm(BinOp::Eq, c32, 0);
        self.b.store_local(res_slot, eq, StoreKind::I8);
        self.b.jmp(bb_done);
        self.b.switch_to(bb_done);
        self.b.load_local(res_slot, LoadKind::U8)
    }
}
