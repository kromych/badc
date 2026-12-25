/// The operators and methods of `num::Wrapping` and `num::Saturating`.
#[cfg(badc_next)]
mod __num_wrap {
    use crate::fmt;
    use crate::num::{Saturating, Wrapping};
    use crate::ops::*;

    /// An operator, by value and by reference, and its assignment.
    macro_rules! operator {
        ($Op:ident $op:ident $Assign:ident $assign:ident $left:ty, $right:ty, |$a:ident, $b:ident| $value:expr) => {
            impl $Op<$right> for $left {
                type Output = $left;
                #[inline]
                fn $op(self, rhs: $right) -> $left {
                    let ($a, $b) = (self.0, rhs);
                    $value
                }
            }
            impl $Op<&$right> for $left {
                type Output = $left;
                #[inline]
                fn $op(self, rhs: &$right) -> $left {
                    $Op::$op(self, *rhs)
                }
            }
            impl $Op<$right> for &$left {
                type Output = $left;
                #[inline]
                fn $op(self, rhs: $right) -> $left {
                    $Op::$op(*self, rhs)
                }
            }
            impl $Op<&$right> for &$left {
                type Output = $left;
                #[inline]
                fn $op(self, rhs: &$right) -> $left {
                    $Op::$op(*self, *rhs)
                }
            }
            impl $Assign<$right> for $left {
                #[inline]
                fn $assign(&mut self, rhs: $right) {
                    *self = $Op::$op(*self, rhs);
                }
            }
            impl $Assign<&$right> for $left {
                #[inline]
                fn $assign(&mut self, rhs: &$right) {
                    *self = $Op::$op(*self, *rhs);
                }
            }
        };
    }

    /// An operator on two wrapped numbers, whose assignment also takes a plain number.
    macro_rules! arithmetic {
        ($name:ident<$t:ty>: $($Op:ident $op:ident $Assign:ident $assign:ident $f:path;)*) => { $(
            operator!($Op $op $Assign $assign $name<$t>, $name<$t>, |a, b| $name($f(a, b.0)));
            impl $Assign<$t> for $name<$t> {
                #[inline]
                fn $assign(&mut self, rhs: $t) {
                    *self = $Op::$op(*self, $name(rhs));
                }
            }
            impl $Assign<&$t> for $name<$t> {
                #[inline]
                fn $assign(&mut self, rhs: &$t) {
                    *self = $Op::$op(*self, $name(*rhs));
                }
            }
        )* };
    }

    macro_rules! unary {
        ($Op:ident $op:ident $name:ident<$t:ty> $f:path) => {
            impl $Op for $name<$t> {
                type Output = $name<$t>;
                #[inline]
                fn $op(self) -> $name<$t> {
                    $name($f(self.0))
                }
            }
            impl $Op for &$name<$t> {
                type Output = $name<$t>;
                #[inline]
                fn $op(self) -> $name<$t> {
                    $Op::$op(*self)
                }
            }
        };
    }

