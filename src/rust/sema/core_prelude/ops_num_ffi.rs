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

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct Range<Idx> {
        pub start: Idx,
        pub end: Idx,
    }

    impl<Idx> Range<Idx> {
        #[inline]
        pub fn is_empty(&self) -> bool where Idx: crate::cmp::PartialOrd {
            !(self.start < self.end)
        }
        #[inline]
        pub fn contains(&self, item: &Idx) -> bool where Idx: crate::cmp::PartialOrd {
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

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct RangeFrom<Idx> {
        pub start: Idx,
    }

    impl<Idx> RangeFrom<Idx> {
        pub fn contains(&self, item: &Idx) -> bool where Idx: crate::cmp::PartialOrd {
            self.start <= *item
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct RangeTo<Idx> {
        pub end: Idx,
    }

    impl<Idx> RangeTo<Idx> {
        pub fn contains(&self, item: &Idx) -> bool where Idx: crate::cmp::PartialOrd {
            *item < self.end
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct RangeFull;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct RangeInclusive<Idx> {
        pub start: Idx,
        pub end: Idx,
        pub exhausted: bool,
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
        pub fn contains(&self, item: &Idx) -> bool where Idx: crate::cmp::PartialOrd {
            !self.exhausted && self.start <= *item && *item <= self.end
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct RangeToInclusive<Idx> {
        pub end: Idx,
    }

    impl<Idx> RangeToInclusive<Idx> {
        pub fn contains(&self, item: &Idx) -> bool where Idx: crate::cmp::PartialOrd {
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

    pub trait Try {
        type Output;
        type Residual;
        fn from_output(output: Self::Output) -> Self;
        fn from_residual(residual: Self::Residual) -> Self;
        fn branch(self) -> ControlFlow<Self::Residual, Self::Output>;
    }

    impl<T> Try for crate::option::Option<T> {
        type Output = T;
        type Residual = ();
        fn from_output(output: T) -> crate::option::Option<T> {
            crate::option::Option::Some(output)
        }
        fn from_residual(_r: ()) -> crate::option::Option<T> {
            crate::option::Option::None
        }
        fn branch(self) -> ControlFlow<(), T> {
            match self {
                crate::option::Option::Some(v) => ControlFlow::Continue(v),
                crate::option::Option::None => ControlFlow::Break(()),
            }
        }
    }

    impl<T, E> Try for crate::result::Result<T, E> {
        type Output = T;
        type Residual = E;
        fn from_output(output: T) -> crate::result::Result<T, E> {
            crate::result::Result::Ok(output)
        }
        fn from_residual(r: E) -> crate::result::Result<T, E> {
            crate::result::Result::Err(r)
        }
        fn branch(self) -> ControlFlow<E, T> {
            match self {
                crate::result::Result::Ok(v) => ControlFlow::Continue(v),
                crate::result::Result::Err(e) => ControlFlow::Break(e),
            }
        }
    }

    macro_rules! impl_range_iter {
        ($($t:ty),*) => {
            $(
                impl crate::iter::Iterator for Range<$t> {
                    type Item = $t;
                    #[inline]
                    fn next(&mut self) -> crate::option::Option<$t> {
                        if self.start < self.end {
                            let v = self.start;
                            self.start = self.start + 1;
                            crate::option::Option::Some(v)
                        } else {
                            crate::option::Option::None
                        }
                    }
                    #[inline]
                    fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
                        let l = if self.start < self.end {
                            (self.end - self.start) as usize
                        } else {
                            0
                        };
                        (l, crate::option::Option::Some(l))
                    }
                }
                impl crate::iter::DoubleEndedIterator for Range<$t> {
                    #[inline]
                    fn next_back(&mut self) -> crate::option::Option<$t> {
                        if self.start < self.end {
                            self.end = self.end - 1;
                            crate::option::Option::Some(self.end)
                        } else {
                            crate::option::Option::None
                        }
                    }
                }
                impl crate::iter::ExactSizeIterator for Range<$t> {
                    #[inline]
                    fn len(&self) -> usize {
                        if self.start < self.end {
                            (self.end - self.start) as usize
                        } else {
                            0
                        }
                    }
                }
                impl crate::iter::Iterator for RangeFrom<$t> {
                    type Item = $t;
                    #[inline]
                    fn next(&mut self) -> crate::option::Option<$t> {
                        let v = self.start;
                        self.start = self.start + 1;
                        crate::option::Option::Some(v)
                    }
                }
                impl crate::iter::Iterator for RangeInclusive<$t> {
                    type Item = $t;
                    #[inline]
                    fn next(&mut self) -> crate::option::Option<$t> {
                        if self.exhausted || self.start > self.end {
                            self.exhausted = true;
                            return crate::option::Option::None;
                        }
                        let v = self.start;
                        if self.start == self.end {
                            self.exhausted = true;
                        } else {
                            self.start = self.start + 1;
                        }
                        crate::option::Option::Some(v)
                    }
                }
                impl crate::iter::DoubleEndedIterator for RangeInclusive<$t> {
                    #[inline]
                    fn next_back(&mut self) -> crate::option::Option<$t> {
                        if self.exhausted || self.start > self.end {
                            self.exhausted = true;
                            return crate::option::Option::None;
                        }
                        let v = self.end;
                        if self.start == self.end {
                            self.exhausted = true;
                        } else {
                            self.end = self.end - 1;
                        }
                        crate::option::Option::Some(v)
                    }
                }
            )*
        };
    }

    impl_range_iter!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

    impl<T> Deref for &T {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { *self }
    }
    impl<T> Deref for &mut T {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { *self }
    }
    impl<T> DerefMut for &mut T {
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

    pub trait RangeBounds<T> {
        fn start_bound(&self) -> Bound<&T>;
        fn end_bound(&self) -> Bound<&T>;
        fn contains(&self, item: &T) -> bool where T: crate::cmp::PartialOrd {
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
    }
    impl<T> RangeBounds<T> for Range<T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Included(&self.start) }
        fn end_bound(&self) -> Bound<&T> { Bound::Excluded(&self.end) }
    }
    impl<T> RangeBounds<T> for RangeFrom<T> {
        fn start_bound(&self) -> Bound<&T> { Bound::Included(&self.start) }
        fn end_bound(&self) -> Bound<&T> { Bound::Unbounded }
    }
    impl<T> RangeBounds<T> for (Bound<T>, Bound<T>) {
        fn start_bound(&self) -> Bound<&T> {
            match &self.0 {
                Bound::Included(v) => Bound::Included(v),
                Bound::Excluded(v) => Bound::Excluded(v),
                Bound::Unbounded => Bound::Unbounded,
            }
        }
        fn end_bound(&self) -> Bound<&T> {
            match &self.1 {
                Bound::Included(v) => Bound::Included(v),
                Bound::Excluded(v) => Bound::Excluded(v),
                Bound::Unbounded => Bound::Unbounded,
            }
        }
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
    impl<T> RangeBounds<T> for RangeFull {
        fn start_bound(&self) -> Bound<&T> { Bound::Unbounded }
        fn end_bound(&self) -> Bound<&T> { Bound::Unbounded }
    }
    impl<T> RangeBounds<T> for (Bound<T>, Bound<T>) {
        fn start_bound(&self) -> Bound<&T> { self.0.as_ref() }
        fn end_bound(&self) -> Bound<&T> { self.1.as_ref() }
    }
    impl<T> RangeBounds<T> for (Bound<&T>, Bound<&T>) {
        fn start_bound(&self) -> Bound<&T> { self.0 }
        fn end_bound(&self) -> Bound<&T> { self.1 }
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

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct ParseIntError;
    impl crate::fmt::Display for ParseIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "invalid digit found in string")
        }
    }
    impl crate::error::Error for ParseIntError {}
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct ParseFloatError;
    impl crate::fmt::Display for ParseFloatError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "invalid float literal")
        }
    }
    impl crate::error::Error for ParseFloatError {}
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct TryFromIntError;
    impl crate::fmt::Display for TryFromIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "out of range integral type conversion attempted")
        }
    }
    impl crate::error::Error for TryFromIntError {}

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct Wrapping<T>(pub T);

    macro_rules! __impl_wrapping_int {
        ($($t:ty),*) => {$(
            impl crate::ops::Add for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn add(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0.wrapping_add(rhs.0)) }
            }
            impl crate::ops::Sub for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn sub(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0.wrapping_sub(rhs.0)) }
            }
            impl crate::ops::Mul for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn mul(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0.wrapping_mul(rhs.0)) }
            }
            impl crate::ops::Div for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn div(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0.wrapping_div(rhs.0)) }
            }
            impl crate::ops::Rem for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn rem(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0.wrapping_rem(rhs.0)) }
            }
            impl crate::ops::Neg for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn neg(self) -> Wrapping<$t> { Wrapping(self.0.wrapping_neg()) }
            }
            impl crate::ops::Not for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn not(self) -> Wrapping<$t> { Wrapping(!self.0) }
            }
            impl crate::ops::BitAnd for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn bitand(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0 & rhs.0) }
            }
            impl crate::ops::BitOr for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn bitor(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0 | rhs.0) }
            }
            impl crate::ops::BitXor for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn bitxor(self, rhs: Wrapping<$t>) -> Wrapping<$t> { Wrapping(self.0 ^ rhs.0) }
            }
            impl crate::ops::Shl<usize> for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn shl(self, rhs: usize) -> Wrapping<$t> { Wrapping(self.0.wrapping_shl(rhs as u32)) }
            }
            impl crate::ops::Shr<usize> for Wrapping<$t> {
                type Output = Wrapping<$t>;
                fn shr(self, rhs: usize) -> Wrapping<$t> { Wrapping(self.0.wrapping_shr(rhs as u32)) }
            }
        )*};
    }
    __impl_wrapping_int!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct Saturating<T>(pub T);

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct NonZeroU8(u8);
    impl NonZeroU8 {
        pub const fn new(n: u8) -> crate::option::Option<NonZeroU8> {
            if n == 0 { crate::option::Option::None } else { crate::option::Option::Some(NonZeroU8(n)) }
        }
        pub const unsafe fn new_unchecked(n: u8) -> NonZeroU8 { NonZeroU8(n) }
        pub const fn get(self) -> u8 { self.0 }
        pub const fn leading_zeros(self) -> u32 { self.0.leading_zeros() }
        pub const fn trailing_zeros(self) -> u32 { self.0.trailing_zeros() }
        pub const fn is_power_of_two(self) -> bool { self.0.is_power_of_two() }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct NonZeroU16(u16);
    impl NonZeroU16 {
        pub const fn new(n: u16) -> crate::option::Option<NonZeroU16> {
            if n == 0 { crate::option::Option::None } else { crate::option::Option::Some(NonZeroU16(n)) }
        }
        pub const unsafe fn new_unchecked(n: u16) -> NonZeroU16 { NonZeroU16(n) }
        pub const fn get(self) -> u16 { self.0 }
        pub const fn leading_zeros(self) -> u32 { self.0.leading_zeros() }
        pub const fn trailing_zeros(self) -> u32 { self.0.trailing_zeros() }
        pub const fn is_power_of_two(self) -> bool { self.0.is_power_of_two() }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct NonZeroU32(u32);
    impl NonZeroU32 {
        pub const fn new(n: u32) -> crate::option::Option<NonZeroU32> {
            if n == 0 { crate::option::Option::None } else { crate::option::Option::Some(NonZeroU32(n)) }
        }
        pub const unsafe fn new_unchecked(n: u32) -> NonZeroU32 { NonZeroU32(n) }
        pub const fn get(self) -> u32 { self.0 }
        pub const fn leading_zeros(self) -> u32 { self.0.leading_zeros() }
        pub const fn trailing_zeros(self) -> u32 { self.0.trailing_zeros() }
        pub const fn is_power_of_two(self) -> bool { self.0.is_power_of_two() }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct NonZeroU64(u64);
    impl NonZeroU64 {
        pub const fn new(n: u64) -> crate::option::Option<NonZeroU64> {
            if n == 0 { crate::option::Option::None } else { crate::option::Option::Some(NonZeroU64(n)) }
        }
        pub const unsafe fn new_unchecked(n: u64) -> NonZeroU64 { NonZeroU64(n) }
        pub const fn get(self) -> u64 { self.0 }
        pub const fn leading_zeros(self) -> u32 { self.0.leading_zeros() }
        pub const fn trailing_zeros(self) -> u32 { self.0.trailing_zeros() }
        pub const fn is_power_of_two(self) -> bool { self.0.is_power_of_two() }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct NonZeroUsize(usize);
    impl NonZeroUsize {
        pub const fn new(n: usize) -> crate::option::Option<NonZeroUsize> {
            if n == 0 { crate::option::Option::None } else { crate::option::Option::Some(NonZeroUsize(n)) }
        }
        pub const unsafe fn new_unchecked(n: usize) -> NonZeroUsize { NonZeroUsize(n) }
        pub const fn get(self) -> usize { self.0 }
        pub const fn leading_zeros(self) -> u32 { self.0.leading_zeros() }
        pub const fn trailing_zeros(self) -> u32 { self.0.trailing_zeros() }
        pub const fn is_power_of_two(self) -> bool { self.0.is_power_of_two() }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct NonZeroI32(i32);
    impl NonZeroI32 {
        pub const fn new(n: i32) -> crate::option::Option<NonZeroI32> {
            if n == 0 { crate::option::Option::None } else { crate::option::Option::Some(NonZeroI32(n)) }
        }
        pub const unsafe fn new_unchecked(n: i32) -> NonZeroI32 { NonZeroI32(n) }
        pub const fn get(self) -> i32 { self.0 }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(transparent)]
    pub struct NonZeroIsize(isize);
    impl NonZeroIsize {
        pub const fn new(n: isize) -> crate::option::Option<NonZeroIsize> {
            if n == 0 { crate::option::Option::None } else { crate::option::Option::Some(NonZeroIsize(n)) }
        }
        pub const unsafe fn new_unchecked(n: isize) -> NonZeroIsize { NonZeroIsize(n) }
        pub const fn get(self) -> isize { self.0 }
    }

    pub fn __parse_u64_radix(src: &str, radix: u32, max_val: u64) -> Result<u64, ParseIntError> {
        let bytes = src.as_bytes();
        if bytes.is_empty() || radix < 2 || radix > 36 {
            return Result::Err(ParseIntError);
        }
        let mut i: usize = 0;
        if bytes[0] == b'+' {
            i = 1;
            if i >= bytes.len() {
                return Result::Err(ParseIntError);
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
                return Result::Err(ParseIntError);
            };
            if d >= radix {
                return Result::Err(ParseIntError);
            }
            let du = d as u64;
            if acc > (max_val - du) / r {
                return Result::Err(ParseIntError);
            }
            acc = acc * r + du;
            i += 1;
        }
        Result::Ok(acc)
    }

    pub fn __parse_i64_radix(src: &str, radix: u32, min_val: i64, max_val: i64) -> Result<i64, ParseIntError> {
        let bytes = src.as_bytes();
        if bytes.is_empty() {
            return Result::Err(ParseIntError);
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
            Result::Err(e) => Result::Err(e),
        }
    }

    pub fn __parse_u128_radix(src: &str, radix: u32, max_val: u128) -> Result<u128, ParseIntError> {
        let bytes = src.as_bytes();
        if bytes.is_empty() || radix < 2 || radix > 36 {
            return Result::Err(ParseIntError);
        }
        let mut i: usize = 0;
        if bytes[0] == b'+' {
            i = 1;
            if i >= bytes.len() {
                return Result::Err(ParseIntError);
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
                return Result::Err(ParseIntError);
            };
            if d >= radix {
                return Result::Err(ParseIntError);
            }
            let du = d as u128;
            if acc > (max_val - du) / r {
                return Result::Err(ParseIntError);
            }
            acc = acc * r + du;
            i += 1;
        }
        Result::Ok(acc)
    }

    pub fn __parse_i128_radix(src: &str, radix: u32) -> Result<i128, ParseIntError> {
        let bytes = src.as_bytes();
        if bytes.is_empty() {
            return Result::Err(ParseIntError);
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
            Result::Err(e) => Result::Err(e),
        }
    }
}

impl u8 {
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
}
impl f64 {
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
}

macro_rules! __impl_neg_prim {
    ($($t:ty),*) => {
        $(
            impl crate::ops::Neg for $t {
                type Output = $t;
                fn neg(self) -> $t { -self }
            }
            impl crate::ops::Neg for &$t {
                type Output = $t;
                fn neg(self) -> $t { -(*self) }
            }
        )*
    };
}
__impl_neg_prim!(i8, i16, i32, i64, i128, isize, f32, f64);

pub mod ffi {
    pub type c_void = u8;
    pub type c_char = i8;
    pub type c_schar = i8;
    pub type c_uchar = u8;
    pub type c_short = i16;
    pub type c_ushort = u16;
    pub type c_int = i32;
    pub type c_uint = u32;
    pub type c_long = isize;
    pub type c_ulong = usize;
    pub type c_longlong = i64;
    pub type c_ulonglong = u64;
    pub type c_float = f32;
    pub type c_double = f64;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct FromBytesWithNulError;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct NulError {
        pos: usize,
    }
    impl NulError {
        pub fn nul_position(&self) -> usize { self.pos }
    }
    impl crate::fmt::Display for NulError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "nul byte found in provided data")
        }
    }

    #[repr(transparent)]
    pub struct CStr {
        pub __first: u8,
    }

    impl CStr {
        pub unsafe fn from_ptr(ptr: *const c_char) -> &CStr {
            unsafe { &*(ptr as *const CStr) }
        }
        pub fn from_bytes_with_nul(bytes: &[u8]) -> crate::result::Result<&CStr, FromBytesWithNulError> {
            if bytes.is_empty() || bytes[bytes.len() - 1] != 0 {
                return crate::result::Result::Err(FromBytesWithNulError);
            }
            let mut i: usize = 0;
            while i + 1 < bytes.len() {
                if bytes[i] == 0 {
                    return crate::result::Result::Err(FromBytesWithNulError);
                }
                i += 1;
            }
            crate::result::Result::Ok(unsafe { CStr::from_ptr(bytes.as_ptr() as *const c_char) })
        }
        pub unsafe fn from_bytes_with_nul_unchecked(bytes: &[u8]) -> &CStr {
            unsafe { CStr::from_ptr(bytes.as_ptr() as *const c_char) }
        }
        pub const fn as_ptr(&self) -> *const c_char {
            (self as *const CStr) as *const c_char
        }
        pub fn count_bytes(&self) -> usize {
            let p = (self as *const CStr) as *const u8;
            let mut n: usize = 0;
            unsafe {
                while *p.add(n) != 0 {
                    n += 1;
                }
            }
            n
        }
        pub fn is_empty(&self) -> bool {
            self.count_bytes() == 0
        }
        pub fn to_bytes(&self) -> &[u8] {
            let len = self.count_bytes();
            unsafe { crate::slice::from_raw_parts(self.as_ptr() as *const u8, len) }
        }
        pub fn to_bytes_with_nul(&self) -> &[u8] {
            let len = self.count_bytes();
            unsafe { crate::slice::from_raw_parts(self.as_ptr() as *const u8, len + 1) }
        }
        pub fn to_str(&self) -> crate::result::Result<&str, crate::str::Utf8Error> {
            crate::str::from_utf8(self.to_bytes())
        }
        pub fn to_string_lossy(&self) -> crate::borrow::Cow<str> {
            crate::string::String::from_utf8_lossy(self.to_bytes())
        }
    }
    impl crate::cmp::PartialEq for CStr {
        fn eq(&self, other: &CStr) -> bool {
            self.to_bytes() == other.to_bytes()
        }
    }
    impl crate::cmp::Eq for CStr {}
    impl crate::default::Default for &CStr {
        fn default() -> &CStr {
            unsafe { CStr::from_bytes_with_nul_unchecked(b"\0") }
        }
    }
    impl crate::fmt::Debug for CStr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self.to_str() {
                crate::result::Result::Ok(s) => crate::fmt::Debug::fmt(&s, f),
                crate::result::Result::Err(_) => crate::fmt::Debug::fmt(&self.to_bytes(), f),
            }
        }
    }

    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CString {
        inner: crate::vec::Vec<u8>,
    }
    impl crate::default::Default for CString {
        fn default() -> CString {
            let mut v: crate::vec::Vec<u8> = crate::vec::Vec::with_capacity(1);
            v.push(0);
            CString { inner: v }
        }
    }
    impl CString {
        pub fn new<T: crate::convert::AsRef<[u8]>>(t: T) -> crate::result::Result<CString, NulError> {
            let bs = <T as crate::convert::AsRef<[u8]>>::as_ref(&t);
            let mut v = crate::vec::Vec::with_capacity(bs.len() + 1);
            let mut i: usize = 0;
            while i < bs.len() {
                if bs[i] == 0 {
                    return crate::result::Result::Err(NulError { pos: i });
                }
                v.push(bs[i]);
                i += 1;
            }
            v.push(0);
            crate::result::Result::Ok(CString { inner: v })
        }
        pub fn as_ptr(&self) -> *const c_char {
            self.inner.as_ptr() as *const c_char
        }
        pub fn as_c_str(&self) -> &CStr {
            unsafe { CStr::from_ptr(self.as_ptr()) }
        }
        pub fn as_bytes(&self) -> &[u8] {
            let s = self.inner.as_slice();
            if s.is_empty() { s } else { &s[..s.len() - 1] }
        }
        pub fn as_bytes_with_nul(&self) -> &[u8] {
            self.inner.as_slice()
        }
        pub fn into_bytes(mut self) -> crate::vec::Vec<u8> {
            let _ = self.inner.pop();
            self.inner
        }
        pub fn into_bytes_with_nul(self) -> crate::vec::Vec<u8> {
            self.inner
        }
        pub fn into_raw(self) -> *mut c_char {
            let len = self.inner.len();
            let raw = unsafe { crate::alloc::malloc(if len == 0 { 1 } else { len }) };
            if len > 0 {
                unsafe { crate::alloc::memcpy(raw, self.inner.as_ptr(), len); }
            }
            raw as *mut c_char
        }
        pub unsafe fn from_raw(ptr: *mut c_char) -> CString {
            let mut v: crate::vec::Vec<u8> = crate::vec::Vec::new();
            let mut i: usize = 0;
            loop {
                let b = unsafe { *((ptr as *const u8).add(i)) };
                v.push(b);
                if b == 0 {
                    break;
                }
                i += 1;
            }
            unsafe { crate::alloc::free(ptr as *mut u8); }
            CString { inner: v }
        }
    }
    impl crate::ops::Deref for CString {
        type Target = CStr;
        fn deref(&self) -> &CStr { self.as_c_str() }
    }
    impl crate::fmt::Debug for CString {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(self.as_c_str(), f)
        }
    }

    #[repr(transparent)]
    pub struct OsStr {
        inner: [u8],
    }

    impl OsStr {
        pub fn new<S: crate::convert::AsRef<OsStr>>(s: &S) -> &OsStr {
            <S as crate::convert::AsRef<OsStr>>::as_ref(s)
        }
        pub fn from_str(s: &str) -> &OsStr {
            unsafe { crate::mem::transmute::<&str, &OsStr>(s) }
        }
        pub fn as_encoded_bytes(&self) -> &[u8] {
            unsafe { crate::mem::transmute::<&OsStr, &[u8]>(self) }
        }
        pub unsafe fn from_encoded_bytes_unchecked(bytes: &[u8]) -> &OsStr {
            unsafe { crate::mem::transmute::<&[u8], &OsStr>(bytes) }
        }
        pub fn to_str(&self) -> crate::option::Option<&str> {
            crate::str::from_utf8(self.as_encoded_bytes()).ok()
        }
        pub fn to_string_lossy(&self) -> crate::borrow::Cow<str> {
            crate::string::String::from_utf8_lossy(self.as_encoded_bytes())
        }
        pub fn to_os_string(&self) -> OsString {
            OsString {
                inner: crate::string::String::from(self.to_str().unwrap_or("")),
            }
        }
        pub fn len(&self) -> usize {
            self.as_encoded_bytes().len()
        }
        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }
        pub fn eq_ignore_ascii_case<S: crate::convert::AsRef<OsStr>>(&self, other: S) -> bool {
            crate::slice::eq_ignore_ascii_case(
                self.as_encoded_bytes(),
                <S as crate::convert::AsRef<OsStr>>::as_ref(&other).as_encoded_bytes(),
            )
        }
    }
    impl crate::cmp::PartialEq for OsStr {
        fn eq(&self, other: &OsStr) -> bool {
            self.as_encoded_bytes() == other.as_encoded_bytes()
        }
    }
    impl crate::cmp::PartialEq<str> for OsStr {
        fn eq(&self, other: &str) -> bool {
            self.as_encoded_bytes() == other.as_bytes()
        }
    }
    impl crate::cmp::PartialEq<&str> for OsStr {
        fn eq(&self, other: &&str) -> bool {
            self.as_encoded_bytes() == (*other).as_bytes()
        }
    }
    impl crate::cmp::PartialEq<str> for &OsStr {
        fn eq(&self, other: &str) -> bool {
            self.as_encoded_bytes() == other.as_bytes()
        }
    }
    impl crate::cmp::PartialEq<&str> for &OsStr {
        fn eq(&self, other: &&str) -> bool {
            self.as_encoded_bytes() == (*other).as_bytes()
        }
    }
    impl crate::hash::Hash for OsStr {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(self.as_encoded_bytes(), state);
        }
    }
    impl crate::cmp::Eq for OsStr {}
    impl crate::cmp::PartialOrd for OsStr {
        fn partial_cmp(&self, other: &OsStr) -> crate::option::Option<crate::cmp::Ordering> {
            crate::option::Option::Some(crate::cmp::Ord::cmp(self, other))
        }
    }
    impl crate::cmp::Ord for OsStr {
        fn cmp(&self, other: &OsStr) -> crate::cmp::Ordering {
            let a = self.as_encoded_bytes();
            let b = other.as_encoded_bytes();
            let n = if a.len() < b.len() { a.len() } else { b.len() };
            let mut i: usize = 0;
            while i < n {
                if a[i] < b[i] { return crate::cmp::Ordering::Less; }
                if a[i] > b[i] { return crate::cmp::Ordering::Greater; }
                i += 1;
            }
            crate::cmp::Ord::cmp(&a.len(), &b.len())
        }
    }
    impl crate::hash::Hash for OsStr {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            state.write(self.as_encoded_bytes());
            state.write_u8(0xff);
        }
    }
    impl crate::fmt::Debug for OsStr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self.to_str() {
                crate::option::Option::Some(s) => crate::fmt::Debug::fmt(&s, f),
                crate::option::Option::None => crate::fmt::Debug::fmt(&self.as_encoded_bytes(), f),
            }
        }
    }
    impl crate::borrow::ToOwned for OsStr {
        type Owned = OsString;
        fn to_owned(&self) -> OsString { self.to_os_string() }
    }
    impl crate::convert::AsRef<OsStr> for OsStr {
        fn as_ref(&self) -> &OsStr { self }
    }
    impl crate::convert::AsRef<OsStr> for &OsStr {
        fn as_ref(&self) -> &OsStr { *self }
    }
    impl crate::convert::AsRef<OsStr> for str {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(self) }
    }
    impl crate::convert::AsRef<OsStr> for &str {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(*self) }
    }
    impl crate::convert::AsRef<OsStr> for &&str {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(**self) }
    }
    impl crate::convert::AsRef<OsStr> for crate::string::String {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(self.as_str()) }
    }
    impl crate::convert::AsRef<OsStr> for &crate::string::String {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(self.as_str()) }
    }
    impl crate::convert::AsRef<OsStr> for &&crate::string::String {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(self.as_str()) }
    }

    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub struct OsString {
        pub inner: crate::string::String,
    }

    impl OsString {
        pub fn new() -> OsString { OsString { inner: crate::string::String::new() } }
        pub fn as_os_str(&self) -> &OsStr { OsStr::from_str(self.inner.as_str()) }
        pub fn to_str(&self) -> crate::option::Option<&str> { crate::option::Option::Some(self.inner.as_str()) }
        pub fn to_string_lossy(&self) -> crate::borrow::Cow<str> {
            crate::borrow::Cow::Borrowed(self.inner.as_str())
        }
        pub fn into_string(self) -> crate::result::Result<crate::string::String, OsString> {
            crate::result::Result::Ok(self.inner)
        }
        pub fn push<P: crate::convert::AsRef<OsStr>>(&mut self, s: P) {
            if let crate::option::Option::Some(st) = <P as crate::convert::AsRef<OsStr>>::as_ref(&s).to_str() {
                self.inner.push_str(st);
            }
        }
        pub fn len(&self) -> usize { self.inner.len() }
        pub fn is_empty(&self) -> bool { self.inner.is_empty() }
        pub fn clear(&mut self) { self.inner.clear(); }
    }
    impl crate::convert::AsRef<OsStr> for OsString {
        fn as_ref(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for &OsString {
        fn as_ref(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for &&OsString {
        fn as_ref(&self) -> &OsStr { (*self).as_os_str() }
    }
    impl crate::ops::Deref for OsString {
        type Target = OsStr;
        fn deref(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::borrow::Borrow<OsStr> for OsString {
        fn borrow(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::cmp::PartialEq<OsStr> for OsString {
        fn eq(&self, other: &OsStr) -> bool {
            self.as_os_str() == other
        }
    }
    impl crate::cmp::PartialEq<&OsStr> for OsString {
        fn eq(&self, other: &&OsStr) -> bool {
            self.as_os_str() == *other
        }
    }
    impl crate::cmp::PartialEq<OsString> for OsStr {
        fn eq(&self, other: &OsString) -> bool {
            self == other.as_os_str()
        }
    }
    impl crate::cmp::PartialEq<OsString> for &OsStr {
        fn eq(&self, other: &OsString) -> bool {
            *self == other.as_os_str()
        }
    }
    impl crate::cmp::PartialEq<str> for OsString {
        fn eq(&self, other: &str) -> bool {
            self.inner.as_str() == other
        }
    }
    impl crate::cmp::PartialEq<&str> for OsString {
        fn eq(&self, other: &&str) -> bool {
            self.inner.as_str() == *other
        }
    }
    impl crate::cmp::PartialEq<str> for &OsString {
        fn eq(&self, other: &str) -> bool {
            self.inner.as_str() == other
        }
    }
    impl crate::cmp::PartialEq<&str> for &OsString {
        fn eq(&self, other: &&str) -> bool {
            self.inner.as_str() == *other
        }
    }
    impl crate::cmp::PartialEq<OsStr> for str {
        fn eq(&self, other: &OsStr) -> bool {
            other == self
        }
    }
    impl crate::cmp::PartialEq<&OsStr> for str {
        fn eq(&self, other: &&OsStr) -> bool {
            *other == self
        }
    }
    impl crate::cmp::PartialEq<OsStr> for &str {
        fn eq(&self, other: &OsStr) -> bool {
            other == *self
        }
    }
    impl crate::cmp::PartialEq<&OsStr> for &str {
        fn eq(&self, other: &&OsStr) -> bool {
            *other == *self
        }
    }
    impl crate::cmp::PartialEq<OsString> for str {
        fn eq(&self, other: &OsString) -> bool {
            other.inner.as_str() == self
        }
    }
    impl crate::cmp::PartialEq<OsString> for &str {
        fn eq(&self, other: &OsString) -> bool {
            other.inner.as_str() == *self
        }
    }
    impl crate::cmp::PartialEq<OsStr> for crate::string::String {
        fn eq(&self, other: &OsStr) -> bool {
            other == self.as_str()
        }
    }
    impl crate::cmp::PartialEq<&OsStr> for crate::string::String {
        fn eq(&self, other: &&OsStr) -> bool {
            *other == self.as_str()
        }
    }
    impl crate::cmp::PartialEq<OsString> for crate::string::String {
        fn eq(&self, other: &OsString) -> bool {
            self.as_str() == other.inner.as_str()
        }
    }
    impl crate::hash::Hash for OsString {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(self.as_os_str(), state);
        }
    }
    impl crate::default::Default for &OsStr {
        fn default() -> &'static OsStr { OsStr::new("") }
    }
    impl crate::default::Default for crate::borrow::Cow<OsStr> {
        fn default() -> crate::borrow::Cow<OsStr> { crate::borrow::Cow::Borrowed(OsStr::new("")) }
    }
    impl crate::convert::From<crate::string::String> for OsString {
        fn from(s: crate::string::String) -> OsString { OsString { inner: s } }
    }
    impl crate::convert::From<&crate::string::String> for OsString {
        fn from(s: &crate::string::String) -> OsString { OsString { inner: s.clone() } }
    }
    impl crate::convert::From<&str> for OsString {
        fn from(s: &str) -> OsString { OsString { inner: crate::string::String::from(s) } }
    }
    impl crate::convert::From<&OsStr> for OsString {
        fn from(s: &OsStr) -> OsString { s.to_os_string() }
    }
    impl crate::convert::From<&OsString> for OsString {
        fn from(s: &OsString) -> OsString { s.clone() }
    }
    impl crate::convert::From<crate::borrow::Cow<OsStr>> for OsString {
        fn from(s: crate::borrow::Cow<OsStr>) -> OsString {
            match s {
                crate::borrow::Cow::Borrowed(b) => b.to_os_string(),
                crate::borrow::Cow::Owned(o) => o,
            }
        }
    }
    impl crate::convert::From<crate::boxed::Box<OsStr>> for OsString {
        fn from(s: crate::boxed::Box<OsStr>) -> OsString { (*s).to_os_string() }
    }
    impl crate::convert::From<&OsStr> for crate::boxed::Box<OsStr> {
        fn from(s: &OsStr) -> crate::boxed::Box<OsStr> {
            let bs = s.as_encoded_bytes();
            let len = bs.len();
            let raw = unsafe { crate::alloc::malloc(if len == 0 { 1 } else { len }) };
            unsafe {
                if len > 0 {
                    crate::alloc::memcpy(raw, bs.as_ptr(), len);
                }
                let fat = crate::ptr::slice_from_raw_parts_mut(raw, len);
                crate::boxed::Box { __ptr: crate::mem::transmute::<*mut [u8], *mut OsStr>(fat) }
            }
        }
    }
    impl crate::convert::From<OsString> for crate::boxed::Box<OsStr> {
        fn from(s: OsString) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(s.as_os_str())
        }
    }
    impl crate::convert::From<crate::borrow::Cow<OsStr>> for crate::boxed::Box<OsStr> {
        fn from(s: crate::borrow::Cow<OsStr>) -> crate::boxed::Box<OsStr> {
            match s {
                crate::borrow::Cow::Borrowed(b) => <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(b),
                crate::borrow::Cow::Owned(o) => <crate::boxed::Box<OsStr> as crate::convert::From<OsString>>::from(o),
            }
        }
    }
    impl crate::convert::From<&str> for crate::boxed::Box<OsStr> {
        fn from(s: &str) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(OsStr::new(s))
        }
    }
    impl crate::convert::From<crate::string::String> for crate::boxed::Box<OsStr> {
        fn from(s: crate::string::String) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(OsStr::new(s.as_str()))
        }
    }
    impl crate::default::Default for crate::boxed::Box<OsStr> {
        fn default() -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(OsStr::new(""))
        }
    }
    impl crate::clone::Clone for crate::boxed::Box<OsStr> {
        fn clone(&self) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(&**self)
        }
    }
    impl crate::convert::From<crate::sync::Arc<OsStr>> for OsString {
        fn from(s: crate::sync::Arc<OsStr>) -> OsString { (*s).to_os_string() }
    }
    impl crate::convert::From<&crate::sync::Arc<OsStr>> for OsString {
        fn from(s: &crate::sync::Arc<OsStr>) -> OsString { (**s).to_os_string() }
    }
    impl crate::convert::From<crate::boxed::Box<str>> for OsString {
        fn from(s: crate::boxed::Box<str>) -> OsString { OsString::from(&*s) }
    }
    impl crate::convert::From<crate::borrow::Cow<str>> for OsString {
        fn from(s: crate::borrow::Cow<str>) -> OsString {
            match s {
                crate::borrow::Cow::Borrowed(b) => OsString::from(b),
                crate::borrow::Cow::Owned(o) => OsString::from(o),
            }
        }
    }
    impl<T: crate::convert::AsRef<OsStr> + ?Sized> crate::convert::From<&T> for OsString {
        fn from(s: &T) -> OsString {
            <T as crate::convert::AsRef<OsStr>>::as_ref(s).to_os_string()
        }
    }
    impl crate::fmt::Debug for OsString {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.inner, f)
        }
    }
}

