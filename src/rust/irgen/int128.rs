//! 128-bit integer SSA lowering (`i128` and `u128`) as `(lo, hi)` 64-bit pairs.

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::ir::{BinOp, LoadKind, StoreKind, ValueId};

pub(crate) fn load_i128(b: &mut SsaBuilder, addr: ValueId) -> (ValueId, ValueId) {
    let lo = b.load(addr, LoadKind::I64);
    let hi_addr = b.binop_imm(BinOp::Add, addr, 8);
    let hi = b.load(hi_addr, LoadKind::I64);
    (lo, hi)
}

pub(crate) fn store_i128(b: &mut SsaBuilder, addr: ValueId, lo: ValueId, hi: ValueId) {
    b.store(addr, lo, StoreKind::I64);
    let hi_addr = b.binop_imm(BinOp::Add, addr, 8);
    b.store(hi_addr, hi, StoreKind::I64);
}

pub(crate) fn imm_i128(b: &mut SsaBuilder, v: i128) -> (ValueId, ValueId) {
    let lo = b.imm(v as i64);
    let hi = b.imm((v >> 64) as i64);
    (lo, hi)
}

pub(crate) fn add128(
    b: &mut SsaBuilder,
    alo: ValueId,
    ahi: ValueId,
    blo: ValueId,
    bhi: ValueId,
) -> (ValueId, ValueId) {
    let lo = b.binop(BinOp::Add, alo, blo);
    let carry = b.binop(BinOp::Ult, lo, alo);
    let hi0 = b.binop(BinOp::Add, ahi, bhi);
    let hi = b.binop(BinOp::Add, hi0, carry);
    (lo, hi)
}

pub(crate) fn sub128(
    b: &mut SsaBuilder,
    alo: ValueId,
    ahi: ValueId,
    blo: ValueId,
    bhi: ValueId,
) -> (ValueId, ValueId) {
    let borrow = b.binop(BinOp::Ult, alo, blo);
    let lo = b.binop(BinOp::Sub, alo, blo);
    let hi0 = b.binop(BinOp::Sub, ahi, bhi);
    let hi = b.binop(BinOp::Sub, hi0, borrow);
    (lo, hi)
}

pub(crate) fn neg128(b: &mut SsaBuilder, lo: ValueId, hi: ValueId) -> (ValueId, ValueId) {
    let z = b.imm(0);
    sub128(b, z, z, lo, hi)
}

pub(crate) fn mul128(
    b: &mut SsaBuilder,
    alo: ValueId,
    ahi: ValueId,
    blo: ValueId,
    bhi: ValueId,
) -> (ValueId, ValueId) {
    let lo = b.binop(BinOp::Mul, alo, blo);
    let hi_cross = b.binop(BinOp::Mulhu, alo, blo);
    let t1 = b.binop(BinOp::Mul, alo, bhi);
    let t2 = b.binop(BinOp::Mul, ahi, blo);
    let hi0 = b.binop(BinOp::Add, hi_cross, t1);
    let hi = b.binop(BinOp::Add, hi0, t2);
    (lo, hi)
}

