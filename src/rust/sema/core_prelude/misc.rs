pub mod arch {
    #[cfg(target_arch = "aarch64")]
    pub mod aarch64;
    #[cfg(target_arch = "x86_64")]
    pub mod x86_64;
    #[cfg(target_arch = "wasm32")]
    pub use self::__wasm as wasm32;
    #[cfg(target_arch = "wasm64")]
    pub use self::__wasm as wasm64;

    // TODO: the vectors of the `simd128` feature.
    #[cfg(target_family = "wasm")]
    pub mod __wasm {
        #[rustc_intrinsic = "__memory_pages"]
        fn pages() -> usize;
        #[rustc_intrinsic = "__memory_pages"]
        fn grow(delta: usize) -> usize;

        /// The size of the memory in pages of 64 KiB.
        #[inline]
        pub fn memory_size<const MEM: u32>() -> usize {
            const { assert!(MEM == 0) };
            pages()
        }
        /// Adds pages to the memory and returns its size before, or `usize::MAX` on failure.
        #[inline]
        pub fn memory_grow<const MEM: u32>(delta: usize) -> usize {
            const { assert!(MEM == 0) };
            grow(delta)
        }
        #[inline]
        pub fn unreachable() -> ! {
            crate::intrinsics::abort()
        }
    }
}

#[macro_export]
macro_rules! ready {
    ($e:expr $(,)?) => {
        match $e {
            $crate::task::Poll::Ready(t) => t,
            $crate::task::Poll::Pending => return $crate::task::Poll::Pending,
        }
    };
}

pub mod future {
    use crate::pin::Pin;
    use crate::task::{Context, Poll};

    #[diagnostic::on_unimplemented(message = "`{Self}` is not a future")]
    pub trait Future {
        type Output;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output>;
    }

    impl<F: Future + Unpin + ?Sized> Future for &mut F {
        type Output = F::Output;
        #[inline]
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            unsafe { Pin::new_unchecked(&mut **self.pointer) }.poll(cx)
        }
    }

    impl<F: Future + Unpin + ?Sized, A: crate::alloc::Allocator> Future for crate::boxed::Box<F, A> {
        type Output = F::Output;
        #[inline]
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            unsafe { Pin::new_unchecked(&mut **self.pointer) }.poll(cx)
        }
    }

    #[diagnostic::on_unimplemented(message = "`{Self}` is not a future")]
    pub trait IntoFuture {
        type Output;
        type IntoFuture: Future<Output = Self::Output>;
        fn into_future(self) -> Self::IntoFuture;
    }

    impl<F: Future> IntoFuture for F {
        type Output = F::Output;
        type IntoFuture = F;
        fn into_future(self) -> F { self }
    }

    pub struct Ready<T>(pub(crate) crate::option::Option<T>);

    pub fn ready<T>(t: T) -> Ready<T> {
        Ready(crate::option::Option::Some(t))
    }

    pub struct Pending<T> {
        data: crate::marker::PhantomData<fn() -> T>,
    }

    pub fn pending<T>() -> Pending<T> {
        Pending { data: crate::marker::PhantomData }
    }

    impl<T> Future for Pending<T> {
        type Output = T;
        fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
            Poll::Pending
        }
    }

    pub struct PollFn<F> {
        f: F,
    }

    pub fn poll_fn<T, F: FnMut(&mut Context<'_>) -> Poll<T>>(f: F) -> PollFn<F> {
        PollFn { f }
    }

    impl<T, F: FnMut(&mut Context<'_>) -> Poll<T>> Future for PollFn<F> {
        type Output = T;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
            unsafe { (self.as_mut().get_unchecked_mut().f)(cx) }
        }
    }

    impl<T> Future for Ready<T> {
        type Output = T;
        fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
            match self.as_mut().get_mut().0.take() {
                crate::option::Option::Some(v) => Poll::Ready(v),
                crate::option::Option::None => panic!("Ready polled after completion"),
            }
        }
    }

}



