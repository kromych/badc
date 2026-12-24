pub mod ops {
    pub trait Add<Rhs = Self> {
        type Output;
        fn add(self, rhs: Rhs) -> Self::Output;
    }
    pub trait Sub<Rhs = Self> {
        type Output;
        fn sub(self, rhs: Rhs) -> Self::Output;
    }
    pub trait Mul<Rhs = Self> {
        type Output;
        fn mul(self, rhs: Rhs) -> Self::Output;
    }
    pub trait Div<Rhs = Self> {
        type Output;
        fn div(self, rhs: Rhs) -> Self::Output;
    }
    pub trait Rem<Rhs = Self> {
        type Output;
        fn rem(self, rhs: Rhs) -> Self::Output;
    }
    pub trait BitAnd<Rhs = Self> {
        type Output;
        fn bitand(self, rhs: Rhs) -> Self::Output;
    }
    pub trait BitOr<Rhs = Self> {
        type Output;
        fn bitor(self, rhs: Rhs) -> Self::Output;
    }
    pub trait BitXor<Rhs = Self> {
        type Output;
        fn bitxor(self, rhs: Rhs) -> Self::Output;
    }
    pub trait Shl<Rhs = Self> {
        type Output;
        fn shl(self, rhs: Rhs) -> Self::Output;
    }
    pub trait Shr<Rhs = Self> {
        type Output;
        fn shr(self, rhs: Rhs) -> Self::Output;
    }
    pub trait Not {
        type Output;
        fn not(self) -> Self::Output;
    }
    pub trait Neg {
        type Output;
        fn neg(self) -> Self::Output;
    }
    pub trait AddAssign<Rhs = Self> {
        fn add_assign(&mut self, rhs: Rhs);
    }
    pub trait SubAssign<Rhs = Self> {
        fn sub_assign(&mut self, rhs: Rhs);
    }
    pub trait MulAssign<Rhs = Self> {
        fn mul_assign(&mut self, rhs: Rhs);
    }
    pub trait DivAssign<Rhs = Self> {
        fn div_assign(&mut self, rhs: Rhs);
    }
    pub trait RemAssign<Rhs = Self> {
        fn rem_assign(&mut self, rhs: Rhs);
    }
    pub trait BitAndAssign<Rhs = Self> {
        fn bitand_assign(&mut self, rhs: Rhs);
    }
    pub trait BitOrAssign<Rhs = Self> {
        fn bitor_assign(&mut self, rhs: Rhs);
    }
    pub trait BitXorAssign<Rhs = Self> {
        fn bitxor_assign(&mut self, rhs: Rhs);
    }
    pub trait ShlAssign<Rhs = Self> {
        fn shl_assign(&mut self, rhs: Rhs);
    }
    pub trait ShrAssign<Rhs = Self> {
        fn shr_assign(&mut self, rhs: Rhs);
    }

    macro_rules! impl_prim_assign_ops {
        ($($t:ty),*) => {
            $(
                impl AddAssign<$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn add_assign(&mut self, rhs: $t) { *self += rhs; } }
                impl AddAssign<&$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn add_assign(&mut self, rhs: &$t) { *self += *rhs; } }
                impl SubAssign<$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn sub_assign(&mut self, rhs: $t) { *self -= rhs; } }
                impl SubAssign<&$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn sub_assign(&mut self, rhs: &$t) { *self -= *rhs; } }
                impl MulAssign<$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn mul_assign(&mut self, rhs: $t) { *self *= rhs; } }
                impl MulAssign<&$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn mul_assign(&mut self, rhs: &$t) { *self *= *rhs; } }
                impl DivAssign<$t> for $t { #[inline] fn div_assign(&mut self, rhs: $t) { *self /= rhs; } }
                impl DivAssign<&$t> for $t { #[inline] fn div_assign(&mut self, rhs: &$t) { *self /= *rhs; } }
                impl RemAssign<$t> for $t { #[inline] fn rem_assign(&mut self, rhs: $t) { *self %= rhs; } }
                impl RemAssign<&$t> for $t { #[inline] fn rem_assign(&mut self, rhs: &$t) { *self %= *rhs; } }
                impl BitAndAssign<$t> for $t { #[inline] fn bitand_assign(&mut self, rhs: $t) { *self &= rhs; } }
                impl BitAndAssign<&$t> for $t { #[inline] fn bitand_assign(&mut self, rhs: &$t) { *self &= *rhs; } }
                impl BitOrAssign<$t> for $t { #[inline] fn bitor_assign(&mut self, rhs: $t) { *self |= rhs; } }
                impl BitOrAssign<&$t> for $t { #[inline] fn bitor_assign(&mut self, rhs: &$t) { *self |= *rhs; } }
                impl BitXorAssign<$t> for $t { #[inline] fn bitxor_assign(&mut self, rhs: $t) { *self ^= rhs; } }
                impl BitXorAssign<&$t> for $t { #[inline] fn bitxor_assign(&mut self, rhs: &$t) { *self ^= *rhs; } }
                impl ShlAssign<u32> for $t { #[inline] #[rustc_inherit_overflow_checks] fn shl_assign(&mut self, rhs: u32) { *self <<= rhs; } }
                impl ShlAssign<usize> for $t { #[inline] #[rustc_inherit_overflow_checks] fn shl_assign(&mut self, rhs: usize) { *self <<= rhs; } }
                impl ShrAssign<u32> for $t { #[inline] #[rustc_inherit_overflow_checks] fn shr_assign(&mut self, rhs: u32) { *self >>= rhs; } }
                impl ShrAssign<usize> for $t { #[inline] #[rustc_inherit_overflow_checks] fn shr_assign(&mut self, rhs: usize) { *self >>= rhs; } }
            )*
        };
    }
    impl_prim_assign_ops!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
    impl BitAndAssign<bool> for bool { #[inline] fn bitand_assign(&mut self, rhs: bool) { *self &= rhs; } }
    impl BitAndAssign<&bool> for bool { #[inline] fn bitand_assign(&mut self, rhs: &bool) { *self &= *rhs; } }
    impl BitOrAssign<bool> for bool { #[inline] fn bitor_assign(&mut self, rhs: bool) { *self |= rhs; } }
    impl BitOrAssign<&bool> for bool { #[inline] fn bitor_assign(&mut self, rhs: &bool) { *self |= *rhs; } }
    impl BitXorAssign<bool> for bool { #[inline] fn bitxor_assign(&mut self, rhs: bool) { *self ^= rhs; } }
    impl BitXorAssign<&bool> for bool { #[inline] fn bitxor_assign(&mut self, rhs: &bool) { *self ^= *rhs; } }

    macro_rules! impl_prim_bin_ops {
        ($($t:ty),*) => {
            $(
                impl Add<$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn add(self, rhs: $t) -> $t { self + rhs } }
                impl Add<&$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn add(self, rhs: &$t) -> $t { self + *rhs } }
                impl Add<$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn add(self, rhs: $t) -> $t { *self + rhs } }
                impl Add<&$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn add(self, rhs: &$t) -> $t { *self + *rhs } }
                impl Sub<$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn sub(self, rhs: $t) -> $t { self - rhs } }
                impl Sub<&$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn sub(self, rhs: &$t) -> $t { self - *rhs } }
                impl Sub<$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn sub(self, rhs: $t) -> $t { *self - rhs } }
                impl Sub<&$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn sub(self, rhs: &$t) -> $t { *self - *rhs } }
                impl Mul<$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn mul(self, rhs: $t) -> $t { self * rhs } }
                impl Mul<&$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn mul(self, rhs: &$t) -> $t { self * *rhs } }
                impl Mul<$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn mul(self, rhs: $t) -> $t { *self * rhs } }
                impl Mul<&$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn mul(self, rhs: &$t) -> $t { *self * *rhs } }
                impl Div<$t> for $t { type Output = $t; #[inline] fn div(self, rhs: $t) -> $t { self / rhs } }
                impl Div<&$t> for $t { type Output = $t; #[inline] fn div(self, rhs: &$t) -> $t { self / *rhs } }
                impl Div<$t> for &$t { type Output = $t; #[inline] fn div(self, rhs: $t) -> $t { *self / rhs } }
                impl Div<&$t> for &$t { type Output = $t; #[inline] fn div(self, rhs: &$t) -> $t { *self / *rhs } }
                impl Rem<$t> for $t { type Output = $t; #[inline] fn rem(self, rhs: $t) -> $t { self % rhs } }
                impl Rem<&$t> for $t { type Output = $t; #[inline] fn rem(self, rhs: &$t) -> $t { self % *rhs } }
                impl Rem<$t> for &$t { type Output = $t; #[inline] fn rem(self, rhs: $t) -> $t { *self % rhs } }
                impl Rem<&$t> for &$t { type Output = $t; #[inline] fn rem(self, rhs: &$t) -> $t { *self % *rhs } }
                impl BitAnd<$t> for $t { type Output = $t; #[inline] fn bitand(self, rhs: $t) -> $t { self & rhs } }
                impl BitAnd<&$t> for $t { type Output = $t; #[inline] fn bitand(self, rhs: &$t) -> $t { self & *rhs } }
                impl BitAnd<$t> for &$t { type Output = $t; #[inline] fn bitand(self, rhs: $t) -> $t { *self & rhs } }
                impl BitOr<$t> for $t { type Output = $t; #[inline] fn bitor(self, rhs: $t) -> $t { self | rhs } }
                impl BitOr<&$t> for $t { type Output = $t; #[inline] fn bitor(self, rhs: &$t) -> $t { self | *rhs } }
                impl BitOr<$t> for &$t { type Output = $t; #[inline] fn bitor(self, rhs: $t) -> $t { *self | rhs } }
                impl BitXor<$t> for $t { type Output = $t; #[inline] fn bitxor(self, rhs: $t) -> $t { self ^ rhs } }
                impl BitXor<&$t> for $t { type Output = $t; #[inline] fn bitxor(self, rhs: &$t) -> $t { self ^ *rhs } }
                impl BitXor<$t> for &$t { type Output = $t; #[inline] fn bitxor(self, rhs: $t) -> $t { *self ^ rhs } }
                impl Shl<i8> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: i8) -> $t { self << rhs } }
                impl Shl<i16> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: i16) -> $t { self << rhs } }
                impl Shl<i32> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: i32) -> $t { self << rhs } }
                impl Shl<i64> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: i64) -> $t { self << rhs } }
                impl Shl<i128> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: i128) -> $t { self << rhs } }
                impl Shl<isize> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: isize) -> $t { self << rhs } }
                impl Shl<u8> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: u8) -> $t { self << rhs } }
                impl Shl<u16> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: u16) -> $t { self << rhs } }
                impl Shl<u32> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: u32) -> $t { self << rhs } }
                impl Shl<u64> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: u64) -> $t { self << rhs } }
                impl Shl<u128> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: u128) -> $t { self << rhs } }
                impl Shl<usize> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shl(self, rhs: usize) -> $t { self << rhs } }
                impl Shr<i8> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: i8) -> $t { self >> rhs } }
                impl Shr<i16> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: i16) -> $t { self >> rhs } }
                impl Shr<i32> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: i32) -> $t { self >> rhs } }
                impl Shr<i64> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: i64) -> $t { self >> rhs } }
                impl Shr<i128> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: i128) -> $t { self >> rhs } }
                impl Shr<isize> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: isize) -> $t { self >> rhs } }
                impl Shr<u8> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: u8) -> $t { self >> rhs } }
                impl Shr<u16> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: u16) -> $t { self >> rhs } }
                impl Shr<u32> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: u32) -> $t { self >> rhs } }
                impl Shr<u64> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: u64) -> $t { self >> rhs } }
                impl Shr<u128> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: u128) -> $t { self >> rhs } }
                impl Shr<usize> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn shr(self, rhs: usize) -> $t { self >> rhs } }
                impl Not for $t { type Output = $t; #[inline] fn not(self) -> $t { !self } }
                impl Not for &$t { type Output = $t; #[inline] fn not(self) -> $t { !*self } }
            )*
        };
    }
    impl_prim_bin_ops!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
    macro_rules! impl_prim_float_ops {
        ($($t:ty),*) => {
            $(
                impl Add<$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn add(self, rhs: $t) -> $t { self + rhs } }
                impl Add<&$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn add(self, rhs: &$t) -> $t { self + *rhs } }
                impl Add<$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn add(self, rhs: $t) -> $t { *self + rhs } }
                impl Add<&$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn add(self, rhs: &$t) -> $t { *self + *rhs } }
                impl Sub<$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn sub(self, rhs: $t) -> $t { self - rhs } }
                impl Sub<&$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn sub(self, rhs: &$t) -> $t { self - *rhs } }
                impl Sub<$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn sub(self, rhs: $t) -> $t { *self - rhs } }
                impl Sub<&$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn sub(self, rhs: &$t) -> $t { *self - *rhs } }
                impl Mul<$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn mul(self, rhs: $t) -> $t { self * rhs } }
                impl Mul<&$t> for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn mul(self, rhs: &$t) -> $t { self * *rhs } }
                impl Mul<$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn mul(self, rhs: $t) -> $t { *self * rhs } }
                impl Mul<&$t> for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn mul(self, rhs: &$t) -> $t { *self * *rhs } }
                impl Div<$t> for $t { type Output = $t; #[inline] fn div(self, rhs: $t) -> $t { self / rhs } }
                impl Div<&$t> for $t { type Output = $t; #[inline] fn div(self, rhs: &$t) -> $t { self / *rhs } }
                impl Div<$t> for &$t { type Output = $t; #[inline] fn div(self, rhs: $t) -> $t { *self / rhs } }
                impl Div<&$t> for &$t { type Output = $t; #[inline] fn div(self, rhs: &$t) -> $t { *self / *rhs } }
                impl Rem<$t> for $t { type Output = $t; #[inline] fn rem(self, rhs: $t) -> $t { self % rhs } }
                impl Rem<&$t> for $t { type Output = $t; #[inline] fn rem(self, rhs: &$t) -> $t { self % *rhs } }
                impl Rem<$t> for &$t { type Output = $t; #[inline] fn rem(self, rhs: $t) -> $t { *self % rhs } }
                impl Rem<&$t> for &$t { type Output = $t; #[inline] fn rem(self, rhs: &$t) -> $t { *self % *rhs } }
                impl AddAssign<$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn add_assign(&mut self, rhs: $t) { *self += rhs; } }
                impl AddAssign<&$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn add_assign(&mut self, rhs: &$t) { *self += *rhs; } }
                impl SubAssign<$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn sub_assign(&mut self, rhs: $t) { *self -= rhs; } }
                impl SubAssign<&$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn sub_assign(&mut self, rhs: &$t) { *self -= *rhs; } }
                impl MulAssign<$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn mul_assign(&mut self, rhs: $t) { *self *= rhs; } }
                impl MulAssign<&$t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn mul_assign(&mut self, rhs: &$t) { *self *= *rhs; } }
                impl DivAssign<$t> for $t { #[inline] fn div_assign(&mut self, rhs: $t) { *self /= rhs; } }
                impl DivAssign<&$t> for $t { #[inline] fn div_assign(&mut self, rhs: &$t) { *self /= *rhs; } }
                impl RemAssign<$t> for $t { #[inline] fn rem_assign(&mut self, rhs: $t) { *self %= rhs; } }
                impl RemAssign<&$t> for $t { #[inline] fn rem_assign(&mut self, rhs: &$t) { *self %= *rhs; } }
            )*
        };
    }
    impl_prim_float_ops!(f32, f64);
    macro_rules! impl_prim_neg {
        ($($t:ty),*) => {
            $(
                impl Neg for $t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn neg(self) -> $t { -self } }
                impl Neg for &$t { type Output = $t; #[inline] #[rustc_inherit_overflow_checks] fn neg(self) -> $t { -*self } }
            )*
        };
    }
    impl_prim_neg!(i8, i16, i32, i64, i128, isize, f32, f64);
    impl Not for bool { type Output = bool; #[inline] fn not(self) -> bool { !self } }
    impl Not for &bool { type Output = bool; #[inline] fn not(self) -> bool { !*self } }
    impl BitAnd<bool> for bool { type Output = bool; #[inline] fn bitand(self, rhs: bool) -> bool { self & rhs } }
    impl BitAnd<&bool> for bool { type Output = bool; #[inline] fn bitand(self, rhs: &bool) -> bool { self & *rhs } }
    impl BitAnd<bool> for &bool { type Output = bool; #[inline] fn bitand(self, rhs: bool) -> bool { *self & rhs } }
    impl BitAnd<&bool> for &bool { type Output = bool; #[inline] fn bitand(self, rhs: &bool) -> bool { *self & *rhs } }
    impl BitOr<bool> for bool { type Output = bool; #[inline] fn bitor(self, rhs: bool) -> bool { self | rhs } }
    impl BitOr<&bool> for bool { type Output = bool; #[inline] fn bitor(self, rhs: &bool) -> bool { self | *rhs } }
    impl BitOr<bool> for &bool { type Output = bool; #[inline] fn bitor(self, rhs: bool) -> bool { *self | rhs } }
    impl BitOr<&bool> for &bool { type Output = bool; #[inline] fn bitor(self, rhs: &bool) -> bool { *self | *rhs } }
    impl BitXor<bool> for bool { type Output = bool; #[inline] fn bitxor(self, rhs: bool) -> bool { self ^ rhs } }
    impl BitXor<&bool> for bool { type Output = bool; #[inline] fn bitxor(self, rhs: &bool) -> bool { self ^ *rhs } }
    impl BitXor<bool> for &bool { type Output = bool; #[inline] fn bitxor(self, rhs: bool) -> bool { *self ^ rhs } }
    impl BitXor<&bool> for &bool { type Output = bool; #[inline] fn bitxor(self, rhs: &bool) -> bool { *self ^ *rhs } }

    pub trait Drop {
        fn drop(&mut self);
    }

    pub trait Deref {
        type Target;
        fn deref(&self) -> &Self::Target;
    }

    pub trait DerefMut: Deref {
        fn deref_mut(&mut self) -> &mut Self::Target;
    }

    pub trait Index<Idx> {
        type Output;
        fn index(&self, index: Idx) -> &Self::Output;
    }

    pub trait IndexMut<Idx>: Index<Idx> {
        fn index_mut(&mut self, index: Idx) -> &mut Self::Output;
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct Range<Idx> {
        pub start: Idx,
        pub end: Idx,
    }
    impl<Idx: crate::fmt::Debug> crate::fmt::Debug for Range<Idx> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.start, f)?;
            f.write_str("..")?;
            crate::fmt::Debug::fmt(&self.end, f)
        }
    }

    impl<Idx> Range<Idx> {
        #[inline]
        pub fn is_empty(&self) -> bool where Idx: crate::cmp::PartialOrd {
            !(self.start < self.end)
        }
        #[inline]
        pub fn contains<U>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
            U: ?Sized + crate::cmp::PartialOrd<Idx>,
        {
            self.start <= *item && *item < self.end
        }
    }
    impl<Idx: crate::default::Default> crate::default::Default for Range<Idx> {
        fn default() -> Range<Idx> {
            Range {
                start: Idx::default(),
                end: Idx::default(),
            }
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct RangeFrom<Idx> {
        pub start: Idx,
    }
    impl<Idx: crate::fmt::Debug> crate::fmt::Debug for RangeFrom<Idx> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.start, f)?;
            f.write_str("..")
        }
    }

    impl<Idx> RangeFrom<Idx> {
        pub fn contains<U>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
            U: ?Sized + crate::cmp::PartialOrd<Idx>,
        {
            self.start <= *item
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct RangeTo<Idx> {
        pub end: Idx,
    }
    impl<Idx: crate::fmt::Debug> crate::fmt::Debug for RangeTo<Idx> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("..")?;
            crate::fmt::Debug::fmt(&self.end, f)
        }
    }

    impl<Idx> RangeTo<Idx> {
        pub fn contains<U>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
            U: ?Sized + crate::cmp::PartialOrd<Idx>,
        {
            *item < self.end
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct RangeFull;
    impl crate::fmt::Debug for RangeFull {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("..")
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct RangeInclusive<Idx> {
        pub start: Idx,
        pub end: Idx,
        pub exhausted: bool,
    }
    impl<Idx: crate::fmt::Debug> crate::fmt::Debug for RangeInclusive<Idx> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.start, f)?;
            f.write_str("..=")?;
            crate::fmt::Debug::fmt(&self.end, f)
        }
    }

    impl<Idx> RangeInclusive<Idx> {
        pub const fn new(start: Idx, end: Idx) -> Self {
            RangeInclusive { start, end, exhausted: false }
        }
        pub const fn start(&self) -> &Idx {
            &self.start
        }
        pub const fn end(&self) -> &Idx {
            &self.end
        }
        pub fn into_inner(self) -> (Idx, Idx) {
            (self.start, self.end)
        }
        pub fn is_empty(&self) -> bool where Idx: crate::cmp::PartialOrd {
            self.exhausted || !(self.start <= self.end)
        }
        pub fn contains<U>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
            U: ?Sized + crate::cmp::PartialOrd<Idx>,
        {
            !self.exhausted && self.start <= *item && *item <= self.end
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct RangeToInclusive<Idx> {
        pub end: Idx,
    }
    impl<Idx: crate::fmt::Debug> crate::fmt::Debug for RangeToInclusive<Idx> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("..=")?;
            crate::fmt::Debug::fmt(&self.end, f)
        }
    }

    impl<Idx: crate::hash::Hash> crate::hash::Hash for Range<Idx> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(&self.start, state);
            crate::hash::Hash::hash(&self.end, state);
        }
    }
    impl<Idx: crate::hash::Hash> crate::hash::Hash for RangeFrom<Idx> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(&self.start, state);
        }
    }
    impl<Idx: crate::hash::Hash> crate::hash::Hash for RangeTo<Idx> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(&self.end, state);
        }
    }
    impl crate::hash::Hash for RangeFull {
        fn hash<H: crate::hash::Hasher>(&self, _state: &mut H) {}
    }
    impl<Idx: crate::hash::Hash> crate::hash::Hash for RangeInclusive<Idx> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(&self.start, state);
            crate::hash::Hash::hash(&self.end, state);
            crate::hash::Hash::hash(&self.exhausted, state);
        }
    }
    impl<Idx: crate::hash::Hash> crate::hash::Hash for RangeToInclusive<Idx> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(&self.end, state);
        }
    }

    impl<Idx> RangeToInclusive<Idx> {
        pub fn contains<U>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
            U: ?Sized + crate::cmp::PartialOrd<Idx>,
        {
            *item <= self.end
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Bound<T> {
        Included(T),
        Excluded(T),
        Unbounded,
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum ControlFlow<B, C = ()> {
        Continue(C),
        Break(B),
    }

    impl<B, C> ControlFlow<B, C> {
        #[inline]
        pub fn is_break(&self) -> bool {
            matches!(self, ControlFlow::Break(_))
        }
        #[inline]
        pub fn is_continue(&self) -> bool {
            matches!(self, ControlFlow::Continue(_))
        }
        #[inline]
        pub fn break_value(self) -> crate::option::Option<B> {
            match self {
                ControlFlow::Break(b) => crate::option::Option::Some(b),
                ControlFlow::Continue(_) => crate::option::Option::None,
            }
        }
        #[inline]
        pub fn continue_value(self) -> crate::option::Option<C> {
            match self {
                ControlFlow::Continue(c) => crate::option::Option::Some(c),
                ControlFlow::Break(_) => crate::option::Option::None,
            }
        }
        #[inline]
        pub fn map_break<T, F: crate::ops::FnOnce(B) -> T>(self, f: F) -> ControlFlow<T, C> {
            match self {
                ControlFlow::Continue(c) => ControlFlow::Continue(c),
                ControlFlow::Break(b) => ControlFlow::Break(f(b)),
            }
        }
        #[inline]
        pub fn map_continue<T, F: crate::ops::FnOnce(C) -> T>(self, f: F) -> ControlFlow<B, T> {
            match self {
                ControlFlow::Continue(c) => ControlFlow::Continue(f(c)),
                ControlFlow::Break(b) => ControlFlow::Break(b),
            }
        }
    }
    impl<T> ControlFlow<T, T> {
        #[inline]
        pub fn into_value(self) -> T {
            match self {
                ControlFlow::Continue(x) | ControlFlow::Break(x) => x,
            }
        }
    }

    pub struct Yeet<T>(pub T);

    pub trait FromResidual<R = <Self as Try>::Residual> {
        fn from_residual(residual: R) -> Self;
    }

    pub trait Residual<O> {
        type TryType;
    }

    pub trait Try: FromResidual {
        type Output;
        type Residual;
        fn from_output(output: Self::Output) -> Self;
        fn branch(self) -> ControlFlow<Self::Residual, Self::Output>;
    }

    impl<T> FromResidual<crate::option::Option<crate::convert::Infallible>> for crate::option::Option<T> {
        #[inline]
        fn from_residual(_r: crate::option::Option<crate::convert::Infallible>) -> crate::option::Option<T> {
            crate::option::Option::None
        }
    }

    impl<T> Try for crate::option::Option<T> {
        type Output = T;
        type Residual = crate::option::Option<crate::convert::Infallible>;
        fn from_output(output: T) -> crate::option::Option<T> {
            crate::option::Option::Some(output)
        }
        fn branch(self) -> ControlFlow<crate::option::Option<crate::convert::Infallible>, T> {
            match self {
                crate::option::Option::Some(v) => ControlFlow::Continue(v),
                crate::option::Option::None => ControlFlow::Break(crate::option::Option::None),
            }
        }
    }

    impl<T, E, F: crate::convert::From<E>> FromResidual<crate::result::Result<crate::convert::Infallible, E>> for crate::result::Result<T, F> {
        #[inline]
        fn from_residual(r: crate::result::Result<crate::convert::Infallible, E>) -> crate::result::Result<T, F> {
            match r {
                crate::result::Result::Err(e) => crate::result::Result::Err(crate::convert::From::from(e)),
                crate::result::Result::Ok(inf) => match inf {},
            }
        }
    }

    impl<T, E> Try for crate::result::Result<T, E> {
        type Output = T;
        type Residual = crate::result::Result<crate::convert::Infallible, E>;
        fn from_output(output: T) -> crate::result::Result<T, E> {
            crate::result::Result::Ok(output)
        }
        fn branch(self) -> ControlFlow<crate::result::Result<crate::convert::Infallible, E>, T> {
            match self {
                crate::result::Result::Ok(v) => ControlFlow::Continue(v),
                crate::result::Result::Err(e) => ControlFlow::Break(crate::result::Result::Err(e)),
            }
        }
    }

    impl<B, C> FromResidual<ControlFlow<B, crate::convert::Infallible>> for ControlFlow<B, C> {
        #[inline]
        fn from_residual(r: ControlFlow<B, crate::convert::Infallible>) -> ControlFlow<B, C> {
            match r {
                ControlFlow::Break(b) => ControlFlow::Break(b),
                ControlFlow::Continue(inf) => match inf {},
            }
        }
    }

    impl<B, C> Try for ControlFlow<B, C> {
        type Output = C;
        type Residual = ControlFlow<B, crate::convert::Infallible>;
        #[inline]
        fn from_output(output: C) -> ControlFlow<B, C> {
            ControlFlow::Continue(output)
        }
        #[inline]
        fn branch(self) -> ControlFlow<ControlFlow<B, crate::convert::Infallible>, C> {
            match self {
                ControlFlow::Continue(c) => ControlFlow::Continue(c),
                ControlFlow::Break(b) => ControlFlow::Break(ControlFlow::Break(b)),
            }
        }
    }

    impl<O> Residual<O> for crate::option::Option<crate::convert::Infallible> {
        type TryType = crate::option::Option<O>;
    }

    impl<O, E> Residual<O> for crate::result::Result<crate::convert::Infallible, E> {
        type TryType = crate::result::Result<O, E>;
    }

    impl<B, O> Residual<O> for ControlFlow<B, crate::convert::Infallible> {
        type TryType = ControlFlow<B, O>;
    }

    impl<A: crate::iter::Step> crate::iter::Iterator for Range<A> {
        type Item = A;
        #[inline]
        fn next(&mut self) -> crate::option::Option<A> {
            if self.start < self.end {
                let n = unsafe { crate::iter::Step::forward_unchecked(self.start.clone(), 1) };
                crate::option::Option::Some(crate::mem::replace(&mut self.start, n))
            } else {
                crate::option::Option::None
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
            if self.start < self.end {
                crate::iter::Step::steps_between(&self.start, &self.end)
            } else {
                (0, crate::option::Option::Some(0))
            }
        }
        #[inline]
        fn count(self) -> usize {
            self.size_hint().1.expect("count overflowed usize")
        }
        #[inline]
        fn nth(&mut self, n: usize) -> crate::option::Option<A> {
            if let crate::option::Option::Some(v) =
                crate::iter::Step::forward_checked(self.start.clone(), n)
            {
                if v < self.end {
                    self.start = unsafe { crate::iter::Step::forward_unchecked(v.clone(), 1) };
                    return crate::option::Option::Some(v);
                }
            }
            self.start = self.end.clone();
            crate::option::Option::None
        }
        #[inline]
        fn last(mut self) -> crate::option::Option<A> {
            self.next_back()
        }
        #[inline]
        fn min(mut self) -> crate::option::Option<A> where A: crate::cmp::Ord {
            self.next()
        }
        #[inline]
        fn max(mut self) -> crate::option::Option<A> where A: crate::cmp::Ord {
            self.next_back()
        }
    }
    impl<A: crate::iter::Step> crate::iter::DoubleEndedIterator for Range<A> {
        #[inline]
        fn next_back(&mut self) -> crate::option::Option<A> {
            if self.start < self.end {
                self.end = unsafe { crate::iter::Step::backward_unchecked(self.end.clone(), 1) };
                crate::option::Option::Some(self.end.clone())
            } else {
                crate::option::Option::None
            }
        }
        #[inline]
        fn nth_back(&mut self, n: usize) -> crate::option::Option<A> {
            if let crate::option::Option::Some(v) =
                crate::iter::Step::backward_checked(self.end.clone(), n)
            {
                if v > self.start {
                    self.end = unsafe { crate::iter::Step::backward_unchecked(v, 1) };
                    return crate::option::Option::Some(self.end.clone());
                }
            }
            self.end = self.start.clone();
            crate::option::Option::None
        }
    }
    impl<A: crate::iter::Step> crate::iter::FusedIterator for Range<A> {}
    impl<A: crate::iter::Step> crate::iter::Iterator for RangeFrom<A> {
        type Item = A;
        #[inline]
        fn next(&mut self) -> crate::option::Option<A> {
            let n = crate::iter::Step::forward(self.start.clone(), 1);
            crate::option::Option::Some(crate::mem::replace(&mut self.start, n))
        }
        #[inline]
        fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
            (usize::MAX, crate::option::Option::None)
        }
        #[inline]
        fn nth(&mut self, n: usize) -> crate::option::Option<A> {
            let v = crate::iter::Step::forward(self.start.clone(), n);
            self.start = crate::iter::Step::forward(v.clone(), 1);
            crate::option::Option::Some(v)
        }
    }
    impl<A: crate::iter::Step> crate::iter::FusedIterator for RangeFrom<A> {}
    impl<A: crate::iter::Step> crate::iter::Iterator for RangeInclusive<A> {
        type Item = A;
        #[inline]
        fn next(&mut self) -> crate::option::Option<A> {
            if self.is_empty() {
                return crate::option::Option::None;
            }
            if self.start < self.end {
                let n = unsafe { crate::iter::Step::forward_unchecked(self.start.clone(), 1) };
                crate::option::Option::Some(crate::mem::replace(&mut self.start, n))
            } else {
                self.exhausted = true;
                crate::option::Option::Some(self.start.clone())
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
            if self.is_empty() {
                return (0, crate::option::Option::Some(0));
            }
            let (lo, hi) = crate::iter::Step::steps_between(&self.start, &self.end);
            (lo.saturating_add(1), hi.and_then(|h| h.checked_add(1)))
        }
        #[inline]
        fn count(self) -> usize {
            self.size_hint().1.expect("count overflowed usize")
        }
        #[inline]
        fn nth(&mut self, n: usize) -> crate::option::Option<A> {
            if self.is_empty() {
                return crate::option::Option::None;
            }
            if let crate::option::Option::Some(v) =
                crate::iter::Step::forward_checked(self.start.clone(), n)
            {
                if v < self.end {
                    self.start = unsafe { crate::iter::Step::forward_unchecked(v.clone(), 1) };
                    return crate::option::Option::Some(v);
                }
                if v == self.end {
                    self.start = v.clone();
                    self.exhausted = true;
                    return crate::option::Option::Some(v);
                }
            }
            self.start = self.end.clone();
            self.exhausted = true;
            crate::option::Option::None
        }
        #[inline]
        fn last(mut self) -> crate::option::Option<A> {
            self.next_back()
        }
        #[inline]
        fn min(mut self) -> crate::option::Option<A> where A: crate::cmp::Ord {
            self.next()
        }
        #[inline]
        fn max(mut self) -> crate::option::Option<A> where A: crate::cmp::Ord {
            self.next_back()
        }
    }
    impl<A: crate::iter::Step> crate::iter::DoubleEndedIterator for RangeInclusive<A> {
        #[inline]
        fn next_back(&mut self) -> crate::option::Option<A> {
            if self.is_empty() {
                return crate::option::Option::None;
            }
            if self.start < self.end {
                let n = unsafe { crate::iter::Step::backward_unchecked(self.end.clone(), 1) };
                crate::option::Option::Some(crate::mem::replace(&mut self.end, n))
            } else {
                self.exhausted = true;
                crate::option::Option::Some(self.end.clone())
            }
        }
        #[inline]
        fn nth_back(&mut self, n: usize) -> crate::option::Option<A> {
            if self.is_empty() {
                return crate::option::Option::None;
            }
            if let crate::option::Option::Some(v) =
                crate::iter::Step::backward_checked(self.end.clone(), n)
            {
                if v > self.start {
                    self.end = unsafe { crate::iter::Step::backward_unchecked(v.clone(), 1) };
                    return crate::option::Option::Some(v);
                }
                if v == self.start {
                    self.end = v.clone();
                    self.exhausted = true;
                    return crate::option::Option::Some(v);
                }
            }
            self.end = self.start.clone();
            self.exhausted = true;
            crate::option::Option::None
        }
    }
    impl<A: crate::iter::Step> crate::iter::FusedIterator for RangeInclusive<A> {}

    macro_rules! impl_exact_size_ranges {
        ($range:ident: $($t:ty)*) => {
            $(impl crate::iter::ExactSizeIterator for $range<$t> {})*
        };
    }
    impl_exact_size_ranges!(Range: usize u8 u16 u32 isize i8 i16 i32);
    impl_exact_size_ranges!(RangeInclusive: u8 u16 i8 i16);

    impl<T: ?Sized> Deref for &T {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { *self }
    }
    impl<T: ?Sized> Deref for &mut T {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { *self }
    }
    impl<T: ?Sized> DerefMut for &mut T {
        #[inline]
        fn deref_mut(&mut self) -> &mut T { *self }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
    pub enum Bound<T> {
        Included(T),
        Excluded(T),
        Unbounded,
    }

    impl<T> Bound<T> {
        pub fn as_ref(&self) -> Bound<&T> {
            match self {
                Bound::Included(x) => Bound::Included(x),
                Bound::Excluded(x) => Bound::Excluded(x),
                Bound::Unbounded => Bound::Unbounded,
            }
        }
        pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Bound<U> {
            match self {
                Bound::Included(x) => Bound::Included(f(x)),
                Bound::Excluded(x) => Bound::Excluded(f(x)),
                Bound::Unbounded => Bound::Unbounded,
            }
        }
    }

    impl<T: crate::clone::Clone> Bound<&T> {
        pub fn cloned(self) -> Bound<T> {
            match self {
                Bound::Included(x) => Bound::Included(crate::clone::Clone::clone(x)),
                Bound::Excluded(x) => Bound::Excluded(crate::clone::Clone::clone(x)),
                Bound::Unbounded => Bound::Unbounded,
            }
        }
    }

    impl<T: crate::marker::Copy> Bound<&T> {
        pub fn copied(self) -> Bound<T> {
            match self {
                Bound::Included(x) => Bound::Included(*x),
                Bound::Excluded(x) => Bound::Excluded(*x),
                Bound::Unbounded => Bound::Unbounded,
            }
        }
    }

    pub trait RangeBounds<T: ?Sized> {
        fn start_bound(&self) -> Bound<&T>;
        fn end_bound(&self) -> Bound<&T>;
        fn contains<U>(&self, item: &U) -> bool
        where
            T: crate::cmp::PartialOrd<U>,
            U: ?Sized + crate::cmp::PartialOrd<T>,
        {
            let ok_start = match self.start_bound() {
                Bound::Included(s) => *item >= *s,
                Bound::Excluded(s) => *item > *s,
                Bound::Unbounded => true,
            };
            let ok_end = match self.end_bound() {
                Bound::Included(e) => *item <= *e,
                Bound::Excluded(e) => *item < *e,
                Bound::Unbounded => true,
            };
            ok_start && ok_end
        }
        fn is_empty(&self) -> bool where T: crate::cmp::PartialOrd {
            match (self.start_bound(), self.end_bound()) {
                (Bound::Unbounded, _) | (_, Bound::Unbounded) => false,
                (Bound::Included(s), Bound::Excluded(e))
                | (Bound::Excluded(s), Bound::Included(e))
                | (Bound::Excluded(s), Bound::Excluded(e)) => !(*s < *e),
                (Bound::Included(s), Bound::Included(e)) => !(*s <= *e),
            }
        }
    }
    impl<T> RangeBounds<T> for Range<T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Included(&self.start) }
        fn end_bound(&self) -> Bound<&T> { Bound::Excluded(&self.end) }
    }
    impl<T> RangeBounds<T> for RangeFrom<T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Included(&self.start) }
        fn end_bound(&self) -> Bound<&T> { Bound::Unbounded }
    }
    impl<T> RangeBounds<T> for RangeTo<T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Unbounded }
        fn end_bound(&self) -> Bound<&T> { Bound::Excluded(&self.end) }
    }
    impl<T> RangeBounds<T> for RangeInclusive<T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Included(&self.start) }
        fn end_bound(&self) -> Bound<&T> { Bound::Included(&self.end) }
    }
    impl<T> RangeBounds<T> for RangeToInclusive<T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Unbounded }
        fn end_bound(&self) -> Bound<&T> { Bound::Included(&self.end) }
    }
    impl<T: ?Sized> RangeBounds<T> for RangeFull {
        fn start_bound(&self) -> Bound<&T> { Bound::Unbounded }
        fn end_bound(&self) -> Bound<&T> { Bound::Unbounded }
    }
    impl<T: ?Sized> RangeBounds<T> for (Bound<&T>, Bound<&T>) {
        fn start_bound(&self) -> Bound<&T> { self.0 }
        fn end_bound(&self) -> Bound<&T> { self.1 }
    }
    impl<T> RangeBounds<T> for (Bound<T>, Bound<T>) {
        fn start_bound(&self) -> Bound<&T> { self.0.as_ref() }
        fn end_bound(&self) -> Bound<&T> { self.1.as_ref() }
    }
    impl<T: ?Sized> RangeBounds<T> for Range<&T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Included(self.start) }
        fn end_bound(&self) -> Bound<&T> { Bound::Excluded(self.end) }
    }
    impl<T: ?Sized> RangeBounds<T> for RangeFrom<&T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Included(self.start) }
        fn end_bound(&self) -> Bound<&T> { Bound::Unbounded }
    }
    impl<T: ?Sized> RangeBounds<T> for RangeTo<&T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Unbounded }
        fn end_bound(&self) -> Bound<&T> { Bound::Excluded(self.end) }
    }
    impl<T: ?Sized> RangeBounds<T> for RangeInclusive<&T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Included(self.start) }
        fn end_bound(&self) -> Bound<&T> { Bound::Included(self.end) }
    }
    impl<T: ?Sized> RangeBounds<T> for RangeToInclusive<&T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Unbounded }
        fn end_bound(&self) -> Bound<&T> { Bound::Included(self.end) }
    }
}