/// Whether the product of two 128-bit integers does not fit in 128 bits.
pub(crate) fn mul128_overflows(
    b: &mut SsaBuilder,
    alo: ValueId,
    ahi: ValueId,
    blo: ValueId,
    bhi: ValueId,
    signed: bool,
) -> ValueId {
    if signed {
        // The magnitudes multiply as unsigned integers; the sign decides the limit.
        let mut abs = |lo: ValueId, hi: ValueId| {
            let sign = b.binop_imm(BinOp::Shr, hi, 63);
            let lo = b.binop(BinOp::Xor, lo, sign);
            let hi = b.binop(BinOp::Xor, hi, sign);
            let (lo, hi) = sub128(b, lo, hi, sign, sign);
            (lo, hi, sign)
        };
        let (alo, ahi, a_sign) = abs(alo, ahi);
        let (blo, bhi, b_sign) = abs(blo, bhi);
        let over = mul128_overflows(b, alo, ahi, blo, bhi, false);
        let (plo, phi) = mul128(b, alo, ahi, blo, bhi);
        let top = b.binop_imm(BinOp::Lt, phi, 0);
        let negative = b.binop(BinOp::Ne, a_sign, b_sign);
        let lo_zero = b.binop_imm(BinOp::Eq, plo, 0);
        let hi_min = b.binop_imm(BinOp::Eq, phi, i64::MIN);
        let min = b.binop(BinOp::And, lo_zero, hi_min);
        let min = b.binop(BinOp::And, min, negative);
        let too_big = b.binop(BinOp::Xor, top, min);
        return b.binop(BinOp::Or, over, too_big);
    }
    let a_big = b.binop_imm(BinOp::Ne, ahi, 0);
    let b_big = b.binop_imm(BinOp::Ne, bhi, 0);
    let both = b.binop(BinOp::And, a_big, b_big);
    let above1 = b.binop(BinOp::Mulhu, ahi, blo);
    let above2 = b.binop(BinOp::Mulhu, alo, bhi);
    let above = b.binop(BinOp::Or, above1, above2);
    let above = b.binop_imm(BinOp::Ne, above, 0);
    // Without `both` only one of the two middle products is nonzero.
    let t1 = b.binop(BinOp::Mul, ahi, blo);
    let t2 = b.binop(BinOp::Mul, alo, bhi);
    let middle = b.binop(BinOp::Add, t1, t2);
    let low = b.binop(BinOp::Mulhu, alo, blo);
    let hi = b.binop(BinOp::Add, low, middle);
    let carry = b.binop(BinOp::Ult, hi, low);
    let over = b.binop(BinOp::Or, both, above);
    b.binop(BinOp::Or, over, carry)
}

pub(crate) fn shl128(
    b: &mut SsaBuilder,
    lo: ValueId,
    hi: ValueId,
    amt: ValueId,
) -> (ValueId, ValueId) {
    let s = b.binop_imm(BinOp::And, amt, 127);
    let is_big = b.binop_imm(BinOp::Uge, s, 64);
    let is_zero = b.binop_imm(BinOp::Eq, s, 0);

    let lo_slot = b.alloc_synthetic_local();
    let hi_slot = b.alloc_synthetic_local();

    let bb_zero = b.new_block();
    let bb_nz = b.new_block();
    let bb_big = b.new_block();
    let bb_small = b.new_block();
    let bb_done = b.new_block();

    b.branch_nonzero(is_zero, bb_zero, bb_nz);

    b.switch_to(bb_zero);
    b.store_local(lo_slot, lo, StoreKind::I64);
    b.store_local(hi_slot, hi, StoreKind::I64);
    b.jmp(bb_done);

    b.switch_to(bb_nz);
    b.branch_nonzero(is_big, bb_big, bb_small);

    b.switch_to(bb_big);
    let s64 = b.binop_imm(BinOp::Sub, s, 64);
    let big_hi = b.binop(BinOp::Shl, lo, s64);
    let z = b.imm(0);
    b.store_local(lo_slot, z, StoreKind::I64);
    b.store_local(hi_slot, big_hi, StoreKind::I64);
    b.jmp(bb_done);

    b.switch_to(bb_small);
    let new_lo = b.binop(BinOp::Shl, lo, s);
    let c64 = b.imm(64);
    let inv = b.binop(BinOp::Sub, c64, s);
    let hi_part1 = b.binop(BinOp::Shl, hi, s);
    let hi_part2 = b.binop(BinOp::Shru, lo, inv);
    let new_hi = b.binop(BinOp::Or, hi_part1, hi_part2);
    b.store_local(lo_slot, new_lo, StoreKind::I64);
    b.store_local(hi_slot, new_hi, StoreKind::I64);
    b.jmp(bb_done);

    b.switch_to(bb_done);
    (
        b.load_local(lo_slot, LoadKind::I64),
        b.load_local(hi_slot, LoadKind::I64),
    )
}

