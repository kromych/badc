//! Integer lowering onto `SsaBuilder`: an integer wider than 64 bits is a
//! vector of 64-bit limbs, least significant first.

use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::ir::{BinOp, BitCountOp, FpCastKind, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::ssa::build::SsaBuilder;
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

/// An integer wider than 64 bits as its 64-bit limbs, least significant
/// first.
pub(crate) type Limbs = Vec<ValueId>;

/// The `n` limbs at `addr`.
pub(crate) fn load_limbs(b: &mut SsaBuilder, addr: ValueId, n: usize) -> Limbs {
    (0..n)
        .map(|i| {
            let at = b.binop_imm(BinOp::Add, addr, 8 * i as i64);
            b.load(at, LoadKind::I64)
        })
        .collect()
}

/// Stores the limbs `v` at `addr`.
pub(crate) fn store_limbs(b: &mut SsaBuilder, addr: ValueId, v: &[ValueId]) {
    for (i, &l) in v.iter().enumerate() {
        let at = b.binop_imm(BinOp::Add, addr, 8 * i as i64);
        b.store(at, l, StoreKind::I64);
    }
}

/// `v`, sign-extended from `i128`, in `n` limbs.
pub(crate) fn const_limbs(b: &mut SsaBuilder, v: i128, n: usize) -> Limbs {
    (0..n)
        .map(|i| match i {
            0 => b.imm(v as i64),
            1 => b.imm((v >> 64) as i64),
            _ => b.imm(if v < 0 { -1 } else { 0 }),
        })
        .collect()
}

/// The limbs of the constant `v` in `n` limbs, two's complement.
pub(crate) fn big_limbs(b: &mut SsaBuilder, v: &BigInt, n: usize) -> Limbs {
    v.twos(n).into_iter().map(|w| b.imm(w as i64)).collect()
}

/// `v` reduced to `(signed, bits)`: the limb holding the top bit is
/// extended from it, and the limbs above are its sign, or zero.
pub(crate) fn normalize_limbs(b: &mut SsaBuilder, v: &[ValueId], signed: bool, bits: u16) -> Limbs {
    let top = (usize::from(bits).max(1) - 1) / 64;
    if top + 1 >= v.len() && usize::from(bits) == 64 * v.len() {
        return v.to_vec();
    }
    let mut out = v.to_vec();
    out[top] = normalize_int(b, v[top], signed, bits - 64 * top as u16);
    let fill = match signed {
        true => b.binop_imm(BinOp::Shr, out[top], 63),
        false => b.imm(0),
    };
    for l in out.iter_mut().skip(top + 1) {
        *l = fill;
    }
    out
}

pub(crate) fn add_limbs(b: &mut SsaBuilder, a: &[ValueId], c: &[ValueId]) -> Limbs {
    let mut carry = None;
    let mut out = Vec::with_capacity(a.len());
    for (&x, &y) in a.iter().zip(c) {
        let s = b.binop(BinOp::Add, x, y);
        let c1 = b.binop(BinOp::Ult, s, x);
        let (s, c) = match carry {
            None => (s, c1),
            Some(cin) => {
                let s2 = b.binop(BinOp::Add, s, cin);
                let c2 = b.binop(BinOp::Ult, s2, s);
                (s2, b.binop(BinOp::Or, c1, c2))
            }
        };
        out.push(s);
        carry = Some(c);
    }
    out
}

pub(crate) fn sub_limbs(b: &mut SsaBuilder, a: &[ValueId], c: &[ValueId]) -> Limbs {
    let mut borrow = None;
    let mut out = Vec::with_capacity(a.len());
    for (&x, &y) in a.iter().zip(c) {
        let d = b.binop(BinOp::Sub, x, y);
        let b1 = b.binop(BinOp::Ult, x, y);
        let (d, bo) = match borrow {
            None => (d, b1),
            Some(bin) => {
                let b2 = b.binop(BinOp::Ult, d, bin);
                let d2 = b.binop(BinOp::Sub, d, bin);
                (d2, b.binop(BinOp::Or, b1, b2))
            }
        };
        out.push(d);
        borrow = Some(bo);
    }
    out
}

pub(crate) fn neg_limbs(b: &mut SsaBuilder, a: &[ValueId]) -> Limbs {
    let zero = const_limbs(b, 0, a.len());
    sub_limbs(b, &zero, a)
}

/// The limb-wise `op` of `a` and `c`.
pub(crate) fn bitwise_limbs(b: &mut SsaBuilder, op: BinOp, a: &[ValueId], c: &[ValueId]) -> Limbs {
    a.iter().zip(c).map(|(&x, &y)| b.binop(op, x, y)).collect()
}

/// `a * c` in as many limbs as `a`: the schoolbook product, each partial
/// product added in at its limb with the carry it raises.
pub(crate) fn mul_limbs(b: &mut SsaBuilder, a: &[ValueId], c: &[ValueId]) -> Limbs {
    let n = a.len();
    // `None` is a limb no partial product has reached: zero.
    let mut out: Vec<Option<ValueId>> = vec![None; n];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in c[..n - i].iter().enumerate() {
            let lo = b.binop(BinOp::Mul, x, y);
            if i + j + 1 < n {
                let hi = b.binop(BinOp::Mulhu, x, y);
                add_at(b, &mut out, i + j + 1, hi);
            }
            add_at(b, &mut out, i + j, lo);
        }
    }
    out.into_iter()
        .map(|l| l.unwrap_or_else(|| b.imm(0)))
        .collect()
}

