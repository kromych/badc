//! `f80` and `f128` operations through the bundled compiler-rt routines
//! sema instantiates where Zig's code calls them (`crate::zig::rt_routines`),
//! and otherwise through the x87 extended (XF) and binary128 (TF) routines a
//! link takes from the on-demand runtime (`libc/lib/float128.c`). A value is
//! its 16-byte image in memory.

use super::*;
use crate::badc_codegen::softfloat::F128;
use crate::badc_codegen::types::Ty;
use crate::zig::irgen::c5_type_tag;
use crate::zig::rt_routines::{RtOp, conversion, routine};

impl FnIrGen<'_, '_> {
    /// Whether a value of `ty` computes through the runtime routines.
    pub(super) fn is_soft_float(&self, ty: TypeId) -> bool {
        self.types().wide_float_bits(ty).is_some()
    }

    fn soft_format(&self, ty: TypeId) -> Format {
        let bits = self.types().float_bits(ty);
        bits.and_then(Format::of_bits).unwrap_or(Format::F128)
    }

    /// The binary128 routine `name` for `ty`: `__addxf3` for `__addtf3`.
    fn soft_rt(&self, name: &str, ty: TypeId) -> String {
        match self.soft_format(ty) {
            Format::F80 if name.starts_with("__") => name.replacen("tf", "xf", 1),
            Format::F80 => format!("__{}x", name.trim_end_matches('q')),
            _ => name.into(),
        }
    }

    /// [`Self::call_rt`] of the routine for `ty` named by its binary128 form.
    fn call_soft(
        &mut self,
        name: &str,
        args: &[(IrVal, TypeId)],
        ty: TypeId,
        ret: TypeId,
    ) -> IrVal {
        let name = self.soft_rt(name, ty);
        self.call_rt(&name, args, ret)
    }

    /// A call of the runtime routine `name` with `args`, of result type `ret`.
    pub(super) fn call_rt(&mut self, name: &str, args: &[(IrVal, TypeId)], ret: TypeId) -> IrVal {
        let params: Vec<TypeId> = args.iter().map(|&(_, t)| t).collect();
        let abi = compute_abi_sig(self.types(), self.m.target, CallConv::Target, &params, ret);
        let ret_tag = c5_type_tag(self.types(), ret).unwrap_or(Ty::Int as i64);
        let pc = self.m.extern_import_pc(name, ret_tag);
        self.call_with_abi(pc, &abi, args, ret)
    }

    /// A call of the compiler-rt routine `name`, which sema instantiated for
    /// the operation that calls it.
    pub(super) fn call_routine(
        &mut self,
        name: &str,
        args: &[(IrVal, TypeId)],
        ret: TypeId,
    ) -> IrVal {
        let fid = self.m.hir.float_routines[name];
        let (pc, abi) = (self.m.fn_ent_pcs[&fid], self.m.fn_abis[&fid].clone());
        self.call_with_abi(pc, &abi, args, ret)
    }

    /// `op` over the `ty` values `args`: compiler-rt's routine where Zig's
    /// code calls it, the runtime's binary128 or XF routine otherwise.
    fn soft_op(&mut self, op: RtOp, args: &[(IrVal, TypeId)], ty: TypeId) -> IrVal {
        let bits = self.types().float_bits(ty).unwrap_or(128);
        if let Some(name) = routine(op, bits, self.m.target) {
            return self.call_routine(&name, args, ty);
        }
        let name = match op {
            RtOp::Add => "__addtf3",
            RtOp::Sub => "__subtf3",
            RtOp::Mul => "__multf3",
            RtOp::Div => "__divtf3",
            RtOp::Fmod => "fmodq",
            RtOp::Sqrt => "sqrtq",
            RtOp::Floor => "floorq",
            RtOp::Ceil => "ceilq",
            RtOp::Trunc => "truncq",
            RtOp::Round => "roundq",
            RtOp::Fma => "fmaq",
        };
        self.call_soft(name, args, ty, ty)
    }

