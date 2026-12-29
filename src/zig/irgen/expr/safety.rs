//! Runtime safety checks, panic calls, and traps.

use super::super::panic::{PANIC_ARGS, SIGNED_OPERAND, STR_OPERAND};
use super::super::wide_int::*;
use super::{FnIrGen, IntWords, IrVal};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::ir::{ArgWidths, BinOp, FpMask, LoadKind, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::target::CallConv;
use crate::zig::ast::PtrSize;
use crate::zig::hir::*;
use crate::zig::sema::comptime_val::tag_value;
use crate::zig::types::*;
use alloc::format;
use alloc::vec::Vec;

impl<'a, 'b> FnIrGen<'a, 'b> {
    /// Panics with the `len` bytes at `ptr` as the message.
    pub(super) fn emit_panic(&mut self, ptr: ValueId, len: ValueId) {
        let zero = self.b.imm(0);
        self.call_panic_fn([ptr, len, zero, zero, zero, zero, zero]);
    }

    /// Panics with `text`, `first`, `between` and `second`, the operands
    /// in decimal as Zig's default handler formats `{d}`.
    pub(super) fn panic_fmt(
        &mut self,
        text: &str,
        first: ValueId,
        between: &str,
        second: Option<ValueId>,
    ) {
        self.panic_operands(text, first, between, second, 0);
    }

    /// `panic_fmt` with `strings`, `STR_OPERAND` shifted by the position of
    /// each operand that is the address of a NUL-terminated string.
    pub(super) fn panic_operands(
        &mut self,
        text: &str,
        first: ValueId,
        between: &str,
        second: Option<ValueId>,
        strings: i64,
    ) {
        let text_arg = |this: &mut Self, t: &str| {
            let off = this.m.intern_bytes(t.as_bytes(), false);
            (this.b.imm_data(off), this.b.imm(t.len() as i64))
        };
        let (p0, l0) = text_arg(self, text);
        let (p1, l1) = text_arg(self, between);
        let n = self.b.imm((1 + i64::from(second.is_some())) | strings);
        let second = second.unwrap_or(n);
        self.call_panic_fn([p0, l0, first, p1, l1, second, n]);
    }

    /// The tag value `tag` as an operand of the type `tag_ty`.
    pub(super) fn tag_operand(&mut self, tag: &BigInt, tag_ty: TypeId) -> IrVal {
        match self.types().wide_int_signed(tag_ty) {
            Some(_) => self.store_big_int(tag, tag_ty),
            None => IrVal::Scalar(self.b.imm(tag.low_u128() as i64)),
        }
    }

    /// Panics unless the union at `addr` of `union_ty`, tagged or with a
    /// safety tag, has the field
    /// `field_idx` active, naming the active field as Zig's default handler
    /// does.
    pub(super) fn check_union_field(&mut self, addr: ValueId, union_ty: TypeId, field_idx: usize) {
        let TypeKind::Union(u) = self.types().get(union_ty).clone() else {
            return;
        };
        let (Some(tag_ty), Some(field)) = (u.tag_type(), u.fields.get(field_idx)) else {
            return;
        };
        let tv = self.union_tag(addr, union_ty);
        let want = tag_value(self.types(), tag_ty, field.tag());
        let (words, signed) = self.int_words(tv, tag_ty);
        let same = self.words_match(&words, &want, &want, signed);
        let other = self.b.binop_imm(BinOp::Eq, same, 0);
        let text = format!("access of union field '{}' while field '", field.name);
        let accessed = self.tag_operand(&want, tag_ty);
        let args = [(tv, tag_ty), (accessed, tag_ty)];
        self.check_or_panic_with(other, |this| {
            if this.call_panic_handler(PanicFn::InactiveUnionField, &args, Some(tag_ty)) {
                return;
            }
            if let IntWords::Word(tag) = &words
                && let Some(table) = this.m.tag_name_table(union_ty)
            {
                let psz = this.m.ptr_size() as i64;
                let ptr_lk = this.m.ptr_load_kind();
                let idx = this.b.binop_imm(BinOp::Sub, *tag, table.least);
                let outside = this.b.binop_imm(BinOp::Uge, idx, table.count as i64);
                this.check_or_panic(outside, PanicFn::InvalidEnumValue);
                let slot = this.b.binop_imm(BinOp::Mul, idx, psz);
                let table = this.b.imm_data(table.offset);
                let at = this.b.binop(BinOp::Add, table, slot);
                let name = this.b.load(at, ptr_lk);
                this.panic_operands(&text, name, "' is active", None, STR_OPERAND);
                return;
            }
            // Sparse or multiword tags cannot index the name table. Only
            // the failure path needs to find which other field is active.
            for (i, active) in u.fields.iter().enumerate() {
                if i == field_idx {
                    continue;
                }
                let value = tag_value(this.types(), tag_ty, active.tag());
                let hit = this.words_match(&words, &value, &value, signed);
                this.check_or_panic_with(hit, |this| {
                    this.panic_with(&format!("{text}{}' is active", active.name));
                });
            }
            this.raise(PanicFn::InvalidEnumValue);
        });
    }

    fn call_panic_fn(&mut self, args: [ValueId; PANIC_ARGS]) {
        let pc = self.m.panic_fn_pc();
        let call = (self.b).call(
            pc,
            args.to_vec(),
            PANIC_ARGS,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        let mut w = ArgWidths::default();
        for i in 0..PANIC_ARGS {
            w.set(i, 8);
        }
        self.b.set_call_arg_widths(call, w);
        self.b
            .set_call_ret_type_tag(call, Some(crate::badc_codegen::types::void_ty()));
        self.b.unreachable();
    }

    /// Panics as the check `kind` does without operands.
    pub(super) fn raise(&mut self, kind: PanicFn) {
        if self.naked {
            return self.naked_check(Some(kind));
        }
        if !self.call_panic_handler(kind, &[], None) {
            self.panic_with(kind.message());
        }
    }

    /// Calls the function `kind` of the program's panic namespace with
    /// `args`, the instance for operands of `ty` of a generic one; false
    /// when the program has none.
    pub(super) fn call_panic_handler(
        &mut self,
        kind: PanicFn,
        args: &[(IrVal, TypeId)],
        ty: Option<TypeId>,
    ) -> bool {
        let handlers = &self.m.hir.panic_handlers;
        let fid = match ty {
            Some(ty) => handlers.generic.get(&(kind, ty)),
            None => handlers.fns.get(&kind),
        };
        let Some(&fid) = fid else {
            return false;
        };
        let (pc, abi) = (self.m.fn_ent_pcs[&fid], self.m.fn_abis[&fid].clone());
        let (mut call_args, mut aggs) = (Vec::new(), Vec::new());
        for (aidx, &(v, t)) in args.iter().enumerate() {
            self.push_call_arg(&abi, aidx, v, t, &mut call_args, &mut aggs);
        }
        let (fp, n) = (abi.fp_mask.clone(), call_args.len());
        let call = (self.b).call(pc, call_args, n, false, fp, CallConv::Target);
        self.b.set_call_arg_widths(call, abi.widths);
        if !abi.extra_widths.is_empty() {
            self.b.set_call_extra_arg_widths(call, abi.extra_widths);
        }
        self.b
            .set_call_ret_type_tag(call, Some(crate::badc_codegen::types::void_ty()));
        if aggs.iter().any(Option::is_some) {
            self.b.set_call_arg_aggs(call, aggs);
        }
        self.b.unreachable();
        true
    }

    /// Panics as `sentinelMismatch(expected, found)` with `operands`, or
    /// with a message that prints both integers in decimal.
    pub(super) fn sentinel_mismatch(&mut self, operands: &[HirExpr]) {
        let ty = operands[0].ty;
        let handlers = &self.m.hir.panic_handlers.generic;
        if let Some(&fid) = handlers.get(&(PanicFn::SentinelMismatch, ty)) {
            self.lower_direct_call(
                fid,
                operands,
                TypeId::NORETURN,
                operands[1].span.start,
                false,
            );
            self.b.unreachable();
            return;
        }
        let Some((signed, bits)) = self.types().int_info(ty) else {
            return self.panic_with("sentinel mismatch");
        };
        let text = "sentinel mismatch: expected ";
        if bits > 64 {
            // The sentinel is a constant. Only the element read at the end
            // of the slice needs conversion on the failing path.
            let text = match &operands[0].kind {
                HirExprKind::Int(x) if !signed => format!("{text}{}, found ", *x as u128),
                HirExprKind::Int(x) => format!("{text}{x}, found "),
                HirExprKind::WideInt(x) => format!("{text}{x}, found "),
                _ => return self.panic_with("sentinel mismatch"),
            };
            let v = self.lower_expr(&operands[1]);
            let addr = self.as_addr(v, ty);
            let limbs = self.load_int_limbs(addr, ty);
            let found = decimal_string(&mut self.b, &limbs, signed);
            return self.panic_operands(&text, found, "", None, STR_OPERAND);
        }
        let v = self.lower_expr(&operands[0]);
        let expected = self.as_scalar(v, ty);
        let v = self.lower_expr(&operands[1]);
        let found = self.as_scalar(v, ty);
        let flags = i64::from(signed) * (SIGNED_OPERAND | SIGNED_OPERAND << 1);
        self.panic_operands(text, expected, ", found ", Some(found), flags);
    }

    /// Panics with `msg`, a safety check's message.
    fn panic_with(&mut self, msg: &str) {
        let off = self.m.intern_bytes(msg.as_bytes(), false);
        let ptr = self.b.imm_data(off);
        let len = self.b.imm(msg.len() as i64);
        self.emit_panic(ptr, len);
    }

    /// Whether the floored remainder adds the divisor to the truncated one:
    /// when that is nonzero and its sign, the sign bit of `r_top`, differs
    /// from the divisor's, the sign bit of `b_top`.
    pub(super) fn mod_needs_divisor(
        &mut self,
        r_nz: ValueId,
        r_top: ValueId,
        b_top: ValueId,
    ) -> ValueId {
        let x = self.b.binop(BinOp::Xor, r_top, b_top);
        let differs = self.b.binop_imm(BinOp::Lt, x, 0);
        self.b.binop(BinOp::And, r_nz, differs)
    }

    /// The divisor of an integer quotient or remainder of `a` by `b` of up
    /// to 64 bits. The safe modes panic on a zero divisor and on a quotient
    /// of the minimum by -1. A remainder by -1 is 0 and divides by 1, as
    /// x86-64 faults on the minimum of 64 bits by -1.
    pub(super) fn int_divisor(
        &mut self,
        a: ValueId,
        b: ValueId,
        (signed, bits): (bool, u16),
        quotient: bool,
    ) -> ValueId {
        if self.safety && bits > 0 {
            if signed && quotient {
                let min = i64::MIN >> (64 - bits.min(64));
                let is_min = self.b.binop_imm(BinOp::Eq, a, min);
                let by_minus_one = self.b.binop_imm(BinOp::Eq, b, -1);
                let ov = self.b.binop(BinOp::And, is_min, by_minus_one);
                self.check_or_panic(ov, PanicFn::IntegerOverflow);
            }
            let zero = self.b.binop_imm(BinOp::Eq, b, 0);
            self.check_or_panic(zero, PanicFn::DivideByZero);
        }
        if signed && !quotient && bits >= 64 {
            let by_minus_one = self.b.binop_imm(BinOp::Eq, b, -1);
            let one = self.b.imm(1);
            return self.select_i64(by_minus_one, one, b);
        }
        b
    }

    /// The safe-mode checks of an integer quotient or remainder of `a` by
    /// `c` of the type `ty`, wider than 64 bits.
    pub(super) fn check_wide_division(
        &mut self,
        a: &[ValueId],
        c: &[ValueId],
        ty: TypeId,
        quotient: bool,
    ) {
        if !self.safety {
            return;
        }
        let (signed, bits) = self.int_bits(ty).unwrap_or((false, 128));
        let ones = const_limbs(&mut self.b, -1, a.len());
        if signed && quotient {
            let min = self.signed_min_limbs(bits, a.len());
            let is_min = cmp_limbs(&mut self.b, BinOp::Eq, a, &min, false);
            let by_minus_one = cmp_limbs(&mut self.b, BinOp::Eq, c, &ones, false);
            let ov = self.b.binop(BinOp::And, is_min, by_minus_one);
            self.check_or_panic(ov, PanicFn::IntegerOverflow);
        }
        let zeros = const_limbs(&mut self.b, 0, c.len());
        let zero = cmp_limbs(&mut self.b, BinOp::Eq, c, &zeros, false);
        self.check_or_panic(zero, PanicFn::DivideByZero);
    }

    /// Whether the optional `ov` of the type `opt_ty` holds a value.
    pub(super) fn optional_is_some(&mut self, ov: IrVal, opt_ty: TypeId) -> ValueId {
        let TypeKind::Optional(child) = *self.types().get(opt_ty) else {
            return self.b.imm(1);
        };
        if self.types().optional_null_is_zero(child) {
            let p = if self.types().is_slice(child) {
                let addr = self.as_addr(ov, opt_ty);
                self.b.load(addr, self.m.ptr_load_kind())
            } else {
                self.as_scalar(ov, opt_ty)
            };
            return self.b.binop_imm(BinOp::Ne, p, 0);
        }
        let addr = self.as_addr(ov, opt_ty);
        let foff = self.types().optional_flag_offset(child) as i64;
        let faddr = self.b.binop_imm(BinOp::Add, addr, foff);
        let flag = self.b.load(faddr, LoadKind::U8);
        self.b.binop_imm(BinOp::Ne, flag, 0)
    }

    /// Panics when the optional `ov` of the type `opt_ty` is null.
    pub(super) fn check_non_null(&mut self, ov: IrVal, opt_ty: TypeId) {
        let some = self.optional_is_some(ov, opt_ty);
        let null = self.b.binop_imm(BinOp::Eq, some, 0);
        self.check_or_panic(null, PanicFn::UnwrapNull);
    }

    /// Panics with `msg` unless the integer `ov` of `src_ty` has a value
    /// `dst_ty` holds.
    pub(super) fn check_int_fits(
        &mut self,
        ov: IrVal,
        src_ty: TypeId,
        dst_ty: TypeId,
        msg: PanicFn,
    ) {
        let (Some((ss, sb)), Some((ds, db))) =
            (self.types().int_info(src_ty), self.types().int_info(dst_ty))
        else {
            return;
        };
        if db >= sb + u16::from(ds && !ss) && (ss == ds || ds) {
            return;
        }
        let src_wide = sb > 64;
        let fits = if src_wide {
            let addr = self.as_addr(ov, src_ty);
            let a = self.load_int_limbs(addr, src_ty);
            let n = a.len();
            let width = db.min(64 * n as u16);
            let norm = normalize_limbs(&mut self.b, &a, ds, width);
            let same = cmp_limbs(&mut self.b, BinOp::Eq, &a, &norm, false);
            match (ss, ds) {
                (true, false) => {
                    let nonneg = self.b.binop_imm(BinOp::Ge, a[n - 1], 0);
                    self.b.binop(BinOp::And, same, nonneg)
                }
                (false, true) => {
                    let nonneg = self.b.binop_imm(BinOp::Ge, norm[n - 1], 0);
                    self.b.binop(BinOp::And, same, nonneg)
                }
                _ => same,
            }
        } else {
            let v = self.as_scalar(ov, src_ty);
            let norm = if db > 64 {
                v
            } else {
                normalize_int(&mut self.b, v, ds, db)
            };
            let same = self.b.binop(BinOp::Eq, v, norm);
            let sign = match (ss, ds) {
                (true, false) => Some(v),
                (false, true) => Some(norm),
                _ => None,
            };
            match sign {
                Some(s) => {
                    let nonneg = self.b.binop_imm(BinOp::Ge, s, 0);
                    self.b.binop(BinOp::And, same, nonneg)
                }
                None => same,
            }
        };
        let out = self.b.binop_imm(BinOp::Eq, fits, 0);
        self.check_or_panic(out, msg);
    }

    /// Panics unless the integer `ov` of `src_ty` is a value of the enum
    /// `enum_ty`: one its tag type holds and, unless the enum is
    /// non-exhaustive, the value of one of its fields.
    pub(super) fn check_enum_value(&mut self, ov: IrVal, src_ty: TypeId, enum_ty: TypeId) {
        self.types().assert_resolved(enum_ty);
        let TypeKind::Enum(e) = self.types().get(enum_ty).clone() else {
            return;
        };
        let msg = PanicFn::InvalidEnumValue;
        self.check_int_fits(ov, src_ty, e.backing_ty, msg);
        if e.non_exhaustive {
            return;
        }
        let narrow = |t: TypeId| self.types().int_info(t).is_some_and(|(_, b)| b <= 64);
        let named = if narrow(src_ty) && narrow(e.backing_ty) {
            let v = self.as_scalar(ov, src_ty);
            self.is_named_enum_value(v, &e)
        } else {
            // A value that fits the tag type converts to it unchanged.
            let tag = self.cast_val(HirCastKind::IntToInt, ov, None, src_ty, e.backing_ty);
            let (words, signed) = self.int_words(tag, e.backing_ty);
            self.names_enum_value(&words, signed, enum_ty, &e)
        };
        let out = self.b.binop_imm(BinOp::Eq, named, 0);
        self.check_or_panic(out, msg);
    }

    /// Whether `words`, a value of the tag type of the enum `enum_ty`, is the
    /// value of one of its fields.
    pub(super) fn names_enum_value(
        &mut self,
        words: &IntWords,
        signed: bool,
        enum_ty: TypeId,
        e: &EnumInfo,
    ) -> ValueId {
        if let &IntWords::Word(v) = words {
            return self.is_named_enum_value(v, e);
        }
        let mut any = self.b.imm(0);
        for f in &e.fields {
            let v = tag_value(self.types(), enum_ty, f.value());
            let eq = self.words_match(words, &v, &v, signed);
            any = self.b.binop(BinOp::Or, any, eq);
        }
        any
    }

    /// Whether `v` is the value of one of the fields of the enum `e`, whose
    /// tag type has at most 64 bits.
    fn is_named_enum_value(&mut self, v: ValueId, e: &EnumInfo) -> ValueId {
        let mut values: Vec<i128> = (e.fields.iter())
            .filter_map(|f| f.value().as_int())
            .collect();
        values.sort_unstable();
        values.dedup();
        match (values.first(), values.last()) {
            (Some(&lo), Some(&hi)) if hi - lo + 1 == values.len() as i128 => {
                let off = self.b.binop_imm(BinOp::Sub, v, lo as i64);
                self.b.binop_imm(BinOp::Ule, off, (hi - lo) as i64)
            }
            _ => {
                let mut any = self.b.imm(0);
                for value in values {
                    let eq = self.b.binop_imm(BinOp::Eq, v, value as i64);
                    any = self.b.binop(BinOp::Or, any, eq);
                }
                any
            }
        }
    }

    /// Panics unless the binary64 `fv` truncates to an integer of `bits`
    /// bits: Zig's bounds are the minimum less one, rounded down, and the
    /// maximum plus one, rounded up, which a NaN passes.
    pub(super) fn check_int_part(&mut self, fv: ValueId, signed: bool, bits: u16) {
        let (below, above) = match signed {
            false => (-1.0, crate::math::scalbn(1.0, i32::from(bits))),
            true => {
                let m = crate::math::scalbn(1.0, i32::from(bits.max(1)) - 1);
                match bits <= 53 {
                    true => (-m - 1.0, m),
                    false => (f64::from_bits((-m).to_bits() + 1), m),
                }
            }
        };
        let (lo, hi) = (self.emit_f64_imm(below), self.emit_f64_imm(above));
        let low = self.b.binop(BinOp::Fle, fv, lo);
        let high = self.b.binop(BinOp::Fge, fv, hi);
        let out = self.b.binop(BinOp::Or, low, high);
        self.check_or_panic(out, PanicFn::IntegerPartOutOfBounds);
    }

    /// For a zero-bit operand the only legal shift amount is zero.
    pub(super) fn check_shift_amount(&mut self, amount: ValueId, bits: u16) {
        if self.safety && bits != 0 && !bits.is_power_of_two() {
            let out = self.b.binop_imm(BinOp::Uge, amount, i64::from(bits));
            self.check_or_panic(out, PanicFn::ShiftRhsTooBig);
        }
    }

    /// The alignment of the address a pointer, optional pointer or slice of
    /// the type `ty` holds, whether it may be null, and whether it is a
    /// slice; `None` for one whose element has no run-time bits.
    fn ptr_facts(&self, ty: TypeId) -> Option<(u64, bool, bool)> {
        let t = self.types();
        let (inner, optional) = match t.get(ty) {
            TypeKind::Optional(c) => (*c, true),
            _ => (ty, false),
        };
        let TypeKind::Pointer(p) = t.get(inner) else {
            return None;
        };
        let is_fn = matches!(t.get(p.child), TypeKind::Fn(_));
        if t.is_zero_sized(p.child) && !is_fn {
            return None;
        }
        let align = p.align.map_or_else(|| t.align_of(p.child), u64::from);
        let may_be_null = optional || p.is_allowzero || p.size == PtrSize::C;
        Some((align, may_be_null, p.size == PtrSize::Slice))
    }

    /// The checks of `@ptrCast` and its kin, or with `from_int` of
    /// `@ptrFromInt`: a null address for a result that cannot be null, and
    /// an address the result's alignment does not divide; a slice of no
    /// elements passes both.
    pub(super) fn check_ptr_cast(
        &mut self,
        ov: IrVal,
        src_ty: TypeId,
        dst_ty: TypeId,
        from_int: bool,
    ) {
        let Some((dst_align, dst_null, _)) = self.ptr_facts(dst_ty) else {
            return;
        };
        let (src_align, src_null, src_slice) = match from_int {
            true => (1, true, false),
            false => match self.ptr_facts(src_ty) {
                Some(f) => f,
                None => return,
            },
        };
        let (null_check, align_check) = (src_null && !dst_null, dst_align > src_align);
        if !null_check && !align_check {
            return;
        }
        let (addr, empty) = match src_slice {
            true => {
                let ptr_lk = self.m.ptr_load_kind();
                let at = self.as_addr(ov, src_ty);
                let len_at = self.b.binop_imm(BinOp::Add, at, self.m.ptr_size() as i64);
                let len = self.b.load(len_at, ptr_lk);
                (
                    self.b.load(at, ptr_lk),
                    Some(self.b.binop_imm(BinOp::Eq, len, 0)),
                )
            }
            false => (self.as_scalar(ov, src_ty), None),
        };
        let check = |this: &mut Self, bad: ValueId, msg: PanicFn| {
            let bad = match empty {
                Some(e) => {
                    let nonempty = this.b.binop_imm(BinOp::Eq, e, 0);
                    this.b.binop(BinOp::And, bad, nonempty)
                }
                None => bad,
            };
            this.check_or_panic(bad, msg);
        };
        if null_check {
            let null = self.b.binop_imm(BinOp::Eq, addr, 0);
            check(self, null, PanicFn::CastToNull);
        }
        if align_check {
            let low = self.b.binop_imm(BinOp::And, addr, dst_align as i64 - 1);
            let misaligned = self.b.binop_imm(BinOp::Ne, low, 0);
            check(self, misaligned, PanicFn::IncorrectAlignment);
        }
    }

    /// Panics with `msg` when `fail` is nonzero.
    pub(super) fn check_or_panic(&mut self, fail: ValueId, kind: PanicFn) {
        self.check_or_panic_with(fail, |this| this.raise(kind));
    }

    /// Runs `panic`, which panics, when `fail` is nonzero; nothing when it
    /// is the constant 0, as Sema decides a comptime-known check.
    pub(super) fn check_or_panic_with(&mut self, fail: ValueId, panic: impl FnOnce(&mut Self)) {
        if self.b.peek_const(fail, 4) == Some(0) {
            return;
        }
        let (bb_fail, bb_ok) = (self.b.new_block(), self.b.new_block());
        self.b.branch_nonzero(fail, bb_fail, bb_ok);
        self.b.switch_to(bb_fail);
        match self.naked {
            true => self.naked_check(None),
            false => panic(self),
        }
        self.b.switch_to(bb_ok);
    }

    /// Runs `check`, an operation's own check: AIR's `add_safe`,
    /// `int_cast_safe` or `int_from_float_safe`.
    pub(super) fn op_check(&mut self, check: impl FnOnce(&mut Self)) {
        let outer = core::mem::replace(&mut self.in_op_check, true);
        check(self);
        self.in_op_check = outer;
    }

    /// A failed check in a naked function, which has no frame to call the
    /// panic handler from: an operation's own check traps, another is an
    /// error, as Zig's `analyzeCall` reports it.
    fn naked_check(&mut self, kind: Option<PanicFn>) {
        if !self.in_op_check {
            let unreachable = kind == Some(PanicFn::ReachedUnreachable);
            self.m
                .refuse_naked_check(self.f.id, self.file, self.at, unreachable);
        }
        self.trap();
    }

    pub(super) fn trap(&mut self) {
        let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.b.unreachable();
    }

    /// Panics unless `index` is below `len`, or at most `len` when
    /// `inclusive`, as Zig's `outOfBounds` reports it.
    pub(super) fn check_index(&mut self, index: ValueId, len: ValueId, inclusive: bool) {
        let op = if inclusive { BinOp::Ugt } else { BinOp::Uge };
        let out = self.b.binop(op, index, len);
        self.check_or_panic_with(out, |this| {
            let args = [
                (IrVal::Scalar(index), TypeId::USIZE),
                (IrVal::Scalar(len), TypeId::USIZE),
            ];
            if this.call_panic_handler(PanicFn::OutOfBounds, &args, None) {
                return;
            }
            this.panic_fmt("index out of bounds: index ", index, ", len ", Some(len));
        });
    }
}
