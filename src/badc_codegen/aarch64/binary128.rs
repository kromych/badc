//! IEEE binary128 in a 16-byte object, read and written as binary64: Zig's
//! `@floatCast` of an `f128` to `f64`, and its conversion of a narrower
//! float to `f128`, reach it through `zig::irgen::float_image` where
//! `long double` is binary128; C's `long double` computes in binary128
//! through runtime routines.
//! AArch64 has no quad-precision unit, so an object converts
//! to and from the binary64 the compute path carries through the
//! open-coded sequences here. Both mirror `crate::badc_codegen::softfp`'s
//! `f128_to_f64` / `f64_to_f128` step for step -- widening is exact,
//! narrowing rounds to nearest with ties to even.
//!
//! In a function that saves its link register, an access to a naturally
//! aligned object is a `bl` to a sequence the function holds once per
//! direction ([`emit_helpers`]): the object's address in x16, the binary64
//! bits in x16 or x17. Elsewhere the access converts in place. Each sequence borrows
//! integer registers other than its operands and the `-ffixed-` ones
//! ([`borrow_regs`]) and restores them before it ends; the saves live at
//! `[sp, #0]`, in the outgoing argument area the prologue reserved or in
//! bytes the sequence lowers sp by where the frame reserves none
//! (`Frame::sp_lowering`). Nothing between the save and the restore
//! addresses sp.

use alloc::vec::Vec;

use super::emit::{
    Frame, borrow_regs, bound_base, emit_agg_load_int, emit_mem, emit_reg_disp, enc_store_unit,
    object_base,
};
use super::encode::Insn;
use super::encode::RegShift::{Asr, Lsl, Lsr};
use super::encode::{
    ADD_REG, BIC_REG, Cond, LDR_X, LogicalOp, ORR_REG, Reg, STR_X, emit, emit_add_sp_imm,
    emit_sub_sp_imm, enc_add_imm, enc_add_imm_lsl12, enc_add_reg, enc_and_reg, enc_b, enc_b_cond,
    enc_bl, enc_cbnz, enc_cbz, enc_clz, enc_cmp_reg, enc_cset, enc_fmov_d_to_x, enc_fmov_x_to_d,
    enc_ldp_off, enc_ldr_imm, enc_logical_imm, enc_lsl_imm, enc_lslv, enc_lsr_imm, enc_lsrv,
    enc_mov_reg, enc_movz, enc_orr_reg, enc_ret, enc_rrr_shifted, enc_stp_off, enc_str_imm,
    enc_sub_imm, enc_sub_imm_lsl12, enc_sub_reg, enc_subs_imm,
};
use crate::badc_codegen::ssa::code_buf::CodeBuf;
use crate::badc_codegen::ssa::emit_common::Emit;

/// The exponent bias difference between binary128 and binary64, less
/// the 1023 the rounding step adds back.
const BIAS_DELTA: u32 = 15360;

/// Outgoing-area bytes a narrowing sequence's seven borrows take.
pub(super) const NARROW_BORROW_BYTES: u32 = 64;

/// Outgoing-area bytes a widening sequence's five borrows take.
pub(super) const WIDEN_BORROW_BYTES: u32 = 48;

/// Save `regs` at `[sp, #0]`; returns how far sp was lowered for them
/// ([`Frame::sp_lowering`]).
fn save(code: &mut CodeBuf, regs: &[Reg], frame: Frame) -> u32 {
    let lowered = frame.sp_lowering((regs.len().div_ceil(2) * 16) as u32);
    emit_sub_sp_imm(code, lowered);
    let mut i = 0;
    while i + 1 < regs.len() {
        emit(
            code,
            enc_stp_off(regs[i], regs[i + 1], Reg::SP, (i * 8) as i32),
        );
        i += 2;
    }
    if i < regs.len() {
        emit(code, enc_str_imm(regs[i], Reg::SP, (i * 8) as u32));
    }
    lowered
}

/// Mirror of [`save`]; `lowered` is how far it moved sp down.
fn restore(code: &mut CodeBuf, regs: &[Reg], lowered: u32) {
    let mut i = 0;
    while i + 1 < regs.len() {
        emit(
            code,
            enc_ldp_off(regs[i], regs[i + 1], Reg::SP, (i * 8) as i32),
        );
        i += 2;
    }
    if i < regs.len() {
        emit(code, enc_ldr_imm(regs[i], Reg::SP, (i * 8) as u32));
    }
    emit_add_sp_imm(code, lowered);
}

