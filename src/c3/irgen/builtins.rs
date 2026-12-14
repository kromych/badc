//! Lowering C3 `$$builtin` intrinsics onto badc SSA instructions.

use alloc::vec::Vec;

use crate::c5::ir::{
    ArgWidths, AtomicRmwOp, BinOp, BitCountOp, FpCastKind, FpMask, LoadKind, MemOrder, StoreKind,
    ValueId,
};
use crate::c5::op::Intrinsic;

use super::stmt::FuncIrGen;
use crate::c3::hir::{C3Builtin, TypedExpr};
use crate::c3::types::TypeId;

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn emit_builtin(
        &mut self,
        kind: C3Builtin,
        args: &[TypedExpr],
        res_ty: TypeId,
    ) -> ValueId {
        if self.terminated {
            return 0;
        }
        let min_args = builtin_min_args(kind);
        if args.len() < min_args {
            return self.emit_zero_scalar(res_ty);
        }
        let mut vals = Vec::with_capacity(min_args);
        for a in &args[..min_args] {
            let v = self.emit_scalar_expr(a);
            if self.terminated {
                return 0;
            }
            vals.push(v);
        }
        match kind {
            C3Builtin::Trap => {
                self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
                0
            }
            C3Builtin::Memcpy | C3Builtin::Memmove => {
                let cname = if kind == C3Builtin::Memcpy {
                    "memcpy"
                } else {
                    "memmove"
                };
                self.m.emit_named_c_call(
                    &mut self.b,
                    cname,
                    &[TypeId::VOID_PTR, TypeId::VOID_PTR, TypeId::USZ],
                    TypeId::VOID_PTR,
                    false,
                    alloc::vec![vals[0], vals[1], vals[2]],
                    FpMask::EMPTY,
                    None,
                )
            }
            C3Builtin::Memset => self.m.emit_named_c_call(
                &mut self.b,
                "memset",
                &[TypeId::VOID_PTR, TypeId::INT, TypeId::USZ],
                TypeId::VOID_PTR,
                false,
                alloc::vec![vals[0], vals[1], vals[2]],
                FpMask::EMPTY,
                None,
            ),
            C3Builtin::Abs => self.emit_abs(vals[0], res_ty),
            C3Builtin::Min | C3Builtin::Max => {
                self.emit_minmax(kind == C3Builtin::Min, vals[0], vals[1], res_ty)
            }
            C3Builtin::Sqrt | C3Builtin::Floor | C3Builtin::Ceil | C3Builtin::Trunc => {
                let fk = self.m.typed.types.float_kind(res_ty);
                let is_half = fk.is_some_and(|k| k.is_half());
                let v = if let Some(k) = fk
                    && k.is_half()
                {
                    self.emit_half_to_f32(vals[0], k.is_bfloat())
                } else {
                    vals[0]
                };
                let is_f32 = is_half || self.m.typed.types.float_bits(res_ty) == Some(32);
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
                let r = if is_f32 { self.b.mark_f32(r) } else { r };
                if let Some(k) = fk
                    && k.is_half()
                {
                    self.emit_f32_to_half(r, k.is_bfloat())
                } else {
                    r
                }
            }
            C3Builtin::Round => self.emit_fp_unary_libm("round", "roundf", vals[0], res_ty),
            C3Builtin::Roundeven | C3Builtin::Rint => {
                self.emit_fp_unary_libm("rint", "rintf", vals[0], res_ty)
            }
            C3Builtin::Sin => self.emit_fp_unary_libm("sin", "sinf", vals[0], res_ty),
            C3Builtin::Cos => self.emit_fp_unary_libm("cos", "cosf", vals[0], res_ty),
            C3Builtin::Tan => self.emit_fp_unary_libm("tan", "tanf", vals[0], res_ty),
            C3Builtin::Asin => self.emit_fp_unary_libm("asin", "asinf", vals[0], res_ty),
            C3Builtin::Acos => self.emit_fp_unary_libm("acos", "acosf", vals[0], res_ty),
            C3Builtin::Atan => self.emit_fp_unary_libm("atan", "atanf", vals[0], res_ty),
            C3Builtin::Sinh => self.emit_fp_unary_libm("sinh", "sinhf", vals[0], res_ty),
            C3Builtin::Cosh => self.emit_fp_unary_libm("cosh", "coshf", vals[0], res_ty),
            C3Builtin::Tanh => self.emit_fp_unary_libm("tanh", "tanhf", vals[0], res_ty),
            C3Builtin::Exp => self.emit_fp_unary_libm("exp", "expf", vals[0], res_ty),
            C3Builtin::Exp2 => self.emit_fp_unary_libm("exp2", "exp2f", vals[0], res_ty),
            C3Builtin::Exp10 => self.emit_exp10(vals[0], res_ty),
            C3Builtin::Log => self.emit_fp_unary_libm("log", "logf", vals[0], res_ty),
            C3Builtin::Log2 => self.emit_fp_unary_libm("log2", "log2f", vals[0], res_ty),
            C3Builtin::Log10 => self.emit_fp_unary_libm("log10", "log10f", vals[0], res_ty),
            C3Builtin::Copysign => self.emit_copysign(vals[0], vals[1], res_ty),
            C3Builtin::Mod => {
                if self.m.typed.types.is_float(res_ty) {
                    self.emit_fp_binary_libm("fmod", "fmodf", vals[0], vals[1], res_ty)
                } else {
                    let (_, signed) = self.m.typed.types.int_info(res_ty).unwrap_or((32, true));
                    let op = if signed { BinOp::Mod } else { BinOp::Modu };
                    let r = self.b.binop(op, vals[0], vals[1]);
                    self.truncate_to_type(r, res_ty)
                }
            }
            C3Builtin::Pow => self.emit_fp_binary_libm("pow", "powf", vals[0], vals[1], res_ty),
            C3Builtin::Fma => {
                if let Some(fk) = self.m.typed.types.float_kind(res_ty)
                    && fk.is_half()
                {
                    let a = self.emit_half_to_f32(vals[0], fk.is_bfloat());
                    let b = self.emit_half_to_f32(vals[1], fk.is_bfloat());
                    let c = self.emit_half_to_f32(vals[2], fk.is_bfloat());
                    let r = self.b.fma(a, b, c, true, false);
                    let r = self.b.mark_f32(r);
                    return self.emit_f32_to_half(r, fk.is_bfloat());
                }
                let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
                let r = self.b.fma(vals[0], vals[1], vals[2], is_f32, false);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            C3Builtin::Clz | C3Builtin::Ctz | C3Builtin::Popcount => {
                let v = vals[0];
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
                let sz = self.m.typed.types.size_of(res_ty);
                if sz <= 1 {
                    self.truncate_to_type(vals[0], res_ty)
                } else {
                    let swapped = self.b.bswap(vals[0], sz.clamp(2, 8) as u8);
                    self.truncate_to_type(swapped, res_ty)
                }
            }
            C3Builtin::Bitreverse => self.emit_bitreverse(vals[0], res_ty),
            C3Builtin::Fshl | C3Builtin::Fshr => {
                self.emit_funnel_shift(kind == C3Builtin::Fshl, vals[0], vals[1], vals[2], res_ty)
            }
            C3Builtin::SatAdd | C3Builtin::SatSub | C3Builtin::SatMul | C3Builtin::SatShl => {
                self.emit_sat_arith(kind, vals[0], vals[1], res_ty)
            }
            C3Builtin::OverflowAdd | C3Builtin::OverflowSub | C3Builtin::OverflowMul => {
                let elem_ty = self
                    .m
                    .typed
                    .types
                    .ptr_elem(args[2].ty)
                    .unwrap_or(args[0].ty);
                self.emit_overflow_arith(kind, vals[0], vals[1], vals[2], elem_ty)
            }
            C3Builtin::AtomicLoad => {
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                let bits = self.b.atomic_load(vals[0], width, MemOrder::SeqCst);
                self.bits_to_scalar_if_fp(bits, res_ty)
            }
            C3Builtin::AtomicStore => {
                let val_bits = self.scalar_to_bits_if_fp(vals[1], args[1].ty);
                let width = self.m.typed.types.size_of(args[1].ty).clamp(1, 8) as u8;
                self.b
                    .atomic_store(vals[0], val_bits, width, MemOrder::SeqCst)
            }
            C3Builtin::AtomicFetchAdd
            | C3Builtin::AtomicFetchSub
            | C3Builtin::AtomicFetchAnd
            | C3Builtin::AtomicFetchOr
            | C3Builtin::AtomicFetchXor
            | C3Builtin::AtomicFetchXchg => {
                let ptr = vals[0];
                let val = vals[1];
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                if self.m.typed.types.is_float(res_ty) {
                    if matches!(kind, C3Builtin::AtomicFetchXchg) {
                        let vb = self.scalar_to_bits_if_fp(val, res_ty);
                        let old_b =
                            self.b
                                .atomic_rmw(AtomicRmwOp::Xchg, ptr, vb, width, MemOrder::SeqCst);
                        return self.bits_to_scalar_if_fp(old_b, res_ty);
                    }
                    let fk = self.m.typed.types.float_kind(res_ty);
                    let is_half = fk.is_some_and(|k| k.is_half());
                    let is_f32 = is_half || self.m.typed.types.float_bits(res_ty) == Some(32);
                    let fop = match kind {
                        C3Builtin::AtomicFetchSub => BinOp::Fsub,
                        _ => BinOp::Fadd,
                    };
                    let ptr_slot = self.b.alloc_synthetic_local();
                    let val_slot = self.b.alloc_synthetic_local();
                    let out_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(ptr_slot, ptr, StoreKind::I64);
                    let val_fp = if let Some(k) = fk
                        && k.is_half()
                    {
                        self.emit_half_to_f32(val, k.is_bfloat())
                    } else {
                        val
                    };
                    let fsk = if is_f32 {
                        StoreKind::F32
                    } else {
                        StoreKind::F64
                    };
                    let flk = if is_f32 { LoadKind::F32 } else { LoadKind::F64 };
                    self.b.store_local(val_slot, val_fp, fsk);
                    let loop_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.jmp(loop_bb);
                    self.b.switch_to(loop_bb);
                    let p = self.b.load_local(ptr_slot, LoadKind::I64);
                    let old_bits = self.b.atomic_load(p, width, MemOrder::SeqCst);
                    let old_fp = if let Some(k) = fk
                        && k.is_half()
                    {
                        self.emit_half_to_f32(old_bits, k.is_bfloat())
                    } else {
                        self.bits_to_scalar_if_fp(old_bits, res_ty)
                    };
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
                    let new_bits = if let Some(k) = fk
                        && k.is_half()
                    {
                        self.emit_f32_to_half(new_fp, k.is_bfloat())
                    } else {
                        self.scalar_to_bits_if_fp(new_fp, res_ty)
                    };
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
                let raw = self.b.atomic_rmw(op, ptr, val, width, MemOrder::SeqCst);
                self.truncate_to_type(raw, res_ty)
            }
            C3Builtin::AtomicCas => {
                let exp_bits = self.scalar_to_bits_if_fp(vals[1], res_ty);
                let des_bits = self.scalar_to_bits_if_fp(vals[2], res_ty);
                let width = self.m.typed.types.size_of(res_ty).clamp(1, 8) as u8;
                let prev = self
                    .b
                    .atomic_cas(vals[0], exp_bits, des_bits, width, MemOrder::SeqCst);
                self.bits_to_scalar_if_fp(prev, res_ty)
            }
            C3Builtin::AtomicFence => {
                self.b
                    .intrinsic(Intrinsic::AtomicThreadFence as i64, Vec::new());
                self.b.imm(0)
            }
            C3Builtin::FrameAddress => self.b.intrinsic(Intrinsic::FrameAddress as i64, Vec::new()),
            C3Builtin::Sysclock => self.emit_sysclock(),
            C3Builtin::Syscall => self.emit_syscall(vals),
            C3Builtin::GetRoundingMode => self.emit_get_rounding_mode(),
            C3Builtin::SetRoundingMode => self.emit_set_rounding_mode(vals[0]),
            C3Builtin::TypeidSize
            | C3Builtin::TypeidKind
            | C3Builtin::TypeidLen
            | C3Builtin::TypeidInner
            | C3Builtin::TypeidParent => self.emit_typeid_prop(kind, vals[0]),
            C3Builtin::TypeidNames | C3Builtin::FaultDescription => self.b.imm(0),
        }
    }

    pub(crate) fn emit_typeid_lookup(&mut self, tid_val: ValueId) -> ValueId {
        let (table_off, count, default_off) = self.m.ensure_type_meta_table();
        let base = self.b.imm_data(table_off);
        let end = self.b.imm_data(default_off);
        if count == 0 {
            return end;
        }
        let ptr_slot = self.b.alloc_synthetic_local();
        self.b.store_local(ptr_slot, base, StoreKind::I64);
        let loop_bb = self.b.new_block();
        let check_bb = self.b.new_block();
        let step_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.jmp(loop_bb);

        self.b.switch_to(loop_bb);
        let cur = self.b.load_local(ptr_slot, LoadKind::I64);
        let at_end = self.b.binop(BinOp::Eq, cur, end);
        self.b.branch_nonzero(at_end, done_bb, check_bb);

        self.b.switch_to(check_bb);
        let entry_tid = self.b.load(cur, LoadKind::I64);
        let matched = self.b.binop(BinOp::Eq, entry_tid, tid_val);
        self.b.branch_nonzero(matched, done_bb, step_bb);

        self.b.switch_to(step_bb);
        let next = self.b.binop_imm(BinOp::Add, cur, 64);
        self.b.store_local(ptr_slot, next, StoreKind::I64);
        self.b.jmp(loop_bb);

        self.b.switch_to(done_bb);
        self.b.load_local(ptr_slot, LoadKind::I64)
    }

    pub(crate) fn emit_typeid_prop(&mut self, kind: C3Builtin, tid_val: ValueId) -> ValueId {
        let entry = self.emit_typeid_lookup(tid_val);
        let (off, lk) = match kind {
            C3Builtin::TypeidSize => (8, LoadKind::I64),
            C3Builtin::TypeidKind => (16, LoadKind::U8),
            C3Builtin::TypeidLen => (24, LoadKind::I64),
            C3Builtin::TypeidInner => (32, LoadKind::I64),
            C3Builtin::TypeidParent => (40, LoadKind::I64),
            _ => return self.b.imm(0),
        };
        let addr = self.b.binop_imm(BinOp::Add, entry, off);
        self.b.load(addr, lk)
    }

    pub(crate) fn emit_typeid_names(&mut self, args: &[TypedExpr], dst: ValueId) {
        let psz = self.m.ptr_size() as i64;
        let ptr_lk = self.m.ptr_load_kind();
        let ptr_sk = self.m.ptr_store_kind();
        let Some(arg) = args.first() else {
            let zero = self.b.imm(0);
            self.b.store(dst, zero, ptr_sk);
            let dst_len = self.b.binop_imm(BinOp::Add, dst, psz);
            self.b.store(dst_len, zero, ptr_sk);
            return;
        };
        let tid_val = self.emit_scalar_expr(arg);
        if self.terminated {
            return;
        }
        let entry = self.emit_typeid_lookup(tid_val);
        let ptr_addr = self.b.binop_imm(BinOp::Add, entry, 48);
        let len_addr = self.b.binop_imm(BinOp::Add, entry, 56);
        let sptr = self.b.load(ptr_addr, ptr_lk);
        let slen = self.b.load(len_addr, LoadKind::I64);
        self.b.store(dst, sptr, ptr_sk);
        let dst_len = self.b.binop_imm(BinOp::Add, dst, psz);
        self.b.store(dst_len, slen, ptr_sk);
    }

    pub(crate) fn emit_fault_description(&mut self, args: &[TypedExpr], dst: ValueId) {
        let psz = self.m.ptr_size() as i64;
        let ptr_lk = self.m.ptr_load_kind();
        let ptr_sk = self.m.ptr_store_kind();
        let Some(arg) = args.first() else {
            let zero = self.b.imm(0);
            self.b.store(dst, zero, ptr_sk);
            let dst_len = self.b.binop_imm(BinOp::Add, dst, psz);
            self.b.store(dst_len, zero, ptr_sk);
            return;
        };
        let fval = self.emit_scalar_expr(arg);
        if self.terminated {
            return;
        }
        let (table_off, count, default_off) = self.m.ensure_fault_desc_table();
        let base = self.b.imm_data(table_off);
        let end = self.b.imm_data(default_off);
        let entry = if count == 0 {
            end
        } else {
            let cur_slot = self.b.alloc_synthetic_local();
            let res_slot = self.b.alloc_synthetic_local();
            self.b.store_local(cur_slot, base, StoreKind::I64);
            self.b.store_local(res_slot, end, StoreKind::I64);

            let loop_bb = self.b.new_block();
            let check_bb = self.b.new_block();
            let hit_bb = self.b.new_block();
            let step_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.jmp(loop_bb);

            self.b.switch_to(loop_bb);
            let cur = self.b.load_local(cur_slot, LoadKind::I64);
            let in_bounds = self.b.binop(BinOp::Ult, cur, end);
            self.b.branch_nonzero(in_bounds, check_bb, done_bb);

            self.b.switch_to(check_bb);
            let k = self.b.load(cur, LoadKind::I64);
            let eq = self.b.binop(BinOp::Eq, k, fval);
            self.b.branch_nonzero(eq, hit_bb, step_bb);

            self.b.switch_to(hit_bb);
            self.b.store_local(res_slot, cur, StoreKind::I64);
            self.b.jmp(done_bb);

            self.b.switch_to(step_bb);
            let next = self.b.binop_imm(BinOp::Add, cur, 24);
            self.b.store_local(cur_slot, next, StoreKind::I64);
            self.b.jmp(loop_bb);

            self.b.switch_to(done_bb);
            self.b.load_local(res_slot, LoadKind::I64)
        };
        let ptr_addr = self.b.binop_imm(BinOp::Add, entry, 8);
        let len_addr = self.b.binop_imm(BinOp::Add, entry, 16);
        let sptr = self.b.load(ptr_addr, ptr_lk);
        let slen = self.b.load(len_addr, LoadKind::I64);
        self.b.store(dst, sptr, ptr_sk);
        let dst_len = self.b.binop_imm(BinOp::Add, dst, psz);
        self.b.store(dst_len, slen, ptr_sk);
    }

    pub(crate) fn emit_typeid_is_subtype_of(
        &mut self,
        sub_tid: ValueId,
        target_tid: ValueId,
    ) -> ValueId {
        let void_tid = self.m.typed.types.stable_typeid(TypeId::VOID) as i64;
        let cur_slot = self.b.alloc_synthetic_local();
        let res_slot = self.b.alloc_synthetic_local();
        self.b.store_local(cur_slot, sub_tid, StoreKind::I64);
        let zero = self.b.imm(0);
        self.b.store_local(res_slot, zero, StoreKind::I64);

        let loop_bb = self.b.new_block();
        let non_match_bb = self.b.new_block();
        let step_bb = self.b.new_block();
        let hit_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.jmp(loop_bb);

        self.b.switch_to(loop_bb);
        let cur = self.b.load_local(cur_slot, LoadKind::I64);
        let eq = self.b.binop(BinOp::Eq, cur, target_tid);
        self.b.branch_nonzero(eq, hit_bb, non_match_bb);

        self.b.switch_to(non_match_bb);
        let is_zero = self.b.binop_imm(BinOp::Eq, cur, 0);
        let is_void = self.b.binop_imm(BinOp::Eq, cur, void_tid);
        let stop = self.b.binop(BinOp::Or, is_zero, is_void);
        self.b.branch_nonzero(stop, done_bb, step_bb);

        self.b.switch_to(step_bb);
        let parent = self.emit_typeid_prop(C3Builtin::TypeidParent, cur);
        let same = self.b.binop(BinOp::Eq, parent, cur);
        let p_zero = self.b.binop_imm(BinOp::Eq, parent, 0);
        let p_void = self.b.binop_imm(BinOp::Eq, parent, void_tid);
        let p_end = self.b.binop(BinOp::Or, p_zero, p_void);
        let stop_step = self.b.binop(BinOp::Or, same, p_end);
        self.b.store_local(cur_slot, parent, StoreKind::I64);
        self.b.branch_nonzero(stop_step, done_bb, loop_bb);

        self.b.switch_to(hit_bb);
        let one = self.b.imm(1);
        self.b.store_local(res_slot, one, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        self.b.load_local(res_slot, LoadKind::I64)
    }

    fn emit_abs(&mut self, v: ValueId, res_ty: TypeId) -> ValueId {
        if let Some(fb) = self.m.typed.types.float_bits(res_ty) {
            if fb == 16 {
                return self.b.binop_imm(BinOp::And, v, 0x7fff);
            }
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

    fn emit_minmax(&mut self, is_min: bool, a: ValueId, b: ValueId, res_ty: TypeId) -> ValueId {
        if let Some(fk) = self.m.typed.types.float_kind(res_ty)
            && fk.is_half()
        {
            let af = self.emit_half_to_f32(a, fk.is_bfloat());
            let bf = self.emit_half_to_f32(b, fk.is_bfloat());
            let cond = self
                .b
                .binop(if is_min { BinOp::Flt } else { BinOp::Fgt }, af, bf);
            return self.emit_select_val(cond, a, b, res_ty);
        }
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

    pub(crate) fn emit_select_val(
        &mut self,
        cond: ValueId,
        tv: ValueId,
        fv: ValueId,
        ty: TypeId,
    ) -> ValueId {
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
        v: ValueId,
        res_ty: TypeId,
    ) -> ValueId {
        if let Some(fk) = self.m.typed.types.float_kind(res_ty)
            && fk.is_half()
        {
            let f32_v = self.emit_half_to_f32(v, fk.is_bfloat());
            let r = self.emit_fp_unary_libm(f64_name, f32_name, f32_v, TypeId::FLOAT);
            return self.emit_f32_to_half(r, fk.is_bfloat());
        }
        let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
        let cname = if is_f32 { f32_name } else { f64_name };
        let mut mask = FpMask::EMPTY;
        mask.set(0);
        let r = self.m.emit_named_c_call(
            &mut self.b,
            cname,
            &[res_ty],
            res_ty,
            false,
            alloc::vec![v],
            mask,
            None,
        );
        if is_f32 { self.b.mark_f32(r) } else { r }
    }

    fn emit_fp_binary_libm(
        &mut self,
        f64_name: &str,
        f32_name: &str,
        a: ValueId,
        b: ValueId,
        res_ty: TypeId,
    ) -> ValueId {
        if let Some(fk) = self.m.typed.types.float_kind(res_ty)
            && fk.is_half()
        {
            let af = self.emit_half_to_f32(a, fk.is_bfloat());
            let bf = self.emit_half_to_f32(b, fk.is_bfloat());
            let r = self.emit_fp_binary_libm(f64_name, f32_name, af, bf, TypeId::FLOAT);
            return self.emit_f32_to_half(r, fk.is_bfloat());
        }
        let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
        let cname = if is_f32 { f32_name } else { f64_name };
        let mut mask = FpMask::EMPTY;
        mask.set(0);
        mask.set(1);
        let r = self.m.emit_named_c_call(
            &mut self.b,
            cname,
            &[res_ty, res_ty],
            res_ty,
            false,
            alloc::vec![a, b],
            mask,
            None,
        );
        if is_f32 { self.b.mark_f32(r) } else { r }
    }

    fn emit_exp10(&mut self, x: ValueId, res_ty: TypeId) -> ValueId {
        if let Some(fk) = self.m.typed.types.float_kind(res_ty)
            && fk.is_half()
        {
            let xf = self.emit_half_to_f32(x, fk.is_bfloat());
            let r = self.emit_exp10(xf, TypeId::FLOAT);
            return self.emit_f32_to_half(r, fk.is_bfloat());
        }
        let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
        let ten = if is_f32 {
            self.b.imm_f32(10.0f32.to_bits())
        } else {
            let bits = self.b.imm(10.0f64.to_bits() as i64);
            self.b.fp_cast(FpCastKind::BitsFp, bits)
        };
        let cname = if is_f32 { "powf" } else { "pow" };
        let mut mask = FpMask::EMPTY;
        mask.set(0);
        mask.set(1);
        let r = self.m.emit_named_c_call(
            &mut self.b,
            cname,
            &[res_ty, res_ty],
            res_ty,
            false,
            alloc::vec![ten, x],
            mask,
            None,
        );
        if is_f32 { self.b.mark_f32(r) } else { r }
    }

    fn emit_bitreverse(&mut self, v: ValueId, res_ty: TypeId) -> ValueId {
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
        a_raw: ValueId,
        b_raw: ValueId,
        sh_raw: ValueId,
        res_ty: TypeId,
    ) -> ValueId {
        let bits = (self.m.typed.types.size_of(res_ty).clamp(1, 8) * 8) as i64;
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
        a: ValueId,
        b: ValueId,
        res_ty: TypeId,
    ) -> ValueId {
        let (bits, signed) = self.m.typed.types.int_info(res_ty).unwrap_or((32, true));
        let (min_val, max_val) = int_min_max(bits, signed);
        let min_v = self.b.imm(min_val);
        let max_v = self.b.imm(max_val);

        if bits < 64 && kind != C3Builtin::SatShl {
            if !signed {
                let out = match kind {
                    C3Builtin::SatSub => {
                        let under = self.b.binop(BinOp::Ult, a, b);
                        let diff = self.b.binop(BinOp::Sub, a, b);
                        self.emit_select_val(under, min_v, diff, TypeId::ULONG)
                    }
                    C3Builtin::SatAdd => {
                        let wide = self.b.binop(BinOp::Add, a, b);
                        let ovf = self.b.binop(BinOp::Ugt, wide, max_v);
                        self.emit_select_val(ovf, max_v, wide, TypeId::ULONG)
                    }
                    C3Builtin::SatMul => {
                        let wide = self.b.binop(BinOp::Mul, a, b);
                        let ovf = self.b.binop(BinOp::Ugt, wide, max_v);
                        self.emit_select_val(ovf, max_v, wide, TypeId::ULONG)
                    }
                    _ => unreachable!(),
                };
                return self.truncate_to_type(out, res_ty);
            }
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
                if signed {
                    // Guard `i64::MIN / -1` (SIGFPE on x86_64, silent wrap on AArch64):
                    // `(-1) * i64::MIN` overflows signed 64-bit to `i64::MAX`.
                    let a_neg1 = self.b.binop_imm(BinOp::Eq, a, -1);
                    let b_min = self.b.binop(BinOp::Eq, b, min_v);
                    let is_min_neg1 = self.b.binop(BinOp::And, a_neg1, b_min);
                    let min_bb = self.b.new_block();
                    let div_bb = self.b.new_block();
                    self.b.branch_nonzero(is_min_neg1, min_bb, div_bb);
                    self.b.switch_to(min_bb);
                    self.b.store_local(slot, max_v, sk);
                    self.b.jmp(m_bb);
                    self.b.switch_to(div_bb);
                }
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
        a: ValueId,
        b: ValueId,
        dst: ValueId,
        elem_ty: TypeId,
    ) -> ValueId {
        let (bits, signed) = self.m.typed.types.int_info(elem_ty).unwrap_or((32, true));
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
                if signed {
                    // Guard `i64::MIN / -1` (SIGFPE on x86_64, silent wrap on AArch64):
                    // `(-1) * i64::MIN` overflows signed 64-bit -> return `true` (1).
                    let a_neg1 = self.b.binop_imm(BinOp::Eq, a, -1);
                    let min_i64 = self.b.imm(i64::MIN);
                    let b_min = self.b.binop(BinOp::Eq, b, min_i64);
                    let is_min_neg1 = self.b.binop(BinOp::And, a_neg1, b_min);
                    let min_bb = self.b.new_block();
                    let div_bb = self.b.new_block();
                    self.b.branch_nonzero(is_min_neg1, min_bb, div_bb);
                    self.b.switch_to(min_bb);
                    let one = self.b.imm(1);
                    self.b.store_local(slot, one, StoreKind::I8);
                    self.b.jmp(m_bb);
                    self.b.switch_to(div_bb);
                }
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
            if bits == 16 {
                return v;
            }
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
            if fbits == 16 {
                return bits;
            }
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
            self.truncate_to_type(bits, ty)
        }
    }

    fn emit_copysign(&mut self, xv: ValueId, yv: ValueId, res_ty: TypeId) -> ValueId {
        if self.m.typed.types.float_bits(res_ty) == Some(16) {
            let mag = self.b.binop_imm(BinOp::And, xv, 0x7fff);
            let sign = self.b.binop_imm(BinOp::And, yv, 0x8000);
            return self.b.binop(BinOp::Or, mag, sign);
        }
        let is_f32 = self.m.typed.types.float_bits(res_ty) == Some(32);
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

    fn target_fe_rounding_consts(&self) -> (i64, i64, i64, i64) {
        use crate::c5::Target;
        // (FE_TOWARDZERO, FE_TONEAREST, FE_UPWARD, FE_DOWNWARD)
        match self.m.target {
            Target::MacOSAarch64 | Target::LinuxAarch64 => {
                (0x00c0_0000, 0x0000_0000, 0x0040_0000, 0x0080_0000)
            }
            Target::WindowsX64 => (0x0300, 0x0000, 0x0200, 0x0100),
            _ => (0x0c00, 0x0000, 0x0800, 0x0400),
        }
    }

    /// `$$syscall(number, args...)` through the C library's variadic
    /// `syscall`, as c3c's C backend lowers it: on failure it returns -1
    /// and sets `errno` where the instruction itself returns `-errno`.
    fn emit_syscall(&mut self, vals: Vec<ValueId>) -> ValueId {
        let bidx = self
            .m
            .ensure_named_libc_binding("syscall", &[TypeId::LONG], TypeId::LONG, true);
        let n = vals.len();
        let call = self.b.call_ext(bidx, vals, FpMask::EMPTY, false);
        let mut widths = ArgWidths::default();
        for i in 0..n {
            widths.set(i, 8);
        }
        self.b.set_call_arg_widths(call, widths);
        call
    }

    fn emit_sysclock(&mut self) -> ValueId {
        use crate::c5::Target;
        match self.m.target {
            Target::MacOSAarch64 => {
                let bidx = self.m.ensure_named_libc_binding(
                    "mach_absolute_time",
                    &[],
                    TypeId::ULONG,
                    false,
                );
                self.b.call_ext(bidx, Vec::new(), FpMask::EMPTY, false)
            }
            Target::LinuxAarch64
            | Target::LinuxX64
            | Target::Wasm32
            | Target::Wasm32Wasi
            | Target::Wasm64
            | Target::Wasm64Wasi => {
                let ts_slot = self.b.alloc_synthetic_struct(16, 8);
                let ts_addr = self.b.local_addr(ts_slot);
                let clk_id = self.b.imm(1); // CLOCK_MONOTONIC
                let _ = self.m.emit_named_c_call(
                    &mut self.b,
                    "clock_gettime",
                    &[TypeId::INT, TypeId::VOID_PTR],
                    TypeId::INT,
                    false,
                    alloc::vec![clk_id, ts_addr],
                    FpMask::EMPTY,
                    None,
                );
                let sec = self.b.load(ts_addr, LoadKind::I64);
                let nsec_addr = self.b.binop_imm(BinOp::Add, ts_addr, 8);
                let nsec_lk = if self.m.target.long_width_bytes() == 4 {
                    LoadKind::I32
                } else {
                    LoadKind::I64
                };
                let nsec = self.b.load(nsec_addr, nsec_lk);
                let sec_ns = self.b.binop_imm(BinOp::Mul, sec, 1_000_000_000);
                self.b.binop(BinOp::Add, sec_ns, nsec)
            }
            Target::WindowsX64 | Target::WindowsAarch64 => {
                let bidx = self
                    .m
                    .ensure_named_libc_binding("clock", &[], TypeId::LONG, false);
                self.b.call_ext(bidx, Vec::new(), FpMask::EMPTY, false)
            }
        }
    }

    fn emit_get_rounding_mode(&mut self) -> ValueId {
        let raw = self.m.emit_named_c_call(
            &mut self.b,
            "fegetround",
            &[],
            TypeId::INT,
            false,
            Vec::new(),
            FpMask::EMPTY,
            None,
        );
        let (fe_zero, fe_near, fe_up, fe_down) = self.target_fe_rounding_consts();
        let mut res = self.b.imm(-1);
        for (fe_code, c3_code) in [(fe_down, 3i64), (fe_up, 2), (fe_near, 1), (fe_zero, 0)] {
            let eq = self.b.binop_imm(BinOp::Eq, raw, fe_code);
            let cv = self.b.imm(c3_code);
            res = self.emit_select_val(eq, cv, res, TypeId::INT);
        }
        res
    }

    fn emit_set_rounding_mode(&mut self, mode: ValueId) -> ValueId {
        let (fe_zero, fe_near, fe_up, fe_down) = self.target_fe_rounding_consts();
        let mut fe = self.b.imm(fe_near);
        for (c3_code, fe_code) in [(0i64, fe_zero), (1, fe_near), (2, fe_up), (3, fe_down)] {
            let eq = self.b.binop_imm(BinOp::Eq, mode, c3_code);
            let fv = self.b.imm(fe_code);
            fe = self.emit_select_val(eq, fv, fe, TypeId::INT);
        }
        self.m.emit_named_c_call(
            &mut self.b,
            "fesetround",
            &[TypeId::INT],
            TypeId::INT,
            false,
            alloc::vec![fe],
            FpMask::EMPTY,
            None,
        )
    }

    pub(crate) fn emit_i128_builtin(
        &mut self,
        kind: C3Builtin,
        args: &[TypedExpr],
        res_ty: TypeId,
        dst: ValueId,
    ) {
        if self.terminated || args.is_empty() {
            return;
        }
        let a_addr = self.emit_aggregate_addr(&args[0]);
        if self.terminated {
            return;
        }
        let (lo, hi) = self.load_i128_addr(a_addr);
        let zero = self.b.imm(0);
        match kind {
            C3Builtin::Clz => {
                let hi_nz = self.b.binop_imm(BinOp::Ne, hi, 0);
                let hi_clz = self.b.bit_count(BitCountOp::Clz, hi, 8);
                let lo_clz = self.b.bit_count(BitCountOp::Clz, lo, 8);
                let lo_plus = self.b.binop_imm(BinOp::Add, lo_clz, 64);
                let cnt = self.emit_select_val(hi_nz, hi_clz, lo_plus, TypeId::ULONG);
                self.store_i128(dst, cnt, zero);
            }
            C3Builtin::Ctz => {
                let lo_nz = self.b.binop_imm(BinOp::Ne, lo, 0);
                let lo_ctz = self.b.bit_count(BitCountOp::Ctz, lo, 8);
                let hi_ctz = self.b.bit_count(BitCountOp::Ctz, hi, 8);
                let hi_plus = self.b.binop_imm(BinOp::Add, hi_ctz, 64);
                let cnt = self.emit_select_val(lo_nz, lo_ctz, hi_plus, TypeId::ULONG);
                self.store_i128(dst, cnt, zero);
            }
            C3Builtin::Popcount => {
                let lo_p = self.b.bit_count(BitCountOp::Popcount, lo, 8);
                let hi_p = self.b.bit_count(BitCountOp::Popcount, hi, 8);
                let cnt = self.b.binop(BinOp::Add, lo_p, hi_p);
                self.store_i128(dst, cnt, zero);
            }
            C3Builtin::Bswap => {
                let new_lo = self.b.bswap(hi, 8);
                let new_hi = self.b.bswap(lo, 8);
                self.store_i128(dst, new_lo, new_hi);
            }
            C3Builtin::Bitreverse => {
                let new_lo = self.emit_bitreverse(hi, TypeId::ULONG);
                let new_hi = self.emit_bitreverse(lo, TypeId::ULONG);
                self.store_i128(dst, new_lo, new_hi);
            }
            C3Builtin::Abs => {
                let signed = self.m.typed.types.int_info(res_ty).is_some_and(|(_, s)| s);
                if signed {
                    let is_neg = self.b.binop(BinOp::Lt, hi, zero);
                    let (nlo, nhi) = self.emit_i128_binop_pair(
                        crate::c3::ast::BinaryOp::Sub,
                        zero,
                        zero,
                        lo,
                        hi,
                        res_ty,
                    );
                    let rlo = self.emit_select_val(is_neg, nlo, lo, TypeId::ULONG);
                    let rhi = self.emit_select_val(is_neg, nhi, hi, TypeId::ULONG);
                    self.store_i128(dst, rlo, rhi);
                } else {
                    self.store_i128(dst, lo, hi);
                }
            }
            C3Builtin::Min | C3Builtin::Max if args.len() >= 2 => {
                let b_addr = self.emit_aggregate_addr(&args[1]);
                if self.terminated {
                    return;
                }
                let cmp_op = if kind == C3Builtin::Min {
                    crate::c3::ast::BinaryOp::Lt
                } else {
                    crate::c3::ast::BinaryOp::Gt
                };
                let (blo, bhi) = self.load_i128_addr(b_addr);
                let take_a = self.emit_i128_cmp_addrs(cmp_op, a_addr, b_addr, res_ty);
                let rlo = self.emit_select_val(take_a, lo, blo, TypeId::ULONG);
                let rhi = self.emit_select_val(take_a, hi, bhi, TypeId::ULONG);
                self.store_i128(dst, rlo, rhi);
            }
            _ => {
                self.store_i128(dst, zero, zero);
            }
        }
    }
}

fn builtin_min_args(kind: C3Builtin) -> usize {
    match kind {
        C3Builtin::Trap
        | C3Builtin::AtomicFence
        | C3Builtin::FrameAddress
        | C3Builtin::Sysclock
        | C3Builtin::GetRoundingMode => 0,
        C3Builtin::Syscall
        | C3Builtin::Abs
        | C3Builtin::Sqrt
        | C3Builtin::Floor
        | C3Builtin::Ceil
        | C3Builtin::Trunc
        | C3Builtin::Round
        | C3Builtin::Roundeven
        | C3Builtin::Rint
        | C3Builtin::Sin
        | C3Builtin::Cos
        | C3Builtin::Tan
        | C3Builtin::Asin
        | C3Builtin::Acos
        | C3Builtin::Atan
        | C3Builtin::Sinh
        | C3Builtin::Cosh
        | C3Builtin::Tanh
        | C3Builtin::Exp
        | C3Builtin::Exp2
        | C3Builtin::Exp10
        | C3Builtin::Log
        | C3Builtin::Log2
        | C3Builtin::Log10
        | C3Builtin::Clz
        | C3Builtin::Ctz
        | C3Builtin::Popcount
        | C3Builtin::Bswap
        | C3Builtin::Bitreverse
        | C3Builtin::AtomicLoad
        | C3Builtin::SetRoundingMode
        | C3Builtin::TypeidSize
        | C3Builtin::TypeidKind
        | C3Builtin::TypeidLen
        | C3Builtin::TypeidInner
        | C3Builtin::TypeidParent
        | C3Builtin::TypeidNames
        | C3Builtin::FaultDescription => 1,
        C3Builtin::Min
        | C3Builtin::Max
        | C3Builtin::Copysign
        | C3Builtin::Mod
        | C3Builtin::Pow
        | C3Builtin::SatAdd
        | C3Builtin::SatSub
        | C3Builtin::SatMul
        | C3Builtin::SatShl
        | C3Builtin::AtomicStore
        | C3Builtin::AtomicFetchAdd
        | C3Builtin::AtomicFetchSub
        | C3Builtin::AtomicFetchAnd
        | C3Builtin::AtomicFetchOr
        | C3Builtin::AtomicFetchXor
        | C3Builtin::AtomicFetchXchg => 2,
        C3Builtin::Memcpy
        | C3Builtin::Memmove
        | C3Builtin::Memset
        | C3Builtin::Fma
        | C3Builtin::Fshl
        | C3Builtin::Fshr
        | C3Builtin::OverflowAdd
        | C3Builtin::OverflowSub
        | C3Builtin::OverflowMul
        | C3Builtin::AtomicCas => 3,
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