/// Adds `v` to limb `k` of `out` and carries into the limbs above.
fn add_at(b: &mut SsaBuilder, out: &mut [Option<ValueId>], k: usize, v: ValueId) {
    let Some(cur) = out[k] else {
        out[k] = Some(v);
        return;
    };
    let s = b.binop(BinOp::Add, cur, v);
    out[k] = Some(s);
    let mut carry = b.binop(BinOp::Ult, s, v);
    for l in out.iter_mut().skip(k + 1) {
        let Some(cur) = *l else {
            *l = Some(carry);
            return;
        };
        let s = b.binop(BinOp::Add, cur, carry);
        *l = Some(s);
        carry = b.binop(BinOp::Ult, s, carry);
    }
}

/// The limb at `index` of the buffer at `buf`.
fn limb_at(b: &mut SsaBuilder, buf: ValueId, index: ValueId) -> ValueId {
    let off = b.binop_imm(BinOp::Shl, index, 3);
    let at = b.binop(BinOp::Add, buf, off);
    b.load(at, LoadKind::I64)
}

/// The limb shift `amt / 64`, at most `n`, and the bit shift `amt % 64`
/// with a mask that is zero when it is.
fn split_shift(b: &mut SsaBuilder, amt: ValueId, n: usize) -> (ValueId, ValueId, ValueId, ValueId) {
    let q_raw = b.binop_imm(BinOp::Shru, amt, 6);
    let big = b.binop_imm(BinOp::Ugt, q_raw, n as i64);
    let n_v = b.imm(n as i64);
    let q = select(b, big, n_v, q_raw);
    let r = b.binop_imm(BinOp::And, amt, 63);
    let r_nz = b.binop_imm(BinOp::Ne, r, 0);
    let keep = b.neg(r_nz);
    let sixty4 = b.imm(64);
    let inv = b.binop(BinOp::Sub, sixty4, r);
    (q, r, inv, keep)
}