/// `TryFrom` for each pair of integer types without `From`.
macro_rules! __try_from_integer {
    ($($src:ty => $($dst:ty)*;)*) => { $($(
        impl crate::convert::TryFrom<$src> for $dst {
            type Error = crate::num::TryFromIntError;
            #[inline]
            fn try_from(value: $src) -> Result<$dst, crate::num::TryFromIntError> {
                let result = value as $dst;
                // Equal bits with different signs are different values.
                if result as $src == value && (result < 0) == (value < 0) {
                    Ok(result)
                } else {
                    Err(crate::num::TryFromIntError::__out_of_range(value < 0))
                }
            }
        }
    )*)* };
}
__try_from_integer! {
    i8 => u8 u16 u32 u64 u128 usize;
    i16 => i8 u8 u16 u32 u64 u128 usize;
    i32 => i8 i16 isize u8 u16 u32 u64 u128 usize;
    i64 => i8 i16 i32 isize u8 u16 u32 u64 u128 usize;
    i128 => i8 i16 i32 i64 isize u8 u16 u32 u64 u128 usize;
    isize => i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 usize;
    u8 => i8;
    u16 => i8 i16 isize u8;
    u32 => i8 i16 i32 isize u8 u16 usize;
    u64 => i8 i16 i32 i64 isize u8 u16 u32 usize;
    u128 => i8 i16 i32 i64 i128 isize u8 u16 u32 u64 usize;
    usize => i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128;
}
macro_rules! __bool_try_from_integer {
    ($($src:ty)*) => { $(
        impl crate::convert::TryFrom<$src> for bool {
            type Error = crate::num::TryFromIntError;
            fn try_from(value: $src) -> Result<bool, crate::num::TryFromIntError> {
                match value {
                    0 => Ok(false),
                    1 => Ok(true),
                    _ => Err(crate::num::TryFromIntError::__out_of_range(value < 0)),
                }
            }
        }
    )* };
}
__bool_try_from_integer!(u8 u16 u32 u64 u128 i8 i16 i32 i64 i128);

macro_rules! __integer_try_from_char {
    ($($dst:ty)*) => { $(
        impl crate::convert::TryFrom<char> for $dst {
            type Error = crate::char::TryFromCharError;
            fn try_from(c: char) -> Result<$dst, crate::char::TryFromCharError> {
                match <$dst>::try_from(c as u32) {
                    Ok(value) => Ok(value),
                    Err(_) => Err(crate::char::TryFromCharError(())),
                }
            }
        }
    )* };
}
__integer_try_from_char!(u8 u16 usize);
const impl crate::convert::TryFrom<u32> for char {
    type Error = crate::char::CharTryFromError;
    fn try_from(value: u32) -> Result<char, crate::char::CharTryFromError> {
        crate::char::from_u32(value).ok_or(crate::char::CharTryFromError(()))
    }
}

