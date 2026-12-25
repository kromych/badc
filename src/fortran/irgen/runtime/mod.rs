//! On-demand SSA runtime helpers for Fortran complex math, exponentiation,
//! character operations, unit I/O, and pseudo-random numbers.
//!
//! Each helper is synthesized directly via [`SsaBuilder`] on first use and calls
//! only standard C / math library functions so programs work uniformly across
//! `--interp`, `--jit`, and all five native targets without an external Fortran runtime.

mod direct;
mod io;
mod string;

use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_backend::debug_info::{VOID_PTR, VOID_TAG};
use crate::badc_codegen::ir::{ArgWidths, BinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::symbol::Linkage;
use crate::badc_codegen::symbol::SymbolClass;
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::{ArgPlacement, plan_param_regs_aggs};

use super::{ModuleIrGen, NEWUNIT_BASE, NEWUNIT_SLOTS, USER_UNIT_SLOTS};
use crate::badc_codegen::symbol::Symbol;

pub(crate) use self::direct::{
    ensure_io_direct_flush, ensure_io_direct_read, ensure_io_direct_seek,
};
pub(crate) use self::io::{
    REC_INLINE, TOK_INLINE, emit_ftell_i64, ensure_io_backspace, ensure_io_close_units,
    ensure_io_readline, ensure_io_rec_write, ensure_io_sync_mode, ensure_io_write_bytes,
    ensure_next_token, ensure_nml_scan, ensure_rec_release, ensure_rec_reserve,
};
pub(crate) use self::string::{
    ensure_adjust, ensure_index, ensure_len_trim, ensure_scan_verify, ensure_str_cmp,
    ensure_str_copy,
};

/// Map a Fortran I/O unit number to a slot index in `[0, TOTAL_UNIT_SLOTS)`, or `-1` if out of range.
/// User units `0..256` map to `0..256`; `NEWUNIT` values `-10..-265` map to `256..512`.
pub(crate) fn emit_unit_to_slot_idx(b: &mut SsaBuilder, unit: ValueId) -> ValueId {
    let idx_s = b.alloc_synthetic_local();
    let neg1 = b.imm(-1);
    b.store_local(idx_s, neg1, StoreKind::I64);
    let is_user = b.binop_imm(BinOp::Ult, unit, USER_UNIT_SLOTS);
    let user_bb = b.new_block();
    let chk_new_bb = b.new_block();
    let new_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(is_user, user_bb, chk_new_bb);

    b.switch_to(user_bb);
    b.store_local(idx_s, unit, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(chk_new_bb);
    let base_nu = b.imm(NEWUNIT_BASE);
    let delta = b.binop(BinOp::Sub, base_nu, unit);
    let is_new = b.binop_imm(BinOp::Ult, delta, NEWUNIT_SLOTS);
    b.branch_nonzero(is_new, new_bb, done_bb);

    b.switch_to(new_bb);
    let slot_idx = b.binop_imm(BinOp::Add, delta, USER_UNIT_SLOTS);
    b.store_local(idx_s, slot_idx, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.load_local(idx_s, LoadKind::I64)
}

/// Helper to start an internal runtime helper function and unpack its incoming parameters.
pub(super) fn begin_helper(
    m: &mut ModuleIrGen<'_>,
    name: &'static str,
    param_kinds: &[(LoadKind, bool)], // (kind, is_fp)
    ret_is_fp: bool,
    ret_tag: i64,
) -> (usize, SsaBuilder, Vec<ValueId>) {
    let ent_pc = m.alloc_ent_pc();
    m.runtime_pcs.insert(name, ent_pc);

    let mut b = SsaBuilder::hand_built(ent_pc, param_kinds.len(), false);
    b.set_name(String::from(name));
    let mut fp_mask = FpMask::EMPTY;
    let mut widths = ArgWidths::default();
    for (i, &(lk, is_fp)) in param_kinds.iter().enumerate() {
        if is_fp {
            b.mark_param_fp(i);
            fp_mask.set(i);
        }
        widths.set(i, u32::from(lk.bytes()));
    }
    b.set_param_widths(widths);
    b.set_ret_is_fp(ret_is_fp);
    let eff_tag = if ret_tag == 0 { VOID_TAG } else { ret_tag };
    b.set_ret_type_tag(eff_tag, m.target);
    let _alloca = b.alloca_init(0);

    if m.target.is_wasm() {
        let args = param_kinds
            .iter()
            .enumerate()
            .map(|(i, &(lk, _))| {
                let r = b.param_ref(i as u32, lk);
                if lk == LoadKind::F32 {
                    b.mark_f32(r)
                } else {
                    r
                }
            })
            .collect();
        return (ent_pc, b, args);
    }

    let plan = plan_param_regs_aggs(param_kinds.len(), &fp_mask, m.target.abi(), &[], widths);
    let mut args = Vec::with_capacity(param_kinds.len());
    for (i, &(lk, _)) in param_kinds.iter().enumerate() {
        let v = match plan.placements.get(i) {
            Some(ArgPlacement::IntReg(_)) | Some(ArgPlacement::FpReg(_)) => {
                let r = b.param_ref(i as u32, lk);
                if lk == LoadKind::F32 {
                    b.mark_f32(r)
                } else {
                    r
                }
            }
            _ => {
                let r = b.load_local(2 + i as i64, lk);
                if lk == LoadKind::F32 {
                    b.mark_f32(r)
                } else {
                    r
                }
            }
        };
        args.push(v);
    }
    (ent_pc, b, args)
}

pub(super) fn finish_helper(
    m: &mut ModuleIrGen<'_>,
    name: &'static str,
    ent_pc: usize,
    mut b: SsaBuilder,
    ret_tag: i64,
) -> usize {
    b.place_region_members();
    let mut func = b.finish();
    func.end_pc = ent_pc + 1;
    m.ssa_funcs.push(func);

    let mut sym = Symbol::named(String::from(name));
    sym.class = SymbolClass::Fun as i64;
    sym.val = ent_pc as i64;
    sym.defined_here = true;
    sym.type_ = if ret_tag == 0 { VOID_TAG } else { ret_tag };
    sym.linkage = Linkage::Internal;
    m.symbols.push(sym);
    ent_pc
}

/// Integer exponentiation `base ** exp` (`(i64, i64) -> i64`).
pub(crate) fn ensure_ipow(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_ipow";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[(LoadKind::I64, false), (LoadKind::I64, false)],
        false,
        Ty::LongLong as i64,
    );
    let base_s = b.alloc_synthetic_local();
    let exp_s = b.alloc_synthetic_local();
    let acc_s = b.alloc_synthetic_local();
    b.store_local(base_s, args[0], StoreKind::I64);
    b.store_local(exp_s, args[1], StoreKind::I64);
    let one = b.imm(1);
    b.store_local(acc_s, one, StoreKind::I64);

    let neg_bb = b.new_block();
    let loop_bb = b.new_block();
    let odd_bb = b.new_block();
    let step_bb = b.new_block();
    let done_bb = b.new_block();

    let is_neg = b.binop_imm(BinOp::Lt, args[1], 0);
    b.branch_nonzero(is_neg, neg_bb, loop_bb);

    // Negative integer exponent: 1**e = 1, (-1)**e = +/-1, else 0.
    b.switch_to(neg_bb);
    let bv = b.load_local(base_s, LoadKind::I64);
    let eq1 = b.binop_imm(BinOp::Eq, bv, 1);
    let ret1_bb = b.new_block();
    let chk_m1_bb = b.new_block();
    b.branch_nonzero(eq1, ret1_bb, chk_m1_bb);
    b.switch_to(ret1_bb);
    let r1 = b.imm(1);
    b.return_(r1);
    b.switch_to(chk_m1_bb);
    let eq_m1 = b.binop_imm(BinOp::Eq, bv, -1);
    let ret_m1_bb = b.new_block();
    let ret0_bb = b.new_block();
    b.branch_nonzero(eq_m1, ret_m1_bb, ret0_bb);
    b.switch_to(ret_m1_bb);
    let ev = b.load_local(exp_s, LoadKind::I64);
    let odd = b.binop_imm(BinOp::And, ev, 1);
    let odd_m1_bb = b.new_block();
    b.branch_nonzero(odd, odd_m1_bb, ret1_bb);
    b.switch_to(odd_m1_bb);
    let rm1 = b.imm(-1);
    b.return_(rm1);
    b.switch_to(ret0_bb);
    let r0 = b.imm(0);
    b.return_(r0);

    // Non-negative exponent: binary exponentiation.
    b.switch_to(loop_bb);
    let e = b.load_local(exp_s, LoadKind::I64);
    let gt0 = b.binop_imm(BinOp::Gt, e, 0);
    b.branch_nonzero(gt0, odd_bb, done_bb);

    b.switch_to(odd_bb);
    let bit = b.binop_imm(BinOp::And, e, 1);
    let mul_bb = b.new_block();
    b.branch_nonzero(bit, mul_bb, step_bb);

    b.switch_to(mul_bb);
    let acc = b.load_local(acc_s, LoadKind::I64);
    let cur_b = b.load_local(base_s, LoadKind::I64);
    let new_acc = b.binop(BinOp::Mul, acc, cur_b);
    b.store_local(acc_s, new_acc, StoreKind::I64);
    b.jmp(step_bb);

    b.switch_to(step_bb);
    let cur_b2 = b.load_local(base_s, LoadKind::I64);
    let sq = b.binop(BinOp::Mul, cur_b2, cur_b2);
    b.store_local(base_s, sq, StoreKind::I64);
    let e2 = b.load_local(exp_s, LoadKind::I64);
    let half = b.binop_imm(BinOp::Shru, e2, 1);
    b.store_local(exp_s, half, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(done_bb);
    let res = b.load_local(acc_s, LoadKind::I64);
    b.return_(res);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// Real(8) raised to integer exponent: `(f64, i64) -> f64`, computing `arith::rpowi`.
pub(crate) fn ensure_rpowi8(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_rpowi8";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[(LoadKind::F64, true), (LoadKind::I64, false)],
        true,
        Ty::Double as i64,
    );
    let base_s = b.alloc_synthetic_local();
    let exp_s = b.alloc_synthetic_local();
    let acc_s = b.alloc_synthetic_local();
    let neg_s = b.alloc_synthetic_local();
    b.store_local(base_s, args[0], StoreKind::F64);
    let one_i = b.imm(1.0f64.to_bits() as i64);
    let one_f = b.fp_cast(FpCastKind::BitsFp, one_i);
    b.store_local(acc_s, one_f, StoreKind::F64);

    let is_neg = b.binop_imm(BinOp::Lt, args[1], 0);
    b.store_local(neg_s, is_neg, StoreKind::I64);
    let neg_e = b.neg(args[1]);
    let fix_neg_bb = b.new_block();
    let set_pos_bb = b.new_block();
    let loop_bb = b.new_block();
    b.branch_nonzero(is_neg, fix_neg_bb, set_pos_bb);

    b.switch_to(fix_neg_bb);
    b.store_local(exp_s, neg_e, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(set_pos_bb);
    b.store_local(exp_s, args[1], StoreKind::I64);
    b.jmp(loop_bb);

    let odd_bb = b.new_block();
    let mul_bb = b.new_block();
    let step_bb = b.new_block();
    let done_bb = b.new_block();
    let recip_bb = b.new_block();
    let ret_bb = b.new_block();

    b.switch_to(loop_bb);
    let e = b.load_local(exp_s, LoadKind::I64);
    let gt0 = b.binop_imm(BinOp::Ugt, e, 0);
    b.branch_nonzero(gt0, odd_bb, done_bb);

    b.switch_to(odd_bb);
    let bit = b.binop_imm(BinOp::And, e, 1);
    b.branch_nonzero(bit, mul_bb, step_bb);

    b.switch_to(mul_bb);
    let acc = b.load_local(acc_s, LoadKind::F64);
    let cur = b.load_local(base_s, LoadKind::F64);
    let na = b.binop(BinOp::Fmul, acc, cur);
    b.store_local(acc_s, na, StoreKind::F64);
    b.jmp(step_bb);

    b.switch_to(step_bb);
    let cur2 = b.load_local(base_s, LoadKind::F64);
    let sq = b.binop(BinOp::Fmul, cur2, cur2);
    b.store_local(base_s, sq, StoreKind::F64);
    let e2 = b.load_local(exp_s, LoadKind::I64);
    let half = b.binop_imm(BinOp::Shru, e2, 1);
    b.store_local(exp_s, half, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(done_bb);
    let was_neg = b.load_local(neg_s, LoadKind::I64);
    b.branch_nonzero(was_neg, recip_bb, ret_bb);

    b.switch_to(recip_bb);
    let one_i2 = b.imm(1.0f64.to_bits() as i64);
    let one_f2 = b.fp_cast(FpCastKind::BitsFp, one_i2);
    let zero_i2 = b.imm(0.0f64.to_bits() as i64);
    let zero_f2 = b.fp_cast(FpCastKind::BitsFp, zero_i2);
    let acc2 = b.load_local(acc_s, LoadKind::F64);
    let acc_diff = b.binop(BinOp::Fsub, acc2, acc2);
    let acc_nonfin = b.binop(BinOp::Fne, acc_diff, zero_f2);
    let b0_diff = b.binop(BinOp::Fsub, args[0], args[0]);
    let b0_fin = b.binop(BinOp::Feq, b0_diff, zero_f2);
    let b0_nz = b.binop(BinOp::Fne, args[0], zero_f2);
    let b0_ok = b.binop(BinOp::And, b0_fin, b0_nz);
    let retry = b.binop(BinOp::And, acc_nonfin, b0_ok);
    let retry_bb = b.new_block();
    let do_inv_bb = b.new_block();
    b.branch_nonzero(retry, retry_bb, do_inv_bb);

    b.switch_to(retry_bb);
    let inv_b0 = b.binop(BinOp::Fdiv, one_f2, args[0]);
    b.store_local(base_s, inv_b0, StoreKind::F64);
    b.store_local(acc_s, one_f2, StoreKind::F64);
    b.store_local(exp_s, neg_e, StoreKind::I64);
    let z0 = b.imm(0);
    b.store_local(neg_s, z0, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(do_inv_bb);
    let inv = b.binop(BinOp::Fdiv, one_f2, acc2);
    b.store_local(acc_s, inv, StoreKind::F64);
    b.jmp(ret_bb);

    b.switch_to(ret_bb);
    let out = b.load_local(acc_s, LoadKind::F64);
    b.return_(out);

    finish_helper(m, NAME, ent_pc, b, Ty::Double as i64)
}

/// Complex(8) division using Smith's overflow-safe scaling, computing `arith::cdiv`:
/// `(ar: f64, ai: f64, br: f64, bi: f64, out_ptr: ptr)` stores `(re, im)` at `out_ptr`.
pub(crate) fn ensure_cdiv8(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_cdiv8";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (ar, ai, br, bi, out) = (args[0], args[1], args[2], args[3], args[4]);
    let zero_i = b.imm(0.0f64.to_bits() as i64);
    let zero = b.fp_cast(FpCastKind::BitsFp, zero_i);
    let one_i = b.imm(1.0f64.to_bits() as i64);
    let one = b.fp_cast(FpCastKind::BitsFp, one_i);
    let qtr_i = b.imm(0.25f64.to_bits() as i64);
    let qtr = b.fp_cast(FpCastKind::BitsFp, qtr_i);
    let four_i = b.imm(4.0f64.to_bits() as i64);
    let four = b.fp_cast(FpCastKind::BitsFp, four_i);
    let inf_i = b.imm(f64::INFINITY.to_bits() as i64);
    let inf = b.fp_cast(FpCastKind::BitsFp, inf_i);
    let hi_lim_i = b.imm(1.0e300f64.to_bits() as i64);
    let hi_lim = b.fp_cast(FpCastKind::BitsFp, hi_lim_i);
    let lo_lim_i = b.imm(1.0e-300f64.to_bits() as i64);
    let lo_lim = b.fp_cast(FpCastKind::BitsFp, lo_lim_i);
    let up_i = b.imm(f64::from_bits((1023u64 + 108) << 52).to_bits() as i64);
    let up = b.fp_cast(FpCastKind::BitsFp, up_i);

    let ar_diff = b.binop(BinOp::Fsub, ar, ar);
    let ai_diff = b.binop(BinOp::Fsub, ai, ai);
    let ar_fin = b.binop(BinOp::Feq, ar_diff, zero);
    let ai_fin = b.binop(BinOp::Feq, ai_diff, zero);
    let a_fin = b.binop(BinOp::And, ar_fin, ai_fin);
    let br_diff = b.binop(BinOp::Fsub, br, br);
    let bi_diff = b.binop(BinOp::Fsub, bi, bi);
    let br_fin = b.binop(BinOp::Feq, br_diff, zero);
    let bi_fin = b.binop(BinOp::Feq, bi_diff, zero);
    let b_fin = b.binop(BinOp::And, br_fin, bi_fin);
    let abs_ar = b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![ar]);
    let abs_ai = b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![ai]);
    let abs_br = b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![br]);
    let abs_bi = b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![bi]);
    let br_inf = b.binop(BinOp::Feq, abs_br, inf);
    let bi_inf = b.binop(BinOp::Feq, abs_bi, inf);
    let b_has_inf = b.binop(BinOp::Or, br_inf, bi_inf);
    let fin_over_inf = b.binop(BinOp::And, a_fin, b_has_inf);
    let zero_ret_bb = b.new_block();
    let chk_a_bb = b.new_block();
    b.branch_nonzero(fin_over_inf, zero_ret_bb, chk_a_bb);

    b.switch_to(zero_ret_bb);
    b.store(out, zero, StoreKind::F64);
    let out_iz = b.binop_imm(BinOp::Add, out, 8);
    b.store(out_iz, zero, StoreKind::F64);
    b.return_none();

    b.switch_to(chk_a_bb);
    let ar_s = b.alloc_synthetic_local();
    let ai_s = b.alloc_synthetic_local();
    let br_s = b.alloc_synthetic_local();
    let bi_s = b.alloc_synthetic_local();
    let scale_s = b.alloc_synthetic_local();
    b.store_local(ar_s, ar, StoreKind::F64);
    b.store_local(ai_s, ai, StoreKind::F64);
    b.store_local(br_s, br, StoreKind::F64);
    b.store_local(bi_s, bi, StoreKind::F64);
    b.store_local(scale_s, one, StoreKind::F64);

    let ar_big = b.binop(BinOp::Fgt, abs_ar, hi_lim);
    let ai_big = b.binop(BinOp::Fgt, abs_ai, hi_lim);
    let a_any_big = b.binop(BinOp::Or, ar_big, ai_big);
    let a_big = b.binop(BinOp::And, a_fin, a_any_big);
    let scale_a_bb = b.new_block();
    let chk_b_bb = b.new_block();
    b.branch_nonzero(a_big, scale_a_bb, chk_b_bb);

    b.switch_to(scale_a_bb);
    let sar = b.binop(BinOp::Fmul, ar, qtr);
    let sai = b.binop(BinOp::Fmul, ai, qtr);
    b.store_local(ar_s, sar, StoreKind::F64);
    b.store_local(ai_s, sai, StoreKind::F64);
    b.store_local(scale_s, four, StoreKind::F64);
    b.jmp(chk_b_bb);

    b.switch_to(chk_b_bb);
    let br_big = b.binop(BinOp::Fgt, abs_br, hi_lim);
    let bi_big = b.binop(BinOp::Fgt, abs_bi, hi_lim);
    let b_any_big = b.binop(BinOp::Or, br_big, bi_big);
    let b_big = b.binop(BinOp::And, b_fin, b_any_big);
    let scale_b_hi_bb = b.new_block();
    let chk_b_lo_bb = b.new_block();
    let scale_b_lo_bb = b.new_block();
    let body_bb = b.new_block();
    b.branch_nonzero(b_big, scale_b_hi_bb, chk_b_lo_bb);

    b.switch_to(scale_b_hi_bb);
    let sbr = b.binop(BinOp::Fmul, br, qtr);
    let sbi = b.binop(BinOp::Fmul, bi, qtr);
    let cur_sc1 = b.load_local(scale_s, LoadKind::F64);
    let nsc1 = b.binop(BinOp::Fmul, cur_sc1, qtr);
    b.store_local(br_s, sbr, StoreKind::F64);
    b.store_local(bi_s, sbi, StoreKind::F64);
    b.store_local(scale_s, nsc1, StoreKind::F64);
    b.jmp(body_bb);

    b.switch_to(chk_b_lo_bb);
    let br_z = b.binop(BinOp::Feq, br, zero);
    let bi_z = b.binop(BinOp::Feq, bi, zero);
    let b_is_zero = b.binop(BinOp::And, br_z, bi_z);
    let zero_div_bb = b.new_block();
    let chk_b_tiny_bb = b.new_block();
    b.branch_nonzero(b_is_zero, zero_div_bb, chk_b_tiny_bb);

    // C99 G.5.1: (ar, ai) / (+/-0.0, +/-0.0) = copysign(Inf, br) * (ar, ai).
    b.switch_to(zero_div_bb);
    let br_bits = b.fp_cast(FpCastKind::FpBits, br);
    let sgn_mask = b.imm(i64::MIN);
    let sgn_bit = b.binop(BinOp::And, br_bits, sgn_mask);
    let sinf_bits = b.binop(BinOp::Or, sgn_bit, inf_i);
    let sinf = b.fp_cast(FpCastKind::BitsFp, sinf_bits);
    let zdiv_re = b.binop(BinOp::Fmul, sinf, ar);
    let zdiv_im = b.binop(BinOp::Fmul, sinf, ai);
    b.store(out, zdiv_re, StoreKind::F64);
    let out_izd = b.binop_imm(BinOp::Add, out, 8);
    b.store(out_izd, zdiv_im, StoreKind::F64);
    b.return_none();

    b.switch_to(chk_b_tiny_bb);
    let br_lo = b.binop(BinOp::Flt, abs_br, lo_lim);
    let bi_lo = b.binop(BinOp::Flt, abs_bi, lo_lim);
    let b_both_lo = b.binop(BinOp::And, br_lo, bi_lo);
    let b_tiny = b.binop(BinOp::And, b_fin, b_both_lo);
    b.branch_nonzero(b_tiny, scale_b_lo_bb, body_bb);

    b.switch_to(scale_b_lo_bb);
    let sbr2 = b.binop(BinOp::Fmul, br, up);
    let sbi2 = b.binop(BinOp::Fmul, bi, up);
    let cur_sc2 = b.load_local(scale_s, LoadKind::F64);
    let nsc2 = b.binop(BinOp::Fmul, cur_sc2, up);
    b.store_local(br_s, sbr2, StoreKind::F64);
    b.store_local(bi_s, sbi2, StoreKind::F64);
    b.store_local(scale_s, nsc2, StoreKind::F64);
    b.jmp(body_bb);

    b.switch_to(body_bb);
    let ear = b.load_local(ar_s, LoadKind::F64);
    let eai = b.load_local(ai_s, LoadKind::F64);
    let ebr = b.load_local(br_s, LoadKind::F64);
    let ebi = b.load_local(bi_s, LoadKind::F64);
    let sc = b.load_local(scale_s, LoadKind::F64);
    let abr = b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![ebr]);
    let abi = b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![ebi]);
    let re_s = b.alloc_synthetic_local();
    let im_s = b.alloc_synthetic_local();
    let ge = b.binop(BinOp::Fge, abr, abi);
    let ge_bb = b.new_block();
    let lt_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(ge, ge_bb, lt_bb);

    // |ebr| >= |ebi|: r = ebi / ebr, d = ebr + ebi * r, re = (ear + eai * r) / d, im = (eai - ear * r) / d
    b.switch_to(ge_bb);
    let r = b.binop(BinOp::Fdiv, ebi, ebr);
    let bi_r = b.binop(BinOp::Fmul, ebi, r);
    let d = b.binop(BinOp::Fadd, ebr, bi_r);
    let ai_r = b.binop(BinOp::Fmul, eai, r);
    let num_re = b.binop(BinOp::Fadd, ear, ai_r);
    let res_re = b.binop(BinOp::Fdiv, num_re, d);
    let ar_r = b.binop(BinOp::Fmul, ear, r);
    let num_im = b.binop(BinOp::Fsub, eai, ar_r);
    let res_im = b.binop(BinOp::Fdiv, num_im, d);
    b.store_local(re_s, res_re, StoreKind::F64);
    b.store_local(im_s, res_im, StoreKind::F64);
    b.jmp(done_bb);

    // |ebr| < |ebi|: r = ebr / ebi, d = ebi + ebr * r, re = (ear * r + eai) / d, im = (eai * r - ear) / d
    b.switch_to(lt_bb);
    let r2 = b.binop(BinOp::Fdiv, ebr, ebi);
    let br_r = b.binop(BinOp::Fmul, ebr, r2);
    let d2 = b.binop(BinOp::Fadd, ebi, br_r);
    let ar_r2 = b.binop(BinOp::Fmul, ear, r2);
    let num_re2 = b.binop(BinOp::Fadd, ar_r2, eai);
    let res_re2 = b.binop(BinOp::Fdiv, num_re2, d2);
    let ai_r2 = b.binop(BinOp::Fmul, eai, r2);
    let num_im2 = b.binop(BinOp::Fsub, ai_r2, ear);
    let res_im2 = b.binop(BinOp::Fdiv, num_im2, d2);
    b.store_local(re_s, res_re2, StoreKind::F64);
    b.store_local(im_s, res_im2, StoreKind::F64);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    let raw_re = b.load_local(re_s, LoadKind::F64);
    let raw_im = b.load_local(im_s, LoadKind::F64);
    let out_re = b.binop(BinOp::Fmul, raw_re, sc);
    let out_im = b.binop(BinOp::Fmul, raw_im, sc);
    b.store(out, out_re, StoreKind::F64);
    let out_im_p = b.binop_imm(BinOp::Add, out, 8);
    b.store(out_im_p, out_im, StoreKind::F64);
    b.return_none();

    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Complex(8) sqrt: `(ar: f64, ai: f64, out_ptr: ptr)`.
pub(crate) fn ensure_csqrt8(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_csqrt8";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let hypot_b = m.ensure_libc_fn(
        "hypot",
        &[Ty::Double as i64, Ty::Double as i64],
        Ty::Double as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (ar, ai, out) = (args[0], args[1], args[2]);
    let zero_i = b.imm(0.0f64.to_bits() as i64);
    let zero = b.fp_cast(FpCastKind::BitsFp, zero_i);
    let one_i = b.imm(1.0f64.to_bits() as i64);
    let one = b.fp_cast(FpCastKind::BitsFp, one_i);
    let half_i = b.imm(0.5f64.to_bits() as i64);
    let half = b.fp_cast(FpCastKind::BitsFp, half_i);
    let qtr_i = b.imm(0.25f64.to_bits() as i64);
    let qtr = b.fp_cast(FpCastKind::BitsFp, qtr_i);
    let two_i = b.imm(2.0f64.to_bits() as i64);
    let two = b.fp_cast(FpCastKind::BitsFp, two_i);
    let lim_i = b.imm(1.0e300f64.to_bits() as i64);
    let lim = b.fp_cast(FpCastKind::BitsFp, lim_i);
    let lo_lim_i = b.imm(1.0e-300f64.to_bits() as i64);
    let lo_lim = b.fp_cast(FpCastKind::BitsFp, lo_lim_i);
    let up_i = b.imm(f64::from_bits((1023u64 + 108) << 52).to_bits() as i64);
    let up = b.fp_cast(FpCastKind::BitsFp, up_i);
    let dn_i = b.imm(f64::from_bits((1023u64 - 54) << 52).to_bits() as i64);
    let dn = b.fp_cast(FpCastKind::BitsFp, dn_i);
    let inf_i = b.imm(f64::INFINITY.to_bits() as i64);
    let inf = b.fp_cast(FpCastKind::BitsFp, inf_i);

    let ar_s = b.alloc_synthetic_local();
    let ai_s = b.alloc_synthetic_local();
    let mul_s = b.alloc_synthetic_local();
    b.store_local(ar_s, ar, StoreKind::F64);
    b.store_local(ai_s, ai, StoreKind::F64);
    b.store_local(mul_s, one, StoreKind::F64);

    let abs_ar = b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![ar]);
    let abs_ai = b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![ai]);
    let ai_is_inf = b.binop(BinOp::Feq, abs_ai, inf);
    let ai_inf_bb = b.new_block();
    let chk_scale_bb = b.new_block();
    b.branch_nonzero(ai_is_inf, ai_inf_bb, chk_scale_bb);

    b.switch_to(ai_inf_bb);
    b.store(out, inf, StoreKind::F64);
    let o_ai_inf = b.binop_imm(BinOp::Add, out, 8);
    b.store(o_ai_inf, ai, StoreKind::F64);
    b.return_none();

    b.switch_to(chk_scale_bb);
    let ar_diff = b.binop(BinOp::Fsub, ar, ar);
    let ai_diff = b.binop(BinOp::Fsub, ai, ai);
    let ar_fin = b.binop(BinOp::Feq, ar_diff, zero);
    let ai_fin = b.binop(BinOp::Feq, ai_diff, zero);
    let both_fin = b.binop(BinOp::And, ar_fin, ai_fin);
    let big_r = b.binop(BinOp::Fgt, abs_ar, lim);
    let big_i = b.binop(BinOp::Fgt, abs_ai, lim);
    let is_big = b.binop(BinOp::Or, big_r, big_i);
    let need_scale_dn = b.binop(BinOp::And, both_fin, is_big);
    let scale_bb = b.new_block();
    let chk_tiny_bb = b.new_block();
    let scale_up_bb = b.new_block();
    let body_bb = b.new_block();
    b.branch_nonzero(need_scale_dn, scale_bb, chk_tiny_bb);

    b.switch_to(scale_bb);
    let s_ar = b.binop(BinOp::Fmul, ar, qtr);
    let s_ai = b.binop(BinOp::Fmul, ai, qtr);
    b.store_local(ar_s, s_ar, StoreKind::F64);
    b.store_local(ai_s, s_ai, StoreKind::F64);
    b.store_local(mul_s, two, StoreKind::F64);
    b.jmp(body_bb);

    b.switch_to(chk_tiny_bb);
    let tiny_r = b.binop(BinOp::Flt, abs_ar, lo_lim);
    let tiny_i = b.binop(BinOp::Flt, abs_ai, lo_lim);
    let is_tiny = b.binop(BinOp::And, tiny_r, tiny_i);
    let need_scale_up = b.binop(BinOp::And, both_fin, is_tiny);
    b.branch_nonzero(need_scale_up, scale_up_bb, body_bb);

    b.switch_to(scale_up_bb);
    let u_ar = b.binop(BinOp::Fmul, ar, up);
    let u_ai = b.binop(BinOp::Fmul, ai, up);
    b.store_local(ar_s, u_ar, StoreKind::F64);
    b.store_local(ai_s, u_ai, StoreKind::F64);
    b.store_local(mul_s, dn, StoreKind::F64);
    b.jmp(body_bb);

    b.switch_to(body_bb);
    let sr = b.load_local(ar_s, LoadKind::F64);
    let si = b.load_local(ai_s, LoadKind::F64);
    let mul = b.load_local(mul_s, LoadKind::F64);
    let mut fpm = FpMask::EMPTY;
    fpm.set(0);
    fpm.set(1);
    let mag = b.call_c(hypot_b, alloc::vec![sr, si], fpm, true);

    let re_s = b.alloc_synthetic_local();
    let im_s = b.alloc_synthetic_local();
    let done_bb = b.new_block();

    let re_nonneg = b.binop(BinOp::Fge, sr, zero);
    let pos_bb = b.new_block();
    let neg_bb = b.new_block();
    b.branch_nonzero(re_nonneg, pos_bb, neg_bb);

    // sr >= 0: t = sqrt(0.5 * (mag + sr)); re = t; im = (t == 0 ? si : si / (2*t))
    b.switch_to(pos_bb);
    let sum = b.binop(BinOp::Fadd, mag, sr);
    let prod = b.binop(BinOp::Fmul, half, sum);
    let t = b.intrinsic(Intrinsic::Sqrt as i64, alloc::vec![prod]);
    let t_is_z = b.binop(BinOp::Feq, t, zero);
    let p_z_bb = b.new_block();
    let p_nz_bb = b.new_block();
    b.branch_nonzero(t_is_z, p_z_bb, p_nz_bb);
    b.switch_to(p_z_bb);
    b.store_local(re_s, zero, StoreKind::F64);
    b.store_local(im_s, si, StoreKind::F64);
    b.jmp(done_bb);
    b.switch_to(p_nz_bb);
    let two_t = b.binop(BinOp::Fadd, t, t);
    let im = b.binop(BinOp::Fdiv, si, two_t);
    b.store_local(re_s, t, StoreKind::F64);
    b.store_local(im_s, im, StoreKind::F64);
    b.jmp(done_bb);

    // sr < 0: t = sqrt(0.5 * (mag - sr)); im = (signbit(si) ? -t : t); re = si / (2*im)
    b.switch_to(neg_bb);
    let diff = b.binop(BinOp::Fsub, mag, sr);
    let prod2 = b.binop(BinOp::Fmul, half, diff);
    let t2 = b.intrinsic(Intrinsic::Sqrt as i64, alloc::vec![prod2]);
    let si_bits = b.fp_cast(FpCastKind::FpBits, si);
    let si_neg = b.binop_imm(BinOp::Lt, si_bits, 0);
    let n_neg_bb = b.new_block();
    let n_pos_bb = b.new_block();
    b.branch_nonzero(si_neg, n_neg_bb, n_pos_bb);

    b.switch_to(n_neg_bb);
    let im_neg = b.fneg(t2);
    let two_im = b.binop(BinOp::Fadd, im_neg, im_neg);
    let re_neg = b.binop(BinOp::Fdiv, si, two_im);
    b.store_local(re_s, re_neg, StoreKind::F64);
    b.store_local(im_s, im_neg, StoreKind::F64);
    b.jmp(done_bb);

    b.switch_to(n_pos_bb);
    let two_t2 = b.binop(BinOp::Fadd, t2, t2);
    let re_pos = b.binop(BinOp::Fdiv, si, two_t2);
    b.store_local(re_s, re_pos, StoreKind::F64);
    b.store_local(im_s, t2, StoreKind::F64);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    let raw_re = b.load_local(re_s, LoadKind::F64);
    let raw_im = b.load_local(im_s, LoadKind::F64);
    let out_re = b.binop(BinOp::Fmul, raw_re, mul);
    let out_im = b.binop(BinOp::Fmul, raw_im, mul);
    b.store(out, out_re, StoreKind::F64);
    let o_im = b.binop_imm(BinOp::Add, out, 8);
    b.store(o_im, out_im, StoreKind::F64);
    b.return_none();

    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Complex(8) exp: `exp(a + bi) = exp(a) * (cos(b) + i*sin(b))`.
