//! 128-bit and arbitrary-bit-width integer lowering onto `SsaBuilder`.

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::ir::{BinOp, LoadKind, StoreKind, ValueId};
use crate::zig::hir::HirOverflowOp;

/// Normalize a scalar integer SSA value (<= 64 bits) to exact `(signed, bits)`.
pub(crate) fn normalize_int(b: &mut SsaBuilder, val: ValueId, signed: bool, bits: u16) -> ValueId {
    match bits {
        0 => b.imm(0),
        64 => val,
        8 if signed => b.extend(val, LoadKind::I8),
        16 if signed => b.extend(val, LoadKind::I16),
        32 if signed => b.extend(val, LoadKind::I32),
        1..=63 => {
            if signed {
                let shift = (64 - bits) as i64;
                let shl = b.binop_imm(BinOp::Shl, val, shift);
                b.binop_imm(BinOp::Shr, shl, shift)
            } else {
                let mask = ((1u64 << bits) - 1) as i64;
                b.binop_imm(BinOp::And, val, mask)
            }
        }
        _ => val,
    }
}

/// The 64 bits of `x` in reverse order.
pub(crate) fn bit_reverse_64(b: &mut SsaBuilder, x: ValueId) -> ValueId {
    let mut x = x;
    for (sh, m) in [
        (1, 0x5555_5555_5555_5555u64),
        (2, 0x3333_3333_3333_3333),
        (4, 0x0F0F_0F0F_0F0F_0F0F),
    ] {
        let h = b.binop_imm(BinOp::Shru, x, sh);
        let h = b.binop_imm(BinOp::And, h, m as i64);
        let l = b.binop_imm(BinOp::And, x, m as i64);
        let l = b.binop_imm(BinOp::Shl, l, sh);
        x = b.binop(BinOp::Or, h, l);
    }
    b.bswap(x, 8)
}

/// Load a 128-bit integer `(lo, hi)` from memory address `addr`.
pub(crate) fn load_i128(b: &mut SsaBuilder, addr: ValueId) -> (ValueId, ValueId) {
    let lo = b.load(addr, LoadKind::I64);
    let hi_addr = b.binop_imm(BinOp::Add, addr, 8);
    let hi = b.load(hi_addr, LoadKind::I64);
    (lo, hi)
}

/// Store a 128-bit integer `(lo, hi)` into memory address `addr`.
pub(crate) fn store_i128(b: &mut SsaBuilder, addr: ValueId, lo: ValueId, hi: ValueId) {
    b.store(addr, lo, StoreKind::I64);
    let hi_addr = b.binop_imm(BinOp::Add, addr, 8);
    b.store(hi_addr, hi, StoreKind::I64);
}

/// Normalize a 128-bit integer `(lo, hi)` to exact `(signed, bits)` where `65 <= bits <= 128`.
pub(crate) fn normalize_i128(
    b: &mut SsaBuilder,
    lo: ValueId,
    hi: ValueId,
    signed: bool,
    bits: u16,
) -> (ValueId, ValueId) {
    if bits >= 128 {
        return (lo, hi);
    }
    let hi_bits = bits - 64;
    let hi_n = normalize_int(b, hi, signed, hi_bits);
    (lo, hi_n)
}

pub(crate) fn add_i128(
    b: &mut SsaBuilder,
    a: (ValueId, ValueId),
    c: (ValueId, ValueId),
) -> (ValueId, ValueId) {
    let lo = b.binop(BinOp::Add, a.0, c.0);
    let carry = b.binop(BinOp::Ult, lo, a.0);
    let hi0 = b.binop(BinOp::Add, a.1, c.1);
    let hi = b.binop(BinOp::Add, hi0, carry);
    (lo, hi)
}

pub(crate) fn sub_i128(
    b: &mut SsaBuilder,
    a: (ValueId, ValueId),
    c: (ValueId, ValueId),
) -> (ValueId, ValueId) {
    let borrow = b.binop(BinOp::Ult, a.0, c.0);
    let lo = b.binop(BinOp::Sub, a.0, c.0);
    let hi0 = b.binop(BinOp::Sub, a.1, c.1);
    let hi = b.binop(BinOp::Sub, hi0, borrow);
    (lo, hi)
}

