/// Numbers that are not zero.
pub(crate) mod __nonzero {
    use crate::convert::TryFrom;
    use crate::fmt;
    use crate::num::{IntErrorKind, ParseIntError, TryFromIntError};
    use crate::ops::{BitOr, BitOrAssign, Div, DivAssign, Neg, Rem, RemAssign};
    use crate::str::FromStr;

    /// The types with a value that `NonZero` leaves out.
    #[unstable(feature = "nonzero_internals")]
    pub impl(crate) const unsafe trait ZeroablePrimitive: Copy {
        fn __is_zero(self) -> bool;
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    #[repr(transparent)]
    #[rustc_layout_scalar_valid_range_start(1)]
    pub struct NonZero<T: ZeroablePrimitive>(T);

    impl<T: ZeroablePrimitive> NonZero<T> {
        #[inline]
        pub const fn new(n: T) -> Option<Self> {
            match n.__is_zero() {
                true => None,
                false => Some(Self(n)),
            }
        }
        /// # Safety
        /// `n` is not zero.
        #[inline]
        #[badc_checked]
        pub const unsafe fn new_unchecked(n: T) -> Self {
            __requires!(!n.__is_zero(), "NonZero::new_unchecked requires the argument to be non-zero");
            unsafe { crate::intrinsics::assume(!n.__is_zero()) };
            Self(n)
        }
        #[unstable(feature = "nonzero_from_mut")]
        pub fn from_mut(n: &mut T) -> Option<&mut Self> {
            match n.__is_zero() {
                true => None,
                false => Some(unsafe { &mut *(&raw mut *n).cast() }),
            }
        }
        #[inline]
        #[badc_checked]
        #[unstable(feature = "nonzero_from_mut")]
        pub unsafe fn from_mut_unchecked(n: &mut T) -> &mut Self {
            __requires!(
                !n.__is_zero(),
                "NonZero::from_mut_unchecked requires the argument to dereference as non-zero",
            );
            unsafe { &mut *(&raw mut *n).cast() }
        }
        #[inline]
        pub const fn get(self) -> T {
            self.0
        }
    }

    impl<T> From<NonZero<T>> for T
    where
        T: ZeroablePrimitive,
    {
        #[inline]
        fn from(n: NonZero<T>) -> T {
            n.0
        }
    }

