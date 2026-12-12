//! Arbitrary-precision integers: Zig's `comptime_int` values outside the
//! i128 range and the exact intermediates of `softfloat`. Sign and
//! magnitude, the magnitude in 64-bit limbs, least significant first, with
//! no zero limb at the top.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BigInt {
    neg: bool,
    mag: Vec<u64>,
}

fn trim(mut mag: Vec<u64>) -> Vec<u64> {
    while mag.last() == Some(&0) {
        mag.pop();
    }
    mag
}

fn cmp_mag(a: &[u64], b: &[u64]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (a, b) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = 0u128;
    for (i, &x) in a.iter().enumerate() {
        let s = u128::from(x) + u128::from(b.get(i).copied().unwrap_or(0)) + carry;
        out.push(s as u64);
        carry = s >> 64;
    }
    out.push(carry as u64);
    trim(out)
}

/// `a - b` for `a >= b`.
fn sub_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = false;
    for (i, &x) in a.iter().enumerate() {
        let (d, o1) = x.overflowing_sub(b.get(i).copied().unwrap_or(0));
        let (d, o2) = d.overflowing_sub(u64::from(borrow));
        out.push(d);
        borrow = o1 || o2;
    }
    trim(out)
}

/// `v << s` for `s < 64`, one limb longer than `v`.
fn shl_bits(v: &[u64], s: u32) -> Vec<u64> {
    let mut out = Vec::with_capacity(v.len() + 1);
    let mut carry = 0u64;
    for &x in v {
        out.push(x << s | carry);
        carry = if s == 0 { 0 } else { x >> (64 - s) };
    }
    out.push(carry);
    out
}

/// `v >> s` for `s < 64`.
fn shr_bits(v: &[u64], s: u32) -> Vec<u64> {
    (0..v.len())
        .map(|i| {
            let hi = v.get(i + 1).copied().unwrap_or(0);
            if s == 0 {
                v[i]
            } else {
                v[i] >> s | hi << (64 - s)
            }
        })
        .collect()
}