pub(crate) fn neg_i128(b: &mut SsaBuilder, a: (ValueId, ValueId)) -> (ValueId, ValueId) {
    let zero = b.imm(0);
    sub_i128(b, (zero, zero), a)
}

pub(crate) fn mul_i128(
    b: &mut SsaBuilder,
    a: (ValueId, ValueId),
    c: (ValueId, ValueId),
) -> (ValueId, ValueId) {
    let lo = b.binop(BinOp::Mul, a.0, c.0);
    let hi0 = b.binop(BinOp::Mulhu, a.0, c.0);
    let cross1 = b.binop(BinOp::Mul, a.0, c.1);
    let cross2 = b.binop(BinOp::Mul, a.1, c.0);
    let hi1 = b.binop(BinOp::Add, hi0, cross1);
    let hi = b.binop(BinOp::Add, hi1, cross2);
    (lo, hi)
}

pub(crate) fn shl_i128(
    b: &mut SsaBuilder,
    a: (ValueId, ValueId),
    amt: ValueId,
) -> (ValueId, ValueId) {
    let s = b.binop_imm(BinOp::And, amt, 127);
    let is_zero = b.binop_imm(BinOp::Eq, s, 0);
    let ge64 = b.binop_imm(BinOp::Uge, s, 64);

    // Branch: if s == 0 -> (a.0, a.1); else if s >= 64 -> (0, a.0 << (s - 64)); else -> (a.0 << s, (a.1 << s) | (a.0 >> (64 - s))).
    let out_slot = b.alloc_synthetic_struct(16, 8);
    let out_addr = b.local_addr(out_slot);
    let bb_zero = b.new_block();
    let bb_nz = b.new_block();
    let bb_ge64 = b.new_block();
    let bb_lt64 = b.new_block();
    let bb_done = b.new_block();

    b.branch_nonzero(is_zero, bb_zero, bb_nz);

    b.switch_to(bb_zero);
    store_i128(b, out_addr, a.0, a.1);
    b.jmp(bb_done);

    b.switch_to(bb_nz);
    b.branch_nonzero(ge64, bb_ge64, bb_lt64);

    b.switch_to(bb_ge64);
    let s64 = b.binop_imm(BinOp::Sub, s, 64);
    let z = b.imm(0);
    let hi_ge = b.binop(BinOp::Shl, a.0, s64);
    store_i128(b, out_addr, z, hi_ge);
    b.jmp(bb_done);

    b.switch_to(bb_lt64);
    let sixty4 = b.imm(64);
    let inv = b.binop(BinOp::Sub, sixty4, s);
    let lo_lt = b.binop(BinOp::Shl, a.0, s);
    let hi_p1 = b.binop(BinOp::Shl, a.1, s);
    let hi_p2 = b.binop(BinOp::Shru, a.0, inv);
    let hi_lt = b.binop(BinOp::Or, hi_p1, hi_p2);
    store_i128(b, out_addr, lo_lt, hi_lt);
    b.jmp(bb_done);

    b.switch_to(bb_done);
    load_i128(b, out_addr)
}

pub(crate) fn shr_i128(
    b: &mut SsaBuilder,
    a: (ValueId, ValueId),
    amt: ValueId,
    signed: bool,
) -> (ValueId, ValueId) {
    let s = b.binop_imm(BinOp::And, amt, 127);
    let is_zero = b.binop_imm(BinOp::Eq, s, 0);
    let ge64 = b.binop_imm(BinOp::Uge, s, 64);
    let shr_op = if signed { BinOp::Shr } else { BinOp::Shru };

    let out_slot = b.alloc_synthetic_struct(16, 8);
    let out_addr = b.local_addr(out_slot);
    let bb_zero = b.new_block();
    let bb_nz = b.new_block();
    let bb_ge64 = b.new_block();
    let bb_lt64 = b.new_block();
    let bb_done = b.new_block();

    b.branch_nonzero(is_zero, bb_zero, bb_nz);

    b.switch_to(bb_zero);
    store_i128(b, out_addr, a.0, a.1);
    b.jmp(bb_done);

    b.switch_to(bb_nz);
    b.branch_nonzero(ge64, bb_ge64, bb_lt64);

    b.switch_to(bb_ge64);
    let s64 = b.binop_imm(BinOp::Sub, s, 64);
    let lo_ge = b.binop(shr_op, a.1, s64);
    let hi_ge = if signed {
        b.binop_imm(BinOp::Shr, a.1, 63)
    } else {
        b.imm(0)
    };
    store_i128(b, out_addr, lo_ge, hi_ge);
    b.jmp(bb_done);

    b.switch_to(bb_lt64);
    let sixty4 = b.imm(64);
    let inv = b.binop(BinOp::Sub, sixty4, s);
    let lo_p1 = b.binop(BinOp::Shru, a.0, s);
    let lo_p2 = b.binop(BinOp::Shl, a.1, inv);
    let lo_lt = b.binop(BinOp::Or, lo_p1, lo_p2);
    let hi_lt = b.binop(shr_op, a.1, s);
    store_i128(b, out_addr, lo_lt, hi_lt);
    b.jmp(bb_done);

    b.switch_to(bb_done);
    load_i128(b, out_addr)
}

