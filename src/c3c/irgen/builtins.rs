//! Lowering C3 `$$builtin` intrinsics onto badc SSA instructions.

use alloc::vec::Vec;

use crate::c5::ir::{
    AtomicRmwOp, BinOp, BitCountOp, FpCastKind, FpMask, LoadKind, MemOrder, StoreKind, ValueId,
};
use crate::c5::op::Intrinsic;

use super::stmt::FuncIrGen;
use crate::c3c::hir::{C3Builtin, TypedExpr};
use crate::c3c::types::TypeId;

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn emit_builtin(
        &mut self,
        kind: C3Builtin,
        args: &[TypedExpr],
        res_ty: TypeId,
    ) -> ValueId {
        match kind {
            C3Builtin::Trap => {
                self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
                0
            }
            C3Builtin::Memcpy | C3Builtin::Memmove => {
                let dst = self.emit_scalar_expr(&args[0]);
                let src = self.emit_scalar_expr(&args[1]);
                let len = self.emit_scalar_expr(&args[2]);
                let cname = if kind == C3Builtin::Memcpy {
                    "memcpy"
                } else {
                    "memmove"
                };
                let bidx = self.m.ensure_named_libc_binding(
                    cname,
                    &[TypeId::VOID_PTR, TypeId::VOID_PTR, TypeId::USZ],
                    TypeId::VOID_PTR,
                    false,
                );
                self.b
                    .call_ext(bidx, alloc::vec![dst, src, len], FpMask::EMPTY, false)
            }
            C3Builtin::Memset => {
                let dst = self.emit_scalar_expr(&args[0]);
                let val = self.emit_scalar_expr(&args[1]);
                let len = self.emit_scalar_expr(&args[2]);
                let bidx = self.m.ensure_named_libc_binding(
                    "memset",
                    &[TypeId::VOID_PTR, TypeId::INT, TypeId::USZ],
                    TypeId::VOID_PTR,
                    false,
                );
                self.b
                    .call_ext(bidx, alloc::vec![dst, val, len], FpMask::EMPTY, false)
            }
            C3Builtin::Abs => self.emit_abs(&args[0], res_ty),
            C3Builtin::Min | C3Builtin::Max => {
                self.emit_minmax(kind == C3Builtin::Min, &args[0], &args[1], res_ty)
            }
            C3Builtin::Sqrt | C3Builtin::Floor | C3Builtin::Ceil | C3Builtin::Trunc => {
                let v = self.emit_scalar_expr(&args[0]);
                let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
                let intr = match (kind, is_f32) {
                    (C3Builtin::Sqrt, false) => Intrinsic::Sqrt,
                    (C3Builtin::Sqrt, true) => Intrinsic::Sqrtf,
                    (C3Builtin::Floor, false) => Intrinsic::Floor,
                    (C3Builtin::Floor, true) => Intrinsic::Floorf,
                    (C3Builtin::Ceil, false) => Intrinsic::Ceil,
                    (C3Builtin::Ceil, true) => Intrinsic::Ceilf,
                    (C3Builtin::Trunc, false) => Intrinsic::Trunc,
                    (C3Builtin::Trunc, true) => Intrinsic::Truncf,
                    _ => unreachable!(),
                };
                let r = self.b.intrinsic(intr as i64, alloc::vec![v]);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            C3Builtin::Round => self.emit_fp_unary_libm("round", "roundf", &args[0], res_ty),
            C3Builtin::Roundeven | C3Builtin::Rint => {
                self.emit_fp_unary_libm("rint", "rintf", &args[0], res_ty)
            }
            C3Builtin::Sin => self.emit_fp_unary_libm("sin", "sinf", &args[0], res_ty),
            C3Builtin::Cos => self.emit_fp_unary_libm("cos", "cosf", &args[0], res_ty),
            C3Builtin::Tan => self.emit_fp_unary_libm("tan", "tanf", &args[0], res_ty),
            C3Builtin::Asin => self.emit_fp_unary_libm("asin", "asinf", &args[0], res_ty),
            C3Builtin::Acos => self.emit_fp_unary_libm("acos", "acosf", &args[0], res_ty),
            C3Builtin::Atan => self.emit_fp_unary_libm("atan", "atanf", &args[0], res_ty),
            C3Builtin::Sinh => self.emit_fp_unary_libm("sinh", "sinhf", &args[0], res_ty),
            C3Builtin::Cosh => self.emit_fp_unary_libm("cosh", "coshf", &args[0], res_ty),
            C3Builtin::Tanh => self.emit_fp_unary_libm("tanh", "tanhf", &args[0], res_ty),
            C3Builtin::Exp => self.emit_fp_unary_libm("exp", "expf", &args[0], res_ty),
            C3Builtin::Exp2 => self.emit_fp_unary_libm("exp2", "exp2f", &args[0], res_ty),
            C3Builtin::Exp10 => self.emit_exp10(&args[0], res_ty),
            C3Builtin::Log => self.emit_fp_unary_libm("log", "logf", &args[0], res_ty),
            C3Builtin::Log2 => self.emit_fp_unary_libm("log2", "log2f", &args[0], res_ty),
            C3Builtin::Log10 => self.emit_fp_unary_libm("log10", "log10f", &args[0], res_ty),
            C3Builtin::Copysign => self.emit_copysign(&args[0], &args[1], res_ty),
            C3Builtin::Mod => self.emit_fp_binary_libm("fmod", "fmodf", &args[0], &args[1], res_ty),
            C3Builtin::Pow => self.emit_fp_binary_libm("pow", "powf", &args[0], &args[1], res_ty),
            C3Builtin::Fma => {
                let x = self.emit_scalar_expr(&args[0]);
                let y = self.emit_scalar_expr(&args[1]);
                let z = self.emit_scalar_expr(&args[2]);
                let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
                let r = self.b.fma(x, y, z, is_f32, false);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            C3Builtin::Clz | C3Builtin::Ctz | C3Builtin::Popcount => {
                let v = self.emit_scalar_expr(&args[0]);
                let raw_bytes = self.m.typed.types.size_of(args[0].ty);
                let width = raw_bytes.clamp(4, 8) as u8;
                let op = match kind {
                    C3Builtin::Clz => BitCountOp::Clz,
                    C3Builtin::Ctz => BitCountOp::Ctz,
                    C3Builtin::Popcount => BitCountOp::Popcount,
                    _ => unreachable!(),
                };
                if raw_bytes < 4 {
                    let mask = (1i64 << (raw_bytes * 8)) - 1;
                    let masked = self.b.binop_imm(BinOp::And, v, mask);
                    let cnt = self.b.bit_count(op, masked, 4);
                    if kind == C3Builtin::Clz {
                        let sub = (32 - raw_bytes * 8) as i64;
                        self.b.binop_imm(BinOp::Sub, cnt, sub)
                    } else if kind == C3Builtin::Ctz {
                        let bits = (raw_bytes * 8) as i64;
                        let is_zero = self.b.binop_imm(BinOp::Eq, masked, 0);
                        let slot = self.b.alloc_synthetic_local();
                        let tbb = self.b.new_block();
                        let ebb = self.b.new_block();
                        let mbb = self.b.new_block();
                        self.b.branch_nonzero(is_zero, tbb, ebb);
                        self.b.switch_to(tbb);
                        let bv = self.b.imm(bits);
                        self.b.store_local(slot, bv, StoreKind::I64);
                        self.b.jmp(mbb);
                        self.b.switch_to(ebb);
                        self.b.store_local(slot, cnt, StoreKind::I64);
                        self.b.jmp(mbb);
                        self.b.switch_to(mbb);
                        self.b.load_local(slot, LoadKind::I64)
                    } else {
                        cnt
                    }
                } else {
                    self.b.bit_count(op, v, width)
                }
            }
            C3Builtin::Bswap => {
                let v = self.emit_scalar_expr(&args[0]);
                let width = self.m.typed.types.size_of(res_ty).clamp(2, 8) as u8;
                self.b.bswap(v, width)
            }
            C3Builtin::Bitreverse => self.emit_bitreverse(&args[0], res_ty),
            C3Builtin::Fshl | C3Builtin::Fshr => self.emit_funnel_shift(
                kind == C3Builtin::Fshl,
                &args[0],
                &args[1],
                &args[2],
                res_ty,
            ),
            C3Builtin::SatAdd | C3Builtin::SatSub | C3Builtin::SatMul | C3Builtin::SatShl => {
                self.emit_sat_arith(kind, &args[0], &args[1], res_ty)
            }
            C3Builtin::OverflowAdd | C3Builtin::OverflowSub | C3Builtin::OverflowMul => {
                self.emit_overflow_arith(kind, &args[0], &args[1], &args[2])
            }
            C3Builtin::AtomicLoad => {
                let ptr = self.emit_scalar_expr(&args[0]);
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                let bits = self.b.atomic_load(ptr, width, MemOrder::SeqCst);
                self.bits_to_scalar_if_fp(bits, res_ty)
            }
            C3Builtin::AtomicStore => {
                let ptr = self.emit_scalar_expr(&args[0]);
                let val = self.emit_scalar_expr(&args[1]);
                let val_bits = self.scalar_to_bits_if_fp(val, args[1].ty);
                let width = self.m.typed.types.size_of(args[1].ty).clamp(1, 8) as u8;
                self.b.atomic_store(ptr, val_bits, width, MemOrder::SeqCst)
            }
            C3Builtin::AtomicFetchAdd
            | C3Builtin::AtomicFetchSub
            | C3Builtin::AtomicFetchAnd
            | C3Builtin::AtomicFetchOr
            | C3Builtin::AtomicFetchXor
            | C3Builtin::AtomicFetchXchg => {
                let ptr = self.emit_scalar_expr(&args[0]);
                let val = self.emit_scalar_expr(&args[1]);
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                if self.m.typed.types.is_float(res_ty) {
                    if matches!(kind, C3Builtin::AtomicFetchXchg) {
                        let vb = self.scalar_to_bits_if_fp(val, res_ty);
                        let old_b =
                            self.b
                                .atomic_rmw(AtomicRmwOp::Xchg, ptr, vb, width, MemOrder::SeqCst);
                        return self.bits_to_scalar_if_fp(old_b, res_ty);
                    }
                    let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
                    let fop = match kind {
                        C3Builtin::AtomicFetchSub => BinOp::Fsub,
                        _ => BinOp::Fadd,
                    };
                    let ptr_slot = self.b.alloc_synthetic_local();
                    let val_slot = self.b.alloc_synthetic_local();
                    let out_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(ptr_slot, ptr, StoreKind::I64);
                    let fsk = if is_f32 {
                        StoreKind::F32
                    } else {
                        StoreKind::F64
                    };
                    let flk = if is_f32 { LoadKind::F32 } else { LoadKind::F64 };
                    self.b.store_local(val_slot, val, fsk);
                    let loop_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.jmp(loop_bb);
                    self.b.switch_to(loop_bb);
                    let p = self.b.load_local(ptr_slot, LoadKind::I64);
                    let old_bits = self.b.atomic_load(p, width, MemOrder::SeqCst);
                    let old_fp = self.bits_to_scalar_if_fp(old_bits, res_ty);
                    let rhs_fp = self.b.load_local(val_slot, flk);
                    let rhs_fp = if is_f32 {
                        self.b.mark_f32(rhs_fp)
                    } else {
                        rhs_fp
                    };
                    let new_fp = self.b.binop(fop, old_fp, rhs_fp);
                    let new_fp = if is_f32 {
                        self.b.mark_f32(new_fp)
                    } else {
                        new_fp
                    };
                    let new_bits = self.scalar_to_bits_if_fp(new_fp, res_ty);
                    let prev_bits =
                        self.b
                            .atomic_cas(p, old_bits, new_bits, width, MemOrder::SeqCst);
                    self.b.store_local(out_slot, old_bits, StoreKind::I64);
                    let ok = self.b.binop(BinOp::Eq, prev_bits, old_bits);
                    self.b.branch_nonzero(ok, done_bb, loop_bb);
                    self.b.switch_to(done_bb);
                    let final_bits = self.b.load_local(out_slot, LoadKind::I64);
                    return self.bits_to_scalar_if_fp(final_bits, res_ty);
                }
                let op = match kind {
                    C3Builtin::AtomicFetchAdd => AtomicRmwOp::Add,
                    C3Builtin::AtomicFetchSub => AtomicRmwOp::Sub,
                    C3Builtin::AtomicFetchAnd => AtomicRmwOp::And,
                    C3Builtin::AtomicFetchOr => AtomicRmwOp::Or,
                    C3Builtin::AtomicFetchXor => AtomicRmwOp::Xor,
                    _ => AtomicRmwOp::Xchg,
                };
                self.b.atomic_rmw(op, ptr, val, width, MemOrder::SeqCst)
            }
            C3Builtin::AtomicCas => {
                let ptr = self.emit_scalar_expr(&args[0]);
                let expected = self.emit_scalar_expr(&args[1]);
                let desired = self.emit_scalar_expr(&args[2]);
                let exp_bits = self.scalar_to_bits_if_fp(expected, res_ty);
                let des_bits = self.scalar_to_bits_if_fp(desired, res_ty);
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                let prev = self
                    .b
                    .atomic_cas(ptr, exp_bits, des_bits, width, MemOrder::SeqCst);
                self.bits_to_scalar_if_fp(prev, res_ty)
            }
            C3Builtin::AtomicFence => {
                self.b
                    .intrinsic(Intrinsic::AtomicThreadFence as i64, Vec::new());
                self.b.imm(0)
            }
            C3Builtin::FrameAddress => self.b.intrinsic(Intrinsic::FrameAddress as i64, Vec::new()),
            C3Builtin::GetRoundingMode => {
                let bidx = self
                    .m
                    .ensure_named_libc_binding("fegetround", &[], TypeId::INT, false);
                self.b.call_ext(bidx, Vec::new(), FpMask::EMPTY, false)
            }
            C3Builtin::SetRoundingMode => {
                let m = self.emit_scalar_expr(&args[0]);
                let bidx = self.m.ensure_named_libc_binding(
                    "fesetround",
                    &[TypeId::INT],
                    TypeId::INT,
                    false,
                );
                self.b.call_ext(bidx, alloc::vec![m], FpMask::EMPTY, false)
            }
        }
    }

    fn emit_abs(&mut self, arg: &TypedExpr, res_ty: TypeId) -> ValueId {
        let v = self.emit_scalar_expr(arg);
        if let Some(fb) = self.m.typed.types.float_bits(res_ty) {
            let intr = if fb == 32 {
                Intrinsic::Fabsf
            } else {
                Intrinsic::Fabs
            };
            let r = self.b.intrinsic(intr as i64, alloc::vec![v]);
            if fb == 32 { self.b.mark_f32(r) } else { r }
        } else {
            let zero = self.b.imm(0);
            let neg = self.b.neg(v);
            let lt = self.b.binop(BinOp::Lt, v, zero);
            self.emit_select_val(lt, neg, v, res_ty)
        }
    }

    fn emit_minmax(
        &mut self,
        is_min: bool,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        res_ty: TypeId,
    ) -> ValueId {
        let a = self.emit_scalar_expr(lhs);
        let b = self.emit_scalar_expr(rhs);
        let cmp_op = if self.m.typed.types.is_float(res_ty) {
            if is_min { BinOp::Flt } else { BinOp::Fgt }
        } else if self.m.typed.types.int_info(res_ty).is_some_and(|(_, s)| !s) {
            if is_min { BinOp::Ult } else { BinOp::Ugt }
        } else if is_min {
            BinOp::Lt
        } else {
            BinOp::Gt
        };
        let cond = self.b.binop(cmp_op, a, b);
        self.emit_select_val(cond, a, b, res_ty)
    }

    fn emit_select_val(&mut self, cond: ValueId, tv: ValueId, fv: ValueId, ty: TypeId) -> ValueId {
        let slot = self.b.alloc_synthetic_local();
        let sk = super::store_kind_for(&self.m.typed.types, ty);
        let lk = super::load_kind_for(&self.m.typed.types, ty);
        let tbb = self.b.new_block();
        let ebb = self.b.new_block();
        let mbb = self.b.new_block();
        self.b.branch_nonzero(cond, tbb, ebb);
        self.b.switch_to(tbb);
        self.b.store_local(slot, tv, sk);
        self.b.jmp(mbb);
        self.b.switch_to(ebb);
        self.b.store_local(slot, fv, sk);
        self.b.jmp(mbb);
        self.b.switch_to(mbb);
        let v = self.b.load_local(slot, lk);
        if self.m.typed.types.float_bits(ty) == Some(32) {
            self.b.mark_f32(v)
        } else {
            v
        }
    }

    fn emit_fp_unary_libm(
        &mut self,
        f64_name: &str,
        f32_name: &str,
        arg: &TypedExpr,
        res_ty: TypeId,
    ) -> ValueId {
        let v = self.emit_scalar_expr(arg);
        let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
        let cname = if is_f32 { f32_name } else { f64_name };
        let bidx = self
            .m
            .ensure_named_libc_binding(cname, &[res_ty], res_ty, false);
        let mut mask = FpMask::EMPTY;
        mask.set(0);
        let r = self.b.call_ext(bidx, alloc::vec![v], mask, true);
        if is_f32 { self.b.mark_f32(r) } else { r }
    }

    fn emit_fp_binary_libm(
        &mut self,
        f64_name: &str,
        f32_name: &str,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        res_ty: TypeId,
    ) -> ValueId {
        let a = self.emit_scalar_expr(lhs);
        let b = self.emit_scalar_expr(rhs);
        let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
        let cname = if is_f32 { f32_name } else { f64_name };
        let bidx = self
            .m
            .ensure_named_libc_binding(cname, &[res_ty, res_ty], res_ty, false);
        let mut mask = FpMask::EMPTY;
        mask.set(0);
        mask.set(1);
        let r = self.b.call_ext(bidx, alloc::vec![a, b], mask, true);
        if is_f32 { self.b.mark_f32(r) } else { r }
    }

    fn emit_exp10(&mut self, arg: &TypedExpr, res_ty: TypeId) -> ValueId {
        let x = self.emit_scalar_expr(arg);
        let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
        let ten = if is_f32 {
            self.b.imm_f32(10.0f32.to_bits())
        } else {
            let bits = self.b.imm(10.0f64.to_bits() as i64);
            self.b.fp_cast(FpCastKind::BitsFp, bits)
        };
        let cname = if is_f32 { "powf" } else { "pow" };
        let bidx = self
            .m
            .ensure_named_libc_binding(cname, &[res_ty, res_ty], res_ty, false);
        let mut mask = FpMask::EMPTY;
        mask.set(0);
        mask.set(1);
        let r = self.b.call_ext(bidx, alloc::vec![ten, x], mask, true);
        if is_f32 { self.b.mark_f32(r) } else { r }
    }

    fn emit_bitreverse(&mut self, arg: &TypedExpr, res_ty: TypeId) -> ValueId {
        let v = self.emit_scalar_expr(arg);
        let bits = (self.m.typed.types.size_of(res_ty) * 8) as i64;
        let res_slot = self.b.alloc_synthetic_local();
        let cur_slot = self.b.alloc_synthetic_local();
        let i_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(res_slot, zero, StoreKind::I64);
        self.b.store_local(cur_slot, v, StoreKind::I64);
        self.b.store_local(i_slot, zero, StoreKind::I64);
        let cond_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.jmp(cond_bb);
        self.b.switch_to(cond_bb);
        let iv = self.b.load_local(i_slot, LoadKind::I64);
        let lim = self.b.imm(bits);
        let lt = self.b.binop(BinOp::Lt, iv, lim);
        self.b.branch_nonzero(lt, body_bb, done_bb);
        self.b.switch_to(body_bb);
        let rv = self.b.load_local(res_slot, LoadKind::I64);
        let cv = self.b.load_local(cur_slot, LoadKind::I64);
        let sh = self.b.binop_imm(BinOp::Shl, rv, 1);
        let bit = self.b.binop_imm(BinOp::And, cv, 1);
        let nr = self.b.binop(BinOp::Or, sh, bit);
        let nc = self.b.binop_imm(BinOp::Shru, cv, 1);
        self.b.store_local(res_slot, nr, StoreKind::I64);
        self.b.store_local(cur_slot, nc, StoreKind::I64);
        let ni = self.b.binop_imm(BinOp::Add, iv, 1);
        self.b.store_local(i_slot, ni, StoreKind::I64);
        self.b.jmp(cond_bb);
        self.b.switch_to(done_bb);
        self.b
            .load_local(res_slot, super::load_kind_for(&self.m.typed.types, res_ty))
    }

    fn emit_funnel_shift(
        &mut self,
        is_left: bool,
        hi_e: &TypedExpr,
        lo_e: &TypedExpr,
        sh_e: &TypedExpr,
        res_ty: TypeId,
    ) -> ValueId {
        let bits = (self.m.typed.types.size_of(res_ty).clamp(1, 8) * 8) as i64;
        let a_raw = self.emit_scalar_expr(hi_e);
        let b_raw = self.emit_scalar_expr(lo_e);
        let sh_raw = self.emit_scalar_expr(sh_e);
        let mask_v = if bits == 64 {
            -1i64
        } else {
            (1i64 << bits) - 1
        };
        let a = if bits < 64 {
            self.b.binop_imm(BinOp::And, a_raw, mask_v)
        } else {
            a_raw
        };
        let b = if bits < 64 {
            self.b.binop_imm(BinOp::And, b_raw, mask_v)
        } else {
            b_raw
        };
        let s = self.b.binop_imm(BinOp::And, sh_raw, bits - 1);
        let slot = self.b.alloc_synthetic_local();
        let sk = super::store_kind_for(&self.m.typed.types, res_ty);
        let lk = super::load_kind_for(&self.m.typed.types, res_ty);
        let z_bb = self.b.new_block();
        let nz_bb = self.b.new_block();
        let m_bb = self.b.new_block();
        self.b.branch_nonzero(s, nz_bb, z_bb);

        self.b.switch_to(z_bb);
        let keep = self.truncate_to_type(if is_left { a } else { b }, res_ty);
        self.b.store_local(slot, keep, sk);
        self.b.jmp(m_bb);

        self.b.switch_to(nz_bb);
        let w_imm = self.b.imm(bits);
        let inv_s = self.b.binop(BinOp::Sub, w_imm, s);
        let combined = if is_left {
            let hi = self.b.binop(BinOp::Shl, a, s);
            let lo = self.b.binop(BinOp::Shru, b, inv_s);
            self.b.binop(BinOp::Or, hi, lo)
        } else {
            let hi = self.b.binop(BinOp::Shl, a, inv_s);
            let lo = self.b.binop(BinOp::Shru, b, s);
            self.b.binop(BinOp::Or, hi, lo)
        };
        let res = self.truncate_to_type(combined, res_ty);
        self.b.store_local(slot, res, sk);
        self.b.jmp(m_bb);

        self.b.switch_to(m_bb);
        self.b.load_local(slot, lk)
    }

    fn emit_sat_arith(
        &mut self,
        kind: C3Builtin,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        res_ty: TypeId,
    ) -> ValueId {
        let (bits, signed) = self.m.typed.types.int_info(res_ty).unwrap_or((32, true));
        let a = self.emit_scalar_expr(lhs);
        let b = self.emit_scalar_expr(rhs);
        let (min_val, max_val) = int_min_max(bits, signed);
        let min_v = self.b.imm(min_val);
        let max_v = self.b.imm(max_val);

        if bits < 64 && kind != C3Builtin::SatShl {
            let wide = match kind {
                C3Builtin::SatAdd => self.b.binop(BinOp::Add, a, b),
                C3Builtin::SatSub => self.b.binop(BinOp::Sub, a, b),
                C3Builtin::SatMul => self.b.binop(BinOp::Mul, a, b),
                _ => unreachable!(),
            };
            let lt_min = self.b.binop(BinOp::Lt, wide, min_v);
            let c1 = self.emit_select_val(lt_min, min_v, wide, TypeId::LONG);
            let gt_max = self.b.binop(BinOp::Gt, c1, max_v);
            let c2 = self.emit_select_val(gt_max, max_v, c1, TypeId::LONG);
            return self.truncate_to_type(c2, res_ty);
        }

        match kind {
            C3Builtin::SatAdd if !signed => {
                let sum = self.b.binop(BinOp::Add, a, b);
                let ovf = self.b.binop(BinOp::Ult, sum, a);
                self.emit_select_val(ovf, max_v, sum, res_ty)
            }
            C3Builtin::SatSub if !signed => {
                let under = self.b.binop(BinOp::Ult, a, b);
                let diff = self.b.binop(BinOp::Sub, a, b);
                self.emit_select_val(under, min_v, diff, res_ty)
            }
            C3Builtin::SatAdd => {
                let sum = self.b.binop(BinOp::Add, a, b);
                let xa = self.b.binop(BinOp::Xor, a, sum);
                let xb = self.b.binop(BinOp::Xor, b, sum);
                let both = self.b.binop(BinOp::And, xa, xb);
                let zero = self.b.imm(0);
                let ovf = self.b.binop(BinOp::Lt, both, zero);
                let a_neg = self.b.binop(BinOp::Lt, a, zero);
                let clamp = self.emit_select_val(a_neg, min_v, max_v, res_ty);
                self.emit_select_val(ovf, clamp, sum, res_ty)
            }
            C3Builtin::SatSub => {
                let diff = self.b.binop(BinOp::Sub, a, b);
                let xab = self.b.binop(BinOp::Xor, a, b);
                let xad = self.b.binop(BinOp::Xor, a, diff);
                let both = self.b.binop(BinOp::And, xab, xad);
                let zero = self.b.imm(0);
                let ovf = self.b.binop(BinOp::Lt, both, zero);
                let a_neg = self.b.binop(BinOp::Lt, a, zero);
                let clamp = self.emit_select_val(a_neg, min_v, max_v, res_ty);
                self.emit_select_val(ovf, clamp, diff, res_ty)
            }
            C3Builtin::SatShl => {
                let zero = self.b.imm(0);
                let w = self.b.imm(i64::from(bits));
                let a_zero = self.b.binop(BinOp::Eq, a, zero);
                let big = self.b.binop(BinOp::Uge, b, w);
                let sh_raw = self.b.binop(BinOp::Shl, a, b);
                let sh = self.truncate_to_type(sh_raw, res_ty);
                let back = if signed {
                    self.b.binop(BinOp::Shr, sh, b)
                } else {
                    self.b.binop(BinOp::Shru, sh, b)
                };
                let lost = self.b.binop(BinOp::Ne, back, a);
                let raw_ovf = self.b.binop(BinOp::Or, big, lost);
                let not_zero = self.b.binop(BinOp::Ne, a_zero, zero);
                let nz = self.b.binop_imm(BinOp::Eq, not_zero, 0);
                let ovf = self.b.binop(BinOp::And, raw_ovf, nz);
                let clamp = if signed {
                    let a_neg = self.b.binop(BinOp::Lt, a, zero);
                    self.emit_select_val(a_neg, min_v, max_v, res_ty)
                } else {
                    max_v
                };
                self.emit_select_val(ovf, clamp, sh, res_ty)
            }
            C3Builtin::SatMul => {
                // 64-bit saturating multiply: check overflow via division when a != 0.
                let slot = self.b.alloc_synthetic_local();
                let sk = super::store_kind_for(&self.m.typed.types, res_ty);
                let lk = super::load_kind_for(&self.m.typed.types, res_ty);
                let zero = self.b.imm(0);
                let prod = self.b.binop(BinOp::Mul, a, b);
                let nz_bb = self.b.new_block();
                let z_bb = self.b.new_block();
                let m_bb = self.b.new_block();
                self.b.branch_nonzero(a, nz_bb, z_bb);

                self.b.switch_to(z_bb);
                self.b.store_local(slot, zero, sk);
                self.b.jmp(m_bb);

                self.b.switch_to(nz_bb);
                let q = if signed {
                    self.b.binop(BinOp::Div, prod, a)
                } else {
                    self.b.binop(BinOp::Divu, prod, a)
                };
                let ovf = self.b.binop(BinOp::Ne, q, b);
                let clamp = if signed {
                    let sign_xor = self.b.binop(BinOp::Xor, a, b);
                    let neg = self.b.binop(BinOp::Lt, sign_xor, zero);
                    self.emit_select_val(neg, min_v, max_v, res_ty)
                } else {
                    max_v
                };
                let r = self.emit_select_val(ovf, clamp, prod, res_ty);
                self.b.store_local(slot, r, sk);
                self.b.jmp(m_bb);

                self.b.switch_to(m_bb);
                self.b.load_local(slot, lk)
            }
            _ => unreachable!(),
        }
    }

    fn emit_overflow_arith(
        &mut self,
        kind: C3Builtin,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        out_ptr: &TypedExpr,
    ) -> ValueId {
        let elem_ty = self.m.typed.types.ptr_elem(out_ptr.ty).unwrap_or(lhs.ty);
        let (bits, signed) = self.m.typed.types.int_info(elem_ty).unwrap_or((32, true));
        let a = self.emit_scalar_expr(lhs);
        let b = self.emit_scalar_expr(rhs);
        let dst = self.emit_scalar_expr(out_ptr);
        let raw = match kind {
            C3Builtin::OverflowAdd => self.b.binop(BinOp::Add, a, b),
            C3Builtin::OverflowSub => self.b.binop(BinOp::Sub, a, b),
            _ => self.b.binop(BinOp::Mul, a, b),
        };
        let wrapped = self.truncate_to_type(raw, elem_ty);
        let sk = super::store_kind_for(&self.m.typed.types, elem_ty);
        self.b.store(dst, wrapped, sk);

        if bits < 64 {
            return self.b.binop(BinOp::Ne, raw, wrapped);
        }
        let zero = self.b.imm(0);
        match (kind, signed) {
            (C3Builtin::OverflowAdd, false) => self.b.binop(BinOp::Ult, wrapped, a),
            (C3Builtin::OverflowSub, false) => self.b.binop(BinOp::Ult, a, b),
            (C3Builtin::OverflowAdd, true) => {
                let xa = self.b.binop(BinOp::Xor, a, wrapped);
                let xb = self.b.binop(BinOp::Xor, b, wrapped);
                let both = self.b.binop(BinOp::And, xa, xb);
                self.b.binop(BinOp::Lt, both, zero)
            }
            (C3Builtin::OverflowSub, true) => {
                let xab = self.b.binop(BinOp::Xor, a, b);
                let xad = self.b.binop(BinOp::Xor, a, wrapped);
                let both = self.b.binop(BinOp::And, xab, xad);
                self.b.binop(BinOp::Lt, both, zero)
            }
            (C3Builtin::OverflowMul, _) => {
                let slot = self.b.alloc_synthetic_local();
                let nz_bb = self.b.new_block();
                let z_bb = self.b.new_block();
                let m_bb = self.b.new_block();
                self.b.branch_nonzero(a, nz_bb, z_bb);
                self.b.switch_to(z_bb);
                self.b.store_local(slot, zero, StoreKind::I8);
                self.b.jmp(m_bb);
                self.b.switch_to(nz_bb);
                let q = if signed {
                    self.b.binop(BinOp::Div, wrapped, a)
                } else {
                    self.b.binop(BinOp::Divu, wrapped, a)
                };
                let ov = self.b.binop(BinOp::Ne, q, b);
                self.b.store_local(slot, ov, StoreKind::I8);
                self.b.jmp(m_bb);
                self.b.switch_to(m_bb);
                self.b.load_local(slot, LoadKind::U8)
            }
            _ => unreachable!(),
        }
    }

    fn scalar_to_bits_if_fp(&mut self, v: ValueId, ty: TypeId) -> ValueId {
        if let Some(bits) = self.m.typed.types.float_bits(ty) {
            let slot = self.b.alloc_synthetic_local();
            if bits == 32 {
                self.b.store_local(slot, v, StoreKind::F32);
                self.b.load_local(slot, LoadKind::U32)
            } else {
                self.b.store_local(slot, v, StoreKind::F64);
                self.b.load_local(slot, LoadKind::I64)
            }
        } else {
            v
        }
    }

    fn bits_to_scalar_if_fp(&mut self, bits: ValueId, ty: TypeId) -> ValueId {
        if let Some(fbits) = self.m.typed.types.float_bits(ty) {
            let slot = self.b.alloc_synthetic_local();
            if fbits == 32 {
                self.b.store_local(slot, bits, StoreKind::I32);
                let out = self.b.load_local(slot, LoadKind::F32);
                self.b.mark_f32(out)
            } else {
                self.b.store_local(slot, bits, StoreKind::I64);
                self.b.load_local(slot, LoadKind::F64)
            }
        } else {
            bits
        }
    }

    fn emit_copysign(&mut self, mag_e: &TypedExpr, sign_e: &TypedExpr, res_ty: TypeId) -> ValueId {
        let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
        let xv = self.emit_scalar_expr(mag_e);
        let yv = self.emit_scalar_expr(sign_e);
        let s1 = self.b.alloc_synthetic_local();
        let s2 = self.b.alloc_synthetic_local();
        if is_f32 {
            self.b.store_local(s1, xv, StoreKind::F32);
            self.b.store_local(s2, yv, StoreKind::F32);
            let xb = self.b.load_local(s1, LoadKind::U32);
            let yb = self.b.load_local(s2, LoadKind::U32);
            let mag = self.b.binop_imm(BinOp::And, xb, 0x7fff_ffffi64);
            let sign = self.b.binop_imm(BinOp::And, yb, 0x8000_0000i64);
            let comb = self.b.binop(BinOp::Or, mag, sign);
            self.b.store_local(s1, comb, StoreKind::I32);
            let out = self.b.load_local(s1, LoadKind::F32);
            self.b.mark_f32(out)
        } else {
            self.b.store_local(s1, xv, StoreKind::F64);
            self.b.store_local(s2, yv, StoreKind::F64);
            let xb = self.b.load_local(s1, LoadKind::I64);
            let yb = self.b.load_local(s2, LoadKind::I64);
            let mag = self.b.binop_imm(BinOp::And, xb, i64::MAX);
            let sign = self.b.binop_imm(BinOp::And, yb, i64::MIN);
            let comb = self.b.binop(BinOp::Or, mag, sign);
            self.b.store_local(s1, comb, StoreKind::I64);
            self.b.load_local(s1, LoadKind::F64)
        }
    }
}

fn int_min_max(bits: u8, signed: bool) -> (i64, i64) {
    if signed {
        match bits {
            8 => (i64::from(i8::MIN), i64::from(i8::MAX)),
            16 => (i64::from(i16::MIN), i64::from(i16::MAX)),
            32 => (i64::from(i32::MIN), i64::from(i32::MAX)),
            _ => (i64::MIN, i64::MAX),
        }
    } else {
        match bits {
            8 => (0, i64::from(u8::MAX)),
            16 => (0, i64::from(u16::MAX)),
            32 => (0, i64::from(u32::MAX)),
            _ => (0, -1i64), // u64::MAX as i64 bit pattern
        }
    }
}