    /// The compiler-rt routine Zig's code rounds an `f32` or `f64` to an
    /// integer or computes a fused multiply-add with on the target.
    pub(super) fn builtin_routine(&self, op: HirBuiltinOp, ty: TypeId) -> Option<String> {
        use HirBuiltinOp as B;
        let rt = match op {
            B::Floor => RtOp::Floor,
            B::Ceil => RtOp::Ceil,
            B::Trunc => RtOp::Trunc,
            B::Round => RtOp::Round,
            B::MulAdd => RtOp::Fma,
            _ => return None,
        };
        routine(rt, self.types().float_bits(ty)?, self.m.target)
    }

    /// The compiler-rt routine Zig's code converts `src` floats to `dst` with.
    fn rt_conversion_name(&self, src: TypeId, dst: TypeId) -> Option<String> {
        let (sb, db) = (self.types().float_bits(src)?, self.types().float_bits(dst)?);
        conversion(sb, db, self.m.target)
    }

    pub(super) fn rt_converts(&self, src: TypeId, dst: TypeId) -> bool {
        self.rt_conversion_name(src, dst).is_some()
    }

    /// The `src` float `v` converted to `dst` by compiler-rt's routine, where
    /// Zig's code calls one.
    pub(super) fn rt_conversion(&mut self, v: IrVal, src: TypeId, dst: TypeId) -> Option<IrVal> {
        let name = self.rt_conversion_name(src, dst)?;
        Some(self.call_routine(&name, &[(v, src)], dst))
    }

    /// A call of the function at `pc`, of signature `abi`, with `args`.
    fn call_with_abi(
        &mut self,
        pc: usize,
        abi: &AbiSig,
        args: &[(IrVal, TypeId)],
        ret: TypeId,
    ) -> IrVal {
        let (mut call_args, mut aggs, mut out_slot) = (Vec::new(), Vec::new(), None);
        if abi.ret_abi.is_out_ptr() {
            let slot = self.alloc_temp_slot(ret);
            call_args.push(self.b.local_addr(slot));
            aggs.push(None);
            out_slot = Some(slot);
        }
        let shift = call_args.len();
        for (i, &(v, ty)) in args.iter().enumerate() {
            if self.types().is_aggregate(ty) {
                call_args.push(self.as_addr(v, ty));
                let desc = abi.param_agg_descs.get(shift + i).cloned().flatten();
                aggs.push(desc.map(|d| self.b.intern_agg_desc(d)));
            } else {
                let sv = self.as_scalar(v, ty);
                let half = self.types().float_bits(ty) == Some(16);
                call_args.push(if half {
                    self.emit_u32_bits_to_f32(sv)
                } else {
                    sv
                });
                aggs.push(None);
            }
        }
        let n = call_args.len();
        let (fp, mask) = (abi.ret_is_fp, abi.fp_mask.clone());
        let v = self.b.call(pc, call_args, n, fp, mask, abi.conv);
        self.finish_call_result(v, abi, aggs, out_slot, ret)
    }

    /// The comptime value `v` of type `ty` in a temporary.
    pub(super) fn soft_float_const(&mut self, v: F128, ty: TypeId) -> IrVal {
        let img = v.image(self.soft_format(ty));
        let dst = self.alloc_temp_addr(ty);
        let lo = self.b.imm(img as i64);
        self.b.store(dst, lo, StoreKind::I64);
        let hi = self.b.imm((img >> 64) as i64);
        let hi_addr = self.b.binop_imm(BinOp::Add, dst, 8);
        self.b.store(hi_addr, hi, StoreKind::I64);
        IrVal::Addr(dst)
    }

    /// `a op c` over `ty` values; `None` for an operator the routines lack.
    pub(super) fn soft_binary(
        &mut self,
        op: HirBinOp,
        a: IrVal,
        c: IrVal,
        ty: TypeId,
    ) -> Option<IrVal> {
        use HirBinOp as O;
        let rt = match op {
            O::Add => RtOp::Add,
            O::Sub => RtOp::Sub,
            O::Mul => RtOp::Mul,
            O::Div => RtOp::Div,
            O::Rem => RtOp::Fmod,
            O::Eq | O::Ne | O::Lt | O::Le | O::Gt | O::Ge => {
                return Some(IrVal::Scalar(self.soft_compare(op, a, c, ty)));
            }
            _ => return None,
        };
        Some(self.soft_op(rt, &[(a, ty), (c, ty)], ty))
    }

