//! Real operations. A binary32 or binary64 is an SSA value. A wider
//! LONGREAL is the address of a 16-byte value in the target's format.
//! Libgcc's routines and libm take and return it just as a C function does.

use super::*;
use crate::badc_codegen::softfloat::F128;

impl FuncIrGen<'_, '_, '_> {
    /// A call on already evaluated scalar operands, with the same signature
    /// layout as a FOR "C" declaration.
    pub(super) fn real_call(
        &mut self,
        name: &str,
        args: &[(ValueId, M2TypeId)],
        ret: M2TypeId,
    ) -> ValueId {
        let name = if self.module.target.long_double()
            == crate::badc_codegen::target::LongDoubleKind::X87
            && name.starts_with("__")
        {
            crate::badc_codegen::types::LONG_DOUBLE_LIBCALLS
                .iter()
                .find(|a| a.0 == name)
                .expect("long double routine")
                .1
        } else {
            name
        };
        let pc = self.module.ensure_foreign_symbol(name, false);
        let sig = ProcSig {
            params: args
                .iter()
                .map(|&(_, ty)| ParamSig {
                    ty,
                    is_var: false,
                    allow_nil: false,
                })
                .collect(),
            return_type: Some(ret),
            optional_result: false,
        };
        let abi = build_sig_abi_ex(self.types(), &self.module.abi, &sig, false, true);
        let mut values = Vec::new();
        let result = self
            .types()
            .wide_real(ret)
            .then(|| self.b.alloc_synthetic_struct(16, 16));
        if abi.ret_out_ptr() {
            values.push(self.b.local_addr(result.unwrap()));
        }
        values.extend(args.iter().map(|a| a.0));
        let n = values.len();
        let desc = abi.ret_agg().map(|d| self.b.intern_agg_desc(d.clone()));
        let call = self
            .b
            .call(pc, values, n, abi.ret_is_fp, abi.fp_mask, CallConv::Target);
        self.b.set_call_arg_widths(call, abi.widths);
        self.b.set_call_ret_type_tag(call, abi.ret_c5_tag);
        self.b.set_call_low_word_args(call, abi.low_word_mask);
        let aggs: Vec<_> = abi
            .params
            .iter()
            .map(|p| match &p.agg {
                Some(AggArg::Bytes(desc)) => Some(self.b.intern_agg_desc(desc.clone())),
                _ => None,
            })
            .collect();
        if aggs.iter().any(Option::is_some) {
            self.b.set_call_arg_aggs(call, aggs);
        }
        if let Some(slot) = result {
            if let Some(id) = desc {
                self.b.set_call_ret_agg(call, id, slot);
            } else {
                self.b.set_call_out_slot(call, slot);
            }
            self.b.local_addr(slot)
        } else if abi.ret_is_f32 {
            self.b.mark_f32(call)
        } else if abi.ret_is_fp {
            call
        } else {
            self.renormalize(call, ret)
        }
    }

    pub(super) fn real_constant(&mut self, w: RealWidth, r: F128) -> ValueId {
        let image = r.image(w.format());
        match w {
            RealWidth::F32 => self.b.imm_f32(image as u32),
            RealWidth::F64 => self.b.imm(image as i64),
            _ => {
                let slot = self.b.alloc_synthetic_struct(16, 16);
                let addr = self.b.local_addr(slot);
                self.b.store_wide_float(addr, image);
                addr
            }
        }
    }

    pub(super) fn real_sign(&mut self, w: RealWidth, v: ValueId, abs: bool) -> ValueId {
        if w.wide() {
            let slot = self.b.alloc_synthetic_struct(16, 16);
            let addr = self.b.local_addr(slot);
            self.b.mcpy(addr, v, 16, 16);
            self.b.change_float_sign(addr, w.format(), abs);
            return addr;
        }
        let r = if abs {
            let f = if w == RealWidth::F32 {
                Intrinsic::Fabsf
            } else {
                Intrinsic::Fabs
            };
            self.b.intrinsic(f as i64, alloc::vec![v])
        } else {
            self.b.fneg(v)
        };
        if w == RealWidth::F32 {
            self.b.mark_f32(r)
        } else {
            r
        }
    }

    pub(super) fn real_op(&mut self, w: RealWidth, op: BinOp, a: ValueId, b: ValueId) -> ValueId {
        if !w.wide() {
            let r = self.b.binop(op, a, b);
            return if w == RealWidth::F32
                && matches!(op, BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::Fdiv)
            {
                self.b.mark_f32(r)
            } else {
                r
            };
        }
        let (name, rel) = crate::badc_codegen::ssa::wide_float::routine(op);
        let ld = self.types().ty_longreal;
        let args = [(a, ld), (b, ld)];
        if let Some(test) = rel {
            let r = self.real_call(name, &args, self.types().ty_integer);
            self.b.binop_imm(test, r, 0)
        } else {
            self.real_call(name, &args, ld)
        }
    }

    pub(super) fn real_check(&mut self, w: RealWidth, v: ValueId, exc: u32, msg: &'static str) {
        if !self.module.runtime_checks {
            return;
        }
        if !w.wide() {
            self.emit_fp_finite_check(v, w == RealWidth::F32, exc, msg);
            return;
        }
        // An all-ones exponent identifies infinity and NaN in either format.
        let at = self.b.binop_imm(BinOp::Add, v, 8);
        let hi = self.b.load(at, LoadKind::I64);
        let mask = if w == RealWidth::F80 {
            0x7fff
        } else {
            0x7fff << 48
        };
        let exp = self.b.binop_imm(BinOp::And, hi, mask);
        let ok = self.b.binop_imm(BinOp::Ne, exp, mask);
        self.emit_guard(ok, exc, msg);
    }

    pub(super) fn real_convert(&mut self, v: ValueId, from: RealWidth, to: RealWidth) -> ValueId {
        let t = self.types();
        let ld = t.ty_longreal;
        let r = match (from, to) {
            (a, b) if a == b => return v,
            (RealWidth::F32, RealWidth::F64) => return self.b.fp_widen_to_f64(v),
            (RealWidth::F64, RealWidth::F32) => self.b.fp_narrow_to_f32(v),
            (RealWidth::F32, _) => {
                return self.real_call("__extendsftf2", &[(v, t.ty_shortreal)], ld);
            }
            (RealWidth::F64, _) => return self.real_call("__extenddftf2", &[(v, t.ty_real)], ld),
            (_, RealWidth::F32) => self.real_call("__trunctfsf2", &[(v, ld)], t.ty_shortreal),
            (_, RealWidth::F64) => self.real_call("__trunctfdf2", &[(v, ld)], t.ty_real),
            _ => unreachable!("one target has only one wide format"),
        };
        self.real_check(to, r, 7, "real narrowing overflow");
        r
    }

    pub(super) fn wide_from_int(&mut self, v: ValueId, from: M2TypeId) -> ValueId {
        let t = self.types();
        if t.is_signed_int(from) {
            self.real_call("__floatditf", &[(v, t.ty_longint)], t.ty_longreal)
        } else {
            self.real_call("__floatunditf", &[(v, t.ty_longcard)], t.ty_longreal)
        }
    }

    pub(super) fn wide_to_int(&mut self, w: RealWidth, v: ValueId, to: M2TypeId) -> ValueId {
        if self.module.runtime_checks {
            self.real_check(w, v, 7, "non-finite real conversion");
            if let Some((lo, hi)) = self.types().ordinal_bounds(to) {
                // Both open endpoints are exact, even for LONGINT.
                let min = self.real_constant(w, F128::from_i128(lo - 1, w.format()));
                let max = self.real_constant(w, F128::from_i128(hi + 1, w.format()));
                let above = self.real_op(w, BinOp::Fgt, v, min);
                let below = self.real_op(w, BinOp::Flt, v, max);
                let ok = self.b.binop(BinOp::And, above, below);
                self.emit_guard(ok, 7, "real-to-integer conversion out of range");
            }
        }
        let t = self.types();
        let args = [(v, t.ty_longreal)];
        let i = if t.is_signed_int(to) {
            self.real_call("__fixtfdi", &args, t.ty_longint)
        } else {
            self.real_call("__fixunstfdi", &args, t.ty_longcard)
        };
        let res = self.renormalize(i, to);
        self.emit_subrange_check(res, to);
        res
    }

    pub(super) fn complex_parts(&mut self, w: RealWidth, base: ValueId) -> (ValueId, ValueId) {
        let im = self.b.binop_imm(BinOp::Add, base, w.bytes() as i64);
        if w.wide() {
            return (base, im);
        }
        let k = if w == RealWidth::F32 {
            LoadKind::F32
        } else {
            LoadKind::F64
        };
        (self.b.load(base, k), self.b.load(im, k))
    }

    pub(super) fn store_complex(&mut self, w: RealWidth, base: ValueId, re: ValueId, im: ValueId) {
        let at = self.b.binop_imm(BinOp::Add, base, w.bytes() as i64);
        if w.wide() {
            self.b.mcpy(base, re, 16, 16);
            self.b.mcpy(at, im, 16, 16);
        } else {
            let k = if w == RealWidth::F32 {
                StoreKind::F32
            } else {
                StoreKind::F64
            };
            self.b.store(base, re, k);
            self.b.store(at, im, k);
        }
    }

    /// max(|re|,|im|) * sqrt(1 + (min/max)^2) avoids overflowing
    /// intermediate squares. Wide operands are addresses throughout.
    pub(super) fn complex_abs(&mut self, w: RealWidth, addr: ValueId) -> ValueId {
        let (re, im) = self.complex_parts(w, addr);
        let are = self.real_sign(w, re, true);
        let aim = self.real_sign(w, im, true);
        let (lk, sk) = match w {
            RealWidth::F32 => (LoadKind::F32, StoreKind::F32),
            RealWidth::F64 => (LoadKind::F64, StoreKind::F64),
            _ => (LoadKind::I64, StoreKind::I64),
        };
        let zero = self.real_constant(w, F128::ZERO);
        let max_slot = self.b.alloc_synthetic_local();
        let min_slot = self.b.alloc_synthetic_local();
        let res_slot = self.b.alloc_synthetic_local();
        self.b.store_local(res_slot, zero, sk);
        let re_ge = self.real_op(w, BinOp::Fge, are, aim);
        let re_blk = self.b.new_block();
        let im_blk = self.b.new_block();
        let calc_blk = self.b.new_block();
        let nz_blk = self.b.new_block();
        let done_blk = self.b.new_block();
        self.b.branch_zero(re_ge, im_blk, re_blk);
        self.b.switch_to(re_blk);
        self.b.store_local(max_slot, are, sk);
        self.b.store_local(min_slot, aim, sk);
        self.b.jmp(calc_blk);
        self.b.switch_to(im_blk);
        self.b.store_local(max_slot, aim, sk);
        self.b.store_local(min_slot, are, sk);
        self.b.jmp(calc_blk);
        self.b.switch_to(calc_blk);
        let mx = self.b.load_local(max_slot, lk);
        let mn = self.b.load_local(min_slot, lk);
        let nz = self.real_op(w, BinOp::Fne, mx, zero);
        self.b.branch_zero(nz, done_blk, nz_blk);
        self.b.switch_to(nz_blk);
        let ratio = self.real_op(w, BinOp::Fdiv, mn, mx);
        let r2 = self.real_op(w, BinOp::Fmul, ratio, ratio);
        let one = self.real_constant(w, F128::ONE);
        let sum = self.real_op(w, BinOp::Fadd, one, r2);
        let sq = match w {
            RealWidth::F32 => {
                let sq = self.b.intrinsic(Intrinsic::Sqrtf as i64, alloc::vec![sum]);
                self.b.mark_f32(sq)
            }
            RealWidth::F64 => self.b.intrinsic(Intrinsic::Sqrt as i64, alloc::vec![sum]),
            _ => {
                let ld = self.types().ty_longreal;
                self.real_call("sqrtl", &[(sum, ld)], ld)
            }
        };
        let hyp = self.real_op(w, BinOp::Fmul, mx, sq);
        self.b.store_local(res_slot, hyp, sk);
        self.b.jmp(done_blk);
        self.b.switch_to(done_blk);
        let res = self.b.load_local(res_slot, lk);
        self.real_check(w, res, 7, "complex ABS overflow");
        res
    }
}
