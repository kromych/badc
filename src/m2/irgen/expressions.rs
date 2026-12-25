//! Address calculation and expression lowering.

use super::super::types::PackedField;
use super::{
    BinOp, F128, FuncIrGen, IntWidth, LoadKind, LocalStorage, M2TypeId, M2TypeKind, ModuleIrGen,
    OpenArraySource, OpenDimLen, ParamStorage, RealWidth, StoreKind, TypedBinaryOp, TypedExpr,
    TypedExprKind, TypedLValue, TypedLValueKind, TypedSetElem, TypedUnaryOp, UpvalueTarget,
    ValueId, load_kind_for, store_kind_for,
};

impl<'m, 'a, 'b> FuncIrGen<'m, 'a, 'b> {
    pub(super) fn emit_lvalue_addr(&mut self, lv: &TypedLValue) -> ValueId {
        match &lv.kind {
            TypedLValueKind::Global(gid) => {
                let g = &self.module.typed.globals[gid.index()];
                if let Some(hw_addr) = g.address {
                    self.b.imm(hw_addr as i64)
                } else if let Some(sym) = self.module.global_externs[gid.index()] {
                    self.b.imm_data_extern(sym)
                } else {
                    let off = self.module.global_offsets[gid.index()].expect("global offset");
                    self.b.imm_data(off)
                }
            }
            TypedLValueKind::Local(lid) => match self.local_slots[lid.index()] {
                LocalStorage::Scalar(slot) | LocalStorage::Aggregate(slot) => {
                    self.b.local_addr(slot)
                }
                LocalStorage::Captured(off) => {
                    let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                    self.b.binop_imm(BinOp::Add, cf, off as i64)
                }
            },
            TypedLValueKind::Param { id, is_var } => match &self.param_slots[id.index()] {
                ParamStorage::Scalar(slot) => {
                    if *is_var {
                        self.b.load_local(*slot, LoadKind::I64)
                    } else {
                        self.b.local_addr(*slot)
                    }
                }
                ParamStorage::Aggregate(slot) => self.b.local_addr(*slot),
                ParamStorage::OpenArray { ptr_slot, .. } => {
                    self.b.load_local(*ptr_slot, LoadKind::I64)
                }
                ParamStorage::Captured(off) => {
                    let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                    let addr = self.b.binop_imm(BinOp::Add, cf, *off as i64);
                    let is_open = matches!(
                        self.types()
                            .get(self.types().resolve_opaque(self.proc.params[id.index()].ty))
                            .kind,
                        M2TypeKind::OpenArray { .. }
                    );
                    if *is_var || is_open {
                        self.b.load(addr, LoadKind::I64)
                    } else {
                        addr
                    }
                }
            },
            TypedLValueKind::Upvalue {
                hops,
                owner,
                target,
            } => {
                let frame_ptr = self.walk_static_link(*hops);
                let layout = &self.module.capture_layouts[owner.index()];
                match target {
                    UpvalueTarget::Local(lid) => {
                        let off = layout.local_offsets[lid.index()].expect("captured local");
                        self.b.binop_imm(BinOp::Add, frame_ptr, off as i64)
                    }
                    UpvalueTarget::Param { id, is_var } => {
                        let off = layout.param_offsets[id.index()].expect("captured param");
                        let addr = self.b.binop_imm(BinOp::Add, frame_ptr, off as i64);
                        let pty = self.module.typed.procs[owner.index()].params[id.index()].ty;
                        let is_open = matches!(
                            self.types().get(self.types().resolve_opaque(pty)).kind,
                            M2TypeKind::OpenArray { .. }
                        );
                        if *is_var || is_open {
                            self.b.load(addr, LoadKind::I64)
                        } else {
                            addr
                        }
                    }
                }
            }
            TypedLValueKind::ConstData(bytes) => {
                let resolved = self.types().resolve_opaque(lv.ty);
                let al = (self.types().get(resolved).align as usize).max(8);
                let off = self.module.alloc_data(bytes, al, true);
                self.b.imm_data(off)
            }
            TypedLValueKind::WithBase(lid) => match self.local_slots[lid.index()] {
                LocalStorage::Scalar(slot) => self.b.load_local(slot, LoadKind::I64),
                LocalStorage::Captured(off) => {
                    let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                    let addr = self.b.binop_imm(BinOp::Add, cf, off as i64);
                    self.b.load(addr, LoadKind::I64)
                }
                LocalStorage::Aggregate(_) => unreachable!(),
            },
            TypedLValueKind::Field { base, offset, .. } => {
                let base_addr = self.emit_lvalue_addr(base);
                if *offset == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, *offset as i64)
                }
            }
            TypedLValueKind::Index {
                base,
                index,
                low,
                len,
                elem_stride,
            } => {
                let base_addr = self.emit_lvalue_addr(base);
                let mut idx = self.emit_expr(index);
                if *low != 0 {
                    idx = self.b.binop_imm(BinOp::Sub, idx, *low as i64);
                }
                if self.module.runtime_checks {
                    let ok = self.b.binop_imm(BinOp::Ult, idx, *len as i64);
                    self.emit_guard(ok, 0, "array index out of bounds");
                }
                let off = self.b.binop_imm(BinOp::Mul, idx, *elem_stride as i64);
                self.b.binop(BinOp::Add, base_addr, off)
            }
            TypedLValueKind::OpenIndex {
                base,
                index,
                elem_stride,
                bound,
                inner_dims,
            } => {
                let base_addr = self.emit_lvalue_addr(base);
                let idx = self.emit_expr(index);
                if self.module.runtime_checks {
                    let hi = self.emit_open_dim(bound);
                    let ok = self.b.binop(BinOp::Ule, idx, hi);
                    self.emit_guard(ok, 0, "open array index out of bounds");
                }
                let mut stride = self.b.imm(*elem_stride as i64);
                for dim in inner_dims {
                    let h = self.emit_open_dim(dim);
                    let cnt = self.b.binop_imm(BinOp::Add, h, 1);
                    stride = self.b.binop(BinOp::Mul, stride, cnt);
                }
                let off = self.b.binop(BinOp::Mul, idx, stride);
                self.b.binop(BinOp::Add, base_addr, off)
            }
            TypedLValueKind::Deref(ptr_expr) => {
                let ptr = self.emit_expr(ptr_expr);
                if self.module.runtime_checks {
                    let ok = self.b.binop_imm(BinOp::Ne, ptr, 0);
                    self.emit_guard(ok, 3, "NIL pointer dereference");
                }
                ptr
            }
        }
    }

    pub(super) fn load_packed(&mut self, addr: ValueId, field: PackedField) -> ValueId {
        let mut value = self.b.imm(0);
        for (byte, shift, to, mask) in field.chunks() {
            let at = self.b.binop_imm(BinOp::Add, addr, byte.into());
            let part = self.b.load(at, LoadKind::U8);
            let part = self.b.binop_imm(BinOp::Shru, part, shift.into());
            let part = self.b.binop_imm(BinOp::And, part, mask.into());
            let part = self.b.binop_imm(BinOp::Shl, part, to.into());
            value = self.b.binop(BinOp::Or, value, part);
        }
        if field.signed && field.width < 64 {
            let extend = 64 - i64::from(field.width);
            value = self.b.binop_imm(BinOp::Shl, value, extend);
            value = self.b.binop_imm(BinOp::Shr, value, extend);
        }
        value
    }

    pub(super) fn store_packed(&mut self, addr: ValueId, field: PackedField, value: ValueId) {
        for (byte, shift, from, mask) in field.chunks() {
            let at = self.b.binop_imm(BinOp::Add, addr, byte.into());
            let part = self.b.binop_imm(BinOp::Shru, value, from.into());
            let part = self.b.binop_imm(BinOp::And, part, mask.into());
            let mut part = self.b.binop_imm(BinOp::Shl, part, shift.into());
            if mask != u8::MAX {
                let old = self.b.load(at, LoadKind::U8);
                let kept = self
                    .b
                    .binop_imm(BinOp::And, old, i64::from(!(mask << shift)));
                part = self.b.binop(BinOp::Or, kept, part);
            }
            self.b.store(at, part, StoreKind::I8);
        }
    }

    pub(super) fn load_lvalue_scalar(&mut self, lv: &TypedLValue) -> ValueId {
        if let Some(field) = lv.packed() {
            let addr = self.emit_lvalue_addr(lv);
            return self.load_packed(addr, field);
        }
        let lk = load_kind_for(self.types(), lv.ty);
        match &lv.kind {
            TypedLValueKind::Local(lid) => {
                if let LocalStorage::Scalar(slot) = self.local_slots[lid.index()] {
                    return self.b.load_local(slot, lk);
                }
            }
            TypedLValueKind::Param { id, is_var: false } => {
                if let ParamStorage::Scalar(slot) = self.param_slots[id.index()] {
                    return self.b.load_local(slot, lk);
                }
            }
            _ => {}
        }
        let addr = self.emit_lvalue_addr(lv);
        self.b.load(addr, lk)
    }

    pub(super) fn store_lvalue_scalar(&mut self, lv: &TypedLValue, mut val: ValueId) {
        if let Some(field) = lv.packed() {
            let addr = self.emit_lvalue_addr(lv);
            return self.store_packed(addr, field, val);
        }
        let sk = store_kind_for(self.types(), lv.ty);
        if matches!(sk, StoreKind::F32) && !self.b.is_f32(val) {
            val = self.b.fp_narrow_to_f32(val);
        }
        match &lv.kind {
            TypedLValueKind::Local(lid) => {
                if let LocalStorage::Scalar(slot) = self.local_slots[lid.index()] {
                    self.b.store_local(slot, val, sk);
                    return;
                }
            }
            TypedLValueKind::Param { id, is_var: false } => {
                if let ParamStorage::Scalar(slot) = self.param_slots[id.index()] {
                    self.b.store_local(slot, val, sk);
                    return;
                }
            }
            _ => {}
        }
        let addr = self.emit_lvalue_addr(lv);
        self.b.store(addr, val, sk);
    }

    pub(super) fn walk_static_link(&mut self, hops: u32) -> ValueId {
        let mut fp = self.b.load_local(
            self.static_link_slot.expect("static link slot"),
            LoadKind::I64,
        );
        for _ in 1..hops {
            fp = self.b.load(fp, LoadKind::I64);
        }
        fp
    }

    pub(super) fn emit_open_dim(&mut self, dim: &OpenDimLen) -> ValueId {
        match dim {
            OpenDimLen::Const(n) => self.b.imm(*n as i64),
            OpenDimLen::ParamHigh { param, dim } => match &self.param_slots[param.index()] {
                ParamStorage::OpenArray { high_slots, .. } => {
                    self.b.load_local(high_slots[*dim as usize], LoadKind::I64)
                }
                ParamStorage::Captured(off) => {
                    let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                    let addr =
                        self.b
                            .binop_imm(BinOp::Add, cf, (*off + 8 * (1 + *dim as u64)) as i64);
                    self.b.load(addr, LoadKind::I64)
                }
                _ => unreachable!(),
            },
            OpenDimLen::UpvalueHigh {
                hops,
                owner,
                param,
                dim,
            } => {
                let fp = self.walk_static_link(*hops);
                let off = self.module.capture_layouts[owner.index()].param_offsets[param.index()]
                    .expect("captured open array");
                let addr = self
                    .b
                    .binop_imm(BinOp::Add, fp, (off + 8 * (1 + *dim as u64)) as i64);
                self.b.load(addr, LoadKind::I64)
            }
            OpenDimLen::ByteHigh(info) => {
                let mut total = self.b.imm(info.elem_stride as i64);
                for d in &info.dims {
                    let hi = self.emit_open_dim(d);
                    let len = self.b.binop_imm(BinOp::Add, hi, 1);
                    total = self.b.binop(BinOp::Mul, total, len);
                }
                let count = if info.unit_size > 1 {
                    // Not subject to runtime_checks: an element past the actual is memory.
                    let ok = self.b.binop_imm(BinOp::Uge, total, info.unit_size as i64);
                    self.emit_guard(ok, 1, "open array smaller than target element size");
                    let u = self.b.imm(info.unit_size as i64);
                    self.b.binop(BinOp::Divu, total, u)
                } else {
                    total
                };
                self.b.binop_imm(BinOp::Sub, count, 1)
            }
        }
    }

    pub(super) fn emit_open_source_ptr(&mut self, src: &OpenArraySource) -> ValueId {
        match src {
            OpenArraySource::LValue(lv) | OpenArraySource::OpenParam(lv) => {
                self.emit_lvalue_addr(lv)
            }
            OpenArraySource::StringLit(s) => {
                let off = self.module.intern_string(s);
                self.b.imm_data(off)
            }
            OpenArraySource::TempExpr(expr) => {
                let resolved = self.types().resolve_opaque(expr.ty);
                let t = self.types().get(resolved);
                let slot = self
                    .b
                    .alloc_synthetic_struct(t.size.max(1) as i64, t.align.max(1) as i64);
                let addr = self.b.local_addr(slot);
                if self.types().is_aggregate(resolved) {
                    self.emit_store_aggregate(addr, expr);
                } else {
                    let v = self.emit_expr(expr);
                    let sk = store_kind_for(self.types(), resolved);
                    let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                        self.b.fp_narrow_to_f32(v)
                    } else {
                        v
                    };
                    self.b.store(addr, v, sk);
                }
                addr
            }
        }
    }

    pub(super) fn emit_expr(&mut self, expr: &TypedExpr) -> ValueId {
        self.set_line(expr.line, expr.span);
        match &expr.kind {
            TypedExprKind::Int(n) => self.b.imm(*n as i64),
            TypedExprKind::Real(r) => {
                self.real_constant(self.types().real_width(expr.ty).unwrap(), *r)
            }
            TypedExprKind::Char(c) => self.b.imm(*c as i64),
            TypedExprKind::Bool(v) => self.b.imm(i64::from(*v)),
            TypedExprKind::Nil => self.b.imm(0),
            TypedExprKind::String(s) => {
                // As a value, a string constant is only the address of its data.
                if !self.types().is_pointer(expr.ty) {
                    unreachable!("a string constant in a scalar context");
                }
                let off = self.module.intern_string(s);
                self.b.imm_data(off)
            }
            TypedExprKind::ConstAggregate(bytes) => {
                let resolved = self.types().resolve_opaque(expr.ty);
                let al = (self.types().get(resolved).align as usize).max(8);
                let off = self.module.alloc_data(bytes, al, true);
                self.b.imm_data(off)
            }
            TypedExprKind::ProcAddr(pid) => self.b.imm_code(ModuleIrGen::ent_pc_of(*pid)),
            TypedExprKind::ForeignProcAddr(symbol) => {
                let pc = self.module.ensure_foreign_symbol(symbol, false);
                self.b.imm_code(pc)
            }
            TypedExprKind::Load(lv) => {
                if self.types().is_aggregate(lv.ty) {
                    self.emit_lvalue_addr(lv)
                } else {
                    self.load_lvalue_scalar(lv)
                }
            }
            TypedExprKind::Call { callee, args } => self.emit_call(callee, args, expr.ty),
            TypedExprKind::Unary { op, operand } => {
                if *op == TypedUnaryOp::ComplexNeg
                    || (*op == TypedUnaryOp::SetComplement && self.types().is_wide_set(expr.ty))
                {
                    return self.emit_temp_aggregate(expr);
                }
                let v = self.emit_expr(operand);
                match op {
                    TypedUnaryOp::IntNeg => {
                        if self.module.runtime_checks
                            && let Some((width, signed)) = self.int_kind(expr.ty)
                        {
                            if signed {
                                let (min, _, _) = Self::int_min_max(width, true);
                                let ok = self.b.binop_imm(BinOp::Ne, v, min);
                                self.emit_guard(ok, 5, "integer negation overflow");
                            } else {
                                let ok = self.b.binop_imm(BinOp::Eq, v, 0);
                                self.emit_guard(ok, 5, "unsigned negation overflow");
                            }
                        }
                        let neg = self.b.neg(v);
                        self.renormalize(neg, expr.ty)
                    }
                    TypedUnaryOp::RealNeg => {
                        self.real_sign(self.types().real_width(expr.ty).unwrap(), v, false)
                    }
                    TypedUnaryOp::SetComplement => {
                        let inv = self.b.binop_imm(BinOp::Xor, v, -1);
                        if let Some((lo, hi, 1)) = self.types().set_info(expr.ty)
                            && (hi - lo + 1) < 64
                        {
                            let mask = ((1u64 << ((hi - lo + 1) as u32)) - 1) as i64;
                            self.b.binop_imm(BinOp::And, inv, mask)
                        } else {
                            inv
                        }
                    }
                    TypedUnaryOp::BoolNot => self.b.binop_imm(BinOp::Eq, v, 0),
                    TypedUnaryOp::BitNot => {
                        let inv = self.b.binop_imm(BinOp::Xor, v, -1);
                        self.renormalize(inv, expr.ty)
                    }
                    TypedUnaryOp::ComplexNeg => unreachable!(),
                }
            }
            TypedExprKind::Binary { op, lhs, rhs } => {
                if matches!(
                    op,
                    TypedBinaryOp::ComplexAdd
                        | TypedBinaryOp::ComplexSub
                        | TypedBinaryOp::ComplexMul
                        | TypedBinaryOp::ComplexDiv
                ) || (matches!(
                    op,
                    TypedBinaryOp::SetUnion
                        | TypedBinaryOp::SetDiff
                        | TypedBinaryOp::SetInter
                        | TypedBinaryOp::SetSymDiff
                ) && self.types().is_wide_set(expr.ty))
                {
                    return self.emit_temp_aggregate(expr);
                }
                self.emit_binary(*op, lhs, rhs, expr.ty)
            }
            TypedExprKind::Convert {
                expr: inner,
                from,
                to,
            } => {
                if self.types().is_aggregate(*to) && !self.types().wide_real(*to) {
                    self.emit_temp_aggregate(expr)
                } else {
                    self.emit_convert(inner, *from, *to)
                }
            }
            TypedExprKind::BitCast {
                expr: inner,
                from,
                to,
            } => {
                if self.types().is_aggregate(*to) {
                    self.emit_temp_aggregate(expr)
                } else {
                    self.emit_bitcast(inner, *from, *to)
                }
            }
            TypedExprKind::AddrOf(lv) => self.emit_lvalue_addr(lv),
            TypedExprKind::SetCtor { low, elements } => {
                if self.types().is_wide_set(expr.ty) {
                    self.emit_temp_aggregate(expr)
                } else {
                    self.emit_set_ctor(*low, elements, expr.ty)
                }
            }
            TypedExprKind::ComplexCtor { .. }
            | TypedExprKind::RecordCtor { .. }
            | TypedExprKind::ArrayCtor { .. } => self.emit_temp_aggregate(expr),
            TypedExprKind::ComplexRe(inner) | TypedExprKind::ComplexIm(inner) => {
                let addr = self.emit_expr(inner);
                let rw = self.types().complex_width(inner.ty).unwrap();
                let (re, im) = self.complex_parts(rw, addr);
                if matches!(expr.kind, TypedExprKind::ComplexRe(_)) {
                    re
                } else {
                    im
                }
            }
            TypedExprKind::SetShift {
                set,
                shift,
                bits,
                rotate,
            } => {
                if self.types().is_wide_set(expr.ty) {
                    return self.emit_temp_aggregate(expr);
                }
                let sv = self.emit_expr(set);
                let nv = self.emit_expr(shift);
                let nbits = (*bits).clamp(1, 64) as i64;
                let mask: i64 = if nbits >= 64 {
                    -1i64
                } else {
                    ((1u64 << (nbits as u32)) - 1) as i64
                };
                let masked = self.b.binop_imm(BinOp::And, sv, mask);
                let res_slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b.store_local(res_slot, zero, StoreKind::I64);
                if *rotate {
                    // Floored modulo: r = ((nv % nbits) + nbits) % nbits in 0..nbits-1.
                    let nb_v = self.b.imm(nbits);
                    let rem = self.b.binop(BinOp::Mod, nv, nb_v);
                    let adj = self.b.binop(BinOp::Add, rem, nb_v);
                    let m = self.b.binop(BinOp::Mod, adj, nb_v);
                    let is_zero = self.b.binop_imm(BinOp::Eq, m, 0);
                    let zero_blk = self.b.new_block();
                    let rot_blk = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_zero(is_zero, rot_blk, zero_blk);
                    self.b.switch_to(zero_blk);
                    self.b.store_local(res_slot, masked, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(rot_blk);
                    let lo_part = self.b.binop(BinOp::Shl, masked, m);
                    let nbits_v = self.b.imm(nbits);
                    let inv_m = self.b.binop(BinOp::Sub, nbits_v, m);
                    let hi_part = self.b.binop(BinOp::Shru, masked, inv_m);
                    let comb = self.b.binop(BinOp::Or, lo_part, hi_part);
                    let final_v = self.b.binop_imm(BinOp::And, comb, mask);
                    self.b.store_local(res_slot, final_v, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                } else {
                    let is_neg = self.b.binop_imm(BinOp::Lt, nv, 0);
                    let pos_blk = self.b.new_block();
                    let neg_blk = self.b.new_block();
                    let pos_ok = self.b.new_block();
                    let neg_ok = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_zero(is_neg, pos_blk, neg_blk);
                    self.b.switch_to(pos_blk);
                    let in_pos = self.b.binop_imm(BinOp::Lt, nv, nbits);
                    self.b.branch_zero(in_pos, merge, pos_ok);
                    self.b.switch_to(pos_ok);
                    let shl = self.b.binop(BinOp::Shl, masked, nv);
                    let shl_m = self.b.binop_imm(BinOp::And, shl, mask);
                    self.b.store_local(res_slot, shl_m, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(neg_blk);
                    let k = self.b.neg(nv);
                    let in_neg = self.b.binop_imm(BinOp::Ult, k, nbits);
                    self.b.branch_zero(in_neg, merge, neg_ok);
                    self.b.switch_to(neg_ok);
                    let shr = self.b.binop(BinOp::Shru, masked, k);
                    self.b.store_local(res_slot, shr, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                }
                self.b.load_local(res_slot, LoadKind::I64)
            }
            TypedExprKind::Abs(inner) => {
                if let Some(rw) = self.types().complex_width(inner.ty) {
                    let addr = self.emit_expr(inner);
                    return self.complex_abs(rw, addr);
                }
                let v = self.emit_expr(inner);
                if let Some(rw) = self.types().real_width(expr.ty) {
                    self.real_sign(rw, v, true)
                } else if self.types().is_signed_int(expr.ty) {
                    if self.module.runtime_checks
                        && let Some((width, true)) = self.int_kind(expr.ty)
                    {
                        let (min, _, _) = Self::int_min_max(width, true);
                        let ok = self.b.binop_imm(BinOp::Ne, v, min);
                        self.emit_guard(ok, 5, "integer ABS overflow");
                    }
                    let mask = self.b.binop_imm(BinOp::Shr, v, 63);
                    let x = self.b.binop(BinOp::Xor, v, mask);
                    let res = self.b.binop(BinOp::Sub, x, mask);
                    self.renormalize(res, expr.ty)
                } else {
                    v
                }
            }
            TypedExprKind::Cap(inner) => {
                let ch = self.emit_expr(inner);
                let ge_a = self.b.binop_imm(BinOp::Uge, ch, b'a' as i64);
                let le_z = self.b.binop_imm(BinOp::Ule, ch, b'z' as i64);
                let is_lo = self.b.binop(BinOp::And, ge_a, le_z);
                let delta = self.b.binop_imm(BinOp::Shl, is_lo, 5);
                self.b.binop(BinOp::Sub, ch, delta)
            }
            TypedExprKind::Odd(inner) => {
                let v = self.emit_expr(inner);
                self.b.binop_imm(BinOp::And, v, 1)
            }
            TypedExprKind::OpenHigh(dim) => self.emit_open_dim(dim),
            TypedExprKind::Length { source, high } => {
                let ptr = self.emit_open_source_ptr(source);
                let hi = self.emit_open_dim(high);
                let max_len = self.b.binop_imm(BinOp::Add, hi, 1);
                let idx_slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b.store_local(idx_slot, zero, StoreKind::I64);
                let head = self.b.new_block();
                let check_ch = self.b.new_block();
                let step = self.b.new_block();
                let exit = self.b.new_block();
                self.b.jmp(head);
                self.b.switch_to(head);
                let i = self.b.load_local(idx_slot, LoadKind::I64);
                let in_bounds = self.b.binop(BinOp::Ult, i, max_len);
                self.b.branch_zero(in_bounds, exit, check_ch);
                self.b.switch_to(check_ch);
                let p = self.b.binop(BinOp::Add, ptr, i);
                let ch = self.b.load(p, LoadKind::U8);
                self.b.branch_zero(ch, exit, step);
                self.b.switch_to(step);
                let next = self.b.binop_imm(BinOp::Add, i, 1);
                self.b.store_local(idx_slot, next, StoreKind::I64);
                self.b.jmp(head);
                self.b.switch_to(exit);
                self.b.load_local(idx_slot, LoadKind::U32)
            }
        }
    }

    fn emit_binary(
        &mut self,
        op: TypedBinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        res_ty: M2TypeId,
    ) -> ValueId {
        if matches!(op, TypedBinaryOp::BoolAnd | TypedBinaryOp::BoolOr) {
            let slot = self.b.alloc_synthetic_local();
            let lv = self.emit_expr(lhs);
            let eval_rhs = self.b.new_block();
            let merge = self.b.new_block();
            if op == TypedBinaryOp::BoolAnd {
                let zero = self.b.imm(0);
                self.b.store_local(slot, zero, StoreKind::I8);
                self.b.branch_zero(lv, merge, eval_rhs);
            } else {
                let one = self.b.imm(1);
                self.b.store_local(slot, one, StoreKind::I8);
                self.b.branch_nonzero(lv, merge, eval_rhs);
            }
            self.b.switch_to(eval_rhs);
            let rv = self.emit_expr(rhs);
            let rb = self.b.binop_imm(BinOp::Ne, rv, 0);
            self.b.store_local(slot, rb, StoreKind::I8);
            self.b.jmp(merge);
            self.b.switch_to(merge);
            return self.b.load_local(slot, LoadKind::U8);
        }

        let lv = self.emit_expr(lhs);
        let rv = self.emit_expr(rhs);
        let width = self.types().real_width(lhs.ty);
        match op {
            TypedBinaryOp::IntAdd | TypedBinaryOp::IntSub | TypedBinaryOp::IntMul => {
                self.emit_checked_int_binop(op, lv, rv, res_ty)
            }
            TypedBinaryOp::BitAnd => {
                let r = self.b.binop(BinOp::And, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::BitOr => {
                let r = self.b.binop(BinOp::Or, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::BitXor => {
                let r = self.b.binop(BinOp::Xor, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::IntDivFloor => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "integer division by zero");
                    if let Some((width, true)) = self.int_kind(res_ty) {
                        let (min, _, _) = Self::int_min_max(width, true);
                        let is_min = self.b.binop_imm(BinOp::Eq, lv, min);
                        let is_neg1 = self.b.binop_imm(BinOp::Eq, rv, -1);
                        let ovf = self.b.binop(BinOp::And, is_min, is_neg1);
                        let ok = self.b.binop_imm(BinOp::Eq, ovf, 0);
                        self.emit_guard(ok, 5, "integer division overflow");
                    }
                }
                let q = self.b.binop(BinOp::Div, lv, rv);
                let r = self.b.binop(BinOp::Mod, lv, rv);
                let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                let xr = self.b.binop(BinOp::Xor, r, rv);
                let diff_sign = self.b.binop_imm(BinOp::Lt, xr, 0);
                let adj = self.b.binop(BinOp::And, r_nz, diff_sign);
                let res = self.b.binop(BinOp::Sub, q, adj);
                self.renormalize(res, res_ty)
            }
            TypedBinaryOp::IntDivTrunc => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "integer division by zero");
                    if let Some((width, true)) = self.int_kind(res_ty) {
                        let (min, _, _) = Self::int_min_max(width, true);
                        let is_min = self.b.binop_imm(BinOp::Eq, lv, min);
                        let is_neg1 = self.b.binop_imm(BinOp::Eq, rv, -1);
                        let ovf = self.b.binop(BinOp::And, is_min, is_neg1);
                        let ok = self.b.binop_imm(BinOp::Eq, ovf, 0);
                        self.emit_guard(ok, 5, "integer division overflow");
                    }
                }
                let q = self.b.binop(BinOp::Div, lv, rv);
                self.renormalize(q, res_ty)
            }
            TypedBinaryOp::IntModFloor => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "integer modulo by zero");
                }
                if self.int_kind(res_ty) == Some((IntWidth::I64, true)) {
                    let res_slot = self.b.alloc_synthetic_local();
                    let zero = self.b.imm(0);
                    self.b.store_local(res_slot, zero, StoreKind::I64);
                    let is_neg1 = self.b.binop_imm(BinOp::Eq, rv, -1);
                    let do_blk = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_nonzero(is_neg1, merge, do_blk);
                    self.b.switch_to(do_blk);
                    let r = self.b.binop(BinOp::Mod, lv, rv);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let xr = self.b.binop(BinOp::Xor, r, rv);
                    let diff_sign = self.b.binop_imm(BinOp::Lt, xr, 0);
                    let adj = self.b.binop(BinOp::And, r_nz, diff_sign);
                    let mask = self.b.neg(adj);
                    let add_b = self.b.binop(BinOp::And, rv, mask);
                    let res = self.b.binop(BinOp::Add, r, add_b);
                    self.b.store_local(res_slot, res, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                    self.b.load_local(res_slot, LoadKind::I64)
                } else {
                    let r = self.b.binop(BinOp::Mod, lv, rv);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let xr = self.b.binop(BinOp::Xor, r, rv);
                    let diff_sign = self.b.binop_imm(BinOp::Lt, xr, 0);
                    let adj = self.b.binop(BinOp::And, r_nz, diff_sign);
                    let mask = self.b.neg(adj);
                    let add_b = self.b.binop(BinOp::And, rv, mask);
                    let res = self.b.binop(BinOp::Add, r, add_b);
                    self.renormalize(res, res_ty)
                }
            }
            TypedBinaryOp::IntRem => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "integer remainder by zero");
                }
                if self.int_kind(res_ty) == Some((IntWidth::I64, true)) {
                    let res_slot = self.b.alloc_synthetic_local();
                    let zero = self.b.imm(0);
                    self.b.store_local(res_slot, zero, StoreKind::I64);
                    let is_neg1 = self.b.binop_imm(BinOp::Eq, rv, -1);
                    let do_blk = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_nonzero(is_neg1, merge, do_blk);
                    self.b.switch_to(do_blk);
                    let r = self.b.binop(BinOp::Mod, lv, rv);
                    self.b.store_local(res_slot, r, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                    self.b.load_local(res_slot, LoadKind::I64)
                } else {
                    let r = self.b.binop(BinOp::Mod, lv, rv);
                    self.renormalize(r, res_ty)
                }
            }
            TypedBinaryOp::UIntDiv => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "unsigned division by zero");
                }
                let r = self.b.binop(BinOp::Divu, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::UIntMod => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "unsigned modulo by zero");
                }
                let r = self.b.binop(BinOp::Modu, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::RealAdd
            | TypedBinaryOp::RealSub
            | TypedBinaryOp::RealMul
            | TypedBinaryOp::RealDiv => {
                let w = width.unwrap();
                let (bin, msg) = match op {
                    TypedBinaryOp::RealAdd => (BinOp::Fadd, "real addition overflow"),
                    TypedBinaryOp::RealSub => (BinOp::Fsub, "real subtraction overflow"),
                    TypedBinaryOp::RealMul => (BinOp::Fmul, "real multiplication overflow"),
                    _ => (BinOp::Fdiv, "real division overflow"),
                };
                if self.module.runtime_checks && bin == BinOp::Fdiv {
                    let zero = self.real_constant(w, F128::ZERO);
                    let nz = self.real_op(w, BinOp::Fne, rv, zero);
                    self.emit_guard(nz, 8, "real division by zero");
                }
                let r = self.real_op(w, bin, lv, rv);
                self.real_check(w, r, 7, msg);
                r
            }
            TypedBinaryOp::SetUnion => self.b.binop(BinOp::Or, lv, rv),
            TypedBinaryOp::SetDiff => {
                let inv = self.b.binop_imm(BinOp::Xor, rv, -1);
                self.b.binop(BinOp::And, lv, inv)
            }
            TypedBinaryOp::SetInter => self.b.binop(BinOp::And, lv, rv),
            TypedBinaryOp::SetSymDiff => self.b.binop(BinOp::Xor, lv, rv),
            TypedBinaryOp::SetEq => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    self.emit_wide_set_cmp(TypedBinaryOp::SetEq, lv, rv, words)
                } else {
                    self.b.binop(BinOp::Eq, lv, rv)
                }
            }
            TypedBinaryOp::SetNe => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    self.emit_wide_set_cmp(TypedBinaryOp::SetNe, lv, rv, words)
                } else {
                    self.b.binop(BinOp::Ne, lv, rv)
                }
            }
            TypedBinaryOp::SetSubset => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    self.emit_wide_set_cmp(TypedBinaryOp::SetSubset, lv, rv, words)
                } else {
                    let inv = self.b.binop_imm(BinOp::Xor, rv, -1);
                    let rem = self.b.binop(BinOp::And, lv, inv);
                    self.b.binop_imm(BinOp::Eq, rem, 0)
                }
            }
            TypedBinaryOp::SetSuperset => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    self.emit_wide_set_cmp(TypedBinaryOp::SetSuperset, lv, rv, words)
                } else {
                    let inv = self.b.binop_imm(BinOp::Xor, lv, -1);
                    let rem = self.b.binop(BinOp::And, rv, inv);
                    self.b.binop_imm(BinOp::Eq, rem, 0)
                }
            }
            TypedBinaryOp::SetStrictSubset => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    let sub = self.emit_wide_set_cmp(TypedBinaryOp::SetSubset, lv, rv, words);
                    let neq = self.emit_wide_set_cmp(TypedBinaryOp::SetNe, lv, rv, words);
                    self.b.binop(BinOp::And, sub, neq)
                } else {
                    let inv = self.b.binop_imm(BinOp::Xor, rv, -1);
                    let rem = self.b.binop(BinOp::And, lv, inv);
                    let sub = self.b.binop_imm(BinOp::Eq, rem, 0);
                    let neq = self.b.binop(BinOp::Ne, lv, rv);
                    self.b.binop(BinOp::And, sub, neq)
                }
            }
            TypedBinaryOp::SetStrictSuperset => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    let sup = self.emit_wide_set_cmp(TypedBinaryOp::SetSuperset, lv, rv, words);
                    let neq = self.emit_wide_set_cmp(TypedBinaryOp::SetNe, lv, rv, words);
                    self.b.binop(BinOp::And, sup, neq)
                } else {
                    let inv = self.b.binop_imm(BinOp::Xor, lv, -1);
                    let rem = self.b.binop(BinOp::And, rv, inv);
                    let sup = self.b.binop_imm(BinOp::Eq, rem, 0);
                    let neq = self.b.binop(BinOp::Ne, lv, rv);
                    self.b.binop(BinOp::And, sup, neq)
                }
            }
            TypedBinaryOp::SetIn { low, high } => {
                if self.types().is_wide_set(rhs.ty) {
                    self.emit_wide_set_in(lv, rv, low, high)
                } else {
                    let idx = if low == 0 {
                        lv
                    } else {
                        self.b.binop_imm(BinOp::Sub, lv, low as i64)
                    };
                    let in_range = self.b.binop_imm(BinOp::Ule, idx, (high - low) as i64);
                    let shifted = self.b.binop(BinOp::Shru, rv, idx);
                    let bit = self.b.binop_imm(BinOp::And, shifted, 1);
                    self.b.binop(BinOp::And, in_range, bit)
                }
            }
            TypedBinaryOp::ComplexEq | TypedBinaryOp::ComplexNe => {
                let rw = self.types().complex_width(lhs.ty).unwrap_or(RealWidth::F64);
                let (ar, ai) = self.complex_parts(rw, lv);
                let (br, bi) = self.complex_parts(rw, rv);
                let (cmp, combine) = if op == TypedBinaryOp::ComplexEq {
                    (BinOp::Feq, BinOp::And)
                } else {
                    (BinOp::Fne, BinOp::Or)
                };
                let real = self.real_op(rw, cmp, ar, br);
                let imag = self.real_op(rw, cmp, ai, bi);
                self.b.binop(combine, real, imag)
            }
            TypedBinaryOp::ComplexAdd
            | TypedBinaryOp::ComplexSub
            | TypedBinaryOp::ComplexMul
            | TypedBinaryOp::ComplexDiv => unreachable!(),
            TypedBinaryOp::IntEq => self.b.binop(BinOp::Eq, lv, rv),
            TypedBinaryOp::IntNe => self.b.binop(BinOp::Ne, lv, rv),
            TypedBinaryOp::IntLt => self.b.binop(BinOp::Lt, lv, rv),
            TypedBinaryOp::IntLe => self.b.binop(BinOp::Le, lv, rv),
            TypedBinaryOp::IntGt => self.b.binop(BinOp::Gt, lv, rv),
            TypedBinaryOp::IntGe => self.b.binop(BinOp::Ge, lv, rv),
            TypedBinaryOp::UIntLt => self.b.binop(BinOp::Ult, lv, rv),
            TypedBinaryOp::UIntLe => self.b.binop(BinOp::Ule, lv, rv),
            TypedBinaryOp::UIntGt => self.b.binop(BinOp::Ugt, lv, rv),
            TypedBinaryOp::UIntGe => self.b.binop(BinOp::Uge, lv, rv),
            TypedBinaryOp::RealEq => self.real_op(width.unwrap(), BinOp::Feq, lv, rv),
            TypedBinaryOp::RealNe => self.real_op(width.unwrap(), BinOp::Fne, lv, rv),
            TypedBinaryOp::RealLt => self.real_op(width.unwrap(), BinOp::Flt, lv, rv),
            TypedBinaryOp::RealLe => self.real_op(width.unwrap(), BinOp::Fle, lv, rv),
            TypedBinaryOp::RealGt => self.real_op(width.unwrap(), BinOp::Fgt, lv, rv),
            TypedBinaryOp::RealGe => self.real_op(width.unwrap(), BinOp::Fge, lv, rv),
            TypedBinaryOp::BoolAnd | TypedBinaryOp::BoolOr => unreachable!(),
        }
    }

    fn emit_set_ctor(&mut self, low: i128, elements: &[TypedSetElem], ty: M2TypeId) -> ValueId {
        let (slo, shi, _) = self.types().set_info(ty).unwrap_or((low, low + 63, 1));
        let max_idx = (shi - slo) as i64;
        let full_mask: i64 = if max_idx >= 63 {
            -1i64
        } else {
            ((1u64 << ((max_idx + 1) as u32)) - 1) as i64
        };
        let slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(slot, zero, StoreKind::I64);
        for el in elements {
            match el {
                TypedSetElem::Single(e) => {
                    let ev = self.emit_expr(e);
                    let shift = if low == 0 {
                        ev
                    } else {
                        self.b.binop_imm(BinOp::Sub, ev, low as i64)
                    };
                    let in_range = self.b.binop_imm(BinOp::Ule, shift, max_idx);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set element out of range");
                        let one = self.b.imm(1);
                        let bit = self.b.binop(BinOp::Shl, one, shift);
                        let cur = self.b.load_local(slot, LoadKind::I64);
                        let merged = self.b.binop(BinOp::Or, cur, bit);
                        self.b.store_local(slot, merged, StoreKind::I64);
                    } else {
                        let do_blk = self.b.new_block();
                        let merge = self.b.new_block();
                        self.b.branch_zero(in_range, merge, do_blk);
                        self.b.switch_to(do_blk);
                        let one = self.b.imm(1);
                        let bit = self.b.binop(BinOp::Shl, one, shift);
                        let cur = self.b.load_local(slot, LoadKind::I64);
                        let merged = self.b.binop(BinOp::Or, cur, bit);
                        self.b.store_local(slot, merged, StoreKind::I64);
                        self.b.jmp(merge);
                        self.b.switch_to(merge);
                    }
                }
                TypedSetElem::Range(lo_e, hi_e) => {
                    let lo = self.emit_expr(lo_e);
                    let hi = self.emit_expr(hi_e);
                    let valid = self.b.binop(BinOp::Le, lo, hi);
                    let do_blk = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_zero(valid, merge, do_blk);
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
                    let apply_blk = self.b.new_block();
                    self.b.branch_zero(in_range, merge, apply_blk);
                    self.b.switch_to(apply_blk);
                    let diff = self.b.binop(BinOp::Sub, hi_off, lo_off);
                    let width = self.b.binop_imm(BinOp::Add, diff, 1);
                    let sixty_four = self.b.imm(64);
                    let rsh = self.b.binop(BinOp::Sub, sixty_four, width);
                    let all_ones = self.b.imm(-1);
                    let mask = self.b.binop(BinOp::Shru, all_ones, rsh);
                    let placed = self.b.binop(BinOp::Shl, mask, lo_off);
                    let cur = self.b.load_local(slot, LoadKind::I64);
                    let merged = self.b.binop(BinOp::Or, cur, placed);
                    self.b.store_local(slot, merged, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                }
            }
        }
        let acc = self.b.load_local(slot, LoadKind::I64);
        if full_mask != -1 {
            self.b.binop_imm(BinOp::And, acc, full_mask)
        } else {
            acc
        }
    }

    pub(super) fn emit_temp_aggregate(&mut self, expr: &TypedExpr) -> ValueId {
        let resolved = self.types().resolve_opaque(expr.ty);
        let t = self.types().get(resolved);
        let slot = self.b.alloc_synthetic_struct(t.size as i64, t.align as i64);
        let addr = self.b.local_addr(slot);
        self.emit_store_aggregate(addr, expr);
        addr
    }

    pub(super) fn emit_complex_binop_into(
        &mut self,
        op: TypedBinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let rw = self.types().complex_width(ty).unwrap_or(RealWidth::F64);
        let laddr = self.emit_expr(lhs);
        let raddr = self.emit_expr(rhs);
        let (ar, ai) = self.complex_parts(rw, laddr);
        let (br, bi) = self.complex_parts(rw, raddr);
        let (rr, ri) = match op {
            TypedBinaryOp::ComplexAdd => (
                self.real_op(rw, BinOp::Fadd, ar, br),
                self.real_op(rw, BinOp::Fadd, ai, bi),
            ),
            TypedBinaryOp::ComplexSub => (
                self.real_op(rw, BinOp::Fsub, ar, br),
                self.real_op(rw, BinOp::Fsub, ai, bi),
            ),
            TypedBinaryOp::ComplexMul => {
                let p1 = self.real_op(rw, BinOp::Fmul, ar, br);
                let p2 = self.real_op(rw, BinOp::Fmul, ai, bi);
                let p3 = self.real_op(rw, BinOp::Fmul, ar, bi);
                let p4 = self.real_op(rw, BinOp::Fmul, ai, br);
                (
                    self.real_op(rw, BinOp::Fsub, p1, p2),
                    self.real_op(rw, BinOp::Fadd, p3, p4),
                )
            }
            TypedBinaryOp::ComplexDiv => {
                // Smith's scaled complex division prevents spurious overflow/underflow
                // in `br*br + bi*bi` for large/small operands.
                if self.module.runtime_checks {
                    let zero = self.real_constant(rw, F128::ZERO);
                    let nz_r = self.real_op(rw, BinOp::Fne, br, zero);
                    let nz_i = self.real_op(rw, BinOp::Fne, bi, zero);
                    let nz = self.b.binop(BinOp::Or, nz_r, nz_i);
                    self.emit_guard(nz, 10, "complex division by zero");
                }
                let abr = self.real_sign(rw, br, true);
                let abi_v = self.real_sign(rw, bi, true);
                let ge = self.real_op(rw, BinOp::Fge, abr, abi_v);
                let slot = self
                    .b
                    .alloc_synthetic_struct(2 * rw.bytes() as i64, rw.bytes() as i64);
                let result = self.b.local_addr(slot);
                let ge_blk = self.b.new_block();
                let lt_blk = self.b.new_block();
                let merge_blk = self.b.new_block();
                self.b.branch_zero(ge, lt_blk, ge_blk);
                self.b.switch_to(ge_blk);
                let r1 = self.real_op(rw, BinOp::Fdiv, bi, br);
                let bi_r1 = self.real_op(rw, BinOp::Fmul, bi, r1);
                let d1 = self.real_op(rw, BinOp::Fadd, br, bi_r1);
                let ai_r1 = self.real_op(rw, BinOp::Fmul, ai, r1);
                let nr1 = self.real_op(rw, BinOp::Fadd, ar, ai_r1);
                let ar_r1 = self.real_op(rw, BinOp::Fmul, ar, r1);
                let ni1 = self.real_op(rw, BinOp::Fsub, ai, ar_r1);
                let qr1 = self.real_op(rw, BinOp::Fdiv, nr1, d1);
                let qi1 = self.real_op(rw, BinOp::Fdiv, ni1, d1);
                self.store_complex(rw, result, qr1, qi1);
                self.b.jmp(merge_blk);
                self.b.switch_to(lt_blk);
                let r2 = self.real_op(rw, BinOp::Fdiv, br, bi);
                let br_r2 = self.real_op(rw, BinOp::Fmul, br, r2);
                let d2 = self.real_op(rw, BinOp::Fadd, bi, br_r2);
                let ar_r2 = self.real_op(rw, BinOp::Fmul, ar, r2);
                let nr2 = self.real_op(rw, BinOp::Fadd, ar_r2, ai);
                let ai_r2 = self.real_op(rw, BinOp::Fmul, ai, r2);
                let ni2 = self.real_op(rw, BinOp::Fsub, ai_r2, ar);
                let qr2 = self.real_op(rw, BinOp::Fdiv, nr2, d2);
                let qi2 = self.real_op(rw, BinOp::Fdiv, ni2, d2);
                self.store_complex(rw, result, qr2, qi2);
                self.b.jmp(merge_blk);
                self.b.switch_to(merge_blk);
                self.complex_parts(rw, result)
            }
            _ => unreachable!(),
        };
        self.real_check(rw, rr, 9, "complex arithmetic overflow");
        self.real_check(rw, ri, 9, "complex arithmetic overflow");
        self.store_complex(rw, dst_addr, rr, ri);
    }
}