pub(crate) fn ensure_cexp8(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_cexp8";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let exp_b = m.ensure_libc_fn("exp", &[Ty::Double as i64], Ty::Double as i64, false);
    let cos_b = m.ensure_libc_fn("cos", &[Ty::Double as i64], Ty::Double as i64, false);
    let sin_b = m.ensure_libc_fn("sin", &[Ty::Double as i64], Ty::Double as i64, false);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let mut fp1 = FpMask::EMPTY;
    fp1.set(0);
    let ea = b.call_c(exp_b, alloc::vec![args[0]], fp1.clone(), true);
    let cb = b.call_c(cos_b, alloc::vec![args[1]], fp1.clone(), true);
    let sb = b.call_c(sin_b, alloc::vec![args[1]], fp1, true);
    let re = b.binop(BinOp::Fmul, ea, cb);
    let im = b.binop(BinOp::Fmul, ea, sb);
    b.store(args[2], re, StoreKind::F64);
    let out_im = b.binop_imm(BinOp::Add, args[2], 8);
    b.store(out_im, im, StoreKind::F64);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Complex(8) natural log: `log(a + bi) = log(hypot(a, b)) + i*atan2(b, a)`.
pub(crate) fn ensure_clog8(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_clog8";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let hypot_b = m.ensure_libc_fn(
        "hypot",
        &[Ty::Double as i64, Ty::Double as i64],
        Ty::Double as i64,
        false,
    );
    let log_b = m.ensure_libc_fn("log", &[Ty::Double as i64], Ty::Double as i64, false);
    let atan2_b = m.ensure_libc_fn(
        "atan2",
        &[Ty::Double as i64, Ty::Double as i64],
        Ty::Double as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let mut fp1 = FpMask::EMPTY;
    fp1.set(0);
    let mut fp2 = FpMask::EMPTY;
    fp2.set(0);
    fp2.set(1);
    let mag = b.call_c(hypot_b, alloc::vec![args[0], args[1]], fp2.clone(), true);
    let re = b.call_c(log_b, alloc::vec![mag], fp1, true);
    let im = b.call_c(atan2_b, alloc::vec![args[1], args[0]], fp2, true);
    b.store(args[2], re, StoreKind::F64);
    let out_im = b.binop_imm(BinOp::Add, args[2], 8);
    b.store(out_im, im, StoreKind::F64);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Complex(8) power: `(ar + ai*i) ** (br + bi*i) -> *out_ptr`, handling `a == 0` and real `b`
/// without producing `0 * (-Inf) = NaN` artifacts.
pub(crate) fn ensure_cpow8(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_cpow8";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let clog = ensure_clog8(m);
    let cexp = ensure_cexp8(m);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (ar, ai, br, bi, out) = (args[0], args[1], args[2], args[3], args[4]);
    let zero_i = b.imm(0.0f64.to_bits() as i64);
    let zf = b.fp_cast(FpCastKind::BitsFp, zero_i);
    let one_i = b.imm(1.0f64.to_bits() as i64);
    let onef = b.fp_cast(FpCastKind::BitsFp, one_i);

    let ar_z = b.binop(BinOp::Feq, ar, zf);
    let ai_z = b.binop(BinOp::Feq, ai, zf);
    let a_zero = b.binop(BinOp::And, ar_z, ai_z);
    let bi_z = b.binop(BinOp::Feq, bi, zf);
    let a_zero_real_b = b.binop(BinOp::And, a_zero, bi_z);

    let az_bb = b.new_block();
    let az_pos_bb = b.new_block();
    let ret_one_bb = b.new_block();
    let ret_zero_bb = b.new_block();
    let gen_bb = b.new_block();
    let real_b_bb = b.new_block();
    let full_b_bb = b.new_block();
    let exp_bb = b.new_block();

    b.branch_nonzero(a_zero_real_b, az_bb, gen_bb);

    b.switch_to(az_bb);
    let br_z = b.binop(BinOp::Feq, br, zf);
    b.branch_nonzero(br_z, ret_one_bb, az_pos_bb);

    b.switch_to(az_pos_bb);
    let br_gt0 = b.binop(BinOp::Fgt, br, zf);
    b.branch_nonzero(br_gt0, ret_zero_bb, gen_bb);

    b.switch_to(ret_one_bb);
    b.store(out, onef, StoreKind::F64);
    let o_im1 = b.binop_imm(BinOp::Add, out, 8);
    b.store(o_im1, zf, StoreKind::F64);
    b.return_none();

    b.switch_to(ret_zero_bb);
    b.store(out, zf, StoreKind::F64);
    let o_im2 = b.binop_imm(BinOp::Add, out, 8);
    b.store(o_im2, zf, StoreKind::F64);
    b.return_none();

    b.switch_to(gen_bb);
    let mut fp2 = FpMask::EMPTY;
    fp2.set(0);
    fp2.set(1);
    b.call(
        clog,
        alloc::vec![ar, ai, out],
        3,
        false,
        fp2.clone(),
        CallConv::Target,
    );
    let lr = b.load(out, LoadKind::F64);
    let o_im3 = b.binop_imm(BinOp::Add, out, 8);
    let li = b.load(o_im3, LoadKind::F64);
    let re_s = b.alloc_synthetic_local();
    let im_s = b.alloc_synthetic_local();
    b.branch_nonzero(bi_z, real_b_bb, full_b_bb);

    b.switch_to(real_b_bb);
    let r_re = b.binop(BinOp::Fmul, br, lr);
    let r_im = b.binop(BinOp::Fmul, br, li);
    b.store_local(re_s, r_re, StoreKind::F64);
    b.store_local(im_s, r_im, StoreKind::F64);
    b.jmp(exp_bb);

    b.switch_to(full_b_bb);
    let m1 = b.binop(BinOp::Fmul, br, lr);
    let m2 = b.binop(BinOp::Fmul, bi, li);
    let f_re = b.binop(BinOp::Fsub, m1, m2);
    let m3 = b.binop(BinOp::Fmul, br, li);
    let m4 = b.binop(BinOp::Fmul, bi, lr);
    let f_im = b.binop(BinOp::Fadd, m3, m4);
    b.store_local(re_s, f_re, StoreKind::F64);
    b.store_local(im_s, f_im, StoreKind::F64);
    b.jmp(exp_bb);

    b.switch_to(exp_bb);
    let p_re = b.load_local(re_s, LoadKind::F64);
    let p_im = b.load_local(im_s, LoadKind::F64);
    b.call(
        cexp,
        alloc::vec![p_re, p_im, out],
        3,
        false,
        fp2,
        CallConv::Target,
    );
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Complex(8) sin / cos: `sin(a+bi) = sin(a)cosh(b) + i*cos(a)sinh(b)`,
/// `cos(a+bi) = cos(a)cosh(b) - i*sin(a)sinh(b)`.
pub(crate) fn ensure_csincos8(m: &mut ModuleIrGen<'_>, is_cos: bool) -> usize {
    let name = if is_cos { "__f90_ccos8" } else { "__f90_csin8" };
    if let Some(&pc) = m.runtime_pcs.get(name) {
        return pc;
    }
    let sin_b = m.ensure_libc_fn("sin", &[Ty::Double as i64], Ty::Double as i64, false);
    let cos_b = m.ensure_libc_fn("cos", &[Ty::Double as i64], Ty::Double as i64, false);
    let sinh_b = m.ensure_libc_fn("sinh", &[Ty::Double as i64], Ty::Double as i64, false);
    let cosh_b = m.ensure_libc_fn("cosh", &[Ty::Double as i64], Ty::Double as i64, false);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        name,
        &[
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let mut fp1 = FpMask::EMPTY;
    fp1.set(0);
    let sa = b.call_c(sin_b, alloc::vec![args[0]], fp1.clone(), true);
    let ca = b.call_c(cos_b, alloc::vec![args[0]], fp1.clone(), true);
    let shb = b.call_c(sinh_b, alloc::vec![args[1]], fp1.clone(), true);
    let chb = b.call_c(cosh_b, alloc::vec![args[1]], fp1, true);
    let (re, im) = if is_cos {
        let r = b.binop(BinOp::Fmul, ca, chb);
        let p = b.binop(BinOp::Fmul, sa, shb);
        (r, b.fneg(p))
    } else {
        (b.binop(BinOp::Fmul, sa, chb), b.binop(BinOp::Fmul, ca, shb))
    };
    b.store(args[2], re, StoreKind::F64);
    let out_im = b.binop_imm(BinOp::Add, args[2], 8);
    b.store(out_im, im, StoreKind::F64);
    b.return_none();
    finish_helper(m, name, ent_pc, b, 0)
}

/// Complex(8) integer power, computing `arith::cpowi`: `(ar: f64, ai: f64, exp: i64, out_ptr: ptr)`.
pub(crate) fn ensure_cpowi8(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_cpowi8";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let cdiv_pc = ensure_cdiv8(m);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::F64, true),
            (LoadKind::F64, true),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let br_s = b.alloc_synthetic_local();
    let bi_s = b.alloc_synthetic_local();
    let ar_s = b.alloc_synthetic_local();
    let ai_s = b.alloc_synthetic_local();
    let exp_s = b.alloc_synthetic_local();
    let neg_s = b.alloc_synthetic_local();
    let has_acc_s = b.alloc_synthetic_local();

    b.store_local(br_s, args[0], StoreKind::F64);
    b.store_local(bi_s, args[1], StoreKind::F64);
    let one_i = b.imm(1.0f64.to_bits() as i64);
    let one_f = b.fp_cast(FpCastKind::BitsFp, one_i);
    let zero_i = b.imm(0.0f64.to_bits() as i64);
    let zero_f = b.fp_cast(FpCastKind::BitsFp, zero_i);
    let zero_int = b.imm(0);
    let one_int = b.imm(1);
    b.store_local(ar_s, one_f, StoreKind::F64);
    b.store_local(ai_s, zero_f, StoreKind::F64);
    b.store_local(has_acc_s, zero_int, StoreKind::I64);

    let is_neg = b.binop_imm(BinOp::Lt, args[2], 0);
    b.store_local(neg_s, is_neg, StoreKind::I64);
    let ne = b.neg(args[2]);
    let fix_neg = b.new_block();
    let set_pos = b.new_block();
    let loop_bb = b.new_block();
    b.branch_nonzero(is_neg, fix_neg, set_pos);
    b.switch_to(fix_neg);
    b.store_local(exp_s, ne, StoreKind::I64);
    b.jmp(loop_bb);
    b.switch_to(set_pos);
    b.store_local(exp_s, args[2], StoreKind::I64);
    b.jmp(loop_bb);

    let odd_bb = b.new_block();
    let mul_bb = b.new_block();
    let mul_first_bb = b.new_block();
    let mul_next_bb = b.new_block();
    let step_bb = b.new_block();
    let sq_bb = b.new_block();
    let done_bb = b.new_block();
    let recip_bb = b.new_block();
    let store_bb = b.new_block();

    b.switch_to(loop_bb);
    let e = b.load_local(exp_s, LoadKind::I64);
    let gt0 = b.binop_imm(BinOp::Ugt, e, 0);
    b.branch_nonzero(gt0, odd_bb, done_bb);

    b.switch_to(odd_bb);
    let bit = b.binop_imm(BinOp::And, e, 1);
    b.branch_nonzero(bit, mul_bb, step_bb);

    b.switch_to(mul_bb);
    let br = b.load_local(br_s, LoadKind::F64);
    let bi = b.load_local(bi_s, LoadKind::F64);
    let has_acc = b.load_local(has_acc_s, LoadKind::I64);
    b.branch_nonzero(has_acc, mul_next_bb, mul_first_bb);

    b.switch_to(mul_first_bb);
    b.store_local(ar_s, br, StoreKind::F64);
    b.store_local(ai_s, bi, StoreKind::F64);
    b.store_local(has_acc_s, one_int, StoreKind::I64);
    b.jmp(step_bb);

    b.switch_to(mul_next_bb);
    let ar = b.load_local(ar_s, LoadKind::F64);
    let ai = b.load_local(ai_s, LoadKind::F64);
    let t1 = b.binop(BinOp::Fmul, ar, br);
    let t2 = b.binop(BinOp::Fmul, ai, bi);
    let nar = b.binop(BinOp::Fsub, t1, t2);
    let t3 = b.binop(BinOp::Fmul, ar, bi);
    let t4 = b.binop(BinOp::Fmul, ai, br);
    let nai = b.binop(BinOp::Fadd, t3, t4);
    b.store_local(ar_s, nar, StoreKind::F64);
    b.store_local(ai_s, nai, StoreKind::F64);
    b.jmp(step_bb);

    b.switch_to(step_bb);
    let e2 = b.load_local(exp_s, LoadKind::I64);
    let half = b.binop_imm(BinOp::Shru, e2, 1);
    b.store_local(exp_s, half, StoreKind::I64);
    let more = b.binop_imm(BinOp::Ugt, half, 0);
    b.branch_nonzero(more, sq_bb, done_bb);

    b.switch_to(sq_bb);
    let br2 = b.load_local(br_s, LoadKind::F64);
    let bi2 = b.load_local(bi_s, LoadKind::F64);
    let b1 = b.binop(BinOp::Fmul, br2, br2);
    let b2 = b.binop(BinOp::Fmul, bi2, bi2);
    let nbr = b.binop(BinOp::Fsub, b1, b2);
    let b3 = b.binop(BinOp::Fmul, br2, bi2);
    let nbi = b.binop(BinOp::Fadd, b3, b3);
    b.store_local(br_s, nbr, StoreKind::F64);
    b.store_local(bi_s, nbi, StoreKind::F64);
    b.jmp(loop_bb);

    b.switch_to(done_bb);
    let wn = b.load_local(neg_s, LoadKind::I64);
    b.branch_nonzero(wn, recip_bb, store_bb);

    b.switch_to(recip_bb);
    let ar3 = b.load_local(ar_s, LoadKind::F64);
    let ai3 = b.load_local(ai_s, LoadKind::F64);
    let one_i2 = b.imm(1.0f64.to_bits() as i64);
    let one_f2 = b.fp_cast(FpCastKind::BitsFp, one_i2);
    let zero_i2 = b.imm(0.0f64.to_bits() as i64);
    let zero_f2 = b.fp_cast(FpCastKind::BitsFp, zero_i2);
    let ar3_diff = b.binop(BinOp::Fsub, ar3, ar3);
    let ai3_diff = b.binop(BinOp::Fsub, ai3, ai3);
    let ar3_nf = b.binop(BinOp::Fne, ar3_diff, zero_f2);
    let ai3_nf = b.binop(BinOp::Fne, ai3_diff, zero_f2);
    let acc_nonfin = b.binop(BinOp::Or, ar3_nf, ai3_nf);
    let ar3_z = b.binop(BinOp::Feq, ar3, zero_f2);
    let ai3_z = b.binop(BinOp::Feq, ai3, zero_f2);
    let acc_zero = b.binop(BinOp::And, ar3_z, ai3_z);
    let acc_bad = b.binop(BinOp::Or, acc_nonfin, acc_zero);
    let b0_diff = b.binop(BinOp::Fsub, args[0], args[0]);
    let b1_diff = b.binop(BinOp::Fsub, args[1], args[1]);
    let b0_fin = b.binop(BinOp::Feq, b0_diff, zero_f2);
    let b1_fin = b.binop(BinOp::Feq, b1_diff, zero_f2);
    let base_fin = b.binop(BinOp::And, b0_fin, b1_fin);
    let b0_nz = b.binop(BinOp::Fne, args[0], zero_f2);
    let b1_nz = b.binop(BinOp::Fne, args[1], zero_f2);
    let base_nz = b.binop(BinOp::Or, b0_nz, b1_nz);
    let base_ok = b.binop(BinOp::And, base_fin, base_nz);
    let retry = b.binop(BinOp::And, acc_bad, base_ok);
    let retry_bb = b.new_block();
    let do_inv_bb = b.new_block();
    b.branch_nonzero(retry, retry_bb, do_inv_bb);

    let mut fpm = FpMask::EMPTY;
    for k in 0..4 {
        fpm.set(k);
    }

    b.switch_to(retry_bb);
    let inv_slot = b.alloc_synthetic_struct(16, 8);
    let inv_ptr = b.local_addr(inv_slot);
    b.call(
        cdiv_pc,
        alloc::vec![one_f2, zero_f2, args[0], args[1], inv_ptr],
        5,
        false,
        fpm.clone(),
        CallConv::Target,
    );
    let inv_r = b.load(inv_ptr, LoadKind::F64);
    let inv_ip = b.binop_imm(BinOp::Add, inv_ptr, 8);
    let inv_i = b.load(inv_ip, LoadKind::F64);
    b.store_local(br_s, inv_r, StoreKind::F64);
    b.store_local(bi_s, inv_i, StoreKind::F64);
    b.store_local(ar_s, one_f2, StoreKind::F64);
    b.store_local(ai_s, zero_f2, StoreKind::F64);
    b.store_local(exp_s, ne, StoreKind::I64);
    let z0 = b.imm(0);
    b.store_local(neg_s, z0, StoreKind::I64);
    b.store_local(has_acc_s, z0, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(do_inv_bb);
    b.call(
        cdiv_pc,
        alloc::vec![one_f2, zero_f2, ar3, ai3, args[3]],
        5,
        false,
        fpm,
        CallConv::Target,
    );
    b.return_none();

    b.switch_to(store_bb);
    let ar4 = b.load_local(ar_s, LoadKind::F64);
    let ai4 = b.load_local(ai_s, LoadKind::F64);
    b.store(args[3], ar4, StoreKind::F64);
    let out_im = b.binop_imm(BinOp::Add, args[3], 8);
    b.store(out_im, ai4, StoreKind::F64);
    b.return_none();

    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Xorshift64* PRNG returning uniform `[0.0, 1.0)` `f64` for `RANDOM_NUMBER`.
pub(crate) fn ensure_rand_f64(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_rand_f64";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let state_g = m.ensure_rng_state();
    let (ent_pc, mut b, _args) = begin_helper(m, NAME, &[], true, Ty::Double as i64);
    let p = m.emit_runtime_global(&mut b, state_g);
    let raw_x0 = b.load(p, LoadKind::I64);
    let x0_s = b.alloc_synthetic_local();
    let def_seed = b.imm(super::DEFAULT_RNG_SEED);
    b.store_local(x0_s, def_seed, StoreKind::I64);
    let nz_bb = b.new_block();
    let step_bb = b.new_block();
    b.branch_nonzero(raw_x0, nz_bb, step_bb);
    b.switch_to(nz_bb);
    b.store_local(x0_s, raw_x0, StoreKind::I64);
    b.jmp(step_bb);
    b.switch_to(step_bb);
    let x0 = b.load_local(x0_s, LoadKind::I64);
    let s1 = b.binop_imm(BinOp::Shru, x0, 12);
    let x1 = b.binop(BinOp::Xor, x0, s1);
    let s2 = b.binop_imm(BinOp::Shl, x1, 25);
    let x2 = b.binop(BinOp::Xor, x1, s2);
    let s3 = b.binop_imm(BinOp::Shru, x2, 27);
    let x3 = b.binop(BinOp::Xor, x2, s3);
    b.store(p, x3, StoreKind::I64);
    let mul_k = b.imm(0x2545_F491_4F6C_DD1Du64 as i64);
    let prod = b.binop(BinOp::Mul, x3, mul_k);
    // Keep top 53 bits and scale by 2^-53 into [0.0, 1.0).
    let top53 = b.binop_imm(BinOp::Shru, prod, 11);
    let flt = b.fp_cast(FpCastKind::UIntToFp, top53);
    let scale_i = b.imm((1.0f64 / 9007199254740992.0f64).to_bits() as i64);
    let scale = b.fp_cast(FpCastKind::BitsFp, scale_i);
    let res = b.binop(BinOp::Fmul, flt, scale);
    b.return_(res);
    finish_helper(m, NAME, ent_pc, b, Ty::Double as i64)
}

/// Fill 8 `i64` values `[year, month, day, tz_min(0), hour, min, sec, ms(0)]` in UTC
/// using C99 `time(NULL)` and integer civil-from-days arithmetic.
/// Signature: `(out_vals: ptr)`.
pub(crate) fn ensure_date_and_time(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_date_and_time";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let time_b = m.ensure_libc_fn("time", &[VOID_PTR], Ty::LongLong as i64, false);
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[(LoadKind::I64, false)], false, 0);
    let out = args[0];
    let z = b.imm(0);
    let raw_t = b.call_c(time_b, alloc::vec![z], FpMask::EMPTY, false);
    let t_s = b.alloc_synthetic_local();
    b.store_local(t_s, raw_t, StoreKind::I64);
    let lt0 = b.binop_imm(BinOp::Lt, raw_t, 0);
    let fix_bb = b.new_block();
    let go_bb = b.new_block();
    b.branch_nonzero(lt0, fix_bb, go_bb);
    b.switch_to(fix_bb);
    b.store_local(t_s, z, StoreKind::I64);
    b.jmp(go_bb);

    b.switch_to(go_bb);
    let div_k = |b: &mut SsaBuilder, x: ValueId, k: i64| -> ValueId {
        let c = b.imm(k);
        b.binop(BinOp::Div, x, c)
    };
    let t = b.load_local(t_s, LoadKind::I64);
    let days = div_k(&mut b, t, 86400);
    let days_s = b.binop_imm(BinOp::Mul, days, 86400);
    let rem = b.binop(BinOp::Sub, t, days_s);
    let hour = div_k(&mut b, rem, 3600);
    let hour_s = b.binop_imm(BinOp::Mul, hour, 3600);
    let rem2 = b.binop(BinOp::Sub, rem, hour_s);
    let min = div_k(&mut b, rem2, 60);
    let min_s = b.binop_imm(BinOp::Mul, min, 60);
    let sec = b.binop(BinOp::Sub, rem2, min_s);

    // Civil date from Unix days (Howard Hinnant algorithm; all operands non-negative).
    let zday = b.binop_imm(BinOp::Add, days, 719468);
    let era = div_k(&mut b, zday, 146097);
    let era_days = b.binop_imm(BinOp::Mul, era, 146097);
    let doe = b.binop(BinOp::Sub, zday, era_days);
    let doe_1460 = div_k(&mut b, doe, 1460);
    let doe_36524 = div_k(&mut b, doe, 36524);
    let doe_146096 = div_k(&mut b, doe, 146096);
    let t1 = b.binop(BinOp::Sub, doe, doe_1460);
    let t2 = b.binop(BinOp::Add, t1, doe_36524);
    let t3 = b.binop(BinOp::Sub, t2, doe_146096);
    let yoe = div_k(&mut b, t3, 365);
    let era400 = b.binop_imm(BinOp::Mul, era, 400);
    let y0 = b.binop(BinOp::Add, yoe, era400);
    let yoe365 = b.binop_imm(BinOp::Mul, yoe, 365);
    let yoe4 = div_k(&mut b, yoe, 4);
    let yoe100 = div_k(&mut b, yoe, 100);
    let d_t1 = b.binop(BinOp::Add, yoe365, yoe4);
    let d_t2 = b.binop(BinOp::Sub, d_t1, yoe100);
    let doy = b.binop(BinOp::Sub, doe, d_t2);
    let doy5 = b.binop_imm(BinOp::Mul, doy, 5);
    let doy5p2 = b.binop_imm(BinOp::Add, doy5, 2);
    let mp = div_k(&mut b, doy5p2, 153);
    let mp153 = b.binop_imm(BinOp::Mul, mp, 153);
    let mp153p2 = b.binop_imm(BinOp::Add, mp153, 2);
    let mp_days = div_k(&mut b, mp153p2, 5);
    let day0 = b.binop(BinOp::Sub, doy, mp_days);
    let day = b.binop_imm(BinOp::Add, day0, 1);

    let m_s = b.alloc_synthetic_local();
    let mp_lt10 = b.binop_imm(BinOp::Lt, mp, 10);
    let m_lo = b.new_block();
    let m_hi = b.new_block();
    let m_done = b.new_block();
    b.branch_nonzero(mp_lt10, m_lo, m_hi);
    b.switch_to(m_lo);
    let mp3 = b.binop_imm(BinOp::Add, mp, 3);
    b.store_local(m_s, mp3, StoreKind::I64);
    b.jmp(m_done);
    b.switch_to(m_hi);
    let mp9 = b.binop_imm(BinOp::Sub, mp, 9);
    b.store_local(m_s, mp9, StoreKind::I64);
    b.jmp(m_done);

    b.switch_to(m_done);
    let month = b.load_local(m_s, LoadKind::I64);
    let m_le2 = b.binop_imm(BinOp::Le, month, 2);
    let year = b.binop(BinOp::Add, y0, m_le2);

    let vals = [year, month, day, z, hour, min, sec, z];
    for (i, v) in vals.into_iter().enumerate() {
        let p = b.binop_imm(BinOp::Add, out, (i * 8) as i64);
        b.store(p, v, StoreKind::I64);
    }
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}