    macro_rules! formats {
        ($($name:ident)*) => { $(
            impl<T: ZeroablePrimitive + fmt::$name> fmt::$name for NonZero<T> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    self.0.fmt(f)
                }
            }
        )* };
    }
    formats!(Debug Display Binary Octal LowerHex UpperHex LowerExp UpperExp);

    const impl<T: ZeroablePrimitive + [const] BitOr<Output = T>> BitOr for NonZero<T> {
        type Output = Self;
        #[inline]
        fn bitor(self, rhs: Self) -> Self {
            Self(self.0 | rhs.0)
        }
    }
    const impl<T: ZeroablePrimitive + [const] BitOr<Output = T>> BitOr<T> for NonZero<T> {
        type Output = Self;
        #[inline]
        fn bitor(self, rhs: T) -> Self {
            Self(self.0 | rhs)
        }
    }
    impl<T: ZeroablePrimitive + BitOr<Output = T>> BitOrAssign for NonZero<T> {
        #[inline]
        fn bitor_assign(&mut self, rhs: Self) {
            *self = *self | rhs;
        }
    }
    impl<T: ZeroablePrimitive + BitOr<Output = T>> BitOrAssign<T> for NonZero<T> {
        #[inline]
        fn bitor_assign(&mut self, rhs: T) {
            *self = *self | rhs;
        }
    }

    /// The value of an option in a constant function, with the type of the number around it.
    macro_rules! some {
        ($value:expr) => {
            match $value {
                Some(n) => Some(Self(n)),
                None => None,
            }
        };
    }

    macro_rules! integers {
        ($($name:ident $int:ident)*) => { $(
            pub type $name = NonZero<$int>;

            const unsafe impl ZeroablePrimitive for $int {
                #[inline]
                fn __is_zero(self) -> bool {
                    self == 0
                }
            }

            impl NonZero<$int> {
                pub const BITS: u32 = $int::BITS;

                pub const fn leading_zeros(self) -> u32 {
                    self.0.leading_zeros()
                }
                pub const fn trailing_zeros(self) -> u32 {
                    self.0.trailing_zeros()
                }
                pub const fn isolate_highest_one(self) -> Self {
                    Self(self.0.isolate_highest_one())
                }
                pub const fn isolate_lowest_one(self) -> Self {
                    Self(self.0.isolate_lowest_one())
                }
                pub const fn highest_one(self) -> u32 {
                    Self::BITS - 1 - self.leading_zeros()
                }
                pub const fn lowest_one(self) -> u32 {
                    self.trailing_zeros()
                }
                pub const fn count_ones(self) -> NonZero<u32> {
                    NonZero(self.0.count_ones())
                }
                #[unstable(feature = "nonzero_bitwise")]
                pub const fn rotate_left(self, n: u32) -> Self {
                    Self(self.0.rotate_left(n))
                }
                #[unstable(feature = "nonzero_bitwise")]
                pub const fn rotate_right(self, n: u32) -> Self {
                    Self(self.0.rotate_right(n))
                }
                #[unstable(feature = "nonzero_bitwise")]
                pub const fn swap_bytes(self) -> Self {
                    Self(self.0.swap_bytes())
                }
                #[unstable(feature = "nonzero_bitwise")]
                pub const fn reverse_bits(self) -> Self {
                    Self(self.0.reverse_bits())
                }
                pub const fn checked_mul(self, other: Self) -> Option<Self> {
                    some!(self.0.checked_mul(other.0))
                }
                pub const fn saturating_mul(self, other: Self) -> Self {
                    Self(self.0.saturating_mul(other.0))
                }
                pub const fn checked_pow(self, other: u32) -> Option<Self> {
                    some!(self.0.checked_pow(other))
                }
                pub const fn saturating_pow(self, other: u32) -> Self {
                    Self(self.0.saturating_pow(other))
                }
                pub const fn from_str_radix(
                    src: &str,
                    radix: u32,
                ) -> Result<Self, ParseIntError> {
                    match $int::from_str_radix(src, radix) {
                        Ok(0) => Err(ParseIntError { kind: IntErrorKind::Zero }),
                        Ok(n) => Ok(Self(n)),
                        Err(error) => Err(error),
                    }
                }
            }

            impl FromStr for NonZero<$int> {
                type Err = ParseIntError;
                fn from_str(src: &str) -> Result<Self, ParseIntError> {
                    Self::from_str_radix(src, 10)
                }
            }
            impl TryFrom<$int> for NonZero<$int> {
                type Error = TryFromIntError;
                #[inline]
                fn try_from(value: $int) -> Result<Self, TryFromIntError> {
                    Self::new(value).ok_or(TryFromIntError(IntErrorKind::Zero))
                }
            }
            const impl BitOr<NonZero<$int>> for $int {
                type Output = NonZero<$int>;
                #[inline]
                fn bitor(self, rhs: NonZero<$int>) -> NonZero<$int> {
                    NonZero(self | rhs.0)
                }
            }
        )* };
    }
    integers! {
        NonZeroU8 u8 NonZeroU16 u16 NonZeroU32 u32 NonZeroU64 u64 NonZeroU128 u128 NonZeroUsize usize
        NonZeroI8 i8 NonZeroI16 i16 NonZeroI32 i32 NonZeroI64 i64 NonZeroI128 i128 NonZeroIsize isize
    }

    const unsafe impl ZeroablePrimitive for char {
        #[inline]
        fn __is_zero(self) -> bool {
            self == '\0'
        }
    }

    macro_rules! unsigned {
        ($($int:ident $signed:ident)*) => { $(
            impl NonZero<$int> {
                pub const MIN: Self = Self(1);
                pub const MAX: Self = Self($int::MAX);

                pub const fn checked_add(self, other: $int) -> Option<Self> {
                    some!(self.0.checked_add(other))
                }
                pub const fn saturating_add(self, other: $int) -> Self {
                    Self(self.0.saturating_add(other))
                }
                /// # Safety
                /// The sum fits the type.
                #[unstable(feature = "nonzero_ops")]
                pub const unsafe fn unchecked_add(self, other: $int) -> Self {
                    Self(unsafe { self.0.unchecked_add(other) })
                }
                pub const fn div_ceil(self, rhs: Self) -> Self {
                    Self(self.0.div_ceil(rhs.0))
                }
                pub const fn checked_next_power_of_two(self) -> Option<Self> {
                    some!(self.0.checked_next_power_of_two())
                }
                pub const fn ilog2(self) -> u32 {
                    self.highest_one()
                }
                pub const fn ilog10(self) -> u32 {
                    self.0.ilog10()
                }
                pub const fn midpoint(self, rhs: Self) -> Self {
                    Self(self.0.midpoint(rhs.0))
                }
                pub const fn is_power_of_two(self) -> bool {
                    self.0.is_power_of_two()
                }
                pub const fn isqrt(self) -> Self {
                    Self(self.0.isqrt())
                }
                pub const fn cast_signed(self) -> NonZero<$signed> {
                    NonZero(self.0 as $signed)
                }
                pub const fn bit_width(self) -> NonZero<u32> {
                    NonZero(Self::BITS - self.leading_zeros())
                }
            }

            impl Div<NonZero<$int>> for $int {
                type Output = $int;
                #[inline]
                fn div(self, other: NonZero<$int>) -> $int {
                    self / other.0
                }
            }
            impl DivAssign<NonZero<$int>> for $int {
                #[inline]
                fn div_assign(&mut self, other: NonZero<$int>) {
                    *self = *self / other;
                }
            }
            impl Rem<NonZero<$int>> for $int {
                type Output = $int;
                #[inline]
                fn rem(self, other: NonZero<$int>) -> $int {
                    self % other.0
                }
            }
            impl RemAssign<NonZero<$int>> for $int {
                #[inline]
                fn rem_assign(&mut self, other: NonZero<$int>) {
                    *self = *self % other;
                }
            }
        )* };
    }
    unsigned! { u8 i8 u16 i16 u32 i32 u64 i64 u128 i128 usize isize }

    macro_rules! signed {
        ($($int:ident $unsigned:ident)*) => { $(
            impl NonZero<$int> {
                pub const MIN: Self = Self($int::MIN);
                pub const MAX: Self = Self($int::MAX);

                pub const fn abs(self) -> Self {
                    Self(self.0.abs())
                }
                pub const fn checked_abs(self) -> Option<Self> {
                    some!(self.0.checked_abs())
                }
                pub const fn overflowing_abs(self) -> (Self, bool) {
                    let (n, is_wrapped) = self.0.overflowing_abs();
                    (Self(n), is_wrapped)
                }
                pub const fn saturating_abs(self) -> Self {
                    Self(self.0.saturating_abs())
                }
                pub const fn wrapping_abs(self) -> Self {
                    Self(self.0.wrapping_abs())
                }
                pub const fn unsigned_abs(self) -> NonZero<$unsigned> {
                    NonZero(self.0.unsigned_abs())
                }
                pub const fn is_positive(self) -> bool {
                    self.0 > 0
                }
                pub const fn is_negative(self) -> bool {
                    self.0 < 0
                }
                pub const fn checked_neg(self) -> Option<Self> {
                    some!(self.0.checked_neg())
                }
                pub const fn overflowing_neg(self) -> (Self, bool) {
                    let (n, is_wrapped) = self.0.overflowing_neg();
                    (Self(n), is_wrapped)
                }
                pub const fn saturating_neg(self) -> Self {
                    Self(self.0.saturating_neg())
                }
                pub const fn wrapping_neg(self) -> Self {
                    Self(self.0.wrapping_neg())
                }
                pub const fn cast_unsigned(self) -> NonZero<$unsigned> {
                    NonZero(self.0 as $unsigned)
                }
            }

            impl Neg for NonZero<$int> {
                type Output = Self;
                #[inline]
                #[rustc_inherit_overflow_checks]
                fn neg(self) -> Self {
                    Self(-self.0)
                }
            }
            impl Neg for &NonZero<$int> {
                type Output = NonZero<$int>;
                #[inline]
                fn neg(self) -> NonZero<$int> {
                    -*self
                }
            }
        )* };
    }
    signed! { i8 u8 i16 u16 i32 u32 i64 u64 i128 u128 isize usize }

    macro_rules! wider {
        ($($from:ident: $($to:ident)*;)*) => { $($(
            const impl From<NonZero<$from>> for NonZero<$to> {
                #[inline]
                fn from(n: NonZero<$from>) -> Self {
                    Self(n.0 as $to)
                }
            }
        )*)* };
    }
    wider! {
        u8: u16 u32 u64 u128 usize i16 i32 i64 i128 isize;
        u16: u32 u64 u128 usize i32 i64 i128;
        u32: u64 u128 i64 i128;
        u64: u128 i128;
        i8: i16 i32 i64 i128 isize;
        i16: i32 i64 i128 isize;
        i32: i64 i128;
        i64: i128;
    }

    macro_rules! narrower {
        ($($from:ident: $($to:ident)*;)*) => { $($(
            impl TryFrom<NonZero<$from>> for NonZero<$to> {
                type Error = TryFromIntError;
                #[inline]
                fn try_from(value: NonZero<$from>) -> Result<Self, TryFromIntError> {
                    TryFrom::try_from(value.0).map(Self)
                }
            }
        )*)* };
    }
    narrower! {
        u8: i8;
        u16: i8 i16 isize u8;
        u32: i8 i16 i32 isize u8 u16 usize;
        u64: i8 i16 i32 i64 isize u8 u16 u32 usize;
        u128: i8 i16 i32 i64 i128 isize u8 u16 u32 u64 usize;
        usize: i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128;
        i8: u8 u16 u32 u64 u128 usize;
        i16: i8 u8 u16 u32 u64 u128 usize;
        i32: i8 i16 isize u8 u16 u32 u64 u128 usize;
        i64: i8 i16 i32 isize u8 u16 u32 u64 u128 usize;
        i128: i8 i16 i32 i64 isize u8 u16 u32 u64 u128 usize;
        isize: i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 usize;
    }
}