pub(crate) fn shr128(
    b: &mut SsaBuilder,
    lo: ValueId,
    hi: ValueId,
    amt: ValueId,
    signed: bool,
) -> (ValueId, ValueId) {
    let s = b.binop_imm(BinOp::And, amt, 127);
    let is_big = b.binop_imm(BinOp::Uge, s, 64);
    let is_zero = b.binop_imm(BinOp::Eq, s, 0);
    let hi_shift_op = if signed { BinOp::Shr } else { BinOp::Shru };

    let lo_slot = b.alloc_synthetic_local();
    let hi_slot = b.alloc_synthetic_local();

    let bb_zero = b.new_block();
    let bb_nz = b.new_block();
    let bb_big = b.new_block();
    let bb_small = b.new_block();
    let bb_done = b.new_block();

    b.branch_nonzero(is_zero, bb_zero, bb_nz);

    b.switch_to(bb_zero);
    b.store_local(lo_slot, lo, StoreKind::I64);
    b.store_local(hi_slot, hi, StoreKind::I64);
    b.jmp(bb_done);

    b.switch_to(bb_nz);
    b.branch_nonzero(is_big, bb_big, bb_small);

    b.switch_to(bb_big);
    let s64 = b.binop_imm(BinOp::Sub, s, 64);
    let big_lo = b.binop(hi_shift_op, hi, s64);
    let big_hi = if signed {
        b.binop_imm(BinOp::Shr, hi, 63)
    } else {
        b.imm(0)
    };
    b.store_local(lo_slot, big_lo, StoreKind::I64);
    b.store_local(hi_slot, big_hi, StoreKind::I64);
    b.jmp(bb_done);

    b.switch_to(bb_small);
    let new_hi = b.binop(hi_shift_op, hi, s);
    let c64 = b.imm(64);
    let inv = b.binop(BinOp::Sub, c64, s);
    let lo_part1 = b.binop(BinOp::Shru, lo, s);
    let lo_part2 = b.binop(BinOp::Shl, hi, inv);
    let new_lo = b.binop(BinOp::Or, lo_part1, lo_part2);
    b.store_local(lo_slot, new_lo, StoreKind::I64);
    b.store_local(hi_slot, new_hi, StoreKind::I64);
    b.jmp(bb_done);

    b.switch_to(bb_done);
    (
        b.load_local(lo_slot, LoadKind::I64),
        b.load_local(hi_slot, LoadKind::I64),
    )
}

pub(crate) fn cmp128(
    b: &mut SsaBuilder,
    op: crate::rust::ast::BinOpKind,
    alo: ValueId,
    ahi: ValueId,
    blo: ValueId,
    bhi: ValueId,
    signed: bool,
) -> ValueId {
    use crate::rust::ast::BinOpKind;
    let hi_eq = b.binop(BinOp::Eq, ahi, bhi);
    match op {
        BinOpKind::Eq => {
            let lo_eq = b.binop(BinOp::Eq, alo, blo);
            b.binop(BinOp::And, hi_eq, lo_eq)
        }
        BinOpKind::Ne => {
            let lo_ne = b.binop(BinOp::Ne, alo, blo);
            let hi_ne = b.binop(BinOp::Ne, ahi, bhi);
            b.binop(BinOp::Or, hi_ne, lo_ne)
        }
        BinOpKind::Lt | BinOpKind::Le | BinOpKind::Gt | BinOpKind::Ge => {
            let (hi_strict, lo_op) = match (op, signed) {
                (BinOpKind::Lt, true) => (BinOp::Lt, BinOp::Ult),
                (BinOpKind::Lt, false) => (BinOp::Ult, BinOp::Ult),
                (BinOpKind::Le, true) => (BinOp::Lt, BinOp::Ule),
                (BinOpKind::Le, false) => (BinOp::Ult, BinOp::Ule),
                (BinOpKind::Gt, true) => (BinOp::Gt, BinOp::Ugt),
                (BinOpKind::Gt, false) => (BinOp::Ugt, BinOp::Ugt),
                (BinOpKind::Ge, true) => (BinOp::Gt, BinOp::Uge),
                (BinOpKind::Ge, false) => (BinOp::Ugt, BinOp::Uge),
                _ => unreachable!(),
            };
            let h_cmp = b.binop(hi_strict, ahi, bhi);
            let l_cmp = b.binop(lo_op, alo, blo);
            let tie = b.binop(BinOp::And, hi_eq, l_cmp);
            b.binop(BinOp::Or, h_cmp, tie)
        }
        _ => b.imm(0),
    }
}