pub mod __fmath {
    extern "C" {
        #[link_name = "round"] fn c_round(x: f64) -> f64;
        #[link_name = "roundf"] fn c_roundf(x: f32) -> f32;
        #[link_name = "pow"] fn c_pow(x: f64, y: f64) -> f64;
        #[link_name = "powf"] fn c_powf(x: f32, y: f32) -> f32;
        #[link_name = "exp"] fn c_exp(x: f64) -> f64;
        #[link_name = "expf"] fn c_expf(x: f32) -> f32;
        #[link_name = "log"] fn c_log(x: f64) -> f64;
        #[link_name = "logf"] fn c_logf(x: f32) -> f32;
        #[link_name = "log2"] fn c_log2(x: f64) -> f64;
        #[link_name = "log2f"] fn c_log2f(x: f32) -> f32;
        #[link_name = "log10"] fn c_log10(x: f64) -> f64;
        #[link_name = "log10f"] fn c_log10f(x: f32) -> f32;
        #[link_name = "sin"] fn c_sin(x: f64) -> f64;
        #[link_name = "sinf"] fn c_sinf(x: f32) -> f32;
        #[link_name = "cos"] fn c_cos(x: f64) -> f64;
        #[link_name = "cosf"] fn c_cosf(x: f32) -> f32;
        #[link_name = "tan"] fn c_tan(x: f64) -> f64;
        #[link_name = "tanf"] fn c_tanf(x: f32) -> f32;
        #[link_name = "asin"] fn c_asin(x: f64) -> f64;
        #[link_name = "asinf"] fn c_asinf(x: f32) -> f32;
        #[link_name = "acos"] fn c_acos(x: f64) -> f64;
        #[link_name = "acosf"] fn c_acosf(x: f32) -> f32;
        #[link_name = "atan"] fn c_atan(x: f64) -> f64;
        #[link_name = "atanf"] fn c_atanf(x: f32) -> f32;
        #[link_name = "atan2"] fn c_atan2(y: f64, x: f64) -> f64;
        #[link_name = "atan2f"] fn c_atan2f(y: f32, x: f32) -> f32;
        #[link_name = "sinh"] fn c_sinh(x: f64) -> f64;
        #[link_name = "sinhf"] fn c_sinhf(x: f32) -> f32;
        #[link_name = "cosh"] fn c_cosh(x: f64) -> f64;
        #[link_name = "coshf"] fn c_coshf(x: f32) -> f32;
        #[link_name = "tanh"] fn c_tanh(x: f64) -> f64;
        #[link_name = "tanhf"] fn c_tanhf(x: f32) -> f32;
        #[link_name = "asinh"] fn c_asinh(x: f64) -> f64;
        #[link_name = "asinhf"] fn c_asinhf(x: f32) -> f32;
        #[link_name = "acosh"] fn c_acosh(x: f64) -> f64;
        #[link_name = "acoshf"] fn c_acoshf(x: f32) -> f32;
        #[link_name = "atanh"] fn c_atanh(x: f64) -> f64;
        #[link_name = "atanhf"] fn c_atanhf(x: f32) -> f32;
        #[link_name = "cbrt"] fn c_cbrt(x: f64) -> f64;
        #[link_name = "cbrtf"] fn c_cbrtf(x: f32) -> f32;
        #[link_name = "hypot"] fn c_hypot(x: f64, y: f64) -> f64;
        #[link_name = "hypotf"] fn c_hypotf(x: f32, y: f32) -> f32;
        #[link_name = "exp2"] fn c_exp2(x: f64) -> f64;
        #[link_name = "exp2f"] fn c_exp2f(x: f32) -> f32;
        #[link_name = "expm1"] fn c_expm1(x: f64) -> f64;
        #[link_name = "expm1f"] fn c_expm1f(x: f32) -> f32;
        #[link_name = "log1p"] fn c_log1p(x: f64) -> f64;
        #[link_name = "log1pf"] fn c_log1pf(x: f32) -> f32;
        #[link_name = "fma"] fn c_fma(x: f64, y: f64, z: f64) -> f64;
        #[link_name = "fmaf"] fn c_fmaf(x: f32, y: f32, z: f32) -> f32;
        #[link_name = "rint"] fn c_rint(x: f64) -> f64;
        #[link_name = "rintf"] fn c_rintf(x: f32) -> f32;
    }
    #[inline] pub fn round(x: f64) -> f64 { unsafe { c_round(x) } }
    #[inline] pub fn roundf(x: f32) -> f32 { unsafe { c_roundf(x) } }
    #[inline] pub fn rint(x: f64) -> f64 { unsafe { c_rint(x) } }
    #[inline] pub fn rintf(x: f32) -> f32 { unsafe { c_rintf(x) } }
    #[inline] pub fn pow(x: f64, y: f64) -> f64 { unsafe { c_pow(x, y) } }
    #[inline] pub fn powf(x: f32, y: f32) -> f32 { unsafe { c_powf(x, y) } }
    #[inline] pub fn exp(x: f64) -> f64 { unsafe { c_exp(x) } }
    #[inline] pub fn expf(x: f32) -> f32 { unsafe { c_expf(x) } }
    #[inline] pub fn log(x: f64) -> f64 { unsafe { c_log(x) } }
    #[inline] pub fn logf(x: f32) -> f32 { unsafe { c_logf(x) } }
    #[inline] pub fn log2(x: f64) -> f64 { unsafe { c_log2(x) } }
    #[inline] pub fn log2f(x: f32) -> f32 { unsafe { c_log2f(x) } }
    #[inline] pub fn log10(x: f64) -> f64 { unsafe { c_log10(x) } }
    #[inline] pub fn log10f(x: f32) -> f32 { unsafe { c_log10f(x) } }
    #[inline] pub fn sin(x: f64) -> f64 { unsafe { c_sin(x) } }
    #[inline] pub fn sinf(x: f32) -> f32 { unsafe { c_sinf(x) } }
    #[inline] pub fn cos(x: f64) -> f64 { unsafe { c_cos(x) } }
    #[inline] pub fn cosf(x: f32) -> f32 { unsafe { c_cosf(x) } }
    #[inline] pub fn tan(x: f64) -> f64 { unsafe { c_tan(x) } }
    #[inline] pub fn tanf(x: f32) -> f32 { unsafe { c_tanf(x) } }
    #[inline] pub fn asin(x: f64) -> f64 { unsafe { c_asin(x) } }
    #[inline] pub fn asinf(x: f32) -> f32 { unsafe { c_asinf(x) } }
    #[inline] pub fn acos(x: f64) -> f64 { unsafe { c_acos(x) } }
    #[inline] pub fn acosf(x: f32) -> f32 { unsafe { c_acosf(x) } }
    #[inline] pub fn atan(x: f64) -> f64 { unsafe { c_atan(x) } }
    #[inline] pub fn atanf(x: f32) -> f32 { unsafe { c_atanf(x) } }
    #[inline] pub fn atan2(y: f64, x: f64) -> f64 { unsafe { c_atan2(y, x) } }
    #[inline] pub fn atan2f(y: f32, x: f32) -> f32 { unsafe { c_atan2f(y, x) } }
    #[inline] pub fn sinh(x: f64) -> f64 { unsafe { c_sinh(x) } }
    #[inline] pub fn sinhf(x: f32) -> f32 { unsafe { c_sinhf(x) } }
    #[inline] pub fn cosh(x: f64) -> f64 { unsafe { c_cosh(x) } }
    #[inline] pub fn coshf(x: f32) -> f32 { unsafe { c_coshf(x) } }
    #[inline] pub fn tanh(x: f64) -> f64 { unsafe { c_tanh(x) } }
    #[inline] pub fn tanhf(x: f32) -> f32 { unsafe { c_tanhf(x) } }
    #[inline] pub fn asinh(x: f64) -> f64 { unsafe { c_asinh(x) } }
    #[inline] pub fn asinhf(x: f32) -> f32 { unsafe { c_asinhf(x) } }
    #[inline] pub fn acosh(x: f64) -> f64 { unsafe { c_acosh(x) } }
    #[inline] pub fn acoshf(x: f32) -> f32 { unsafe { c_acoshf(x) } }
    #[inline] pub fn atanh(x: f64) -> f64 { unsafe { c_atanh(x) } }
    #[inline] pub fn atanhf(x: f32) -> f32 { unsafe { c_atanhf(x) } }
    #[inline] pub fn cbrt(x: f64) -> f64 { unsafe { c_cbrt(x) } }
    #[inline] pub fn cbrtf(x: f32) -> f32 { unsafe { c_cbrtf(x) } }
    #[inline] pub fn hypot(x: f64, y: f64) -> f64 { unsafe { c_hypot(x, y) } }
    #[inline] pub fn hypotf(x: f32, y: f32) -> f32 { unsafe { c_hypotf(x, y) } }
    #[inline] pub fn exp2(x: f64) -> f64 { unsafe { c_exp2(x) } }
    #[inline] pub fn exp2f(x: f32) -> f32 { unsafe { c_exp2f(x) } }
    #[inline] pub fn expm1(x: f64) -> f64 { unsafe { c_expm1(x) } }
    #[inline] pub fn expm1f(x: f32) -> f32 { unsafe { c_expm1f(x) } }
    #[inline] pub fn log1p(x: f64) -> f64 { unsafe { c_log1p(x) } }
    #[inline] pub fn log1pf(x: f32) -> f32 { unsafe { c_log1pf(x) } }
    #[inline] pub fn fma(x: f64, y: f64, z: f64) -> f64 { unsafe { c_fma(x, y, z) } }
    #[inline] pub fn fmaf(x: f32, y: f32, z: f32) -> f32 { unsafe { c_fmaf(x, y, z) } }
    #[inline] pub fn sin_cos_f64(x: f64) -> (f64, f64) { unsafe { (c_sin(x), c_cos(x)) } }
    #[inline] pub fn sin_cos_f32(x: f32) -> (f32, f32) { unsafe { (c_sinf(x), c_cosf(x)) } }
    #[inline] pub fn rem_euclid_f64(a: f64, b: f64) -> f64 {
        let r = a % b;
        if r < 0.0 { r + b.abs() } else { r }
    }
    #[inline] pub fn rem_euclid_f32(a: f32, b: f32) -> f32 {
        let r = a % b;
        if r < 0.0 { r + b.abs() } else { r }
    }
    #[inline] pub fn div_euclid_f64(a: f64, b: f64) -> f64 {
        let q = (a / b).trunc();
        if a % b < 0.0 {
            if b > 0.0 { q - 1.0 } else { q + 1.0 }
        } else {
            q
        }
    }
    #[inline] pub fn div_euclid_f32(a: f32, b: f32) -> f32 {
        let q = (a / b).trunc();
        if a % b < 0.0 {
            if b > 0.0 { q - 1.0 } else { q + 1.0 }
        } else {
            q
        }
    }
    pub fn powi_f64(mut base: f64, exp: i32) -> f64 {
        let mut n: i64 = exp as i64;
        if n < 0 {
            base = 1.0 / base;
            n = -n;
        }
        let mut acc: f64 = 1.0;
        while n > 0 {
            if (n & 1) != 0 { acc = acc * base; }
            base = base * base;
            n >>= 1;
        }
        acc
    }
    pub fn powi_f32(mut base: f32, exp: i32) -> f32 {
        let mut n: i64 = exp as i64;
        if n < 0 {
            base = 1.0 / base;
            n = -n;
        }
        let mut acc: f32 = 1.0;
        while n > 0 {
            if (n & 1) != 0 { acc = acc * base; }
            base = base * base;
            n >>= 1;
        }
        acc
    }
    #[inline] pub fn midpoint_f64(a: f64, b: f64) -> f64 {
        let lo: f64 = 4.450147717014403e-308;
        let hi: f64 = 8.988465674311579e+307;
        let aa = a.abs();
        let ba = b.abs();
        if aa <= hi && ba <= hi {
            (a + b) * 0.5
        } else if aa < lo {
            a + (b * 0.5)
        } else if ba < lo {
            (a * 0.5) + b
        } else {
            (a * 0.5) + (b * 0.5)
        }
    }
    #[inline] pub fn midpoint_f32(a: f32, b: f32) -> f32 {
        let lo: f32 = 2.3509887e-38;
        let hi: f32 = 1.7014117e+38;
        let aa = a.abs();
        let ba = b.abs();
        if aa <= hi && ba <= hi {
            (a + b) * 0.5
        } else if aa < lo {
            a + (b * 0.5)
        } else if ba < lo {
            (a * 0.5) + b
        } else {
            (a * 0.5) + (b * 0.5)
        }
    }
}

