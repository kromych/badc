#[track_caller]
const fn __positive_log(log: crate::option::Option<u32>) -> u32 {
    match log {
        crate::option::Option::Some(n) => n,
        crate::option::Option::None => panic!("argument of integer logarithm must be positive"),
    }
}

macro_rules! impl_int_pow {
    ($($t:ty)*) => {$(
        impl $t {
            #[rustc_inherit_overflow_checks]
            pub const fn pow(self, exp: u32) -> $t {
                if !crate::intrinsics::overflow_checks() {
                    return self.wrapping_pow(exp);
                }
                match self.checked_pow(exp) {
                    crate::option::Option::Some(n) => n,
                    crate::option::Option::None => panic!("attempt to exponentiate with overflow"),
                }
            }
            pub const fn overflowing_pow(self, mut exp: u32) -> ($t, bool) {
                let mut base = self;
                let mut acc: $t = 1;
                let mut overflowed = false;
                while exp > 0 {
                    if (exp & 1) == 1 {
                        let (r, o) = acc.overflowing_mul(base);
                        acc = r;
                        overflowed = overflowed | o;
                    }
                    exp >>= 1;
                    if exp > 0 {
                        let (r, o) = base.overflowing_mul(base);
                        base = r;
                        overflowed = overflowed | o;
                    }
                }
                (acc, overflowed)
            }
            pub const fn wrapping_pow(self, exp: u32) -> $t {
                self.overflowing_pow(exp).0
            }
            pub const fn checked_pow(self, exp: u32) -> crate::option::Option<$t> {
                let (r, overflowed) = self.overflowing_pow(exp);
                if overflowed { crate::option::Option::None } else { crate::option::Option::Some(r) }
            }
            #[track_caller]
            pub const fn strict_add(self, rhs: $t) -> $t {
                let (r, overflowed) = self.overflowing_add(rhs);
                if overflowed { panic!("attempt to add with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_sub(self, rhs: $t) -> $t {
                let (r, overflowed) = self.overflowing_sub(rhs);
                if overflowed { panic!("attempt to subtract with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_mul(self, rhs: $t) -> $t {
                let (r, overflowed) = self.overflowing_mul(rhs);
                if overflowed { panic!("attempt to multiply with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_div(self, rhs: $t) -> $t {
                let (r, overflowed) = self.overflowing_div(rhs);
                if overflowed { panic!("attempt to divide with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_rem(self, rhs: $t) -> $t {
                let (r, overflowed) = self.overflowing_rem(rhs);
                if overflowed { panic!("attempt to calculate the remainder with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_shl(self, rhs: u32) -> $t {
                let (r, overflowed) = self.overflowing_shl(rhs);
                if overflowed { panic!("attempt to shift left with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_shr(self, rhs: u32) -> $t {
                let (r, overflowed) = self.overflowing_shr(rhs);
                if overflowed { panic!("attempt to shift right with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_neg(self) -> $t {
                let (r, overflowed) = self.overflowing_neg();
                if overflowed { panic!("attempt to negate with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_pow(self, exp: u32) -> $t {
                let (r, overflowed) = self.overflowing_pow(exp);
                if overflowed { panic!("attempt to exponentiate with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_div_euclid(self, rhs: $t) -> $t {
                let (r, overflowed) = self.overflowing_div_euclid(rhs);
                if overflowed { panic!("attempt to divide with overflow") }
                r
            }
            #[track_caller]
            pub const fn strict_rem_euclid(self, rhs: $t) -> $t {
                let (r, overflowed) = self.overflowing_rem_euclid(rhs);
                if overflowed { panic!("attempt to calculate the remainder with overflow") }
                r
            }
            #[track_caller]
            pub const fn ilog2(self) -> u32 {
                __positive_log(self.checked_ilog2())
            }
            #[track_caller]
            pub const fn ilog10(self) -> u32 {
                __positive_log(self.checked_ilog10())
            }
            #[track_caller]
            pub const fn ilog(self, base: $t) -> u32 {
                assert!(base >= 2, "base of integer logarithm must be at least 2");
                __positive_log(self.checked_ilog(base))
            }
        }
    )*};
}
impl_int_pow!(u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize);

macro_rules! impl_uint_ext {
    ($t:ty, $s:ty, $bits:expr, $bytes:expr) => {
        impl $t {
            #[track_caller]
            pub const fn wrapping_div(self, rhs: $t) -> $t {
                self / rhs
            }
            #[track_caller]
            pub const fn wrapping_rem(self, rhs: $t) -> $t {
                self % rhs
            }
            pub const fn wrapping_add_signed(self, rhs: $s) -> $t {
                self.wrapping_add(rhs as $t)
            }
            pub const fn checked_add_signed(self, rhs: $s) -> crate::option::Option<$t> {
                let (res, overflowed) = self.overflowing_add(rhs as $t);
                if overflowed == (rhs < 0) {
                    crate::option::Option::Some(res)
                } else {
                    crate::option::Option::None
                }
            }
            pub const fn saturating_add_signed(self, rhs: $s) -> $t {
                match self.checked_add_signed(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => if rhs < 0 { 0 } else { <$t>::MAX },
                }
            }
            pub const fn overflowing_add_signed(self, rhs: $s) -> ($t, bool) {
                let (res, overflowed) = self.overflowing_add(rhs as $t);
                (res, overflowed != (rhs < 0))
            }
            #[track_caller]
            pub const fn strict_add_signed(self, rhs: $s) -> $t {
                match self.checked_add_signed(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => panic!("attempt to add with overflow"),
                }
            }
            pub const fn wrapping_sub_signed(self, rhs: $s) -> $t {
                self.wrapping_sub(rhs as $t)
            }
            pub const fn checked_sub_signed(self, rhs: $s) -> crate::option::Option<$t> {
                let (res, overflowed) = self.overflowing_sub(rhs as $t);
                if overflowed == (rhs < 0) {
                    crate::option::Option::Some(res)
                } else {
                    crate::option::Option::None
                }
            }
            pub const fn overflowing_sub_signed(self, rhs: $s) -> ($t, bool) {
                let (res, overflowed) = self.overflowing_sub(rhs as $t);
                (res, overflowed != (rhs < 0))
            }
            pub const fn saturating_sub_signed(self, rhs: $s) -> $t {
                match self.checked_sub_signed(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => if rhs < 0 { <$t>::MAX } else { 0 },
                }
            }
            #[track_caller]
            pub const fn strict_sub_signed(self, rhs: $s) -> $t {
                match self.checked_sub_signed(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => panic!("attempt to subtract with overflow"),
                }
            }
            pub const fn checked_signed_diff(self, rhs: $t) -> crate::option::Option<$s> {
                let res = self.wrapping_sub(rhs) as $s;
                let overflow = (self >= rhs) == (res < 0);
                if overflow {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(res)
                }
            }
            #[rustc_inherit_overflow_checks]
            pub const fn next_multiple_of(self, rhs: $t) -> $t {
                let r = self % rhs;
                if r == 0 { self } else { self + (rhs - r) }
            }
            pub const fn checked_next_multiple_of(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 {
                    return crate::option::Option::None;
                }
                let r = self % rhs;
                if r == 0 {
                    crate::option::Option::Some(self)
                } else {
                    self.checked_add(rhs - r)
                }
            }
            pub const fn wrapping_shl(self, rhs: u32) -> $t {
                self << (rhs & (($bits as u32) - 1))
            }
            pub const fn wrapping_shr(self, rhs: u32) -> $t {
                self >> (rhs & (($bits as u32) - 1))
            }
            pub const fn checked_shl(self, rhs: u32) -> crate::option::Option<$t> {
                if rhs < ($bits as u32) { crate::option::Option::Some(self << rhs) } else { crate::option::Option::None }
            }
            pub const fn checked_shr(self, rhs: u32) -> crate::option::Option<$t> {
                if rhs < ($bits as u32) { crate::option::Option::Some(self >> rhs) } else { crate::option::Option::None }
            }
            pub const fn checked_div(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 { crate::option::Option::None } else { crate::option::Option::Some(self / rhs) }
            }
            pub const fn checked_rem(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 { crate::option::Option::None } else { crate::option::Option::Some(self % rhs) }
            }
            pub const fn checked_mul(self, rhs: $t) -> crate::option::Option<$t> {
                if self == 0 || rhs == 0 {
                    crate::option::Option::Some(0)
                } else if self > (<$t>::MAX / rhs) {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self * rhs)
                }
            }
            pub const fn saturating_mul(self, rhs: $t) -> $t {
                match self.checked_mul(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => <$t>::MAX,
                }
            }
            #[track_caller]
            pub const fn saturating_div(self, rhs: $t) -> $t {
                self / rhs
            }
            pub const fn midpoint(self, rhs: $t) -> $t {
                ((self ^ rhs) >> 1) + (self & rhs)
            }
            pub const fn overflowing_add(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_add(rhs);
                (r, r < self)
            }
            pub const fn overflowing_sub(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_sub(rhs);
                (r, self < rhs)
            }
            #[rustc_const_unstable(feature = "const_unsigned_bigint_helpers")]
            pub const fn carrying_add(self, rhs: $t, carry: bool) -> ($t, bool) {
                let (a, b) = self.overflowing_add(rhs);
                let (c, d) = a.overflowing_add(carry as $t);
                (c, b | d)
            }
            #[rustc_const_unstable(feature = "const_unsigned_bigint_helpers")]
            pub const fn borrowing_sub(self, rhs: $t, borrow: bool) -> ($t, bool) {
                let (a, b) = self.overflowing_sub(rhs);
                let (c, d) = a.overflowing_sub(borrow as $t);
                (c, b | d)
            }
            pub const fn overflowing_mul(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_mul(rhs);
                let ov = self != 0 && rhs != 0 && (self > (<$t>::MAX / rhs));
                (r, ov)
            }
            #[track_caller]
            pub const fn overflowing_div(self, rhs: $t) -> ($t, bool) {
                (self / rhs, false)
            }
            #[track_caller]
            pub const fn overflowing_rem(self, rhs: $t) -> ($t, bool) {
                (self % rhs, false)
            }
            #[track_caller]
            pub const fn overflowing_div_euclid(self, rhs: $t) -> ($t, bool) {
                (self / rhs, false)
            }
            #[track_caller]
            pub const fn overflowing_rem_euclid(self, rhs: $t) -> ($t, bool) {
                (self % rhs, false)
            }
            pub const fn overflowing_neg(self) -> ($t, bool) {
                (self.wrapping_neg(), self != 0)
            }
            pub const fn overflowing_shl(self, rhs: u32) -> ($t, bool) {
                (self.wrapping_shl(rhs), rhs >= <$t>::BITS)
            }
            pub const fn overflowing_shr(self, rhs: u32) -> ($t, bool) {
                (self.wrapping_shr(rhs), rhs >= <$t>::BITS)
            }
            pub const fn unbounded_shl(self, rhs: u32) -> $t {
                if rhs < <$t>::BITS { self << rhs } else { 0 }
            }
            pub const fn unbounded_shr(self, rhs: u32) -> $t {
                if rhs < <$t>::BITS { self >> rhs } else { 0 }
            }
            pub const fn saturating_pow(self, exp: u32) -> $t {
                match self.checked_pow(exp) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => <$t>::MAX,
                }
            }
            #[track_caller]
            pub const fn div_ceil(self, rhs: $t) -> $t {
                let q = self / rhs;
                let r = self % rhs;
                if r > 0 { q + 1 } else { q }
            }
            #[track_caller]
            pub const fn div_euclid(self, rhs: $t) -> $t {
                self / rhs
            }
            #[track_caller]
            pub const fn rem_euclid(self, rhs: $t) -> $t {
                self % rhs
            }
            #[track_caller]
            pub const fn wrapping_div_euclid(self, rhs: $t) -> $t {
                self / rhs
            }
            #[track_caller]
            pub const fn wrapping_rem_euclid(self, rhs: $t) -> $t {
                self % rhs
            }
            pub const fn checked_div_euclid(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self / rhs)
                }
            }
            pub const fn checked_rem_euclid(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self % rhs)
                }
            }
            pub const fn is_power_of_two(self) -> bool {
                self != 0 && (self & (self - 1)) == 0
            }
            pub const fn is_multiple_of(self, rhs: $t) -> bool {
                if rhs == 0 {
                    self == 0
                } else {
                    (self % rhs) == 0
                }
            }
            /// `2^n - 1` for the least power of two not below `self`.
            const fn __below_next_power_of_two(self) -> $t {
                if self <= 1 { 0 } else { <$t>::MAX >> (self - 1).leading_zeros() }
            }
            #[rustc_inherit_overflow_checks]
            pub const fn next_power_of_two(self) -> $t {
                self.__below_next_power_of_two() + 1
            }
            pub const fn checked_next_power_of_two(self) -> crate::option::Option<$t> {
                self.__below_next_power_of_two().checked_add(1)
            }
            #[unstable(feature = "wrapping_next_power_of_two")]
            pub const fn wrapping_next_power_of_two(self) -> $t {
                self.__below_next_power_of_two().wrapping_add(1)
            }
            pub const fn to_le(self) -> $t { self }
            pub const fn from_le(x: $t) -> $t { x }
            pub const fn to_be(self) -> $t { self.swap_bytes() }
            pub const fn from_be(x: $t) -> $t { x.swap_bytes() }
            #[inline]
            pub const fn from_le_bytes(bytes: [u8; $bytes]) -> $t {
                let mut v: $t = 0;
                let mut i: usize = 0;
                let n: usize = $bytes;
                while i < n {
                    v |= (bytes[i] as $t) << (i * 8);
                    i += 1;
                }
                v
            }
            #[inline]
            pub const fn from_be_bytes(bytes: [u8; $bytes]) -> $t {
                let mut v: $t = 0;
                let mut i: usize = 0;
                let n: usize = $bytes;
                while i < n {
                    v |= (bytes[i] as $t) << ((n - 1 - i) * 8);
                    i += 1;
                }
                v
            }
            #[inline]
            pub const fn from_ne_bytes(bytes: [u8; $bytes]) -> $t {
                Self::from_le_bytes(bytes)
            }
            #[inline]
            pub const fn cast_signed(self) -> $s {
                self as $s
            }
            pub const fn checked_ilog2(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(<$t>::BITS - 1 - self.leading_zeros())
                }
            }
            pub const fn checked_ilog10(self) -> crate::option::Option<u32> {
                self.checked_ilog(10)
            }
            pub const fn checked_ilog(self, base: $t) -> crate::option::Option<u32> {
                if self == 0 || base < 2 {
                    return crate::option::Option::None;
                }
                let mut rest = self;
                let mut n: u32 = 0;
                while rest >= base {
                    rest /= base;
                    n += 1;
                }
                crate::option::Option::Some(n)
            }
            #[track_caller]
            pub const fn isqrt(self) -> $t {
                if self < 2 {
                    return self;
                }
                let mut x = (1 as $t) << ((self.ilog2() >> 1) + 1);
                loop {
                    let next = (x + self / x) >> 1;
                    if next >= x {
                        return x;
                    }
                    x = next;
                }
            }
            pub const fn count_zeros(self) -> u32 {
                (!self).count_ones()
            }
            pub const fn leading_ones(self) -> u32 {
                (!self).leading_zeros()
            }
            pub const fn trailing_ones(self) -> u32 {
                (!self).trailing_zeros()
            }
            pub const fn isolate_highest_one(self) -> $t {
                self & (((1 as $t) << (($bits as u32) - 1)).wrapping_shr(self.leading_zeros()))
            }
            #[unstable(feature = "uint_carryless_mul")]
            pub const fn carryless_mul(self, rhs: $t) -> $t {
                let mut acc: $t = 0;
                let mut i: u32 = 0;
                while i < ($bits as u32) {
                    if (rhs >> i) & 1 == 1 {
                        acc ^= self << i;
                    }
                    i += 1;
                }
                acc
            }
            pub const fn isolate_lowest_one(self) -> $t {
                self & self.wrapping_neg()
            }
            pub const fn highest_one(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some((($bits as u32) - 1) - self.leading_zeros())
                }
            }
            pub const fn lowest_one(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.trailing_zeros())
                }
            }
            pub const fn abs_diff(self, other: $t) -> $t {
                if self >= other { self - other } else { other - self }
            }
            pub const fn reverse_bits(self) -> $t {
                let mut x = self;
                let mut out: $t = 0;
                let mut i: u32 = 0;
                while i < ($bits as u32) {
                    out = (out << 1) | (x & 1);
                    x >>= 1;
                    i += 1;
                }
                out
            }
        }
    };
}

impl_uint_ext!(u8, i8, 8, 1);
impl_uint_ext!(u16, i16, 16, 2);
impl_uint_ext!(u32, i32, 32, 4);
impl_uint_ext!(u64, i64, 64, 8);
#[cfg(target_pointer_width = "64")]
impl_uint_ext!(usize, isize, 64, 8);
#[cfg(target_pointer_width = "32")]
impl_uint_ext!(usize, isize, 32, 4);
impl_uint_ext!(u128, i128, 128, 16);

macro_rules! impl_sint_ext {
    ($t:ty, $u:ty, $bits:expr, $bytes:expr) => {
        impl $t {
            pub const fn abs_diff(self, other: $t) -> $u {
                if self >= other {
                    (self as $u).wrapping_sub(other as $u)
                } else {
                    (other as $u).wrapping_sub(self as $u)
                }
            }
            #[track_caller]
            pub const fn wrapping_div(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 { self } else { self / rhs }
            }
            #[track_caller]
            pub const fn wrapping_rem(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 { 0 } else { self % rhs }
            }
            pub const fn wrapping_add_unsigned(self, rhs: $u) -> $t {
                self.wrapping_add(rhs as $t)
            }
            pub const fn wrapping_sub_unsigned(self, rhs: $u) -> $t {
                self.wrapping_sub(rhs as $t)
            }
            pub const fn checked_add_unsigned(self, rhs: $u) -> crate::option::Option<$t> {
                let res = self.wrapping_add(rhs as $t);
                if res >= self {
                    crate::option::Option::Some(res)
                } else {
                    crate::option::Option::None
                }
            }
            pub const fn checked_sub_unsigned(self, rhs: $u) -> crate::option::Option<$t> {
                let res = self.wrapping_sub(rhs as $t);
                if res <= self {
                    crate::option::Option::Some(res)
                } else {
                    crate::option::Option::None
                }
            }
            pub const fn saturating_add_unsigned(self, rhs: $u) -> $t {
                match self.checked_add_unsigned(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => <$t>::MAX,
                }
            }
            pub const fn saturating_sub_unsigned(self, rhs: $u) -> $t {
                match self.checked_sub_unsigned(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => <$t>::MIN,
                }
            }
            pub const fn overflowing_add_unsigned(self, rhs: $u) -> ($t, bool) {
                let rhs = rhs as $t;
                let (r, overflowed) = self.overflowing_add(rhs);
                (r, overflowed ^ (rhs < 0))
            }
            pub const fn overflowing_sub_unsigned(self, rhs: $u) -> ($t, bool) {
                let rhs = rhs as $t;
                let (r, overflowed) = self.overflowing_sub(rhs);
                (r, overflowed ^ (rhs < 0))
            }
            #[track_caller]
            pub const fn strict_add_unsigned(self, rhs: $u) -> $t {
                match self.checked_add_unsigned(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => panic!("attempt to add with overflow"),
                }
            }
            #[track_caller]
            pub const fn strict_sub_unsigned(self, rhs: $u) -> $t {
                match self.checked_sub_unsigned(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => panic!("attempt to subtract with overflow"),
                }
            }
            #[rustc_inherit_overflow_checks]
            pub const fn next_multiple_of(self, rhs: $t) -> $t {
                let r = self % rhs;
                if r == 0 {
                    self
                } else if (r > 0 && rhs > 0) || (r < 0 && rhs < 0) {
                    self + (rhs - r)
                } else {
                    self - r
                }
            }
            pub const fn checked_next_multiple_of(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 {
                    return crate::option::Option::None;
                }
                let r = self.wrapping_rem(rhs);
                if r == 0 {
                    crate::option::Option::Some(self)
                } else if (r > 0 && rhs > 0) || (r < 0 && rhs < 0) {
                    self.checked_add(rhs - r)
                } else {
                    self.checked_sub(r)
                }
            }
            pub const fn wrapping_shl(self, rhs: u32) -> $t {
                self << (rhs & (($bits as u32) - 1))
            }
            pub const fn wrapping_shr(self, rhs: u32) -> $t {
                self >> (rhs & (($bits as u32) - 1))
            }
            pub const fn checked_shl(self, rhs: u32) -> crate::option::Option<$t> {
                if rhs < ($bits as u32) { crate::option::Option::Some(self << rhs) } else { crate::option::Option::None }
            }
            pub const fn checked_shr(self, rhs: u32) -> crate::option::Option<$t> {
                if rhs < ($bits as u32) { crate::option::Option::Some(self >> rhs) } else { crate::option::Option::None }
            }
            pub const fn checked_neg(self) -> crate::option::Option<$t> {
                if self == <$t>::MIN { crate::option::Option::None } else { crate::option::Option::Some(-self) }
            }
            pub const fn saturating_neg(self) -> $t {
                if self == <$t>::MIN { <$t>::MAX } else { -self }
            }
            pub const fn checked_abs(self) -> crate::option::Option<$t> {
                if self == <$t>::MIN { crate::option::Option::None } else if self < 0 { crate::option::Option::Some(-self) } else { crate::option::Option::Some(self) }
            }
            pub const fn saturating_abs(self) -> $t {
                if self == <$t>::MIN { <$t>::MAX } else if self < 0 { -self } else { self }
            }
            pub const fn overflowing_abs(self) -> ($t, bool) {
                (self.wrapping_abs(), self == <$t>::MIN)
            }
            pub const fn overflowing_add(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_add(rhs);
                let ov = (rhs > 0 && r < self) || (rhs < 0 && r > self);
                (r, ov)
            }
            pub const fn overflowing_sub(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_sub(rhs);
                let ov = (rhs > 0 && r > self) || (rhs < 0 && r < self);
                (r, ov)
            }
            #[rustc_const_unstable(feature = "const_unsigned_bigint_helpers")]
            pub const fn carrying_add(self, rhs: $t, carry: bool) -> ($t, bool) {
                let (a, b) = self.overflowing_add(rhs);
                let (c, d) = a.overflowing_add(carry as $t);
                (c, b != d)
            }
            #[rustc_const_unstable(feature = "const_unsigned_bigint_helpers")]
            pub const fn borrowing_sub(self, rhs: $t, borrow: bool) -> ($t, bool) {
                let (a, b) = self.overflowing_sub(rhs);
                let (c, d) = a.overflowing_sub(borrow as $t);
                (c, b != d)
            }
            pub const fn overflowing_mul(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_mul(rhs);
                let ov = if self == 0 || rhs == 0 {
                    false
                } else if (self == <$t>::MIN && rhs == -1) || (rhs == <$t>::MIN && self == -1) {
                    true
                } else {
                    (r / self) != rhs
                };
                (r, ov)
            }
            #[track_caller]
            pub const fn overflowing_div(self, rhs: $t) -> ($t, bool) {
                if self == <$t>::MIN && rhs == -1 {
                    (<$t>::MIN, true)
                } else {
                    (self / rhs, false)
                }
            }
            #[track_caller]
            pub const fn overflowing_rem(self, rhs: $t) -> ($t, bool) {
                if self == <$t>::MIN && rhs == -1 {
                    (0, true)
                } else {
                    (self % rhs, false)
                }
            }
            #[track_caller]
            pub const fn overflowing_div_euclid(self, rhs: $t) -> ($t, bool) {
                if self == <$t>::MIN && rhs == -1 {
                    (<$t>::MIN, true)
                } else {
                    (self.div_euclid(rhs), false)
                }
            }
            #[track_caller]
            pub const fn overflowing_rem_euclid(self, rhs: $t) -> ($t, bool) {
                if self == <$t>::MIN && rhs == -1 {
                    (0, true)
                } else {
                    (self.rem_euclid(rhs), false)
                }
            }
            pub const fn overflowing_neg(self) -> ($t, bool) {
                (self.wrapping_neg(), self == <$t>::MIN)
            }
            pub const fn overflowing_shl(self, rhs: u32) -> ($t, bool) {
                (self.wrapping_shl(rhs), rhs >= <$t>::BITS)
            }
            pub const fn overflowing_shr(self, rhs: u32) -> ($t, bool) {
                (self.wrapping_shr(rhs), rhs >= <$t>::BITS)
            }
            pub const fn unbounded_shl(self, rhs: u32) -> $t {
                if rhs < <$t>::BITS { self << rhs } else { 0 }
            }
            pub const fn unbounded_shr(self, rhs: u32) -> $t {
                if rhs < <$t>::BITS { self >> rhs } else if self < 0 { -1 } else { 0 }
            }
            pub const fn checked_div(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 || (self == <$t>::MIN && rhs == -1) {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self / rhs)
                }
            }
            pub const fn checked_rem(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 || (self == <$t>::MIN && rhs == -1) {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self % rhs)
                }
            }
            pub const fn checked_mul(self, rhs: $t) -> crate::option::Option<$t> {
                let prod = self.wrapping_mul(rhs);
                if self == 0 || rhs == 0 {
                    crate::option::Option::Some(0)
                } else if (self == <$t>::MIN && rhs == -1) || (rhs == <$t>::MIN && self == -1) {
                    crate::option::Option::None
                } else if prod / self != rhs {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(prod)
                }
            }
            pub const fn saturating_mul(self, rhs: $t) -> $t {
                match self.checked_mul(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => {
                        if (self < 0) == (rhs < 0) { <$t>::MAX } else { <$t>::MIN }
                    }
                }
            }
            #[track_caller]
            pub const fn saturating_div(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 { <$t>::MAX } else { self / rhs }
            }
            pub const fn midpoint(self, rhs: $t) -> $t {
                let mut t = ((self ^ rhs) >> 1) + (self & rhs);
                if t < 0 && ((self ^ rhs) & 1) != 0 {
                    t += 1;
                }
                t
            }
            pub const fn saturating_pow(self, exp: u32) -> $t {
                match self.checked_pow(exp) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => {
                        if self < 0 && (exp & 1) == 1 { <$t>::MIN } else { <$t>::MAX }
                    }
                }
            }
            pub const fn to_le(self) -> $t { self }
            pub const fn from_le(x: $t) -> $t { x }
            pub const fn to_be(self) -> $t { self.swap_bytes() }
            pub const fn from_be(x: $t) -> $t { x.swap_bytes() }
            #[inline]
            pub const fn from_le_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_le_bytes(bytes) as $t
            }
            #[inline]
            pub const fn from_be_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_be_bytes(bytes) as $t
            }
            #[inline]
            pub const fn from_ne_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_le_bytes(bytes) as $t
            }
            #[inline]
            pub const fn cast_unsigned(self) -> $u {
                self as $u
            }
            pub const fn count_zeros(self) -> u32 {
                (!self).count_ones()
            }
            pub const fn leading_ones(self) -> u32 {
                (!self).leading_zeros()
            }
            pub const fn trailing_ones(self) -> u32 {
                (!self).trailing_zeros()
            }
            pub const fn isolate_highest_one(self) -> $t {
                (self as $u).isolate_highest_one() as $t
            }
            pub const fn isolate_lowest_one(self) -> $t {
                self & self.wrapping_neg()
            }
            pub const fn highest_one(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some((($bits as u32) - 1) - self.leading_zeros())
                }
            }
            pub const fn lowest_one(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.trailing_zeros())
                }
            }
            pub const fn reverse_bits(self) -> $t {
                (self as $u).reverse_bits() as $t
            }
            pub const fn unsigned_abs(self) -> $u {
                self.wrapping_abs() as $u
            }
            pub const fn wrapping_abs(self) -> $t {
                if self < 0 { self.wrapping_neg() } else { self }
            }
            #[track_caller]
            pub const fn div_euclid(self, rhs: $t) -> $t {
                let q = self / rhs;
                if self % rhs < 0 {
                    if rhs > 0 { q - 1 } else { q + 1 }
                } else {
                    q
                }
            }
            #[track_caller]
            pub const fn rem_euclid(self, rhs: $t) -> $t {
                let r = self % rhs;
                if r < 0 {
                    if rhs < 0 { r - rhs } else { r + rhs }
                } else {
                    r
                }
            }
            #[track_caller]
            pub const fn wrapping_div_euclid(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 {
                    <$t>::MIN
                } else {
                    self.div_euclid(rhs)
                }
            }
            #[track_caller]
            pub const fn wrapping_rem_euclid(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 {
                    0
                } else {
                    self.rem_euclid(rhs)
                }
            }
            pub const fn checked_div_euclid(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 || (self == <$t>::MIN && rhs == -1) {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.div_euclid(rhs))
                }
            }
            pub const fn checked_rem_euclid(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 || (self == <$t>::MIN && rhs == -1) {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.rem_euclid(rhs))
                }
            }
            #[rustc_inherit_overflow_checks]
            pub const fn abs(self) -> $t {
                if self < 0 { -self } else { self }
            }
            #[track_caller]
            pub const fn strict_abs(self) -> $t {
                let (r, overflowed) = self.overflowing_abs();
                if overflowed { panic!("attempt to negate with overflow") }
                r
            }
            pub const fn is_positive(self) -> bool { self > 0 }
            pub const fn is_negative(self) -> bool { self < 0 }
            pub const fn signum(self) -> $t {
                if self > 0 { 1 } else if self < 0 { -1 } else { 0 }
            }
            pub const fn checked_ilog2(self) -> crate::option::Option<u32> {
                if self <= 0 { crate::option::Option::None } else { (self as $u).checked_ilog2() }
            }
            pub const fn checked_ilog10(self) -> crate::option::Option<u32> {
                if self <= 0 { crate::option::Option::None } else { (self as $u).checked_ilog10() }
            }
            pub const fn checked_ilog(self, base: $t) -> crate::option::Option<u32> {
                if self <= 0 || base < 2 {
                    crate::option::Option::None
                } else {
                    (self as $u).checked_ilog(base as $u)
                }
            }
            #[track_caller]
            pub const fn isqrt(self) -> $t {
                if self < 0 {
                    panic!("argument of integer square root cannot be negative");
                }
                (self as $u).isqrt() as $t
            }
            pub const fn checked_isqrt(self) -> crate::option::Option<$t> {
                if self < 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some((self as $u).isqrt() as $t)
                }
            }
        }
    };
}