/// Bitwise unsigned 128-bit division returning `(q_lo, q_hi, r_lo, r_hi)`.
pub(crate) fn udivmod128(
    b: &mut SsaBuilder,
    nlo: ValueId,
    nhi: ValueId,
    dlo: ValueId,
    dhi: ValueId,
) -> (ValueId, ValueId, ValueId, ValueId) {
    let qlo_s = b.alloc_synthetic_local();
    let qhi_s = b.alloc_synthetic_local();
    let rlo_s = b.alloc_synthetic_local();
    let rhi_s = b.alloc_synthetic_local();
    let nlo_s = b.alloc_synthetic_local();
    let nhi_s = b.alloc_synthetic_local();
    let cnt_s = b.alloc_synthetic_local();

    let z = b.imm(0);
    b.store_local(qlo_s, z, StoreKind::I64);
    b.store_local(qhi_s, z, StoreKind::I64);
    b.store_local(rlo_s, z, StoreKind::I64);
    b.store_local(rhi_s, z, StoreKind::I64);
    b.store_local(nlo_s, nlo, StoreKind::I64);
    b.store_local(nhi_s, nhi, StoreKind::I64);
    let c128 = b.imm(128);
    b.store_local(cnt_s, c128, StoreKind::I64);

    let bb_head = b.new_block();
    let bb_body = b.new_block();
    let bb_sub = b.new_block();
    let bb_next = b.new_block();
    let bb_done = b.new_block();
    b.jmp(bb_head);

    b.switch_to(bb_head);
    let cnt = b.load_local(cnt_s, LoadKind::I64);
    let more = b.binop_imm(BinOp::Gt, cnt, 0);
    b.branch_nonzero(more, bb_body, bb_done);

    b.switch_to(bb_body);
    let cur_nlo = b.load_local(nlo_s, LoadKind::I64);
    let cur_nhi = b.load_local(nhi_s, LoadKind::I64);
    let cur_rlo = b.load_local(rlo_s, LoadKind::I64);
    let cur_rhi = b.load_local(rhi_s, LoadKind::I64);
    let cur_qlo = b.load_local(qlo_s, LoadKind::I64);
    let cur_qhi = b.load_local(qhi_s, LoadKind::I64);

    // Shift (r << 1) | top_bit(n)
    let top_n = b.binop_imm(BinOp::Shru, cur_nhi, 63);
    let r_carry = b.binop_imm(BinOp::Shru, cur_rlo, 63);
    let rhi_sh = b.binop_imm(BinOp::Shl, cur_rhi, 1);
    let nr_hi = b.binop(BinOp::Or, rhi_sh, r_carry);
    let rlo_sh = b.binop_imm(BinOp::Shl, cur_rlo, 1);
    let nr_lo = b.binop(BinOp::Or, rlo_sh, top_n);
    b.store_local(rlo_s, nr_lo, StoreKind::I64);
    b.store_local(rhi_s, nr_hi, StoreKind::I64);

    // Shift n <<= 1
    let n_carry = b.binop_imm(BinOp::Shru, cur_nlo, 63);
    let nhi_sh = b.binop_imm(BinOp::Shl, cur_nhi, 1);
    let nn_hi = b.binop(BinOp::Or, nhi_sh, n_carry);
    let nn_lo = b.binop_imm(BinOp::Shl, cur_nlo, 1);
    b.store_local(nlo_s, nn_lo, StoreKind::I64);
    b.store_local(nhi_s, nn_hi, StoreKind::I64);

    // Shift q <<= 1
    let q_carry = b.binop_imm(BinOp::Shru, cur_qlo, 63);
    let qhi_sh = b.binop_imm(BinOp::Shl, cur_qhi, 1);
    let nq_hi = b.binop(BinOp::Or, qhi_sh, q_carry);
    let nq_lo = b.binop_imm(BinOp::Shl, cur_qlo, 1);
    b.store_local(qlo_s, nq_lo, StoreKind::I64);
    b.store_local(qhi_s, nq_hi, StoreKind::I64);

    // If r >= d: r -= d; q |= 1
    let ge = cmp128(
        b,
        crate::rust::ast::BinOpKind::Ge,
        nr_lo,
        nr_hi,
        dlo,
        dhi,
        false,
    );
    b.branch_nonzero(ge, bb_sub, bb_next);

    b.switch_to(bb_sub);
    let rlo2 = b.load_local(rlo_s, LoadKind::I64);
    let rhi2 = b.load_local(rhi_s, LoadKind::I64);
    let (sr_lo, sr_hi) = sub128(b, rlo2, rhi2, dlo, dhi);
    b.store_local(rlo_s, sr_lo, StoreKind::I64);
    b.store_local(rhi_s, sr_hi, StoreKind::I64);
    let qlo2 = b.load_local(qlo_s, LoadKind::I64);
    let qlo3 = b.binop_imm(BinOp::Or, qlo2, 1);
    b.store_local(qlo_s, qlo3, StoreKind::I64);
    b.jmp(bb_next);

    b.switch_to(bb_next);
    let cnt2 = b.load_local(cnt_s, LoadKind::I64);
    let cnt3 = b.binop_imm(BinOp::Sub, cnt2, 1);
    b.store_local(cnt_s, cnt3, StoreKind::I64);
    b.jmp(bb_head);

    b.switch_to(bb_done);
    (
        b.load_local(qlo_s, LoadKind::I64),
        b.load_local(qhi_s, LoadKind::I64),
        b.load_local(rlo_s, LoadKind::I64),
        b.load_local(rhi_s, LoadKind::I64),
    )
}