pub(crate) fn cmp_i128(
    b: &mut SsaBuilder,
    op: BinOp,
    a: (ValueId, ValueId),
    c: (ValueId, ValueId),
    signed: bool,
) -> ValueId {
    match op {
        BinOp::Eq => {
            let e_lo = b.binop(BinOp::Eq, a.0, c.0);
            let e_hi = b.binop(BinOp::Eq, a.1, c.1);
            b.binop(BinOp::And, e_lo, e_hi)
        }
        BinOp::Ne => {
            let n_lo = b.binop(BinOp::Ne, a.0, c.0);
            let n_hi = b.binop(BinOp::Ne, a.1, c.1);
            b.binop(BinOp::Or, n_lo, n_hi)
        }
        BinOp::Lt | BinOp::Ult => {
            let hi_lt = b.binop(if signed { BinOp::Lt } else { BinOp::Ult }, a.1, c.1);
            let hi_eq = b.binop(BinOp::Eq, a.1, c.1);
            let lo_lt = b.binop(BinOp::Ult, a.0, c.0);
            let tie = b.binop(BinOp::And, hi_eq, lo_lt);
            b.binop(BinOp::Or, hi_lt, tie)
        }
        BinOp::Le | BinOp::Ule => {
            let gt = cmp_i128(b, BinOp::Lt, c, a, signed);
            b.binop_imm(BinOp::Xor, gt, 1)
        }
        BinOp::Gt | BinOp::Ugt => cmp_i128(b, BinOp::Lt, c, a, signed),
        BinOp::Ge | BinOp::Uge => {
            let lt = cmp_i128(b, BinOp::Lt, a, c, signed);
            b.binop_imm(BinOp::Xor, lt, 1)
        }
        _ => b.imm(0),
    }
}

/// `a op c` on integers of `bits` bits, 65 to 128, reduced to them, and
/// whether the exact result does not fit them. For `Shl`, `c.0` is the
/// shift amount.
pub(crate) fn overflow_i128(
    b: &mut SsaBuilder,
    op: HirOverflowOp,
    a: (ValueId, ValueId),
    c: (ValueId, ValueId),
    (signed, bits): (bool, u16),
) -> ((ValueId, ValueId), ValueId) {
    let raw = match op {
        HirOverflowOp::Add => add_i128(b, a, c),
        HirOverflowOp::Sub => sub_i128(b, a, c),
        HirOverflowOp::Mul => mul_i128(b, a, c),
        HirOverflowOp::Shl => shl_i128(b, a, c.0),
    };
    let res = normalize_i128(b, raw.0, raw.1, signed, bits);
    // Below 128 bits a sum or difference of in-range operands is exact in
    // 128 bits, so it overflows when reducing it changes it.
    let reduced = cmp_i128(b, BinOp::Ne, raw, res, signed);
    let sign = |b: &mut SsaBuilder, v: ValueId| b.binop_imm(BinOp::Lt, v, 0);
    let ov = match op {
        HirOverflowOp::Add | HirOverflowOp::Sub if bits < 128 => reduced,
        HirOverflowOp::Add if signed => {
            let xa = b.binop(BinOp::Xor, a.1, raw.1);
            let xc = b.binop(BinOp::Xor, c.1, raw.1);
            let both = b.binop(BinOp::And, xa, xc);
            sign(b, both)
        }
        HirOverflowOp::Add => cmp_i128(b, BinOp::Ult, raw, a, false),
        HirOverflowOp::Sub if signed => {
            let x1 = b.binop(BinOp::Xor, a.1, c.1);
            let x2 = b.binop(BinOp::Xor, a.1, raw.1);
            let both = b.binop(BinOp::And, x1, x2);
            sign(b, both)
        }
        HirOverflowOp::Sub => cmp_i128(b, BinOp::Ult, a, c, false),
        HirOverflowOp::Mul => mul_overflows_i128(b, a, c, signed, bits),
        HirOverflowOp::Shl => {
            let back = shr_i128(b, res, c.0, signed);
            cmp_i128(b, BinOp::Ne, back, a, signed)
        }
    };
    (res, ov)
}