impl_sint_ext!(i8, u8, 8, 1);
impl_sint_ext!(i16, u16, 16, 2);
impl_sint_ext!(i32, u32, 32, 4);
impl_sint_ext!(i64, u64, 64, 8);
#[cfg(target_pointer_width = "64")]
impl_sint_ext!(isize, usize, 64, 8);
#[cfg(target_pointer_width = "32")]
impl_sint_ext!(isize, usize, 32, 4);
impl_sint_ext!(i128, u128, 128, 16);

macro_rules! impl_uint_widening_mul {
    ($t:ty, $wide:ty, $bits:expr) => {
        impl $t {
            pub const fn widening_mul(self, rhs: $t) -> ($t, $t) {
                let wide = (self as $wide) * (rhs as $wide);
                (wide as $t, (wide >> $bits) as $t)
            }
            #[rustc_const_unstable(feature = "const_unsigned_bigint_helpers")]
            pub const fn carrying_mul(self, rhs: $t, carry: $t) -> ($t, $t) {
                let wide = (self as $wide) * (rhs as $wide) + (carry as $wide);
                (wide as $t, (wide >> $bits) as $t)
            }
            #[rustc_const_unstable(feature = "const_unsigned_bigint_helpers")]
            pub const fn carrying_mul_add(self, rhs: $t, carry: $t, add: $t) -> ($t, $t) {
                let wide = (self as $wide) * (rhs as $wide) + (carry as $wide) + (add as $wide);
                (wide as $t, (wide >> $bits) as $t)
            }
        }
    };
}
impl_uint_widening_mul!(u8, u16, 8);
impl_uint_widening_mul!(u16, u32, 16);
impl_uint_widening_mul!(u32, u64, 32);
impl_uint_widening_mul!(u64, u128, 64);
#[cfg(target_pointer_width = "64")]
impl_uint_widening_mul!(usize, u128, 64);
#[cfg(target_pointer_width = "32")]
impl_uint_widening_mul!(usize, u64, 32);
impl u128 {
    pub const fn widening_mul(self, rhs: u128) -> (u128, u128) {
        self.carrying_mul_add(rhs, 0, 0)
    }
    #[rustc_const_unstable(feature = "const_unsigned_bigint_helpers")]
    pub const fn carrying_mul(self, rhs: u128, carry: u128) -> (u128, u128) {
        self.carrying_mul_add(rhs, carry, 0)
    }
    pub const fn carrying_mul_add(self, rhs: u128, carry: u128, add: u128) -> (u128, u128) {
        // The products of the halves. No sum below overflows.
        const LOW: u128 = u64::MAX as u128;
        let (a, b, c, d) = (self & LOW, self >> 64, rhs & LOW, rhs >> 64);
        let low = a * c + (carry & LOW) + (add & LOW);
        let middle = b * c + (low >> 64) + (carry >> 64);
        let other = a * d + (middle & LOW) + (add >> 64);
        let high = b * d + (middle >> 64) + (other >> 64);
        (other << 64 | low & LOW, high)
    }
}