/// `a << amt`: read through a buffer of `n + 1` zero limbs below `a`, a
/// limb shift and a bit shift that takes the bits out of the limb below.
pub(crate) fn shl_limbs(b: &mut SsaBuilder, a: &[ValueId], amt: ValueId) -> Limbs {
    let n = a.len();
    let buf_slot = b.alloc_synthetic_struct(8 * (2 * n as i64 + 1), 8);
    let buf = b.local_addr(buf_slot);
    let zero = const_limbs(b, 0, n + 1);
    store_limbs(b, buf, &zero);
    let upper = b.binop_imm(BinOp::Add, buf, 8 * (n as i64 + 1));
    store_limbs(b, upper, a);
    let (q, r, inv, keep) = split_shift(b, amt, n);
    (0..n)
        .map(|i| {
            let base = b.imm((n + 1 + i) as i64);
            let idx = b.binop(BinOp::Sub, base, q);
            let cur = limb_at(b, buf, idx);
            let idx_lo = b.binop_imm(BinOp::Sub, idx, 1);
            let low = limb_at(b, buf, idx_lo);
            let hi = b.binop(BinOp::Shl, cur, r);
            let carry = b.binop(BinOp::Shru, low, inv);
            let carry = b.binop(BinOp::And, carry, keep);
            b.binop(BinOp::Or, hi, carry)
        })
        .collect()
}

/// `a >> amt`, arithmetic when `signed`: read through a buffer of `n + 1`
/// limbs of the sign, or zero, above `a`.
pub(crate) fn shr_limbs(b: &mut SsaBuilder, a: &[ValueId], amt: ValueId, signed: bool) -> Limbs {
    let n = a.len();
    let buf_slot = b.alloc_synthetic_struct(8 * (2 * n as i64 + 1), 8);
    let buf = b.local_addr(buf_slot);
    store_limbs(b, buf, a);
    let fill = match signed {
        true => b.binop_imm(BinOp::Shr, a[n - 1], 63),
        false => b.imm(0),
    };
    let upper = b.binop_imm(BinOp::Add, buf, 8 * n as i64);
    store_limbs(b, upper, &vec![fill; n + 1]);
    let (q, r, inv, keep) = split_shift(b, amt, n);
    (0..n)
        .map(|i| {
            let idx = b.binop_imm(BinOp::Add, q, i as i64);
            let cur = limb_at(b, buf, idx);
            let idx_hi = b.binop_imm(BinOp::Add, idx, 1);
            let high = limb_at(b, buf, idx_hi);
            let lo = b.binop(BinOp::Shru, cur, r);
            let carry = b.binop(BinOp::Shl, high, inv);
            let carry = b.binop(BinOp::And, carry, keep);
            b.binop(BinOp::Or, lo, carry)
        })
        .collect()
}

pub(crate) fn cmp_limbs(
    b: &mut SsaBuilder,
    op: BinOp,
    a: &[ValueId],
    c: &[ValueId],
    signed: bool,
) -> ValueId {
    match op {
        BinOp::Eq | BinOp::Ne => {
            let mut diff = b.imm(0);
            for (&x, &y) in a.iter().zip(c) {
                let d = b.binop(BinOp::Xor, x, y);
                diff = b.binop(BinOp::Or, diff, d);
            }
            b.binop_imm(
                if op == BinOp::Eq {
                    BinOp::Eq
                } else {
                    BinOp::Ne
                },
                diff,
                0,
            )
        }
        BinOp::Lt | BinOp::Ult => {
            // From the least significant limb up: below at limb i when it
            // is below there, or equal there and below in the limbs under.
            let mut lt = b.imm(0);
            let n = a.len();
            for i in 0..n {
                let top = i + 1 == n && signed;
                let below = b.binop(if top { BinOp::Lt } else { BinOp::Ult }, a[i], c[i]);
                let eq = b.binop(BinOp::Eq, a[i], c[i]);
                let tie = b.binop(BinOp::And, eq, lt);
                lt = b.binop(BinOp::Or, below, tie);
            }
            lt
        }
        BinOp::Le | BinOp::Ule => {
            let gt = cmp_limbs(b, BinOp::Lt, c, a, signed);
            b.binop_imm(BinOp::Xor, gt, 1)
        }
        BinOp::Gt | BinOp::Ugt => cmp_limbs(b, BinOp::Lt, c, a, signed),
        BinOp::Ge | BinOp::Uge => {
            let lt = cmp_limbs(b, BinOp::Lt, a, c, signed);
            b.binop_imm(BinOp::Xor, lt, 1)
        }
        _ => b.imm(0),
    }
}

