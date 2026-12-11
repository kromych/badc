//! SSA lowering of Fortran intrinsic subroutines (`RANDOM_NUMBER`, `RANDOM_SEED`,
//! `SYSTEM_CLOCK`, `CPU_TIME`, `DATE_AND_TIME`, `MOVE_ALLOC`, `MVBITS`, command/env queries).

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, BlockId, FpCastKind, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::token::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::expr::RVal;
use super::super::load_store_for_scalar;
use super::super::runtime::{
    ensure_date_and_time, ensure_len_trim, ensure_rand_f64, ensure_str_copy,
};
use super::FuncIrGen;
use super::array_ctrl::emit_scatter_loop;

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(crate) fn emit_clock_ticks(&mut self) -> ValueId {
        let ret_ty = if self.m.target.is_windows() {
            Ty::Int as i64
        } else {
            Ty::LongLong as i64
        };
        let clock_b = self.m.ensure_libc_fn("clock", &[], ret_ty, false);
        let raw_ticks = self.b.call_ext(clock_b, Vec::new(), FpMask::EMPTY, false);
        if self.m.target.is_windows() {
            self.b.extend(raw_ticks, LoadKind::I32)
        } else {
            raw_ticks
        }
    }

    pub(super) fn lower_intrinsic_sub(&mut self, kind: IntrinsicSubKind, args: &[Option<HirExpr>]) {
        match kind {
            IntrinsicSubKind::CpuTime => {
                if let Some(Some(t_arg)) = args.first() {
                    let ticks = self.emit_clock_ticks();
                    let tf = self.b.fp_cast(FpCastKind::IntToFp, ticks);
                    let cps = if self.m.target.is_windows() {
                        1000.0f64
                    } else {
                        1_000_000.0f64
                    };
                    let cps_i = self.b.imm(cps.to_bits() as i64);
                    let cps_f = self.b.fp_cast(FpCastKind::BitsFp, cps_i);
                    let secs = self.b.binop(BinOp::Fdiv, tf, cps_f);
                    let ptr = self.eval_lvalue_ptr(t_arg);
                    let rv =
                        self.coerce_rval_base(RVal::Scalar(secs), BaseType::REAL8, t_arg.ty.base);
                    self.store_rval_to_ptr(ptr, &rv, t_arg.ty.base, None);
                }
            }
            IntrinsicSubKind::SystemClock => {
                let win = self.m.target.is_windows();
                let c_pres = args
                    .first()
                    .and_then(Option::as_ref)
                    .and_then(|e| self.optional_arg_present_val(e));
                let r_pres = args
                    .get(1)
                    .and_then(Option::as_ref)
                    .and_then(|e| self.optional_arg_present_val(e));
                let m_pres = args
                    .get(2)
                    .and_then(Option::as_ref)
                    .and_then(|e| self.optional_arg_present_val(e));
                let mut static_no_clock = false;
                let mut dyn_no_clock: Option<ValueId> = None;
                for (arg_opt, pres_opt) in [
                    (args.first(), c_pres),
                    (args.get(1), r_pres),
                    (args.get(2), m_pres),
                ] {
                    if let Some(Some(e)) = arg_opt
                        && matches!(e.ty.base, BaseType::Integer(k) if k < 4)
                    {
                        if let Some(p) = pres_opt {
                            let pb = self.b.binop_imm(BinOp::Ne, p, 0);
                            dyn_no_clock = Some(match dyn_no_clock {
                                Some(prev) => self.b.binop(BinOp::Or, prev, pb),
                                None => pb,
                            });
                        } else {
                            static_no_clock = true;
                        }
                    }
                }
                let mut static_small_cm = win;
                let mut dyn_small_cm: Option<ValueId> = None;
                for (arg_opt, pres_opt) in [(args.first(), c_pres), (args.get(2), m_pres)] {
                    if let Some(Some(e)) = arg_opt
                        && !matches!(e.ty.base, BaseType::Integer(8))
                    {
                        if let Some(p) = pres_opt {
                            let pb = self.b.binop_imm(BinOp::Ne, p, 0);
                            dyn_small_cm = Some(match dyn_small_cm {
                                Some(prev) => self.b.binop(BinOp::Or, prev, pb),
                                None => pb,
                            });
                        } else {
                            static_small_cm = true;
                        }
                    }
                }
                let c_max_v = if static_small_cm {
                    self.b.imm(i64::from(i32::MAX))
                } else if let Some(sm) = dyn_small_cm {
                    let cm_s = self.b.alloc_synthetic_local();
                    let big = self.b.imm(i64::MAX);
                    self.b.store_local(cm_s, big, StoreKind::I64);
                    self.emit_if_present(Some(sm), |this| {
                        let sml = this.b.imm(i64::from(i32::MAX));
                        this.b.store_local(cm_s, sml, StoreKind::I64);
                    });
                    self.b.load_local(cm_s, LoadKind::I64)
                } else {
                    self.b.imm(i64::MAX)
                };
                let eff_no_clock = if static_no_clock { None } else { dyn_no_clock };
                if let Some(Some(c_arg)) = args.first() {
                    self.emit_if_present(c_pres, |this| {
                        let ptr = this.eval_lvalue_ptr(c_arg);
                        let (_, sk, _, _, _) = load_store_for_scalar(c_arg.ty.base);
                        let neg_huge = match c_arg.ty.base {
                            BaseType::Integer(1) => -127,
                            BaseType::Integer(2) => -32767,
                            BaseType::Integer(8) => -i64::MAX,
                            _ => -i64::from(i32::MAX),
                        };
                        let cv = if static_no_clock {
                            this.b.imm(neg_huge)
                        } else if let Some(nc) = eff_no_clock {
                            let cv_s = this.b.alloc_synthetic_local();
                            let nh = this.b.imm(neg_huge);
                            this.b.store_local(cv_s, nh, StoreKind::I64);
                            let has_clk = this.b.binop_imm(BinOp::Eq, nc, 0);
                            this.emit_if_present(Some(has_clk), |t2| {
                                let ticks = t2.emit_clock_ticks();
                                let masked = t2.b.binop(BinOp::And, ticks, c_max_v);
                                t2.b.store_local(cv_s, masked, StoreKind::I64);
                            });
                            this.b.load_local(cv_s, LoadKind::I64)
                        } else {
                            let ticks = this.emit_clock_ticks();
                            this.b.binop(BinOp::And, ticks, c_max_v)
                        };
                        this.b.store(ptr, cv, sk);
                    });
                }
                if let Some(Some(r_arg)) = args.get(1) {
                    self.emit_if_present(r_pres, |this| {
                        let base_rate = if static_no_clock {
                            0i64
                        } else if win {
                            1000i64
                        } else {
                            1_000_000i64
                        };
                        let rate_v = if let Some(nc) = eff_no_clock {
                            let has_clk = this.b.binop_imm(BinOp::Eq, nc, 0);
                            this.b.binop_imm(BinOp::Mul, has_clk, base_rate)
                        } else {
                            this.b.imm(base_rate)
                        };
                        let ptr = this.eval_lvalue_ptr(r_arg);
                        if r_arg.ty.base.is_real() {
                            let rf = this.to_f64(rate_v, BaseType::INT8);
                            let rv = this.coerce_rval_base(
                                RVal::Scalar(rf),
                                BaseType::REAL8,
                                r_arg.ty.base,
                            );
                            this.store_rval_to_ptr(ptr, &rv, r_arg.ty.base, None);
                        } else {
                            let (_, sk, _, _, _) = load_store_for_scalar(r_arg.ty.base);
                            this.b.store(ptr, rate_v, sk);
                        }
                    });
                }
                if let Some(Some(m_arg)) = args.get(2) {
                    self.emit_if_present(m_pres, |this| {
                        let ptr = this.eval_lvalue_ptr(m_arg);
                        let mv = if static_no_clock {
                            this.b.imm(0)
                        } else if let Some(nc) = eff_no_clock {
                            let has_clk = this.b.binop_imm(BinOp::Eq, nc, 0);
                            this.b.binop(BinOp::Mul, c_max_v, has_clk)
                        } else {
                            c_max_v
                        };
                        let (_, sk, _, _, _) = load_store_for_scalar(m_arg.ty.base);
                        this.b.store(ptr, mv, sk);
                    });
                }
            }
            IntrinsicSubKind::RandomNumber => {
                if let Some(Some(h)) = args.first() {
                    let rng_pc = ensure_rand_f64(self.m);
                    let bt = h.ty.base;
                    if h.ty.is_array() {
                        if let Some(vm) = self.find_vector_subscript(h) {
                            if let Some(sec) = self.prepare_vector_section(&vm, true) {
                                self.emit_vector_section_loop(
                                    &sec.dims,
                                    sec.base_ptr,
                                    |this, elem_ptr| {
                                        let r = this.b.call(
                                            rng_pc,
                                            Vec::new(),
                                            0,
                                            true,
                                            FpMask::EMPTY,
                                            CallConv::Target,
                                        );
                                        let rv = this.coerce_rval_base(
                                            RVal::Scalar(r),
                                            BaseType::REAL8,
                                            bt,
                                        );
                                        this.store_rval_to_ptr(elem_ptr, &rv, bt, None);
                                    },
                                );
                                self.free_vector_section(sec);
                            }
                            return;
                        }
                        let RVal::Array {
                            desc_ptr,
                            owned_buf,
                        } = self.eval_expr(h)
                        else {
                            return;
                        };
                        self.emit_array_foreach(desc_ptr, h.ty.rank(), |this, elem_ptr| {
                            let r = this.b.call(
                                rng_pc,
                                Vec::new(),
                                0,
                                true,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                            let rv = this.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, bt);
                            this.store_rval_to_ptr(elem_ptr, &rv, bt, None);
                        });
                        if let Some(ob) = owned_buf {
                            self.emit_free(ob);
                        }
                    } else {
                        let r = self.b.call(
                            rng_pc,
                            Vec::new(),
                            0,
                            true,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        let ptr = self.eval_lvalue_ptr(h);
                        let rv = self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, bt);
                        self.store_rval_to_ptr(ptr, &rv, bt, None);
                    }
                }
            }
            IntrinsicSubKind::RandomSeed => {
                let state_g = self.m.ensure_rng_state();
                if let Some(Some(sz_arg)) = args.first() {
                    let pres = self.optional_arg_present_val(sz_arg);
                    self.emit_if_present(pres, |this| {
                        let k = match sz_arg.ty.base {
                            BaseType::Integer(k) => i64::from(k).max(1),
                            _ => 4,
                        };
                        let words = this.b.imm((8 + k - 1) / k);
                        let ptr = this.eval_lvalue_ptr(sz_arg);
                        let (_, sk, _, _, _) = load_store_for_scalar(sz_arg.ty.base);
                        this.b.store(ptr, words, sk);
                    });
                }
                if let Some(Some(put_arg)) = args.get(1) {
                    let pres = self.optional_arg_present_val(put_arg);
                    self.emit_if_present(pres, |this| {
                        let k = match put_arg.ty.base {
                            BaseType::Integer(k) => i64::from(k).max(1),
                            _ => 4,
                        };
                        let words = (8 + k - 1) / k;
                        let u_lk = match k {
                            1 => LoadKind::U8,
                            2 => LoadKind::U16,
                            4 => LoadKind::U32,
                            _ => LoadKind::I64,
                        };
                        let (base_p, n_v, stride_v, own) = this.eval_seed_buf(put_arg, k, words);
                        let seed_s = this.b.alloc_synthetic_local();
                        let z = this.b.imm(0);
                        this.b.store_local(seed_s, z, StoreKind::I64);
                        let bits_per_word = k * 8;
                        emit_scatter_loop(this, n_v, |t2, iv| {
                            let off = t2.b.binop(BinOp::Mul, iv, stride_v);
                            let ep = t2.b.binop(BinOp::Add, base_p, off);
                            let word = t2.b.load(ep, u_lk);
                            let sh = t2.b.binop_imm(BinOp::Mul, iv, bits_per_word);
                            let shifted = t2.b.binop(BinOp::Shl, word, sh);
                            let cur_s = t2.b.load_local(seed_s, LoadKind::I64);
                            let ns = t2.b.binop(BinOp::Or, cur_s, shifted);
                            t2.b.store_local(seed_s, ns, StoreKind::I64);
                        });
                        let seed = this.b.load_local(seed_s, LoadKind::I64);
                        let nz_bb = this.b.new_block();
                        let z_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(seed, nz_bb, z_bb);
                        this.b.switch_to(z_bb);
                        let def_seed = this.b.imm(0x2545_F491_4F6C_DD1Du64 as i64);
                        this.b.store_local(seed_s, def_seed, StoreKind::I64);
                        this.b.jmp(done_bb);
                        this.b.switch_to(nz_bb);
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                        let final_seed = this.b.load_local(seed_s, LoadKind::I64);
                        let sp = this.m.emit_runtime_global(&mut this.b, state_g);
                        this.b.store(sp, final_seed, StoreKind::I64);
                        if let Some(ob) = own {
                            this.emit_free(ob);
                        }
                    });
                }
                if let Some(Some(get_arg)) = args.get(2) {
                    let pres = self.optional_arg_present_val(get_arg);
                    self.emit_if_present(pres, |this| {
                        let k = match get_arg.ty.base {
                            BaseType::Integer(k) => i64::from(k).max(1),
                            _ => 4,
                        };
                        let words = (8 + k - 1) / k;
                        let sp = this.m.emit_runtime_global(&mut this.b, state_g);
                        let raw_cur = this.b.load(sp, LoadKind::I64);
                        let cur_s = this.b.alloc_synthetic_local();
                        let def_seed = this.b.imm(super::super::DEFAULT_RNG_SEED);
                        this.b.store_local(cur_s, def_seed, StoreKind::I64);
                        let nz_bb = this.b.new_block();
                        let use_bb = this.b.new_block();
                        this.b.branch_nonzero(raw_cur, nz_bb, use_bb);
                        this.b.switch_to(nz_bb);
                        this.b.store_local(cur_s, raw_cur, StoreKind::I64);
                        this.b.jmp(use_bb);
                        this.b.switch_to(use_bb);
                        let cur = this.b.load_local(cur_s, LoadKind::I64);
                        let (base_p, n_v, stride_v, own) = this.eval_seed_buf(get_arg, k, words);
                        let (_, sk, _, _, _) = load_store_for_scalar(get_arg.ty.base);
                        let bits_per_word = k * 8;
                        emit_scatter_loop(this, n_v, |t2, iv| {
                            let off = t2.b.binop(BinOp::Mul, iv, stride_v);
                            let ep = t2.b.binop(BinOp::Add, base_p, off);
                            let sh = t2.b.binop_imm(BinOp::Mul, iv, bits_per_word);
                            let part = t2.b.binop(BinOp::Shru, cur, sh);
                            t2.b.store(ep, part, sk);
                        });
                        if let Some(ob) = own {
                            this.emit_free(ob);
                        }
                    });
                }
            }
            IntrinsicSubKind::GetCommandArgument => {
                let (argc_g, argv_g) = self.m.ensure_argc_argv_globals();
                let Some(Some(num_e)) = args.first() else {
                    return;
                };
                let idx = self.eval_scalar_i64(num_e);
                let argc_p = self.m.emit_runtime_global(&mut self.b, argc_g);
                let argc = self.b.load(argc_p, LoadKind::I64);
                let in_b = self.b.binop(BinOp::Ult, idx, argc);
                let ok_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(in_b, ok_bb, bad_bb);

                self.b.switch_to(ok_bb);
                let argv_p = self.m.emit_runtime_global(&mut self.b, argv_g);
                let argv = self.b.load(argv_p, LoadKind::I64);
                let off = self.b.binop_imm(BinOp::Shl, idx, 3);
                let slot = self.b.binop(BinOp::Add, argv, off);
                let cstr = self.b.load(slot, LoadKind::I64);
                self.emit_cstr_query_epilogue(cstr, args, bad_bb, done_bb);
            }
            IntrinsicSubKind::GetEnvironmentVariable => {
                let Some(Some(name_e)) = args.first() else {
                    return;
                };
                let RVal::Char { ptr, len } = self.eval_expr(name_e) else {
                    return;
                };
                let n_s = self.b.alloc_synthetic_local();
                let raw_n = self.clamp_min_i64(len, 0);
                self.b.store_local(n_s, raw_n, StoreKind::I64);
                let trim_cond = args.get(4).and_then(Option::as_ref).map(|trim_e| {
                    if let Some(tp) = self.optional_arg_present_val(trim_e) {
                        let dt_s = self.b.alloc_synthetic_local();
                        let one = self.b.imm(1);
                        self.b.store_local(dt_s, one, StoreKind::I64);
                        self.emit_if_present(Some(tp), |this| {
                            let v = this.eval_cond_bool(trim_e);
                            this.b.store_local(dt_s, v, StoreKind::I64);
                        });
                        self.b.load_local(dt_s, LoadKind::I64)
                    } else {
                        self.eval_cond_bool(trim_e)
                    }
                });
                self.emit_if_present(trim_cond, |this| {
                    let lt_pc = ensure_len_trim(this.m);
                    let tlen = this.b.call(
                        lt_pc,
                        alloc::vec![ptr, len],
                        2,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    let tn = this.clamp_min_i64(tlen, 0);
                    this.b.store_local(n_s, tn, StoreKind::I64);
                });
                let n = self.b.load_local(n_s, LoadKind::I64);
                let sz = self.b.binop_imm(BinOp::Add, n, 1);
                let cname = self.emit_malloc(sz);
                self.emit_guarded_memcpy(cname, ptr, n);
                let end_p = self.b.binop(BinOp::Add, cname, n);
                let nul = self.b.imm(0);
                self.b.store(end_p, nul, StoreKind::I8);
                let getenv_b = self.m.ensure_libc_fn(
                    "getenv",
                    &[Ty::LongLong as i64],
                    Ty::LongLong as i64,
                    false,
                );
                let res = self
                    .b
                    .call_ext(getenv_b, alloc::vec![cname], FpMask::EMPTY, false);
                self.emit_free(cname);
                let ok_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(res, ok_bb, bad_bb);

                self.b.switch_to(ok_bb);
                self.emit_cstr_query_epilogue(res, args, bad_bb, done_bb);
            }
            IntrinsicSubKind::MoveAlloc => {
                if let (Some(Some(from_e)), Some(Some(to_e))) = (args.first(), args.get(1)) {
                    let fp = self.eval_slot_addr(from_e);
                    let tp = self.eval_slot_addr(to_e);
                    let same = self.b.binop(BinOp::Eq, fp, tp);
                    let same_bb = self.b.new_block();
                    let diff_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(same, same_bb, diff_bb);

                    self.b.switch_to(same_bb);
                    self.emit_dealloc_slot_and_free(tp, &to_e.ty, true);
                    self.b.jmp(done_bb);

                    self.b.switch_to(diff_bb);
                    if to_e.ty.is_array() {
                        let dsz = desc_size_bytes(to_e.ty.rank()) as i64;
                        let snap_s = self.b.alloc_synthetic_struct(dsz, 8);
                        let snap = self.b.local_addr(snap_s);
                        self.b.mcpy(snap, fp, dsz, 8);
                        self.b.mzero(fp, dsz, 8);
                        self.emit_dealloc_slot_and_free(tp, &to_e.ty, false);
                        self.b.mcpy(tp, snap, dsz, 8);
                    } else {
                        let from_def =
                            matches!(from_e.ty.base, BaseType::Character(CharLen::Deferred));
                        let to_def = matches!(to_e.ty.base, BaseType::Character(CharLen::Deferred));
                        let from_ptr = self.b.load(fp, LoadKind::I64);
                        let from_len = to_def.then(|| {
                            let raw_len = if from_def {
                                let flp = self.b.binop_imm(BinOp::Add, fp, 8);
                                self.b.load(flp, LoadKind::I64)
                            } else {
                                match from_e.ty.base {
                                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                                    _ => match &from_e.kind {
                                        HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                                        _ => self.b.imm(0),
                                    },
                                }
                            };
                            let has_p = self.b.binop_imm(BinOp::Ne, from_ptr, 0);
                            self.b.binop(BinOp::Mul, raw_len, has_p)
                        });
                        if from_def {
                            self.b.mzero(fp, 16, 8);
                        } else {
                            let z = self.b.imm(0);
                            self.b.store(fp, z, StoreKind::I64);
                        }
                        self.emit_dealloc_slot_and_free(tp, &to_e.ty, false);
                        self.b.store(tp, from_ptr, StoreKind::I64);
                        if let Some(fl) = from_len {
                            let tlp = self.b.binop_imm(BinOp::Add, tp, 8);
                            self.b.store(tlp, fl, StoreKind::I64);
                        }
                    }
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                }
            }
            IntrinsicSubKind::Mvbits => {
                if let (
                    Some(Some(from_e)),
                    Some(Some(fpos_e)),
                    Some(Some(len_e)),
                    Some(Some(to_e)),
                    Some(Some(tpos_e)),
                ) = (
                    args.first(),
                    args.get(1),
                    args.get(2),
                    args.get(3),
                    args.get(4),
                ) {
                    if to_e.ty.is_array() {
                        let rank = to_e.ty.rank();
                        let (tdesc, town, to_vec) =
                            if let Some(vm) = self.find_vector_subscript(to_e) {
                                let Some(sec) = self.prepare_vector_section(&vm, true) else {
                                    return;
                                };
                                let (ddesc, dbuf) =
                                    self.gather_vector_section_to_temp(&sec, to_e.ty.base);
                                (ddesc, Some(dbuf), Some(sec))
                            } else {
                                let RVal::Array {
                                    desc_ptr,
                                    owned_buf,
                                } = self.eval_expr(to_e)
                                else {
                                    return;
                                };
                                (desc_ptr, owned_buf, None)
                            };
                        let extents: Vec<ValueId> = (0..rank)
                            .map(|d| self.desc_load_i64(tdesc, desc_dim_extent_off(d)))
                            .collect();
                        let t_base_p = self.b.load(tdesc, LoadKind::I64);
                        let t_strides: Vec<ValueId> = (0..rank)
                            .map(|d| self.desc_load_i64(tdesc, desc_dim_stride_off(d)))
                            .collect();
                        let mut to_free = Vec::new();
                        if let Some(ob) = town {
                            to_free.push(ob);
                        }
                        enum MvArg {
                            Scalar(ValueId),
                            Array {
                                base_p: ValueId,
                                strides: Vec<ValueId>,
                                base: BaseType,
                            },
                        }
                        let mut eval_mv = |this: &mut Self, e: &HirExpr| -> MvArg {
                            if e.ty.is_array()
                                && let RVal::Array {
                                    desc_ptr,
                                    owned_buf,
                                } = this.eval_expr(e)
                            {
                                let (src_desc, owned) = if let Some(ob) = owned_buf {
                                    (desc_ptr, ob)
                                } else {
                                    this.clone_array_to_temp(desc_ptr, rank, e.ty.base)
                                };
                                to_free.push(owned);
                                let bp = this.b.load(src_desc, LoadKind::I64);
                                let st = (0..rank)
                                    .map(|d| this.desc_load_i64(src_desc, desc_dim_stride_off(d)))
                                    .collect();
                                MvArg::Array {
                                    base_p: bp,
                                    strides: st,
                                    base: e.ty.base,
                                }
                            } else {
                                MvArg::Scalar(this.eval_scalar_i64(e))
                            }
                        };
                        let mv_args = [
                            eval_mv(self, from_e),
                            eval_mv(self, fpos_e),
                            eval_mv(self, len_e),
                            eval_mv(self, tpos_e),
                        ];
                        let mut bases = alloc::vec![t_base_p];
                        let mut strides: Vec<&[ValueId]> = alloc::vec![t_strides.as_slice()];
                        let mut arg_streams = [None; 4];
                        for (i, ma) in mv_args.iter().enumerate() {
                            if let MvArg::Array {
                                base_p,
                                strides: st,
                                ..
                            } = ma
                            {
                                arg_streams[i] = Some(bases.len());
                                bases.push(*base_p);
                                strides.push(st.as_slice());
                            }
                        }
                        let to_base = to_e.ty.base;
                        self.emit_nd_strided_loop(&extents, &bases, &strides, |this, ptrs| {
                            let load_arg = |t2: &mut Self, idx: usize| -> ValueId {
                                match &mv_args[idx] {
                                    MvArg::Scalar(v) => *v,
                                    MvArg::Array { base, .. } => {
                                        let (lk, _, _, _, _) = load_store_for_scalar(*base);
                                        let raw = t2.b.load(ptrs[arg_streams[idx].unwrap()], lk);
                                        t2.to_i64(raw, *base)
                                    }
                                }
                            };
                            let fv = load_arg(this, 0);
                            let fpos = load_arg(this, 1);
                            let len = load_arg(this, 2);
                            let tpos = load_arg(this, 3);
                            this.emit_mvbits_scalar(fv, fpos, len, ptrs[0], to_base, tpos);
                        });
                        if let Some(sec) = to_vec {
                            self.emit_scatter_desc_to_vector_section(
                                sec, tdesc, to_base, to_base, None,
                            );
                        }
                        for ob in to_free {
                            self.emit_free(ob);
                        }
                    } else {
                        let fv = self.eval_scalar_i64(from_e);
                        let fpos = self.eval_scalar_i64(fpos_e);
                        let len = self.eval_scalar_i64(len_e);
                        let tptr = self.eval_lvalue_ptr(to_e);
                        let tpos = self.eval_scalar_i64(tpos_e);
                        self.emit_mvbits_scalar(fv, fpos, len, tptr, to_e.ty.base, tpos);
                    }
                }
            }
            IntrinsicSubKind::DateAndTime => {
                let vals_slot = self.b.alloc_synthetic_struct(64, 8);
                let vals_ptr = self.b.local_addr(vals_slot);
                let dt_pc = ensure_date_and_time(self.m);
                self.b.call(
                    dt_pc,
                    alloc::vec![vals_ptr],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let load_v = |this: &mut Self, idx: i64| -> ValueId {
                    let p = this.b.binop_imm(BinOp::Add, vals_ptr, idx * 8);
                    this.b.load(p, LoadKind::I64)
                };
                let snprintf_b = self.m.ensure_libc_fn(
                    "snprintf",
                    &[
                        Ty::LongLong as i64,
                        Ty::LongLong as i64,
                        Ty::LongLong as i64,
                    ],
                    Ty::Int as i64,
                    true,
                );
                let cp_pc = ensure_str_copy(self.m);
                if let Some(Some(date_e)) = args.first() {
                    let pres = self.optional_arg_present_val(date_e);
                    self.emit_if_present(pres, |this| {
                        if let RVal::Char { ptr: dp, len: dl } = this.eval_expr(date_e) {
                            let buf_s = this.b.alloc_synthetic_struct(16, 8);
                            let buf = this.b.local_addr(buf_s);
                            let cap = this.b.imm(16);
                            let fmt_off = this.m.intern_cstr("%04lld%02lld%02lld");
                            let fmt_p = this.b.imm_data(fmt_off);
                            let y = load_v(this, 0);
                            let mo = load_v(this, 1);
                            let d = load_v(this, 2);
                            let n = this.b.call_ext(
                                snprintf_b,
                                alloc::vec![buf, cap, fmt_p, y, mo, d],
                                FpMask::EMPTY,
                                false,
                            );
                            let n64 = this.b.extend(n, LoadKind::I32);
                            this.b.call(
                                cp_pc,
                                alloc::vec![dp, dl, buf, n64],
                                4,
                                false,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                        }
                    });
                }
                if let Some(Some(time_e)) = args.get(1) {
                    let pres = self.optional_arg_present_val(time_e);
                    self.emit_if_present(pres, |this| {
                        if let RVal::Char { ptr: tp, len: tl } = this.eval_expr(time_e) {
                            let buf_s = this.b.alloc_synthetic_struct(16, 8);
                            let buf = this.b.local_addr(buf_s);
                            let cap = this.b.imm(16);
                            let fmt_off = this.m.intern_cstr("%02lld%02lld%02lld.000");
                            let fmt_p = this.b.imm_data(fmt_off);
                            let h = load_v(this, 4);
                            let mi = load_v(this, 5);
                            let s = load_v(this, 6);
                            let n = this.b.call_ext(
                                snprintf_b,
                                alloc::vec![buf, cap, fmt_p, h, mi, s],
                                FpMask::EMPTY,
                                false,
                            );
                            let n64 = this.b.extend(n, LoadKind::I32);
                            this.b.call(
                                cp_pc,
                                alloc::vec![tp, tl, buf, n64],
                                4,
                                false,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                        }
                    });
                }
                if let Some(Some(zone_e)) = args.get(2) {
                    let pres = self.optional_arg_present_val(zone_e);
                    self.emit_if_present(pres, |this| {
                        if let RVal::Char { ptr: zp, len: zl } = this.eval_expr(zone_e) {
                            let z_off = this.m.intern_bytes(b"+0000", false);
                            let z_p = this.b.imm_data(z_off);
                            let five = this.b.imm(5);
                            this.b.call(
                                cp_pc,
                                alloc::vec![zp, zl, z_p, five],
                                4,
                                false,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                        }
                    });
                }
                if let Some(Some(vals_e)) = args.get(3) {
                    let pres = self.optional_arg_present_val(vals_e);
                    self.emit_if_present(pres, |this| {
                        if let RVal::Array {
                            desc_ptr: vdesc,
                            owned_buf: vown,
                        } = this.eval_expr(vals_e)
                        {
                            let vbase = this.b.load(vdesc, LoadKind::I64);
                            let vext = this.desc_load_i64(vdesc, desc_dim_extent_off(0));
                            let vst = this.desc_load_i64(vdesc, desc_dim_stride_off(0));
                            let c8 = this.b.imm(8);
                            let n = this.min_i64(vext, c8);
                            let (_, sk, _, _, _) = load_store_for_scalar(vals_e.ty.base);
                            let i_s = this.b.alloc_synthetic_local();
                            let z = this.b.imm(0);
                            this.b.store_local(i_s, z, StoreKind::I64);
                            let head = this.b.new_block();
                            let body = this.b.new_block();
                            let exit = this.b.new_block();
                            this.b.jmp(head);
                            this.b.switch_to(head);
                            let iv = this.b.load_local(i_s, LoadKind::I64);
                            let lt = this.b.binop(BinOp::Lt, iv, n);
                            this.b.branch_nonzero(lt, body, exit);
                            this.b.switch_to(body);
                            let soff = this.b.binop_imm(BinOp::Mul, iv, 8);
                            let sp = this.b.binop(BinOp::Add, vals_ptr, soff);
                            let val = this.b.load(sp, LoadKind::I64);
                            let doff = this.b.binop(BinOp::Mul, iv, vst);
                            let dp = this.b.binop(BinOp::Add, vbase, doff);
                            this.b.store(dp, val, sk);
                            let ni = this.b.binop_imm(BinOp::Add, iv, 1);
                            this.b.store_local(i_s, ni, StoreKind::I64);
                            this.b.jmp(head);
                            this.b.switch_to(exit);
                            if let Some(ob) = vown {
                                this.emit_free(ob);
                            }
                        }
                    });
                }
            }
            IntrinsicSubKind::CFPointer => {
                if let (Some(Some(cp_e)), Some(Some(fp_e))) = (args.first(), args.get(1)) {
                    let cp = self.eval_scalar_i64(cp_e);
                    let dst = self.eval_slot_addr(fp_e);
                    if fp_e.ty.is_array()
                        && let Some(Some(sh_e)) = args.get(2)
                        && let RVal::Array {
                            desc_ptr: shdesc,
                            owned_buf: sh_own,
                        } = self.eval_expr(sh_e)
                    {
                        let rank = fp_e.ty.rank();
                        let sh_base = self.b.load(shdesc, LoadKind::I64);
                        let sh_st = self.desc_load_i64(shdesc, desc_dim_stride_off(0));
                        let (sh_lk, _, _, _, _) = load_store_for_scalar(sh_e.ty.base);
                        let one = self.b.imm(1);
                        let mut dims = Vec::with_capacity(rank);
                        for d in 0..rank {
                            let off = self.b.binop_imm(BinOp::Mul, sh_st, d as i64);
                            let p = self.b.binop(BinOp::Add, sh_base, off);
                            let raw = self.b.load(p, sh_lk);
                            let ex = self.to_i64(raw, sh_e.ty.base);
                            let ex = self.clamp_min_i64(ex, 0);
                            dims.push((one, ex));
                        }
                        let esz = if matches!(
                            fp_e.ty.base,
                            BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
                        ) && let HirExprKind::Local(lid) = &fp_e.kind
                        {
                            self.eval_local_char_len(*lid)
                        } else {
                            self.b.imm(self.elem_size_bytes(fp_e.ty.base))
                        };
                        self.init_contiguous_desc(dst, Some(cp), esz, &dims);
                        if let Some(ob) = sh_own {
                            self.emit_free(ob);
                        }
                    } else {
                        self.b.store(dst, cp, StoreKind::I64);
                    }
                }
            }
            IntrinsicSubKind::Exit => {
                let code = match args.first().and_then(|o| o.as_ref()) {
                    Some(st) => self.eval_scalar_i64(st),
                    None => self.b.imm(0),
                };
                let fflush_b =
                    self.m
                        .ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let z = self.b.imm(0);
                self.b
                    .call_ext(fflush_b, alloc::vec![z], FpMask::EMPTY, false);
                let exit_b = self.m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
                self.b
                    .call_ext(exit_b, alloc::vec![code], FpMask::EMPTY, false);
            }
            IntrinsicSubKind::ExecuteCommandLine => {
                let Some(Some(cmd)) = args.first() else {
                    return;
                };
                let cstr = self.eval_trimmed_cstr(cmd);
                let sys_b =
                    self.m
                        .ensure_libc_fn("system", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let raw_rc = self
                    .b
                    .call_ext(sys_b, alloc::vec![cstr], FpMask::EMPTY, false);
                if let Some(Some(es)) = args.get(2) {
                    let exit_code = if self.m.target.is_windows() {
                        raw_rc
                    } else {
                        let shifted = self.b.binop_imm(BinOp::Shr, raw_rc, 8);
                        self.b.binop_imm(BinOp::And, shifted, 0xff)
                    };
                    let ptr = self.eval_lvalue_ptr(es);
                    let (_, sk, _, _, _) = load_store_for_scalar(es.ty.base);
                    self.b.store(ptr, exit_code, sk);
                }
                if let Some(Some(cs)) = args.get(3) {
                    let ptr = self.eval_lvalue_ptr(cs);
                    let (_, sk, _, _, _) = load_store_for_scalar(cs.ty.base);
                    let z = self.b.imm(0);
                    self.b.store(ptr, z, sk);
                }
            }
        }
    }

    pub(super) fn emit_mvbits_scalar(
        &mut self,
        fv: ValueId,
        fpos: ValueId,
        len: ValueId,
        tptr: ValueId,
        to_base: BaseType,
        tpos: ValueId,
    ) {
        let (lk, sk, _, _, _) = load_store_for_scalar(to_base);
        let tv = self.b.load(tptr, lk);
        let mask = self.emit_bitmask(len);
        let z = self.b.imm(0);
        let bits = self.emit_guarded_shift(BinOp::Shru, fv, fpos, 64, z);
        let extracted = self.b.binop(BinOp::And, bits, mask);
        let ins = self.emit_guarded_shift(BinOp::Shl, extracted, tpos, 64, z);
        let clr_mask = self.emit_guarded_shift(BinOp::Shl, mask, tpos, 64, z);
        let inv_mask = self.b.binop_imm(BinOp::Xor, clr_mask, -1);
        let cleared = self.b.binop(BinOp::And, tv, inv_mask);
        let res = self.b.binop(BinOp::Or, cleared, ins);
        self.b.store(tptr, res, sk);
    }

    /// Unpack a `RANDOM_SEED` `PUT`/`GET` buffer (array or scalar) into `(base, count, stride, owned)`.
    pub(super) fn eval_seed_buf(
        &mut self,
        arg: &HirExpr,
        k: i64,
        words: i64,
    ) -> (ValueId, ValueId, ValueId, Option<ValueId>) {
        let (base_p, ext_v, stride_v, own) = if arg.ty.is_array()
            && let RVal::Array {
                desc_ptr,
                owned_buf,
            } = self.eval_expr(arg)
        {
            (
                self.b.load(desc_ptr, LoadKind::I64),
                self.desc_load_i64(desc_ptr, desc_dim_extent_off(0)),
                self.desc_load_i64(desc_ptr, desc_dim_stride_off(0)),
                owned_buf,
            )
        } else {
            (
                self.eval_lvalue_ptr(arg),
                self.b.imm(1),
                self.b.imm(k),
                None,
            )
        };
        let w_v = self.b.imm(words);
        let ext_c = self.clamp_min_i64(ext_v, 0);
        let n_v = self.min_i64(ext_c, w_v);
        (base_p, n_v, stride_v, own)
    }

    /// Populate `VALUE`, `LENGTH`, and `STATUS` out-arguments for `GET_COMMAND_ARGUMENT`
    /// and `GET_ENVIRONMENT_VARIABLE` across the found (`ok_bb`, active) and missing (`bad_bb`) paths.
    pub(super) fn emit_cstr_query_epilogue(
        &mut self,
        cstr: ValueId,
        args: &[Option<HirExpr>],
        bad_bb: BlockId,
        done_bb: BlockId,
    ) {
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let slen = self
            .b
            .call_ext(strlen_b, alloc::vec![cstr], FpMask::EMPTY, false);
        let trunc_s = self.b.alloc_synthetic_local();
        let z0 = self.b.imm(0);
        self.b.store_local(trunc_s, z0, StoreKind::I64);
        if let Some(Some(val_e)) = args.get(1) {
            let pres = self.optional_arg_present_val(val_e);
            self.emit_if_present(pres, |this| {
                if let RVal::Char { ptr: dp, len: dl } = this.eval_expr(val_e) {
                    let cp_pc = ensure_str_copy(this.m);
                    this.b.call(
                        cp_pc,
                        alloc::vec![dp, dl, cstr, slen],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    let tr = this.b.binop(BinOp::Lt, dl, slen);
                    this.b.store_local(trunc_s, tr, StoreKind::I64);
                }
            });
        }
        if let Some(Some(len_e)) = args.get(2) {
            let pres = self.optional_arg_present_val(len_e);
            self.emit_if_present(pres, |this| {
                let lp = this.eval_lvalue_ptr(len_e);
                let (_, sk, _, _, _) = load_store_for_scalar(len_e.ty.base);
                this.b.store(lp, slen, sk);
            });
        }
        if let Some(Some(st_e)) = args.get(3) {
            let pres = self.optional_arg_present_val(st_e);
            self.emit_if_present(pres, |this| {
                let sp = this.eval_lvalue_ptr(st_e);
                let t = this.b.load_local(trunc_s, LoadKind::I64);
                let st_v = this.b.neg(t);
                let (_, sk, _, _, _) = load_store_for_scalar(st_e.ty.base);
                this.b.store(sp, st_v, sk);
            });
        }
        self.b.jmp(done_bb);

        self.b.switch_to(bad_bb);
        if let Some(Some(val_e)) = args.get(1) {
            let pres = self.optional_arg_present_val(val_e);
            self.emit_if_present(pres, |this| {
                if let RVal::Char { ptr: dp, len: dl } = this.eval_expr(val_e) {
                    let cp_pc = ensure_str_copy(this.m);
                    let empty = this.m.intern_bytes(b"", false);
                    let ep = this.b.imm_data(empty);
                    let z = this.b.imm(0);
                    this.b.call(
                        cp_pc,
                        alloc::vec![dp, dl, ep, z],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                }
            });
        }
        if let Some(Some(len_e)) = args.get(2) {
            let pres = self.optional_arg_present_val(len_e);
            self.emit_if_present(pres, |this| {
                let lp = this.eval_lvalue_ptr(len_e);
                let z = this.b.imm(0);
                let (_, sk, _, _, _) = load_store_for_scalar(len_e.ty.base);
                this.b.store(lp, z, sk);
            });
        }
        if let Some(Some(st_e)) = args.get(3) {
            let pres = self.optional_arg_present_val(st_e);
            self.emit_if_present(pres, |this| {
                let sp = this.eval_lvalue_ptr(st_e);
                let one = this.b.imm(1);
                let (_, sk, _, _, _) = load_store_for_scalar(st_e.ty.base);
                this.b.store(sp, one, sk);
            });
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }
}
