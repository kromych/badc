//! The value semantics of the operations that only x86 has.

use super::{
    Addend, Cvt, FOp, FloatEnv, RoundTo, Sem, ShaStep, TestFlag, flane, gmul, is_nan, lane, mask,
    set_flane, set_lane,
};

type V16 = [u8; 16];

/// The integer and bitwise operations and the moves of elements, over 16
/// bytes; `None` for another semantics.
pub(super) fn eval(sem: Sem, a: &V16, b: &V16, imm: u8) -> Option<V16> {
    let mut o = [0u8; 16];
    match sem {
        Sem::ShufPs => {
            for i in 0..4 {
                let src = if i < 2 { a } else { b };
                let from = usize::from(imm >> (2 * i) & 3);
                set_lane(&mut o, 4, i, lane(src, 4, from));
            }
        }
        Sem::DupPair(w, high) => {
            for i in 0..16 / usize::from(w) {
                set_lane(&mut o, w, i, lane(a, w, i & !1 | usize::from(high)));
            }
        }
        Sem::PermilImm => {
            for i in 0..2 {
                set_lane(&mut o, 8, i, lane(a, 8, usize::from(imm >> i & 1)));
            }
        }
        Sem::Broadcast(w) => {
            for i in 0..16 / usize::from(w) {
                set_lane(&mut o, w, i, lane(a, w, 0));
            }
        }
        Sem::Low(w) => set_lane(&mut o, w, 0, lane(a, w, 0)),
        Sem::Sha(step) => o = sha(step, a, b, imm),
        Sem::GfMul => {
            for i in 0..16 {
                o[i] = gmul(a[i], b[i]);
            }
        }
        Sem::GfAffine(inverse) => {
            for i in 0..16 {
                let x = if inverse { gf_inverse(a[i]) } else { a[i] };
                let matrix = lane(b, 8, i / 8);
                // Row 0 of the matrix is its last byte.
                let bit = |k: u32| (matrix >> (8 * (7 - k)) & u64::from(x)).count_ones() & 1;
                o[i] = (0..8).fold(imm, |y, k| y ^ (bit(k) as u8) << k);
            }
        }
        _ => return None,
    }
    Some(o)
}

/// The inverse in GF(2^8) modulo x^8 + x^4 + x^3 + x + 1, zero for zero.
fn gf_inverse(x: u8) -> u8 {
    // x^254
    let mut product = 1;
    let mut power = x;
    for _ in 1..8 {
        power = gmul(power, power);
        product = gmul(product, power);
    }
    product
}

/// The SHA instructions of the SDM, over the first and the second operand.
fn sha(step: ShaStep, a: &V16, b: &V16, imm: u8) -> V16 {
    let word = |v: &V16, i: usize| lane(v, 4, i) as u32;
    let vector = |w: [u32; 4]| {
        let mut o = [0u8; 16];
        (0..4).for_each(|i| set_lane(&mut o, 4, i, u64::from(w[i])));
        o
    };
    match step {
        // The words of SHA-1 count from the high end.
        ShaStep::Sha1Msg1 => {
            let w = [3, 2, 1, 0].map(|i| word(a, i));
            let next = [word(b, 3), word(b, 2)];
            vector([next[1] ^ w[3], next[0] ^ w[2], w[3] ^ w[1], w[2] ^ w[0]])
        }
        ShaStep::Sha1Msg2 => {
            let w16 = (word(a, 3) ^ word(b, 2)).rotate_left(1);
            let w17 = (word(a, 2) ^ word(b, 1)).rotate_left(1);
            let w18 = (word(a, 1) ^ word(b, 0)).rotate_left(1);
            let w19 = (word(a, 0) ^ w16).rotate_left(1);
            vector([w19, w18, w17, w16])
        }
        ShaStep::Sha1NextE => {
            let e = word(b, 3).wrapping_add(word(a, 3).rotate_left(30));
            vector([word(b, 0), word(b, 1), word(b, 2), e])
        }
        ShaStep::Sha1Rounds => {
            const K: [u32; 4] = [0x5a82_7999, 0x6ed9_eba1, 0x8f1b_bcdc, 0xca62_c1d6];
            let [mut s0, mut s1, mut s2, mut s3] = [3, 2, 1, 0].map(|i| word(a, i));
            let mut e = 0u32;
            for i in 0..4 {
                let f = match imm & 3 {
                    0 => s1 & s2 ^ !s1 & s3,
                    2 => s1 & s2 ^ s1 & s3 ^ s2 & s3,
                    _ => s1 ^ s2 ^ s3,
                };
                let next = (f.wrapping_add(s0.rotate_left(5)))
                    .wrapping_add(word(b, 3 - i))
                    .wrapping_add(e)
                    .wrapping_add(K[usize::from(imm & 3)]);
                (s0, s1, s2, s3, e) = (next, s0, s1.rotate_left(30), s2, s3);
            }
            vector([s3, s2, s1, s0])
        }
        ShaStep::Sha256Msg1 => {
            let sigma = |x: u32| x.rotate_right(7) ^ x.rotate_right(18) ^ x >> 3;
            let after = |i: usize| if i < 3 { word(a, i + 1) } else { word(b, 0) };
            vector([0, 1, 2, 3].map(|i| word(a, i).wrapping_add(sigma(after(i)))))
        }
        ShaStep::Sha256Msg2 => {
            let sigma = |x: u32| x.rotate_right(17) ^ x.rotate_right(19) ^ x >> 10;
            let w16 = word(a, 0).wrapping_add(sigma(word(b, 2)));
            let w17 = word(a, 1).wrapping_add(sigma(word(b, 3)));
            let w18 = word(a, 2).wrapping_add(sigma(w16));
            let w19 = word(a, 3).wrapping_add(sigma(w17));
            vector([w16, w17, w18, w19])
        }
    }
}