/// `a op c` on integers of `bits` bits, above 64, reduced to them, and
/// whether the exact result does not fit them. For `Shl`, `c[0]` is the
/// shift amount.
pub(crate) fn overflow_limbs(
    b: &mut SsaBuilder,
    op: HirOverflowOp,
    a: &[ValueId],
    c: &[ValueId],
    (signed, bits): (bool, u16),
) -> (Limbs, ValueId) {
    let raw = match op {
        HirOverflowOp::Add => add_limbs(b, a, c),
        HirOverflowOp::Sub => sub_limbs(b, a, c),
        HirOverflowOp::Mul => mul_limbs(b, a, c),
        HirOverflowOp::Shl => shl_limbs(b, a, c[0]),
    };
    let res = normalize_limbs(b, &raw, signed, bits);
    let width = 64 * a.len();
    // Below the limbs' width a sum or difference of in-range operands is
    // exact, so it overflows when reducing it changes it.
    let reduced = cmp_limbs(b, BinOp::Ne, &raw, &res, signed);
    let sign = |b: &mut SsaBuilder, v: ValueId| b.binop_imm(BinOp::Lt, v, 0);
    let (at, ct, rt) = (a[a.len() - 1], c[c.len() - 1], raw[raw.len() - 1]);
    let ov = match op {
        HirOverflowOp::Add | HirOverflowOp::Sub if usize::from(bits) < width => reduced,
        HirOverflowOp::Add if signed => {
            let xa = b.binop(BinOp::Xor, at, rt);
            let xc = b.binop(BinOp::Xor, ct, rt);
            let both = b.binop(BinOp::And, xa, xc);
            sign(b, both)
        }
        HirOverflowOp::Add => cmp_limbs(b, BinOp::Ult, &raw, a, false),
        HirOverflowOp::Sub if signed => {
            let x1 = b.binop(BinOp::Xor, at, ct);
            let x2 = b.binop(BinOp::Xor, at, rt);
            let both = b.binop(BinOp::And, x1, x2);
            sign(b, both)
        }
        HirOverflowOp::Sub => cmp_limbs(b, BinOp::Ult, a, c, false),
        HirOverflowOp::Mul => mul_overflows(b, a, c, signed, bits),
        HirOverflowOp::Shl => {
            let back = shr_limbs(b, &res, c[0], signed);
            cmp_limbs(b, BinOp::Ne, &back, a, signed)
        }
    };
    (res, ov)
}

