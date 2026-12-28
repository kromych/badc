//! Control flow, aggregate initializers, binary/cast ops, and inline asm lowering.

use super::*;
use crate::badc_codegen::op::VaArgDesc;
use crate::rust::irgen::CSig;

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn eval_if(
        &mut self,
        cond: &HirExpr,
        then_blk: &HirBlock,
        else_expr: Option<&HirExpr>,
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        if let Some(cval) = const_bool_expr(cond) {
            return if cval {
                self.eval_block_into(then_blk, dst)
            } else if let Some(ee) = else_expr {
                self.eval_expr_into(ee, dst)
            } else {
                IrVal::Void
            };
        }
        if cond.ty == TY_NEVER {
            let _ = self.eval_expr(cond);
            return IrVal::Void;
        }
        let around = self.landings.live;
        let bb_then = self.b.new_block();
        let has_val = !self.types().is_zero_sized(ty);
        if else_expr.is_none() && !has_val {
            let bb_merge = self.b.new_block();
            self.open_scope();
            self.emit_branch_cond(cond, bb_then, bb_merge);
            let of_cond = self.take_scope();
            self.b.switch_to(bb_then);
            self.terminated = false;
            self.end_slots(&of_cond);
            let _ = self.eval_block(then_blk);
            if !self.terminated {
                self.b.jmp(bb_merge);
            }
            self.terminated = false;
            self.landings.live = around;
            self.b.switch_to(bb_merge);
            self.end_slots(&of_cond);
            return IrVal::Void;
        }
        let bb_else = self.b.new_block();
        let bb_merge = self.b.new_block();
        let (rslot, branch_dst) = if let Some(d) = dst {
            (0, Some(d))
        } else if has_val {
            let rs = self.alloc_temp_slot(ty);
            let bd = self
                .types()
                .is_aggregate(ty)
                .then_some(AggDst::FreshSlot(rs));
            (rs, bd)
        } else {
            (0, None)
        };

        self.open_scope();
        self.emit_branch_cond(cond, bb_then, bb_else);
        let of_cond = self.take_scope();

        self.b.switch_to(bb_then);
        self.terminated = false;
        self.end_slots(&of_cond);
        let tv = self.eval_block_into(then_blk, branch_dst);
        let then_term = self.terminated;
        if !then_term {
            if has_val && branch_dst.is_none() {
                self.store_irval_to_slot(rslot, tv, ty);
            }
            self.b.jmp(bb_merge);
        }

        self.landings.live = around;
        self.b.switch_to(bb_else);
        self.terminated = false;
        self.end_slots(&of_cond);
        if let Some(ee) = else_expr {
            self.open_scope();
            let ev = self.eval_expr_into(ee, branch_dst);
            if !self.terminated && has_val && branch_dst.is_none() {
                self.store_irval_to_slot(rslot, ev, ty);
            }
            self.close_scope();
            if !self.terminated {
                self.b.jmp(bb_merge);
            }
        } else {
            self.b.jmp(bb_merge);
        }
        let else_term = self.terminated;
        self.landings.live = around;

        if then_term && else_term {
            self.terminated = true;
            IrVal::Void
        } else {
            self.terminated = false;
            self.b.switch_to(bb_merge);
            if let Some(d) = dst {
                IrVal::Addr(self.agg_dst_addr(d))
            } else if has_val {
                self.load_irval_from_slot(rslot, ty)
            } else {
                IrVal::Void
            }
        }
    }

    /// Evaluates `value` into the part with the type `ty` at `at`. Returns false if the code
    /// ends there. The storage of a variable that the value is moved out of goes on, see
    /// [`Self::end_moved`].
    pub(super) fn eval_part(
        &mut self,
        value: &HirExpr,
        at: ValueId,
        ty: TypeId,
        is_packed: bool,
    ) -> bool {
        let in_memory = self.types().is_aggregate(ty) && !self.types().is_zero_sized(ty);
        if in_memory && !is_packed && self.moved_slot(value).is_none() {
            let _ = self.eval_expr_into(value, Some(AggDst::FreshAddr(at)));
        } else {
            let v = self.eval_expr(value);
            if !self.terminated {
                self.store_irval_to_addr(at, v, ty, is_packed);
            }
        }
        !self.terminated
    }

    /// Ends the storage of the variables that all these parts of a value were moved out of. The
    /// code of a later part can leave the expression, and drops them where they were.
    pub(super) fn end_moved<'h>(&mut self, parts: impl IntoIterator<Item = &'h HirExpr>) {
        for part in parts {
            if self.types().is_aggregate(part.ty)
                && let Some(slot) = self.moved_slot(part)
            {
                self.end_storage(slot);
            }
        }
    }

    /// A value of the type `ty` whose parts have these values, offsets, and types. The bytes
    /// between them, and those of a union besides its field, have no value.
    fn eval_parts<'h>(
        &mut self,
        parts: impl IntoIterator<Item = (&'h HirExpr, u64, TypeId)>,
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        if self.types().is_zero_sized(ty) {
            for (value, ..) in parts {
                let _ = self.eval_expr(value);
            }
            return IrVal::Void;
        }
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        let is_packed = self.types().packed_align(ty).is_some();
        let mut values = Vec::new();
        for (value, offset, part) in parts {
            let at = self.after(addr, offset);
            if !self.eval_part(value, at, part, is_packed) {
                return IrVal::Void;
            }
            values.push(value);
        }
        self.end_moved(values);
        IrVal::Addr(addr)
    }

    pub(super) fn eval_union_init(
        &mut self,
        value: &HirExpr,
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        self.eval_parts([(value, 0, value.ty)], ty, dst)
    }

    pub(super) fn eval_struct_init(
        &mut self,
        fields: &[(usize, HirExpr)],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let TypeKind::Struct(s) = self.types().get(ty) else {
            return IrVal::Void;
        };
        let s = s.clone();
        debug_assert_eq!(fields.len(), s.fields.len(), "`{}`", s.name);
        let parts = fields.iter().map(|(i, value)| {
            let f = &s.fields[*i];
            (value, f.offset, f.ty)
        });
        self.eval_parts(parts, ty, dst)
    }

    pub(super) fn eval_tuple_init(
        &mut self,
        elems: &[HirExpr],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let TypeKind::Tuple(t) = self.types().get(ty).clone() else {
            return IrVal::Void;
        };
        let places = t.offsets.into_iter().zip(t.elems);
        let parts = elems.iter().zip(places);
        self.eval_parts(
            parts.map(|(value, (offset, ty))| (value, offset, ty)),
            ty,
            dst,
        )
    }

    pub(super) fn eval_array_init(
        &mut self,
        elems: &[HirExpr],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let TypeKind::Array { elem, .. } = *self.types().get(ty) else {
            return IrVal::Void;
        };
        let size = self.types().size_of(elem);
        let parts = (0..).zip(elems).map(|(i, value)| (value, i * size, elem));
        self.eval_parts(parts, ty, dst)
    }

    pub(super) fn eval_array_repeat(
        &mut self,
        value: &HirExpr,
        len: u64,
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let elem_ty = value.ty;
        if self.types().is_zero_sized(ty) {
            let _ = self.eval_expr(value);
            return IrVal::Void;
        }
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        if is_all_zero_expr(value, self.types()) {
            let total_sz = self.types().size_of(ty) as i64;
            let al = self.types().align_of(ty).max(1) as u32;
            self.b.mzero(addr, total_sz, al);
            return IrVal::Addr(addr);
        }
        let vv = self.eval_expr(value);
        if self.terminated {
            return IrVal::Void;
        }
        let esz = self.types().size_of(elem_ty) as i64;
        if len <= 8 {
            for i in 0..(len as i64) {
                let off = i * esz;
                let eaddr = if off == 0 {
                    addr
                } else {
                    self.b.binop_imm(BinOp::Add, addr, off)
                };
                self.store_irval_to_addr(eaddr, vv, elem_ty, false);
            }
        } else {
            let val_slot = self.alloc_temp_slot(elem_ty);
            self.store_irval_to_slot(val_slot, vv, elem_ty);
            self.for_each_offset(len, esz, |ir, off| {
                let edst = ir.b.binop(BinOp::Add, addr, off);
                let elem_v = ir.load_irval_from_slot(val_slot, elem_ty);
                ir.store_irval_to_addr(edst, elem_v, elem_ty, false);
            });
        }
        IrVal::Addr(addr)
    }

    /// Runs the code of `body` for the offset of each of `len` elements with this size.
    fn for_each_offset(&mut self, len: u64, size: i64, body: impl FnOnce(&mut Self, ValueId)) {
        let index = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(index, zero, StoreKind::I64);
        let (bb_test, bb_body) = (self.b.new_block(), self.b.new_block());
        let bb_done = self.b.new_block();
        self.b.jmp(bb_test);
        self.b.switch_to(bb_test);
        let i = self.b.load_local(index, LoadKind::I64);
        let more = self.b.binop_imm(BinOp::Ult, i, len as i64);
        self.b.branch_nonzero(more, bb_body, bb_done);
        self.b.switch_to(bb_body);
        let offset = self.b.binop_imm(BinOp::Mul, i, size);
        body(self, offset);
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(index, next, StoreKind::I64);
        self.b.jmp(bb_test);
        self.b.switch_to(bb_done);
    }

    /// The value of the type `ty` that `ptr` points to, read by volatile accesses.
    pub(super) fn read_volatile(
        &mut self,
        ptr: &HirExpr,
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let at = self.eval_expr(ptr);
        if self.terminated || self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        let at = self.as_scalar(at, ptr.ty);
        let Some(memory) = dst.or_else(|| self.memory_for(ty)) else {
            let kind = load_kind_for(self.types(), ty);
            return IrVal::Scalar(self.b.load_at(at, kind, true, 0));
        };
        let to = self.agg_dst_addr(memory);
        self.copy_volatile(to, at, ty, true);
        IrVal::Addr(self.agg_dst_addr(memory))
    }

    /// Writes the value of the type `ty` to the memory at `at` by volatile accesses.
    pub(super) fn write_volatile(&mut self, at: ValueId, value: IrVal, ty: TypeId) {
        if self.types().is_zero_sized(ty) {
        } else if self.types().is_aggregate(ty) {
            let from = self.materialize_addr(value, ty);
            self.copy_volatile(at, from, ty, false);
        } else {
            let value = self.as_scalar(value, ty);
            let kind = store_kind_for(self.types(), ty);
            self.b.store_at(at, value, kind, true, 0);
        }
    }

    /// Copies a value of the type `ty` by accesses with the width of its alignment, at most
    /// that of a register. The reads are volatile if `is_read`, or else the writes.
    fn copy_volatile(&mut self, to: ValueId, from: ValueId, ty: TypeId, is_read: bool) {
        /// More accesses are in a loop.
        const IN_LINE: u64 = 16;
        let width = self.types().align_of(ty).clamp(1, 8);
        let (load, store) = match width {
            1 => (LoadKind::U8, StoreKind::I8),
            2 => (LoadKind::U16, StoreKind::I16),
            4 => (LoadKind::U32, StoreKind::I32),
            _ => (LoadKind::I64, StoreKind::I64),
        };
        let count = self.types().size_of(ty) / width;
        let copy = |ir: &mut Self, to, from| {
            let part = ir.b.load_at(from, load, is_read, 0);
            ir.b.store_at(to, part, store, !is_read, 0);
        };
        if count > IN_LINE {
            return self.for_each_offset(count, width as i64, |ir, offset| {
                let to = ir.b.binop(BinOp::Add, to, offset);
                let from = ir.b.binop(BinOp::Add, from, offset);
                copy(ir, to, from);
            });
        }
        for i in 0..count {
            let (to, from) = (self.after(to, i * width), self.after(from, i * width));
            copy(self, to, from);
        }
    }

    pub(crate) fn emit_branch_cond(&mut self, cond: &HirExpr, bb_true: BlockId, bb_false: BlockId) {
        if self.terminated {
            return;
        }
        if let Some(cval) = const_bool_expr(cond) {
            self.b.jmp(if cval { bb_true } else { bb_false });
            return;
        }
        match &cond.kind {
            HirExprKind::Unary {
                op: UnaryOp::Not,
                expr: inner,
            } if cond.ty == TY_BOOL => {
                self.emit_branch_cond(inner, bb_false, bb_true);
            }
            HirExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                let bb_rhs = self.b.new_block();
                self.emit_branch_cond(lhs, bb_rhs, bb_false);
                self.b.switch_to(bb_rhs);
                self.terminated = false;
                self.emit_branch_cond(rhs, bb_true, bb_false);
            }
            HirExprKind::Binary {
                op: BinOpKind::LogOr,
                lhs,
                rhs,
            } => {
                let bb_rhs = self.b.new_block();
                self.emit_branch_cond(lhs, bb_true, bb_rhs);
                self.b.switch_to(bb_rhs);
                self.terminated = false;
                self.emit_branch_cond(rhs, bb_true, bb_false);
            }
            HirExprKind::Let(l) => {
                self.match_pat(&l.scrutinee, &l.pat, Some(bb_false));
                for s in &l.then.stmts {
                    self.eval_stmt(s);
                }
                if !self.terminated {
                    self.b.jmp(bb_true);
                }
            }
            HirExprKind::Block {
                label_id: None,
                block: blk,
            } => {
                for stmt in &blk.stmts {
                    self.eval_stmt(stmt);
                    if self.terminated {
                        return;
                    }
                }
                if let Some(tail) = &blk.tail {
                    self.emit_branch_cond(tail, bb_true, bb_false);
                }
            }
            _ => {
                let cv = self.eval_expr(cond);
                if !self.terminated {
                    let s = self.as_scalar(cv, TY_BOOL);
                    self.b.branch_nonzero(s, bb_true, bb_false);
                }
            }
        }
    }

    pub(super) fn is_invertible_scalar_cmp(&self, ty: TypeId) -> bool {
        match self.types().get(ty) {
            TypeKind::Bool | TypeKind::Char | TypeKind::FnPtr { .. } => true,
            TypeKind::Int(k) => !matches!(k, IntKind::I128 | IntKind::U128),
            TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => {
                !self.types().is_unsized(*inner)
            }
            TypeKind::Enum(e) => e.scalar().is_some(),
            _ => false,
        }
    }

    pub(super) fn eval_unary(&mut self, op: UnaryOp, inner: &HirExpr, ty: TypeId) -> IrVal {
        match op {
            UnaryOp::Neg => self.eval_neg(inner, ty),
            UnaryOp::Not => self.eval_not(inner, ty),
            UnaryOp::Deref => {
                let pointer = self.eval_expr(inner);
                if self.terminated {
                    return IrVal::Void;
                }
                let at = self.as_scalar(pointer, inner.ty);
                self.check_pointer(at, inner.ty);
                self.load_irval_from_addr(at, ty, false)
            }
            UnaryOp::AddrOf
            | UnaryOp::AddrOfMut
            | UnaryOp::RawAddrOfConst
            | UnaryOp::RawAddrOfMut => {
                if self.types().is_fat_ptr(ty)
                    && let Some((data, metadata)) = self.eval_fat_place_ptr(inner)
                {
                    return self.pair(data, metadata, ty);
                }
                let access = match op {
                    UnaryOp::AddrOf | UnaryOp::AddrOfMut => {
                        let is_sized = !self.types().is_unsized(inner.ty);
                        let align = is_sized.then(|| self.types().align_of(inner.ty));
                        Access::Reference(align.unwrap_or(1))
                    }
                    _ => Access::Address,
                };
                let (at, _) = self.for_access(access, |ir| match op {
                    UnaryOp::AddrOf | UnaryOp::RawAddrOfConst => ir.eval_lvalue_addr_ro(inner),
                    _ => ir.eval_lvalue_addr(inner),
                });
                IrVal::Scalar(at)
            }
        }
    }

    fn eval_neg(&mut self, inner: &HirExpr, ty: TypeId) -> IrVal {
        let v = self.eval_expr(inner);
        if self.terminated {
            return IrVal::Void;
        }
        if self.types().is_int128(ty) {
            let at = self.materialize_addr(v, ty);
            let (low, high) = load_pair(&mut self.b, at);
            if self.overflow_checks {
                let is_low = self.b.binop_imm(BinOp::Eq, low, 0);
                let is_high = self.b.binop_imm(BinOp::Eq, high, i64::MIN);
                let is_min = self.b.binop(BinOp::And, is_low, is_high);
                self.trap_if(is_min, Check::NegOverflow, &[]);
            }
            let (low, high) = neg128(&mut self.b, low, high);
            return self.pair(low, high, ty);
        }
        let v = self.as_scalar(v, ty);
        if self.types().is_float(ty) {
            let v = self.b.fneg(v);
            return IrVal::Scalar(if ty == TY_F32 { self.b.mark_f32(v) } else { v });
        }
        if self.overflow_checks
            && let Some(kind) = self.types().int_kind(ty)
        {
            let is_min = self.b.binop_imm(BinOp::Eq, v, kind.min_val() as i64);
            self.trap_if(is_min, Check::NegOverflow, &[]);
        }
        let v = self.b.neg(v);
        IrVal::Scalar(self.normalize_int(v, ty))
    }

    fn eval_not(&mut self, inner: &HirExpr, ty: TypeId) -> IrVal {
        if ty == TY_BOOL
            && let HirExprKind::Binary { op, lhs, rhs } = &inner.kind
            && self.is_invertible_scalar_cmp(lhs.ty)
            && let Some(inverse) = invert_cmp_op(*op)
        {
            return self.eval_binary(inverse, lhs, rhs, TY_BOOL);
        }
        let v = self.eval_expr(inner);
        if self.terminated {
            return IrVal::Void;
        }
        if self.types().is_int128(ty) {
            let at = self.materialize_addr(v, ty);
            let (low, high) = load_pair(&mut self.b, at);
            let low = self.b.binop_imm(BinOp::Xor, low, -1);
            let high = self.b.binop_imm(BinOp::Xor, high, -1);
            return self.pair(low, high, ty);
        }
        let v = self.as_scalar(v, ty);
        if ty == TY_BOOL {
            return IrVal::Scalar(self.b.binop_imm(BinOp::Eq, v, 0));
        }
        let v = self.b.binop_imm(BinOp::Xor, v, -1);
        IrVal::Scalar(self.normalize_int(v, ty))
    }

    pub(crate) fn eval_binary(
        &mut self,
        op: BinOpKind,
        lhs: &HirExpr,
        rhs: &HirExpr,
        ty: TypeId,
    ) -> IrVal {
        // Short-circuit `&&` and `||`.
        if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
            let lv = self.eval_expr(lhs);
            if self.terminated {
                return IrVal::Void;
            }
            let ls = self.as_scalar(lv, TY_BOOL);
            let rslot = self.b.alloc_synthetic_local();
            self.b.store_local(rslot, ls, StoreKind::I8);
            let bb_rhs = self.b.new_block();
            let bb_done = self.b.new_block();
            if op == BinOpKind::LogAnd {
                self.b.branch_nonzero(ls, bb_rhs, bb_done);
            } else {
                self.b.branch_nonzero(ls, bb_done, bb_rhs);
            }
            self.b.switch_to(bb_rhs);
            let around = self.landings.live;
            let rv = self.eval_expr(rhs);
            if !self.terminated {
                let rs = self.as_scalar(rv, TY_BOOL);
                self.b.store_local(rslot, rs, StoreKind::I8);
                self.b.jmp(bb_done);
            } else {
                self.landings.live = around;
            }
            self.terminated = false;
            self.b.switch_to(bb_done);
            return IrVal::Scalar(self.b.load_local(rslot, LoadKind::U8));
        }

        // Only 128-bit integers are read late; the other operands in memory are borrowed.
        let keep = self.types().is_int(lhs.ty) && rhs.may_write();
        let lv = self.eval_operand(lhs, keep);
        if self.terminated {
            return IrVal::Void;
        }
        let rv = self.eval_expr(rhs);
        if self.terminated {
            return IrVal::Void;
        }
        self.eval_binary_values(op, lv, lhs.ty, rv, rhs.ty, ty)
    }

    /// The amount of a shift of a `bits`-wide integer, which must be less than `bits`.
    fn shift_amount(&mut self, op: BinOpKind, amount: IrVal, ty: TypeId, bits: u16) -> ValueId {
        let mut high = None;
        let amt = if self.types().size_of(ty) == 16 {
            let addr = self.materialize_addr(amount, ty);
            let (lo, hi) = load_pair(&mut self.b, addr);
            high = Some(hi);
            lo
        } else {
            self.as_scalar(amount, ty)
        };
        let fits = |k: i64| (0..i64::from(bits)).contains(&k);
        if !self.overflow_checks || (high.is_none() && self.b.peek_imm(amt).is_some_and(fits)) {
            return amt;
        }
        let mut bad = self.b.binop_imm(BinOp::Uge, amt, i64::from(bits));
        if let Some(hi) = high {
            let hi = self.b.binop_imm(BinOp::Ne, hi, 0);
            bad = self.b.binop(BinOp::Or, bad, hi);
        }
        self.trap_if(bad, Check::overflow(op), &[]);
        amt
    }

    /// Whether `l op r` overflows for `op` addition, subtraction, or multiplication of an
    /// integer type narrower than 128 bits; `wide` is the 64-bit result and `res` the result.
    fn overflows(
        &mut self,
        op: BinOpKind,
        (l, r): (ValueId, ValueId),
        (wide, res): (ValueId, ValueId),
        kind: IntKind,
    ) -> ValueId {
        if kind.bits() < 64 {
            return self.b.binop(BinOp::Ne, wide, res);
        }
        match (op, kind.signed()) {
            (BinOpKind::Add, false) => self.b.binop(BinOp::Ult, res, l),
            (BinOpKind::Sub, false) => self.b.binop(BinOp::Ult, l, r),
            (BinOpKind::Mul, false) => {
                let high = self.b.binop(BinOp::Mulhu, l, r);
                self.b.binop_imm(BinOp::Ne, high, 0)
            }
            (BinOpKind::Mul, true) => {
                let high = self.b.binop(BinOp::Mulh, l, r);
                let sign = self.b.binop_imm(BinOp::Shr, res, 63);
                self.b.binop(BinOp::Ne, high, sign)
            }
            (_, true) => self.sign_overflows(op, l, r, res),
            _ => unreachable!("not a checked operator"),
        }
    }

    /// Whether the signs of the operands and the result show an overflow of an addition or
    /// subtraction; the arguments are the most significant words.
    fn sign_overflows(&mut self, op: BinOpKind, l: ValueId, r: ValueId, res: ValueId) -> ValueId {
        let other = if op == BinOpKind::Add { res } else { l };
        let a = self.b.binop(BinOp::Xor, l, res);
        let b = self.b.binop(BinOp::Xor, r, other);
        let both = self.b.binop(BinOp::And, a, b);
        self.b.binop_imm(BinOp::Lt, both, 0)
    }

    /// Traps for a zero divisor and for `MIN / -1`, whose quotient is not representable.
    fn check_division(&mut self, op: BinOpKind, l: ValueId, r: ValueId, kind: IntKind) {
        let known = self.b.peek_imm(r);
        if known.is_none_or(|k| k == 0) {
            let zero = self.b.binop_imm(BinOp::Eq, r, 0);
            self.trap_if(zero, Check::zero_divisor(op), &[]);
        }
        if kind.signed() && known.is_none_or(|k| k == -1) {
            let minus_one = self.b.binop_imm(BinOp::Eq, r, -1);
            let min = self.b.binop_imm(BinOp::Eq, l, kind.min_val() as i64);
            let bad = self.b.binop(BinOp::And, minus_one, min);
            self.trap_if(bad, Check::overflow(op), &[]);
        }
    }

    /// The checks of `eval_binary_values` for 128-bit integers.
    fn check_binary128(
        &mut self,
        op: BinOpKind,
        (alo, ahi): (ValueId, ValueId),
        (blo, bhi): (ValueId, ValueId),
        (rlo, rhi): (ValueId, ValueId),
        signed: bool,
    ) {
        let bad = match op {
            BinOpKind::Mul => mul128_overflows(&mut self.b, alo, ahi, blo, bhi, signed),
            BinOpKind::Add | BinOpKind::Sub if signed => self.sign_overflows(op, ahi, bhi, rhi),
            BinOpKind::Add => cmp128(&mut self.b, BinOpKind::Lt, rlo, rhi, alo, ahi, false),
            BinOpKind::Sub => cmp128(&mut self.b, BinOpKind::Lt, alo, ahi, blo, bhi, false),
            _ => return,
        };
        self.trap_if(bad, Check::overflow(op), &[]);
    }

    pub(crate) fn eval_binary_values(
        &mut self,
        op: BinOpKind,
        lv: IrVal,
        lty: TypeId,
        rv: IrVal,
        rty: TypeId,
        out_ty: TypeId,
    ) -> IrVal {
        // Pointers to unsized values: first by address, then by length or vtable.
        if op.is_comparison() && self.types().is_fat_ptr(lty) {
            let (la, ra) = (
                self.materialize_addr(lv, lty),
                self.materialize_addr(rv, rty),
            );
            let (left, left_meta) = load_pair(&mut self.b, la);
            let (right, right_meta) = load_pair(&mut self.b, ra);
            let (a, b) = ((left_meta, left), (right_meta, right));
            let is = cmp128(&mut self.b, op, a.0, a.1, b.0, b.1, false);
            return IrVal::Scalar(is);
        }

        // 128-bit integers.
        if self.types().is_int128(lty) {
            let signed = self.types().is_signed_int(lty);
            let la = self.materialize_addr(lv, lty);
            let (alo, ahi) = load_pair(&mut self.b, la);
            if matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
                let amt = self.shift_amount(op, rv, rty, 128);
                let (rlo, rhi) = if op == BinOpKind::Shl {
                    shl128(&mut self.b, alo, ahi, amt)
                } else {
                    shr128(&mut self.b, alo, ahi, amt, signed)
                };
                let dst = self.alloc_temp_addr(out_ty);
                store_pair(&mut self.b, dst, rlo, rhi);
                return IrVal::Addr(dst);
            }
            let ra = self.materialize_addr(rv, rty);
            let (blo, bhi) = load_pair(&mut self.b, ra);
            if matches!(
                op,
                BinOpKind::Eq
                    | BinOpKind::Ne
                    | BinOpKind::Lt
                    | BinOpKind::Le
                    | BinOpKind::Gt
                    | BinOpKind::Ge
            ) {
                return IrVal::Scalar(cmp128(&mut self.b, op, alo, ahi, blo, bhi, signed));
            }
            let (rlo, rhi) = match op {
                BinOpKind::Add => add128(&mut self.b, alo, ahi, blo, bhi),
                BinOpKind::Sub => sub128(&mut self.b, alo, ahi, blo, bhi),
                BinOpKind::Mul => mul128(&mut self.b, alo, ahi, blo, bhi),
                BinOpKind::BitAnd => (
                    self.b.binop(BinOp::And, alo, blo),
                    self.b.binop(BinOp::And, ahi, bhi),
                ),
                BinOpKind::BitOr => (
                    self.b.binop(BinOp::Or, alo, blo),
                    self.b.binop(BinOp::Or, ahi, bhi),
                ),
                BinOpKind::BitXor => (
                    self.b.binop(BinOp::Xor, alo, blo),
                    self.b.binop(BinOp::Xor, ahi, bhi),
                ),
                BinOpKind::Div | BinOpKind::Rem => {
                    if self.m.runtime_checks {
                        let dz = self.b.binop(BinOp::Or, blo, bhi);
                        let is_z = self.b.binop_imm(BinOp::Eq, dz, 0);
                        self.trap_if(is_z, Check::zero_divisor(op), &[]);
                        if signed {
                            let ones = self.b.binop(BinOp::And, blo, bhi);
                            let minus_one = self.b.binop_imm(BinOp::Eq, ones, -1);
                            let lo_zero = self.b.binop_imm(BinOp::Eq, alo, 0);
                            let hi_min = self.b.binop_imm(BinOp::Eq, ahi, i64::MIN);
                            let min = self.b.binop(BinOp::And, lo_zero, hi_min);
                            let bad = self.b.binop(BinOp::And, minus_one, min);
                            self.trap_if(bad, Check::overflow(op), &[]);
                        }
                    }
                    let (n, d) = ((alo, ahi), (blo, bhi));
                    let target = self.m.target;
                    let (q, r) = crate::c5::irgen::divmod128(target, &mut self.b, n, d, signed);
                    if op == BinOpKind::Div { q } else { r }
                }
                _ => unreachable!("not an operator on integers"),
            };
            if self.overflow_checks {
                self.check_binary128(op, (alo, ahi), (blo, bhi), (rlo, rhi), signed);
            }
            let dst = self.alloc_temp_addr(out_ty);
            store_pair(&mut self.b, dst, rlo, rhi);
            return IrVal::Addr(dst);
        }

        // Floating-point operations.
        if self.types().is_float(lty) {
            let l = self.as_scalar(lv, lty);
            let r = self.as_scalar(rv, rty);
            let is_f32 = lty == TY_F32;
            if op == BinOpKind::Rem {
                let fmod_name = if is_f32 { "fmodf" } else { "fmod" };
                let sig = CSig {
                    params: &[lty, rty],
                    ret: lty,
                    is_variadic: false,
                };
                let bind = self.m.ensure_c_binding_typed(fmod_name, sig);
                let mut fp = FpMask::EMPTY;
                fp.set(0);
                fp.set(1);
                let mut w = ArgWidths::default();
                let bsz = if is_f32 { 4 } else { 8 };
                w.set(0, bsz);
                w.set(1, bsz);
                let c = self.b.call_ext(bind, vec![l, r], fp, true);
                self.b.set_call_arg_widths(c, w);
                return IrVal::Scalar(if is_f32 { self.b.mark_f32(c) } else { c });
            }
            let bop = match op {
                BinOpKind::Add => BinOp::Fadd,
                BinOpKind::Sub => BinOp::Fsub,
                BinOpKind::Mul => BinOp::Fmul,
                BinOpKind::Div => BinOp::Fdiv,
                BinOpKind::Eq => BinOp::Feq,
                BinOpKind::Ne => BinOp::Fne,
                BinOpKind::Lt => BinOp::Flt,
                BinOpKind::Le => BinOp::Fle,
                BinOpKind::Gt => BinOp::Fgt,
                BinOpKind::Ge => BinOp::Fge,
                _ => BinOp::Fadd,
            };
            let res = self.b.binop(bop, l, r);
            let is_cmp = matches!(
                op,
                BinOpKind::Eq
                    | BinOpKind::Ne
                    | BinOpKind::Lt
                    | BinOpKind::Le
                    | BinOpKind::Gt
                    | BinOpKind::Ge
            );
            return IrVal::Scalar(if !is_cmp && is_f32 {
                self.b.mark_f32(res)
            } else {
                res
            });
        }

        // Scalar integer / bool / char / pointer / fieldless-enum operations.
        let l = self.as_scalar(lv, lty);
        let signed = self.types().is_signed_int(lty);
        let kind = self.types().int_kind(lty);
        let bits = kind.map_or(64u16, IntKind::bits);
        let r = if matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
            self.shift_amount(op, rv, rty, bits)
        } else {
            self.as_scalar(rv, rty)
        };

        if matches!(op, BinOpKind::Div | BinOpKind::Rem)
            && self.m.runtime_checks
            && let Some(kind) = kind
        {
            self.check_division(op, l, r, kind);
        }

        let res = match op {
            BinOpKind::Add | BinOpKind::Sub | BinOpKind::Mul => {
                let bop = match op {
                    BinOpKind::Add => BinOp::Add,
                    BinOpKind::Sub => BinOp::Sub,
                    _ => BinOp::Mul,
                };
                let wide = self.b.binop(bop, l, r);
                let res = self.normalize_int(wide, out_ty);
                if self.overflow_checks
                    && let Some(kind) = kind
                {
                    let bad = self.overflows(op, (l, r), (wide, res), kind);
                    self.trap_if(bad, Check::overflow(op), &[]);
                }
                res
            }
            BinOpKind::Div => {
                let bop = if signed { BinOp::Div } else { BinOp::Divu };
                let v = self.b.binop(bop, l, r);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Rem => {
                let bop = if signed { BinOp::Mod } else { BinOp::Modu };
                let v = self.b.binop(bop, l, r);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::BitAnd => self.b.binop(BinOp::And, l, r),
            BinOpKind::BitOr => self.b.binop(BinOp::Or, l, r),
            BinOpKind::BitXor => self.b.binop(BinOp::Xor, l, r),
            BinOpKind::Shl => {
                let mask = i64::from(bits - 1);
                let amt = self.b.binop_imm(BinOp::And, r, mask);
                let v = self.b.binop(BinOp::Shl, l, amt);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Shr => {
                let mask = i64::from(bits - 1);
                let amt = self.b.binop_imm(BinOp::And, r, mask);
                let bop = if signed { BinOp::Shr } else { BinOp::Shru };
                let v = self.b.binop(bop, l, amt);
                self.normalize_int(v, out_ty)
            }
            BinOpKind::Eq => self.b.binop(BinOp::Eq, l, r),
            BinOpKind::Ne => self.b.binop(BinOp::Ne, l, r),
            BinOpKind::Lt => self
                .b
                .binop(if signed { BinOp::Lt } else { BinOp::Ult }, l, r),
            BinOpKind::Le => self
                .b
                .binop(if signed { BinOp::Le } else { BinOp::Ule }, l, r),
            BinOpKind::Gt => self
                .b
                .binop(if signed { BinOp::Gt } else { BinOp::Ugt }, l, r),
            BinOpKind::Ge => self
                .b
                .binop(if signed { BinOp::Ge } else { BinOp::Uge }, l, r),
            BinOpKind::LogAnd | BinOpKind::LogOr => unreachable!("evaluated lazily"),
        };
        IrVal::Scalar(res)
    }

    pub(crate) fn eval_cast(&mut self, inner: &HirExpr, target: TypeId) -> IrVal {
        let v = self.eval_expr(inner);
        match self.terminated {
            true => v,
            false => self.convert(v, inner.ty, target),
        }
    }

    /// The value `v` of the type `src_ty` as one of the type `target`.
    pub(super) fn convert(&mut self, v: IrVal, src_ty: TypeId, target: TypeId) -> IrVal {
        if src_ty == target {
            return v;
        }
        if matches!(self.types().get(src_ty), TypeKind::Enum(_)) {
            return self.discriminant(v, None, src_ty, target);
        }
        // Fat pointer -> fat pointer (`&str` -> `&[u8]`, `&mut [T]` -> `&[T]`).
        if self.types().is_fat_ptr(src_ty) && self.types().is_fat_ptr(target) {
            return v;
        }
        // Thin array ref/ptr -> fat slice ref/ptr (`&[T; N]` as `&[T]`).
        if !self.types().is_fat_ptr(src_ty)
            && self.types().is_fat_ptr(target)
            && let Some(inner_arr) = self.types().deref_inner(src_ty)
            && let TypeKind::Array { len, .. } = self.types().get(inner_arr).clone()
        {
            let ptr = self.as_scalar(v, src_ty);
            let len_v = self.b.imm(len as i64);
            let addr = self.alloc_temp_addr(target);
            self.b.store(addr, ptr, StoreKind::I64);
            let laddr = self.b.binop_imm(BinOp::Add, addr, 8);
            self.b.store(laddr, len_v, StoreKind::I64);
            return IrVal::Addr(addr);
        }
        // Fat pointer -> thin pointer (`&[T]` as `*const T`).
        if self.types().is_fat_ptr(src_ty) && !self.types().is_fat_ptr(target) {
            let a = self.materialize_addr(v, src_ty);
            return IrVal::Scalar(self.b.load(a, LoadKind::I64));
        }

        let src_128 = self.types().is_int128(src_ty);
        let dst_128 = self.types().is_int128(target);
        let src_fp = self.types().is_float(src_ty);
        let dst_fp = self.types().is_float(target);
        if src_128 && dst_128 {
            return v;
        }
        if src_128 && dst_fp {
            let a = self.materialize_addr(v, src_ty);
            let (lo, hi) = load_pair(&mut self.b, a);
            let to_f32 = target == TY_F32;
            let f64_res = if self.types().is_signed_int(src_ty) {
                let is_neg = self.b.binop_imm(BinOp::Lt, hi, 0);
                let (nlo, nhi) = neg128(&mut self.b, lo, hi);
                let alo = choose_i64(&mut self.b, is_neg, nlo, lo);
                let ahi = choose_i64(&mut self.b, is_neg, nhi, hi);
                let mag = self.u128_to_float(alo, ahi, to_f32);
                let neg_mag = self.b.fneg(mag);
                self.choose_f64(is_neg, neg_mag, mag)
            } else {
                self.u128_to_float(lo, hi, to_f32)
            };
            let out = if to_f32 {
                self.b.fp_narrow_to_f32(f64_res)
            } else {
                f64_res
            };
            return IrVal::Scalar(out);
        }
        if src_fp && dst_128 {
            let s = self.as_scalar(v, src_ty);
            let f = if src_ty == TY_F32 {
                self.b.fp_widen_to_f64(s)
            } else {
                s
            };
            let signed = self.types().is_signed_int(target);
            let zero_f = self.f64_const(0.0);
            let is_neg = self.b.binop(BinOp::Flt, f, zero_f);
            let neg_f = self.b.fneg(f);
            let abs_f = if signed {
                self.choose_f64(is_neg, neg_f, f)
            } else {
                f
            };
            // Zero for NaN, and for a negative value of an unsigned type.
            let is_positive = self.b.binop(BinOp::FgtQuiet, abs_f, zero_f);
            let abs_f = self.choose_f64(is_positive, abs_f, zero_f);
            let two64 = self.f64_const(18446744073709551616.0_f64);
            let inv_two64 = self.f64_const(1.0_f64 / 18446744073709551616.0_f64);
            let sat_lim = if signed {
                170141183460469231731687303715884105728.0_f64
            } else {
                340282366920938463463374607431768211456.0_f64
            };
            let sat_f = self.f64_const(sat_lim);
            let is_sat = self.b.binop(BinOp::Fge, abs_f, sat_f);
            let ge_2_64 = self.b.binop(BinOp::Fge, abs_f, two64);
            let lo_slot = self.b.alloc_synthetic_local();
            let hi_slot = self.b.alloc_synthetic_local();
            let bb_sat = self.b.new_block();
            let bb_inrange = self.b.new_block();
            let bb_big = self.b.new_block();
            let bb_small = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(is_sat, bb_sat, bb_inrange);

            self.b.switch_to(bb_sat);
            if signed {
                let min_lo = self.b.imm(0);
                let min_hi = self.b.imm(i64::MIN);
                let max_lo = self.b.imm(-1);
                let max_hi = self.b.imm(i64::MAX);
                let slo = choose_i64(&mut self.b, is_neg, min_lo, max_lo);
                let shi = choose_i64(&mut self.b, is_neg, min_hi, max_hi);
                self.b.store_local(lo_slot, slo, StoreKind::I64);
                self.b.store_local(hi_slot, shi, StoreKind::I64);
            } else {
                let max_all = self.b.imm(-1);
                self.b.store_local(lo_slot, max_all, StoreKind::I64);
                self.b.store_local(hi_slot, max_all, StoreKind::I64);
            }
            self.b.jmp(bb_done);

            self.b.switch_to(bb_inrange);
            self.b.branch_nonzero(ge_2_64, bb_big, bb_small);

            self.b.switch_to(bb_small);
            let slo = self.b.fp_cast(FpCastKind::UFpToInt, abs_f);
            let sz = self.b.imm(0);
            self.store_signed_mag_i128(lo_slot, hi_slot, slo, sz, signed, is_neg);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_big);
            let q = self.b.binop(BinOp::Fmul, abs_f, inv_two64);
            let bhi = self.b.fp_cast(FpCastKind::UFpToInt, q);
            let bhi_f = self.b.fp_cast(FpCastKind::UIntToFp, bhi);
            let bhi_scaled = self.b.binop(BinOp::Fmul, bhi_f, two64);
            let rem = self.b.binop(BinOp::Fsub, abs_f, bhi_scaled);
            let blo = self.b.fp_cast(FpCastKind::UFpToInt, rem);
            self.store_signed_mag_i128(lo_slot, hi_slot, blo, bhi, signed, is_neg);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_done);
            let rlo = self.b.load_local(lo_slot, LoadKind::I64);
            let rhi = self.b.load_local(hi_slot, LoadKind::I64);
            let dst = self.alloc_temp_addr(target);
            store_pair(&mut self.b, dst, rlo, rhi);
            return IrVal::Addr(dst);
        }
        if src_128 {
            let a = self.materialize_addr(v, src_ty);
            let (lo, _) = load_pair(&mut self.b, a);
            return IrVal::Scalar(self.normalize_int(lo, target));
        }
        if dst_128 {
            let s = self.as_scalar(v, src_ty);
            let hi = if self.types().is_signed_int(src_ty) {
                self.b.binop_imm(BinOp::Shr, s, 63)
            } else {
                self.b.imm(0)
            };
            let dst = self.alloc_temp_addr(target);
            store_pair(&mut self.b, dst, s, hi);
            return IrVal::Addr(dst);
        }

        let s = self.as_scalar(v, src_ty);

        if src_fp && dst_fp {
            if src_ty == TY_F32 && target == TY_F64 {
                return IrVal::Scalar(self.b.fp_widen_to_f64(s));
            }
            if src_ty == TY_F64 && target == TY_F32 {
                return IrVal::Scalar(self.b.fp_narrow_to_f32(s));
            }
            return IrVal::Scalar(s);
        }
        if src_fp && !dst_fp {
            let f64_v = if src_ty == TY_F32 {
                self.b.fp_widen_to_f64(s)
            } else {
                s
            };
            let kind = self.types().int_kind(target).unwrap_or(IntKind::I64);
            return IrVal::Scalar(self.float_to_int(f64_v, kind));
        }
        if !src_fp && dst_fp {
            let kind = if self.types().is_signed_int(src_ty) {
                FpCastKind::IntToFp
            } else {
                FpCastKind::UIntToFp
            };
            let fv = if target == TY_F32 {
                self.b.fp_cast_to_f32(kind, s)
            } else {
                self.b.fp_cast(kind, s)
            };
            return IrVal::Scalar(fv);
        }

        // Integer / bool / char / enum / pointer -> integer / char / pointer.
        IrVal::Scalar(self.normalize_int(s, target))
    }

    pub(crate) fn align_up_dyn_offset(
        &mut self,
        offset: u64,
        vtable_ptr: ValueId,
        packed_cap: Option<u64>,
    ) -> ValueId {
        let align_addr = self.b.binop_imm(BinOp::Add, vtable_ptr, 16);
        let raw_align = self.b.load(align_addr, LoadKind::I64);
        let dyn_align = if let Some(cap) = packed_cap {
            let cap_v = self.b.imm(cap as i64);
            let gt = self.b.binop(BinOp::Ugt, raw_align, cap_v);
            let slot = self.b.alloc_synthetic_local();
            self.b.store_local(slot, raw_align, StoreKind::I64);
            let bb_cap = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(gt, bb_cap, bb_done);
            self.b.switch_to(bb_cap);
            self.b.store_local(slot, cap_v, StoreKind::I64);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_done);
            self.b.load_local(slot, LoadKind::I64)
        } else {
            raw_align
        };
        let mask = self.b.binop_imm(BinOp::Sub, dyn_align, 1);
        let bumped = self.b.binop_imm(BinOp::Add, mask, offset as i64);
        let not_mask = self.b.binop_imm(BinOp::Xor, mask, -1);
        self.b.binop(BinOp::And, bumped, not_mask)
    }

    pub(crate) fn eval_fat_place_ptr(&mut self, expr: &HirExpr) -> Option<(ValueId, ValueId)> {
        match &expr.kind {
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: ptr_inner,
            } if self.types().is_fat_ptr(ptr_inner.ty) => {
                let fv = self.eval_expr(ptr_inner);
                let a = self.materialize_addr(fv, ptr_inner.ty);
                let data = self.b.load(a, LoadKind::I64);
                let maddr = self.b.binop_imm(BinOp::Add, a, 8);
                let meta = self.b.load(maddr, LoadKind::I64);
                Some((data, meta))
            }
            HirExprKind::Field { base, field_idx } => {
                let (data, meta) = self.eval_fat_place_ptr(base)?;
                let base_pack = self.types().packed_align(base.ty);
                let offset = self.types().field_offset(base.ty, *field_idx);
                let new_data = if offset == 0 {
                    data
                } else if base_pack != Some(1) && self.types().unsized_tail_is_dyn(expr.ty) {
                    let aligned_off = self.align_up_dyn_offset(offset, meta, base_pack);
                    self.b.binop(BinOp::Add, data, aligned_off)
                } else {
                    self.b.binop_imm(BinOp::Add, data, offset as i64)
                };
                Some((new_data, meta))
            }
            _ => None,
        }
    }

    /// The variable arguments of the function, as a `VaList` of the type `ty`.
    pub(crate) fn va_start(&mut self, ty: TypeId) -> IrVal {
        let list = self.alloc_temp_addr(ty);
        let has_size = |&&(_, t): &&(LocalId, TypeId)| !self.types().is_zero_sized(t);
        let last = match self.f.params.iter().rev().find(has_size) {
            Some(&(id, _)) => self.b.local_addr(self.local_slots[id.0 as usize]),
            None => self.b.imm(0),
        };
        let start = Intrinsic::VaStart as i64;
        self.b.intrinsic(start, vec![list, last]);
        IrVal::Addr(list)
    }

    /// The next value from the `VaList` that `list` points to, which has the type `ty`.
    pub(crate) fn va_arg(&mut self, list: &HirExpr, ty: TypeId) -> IrVal {
        let value = self.eval_expr(list);
        if self.terminated {
            return IrVal::Void;
        }
        let list = self.as_scalar(value, list.ty);
        let kind = match self.types().is_float(ty) {
            true => VaArgDesc::FLOAT,
            false => VaArgDesc::INT,
        };
        let desc = VaArgDesc {
            size: self.types().size_of(ty) as u32,
            kind,
            align: 8,
            by_ref: false,
            elements: 0,
            eightbytes: 0,
        };
        let desc = self.b.imm(desc.pack());
        let next = Intrinsic::VaArg as i64;
        let address = self.b.intrinsic(next, vec![list, desc]);
        self.load_irval_from_addr(address, ty, false)
    }

    /// The address of a register's place in memory, which holds the value of `init`, extended by
    /// zeros. `None` if that never ends.
    fn asm_slot(&mut self, is_vector: bool, init: Option<&HirExpr>) -> Option<ValueId> {
        let value = init.map(|init| (self.eval_expr(init), init.ty));
        if self.terminated {
            return None;
        }
        let slot = match is_vector {
            true => self.b.alloc_synthetic_struct(16, 16),
            false => self.b.alloc_synthetic_local(),
        };
        self.record_scope_slot(slot);
        let addr = self.b.local_addr(slot);
        if let Some((value, ty)) = value {
            let zero = self.b.imm(0);
            self.b.store(addr, zero, StoreKind::I64);
            if is_vector {
                let high = self.b.binop_imm(BinOp::Add, addr, 8);
                self.b.store(high, zero, StoreKind::I64);
            }
            self.store_irval_to_addr(addr, value, ty, false);
        }
        Some(addr)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_inline_asm(
        &mut self,
        template: &str,
        operands: &[HirAsmOperand],
        labels: &[HirBlock],
        mut clobber_regs: u32,
        mut clobber_fp_regs: u32,
        clobber_memory: bool,
        volatile: bool,
        noreturn: bool,
    ) -> IrVal {
        let mut c5_ops: Vec<AsmOperand> = Vec::with_capacity(operands.len());
        let mut args: Vec<ValueId> = Vec::with_capacity(operands.len());
        let mut post_writes: Vec<(ValueId, &HirExpr, TypeId)> = Vec::new();
        // The vector registers that operands name, and the first operand of each.
        let mut named_vectors: Vec<(u8, u8)> = Vec::new();
        let is_a64 = self.m.target.is_aarch64();
        let mut pre_template = String::new();
        let mut post_template = String::new();

        for op in operands {
            let at = c5_ops.len();
            let (reg, ty) = match op {
                HirAsmOperand::In { reg, expr } => (*reg, expr.ty),
                HirAsmOperand::Out { reg, ty, .. } | HirAsmOperand::InOut { reg, ty, .. } => {
                    (*reg, *ty)
                }
            };
            // The mask of `AsmOperand::fp_regs`.
            let (constraint, fp_regs) = match reg {
                HirAsmReg::Reg => (AsmConstraint::Reg, 0),
                // The code around the template uses these two.
                HirAsmReg::FixedGp(16 | 17) if is_a64 => (AsmConstraint::Reg, 0),
                HirAsmReg::FixedGp(r) => (AsmConstraint::Fixed(r), 0),
                HirAsmReg::Fp => (AsmConstraint::Fp, 0),
                HirAsmReg::FpLimit(count) => (AsmConstraint::Fp, (1u32 << count) - 1),
                HirAsmReg::FixedFp(r) => match named_vectors.iter().find(|named| named.0 == r) {
                    Some(&(_, first)) => (AsmConstraint::Match(first), 0),
                    None => (AsmConstraint::Fp, 1 << r),
                },
            };
            match reg {
                HirAsmReg::FixedGp(r) => clobber_regs |= 1 << r,
                // The operand has the register for itself.
                HirAsmReg::FixedFp(r) => {
                    clobber_fp_regs &= !(1 << r);
                    named_vectors.push((r, at as u8));
                }
                _ => {}
            }
            if let (HirAsmReg::FixedGp(r), AsmConstraint::Reg) = (reg, constraint) {
                use core::fmt::Write as _;
                if !matches!(op, HirAsmOperand::Out { .. }) {
                    let _ = writeln!(pre_template, "mov x{r}, %x{at}");
                }
                if !matches!(op, HirAsmOperand::In { .. }) {
                    let _ = writeln!(post_template, "mov %x{at}, x{r}");
                }
            }
            let is_vector = matches!(
                reg,
                HirAsmReg::Fp | HirAsmReg::FpLimit(_) | HirAsmReg::FixedFp(_)
            );
            let (arg, late) = match op {
                HirAsmOperand::In { expr, .. } => {
                    let is_scalar = !matches!(self.types().get(ty), TypeKind::Float(_))
                        && !self.types().is_aggregate(ty);
                    let arg = if !is_vector && is_scalar {
                        let value = self.eval_expr(expr);
                        (!self.terminated).then(|| self.as_scalar(value, ty))
                    } else {
                        let slot = self.asm_slot(is_vector, Some(expr));
                        slot.map(|slot| match is_vector {
                            true => slot,
                            false => self.b.load(slot, LoadKind::I64),
                        })
                    };
                    (arg, true)
                }
                HirAsmOperand::Out { late, .. } => (self.asm_slot(is_vector, None), *late),
                HirAsmOperand::InOut { late, in_expr, .. } => {
                    (self.asm_slot(is_vector, Some(in_expr)), *late)
                }
            };
            let Some(arg) = arg else {
                return IrVal::Void;
            };
            if let HirAsmOperand::Out { place, .. }
            | HirAsmOperand::InOut {
                out_place: place, ..
            } = op
                && let Some(place) = place
            {
                post_writes.push((arg, place, ty));
            }
            args.push(arg);
            c5_ops.push(AsmOperand {
                constraint,
                is_output: !matches!(op, HirAsmOperand::In { .. }),
                is_rw: matches!(op, HirAsmOperand::InOut { .. }),
                width: match (is_vector, self.types().size_of(ty)) {
                    (true, _) => 16,
                    (_, size @ (1 | 2 | 4)) => size as u8,
                    _ => 8,
                },
                seg: AsmSeg::None,
                static_arg: false,
                value: false,
                volatile_object: false,
                early_clobber: !late,
                fp_regs,
            });
        }

        let full_template = if pre_template.is_empty() && post_template.is_empty() {
            template.as_bytes().to_vec()
        } else {
            let mut s = pre_template;
            s.push_str(template);
            if !post_template.is_empty() {
                if !s.is_empty() && !s.ends_with('\n') {
                    s.push('\n');
                }
                s.push_str(&post_template);
            }
            s.into_bytes()
        };
        let is_basic = c5_ops.is_empty() && labels.is_empty();
        let block = AsmBlock {
            template: full_template,
            operands: c5_ops,
            clobber_regs,
            clobber_fp_regs,
            clobber_memory,
            basic: is_basic,
            volatile: volatile || !labels.is_empty() || is_basic,
        };

        if labels.is_empty() {
            let _ = self.b.inline_asm(alloc::boxed::Box::new(block), args);
            if noreturn {
                self.trap();
                return IrVal::Void;
            }
            for (slot_addr, place, oty) in post_writes {
                let (dst, packed) = self.eval_lvalue_addr_impl(place, true);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(dst, IrVal::Addr(slot_addr), oty, packed);
            }
            IrVal::Void
        } else {
            let fall_bb = self.b.new_block();
            let merge_bb = self.b.new_block();
            let mut label_bbs: Vec<BlockId> = Vec::with_capacity(labels.len());
            let mut targets: Vec<BlockId> = Vec::with_capacity(1 + labels.len());
            targets.push(fall_bb);
            for _ in labels {
                let bb = self.b.new_block();
                label_bbs.push(bb);
                targets.push(bb);
            }
            self.b
                .asm_goto(alloc::boxed::Box::new(block), args, targets);

            let mut any_reaches_merge = false;
            self.b.switch_to(fall_bb);
            self.terminated = false;
            if noreturn {
                self.trap();
            } else {
                for (slot_addr, place, oty) in post_writes {
                    let (dst, packed) = self.eval_lvalue_addr_impl(place, true);
                    if self.terminated {
                        break;
                    }
                    self.store_irval_to_addr(dst, IrVal::Addr(slot_addr), oty, packed);
                }
                if !self.terminated {
                    self.b.jmp(merge_bb);
                    any_reaches_merge = true;
                }
            }

            for (lbl_blk, bb) in labels.iter().zip(label_bbs) {
                self.b.switch_to(bb);
                self.terminated = false;
                let _ = self.eval_block(lbl_blk);
                if !self.terminated {
                    self.b.jmp(merge_bb);
                    any_reaches_merge = true;
                }
            }

            self.b.switch_to(merge_bb);
            if any_reaches_merge {
                self.terminated = false;
            } else {
                self.end_code();
            }
            IrVal::Void
        }
    }
}