/// Quotient and remainder of magnitudes, `b` non-zero: Knuth's algorithm D.
fn divrem_mag(a: &[u64], b: &[u64]) -> (Vec<u64>, Vec<u64>) {
    if cmp_mag(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    if let [d] = *b {
        let d = u128::from(d);
        let mut q = vec![0u64; a.len()];
        let mut r = 0u128;
        for i in (0..a.len()).rev() {
            let cur = r << 64 | u128::from(a[i]);
            q[i] = (cur / d) as u64;
            r = cur % d;
        }
        return (trim(q), trim(vec![r as u64]));
    }
    let s = b[b.len() - 1].leading_zeros();
    let mut v = shl_bits(b, s);
    v.pop();
    let mut u = shl_bits(a, s);
    let n = v.len();
    let m = u.len() - n;
    let (vtop, vnext) = (u128::from(v[n - 1]), u128::from(v[n - 2]));
    let mut q = vec![0u64; m];
    for j in (0..m).rev() {
        let num = u128::from(u[j + n]) << 64 | u128::from(u[j + n - 1]);
        let (mut qhat, mut rhat) = if u128::from(u[j + n]) >= vtop {
            let qh = u128::from(u64::MAX);
            (qh, num - qh * vtop)
        } else {
            (num / vtop, num % vtop)
        };
        while rhat <= u128::from(u64::MAX) && qhat * vnext > (rhat << 64 | u128::from(u[j + n - 2]))
        {
            qhat -= 1;
            rhat += vtop;
        }
        let (mut borrow, mut carry) = (0i128, 0u128);
        for i in 0..n {
            let p = qhat * u128::from(v[i]) + carry;
            carry = p >> 64;
            let t = i128::from(u[i + j]) - borrow - i128::from(p as u64);
            u[i + j] = t as u64;
            borrow = i128::from(t < 0);
        }
        let t = i128::from(u[j + n]) - borrow - carry as i128;
        u[j + n] = t as u64;
        if t < 0 {
            qhat -= 1;
            let mut c = 0u128;
            for i in 0..n {
                let sum = u128::from(u[i + j]) + u128::from(v[i]) + c;
                u[i + j] = sum as u64;
                c = sum >> 64;
            }
            u[j + n] = u[j + n].wrapping_add(c as u64);
        }
        q[j] = qhat as u64;
    }
    (trim(q), trim(shr_bits(&u[..n], s)))
}

impl BigInt {
    fn new(neg: bool, mag: Vec<u64>) -> Self {
        let mag = trim(mag);
        let neg = neg && !mag.is_empty();
        Self { neg, mag }
    }

    pub fn from_i128(v: i128) -> Self {
        let m = v.unsigned_abs();
        Self::new(v < 0, vec![m as u64, (m >> 64) as u64])
    }

    pub fn from_u128(v: u128) -> Self {
        Self::new(false, vec![v as u64, (v >> 64) as u64])
    }

    /// The non-negative value whose 64-bit limbs, least significant first,
    /// are `limbs`.
    pub fn from_limbs(limbs: &[u64]) -> Self {
        Self::new(false, limbs.to_vec())
    }

    pub fn is_neg(&self) -> bool {
        self.neg
    }

    fn low_mag(&self) -> u128 {
        let limb = |i: usize| u128::from(self.mag.get(i).copied().unwrap_or(0));
        limb(0) | limb(1) << 64
    }

    pub fn to_i128(&self) -> Option<i128> {
        if self.mag.len() > 2 {
            return None;
        }
        let m = self.low_mag();
        if self.neg {
            (m <= 1 << 127).then(|| (m as i128).wrapping_neg())
        } else {
            i128::try_from(m).ok()
        }
    }

    /// The value modulo 2^128 as two's complement bits.
    pub fn low_u128(&self) -> u128 {
        let m = self.low_mag();
        if self.neg { m.wrapping_neg() } else { m }
    }

    /// The number of bits of the magnitude.
    pub fn bit_len(&self) -> u64 {
        match self.mag.last() {
            None => 0,
            Some(&top) => 64 * self.mag.len() as u64 - u64::from(top.leading_zeros()),
        }
    }

    /// The least and greatest values of an integer type of `bits` bits.
    pub fn int_range(signed: bool, bits: u16) -> (Self, Self) {
        let (zero, one) = (Self::from_i128(0), Self::from_i128(1));
        match (signed, bits) {
            (_, 0) => (zero.clone(), zero),
            (true, b) => {
                let half = one.shl(u64::from(b) - 1);
                (half.neg(), half.sub(&one))
            }
            (false, b) => (zero, one.shl(u64::from(b)).sub(&one)),
        }
    }

    /// Whether the value is one of an integer type of `bits` bits.
    pub fn fits(&self, signed: bool, bits: u16) -> bool {
        let bits = u64::from(bits);
        match (signed, self.neg) {
            (false, true) => false,
            (false, false) => self.bit_len() <= bits,
            (true, false) => self.bit_len() < bits.max(1),
            (true, true) => bits > 0 && Self::new(false, sub_mag(&self.mag, &[1])).bit_len() < bits,
        }
    }

    /// The integer part of the finite `v`.
    pub fn from_f64(v: f64) -> Self {
        let bits = v.to_bits();
        let exp = ((bits >> 52) & 0x7ff) as i64;
        if exp < 1023 {
            return Self::from_i128(0);
        }
        let m = Self::from_u128(u128::from(bits & ((1 << 52) - 1) | 1 << 52));
        let m = match exp - 1075 {
            e if e >= 0 => m.shl(e as u64),
            e => m.shr(e.unsigned_abs()),
        };
        if v < 0.0 { m.neg() } else { m }
    }

    /// The nearest f64, ties to even.
    pub fn to_f64(&self) -> f64 {
        let len = self.bit_len();
        let m = if len <= 128 {
            self.low_mag() as f64
        } else {
            let shift = len - 128;
            let top = self.abs().shr(shift);
            let sticky = top.shl(shift) != self.abs();
            libm::ldexp((top.low_mag() | u128::from(sticky)) as f64, shift as i32)
        };
        if self.neg { -m } else { m }
    }

    pub fn abs(&self) -> Self {
        Self::new(false, self.mag.clone())
    }

    pub fn neg(&self) -> Self {
        Self::new(!self.neg, self.mag.clone())
    }

    pub fn add(&self, o: &Self) -> Self {
        if self.neg == o.neg {
            return Self::new(self.neg, add_mag(&self.mag, &o.mag));
        }
        match cmp_mag(&self.mag, &o.mag) {
            Ordering::Less => Self::new(o.neg, sub_mag(&o.mag, &self.mag)),
            _ => Self::new(self.neg, sub_mag(&self.mag, &o.mag)),
        }
    }

    pub fn sub(&self, o: &Self) -> Self {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &Self) -> Self {
        let mut out = vec![0u64; self.mag.len() + o.mag.len()];
        for (i, &x) in self.mag.iter().enumerate() {
            let mut carry = 0u128;
            for (j, &y) in o.mag.iter().enumerate() {
                let t = u128::from(x) * u128::from(y) + u128::from(out[i + j]) + carry;
                out[i + j] = t as u64;
                carry = t >> 64;
            }
            out[i + o.mag.len()] = carry as u64;
        }
        Self::new(self.neg != o.neg, out)
    }

    /// The quotient rounded toward zero and the remainder, which takes the
    /// dividend's sign; `None` for a zero divisor.
    pub fn div_rem(&self, o: &Self) -> Option<(Self, Self)> {
        if o.mag.is_empty() {
            return None;
        }
        let (q, r) = divrem_mag(&self.mag, &o.mag);
        Some((Self::new(self.neg != o.neg, q), Self::new(self.neg, r)))
    }

    /// The quotient rounded toward negative infinity and the remainder, which
    /// takes the divisor's sign; `None` for a zero divisor.
    pub fn div_mod_floor(&self, o: &Self) -> Option<(Self, Self)> {
        let (q, r) = self.div_rem(o)?;
        if !r.mag.is_empty() && r.neg != o.neg {
            Some((q.sub(&Self::from_i128(1)), r.add(o)))
        } else {
            Some((q, r))
        }
    }

    pub fn shl(&self, n: u64) -> Self {
        if self.mag.is_empty() {
            return self.clone();
        }
        let mut mag = vec![0u64; (n / 64) as usize];
        mag.extend(shl_bits(&self.mag, (n % 64) as u32));
        Self::new(self.neg, mag)
    }

    /// `self` shifted right by `n` bits, rounding toward negative infinity.
    pub fn shr(&self, n: u64) -> Self {
        let limbs = (n / 64) as usize;
        let kept = self.mag.get(limbs..).unwrap_or(&[]);
        let q = Self::new(false, shr_bits(kept, (n % 64) as u32));
        if !self.neg {
            return q;
        }
        let lost = q.shl(n) != self.abs();
        let q = if lost { q.add(&Self::from_i128(1)) } else { q };
        q.neg()
    }

    /// Two's complement in `limbs` limbs.
    pub fn twos(&self, limbs: usize) -> Vec<u64> {
        let mut v = self.mag.clone();
        v.resize(limbs, 0);
        if self.neg {
            let mut carry = true;
            for x in &mut v {
                let (s, c) = (!*x).overflowing_add(u64::from(carry));
                *x = s;
                carry = c;
            }
        }
        v
    }

    /// The low `n` bytes of the value in two's complement, little-endian.
    pub fn to_le_bytes(&self, n: usize) -> Vec<u8> {
        let mut out: Vec<u8> = (self.twos(n.div_ceil(8)).iter())
            .flat_map(|l| l.to_le_bytes())
            .collect();
        out.truncate(n);
        out
    }

    /// The little-endian `bytes` as an unsigned value.
    pub fn from_le_bytes(bytes: &[u8]) -> Self {
        let limbs: Vec<u64> = (bytes.chunks(8))
            .map(|c| {
                let mut w = [0u8; 8];
                w[..c.len()].copy_from_slice(c);
                u64::from_le_bytes(w)
            })
            .collect();
        Self::from_limbs(&limbs)
    }

    fn from_twos(v: Vec<u64>) -> Self {
        if v.last().is_some_and(|&t| t >> 63 == 1) {
            let inv: Vec<u64> = v.iter().map(|x| !x).collect();
            Self::new(true, add_mag(&inv, &[1]))
        } else {
            Self::new(false, v)
        }
    }

    /// The bitwise `op` of the two values in two's complement.
    pub fn bitwise(&self, o: &Self, op: impl Fn(u64, u64) -> u64) -> Self {
        let n = self.mag.len().max(o.mag.len()) + 1;
        let (a, b) = (self.twos(n), o.twos(n));
        Self::from_twos(a.iter().zip(&b).map(|(&x, &y)| op(x, y)).collect())
    }

    /// `~self`, which is `-self - 1`.
    pub fn not(&self) -> Self {
        self.neg().sub(&Self::from_i128(1))
    }
}

impl Ord for BigInt {
    fn cmp(&self, o: &Self) -> Ordering {
        match (self.neg, o.neg) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => cmp_mag(&self.mag, &o.mag),
            (true, true) => cmp_mag(&o.mag, &self.mag),
        }
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Display for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const CHUNK: u64 = 10_000_000_000_000_000_000;
        let mut chunks = Vec::new();
        let mut m = self.mag.clone();
        while !m.is_empty() {
            let (q, r) = divrem_mag(&m, &[CHUNK]);
            chunks.push(r.first().copied().unwrap_or(0));
            m = q;
        }
        let mut s = String::from(if self.neg { "-" } else { "" });
        match chunks.split_last() {
            None => s.push('0'),
            Some((top, rest)) => {
                s.push_str(&alloc::format!("{top}"));
                for c in rest.iter().rev() {
                    s.push_str(&alloc::format!("{c:019}"));
                }
            }
        }
        f.write_str(&s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    fn big(s: &str) -> BigInt {
        let (neg, digits) = s.strip_prefix('-').map_or((false, s), |d| (true, d));
        let mut v = BigInt::from_i128(0);
        for c in digits.bytes() {
            v = v
                .mul(&BigInt::from_i128(10))
                .add(&BigInt::from_i128(i128::from(c - b'0')));
        }
        if neg { v.neg() } else { v }
    }

    #[test]
    fn arithmetic_past_i128_is_exact() {
        let two127 = BigInt::from_i128(1).shl(127);
        assert_eq!(
            two127.to_string(),
            "170141183460469231731687303715884105728"
        );
        let max_u128 = two127.shl(1).sub(&BigInt::from_i128(1));
        assert_eq!(max_u128.low_u128(), u128::MAX);
        assert!(max_u128.fits(false, 128) && !max_u128.fits(true, 128));
        let p = big("123456789012345678901234567890123456789")
            .mul(&big("-98765432109876543210987654321"));
        assert_eq!(
            p.to_string(),
            "-12193263113702179522618503273374485596336229233322374638011112635269"
        );
        let (q, r) = p.div_rem(&big("98765432109876543210987654321")).unwrap();
        assert_eq!(q.to_string(), "-123456789012345678901234567890123456789");
        assert_eq!(r.to_string(), "0");
        let (q, r) = big("-1000000000000000000000000000000000000001")
            .div_rem(&big("7000000000000000000003"))
            .unwrap();
        assert_eq!(
            (q.to_string(), r.to_string()),
            (
                "-142857142857142857".into(),
                "-999571428571428571430".into()
            )
        );
        let (q, r) = big("-7").div_mod_floor(&big("2")).unwrap();
        assert_eq!((q.to_string(), r.to_string()), ("-4".into(), "1".into()));
        assert_eq!(BigInt::from_i128(i128::MIN).to_i128(), Some(i128::MIN));
        assert_eq!(
            BigInt::from_i128(i128::MIN)
                .sub(&BigInt::from_i128(1))
                .to_i128(),
            None
        );
    }

    #[test]
    fn division_satisfies_its_invariants_across_limb_counts() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..2000 {
            let mut pick = |limbs: u64| {
                let n = 1 + next() % limbs;
                // Limbs of all ones or zeros reach the rare correction steps.
                let mag: Vec<u64> = (0..n)
                    .map(|_| match next() % 4 {
                        0 => u64::MAX,
                        1 => 0,
                        _ => next(),
                    })
                    .collect();
                let v = BigInt::from_limbs(&mag);
                if next() % 2 == 0 { v.neg() } else { v }
            };
            let (a, b) = (pick(6), pick(4));
            let Some((q, r)) = a.div_rem(&b) else {
                continue;
            };
            assert_eq!(q.mul(&b).add(&r), a, "{a} / {b}");
            assert!(r.abs() < b.abs() && (r.bit_len() == 0 || r.is_neg() == a.is_neg()));
            assert_eq!(a.mul(&b).div_rem(&b).unwrap().0, a);
        }
    }

    #[test]
    fn shifts_and_bitwise_operations_follow_twos_complement() {
        let v = big("-340282366920938463463374607431768211457");
        assert_eq!(
            v.shr(1).to_string(),
            "-170141183460469231731687303715884105729"
        );
        assert_eq!(BigInt::from_i128(-5).shr(1).to_i128(), Some(-3));
        let x = BigInt::from_i128(1).shl(200).sub(&BigInt::from_i128(1));
        let y = BigInt::from_i128(-1).shl(100);
        assert_eq!(
            x.bitwise(&y, |a, b| a & b),
            x.sub(&BigInt::from_i128(1).shl(100).sub(&BigInt::from_i128(1)))
        );
        assert_eq!(
            x.not().to_string(),
            x.neg().sub(&BigInt::from_i128(1)).to_string()
        );
        assert_eq!(y.bitwise(&BigInt::from_i128(0), |a, b| a | b), y);
        assert!(BigInt::from_i128(-128).fits(true, 8) && !BigInt::from_i128(-129).fits(true, 8));
        assert_eq!(BigInt::from_i128(1).shl(1100).to_f64(), f64::INFINITY);
        assert_eq!(
            BigInt::from_i128(1).shl(200).to_f64(),
            libm::ldexp(1.0, 200)
        );
    }
}