/// Retarget the placeholder branch at `at` to the end of `code`; its
/// text reads the field.
fn patch(code: &mut [u8], at: usize) {
    let delta = ((code.len() - at) / 4) as i32;
    let w = u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
    let patched = if w & 0xFC00_0000 == 0x1400_0000 {
        (w & !0x03FF_FFFF) | (delta as u32 & 0x03FF_FFFF)
    } else {
        (w & !(0x7_FFFF << 5)) | ((delta as u32 & 0x7_FFFF) << 5)
    };
    code[at..at + 4].copy_from_slice(&patched.to_le_bytes());
}

/// Emit a placeholder branch and return its offset for [`patch`].
fn branch(code: &mut CodeBuf, insn: Insn) -> usize {
    let at = code.len();
    emit(code, insn);
    at
}

/// `rd = rn & ((1 << bits) - 1)`.
fn mask_low(code: &mut CodeBuf, rd: Reg, rn: Reg, bits: u8) {
    logical_imm(code, LogicalOp::And, rd, rn, (1 << bits) - 1);
}

/// `rd = rn <op> #value` for a bitmask immediate `value`.
fn logical_imm(code: &mut CodeBuf, op: LogicalOp, rd: Reg, rn: Reg, value: u64) {
    let word = enc_logical_imm(op, true, rd, rn, value);
    emit(code, word.expect("a bitmask immediate"));
}

/// `cmp rn, #imm` through a scratch, for immediates past the 12-bit
/// field.
fn cmp_imm16(code: &mut CodeBuf, rn: Reg, tmp: Reg, imm: u16) {
    emit(code, enc_movz(tmp, imm, 0));
    emit(code, enc_cmp_reg(rn, tmp));
}

/// Add (or subtract, when `sub`) `BIAS_DELTA` to `rd`.
fn bias(code: &mut CodeBuf, rd: Reg, sub: bool) {
    let (hi, lo) = (BIAS_DELTA / 4096, BIAS_DELTA % 4096);
    if sub {
        emit(code, enc_sub_imm_lsl12(rd, rd, hi));
        emit(code, enc_sub_imm(rd, rd, lo));
    } else {
        emit(code, enc_add_imm_lsl12(rd, rd, hi));
        emit(code, enc_add_imm(rd, rd, lo));
    }
}

/// One direction of the conversion, held once per function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Helper {
    /// The object at `[x16]` to its binary64 bits in x16.
    Narrow,
    /// The binary64 bits in x17 to the object at `[x16]`.
    Widen,
}

/// A `bl` placeholder at a code offset and the helper it reaches.
pub(super) type HelperCall = (usize, Helper);

/// The calls a function makes so far, or `None` where it keeps no frame
/// record and so may not clobber its link register.
pub(super) type HelperCalls = Option<Vec<HelperCall>>;

/// `x16 = addr + disp`.
fn address_in_x16(code: &mut CodeBuf, addr: Reg, disp: i64) {
    if addr == Reg::X16 && disp.unsigned_abs() >= 1 << 24 {
        emit_reg_disp(code, Reg::X17, addr, disp);
        emit(code, enc_mov_reg(Reg::X16, Reg::X17));
    } else if addr != Reg::X16 || disp != 0 {
        emit_reg_disp(code, Reg::X16, addr, disp);
    }
}

/// A `bl` to `helper`, recorded in `calls`.
fn call(code: &mut CodeBuf, helper: Helper, calls: &mut Vec<HelperCall>) {
    calls.push((code.len(), helper));
    emit(code, enc_bl(0));
}