/// Whether `a * c` does not fit `bits` bits: the unsigned product of the
/// magnitudes exceeds 128 bits when dividing it back by one does not give
/// the other, else it is compared with the largest magnitude of the sign.
fn mul_overflows_i128(
    b: &mut SsaBuilder,
    a: (ValueId, ValueId),
    c: (ValueId, ValueId),
    signed: bool,
    bits: u16,
) -> ValueId {
    let magnitude = |b: &mut SsaBuilder, v: (ValueId, ValueId)| {
        if !signed {
            return v;
        }
        let n = neg_i128(b, v);
        let neg = b.binop_imm(BinOp::Lt, v.1, 0);
        let lo = select(b, neg, n.0, v.0);
        let hi = select(b, neg, n.1, v.1);
        (lo, hi)
    };
    let (ma, mc) = (magnitude(b, a), magnitude(b, c));
    let prod = mul_i128(b, ma, mc);
    let zero = b.imm(0);
    let a_zero = cmp_i128(b, BinOp::Eq, ma, (zero, zero), false);
    let den = (b.binop(BinOp::Add, ma.0, a_zero), ma.1);
    let quot = udivmod_i128(b, prod, den, false);
    let differs = cmp_i128(b, BinOp::Ne, quot, mc, false);
    let wide = b.binop_imm(BinOp::Eq, a_zero, 0);
    let wide = b.binop(BinOp::And, wide, differs);
    // The largest magnitude: 2^bits - 1, or 2^(bits-1) - 1 plus one when
    // the product is negative.
    let ones = b.imm(-1);
    let limit = match signed {
        false => normalize_i128(b, ones, ones, false, bits),
        true => {
            let max = normalize_i128(b, ones, ones, false, bits - 1);
            let xs = b.binop(BinOp::Xor, a.1, c.1);
            let neg = b.binop_imm(BinOp::Lt, xs, 0);
            add_i128(b, max, (neg, zero))
        }
    };
    let over = cmp_i128(b, BinOp::Ugt, prod, limit, false);
    b.binop(BinOp::Or, wide, over)
}

/// `t` when `cond` is nonzero, else `f`.
fn select(b: &mut SsaBuilder, cond: ValueId, t: ValueId, f: ValueId) -> ValueId {
    let mask = b.neg(cond);
    let x = b.binop(BinOp::Xor, t, f);
    let m = b.binop(BinOp::And, x, mask);
    b.binop(BinOp::Xor, f, m)
}

