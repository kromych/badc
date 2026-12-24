//! Control flow, aggregate initializers, binary/cast ops, and inline asm lowering.

use super::*;

fn overflow_message(op: BinOpKind) -> &'static str {
    match op {
        BinOpKind::Add => "attempt to add with overflow",
        BinOpKind::Sub => "attempt to subtract with overflow",
        BinOpKind::Mul => "attempt to multiply with overflow",
        BinOpKind::Div => "attempt to divide with overflow",
        BinOpKind::Rem => "attempt to calculate the remainder with overflow",
        BinOpKind::Shl => "attempt to shift left with overflow",
        BinOpKind::Shr => "attempt to shift right with overflow",
        _ => unreachable!("not a checked operator"),
    }
}

fn zero_divisor_message(op: BinOpKind) -> &'static str {
    if op == BinOpKind::Div {
        "attempt to divide by zero"
    } else {
        "attempt to calculate the remainder with a divisor of zero"
    }
}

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
        let bb_then = self.b.new_block();
        let has_val = !self.types().is_zero_sized(ty);
        if else_expr.is_none() && !has_val {
            let bb_merge = self.b.new_block();
            self.emit_branch_cond(cond, bb_then, bb_merge);
            self.b.switch_to(bb_then);
            self.terminated = false;
            let _ = self.eval_block(then_blk);
            if !self.terminated {
                self.b.jmp(bb_merge);
            }
            self.terminated = false;
            self.b.switch_to(bb_merge);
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

        self.emit_branch_cond(cond, bb_then, bb_else);

        self.b.switch_to(bb_then);
        self.terminated = false;
        let tv = self.eval_block_into(then_blk, branch_dst);
        let then_term = self.terminated;
        if !then_term {
            if has_val && branch_dst.is_none() {
                self.store_irval_to_slot(rslot, tv, ty);
            }
            self.b.jmp(bb_merge);
        }

        self.b.switch_to(bb_else);
        self.terminated = false;
        if let Some(ee) = else_expr {
            let else_scope = self.push_scope();
            let ev = self.eval_expr_into(ee, branch_dst);
            if !self.terminated {
                if has_val && branch_dst.is_none() {
                    self.store_irval_to_slot(rslot, ev, ty);
                }
                self.end_scope(else_scope, None);
                self.b.jmp(bb_merge);
            } else {
                self.scopes.pop();
            }
        } else {
            self.b.jmp(bb_merge);
        }
        let else_term = self.terminated;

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

    pub(super) fn eval_struct_init(
        &mut self,
        fields: &[(usize, HirExpr)],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        if self.types().is_zero_sized(ty) {
            for (_, fe) in fields {
                let _ = self.eval_expr(fe);
            }
            return IrVal::Void;
        }
        let (st_fields, size, align, packed) = match self.types().get(ty).clone() {
            TypeKind::Struct(s) => (
                s.fields.clone(),
                s.size as i64,
                s.align.max(1) as u32,
                s.repr.packed.is_some(),
            ),
            _ => return IrVal::Void,
        };
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        let need_zero = fields.len() != st_fields.len()
            || !struct_has_no_padding(self.types(), &st_fields, size as u64);
        if need_zero {
            self.b.mzero(addr, size, align);
        }
        for (fidx, fe) in fields {
            let fi = &st_fields[*fidx];
            let faddr = if fi.offset == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, fi.offset as i64)
            };
            if !packed && self.types().is_aggregate(fi.ty) && !self.types().is_zero_sized(fi.ty) {
                let _ = self.eval_expr_into(fe, Some(AggDst::FreshAddr(faddr)));
                if self.terminated {
                    return IrVal::Void;
                }
            } else {
                let fv = self.eval_expr(fe);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(faddr, fv, fi.ty, packed);
            }
        }
        IrVal::Addr(addr)
    }

    pub(super) fn eval_enum_init(
        &mut self,
        variant_idx: usize,
        discriminant: i128,
        fields: &[(usize, HirExpr)],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let (has_payload, tag_ty, payload_off, vfields, size, align, niche, tagless_zst) =
            match self.types().get(ty).clone() {
                TypeKind::Enum(e) => (
                    e.has_payload,
                    e.tag_ty,
                    e.payload_offset,
                    e.variants[variant_idx].fields.clone(),
                    e.size as i64,
                    e.align.max(1) as u32,
                    e.niche,
                    e.tagless_zst,
                ),
                _ => return IrVal::Void,
            };
        if !has_payload {
            if matches!(
                self.types().int_kind(tag_ty),
                Some(IntKind::I128 | IntKind::U128)
            ) {
                let addr = match dst {
                    Some(d) => self.agg_dst_addr(d),
                    None => self.alloc_temp_addr(ty),
                };
                let (lo, hi) = imm_i128(&mut self.b, discriminant);
                store_i128(&mut self.b, addr, lo, hi);
                return IrVal::Addr(addr);
            }
            return IrVal::Scalar(self.b.imm(discriminant as i64));
        }
        if tagless_zst {
            for (_, fe) in fields {
                let _ = self.eval_expr(fe);
                if self.terminated {
                    return IrVal::Void;
                }
            }
            return IrVal::Void;
        }
        if let Some(niche) = niche {
            if variant_idx == niche.none_idx {
                if !self.types().is_aggregate(ty) {
                    for (_, fe) in fields {
                        let _ = self.eval_expr(fe);
                        if self.terminated {
                            return IrVal::Void;
                        }
                    }
                    return self.emit_niche_none_val(ty, niche, dst);
                }
                let res = self.emit_niche_none_val(ty, niche, dst);
                if let IrVal::Addr(addr) = res {
                    for (fidx, fe) in fields {
                        let fi = &vfields[*fidx];
                        if self.types().is_zero_sized(fi.ty) {
                            let _ = self.eval_expr(fe);
                            if self.terminated {
                                return IrVal::Void;
                            }
                        } else {
                            let faddr = if fi.offset == 0 {
                                addr
                            } else {
                                self.b.binop_imm(BinOp::Add, addr, fi.offset as i64)
                            };
                            if self.types().is_aggregate(fi.ty) {
                                let _ = self.eval_expr_into(fe, Some(AggDst::FreshAddr(faddr)));
                                if self.terminated {
                                    return IrVal::Void;
                                }
                            } else {
                                let fv = self.eval_expr(fe);
                                if self.terminated {
                                    return IrVal::Void;
                                }
                                self.store_irval_to_addr(faddr, fv, fi.ty, false);
                            }
                        }
                    }
                }
                return res;
            }
            debug_assert_eq!(variant_idx, niche.some_idx);
            if !self.types().is_aggregate(ty) {
                let mut payload_val: Option<ValueId> = None;
                for (fidx, fe) in fields {
                    let fi = &vfields[*fidx];
                    let fv = self.eval_expr(fe);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    if !self.types().is_zero_sized(fi.ty) {
                        payload_val = Some(self.as_scalar(fv, niche.niche_ty));
                    }
                }
                return IrVal::Scalar(payload_val.unwrap_or_else(|| self.b.imm(0)));
            }
            let addr = match dst {
                Some(d) => self.agg_dst_addr(d),
                None => self.alloc_temp_addr(ty),
            };
            let need_zero =
                niche.payload_ty == TY_UNIT || size as u64 > self.types().size_of(niche.payload_ty);
            if need_zero {
                self.b.mzero(addr, size, align);
            }
            for (fidx, fe) in fields {
                let fi = &vfields[*fidx];
                if self.types().is_zero_sized(fi.ty) {
                    let _ = self.eval_expr(fe);
                    if self.terminated {
                        return IrVal::Void;
                    }
                } else {
                    let faddr = if fi.offset == 0 {
                        addr
                    } else {
                        self.b.binop_imm(BinOp::Add, addr, fi.offset as i64)
                    };
                    if self.types().is_aggregate(fi.ty) {
                        let _ = self.eval_expr_into(fe, Some(AggDst::FreshAddr(faddr)));
                        if self.terminated {
                            return IrVal::Void;
                        }
                    } else {
                        let fv = self.eval_expr(fe);
                        if self.terminated {
                            return IrVal::Void;
                        }
                        self.store_irval_to_addr(faddr, fv, fi.ty, false);
                    }
                }
            }
            return IrVal::Addr(addr);
        }
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        let tag_sz = self.types().size_of(tag_ty);
        let fields_sz: u64 = vfields.iter().map(|f| self.types().size_of(f.ty)).sum();
        let need_zero = fields.len() != vfields.len()
            || tag_sz != payload_off
            || payload_off + fields_sz != size as u64;
        if need_zero {
            self.b.mzero(addr, size, align);
        }
        if tag_ty != TY_UNIT {
            if matches!(
                self.types().int_kind(tag_ty),
                Some(IntKind::I128 | IntKind::U128)
            ) {
                let (lo, hi) = imm_i128(&mut self.b, discriminant);
                store_i128(&mut self.b, addr, lo, hi);
            } else {
                let tag_v = self.b.imm(discriminant as i64);
                let tag_sk = store_kind_for(self.types(), tag_ty);
                self.b.store(addr, tag_v, tag_sk);
            }
        }
        for (fidx, fe) in fields {
            let fi = &vfields[*fidx];
            let off = (payload_off + fi.offset) as i64;
            let faddr = if off == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, off)
            };
            if self.types().is_aggregate(fi.ty) && !self.types().is_zero_sized(fi.ty) {
                let _ = self.eval_expr_into(fe, Some(AggDst::FreshAddr(faddr)));
                if self.terminated {
                    return IrVal::Void;
                }
            } else {
                let fv = self.eval_expr(fe);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(faddr, fv, fi.ty, false);
            }
        }
        IrVal::Addr(addr)
    }

    pub(super) fn eval_tuple_init(
        &mut self,
        elems: &[HirExpr],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        if self.types().is_zero_sized(ty) {
            for e in elems {
                let _ = self.eval_expr(e);
            }
            return IrVal::Void;
        }
        let (offsets, etys, size, align) = match self.types().get(ty).clone() {
            TypeKind::Tuple(t) => (t.offsets, t.elems, t.size as i64, t.align.max(1) as u32),
            _ => return IrVal::Void,
        };
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        let sum_sz: u64 = etys.iter().map(|&t| self.types().size_of(t)).sum();
        if elems.len() != etys.len() || sum_sz != size as u64 {
            self.b.mzero(addr, size, align);
        }
        for (i, e) in elems.iter().enumerate() {
            let off = offsets[i] as i64;
            let eaddr = if off == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, off)
            };
            if self.types().is_aggregate(etys[i]) && !self.types().is_zero_sized(etys[i]) {
                let _ = self.eval_expr_into(e, Some(AggDst::FreshAddr(eaddr)));
                if self.terminated {
                    return IrVal::Void;
                }
            } else {
                let ev = self.eval_expr(e);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(eaddr, ev, etys[i], false);
            }
        }
        IrVal::Addr(addr)
    }

    pub(super) fn eval_array_init(
        &mut self,
        elems: &[HirExpr],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        if self.types().is_zero_sized(ty) {
            for e in elems {
                let _ = self.eval_expr(e);
            }
            return IrVal::Void;
        }
        let elem_ty = match self.types().get(ty) {
            TypeKind::Array { elem, .. } => *elem,
            _ => return IrVal::Void,
        };
        let esz = self.types().size_of(elem_ty) as i64;
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        for (i, e) in elems.iter().enumerate() {
            let off = (i as i64) * esz;
            let eaddr = if off == 0 {
                addr
            } else {
                self.b.binop_imm(BinOp::Add, addr, off)
            };
            if self.types().is_aggregate(elem_ty) && !self.types().is_zero_sized(elem_ty) {
                let _ = self.eval_expr_into(e, Some(AggDst::FreshAddr(eaddr)));
                if self.terminated {
                    return IrVal::Void;
                }
            } else {
                let ev = self.eval_expr(e);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_irval_to_addr(eaddr, ev, elem_ty, false);
            }
        }
        IrVal::Addr(addr)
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
            let idx_slot = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(idx_slot, z, StoreKind::I64);
            let bb_h = self.b.new_block();
            let bb_b = self.b.new_block();
            let bb_d = self.b.new_block();
            self.b.jmp(bb_h);
            self.b.switch_to(bb_h);
            let i = self.b.load_local(idx_slot, LoadKind::I64);
            let c = self.b.binop_imm(BinOp::Ult, i, len as i64);
            self.b.branch_nonzero(c, bb_b, bb_d);
            self.b.switch_to(bb_b);
            let off = self.b.binop_imm(BinOp::Mul, i, esz);
            let edst = self.b.binop(BinOp::Add, addr, off);
            let elem_v = self.load_irval_from_slot(val_slot, elem_ty);
            self.store_irval_to_addr(edst, elem_v, elem_ty, false);
            let next = self.b.binop_imm(BinOp::Add, i, 1);
            self.b.store_local(idx_slot, next, StoreKind::I64);
            self.b.jmp(bb_h);
            self.b.switch_to(bb_d);
            if val_slot < 0 {
                let _ = self.b.lifetime_end(val_slot);
            }
        }
        IrVal::Addr(addr)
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
            TypeKind::Enum(e) => !e.has_payload,
            _ => false,
        }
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
            let rv = self.eval_expr(rhs);
            if !self.terminated {
                let rs = self.as_scalar(rv, TY_BOOL);
                self.b.store_local(rslot, rs, StoreKind::I8);
                self.b.jmp(bb_done);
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
            let (lo, hi) = load_i128(&mut self.b, addr);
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
        self.trap_if(bad, overflow_message(op));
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
            self.trap_if(zero, zero_divisor_message(op));
        }
        if kind.signed() && known.is_none_or(|k| k == -1) {
            let minus_one = self.b.binop_imm(BinOp::Eq, r, -1);
            let min = self.b.binop_imm(BinOp::Eq, l, kind.min_val() as i64);
            let bad = self.b.binop(BinOp::And, minus_one, min);
            self.trap_if(bad, overflow_message(op));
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
        self.trap_if(bad, overflow_message(op));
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
        // Structural equality `==` / `!=` for references (`&str`, `&[T]`, `&T`),
        // aggregates (`Struct`, `Enum`, `Tuple`, `Array`), and zero-sized types.
        if matches!(op, BinOpKind::Eq | BinOpKind::Ne)
            && (self.types().is_zero_sized(lty)
                || matches!(
                    self.types().get(lty),
                    TypeKind::Ref { .. }
                        | TypeKind::Struct(_)
                        | TypeKind::Tuple(_)
                        | TypeKind::Array { .. }
                )
                || matches!(self.types().get(lty), TypeKind::Enum(e) if e.has_payload))
        {
            let eq = self.emit_structural_eq(lv, rv, lty);
            return IrVal::Scalar(if op == BinOpKind::Ne {
                self.b.binop_imm(BinOp::Eq, eq, 0)
            } else {
                eq
            });
        }

        // Structural ordering `<` / `<=` / `>` / `>=` for aggregates, payload/fieldless enums,
        // references, and zero-sized types.
        if matches!(
            op,
            BinOpKind::Lt | BinOpKind::Le | BinOpKind::Gt | BinOpKind::Ge
        ) && (self.types().is_zero_sized(lty)
            || matches!(
                self.types().get(lty),
                TypeKind::Ref { .. }
                    | TypeKind::Struct(_)
                    | TypeKind::Tuple(_)
                    | TypeKind::Array { .. }
                    | TypeKind::Enum(_)
            ))
        {
            return IrVal::Scalar(self.emit_structural_ord(op, lv, rv, lty));
        }

        // 128-bit integers.
        if matches!(
            self.types().int_kind(lty),
            Some(IntKind::I128 | IntKind::U128)
        ) {
            let signed = self.types().is_signed_int(lty);
            let la = self.materialize_addr(lv, lty);
            let (alo, ahi) = load_i128(&mut self.b, la);
            if matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
                let amt = self.shift_amount(op, rv, rty, 128);
                let (rlo, rhi) = if op == BinOpKind::Shl {
                    shl128(&mut self.b, alo, ahi, amt)
                } else {
                    shr128(&mut self.b, alo, ahi, amt, signed)
                };
                let dst = self.alloc_temp_addr(out_ty);
                store_i128(&mut self.b, dst, rlo, rhi);
                return IrVal::Addr(dst);
            }
            let ra = self.materialize_addr(rv, rty);
            let (blo, bhi) = load_i128(&mut self.b, ra);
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
                        self.trap_if(is_z, zero_divisor_message(op));
                        if signed {
                            let ones = self.b.binop(BinOp::And, blo, bhi);
                            let minus_one = self.b.binop_imm(BinOp::Eq, ones, -1);
                            let lo_zero = self.b.binop_imm(BinOp::Eq, alo, 0);
                            let hi_min = self.b.binop_imm(BinOp::Eq, ahi, i64::MIN);
                            let min = self.b.binop(BinOp::And, lo_zero, hi_min);
                            let bad = self.b.binop(BinOp::And, minus_one, min);
                            self.trap_if(bad, overflow_message(op));
                        }
                    }
                    let (qlo, qhi, remlo, remhi) = if signed {
                        sdivmod128(&mut self.b, alo, ahi, blo, bhi)
                    } else {
                        udivmod128(&mut self.b, alo, ahi, blo, bhi)
                    };
                    if op == BinOpKind::Div {
                        (qlo, qhi)
                    } else {
                        (remlo, remhi)
                    }
                }
                _ => unreachable!("not an operator on integers"),
            };
            if self.overflow_checks {
                self.check_binary128(op, (alo, ahi), (blo, bhi), (rlo, rhi), signed);
            }
            let dst = self.alloc_temp_addr(out_ty);
            store_i128(&mut self.b, dst, rlo, rhi);
            return IrVal::Addr(dst);
        }

        // Floating-point operations.
        if self.types().is_float(lty) {
            let l = self.as_scalar(lv, lty);
            let r = self.as_scalar(rv, rty);
            let is_f32 = lty == TY_F32;
            if op == BinOpKind::Rem {
                let fmod_name = if is_f32 { "fmodf" } else { "fmod" };
                let bind = self
                    .m
                    .ensure_c_binding_typed(fmod_name, &[lty, rty], lty, false);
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
                    self.trap_if(bad, overflow_message(op));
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
        let src_ty = inner.ty;
        let v = self.eval_expr(inner);
        if self.terminated || src_ty == target {
            return v;
        }
        // Single-variant fieldless enum is zero-sized (no stored tag), so casting it to an
        // integer always yields its sole variant's discriminant.
        if let TypeKind::Enum(e) = self.types().get(src_ty).clone()
            && !e.has_payload
            && e.variants.len() == 1
            && self.types().is_int(target)
        {
            let disc = e.variants[0].discriminant;
            if matches!(
                self.types().int_kind(target),
                Some(IntKind::I128 | IntKind::U128)
            ) {
                let addr = self.alloc_temp_addr(target);
                let (lo, hi) = imm_i128(&mut self.b, disc);
                store_i128(&mut self.b, addr, lo, hi);
                return IrVal::Addr(addr);
            }
            let raw = self.b.imm(disc as i64);
            return IrVal::Scalar(self.normalize_int(raw, target));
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

        let src_128 = matches!(
            self.types().int_kind(src_ty),
            Some(IntKind::I128 | IntKind::U128)
        );
        let dst_128 = matches!(
            self.types().int_kind(target),
            Some(IntKind::I128 | IntKind::U128)
        );
        let src_fp = self.types().is_float(src_ty);
        let dst_fp = self.types().is_float(target);
        if src_128 && dst_128 {
            return v;
        }
        if src_128 && dst_fp {
            let a = self.materialize_addr(v, src_ty);
            let (lo, hi) = load_i128(&mut self.b, a);
            let two64 = self.f64_const(18446744073709551616.0_f64);
            let f64_res = if self.types().is_signed_int(src_ty) {
                let is_neg = self.b.binop_imm(BinOp::Lt, hi, 0);
                let (nlo, nhi) = neg128(&mut self.b, lo, hi);
                let alo = choose_i64(&mut self.b, is_neg, nlo, lo);
                let ahi = choose_i64(&mut self.b, is_neg, nhi, hi);
                let f_hi = self.b.fp_cast(FpCastKind::UIntToFp, ahi);
                let f_lo = self.b.fp_cast(FpCastKind::UIntToFp, alo);
                let hi_scaled = self.b.binop(BinOp::Fmul, f_hi, two64);
                let mag = self.b.binop(BinOp::Fadd, hi_scaled, f_lo);
                let neg_mag = self.b.fneg(mag);
                self.choose_f64(is_neg, neg_mag, mag)
            } else {
                let f_hi = self.b.fp_cast(FpCastKind::UIntToFp, hi);
                let f_lo = self.b.fp_cast(FpCastKind::UIntToFp, lo);
                let hi_scaled = self.b.binop(BinOp::Fmul, f_hi, two64);
                self.b.binop(BinOp::Fadd, hi_scaled, f_lo)
            };
            let out = if target == TY_F32 {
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
                self.choose_f64(is_neg, zero_f, f)
            };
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
            store_i128(&mut self.b, dst, rlo, rhi);
            return IrVal::Addr(dst);
        }
        if src_128 {
            let a = self.materialize_addr(v, src_ty);
            let (lo, _) = load_i128(&mut self.b, a);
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
            store_i128(&mut self.b, dst, s, hi);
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
            let kind = if self.types().is_signed_int(target) {
                FpCastKind::FpToInt
            } else {
                FpCastKind::UFpToInt
            };
            let iv = self.b.fp_cast(kind, f64_v);
            return IrVal::Scalar(self.normalize_int(iv, target));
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
            HirExprKind::Field { base, offset, .. } => {
                let (data, meta) = self.eval_fat_place_ptr(base)?;
                let base_pack = match self.types().get(base.ty) {
                    TypeKind::Struct(st) => st.repr.packed.map(|p| u64::from(p.max(1))),
                    _ => None,
                };
                let new_data = if *offset == 0 {
                    data
                } else if base_pack != Some(1) && self.types().unsized_tail_is_dyn(expr.ty) {
                    let aligned_off = self.align_up_dyn_offset(*offset, meta, base_pack);
                    self.b.binop(BinOp::Add, data, aligned_off)
                } else {
                    self.b.binop_imm(BinOp::Add, data, *offset as i64)
                };
                Some((new_data, meta))
            }
            _ => None,
        }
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
        let is_a64 = self.m.target.is_aarch64();
        let mut pre_template = String::new();
        let mut post_template = String::new();

        let map_reg = |reg: HirAsmReg| -> (AsmConstraint, u8, bool, u32, u32, Option<u8>) {
            match reg {
                HirAsmReg::Reg => (AsmConstraint::Reg, 0, false, 0, 0, None),
                HirAsmReg::Fp => (AsmConstraint::Fp, 0, true, 0, 0, None),
                HirAsmReg::FpLimit(lim) => (AsmConstraint::Fp, lim, true, 0, 0, None),
                HirAsmReg::FixedGp(r) if is_a64 && matches!(r, 16 | 17) => {
                    (AsmConstraint::Reg, 0, false, 1u32 << r, 0, Some(r))
                }
                HirAsmReg::FixedGp(r) => (AsmConstraint::Fixed(r), 0, false, 1u32 << r, 0, None),
                HirAsmReg::FixedFp(r) => (AsmConstraint::Fp, 0, true, 0, 1u32 << r, None),
            }
        };

        for op in operands {
            let op_idx = c5_ops.len();
            match op {
                HirAsmOperand::In { reg, expr } => {
                    let (constraint, fp_limit, is_fp, gpr_c, fpr_c, a64_scratch) = map_reg(*reg);
                    if let Some(sr) = a64_scratch {
                        use core::fmt::Write as _;
                        let _ = writeln!(pre_template, "mov x{sr}, %x{op_idx}");
                    }
                    clobber_regs |= gpr_c;
                    clobber_fp_regs |= fpr_c;
                    let val = self.eval_expr(expr);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    if is_fp {
                        let slot = self.b.alloc_synthetic_struct(16, 16);
                        self.record_scope_slot(slot);
                        let slot_addr = self.local_addr_tracked(slot);
                        let z = self.b.imm(0);
                        self.b.store(slot_addr, z, StoreKind::I64);
                        let hi = self.b.binop_imm(BinOp::Add, slot_addr, 8);
                        self.b.store(hi, z, StoreKind::I64);
                        self.store_irval_to_addr(slot_addr, val, expr.ty, false);
                        args.push(slot_addr);
                        c5_ops.push(AsmOperand {
                            constraint,
                            is_output: false,
                            is_rw: false,
                            width: 16,
                            seg: AsmSeg::None,
                            static_arg: false,
                            value: false,
                            volatile_object: false,
                            early_clobber: false,
                            fp_limit,
                        });
                    } else {
                        let sz = self.types().size_of(expr.ty);
                        let width = match sz {
                            1 => 1,
                            2 => 2,
                            4 => 4,
                            _ => 8,
                        };
                        let arg_val = if matches!(self.types().get(expr.ty), TypeKind::Float(_))
                            || self.types().is_aggregate(expr.ty)
                        {
                            let slot = self.b.alloc_synthetic_local();
                            self.record_scope_slot(slot);
                            let slot_addr = self.local_addr_tracked(slot);
                            let z = self.b.imm(0);
                            self.b.store(slot_addr, z, StoreKind::I64);
                            self.store_irval_to_addr(slot_addr, val, expr.ty, false);
                            self.b.load(slot_addr, LoadKind::I64)
                        } else {
                            self.as_scalar(val, expr.ty)
                        };
                        args.push(arg_val);
                        c5_ops.push(AsmOperand {
                            constraint,
                            is_output: false,
                            is_rw: false,
                            width,
                            seg: AsmSeg::None,
                            static_arg: false,
                            value: false,
                            volatile_object: false,
                            early_clobber: false,
                            fp_limit,
                        });
                    }
                }
                HirAsmOperand::Out {
                    reg,
                    late,
                    place,
                    ty: oty,
                } => {
                    let (constraint, fp_limit, is_fp, gpr_c, fpr_c, a64_scratch) = map_reg(*reg);
                    if let Some(sr) = a64_scratch {
                        use core::fmt::Write as _;
                        let _ = writeln!(post_template, "mov %x{op_idx}, x{sr}");
                    }
                    clobber_regs |= gpr_c;
                    clobber_fp_regs |= fpr_c;
                    let (slot_addr, width) = if is_fp {
                        let slot = self.b.alloc_synthetic_struct(16, 16);
                        self.record_scope_slot(slot);
                        (self.local_addr_tracked(slot), 16u8)
                    } else {
                        let slot = self.b.alloc_synthetic_local();
                        self.record_scope_slot(slot);
                        let sz = self.types().size_of(*oty);
                        let w = match sz {
                            1 => 1,
                            2 => 2,
                            4 => 4,
                            _ => 8,
                        };
                        (self.local_addr_tracked(slot), w)
                    };
                    args.push(slot_addr);
                    c5_ops.push(AsmOperand {
                        constraint,
                        is_output: true,
                        is_rw: false,
                        width,
                        seg: AsmSeg::None,
                        static_arg: false,
                        value: false,
                        volatile_object: false,
                        early_clobber: !*late,
                        fp_limit,
                    });
                    if let Some(p) = place {
                        post_writes.push((slot_addr, p, *oty));
                    }
                }
                HirAsmOperand::InOut {
                    reg,
                    late,
                    in_expr,
                    out_place,
                    ty: oty,
                } => {
                    let (constraint, fp_limit, is_fp, gpr_c, fpr_c, a64_scratch) = map_reg(*reg);
                    if let Some(sr) = a64_scratch {
                        use core::fmt::Write as _;
                        let _ = writeln!(pre_template, "mov x{sr}, %x{op_idx}");
                        let _ = writeln!(post_template, "mov %x{op_idx}, x{sr}");
                    }
                    clobber_regs |= gpr_c;
                    clobber_fp_regs |= fpr_c;
                    let in_val = self.eval_expr(in_expr);
                    if self.terminated {
                        return IrVal::Void;
                    }
                    let (slot_addr, width) = if is_fp {
                        let slot = self.b.alloc_synthetic_struct(16, 16);
                        self.record_scope_slot(slot);
                        let a = self.local_addr_tracked(slot);
                        let z = self.b.imm(0);
                        self.b.store(a, z, StoreKind::I64);
                        let hi = self.b.binop_imm(BinOp::Add, a, 8);
                        self.b.store(hi, z, StoreKind::I64);
                        self.store_irval_to_addr(a, in_val, in_expr.ty, false);
                        (a, 16u8)
                    } else {
                        let slot = self.b.alloc_synthetic_local();
                        self.record_scope_slot(slot);
                        let a = self.local_addr_tracked(slot);
                        let z = self.b.imm(0);
                        self.b.store(a, z, StoreKind::I64);
                        self.store_irval_to_addr(a, in_val, in_expr.ty, false);
                        let sz = self.types().size_of(*oty);
                        let w = match sz {
                            1 => 1,
                            2 => 2,
                            4 => 4,
                            _ => 8,
                        };
                        (a, w)
                    };
                    args.push(slot_addr);
                    c5_ops.push(AsmOperand {
                        constraint,
                        is_output: true,
                        is_rw: true,
                        width,
                        seg: AsmSeg::None,
                        static_arg: false,
                        value: false,
                        volatile_object: false,
                        early_clobber: !*late,
                        fp_limit,
                    });
                    if let Some(p) = out_place {
                        post_writes.push((slot_addr, p, *oty));
                    }
                }
            }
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
                let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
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
                let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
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
                self.b.unreachable();
                self.terminated = true;
            }
            IrVal::Void
        }
    }
}

