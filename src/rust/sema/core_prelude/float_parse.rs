/// Reads decimal numbers as the nearest floating-point number, the even one of two (IEEE 754,
/// 5.12.2).
mod __float_parse {
    use crate::__big::Big;
    use crate::__num_parse::after_digits;
    use crate::cmp::Ordering;
    use crate::num::ParseFloatError;
    use crate::option::Option::{self, None, Some};
    use crate::result::Result::{self, Err, Ok};
    use crate::str::FromStr;

    /// A number `digits * 10^exp` without a sign.
    struct Decimal<'a> {
        whole: &'a [u8],
        fraction: &'a [u8],
        exp: i64,
    }

    impl<'a> Decimal<'a> {
        fn new(text: &'a [u8]) -> Option<Decimal<'a>> {
            let mut rest = after_digits(text);
            let whole = &text[..text.len() - rest.len()];
            let mut fraction = &text[..0];
            if let [b'.', after @ ..] = rest {
                rest = after_digits(after);
                fraction = &after[..after.len() - rest.len()];
            }
            let exp = match rest {
                _ if whole.is_empty() && fraction.is_empty() => return None,
                [] => 0,
                [b'e' | b'E', exp @ ..] => exponent(exp)?,
                _ => return None,
            };
            Some(Decimal { whole, fraction, exp: exp.saturating_sub(fraction.len() as i64) })
        }

        /// The digits from the first one on that is not zero.
        fn digits(&self) -> impl Iterator<Item = u8> {
            let digits = self.whole.iter().chain(self.fraction).map(|c| c - b'0');
            digits.skip_while(|digit| *digit == 0)
        }
    }

    fn exponent(text: &[u8]) -> Option<i64> {
        let (digits, sign) = match text {
            [b'-', rest @ ..] => (rest, -1),
            [b'+', rest @ ..] => (rest, 1),
            _ => (text, 1),
        };
        if digits.is_empty() || !after_digits(digits).is_empty() {
            return None;
        }
        let next = |n: i64, c: &u8| n.saturating_mul(10).saturating_add((c - b'0') as i64);
        Some(digits.iter().fold(0, next) * sign)
    }

    /// The finite numbers of a type are `mant * 2^exp`, where `mant` has at most `mant_bits`
    /// bits and `exp` is `min_exp` or more.
    struct Format {
        mant_bits: i32,
        min_exp: i32,
    }

    /// `mant * 2^exp`, where the highest bit of `mant` is set, or up to `off` units more, that
    /// excluded unless it is zero.
    struct Near {
        mant: u128,
        off: u128,
        exp: i32,
    }

    /// `5^(2^k)` as [`Near`], the first six without a rest.
    const UP: [(u128, i32); 9] = [
        (0xa0000000000000000000000000000000, -125),
        (0xc8000000000000000000000000000000, -123),
        (0x9c400000000000000000000000000000, -118),
        (0xbebc2000000000000000000000000000, -109),
        (0x8e1bc9bf040000000000000000000000, -90),
        (0x9dc5ada82b70b59df020000000000000, -53),
        (0xc2781f49ffcfa6d53cbf6b71c76b25fb, 21),
        (0x93ba47c980e98cdfc66f336c36b10137, 170),
        (0xaa7eebfb9df9de8dddbb901b98feeab7, 467),
    ];
    const EXACT_UP: usize = 6;
    /// `5^-(2^k)`.
    const DOWN: [(u128, i32); 9] = [
        (0xcccccccccccccccccccccccccccccccc, -130),
        (0xa3d70a3d70a3d70a3d70a3d70a3d70a3, -132),
        (0xd1b71758e219652bd3c36113404ea4a8, -137),
        (0xabcc77118461cefcfdc20d2b36ba7c3d, -146),
        (0xe69594bec44de15b4c2ebe687989a9b3, -165),
        (0xcfb11ead453994ba67de18eda5814af2, -202),
        (0xa87fea27a539e9a53f2398d747b36224, -276),
        (0xddd0467c64bce4a0ac7cb3f6d05ddbde, -425),
        (0xc0314325637a1939fa911155fefb5308, -722),
    ];

    /// The upper and the lower half of the product.
    fn product(a: u128, b: u128) -> (u128, u128) {
        let halves = |n: u128| (n >> 64, n & u64::MAX as u128);
        let ((a1, a0), (b1, b0)) = (halves(a), halves(b));
        let low = a0 * b0;
        let (up, mid) = halves(a1 * b0 + (low >> 64));
        let mid = a0 * b1 + mid;
        (a1 * b1 + up + (mid >> 64), a.wrapping_mul(b))
    }

    impl Near {
        /// `digits * 10^exp`, of which `digits` is all or the start.
        fn new(digits: u64, exp: i32, is_all: bool) -> Near {
            let shift = digits.leading_zeros() + 64;
            let off = if is_all { 0 } else { 1 << shift };
            let mut all = Near { mant: (digits as u128) << shift, off, exp: exp - shift as i32 };
            let powers = if exp < 0 { &DOWN } else { &UP };
            for (k, &(power, power_exp)) in powers.iter().enumerate() {
                if exp.unsigned_abs() >> k & 1 != 0 {
                    all.times(power, power_exp, exp > 0 && k < EXACT_UP);
                }
            }
            all
        }
        fn times(&mut self, power: u128, exp: i32, is_exact: bool) {
            let (high, low) = product(self.mant, power);
            // What is cut off here, and what is missing in either factor.
            let mut off = (low != 0) as u128;
            if !is_exact {
                off += 1;
            }
            if self.off > 0 {
                off += product(self.off, power).0 + 2;
            }
            let shift = high.leading_zeros();
            self.mant = high << shift | if shift > 0 { low >> 127 } else { 0 };
            self.off = off << shift;
            self.exp += exp + 128 - shift as i32;
        }
    }

    /// The first digits of a decimal number, `digits * 10^exp`, and whether these are all.
    struct Start {
        digits: u64,
        exp: i64,
        is_all: bool,
    }

    impl Decimal<'_> {
        fn start(&self) -> Start {
            // 10^19 has 64 bits.
            const MAX: usize = 19;
            let (mut digits, mut others, mut is_all) = (0, 0, true);
            self.digits().enumerate().for_each(|(i, digit)| {
                if i < MAX {
                    digits = digits * 10 + digit as u64;
                } else {
                    others += 1;
                    is_all &= digit == 0;
                }
            });
            Start { digits, exp: self.exp.saturating_add(others), is_all }
        }
    }

    impl Format {
        /// The bits of the nearest number of the format, or those of one that is too large.
        fn nearest(&self, decimal: &Decimal<'_>, start: Start) -> u64 {
            // Outside of these all numbers are too large, or round to zero.
            if start.digits == 0 || start.exp < -350 {
                return 0;
            }
            if start.exp > 310 {
                return u64::MAX;
            }
            let near = Near::new(start.digits, start.exp as i32, start.is_all);
            let exp = (near.exp + 128 - self.mant_bits).max(self.min_exp);
            // So many bits are cut off, which are less than half of a unit if they are more
            // than those of `near.mant` and one.
            let cut = (exp - near.exp) as u32;
            if cut > 129 {
                return 0;
            }
            let mant = near.mant.checked_shr(cut).unwrap_or(0) as u64;
            let half = 1u128.checked_shl(cut - 1);
            let part = near.mant & half.map_or(u128::MAX, |half| half | (half - 1));
            let (least, most) = (part, part.checked_add(near.off));
            let is_up = match half {
                Some(half) if least > half => true,
                Some(half) if near.off > 0 && most.is_some_and(|most| most <= half) => false,
                Some(half) if near.off == 0 && least != half => false,
                None if most.is_some() => false,
                _ => self.is_past_middle(decimal, mant, exp),
            };
            // The next exponent follows the largest mantissa.
            mant + is_up as u64 + (((exp - self.min_exp) as u64) << (self.mant_bits - 1))
        }

        /// Whether the decimal number rounds up from `mant * 2^exp`: it is past the middle to
        /// the next number, or there and `mant` is odd.
        fn is_past_middle(&self, decimal: &Decimal<'_>, mant: u64, exp: i32) -> bool {
            // No middle between two numbers has more digits.
            const MAX: usize = 768;
            let mut left = Big::<84>::new(0);
            let (mut others, mut has_rest) = (0, false);
            for (i, digit) in decimal.digits().enumerate() {
                if i < MAX {
                    left.mul_add(10, digit as u32);
                } else {
                    others += 1;
                    has_rest |= digit != 0;
                }
            }
            if has_rest {
                // Another digit stands for all that follow.
                left.mul_add(10, 1);
                others -= 1;
            }
            let power = (decimal.exp + others) as i32;
            let mut right = Big::<84>::new(2 * mant + 1);
            let small = if power < 0 { &mut right } else { &mut left };
            small.mul_pow5(power.unsigned_abs() as usize);
            // What is left are powers of two.
            let shift = power - (exp - 1);
            let small = if shift < 0 { &mut right } else { &mut left };
            small.shl(shift.unsigned_abs() as usize);
            match left.cmp(&right) {
                Ordering::Equal => mant & 1 == 1,
                order => order.is_gt(),
            }
        }
    }

    macro_rules! floats {
        ($($t:ident $bits:ident $format:expr, [$($power:literal)*];)*) => {$(
            impl FromStr for $t {
                type Err = ParseFloatError;
                fn from_str(src: &str) -> Result<$t, ParseFloatError> {
                    const FORMAT: Format = $format;
                    /// The powers of ten that the type has.
                    const POWERS: &[$t] = &[$($power),*];
                    let (text, is_negative) = match src.as_bytes() {
                        [b'-', rest @ ..] => (rest, true),
                        [b'+', rest @ ..] => (rest, false),
                        text => (text, false),
                    };
                    let is = |name: &str| text.eq_ignore_ascii_case(name.as_bytes());
                    let value = if let Some(decimal) = Decimal::new(text) {
                        let start = decimal.start();
                        let has_digits = start.is_all && start.digits >> FORMAT.mant_bits == 0;
                        let power = POWERS.get(start.exp.unsigned_abs() as usize);
                        match power.filter(|_| has_digits) {
                            // One operation with exact operands rounds once.
                            Some(power) if start.exp < 0 => start.digits as $t / power,
                            Some(power) => start.digits as $t * power,
                            None => {
                                let bits = FORMAT.nearest(&decimal, start);
                                $t::from_bits(bits.min($t::INFINITY.to_bits() as u64) as $bits)
                            }
                        }
                    } else if is("inf") || is("infinity") {
                        $t::INFINITY
                    } else if is("nan") {
                        $t::NAN
                    } else {
                        return Err(ParseFloatError::__for(src));
                    };
                    Ok(if is_negative { -value } else { value })
                }
            }
        )*};
    }
    floats! {
        f32 u32 Format { mant_bits: 24, min_exp: -149 },
            [1e0 1e1 1e2 1e3 1e4 1e5 1e6 1e7 1e8 1e9 1e10];
        f64 u64 Format { mant_bits: 53, min_exp: -1074 },
            [1e0 1e1 1e2 1e3 1e4 1e5 1e6 1e7 1e8 1e9 1e10 1e11 1e12 1e13 1e14 1e15 1e16 1e17 1e18
             1e19 1e20 1e21 1e22];
    }
}
