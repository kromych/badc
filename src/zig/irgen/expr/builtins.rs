//! Overflow arithmetic and other builtins.

use super::super::panic::STR_OPERAND;
use super::super::store_kind_for;
use super::super::wide_int::*;
use super::{FnIrGen, IrVal};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::ir::{ArgWidths, BinOp, BitCountOp, FpMask, StoreKind, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::zig::ast::PtrSize;
use crate::zig::hir::*;
use crate::zig::sema::comptime_val::tag_value;
use crate::zig::types::*;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn lower_int_overflow_scalar(
        &mut self,
        op: HirOverflowOp,
        sa: ValueId,
        sb: ValueId,
        signed: bool,
        bits: u16,
    ) -> (ValueId, ValueId) {
        match op {
            HirOverflowOp::Add => {
                let raw = self.b.binop(BinOp::Add, sa, sb);
                let sum = normalize_int(&mut self.b, raw, signed, bits);
                let ov = if bits < 64 {
                    self.b.binop(BinOp::Ne, raw, sum)
                } else if signed {
                    let xa = self.b.binop(BinOp::Xor, sa, sum);
                    let xb = self.b.binop(BinOp::Xor, sb, sum);
                    let both = self.b.binop(BinOp::And, xa, xb);
                    self.b.binop_imm(BinOp::Lt, both, 0)
                } else {
                    self.b.binop(BinOp::Ult, sum, sa)
                };
                (sum, ov)
            }
            HirOverflowOp::Sub => {
                let raw = self.b.binop(BinOp::Sub, sa, sb);
                let diff = normalize_int(&mut self.b, raw, signed, bits);
                let ov = if bits < 64 {
                    self.b.binop(BinOp::Ne, raw, diff)
                } else if signed {
                    let x1 = self.b.binop(BinOp::Xor, sa, sb);
                    let x2 = self.b.binop(BinOp::Xor, sa, diff);
                    let both = self.b.binop(BinOp::And, x1, x2);
                    self.b.binop_imm(BinOp::Lt, both, 0)
                } else {
                    self.b.binop(BinOp::Ult, sa, sb)
                };
                (diff, ov)
            }
            HirOverflowOp::Mul => {
                let raw = self.b.binop(BinOp::Mul, sa, sb);
                let prod = normalize_int(&mut self.b, raw, signed, bits);
                let ov = if bits <= 32 {
                    self.b.binop(BinOp::Ne, raw, prod)
                } else {
                    let hi = self
                        .b
                        .binop(if signed { BinOp::Mulh } else { BinOp::Mulhu }, sa, sb);
                    let exp_hi = if signed {
                        self.b.binop_imm(BinOp::Shr, prod, 63)
                    } else {
                        self.b.imm(0)
                    };
                    let hi_ov = self.b.binop(BinOp::Ne, hi, exp_hi);
                    if bits < 64 {
                        let lo_ov = self.b.binop(BinOp::Ne, raw, prod);
                        self.b.binop(BinOp::Or, lo_ov, hi_ov)
                    } else {
                        hi_ov
                    }
                };
                (prod, ov)
            }
            HirOverflowOp::Shl => {
                // An amount at or past the width shifts every bit out: the
                // result is 0, and it overflows unless the operand is 0.
                let fits = self.b.binop_imm(BinOp::Ult, sb, i64::from(bits));
                let zero = self.b.imm(0);
                let mask = self.b.binop(BinOp::Sub, zero, fits);
                let amt = self.b.binop(BinOp::And, sb, mask);
                let raw = self.b.binop(BinOp::Shl, sa, amt);
                let sh = normalize_int(&mut self.b, raw, signed, bits);
                let back = self
                    .b
                    .binop(if signed { BinOp::Shr } else { BinOp::Shru }, sh, amt);
                let lost = self.b.binop(BinOp::Ne, back, sa);
                let nonzero = self.b.binop_imm(BinOp::Ne, sa, 0);
                let ov = self.b.binop(BinOp::Xor, lost, nonzero);
                let ov = self.b.binop(BinOp::And, ov, mask);
                let ov = self.b.binop(BinOp::Xor, ov, nonzero);
                (self.b.binop(BinOp::And, sh, mask), ov)
            }
        }
    }

    pub(super) fn lower_overflow_op(
        &mut self,
        op: HirOverflowOp,
        lhs: &HirExpr,
        rhs: &HirExpr,
        tuple_ty: TypeId,
    ) -> IrVal {
        let TypeKind::Struct(s) = self.types().get(tuple_ty).clone() else {
            return IrVal::Void;
        };
        let (f0, f1) = (&s.fields[0], &s.fields[1]);
        let lv = self.lower_operand(lhs, &[rhs]);
        let rv = self.lower_expr(rhs);
        if let TypeKind::Vector(vi) = self.types().get(lhs.ty).clone() {
            let lane = |this: &Self, t: TypeId| match this.types().get(t) {
                TypeKind::Vector(v) => v.child,
                _ => t,
            };
            let b_child = lane(self, rhs.ty);
            let b_vector = b_child != rhs.ty;
            let (aa, ba) = (self.as_addr(lv, lhs.ty), self.as_addr(rv, rhs.ty));
            let dst = self.alloc_temp_addr(tuple_ty);
            let size = self.types().size_of(tuple_ty) as i64;
            self.b
                .mzero(dst, size, self.types().align_of(tuple_ty).max(1) as u32);
            let [ra, oa] = [f0.offset, f1.offset].map(|off| match off {
                0 => dst,
                off => self.b.binop_imm(BinOp::Add, dst, off as i64),
            });
            for i in 0..vi.len {
                let va = self.load_lane(aa, lhs.ty, i);
                let vb = match b_vector {
                    true => self.load_lane(ba, rhs.ty, i),
                    false => self.load_val_from_addr(ba, b_child),
                };
                let (res, ov) = self.overflow_val(op, va, vi.child, vb, b_child);
                let res = match res[..] {
                    [r] => IrVal::Scalar(r),
                    _ => self.store_int_limbs(&res, vi.child),
                };
                self.store_lane(ra, f0.ty, i, res);
                self.store_lane(oa, f1.ty, i, IrVal::Scalar(ov));
            }
            return IrVal::Addr(dst);
        }
        let (res, ov) = self.overflow_val(op, lv, lhs.ty, rv, rhs.ty);
        let dst = self.alloc_temp_addr(tuple_ty);
        let a0 = self.b.binop_imm(BinOp::Add, dst, f0.offset as i64);
        match res[..] {
            [r] => {
                self.b.store(a0, r, store_kind_for(self.types(), f0.ty));
            }
            _ => store_limbs(&mut self.b, a0, &res),
        }
        let a1 = self.b.binop_imm(BinOp::Add, dst, f1.offset as i64);
        self.b.store(a1, ov, StoreKind::I8);
        IrVal::Addr(dst)
    }

    /// `a op c` and its overflow bit, for the operands' values `a` of type
    /// `aty` and `c` of type `cty`: the result's limbs, one for a type of 64
    /// bits or fewer.
    fn overflow_val(
        &mut self,
        op: HirOverflowOp,
        a: IrVal,
        aty: TypeId,
        c: IrVal,
        cty: TypeId,
    ) -> (Limbs, ValueId) {
        if let Some(signed) = self.types().wide_int_signed(aty) {
            let bits = self.types().int_info(aty).map_or(128, |(_, b)| b);
            let n = self.limb_count(aty);
            let a = self.limbs_of(a, aty, n);
            let c = match op {
                HirOverflowOp::Shl => {
                    let amt = self.as_scalar(c, cty);
                    let mut c = const_limbs(&mut self.b, 0, n);
                    c[0] = amt;
                    c
                }
                _ => self.limbs_of(c, cty, n),
            };
            return overflow_limbs(&mut self.b, op, &a, &c, (signed, bits));
        }
        let sa = self.as_scalar(a, aty);
        let sb = self.as_scalar(c, cty);
        let (signed, bits) = self.types().int_info(aty).unwrap_or((false, 64));
        let (res, ov) = self.lower_int_overflow_scalar(op, sa, sb, signed, bits);
        (vec![res], ov)
    }

    /// `a op c` on the integer type `ty` wider than 64 bits: saturated when
    /// `sat`, else panicking on overflow.
    pub(super) fn wide_overflow_arith(
        &mut self,
        op: HirOverflowOp,
        a: &[ValueId],
        c: &[ValueId],
        ty: TypeId,
        sat: bool,
    ) -> Limbs {
        let (signed, bits) = self.int_bits(ty).unwrap_or((false, 128));
        let (res, ov) = overflow_limbs(&mut self.b, op, a, c, (signed, bits));
        if !sat {
            self.op_check(|this| this.check_or_panic(ov, PanicFn::IntegerOverflow));
            return res;
        }
        let n = a.len();
        let ones = const_limbs(&mut self.b, -1, n);
        let limit = match (signed, op) {
            (false, HirOverflowOp::Sub) => const_limbs(&mut self.b, 0, n),
            (false, _) => normalize_limbs(&mut self.b, &ones, false, bits),
            (true, _) => {
                let max = normalize_limbs(&mut self.b, &ones, false, bits - 1);
                let min = self.signed_min_limbs(bits, n);
                let sign = match op {
                    HirOverflowOp::Mul => self.b.binop(BinOp::Xor, a[n - 1], c[n - 1]),
                    _ => a[n - 1],
                };
                let neg = self.b.binop_imm(BinOp::Lt, sign, 0);
                (min.iter().zip(&max))
                    .map(|(&lo, &hi)| self.select_i64(neg, lo, hi))
                    .collect()
            }
        };
        (limit.iter().zip(&res))
            .map(|(&l, &r)| self.select_i64(ov, l, r))
            .collect()
    }

    /// The least value of a signed integer of `bits` bits, in `n` limbs.
    pub(super) fn signed_min_limbs(&mut self, bits: u16, n: usize) -> Limbs {
        let ones = const_limbs(&mut self.b, -1, n);
        let max = normalize_limbs(&mut self.b, &ones, false, bits - 1);
        let min = neg_limbs(&mut self.b, &max);
        add_limbs(&mut self.b, &min, &ones)
    }

    /// The integer value `v` of type `ty` in `n` limbs, extended from its
    /// own width.
    fn limbs_of(&mut self, v: IrVal, ty: TypeId, n: usize) -> Limbs {
        if let Some(signed) = self.types().wide_int_signed(ty) {
            let addr = self.as_addr(v, ty);
            let v = self.load_int_limbs(addr, ty);
            self.extend_limbs(&v, signed, n)
        } else {
            let sv = self.as_scalar(v, ty);
            let signed =
                ty == TypeId::COMPTIME_INT || self.types().int_info(ty).is_some_and(|(s, _)| s);
            self.extend_limbs(&[sv], signed, n)
        }
    }

    pub(super) fn lower_builtin(
        &mut self,
        op: HirBuiltinOp,
        args: &[HirExpr],
        ty: TypeId,
    ) -> IrVal {
        // Vector math/abs/min/max/mulAdd: lower lane-by-lane
        if let TypeKind::Vector(vi) = self.types().get(ty).clone() {
            // An operand's lanes need not have the result's type (`@popCount`).
            let refs: Vec<&HirExpr> = args.iter().collect();
            let vals = self.lower_operands(&refs);
            let mut arg_lanes = Vec::with_capacity(args.len());
            for (a, v) in args.iter().zip(vals) {
                arg_lanes.push((self.as_addr(v, a.ty), a.ty, self.lane_ty(a.ty)));
            }
            let dst = self.alloc_vector_temp(ty);
            for i in 0..vi.len {
                let lanes: Vec<(IrVal, TypeId)> = (arg_lanes.iter())
                    .map(|&(aa, a_ty, child)| match a_ty == child {
                        true => (self.load_val_from_addr(aa, child), child),
                        false => (self.load_lane(aa, a_ty, i), child),
                    })
                    .collect();
                let rv = self.builtin_val(op, &lanes, vi.child);
                self.store_lane(dst, ty, i, rv);
            }
            return IrVal::Addr(dst);
        }

        match op {
            HirBuiltinOp::Memcpy | HirBuiltinOp::Memmove => {
                let dst_v = self.lower_expr(&args[0]);
                let src_v = self.lower_expr(&args[1]);
                let (dst_ptr, dst_len) = self.extract_ptr_and_len(dst_v, args[0].ty);
                let (src_ptr, src_len) = self.extract_ptr_and_len(src_v, args[1].ty);
                let elem_ty = self.types().memory_elem(args[0].ty).unwrap_or(TypeId::U8);
                let esz = self.types().size_of(elem_ty) as i64;
                if let (Some(d), Some(s)) = (dst_len, src_len)
                    && self.safety
                {
                    let differs = self.b.binop(BinOp::Ne, d, s);
                    let msg = PanicFn::CopyLenMismatch;
                    self.check_or_panic(differs, msg);
                }
                let count = src_len.or(dst_len).unwrap_or_else(|| self.b.imm(0));
                let nbytes = if esz == 1 {
                    count
                } else {
                    self.b.binop_imm(BinOp::Mul, count, esz)
                };
                // Zero-bit elements occupy no memory: there is nothing to copy.
                if esz == 0 {
                    return IrVal::Void;
                }
                if op == HirBuiltinOp::Memcpy && self.safety {
                    let dst_end = self.b.binop(BinOp::Add, dst_ptr, nbytes);
                    let src_end = self.b.binop(BinOp::Add, src_ptr, nbytes);
                    let before = self.b.binop(BinOp::Ule, src_end, dst_ptr);
                    let after = self.b.binop(BinOp::Ule, dst_end, src_ptr);
                    let apart = self.b.binop(BinOp::Or, before, after);
                    let alias = self.b.binop_imm(BinOp::Eq, apart, 0);
                    self.check_or_panic(alias, PanicFn::MemcpyAlias);
                }
                let cname = if op == HirBuiltinOp::Memmove {
                    "memmove"
                } else {
                    "memcpy"
                };
                let _ = self.m.emit_c_call(
                    &mut self.b,
                    cname,
                    &[TypeId::USIZE, TypeId::USIZE, TypeId::USIZE],
                    TypeId::USIZE,
                    vec![dst_ptr, src_ptr, nbytes],
                    FpMask::EMPTY,
                    None,
                );
                IrVal::Void
            }
            HirBuiltinOp::Memset => {
                let dst_v = self.lower_expr(&args[0]);
                let val_v = self.lower_expr(&args[1]);
                let (dst_ptr, dst_len) = self.extract_ptr_and_len(dst_v, args[0].ty);
                let count = dst_len.unwrap_or_else(|| self.b.imm(0));
                self.fill_elems(dst_ptr, count, val_v, args[1].ty);
                IrVal::Void
            }
            HirBuiltinOp::Panic => {
                let ptr_lk = self.m.ptr_load_kind();
                let msg_v = self.lower_expr(&args[0]);
                let maddr = self.as_addr(msg_v, args[0].ty);
                let mptr = self.b.load(maddr, ptr_lk);
                let mlen_addr = self
                    .b
                    .binop_imm(BinOp::Add, maddr, self.m.ptr_size() as i64);
                let mlen = self.b.load(mlen_addr, ptr_lk);
                self.emit_panic(mptr, mlen);
                self.terminated = true;
                IrVal::Void
            }
            HirBuiltinOp::CheckSlice => {
                if self.safety {
                    let v: Vec<ValueId> = (args.iter())
                        .map(|a| {
                            let v = self.lower_expr(a);
                            self.as_scalar(v, a.ty)
                        })
                        .collect();
                    let late = self.b.binop(BinOp::Ugt, v[0], v[1]);
                    self.check_or_panic_with(late, |this| {
                        let kind = PanicFn::StartGreaterThanEnd;
                        let args = [
                            (IrVal::Scalar(v[0]), TypeId::USIZE),
                            (IrVal::Scalar(v[1]), TypeId::USIZE),
                        ];
                        if this.call_panic_handler(kind, &args, None) {
                            return;
                        }
                        let text = " is larger than end index ";
                        this.panic_fmt("start index ", v[0], text, Some(v[1]));
                    });
                    if let Some(&len) = v.get(3) {
                        self.check_index(v[2], len, true);
                    }
                }
                IrVal::Void
            }
            HirBuiltinOp::CheckErrorCode => {
                if self.safety {
                    let v = self.lower_expr(&args[0]);
                    let code = self.as_scalar(v, args[0].ty);
                    let flag = |a: &HirExpr| matches!(a.kind, HirExprKind::Bool(true));
                    let ok = if flag(&args[2]) {
                        let index = self.b.binop_imm(BinOp::Sub, code, 1);
                        let count = self.m.hir.errors.len() as i64;
                        self.b.binop_imm(BinOp::Ult, index, count)
                    } else {
                        let none = self.b.binop_imm(BinOp::Eq, code, 0);
                        let mut ok = match flag(&args[1]) {
                            true => none,
                            false => self.b.imm(0),
                        };
                        for a in &args[3..] {
                            if let HirExprKind::Int(c) = a.kind {
                                let eq = self.b.binop_imm(BinOp::Eq, code, c as i64);
                                ok = self.b.binop(BinOp::Or, ok, eq);
                            }
                        }
                        ok
                    };
                    let bad = self.b.binop_imm(BinOp::Eq, ok, 0);
                    self.check_or_panic(bad, PanicFn::InvalidErrorCode);
                }
                IrVal::Void
            }
            HirBuiltinOp::CheckSentinel => {
                if self.safety {
                    let v = self.lower_expr(&args[0]);
                    let differs = self.as_scalar(v, TypeId::BOOL);
                    self.check_or_panic_with(differs, |this| this.sentinel_mismatch(&args[1..]));
                }
                IrVal::Void
            }
            HirBuiltinOp::CheckForLens => {
                if self.safety {
                    let v = self.lower_expr(&args[0]);
                    let first = self.as_scalar(v, args[0].ty);
                    for a in &args[1..] {
                        let v = self.lower_expr(a);
                        let len = self.as_scalar(v, a.ty);
                        let differs = self.b.binop(BinOp::Ne, first, len);
                        let msg = PanicFn::ForLenMismatch;
                        self.check_or_panic(differs, msg);
                    }
                }
                IrVal::Void
            }
            HirBuiltinOp::SetRuntimeSafety => {
                if let HirExprKind::Bool(on) = args[0].kind {
                    self.safety = on;
                }
                IrVal::Void
            }
            HirBuiltinOp::Trap => {
                let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
                IrVal::Void
            }
            HirBuiltinOp::Fence => IrVal::Void,
            HirBuiltinOp::ReturnAddress => IrVal::Scalar(if self.m.target.is_wasm() {
                self.b.imm(0)
            } else {
                self.b
                    .intrinsic(Intrinsic::ReturnAddress as i64, Vec::new())
            }),
            HirBuiltinOp::FrameAddress => {
                IrVal::Scalar(self.b.intrinsic(Intrinsic::FrameAddress as i64, Vec::new()))
            }
            HirBuiltinOp::ErrorName => {
                let psz = self.m.ptr_size();
                let stride = (2 * psz) as i64;
                let ev = self.lower_expr(&args[0]);
                let code = self.as_scalar(ev, args[0].ty);
                let (toff, count) = self.m.ensure_error_name_table();
                let clamped_hi = self.b.binop_imm(BinOp::Ult, code, count as i64);
                let zero = self.b.imm(0);
                let idx = self.emit_select_scalar(clamped_hi, code, zero, TypeId::USIZE);
                let off = self.b.binop_imm(BinOp::Mul, idx, stride);
                let base = self.b.imm_data(toff);
                let entry = self.b.binop(BinOp::Add, base, off);
                let dst = self.alloc_temp_addr(ty);
                self.b.mcpy(dst, entry, stride, psz as u32);
                IrVal::Addr(dst)
            }
            HirBuiltinOp::UnwrapErrorPanic => {
                let ev = self.lower_expr(&args[0]);
                let code = self.as_scalar(ev, args[0].ty);
                if !self.safety {
                    self.b.unreachable();
                } else if !self.call_panic_handler(
                    PanicFn::UnwrapError,
                    &[(IrVal::Scalar(code), args[0].ty)],
                    None,
                ) {
                    let stride = (2 * self.m.ptr_size()) as i64;
                    let ptr_lk = self.m.ptr_load_kind();
                    let (toff, count) = self.m.ensure_error_name_table();
                    let known = self.b.binop_imm(BinOp::Ult, code, count as i64);
                    let zero = self.b.imm(0);
                    let idx = self.emit_select_scalar(known, code, zero, TypeId::USIZE);
                    let off = self.b.binop_imm(BinOp::Mul, idx, stride);
                    let table = self.b.imm_data(toff);
                    let entry = self.b.binop(BinOp::Add, table, off);
                    let name = self.b.load(entry, ptr_lk);
                    let text = "attempt to unwrap error: ";
                    self.panic_operands(text, name, "", None, STR_OPERAND);
                }
                self.terminated = true;
                IrVal::Void
            }
            HirBuiltinOp::TagName => {
                let ev = self.lower_expr(&args[0]);
                let (tag, signed) = match self.types().get(args[0].ty).clone() {
                    TypeKind::Union(u) => {
                        let addr = self.as_addr(ev, args[0].ty);
                        let taddr = self.b.binop_imm(BinOp::Add, addr, u.tag_offset as i64);
                        let tt = u.tag_ty.unwrap_or(TypeId::U32);
                        let tv = self.load_val_from_addr(taddr, tt);
                        self.int_words(tv, tt)
                    }
                    _ => self.int_words(ev, args[0].ty),
                };
                self.types().assert_resolved(args[0].ty);
                let ety = args[0].ty;
                let types = self.types();
                let variants: Vec<(BigInt, String)> = match types.get(ety) {
                    TypeKind::Enum(e) => (e.fields.iter())
                        .map(|f| (tag_value(types, ety, f.value()), f.name.clone()))
                        .collect(),
                    TypeKind::Union(u) => match u.tag_ty {
                        Some(t) => (u.fields.iter())
                            .map(|f| (tag_value(types, t, f.tag()), f.name.clone()))
                            .collect(),
                        None => Vec::new(),
                    },
                    _ => Vec::new(),
                };
                let dst = self.alloc_temp_addr(ty);
                let bb_done = self.b.new_block();
                let psz = self.m.ptr_size() as i64;
                let ptr_sk = self.m.ptr_store_kind();
                for (val, name) in variants {
                    let eq = self.words_match(&tag, &val, &val, signed);
                    let bb_hit = self.b.new_block();
                    let bb_next = self.b.new_block();
                    self.b.branch_nonzero(eq, bb_hit, bb_next);
                    self.b.switch_to(bb_hit);
                    let soff = self.m.intern_bytes(name.as_bytes(), true);
                    let sptr = self.b.imm_data(soff);
                    let slen = self.b.imm(name.len() as i64);
                    self.b.store(dst, sptr, ptr_sk);
                    let laddr = self.b.binop_imm(BinOp::Add, dst, psz);
                    self.b.store(laddr, slen, ptr_sk);
                    self.b.jmp(bb_done);
                    self.b.switch_to(bb_next);
                }
                // A tag obtained by reinterpreting memory can have no name
                // even when its enum is exhaustive.
                if self.safety {
                    self.raise(PanicFn::InvalidEnumValue);
                } else {
                    self.b.unreachable();
                }
                self.b.switch_to(bb_done);
                IrVal::Addr(dst)
            }
            _ => {
                let refs: Vec<&HirExpr> = args.iter().collect();
                let vals = self.lower_operands(&refs);
                let ops: Vec<(IrVal, TypeId)> =
                    vals.into_iter().zip(refs.iter().map(|a| a.ty)).collect();
                self.builtin_val(op, &ops, ty)
            }
        }
    }

    /// `op` on the operands' values `args`, each with its type, giving a
    /// value of type `ty`.
    pub(super) fn builtin_val(
        &mut self,
        op: HirBuiltinOp,
        args: &[(IrVal, TypeId)],
        ty: TypeId,
    ) -> IrVal {
        // `@shlExact` and `@shrExact` on an integer wider than 64 bits.
        if let Some(in_ty) = args.first().map(|a| a.1)
            && let Some(signed) = self.types().wide_int_signed(in_ty)
            && matches!(op, HirBuiltinOp::ShlExact | HirBuiltinOp::ShrExact)
        {
            let bits = self.types().int_info(in_ty).map_or(128, |(_, b)| b);
            let a = self.limbs_of(args[0].0, in_ty, self.limb_count(in_ty));
            let amt = self.as_scalar(args[1].0, args[1].1);
            self.check_shift_amount(amt, bits);
            let res = if op == HirBuiltinOp::ShlExact {
                let mut c = const_limbs(&mut self.b, 0, a.len());
                c[0] = amt;
                let ov_op = HirOverflowOp::Shl;
                let (res, ov) = overflow_limbs(&mut self.b, ov_op, &a, &c, (signed, bits));
                if self.safety {
                    self.check_or_panic(ov, PanicFn::ShlOverflow);
                }
                res
            } else {
                let res = shr_limbs(&mut self.b, &a, amt, signed);
                if self.safety {
                    let back = shl_limbs(&mut self.b, &res, amt);
                    let lost = cmp_limbs(&mut self.b, BinOp::Ne, &back, &a, false);
                    self.check_or_panic(lost, PanicFn::ShrOverflow);
                }
                res
            };
            return self.store_int_limbs(&res, ty);
        }

        // 128-bit integer builtins (`@divTrunc`, `@divExact`, `@divFloor`, `@rem`, `@mod`, `@abs`, `@min`, `@max`).
        if let Some(in_ty) = args.first().map(|a| a.1)
            && let Some(signed) = self.types().wide_int_signed(in_ty)
            && self.types().wide_int_signed(ty).is_some()
            && matches!(
                op,
                HirBuiltinOp::DivExact
                    | HirBuiltinOp::DivTrunc
                    | HirBuiltinOp::Rem
                    | HirBuiltinOp::DivFloor
                    | HirBuiltinOp::DivCeil
                    | HirBuiltinOp::Mod
                    | HirBuiltinOp::Abs
                    | HirBuiltinOp::Min
                    | HirBuiltinOp::Max
            )
        {
            let n = self.limb_count(in_ty);
            let a = self.limbs_of(args[0].0, in_ty, n);
            let quotient = !matches!(op, HirBuiltinOp::Rem | HirBuiltinOp::Mod);
            let divisor = match op {
                HirBuiltinOp::Abs | HirBuiltinOp::Min | HirBuiltinOp::Max => None,
                _ => Some(self.limbs_of(args[1].0, args[1].1, n)),
            };
            if let Some(c) = &divisor {
                self.check_wide_division(&a, c, in_ty, quotient);
            }
            let b = divisor.unwrap_or_else(|| a.clone());
            let top = |v: &[ValueId]| v[v.len() - 1];
            let res = match op {
                HirBuiltinOp::DivExact | HirBuiltinOp::DivTrunc => {
                    let q = self.divmod_limbs(&a, &b, signed, false);
                    if op == HirBuiltinOp::DivExact && self.safety {
                        let back = mul_limbs(&mut self.b, &q, &b);
                        let inexact = cmp_limbs(&mut self.b, BinOp::Ne, &back, &a, false);
                        self.check_or_panic(inexact, PanicFn::ExactDivisionRemainder);
                    }
                    q
                }
                HirBuiltinOp::Rem => self.divmod_limbs(&a, &b, signed, true),
                HirBuiltinOp::DivFloor if !signed => self.divmod_limbs(&a, &b, false, false),
                HirBuiltinOp::DivFloor => {
                    let q = self.divmod_limbs(&a, &b, true, false);
                    let r = self.divmod_limbs(&a, &b, true, true);
                    let r_nz = self.limbs_nonzero(&r);
                    let sx = self.b.binop(BinOp::Xor, top(&a), top(&b));
                    let diff = self.b.binop_imm(BinOp::Lt, sx, 0);
                    let adj = self.b.binop(BinOp::And, r_nz, diff);
                    let adj = self.extend_limbs(&[adj], false, n);
                    sub_limbs(&mut self.b, &q, &adj)
                }
                HirBuiltinOp::DivCeil => {
                    let q = self.divmod_limbs(&a, &b, signed, false);
                    let r = self.divmod_limbs(&a, &b, signed, true);
                    let r_nz = self.limbs_nonzero(&r);
                    let adj = if signed {
                        let sx = self.b.binop(BinOp::Xor, top(&a), top(&b));
                        let same = self.b.binop_imm(BinOp::Ge, sx, 0);
                        self.b.binop(BinOp::And, r_nz, same)
                    } else {
                        r_nz
                    };
                    let adj = self.extend_limbs(&[adj], false, n);
                    add_limbs(&mut self.b, &q, &adj)
                }
                HirBuiltinOp::Mod if !signed => self.divmod_limbs(&a, &b, false, true),
                HirBuiltinOp::Mod => {
                    let r = self.divmod_limbs(&a, &b, true, true);
                    let r_nz = self.limbs_nonzero(&r);
                    let fix = self.mod_needs_divisor(r_nz, top(&r), top(&b));
                    let r_plus = add_limbs(&mut self.b, &r, &b);
                    self.select_limbs(fix, &r_plus, &r)
                }
                HirBuiltinOp::Abs if !signed => a,
                HirBuiltinOp::Abs => {
                    let is_neg = self.b.binop_imm(BinOp::Lt, top(&a), 0);
                    let na = neg_limbs(&mut self.b, &a);
                    self.select_limbs(is_neg, &na, &a)
                }
                HirBuiltinOp::Min | HirBuiltinOp::Max => {
                    let mut cur = a;
                    let cmp_op = match (op, signed) {
                        (HirBuiltinOp::Min, true) => BinOp::Lt,
                        (HirBuiltinOp::Min, false) => BinOp::Ult,
                        (HirBuiltinOp::Max, true) => BinOp::Gt,
                        _ => BinOp::Ugt,
                    };
                    for &(v, t) in &args[1..] {
                        let b = self.limbs_of(v, t, n);
                        let take_b = cmp_limbs(&mut self.b, cmp_op, &b, &cur, signed);
                        cur = self.select_limbs(take_b, &b, &cur);
                    }
                    cur
                }
                _ => a,
            };
            return self.store_int_limbs(&res, ty);
        }
        if let Some(in_ty) = args.first().map(|a| a.1)
            && let Some(signed) = self.types().wide_int_signed(in_ty)
            && matches!(
                op,
                HirBuiltinOp::PopCount
                    | HirBuiltinOp::Clz
                    | HirBuiltinOp::Ctz
                    | HirBuiltinOp::ByteSwap
                    | HirBuiltinOp::BitReverse
            )
        {
            let bits = self.types().bit_size_of(in_ty) as u16;
            let a = self.limbs_of(args[0].0, in_ty, self.limb_count(in_ty));
            return self.emit_bits_limbs(op, &a, signed, bits, ty);
        }

        if Self::soft_builtin_covers(op) && args.first().is_some_and(|a| self.is_soft_float(a.1)) {
            let vals: Vec<IrVal> = args.iter().map(|a| a.0).collect();
            return self.soft_builtin(op, &vals, args[0].1);
        }
        let scalars: Vec<ValueId> = args.iter().map(|&(v, t)| self.as_scalar(v, t)).collect();
        let in_ty = args.first().map_or(ty, |a| a.1);
        IrVal::Scalar(self.emit_scalar_builtin(op, &scalars, in_ty, ty))
    }

    fn extract_ptr_and_len(&mut self, val: IrVal, ty: TypeId) -> (ValueId, Option<ValueId>) {
        match self.types().get(ty).clone() {
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                let ptr_lk = self.m.ptr_load_kind();
                let addr = self.as_addr(val, ty);
                let ptr = self.b.load(addr, ptr_lk);
                let laddr = self.b.binop_imm(BinOp::Add, addr, self.m.ptr_size() as i64);
                let len = self.b.load(laddr, ptr_lk);
                (ptr, Some(len))
            }
            TypeKind::Pointer(p) if p.size == PtrSize::One => {
                let ptr = self.as_scalar(val, ty);
                let len = match self.types().get(p.child) {
                    TypeKind::Array(a) => Some(self.b.imm(a.len as i64)),
                    _ => None,
                };
                (ptr, len)
            }
            TypeKind::Array(a) => {
                let ptr = self.as_addr(val, ty);
                (ptr, Some(self.b.imm(a.len as i64)))
            }
            _ => (self.as_scalar(val, ty), None),
        }
    }

    /// `@popCount`, `@clz`, `@ctz`, `@byteSwap` or `@bitReverse` of the
    /// `bits`-bit integer `(lo, hi)`, `64 < bits <= 128`.
    /// `@popCount`, `@clz`, `@ctz`, `@byteSwap` or `@bitReverse` of the
    /// integer `a` of `bits` bits, wider than 64.
    fn emit_bits_limbs(
        &mut self,
        op: HirBuiltinOp,
        a: &[ValueId],
        signed: bool,
        bits: u16,
        ty: TypeId,
    ) -> IrVal {
        let a = normalize_limbs(&mut self.b, a, false, bits);
        let n = a.len();
        let width = 64 * n as i64;
        match op {
            HirBuiltinOp::PopCount => {
                let mut sum = self.b.imm(0);
                for &l in &a {
                    let c = self.b.bit_count(BitCountOp::Popcount, l, 8);
                    sum = self.b.binop(BinOp::Add, sum, c);
                }
                return IrVal::Scalar(sum);
            }
            // The count at the highest nonzero limb, less the limbs' bits
            // above the type's; a count over a zero word is 64.
            HirBuiltinOp::Clz => {
                let res = clz_limbs(&mut self.b, &a);
                let res = self.b.binop_imm(BinOp::Sub, res, width - i64::from(bits));
                return IrVal::Scalar(res);
            }
            HirBuiltinOp::Ctz => {
                let mut res = self.b.imm(i64::from(bits));
                for (i, &l) in a.iter().enumerate().rev() {
                    let c = self.b.bit_count(BitCountOp::Ctz, l, 8);
                    let cand = self.b.binop_imm(BinOp::Add, c, 64 * i as i64);
                    let nz = self.b.binop_imm(BinOp::Ne, l, 0);
                    res = self.select_i64(nz, cand, res);
                }
                return IrVal::Scalar(res);
            }
            _ => {}
        }
        let rev: Limbs = (a.iter().rev())
            .map(|&l| match op {
                HirBuiltinOp::ByteSwap => self.b.bswap(l, 8),
                _ => bit_reverse_64(&mut self.b, l),
            })
            .collect();
        let amt = self.b.imm(width - i64::from(bits));
        let r = shr_limbs(&mut self.b, &rev, amt, false);
        let r = normalize_limbs(&mut self.b, &r, signed, bits);
        let dst = self.alloc_temp_addr(ty);
        store_limbs(&mut self.b, dst, &r);
        IrVal::Addr(dst)
    }

    /// Unsigned or signed division or remainder of `a` by `c`.
    fn divmod_limbs(&mut self, a: &[ValueId], c: &[ValueId], signed: bool, rem: bool) -> Limbs {
        match signed {
            true => sdivmod_limbs(&mut self.b, a, c, rem),
            false => udivmod_limbs(&mut self.b, a, c, rem),
        }
    }

    /// Whether any limb of `v` is nonzero.
    fn limbs_nonzero(&mut self, v: &[ValueId]) -> ValueId {
        let zero = const_limbs(&mut self.b, 0, v.len());
        cmp_limbs(&mut self.b, BinOp::Ne, v, &zero, false)
    }

    /// `t` when `cond` is nonzero, else `f`, limb by limb.
    pub(super) fn select_limbs(&mut self, cond: ValueId, t: &[ValueId], f: &[ValueId]) -> Limbs {
        (t.iter().zip(f))
            .map(|(&x, &y)| self.select_i64(cond, x, y))
            .collect()
    }

    pub(super) fn emit_scalar_builtin(
        &mut self,
        op: HirBuiltinOp,
        args: &[ValueId],
        in_ty: TypeId,
        ret_ty: TypeId,
    ) -> ValueId {
        // An `f16` is held as its bits. Widen the operands exactly and
        // round the result back to half precision.
        if self.types().float_bits(in_ty) == Some(16) {
            if op == HirBuiltinOp::MulAdd {
                // A half product is exact in f64. Adding even the smallest
                // half to a product at a half midpoint must affect which
                // way it rounds. An intermediate f32 sum can lose that bit.
                let [x, y, z] = [args[0], args[1], args[2]].map(|v| {
                    let single = self.emit_f16_to_f32(v);
                    self.b.fp_widen_to_f64(single)
                });
                let product = self.b.binop(BinOp::Fmul, x, y);
                let sum = self.b.binop(BinOp::Fadd, product, z);
                return self.emit_f64_to_f16(sum);
            }
            let wide: Vec<ValueId> = args.iter().map(|&a| self.emit_f16_to_f32(a)).collect();
            let half = self.types().float_bits(ret_ty) == Some(16);
            let ret = if half { TypeId::F32 } else { ret_ty };
            let r = self.emit_scalar_builtin(op, &wide, TypeId::F32, ret);
            return if half { self.emit_f32_to_f16(r) } else { r };
        }
        // An `f80` or `f128` scalar is held as an `f64`.
        if self.types().wide_float_bits(in_ty).is_some() {
            let ret = match self.types().wide_float_bits(ret_ty) {
                Some(_) => TypeId::F64,
                None => ret_ty,
            };
            return self.emit_scalar_builtin(op, args, TypeId::F64, ret);
        }
        let is_f32 = self.types().float_bits(in_ty) == Some(32);
        let is_float = self.types().is_float(in_ty);
        let quotient = match op {
            HirBuiltinOp::DivExact
            | HirBuiltinOp::DivTrunc
            | HirBuiltinOp::DivFloor
            | HirBuiltinOp::DivCeil => Some(true),
            HirBuiltinOp::Rem | HirBuiltinOp::Mod => Some(false),
            _ => None,
        };
        let divided;
        let args = match (quotient, self.types().int_info(in_ty)) {
            (Some(quotient), Some(int)) if !is_float => {
                divided = [args[0], self.int_divisor(args[0], args[1], int, quotient)];
                &divided[..]
            }
            _ => args,
        };
        match op {
            _ if is_float && self.builtin_routine(op, in_ty).is_some() => {
                let name = self.builtin_routine(op, in_ty).unwrap_or_default();
                let a: Vec<(IrVal, TypeId)> =
                    args.iter().map(|&v| (IrVal::Scalar(v), in_ty)).collect();
                let r = self.call_routine(&name, &a, in_ty);
                let r = self.as_scalar(r, in_ty);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            HirBuiltinOp::WasmMemorySize => self
                .b
                .intrinsic(Intrinsic::WasmMemorySize as i64, args.to_vec()),
            HirBuiltinOp::WasmMemoryGrow => {
                // memory.grow returns all ones on failure, -1 in Zig's isize.
                let pages = self
                    .b
                    .intrinsic(Intrinsic::WasmMemoryGrow as i64, args.to_vec());
                let bits = self.types().bit_size_of(ret_ty) as u16;
                normalize_int(&mut self.b, pages, true, bits)
            }
            HirBuiltinOp::Sqrt | HirBuiltinOp::Floor | HirBuiltinOp::Ceil | HirBuiltinOp::Trunc => {
                let intr = match (op, is_f32) {
                    (HirBuiltinOp::Sqrt, true) => Intrinsic::Sqrtf,
                    (HirBuiltinOp::Sqrt, false) => Intrinsic::Sqrt,
                    (HirBuiltinOp::Floor, true) => Intrinsic::Floorf,
                    (HirBuiltinOp::Floor, false) => Intrinsic::Floor,
                    (HirBuiltinOp::Ceil, true) => Intrinsic::Ceilf,
                    (HirBuiltinOp::Ceil, false) => Intrinsic::Ceil,
                    (HirBuiltinOp::Trunc, true) => Intrinsic::Truncf,
                    _ => Intrinsic::Trunc,
                };
                let r = self.b.intrinsic(intr as i64, vec![args[0]]);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            _ if op.float_routine().is_some() && is_float => {
                let family = op.float_routine().unwrap_or_default();
                let bits = self.types().float_bits(in_ty).unwrap_or(64);
                let arg = [(IrVal::Scalar(args[0]), in_ty)];
                let r = self.call_routine(&format!("{family}_f{bits}"), &arg, in_ty);
                let r = self.as_scalar(r, in_ty);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            HirBuiltinOp::Sin
            | HirBuiltinOp::Cos
            | HirBuiltinOp::Tan
            | HirBuiltinOp::Exp
            | HirBuiltinOp::Exp2
            | HirBuiltinOp::Log
            | HirBuiltinOp::Log2
            | HirBuiltinOp::Log10
            | HirBuiltinOp::Round => {
                let cname = match (op, is_f32) {
                    (HirBuiltinOp::Sin, true) => "sinf",
                    (HirBuiltinOp::Sin, false) => "sin",
                    (HirBuiltinOp::Cos, true) => "cosf",
                    (HirBuiltinOp::Cos, false) => "cos",
                    (HirBuiltinOp::Tan, true) => "tanf",
                    (HirBuiltinOp::Tan, false) => "tan",
                    (HirBuiltinOp::Exp, true) => "expf",
                    (HirBuiltinOp::Exp, false) => "exp",
                    (HirBuiltinOp::Exp2, true) => "exp2f",
                    (HirBuiltinOp::Exp2, false) => "exp2",
                    (HirBuiltinOp::Log, true) => "logf",
                    (HirBuiltinOp::Log, false) => "log",
                    (HirBuiltinOp::Log2, true) => "log2f",
                    (HirBuiltinOp::Log2, false) => "log2",
                    (HirBuiltinOp::Log10, true) => "log10f",
                    (HirBuiltinOp::Log10, false) => "log10",
                    (HirBuiltinOp::Round, true) => "roundf",
                    _ => "round",
                };
                let mut mask = FpMask::EMPTY;
                mask.set(0);
                let mut widths = ArgWidths::default();
                widths.set(0, if is_f32 { 4 } else { 8 });
                let r = self.m.emit_c_call(
                    &mut self.b,
                    cname,
                    &[in_ty],
                    ret_ty,
                    vec![args[0]],
                    mask,
                    Some(widths),
                );
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            HirBuiltinOp::MulAdd => {
                // Targets without a fused instruction use compiler-rt above.
                // Splitting the operation would round the product too early.
                let r = self.b.fma(args[0], args[1], args[2], false, false);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            HirBuiltinOp::Abs => {
                if is_float {
                    let intr = if is_f32 {
                        Intrinsic::Fabsf
                    } else {
                        Intrinsic::Fabs
                    };
                    let r = self.b.intrinsic(intr as i64, vec![args[0]]);
                    if is_f32 { self.b.mark_f32(r) } else { r }
                } else if self.types().int_info(in_ty).is_some_and(|(s, _)| !s) {
                    args[0]
                } else {
                    let neg = self.b.neg(args[0]);
                    let is_neg = self.b.binop_imm(BinOp::Lt, args[0], 0);
                    self.emit_select_scalar(is_neg, neg, args[0], ret_ty)
                }
            }
            HirBuiltinOp::Min | HirBuiltinOp::Max => {
                let want_min = op == HirBuiltinOp::Min;
                let mut acc = args[0];
                for &cur in &args[1..] {
                    let cmp = if is_float {
                        self.float_min_max_takes(want_min, cur, acc)
                    } else {
                        let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                        let bop = match (want_min, signed) {
                            (true, true) => BinOp::Lt,
                            (true, false) => BinOp::Ult,
                            (false, true) => BinOp::Gt,
                            (false, false) => BinOp::Ugt,
                        };
                        self.b.binop(bop, cur, acc)
                    };
                    acc = self.emit_select_scalar(cmp, cur, acc, ret_ty);
                }
                acc
            }
            HirBuiltinOp::Clz | HirBuiltinOp::Ctz | HirBuiltinOp::PopCount => {
                let bits = self.types().bit_size_of(in_ty).clamp(1, 64) as u8;
                let masked = if bits < 64 {
                    let mask = ((1u64 << bits) - 1) as i64;
                    self.b.binop_imm(BinOp::And, args[0], mask)
                } else {
                    args[0]
                };
                match op {
                    HirBuiltinOp::PopCount => self.b.bit_count(BitCountOp::Popcount, masked, 8),
                    HirBuiltinOp::Clz => {
                        let raw = self.b.bit_count(BitCountOp::Clz, masked, 8);
                        let extra = i64::from(64 - bits);
                        if extra > 0 {
                            self.b.binop_imm(BinOp::Sub, raw, extra)
                        } else {
                            raw
                        }
                    }
                    HirBuiltinOp::Ctz => {
                        let inp = if bits < 64 {
                            let top = (1u64 << bits) as i64;
                            self.b.binop_imm(BinOp::Or, masked, top)
                        } else {
                            masked
                        };
                        self.b.bit_count(BitCountOp::Ctz, inp, 8)
                    }
                    _ => unreachable!(),
                }
            }
            // The swapped or reversed register keeps the type's bits at its top.
            HirBuiltinOp::ByteSwap | HirBuiltinOp::BitReverse => {
                let bits = self.types().bit_size_of(in_ty).min(64) as u16;
                let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                let (r, width) = match op {
                    _ if bits <= 8 && op == HirBuiltinOp::ByteSwap => return args[0],
                    HirBuiltinOp::ByteSwap => {
                        let w = bits.div_ceil(8).next_power_of_two() as u8;
                        (self.b.bswap(args[0], w), u16::from(w) * 8)
                    }
                    _ => (bit_reverse_64(&mut self.b, args[0]), 64),
                };
                if bits == 0 {
                    return self.b.imm(0);
                }
                let r = if bits < width {
                    self.b.binop_imm(BinOp::Shru, r, i64::from(width - bits))
                } else {
                    r
                };
                normalize_int(&mut self.b, r, signed, bits)
            }
            HirBuiltinOp::DivExact | HirBuiltinOp::DivTrunc => {
                if is_float {
                    let q = self.b.binop(BinOp::Fdiv, args[0], args[1]);
                    let q = if is_f32 { self.b.mark_f32(q) } else { q };
                    self.emit_scalar_builtin(HirBuiltinOp::Trunc, &[q], in_ty, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    let q = self.b.binop(
                        if signed { BinOp::Div } else { BinOp::Divu },
                        args[0],
                        args[1],
                    );
                    if op == HirBuiltinOp::DivExact && self.safety {
                        let back = self.b.binop(BinOp::Mul, q, args[1]);
                        let inexact = self.b.binop(BinOp::Ne, back, args[0]);
                        self.check_or_panic(inexact, PanicFn::ExactDivisionRemainder);
                    }
                    q
                }
            }
            HirBuiltinOp::Rem => {
                if is_float {
                    self.emit_scalar_binary(HirBinOp::Rem, args[0], args[1], in_ty, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    self.b.binop(
                        if signed { BinOp::Mod } else { BinOp::Modu },
                        args[0],
                        args[1],
                    )
                }
            }
            HirBuiltinOp::DivFloor => {
                if is_float {
                    let q = self.b.binop(BinOp::Fdiv, args[0], args[1]);
                    let q = if is_f32 { self.b.mark_f32(q) } else { q };
                    self.emit_scalar_builtin(HirBuiltinOp::Floor, &[q], in_ty, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    if !signed {
                        return self.b.binop(BinOp::Divu, args[0], args[1]);
                    }
                    // Signed floor div: q = a / b; r = a % b; if (r != 0 && (a ^ b) < 0) q -= 1;
                    let q = self.b.binop(BinOp::Div, args[0], args[1]);
                    let r = self.b.binop(BinOp::Mod, args[0], args[1]);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let x = self.b.binop(BinOp::Xor, args[0], args[1]);
                    let diff_sign = self.b.binop_imm(BinOp::Lt, x, 0);
                    let adj = self.b.binop(BinOp::And, r_nz, diff_sign);
                    self.b.binop(BinOp::Sub, q, adj)
                }
            }
            HirBuiltinOp::DivCeil => {
                if is_float {
                    let q = self.b.binop(BinOp::Fdiv, args[0], args[1]);
                    let q = if is_f32 { self.b.mark_f32(q) } else { q };
                    self.emit_scalar_builtin(HirBuiltinOp::Ceil, &[q], in_ty, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    let (div, rem) = if signed {
                        (BinOp::Div, BinOp::Mod)
                    } else {
                        (BinOp::Divu, BinOp::Modu)
                    };
                    // q = a / b; r = a % b; q += r != 0 && (unsigned || (a ^ b) >= 0).
                    let q = self.b.binop(div, args[0], args[1]);
                    let r = self.b.binop(rem, args[0], args[1]);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let adj = if signed {
                        let x = self.b.binop(BinOp::Xor, args[0], args[1]);
                        let same_sign = self.b.binop_imm(BinOp::Ge, x, 0);
                        self.b.binop(BinOp::And, r_nz, same_sign)
                    } else {
                        r_nz
                    };
                    self.b.binop(BinOp::Add, q, adj)
                }
            }
            HirBuiltinOp::Mod => {
                if is_float {
                    let r = self.emit_scalar_binary(HirBinOp::Rem, args[0], args[1], in_ty, ret_ty);
                    let z = if is_f32 {
                        self.emit_f32_imm(0.0)
                    } else {
                        self.emit_f64_imm(0.0)
                    };
                    let r_neg = self.b.binop(BinOp::Flt, r, z);
                    let r_plus = self.b.binop(BinOp::Fadd, r, args[1]);
                    let r_plus = if is_f32 {
                        self.b.mark_f32(r_plus)
                    } else {
                        r_plus
                    };
                    let r_plus =
                        self.emit_scalar_binary(HirBinOp::Rem, r_plus, args[1], in_ty, ret_ty);
                    self.emit_select_scalar(r_neg, r_plus, r, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    if !signed {
                        return self.b.binop(BinOp::Modu, args[0], args[1]);
                    }
                    let r = self.b.binop(BinOp::Mod, args[0], args[1]);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let fix = self.mod_needs_divisor(r_nz, r, args[1]);
                    let r_plus = self.b.binop(BinOp::Add, r, args[1]);
                    self.emit_select_scalar(fix, r_plus, r, ret_ty)
                }
            }
            HirBuiltinOp::ShlExact => {
                let (signed, bits) = self.types().int_info(in_ty).unwrap_or((false, 64));
                if !self.safety {
                    return self.b.binop(BinOp::Shl, args[0], args[1]);
                }
                self.check_shift_amount(args[1], bits);
                let ov_op = HirOverflowOp::Shl;
                let (res, ov) =
                    self.lower_int_overflow_scalar(ov_op, args[0], args[1], signed, bits);
                self.check_or_panic(ov, PanicFn::ShlOverflow);
                res
            }
            HirBuiltinOp::ShrExact => {
                let (signed, bits) = self.types().int_info(in_ty).unwrap_or((false, 64));
                let shr = if signed { BinOp::Shr } else { BinOp::Shru };
                if self.safety {
                    self.check_shift_amount(args[1], bits);
                }
                let res = self.b.binop(shr, args[0], args[1]);
                if self.safety {
                    let back = self.b.binop(BinOp::Shl, res, args[1]);
                    let lost = self.b.binop(BinOp::Ne, back, args[0]);
                    self.check_or_panic(lost, PanicFn::ShrOverflow);
                }
                res
            }
            _ => self.b.imm(0),
        }
    }
}