/// Whether `a * c` does not fit `bits` bits: the unsigned product of the
/// magnitudes exceeds the limbs when dividing it back by one does not give
/// the other, else it is compared with the largest magnitude of the sign.
fn mul_overflows(
    b: &mut SsaBuilder,
    a: &[ValueId],
    c: &[ValueId],
    signed: bool,
    bits: u16,
) -> ValueId {
    let n = a.len();
    let magnitude = |b: &mut SsaBuilder, v: &[ValueId]| -> Limbs {
        if !signed {
            return v.to_vec();
        }
        let m = neg_limbs(b, v);
        let neg = b.binop_imm(BinOp::Lt, v[n - 1], 0);
        m.iter()
            .zip(v)
            .map(|(&t, &f)| select(b, neg, t, f))
            .collect()
    };
    let (ma, mc) = (magnitude(b, a), magnitude(b, c));
    let prod = mul_limbs(b, &ma, &mc);
    let zero = const_limbs(b, 0, n);
    let a_zero = cmp_limbs(b, BinOp::Eq, &ma, &zero, false);
    let mut den = ma.clone();
    den[0] = b.binop(BinOp::Add, ma[0], a_zero);
    let quot = udivmod_limbs(b, &prod, &den, false);
    let differs = cmp_limbs(b, BinOp::Ne, &quot, &mc, false);
    let wide = b.binop_imm(BinOp::Eq, a_zero, 0);
    let wide = b.binop(BinOp::And, wide, differs);
    // The largest magnitude: 2^bits - 1, or 2^(bits-1) - 1 plus one when
    // the product is negative.
    let ones = const_limbs(b, -1, n);
    let limit = match signed {
        false => normalize_limbs(b, &ones, false, bits),
        true => {
            let max = normalize_limbs(b, &ones, false, bits - 1);
            let xs = b.binop(BinOp::Xor, a[n - 1], c[n - 1]);
            let neg = b.binop_imm(BinOp::Lt, xs, 0);
            let mut inc = zero.clone();
            inc[0] = neg;
            add_limbs(b, &max, &inc)
        }
    };
    let over = cmp_limbs(b, BinOp::Ugt, &prod, &limit, false);
    b.binop(BinOp::Or, wide, over)
}

/// `t` when `cond` is nonzero, else `f`.
fn select(b: &mut SsaBuilder, cond: ValueId, t: ValueId, f: ValueId) -> ValueId {
    let mask = b.neg(cond);
    let x = b.binop(BinOp::Xor, t, f);
    let m = b.binop(BinOp::And, x, mask);
    b.binop(BinOp::Xor, f, m)
}

/// Address of a NUL-terminated decimal string in this frame for a panic.
/// The high limb is already extended from the integer's actual width.
pub(super) fn decimal_string(b: &mut SsaBuilder, value: &[ValueId], signed: bool) -> ValueId {
    let n = value.len() as i64;
    let tmp = b.alloc_synthetic_struct(8 * n, 8);
    let magnitude = b.local_addr(tmp);
    let zero = b.imm(0);
    let negative = if signed {
        let neg = b.binop_imm(BinOp::Lt, value[value.len() - 1], 0);
        let mut abs = neg_limbs(b, value);
        for (word, &orig) in abs.iter_mut().zip(value) {
            *word = select(b, neg, *word, orig);
        }
        store_limbs(b, magnitude, &abs);
        neg
    } else {
        store_limbs(b, magnitude, value);
        zero
    };

    // At most twenty digits per limb, plus a possible sign and the NUL.
    let buf = b.alloc_synthetic_struct(20 * n + 2, 1);
    let start = b.local_addr(buf);
    let end = b.binop_imm(BinOp::Add, start, 20 * n + 1);
    b.store(end, zero, StoreKind::I8);
    let cursor = b.alloc_synthetic_local();
    b.store_local(cursor, end, StoreKind::I64);
    let offset = b.alloc_synthetic_local();
    let carry = b.alloc_synthetic_local();
    let more = b.alloc_synthetic_local();
    let (digit, word, emit, done) = (b.new_block(), b.new_block(), b.new_block(), b.new_block());
    b.jmp(digit);
    b.switch_to(digit);
    let bytes = b.imm(8 * n);
    b.store_local(offset, bytes, StoreKind::I64);
    b.store_local(carry, zero, StoreKind::I64);
    b.store_local(more, zero, StoreKind::I64);
    b.jmp(word);

    // Divide in place by ten, highest 32-bit word first. The remainder
    // carried into each step is at most nine, so the dividend fits in u64.
    b.switch_to(word);
    let i = b.load_local(offset, LoadKind::I64);
    let i = b.binop_imm(BinOp::Sub, i, 4);
    let ptr = b.binop(BinOp::Add, magnitude, i);
    let lo = b.load(ptr, LoadKind::U32);
    let rem = b.load_local(carry, LoadKind::I64);
    let hi = b.binop_imm(BinOp::Shl, rem, 32);
    let x = b.binop(BinOp::Or, hi, lo);
    let q = b.binop_imm(BinOp::Divu, x, 10);
    let r = b.binop_imm(BinOp::Modu, x, 10);
    b.store(ptr, q, StoreKind::I32);
    let any = b.load_local(more, LoadKind::I64);
    let any = b.binop(BinOp::Or, any, q);
    b.store_local(more, any, StoreKind::I64);
    b.store_local(carry, r, StoreKind::I64);
    b.store_local(offset, i, StoreKind::I64);
    b.branch_nonzero(i, word, emit);

    b.switch_to(emit);
    let p = b.load_local(cursor, LoadKind::I64);
    let p = b.binop_imm(BinOp::Sub, p, 1);
    let ascii = b.binop_imm(BinOp::Add, r, i64::from(b'0'));
    b.store(p, ascii, StoreKind::I8);
    b.store_local(cursor, p, StoreKind::I64);
    b.branch_nonzero(any, digit, done);
    b.switch_to(done);
    if signed {
        let sign = b.binop_imm(BinOp::Sub, p, 1);
        let dash = b.imm(i64::from(b'-'));
        b.store(sign, dash, StoreKind::I8);
        b.binop(BinOp::Sub, p, negative)
    } else {
        p
    }
}

