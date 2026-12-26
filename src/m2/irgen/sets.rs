//! Set layout, construction, operations and tests.

use super::{
    BinOp, FuncIrGen, LoadKind, M2TypeId, SsaBuilder, StoreKind, TypedBinaryOp, TypedExpr,
    TypedSetElem, ValueId,
};

impl<'m, 'a, 'b> FuncIrGen<'m, 'a, 'b> {
    /// Semantic analysis has already checked the operand of a set operation.
    /// Guessing a word count here could silently truncate a multiword value.
    pub(super) fn set_layout(&self, ty: M2TypeId) -> (i128, i128, u32) {
        self.types()
            .set_info(ty)
            .expect("set operation on a non-set type")
    }

    fn emit_wide_set_set_bit(&mut self, base: ValueId, idx: ValueId, max_idx: i64) {
        let in_range = self.b.binop_imm(BinOp::Ule, idx, max_idx);
        let do_blk = self.b.new_block();
        let merge = self.b.new_block();
        self.b.branch_zero(in_range, merge, do_blk);
        self.b.switch_to(do_blk);
        let word_idx = self.b.binop_imm(BinOp::Shru, idx, 6);
        let byte_off = self.b.binop_imm(BinOp::Shl, word_idx, 3);
        let waddr = self.b.binop(BinOp::Add, base, byte_off);
        let bit_idx = self.b.binop_imm(BinOp::And, idx, 63);
        let one = self.b.imm(1);
        let bit = self.b.binop(BinOp::Shl, one, bit_idx);
        let cur = self.b.load(waddr, LoadKind::I64);
        let updated = self.b.binop(BinOp::Or, cur, bit);
        self.b.store(waddr, updated, StoreKind::I64);
        self.b.jmp(merge);
        self.b.switch_to(merge);
    }