/// Unsigned 128-bit division/remainder via restoring binary long division loop.
pub(crate) fn udivmod_i128(
    b: &mut SsaBuilder,
    num: (ValueId, ValueId),
    den: (ValueId, ValueId),
    want_rem: bool,
) -> (ValueId, ValueId) {
    let q_slot = b.alloc_synthetic_struct(16, 8);
    let r_slot = b.alloc_synthetic_struct(16, 8);
    let n_slot = b.alloc_synthetic_struct(16, 8);
    let i_slot = b.alloc_synthetic_local();

    let q_addr = b.local_addr(q_slot);
    let r_addr = b.local_addr(r_slot);
    let n_addr = b.local_addr(n_slot);
    let z = b.imm(0);
    store_i128(b, q_addr, z, z);
    store_i128(b, r_addr, z, z);
    store_i128(b, n_addr, num.0, num.1);
    let c128 = b.imm(128);
    b.store_local(i_slot, c128, StoreKind::I64);

    let bb_head = b.new_block();
    let bb_body = b.new_block();
    let bb_sub = b.new_block();
    let bb_next = b.new_block();
    let bb_done = b.new_block();
    b.jmp(bb_head);

    b.switch_to(bb_head);
    let i_val = b.load_local(i_slot, LoadKind::I64);
    let cont = b.binop_imm(BinOp::Gt, i_val, 0);
    b.branch_nonzero(cont, bb_body, bb_done);

    b.switch_to(bb_body);
    let n_cur = load_i128(b, n_addr);
    let top_bit = b.binop_imm(BinOp::Shru, n_cur.1, 63);
    let one = b.imm(1);
    let n_next = shl_i128(b, n_cur, one);
    store_i128(b, n_addr, n_next.0, n_next.1);

    let r_cur = load_i128(b, r_addr);
    let r_sh = shl_i128(b, r_cur, one);
    let r_lo = b.binop(BinOp::Or, r_sh.0, top_bit);
    let r_new = (r_lo, r_sh.1);
    store_i128(b, r_addr, r_new.0, r_new.1);

    let q_cur = load_i128(b, q_addr);
    let q_sh = shl_i128(b, q_cur, one);
    store_i128(b, q_addr, q_sh.0, q_sh.1);

    let ge = cmp_i128(b, BinOp::Uge, r_new, den, false);
    b.branch_nonzero(ge, bb_sub, bb_next);

    b.switch_to(bb_sub);
    let r_sub = sub_i128(b, r_new, den);
    store_i128(b, r_addr, r_sub.0, r_sub.1);
    let q_set = b.binop_imm(BinOp::Or, q_sh.0, 1);
    store_i128(b, q_addr, q_set, q_sh.1);
    b.jmp(bb_next);

    b.switch_to(bb_next);
    let i_dec = b.binop_imm(BinOp::Sub, i_val, 1);
    b.store_local(i_slot, i_dec, StoreKind::I64);
    b.jmp(bb_head);

    b.switch_to(bb_done);
    if want_rem {
        load_i128(b, r_addr)
    } else {
        load_i128(b, q_addr)
    }
}

pub(crate) fn sdivmod_i128(
    b: &mut SsaBuilder,
    num: (ValueId, ValueId),
    den: (ValueId, ValueId),
    want_rem: bool,
) -> (ValueId, ValueId) {
    let n_neg = b.binop_imm(BinOp::Lt, num.1, 0);
    let d_neg = b.binop_imm(BinOp::Lt, den.1, 0);
    let an_slot = b.alloc_synthetic_struct(16, 8);
    let ad_slot = b.alloc_synthetic_struct(16, 8);
    let an_addr = b.local_addr(an_slot);
    let ad_addr = b.local_addr(ad_slot);
    store_i128(b, an_addr, num.0, num.1);
    store_i128(b, ad_addr, den.0, den.1);

    let bb_nn = b.new_block();
    let bb_n1 = b.new_block();
    b.branch_nonzero(n_neg, bb_nn, bb_n1);
    b.switch_to(bb_nn);
    let nn = neg_i128(b, num);
    store_i128(b, an_addr, nn.0, nn.1);
    b.jmp(bb_n1);

    b.switch_to(bb_n1);
    let bb_dn = b.new_block();
    let bb_d1 = b.new_block();
    b.branch_nonzero(d_neg, bb_dn, bb_d1);
    b.switch_to(bb_dn);
    let dn = neg_i128(b, den);
    store_i128(b, ad_addr, dn.0, dn.1);
    b.jmp(bb_d1);

    b.switch_to(bb_d1);
    let an = load_i128(b, an_addr);
    let ad = load_i128(b, ad_addr);
    let ures = udivmod_i128(b, an, ad, want_rem);
    let res_slot = b.alloc_synthetic_struct(16, 8);
    let res_addr = b.local_addr(res_slot);
    store_i128(b, res_addr, ures.0, ures.1);

    let neg_res = if want_rem {
        n_neg
    } else {
        b.binop(BinOp::Xor, n_neg, d_neg)
    };
    let bb_nr = b.new_block();
    let bb_done = b.new_block();
    b.branch_nonzero(neg_res, bb_nr, bb_done);
    b.switch_to(bb_nr);
    let rn = neg_i128(b, ures);
    store_i128(b, res_addr, rn.0, rn.1);
    b.jmp(bb_done);

    b.switch_to(bb_done);
    load_i128(b, res_addr)
}
