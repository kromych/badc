//! IEEE 754 binary floating point in software. A value is held as a
//! binary128 bit pattern, which represents every binary16, binary32,
//! binary64, x87 extended and binary128 value exactly. An operation computes
//! its exact result and rounds it once, to nearest with ties to even, to the
//! precision and exponent range of the format it is given. A NaN operand
//! propagates quieted, the first one when there are several; an invalid
//! operation gives the default quiet NaN. A format's [`NanRules`] can
//! instead follow the routines or instructions of a target.

use crate::badc_codegen::bigint::BigInt;
use core::cmp::Ordering;
use core::fmt;
use core::ops::{Neg, Rem};

/// A binary interchange format, or the x87 extended format: the significand
/// precision in bits, counting the leading bit, and the greatest exponent.
/// The least normal exponent is `1 - emax`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    prec: u32,
    emax: i32,
    nan: NanRules,
}

/// The NaN results where IEEE 754 leaves the choice to the implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NanRules {
    /// The first NaN operand propagates quieted; an invalid operation gives
    /// the positive default NaN.
    Ieee,
    /// Zig's compiler-rt routines: as `Ieee`, except that a subtraction
    /// negates a NaN subtrahend, the binary128 square root of a NaN is the
    /// default NaN, and rounding to an integer and the addend of a fused
    /// multiply-add, which computes in binary128, return a NaN unchanged.
    CompilerRt,
    /// The x87: of two NaNs the one with the greater fraction propagates, so
    /// a quiet one over a signaling one, and the default NaN is negative.
    /// Rounding to an integer and fused multiply-add are compiler-rt's.
    X87,
    /// Arm's instructions: a signaling NaN operand propagates over a quiet
    /// one, a fused multiply-add takes its addend first, and an invalid
    /// product with a quiet NaN addend gives the default NaN.
    Arm,
    /// SSE's instructions: the first NaN operand propagates and the default
    /// NaN is negative. Rounding to an integer and fused multiply-add are
    /// compiler-rt's, which compute with SSE's binary64.
    Sse,
}

impl Format {
    pub const F16: Self = Self::ieee(11, 15);
    pub const F32: Self = Self::ieee(24, 127);
    pub const F64: Self = Self::ieee(53, 1023);
    pub const F80: Self = Self::ieee(64, 16383);
    pub const F128: Self = Self::ieee(113, 16383);

    const fn ieee(prec: u32, emax: i32) -> Self {
        Self {
            prec,
            emax,
            nan: NanRules::Ieee,
        }
    }

    /// The format with the NaN results of `nan`.
    pub const fn with_nan_rules(self, nan: NanRules) -> Self {
        Self { nan, ..self }
    }

    /// Whether the formats hold the same values, whatever their NaN rules.
    pub fn same_layout(self, o: Self) -> bool {
        (self.prec, self.emax) == (o.prec, o.emax)
    }

    /// The format of a float type `bits` wide.
    pub fn of_bits(bits: u16) -> Option<Self> {
        Some(match bits {
            16 => Self::F16,
            32 => Self::F32,
            64 => Self::F64,
            80 => Self::F80,
            128 => Self::F128,
            _ => return None,
        })
    }

    /// The significand's width, counting the leading bit.
    pub fn precision(self) -> u32 {
        self.prec
    }

    /// The greatest unbiased exponent of a finite value.
    pub fn max_exponent(self) -> i32 {
        self.emax
    }

    /// The stored fraction's width, without the x87 format's integer bit.
    fn frac_bits(self) -> u32 {
        self.prec - 1
    }

    fn exp_bits(self) -> u32 {
        33 - self.emax.leading_zeros()
    }

    fn emin(self) -> i64 {
        i64::from(1 - self.emax)
    }
}

const FRAC: u32 = 112;
const BIAS: i64 = 16383;
const SIGN: u128 = 1 << 127;
const EXP_ALL: u128 = 0x7fff << FRAC;
const FRAC_MASK: u128 = (1 << FRAC) - 1;
const QUIET: u128 = 1 << (FRAC - 1);
/// The exponent of the last place of a binary128 subnormal.
const LSB_MIN: i64 = 1 - BIAS - FRAC as i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct F128(u128);

/// A finite non-zero value `(-1)^neg * sig * 2^exp`.
#[derive(Clone, Copy)]
struct Finite {
    neg: bool,
    exp: i64,
    sig: u128,
}

enum Class {
    Nan,
    Inf(bool),
    Zero(bool),
    Finite(Finite),
}

/// The rounding of a value to an integer.
#[derive(Clone, Copy)]
enum ToInt {
    Trunc,
    Floor,
    Ceil,
    HalfAway,
}