    /// The comparison `op` of `ty` values as 0 or 1: libgcc's result relates
    /// to 0 as the operands do, and an unordered pair fails the relation.
    pub(super) fn soft_compare(&mut self, op: HirBinOp, a: IrVal, c: IrVal, ty: TypeId) -> ValueId {
        let (name, rel) = match op {
            HirBinOp::Eq => ("__eqtf2", BinOp::Eq),
            HirBinOp::Ne => ("__netf2", BinOp::Ne),
            HirBinOp::Lt => ("__lttf2", BinOp::Lt),
            HirBinOp::Le => ("__letf2", BinOp::Le),
            HirBinOp::Gt => ("__gttf2", BinOp::Gt),
            _ => ("__getf2", BinOp::Ge),
        };
        let r = self.call_soft(name, &[(a, ty), (c, ty)], ty, TypeId::C_INT);
        let r = self.as_scalar(r, TypeId::C_INT);
        self.b.binop_imm(rel, r, 0)
    }

    /// `-v`, or `|v|` when `abs`: the sign bit of a copy, cleared or flipped.
    pub(super) fn soft_sign(&mut self, v: IrVal, ty: TypeId, abs: bool) -> IrVal {
        let src = self.as_addr(v, ty);
        let dst = self.alloc_temp_addr(ty);
        self.b.mcpy(dst, src, 16, 16);
        let hi_addr = self.b.binop_imm(BinOp::Add, dst, 8);
        let hi = self.b.load(hi_addr, LoadKind::I64);
        let sign = match self.soft_format(ty) {
            Format::F80 => 0x8000,
            _ => i64::MIN,
        };
        let hi = match abs {
            true => self.b.binop_imm(BinOp::And, hi, !sign),
            false => self.b.binop_imm(BinOp::Xor, hi, sign),
        };
        self.b.store(hi_addr, hi, StoreKind::I64);
        IrVal::Addr(dst)
    }

    /// The integer bits of `ty` and whether it is signed, a comptime integer
    /// as `i64`; `None` past 128 bits.
    pub(super) fn soft_int(&self, ty: TypeId) -> Option<(bool, u16)> {
        match ty {
            TypeId::COMPTIME_INT => Some((true, 64)),
            _ => self.int_bits(ty).filter(|&(_, bits)| bits <= 128),
        }
    }

    /// The integer `v` of type `src`, at most 128 bits, rounded to `ty`.
    pub(super) fn soft_from_int(&mut self, v: IrVal, src: TypeId, ty: TypeId) -> IrVal {
        let (signed, bits) = self.soft_int(src).unwrap_or((true, 64));
        if bits <= 64 {
            let sv = self.as_scalar(v, src);
            let (name, arg) = match signed {
                true => ("__floatditf", TypeId::I64),
                false => ("__floatunditf", TypeId::U64),
            };
            return self.call_soft(name, &[(IrVal::Scalar(sv), arg)], ty, ty);
        }
        let addr = self.as_addr(v, src);
        let limbs = self.load_int_limbs(addr, src);
        let wide = self.extend_limbs(&limbs, signed, 2);
        let (name, arg) = match signed {
            true => ("__floattitf", TypeId::I128),
            false => ("__floatuntitf", TypeId::U128),
        };
        let tmp = self.alloc_temp_addr(arg);
        store_limbs(&mut self.b, tmp, &wide);
        self.call_soft(name, &[(IrVal::Addr(tmp), arg)], ty, ty)
    }