/// Unsigned division or remainder of `num` by `den` by restoring binary
/// long division over all the bits of the limbs.
pub(crate) fn udivmod_limbs(
    b: &mut SsaBuilder,
    num: &[ValueId],
    den: &[ValueId],
    want_rem: bool,
) -> Limbs {
    let n = num.len();
    let size = 8 * n as i64;
    let q_slot = b.alloc_synthetic_struct(size, 8);
    let r_slot = b.alloc_synthetic_struct(size, 8);
    let n_slot = b.alloc_synthetic_struct(size, 8);
    let i_slot = b.alloc_synthetic_local();

    let q_addr = b.local_addr(q_slot);
    let r_addr = b.local_addr(r_slot);
    let n_addr = b.local_addr(n_slot);
    let zero = const_limbs(b, 0, n);
    store_limbs(b, q_addr, &zero);
    store_limbs(b, r_addr, &zero);
    store_limbs(b, n_addr, num);
    let width = b.imm(64 * n as i64);
    b.store_local(i_slot, width, StoreKind::I64);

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
    let one = b.imm(1);
    let n_cur = load_limbs(b, n_addr, n);
    let top_bit = b.binop_imm(BinOp::Shru, n_cur[n - 1], 63);
    let n_next = shl1_limbs(b, &n_cur);
    store_limbs(b, n_addr, &n_next);

    let r_cur = load_limbs(b, r_addr, n);
    let mut r_new = shl1_limbs(b, &r_cur);
    r_new[0] = b.binop(BinOp::Or, r_new[0], top_bit);
    store_limbs(b, r_addr, &r_new);

    let q_cur = load_limbs(b, q_addr, n);
    let q_sh = shl1_limbs(b, &q_cur);
    store_limbs(b, q_addr, &q_sh);

    let ge = cmp_limbs(b, BinOp::Uge, &r_new, den, false);
    b.branch_nonzero(ge, bb_sub, bb_next);

    b.switch_to(bb_sub);
    let r_sub = sub_limbs(b, &r_new, den);
    store_limbs(b, r_addr, &r_sub);
    let q_set = b.binop(BinOp::Or, q_sh[0], one);
    b.store(q_addr, q_set, StoreKind::I64);
    b.jmp(bb_next);

    b.switch_to(bb_next);
    let i_dec = b.binop_imm(BinOp::Sub, i_val, 1);
    b.store_local(i_slot, i_dec, StoreKind::I64);
    b.jmp(bb_head);

    b.switch_to(bb_done);
    load_limbs(b, if want_rem { r_addr } else { q_addr }, n)
}