pub mod num {
    use crate::result::Result;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum FpCategory {
        Nan,
        Infinite,
        Zero,
        Subnormal,
        Normal,
    }

    pub fn classify_f32(x: f32) -> FpCategory {
        let bits = x.to_bits();
        let exp = (bits >> 23) & 0xff;
        let mant = bits & 0x7f_ffff;
        if exp == 0 {
            if mant == 0 { FpCategory::Zero } else { FpCategory::Subnormal }
        } else if exp == 0xff {
            if mant == 0 { FpCategory::Infinite } else { FpCategory::Nan }
        } else {
            FpCategory::Normal
        }
    }

    pub fn classify_f64(x: f64) -> FpCategory {
        let bits = x.to_bits();
        let exp = (bits >> 52) & 0x7ff;
        let mant = bits & 0xf_ffff_ffff_ffff;
        if exp == 0 {
            if mant == 0 { FpCategory::Zero } else { FpCategory::Subnormal }
        } else if exp == 0x7ff {
            if mant == 0 { FpCategory::Infinite } else { FpCategory::Nan }
        } else {
            FpCategory::Normal
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
    pub enum IntErrorKind {
        Empty,
        InvalidDigit,
        PosOverflow,
        NegOverflow,
        Zero,
        NotAPowerOfTwo,
    }
    impl IntErrorKind {
        const fn description(&self) -> &'static str {
            match self {
                IntErrorKind::Empty => "cannot parse integer from empty string",
                IntErrorKind::InvalidDigit => "invalid digit found in string",
                IntErrorKind::PosOverflow => "number too large to fit in target type",
                IntErrorKind::NegOverflow => "number too small to fit in target type",
                IntErrorKind::Zero => "number would be zero for non-zero type",
                IntErrorKind::NotAPowerOfTwo => "number is not a power of two",
            }
        }
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct ParseIntError {
        pub(crate) kind: IntErrorKind,
    }
    impl ParseIntError {
        pub const fn kind(&self) -> &IntErrorKind { &self.kind }
    }
    impl crate::fmt::Display for ParseIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(self.kind.description())
        }
    }
    impl crate::error::Error for ParseIntError {}
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct TryFromIntError(pub(crate) IntErrorKind);
    impl TryFromIntError {
        pub const fn kind(&self) -> &IntErrorKind { &self.0 }
        pub(crate) const fn __out_of_range(negative: bool) -> TryFromIntError {
            TryFromIntError(if negative { IntErrorKind::NegOverflow } else { IntErrorKind::PosOverflow })
        }
    }
    impl crate::fmt::Display for TryFromIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(self.0.description())
        }
    }
    impl crate::error::Error for TryFromIntError {}

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum FloatErrorKind {
        Empty,
        Invalid,
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct ParseFloatError {
        kind: FloatErrorKind,
    }
    impl ParseFloatError {
        pub(crate) const fn __for(text: &str) -> ParseFloatError {
            let kind = if text.is_empty() { FloatErrorKind::Empty } else { FloatErrorKind::Invalid };
            ParseFloatError { kind }
        }
    }
    impl crate::fmt::Display for ParseFloatError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(match self.kind {
                FloatErrorKind::Empty => "cannot parse float from empty string",
                FloatErrorKind::Invalid => "invalid float literal",
            })
        }
    }
    impl crate::error::Error for ParseFloatError {}

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct Wrapping<T>(pub T);

    macro_rules! __impl_wrapping_binop {
        ($t:ty, $tr:ident, $fn:ident, $op:ident) => {
            impl crate::ops::$tr<Wrapping<$t>> for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn $fn(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping((self.0).$op(rhs.0)) }
            }
            impl<'a> crate::ops::$tr<&'a Wrapping<$t>> for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn $fn(self, rhs: &'a Wrapping<$t>) -> Wrapping<$t> { Wrapping((self.0).$op(rhs.0)) }
            }
            impl<'a> crate::ops::$tr<Wrapping<$t>> for &'a Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn $fn(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping((self.0).$op(rhs.0)) }
            }
            impl<'a, 'b> crate::ops::$tr<&'b Wrapping<$t>> for &'a Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn $fn(self, rhs: &'b Wrapping<$t>) -> Wrapping<$t> { Wrapping((self.0).$op(rhs.0)) }
            }
        };
    }

    macro_rules! __impl_wrapping_bitop {
        ($t:ty, $tr:ident, $fn:ident, $tok:tt) => {
            impl crate::ops::$tr<Wrapping<$t>> for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn $fn(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0 $tok rhs.0) }
            }
            impl<'a> crate::ops::$tr<&'a Wrapping<$t>> for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn $fn(self, rhs: &'a Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0 $tok rhs.0) }
            }
            impl<'a> crate::ops::$tr<Wrapping<$t>> for &'a Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn $fn(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0 $tok rhs.0) }
            }
            impl<'a, 'b> crate::ops::$tr<&'b Wrapping<$t>> for &'a Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn $fn(self, rhs: &'b Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0 $tok rhs.0) }
            }
        };
    }

    macro_rules! __impl_wrapping_int {
        ($($t:ty),*) => {$(
            __impl_wrapping_binop!($t, Add, add, wrapping_add);
            __impl_wrapping_binop!($t, Sub, sub, wrapping_sub);
            __impl_wrapping_binop!($t, Mul, mul, wrapping_mul);
            __impl_wrapping_binop!($t, Div, div, wrapping_div);
            __impl_wrapping_binop!($t, Rem, rem, wrapping_rem);
            impl crate::ops::Neg for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn neg(self) -> Wrapping<$t> { Wrapping(self.0.wrapping_neg()) }
            }
            impl<'a> crate::ops::Neg for &'a Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn neg(self) -> Wrapping<$t> { Wrapping(self.0.wrapping_neg()) }
            }
            impl crate::ops::Not for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn not(self) -> Wrapping<$t> { Wrapping(!self.0) }
            }
            impl<'a> crate::ops::Not for &'a Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn not(self) -> Wrapping<$t> { Wrapping(!self.0) }
            }
            __impl_wrapping_bitop!($t, BitAnd, bitand, &);
            __impl_wrapping_bitop!($t, BitOr, bitor, |);
            __impl_wrapping_bitop!($t, BitXor, bitxor, ^);
            impl crate::ops::Shl<usize> for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn shl(self, rhs: usize) -> Wrapping<$t> { Wrapping(self.0.wrapping_shl(rhs as u32)) }
            }
            impl crate::ops::Shr<usize> for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn shr(self, rhs: usize) -> Wrapping<$t> { Wrapping(self.0.wrapping_shr(rhs as u32)) }
            }
            impl crate::ops::AddAssign<Wrapping<$t>> for Wrapping<$t> {
                fn add_assign(&mut self, rhs: Wrapping<$t>) { self.0 = self.0.wrapping_add(rhs.0); }
            }
            impl<'a> crate::ops::AddAssign<&'a Wrapping<$t>> for Wrapping<$t> {
                fn add_assign(&mut self, rhs: &'a Wrapping<$t>) { self.0 = self.0.wrapping_add(rhs.0); }
            }
            impl crate::ops::AddAssign<$t> for Wrapping<$t> {
                fn add_assign(&mut self, rhs: $t) { self.0 = self.0.wrapping_add(rhs); }
            }
            impl crate::ops::SubAssign<Wrapping<$t>> for Wrapping<$t> {
                fn sub_assign(&mut self, rhs: Wrapping<$t>) { self.0 = self.0.wrapping_sub(rhs.0); }
            }
            impl<'a> crate::ops::SubAssign<&'a Wrapping<$t>> for Wrapping<$t> {
                fn sub_assign(&mut self, rhs: &'a Wrapping<$t>) { self.0 = self.0.wrapping_sub(rhs.0); }
            }
            impl crate::ops::SubAssign<$t> for Wrapping<$t> {
                fn sub_assign(&mut self, rhs: $t) { self.0 = self.0.wrapping_sub(rhs); }
            }
            impl crate::ops::MulAssign<Wrapping<$t>> for Wrapping<$t> {
                fn mul_assign(&mut self, rhs: Wrapping<$t>) { self.0 = self.0.wrapping_mul(rhs.0); }
            }
            impl<'a> crate::ops::MulAssign<&'a Wrapping<$t>> for Wrapping<$t> {
                fn mul_assign(&mut self, rhs: &'a Wrapping<$t>) { self.0 = self.0.wrapping_mul(rhs.0); }
            }
            impl crate::ops::MulAssign<$t> for Wrapping<$t> {
                fn mul_assign(&mut self, rhs: $t) { self.0 = self.0.wrapping_mul(rhs); }
            }
            impl crate::ops::DivAssign<Wrapping<$t>> for Wrapping<$t> {
                fn div_assign(&mut self, rhs: Wrapping<$t>) { self.0 = self.0.wrapping_div(rhs.0); }
            }
            impl<'a> crate::ops::DivAssign<&'a Wrapping<$t>> for Wrapping<$t> {
                fn div_assign(&mut self, rhs: &'a Wrapping<$t>) { self.0 = self.0.wrapping_div(rhs.0); }
            }
            impl crate::ops::DivAssign<$t> for Wrapping<$t> {
                fn div_assign(&mut self, rhs: $t) { self.0 = self.0.wrapping_div(rhs); }
            }
            impl crate::ops::RemAssign<Wrapping<$t>> for Wrapping<$t> {
                fn rem_assign(&mut self, rhs: Wrapping<$t>) { self.0 = self.0.wrapping_rem(rhs.0); }
            }
            impl<'a> crate::ops::RemAssign<&'a Wrapping<$t>> for Wrapping<$t> {
                fn rem_assign(&mut self, rhs: &'a Wrapping<$t>) { self.0 = self.0.wrapping_rem(rhs.0); }
            }
            impl crate::ops::RemAssign<$t> for Wrapping<$t> {
                fn rem_assign(&mut self, rhs: $t) { self.0 = self.0.wrapping_rem(rhs); }
            }
            impl crate::ops::BitAndAssign<Wrapping<$t>> for Wrapping<$t> {
                fn bitand_assign(&mut self, rhs: Wrapping<$t>) { self.0 &= rhs.0; }
            }
            impl<'a> crate::ops::BitAndAssign<&'a Wrapping<$t>> for Wrapping<$t> {
                fn bitand_assign(&mut self, rhs: &'a Wrapping<$t>) { self.0 &= rhs.0; }
            }
            impl crate::ops::BitAndAssign<$t> for Wrapping<$t> {
                fn bitand_assign(&mut self, rhs: $t) { self.0 &= rhs; }
            }
            impl crate::ops::BitOrAssign<Wrapping<$t>> for Wrapping<$t> {
                fn bitor_assign(&mut self, rhs: Wrapping<$t>) { self.0 |= rhs.0; }
            }
            impl<'a> crate::ops::BitOrAssign<&'a Wrapping<$t>> for Wrapping<$t> {
                fn bitor_assign(&mut self, rhs: &'a Wrapping<$t>) { self.0 |= rhs.0; }
            }
            impl crate::ops::BitOrAssign<$t> for Wrapping<$t> {
                fn bitor_assign(&mut self, rhs: $t) { self.0 |= rhs; }
            }
            impl crate::ops::BitXorAssign<Wrapping<$t>> for Wrapping<$t> {
                fn bitxor_assign(&mut self, rhs: Wrapping<$t>) { self.0 ^= rhs.0; }
            }
            impl<'a> crate::ops::BitXorAssign<&'a Wrapping<$t>> for Wrapping<$t> {
                fn bitxor_assign(&mut self, rhs: &'a Wrapping<$t>) { self.0 ^= rhs.0; }
            }
            impl crate::ops::BitXorAssign<$t> for Wrapping<$t> {
                fn bitxor_assign(&mut self, rhs: $t) { self.0 ^= rhs; }
            }
            impl crate::ops::ShlAssign<usize> for Wrapping<$t> {
                fn shl_assign(&mut self, rhs: usize) { self.0 = self.0.wrapping_shl(rhs as u32); }
            }
            impl crate::ops::ShrAssign<usize> for Wrapping<$t> {
                fn shr_assign(&mut self, rhs: usize) { self.0 = self.0.wrapping_shr(rhs as u32); }
            }
            impl crate::iter::Sum<Wrapping<$t>> for Wrapping<$t> {
                fn sum<I: crate::iter::Iterator<Item = Wrapping<$t>>>(mut iter: I) -> Wrapping<$t> {
                    let mut acc = Wrapping(0 as $t);
                    while let crate::option::Option::Some(x) = iter.next() {
                        acc = Wrapping(acc.0.wrapping_add(x.0));
                    }
                    acc
                }
            }
            impl crate::iter::Sum<&Wrapping<$t>> for Wrapping<$t> {
                fn sum<I: crate::iter::Iterator<Item = &Wrapping<$t>>>(mut iter: I) -> Wrapping<$t> {
                    let mut acc = Wrapping(0 as $t);
                    while let crate::option::Option::Some(x) = iter.next() {
                        acc = Wrapping(acc.0.wrapping_add(x.0));
                    }
                    acc
                }
            }
            impl crate::iter::Product<Wrapping<$t>> for Wrapping<$t> {
                fn product<I: crate::iter::Iterator<Item = Wrapping<$t>>>(mut iter: I) -> Wrapping<$t> {
                    let mut acc = Wrapping(1 as $t);
                    while let crate::option::Option::Some(x) = iter.next() {
                        acc = Wrapping(acc.0.wrapping_mul(x.0));
                    }
                    acc
                }
            }
            impl crate::iter::Product<&Wrapping<$t>> for Wrapping<$t> {
                fn product<I: crate::iter::Iterator<Item = &Wrapping<$t>>>(mut iter: I) -> Wrapping<$t> {
                    let mut acc = Wrapping(1 as $t);
                    while let crate::option::Option::Some(x) = iter.next() {
                        acc = Wrapping(acc.0.wrapping_mul(x.0));
                    }
                    acc
                }
            }
        )*};
    }
    __impl_wrapping_int!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);

    impl<T: crate::fmt::Debug> crate::fmt::Debug for Wrapping<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.0, f)
        }
    }
    impl<T: crate::fmt::Display> crate::fmt::Display for Wrapping<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(&self.0, f)
        }
    }
    impl<T: crate::default::Default> crate::default::Default for Wrapping<T> {
        fn default() -> Wrapping<T> {
            Wrapping(T::default())
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct Saturating<T>(pub T);

    #[doc(hidden)]
    pub trait ZeroablePrimitive: crate::marker::Copy {
        fn __is_zero(self) -> bool;
    }
    macro_rules! __impl_zeroable_prim {
        ($($t:ty),* $(,)?) => {$(
            impl ZeroablePrimitive for $t {
                #[inline]
                fn __is_zero(self) -> bool { self == 0 }
            }
        )*};
    }
    __impl_zeroable_prim!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);
    impl ZeroablePrimitive for char {
        #[inline]
        fn __is_zero(self) -> bool { (self as u32) == 0 }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    #[repr(transparent)]
    pub struct NonZero<T>(T);
    impl<T: ZeroablePrimitive> NonZero<T> {
        #[inline]
        pub const fn new(n: T) -> crate::option::Option<NonZero<T>> {
            if n.__is_zero() {
                crate::option::Option::None
            } else {
                crate::option::Option::Some(NonZero(n))
            }
        }
        #[inline]
        pub const unsafe fn new_unchecked(n: T) -> NonZero<T> {
            NonZero(n)
        }
        #[inline]
        pub const fn get(self) -> T {
            self.0
        }
    }
    impl<T: crate::fmt::Display> crate::fmt::Display for NonZero<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(&self.0, f)
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for NonZero<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.0, f)
        }
    }
    impl<T: crate::fmt::Binary> crate::fmt::Binary for NonZero<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Binary::fmt(&self.0, f)
        }
    }
    impl<T: crate::fmt::Octal> crate::fmt::Octal for NonZero<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Octal::fmt(&self.0, f)
        }
    }
    impl<T: crate::fmt::LowerHex> crate::fmt::LowerHex for NonZero<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::LowerHex::fmt(&self.0, f)
        }
    }
    impl<T: crate::fmt::UpperHex> crate::fmt::UpperHex for NonZero<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::UpperHex::fmt(&self.0, f)
        }
    }
    macro_rules! __impl_generic_nonzero_unsigned {
        ($(($alias:ident, $inner:ty)),* $(,)?) => {$(
            pub type $alias = NonZero<$inner>;
            impl NonZero<$inner> {
                pub const MIN: NonZero<$inner> = NonZero(1);
                pub const MAX: NonZero<$inner> = NonZero(<$inner>::MAX);
                pub const fn leading_zeros(self) -> u32 { self.0.leading_zeros() }
                pub const fn trailing_zeros(self) -> u32 { self.0.trailing_zeros() }
                pub const fn count_ones(self) -> u32 { self.0.count_ones() }
                pub const fn ilog2(self) -> u32 { self.0.ilog2() }
                pub const fn is_power_of_two(self) -> bool { self.0.is_power_of_two() }
                pub const fn checked_add(self, other: $inner) -> crate::option::Option<NonZero<$inner>> {
                    match self.0.checked_add(other) {
                        crate::option::Option::Some(v) => crate::option::Option::Some(NonZero(v)),
                        crate::option::Option::None => crate::option::Option::None,
                    }
                }
                pub const fn saturating_add(self, other: $inner) -> NonZero<$inner> {
                    NonZero(self.0.saturating_add(other))
                }
                pub const fn checked_mul(self, other: NonZero<$inner>) -> crate::option::Option<NonZero<$inner>> {
                    match self.0.checked_mul(other.0) {
                        crate::option::Option::Some(v) => crate::option::Option::Some(NonZero(v)),
                        crate::option::Option::None => crate::option::Option::None,
                    }
                }
                pub const fn saturating_mul(self, other: NonZero<$inner>) -> NonZero<$inner> {
                    NonZero(self.0.saturating_mul(other.0))
                }
                pub const fn checked_pow(self, other: u32) -> crate::option::Option<NonZero<$inner>> {
                    match self.0.checked_pow(other) {
                        crate::option::Option::Some(v) => crate::option::Option::Some(NonZero(v)),
                        crate::option::Option::None => crate::option::Option::None,
                    }
                }
                pub const fn saturating_pow(self, other: u32) -> NonZero<$inner> {
                    NonZero(self.0.saturating_pow(other))
                }
            }
            impl crate::convert::TryFrom<$inner> for NonZero<$inner> {
                type Error = TryFromIntError;
                fn try_from(value: $inner) -> Result<NonZero<$inner>, TryFromIntError> {
                    if value == 0 { Result::Err(TryFromIntError(IntErrorKind::Zero)) } else { Result::Ok(NonZero(value)) }
                }
            }
            impl crate::convert::From<NonZero<$inner>> for $inner {
                fn from(value: NonZero<$inner>) -> $inner { value.0 }
            }
            impl crate::str::FromStr for NonZero<$inner> {
                type Err = ParseIntError;
                fn from_str(s: &str) -> Result<NonZero<$inner>, ParseIntError> {
                    match <$inner as crate::str::FromStr>::from_str(s) {
                        Result::Ok(0) => Result::Err(ParseIntError { kind: IntErrorKind::Zero }),
                        Result::Ok(v) => Result::Ok(NonZero(v)),
                        Result::Err(e) => Result::Err(e),
                    }
                }
            }
            impl crate::ops::Div<NonZero<$inner>> for $inner {
                type Output = $inner;
                fn div(self, other: NonZero<$inner>) -> $inner { self / other.0 }
            }
            impl crate::ops::Rem<NonZero<$inner>> for $inner {
                type Output = $inner;
                fn rem(self, other: NonZero<$inner>) -> $inner { self % other.0 }
            }
            impl crate::ops::BitOr<$inner> for NonZero<$inner> {
                type Output = NonZero<$inner>;
                #[inline]
                fn bitor(self, rhs: $inner) -> NonZero<$inner> {
                    NonZero(self.0 | rhs)
                }
            }
            impl crate::ops::BitOr<NonZero<$inner>> for $inner {
                type Output = NonZero<$inner>;
                #[inline]
                fn bitor(self, rhs: NonZero<$inner>) -> NonZero<$inner> {
                    NonZero(self | rhs.0)
                }
            }
            impl crate::ops::BitOr<NonZero<$inner>> for NonZero<$inner> {
                type Output = NonZero<$inner>;
                #[inline]
                fn bitor(self, rhs: NonZero<$inner>) -> NonZero<$inner> {
                    NonZero(self.0 | rhs.0)
                }
            }
            impl crate::ops::BitOrAssign<$inner> for NonZero<$inner> {
                #[inline]
                fn bitor_assign(&mut self, rhs: $inner) {
                    self.0 |= rhs;
                }
            }
            impl crate::ops::BitOrAssign<NonZero<$inner>> for NonZero<$inner> {
                #[inline]
                fn bitor_assign(&mut self, rhs: NonZero<$inner>) {
                    self.0 |= rhs.0;
                }
            }
        )*};
    }
    __impl_generic_nonzero_unsigned!(
        (NonZeroU8, u8),
        (NonZeroU16, u16),
        (NonZeroU32, u32),
        (NonZeroU64, u64),
        (NonZeroU128, u128),
        (NonZeroUsize, usize),
    );
    macro_rules! __impl_generic_nonzero_signed {
        ($(($alias:ident, $inner:ty)),* $(,)?) => {$(
            pub type $alias = NonZero<$inner>;
            impl NonZero<$inner> {
                pub const MIN: NonZero<$inner> = NonZero(<$inner>::MIN);
                pub const MAX: NonZero<$inner> = NonZero(<$inner>::MAX);
                pub const fn leading_zeros(self) -> u32 { self.0.leading_zeros() }
                pub const fn trailing_zeros(self) -> u32 { self.0.trailing_zeros() }
            }
            impl crate::convert::TryFrom<$inner> for NonZero<$inner> {
                type Error = TryFromIntError;
                fn try_from(value: $inner) -> Result<NonZero<$inner>, TryFromIntError> {
                    if value == 0 { Result::Err(TryFromIntError(IntErrorKind::Zero)) } else { Result::Ok(NonZero(value)) }
                }
            }
            impl crate::convert::From<NonZero<$inner>> for $inner {
                fn from(value: NonZero<$inner>) -> $inner { value.0 }
            }
            impl crate::str::FromStr for NonZero<$inner> {
                type Err = ParseIntError;
                fn from_str(s: &str) -> Result<NonZero<$inner>, ParseIntError> {
                    match <$inner as crate::str::FromStr>::from_str(s) {
                        Result::Ok(0) => Result::Err(ParseIntError { kind: IntErrorKind::Zero }),
                        Result::Ok(v) => Result::Ok(NonZero(v)),
                        Result::Err(e) => Result::Err(e),
                    }
                }
            }
        )*};
    }
    __impl_generic_nonzero_signed!(
        (NonZeroI8, i8),
        (NonZeroI16, i16),
        (NonZeroI32, i32),
        (NonZeroI64, i64),
        (NonZeroI128, i128),
        (NonZeroIsize, isize),
    );
    macro_rules! __impl_nonzero_from {
        ($(($src:ident, $dst:ident, $dty:ty)),* $(,)?) => {$(
            impl crate::convert::From<$src> for $dst {
                #[inline]
                fn from(v: $src) -> $dst {
                    unsafe { $dst::new_unchecked(v.get() as $dty) }
                }
            }
        )*};
    }
    __impl_nonzero_from!(
        (NonZeroU8, NonZeroU16, u16),
        (NonZeroU8, NonZeroU32, u32),
        (NonZeroU8, NonZeroU64, u64),
        (NonZeroU8, NonZeroU128, u128),
        (NonZeroU8, NonZeroUsize, usize),
        (NonZeroU16, NonZeroU32, u32),
        (NonZeroU16, NonZeroU64, u64),
        (NonZeroU16, NonZeroU128, u128),
        (NonZeroU16, NonZeroUsize, usize),
        (NonZeroU32, NonZeroU64, u64),
        (NonZeroU32, NonZeroU128, u128),
        (NonZeroU64, NonZeroU128, u128),
        (NonZeroI8, NonZeroI16, i16),
        (NonZeroI8, NonZeroI32, i32),
        (NonZeroI8, NonZeroI64, i64),
        (NonZeroI8, NonZeroI128, i128),
        (NonZeroI8, NonZeroIsize, isize),
        (NonZeroI16, NonZeroI32, i32),
        (NonZeroI16, NonZeroI64, i64),
        (NonZeroI16, NonZeroI128, i128),
        (NonZeroI16, NonZeroIsize, isize),
        (NonZeroI32, NonZeroI64, i64),
        (NonZeroI32, NonZeroI128, i128),
        (NonZeroI64, NonZeroI128, i128),
    );
    /// `TryFrom` for each pair of non-zero integer types without `From`.
    macro_rules! __nonzero_try_from {
        ($($src:ident: $($dst:ident)*;)*) => { $($(
            impl crate::convert::TryFrom<$src> for $dst {
                type Error = TryFromIntError;
                fn try_from(value: $src) -> Result<$dst, TryFromIntError> {
                    match crate::convert::TryFrom::try_from(value.get()) {
                        Ok(value) => Ok(unsafe { $dst::new_unchecked(value) }),
                        Err(e) => Err(e),
                    }
                }
            }
        )*)* };
    }
    __nonzero_try_from! {
        NonZeroI8: NonZeroU8 NonZeroU16 NonZeroU32 NonZeroU64 NonZeroU128 NonZeroUsize;
        NonZeroI16: NonZeroI8 NonZeroU8 NonZeroU16 NonZeroU32 NonZeroU64 NonZeroU128 NonZeroUsize;
        NonZeroI32: NonZeroI8 NonZeroI16 NonZeroIsize NonZeroU8 NonZeroU16 NonZeroU32 NonZeroU64 NonZeroU128 NonZeroUsize;
        NonZeroI64: NonZeroI8 NonZeroI16 NonZeroI32 NonZeroIsize NonZeroU8 NonZeroU16 NonZeroU32 NonZeroU64 NonZeroU128 NonZeroUsize;
        NonZeroI128: NonZeroI8 NonZeroI16 NonZeroI32 NonZeroI64 NonZeroIsize NonZeroU8 NonZeroU16 NonZeroU32 NonZeroU64 NonZeroU128 NonZeroUsize;
        NonZeroIsize: NonZeroI8 NonZeroI16 NonZeroI32 NonZeroI64 NonZeroI128 NonZeroU8 NonZeroU16 NonZeroU32 NonZeroU64 NonZeroU128 NonZeroUsize;
        NonZeroU8: NonZeroI8;
        NonZeroU16: NonZeroI8 NonZeroI16 NonZeroIsize NonZeroU8;
        NonZeroU32: NonZeroI8 NonZeroI16 NonZeroI32 NonZeroIsize NonZeroU8 NonZeroU16 NonZeroUsize;
        NonZeroU64: NonZeroI8 NonZeroI16 NonZeroI32 NonZeroI64 NonZeroIsize NonZeroU8 NonZeroU16 NonZeroU32 NonZeroUsize;
        NonZeroU128: NonZeroI8 NonZeroI16 NonZeroI32 NonZeroI64 NonZeroI128 NonZeroIsize NonZeroU8 NonZeroU16 NonZeroU32 NonZeroU64 NonZeroUsize;
        NonZeroUsize: NonZeroI8 NonZeroI16 NonZeroI32 NonZeroI64 NonZeroI128 NonZeroIsize NonZeroU8 NonZeroU16 NonZeroU32 NonZeroU64 NonZeroU128;
    }

    pub fn __parse_u64_radix(src: &str, radix: u32, max_val: u64) -> Result<u64, ParseIntError> {
        let bytes = src.as_bytes();
        if bytes.is_empty() {
            return Result::Err(ParseIntError { kind: IntErrorKind::Empty });
        }
        if radix < 2 || radix > 36 {
            return Result::Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
        }
        let mut i: usize = 0;
        if bytes[0] == b'+' {
            i = 1;
            if i >= bytes.len() {
                return Result::Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
            }
        }
        let r = radix as u64;
        let mut acc: u64 = 0;
        while i < bytes.len() {
            let b = bytes[i];
            let d: u32 = if b >= b'0' && b <= b'9' {
                (b - b'0') as u32
            } else if b >= b'a' && b <= b'z' {
                (b - b'a') as u32 + 10
            } else if b >= b'A' && b <= b'Z' {
                (b - b'A') as u32 + 10
            } else {
                return Result::Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
            };
            if d >= radix {
                return Result::Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
            }
            let du = d as u64;
            if acc > (max_val - du) / r {
                return Result::Err(ParseIntError { kind: IntErrorKind::PosOverflow });
            }
            acc = acc * r + du;
            i += 1;
        }
        Result::Ok(acc)
    }

    pub fn __parse_i64_radix(src: &str, radix: u32, min_val: i64, max_val: i64) -> Result<i64, ParseIntError> {
        let bytes = src.as_bytes();
        if bytes.is_empty() {
            return Result::Err(ParseIntError { kind: IntErrorKind::Empty });
        }
        let (neg, rest) = if bytes[0] == b'-' {
            (true, &src[1..])
        } else {
            (false, src)
        };
        let limit: u64 = if neg {
            (0u64).wrapping_sub(min_val as u64)
        } else {
            max_val as u64
        };
        match __parse_u64_radix(rest, radix, limit) {
            Result::Ok(mag) => {
                if neg {
                    Result::Ok((0u64).wrapping_sub(mag) as i64)
                } else {
                    Result::Ok(mag as i64)
                }
            }
            Result::Err(e) => {
                if neg && e.kind == IntErrorKind::PosOverflow {
                    Result::Err(ParseIntError { kind: IntErrorKind::NegOverflow })
                } else {
                    Result::Err(e)
                }
            }
        }
    }

    pub fn __parse_u128_radix(src: &str, radix: u32, max_val: u128) -> Result<u128, ParseIntError> {
        let bytes = src.as_bytes();
        if bytes.is_empty() {
            return Result::Err(ParseIntError { kind: IntErrorKind::Empty });
        }
        if radix < 2 || radix > 36 {
            return Result::Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
        }
        let mut i: usize = 0;
        if bytes[0] == b'+' {
            i = 1;
            if i >= bytes.len() {
                return Result::Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
            }
        }
        let r = radix as u128;
        let mut acc: u128 = 0;
        while i < bytes.len() {
            let b = bytes[i];
            let d: u32 = if b >= b'0' && b <= b'9' {
                (b - b'0') as u32
            } else if b >= b'a' && b <= b'z' {
                (b - b'a') as u32 + 10
            } else if b >= b'A' && b <= b'Z' {
                (b - b'A') as u32 + 10
            } else {
                return Result::Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
            };
            if d >= radix {
                return Result::Err(ParseIntError { kind: IntErrorKind::InvalidDigit });
            }
            let du = d as u128;
            if acc > (max_val - du) / r {
                return Result::Err(ParseIntError { kind: IntErrorKind::PosOverflow });
            }
            acc = acc * r + du;
            i += 1;
        }
        Result::Ok(acc)
    }

    pub fn __parse_i128_radix(src: &str, radix: u32) -> Result<i128, ParseIntError> {
        let bytes = src.as_bytes();
        if bytes.is_empty() {
            return Result::Err(ParseIntError { kind: IntErrorKind::Empty });
        }
        let (neg, rest) = if bytes[0] == b'-' {
            (true, &src[1..])
        } else {
            (false, src)
        };
        let limit: u128 = if neg {
            1u128 << 127
        } else {
            (!0u128) >> 1
        };
        match __parse_u128_radix(rest, radix, limit) {
            Result::Ok(mag) => {
                if neg {
                    Result::Ok((0u128).wrapping_sub(mag) as i128)
                } else {
                    Result::Ok(mag as i128)
                }
            }
            Result::Err(e) => {
                if neg && e.kind == IntErrorKind::PosOverflow {
                    Result::Err(ParseIntError { kind: IntErrorKind::NegOverflow })
                } else {
                    Result::Err(e)
                }
            }
        }
    }
}