pub(super) fn const_bool_expr(expr: &HirExpr) -> Option<bool> {
    match &expr.kind {
        HirExprKind::BoolLit(b) => Some(*b),
        HirExprKind::Unary {
            op: UnaryOp::Not,
            expr: inner,
        } if expr.ty == TY_BOOL => const_bool_expr(inner).map(|b| !b),
        HirExprKind::Block {
            label_id: None,
            block: blk,
        } if blk.stmts.is_empty() => blk.tail.as_deref().and_then(const_bool_expr),
        HirExprKind::Binary {
            op: BinOpKind::LogAnd,
            lhs,
            rhs,
        } => match const_bool_expr(lhs) {
            Some(false) => Some(false),
            Some(true) => const_bool_expr(rhs),
            None => None,
        },
        HirExprKind::Binary {
            op: BinOpKind::LogOr,
            lhs,
            rhs,
        } => match const_bool_expr(lhs) {
            Some(true) => Some(true),
            Some(false) => const_bool_expr(rhs),
            None => None,
        },
        _ => None,
    }
}

pub(super) fn invert_cmp_op(op: BinOpKind) -> Option<BinOpKind> {
    match op {
        BinOpKind::Eq => Some(BinOpKind::Ne),
        BinOpKind::Ne => Some(BinOpKind::Eq),
        BinOpKind::Lt => Some(BinOpKind::Ge),
        BinOpKind::Le => Some(BinOpKind::Gt),
        BinOpKind::Gt => Some(BinOpKind::Le),
        BinOpKind::Ge => Some(BinOpKind::Lt),
        _ => None,
    }
}

pub(super) fn is_all_zero_expr(expr: &HirExpr, types: &TypeTable) -> bool {
    match &expr.kind {
        HirExprKind::Unit => true,
        HirExprKind::IntLit(0) | HirExprKind::BoolLit(false) | HirExprKind::CharLit(0) => true,
        HirExprKind::Cast { expr: inner } => {
            matches!(
                types.get(expr.ty),
                TypeKind::Int(_) | TypeKind::Ptr { .. } | TypeKind::Bool | TypeKind::Char
            ) && is_all_zero_expr(inner, types)
        }
        HirExprKind::StructInit { fields } => {
            fields.iter().all(|(_, e)| is_all_zero_expr(e, types))
        }
        HirExprKind::TupleInit(es) | HirExprKind::ArrayInit(es) => {
            es.iter().all(|e| is_all_zero_expr(e, types))
        }
        HirExprKind::ArrayRepeat { value, .. } => is_all_zero_expr(value, types),
        _ => false,
    }
}