/// `a << 1`.
fn shl1_limbs(b: &mut SsaBuilder, a: &[ValueId]) -> Limbs {
    (0..a.len())
        .map(|i| {
            let hi = b.binop_imm(BinOp::Shl, a[i], 1);
            match i {
                0 => hi,
                _ => {
                    let carry = b.binop_imm(BinOp::Shru, a[i - 1], 63);
                    b.binop(BinOp::Or, hi, carry)
                }
            }
        })
        .collect()
}

pub(crate) fn sdivmod_limbs(
    b: &mut SsaBuilder,
    num: &[ValueId],
    den: &[ValueId],
    want_rem: bool,
) -> Limbs {
    let n = num.len();
    let size = 8 * n as i64;
    let n_neg = b.binop_imm(BinOp::Lt, num[n - 1], 0);
    let d_neg = b.binop_imm(BinOp::Lt, den[n - 1], 0);
    let an_slot = b.alloc_synthetic_struct(size, 8);
    let ad_slot = b.alloc_synthetic_struct(size, 8);
    let an_addr = b.local_addr(an_slot);
    let ad_addr = b.local_addr(ad_slot);
    store_limbs(b, an_addr, num);
    store_limbs(b, ad_addr, den);

    let bb_nn = b.new_block();
    let bb_n1 = b.new_block();
    b.branch_nonzero(n_neg, bb_nn, bb_n1);
    b.switch_to(bb_nn);
    let nn = neg_limbs(b, num);
    store_limbs(b, an_addr, &nn);
    b.jmp(bb_n1);

    b.switch_to(bb_n1);
    let bb_dn = b.new_block();
    let bb_d1 = b.new_block();
    b.branch_nonzero(d_neg, bb_dn, bb_d1);
    b.switch_to(bb_dn);
    let dn = neg_limbs(b, den);
    store_limbs(b, ad_addr, &dn);
    b.jmp(bb_d1);

    b.switch_to(bb_d1);
    let an = load_limbs(b, an_addr, n);
    let ad = load_limbs(b, ad_addr, n);
    let ures = udivmod_limbs(b, &an, &ad, want_rem);
    let res_slot = b.alloc_synthetic_struct(size, 8);
    let res_addr = b.local_addr(res_slot);
    store_limbs(b, res_addr, &ures);

    let neg_res = if want_rem {
        n_neg
    } else {
        b.binop(BinOp::Xor, n_neg, d_neg)
    };
    let bb_nr = b.new_block();
    let bb_done = b.new_block();
    b.branch_nonzero(neg_res, bb_nr, bb_done);
    b.switch_to(bb_nr);
    let rn = neg_limbs(b, &ures);
    store_limbs(b, res_addr, &rn);
    b.jmp(bb_done);

    b.switch_to(bb_done);
    load_limbs(b, res_addr, n)
}

/// The count of leading zero bits of the `64 * a.len()`-bit `a`.
pub(crate) fn clz_limbs(b: &mut SsaBuilder, a: &[ValueId]) -> ValueId {
    let n = a.len();
    let mut res = b.imm(64 * n as i64);
    for (i, &l) in a.iter().enumerate() {
        let c = b.bit_count(BitCountOp::Clz, l, 8);
        let cand = b.binop_imm(BinOp::Add, c, 64 * (n - 1 - i) as i64);
        let nz = b.binop_imm(BinOp::Ne, l, 0);
        res = select(b, nz, cand, res);
    }
    res
}

