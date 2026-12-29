pub mod clone {
    pub trait Clone: Sized {
        fn clone(&self) -> Self;
        fn clone_from(&mut self, source: &Self) {
            *self = source.clone();
        }
    }

    /// Clones a value, possibly without a size known at compile time, into memory.
    #[unstable(feature = "clone_to_uninit")]
    pub unsafe trait CloneToUninit {
        /// `dest` has the size and the alignment of `self`.
        unsafe fn clone_to_uninit(&self, dest: *mut u8);
    }
    unsafe impl<T: Clone> CloneToUninit for T {
        unsafe fn clone_to_uninit(&self, dest: *mut u8) {
            unsafe { (dest as *mut T).write(self.clone()) }
        }
    }
    unsafe impl<T: Clone> CloneToUninit for [T] {
        unsafe fn clone_to_uninit(&self, dest: *mut u8) {
            let mut clones = unsafe { crate::mem::__Written::at(dest as *mut T) };
            for value in self {
                unsafe { clones.push(value.clone()) };
            }
            clones.keep();
        }
    }
    unsafe impl CloneToUninit for str {
        unsafe fn clone_to_uninit(&self, dest: *mut u8) {
            unsafe { self.as_bytes().clone_to_uninit(dest) }
        }
    }

    #[unstable(feature = "trivial_clone")]
    pub unsafe trait TrivialClone: Clone {}
    macro_rules! __copy_clone {
        ($($t:ty)*) => { $(
            const unsafe impl TrivialClone for $t {}
            const impl Clone for $t {
                #[inline]
                fn clone(&self) -> $t { *self }
            }
        )* };
    }
    __copy_clone!(() ! bool char i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);
    const unsafe impl<T: ?Sized> TrivialClone for &T {}
    const unsafe impl<T: ?Sized> TrivialClone for *const T {}
    const unsafe impl<T: ?Sized> TrivialClone for *mut T {}

    macro_rules! impl_clone_tuple {
        ($($t:ident : $i:tt),+) => {
            impl<$($t: Clone),+> Clone for ($($t,)+) {
                #[inline]
                fn clone(&self) -> ($($t,)+) {
                    ($(Clone::clone(&self.$i),)+)
                }
            }
        };
    }
    impl_clone_tuple!(A: 0);
    impl_clone_tuple!(A: 0, B: 1);
    impl_clone_tuple!(A: 0, B: 1, C: 2);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10);
    impl_clone_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10, L: 11);
    unsafe impl<T: TrivialClone, const N: usize> TrivialClone for [T; N] {}
    impl<T: Clone, const N: usize> Clone for [T; N] {
        fn clone(&self) -> [T; N] {
            crate::array::from_fn(|i| self[i].clone())
        }
    }
    const impl<T: ?Sized> Clone for &T { #[inline] fn clone(&self) -> Self { *self } }
    impl<T: ?Sized> !Clone for &mut T {}
    const impl<T: ?Sized> Clone for *const T { #[inline] fn clone(&self) -> *const T { *self } }
    const impl<T: ?Sized> Clone for *mut T { #[inline] fn clone(&self) -> *mut T { *self } }
}

pub mod default {
    pub trait Default: Sized {
        fn default() -> Self;
    }

    macro_rules! __default_value {
        ($($t:ty = $value:expr;)*) => { $(
            const impl Default for $t { fn default() -> $t { $value } }
        )* };
    }
    __default_value! {
        () = (); bool = false; char = '\0'; f32 = 0.0; f64 = 0.0;
        i8 = 0; i16 = 0; i32 = 0; i64 = 0; i128 = 0; isize = 0;
        u8 = 0; u16 = 0; u32 = 0; u64 = 0; u128 = 0; usize = 0;
    }
    const impl<'a> Default for &'a str { fn default() -> &'a str { "" } }
    const impl<'a, T> Default for &'a [T] { fn default() -> &'a [T] { &[] } }
    const impl<'a, T> Default for &'a mut [T] { fn default() -> &'a mut [T] { &mut [] } }
    impl<T> Default for *const T { fn default() -> *const T { 0 as *const T } }
    impl<T> Default for *mut T { fn default() -> *mut T { 0 as *mut T } }
    const impl<T> Default for crate::option::Option<T> {
        fn default() -> crate::option::Option<T> {
            crate::option::Option::None
        }
    }
    macro_rules! impl_default_tuple {
        ($($t:ident),+) => {
            impl<$($t: Default),+> Default for ($($t,)+) {
                fn default() -> ($($t,)+) {
                    ($(<$t as Default>::default(),)+)
                }
            }
        };
    }
    impl_default_tuple!(A);
    impl_default_tuple!(A, B);
    impl_default_tuple!(A, B, C);
    impl_default_tuple!(A, B, C, D);
    impl_default_tuple!(A, B, C, D, E);
    impl_default_tuple!(A, B, C, D, E, F);
    impl_default_tuple!(A, B, C, D, E, F, G);
    impl_default_tuple!(A, B, C, D, E, F, G, H);
    impl_default_tuple!(A, B, C, D, E, F, G, H, I);
    impl_default_tuple!(A, B, C, D, E, F, G, H, I, J);
    impl_default_tuple!(A, B, C, D, E, F, G, H, I, J, K);
    impl_default_tuple!(A, B, C, D, E, F, G, H, I, J, K, L);
}

pub mod convert {
    pub type Infallible = !;

    impl<T: ?Sized> AsRef<T> for ! {
        fn as_ref(&self) -> &T { *self }
    }
    impl<T: ?Sized> AsMut<T> for ! {
        fn as_mut(&mut self) -> &mut T { *self }
    }
    impl crate::error::Error for ! {}
    impl crate::hash::Hash for ! {
        fn hash<H: crate::hash::Hasher>(&self, _: &mut H) { *self }
    }
    const impl crate::ops::Not for ! {
        type Output = !;
        fn not(self) -> ! { self }
    }

    /// The conversions of floating-point numbers to integers.
    #[unstable(feature = "convert_float_to_int")]
    pub impl(crate) trait FloatToInt<Int> {}
    macro_rules! __float_to_int {
        ($($t:ident)*) => {$(
            impl FloatToInt<$t> for f32 {}
            impl FloatToInt<$t> for f64 {}
        )*};
    }
    __float_to_int!(u8 u16 u32 u64 usize u128 i8 i16 i32 i64 isize i128);

    pub trait From<T>: Sized {
        fn from(value: T) -> Self;
    }

    const impl<T> From<T> for T {
        fn from(value: T) -> T { value }
    }

    macro_rules! impl_prim_from {
        ($(($src:ty => $dst:ty)),* $(,)?) => {
            $(
                impl From<$src> for $dst {
                    fn from(v: $src) -> $dst { v as $dst }
                }
            )*
        };
    }

    impl From<bool> for f32 {
        fn from(v: bool) -> f32 { v as u8 as f32 }
    }
    impl From<bool> for f64 {
        fn from(v: bool) -> f64 { v as u8 as f64 }
    }
    impl_prim_from!(
        (bool => u8), (bool => u16), (bool => u32), (bool => u64), (bool => u128), (bool => usize),
        (bool => i8), (bool => i16), (bool => i32), (bool => i64), (bool => i128), (bool => isize),
        (u8 => u16), (u8 => u32), (u8 => u64), (u8 => u128), (u8 => usize),
        (u8 => i16), (u8 => i32), (u8 => i64), (u8 => i128), (u8 => isize),
        (u8 => f32), (u8 => f64), (u8 => char),
        (u16 => u32), (u16 => u64), (u16 => u128), (u16 => usize),
        (u16 => i32), (u16 => i64), (u16 => i128),
        (u16 => f32), (u16 => f64),
        (u32 => u64), (u32 => u128),
        (u32 => i64), (u32 => i128),
        (u32 => f64),
        (u64 => u128), (u64 => i128),
        (i8 => i16), (i8 => i32), (i8 => i64), (i8 => i128), (i8 => isize),
        (i8 => f32), (i8 => f64),
        (i16 => i32), (i16 => i64), (i16 => i128), (i16 => isize),
        (i16 => f32), (i16 => f64),
        (i32 => i64), (i32 => i128),
        (i32 => f64),
        (i64 => i128),
        (char => u32), (char => u64), (char => u128),
        (f32 => f64),
    );

    pub trait Into<T>: Sized {
        fn into(self) -> T;
    }

    const impl<T, U> Into<U> for T where U: From<T> {
        fn into(self) -> U {
            <U as From<T>>::from(self)
        }
    }

    macro_rules! impl_from_tuple_array {
        ($n:expr; $($v:ident : $t:ident),+) => {
            impl<T> From<($($t,)+)> for [T; $n] {
                fn from(($($v,)+): ($($t,)+)) -> [T; $n] {
                    [$($v,)+]
                }
            }
            impl<T> From<[T; $n]> for ($($t,)+) {
                fn from([$($v,)+]: [T; $n]) -> ($($t,)+) {
                    ($($v,)+)
                }
            }
        };
    }
    impl_from_tuple_array!(1; a: T);
    impl_from_tuple_array!(2; a: T, b: T);
    impl_from_tuple_array!(3; a: T, b: T, c: T);
    impl_from_tuple_array!(4; a: T, b: T, c: T, d: T);
    impl_from_tuple_array!(5; a: T, b: T, c: T, d: T, e: T);
    impl_from_tuple_array!(6; a: T, b: T, c: T, d: T, e: T, f: T);
    impl_from_tuple_array!(7; a: T, b: T, c: T, d: T, e: T, f: T, g: T);
    impl_from_tuple_array!(8; a: T, b: T, c: T, d: T, e: T, f: T, g: T, h: T);
    impl_from_tuple_array!(9; a: T, b: T, c: T, d: T, e: T, f: T, g: T, h: T, i: T);
    impl_from_tuple_array!(10; a: T, b: T, c: T, d: T, e: T, f: T, g: T, h: T, i: T, j: T);
    impl_from_tuple_array!(11; a: T, b: T, c: T, d: T, e: T, f: T, g: T, h: T, i: T, j: T, k: T);
    impl_from_tuple_array!(12; a: T, b: T, c: T, d: T, e: T, f: T, g: T, h: T, i: T, j: T, k: T, l: T);

    pub trait TryFrom<T>: Sized {
        type Error;
        fn try_from(value: T) -> crate::result::Result<Self, Self::Error>;
    }

    const impl<T, U> TryFrom<U> for T where U: Into<T> {
        type Error = Infallible;
        fn try_from(value: U) -> crate::result::Result<Self, Infallible> {
            crate::result::Result::Ok(value.into())
        }
    }

    pub trait TryInto<T>: Sized {
        type Error;
        fn try_into(self) -> crate::result::Result<T, Self::Error>;
    }

    const impl<T, U> TryInto<U> for T where U: TryFrom<T> {
        type Error = <U as TryFrom<T>>::Error;
        fn try_into(self) -> crate::result::Result<U, <U as TryFrom<T>>::Error> {
            <U as TryFrom<T>>::try_from(self)
        }
    }

    pub trait AsRef<T: ?Sized> {
        fn as_ref(&self) -> &T;
    }

    pub trait AsMut<T: ?Sized> {
        fn as_mut(&mut self) -> &mut T;
    }

    pub const fn identity<T>(x: T) -> T {
        x
    }

    const impl AsRef<str> for str {
        fn as_ref(&self) -> &str { self }
    }
    const impl AsMut<str> for str {
        fn as_mut(&mut self) -> &mut str { self }
    }
    const impl AsRef<[u8]> for str {
        fn as_ref(&self) -> &[u8] { self.as_bytes() }
    }
    impl AsRef<str> for crate::string::String {
        fn as_ref(&self) -> &str { self.as_str() }
    }
    impl AsRef<[u8]> for crate::string::String {
        fn as_ref(&self) -> &[u8] { self.as_bytes() }
    }
    const impl<T> AsRef<[T]> for [T] {
        fn as_ref(&self) -> &[T] { self }
    }
    const impl<T> AsMut<[T]> for [T] {
        fn as_mut(&mut self) -> &mut [T] { self }
    }
    impl<T, A: crate::alloc::Allocator> AsRef<[T]> for crate::vec::Vec<T, A> {
        fn as_ref(&self) -> &[T] { self.as_slice() }
    }
    impl<T, A: crate::alloc::Allocator> AsMut<[T]> for crate::vec::Vec<T, A> {
        fn as_mut(&mut self) -> &mut [T] { self.as_mut_slice() }
    }
    const impl<T, const N: usize> AsRef<[T]> for [T; N] {
        fn as_ref(&self) -> &[T] { self }
    }
    const impl<T, const N: usize> AsMut<[T]> for [T; N] {
        fn as_mut(&mut self) -> &mut [T] { self }
    }
    const impl<T: ?Sized, U: ?Sized> AsRef<U> for &T where T: AsRef<U> {
        fn as_ref(&self) -> &U {
            <T as AsRef<U>>::as_ref(*self)
        }
    }
    const impl<T: ?Sized, U: ?Sized> AsRef<U> for &mut T where T: AsRef<U> {
        fn as_ref(&self) -> &U {
            <T as AsRef<U>>::as_ref(*self)
        }
    }
    const impl<T: ?Sized, U: ?Sized> AsMut<U> for &mut T where T: AsMut<U> {
        fn as_mut(&mut self) -> &mut U {
            <T as AsMut<U>>::as_mut(*self)
        }
    }
}