/// Load the binary128 object at `[addr + disp]` and narrow it into the
/// d-register `dd`. `bound` caps the access width when the storage is
/// under-aligned; such an access converts in place.
pub(super) fn emit_narrow_load(
    code: &mut CodeBuf,
    dd: u8,
    addr: Reg,
    disp: i64,
    bound: Option<u32>,
    frame: Frame,
    calls: &mut HelperCalls,
) -> Emit {
    if let (None, Some(calls)) = (bound, calls.as_mut()) {
        address_in_x16(code, addr, disp);
        call(code, Helper::Narrow, calls);
        emit(code, enc_fmov_x_to_d(dd, Reg::X16));
        return Ok(());
    }
    let r = narrow_regs(&[addr.0], frame)?;
    let (lo, hi, tmp, acc, aux) = (r[0], r[1], r[4], r[5], r[6]);
    let lowered = save(code, &r, frame);
    match bound {
        Some(a) => {
            let (base, off) = bound_base(code, addr, disp, 16, 8, a, aux);
            emit_agg_load_int(code, lo, base, off, 8, a, true, tmp);
            emit_agg_load_int(code, hi, base, off + 8, 8, a, true, tmp);
        }
        None => {
            let words = [(LDR_X, 0), (LDR_X, 8)].into_iter();
            let (base, disp) = object_base(code, addr, disp, words, aux);
            emit_mem(code, LDR_X, lo.0, base, disp, lo);
            emit_mem(code, LDR_X, hi.0, base, disp + 8, hi);
        }
    }
    narrow(code, &r);
    emit(code, enc_fmov_x_to_d(dd, acc));
    restore(code, &r, lowered);
    Ok(())
}

/// The seven registers [`narrow`] takes, none of `avoid`.
fn narrow_regs(avoid: &[u8], frame: Frame) -> Emit<[Reg; 7]> {
    borrow_regs::<7>(avoid, frame.fixed_regs, "a binary128 `long double` load")
}

/// Narrow the binary128 in `r[0]` (low half) and `r[1]` (high half) to
/// binary64 bits in `r[5]`, rounding to nearest with ties to even.
fn narrow(code: &mut CodeBuf, r: &[Reg; 7]) {
    let (lo, hi, sgn, exp, tmp, acc, aux) = (r[0], r[1], r[2], r[3], r[4], r[5], r[6]);
    emit(code, enc_lsr_imm(sgn, hi, 63));
    emit(code, enc_lsl_imm(sgn, sgn, 63));
    emit(code, enc_lsl_imm(exp, hi, 1));
    emit(code, enc_lsr_imm(exp, exp, 49));
    mask_low(code, hi, hi, 48);
    cmp_imm16(code, exp, tmp, 0x7fff);
    let to_finite = branch(code, enc_b_cond(Cond::Ne, 0));
    // Infinity keeps a zero significand; a NaN keeps its top payload
    // bits and stays quiet.
    emit(code, enc_orr_reg(tmp, hi, lo));
    let to_inf = branch(code, enc_cbz(tmp, 0));
    emit(code, enc_lsl_imm(tmp, hi, 4));
    emit(code, enc_rrr_shifted(ORR_REG, tmp, tmp, lo, Lsr, 60));
    logical_imm(code, LogicalOp::Orr, tmp, tmp, 0x7ff8 << 48);
    emit(code, enc_orr_reg(acc, sgn, tmp));
    let nan_done = branch(code, enc_b(0));
    patch(code, to_finite);
    // Top 64 significand bits as 1.63 fixed point; the rest is sticky.
    emit(code, enc_lsl_imm(hi, hi, 15));
    emit(code, enc_rrr_shifted(ORR_REG, hi, hi, lo, Lsr, 49));
    emit(code, enc_subs_imm(Reg::XZR, exp, 0));
    emit(code, enc_cset(tmp, Cond::Ne));
    emit(code, enc_rrr_shifted(ORR_REG, hi, hi, tmp, Lsl, 63));
    mask_low(code, lo, lo, 49);
    emit(code, enc_subs_imm(Reg::XZR, lo, 0));
    emit(code, enc_cset(lo, Cond::Ne));
    emit(code, enc_subs_imm(Reg::XZR, exp, 0));
    emit(code, enc_cset(tmp, Cond::Eq));
    emit(code, enc_add_reg(exp, exp, tmp));
    let to_zero = branch(code, enc_cbz(hi, 0));
    emit(code, enc_clz(tmp, hi));
    emit(code, enc_lslv(hi, hi, tmp));
    emit(code, enc_sub_reg(exp, exp, tmp));
    bias(code, exp, true);
    cmp_imm16(code, exp, tmp, 0x7ff);
    let to_inf2 = branch(code, enc_b_cond(Cond::Ge, 0));
    // Bits dropped from the fraction, less one: 10 for a normal
    // result, one more per binade below the normal range.
    emit(code, enc_movz(tmp, 1, 0));
    emit(code, enc_sub_reg(tmp, tmp, exp));
    emit(code, enc_rrr_shifted(BIC_REG, tmp, tmp, tmp, Asr, 63));
    emit(code, enc_add_imm(tmp, tmp, 10));
    cmp_imm16(code, tmp, aux, 63);
    let to_zero2 = branch(code, enc_b_cond(Cond::Gt, 0));
    emit(code, enc_lsr_imm(acc, hi, 1));
    emit(code, enc_lsrv(acc, acc, tmp));
    emit(code, enc_lsrv(aux, hi, tmp));
    emit(code, enc_sub_reg(tmp, Reg::XZR, tmp));
    emit(code, enc_lslv(hi, hi, tmp));
    emit(code, enc_subs_imm(Reg::XZR, hi, 0));
    emit(code, enc_cset(hi, Cond::Ne));
    emit(code, enc_orr_reg(lo, lo, hi));
    mask_low(code, hi, acc, 1);
    emit(code, enc_orr_reg(lo, lo, hi));
    mask_low(code, aux, aux, 1);
    emit(code, enc_and_reg(lo, lo, aux));
    emit(code, enc_sub_imm(hi, exp, 1));
    emit(code, enc_rrr_shifted(BIC_REG, exp, hi, hi, Asr, 63));
    emit(code, enc_rrr_shifted(ADD_REG, acc, acc, exp, Lsl, 52));
    emit(code, enc_add_reg(acc, acc, lo));
    emit(code, enc_add_reg(acc, acc, sgn));
    let round_done = branch(code, enc_b(0));
    patch(code, to_inf);
    patch(code, to_inf2);
    logical_imm(code, LogicalOp::Orr, acc, sgn, 0x7ff0 << 48);
    let inf_done = branch(code, enc_b(0));
    patch(code, to_zero);
    patch(code, to_zero2);
    emit(code, enc_mov_reg(acc, sgn));
    patch(code, nan_done);
    patch(code, round_done);
    patch(code, inf_done);
}