/// `Form::Flag`: the condition over the first `n` bytes of two vectors.
pub fn eval_flag(sem: Sem, a: &[u8; 64], b: &[u8; 64], n: usize) -> bool {
    let Sem::Test(flag, w) = sem else {
        return false;
    };
    // `vtestps` and `vtestpd` look at the signs of the lanes only.
    let bits = |k: usize| match usize::from(w) {
        0 => 0xff,
        w if k % w == w - 1 => 0x80,
        _ => 0,
    };
    let all = |f: fn(u8, u8) -> u8| (0..n).all(|k| f(a[k], b[k]) & bits(k) == 0);
    let (zero, carry) = (all(|a, b| a & b), all(|a, b| !a & b));
    match flag {
        TestFlag::Zero => zero,
        TestFlag::Carry => carry,
        TestFlag::Neither => !zero && !carry,
    }
}

/// `Form::MoveMask` of lanes of `w` bytes over the first `n` bytes.
pub fn eval_sign_bits(a: &[u8; 64], w: u8, n: usize) -> u64 {
    let w = usize::from(w);
    (0..n / w).fold(0, |m, i| m | u64::from(a[i * w + w - 1] >> 7) << i)
}

/// The operations on floating-point numbers, over 16 bytes; `None` for
/// another semantics.
pub(super) fn eval_float(env: &mut impl FloatEnv, sem: Sem, a: &V16, b: &V16) -> Option<V16> {
    let mut o = *a;
    match sem {
        Sem::AddSub(w) => {
            for i in 0..16 / usize::from(w) {
                let op = if i % 2 == 0 { FOp::Sub } else { FOp::Add };
                let x = env.arith(op, flane(a, w, i), flane(b, w, i), w == 4);
                set_flane(&mut o, w, i, x);
            }
        }
        Sem::Approx { root, scalar } => {
            for i in 0..if scalar { 1 } else { 4 } {
                set_lane(
                    &mut o,
                    4,
                    i,
                    u64::from(estimate(lane(a, 4, i) as u32, root)),
                );
            }
        }
        Sem::ConvertLow(Cvt::DoubleToSingle) => {
            let x = env.to_single(flane(b, 8, 0));
            set_flane(&mut o, 4, 0, x);
        }
        Sem::ConvertLow(_) => {
            let x = env.widen(flane(b, 4, 0));
            set_flane(&mut o, 8, 0, x);
        }
        _ => return None,
    }
    Some(o)
}

