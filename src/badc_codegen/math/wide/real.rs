//! Finite intermediates for the wide math functions. The exponent stays
//! separate so tiny inputs and large products retain their significands.

use super::parts;
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::F128;

const BITS: i32 = 288;

#[derive(Clone)]
pub struct Real {
    n: BigInt,
    e: i32,
}

pub fn int(value: i128) -> Real {
    Real {
        n: BigInt::from_i128(value),
        e: 0,
    }
}

// Constants are the low-to-high limbs of floor(value * 2^300).
pub fn pi() -> Real {
    Real::new(
        BigInt::from_limbs(&[
            0xe6c89452821e638d,
            0xf31d0082efa98ec4,
            0x07344a4093822299,
            0x308d313198a2e037,
            0x3243f6a8885a,
        ]),
        -300,
    )
}

pub fn ln2() -> Real {
    Real::new(
        BigInt::from_limbs(&[
            0xafa2be7b876206de,
            0x8b62d8a0d175b8ba,
            0x2f6af40f34326729,
            0xf79abc9e3b39803f,
            0xb17217f7d1c,
        ]),
        -300,
    )
}

pub fn ln10() -> Real {
    Real::new(
        BigInt::from_limbs(&[
            0x0b5ca58bc0b5ec6a,
            0x7e43a0f187a0807c,
            0xc28a38a3fb3e7697,
            0x2b05ba95b58ae0b4,
            0x24d763776aaa,
        ]),
        -300,
    )
}

impl Real {
    fn new(n: BigInt, e: i32) -> Self {
        let excess = n.bit_len().saturating_sub(BITS as u64);
        if excess == 0 {
            return Self { n, e };
        }
        let mag = n.abs().shr(excess);
        Self {
            n: if n.is_neg() { mag.neg() } else { mag },
            e: e + excess as i32,
        }
    }

    pub fn from_float(x: F128) -> Self {
        let (n, e) = parts(x);
        let n = BigInt::from_u128(n);
        Self {
            n: if x.is_sign_negative() { n.neg() } else { n },
            e,
        }
    }

    /// The sign, the 128 highest bits of the magnitude as an integer, its
    /// exponent, and whether a bit below them is set; `None` for zero.
    pub fn leading(&self) -> Option<(bool, u128, i32, bool)> {
        let mag = self.n.abs();
        let excess = mag.bit_len().saturating_sub(128);
        let high = mag.shr(excess);
        let sticky = excess > 0 && high.shl(excess) != mag;
        (mag.bit_len() != 0).then(|| {
            let e = self.e + excess as i32;
            (self.negative(), high.low_u128(), e, sticky)
        })
    }

    /// Rounded once to the nearest `double`, or `float`. `None` if that is
    /// subnormal or infinite, and where two of them are equally near as far as
    /// the precision tells.
    pub fn to_nearest(&self, is_f32: bool) -> Option<f64> {
        let (precision, exponents) = match is_f32 {
            true => (24, -126..=127),
            false => (53, -1022..=1023),
        };
        let Some((negative, high, e, _)) = self.leading() else {
            return Some(0.0);
        };
        let (unused, excess) = (high.leading_zeros(), 128 - precision);
        let high = high << unused;
        let half = 1u128 << (excess - 1);
        let below = high & ((1 << excess) - 1);
        if below.abs_diff(half) <= 1 {
            return None;
        }
        let kept = (high >> excess) as u64 + u64::from(below > half);
        let e = e + excess - unused as i32;
        let top = e + 63 - kept.leading_zeros() as i32;
        exponents.contains(&top).then(|| {
            let magnitude = crate::math::scalbn(kept as f64, e);
            if negative { -magnitude } else { magnitude }
        })
    }

    pub fn exponent(&self) -> i32 {
        if self.n.bit_len() == 0 {
            i32::MIN / 2
        } else {
            self.e + self.n.bit_len() as i32 - 1
        }
    }

    pub fn is_zero(&self) -> bool {
        self.n.bit_len() == 0
    }
    pub fn negative(&self) -> bool {
        self.n.is_neg()
    }
    pub fn neg(&self) -> Self {
        Self {
            n: self.n.neg(),
            e: self.e,
        }
    }
    pub fn abs(&self) -> Self {
        Self {
            n: self.n.abs(),
            e: self.e,
        }
    }
    pub fn shift(mut self, bits: i32) -> Self {
        self.e += bits;
        self
    }

    pub fn add_exact(&self, other: &Self) -> Self {
        if self.n.bit_len() == 0 {
            return other.clone();
        }
        if other.n.bit_len() == 0 {
            return self.clone();
        }
        let e = self.e.min(other.e);
        let a = self.n.shl((self.e - e) as u64);
        let b = other.n.shl((other.e - e) as u64);
        Self { n: a.add(&b), e }
    }

