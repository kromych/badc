//! A `long double` wider than binary64. A value is the address of a 16-byte
//! object holding its image, and every operation calls the libgcc routine
//! for it, declared in a slot no source name reaches ([`LONG_DOUBLE_LIBCALLS`]).

use super::super::types::{is_bool_scalar, is_float_ty, is_floating_scalar};
use super::*;
use crate::badc_codegen::softfloat::F128;
use crate::badc_codegen::types::{LONG_DOUBLE_LIBCALLS, long_double_ty};

impl<'a> Walker<'a> {
    /// Whether a value of `ty` is a `long double` held as its image.
    pub(in super::super) fn wide_ld(&self, ty: i64) -> bool {
        is_long_double_scalar(ty) && self.target.long_double().computes_wide()
    }

    /// Whether the node `id` yields a `long double` held as its image.
    pub(in super::super) fn expr_is_wide_ld(&self, id: ExprId) -> bool {
        let e = self.ast.expr(id);
        let comparison = matches!(e, Expr::Binary { op, .. } if is_comparison_op(*op));
        !comparison && expr_ty(e).is_some_and(|t| self.wide_ld(t))
    }

    /// The address of a fresh 16-byte object.
    pub(in super::super) fn ld_temp(&self, b: &mut SsaBuilder) -> ValueId {
        let slot = b.alloc_synthetic_struct(16, 16);
        b.local_addr(slot)
    }

    /// The constant `v` in a fresh object.
    pub(in super::super) fn ld_const(&self, b: &mut SsaBuilder, v: F128) -> ValueId {
        let img = v.image(self.target.long_double().format());
        let at = self.ld_temp(b);
        for (off, half) in [(0, img as i64), (8, (img >> 64) as i64)] {
            let v = b.imm(half);
            let to = if off == 0 {
                at
            } else {
                b.binop_imm(BinOp::Add, at, off)
            };
            b.store(to, v, StoreKind::I64);
        }
        at
    }

    /// `v + by`, the step of an increment or decrement.
    pub(in super::super) fn ld_step(&mut self, b: &mut SsaBuilder, v: ValueId, by: i64) -> ValueId {
        let step = self.ld_const(
            b,
            F128::from_i128(by.into(), crate::badc_codegen::softfloat::Format::F128),
        );
        self.ld_binop(b, BinOp::Fadd, v, step)
    }

    /// The value of the floating constant `id` of type `ty`, whose
    /// binary64 bits are `bits`.
    pub(in super::super) fn ld_literal(
        &self,
        b: &mut SsaBuilder,
        id: ExprId,
        bits: u64,
    ) -> ValueId {
        let v = match self.ast.long_double_lits.get(&id) {
            Some(&c) => F128::from_bits(c),
            None => F128::from_f64(f64::from_bits(bits)),
        };
        self.ld_const(b, v)
    }

