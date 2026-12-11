//! On-demand SSA runtime helpers for Fortran complex math, exponentiation,
//! character operations, unit I/O, and pseudo-random numbers.
//!
//! Each helper is synthesized directly via [`SsaBuilder`] on first use and calls
//! only standard C / math library functions so programs work uniformly across
//! `--interp`, `--jit`, and all five native targets without an external Fortran runtime.

use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{ArgPlacement, CallConv, plan_param_regs_aggs};
use crate::c5::ir::{ArgWidths, BinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;
use crate::c5::symbol::Linkage;
use crate::c5::token::{Token, Ty};

use super::{ModuleIrGen, NEWUNIT_BASE, NEWUNIT_SLOTS, USER_UNIT_SLOTS, make_symbol};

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
fn begin_helper(
    m: &mut ModuleIrGen<'_>,
    name: &'static str,
    param_kinds: &[(LoadKind, bool)], // (kind, is_fp)
    ret_is_fp: bool,
    ret_tag: i64,
) -> (usize, SsaBuilder, Vec<ValueId>) {
    let ent_pc = m.alloc_ent_pc();
    m.runtime_pcs.insert(name, ent_pc);

    let mut b = SsaBuilder::new(ent_pc, param_kinds.len(), false);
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
    if ret_tag != 0 {
        b.set_ret_type_tag(ret_tag, m.target);
    }
    let _alloca = b.alloca_init(0);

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

fn finish_helper(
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

    let mut sym = make_symbol(String::from(name), Token::Id as i64);
    sym.class = Token::Fun as i64;
    sym.val = ent_pc as i64;
    sym.defined_here = true;
    sym.type_ = ret_tag;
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

/// Real(8) raised to integer exponent: `(f64, i64) -> f64`.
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

/// Complex(8) division using Smith's overflow-safe scaling:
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
    let mag = b.call_ext(hypot_b, alloc::vec![sr, si], fpm, true);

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
    let ea = b.call_ext(exp_b, alloc::vec![args[0]], fp1.clone(), true);
    let cb = b.call_ext(cos_b, alloc::vec![args[1]], fp1.clone(), true);
    let sb = b.call_ext(sin_b, alloc::vec![args[1]], fp1, true);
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
    let mag = b.call_ext(hypot_b, alloc::vec![args[0], args[1]], fp2.clone(), true);
    let re = b.call_ext(log_b, alloc::vec![mag], fp1, true);
    let im = b.call_ext(atan2_b, alloc::vec![args[1], args[0]], fp2, true);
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
    let sa = b.call_ext(sin_b, alloc::vec![args[0]], fp1.clone(), true);
    let ca = b.call_ext(cos_b, alloc::vec![args[0]], fp1.clone(), true);
    let shb = b.call_ext(sinh_b, alloc::vec![args[1]], fp1.clone(), true);
    let chb = b.call_ext(cosh_b, alloc::vec![args[1]], fp1, true);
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

/// Complex(8) integer power: `(ar: f64, ai: f64, exp: i64, out_ptr: ptr)`.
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

/// Fortran character assignment: copy `min(dlen, slen)` bytes via `memmove` and space-pad remainder.
/// Signature: `(dst: ptr, dlen: i64, src: ptr, slen: i64)`.
pub(crate) fn ensure_str_copy(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_str_copy";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let memmove_b = m.ensure_libc_fn(
        "memmove",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
        Ty::LongLong as i64,
        false,
    );
    let memset_b = m.ensure_libc_fn(
        "memset",
        &[Ty::LongLong as i64, Ty::Int as i64, Ty::LongLong as i64],
        Ty::LongLong as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (dst, dlen, src, slen) = (args[0], args[1], args[2], args[3]);
    let copy_s = b.alloc_synthetic_local();
    let slen_s = b.alloc_synthetic_local();
    let z = b.imm(0);

    let dpos = b.binop_imm(BinOp::Gt, dlen, 0);
    let body_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(dpos, body_bb, done_bb);

    b.switch_to(body_bb);
    b.store_local(slen_s, slen, StoreKind::I64);
    let sneg = b.binop_imm(BinOp::Lt, slen, 0);
    let sclamp = b.new_block();
    let cmp_bb = b.new_block();
    b.branch_nonzero(sneg, sclamp, cmp_bb);
    b.switch_to(sclamp);
    b.store_local(slen_s, z, StoreKind::I64);
    b.jmp(cmp_bb);

    b.switch_to(cmp_bb);
    let slen_c = b.load_local(slen_s, LoadKind::I64);
    let le = b.binop(BinOp::Le, slen_c, dlen);
    let use_s = b.new_block();
    let use_d = b.new_block();
    let do_copy = b.new_block();
    b.branch_nonzero(le, use_s, use_d);
    b.switch_to(use_s);
    b.store_local(copy_s, slen_c, StoreKind::I64);
    b.jmp(do_copy);
    b.switch_to(use_d);
    b.store_local(copy_s, dlen, StoreKind::I64);
    b.jmp(do_copy);

    b.switch_to(do_copy);
    let clen = b.load_local(copy_s, LoadKind::I64);
    let gt0 = b.binop_imm(BinOp::Gt, clen, 0);
    let mm_bb = b.new_block();
    let pad_chk = b.new_block();
    b.branch_nonzero(gt0, mm_bb, pad_chk);
    b.switch_to(mm_bb);
    b.call_ext(memmove_b, alloc::vec![dst, src, clen], FpMask::EMPTY, false);
    b.jmp(pad_chk);

    b.switch_to(pad_chk);
    let clen2 = b.load_local(copy_s, LoadKind::I64);
    let rem = b.binop(BinOp::Sub, dlen, clen2);
    let need_pad = b.binop_imm(BinOp::Gt, rem, 0);
    let pad_bb = b.new_block();
    b.branch_nonzero(need_pad, pad_bb, done_bb);
    b.switch_to(pad_bb);
    let p_dst = b.binop(BinOp::Add, dst, clen2);
    let sp_ch = b.imm(i64::from(b' '));
    b.call_ext(
        memset_b,
        alloc::vec![p_dst, sp_ch, rem],
        FpMask::EMPTY,
        false,
    );
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Fortran space-padded lexicographic string compare:
/// `(a: ptr, alen: i64, b: ptr, blen: i64) -> i32` (`<0`, `0`, `>0`).
pub(crate) fn ensure_str_cmp(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_str_cmp";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (ap, alen, bp, blen) = (args[0], args[1], args[2], args[3]);
    let max_s = b.alloc_synthetic_local();
    let i_s = b.alloc_synthetic_local();
    let ca_s = b.alloc_synthetic_local();
    let cb_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(i_s, z, StoreKind::I64);
    b.store_local(max_s, blen, StoreKind::I64);

    let set_a = b.new_block();
    let loop_bb = b.new_block();
    let body_bb = b.new_block();
    let load_a = b.new_block();
    let chk_b = b.new_block();
    let load_b = b.new_block();
    let cmp_bb = b.new_block();
    let diff_bb = b.new_block();
    let next_bb = b.new_block();
    let eq_bb = b.new_block();

    let ge = b.binop(BinOp::Gt, alen, blen);
    b.branch_nonzero(ge, set_a, loop_bb);

    b.switch_to(set_a);
    b.store_local(max_s, alen, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(loop_bb);
    let iv = b.load_local(i_s, LoadKind::I64);
    let mv = b.load_local(max_s, LoadKind::I64);
    let lt = b.binop(BinOp::Lt, iv, mv);
    b.branch_nonzero(lt, body_bb, eq_bb);

    b.switch_to(body_bb);
    let sp = b.imm(i64::from(b' '));
    b.store_local(ca_s, sp, StoreKind::I64);
    b.store_local(cb_s, sp, StoreKind::I64);
    let in_a = b.binop(BinOp::Lt, iv, alen);
    b.branch_nonzero(in_a, load_a, chk_b);

    b.switch_to(load_a);
    let pa = b.binop(BinOp::Add, ap, iv);
    let va = b.load(pa, LoadKind::U8);
    b.store_local(ca_s, va, StoreKind::I64);
    b.jmp(chk_b);

    b.switch_to(chk_b);
    let iv2 = b.load_local(i_s, LoadKind::I64);
    let in_b = b.binop(BinOp::Lt, iv2, blen);
    b.branch_nonzero(in_b, load_b, cmp_bb);

    b.switch_to(load_b);
    let pb = b.binop(BinOp::Add, bp, iv2);
    let vb = b.load(pb, LoadKind::U8);
    b.store_local(cb_s, vb, StoreKind::I64);
    b.jmp(cmp_bb);

    b.switch_to(cmp_bb);
    let ca = b.load_local(ca_s, LoadKind::I64);
    let cb = b.load_local(cb_s, LoadKind::I64);
    let ne = b.binop(BinOp::Ne, ca, cb);
    b.branch_nonzero(ne, diff_bb, next_bb);

    b.switch_to(diff_bb);
    let d = b.binop(BinOp::Sub, ca, cb);
    b.return_(d);

    b.switch_to(next_bb);
    let iv3 = b.load_local(i_s, LoadKind::I64);
    let ni = b.binop_imm(BinOp::Add, iv3, 1);
    b.store_local(i_s, ni, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(eq_bb);
    let rz = b.imm(0);
    b.return_(rz);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// `LEN_TRIM(s, len) -> i64`.
pub(crate) fn ensure_len_trim(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_len_trim";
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
    let (ptr, len) = (args[0], args[1]);
    let n_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(n_s, z, StoreKind::I64);
    let pos0 = b.binop_imm(BinOp::Gt, len, 0);
    let set_bb = b.new_block();
    let loop_bb = b.new_block();
    let chk_bb = b.new_block();
    let dec_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(pos0, set_bb, done_bb);

    b.switch_to(set_bb);
    b.store_local(n_s, len, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(loop_bb);
    let n = b.load_local(n_s, LoadKind::I64);
    let gt0 = b.binop_imm(BinOp::Gt, n, 0);
    b.branch_nonzero(gt0, chk_bb, done_bb);

    b.switch_to(chk_bb);
    let idx = b.binop_imm(BinOp::Sub, n, 1);
    let p = b.binop(BinOp::Add, ptr, idx);
    let ch = b.load(p, LoadKind::U8);
    let is_sp = b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
    b.branch_nonzero(is_sp, dec_bb, done_bb);

    b.switch_to(dec_bb);
    b.store_local(n_s, idx, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(done_bb);
    let res = b.load_local(n_s, LoadKind::I64);
    b.return_(res);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// `INDEX(s, slen, sub, sublen, back) -> i64` (1-based position, 0 if not found).
pub(crate) fn ensure_index(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_index";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let memcmp_b = m.ensure_libc_fn(
        "memcmp",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
        Ty::Int as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (sp, slen, subp, sublen, back) = (args[0], args[1], args[2], args[3], args[4]);
    let i_s = b.alloc_synthetic_local();
    let lim = b.binop(BinOp::Sub, slen, sublen);

    // If sublen == 0: return back ? slen + 1 : 1.
    let sub_empty = b.binop_imm(BinOp::Le, sublen, 0);
    let empty_bb = b.new_block();
    let non_empty = b.new_block();
    b.branch_nonzero(sub_empty, empty_bb, non_empty);

    b.switch_to(empty_bb);
    let eb_bb = b.new_block();
    let ef_bb = b.new_block();
    b.branch_nonzero(back, eb_bb, ef_bb);
    b.switch_to(eb_bb);
    let sp1 = b.binop_imm(BinOp::Add, slen, 1);
    b.return_(sp1);
    b.switch_to(ef_bb);
    let r1 = b.imm(1);
    b.return_(r1);

    b.switch_to(non_empty);
    let too_big = b.binop_imm(BinOp::Lt, lim, 0);
    let not_found = b.new_block();
    let dir_bb = b.new_block();
    b.branch_nonzero(too_big, not_found, dir_bb);

    b.switch_to(dir_bb);
    let fwd_init = b.new_block();
    let bwd_init = b.new_block();
    let fwd_loop = b.new_block();
    let bwd_loop = b.new_block();
    b.branch_nonzero(back, bwd_init, fwd_init);

    // Forward loop: i = 0 ..= lim
    b.switch_to(fwd_init);
    let z = b.imm(0);
    b.store_local(i_s, z, StoreKind::I64);
    b.jmp(fwd_loop);

    b.switch_to(fwd_loop);
    let iv = b.load_local(i_s, LoadKind::I64);
    let ok = b.binop(BinOp::Le, iv, lim);
    let f_body = b.new_block();
    b.branch_nonzero(ok, f_body, not_found);

    b.switch_to(f_body);
    let p = b.binop(BinOp::Add, sp, iv);
    let cmp_raw = b.call_ext(memcmp_b, alloc::vec![p, subp, sublen], FpMask::EMPTY, false);
    let cmp = b.extend(cmp_raw, LoadKind::I32);
    let eq = b.binop_imm(BinOp::Eq, cmp, 0);
    let f_hit = b.new_block();
    let f_next = b.new_block();
    b.branch_nonzero(eq, f_hit, f_next);
    b.switch_to(f_hit);
    let res_f = b.binop_imm(BinOp::Add, iv, 1);
    b.return_(res_f);
    b.switch_to(f_next);
    let ni = b.binop_imm(BinOp::Add, iv, 1);
    b.store_local(i_s, ni, StoreKind::I64);
    b.jmp(fwd_loop);

    // Backward loop: i = lim down to 0
    b.switch_to(bwd_init);
    b.store_local(i_s, lim, StoreKind::I64);
    b.jmp(bwd_loop);

    b.switch_to(bwd_loop);
    let bv = b.load_local(i_s, LoadKind::I64);
    let bok = b.binop_imm(BinOp::Ge, bv, 0);
    let b_body = b.new_block();
    b.branch_nonzero(bok, b_body, not_found);

    b.switch_to(b_body);
    let bp = b.binop(BinOp::Add, sp, bv);
    let bcmp_raw = b.call_ext(
        memcmp_b,
        alloc::vec![bp, subp, sublen],
        FpMask::EMPTY,
        false,
    );
    let bcmp = b.extend(bcmp_raw, LoadKind::I32);
    let beq = b.binop_imm(BinOp::Eq, bcmp, 0);
    let b_hit = b.new_block();
    let b_next = b.new_block();
    b.branch_nonzero(beq, b_hit, b_next);
    b.switch_to(b_hit);
    let res_b = b.binop_imm(BinOp::Add, bv, 1);
    b.return_(res_b);
    b.switch_to(b_next);
    let nbi = b.binop_imm(BinOp::Sub, bv, 1);
    b.store_local(i_s, nbi, StoreKind::I64);
    b.jmp(bwd_loop);

    b.switch_to(not_found);
    let rz = b.imm(0);
    b.return_(rz);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// `SCAN` / `VERIFY` helper: `(s, slen, set, setlen, back, is_verify) -> i64` (1-based index or 0).
pub(crate) fn ensure_scan_verify(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_scan_verify";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (sp, slen, setp, setlen, back, is_verify) =
        (args[0], args[1], args[2], args[3], args[4], args[5]);
    let i_s = b.alloc_synthetic_local();
    let j_s = b.alloc_synthetic_local();
    let found_s = b.alloc_synthetic_local();
    let step_s = b.alloc_synthetic_local();

    let z = b.imm(0);
    b.store_local(i_s, z, StoreKind::I64);
    let one = b.imm(1);
    b.store_local(step_s, one, StoreKind::I64);

    let set_bwd = b.new_block();
    let loop_bb = b.new_block();
    b.branch_nonzero(back, set_bwd, loop_bb);

    b.switch_to(set_bwd);
    let last = b.binop_imm(BinOp::Sub, slen, 1);
    b.store_local(i_s, last, StoreKind::I64);
    let m1 = b.imm(-1);
    b.store_local(step_s, m1, StoreKind::I64);
    b.jmp(loop_bb);

    let body_bb = b.new_block();
    let inner_bb = b.new_block();
    let inner_body = b.new_block();
    let inner_hit = b.new_block();
    let inner_next = b.new_block();
    let check_bb = b.new_block();
    let hit_bb = b.new_block();
    let next_bb = b.new_block();
    let not_found = b.new_block();

    b.switch_to(loop_bb);
    let iv = b.load_local(i_s, LoadKind::I64);
    let ge0 = b.binop_imm(BinOp::Ge, iv, 0);
    let lt_len = b.binop(BinOp::Lt, iv, slen);
    let in_bounds = b.binop(BinOp::And, ge0, lt_len);
    b.branch_nonzero(in_bounds, body_bb, not_found);

    b.switch_to(body_bb);
    let z2 = b.imm(0);
    b.store_local(j_s, z2, StoreKind::I64);
    b.store_local(found_s, z2, StoreKind::I64);
    b.jmp(inner_bb);

    b.switch_to(inner_bb);
    let jv = b.load_local(j_s, LoadKind::I64);
    let j_ok = b.binop(BinOp::Lt, jv, setlen);
    b.branch_nonzero(j_ok, inner_body, check_bb);

    b.switch_to(inner_body);
    let iv_b = b.load_local(i_s, LoadKind::I64);
    let cp = b.binop(BinOp::Add, sp, iv_b);
    let ch = b.load(cp, LoadKind::U8);
    let tp = b.binop(BinOp::Add, setp, jv);
    let tc = b.load(tp, LoadKind::U8);
    let eq = b.binop(BinOp::Eq, ch, tc);
    b.branch_nonzero(eq, inner_hit, inner_next);

    b.switch_to(inner_hit);
    let one2 = b.imm(1);
    b.store_local(found_s, one2, StoreKind::I64);
    b.jmp(check_bb);

    b.switch_to(inner_next);
    let nj = b.binop_imm(BinOp::Add, jv, 1);
    b.store_local(j_s, nj, StoreKind::I64);
    b.jmp(inner_bb);

    b.switch_to(check_bb);
    let f = b.load_local(found_s, LoadKind::I64);
    // SCAN succeeds when found != 0; VERIFY succeeds when found == 0 (i.e. f != is_verify).
    let matched = b.binop(BinOp::Ne, f, is_verify);
    b.branch_nonzero(matched, hit_bb, next_bb);

    b.switch_to(hit_bb);
    let iv_h = b.load_local(i_s, LoadKind::I64);
    let pos1 = b.binop_imm(BinOp::Add, iv_h, 1);
    b.return_(pos1);

    b.switch_to(next_bb);
    let iv_n = b.load_local(i_s, LoadKind::I64);
    let st = b.load_local(step_s, LoadKind::I64);
    let ni = b.binop(BinOp::Add, iv_n, st);
    b.store_local(i_s, ni, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(not_found);
    let rz = b.imm(0);
    b.return_(rz);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// `ADJUSTL(dst, src, len)` / `ADJUSTR(dst, src, len)`.
pub(crate) fn ensure_adjust(m: &mut ModuleIrGen<'_>, right: bool) -> usize {
    let name = if right {
        "__f90_adjustr"
    } else {
        "__f90_adjustl"
    };
    if let Some(&pc) = m.runtime_pcs.get(name) {
        return pc;
    }
    let str_copy = ensure_str_copy(m);
    let memset_b = m.ensure_libc_fn(
        "memset",
        &[Ty::LongLong as i64, Ty::Int as i64, Ty::LongLong as i64],
        Ty::LongLong as i64,
        false,
    );
    let memmove_b = m.ensure_libc_fn(
        "memmove",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
        Ty::LongLong as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        name,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (dst, src, len) = (args[0], args[1], args[2]);
    let idx_s = b.alloc_synthetic_local();

    if !right {
        // Skip leading spaces, then str_copy(dst, len, src + i, len - i).
        let z = b.imm(0);
        b.store_local(idx_s, z, StoreKind::I64);
        let loop_bb = b.new_block();
        let chk_bb = b.new_block();
        let inc_bb = b.new_block();
        let done_bb = b.new_block();
        b.jmp(loop_bb);
        b.switch_to(loop_bb);
        let iv = b.load_local(idx_s, LoadKind::I64);
        let lt = b.binop(BinOp::Lt, iv, len);
        b.branch_nonzero(lt, chk_bb, done_bb);
        b.switch_to(chk_bb);
        let p = b.binop(BinOp::Add, src, iv);
        let ch = b.load(p, LoadKind::U8);
        let sp = b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
        b.branch_nonzero(sp, inc_bb, done_bb);
        b.switch_to(inc_bb);
        let ni = b.binop_imm(BinOp::Add, iv, 1);
        b.store_local(idx_s, ni, StoreKind::I64);
        b.jmp(loop_bb);
        b.switch_to(done_bb);
        let iv2 = b.load_local(idx_s, LoadKind::I64);
        let sp_off = b.binop(BinOp::Add, src, iv2);
        let rem = b.binop(BinOp::Sub, len, iv2);
        b.call(
            str_copy,
            alloc::vec![dst, len, sp_off, rem],
            4,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.return_none();
    } else {
        // Guard against zero/negative lengths, empty trimmed prefix, or zero pad.
        let pos_len = b.binop_imm(BinOp::Gt, len, 0);
        let work_bb = b.new_block();
        let ret_bb = b.new_block();
        b.branch_nonzero(pos_len, work_bb, ret_bb);

        b.switch_to(work_bb);
        let lt_pc = ensure_len_trim(m);
        let trimmed = b.call(
            lt_pc,
            alloc::vec![src, len],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        let pad = b.binop(BinOp::Sub, len, trimmed);
        let has_tr = b.binop_imm(BinOp::Gt, trimmed, 0);
        let mv_bb = b.new_block();
        let chk_pad_bb = b.new_block();
        let pad_bb = b.new_block();
        b.branch_nonzero(has_tr, mv_bb, chk_pad_bb);

        b.switch_to(mv_bb);
        let dst_off = b.binop(BinOp::Add, dst, pad);
        b.call_ext(
            memmove_b,
            alloc::vec![dst_off, src, trimmed],
            FpMask::EMPTY,
            false,
        );
        b.jmp(chk_pad_bb);

        b.switch_to(chk_pad_bb);
        let has_pad = b.binop_imm(BinOp::Gt, pad, 0);
        b.branch_nonzero(has_pad, pad_bb, ret_bb);

        b.switch_to(pad_bb);
        let sp_ch = b.imm(i64::from(b' '));
        b.call_ext(memset_b, alloc::vec![dst, sp_ch, pad], FpMask::EMPTY, false);
        b.jmp(ret_bb);

        b.switch_to(ret_bb);
        b.return_none();
    }
    finish_helper(m, name, ent_pc, b, 0)
}

/// Write `len` bytes to unit `u` (`-1` or `6` with NULL slot => stdout via `putchar` loop).
/// Signature: `(unit: i64, ptr: ptr, len: i64)`.
pub(crate) fn ensure_io_write_bytes(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_write_bytes";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let units_g = m.ensure_units_table();
    let putchar_b = m.ensure_libc_fn("putchar", &[Ty::Int as i64], Ty::Int as i64, false);
    let fwrite_b = m.ensure_libc_fn(
        "fwrite",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
        Ty::LongLong as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (unit, ptr, len) = (args[0], args[1], args[2]);
    let pos_len = b.binop_imm(BinOp::Gt, len, 0);
    let dispatch_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(pos_len, dispatch_bb, done_bb);

    b.switch_to(dispatch_bb);
    let slot_idx = emit_unit_to_slot_idx(&mut b, unit);
    let in_range = b.binop_imm(BinOp::Ge, slot_idx, 0);
    let chk_slot = b.new_block();
    let file_bb = b.new_block();
    let stdout_bb = b.new_block();
    let fp_s = b.alloc_synthetic_local();

    b.branch_nonzero(in_range, chk_slot, stdout_bb);

    b.switch_to(chk_slot);
    let base = m.emit_runtime_global(&mut b, units_g);
    let off = b.binop_imm(BinOp::Shl, slot_idx, 3);
    let slot = b.binop(BinOp::Add, base, off);
    let fp = b.load(slot, LoadKind::I64);
    b.store_local(fp_s, fp, StoreKind::I64);
    b.branch_nonzero(fp, file_bb, stdout_bb);

    b.switch_to(file_bb);
    let fp2 = b.load_local(fp_s, LoadKind::I64);
    let one = b.imm(1);
    b.call_ext(
        fwrite_b,
        alloc::vec![ptr, one, len, fp2],
        FpMask::EMPTY,
        false,
    );
    b.jmp(done_bb);

    b.switch_to(stdout_bb);
    let i_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(i_s, z, StoreKind::I64);
    let out_head = b.new_block();
    let out_body = b.new_block();
    b.jmp(out_head);

    b.switch_to(out_head);
    let iv = b.load_local(i_s, LoadKind::I64);
    let lt = b.binop(BinOp::Lt, iv, len);
    b.branch_nonzero(lt, out_body, done_bb);

    b.switch_to(out_body);
    let bp = b.binop(BinOp::Add, ptr, iv);
    let ch = b.load(bp, LoadKind::U8);
    b.call_ext(putchar_b, alloc::vec![ch], FpMask::EMPTY, false);
    let ni = b.binop_imm(BinOp::Add, iv, 1);
    b.store_local(i_s, ni, StoreKind::I64);
    b.jmp(out_head);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Append bytes into a 32-byte record buffer state `[buf@0, cap@8, pos@16, max_len@24]`,
/// space-filling gaps created by forward `Tn` tabs and overwriting on backward `Tn` tabs.
/// Signature: `(st: ptr, src: ptr, len: i64)`.
pub(crate) fn ensure_io_rec_write(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_rec_write";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let realloc_b = m.ensure_libc_fn(
        "realloc",
        &[Ty::LongLong as i64, Ty::LongLong as i64],
        Ty::LongLong as i64,
        false,
    );
    let memset_b = m.ensure_libc_fn(
        "memset",
        &[Ty::LongLong as i64, Ty::Int as i64, Ty::LongLong as i64],
        Ty::LongLong as i64,
        false,
    );
    let memcpy_b = m.ensure_libc_fn(
        "memcpy",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
        Ty::LongLong as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (st, src, len) = (args[0], args[1], args[2]);
    let pos_len = b.binop_imm(BinOp::Gt, len, 0);
    let work_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(pos_len, work_bb, done_bb);

    b.switch_to(work_bb);
    let cap_p = b.binop_imm(BinOp::Add, st, 8);
    let pos_p = b.binop_imm(BinOp::Add, st, 16);
    let max_p = b.binop_imm(BinOp::Add, st, 24);
    let pos = b.load(pos_p, LoadKind::I64);
    let need = b.binop(BinOp::Add, pos, len);
    let cap = b.load(cap_p, LoadKind::I64);
    let need_grow = b.binop(BinOp::Gt, need, cap);
    let grow_bb = b.new_block();
    let ready_bb = b.new_block();
    b.branch_nonzero(need_grow, grow_bb, ready_bb);

    b.switch_to(grow_bb);
    let nc_s = b.alloc_synthetic_local();
    let cap2 = b.binop_imm(BinOp::Shl, cap, 1);
    b.store_local(nc_s, cap2, StoreKind::I64);
    let lt256 = b.binop_imm(BinOp::Lt, cap2, 256);
    let set256_bb = b.new_block();
    let chk_need_bb = b.new_block();
    b.branch_nonzero(lt256, set256_bb, chk_need_bb);
    b.switch_to(set256_bb);
    let c256 = b.imm(256);
    b.store_local(nc_s, c256, StoreKind::I64);
    b.jmp(chk_need_bb);

    b.switch_to(chk_need_bb);
    let nc1 = b.load_local(nc_s, LoadKind::I64);
    let lt_need = b.binop(BinOp::Lt, nc1, need);
    let set_need_bb = b.new_block();
    let do_realloc_bb = b.new_block();
    b.branch_nonzero(lt_need, set_need_bb, do_realloc_bb);
    b.switch_to(set_need_bb);
    b.store_local(nc_s, need, StoreKind::I64);
    b.jmp(do_realloc_bb);

    b.switch_to(do_realloc_bb);
    let new_cap = b.load_local(nc_s, LoadKind::I64);
    let old_buf = b.load(st, LoadKind::I64);
    let new_buf = b.call_ext(
        realloc_b,
        alloc::vec![old_buf, new_cap],
        FpMask::EMPTY,
        false,
    );
    let ok_bb = b.new_block();
    b.branch_nonzero(new_buf, ok_bb, done_bb);

    b.switch_to(ok_bb);
    b.store(st, new_buf, StoreKind::I64);
    b.store(cap_p, new_cap, StoreKind::I64);
    b.jmp(ready_bb);

    b.switch_to(ready_bb);
    let buf = b.load(st, LoadKind::I64);
    let max_len = b.load(max_p, LoadKind::I64);
    let has_gap = b.binop(BinOp::Gt, pos, max_len);
    let gap_bb = b.new_block();
    let copy_bb = b.new_block();
    b.branch_nonzero(has_gap, gap_bb, copy_bb);

    b.switch_to(gap_bb);
    let gap = b.binop(BinOp::Sub, pos, max_len);
    let gap_dst = b.binop(BinOp::Add, buf, max_len);
    let sp = b.imm(i64::from(b' '));
    b.call_ext(
        memset_b,
        alloc::vec![gap_dst, sp, gap],
        FpMask::EMPTY,
        false,
    );
    b.jmp(copy_bb);

    b.switch_to(copy_bb);
    let dst = b.binop(BinOp::Add, buf, pos);
    b.call_ext(memcpy_b, alloc::vec![dst, src, len], FpMask::EMPTY, false);
    b.store(pos_p, need, StoreKind::I64);
    let grow_max = b.binop(BinOp::Gt, need, max_len);
    let upd_max_bb = b.new_block();
    b.branch_nonzero(grow_max, upd_max_bb, done_bb);

    b.switch_to(upd_max_bb);
    b.store(max_p, need, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Flush record buffer `[buf@0, cap@8, pos@16, max_len@24]` to `unit`.
/// `mode == 1`: flush + emit `\n`; `mode == 2`: flush remaining + `free(buf)`.
/// Signature: `(unit: i64, st: ptr, mode: i64)`.
pub(crate) fn ensure_io_rec_flush(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_rec_flush";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let wb_pc = ensure_io_write_bytes(m);
    let nl_off = m.intern_bytes(b"\n", false);
    let free_b = m.ensure_libc_fn("free", &[Ty::LongLong as i64], 0, false);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (unit, st, mode) = (args[0], args[1], args[2]);
    let cap_p = b.binop_imm(BinOp::Add, st, 8);
    let pos_p = b.binop_imm(BinOp::Add, st, 16);
    let max_p = b.binop_imm(BinOp::Add, st, 24);
    let buf = b.load(st, LoadKind::I64);
    let max_len = b.load(max_p, LoadKind::I64);
    let has_buf = b.binop_imm(BinOp::Ne, buf, 0);
    let has_len = b.binop_imm(BinOp::Gt, max_len, 0);
    let do_wr = b.binop(BinOp::And, has_buf, has_len);
    let wr_bb = b.new_block();
    let after_wr = b.new_block();
    b.branch_nonzero(do_wr, wr_bb, after_wr);

    b.switch_to(wr_bb);
    b.call(
        wb_pc,
        alloc::vec![unit, buf, max_len],
        3,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    b.jmp(after_wr);

    b.switch_to(after_wr);
    let z = b.imm(0);
    b.store(pos_p, z, StoreKind::I64);
    b.store(max_p, z, StoreKind::I64);
    let is_nl = b.binop_imm(BinOp::Eq, mode, 1);
    let nl_bb = b.new_block();
    let chk_free = b.new_block();
    b.branch_nonzero(is_nl, nl_bb, chk_free);

    b.switch_to(nl_bb);
    let nl_p = b.imm_data(nl_off);
    let one = b.imm(1);
    b.call(
        wb_pc,
        alloc::vec![unit, nl_p, one],
        3,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    b.jmp(chk_free);

    b.switch_to(chk_free);
    let is_free = b.binop_imm(BinOp::Eq, mode, 2);
    let do_free = b.binop(BinOp::And, is_free, has_buf);
    let free_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(do_free, free_bb, done_bb);

    b.switch_to(free_bb);
    b.call_ext(free_b, alloc::vec![buf], FpMask::EMPTY, false);
    b.store(st, z, StoreKind::I64);
    b.store(cap_p, z, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Read one character from unit `u` (`-1` or `5` with NULL slot => `getchar()`, else `fgetc(fp)`).
/// Returns `i64` (`0..=255`, or `-1` on EOF).
pub(crate) fn ensure_io_getc(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_getc";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let units_g = m.ensure_units_table();
    let getchar_b = m.ensure_libc_fn("getchar", &[], Ty::Int as i64, false);
    let fgetc_b = m.ensure_libc_fn("fgetc", &[Ty::LongLong as i64], Ty::Int as i64, false);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[(LoadKind::I64, false)],
        false,
        Ty::LongLong as i64,
    );
    let unit = args[0];
    let fp_s = b.alloc_synthetic_local();
    let slot_idx = emit_unit_to_slot_idx(&mut b, unit);
    let in_range = b.binop_imm(BinOp::Ge, slot_idx, 0);
    let chk_slot = b.new_block();
    let file_bb = b.new_block();
    let stdin_bb = b.new_block();
    b.branch_nonzero(in_range, chk_slot, stdin_bb);

    b.switch_to(chk_slot);
    let base = m.emit_runtime_global(&mut b, units_g);
    let off = b.binop_imm(BinOp::Shl, slot_idx, 3);
    let slot = b.binop(BinOp::Add, base, off);
    let fp = b.load(slot, LoadKind::I64);
    b.store_local(fp_s, fp, StoreKind::I64);
    b.branch_nonzero(fp, file_bb, stdin_bb);

    b.switch_to(file_bb);
    let fp2 = b.load_local(fp_s, LoadKind::I64);
    let ch = b.call_ext(fgetc_b, alloc::vec![fp2], FpMask::EMPTY, false);
    let ch64 = b.extend(ch, LoadKind::I32);
    b.return_(ch64);

    b.switch_to(stdin_bb);
    let ch2 = b.call_ext(getchar_b, Vec::new(), FpMask::EMPTY, false);
    let ch2_64 = b.extend(ch2, LoadKind::I32);
    b.return_(ch2_64);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// Read one full line from unit `u` into caller buffer `buf[0..cap-1]` (NUL-terminated,
/// stripping trailing `\r`/`\n`). Returns bytes read (>= 0), or `-1` on EOF before any char.
/// Signature: `(unit: i64, buf: ptr, cap: i64) -> i64`.
pub(crate) fn ensure_io_readline(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_readline";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let getc_pc = ensure_io_getc(m);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (unit, buf, cap) = (args[0], args[1], args[2]);
    let n_s = b.alloc_synthetic_local();
    let eof_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(n_s, z, StoreKind::I64);
    b.store_local(eof_s, z, StoreKind::I64);
    let lim = b.binop_imm(BinOp::Sub, cap, 1);

    let loop_bb = b.new_block();
    let check_nl = b.new_block();
    let check_cr = b.new_block();
    let store_ch = b.new_block();
    let hit_eof = b.new_block();
    let done_bb = b.new_block();
    b.jmp(loop_bb);

    b.switch_to(loop_bb);
    let ch = b.call(
        getc_pc,
        alloc::vec![unit],
        1,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    let is_eof = b.binop_imm(BinOp::Lt, ch, 0);
    b.branch_nonzero(is_eof, hit_eof, check_nl);

    b.switch_to(hit_eof);
    let one = b.imm(1);
    b.store_local(eof_s, one, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(check_nl);
    let is_nl = b.binop_imm(BinOp::Eq, ch, i64::from(b'\n'));
    b.branch_nonzero(is_nl, done_bb, check_cr);

    b.switch_to(check_cr);
    let is_cr = b.binop_imm(BinOp::Eq, ch, i64::from(b'\r'));
    b.branch_nonzero(is_cr, loop_bb, store_ch);

    b.switch_to(store_ch);
    let n = b.load_local(n_s, LoadKind::I64);
    let has_room = b.binop(BinOp::Lt, n, lim);
    let put_bb = b.new_block();
    b.branch_nonzero(has_room, put_bb, loop_bb);
    b.switch_to(put_bb);
    let p = b.binop(BinOp::Add, buf, n);
    b.store(p, ch, StoreKind::I8);
    let nn = b.binop_imm(BinOp::Add, n, 1);
    b.store_local(n_s, nn, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(done_bb);
    let fn_n = b.load_local(n_s, LoadKind::I64);
    let p_end = b.binop(BinOp::Add, buf, fn_n);
    let nul = b.imm(0);
    b.store(p_end, nul, StoreKind::I8);
    let eof = b.load_local(eof_s, LoadKind::I64);
    let zero_n = b.binop_imm(BinOp::Eq, fn_n, 0);
    let ret_eof = b.binop(BinOp::And, eof, zero_n);
    let eof_ret = b.new_block();
    let ok_ret = b.new_block();
    b.branch_nonzero(ret_eof, eof_ret, ok_ret);

    b.switch_to(eof_ret);
    let m1 = b.imm(-1);
    b.return_(m1);
    b.switch_to(ok_ret);
    b.return_(fn_n);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// Extract next list-directed token from NUL-terminated buffer starting at `*cursor_ptr`.
/// Skips spaces, tabs, and one optional comma separator; handles `'...'`/`"..."` quoted strings
/// and `(re, im)` complex pairs as a single token when `allow_complex != 0`.
/// Copies token NUL-terminated into `tok_buf[0..tok_cap-1]`. Returns token length (>= 0), or -1 if exhausted.
/// Signature: `(line_buf: ptr, cursor_ptr: ptr, tok_buf: ptr, tok_cap: i64) -> i64`.
pub(crate) fn ensure_next_token(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_next_token";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (line, cur_ptr, tok, cap) = (args[0], args[1], args[2], args[3]);
    let pos_s = b.alloc_synthetic_local();
    let out_s = b.alloc_synthetic_local();
    let q_s = b.alloc_synthetic_local();
    let init_pos = b.load(cur_ptr, LoadKind::I64);
    b.store_local(pos_s, init_pos, StoreKind::I64);
    let z = b.imm(0);
    b.store_local(out_s, z, StoreKind::I64);
    let lim = b.binop_imm(BinOp::Sub, cap, 1);

    // Skip leading spaces and tabs (NOT commas--a leading comma is a Fortran null value).
    let skip_bb = b.new_block();
    let skip_inc = b.new_block();
    let start_bb = b.new_block();
    let eof_bb = b.new_block();
    let comma_chk = b.new_block();
    let comma_bb = b.new_block();
    let quote_bb = b.new_block();
    let quote_loop = b.new_block();
    let quote_store = b.new_block();
    let plain_loop = b.new_block();
    let plain_store = b.new_block();
    let done_bb = b.new_block();

    b.jmp(skip_bb);
    b.switch_to(skip_bb);
    let p = b.load_local(pos_s, LoadKind::I64);
    let ptr = b.binop(BinOp::Add, line, p);
    let ch = b.load(ptr, LoadKind::U8);
    let is_sp = b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
    let is_tb = b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
    let is_ws = b.binop(BinOp::Or, is_sp, is_tb);
    b.branch_nonzero(is_ws, skip_inc, start_bb);

    b.switch_to(skip_inc);
    let np = b.binop_imm(BinOp::Add, p, 1);
    b.store_local(pos_s, np, StoreKind::I64);
    b.jmp(skip_bb);

    b.switch_to(start_bb);
    let is_nul = b.binop_imm(BinOp::Eq, ch, 0);
    let slash_chk = b.new_block();
    b.branch_nonzero(is_nul, eof_bb, slash_chk);

    b.switch_to(slash_chk);
    let is_slash = b.binop_imm(BinOp::Eq, ch, i64::from(b'/'));
    let slash_bb = b.new_block();
    b.branch_nonzero(is_slash, slash_bb, comma_chk);

    b.switch_to(slash_bb);
    let np_sl = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, np_sl, StoreKind::I64);
    let m2 = b.imm(-2);
    b.return_(m2);

    b.switch_to(comma_chk);
    let is_cm = b.binop_imm(BinOp::Eq, ch, i64::from(b','));
    b.branch_nonzero(is_cm, comma_bb, quote_bb);

    b.switch_to(comma_bb);
    let np_cm = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, np_cm, StoreKind::I64);
    let m3 = b.imm(-3);
    b.return_(m3);

    b.switch_to(eof_bb);
    b.store(cur_ptr, p, StoreKind::I64);
    let m1 = b.imm(-1);
    b.return_(m1);

    b.switch_to(quote_bb);
    let is_sq = b.binop_imm(BinOp::Eq, ch, i64::from(b'\''));
    let is_dq = b.binop_imm(BinOp::Eq, ch, i64::from(b'"'));
    let is_q = b.binop(BinOp::Or, is_sq, is_dq);
    b.store_local(q_s, ch, StoreKind::I64);
    let enter_q = b.new_block();
    let paren_chk = b.new_block();
    b.branch_nonzero(is_q, enter_q, paren_chk);

    // Handle `(re, im)` complex literal as a single token up through `)`.
    b.switch_to(paren_chk);
    let is_lp = b.binop_imm(BinOp::Eq, ch, i64::from(b'('));
    let paren_loop = b.new_block();
    let paren_store = b.new_block();
    let paren_put = b.new_block();
    let paren_adv = b.new_block();
    b.branch_nonzero(is_lp, paren_loop, plain_loop);

    b.switch_to(paren_loop);
    let lp = b.load_local(pos_s, LoadKind::I64);
    let lptr = b.binop(BinOp::Add, line, lp);
    let lch = b.load(lptr, LoadKind::U8);
    let lnul = b.binop_imm(BinOp::Eq, lch, 0);
    b.branch_nonzero(lnul, done_bb, paren_store);

    b.switch_to(paren_store);
    let lon = b.load_local(out_s, LoadKind::I64);
    let lroom = b.binop(BinOp::Lt, lon, lim);
    b.branch_nonzero(lroom, paren_put, paren_adv);
    b.switch_to(paren_put);
    let lop = b.binop(BinOp::Add, tok, lon);
    b.store(lop, lch, StoreKind::I8);
    let nlon = b.binop_imm(BinOp::Add, lon, 1);
    b.store_local(out_s, nlon, StoreKind::I64);
    b.jmp(paren_adv);
    b.switch_to(paren_adv);
    let nlp = b.binop_imm(BinOp::Add, lp, 1);
    b.store_local(pos_s, nlp, StoreKind::I64);
    let is_rp = b.binop_imm(BinOp::Eq, lch, i64::from(b')'));
    b.branch_nonzero(is_rp, done_bb, paren_loop);

    b.switch_to(enter_q);
    let p_q = b.load_local(pos_s, LoadKind::I64);
    let np_q = b.binop_imm(BinOp::Add, p_q, 1);
    b.store_local(pos_s, np_q, StoreKind::I64);
    b.jmp(quote_loop);

    b.switch_to(quote_loop);
    let qp = b.load_local(pos_s, LoadKind::I64);
    let qptr = b.binop(BinOp::Add, line, qp);
    let qch = b.load(qptr, LoadKind::U8);
    let qnul = b.binop_imm(BinOp::Eq, qch, 0);
    let qchk = b.new_block();
    b.branch_nonzero(qnul, done_bb, qchk);

    b.switch_to(qchk);
    let qdel = b.load_local(q_s, LoadKind::I64);
    let is_end = b.binop(BinOp::Eq, qch, qdel);
    let q_end = b.new_block();
    b.branch_nonzero(is_end, q_end, quote_store);

    b.switch_to(q_end);
    let np_e = b.binop_imm(BinOp::Add, qp, 1);
    let qnext_ptr = b.binop(BinOp::Add, line, np_e);
    let qnext_ch = b.load(qnext_ptr, LoadKind::U8);
    let is_doubled = b.binop(BinOp::Eq, qnext_ch, qdel);
    let q_esc = b.new_block();
    let q_finish = b.new_block();
    b.branch_nonzero(is_doubled, q_esc, q_finish);
    b.switch_to(q_esc);
    b.store_local(pos_s, np_e, StoreKind::I64);
    b.jmp(quote_store);
    b.switch_to(q_finish);
    b.store_local(pos_s, np_e, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(quote_store);
    let qp_s = b.load_local(pos_s, LoadKind::I64);
    let on = b.load_local(out_s, LoadKind::I64);
    let room = b.binop(BinOp::Lt, on, lim);
    let qput = b.new_block();
    let qadv = b.new_block();
    b.branch_nonzero(room, qput, qadv);
    b.switch_to(qput);
    let op = b.binop(BinOp::Add, tok, on);
    b.store(op, qch, StoreKind::I8);
    let non = b.binop_imm(BinOp::Add, on, 1);
    b.store_local(out_s, non, StoreKind::I64);
    b.jmp(qadv);
    b.switch_to(qadv);
    let np2 = b.binop_imm(BinOp::Add, qp_s, 1);
    b.store_local(pos_s, np2, StoreKind::I64);
    b.jmp(quote_loop);

    b.switch_to(plain_loop);
    let pp = b.load_local(pos_s, LoadKind::I64);
    let pptr = b.binop(BinOp::Add, line, pp);
    let pch = b.load(pptr, LoadKind::U8);
    let pn = b.binop_imm(BinOp::Eq, pch, 0);
    let ps = b.binop_imm(BinOp::Eq, pch, i64::from(b' '));
    let pt = b.binop_imm(BinOp::Eq, pch, i64::from(b'\t'));
    let pc = b.binop_imm(BinOp::Eq, pch, i64::from(b','));
    let psl = b.binop_imm(BinOp::Eq, pch, i64::from(b'/'));
    let s1 = b.binop(BinOp::Or, pn, ps);
    let s2 = b.binop(BinOp::Or, pt, pc);
    let s3 = b.binop(BinOp::Or, s1, s2);
    let stop = b.binop(BinOp::Or, s3, psl);
    b.branch_nonzero(stop, done_bb, plain_store);

    b.switch_to(plain_store);
    let on2 = b.load_local(out_s, LoadKind::I64);
    let room2 = b.binop(BinOp::Lt, on2, lim);
    let pput = b.new_block();
    let padv = b.new_block();
    b.branch_nonzero(room2, pput, padv);
    b.switch_to(pput);
    let op2 = b.binop(BinOp::Add, tok, on2);
    b.store(op2, pch, StoreKind::I8);
    let non2 = b.binop_imm(BinOp::Add, on2, 1);
    b.store_local(out_s, non2, StoreKind::I64);
    b.jmp(padv);
    b.switch_to(padv);
    let npp = b.binop_imm(BinOp::Add, pp, 1);
    b.store_local(pos_s, npp, StoreKind::I64);
    b.jmp(plain_loop);

    b.switch_to(done_bb);
    // Consume trailing spaces/tabs and at most one comma value separator.
    let trail_ws = b.new_block();
    let trail_inc = b.new_block();
    let trail_cm = b.new_block();
    let trail_eat_cm = b.new_block();
    let ret_bb = b.new_block();
    b.jmp(trail_ws);

    b.switch_to(trail_ws);
    let tp = b.load_local(pos_s, LoadKind::I64);
    let tptr = b.binop(BinOp::Add, line, tp);
    let tch = b.load(tptr, LoadKind::U8);
    let tsp = b.binop_imm(BinOp::Eq, tch, i64::from(b' '));
    let ttb = b.binop_imm(BinOp::Eq, tch, i64::from(b'\t'));
    let tws = b.binop(BinOp::Or, tsp, ttb);
    b.branch_nonzero(tws, trail_inc, trail_cm);

    b.switch_to(trail_inc);
    let ntp = b.binop_imm(BinOp::Add, tp, 1);
    b.store_local(pos_s, ntp, StoreKind::I64);
    b.jmp(trail_ws);

    b.switch_to(trail_cm);
    let tcm = b.binop_imm(BinOp::Eq, tch, i64::from(b','));
    b.branch_nonzero(tcm, trail_eat_cm, ret_bb);

    b.switch_to(trail_eat_cm);
    let ntp2 = b.binop_imm(BinOp::Add, tp, 1);
    b.store_local(pos_s, ntp2, StoreKind::I64);
    b.jmp(ret_bb);

    b.switch_to(ret_bb);
    let fp = b.load_local(pos_s, LoadKind::I64);
    b.store(cur_ptr, fp, StoreKind::I64);
    let fon = b.load_local(out_s, LoadKind::I64);
    let fend = b.binop(BinOp::Add, tok, fon);
    let nul = b.imm(0);
    b.store(fend, nul, StoreKind::I8);
    b.return_(fon);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// Convert Fortran `D`/`d` exponent letter to `E` in place, then parse with `strtod`.
/// If `ok_out` is non-null, writes `1` when valid (and all-blank if `allow_blank != 0`)
/// and `0` on parse error.
/// Signature: `(s: ptr, ok_out: ptr, allow_blank: i64) -> f64`.
pub(crate) fn ensure_parse_real(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_parse_real";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let strtod_b = m.ensure_libc_fn(
        "strtod",
        &[Ty::LongLong as i64, Ty::LongLong as i64],
        Ty::Double as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        true,
        Ty::Double as i64,
    );
    let s = args[0];
    let ok_out = args[1];
    let allow_blank = args[2];
    let p_s = b.alloc_synthetic_local();
    b.store_local(p_s, s, StoreKind::I64);

    let loop_bb = b.new_block();
    let body_bb = b.new_block();
    let fix_bb = b.new_block();
    let next_bb = b.new_block();
    let parse_bb = b.new_block();
    b.jmp(loop_bb);

    b.switch_to(loop_bb);
    let p = b.load_local(p_s, LoadKind::I64);
    let ch = b.load(p, LoadKind::U8);
    let nul = b.binop_imm(BinOp::Eq, ch, 0);
    b.branch_nonzero(nul, parse_bb, body_bb);

    b.switch_to(body_bb);
    let is_d = b.binop_imm(BinOp::Eq, ch, i64::from(b'd'));
    let is_ud = b.binop_imm(BinOp::Eq, ch, i64::from(b'D'));
    let either = b.binop(BinOp::Or, is_d, is_ud);
    b.branch_nonzero(either, fix_bb, next_bb);

    b.switch_to(fix_bb);
    let e_ch = b.imm(i64::from(b'E'));
    b.store(p, e_ch, StoreKind::I8);
    b.jmp(next_bb);

    b.switch_to(next_bb);
    let np = b.binop_imm(BinOp::Add, p, 1);
    b.store_local(p_s, np, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(parse_bb);
    let ep_slot = b.alloc_synthetic_struct(8, 8);
    let ep_addr = b.local_addr(ep_slot);
    let v = b.call_ext(strtod_b, alloc::vec![s, ep_addr], FpMask::EMPTY, true);
    let chk_out_bb = b.new_block();
    let ret_bb = b.new_block();
    b.branch_nonzero(ok_out, chk_out_bb, ret_bb);

    b.switch_to(chk_out_bb);
    let ep = b.load(ep_addr, LoadKind::I64);
    let q_s = b.alloc_synthetic_local();
    b.store_local(q_s, ep, StoreKind::I64);
    let skip_bb = b.new_block();
    let adv_bb = b.new_block();
    let fin_bb = b.new_block();
    b.jmp(skip_bb);

    b.switch_to(skip_bb);
    let q = b.load_local(q_s, LoadKind::I64);
    let qch = b.load(q, LoadKind::U8);
    let is_sp = b.binop_imm(BinOp::Eq, qch, i64::from(b' '));
    let is_tb = b.binop_imm(BinOp::Eq, qch, i64::from(b'\t'));
    let is_ws = b.binop(BinOp::Or, is_sp, is_tb);
    b.branch_nonzero(is_ws, adv_bb, fin_bb);

    b.switch_to(adv_bb);
    let nq = b.binop_imm(BinOp::Add, q, 1);
    b.store_local(q_s, nq, StoreKind::I64);
    b.jmp(skip_bb);

    b.switch_to(fin_bb);
    let at_end = b.binop_imm(BinOp::Eq, qch, 0);
    let consumed = b.binop(BinOp::Ne, ep, s);
    let non_empty_ok = b.binop(BinOp::Or, consumed, allow_blank);
    let ok = b.binop(BinOp::And, at_end, non_empty_ok);
    b.store(ok_out, ok, StoreKind::I64);
    b.jmp(ret_bb);

    b.switch_to(ret_bb);
    b.return_(v);

    finish_helper(m, NAME, ent_pc, b, Ty::Double as i64)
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

/// Enforce C11 7.21.5.3p7 positioning between read/write transitions on a file unit.
/// `want_mode`: `0` = reset neutral, `1` = read, `2` = write.
/// Signature: `(unit: i64, want_mode: i64)`.
pub(crate) fn ensure_io_sync_mode(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_io_sync_mode";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let units_g = m.ensure_units_table();
    let modes_g = m.ensure_unit_modes_table();
    let fseek_b = m.ensure_libc_fn(
        "fseek",
        &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
        Ty::Int as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[(LoadKind::I64, false), (LoadKind::I64, false)],
        false,
        0,
    );
    let (unit, want_mode) = (args[0], args[1]);
    let fp_s = b.alloc_synthetic_local();
    let slot_idx = emit_unit_to_slot_idx(&mut b, unit);
    let in_range = b.binop_imm(BinOp::Ge, slot_idx, 0);
    let chk_fp = b.new_block();
    let chk_mode = b.new_block();
    let do_seek = b.new_block();
    let store_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(in_range, chk_fp, done_bb);

    b.switch_to(chk_fp);
    let ubase = m.emit_runtime_global(&mut b, units_g);
    let uoff = b.binop_imm(BinOp::Shl, slot_idx, 3);
    let uslot = b.binop(BinOp::Add, ubase, uoff);
    let fp = b.load(uslot, LoadKind::I64);
    b.store_local(fp_s, fp, StoreKind::I64);
    b.branch_nonzero(fp, chk_mode, done_bb);

    b.switch_to(chk_mode);
    let mbase = m.emit_runtime_global(&mut b, modes_g);
    let mslot = b.binop(BinOp::Add, mbase, slot_idx);
    let prev = b.load(mslot, LoadKind::U8);
    let want_nz = b.binop_imm(BinOp::Ne, want_mode, 0);
    let prev_nz = b.binop_imm(BinOp::Ne, prev, 0);
    let diff = b.binop(BinOp::Ne, prev, want_mode);
    let c1 = b.binop(BinOp::And, want_nz, prev_nz);
    let need_seek = b.binop(BinOp::And, c1, diff);
    b.branch_nonzero(need_seek, do_seek, store_bb);

    b.switch_to(do_seek);
    let fp2 = b.load_local(fp_s, LoadKind::I64);
    let z = b.imm(0);
    let seek_cur = b.imm(1);
    b.call_ext(fseek_b, alloc::vec![fp2, z, seek_cur], FpMask::EMPTY, false);
    b.jmp(store_bb);

    b.switch_to(store_bb);
    let mbase2 = m.emit_runtime_global(&mut b, modes_g);
    let mslot2 = b.binop(BinOp::Add, mbase2, slot_idx);
    b.store(mslot2, want_mode, StoreKind::I8);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Call `ftell(fp)` and return an `i64` offset (`msvcrt.dll` exports 32-bit `ftell` and lacks `_ftelli64`).
pub(crate) fn emit_ftell_i64(m: &mut ModuleIrGen<'_>, b: &mut SsaBuilder, fp: ValueId) -> ValueId {
    let ret_ty = if m.target.is_windows() {
        Ty::Int as i64
    } else {
        Ty::LongLong as i64
    };
    let ftell_b = m.ensure_libc_fn("ftell", &[Ty::LongLong as i64], ret_ty, false);
    let raw = b.call_ext(ftell_b, alloc::vec![fp], FpMask::EMPTY, false);
    if m.target.is_windows() {
        b.extend(raw, LoadKind::I32)
    } else {
        raw
    }
}

/// Step a seekable stream back by one newline-terminated record (`BACKSPACE`).
/// Signature: `(fp: ptr)`.
pub(crate) fn ensure_io_backspace(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_backspace";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let fflush_b = m.ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
    let fseek_b = m.ensure_libc_fn(
        "fseek",
        &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
        Ty::Int as i64,
        false,
    );
    let fgetc_b = m.ensure_libc_fn("fgetc", &[Ty::LongLong as i64], Ty::Int as i64, false);
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[(LoadKind::I64, false)], false, 0);
    let fp = args[0];
    b.call_ext(fflush_b, alloc::vec![fp], FpMask::EMPTY, false);
    let pos = emit_ftell_i64(m, &mut b, fp);
    let has_pos = b.binop_imm(BinOp::Gt, pos, 0);
    let step_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(has_pos, step_bb, done_bb);

    b.switch_to(step_bb);
    let cur_s = b.alloc_synthetic_local();
    let target_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(target_s, z, StoreKind::I64);
    let init_cur = b.binop_imm(BinOp::Sub, pos, 1);
    b.store_local(cur_s, init_cur, StoreKind::I64);
    // If the byte immediately before `pos` is '\n', step back one more byte before scanning.
    b.call_ext(fseek_b, alloc::vec![fp, init_cur, z], FpMask::EMPTY, false);
    let last_ch_raw = b.call_ext(fgetc_b, alloc::vec![fp], FpMask::EMPTY, false);
    let last_ch = b.extend(last_ch_raw, LoadKind::I32);
    let is_nl = b.binop_imm(BinOp::Eq, last_ch, i64::from(b'\n'));
    let dec_nl = b.new_block();
    let scan_head = b.new_block();
    b.branch_nonzero(is_nl, dec_nl, scan_head);

    b.switch_to(dec_nl);
    let c1 = b.binop_imm(BinOp::Sub, init_cur, 1);
    b.store_local(cur_s, c1, StoreKind::I64);
    b.jmp(scan_head);

    b.switch_to(scan_head);
    let cur = b.load_local(cur_s, LoadKind::I64);
    let ge0 = b.binop_imm(BinOp::Ge, cur, 0);
    let scan_body = b.new_block();
    let seek_bb = b.new_block();
    b.branch_nonzero(ge0, scan_body, seek_bb);

    b.switch_to(scan_body);
    b.call_ext(fseek_b, alloc::vec![fp, cur, z], FpMask::EMPTY, false);
    let ch_raw = b.call_ext(fgetc_b, alloc::vec![fp], FpMask::EMPTY, false);
    let ch = b.extend(ch_raw, LoadKind::I32);
    let hit_nl = b.binop_imm(BinOp::Eq, ch, i64::from(b'\n'));
    let found_bb = b.new_block();
    let next_bb = b.new_block();
    b.branch_nonzero(hit_nl, found_bb, next_bb);

    b.switch_to(found_bb);
    let tgt = b.binop_imm(BinOp::Add, cur, 1);
    b.store_local(target_s, tgt, StoreKind::I64);
    b.jmp(seek_bb);

    b.switch_to(next_bb);
    let prev = b.binop_imm(BinOp::Sub, cur, 1);
    b.store_local(cur_s, prev, StoreKind::I64);
    b.jmp(scan_head);

    b.switch_to(seek_bb);
    let final_tgt = b.load_local(target_s, LoadKind::I64);
    b.call_ext(fseek_b, alloc::vec![fp, final_tgt, z], FpMask::EMPTY, false);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Fill 8 `i64` values `[year, month, day, tz_min(0), hour, min, sec, ms(0)]` in UTC
/// using C99 `time(NULL)` and integer civil-from-days arithmetic.
/// Signature: `(out_vals: ptr)`.
pub(crate) fn ensure_date_and_time(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_date_and_time";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let time_b = m.ensure_libc_fn("time", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[(LoadKind::I64, false)], false, 0);
    let out = args[0];
    let z = b.imm(0);
    let raw_t = b.call_ext(time_b, alloc::vec![z], FpMask::EMPTY, false);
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

/// Runtime helper: scan a NAMELIST token or peek ahead for an assignment LHS.
///
/// Signature: `(line_buf: ptr, cur_ptr: ptr, tok_buf: ptr, tok_cap: i64, mode: i64) -> i64`
/// - `mode == 2`: peek without advancing `cur_ptr`; returns `1` if next non-space char is `=` or `(`, else `0`.
/// - `mode == 1`: LHS/name mode (lowercases ASCII letters; stops at ws, `,`, `=`, `/`, `!`, `(`, `)`).
/// - `mode == 0`: value mode (handles `'...'`, `"..."`, and complex `(...)`).
/// Returns: `>= 0` token length, `-1` EOL/comment, `-2` `/`, `-3` `=`, `-4` `(`, `-5` `)`.
pub(crate) fn ensure_nml_scan(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_nml_scan";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (line, cur_ptr, tok, cap, mode) = (args[0], args[1], args[2], args[3], args[4]);
    let pos_s = b.alloc_synthetic_local();
    let out_s = b.alloc_synthetic_local();
    let q_s = b.alloc_synthetic_local();
    let init_pos = b.load(cur_ptr, LoadKind::I64);
    b.store_local(pos_s, init_pos, StoreKind::I64);
    let z = b.imm(0);
    b.store_local(out_s, z, StoreKind::I64);
    let lim = b.binop_imm(BinOp::Sub, cap, 1);

    let is_peek = b.binop_imm(BinOp::Eq, mode, 2);
    let peek_loop = b.new_block();
    let peek_inc = b.new_block();
    let peek_chk = b.new_block();
    let skip_bb = b.new_block();
    b.branch_nonzero(is_peek, peek_loop, skip_bb);

    b.switch_to(peek_loop);
    let pp = b.load_local(pos_s, LoadKind::I64);
    let pptr = b.binop(BinOp::Add, line, pp);
    let pch = b.load(pptr, LoadKind::U8);
    let p_sp = b.binop_imm(BinOp::Eq, pch, i64::from(b' '));
    let p_tb = b.binop_imm(BinOp::Eq, pch, i64::from(b'\t'));
    let p_ws = b.binop(BinOp::Or, p_sp, p_tb);
    b.branch_nonzero(p_ws, peek_inc, peek_chk);
    b.switch_to(peek_inc);
    let npp = b.binop_imm(BinOp::Add, pp, 1);
    b.store_local(pos_s, npp, StoreKind::I64);
    b.jmp(peek_loop);
    b.switch_to(peek_chk);
    let p_eq = b.binop_imm(BinOp::Eq, pch, i64::from(b'='));
    let p_lp = b.binop_imm(BinOp::Eq, pch, i64::from(b'('));
    let p_res = b.binop(BinOp::Or, p_eq, p_lp);
    b.return_(p_res);

    // Skip whitespace and commas.
    let skip_inc = b.new_block();
    let start_bb = b.new_block();
    b.switch_to(skip_bb);
    let p = b.load_local(pos_s, LoadKind::I64);
    let ptr = b.binop(BinOp::Add, line, p);
    let ch = b.load(ptr, LoadKind::U8);
    let c_sp = b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
    let c_tb = b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
    let c_cr = b.binop_imm(BinOp::Eq, ch, i64::from(b'\r'));
    let c_nl = b.binop_imm(BinOp::Eq, ch, i64::from(b'\n'));
    let c_cm = b.binop_imm(BinOp::Eq, ch, i64::from(b','));
    let w1 = b.binop(BinOp::Or, c_sp, c_tb);
    let w2 = b.binop(BinOp::Or, c_cr, c_nl);
    let w3 = b.binop(BinOp::Or, w1, w2);
    let is_skip = b.binop(BinOp::Or, w3, c_cm);
    b.branch_nonzero(is_skip, skip_inc, start_bb);
    b.switch_to(skip_inc);
    let np = b.binop_imm(BinOp::Add, p, 1);
    b.store_local(pos_s, np, StoreKind::I64);
    b.jmp(skip_bb);

    // Check EOL / `!` comment / `/` / `=` / `(` / `)`.
    b.switch_to(start_bb);
    let is_nul = b.binop_imm(BinOp::Eq, ch, 0);
    let is_bang = b.binop_imm(BinOp::Eq, ch, i64::from(b'!'));
    let is_eol = b.binop(BinOp::Or, is_nul, is_bang);
    let eol_bb = b.new_block();
    let slash_chk = b.new_block();
    b.branch_nonzero(is_eol, eol_bb, slash_chk);

    b.switch_to(eol_bb);
    b.store(cur_ptr, p, StoreKind::I64);
    let m1 = b.imm(-1);
    b.return_(m1);

    b.switch_to(slash_chk);
    let is_sl = b.binop_imm(BinOp::Eq, ch, i64::from(b'/'));
    let sl_bb = b.new_block();
    let eq_chk = b.new_block();
    b.branch_nonzero(is_sl, sl_bb, eq_chk);

    b.switch_to(sl_bb);
    let p1 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p1, StoreKind::I64);
    let m2 = b.imm(-2);
    b.return_(m2);

    b.switch_to(eq_chk);
    let is_eq = b.binop_imm(BinOp::Eq, ch, i64::from(b'='));
    let eq_bb = b.new_block();
    let paren_chk = b.new_block();
    b.branch_nonzero(is_eq, eq_bb, paren_chk);

    b.switch_to(eq_bb);
    let p2 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p2, StoreKind::I64);
    let m3 = b.imm(-3);
    b.return_(m3);

    b.switch_to(paren_chk);
    let is_m1 = b.binop_imm(BinOp::Eq, mode, 1);
    let is_lp = b.binop_imm(BinOp::Eq, ch, i64::from(b'('));
    let is_m1_lp = b.binop(BinOp::And, is_m1, is_lp);
    let lp_bb = b.new_block();
    let rp_chk = b.new_block();
    b.branch_nonzero(is_m1_lp, lp_bb, rp_chk);

    b.switch_to(lp_bb);
    let p3 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p3, StoreKind::I64);
    let m4 = b.imm(-4);
    b.return_(m4);

    b.switch_to(rp_chk);
    let is_rp = b.binop_imm(BinOp::Eq, ch, i64::from(b')'));
    let is_m1_rp = b.binop(BinOp::And, is_m1, is_rp);
    let rp_bb = b.new_block();
    let quote_chk = b.new_block();
    b.branch_nonzero(is_m1_rp, rp_bb, quote_chk);

    b.switch_to(rp_bb);
    let p4 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p4, StoreKind::I64);
    let m5 = b.imm(-5);
    b.return_(m5);

    // Quoted string in mode 0.
    b.switch_to(quote_chk);
    let is_m0 = b.binop_imm(BinOp::Eq, mode, 0);
    let is_sq = b.binop_imm(BinOp::Eq, ch, i64::from(b'\''));
    let is_dq = b.binop_imm(BinOp::Eq, ch, i64::from(b'"'));
    let is_q = b.binop(BinOp::Or, is_sq, is_dq);
    let is_m0_q = b.binop(BinOp::And, is_m0, is_q);
    let quote_start = b.new_block();
    let cmplx_chk = b.new_block();
    b.branch_nonzero(is_m0_q, quote_start, cmplx_chk);

    let q_loop = b.new_block();
    let q_chk_end = b.new_block();
    let q_hit = b.new_block();
    let q_store = b.new_block();
    let done_bb = b.new_block();

    b.switch_to(quote_start);
    b.store_local(q_s, ch, StoreKind::I64);
    let qp0 = b.binop_imm(BinOp::Add, p, 1);
    b.store_local(pos_s, qp0, StoreKind::I64);
    b.jmp(q_loop);

    b.switch_to(q_loop);
    let qp = b.load_local(pos_s, LoadKind::I64);
    let qptr = b.binop(BinOp::Add, line, qp);
    let qch = b.load(qptr, LoadKind::U8);
    let qnul = b.binop_imm(BinOp::Eq, qch, 0);
    b.branch_nonzero(qnul, done_bb, q_chk_end);

    b.switch_to(q_chk_end);
    let qv = b.load_local(q_s, LoadKind::I64);
    let qmatch = b.binop(BinOp::Eq, qch, qv);
    b.branch_nonzero(qmatch, q_hit, q_store);

    b.switch_to(q_hit);
    let qp1 = b.binop_imm(BinOp::Add, qp, 1);
    b.store_local(pos_s, qp1, StoreKind::I64);
    let qnext_ptr = b.binop(BinOp::Add, line, qp1);
    let qnext = b.load(qnext_ptr, LoadKind::U8);
    let is_dbl = b.binop(BinOp::Eq, qnext, qv);
    b.branch_nonzero(is_dbl, q_store, done_bb);

    b.switch_to(q_store);
    let qcur_p = b.load_local(pos_s, LoadKind::I64);
    let qcur_ptr = b.binop(BinOp::Add, line, qcur_p);
    let qbyte = b.load(qcur_ptr, LoadKind::U8);
    let qcur_p1 = b.binop_imm(BinOp::Add, qcur_p, 1);
    b.store_local(pos_s, qcur_p1, StoreKind::I64);
    let qo = b.load_local(out_s, LoadKind::I64);
    let qhas = b.binop(BinOp::Lt, qo, lim);
    let qw_bb = b.new_block();
    b.branch_nonzero(qhas, qw_bb, q_loop);
    b.switch_to(qw_bb);
    let qdst = b.binop(BinOp::Add, tok, qo);
    b.store(qdst, qbyte, StoreKind::I8);
    let qo1 = b.binop_imm(BinOp::Add, qo, 1);
    b.store_local(out_s, qo1, StoreKind::I64);
    b.jmp(q_loop);

    // Complex literal `(re, im)` in mode 0.
    b.switch_to(cmplx_chk);
    let is_m0_lp = b.binop(BinOp::And, is_m0, is_lp);
    let cmplx_loop = b.new_block();
    let plain_loop = b.new_block();
    b.branch_nonzero(is_m0_lp, cmplx_loop, plain_loop);

    b.switch_to(cmplx_loop);
    let cp = b.load_local(pos_s, LoadKind::I64);
    let cptr = b.binop(BinOp::Add, line, cp);
    let cch = b.load(cptr, LoadKind::U8);
    let cnul = b.binop_imm(BinOp::Eq, cch, 0);
    let cmplx_body = b.new_block();
    b.branch_nonzero(cnul, done_bb, cmplx_body);
    b.switch_to(cmplx_body);
    let cp1 = b.binop_imm(BinOp::Add, cp, 1);
    b.store_local(pos_s, cp1, StoreKind::I64);
    let co = b.load_local(out_s, LoadKind::I64);
    let chas = b.binop(BinOp::Lt, co, lim);
    let cw_bb = b.new_block();
    let cend_chk = b.new_block();
    b.branch_nonzero(chas, cw_bb, cend_chk);
    b.switch_to(cw_bb);
    let cdst = b.binop(BinOp::Add, tok, co);
    b.store(cdst, cch, StoreKind::I8);
    let co1 = b.binop_imm(BinOp::Add, co, 1);
    b.store_local(out_s, co1, StoreKind::I64);
    b.jmp(cend_chk);
    b.switch_to(cend_chk);
    let cis_rp = b.binop_imm(BinOp::Eq, cch, i64::from(b')'));
    b.branch_nonzero(cis_rp, done_bb, cmplx_loop);

    // Plain unquoted token.
    let plain_store = b.new_block();
    b.switch_to(plain_loop);
    let tp = b.load_local(pos_s, LoadKind::I64);
    let tptr = b.binop(BinOp::Add, line, tp);
    let tch = b.load(tptr, LoadKind::U8);
    let t_nul = b.binop_imm(BinOp::Eq, tch, 0);
    let t_sp = b.binop_imm(BinOp::Eq, tch, i64::from(b' '));
    let t_tb = b.binop_imm(BinOp::Eq, tch, i64::from(b'\t'));
    let t_cr = b.binop_imm(BinOp::Eq, tch, i64::from(b'\r'));
    let t_nl = b.binop_imm(BinOp::Eq, tch, i64::from(b'\n'));
    let t_cm = b.binop_imm(BinOp::Eq, tch, i64::from(b','));
    let t_eq = b.binop_imm(BinOp::Eq, tch, i64::from(b'='));
    let t_sl = b.binop_imm(BinOp::Eq, tch, i64::from(b'/'));
    let t_bg = b.binop_imm(BinOp::Eq, tch, i64::from(b'!'));
    let t_lp = b.binop_imm(BinOp::Eq, tch, i64::from(b'('));
    let t_rp = b.binop_imm(BinOp::Eq, tch, i64::from(b')'));
    let t_pr = b.binop(BinOp::Or, t_lp, t_rp);
    let t_m1_pr = b.binop(BinOp::And, is_m1, t_pr);
    let s1 = b.binop(BinOp::Or, t_nul, t_sp);
    let s2 = b.binop(BinOp::Or, t_tb, t_cr);
    let s3 = b.binop(BinOp::Or, t_nl, t_cm);
    let s4 = b.binop(BinOp::Or, t_eq, t_sl);
    let s5 = b.binop(BinOp::Or, t_bg, t_m1_pr);
    let s12 = b.binop(BinOp::Or, s1, s2);
    let s34 = b.binop(BinOp::Or, s3, s4);
    let s1234 = b.binop(BinOp::Or, s12, s34);
    let stop = b.binop(BinOp::Or, s1234, s5);
    b.branch_nonzero(stop, done_bb, plain_store);

    b.switch_to(plain_store);
    let tp1 = b.binop_imm(BinOp::Add, tp, 1);
    b.store_local(pos_s, tp1, StoreKind::I64);
    let ge_a = b.binop_imm(BinOp::Ge, tch, i64::from(b'A'));
    let le_z = b.binop_imm(BinOp::Le, tch, i64::from(b'Z'));
    let is_up = b.binop(BinOp::And, ge_a, le_z);
    let do_lc = b.binop(BinOp::And, is_m1, is_up);
    let delta = b.binop_imm(BinOp::Mul, do_lc, 32);
    let wch = b.binop(BinOp::Add, tch, delta);
    let to = b.load_local(out_s, LoadKind::I64);
    let thas = b.binop(BinOp::Lt, to, lim);
    let tw_bb = b.new_block();
    b.branch_nonzero(thas, tw_bb, plain_loop);
    b.switch_to(tw_bb);
    let tdst = b.binop(BinOp::Add, tok, to);
    b.store(tdst, wch, StoreKind::I8);
    let to1 = b.binop_imm(BinOp::Add, to, 1);
    b.store_local(out_s, to1, StoreKind::I64);
    b.jmp(plain_loop);

    b.switch_to(done_bb);
    let final_p = b.load_local(pos_s, LoadKind::I64);
    b.store(cur_ptr, final_p, StoreKind::I64);
    let final_o = b.load_local(out_s, LoadKind::I64);
    let nul_dst = b.binop(BinOp::Add, tok, final_o);
    b.store(nul_dst, z, StoreKind::I8);
    b.return_(final_o);
    finish_helper(m, NAME, ent_pc, b, 0)
}