    pub fn add(&self, other: &Self) -> Self {
        let r = self.add_exact(other);
        Self::new(r.n, r.e)
    }

    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }
    pub fn mul(&self, other: &Self) -> Self {
        Self::new(self.n.mul(&other.n), self.e + other.e)
    }
    pub fn square(&self) -> Self {
        self.mul(self)
    }

    pub fn div(&self, other: &Self) -> Self {
        let shift = BITS as u64 + other.n.bit_len() - self.n.bit_len();
        let q = self
            .n
            .shl(shift)
            .div_rem(&other.n)
            .expect("nonzero divisor")
            .0;
        Self::new(q, self.e - other.e - shift as i32)
    }

    pub fn sqrt(&self) -> Self {
        if self.n.bit_len() == 0 {
            return int(0);
        }
        let mut y = int(1).shift(self.exponent().div_euclid(2) + 1);
        for _ in 0..9 {
            y = y.add(&self.div(&y)).shift(-1);
        }
        y
    }

    pub fn cbrt(&self) -> Self {
        let mut y = int(1).shift(self.exponent().div_euclid(3) + 1);
        for _ in 0..11 {
            y = y.add(&y).add(&self.div(&y.square())).div(&int(3));
        }
        y
    }

    // x + x^3/3 + x^5/5 + ... for atanh, alternating signs for atan.
    pub fn odd_series(&self, alternating: bool) -> Self {
        let mut x2 = self.square();
        if alternating {
            x2 = x2.neg();
        }
        if self.n.bit_len() == 0 {
            return int(0);
        }
        let mut term = self.clone();
        let mut sum = term.clone();
        for k in 1..=BITS {
            term = term.mul(&x2);
            if term.exponent() < sum.exponent() - BITS {
                break;
            }
            sum = sum.add(&term.div(&int(i128::from(2 * k + 1))));
        }
        sum
    }

    pub fn ln(&self) -> Self {
        let mut k = self.exponent();
        let mut m = self.clone().shift(-k);
        if m.sub(&int(1)).exponent() >= -1 {
            m = m.shift(-1);
            k += 1;
        }
        let z = m.sub(&int(1)).div(&m.add(&int(1)));
        z.odd_series(false).shift(1).add(&int(k.into()).mul(&ln2()))
    }

    pub fn log1p(&self) -> Self {
        if self.exponent() < -1 {
            self.div(&int(2).add(self)).odd_series(false).shift(1)
        } else {
            int(1).add(self).ln()
        }
    }

    fn exp_series(&self) -> Self {
        if self.n.bit_len() == 0 {
            return int(0);
        }
        let mut term = self.clone();
        let mut sum = term.clone();
        for k in 2..=BITS {
            term = term.mul(self).div(&int(k.into()));
            if term.exponent() < sum.exponent() - BITS {
                break;
            }
            sum = sum.add(&term);
        }
        sum
    }

    pub fn exp(&self) -> Self {
        if self.exponent() >= 14 {
            return int(1).shift(if self.negative() { -20000 } else { 20000 });
        }
        let k = self.div(&ln2()).add(&int(1).shift(-1)).floor().low_u128() as i32;
        let r = self.sub(&int(k.into()).mul(&ln2()));
        int(1).add(&r.exp_series()).shift(k)
    }

    pub fn expm1(&self) -> Self {
        if self.exponent() < -1 {
            self.exp_series()
        } else {
            self.exp().sub(&int(1))
        }
    }

    fn floor(&self) -> BigInt {
        if self.e < 0 {
            self.n.shr((-self.e) as u64)
        } else {
            self.n.shl(self.e as u64)
        }
    }

    // Reduce modulo pi/2 before rounding the remainder to the working precision.
    pub fn quadrant(&self) -> (u32, Self) {
        if self.exponent() < -1 {
            return (0, self.clone());
        }
        if self.exponent() < 40 {
            let half_pi = pi().shift(-1);
            let q = self.div(&half_pi).add(&int(1).shift(-1)).floor().low_u128();
            return (q as u32 & 3, self.sub(&int(q as i128).mul(&half_pi)));
        }
        let bits = (self.exponent() + BITS + 32) as u64;
        let half_pi = atan_recip(5, bits)
            .shl(3)
            .sub(&atan_recip(239, bits).shl(1));
        let m = self.n.shl((self.e + bits as i32) as u64);
        let (q, r) = m.add(&half_pi.shr(1)).div_mod_floor(&half_pi).unwrap();
        (
            q.low_u128() as u32 & 3,
            Self::new(r.sub(&half_pi.shr(1)), -(bits as i32)),
        )
    }

    pub fn sin_cos(&self) -> (Self, Self) {
        let x2 = self.square().neg();
        let mut term = int(1);
        let (mut sin, mut cos) = (self.clone(), int(1));
        for k in 1..=BITS {
            term = term.mul(&x2).div(&int(i128::from(2 * k * (2 * k - 1))));
            if term.exponent() < -BITS {
                break;
            }
            cos = cos.add(&term);
            sin = sin.add(&term.mul(self).div(&int(i128::from(2 * k + 1))));
        }
        (sin, cos)
    }
}

// Machin's formula for arguments whose exponent exceeds the guard digits.
fn atan_recip(d: i128, bits: u64) -> BigInt {
    let mut term = BigInt::from_i128(1)
        .shl(bits)
        .div_rem(&BigInt::from_i128(d))
        .unwrap()
        .0;
    let mut sum = term.clone();
    let divisor = BigInt::from_i128(-d * d);
    let mut k = 3;
    while term.bit_len() != 0 {
        term = term.div_rem(&divisor).unwrap().0;
        sum = sum.add(&term.div_rem(&BigInt::from_i128(k)).unwrap().0);
        k += 2;
    }
    sum
}