/// [`Sem::FloatFmaLow`]: `a * b` and `c` in lane 0, the others `a`'s.
pub(super) fn eval_fma_low(
    env: &mut impl FloatEnv,
    (w, negate, addend): (u8, bool, Addend),
    (a, b, c): (&V16, &V16, &V16),
) -> V16 {
    let flip = |x: u64, neg: bool| match neg && !is_nan(x) {
        true => x ^ 1 << 63,
        false => x,
    };
    let x = flip(flane(a, w, 0), negate);
    let z = flip(flane(c, w, 0), addend == Addend::Minus);
    let mut o = *a;
    let r = env.fma(x, flane(b, w, 0), z, w == 4);
    set_flane(&mut o, w, 0, r);
    o
}

/// `Form::FromInt`: `n` converted into lane 0 of `a`.
pub fn eval_from_int(env: &mut impl FloatEnv, sem: Sem, a: &V16, n: i64) -> V16 {
    let mut o = *a;
    if let Sem::FromInt(w) = sem {
        let x = env.integer_to_float(n, w == 4);
        set_flane(&mut o, w, 0, x);
    }
    o
}

/// An operation whose result has lanes of another width than its source: lane
/// `i` of the `n` bytes of the result, or of twice as many bytes of a source
/// that the result halves, comes from lane `i`. `None` for another semantics.
pub fn eval_resized(
    env: &mut impl FloatEnv,
    sem: Sem,
    a: &[u8; 64],
    imm: u8,
    n: usize,
) -> Option<[u8; 64]> {
    let mut o = [0u8; 64];
    let get = |w: usize, i: usize| {
        let mut x = [0u8; 8];
        x[..w].copy_from_slice(&a[i * w..i * w + w]);
        u64::from_le_bytes(x)
    };
    let mut put = |w: usize, i: usize, x: u64| {
        o[i * w..i * w + w].copy_from_slice(&x.to_le_bytes()[..w]);
    };
    let single = |i: usize| f64::from(f32::from_bits(get(4, i) as u32)).to_bits();
    match sem {
        Sem::Extend(from, to, signed, false) => {
            let (from, to) = (usize::from(from), usize::from(to));
            let unused = 64 - 8 * from as u32;
            for i in 0..n / to {
                let x = get(from, i);
                let x = if signed {
                    ((x << unused) as i64 >> unused) as u64
                } else {
                    x
                };
                put(to, i, x & mask(to as u8));
            }
        }
        Sem::Broadcast(w) => {
            let w = usize::from(w);
            (0..n / w).for_each(|i| put(w, i, get(w, 0)));
        }
        Sem::Convert(Cvt::IntToDouble) => {
            for i in 0..n / 8 {
                let x = env.integer_to_float(i64::from(get(4, i) as u32 as i32), false);
                put(8, i, x);
            }
        }
        Sem::Convert(Cvt::SingleToDouble) => {
            (0..n / 8).for_each(|i| put(8, i, env.widen(single(i))));
        }
        Sem::Convert(Cvt::DoubleToSingle) => {
            for i in 0..n / 8 {
                let x = env.to_single(get(8, i));
                put(4, i, u64::from((f64::from_bits(x) as f32).to_bits()));
            }
        }
        Sem::Convert(Cvt::DoubleToInt { truncate }) => {
            for i in 0..n / 8 {
                let x = env.to_int(get(8, i), truncate, 32, true);
                put(4, i, x as u64 & mask(4));
            }
        }
        Sem::Convert(Cvt::HalfToSingle) => {
            for i in 0..n / 4 {
                put(4, i, u64::from(half_to_single(env, get(2, i) as u16)));
            }
        }
        Sem::Convert(Cvt::SingleToHalf) => {
            let to = match (imm & 4, imm & 3) {
                (4, _) => RoundTo::Current,
                (_, 0) => RoundTo::NearestEven,
                (_, 1) => RoundTo::Down,
                (_, 2) => RoundTo::Up,
                _ => RoundTo::Zero,
            };
            for i in 0..n / 4 {
                put(2, i, u64::from(single_to_half(env, get(4, i) as u32, to)));
            }
        }
        _ => return None,
    }
    Some(o)
}