/// The type `f16` of the language.
mod __f16 {
    #[repr(transparent)]
    #[derive(Copy, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct f16(u16);
    impl f16 {
        #[inline]
        #[unstable(feature = "f16")]
        pub const fn from_bits(v: u16) -> f16 { f16(v) }
        #[inline]
        #[unstable(feature = "f16")]
        pub const fn to_bits(self) -> u16 { self.0 }
        #[unstable(feature = "f16")]
        pub const MANTISSA_DIGITS: u32 = 11;
        #[unstable(feature = "f16")]
        pub const MAX_EXP: i32 = 16;
        #[unstable(feature = "f16")]
        pub const fn abs(self) -> f16 { f16(self.0 & 0x7FFF) }
        #[unstable(feature = "f16")]
        pub const fn is_finite(self) -> bool { self.abs().0 < 0x7C00 }
        #[unstable(feature = "f16")]
        pub const fn is_sign_negative(self) -> bool { self.0 >> 15 != 0 }
        /// `self as f64`.
        pub const fn __to_f64(self) -> f64 {
            let bits = self.0 as u64;
            let sign = (bits & 0x8000) << 48;
            let exp = (bits >> 10) & 0x1F;
            let frac = bits & 0x03FF;
            if exp == 0 {
                // A subnormal is a multiple of 2^-24.
                let magnitude = frac as f64 / 16777216.0;
                return f64::from_bits(sign | magnitude.to_bits());
            }
            let exp = if exp == 31 { 0x7FF } else { exp + (1023 - 15) };
            f64::from_bits(sign | (exp << 52) | (frac << 42))
        }
        /// `v as f16`, rounded to nearest with ties to even.
        pub const fn __from_f64(v: f64) -> f16 {
            let bits = v.to_bits();
            let sign = ((bits >> 48) & 0x8000) as u16;
            let exp = ((bits >> 52) & 0x7FF) as i32;
            let frac = bits & 0x000F_FFFF_FFFF_FFFF;
            if exp == 0x7FF {
                let quiet = if frac == 0 { 0 } else { 0x0200 | ((frac >> 42) as u16) };
                return f16(sign | 0x7C00 | quiet);
            }
            let exp = exp - (1023 - 15);
            if exp >= 31 {
                return f16(sign | 0x7C00);
            }
            // The dropped bits of the significand; a subnormal result drops more.
            let shift = if exp > 0 { 42 } else { 43 - exp };
            if shift > 53 {
                return f16(sign);
            }
            let significand = if exp > 0 {
                ((exp as u64) << 52) | frac
            } else {
                (1 << 52) | frac
            };
            let kept = significand >> shift;
            let rest = significand & ((1 << shift) - 1);
            let half = 1 << (shift - 1);
            let up = rest > half || (rest == half && (kept & 1) == 1);
            f16(sign | (kept as u16 + up as u16))
        }
    }
}
/// A floating-point type that the compiler casts by way of `f64`.
pub mod __float {
    pub trait CastFloat {
        fn to_f64(self) -> f64;
        fn from_f64(v: f64) -> Self;
    }
    const impl CastFloat for f16 {
        fn to_f64(self) -> f64 {
            self.__to_f64()
        }
        fn from_f64(v: f64) -> Self {
            f16::__from_f64(v)
        }
    }
}
impl crate::str::FromStr for f16 {
    type Err = crate::num::ParseFloatError;
    fn from_str(s: &str) -> crate::result::Result<f16, crate::num::ParseFloatError> {
        // TODO: a decimal is rounded to `f64` first.
        <f64 as crate::str::FromStr>::from_str(s).map(f16::__from_f64)
    }
}

pub mod primitive {
    pub use bool;
    pub use char;
    pub use f32;
    pub use f64;
    pub use i8;
    pub use i16;
    pub use i32;
    pub use i64;
    pub use i128;
    pub use isize;
    pub use u8;
    pub use u16;
    pub use u32;
    pub use u64;
    pub use u128;
    pub use usize;
    pub use str;
}

/// The types of `pattern_type!`.
mod __pattern {
    /// The values of `T` whose bits, extended like those of `T`, are from `FIRST` to `LAST`,
    /// where 0 comes after the largest number.
    #[repr(transparent)]
    #[badc_range_arguments]
    #[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub(crate) struct Ranged<T, const FIRST: u128, const LAST: u128>(T);

    pub(crate) const trait Scalar: Copy {
        const LEAST: u128;
        const GREATEST: u128;
        fn bits(self) -> u128;
    }
    macro_rules! scalars {
        ($($t:ident)*) => { $(
            const impl Scalar for $t {
                const LEAST: u128 = $t::MIN as u128;
                const GREATEST: u128 = $t::MAX as u128;
                fn bits(self) -> u128 { self as u128 }
            }
        )* };
    }
    scalars!(u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize char);

    pub(crate) const fn least<T: Scalar>() -> u128 { T::LEAST }
    pub(crate) const fn greatest<T: Scalar>() -> u128 { T::GREATEST }
    pub(crate) const fn at<T: [const] Scalar>(value: T) -> u128 { value.bits() }
    pub(crate) const fn before<T: [const] Scalar>(value: T) -> u128 { value.bits().wrapping_sub(1) }
    /// The first and the last address of an object.
    pub(crate) const fn address<P>() -> u128 { 1 }
    pub(crate) const fn last_address<P>() -> u128 { usize::MAX as u128 }
}