/// `(-1)^neg * (mant + d) * 2^exp` rounded to `fmt`, where `0 < d < 1` when
/// `sticky` and `d = 0` otherwise; `mant` is non-zero.
fn round(neg: bool, mant: u128, exp: i64, sticky: bool, fmt: Format) -> F128 {
    let sign = if neg { SIGN } else { 0 };
    if mant == 0 {
        return F128(sign);
    }
    let lz = mant.leading_zeros();
    let m = mant << lz;
    let lsb = exp - i64::from(lz);
    let top = lsb + 127;
    // The exponent of the result's last place, and the bits of `m` below it:
    // at least `128 - prec`.
    let q = top.max(fmt.emin()) - i64::from(fmt.prec) + 1;
    let (kept, half, below) = match q - lsb {
        d @ ..=127 => {
            let d = d as u32;
            let rest = m & ((1 << (d - 1)) - 1) != 0;
            (m >> d, (m >> (d - 1)) & 1 == 1, rest || sticky)
        }
        128 => (0, true, m << 1 != 0 || sticky),
        _ => (0, false, true),
    };
    let n = kept + u128::from(half && (below || kept & 1 == 1));
    if n == 0 {
        return F128(sign);
    }
    let lead = q + i64::from(127 - n.leading_zeros());
    if lead > i64::from(fmt.emax) {
        return F128(sign | EXP_ALL);
    }
    if lead >= 1 - BIAS {
        // A carry out of a binary128 significand leaves `n` a power of two.
        let frac = match i64::from(FRAC) - (lead - q) {
            s @ 0.. => n << s & FRAC_MASK,
            _ => 0,
        };
        return F128(sign | ((lead + BIAS) as u128) << FRAC | frac);
    }
    F128(sign | n << (q - LSB_MIN))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct U256 {
    hi: u128,
    lo: u128,
}

impl U256 {
    fn new(v: u128) -> Self {
        Self { hi: 0, lo: v }
    }

    fn mul(a: u128, b: u128) -> Self {
        let (a0, a1, b0, b1) = (a as u64 as u128, a >> 64, b as u64 as u128, b >> 64);
        let (p00, p01, p10) = (a0 * b0, a0 * b1, a1 * b0);
        let mid = (p00 >> 64) + (p01 as u64 as u128) + (p10 as u64 as u128);
        Self {
            hi: a1 * b1 + (p01 >> 64) + (p10 >> 64) + (mid >> 64),
            lo: (p00 as u64 as u128) | mid << 64,
        }
    }

    fn add(self, o: Self) -> Self {
        let (lo, c) = self.lo.overflowing_add(o.lo);
        Self {
            hi: self.hi + o.hi + u128::from(c),
            lo,
        }
    }

    fn sub(self, o: Self) -> Self {
        let (lo, b) = self.lo.overflowing_sub(o.lo);
        Self {
            hi: self.hi - o.hi - u128::from(b),
            lo,
        }
    }

    fn leading_zeros(self) -> u32 {
        match self.hi {
            0 => 128 + self.lo.leading_zeros(),
            hi => hi.leading_zeros(),
        }
    }

    fn shl(self, n: u32) -> Self {
        match n {
            0 => self,
            1..=127 => Self {
                hi: self.hi << n | self.lo >> (128 - n),
                lo: self.lo << n,
            },
            _ => Self {
                hi: self.lo << (n - 128),
                lo: 0,
            },
        }
    }

    /// `self` shifted right by `n`, its lowest bit set when a set bit is lost.
    fn shr_jam(self, n: i64) -> Self {
        let lost = |mask: u128| u128::from(self.lo & mask != 0);
        match n {
            0 => self,
            1..=127 => Self {
                hi: self.hi >> n,
                lo: self.lo >> n | self.hi << (128 - n) | lost((1 << n) - 1),
            },
            128 => Self::new(self.hi | lost(u128::MAX)),
            129..=255 => Self {
                hi: 0,
                lo: self.hi >> (n - 128) | lost(u128::MAX) | u128::from(self.hi << (256 - n) != 0),
            },
            _ => Self::new(u128::from(self != Self::new(0))),
        }
    }
}

/// `(-1)^neg * m * 2^exp` rounded to `fmt`; `m` is non-zero.
fn round_wide(neg: bool, m: U256, exp: i64, fmt: Format) -> F128 {
    let lz = m.leading_zeros();
    let m = m.shl(lz);
    round(neg, m.hi, exp - i64::from(lz) + 128, m.lo != 0, fmt)
}

/// The sum of two non-zero terms `(neg, m, exp)`, each `(-1)^neg * m * 2^exp`
/// with `m` under 2^253, rounded to `fmt`.
fn sum(a: (bool, U256, i64), b: (bool, U256, i64), fmt: Format) -> F128 {
    // Both lead at bit 253, which leaves room for a carry. The term that leads
    // lower shifts right; it loses bits only when the terms lead two or more
    // places apart, where at most one leading bit cancels.
    let justify = |(neg, m, exp): (bool, U256, i64)| {
        let s = m.leading_zeros() - 2;
        (neg, m.shl(s), exp - i64::from(s))
    };
    let (a, b) = (justify(a), justify(b));
    let ((xn, xm, xe), (yn, ym, ye)) = if a.2 >= b.2 { (a, b) } else { (b, a) };
    let ym = ym.shr_jam(xe - ye);
    let (neg, m) = match (xn == yn, xm >= ym) {
        (true, _) => (xn, xm.add(ym)),
        (false, true) => (xn, xm.sub(ym)),
        (false, false) => (yn, ym.sub(xm)),
    };
    if m == U256::new(0) {
        return F128::ZERO;
    }
    round_wide(neg, m, xe, fmt)
}

fn big_of_digits(d: &[u8]) -> BigInt {
    let mut acc = BigInt::from_i128(0);
    for chunk in d.chunks(19) {
        let v = chunk
            .iter()
            .fold(0u64, |v, &c| v * 10 + u64::from(c - b'0'));
        let scale = BigInt::from_u128(10u128.pow(chunk.len() as u32));
        acc = acc.mul(&scale).add(&BigInt::from_u128(u128::from(v)));
    }
    acc
}

fn pow10(mut k: u64) -> BigInt {
    let (mut acc, mut base) = (BigInt::from_i128(1), BigInt::from_i128(10));
    while k > 0 {
        if k & 1 == 1 {
            acc = acc.mul(&base);
        }
        base = base.mul(&base);
        k >>= 1;
    }
    acc
}

/// `(-1)^neg * (mag + d) * 2^exp` rounded to `fmt`, `mag` non-negative,
/// `0 < d < 1` when `sticky` and `d = 0` otherwise.
fn round_big(neg: bool, mag: &BigInt, exp: i64, sticky: bool, fmt: Format) -> F128 {
    let shift = mag.bit_len().saturating_sub(128);
    let top = mag.shr(shift);
    let sticky = sticky || (shift > 0 && top.shl(shift) != *mag);
    let exp = exp.saturating_add(shift.min(1 << 40) as i64);
    round(neg, top.low_u128(), exp, sticky, fmt)
}

impl F128 {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self((BIAS as u128) << FRAC);
    pub const INFINITY: Self = Self(EXP_ALL);
    /// The default quiet NaN.
    pub const NAN: Self = Self(EXP_ALL | QUIET);

    pub const fn from_bits(bits: u128) -> Self {
        Self(bits)
    }

    pub const fn to_bits(self) -> u128 {
        self.0
    }

    fn class(self) -> Class {
        let neg = self.0 & SIGN != 0;
        match ((self.0 >> FRAC) & 0x7fff, self.0 & FRAC_MASK) {
            (0x7fff, 0) => Class::Inf(neg),
            (0x7fff, _) => Class::Nan,
            (0, 0) => Class::Zero(neg),
            (0, f) => Class::Finite(Finite {
                neg,
                exp: LSB_MIN,
                sig: f,
            }),
            (e, f) => Class::Finite(Finite {
                neg,
                exp: e as i64 - BIAS - i64::from(FRAC),
                sig: f | 1 << FRAC,
            }),
        }
    }

    pub fn is_nan(self) -> bool {
        matches!(self.class(), Class::Nan)
    }

    pub fn is_infinite(self) -> bool {
        matches!(self.class(), Class::Inf(_))
    }

    pub fn is_finite(self) -> bool {
        self.0 & EXP_ALL != EXP_ALL
    }

    pub fn is_zero(self) -> bool {
        self.0 & !SIGN == 0
    }

    pub fn is_sign_negative(self) -> bool {
        self.0 & SIGN != 0
    }

    /// Whether the value is finite, non-zero, and below the least normal
    /// magnitude of `fmt`.
    pub fn is_subnormal_in(self, fmt: Format) -> bool {
        let e = ((self.0 & EXP_ALL) >> FRAC) as i64;
        self.is_finite() && !self.is_zero() && e - BIAS < fmt.emin()
    }

    pub fn abs(self) -> Self {
        Self(self.0 & !SIGN)
    }

    fn quiet(self) -> Self {
        Self(self.0 | QUIET)
    }

    /// The value with a NaN quieted, as a format conversion does (IEC 60559 6.2).
    pub fn quieted(self) -> Self {
        if self.is_nan() { self.quiet() } else { self }
    }

    /// The first NaN of `ops`, quieted.
    fn nan_of(ops: &[Self]) -> Self {
        ops.iter()
            .find(|v| v.is_nan())
            .map_or(Self::NAN, |v| v.quiet())
    }

    fn is_signaling(self) -> bool {
        self.is_nan() && self.0 & QUIET == 0
    }

    /// The NaN Arm's instructions give for `ops`: the first signaling one,
    /// else the first quiet one, quieted.
    fn arm_nan(ops: &[Self]) -> Self {
        (ops.iter().find(|v| v.is_signaling())).map_or_else(|| Self::nan_of(ops), |v| v.quiet())
    }

    /// The NaN result of an operation on `a` and `b` in `fmt`. Of two x87
    /// NaNs with equal fractions, `b` propagates when `b_on_tie`.
    fn nan2(a: Self, b: Self, fmt: Format, b_on_tie: bool) -> Self {
        if fmt.nan == NanRules::Arm {
            return Self::arm_nan(&[a, b]);
        }
        if fmt.nan != NanRules::X87 || !(a.is_nan() && b.is_nan()) {
            return Self::nan_of(&[a, b]);
        }
        let (fa, fb) = (a.0 & FRAC_MASK, b.0 & FRAC_MASK);
        if fb > fa || (fb == fa && b_on_tie) {
            b
        } else {
            a
        }
        .quiet()
    }

    /// The result of an invalid operation in `fmt`.
    fn default_nan(fmt: Format) -> Self {
        match fmt.nan {
            NanRules::X87 | NanRules::Sse => Self(SIGN | Self::NAN.0),
            _ => Self::NAN,
        }
    }

    fn signed_zero(neg: bool) -> Self {
        Self(if neg { SIGN } else { 0 })
    }

    fn signed_inf(neg: bool) -> Self {
        Self(EXP_ALL | if neg { SIGN } else { 0 })
    }

    /// The value rounded to `fmt`. A NaN keeps its sign and the leading bits
    /// of its payload that `fmt` holds, the last of them set when none is.
    pub fn to_format(self, fmt: Format) -> Self {
        match self.class() {
            Class::Finite(f) => round(f.neg, f.sig, f.exp, false, fmt),
            Class::Nan => {
                let drop = FRAC - fmt.frac_bits();
                let payload = (self.0 & FRAC_MASK) >> drop << drop;
                Self(self.0 & (SIGN | EXP_ALL) | payload.max(1 << drop))
            }
            _ => self,
        }
    }

    /// The value of format `from` converted to `to`: rounded, and a NaN
    /// quieted when the formats differ, as a conversion instruction does.
    pub fn convert(self, from: Format, to: Format) -> Self {
        if from.same_layout(to) {
            self
        } else {
            self.quieted()
        }
        .to_format(to)
    }

    /// The value of the storage image `img` of `fmt`. An x87 encoding with a
    /// clear integer bit and a non-zero exponent reads as the indefinite NaN.
    pub fn from_image(img: u128, fmt: Format) -> Self {
        if fmt.same_layout(Format::F128) {
            return Self(img);
        }
        let fw = fmt.frac_bits();
        let int_bit = u32::from(fmt.same_layout(Format::F80));
        let ew = fmt.exp_bits();
        let neg = (img >> (fw + int_bit + ew)) & 1 == 1;
        let e = (img >> (fw + int_bit)) & ((1 << ew) - 1);
        let f = img & ((1 << fw) - 1);
        let int = int_bit == 0 || (img >> fw) & 1 == 1;
        if int_bit == 1 && e != 0 && !int {
            return Self(SIGN | EXP_ALL | QUIET);
        }
        if e == (1 << ew) - 1 {
            return Self(Self::signed_inf(neg).0 | f << (FRAC - fw));
        }
        let sig = match (e, int_bit) {
            (0, 0) => f,
            (_, 0) => f | 1 << fw,
            _ => img & ((1 << (fw + 1)) - 1),
        };
        let exp = e.max(1) as i64 - i64::from(fmt.emax) - i64::from(fmt.prec - 1);
        round(neg, sig, exp, false, Self::F128_FMT)
    }

    const F128_FMT: Format = Format::F128;

    /// The storage image of the value rounded to `fmt`, in the low bits.
    pub fn image(self, fmt: Format) -> u128 {
        if fmt.same_layout(Format::F128) {
            return self.0;
        }
        let v = self.to_format(fmt);
        let fw = fmt.frac_bits();
        let int_bit = u32::from(fmt.same_layout(Format::F80));
        let ew = fmt.exp_bits();
        let sign = (v.0 >> 127) << (fw + int_bit + ew);
        let all = ((1 << ew) - 1) << (fw + int_bit);
        match v.class() {
            Class::Zero(_) => sign,
            Class::Inf(_) => sign | all | u128::from(int_bit) << fw,
            Class::Nan => sign | all | u128::from(int_bit) << fw | (v.0 & FRAC_MASK) >> (FRAC - fw),
            Class::Finite(f) => {
                let lead = f.exp + i64::from(127 - f.sig.leading_zeros());
                let q = lead.max(fmt.emin()) - i64::from(fmt.prec - 1);
                let n = match f.exp - q {
                    s @ 0.. => f.sig << s,
                    s => f.sig >> -s,
                };
                let biased = if lead >= fmt.emin() {
                    (lead + i64::from(fmt.emax)) as u128
                } else {
                    0
                };
                let field = if int_bit == 1 { n } else { n & ((1 << fw) - 1) };
                sign | biased << (fw + int_bit) | field
            }
        }
    }

    pub fn from_f64(v: f64) -> Self {
        Self::from_image(u128::from(v.to_bits()), Format::F64)
    }

    pub fn to_f64(self) -> f64 {
        f64::from_bits(self.image(Format::F64) as u64)
    }

    pub fn from_i128(v: i128, fmt: Format) -> Self {
        round(v < 0, v.unsigned_abs(), 0, false, fmt)
    }

    pub fn from_big(v: &BigInt, fmt: Format) -> Self {
        round_big(v.is_neg(), &v.abs(), 0, false, fmt)
    }

    /// The integer part; `None` for an infinity or a NaN.
    pub fn to_big(self) -> Option<BigInt> {
        let f = match self.class() {
            Class::Finite(f) => f,
            Class::Zero(_) => return Some(BigInt::from_i128(0)),
            _ => return None,
        };
        let m = match f.exp {
            e @ 0.. => BigInt::from_u128(f.sig).shl(e as u64),
            e @ -127..0 => BigInt::from_u128(f.sig >> -e),
            _ => BigInt::from_i128(0),
        };
        Some(if f.neg { m.neg() } else { m })
    }

    /// Whether the value is finite and an integer.
    pub fn is_integral(self) -> bool {
        self.is_finite() && self.trunc() == self
    }

    /// The decimal literal `s` -- digits, an optional `.` and digits, an optional
    /// `e` or `E` and signed exponent -- rounded to `fmt`; `None` for another `s`.
    pub fn from_decimal(s: &str, fmt: Format) -> Option<Self> {
        let (mant, exp) = s.split_once(['e', 'E']).unwrap_or((s, "0"));
        let (int, frac) = mant.split_once('.').unwrap_or((mant, ""));
        let digits = |t: &str| t.bytes().all(|c| c.is_ascii_digit());
        let exp_digits = exp.strip_prefix(['+', '-']).unwrap_or(exp);
        if int.len() + frac.len() == 0 || !digits(int) || !digits(frac) {
            return None;
        }
        if exp_digits.is_empty() || !digits(exp_digits) {
            return None;
        }
        let e = exp_digits.bytes().fold(0i64, |e, c| {
            e.saturating_mul(10).saturating_add(i64::from(c - b'0'))
        });
        let e = if exp.starts_with('-') { -e } else { e };
        let all: alloc::vec::Vec<u8> = int.bytes().chain(frac.bytes()).collect();
        let Some(start) = all.iter().position(|&c| c != b'0') else {
            return Some(Self::ZERO);
        };
        let end = all.iter().rposition(|&c| c != b'0').map_or(0, |i| i + 1);
        let trailing = (all.len() - end) as i64 - frac.len() as i64;
        let e10 = e.saturating_add(trailing);
        let d = &all[start..end];
        let nd = d.len() as i64;
        // The value lies in [10^(e10 + nd - 1), 10^(e10 + nd)); 1233 / 4096
        // is just under log10(2).
        let big = i64::from(fmt.emax + 1) * 1233 / 4096 + 1;
        let tiny = (fmt.emin() - i64::from(fmt.prec)) * 1233;
        if e10.saturating_add(nd - 1) > big {
            return Some(Self::INFINITY);
        }
        if e10.saturating_add(nd) < tiny.div_euclid(4096) {
            return Some(Self::ZERO);
        }
        let d = big_of_digits(d);
        if e10 >= 0 {
            return Some(Self::from_big(&d.mul(&pow10(e10 as u64)), fmt));
        }
        // Enough quotient bits to round: at least `prec + 2`.
        let p = pow10(e10.unsigned_abs());
        let s = (p.bit_len() + u64::from(fmt.prec) + 2).saturating_sub(d.bit_len());
        let (q, r) = d.shl(s).div_rem(&p)?;
        Some(round_big(
            false,
            &q,
            -(s as i64),
            r != BigInt::from_i128(0),
            fmt,
        ))
    }

    /// The hexadecimal literal of digits `int` and `frac` (other bytes skipped)
    /// and binary exponent `exp`, rounded to `fmt`.
    pub fn from_hex(int: &[u8], frac: &[u8], exp: i64, fmt: Format) -> Self {
        // The first 32 significant digits; later non-zero ones are sticky.
        let (mut mant, mut sticky, mut exp2) = (0u128, false, exp.clamp(-1 << 40, 1 << 40));
        let int_digits = int.iter().map(|&b| (b, false));
        for (b, in_frac) in int_digits.chain(frac.iter().map(|&b| (b, true))) {
            let Some(d) = (b as char).to_digit(16) else {
                continue;
            };
            if mant >> 124 == 0 {
                mant = mant << 4 | u128::from(d);
                exp2 -= i64::from(in_frac) * 4;
            } else {
                sticky |= d != 0;
                exp2 += i64::from(!in_frac) * 4;
            }
        }
        round(false, mant, exp2, sticky, fmt)
    }

    pub fn add(self, o: Self, fmt: Format) -> Self {
        match (self.class(), o.class()) {
            (Class::Nan, _) | (_, Class::Nan) => Self::nan2(self, o, fmt, false),
            (Class::Inf(a), Class::Inf(b)) if a != b => Self::default_nan(fmt),
            (Class::Inf(_), _) => self,
            (_, Class::Inf(_)) => o,
            (Class::Zero(a), Class::Zero(b)) => Self::signed_zero(a && b),
            (Class::Zero(_), _) => o.to_format(fmt),
            (_, Class::Zero(_)) => self.to_format(fmt),
            (Class::Finite(a), Class::Finite(b)) => sum(
                (a.neg, U256::new(a.sig), a.exp),
                (b.neg, U256::new(b.sig), b.exp),
                fmt,
            ),
        }
    }

    pub fn sub(self, o: Self, fmt: Format) -> Self {
        match o.is_nan() && fmt.nan != NanRules::CompilerRt {
            true => Self::nan2(self, o, fmt, true),
            false => self.add(-o, fmt),
        }
    }

    pub fn mul(self, o: Self, fmt: Format) -> Self {
        let neg = self.is_sign_negative() != o.is_sign_negative();
        match (self.class(), o.class()) {
            (Class::Nan, _) | (_, Class::Nan) => Self::nan2(self, o, fmt, false),
            (Class::Inf(_), Class::Zero(_)) | (Class::Zero(_), Class::Inf(_)) => {
                Self::default_nan(fmt)
            }
            (Class::Inf(_), _) | (_, Class::Inf(_)) => Self::signed_inf(neg),
            (Class::Zero(_), _) | (_, Class::Zero(_)) => Self::signed_zero(neg),
            (Class::Finite(a), Class::Finite(b)) => {
                round_wide(neg, U256::mul(a.sig, b.sig), a.exp + b.exp, fmt)
            }
        }
    }

    pub fn div(self, o: Self, fmt: Format) -> Self {
        let neg = self.is_sign_negative() != o.is_sign_negative();
        match (self.class(), o.class()) {
            (Class::Nan, _) | (_, Class::Nan) => Self::nan2(self, o, fmt, true),
            (Class::Inf(_), Class::Inf(_)) | (Class::Zero(_), Class::Zero(_)) => {
                Self::default_nan(fmt)
            }
            (Class::Inf(_), _) | (_, Class::Zero(_)) => Self::signed_inf(neg),
            (_, Class::Inf(_)) | (Class::Zero(_), _) => Self::signed_zero(neg),
            (Class::Finite(a), Class::Finite(b)) => {
                // Both significands lead at bit 112, so the quotient of the
                // first shifted left by 125 has 125 or 126 bits.
                let (sa, sb) = (a.sig.leading_zeros() - 15, b.sig.leading_zeros() - 15);
                let (x, y) = (a.sig << sa, b.sig << sb);
                let (mut r, mut q) = (x, 0u128);
                for _ in 0..=125 {
                    q <<= 1;
                    if r >= y {
                        r -= y;
                        q |= 1;
                    }
                    r <<= 1;
                }
                let exp = a.exp - i64::from(sa) - b.exp + i64::from(sb) - 125;
                round(neg, q, exp, r != 0, fmt)
            }
        }
    }

    /// `self * b + c` rounded once to `fmt`.
    pub fn mul_add(self, b: Self, c: Self, fmt: Format) -> Self {
        let finite = (self.is_finite() && b.is_finite(), c.is_finite());
        match fmt.nan {
            NanRules::CompilerRt | NanRules::X87 => {
                let q = Format::F128.with_nan_rules(NanRules::CompilerRt);
                let r = match finite {
                    (false, _) => self.mul(b, q).add(c, q),
                    (true, false) => c,
                    (true, true) => self.mul_add(b, c, Format::F128),
                };
                return r.to_format(fmt);
            }
            NanRules::Sse => {
                // The binary32 routine sums in binary64; the binary64 one
                // returns a non-finite addend.
                let q = Format::F64.with_nan_rules(NanRules::Sse);
                match (finite, fmt.prec <= Format::F32.prec) {
                    ((true, true), _) => {}
                    ((true, false), false) => return c,
                    _ => return self.mul(b, q).add(c, q).to_format(fmt),
                }
            }
            NanRules::Arm => {
                let invalid =
                    (self.is_infinite() && b.is_zero()) || (self.is_zero() && b.is_infinite());
                if invalid && c.is_nan() && !c.is_signaling() {
                    return Self::NAN;
                }
                if [self, b, c].iter().any(|v| v.is_nan()) {
                    return Self::arm_nan(&[c, self, b]);
                }
            }
            NanRules::Ieee => {}
        }
        let neg = self.is_sign_negative() != b.is_sign_negative();
        match (self.class(), b.class(), c.class()) {
            (Class::Nan, ..) | (_, Class::Nan, _) | (.., Class::Nan) => Self::nan_of(&[self, b, c]),
            (Class::Inf(_), Class::Zero(_), _) | (Class::Zero(_), Class::Inf(_), _) => Self::NAN,
            (Class::Inf(_), ..) | (_, Class::Inf(_), _) => Self::signed_inf(neg).add(c, fmt),
            (.., Class::Inf(_)) => c,
            (Class::Zero(_), ..) | (_, Class::Zero(_), _) => Self::signed_zero(neg).add(c, fmt),
            (Class::Finite(x), Class::Finite(y), Class::Zero(_)) => {
                round_wide(neg, U256::mul(x.sig, y.sig), x.exp + y.exp, fmt)
            }
            (Class::Finite(x), Class::Finite(y), Class::Finite(z)) => sum(
                (neg, U256::mul(x.sig, y.sig), x.exp + y.exp),
                (z.neg, U256::new(z.sig), z.exp),
                fmt,
            ),
        }
    }

    pub fn sqrt(self, fmt: Format) -> Self {
        let f = match self.class() {
            Class::Nan if fmt.nan == NanRules::CompilerRt && fmt.prec == 113 => return Self::NAN,
            Class::Nan => return self.quiet(),
            Class::Zero(_) | Class::Inf(false) => return self,
            Class::Inf(true) => return Self::default_nan(fmt),
            Class::Finite(f) if f.neg => return Self::default_nan(fmt),
            Class::Finite(f) => f,
        };
        // The radicand leads at bit 255 or 254, with an even exponent, so its
        // root has 128 bits.
        let m = U256::new(f.sig);
        let s = m.leading_zeros() - ((f.exp - i64::from(m.leading_zeros())) & 1) as u32;
        let r = m.shl(s);
        let (mut rem, mut root) = (U256::new(0), 0u128);
        for i in (0..128).rev() {
            let pair = if i >= 64 {
                r.hi >> ((i - 64) * 2)
            } else {
                r.lo >> (i * 2)
            } & 3;
            rem = rem.shl(2).add(U256::new(pair));
            let trial = U256::new(root).shl(2).add(U256::new(1));
            root <<= 1;
            if rem >= trial {
                rem = rem.sub(trial);
                root |= 1;
            }
        }
        let exp = (f.exp - i64::from(s)) / 2;
        round(false, root, exp, rem != U256::new(0), fmt)
    }

    fn to_int(self, mode: ToInt) -> Self {
        if self.is_nan() {
            return self.quiet();
        }
        let e = ((self.0 >> FRAC) & 0x7fff) as i64 - BIAS;
        if e >= i64::from(FRAC) || self.is_zero() {
            return self;
        }
        let neg = self.is_sign_negative();
        let sign = self.0 & SIGN;
        if e < 0 {
            let one = match mode {
                ToInt::Trunc => false,
                ToInt::Floor => neg,
                ToInt::Ceil => !neg,
                ToInt::HalfAway => e == -1,
            };
            return Self(sign | if one { Self::ONE.0 } else { 0 });
        }
        let fb = (i64::from(FRAC) - e) as u32;
        let mask = (1u128 << fb) - 1;
        let frac = self.0 & mask;
        if frac == 0 {
            return self;
        }
        let up = match mode {
            ToInt::Trunc => false,
            ToInt::Floor => neg,
            ToInt::Ceil => !neg,
            ToInt::HalfAway => frac >> (fb - 1) == 1,
        };
        let t = self.0 & !mask;
        Self(if up { t + (1 << fb) } else { t })
    }

    pub fn trunc(self) -> Self {
        self.to_int(ToInt::Trunc)
    }

    pub fn floor(self) -> Self {
        self.to_int(ToInt::Floor)
    }

    pub fn ceil(self) -> Self {
        self.to_int(ToInt::Ceil)
    }

    /// The nearest integer, a half rounded away from zero.
    pub fn round(self) -> Self {
        self.to_int(ToInt::HalfAway)
    }

    /// `op` (`F128::floor`) of the value in `fmt`, a NaN unchanged by
    /// compiler-rt's routines.
    pub fn integral_in(self, op: fn(Self) -> Self, fmt: Format) -> Self {
        if self.is_nan() && !matches!(fmt.nan, NanRules::Ieee | NanRules::Arm) {
            self
        } else {
            op(self)
        }
    }

    /// The remainder of the division truncated toward zero in `fmt`.
    pub fn rem_in(self, o: Self, fmt: Format) -> Self {
        match (self.class(), o.class()) {
            (Class::Nan, _) | (_, Class::Nan) => Self::nan2(self, o, fmt, false),
            (Class::Inf(_), _) | (_, Class::Zero(_)) => Self::default_nan(fmt),
            _ => self % o,
        }
    }

    /// The order of the values; `None` when either is a NaN.
    pub fn compare(self, o: Self) -> Option<Ordering> {
        if self.is_nan() || o.is_nan() {
            return None;
        }
        let key = |v: Self| match v.is_sign_negative() {
            true => -((v.0 & !SIGN) as i128),
            false => v.0 as i128,
        };
        Some(key(self).cmp(&key(o)))
    }

    /// Whether the values are equal: never for a NaN, always for two zeros.
    pub fn eq_value(self, o: Self) -> bool {
        self.compare(o) == Some(Ordering::Equal)
    }

    /// The lesser value, or the other one when one is a NaN.
    pub fn min(self, o: Self) -> Self {
        match self.compare(o) {
            None if self.is_nan() => o,
            Some(Ordering::Greater) => o,
            _ => self,
        }
    }

    /// The greater value, or the other one when one is a NaN.
    pub fn max(self, o: Self) -> Self {
        match self.compare(o) {
            None if self.is_nan() => o,
            Some(Ordering::Less) => o,
            _ => self,
        }
    }
}

impl Neg for F128 {
    type Output = Self;

    fn neg(self) -> Self {
        Self(self.0 ^ SIGN)
    }
}

/// The remainder of the division truncated toward zero, with the sign of the
/// dividend; it is exact.
impl Rem for F128 {
    type Output = Self;

    fn rem(self, o: Self) -> Self {
        match (self.class(), o.class()) {
            (Class::Nan, _) | (_, Class::Nan) => Self::nan_of(&[self, o]),
            (Class::Inf(_), _) | (_, Class::Zero(_)) => Self::NAN,
            (_, Class::Inf(_)) | (Class::Zero(_), _) => self,
            (Class::Finite(x), Class::Finite(y)) => {
                if self.abs().0 < o.abs().0 {
                    return self;
                }
                // `|self| >= |o|` puts the last place of `self` at or above
                // that of `o`; each step keeps `r << c` under 2^127.
                let (mut r, mut k) = (x.sig % y.sig, x.exp - y.exp);
                while k > 0 {
                    let c = k.min(14);
                    r = (r << c) % y.sig;
                    k -= c;
                }
                round(x.neg, r, y.exp, false, Format::F128)
            }
        }
    }
}

impl fmt::Display for F128 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.to_f64(), f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn f(v: f64) -> F128 {
        F128::from_f64(v)
    }

    fn dec(s: &str, fmt: Format) -> u128 {
        F128::from_decimal(s, fmt).unwrap().image(fmt)
    }

    /// Binary64 values of every class: specials, the edges of the range, and
    /// pseudo-random patterns with exponents spread across the subnormal,
    /// low, middle and high binades.
    fn samples() -> Vec<f64> {
        let mut out = alloc::vec![
            0.0,
            -0.0,
            1.0,
            -1.5,
            f64::MIN_POSITIVE,
            f64::MAX,
            -f64::MAX,
            5e-324,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ];
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        for i in 0..3000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let e = match i % 4 {
                0 => (x >> 52) & 0x7ff,
                1 => (x >> 52) & 0x3f,
                2 => 0x7fe - ((x >> 52) & 0x3f),
                _ => 1023 - 32 + ((x >> 52) & 0x3f),
            };
            out.push(f64::from_bits(x & (1 << 63 | ((1 << 52) - 1)) | e << 52));
        }
        out
    }

    fn same(soft: F128, hard: f64) -> bool {
        match hard.is_nan() {
            true => soft.is_nan(),
            false => soft.image(Format::F64) as u64 == hard.to_bits(),
        }
    }

    fn same32(soft: F128, hard: f32) -> bool {
        match hard.is_nan() {
            true => soft.is_nan(),
            false => soft.image(Format::F32) as u32 == hard.to_bits(),
        }
    }

    #[test]
    fn arm_and_sse_nan_rules() {
        let arm = Format::F32.with_nan_rules(NanRules::Arm);
        let (one, zero, inf) = (F128::ONE, F128::ZERO, F128::INFINITY);
        let img = |i: u32| F128::from_image(u128::from(i), arm);
        let bits = |v: F128| v.image(arm) as u32;
        let (q, q2, s) = (img(0x7fc9_1800), img(0x7fc4_d000), img(0x7fab_3800));
        assert_eq!(bits(q.add(s, arm)), 0x7feb_3800);
        assert_eq!(bits(q.mul_add(one, q2, arm)), 0x7fc4_d000);
        assert_eq!(bits(zero.mul_add(inf, q, arm)), 0x7fc0_0000);
        assert_eq!(bits(s.integral_in(F128::floor, arm)), 0x7feb_3800);
        let sse = Format::F64.with_nan_rules(NanRules::Sse);
        let img = |i: u64| F128::from_image(u128::from(i), sse);
        let bits = |v: F128| v.image(sse) as u64;
        let (q, s) = (img(0x7ff9_2300_0000_0000), img(0x7ff5_6700_0000_0000));
        assert_eq!(bits(zero.div(zero, sse)), 0xfff8_0000_0000_0000);
        assert_eq!(bits(q.add(s, sse)), 0x7ff9_2300_0000_0000);
        assert_eq!(bits(s.integral_in(F128::floor, sse)), 0x7ff5_6700_0000_0000);
        assert_eq!(bits(one.mul_add(one, s, sse)), 0x7ff5_6700_0000_0000);
        assert_eq!(bits(zero.mul_add(inf, q, sse)), 0xfff8_0000_0000_0000);
        let sse32 = Format::F32.with_nan_rules(NanRules::Sse);
        let s32 = F128::from_image(0x7fab_3800, sse32);
        assert_eq!(one.mul_add(one, s32, sse32).image(sse32), 0x7feb_3800);
    }

    #[test]
    fn compiler_rt_and_x87_nan_rules() {
        let rt = Format::F128.with_nan_rules(NanRules::CompilerRt);
        let (one, zero) = (F128::ONE, F128::ZERO);
        let q = F128::from_image(0x7fff_8123_4000_0000 << 64, rt);
        let s = F128::from_image(0x7fff_0567_8000_0000 << 64, rt);
        let bits = |v: F128| v.image(rt) >> 64;
        assert_eq!(bits(zero.div(zero, rt)), 0x7fff_8000_0000_0000);
        assert_eq!(bits(s.add(q, rt)), 0x7fff_8567_8000_0000);
        assert_eq!(bits(one.sub(q, rt)), 0xffff_8123_4000_0000);
        assert_eq!(bits(s.sqrt(rt)), 0x7fff_8000_0000_0000);
        assert_eq!(bits(s.integral_in(F128::floor, rt)), 0x7fff_0567_8000_0000);
        assert_eq!(bits(one.mul_add(one, s, rt)), 0x7fff_0567_8000_0000);
        assert_eq!(bits(one.rem_in(zero, rt)), 0x7fff_8000_0000_0000);
        let x87 = Format::F80.with_nan_rules(NanRules::X87);
        let q = F128::from_image(0x7fff_c091_a000_0000_0000, x87);
        let s = F128::from_image(0x7fff_82b3_c000_0000_0000, x87);
        let bits = |v: F128| v.image(x87);
        assert_eq!(bits(zero.div(zero, x87)), 0xffff_c000_0000_0000_0000);
        assert_eq!(bits(s.add(q, x87)), 0x7fff_c091_a000_0000_0000);
        assert_eq!(bits(s.div(q, x87)), 0x7fff_c091_a000_0000_0000);
        assert_eq!(bits(one.sub(q, x87)), 0x7fff_c091_a000_0000_0000);
        assert_eq!(bits(s.sqrt(x87)), 0x7fff_c2b3_c000_0000_0000);
        assert_eq!(
            bits(zero.mul_add(F128::INFINITY, one, x87)),
            0x7fff_c000_0000_0000_0000
        );
    }

    #[test]
    fn binary64_and_binary32_operations_match_the_hardware() {
        let s = samples();
        let fm = Format::F64;
        for w in s.windows(3) {
            let (a, b, c) = (w[0], w[1], w[2]);
            let (x, y, z) = (f(a), f(b), f(c));
            assert!(same(x.add(y, fm), a + b), "{a:e} + {b:e}");
            assert!(same(x.sub(y, fm), a - b), "{a:e} - {b:e}");
            assert!(same(x.mul(y, fm), a * b), "{a:e} * {b:e}");
            assert!(same(x.div(y, fm), a / b), "{a:e} / {b:e}");
            assert!(same(x % y, crate::math::fmod(a, b)), "{a:e} % {b:e}");
            assert!(
                same(x.mul_add(y, z, fm), crate::math::fma(a, b, c)),
                "fma {a:e} {b:e} {c:e}"
            );
            assert!(same(x.sqrt(fm), crate::math::sqrt(a)), "sqrt {a:e}");
            assert!(same(x.floor(), crate::math::floor(a)) && same(x.ceil(), crate::math::ceil(a)));
            assert!(
                same(x.trunc(), crate::math::trunc(a)) && same(x.round(), crate::math::round(a))
            );
            assert_eq!(x.compare(y), a.partial_cmp(&b));
            assert!(same32(x.to_format(Format::F32), a as f32), "{a:e} as f32");
            let (a, b, c) = (a as f32, b as f32, c as f32);
            let (x, y, z) = (f(a.into()), f(b.into()), f(c.into()));
            let fs = Format::F32;
            assert!(same32(x.add(y, fs), a + b) && same32(x.sub(y, fs), a - b));
            assert!(same32(x.mul(y, fs), a * b) && same32(x.div(y, fs), a / b));
            assert!(same32(x.mul_add(y, z, fs), crate::math::fmaf(a, b, c)));
            assert!(same32(x.sqrt(fs), crate::math::sqrtf(a)));
        }
    }

    #[test]
    fn integers_convert_with_one_rounding() {
        let mut x = 0x2545_f491_4f6c_dd1du64;
        for i in 0..2000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let v = (i128::from(x) << 64 | i128::from(x.rotate_left(17))) >> (i % 127);
            assert_eq!(F128::from_i128(v, Format::F64).to_f64(), v as f64, "{v}");
            let img = F128::from_i128(v, Format::F32).image(Format::F32) as u32;
            assert_eq!(img, (v as f32).to_bits(), "{v}");
            if v.unsigned_abs() >> 113 == 0 {
                let back = F128::from_i128(v, Format::F128).to_big();
                assert_eq!(back.and_then(|b| b.to_i128()), Some(v));
            }
        }
        let two64p1 = BigInt::from_i128(1).shl(64).add(&BigInt::from_i128(1));
        assert_eq!(
            F128::from_big(&two64p1, Format::F128).to_bits(),
            0x403f0000000000000001000000000000
        );
        assert_eq!(
            F128::from_big(&two64p1, Format::F64).to_f64(),
            18446744073709551616.0
        );
        assert_eq!(
            F128::from_big(&two64p1, Format::F80).image(Format::F80),
            0x403f8000000000000000
        );
        let huge = BigInt::from_i128(1).shl(20000);
        assert!(F128::from_big(&huge, Format::F128).is_infinite());
        assert_eq!(f(-3.75).to_big(), Some(BigInt::from_i128(-3)));
        assert_eq!(f(f64::NAN).to_big(), None);
        let big = f(1e300).to_big().unwrap();
        assert_eq!(F128::from_big(&big, Format::F64).to_f64(), 1e300);
    }

    #[test]
    fn decimal_literals_round_as_correctly_rounded_parsing_does() {
        let mut x = 0x5851_f42d_4c95_7f2du64;
        let mut s = alloc::string::String::new();
        for i in 0..3000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            s.clear();
            let digits = 1 + (x % 40) as usize;
            for k in 0..digits {
                s.push(char::from(b'0' + ((x >> (k % 60)) % 10) as u8));
                if k == (x >> 7) as usize % digits {
                    s.push('.');
                }
            }
            let e = ((x >> 20) % 700) as i64 - 350 + if i % 5 == 0 { -40 } else { 0 };
            s.push_str(&alloc::format!("e{e}"));
            let want64 = s.parse::<f64>().unwrap();
            assert_eq!(dec(&s, Format::F64), u128::from(want64.to_bits()), "{s}");
            let want32 = s.parse::<f32>().unwrap();
            assert_eq!(dec(&s, Format::F32), u128::from(want32.to_bits()), "{s}");
        }
        assert_eq!(F128::from_decimal("1e", Format::F64), None);
        assert_eq!(F128::from_decimal(".", Format::F64), None);
        assert_eq!(dec("0.000e99999", Format::F64), 0);
    }

    #[test]
    fn rounding_breaks_ties_to_even_and_handles_the_range_edges() {
        let h = |v: f64| f(v).image(Format::F16);
        // binary16: the ties between neighbors, the largest finite value and
        // the overflow tie, the subnormal ties, and the half of the least
        // subnormal, which rounds to zero.
        assert_eq!((h(2049.0), h(2051.0)), (0x6800, 0x6802));
        assert_eq!(
            (h(65519.0), h(65520.0), h(-65520.0)),
            (0x7bff, 0x7c00, 0xfc00)
        );
        let sub = |k: f64| h(k * crate::math::ldexp(1.0, -25));
        assert_eq!((sub(1.0), sub(3.0), sub(1.0 + 1e-6)), (0, 2, 1));
        assert_eq!(
            F128::from_image(1, Format::F16).to_f64(),
            crate::math::ldexp(1.0, -24)
        );
        // binary128: the largest value, the overflow at half its last place,
        // and the least subnormal.
        let max = 0x7ffeffffffffffffffffffffffffffff;
        assert_eq!(
            dec("1.18973149535723176508575932662800702e4932", Format::F128),
            max
        );
        let half_ulp = F128::from_bits(0x7f8e0000000000000000000000000000);
        let fm = Format::F128;
        assert!(F128::from_bits(max).add(half_ulp, fm).is_infinite());
        assert_eq!(dec("4e-4966", fm), 1);
        assert_eq!(
            (
                dec("3.3e-4966", fm),
                dec("3.2e-4966", fm),
                dec("1e-4966", fm)
            ),
            (1, 0, 0)
        );
        assert_eq!(dec("1e4933", fm), 0x7fff0000000000000000000000000000);
        // x87 extended: the least subnormal 2^-16445, and the ties at half of
        // it and at three halves of it.
        let f80 = |bits: u128| F128::from_bits(bits).image(Format::F80);
        assert_eq!(F128::from_image(1, Format::F80).to_bits(), 1 << 49);
        assert_eq!((f80(1 << 49), f80(1 << 48), f80(3 << 48)), (1, 0, 2));
        assert_eq!(
            f80(0x3ffd5555555555555555555555555555),
            0x3ffdaaaaaaaaaaaaaaab
        );
    }

    #[test]
    fn binary128_and_extended_results_round_once() {
        let fm = Format::F128;
        let third = F128::ONE.div(F128::from_i128(3, fm), fm);
        assert_eq!(third.to_bits(), 0x3ffd5555555555555555555555555555);
        let third80 = F128::ONE.div(F128::from_i128(3, fm), Format::F80);
        assert_eq!(third80.image(Format::F80), 0x3ffdaaaaaaaaaaaaaaab);
        let tenth = F128::from_decimal("0.1", fm).unwrap();
        assert_eq!(tenth.to_bits(), 0x3ffb999999999999999999999999999a);
        let sum = tenth.add(F128::from_decimal("0.2", fm).unwrap(), fm);
        assert_eq!(sum.to_bits(), 0x3ffd3333333333333333333333333334);
        assert_eq!(sum.image(Format::F64), 0x3fd3333333333333);
        assert_eq!(dec("7.038531e-26", Format::F32), 0x15ae43fd);
        let two = F128::from_i128(2, fm);
        assert_eq!(two.sqrt(fm).to_bits(), 0x3fff6a09e667f3bcc908b2fb1366ea95);
        assert_eq!(
            two.sqrt(Format::F80).image(Format::F80),
            0x3fffb504f333f9de6484
        );
        let three = F128::from_i128(3, fm).sqrt(fm);
        assert_eq!(three.to_bits(), 0x3fffbb67ae8584caa73b25742d7078b8);
        // (1 + 2^-112)(1 - 2^-112) - 1 is -2^-224 fused, 0 when the product rounds.
        let a = F128::from_bits(0x3fff0000000000000000000000000001);
        let b = F128::ONE.sub(F128::from_bits(0x3f8f0000000000000000000000000000), fm);
        assert_eq!(
            a.mul_add(b, -F128::ONE, fm).to_bits(),
            0xbf1f0000000000000000000000000000
        );
        assert_eq!(a.mul(b, fm).sub(F128::ONE, fm), F128::ZERO);
        let hex = F128::from_hex(b"1", b"5555555555555555555555555555", -2, fm);
        assert_eq!(hex.to_bits(), 0x3ffd5555555555555555555555555555);
        assert_eq!(
            F128::from_hex(b"1", b"00000000000000000000000000008", 0, fm),
            F128::ONE
        );
        assert_eq!(
            F128::from_hex(b"1", b"00000000000000000000000000018", 0, fm).to_bits(),
            0x3fff0000000000000000000000000002
        );
        // The remainders are exact, also across a wide exponent gap.
        let seven = F128::from_i128(7, fm);
        assert_eq!(
            (seven % third).to_bits(),
            0x3f8fc000000000000000000000000000
        );
        let e4000 = F128::from_decimal("1e4000", fm).unwrap();
        assert_eq!(e4000 % seven, F128::ZERO);
        let r = e4000 % tenth;
        assert_eq!(r.to_bits(), 0x3ffaab905450cc29722be6e00d539cf8);
        assert_eq!(-e4000 % seven, -F128::ZERO);
    }

    #[test]
    fn nans_propagate_quieted_and_zeros_keep_their_signs() {
        let fm = Format::F64;
        let snan = f(f64::from_bits(0x7ff0_0000_0000_0001));
        let qnan = f(f64::from_bits(0xfff8_0000_0000_0002));
        let one = F128::ONE;
        let r = snan.add(one, fm);
        assert!(r.is_nan() && r.to_bits() & QUIET != 0);
        assert_eq!(r.to_bits() & FRAC_MASK, QUIET | 1 << 60);
        assert_eq!(one.mul(qnan, fm), qnan);
        assert_eq!(qnan.add(snan, fm), qnan);
        assert_eq!(F128::INFINITY.sub(F128::INFINITY, fm), F128::NAN);
        assert_eq!(F128::ZERO.div(F128::ZERO, fm), F128::NAN);
        assert_eq!((-one).sqrt(fm), F128::NAN);
        assert_eq!(snan.to_format(Format::F32).image(Format::F32), 0x7f80_0001);
        assert_eq!(
            f(f64::from_bits(0x7ff0_0000_2000_0000)).image(Format::F32),
            0x7f80_0001
        );
        assert_eq!((-snan).image(fm), 0xfff0_0000_0000_0001);
        let (pz, nz) = (F128::ZERO, -F128::ZERO);
        assert_eq!(nz.add(nz, fm), nz);
        assert_eq!(nz.add(pz, fm), pz);
        assert_eq!(one.sub(one, fm), pz);
        assert_eq!(nz.mul(f(5.0), fm), nz);
        assert_eq!(nz.sqrt(fm), nz);
        assert_eq!(f(-0.25).ceil(), nz);
        assert_eq!(f(-0.5).round(), f(-1.0));
        assert!(nz.eq_value(pz) && !qnan.eq_value(qnan));
        assert_eq!(f(f64::NAN).min(one), one);
    }
}