    macro_rules! numbers {
        ($name:ident: $($t:ident)*) => { $(
            arithmetic! { $name<$t>:
                BitAnd bitand BitAndAssign bitand_assign BitAnd::bitand;
                BitOr bitor BitOrAssign bitor_assign BitOr::bitor;
                BitXor bitxor BitXorAssign bitxor_assign BitXor::bitxor;
            }
            unary!(Not not $name<$t> Not::not);

            impl $name<$t> {
                pub const MIN: Self = $name(<$t>::MIN);
                pub const MAX: Self = $name(<$t>::MAX);
                pub const BITS: u32 = <$t>::BITS;
                #[inline]
                pub const fn count_ones(self) -> u32 {
                    self.0.count_ones()
                }
                #[inline]
                pub const fn count_zeros(self) -> u32 {
                    self.0.count_zeros()
                }
                #[inline]
                pub const fn leading_zeros(self) -> u32 {
                    self.0.leading_zeros()
                }
                #[inline]
                pub const fn trailing_zeros(self) -> u32 {
                    self.0.trailing_zeros()
                }
                #[inline]
                pub const fn rotate_left(self, n: u32) -> Self {
                    $name(self.0.rotate_left(n))
                }
                #[inline]
                pub const fn rotate_right(self, n: u32) -> Self {
                    $name(self.0.rotate_right(n))
                }
                #[inline]
                pub const fn swap_bytes(self) -> Self {
                    $name(self.0.swap_bytes())
                }
                #[inline]
                pub const fn reverse_bits(self) -> Self {
                    $name(self.0.reverse_bits())
                }
                #[inline]
                pub const fn from_be(x: Self) -> Self {
                    $name(<$t>::from_be(x.0))
                }
                #[inline]
                pub const fn from_le(x: Self) -> Self {
                    $name(<$t>::from_le(x.0))
                }
                #[inline]
                pub const fn to_be(self) -> Self {
                    $name(self.0.to_be())
                }
                #[inline]
                pub const fn to_le(self) -> Self {
                    $name(self.0.to_le())
                }
            }
        )* };
    }
    numbers!(Wrapping: i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);
    numbers!(Saturating: i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

    macro_rules! wrapping {
        ($($t:ident)*) => { $(
            arithmetic! { Wrapping<$t>:
                Add add AddAssign add_assign $t::wrapping_add;
                Sub sub SubAssign sub_assign $t::wrapping_sub;
                Mul mul MulAssign mul_assign $t::wrapping_mul;
                Div div DivAssign div_assign $t::wrapping_div;
                Rem rem RemAssign rem_assign $t::wrapping_rem;
            }
            operator!(Shl shl ShlAssign shl_assign Wrapping<$t>, usize, |a, n| Wrapping(a.wrapping_shl(n as u32)));
            operator!(Shr shr ShrAssign shr_assign Wrapping<$t>, usize, |a, n| Wrapping(a.wrapping_shr(n as u32)));
            unary!(Neg neg Wrapping<$t> $t::wrapping_neg);
            impl Wrapping<$t> {
                #[inline]
                #[unstable(feature = "wrapping_int_impl")]
                pub fn pow(self, exp: u32) -> Self {
                    Wrapping(self.0.wrapping_pow(exp))
                }
            }
        )* };
    }
    wrapping!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

    macro_rules! saturating {
        ($($t:ident)*) => { $(
            arithmetic! { Saturating<$t>:
                Add add AddAssign add_assign $t::saturating_add;
                Sub sub SubAssign sub_assign $t::saturating_sub;
                Mul mul MulAssign mul_assign $t::saturating_mul;
                Div div DivAssign div_assign $t::saturating_div;
                Rem rem RemAssign rem_assign Rem::rem;
            }
            impl Saturating<$t> {
                #[inline]
                pub const fn pow(self, exp: u32) -> Self {
                    Saturating(self.0.saturating_pow(exp))
                }
            }
        )* };
    }
    saturating!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

    macro_rules! signed {
        ($($t:ident)*) => { $(
            unary!(Neg neg Saturating<$t> $t::saturating_neg);
            impl Saturating<$t> {
                #[inline]
                pub const fn abs(self) -> Self {
                    Saturating(self.0.saturating_abs())
                }
                #[inline]
                pub const fn signum(self) -> Self {
                    Saturating(self.0.signum())
                }
                #[inline]
                pub const fn is_positive(self) -> bool {
                    self.0.is_positive()
                }
                #[inline]
                pub const fn is_negative(self) -> bool {
                    self.0.is_negative()
                }
            }
            impl Wrapping<$t> {
                #[inline]
                #[unstable(feature = "wrapping_int_impl")]
                pub fn abs(self) -> Self {
                    Wrapping(self.0.wrapping_abs())
                }
                #[inline]
                #[unstable(feature = "wrapping_int_impl")]
                pub fn signum(self) -> Self {
                    Wrapping(self.0.signum())
                }
                #[inline]
                #[unstable(feature = "wrapping_int_impl")]
                pub const fn is_positive(self) -> bool {
                    self.0.is_positive()
                }
                #[inline]
                #[unstable(feature = "wrapping_int_impl")]
                pub const fn is_negative(self) -> bool {
                    self.0.is_negative()
                }
            }
        )* };
    }
    signed!(i8 i16 i32 i64 i128 isize);

    macro_rules! unsigned {
        ($($t:ident)*) => { $(
            impl Saturating<$t> {
                #[inline]
                pub const fn is_power_of_two(self) -> bool {
                    self.0.is_power_of_two()
                }
            }
            impl Wrapping<$t> {
                #[inline]
                #[unstable(feature = "wrapping_int_impl")]
                pub fn is_power_of_two(self) -> bool {
                    self.0.is_power_of_two()
                }
                #[inline]
                #[unstable(feature = "wrapping_next_power_of_two")]
                pub fn next_power_of_two(self) -> Self {
                    Wrapping(self.0.wrapping_next_power_of_two())
                }
            }
        )* };
    }
    unsigned!(u8 u16 u32 u64 u128 usize);

    macro_rules! formats {
        ($($name:ident: $($Trait:ident)*;)*) => { $( $(
            impl<T: fmt::$Trait> fmt::$Trait for $name<T> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    self.0.fmt(f)
                }
            }
        )* )* };
    }
    formats! {
        Wrapping: Debug Display Binary Octal LowerHex UpperHex;
        Saturating: Debug Display Binary Octal LowerHex UpperHex;
    }
}