impl u8 {
    pub const fn min_value() -> u8 { u8::MIN }
    pub const fn max_value() -> u8 { u8::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<u8, crate::num::ParseIntError> {
        match crate::num::__parse_u64_radix(src, radix, 255) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(v as u8),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
    pub fn cmp(&self, other: &u8) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &u8) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl u16 {
    pub const fn min_value() -> u16 { u16::MIN }
    pub const fn max_value() -> u16 { u16::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<u16, crate::num::ParseIntError> {
        match crate::num::__parse_u64_radix(src, radix, 65535) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(v as u16),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
    pub fn cmp(&self, other: &u16) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &u16) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl u32 {
    pub const fn min_value() -> u32 { u32::MIN }
    pub const fn max_value() -> u32 { u32::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<u32, crate::num::ParseIntError> {
        match crate::num::__parse_u64_radix(src, radix, 4294967295) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(v as u32),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
    pub fn cmp(&self, other: &u32) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &u32) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl u64 {
    pub const fn min_value() -> u64 { u64::MIN }
    pub const fn max_value() -> u64 { u64::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<u64, crate::num::ParseIntError> {
        crate::num::__parse_u64_radix(src, radix, u64::MAX)
    }
    pub fn cmp(&self, other: &u64) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &u64) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl usize {
    pub const fn min_value() -> usize { usize::MIN }
    pub const fn max_value() -> usize { usize::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<usize, crate::num::ParseIntError> {
        match crate::num::__parse_u64_radix(src, radix, u64::MAX) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(v as usize),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
    pub fn cmp(&self, other: &usize) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &usize) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl u128 {
    pub const fn min_value() -> u128 { u128::MIN }
    pub const fn max_value() -> u128 { u128::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<u128, crate::num::ParseIntError> {
        crate::num::__parse_u128_radix(src, radix, !0u128)
    }
    pub fn cmp(&self, other: &u128) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &u128) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl i8 {
    pub const fn min_value() -> i8 { i8::MIN }
    pub const fn max_value() -> i8 { i8::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<i8, crate::num::ParseIntError> {
        match crate::num::__parse_i64_radix(src, radix, -128, 127) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(v as i8),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
    pub fn cmp(&self, other: &i8) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &i8) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl i16 {
    pub const fn min_value() -> i16 { i16::MIN }
    pub const fn max_value() -> i16 { i16::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<i16, crate::num::ParseIntError> {
        match crate::num::__parse_i64_radix(src, radix, -32768, 32767) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(v as i16),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
    pub fn cmp(&self, other: &i16) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &i16) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl i32 {
    pub const fn min_value() -> i32 { i32::MIN }
    pub const fn max_value() -> i32 { i32::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<i32, crate::num::ParseIntError> {
        match crate::num::__parse_i64_radix(src, radix, -2147483648, 2147483647) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(v as i32),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
    pub fn cmp(&self, other: &i32) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &i32) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl i64 {
    pub const fn min_value() -> i64 { i64::MIN }
    pub const fn max_value() -> i64 { i64::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<i64, crate::num::ParseIntError> {
        crate::num::__parse_i64_radix(src, radix, i64::MIN, i64::MAX)
    }
    pub fn cmp(&self, other: &i64) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &i64) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl isize {
    pub const fn min_value() -> isize { isize::MIN }
    pub const fn max_value() -> isize { isize::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<isize, crate::num::ParseIntError> {
        match crate::num::__parse_i64_radix(src, radix, i64::MIN, i64::MAX) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(v as isize),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
    pub fn cmp(&self, other: &isize) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &isize) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl i128 {
    pub const fn min_value() -> i128 { i128::MIN }
    pub const fn max_value() -> i128 { i128::MAX }
    pub fn from_str_radix(src: &str, radix: u32) -> crate::result::Result<i128, crate::num::ParseIntError> {
        crate::num::__parse_i128_radix(src, radix)
    }
    pub fn cmp(&self, other: &i128) -> crate::cmp::Ordering {
        if *self < *other { crate::cmp::Ordering::Less } else if *self > *other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &i128) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl bool {
    pub fn cmp(&self, other: &bool) -> crate::cmp::Ordering {
        if !*self && *other { crate::cmp::Ordering::Less } else if *self && !*other { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &bool) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
    pub fn ok_or<E>(self, err: E) -> crate::result::Result<(), E> {
        if self { crate::result::Result::Ok(()) } else { crate::result::Result::Err(err) }
    }
    pub fn ok_or_else<E, F: crate::ops::FnOnce() -> E>(self, err: F) -> crate::result::Result<(), E> {
        if self { crate::result::Result::Ok(()) } else { crate::result::Result::Err(err()) }
    }
}
impl char {
    pub fn cmp(&self, other: &char) -> crate::cmp::Ordering {
        if (*self as u32) < (*other as u32) { crate::cmp::Ordering::Less } else if (*self as u32) > (*other as u32) { crate::cmp::Ordering::Greater } else { crate::cmp::Ordering::Equal }
    }
    pub fn partial_cmp(&self, other: &char) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(self.cmp(other))
    }
}
impl f32 {
    pub fn to_radians(self) -> f32 {
        self * (3.14159265358979323846264338327950288f32 / 180.0f32)
    }
    pub fn to_degrees(self) -> f32 {
        self * (180.0f32 / 3.14159265358979323846264338327950288f32)
    }
    pub fn is_normal(self) -> bool {
        let exp = self.to_bits() & 0x7f80_0000u32;
        exp != 0 && exp != 0x7f80_0000u32
    }
    pub fn is_subnormal(self) -> bool {
        let bits = self.to_bits();
        (bits & 0x7f80_0000u32) == 0 && (bits & 0x007f_ffffu32) != 0
    }
    pub fn copysign(self, sign: f32) -> f32 {
        f32::from_bits((self.to_bits() & 0x7fff_ffffu32) | (sign.to_bits() & 0x8000_0000u32))
    }
    pub fn partial_cmp(&self, other: &f32) -> crate::option::Option<crate::cmp::Ordering> {
        if *self < *other { crate::option::Option::Some(crate::cmp::Ordering::Less) } else if *self > *other { crate::option::Option::Some(crate::cmp::Ordering::Greater) } else if *self == *other { crate::option::Option::Some(crate::cmp::Ordering::Equal) } else { crate::option::Option::None }
    }
    pub fn total_cmp(&self, other: &f32) -> crate::cmp::Ordering {
        let mut left = self.to_bits() as i32;
        let mut right = other.to_bits() as i32;
        left ^= (((left >> 31) as u32) >> 1) as i32;
        right ^= (((right >> 31) as u32) >> 1) as i32;
        if left < right {
            crate::cmp::Ordering::Less
        } else if left > right {
            crate::cmp::Ordering::Greater
        } else {
            crate::cmp::Ordering::Equal
        }
    }
    pub fn to_le_bytes(self) -> [u8; 4] { self.to_bits().to_le_bytes() }
    pub fn to_be_bytes(self) -> [u8; 4] { self.to_bits().to_be_bytes() }
    pub fn to_ne_bytes(self) -> [u8; 4] { self.to_bits().to_ne_bytes() }
    pub fn from_le_bytes(bytes: [u8; 4]) -> f32 { f32::from_bits(u32::from_le_bytes(bytes)) }
    pub fn from_be_bytes(bytes: [u8; 4]) -> f32 { f32::from_bits(u32::from_be_bytes(bytes)) }
    pub fn from_ne_bytes(bytes: [u8; 4]) -> f32 { f32::from_bits(u32::from_ne_bytes(bytes)) }
    pub fn next_up(self) -> f32 {
        let bits = self.to_bits();
        let abs = bits & 0x7fff_ffffu32;
        if abs > 0x7f80_0000u32 || bits == 0x7f80_0000u32 {
            return self;
        }
        let next_bits = if abs == 0 {
            1u32
        } else if bits == abs {
            bits + 1
        } else {
            bits - 1
        };
        f32::from_bits(next_bits)
    }
    pub fn next_down(self) -> f32 {
        let bits = self.to_bits();
        let abs = bits & 0x7fff_ffffu32;
        if abs > 0x7f80_0000u32 || bits == 0xff80_0000u32 {
            return self;
        }
        let next_bits = if abs == 0 {
            0x8000_0001u32
        } else if bits == abs {
            bits - 1
        } else {
            bits + 1
        };
        f32::from_bits(next_bits)
    }
}
macro_rules! impl_float_ops {
    ($($t:ty)*) => {$(
        impl $t {
            pub const fn algebraic_add(self, rhs: $t) -> $t { self + rhs }
            pub const fn algebraic_sub(self, rhs: $t) -> $t { self - rhs }
            pub const fn algebraic_mul(self, rhs: $t) -> $t { self * rhs }
            pub const fn algebraic_div(self, rhs: $t) -> $t { self / rhs }
            pub const fn algebraic_rem(self, rhs: $t) -> $t { self % rhs }
            pub fn log(self, base: $t) -> $t { self.ln() / base.ln() }
            pub const fn clamp(self, min: $t, max: $t) -> $t {
                if !(min <= max) {
                    panic!("min > max, or either was NaN. min = {:?}, max = {:?}", min, max);
                }
                if self < min {
                    min
                } else if self > max {
                    max
                } else {
                    self
                }
            }
            pub fn abs_sub(self, other: $t) -> $t {
                if self <= other { 0.0 } else { self - other }
            }
        }
    )*};
}
impl_float_ops!(f32 f64);

impl f64 {
    pub fn to_radians(self) -> f64 {
        self * (3.14159265358979323846264338327950288f64 / 180.0f64)
    }
    pub fn to_degrees(self) -> f64 {
        self * (180.0f64 / 3.14159265358979323846264338327950288f64)
    }
    pub fn is_normal(self) -> bool {
        let exp = self.to_bits() & 0x7ff0_0000_0000_0000u64;
        exp != 0 && exp != 0x7ff0_0000_0000_0000u64
    }
    pub fn is_subnormal(self) -> bool {
        let bits = self.to_bits();
        (bits & 0x7ff0_0000_0000_0000u64) == 0 && (bits & 0x000f_ffff_ffff_ffffu64) != 0
    }
    pub fn copysign(self, sign: f64) -> f64 {
        f64::from_bits((self.to_bits() & 0x7fff_ffff_ffff_ffffu64) | (sign.to_bits() & 0x8000_0000_0000_0000u64))
    }
    pub fn partial_cmp(&self, other: &f64) -> crate::option::Option<crate::cmp::Ordering> {
        if *self < *other { crate::option::Option::Some(crate::cmp::Ordering::Less) } else if *self > *other { crate::option::Option::Some(crate::cmp::Ordering::Greater) } else if *self == *other { crate::option::Option::Some(crate::cmp::Ordering::Equal) } else { crate::option::Option::None }
    }
    pub fn total_cmp(&self, other: &f64) -> crate::cmp::Ordering {
        let mut left = self.to_bits() as i64;
        let mut right = other.to_bits() as i64;
        left ^= (((left >> 63) as u64) >> 1) as i64;
        right ^= (((right >> 63) as u64) >> 1) as i64;
        if left < right {
            crate::cmp::Ordering::Less
        } else if left > right {
            crate::cmp::Ordering::Greater
        } else {
            crate::cmp::Ordering::Equal
        }
    }
    pub fn to_le_bytes(self) -> [u8; 8] { self.to_bits().to_le_bytes() }
    pub fn to_be_bytes(self) -> [u8; 8] { self.to_bits().to_be_bytes() }
    pub fn to_ne_bytes(self) -> [u8; 8] { self.to_bits().to_ne_bytes() }
    pub fn from_le_bytes(bytes: [u8; 8]) -> f64 { f64::from_bits(u64::from_le_bytes(bytes)) }
    pub fn from_be_bytes(bytes: [u8; 8]) -> f64 { f64::from_bits(u64::from_be_bytes(bytes)) }
    pub fn from_ne_bytes(bytes: [u8; 8]) -> f64 { f64::from_bits(u64::from_ne_bytes(bytes)) }
    pub fn next_up(self) -> f64 {
        let bits = self.to_bits();
        let abs = bits & 0x7fff_ffff_ffff_ffffu64;
        if abs > 0x7ff0_0000_0000_0000u64 || bits == 0x7ff0_0000_0000_0000u64 {
            return self;
        }
        let next_bits = if abs == 0 {
            1u64
        } else if bits == abs {
            bits + 1
        } else {
            bits - 1
        };
        f64::from_bits(next_bits)
    }
    pub fn next_down(self) -> f64 {
        let bits = self.to_bits();
        let abs = bits & 0x7fff_ffff_ffff_ffffu64;
        if abs > 0x7ff0_0000_0000_0000u64 || bits == 0xfff0_0000_0000_0000u64 {
            return self;
        }
        let next_bits = if abs == 0 {
            0x8000_0000_0000_0001u64
        } else if bits == abs {
            bits - 1
        } else {
            bits + 1
        };
        f64::from_bits(next_bits)
    }
}