    /// The constant `id`, a `long double` or an operand converted to one,
    /// evaluated at translation time in the default rounding direction
    /// (C17 F.8.2): a literal, an integer constant expression, or a
    /// negation, conversion or arithmetic operation of such. At -O only,
    /// and not in a function translated under `FENV_ACCESS` on (F.8.4).
    pub(in super::super) fn ld_fold(&self, id: ExprId) -> Option<F128> {
        let fmt = self.target.long_double().format();
        let e = self.ast.expr(id);
        let ty = expr_ty(e)?;
        let runtime = !self.optimize || self.fun.fenv_access;
        if runtime || is_pointer_ty(ty) || self.is_int128_value_ty(ty) {
            return None;
        }
        if !is_floating_scalar(ty) {
            let v = narrow_const_to_ty(self.const_fold_int(id)?, ty, self.target);
            let wide = match is_unsigned_ty(ty) {
                true => i128::from(v as u64),
                false => i128::from(v),
            };
            return Some(F128::from_i128(wide, fmt));
        }
        Some(match e {
            Expr::FloatLit { bits, ty } => match self.ast.long_double_lits.get(&id) {
                Some(&c) => F128::from_bits(c),
                None if is_float_ty(*ty) => {
                    let single = crate::badc_codegen::softfp::f64_to_f32(*bits);
                    F128::from_image(single.into(), crate::badc_codegen::softfloat::Format::F32)
                }
                None => F128::from_f64(f64::from_bits(*bits)),
            },
            Expr::Unary {
                op: crate::c5::ast::UnOp::Neg,
                child,
                ..
            } => -self.ld_fold(*child)?,
            Expr::Cast { child, to_ty } if self.wide_ld(*to_ty) => {
                let v = self.ld_fold(*child)?;
                match self.wide_ld(expr_ty(self.ast.expr(*child))?) {
                    true => v,
                    false => v.quieted(),
                }
            }
            Expr::Binary { op, lhs, rhs, ty } if self.wide_ld(*ty) => {
                let (a, c) = (self.ld_fold(*lhs)?, self.ld_fold(*rhs)?);
                match op {
                    BinOp::Add | BinOp::Fadd => a.add(c, fmt),
                    BinOp::Sub | BinOp::Fsub => a.sub(c, fmt),
                    BinOp::Mul | BinOp::Fmul | BinOp::FmulContractible => a.mul(c, fmt),
                    BinOp::Div | BinOp::Fdiv => a.div(c, fmt),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// The `long double` constant `id` converted to the scalar type `to`
    /// at translation time; `None` where it does not fold or an integer
    /// `to` does not hold its integer part (C99 6.3.1.4p1).
    pub(in super::super) fn ld_fold_convert(
        &self,
        b: &mut SsaBuilder,
        id: ExprId,
        to: i64,
    ) -> Option<ValueId> {
        use crate::badc_codegen::softfloat::Format;
        let v = self.ld_fold(id)?.quieted();
        if is_bool_scalar(to) {
            return Some(b.imm(i64::from(!v.is_zero())));
        }
        if is_float_ty(to) {
            return Some(b.imm_f32(v.image(Format::F32) as u32));
        }
        if is_floating_scalar(to) {
            return Some(b.imm(v.image(Format::F64) as i64));
        }
        let bits = (type_size_bytes(to, self.target) * 8) as u16;
        let int = v.to_big()?;
        let fits = (1..=64).contains(&bits) && int.fits(!is_unsigned_ty(to), bits);
        fits.then(|| b.imm(int.to_i128().unwrap_or(0) as i64))
    }

    /// Copy the value at `src` into the object at `dst`.
    pub(in super::super) fn ld_copy(&self, b: &mut SsaBuilder, dst: ValueId, src: ValueId) {
        for off in [0, 8] {
            let (s, d) = match off {
                0 => (src, dst),
                _ => (
                    b.binop_imm(BinOp::Add, src, off),
                    b.binop_imm(BinOp::Add, dst, off),
                ),
            };
            let v = b.load(s, LoadKind::I64);
            b.store(d, v, StoreKind::I64);
        }
    }

    /// A copy of the value at `v` that a later store to the source leaves.
    pub(in super::super) fn ld_snapshot(&self, b: &mut SsaBuilder, v: ValueId) -> ValueId {
        let at = self.ld_temp(b);
        self.ld_copy(b, at, v);
        at
    }

    /// A copy of the value at `v`, its sign cleared (`abs`) or flipped.
    pub(in super::super) fn ld_sign(&self, b: &mut SsaBuilder, v: ValueId, abs: bool) -> ValueId {
        let at = self.ld_snapshot(b, v);
        let sign = match self.target.long_double() {
            LongDoubleKind::X87 => 0x8000,
            _ => i64::MIN,
        };
        let hi_at = b.binop_imm(BinOp::Add, at, 8);
        let hi = b.load(hi_at, LoadKind::I64);
        let hi = match abs {
            true => b.binop_imm(BinOp::And, hi, !sign),
            false => b.binop_imm(BinOp::Xor, hi, sign),
        };
        b.store(hi_at, hi, StoreKind::I64);
        at
    }

    /// A call of the routine named `name` for binary128 on `args`.
    fn ld_libcall(
        &mut self,
        b: &mut SsaBuilder,
        name: &str,
        args: &[(ValueId, i64)],
        ret: i64,
    ) -> ValueId {
        debug_assert!(LONG_DOUBLE_LIBCALLS.iter().any(|e| e.0 == name));
        let slot = alloc::format!("{name}.libcall");
        let sym = (self.symbols.iter().position(|s| s.name == slot))
            .unwrap_or_else(|| panic!("the compiler declares `{slot}`")) as u32;
        let conv = crate::badc_codegen::target::CallConv::Target;
        let (mut vals, mut aggs) = (alloc::vec::Vec::new(), alloc::vec::Vec::new());
        let mut mask = crate::badc_codegen::ir::FpMask::EMPTY;
        for (i, &(v, ty)) in args.iter().enumerate() {
            let desc =
                crate::c5::compiler::host_abi_agg_desc_conv(self.structs, self.target, conv, ty);
            if desc.is_none() && is_floating_scalar(ty) {
                mask.set(i);
            }
            aggs.push(desc.map(|d| b.intern_agg_desc(d)));
            vals.push(v);
        }
        let mut widths = crate::badc_codegen::ir::ArgWidths::default();
        if self.returns_through_out_ptr(conv, ret) {
            let (result_slot, out_arg) = self.out_ptr_arg(b, ret);
            let mut all_vals = alloc::vec::Vec::with_capacity(vals.len() + 1);
            all_vals.push(out_arg);
            all_vals.extend_from_slice(&vals);
            widths.set(0, self.target.ptr_width_bytes() as u32);
            for (i, &(_, ty)) in args.iter().enumerate() {
                widths.set(
                    i + 1,
                    super::super::types::arg_width(ty, self.target, false),
                );
            }
            let target_pc = live_fun_val(self.symbols, sym, 0);
            let n = all_vals.len();
            let call = postfix::emit_direct_call(
                b,
                target_pc,
                sym,
                all_vals,
                n,
                false,
                mask.shifted(1),
                conv,
            );
            b.set_call_arg_widths(call, widths);
            b.set_call_out_slot(call, result_slot);
            if aggs.iter().any(Option::is_some) {
                let mut shifted = alloc::vec::Vec::with_capacity(aggs.len() + 1);
                shifted.push(None);
                shifted.extend_from_slice(&aggs);
                b.set_call_arg_aggs(call, shifted);
            }
            return b.local_addr(result_slot);
        }
        for (i, &(_, ty)) in args.iter().enumerate() {
            widths.set(i, super::super::types::arg_width(ty, self.target, false));
        }
        let fp_return = self.crosses_in_fp_reg(conv, ret);
        let ret_temp = self.call_ret_temp(b, conv, ret);
        let target_pc = live_fun_val(self.symbols, sym, 0);
        let n = vals.len();
        let call = postfix::emit_direct_call(b, target_pc, sym, vals, n, fp_return, mask, conv);
        b.set_call_arg_widths(call, widths);
        if aggs.iter().any(Option::is_some) {
            b.set_call_arg_aggs(call, aggs);
        }
        self.call_result(b, call, ret_temp, ret, true)
    }

    /// `a op c`: a `long double`, or for a comparison 0 or 1 from the
    /// routine's result, whose relation to 0 an unordered pair fails.
    pub(in super::super) fn ld_binop(
        &mut self,
        b: &mut SsaBuilder,
        op: BinOp,
        a: ValueId,
        c: ValueId,
    ) -> ValueId {
        let ld = long_double_ty();
        let ordered = match op {
            BinOp::FltQuiet => Some(BinOp::Flt),
            BinOp::FleQuiet => Some(BinOp::Fle),
            BinOp::FgtQuiet => Some(BinOp::Fgt),
            BinOp::FgeQuiet => Some(BinOp::Fge),
            BinOp::Fone => Some(BinOp::Fone),
            _ => None,
        };
        if let Some(rel) = ordered {
            // A quiet relation (C99 7.12.14) signals on no NaN.
            let slot = b.alloc_synthetic_local();
            let zero = b.imm(0);
            b.store_local(slot, zero, StoreKind::I64);
            let unordered = self.ld_binop(b, BinOp::Funo, a, c);
            let (test, done) = (b.new_block(), b.new_block());
            b.branch_zero(unordered, test, done);
            b.switch_to(test);
            let r = match rel {
                BinOp::Fone => {
                    let lt = self.ld_binop(b, BinOp::Flt, a, c);
                    let gt = self.ld_binop(b, BinOp::Fgt, a, c);
                    b.binop(BinOp::Or, lt, gt)
                }
                _ => self.ld_binop(b, rel, a, c),
            };
            b.store_local(slot, r, StoreKind::I64);
            b.jmp(done);
            b.switch_to(done);
            return b.load_local(slot, LoadKind::I64);
        }
        let (name, rel) = match op {
            BinOp::Fadd | BinOp::Add => ("__addtf3", None),
            BinOp::Fsub | BinOp::Sub => ("__subtf3", None),
            // A product is not contracted: each routine rounds once.
            BinOp::Fmul | BinOp::FmulContractible | BinOp::Mul => ("__multf3", None),
            BinOp::Fdiv | BinOp::Div => ("__divtf3", None),
            BinOp::Feq | BinOp::Eq => ("__eqtf2", Some(BinOp::Eq)),
            BinOp::Fne | BinOp::Ne => ("__netf2", Some(BinOp::Ne)),
            BinOp::Flt | BinOp::Lt => ("__lttf2", Some(BinOp::Lt)),
            BinOp::Fle | BinOp::Le => ("__letf2", Some(BinOp::Le)),
            BinOp::Fgt | BinOp::Gt => ("__gttf2", Some(BinOp::Gt)),
            BinOp::Fge | BinOp::Ge => ("__getf2", Some(BinOp::Ge)),
            BinOp::Funo => ("__unordtf2", Some(BinOp::Ne)),
            _ => unreachable!("no `long double` operator {op:?}"),
        };
        match rel {
            None => self.ld_libcall(b, name, &[(a, ld), (c, ld)], ld),
            Some(rel) => {
                let r = self.ld_libcall(b, name, &[(a, ld), (c, ld)], Ty::Int as i64);
                b.binop_imm(rel, r, 0)
            }
        }
    }

    /// The value at `v` compared unequal to zero, as 0 or 1.
    pub(in super::super) fn ld_truth(&mut self, b: &mut SsaBuilder, v: ValueId) -> ValueId {
        let zero = self.ld_const(b, F128::ZERO);
        self.ld_binop(b, BinOp::Fne, v, zero)
    }

    /// The value `v` of type `from` converted to `to`, one of them a
    /// `long double` held as its image (C99 6.3.1.4, 6.3.1.5).
    pub(in super::super) fn ld_convert(
        &mut self,
        b: &mut SsaBuilder,
        v: ValueId,
        from: i64,
        to: i64,
    ) -> ValueId {
        let ld = long_double_ty();
        let ull = unsigned_ty(Ty::LongLong as i64);
        let (from_ld, to_ld) = (self.wide_ld(from), self.wide_ld(to));
        if from_ld && to_ld {
            return v;
        }
        if from_ld {
            if is_bool_scalar(to) {
                return self.ld_truth(b, v);
            }
            if is_floating_scalar(to) {
                let (name, ty) = match is_float_ty(to) {
                    true => ("__trunctfsf2", Ty::Float as i64),
                    false => ("__trunctfdf2", Ty::Double as i64),
                };
                return self.ld_libcall(b, name, &[(v, ld)], ty);
            }
            let (name, ty) = match is_unsigned_ty(to) && type_size_bytes(to, self.target) == 8 {
                true => ("__fixunstfdi", ull),
                false => ("__fixtfdi", Ty::LongLong as i64),
            };
            let r = self.ld_libcall(b, name, &[(v, ld)], ty);
            return self.convert_scalar_value(b, r, ty, to);
        }
        if is_floating_scalar(from) {
            let (name, ty) = match is_float_ty(from) {
                true => ("__extendsftf2", Ty::Float as i64),
                false => ("__extenddftf2", Ty::Double as i64),
            };
            let v = if is_float_ty(from) {
                v
            } else {
                b.fp_widen_to_f64(v)
            };
            return self.ld_libcall(b, name, &[(v, ty)], ld);
        }
        let (name, ty) = match is_unsigned_ty(from) && type_size_bytes(from, self.target) == 8 {
            true => ("__floatunditf", ull),
            false => ("__floatditf", Ty::LongLong as i64),
        };
        let v = self.convert_scalar_value(b, v, from, ty);
        self.ld_libcall(b, name, &[(v, ty)], ld)
    }

    /// The 128-bit integer at `v`, of type `from`, as a `long double`.
    pub(in super::super) fn ld_from_int128(
        &mut self,
        b: &mut SsaBuilder,
        v: ValueId,
        from: i64,
    ) -> ValueId {
        let name = if is_unsigned_ty(from) {
            "__floatuntitf"
        } else {
            "__floattitf"
        };
        self.ld_libcall(b, name, &[(v, from)], long_double_ty())
    }

    /// The `long double` at `v` converted to the 128-bit integer type `to`.
    pub(in super::super) fn ld_to_int128(
        &mut self,
        b: &mut SsaBuilder,
        v: ValueId,
        to: i64,
    ) -> ValueId {
        let name = if is_unsigned_ty(to) {
            "__fixunstfti"
        } else {
            "__fixtfti"
        };
        self.ld_libcall(b, name, &[(v, long_double_ty())], to)
    }

    /// `lhs op rhs` with an operand a `long double` held as its image,
    /// each operand converted to `long double` first (C99 6.3.1.8).
    pub(in super::super) fn walk_ld_binary(
        &mut self,
        b: &mut SsaBuilder,
        op: BinOp,
        lhs: ExprId,
        rhs: ExprId,
    ) -> Result<ValueId, WalkError> {
        let ld = long_double_ty();
        let mut vals = [lhs, rhs].map(|_| ValueId::default());
        for (i, id) in [lhs, rhs].into_iter().enumerate() {
            let v = self.walk_copy_operand(b, id)?;
            let ty = expr_ty(self.ast.expr(id)).unwrap_or(ld);
            vals[i] = match self.is_int128_value_ty(ty) {
                true => self.ld_from_int128(b, v, ty),
                false => self.convert_scalar_value(b, v, ty, ld),
            };
        }
        Ok(self.ld_binop(b, op, vals[0], vals[1]))
    }

    /// A conditional operator's arm, converted to the wide `long double`
    /// result type `to` when there is one (C99 6.5.15p5).
    pub(in super::super) fn walk_ld_arm(
        &mut self,
        b: &mut SsaBuilder,
        arm: ExprId,
        to: Option<i64>,
    ) -> Result<ValueId, WalkError> {
        let Some(to) = to else {
            return self.walk_expr_rvalue(b, arm);
        };
        let v = self.walk_copy_operand(b, arm)?;
        let ty = expr_ty(self.ast.expr(arm)).unwrap_or(to);
        Ok(match self.is_int128_value_ty(ty) {
            true => self.ld_from_int128(b, v, ty),
            false => self.convert_scalar_value(b, v, ty, to),
        })
    }
}
