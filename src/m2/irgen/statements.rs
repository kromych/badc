//! Statement lowering, assignment and aggregate stores.

use super::{
    BinOp, FuncIrGen, LoadKind, LocalStorage, M2TypeId, M2TypeKind, ParamStorage, StoreKind,
    TypedAsmArg, TypedBinaryOp, TypedExpr, TypedExprKind, TypedLValue, TypedLValueKind, TypedStmt,
    TypedStmtKind, TypedUnaryOp, ValueId, Vec, load_kind_for, store_kind_for,
};

impl<'m, 'a, 'b> FuncIrGen<'m, 'a, 'b> {
    pub(super) fn emit_stmts(&mut self, stmts: &[TypedStmt]) {
        for s in stmts {
            if !self.b.is_block_open() {
                break;
            }
            self.emit_stmt(s);
        }
    }

    fn emit_stmt(&mut self, stmt: &TypedStmt) {
        self.set_line(stmt.line, stmt.span);
        match &stmt.kind {
            TypedStmtKind::Assign { target, value } => {
                self.emit_assign(target, value);
            }
            TypedStmtKind::Call {
                callee,
                args,
                return_ty,
            } => {
                let _ = self.emit_call(callee, args, *return_ty);
            }
            TypedStmtKind::If {
                cond,
                then_body,
                elsifs,
                else_body,
            } => {
                let merge = self.b.new_block();
                let mut cur_cond = self.emit_expr(cond);
                let mut then_blk = self.b.new_block();
                let mut next_blk = self.b.new_block();
                self.b.branch_zero(cur_cond, next_blk, then_blk);
                self.b.switch_to(then_blk);
                self.emit_stmts(then_body);
                if self.b.is_block_open() {
                    self.b.jmp(merge);
                }
                for (ec, eb) in elsifs {
                    self.b.switch_to(next_blk);
                    cur_cond = self.emit_expr(ec);
                    then_blk = self.b.new_block();
                    next_blk = self.b.new_block();
                    self.b.branch_zero(cur_cond, next_blk, then_blk);
                    self.b.switch_to(then_blk);
                    self.emit_stmts(eb);
                    if self.b.is_block_open() {
                        self.b.jmp(merge);
                    }
                }
                self.b.switch_to(next_blk);
                if let Some(eb) = else_body {
                    self.emit_stmts(eb);
                }
                if self.b.is_block_open() {
                    self.b.jmp(merge);
                }
                self.b.switch_to(merge);
            }
            TypedStmtKind::Case {
                expr,
                branches,
                else_body,
            } => {
                let sel = self.emit_expr(expr);
                let signed = self.types().is_signed_int(expr.ty);
                let merge = self.b.new_block();
                let mut arm_blocks = Vec::with_capacity(branches.len());
                for _ in branches {
                    arm_blocks.push(self.b.new_block());
                }
                let else_blk = self.b.new_block();

                for (i, br) in branches.iter().enumerate() {
                    let mut cond: Option<ValueId> = None;
                    for &(lo, hi) in &br.labels {
                        let c = if lo == hi {
                            self.b.binop_imm(BinOp::Eq, sel, lo as i64)
                        } else {
                            let ge_op = if signed { BinOp::Ge } else { BinOp::Uge };
                            let le_op = if signed { BinOp::Le } else { BinOp::Ule };
                            let c1 = self.b.binop_imm(ge_op, sel, lo as i64);
                            let c2 = self.b.binop_imm(le_op, sel, hi as i64);
                            self.b.binop(BinOp::And, c1, c2)
                        };
                        cond = Some(match cond {
                            Some(prev) => self.b.binop(BinOp::Or, prev, c),
                            None => c,
                        });
                    }
                    if let Some(c) = cond {
                        let next_test = self.b.new_block();
                        self.b.branch_nonzero(c, arm_blocks[i], next_test);
                        self.b.switch_to(next_test);
                    }
                }
                self.b.jmp(else_blk);

                for (i, br) in branches.iter().enumerate() {
                    self.b.switch_to(arm_blocks[i]);
                    self.emit_stmts(&br.body);
                    if self.b.is_block_open() {
                        self.b.jmp(merge);
                    }
                }
                self.b.switch_to(else_blk);
                if let Some(eb) = else_body {
                    self.emit_stmts(eb);
                } else if self.module.runtime_checks {
                    self.emit_runtime_trap(2, "unmatched CASE selector");
                }
                if self.b.is_block_open() {
                    self.b.jmp(merge);
                }
                self.b.switch_to(merge);
            }
            TypedStmtKind::While { cond, body } => {
                let head = self.b.new_block();
                let body_blk = self.b.new_block();
                let exit = self.b.new_block();
                self.b.jmp(head);
                self.b.switch_to(head);
                let c = self.emit_expr(cond);
                self.b.branch_zero(c, exit, body_blk);
                self.b.switch_to(body_blk);
                self.emit_stmts(body);
                if self.b.is_block_open() {
                    self.b.jmp(head);
                }
                self.b.switch_to(exit);
            }
            TypedStmtKind::Repeat { body, until } => {
                let body_blk = self.b.new_block();
                let exit = self.b.new_block();
                self.b.jmp(body_blk);
                self.b.switch_to(body_blk);
                self.emit_stmts(body);
                if self.b.is_block_open() {
                    let c = self.emit_expr(until);
                    self.b.branch_nonzero(c, exit, body_blk);
                }
                self.b.switch_to(exit);
            }
            TypedStmtKind::Loop { body } => {
                let head = self.b.new_block();
                let exit = self.b.new_block();
                self.b.jmp(head);
                self.b.switch_to(head);
                self.loop_exits.push(exit);
                self.emit_stmts(body);
                self.loop_exits.pop();
                if self.b.is_block_open() {
                    self.b.jmp(head);
                }
                self.b.switch_to(exit);
            }
            TypedStmtKind::For {
                var,
                var_ty,
                start,
                end,
                step,
                body,
            } => {
                let start_v = self.emit_expr(start);
                let end_v = self.emit_expr(end);
                let cur_slot = self.b.alloc_synthetic_local();
                self.b.store_local(cur_slot, start_v, StoreKind::I64);

                let signed = self.types().is_signed_int(*var_ty);
                let body_blk = self.b.new_block();
                let exit = self.b.new_block();
                // Only the hidden 64-bit index steps past the last iteration.
                let max = if signed { i64::MAX } else { u64::MAX as i64 };
                let count_up = *step == 1
                    && match self.b.peek_const(end_v, 8) {
                        Some(v) => v != max,
                        None => load_kind_for(self.types(), *var_ty) != LoadKind::I64,
                    };
                let head = if count_up {
                    let stop = self.b.binop_imm(BinOp::Add, end_v, 1);
                    let head = self.b.new_block();
                    self.b.jmp(head);
                    self.b.switch_to(head);
                    let cur = self.b.load_local(cur_slot, LoadKind::I64);
                    let op = if signed { BinOp::Lt } else { BinOp::Ult };
                    let more = self.b.binop(op, cur, stop);
                    self.b.branch_zero(more, exit, body_blk);
                    Some(head)
                } else {
                    let op = match (*step > 0, signed) {
                        (true, true) => BinOp::Le,
                        (true, false) => BinOp::Ule,
                        (false, true) => BinOp::Ge,
                        (false, false) => BinOp::Uge,
                    };
                    let enter = self.b.binop(op, start_v, end_v);
                    self.b.branch_zero(enter, exit, body_blk);
                    None
                };

                self.b.switch_to(body_blk);
                let cur = self.b.load_local(cur_slot, LoadKind::I64);
                self.store_lvalue_scalar(var, cur);
                self.emit_stmts(body);
                if self.b.is_block_open() {
                    if step.unsigned_abs() > u64::MAX as u128 {
                        self.b.jmp(exit);
                    } else {
                        let cur = self.b.load_local(cur_slot, LoadKind::I64);
                        if head.is_none() {
                            // Unsigned remaining distance prevents wrap at MAX(T) / MIN(T).
                            let (rem, abs_step) = if *step > 0 {
                                (self.b.binop(BinOp::Sub, end_v, cur), *step as i64)
                            } else {
                                (self.b.binop(BinOp::Sub, cur, end_v), (-*step) as i64)
                            };
                            let more = self.b.binop_imm(BinOp::Uge, rem, abs_step);
                            let step_blk = self.b.new_block();
                            self.b.branch_zero(more, exit, step_blk);
                            self.b.switch_to(step_blk);
                        }
                        let next = self.b.binop_imm(BinOp::Add, cur, *step as i64);
                        self.b.store_local(cur_slot, next, StoreKind::I64);
                        self.b.jmp(head.unwrap_or(body_blk));
                    }
                }
                self.b.switch_to(exit);
            }
            TypedStmtKind::With {
                target,
                base_local,
                body,
            } => {
                let addr = self.emit_lvalue_addr(target);
                match self.local_slots[base_local.index()] {
                    LocalStorage::Scalar(slot) => {
                        self.b.store_local(slot, addr, StoreKind::I64);
                    }
                    LocalStorage::Captured(off) => {
                        let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                        let dst = self.b.binop_imm(BinOp::Add, cf, off as i64);
                        self.b.store(dst, addr, StoreKind::I64);
                    }
                    LocalStorage::Aggregate(_) => unreachable!(),
                }
                self.emit_stmts(body);
            }
            TypedStmtKind::Exit => {
                if let Some(&exit) = self.loop_exits.last() {
                    self.b.jmp(exit);
                }
            }
            TypedStmtKind::Return(opt) => {
                if let Some((_, fini_block)) = self.main_exit {
                    if self.in_except {
                        self.emit_restore_outer_exc();
                    }
                    self.b.jmp(fini_block);
                } else if let Some(expr) = opt {
                    if let Some(dst) = self.aggregate_result() {
                        self.emit_assign_aggregate(dst, expr);
                        if self.in_except {
                            self.emit_restore_outer_exc();
                        }
                        self.emit_restore_prot();
                        self.b.return_(dst);
                    } else {
                        let val = self.emit_expr(expr);
                        if let Some(rty) = self.proc.return_type {
                            self.emit_subrange_check(val, rty);
                        }
                        if self.in_except {
                            self.emit_restore_outer_exc();
                        }
                        self.emit_restore_prot();
                        self.b.return_(val);
                    }
                } else {
                    if self.in_except {
                        self.emit_restore_outer_exc();
                    }
                    self.emit_restore_prot();
                    self.b.return_none();
                }
            }
            TypedStmtKind::Retry => {
                self.emit_restore_outer_exc();
                if let Some(bs) = self.body_start {
                    self.b.jmp(bs);
                }
            }
            TypedStmtKind::Inc { target, amount } | TypedStmtKind::Dec { target, amount } => {
                let is_inc = matches!(stmt.kind, TypedStmtKind::Inc { .. });
                let delta = match amount {
                    Some(a) => self.emit_expr(a),
                    None => self.b.imm(1),
                };
                let target_ty = target.ty;
                self.emit_lvalue_rmw(target, |this, cur| {
                    this.emit_checked_inc_dec(cur, delta, target_ty, is_inc)
                });
            }
            TypedStmtKind::Incl { target, elem, low }
            | TypedStmtKind::Excl { target, elem, low } => {
                let is_incl = matches!(stmt.kind, TypedStmtKind::Incl { .. });
                let ev = self.emit_expr(elem);
                let shift = if *low == 0 {
                    ev
                } else {
                    self.b.binop_imm(BinOp::Sub, ev, *low as i64)
                };
                let (slo, shi, words) = self.set_layout(target.ty);
                let max_idx = (shi - slo) as i64;
                if words > 1 {
                    let base = self.emit_lvalue_addr(target);
                    let in_range = self.b.binop_imm(BinOp::Ule, shift, max_idx);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set element out of range");
                        self.emit_wide_set_rmw_bit(base, shift, is_incl);
                    } else {
                        let do_blk = self.b.new_block();
                        let merge = self.b.new_block();
                        self.b.branch_zero(in_range, merge, do_blk);
                        self.b.switch_to(do_blk);
                        self.emit_wide_set_rmw_bit(base, shift, is_incl);
                        self.b.jmp(merge);
                        self.b.switch_to(merge);
                    }
                } else {
                    let in_range = self.b.binop_imm(BinOp::Ule, shift, max_idx);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set element out of range");
                        let one = self.b.imm(1);
                        let bit = self.b.binop(BinOp::Shl, one, shift);
                        self.emit_lvalue_rmw(target, |this, cur| {
                            if is_incl {
                                this.b.binop(BinOp::Or, cur, bit)
                            } else {
                                let mask = this.b.binop_imm(BinOp::Xor, bit, -1);
                                this.b.binop(BinOp::And, cur, mask)
                            }
                        });
                    } else {
                        let do_blk = self.b.new_block();
                        let merge = self.b.new_block();
                        self.b.branch_zero(in_range, merge, do_blk);
                        self.b.switch_to(do_blk);
                        let one = self.b.imm(1);
                        let bit = self.b.binop(BinOp::Shl, one, shift);
                        self.emit_lvalue_rmw(target, |this, cur| {
                            if is_incl {
                                this.b.binop(BinOp::Or, cur, bit)
                            } else {
                                let mask = this.b.binop_imm(BinOp::Xor, bit, -1);
                                this.b.binop(BinOp::And, cur, mask)
                            }
                        });
                        self.b.jmp(merge);
                        self.b.switch_to(merge);
                    }
                }
            }
            TypedStmtKind::Halt(opt_code) => {
                let code = match opt_code {
                    Some(e) => self.emit_expr(e),
                    None => self.b.imm(1),
                };
                if let Some(es) = self.module.exc_state {
                    let z = self.b.imm(0);
                    let a = self.b.imm_data(es.active);
                    self.b.store(a, z, StoreKind::I8);
                    let h = self.b.imm_data(es.handling);
                    self.b.store(h, z, StoreKind::I8);
                }
                if let Some(ts) = self.module.term_state {
                    let one = self.b.imm(1);
                    let h_addr = self.b.imm_data(ts.halted);
                    self.b.store(h_addr, one, StoreKind::I8);
                }
                if let Some((exit_slot, fini_block)) = self.main_exit {
                    self.b.store_local(exit_slot, code, StoreKind::I32);
                    self.b.jmp(fini_block);
                } else {
                    self.emit_run_finally_procs(None);
                    self.emit_libc_exit(code);
                }
            }
            TypedStmtKind::MemFill { addr, val, len } => {
                let base = self.emit_expr(addr);
                let byte = self.emit_expr(val);
                let count = self.emit_expr(len);
                let ptr_slot = self.b.alloc_synthetic_local();
                let rem_slot = self.b.alloc_synthetic_local();
                self.b.store_local(ptr_slot, base, StoreKind::I64);
                self.b.store_local(rem_slot, count, StoreKind::I64);
                let head = self.b.new_block();
                let body = self.b.new_block();
                let done = self.b.new_block();
                self.b.jmp(head);
                self.b.switch_to(head);
                let rem = self.b.load_local(rem_slot, LoadKind::I64);
                let has_more = self.b.binop_imm(BinOp::Ne, rem, 0);
                self.b.branch_zero(has_more, done, body);
                self.b.switch_to(body);
                let cur = self.b.load_local(ptr_slot, LoadKind::I64);
                self.b.store(cur, byte, StoreKind::I8);
                let next_ptr = self.b.binop_imm(BinOp::Add, cur, 1);
                self.b.store_local(ptr_slot, next_ptr, StoreKind::I64);
                let next_rem = self.b.binop_imm(BinOp::Sub, rem, 1);
                self.b.store_local(rem_slot, next_rem, StoreKind::I64);
                self.b.jmp(head);
                self.b.switch_to(done);
            }
            TypedStmtKind::Seq(stmts) => {
                self.emit_stmts(stmts);
            }
            TypedStmtKind::Asm { code, args } => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(match a {
                        TypedAsmArg::Address(lv) => self.emit_lvalue_addr(lv),
                        TypedAsmArg::Value(e) => self.emit_expr(e),
                    });
                }
                self.b.inline_asm(code.0.clone(), vals);
            }
        }
    }

    pub(super) fn emit_subrange_check(&mut self, v: ValueId, dst_ty: M2TypeId) {
        if !self.module.runtime_checks {
            return;
        }
        let resolved = self.types().resolve_opaque(dst_ty);
        if let M2TypeKind::Subrange {
            base, low, high, ..
        } = self.types().get(resolved).kind
        {
            let signed = self.types().is_signed_int(base);
            let (ge_op, le_op) = if signed {
                (BinOp::Ge, BinOp::Le)
            } else {
                (BinOp::Uge, BinOp::Ule)
            };
            let c1 = self.b.binop_imm(ge_op, v, low as i64);
            let c2 = self.b.binop_imm(le_op, v, high as i64);
            let ok = self.b.binop(BinOp::And, c1, c2);
            self.emit_guard(ok, 1, "value out of subrange bounds");
        }
    }

    fn emit_lvalue_rmw<F>(&mut self, target: &TypedLValue, update: F)
    where
        F: FnOnce(&mut Self, ValueId) -> ValueId,
    {
        if let Some(field) = target.packed() {
            // The base may contain an index expression with side effects.
            let addr = self.emit_lvalue_addr(target);
            let cur = self.load_packed(addr, field);
            let next = update(self, cur);
            return self.store_packed(addr, field, next);
        }
        match &target.kind {
            TypedLValueKind::Local(lid)
                if matches!(self.local_slots[lid.index()], LocalStorage::Scalar(_)) =>
            {
                let cur = self.load_lvalue_scalar(target);
                let next = update(self, cur);
                self.store_lvalue_scalar(target, next);
            }
            TypedLValueKind::Param {
                id: pid,
                is_var: false,
            } if matches!(self.param_slots[pid.index()], ParamStorage::Scalar(_)) => {
                let cur = self.load_lvalue_scalar(target);
                let next = update(self, cur);
                self.store_lvalue_scalar(target, next);
            }
            _ => {
                let addr = self.emit_lvalue_addr(target);
                let lk = load_kind_for(self.types(), target.ty);
                let cur = self.b.load(addr, lk);
                let next = update(self, cur);
                let sk = store_kind_for(self.types(), target.ty);
                let next = if matches!(sk, StoreKind::F32) && !self.b.is_f32(next) {
                    self.b.fp_narrow_to_f32(next)
                } else {
                    next
                };
                self.b.store(addr, next, sk);
            }
        }
    }

    pub(super) fn emit_wide_set_rmw_bit(&mut self, base: ValueId, shift: ValueId, is_incl: bool) {
        let word_idx = self.b.binop_imm(BinOp::Shru, shift, 6);
        let byte_off = self.b.binop_imm(BinOp::Shl, word_idx, 3);
        let waddr = self.b.binop(BinOp::Add, base, byte_off);
        let bit_idx = self.b.binop_imm(BinOp::And, shift, 63);
        let one = self.b.imm(1);
        let bit = self.b.binop(BinOp::Shl, one, bit_idx);
        let cur = self.b.load(waddr, LoadKind::I64);
        let updated = if is_incl {
            self.b.binop(BinOp::Or, cur, bit)
        } else {
            let mask = self.b.binop_imm(BinOp::Xor, bit, -1);
            self.b.binop(BinOp::And, cur, mask)
        };
        self.b.store(waddr, updated, StoreKind::I64);
    }

    /// Store an aggregate expression into `dst_addr`, staging aliasing RHS
    /// constructors/calls through a temporary slot so reads from `dst_addr`
    /// observe pre-assignment values.
    fn emit_assign_aggregate(&mut self, dst_addr: ValueId, value: &TypedExpr) {
        let may_alias = matches!(
            &value.kind,
            TypedExprKind::RecordCtor { .. }
                | TypedExprKind::ArrayCtor { .. }
                | TypedExprKind::ComplexCtor { .. }
                | TypedExprKind::SetCtor { .. }
                | TypedExprKind::Call { .. }
        );
        if may_alias {
            let tmp_addr = self.emit_temp_aggregate(value);
            let resolved = self.types().resolve_opaque(value.ty);
            let t = self.types().get(resolved);
            self.b
                .mcpy(dst_addr, tmp_addr, t.size as i64, t.align.max(1) as u32);
        } else {
            self.emit_store_aggregate(dst_addr, value);
        }
    }

    fn emit_assign(&mut self, target: &TypedLValue, value: &TypedExpr) {
        let dst_ty = self.types().resolve_opaque(target.ty);
        if self.types().is_aggregate(dst_ty) {
            let dst_addr = self.emit_lvalue_addr(target);
            self.emit_assign_aggregate(dst_addr, value);
        } else {
            let v = self.emit_expr(value);
            self.emit_subrange_check(v, dst_ty);
            self.store_lvalue_scalar(target, v);
        }
    }

    pub(super) fn emit_store_aggregate(&mut self, dst_addr: ValueId, value: &TypedExpr) {
        let resolved = self.types().resolve_opaque(value.ty);
        match &value.kind {
            TypedExprKind::Char(c) => {
                let dst_len = match self.types().get(resolved).kind {
                    M2TypeKind::Array { len, .. } => len as usize,
                    _ => 1,
                };
                let b0 = self.b.imm(*c as i64);
                self.b.store(dst_addr, b0, StoreKind::I8);
                if dst_len > 1 {
                    let next = self.b.binop_imm(BinOp::Add, dst_addr, 1);
                    self.b.mzero(next, (dst_len - 1) as i64, 1);
                }
            }
            TypedExprKind::String(s) => {
                let src = self.module.intern_string(s);
                let src_addr = self.b.imm_data(src);
                let dst_len = match self.types().get(resolved).kind {
                    M2TypeKind::Array { len, .. } => len as usize,
                    _ => s.len(),
                };
                let copy_len = if s.len() < dst_len {
                    s.len() + 1
                } else {
                    dst_len
                };
                if copy_len > 0 {
                    self.b.mcpy(dst_addr, src_addr, copy_len as i64, 1);
                }
                if dst_len > copy_len {
                    let tail = self.b.binop_imm(BinOp::Add, dst_addr, copy_len as i64);
                    self.b.mzero(tail, (dst_len - copy_len) as i64, 1);
                }
            }
            TypedExprKind::ConstAggregate(bytes) => {
                let t = self.types().get(resolved);
                let off = self
                    .module
                    .alloc_data(bytes, (t.align as usize).max(8), true);
                let src_addr = self.b.imm_data(off);
                self.b
                    .mcpy(dst_addr, src_addr, t.size as i64, t.align.max(1) as u32);
            }
            TypedExprKind::Load(src_lv) => {
                let src_addr = self.emit_lvalue_addr(src_lv);
                let t = self.types().get(resolved);
                self.b
                    .mcpy(dst_addr, src_addr, t.size as i64, t.align.max(1) as u32);
            }
            TypedExprKind::Call { callee, args } => {
                self.emit_call_raw(
                    callee,
                    args,
                    value.ty,
                    super::calls::ResultPlace::Destination(dst_addr),
                );
            }
            TypedExprKind::Convert {
                expr: inner,
                from,
                to,
            } if self.types().complex_width(*from).is_some()
                && self.types().complex_width(*to).is_some() =>
            {
                let from_rw = self.types().complex_width(*from).unwrap();
                let to_rw = self.types().complex_width(*to).unwrap();
                let src_addr = self.emit_expr(inner);
                let (re, im) = self.complex_parts(from_rw, src_addr);
                let re = self.real_convert(re, from_rw, to_rw);
                let im = self.real_convert(im, from_rw, to_rw);
                self.store_complex(to_rw, dst_addr, re, im);
            }
            TypedExprKind::Convert {
                expr: inner,
                from,
                to,
            } if self.types().base_type(*from) == self.types().ty_char
                && matches!(
                    self.types().get(self.types().resolve_opaque(*to)).kind,
                    M2TypeKind::Array { elem, .. } if self.types().base_type(elem) == self.types().ty_char
                ) =>
            {
                let dst_len = match self.types().get(self.types().resolve_opaque(*to)).kind {
                    M2TypeKind::Array { len, .. } => len as usize,
                    _ => 1,
                };
                let b0 = self.emit_expr(inner);
                self.b.store(dst_addr, b0, StoreKind::I8);
                if dst_len > 1 {
                    let next = self.b.binop_imm(BinOp::Add, dst_addr, 1);
                    self.b.mzero(next, (dst_len - 1) as i64, 1);
                }
            }
            TypedExprKind::BitCast {
                expr: inner,
                from,
                to,
            } => {
                let dst_t = self.types().get(self.types().resolve_opaque(*to));
                let dst_sz = dst_t.size;
                let dst_al = dst_t.align.max(1) as u32;
                let src_res = self.types().resolve_opaque(*from);
                let src_t = self.types().get(src_res);
                let src_sz = src_t.size;
                let tmp_sz = dst_sz.max(src_sz).max(8);
                let tmp_al = dst_t.align.max(src_t.align).max(8);
                let slot = self.b.alloc_synthetic_struct(tmp_sz as i64, tmp_al as i64);
                let tmp = self.b.local_addr(slot);
                self.b.mzero(tmp, tmp_sz as i64, tmp_al as u32);
                if self.types().is_aggregate(src_res) {
                    self.emit_store_aggregate(tmp, inner);
                } else {
                    let v = self.emit_expr(inner);
                    let sk = store_kind_for(self.types(), src_res);
                    let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                        self.b.fp_narrow_to_f32(v)
                    } else {
                        v
                    };
                    self.b.store(tmp, v, sk);
                }
                self.b.mcpy(dst_addr, tmp, dst_sz as i64, dst_al);
            }
            TypedExprKind::ComplexCtor { re, im } => {
                let rw = self.types().complex_width(resolved).unwrap();
                let rv = self.emit_expr(re);
                let rv = self.real_convert(rv, self.types().real_width(re.ty).unwrap(), rw);
                let iv = self.emit_expr(im);
                let iv = self.real_convert(iv, self.types().real_width(im.ty).unwrap(), rw);
                self.store_complex(rw, dst_addr, rv, iv);
            }
            TypedExprKind::Unary {
                op: TypedUnaryOp::ComplexNeg,
                operand,
            } => {
                let rw = self.types().complex_width(resolved).unwrap();
                let src = self.emit_expr(operand);
                let (re, im) = self.complex_parts(rw, src);
                let re = self.real_sign(rw, re, false);
                let im = self.real_sign(rw, im, false);
                self.store_complex(rw, dst_addr, re, im);
            }
            TypedExprKind::Binary {
                op:
                    op @ (TypedBinaryOp::ComplexAdd
                    | TypedBinaryOp::ComplexSub
                    | TypedBinaryOp::ComplexMul
                    | TypedBinaryOp::ComplexDiv),
                lhs,
                rhs,
            } => {
                self.emit_complex_binop_into(*op, lhs, rhs, resolved, dst_addr);
            }
            TypedExprKind::SetCtor { low, elements } if self.types().is_wide_set(resolved) => {
                self.emit_wide_set_ctor_into(*low, elements, resolved, dst_addr);
            }
            TypedExprKind::Binary {
                op:
                    op @ (TypedBinaryOp::SetUnion
                    | TypedBinaryOp::SetDiff
                    | TypedBinaryOp::SetInter
                    | TypedBinaryOp::SetSymDiff),
                lhs,
                rhs,
            } if self.types().is_wide_set(resolved) => {
                self.emit_wide_set_binop_into(*op, lhs, rhs, resolved, dst_addr);
            }
            TypedExprKind::Unary {
                op: TypedUnaryOp::SetComplement,
                operand,
            } if self.types().is_wide_set(resolved) => {
                self.emit_wide_set_complement_into(operand, resolved, dst_addr);
            }
            TypedExprKind::SetShift {
                set,
                shift,
                bits,
                rotate,
            } if self.types().is_wide_set(resolved) => {
                self.emit_wide_set_shift_into(set, shift, *bits, *rotate, resolved, dst_addr);
            }
            TypedExprKind::RecordCtor { fields } => {
                let t = self.types().get(resolved);
                self.b.mzero(dst_addr, t.size as i64, t.align.max(1) as u32);
                for (off, fty, packed, fexpr) in fields {
                    let faddr = if *off == 0 {
                        dst_addr
                    } else {
                        self.b.binop_imm(BinOp::Add, dst_addr, *off as i64)
                    };
                    if self.types().is_aggregate(*fty) {
                        self.emit_store_aggregate(faddr, fexpr);
                    } else {
                        let v = self.emit_expr(fexpr);
                        self.emit_subrange_check(v, *fty);
                        if let Some(field) = packed {
                            self.store_packed(faddr, *field, v);
                            continue;
                        }
                        let sk = store_kind_for(self.types(), *fty);
                        let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                            self.b.fp_narrow_to_f32(v)
                        } else {
                            v
                        };
                        self.b.store(faddr, v, sk);
                    }
                }
            }
            TypedExprKind::ArrayCtor {
                elem_ty,
                elem_stride,
                elements,
            } => {
                let mut idx = 0u64;
                for (val_expr, count) in elements {
                    if *count == 0 {
                        continue;
                    }
                    let is_agg = self.types().is_aggregate(*elem_ty);
                    if !is_agg {
                        let v = self.emit_expr(val_expr);
                        self.emit_subrange_check(v, *elem_ty);
                        let sk = store_kind_for(self.types(), *elem_ty);
                        let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                            self.b.fp_narrow_to_f32(v)
                        } else {
                            v
                        };
                        for _ in 0..*count {
                            let off = (idx * *elem_stride) as i64;
                            let eaddr = if off == 0 {
                                dst_addr
                            } else {
                                self.b.binop_imm(BinOp::Add, dst_addr, off)
                            };
                            self.b.store(eaddr, v, sk);
                            idx += 1;
                        }
                    } else {
                        let first_off = (idx * *elem_stride) as i64;
                        let first_addr = if first_off == 0 {
                            dst_addr
                        } else {
                            self.b.binop_imm(BinOp::Add, dst_addr, first_off)
                        };
                        self.emit_store_aggregate(first_addr, val_expr);
                        idx += 1;
                        let et = self.types().get(self.types().resolve_opaque(*elem_ty));
                        let esz = et.size as i64;
                        let eal = et.align.max(1) as u32;
                        for _ in 1..*count {
                            let off = (idx * *elem_stride) as i64;
                            let eaddr = self.b.binop_imm(BinOp::Add, dst_addr, off);
                            self.b.mcpy(eaddr, first_addr, esz, eal);
                            idx += 1;
                        }
                    }
                }
            }
            _ => {
                let src_addr = self.emit_expr(value);
                let t = self.types().get(resolved);
                self.b
                    .mcpy(dst_addr, src_addr, t.size as i64, t.align.max(1) as u32);
            }
        }
    }
}