    /// The `ty` value `v` converted by truncation to the integer type `dst`
    /// of at most 128 bits, checked to fit in the safe modes.
    pub(super) fn soft_to_int(&mut self, v: IrVal, ty: TypeId, dst: TypeId) -> IrVal {
        let (signed, bits) = self.soft_int(dst).unwrap_or((true, 64));
        if self.safety {
            self.op_check(|this| this.soft_check_int_part(v, ty, signed, bits));
        }
        if bits <= 64 {
            let name = if signed { "__fixtfdi" } else { "__fixunstfdi" };
            let ret = if signed { TypeId::I64 } else { TypeId::U64 };
            let r = self.call_soft(name, &[(v, ty)], ty, ret);
            let r = self.as_scalar(r, TypeId::I64);
            return IrVal::Scalar(normalize_int(&mut self.b, r, signed, bits));
        }
        let (name, wide) = if signed {
            ("__fixtfti", TypeId::I128)
        } else {
            ("__fixunstfti", TypeId::U128)
        };
        let r = self.call_soft(name, &[(v, ty)], ty, wide);
        let addr = self.as_addr(r, wide);
        let limbs = self.load_int_limbs(addr, wide);
        self.store_int_limbs(&limbs, dst)
    }

    /// Panics unless the integer part of `v` fits `bits` bits, as
    /// `check_int_part` does for a binary64 value.
    fn soft_check_int_part(&mut self, v: IrVal, ty: TypeId, signed: bool, bits: u16) {
        let fmt = self.soft_format(ty);
        let prec = fmt.precision() as u16;
        let two = |e: u16| F128::from_big(&BigInt::from_i128(1).shl(u64::from(e)), fmt);
        let (below, above) = match signed {
            false => (-F128::ONE, two(bits)),
            true => {
                // The nearest value below -2^(bits-1): 1 or one ulp below.
                let m = two(bits.max(1) - 1);
                ((-m).sub(two(bits.saturating_sub(prec)), fmt), m)
            }
        };
        let (lo, hi) = (
            self.soft_float_const(below, ty),
            self.soft_float_const(above, ty),
        );
        let low = self.soft_compare(HirBinOp::Le, v, lo, ty);
        let high = self.soft_compare(HirBinOp::Ge, v, hi, ty);
        let out = self.b.binop(BinOp::Or, low, high);
        self.check_or_panic(out, PanicFn::IntegerPartOutOfBounds);
    }

    /// The `ty` value `v` rounded once to the 16- or 32-bit float type.
    pub(super) fn soft_narrow(&mut self, v: IrVal, ty: TypeId, bits: u16) -> ValueId {
        let (name, ret) = match bits {
            16 => ("__trunctfhf2", TypeId::F16),
            _ => ("__trunctfsf2", TypeId::F32),
        };
        let r = self.call_soft(name, &[(v, ty)], ty, ret);
        self.as_scalar(r, ret)
    }

    /// The `src` value `v` rounded once to the other soft float type `dst`.
    pub(super) fn soft_convert(&mut self, v: IrVal, src: TypeId, dst: TypeId) -> IrVal {
        if let Some(r) = self.rt_conversion(v, src, dst) {
            return r;
        }
        let name = match self.soft_format(src) {
            Format::F80 => "__extendxftf2",
            _ => "__trunctfxf2",
        };
        self.call_rt(name, &[(v, src)], dst)
    }

    /// Whether the builtin `op` over `ty` values runs through the routines.
    pub(super) fn soft_builtin_covers(op: HirBuiltinOp) -> bool {
        use HirBuiltinOp as B;
        op.float_routine().is_some()
            || matches!(
                op,
                B::Sqrt
                    | B::Floor
                    | B::Ceil
                    | B::Trunc
                    | B::Round
                    | B::MulAdd
                    | B::Rem
                    | B::Mod
                    | B::Abs
                    | B::Min
                    | B::Max
                    | B::DivExact
                    | B::DivTrunc
                    | B::DivFloor
                    | B::DivCeil
            )
    }