/// Widen the f64 in `dn` into the binary128 object at `[addr + disp]`.
/// `dn` is left untouched -- the c5 store rule keeps the stored value
/// in the accumulator. `bound` as for [`emit_narrow_load`].
pub(super) fn emit_widen_store(
    code: &mut CodeBuf,
    dn: u8,
    addr: Reg,
    disp: i64,
    bound: Option<u32>,
    frame: Frame,
    calls: &mut HelperCalls,
) -> Emit {
    if let (None, Some(calls)) = (bound, calls.as_mut()) {
        address_in_x16(code, addr, disp);
        emit(code, enc_fmov_d_to_x(Reg::X17, dn));
        call(code, Helper::Widen, calls);
        return Ok(());
    }
    let r = widen_regs(&[addr.0], frame)?;
    let (lo, hi, exp, tmp) = (r[0], r[1], r[2], r[4]);
    let lowered = save(code, &r, frame);
    emit(code, enc_fmov_d_to_x(lo, dn));
    widen(code, &r);
    match bound {
        Some(a) => {
            let (base, off) = bound_base(code, addr, disp, 16, 8, a, exp);
            store_bounded(code, lo, base, off, a, tmp);
            store_bounded(code, hi, base, off + 8, a, tmp);
        }
        None => {
            let words = [(STR_X, 0), (STR_X, 8)].into_iter();
            let (base, disp) = object_base(code, addr, disp, words, exp);
            emit_mem(code, STR_X, lo.0, base, disp, exp);
            emit_mem(code, STR_X, hi.0, base, disp + 8, exp);
        }
    }
    restore(code, &r, lowered);
    Ok(())
}

/// The five registers [`widen`] takes, none of `avoid`.
fn widen_regs(avoid: &[u8], frame: Frame) -> Emit<[Reg; 5]> {
    borrow_regs::<5>(avoid, frame.fixed_regs, "a binary128 `long double` store")
}