pub(crate) fn is_place_expr(expr: &HirExpr) -> bool {
    matches!(
        expr.kind,
        HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::Unary {
                op: UnaryOp::Deref,
                ..
            }
            | HirExprKind::Field { .. }
            | HirExprKind::UnionField { .. }
            | HirExprKind::Index { .. }
    )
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

pub(crate) fn collect_pat_local_ids(pat: &HirPat, out: &mut Vec<LocalId>) {
    match &pat.kind {
        HirPatKind::Binding { local, subpat, .. } => {
            out.push(*local);
            if let Some(sub) = subpat {
                collect_pat_local_ids(sub, out);
            }
        }
        HirPatKind::Deref(inner) => collect_pat_local_ids(inner, out),
        HirPatKind::EnumVariant(ev) => {
            for (_, p) in &ev.fields {
                collect_pat_local_ids(p, out);
            }
        }
        HirPatKind::Struct { fields } => {
            for (_, p) in fields {
                collect_pat_local_ids(p, out);
            }
        }
        HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
            for (_, p) in elems {
                collect_pat_local_ids(p, out);
            }
        }
        HirPatKind::Slice(sp) => {
            for p in &sp.prefix {
                collect_pat_local_ids(p, out);
            }
            if let Some(rl) = sp.rest_binding {
                out.push(rl);
            }
            for p in &sp.suffix {
                collect_pat_local_ids(p, out);
            }
        }
        HirPatKind::Or(alts) => {
            if let Some(first) = alts.first() {
                collect_pat_local_ids(first, out);
            }
        }
        _ => {}
    }
}