pub mod prelude {
    /// The names that each edition has in scope.
    pub mod v1 {
        pub use crate::borrow::ToOwned;
        pub use crate::boxed::Box;
        pub use crate::clone::Clone;
        pub use crate::cmp::{Eq, Ord, PartialEq, PartialOrd};
        pub use crate::convert::{AsMut, AsRef, From, Into};
        pub use crate::default::Default;
        pub use crate::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, IntoIterator, Iterator};
        pub use crate::marker::{Copy, Send, Sized, Sync, Unpin};
        pub use crate::mem::{align_of, align_of_val, drop, size_of, size_of_val};
        pub use crate::ops::{AsyncFn, AsyncFnMut, AsyncFnOnce, Drop, Fn, FnMut, FnOnce};
        pub use crate::option::Option::{self, None, Some};
        pub use crate::result::Result::{self, Err, Ok};
        pub use crate::string::{String, ToString};
        pub use crate::vec::Vec;
    }
    pub mod rust_2015 {
        pub use super::v1::*;
    }
    pub mod rust_2018 {
        pub use super::v1::*;
    }
    pub mod rust_2021 {
        pub use super::v1::*;
        pub use crate::convert::{TryFrom, TryInto};
        pub use crate::iter::FromIterator;
    }
    pub mod rust_2024 {
        pub use super::rust_2021::*;
        pub use crate::future::{Future, IntoFuture};
    }
}