pub mod os {
    pub mod raw {
        pub use crate::ffi::*;
    }

    pub mod fd {
        extern "C" {
            fn close(fd: i32) -> i32;
            fn dup(fd: i32) -> i32;
        }

        pub type RawFd = i32;

        #[derive(Copy, Clone)]
        #[repr(transparent)]
        pub struct BorrowedFd<'fd> {
            fd: RawFd,
            _marker: crate::marker::PhantomData<&'fd ()>,
        }

        impl<'fd> BorrowedFd<'fd> {
            pub const unsafe fn borrow_raw(fd: RawFd) -> BorrowedFd<'fd> {
                BorrowedFd {
                    fd,
                    _marker: crate::marker::PhantomData,
                }
            }
            pub const fn __raw(&self) -> RawFd {
                self.fd
            }
            pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedFd> {
                let n = unsafe { dup(self.fd) };
                if n < 0 {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                } else {
                    crate::result::Result::Ok(OwnedFd { fd: n })
                }
            }
        }

        impl<'fd> crate::fmt::Debug for BorrowedFd<'fd> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                write!(f, "BorrowedFd({})", self.fd)
            }
        }

        #[repr(transparent)]
        pub struct OwnedFd {
            fd: RawFd,
        }

        impl OwnedFd {
            pub fn try_clone(&self) -> crate::io::Result<OwnedFd> {
                self.as_fd().try_clone_to_owned()
            }
        }

        impl crate::fmt::Debug for OwnedFd {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                write!(f, "OwnedFd({})", self.fd)
            }
        }

        impl crate::ops::Drop for OwnedFd {
            fn drop(&mut self) {
                if self.fd >= 0 {
                    unsafe { let _ = close(self.fd); }
                }
            }
        }

        pub trait AsRawFd {
            fn as_raw_fd(&self) -> RawFd;
        }
        pub trait IntoRawFd {
            fn into_raw_fd(self) -> RawFd;
        }
        pub trait FromRawFd {
            unsafe fn from_raw_fd(fd: RawFd) -> Self;
        }
        pub trait AsFd {
            fn as_fd(&self) -> BorrowedFd<'_>;
        }

        impl AsRawFd for RawFd {
            fn as_raw_fd(&self) -> RawFd { *self }
        }
        impl IntoRawFd for RawFd {
            fn into_raw_fd(self) -> RawFd { self }
        }
        impl FromRawFd for RawFd {
            unsafe fn from_raw_fd(fd: RawFd) -> RawFd { fd }
        }
        impl<'fd> AsRawFd for BorrowedFd<'fd> {
            fn as_raw_fd(&self) -> RawFd { self.fd }
        }
        impl<'fd> AsFd for BorrowedFd<'fd> {
            fn as_fd(&self) -> BorrowedFd<'_> { *self }
        }
        impl AsRawFd for OwnedFd {
            fn as_raw_fd(&self) -> RawFd { self.fd }
        }
        impl IntoRawFd for OwnedFd {
            fn into_raw_fd(self) -> RawFd {
                let fd = self.fd;
                crate::mem::forget(self);
                fd
            }
        }
        impl FromRawFd for OwnedFd {
            unsafe fn from_raw_fd(fd: RawFd) -> OwnedFd { OwnedFd { fd } }
        }
        impl AsFd for OwnedFd {
            fn as_fd(&self) -> BorrowedFd<'_> {
                unsafe { BorrowedFd::borrow_raw(self.fd) }
            }
        }
        impl<T: AsFd> AsFd for &T {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsFd> AsFd for &mut T {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsFd> AsFd for crate::boxed::Box<T> {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsRawFd> AsRawFd for &T {
            fn as_raw_fd(&self) -> RawFd { (**self).as_raw_fd() }
        }
        impl<T: AsRawFd> AsRawFd for &mut T {
            fn as_raw_fd(&self) -> RawFd { (**self).as_raw_fd() }
        }
        impl crate::convert::From<OwnedFd> for crate::fs::File {
            fn from(fd: OwnedFd) -> crate::fs::File {
                let _ = fd.into_raw_fd();
                crate::fs::File::from_raw_fd_stub()
            }
        }
        impl crate::convert::From<crate::fs::File> for OwnedFd {
            fn from(_f: crate::fs::File) -> OwnedFd {
                OwnedFd { fd: -1 }
            }
        }
    }

    pub mod unix {
        pub mod io {
            pub use crate::os::fd::*;
        }

        pub mod fs {
            pub trait OpenOptionsExt {
                fn mode(&mut self, mode: u32) -> &mut Self;
            }
            impl OpenOptionsExt for crate::fs::OpenOptions {
                fn mode(&mut self, mode: u32) -> &mut crate::fs::OpenOptions {
                    self.__set_mode(mode);
                    self
                }
            }
            pub trait PermissionsExt {
                fn mode(&self) -> u32;
                fn set_mode(&mut self, mode: u32);
                fn from_mode(mode: u32) -> Self;
            }
            impl PermissionsExt for crate::fs::Permissions {
                fn mode(&self) -> u32 { self.__mode() }
                fn set_mode(&mut self, mode: u32) { self.__set_mode(mode); }
                fn from_mode(mode: u32) -> crate::fs::Permissions {
                    crate::fs::Permissions::__from_mode(mode)
                }
            }
            pub trait MetadataExt {
                fn dev(&self) -> u64;
                fn ino(&self) -> u64;
                fn mode(&self) -> u32;
                fn size(&self) -> u64;
            }
            impl MetadataExt for crate::fs::Metadata {
                fn dev(&self) -> u64 { self.__dev() }
                fn ino(&self) -> u64 { self.__ino() }
                fn mode(&self) -> u32 { 0o644 }
                fn size(&self) -> u64 { self.len() }
            }
        }

        pub mod process {
            pub trait ExitStatusExt {
                fn signal(&self) -> crate::option::Option<i32>;
                fn core_dumped(&self) -> bool;
                fn stopped_signal(&self) -> crate::option::Option<i32>;
                fn continued(&self) -> bool;
                fn into_raw(self) -> i32;
            }
            impl ExitStatusExt for crate::process::ExitStatus {
                fn signal(&self) -> crate::option::Option<i32> {
                    let s = self.__raw() & 0x7f;
                    if s != 0 && s != 0x7f {
                        crate::option::Option::Some(s)
                    } else {
                        crate::option::Option::None
                    }
                }
                fn core_dumped(&self) -> bool { (self.__raw() & 0x80) != 0 }
                fn stopped_signal(&self) -> crate::option::Option<i32> {
                    if (self.__raw() & 0x7f) == 0x7f {
                        crate::option::Option::Some((self.__raw() >> 8) & 0xff)
                    } else {
                        crate::option::Option::None
                    }
                }
                fn continued(&self) -> bool { false }
                fn into_raw(self) -> i32 { self.__raw() }
            }
        }

        pub mod ffi {
            pub trait OsStrExt {
                fn from_bytes(slice: &[u8]) -> &Self;
                fn as_bytes(&self) -> &[u8];
            }
            impl OsStrExt for crate::ffi::OsStr {
                fn from_bytes(slice: &[u8]) -> &crate::ffi::OsStr {
                    unsafe {
                        let s = crate::str::from_utf8_unchecked(slice);
                        crate::ffi::OsStr::new(s)
                    }
                }
                fn as_bytes(&self) -> &[u8] {
                    self.as_encoded_bytes()
                }
            }
            pub trait OsStringExt {
                fn from_vec(vec: crate::vec::Vec<u8>) -> Self;
                fn into_vec(self) -> crate::vec::Vec<u8>;
            }
            impl OsStringExt for crate::ffi::OsString {
                fn from_vec(vec: crate::vec::Vec<u8>) -> crate::ffi::OsString {
                    let s = match crate::string::String::from_utf8(vec) {
                        crate::result::Result::Ok(s) => s,
                        crate::result::Result::Err(_) => crate::string::String::new(),
                    };
                    crate::ffi::OsString { inner: s }
                }
                fn into_vec(self) -> crate::vec::Vec<u8> {
                    self.inner.into_bytes()
                }
            }
        }

        pub mod net {
            #[derive(Clone, Debug)]
            pub struct SocketAddr {
                path: crate::option::Option<crate::path::PathBuf>,
            }
            impl SocketAddr {
                pub fn from_pathname<P: crate::convert::AsRef<crate::path::Path>>(
                    path: P,
                ) -> crate::io::Result<SocketAddr> {
                    crate::result::Result::Ok(SocketAddr {
                        path: crate::option::Option::Some(
                            crate::path::PathBuf::from(
                                <P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path).as_str()
                            )
                        ),
                    })
                }
                pub fn is_unnamed(&self) -> bool {
                    self.path.is_none()
                }
                pub fn as_pathname(&self) -> crate::option::Option<&crate::path::Path> {
                    match &self.path {
                        crate::option::Option::Some(p) => crate::option::Option::Some(p.as_path()),
                        crate::option::Option::None => crate::option::Option::None,
                    }
                }
            }
        }
    }
}