/// Widen the binary64 bits in `r[0]` to the binary128 in `r[0]` (low
/// half) and `r[1]` (high half); exact.
fn widen(code: &mut CodeBuf, r: &[Reg; 5]) {
    let (lo, hi, exp, man, tmp) = (r[0], r[1], r[2], r[3], r[4]);
    emit(code, enc_lsr_imm(hi, lo, 63));
    emit(code, enc_lsl_imm(hi, hi, 63));
    emit(code, enc_lsl_imm(exp, lo, 1));
    emit(code, enc_lsr_imm(exp, exp, 53));
    mask_low(code, man, lo, 52);
    cmp_imm16(code, exp, tmp, 0x7ff);
    let to_spec = branch(code, enc_b_cond(Cond::Eq, 0));
    let to_small = branch(code, enc_cbz(exp, 0));
    bias(code, exp, false);
    // Pack: the significand's low 4 bits fall in the low half.
    let pack = code.len();
    emit(code, enc_lsl_imm(lo, man, 60));
    emit(code, enc_rrr_shifted(ORR_REG, hi, hi, man, Lsr, 4));
    emit(code, enc_rrr_shifted(ORR_REG, hi, hi, exp, Lsl, 48));
    let to_store = branch(code, enc_b(0));
    patch(code, to_spec);
    emit(code, enc_lsl_imm(lo, man, 60));
    emit(code, enc_rrr_shifted(ORR_REG, hi, hi, man, Lsr, 4));
    logical_imm(code, LogicalOp::Orr, hi, hi, 0x7fff << 48);
    let to_store2 = branch(code, enc_cbz(man, 0));
    logical_imm(code, LogicalOp::Orr, hi, hi, 0x8000 << 32);
    let to_store3 = branch(code, enc_b(0));
    patch(code, to_small);
    let to_sub = branch(code, enc_cbnz(man, 0));
    emit(code, enc_mov_reg(lo, Reg::XZR));
    let to_store4 = branch(code, enc_b(0));
    patch(code, to_sub);
    // Subnormal: normalize so the leading bit becomes implicit.
    emit(code, enc_clz(tmp, man));
    emit(code, enc_sub_imm(tmp, tmp, 11));
    emit(code, enc_lslv(man, man, tmp));
    mask_low(code, man, man, 52);
    emit(code, enc_movz(exp, 15361, 0));
    emit(code, enc_sub_reg(exp, exp, tmp));
    let back = code.len();
    let w = enc_b(((pack as i64 - back as i64) / 4) as i32);
    emit(code, w);
    patch(code, to_store);
    patch(code, to_store2);
    patch(code, to_store3);
    patch(code, to_store4);
}

/// Append the helpers `calls` reach and point each call at its helper.
pub(super) fn emit_helpers(code: &mut CodeBuf, frame: Frame, calls: &[HelperCall]) -> Emit {
    for helper in [Helper::Narrow, Helper::Widen] {
        if !calls.iter().any(|&(_, h)| h == helper) {
            continue;
        }
        let at = code.len();
        match helper {
            Helper::Narrow => {
                let r = narrow_regs(&[16, 17], frame)?;
                let lowered = save(code, &r, frame);
                emit(code, enc_ldp_off(r[0], r[1], Reg::X16, 0));
                narrow(code, &r);
                emit(code, enc_mov_reg(Reg::X16, r[5]));
                restore(code, &r, lowered);
            }
            Helper::Widen => {
                let r = widen_regs(&[16, 17], frame)?;
                let lowered = save(code, &r, frame);
                emit(code, enc_mov_reg(r[0], Reg::X17));
                widen(code, &r);
                emit(code, enc_stp_off(r[0], r[1], Reg::X16, 0));
                restore(code, &r, lowered);
            }
        }
        emit(code, enc_ret(Reg::X30));
        for &(site, _) in calls.iter().filter(|&&(_, h)| h == helper) {
            super::encode::patch(code, site, enc_bl(((at - site) / 4) as i32));
        }
    }
    Ok(())
}

/// Write the 8 bytes of `rs` to `[addr + off]` in `align`-wide pieces.
fn store_bounded(code: &mut CodeBuf, rs: Reg, addr: Reg, off: u32, align: u32, tmp: Reg) {
    for (i, (o, w)) in crate::badc_codegen::access_pieces(off, 8, align, true).enumerate() {
        let src = if i == 0 {
            rs
        } else {
            emit(code, enc_lsr_imm(tmp, rs, ((o - off) * 8) as u8));
            tmp
        };
        emit(code, enc_store_unit(w, src, addr, o));
    }
}