pub(crate) fn choose_i64(b: &mut SsaBuilder, cond: ValueId, a: ValueId, c: ValueId) -> ValueId {
    let slot = b.alloc_synthetic_local();
    let bb_t = b.new_block();
    let bb_f = b.new_block();
    let bb_d = b.new_block();
    b.branch_nonzero(cond, bb_t, bb_f);
    b.switch_to(bb_t);
    b.store_local(slot, a, StoreKind::I64);
    b.jmp(bb_d);
    b.switch_to(bb_f);
    b.store_local(slot, c, StoreKind::I64);
    b.jmp(bb_d);
    b.switch_to(bb_d);
    b.load_local(slot, LoadKind::I64)
}

pub(crate) fn sdivmod128(
    b: &mut SsaBuilder,
    nlo: ValueId,
    nhi: ValueId,
    dlo: ValueId,
    dhi: ValueId,
) -> (ValueId, ValueId, ValueId, ValueId) {
    let n_neg = b.binop_imm(BinOp::Lt, nhi, 0);
    let d_neg = b.binop_imm(BinOp::Lt, dhi, 0);
    let q_neg = b.binop(BinOp::Xor, n_neg, d_neg);

    let an_lo_s = b.alloc_synthetic_local();
    let an_hi_s = b.alloc_synthetic_local();
    let ad_lo_s = b.alloc_synthetic_local();
    let ad_hi_s = b.alloc_synthetic_local();

    let (neg_nlo, neg_nhi) = neg128(b, nlo, nhi);
    let an_lo = choose_i64(b, n_neg, neg_nlo, nlo);
    let an_hi = choose_i64(b, n_neg, neg_nhi, nhi);
    b.store_local(an_lo_s, an_lo, StoreKind::I64);
    b.store_local(an_hi_s, an_hi, StoreKind::I64);

    let (neg_dlo, neg_dhi) = neg128(b, dlo, dhi);
    let ad_lo = choose_i64(b, d_neg, neg_dlo, dlo);
    let ad_hi = choose_i64(b, d_neg, neg_dhi, dhi);
    b.store_local(ad_lo_s, ad_lo, StoreKind::I64);
    b.store_local(ad_hi_s, ad_hi, StoreKind::I64);

    let an_lo_v = b.load_local(an_lo_s, LoadKind::I64);
    let an_hi_v = b.load_local(an_hi_s, LoadKind::I64);
    let ad_lo_v = b.load_local(ad_lo_s, LoadKind::I64);
    let ad_hi_v = b.load_local(ad_hi_s, LoadKind::I64);
    let (uqlo, uqhi, urlo, urhi) = udivmod128(b, an_lo_v, an_hi_v, ad_lo_v, ad_hi_v);
    let (nqlo, nqhi) = neg128(b, uqlo, uqhi);
    let (nrlo, nrhi) = neg128(b, urlo, urhi);
    (
        choose_i64(b, q_neg, nqlo, uqlo),
        choose_i64(b, q_neg, nqhi, uqhi),
        choose_i64(b, n_neg, nrlo, urlo),
        choose_i64(b, n_neg, nrhi, urhi),
    )
}