pub(super) fn expr_assigns_addr_of(expr: &HirExpr) -> bool {
    match &expr.kind {
        HirExprKind::Assign { rhs, .. } | HirExprKind::CompoundAssign { rhs, .. } => {
            expr_contains_addr_of(rhs)
        }
        HirExprKind::PtrWrite { val, .. } => expr_contains_addr_of(val),
        _ => false,
    }
}

pub(super) fn expr_contains_addr_of(expr: &HirExpr) -> bool {
    match &expr.kind {
        HirExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            ..
        } => true,
        HirExprKind::Cast { expr: inner } | HirExprKind::Transmute(inner) => {
            expr_contains_addr_of(inner)
        }
        HirExprKind::StructInit { fields } => fields.iter().any(|(_, e)| expr_contains_addr_of(e)),
        HirExprKind::EnumInit(ei) => ei.fields.iter().any(|(_, e)| expr_contains_addr_of(e)),
        HirExprKind::TupleInit(es) | HirExprKind::ArrayInit(es) => {
            es.iter().any(expr_contains_addr_of)
        }
        HirExprKind::If {
            then_blk,
            else_expr,
            ..
        } => {
            then_blk.tail.as_deref().is_some_and(expr_contains_addr_of)
                || else_expr.as_deref().is_some_and(expr_contains_addr_of)
        }
        HirExprKind::Block { block, .. } => {
            block.tail.as_deref().is_some_and(expr_contains_addr_of)
        }
        _ => false,
    }
}

pub(super) fn struct_has_no_padding(
    types: &TypeTable,
    fields: &[StructFieldInfo],
    size: u64,
) -> bool {
    fields.iter().map(|f| types.size_of(f.ty)).sum::<u64>() == size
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
