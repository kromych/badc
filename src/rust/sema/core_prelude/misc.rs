pub mod arch {
    #[cfg(target_arch = "aarch64")]
    pub mod aarch64;
    #[cfg(target_arch = "x86_64")]
    pub mod x86_64;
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

    impl<F: Future + ?Sized> Future for &mut F {
        type Output = F::Output;
        #[inline]
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            unsafe { Pin::new_unchecked(&mut **self.pointer) }.poll(cx)
        }
    }

    impl<F: Future + ?Sized> Future for crate::boxed::Box<F> {
        type Output = F::Output;
        #[inline]
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            unsafe { Pin::new_unchecked(&mut *self.pointer.__ptr) }.poll(cx)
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

    pub struct Ready<T>(pub crate::option::Option<T>);

    pub fn ready<T>(t: T) -> Ready<T> {
        Ready(crate::option::Option::Some(t))
    }

    pub struct Pending<T>(pub crate::marker::PhantomData<fn() -> T>);

    pub fn pending<T>() -> Pending<T> {
        Pending(crate::marker::PhantomData)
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
/// A floating-point type that the compiler casts by way of `f64`.
pub mod __float {
    pub trait CastFloat {
        fn to_f64(self) -> f64;
        fn from_f64(v: f64) -> Self;
    }
    const impl CastFloat for crate::f16 {
        fn to_f64(self) -> f64 {
            self.__to_f64()
        }
        fn from_f64(v: f64) -> Self {
            crate::f16::__from_f64(v)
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
impl crate::fmt::Debug for f16 {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::Debug::fmt(&(self.__to_f64() as f32), f)
    }
}
impl crate::fmt::Display for f16 {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::Display::fmt(&(self.__to_f64() as f32), f)
    }
}

pub mod primitive {
    pub use crate::f16;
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

pub mod error {
    pub trait Error: crate::fmt::Debug + crate::fmt::Display {
        fn source(&self) -> crate::option::Option<&dyn Error> {
            crate::option::Option::None
        }
        fn description(&self) -> &str {
            "description() is deprecated; use Display"
        }
        fn __type_id(&self) -> crate::any::TypeId {
            crate::any::TypeId::of::<Self>()
        }
    }
    impl<T: Error + ?Sized> Error for &T {
        fn source(&self) -> crate::option::Option<&dyn Error> {
            (**self).source()
        }
        fn description(&self) -> &str {
            (**self).description()
        }
    }
    impl<T: Error + ?Sized> Error for &mut T {
        fn source(&self) -> crate::option::Option<&dyn Error> {
            (**self).source()
        }
        fn description(&self) -> &str {
            (**self).description()
        }
    }
    #[derive(Copy, Clone, Debug)]
    pub struct Source<'a> {
        current: crate::option::Option<&'a dyn Error>,
    }
    impl<'a> crate::iter::Iterator for Source<'a> {
        type Item = &'a dyn Error;
        fn next(&mut self) -> crate::option::Option<&'a dyn Error> {
            let cur = self.current;
            if let crate::option::Option::Some(err) = cur {
                self.current = err.source();
            }
            cur
        }
    }
    impl dyn Error {
        #[unstable(feature = "error_iter")]
        pub fn sources(&self) -> Source<'_> {
            Source { current: Some(self) }
        }
    }

    /// The methods of the objects of `Error`, whose types differ in their auto traits.
    macro_rules! __error_methods {
        ($($object:ty),*) => { $(
            impl $object {
                pub fn is<T: Error + 'static>(&self) -> bool {
                    self.__type_id() == crate::any::TypeId::of::<T>()
                }
                pub fn downcast_ref<T: Error + 'static>(&self) -> Option<&T> {
                    match self.is::<T>() {
                        true => Some(unsafe { &*(self as *const $object as *const T) }),
                        false => None,
                    }
                }
                pub fn downcast_mut<T: Error + 'static>(&mut self) -> Option<&mut T> {
                    match self.is::<T>() {
                        true => Some(unsafe { &mut *(self as *mut $object as *mut T) }),
                        false => None,
                    }
                }
                pub fn downcast<T: Error + 'static>(
                    self: crate::boxed::Box<Self>,
                ) -> Result<crate::boxed::Box<T>, crate::boxed::Box<Self>> {
                    if !self.is::<T>() {
                        return Err(self);
                    }
                    let raw = crate::boxed::Box::into_raw(self);
                    Ok(unsafe { crate::boxed::Box::from_raw(raw as *mut T) })
                }
            }
        )* };
    }

    __error_methods! { dyn Error, dyn Error + Send, dyn Error + Send + Sync }

}