    pub(super) fn emit_wide_set_ctor_into(
        &mut self,
        low: i128,
        elements: &[TypedSetElem],
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let (slo, shi, words) = self.set_layout(ty);
        let max_idx = (shi - slo) as i64;
        self.b.mzero(dst_addr, words as i64 * 8, 8);
        for el in elements {
            match el {
                TypedSetElem::Single(e) => {
                    let ev = self.emit_expr(e);
                    let idx = if low == 0 {
                        ev
                    } else {
                        self.b.binop_imm(BinOp::Sub, ev, low as i64)
                    };
                    if self.module.runtime_checks {
                        let ok = self.b.binop_imm(BinOp::Ule, idx, max_idx);
                        self.emit_guard(ok, 1, "set element out of range");
                    }
                    self.emit_wide_set_set_bit(dst_addr, idx, max_idx);
                }
                TypedSetElem::Range(lo_e, hi_e) => {
                    let lo = self.emit_expr(lo_e);
                    let hi = self.emit_expr(hi_e);
                    let valid = self.b.binop(BinOp::Le, lo, hi);
                    let do_blk = self.b.new_block();
                    let exit = self.b.new_block();
                    self.b.branch_zero(valid, exit, do_blk);
                    self.b.switch_to(do_blk);
                    let lo_off = if low == 0 {
                        lo
                    } else {
                        self.b.binop_imm(BinOp::Sub, lo, low as i64)
                    };
                    let hi_off = if low == 0 {
                        hi
                    } else {
                        self.b.binop_imm(BinOp::Sub, hi, low as i64)
                    };
                    let ok_lo = self.b.binop_imm(BinOp::Ule, lo_off, max_idx);
                    let ok_hi = self.b.binop_imm(BinOp::Ule, hi_off, max_idx);
                    let in_range = self.b.binop(BinOp::And, ok_lo, ok_hi);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set range out of bounds");
                    }
                    let loop_init = self.b.new_block();
                    self.b.branch_zero(in_range, exit, loop_init);
                    self.b.switch_to(loop_init);
                    let cur_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(cur_slot, lo_off, StoreKind::I64);
                    let head = self.b.new_block();
                    let body = self.b.new_block();
                    self.b.jmp(head);
                    self.b.switch_to(head);
                    let cur = self.b.load_local(cur_slot, LoadKind::I64);
                    let cond = self.b.binop(BinOp::Ule, cur, hi_off);
                    self.b.branch_zero(cond, exit, body);
                    self.b.switch_to(body);
                    self.emit_wide_set_rmw_bit(dst_addr, cur, true);
                    let cur2 = self.b.load_local(cur_slot, LoadKind::I64);
                    let next = self.b.binop_imm(BinOp::Add, cur2, 1);
                    self.b.store_local(cur_slot, next, StoreKind::I64);
                    self.b.jmp(head);
                    self.b.switch_to(exit);
                }
            }
        }
    }

    pub(super) fn emit_wide_set_binop_into(
        &mut self,
        op: TypedBinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let (_, _, words) = self.set_layout(ty);
        let laddr = self.emit_expr(lhs);
        let raddr = self.emit_expr(rhs);
        let idx_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let head = self.b.new_block();
        let body = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let cond = self.b.binop_imm(BinOp::Ult, i, words as i64);
        self.b.branch_zero(cond, exit, body);
        self.b.switch_to(body);
        let off = self.b.binop_imm(BinOp::Shl, i, 3);
        let lp = self.b.binop(BinOp::Add, laddr, off);
        let rp = self.b.binop(BinOp::Add, raddr, off);
        let dp = self.b.binop(BinOp::Add, dst_addr, off);
        let lw = self.b.load(lp, LoadKind::I64);
        let rw = self.b.load(rp, LoadKind::I64);
        let res = match op {
            TypedBinaryOp::SetUnion => self.b.binop(BinOp::Or, lw, rw),
            TypedBinaryOp::SetDiff => {
                let inv = self.b.binop_imm(BinOp::Xor, rw, -1);
                self.b.binop(BinOp::And, lw, inv)
            }
            TypedBinaryOp::SetInter => self.b.binop(BinOp::And, lw, rw),
            TypedBinaryOp::SetSymDiff => self.b.binop(BinOp::Xor, lw, rw),
            _ => unreachable!(),
        };
        self.b.store(dp, res, StoreKind::I64);
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
    }

    pub(super) fn emit_wide_set_complement_into(
        &mut self,
        operand: &TypedExpr,
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let (lo, hi, words) = self.set_layout(ty);
        let nbits = (hi - lo + 1).max(1) as u64;
        let saddr = self.emit_expr(operand);
        let idx_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let head = self.b.new_block();
        let body = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let cond = self.b.binop_imm(BinOp::Ult, i, words as i64);
        self.b.branch_zero(cond, exit, body);
        self.b.switch_to(body);
        let off = self.b.binop_imm(BinOp::Shl, i, 3);
        let sp = self.b.binop(BinOp::Add, saddr, off);
        let dp = self.b.binop(BinOp::Add, dst_addr, off);
        let sw = self.b.load(sp, LoadKind::I64);
        let inv = self.b.binop_imm(BinOp::Xor, sw, -1);
        self.b.store(dp, inv, StoreKind::I64);
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
        let rem_bits = (nbits % 64) as u32;
        if rem_bits != 0 {
            let last_off = ((words - 1) as i64) * 8;
            let lp = self.b.binop_imm(BinOp::Add, dst_addr, last_off);
            let lw = self.b.load(lp, LoadKind::I64);
            let mask = ((1u64 << rem_bits) - 1) as i64;
            let masked = self.b.binop_imm(BinOp::And, lw, mask);
            self.b.store(lp, masked, StoreKind::I64);
        }
    }

    pub(super) fn emit_wide_set_shift_into(
        &mut self,
        set: &TypedExpr,
        shift: &TypedExpr,
        bits: u32,
        rotate: bool,
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let nbits = (bits as i64).max(1);
        let (_, _, words) = self.set_layout(ty);
        let bytes = (words as i64) * 8;
        let src_addr = self.emit_expr(set);
        let nv = self.emit_expr(shift);
        let tmp_slot = self.b.alloc_synthetic_struct(bytes, 8);
        let tmp_addr = self.b.local_addr(tmp_slot);
        self.b.mzero(tmp_addr, bytes, 8);
        if rotate {
            let nb_v = self.b.imm(nbits);
            let rem = self.b.binop(BinOp::Mod, nv, nb_v);
            let adj = self.b.binop(BinOp::Add, rem, nb_v);
            let m = self.b.binop(BinOp::Mod, adj, nb_v);
            self.emit_wide_set_shl_or(tmp_addr, src_addr, nbits, words, m);
            let do_hi = self.b.new_block();
            let done = self.b.new_block();
            self.b.branch_zero(m, done, do_hi);
            self.b.switch_to(do_hi);
            let inv_m = self.b.binop(BinOp::Sub, nb_v, m);
            self.emit_wide_set_shr_or(tmp_addr, src_addr, nbits, words, inv_m);
            self.b.jmp(done);
            self.b.switch_to(done);
        } else {
            let is_neg = self.b.binop_imm(BinOp::Lt, nv, 0);
            let pos_blk = self.b.new_block();
            let neg_blk = self.b.new_block();
            let pos_ok = self.b.new_block();
            let neg_ok = self.b.new_block();
            let done = self.b.new_block();
            self.b.branch_zero(is_neg, pos_blk, neg_blk);
            self.b.switch_to(pos_blk);
            let in_pos = self.b.binop_imm(BinOp::Lt, nv, nbits);
            self.b.branch_zero(in_pos, done, pos_ok);
            self.b.switch_to(pos_ok);
            self.emit_wide_set_shl_or(tmp_addr, src_addr, nbits, words, nv);
            self.b.jmp(done);
            self.b.switch_to(neg_blk);
            let k = self.b.neg(nv);
            let in_neg = self.b.binop_imm(BinOp::Ult, k, nbits);
            self.b.branch_zero(in_neg, done, neg_ok);
            self.b.switch_to(neg_ok);
            self.emit_wide_set_shr_or(tmp_addr, src_addr, nbits, words, k);
            self.b.jmp(done);
            self.b.switch_to(done);
        }
        self.b.mcpy(dst_addr, tmp_addr, bytes, 8);
    }

    fn emit_wide_set_shl_or(
        &mut self,
        tmp_addr: ValueId,
        src_addr: ValueId,
        nbits: i64,
        words: u32,
        k: ValueId,
    ) {
        let ws = self.b.binop_imm(BinOp::Shru, k, 6);
        let bs = self.b.binop_imm(BinOp::And, k, 63);
        let w_total = self.b.imm(words as i64);
        let limit = self.b.binop(BinOp::Sub, w_total, ws);
        let idx_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let bs_zero = self.b.new_block();
        let bs_nz = self.b.new_block();
        let done = self.b.new_block();
        self.b.branch_zero(bs, bs_zero, bs_nz);

        // bs == 0: tmp[i + ws] |= src[i]
        self.b.switch_to(bs_zero);
        let h0 = self.b.new_block();
        let b0 = self.b.new_block();
        self.b.jmp(h0);
        self.b.switch_to(h0);
        let i0 = self.b.load_local(idx_slot, LoadKind::I64);
        let c0 = self.b.binop(BinOp::Ult, i0, limit);
        self.b.branch_zero(c0, done, b0);
        self.b.switch_to(b0);
        let off_s0 = self.b.binop_imm(BinOp::Shl, i0, 3);
        let sp0 = self.b.binop(BinOp::Add, src_addr, off_s0);
        let sw0 = self.b.load(sp0, LoadKind::I64);
        let di0 = self.b.binop(BinOp::Add, i0, ws);
        let off_d0 = self.b.binop_imm(BinOp::Shl, di0, 3);
        let dp0 = self.b.binop(BinOp::Add, tmp_addr, off_d0);
        let cur0 = self.b.load(dp0, LoadKind::I64);
        let or0 = self.b.binop(BinOp::Or, cur0, sw0);
        self.b.store(dp0, or0, StoreKind::I64);
        let next0 = self.b.binop_imm(BinOp::Add, i0, 1);
        self.b.store_local(idx_slot, next0, StoreKind::I64);
        self.b.jmp(h0);

        // bs != 0: inv_bs = 64 - bs in 1..63
        self.b.switch_to(bs_nz);
        let sixty4 = self.b.imm(64);
        let inv_bs = self.b.binop(BinOp::Sub, sixty4, bs);
        let h1 = self.b.new_block();
        let b1 = self.b.new_block();
        let hi_blk = self.b.new_block();
        let step1 = self.b.new_block();
        self.b.jmp(h1);
        self.b.switch_to(h1);
        let i1 = self.b.load_local(idx_slot, LoadKind::I64);
        let c1 = self.b.binop(BinOp::Ult, i1, limit);
        self.b.branch_zero(c1, done, b1);
        self.b.switch_to(b1);
        let off_s1 = self.b.binop_imm(BinOp::Shl, i1, 3);
        let sp1 = self.b.binop(BinOp::Add, src_addr, off_s1);
        let sw1 = self.b.load(sp1, LoadKind::I64);
        let di1 = self.b.binop(BinOp::Add, i1, ws);
        let off_d1 = self.b.binop_imm(BinOp::Shl, di1, 3);
        let dp1 = self.b.binop(BinOp::Add, tmp_addr, off_d1);
        let cur1 = self.b.load(dp1, LoadKind::I64);
        let lo_bits = self.b.binop(BinOp::Shl, sw1, bs);
        let or1 = self.b.binop(BinOp::Or, cur1, lo_bits);
        self.b.store(dp1, or1, StoreKind::I64);
        let next_di = self.b.binop_imm(BinOp::Add, di1, 1);
        let has_hi = self.b.binop_imm(BinOp::Ult, next_di, words as i64);
        self.b.branch_zero(has_hi, step1, hi_blk);
        self.b.switch_to(hi_blk);
        let off_hi = self.b.binop_imm(BinOp::Shl, next_di, 3);
        let dp_hi = self.b.binop(BinOp::Add, tmp_addr, off_hi);
        let cur_hi = self.b.load(dp_hi, LoadKind::I64);
        let hi_bits = self.b.binop(BinOp::Shru, sw1, inv_bs);
        let or_hi = self.b.binop(BinOp::Or, cur_hi, hi_bits);
        self.b.store(dp_hi, or_hi, StoreKind::I64);
        self.b.jmp(step1);
        self.b.switch_to(step1);
        let next1 = self.b.binop_imm(BinOp::Add, i1, 1);
        self.b.store_local(idx_slot, next1, StoreKind::I64);
        self.b.jmp(h1);

        self.b.switch_to(done);
        let rem_bits = (nbits % 64) as u32;
        if rem_bits != 0 {
            let last_off = ((words - 1) as i64) * 8;
            let lp = self.b.binop_imm(BinOp::Add, tmp_addr, last_off);
            let lw = self.b.load(lp, LoadKind::I64);
            let mask = ((1u64 << rem_bits) - 1) as i64;
            let masked = self.b.binop_imm(BinOp::And, lw, mask);
            self.b.store(lp, masked, StoreKind::I64);
        }
    }

    fn emit_wide_set_shr_or(
        &mut self,
        tmp_addr: ValueId,
        src_addr: ValueId,
        nbits: i64,
        words: u32,
        k: ValueId,
    ) {
        let ws = self.b.binop_imm(BinOp::Shru, k, 6);
        let bs = self.b.binop_imm(BinOp::And, k, 63);
        let rem_bits = (nbits % 64) as u32;
        let mask_top = |b: &mut SsaBuilder, i: ValueId, w: ValueId| -> ValueId {
            if rem_bits == 0 {
                return w;
            }
            let is_last = b.binop_imm(BinOp::Eq, i, (words - 1) as i64);
            let neg_last = b.neg(is_last);
            let clear_bits = !((1u64 << rem_bits) - 1) as i64;
            let clear_mask = b.binop_imm(BinOp::And, neg_last, clear_bits);
            let keep_mask = b.binop_imm(BinOp::Xor, clear_mask, -1);
            b.binop(BinOp::And, w, keep_mask)
        };
        let idx_slot = self.b.alloc_synthetic_local();
        self.b.store_local(idx_slot, ws, StoreKind::I64);
        let bs_zero = self.b.new_block();
        let bs_nz = self.b.new_block();
        let done = self.b.new_block();
        self.b.branch_zero(bs, bs_zero, bs_nz);

        // bs == 0: tmp[i - ws] |= src_masked[i]
        self.b.switch_to(bs_zero);
        let h0 = self.b.new_block();
        let b0 = self.b.new_block();
        self.b.jmp(h0);
        self.b.switch_to(h0);
        let i0 = self.b.load_local(idx_slot, LoadKind::I64);
        let c0 = self.b.binop_imm(BinOp::Ult, i0, words as i64);
        self.b.branch_zero(c0, done, b0);
        self.b.switch_to(b0);
        let off_s0 = self.b.binop_imm(BinOp::Shl, i0, 3);
        let sp0 = self.b.binop(BinOp::Add, src_addr, off_s0);
        let sw0 = self.b.load(sp0, LoadKind::I64);
        let sw0 = mask_top(self.b, i0, sw0);
        let di0 = self.b.binop(BinOp::Sub, i0, ws);
        let off_d0 = self.b.binop_imm(BinOp::Shl, di0, 3);
        let dp0 = self.b.binop(BinOp::Add, tmp_addr, off_d0);
        let cur0 = self.b.load(dp0, LoadKind::I64);
        let or0 = self.b.binop(BinOp::Or, cur0, sw0);
        self.b.store(dp0, or0, StoreKind::I64);
        let next0 = self.b.binop_imm(BinOp::Add, i0, 1);
        self.b.store_local(idx_slot, next0, StoreKind::I64);
        self.b.jmp(h0);

        // bs != 0: inv_bs = 64 - bs in 1..63
        self.b.switch_to(bs_nz);
        let sixty4 = self.b.imm(64);
        let inv_bs = self.b.binop(BinOp::Sub, sixty4, bs);
        let h1 = self.b.new_block();
        let b1 = self.b.new_block();
        let lo_blk = self.b.new_block();
        let step1 = self.b.new_block();
        self.b.jmp(h1);
        self.b.switch_to(h1);
        let i1 = self.b.load_local(idx_slot, LoadKind::I64);
        let c1 = self.b.binop_imm(BinOp::Ult, i1, words as i64);
        self.b.branch_zero(c1, done, b1);
        self.b.switch_to(b1);
        let off_s1 = self.b.binop_imm(BinOp::Shl, i1, 3);
        let sp1 = self.b.binop(BinOp::Add, src_addr, off_s1);
        let sw1 = self.b.load(sp1, LoadKind::I64);
        let sw1 = mask_top(self.b, i1, sw1);
        let di1 = self.b.binop(BinOp::Sub, i1, ws);
        let off_d1 = self.b.binop_imm(BinOp::Shl, di1, 3);
        let dp1 = self.b.binop(BinOp::Add, tmp_addr, off_d1);
        let cur1 = self.b.load(dp1, LoadKind::I64);
        let hi_bits = self.b.binop(BinOp::Shru, sw1, bs);
        let or1 = self.b.binop(BinOp::Or, cur1, hi_bits);
        self.b.store(dp1, or1, StoreKind::I64);
        let has_lo = self.b.binop(BinOp::Ugt, i1, ws);
        self.b.branch_zero(has_lo, step1, lo_blk);
        self.b.switch_to(lo_blk);
        let prev_di = self.b.binop_imm(BinOp::Sub, di1, 1);
        let off_lo = self.b.binop_imm(BinOp::Shl, prev_di, 3);
        let dp_lo = self.b.binop(BinOp::Add, tmp_addr, off_lo);
        let cur_lo = self.b.load(dp_lo, LoadKind::I64);
        let lo_bits = self.b.binop(BinOp::Shl, sw1, inv_bs);
        let or_lo = self.b.binop(BinOp::Or, cur_lo, lo_bits);
        self.b.store(dp_lo, or_lo, StoreKind::I64);
        self.b.jmp(step1);
        self.b.switch_to(step1);
        let next1 = self.b.binop_imm(BinOp::Add, i1, 1);
        self.b.store_local(idx_slot, next1, StoreKind::I64);
        self.b.jmp(h1);

        self.b.switch_to(done);
    }

    fn word_subset(&mut self, left: ValueId, right: ValueId) -> ValueId {
        let inv = self.b.binop_imm(BinOp::Xor, right, -1);
        let rem = self.b.binop(BinOp::And, left, inv);
        self.b.binop_imm(BinOp::Eq, rem, 0)
    }

    pub(super) fn emit_set_cmp(
        &mut self,
        op: TypedBinaryOp,
        left: ValueId,
        right: ValueId,
        ty: M2TypeId,
    ) -> ValueId {
        use TypedBinaryOp::*;
        // The operands have already been evaluated in source order.
        let (op, left, right) = match op {
            SetSuperset => (SetSubset, right, left),
            SetStrictSuperset => (SetStrictSubset, right, left),
            _ => (op, left, right),
        };
        let (_, _, words) = self.set_layout(ty);
        if words > 1 {
            return self.emit_wide_set_cmp(op, left, right, words);
        }
        match op {
            SetEq => self.b.binop(BinOp::Eq, left, right),
            SetNe => self.b.binop(BinOp::Ne, left, right),
            SetSubset => self.word_subset(left, right),
            SetStrictSubset => {
                let subset = self.word_subset(left, right);
                let different = self.b.binop(BinOp::Ne, left, right);
                self.b.binop(BinOp::And, subset, different)
            }
            _ => unreachable!("expected a set comparison"),
        }
    }

    fn emit_wide_set_cmp(
        &mut self,
        op: TypedBinaryOp,
        laddr: ValueId,
        raddr: ValueId,
        words: u32,
    ) -> ValueId {
        let idx_slot = self.b.alloc_synthetic_local();
        let res_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        let one = self.b.imm(1);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        // Strict inclusion needs at least one unequal word and no word
        // violating inclusion. Track both in one pass over the set.
        let strict = op == TypedBinaryOp::SetStrictSubset;
        let init_val = if strict || op == TypedBinaryOp::SetNe {
            zero
        } else {
            one
        };
        self.b.store_local(res_slot, init_val, StoreKind::I8);
        let head = self.b.new_block();
        let body = self.b.new_block();
        let fail = self.b.new_block();
        let step = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let cond = self.b.binop_imm(BinOp::Ult, i, words as i64);
        self.b.branch_zero(cond, exit, body);
        self.b.switch_to(body);
        let off = self.b.binop_imm(BinOp::Shl, i, 3);
        let lp = self.b.binop(BinOp::Add, laddr, off);
        let rp = self.b.binop(BinOp::Add, raddr, off);
        let lw = self.b.load(lp, LoadKind::I64);
        let rw = self.b.load(rp, LoadKind::I64);
        let ok = match op {
            TypedBinaryOp::SetEq | TypedBinaryOp::SetNe => self.b.binop(BinOp::Eq, lw, rw),
            TypedBinaryOp::SetSubset | TypedBinaryOp::SetStrictSubset => self.word_subset(lw, rw),
            _ => unreachable!("expected a set comparison"),
        };
        self.b.branch_zero(ok, fail, step);
        self.b.switch_to(fail);
        let fail_val = if op == TypedBinaryOp::SetNe {
            one
        } else {
            zero
        };
        self.b.store_local(res_slot, fail_val, StoreKind::I8);
        self.b.jmp(exit);
        self.b.switch_to(step);
        if strict {
            let seen = self.b.load_local(res_slot, LoadKind::U8);
            let different = self.b.binop(BinOp::Ne, lw, rw);
            let seen = self.b.binop(BinOp::Or, seen, different);
            self.b.store_local(res_slot, seen, StoreKind::I8);
        }
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
        self.b.load_local(res_slot, LoadKind::U8)
    }

    pub(super) fn emit_wide_set_in(
        &mut self,
        elem: ValueId,
        base: ValueId,
        low: i128,
        high: i128,
    ) -> ValueId {
        let res_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(res_slot, zero, StoreKind::I8);
        let idx = if low == 0 {
            elem
        } else {
            self.b.binop_imm(BinOp::Sub, elem, low as i64)
        };
        let in_range = self.b.binop_imm(BinOp::Ule, idx, (high - low) as i64);
        let do_blk = self.b.new_block();
        let merge = self.b.new_block();
        self.b.branch_zero(in_range, merge, do_blk);
        self.b.switch_to(do_blk);
        let word_idx = self.b.binop_imm(BinOp::Shru, idx, 6);
        let byte_off = self.b.binop_imm(BinOp::Shl, word_idx, 3);
        let waddr = self.b.binop(BinOp::Add, base, byte_off);
        let bit_idx = self.b.binop_imm(BinOp::And, idx, 63);
        let w = self.b.load(waddr, LoadKind::I64);
        let shifted = self.b.binop(BinOp::Shru, w, bit_idx);
        let bit = self.b.binop_imm(BinOp::And, shifted, 1);
        self.b.store_local(res_slot, bit, StoreKind::I8);
        self.b.jmp(merge);
        self.b.switch_to(merge);
        self.b.load_local(res_slot, LoadKind::U8)
    }
}