    /// The builtin `op` over the `ty` values `args`, one the routines cover.
    pub(super) fn soft_builtin(&mut self, op: HirBuiltinOp, args: &[IrVal], ty: TypeId) -> IrVal {
        use HirBuiltinOp as B;
        let rounding = match op {
            B::Sqrt => RtOp::Sqrt,
            B::Floor | B::DivFloor => RtOp::Floor,
            B::Ceil | B::DivCeil => RtOp::Ceil,
            B::Round => RtOp::Round,
            _ => RtOp::Trunc,
        };
        if let Some(family) = op.float_routine() {
            let bits = self.types().float_bits(ty).unwrap_or(128);
            return self.call_routine(&format!("{family}_f{bits}"), &[(args[0], ty)], ty);
        }
        match op {
            B::MulAdd => {
                let a = [(args[0], ty), (args[1], ty), (args[2], ty)];
                self.soft_op(RtOp::Fma, &a, ty)
            }
            B::Rem => self.soft_op(RtOp::Fmod, &[(args[0], ty), (args[1], ty)], ty),
            B::Mod => self.soft_mod(args[0], args[1], ty),
            B::Abs => self.soft_sign(args[0], ty, true),
            B::Min | B::Max => self.soft_min_max(op == B::Min, args, ty),
            B::DivExact | B::DivTrunc | B::DivFloor | B::DivCeil => {
                let q = self.soft_op(RtOp::Div, &[(args[0], ty), (args[1], ty)], ty);
                self.soft_op(rounding, &[(q, ty)], ty)
            }
            _ => self.soft_op(rounding, &[(args[0], ty)], ty),
        }
    }

    /// `@mod`: the remainder, taken again from its sum with `b` when negative.
    fn soft_mod(&mut self, a: IrVal, c: IrVal, ty: TypeId) -> IrVal {
        let r = self.soft_op(RtOp::Fmod, &[(a, ty), (c, ty)], ty);
        let zero = self.soft_float_const(F128::ZERO, ty);
        let neg = self.soft_compare(HirBinOp::Lt, r, zero, ty);
        let sum = self.soft_op(RtOp::Add, &[(r, ty), (c, ty)], ty);
        let fixed = self.soft_op(RtOp::Fmod, &[(sum, ty), (c, ty)], ty);
        let (r, fixed) = (self.as_addr(r, ty), self.as_addr(fixed, ty));
        IrVal::Addr(self.emit_select_scalar(neg, fixed, r, TypeId::USIZE))
    }

    /// `@min` / `@max`: a later operand replaces the running one when it
    /// orders before (after) it, or when the running one is a NaN.
    fn soft_min_max(&mut self, want_min: bool, args: &[IrVal], ty: TypeId) -> IrVal {
        let mut acc = self.as_addr(args[0], ty);
        for &cur in &args[1..] {
            let cur = self.as_addr(cur, ty);
            let rel = if want_min { HirBinOp::Lt } else { HirBinOp::Gt };
            let ordered = self.soft_compare(rel, IrVal::Addr(cur), IrVal::Addr(acc), ty);
            let acc_nan = self.soft_compare(HirBinOp::Ne, IrVal::Addr(acc), IrVal::Addr(acc), ty);
            let take = self.b.binop(BinOp::Or, ordered, acc_nan);
            acc = self.emit_select_scalar(take, cur, acc, TypeId::USIZE);
        }
        IrVal::Addr(acc)
    }

    /// `@reduce` of the `n` lanes of the `ty` vector at `addr`.
    pub(super) fn soft_reduce(
        &mut self,
        op: HirReduceOp,
        addr: ValueId,
        ty: TypeId,
        n: u32,
    ) -> IrVal {
        let elem = self.lane_ty(ty);
        let lanes: Vec<IrVal> = (0..n).map(|i| self.load_lane(addr, ty, i)).collect();
        if matches!(op, HirReduceOp::Min | HirReduceOp::Max) {
            return self.soft_min_max(op == HirReduceOp::Min, &lanes, elem);
        }
        let rt = if op == HirReduceOp::Mul {
            RtOp::Mul
        } else {
            RtOp::Add
        };
        let mut acc = lanes[0];
        for &cur in &lanes[1..] {
            acc = self.soft_op(rt, &[(acc, elem), (cur, elem)], elem);
        }
        acc
    }
}