/// The `float` with the bits `x` inverted, or its square root when `root`. The
/// instructions raise no exception; the SDM bounds the relative error of
/// theirs by 1.5 * 2^-12, and takes subnormal numbers for zeros.
fn estimate(x: u32, root: bool) -> u32 {
    const INF: u32 = 0x7f80_0000;
    let (sign, x) = (x & 1 << 31, x & !(1 << 31));
    match x {
        _ if x > INF => sign | x | 1 << 22,
        0..0x80_0000 => sign | INF,
        // The square root of a negative number is the indefinite NaN.
        _ if root && sign != 0 => 0xffc0_0000,
        INF => sign,
        _ if !root => {
            let r = (1.0 / f32::from_bits(x)).to_bits();
            sign | if r < 0x80_0000 { 0 } else { r }
        }
        _ => {
            // x = m * 2^e for an even e, so its root is sqrt(m) * 2^(e / 2).
            let (m, e) = (x & 0x7f_ffff | 1 << 23, (x >> 23) as i32 - 150);
            let m = u128::from(m) << (e & 1);
            let inverse = ((1u128 << 110) / m).isqrt();
            let scale = f64::from_bits(((1023 - 55 - (e >> 1)) as u64) << 52);
            (inverse as f64 * scale) as f32
        }
        .to_bits(),
    }
}

/// Every half-precision number is a single-precision one.
fn half_to_single(env: &mut impl FloatEnv, h: u16) -> u32 {
    let sign = u32::from(h >> 15) << 31;
    let (exp, frac) = (u32::from(h >> 10 & 0x1f), u32::from(h & 0x3ff));
    match (exp, frac) {
        (0x1f, 0) => sign | 0x7f80_0000,
        (0x1f, _) => {
            let nan = f32::from_bits(sign | 0x7f80_0000 | frac << 13);
            // Quiet, and invalid for a signaling one.
            env.widen(wide_nan(nan.to_bits()));
            nan.to_bits() | 1 << 22
        }
        (0, _) => sign | (frac as f32 / (1 << 24) as f32).to_bits(),
        _ => sign | (exp + 112) << 23 | frac << 13,
    }
}

/// The `double` with the payload of a `float` NaN.
fn wide_nan(x: u32) -> u64 {
    u64::from(x >> 31) << 63 | 0x7ff0 << 48 | u64::from(x & 0x7f_ffff) << 29
}

/// The finite or infinite `double`, or the NaN, that the bits `x` are as a
/// `float`, rounded to half precision.
fn single_to_half(env: &mut impl FloatEnv, x: u32, to: RoundTo) -> u16 {
    let sign = (x >> 16) as u16 & 0x8000;
    let magnitude = x & !(1 << 31);
    if magnitude > 0x7f80_0000 {
        env.widen(wide_nan(x));
        return sign | 0x7e00 | (x >> 13) as u16 & 0x3ff;
    }
    if magnitude == 0x7f80_0000 || magnitude == 0 {
        return sign | (magnitude >> 13) as u16 & 0x7c00;
    }
    let power = |e: i32| f64::from_bits(((1023 + e) as u64) << 52);
    let v = f64::from(f32::from_bits(x));
    let own = (magnitude >> 23) as i32 - 127;
    // A number that is too large rounds as one just below the first such.
    let (exp, scaled) = match own {
        16.. => (15, if v < 0.0 { -2047.75 } else { 2047.75 }),
        _ => (own.max(-14), v * power(10 - own.max(-14))),
    };
    let mut round = |x: f64| f64::from_bits(env.round_to_integral(x.to_bits(), to, true));
    let rounded = round(scaled);
    let n = (if rounded < 0.0 { -rounded } else { rounded }) as u32;
    // Tiny is what is below the least normal number with a rounding that has
    // no least exponent.
    let is_tiny = own < -14 && rounded != scaled && {
        let r = round(v * power(10 - own.max(-125)));
        own < -15 || r.max(-r) < 2048.0
    };
    let over = own > 15 || exp == 15 && n == 2048;
    if over || is_tiny {
        let factor = if over { f64::MAX } else { f64::MIN_POSITIVE };
        env.arith(FOp::Mul, factor.to_bits(), factor.to_bits(), false);
    }
    // A carry out of the significand goes to the exponent.
    sign | ((((exp + 14) as u32) << 10) + n) as u16
}