/// The `f64` nearest the integer `a`, ties to even, or, when `to_f32`, the
/// nearest `f32` widened to `f64`; infinite past the largest finite value.
pub(crate) fn limbs_to_float(
    b: &mut SsaBuilder,
    a: &[ValueId],
    signed: bool,
    to_f32: bool,
) -> ValueId {
    let n = a.len();
    let neg = match signed {
        true => b.binop_imm(BinOp::Lt, a[n - 1], 0),
        false => b.imm(0),
    };
    let na = neg_limbs(b, a);
    let mag: Limbs = (na.iter().zip(a))
        .map(|(&x, &y)| select(b, neg, x, y))
        .collect();
    // The top 64 bits, the bits below them folded into the lowest as a
    // sticky bit, convert with one rounding; scaling by 2^sh is exact.
    let lz = clz_limbs(b, &mag);
    let below = b.binop_imm(BinOp::Sub, lz, 64 * n as i64 - 64);
    let zero = b.imm(0);
    let neg_below = b.binop(BinOp::Sub, zero, below);
    let pos = b.binop_imm(BinOp::Gt, neg_below, 0);
    let sh = select(b, pos, neg_below, zero);
    let top = shr_limbs(b, &mag, sh, false);
    let back = shl_limbs(b, &top, sh);
    let sticky = cmp_limbs(b, BinOp::Ne, &back, &mag, false);
    let m = b.binop(BinOp::Or, top[0], sticky);
    let f = match to_f32 {
        true => {
            let f = b.fp_cast_to_f32(FpCastKind::UIntToFp, m);
            b.fp_widen_to_f64(f)
        }
        false => b.fp_cast(FpCastKind::UIntToFp, m),
    };
    let exp = b.binop_imm(BinOp::Add, sh, 1023);
    let exp = b.binop_imm(BinOp::Shl, exp, 52);
    let inf = b.imm(0x7ff0_0000_0000_0000);
    let huge = b.binop_imm(BinOp::Gt, sh, 1023);
    let scale = select(b, huge, inf, exp);
    let scale = b.fp_cast(FpCastKind::BitsFp, scale);
    let f = b.binop(BinOp::Fmul, f, scale);
    let bits = b.fp_cast(FpCastKind::FpBits, f);
    let sign = b.binop_imm(BinOp::Shl, neg, 63);
    let bits = b.binop(BinOp::Xor, bits, sign);
    b.fp_cast(FpCastKind::BitsFp, bits)
}

/// The finite `f64` `fv` truncated toward zero, in `n` limbs.
pub(crate) fn float_to_limbs(b: &mut SsaBuilder, fv: ValueId, n: usize) -> Limbs {
    let bits = b.fp_cast(FpCastKind::FpBits, fv);
    let field = b.binop_imm(BinOp::Shru, bits, 52);
    let field = b.binop_imm(BinOp::And, field, 0x7ff);
    let frac = b.binop_imm(BinOp::And, bits, (1 << 52) - 1);
    let mant = b.binop_imm(BinOp::Or, frac, 1 << 52);
    // `fv` is `mant * 2^e`.
    let e = b.binop_imm(BinOp::Sub, field, 1075);
    let small = b.binop_imm(BinOp::Lt, e, 0);
    let zero = b.imm(0);
    let right = b.binop(BinOp::Sub, zero, e);
    let right = select(b, small, right, zero);
    let gone = b.binop_imm(BinOp::Gt, right, 63);
    let amt = select(b, gone, zero, right);
    let low = b.binop(BinOp::Shru, mant, amt);
    let low = select(b, gone, zero, low);
    let left = select(b, small, zero, e);
    let mut base = const_limbs(b, 0, n);
    base[0] = mant;
    let wide = shl_limbs(b, &base, left);
    let mag: Limbs = (wide.iter().enumerate())
        .map(|(i, &w)| match i {
            0 => select(b, small, low, w),
            _ => select(b, small, zero, w),
        })
        .collect();
    let neg = b.binop_imm(BinOp::Lt, bits, 0);
    let nm = neg_limbs(b, &mag);
    (nm.iter().zip(&mag))
        .map(|(&x, &y)| select(b, neg, x, y))
        .collect()
}
